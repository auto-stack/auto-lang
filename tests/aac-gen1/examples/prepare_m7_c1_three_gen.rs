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
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program, SemanticView,
};
use ace_aac_gen1_conformance::certification::{
    canonical_map_sha256, evaluate_corpus_ledger, verify_three_gen_frontend_receipts, CorpusLedger,
    FrontendGenReceipt, RequiredCorpus, FRONTEND_FIVE_MODULES, PURE_AUTO_GENERATOR_FILES,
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
use ace_core::source::adapter::{emit_resolved_packages_parts_profile, RUNTIME_TEXT_CAPABILITY};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::resolve::resolve_with;
use ace_core::source::typecheck::typecheck_with;
use ace_core::source::SourceProfile;
use ace_core::verify::verify_auto_language;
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
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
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
    out_dir: &Path,
    gen_files: &[(String, String)],
    combined_source_sha256: &str,
) -> Result<(PathBuf, String), String> {
    let exe_path = out_dir.join(format!("auto-parser-auto-{gen_label}"));
    let manifest_path = out_dir.join("generator-build.json");
    if exe_path.is_file() && manifest_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if val.get("generator_source_sha256").and_then(|v| v.as_str())
                    == Some(combined_source_sha256)
                {
                    if let Ok(bin_sha) = sha256_file(&exe_path) {
                        if val.get("binary_sha256").and_then(|v| v.as_str())
                            == Some(bin_sha.as_str())
                        {
                            eprintln!(
                                "[m7-c1] generator {gen_label} up-to-date: {} ({})",
                                exe_path.display(),
                                &bin_sha[..16]
                            );
                            return Ok((exe_path, bin_sha));
                        }
                    }
                }
            }
        }
    }

    let step = Instant::now();
    let mut inputs = Vec::with_capacity(gen_files.len() + 1);
    for (file, src) in gen_files {
        let id = file.strip_suffix(".at").unwrap_or(file).to_owned();
        inputs.push(PackageModuleInput {
            package: "app".to_owned(),
            version: "0.1.0".to_owned(),
            id,
            source: src.clone(),
            provider: None,
        });
    }
    let anchor_src = "\
use app.grammar_frontend_gen.inspect_grammar_and_overlays
use app.grammar_frontend_gen.generate_aace_frontend_from_sources
use app.grammar_frontend_gen.gx_sha256_str
use app.grammar_frontend_gen.gx_blake3_str

fn main() Str {
    return inspect_grammar_and_overlays(\"\") + generate_aace_frontend_from_sources(\"\") + gx_sha256_str(\"\") + gx_blake3_str(\"\")
}
";
    inputs.push(PackageModuleInput {
        package: "app".to_owned(),
        version: "0.1.0".to_owned(),
        id: "main".to_owned(),
        source: anchor_src.to_owned(),
        provider: None,
    });
    let caps = vec![
        PACKAGES_CAPABILITY.to_owned(),
        RUNTIME_TEXT_CAPABILITY.to_owned(),
    ];
    let bound = bind_packages_auto(&inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
        .map_err(|d| {
            format!(
                "bind_packages_auto ({gen_label}) failed in {}: {} {}",
                d.module, d.diagnostic.code, d.diagnostic.message
            )
        })?;
    let resolved = resolve_with(&bound.program, &caps, SourceProfile::Auto).map_err(|ds| {
        ds.into_iter()
            .take(5)
            .map(|d| format!("{} {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    typecheck_with(&resolved, SourceProfile::Auto).map_err(|ds| {
        ds.into_iter()
            .take(5)
            .map(|d| format!("{} {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let parts = emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        &format!("auto_parser_auto_{gen_label}"),
        SourceProfile::Auto,
    )
    .map_err(|ds| {
        ds.into_iter()
            .take(5)
            .map(|d| format!("{} {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let checked = verify_auto_language(parts.bundle).map_err(|ds| {
        ds.into_iter()
            .take(5)
            .map(|d| format!("{} {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let view = SemanticView::from_checked(&checked).map_err(|e| format!("SemanticView: {e}"))?;
    let rust_prog = lower_language_program(&view, "main")
        .map_err(|e| format!("lower_language_program: {e}"))?;
    let exec_cfg = canonical_execution_config("release", 536_870_912, None, false, false);
    let fileset = assemble_language_file_set(
        &view,
        &rust_prog,
        &parts.input_hash,
        combined_source_sha256,
        &exec_cfg,
        "main",
    );

    let src_dir = out_dir.join("src");
    fs::create_dir_all(&src_dir).map_err(|e| format!("mkdir {}: {e}", src_dir.display()))?;
    let mut inspect_sym = String::new();
    let mut emit_sym = String::new();
    let mut sha256_sym = String::new();
    let mut blake3_sym = String::new();
    for (name, body) in &fileset.files {
        if name == "main.rs" {
            continue;
        }
        if name == "generated.rs" {
            for line in body.lines() {
                if let Some(rest) = line.strip_prefix("pub fn ") {
                    if let Some((sym_raw, _)) = rest.split_once('(') {
                        let sym = sym_raw.split('<').next().unwrap_or(sym_raw);
                        if sym.ends_with("inspect_grammar_and_overlays")
                            || sym.contains("grammar_frontend_gen__inspect_grammar_and_overlays")
                        {
                            inspect_sym = sym.to_owned();
                        } else if sym.ends_with("generate_aace_frontend_from_sources")
                            || sym.contains(
                                "grammar_frontend_gen__generate_aace_frontend_from_sources",
                            )
                        {
                            emit_sym = sym.to_owned();
                        } else if sym.ends_with("gx_sha256_str")
                            || sym.contains("grammar_frontend_gen__gx_sha256_str")
                        {
                            if sha256_sym.is_empty() || sym.contains("grammar_frontend_gen") {
                                sha256_sym = sym.to_owned();
                            }
                        } else if sym.ends_with("gx_blake3_str")
                            || sym.contains("grammar_frontend_gen__gx_blake3_str")
                        {
                            if blake3_sym.is_empty() || sym.contains("grammar_frontend_gen") {
                                blake3_sym = sym.to_owned();
                            }
                        }
                    }
                }
            }
        }
        fs::write(src_dir.join(name), body).map_err(|e| format!("write {name}: {e}"))?;
    }
    if inspect_sym.is_empty()
        || emit_sym.is_empty()
        || sha256_sym.is_empty()
        || blake3_sym.is_empty()
    {
        return Err(format!(
            "missing lowered symbols for {gen_label}: inspect={inspect_sym:?} emit={emit_sym:?}"
        ));
    }
    let main_rs = format!(
        r#"mod a2x_runtime;
mod generated;

fn main() {{
    if std::env::var_os("A2X_RT_BUDGET").is_none() {{
        std::env::set_var("A2X_RT_BUDGET", "536870912");
    }}
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {{
        eprintln!("usage: auto-parser-auto-{gen_label} <inspect|emit|sha256|blake3> <input-file>");
        std::process::exit(2);
    }}
    let input = std::fs::read_to_string(&args[2]).unwrap_or_else(|e| {{
        eprintln!("read input failed: {{e}}");
        std::process::exit(2);
    }});
    let res = match args[1].as_str() {{
        "inspect" => generated::{inspect_sym}(&input),
        "emit" => generated::{emit_sym}(&input),
        "sha256" => generated::{sha256_sym}(&input),
        "blake3" => generated::{blake3_sym}(&input),
        other => {{
            eprintln!("unknown mode: {{other}}");
            std::process::exit(2);
        }}
    }};
    match res {{
        Ok(out) => print!("{{}}", out.as_str()),
        Err(trap) => {{
            eprintln!("trap:{{trap:?}}");
            std::process::exit(1);
        }}
    }}
}}
"#
    );
    fs::write(src_dir.join("main.rs"), main_rs).map_err(|e| format!("write main.rs: {e}"))?;
    let part = out_dir.join(format!("auto-parser-auto-{gen_label}.part"));
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = Command::new(rustc);
    cmd.args(["--edition", "2021", "-C", "opt-level=1", "main.rs", "-o"])
        .arg(&part)
        .current_dir(&src_dir);
    run_checked(&mut cmd, &format!("rustc auto-parser-auto-{gen_label}"))?;
    fs::rename(&part, &exe_path).map_err(|e| format!("rename {}: {e}", exe_path.display()))?;
    let bin_sha = sha256_file(&exe_path)?;
    let build_meta = json!({
        "schema": "m7.c1.generator-build/1",
        "generation": gen_label,
        "binary": exe_path.file_name().unwrap().to_string_lossy(),
        "binary_sha256": bin_sha,
        "generator_source_sha256": combined_source_sha256,
        "elapsed_s": step.elapsed().as_secs_f64(),
    });
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&build_meta).unwrap() + "\n",
    )
    .map_err(|e| format!("write {}: {e}", manifest_path.display()))?;
    Ok((exe_path, bin_sha))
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
    let out = Command::new(bin)
        .args(["emit", req_path.to_str().unwrap()])
        .output()
        .map_err(|e| format!("run {}: {e}", bin.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{} emit failed (exit {:?}): {}",
            bin.display(),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("UTF-8 output: {e}"))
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

fn run_prepare(out_dir: PathBuf, fresh: bool) -> Result<(), String> {
    let t_total = Instant::now();
    if fresh && out_dir.exists() {
        fs::remove_dir_all(&out_dir).map_err(|e| format!("remove {}: {e}", out_dir.display()))?;
    }
    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;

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
    fs::create_dir_all(&gen1_cache).ok();
    fs::create_dir_all(&gen_next_cache).ok();
    fs::create_dir_all(&tmp_dir).ok();

    let cargo_lock_sha = sha256_file(&repo.join("Cargo.lock"))?;
    let ap_commit = git_head_sha(&ap_root)?;
    if ap_commit != AUTO_PARSER_COMMIT {
        return Err(format!(
            "auto-parser HEAD {ap_commit} != frozen AUTO_PARSER_COMMIT {AUTO_PARSER_COMMIT}"
        ));
    }
    let (gen_files, gen_source_map, gen_source_sha) = load_generator_sources(&ap_root)?;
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

    let fp_compile = compile_fingerprint().to_hex().to_string();
    let fp_boot = gen1_fingerprint().to_hex().to_string();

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
            fs::remove_dir_all(&gen1_dir).ok();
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
                fs::remove_dir_all(dst).ok();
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

    // 5. 3-Gen Pure Auto Generator Rebuild + 5-Module Frontend Regeneration + 1B Tamper.
    let gen_root = out_dir.join("generator");
    fs::create_dir_all(&gen_root).ok();
    let aac_request = build_request("aac", &grammar_src, &[]);
    let mut gen_entries: BTreeMap<String, Value> = BTreeMap::new();
    let mut gen3_bin_path = PathBuf::new();
    for (gen_label, comp_sha) in [
        ("gen1", &g1_comp_sha),
        ("gen2", &g2_comp_sha),
        ("gen3", &g3_comp_sha),
    ] {
        let gdir = gen_root.join(gen_label);
        fs::create_dir_all(&gdir).ok();
        let (bin_path, bin_sha) =
            build_pure_auto_generator_for_gen(gen_label, &gdir, &gen_files, &gen_source_sha)?;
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
                "generator_build_path": "ace-core+a2x-rust+rustc-isolated-per-gen",
                "profile": "aac",
                "emitted_modules": emitted_hashes,
                "combined_emitted_sha256": combined,
                "locked_match": locked_match,
            }),
        );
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
        Err(err) => format!("ERR:{err}"),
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
        let mut freeze_cmd = Command::new("cargo");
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
        let expected_manifest_b3 = blake3_file(&prep_dir.join(COMPILE_MANIFEST))?;
        let expected_comp_b3 =
            blake3::hash(&fs::read(prep_dir.join(COMPILE_EXE)).map_err(|e| e.to_string())?);
        if receipt_path.is_file() && rows_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&receipt_path) {
                if let Ok(ledger) = CorpusLedger::parse_json(&raw) {
                    let gen_id = match gen_label {
                        "gen1" => ace_aac_gen1_conformance::certification::GenerationId::Gen1,
                        "gen2" => ace_aac_gen1_conformance::certification::GenerationId::Gen2,
                        _ => ace_aac_gen1_conformance::certification::GenerationId::Gen3,
                    };
                    if evaluate_corpus_ledger(
                        gen_id,
                        "CL",
                        &ledger,
                        expected_comp_b3,
                        Some(&expected_manifest_b3),
                        &cl_required,
                    )
                    .is_ok()
                    {
                        eprintln!(
                            "[m7-c1] {gen_label} CL receipt already valid and compiler-bound"
                        );
                        return Ok(());
                    }
                }
            }
        }
        let mut cmd = Command::new("cargo");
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
        run_checked(&mut cmd, &format!("gen1_cl_matrix_replay ({gen_label})"))?;
        Ok(())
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
    let parse_cl_rows = |gen_label: &str| -> Result<Vec<Value>, String> {
        let p = cl_dir.join(format!("{gen_label}-cl-rows.jsonl"));
        let raw = fs::read_to_string(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
        raw.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                serde_json::from_str::<Value>(l).map_err(|e| format!("parse {gen_label} row: {e}"))
            })
            .collect()
    };
    let rows1 = parse_cl_rows("gen1")?;
    let rows2 = parse_cl_rows("gen2")?;
    let rows3 = parse_cl_rows("gen3")?;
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
    let ms_native_passed = run_cargo_test_count(
        &[
            "test",
            "--offline",
            "--locked",
            "-p",
            "ace-native",
            "--test",
            "conformance",
            "plan1338_memory_safety",
        ],
        "1338 ace-native",
    )?;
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
    let amp_1338_doc = json!({
        "schema": "m7.c1.amp-1338/1",
        "amp": {
            "ace_source_cte_passed": amp_cte_passed,
            "evaluation_macros_cl_passed": amp_eval_macro_pass,
        },
        "memory_safety_1338": {
            "ace_av_passed": ms_av_passed,
            "ace_native_passed": ms_native_passed,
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
