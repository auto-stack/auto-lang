//! Isolated read-only lowering. No edits to the production verifier or emitter.
use super::{gen1, json, Result};
use ace_aac_syntax_conformance::BUDGET;
use ace_av_core::{
    contract::fnv1a64,
    mir::{MirInstr, SlotKind},
    verify_mir, MirModule,
};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::{
    linux_exec::run_aarch64_elf,
    linux_lang::{build_direct_ac_linux_for_target, LinuxAcBuildOutcome},
    mn_target::TargetDesc,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, assembled_aggregates_caps,
    compile_package_product_auto_prepared_with_context,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

// Independently reproduce native::gen1_trace::unit_mir_blake3 for the
// selected functions. ABC alone omits owners, slot names and globals/init.
fn unit_mir_blake3(unit: &MirModule, abc: &[u8]) -> Result<String> {
    let [f] = unit.funcs.as_slice() else {
        return Err("expected one Gen1 function per object".into());
    };
    let envelope = serde_json::to_vec(&(
        &unit.profile,
        unit.entry_kind.map(|k| k.as_str()),
        &unit.owner.schema,
        &unit.owner.module,
        &f.owner.schema,
        &f.owner.module,
        f.slots.iter().map(|s| &s.name).collect::<Vec<_>>(),
        unit.globals
            .iter()
            .map(|g| (&g.name, g.ty, g.mutable))
            .collect::<Vec<_>>(),
        &unit.init,
    ))?;
    let mut h = blake3::Hasher::new();
    h.update(b"gen1-unit-mir/1");
    h.update(&(envelope.len() as u64).to_le_bytes());
    h.update(&envelope);
    h.update(abc);
    Ok(h.finalize().to_string())
}

fn describe(module: &MirModule, name: &str, index: Option<usize>, detail: bool) -> Result<Value> {
    let checked = verify_mir(module).map_err(|e| format!("{e:?}"))?;
    let unit = checked.module();
    let f = unit
        .funcs
        .iter()
        .find(|f| f.name == name)
        .ok_or("missing function")?;
    let bytes = ace_av_core::abc::encode_abc(unit)
        .map_err(|e| format!("{e:?}"))?
        .to_flat();
    let mut instructions = Vec::new();
    let mut str_len = 0usize;
    let mut adjacent = 0;
    let mut pairs = Vec::new();
    for (block, b) in f.blocks.iter().enumerate() {
        // Structural upper bound only. Count each later query once, up to
        // rebinding or BorrowEnd of this view. Calls, result liveness, aliasing,
        // budgets and observable events still need a separate legality proof.
        let mut previous = BTreeMap::new();
        for (ip, op) in b.instrs.iter().enumerate() {
            if let Some(dst) = op.def_slot() {
                previous.remove(&dst);
            }
            match op {
                MirInstr::BorrowEnd { token } => {
                    previous.remove(token);
                }
                MirInstr::StrLen { view, dst } => {
                    str_len += 1;
                    if let Some((prior, old)) = previous.insert(*view, (ip, *dst)) {
                        pairs.push((block, prior, ip, *view));
                        if prior + 1 == ip && old != *dst {
                            adjacent += 1;
                        }
                    }
                }
                _ => {}
            }
            if !detail {
                continue;
            }
            let flat = f.block_base(block as u32) + ip as u32;
            let location = f
                .spans
                .iter()
                .find(|(idx, _)| *idx == flat)
                .map(|(_, span)| [span.start, span.end]);
            instructions
                .push(json!({"block":block,"ip":ip,"span":location,"op":format!("{op:?}")}));
        }
    }
    let symbol = ace_native::symbols::function_symbol(&unit.owner, name);
    let abc_blake3 = blake3::hash(&bytes).to_string();
    let mut row = json!({
        "name": name, "symbol": symbol, "snapshot": f.source_snapshot,
        "abc_blake3": abc_blake3, "estimated_bytes": unit.heap_estimate(),
        "slots": f.slots.len(),
        "temp_slots": f.slots.iter().filter(|s| s.kind == SlotKind::Temp).count(),
        "str_len": str_len, "adjacent_same_view": adjacent,
        "block_same_view": pairs.len(), "pairs": pairs,
    });
    if detail {
        row["instructions"] = Value::Array(instructions);
    }
    if let Some(index) = index {
        row["index"] = json!(index);
        row["mir_blake3"] = json!(unit_mir_blake3(unit, &bytes)?);
    } else {
        // Standalone micro controls retain the original whole-module digest.
        row["mir_blake3"] = json!(abc_blake3);
    }
    Ok(row)
}

pub(super) fn units(dir: &Path, names: Option<&[OsString]>) -> Result<()> {
    let (_, manifest) = gen1::admit_consumer(dir, Some(gen1::Gen1Mode::Debug))?;
    let receipt: Value = serde_json::from_slice(&fs::read(dir.join(gen1::RECEIPT_FILE))?)?;
    if manifest.native_id.is_none() {
        return Err("missing Gen1 native identity".into());
    }
    gen1::native_identity::check_receipt(&manifest, &receipt, None, false)?;
    let producer = receipt.get("produced_by").unwrap_or(&receipt);
    let direct = &producer["generation_details"]["direct_ac"];
    let symbols = direct["stage_trace"]["isa_readback"]["symbols"]
        .as_array()
        .ok_or("missing ISA symbols")?;
    let closure = gen1::direct_ac::closure_compare();
    if direct["closure_compare"] != closure
        || closure["ok"] != true
        || direct["module_manifest"]["assembled_digest"] != closure["direct_ac"]["digest"]
    {
        return Err("input closure mismatch".into());
    }
    let digest = blake3::Hash::from_hex(
        closure["direct_ac"]["digest"]
            .as_str()
            .ok_or("missing digest")?,
    )?;
    let snapshot = u64::from_le_bytes(digest.as_bytes()[..8].try_into()?);
    let mut files = gen1::gen1_compile_modules();
    files.push(("main.at".to_owned(), gen1::COMPILE_DRIVER_SOURCE.to_owned()));
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)?;
    let product = compile_package_product_auto_prepared_with_context(
        &inputs,
        "app::main",
        &assembled_aggregates_caps(),
        BUDGET,
        Some(&ctx),
        |_| Ok(()),
    )
    .map_err(|ds| format!("Gen0 check failed: {:?}", ds.first()))?;
    let checked = &product.compiled.checked;
    let mut caps = ace_lowering::base_capabilities(checked);
    caps.extend(serde_json::from_value::<Vec<String>>(
        direct["stage_trace"]["granted_caps"].clone(),
    )?);
    // Readback binds the emitted order, including objects removed by the linker.
    // An ac8 symbol is ac8.<owner-axis>.<unit-name>. Preserve dots in the name
    // and verify the entire symbol against the independently lowered unit.
    let emitted = symbols
        .iter()
        .enumerate()
        .map(|(index, s)| {
            let name = s
                .as_str()
                .and_then(|s| s.splitn(3, '.').nth(2))
                .ok_or("invalid ISA symbol")?;
            Ok((index, name))
        })
        .collect::<Result<Vec<_>>>()?;
    let selected = match names {
        None => emitted,
        Some(names) => names
            .iter()
            .map(|name| {
                let name = name.to_str().ok_or("bad unit name")?;
                emitted
                    .iter()
                    .copied()
                    .find(|(_, n)| *n == name)
                    .ok_or_else(|| format!("missing ISA readback for {name}").into())
            })
            .collect::<Result<Vec<_>>>()?,
    };
    let mut units = Vec::with_capacity(selected.len());
    let mut hash = Sha256::new();
    hash.update(b"gen1-ordered-mir/1");
    for (index, name) in selected {
        let m = ace_lowering::lower_function_closures_unit(checked.bundle(), name, &caps, snapshot)
            .map_err(|e| format!("{name}: {e:?}"))?;
        ace_native::closures_lower::admit_layouts_platform(&m, false, true)
            .map_err(|e| format!("{name}: {e:?}"))?;
        let row = describe(&m, name, Some(index), names.is_some())?;
        if row["symbol"] != symbols[index] {
            return Err(format!("wrong symbol at ISA index {index} for {name}").into());
        }
        if names.is_none() {
            let symbol = row["symbol"].as_str().ok_or("missing symbol")?;
            hash.update((symbol.len() as u64).to_le_bytes());
            hash.update(symbol.as_bytes());
            hash.update(
                row["mir_blake3"]
                    .as_str()
                    .ok_or("missing MIR digest")?
                    .as_bytes(),
            );
        }
        units.push(row);
    }
    if names.is_some() {
        println!("{}", Value::Array(units));
    } else {
        let mut census = json!({"ordered_mir_sha256": format!("{:x}", hash.finalize())});
        census["functions"] = Value::Array(units);
        println!("{census}");
    }
    Ok(())
}

pub(super) fn micro() -> Result<()> {
    let dir = env::current_dir()?;
    let artifacts =
        PathBuf::from(env::var_os("AUTO_PLAN_ARTIFACTS").ok_or("missing artifact root")?);
    if !artifacts.is_absolute()
        || artifacts.canonicalize()? != artifacts
        || !artifacts.starts_with(
            dir.ancestors()
                .nth(3)
                .ok_or("expected a plan worktree")?
                .join("plan-artifacts"),
        )
    {
        return Err("wrong artifact root".into());
    }
    let libs = PathBuf::from(env::var_os("M35_RUNTIME_DIR").ok_or("missing runtime")?);
    let mut rows = Vec::new();
    for (case, text, scalars, bytes) in [
        ("empty", "", 0, 0),
        ("ascii", "abc", 3, 3),
        ("han", "你好", 2, 6),
        ("astral", "😀", 1, 4),
    ] {
        let body = format!("let s Str = \"{text}\"\n let v str = s.to(str)\n return (v.len() + v.len()) * 10 + v.len_bytes()");
        rows.push(build(&artifacts, &libs, case, &body, scalars * 20 + bytes)?);
    }
    for (case, body, expected) in [
        ("end", "let s Str = \"你好\"\n return s.len() * 10 + s.len()", 22),
        ("write", "var s Str = \"你好\"\n let n = s.len()\n s = \"x\"\n return n * 10 + s.len()", 21),
        ("projection", "var xs = List<Str>.new()\n xs.push(\"你好\")\n return xs.get(0).len() * 10 + xs.get(0).len()", 22),
    ] {
        rows.push(build(&artifacts, &libs, case, body, expected)?);
    }
    println!("{}", json!(rows));
    Ok(())
}

fn build(artifacts: &Path, libs: &Path, case: &str, body: &str, expected: i32) -> Result<Value> {
    let dir = artifacts.join(case);
    fs::create_dir(&dir)?;
    let exe = dir.join("program.elf");
    let src = format!("fn main() int {{\n {body}\n}}");
    let compiled = ace_core::source::adapter::compile_language_source(&src, "main.at", &[])
        .map_err(|e| format!("{case}: {e:?}"))?;
    let module = ace_lowering::lower_checked_auto_language(
        &compiled.checked,
        "d_main",
        fnv1a64(src.as_bytes()),
    )
    .map_err(|e| format!("{case}: {e:?}"))?;
    let mir = describe(&module, "d_main", None, true)?;
    let outcome = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &src,
        "main.at",
        "d_main",
        &[],
        &dir,
        &exe,
        &libs.join("libac_text_runtime.a"),
        &libs.join("libace_collections_runtime.a"),
        None,
        None,
        &[],
        0,
    );
    let LinuxAcBuildOutcome::Ready {
        link: Some(link),
        arm,
        ..
    } = outcome
    else {
        return Err(format!("{case}: {outcome:?}").into());
    };
    let image = blake3::hash(&fs::read(&exe)?);
    let run = run_aarch64_elf(&link, &[] as &[&str]).map_err(|e| format!("{e:?}"))?;
    if link.arm_digest() != Some(image)
        || run.exit_code != Some(expected)
        || run.signal.is_some()
        || !run.stdout.is_empty()
    {
        return Err(format!("{case} wrong ELF or result {run:?}").into());
    }
    Ok(
        json!({"case":case,"arm":arm,"source":src,"mir":mir,"expected":expected,
        "elf_blake3":image.to_string(),"stderr":String::from_utf8(run.stderr)?}),
    )
}
