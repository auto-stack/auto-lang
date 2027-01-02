//! PLAN-1510 (M8 A4): standalone explicit AACE candidate product CLI (`m8-aace-cli`).
//!
//! Architecture & strict isolation:
//! - Parses `--ace-impl=rust|auto` once via `auto_host_runtime::parse_ace_impl_with_env`.
//!   * Omitted defaults to `rust` (RACE), with ZERO SDK probing and ZERO AACE invocations.
//!   * Unknown/empty/duplicate/conflicting values fail closed before launching anything.
//! - When `--ace-impl=auto` (or `AUTO_ACE_IMPL=auto`):
//!   * Validates `--sdk-root` via `auto_host_runtime::aace_cli::validate_sdk_manifest`
//!     and derives a RACE-disjoint `AaceCacheNamespace` BEFORE launching any tool.
//!   * NEVER calls `auto_lang_ace_host::install()`, `auto_lang_ace_host::project`,
//!     `ace_core`, `ace_av`, `ace_a2x_rust`, `ace_lowering`, `ace_source_query`,
//!     `ace_source_cte`, or `ace_frontend_autoparser`.
//!   * Dispatches SDK tools and the native linker for check, run, build,
//!     emit-rust, and gen-frontend. Windows uses rust-lld with the MSVC ABI.
//!     Spark uses GNU-flavour LLD and static AArch64 executables.
//!   * Emits structured JSON receipts proving `race_invocations = 0` and
//!     `project_rs_invocations = 0`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use auto_host_runtime::aace_cli::{
    blake3_hash_bytes, sha256_bytes_hex, sha256_file_hex, validate_sdk_manifest,
    verify_elf64_aarch64_bytes, verify_pe_x64_bytes, AaceCacheNamespace, AaceCliCommand,
    AaceCliError, ValidatedAaceSdk, AACE_HOST_TARGET,
};
use auto_host_runtime::service_authority::{
    HostAuthorityRegistry, PermitGrantRequest, PermitOperation, PermitScope, PermitVerifyTarget,
};
use auto_host_runtime::service_session::HostConnectionAnchor;
use auto_host_runtime::{
    check_ace_project, packages_capabilities, parse_ace_impl_with_env, AceCheckOutcome,
    AceCheckRequest, AceEngineChoice, AceImplChoice, AceImplOrigin, AceModuleSpec, ACE_IMPL_ENV,
};
use serde::{Deserialize, Serialize};

const EXIT_OK: i32 = 0;
const EXIT_DIAGNOSTICS: i32 = 1;
const EXIT_REJECTED: i32 = 2;
const EXIT_FAILED: i32 = 3;

static WORK_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ErrorRecord {
    code: String,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiagRecord {
    code: String,
    location: String,
    stage: String,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CliReceipt {
    schema: String,
    ok: bool,
    ace_impl: Option<AceImplChoice>,
    origin: Option<AceImplOrigin>,
    command: Option<String>,
    sdk_probed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sdk_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sdk_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_dir: Option<String>,
    race_invocations: u64,
    project_rs_invocations: u64,
    aace_invocations: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    verdict: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    diagnostics: Vec<DiagRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_sha256: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hir_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hir_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    abc_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    abc_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aav_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aav_result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aav_steps: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aav_live_allocs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elf_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elf_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elf_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elf_static_aarch64: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pe_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pe_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pe_x86_64: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_triple: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verify_run_exit_code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verify_run_stdout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verify_run_result: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    out_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aa2r_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rust_files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cargo_build_ok: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_exit_code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_stdout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modules: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    combined_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    experimental_codegen: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    l1_parse_cache: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    l2_query_cache: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cte_query: Option<serde_json::Value>,
    elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ErrorRecord>,
}

impl CliReceipt {
    fn base(
        ace_impl: Option<AceImplChoice>,
        origin: Option<AceImplOrigin>,
        command: Option<String>,
        started: Instant,
    ) -> Self {
        CliReceipt {
            schema: "m8.aace-cli-receipt/1".to_string(),
            ok: false,
            ace_impl,
            origin,
            command,
            sdk_probed: false,
            sdk_version: None,
            sdk_digest: None,
            cache_key: None,
            cache_dir: None,
            race_invocations: 0,
            project_rs_invocations: 0,
            aace_invocations: 0,
            verdict: None,
            diagnostics: Vec::new(),
            tool_sha256: None,
            hir_bytes: None,
            hir_sha256: None,
            abc_bytes: None,
            abc_sha256: None,
            aav_status: None,
            aav_result: None,
            aav_steps: None,
            aav_live_allocs: None,
            elf_path: None,
            elf_bytes: None,
            elf_sha256: None,
            elf_static_aarch64: None,
            pe_path: None,
            pe_bytes: None,
            pe_sha256: None,
            pe_x86_64: None,
            target_triple: None,
            verify_run_exit_code: None,
            verify_run_stdout: None,
            verify_run_result: None,
            out_dir: None,
            aa2r_status: None,
            rust_files: None,
            cargo_build_ok: None,
            run_exit_code: None,
            run_stdout: None,
            profile: None,
            modules: None,
            combined_sha256: None,
            experimental_codegen: None,
            l1_parse_cache: None,
            l2_query_cache: None,
            cte_query: None,
            elapsed_ms: started.elapsed().as_millis() as u64,
            error: None,
        }
    }

    fn emit(&mut self, started: Instant, code: i32) -> i32 {
        self.elapsed_ms = started.elapsed().as_millis() as u64;
        if let Ok(text) = serde_json::to_string_pretty(self) {
            println!("{text}");
        }
        code
    }
}

fn new_scratch_dir(base: &Path, tag: &str) -> Result<PathBuf, AaceCliError> {
    let seq = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = base.join(format!("m8cli_{tag}_{}_{seq}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| {
        AaceCliError::new(
            "aace.io/mkdir",
            format!("create scratch dir {}: {e}", dir.display()),
        )
    })?;
    Ok(dir)
}

// ---------------------------------------------------------------------------
// Project source discovery & AAC pure-Auto compiler invocation
// ---------------------------------------------------------------------------

struct DiscoveredProject {
    inventory: String,
    files: Vec<(String, String)>,
}

fn discover_project_at_files(
    project_dir: &Path,
    entry: &str,
) -> Result<DiscoveredProject, AaceCliError> {
    if !project_dir.is_dir() {
        return Err(AaceCliError::new(
            "aace.project/missing",
            format!(
                "project directory does not exist: {}",
                project_dir.display()
            ),
        ));
    }
    let mut files: Vec<(String, String)> = Vec::new();
    let entries = fs::read_dir(project_dir).map_err(|e| {
        AaceCliError::new(
            "aace.project/io",
            format!("read project dir {}: {e}", project_dir.display()),
        )
    })?;
    for item in entries {
        let item = item.map_err(|e| AaceCliError::new("aace.project/io", e.to_string()))?;
        let p = item.path();
        if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("at") {
            let name = item.file_name().to_string_lossy().into_owned();
            let content = fs::read_to_string(&p).map_err(|e| {
                AaceCliError::new("aace.project/io", format!("read {}: {e}", p.display()))
            })?;
            files.push((name, content));
        }
    }
    let entry_file = if entry.ends_with(".at") {
        entry.to_string()
    } else {
        format!("{entry}.at")
    };
    if files.is_empty() {
        return Err(AaceCliError::new(
            "aace.project/empty",
            format!("no `.at` files found in {}", project_dir.display()),
        ));
    }
    if !files.iter().any(|(n, _)| n == &entry_file) {
        return Err(AaceCliError::new(
            "aace.project/missing-entry",
            format!(
                "entry `{entry_file}` not found in {}",
                project_dir.display()
            ),
        ));
    }
    files.sort_by(|a, b| {
        let a_is = a.0 == entry_file;
        let b_is = b.0 == entry_file;
        b_is.cmp(&a_is).then_with(|| a.0.cmp(&b.0))
    });
    let mut inv: Vec<String> = files
        .iter()
        .map(|(n, _)| n.trim_end_matches(".at").to_string())
        .collect();
    // Optional std/ subdirectory inside user project
    let std_dir = project_dir.join("std");
    if std_dir.is_dir() {
        let mut std_names = Vec::new();
        if let Ok(rd) = fs::read_dir(&std_dir) {
            for item in rd.flatten() {
                let p = item.path();
                if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("at") {
                    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                    std_names.push(format!("std/{stem}"));
                }
            }
        }
        std_names.sort();
        inv.extend(std_names);
    }
    Ok(DiscoveredProject {
        inventory: inv.join("\n"),
        files,
    })
}

fn parse_aac_error_line(report: &str) -> DiagRecord {
    let line = report.lines().next().unwrap_or(report).trim();
    let rest = line.strip_prefix("ERROR ").unwrap_or(line);
    let mut parts = rest.splitn(4, ' ');
    let code = parts.next().unwrap_or("aac.error").to_string();
    let mod_id = parts.next().unwrap_or("0");
    let span = parts.next().unwrap_or("0..0");
    let tail = parts.next().unwrap_or("").trim();
    let (stage, msg) = if let Some((st, m)) = tail.split_once(' ') {
        (st.to_string(), m.to_string())
    } else {
        ("semantic".to_string(), tail.to_string())
    };
    DiagRecord {
        code,
        location: format!("module={mod_id} span={span}"),
        stage,
        message: if msg.is_empty() {
            line.to_string()
        } else {
            msg
        },
    }
}

fn auto_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('\\', "/"))
    } else {
        path.to_owned()
    }
}

fn offline_tool(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.env_clear();
    #[cfg(windows)]
    if let Some(root) = env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    cmd
}

fn run_aac_compile(
    sdk: &ValidatedAaceSdk,
    project_dir: &Path,
    package: &str,
    inventory: &str,
    hir_mode: &str,
    report_out: &Path,
    abc_out: Option<&Path>,
) -> Result<String, AaceCliError> {
    run_aac_compile_with_env(
        sdk,
        project_dir,
        package,
        inventory,
        hir_mode,
        report_out,
        abc_out,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
fn run_aac_compile_with_env(
    sdk: &ValidatedAaceSdk,
    project_dir: &Path,
    package: &str,
    inventory: &str,
    hir_mode: &str,
    report_out: &Path,
    abc_out: Option<&Path>,
    extra_env: &[(&str, String)],
) -> Result<String, AaceCliError> {
    let mut cmd = offline_tool(&sdk.aac_path);
    cmd.current_dir(project_dir)
        .env("A2X_RT_BUDGET", "2199023255552")
        .env(
            "AAC1047_STEPS",
            if inventory.lines().count() >= 10 {
                "2000000000"
            } else {
                "200000000"
            },
        )
        .env("AAC1047_PROJECT", auto_path(project_dir))
        .env("AAC1047_PACKAGE", package)
        .env(
            "AAC1047_SYS_TARGET",
            if cfg!(windows) { "Windows" } else { "Linux" },
        )
        .env("AAC1047_INVENTORY", inventory)
        .env("AAC1047_OUTPUT", auto_path(report_out))
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", hir_mode);
    if let Some(abc) = abc_out {
        cmd.env("AAC1055_ABC", auto_path(abc));
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| {
        AaceCliError::new(
            "aace.aac/spawn",
            format!("spawn SDK aac {}: {e}", sdk.aac_path.display()),
        )
    })?;
    if !out.status.success() {
        return Err(AaceCliError::new(
            "aace.aac/exit",
            format!(
                "SDK aac exited with {:?}: stderr={}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    fs::read_to_string(report_out).map_err(|e| {
        AaceCliError::new(
            "aace.aac/report",
            format!("read AAC report {}: {e}", report_out.display()),
        )
    })
}

/// PLAN-1584: Invoke SDK `aac1053-compile.exe` with persistent managed L1 file-level
/// parse cache (`<cache_ns.cache_dir>/store/l1-parse`), optional bounded parallel cold
/// parse warming (`--parse-jobs`), and `--no-cache` zero-IO forced-cold isolation.
#[allow(clippy::too_many_arguments)]
fn run_aac_compile_l1(
    sdk: &ValidatedAaceSdk,
    cache_ns: &AaceCacheNamespace,
    work: &Path,
    opts: &CliOpts,
    project_dir: &Path,
    package: &str,
    inventory: &str,
    hir_mode: &str,
    report_out: &Path,
    abc_out: Option<&Path>,
    aace_invocations: &mut u64,
) -> Result<(String, Option<serde_json::Value>), AaceCliError> {
    if opts.no_cache {
        *aace_invocations += 1;
        let report = run_aac_compile(
            sdk,
            project_dir,
            package,
            inventory,
            hir_mode,
            report_out,
            abc_out,
        )?;
        let summary = serde_json::json!({
            "enabled": false,
            "no_cache": true,
            "hits": 0,
            "misses": 0,
            "rejections": 0,
            "writes": 0,
            "parallel_warm_jobs": 0,
        });
        return Ok((report, Some(summary)));
    }
    let l1_dir = cache_ns.cache_dir.join("store").join("l1-parse");
    fs::create_dir_all(&l1_dir).map_err(|e| {
        AaceCliError::new(
            "aace.cache/io",
            format!("create L1 parse cache dir {}: {e}", l1_dir.display()),
        )
    })?;
    let build_key = sha256_bytes_hex(
        format!(
            "ac1584/build/v1|{}|{}|{}",
            sdk.manifest.sdk_digest, sdk.manifest.tools.aac.sha256, sdk.manifest.target_triple
        )
        .as_bytes(),
    );

    // Optional bounded parallel cold-parse warm when >=4 modules and cache is cold.
    let mut parallel_warm_jobs = 0usize;
    let mut warm_misses = 0u64;
    let mut warm_writes = 0u64;
    let mut warm_ms = 0u64;
    let modules: Vec<&str> = inventory.lines().filter(|l| !l.trim().is_empty()).collect();
    if opts.parse_jobs >= 2 && !opts.parse_cache_forbid_parse && modules.len() >= 4 {
        let existing_pages = fs::read_dir(&l1_dir)
            .ok()
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("ast1"))
                    .count()
            })
            .unwrap_or(0);
        if existing_pages < modules.len() / 2 {
            let jobs = opts.parse_jobs.min(modules.len()).min(8);
            parallel_warm_jobs = jobs;
            let mut shards: Vec<Vec<&str>> = vec![Vec::new(); jobs];
            for (idx, m) in modules.iter().enumerate() {
                shards[idx % jobs].push(*m);
            }
            let warm_t0 = Instant::now();
            let shard_results: Vec<Result<(u64, u64), AaceCliError>> = std::thread::scope(|s| {
                let handles: Vec<_> = shards
                    .into_iter()
                    .enumerate()
                    .filter(|(_, sh)| !sh.is_empty())
                    .map(|(si, sh)| {
                        let sh_inv = sh.join("\n");
                        let sh_rep = work.join(format!("l1-warm-{si}.txt"));
                        let sh_stats = work.join(format!("l1-warm-stats-{si}.txt"));
                        let l1_dir_s = auto_path(&l1_dir).to_string_lossy().into_owned();
                        let bk = build_key.clone();
                        s.spawn(move || {
                            let extra = vec![
                                ("AAC1584_PARSE_CACHE_DIR", l1_dir_s),
                                ("AAC1584_BUILD_KEY", bk),
                                (
                                    "AAC1584_PARSE_STATS_OUT",
                                    auto_path(&sh_stats).to_string_lossy().into_owned(),
                                ),
                            ];
                            let _ = run_aac_compile_with_env(
                                sdk,
                                project_dir,
                                package,
                                &sh_inv,
                                "parse-cache-warm",
                                &sh_rep,
                                None,
                                &extra,
                            )?;
                            let mut misses = 0u64;
                            let mut writes = 0u64;
                            if let Ok(raw) = fs::read_to_string(&sh_stats) {
                                for line in raw.lines() {
                                    if let Some(v) = line.strip_prefix("parse_misses=") {
                                        misses = v.trim().parse().unwrap_or(0);
                                    } else if let Some(v) = line.strip_prefix("parse_writes=") {
                                        writes = v.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                            Ok((misses, writes))
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| {
                        h.join().unwrap_or_else(|_| {
                            Err(AaceCliError::new(
                                "aace.aac/warm-panic",
                                "parallel L1 warm thread panicked",
                            ))
                        })
                    })
                    .collect()
            });
            warm_ms = warm_t0.elapsed().as_millis() as u64;
            for r in shard_results {
                let (m, w) = r?;
                warm_misses += m;
                warm_writes += w;
            }
        }
    }

    let stats_path = work.join("l1-parse-stats.txt");
    let mut extra = vec![
        (
            "AAC1584_PARSE_CACHE_DIR",
            auto_path(&l1_dir).to_string_lossy().into_owned(),
        ),
        ("AAC1584_BUILD_KEY", build_key),
        (
            "AAC1584_PARSE_STATS_OUT",
            auto_path(&stats_path).to_string_lossy().into_owned(),
        ),
    ];
    if opts.parse_cache_forbid_parse {
        extra.push(("AAC1584_PARSE_FORBID_PARSE", "1".to_string()));
    }
    *aace_invocations += 1;
    let report = run_aac_compile_with_env(
        sdk,
        project_dir,
        package,
        inventory,
        hir_mode,
        report_out,
        abc_out,
        &extra,
    )?;
    let summary = if let Ok(raw) = fs::read_to_string(&stats_path) {
        let mut hits = 0u64;
        let mut misses = 0u64;
        let mut rejections = 0u64;
        let mut writes = 0u64;
        let mut parse_ms = 0u64;
        for line in raw.lines() {
            if let Some(v) = line.strip_prefix("parse_hits=") {
                hits = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("parse_misses=") {
                misses = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("parse_rejections=") {
                rejections = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("parse_writes=") {
                writes = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("parse_ms=") {
                parse_ms = v.trim().parse().unwrap_or(0);
            }
        }
        Some(serde_json::json!({
            "enabled": true,
            "no_cache": false,
            "cache_dir": l1_dir.display().to_string(),
            "forbid_parse": opts.parse_cache_forbid_parse,
            "hits": hits,
            "misses": misses,
            "rejections": rejections,
            "writes": writes,
            "parse_ms": parse_ms,
            "parallel_warm_jobs": parallel_warm_jobs,
            "parallel_warm_misses": warm_misses,
            "parallel_warm_writes": warm_writes,
            "parallel_warm_ms": warm_ms,
        }))
    } else {
        None
    };
    Ok((report, summary))
}

/// PLAN-1585: Invoke SDK `aac1053-compile.exe` with persistent L1 parse cache +
/// L2 module interface (`A-06`) & `query.at` function/module fragment cache +
/// deterministic sharded AVAD linker (`abc_link`).
#[allow(clippy::too_many_arguments)]
fn run_aac_compile_l2(
    sdk: &ValidatedAaceSdk,
    cache_ns: &AaceCacheNamespace,
    work: &Path,
    opts: &CliOpts,
    project_dir: &Path,
    package: &str,
    inventory: &str,
    report_out: &Path,
    abc_out: &Path,
    aace_invocations: &mut u64,
) -> Result<(String, Option<serde_json::Value>, Option<serde_json::Value>), AaceCliError> {
    run_aac_compile_l2_with_leases(
        sdk,
        cache_ns,
        work,
        opts,
        project_dir,
        package,
        inventory,
        report_out,
        abc_out,
        aace_invocations,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_aac_compile_l2_with_leases(
    sdk: &ValidatedAaceSdk,
    cache_ns: &AaceCacheNamespace,
    work: &Path,
    opts: &CliOpts,
    project_dir: &Path,
    package: &str,
    inventory: &str,
    report_out: &Path,
    abc_out: &Path,
    aace_invocations: &mut u64,
    mut leases_out: Option<&mut auto_lang_ace_host::resident_session::StoreLeaseSet>,
) -> Result<(String, Option<serde_json::Value>, Option<serde_json::Value>), AaceCliError> {
    if opts.no_cache {
        let (report, l1_sum) = run_aac_compile_l1(
            sdk,
            cache_ns,
            work,
            opts,
            project_dir,
            package,
            inventory,
            "mir",
            report_out,
            Some(abc_out),
            aace_invocations,
        )?;
        let l2_sum = serde_json::json!({
            "enabled": false,
            "no_cache": true,
            "forbid_solve": false,
            "mode": "disabled",
            "solver_runs": 0,
            "iface_hits": 0,
            "iface_misses": 0,
            "mod_hits": 0,
            "mod_misses": 0,
            "body_hits": 0,
            "body_misses": 0,
            "rejections": 0,
            "l2_ms": 0,
            "split_ms": 0,
            "link_ms": 0,
            "total_l2_ms": 0,
        });
        return Ok((report, l1_sum, Some(l2_sum)));
    }

    let l2_t0 = Instant::now();
    let l1_dir = cache_ns.cache_dir.join("store").join("l1-parse");
    let l2_dir = cache_ns.cache_dir.join("store").join("l2-query");
    let l2_iface_dir = l2_dir.join("iface");
    let l2_frag_dir = l2_dir.join("frag");
    let l2_last_dir = l2_dir.join("last");
    let l2_tmp_dir = l2_dir.join("tmp");
    for d in [&l1_dir, &l2_iface_dir, &l2_frag_dir, &l2_last_dir, &l2_tmp_dir] {
        fs::create_dir_all(d).map_err(|e| {
            AaceCliError::new(
                "aace.cache/io",
                format!("create L2 cache dir {}: {e}", d.display()),
            )
        })?;
    }

    let build_key = std::env::var("AAC1584_BUILD_KEY").unwrap_or_else(|_| {
        sha256_bytes_hex(
            format!(
                "ac1584/build/v1|{}|{}|{}",
                sdk.manifest.sdk_digest, sdk.manifest.tools.aac.sha256, sdk.manifest.target_triple
            )
            .as_bytes(),
        )
    });

    // Resolve and cache the SDK compiler's `frontend_id|grammar_name` once per `aac.sha256`.
    let fid_cache_path = l2_dir.join(format!("fid_{}.txt", sdk.manifest.tools.aac.sha256));
    let fid = if let Ok(cached) = fs::read_to_string(&fid_cache_path) {
        let t = cached.trim();
        if !t.is_empty() {
            t.to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let fid = if !fid.is_empty() {
        fid
    } else {
        let fid_rep = work.join("l2-fid.txt");
        let fid_out = run_aac_compile_with_env(
            sdk,
            project_dir,
            package,
            inventory,
            "frontend-id",
            &fid_rep,
            None,
            &[],
        )?;
        let lines: Vec<&str> = fid_out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let computed = if lines.len() >= 2 {
            format!("{}|{}", lines[0], lines[1])
        } else if !lines.is_empty() {
            lines[0].to_string()
        } else {
            sdk.manifest.tools.aac.sha256.clone()
        };
        let _ = auto_lang_ace_host::l2_cache::atomic_write_bytes(
            &fid_cache_path,
            computed.as_bytes(),
        );
        computed
    };

    let sys_target_str = if sdk.manifest.target_triple.contains("windows") {
        "Windows"
    } else {
        "Linux"
    };
    // Matches `aac/semantics/domains/domains.at::system_target`: Windows=1, Linux=2.
    let sys_target_code: i32 = if sys_target_str == "Windows" { 1 } else { 2 };
    let meta_mode: i32 = i32::from(std::env::var("AAC1048_META").ok().as_deref() == Some("1"));
    let caps_env = std::env::var("AAC1047_CAPS").unwrap_or_default();
    let caps_axis = format!("{build_key}|{sys_target_str}|{caps_env}|{meta_mode}");

    // Parse inventory into ordered `(inv_entry, mod_logical, file_path)`.
    let mut mod_invs: Vec<String> = Vec::new();
    let mut mod_names: Vec<String> = Vec::new();
    let mut mod_paths: Vec<PathBuf> = Vec::new();
    let mut seen_mods: std::collections::HashSet<String> = std::collections::HashSet::new();
    for raw_name in inventory.lines().filter(|l| !l.trim().is_empty()) {
        let name = raw_name.trim();
        let parts: Vec<&str> = name.split('/').collect();
        if parts.is_empty() || parts.len() > 2 {
            return Ok(("ERROR source.module\n".to_string(), None, None));
        }
        let (owner, mname) = if parts.len() == 2 {
            (parts[0], parts[1])
        } else {
            (package, parts[0])
        };
        let logical = format!("{owner}.{mname}");
        if !seen_mods.insert(logical.clone()) {
            return Ok(("ERROR source.module-duplicate\n".to_string(), None, None));
        }
        mod_invs.push(name.to_string());
        mod_names.push(logical);
        mod_paths.push(project_dir.join(format!("{name}.at")));
    }
    let n_mods = mod_names.len();
    if n_mods == 0 {
        return Ok(("ERROR source.module\n".to_string(), None, None));
    }

    // Pass 1: per-module A-06 export interface load/extract (`iface/<key>.if1`).
    use auto_lang_ace_host::l2_cache::{
        atomic_move_file, atomic_write_bytes, blake3_hex, build_l2_entry_source, counter_report,
        extract_module_iface, l2_collect_transitive_deps, l2_compute_module_query_keys,
        l2_filter_sym, l2_frag_admit, l2_iface_key, l2_iface_load, l2_iface_store,
        l2_publish_meta_and_last, l2_remap_error_module_id, l2_try_build_intra_module_patch,
        FragAdmit, IfaceLoad, ModuleIface, ModuleQueryKeys,
    };

    let mut iface_hits = 0u64;
    let mut iface_misses = 0u64;
    let mut rejections = 0u64;
    let mut mod_hits = 0u64;
    let mut mod_misses = 0u64;
    let mut body_hits = 0u64;
    let mut body_misses = 0u64;
    let mut solver_runs = 0u64;

    let mut raw_sources: Vec<Vec<u8>> = Vec::with_capacity(n_mods);
    let mut src_b3s: Vec<String> = Vec::with_capacity(n_mods);
    let mut l1_keys: Vec<String> = Vec::with_capacity(n_mods);
    let mut l1_statuses: Vec<auto_lang_ace_host::resident_session::L1PageStatus> =
        Vec::with_capacity(n_mods);
    let mut ifaces: Vec<ModuleIface> = Vec::with_capacity(n_mods);
    let mut pending_ifaces: Vec<bool> = Vec::with_capacity(n_mods);
    let mut l1_pre_rejections = 0u64;

    for i in 0..n_mods {
        let bytes = match fs::read(&mod_paths[i]) {
            Ok(b) => b,
            Err(_) => return Ok(("ERROR os.read\n".to_string(), None, None)),
        };
        let src_b3 = blake3_hex(&bytes);
        let l1_key = auto_lang_ace_host::l2_cache::frontend_l1_page_key(
            &fid,
            "aac",
            sys_target_code,
            meta_mode,
            &build_key,
            &src_b3,
        );
        let mut l1_st = auto_lang_ace_host::resident_session::verify_l1_parse_page(
            &l1_dir,
            &l1_key,
            &src_b3,
            bytes.len(),
        );
        if l1_st == auto_lang_ace_host::resident_session::L1PageStatus::Corrupt {
            let _ = fs::remove_file(l1_dir.join(format!("{l1_key}.ast1")));
            l1_pre_rejections += 1;
            l1_st = auto_lang_ace_host::resident_session::L1PageStatus::Corrupt;
        }
        let ikey = l2_iface_key(
            &fid,
            &mod_names[i],
            sys_target_code,
            meta_mode,
            &build_key,
            &src_b3,
        );
        match l2_iface_load(&l2_iface_dir, &ikey, &src_b3, &mod_names[i]) {
            IfaceLoad::Hit(iface) => {
                iface_hits += 1;
                ifaces.push(iface);
                pending_ifaces.push(false);
            }
            other => {
                if matches!(other, IfaceLoad::Rejected) {
                    rejections += 1;
                }
                iface_misses += 1;
                let iface = extract_module_iface(
                    &bytes,
                    package,
                    &mod_names[i],
                    &ikey,
                    &src_b3,
                    sys_target_str,
                );
                ifaces.push(iface);
                pending_ifaces.push(true);
            }
        }
        src_b3s.push(src_b3);
        l1_keys.push(l1_key);
        l1_statuses.push(l1_st);
        raw_sources.push(bytes);
    }

    // Pass 2: `query.at` positive/negative dependency keys & fail-closed admission.
    let mut qkeys: Vec<ModuleQueryKeys> = Vec::with_capacity(n_mods);
    let mut dirty_flags: Vec<bool> = Vec::with_capacity(n_mods);
    let mut base_fkeys: Vec<Option<String>> = Vec::with_capacity(n_mods);
    let mut total_fns = 0u64;

    for i in 0..n_mods {
        let qk = l2_compute_module_query_keys(i, &mod_names, &ifaces, &caps_axis, &fid);
        let fnc = ifaces[i].fn_count as u64;
        total_fns += fnc;
        let l1_corrupt = l1_statuses[i] == auto_lang_ace_host::resident_session::L1PageStatus::Corrupt;
        let adm = if l1_corrupt || qk.has_missing_import || ifaces[i].syntax_uncertain {
            FragAdmit::Miss
        } else {
            l2_frag_admit(&l2_frag_dir, &qk, &caps_axis)
        };
        match adm {
            FragAdmit::Hit { base_frag_key } => {
                dirty_flags.push(false);
                mod_hits += 1;
                body_hits += fnc;
                base_fkeys.push(base_frag_key);
            }
            other => {
                if matches!(other, FragAdmit::Rejected) {
                    rejections += 1;
                }
                dirty_flags.push(true);
                mod_misses += 1;
                base_fkeys.push(None);
            }
        }
        qkeys.push(qk);
    }

    let dirty_count = dirty_flags.iter().filter(|&&d| d).count();
    if opts.l2_forbid_solve && dirty_count > 0 {
        let err_rep = "ERROR cache.forbid-solve 0 0..0 resolve L2 query cache miss while forbid-solve is active\n".to_string();
        let _ = fs::write(report_out, &err_rep);
        return Ok((err_rep, None, None));
    }

    let mut l1_hits = 0u64;
    let mut l1_misses = 0u64;
    let mut l1_rejections = l1_pre_rejections;
    let mut l1_writes = 0u64;
    let mut l1_parse_ms = 0u64;
    // Count L1 hits for unchanged modules whose L2 fragment hit (never re-parsed).
    for i in 0..n_mods {
        if !dirty_flags[i] {
            l1_hits += 1;
        }
    }
    let mut parallel_warm_jobs = 0usize;
    let mut warm_misses = 0u64;
    let mut warm_writes = 0u64;
    let mut warm_ms = 0u64;
    let mut split_ms = 0u64;
    let l2_mode: &str;

    let read_l1_stats = |p: &Path,
                         h: &mut u64,
                         m: &mut u64,
                         r: &mut u64,
                         w: &mut u64,
                         ms: &mut u64| {
        if let Ok(raw) = fs::read_to_string(p) {
            for line in raw.lines() {
                if let Some(v) = line.strip_prefix("parse_hits=") {
                    *h += v.trim().parse::<u64>().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("parse_misses=") {
                    *m += v.trim().parse::<u64>().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("parse_rejections=") {
                    *r += v.trim().parse::<u64>().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("parse_writes=") {
                    *w += v.trim().parse::<u64>().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("parse_ms=") {
                    *ms += v.trim().parse::<u64>().unwrap_or(0);
                }
            }
        }
    };

    let l2_compile_t0 = Instant::now();
    let final_report: String;

    if dirty_count == 0 {
        l2_mode = "hit";
        for i in 0..n_mods {
            if pending_ifaces[i] {
                l2_iface_store(&l2_iface_dir, &ifaces[i])
                    .map_err(|e| AaceCliError::new("aace.l2/iface", e))?;
            }
        }
        final_report = "L2_LINK_READY\n".to_string();
        let _ = fs::write(report_out, &final_report);
    } else if dirty_count * 2 >= n_mods && n_mods > 8 {
        l2_mode = "cold_split";
        // Optional bounded parallel L1 cold-parse warm when >=4 modules and cache is cold.
        if opts.parse_jobs >= 2 && !opts.parse_cache_forbid_parse && n_mods >= 4 {
            let existing_pages = fs::read_dir(&l1_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            e.path().extension().and_then(|s| s.to_str()) == Some("ast1")
                        })
                        .count()
                })
                .unwrap_or(0);
            if existing_pages < n_mods / 2 {
                let jobs = opts.parse_jobs.min(n_mods).min(8);
                parallel_warm_jobs = jobs;
                let mut shards: Vec<Vec<&str>> = vec![Vec::new(); jobs];
                for (idx, m) in mod_invs.iter().enumerate() {
                    shards[idx % jobs].push(m.as_str());
                }
                let warm_t0 = Instant::now();
                let shard_results: Vec<Result<(u64, u64), AaceCliError>> =
                    std::thread::scope(|s| {
                        let handles: Vec<_> = shards
                            .into_iter()
                            .enumerate()
                            .filter(|(_, sh)| !sh.is_empty())
                            .map(|(si, sh)| {
                                let sh_inv = sh.join("\n");
                                let sh_rep = work.join(format!("l1-warm-{si}.txt"));
                                let sh_stats = work.join(format!("l1-warm-stats-{si}.txt"));
                                let l1_dir_s =
                                    auto_path(&l1_dir).to_string_lossy().into_owned();
                                let bk = build_key.clone();
                                s.spawn(move || {
                                    let extra = vec![
                                        ("AAC1584_PARSE_CACHE_DIR", l1_dir_s),
                                        ("AAC1584_BUILD_KEY", bk),
                                        (
                                            "AAC1584_PARSE_STATS_OUT",
                                            auto_path(&sh_stats)
                                                .to_string_lossy()
                                                .into_owned(),
                                        ),
                                    ];
                                    let _ = run_aac_compile_with_env(
                                        sdk,
                                        project_dir,
                                        package,
                                        &sh_inv,
                                        "parse-cache-warm",
                                        &sh_rep,
                                        None,
                                        &extra,
                                    )?;
                                    let mut misses = 0u64;
                                    let mut writes = 0u64;
                                    if let Ok(raw) = fs::read_to_string(&sh_stats) {
                                        for line in raw.lines() {
                                            if let Some(v) = line.strip_prefix("parse_misses=") {
                                                misses = v.trim().parse().unwrap_or(0);
                                            } else if let Some(v) =
                                                line.strip_prefix("parse_writes=")
                                            {
                                                writes = v.trim().parse().unwrap_or(0);
                                            }
                                        }
                                    }
                                    Ok((misses, writes))
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .map(|h| {
                                h.join().unwrap_or_else(|_| {
                                    Err(AaceCliError::new(
                                        "aace.aac/warm-panic",
                                        "parallel L1 warm thread panicked",
                                    ))
                                })
                            })
                            .collect()
                    });
                warm_ms = warm_t0.elapsed().as_millis() as u64;
                for r in shard_results {
                    let (m, w) = r?;
                    warm_misses += m;
                    warm_writes += w;
                }
            }
        }

        let seq = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
        let stage_abc = l2_tmp_dir.join(format!("stage_{}_{seq}.abc", std::process::id()));
        let stage_sym = l2_tmp_dir.join(format!("stage_{}_{seq}.sym", std::process::id()));
        let l1_stats_path = work.join("l1-parse-stats.txt");
        let mut extra = vec![
            (
                "AAC1584_PARSE_CACHE_DIR",
                auto_path(&l1_dir).to_string_lossy().into_owned(),
            ),
            ("AAC1584_BUILD_KEY", build_key.clone()),
            (
                "AAC1584_PARSE_STATS_OUT",
                auto_path(&l1_stats_path).to_string_lossy().into_owned(),
            ),
            (
                "AAC1585_SYM_OUT",
                auto_path(&stage_sym).to_string_lossy().into_owned(),
            ),
        ];
        if opts.parse_cache_forbid_parse {
            extra.push(("AAC1584_PARSE_FORBID_PARSE", "1".to_string()));
        }
        *aace_invocations += 1;
        let cold_rep = run_aac_compile_with_env(
            sdk,
            project_dir,
            package,
            inventory,
            "mir",
            report_out,
            Some(&stage_abc),
            &extra,
        )?;
        read_l1_stats(
            &l1_stats_path,
            &mut l1_hits,
            &mut l1_misses,
            &mut l1_rejections,
            &mut l1_writes,
            &mut l1_parse_ms,
        );
        if cold_rep.trim_start().starts_with("ERROR ") {
            let _ = fs::remove_file(&stage_abc);
            let _ = fs::remove_file(&stage_sym);
            return Ok((cold_rep, None, None));
        }

        let split_t0 = Instant::now();
        let mod_outputs: Vec<(String, PathBuf, PathBuf)> = (0..n_mods)
            .map(|i| {
                (
                    mod_names[i].clone(),
                    l2_frag_dir.join(format!("{}.abc", qkeys[i].frag_key)),
                    l2_frag_dir.join(format!("{}.sym", qkeys[i].frag_key)),
                )
            })
            .collect();
        let stage_abc_bytes = fs::read(&stage_abc).map_err(|e| {
            AaceCliError::new("aace.l2/stage-abc", format!("read stage abc: {e}"))
        })?;
        let stage_sym_text = fs::read_to_string(&stage_sym).map_err(|e| {
            AaceCliError::new("aace.l2/stage-sym", format!("read stage sym: {e}"))
        })?;
        auto_lang_ace_host::abc_link::split_abc_by_module(
            &stage_abc_bytes,
            &stage_sym_text,
            &mod_outputs,
        )
        .map_err(|e| AaceCliError::new("aace.l2/split", e))?;
        let _ = fs::remove_file(&stage_abc);
        let _ = fs::remove_file(&stage_sym);
        for i in 0..n_mods {
            l2_publish_meta_and_last(
                &l2_frag_dir,
                &l2_last_dir,
                &mod_names[i],
                &ifaces[i],
                &qkeys[i],
                &caps_axis,
                None,
            )
            .map_err(|e| AaceCliError::new("aace.l2/meta", e))?;
            if pending_ifaces[i] {
                l2_iface_store(&l2_iface_dir, &ifaces[i])
                    .map_err(|e| AaceCliError::new("aace.l2/iface", e))?;
            }
        }
        split_ms = split_t0.elapsed().as_millis() as u64;
        solver_runs = n_mods as u64;
        mod_hits = 0;
        mod_misses = n_mods as u64;
        body_hits = 0;
        body_misses = total_fns;
        final_report = "L2_COLD_SPLIT\n".to_string();
    } else {
        l2_mode = "incremental";
        struct StagedDirty {
            di: usize,
            stg_abc: PathBuf,
            filtered_sym: String,
            base_fkey: Option<String>,
            l1_stage: Option<PathBuf>,
        }
        let mut staged: Vec<StagedDirty> = Vec::new();
        for di in 0..n_mods {
            if !dirty_flags[di] {
                continue;
            }
            let patch_opt = l2_try_build_intra_module_patch(
                &l2_last_dir,
                &l2_iface_dir,
                &l2_frag_dir,
                &mod_names[di],
                &ifaces[di],
                &raw_sources[di],
                &qkeys[di],
                &caps_axis,
            );
            let full_deps = l2_collect_transitive_deps(di, &mod_names, &ifaces);
            let patch_deps: Vec<usize> = if let Some(ref p) = patch_opt {
                // Transitive closure from `p.kept_dep_mods` so stub types referencing
                // third-module types always have their dependency stubs present.
                let name_to_idx: std::collections::HashMap<&str, usize> = mod_names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (n.as_str(), i))
                    .collect();
                let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
                let mut q: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
                for m in &p.kept_dep_mods {
                    if let Some(&idx) = name_to_idx.get(m.as_str()) {
                        if idx != di && seen.insert(idx) {
                            q.push_back(idx);
                        }
                    }
                }
                while let Some(cur) = q.pop_front() {
                    for u in &ifaces[cur].uses {
                        if let Some(&nxt) = name_to_idx.get(u.target_mod.as_str()) {
                            if nxt != di && seen.insert(nxt) {
                                q.push_back(nxt);
                            }
                        }
                    }
                }
                full_deps
                    .iter()
                    .copied()
                    .filter(|d_i| seen.contains(d_i))
                    .collect()
            } else {
                full_deps.clone()
            };
            let compile_mini = |use_patch: bool| -> Result<
                (String, PathBuf, PathBuf, usize, PathBuf, Option<PathBuf>),
                AaceCliError,
            > {
                let seq = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
                let mini_dir = work.join(format!("l2_mini_{di}_{seq}"));
                fs::create_dir_all(&mini_dir).map_err(|e| {
                    AaceCliError::new("aace.l2/io", format!("mkdir mini: {e}"))
                })?;
                let mut mini_inv: Vec<String> = Vec::new();
                let mini_di: usize;
                if di != 0 {
                    let only_fns = if use_patch {
                        patch_opt.as_ref().map(|p| p.dirty_fns.as_slice())
                    } else {
                        None
                    };
                    let entry_src = build_l2_entry_source(
                        &mod_names[di],
                        &ifaces[di],
                        &raw_sources[di],
                        only_fns,
                    );
                    fs::write(mini_dir.join("__l2_entry.at"), entry_src)
                        .map_err(|e| AaceCliError::new("aace.l2/io", e.to_string()))?;
                    mini_inv.push("__l2_entry".to_string());
                    mini_di = 1;
                } else {
                    mini_di = 0;
                }
                let dirty_rel = format!("{}.at", mod_invs[di]);
                let dirty_dst = mini_dir.join(&dirty_rel);
                if let Some(p) = dirty_dst.parent() {
                    fs::create_dir_all(p)
                        .map_err(|e| AaceCliError::new("aace.l2/io", e.to_string()))?;
                }
                let dirty_bytes: &[u8] = if use_patch {
                    patch_opt
                        .as_ref()
                        .map(|p| p.patched_source.as_slice())
                        .unwrap_or(&raw_sources[di])
                } else {
                    &raw_sources[di]
                };
                fs::write(&dirty_dst, dirty_bytes)
                    .map_err(|e| AaceCliError::new("aace.l2/io", e.to_string()))?;
                mini_inv.push(mod_invs[di].clone());
                let active_deps = if use_patch { &patch_deps } else { &full_deps };
                for &dep_i in active_deps {
                    let dep_rel = format!("{}.at", mod_invs[dep_i]);
                    let dep_dst = mini_dir.join(&dep_rel);
                    if let Some(p) = dep_dst.parent() {
                        fs::create_dir_all(p)
                            .map_err(|e| AaceCliError::new("aace.l2/io", e.to_string()))?;
                    }
                    let stub_src = if ifaces[dep_i].stub_source.trim().is_empty() {
                        "fn __l2_stub_empty() int { return 0 }\n"
                    } else {
                        &ifaces[dep_i].stub_source
                    };
                    fs::write(&dep_dst, stub_src)
                        .map_err(|e| AaceCliError::new("aace.l2/io", e.to_string()))?;
                    mini_inv.push(mod_invs[dep_i].clone());
                }
                let inv_str = mini_inv.join("\n");
                let stg_abc = l2_tmp_dir.join(format!("tx_{}_{di}_{seq}.abc", std::process::id()));
                let stg_sym = l2_tmp_dir.join(format!("tx_{}_{di}_{seq}.sym", std::process::id()));
                let mini_rep = work.join(format!("l2_mini_rep_{di}_{seq}.txt"));
                let mini_l1_stats = work.join(format!("l2_mini_l1_{di}_{seq}.txt"));
                let mini_l1_stage = work.join(format!("l2_mini_l1_dir_{di}_{seq}"));
                let l1_use_stage = !opts.parse_cache_forbid_parse;
                if l1_use_stage {
                    let _ = fs::create_dir_all(&mini_l1_stage);
                    if l1_statuses[di]
                        == auto_lang_ace_host::resident_session::L1PageStatus::Valid
                    {
                        let fname = format!("{}.ast1", l1_keys[di]);
                        let src_p = l1_dir.join(&fname);
                        let dst_p = mini_l1_stage.join(&fname);
                        if fs::hard_link(&src_p, &dst_p).is_err() {
                            let _ = fs::copy(&src_p, &dst_p);
                        }
                    }
                }
                let active_l1_dir = if l1_use_stage {
                    &mini_l1_stage
                } else {
                    &l1_dir
                };
                let mut extra = vec![
                    (
                        "AAC1585_SYM_OUT",
                        auto_path(&stg_sym).to_string_lossy().into_owned(),
                    ),
                    (
                        "AAC1584_PARSE_CACHE_DIR",
                        auto_path(active_l1_dir).to_string_lossy().into_owned(),
                    ),
                    ("AAC1584_BUILD_KEY", build_key.clone()),
                    (
                        "AAC1584_PARSE_STATS_OUT",
                        auto_path(&mini_l1_stats).to_string_lossy().into_owned(),
                    ),
                ];
                if opts.parse_cache_forbid_parse {
                    extra.push(("AAC1584_PARSE_FORBID_PARSE", "1".to_string()));
                }
                let rep = run_aac_compile_with_env(
                    sdk,
                    &mini_dir,
                    package,
                    &inv_str,
                    "mir",
                    &mini_rep,
                    Some(&stg_abc),
                    &extra,
                )?;
                Ok((
                    rep,
                    stg_abc,
                    stg_sym,
                    mini_di,
                    mini_l1_stats,
                    l1_use_stage.then_some(mini_l1_stage),
                ))
            };

            *aace_invocations += 1;
            let mut used_patch = patch_opt.is_some()
                && l1_statuses[di]
                    != auto_lang_ace_host::resident_session::L1PageStatus::Corrupt;
            let (mut rep, mut stg_abc, mut stg_sym, mut mini_di, mut mini_l1_stats, mut l1_stage_opt) =
                compile_mini(used_patch)?;
            if rep.trim_start().starts_with("ERROR ") {
                let _ = fs::remove_file(&stg_abc);
                let _ = fs::remove_file(&stg_sym);
                if let Some(ref sd) = l1_stage_opt {
                    let _ = fs::remove_dir_all(sd);
                }
                if used_patch {
                    // Fallback to unpatched full-module compile: if it succeeds, consume it;
                    // if it also errors, diagnostic byte spans match `--no-cache` verbatim!
                    used_patch = false;
                    *aace_invocations += 1;
                    let (r2, a2, s2, m2, l2_st, l2_sd) = compile_mini(false)?;
                    rep = r2;
                    stg_abc = a2;
                    stg_sym = s2;
                    mini_di = m2;
                    mini_l1_stats = l2_st;
                    l1_stage_opt = l2_sd;
                }
                if rep.trim_start().starts_with("ERROR ") {
                    let _ = fs::remove_file(&stg_abc);
                    let _ = fs::remove_file(&stg_sym);
                    if let Some(ref sd) = l1_stage_opt {
                        let _ = fs::remove_dir_all(sd);
                    }
                    for st in &staged {
                        let _ = fs::remove_file(&st.stg_abc);
                        if let Some(ref sd) = st.l1_stage {
                            let _ = fs::remove_dir_all(sd);
                        }
                    }
                    let remapped = l2_remap_error_module_id(&rep, mini_di, di);
                    let _ = fs::write(report_out, &remapped);
                    return Ok((remapped, None, None));
                }
            }
            // Accumulate L1 parse stats for this dirty module (counting 1 real module miss
            // when the module's own `.ast1` page was absent/corrupt rather than inflating
            // counts with synthetic stub parses).
            let mut mh = 0u64;
            let mut mm = 0u64;
            let mut mr = 0u64;
            let mut mw = 0u64;
            let mut mms = 0u64;
            read_l1_stats(&mini_l1_stats, &mut mh, &mut mm, &mut mr, &mut mw, &mut mms);
            l1_parse_ms += mms;
            l1_rejections += mr;
            if l1_statuses[di] == auto_lang_ace_host::resident_session::L1PageStatus::Valid {
                l1_hits += 1;
            } else {
                l1_misses += 1;
                if mw > 0 {
                    l1_writes += 1;
                }
            }

            let raw_sym = fs::read_to_string(&stg_sym).map_err(|e| {
                AaceCliError::new("aace.l2/sym", format!("read {}: {e}", stg_sym.display()))
            })?;
            let _ = fs::remove_file(&stg_sym);
            let active_patch = if used_patch { patch_opt.as_ref() } else { None };
            let dirty_fns: Vec<String> = active_patch
                .map(|p| p.dirty_fns.clone())
                .unwrap_or_default();
            let filtered_sym = l2_filter_sym(&raw_sym, &mod_names[di], &dirty_fns);
            let base_fkey = active_patch.map(|p| p.base_frag_key.clone());
            if let Some(p) = active_patch {
                let pcnt = p.dirty_fns.len() as u64;
                body_misses += pcnt;
                body_hits += (ifaces[di].fn_count as u64).saturating_sub(pcnt);
                base_fkeys[di] = Some(p.base_frag_key.clone());
            } else {
                body_misses += ifaces[di].fn_count as u64;
            }
            solver_runs += 1;
            staged.push(StagedDirty {
                di,
                stg_abc,
                filtered_sym,
                base_fkey,
                l1_stage: l1_stage_opt,
            });
        }

        // All dirty modules verified clean -> atomically commit transaction!
        let commit_t0 = Instant::now();
        for st in staged {
            if let Some(ref sd) = st.l1_stage {
                let fname = format!("{}.ast1", l1_keys[st.di]);
                let src_p = sd.join(&fname);
                if src_p.is_file() {
                    let _ = atomic_move_file(&src_p, &l1_dir.join(&fname));
                }
                let _ = fs::remove_dir_all(sd);
            }
            let fkey = &qkeys[st.di].frag_key;
            atomic_move_file(&st.stg_abc, &l2_frag_dir.join(format!("{fkey}.abc")))
                .map_err(|e| AaceCliError::new("aace.l2/commit", e))?;
            atomic_write_bytes(
                &l2_frag_dir.join(format!("{fkey}.sym")),
                st.filtered_sym.as_bytes(),
            )
            .map_err(|e| AaceCliError::new("aace.l2/commit", e))?;
            l2_publish_meta_and_last(
                &l2_frag_dir,
                &l2_last_dir,
                &mod_names[st.di],
                &ifaces[st.di],
                &qkeys[st.di],
                &caps_axis,
                st.base_fkey.as_deref(),
            )
            .map_err(|e| AaceCliError::new("aace.l2/meta", e))?;
        }
        for i in 0..n_mods {
            if pending_ifaces[i] {
                l2_iface_store(&l2_iface_dir, &ifaces[i])
                    .map_err(|e| AaceCliError::new("aace.l2/iface", e))?;
            }
        }
        split_ms = commit_t0.elapsed().as_millis() as u64;
        final_report = "L2_LINK_READY\n".to_string();
        let _ = fs::write(report_out, &final_report);
    }

    let l2_ms = l2_compile_t0.elapsed().as_millis() as u64;

    // Pass 3: deterministic AVAD module-fragment link.
    let link_t0 = Instant::now();
    let mut manifest_txt = format!("HEADER\taace.l2-link/1\nENTRY\t{}\tmain\n", mod_names[0]);
    for i in 0..n_mods {
        let fkey = &qkeys[i].frag_key;
        let fa = l2_frag_dir.join(format!("{fkey}.abc"));
        let fs_p = l2_frag_dir.join(format!("{fkey}.sym"));
        if let Some(ref bk) = base_fkeys[i] {
            let ba = l2_frag_dir.join(format!("{bk}.abc"));
            let bs = l2_frag_dir.join(format!("{bk}.sym"));
            manifest_txt.push_str(&format!(
                "FRAG\t{}\t{}\t{}\t{}\t{}\n",
                mod_names[i],
                fa.display(),
                fs_p.display(),
                ba.display(),
                bs.display()
            ));
        } else {
            manifest_txt.push_str(&format!(
                "FRAG\t{}\t{}\t{}\n",
                mod_names[i],
                fa.display(),
                fs_p.display()
            ));
        }
    }
    let manifest = auto_lang_ace_host::abc_link::parse_link_manifest(&manifest_txt)
        .map_err(|e| AaceCliError::new("aace.l2/manifest", e))?;
    let sum = auto_lang_ace_host::abc_link::link_module_fragments(&manifest, abc_out)
        .map_err(|e| AaceCliError::new("aace.l2/link", e))?;
    let link_ms = link_t0.elapsed().as_millis() as u64;

    if let Some(leases) = leases_out.as_deref_mut() {
        for i in 0..n_mods {
            leases.l1_keys.insert(l1_keys[i].clone());
            leases.l2_iface_keys.insert(ifaces[i].iface_key.clone());
            leases.l2_frag_keys.insert(qkeys[i].frag_key.clone());
            if let Some(ref bk) = base_fkeys[i] {
                leases.l2_frag_keys.insert(bk.clone());
            }
        }
    }
    let _ = &src_b3s;

    let total_l2_ms = l2_t0.elapsed().as_millis() as u64;
    let l1_summary = Some(serde_json::json!({
        "enabled": true,
        "no_cache": false,
        "cache_dir": l1_dir.display().to_string(),
        "forbid_parse": opts.parse_cache_forbid_parse,
        "hits": l1_hits,
        "misses": l1_misses,
        "rejections": l1_rejections,
        "writes": l1_writes,
        "parse_ms": l1_parse_ms,
        "parallel_warm_jobs": parallel_warm_jobs,
        "parallel_warm_misses": warm_misses,
        "parallel_warm_writes": warm_writes,
        "parallel_warm_ms": warm_ms,
    }));
    let l2_summary = serde_json::json!({
        "enabled": true,
        "no_cache": false,
        "cache_dir": l2_dir.display().to_string(),
        "forbid_solve": opts.l2_forbid_solve,
        "mode": l2_mode,
        "solver_runs": solver_runs,
        "iface_hits": iface_hits,
        "iface_misses": iface_misses,
        "mod_hits": mod_hits,
        "mod_misses": mod_misses,
        "body_hits": body_hits,
        "body_misses": body_misses,
        "rejections": rejections,
        "l2_ms": l2_ms,
        "split_ms": split_ms,
        "link_ms": link_ms,
        "total_l2_ms": total_l2_ms,
        "counter_report": counter_report(solver_runs, body_hits, body_misses, rejections),
        "linked_functions": sum.function_count,
        "linked_abc_bytes": sum.abc_bytes,
        "linked_abc_sha256": sum.abc_sha256,
    });
    Ok((final_report, l1_summary, Some(l2_summary)))
}

// ---------------------------------------------------------------------------
// Direct AQ01/AR01 wire client to SDK `ace-aac-bridge.exe` (ZERO RACE crates!)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct BridgeDomains {
    build: String,
    host: String,
    target: String,
    abi: String,
    execution: String,
}

#[derive(Serialize)]
struct BridgeInputIdentity {
    source: [u8; 32],
    grammar: [u8; 32],
    passes: [u8; 32],
    stdlib: [u8; 32],
    dependencies: [u8; 32],
}

#[derive(Serialize)]
struct BridgeOptions {
    remaining_ms: u32,
    #[serde(skip_serializing_if = "is_zero_u64")]
    lang_nonce: u64,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

#[derive(Serialize)]
struct BridgeRequest {
    id: [u8; 16],
    mode: String,
    domains: BridgeDomains,
    inputs: BridgeInputIdentity,
    owner: String,
    mir_schema: String,
    options: BridgeOptions,
    capabilities: Vec<String>,
    globals: Vec<serde_json::Value>,
    initializers: Vec<u32>,
}

#[derive(Deserialize, Debug)]
struct BridgeObjectMeta {
    symbol: String,
    len: u32,
    hash: [u8; 32],
}

#[derive(Deserialize, Debug)]
#[serde(tag = "status", rename_all = "snake_case")]
enum BridgeOutcome {
    Objects {
        #[allow(dead_code)]
        entry: String,
        units: Vec<BridgeObjectMeta>,
        wrapper: BridgeObjectMeta,
        runtime: String,
    },
    Failure {
        error: serde_json::Value,
    },
    Value {
        #[allow(dead_code)]
        value: serde_json::Value,
    },
}

#[derive(Deserialize, Debug)]
struct BridgeResponse {
    #[allow(dead_code)]
    id: [u8; 16],
    #[allow(dead_code)]
    request_hash: [u8; 32],
    outcome: BridgeOutcome,
}

fn route_abc_header(
    abc: &[u8],
) -> Result<(&'static str, &'static str, &'static str, &'static str), AaceCliError> {
    if abc.len() < 8 {
        return Err(AaceCliError::new("aace.abc/short", "ABC payload < 8 bytes"));
    }
    let profile = u16::from_le_bytes([abc[6], abc[7]]);
    let abi = if cfg!(windows) {
        "msvc-x64/priv-i32-bool-v1"
    } else {
        "aapcs64/priv-i32-bool-v1"
    };
    // (mir_schema, mode, abi, execution)
    match profile {
        1 => Ok((
            "auto.mir.av-probe/1",
            "native_objects",
            abi,
            "native-object",
        )),
        2 => Ok(("auto.mir.av-data/1", "native_objects", abi, "native-object")),
        3 => Ok((
            "auto.mir.av-owned/1",
            "native_objects",
            abi,
            "native-object",
        )),
        4 => Ok((
            "auto.mir.av-collections/1",
            "native_hosted_collections",
            "mn.collections.cell/3",
            "native-hosted-collections",
        )),
        6 => Ok((
            "auto.mir.av-closures/1",
            "native_hosted_collections",
            "mn.collections.cell/3",
            "native-hosted-collections",
        )),
        7 => Ok((
            "auto.mir.av-entry-unit/1",
            "native_objects",
            abi,
            "native-object",
        )),
        other => Err(AaceCliError::new(
            "aace.abc/unsupported-profile",
            format!("unsupported ABC profile id {other} for native build"),
        )),
    }
}

// AAC writes a counted capability table after the 32-byte header for
// owned and collections ABC. Only forward pure record/text declarations.
// The bridge still admits the module and checks the exact capability set.
fn record_capabilities(abc: &[u8]) -> Result<Vec<String>, AaceCliError> {
    let invalid = || AaceCliError::new("aace.abc/capabilities", "invalid record capability table");
    let header = abc.get(..8).ok_or_else(invalid)?;
    if !matches!(
        &header[4..],
        [2, 0, 3, 0] | [3, 0, 4, 0] | [4, 0, 5, 0] | [5, 0, 6, 0]
    ) {
        return Ok(Vec::new());
    }
    if &header[..4] != b"AVAD" {
        return Err(invalid());
    }
    let mut table = abc.get(32..).ok_or_else(invalid)?;
    let word = |bytes: &mut &[u8]| -> Result<usize, AaceCliError> {
        let (n, rest) = bytes.split_first_chunk::<2>().ok_or_else(invalid)?;
        *bytes = rest;
        Ok(u16::from_le_bytes(*n) as usize)
    };
    let count = word(&mut table)?;
    let mut caps = Vec::new();
    for _ in 0..count {
        let len = word(&mut table)?;
        let (name, rest) = table.split_at_checked(len).ok_or_else(invalid)?;
        table = rest;
        let cap = std::str::from_utf8(name).map_err(|_| invalid())?;
        let allowed = matches!(
            cap,
            "ac.runtime.text.v1"
                | "av.aggregates/1"
                | "platform.mem"
                | "platform.file"
                | "platform.file.path"
                | "platform.clock"
                | "platform.env"
                | "platform.stdout"
                | "platform.stderr"
                | "platform.process"
                | "platform.fs"
                | "platform.time"
                | "platform.args"
        );
        if !allowed {
            return Err(invalid());
        }
        if caps.iter().any(|old| old == cap) {
            return Err(invalid());
        }
        caps.push(cap.to_owned());
    }
    Ok(caps)
}

fn aq01_body_hash(metadata: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(8 + metadata.len() + payload.len());
    buf.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    buf.extend_from_slice(metadata);
    buf.extend_from_slice(payload);
    blake3_hash_bytes(&buf)
}

#[derive(Clone, Debug)]
struct ExperimentalCodegenCli {
    opt_level: String,
    regalloc_algorithm: String,
    witness_out: Option<PathBuf>,
    fault_inject: Option<(String, usize)>,
    fn_cache_dir: Option<PathBuf>,
    fn_cache_forbid_emit: bool,
    parallel_threads: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CliWitnessObj {
    symbol: String,
    len: u32,
    blake3: String,
    #[serde(default)]
    cache_hit: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CliWitnessNonApplicable {
    symbol: String,
    role: String,
    len: u32,
    blake3: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CliWitnessIsa {
    target: String,
    abi: String,
    external_c_abi: String,
    call_conv: String,
    cranelift_version: String,
    regalloc2_version: String,
    opt_level: String,
    regalloc_algorithm: String,
    flags: BTreeMap<String, String>,
    features: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CliWitnessReadback {
    isa_reads: usize,
    identity_blake3: String,
    units_blake3: String,
    symbols: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CliExperimentWitness {
    schema: String,
    status: String,
    #[serde(default)]
    failure_code: Option<String>,
    #[serde(default)]
    failure_message: Option<String>,
    config_blake3: String,
    purpose: String,
    request_id: [u8; 16],
    request_hash: [u8; 32],
    abc_blake3: String,
    mode: String,
    domains: BTreeMap<String, String>,
    mir_schema: String,
    capabilities: Vec<String>,
    inputs: serde_json::Value,
    mir_rules_version: String,
    bridge_blake3: String,
    tool_digest: String,
    runtime_blake3: String,
    #[serde(default)]
    isa_identity: Option<CliWitnessIsa>,
    #[serde(default)]
    isa_identity_blake3: Option<String>,
    #[serde(default)]
    readback: Option<CliWitnessReadback>,
    collection_units: Vec<CliWitnessObj>,
    non_applicable_objects: Vec<CliWitnessNonApplicable>,
    #[serde(default)]
    wrapper: Option<CliWitnessObj>,
    #[serde(default)]
    runtime: Option<String>,
    #[serde(default)]
    fn_cache: Option<serde_json::Value>,
    #[serde(default)]
    parallel: Option<serde_json::Value>,
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn blake3_file_hex_cli(path: &Path) -> Result<String, AaceCliError> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        AaceCliError::new("aace.bridge/io", format!("stat {}: {e}", path.display()))
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(AaceCliError::new(
            "aace.bridge/io",
            format!("expected regular file {}", path.display()),
        ));
    }
    let bytes = fs::read(path).map_err(|e| {
        AaceCliError::new("aace.bridge/io", format!("read {}: {e}", path.display()))
    })?;
    Ok(hex_bytes(&blake3_hash_bytes(&bytes)))
}

struct CliExpectedWitness<'a> {
    config_blake3: &'a str,
    purpose: &'a str,
    request_id: [u8; 16],
    request_hash: [u8; 32],
    abc_blake3: &'a str,
    mode: &'a str,
    target: &'a str,
    abi: &'a str,
    execution: &'a str,
    mir_schema: &'a str,
    bridge_blake3: &'a str,
    sdk_digest: &'a str,
    runtime_blake3: &'a str,
    opt_level: &'a str,
    regalloc_algorithm: &'a str,
    capabilities: &'a [String],
}

fn parse_and_verify_ar01(
    resp: &[u8],
    id: [u8; 16],
    hash: [u8; 32],
) -> Result<(Vec<(String, Vec<u8>)>, Vec<u8>, String, String), AaceCliError> {
    if resp.len() < 44 || &resp[0..4] != b"AR01" {
        return Err(AaceCliError::new(
            "aace.bridge/bad-frame",
            format!("invalid AR01 response ({} bytes)", resp.len()),
        ));
    }
    let r_meta_len = u32::from_le_bytes(resp[4..8].try_into().unwrap()) as usize;
    let r_pay_len = u32::from_le_bytes(resp[8..12].try_into().unwrap()) as usize;
    if 44 + r_meta_len + r_pay_len != resp.len() {
        return Err(AaceCliError::new(
            "aace.bridge/bad-frame",
            "AR01 frame length mismatch",
        ));
    }
    let r_meta = &resp[44..44 + r_meta_len];
    let r_pay = &resp[44 + r_meta_len..];
    let r_hash = aq01_body_hash(r_meta, r_pay);
    if &resp[12..44] != r_hash.as_slice() {
        return Err(AaceCliError::new(
            "aace.bridge/bad-checksum",
            "AR01 frame checksum mismatch",
        ));
    }
    let parsed: BridgeResponse = serde_json::from_slice(r_meta)
        .map_err(|e| AaceCliError::new("aace.bridge/decode", e.to_string()))?;
    if parsed.id != id || parsed.request_hash != hash {
        return Err(AaceCliError::new(
            "aace.bridge/identity",
            "AR01 response does not match AQ01 request",
        ));
    }
    match parsed.outcome {
        BridgeOutcome::Objects {
            units,
            wrapper,
            runtime,
            ..
        } => {
            let mut rem = r_pay;
            let mut out_units = Vec::with_capacity(units.len());
            for u in units {
                let len = u.len as usize;
                if rem.len() < len {
                    return Err(AaceCliError::new(
                        "aace.bridge/truncated",
                        "truncated unit object bytes",
                    ));
                }
                let (obj, rest) = rem.split_at(len);
                if blake3_hash_bytes(obj) != u.hash {
                    return Err(AaceCliError::new(
                        "aace.bridge/object-hash",
                        format!("object `{}` blake3 mismatch", u.symbol),
                    ));
                }
                out_units.push((u.symbol, obj.to_vec()));
                rem = rest;
            }
            if rem.len() != wrapper.len as usize || blake3_hash_bytes(rem) != wrapper.hash {
                return Err(AaceCliError::new(
                    "aace.bridge/wrapper-hash",
                    "wrapper object digest mismatch",
                ));
            }
            Ok((out_units, rem.to_vec(), wrapper.symbol, runtime))
        }
        BridgeOutcome::Failure { error } => Err(AaceCliError::new(
            "aace.bridge/rejected",
            format!("bridge failure: {error}"),
        )),
        BridgeOutcome::Value { .. } => Err(AaceCliError::new(
            "aace.bridge/unexpected",
            "bridge returned Value instead of Objects",
        )),
    }
}

fn verify_cli_experiment_witness(
    witness_bytes: &[u8],
    exp: &CliExpectedWitness<'_>,
    units: &[(String, Vec<u8>)],
    wrapper_symbol: &str,
    wrapper: &[u8],
    runtime_kind: &str,
) -> Result<CliExperimentWitness, AaceCliError> {
    let w: CliExperimentWitness = serde_json::from_slice(witness_bytes).map_err(|e| {
        AaceCliError::new(
            "aace.bridge/witness-decode",
            format!("bad witness JSON: {e}"),
        )
    })?;
    if w.schema != "aace.bridge-codegen-witness/1" {
        return Err(AaceCliError::new(
            "aace.bridge/witness-schema",
            format!("unexpected witness schema `{}`", w.schema),
        ));
    }
    if w.status != "ok" {
        return Err(AaceCliError::new(
            w.failure_code
                .as_deref()
                .unwrap_or("aace.bridge/witness-failed"),
            w.failure_message
                .as_deref()
                .unwrap_or("experimental bridge witness reported failure"),
        ));
    }
    if w.config_blake3 != exp.config_blake3
        || w.purpose != exp.purpose
        || w.bridge_blake3 != exp.bridge_blake3
        || w.tool_digest != exp.sdk_digest
        || w.runtime_blake3 != exp.runtime_blake3
        || w.mir_rules_version != "off"
    {
        return Err(AaceCliError::new(
            "aace.bridge/witness-identity",
            "witness config, tool, SDK, runtime, or mir_rules binding mismatch",
        ));
    }
    if w.request_id != exp.request_id
        || w.request_hash != exp.request_hash
        || w.abc_blake3 != exp.abc_blake3
        || w.mode != exp.mode
        || w.mir_schema != exp.mir_schema
        || w.capabilities != exp.capabilities
        || !w.inputs.is_object()
        || w.domains.get("target").map(String::as_str) != Some(exp.target)
        || w.domains.get("abi").map(String::as_str) != Some(exp.abi)
        || w.domains.get("execution").map(String::as_str) != Some(exp.execution)
    {
        return Err(AaceCliError::new(
            "aace.bridge/witness-request",
            "witness request, ABC, mode, or domains mismatch",
        ));
    }
    let Some(ref isa) = w.isa_identity else {
        return Err(AaceCliError::new(
            "aace.bridge/witness-isa",
            "witness missing isa_identity",
        ));
    };
    if isa.target != exp.target
        || isa.abi.is_empty()
        || isa.external_c_abi.is_empty()
        || isa.call_conv.is_empty()
        || isa.cranelift_version.is_empty()
        || isa.regalloc2_version.is_empty()
        || isa.opt_level != exp.opt_level
        || isa.regalloc_algorithm != exp.regalloc_algorithm
        || isa.flags.get("is_pic").map(String::as_str) != Some("false")
        || isa.flags.get("enable_verifier").map(String::as_str) != Some("true")
        || isa.features.get("has_lse").is_none_or(String::is_empty)
    {
        return Err(AaceCliError::new(
            "aace.bridge/witness-isa",
            format!(
                "witness ISA ({}/{}) differs from expected ({}/{})",
                isa.opt_level, isa.regalloc_algorithm, exp.opt_level, exp.regalloc_algorithm
            ),
        ));
    }
    let Some(ref rb) = w.readback else {
        return Err(AaceCliError::new(
            "aace.bridge/witness-readback",
            "witness missing ISA readback",
        ));
    };
    let expected_emitted_units = if let Some(ref fc) = w.fn_cache {
        let total = fc.get("total_units").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let hits = fc.get("hits").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let misses = fc.get("misses").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let emitted = fc
            .get("emitted_units")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        if total != w.collection_units.len() || hits + misses != total || emitted != misses {
            return Err(AaceCliError::new(
                "aace.bridge/witness-fn-cache",
                "witness fn_cache counters inconsistent",
            ));
        }
        emitted
    } else {
        w.collection_units.len()
    };
    if w.collection_units.is_empty()
        || rb.isa_reads != expected_emitted_units
        || rb.symbols.len() != expected_emitted_units
        || rb.units_blake3.is_empty()
        || w.isa_identity_blake3.as_deref() != Some(rb.identity_blake3.as_str())
    {
        return Err(AaceCliError::new(
            "aace.bridge/witness-readback",
            "witness ISA readback count or identity digest mismatch",
        ));
    }
    if w.runtime.as_deref() != Some(runtime_kind) {
        return Err(AaceCliError::new(
            "aace.bridge/witness-runtime",
            "witness runtime kind differs from AR01 outcome",
        ));
    }
    if units.len() != w.collection_units.len() + w.non_applicable_objects.len() {
        return Err(AaceCliError::new(
            "aace.bridge/witness-units",
            "AR01 object count differs from witness",
        ));
    }
    let mut emitted_rb_idx = 0usize;
    for (idx, (sym, bytes)) in units.iter().enumerate() {
        let actual_hex = hex_bytes(&blake3_hash_bytes(bytes));
        if idx < w.collection_units.len() {
            let cu = &w.collection_units[idx];
            if cu.symbol != *sym || cu.len as usize != bytes.len() || cu.blake3 != actual_hex {
                return Err(AaceCliError::new(
                    "aace.bridge/witness-units",
                    format!("collection unit #{idx} (`{sym}`) mismatches witness"),
                ));
            }
            if !cu.cache_hit.unwrap_or(false) {
                if rb.symbols.get(emitted_rb_idx) != Some(sym) {
                    return Err(AaceCliError::new(
                        "aace.bridge/witness-units",
                        format!("emitted collection unit #{idx} (`{sym}`) mismatches ISA readback"),
                    ));
                }
                emitted_rb_idx += 1;
            }
        } else {
            let na = &w.non_applicable_objects[idx - w.collection_units.len()];
            if na.role.is_empty()
                || na.symbol != *sym
                || na.len as usize != bytes.len()
                || na.blake3 != actual_hex
            {
                return Err(AaceCliError::new(
                    "aace.bridge/witness-units",
                    format!("non-applicable object #{idx} (`{sym}`) mismatches witness"),
                ));
            }
        }
    }
    if emitted_rb_idx != expected_emitted_units {
        return Err(AaceCliError::new(
            "aace.bridge/witness-readback",
            "emitted unit count differs from ISA readback count",
        ));
    }
    let Some(ref ww) = w.wrapper else {
        return Err(AaceCliError::new(
            "aace.bridge/witness-wrapper",
            "witness missing wrapper",
        ));
    };
    let wrap_hex = hex_bytes(&blake3_hash_bytes(wrapper));
    if ww.symbol != wrapper_symbol || ww.len as usize != wrapper.len() || ww.blake3 != wrap_hex {
        return Err(AaceCliError::new(
            "aace.bridge/witness-wrapper",
            "wrapper symbol, length, or digest mismatches witness",
        ));
    }
    Ok(w)
}

fn invoke_sdk_bridge(
    sdk: &ValidatedAaceSdk,
    abc: &[u8],
    package: &str,
    aace_invocations: &mut u64,
    work: &Path,
    exp: Option<&ExperimentalCodegenCli>,
) -> Result<
    (
        Vec<(String, Vec<u8>)>,
        Vec<u8>,
        String,
        String,
        Option<serde_json::Value>,
    ),
    AaceCliError,
> {
    let (mir_schema, mode, abi, execution) = route_abc_header(abc)?;
    let capabilities = record_capabilities(abc)?;
    let abc_hash = blake3_hash_bytes(abc);
    let sdk_hash = blake3_hash_bytes(sdk.manifest.sdk_digest.as_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&abc_hash[..16]);
    let lang_nonce = u64::from_le_bytes(abc_hash[0..8].try_into().unwrap()) | 1u64;

    let passes_hash = if let Some(exp_cfg) = exp {
        if matches!(mode, "native_hosted_collections" | "native_collections") {
            let tag = format!(
                "{}:exp:{}:{}:off",
                sdk.manifest.tools.aac.sha256, exp_cfg.opt_level, exp_cfg.regalloc_algorithm
            );
            blake3_hash_bytes(tag.as_bytes())
        } else {
            blake3_hash_bytes(sdk.manifest.tools.aac.sha256.as_bytes())
        }
    } else {
        blake3_hash_bytes(sdk.manifest.tools.aac.sha256.as_bytes())
    };

    let req = BridgeRequest {
        id,
        mode: mode.to_string(),
        domains: BridgeDomains {
            build: AACE_HOST_TARGET.to_string(),
            host: AACE_HOST_TARGET.to_string(),
            target: AACE_HOST_TARGET.to_string(),
            abi: abi.to_string(),
            execution: execution.to_string(),
        },
        inputs: BridgeInputIdentity {
            source: abc_hash,
            grammar: blake3_hash_bytes(sdk.manifest.frontend_digest.as_bytes()),
            passes: passes_hash,
            stdlib: blake3_hash_bytes(sdk.manifest.stdlib_digest.as_bytes()),
            dependencies: sdk_hash,
        },
        owner: format!("{package}.main"),
        mir_schema: mir_schema.to_string(),
        options: BridgeOptions {
            remaining_ms: 30_000,
            lang_nonce,
        },
        capabilities: capabilities.clone(),
        globals: Vec::new(),
        initializers: Vec::new(),
    };

    let meta_bytes = serde_json::to_vec(&req)
        .map_err(|e| AaceCliError::new("aace.bridge/encode", e.to_string()))?;
    let hash = aq01_body_hash(&meta_bytes, abc);

    let mut frame = Vec::with_capacity(44 + meta_bytes.len() + abc.len());
    frame.extend_from_slice(b"AQ01");
    frame.extend_from_slice(&(meta_bytes.len() as u32).to_le_bytes());
    frame.extend_from_slice(&(abc.len() as u32).to_le_bytes());
    frame.extend_from_slice(&hash);
    frame.extend_from_slice(&meta_bytes);
    frame.extend_from_slice(abc);

    let use_exp_worker =
        exp.is_some() && matches!(mode, "native_hosted_collections" | "native_collections");
    let mut exp_run_state = None;

    let mut cmd = Command::new(&sdk.bridge_path);
    cmd.env_remove("ACE_AAC_FOREIGN_CONFIG")
        .env_remove("ACE_AAC_FOREIGN_CONFIG_BLAKE3");
    if use_exp_worker {
        let exp_cfg = exp.unwrap();
        let bridge_b3 = blake3_file_hex_cli(&sdk.bridge_path)?;
        let rt_path = sdk
            .sdk_root
            .join("lib/runtime-dev/libace_collections_runtime.a");
        let rt_b3 = blake3_file_hex_cli(&rt_path)?;
        let mut cfg_json = serde_json::json!({
            "schema": "aace.bridge-codegen-experiment/1",
            "purpose": "m8-aace-cli-build",
            "target": AACE_HOST_TARGET,
            "abi": abi,
            "mode": mode,
            "opt_level": exp_cfg.opt_level,
            "regalloc_algorithm": exp_cfg.regalloc_algorithm,
            "mir_rules_version": "off",
            "bridge_blake3": bridge_b3,
            "tool_digest": sdk.manifest.sdk_digest,
            "runtime_blake3": rt_b3,
        });
        if let Some((ref fk, idx)) = exp_cfg.fault_inject {
            cfg_json["fault_inject"] = serde_json::json!({
                "unit_index": idx,
                "kind": fk,
            });
        }
        if let Some(ref fc_dir) = exp_cfg.fn_cache_dir {
            cfg_json["fn_cache"] = serde_json::json!({
                "cache_dir": fc_dir.to_string_lossy(),
                "max_bytes": 536870912u64,
                "forbid_emit": exp_cfg.fn_cache_forbid_emit,
            });
        }
        if let Some(threads) = exp_cfg.parallel_threads {
            cfg_json["parallel_threads"] = serde_json::json!(threads);
        }
        let cfg_bytes = serde_json::to_vec_pretty(&cfg_json)
            .map_err(|e| AaceCliError::new("aace.bridge/encode", e.to_string()))?;
        let cfg_b3_hex = hex_bytes(&blake3_hash_bytes(&cfg_bytes));
        let cfg_path = work.join("exp-codegen-config.json");
        let wit_path = work.join("exp-codegen-witness.json");
        fs::write(&cfg_path, &cfg_bytes)
            .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;
        cmd.arg("--worker-experiment")
            .arg(&cfg_path)
            .arg(&cfg_b3_hex)
            .arg(&wit_path);
        exp_run_state = Some((cfg_b3_hex, bridge_b3, rt_b3, wit_path));
    } else {
        cmd.arg("--worker");
    }

    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            AaceCliError::new(
                "aace.bridge/spawn",
                format!("spawn SDK bridge {}: {e}", sdk.bridge_path.display()),
            )
        })?;
    // Count the worker even if it later rejects the request or fails to reply.
    *aace_invocations += 1;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&frame)
            .map_err(|e| AaceCliError::new("aace.bridge/write", e.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| AaceCliError::new("aace.bridge/wait", e.to_string()))?;
    if !output.status.success() {
        return Err(AaceCliError::new(
            "aace.bridge/failed",
            format!(
                "bridge exited {:?}: {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    let (out_units, wrapper_bytes, wrapper_symbol, runtime) =
        parse_and_verify_ar01(&output.stdout, id, hash)?;

    let exp_summary = if let Some((cfg_b3_hex, bridge_b3, rt_b3, wit_path)) = exp_run_state {
        let exp_cfg = exp.unwrap();
        let wit_bytes = fs::read(&wit_path).map_err(|e| {
            AaceCliError::new(
                "aace.bridge/witness-missing",
                format!("read witness {}: {e}", wit_path.display()),
            )
        })?;
        let abc_hex = hex_bytes(&abc_hash);
        let expected_w = CliExpectedWitness {
            config_blake3: &cfg_b3_hex,
            purpose: "m8-aace-cli-build",
            request_id: id,
            request_hash: hash,
            abc_blake3: &abc_hex,
            mode,
            target: AACE_HOST_TARGET,
            abi,
            execution,
            mir_schema,
            bridge_blake3: &bridge_b3,
            sdk_digest: &sdk.manifest.sdk_digest,
            runtime_blake3: &rt_b3,
            opt_level: &exp_cfg.opt_level,
            regalloc_algorithm: &exp_cfg.regalloc_algorithm,
            capabilities: &capabilities,
        };
        let verified = verify_cli_experiment_witness(
            &wit_bytes,
            &expected_w,
            &out_units,
            &wrapper_symbol,
            &wrapper_bytes,
            &runtime,
        )?;
        if let Some(ref dest) = exp_cfg.witness_out {
            if dest.exists() {
                return Err(AaceCliError::new(
                    "aace.bridge/witness-exists",
                    format!("witness output already exists: {}", dest.display()),
                ));
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;
            }
            fs::write(dest, &wit_bytes)
                .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;
        }
        Some(serde_json::json!({
            "applicable": true,
            "mode": mode,
            "opt_level": exp_cfg.opt_level,
            "regalloc_algorithm": exp_cfg.regalloc_algorithm,
            "mir_rules_version": "off",
            "isa_identity_blake3": verified.isa_identity_blake3,
            "isa_reads": verified.readback.as_ref().map(|r| r.isa_reads).unwrap_or(0),
            "collection_units": verified.collection_units.len(),
            "fn_cache": verified.fn_cache,
            "parallel": verified.parallel,
            "non_applicable_objects": verified.non_applicable_objects.len(),
            "witness_blake3": hex_bytes(&blake3_hash_bytes(&wit_bytes)),
        }))
    } else if let Some(exp_cfg) = exp {
        let non_app = serde_json::json!({
            "schema": "aace.bridge-codegen-non-applicable/1",
            "applicable": false,
            "reason": "non_collections_mode",
            "mode": mode,
            "requested_opt_level": exp_cfg.opt_level,
            "requested_regalloc_algorithm": exp_cfg.regalloc_algorithm,
            "mir_rules_version": "off",
            "units_count": out_units.len(),
        });
        if let Some(ref dest) = exp_cfg.witness_out {
            if dest.exists() {
                return Err(AaceCliError::new(
                    "aace.bridge/witness-exists",
                    format!("witness output already exists: {}", dest.display()),
                ));
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;
            }
            let raw = serde_json::to_vec_pretty(&non_app)
                .map_err(|e| AaceCliError::new("aace.bridge/encode", e.to_string()))?;
            fs::write(dest, &raw)
                .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;
        }
        Some(non_app)
    } else {
        None
    };

    Ok((
        out_units,
        wrapper_bytes,
        wrapper_symbol,
        runtime,
        exp_summary,
    ))
}

fn locate_lld(explicit: Option<&Path>) -> Result<PathBuf, AaceCliError> {
    if let Some(p) = explicit {
        if p.is_file() {
            return Ok(p.to_path_buf());
        }
        return Err(AaceCliError::new(
            "aace.link/missing-linker",
            format!("explicit linker missing: {}", p.display()),
        ));
    }
    // Keep the explicit AACE branch free of RACE linker/driver entry points.
    let override_name = if cfg!(windows) {
        "AC741_RUST_LLD"
    } else {
        "ACE_LINUX_ELF_LINKER"
    };
    if let Some(p) = env::var_os(override_name) {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Ok(pb);
        }
        return Err(AaceCliError::new(
            "aace.link/missing-linker",
            format!("{override_name} names a missing linker: {}", pb.display()),
        ));
    }
    if let Ok(out) = Command::new("rustc").args(["--print", "sysroot"]).output() {
        if out.status.success() {
            let sr = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            let bin = sr.join("lib/rustlib").join(AACE_HOST_TARGET).join("bin");
            let cand = bin.join(if cfg!(windows) {
                "rust-lld.exe"
            } else {
                "gcc-ld/ld.lld"
            });
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    Err(AaceCliError::new(
        "aace.link/missing-linker",
        format!("cannot locate native LLD (set --linker or {override_name})"),
    ))
}

// Same Windows Kits selection as the standalone station verifier. Requiring
// both import libraries prevents accidentally linking against another target.
fn windows_sdk_um_dir() -> Result<PathBuf, AaceCliError> {
    let usable = |path: &Path| {
        path.is_absolute()
            && path.join("kernel32.lib").is_file()
            && path.join("bcrypt.lib").is_file()
    };
    let override_dir = env::var_os("AC741_SDK_UM_LIB").map(PathBuf::from);
    let selected = if let Some(dir) = override_dir {
        usable(&dir).then_some(dir)
    } else {
        env::var_os("ProgramFiles(x86)").and_then(|base| {
            let root = PathBuf::from(base).join("Windows Kits/10/Lib");
            fs::read_dir(root)
                .ok()?
                .filter_map(|entry| {
                    let dir = entry.ok()?.path();
                    let version = dir
                        .file_name()?
                        .to_str()?
                        .split('.')
                        .map(str::parse::<u32>)
                        .collect::<Result<Vec<_>, _>>()
                        .ok()?;
                    let um = dir.join("um/x64");
                    usable(&um).then_some((version, um))
                })
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, dir)| dir)
        })
    };
    selected.ok_or_else(|| AaceCliError::new(
        "aace.link/missing-sdk", "set AC741_SDK_UM_LIB to the x64 Windows SDK um directory containing kernel32.lib and bcrypt.lib",
    ))
}

fn link_native(
    lld: &Path,
    stage_dir: &Path,
    units: &[(String, Vec<u8>)],
    wrapper: &[u8],
    wrapper_symbol: &str,
    runtime_kind: &str,
    sdk: &ValidatedAaceSdk,
    out_bin: &Path,
) -> Result<(), AaceCliError> {
    let mut obj_paths = Vec::with_capacity(units.len() + 1);
    let wrap_path = stage_dir.join("00-ac_start.o");
    fs::write(&wrap_path, wrapper).map_err(|e| AaceCliError::new("aace.link/io", e.to_string()))?;
    obj_paths.push(wrap_path);
    for (idx, (sym, bytes)) in units.iter().enumerate() {
        let safe: String = sym
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let p = stage_dir.join(format!("{:02}-{safe}.o", idx + 1));
        fs::write(&p, bytes).map_err(|e| AaceCliError::new("aace.link/io", e.to_string()))?;
        obj_paths.push(p);
    }
    if let Some(parent) = out_bin.parent() {
        fs::create_dir_all(parent).map_err(|e| AaceCliError::new("aace.link/io", e.to_string()))?;
    }
    let mut cmd = Command::new(lld);
    if cfg!(windows) {
        let um = windows_sdk_um_dir()?;
        cmd.args([
            "-flavor",
            "link",
            "/nologo",
            "/machine:x64",
            "/subsystem:console",
        ])
        .arg(format!("/entry:{wrapper_symbol}"))
        .arg(format!("/out:{}", out_bin.display()))
        .arg(format!("/libpath:{}", um.display()))
        .args(&obj_paths)
        .args(["kernel32.lib", "bcrypt.lib"]);
    } else {
        cmd.arg("--entry=_start")
            .arg("-static")
            .arg("--build-id=none");
        if runtime_kind != "none" {
            cmd.arg("--gc-sections");
        }
        cmd.arg("-o").arg(out_bin).args(&obj_paths);
    }
    if runtime_kind == "collections" {
        cmd.arg(&sdk.collections_runtime_path);
    } else if runtime_kind == "text" {
        // Link only an archive covered by validate_sdk_manifest. A sibling
        // file on disk is not evidence that it belongs to this SDK.
        let archive = if cfg!(windows) {
            "lib/runtime-dev/ac_text_runtime.lib"
        } else {
            "lib/runtime-dev/libac_text_runtime.a"
        };
        if !sdk
            .manifest
            .runtime_archives
            .iter()
            .any(|e| e.rel_path == archive)
        {
            return Err(AaceCliError::new(
                "aace.sdk/missing-file",
                format!("SDK runtime_archives must include {archive}"),
            ));
        }
        cmd.arg(sdk.sdk_root.join(archive));
    }
    let out = cmd.output().map_err(|e| {
        AaceCliError::new(
            "aace.link/spawn",
            format!("spawn linker {}: {e}", lld.display()),
        )
    })?;
    if !out.status.success() {
        return Err(AaceCliError::new(
            "aace.link/failed",
            format!(
                "linker exited {:?}: {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(out_bin, fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pure data format projection: AAC verified `hir(...)` -> `aa2r.checked-hir/1`
// (ZERO RACE crates, ZERO Rust codegen — pure structural projection!)
// ---------------------------------------------------------------------------

fn extract_quoted_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}: \"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_bare_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}: ");
    let start = line.find(&needle)? + needle.len();
    let rest = line[start..].trim_start();
    let end = rest
        .find(|c: char| matches!(c, ';' | '}' | ',' | ' ' | '\t'))
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

fn extract_quoted_list(line: &str, key: &str) -> Vec<String> {
    let needle = format!("{key}: [");
    let Some(start) = line.find(&needle) else {
        return Vec::new();
    };
    let rest = &line[start + needle.len()..];
    let Some(end) = rest.find(']') else {
        return Vec::new();
    };
    let inner = &rest[..end];
    let mut out = Vec::new();
    let mut cur = inner;
    while let Some(q1) = cur.find('"') {
        let after = &cur[q1 + 1..];
        let Some(q2) = after.find('"') else { break };
        out.push(after[..q2].to_string());
        cur = &after[q2 + 1..];
    }
    out
}

fn project_aac_verified_hir_to_aa2r(hir_text: &str, package: &str) -> Result<String, AaceCliError> {
    if !hir_text.trim_start().starts_with("hir(") {
        return Err(AaceCliError::new(
            "aace.hir/not-verified",
            "expected verified AAC `hir(...)` output before aa2r projection",
        ));
    }

    // Pass 1: collect types, declarations, and bodies
    let mut type_id_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut type_lines: Vec<String> = Vec::new();
    let mut fn_ret_map: BTreeMap<String, usize> = BTreeMap::new();

    let mut mod_names: Vec<String> = vec!["main".to_string()];
    let mut mod_ids: BTreeMap<String, usize> = BTreeMap::new();
    mod_ids.insert("main".to_string(), 0);

    struct DefRec {
        did: usize,
        mid: usize,
        clean_name: String,
        fn_tid: usize,
        ret_tid: usize,
        body_sym: String,
    }
    let mut def_id_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut defs: Vec<DefRec> = Vec::new();
    let mut entry_did: Option<usize> = None;

    struct RawBody {
        sym: String,
        owner_sym: String,
        entry_blk_sym: String,
        locals: Vec<String>,
        places: Vec<String>,
        exprs: Vec<String>,
        blocks: Vec<String>,
    }
    let mut bodies: Vec<RawBody> = Vec::new();
    let mut cur_body: Option<RawBody> = None;

    for raw_line in hir_text.lines() {
        let line = raw_line.trim();
        if line.starts_with("type ") {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let sym = toks.next().unwrap_or("").to_string();
            let kind = toks.next().unwrap_or("");
            let tid = type_lines.len();
            type_id_map.insert(sym.clone(), tid);
            match kind {
                "i8" | "u8" | "i32" | "u32" | "i64" | "u64" | "f32" | "f64" | "bool" | "char"
                | "str" | "Str" | "unit" => {
                    type_lines.push(format!("TYPE\t{tid}\t{kind}\n"));
                }
                "function" => {
                    let params = extract_quoted_list(line, "params");
                    let res_sym = extract_quoted_field(line, "result").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing fn result: {line}"))
                    })?;
                    let ret_tid = *type_id_map.get(&res_sym).ok_or_else(|| {
                        AaceCliError::new(
                            "aace.hir/parse",
                            format!("unknown result type `{res_sym}`"),
                        )
                    })?;
                    fn_ret_map.insert(sym, ret_tid);
                    type_lines.push(format!("TYPE\t{tid}\tfn\t{}\t{ret_tid}\n", params.len()));
                }
                other => {
                    return Err(AaceCliError::new(
                        "aace.hir/unsupported-type",
                        format!("unsupported HIR type kind `{other}` in `{line}`"),
                    ));
                }
            }
        } else if line.starts_with("function ") {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let dsym = toks.next().unwrap_or("").to_string();
            let tsym = toks.next().unwrap_or("").to_string();
            let full_name = extract_quoted_field(line, "name").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing fn name: {line}"))
            })?;
            let body_sym = extract_quoted_field(line, "body").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing fn body: {line}"))
            })?;
            let fn_tid = *type_id_map.get(&tsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("unknown fn type `{tsym}`"))
            })?;
            let ret_tid = *fn_ret_map.get(&tsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing fn ret for `{tsym}`"))
            })?;
            let (mid, clean_name) =
                if let Some(rest) = full_name.strip_prefix(&format!("{package}.")) {
                    if let Some((mname, fname)) = rest.rsplit_once('.') {
                        let m_clean = mname.replace('.', "_");
                        let mid = if let Some(&id) = mod_ids.get(&m_clean) {
                            id
                        } else {
                            let id = mod_names.len();
                            mod_names.push(m_clean.clone());
                            mod_ids.insert(m_clean, id);
                            id
                        };
                        (mid, fname.to_string())
                    } else {
                        (0, rest.to_string())
                    }
                } else if let Some((mname, fname)) = full_name.rsplit_once('.') {
                    let m_clean = mname.replace('.', "_");
                    let mid = if let Some(&id) = mod_ids.get(&m_clean) {
                        id
                    } else {
                        let id = mod_names.len();
                        mod_names.push(m_clean.clone());
                        mod_ids.insert(m_clean, id);
                        id
                    };
                    (mid, fname.to_string())
                } else {
                    (0, full_name.clone())
                };
            let did = defs.len();
            if mid == 0 && clean_name == "main" {
                entry_did = Some(did);
            }
            def_id_map.insert(dsym, did);
            defs.push(DefRec {
                did,
                mid,
                clean_name,
                fn_tid,
                ret_tid,
                body_sym,
            });
        } else if line.starts_with("body ") {
            if let Some(prev) = cur_body.take() {
                bodies.push(prev);
            }
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let bsym = toks.next().unwrap_or("").to_string();
            let owner_sym = extract_quoted_field(line, "owner").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing body owner: {line}"))
            })?;
            let entry_blk_sym = extract_quoted_field(line, "entry").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing body entry: {line}"))
            })?;
            cur_body = Some(RawBody {
                sym: bsym,
                owner_sym,
                entry_blk_sym,
                locals: Vec::new(),
                places: Vec::new(),
                exprs: Vec::new(),
                blocks: Vec::new(),
            });
        } else if let Some(ref mut b) = cur_body {
            if line.starts_with("local ") {
                b.locals.push(line.to_string());
            } else if line.starts_with("place ") {
                b.places.push(line.to_string());
            } else if line.starts_with("expr ") {
                b.exprs.push(line.to_string());
            } else if line.starts_with("block ") {
                b.blocks.push(line.to_string());
            }
        }
    }
    if let Some(prev) = cur_body.take() {
        bodies.push(prev);
    }

    let entry_did = entry_did.ok_or_else(|| {
        AaceCliError::new(
            "aace.hir/no-main",
            "no `main` function found in verified HIR",
        )
    })?;

    let mut body_sym_to_id: BTreeMap<String, usize> = BTreeMap::new();
    for (bid, b) in bodies.iter().enumerate() {
        body_sym_to_id.insert(b.sym.clone(), bid);
    }

    let mut out = String::new();
    out.push_str("AA2R_HIR\t1\n");
    out.push_str("SCHEMA\tauto.hir.checked/1\n");
    out.push_str("STATUS\tchecked\n");
    out.push_str(&format!("PACKAGE\t{package}\n"));
    out.push_str(&format!("ENTRY\t{entry_did}\n"));
    for (mid, mname) in mod_names.iter().enumerate() {
        out.push_str(&format!("MODULE\t{mid}\t{mname}\n"));
    }
    for tl in &type_lines {
        out.push_str(tl);
    }
    for d in &defs {
        let bid = *body_sym_to_id.get(&d.body_sym).ok_or_else(|| {
            AaceCliError::new("aace.hir/parse", format!("missing body `{}`", d.body_sym))
        })?;
        out.push_str(&format!(
            "DEF\t{}\tfn\t{}\t{}\t{}\t{}\t{bid}\n",
            d.did, d.mid, d.clean_name, d.fn_tid, d.ret_tid
        ));
    }

    for (bid, b) in bodies.iter().enumerate() {
        let owner_did = *def_id_map.get(&b.owner_sym).ok_or_else(|| {
            AaceCliError::new("aace.hir/parse", format!("unknown owner `{}`", b.owner_sym))
        })?;

        // Build local/place/expr/block/loop symbol tables for this body
        let mut local_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut local_lines = Vec::new();
        for (lid, line) in b.locals.iter().enumerate() {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let lsym = toks.next().unwrap_or("").to_string();
            let tsym = toks.next().unwrap_or("").to_string();
            let ltid = *type_id_map.get(&tsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("unknown local type `{tsym}`"))
            })?;
            let lname =
                extract_quoted_field(line, "name").unwrap_or_else(|| format!("__tmp_{lid}"));
            let role = extract_bare_field(line, "role").unwrap_or_else(|| "binding".to_string());
            let pidx: i64 = extract_bare_field(line, "index")
                .and_then(|v| v.trim_end_matches("u32").parse::<i64>().ok())
                .unwrap_or(-1);
            let mutable = extract_bare_field(line, "mutable").as_deref() == Some("true");
            let flags = if mutable { 1 } else { 0 };
            local_map.insert(lsym, lid);
            local_lines.push(format!(
                "LOCAL\t{lid}\t{ltid}\t{role}\t{pidx}\t{flags}\t{lname}\n"
            ));
        }

        let mut place_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut place_lines = Vec::new();
        for (pid, line) in b.places.iter().enumerate() {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let psym = toks.next().unwrap_or("").to_string();
            let lsym = extract_quoted_field(line, "local").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing place local: {line}"))
            })?;
            let tsym = extract_quoted_field(line, "type").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing place type: {line}"))
            })?;
            let lid = *local_map.get(&lsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("unknown place local `{lsym}`"))
            })?;
            let ptid = *type_id_map.get(&tsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("unknown place type `{tsym}`"))
            })?;
            let pmut = if extract_bare_field(line, "access").as_deref() == Some("mutable") {
                1
            } else {
                0
            };
            place_map.insert(psym, pid);
            place_lines.push(format!("PLACE\t{pid}\t{lid}\t{ptid}\t{pmut}\t-\n"));
        }

        // Pre-register all expr symbols (expressions may reference earlier/later IDs)
        let mut expr_map: BTreeMap<String, usize> = BTreeMap::new();
        for (eid, line) in b.exprs.iter().enumerate() {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let esym = toks.next().unwrap_or("").to_string();
            expr_map.insert(esym, eid);
        }
        let mut expr_lines = Vec::new();
        for (eid, line) in b.exprs.iter().enumerate() {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let _esym = toks.next();
            let kind = toks.next().unwrap_or("");
            let tsym = extract_quoted_field(line, "type").ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("missing expr type: {line}"))
            })?;
            let etid = *type_id_map.get(&tsym).ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("unknown expr type `{tsym}`"))
            })?;
            let (op, a1, a2, a3, pay): (&str, i64, i64, i64, String) = match kind {
                "constant" => {
                    let raw_val = extract_bare_field(line, "value").ok_or_else(|| {
                        AaceCliError::new(
                            "aace.hir/parse",
                            format!("missing constant value: {line}"),
                        )
                    })?;
                    if raw_val == "true" || raw_val == "false" {
                        (
                            "const_bool",
                            if raw_val == "true" { 1 } else { 0 },
                            0,
                            0,
                            "-".into(),
                        )
                    } else if let Some(num_s) = raw_val.strip_suffix("i32") {
                        let v: i64 = num_s.parse().map_err(|_| {
                            AaceCliError::new(
                                "aace.hir/parse",
                                format!("bad i32 const `{raw_val}`"),
                            )
                        })?;
                        ("const_i32", v, 0, 0, "-".into())
                    } else {
                        ("const_num", 0, 0, 0, raw_val)
                    }
                }
                "read_local" => {
                    let lsym = extract_quoted_field(line, "local").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing read_local: {line}"))
                    })?;
                    let lid = *local_map.get(&lsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown local `{lsym}`"))
                    })?;
                    ("read_local", lid as i64, 0, 0, "-".into())
                }
                "binary" => {
                    let op_s = extract_bare_field(line, "op").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing binary op: {line}"))
                    })?;
                    let lhs_s = extract_quoted_field(line, "lhs").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing binary lhs: {line}"))
                    })?;
                    let rhs_s = extract_quoted_field(line, "rhs").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing binary rhs: {line}"))
                    })?;
                    let lhs = *expr_map.get(&lhs_s).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown lhs `{lhs_s}`"))
                    })?;
                    let rhs = *expr_map.get(&rhs_s).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown rhs `{rhs_s}`"))
                    })?;
                    let ovf = if line.contains("overflow: trap") {
                        1
                    } else {
                        0
                    };
                    ("binary", lhs as i64, rhs as i64, ovf, op_s)
                }
                "unary" => {
                    let op_s = extract_bare_field(line, "op").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing unary op: {line}"))
                    })?;
                    let opnd_s = extract_quoted_field(line, "operand").ok_or_else(|| {
                        AaceCliError::new(
                            "aace.hir/parse",
                            format!("missing unary operand: {line}"),
                        )
                    })?;
                    let opnd = *expr_map.get(&opnd_s).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown operand `{opnd_s}`"))
                    })?;
                    ("unary", opnd as i64, 0, 0, op_s)
                }
                "call" => {
                    let callee_s = extract_quoted_field(line, "callee").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("missing call callee: {line}"))
                    })?;
                    let callee = *def_id_map.get(&callee_s).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown callee `{callee_s}`"))
                    })?;
                    let args_syms = extract_quoted_list(line, "eval_args");
                    let payload = if args_syms.is_empty() {
                        "-".to_string()
                    } else {
                        let mut eids = Vec::with_capacity(args_syms.len());
                        for asym in &args_syms {
                            let aeid = *expr_map.get(asym).ok_or_else(|| {
                                AaceCliError::new(
                                    "aace.hir/parse",
                                    format!("unknown call arg `{asym}`"),
                                )
                            })?;
                            eids.push(aeid.to_string());
                        }
                        let bi: Vec<String> = (0..eids.len()).map(|i| format!("{i}:{i}")).collect();
                        format!("{}|{}", eids.join(","), bi.join(","))
                    };
                    ("call", callee as i64, args_syms.len() as i64, 0, payload)
                }
                other => {
                    return Err(AaceCliError::new(
                        "aace.hir/unsupported-expr",
                        format!("unsupported HIR expr kind `{other}` in `{line}`"),
                    ));
                }
            };
            expr_lines.push(format!(
                "EXPR\t{eid}\t{etid}\t{op}\t{a1}\t{a2}\t{a3}\t{pay}\n"
            ));
        }

        // Pre-register block symbols and scan loop IDs
        let mut blk_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut loop_map: BTreeMap<String, usize> = BTreeMap::new();
        for (blkid, line) in b.blocks.iter().enumerate() {
            let mut toks = line.split_whitespace();
            let _kw = toks.next();
            let ksym = toks.next().unwrap_or("").to_string();
            blk_map.insert(ksym, blkid);
            // Collect loop(id: "q...")
            let mut rest = line.as_str();
            while let Some(pos) = rest.find("loop(id: \"") {
                let after = &rest[pos + "loop(id: \"".len()..];
                if let Some(end) = after.find('"') {
                    let qsym = after[..end].to_string();
                    if !loop_map.contains_key(&qsym) {
                        let lid = loop_map.len();
                        loop_map.insert(qsym, lid);
                    }
                    rest = &after[end + 1..];
                } else {
                    break;
                }
            }
        }
        let entry_blkid = *blk_map.get(&b.entry_blk_sym).ok_or_else(|| {
            AaceCliError::new(
                "aace.hir/parse",
                format!("unknown entry block `{}`", b.entry_blk_sym),
            )
        })?;

        let mut block_lines = Vec::new();
        for (blkid, line) in b.blocks.iter().enumerate() {
            let brace = line.find('{').ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("malformed block: {line}"))
            })?;
            let rbrace = line.rfind('}').ok_or_else(|| {
                AaceCliError::new("aace.hir/parse", format!("malformed block: {line}"))
            })?;
            let inner = &line[brace + 1..rbrace];
            let mut stmts_out: Vec<String> = Vec::new();
            for chunk in inner.split("{}") {
                let stmt = chunk.trim();
                if stmt.is_empty() {
                    continue;
                }
                if stmt.starts_with("let(") {
                    let lsym = extract_quoted_field(stmt, "local").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad let: {stmt}"))
                    })?;
                    let vsym = extract_quoted_field(stmt, "value").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad let value: {stmt}"))
                    })?;
                    let lid = *local_map.get(&lsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown local `{lsym}`"))
                    })?;
                    let eid = *expr_map.get(&vsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown expr `{vsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\tlet\t{lid}\t{eid}\t0\n"));
                } else if stmt.starts_with("assign(") {
                    let psym = extract_quoted_field(stmt, "place").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad assign: {stmt}"))
                    })?;
                    let vsym = extract_quoted_field(stmt, "value").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad assign value: {stmt}"))
                    })?;
                    let pid = *place_map.get(&psym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown place `{psym}`"))
                    })?;
                    let eid = *expr_map.get(&vsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown expr `{vsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\tassign\t{pid}\t{eid}\t0\n"));
                } else if stmt.starts_with("eval(") {
                    let vsym = extract_quoted_field(stmt, "value").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad eval: {stmt}"))
                    })?;
                    let eid = *expr_map.get(&vsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown expr `{vsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\teval\t{eid}\t0\t0\n"));
                } else if stmt.starts_with("return(") {
                    let vsym = extract_quoted_field(stmt, "value").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad return: {stmt}"))
                    })?;
                    let eid = *expr_map.get(&vsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown expr `{vsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\treturn\t{eid}\t0\t0\n"));
                } else if stmt.starts_with("if(") {
                    let csym = extract_quoted_field(stmt, "cond").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad if cond: {stmt}"))
                    })?;
                    let tsym = extract_quoted_field(stmt, "then").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad if then: {stmt}"))
                    })?;
                    let ceid = *expr_map.get(&csym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown cond `{csym}`"))
                    })?;
                    let tblk = *blk_map.get(&tsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown then `{tsym}`"))
                    })?;
                    let eblk: i64 = match extract_quoted_field(stmt, "else") {
                        Some(esym) => *blk_map.get(&esym).ok_or_else(|| {
                            AaceCliError::new("aace.hir/parse", format!("unknown else `{esym}`"))
                        })? as i64,
                        None => -1,
                    };
                    stmts_out.push(format!("STMT\tif\t{ceid}\t{tblk}\t{eblk}\n"));
                } else if stmt.starts_with("loop(") {
                    let qsym = extract_quoted_field(stmt, "id").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad loop id: {stmt}"))
                    })?;
                    let bsym = extract_quoted_field(stmt, "body").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad loop body: {stmt}"))
                    })?;
                    let qid = *loop_map.get(&qsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown loop `{qsym}`"))
                    })?;
                    let bblk = *blk_map.get(&bsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown loop body `{bsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\tloop\t{qid}\t{bblk}\t0\n"));
                } else if stmt.starts_with("break(") {
                    let qsym = extract_quoted_field(stmt, "target").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad break target: {stmt}"))
                    })?;
                    let qid = *loop_map.get(&qsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown break `{qsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\tbreak\t{qid}\t0\t0\n"));
                } else if stmt.starts_with("continue(") {
                    let qsym = extract_quoted_field(stmt, "target").ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("bad continue target: {stmt}"))
                    })?;
                    let qid = *loop_map.get(&qsym).ok_or_else(|| {
                        AaceCliError::new("aace.hir/parse", format!("unknown continue `{qsym}`"))
                    })?;
                    stmts_out.push(format!("STMT\tcontinue\t{qid}\t0\t0\n"));
                } else {
                    return Err(AaceCliError::new(
                        "aace.hir/unsupported-stmt",
                        format!("unsupported HIR stmt `{stmt}`"),
                    ));
                }
            }
            block_lines.push(format!("BLOCK\t{blkid}\t{}\n", stmts_out.len()));
            block_lines.extend(stmts_out);
        }

        out.push_str(&format!(
            "BODY\t{bid}\t{owner_did}\t{entry_blkid}\t{}\t{}\t{}\t{}\t{}\n",
            local_lines.len(),
            place_lines.len(),
            expr_lines.len(),
            b.blocks.len(),
            loop_map.len()
        ));
        for l in local_lines {
            out.push_str(&l);
        }
        for p in place_lines {
            out.push_str(&p);
        }
        for e in expr_lines {
            out.push_str(&e);
        }
        for bl in block_lines {
            out.push_str(&bl);
        }
    }

    out.push_str(&format!("END\t{}\t{}\n", defs.len(), type_lines.len()));
    Ok(out)
}

// ---------------------------------------------------------------------------
// RACE default path (`--ace-impl=rust` or omitted): ZERO SDK probing, ZERO AACE
// ---------------------------------------------------------------------------

fn run_race_default(
    origin: AceImplOrigin,
    cmd: AaceCliCommand,
    project_dir: Option<&Path>,
    package: &str,
    entry: &str,
    started: Instant,
) -> i32 {
    let mut rec = CliReceipt::base(
        Some(AceImplChoice::Rust),
        Some(origin),
        Some(cmd.as_str().to_string()),
        started,
    );
    rec.sdk_probed = false;
    rec.aace_invocations = 0;

    if cmd != AaceCliCommand::Check {
        rec.error = Some(ErrorRecord {
            code: "race.cli/unsupported-subcommand".to_string(),
            message: format!(
                "default RACE path in m8-aace-cli serves `check`; pass explicit `--ace-impl=auto` for AACE `{cmd}`"
            ),
        });
        return rec.emit(started, EXIT_REJECTED);
    }

    let proj = match project_dir {
        Some(dir) => match discover_project_at_files(dir, entry) {
            Ok(p) => p,
            Err(e) => {
                rec.error = Some(ErrorRecord {
                    code: e.code,
                    message: e.message,
                });
                return rec.emit(started, EXIT_REJECTED);
            }
        },
        None => DiscoveredProject {
            inventory: "main\nutil".to_string(),
            files: vec![
                (
                    "main.at".to_string(),
                    "use app.util.answer\nfn main() int { return answer() }\n".to_string(),
                ),
                (
                    "util.at".to_string(),
                    "pub fn answer() int { return 42 }\n".to_string(),
                ),
            ],
        },
    };

    if let Err(e) = auto_lang_ace_host::install() {
        rec.error = Some(ErrorRecord {
            code: "race.host/install".to_string(),
            message: e,
        });
        return rec.emit(started, EXIT_FAILED);
    }

    let module_ids: Vec<String> = proj
        .files
        .iter()
        .map(|(n, _)| n.trim_end_matches(".at").to_string())
        .collect();
    let specs: Vec<AceModuleSpec<'_>> = proj
        .files
        .iter()
        .zip(module_ids.iter())
        .map(|((_, src), id)| AceModuleSpec {
            package,
            version: "1.0.0",
            id: id.as_str(),
            source: src.as_str(),
        })
        .collect();
    let entry_stem = entry.trim_end_matches(".at");
    let entry_module = format!("{package}::{entry_stem}");
    let caps = packages_capabilities();
    let req = AceCheckRequest::new(&specs, &entry_module, &caps);
    rec.race_invocations = 1;
    let report = check_ace_project(AceEngineChoice::AceAV, &req);
    match report.outcome {
        AceCheckOutcome::Clean => {
            rec.ok = true;
            rec.verdict = Some("clean".to_string());
            rec.emit(started, EXIT_OK)
        }
        AceCheckOutcome::Diagnostics(diags) => {
            rec.ok = false;
            rec.verdict = Some("diagnostics".to_string());
            rec.diagnostics = diags
                .into_iter()
                .map(|d| DiagRecord {
                    code: d.code,
                    location: d.module,
                    stage: d.stage,
                    message: d.message,
                })
                .collect();
            rec.emit(started, EXIT_DIAGNOSTICS)
        }
        AceCheckOutcome::Cancelled => {
            rec.ok = false;
            rec.error = Some(ErrorRecord {
                code: "race.host/cancelled".to_string(),
                message: "RACE project check cancelled".to_string(),
            });
            rec.emit(started, EXIT_FAILED)
        }
        AceCheckOutcome::ResourceDenied { kind, message } => {
            rec.ok = false;
            rec.error = Some(ErrorRecord {
                code: format!("race.host/resource-{kind}"),
                message,
            });
            rec.emit(started, EXIT_FAILED)
        }
        AceCheckOutcome::Denied { code, message } => {
            rec.ok = false;
            rec.error = Some(ErrorRecord { code, message });
            rec.emit(started, EXIT_REJECTED)
        }
        AceCheckOutcome::HostFailure { code, message } => {
            rec.ok = false;
            rec.error = Some(ErrorRecord { code, message });
            rec.emit(started, EXIT_FAILED)
        }
    }
}

// ---------------------------------------------------------------------------
// Explicit AACE clean-closure path (`--ace-impl=auto`): ZERO RACE, ZERO project.rs
// ---------------------------------------------------------------------------

struct CliOpts {
    sdk_root: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    race_cache_dir: Option<PathBuf>,
    project_dir: Option<PathBuf>,
    package: String,
    entry: String,
    fuel: u64,
    out_file: Option<PathBuf>,
    out_dir: Option<PathBuf>,
    linker: Option<PathBuf>,
    verify_run: bool,
    cargo_build_and_run: bool,
    profile: String,
    grammar: Option<PathBuf>,
    overlay: Option<PathBuf>,
    experimental_codegen: Option<ExperimentalCodegenCli>,
    request_json: Option<PathBuf>,
    cte_cache_dir: Option<PathBuf>,
    no_cache: bool,
    parse_cache_forbid_parse: bool,
    l2_forbid_solve: bool,
    emit_abc_only: bool,
    parse_jobs: usize,
    gc_high_bytes: Option<u64>,
    gc_low_bytes: Option<u64>,
    session_parallel_threads: Option<usize>,
}

// ---------------------------------------------------------------------------
// PLAN-1539: Explicit Auto internal checked signature query & CTE evaluation
// boundary (reuses SDK validation, `run_aac_compile`, `HostAuthorityRegistry`,
// and strict `aav cte-eval`; NEVER reachable from default RACE or check/run).
// ---------------------------------------------------------------------------

fn cte_identity_hex2(domain: &str, a: &str, b: &str) -> String {
    let mut buf = Vec::with_capacity(16 + domain.len() + a.len() + b.len() + 16);
    buf.extend_from_slice(b"blake3-1.5\0");
    buf.extend_from_slice(domain.as_bytes());
    buf.push(0);
    buf.extend_from_slice(&(a.len() as u64).to_le_bytes());
    buf.extend_from_slice(a.as_bytes());
    buf.extend_from_slice(&(b.len() as u64).to_le_bytes());
    buf.extend_from_slice(b.as_bytes());
    hex_bytes(&blake3_hash_bytes(&buf))
}

#[allow(clippy::too_many_arguments)]
fn cte_entry_checksum_rust(
    sig_key: &str,
    val_key: &str,
    result_tag: &str,
    result_val: &str,
    result_int_s: &str,
    abc_sha256: &str,
    sdk_digest: &str,
    dep_hash: &str,
    body_hash: &str,
    args_hash: &str,
    expected_type: &str,
    target: &str,
    executor_id: &str,
    frontend: &str,
) -> String {
    if sig_key.is_empty()
        || val_key.is_empty()
        || result_tag.is_empty()
        || result_val.is_empty()
        || result_int_s.is_empty()
        || abc_sha256.is_empty()
        || sdk_digest.is_empty()
        || dep_hash.is_empty()
        || body_hash.is_empty()
        || args_hash.is_empty()
        || expected_type.is_empty()
        || target.is_empty()
        || executor_id.is_empty()
        || frontend.is_empty()
    {
        return String::new();
    }
    let keys = cte_identity_hex2("ac1539/cte-keys/v2", sig_key, val_key);
    let hashes = cte_identity_hex2(
        "ac1539/cte-hashes/v2",
        &cte_identity_hex2("ac1539/cte-dba/v2", dep_hash, body_hash),
        &cte_identity_hex2("ac1539/cte-as/v2", args_hash, abc_sha256),
    );
    let res = cte_identity_hex2(
        "ac1539/cte-res/v2",
        &cte_identity_hex2("ac1539/cte-rtv/v2", result_tag, result_val),
        &cte_identity_hex2("ac1539/cte-rit/v2", result_int_s, expected_type),
    );
    let env_h = cte_identity_hex2(
        "ac1539/cte-env/v2",
        &cte_identity_hex2("ac1539/cte-ts/v2", target, sdk_digest),
        &cte_identity_hex2("ac1539/cte-exec/v2", executor_id, frontend),
    );
    cte_identity_hex2(
        "ac1539/cte-entry/v2",
        &cte_identity_hex2("ac1539/cte-kh/v2", &keys, &hashes),
        &cte_identity_hex2("ac1539/cte-re/v2", &res, &env_h),
    )
}

fn is_lower_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug, Clone)]
struct AutoStoreGuardReply {
    checksum: String,
    admit_code: Option<i64>,
    reuse_decision: Option<i64>,
    publish_code: Option<i64>,
}

/// Invoke compiled Auto `aac/store/store.at` + `aac/driver/query.at` guards
/// directly via `aac1053-compile.exe` (`AAC1047_HIR=cte-store-guard`).
#[allow(clippy::too_many_arguments)]
fn run_auto_cte_store_guard(
    sdk: &ValidatedAaceSdk,
    step_dir: &Path,
    action: &str,
    sig_key: &str,
    val_key: &str,
    result_tag: &str,
    result_val: &str,
    result_int_s: &str,
    abc_sha256: &str,
    sdk_digest: &str,
    dep_hash: &str,
    body_hash: &str,
    args_hash: &str,
    expected_type: &str,
    target: &str,
    executor_id: &str,
    frontend: &str,
    stated_checksum: &str,
    flags_csv: &str,
) -> Result<AutoStoreGuardReply, String> {
    let seq = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
    let out_path = step_dir.join(format!("cte_store_guard_{action}_{seq}.txt"));
    let mut cmd = offline_tool(&sdk.aac_path);
    cmd.env("AAC1047_HIR", "cte-store-guard")
        .env("AAC1047_OUTPUT", &out_path)
        .env("AAC1539_STORE_ACTION", action)
        .env("AAC1539_SIG_KEY", sig_key)
        .env("AAC1539_VAL_KEY", val_key)
        .env("AAC1539_RESULT_TAG", result_tag)
        .env("AAC1539_RESULT_VAL", result_val)
        .env("AAC1539_RESULT_INT", result_int_s)
        .env("AAC1539_ABC_SHA256", abc_sha256)
        .env("AAC1539_SDK_DIGEST", sdk_digest)
        .env("AAC1539_DEP_HASH", dep_hash)
        .env("AAC1539_BODY_HASH", body_hash)
        .env("AAC1539_ARGS_HASH", args_hash)
        .env("AAC1539_EXPECTED_TYPE", expected_type)
        .env("AAC1539_TARGET", target)
        .env("AAC1539_EXECUTOR", executor_id)
        .env("AAC1539_FRONTEND", frontend)
        .env("AAC1539_STATED_CHECKSUM", stated_checksum)
        .env("AAC1539_FLAGS", flags_csv);
    let output = cmd
        .output()
        .map_err(|e| format!("cte.store-guard-spawn: {e}"))?;
    if !output.status.success() {
        return Err("cte.store-guard-failed".to_string());
    }
    let text = fs::read_to_string(&out_path).map_err(|_| "cte.store-guard-read".to_string())?;
    let kv = parse_kv_lines(&text);
    Ok(AutoStoreGuardReply {
        checksum: kv.get("CHECKSUM").cloned().unwrap_or_default(),
        admit_code: kv.get("ADMIT_CODE").and_then(|s| s.parse::<i64>().ok()),
        reuse_decision: kv.get("REUSE_DECISION").and_then(|s| s.parse::<i64>().ok()),
        publish_code: kv.get("PUBLISH_CODE").and_then(|s| s.parse::<i64>().ok()),
    })
}

/// Strict JSON integer check: rejects booleans (`true`/`false`), floats (`0.0`,
/// `1.0`, `478.0`), strings, arrays, objects, and null.
fn strict_json_i64(val: &serde_json::Value) -> Option<i64> {
    match val {
        serde_json::Value::Number(n) => {
            if n.is_i64() {
                n.as_i64()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn strict_parse_span(val: &serde_json::Value) -> Result<(i64, i64), &'static str> {
    let Some(arr) = val.as_array() else {
        return Err("cte.invalid-site");
    };
    if arr.len() != 2 {
        return Err("cte.invalid-site");
    }
    let Some(lo) = strict_json_i64(&arr[0]) else {
        return Err("cte.invalid-site");
    };
    let Some(hi) = strict_json_i64(&arr[1]) else {
        return Err("cte.invalid-site");
    };
    if lo < 0 || hi <= lo {
        return Err("cte.invalid-site");
    }
    Ok((lo, hi))
}

fn parse_kv_lines(report: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in report.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(' ') {
            map.insert(k.to_string(), v.to_string());
        } else if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.to_string(), v.to_string());
        }
    }
    map
}

#[derive(Debug, Clone)]
struct CteCacheEntry {
    sig_key: String,
    value_key: String,
    dep_hash: String,
    body_hash: String,
    args_hash: String,
    result_tag: String,
    result_val: String,
    result_int: Option<i64>,
    target: String,
    expected_type: String,
    frontend: String,
    executor: String,
    sdk_digest: String,
    abc_sha256: String,
    checksum: String,
}

#[allow(clippy::too_many_arguments)]
fn load_and_verify_cte_cache_entry(
    sdk: &ValidatedAaceSdk,
    step_dir: &Path,
    path: &Path,
    expected_sig_key: &str,
    expected_val_key: &str,
    expected_dep_hash: &str,
    expected_body_hash: &str,
    expected_args_hash: &str,
    expected_target: &str,
    expected_type: &str,
    expected_frontend: &str,
    expected_executor: &str,
    expected_sdk_digest: &str,
) -> Result<Option<CteCacheEntry>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("cte.cache-io: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|_| "cte.cache-corrupt".to_string())?;
    let Some(obj) = val.as_object() else {
        return Err("cte.cache-corrupt".to_string());
    };
    if obj.contains_key("permit") || obj.contains_key("permit_id") {
        return Err("cte.cache-forged-permit".to_string());
    }
    let get_str = |k: &str| -> Result<String, String> {
        obj.get(k)
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .ok_or_else(|| "cte.cache-corrupt".to_string())
    };
    if get_str("schema")? != "aac.cte-cache-entry/1" {
        return Err("cte.cache-bad-envelope".to_string());
    }
    if let Some(span_v) = obj.get("span") {
        strict_parse_span(span_v).map_err(|_| "cte.invalid-site".to_string())?;
    }
    if let Some(budget_v) = obj.get("budget") {
        let Some(b) = strict_json_i64(budget_v) else {
            return Err("cte.budget-exhausted".to_string());
        };
        if b < 1 {
            return Err("cte.budget-exhausted".to_string());
        }
    }
    if let Some(ops_v) = obj.get("operands") {
        let Some(arr) = ops_v.as_array() else {
            return Err("cte.invalid-operand".to_string());
        };
        for item in arr {
            if strict_json_i64(item).is_none() {
                return Err("cte.invalid-operand".to_string());
            }
        }
    }
    let sig_key = get_str("sig_key")?;
    let value_key = get_str("value_key")?;
    let dep_hash = get_str("dep_hash")?;
    let body_hash = get_str("body_hash")?;
    let args_hash = get_str("args_hash")?;
    let result_tag = get_str("result_tag")?;
    let result_val = get_str("result_val")?;
    let target = get_str("target")?;
    let exp_ty = get_str("expected_type")?;
    let frontend = get_str("frontend")?;
    let executor = get_str("executor")?;
    let sdk_digest = get_str("sdk_digest")?;
    let abc_sha256 = get_str("abc_sha256")?;
    let checksum = get_str("checksum")?;
    if !is_lower_hex64(&abc_sha256) {
        return Err("cte.cache-corrupt".to_string());
    }
    let is_int_tag = matches!(result_tag.as_str(), "i32" | "i64" | "int");
    let result_int = match obj.get("result_int") {
        Some(rv) if !rv.is_null() => {
            let parsed = strict_json_i64(rv).ok_or_else(|| "cte.cache-corrupt".to_string())?;
            if !is_int_tag {
                return Err("cte.cache-corrupt".to_string());
            }
            let expected_parsed = result_val
                .parse::<i64>()
                .map_err(|_| "cte.cache-corrupt".to_string())?;
            if parsed != expected_parsed {
                return Err("cte.cache-corrupt".to_string());
            }
            Some(parsed)
        }
        _ => {
            if is_int_tag {
                return Err("cte.cache-corrupt".to_string());
            }
            None
        }
    };
    let result_int_s = result_int
        .map(|v| v.to_string())
        .unwrap_or_else(|| "none".to_string());
    let recomputed = cte_entry_checksum_rust(
        &sig_key,
        &value_key,
        &result_tag,
        &result_val,
        &result_int_s,
        &abc_sha256,
        &sdk_digest,
        &dep_hash,
        &body_hash,
        &args_hash,
        &exp_ty,
        &target,
        &executor,
        &frontend,
    );
    if recomputed.is_empty() || recomputed != checksum {
        return Err("cte.cache-checksum-mismatch".to_string());
    }
    if target != expected_target {
        return Err("cte.target-mismatch".to_string());
    }
    if exp_ty != expected_type {
        return Err("cte.expected-type-mismatch".to_string());
    }
    let sig_same = i32::from(sig_key == expected_sig_key);
    let val_same = i32::from(value_key == expected_val_key);
    let deps_ok = i32::from(
        dep_hash == expected_dep_hash
            && body_hash == expected_body_hash
            && args_hash == expected_args_hash
            && frontend == expected_frontend
            && executor == expected_executor
            && sdk_digest == expected_sdk_digest,
    );
    let flags_csv = format!("1,{val_same},{deps_ok},1,1,1,1,0,{sig_same},1");
    let guard = run_auto_cte_store_guard(
        sdk,
        step_dir,
        "admit",
        &sig_key,
        &value_key,
        &result_tag,
        &result_val,
        &result_int_s,
        &abc_sha256,
        &sdk_digest,
        &dep_hash,
        &body_hash,
        &args_hash,
        &exp_ty,
        &target,
        &executor,
        &frontend,
        &checksum,
        &flags_csv,
    )?;
    if guard.checksum.is_empty() || guard.checksum != checksum || guard.checksum != recomputed {
        return Err("cte.cache-checksum-mismatch".to_string());
    }
    if guard.admit_code != Some(0) || guard.reuse_decision != Some(0) {
        return Err("cte.cache-key-mismatch".to_string());
    }
    Ok(Some(CteCacheEntry {
        sig_key,
        value_key,
        dep_hash,
        body_hash,
        args_hash,
        result_tag,
        result_val,
        result_int,
        target,
        expected_type: exp_ty,
        frontend,
        executor,
        sdk_digest,
        abc_sha256,
        checksum,
    }))
}

#[allow(clippy::too_many_arguments)]
fn execute_one_cte_query_op(
    sdk: &ValidatedAaceSdk,
    work_root: &Path,
    default_project_dir: Option<&Path>,
    default_package: &str,
    default_entry: &str,
    default_fuel: u64,
    cache_dir: Option<&Path>,
    registry: &HostAuthorityRegistry,
    mem_sig_cache: &mut BTreeMap<String, String>,
    mem_val_cache: &mut BTreeMap<String, CteCacheEntry>,
    op: &serde_json::Value,
    step_idx: usize,
    aace_invocations: &mut u64,
) -> serde_json::Value {
    let kind = op
        .get("kind")
        .and_then(|v| v.as_str())
        .unwrap_or("evaluate");
    let proj_dir_owned = op
        .get("project")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .or_else(|| default_project_dir.map(Path::to_path_buf));
    let Some(proj_dir) = proj_dir_owned.as_deref() else {
        return serde_json::json!({
            "step": step_idx,
            "kind": kind,
            "ok": false,
            "reason": "cte.missing-project",
            "grants_execution_permit": false,
            "ct_executed": false,
            "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
        });
    };
    let package = op
        .get("package")
        .and_then(|v| v.as_str())
        .unwrap_or(default_package);
    let entry = op
        .get("entry")
        .and_then(|v| v.as_str())
        .unwrap_or(default_entry);
    let module = op
        .get("module")
        .and_then(|v| v.as_str())
        .unwrap_or("app.main");
    let span_val = op.get("span").unwrap_or(&serde_json::Value::Null);
    let (span_lo, span_hi) = match strict_parse_span(span_val) {
        Ok(s) => s,
        Err(code) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": kind,
                "ok": false,
                "reason": code,
                "grants_execution_permit": false,
                "ct_executed": false,
                "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
            });
        }
    };
    let span_str = format!("{span_lo}..{span_hi}");
    let proj = match discover_project_at_files(proj_dir, entry) {
        Ok(p) => p,
        Err(e) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": kind,
                "ok": false,
                "reason": e.code,
                "detail": e.message,
                "grants_execution_permit": false,
                "ct_executed": false,
                "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
            });
        }
    };

    let step_dir = work_root.join(format!("op_{step_idx}"));
    let _ = fs::create_dir_all(&step_dir);

    if kind == "signature" {
        let mut extra = vec![
            ("AAC1539_MOD", module.to_string()),
            ("AAC1539_SPAN", span_str.clone()),
        ];
        if let Some(fin) = op.get("facts_in").and_then(|v| v.as_str()) {
            extra.push(("AAC1539_FACTS_IN", fin.to_string()));
        }
        let rep_path = step_dir.join("meta.txt");
        *aace_invocations += 1;
        let report = match run_aac_compile_with_env(
            sdk,
            proj_dir,
            package,
            &proj.inventory,
            "checked-meta",
            &rep_path,
            None,
            &extra,
        ) {
            Ok(r) => r,
            Err(e) => {
                return serde_json::json!({
                    "step": step_idx,
                    "kind": "signature",
                    "ok": false,
                    "reason": e.code,
                    "detail": e.message,
                    "grants_execution_permit": false,
                    "ct_executed": false,
                    "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
                });
            }
        };
        let kv = parse_kv_lines(&report);
        let status = kv.get("STATUS").map(String::as_str).unwrap_or("REJECT");
        if status != "ANSWERED" {
            return serde_json::json!({
                "step": step_idx,
                "kind": "signature",
                "ok": false,
                "reason": kv.get("REASON").cloned().unwrap_or_else(|| "meta.rejected".to_string()),
                "detail": kv.get("DETAIL").cloned().unwrap_or_default(),
                "grants_execution_permit": false,
                "ct_executed": false,
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
            });
        }
        let sig_key = kv.get("SIG_KEY").cloned().unwrap_or_default();
        let cold = op.get("cold").and_then(|v| v.as_bool()).unwrap_or(false);
        let sig_hit = !cold && !sig_key.is_empty() && mem_sig_cache.contains_key(&sig_key);
        if !cold && !sig_key.is_empty() {
            mem_sig_cache.insert(
                sig_key.clone(),
                kv.get("SIGNATURE").cloned().unwrap_or_default(),
            );
        }
        let reads: Vec<String> = kv
            .get("READS")
            .map(|s| s.split(',').map(ToOwned::to_owned).collect())
            .unwrap_or_default();
        return serde_json::json!({
            "step": step_idx,
            "kind": "signature",
            "ok": true,
            "status": "ANSWERED",
            "grants_execution_permit": false,
            "ct_executed": false,
            "reads": reads,
            "module": kv.get("MODULE").cloned().unwrap_or_default(),
            "site": [span_lo, span_hi],
            "callsite": kv.get("CALLSITE").cloned().unwrap_or_default(),
            "decl": kv.get("DECL").cloned().unwrap_or_default(),
            "instance": kv.get("INSTANCE").cloned().unwrap_or_default(),
            "concrete": kv.get("CONCRETE").cloned().unwrap_or_default(),
            "subst": kv.get("SUBST").cloned().unwrap_or_default(),
            "visibility": kv.get("VISIBILITY").cloned().unwrap_or_default(),
            "return_type": kv.get("RETURN_TYPE").cloned().unwrap_or_default(),
            "signature": kv.get("SIGNATURE").cloned().unwrap_or_default(),
            "sig_key": sig_key,
            "frontend": kv.get("FRONTEND").cloned().unwrap_or_default(),
            "source_sha256": kv.get("SOURCE_SHA256").cloned().unwrap_or_default(),
            "facts_digest": kv.get("FACTS_DIGEST").cloned().unwrap_or_default(),
            "solve_delta": 1,
            "exec_delta": 0,
            "hit_delta": 0,
            "publish_delta": 0,
            "sig_hit_delta": if sig_hit { 1 } else { 0 },
            "aav_dispatches": 0,
        });
    }

    // --- kind == "evaluate" ---
    let budget_val = op
        .get("budget")
        .cloned()
        .unwrap_or_else(|| serde_json::Value::Number(1.into()));
    let Some(budget_i) = strict_json_i64(&budget_val) else {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": "cte.budget-exhausted",
            "detail": "non-integer budget rejected at read boundary",
            "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
        });
    };
    if budget_i < 1 {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": "cte.budget-exhausted",
            "detail": "budget < 1",
            "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
        });
    }
    if let Some(ops_v) = op.get("operands") {
        let Some(arr) = ops_v.as_array() else {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": "cte.invalid-operand",
                "detail": "operands must be an array of strict integers",
                "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
            });
        };
        for item in arr {
            if strict_json_i64(item).is_none() {
                return serde_json::json!({
                    "step": step_idx,
                    "kind": "evaluate",
                    "ok": false,
                    "reason": "cte.invalid-operand",
                    "detail": "non-integer operand rejected at read boundary",
                    "solve_delta": 0, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
                });
            }
        }
    }

    let expected_type = op
        .get("expected_type")
        .and_then(|v| v.as_str())
        .unwrap_or("int");
    let target_name = op
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or(if cfg!(windows) { "Windows" } else { "Linux" });
    let executor_id = op
        .get("executor")
        .and_then(|v| v.as_str())
        .unwrap_or("aav-cte-strict/1");
    let fuel = op
        .get("fuel")
        .and_then(strict_json_i64)
        .map(|v| v.max(1) as u64)
        .unwrap_or(default_fuel);
    let cold = op.get("cold").and_then(|v| v.as_bool()).unwrap_or(false);
    let permit_mode = op
        .get("permit_mode")
        .and_then(|v| v.as_str())
        .unwrap_or("allow");
    let session_gen = op
        .get("session_gen")
        .and_then(strict_json_i64)
        .map(|v| v.max(1) as u64)
        .unwrap_or(1);
    let block_publish = op
        .get("block_publish")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let cancel_aac = op
        .get("cancel_aac")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    // Step A: Run AAC checked CTE admission (1538 checked facts + cte.at; ZERO ABC, ZERO AAV!)
    let mut admit_env = vec![
        ("AAC1539_MOD", module.to_string()),
        ("AAC1539_SPAN", span_str.clone()),
        ("AAC1539_EXPECTED_TYPE", expected_type.to_string()),
        ("AAC1539_TARGET", target_name.to_string()),
        ("AAC1539_BUDGET", budget_i.to_string()),
        ("AAC1539_EXECUTOR", executor_id.to_string()),
    ];
    if let Some(fin) = op.get("facts_in").and_then(|v| v.as_str()) {
        admit_env.push(("AAC1539_FACTS_IN", fin.to_string()));
    }
    if op
        .get("skip_live_diff")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        admit_env.push(("AAC1539_SKIP_LIVE_DIFF", "1".to_string()));
    }
    if cancel_aac {
        admit_env.push(("AAC1538_CANCEL", "1".to_string()));
    }
    let admit_rep_path = step_dir.join("cte_admit.txt");
    *aace_invocations += 1;
    let admit_report = match run_aac_compile_with_env(
        sdk,
        proj_dir,
        package,
        &proj.inventory,
        "checked-cte-admit",
        &admit_rep_path,
        None,
        &admit_env,
    ) {
        Ok(r) => r,
        Err(e) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": e.code,
                "detail": e.message,
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
            });
        }
    };
    let akv = parse_kv_lines(&admit_report);
    if akv.get("STATUS").map(String::as_str) != Some("ADMITTED") {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": akv.get("REASON").cloned().unwrap_or_else(|| "cte.admit-rejected".to_string()),
            "detail": akv.get("DETAIL").cloned().unwrap_or_default(),
            "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": 0, "aav_dispatches": 0,
        });
    }

    let sig_key = akv.get("SIG_KEY").cloned().unwrap_or_default();
    let value_key = akv.get("VALUE_KEY").cloned().unwrap_or_default();
    let dep_hash = akv.get("DEP_HASH").cloned().unwrap_or_default();
    let body_hash = akv.get("BODY_HASH").cloned().unwrap_or_default();
    let args_hash = akv.get("ARGS_HASH").cloned().unwrap_or_default();
    let norm_ret = akv.get("RETURN_TYPE").cloned().unwrap_or_default();
    let concrete = akv.get("CONCRETE").cloned().unwrap_or_default();
    let frontend = akv.get("FRONTEND").cloned().unwrap_or_default();
    let source_sha256 = akv.get("SOURCE_SHA256").cloned().unwrap_or_default();
    let facts_digest = akv.get("FACTS_DIGEST").cloned().unwrap_or_default();
    let reads: Vec<String> = akv
        .get("READS")
        .map(|s| s.split(',').map(ToOwned::to_owned).collect())
        .unwrap_or_default();

    let sig_hit = !cold && !sig_key.is_empty() && mem_sig_cache.contains_key(&sig_key);
    if !cold && !sig_key.is_empty() {
        mem_sig_cache.insert(sig_key.clone(), concrete.clone());
    }

    // Mint a REAL host-owned `ServiceExecPermit` in `HostAuthorityRegistry`
    let conn_anchor = HostConnectionAnchor::new(1);
    let scope = PermitScope {
        holder: "m8-aace-cli.cte-host".to_string(),
        operation: PermitOperation::CompileTimeEval,
        impl_choice: AceImplChoice::Auto,
        connection_gen: 1,
        session_id: format!("cte-session:{step_idx}"),
        open_gen: 1,
        instance_id: concrete.clone(),
        source_snapshot_hash: source_sha256.clone(),
        published_result_gen: session_gen,
        candidate_artifact_digest: Some(sdk.manifest.sdk_digest.clone()),
    };
    let grant_req = PermitGrantRequest::new(scope.clone())
        .with_connection_invalidation(conn_anchor.signal())
        .with_max_uses(budget_i as u64);
    let permit = match registry.grant(grant_req) {
        Ok(p) => p,
        Err(err) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": err.code(),
                "detail": err.to_string(),
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
            });
        }
    };
    let mut verify_target = PermitVerifyTarget::from_scope(&scope);
    if permit_mode == "wrong-gen" {
        verify_target = verify_target.with_published_result_gen(session_gen + 1);
    }
    if permit_mode == "cancel" {
        conn_anchor.invalidate("host-cancelled");
    }
    if permit_mode == "deny-before-dispatch" {
        let _ = registry.revoke(permit.permit_id(), "revoked-before-dispatch");
    }
    if permit_mode == "over-budget" {
        for _ in 0..budget_i {
            let _ = registry.consume(&permit, &verify_target);
        }
    }

    // Check warm cache (in-memory first, then on-disk reopen) when not cold
    let cache_file = cache_dir.map(|d| d.join(format!("{value_key}.json")));
    let mut cached_entry: Option<CteCacheEntry> = None;
    let mut cache_err: Option<String> = None;
    if !cold {
        if let Some(mem) = mem_val_cache.get(&value_key) {
            if mem.sig_key == sig_key
                && mem.value_key == value_key
                && !mem.checksum.is_empty()
                && mem.dep_hash == dep_hash
                && mem.body_hash == body_hash
                && mem.args_hash == args_hash
                && mem.target == target_name
                && mem.expected_type == norm_ret
                && mem.frontend == frontend
                && mem.executor == executor_id
                && mem.sdk_digest == sdk.manifest.sdk_digest
            {
                cached_entry = Some(mem.clone());
            }
        } else if let Some(ref cf) = cache_file {
            match load_and_verify_cte_cache_entry(
                sdk,
                &step_dir,
                cf,
                &sig_key,
                &value_key,
                &dep_hash,
                &body_hash,
                &args_hash,
                target_name,
                &norm_ret,
                &frontend,
                executor_id,
                &sdk.manifest.sdk_digest,
            ) {
                Ok(opt) => {
                    if let Some(e) = opt {
                        mem_val_cache.insert(value_key.clone(), e.clone());
                        cached_entry = Some(e);
                    }
                }
                Err(reason) => {
                    cache_err = Some(reason);
                }
            }
        }
    }

    if let Some(reason) = cache_err {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": reason,
            "detail": "persisted cache page failed admission; refused without trusting cached value",
            "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
        });
    }

    // Revocation Checkpoint 3: Pre-cache-hit return verification!
    if let Some(hit) = cached_entry {
        if permit_mode == "revoke-before-hit" {
            let _ = registry.revoke(permit.permit_id(), "revoked-before-hit");
        }
        if let Err(err) = registry.verify(&permit, &verify_target) {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "checkpoint": "pre-cache-hit",
                "reason": err.code(),
                "detail": err.to_string(),
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
            });
        }
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": true,
            "reused": true,
            "reads": reads,
            "module": module,
            "site": [span_lo, span_hi],
            "instance": akv.get("INSTANCE").cloned().unwrap_or_default(),
            "concrete": concrete,
            "subst": akv.get("SUBST").cloned().unwrap_or_default(),
            "sig_key": sig_key,
            "value_key": value_key,
            "dep_hash": dep_hash,
            "body_hash": body_hash,
            "args_hash": args_hash,
            "result_tag": hit.result_tag,
            "result_val": hit.result_val,
            "value": hit.result_int,
            "target": target_name,
            "frontend": frontend,
            "executor": executor_id,
            "source_sha256": source_sha256,
            "facts_digest": facts_digest,
            "abc_sha256": hit.abc_sha256,
            "aav_tool_sha256": sdk.manifest.tools.aav.sha256,
            "solve_delta": 1,
            "exec_delta": 0,
            "hit_delta": 1,
            "publish_delta": 0,
            "sig_hit_delta": if sig_hit { 1 } else { 0 },
            "aav_dispatches": 0,
        });
    }

    // Revocation Checkpoint 1: Pre-dispatch `consume`!
    if let Err(err) = registry.consume(&permit, &verify_target) {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "checkpoint": "pre-dispatch",
            "reason": err.code(),
            "detail": err.to_string(),
            "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
        });
    }

    // Step B: Compile ONLY the checked zero-arg wrapper `__aac_ct_eval` to `s.abc`!
    let emit_rep_path = step_dir.join("cte_emit.txt");
    let abc_path = step_dir.join("cte_site.abc");
    let emit_env = vec![
        ("AAC1539_MOD", module.to_string()),
        ("AAC1539_SPAN", span_str.clone()),
        ("AAC1539_EXPECTED_TYPE", expected_type.to_string()),
    ];
    *aace_invocations += 1;
    let emit_report = match run_aac_compile_with_env(
        sdk,
        proj_dir,
        package,
        &proj.inventory,
        "checked-cte-emit",
        &emit_rep_path,
        Some(&abc_path),
        &emit_env,
    ) {
        Ok(r) => r,
        Err(e) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": e.code,
                "detail": e.message,
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
            });
        }
    };
    if emit_report.trim_start().starts_with("ERROR ") {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": "cte.emit-failed",
            "detail": emit_report.lines().next().unwrap_or("").to_string(),
            "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
        });
    }
    let abc_bytes = match fs::read(&abc_path) {
        Ok(b) if b.len() >= 8 && &b[..4] == b"AVAD" => b,
        _ => {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": "cte.invalid-abc",
                "detail": "missing or invalid AVAD ABC payload",
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
            });
        }
    };
    let abc_sha256 = sha256_bytes_hex(&abc_bytes);

    // Dispatch ONLY the checked ABC to `$SDK/bin/aav cte-eval "$ABC" - strict <fuel>`!
    *aace_invocations += 1;
    let aav_out = match offline_tool(&sdk.aav_path)
        .arg("cte-eval")
        .arg(auto_path(&abc_path))
        .arg("-")
        .arg("strict")
        .arg(fuel.to_string())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": "aace.aav/spawn",
                "detail": e.to_string(),
                "solve_delta": 1, "exec_delta": 0, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 0,
            });
        }
    };
    let aav_stdout = String::from_utf8_lossy(&aav_out.stdout).into_owned();
    let aav_kv = parse_kv_lines(&aav_stdout);
    let aav_status = aav_kv.get("STATUS").cloned().unwrap_or_default();
    let aav_code = aav_kv.get("CODE").cloned().unwrap_or_default();
    let aav_result = aav_kv.get("RESULT").cloned().unwrap_or_default();
    let aav_ext_calls = aav_kv
        .get("EXTERNAL_CALLS")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    let aav_steps = aav_kv
        .get("STEPS")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let aav_live = aav_kv
        .get("LIVE_ALLOCS")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(u64::MAX);

    if aav_out.status.code() != Some(0)
        || aav_kv.get("FORMAT").map(String::as_str) != Some("AR01")
        || aav_status != "OK"
        || aav_code != "ok"
        || aav_ext_calls != 0
        || aav_live != 0
        || aav_steps == 0
    {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": if aav_code.is_empty() { "cte.aav-failed".to_string() } else { aav_code },
            "aav_status": aav_status,
            "aav_exit": aav_out.status.code(),
            "external_calls": aav_ext_calls,
            "steps": aav_steps,
            "live_allocs": aav_live,
            "solve_delta": 1, "exec_delta": 1, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 1,
        });
    }

    let Some((res_tag, res_raw)) = aav_result.split_once(':') else {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": "cte.bad-result-tag",
            "solve_delta": 1, "exec_delta": 1, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 1,
        });
    };
    if res_tag != norm_ret {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "reason": "cte.result-type-mismatch",
            "detail": format!("{res_tag} != {norm_ret}"),
            "solve_delta": 1, "exec_delta": 1, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 1,
        });
    }
    let result_int = if res_tag == "i32" || res_tag == "i64" {
        res_raw.parse::<i64>().ok()
    } else {
        None
    };

    // Revocation Checkpoint 2: Post-execution, pre-publish verification!
    if permit_mode == "revoke-before-publish" {
        let _ = registry.revoke(permit.permit_id(), "revoked-before-publish");
    }
    if let Err(err) = registry.verify_for_publish(&permit, &verify_target) {
        return serde_json::json!({
            "step": step_idx,
            "kind": "evaluate",
            "ok": false,
            "checkpoint": "post-exec-pre-publish",
            "reason": err.code(),
            "detail": err.to_string(),
            "abc_sha256": abc_sha256,
            "steps": aav_steps,
            "external_calls": aav_ext_calls,
            "live_allocs": aav_live,
            "solve_delta": 1,
            "exec_delta": 1,
            "hit_delta": 0,
            "publish_delta": 0,
            "sig_hit_delta": if sig_hit { 1 } else { 0 },
            "aav_dispatches": 1,
        });
    }

    // Atomic publish to cache (NEVER stores any permit!) guarded by Auto `store.at::cte_publish_guard` + `cte_entry_checksum`.
    let mut publish_delta = 0u64;
    if !cold {
        let result_int_s = result_int
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string());
        let rust_checksum = cte_entry_checksum_rust(
            &sig_key,
            &value_key,
            res_tag,
            res_raw,
            &result_int_s,
            &abc_sha256,
            &sdk.manifest.sdk_digest,
            &dep_hash,
            &body_hash,
            &args_hash,
            &norm_ret,
            target_name,
            executor_id,
            &frontend,
        );
        let pub_flags = format!("1,1,1,1,{},0,0", if block_publish { 0 } else { 1 });
        let auto_pub = run_auto_cte_store_guard(
            sdk,
            &step_dir,
            "publish",
            &sig_key,
            &value_key,
            res_tag,
            res_raw,
            &result_int_s,
            &abc_sha256,
            &sdk.manifest.sdk_digest,
            &dep_hash,
            &body_hash,
            &args_hash,
            &norm_ret,
            target_name,
            executor_id,
            &frontend,
            &rust_checksum,
            &pub_flags,
        );
        let (checksum, auto_pub_ok) = match auto_pub {
            Ok(g) => (
                g.checksum.clone(),
                !g.checksum.is_empty() && g.checksum == rust_checksum && g.publish_code == Some(0),
            ),
            Err(_) => (String::new(), false),
        };
        if !auto_pub_ok {
            return serde_json::json!({
                "step": step_idx,
                "kind": "evaluate",
                "ok": false,
                "reason": "cte.publish-blocked",
                "detail": "store.at publish guard refused commit; existing cache preserved verbatim",
                "abc_sha256": abc_sha256,
                "steps": aav_steps,
                "external_calls": aav_ext_calls,
                "live_allocs": aav_live,
                "solve_delta": 1,
                "exec_delta": 1,
                "hit_delta": 0,
                "publish_delta": 0,
                "sig_hit_delta": if sig_hit { 1 } else { 0 },
                "aav_dispatches": 1,
            });
        }
        let entry_rec = CteCacheEntry {
            sig_key: sig_key.clone(),
            value_key: value_key.clone(),
            dep_hash: dep_hash.clone(),
            body_hash: body_hash.clone(),
            args_hash: args_hash.clone(),
            result_tag: res_tag.to_string(),
            result_val: res_raw.to_string(),
            result_int,
            target: target_name.to_string(),
            expected_type: norm_ret.clone(),
            frontend: frontend.clone(),
            executor: executor_id.to_string(),
            sdk_digest: sdk.manifest.sdk_digest.clone(),
            abc_sha256: abc_sha256.clone(),
            checksum: checksum.clone(),
        };
        if let Some(ref cf) = cache_file {
            if let Some(parent) = cf.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let seq = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
            let staged = cf.with_extension(format!("json.stage.{}.{seq}", std::process::id()));
            let payload = serde_json::json!({
                "schema": "aac.cte-cache-entry/1",
                "sig_key": sig_key,
                "value_key": value_key,
                "dep_hash": dep_hash,
                "body_hash": body_hash,
                "args_hash": args_hash,
                "result_tag": res_tag,
                "result_val": res_raw,
                "result_int": result_int,
                "target": target_name,
                "expected_type": norm_ret,
                "frontend": frontend,
                "executor": executor_id,
                "sdk_digest": sdk.manifest.sdk_digest,
                "abc_sha256": abc_sha256,
                "checksum": checksum,
            });
            let written = serde_json::to_string_pretty(&payload)
                .ok()
                .and_then(|s| fs::write(&staged, s).ok())
                .is_some();
            if !written {
                let _ = fs::remove_file(&staged);
                return serde_json::json!({
                    "step": step_idx,
                    "kind": "evaluate",
                    "ok": false,
                    "reason": "cte.publish-blocked",
                    "detail": "atomic publish stage failed; existing cache preserved verbatim",
                    "abc_sha256": abc_sha256,
                    "steps": aav_steps,
                    "external_calls": aav_ext_calls,
                    "live_allocs": aav_live,
                    "solve_delta": 1,
                    "exec_delta": 1,
                    "hit_delta": 0,
                    "publish_delta": 0,
                    "sig_hit_delta": if sig_hit { 1 } else { 0 },
                    "aav_dispatches": 1,
                });
            }
            if fs::rename(&staged, cf).is_err() {
                let _ = fs::remove_file(&staged);
                return serde_json::json!({
                    "step": step_idx,
                    "kind": "evaluate",
                    "ok": false,
                    "reason": "cte.publish-rename-failed",
                    "solve_delta": 1, "exec_delta": 1, "hit_delta": 0, "publish_delta": 0, "sig_hit_delta": if sig_hit { 1 } else { 0 }, "aav_dispatches": 1,
                });
            }
            publish_delta = 1;
        } else {
            publish_delta = 1;
        }
        mem_val_cache.insert(value_key.clone(), entry_rec);
    }

    serde_json::json!({
        "step": step_idx,
        "kind": "evaluate",
        "ok": true,
        "reused": false,
        "reads": reads,
        "module": module,
        "site": [span_lo, span_hi],
        "instance": akv.get("INSTANCE").cloned().unwrap_or_default(),
        "concrete": concrete,
        "subst": akv.get("SUBST").cloned().unwrap_or_default(),
        "sig_key": sig_key,
        "value_key": value_key,
        "dep_hash": dep_hash,
        "body_hash": body_hash,
        "args_hash": args_hash,
        "result_tag": res_tag,
        "result_val": res_raw,
        "value": result_int,
        "entry_fn": "__aac_ct_eval",
        "target": target_name,
        "frontend": frontend,
        "executor": executor_id,
        "source_sha256": source_sha256,
        "facts_digest": facts_digest,
        "abc_sha256": abc_sha256,
        "abc_bytes": abc_bytes.len(),
        "aav_tool_sha256": sdk.manifest.tools.aav.sha256,
        "steps": aav_steps,
        "external_calls": aav_ext_calls,
        "live_allocs": aav_live,
        "solve_delta": 1,
        "exec_delta": 1,
        "hit_delta": 0,
        "publish_delta": publish_delta,
        "sig_hit_delta": if sig_hit { 1 } else { 0 },
        "aav_dispatches": 1,
    })
}

fn run_aace_cte_query(origin: AceImplOrigin, opts: CliOpts, started: Instant) -> i32 {
    let mut rec = CliReceipt::base(
        Some(AceImplChoice::Auto),
        Some(origin),
        Some("cte-query".to_string()),
        started,
    );
    rec.race_invocations = 0;
    rec.project_rs_invocations = 0;

    let Some(sdk_root) = opts.sdk_root.as_deref() else {
        rec.error = Some(ErrorRecord {
            code: "aace.cli/missing-sdk-root".to_string(),
            message: "`--ace-impl=auto cte-query` requires `--sdk-root <dir>`".to_string(),
        });
        return rec.emit(started, EXIT_REJECTED);
    };
    let Some(req_path) = opts.request_json.as_deref() else {
        rec.error = Some(ErrorRecord {
            code: "aace.cli/missing-request".to_string(),
            message: "`cte-query` requires `--request-json <file>`".to_string(),
        });
        return rec.emit(started, EXIT_REJECTED);
    };

    rec.sdk_probed = true;
    let sdk = match validate_sdk_manifest(sdk_root) {
        Ok(s) => s,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };
    let cache_root = opts
        .cache_dir
        .clone()
        .unwrap_or_else(|| env::temp_dir().join("m8-aace-cli-cache"));
    let cache_ns = match AaceCacheNamespace::derive(
        &cache_root,
        opts.race_cache_dir.as_deref(),
        &sdk.manifest,
    ) {
        Ok(ns) => ns,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };
    let _ = fs::create_dir_all(&cache_ns.cache_dir);
    rec.target_triple = Some(sdk.manifest.target_triple.clone());
    rec.sdk_version = Some(sdk.manifest.sdk_version.clone());
    rec.sdk_digest = Some(sdk.manifest.sdk_digest.clone());
    rec.cache_key = Some(cache_ns.cache_key.clone());
    rec.cache_dir = Some(cache_ns.cache_dir.display().to_string());
    let mut tools_map = BTreeMap::new();
    tools_map.insert("aac".to_string(), sdk.manifest.tools.aac.sha256.clone());
    tools_map.insert(
        "ace_aac_bridge".to_string(),
        sdk.manifest.tools.ace_aac_bridge.sha256.clone(),
    );
    tools_map.insert("aav".to_string(), sdk.manifest.tools.aav.sha256.clone());
    tools_map.insert("aa2r".to_string(), sdk.manifest.tools.aa2r.sha256.clone());
    tools_map.insert(
        "auto_parser_auto".to_string(),
        sdk.manifest.tools.auto_parser_auto.sha256.clone(),
    );
    rec.tool_sha256 = Some(tools_map);

    let req_text = match fs::read_to_string(req_path) {
        Ok(t) => t,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: "aace.cte/request-io".to_string(),
                message: format!("read request {}: {e}", req_path.display()),
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };
    let req_json: serde_json::Value = match serde_json::from_str(&req_text) {
        Ok(v) => v,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: "aace.cte/request-parse".to_string(),
                message: e.to_string(),
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };
    let ops: Vec<serde_json::Value> =
        if let Some(arr) = req_json.get("ops").and_then(|v| v.as_array()) {
            arr.clone()
        } else if let Some(arr) = req_json.as_array() {
            arr.clone()
        } else {
            vec![req_json]
        };

    let work = match new_scratch_dir(&cache_ns.cache_dir, "cte_query") {
        Ok(w) => w,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_FAILED);
        }
    };

    let registry = HostAuthorityRegistry::new();
    let mut mem_sig_cache = BTreeMap::new();
    let mut mem_val_cache = BTreeMap::new();
    let mut results = Vec::with_capacity(ops.len());
    let mut all_ok = true;
    for (idx, op) in ops.iter().enumerate() {
        let res = execute_one_cte_query_op(
            &sdk,
            &work,
            opts.project_dir.as_deref(),
            &opts.package,
            &opts.entry,
            opts.fuel,
            opts.cte_cache_dir.as_deref(),
            &registry,
            &mut mem_sig_cache,
            &mut mem_val_cache,
            op,
            idx,
            &mut rec.aace_invocations,
        );
        if !res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            all_ok = false;
        }
        results.push(res);
    }
    let stats = registry.stats();
    rec.ok = all_ok;
    rec.verdict = Some(if all_ok { "ok" } else { "rejected" }.to_string());
    rec.cte_query = Some(serde_json::json!({
        "schema": "aac.cte-host-session/1",
        "authority_stats": {
            "issued": stats.issued,
            "revoked": stats.revoked,
            "verified_ok": stats.verified_ok,
            "consumed_ok": stats.consumed_ok,
            "publish_verified_ok": stats.publish_verified_ok,
            "denied": stats.denied,
        },
        "results": results,
    }));
    rec.emit(started, if all_ok { EXIT_OK } else { EXIT_DIAGNOSTICS })
}

// ---------------------------------------------------------------------------
// PLAN-1586: Resident editing session (`m8-aace-cli --ace-impl=auto session`)
// Unifies L1 parse cache, L2 export-interface/query fragment cache, persistent
// `--worker-session` L3 Bridge fn_cache, incremental L4 LLD staging, and
// lease-protected high/low watermark GC.
// ---------------------------------------------------------------------------

struct SessionBridgeWorker {
    child: std::process::Child,
    stdin: Option<std::io::BufWriter<std::process::ChildStdin>>,
    stdout: std::io::BufReader<std::process::ChildStdout>,
    bridge_b3: String,
    rt_b3: String,
    cfg_b3: String,
    parallel_threads: usize,
    requests_served: u64,
}

impl Drop for SessionBridgeWorker {
    fn drop(&mut self) {
        // Closing stdin triggers clean EOF exit in `ace-aac-bridge --worker-session`.
        self.stdin.take();
        for _ in 0..50 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl SessionBridgeWorker {
    fn spawn(
        sdk: &ValidatedAaceSdk,
        fn_cache_dir: &Path,
        work_dir: &Path,
        bridge_b3: &str,
        rt_b3: &str,
        parallel_threads: usize,
    ) -> Result<Self, AaceCliError> {
        fs::create_dir_all(fn_cache_dir)
            .map_err(|e| AaceCliError::new("aace.session/io", e.to_string()))?;
        let mut cfg_json = serde_json::json!({
            "schema": "aace.bridge-codegen-experiment/1",
            "purpose": "m8-aace-cli-session",
            "target": AACE_HOST_TARGET,
            "abi": "mn.collections.cell/3",
            "mode": "native_hosted_collections",
            "opt_level": "speed",
            "regalloc_algorithm": "backtracking",
            "mir_rules_version": "off",
            "bridge_blake3": bridge_b3,
            "tool_digest": sdk.manifest.sdk_digest,
            "runtime_blake3": rt_b3,
            "fn_cache": {
                "cache_dir": fn_cache_dir.to_string_lossy(),
                "max_bytes": 536870912u64,
                "forbid_emit": false,
            },
            "parallel_threads": parallel_threads,
        });
        let _ = &mut cfg_json;
        let cfg_bytes = serde_json::to_vec_pretty(&cfg_json)
            .map_err(|e| AaceCliError::new("aace.bridge/encode", e.to_string()))?;
        let cfg_b3 = hex_bytes(&blake3_hash_bytes(&cfg_bytes));
        let cfg_path = work_dir.join(format!(
            "session-bridge-cfg-{}.json",
            WORK_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&cfg_path, &cfg_bytes)
            .map_err(|e| AaceCliError::new("aace.bridge/io", e.to_string()))?;

        let mut cmd = Command::new(&sdk.bridge_path);
        cmd.env_remove("ACE_AAC_FOREIGN_CONFIG")
            .env_remove("ACE_AAC_FOREIGN_CONFIG_BLAKE3")
            .arg("--worker-session")
            .arg(&cfg_path)
            .arg(&cfg_b3)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| {
            AaceCliError::new(
                "aace.bridge/spawn",
                format!("spawn session bridge {}: {e}", sdk.bridge_path.display()),
            )
        })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            AaceCliError::new("aace.bridge/spawn", "missing bridge session stdin")
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            AaceCliError::new("aace.bridge/spawn", "missing bridge session stdout")
        })?;
        Ok(Self {
            child,
            stdin: Some(std::io::BufWriter::new(stdin)),
            stdout: std::io::BufReader::new(stdout),
            bridge_b3: bridge_b3.to_string(),
            rt_b3: rt_b3.to_string(),
            cfg_b3,
            parallel_threads,
            requests_served: 0,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn exchange(
        &mut self,
        sdk: &ValidatedAaceSdk,
        abc: &[u8],
        package: &str,
        forbid_emit: bool,
        no_cache: bool,
        work_dir: &Path,
    ) -> Result<
        (
            Vec<(String, Vec<u8>)>,
            Vec<u8>,
            String,
            String,
            serde_json::Value,
            Vec<String>,
        ),
        AaceCliError,
    > {
        use std::io::Read as _;
        let t0 = Instant::now();
        let (mir_schema, mode, abi, execution) = route_abc_header(abc)?;
        let capabilities = record_capabilities(abc)?;
        let abc_hash = blake3_hash_bytes(abc);
        let sdk_hash = blake3_hash_bytes(sdk.manifest.sdk_digest.as_bytes());
        let mut id = [0u8; 16];
        id.copy_from_slice(&abc_hash[..16]);
        let lang_nonce = u64::from_le_bytes(abc_hash[0..8].try_into().unwrap()) | 1u64;
        let is_collections = matches!(mode, "native_hosted_collections" | "native_collections");
        let passes_hash = if is_collections {
            let tag = format!("{}:exp:speed:backtracking:off", sdk.manifest.tools.aac.sha256);
            blake3_hash_bytes(tag.as_bytes())
        } else {
            blake3_hash_bytes(sdk.manifest.tools.aac.sha256.as_bytes())
        };

        let req = BridgeRequest {
            id,
            mode: mode.to_string(),
            domains: BridgeDomains {
                build: AACE_HOST_TARGET.to_string(),
                host: AACE_HOST_TARGET.to_string(),
                target: AACE_HOST_TARGET.to_string(),
                abi: abi.to_string(),
                execution: execution.to_string(),
            },
            inputs: BridgeInputIdentity {
                source: abc_hash,
                grammar: blake3_hash_bytes(sdk.manifest.frontend_digest.as_bytes()),
                passes: passes_hash,
                stdlib: blake3_hash_bytes(sdk.manifest.stdlib_digest.as_bytes()),
                dependencies: sdk_hash,
            },
            owner: format!("{package}.main"),
            mir_schema: mir_schema.to_string(),
            options: BridgeOptions {
                remaining_ms: 60_000,
                lang_nonce,
            },
            capabilities: capabilities.clone(),
            globals: Vec::new(),
            initializers: Vec::new(),
        };

        let meta_bytes = serde_json::to_vec(&req)
            .map_err(|e| AaceCliError::new("aace.bridge/encode", e.to_string()))?;
        let hash = aq01_body_hash(&meta_bytes, abc);

        let wit_path = if is_collections {
            Some(work_dir.join(format!(
                "sess-wit-{}-{}.json",
                std::process::id(),
                WORK_SEQ.fetch_add(1, Ordering::Relaxed)
            )))
        } else {
            None
        };
        let wit_bytes = wit_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        let mut flags: u8 = 0;
        if forbid_emit {
            flags |= 1 << 0;
        }
        if no_cache {
            flags |= 1 << 1;
        }

        let stdin = self.stdin.as_mut().ok_or_else(|| {
            AaceCliError::new("aace.bridge/closed", "bridge session worker stdin closed")
        })?;
        stdin
            .write_all(b"AS01")
            .and_then(|_| stdin.write_all(&[flags]))
            .and_then(|_| stdin.write_all(&(wit_bytes.len() as u32).to_le_bytes()))
            .and_then(|_| stdin.write_all(&wit_bytes))
            .and_then(|_| stdin.write_all(b"AQ01"))
            .and_then(|_| stdin.write_all(&(meta_bytes.len() as u32).to_le_bytes()))
            .and_then(|_| stdin.write_all(&(abc.len() as u32).to_le_bytes()))
            .and_then(|_| stdin.write_all(&hash))
            .and_then(|_| stdin.write_all(&meta_bytes))
            .and_then(|_| stdin.write_all(abc))
            .and_then(|_| stdin.flush())
            .map_err(|e| AaceCliError::new("aace.bridge/session-write", e.to_string()))?;

        // Read exact AR01 frame: 44-byte header + meta_len + pay_len body.
        let mut hdr = [0u8; 44];
        self.stdout
            .read_exact(&mut hdr)
            .map_err(|e| AaceCliError::new("aace.bridge/session-read", e.to_string()))?;
        if &hdr[0..4] != b"AR01" {
            return Err(AaceCliError::new(
                "aace.bridge/bad-frame",
                "expected AR01 frame from session bridge",
            ));
        }
        let r_meta_len = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
        let r_pay_len = u32::from_le_bytes(hdr[8..12].try_into().unwrap()) as usize;
        let total = 44usize
            .checked_add(r_meta_len)
            .and_then(|v| v.checked_add(r_pay_len))
            .ok_or_else(|| AaceCliError::new("aace.bridge/bad-frame", "AR01 length overflow"))?;
        let mut resp_buf = vec![0u8; total];
        resp_buf[..44].copy_from_slice(&hdr);
        self.stdout
            .read_exact(&mut resp_buf[44..])
            .map_err(|e| AaceCliError::new("aace.bridge/session-read", e.to_string()))?;

        self.requests_served += 1;
        let bridge_ms = t0.elapsed().as_millis() as u64;

        let parsed_res = parse_and_verify_ar01(&resp_buf, id, hash);
        let wit_raw = wit_path.as_ref().and_then(|p| {
            let b = fs::read(p).ok();
            let _ = fs::remove_file(p);
            b
        });
        let (out_units, wrapper_bytes, wrapper_symbol, runtime) = match parsed_res {
            Ok(v) => v,
            Err(e) => {
                // Propagate typed witness failure code (e.g. `bridge.fn-cache-forbid-emit`) if present.
                if let Some(wb) = wit_raw {
                    if let Ok(wv) = serde_json::from_slice::<serde_json::Value>(&wb) {
                        if let Some(fc) = wv.get("failure_code").and_then(|v| v.as_str()) {
                            let fm = wv
                                .get("failure_message")
                                .and_then(|v| v.as_str())
                                .unwrap_or(&e.message);
                            return Err(AaceCliError::new(fc, fm.to_string()));
                        }
                    }
                }
                return Err(e);
            }
        };

        let mut l3_elf_hashes: Vec<String> = Vec::new();
        let l3_summary = if is_collections {
            let wb = wit_raw.ok_or_else(|| {
                AaceCliError::new("aace.bridge/witness-missing", "session witness file missing")
            })?;
            let abc_hex = hex_bytes(&abc_hash);
            let expected_w = CliExpectedWitness {
                config_blake3: &self.cfg_b3,
                purpose: "m8-aace-cli-session",
                request_id: id,
                request_hash: hash,
                abc_blake3: &abc_hex,
                mode,
                target: AACE_HOST_TARGET,
                abi,
                execution,
                mir_schema,
                bridge_blake3: &self.bridge_b3,
                sdk_digest: &sdk.manifest.sdk_digest,
                runtime_blake3: &self.rt_b3,
                opt_level: "speed",
                regalloc_algorithm: "backtracking",
                capabilities: &capabilities,
            };
            let verified = verify_cli_experiment_witness(
                &wb,
                &expected_w,
                &out_units,
                &wrapper_symbol,
                &wrapper_bytes,
                &runtime,
            )?;
            for cu in &verified.collection_units {
                l3_elf_hashes.push(cu.blake3.clone());
            }
            let fc = verified.fn_cache.as_ref();
            let obj_hits = fc
                .and_then(|v| v.get("hits").and_then(|n| n.as_u64()))
                .unwrap_or(0);
            let emitted_units = fc
                .and_then(|v| v.get("emitted_units").and_then(|n| n.as_u64()))
                .unwrap_or(verified.collection_units.len() as u64);
            let eligible_units = fc
                .and_then(|v| v.get("eligible_units").and_then(|n| n.as_u64()))
                .unwrap_or(verified.collection_units.len() as u64);
            let corrupt_refused = fc
                .and_then(|v| v.get("corrupt_refused").and_then(|n| n.as_u64()))
                .unwrap_or(0);
            let published = fc
                .and_then(|v| v.get("published").and_then(|n| n.as_u64()))
                .unwrap_or(0);
            let isa_reads = verified
                .readback
                .as_ref()
                .map(|r| r.isa_reads as u64)
                .unwrap_or(0);
            serde_json::json!({
                "mode": mode,
                "fn_cache_enabled": !no_cache,
                "forbid_emit": forbid_emit,
                "eligible_units": eligible_units,
                "obj_hits": obj_hits,
                "codegen_emit_units": emitted_units,
                "isa_reads": isa_reads,
                "corrupt_refused": corrupt_refused,
                "published": published,
                "parallel_threads": self.parallel_threads,
                "session_worker_reused": self.requests_served > 1,
                "bridge_ms": bridge_ms,
            })
        } else {
            serde_json::json!({
                "mode": mode,
                "fn_cache_enabled": false,
                "forbid_emit": forbid_emit,
                "eligible_units": out_units.len(),
                "obj_hits": 0,
                "codegen_emit_units": out_units.len(),
                "isa_reads": out_units.len(),
                "corrupt_refused": 0,
                "published": 0,
                "parallel_threads": 1,
                "session_worker_reused": self.requests_served > 1,
                "bridge_ms": bridge_ms,
            })
        };
        Ok((
            out_units,
            wrapper_bytes,
            wrapper_symbol,
            runtime,
            l3_summary,
            l3_elf_hashes,
        ))
    }
}

#[allow(clippy::too_many_arguments)]
fn link_native_staged(
    lld: &Path,
    stager: &mut auto_lang_ace_host::resident_session::L4ObjectStager,
    stage_dir: &Path,
    units: &[(String, Vec<u8>)],
    wrapper: &[u8],
    wrapper_symbol: &str,
    runtime_kind: &str,
    sdk: &ValidatedAaceSdk,
    out_staged_bin: &Path,
) -> Result<(usize, u64), AaceCliError> {
    let t0 = Instant::now();
    let (obj_paths, files_written) = stager
        .stage_objects(stage_dir, wrapper, units)
        .map_err(|e| AaceCliError::new("aace.link/stage", e))?;
    if let Some(parent) = out_staged_bin.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AaceCliError::new("aace.link/io", e.to_string()))?;
    }
    let mut cmd = Command::new(lld);
    if cfg!(windows) {
        let um = windows_sdk_um_dir()?;
        cmd.args([
            "-flavor",
            "link",
            "/nologo",
            "/machine:x64",
            "/subsystem:console",
        ])
        .arg(format!("/entry:{wrapper_symbol}"))
        .arg(format!("/out:{}", out_staged_bin.display()))
        .arg(format!("/libpath:{}", um.display()))
        .args(&obj_paths)
        .args(["kernel32.lib", "bcrypt.lib"]);
    } else {
        cmd.arg("--entry=_start")
            .arg("-static")
            .arg("--build-id=none");
        if runtime_kind != "none" {
            cmd.arg("--gc-sections");
        }
        cmd.arg("-o").arg(out_staged_bin).args(&obj_paths);
    }
    if runtime_kind == "collections" {
        cmd.arg(&sdk.collections_runtime_path);
    } else if runtime_kind == "text" {
        let archive = if cfg!(windows) {
            "lib/runtime-dev/ac_text_runtime.lib"
        } else {
            "lib/runtime-dev/libac_text_runtime.a"
        };
        if !sdk
            .manifest
            .runtime_archives
            .iter()
            .any(|e| e.rel_path == archive)
        {
            return Err(AaceCliError::new(
                "aace.sdk/missing-file",
                format!("SDK runtime_archives must include {archive}"),
            ));
        }
        cmd.arg(sdk.sdk_root.join(archive));
    }
    let out = cmd.output().map_err(|e| {
        AaceCliError::new(
            "aace.link/spawn",
            format!("spawn linker {}: {e}", lld.display()),
        )
    })?;
    if !out.status.success() {
        return Err(AaceCliError::new(
            "aace.link/failed",
            format!(
                "linker exited {:?}: {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(out_staged_bin, fs::Permissions::from_mode(0o755));
    }
    Ok((files_written, t0.elapsed().as_millis() as u64))
}

#[derive(Debug, Deserialize)]
struct SessionCommandReq {
    op: String,
    #[serde(default)]
    session_key: Option<String>,
    #[serde(default)]
    impl_id: Option<String>,
    #[serde(default)]
    session: Option<u64>,
    #[serde(default)]
    hold: Option<u64>,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    package: Option<String>,
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    out: Option<String>,
    #[serde(default)]
    verify_run: bool,
    #[serde(default)]
    verify_run_args: Vec<String>,
    #[serde(default)]
    emit_abc_only: bool,
    #[serde(default)]
    forbid_parse: bool,
    #[serde(default)]
    forbid_solve: bool,
    #[serde(default)]
    forbid_emit: bool,
    #[serde(default)]
    no_cache: bool,
    #[serde(default)]
    parse_jobs: Option<usize>,
    #[serde(default)]
    cancel_before_publish: bool,
    #[serde(default)]
    stale_seq: Option<u64>,
    #[serde(default)]
    force: bool,
}

fn emit_jsonl(val: &serde_json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut out, val);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn compute_project_snapshot_digest(
    project_dir: &Path,
    inventory: &str,
) -> Result<String, AaceCliError> {
    let mut buf = Vec::new();
    for raw in inventory.lines().filter(|l| !l.trim().is_empty()) {
        let name = raw.trim();
        let p = project_dir.join(format!("{name}.at"));
        let bytes = fs::read(&p).map_err(|e| {
            AaceCliError::new("aace.session/io", format!("read {}: {e}", p.display()))
        })?;
        buf.extend_from_slice(&(name.len() as u64).to_le_bytes());
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        buf.extend_from_slice(&bytes);
    }
    Ok(hex_bytes(&blake3_hash_bytes(&buf)))
}

fn run_aace_resident_session(
    _origin: AceImplOrigin,
    opts: CliOpts,
    started: Instant,
) -> i32 {
    use auto_lang_ace_host::resident_session::{
        run_watermark_gc, L4ObjectStager, SessionWorld, StoreGcConfig, StoreLeaseSet,
        DEFAULT_GC_HIGH_WATER_BYTES, DEFAULT_GC_LOW_WATER_BYTES,
    };
    use std::io::BufRead as _;

    let Some(sdk_root) = opts.sdk_root.as_deref() else {
        emit_jsonl(&serde_json::json!({
            "ok": false, "op": "startup",
            "error": {"code": "aace.sdk/missing-flag", "message": "`session` requires `--sdk-root <dir>`"}
        }));
        return EXIT_REJECTED;
    };
    let sdk = match validate_sdk_manifest(sdk_root) {
        Ok(s) => s,
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_REJECTED;
        }
    };
    let cache_root = opts
        .cache_dir
        .clone()
        .unwrap_or_else(|| env::temp_dir().join("m8-aace-cli-cache"));
    let cache_ns = match AaceCacheNamespace::derive(
        &cache_root,
        opts.race_cache_dir.as_deref(),
        &sdk.manifest,
    ) {
        Ok(ns) => ns,
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_REJECTED;
        }
    };
    let store_root = cache_ns.cache_dir.join("store");
    let l3_fn_cache_dir = store_root.join("l3-fn-cache");
    let l4_link_root = store_root.join("l4-link");
    let session_work = cache_ns
        .cache_dir
        .join(format!("session-work-{}", std::process::id()));
    for d in [&store_root, &l3_fn_cache_dir, &l4_link_root, &session_work] {
        if let Err(e) = fs::create_dir_all(d) {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": "aace.session/io", "message": e.to_string()}
            }));
            return EXIT_FAILED;
        }
    }
    let lld = match locate_lld(opts.linker.as_deref()) {
        Ok(l) => l,
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_FAILED;
        }
    };
    let bridge_b3 = match blake3_file_hex_cli(&sdk.bridge_path) {
        Ok(h) => h,
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_FAILED;
        }
    };
    let rt_path = sdk
        .sdk_root
        .join("lib/runtime-dev/libace_collections_runtime.a");
    let rt_b3 = match blake3_file_hex_cli(&rt_path) {
        Ok(h) => h,
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_FAILED;
        }
    };
    let parallel_threads = opts
        .session_parallel_threads
        .filter(|t| matches!(t, 1 | 2 | 4))
        .unwrap_or(4);
    let mut bridge_worker = match SessionBridgeWorker::spawn(
        &sdk,
        &l3_fn_cache_dir,
        &session_work,
        &bridge_b3,
        &rt_b3,
        parallel_threads,
    ) {
        Ok(w) => Some(w),
        Err(e) => {
            emit_jsonl(&serde_json::json!({
                "ok": false, "op": "startup",
                "error": {"code": e.code, "message": e.message}
            }));
            return EXIT_FAILED;
        }
    };

    let gc_cfg = StoreGcConfig {
        high_water_bytes: opts.gc_high_bytes.unwrap_or(DEFAULT_GC_HIGH_WATER_BYTES),
        low_water_bytes: opts.gc_low_bytes.unwrap_or(DEFAULT_GC_LOW_WATER_BYTES),
    };
    let mut world = SessionWorld::new();
    let mut l4_stagers: std::collections::HashMap<PathBuf, L4ObjectStager> =
        std::collections::HashMap::new();
    let mut aace_invocations_total: u64 = 0;

    let bridge_pid = bridge_worker.as_ref().map(|w| w.child.id()).unwrap_or(0);
    emit_jsonl(&serde_json::json!({
        "ok": true,
        "op": "ready",
        "schema": "m8.aace-session-receipt/1",
        "sdk_version": sdk.manifest.sdk_version,
        "sdk_digest": sdk.manifest.sdk_digest,
        "cache_key": cache_ns.cache_key,
        "cache_dir": cache_ns.cache_dir.display().to_string(),
        "store_root": store_root.display().to_string(),
        "bridge_pid": bridge_pid,
        "parallel_threads": parallel_threads,
        "gc_high_bytes": gc_cfg.high_water_bytes,
        "gc_low_bytes": gc_cfg.low_water_bytes,
        "race_invocations": 0,
        "startup_ms": started.elapsed().as_millis() as u64,
    }));

    let stdin = std::io::stdin();
    let mut line = String::new();
    let mut reader = std::io::BufReader::new(stdin.lock());
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req_t0 = Instant::now();
        let req: SessionCommandReq = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                emit_jsonl(&serde_json::json!({
                    "ok": false,
                    "op": "parse",
                    "error": {"code": "aace.session/bad-json", "message": e.to_string()},
                }));
                continue;
            }
        };

        match req.op.as_str() {
            "shutdown" => {
                drop(bridge_worker.take());
                let _ = fs::remove_dir_all(&session_work);
                emit_jsonl(&serde_json::json!({
                    "ok": true,
                    "op": "shutdown",
                    "stats": world.stats(),
                    "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                }));
                return EXIT_OK;
            }
            "open" => {
                let key = req.session_key.as_deref().unwrap_or("default");
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.open(key, impl_id) {
                    Ok(tok) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "open", "rc": 0, "session_token": tok,
                        "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "open", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "cancel" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.cancel(sid, impl_id) {
                    Ok(seq) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "cancel", "rc": 0, "session_token": sid, "cancelled_seq": seq,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "cancel", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "hold" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.hold(sid, impl_id) {
                    Ok(htok) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "hold", "rc": 0, "session_token": sid, "hold_token": htok,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "hold", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "read_current" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.read_current(sid, impl_id) {
                    Ok(art) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "read_current", "rc": 0, "artifact": art,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "read_current", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "read_hold" => {
                let hid = req.hold.unwrap_or(0);
                match world.read_hold(hid) {
                    Ok(art) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "read_hold", "rc": 0, "artifact": art,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "read_hold", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "release" => {
                let sid = req.session.unwrap_or(0);
                let hid = req.hold.unwrap_or(0);
                match world.release(sid, hid) {
                    Ok(()) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "release", "rc": 0, "session_token": sid, "hold_token": hid,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "release", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "reset" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.reset(sid, impl_id) {
                    Ok(()) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "reset", "rc": 0, "session_token": sid,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "reset", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "close" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                match world.close(sid, impl_id) {
                    Ok(()) => emit_jsonl(&serde_json::json!({
                        "ok": true, "op": "close", "rc": 0, "session_token": sid,
                    })),
                    Err((rc, msg)) => emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "close", "rc": rc,
                        "error": {"code": "aace.session/refused", "message": msg},
                    })),
                }
            }
            "stats" => {
                emit_jsonl(&serde_json::json!({
                    "ok": true,
                    "op": "stats",
                    "stats": world.stats(),
                    "aace_invocations_total": aace_invocations_total,
                    "race_invocations": 0,
                }));
            }
            "gc" => {
                let active = world.active_leases();
                let gc_rep = run_watermark_gc(&store_root, gc_cfg, &active, req.force);
                emit_jsonl(&serde_json::json!({
                    "ok": true,
                    "op": "gc",
                    "gc": gc_rep,
                    "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                }));
            }
            "build" => {
                let sid = req.session.unwrap_or(0);
                let impl_id = req.impl_id.as_deref().unwrap_or("aace");
                let Some(ref proj_s) = req.project else {
                    emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "build",
                        "error": {"code": "aace.session/missing-project", "message": "`build` requires `project`"}
                    }));
                    continue;
                };
                let proj_dir = std::path::absolute(Path::new(proj_s))
                    .unwrap_or_else(|_| PathBuf::from(proj_s));
                let package = req.package.as_deref().unwrap_or("app");
                let entry = req.entry.as_deref().unwrap_or("main.at");
                let proj = match discover_project_at_files(&proj_dir, entry) {
                    Ok(p) => p,
                    Err(e) => {
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build",
                            "error": {"code": e.code, "message": e.message}
                        }));
                        continue;
                    }
                };
                let snap_digest = match compute_project_snapshot_digest(&proj_dir, &proj.inventory) {
                    Ok(d) => d,
                    Err(e) => {
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build",
                            "error": {"code": e.code, "message": e.message}
                        }));
                        continue;
                    }
                };
                let seq = match world.submit(sid, impl_id, &snap_digest) {
                    Ok(s) => s,
                    Err((rc, msg)) => {
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build", "rc": rc,
                            "error": {"code": "aace.session/refused", "message": msg}
                        }));
                        continue;
                    }
                };

                let req_seq_id = WORK_SEQ.fetch_add(1, Ordering::Relaxed);
                let req_work = session_work.join(format!("req-{req_seq_id}"));
                let _ = fs::create_dir_all(&req_work);
                let report_path = req_work.join("compile.txt");
                let abc_path = req_work.join("s.abc");
                let out_bin = req
                    .out
                    .as_deref()
                    .map(|p| std::path::absolute(Path::new(p)).unwrap_or_else(|_| PathBuf::from(p)))
                    .unwrap_or_else(|| req_work.join("aace-app.elf"));

                let mut req_opts = CliOpts {
                    sdk_root: opts.sdk_root.clone(),
                    cache_dir: opts.cache_dir.clone(),
                    race_cache_dir: opts.race_cache_dir.clone(),
                    project_dir: Some(proj_dir.clone()),
                    package: package.to_string(),
                    entry: entry.to_string(),
                    fuel: opts.fuel,
                    out_file: Some(out_bin.clone()),
                    out_dir: None,
                    linker: Some(lld.clone()),
                    verify_run: req.verify_run,
                    cargo_build_and_run: false,
                    profile: opts.profile.clone(),
                    grammar: None,
                    overlay: None,
                    experimental_codegen: None,
                    request_json: None,
                    cte_cache_dir: None,
                    no_cache: req.no_cache,
                    parse_cache_forbid_parse: req.forbid_parse,
                    l2_forbid_solve: req.forbid_solve,
                    emit_abc_only: req.emit_abc_only,
                    parse_jobs: req.parse_jobs.unwrap_or(opts.parse_jobs),
                    gc_high_bytes: opts.gc_high_bytes,
                    gc_low_bytes: opts.gc_low_bytes,
                    session_parallel_threads: Some(parallel_threads),
                };
                let _ = &mut req_opts;

                let mut build_leases = StoreLeaseSet::default();
                let mut req_invocations = 0u64;
                let (report, l1_sum, l2_sum) = match run_aac_compile_l2_with_leases(
                    &sdk,
                    &cache_ns,
                    &req_work,
                    &req_opts,
                    &proj_dir,
                    package,
                    &proj.inventory,
                    &report_path,
                    &abc_path,
                    &mut req_invocations,
                    if req.no_cache {
                        None
                    } else {
                        Some(&mut build_leases)
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                            "error": {"code": e.code, "message": e.message},
                            "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                        }));
                        continue;
                    }
                };
                aace_invocations_total += req_invocations;

                if report.trim_start().starts_with("ERROR ") {
                    let diag = parse_aac_error_line(&report);
                    let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                    let _ = fs::remove_dir_all(&req_work);
                    emit_jsonl(&serde_json::json!({
                        "ok": false,
                        "op": "build",
                        "session_token": sid,
                        "request_seq": seq,
                        "verdict": "diagnostics",
                        "diagnostics": [diag],
                        "layers": {"l1": l1_sum, "l2": l2_sum},
                        "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                    }));
                    continue;
                }

                let abc_bytes = match fs::read(&abc_path) {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                            "error": {"code": "aace.aac/missing-abc", "message": e.to_string()},
                        }));
                        continue;
                    }
                };
                let abc_sha256 = sha256_bytes_hex(&abc_bytes);

                if req.emit_abc_only {
                    let complete_seq = req.stale_seq.unwrap_or(seq);
                    match world.complete(
                        sid,
                        impl_id,
                        complete_seq,
                        &snap_digest,
                        req.cancel_before_publish,
                        Some((
                            abc_sha256.clone(),
                            String::new(),
                            out_bin.display().to_string(),
                            None,
                            build_leases,
                        )),
                    ) {
                        Ok(pub_art) => {
                            let _ = auto_lang_ace_host::resident_session::atomic_write_artifact(
                                &out_bin,
                                &abc_bytes,
                            );
                            let gc_rep = if req.no_cache {
                                None
                            } else {
                                Some(run_watermark_gc(
                                    &store_root,
                                    gc_cfg,
                                    &world.active_leases(),
                                    false,
                                ))
                            };
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": true,
                                "op": "build",
                                "session_token": sid,
                                "request_seq": seq,
                                "result_generation": pub_art.generation,
                                "verdict": "ok",
                                "abc_bytes": abc_bytes.len(),
                                "abc_sha256": abc_sha256,
                                "layers": {"l1": l1_sum, "l2": l2_sum},
                                "gc": gc_rep,
                                "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                            }));
                        }
                        Err((rc, msg)) => {
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": false, "op": "build", "rc": rc,
                                "session_token": sid, "request_seq": seq,
                                "verdict": "refused",
                                "error": {"code": "aace.session/refused", "message": msg},
                                "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                            }));
                        }
                    }
                    continue;
                }

                // Ensure persistent bridge session worker is alive.
                if bridge_worker.is_none() {
                    match SessionBridgeWorker::spawn(
                        &sdk,
                        &l3_fn_cache_dir,
                        &session_work,
                        &bridge_b3,
                        &rt_b3,
                        parallel_threads,
                    ) {
                        Ok(w) => bridge_worker = Some(w),
                        Err(e) => {
                            let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                                "error": {"code": e.code, "message": e.message},
                            }));
                            continue;
                        }
                    }
                }
                let bridge_res = bridge_worker.as_mut().unwrap().exchange(
                    &sdk,
                    &abc_bytes,
                    package,
                    req.forbid_emit,
                    req.no_cache,
                    &req_work,
                );
                let (units, wrapper, wrapper_sym, runtime_kind, l3_sum, l3_hashes) =
                    match bridge_res {
                        Ok(v) => v,
                        Err(e) => {
                            if e.code.starts_with("aace.bridge/session-") {
                                // Pipe broken: drop worker so next request respawns cleanly.
                                bridge_worker = None;
                            }
                            let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": false,
                                "op": "build",
                                "session_token": sid,
                                "request_seq": seq,
                                "verdict": "bridge_rejected",
                                "error": {"code": e.code, "message": e.message},
                                "layers": {"l1": l1_sum, "l2": l2_sum},
                                "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                            }));
                            continue;
                        }
                    };
                for h in l3_hashes {
                    build_leases.l3_keys.insert(h);
                }

                // L4 incremental object staging + LLD link to staging ELF (does not touch `out_bin`).
                let proj_tag = hex_bytes(&blake3_hash_bytes(
                    proj_dir.to_string_lossy().as_bytes(),
                ));
                let stage_dir = if req.no_cache {
                    req_work.join("link-objs")
                } else {
                    l4_link_root.join(&proj_tag[..16])
                };
                let stager = l4_stagers.entry(stage_dir.clone()).or_default();
                let staged_elf = req_work.join("staged-output.elf");
                let (files_written, link_ms) = match link_native_staged(
                    &lld,
                    stager,
                    &stage_dir,
                    &units,
                    &wrapper,
                    &wrapper_sym,
                    &runtime_kind,
                    &sdk,
                    &staged_elf,
                ) {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                            "error": {"code": e.code, "message": e.message},
                            "layers": {"l1": l1_sum, "l2": l2_sum, "l3": l3_sum},
                        }));
                        continue;
                    }
                };
                let image = match fs::read(&staged_elf) {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                            "error": {"code": "aace.link/io", "message": e.to_string()},
                        }));
                        continue;
                    }
                };
                let verify_img = if cfg!(windows) {
                    verify_pe_x64_bytes(&image, "output.exe")
                } else {
                    verify_elf64_aarch64_bytes(&image, true, "output.elf")
                };
                if let Err(e) = verify_img {
                    let _ = world.complete(sid, impl_id, seq, &snap_digest, false, None);
                    let _ = fs::remove_dir_all(&req_work);
                    emit_jsonl(&serde_json::json!({
                        "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                        "error": {"code": e.code, "message": e.message},
                    }));
                    continue;
                }
                let elf_sha256 = sha256_bytes_hex(&image);

                // Re-check snapshot + session admission BEFORE atomically publishing `out_bin`!
                let cur_snap = compute_project_snapshot_digest(&proj_dir, &proj.inventory)
                    .unwrap_or_else(|_| snap_digest.clone());
                let complete_seq = req.stale_seq.unwrap_or(seq);
                let mut run_ms = 0u64;
                let mut run_exit: Option<i32> = None;
                let mut run_result: Option<i64> = None;
                let mut run_stdout: Option<String> = None;

                // Execute verification against the staged ELF before publication if requested.
                if req.verify_run && !req.cancel_before_publish && complete_seq == seq && cur_snap == snap_digest {
                    let run_t0 = Instant::now();
                    let mut rcmd = offline_tool(&staged_elf);
                    if !req.verify_run_args.is_empty() {
                        rcmd.args(&req.verify_run_args);
                    }
                    match rcmd.output() {
                        Ok(ro) => {
                            run_ms = run_t0.elapsed().as_millis() as u64;
                            run_exit = ro.status.code();
                            let out_s = String::from_utf8_lossy(&ro.stdout).trim().to_string();
                            let err_s = String::from_utf8_lossy(&ro.stderr).trim().to_string();
                            let combined = if !out_s.is_empty() { out_s } else { err_s };
                            let mut parsed_val = ro.status.code().map(i64::from);
                            for l in combined.lines() {
                                if let Some(rest) = l.strip_prefix("MN-RESULT ") {
                                    if let Some(tok) = rest.split_whitespace().last() {
                                        if let Ok(v) = tok.parse::<i64>() {
                                            parsed_val = Some(v);
                                        }
                                    }
                                } else if let Some(rest) = l.strip_prefix("RESULT=") {
                                    if let Ok(v) = rest.trim().parse::<i64>() {
                                        parsed_val = Some(v);
                                    }
                                } else if let Some(rest) = l.strip_prefix("value:") {
                                    if let Ok(v) = rest.trim().parse::<i64>() {
                                        parsed_val = Some(v);
                                    }
                                }
                            }
                            if !combined.is_empty() {
                                run_stdout = Some(combined);
                            }
                            run_result = parsed_val;
                        }
                        Err(e) => {
                            let _ = world.complete(sid, impl_id, seq, &cur_snap, false, None);
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                                "error": {"code": "aace.build/exec-failed", "message": e.to_string()},
                            }));
                            continue;
                        }
                    }
                }

                match world.complete(
                    sid,
                    impl_id,
                    complete_seq,
                    &cur_snap,
                    req.cancel_before_publish,
                    Some((
                        abc_sha256.clone(),
                        elf_sha256.clone(),
                        out_bin.display().to_string(),
                        run_result,
                        build_leases,
                    )),
                ) {
                    Ok(pub_art) => {
                        if let Err(e) =
                            auto_lang_ace_host::resident_session::atomic_write_artifact(
                                &out_bin,
                                &image,
                            )
                        {
                            let _ = fs::remove_dir_all(&req_work);
                            emit_jsonl(&serde_json::json!({
                                "ok": false, "op": "build", "session_token": sid, "request_seq": seq,
                                "error": {"code": "aace.link/publish", "message": e},
                            }));
                            continue;
                        }
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let _ =
                                fs::set_permissions(&out_bin, fs::Permissions::from_mode(0o755));
                        }
                        let gc_rep = if req.no_cache {
                            None
                        } else {
                            Some(run_watermark_gc(
                                &store_root,
                                gc_cfg,
                                &world.active_leases(),
                                false,
                            ))
                        };
                        let total_ms = req_t0.elapsed().as_millis() as u64;
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": true,
                            "op": "build",
                            "session_token": sid,
                            "request_seq": seq,
                            "result_generation": pub_art.generation,
                            "verdict": "ok",
                            "race_invocations": 0,
                            "abc_bytes": abc_bytes.len(),
                            "abc_sha256": abc_sha256,
                            "elf_path": out_bin.display().to_string(),
                            "elf_bytes": image.len(),
                            "elf_sha256": elf_sha256,
                            "verify_run_exit_code": run_exit,
                            "verify_run_result": run_result,
                            "verify_run_stdout": run_stdout,
                            "layers": {
                                "l1": l1_sum,
                                "l2": l2_sum,
                                "l3": l3_sum,
                                "l4": {
                                    "staged_files_written": files_written,
                                    "total_units": units.len(),
                                    "link_ms": link_ms,
                                    "run_ms": run_ms,
                                    "total_ms": total_ms,
                                },
                            },
                            "gc": gc_rep,
                            "elapsed_ms": total_ms,
                        }));
                    }
                    Err((rc, msg)) => {
                        // Refused (cancelled / stale): staged ELF discarded, previous `out_bin` untouched!
                        let _ = fs::remove_dir_all(&req_work);
                        emit_jsonl(&serde_json::json!({
                            "ok": false,
                            "op": "build",
                            "rc": rc,
                            "session_token": sid,
                            "request_seq": seq,
                            "verdict": "refused",
                            "error": {"code": "aace.session/refused", "message": msg},
                            "layers": {"l1": l1_sum, "l2": l2_sum, "l3": l3_sum},
                            "elapsed_ms": req_t0.elapsed().as_millis() as u64,
                        }));
                    }
                }
            }
            other => {
                emit_jsonl(&serde_json::json!({
                    "ok": false,
                    "op": other,
                    "error": {"code": "aace.session/unknown-op", "message": format!("unknown session op `{other}`")},
                }));
            }
        }
    }

    drop(bridge_worker.take());
    let _ = fs::remove_dir_all(&session_work);
    EXIT_OK
}

fn run_aace_clean(
    origin: AceImplOrigin,
    cmd: AaceCliCommand,
    opts: CliOpts,
    started: Instant,
) -> i32 {
    let mut rec = CliReceipt::base(
        Some(AceImplChoice::Auto),
        Some(origin),
        Some(cmd.as_str().to_string()),
        started,
    );
    rec.race_invocations = 0;
    rec.project_rs_invocations = 0;

    let Some(sdk_root) = opts.sdk_root.as_deref() else {
        rec.error = Some(ErrorRecord {
            code: "aace.cli/missing-sdk-root".to_string(),
            message: "`--ace-impl=auto` requires explicit `--sdk-root <dir>`".to_string(),
        });
        return rec.emit(started, EXIT_REJECTED);
    };

    rec.sdk_probed = true;
    let sdk = match validate_sdk_manifest(sdk_root) {
        Ok(s) => s,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };

    let cache_root = opts
        .cache_dir
        .clone()
        .unwrap_or_else(|| env::temp_dir().join("m8-aace-cli-cache"));
    let cache_ns = match AaceCacheNamespace::derive(
        &cache_root,
        opts.race_cache_dir.as_deref(),
        &sdk.manifest,
    ) {
        Ok(ns) => ns,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_REJECTED);
        }
    };
    if let Err(e) = fs::create_dir_all(&cache_ns.cache_dir) {
        rec.error = Some(ErrorRecord {
            code: "aace.cache/io".to_string(),
            message: format!("create cache dir {}: {e}", cache_ns.cache_dir.display()),
        });
        return rec.emit(started, EXIT_FAILED);
    }

    rec.target_triple = Some(sdk.manifest.target_triple.clone());
    rec.sdk_version = Some(sdk.manifest.sdk_version.clone());
    rec.sdk_digest = Some(sdk.manifest.sdk_digest.clone());
    rec.cache_key = Some(cache_ns.cache_key.clone());
    rec.cache_dir = Some(cache_ns.cache_dir.display().to_string());

    let mut tools_map = BTreeMap::new();
    tools_map.insert("aac".to_string(), sdk.manifest.tools.aac.sha256.clone());
    tools_map.insert(
        "ace_aac_bridge".to_string(),
        sdk.manifest.tools.ace_aac_bridge.sha256.clone(),
    );
    tools_map.insert("aav".to_string(), sdk.manifest.tools.aav.sha256.clone());
    tools_map.insert("aa2r".to_string(), sdk.manifest.tools.aa2r.sha256.clone());
    tools_map.insert(
        "auto_parser_auto".to_string(),
        sdk.manifest.tools.auto_parser_auto.sha256.clone(),
    );
    rec.tool_sha256 = Some(tools_map);

    let work = match new_scratch_dir(&cache_ns.cache_dir, cmd.as_str()) {
        Ok(w) => w,
        Err(e) => {
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            return rec.emit(started, EXIT_FAILED);
        }
    };

    match cmd {
        AaceCliCommand::Check => {
            let Some(proj_dir) = opts.project_dir.as_deref() else {
                rec.error = Some(ErrorRecord {
                    code: "aace.cli/missing-project".to_string(),
                    message: "`check` requires `--project <dir>`".to_string(),
                });
                return rec.emit(started, EXIT_REJECTED);
            };
            let proj = match discover_project_at_files(proj_dir, &opts.entry) {
                Ok(p) => p,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_REJECTED);
                }
            };
            let report_path = work.join("check-report.txt");
            let (report, l1_summary) = match run_aac_compile_l1(
                &sdk,
                &cache_ns,
                &work,
                &opts,
                proj_dir,
                &opts.package,
                &proj.inventory,
                "verify",
                &report_path,
                None,
                &mut rec.aace_invocations,
            ) {
                Ok(r) => r,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            rec.l1_parse_cache = l1_summary;
            if report.trim_start().starts_with("hir(") {
                rec.ok = true;
                rec.verdict = Some("clean".to_string());
                rec.hir_bytes = Some(report.len());
                rec.hir_sha256 = Some(sha256_bytes_hex(report.as_bytes()));
                rec.emit(started, EXIT_OK)
            } else {
                rec.ok = false;
                rec.verdict = Some("diagnostics".to_string());
                rec.diagnostics.push(parse_aac_error_line(&report));
                rec.emit(started, EXIT_DIAGNOSTICS)
            }
        }
        AaceCliCommand::Run => {
            let Some(proj_dir) = opts.project_dir.as_deref() else {
                rec.error = Some(ErrorRecord {
                    code: "aace.cli/missing-project".to_string(),
                    message: "`run` requires `--project <dir>`".to_string(),
                });
                return rec.emit(started, EXIT_REJECTED);
            };
            let proj = match discover_project_at_files(proj_dir, &opts.entry) {
                Ok(p) => p,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_REJECTED);
                }
            };
            let report_path = work.join("run-compile.txt");
            let abc_path = work.join("s.abc");
            let (report, l1_summary, l2_summary) = match run_aac_compile_l2(
                &sdk,
                &cache_ns,
                &work,
                &opts,
                proj_dir,
                &opts.package,
                &proj.inventory,
                &report_path,
                &abc_path,
                &mut rec.aace_invocations,
            ) {
                Ok(r) => r,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            rec.l1_parse_cache = l1_summary;
            rec.l2_query_cache = l2_summary;
            if report.trim_start().starts_with("ERROR ") {
                rec.ok = false;
                rec.verdict = Some("diagnostics".to_string());
                rec.diagnostics.push(parse_aac_error_line(&report));
                return rec.emit(started, EXIT_DIAGNOSTICS);
            }
            let abc_bytes = match fs::read(&abc_path) {
                Ok(b) => b,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.aac/missing-abc".to_string(),
                        message: format!("expected ABC at {}: {e}", abc_path.display()),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            rec.abc_bytes = Some(abc_bytes.len());
            rec.abc_sha256 = Some(sha256_bytes_hex(&abc_bytes));
            if opts.emit_abc_only {
                if let Some(ref out_p) = opts.out_file {
                    if let Some(parent) = out_p.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Err(e) = fs::write(out_p, &abc_bytes) {
                        rec.error = Some(ErrorRecord {
                            code: "aace.aac/write-abc".to_string(),
                            message: e.to_string(),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                }
                rec.ok = true;
                rec.verdict = Some("ok".to_string());
                return rec.emit(started, EXIT_OK);
            }

            rec.aace_invocations += 1;
            let aav_out = match offline_tool(&sdk.aav_path)
                .arg(auto_path(&abc_path))
                .arg("-")
                .arg(opts.fuel.to_string())
                .output()
            {
                Ok(o) => o,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.aav/spawn".to_string(),
                        message: format!("spawn SDK aav: {e}"),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            let stdout = String::from_utf8_lossy(&aav_out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&aav_out.stderr).to_string();
            let mut kv = BTreeMap::<String, String>::new();
            for line in stdout.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    kv.insert(k.to_string(), v.to_string());
                }
            }
            for leak_key in ["live", "bytes", "invalid", "arena_live", "arena_invalid"] {
                let prefix = format!("MN-COLL {leak_key}=");
                if let Some(val) = stderr.lines().find_map(|l| l.strip_prefix(&prefix)) {
                    if val.trim() != "0" {
                        rec.error = Some(ErrorRecord {
                            code: "aace.aav/runtime-leak".to_string(),
                            message: format!("aav runtime leak {leak_key}={val}"),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                }
            }
            let status = kv.get("STATUS").cloned().unwrap_or_default();
            let result = kv.get("RESULT").cloned().unwrap_or_default();
            let steps = kv
                .get("STEPS")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let live = kv.get("LIVE_ALLOCS").and_then(|v| v.parse::<u64>().ok());
            rec.aav_status = Some(status.clone());
            rec.aav_result = Some(result);
            rec.aav_steps = Some(steps);
            rec.aav_live_allocs = live;
            if aav_out.status.success()
                && status == "OK"
                && live == Some(0)
                && steps > 0
                && rec.aav_result.as_deref() != Some("")
            {
                rec.ok = true;
                rec.verdict = Some("ok".to_string());
                rec.emit(started, EXIT_OK)
            } else {
                rec.ok = false;
                rec.error = Some(ErrorRecord {
                    code: "aace.aav/exec-failed".to_string(),
                    message: format!(
                        "aav exit={:?} status={status} code={}",
                        aav_out.status.code(),
                        kv.get("CODE").cloned().unwrap_or_default()
                    ),
                });
                rec.emit(started, EXIT_FAILED)
            }
        }
        AaceCliCommand::Build => {
            let Some(proj_dir) = opts.project_dir.as_deref() else {
                rec.error = Some(ErrorRecord {
                    code: "aace.cli/missing-project".to_string(),
                    message: "`build` requires `--project <dir>`".to_string(),
                });
                return rec.emit(started, EXIT_REJECTED);
            };
            let out_bin = opts.out_file.clone().unwrap_or_else(|| {
                work.join(if cfg!(windows) {
                    "aace-app.exe"
                } else {
                    "aace-app.elf"
                })
            });
            let proj = match discover_project_at_files(proj_dir, &opts.entry) {
                Ok(p) => p,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_REJECTED);
                }
            };
            let report_path = work.join("build-compile.txt");
            let abc_path = work.join("s.abc");
            let (report, l1_summary, l2_summary) = match run_aac_compile_l2(
                &sdk,
                &cache_ns,
                &work,
                &opts,
                proj_dir,
                &opts.package,
                &proj.inventory,
                &report_path,
                &abc_path,
                &mut rec.aace_invocations,
            ) {
                Ok(r) => r,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            rec.l1_parse_cache = l1_summary;
            rec.l2_query_cache = l2_summary;
            if report.trim_start().starts_with("ERROR ") {
                rec.ok = false;
                rec.verdict = Some("diagnostics".to_string());
                rec.diagnostics.push(parse_aac_error_line(&report));
                return rec.emit(started, EXIT_DIAGNOSTICS);
            }
            let abc_bytes = match fs::read(&abc_path) {
                Ok(b) => b,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.aac/missing-abc".to_string(),
                        message: e.to_string(),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            rec.abc_bytes = Some(abc_bytes.len());
            rec.abc_sha256 = Some(sha256_bytes_hex(&abc_bytes));
            if opts.emit_abc_only {
                if let Some(ref out_p) = opts.out_file {
                    if let Some(parent) = out_p.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Err(e) = fs::write(out_p, &abc_bytes) {
                        rec.error = Some(ErrorRecord {
                            code: "aace.aac/write-abc".to_string(),
                            message: e.to_string(),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                }
                rec.ok = true;
                rec.verdict = Some("ok".to_string());
                return rec.emit(started, EXIT_OK);
            }

            let (units, wrapper, wrapper_symbol, runtime_kind, exp_summary) =
                match invoke_sdk_bridge(
                    &sdk,
                    &abc_bytes,
                    &opts.package,
                    &mut rec.aace_invocations,
                    &work,
                    opts.experimental_codegen.as_ref(),
                ) {
                    Ok(v) => v,
                    Err(e) => {
                        rec.error = Some(ErrorRecord {
                            code: e.code,
                            message: e.message,
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                };
            rec.experimental_codegen = exp_summary;
            let lld = match locate_lld(opts.linker.as_deref()) {
                Ok(l) => l,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            let stage_dir = work.join("link-objs");
            let _ = fs::create_dir_all(&stage_dir);
            if let Err(e) = link_native(
                &lld,
                &stage_dir,
                &units,
                &wrapper,
                &wrapper_symbol,
                &runtime_kind,
                &sdk,
                &out_bin,
            ) {
                rec.error = Some(ErrorRecord {
                    code: e.code,
                    message: e.message,
                });
                return rec.emit(started, EXIT_FAILED);
            }
            let image = match fs::read(&out_bin) {
                Ok(b) => b,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.link/io".to_string(),
                        message: e.to_string(),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            let verified = if cfg!(windows) {
                verify_pe_x64_bytes(&image, "output.exe")
            } else {
                verify_elf64_aarch64_bytes(&image, true, "output.elf")
            };
            if let Err(e) = verified {
                rec.error = Some(ErrorRecord {
                    code: e.code,
                    message: e.message,
                });
                return rec.emit(started, EXIT_FAILED);
            }
            if cfg!(windows) {
                rec.pe_path = Some(out_bin.display().to_string());
                rec.pe_bytes = Some(image.len() as u64);
                rec.pe_sha256 = Some(sha256_bytes_hex(&image));
                rec.pe_x86_64 = Some(true);
            } else {
                rec.elf_path = Some(out_bin.display().to_string());
                rec.elf_bytes = Some(image.len() as u64);
                rec.elf_sha256 = Some(sha256_bytes_hex(&image));
                rec.elf_static_aarch64 = Some(true);
            }

            if opts.verify_run {
                match offline_tool(&out_bin).output() {
                    Ok(ro) => {
                        rec.verify_run_exit_code = ro.status.code();
                        let out_s = String::from_utf8_lossy(&ro.stdout).trim().to_string();
                        let err_s = String::from_utf8_lossy(&ro.stderr).trim().to_string();
                        let combined = if !out_s.is_empty() { out_s } else { err_s };
                        // Parse authenticated MN-LANG / MN-RESULT value or fall back to exit code
                        let mut parsed_val = ro.status.code().map(i64::from);
                        for line in combined.lines() {
                            if let Some(rest) = line.strip_prefix("MN-RESULT ") {
                                if let Some(val_tok) = rest.split_whitespace().last() {
                                    if let Ok(v) = val_tok.parse::<i64>() {
                                        parsed_val = Some(v);
                                    }
                                }
                            } else if let Some(rest) = line.strip_prefix("RESULT=") {
                                if let Ok(v) = rest.trim().parse::<i64>() {
                                    parsed_val = Some(v);
                                }
                            } else if let Some(rest) = line.strip_prefix("value:") {
                                if let Ok(v) = rest.trim().parse::<i64>() {
                                    parsed_val = Some(v);
                                }
                            }
                        }
                        if !combined.is_empty() {
                            rec.verify_run_stdout = Some(combined);
                        }
                        rec.verify_run_result = parsed_val;
                        if ro.status.code().is_none() {
                            rec.error = Some(ErrorRecord {
                                code: "aace.build/verify-run-signal".to_string(),
                                message: format!("built ELF terminated by signal: {}", ro.status),
                            });
                            return rec.emit(started, EXIT_FAILED);
                        }
                    }
                    Err(e) => {
                        rec.error = Some(ErrorRecord {
                            code: "aace.build/exec-failed".to_string(),
                            message: format!("execute built ELF {}: {e}", out_bin.display()),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                }
            }
            rec.ok = true;
            rec.verdict = Some("built".to_string());
            rec.emit(started, EXIT_OK)
        }
        AaceCliCommand::EmitRust => {
            let Some(proj_dir) = opts.project_dir.as_deref() else {
                rec.error = Some(ErrorRecord {
                    code: "aace.cli/missing-project".to_string(),
                    message: "`emit-rust` requires `--project <dir>`".to_string(),
                });
                return rec.emit(started, EXIT_REJECTED);
            };
            let out_dir = opts
                .out_dir
                .clone()
                .unwrap_or_else(|| work.join("rust-project"));
            let proj = match discover_project_at_files(proj_dir, &opts.entry) {
                Ok(p) => p,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_REJECTED);
                }
            };
            let report_path = work.join("emit-rust-verify.hir");
            rec.aace_invocations += 1;
            let report = match run_aac_compile(
                &sdk,
                proj_dir,
                &opts.package,
                &proj.inventory,
                "verify",
                &report_path,
                None,
            ) {
                Ok(r) => r,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            if report.trim_start().starts_with("ERROR ") {
                rec.ok = false;
                rec.verdict = Some("diagnostics".to_string());
                rec.diagnostics.push(parse_aac_error_line(&report));
                return rec.emit(started, EXIT_DIAGNOSTICS);
            }
            let aa2r_hir = match project_aac_verified_hir_to_aa2r(&report, &opts.package) {
                Ok(h) => h,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: e.code,
                        message: e.message,
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            let hir_file = work.join("project.aa2r.hir");
            if let Err(e) = fs::write(&hir_file, &aa2r_hir) {
                rec.error = Some(ErrorRecord {
                    code: "aace.aa2r/io".to_string(),
                    message: e.to_string(),
                });
                return rec.emit(started, EXIT_FAILED);
            }
            rec.hir_bytes = Some(aa2r_hir.len());
            rec.hir_sha256 = Some(sha256_bytes_hex(aa2r_hir.as_bytes()));
            let _ = fs::create_dir_all(&out_dir);

            rec.aace_invocations += 1;
            let aa2r_out = match offline_tool(&sdk.aa2r_path)
                .arg("emit")
                .arg(auto_path(&hir_file))
                .arg(auto_path(&out_dir))
                .output()
            {
                Ok(o) => o,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.aa2r/spawn".to_string(),
                        message: format!("spawn SDK aa2r: {e}"),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            let aa2r_stdout = String::from_utf8_lossy(&aa2r_out.stdout).trim().to_string();
            let aa2r_stderr = String::from_utf8_lossy(&aa2r_out.stderr).trim().to_string();
            if !aa2r_out.status.success() || !aa2r_stdout.starts_with("OK ") {
                rec.error = Some(ErrorRecord {
                    code: "aace.aa2r/emit-failed".to_string(),
                    message: format!(
                        "aa2r exit={:?} stdout={aa2r_stdout} stderr={aa2r_stderr}",
                        aa2r_out.status.code()
                    ),
                });
                return rec.emit(started, EXIT_FAILED);
            }
            rec.aa2r_status = Some(aa2r_stdout);
            rec.out_dir = Some(out_dir.display().to_string());

            let mut rust_files = Vec::new();
            for rel in ["Cargo.toml", "src/main.rs"] {
                if out_dir.join(rel).is_file() {
                    rust_files.push(rel.to_string());
                }
            }
            if let Ok(rd) = fs::read_dir(out_dir.join("src")) {
                for item in rd.flatten() {
                    let name = item.file_name().to_string_lossy().into_owned();
                    let rel = format!("src/{name}");
                    if name.ends_with(".rs") && !rust_files.contains(&rel) {
                        rust_files.push(rel);
                    }
                }
            }
            rust_files.sort();
            rec.rust_files = Some(rust_files);

            if opts.cargo_build_and_run {
                let build_out = match Command::new("cargo")
                    .current_dir(&out_dir)
                    .env("CARGO_NET_OFFLINE", "true")
                    .env("CARGO_TARGET_DIR", out_dir.join("target"))
                    .env("RUSTC_WRAPPER", "")
                    .args(["build", "--offline"])
                    .output()
                {
                    Ok(o) => o,
                    Err(e) => {
                        rec.error = Some(ErrorRecord {
                            code: "aace.aa2r/cargo-spawn".to_string(),
                            message: e.to_string(),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                };
                if !build_out.status.success() {
                    rec.cargo_build_ok = Some(false);
                    rec.error = Some(ErrorRecord {
                        code: "aace.aa2r/cargo-build-failed".to_string(),
                        message: String::from_utf8_lossy(&build_out.stderr)
                            .trim()
                            .to_string(),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
                rec.cargo_build_ok = Some(true);
                // Locate built binary inside target/debug/
                let bin_name = format!("auto_{}{}", opts.package, env::consts::EXE_SUFFIX);
                let mut bin_path = out_dir.join("target/debug").join(&bin_name);
                if !bin_path.is_file() {
                    // Fallback: read package name from Cargo.toml
                    if let Ok(toml) = fs::read_to_string(out_dir.join("Cargo.toml")) {
                        if let Some(pkg_line) = toml.lines().find(|l| l.starts_with("name = \"")) {
                            let pname = pkg_line
                                .trim_start_matches("name = \"")
                                .trim_end_matches('"');
                            let cand = out_dir
                                .join("target/debug")
                                .join(format!("{pname}{}", env::consts::EXE_SUFFIX));
                            if cand.is_file() {
                                bin_path = cand;
                            }
                        }
                    }
                }
                match offline_tool(&bin_path).output() {
                    Ok(ro) => {
                        rec.run_exit_code = ro.status.code();
                        rec.run_stdout =
                            Some(String::from_utf8_lossy(&ro.stdout).trim().to_string());
                    }
                    Err(e) => {
                        rec.error = Some(ErrorRecord {
                            code: "aace.aa2r/run-failed".to_string(),
                            message: format!("run {}: {e}", bin_path.display()),
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                }
            }

            rec.ok = true;
            rec.verdict = Some("emitted".to_string());
            rec.emit(started, EXIT_OK)
        }
        AaceCliCommand::GenFrontend => {
            let out_dir = opts
                .out_dir
                .clone()
                .unwrap_or_else(|| work.join("generated-frontend"));
            let grammar_path = match opts.grammar.clone() {
                Some(g) => g,
                None => sdk.sdk_root.join("grammars/auto-source.at"),
            };
            let grammar_src = match fs::read_to_string(&grammar_path) {
                Ok(s) => s,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.gen-frontend/missing-grammar".to_string(),
                        message: format!("read grammar {}: {e}", grammar_path.display()),
                    });
                    return rec.emit(started, EXIT_REJECTED);
                }
            };
            let mut req_text = format!("PROFILE:{}\n---GRAMMAR---\n{}", opts.profile, grammar_src);
            if let Some(ov_path) = opts.overlay.as_deref() {
                let ov_src = match fs::read_to_string(ov_path) {
                    Ok(s) => s,
                    Err(e) => {
                        rec.error = Some(ErrorRecord {
                            code: "aace.gen-frontend/missing-overlay".to_string(),
                            message: format!("read overlay {}: {e}", ov_path.display()),
                        });
                        return rec.emit(started, EXIT_REJECTED);
                    }
                };
                if !req_text.ends_with('\n') {
                    req_text.push('\n');
                }
                req_text.push_str("---OVERLAY---\n");
                req_text.push_str(&ov_src);
            }
            let req_file = work.join("apa-req.txt");
            let resp_file = work.join("apa-resp.txt");
            if let Err(e) = fs::write(&req_file, &req_text) {
                rec.error = Some(ErrorRecord {
                    code: "aace.gen-frontend/io".to_string(),
                    message: e.to_string(),
                });
                return rec.emit(started, EXIT_FAILED);
            }
            rec.aace_invocations += 1;
            let mut generator = offline_tool(&sdk.auto_parser_auto_path);
            // Recovered Windows generators take positional paths. The native
            // generator reads APA_* instead. Supply the same files through
            // both interfaces on Windows, with exactly one tool invocation.
            if cfg!(windows) {
                generator.arg("emit").arg(&req_file).arg(&resp_file);
            }
            let apa_out = match generator
                .env("APA_MODE", "emit")
                .env("APA_INPUT", auto_path(&req_file))
                .env("APA_OUTPUT", auto_path(&resp_file))
                .output()
            {
                Ok(o) => o,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.gen-frontend/spawn".to_string(),
                        message: format!("spawn auto-parser-auto: {e}"),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            if !apa_out.status.success() {
                rec.error = Some(ErrorRecord {
                    code: "aace.gen-frontend/failed".to_string(),
                    message: format!(
                        "auto-parser-auto exit={:?}: {}",
                        apa_out.status.code(),
                        String::from_utf8_lossy(&apa_out.stderr).trim()
                    ),
                });
                return rec.emit(started, EXIT_FAILED);
            }
            let resp_text = match fs::read_to_string(&resp_file) {
                Ok(s) => s,
                Err(e) => {
                    rec.error = Some(ErrorRecord {
                        code: "aace.gen-frontend/io".to_string(),
                        message: format!("read apa response: {e}"),
                    });
                    return rec.emit(started, EXIT_FAILED);
                }
            };
            if let Err(e) = fs::create_dir_all(&out_dir) {
                rec.error = Some(ErrorRecord {
                    code: "aace.gen-frontend/io".to_string(),
                    message: e.to_string(),
                });
                return rec.emit(started, EXIT_FAILED);
            }

            // Parse `=== MODULE <name> ===` sections
            let mut modules_written: BTreeMap<String, String> = BTreeMap::new();
            let mut cur_name: Option<String> = None;
            let mut cur_buf = String::new();
            let flush_mod = |name_opt: &mut Option<String>,
                             buf: &mut String,
                             out_dir: &Path,
                             map: &mut BTreeMap<String, String>|
             -> Result<(), AaceCliError> {
                if let Some(mname) = name_opt.take() {
                    let target = out_dir.join(&mname);
                    fs::write(&target, buf.as_bytes()).map_err(|e| {
                        AaceCliError::new("aace.gen-frontend/io", format!("write {mname}: {e}"))
                    })?;
                    let (sha, _) = sha256_file_hex(&target)?;
                    map.insert(mname, sha);
                    buf.clear();
                }
                Ok(())
            };
            for line in resp_text.split_inclusive('\n') {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("=== MODULE ") {
                    if let Some(mname) = rest.strip_suffix(" ===") {
                        if let Err(e) =
                            flush_mod(&mut cur_name, &mut cur_buf, &out_dir, &mut modules_written)
                        {
                            rec.error = Some(ErrorRecord {
                                code: e.code,
                                message: e.message,
                            });
                            return rec.emit(started, EXIT_FAILED);
                        }
                        cur_name = Some(mname.trim().to_string());
                        continue;
                    }
                }
                if trimmed.starts_with("=== END MODULE ") && trimmed.ends_with(" ===") {
                    if let Err(e) =
                        flush_mod(&mut cur_name, &mut cur_buf, &out_dir, &mut modules_written)
                    {
                        rec.error = Some(ErrorRecord {
                            code: e.code,
                            message: e.message,
                        });
                        return rec.emit(started, EXIT_FAILED);
                    }
                    continue;
                }
                if cur_name.is_some() {
                    cur_buf.push_str(line);
                }
            }
            if let Err(e) = flush_mod(&mut cur_name, &mut cur_buf, &out_dir, &mut modules_written) {
                rec.error = Some(ErrorRecord {
                    code: e.code,
                    message: e.message,
                });
                return rec.emit(started, EXIT_FAILED);
            }

            if modules_written.len() != 5 {
                rec.error = Some(ErrorRecord {
                    code: "aace.gen-frontend/incomplete".to_string(),
                    message: format!(
                        "expected 5 generated frontend modules, got {} (raw prefix: {:?})",
                        modules_written.len(),
                        &resp_text[..resp_text.len().min(120)]
                    ),
                });
                return rec.emit(started, EXIT_FAILED);
            }

            let mut agg = String::new();
            for (k, v) in &modules_written {
                agg.push_str(&format!("{k}\t{v}\n"));
            }
            rec.profile = Some(opts.profile);
            rec.out_dir = Some(out_dir.display().to_string());
            rec.modules = Some(modules_written);
            rec.combined_sha256 = Some(sha256_bytes_hex(agg.as_bytes()));
            rec.ok = true;
            rec.verdict = Some("generated".to_string());
            rec.emit(started, EXIT_OK)
        }
    }
}

fn main() {
    let started = Instant::now();
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let env_impl = env::var(ACE_IMPL_ENV).ok();

    let (selection, rest) = match parse_ace_impl_with_env(&raw_args, env_impl.as_deref()) {
        Ok(v) => v,
        Err(e) => {
            let mut rec = CliReceipt::base(None, None, None, started);
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            std::process::exit(rec.emit(started, EXIT_REJECTED));
        }
    };

    let mut opts = CliOpts {
        sdk_root: None,
        cache_dir: None,
        race_cache_dir: None,
        project_dir: None,
        package: "app".to_string(),
        entry: "main.at".to_string(),
        fuel: 1_000_000,
        out_file: None,
        out_dir: None,
        linker: None,
        verify_run: false,
        cargo_build_and_run: false,
        profile: "aac".to_string(),
        grammar: None,
        overlay: None,
        experimental_codegen: None,
        request_json: None,
        cte_cache_dir: None,
        no_cache: false,
        parse_cache_forbid_parse: false,
        l2_forbid_solve: false,
        emit_abc_only: false,
        parse_jobs: 1,
        gc_high_bytes: None,
        gc_low_bytes: None,
        session_parallel_threads: None,
    };

    let mut exp_opt: Option<String> = None;
    let mut exp_regalloc: Option<String> = None;
    let mut exp_witness_out: Option<PathBuf> = None;
    let mut exp_fault_inject: Option<String> = None;
    let mut exp_fn_cache_dir: Option<PathBuf> = None;
    let mut exp_fn_cache_forbid_emit = false;
    let mut exp_parallel_threads: Option<usize> = None;

    let mut command_str: Option<String> = None;
    let mut i = 0usize;
    while i < rest.len() {
        let arg = rest[i].as_str();
        match arg {
            "--sdk-root" => {
                opts.sdk_root = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--cache-dir" => {
                opts.cache_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--race-cache-dir" => {
                opts.race_cache_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--project" => {
                opts.project_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--package" => {
                if let Some(v) = rest.get(i + 1) {
                    opts.package = v.clone();
                }
                i += 2;
            }
            "--entry" => {
                if let Some(v) = rest.get(i + 1) {
                    opts.entry = v.clone();
                }
                i += 2;
            }
            "--fuel" => {
                if let Some(v) = rest.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    opts.fuel = v;
                }
                i += 2;
            }
            "--out" => {
                opts.out_file = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--out-dir" => {
                opts.out_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--linker" => {
                opts.linker = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--verify-run" => {
                opts.verify_run = true;
                i += 1;
            }
            "--cargo-build-and-run" => {
                opts.cargo_build_and_run = true;
                i += 1;
            }
            "--profile" => {
                if let Some(v) = rest.get(i + 1) {
                    opts.profile = v.clone();
                }
                i += 2;
            }
            "--grammar" => {
                opts.grammar = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--overlay" => {
                opts.overlay = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--experimental-codegen-opt" => {
                exp_opt = rest.get(i + 1).cloned();
                i += 2;
            }
            "--experimental-codegen-regalloc" => {
                exp_regalloc = rest.get(i + 1).cloned();
                i += 2;
            }
            "--experimental-witness-out" => {
                exp_witness_out = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--experimental-fault-inject" => {
                exp_fault_inject = rest.get(i + 1).cloned();
                i += 2;
            }
            "--experimental-fn-cache" => {
                exp_fn_cache_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--experimental-fn-cache-forbid-emit" => {
                exp_fn_cache_forbid_emit = true;
                i += 1;
            }
            "--experimental-parallel-threads" => {
                exp_parallel_threads = rest.get(i + 1).and_then(|s| s.parse::<usize>().ok());
                if exp_parallel_threads.is_none() {
                    let mut rec = CliReceipt::base(
                        Some(selection.choice),
                        Some(selection.origin),
                        command_str,
                        started,
                    );
                    rec.error = Some(ErrorRecord {
                        code: "aace.experiment/invalid-parallel-threads".to_string(),
                        message: "expected integer for --experimental-parallel-threads".to_string(),
                    });
                    std::process::exit(rec.emit(started, EXIT_REJECTED));
                }
                i += 2;
            }
            "--request-json" => {
                opts.request_json = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--cte-cache-dir" => {
                opts.cte_cache_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--no-cache" => {
                opts.no_cache = true;
                i += 1;
            }
            "--parse-cache-forbid-parse" => {
                opts.parse_cache_forbid_parse = true;
                i += 1;
            }
            "--l2-forbid-solve" => {
                opts.l2_forbid_solve = true;
                i += 1;
            }
            "--emit-abc-only" => {
                opts.emit_abc_only = true;
                i += 1;
            }
            "--parse-jobs" => {
                let parsed = rest.get(i + 1).and_then(|s| s.parse::<usize>().ok());
                if !parsed.is_some_and(|n| (1..=8).contains(&n)) {
                    let mut rec = CliReceipt::base(
                        Some(selection.choice),
                        Some(selection.origin),
                        command_str,
                        started,
                    );
                    rec.error = Some(ErrorRecord {
                        code: "aace.cli/invalid-parse-jobs".to_string(),
                        message: "expected integer in 1..=8 for --parse-jobs".to_string(),
                    });
                    std::process::exit(rec.emit(started, EXIT_REJECTED));
                }
                opts.parse_jobs = parsed.unwrap();
                i += 2;
            }
            "--gc-high-bytes" => {
                opts.gc_high_bytes = rest.get(i + 1).and_then(|s| s.parse::<u64>().ok());
                i += 2;
            }
            "--gc-low-bytes" => {
                opts.gc_low_bytes = rest.get(i + 1).and_then(|s| s.parse::<u64>().ok());
                i += 2;
            }
            "--parallel-threads" => {
                opts.session_parallel_threads =
                    rest.get(i + 1).and_then(|s| s.parse::<usize>().ok());
                i += 2;
            }
            other if !other.starts_with("--") && command_str.is_none() => {
                command_str = Some(other.to_string());
                i += 1;
            }
            other => {
                let mut rec = CliReceipt::base(
                    Some(selection.choice),
                    Some(selection.origin),
                    command_str,
                    started,
                );
                rec.error = Some(ErrorRecord {
                    code: "aace.cli/unknown-arg".to_string(),
                    message: format!("unknown argument `{other}`"),
                });
                std::process::exit(rec.emit(started, EXIT_REJECTED));
            }
        }
    }

    let Some(cmd_raw) = command_str else {
        let mut rec = CliReceipt::base(
            Some(selection.choice),
            Some(selection.origin),
            None,
            started,
        );
        rec.error = Some(ErrorRecord {
            code: "aace.cli/missing-command".to_string(),
            message: "expected subcommand: `check`, `run`, `build`, `emit-rust`, or `gen-frontend`"
                .to_string(),
        });
        std::process::exit(rec.emit(started, EXIT_REJECTED));
    };

    if cmd_raw == "session" {
        if selection.choice != AceImplChoice::Auto {
            let mut rec = CliReceipt::base(
                Some(selection.choice),
                Some(selection.origin),
                Some(cmd_raw),
                started,
            );
            rec.sdk_probed = false;
            rec.aace_invocations = 0;
            rec.error = Some(ErrorRecord {
                code: "race.cli/unsupported-subcommand".to_string(),
                message: "`session` requires explicit `--ace-impl=auto`".to_string(),
            });
            std::process::exit(rec.emit(started, EXIT_REJECTED));
        }
        for path in [
            &mut opts.sdk_root,
            &mut opts.cache_dir,
            &mut opts.race_cache_dir,
            &mut opts.linker,
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(full) = std::path::absolute(&*path) {
                *path = full;
            }
        }
        std::process::exit(run_aace_resident_session(selection.origin, opts, started));
    }

    if cmd_raw == "cte-query" {
        if selection.choice != AceImplChoice::Auto {
            let mut rec = CliReceipt::base(
                Some(selection.choice),
                Some(selection.origin),
                Some(cmd_raw),
                started,
            );
            rec.sdk_probed = false;
            rec.aace_invocations = 0;
            rec.error = Some(ErrorRecord {
                code: "race.cli/unsupported-subcommand".to_string(),
                message: "internal `cte-query` requires explicit `--ace-impl=auto`".to_string(),
            });
            std::process::exit(rec.emit(started, EXIT_REJECTED));
        }
        for path in [
            &mut opts.sdk_root,
            &mut opts.cache_dir,
            &mut opts.race_cache_dir,
            &mut opts.project_dir,
            &mut opts.request_json,
            &mut opts.cte_cache_dir,
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(full) = std::path::absolute(&*path) {
                *path = full;
            }
        }
        std::process::exit(run_aace_cte_query(selection.origin, opts, started));
    }

    let cmd = match AaceCliCommand::parse(&cmd_raw) {
        Ok(c) => c,
        Err(e) => {
            let mut rec = CliReceipt::base(
                Some(selection.choice),
                Some(selection.origin),
                Some(cmd_raw),
                started,
            );
            rec.error = Some(ErrorRecord {
                code: e.code,
                message: e.message,
            });
            std::process::exit(rec.emit(started, EXIT_REJECTED));
        }
    };

    let any_exp = exp_opt.is_some()
        || exp_regalloc.is_some()
        || exp_witness_out.is_some()
        || exp_fault_inject.is_some()
        || exp_fn_cache_dir.is_some()
        || exp_fn_cache_forbid_emit
        || exp_parallel_threads.is_some();
    if any_exp {
        let reject_exp = |code: &str, message: String| -> ! {
            let mut rec = CliReceipt::base(
                Some(selection.choice),
                Some(selection.origin),
                Some(cmd.as_str().to_string()),
                started,
            );
            rec.error = Some(ErrorRecord {
                code: code.to_string(),
                message,
            });
            std::process::exit(rec.emit(started, EXIT_REJECTED));
        };
        if selection.choice != AceImplChoice::Auto || cmd != AaceCliCommand::Build {
            reject_exp(
                "aace.experiment/unsupported-command",
                "experimental codegen flags are restricted to `--ace-impl=auto build`".to_string(),
            );
        }
        let (Some(opt_s), Some(reg_s)) = (exp_opt, exp_regalloc) else {
            reject_exp(
                "aace.experiment/missing-option",
                "experimental codegen requires both `--experimental-codegen-opt` and `--experimental-codegen-regalloc`".to_string(),
            );
        };
        if !matches!(opt_s.as_str(), "none" | "speed") {
            reject_exp(
                "aace.experiment/invalid-opt",
                format!("`{opt_s}` is not in allowlist {{none, speed}}"),
            );
        }
        if !matches!(reg_s.as_str(), "backtracking" | "single_pass") {
            reject_exp(
                "aace.experiment/invalid-regalloc",
                format!("`{reg_s}` is not in allowlist {{backtracking, single_pass}}"),
            );
        }
        let fault = match exp_fault_inject {
            None => None,
            Some(spec) => {
                let Some((kind_s, idx_s)) = spec.split_once(':') else {
                    reject_exp(
                        "aace.experiment/invalid-fault",
                        format!("expected `<opt_level|regalloc_algorithm>:<index>`, got `{spec}`"),
                    );
                };
                if !matches!(kind_s, "opt_level" | "regalloc_algorithm") {
                    reject_exp(
                        "aace.experiment/invalid-fault",
                        format!("unknown fault kind `{kind_s}`"),
                    );
                }
                let Ok(idx) = idx_s.parse::<usize>() else {
                    reject_exp(
                        "aace.experiment/invalid-fault",
                        format!("invalid fault index `{idx_s}`"),
                    );
                };
                Some((kind_s.to_string(), idx))
            }
        };
        if let Some(ref p) = exp_witness_out {
            if !p.is_absolute() {
                reject_exp(
                    "aace.experiment/relative-witness",
                    "witness output path must be absolute".to_string(),
                );
            }
        }
        if let Some(ref p) = exp_fn_cache_dir {
            if !p.is_absolute() {
                reject_exp(
                    "aace.experiment/relative-fn-cache",
                    "fn-cache directory path must be absolute".to_string(),
                );
            }
        } else if exp_fn_cache_forbid_emit {
            reject_exp(
                "aace.experiment/missing-fn-cache",
                "--experimental-fn-cache-forbid-emit requires --experimental-fn-cache".to_string(),
            );
        }
        if let Some(t) = exp_parallel_threads {
            if !matches!(t, 1 | 2 | 4) {
                reject_exp(
                    "aace.experiment/invalid-parallel-threads",
                    format!("`{t}` is not in allowlist {{1, 2, 4}}"),
                );
            }
        }
        opts.experimental_codegen = Some(ExperimentalCodegenCli {
            opt_level: opt_s,
            regalloc_algorithm: reg_s,
            witness_out: exp_witness_out,
            fault_inject: fault,
            fn_cache_dir: exp_fn_cache_dir,
            fn_cache_forbid_emit: exp_fn_cache_forbid_emit,
            parallel_threads: exp_parallel_threads,
        });
    }

    // Tool processes use independent working directories. Resolve supplied paths
    // lexically so changing cwd never changes the meaning or follows a link.
    if selection.choice == AceImplChoice::Auto {
        for path in [
            &mut opts.sdk_root,
            &mut opts.cache_dir,
            &mut opts.race_cache_dir,
            &mut opts.project_dir,
            &mut opts.out_dir,
            &mut opts.out_file,
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(full) = std::path::absolute(&*path) {
                *path = full;
            }
        }
    }
    let code = match selection.choice {
        AceImplChoice::Rust => run_race_default(
            selection.origin,
            cmd,
            opts.project_dir.as_deref(),
            &opts.package,
            &opts.entry,
            started,
        ),
        AceImplChoice::Auto => run_aace_clean(selection.origin, cmd, opts, started),
    };
    std::process::exit(code);
}

#[cfg(test)]
mod record_capability_tests {
    use super::*;

    // These unit tests start after manifest validation. No tool is installed,
    // so a missed local rejection produces a distinct spawn error.
    fn sdk_without_tools(root: &Path) -> ValidatedAaceSdk {
        let tool = serde_json::json!({"rel_path": "bin/missing", "sha256": "", "size_bytes": 0});
        let collections = "lib/runtime-dev/libace_collections_runtime.a";
        let manifest = serde_json::from_value(serde_json::json!({
            "schema": "m8.aace-sdk/1", "sdk_version": "test", "sdk_digest": "",
            "target_triple": AACE_HOST_TARGET, "frontend_mode": "generated-auto-av",
            "frontend_profile": "aac", "frontend_digest": "", "stdlib_digest": "",
            "handwritten_syntax_files": 0, "race_crates_count": 0, "default_product_impl": "RACE",
            "tools": {"aac": tool, "aav": tool, "aa2r": tool,
                      "ace_aac_bridge": tool, "auto_parser_auto": tool},
            "frontend_files": [], "stdlib_files": [],
            "runtime_archives": [{"rel_path": collections, "sha256": "", "size_bytes": 0}],
            "cache_isolation": {"ace_impl": "auto", "shared_with_race": false,
                                "aace_cache_namespace_prefix": "auto", "race_cache_namespace": "rust"}
        })).unwrap();
        let missing = root.join("bin/missing");
        ValidatedAaceSdk {
            sdk_root: root.to_owned(),
            manifest,
            aac_path: missing.clone(),
            bridge_path: missing.clone(),
            aav_path: missing.clone(),
            aa2r_path: missing.clone(),
            auto_parser_auto_path: missing,
            collections_runtime_path: root.join(collections),
        }
    }

    fn header(version: u16, profile: u16, names: &[&str]) -> Vec<u8> {
        let mut bytes = b"AVAD".to_vec();
        bytes.extend(version.to_le_bytes());
        bytes.extend(profile.to_le_bytes());
        bytes.resize(32, 0);
        bytes.extend((names.len() as u16).to_le_bytes());
        for name in names {
            bytes.extend((name.len() as u16).to_le_bytes());
            bytes.extend(name.as_bytes());
        }
        bytes
    }

    #[test]
    fn native_record_declarations_come_only_from_the_table() {
        let text = "ac.runtime.text.v1";
        let aggregate = "av.aggregates/1";
        for (version, profile, name) in [(2, 3, text), (3, 4, aggregate)] {
            let mut abc = header(version, profile, &[name]);
            assert_eq!(record_capabilities(&abc).unwrap(), [name]);
            for end in 0..abc.len() {
                assert!(record_capabilities(&abc[..end]).is_err(), "length {end}");
            }
            abc = header(version, profile, &[]);
            abc.extend(name.as_bytes());
            assert!(record_capabilities(&abc).unwrap().is_empty());
        }
    }

    #[test]
    fn native_record_declarations_do_not_grant_host_effects() {
        for caps in [
            ["ac.runtime.text.v1", "foreign.scalar"],
            ["console.stdout", "av.aggregates/1"],
            ["av.aggregates/1", "av.aggregates/1"],
        ] {
            assert!(record_capabilities(&header(3, 4, &caps)).is_err());
        }
        // Other ABC families keep their own routing and admission.
        assert!(record_capabilities(&header(5, 6, &["av.aggregates/1"]))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn bridge_count_stays_at_one_when_only_aac_ran() {
        let root = tempfile::tempdir().unwrap();
        let sdk = sdk_without_tools(root.path());
        let mut invocations = 1;
        let text = "ac.runtime.text.v1";
        let mut truncated = header(2, 3, &[text]);
        truncated.truncate(truncated.len() - 1);
        for (abc, code) in [
            (truncated, "aace.abc/capabilities"),
            (header(2, 3, &[text, text]), "aace.abc/capabilities"),
            (header(2, 3, &["foreign.scalar"]), "aace.abc/capabilities"),
            (header(2, 3, &[text]), "aace.bridge/spawn"),
        ] {
            let err = invoke_sdk_bridge(&sdk, &abc, "app", &mut invocations, root.path(), None)
                .unwrap_err();
            assert_eq!(err.code, code);
            assert_eq!(invocations, 1);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn native_link_rejects_an_unlisted_text_archive_even_when_present() {
        let root = tempfile::tempdir().unwrap();
        let sdk = sdk_without_tools(root.path());
        let archive = root.path().join("lib/runtime-dev/libac_text_runtime.a");
        fs::create_dir_all(archive.parent().unwrap()).unwrap();
        fs::write(&archive, b"!<arch>\n").unwrap();
        let out = root.path().join("app.elf");
        let err = link_native(
            &root.path().join("missing-lld"),
            root.path(),
            &[],
            &[],
            "_start",
            "text",
            &sdk,
            &out,
        )
        .unwrap_err();
        assert_eq!(err.code, "aace.sdk/missing-file");
        assert!(err.message.contains("lib/runtime-dev/libac_text_runtime.a"));
        assert!(archive.is_file() && !out.exists());
    }
}

#[cfg(test)]
mod plan1521_cli_tests {
    use super::*;

    fn encode_ar01(meta: &serde_json::Value, payload: &[u8]) -> Vec<u8> {
        let meta_bytes = serde_json::to_vec(meta).unwrap();
        let hash = aq01_body_hash(&meta_bytes, payload);
        let mut out = Vec::with_capacity(44 + meta_bytes.len() + payload.len());
        out.extend_from_slice(b"AR01");
        out.extend_from_slice(&(meta_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&hash);
        out.extend_from_slice(&meta_bytes);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn ar01_rejects_altered_id_and_request_hash_separately() {
        let id = [0x11u8; 16];
        let req_hash = [0x22u8; 32];
        let unit = b"unit-elf-bytes";
        let wrap = b"wrap-elf-bytes";
        let mut payload = Vec::new();
        payload.extend_from_slice(unit);
        payload.extend_from_slice(wrap);
        let valid_meta = serde_json::json!({
            "id": id,
            "request_hash": req_hash,
            "outcome": {
                "status": "objects",
                "entry": "app.main",
                "units": [{ "symbol": "app__main", "len": unit.len(), "hash": blake3_hash_bytes(unit) }],
                "wrapper": { "symbol": "ac_start", "len": wrap.len(), "hash": blake3_hash_bytes(wrap) },
                "runtime": "collections",
            }
        });
        let frame = encode_ar01(&valid_meta, &payload);
        let (units, w, wsym, rt) = parse_and_verify_ar01(&frame, id, req_hash).unwrap();
        assert_eq!(units.len(), 1);
        assert_eq!(w, wrap);
        assert_eq!(wsym, "ac_start");
        assert_eq!(rt, "collections");

        // Alter AR01 id alone (valid recomputed checksum) -> rejected
        let mut bad_id_meta = valid_meta.clone();
        let mut id2 = id;
        id2[0] ^= 1;
        bad_id_meta["id"] = serde_json::json!(id2);
        let err_id =
            parse_and_verify_ar01(&encode_ar01(&bad_id_meta, &payload), id, req_hash).unwrap_err();
        assert_eq!(err_id.code, "aace.bridge/identity");

        // Alter AR01 request_hash alone (valid recomputed checksum) -> rejected
        let mut bad_hash_meta = valid_meta.clone();
        let mut h2 = req_hash;
        h2[0] ^= 1;
        bad_hash_meta["request_hash"] = serde_json::json!(h2);
        let err_hash = parse_and_verify_ar01(&encode_ar01(&bad_hash_meta, &payload), id, req_hash)
            .unwrap_err();
        assert_eq!(err_hash.code, "aace.bridge/identity");
    }

    #[test]
    fn cli_witness_verification_rejects_swapped_objects_sdk_config_and_runtime() {
        let id = [0x33u8; 16];
        let req_hash = [0x44u8; 32];
        let unit = b"unit-speed";
        let unit_other = b"unit-none!";
        let wrap = b"wrap-bytes";
        let u_hex = hex_bytes(&blake3_hash_bytes(unit));
        let w_hex = hex_bytes(&blake3_hash_bytes(wrap));
        let wit_json = serde_json::json!({
            "schema": "aace.bridge-codegen-witness/1",
            "status": "ok",
            "config_blake3": "cfg1",
            "purpose": "m8-aace-cli-build",
            "request_id": id,
            "request_hash": req_hash,
            "abc_blake3": "abc1",
            "mode": "native_hosted_collections",
            "domains": {
                "build": AACE_HOST_TARGET,
                "host": AACE_HOST_TARGET,
                "target": AACE_HOST_TARGET,
                "abi": "mn.collections.cell/3",
                "execution": "native-hosted-collections"
            },
            "mir_schema": "auto.mir.av-collections/1",
            "capabilities": [],
            "inputs": {},
            "mir_rules_version": "off",
            "bridge_blake3": "bridge1",
            "tool_digest": "sdk1",
            "runtime_blake3": "rt1",
            "isa_identity": {
                "target": AACE_HOST_TARGET,
                "abi": "linux-aarch64",
                "external_c_abi": "aapcs64",
                "call_conv": "system_v",
                "cranelift_version": "0.126.2",
                "regalloc2_version": "0.13.5",
                "opt_level": "speed",
                "regalloc_algorithm": "backtracking",
                "flags": { "is_pic": "false", "enable_verifier": "true" },
                "features": { "has_lse": "false" }
            },
            "isa_identity_blake3": "isa1",
            "readback": {
                "isa_reads": 1,
                "identity_blake3": "isa1",
                "units_blake3": "units1",
                "symbols": ["app__main"]
            },
            "collection_units": [{ "symbol": "app__main", "len": unit.len(), "blake3": u_hex }],
            "non_applicable_objects": [],
            "wrapper": { "symbol": "ac_start", "len": wrap.len(), "blake3": w_hex },
            "runtime": "collections"
        });
        let wit_bytes = serde_json::to_vec(&wit_json).unwrap();
        let exp = CliExpectedWitness {
            config_blake3: "cfg1",
            purpose: "m8-aace-cli-build",
            request_id: id,
            request_hash: req_hash,
            abc_blake3: "abc1",
            mode: "native_hosted_collections",
            target: AACE_HOST_TARGET,
            abi: "mn.collections.cell/3",
            execution: "native-hosted-collections",
            mir_schema: "auto.mir.av-collections/1",
            bridge_blake3: "bridge1",
            sdk_digest: "sdk1",
            runtime_blake3: "rt1",
            opt_level: "speed",
            regalloc_algorithm: "backtracking",
            capabilities: &[],
        };
        let units = vec![("app__main".to_string(), unit.to_vec())];
        verify_cli_experiment_witness(&wit_bytes, &exp, &units, "ac_start", wrap, "collections")
            .unwrap();

        // Swapped valid unit bytes from another config -> rejected before link
        let swapped = vec![("app__main".to_string(), unit_other.to_vec())];
        assert_eq!(
            verify_cli_experiment_witness(
                &wit_bytes,
                &exp,
                &swapped,
                "ac_start",
                wrap,
                "collections"
            )
            .unwrap_err()
            .code,
            "aace.bridge/witness-units"
        );
        // Altered SDK digest -> rejected
        let mut wrong_sdk = exp;
        wrong_sdk.sdk_digest = "sdk-other";
        assert_eq!(
            verify_cli_experiment_witness(
                &wit_bytes,
                &wrong_sdk,
                &units,
                "ac_start",
                wrap,
                "collections"
            )
            .unwrap_err()
            .code,
            "aace.bridge/witness-identity"
        );
        // Altered opt_level expectation -> rejected
        let mut wrong_opt = CliExpectedWitness {
            sdk_digest: "sdk1",
            opt_level: "none",
            ..wrong_sdk
        };
        assert_eq!(
            verify_cli_experiment_witness(
                &wit_bytes,
                &wrong_opt,
                &units,
                "ac_start",
                wrap,
                "collections"
            )
            .unwrap_err()
            .code,
            "aace.bridge/witness-isa"
        );
        // Altered runtime digest -> rejected
        wrong_opt.opt_level = "speed";
        wrong_opt.runtime_blake3 = "rt-other";
        assert_eq!(
            verify_cli_experiment_witness(
                &wit_bytes,
                &wrong_opt,
                &units,
                "ac_start",
                wrap,
                "collections"
            )
            .unwrap_err()
            .code,
            "aace.bridge/witness-identity"
        );
    }
}
