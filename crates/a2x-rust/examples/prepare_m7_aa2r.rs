//! PLAN-1499 (M7 A4): Build the pure Auto `aa2r/` core Rust transpiler into a
//! freestanding Spark Linux ARM64 static ELF64 binary via Direct AC (`ace-native`).
//!
//! Usage:
//!   cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r -- [OUT_DIR]
//!
//! If `OUT_DIR` is omitted, uses `$AUTO_PLAN_ARTIFACTS/aa2r-bin`.
//! Produces `<OUT_DIR>/aa2r` (static ELF64 AArch64, zero PT_INTERP / DT_NEEDED)
//! and `<OUT_DIR>/aa2r.build.json`, then verifies `aa2r version`.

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

const AA2R_SOURCES: &[(&str, &str)] = &[
    ("hir_input.at", "aa2r/core/hir_input.at"),
    ("rust_emit.at", "aa2r/core/rust_emit.at"),
    ("project_emit.at", "aa2r/core/project_emit.at"),
    ("main.at", "aa2r/driver/aa2r_main.at"),
];

const AA2R_CAPS: &[&str] = &[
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

fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .expect("workspace root two levels above crates/a2x-rust")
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
        if pb.is_absolute() && pb.is_file() {
            return pb;
        }
    }
    let lib =
        repo.join("target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a");
    if lib.is_file() {
        return lib;
    }
    let status = Command::new("cargo")
        .current_dir(repo)
        .args([
            "build",
            "--offline",
            "--locked",
            "--profile",
            "runtime-dev",
            "--target",
            "aarch64-unknown-linux-gnu",
            "-p",
            "ace-collections-runtime",
        ])
        .status()
        .expect("spawn cargo build ace-collections-runtime");
    assert!(
        status.success(),
        "cargo build ace-collections-runtime failed: {status}"
    );
    assert!(
        lib.is_file(),
        "expected collections runtime archive at {}",
        lib.display()
    );
    lib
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
    let started = Instant::now();
    let out_dir = match env::args().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => {
            let base =
                env::var("AUTO_PLAN_ARTIFACTS").expect("pass <OUT_DIR> or set AUTO_PLAN_ARTIFACTS");
            PathBuf::from(base).join("aa2r-bin")
        }
    };
    fs::create_dir_all(&out_dir).expect("create output directory");

    let linker = ensure_linux_elf_linker();
    let root = repo_root();
    let collections_lib = prepare_collections_lib(&root);

    let mut app_files = Vec::with_capacity(AA2R_SOURCES.len());
    let mut source_hashes = Vec::with_capacity(AA2R_SOURCES.len());
    for &(stem_file, rel_path) in AA2R_SOURCES {
        let abs = root.join(rel_path);
        let src =
            fs::read_to_string(&abs).unwrap_or_else(|e| panic!("read {}: {e}", abs.display()));
        source_hashes.push((rel_path, sha256_hex(src.as_bytes()), src.lines().count()));
        app_files.push((stem_file.to_string(), src));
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
    let out_elf = out_dir.join("aa2r");

    let caps: Vec<String> = AA2R_CAPS.iter().map(|s| (*s).to_string()).collect();
    let t_link = Instant::now();
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &workdir,
        &out_elf,
        &collections_lib,
        0x1499_AA20,
        0x1499,
    );
    let link_ms = t_link.elapsed().as_millis();
    let _ = fs::remove_dir_all(&workdir);

    match built {
        LinuxAcBuildOutcome::Ready { target, abi, .. } => {
            let elf_bytes = fs::read(&out_elf).expect("read produced aa2r ELF");
            verify_static_elf64_aarch64(&elf_bytes);
            let elf_sha256 = sha256_hex(&elf_bytes);

            let smoke = Command::new(&out_elf)
                .arg("version")
                .output()
                .expect("run aa2r version");
            assert!(
                smoke.status.success(),
                "aa2r version failed: status={} stderr={}",
                smoke.status,
                String::from_utf8_lossy(&smoke.stderr)
            );
            let version_out = String::from_utf8_lossy(&smoke.stdout).trim().to_string();
            assert_eq!(version_out, "aa2r/1 pure-auto-core");

            let mut files_json = String::new();
            for (i, (rel, sha, lines)) in source_hashes.iter().enumerate() {
                if i > 0 {
                    files_json.push_str(",\n");
                }
                files_json.push_str(&format!(
                    "    {{\"path\": \"{rel}\", \"lines\": {lines}, \"sha256\": \"{sha}\"}}"
                ));
            }
            let receipt = format!(
                "{{\n  \"schema\": \"m7.aa2r-build/1\",\n  \"target\": \"{target}\",\n  \"abi\": \"{abi}\",\n  \"static_elf64_aarch64\": true,\n  \"pt_interp\": null,\n  \"dt_needed\": [],\n  \"bin_path\": \"{}\",\n  \"bin_bytes\": {},\n  \"bin_sha256\": \"{elf_sha256}\",\n  \"version_probe\": \"{version_out}\",\n  \"linker\": \"{}\",\n  \"collections_lib\": \"{}\",\n  \"timings_ms\": {{\"assemble\": {asm_ms}, \"check\": {chk_ms}, \"lower_emit_link\": {link_ms}, \"total\": {}}},\n  \"sources\": [\n{files_json}\n  ]\n}}\n",
                out_elf.display(),
                elf_bytes.len(),
                linker.display(),
                collections_lib.display(),
                started.elapsed().as_millis()
            );
            fs::write(out_dir.join("aa2r.build.json"), &receipt).expect("write aa2r.build.json");
            println!(
                "READY aa2r={} bytes={} sha256={} asm={}ms check={}ms link={}ms total={}ms",
                out_elf.display(),
                elf_bytes.len(),
                &elf_sha256[..16],
                asm_ms,
                chk_ms,
                link_ms,
                started.elapsed().as_millis()
            );
        }
        LinuxAcBuildOutcome::Diagnosed {
            code,
            message,
            source_error,
        } => {
            panic!("Direct AC build diagnosed: code={code} message={message} source_error={source_error:?}");
        }
        LinuxAcBuildOutcome::Error { code, message } => {
            panic!("Direct AC build error: code={code} message={message}");
        }
    }
}
