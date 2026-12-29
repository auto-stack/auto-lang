//! Emit straight-line, short-circuit action sequences for a typed Rust Store.
//! Each action receives exactly the opaque frame originally passed by the
//! caller. The Store's operations and frame layout remain the host's contract.
use cranelift_codegen::ir::{types, AbiParam, InstBuilder};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path, process::ExitCode};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    abi: String,
    imports: u32,
    handlers: Vec<Vec<u32>>,
}

fn emit(program: Program) -> Result<Vec<u8>, String> {
    if program.abi != "ac.store/1" {
        return Err("expected ac.store/1".into());
    }
    if program.imports == 0 || program.handlers.is_empty() {
        return Err("missing actions or handlers".into());
    }
    let mut ids = BTreeMap::new();
    for (id, actions) in program.handlers.iter().enumerate() {
        if actions.is_empty() {
            return Err(format!("handler {id} has no actions"));
        }
        for &action in actions {
            if action >= program.imports {
                return Err(format!("handler {id} references invalid action {action}"));
            }
            ids.insert(action, ());
        }
    }
    let isa = ace_native::emit::static_package_isa().map_err(|e| e.to_string())?;
    let builder =
        ObjectBuilder::new(isa, "ac-store", default_libcall_names()).map_err(|e| e.to_string())?;
    let mut om = ObjectModule::new(builder);
    let mut sig = om.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I32));
    let mut imported = BTreeMap::new();
    for action in ids.keys() {
        let name = format!("ac_store_op_{action}");
        let id = om
            .declare_function(&name, Linkage::Import, &sig)
            .map_err(|e| e.to_string())?;
        imported.insert(*action, id);
    }
    let mut fb_ctx = FunctionBuilderContext::new();
    let mut ctx = om.make_context();
    for (i, actions) in program.handlers.into_iter().enumerate() {
        let name = format!("ac_store_event_{i}");
        let id = om
            .declare_function(&name, Linkage::Export, &sig)
            .map_err(|e| e.to_string())?;
        ctx.func.signature = sig.clone();
        {
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let entry = fb.create_block();
            fb.switch_to_block(entry);
            fb.append_block_params_for_function_params(entry);
            let frame = fb.block_params(entry)[0];
            let done = fb.create_block();
            fb.append_block_param(done, types::I32);
            for action in actions {
                let callee = om.declare_func_in_func(imported[&action], fb.func);
                let call = fb.ins().call(callee, &[frame]);
                let status = fb.inst_results(call)[0];
                let next = fb.create_block();
                fb.ins().brif(status, done, &[status.into()], next, &[]);
                fb.switch_to_block(next);
            }
            let success = fb.ins().iconst(types::I32, 0);
            fb.ins().return_(&[success]);
            fb.switch_to_block(done);
            let error = fb.block_params(done)[0];
            fb.ins().return_(&[error]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(id, &mut ctx)
            .map_err(|e| format!("{name}: {e:?}"))?;
        om.clear_context(&mut ctx);
    }
    om.finish().emit().map_err(|e| e.to_string())
}

fn build(input: &Path, output: &Path) -> Result<(), String> {
    let src = fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let plan = serde_json::from_slice(&src).map_err(|e| format!("input: {e}"))?;
    let obj = emit(plan)?;
    fs::write(output, obj).map_err(|e| format!("{}: {e}", output.display()))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: ac-store-bridge INPUT.json OUTPUT.obj");
        return ExitCode::from(2);
    };
    match build(Path::new(input), Path::new(output)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ac-store-bridge: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_each_action_before_emitting() {
        for handlers in [vec![], vec![vec![]], vec![vec![0], vec![3]]] {
            assert!(emit(Program {
                abi: "ac.store/1".into(),
                imports: 3,
                handlers
            })
            .is_err());
        }
    }
    #[test]
    fn emits_static_coff_symbols() {
        let bytes = emit(Program {
            abi: "ac.store/1".into(),
            imports: 3,
            handlers: vec![vec![2, 0, 2], vec![1]],
        })
        .unwrap();
        assert!(bytes.starts_with(b"\x64\x86"));
        for name in [
            "ac_store_event_0",
            "ac_store_event_1",
            "ac_store_op_0",
            "ac_store_op_1",
            "ac_store_op_2",
        ] {
            assert!(bytes.windows(name.len()).any(|b| b == name.as_bytes()));
        }
    }
}
