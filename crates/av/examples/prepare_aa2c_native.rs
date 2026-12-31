//! PLAN-1541 (AA2C-01): Build the pure-Auto `aa2c/` C11 transpiler into a
//! freestanding Spark Linux ARM64 static ELF64 binary `<OUT_DIR>/aa2c` via Direct AC
//! (`ace-native`, zero PT_INTERP / PT_DYNAMIC, zero callbacks into `crates/a2x-c`).
//!
//! Usage:
//!   cargo run --offline --locked -p ace-av --example prepare_aa2c_native -- [OUT_DIR]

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
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const AA2C_SOURCES: &[(&str, &str)] = &[
    ("hir_input.at", "aa2c/core/hir_input.at"),
    ("c_types.at", "aa2c/core/c_types.at"),
    ("c_numeric.at", "aa2c/core/c_numeric.at"),
    ("c_ffi_res.at", "aa2c/core/c_ffi_res.at"),
    ("c_coll.at", "aa2c/core/c_coll.at"),
    ("c_idiomatic.at", "aa2c/core/c_idiomatic.at"),
    ("c_runtime.at", "aa2c/core/c_runtime.at"),
    ("c_emit.at", "aa2c/core/c_emit.at"),
    ("c_abi.at", "aa2c/core/c_abi.at"),
    ("project_emit.at", "aa2c/core/project_emit.at"),
    ("main.at", "aa2c/driver/aa2c_main.at"),
];

const AA2C_CAPS: &[&str] = &[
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

const EXPECTED_VERSION: &str = "aa2c/1 pure-auto-scalar";

fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .expect("workspace root two levels above crates/av")
        .to_path_buf()
}

fn ensure_linux_elf_linker() -> PathBuf {
    if let Some(p) = env::var_os("ACE_LINUX_ELF_LINKER") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_absolute() && pb.is_file(),
            "ACE_LINUX_ELF_LINKER must be an existing absolute file: {}",
            pb.display()
        );
        return pb;
    }
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .expect("run rustc --print sysroot");
    assert!(out.status.success(), "rustc --print sysroot failed");
    let sysroot = String::from_utf8(out.stdout)
        .expect("utf8 sysroot")
        .trim()
        .to_string();
    let candidates = [
        PathBuf::from(&sysroot).join("lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"),
        PathBuf::from(&sysroot).join("lib/rustlib/aarch64-unknown-linux-gnu/bin/rust-lld"),
    ];
    let found = candidates
        .into_iter()
        .find(|p| p.is_file())
        .expect("could not locate ld.lld under rustc sysroot; set ACE_LINUX_ELF_LINKER");
    env::set_var("ACE_LINUX_ELF_LINKER", &found);
    found
}

fn prepare_collections_lib(repo: &Path) -> PathBuf {
    if let Some(p) = env::var_os("ACE_AAC_COLLECTIONS_LIB") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_absolute() && pb.is_file(),
            "ACE_AAC_COLLECTIONS_LIB missing: {}",
            pb.display()
        );
        return pb;
    }
    let candidates = [
        repo.join("target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"),
        PathBuf::from("/home/zpm/autostack/auto-lang/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"),
    ];
    for c in candidates {
        if c.is_file() {
            return c;
        }
    }
    panic!("libace_collections_runtime.a not found; build ace-collections-runtime or set ACE_AAC_COLLECTIONS_LIB");
}

fn verify_static_elf64_aarch64(elf_bytes: &[u8]) {
    assert!(
        elf_bytes.len() >= 64
            && &elf_bytes[..4] == b"\x7fELF"
            && elf_bytes[4] == 2
            && elf_bytes[5] == 1
            && elf_bytes[18..20] == 183u16.to_le_bytes(),
        "produced binary is not ELF64 little-endian AArch64"
    );
    let entry = audit_elf_for_target(TargetDesc::LINUX_AARCH64, elf_bytes, 4096)
        .unwrap_or_else(|e| panic!("ELF audit failed: {}", e.message()));
    assert!(entry != 0, "expected non-zero ELF64 AArch64 entry point");
}

fn main() {
    let repo = repo_root();
    let out_dir = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1541/aa2c-bin"));
    fs::create_dir_all(&out_dir).expect("create out_dir");

    let linker = ensure_linux_elf_linker();
    let collections_lib = prepare_collections_lib(&repo);

    let mut app_files: Vec<(String, String)> = Vec::with_capacity(AA2C_SOURCES.len());
    for &(logical, rel) in AA2C_SOURCES {
        let full = repo.join(rel);
        let src = fs::read_to_string(&full)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", full.display()));
        app_files.push((logical.to_string(), src));
    }

    let t_asm = Instant::now();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&app_files, "app::main", &mut ctx)
        .unwrap_or_else(|e| panic!("assemble_stdlib_sys_inputs failed: {e}"));
    let asm_ms = t_asm.elapsed().as_millis();

    let t_chk = Instant::now();
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        for d in &ds {
            eprintln!(
                "COMPILE_DIAG {} {} {} @{}..{}",
                d.module,
                d.diagnostic.code,
                d.diagnostic.message,
                d.diagnostic.span.start,
                d.diagnostic.span.end
            );
        }
        panic!(
            "compile_assembled_aggregates_inputs failed with {} diagnostics",
            ds.len()
        );
    });
    let chk_ms = t_chk.elapsed().as_millis();

    let workdir = out_dir.join(".work");
    let _ = fs::remove_dir_all(&workdir);
    fs::create_dir_all(&workdir).expect("create link workdir");
    let out_elf = out_dir.join("aa2c");

    let caps: Vec<String> = AA2C_CAPS.iter().map(|s| (*s).to_string()).collect();
    let t_link = Instant::now();
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &workdir,
        &out_elf,
        &collections_lib,
        0x1541_AA2C,
        0x1541,
    );
    let link_ms = t_link.elapsed().as_millis();
    let _ = fs::remove_dir_all(&workdir);

    match built {
        LinuxAcBuildOutcome::Ready { target, abi, .. } => {
            let elf_bytes = fs::read(&out_elf).expect("read produced aa2c ELF");
            verify_static_elf64_aarch64(&elf_bytes);
            let elf_sha256 = sha256_hex(&elf_bytes);

            let smoke = Command::new(&out_elf)
                .arg("version")
                .output()
                .expect("run aa2c version");
            assert!(
                smoke.status.success(),
                "aa2c version failed: status={} stderr={}",
                smoke.status,
                String::from_utf8_lossy(&smoke.stderr)
            );
            let version_out = String::from_utf8_lossy(&smoke.stdout).trim().to_string();
            assert!(
                version_out.starts_with("aa2c/"),
                "unexpected aa2c version: {version_out}"
            );

            println!(
                "PREPARE_AA2C_OK bin={} bytes={} sha256={} target={} abi={} version=\"{}\" asm_ms={} chk_ms={} link_ms={} linker={}",
                out_elf.display(),
                elf_bytes.len(),
                elf_sha256,
                target,
                abi,
                version_out,
                asm_ms,
                chk_ms,
                link_ms,
                linker.display()
            );
        }
        other => panic!("build_stdlib_ac_linux_for_target did not return Ready: {other:?}"),
    }
}
