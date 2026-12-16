//! PLAN-1286 (Wave 12-A): Universal AutoDown stdlib corpus runner
//! Parses `crates/auto-lang/test/cases/stdlib/stdlib.suite.ad` and all included `.case.ad`
//! files, executing each case across its declared backends (`av`, `ac`, `a2r`, `a2py`, `a2c`, `a2ts`).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_a2x_ts::{JavaScriptTargetProvider, TypeScriptTargetProvider};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, CapProfile, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_for_cap_profile,
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct StdlibAdCase {
    pub id: String,
    pub source: String,
    pub backends: Vec<String>,
    pub modules: Vec<String>,
    pub covers: Vec<String>,
    pub grants: Vec<String>,
    pub profile: String,
    pub exit: i32,
    pub max_pe_bytes: Option<usize>,
    pub zero_os_dlls: bool,
    pub expect_error: Option<String>,
}

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/auto-lang/test/cases/stdlib")
}

fn parse_str_array(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn load_stdlib_suite_cases() -> Vec<StdlibAdCase> {
    let root = corpus_root();
    let suite_text = std::fs::read_to_string(root.join("stdlib.suite.ad"))
        .expect("read stdlib.suite.ad");
    let mut includes = Vec::new();
    let mut in_include = false;
    for line in suite_text.lines() {
        let t = line.trim();
        if t.contains("include:") {
            in_include = true;
            if let Some(rest) = t.split("include:").nth(1) {
                for item in parse_str_array(rest) {
                    if item.ends_with(".case.ad") {
                        includes.push(item);
                    }
                }
            }
            if t.contains(']') {
                in_include = false;
            }
            continue;
        }
        if in_include {
            if t.starts_with(']') {
                in_include = false;
                continue;
            }
            let item = t.trim_end_matches(',').trim().trim_matches('"').to_string();
            if item.ends_with(".case.ad") {
                includes.push(item);
            }
        }
    }
    assert!(!includes.is_empty(), "stdlib.suite.ad must include at least one .case.ad");

    let mut cases = Vec::new();
    for rel in includes {
        let text = std::fs::read_to_string(root.join(&rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let mut cur_id = String::new();
        let mut cur_src = String::new();
        let mut cur_backends = Vec::new();
        let mut cur_modules = Vec::new();
        let mut cur_covers = Vec::new();
        let mut cur_grants = Vec::new();
        let mut cur_profile = "bare-metal".to_string();
        let mut cur_exit = 0i32;
        let mut cur_max_pe: Option<usize> = Some(512 * 1024);
        let mut cur_zero_os = true;
        let mut cur_expect_error: Option<String> = None;
        let mut in_auto = false;
        let mut in_probe = false;

        let flush = |cases: &mut Vec<StdlibAdCase>,
                     id: &mut String,
                     src: &mut String,
                     backends: &mut Vec<String>,
                     modules: &mut Vec<String>,
                     covers: &mut Vec<String>,
                     grants: &mut Vec<String>,
                     profile: &mut String,
                     exit: &mut i32,
                     max_pe: &mut Option<usize>,
                     zero_os: &mut bool,
                     expect_error: &mut Option<String>| {
            if !id.is_empty() {
                assert!(!src.is_empty(), "case {id} missing ```auto block");
                assert!(!backends.is_empty(), "case {id} missing backends");
                cases.push(StdlibAdCase {
                    id: std::mem::take(id),
                    source: std::mem::take(src),
                    backends: std::mem::take(backends),
                    modules: std::mem::take(modules),
                    covers: std::mem::take(covers),
                    grants: std::mem::take(grants),
                    profile: std::mem::replace(profile, "bare-metal".to_string()),
                    exit: *exit,
                    max_pe_bytes: *max_pe,
                    zero_os_dlls: *zero_os,
                    expect_error: expect_error.take(),
                });
                *exit = 0;
                *max_pe = Some(512 * 1024);
                *zero_os = true;
                *expect_error = None;
            }
        };

        for line in text.lines() {
            let t = line.trim();
            if in_auto {
                if t == "```" {
                    in_auto = false;
                } else {
                    cur_src.push_str(line);
                    cur_src.push('\n');
                }
                continue;
            }
            if t.starts_with("## Case:") {
                flush(
                    &mut cases,
                    &mut cur_id,
                    &mut cur_src,
                    &mut cur_backends,
                    &mut cur_modules,
                    &mut cur_covers,
                    &mut cur_grants,
                    &mut cur_profile,
                    &mut cur_exit,
                    &mut cur_max_pe,
                    &mut cur_zero_os,
                    &mut cur_expect_error,
                );
                in_probe = false;
                continue;
            }
            if t == "```auto" {
                in_auto = true;
                continue;
            }
            if t == "### Probe stdlib-multi" {
                in_probe = true;
                continue;
            }
            if t.starts_with("### ") {
                in_probe = false;
                continue;
            }
            if let Some(v) = t.strip_prefix("id:") {
                cur_id = v.trim().trim_matches('"').to_string();
                continue;
            }
            if in_probe {
                if let Some(v) = t.strip_prefix("backends:") {
                    cur_backends = parse_str_array(v);
                } else if let Some(v) = t.strip_prefix("modules:") {
                    cur_modules = parse_str_array(v);
                } else if let Some(v) = t.strip_prefix("covers:") {
                    cur_covers = parse_str_array(v);
                } else if let Some(v) = t.strip_prefix("grants:") {
                    cur_grants = parse_str_array(v);
                } else if let Some(v) = t.strip_prefix("profile:") {
                    cur_profile = v.trim().trim_matches('"').to_string();
                } else if let Some(v) = t.strip_prefix("exit:") {
                    cur_exit = v.trim().parse().expect("valid exit i32");
                } else if let Some(v) = t.strip_prefix("max_pe_bytes:") {
                    let s = v.trim();
                    cur_max_pe = if s == "none" { None } else { Some(s.parse().expect("max_pe_bytes")) };
                } else if let Some(v) = t.strip_prefix("zero_os_dlls:") {
                    cur_zero_os = v.trim() == "true";
                } else if let Some(v) = t.strip_prefix("expect_error:") {
                    let s = v.trim().trim_matches('"');
                    cur_expect_error = if s.is_empty() || s == "none" {
                        None
                    } else {
                        Some(s.to_string())
                    };
                }
            }
        }
        flush(
            &mut cases,
            &mut cur_id,
            &mut cur_src,
            &mut cur_backends,
            &mut cur_modules,
            &mut cur_covers,
            &mut cur_grants,
            &mut cur_profile,
            &mut cur_exit,
            &mut cur_max_pe,
            &mut cur_zero_os,
            &mut cur_expect_error,
        );
    }
    cases
}

fn find_node() -> String {
    if let Ok(p) = std::env::var("A2TS_NODE") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["node", "node.exe"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: node not found");
}

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/stdlib_autodown_1286")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn extract_std_uses(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("//") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("use std.") {
            let mod_id = rest.split('.').next().unwrap_or("").trim();
            if !mod_id.is_empty() {
                out.insert(mod_id.to_string());
            }
        }
    }
    out
}

fn extract_std_refs(src: &str) -> BTreeSet<String> {
    let mut out = extract_std_uses(src);
    let mut rest = src;
    while let Some(pos) = rest.find("std.") {
        let after = &rest[pos + 4..];
        let mod_id: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !mod_id.is_empty() && after[mod_id.len()..].starts_with('.') {
            out.insert(mod_id);
        }
        rest = &rest[pos + 4..];
    }
    out
}

fn retain_transitive_stdlib(
    inputs: &mut Vec<ace_core::source::packages::PackageModuleInput>,
    seed_src: &str,
    extra_seeds: &[String],
) {
    let mut needed = extract_std_refs(seed_src);
    for s in extra_seeds {
        needed.insert(s.strip_prefix("std.").unwrap_or(s).to_string());
    }
    let mut changed = true;
    while changed {
        changed = false;
        for m in inputs.iter() {
            if m.package != "app" && needed.contains(&m.id) {
                for dep in extract_std_refs(&m.source) {
                    if needed.insert(dep) {
                        changed = true;
                    }
                }
            }
        }
    }
    inputs.retain(|m| m.package == "app" || needed.contains(&m.id));
}

fn assemble_case(backend: AssemblyBackend, case: &StdlibAdCase) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let files = [("main.at".to_string(), case.source.clone())];
    let inputs = if case.profile == "bare-metal" || case.profile == "pure" {
        let mut ins = assemble_stdlib_aggregates_inputs(&files, "app::main", &mut ctx).unwrap();
        if !case.modules.is_empty() {
            ins.retain(|m| m.package == "app" || case.modules.iter().any(|k| k == &m.id));
        } else {
            retain_transitive_stdlib(&mut ins, &case.source, &[]);
        }
        ins
    } else if case.profile == "cli" {
        let (mut ins, _) = assemble_stdlib_for_cap_profile(
            CapProfile::Cli,
            &files,
            "app::main",
            &mut ctx,
        )
        .unwrap();
        if !case.modules.is_empty() {
            ins.retain(|m| m.package == "app" || case.modules.iter().any(|k| k == &m.id));
        } else {
            retain_transitive_stdlib(&mut ins, &case.source, &[]);
        }
        ins
    } else if case.profile == "server" {
        let (mut ins, _) = assemble_stdlib_for_cap_profile(
            CapProfile::Server,
            &files,
            "app::main",
            &mut ctx,
        )
        .unwrap();
        if !case.modules.is_empty() {
            ins.retain(|m| m.package == "app" || case.modules.iter().any(|k| k == &m.id));
        } else {
            retain_transitive_stdlib(&mut ins, &case.source, &[]);
        }
        ins
    } else {
        let mut ins = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx).unwrap();
        if !case.modules.is_empty() {
            ins.retain(|m| m.package == "app" || case.modules.iter().any(|k| k == &m.id));
        } else {
            let plat_seeds = [
                "syscommon".to_string(),
                "sysplat_win".to_string(),
                "sysplat_lnx".to_string(),
                "sysplat_mac".to_string(),
            ];
            retain_transitive_stdlib(&mut ins, &case.source, &plat_seeds);
        }
        ins
    };
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {} ({backend:?}): {} {} @{:?}",
                case.id, ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

pub fn run_case(case: &StdlibAdCase) {
    let mut timing = crate::CaseTiming::new(&case.id, "av.1286");
    let tag = case.id.replace('.', "_");
    let mut av_prod_cache: Option<PackageProduct> = None;
    let needs_av_prod = case
        .backends
        .iter()
        .any(|b| matches!(b.as_str(), "av" | "a2r" | "a2py" | "a2c" | "a2ts"));
    if needs_av_prod {
        av_prod_cache = Some(assemble_case(AssemblyBackend::Av, case));
        timing.mark("front.av");
    }

    for b in &case.backends {
        match b.as_str() {
            "av" => {
                let prod = av_prod_cache.as_ref().unwrap();
                let store = scratch(&format!("{tag}_av"));
                let tgt = PackageAvTarget::cold(&store, prod).expect("av compile");
                timing.mark("av.cold");
                let mut pio = Win32PlatformIo::default();
                let limits = ExecLimits {
                    max_steps: 60_000_000,
                    wall: std::time::Duration::from_secs(60),
                    ..ExecLimits::default()
                };
                let res = tgt.run_platform_value_with(
                    &limits,
                    &CancelFlag::default(),
                    None,
                    &case.grants,
                    &mut pio,
                );
                timing.mark("av.run");
                drop(tgt);
                let _ = std::fs::remove_dir_all(&store);
                if let Some(ref needle) = case.expect_error {
                    let err = res.expect_err(&format!(
                        "{} AV expected error containing '{needle}', got Ok",
                        case.id
                    ));
                    let msg = format!("{err:?}");
                    assert!(
                        msg.contains(needle),
                        "{} AV error mismatch: expected '{needle}', got '{msg}'",
                        case.id
                    );
                } else {
                    let (out, _) = res.expect("av run");
                    assert!(
                        matches!(out, ExecOutcome::Success { value: Value::I32(n), .. } if n == case.exit),
                        "{} AV mismatch: expected {}, got {out:?}",
                        case.id,
                        case.exit
                    );
                }
            }
            "ac" => {
                let prod = assemble_case(AssemblyBackend::Ac, case);
                timing.mark("front.ac");
                let store = scratch(&format!("{tag}_ac"));
                let mut driver = MnDriver::ephemeral();
                let (exe_path, pe_bytes) = if case.profile == "sys" || !case.grants.is_empty() {
                    let linked = driver
                        .build_checked_with_capabilities(
                            &prod.compiled.checked,
                            "d_main",
                            &store,
                            None,
                            None,
                            1286,
                            &case.grants,
                        )
                        .expect("ac sys build");
                    let pe = std::fs::read(&linked.exe_path).expect("read pe");
                    (linked.exe_path, pe)
                } else {
                    let linked = driver
                        .build_collections_checked(&prod.compiled.checked, "main", &store, &tag, 1286)
                        .expect("ac build");
                    let pe = std::fs::read(&linked.exe_path).expect("read pe");
                    (linked.exe_path, pe)
                };
                timing.mark("ac.build");
                if case.zero_os_dlls {
                    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
                    for (dll, sym) in &report.symbols {
                        assert!(
                            !dll.eq_ignore_ascii_case("ws2_32.dll")
                                && !dll.eq_ignore_ascii_case("advapi32.dll")
                                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
                            "{} bare-metal PE must not import {dll}!{sym}",
                            case.id
                        );
                    }
                }
                let run = Command::new(&exe_path).output().unwrap();
                timing.mark("ac.audit-run");
                assert_eq!(run.status.code(), Some(case.exit), "{} AC exit", case.id);
                if let Some(max_pe) = case.max_pe_bytes {
                    assert!(
                        pe_bytes.len() <= max_pe,
                        "{} PE {} > {max_pe}",
                        case.id,
                        pe_bytes.len()
                    );
                }
                eprintln!("[stdlib_autodown] {} AC PE_BYTES={}", case.id, pe_bytes.len());
                let _ = std::fs::remove_dir_all(&store);
            }
            "a2r" => {
                let prod = av_prod_cache.as_ref().unwrap();
                let store = scratch(&format!("{tag}_a2r_store"));
                let tgt = PackageA2xTarget::cold_aggregates(
                    &store,
                    &tag,
                    "app",
                    32 << 20,
                    RustTargetProvider::v1(),
                    prod,
                )
                .expect("a2r");
                let dir = scratch(&format!("{tag}_a2r_build"));
                for (p, bytes) in &tgt.current.files {
                    let fp = dir.join(p);
                    if let Some(par) = fp.parent() {
                        std::fs::create_dir_all(par).unwrap();
                    }
                    std::fs::write(fp, bytes).unwrap();
                }
                let exe = dir.join("app.exe");
                let mut rustc_cmd = Command::new("rustc");
                rustc_cmd
                    .args(["--edition", "2021", "main.rs", "-o"])
                    .arg(&exe)
                    .current_dir(&dir);
                timing.mark("emit.rust");
                let comp = ace_core::link::run_contained_output(&mut rustc_cmd).unwrap();
                timing.mark("rustc");
                assert!(comp.status.success(), "rustc {}: {}", case.id, String::from_utf8_lossy(&comp.stderr));
                let out = Command::new(&exe).output().unwrap();
                assert!(out.status.success(), "{} A2R exit={:?}", case.id, out.status.code());
                let stdout = String::from_utf8_lossy(&out.stdout);
                assert!(
                    stdout.trim_end().ends_with(&format!("value:{}", case.exit)),
                    "{} A2R: {stdout:?}",
                    case.id
                );
                drop(tgt);
                let _ = std::fs::remove_dir_all(&store);
                let _ = std::fs::remove_dir_all(&dir);
            }
            "a2py" => {
                let prod = av_prod_cache.as_ref().unwrap();
                let store = scratch(&format!("{tag}_a2py_store"));
                let tgt = PackageA2xTarget::cold_aggregates(
                    &store,
                    &tag,
                    "app",
                    32 << 20,
                    PythonTargetProvider,
                    prod,
                )
                .expect("a2py");
                let dir = scratch(&format!("{tag}_a2py_build"));
                for (p, bytes) in &tgt.current.files {
                    let fp = dir.join(p);
                    if let Some(par) = fp.parent() {
                        std::fs::create_dir_all(par).unwrap();
                    }
                    std::fs::write(fp, bytes).unwrap();
                }
                timing.mark("emit.py");
                let rt = ace_a2x_python::python_runtime_source(&[]);
                let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
                let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
                let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &dir, &[]).unwrap();
                assert_eq!(run.exit_code, Some(0), "python {}: {}", case.id, String::from_utf8_lossy(&run.stderr));
                let stdout = String::from_utf8_lossy(&run.stdout);
                assert!(
                    stdout.trim_end().ends_with(&format!("value:{}", case.exit)),
                    "{} A2PY: {stdout:?}",
                    case.id
                );
                drop(tgt);
                let _ = std::fs::remove_dir_all(&store);
                let _ = std::fs::remove_dir_all(&dir);
            }
            "a2c" => {
                let prod = av_prod_cache.as_ref().unwrap();
                let store = scratch(&format!("{tag}_a2c_store"));
                let tgt = PackageA2xTarget::cold_aggregates(
                    &store,
                    &tag,
                    "app",
                    32 << 20,
                    CTargetProvider::v1(),
                    prod,
                )
                .expect("a2c");
                let dir = scratch(&format!("{tag}_a2c_build"));
                for (p, bytes) in &tgt.current.files {
                    std::fs::write(dir.join(p), bytes).unwrap();
                }
                std::fs::write(dir.join("manifest.json"), &tgt.current.manifest).unwrap();
                let exe = dir.join("app_c.exe");
                timing.mark("emit.c");
                ace_a2x_worker::crun::stdlib_probe::compile(&dir, &exe).expect("a2c cl");
                timing.mark("cl");
                let out = Command::new(&exe).current_dir(&dir).output().unwrap();
                assert!(out.status.success(), "{} A2C exit={:?}", case.id, out.status.code());
                let stdout = String::from_utf8_lossy(&out.stdout);
                assert!(
                    stdout.trim_end().ends_with(&format!("value:{}", case.exit)),
                    "{} A2C: {stdout:?}",
                    case.id
                );
                drop(tgt);
                let _ = std::fs::remove_dir_all(&store);
                let _ = std::fs::remove_dir_all(&dir);
            }
            "a2ts" => {
                let prod = av_prod_cache.as_ref().unwrap();
                let ts_store = scratch(&format!("{tag}_ts_store"));
                let ts_tgt = PackageA2xTarget::cold_aggregates(
                    &ts_store,
                    &tag,
                    "app",
                    32 << 20,
                    TypeScriptTargetProvider::v1(),
                    prod,
                )
                .expect("a2ts");
                drop(ts_tgt);
                let _ = std::fs::remove_dir_all(&ts_store);
                timing.mark("emit.ts");

                let js_store = scratch(&format!("{tag}_js_store"));
                let js_tgt = PackageA2xTarget::cold_aggregates(
                    &js_store,
                    &tag,
                    "app",
                    32 << 20,
                    JavaScriptTargetProvider::v1(),
                    prod,
                )
                .expect("a2ts js");
                let js_dir = scratch(&format!("{tag}_js_build"));
                for (p, bytes) in &js_tgt.current.files {
                    std::fs::write(js_dir.join(p), bytes).unwrap();
                }
                timing.mark("emit.js");
                let out = Command::new(find_node())
                    .arg("a2x_main.mjs")
                    .current_dir(&js_dir)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "node {}: {}", case.id, String::from_utf8_lossy(&out.stderr));
                let stdout = String::from_utf8_lossy(&out.stdout);
                assert!(
                    stdout.trim_end().ends_with(&format!("value:{}", case.exit)),
                    "{} A2TS: {stdout:?}",
                    case.id
                );
                drop(js_tgt);
                let _ = std::fs::remove_dir_all(&js_store);
                let _ = std::fs::remove_dir_all(&js_dir);
            }
            other => panic!("unsupported backend `{other}` in {}", case.id),
        }
        timing.mark(b);
    }
}

const AUTODOWN_1286_SHARDS: usize = 8;

fn run_autodown_1286_shard(shard: usize) {
    let cases = load_stdlib_suite_cases();
    assert!(!cases.is_empty());
    let mut covered = BTreeSet::new();
    let mut ran = 0usize;
    for (idx, c) in cases.iter().enumerate() {
        if idx % AUTODOWN_1286_SHARDS != shard {
            continue;
        }
        run_case(c);
        ran += 1;
        for m in &c.covers {
            covered.insert(m.clone());
        }
    }
    eprintln!(
        "[stdlib_autodown_1286 shard {shard}/{AUTODOWN_1286_SHARDS}] executed {ran} AutoDown cases, covering {} modules",
        covered.len()
    );
}

#[test]
fn stdlib_autodown_1286_shard_coverage_exact() {
    let cases = load_stdlib_suite_cases();
    assert!(!cases.is_empty());
    let mut seen_ids = Vec::with_capacity(cases.len());
    for shard in 0..AUTODOWN_1286_SHARDS {
        for (idx, c) in cases.iter().enumerate() {
            if idx % AUTODOWN_1286_SHARDS == shard {
                seen_ids.push(c.id.clone());
            }
        }
    }
    assert_eq!(seen_ids.len(), cases.len(), "shard partition must preserve all cases");
    let expected: BTreeSet<String> = cases.iter().map(|c| c.id.clone()).collect();
    let actual: BTreeSet<String> = seen_ids.into_iter().collect();
    assert_eq!(actual, expected, "shard partition must be an exact disjoint cover");
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_0() {
    run_autodown_1286_shard(0);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_1() {
    run_autodown_1286_shard(1);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_2() {
    run_autodown_1286_shard(2);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_3() {
    run_autodown_1286_shard(3);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_4() {
    run_autodown_1286_shard(4);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_5() {
    run_autodown_1286_shard(5);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_6() {
    run_autodown_1286_shard(6);
}

#[test]
fn stdlib_autodown_1286_run_universal_corpus_shard_7() {
    run_autodown_1286_shard(7);
}

#[test]
fn stdlib_autodown_1287_pure_coverage_exact() {
    let cases = load_stdlib_suite_cases();
    let pure_cases: Vec<_> = cases
        .iter()
        .filter(|c| c.profile == "bare-metal" || c.profile == "pure")
        .collect();
    let covered: BTreeSet<String> = pure_cases
        .iter()
        .flat_map(|c| c.covers.iter().cloned())
        .collect();
    let actually_used: BTreeSet<String> = pure_cases
        .iter()
        .flat_map(|c| extract_std_uses(&c.source))
        .collect();
    let expected: BTreeSet<String> = ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .map(|(name, _)| name.strip_suffix(".at").unwrap().to_string())
        .collect();
    assert_eq!(expected.len(), 84);
    assert_eq!(
        covered, expected,
        "AutoDown pure/*.case.ad covers must match 100% of stdlib_assembled_files"
    );
    assert_eq!(
        actually_used, expected,
        "AutoDown pure/*.case.ad source `use std.<mod>.*` must exercise 100% of stdlib_assembled_files"
    );
    eprintln!(
        "[stdlib_autodown_1287] pure AutoDown corpus covers & genuinely executes {}/{} stdlib_assembled_files",
        actually_used.len(),
        expected.len()
    );
}

#[test]
fn stdlib_autodown_1288_sys_coverage_exact() {
    let cases = load_stdlib_suite_cases();
    let covered: BTreeSet<String> = cases
        .iter()
        .filter(|c| c.id.starts_with("ace.stdlib.sys.") && c.expect_error.is_none())
        .flat_map(|c| c.covers.iter().cloned())
        .collect();
    let expected: BTreeSet<String> = [
        "std.atomic",
        "std.dl",
        "std.dns",
        "std.env",
        "std.file",
        "std.fs",
        "std.fsx",
        "std.http",
        "std.info",
        "std.ipc",
        "std.netpoll",
        "std.path",
        "std.process",
        "std.rand",
        "std.signal",
        "std.thread",
        "std.time",
        "std.tty",
        "std.udp",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    assert_eq!(
        covered, expected,
        "AutoDown sys/*.case.ad covers must match all 19 L1 system modules"
    );
    let neg_count = cases.iter().filter(|c| c.expect_error.is_some()).count();
    assert!(
        neg_count >= 3,
        "expected >= 3 fail-closed negative capability cases, got {neg_count}"
    );
    eprintln!(
        "[stdlib_autodown_1288] sys AutoDown corpus covers {}/{} L1 system modules (+{} negative)",
        covered.len(),
        expected.len(),
        neg_count
    );
}

#[test]
fn stdlib_autodown_1291_ffi_parity_coverage() {
    let stdlib_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stdlib/ace");
    let collect_mods = |dir: &str, suffix: &str| -> BTreeSet<String> {
        std::fs::read_dir(stdlib_root.join(dir))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                e.file_name()
                    .to_string_lossy()
                    .strip_suffix(suffix)
                    .map(str::to_string)
            })
            .collect()
    };
    let avc = collect_mods("avc", ".c.at");
    let avrs = collect_mods("avrs", ".rs.at");
    let common = [
        "atomic", "dl", "dns", "env", "fsx", "http", "info", "ipc", "net", "netpoll", "process",
        "rand", "signal", "thread", "time", "tty", "udp",
    ];
    let expected = |specific: &[&str]| -> BTreeSet<String> {
        common.iter().chain(specific).map(|name| (*name).to_owned()).collect()
    };
    assert_eq!(avc, expected(&["fs", "io", "sqlite_c", "tls"]));
    assert_eq!(avrs, expected(&["console", "entropy", "file", "json", "math", "sqlite", "str", "tls"]));
    let root = corpus_root();
    assert!(root.join("ffi/ffi.suite.ad").is_file(), "missing ffi/ffi.suite.ad");
    assert!(root.join("ffi/avc_l1_full.case.ad").is_file(), "missing ffi/avc_l1_full.case.ad");
    assert!(root.join("ffi/avrs_l1_full.case.ad").is_file(), "missing ffi/avrs_l1_full.case.ad");
    let parity_case = root.join("ffi/avc_avrs_l1_parity.case.ad");
    assert!(parity_case.is_file(), "missing {}", parity_case.display());
    eprintln!(
        "[stdlib_autodown_1291] FFI L1 parity PASS: avc={} modules, avrs={} modules",
        avc.len(),
        avrs.len()
    );
}
