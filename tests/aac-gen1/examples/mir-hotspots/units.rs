//! Isolated read-only lowering. No edits to the production verifier or emitter.
use super::{gen1, json, Result};
use ace_aac_syntax_conformance::{semantic_modules, BUDGET};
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
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use serde_json::Value;
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

fn describe(module: &MirModule, name: &str) -> Result<Value> {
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
    let mut adjacent = 0;
    for (block, b) in f.blocks.iter().enumerate() {
        for (ip, op) in b.instrs.iter().enumerate() {
            let flat = f.block_base(block as u32) + ip as u32;
            let location = f
                .spans
                .iter()
                .find(|(idx, _)| *idx == flat)
                .map(|(_, span)| [span.start, span.end]);
            // A deliberately narrow *structural* count. This says nothing
            // about budgets, observable diagnostics or legal elimination.
            if let MirInstr::StrLen { view, dst } = op {
                if ip > 0
                    && matches!(b.instrs[ip-1], MirInstr::StrLen { view: prev, dst: old }
                        if prev == *view && old != *dst)
                {
                    adjacent += 1;
                }
            }
            instructions
                .push(json!({"block":block,"ip":ip,"span":location,"op":format!("{op:?}")}));
        }
    }
    Ok(
        json!({"name":name,"symbol":ace_native::symbols::function_symbol(&unit.owner,name),
        "mir_blake3":blake3::hash(&bytes).to_string(),"snapshot":f.source_snapshot,
        "estimated_bytes":unit.heap_estimate(),"slots":f.slots.len(),
        "temp_slots":f.slots.iter().filter(|s| s.kind==SlotKind::Temp).count(),
        "adjacent_same_view":adjacent,"instructions":instructions}),
    )
}

pub(super) fn units(dir: &Path, names: &[OsString]) -> Result<()> {
    gen1::admit_compile_from_with_mode(dir, Some(gen1::Gen1Mode::Debug))?;
    let receipt: Value = serde_json::from_slice(&fs::read(dir.join("preparation.receipt.json"))?)?;
    let direct = &receipt["generation_details"]["direct_ac"];
    let closure = gen1::direct_ac::closure_compare();
    if direct["closure_compare"] != closure || closure["ok"] != true {
        return Err("input closure mismatch".into());
    }
    let digest = blake3::Hash::from_hex(
        closure["direct_ac"]["digest"]
            .as_str()
            .ok_or("missing digest")?,
    )?;
    let snapshot = u64::from_le_bytes(digest.as_bytes()[..8].try_into()?);
    let mut files = semantic_modules();
    files.push(("main.at".to_owned(), gen1::COMPILE_DRIVER_SOURCE.to_owned()));
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)?;
    let product = compile_assembled_aggregates_inputs(&inputs, "app::main", BUDGET, &ctx)
        .map_err(|_| "Gen0 check failed")?;
    let checked = &product.compiled.checked;
    let mut caps = ace_lowering::base_capabilities(checked);
    caps.extend(serde_json::from_value::<Vec<String>>(
        direct["stage_trace"]["granted_caps"].clone(),
    )?);
    let mut units = Vec::new();
    for name in names {
        let name = name.to_str().ok_or("bad unit name")?;
        let m = ace_lowering::lower_function_closures_unit(checked.bundle(), name, &caps, snapshot)
            .map_err(|e| format!("{e:?}"))?;
        ace_native::closures_lower::admit_layouts_platform(&m, false, true)
            .map_err(|e| format!("{e:?}"))?;
        units.push(describe(&m, name)?);
    }
    println!("{}", json!(units));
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
    let mir = describe(&module, "d_main")?;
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
