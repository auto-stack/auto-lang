//! PLAN-1054 T-02 probe: the generational build lane.
//!
//! Given a prepared parent-generation toolchain directory (the Gen1
//! preparation layout: compile exe + manifests + bridge service + worker),
//! compile the WHOLE AAC subject tree S in project mode with the parent
//! Auto compiler, lower the typed MIR through the declared machine-backend
//! service (1051 bridge), link the next-generation native PE and validate
//! the selected entry before publishing a source-bound image and manifest.
//! The compiler entry also carries the admitted backend tools so it can
//! serve as the parent compiler of the next invocation.
//!
//! Usage:
//!   gen-next <parent-prep-dir> <child-output-dir> [run-budget-secs [--compiler-entry]]
//! The text and collections link legs use the prepared libraries identified
//! by `ACE_AAC_TEXT_LIB` and `ACE_AAC_COLLECTIONS_LIB`, respectively.
//!
//! Identity discipline: every parent tool is admitted from the preparation
//! manifests (digest-pinned) before use, same contract as `gen1-worker`.
//! The child manifest binds: S fingerprint (same whole-tree hash as the
//! Gen1 contract), child exe blake3, parent compile exe blake3, bridge
//! identity, the linked runtime library digest (if present), and the
//! observed boot exit or compiler-smoke ABC digest. Failures exit non-zero.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ace_aac_gen1_conformance::certification::TargetFormat;
use ace_aac_gen1_conformance::{
    COMPILE_DRIVER_SOURCE, COMPILE_EXE, COMPILE_MANIFEST, GEN1_MAIN_SOURCE, TOOLS_MANIFEST,
    WORKER_EXE,
};
use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};
use sha2::{Digest, Sha256};

#[path = "gen-next/experiment.rs"]
mod experiment;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Boot,
    Compiler,
}

/// Recovery seeds have their own admission path. They do not acquire
/// Gen1 mode/production claims from the directory supplying native services.
struct RecoverySeed {
    path: PathBuf,
    sha256: String,
}

impl RecoverySeed {
    fn new(
        path: PathBuf,
        digest: String,
        target: TargetFormat,
        no_cache: bool,
    ) -> Result<Self, String> {
        if !no_cache || target != TargetFormat::PeX64 || !path.is_absolute() {
            return Err(
                "recovery requires --no-cache, a Windows target and an absolute seed path".into(),
            );
        }
        if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("recovery requires a pinned SHA-256 digest".into());
        }
        Ok(Self {
            path,
            sha256: digest.to_ascii_lowercase(),
        })
    }

    fn validate(&self) -> Result<(), String> {
        let metadata = std::fs::symlink_metadata(&self.path)
            .map_err(|e| format!("read recovery seed {}: {e}", self.path.display()))?;
        if !metadata.is_file() {
            return Err("recovery seed must be an ordinary file".into());
        }
        let bytes = std::fs::read(&self.path).map_err(|e| format!("read recovery seed: {e}"))?;
        if sha256_hex(&bytes) != self.sha256 {
            return Err("recovery seed SHA-256 mismatch".into());
        }
        ace_aac_gen1_conformance::pe::verify_amd64_executable(&bytes)
    }

    fn verify_compiler(
        &self,
        child: &Path,
        budget: Duration,
    ) -> Result<serde_json::Value, (&'static str, String)> {
        self.validate().map_err(|e| ("gen-next.seed", e))?;
        let smoke = check_compiler_image(&self.path, &child.join("seed-smoke"), budget, "Windows")
            .map_err(|(_, detail)| ("gen-next.seed-compiler", detail))?;
        self.validate().map_err(|e| ("gen-next.seed", e))?;
        Ok(serde_json::json!({
            "purpose":"recovery-compiler", "target":TargetFormat::PeX64.target_platform(),
            "sha256":self.sha256, "smoke_abc_blake3":smoke.to_hex().to_string(),
            "smoke_result":42, "cache_enabled":false,
        }))
    }
}

#[derive(Clone, Debug)]
struct CodegenExperimentOpts {
    opt_level: String,
    regalloc_algorithm: String,
    witness_out: Option<PathBuf>,
    fault_inject: Option<ace_aac_bridge::FaultInject>,
    exp_cache_dir: Option<PathBuf>,
    fn_cache_dir: Option<PathBuf>,
    fn_cache_forbid_emit: bool,
    parallel_threads: Option<usize>,
}

fn main() {
    let raw_args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if raw_args.first().map(|a| a == "--blake3").unwrap_or(false) {
        if raw_args.iter().any(|a| a == "--experiment-preparation") {
            usage();
        }
        let target = PathBuf::from(raw_args.get(1).cloned().unwrap_or_default());
        match digest_file(&target) {
            Ok(h) => {
                println!("{h}");
                return;
            }
            Err(e) => {
                eprintln!("gen-next --blake3: {e}");
                std::process::exit(1);
            }
        }
    }
    let mut positional: Vec<std::ffi::OsString> = Vec::new();
    let mut entry = Entry::Boot;
    let mut build_generator = false;
    let mut target = TargetFormat::host_default();
    let mut no_cache = false;
    let mut no_stage_cache = false;
    let mut seed = None;
    let mut seed_hash = None;
    let mut receipt = None;
    let mut preparation = false;
    let mut explicit_target = false;
    let mut exp_opt: Option<String> = None;
    let mut exp_regalloc: Option<String> = None;
    let mut exp_witness_out: Option<PathBuf> = None;
    let mut exp_fault: Option<String> = None;
    let mut exp_cache_dir: Option<PathBuf> = None;
    let mut exp_fn_cache_dir: Option<PathBuf> = None;
    let mut exp_fn_cache_forbid_emit = false;
    let mut exp_parallel_threads: Option<usize> = None;
    let mut idx = 0usize;
    while idx < raw_args.len() {
        let arg = &raw_args[idx];
        if arg == "--compiler-entry" {
            entry = Entry::Compiler;
            idx += 1;
        } else if arg == "--build-generator" {
            build_generator = true;
            idx += 1;
        } else if arg == "--no-cache" {
            no_cache = true;
            idx += 1;
        } else if arg == "--no-stage-cache" {
            no_stage_cache = true;
            idx += 1;
        } else if arg == "--recovery-seed" && seed.is_none() {
            seed = Some(PathBuf::from(
                raw_args.get(idx + 1).unwrap_or_else(|| usage()),
            ));
            idx += 2;
        } else if arg == "--seed-sha256" && seed_hash.is_none() {
            seed_hash = Some(
                raw_args
                    .get(idx + 1)
                    .and_then(|v| v.to_str())
                    .unwrap_or_else(|| usage())
                    .to_owned(),
            );
            idx += 2;
        } else if arg == "--experiment-preparation" && !preparation {
            preparation = true;
            idx += 1;
        } else if arg == "--experiment-parent" && receipt.is_none() {
            receipt = Some(PathBuf::from(
                raw_args.get(idx + 1).unwrap_or_else(|| usage()),
            ));
            idx += 2;
        } else if arg == "--experimental-codegen-opt" && exp_opt.is_none() {
            exp_opt = Some(
                raw_args
                    .get(idx + 1)
                    .and_then(|v| v.to_str())
                    .unwrap_or_else(|| usage())
                    .to_owned(),
            );
            idx += 2;
        } else if arg == "--experimental-codegen-regalloc" && exp_regalloc.is_none() {
            exp_regalloc = Some(
                raw_args
                    .get(idx + 1)
                    .and_then(|v| v.to_str())
                    .unwrap_or_else(|| usage())
                    .to_owned(),
            );
            idx += 2;
        } else if arg == "--experimental-witness-out" && exp_witness_out.is_none() {
            exp_witness_out = Some(PathBuf::from(
                raw_args.get(idx + 1).unwrap_or_else(|| usage()),
            ));
            idx += 2;
        } else if arg == "--experimental-fault-inject" && exp_fault.is_none() {
            exp_fault = Some(
                raw_args
                    .get(idx + 1)
                    .and_then(|v| v.to_str())
                    .unwrap_or_else(|| usage())
                    .to_owned(),
            );
            idx += 2;
        } else if arg == "--experimental-cache-dir" && exp_cache_dir.is_none() {
            exp_cache_dir = Some(PathBuf::from(
                raw_args.get(idx + 1).unwrap_or_else(|| usage()),
            ));
            idx += 2;
        } else if arg == "--experimental-fn-cache" && exp_fn_cache_dir.is_none() {
            exp_fn_cache_dir = Some(PathBuf::from(
                raw_args.get(idx + 1).unwrap_or_else(|| usage()),
            ));
            idx += 2;
        } else if arg == "--experimental-fn-cache-forbid-emit" && !exp_fn_cache_forbid_emit {
            exp_fn_cache_forbid_emit = true;
            idx += 1;
        } else if arg == "--experimental-parallel-threads" && exp_parallel_threads.is_none() {
            let raw_t = raw_args
                .get(idx + 1)
                .and_then(|v| v.to_str())
                .unwrap_or_else(|| usage());
            let parsed = raw_t.parse::<usize>().unwrap_or_else(|_| {
                eprintln!("gen-next.experiment: bad --experimental-parallel-threads `{raw_t}`");
                std::process::exit(2);
            });
            exp_parallel_threads = Some(parsed);
            idx += 2;
        } else if arg == "--target" {
            let Some(val) = raw_args.get(idx + 1).and_then(|v| v.to_str()) else {
                usage();
            };
            explicit_target = true;
            target = TargetFormat::parse(val).unwrap_or_else(|e| {
                eprintln!("gen-next: {e}");
                std::process::exit(2);
            });
            idx += 2;
        } else if arg.to_string_lossy().starts_with("--") {
            usage();
        } else {
            positional.push(arg.clone());
            idx += 1;
        }
    }
    let recovery = match (seed, seed_hash) {
        (None, None) => None,
        (Some(path), Some(hash)) => Some(
            RecoverySeed::new(path, hash, target, no_cache).unwrap_or_else(|e| {
                eprintln!("gen-next.seed: {e}");
                std::process::exit(2)
            }),
        ),
        _ => usage(),
    };
    let any_exp_codegen = exp_opt.is_some()
        || exp_regalloc.is_some()
        || exp_witness_out.is_some()
        || exp_fault.is_some()
        || exp_cache_dir.is_some()
        || exp_fn_cache_dir.is_some()
        || exp_fn_cache_forbid_emit
        || exp_parallel_threads.is_some();
    let codegen_exp = if any_exp_codegen {
        if build_generator || recovery.is_some() || target != TargetFormat::ElfAarch64 {
            eprintln!("gen-next.experiment: codegen experiment requires Spark linux-arm64 without recovery or build-generator");
            std::process::exit(2);
        }
        let (Some(opt_level), Some(regalloc_algorithm)) = (exp_opt, exp_regalloc) else {
            eprintln!("gen-next.experiment: requires both --experimental-codegen-opt and --experimental-codegen-regalloc");
            std::process::exit(2);
        };
        if !matches!(opt_level.as_str(), "none" | "speed")
            || !matches!(regalloc_algorithm.as_str(), "backtracking" | "single_pass")
        {
            eprintln!("gen-next.experiment: opt_level/regalloc_algorithm not in allowlist");
            std::process::exit(2);
        }
        if no_cache && (exp_cache_dir.is_some() || exp_fn_cache_dir.is_some()) {
            eprintln!(
                "gen-next.experiment: --no-cache cannot be combined with --experimental-cache-dir or --experimental-fn-cache"
            );
            std::process::exit(2);
        }
        if let Some(ref p) = exp_fn_cache_dir {
            if !p.is_absolute() {
                eprintln!("gen-next.experiment: --experimental-fn-cache must be absolute");
                std::process::exit(2);
            }
        } else if exp_fn_cache_forbid_emit {
            eprintln!("gen-next.experiment: --experimental-fn-cache-forbid-emit requires --experimental-fn-cache");
            std::process::exit(2);
        }
        if let Some(ref p) = exp_witness_out {
            if !p.is_absolute() {
                eprintln!("gen-next.experiment: --experimental-witness-out must be absolute");
                std::process::exit(2);
            }
        }
        if let Some(ref p) = exp_cache_dir {
            if !p.is_absolute() {
                eprintln!("gen-next.experiment: --experimental-cache-dir must be absolute");
                std::process::exit(2);
            }
        }
        if let Some(t) = exp_parallel_threads {
            if !matches!(t, 1 | 2 | 4) {
                eprintln!(
                    "gen-next.experiment: --experimental-parallel-threads must be in {{1, 2, 4}}"
                );
                std::process::exit(2);
            }
        }
        let fault_inject = match exp_fault {
            None => None,
            Some(spec) => {
                let Some((k, i)) = spec.split_once(':') else {
                    eprintln!("gen-next.experiment: bad --experimental-fault-inject");
                    std::process::exit(2);
                };
                let kind = match k {
                    "opt_level" => ace_aac_bridge::FaultKind::OptLevel,
                    "regalloc_algorithm" => ace_aac_bridge::FaultKind::RegallocAlgorithm,
                    _ => {
                        eprintln!("gen-next.experiment: unknown fault kind `{k}`");
                        std::process::exit(2);
                    }
                };
                let Ok(unit_index) = i.parse::<usize>() else {
                    eprintln!("gen-next.experiment: bad fault unit index `{i}`");
                    std::process::exit(2);
                };
                Some(ace_aac_bridge::FaultInject { unit_index, kind })
            }
        };
        Some(CodegenExperimentOpts {
            opt_level,
            regalloc_algorithm,
            witness_out: exp_witness_out,
            fault_inject,
            exp_cache_dir,
            fn_cache_dir: exp_fn_cache_dir,
            fn_cache_forbid_emit: exp_fn_cache_forbid_emit,
            parallel_threads: exp_parallel_threads,
        })
    } else {
        None
    };

    if (recovery.is_some() && receipt.is_some()) || (preparation && receipt.is_none()) {
        usage();
    }
    if build_generator {
        if receipt.is_some() || positional.len() < 3 || positional.len() > 4 {
            usage();
        }
        let parent = PathBuf::from(&positional[0]);
        let auto_parser_dir = PathBuf::from(&positional[1]);
        let child = PathBuf::from(&positional[2]);
        let budget_secs: u64 = match positional.get(3) {
            Some(value) => value
                .to_str()
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| usage()),
            None => 900,
        };
        if !parent.is_absolute()
            || !auto_parser_dir.is_absolute()
            || !child.is_absolute()
            || budget_secs == 0
        {
            usage();
        }
        match run_build_generator(
            &parent,
            &auto_parser_dir,
            &child,
            budget_secs,
            target,
            recovery.as_ref(),
        ) {
            Ok(summary) => {
                println!("{summary}");
                return;
            }
            Err((code, detail)) => {
                eprintln!("gen-next {code}: {detail}");
                std::process::exit(1);
            }
        }
    }
    if receipt.is_some() && (!explicit_target || positional.len() != 2) {
        eprintln!("gen-next experiment requires --target linux-arm64 and the default budget");
        std::process::exit(2);
    }
    if positional.len() < 2 || positional.len() > 3 {
        usage();
    }
    let parent = PathBuf::from(&positional[0]);
    let child = PathBuf::from(&positional[1]);
    let budget_secs: u64 = match positional.get(2) {
        Some(value) => value
            .to_str()
            .and_then(|value| value.parse().ok())
            .unwrap_or_else(|| usage()),
        None => 900,
    };
    if !parent.is_absolute() || !child.is_absolute() || budget_secs == 0 {
        usage();
    }
    match run_for_target(
        &parent,
        &child,
        budget_secs,
        entry,
        target,
        no_cache || no_stage_cache,
        recovery.as_ref(),
        receipt.as_deref().map(|file| (file, preparation)),
        codegen_exp.as_ref(),
    ) {
        Ok(summary) => {
            println!("{summary}");
        }
        Err((code, detail)) => {
            eprintln!("gen-next {code}: {detail}");
            std::process::exit(1);
        }
    }
}

fn usage() -> ! {
    eprintln!(
        "usage:\n  gen-next [--target <windows-x64-msvc|linux-arm64>] [--no-cache] <parent-prep-dir> <child-output-dir> [run-budget-secs [--compiler-entry]]\n  gen-next --build-generator [--target <windows-x64-msvc|linux-arm64>] <parent-prep-dir> <auto-parser-dir> <child-output-dir> [run-budget-secs]\n  Windows recovery on either command: --no-cache --recovery-seed <absolute-compiler.exe> --seed-sha256 <digest>; the parent directory supplies native services only"
    );
    std::process::exit(2);
}

#[cfg_attr(not(test), allow(dead_code))]
fn run(
    parent: &Path,
    child: &Path,
    budget_secs: u64,
    entry: Entry,
) -> Result<String, (&'static str, String)> {
    run_for_target(
        parent,
        child,
        budget_secs,
        entry,
        TargetFormat::host_default(),
        false,
        None,
        None,
        None,
    )
}

fn admit_parent_compile(
    parent: &Path,
    bridge_digest: blake3::Hash,
    recovery: Option<&RecoverySeed>,
) -> Result<PathBuf, (&'static str, String)> {
    if let Some(seed) = recovery {
        use ace_aac_gen1_conformance::preparation_cache as pc;
        if !ace_aac_gen1_conformance::WINDOWS_MSVC {
            return Err((
                "gen-next.seed",
                "Windows recovery requires a native MSVC host".into(),
            ));
        }
        seed.validate().map_err(|e| ("gen-next.seed", e))?;
        let tools = std::fs::read_to_string(parent.join(TOOLS_MANIFEST))
            .map_err(|e| ("gen-next.services", e.to_string()))?;
        let manifest = pc::parse_tools_manifest(&tools).map_err(|e| ("gen-next.services", e))?;
        if !manifest.mode.as_deref().is_some_and(pc::is_public_mode)
            || manifest.bridge.protocol.as_deref() != Some(pc::BRIDGE_PROTOCOL)
            || manifest.worker.protocol.as_deref() != Some(pc::WORKER_PROTOCOL)
            || manifest.bridge.digest != bridge_digest.to_hex().as_str()
        {
            return Err((
                "gen-next.services",
                "invalid recovery service identity or protocol".into(),
            ));
        }
        pc::validate_tools_dir(parent, None, None).map_err(|e| ("gen-next.services", e))?;
        return Ok(seed.path.clone());
    }
    let manifest_path = parent.join(COMPILE_MANIFEST);
    let text = std::fs::read_to_string(&manifest_path).map_err(|e| {
        (
            "gen-next.preparation",
            format!("read {manifest_path:?}: {e}"),
        )
    })?;
    let lines: Vec<&str> = text.lines().collect();
    let is_gen_next_child = !text.starts_with("exp1:")
        && lines.len() >= 10
        && lines.iter().any(|l| l.starts_with("link-receipt="))
        && lines.iter().any(|l| l.starts_with("bridge-source="))
        && lines.iter().any(|l| l.starts_with("abc="));
    if !is_gen_next_child {
        return ace_aac_gen1_conformance::admit_compile_from(parent)
            .map_err(|detail| ("gen-next.preparation", detail));
    }
    let expected_fp = ace_aac_gen1_conformance::compile_fingerprint()
        .to_hex()
        .to_string();
    if lines.first().copied() != Some(expected_fp.as_str()) {
        return Err((
            "gen-next.preparation",
            "parent child compile.manifest fingerprint differs from current subject".into(),
        ));
    }
    if lines.get(3).copied() != Some(bridge_digest.to_hex().as_str()) {
        return Err((
            "gen-next.preparation",
            "parent child compile.manifest bridge digest differs from tools.manifest".into(),
        ));
    }
    let expected_fm = format!(
        "frontend_mode={}",
        ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED
    );
    if !lines.iter().any(|l| *l == expected_fm)
        || !lines.iter().any(|l| *l == "handwritten_syntax_files=0")
    {
        return Err((
            "gen-next.preparation",
            "parent child compile.manifest lacks generated-auto-av / handwritten_syntax_files=0"
                .into(),
        ));
    }
    let compile_exe = parent.join(COMPILE_EXE);
    let bytes = std::fs::read(&compile_exe)
        .map_err(|e| ("gen-next.preparation", format!("read {compile_exe:?}: {e}")))?;
    let digest = ace_aac_gen1_conformance::host_tool_digest(&bytes)
        .map_err(|e| ("gen-next.preparation", format!("{compile_exe:?}: {e}")))?;
    if lines.get(1).copied() != Some(digest.to_hex().as_str()) {
        return Err((
            "gen-next.preparation",
            "parent child compile executable digest differs from compile.manifest".into(),
        ));
    }
    if ace_aac_gen1_conformance::WINDOWS_MSVC {
        ace_aac_gen1_conformance::pe::verify_compiler_generation(
            parent,
            &lines,
            &bytes,
            bridge_digest,
        )
        .map_err(|e| ("gen-next.preparation", e))?;
    }
    Ok(compile_exe)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn prepared_tools(
    parent: &Path,
    recovery: Option<&RecoverySeed>,
) -> Result<(PathBuf, blake3::Hash, PathBuf, String), (&'static str, String)> {
    let bridge_exe = parent.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    // Admit parent identities from the preparation manifests.
    let tools_manifest = parent.join(ace_aac_gen1_conformance::TOOLS_MANIFEST);
    if recovery.is_none()
        && std::fs::read_to_string(parent.join(COMPILE_MANIFEST))
            .is_ok_and(|text| text.starts_with("exp1:"))
    {
        let _ = ace_aac_gen1_conformance::admit_compile_from(parent)
            .map_err(|detail| ("gen-next.preparation", detail))?;
    }
    let tools = std::fs::read_to_string(&tools_manifest).map_err(|e| {
        (
            "gen-next.preparation",
            format!("read {tools_manifest:?}: {e}"),
        )
    })?;
    let bridge_digest = digest_file(&bridge_exe)
        .map_err(|e| ("gen-next.preparation", format!("read {bridge_exe:?}: {e}")))?;
    let mut identity = tools.lines();
    if identity.next() != Some("ace-aac-bridge")
        || identity.next() != Some(bridge_digest.to_hex().as_str())
    {
        return Err((
            "gen-next.preparation",
            format!("{bridge_exe:?} identity differs from {tools_manifest:?}"),
        ));
    }
    let compile = admit_parent_compile(parent, bridge_digest, recovery)?;
    Ok((bridge_exe, bridge_digest, compile, tools))
}

fn subject_std_modules(target: TargetFormat) -> Vec<(String, String)> {
    let mut union_sources: Vec<String> = ace_aac_gen1_conformance::gen1_modules()
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    union_sources.push(ace_aac_gen1_conformance::GEN1_MAIN_SOURCE.to_string());
    union_sources.push(ace_aac_gen1_conformance::COMPILE_DRIVER_SOURCE.to_string());
    let union_refs: Vec<&str> = union_sources.iter().map(String::as_str).collect();
    collect_reachable_std_modules(&union_refs, target)
}

fn run_for_target(
    parent: &Path,
    child: &Path,
    budget_secs: u64,
    entry: Entry,
    target: TargetFormat,
    no_cache: bool,
    recovery: Option<&RecoverySeed>,
    receipt: Option<(&Path, bool)>,
    codegen_exp: Option<&CodegenExperimentOpts>,
) -> Result<String, (&'static str, String)> {
    if recovery.is_some() && receipt.is_some() {
        return Err((
            "gen-next.experiment",
            "experiment parent cannot be combined with recovery seed".into(),
        ));
    }
    if recovery.is_some() && !no_cache {
        return Err((
            "gen-next.seed",
            "recovery cannot use a generation cache".into(),
        ));
    }
    let budget = Duration::from_secs(budget_secs);
    if target != TargetFormat::host_default() {
        return Err((
            "gen-next.target",
            "generation requires the matching native host for child validation".into(),
        ));
    }
    let sys_target = match target {
        TargetFormat::PeX64 => "Windows",
        TargetFormat::ElfAarch64 => "Linux",
    };

    let allow_exp_cache = codegen_exp
        .as_ref()
        .and_then(|c| c.exp_cache_dir.as_ref())
        .is_some();
    let experiment = receipt
        .map(|(file, preparation)| {
            experiment::Chain::admit(
                parent,
                child,
                file,
                target,
                no_cache,
                allow_exp_cache,
                entry,
                preparation,
            )
        })
        .transpose()?;
    let (bridge_exe, bridge_digest, compile, tools) = match &experiment {
        None => prepared_tools(parent, recovery)?,
        Some(chain) => {
            let bridge = chain.bridge();
            let digest =
                digest_file(&bridge).map_err(|e| ("gen-next.experiment", e.to_string()))?;
            (bridge, digest, parent.join("compiler.elf"), String::new())
        }
    };
    let compile_digest = digest_file(&compile)
        .map_err(|e| ("gen-next.preparation", format!("read {compile:?}: {e}")))?;

    // Materialize the whole subject S with entry source zero, followed by
    // sorted module stems, including the canonical synthesized sources.
    create_child_output(child).map_err(|e| ("gen-next.output", format!("{child:?}: {e}")))?;
    let seed_record = recovery
        .map(|seed| seed.verify_compiler(child, budget))
        .transpose()?;
    let project = child.join("s-project");
    std::fs::create_dir(&project).map_err(|e| ("gen-next.io", e.to_string()))?;
    let mut inventory: Vec<String> = Vec::new();
    let (subject, main_source) = match entry {
        Entry::Boot => (ace_aac_gen1_conformance::gen1_modules(), GEN1_MAIN_SOURCE),
        Entry::Compiler => (
            ace_aac_gen1_conformance::gen1_compile_modules(),
            COMPILE_DRIVER_SOURCE,
        ),
    };
    for (stem, source) in subject {
        // The project inventory uses bare module stems.
        let module = stem.strip_suffix(".at").unwrap_or(&stem).to_string();
        if target == TargetFormat::ElfAarch64 && module == "ct_domains_win" {
            continue;
        }
        std::fs::write(project.join(format!("{module}.at")), source.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(module);
    }
    // The subject tree imports the frozen standard library (`std.bytes`,
    // `std.text`, `std.conv`, `std.file`, `std.path`, `std.sysplat_*`,
    // `std.syscommon`, ...). Materialize the exact transitive `std.*` closure
    // reachable from the full subject `S` (union of Boot + Compile entries so
    // Boot and Compiler children share one identical `bridge-stdlib` identity
    // required by `aac-cert`).
    let std_dir = project.join("std");
    std::fs::create_dir_all(&std_dir).map_err(|e| ("gen-next.io", e.to_string()))?;
    for (module, source) in subject_std_modules(target) {
        std::fs::write(std_dir.join(format!("{module}.at")), source.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(format!("std/{module}"));
    }
    std::fs::write(project.join("main.at"), main_source.as_bytes())
        .map_err(|e| ("gen-next.io", e.to_string()))?;
    inventory.sort();
    inventory.insert(0, "main".to_string());
    let inventory_text = inventory.join("\n");
    let project_inputs = read_project_inputs(&project, &inventory)
        .map_err(|e| ("gen-next.io", format!("hash project inputs: {e}")))?;

    let entry_tag = match entry {
        Entry::Boot => "boot",
        Entry::Compiler => "compiler",
    };
    let cache_dir = if no_cache {
        None
    } else {
        std::env::var_os("ACE_GEN_NEXT_CACHE_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let seed_dir = if no_cache || codegen_exp.is_some() {
        None
    } else {
        std::env::var_os("ACE_GEN_NEXT_SEED_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };

    // 1. Parent-generation Auto compiler over the whole S, project mode.
    let stage1_key = digest_parts(
        "gen-next.stage1.abc.v1",
        [
            compile_digest.as_bytes().as_slice(),
            project_inputs.source.as_bytes().as_slice(),
            project_inputs.grammar.as_bytes().as_slice(),
            project_inputs.stdlib.as_bytes().as_slice(),
            entry_tag.as_bytes(),
            target.target_platform().as_bytes(),
        ],
    )
    .to_hex()
    .to_string();
    let (abc, compile_ms) = if let Some(ref cache_root) = cache_dir {
        if let Some(cached_abc) = load_stage1_cache(cache_root, &stage1_key) {
            write_stage1_outputs(child, &cached_abc)
                .map_err(|e| ("gen-next.io", format!("write cached stage1 outputs: {e}")))?;
            eprintln!(
                "[gen-next] stage1 cache-hit key={stage1_key} abc={}B",
                cached_abc.len()
            );
            (cached_abc, 0)
        } else if let Some(seed_abc) = seed_dir
            .as_deref()
            .and_then(|seed| load_verified_seed(seed, &compile_digest, &project_inputs))
        {
            if let Err(e) = store_stage1_cache(cache_root, &stage1_key, &seed_abc) {
                eprintln!("[gen-next] stage1 seed cache-store skipped: {e}");
            }
            write_stage1_outputs(child, &seed_abc)
                .map_err(|e| ("gen-next.io", format!("write seed stage1 outputs: {e}")))?;
            eprintln!(
                "[gen-next] stage1 seed-hit key={stage1_key} from={}",
                seed_dir.as_ref().unwrap().display()
            );
            (seed_abc, 0)
        } else {
            let (abc, compile_ms) = compile_project(
                &compile,
                &project,
                &inventory_text,
                child,
                budget,
                sys_target,
            )?;
            if let Err(e) = store_stage1_cache(cache_root, &stage1_key, &abc) {
                eprintln!("[gen-next] stage1 cache-store skipped: {e}");
            } else {
                eprintln!(
                    "[gen-next] stage1 cache-store key={stage1_key} abc={}B",
                    abc.len()
                );
            }
            (abc, compile_ms)
        }
    } else {
        // Only the admitted cold parent may use the separate preparation window.
        // Keep the original budget for the Bridge, Boot and compiler smoke probe.
        let compile_budget = experiment
            .as_ref()
            .map_or(budget, experiment::Chain::parent_budget);
        compile_project(
            &compile,
            &project,
            &inventory_text,
            child,
            compile_budget,
            sys_target,
        )?
    };
    if project_inputs
        != read_project_inputs(&project, &inventory)
            .map_err(|e| ("gen-next.io", format!("recheck project inputs: {e}")))?
        || digest_file(&compile).map_err(|e| ("gen-next.io", e.to_string()))? != compile_digest
        || digest_file(&bridge_exe).map_err(|e| ("gen-next.io", e.to_string()))? != bridge_digest
    {
        return Err((
            "gen-next.identity",
            "project or admitted tools changed during compilation".into(),
        ));
    }

    if experiment.is_some() {
        experiment::check_report(child, abc.len())?;
    }

    // 2. Bridge exchange — the 1051 machine-backend service.
    let bridge_started = std::time::Instant::now();
    let decoded =
        ace_av_core::abc::decode_abc(&abc).map_err(|e| ("gen-next.abc", format!("{e:?}")))?;
    let module = decoded.module;
    let (expected_schema, mut mode) = ace_aac_gen1_conformance::native_bridge_route_module(&module)
        .ok_or_else(|| {
            (
                "gen-next.abc",
                format!("unsupported ABC family: {}", module.profile),
            )
        })?;
    if target == TargetFormat::ElfAarch64 && mode == ace_aac_bridge::Mode::NativeCollections {
        mode = ace_aac_bridge::Mode::NativeHostedCollections;
    }
    let domains = match target {
        TargetFormat::PeX64 => ace_aac_bridge::Domains::windows(mode),
        TargetFormat::ElfAarch64 => ace_aac_bridge::Domains::spark(mode).ok_or_else(|| {
            (
                "gen-next.bridge",
                format!("unsupported Spark bridge mode: {mode:?}"),
            )
        })?,
    };
    let passes_tag = match target {
        TargetFormat::PeX64 => b"project;system=Windows;typed=1;artifact=mir+abc".as_slice(),
        TargetFormat::ElfAarch64 => b"project;system=Linux;typed=1;artifact=mir+abc".as_slice(),
    };
    let lang_nonce = match (target, entry) {
        (TargetFormat::ElfAarch64, Entry::Boot) => ace_aac_gen1_conformance::boot_wide_exit_nonce(),
        _ => 0,
    };
    let exp_isa_identity_digest = match codegen_exp {
        Some(opts) => Some(
            ace_native::gen1_codegen::Config::new(&opts.opt_level, &opts.regalloc_algorithm)
                .map_err(|e| ("gen-next.experiment", e))?
                .identity()
                .digest(),
        ),
        None => None,
    };
    let passes_hash = match exp_isa_identity_digest.as_deref() {
        Some(isa_digest) => digest_parts(
            "aac-gen-next passes exp v1",
            [
                compile_digest.as_bytes().as_slice(),
                passes_tag,
                expected_schema.as_bytes(),
                isa_digest.as_bytes(),
                b"mir_rules=off",
            ],
        ),
        None => digest_parts(
            "aac-gen-next passes v1",
            [
                compile_digest.as_bytes().as_slice(),
                passes_tag,
                expected_schema.as_bytes(),
            ],
        ),
    };
    let inputs = ace_aac_bridge::InputIdentity {
        source: *project_inputs.source.as_bytes(),
        grammar: *project_inputs.grammar.as_bytes(),
        passes: passes_hash.into(),
        stdlib: *project_inputs.stdlib.as_bytes(),
        dependencies: digest_parts(
            "aac-gen-next dependencies v1",
            [
                bridge_digest.as_bytes().as_slice(),
                include_bytes!("../../../../Cargo.lock").as_slice(),
                domains.build.as_bytes(),
                domains.host.as_bytes(),
                domains.target.as_bytes(),
                domains.abi.as_bytes(),
                domains.execution.as_bytes(),
            ],
        )
        .into(),
    };
    let request_digest = digest_parts(
        "aac-gen-next request v1",
        [
            inputs.source.as_slice(),
            inputs.grammar.as_slice(),
            inputs.passes.as_slice(),
            inputs.stdlib.as_slice(),
            inputs.dependencies.as_slice(),
            blake3::hash(&abc).as_bytes().as_slice(),
            &lang_nonce.to_le_bytes(),
        ],
    );
    let request = ace_aac_bridge::Request {
        id: request_digest.as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains,
        inputs,
        owner: if module.owner.module.is_empty() {
            "aac1054.gen-next".to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: budget.as_millis().min(u128::from(u32::MAX)) as u32,
            lang_nonce,
            ..Default::default()
        },
        capabilities: module.capabilities.clone(),
        external_provider: None,
        globals: module
            .globals
            .iter()
            .map(|global| ace_aac_bridge::WireGlobal {
                name: global.name.clone(),
                ty: global.ty,
                mutable: global.mutable,
            })
            .collect(),
        initializers: module.init.clone(),
    };
    let stage2_key = digest_parts(
        "gen-next.stage2.bridge.v1",
        [
            request_digest.as_bytes().as_slice(),
            bridge_digest.as_bytes().as_slice(),
        ],
    )
    .to_hex()
    .to_string();
    let mut codegen_record: Option<serde_json::Value> = None;
    let (unit_specs, wrapper_symbol, runtime, bytes) = if let Some(exp_opts) = codegen_exp {
        let isa_digest = exp_isa_identity_digest.as_deref().expect("isa digest");
        let rt_libs = ace_aac_gen1_conformance::native_runtime_libraries(
            ace_aac_bridge::NativeRuntime::Collections,
        )
        .map_err(|detail| ("gen-next.link", detail))?;
        if let Some(chain) = &experiment {
            chain.check_runtime(&rt_libs)?;
        }
        let rt_b3 = match rt_libs.first() {
            Some(lib) => {
                let raw = std::fs::read(lib).map_err(|e| ("gen-next.link", e.to_string()))?;
                blake3::hash(&raw).to_hex().to_string()
            }
            None => "none".to_owned(),
        };
        let abc_b3 = blake3::hash(&abc).to_hex().to_string();
        let purpose = format!("gen-next-{entry_tag}");
        let exp_stage2_key = digest_parts(
            "gen-next.stage2.bridge.exp.v1",
            [
                request_digest.as_bytes().as_slice(),
                bridge_digest.as_bytes().as_slice(),
                rt_b3.as_bytes(),
                isa_digest.as_bytes(),
                purpose.as_bytes(),
            ],
        )
        .to_hex()
        .to_string();
        let expect_cache = Stage2ExpExpectation {
            key: exp_stage2_key.clone(),
            purpose: purpose.clone(),
            abc_blake3: abc_b3.clone(),
            request_digest: request_digest.to_hex().to_string(),
            bridge_digest: bridge_digest.to_hex().to_string(),
            runtime_identity: rt_b3.clone(),
            isa_identity_blake3: isa_digest.to_string(),
            opt_level: exp_opts.opt_level.clone(),
            regalloc_algorithm: exp_opts.regalloc_algorithm.clone(),
        };
        let mut cache_hit = false;
        let cached_opt = if !no_cache {
            exp_opts
                .exp_cache_dir
                .as_deref()
                .and_then(|root| match load_stage2_exp_cache(root, &expect_cache) {
                    Ok(v) => Some(v),
                    Err(reason) => {
                        eprintln!(
                            "[gen-next] stage2-exp cache-refused key={exp_stage2_key} reason={reason}"
                        );
                        None
                    }
                })
        } else {
            None
        };
        if let Some(hit) = cached_opt {
            cache_hit = true;
            eprintln!(
                "[gen-next] stage2-exp cache-hit key={exp_stage2_key} units={} bytes={}",
                hit.units.len(),
                hit.bytes.len()
            );
            codegen_record = Some(serde_json::json!({
                "opt_level": exp_opts.opt_level,
                "regalloc_algorithm": exp_opts.regalloc_algorithm,
                "mir_rules_version": "off",
                "isa_identity_blake3": isa_digest,
                "readback_units_blake3": hit.readback_units_blake3,
                "collection_units": hit.collection_units,
                "non_applicable_objects": hit.non_applicable_objects,
                "stage2_cache_hit": cache_hit,
                "stage2_cache_key": exp_stage2_key,
                "witness_blake3": hit.witness_blake3,
            }));
            (hit.units, hit.wrapper_symbol, hit.runtime, hit.bytes)
        } else {
            let cfg = ace_aac_bridge::ExperimentConfig {
                schema: ace_aac_bridge::experiment::EXPERIMENT_CONFIG_SCHEMA.into(),
                purpose: purpose.clone(),
                target: ace_aac_bridge::experiment::SPARK_TARGET.into(),
                abi: ace_aac_bridge::experiment::COLLECTIONS_ABI.into(),
                mode,
                opt_level: exp_opts.opt_level.clone(),
                regalloc_algorithm: exp_opts.regalloc_algorithm.clone(),
                mir_rules_version: ace_aac_bridge::experiment::MIR_RULES_OFF.into(),
                bridge_blake3: bridge_digest.to_hex().to_string(),
                tool_digest: compile_digest.to_hex().to_string(),
                runtime_blake3: rt_b3.clone(),
                fault_inject: exp_opts.fault_inject.clone(),
                fn_cache: exp_opts
                    .fn_cache_dir
                    .as_ref()
                    .map(|dir| ace_aac_bridge::FnCacheConfig {
                        cache_dir: dir.to_string_lossy().into_owned(),
                        max_bytes: ace_aac_bridge::DEFAULT_FN_CACHE_MAX_BYTES,
                        forbid_emit: exp_opts.fn_cache_forbid_emit,
                    }),
                parallel_threads: exp_opts.parallel_threads,
            };
            let cfg_path = child.join("exp-codegen-config.json");
            let wit_path = child.join("exp-codegen-witness.json");
            let cfg_hash = cfg
                .write_noclobber(&cfg_path)
                .map_err(|e| ("gen-next.experiment", e.to_string()))?;
            let bridge = ace_aac_bridge::Client::new(&bridge_exe)
                .map_err(|e| ("gen-next.bridge", e.to_string()))?;
            let (response, bytes, witness) = bridge
                .run_experiment(&request, &abc, &cfg_path, cfg_hash, &wit_path)
                .map_err(|e| ("gen-next.bridge", e.to_string()))?;
            let ace_aac_bridge::Outcome::Objects {
                units,
                wrapper,
                runtime,
                ..
            } = response.outcome
            else {
                return Err((
                    "gen-next.bridge",
                    format!("experimental bridge rejected: {:?}", response.outcome),
                ));
            };
            let wit_bytes = std::fs::read(&wit_path).map_err(|e| ("gen-next.io", e.to_string()))?;
            let wit_b3 = blake3::hash(&wit_bytes).to_hex().to_string();
            if let Some(ref dest) = exp_opts.witness_out {
                if dest.exists() {
                    return Err((
                        "gen-next.experiment",
                        format!("witness output already exists: {}", dest.display()),
                    ));
                }
                if let Some(parent_dir) = dest.parent() {
                    std::fs::create_dir_all(parent_dir)
                        .map_err(|e| ("gen-next.io", e.to_string()))?;
                }
                std::fs::write(dest, &wit_bytes).map_err(|e| ("gen-next.io", e.to_string()))?;
            }
            let unit_triples: Vec<(String, u32, String)> = units
                .iter()
                .map(|u| {
                    (
                        u.symbol.clone(),
                        u.len,
                        blake3::Hash::from(u.hash).to_hex().to_string(),
                    )
                })
                .collect();
            let unit_specs: Vec<(String, u32)> =
                units.into_iter().map(|u| (u.symbol, u.len)).collect();
            let rb_units_b3 = witness
                .readback
                .as_ref()
                .map(|r| r.units_blake3.clone())
                .unwrap_or_default();
            if !no_cache {
                if let Some(ref exp_cache_root) = exp_opts.exp_cache_dir {
                    let stored = Stage2ExpRecord {
                        schema: STAGE2_EXP_SCHEMA.into(),
                        key: exp_stage2_key.clone(),
                        purpose: purpose.clone(),
                        abc_blake3: abc_b3.clone(),
                        request_digest: request_digest.to_hex().to_string(),
                        bridge_digest: bridge_digest.to_hex().to_string(),
                        runtime_identity: rt_b3.clone(),
                        isa_identity_blake3: isa_digest.to_string(),
                        opt_level: exp_opts.opt_level.clone(),
                        regalloc_algorithm: exp_opts.regalloc_algorithm.clone(),
                        readback_units_blake3: rb_units_b3.clone(),
                        collection_units: witness.collection_units.len(),
                        non_applicable_objects: witness.non_applicable_objects.len(),
                        witness_blake3: wit_b3.clone(),
                        units: unit_triples,
                        wrapper_symbol: wrapper.symbol.clone(),
                        wrapper_len: wrapper.len,
                        wrapper_blake3: blake3::Hash::from(wrapper.hash).to_hex().to_string(),
                        runtime,
                        bytes_blake3: blake3::hash(&bytes).to_hex().to_string(),
                    };
                    if let Err(e) = store_stage2_exp_cache(exp_cache_root, &stored, &bytes) {
                        eprintln!("[gen-next] stage2-exp cache-store skipped: {e}");
                    } else {
                        eprintln!(
                            "[gen-next] stage2-exp cache-store key={exp_stage2_key} units={} bytes={}",
                            unit_specs.len(),
                            bytes.len()
                        );
                    }
                }
            }
            codegen_record = Some(serde_json::json!({
                "opt_level": exp_opts.opt_level,
                "regalloc_algorithm": exp_opts.regalloc_algorithm,
                "mir_rules_version": "off",
                "isa_identity_blake3": isa_digest,
                "readback_units_blake3": rb_units_b3,
                "collection_units": witness.collection_units.len(),
                "non_applicable_objects": witness.non_applicable_objects.len(),
                "stage2_cache_hit": cache_hit,
                "stage2_cache_key": exp_stage2_key,
                "witness_blake3": wit_b3,
            }));
            (unit_specs, wrapper.symbol, runtime, bytes)
        }
    } else if let Some(ref cache_root) = cache_dir {
        if let Some(cached) = load_stage2_cache(cache_root, &stage2_key) {
            eprintln!(
                "[gen-next] stage2 cache-hit key={stage2_key} units={} bytes={}",
                cached.units.len(),
                cached.bytes.len()
            );
            (
                cached.units,
                cached.wrapper_symbol,
                cached.runtime,
                cached.bytes,
            )
        } else {
            let bridge = ace_aac_bridge::Client::new(&bridge_exe)
                .map_err(|e| ("gen-next.bridge", e.to_string()))?;
            let (response, bytes) = bridge
                .run(&request, &abc)
                .map_err(|e| ("gen-next.bridge", e.to_string()))?;
            let ace_aac_bridge::Outcome::Objects {
                units,
                wrapper,
                runtime,
                ..
            } = response.outcome
            else {
                return Err((
                    "gen-next.bridge",
                    format!("not an object bundle: {:?}", response.outcome),
                ));
            };
            let unit_specs: Vec<(String, u32)> =
                units.into_iter().map(|u| (u.symbol, u.len)).collect();
            if let Err(e) = store_stage2_cache(
                cache_root,
                &stage2_key,
                &unit_specs,
                &wrapper.symbol,
                runtime,
                &bytes,
            ) {
                eprintln!("[gen-next] stage2 cache-store skipped: {e}");
            } else {
                eprintln!(
                    "[gen-next] stage2 cache-store key={stage2_key} units={} bytes={}",
                    unit_specs.len(),
                    bytes.len()
                );
            }
            (unit_specs, wrapper.symbol, runtime, bytes)
        }
    } else {
        let bridge = ace_aac_bridge::Client::new(&bridge_exe)
            .map_err(|e| ("gen-next.bridge", e.to_string()))?;
        let (response, bytes) = bridge
            .run(&request, &abc)
            .map_err(|e| ("gen-next.bridge", e.to_string()))?;
        let ace_aac_bridge::Outcome::Objects {
            units,
            wrapper,
            runtime,
            ..
        } = response.outcome
        else {
            return Err((
                "gen-next.bridge",
                format!("not an object bundle: {:?}", response.outcome),
            ));
        };
        let unit_specs: Vec<(String, u32)> = units.into_iter().map(|u| (u.symbol, u.len)).collect();
        (unit_specs, wrapper.symbol, runtime, bytes)
    };
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::new();
    for (symbol, len) in unit_specs {
        let Some((unit, rest)) = remaining.split_at_checked(len as usize) else {
            return Err(("gen-next.bridge", "truncated object bundle".into()));
        };
        objects.push(ace_native::link_driver::ObjectInput {
            name: symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }

    let bridge_ms = bridge_started.elapsed().as_millis();
    // 3. Link the child-generation native image (PE32+ on Windows, static ELF64 on Spark ARM64).
    let link_started = std::time::Instant::now();
    let libraries = ace_aac_gen1_conformance::native_runtime_libraries(runtime)
        .map_err(|detail| ("gen-next.link", detail))?;
    if let Some(chain) = &experiment {
        chain.check_runtime(&libraries)?;
    }
    let runtime_identity = match libraries.first() {
        Some(library) => {
            let bytes = std::fs::read(library).map_err(|e| ("gen-next.link", e.to_string()))?;
            blake3::hash(&bytes).to_hex().to_string()
        }
        None => "none".to_owned(),
    };
    let mut experimental_link = None;
    let (staged_exe_path, staged_receipt_path) = match target {
        TargetFormat::PeX64 => {
            let image = ace_native::link_driver::link_only_with_stack(
                &objects,
                remaining,
                &wrapper_symbol,
                &child.join("link"),
                &libraries,
                "aac1054-gen-next",
                ace_native::link_driver::COMPILER_STACK_RESERVE,
            )
            .map_err(|e| ("gen-next.link", format!("{e:?}")))?;
            verify_child_pe(&image.exe_path)?;
            (image.exe_path, image.receipt_path)
        }
        TargetFormat::ElfAarch64 => {
            let runtime_archive = libraries.first().ok_or_else(|| {
                (
                    "gen-next.link",
                    "ACE_AAC_COLLECTIONS_LIB required for Spark ARM64 hosted ELF link".into(),
                )
            })?;
            let link_dir = child.join("link");
            let staged_elf = link_dir.join("aac1054-gen-next.elf");
            let elf_link = ace_native::link_driver::link_aarch64_hosted_elf(
                &objects,
                remaining,
                &link_dir,
                runtime_archive,
                &staged_elf,
            )
            .map_err(|e| ("gen-next.link", format!("{e:?}")))?;
            let elf_bytes =
                std::fs::read(&elf_link.exe_path).map_err(|e| ("gen-next.io", e.to_string()))?;
            ace_aac_gen1_conformance::elf::verify_declared_elf_runtime(&elf_bytes)
                .map_err(|e| ("gen-next.elf-audit", e))?;
            if experiment.is_some() {
                experimental_link = Some(experiment::checked_link(
                    &elf_link,
                    &elf_bytes,
                    &runtime_identity,
                    &objects,
                    remaining,
                )?);
            }
            (elf_link.exe_path, elf_link.receipt_path)
        }
    };
    let link_ms = link_started.elapsed().as_millis();
    // Validate the entry before making its image and identity manifest visible.
    let probe_started = std::time::Instant::now();
    let (target_exe, manifest_name, fingerprint, validation) = match entry {
        Entry::Boot => {
            let (target_exe, manifest_name) = if recovery.is_some() {
                ("aac1054-gen2.exe", "gen2.manifest")
            } else {
                boot_child_names(parent)
            };
            (
                target_exe,
                manifest_name,
                ace_aac_gen1_conformance::gen1_fingerprint(),
                format!(
                    "boot-exit={}",
                    check_boot_image(&staged_exe_path, budget, target)?
                ),
            )
        }
        Entry::Compiler => {
            let validation = check_compiler_image(
                &staged_exe_path,
                &child.join("compiler-smoke"),
                budget,
                sys_target,
            )?;
            if experiment.is_none() {
                carry_compiler_tools(parent, child, &tools)?;
            }
            (
                COMPILE_EXE,
                COMPILE_MANIFEST,
                ace_aac_gen1_conformance::compile_fingerprint(),
                format!("compiler-smoke={validation}"),
            )
        }
    };
    if let Some(chain) = experiment {
        let probe_ms = probe_started.elapsed().as_millis();
        let object_bytes = bytes.len();
        let checked = experiment::Checked {
            abc: &abc,
            project: &project_inputs,
            link: experimental_link
                .ok_or_else(|| ("gen-next.experiment", "missing ELF audit".into()))?,
            validation: &validation,
        };
        let receipt_sha256 = if let Some(cg) = codegen_record {
            chain.publish_with_codegen(
                child,
                &staged_exe_path,
                &staged_receipt_path,
                &inventory_text,
                checked,
                cg,
            )?
        } else {
            chain.publish(
                child,
                &staged_exe_path,
                &staged_receipt_path,
                &inventory_text,
                checked,
            )?
        };
        return Ok(format!(
            "experiment {entry_tag} {validation} compile_ms={compile_ms} bridge_ms={bridge_ms} link_ms={link_ms} probe_ms={probe_ms} object_bytes={object_bytes} receipt_sha256={receipt_sha256}"
        ));
    }
    let child_exe = child.join(target_exe);
    let child_bytes =
        std::fs::read(&staged_exe_path).map_err(|e| ("gen-next.io", e.to_string()))?;
    let child_digest = blake3::hash(&child_bytes);
    let child_sha256 = sha256_hex(&child_bytes);
    let abc_sha256 = sha256_hex(&abc);
    let link_digest =
        digest_file(&staged_receipt_path).map_err(|e| ("gen-next.io", e.to_string()))?;
    let manifest = format!(
        "{}\n{}\n{}\n{}\n{}\nlink-receipt={}\n{}\nbridge-source={}\nbridge-grammar={}\nbridge-passes={}\nbridge-stdlib={}\nbridge-dependencies={}\nabc={}\ntarget={}\nabc-sha256={}\nimage-sha256={}\nfrontend_mode={}\nhandwritten_syntax_files=0",
        fingerprint,
        child_digest,
        compile_digest,
        bridge_digest,
        runtime_identity,
        link_digest,
        validation,
        blake3::Hash::from(request.inputs.source),
        blake3::Hash::from(request.inputs.grammar),
        blake3::Hash::from(request.inputs.passes),
        blake3::Hash::from(request.inputs.stdlib),
        blake3::Hash::from(request.inputs.dependencies),
        blake3::hash(&abc),
        target.target_platform(),
        abc_sha256,
        child_sha256,
        ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED,
    );
    let staged_manifest = staged_receipt_path.with_extension(manifest_name);
    std::fs::write(&staged_manifest, manifest).map_err(|e| ("gen-next.io", e.to_string()))?;
    let candidate = ace_native::link_driver::PeLink {
        exe_path: staged_exe_path,
        receipt_path: staged_manifest,
    };
    ace_native::link_driver::publish_products(&candidate, &child_exe, &child.join(manifest_name))
        .map_err(|e| ("gen-next.publish", format!("{e:?}")))?;

    let mut gen_manifest = serde_json::json!({
        "schema": "aac-gen-next/1",
        "target": target.target_platform(),
        "entry": entry_tag,
        "frontend_mode": ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED,
        "handwritten_syntax_files": 0,
        "child_exe": target_exe,
        "parent_compiler_digest": compile_digest.to_hex().to_string(),
        "bridge_digest": bridge_digest.to_hex().to_string(),
        "runtime_identity": runtime_identity,
        "source_digest": project_inputs.source.to_hex().to_string(),
        "grammar_digest": project_inputs.grammar.to_hex().to_string(),
        "stdlib_digest": project_inputs.stdlib.to_hex().to_string(),
        "s_abc_bytes": abc.len(),
        "s_abc_blake3": blake3::hash(&abc).to_hex().to_string(),
        "s_abc_sha256": abc_sha256,
        "image_bytes": child_bytes.len(),
        "image_blake3": child_digest.to_hex().to_string(),
        "image_sha256": child_sha256,
        "objects": objects.len(),
        "validation": validation,
        "timings_ms": {
            "compile": compile_ms,
            "bridge": bridge_ms,
            "link": link_ms,
        },
    });
    if let Some(record) = seed_record {
        gen_manifest["recovery_seed"] = record;
    }
    let gen_manifest_bytes =
        serde_json::to_vec_pretty(&gen_manifest).map_err(|e| ("gen-next.io", e.to_string()))?;
    write_atomic(&child.join("generation.manifest"), &gen_manifest_bytes)
        .map_err(|e| ("gen-next.io", e.to_string()))?;

    Ok(format!(
        "gen-next {validation}: target={} compile_ms={compile_ms} bridge_ms={bridge_ms} link_ms={link_ms} abc={}B abc_sha256={abc_sha256} image={}B image_sha256={child_sha256} objects={} child={}",
        target.target_platform(),
        abc.len(),
        child_bytes.len(),
        objects.len(),
        child_exe.display(),
    ))
}

fn verify_child_pe(path: &Path) -> Result<(), (&'static str, String)> {
    let image = std::fs::read(path).map_err(|e| ("gen-next.io", e.to_string()))?;
    ace_aac_gen1_conformance::pe::verify_amd64_executable(&image)
        .map_err(|e| ("gen-next.pe-audit", e))?;
    ace_aac_gen1_conformance::pe::verify_declared_runtime_imports(&image)
        .map_err(|e| ("gen-next.pe-audit", e))?;
    Ok(())
}

fn boot_child_names(parent: &Path) -> (&'static str, &'static str) {
    if parent
        .join(ace_aac_gen1_conformance::DRIVER_MANIFEST)
        .is_file()
    {
        ("aac1054-gen2.exe", "gen2.manifest")
    } else {
        ("aac1054-gen3.exe", "gen3.manifest")
    }
}

fn compile_project(
    exe: &Path,
    project: &Path,
    inventory: &str,
    output: &Path,
    budget: Duration,
    sys_target: &str,
) -> Result<(Vec<u8>, u128), (&'static str, String)> {
    let started = std::time::Instant::now();
    let report = output.join("compile-report.txt");
    let abc = output.join("s.abc");
    let mut cmd = Command::new(exe);
    // The stage driver also exposes CT, replay and fault controls. Give
    // this invocation only its selected project compiler environment.
    cmd.env_clear();
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    cmd.current_dir(project)
        // These are RUNNER budgets for the parent compiler's own execution
        // (the A2X runtime meters the driver's list/call work in work units,
        // and the semantic lane meters its own fuel in steps). Measured
        // 2026-11-24 on the paged S (1,619,040B in 67 modules): 64 MiB WU
        // exhausts in ~1s, and the project load reaches the per-module
        // admission refusal after 316s at 2 GiB steps / 2 TiB WU. The frozen
        // 1044 contract budgets still govern the programs the driver
        // COMPILES; these knobs only size the driver's own observation
        // window (plan §5/r57-r58 already record that distinction).
        .env("A2X_RT_BUDGET", "2199023255552")
        .env("AAC1047_STEPS", "2000000000")
        .env("AAC1047_PROJECT", project)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_SYS_TARGET", sys_target)
        .env("AAC1047_INVENTORY", inventory)
        .env("AAC1047_OUTPUT", &report)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc);
    let run = run_command_capture(cmd, TreeScope::ProcessTree, Some(budget))
        .map_err(|e| ("gen-next.compile", e.to_string()))?;
    let compile_ms = started.elapsed().as_millis();
    if !matches!(run.kind, ExitKind::Success) {
        return Err((
            "gen-next.compile",
            format!(
                "compiler exited {:?} after {compile_ms}ms: {}",
                run.kind,
                run.stderr_lossy().unwrap_or_default()
            ),
        ));
    }
    let report = std::fs::read_to_string(report).map_err(|error| {
        let stdout = run.stdout_lossy().unwrap_or_default();
        let stderr = run.stderr_lossy().unwrap_or_default();
        let code = match (error.kind(), stdout.trim()) {
            (std::io::ErrorKind::NotFound, "trap:Budget") => "gen-next.resource",
            (std::io::ErrorKind::NotFound, _) => "gen-next.compile",
            _ => "gen-next.io",
        };
        (
            code,
            format!(
                "read compile report after {compile_ms}ms: {error}; stdout={:?}; stderr={:?}",
                stdout.trim(),
                stderr.trim()
            ),
        )
    })?;
    let bytes = match std::fs::read(abc) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err((
                "gen-next.refused",
                format!("no ABC produced; report head: {}", report.trim_end()),
            ));
        }
        Err(e) => return Err(("gen-next.io", format!("read ABC: {e}"))),
    };
    if report.trim_end() != format!("MIR aac.base-mir/1 {}", bytes.len()) {
        return Err((
            "gen-next.report",
            "compile report does not bind the produced ABC length".into(),
        ));
    }
    Ok((bytes, compile_ms))
}

fn check_boot_image(
    image: &Path,
    budget: Duration,
    target: TargetFormat,
) -> Result<i32, (&'static str, String)> {
    let mut spec = auto_tool_execution::ExecutionSpec::new([std::ffi::OsStr::new(image)]);
    spec.tree_scope = TreeScope::ProcessTree;
    let result = auto_tool_execution::run_bounded(
        &spec,
        &auto_tool_execution::BoundedPolicy {
            exec_deadline: budget,
            cleanup_deadline: std::time::Duration::from_secs(5),
            stdout_cap: Some(4096),
            stderr_cap: Some(4096),
        },
    )
    .map_err(|e| ("gen-next.run", e.to_string()))?;
    let raw_code = match result.kind {
        ExitKind::Success => 0,
        ExitKind::Failure(code) => code,
        other => return Err(("gen-next.run", format!("unexpected exit kind {other:?}"))),
    };
    let exit_code = match target {
        TargetFormat::PeX64 => raw_code,
        TargetFormat::ElfAarch64 => ace_aac_gen1_conformance::decode_boot_exit(
            raw_code,
            result.stderr.as_deref().unwrap_or_default(),
            ace_aac_gen1_conformance::boot_wide_exit_nonce(),
        ),
    };
    check_boot_exit(exit_code)?;
    Ok(exit_code)
}

const COMPILER_SMOKE_SOURCE: &str = "fn main() int { return 42 }\n";

fn check_compiler_image(
    image: &Path,
    smoke: &Path,
    budget: Duration,
    sys_target: &str,
) -> Result<blake3::Hash, (&'static str, String)> {
    use ace_av_core::contract::{ExecOutcome, Value, MIR_DATA_SCHEMA};
    use ace_av_core::mir::OwnerScope;

    std::fs::create_dir(smoke).map_err(|e| ("gen-next.compiler-smoke", e.to_string()))?;
    std::fs::write(smoke.join("main.at"), COMPILER_SMOKE_SOURCE)
        .map_err(|e| ("gen-next.compiler-smoke", e.to_string()))?;
    let bytes = compile_project(image, smoke, "main", smoke, budget, sys_target)?.0;
    let decoded = ace_av_core::decode_abc(&bytes)
        .map_err(|error| ("gen-next.compiler-smoke", format!("{error:?}")))?;
    let owner = OwnerScope {
        schema: MIR_DATA_SCHEMA.into(),
        module: "app.main".into(),
    };
    let checked = ace_av_core::verify_abc(decoded, &owner)
        .map_err(|error| ("gen-next.compiler-smoke", format!("{error:?}")))?;
    let (outcome, _) = ace_av_core::execute(&checked, &Default::default(), &Default::default());
    if !matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ) {
        return Err((
            "gen-next.compiler-smoke",
            format!("expected 42, observed {outcome:?}"),
        ));
    }
    Ok(blake3::hash(&bytes))
}

fn carry_compiler_tools(
    parent: &Path,
    output: &Path,
    manifest: &str,
) -> Result<(), (&'static str, String)> {
    use ace_aac_gen1_conformance::BRIDGE_EXE;

    let mut entries = manifest.lines();
    for (label, file) in [("ace-aac-bridge", BRIDGE_EXE), ("gen1-worker", WORKER_EXE)] {
        let kind = entries.next();
        let digest = entries.next();
        if kind != Some(label) || entries.next().is_none() {
            return Err((
                "gen-next.preparation",
                format!("missing prepared {label} identity"),
            ));
        }
        let bytes = std::fs::read(parent.join(file))
            .map_err(|e| ("gen-next.preparation", e.to_string()))?;
        if digest != Some(blake3::hash(&bytes).to_hex().as_str()) {
            return Err((
                "gen-next.preparation",
                format!("prepared {label} digest differs"),
            ));
        }
        let dst = output.join(file);
        std::fs::write(&dst, bytes).map_err(|e| ("gen-next.io", e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| ("gen-next.io", e.to_string()))?;
        }
    }
    std::fs::write(output.join(TOOLS_MANIFEST), manifest)
        .map_err(|e| ("gen-next.io", e.to_string()))?;
    let scalar_manifest_path = parent.join("scalar-trap.manifest");
    if scalar_manifest_path.is_file() {
        let expected_digest = std::fs::read_to_string(&scalar_manifest_path)
            .map_err(|e| ("gen-next.preparation", e.to_string()))?;
        let lib_bytes = std::fs::read(parent.join("ace_typed_entry_runtime.lib"))
            .map_err(|e| ("gen-next.preparation", e.to_string()))?;
        if expected_digest.trim() != blake3::hash(&lib_bytes).to_hex().as_str() {
            return Err((
                "gen-next.preparation",
                "prepared ace_typed_entry_runtime.lib digest differs".to_string(),
            ));
        }
        std::fs::write(output.join("ace_typed_entry_runtime.lib"), lib_bytes)
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        std::fs::write(output.join("scalar-trap.manifest"), expected_digest)
            .map_err(|e| ("gen-next.io", e.to_string()))?;
    }
    Ok(())
}

fn create_child_output(child: &Path) -> std::io::Result<()> {
    if let Some(parent) = child.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir(child)
}

fn digest_file(path: &Path) -> std::io::Result<blake3::Hash> {
    Ok(blake3::hash(&std::fs::read(path)?))
}

fn framed_part(hash: &mut blake3::Hasher, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn digest_parts<'a>(domain: &str, parts: impl IntoIterator<Item = &'a [u8]>) -> blake3::Hash {
    let mut hash = blake3::Hasher::new_derive_key(domain);
    for part in parts {
        framed_part(&mut hash, part);
    }
    hash.finalize()
}

#[derive(PartialEq, Eq)]
struct ProjectInputs {
    source: blake3::Hash,
    grammar: blake3::Hash,
    stdlib: blake3::Hash,
}

fn read_project_inputs(project: &Path, inventory: &[String]) -> std::io::Result<ProjectInputs> {
    let mut source = blake3::Hasher::new_derive_key("aac-gen-next project v1");
    let mut stdlib = blake3::Hasher::new_derive_key("aac-gen-next stdlib v1");
    let mut generated_grammar: std::collections::BTreeMap<String, Vec<u8>> =
        std::collections::BTreeMap::new();
    let mut semantic_frontend_generated = false;
    for module in inventory {
        if ace_aac_gen1_conformance::certification::is_handwritten_syntax_module_name(module) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ERR_HANDWRITTEN_ISOLATION: forbidden handwritten syntax module {module}"),
            ));
        }
        let bytes = std::fs::read(project.join(format!("{module}.at")))?;
        let hash = if module.starts_with("std/") {
            &mut stdlib
        } else {
            &mut source
        };
        framed_part(hash, module.as_bytes());
        framed_part(hash, &bytes);
        let file_name = format!("{module}.at");
        if ace_aac_gen1_conformance::certification::FRONTEND_FIVE_MODULES
            .contains(&file_name.as_str())
        {
            generated_grammar.insert(file_name, bytes.clone());
        }
        if module == "semantic_frontend" {
            let text = String::from_utf8_lossy(&bytes);
            if text.contains(ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED) {
                semantic_frontend_generated = true;
            }
        }
    }
    if generated_grammar.len()
        != ace_aac_gen1_conformance::certification::FRONTEND_FIVE_MODULES.len()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "missing generated grammar module(s): found {}/{}",
                generated_grammar.len(),
                ace_aac_gen1_conformance::certification::FRONTEND_FIVE_MODULES.len()
            ),
        ));
    }
    if !semantic_frontend_generated {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "semantic_frontend.at does not declare generated-auto-av",
        ));
    }
    let mut grammar_hasher = blake3::Hasher::new_derive_key("aac-gen-next generated-grammar v2");
    for (name, bytes) in &generated_grammar {
        framed_part(&mut grammar_hasher, name.as_bytes());
        framed_part(&mut grammar_hasher, bytes);
    }
    Ok(ProjectInputs {
        source: source.finalize(),
        grammar: grammar_hasher.finalize(),
        stdlib: stdlib.finalize(),
    })
}

/// Pure Auto CLI entry compiled directly by `Gen{k}` `aac1053-compile.exe`
/// alongside the 10 read-only `auto-parser-auto` modules (zero `ace-core`,
/// zero `a2x-rust`, zero `rustc`). Uses chunked UTF-8 I/O so arbitrary-size
/// grammars (293 KiB+) and 5-module outputs (904 KiB+) work without hitting
/// per-list element limits or recursion caps.
const APA_CLI_MAIN_SOURCE: &str = r#"use app.grammar_frontend_gen.inspect_grammar_and_overlays
use app.grammar_frontend_gen.generate_aace_frontend_from_sources
use app.grammar_frontend_gen.gx_sha256_str
use app.grammar_frontend_gen.gx_blake3_str
use app.gx_crypto.gx_join
use std.env.get
use std.bytes.decode_utf8
use std.syscommon.read_region_bytes
use std.syscommon.encode_into
use std.syscommon.str_bytes_len
use std.syscommon.min_i
use std.sysplat_lnx.OPEN_READ
use std.sysplat_lnx.OPEN_WRITE
use std.sysplat_lnx.OPEN_CREATE
use std.sysplat_lnx.OPEN_TRUNCATE
use std.sysplat_lnx.buf_alloc
use std.sysplat_lnx.buf_free
use std.sysplat_lnx.pf_open
use std.sysplat_lnx.pf_read_some
use std.sysplat_lnx.pf_write_some
use std.sysplat_lnx.pf_flush
use std.sysplat_lnx.pf_close

fn is_utf8_cont(b int) bool {
    return b >= 128 && b < 192
}

fn utf8_lead_len(b int) int {
    if (b < 128) { return 1 }
    if (b < 224) { return 2 }
    if (b < 240) { return 3 }
    return 4
}

fn apa_read_file(path Str) Str {
    let h = pf_open(path, OPEN_READ())
    if (h <= 0) { return "" }
    let region = buf_alloc(16384)
    if (region < 0) {
        let _c = pf_close(h)
        return ""
    }
    var parts = List<Str>.new()
    var carry = List<int>.new()
    var done = 0
    for (done == 0) {
        let n = pf_read_some(h, region, 0, 16384)
        if (n <= 0) {
            done = 1
        } else {
            var chunk = List<int>.new()
            var ci = 0
            for (ci < carry.len()) {
                chunk.push(carry.get(ci))
                ci = ci + 1
            }
            carry = List<int>.new()
            if (read_region_bytes(region, 0, n, chunk) != 0) {
                done = -1
            } else {
                let clen = chunk.len()
                var split = clen
                var back = clen - 1
                var steps = 0
                for (back >= 0 && steps < 4 && is_utf8_cont(chunk.get(back))) {
                    back = back - 1
                    steps = steps + 1
                }
                if (back >= 0 && steps < 4) {
                    let need = utf8_lead_len(chunk.get(back))
                    if (clen - back < need) {
                        split = back
                    }
                }
                var k = split
                for (k < clen) {
                    carry.push(chunk.get(k))
                    k = k + 1
                }
                for (chunk.len() > split) {
                    let _drop = chunk.remove(chunk.len() - 1)
                }
                let dec = decode_utf8(chunk)
                is dec {
                    Some(s) -> { parts.push(s) }
                    None -> { done = -1 }
                }
            }
        }
    }
    if (done >= 0 && carry.len() > 0) {
        let dec = decode_utf8(carry)
        is dec {
            Some(s) -> { parts.push(s) }
            None -> { done = -1 }
        }
    }
    let _f = buf_free(region)
    let _c = pf_close(h)
    if (done < 0) { return "" }
    return gx_join(parts, parts.len())
}

fn apa_write_file(path Str, content Str) int {
    let h = pf_open(path, OPEN_WRITE() | OPEN_CREATE() | OPEN_TRUNCATE())
    if (h <= 0) { return -1 }
    let region = buf_alloc(32768)
    if (region < 0) {
        let _c = pf_close(h)
        return -1
    }
    let total = content.len()
    var ci = 0
    var status = 0
    for (ci < total && status == 0) {
        let stop = min_i(total, ci + 8000)
        let seg = content.slice(ci, stop).clone()
        let n = str_bytes_len(seg.clone())
        let _enc = encode_into(seg, region, 0)
        var wrote = 0
        for (wrote < n && status == 0) {
            let w = pf_write_some(h, region, wrote, n - wrote)
            if (w <= 0) { status = -1 } else { wrote = wrote + w }
        }
        ci = stop
    }
    let fl = pf_flush(h)
    let fr = buf_free(region)
    let cl = pf_close(h)
    if (status != 0 || fl < 0 || fr < 0 || cl < 0) { return -1 }
    return 0
}

fn main() int {
    let mode = get("APA_MODE")
    let in_path = get("APA_INPUT")
    let out_path = get("APA_OUTPUT")
    let input = apa_read_file(in_path)
    var res = ""
    if (mode == "inspect") {
        res = inspect_grammar_and_overlays(input)
    } else if (mode == "emit") {
        res = generate_aace_frontend_from_sources(input)
    } else if (mode == "sha256") {
        res = gx_sha256_str(input)
    } else if (mode == "blake3") {
        res = gx_blake3_str(input)
    } else {
        return 2
    }
    if (apa_write_file(out_path, res) != 0) { return 3 }
    return 0
}
"#;

/// PLAN-1508 (M8 A2): Directly compile the 10 read-only pure Auto modules of
/// `auto-parser-auto` into a standalone Spark Linux ARM64 static ELF64 using
/// the admitted `Gen{k}` `aac1053-compile.exe` + `ace-aac-bridge` + `ld.lld`
/// (zero `ace-core`, zero `a2x-rust`, zero `rustc`).
fn run_build_generator(
    parent: &Path,
    auto_parser_dir: &Path,
    child: &Path,
    budget_secs: u64,
    target: TargetFormat,
    recovery: Option<&RecoverySeed>,
) -> Result<String, (&'static str, String)> {
    if target != TargetFormat::host_default() {
        return Err((
            "gen-next.generator",
            "generator smoke verification requires a matching host".into(),
        ));
    }
    let (sys_target, filename, build_path, image_kind) = match target {
        TargetFormat::PeX64 => (
            "Windows",
            "auto-parser-auto.exe",
            "aac-direct-native-pe64",
            "pe",
        ),
        TargetFormat::ElfAarch64 => (
            "Linux",
            "auto-parser-auto.elf",
            ace_aac_gen1_conformance::certification::DIRECT_AAC_GENERATOR_BUILD_PATH,
            "elf",
        ),
    };
    let cli = match target {
        TargetFormat::PeX64 => {
            APA_CLI_MAIN_SOURCE.replace("use std.sysplat_lnx.", "use std.sysplat_win.")
        }
        TargetFormat::ElfAarch64 => APA_CLI_MAIN_SOURCE.to_owned(),
    };
    let budget = Duration::from_secs(budget_secs);
    let bridge_exe = parent.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    let tools_manifest = parent.join(ace_aac_gen1_conformance::TOOLS_MANIFEST);
    let tools = std::fs::read_to_string(&tools_manifest).map_err(|e| {
        (
            "gen-next.preparation",
            format!("read {tools_manifest:?}: {e}"),
        )
    })?;
    let bridge_digest = digest_file(&bridge_exe)
        .map_err(|e| ("gen-next.preparation", format!("read {bridge_exe:?}: {e}")))?;
    let mut identity = tools.lines();
    if identity.next() != Some("ace-aac-bridge")
        || identity.next() != Some(bridge_digest.to_hex().as_str())
    {
        return Err((
            "gen-next.preparation",
            format!("{bridge_exe:?} identity differs from {tools_manifest:?}"),
        ));
    }
    let compile = admit_parent_compile(parent, bridge_digest, recovery)?;
    let compile_bytes =
        std::fs::read(&compile).map_err(|e| ("gen-next.preparation", e.to_string()))?;
    let compile_digest = blake3::hash(&compile_bytes);
    let compile_sha256 = sha256_hex(&compile_bytes);

    let src_root = auto_parser_dir.join("bootstrap/auto-parser-auto");
    create_child_output(child).map_err(|e| ("gen-next.output", format!("{child:?}: {e}")))?;
    let seed_record = recovery
        .map(|seed| seed.verify_compiler(child, budget))
        .transpose()?;
    let project = child.join("apa-project");
    std::fs::create_dir(&project).map_err(|e| ("gen-next.io", e.to_string()))?;

    let mut inventory = Vec::new();
    let mut src_hashes = std::collections::BTreeMap::new();
    for file in ace_aac_gen1_conformance::certification::PURE_AUTO_GENERATOR_FILES {
        let path = src_root.join(file);
        let src = std::fs::read_to_string(&path)
            .map_err(|e| ("gen-next.io", format!("read {}: {e}", path.display())))?;
        if src.contains('\r') {
            return Err(("gen-next.generator", format!("{file} must be LF-only")));
        }
        if src.contains("use std.") {
            return Err((
                "gen-next.generator",
                format!("{file} must have zero std.* imports"),
            ));
        }
        src_hashes.insert(file.to_owned(), sha256_hex(src.as_bytes()));
        let module = file.strip_suffix(".at").unwrap_or(file).to_owned();
        std::fs::write(project.join(file), src.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(module);
    }
    let generator_source_sha256 =
        ace_aac_gen1_conformance::certification::canonical_map_sha256(&src_hashes);

    let std_dir = project.join("std");
    std::fs::create_dir_all(&std_dir).map_err(|e| ("gen-next.io", e.to_string()))?;
    for (module, source) in collect_reachable_std_modules(&[&cli], target) {
        std::fs::write(std_dir.join(format!("{module}.at")), source.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(format!("std/{module}"));
    }
    std::fs::write(project.join("main.at"), cli.as_bytes())
        .map_err(|e| ("gen-next.io", e.to_string()))?;
    inventory.sort();
    inventory.insert(0, "main".to_string());
    let inventory_text = inventory.join("\n");

    let mut source_hasher = blake3::Hasher::new_derive_key("aac-gen-next apa-source v1");
    let mut stdlib_hasher = blake3::Hasher::new_derive_key("aac-gen-next apa-stdlib v1");
    for module in &inventory {
        let bytes = std::fs::read(project.join(format!("{module}.at")))
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        let target_hasher = if module.starts_with("std/") {
            &mut stdlib_hasher
        } else {
            &mut source_hasher
        };
        framed_part(target_hasher, module.as_bytes());
        framed_part(target_hasher, &bytes);
    }
    let src_digest = source_hasher.finalize();
    let stdlib_digest = stdlib_hasher.finalize();

    // 1. Direct AAC compilation via Gen{k} `aac1053-compile.exe` (zero ace-core/a2x-rust/rustc).
    let (abc, compile_ms) = compile_project(
        &compile,
        &project,
        &inventory_text,
        child,
        budget,
        sys_target,
    )?;
    let abc_sha256 = sha256_hex(&abc);
    if digest_file(&compile).map_err(|e| ("gen-next.io", e.to_string()))? != compile_digest
        || digest_file(&bridge_exe).map_err(|e| ("gen-next.io", e.to_string()))? != bridge_digest
    {
        return Err((
            "gen-next.identity",
            "generator tools changed during compilation".into(),
        ));
    }

    // 2. Machine-backend lowering via `ace-aac-bridge` (Cranelift target objects).
    let bridge_started = std::time::Instant::now();
    let decoded =
        ace_av_core::abc::decode_abc(&abc).map_err(|e| ("gen-next.abc", format!("{e:?}")))?;
    let module = decoded.module;
    let (expected_schema, mut mode) = ace_aac_gen1_conformance::native_bridge_route_module(&module)
        .ok_or_else(|| {
            (
                "gen-next.abc",
                format!("unsupported ABC family: {}", module.profile),
            )
        })?;
    if mode == ace_aac_bridge::Mode::NativeCollections {
        mode = ace_aac_bridge::Mode::NativeHostedCollections;
    }
    let domains = match target {
        TargetFormat::PeX64 => ace_aac_bridge::Domains::windows(mode),
        TargetFormat::ElfAarch64 => ace_aac_bridge::Domains::spark(mode).ok_or_else(|| {
            (
                "gen-next.bridge",
                format!("unsupported Spark bridge mode: {mode:?}"),
            )
        })?,
    };
    let passes = format!("project;system={sys_target};typed=1;artifact=mir+abc");
    let grammar_digest = digest_parts(
        "aac-gen-next apa-grammar v1",
        [generator_source_sha256.as_bytes()],
    );
    let inputs = ace_aac_bridge::InputIdentity {
        source: *src_digest.as_bytes(),
        grammar: *grammar_digest.as_bytes(),
        passes: digest_parts(
            "aac-gen-next apa-passes v1",
            [
                compile_digest.as_bytes().as_slice(),
                passes.as_bytes(),
                expected_schema.as_bytes(),
            ],
        )
        .into(),
        stdlib: *stdlib_digest.as_bytes(),
        dependencies: digest_parts(
            "aac-gen-next apa-dependencies v1",
            [
                bridge_digest.as_bytes().as_slice(),
                include_bytes!("../../../../Cargo.lock").as_slice(),
                domains.build.as_bytes(),
                domains.host.as_bytes(),
                domains.target.as_bytes(),
                domains.abi.as_bytes(),
                domains.execution.as_bytes(),
            ],
        )
        .into(),
    };
    let request_digest = digest_parts(
        "aac-gen-next apa-request v1",
        [
            inputs.source.as_slice(),
            inputs.grammar.as_slice(),
            inputs.passes.as_slice(),
            inputs.stdlib.as_slice(),
            inputs.dependencies.as_slice(),
            blake3::hash(&abc).as_bytes().as_slice(),
        ],
    );
    let request = ace_aac_bridge::Request {
        id: request_digest.as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains,
        inputs,
        owner: if module.owner.module.is_empty() {
            "aac1508.auto-parser-auto".to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: budget.as_millis().min(u128::from(u32::MAX)) as u32,
            ..Default::default()
        },
        capabilities: module.capabilities.clone(),
        external_provider: None,
        globals: module
            .globals
            .iter()
            .map(|global| ace_aac_bridge::WireGlobal {
                name: global.name.clone(),
                ty: global.ty,
                mutable: global.mutable,
            })
            .collect(),
        initializers: module.init.clone(),
    };
    let bridge =
        ace_aac_bridge::Client::new(&bridge_exe).map_err(|e| ("gen-next.bridge", e.to_string()))?;
    let (response, bytes) = bridge
        .run(&request, &abc)
        .map_err(|e| ("gen-next.bridge", e.to_string()))?;
    let ace_aac_bridge::Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = response.outcome
    else {
        return Err((
            "gen-next.bridge",
            format!("not an object bundle: {:?}", response.outcome),
        ));
    };
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::with_capacity(units.len());
    for unit_meta in units {
        let Some((unit, rest)) = remaining.split_at_checked(unit_meta.len as usize) else {
            return Err(("gen-next.bridge", "truncated object bundle".into()));
        };
        objects.push(ace_native::link_driver::ObjectInput {
            name: unit_meta.symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }
    let bridge_ms = bridge_started.elapsed().as_millis();

    // Link only the requested native format. Both branches audit the
    // actual image and run the same independent FIPS 180-4 smoke control.
    let link_started = std::time::Instant::now();
    let libraries = ace_aac_gen1_conformance::native_runtime_libraries(runtime)
        .map_err(|detail| ("gen-next.link", detail))?;
    let link_dir = child.join("link");
    let image = match target {
        TargetFormat::PeX64 => {
            let linked = ace_native::link_driver::link_only_with_stack(
                &objects,
                remaining,
                &wrapper.symbol,
                &link_dir,
                &libraries,
                "aac-gen-next-auto-parser",
                ace_native::link_driver::COMPILER_STACK_RESERVE,
            )
            .map_err(|e| ("gen-next.link", format!("{e:?}")))?;
            verify_child_pe(&linked.exe_path)?;
            linked.exe_path
        }
        TargetFormat::ElfAarch64 => {
            let runtime_archive = libraries.first().ok_or_else(|| {
                (
                    "gen-next.link",
                    "ACE_AAC_COLLECTIONS_LIB required for Spark ARM64 hosted ELF link".into(),
                )
            })?;
            let linked = ace_native::link_driver::link_aarch64_hosted_elf(
                &objects,
                remaining,
                &link_dir,
                runtime_archive,
                &link_dir.join(filename),
            )
            .map_err(|e| ("gen-next.link", format!("{e:?}")))?;
            let bytes =
                std::fs::read(&linked.exe_path).map_err(|e| ("gen-next.io", e.to_string()))?;
            ace_aac_gen1_conformance::elf::verify_declared_elf_runtime(&bytes)
                .map_err(|e| ("gen-next.elf-audit", e))?;
            linked.exe_path
        }
    };
    let image_bytes = std::fs::read(&image).map_err(|e| ("gen-next.io", e.to_string()))?;
    let link_ms = link_started.elapsed().as_millis();

    let smoke_dir = child.join("smoke");
    std::fs::create_dir_all(&smoke_dir).map_err(|e| ("gen-next.io", e.to_string()))?;
    let smoke_in = smoke_dir.join("in.txt");
    let smoke_out = smoke_dir.join("out.txt");
    std::fs::write(&smoke_in, b"abc").map_err(|e| ("gen-next.io", e.to_string()))?;
    let mut smoke_cmd = Command::new(&image);
    smoke_cmd.env_clear();
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        smoke_cmd.env("SystemRoot", system_root);
    }
    smoke_cmd
        .env("APA_MODE", "sha256")
        .env("APA_INPUT", &smoke_in)
        .env("APA_OUTPUT", &smoke_out);
    let smoke_run = run_command_capture(smoke_cmd, TreeScope::ProcessTree, Some(budget))
        .map_err(|e| ("gen-next.generator-smoke", e.to_string()))?;
    if !matches!(smoke_run.kind, ExitKind::Success) {
        return Err((
            "gen-next.generator-smoke",
            format!(
                "auto-parser-auto smoke exited {:?}: {}",
                smoke_run.kind,
                smoke_run.stderr_lossy().unwrap_or_default()
            ),
        ));
    }
    let smoke_digest = std::fs::read_to_string(&smoke_out)
        .map_err(|e| ("gen-next.generator-smoke", e.to_string()))?;
    let expected_sha256_abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    if smoke_digest.trim() != expected_sha256_abc {
        return Err((
            "gen-next.generator-smoke",
            format!(
                "sha256(\"abc\") mismatch: got {:?}, expected {:?}",
                smoke_digest.trim(),
                expected_sha256_abc
            ),
        ));
    }

    let final_image = child.join(filename);
    std::fs::write(&final_image, &image_bytes).map_err(|e| ("gen-next.io", e.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&final_image, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| ("gen-next.io", e.to_string()))?;
    }
    let image_sha256 = sha256_hex(&image_bytes);
    let image_blake3 = blake3::hash(&image_bytes).to_hex().to_string();
    let mut meta = serde_json::json!({
        "schema": "m8.a2.generator-direct-aac-build/1",
        "build_path": build_path,
        "target": target.target_platform(),
        "compiler_exe_sha256": compile_sha256,
        "compiler_exe_blake3": compile_digest.to_hex().to_string(),
        "bridge_digest": bridge_digest.to_hex().to_string(),
        "generator_source_sha256": generator_source_sha256,
        "abc_bytes": abc.len(),
        "abc_sha256": abc_sha256,
        "rustc_invoked": false,
        "a2r_invoked": false,
        "ace_core_invoked": false,
        "timings_ms": {
            "compile": compile_ms,
            "bridge": bridge_ms,
            "link": link_ms,
        },
    });
    if let Some(record) = seed_record {
        meta["recovery_seed"] = record;
    }
    meta[format!("{image_kind}_bytes")] = serde_json::json!(image_bytes.len());
    meta[format!("{image_kind}_sha256")] = serde_json::json!(image_sha256);
    meta[format!("{image_kind}_blake3")] = serde_json::json!(image_blake3);
    meta[match target {
        TargetFormat::PeX64 => "pe_import_audit",
        TargetFormat::ElfAarch64 => "static_elf_audit",
    }] = serde_json::json!(true);
    write_atomic(
        &child.join("generator-build.json"),
        &(serde_json::to_string_pretty(&meta).unwrap() + "\n").into_bytes(),
    )
    .map_err(|e| ("gen-next.io", e.to_string()))?;

    Ok(format!(
        "gen-next --build-generator OK: build_path={} compile_ms={compile_ms} bridge_ms={bridge_ms} link_ms={link_ms} abc={}B abc_sha256={abc_sha256} {image_kind}={}B {image_kind}_sha256={image_sha256} out={}",
        build_path,
        abc.len(),
        image_bytes.len(),
        final_image.display()
    ))
}

/// A module of the Linux platform family (`std.sysplat_lnx`,
/// `std.sysplat_lnx_proc`, ...). The public sys modules select the Windows
/// or the Linux family with `#in sys is current { ... }`, so a Windows-lane
/// project must drop the WHOLE Linux family: keeping one of its members
/// while dropping the one it imports is a `source.module-missing` refusal.
/// (PLAN-1233 split the piped-process helper into `sysplat_lnx_proc`, which
/// the earlier `_lnx` suffix test did not match.)
fn is_linux_platform_module(module: &str) -> bool {
    module.starts_with("sysplat_lnx")
}

fn is_non_windows_platform_module(module: &str) -> bool {
    is_linux_platform_module(module) || module.starts_with("sysplat_mac")
}

fn is_non_linux_platform_module(module: &str) -> bool {
    module.starts_with("sysplat_win") || module.starts_with("sysplat_mac")
}

fn extract_std_module_refs(src: &str, out: &mut std::collections::BTreeSet<String>) {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if &bytes[i..i + 3] == b"std" {
            let prev_is_ident =
                i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_ident {
                let sep_len = if bytes.get(i + 3) == Some(&b'.') {
                    1
                } else if bytes.get(i + 3..i + 5) == Some(b"::") {
                    2
                } else {
                    0
                };
                if sep_len > 0 {
                    let rest = &src[i + 3 + sep_len..];
                    if let Some(after_brace) = rest.strip_prefix('{') {
                        if let Some(end) = after_brace.find('}') {
                            for part in after_brace[..end].split(',') {
                                let t = part.trim();
                                let ident: String = t
                                    .chars()
                                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                                    .collect();
                                if !ident.is_empty() {
                                    out.insert(ident);
                                }
                            }
                        }
                    } else {
                        let ident: String = rest
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect();
                        if !ident.is_empty() {
                            out.insert(ident);
                        }
                    }
                }
            }
        }
        i += 1;
    }
}

fn collect_reachable_std_modules(
    app_sources: &[&str],
    target: TargetFormat,
) -> Vec<(String, String)> {
    let mut catalog: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for (stem, source) in ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .chain(ace_core::source::packages::stdlib_sys_files())
    {
        let module = stem.strip_suffix(".at").unwrap_or(&stem).to_string();
        let drop_module = match target {
            TargetFormat::PeX64 => is_non_windows_platform_module(&module),
            TargetFormat::ElfAarch64 => is_non_linux_platform_module(&module),
        };
        if !drop_module {
            catalog.insert(module, source);
        }
    }
    let mut visited: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut pending: Vec<String> = Vec::new();
    let mut seed_refs = std::collections::BTreeSet::new();
    for src in app_sources {
        extract_std_module_refs(src, &mut seed_refs);
    }
    for name in seed_refs {
        if catalog.contains_key(&name) && visited.insert(name.clone()) {
            pending.push(name);
        }
    }
    while let Some(name) = pending.pop() {
        if let Some(src) = catalog.get(&name) {
            let mut next_refs = std::collections::BTreeSet::new();
            extract_std_module_refs(src, &mut next_refs);
            for dep in next_refs {
                if catalog.contains_key(&dep) && visited.insert(dep.clone()) {
                    pending.push(dep);
                }
            }
        }
    }
    visited
        .into_iter()
        .filter_map(|name| catalog.remove(&name).map(|src| (name, src)))
        .collect()
}

fn check_boot_exit(observed: i32) -> Result<(), (&'static str, String)> {
    let expected = ace_aac_gen1_conformance::expected_boot_reduction();
    if observed != expected {
        return Err((
            "gen-next.boot",
            format!("boot exit {observed} differs from independent reference {expected}"),
        ));
    }
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path)
}

fn write_stage1_outputs(child: &Path, abc: &[u8]) -> std::io::Result<()> {
    std::fs::write(child.join("s.abc"), abc)?;
    std::fs::write(
        child.join("compile-report.txt"),
        format!("MIR aac.base-mir/1 {}\n", abc.len()),
    )
}

fn load_stage1_cache(cache_root: &Path, key: &str) -> Option<Vec<u8>> {
    let dir = cache_root.join("stage1");
    let meta_bytes = std::fs::read(dir.join(format!("{key}.json"))).ok()?;
    let meta: serde_json::Value = serde_json::from_slice(&meta_bytes).ok()?;
    let expected = meta.get("abc_blake3")?.as_str()?;
    let abc = std::fs::read(dir.join(format!("{key}.abc"))).ok()?;
    if blake3::hash(&abc).to_hex().as_str() != expected {
        return None;
    }
    Some(abc)
}

fn store_stage1_cache(cache_root: &Path, key: &str, abc: &[u8]) -> std::io::Result<()> {
    let dir = cache_root.join("stage1");
    let meta = serde_json::json!({
        "abc_blake3": blake3::hash(abc).to_hex().to_string(),
        "abc_len": abc.len(),
    });
    write_atomic(&dir.join(format!("{key}.abc")), abc)?;
    write_atomic(
        &dir.join(format!("{key}.json")),
        serde_json::to_vec_pretty(&meta)
            .map_err(std::io::Error::other)?
            .as_slice(),
    )
}

fn load_verified_seed(
    seed_dir: &Path,
    compile_digest: &blake3::Hash,
    project_inputs: &ProjectInputs,
) -> Option<Vec<u8>> {
    let manifest = std::fs::read_to_string(seed_dir.join("compile.manifest")).ok()?;
    let mut lines = manifest.lines();
    let _fp = lines.next()?;
    let _child_digest = lines.next()?;
    let seed_compile_digest = lines.next()?.trim();
    if seed_compile_digest != compile_digest.to_hex().as_str() {
        return None;
    }
    let mut src_ok = false;
    let mut gram_ok = false;
    let mut std_ok = false;
    let mut abc_expected: Option<&str> = None;
    for line in lines {
        if let Some(v) = line.strip_prefix("bridge-source=") {
            src_ok = v.trim() == project_inputs.source.to_hex().as_str();
        } else if let Some(v) = line.strip_prefix("bridge-grammar=") {
            gram_ok = v.trim() == project_inputs.grammar.to_hex().as_str();
        } else if let Some(v) = line.strip_prefix("bridge-stdlib=") {
            std_ok = v.trim() == project_inputs.stdlib.to_hex().as_str();
        } else if let Some(v) = line.strip_prefix("abc=") {
            abc_expected = Some(v.trim());
        }
    }
    if !(src_ok && gram_ok && std_ok) {
        return None;
    }
    let abc_expected = abc_expected?;
    let seed_abc = std::fs::read(seed_dir.join("s.abc")).ok()?;
    if blake3::hash(&seed_abc).to_hex().as_str() != abc_expected {
        return None;
    }
    Some(seed_abc)
}

struct CachedStage2 {
    units: Vec<(String, u32)>,
    wrapper_symbol: String,
    runtime: ace_aac_bridge::NativeRuntime,
    bytes: Vec<u8>,
}

fn load_stage2_cache(cache_root: &Path, key: &str) -> Option<CachedStage2> {
    let dir = cache_root.join("stage2");
    let meta_bytes = std::fs::read(dir.join(format!("{key}.meta.json"))).ok()?;
    let meta: serde_json::Value = serde_json::from_slice(&meta_bytes).ok()?;
    let expected = meta.get("bytes_blake3")?.as_str()?;
    let wrapper_symbol = meta.get("wrapper_symbol")?.as_str()?.to_string();
    let runtime: ace_aac_bridge::NativeRuntime =
        serde_json::from_value(meta.get("runtime")?.clone()).ok()?;
    let units_arr = meta.get("units")?.as_array()?;
    let mut units = Vec::with_capacity(units_arr.len());
    for item in units_arr {
        let pair = item.as_array()?;
        if pair.len() != 2 {
            return None;
        }
        let sym = pair[0].as_str()?.to_string();
        let len = pair[1].as_u64()? as u32;
        units.push((sym, len));
    }
    let bytes = std::fs::read(dir.join(format!("{key}.bin"))).ok()?;
    if blake3::hash(&bytes).to_hex().as_str() != expected {
        return None;
    }
    Some(CachedStage2 {
        units,
        wrapper_symbol,
        runtime,
        bytes,
    })
}

fn store_stage2_cache(
    cache_root: &Path,
    key: &str,
    units: &[(String, u32)],
    wrapper_symbol: &str,
    runtime: ace_aac_bridge::NativeRuntime,
    bytes: &[u8],
) -> std::io::Result<()> {
    let dir = cache_root.join("stage2");
    let units_json: Vec<serde_json::Value> = units
        .iter()
        .map(|(sym, len)| serde_json::json!([sym, len]))
        .collect();
    let meta = serde_json::json!({
        "units": units_json,
        "wrapper_symbol": wrapper_symbol,
        "runtime": runtime,
        "bytes_blake3": blake3::hash(bytes).to_hex().to_string(),
    });
    write_atomic(&dir.join(format!("{key}.bin")), bytes)?;
    write_atomic(
        &dir.join(format!("{key}.meta.json")),
        serde_json::to_vec_pretty(&meta)
            .map_err(std::io::Error::other)?
            .as_slice(),
    )
}

const STAGE2_EXP_SCHEMA: &str = "gen-next.stage2-exp-cache/1";

#[derive(Clone, Debug)]
struct Stage2ExpExpectation {
    key: String,
    purpose: String,
    abc_blake3: String,
    request_digest: String,
    bridge_digest: String,
    runtime_identity: String,
    isa_identity_blake3: String,
    opt_level: String,
    regalloc_algorithm: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stage2ExpRecord {
    schema: String,
    key: String,
    purpose: String,
    abc_blake3: String,
    request_digest: String,
    bridge_digest: String,
    runtime_identity: String,
    isa_identity_blake3: String,
    opt_level: String,
    regalloc_algorithm: String,
    readback_units_blake3: String,
    collection_units: usize,
    non_applicable_objects: usize,
    witness_blake3: String,
    units: Vec<(String, u32, String)>,
    wrapper_symbol: String,
    wrapper_len: u32,
    wrapper_blake3: String,
    runtime: ace_aac_bridge::NativeRuntime,
    bytes_blake3: String,
}

impl Stage2ExpRecord {
    fn to_json(&self) -> serde_json::Value {
        let units_json: Vec<serde_json::Value> = self
            .units
            .iter()
            .map(|(s, l, b)| serde_json::json!([s, l, b]))
            .collect();
        serde_json::json!({
            "schema": self.schema,
            "key": self.key,
            "purpose": self.purpose,
            "abc_blake3": self.abc_blake3,
            "request_digest": self.request_digest,
            "bridge_digest": self.bridge_digest,
            "runtime_identity": self.runtime_identity,
            "isa_identity_blake3": self.isa_identity_blake3,
            "opt_level": self.opt_level,
            "regalloc_algorithm": self.regalloc_algorithm,
            "readback_units_blake3": self.readback_units_blake3,
            "collection_units": self.collection_units,
            "non_applicable_objects": self.non_applicable_objects,
            "witness_blake3": self.witness_blake3,
            "units": units_json,
            "wrapper_symbol": self.wrapper_symbol,
            "wrapper_len": self.wrapper_len,
            "wrapper_blake3": self.wrapper_blake3,
            "runtime": self.runtime,
            "bytes_blake3": self.bytes_blake3,
        })
    }

    fn from_json(v: &serde_json::Value) -> Result<Self, String> {
        let obj = v
            .as_object()
            .ok_or_else(|| "meta not an object".to_string())?;
        if obj.len() != 20 {
            return Err("unexpected meta field count".into());
        }
        let get_str = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(|x| x.as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!("missing or bad string field `{k}`"))
        };
        let get_u64 = |k: &str| -> Result<u64, String> {
            obj.get(k)
                .and_then(|x| x.as_u64())
                .ok_or_else(|| format!("missing or bad int field `{k}`"))
        };
        let units_arr = obj
            .get("units")
            .and_then(|x| x.as_array())
            .ok_or_else(|| "missing units array".to_string())?;
        let mut units = Vec::with_capacity(units_arr.len());
        for item in units_arr {
            let triple = item
                .as_array()
                .ok_or_else(|| "bad unit entry".to_string())?;
            if triple.len() != 3 {
                return Err("bad unit triple len".into());
            }
            let sym = triple[0]
                .as_str()
                .ok_or_else(|| "bad unit sym".to_string())?
                .to_owned();
            let len = triple[1]
                .as_u64()
                .ok_or_else(|| "bad unit len".to_string())? as u32;
            let b3 = triple[2]
                .as_str()
                .ok_or_else(|| "bad unit b3".to_string())?
                .to_owned();
            units.push((sym, len, b3));
        }
        let runtime: ace_aac_bridge::NativeRuntime = serde_json::from_value(
            obj.get("runtime")
                .cloned()
                .ok_or_else(|| "missing runtime".to_string())?,
        )
        .map_err(|_| "bad runtime".to_string())?;
        Ok(Self {
            schema: get_str("schema")?,
            key: get_str("key")?,
            purpose: get_str("purpose")?,
            abc_blake3: get_str("abc_blake3")?,
            request_digest: get_str("request_digest")?,
            bridge_digest: get_str("bridge_digest")?,
            runtime_identity: get_str("runtime_identity")?,
            isa_identity_blake3: get_str("isa_identity_blake3")?,
            opt_level: get_str("opt_level")?,
            regalloc_algorithm: get_str("regalloc_algorithm")?,
            readback_units_blake3: get_str("readback_units_blake3")?,
            collection_units: get_u64("collection_units")? as usize,
            non_applicable_objects: get_u64("non_applicable_objects")? as usize,
            witness_blake3: get_str("witness_blake3")?,
            units,
            wrapper_symbol: get_str("wrapper_symbol")?,
            wrapper_len: get_u64("wrapper_len")? as u32,
            wrapper_blake3: get_str("wrapper_blake3")?,
            runtime,
            bytes_blake3: get_str("bytes_blake3")?,
        })
    }
}

struct CachedStage2Exp {
    units: Vec<(String, u32)>,
    wrapper_symbol: String,
    runtime: ace_aac_bridge::NativeRuntime,
    bytes: Vec<u8>,
    readback_units_blake3: String,
    collection_units: usize,
    non_applicable_objects: usize,
    witness_blake3: String,
}

fn store_stage2_exp_cache(
    cache_root: &Path,
    record: &Stage2ExpRecord,
    bytes: &[u8],
) -> std::io::Result<()> {
    let dir = cache_root.join("stage2-exp");
    let ledger_dir = cache_root.join("production-ledger");
    let meta_bytes = serde_json::to_vec_pretty(&record.to_json()).map_err(std::io::Error::other)?;
    let ledger = serde_json::json!({
        "schema": "gen-next.stage2-exp-ledger/1",
        "key": record.key,
        "purpose": record.purpose,
        "abc_blake3": record.abc_blake3,
        "request_digest": record.request_digest,
        "bridge_digest": record.bridge_digest,
        "runtime_identity": record.runtime_identity,
        "isa_identity_blake3": record.isa_identity_blake3,
        "meta_blake3": blake3::hash(&meta_bytes).to_hex().to_string(),
        "bytes_blake3": record.bytes_blake3,
        "witness_blake3": record.witness_blake3,
    });
    let ledger_bytes = serde_json::to_vec_pretty(&ledger).map_err(std::io::Error::other)?;
    write_atomic(&dir.join(format!("{}.bin", record.key)), bytes)?;
    write_atomic(&dir.join(format!("{}.meta.json", record.key)), &meta_bytes)?;
    write_atomic(
        &ledger_dir.join(format!("{}.json", record.key)),
        &ledger_bytes,
    )
}

fn load_stage2_exp_cache(
    cache_root: &Path,
    expect: &Stage2ExpExpectation,
) -> Result<CachedStage2Exp, String> {
    let dir = cache_root.join("stage2-exp");
    let ledger_dir = cache_root.join("production-ledger");
    let meta_bytes = std::fs::read(dir.join(format!("{}.meta.json", expect.key)))
        .map_err(|_| "missing meta".to_string())?;
    let ledger_bytes = std::fs::read(ledger_dir.join(format!("{}.json", expect.key)))
        .map_err(|_| "missing independent production ledger".to_string())?;
    let ledger: serde_json::Value =
        serde_json::from_slice(&ledger_bytes).map_err(|_| "bad ledger JSON".to_string())?;
    let meta_val: serde_json::Value =
        serde_json::from_slice(&meta_bytes).map_err(|_| "bad meta JSON".to_string())?;
    let rec = Stage2ExpRecord::from_json(&meta_val)?;
    if rec.schema != STAGE2_EXP_SCHEMA {
        return Err("schema mismatch".into());
    }
    if rec.key != expect.key
        || rec.purpose != expect.purpose
        || rec.abc_blake3 != expect.abc_blake3
        || rec.request_digest != expect.request_digest
        || rec.bridge_digest != expect.bridge_digest
        || rec.runtime_identity != expect.runtime_identity
        || rec.isa_identity_blake3 != expect.isa_identity_blake3
        || rec.opt_level != expect.opt_level
        || rec.regalloc_algorithm != expect.regalloc_algorithm
    {
        return Err("trusted input or key binding mismatch".into());
    }
    let meta_b3 = blake3::hash(&meta_bytes).to_hex().to_string();
    if ledger.get("schema").and_then(|v| v.as_str()) != Some("gen-next.stage2-exp-ledger/1")
        || ledger.get("key").and_then(|v| v.as_str()) != Some(expect.key.as_str())
        || ledger.get("purpose").and_then(|v| v.as_str()) != Some(expect.purpose.as_str())
        || ledger.get("abc_blake3").and_then(|v| v.as_str()) != Some(expect.abc_blake3.as_str())
        || ledger.get("request_digest").and_then(|v| v.as_str())
            != Some(expect.request_digest.as_str())
        || ledger.get("bridge_digest").and_then(|v| v.as_str())
            != Some(expect.bridge_digest.as_str())
        || ledger.get("runtime_identity").and_then(|v| v.as_str())
            != Some(expect.runtime_identity.as_str())
        || ledger.get("isa_identity_blake3").and_then(|v| v.as_str())
            != Some(expect.isa_identity_blake3.as_str())
        || ledger.get("meta_blake3").and_then(|v| v.as_str()) != Some(meta_b3.as_str())
        || ledger.get("bytes_blake3").and_then(|v| v.as_str()) != Some(rec.bytes_blake3.as_str())
        || ledger.get("witness_blake3").and_then(|v| v.as_str())
            != Some(rec.witness_blake3.as_str())
    {
        return Err("independent production ledger mismatch".into());
    }
    let bytes = std::fs::read(dir.join(format!("{}.bin", expect.key)))
        .map_err(|_| "missing payload bin".to_string())?;
    if blake3::hash(&bytes).to_hex().as_str() != rec.bytes_blake3 {
        return Err("payload digest mismatch".into());
    }
    let mut rem = bytes.as_slice();
    let mut units = Vec::with_capacity(rec.units.len());
    for (sym, len, b3) in &rec.units {
        let Some((slice, rest)) = rem.split_at_checked(*len as usize) else {
            return Err(format!("truncated unit `{sym}`"));
        };
        if blake3::hash(slice).to_hex().as_str() != b3 {
            return Err(format!("unit `{sym}` digest mismatch"));
        }
        units.push((sym.clone(), *len));
        rem = rest;
    }
    if rem.len() != rec.wrapper_len as usize
        || blake3::hash(rem).to_hex().as_str() != rec.wrapper_blake3
    {
        return Err("wrapper length or digest mismatch".into());
    }
    Ok(CachedStage2Exp {
        units,
        wrapper_symbol: rec.wrapper_symbol,
        runtime: rec.runtime,
        bytes,
        readback_units_blake3: rec.readback_units_blake3,
        collection_units: rec.collection_units,
        non_applicable_objects: rec.non_applicable_objects,
        witness_blake3: rec.witness_blake3,
    })
}

#[cfg(test)]
#[path = "../../support/pe_fixture.rs"]
mod pe_fixture;

#[cfg(test)]
mod tests {
    #[test]
    fn recovery_rejects_cache_wrong_target_foreign_image_and_tamper() {
        use super::{sha256_hex, RecoverySeed, TargetFormat};
        let root = ace_aac_gen1_conformance::scratch("recovery-seed");
        let path = root.join("seed.exe");
        let pe = super::pe_fixture::synthetic_pe(b"seed");
        let hash = sha256_hex(&pe);
        let pin =
            |target, no_cache| RecoverySeed::new(path.clone(), hash.clone(), target, no_cache);
        assert!(pin(TargetFormat::PeX64, false).is_err());
        assert!(pin(TargetFormat::ElfAarch64, true).is_err());
        let seed = pin(TargetFormat::PeX64, true).unwrap();
        assert!(seed.validate().is_err());
        std::fs::write(&path, &pe).unwrap();
        seed.validate().unwrap();
        let foreign = b"\x7fELF";
        std::fs::write(&path, foreign).unwrap();
        assert!(seed.validate().unwrap_err().contains("SHA-256 mismatch"));
        let wrong =
            RecoverySeed::new(path, sha256_hex(foreign), TargetFormat::PeX64, true).unwrap();
        assert!(wrong.validate().is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage2_experiment_cache_key_swap_unit_and_runtime_tamper_rejection() {
        use super::{
            load_stage2_exp_cache, store_stage2_exp_cache, Stage2ExpExpectation, Stage2ExpRecord,
            STAGE2_EXP_SCHEMA,
        };
        let root = ace_aac_gen1_conformance::scratch("stage2-exp-v02");
        let u0 = b"unit0-speed";
        let wrap = b"wrap0";
        let mut payload = Vec::new();
        payload.extend_from_slice(u0);
        payload.extend_from_slice(wrap);

        let exp_a = Stage2ExpExpectation {
            key: "key-a".into(),
            purpose: "gen-next-compiler".into(),
            abc_blake3: "abc-a".into(),
            request_digest: "req-a".into(),
            bridge_digest: "bridge-a".into(),
            runtime_identity: "rt-a".into(),
            isa_identity_blake3: "isa-speed".into(),
            opt_level: "speed".into(),
            regalloc_algorithm: "backtracking".into(),
        };
        let rec_a = Stage2ExpRecord {
            schema: STAGE2_EXP_SCHEMA.into(),
            key: exp_a.key.clone(),
            purpose: exp_a.purpose.clone(),
            abc_blake3: exp_a.abc_blake3.clone(),
            request_digest: exp_a.request_digest.clone(),
            bridge_digest: exp_a.bridge_digest.clone(),
            runtime_identity: exp_a.runtime_identity.clone(),
            isa_identity_blake3: exp_a.isa_identity_blake3.clone(),
            opt_level: exp_a.opt_level.clone(),
            regalloc_algorithm: exp_a.regalloc_algorithm.clone(),
            readback_units_blake3: "rb-a".into(),
            collection_units: 1,
            non_applicable_objects: 0,
            witness_blake3: "wit-a".into(),
            units: vec![(
                "app__main".into(),
                u0.len() as u32,
                blake3::hash(u0).to_hex().to_string(),
            )],
            wrapper_symbol: "ac_start".into(),
            wrapper_len: wrap.len() as u32,
            wrapper_blake3: blake3::hash(wrap).to_hex().to_string(),
            runtime: ace_aac_bridge::NativeRuntime::Collections,
            bytes_blake3: blake3::hash(&payload).to_hex().to_string(),
        };
        store_stage2_exp_cache(&root, &rec_a, &payload).unwrap();
        let hit = load_stage2_exp_cache(&root, &exp_a).unwrap();
        assert_eq!(hit.bytes, payload);

        // 1. Key swap: copy valid key-a cache + meta + ledger onto key-b -> rejected!
        let mut exp_b = exp_a.clone();
        exp_b.key = "key-b".into();
        exp_b.isa_identity_blake3 = "isa-none".into();
        exp_b.opt_level = "none".into();
        std::fs::copy(
            root.join("stage2-exp/key-a.bin"),
            root.join("stage2-exp/key-b.bin"),
        )
        .unwrap();
        std::fs::copy(
            root.join("stage2-exp/key-a.meta.json"),
            root.join("stage2-exp/key-b.meta.json"),
        )
        .unwrap();
        std::fs::copy(
            root.join("production-ledger/key-a.json"),
            root.join("production-ledger/key-b.json"),
        )
        .unwrap();
        assert!(load_stage2_exp_cache(&root, &exp_b).is_err());

        // 2. Runtime library swap on same key -> rejected!
        let mut wrong_rt = exp_a.clone();
        wrong_rt.runtime_identity = "rt-other".into();
        assert!(load_stage2_exp_cache(&root, &wrong_rt).is_err());

        // 3. Unit table replacement (recompute meta bytes_blake3 but not independent ledger) -> rejected!
        let mut fake_rec = rec_a.clone();
        let fake_u0 = b"unit0-tampr";
        let mut fake_pay = Vec::new();
        fake_pay.extend_from_slice(fake_u0);
        fake_pay.extend_from_slice(wrap);
        fake_rec.units[0].2 = blake3::hash(fake_u0).to_hex().to_string();
        fake_rec.bytes_blake3 = blake3::hash(&fake_pay).to_hex().to_string();
        std::fs::write(root.join("stage2-exp/key-a.bin"), &fake_pay).unwrap();
        std::fs::write(
            root.join("stage2-exp/key-a.meta.json"),
            serde_json::to_vec_pretty(&fake_rec.to_json()).unwrap(),
        )
        .unwrap();
        assert!(load_stage2_exp_cache(&root, &exp_a).is_err());

        // 4. Rebuild & reopen recovery -> valid hit again!
        store_stage2_exp_cache(&root, &rec_a, &payload).unwrap();
        let recovered = load_stage2_exp_cache(&root, &exp_a).unwrap();
        assert_eq!(recovered.bytes, payload);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bridge_identity_distinguishes_module_boundaries_and_component_roles() {
        use super::digest_parts;

        let input = digest_parts("aac-gen-next project v1", [&b"abc"[..], &b"d"[..]]);
        let shifted = digest_parts("aac-gen-next project v1", [&b"ab"[..], &b"cd"[..]]);
        let stdlib = digest_parts("aac-gen-next stdlib v1", [&b"abc"[..], &b"d"[..]]);
        assert_ne!(input, shifted);
        assert_ne!(input, stdlib);
    }

    #[test]
    fn windows_lane_drops_the_whole_linux_platform_family() {
        use super::is_linux_platform_module;

        for linux in ["sysplat_lnx", "sysplat_lnx_proc", "sysplat_lnx_anything"] {
            assert!(
                is_linux_platform_module(linux),
                "{linux} is a Linux platform module"
            );
        }
        for windows in [
            "sysplat_win",
            "sysplat_win_proc",
            "process",
            "tty",
            "signal",
            "syscommon",
            "lnx_helper",
        ] {
            assert!(
                !is_linux_platform_module(windows),
                "{windows} is not a Linux platform module"
            );
            assert!(
                !super::is_non_windows_platform_module(windows),
                "{windows} is a Windows-compatible module"
            );
        }
        for mac in ["sysplat_mac", "sysplat_mac_proc"] {
            assert!(
                super::is_non_windows_platform_module(mac),
                "{mac} must be dropped on Windows lane"
            );
            assert!(
                super::is_non_linux_platform_module(mac),
                "{mac} must be dropped on Linux ARM64 lane"
            );
        }
        for win in ["sysplat_win", "sysplat_win_proc"] {
            assert!(
                super::is_non_linux_platform_module(win),
                "{win} must be dropped on Linux ARM64 lane"
            );
        }
        for lnx in [
            "sysplat_lnx",
            "sysplat_lnx_proc",
            "syscommon",
            "file",
            "process",
        ] {
            assert!(
                !super::is_non_linux_platform_module(lnx),
                "{lnx} must be kept on Linux ARM64 lane"
            );
        }
    }

    #[test]
    #[ignore = "requires an admitted compiler preparation"]
    fn compiler_image_must_emit_and_run_the_independent_probe() {
        let root = std::path::PathBuf::from(
            std::env::var_os("AAC1053_GEN1_DIR").expect("Gen1 preparation"),
        );
        let compiler =
            ace_aac_gen1_conformance::admit_compile_from(&root).expect("admitted compiler");
        let output = ace_aac_gen1_conformance::scratch("gen-next-compiler-image");
        let budget = std::time::Duration::from_secs(5);
        let sys_target = if cfg!(target_os = "linux") {
            "Linux"
        } else {
            "Windows"
        };
        let accepted =
            super::check_compiler_image(&compiler, &output.join("good"), budget, sys_target)
                .expect("the compiler image must produce independently verified ABC");
        assert_eq!(
            accepted,
            super::digest_file(&output.join("good/s.abc")).unwrap()
        );
        let boot = root.join(ace_aac_gen1_conformance::GEN1_EXE);
        let failure = super::check_compiler_image(&boot, &output.join("boot"), budget, sys_target)
            .unwrap_err();
        assert_eq!(failure.0, "gen-next.compile");
    }

    #[test]
    fn boot_child_names_distinguishes_gen1_and_gen2_parents() {
        let root = ace_aac_gen1_conformance::scratch("gen-next-boot-child-names");
        let gen1_parent = root.join("gen1");
        let gen2_parent = root.join("gen2");
        std::fs::create_dir_all(&gen1_parent).expect("create gen1 parent");
        std::fs::create_dir_all(&gen2_parent).expect("create gen2 parent");
        std::fs::write(
            gen1_parent.join(ace_aac_gen1_conformance::DRIVER_MANIFEST),
            b"driver",
        )
        .expect("write driver manifest");
        assert_eq!(
            super::boot_child_names(&gen1_parent),
            ("aac1054-gen2.exe", "gen2.manifest")
        );
        assert_eq!(
            super::boot_child_names(&gen2_parent),
            ("aac1054-gen3.exe", "gen3.manifest")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn changed_boot_result_refuses_before_publication() {
        let expected = ace_aac_gen1_conformance::expected_boot_reduction();
        assert!(super::check_boot_exit(expected).is_ok());
        let failure = super::check_boot_exit(expected ^ 1).unwrap_err();
        assert_eq!(failure.0, "gen-next.boot");
    }

    #[test]
    fn stage1_cache_roundtrip_and_tamper_rejection() {
        let root = ace_aac_gen1_conformance::scratch("gen-next-stage1-cache");
        let key = "test-stage1-key";
        let payload = b"MIR-ABC-PAYLOAD-12345";
        super::store_stage1_cache(&root, key, payload).expect("store stage1 cache");
        assert_eq!(
            super::load_stage1_cache(&root, key).as_deref(),
            Some(payload.as_slice())
        );
        std::fs::write(root.join("stage1").join(format!("{key}.abc")), b"TAMPERED")
            .expect("tamper abc");
        assert!(
            super::load_stage1_cache(&root, key).is_none(),
            "tampered stage1 cache must be rejected"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn stage2_cache_roundtrip_and_tamper_rejection() {
        let root = ace_aac_gen1_conformance::scratch("gen-next-stage2-cache");
        let key = "test-stage2-key";
        let units = vec![("u1".to_string(), 4u32), ("u2".to_string(), 3u32)];
        let bytes = b"OBJ1OBJ".to_vec();
        super::store_stage2_cache(
            &root,
            key,
            &units,
            "main_wrapper",
            ace_aac_bridge::NativeRuntime::Collections,
            &bytes,
        )
        .expect("store stage2 cache");
        let loaded = super::load_stage2_cache(&root, key).expect("load stage2 cache");
        assert_eq!(loaded.units, units);
        assert_eq!(loaded.wrapper_symbol, "main_wrapper");
        assert_eq!(loaded.runtime, ace_aac_bridge::NativeRuntime::Collections);
        assert_eq!(loaded.bytes, bytes);
        std::fs::write(root.join("stage2").join(format!("{key}.bin")), b"TAMPER2")
            .expect("tamper bin");
        assert!(
            super::load_stage2_cache(&root, key).is_none(),
            "tampered stage2 cache must be rejected"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn experimental_parent_is_rejected_before_child_creation() {
        use ace_aac_gen1_conformance::{self as gen1, preparation_cache as pc};

        let parent = gen1::scratch("gen-next-experimental-parent");
        let child = parent.join("child");
        let digest = "b".repeat(64);
        let format = "gen1-compile-experiment/1";
        let manifest = pc::render_compile_manifest(&pc::CompileManifestFields {
            fingerprint: gen1::compile_fingerprint().to_hex().as_str(),
            digest: &digest,
            runtime_identity: "runtime",
            tool_identity: "gen0",
            actual_rustc_args: &[],
            key: &format!("exp1-{digest}"),
            purpose: pc::PURPOSE_GEN1_COMPILE_ENTRY,
            backend: pc::BACKEND_DIRECT_AC,
            mode: pc::MODE_DEBUG,
            compile_path: pc::COMPILE_PATH_DIRECT_AC,
            codegen_backend: pc::CODEGEN_BACKEND_CRANELIFT,
            target: gen1::SPARK_TARGET_TRIPLE,
            abi: gen1::DEBUG_ABI,
            frontend: pc::FRONTEND_SEMANTIC_DRIVER,
            frontend_mode: pc::FRONTEND_MODE_GENERATED,
            handwritten_syntax_files: 0,
            implementation: pc::PRODUCT_IMPLEMENTATION_AXIS,
            execution_target: gen1::SPARK_TARGET_TRIPLE,
            format,
            linker_identity: "lld",
            rustc_identity_digest: "none",
        });
        std::fs::write(
            parent.join(gen1::COMPILE_MANIFEST),
            format!("exp1:{manifest}native_id={digest}\nnative_proof={digest}\n"),
        )
        .unwrap();
        for entry in [super::Entry::Boot, super::Entry::Compiler] {
            let (code, detail) = super::run(&parent, &child, 1, entry).unwrap_err();
            assert_eq!(code, "gen-next.preparation");
            assert!(detail.contains(format), "{detail}");
            assert!(!child.exists());
        }
        std::fs::remove_dir_all(parent).unwrap();
    }
}
