//! PLAN-1500 (M7 B1): Generated Frontend as AACE Default & Strict Handwritten Isolation Gate.
//!
//! Daily test discipline (F-03): ZERO reachable implicit `rustc`/`cargo` builds anywhere in this
//! test file. All native binaries are built explicitly ahead of time via:
//!   - `auto-parser`: `cargo run --offline -p auto-parser-dialect --example prepare_plan022_generator`
//!   - `auto-lang`:   `cargo run --offline -p ace-aac-syntax-conformance --example prepare_m7_frontend_closures`
//! Every test validates the source/fixture-bound `manifest.json` and fails closed if missing or stale.
//!
//! Verifies:
//! 1. Pure Auto `auto-parser-auto-native` direct-reads `.at` grammar + overlays and emits ALL 5
//!    full executable modules byte-for-byte SHA-256 identical to locked fixtures (`F-01`, dual-run
//!    determinism + 1-byte tamper detection).
//! 2. AACE default assembly (`DEFAULT_AACE_FRONTEND_CONFIG = "aac"`) AND the real AACE semantic
//!    compiler entrypoint (`semantic_modules()`) contain all 5 generated modules, ZERO of the 4
//!    handwritten syntax files (`syntax_{program,lexer,parse,grammar_data}.at`) and ZERO imports
//!    of them, while all 4 files remain physically intact on disk for RACE/reference (`F-02`).
//! 3. Missing/tampered generated module, wrong contract/codec version, swapped profile bundle,
//!    or handwritten substitution fails closed with zero silent fallback.
//! 4. Previously locked debts verified on prebuilt generated-frontend closures:
//!    - `D-M4-1454-LOCKED-PROFILE-SUBSET`: Calendar 7-send (`component-selectday/main.at`)
//!      parses with 0 syntax errors and 0-diff CST + 10-col AST vs Rust on default `aac`
//!      and `age-package` (and matches Rust boundary on `age-component`).
//!    - `D-M4-1455-AUTOPARSER-1436-EOF`: `config-document` raw byte-exact CST + AST + DIAGS
//!      parity vs Rust with zero 3-line EOF skew tolerance.
//!    - `age-h0` contextual-slot diagnostic delta: `samples/age-component.at` rejected with
//!      raw byte-exact CST + AST + DIAGS parity vs Rust including
//!      `19..22 expected \`view\` at the declared \`view\` slot`.
//! 5. Real switched default `semantic_modules()` driver (`semantic-default.bin`) executes end-to-end,
//!    reports `frontend_id() == "generated-auto-av"` / `grammar == "auto-source/aac"`, and compiles
//!    real Auto source through `semantic_tree.at` -> binding/typecheck/HIR with ZERO handwritten
//!    syntax modules in the closure (`F-02`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Instant;

use ace_aac_syntax_conformance::m4_profiles::{
    assemble_default_aace_frontend, assemble_default_aace_frontend_from_files,
    assert_strict_handwritten_isolation, closure_modules_sha256, fixture_profile_files,
    locked_profile, m7_profile_driver_closure, m7_semantic_default_closure, profile_sample,
    AACE_FRONTEND_FILES, AUTO_PARSER_COMMIT, CODEC_VERSION, CONTRACT_VERSION,
    DEFAULT_AACE_FRONTEND_CONFIG, HANDWRITTEN_ISOLATED_SYNTAX_FILES, M4_LOCKED_PROFILES,
};
use ace_aac_syntax_conformance::{handwritten_semantic_modules, semantic_modules};
use ace_core::runtime_contract::sha256_hex;
use ace_syntax_grammar::compile_profile_overlay;
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA, NO_FIELD};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{
    Budget as SyntaxBudget, GrammarProgram, KIND_CALL, KIND_ERROR, KIND_MISSING, KIND_POSTFIX,
    RULE_KIND_BASE, TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str = include_str!("../../../grammars/overlays/auto-ui-component.at");
const CALENDAR_7_SEND_SAMPLE: &str =
    include_str!("../examples/m4-checked-events/samples/component-selectday/main.at");
const AGE_COMPONENT_SAMPLE: &str =
    include_str!("../fixtures/m5-dialect-rebuild/samples/age-component.at");

const PURE_AUTO_GENERATOR_FILES: [&str; 10] = [
    "gx_tpl_rt.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_ast.at",
    "gx_crypto.at",
    "gx_atom.at",
    "gx_emit_tables.at",
    "gx_emit_modules.at",
    "gx_compile.at",
    "grammar_frontend_gen.at",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tests/")
        .parent()
        .expect("auto-lang root")
        .to_path_buf()
}

fn auto_parser_root() -> PathBuf {
    repo_root()
        .parent()
        .expect("worktree group root")
        .join("auto-parser")
}

/// Resolve and validate the prebuilt pure Auto native generator binary + source-bound manifest.
/// Never triggers any implicit `rustc`/`cargo` build; fails closed if missing or stale.
fn prebuilt_pure_auto_native_bin() -> PathBuf {
    let prep_hint = "cd ../auto-parser && cargo run --offline -p auto-parser-dialect --example prepare_plan022_generator -- --out \"${AUTO_PLAN_ARTIFACTS:-target}/plan022-gen-bin\"";
    let exe_path = if let Some(p) = std::env::var_os("AUTO_PARSER_AUTO_NATIVE_BIN") {
        PathBuf::from(p)
    } else if let Some(art) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        PathBuf::from(art)
            .join("plan022-gen-bin")
            .join("auto-parser-auto-native")
    } else {
        auto_parser_root()
            .join("target/plan022-gen-bin")
            .join("auto-parser-auto-native")
    };
    assert!(
        exe_path.is_file(),
        "FAIL-CLOSED: prebuilt pure Auto generator binary missing at {}.\nPrepare explicitly first:\n  {prep_hint}",
        exe_path.display()
    );
    let manifest_path = exe_path
        .parent()
        .expect("binary parent dir")
        .join("manifest.json");
    assert!(
        manifest_path.is_file(),
        "FAIL-CLOSED: manifest.json missing at {}.\nPrepare explicitly first:\n  {prep_hint}",
        manifest_path.display()
    );
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path)
            .unwrap_or_else(|e| panic!("read {} failed: {e}", manifest_path.display())),
    )
    .unwrap_or_else(|e| panic!("parse {} failed: {e}", manifest_path.display()));
    assert_eq!(
        manifest.get("schema").and_then(|v| v.as_str()),
        Some("plan022-pure-auto-generator-v1"),
        "FAIL-CLOSED: bad generator manifest schema"
    );

    let src_root = auto_parser_root().join("bootstrap/auto-parser-auto");
    let mut combined = String::new();
    for file in PURE_AUTO_GENERATOR_FILES {
        let src = fs::read_to_string(src_root.join(file))
            .unwrap_or_else(|e| panic!("read {file} failed: {e}"));
        let d = sha256_hex(src.as_bytes());
        combined.push_str(file);
        combined.push(':');
        combined.push_str(&d);
        combined.push('\n');
    }
    let live_combined = sha256_hex(combined.as_bytes());
    assert_eq!(
        manifest
            .get("combined_source_sha256")
            .and_then(|v| v.as_str()),
        Some(live_combined.as_str()),
        "FAIL-CLOSED: prebuilt pure Auto generator is stale vs live bootstrap/auto-parser-auto/*.at.\nRe-run:\n  {prep_hint}"
    );
    let bin_sha = sha256_hex(&fs::read(&exe_path).expect("read generator bin"));
    assert_eq!(
        manifest.get("binary_sha256").and_then(|v| v.as_str()),
        Some(bin_sha.as_str()),
        "FAIL-CLOSED: generator binary_sha256 mismatch"
    );
    exe_path
}

/// Resolve and validate a prebuilt M7 closure binary + fixture/source-bound manifest.
/// Never triggers any implicit `rustc`/`cargo` build; fails closed if missing or stale.
fn prebuilt_m7_closure_bin(key: &str, expected_closure: &[(String, String)]) -> PathBuf {
    let prep_hint = "cargo run --offline -p ace-aac-syntax-conformance --example prepare_m7_frontend_closures -- --out \"${AUTO_PLAN_ARTIFACTS:-target}/m7-closures\"";
    let dir = if let Some(p) = std::env::var_os("AUTO_M7_CLOSURES_DIR") {
        PathBuf::from(p)
    } else if let Some(art) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        PathBuf::from(art).join("m7-closures")
    } else {
        repo_root().join("target/m7-closures")
    };
    let manifest_path = dir.join("manifest.json");
    assert!(
        manifest_path.is_file(),
        "FAIL-CLOSED: M7 closure manifest missing at {}.\nPrepare explicitly first:\n  {prep_hint}",
        manifest_path.display()
    );
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path)
            .unwrap_or_else(|e| panic!("read {} failed: {e}", manifest_path.display())),
    )
    .unwrap_or_else(|e| panic!("parse {} failed: {e}", manifest_path.display()));
    assert_eq!(
        manifest.get("schema").and_then(|v| v.as_str()),
        Some("plan1500-m7-closures-v1"),
        "FAIL-CLOSED: unexpected M7 closures manifest schema"
    );
    let entry = manifest
        .get("closures")
        .and_then(|c| c.get(key))
        .unwrap_or_else(|| {
            panic!(
                "FAIL-CLOSED: closure `{key}` missing from {}.\nRe-run:\n  {prep_hint}",
                manifest_path.display()
            )
        });
    let live_sha = closure_modules_sha256(expected_closure);
    assert_eq!(
        entry.get("closure_sha256").and_then(|v| v.as_str()),
        Some(live_sha.as_str()),
        "FAIL-CLOSED: prebuilt closure `{key}` is stale vs live sources/fixtures.\nRe-run:\n  {prep_hint}"
    );
    let bin_name = entry
        .get("binary")
        .and_then(|v| v.as_str())
        .expect("binary field in manifest");
    let exe_path = dir.join(bin_name);
    assert!(
        exe_path.is_file(),
        "FAIL-CLOSED: prebuilt binary missing at {}.\nRe-run:\n  {prep_hint}",
        exe_path.display()
    );
    let bin_sha = sha256_hex(&fs::read(&exe_path).expect("read closure bin"));
    assert_eq!(
        entry.get("binary_sha256").and_then(|v| v.as_str()),
        Some(bin_sha.as_str()),
        "FAIL-CLOSED: binary_sha256 mismatch for `{key}`"
    );
    exe_path
}

fn build_pure_auto_request(profile: &str, grammar_src: &str, overlays: &[&str]) -> String {
    let mut req = format!("PROFILE:{profile}\n---GRAMMAR---\n{grammar_src}");
    for ov in overlays {
        req.push_str("\n---OVERLAY---\n");
        req.push_str(ov);
    }
    req
}

fn run_pure_auto_native(bin: &Path, mode: &str, req: &str) -> String {
    let tmp_dir = std::env::temp_dir();
    let unique = format!(
        "plan1500-{}-{}-{}.req",
        std::process::id(),
        mode,
        &sha256_hex(req.as_bytes())[..12]
    );
    let req_path = tmp_dir.join(unique);
    fs::write(&req_path, req.as_bytes()).expect("write pure Auto request");
    let out = Command::new(bin)
        .arg(mode)
        .arg(&req_path)
        .output()
        .expect("spawn pure Auto native generator");
    let _ = fs::remove_file(&req_path);
    assert!(
        out.status.success(),
        "pure Auto native generator ({mode}) failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("UTF-8 output")
}

fn parse_kv(out: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in out.lines().skip(1) {
        if let Some((k, v)) = line.split_once(' ') {
            map.insert(k.to_string(), v.to_string());
        }
    }
    map
}

fn parse_emitted_modules(out: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    let mut cur_body = String::new();
    for line in out.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("=== MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                cur_name = Some(name.to_string());
                cur_body.clear();
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("=== END MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                assert_eq!(cur_name.as_deref(), Some(name), "mismatched module end");
                map.insert(cur_name.take().unwrap(), cur_body.clone());
                cur_body.clear();
                continue;
            }
        }
        if cur_name.is_some() {
            cur_body.push_str(line);
        }
    }
    map
}

fn overlay_source(name: &str) -> &'static str {
    match name {
        "auto-age" => OVERLAY_AGE,
        "auto-config" => OVERLAY_CONFIG,
        "auto-file-mode" => OVERLAY_FILE_MODE,
        "auto-ui-component" => OVERLAY_UI_COMPONENT,
        other => panic!("unknown overlay `{other}`"),
    }
}

struct SliceText<'a>(&'a [u8]);

impl CtxTokenText for SliceText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn reference_parse(profile: &str, overlays: &[&str], src: &str) -> (GrammarProgram, ParseOutput) {
    let ov_srcs: Vec<&str> = overlays.iter().map(|n| overlay_source(n)).collect();
    let grammar = compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(profile), &ov_srcs)
        .expect("compile Rust reference grammar");
    let scanner = CompiledScanner::compile(&grammar).expect("compile Rust reference scanner");
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let ctx = SliceText(src.as_bytes());
    let out = parse_snapshot_with_ctx(
        &grammar,
        &scanner,
        &snap,
        &SyntaxBudget::default(),
        Some(&ctx),
    )
    .expect("Rust reference parse");
    (grammar, out)
}

fn normalize_cst(canon: &str) -> String {
    canon
        .replace("4294967295", "-1")
        .replace("n4294967294", "n-1")
        .replace("n4294967293", "n-2")
        .replace("n4294967292", "n-3")
        .replace("n4294967291", "n-4")
}

fn reference_ast_rows(tree: &CstTree, grammar: &GrammarProgram) -> Vec<String> {
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, u32)> = vec![(tree.root, -1, NO_FIELD)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        if node.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        let kind = match node.kind {
            KIND_ERROR => "error".to_string(),
            KIND_MISSING => "missing".to_string(),
            KIND_CALL => "call".to_string(),
            KIND_POSTFIX => "postfix".to_string(),
            k if k >= RULE_KIND_BASE => grammar.rule_name(k - RULE_KIND_BASE).to_string(),
            k => grammar.token_name(k - TOKEN_KIND_BASE).to_string(),
        };
        let role = if field == NO_FIELD {
            "_".to_string()
        } else {
            grammar.field_names[field as usize].clone()
        };
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent} {role} {kind} {start}..{end} 0 0 {}",
            node.flags
        ));
        let children = tree.children(node_id);
        let fields = tree.child_fields(node_id);
        let idx = next;
        next += 1;
        for (child, f) in children.into_iter().zip(fields).rev() {
            stack.push((child, idx, f));
        }
    }
    rows
}

fn section_between<'a>(out: &'a str, start_tag: &str, end_tag: &str) -> &'a str {
    let after = out
        .split_once(&format!("{start_tag}\n"))
        .unwrap_or_else(|| panic!("missing {start_tag} in:\n{out}"))
        .1;
    if end_tag.is_empty() {
        after
    } else {
        after
            .split_once(&format!("{end_tag}\n"))
            .unwrap_or_else(|| panic!("missing {end_tag} after {start_tag} in:\n{out}"))
            .0
    }
}

fn run_prebuilt_profile_parity(
    tag: &str,
    config: &str,
    src: &str,
) -> (String, String, Vec<String>, usize) {
    let locked = locked_profile(config).expect("locked profile");
    let closure = m7_profile_driver_closure(config).expect("m7 profile closure");
    let exe = prebuilt_m7_closure_bin(&format!("profile-{config}"), &closure);

    let tmp_dir = std::env::temp_dir();
    let stamp = format!(
        "plan1500-{tag}-{}-{}",
        std::process::id(),
        &sha256_hex(src.as_bytes())[..12]
    );
    let sample_path = tmp_dir.join(format!("{stamp}.at"));
    let out_path = tmp_dir.join(format!("{stamp}.out"));
    fs::write(&sample_path, src.as_bytes()).expect("write sample file");

    let run = Command::new(&exe)
        .env("M7_SAMPLE_FILE", &sample_path)
        .env("M7_OUT_FILE", &out_path)
        .output()
        .unwrap_or_else(|e| panic!("{tag}: spawn {} failed: {e}", exe.display()));
    let _ = fs::remove_file(&sample_path);
    let out = fs::read_to_string(&out_path).unwrap_or_default();
    let _ = fs::remove_file(&out_path);
    assert!(
        run.status.success(),
        "{tag}: prebuilt profile binary failed (exit {:?}):\nstdout: {}\nstderr: {}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        out.starts_with("FRONTEND=generated-auto-av\n"),
        "{tag}: expected generated-auto-av identity, got:\n{}",
        &out[..out.len().min(200)]
    );

    let got_cst = section_between(&out, "CST", "DIAGS")
        .trim_end()
        .replace('\r', "");
    let got_diags = section_between(&out, "DIAGS", "AST")
        .trim_end()
        .replace('\r', "");
    let got_ast_text = section_between(&out, "AST", "");
    let got_ast_rows: Vec<String> = got_ast_text
        .lines()
        .filter(|l| !l.is_empty() && *l != "AST")
        .map(|l| l.to_string())
        .collect();

    let (ref_grammar, ref_parse) = reference_parse(locked.profile, locked.overlays, src);
    let exp_cst = normalize_cst(&ref_parse.tree.canonical())
        .trim_end()
        .to_string();
    let mut exp_diags = String::new();
    for d in &ref_parse.tree.diags {
        exp_diags.push_str(&format!("{}..{} {}\n", d.start, d.end, d.message));
    }
    for ld in &ref_parse.lex_diags {
        exp_diags.push_str(&format!("{}..{}\n", ld.start, ld.end));
    }
    let exp_diags = exp_diags.trim_end().to_string();
    let exp_ast_rows = reference_ast_rows(&ref_parse.tree, &ref_grammar);

    assert_eq!(
        got_cst, exp_cst,
        "{config}: generated CST differs from independent Rust reference"
    );
    assert_eq!(
        got_diags, exp_diags,
        "{config}: generated DIAGS differs from independent Rust reference"
    );
    assert_eq!(
        got_ast_rows, exp_ast_rows,
        "{config}: generated 10-col AST differs from independent Rust reference"
    );
    (got_cst, got_diags, got_ast_rows, ref_parse.tree.diags.len())
}

#[test]
fn v01_pure_auto_native_generator_direct_read_dual_emission_and_tamper_detection() {
    let t0 = Instant::now();
    let bin = prebuilt_pure_auto_native_bin();

    // Verify pure Auto native binary direct-reads grammar + overlays and emits ALL 5 real, full,
    // executable modules byte-for-byte SHA-256 identical to the locked auto-lang fixtures!
    for config in ["aac", "config-document", "age-h0", "age-package"] {
        let locked = locked_profile(config).expect("locked profile");
        let ov_srcs: Vec<&str> = locked.overlays.iter().map(|n| overlay_source(n)).collect();
        let req = build_pure_auto_request(locked.profile, AUTO_SOURCE_GRAMMAR, &ov_srcs);

        let inspect_out = run_pure_auto_native(&bin, "inspect", &req);
        assert!(
            inspect_out.starts_with("OK\n"),
            "{config}: pure Auto inspect failed:\n{inspect_out}"
        );
        let kv = parse_kv(&inspect_out);
        assert_eq!(kv["GRAMMAR"], locked.grammar_name, "{config}: grammar_name");
        assert_eq!(
            kv["N_TOKENS"],
            locked.n_tokens.to_string(),
            "{config}: n_tokens"
        );
        assert_eq!(
            kv["N_RULES"],
            locked.n_rules.to_string(),
            "{config}: n_rules"
        );
        assert_eq!(
            kv["N_FIELDS"],
            locked.n_fields.to_string(),
            "{config}: n_fields"
        );
        assert_eq!(
            kv["N_PRATT"],
            locked.n_pratt.to_string(),
            "{config}: n_pratt"
        );
        assert_eq!(
            kv["N_DOMAIN_ROLES"],
            locked.n_domain_roles.to_string(),
            "{config}: n_domain_roles"
        );
        assert_eq!(
            kv["DOMAIN_HASH"], locked.domain_map_hash,
            "{config}: domain_hash"
        );
        assert_eq!(kv["GRAMMAR_ID"], locked.grammar_id, "{config}: grammar_id");
        assert_eq!(
            kv["SOURCE_HASH"], locked.source_hash,
            "{config}: source_hash"
        );

        // Dual emission: byte-for-byte identical SHA-256 across all 5 full modules AND
        // byte-for-byte SHA-256 identical to locked fixtures on disk!
        let run1 = run_pure_auto_native(&bin, "emit", &req);
        let run2 = run_pure_auto_native(&bin, "emit", &req);
        assert_eq!(run1, run2, "{config}: dual emission must be byte-identical");
        assert!(
            !run1.contains('\r'),
            "{config}: emitted modules must be LF-only"
        );
        let mods1 = parse_emitted_modules(&run1);
        let fixture_files: BTreeMap<String, String> = fixture_profile_files(config)
            .expect("fixture files")
            .into_iter()
            .collect();
        for f in AACE_FRONTEND_FILES {
            let emitted = mods1
                .get(f)
                .unwrap_or_else(|| panic!("{config}: missing emitted {f}"));
            assert!(
                emitted.len() > 30_000,
                "{config}/{f}: expected full executable module (>30 KiB), got {} B",
                emitted.len()
            );
            assert!(
                !emitted.contains("use std."),
                "{config}/{f}: forbidden std.* import"
            );
            let want = fixture_files
                .get(f)
                .unwrap_or_else(|| panic!("{config}: missing fixture {f}"));
            assert_eq!(
                sha256_hex(emitted.as_bytes()),
                sha256_hex(want.as_bytes()),
                "{config}/{f}: pure Auto emitted bytes differ from locked fixture!"
            );
            assert_eq!(
                emitted, want,
                "{config}/{f}: pure Auto emitted text differs from locked fixture!"
            );
        }
    }

    // 1-byte source tamper detection on default `aac` profile changes ALL 5 module SHA-256s.
    let orig_req = build_pure_auto_request("aac", AUTO_SOURCE_GRAMMAR, &[]);
    let orig_mods = parse_emitted_modules(&run_pure_auto_native(&bin, "emit", &orig_req));
    let mut tampered_grammar = AUTO_SOURCE_GRAMMAR.to_string();
    let pos = tampered_grammar
        .find("literal: \"fn\"")
        .expect("fn literal in auto-source.at");
    tampered_grammar.replace_range(pos + 10..pos + 11, "x");
    let tam_req = build_pure_auto_request("aac", &tampered_grammar, &[]);
    let tam_mods = parse_emitted_modules(&run_pure_auto_native(&bin, "emit", &tam_req));
    for f in AACE_FRONTEND_FILES {
        assert_ne!(
            sha256_hex(orig_mods[f].as_bytes()),
            sha256_hex(tam_mods[f].as_bytes()),
            "1-byte grammar tamper must change pure Auto emitted SHA-256 of `{f}`"
        );
    }

    println!(
        "M7-B1 V-01 [pure Auto direct read + 20/20 byte-exact modules vs fixtures + dual SHA-256 + 1B tamper]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v02_aace_default_assembly_and_semantic_modules_strictly_isolate_handwritten_4_files() {
    let t0 = Instant::now();
    assert_eq!(DEFAULT_AACE_FRONTEND_CONFIG, "aac");
    assert_eq!(CONTRACT_VERSION, 2);
    assert_eq!(CODEC_VERSION, 6);
    assert_eq!(AUTO_PARSER_COMMIT.len(), 40);

    // 1. All 4 handwritten syntax files remain physically untouched on disk (RACE/M8.5-E rule).
    let syntax_dir = repo_root().join("aac/syntax");
    for hw in HANDWRITTEN_ISOLATED_SYNTAX_FILES {
        let p = syntax_dir.join(hw);
        assert!(
            p.is_file(),
            "handwritten reference file `{hw}` must remain physically on disk at {}",
            p.display()
        );
    }

    // 2. Default AACE frontend assembly (`assemble_default_aace_frontend`) passes strict isolation.
    let (bundle, closure) = assemble_default_aace_frontend().expect("default AACE assembly");
    assert_eq!(bundle.config, "aac");
    assert_eq!(bundle.grammar_name, "auto-source/aac");
    assert_strict_handwritten_isolation(&closure).expect("strict handwritten isolation");
    for required in AACE_FRONTEND_FILES {
        assert!(
            closure.iter().any(|(name, _)| name == required),
            "default closure missing required generated module `{required}`"
        );
    }

    // 3. REAL AACE default semantic compiler entrypoint (`semantic_modules()`) is switched to
    //    the generated 5-module frontend and strictly isolates all 4 handwritten syntax files.
    let sem_mods = semantic_modules();
    assert_strict_handwritten_isolation(&sem_mods)
        .expect("default semantic_modules() must pass strict handwritten isolation");
    for hw in HANDWRITTEN_ISOLATED_SYNTAX_FILES {
        assert!(
            !sem_mods.iter().any(|(name, _)| name == hw),
            "default semantic_modules() must NOT include handwritten `{hw}`"
        );
    }
    assert!(
        !sem_mods
            .iter()
            .any(|(name, _)| name == "syntax_frontend.at"),
        "default semantic_modules() must NOT include legacy `syntax_frontend.at`"
    );
    let sf_src = sem_mods
        .iter()
        .find(|(name, _)| name == "semantic_frontend.at")
        .map(|(_, s)| s.as_str())
        .expect("semantic_frontend.at in semantic_modules()");
    assert!(
        sf_src.contains("pub fn frontend_id() Str { return \"generated-auto-av\" }"),
        "default semantic_modules() must bind semantic_frontend.at to generated-auto-av"
    );

    // 4. Explicit legacy `handwritten_semantic_modules()` remains available ONLY for explicit
    //    RACE/handwritten reference comparison tests and MUST fail strict isolation if checked.
    let hw_sem = handwritten_semantic_modules();
    assert!(
        assert_strict_handwritten_isolation(&hw_sem).is_err(),
        "explicit handwritten_semantic_modules() must be rejected by strict isolation gate"
    );

    // 5. All 8 locked profile assemblies pass strict handwritten isolation.
    for locked in M4_LOCKED_PROFILES {
        let files = fixture_profile_files(locked.config).expect("fixture files");
        let (_, prof_closure) =
            ace_aac_syntax_conformance::m4_profiles::assemble_profile_files(locked.config, &files)
                .unwrap_or_else(|e| panic!("assemble {}: {e}", locked.config));
        assert_strict_handwritten_isolation(&prof_closure)
            .unwrap_or_else(|e| panic!("isolation {}: {e}", locked.config));
    }

    println!(
        "M7-B1 V-02 [default assembly + switched semantic_modules() strict isolation, 0 handwritten files/imports, 4 files intact on disk]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v03_missing_tampered_wrong_version_or_handwritten_injection_fails_closed() {
    let t0 = Instant::now();
    let valid_files = fixture_profile_files(DEFAULT_AACE_FRONTEND_CONFIG).expect("aac fixtures");

    // 1. Missing any of the 5 generated modules fails closed.
    for missing_name in AACE_FRONTEND_FILES {
        let partial: Vec<(String, String)> = valid_files
            .iter()
            .filter(|(n, _)| n != missing_name)
            .cloned()
            .collect();
        let err = assemble_default_aace_frontend_from_files(&partial)
            .err()
            .unwrap_or_else(|| panic!("missing `{missing_name}` must fail closed"));
        assert!(
            !err.is_empty(),
            "missing `{missing_name}` produced empty error"
        );
    }

    // 2. 1-byte tamper in generated parser module fails closed.
    let mut tampered = valid_files.clone();
    let parser_entry = tampered
        .iter_mut()
        .find(|(n, _)| n == "aace_gen_parser.at")
        .expect("aace_gen_parser.at");
    parser_entry.1.push_str("// tampered\n");
    let err_tamper = assemble_default_aace_frontend_from_files(&tampered)
        .err()
        .expect("tampered generated module must fail closed");
    assert!(
        err_tamper.contains("sha256")
            || err_tamper.contains("byte")
            || err_tamper.contains("drift")
            || err_tamper.contains("mismatch")
            || err_tamper.contains("ERR"),
        "unexpected tamper error: {err_tamper}"
    );

    // 3. Wrong contract version in banner fails closed.
    let mut wrong_ver = valid_files.clone();
    for (_, body) in &mut wrong_ver {
        *body = body.replace("contract=aace-frontend/v2", "contract=aace-frontend/v9");
    }
    assert!(
        assemble_default_aace_frontend_from_files(&wrong_ver).is_err(),
        "wrong contract version must fail closed"
    );

    // 4. Swapped profile bundle (`scalar` passed where `aac` default is required) fails closed.
    let scalar_files = fixture_profile_files("scalar").expect("scalar fixtures");
    assert!(
        assemble_default_aace_frontend_from_files(&scalar_files).is_err(),
        "swapped scalar bundle must fail closed under aac default"
    );

    // 5. Injecting ANY of the 4 handwritten syntax files or a `use app.syntax_*` import fails closed.
    let (_, base_closure) = assemble_default_aace_frontend().expect("base closure");
    for hw in HANDWRITTEN_ISOLATED_SYNTAX_FILES {
        let mut injected = base_closure.clone();
        injected.push((hw.to_string(), "// injected\n".to_string()));
        let err = assert_strict_handwritten_isolation(&injected)
            .err()
            .unwrap_or_else(|| panic!("injected handwritten file `{hw}` must fail closed"));
        assert!(err.contains("ERR_HANDWRITTEN_ISOLATION"), "got: {err}");
    }
    let mut bad_import = base_closure.clone();
    bad_import.push((
        "rogue_driver.at".to_string(),
        "use app.syntax_parse.parse_cst\nfn main() int { return 0 }\n".to_string(),
    ));
    let err_imp = assert_strict_handwritten_isolation(&bad_import)
        .err()
        .expect("forbidden handwritten import must fail closed");
    assert!(
        err_imp.contains("ERR_HANDWRITTEN_ISOLATION"),
        "got: {err_imp}"
    );

    println!(
        "M7-B1 V-03 [fail-closed: missing/tampered/wrong-version/swapped/handwritten-injection]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v04_d_m4_1454_calendar_7_send_verified_on_default_aac_and_age_package() {
    let t0 = Instant::now();

    // 1. Default `aac` generated frontend parses Calendar 7-send with 0 syntax errors & 0-diff vs Rust!
    let (_cst_aac, diags_aac, ast_aac, n_diags_aac) =
        run_prebuilt_profile_parity("m7-cal-aac", "aac", CALENDAR_7_SEND_SAMPLE);
    assert_eq!(
        n_diags_aac, 0,
        "Calendar 7-send must parse with 0 syntax errors on default `aac`:\n{diags_aac}"
    );
    assert!(
        ast_aac.len() > 200,
        "expected rich Calendar 7-send AST on `aac`, got {} rows",
        ast_aac.len()
    );

    // 2. `age-package` generated frontend parses Calendar 7-send with 0 syntax errors & 0-diff vs Rust!
    let (_cst_pkg, diags_pkg, ast_pkg, n_diags_pkg) =
        run_prebuilt_profile_parity("m7-cal-pkg", "age-package", CALENDAR_7_SEND_SAMPLE);
    assert_eq!(
        n_diags_pkg, 0,
        "Calendar 7-send must parse with 0 syntax errors on `age-package`:\n{diags_pkg}"
    );
    assert_eq!(ast_pkg.len(), ast_aac.len(), "AST row count parity");

    // 3. `age-component` single-file profile boundary matches Rust 0-diff (intentionally rejects
    //    multi-send package syntax with exact same CST + AST + DIAGS as Rust).
    let (_cst_cmp, _diags_cmp, _ast_cmp, n_diags_cmp) =
        run_prebuilt_profile_parity("m7-cal-cmp", "age-component", CALENDAR_7_SEND_SAMPLE);
    assert!(
        n_diags_cmp > 0,
        "age-component boundary should report diagnostics matching Rust"
    );

    println!(
        "M7-B1 V-04 [D-M4-1454 Calendar 7-send: 0 errors & 0-diff on default aac + age-package ({} AST rows), 0-diff boundary on age-component]: PASS ({:.3}s)",
        ast_aac.len(),
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v05_d_m4_1455_eof_and_age_h0_ctx_slot_closed_0_diff_without_workarounds() {
    let t0 = Instant::now();

    // 1. D-M4-1455-AUTOPARSER-1436-EOF: `config-document` matches Rust 0-diff (zero 3-line skew).
    let cfg_sample = profile_sample("config-document");
    let (_cst_cfg, diags_cfg, ast_cfg, n_diags_cfg) =
        run_prebuilt_profile_parity("m7-cfg-eof", "config-document", cfg_sample);
    assert_eq!(
        n_diags_cfg, 0,
        "config-document sample must parse with 0 errors:\n{diags_cfg}"
    );
    assert!(ast_cfg.len() > 5, "expected non-empty config-document AST");

    // 2. `age-h0` contextual-slot diagnostic delta: `samples/age-component.at` matches Rust 0-diff
    //    including `19..22 expected \`view\` at the declared \`view\` slot`.
    let (_cst_h0, diags_h0, _ast_h0, n_diags_h0) =
        run_prebuilt_profile_parity("m7-age-h0-ctx", "age-h0", AGE_COMPONENT_SAMPLE);
    assert!(
        n_diags_h0 > 0 && diags_h0.contains("19..22 expected `view` at the declared `view` slot"),
        "age-h0 must emit exact contextual-slot diagnostic matching Rust:\n{diags_h0}"
    );

    println!(
        "M7-B1 V-05 [D-M4-1455 config-document EOF 0-diff + age-h0 ctx-slot diag 0-diff]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v06_switched_default_semantic_modules_driver_runs_end_to_end_generated_auto_av() {
    let t0 = Instant::now();
    let closure = m7_semantic_default_closure().expect("default semantic_modules closure");
    assert_strict_handwritten_isolation(&closure).expect("strict isolation");
    let exe = prebuilt_m7_closure_bin("semantic-default", &closure);

    let tmp_dir = std::env::temp_dir();
    let stamp = format!("plan1500-sem-{}", std::process::id());

    // 1. Query frontend identity directly from the live switched `semantic_modules()` binary!
    let id_out_path = tmp_dir.join(format!("{stamp}-id.out"));
    let run_id = Command::new(&exe)
        .env("AAC1047_HIR", "frontend-id")
        .env("AAC1047_OUTPUT", &id_out_path)
        .output()
        .unwrap_or_else(|e| panic!("spawn semantic-default (frontend-id) failed: {e}"));
    let id_text = fs::read_to_string(&id_out_path).unwrap_or_default();
    let _ = fs::remove_file(&id_out_path);
    assert!(
        run_id.status.success(),
        "semantic-default frontend-id failed (exit {:?}): {}",
        run_id.status.code(),
        String::from_utf8_lossy(&run_id.stderr)
    );
    assert_eq!(
        id_text, "generated-auto-av\nauto-source/aac\n",
        "switched default semantic_modules() binary must report generated-auto-av / auto-source/aac"
    );

    // 2. Compile real Auto source end-to-end through `semantic_tree.at` -> binding -> typecheck -> HIR!
    let src_path = tmp_dir.join(format!("{stamp}-prog.at"));
    let hir_out_path = tmp_dir.join(format!("{stamp}-hir.out"));
    let sample_auto = "fn add(a int, b int) int {\n    return a + b\n}\n\nfn main() int {\n    return add(20, 22)\n}\n";
    fs::write(&src_path, sample_auto.as_bytes()).expect("write Auto sample");
    let run_hir = Command::new(&exe)
        .env("AAC1047_HIR", "hir")
        .env("AAC1047_INPUT", &src_path)
        .env("AAC1047_OUTPUT", &hir_out_path)
        .output()
        .unwrap_or_else(|e| panic!("spawn semantic-default (hir) failed: {e}"));
    let _ = fs::remove_file(&src_path);
    let hir_text = fs::read_to_string(&hir_out_path).unwrap_or_default();
    let _ = fs::remove_file(&hir_out_path);
    assert!(
        run_hir.status.success(),
        "semantic-default HIR compile failed (exit {:?}): {}",
        run_hir.status.code(),
        String::from_utf8_lossy(&run_hir.stderr)
    );
    assert!(
        hir_text.contains("hir(") && !hir_text.starts_with("ERROR "),
        "switched default semantic_modules() must emit valid HIR without errors, got:\n{hir_text}"
    );
    assert!(
        hir_text.contains("add") && hir_text.contains("main"),
        "emitted HIR must contain compiled functions `add` and `main`:\n{hir_text}"
    );

    println!(
        "M7-B1 V-06 [switched default semantic_modules() end-to-end generated-auto-av -> HIR]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}
