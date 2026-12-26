//! PLAN-1498 (M7 A3): Prepare the pure-Auto AAV static ELF64 AArch64 executable
//! via the Direct AC -> MIR -> Cranelift -> LLD pipeline (zero Rust interpreter
//! fallback, zero A2R/rustc on Auto sources).
//!
//! Usage:
//!   cargo run --offline --locked -p ace-av --example prepare_m7_aav -- [output-dir]
//!
//! Defaults to `$AUTO_PLAN_ARTIFACTS/aav-bin` when `output-dir` is omitted.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ace_av_core::contract::fnv1a64;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::gen1_codegen::Config as Gen1Config;
use ace_native::linux_lang::{
    build_stdlib_ac_linux_for_target_configured, DirectAcTrace, LinuxAcBuildOutcome,
};
use ace_native::mn_target::TargetDesc;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn ensure_linux_linker() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("ACE_LINUX_ELF_LINKER") {
        let path = PathBuf::from(p);
        if path.is_absolute() && path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "ACE_LINUX_ELF_LINKER is not an existing absolute file: {}",
            path.display()
        ));
    }
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .map_err(|e| format!("run rustc --print sysroot: {e}"))?;
    if !out.status.success() {
        return Err("rustc --print sysroot failed".into());
    }
    let sysroot = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let candidate = sysroot.join("lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld");
    if candidate.is_file() {
        std::env::set_var("ACE_LINUX_ELF_LINKER", &candidate);
        return Ok(candidate);
    }
    Err(format!(
        "cannot locate GNU LLD linker (checked ACE_LINUX_ELF_LINKER and {})",
        candidate.display()
    ))
}

fn ensure_collections_runtime(root: &Path) -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("ACE_AAC_COLLECTIONS_LIB") {
        let path = PathBuf::from(p);
        if path.is_absolute() && path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "ACE_AAC_COLLECTIONS_LIB is not an existing absolute file: {}",
            path.display()
        ));
    }
    let candidate = root.join("target/runtime-dev/libace_collections_runtime.a");
    if !candidate.is_file() {
        let status = Command::new("cargo")
            .current_dir(root)
            .args([
                "build",
                "--offline",
                "--locked",
                "-p",
                "ace-collections-runtime",
                "--profile",
                "runtime-dev",
            ])
            .status()
            .map_err(|e| format!("spawn cargo build ace-collections-runtime: {e}"))?;
        if !status.success() {
            return Err("building ace-collections-runtime (runtime-dev) failed".into());
        }
    }
    if candidate.is_file() {
        Ok(candidate)
    } else {
        Err(format!(
            "collections runtime archive missing after build: {}",
            candidate.display()
        ))
    }
}

fn audit_static_elf64_aarch64(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 64 {
        return Err(format!("ELF too small: {} bytes", bytes.len()));
    }
    if &bytes[0..4] != b"\x7fELF" {
        return Err("missing ELF magic".into());
    }
    if bytes[4] != 2 || bytes[5] != 1 {
        return Err(format!(
            "expected ELF64 LE (2,1), got ({},{})",
            bytes[4], bytes[5]
        ));
    }
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    if e_machine != 183 {
        return Err(format!(
            "expected EM_AARCH64 (183), got e_machine={e_machine}"
        ));
    }
    let e_phoff = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
    let e_phentsize = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
    let e_phnum = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;
    if e_phentsize < 56 || e_phoff + e_phentsize * e_phnum > bytes.len() {
        return Err("invalid ELF program header table".into());
    }
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        if p_type == 3 {
            return Err("ELF contains PT_INTERP (must be static, PT_INTERP=none)".into());
        }
        if p_type == 2 {
            return Err("ELF contains PT_DYNAMIC (must be static)".into());
        }
    }
    Ok(())
}

fn main() {
    let started = Instant::now();
    let root = repo_root();
    let out_dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("AUTO_PLAN_ARTIFACTS").map(|p| PathBuf::from(p).join("aav-bin"))
        })
        .unwrap_or_else(|| root.join("target/m7-aav-bin"));

    let linker = ensure_linux_linker().unwrap_or_else(|e| panic!("linker: {e}"));
    let runtime = ensure_collections_runtime(&root).unwrap_or_else(|e| panic!("runtime: {e}"));
    std::fs::create_dir_all(&out_dir).expect("create output dir");

    let sources: [(&str, &str); 7] = [
        ("abc_decode.at", "aav/core/abc_decode.at"),
        ("value.at", "aav/core/value.at"),
        ("num.at", "aav/core/num.at"),
        ("exec.at", "aav/core/exec.at"),
        ("age_session.at", "aav/host/age_session.at"),
        ("cte_exec.at", "aav/host/cte_exec.at"),
        ("main.at", "aav/driver/aav_main.at"),
    ];
    let mut files = Vec::with_capacity(sources.len());
    let mut hash_buf = Vec::new();
    for (stem, rel) in sources {
        let abs = root.join(rel);
        let text =
            std::fs::read_to_string(&abs).unwrap_or_else(|e| panic!("read {}: {e}", abs.display()));
        hash_buf.extend_from_slice(text.as_bytes());
        files.push((stem.to_owned(), text));
    }

    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .unwrap_or_else(|e| panic!("assemble aav inputs: {e}"));
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|diags| {
        for d in &diags {
            eprintln!(
                "AAV CHECK ERROR: {} {} {} @{}..{}",
                d.module,
                d.diagnostic.code,
                d.diagnostic.message,
                d.diagnostic.span.start,
                d.diagnostic.span.end
            );
        }
        panic!("aav frontend check failed with {} diagnostics", diags.len());
    });

    let caps: Vec<String> = [
        "platform.io.stdout",
        "platform.io.stderr",
        "platform.io.write",
        "platform.mem",
        "platform.file",
        "platform.file.path",
        "platform.env",
        "platform.process",
        "platform.process.argv",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let workdir = out_dir.join(".link-stage");
    let _ = std::fs::remove_dir_all(&workdir);
    std::fs::create_dir_all(&workdir).expect("create workdir");
    let out_elf = out_dir.join("aav");
    let snapshot = fnv1a64(&hash_buf);
    let mut trace = DirectAcTrace::default();
    let config = Gen1Config::new("none", "backtracking").expect("valid gen1 config");

    let built = build_stdlib_ac_linux_for_target_configured(
        TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &workdir,
        &out_elf,
        &runtime,
        snapshot,
        0x1502,
        &mut trace,
        &config,
    );
    let _ = std::fs::remove_dir_all(&workdir);

    match built {
        LinuxAcBuildOutcome::Ready {
            elf_path,
            target,
            abi,
            ..
        } => {
            let bytes = std::fs::read(&out_elf).expect("read built aav ELF");
            audit_static_elf64_aarch64(&bytes).unwrap_or_else(|e| panic!("ELF audit failed: {e}"));
            let mut perms = std::fs::metadata(&out_elf).expect("metadata").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&out_elf, perms).expect("chmod 0755");
            println!(
                "AAV_PREPARED path={} bytes={} target={} abi={} units={} linker={} runtime={} elapsed_ms={}",
                elf_path,
                bytes.len(),
                target,
                abi,
                trace.unit_count,
                linker.display(),
                runtime.display(),
                started.elapsed().as_millis()
            );
        }
        other => panic!("Direct AC build of aav failed: {other:?}\ntrace={trace:?}"),
    }
}
