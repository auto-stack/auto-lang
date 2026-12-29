//! Lower each service's control flow into one native COFF function.
//! Branches and cross-module calls never go through a source interpreter.
use super::body::{Inst, Program, NONE};
use cranelift_codegen::{
    ir::{self, types, AbiParam, InstBuilder},
    isa,
    settings::{self, Configurable},
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::BTreeMap;
use std::error::Error;

fn host(
    f: &mut FunctionBuilder<'_>,
    refs: &BTreeMap<String, ir::FuncRef>,
    cx: ir::Value,
    key: &str,
    args: &[u32],
) -> ir::Value {
    let mut values = vec![cx];
    // The common operations fit entirely in Win64 argument registers.
    let signature = f.func.dfg.ext_funcs[refs[key]].signature;
    let count = f.func.dfg.signatures[signature].params.len() - 1;
    assert!(args.len() <= count);
    for i in 0..count {
        values.push(f.ins().iconst(
            types::I32,
            args.get(i).copied().unwrap_or(NONE) as i32 as i64,
        ));
    }
    let call = f.ins().call(refs[key], &values);
    f.inst_results(call)[0]
}
pub fn symbol(name: &str) -> String {
    format!("ac_service_{}_v2", name.replace('.', "_"))
}
pub fn emit(
    prog: &Program,
    lowered: &BTreeMap<String, (u32, Vec<Inst>)>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut flags = settings::builder();
    flags.set("opt_level", "speed_and_size")?;
    let target: target_lexicon::Triple = "x86_64-pc-windows-msvc"
        .parse()
        .map_err(|_| "invalid target")?;
    let target = isa::lookup(target)?.finish(settings::Flags::new(flags))?;
    let mut obj = ObjectModule::new(ObjectBuilder::new(
        target,
        "ac-services",
        default_libcall_names(),
    )?);
    let mut sig = obj.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I32));
    let mut ids = BTreeMap::<String, FuncId>::new();
    for (name, (id, _)) in &prog.functions {
        let symbol = format!("ac_service_entry_{id}_v1");
        let linkage = if name.starts_with("api.") {
            Linkage::Export
        } else {
            Linkage::Local
        };
        ids.insert(name.clone(), obj.declare_function(&symbol, linkage, &sig)?);
    }
    let mut symbols = std::collections::BTreeSet::new();
    for k in [
        "enter",
        "leave",
        "abort",
        "lit",
        "copy",
        "take_error",
        "truth",
        "push",
        "pull",
    ]
    .into_iter()
    .chain(prog.imports.keys().map(String::as_str))
    {
        let sym = symbol(k);
        let mut runtime = sig.clone();
        let count = match k {
            "enter" | "copy" | "lit" => 2,
            _ => {
                1 + prog
                    .imports
                    .get(k)
                    .and_then(|set| set.last().copied())
                    .unwrap_or(0)
            }
        };
        for _ in 0..count {
            runtime.params.push(AbiParam::new(types::I32));
        }
        if !symbols.insert(sym.clone()) {
            return Err(format!("duplicate host symbol {sym}").into());
        }
        ids.insert(
            k.into(),
            obj.declare_function(&sym, Linkage::Import, &runtime)?,
        );
    }
    let mut context = obj.make_context();
    let mut builder = FunctionBuilderContext::new();
    for (name, (slots, ops)) in lowered {
        let id = ids[name];
        context.func.signature = sig.clone();
        context.func.name = ir::UserFuncName::user(0, id.as_u32());
        let mut f = FunctionBuilder::new(&mut context.func, &mut builder);
        let entry = f.create_block();
        let mut refs = BTreeMap::new();
        let mut labels = BTreeMap::new();
        let mut keys = vec![
            "enter",
            "leave",
            "abort",
            "lit",
            "copy",
            "take_error",
            "truth",
            "push",
            "pull",
        ];
        for op in ops {
            match op {
                Inst::Mark(l) => {
                    labels.insert(*l, f.create_block());
                }
                Inst::Call { key, .. } => keys.push(key),
                _ => {}
            }
        }
        keys.sort_unstable();
        keys.dedup();
        for k in keys {
            refs.insert(k.to_string(), obj.declare_func_in_func(ids[k], f.func));
        }
        f.append_block_params_for_function_params(entry);
        f.switch_to_block(entry);
        let cx = f.block_params(entry)[0];
        let failed = f.create_block();
        let ok = f.create_block();
        let err = f.create_block();
        let arity = prog.functions[name].1.len() as u32;
        let bad = host(&mut f, &refs, cx, "enter", &[*slots, arity]);
        f.ins().brif(bad, err, &[], ok, &[]);
        f.switch_to_block(err);
        f.ins().return_(&[bad]);
        f.switch_to_block(ok);
        for op in ops {
            match op {
                Inst::Mark(l) => f.switch_to_block(labels[l]),
                Inst::Jump(l) => {
                    f.ins().jump(labels[l], &[]);
                }
                Inst::If(s, t, e) => {
                    let cond = host(&mut f, &refs, cx, "truth", &[*s]);
                    f.ins().brif(cond, labels[t], &[], labels[e], &[]);
                }
                Inst::Return(v) => {
                    let status = host(&mut f, &refs, cx, "leave", &[*v]);
                    f.ins().return_(&[status]);
                }
                Inst::Error(a) => {
                    host(&mut f, &refs, cx, "take_error", &[*a]);
                }
                Inst::Copy(a, b) => {
                    host(&mut f, &refs, cx, "copy", &[*a, *b]);
                }
                Inst::Literal(a, b) => {
                    host(&mut f, &refs, cx, "lit", &[*a, *b]);
                }
                Inst::Call {
                    out,
                    key,
                    args,
                    catch,
                } => {
                    let user = prog.functions.contains_key(key);
                    let status = if user {
                        for a in args {
                            host(&mut f, &refs, cx, "push", &[*a]);
                        }
                        let call = f.ins().call(refs[key], &[cx]);
                        f.inst_results(call)[0]
                    } else {
                        if args.len() > 5 {
                            return Err(format!("{key}: too many service arguments").into());
                        }
                        let mut slots = vec![*out];
                        slots.extend(args);
                        host(&mut f, &refs, cx, key, &slots)
                    };
                    let resume = f.create_block();
                    let target = catch.map(|l| labels[&l]).unwrap_or(failed);
                    f.ins().brif(status, target, &[], resume, &[]);
                    f.switch_to_block(resume);
                    if user {
                        host(&mut f, &refs, cx, "pull", &[*out]);
                    }
                }
            }
        }
        f.switch_to_block(failed);
        let status = host(&mut f, &refs, cx, "abort", &[]);
        f.ins().return_(&[status]);
        f.seal_all_blocks();
        f.finalize();
        obj.define_function(id, &mut context)
            .map_err(|e| format!("{name}: {e:?}"))?;
        obj.clear_context(&mut context);
    }
    Ok(obj.finish().emit()?)
}
