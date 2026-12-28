//! PLAN-1504 (M7 C1) Explicit Pre-Test Preparation Driver:
//! Spark Linux ARM64 Pure Auto Generator + Generated 5-Module Frontend + AAC
//! Full Closed-Loop Three-Generation Fixed-Point Certification (`Gen0 -> Gen1 -> Gen2 -> Gen3`).
//!
//! Daily tests in `tests/m7_c1_three_gen_certification.rs` NEVER invoke `rustc` or `cargo`;
//! they consume the artifacts and receipts produced here and fail closed if missing or stale.
//!
//! Usage:
//!   cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- [--out <abs-dir>] [--fresh]

use std::collections::BTreeMap;
#[path = "../support/cl.rs"]
mod cl;
#[path = "../support/generator.rs"]
mod generator;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ace_aac_gen1_conformance::certification::{
    canonical_map_sha256, evaluate_corpus_ledger, verify_three_gen_frontend_receipts, CorpusLedger,
    FrontendGenReceipt, RequiredCorpus, DIRECT_AAC_GENERATOR_BUILD_PATH, FRONTEND_FIVE_MODULES,
    PURE_AUTO_GENERATOR_FILES,
};
use ace_aac_gen1_conformance::elf::{
    verify_declared_elf_runtime, verify_declared_gen0_host_elf_runtime,
};
use ace_aac_gen1_conformance::{
    compile_fingerprint, expected_boot_reduction, gen1_fingerprint, run_gen1_boot, COMPILE_EXE,
    COMPILE_MANIFEST, GEN1_EXE,
};
use ace_aac_syntax_conformance::m4_profiles::{
    assert_strict_handwritten_isolation, fixture_profile_files, AUTO_PARSER_COMMIT,
    M4_LOCKED_PROFILES,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const EIGHT_CONFIGS: [(&str, &str, Option<&str>); 8] = [
    ("scalar", "scalar", None),
    ("auto", "auto", Some("auto-file-mode")),
    ("auto-plain", "auto", None),
    ("aac", "aac", None),
    ("config-document", "config-document", Some("auto-config")),
    ("age-h0", "age-h0", Some("auto-age")),
    ("age-component", "age-component", Some("auto-ui-component")),
    ("age-package", "age-package", Some("auto-ui-component")),
];

const PROBES: [(&str, &str, i32); 4] = [
    ("p14", "fn main() int { return 2 + 3 * 4 }\n", 14),
    ("p257", "fn main() int { return 257 }\n", 257),
    ("p43", "fn main() int { return 81 - 38 }\n", 43),
    ("p17", "fn main() int { return 9 + 8 }\n", 17),
];

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(sha256_hex(&bytes))
}

fn blake3_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

fn auto_lang_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tests/")
        .parent()
        .expect("auto-lang root")
        .to_path_buf()
}

fn auto_parser_root() -> PathBuf {
    if let Some(p) = std::env::var_os("AUTO_PARSER_DIR") {
        let pb = PathBuf::from(p);
        if pb.is_dir() {
            return pb;
        }
    }
    let repo = auto_lang_root();
    if let Some(parent) = repo.parent() {
        let sibling = parent.join("auto-parser");
        if sibling.is_dir() {
            return sibling;
        }
        if let Some(gp) = parent.parent() {
            let main_ap = gp.join("auto-parser");
            if main_ap.is_dir() {
                return main_ap;
            }
            if let Some(ggp) = gp.parent() {
                let top_ap = ggp.join("auto-parser");
                if top_ap.is_dir() {
                    return top_ap;
                }
            }
        }
    }
    PathBuf::from("/home/zpm/autostack/auto-parser")
}

fn resolve_ld_lld() -> Result<PathBuf, String> {
    if let Some(val) = std::env::var_os("ACE_LINUX_ELF_LINKER") {
        let p = PathBuf::from(val);
        if p.is_file() {
            return Ok(p);
        }
    }
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .map_err(|e| format!("rustc --print sysroot: {e}"))?;
    if !out.status.success() {
        return Err("rustc --print sysroot failed".into());
    }
    let sysroot = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let candidate =
        PathBuf::from(sysroot).join("lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld");
    if candidate.is_file() {
        return Ok(candidate);
    }
    Err(format!("ld.lld not found at {}", candidate.display()))
}

fn run_checked(cmd: &mut Command, label: &str) -> Result<String, String> {
    run_checked_io(cmd, label).map(|(stdout, _)| stdout)
}

fn run_checked_io(cmd: &mut Command, label: &str) -> Result<(String, String), String> {
    for var in [
        "ACE_GEN_NEXT_SEED_DIR",
        "ACE_GEN1_MODE",
        "ACE_GEN1_EXPERIMENT_EXPECT",
        "AAC_GEN1_BUDGET_MAX_MS",
    ] {
        cmd.env_remove(var);
    }
    let t0 = Instant::now();
    let out = cmd
        .output()
        .map_err(|e| format!("{label}: spawn failed: {e}"))?;
    let elapsed = t0.elapsed().as_secs_f64();
    if !out.status.success() {
        return Err(format!(
            "{label} failed (exit {:?}, {elapsed:.2}s):\nstdout:\n{}\nstderr:\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    eprintln!("[m7-c1] {label}: OK ({elapsed:.2}s)");
    Ok((
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn full_cl_command() -> Command {
    let mut cmd = Command::new("cargo");
    for var in [
        "AAC1054_CL_SUITE",
        "AAC1054_CL_RESUME",
        "AAC1054_CL_START_CASE",
        "AAC1054_CL_STOP_ON_FAIL",
        "AAC1054_CL_CHECKPOINT_FILE",
        "AAC1054_CL_BOOT_DIR",
        "ACE_GEN1_MODE",
        "ACE_GEN1_EXPERIMENT_EXPECT",
        "AAC_GEN1_BUDGET_MAX_MS",
    ] {
        cmd.env_remove(var);
    }
    cmd
}

fn git_head_sha(repo: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .args(["-C", repo.to_str().unwrap(), "rev-parse", "HEAD"])
        .output()
        .map_err(|e| format!("git rev-parse HEAD in {}: {e}", repo.display()))?;
    if !out.status.success() {
        return Err(format!("git rev-parse HEAD failed in {}", repo.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn load_generator_sources(
    ap_root: &Path,
) -> Result<(Vec<(String, String)>, BTreeMap<String, String>, String), String> {
    let src_root = ap_root.join("bootstrap/auto-parser-auto");
    let mut files = Vec::with_capacity(PURE_AUTO_GENERATOR_FILES.len());
    let mut hashes = BTreeMap::new();
    for file in PURE_AUTO_GENERATOR_FILES {
        let path = src_root.join(file);
        let src = fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        if src.contains('\r') {
            return Err(format!("{file} must be LF-only"));
        }
        if src.contains("use std.") {
            return Err(format!("{file} must have zero std.* imports"));
        }
        let digest = sha256_hex(src.as_bytes());
        hashes.insert(file.to_owned(), digest);
        files.push((file.to_owned(), src));
    }
    let combined = canonical_map_sha256(&hashes);
    Ok((files, hashes, combined))
}

fn build_pure_auto_generator_for_gen(
    gen_label: &str,
    repo: &Path,
    ap_root: &Path,
    gen_next_bin: &Path,
    parent_compile_dir: &Path,
    out_dir: &Path,
    coll_lib: &Path,
    text_lib: &Path,
    sched_lib: &Path,
    ld_lld: &Path,
    tmp_dir: &Path,
    cache_root: &Path,
    combined_source_sha256: &str,
) -> Result<(PathBuf, String), String> {
    let exe_path = out_dir.join("auto-parser-auto.elf");
    if out_dir.try_exists().map_err(|e| e.to_string())? {
        let digest = generator::verify(
            gen_label,
            parent_compile_dir,
            out_dir,
            combined_source_sha256,
        )?;
        eprintln!("[m8-a2] verified existing direct-AAC generator {gen_label}: {digest}");
        return Ok((exe_path, digest));
    }

    let mut cmd = Command::new(gen_next_bin);
    cmd.current_dir(repo)
        .env("TMPDIR", tmp_dir)
        .env("AUTO_PLAN_ARTIFACTS", cache_root)
        .env("ACE_AAC_COLLECTIONS_LIB", coll_lib)
        .env("ACE_AAC_TEXT_LIB", text_lib)
        .env("ACE_AAC_SCHED_LIB", sched_lib)
        .env("ACE_LINUX_ELF_LINKER", ld_lld)
        .args([
            "--target",
            "linux-arm64",
            "--build-generator",
            parent_compile_dir.to_str().unwrap(),
            ap_root.to_str().unwrap(),
            out_dir.to_str().unwrap(),
            "1200",
        ]);
    run_checked(
        &mut cmd,
        &format!("gen-next --build-generator ({gen_label})"),
    )?;
    let binding = generator::metadata(
        gen_label,
        parent_compile_dir,
        out_dir,
        combined_source_sha256,
    )?;
    write_new(&out_dir.join(generator::BINDING), &binding)?;
    let digest = generator::verify(
        gen_label,
        parent_compile_dir,
        out_dir,
        combined_source_sha256,
    )?;
    Ok((exe_path, digest))
}

fn build_request(profile: &str, grammar_src: &str, overlays: &[&str]) -> String {
    let mut req = format!("PROFILE:{profile}\n---GRAMMAR---\n{grammar_src}");
    for ov in overlays {
        req.push_str("\n---OVERLAY---\n");
        req.push_str(ov);
    }
    req
}

fn parse_emitted_modules(out: &str) -> Result<BTreeMap<String, String>, String> {
    if out.starts_with("ERR ") {
        return Err(format!("generator returned error: {}", out.trim()));
    }
    let mut modules = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    let mut cur_body = String::new();
    for line in out.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("=== MODULE ") {
            let name = rest
                .trim_end_matches('\n')
                .strip_suffix(" ===")
                .ok_or("malformed module header")?;
            cur_name = Some(name.to_owned());
            cur_body.clear();
        } else if let Some(rest) = line.strip_prefix("=== END MODULE ") {
            let name = rest
                .trim_end_matches('\n')
                .strip_suffix(" ===")
                .ok_or("malformed module footer")?;
            let open = cur_name.take().ok_or("unmatched END MODULE")?;
            if open != name {
                return Err(format!("mismatched module markers: {open} vs {name}"));
            }
            modules.insert(open, cur_body.clone());
            cur_body.clear();
        } else if cur_name.is_some() {
            cur_body.push_str(line);
        }
    }
    if modules.len() != FRONTEND_FIVE_MODULES.len() {
        return Err(format!(
            "expected {} emitted modules, got {}",
            FRONTEND_FIVE_MODULES.len(),
            modules.len()
        ));
    }
    Ok(modules)
}

fn run_generator_emit(bin: &Path, req_path: &Path, request: &str) -> Result<String, String> {
    fs::write(req_path, request).map_err(|e| format!("write {}: {e}", req_path.display()))?;
    let out_path = req_path.with_extension("out.txt");
    let _ = fs::remove_file(&out_path);
    let out = Command::new(bin)
        .env_clear()
        .env("A2X_RT_BUDGET", "1073741824")
        .env("APA_MODE", "emit")
        .env("APA_INPUT", req_path)
        .env("APA_OUTPUT", &out_path)
        .output()
        .map_err(|e| format!("run {}: {e}", bin.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{} emit failed (exit {:?}): stdout={} stderr={}",
            bin.display(),
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    fs::read_to_string(&out_path).map_err(|e| format!("read {}: {e}", out_path.display()))
}

fn run_relocated_probe(
    compiler_exe: &Path,
    abc_av_run: &Path,
    work_dir: &Path,
    tag: &str,
    source: &str,
    expected: i32,
) -> Result<(Vec<u8>, String, String), String> {
    let dir = work_dir.join(tag);
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let src_path = dir.join("main.at");
    let report_path = dir.join("report.txt");
    let abc_path = dir.join("out.abc");
    fs::write(&src_path, source).map_err(|e| format!("write {}: {e}", src_path.display()))?;
    let mut cmd = Command::new(compiler_exe);
    cmd.env_clear()
        .current_dir(&dir)
        .env("A2X_RT_BUDGET", "134217728")
        .env("AAC1047_STEPS", "8000000")
        .env("AAC1047_INPUT", &src_path)
        .env("AAC1047_OUTPUT", &report_path)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc_path);
    run_checked(
        &mut cmd,
        &format!("probe {tag} via {}", compiler_exe.display()),
    )?;
    let abc = fs::read(&abc_path).map_err(|e| format!("read {}: {e}", abc_path.display()))?;
    let report = fs::read_to_string(&report_path)
        .map_err(|e| format!("read {}: {e}", report_path.display()))?;
    if report.trim_end() != format!("MIR aac.base-mir/1 {}", abc.len()) {
        return Err(format!("probe {tag} report mismatch: {report:?}"));
    }
    let av_out = Command::new(abc_av_run)
        .arg(&abc_path)
        .output()
        .map_err(|e| format!("abc-av-run {tag}: {e}"))?;
    if !av_out.status.success() {
        return Err(format!(
            "abc-av-run {tag} failed: {}",
            String::from_utf8_lossy(&av_out.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&av_out.stdout);
    let av_val: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("abc-av-run {tag} non-JSON {stdout:?}: {e}"))?;
    let got_val = av_val.get("value").and_then(|v| {
        v.as_str()
            .map(str::to_owned)
            .or_else(|| v.as_i64().map(|n| n.to_string()))
    });
    if got_val.as_deref() != Some(expected.to_string().as_str()) {
        return Err(format!(
            "abc-av-run {tag} value {got_val:?} != {expected} (raw={stdout:?})"
        ));
    }
    let abc_sha = sha256_hex(&abc);
    let abc_b3 = blake3::hash(&abc).to_hex().to_string();
    Ok((abc, abc_sha, abc_b3))
}

fn parse_test_passed_count(stdout: &str) -> usize {
    let mut total = 0usize;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("test result: ok. ") {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(n) = num.parse::<usize>() {
                    total += n;
                }
            }
        }
    }
    total
}

fn validate_cl_producer(
    gen_label: &str,
    prep_dir: &Path,
    receipt_path: &Path,
    cl_required: &RequiredCorpus,
) -> Result<(), String> {
    let expected_manifest_b3 = blake3_file(&prep_dir.join(COMPILE_MANIFEST))?;
    let expected_comp_b3 =
        blake3::hash(&fs::read(prep_dir.join(COMPILE_EXE)).map_err(|e| e.to_string())?);
    let gen_id = match gen_label {
        "gen1" => ace_aac_gen1_conformance::certification::GenerationId::Gen1,
        "gen2" => ace_aac_gen1_conformance::certification::GenerationId::Gen2,
        "gen3" => ace_aac_gen1_conformance::certification::GenerationId::Gen3,
        _ => return Err("unknown generation".into()),
    };
    let raw = fs::read_to_string(&receipt_path).map_err(|e| e.to_string())?;
    evaluate_corpus_ledger(
        gen_id,
        "CL",
        &CorpusLedger::parse_json(&raw)?,
        expected_comp_b3,
        Some(&expected_manifest_b3),
        cl_required,
    )
    .map_err(|e| format!("{gen_label} {}: {}", e.code, e.detail))?;
    Ok(())
}

// Do not reuse or erase a directory whose producer is unknown. In particular
// gen-next owns creation of each generator child, even on the first run.
fn preflight(out: &Path, inputs: &Value, fresh: bool, source: &str) -> Result<(), String> {
    if !out.is_absolute()
        || out.ancestors().any(Path::is_symlink)
        || out
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("use an absolute --out without parent components or links".into());
    }
    let marker = out.join("preparation-inputs.json");
    if out.try_exists().map_err(|e| e.to_string())?
        && fs::read_dir(out)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        if marker.is_symlink() {
            return Err("linked input marker".into());
        }
        let prior: Value = serde_json::from_slice(
            &fs::read(&marker)
                .map_err(|e| format!("unknown preparation root {}: {e}", out.display()))?,
        )
        .map_err(|e| e.to_string())?;
        if &prior != inputs {
            return Err("stale preparation inputs, select a new --out directory".into());
        }
        // Refuse partial or foreign generator outputs before any stage writes.
        generator::check_inventory(out)?;
        let receipt = out.join("m7-c1-receipt.json");
        if !receipt.is_file() {
            return Err("partial preparation, select a new --out".into());
        }
        // Byte-identical copies still refer to their original absolute
        // compiler paths. Reconcile the live suite and all three producers
        // before deleting any completion mark, even on --fresh.
        let cl_dir = out.join("cl");
        let manifest = fs::read_to_string(cl_dir.join("cl-corpus-manifest.json"))
            .map_err(|e| e.to_string())?;
        let required = RequiredCorpus::parse_json(&manifest)?;
        for (label, parent) in [
            ("gen1", "gen1/release"),
            ("gen2", "gen2/compile"),
            ("gen3", "gen3/compile"),
        ] {
            let dir = out.join("generator").join(label);
            cl::read(&cl_dir, label)?;
            validate_cl_producer(
                label,
                &out.join(parent),
                &cl_dir.join(format!("{label}-cl-receipt.json")),
                &required,
            )?;
            generator::verify(label, &out.join(parent), &dir, source)?;
        }
        if !fresh {
            // A failed revalidation must never leave a reusable completion mark.
            fs::remove_file(out.join(generator::INVENTORY)).map_err(|e| e.to_string())?;
            fs::remove_file(receipt).map_err(|e| e.to_string())?;
            return Ok(());
        }
        fs::remove_dir_all(out).map_err(|e| format!("remove {}: {e}", out.display()))?;
    }
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    write_new(&marker, inputs)
}

fn write_new(path: &Path, value: &Value) -> Result<(), String> {
    let file = fs::File::create_new(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    serde_json::to_writer_pretty(file, value).map_err(|e| e.to_string())
}

fn run_prepare(out_dir: PathBuf, fresh: bool) -> Result<(), String> {
    let t_total = Instant::now();
    let repo = auto_lang_root();
    let ap_root = auto_parser_root();
    let ld_lld = resolve_ld_lld()?;
    let target_dir = repo.join("target");
    let runtime_dir = target_dir.join("aarch64-unknown-linux-gnu/runtime-release");
    let release_dir = target_dir.join("release");
    let cache_root = out_dir.parent().unwrap_or(&out_dir);
    let gen1_cache = cache_root.join("gen1-cache");
    let gen_next_cache = cache_root.join("gen-next-cache");
    let tmp_dir = cache_root.join("tmp");
    if std::env::var_os("CARGO_TARGET_DIR").is_some_and(|v| PathBuf::from(v) != target_dir) {
        return Err("use the worktree's own cargo target".into());
    }
    let cargo_lock_sha = sha256_file(&repo.join("Cargo.lock"))?;
    let ap_commit = git_head_sha(&ap_root)?;
    if ap_commit != AUTO_PARSER_COMMIT {
        return Err(format!(
            "auto-parser HEAD {ap_commit} != frozen AUTO_PARSER_COMMIT {AUTO_PARSER_COMMIT}"
        ));
    }
    run_checked(
        Command::new("git").current_dir(&ap_root).args([
            "diff",
            "--quiet",
            AUTO_PARSER_COMMIT,
            "--",
            "bootstrap/auto-parser-auto",
        ]),
        "verify locked auto-parser sources",
    )?;
    let (_gen_files, gen_source_map, gen_source_sha) = load_generator_sources(&ap_root)?;
    let grammar_path = repo.join("grammars/auto-source.at");
    let grammar_src = fs::read_to_string(&grammar_path)
        .map_err(|e| format!("read {}: {e}", grammar_path.display()))?;
    let grammar_sha = sha256_hex(grammar_src.as_bytes());
    let locked_aac_files = fixture_profile_files("aac")?;
    let locked_aac_map: BTreeMap<String, String> = locked_aac_files
        .iter()
        .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
        .collect();
    let locked_aac_combined = canonical_map_sha256(&locked_aac_map);

    // Verify M7 default consumer (`semantic_modules()`) uses generated-auto-av and matches locked `aac`.
    let sem_modules = ace_aac_syntax_conformance::semantic_modules();
    assert_strict_handwritten_isolation(&sem_modules)?;
    let sem_map: BTreeMap<String, String> = sem_modules
        .iter()
        .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
        .collect();
    for (name, digest) in &locked_aac_map {
        if sem_map.get(name) != Some(digest) {
            return Err(format!(
                "default semantic_modules() disagrees with locked aac fixture on {name}"
            ));
        }
    }
    let frontend_mod = sem_modules
        .iter()
        .find(|(n, _)| n == "semantic_frontend.at")
        .map(|(_, s)| s.as_str())
        .ok_or("semantic_modules() missing semantic_frontend.at")?;
    if !frontend_mod.contains("generated-auto-av") {
        return Err(
            "semantic_modules() semantic_frontend.at does not declare generated-auto-av".into(),
        );
    }

    let fp_compile = compile_fingerprint().to_hex().to_string();
    let fp_boot = gen1_fingerprint().to_hex().to_string();
    // 1. Build Spark ARM64 runtimes and release binaries (--offline --locked).
    let mut rt_cmd = Command::new("cargo");
    rt_cmd
        .current_dir(&repo)
        .env("CARGO_BUILD_JOBS", "4")
        .env("RUSTC_WRAPPER", "")
        .args([
            "build",
            "--offline",
            "--locked",
            "--profile",
            "runtime-release",
            "--target",
            "aarch64-unknown-linux-gnu",
            "-p",
            "ace-text-runtime",
            "-p",
            "ace-collections-runtime",
            "-p",
            "ace-sched-runtime",
            "-p",
            "ace-data-runtime",
            "-p",
            "ace-typed-entry-runtime",
        ]);
    run_checked(&mut rt_cmd, "cargo build runtimes")?;

    let mut rel_cmd = Command::new("cargo");
    rel_cmd
        .current_dir(&repo)
        .env("CARGO_BUILD_JOBS", "4")
        .env("RUSTC_WRAPPER", "")
        .args([
            "build",
            "--offline",
            "--locked",
            "--release",
            "-p",
            "ace-aac-bridge",
            "--bin",
            "ace-aac-bridge",
            "-p",
            "ace-aac-gen1-conformance",
            "--bin",
            "prepare-gen1",
            "--bin",
            "gen1-worker",
            "--bin",
            "gen-next",
            "--bin",
            "aac-cert",
            "--bin",
            "abc-av-run",
        ]);
    run_checked(&mut rel_cmd, "cargo build release tools")?;

    // Fingerprints alone do not bind the Worker, Bridge, linker or runtimes.
    let mut tool_hashes = BTreeMap::new();
    for name in [
        "prepare-gen1",
        "gen-next",
        "gen1-worker",
        "ace-aac-bridge",
        "aac-cert",
        "abc-av-run",
    ] {
        tool_hashes.insert(name, sha256_file(&release_dir.join(name))?);
    }
    for name in [
        "libace_collections_runtime.a",
        "libac_text_runtime.a",
        "libac_sched_runtime.a",
    ] {
        tool_hashes.insert(name, sha256_file(&runtime_dir.join(name))?);
    }
    tool_hashes.insert("ld.lld", sha256_file(&ld_lld)?);
    preflight(
        &out_dir,
        &json!({
            "schema": "m7.c1.preparation-inputs/1", "auto_parser_commit":ap_commit,
            "generator_source_sha256":gen_source_sha, "grammar_source_sha256":grammar_sha,
            "locked_aac_combined_sha256":locked_aac_combined,"cargo_lock_sha256":cargo_lock_sha,
            "release_tools":tool_hashes,"compile_fingerprint":fp_compile, "boot_fingerprint":fp_boot,
        }),
        fresh,
        &gen_source_sha,
    )?;

    fs::create_dir_all(&gen1_cache).ok();
    fs::create_dir_all(&gen_next_cache).ok();
    fs::create_dir_all(&tmp_dir).ok();

    // Copy prebuilt aac-cert and abc-av-run into `<out>/tools` so daily tests have zero cargo dependency.
    let tools_dir = out_dir.join("tools");
    fs::create_dir_all(&tools_dir).map_err(|e| format!("mkdir {}: {e}", tools_dir.display()))?;
    for tool in ["aac-cert", "abc-av-run"] {
        let src = release_dir.join(tool);
        let dst = tools_dir.join(tool);
        fs::copy(&src, &dst)
            .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    }
    let aac_cert_bin = tools_dir.join("aac-cert");
    let abc_av_run_bin = tools_dir.join("abc-av-run");

    let coll_lib = runtime_dir.join("libace_collections_runtime.a");
    let text_lib = runtime_dir.join("libac_text_runtime.a");
    let sched_lib = runtime_dir.join("libac_sched_runtime.a");
    let bridge_bin = release_dir.join("ace-aac-bridge");
    let worker_bin = release_dir.join("gen1-worker");
    let prepare_gen1_bin = release_dir.join("prepare-gen1");
    let gen_next_bin = release_dir.join("gen-next");

    // 2. Gen1 preparation (`prepare-gen1 --mode release` with Boot).
    let gen1_dir = out_dir.join("gen1/release");
    let gen1_ready = gen1_dir.join(COMPILE_MANIFEST).is_file()
        && gen1_dir.join(GEN1_EXE).is_file()
        && gen1_dir.join(COMPILE_EXE).is_file()
        && fs::read_to_string(gen1_dir.join(COMPILE_MANIFEST))
            .map(|s| s.lines().next() == Some(fp_compile.as_str()))
            .unwrap_or(false);
    if !gen1_ready {
        if gen1_dir.exists() {
            return Err("incomplete or stale Gen1 output; use a new --out".into());
        }
        fs::create_dir_all(gen1_dir.parent().unwrap()).ok();
        let mut cmd = Command::new(&prepare_gen1_bin);
        cmd.current_dir(&repo)
            .env("TMPDIR", &tmp_dir)
            .env("AUTO_PLAN_ARTIFACTS", cache_root)
            .env("ACE_PREPARE_GEN1_COMPILE_ONLY", "1")
            .env("ACE_PREPARE_GEN1_WITH_BOOT", "1")
            .env("ACE_AAC_COLLECTIONS_LIB", &coll_lib)
            .env("ACE_AAC_TEXT_LIB", &text_lib)
            .env("ACE_AAC_SCHED_LIB", &sched_lib)
            .env("ACE_AAC1053_BRIDGE", &bridge_bin)
            .env("ACE_AAC1053_WORKER", &worker_bin)
            .env("ACE_LINUX_ELF_LINKER", &ld_lld)
            .args([
                "--mode",
                "release",
                "--cache-dir",
                gen1_cache.to_str().unwrap(),
                gen1_dir.to_str().unwrap(),
            ]);
        run_checked(&mut cmd, "prepare-gen1 --mode release")?;
    } else {
        eprintln!("[m7-c1] gen1/release already matches current fingerprint");
    }

    // Helper for running gen-next Compiler & Boot in parallel for Gen2 / Gen3.
    let run_gen_next_pair = |parent_dir: &Path,
                             child_root: &Path,
                             gen_name: &str,
                             boot_exe_name: &str,
                             budget: &str|
     -> Result<(), String> {
        let comp_dir = child_root.join("compile");
        let boot_dir = child_root.join("boot");
        let comp_ready = comp_dir.join(COMPILE_EXE).is_file()
            && comp_dir.join(COMPILE_MANIFEST).is_file()
            && comp_dir.join("generation.manifest").is_file()
            && fs::read_to_string(comp_dir.join(COMPILE_MANIFEST))
                .map(|s| s.lines().next() == Some(fp_compile.as_str()))
                .unwrap_or(false);
        let boot_ready = boot_dir.join(boot_exe_name).is_file()
            && boot_dir.join("generation.manifest").is_file()
            && fs::read_to_string(boot_dir.join(format!("{gen_name}.manifest")))
                .map(|s| s.lines().next() == Some(fp_boot.as_str()))
                .unwrap_or(false);
        if comp_ready && boot_ready {
            eprintln!("[m7-c1] {gen_name} compile+boot already match current fingerprint");
            return Ok(());
        }
        fs::create_dir_all(child_root).ok();
        let run_one = |is_compiler: bool| -> Result<(), String> {
            let dst = if is_compiler { &comp_dir } else { &boot_dir };
            if (is_compiler && comp_ready) || (!is_compiler && boot_ready) {
                return Ok(());
            }
            if dst.exists() {
                return Err(format!("incomplete or stale output: {}", dst.display()));
            }
            let mut cmd = Command::new(&gen_next_bin);
            cmd.current_dir(&repo)
                .env("TMPDIR", &tmp_dir)
                .env("AUTO_PLAN_ARTIFACTS", cache_root)
                .env("ACE_GEN_NEXT_CACHE_DIR", &gen_next_cache)
                .env("ACE_AAC_COLLECTIONS_LIB", &coll_lib)
                .env("ACE_AAC_TEXT_LIB", &text_lib)
                .env("ACE_AAC_SCHED_LIB", &sched_lib)
                .env("ACE_LINUX_ELF_LINKER", &ld_lld)
                .args([
                    "--target",
                    "linux-arm64",
                    parent_dir.to_str().unwrap(),
                    dst.to_str().unwrap(),
                    budget,
                ]);
            if is_compiler {
                cmd.arg("--compiler-entry");
            }
            run_checked(
                &mut cmd,
                &format!(
                    "gen-next {gen_name} {}",
                    if is_compiler { "compile" } else { "boot" }
                ),
            )?;
            Ok(())
        };
        std::thread::scope(|s| {
            let h1 = s.spawn(|| run_one(true));
            let h2 = s.spawn(|| run_one(false));
            h1.join().expect("compile thread panicked")?;
            h2.join().expect("boot thread panicked")?;
            Ok(())
        })
    };

    let gen2_root = out_dir.join("gen2");
    let gen3_root = out_dir.join("gen3");
    run_gen_next_pair(&gen1_dir, &gen2_root, "gen2", "aac1054-gen2.exe", "1200")?;
    run_gen_next_pair(
        &gen2_root.join("compile"),
        &gen3_root,
        "gen3",
        "aac1054-gen3.exe",
        "3600",
    )?;

    // 3. Audit 0-byte raw ELF64 diff (Gen2 == Gen3) & ELF64 runtime safety.
    let g1_comp_bytes = fs::read(gen1_dir.join(COMPILE_EXE)).map_err(|e| e.to_string())?;
    let g1_boot_bytes = fs::read(gen1_dir.join(GEN1_EXE)).map_err(|e| e.to_string())?;
    let g2_comp_bytes =
        fs::read(gen2_root.join("compile").join(COMPILE_EXE)).map_err(|e| e.to_string())?;
    let g3_comp_bytes =
        fs::read(gen3_root.join("compile").join(COMPILE_EXE)).map_err(|e| e.to_string())?;
    let g2_boot_bytes =
        fs::read(gen2_root.join("boot/aac1054-gen2.exe")).map_err(|e| e.to_string())?;
    let g3_boot_bytes =
        fs::read(gen3_root.join("boot/aac1054-gen3.exe")).map_err(|e| e.to_string())?;
    let g2_comp_abc = fs::read(gen2_root.join("compile/s.abc")).map_err(|e| e.to_string())?;
    let g3_comp_abc = fs::read(gen3_root.join("compile/s.abc")).map_err(|e| e.to_string())?;
    let g2_boot_abc = fs::read(gen2_root.join("boot/s.abc")).map_err(|e| e.to_string())?;
    let g3_boot_abc = fs::read(gen3_root.join("boot/s.abc")).map_err(|e| e.to_string())?;

    if g2_comp_bytes != g3_comp_bytes {
        return Err("Gen2 vs Gen3 Compiler ELF64 raw bytes differ!".into());
    }
    if g2_boot_bytes != g3_boot_bytes {
        return Err("Gen2 vs Gen3 Boot ELF64 raw bytes differ!".into());
    }
    if g2_comp_abc != g3_comp_abc {
        return Err("Gen2 vs Gen3 Compiler s.abc bytes differ!".into());
    }
    if g2_boot_abc != g3_boot_abc {
        return Err("Gen2 vs Gen3 Boot s.abc bytes differ!".into());
    }
    verify_declared_gen0_host_elf_runtime(&g1_comp_bytes)
        .map_err(|e| format!("Gen1 compile ELF64 audit: {e}"))?;
    for (label, bytes) in [
        ("Gen1 boot", &g1_boot_bytes),
        ("Gen2 boot", &g2_boot_bytes),
        ("Gen2 compile", &g2_comp_bytes),
        ("Gen3 boot", &g3_boot_bytes),
        ("Gen3 compile", &g3_comp_bytes),
    ] {
        verify_declared_elf_runtime(bytes)
            .map_err(|e| format!("{label} ELF64 runtime audit: {e}"))?;
    }

    let g1_comp_sha = sha256_hex(&g1_comp_bytes);
    let g2_comp_sha = sha256_hex(&g2_comp_bytes);
    let g3_comp_sha = sha256_hex(&g3_comp_bytes);

    // 4. Relocated standalone execution of Boot (1713488671) & Compiler (4 probes).
    let reloc_dir = out_dir.join("relocated");
    if reloc_dir.exists() {
        fs::remove_dir_all(&reloc_dir).ok();
    }
    fs::create_dir_all(&reloc_dir).map_err(|e| format!("mkdir {}: {e}", reloc_dir.display()))?;
    let expected_boot = expected_boot_reduction();
    for (label, src) in [
        ("boot-gen1", gen1_dir.join(GEN1_EXE)),
        ("boot-gen2", gen2_root.join("boot/aac1054-gen2.exe")),
        ("boot-gen3", gen3_root.join("boot/aac1054-gen3.exe")),
    ] {
        let dst = reloc_dir.join(label);
        fs::copy(&src, &dst).map_err(|e| format!("copy {label}: {e}"))?;
        let code = run_gen1_boot(&dst)?;
        if code != expected_boot {
            return Err(format!(
                "relocated {label} exited {code}, expected {expected_boot}"
            ));
        }
    }

    let mut probe_sha_by_tag: BTreeMap<String, String> = BTreeMap::new();
    let mut probe_rows_by_gen: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (gen_label, src, comp_bytes) in [
        ("gen1", gen1_dir.join(COMPILE_EXE), &g1_comp_bytes),
        (
            "gen2",
            gen2_root.join("compile").join(COMPILE_EXE),
            &g2_comp_bytes,
        ),
        (
            "gen3",
            gen3_root.join("compile").join(COMPILE_EXE),
            &g3_comp_bytes,
        ),
    ] {
        let dst = reloc_dir.join(format!("compile-{gen_label}"));
        fs::copy(&src, &dst).map_err(|e| format!("copy compile-{gen_label}: {e}"))?;
        let comp_b3 = blake3::hash(comp_bytes).to_hex().to_string();
        let mut gen_rows = Vec::new();
        for (tag, prog, val) in PROBES {
            let (_abc, abc_sha, abc_b3) = run_relocated_probe(
                &dst,
                &abc_av_run_bin,
                &reloc_dir.join(format!("probes-{gen_label}")),
                tag,
                prog,
                val,
            )?;
            if let Some(prev) = probe_sha_by_tag.get(tag) {
                if prev != &abc_sha {
                    return Err(format!(
                        "probe {tag} ABC diverged on {gen_label}: {abc_sha} != {prev}"
                    ));
                }
            } else {
                probe_sha_by_tag.insert(tag.to_owned(), abc_sha);
            }
            let src_sha = sha256_hex(prog.as_bytes());
            let oracle_sha = sha256_hex(format!("value={val}\n").as_bytes());
            gen_rows.push(json!({
                "case": format!("probe/{tag}.at"),
                "check": "cl.probe",
                "status": "PASS",
                "phase": "run",
                "channel": "value",
                "source_sha256": src_sha,
                "oracle_sha256": oracle_sha,
                "evidence": {
                    "compiler_blake3": comp_b3,
                    "executable_blake3": abc_b3,
                    "scalar_trap_native_reason": "",
                }
            }));
        }
        probe_rows_by_gen.insert(gen_label.to_owned(), gen_rows);
    }

    // 5. 3-Gen Direct-AAC Pure Auto Generator Build + 5-Module Frontend Regeneration + 1B Tamper.
    let gen_root = out_dir.join("generator");
    fs::create_dir_all(&gen_root).ok();
    let aac_request = build_request("aac", &grammar_src, &[]);
    let mut gen_entries: BTreeMap<String, Value> = BTreeMap::new();
    let mut gen3_bin_path = PathBuf::new();
    let mut gen_bin_bytes: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (gen_label, comp_dir, comp_sha) in [
        ("gen1", gen1_dir.clone(), &g1_comp_sha),
        ("gen2", gen2_root.join("compile"), &g2_comp_sha),
        ("gen3", gen3_root.join("compile"), &g3_comp_sha),
    ] {
        let gdir = gen_root.join(gen_label);
        let (bin_path, bin_sha) = build_pure_auto_generator_for_gen(
            gen_label,
            &repo,
            &ap_root,
            &gen_next_bin,
            &comp_dir,
            &gdir,
            &coll_lib,
            &text_lib,
            &sched_lib,
            &ld_lld,
            &tmp_dir,
            cache_root,
            &gen_source_sha,
        )?;
        let raw_bin =
            fs::read(&bin_path).map_err(|e| format!("read {}: {e}", bin_path.display()))?;
        gen_bin_bytes.insert(gen_label.to_owned(), raw_bin);
        if gen_label == "gen3" {
            gen3_bin_path = bin_path.clone();
        }
        let emitted_raw = run_generator_emit(&bin_path, &gdir.join("req-aac.txt"), &aac_request)?;
        let emitted_mods = parse_emitted_modules(&emitted_raw)?;
        let emit_dir = gdir.join("emitted/aac");
        fs::create_dir_all(&emit_dir).ok();
        let mut emitted_hashes = BTreeMap::new();
        for file in FRONTEND_FIVE_MODULES {
            let body = emitted_mods
                .get(file)
                .ok_or_else(|| format!("{gen_label} missing emitted {file}"))?;
            fs::write(emit_dir.join(file), body)
                .map_err(|e| format!("write {gen_label}/{file}: {e}"))?;
            emitted_hashes.insert(file.to_owned(), sha256_hex(body.as_bytes()));
        }
        let combined = canonical_map_sha256(&emitted_hashes);
        let locked_match = emitted_hashes == locked_aac_map;
        if !locked_match {
            return Err(format!(
                "{gen_label} emitted 5 modules disagree with locked aac fixtures!"
            ));
        }
        gen_entries.insert(
            gen_label.to_owned(),
            json!({
                "generation": gen_label,
                "compiler_exe_sha256": comp_sha,
                "generator_exe_sha256": bin_sha,
                "generator_build_path": DIRECT_AAC_GENERATOR_BUILD_PATH,
                "profile": "aac",
                "emitted_modules": emitted_hashes,
                "combined_emitted_sha256": combined,
                "locked_match": locked_match,
            }),
        );
    }
    if gen_bin_bytes["gen2"] != gen_bin_bytes["gen3"] {
        return Err("Gen2 vs Gen3 direct-AAC auto-parser-auto.elf raw bytes differ!".into());
    }

    // Multi-profile summary (all 8 locked configs = 40/40 files) via Gen3 generator.
    let mut multi_profile_summary = BTreeMap::new();
    for (config_name, profile_name, overlay_opt) in EIGHT_CONFIGS {
        let mut ovs = Vec::new();
        if let Some(ov_name) = overlay_opt {
            let ov_path = repo.join(format!("grammars/overlays/{ov_name}.at"));
            ovs.push(
                fs::read_to_string(&ov_path)
                    .map_err(|e| format!("read {}: {e}", ov_path.display()))?,
            );
        }
        let ov_refs: Vec<&str> = ovs.iter().map(String::as_str).collect();
        let req = build_request(profile_name, &grammar_src, &ov_refs);
        let raw = run_generator_emit(
            &gen3_bin_path,
            &gen_root.join(format!("req-{config_name}.txt")),
            &req,
        )?;
        let mods = parse_emitted_modules(&raw)?;
        let locked_cfg = fixture_profile_files(config_name)?;
        let locked_map: BTreeMap<String, String> = locked_cfg
            .iter()
            .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
            .collect();
        let emit_map: BTreeMap<String, String> = mods
            .iter()
            .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
            .collect();
        if emit_map != locked_map {
            return Err(format!(
                "multi-profile {config_name} emitted 5 modules disagree with locked fixtures!"
            ));
        }
        multi_profile_summary.insert(config_name.to_owned(), canonical_map_sha256(&emit_map));
    }
    if multi_profile_summary.len() != M4_LOCKED_PROFILES.len() {
        return Err("multi_profile_summary count mismatch".into());
    }

    // 1-byte grammar tamper negative control: mutate 1 ASCII byte inside a quoted grammar literal.
    let gbytes = grammar_src.as_bytes();
    let offset = (1..gbytes.len())
        .find(|&i| gbytes[i - 1] == b'"' && gbytes[i].is_ascii_lowercase())
        .ok_or("no ASCII quoted token found in grammars/auto-source.at")?;
    let mut tampered_bytes = gbytes.to_vec();
    tampered_bytes[offset] = if tampered_bytes[offset] == b'z' {
        b'a'
    } else {
        tampered_bytes[offset] + 1
    };
    let tampered_grammar =
        String::from_utf8(tampered_bytes).map_err(|e| format!("tampered UTF-8: {e}"))?;
    let tampered_grammar_sha = sha256_hex(tampered_grammar.as_bytes());
    let tampered_req = build_request("aac", &tampered_grammar, &[]);
    let tampered_out = run_generator_emit(
        &gen3_bin_path,
        &gen_root.join("req-tamper.txt"),
        &tampered_req,
    )?;
    let tamper_digest = match parse_emitted_modules(&tampered_out) {
        Ok(mods) => {
            let map: BTreeMap<String, String> = mods
                .iter()
                .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
                .collect();
            canonical_map_sha256(&map)
        }
        Err(_) if tampered_out.starts_with("ERR ") => format!("ERR:{}", tampered_out.trim()),
        Err(err) => return Err(err),
    };
    let tamper_detected = tamper_digest != locked_aac_combined && !tamper_digest.is_empty();
    if !tamper_detected {
        return Err("1-byte grammar tamper was NOT detected!".into());
    }

    let frontend_receipt_doc = json!({
        "schema": FrontendGenReceipt::SCHEMA,
        "auto_parser_commit": ap_commit,
        "generator_source_files": gen_source_map,
        "generator_source_sha256": gen_source_sha,
        "grammar_source_sha256": grammar_sha,
        "locked_modules_sha256": locked_aac_map,
        "locked_combined_sha256": locked_aac_combined,
        "gen1": gen_entries["gen1"],
        "gen2": gen_entries["gen2"],
        "gen3": gen_entries["gen3"],
        "multi_profile_summary": multi_profile_summary,
        "tamper_control": {
            "mutated_offset": offset as u64,
            "clean_grammar_sha256": grammar_sha,
            "tampered_grammar_sha256": tampered_grammar_sha,
            "clean_digest": locked_aac_combined,
            "tamper_digest": tamper_digest,
            "tamper_detected": tamper_detected,
        }
    });
    let frontend_receipt_path = out_dir.join("frontend-gen-receipt.json");
    let frontend_receipt_text = serde_json::to_string_pretty(&frontend_receipt_doc).unwrap() + "\n";
    fs::write(&frontend_receipt_path, &frontend_receipt_text)
        .map_err(|e| format!("write {}: {e}", frontend_receipt_path.display()))?;
    let parsed_fe = FrontendGenReceipt::parse_json(&frontend_receipt_text)?;
    verify_three_gen_frontend_receipts(
        &parsed_fe,
        Some([&g1_comp_sha, &g2_comp_sha, &g3_comp_sha]),
        Some(&grammar_sha),
        Some(&locked_aac_map),
    )
    .map_err(|r| format!("frontend-gen self-verify failed: {} {}", r.code, r.detail))?;

    // 6. Prepare 1093 foreign providers (`f0_text`, `parity1093_c`) and run 3-Gen Full 752-Row CL Replay (`reused = 0`).
    let foreign_dir = out_dir.join("foreign");
    let providers_root = foreign_dir.join("w1_ref/providers");
    let approval_path = foreign_dir.join("w1_approved.json");
    if !(providers_root.is_dir() && approval_path.is_file()) {
        fs::create_dir_all(&foreign_dir).ok();
        let mut fbuild = Command::new("cargo");
        fbuild
            .current_dir(&repo)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .args([
                "build",
                "--offline",
                "--locked",
                "-p",
                "ace-av",
                "--example",
                "ace-linux-foreign-prep",
                "-p",
                "ace-aac-gen1-conformance",
                "--example",
                "m6-foreign-admission",
            ]);
        run_checked(&mut fbuild, "cargo build 1093 foreign prep tools")?;
        let py_code = format!(
            "import os, sys; from pathlib import Path; sys.path.insert(0, 'scripts'); import m6_c1_workload_cost as c1; c1.prepare_1093_providers(Path({:?}), dict(os.environ))",
            foreign_dir.to_str().unwrap()
        );
        let mut py = Command::new("python3");
        py.current_dir(&repo)
            .env("TMPDIR", &tmp_dir)
            .env("AUTO_PLAN_ARTIFACTS", cache_root)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .args(["-B", "-c", &py_code]);
        run_checked(&mut py, "prepare_1093_providers")?;
    }

    let cl_dir = out_dir.join("cl");
    fs::create_dir_all(&cl_dir).ok();
    let cl_manifest_path = cl_dir.join("cl-corpus-manifest.json");
    if !cl_manifest_path.is_file() {
        let mut freeze_cmd = full_cl_command();
        freeze_cmd
            .current_dir(&repo)
            .env("TMPDIR", &tmp_dir)
            .env("AUTO_PLAN_ARTIFACTS", cache_root)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .env("AAC1054_CL_OUT", &cl_dir)
            .args([
                "test",
                "--offline",
                "--locked",
                "-p",
                "auto-test-cases",
                "--lib",
                "ac_gen1::tests::gen1_cl_corpus_freeze",
                "--",
                "--ignored",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ]);
        run_checked(&mut freeze_cmd, "gen1_cl_corpus_freeze")?;
    }
    let cl_manifest_text = fs::read_to_string(&cl_manifest_path)
        .map_err(|e| format!("read {}: {e}", cl_manifest_path.display()))?;
    let cl_required = RequiredCorpus::parse_json(&cl_manifest_text)?;

    let run_cl_for_gen = |gen_label: &str, prep_dir: &Path| -> Result<(), String> {
        let receipt_path = cl_dir.join(format!("{gen_label}-cl-receipt.json"));
        let rows_path = cl_dir.join(format!("{gen_label}-cl-rows.jsonl"));
        let validate = || validate_cl_producer(gen_label, prep_dir, &receipt_path, &cl_required);
        if receipt_path.exists() || rows_path.exists() {
            validate()?;
            eprintln!("[m7-c1] {gen_label} CL receipt already valid and compiler-bound");
            return Ok(());
        }
        let mut cmd = full_cl_command();
        if gen_label != "gen1" {
            cmd.env("AAC1054_CL_BOOT_DIR", out_dir.join(gen_label).join("boot"));
        }
        cmd.current_dir(&repo)
            .env("TMPDIR", &tmp_dir)
            .env("AUTO_PLAN_ARTIFACTS", cache_root)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .env("ACE_AAC_COLLECTIONS_LIB", &coll_lib)
            .env("ACE_AAC_TEXT_LIB", &text_lib)
            .env("ACE_AAC_SCHED_LIB", &sched_lib)
            .env("ACE_LINUX_ELF_LINKER", &ld_lld)
            .env("ACE_AV_PROVIDER_ROOT", &providers_root)
            .env("ACE_GEN1_FOREIGN_APPROVAL", &approval_path)
            .env("AAC1053_GEN1_DIR", prep_dir)
            .env("AAC1054_CL_OUT", &cl_dir)
            .env("AAC1054_CL_GENERATION", gen_label)
            .args([
                "test",
                "--offline",
                "--locked",
                "-p",
                "auto-test-cases",
                "--lib",
                "ac_gen1::tests::gen1_cl_matrix_replay",
                "--",
                "--ignored",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ]);
        let (stdout, stderr) =
            run_checked_io(&mut cmd, &format!("gen1_cl_matrix_replay ({gen_label})"))?;
        let witness =
            format!("{gen_label} CL receipt denominator=752 rows=821 reused=0 executed=752 ");
        let summary = stderr
            .lines()
            .find(|line| line.starts_with(&witness))
            .filter(|_| parse_test_passed_count(&stdout) == 1)
            .ok_or_else(|| format!("missing clean full CL run for {gen_label}: {stderr}"))?;
        eprintln!("[m7-c1] {summary}");
        validate()
    };
    run_cl_for_gen("gen1", &gen1_dir)?;
    std::thread::scope(|s| {
        let h2 = s.spawn(|| run_cl_for_gen("gen2", &gen2_root.join("compile")));
        let h3 = s.spawn(|| run_cl_for_gen("gen3", &gen3_root.join("compile")));
        h2.join().expect("gen2 CL thread panicked")?;
        h3.join().expect("gen3 CL thread panicked")?;
        Ok::<(), String>(())
    })?;

    // Verify 821/821 row-by-row 0-diff parity across Gen1, Gen2, Gen3.
    let rows1 = cl::read(&cl_dir, "gen1")?;
    let rows2 = cl::read(&cl_dir, "gen2")?;
    let rows3 = cl::read(&cl_dir, "gen3")?;
    if rows1.len() != rows2.len() || rows2.len() != rows3.len() {
        return Err(format!(
            "CL row count mismatch: gen1={} gen2={} gen3={}",
            rows1.len(),
            rows2.len(),
            rows3.len()
        ));
    }
    let mut status_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut python_gaps = 0usize;
    let mut amp_eval_macro_pass = 0usize;
    let mut row_diffs = 0usize;
    for idx in 0..rows1.len() {
        let (r1, r2, r3) = (&rows1[idx], &rows2[idx], &rows3[idx]);
        let key_eq = |k: &str| r1[k] == r2[k] && r2[k] == r3[k];
        if !key_eq("case")
            || !key_eq("check")
            || !key_eq("status")
            || !key_eq("phase")
            || !key_eq("gap_code")
            || !key_eq("code")
            || !key_eq("channel")
            || !key_eq("source_sha256")
            || !key_eq("oracle_sha256")
        {
            row_diffs += 1;
        }
        let st = r1["status"].as_str().unwrap_or("").to_owned();
        *status_counts.entry(st.clone()).or_default() += 1;
        if st == "named_gap"
            && (r1["gap_code"].as_str() == Some("AC-SCOPE-PYTHON")
                || r1["case_file"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with("python-"))
        {
            python_gaps += 1;
        }
        if r1["case_file"].as_str() == Some("evaluation-macros.case.ad") && st == "PASS" {
            amp_eval_macro_pass += 1;
        }
    }
    if row_diffs != 0 {
        return Err(format!(
            "3-gen CL row-by-row parity had {row_diffs} diff(s)!"
        ));
    }
    let cl_parity_doc = json!({
        "schema": "m7.c1.three-gen-cl-parity/1",
        "rows_total": rows1.len(),
        "required_rows": cl_required.denominator(),
        "row_diffs": row_diffs,
        "status_counts": status_counts,
        "python_named_gaps": python_gaps,
        "evaluation_macros_pass": amp_eval_macro_pass,
        "gen1_receipt_sha256": sha256_file(&cl_dir.join("gen1-cl-receipt.json"))?,
        "gen2_receipt_sha256": sha256_file(&cl_dir.join("gen2-cl-receipt.json"))?,
        "gen3_receipt_sha256": sha256_file(&cl_dir.join("gen3-cl-receipt.json"))?,
        "gen1_rows_sha256": sha256_file(&cl_dir.join("gen1-cl-rows.jsonl"))?,
        "gen2_rows_sha256": sha256_file(&cl_dir.join("gen2-cl-rows.jsonl"))?,
        "gen3_rows_sha256": sha256_file(&cl_dir.join("gen3-cl-rows.jsonl"))?,
    });
    fs::write(
        out_dir.join("three-gen-cl-parity.json"),
        serde_json::to_string_pretty(&cl_parity_doc).unwrap() + "\n",
    )
    .map_err(|e| format!("write three-gen-cl-parity.json: {e}"))?;

    // 7. Emit CS receipts (`aac-cert emit-cs`) & probe all-green CL ledgers for `aac-cert evaluate`.
    let cert_dir = out_dir.join("cert");
    fs::create_dir_all(&cert_dir).ok();
    for (gen_label, dir, abc) in [
        ("gen1", gen1_dir.clone(), gen2_root.join("compile/s.abc")),
        (
            "gen2",
            gen2_root.join("compile"),
            gen2_root.join("compile/s.abc"),
        ),
        (
            "gen3",
            gen3_root.join("compile"),
            gen3_root.join("compile/s.abc"),
        ),
    ] {
        let mut cmd = Command::new(&aac_cert_bin);
        cmd.args([
            "emit-cs",
            "--gen",
            gen_label,
            "--dir",
            dir.to_str().unwrap(),
            "--abc",
            abc.to_str().unwrap(),
            "--out",
            cert_dir
                .join(format!("{gen_label}-cs.json"))
                .to_str()
                .unwrap(),
        ]);
        run_checked(&mut cmd, &format!("aac-cert emit-cs ({gen_label})"))?;
    }

    // Write 4-probe corpus manifest & per-gen probe CL receipts for positive/negative parent gate runs.
    let probe_suite_sha = sha256_hex(b"m7-c1-relocated-4-probe-suite/1");
    let probe_manifest_rows: Vec<Value> = PROBES
        .iter()
        .map(|(tag, prog, val)| {
            json!({
                "case": format!("probe/{tag}.at"),
                "check": "cl.probe",
                "required": true,
                "source_sha256": sha256_hex(prog.as_bytes()),
                "oracle_sha256": sha256_hex(format!("value={val}\n").as_bytes()),
            })
        })
        .collect();
    let probe_manifest = json!({
        "schema": RequiredCorpus::SCHEMA,
        "suite_sha256": probe_suite_sha,
        "rows_total": probe_manifest_rows.len(),
        "denominator": probe_manifest_rows.len(),
        "rows": probe_manifest_rows,
    });
    fs::write(
        cert_dir.join("probe-manifest.json"),
        serde_json::to_string_pretty(&probe_manifest).unwrap() + "\n",
    )
    .map_err(|e| format!("write probe-manifest.json: {e}"))?;
    for (gen_label, comp_dir) in [
        ("gen1", gen1_dir.clone()),
        ("gen2", gen2_root.join("compile")),
        ("gen3", gen3_root.join("compile")),
    ] {
        let compile_manifest_b3 = blake3_file(&comp_dir.join(COMPILE_MANIFEST))?;
        let rows = &probe_rows_by_gen[gen_label];
        let doc = json!({
            "schema": "aac-cl-receipt/1",
            "generation": gen_label,
            "suite_sha256": probe_suite_sha,
            "tool_identity": {
                "compile_manifest_blake3": compile_manifest_b3,
            },
            "rows_total": rows.len(),
            "rows": rows,
        });
        fs::write(
            cert_dir.join(format!("probe-{gen_label}-cl.json")),
            serde_json::to_string_pretty(&doc).unwrap() + "\n",
        )
        .map_err(|e| format!("write probe-{gen_label}-cl.json: {e}"))?;
    }

    // Run positive `aac-cert evaluate --target linux-arm64 --frontend-gen-receipt ...` on probe CLs.
    let candidate_out = cert_dir.join("probe-candidate.json");
    let mut cert_cmd = Command::new(&aac_cert_bin);
    cert_cmd.args([
        "evaluate",
        "--target",
        "linux-arm64",
        "--manifest",
        cert_dir.join("probe-manifest.json").to_str().unwrap(),
        "--gen1",
        gen1_dir.to_str().unwrap(),
        "--gen1-cl",
        cert_dir.join("probe-gen1-cl.json").to_str().unwrap(),
        "--gen1-cs",
        cert_dir.join("gen1-cs.json").to_str().unwrap(),
        "--gen2-boot",
        gen2_root.join("boot").to_str().unwrap(),
        "--gen2-compile",
        gen2_root.join("compile").to_str().unwrap(),
        "--gen2-cl",
        cert_dir.join("probe-gen2-cl.json").to_str().unwrap(),
        "--gen2-cs",
        cert_dir.join("gen2-cs.json").to_str().unwrap(),
        "--gen3-boot",
        gen3_root.join("boot").to_str().unwrap(),
        "--gen3-compile",
        gen3_root.join("compile").to_str().unwrap(),
        "--gen3-cl",
        cert_dir.join("probe-gen3-cl.json").to_str().unwrap(),
        "--gen3-cs",
        cert_dir.join("gen3-cs.json").to_str().unwrap(),
        "--frontend-gen-receipt",
        frontend_receipt_path.to_str().unwrap(),
        "--out",
        candidate_out.to_str().unwrap(),
    ]);
    run_checked(&mut cert_cmd, "aac-cert evaluate (probe positive)")?;

    // 8. Run AMP (`ace-source-cte`) & 1338 Memory Safety (`ace-av`, `ace-native`, `auto-lang-ace-host`).
    let run_cargo_test_count = |args: &[&str], label: &str| -> Result<usize, String> {
        let mut cmd = Command::new("cargo");
        cmd.current_dir(&repo)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .args(args);
        let out = run_checked(&mut cmd, label)?;
        Ok(parse_test_passed_count(&out))
    };
    let amp_cte_passed = run_cargo_test_count(
        &["test", "--offline", "--locked", "-p", "ace-source-cte"],
        "AMP ace-source-cte",
    )?;
    let ms_av_passed = run_cargo_test_count(
        &[
            "test",
            "--offline",
            "--locked",
            "-p",
            "ace-av",
            "--test",
            "conformance",
            "plan1338_memory_safety",
        ],
        "1338 ace-av",
    )?;
    // The PE tests return early without the Windows SDK. Require the
    // original seven cases and all requests on Spark's Direct AC ELF path.
    let (stdout, stderr) = run_checked_io(
        Command::new("cargo")
            .current_dir(&repo)
            .env("CARGO_BUILD_JOBS", "4")
            .env("RUSTC_WRAPPER", "")
            .env("M35_RUNTIME_DIR", &runtime_dir)
            .env("ACE_LINUX_ELF_LINKER", &ld_lld)
            .args([
                "test",
                "--offline",
                "--locked",
                "-p",
                "ace-native",
                "--lib",
                "spark_1338",
                "--",
                "--ignored",
                "--test-threads=1",
                "--nocapture",
            ]),
        "1338 ace-native Spark",
    )?;
    let ms_native_passed = parse_test_passed_count(&stdout);
    let requests: Vec<_> = stderr
        .lines()
        .filter(|s| s.starts_with("SPARK1338 "))
        .collect();
    let count = |marker: &str| requests.iter().filter(|s| s.contains(marker)).count();
    let witnesses = [
        requests.len(),
        count(" source-reject "),
        count(" elf return "),
        count(" elf observation-reject cap=8192"),
        count("status=240 code=496 "),
    ];
    if ms_native_passed != 7 || witnesses != [142, 8, 133, 1, 1] {
        return Err(format!(
            "incomplete 1338 Spark replay: {ms_native_passed} cases, {witnesses:?}"
        ));
    }
    eprintln!("[m7-c1] 1338 Spark requests/rejects/returns/overflow/wide-exit: {witnesses:?}");
    let ms_host_passed = run_cargo_test_count(
        &[
            "test",
            "--offline",
            "--locked",
            "-p",
            "auto-lang-ace-host",
            "--test",
            "m6_inprocess_service",
        ],
        "1338 auto-lang-ace-host",
    )?;
    if (
        amp_cte_passed,
        amp_eval_macro_pass,
        ms_av_passed,
        ms_host_passed,
    ) != (57, 26, 8, 6)
    {
        return Err(format!("incomplete AMP/1338: {amp_cte_passed}+{amp_eval_macro_pass}, {ms_av_passed}+{ms_native_passed}+{ms_host_passed}"));
    }
    let amp_1338_doc = json!({
        "schema": "m7.c1.amp-1338/1",
        "amp": {
            "ace_source_cte_passed": amp_cte_passed,
            "evaluation_macros_cl_passed": amp_eval_macro_pass,
        },
        "memory_safety_1338": {
            "ace_av_passed": ms_av_passed,
            "ace_native_passed": ms_native_passed,
            "spark_requests":requests.len(),
            "spark_source_rejects":witnesses[1],
            "spark_elf_returns":witnesses[2],
            "spark_observation_rejects":witnesses[3],
            "spark_wide_exits":witnesses[4],
            "auto_lang_ace_host_passed": ms_host_passed,
            "total_passed": ms_av_passed + ms_native_passed + ms_host_passed,
        },
    });
    fs::write(
        out_dir.join("amp-1338-receipt.json"),
        serde_json::to_string_pretty(&amp_1338_doc).unwrap() + "\n",
    )
    .map_err(|e| format!("write amp-1338-receipt.json: {e}"))?;

    // 9. Write top-level source-bound `m7-c1-receipt.json`.
    let m7_c1_receipt = json!({
        "schema": "m7.c1.three-gen-receipt/1",
        "target": "aarch64-unknown-linux-gnu",
        "worker_budgets": {
            "gen1_budget_ms": 8000,
            "gen1_exec_deadline_s": 10,
            "gen2_gen3_budget_ms": 25000,
            "gen2_gen3_exec_deadline_s": 30,
            "rationale": "Cranelift-compiled static ELF64 Gen2/Gen3 run ~4x slower than rustc -O3 Gen1 on 150KB pure-Auto std.json graft cases (~13-14s)"
        },
        "inputs": {
            "compile_fingerprint": fp_compile,
            "boot_fingerprint": fp_boot,
            "cargo_lock_sha256": cargo_lock_sha,
            "auto_parser_commit": ap_commit,
            "generator_source_sha256": gen_source_sha,
            "grammar_source_sha256": grammar_sha,
            "locked_aac_combined_sha256": locked_aac_combined,
        },
        "outputs": {
            "gen1_compile_sha256": g1_comp_sha,
            "gen1_boot_sha256": sha256_hex(&g1_boot_bytes),
            "gen2_compile_sha256": g2_comp_sha,
            "gen3_compile_sha256": g3_comp_sha,
            "gen2_boot_sha256": sha256_hex(&g2_boot_bytes),
            "gen3_boot_sha256": sha256_hex(&g3_boot_bytes),
            "gen2_compile_abc_sha256": sha256_hex(&g2_comp_abc),
            "gen3_compile_abc_sha256": sha256_hex(&g3_comp_abc),
            "gen2_boot_abc_sha256": sha256_hex(&g2_boot_abc),
            "gen3_boot_abc_sha256": sha256_hex(&g3_boot_abc),
            "gen2_gen3_compile_zero_byte_diff": g2_comp_bytes == g3_comp_bytes,
            "gen2_gen3_boot_zero_byte_diff": g2_boot_bytes == g3_boot_bytes,
            "expected_boot_exit": expected_boot,
            "relocated_probe_abc_sha256": probe_sha_by_tag,
            "frontend_gen_receipt_sha256": sha256_file(&frontend_receipt_path)?,
            "three_gen_cl_parity_sha256": sha256_file(&out_dir.join("three-gen-cl-parity.json"))?,
            "amp_1338_receipt_sha256": sha256_file(&out_dir.join("amp-1338-receipt.json"))?,
            "probe_candidate_sha256": sha256_file(&candidate_out)?,
        },
        "elapsed_s": t_total.elapsed().as_secs_f64(),
    });
    fs::write(
        out_dir.join("m7-c1-receipt.json"),
        serde_json::to_string_pretty(&m7_c1_receipt).unwrap() + "\n",
    )
    .map_err(|e| format!("write m7-c1-receipt.json: {e}"))?;

    write_new(
        &out_dir.join(generator::INVENTORY),
        &generator::inventory(&out_dir)?,
    )?;
    println!(
        "M7-C1 three-gen preparation complete in {:.2}s -> {}",
        t_total.elapsed().as_secs_f64(),
        out_dir.display()
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_dir: Option<PathBuf> = None;
    let mut fresh = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --out requires a path");
                    std::process::exit(2);
                }
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--fresh" => {
                fresh = true;
                i += 1;
            }
            "--help" | "-h" => {
                println!("usage: prepare_m7_c1_three_gen [--out <abs-dir>] [--fresh]");
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    let out = out_dir.unwrap_or_else(|| {
        if let Some(p) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
            PathBuf::from(p).join("m7-c1")
        } else {
            auto_lang_root().join("target/m7-c1")
        }
    });
    let handle = std::thread::Builder::new()
        .name("prepare-m7-c1".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || run_prepare(out, fresh))
        .expect("spawn prep thread");
    match handle.join().expect("prep thread panicked") {
        Ok(()) => {}
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "explicit V02 audit of three complete CL ledgers, without issuing a candidate"]
    fn verify_full_cl_replays() {
        let dir = PathBuf::from(std::env::var_os("M7_C1_DIR").expect("set M7_C1_DIR")).join("cl");
        for label in ["gen1", "gen2", "gen3"] {
            cl::read(&dir, label).unwrap();
        }
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    #[ignore = "explicit V01; requires the complete prepared M7_C1_DIR"]
    fn reject_relocated_preparation_without_writes() {
        let original = PathBuf::from(std::env::var_os("M7_C1_DIR").expect("set M7_C1_DIR"));
        let tmp = PathBuf::from(
            std::env::var_os("AUTO_PLAN_ARTIFACTS").expect("set AUTO_PLAN_ARTIFACTS"),
        )
        .join(format!("m7-relocated-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let copy = tmp.join("copy");
        assert!(Command::new("cp")
            .args(["-a", "--"])
            .arg(&original)
            .arg(&copy)
            .status()
            .unwrap()
            .success());
        let marker: Value =
            serde_json::from_slice(&fs::read(copy.join("preparation-inputs.json")).unwrap())
                .unwrap();
        let source = marker["generator_source_sha256"].as_str().unwrap();
        let stamp = || {
            fs::metadata(copy.join("m7-c1-receipt.json"))
                .unwrap()
                .modified()
                .unwrap()
        };
        let before = stamp();
        for fresh in [false, true] {
            let err = preflight(&copy, &marker, fresh, source).unwrap_err();
            assert!(err.contains("stale CL producer: gen1"), "{err}");
            assert_eq!(stamp(), before);
        }
        generator::check_inventory(&copy).unwrap();
        fs::remove_dir_all(tmp).unwrap();
    }

    // These are fixture consumers. They never start a build or touch the
    // production outputs. Run explicitly against the empty-root test pair.
    fn run(case: &str, modify: impl FnOnce(&Path), expected: &str) {
        let root = PathBuf::from(
            std::env::var_os("AUTO_PLAN_ARTIFACTS").expect("set AUTO_PLAN_ARTIFACTS"),
        );
        let seed = root.join("seed");
        let valid = root.join("valid");
        let dir = root.join(format!("v01-{}-{case}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let (_, _, source) = load_generator_sources(&auto_parser_root()).unwrap();
        let copy = |name: &str| {
            fs::copy(valid.join(name), dir.join(name)).unwrap();
        };
        for name in ["generator-build.json", "s.abc", "auto-parser-auto.elf"] {
            copy(name);
        }
        fs::create_dir(dir.join("apa-project")).unwrap();
        for name in PURE_AUTO_GENERATOR_FILES {
            copy(&format!("apa-project/{name}"));
        }
        let binding = generator::metadata("gen1", &seed, &dir, &source).unwrap();
        write_new(&dir.join(generator::BINDING), &binding).unwrap();
        assert_eq!(
            generator::verify("gen1", &seed, &dir, &source).unwrap(),
            sha256_file(&valid.join("auto-parser-auto.elf")).unwrap()
        );
        modify(&dir);
        let err = generator::verify("gen1", &seed, &dir, &source).unwrap_err();
        assert!(err.contains(expected), "{case}: {err}");
        fs::remove_dir_all(dir).unwrap();
    }

    fn change(path: &Path, key: &str, value: Value) {
        let mut receipt: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(receipt.get(key).is_some());
        receipt[key] = value;
        fs::write(path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    }

    macro_rules! bad_field {
        ($case:ident,$key:literal,$value:expr) => {
            #[test]
            #[ignore = "explicit V01, requires real seed and generator fixtures"]
            fn $case() {
                run(
                    stringify!($case),
                    |d| change(&d.join("generator-build.json"), $key, json!($value)),
                    $key,
                );
            }
        };
    }
    bad_field!(wrong_parent, "compiler_exe_sha256", "wrong");
    bad_field!(wrong_path, "build_path", "rustc");
    bad_field!(wrong_target, "target", "x86_64");
    bad_field!(wrong_bridge, "bridge_digest", "wrong");
    bad_field!(wrong_elf, "elf_sha256", "wrong");
    bad_field!(wrong_source, "generator_source_sha256", "wrong");
    bad_field!(wrong_audit, "static_elf_audit", false);
    bad_field!(fallback, "ace_core_invoked", true);

    #[test]
    #[ignore = "explicit V01, requires real seed and generator fixtures"]
    fn wrong_parser_lock() {
        run(
            "lock",
            |d| {
                change(
                    &d.join(generator::BINDING),
                    "auto_parser_commit",
                    json!("stale"),
                )
            },
            "binding",
        );
    }
    #[test]
    #[ignore = "explicit V01, requires real seed and generator fixtures"]
    fn wrong_generation() {
        run(
            "generation",
            |d| change(&d.join(generator::BINDING), "generation", json!("gen2")),
            "binding",
        );
    }
    #[test]
    #[ignore = "explicit V01, requires real seed and generator fixtures"]
    fn missing_artifact() {
        run(
            "missing",
            |d| fs::remove_file(d.join("auto-parser-auto.elf")).unwrap(),
            "auto-parser-auto.elf",
        );
    }
    #[test]
    #[ignore = "explicit V01, requires real seed and generator fixtures"]
    fn tampered_elf() {
        run(
            "tamper",
            |d| {
                let path = d.join("auto-parser-auto.elf");
                let mut bytes = fs::read(&path).unwrap();
                bytes[0] ^= 1;
                fs::write(&path, bytes).unwrap();
            },
            "ELF audit",
        );
    }

    #[test]
    fn reject_modified_or_partial_tree_even_with_valid_input_marker() {
        let root = std::env::temp_dir().join(format!("m7-c1-inventory-{}", std::process::id()));
        let inputs = json!({"source":"test"});
        preflight(&root, &inputs, false, "test").unwrap();
        let guard = root.join("guard");
        fs::write(&guard, "before").unwrap();
        assert!(preflight(&root, &inputs, false, "test").is_err());
        write_new(
            &root.join(generator::INVENTORY),
            &generator::inventory(&root).unwrap(),
        )
        .unwrap();
        generator::check_inventory(&root).unwrap();
        fs::create_dir(root.join("unknown")).unwrap();
        for fresh in [false, true] {
            assert!(preflight(&root, &inputs, fresh, "test")
                .unwrap_err()
                .contains("unknown preparation contents"));
            assert!(root.join("unknown").is_dir());
        }
        fs::remove_dir(root.join("unknown")).unwrap();
        fs::write(&guard, "changed").unwrap();
        assert!(preflight(&root, &inputs, true, "test").is_err());
        assert_eq!(fs::read_to_string(&guard).unwrap(), "changed");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn protect_nonempty_root() {
        let root = std::env::temp_dir().join(format!("m7-c1-conflict-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let guard = root.join("external");
        fs::write(&guard, "original").unwrap();
        for fresh in [false, true] {
            let err = preflight(&root, &json!({}), fresh, "source").unwrap_err();
            assert!(err.contains("unknown preparation root"), "{err}");
            assert_eq!(fs::read_to_string(&guard).unwrap(), "original");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
