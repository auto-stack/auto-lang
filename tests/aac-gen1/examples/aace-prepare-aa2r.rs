//! PLAN-1520. Pre-test Direct AC build of the five AA2R Auto sources.
//! Same input order, grants and link policy as prepare_m7_aa2r. This example
//! stops at the static image, without running the M7 self-transpilation suite.
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::linux_lang::{build_stdlib_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;
use ace_native::platform_io_linux::audit_elf_for_target;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

const SOURCES: &[(&str, &str)] = &[
    ("hir_input.at", "aa2r/core/hir_input.at"),
    ("ffi_age_emit.at", "aa2r/core/ffi_age_emit.at"),
    ("rust_emit.at", "aa2r/core/rust_emit.at"),
    ("project_emit.at", "aa2r/core/project_emit.at"),
    ("main.at", "aa2r/driver/aa2r_main.at"),
];

const CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

fn main() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    assert_eq!(env::current_dir().unwrap(), repo);
    let base = PathBuf::from(env::var_os("AUTO_PLAN_ARTIFACTS").unwrap());
    let out = PathBuf::from(env::args_os().nth(1).expect("new output directory"));
    let parent = out.parent().unwrap().canonicalize().unwrap();
    let base_name = base.file_name().and_then(|s| s.to_str());
    assert!(
        matches!(
            base_name,
            Some("plan-1520" | "plan-1521" | "plan-1561" | "plan-1562")
        ) && parent.starts_with(&base),
        "AUTO_PLAN_ARTIFACTS must be plan-1520, plan-1521, plan-1561, or plan-1562"
    );
    assert_eq!(parent.join("aa2r"), out);
    let lib = PathBuf::from(env::var_os("ACE_AAC_COLLECTIONS_LIB").unwrap());
    assert!(lib.is_file() && lib.canonicalize().unwrap() == lib && lib.starts_with(&base));
    let linker = PathBuf::from(env::var_os("ACE_LINUX_ELF_LINKER").unwrap());
    assert!(linker.is_file() && linker.canonicalize().unwrap() == linker);
    fs::create_dir(&out).expect("fresh AA2R directory");

    let mut sources = BTreeMap::new();
    let files: Vec<_> = SOURCES
        .iter()
        .map(|&(name, path)| {
            let text = fs::read_to_string(repo.join(path)).unwrap();
            sources.insert(path, sha256_hex(text.as_bytes()));
            (name.to_owned(), text)
        })
        .collect();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .unwrap_or_else(|e| panic!("assemble AA2R: {e}"));
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| panic!("AA2R diagnostics: {}", ds.len()));
    let work = out.join("link");
    fs::create_dir(&work).unwrap();
    let exe = out.join("aa2r");
    let caps: Vec<_> = CAPS.iter().map(|s| (*s).to_owned()).collect();
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &work,
        &exe,
        &lib,
        0x1503_AA20,
        0x1503,
    );
    assert!(
        matches!(built, LinuxAcBuildOutcome::Ready { .. }),
        "AA2R: {built:?}"
    );
    let bytes = fs::read(exe).unwrap();
    let entry = audit_elf_for_target(TargetDesc::LINUX_AARCH64, &bytes, 4096)
        .unwrap_or_else(|e| panic!("AA2R ELF: {}", e.message()));
    assert_ne!(entry, 0);
    println!(
        "{}",
        serde_json::json!({
            "sources": sources,
            "parser_commit": ace_aac_syntax_conformance::m4_profiles::AUTO_PARSER_COMMIT,
            "image_sha256": sha256_hex(&bytes),
            "driver_sha256": sha256_hex(include_bytes!("aace-prepare-aa2r.rs")),
        })
    );
}
