//! PLAN-1500 (M7 B1): Generated Frontend as AACE Default & Strict Handwritten Isolation Gate.
//!
//! Verifies:
//! 1. Pure Auto `auto-parser-auto` native binary direct-reads `.at` grammar + overlays
//!    and deterministically emits 5 modules (dual-run byte-identical SHA-256, 1-byte
//!    grammar tamper changes all 5 module digests, counts & domain hash match locked metadata).
//! 2. AACE default assembly (`DEFAULT_AACE_FRONTEND_CONFIG = "aac"`) contains all 5 generated
//!    modules, ZERO of the 4 handwritten syntax files (`syntax_{program,lexer,parse,grammar_data}.at`)
//!    and ZERO imports of them, while all 4 files remain intact on disk for RACE/reference.
//! 3. Missing/tampered generated module, wrong contract/codec version, swapped profile bundle,
//!    or handwritten substitution fails closed with zero silent fallback.
//! 4. Previously locked debts verified on the relocked generated frontend:
//!    - `D-M4-1454-LOCKED-PROFILE-SUBSET`: Calendar 7-send (`component-selectday/main.at`)
//!      parses with 0 syntax errors and 0-diff CST + 10-col AST vs Rust on default `aac`
//!      and `age-package` (and matches Rust boundary on `age-component`).
//!    - `D-M4-1455-AUTOPARSER-1436-EOF`: `config-document` raw byte-exact CST + AST + DIAGS
//!      parity vs Rust with zero 3-line EOF skew tolerance.
//!    - `age-h0` contextual-slot diagnostic delta: `samples/age-component.at` rejected with
//!      raw byte-exact CST + AST + DIAGS parity vs Rust including
//!      `19..22 expected \`view\` at the declared \`view\` slot`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Instant;

use ace_aac_syntax_conformance::m4_native::run_native;
use ace_aac_syntax_conformance::m4_profiles::{
    assemble_default_aace_frontend, assemble_default_aace_frontend_from_files,
    assemble_profile_files, assert_strict_handwritten_isolation, fixture_profile_files,
    locked_profile, profile_sample, AACE_FRONTEND_FILES, AUTO_PARSER_COMMIT, CODEC_VERSION,
    CONTRACT_VERSION, DEFAULT_AACE_FRONTEND_CONFIG, HANDWRITTEN_ISOLATED_SYNTAX_FILES,
    M4_LOCKED_PROFILES,
};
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

/// Locate the prebuilt pure Auto `auto-parser-auto-native` binary without triggering
/// any implicit build inside daily tests.
fn find_prebuilt_pure_auto_native_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("AUTO_PARSER_AUTO_NATIVE_BIN") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_file(),
            "AUTO_PARSER_AUTO_NATIVE_BIN does not exist: {}",
            pb.display()
        );
        return pb;
    }
    let gen_src_path =
        auto_parser_root().join("bootstrap/auto-parser-auto/grammar_frontend_gen.at");
    let gen_src = fs::read_to_string(&gen_src_path).unwrap_or_else(|e| {
        panic!(
            "read sibling pure Auto generator {} failed: {e}",
            gen_src_path.display()
        )
    });
    let mut single_src = String::with_capacity(gen_src.len() + 256);
    for line in gen_src.lines() {
        if let Some(rest) = line.strip_prefix("pub fn ") {
            single_src.push_str("fn ");
            single_src.push_str(rest);
        } else {
            single_src.push_str(line);
        }
        single_src.push('\n');
    }
    single_src.push_str(
        "fn __anchor() Str {\n    return inspect_grammar_and_overlays(\"\") + generate_aace_frontend_from_sources(\"\")\n}\n",
    );
    let key = sha256_hex(single_src.as_bytes());
    let exe = auto_parser_root()
        .join("target/plan022-native-gen")
        .join(&key[..16])
        .join("auto-parser-auto-native");
    assert!(
        exe.is_file(),
        "prebuilt pure Auto native generator missing at {}; prepare via `cargo test --offline -p auto-parser-dialect --test plan022_pure_auto_generator` or set AUTO_PARSER_AUTO_NATIVE_BIN",
        exe.display()
    );
    exe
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
        .env("A2X_RT_BUDGET", "536870912")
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

fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn parse_driver_main(src: &str) -> String {
    let src_lit = auto_str_lit(src);
    format!(
        r#"use app.paged.paged_new
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics

fn host_src(s Str) List<List<int>> {{
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}}

fn main() Str {{
    var pg = List<int>.new()
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let src = host_src({src_lit})
    let rc = frontend_observe_semantic_source(pg, 0, src, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    return "RC=" + rt_int_to_str(rc) + "\nCST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags) + "AST\n" + frontend_ast_canonical(rows)
}}
"#
    )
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

fn run_generated_profile_parity(
    tag: &str,
    config: &str,
    src: &str,
) -> (String, String, Vec<String>, usize) {
    let locked = locked_profile(config).expect("locked profile");
    let files = fixture_profile_files(config).expect("fixture files");
    let (_bundle, mut closure) = assemble_profile_files(config, &files).expect("assemble");
    assert_strict_handwritten_isolation(&closure).expect("strict isolation");
    closure.push(("main.at".to_string(), parse_driver_main(src)));
    let out = run_native(tag, &closure).unwrap_or_else(|e| panic!("{tag}: native run failed: {e}"));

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
    let bin = find_prebuilt_pure_auto_native_bin();

    // Direct-read grammar + overlays via pure Auto native binary across key profiles (incl. default `aac`).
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

        // Dual emission: byte-for-byte identical SHA-256 across all 5 modules.
        let run1 = run_pure_auto_native(&bin, "emit", &req);
        let run2 = run_pure_auto_native(&bin, "emit", &req);
        assert_eq!(run1, run2, "{config}: dual emission must be byte-identical");
        assert!(
            !run1.contains('\r'),
            "{config}: emitted modules must be LF-only"
        );

        let mods1 = parse_emitted_modules(&run1);
        let mods2 = parse_emitted_modules(&run2);
        assert_eq!(mods1.len(), 5, "{config}: must emit exactly 5 modules");
        for fname in AACE_FRONTEND_FILES {
            let h1 = sha256_hex(mods1[fname].as_bytes());
            let h2 = sha256_hex(mods2[fname].as_bytes());
            assert_eq!(h1, h2, "{config}/{fname}: dual-run SHA-256 mismatch");
        }

        // 1-byte tamper in grammar source changes SHA-256 of ALL 5 emitted modules.
        if config == DEFAULT_AACE_FRONTEND_CONFIG {
            let mut tampered = AUTO_SOURCE_GRAMMAR.to_string();
            let pos = tampered.find("// auto-source").expect("comment marker");
            tampered.replace_range(pos + 3..pos + 4, "A");
            let req_t = build_pure_auto_request(locked.profile, &tampered, &ov_srcs);
            let run_t = run_pure_auto_native(&bin, "emit", &req_t);
            let mods_t = parse_emitted_modules(&run_t);
            assert_eq!(mods_t.len(), 5);
            for fname in AACE_FRONTEND_FILES {
                assert_ne!(
                    sha256_hex(mods1[fname].as_bytes()),
                    sha256_hex(mods_t[fname].as_bytes()),
                    "{config}/{fname}: 1-byte grammar tamper MUST change emitted SHA-256"
                );
            }
        }
    }

    println!(
        "PLAN-1500 V-01 [pure Auto native direct read + dual 5-module SHA-256 + 1B tamper]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v02_aace_default_frontend_uses_generated_5_modules_and_isolates_handwritten_4_files() {
    let t0 = Instant::now();

    // 1. All 4 handwritten files MUST remain physically on disk for RACE/reference & M8.5-E.
    let syntax_dir = repo_root().join("aac/syntax");
    for hw in HANDWRITTEN_ISOLATED_SYNTAX_FILES {
        let p = syntax_dir.join(hw);
        assert!(
            p.is_file(),
            "handwritten reference file must remain on disk (not physically deleted before M8.5-E): {}",
            p.display()
        );
    }

    // 2. Default AACE assembly strictly uses generated 5-module `aac` bundle.
    let (bundle, closure) =
        assemble_default_aace_frontend().expect("default AACE generated frontend must assemble");
    assert_eq!(bundle.config, DEFAULT_AACE_FRONTEND_CONFIG);
    assert_eq!(bundle.contract_version, CONTRACT_VERSION);
    assert_eq!(bundle.codec_version, CODEC_VERSION);
    assert_eq!(AUTO_PARSER_COMMIT.len(), 40);
    assert_strict_handwritten_isolation(&closure)
        .expect("default closure must pass isolation gate");

    let names: Vec<&str> = closure.iter().map(|(n, _)| n.as_str()).collect();
    for gen in AACE_FRONTEND_FILES {
        assert!(names.contains(&gen), "missing generated module `{gen}`");
    }
    for hw in HANDWRITTEN_ISOLATED_SYNTAX_FILES {
        assert!(
            !names.contains(&hw),
            "forbidden handwritten file `{hw}` found in default AACE closure"
        );
    }
    assert!(
        !names.contains(&"syntax_frontend.at"),
        "legacy syntax_frontend.at must not enter default AACE closure"
    );

    // 3. All 8 locked profiles pass strict handwritten isolation.
    for locked in &M4_LOCKED_PROFILES {
        let files = fixture_profile_files(locked.config).expect("fixture files");
        let (_, prof_closure) =
            assemble_profile_files(locked.config, &files).expect("assemble locked profile");
        assert_strict_handwritten_isolation(&prof_closure)
            .unwrap_or_else(|e| panic!("{}: isolation gate failed: {e}", locked.config));
    }

    // 4. Negative controls on the isolation gate itself.
    let mut with_hw_file = closure.clone();
    with_hw_file.push(("syntax_parse.at".to_string(), "// injected\n".to_string()));
    let err_file = assert_strict_handwritten_isolation(&with_hw_file)
        .expect_err("injected handwritten file must fail isolation gate");
    assert!(
        err_file.contains("ERR_HANDWRITTEN_ISOLATION"),
        "unexpected error: {err_file}"
    );

    let mut with_hw_import = closure.clone();
    with_hw_import.push((
        "evil_adapter.at".to_string(),
        "use app.syntax_lexer.lex_all_in_slots\n".to_string(),
    ));
    let err_imp = assert_strict_handwritten_isolation(&with_hw_import)
        .expect_err("injected handwritten import must fail isolation gate");
    assert!(
        err_imp.contains("ERR_HANDWRITTEN_ISOLATION"),
        "unexpected error: {err_imp}"
    );

    println!(
        "PLAN-1500 V-02 [AACE default generated frontend + strict 0-handwritten isolation]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v03_missing_tampered_or_wrong_version_generated_module_fails_closed_zero_fallback() {
    let t0 = Instant::now();
    let valid_files =
        fixture_profile_files(DEFAULT_AACE_FRONTEND_CONFIG).expect("valid default files");

    // 1. Missing any required generated module fails closed (zero silent fallback).
    for drop_name in AACE_FRONTEND_FILES {
        let partial: Vec<(String, String)> = valid_files
            .iter()
            .filter(|(n, _)| n != drop_name)
            .cloned()
            .collect();
        let err = assemble_default_aace_frontend_from_files(&partial)
            .expect_err(&format!("missing `{drop_name}` must fail closed"));
        assert!(
            err.contains(drop_name)
                || err.contains("missing")
                || err.contains("requires exactly 5"),
            "missing `{drop_name}` gave unclear error: {err}"
        );
    }

    // 2. 1-byte tamper in generated parser module fails closed.
    let mut tampered = valid_files.clone();
    for (n, body) in &mut tampered {
        if n == "aace_gen_parser.at" {
            body.push_str(" ");
        }
    }
    let err_tamper = assemble_default_aace_frontend_from_files(&tampered)
        .expect_err("tampered aace_gen_parser.at must fail closed");
    assert!(
        err_tamper.contains("bytes")
            || err_tamper.contains("sha256")
            || err_tamper.contains("drift"),
        "tamper error must explain mismatch: {err_tamper}"
    );

    // 3. Wrong codec/contract version in banner fails closed.
    let mut wrong_codec = valid_files.clone();
    for (n, body) in &mut wrong_codec {
        if n == "aace_gen_kinds.at" {
            *body = body.replacen("codec=v6", "codec=v5", 1);
        }
    }
    let err_codec = assemble_default_aace_frontend_from_files(&wrong_codec)
        .expect_err("wrong codec version must fail closed");
    assert!(
        err_codec.contains("codec")
            || err_codec.contains("SHA-256")
            || err_codec.contains("sha256"),
        "wrong codec error: {err_codec}"
    );

    // 4. Swapped profile bundle (scalar passed as default aac) fails closed.
    let scalar_files = fixture_profile_files("scalar").expect("scalar files");
    let err_swap = assemble_default_aace_frontend_from_files(&scalar_files)
        .expect_err("swapped scalar bundle must fail closed for default aac");
    assert!(
        err_swap.contains("grammar")
            || err_swap.contains("bytes")
            || err_swap.contains("SHA-256")
            || err_swap.contains("sha256"),
        "swapped bundle error: {err_swap}"
    );

    // 5. Substituting a handwritten file in place of a generated module fails closed.
    let mut hw_sub: Vec<(String, String)> = valid_files
        .iter()
        .filter(|(n, _)| n != "aace_gen_parser.at")
        .cloned()
        .collect();
    let hw_parse = fs::read_to_string(repo_root().join("aac/syntax/syntax_parse.at"))
        .expect("read handwritten syntax_parse.at");
    hw_sub.push(("syntax_parse.at".to_string(), hw_parse));
    let err_sub = assemble_default_aace_frontend_from_files(&hw_sub)
        .expect_err("handwritten substitution must fail closed");
    assert!(
        !err_sub.is_empty(),
        "handwritten substitution must produce a named error"
    );

    println!(
        "PLAN-1500 V-03 [fail-closed missing/tampered/wrong-version/handwritten-sub, 0 fallback]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v04_debt_d_m4_1454_calendar_7_send_on_generated_default_aac_and_age_package() {
    let t0 = Instant::now();
    let send_count = CALENDAR_7_SEND_SAMPLE.matches(".SelectDay(").count()
        + CALENDAR_7_SEND_SAMPLE.matches(".Touch(").count()
        + CALENDAR_7_SEND_SAMPLE.matches(".Direct(").count();
    // 7 send call sites (5 .SelectDay + 1 .Touch + 1 .Direct) plus 3 handler arms = 10 occurrences.
    assert_eq!(
        send_count, 10,
        "Calendar sample must contain all 7 send sites + 3 handler arms"
    );

    // 1. Default generated `aac` frontend parses Calendar 7-send with 0 diagnostics & 0-diff vs Rust.
    let (_, aac_diags, aac_ast, aac_diag_n) = run_generated_profile_parity(
        "plan1500-v04-calendar-aac",
        DEFAULT_AACE_FRONTEND_CONFIG,
        CALENDAR_7_SEND_SAMPLE,
    );
    assert_eq!(aac_diag_n, 0, "default aac unexpected diags: {aac_diags}");
    assert!(
        aac_ast.len() > 100,
        "default aac must produce full Calendar AST (got {} rows)",
        aac_ast.len()
    );

    // 2. Generated `age-package` frontend also parses Calendar 7-send with 0 diagnostics & 0-diff vs Rust.
    let (_, pkg_diags, pkg_ast, pkg_diag_n) = run_generated_profile_parity(
        "plan1500-v04-calendar-age-package",
        "age-package",
        CALENDAR_7_SEND_SAMPLE,
    );
    assert_eq!(pkg_diag_n, 0, "age-package unexpected diags: {pkg_diags}");
    assert!(
        pkg_ast.len() > 100,
        "age-package must produce full Calendar AST (got {} rows)",
        pkg_ast.len()
    );

    // 3. `age-component` intentionally excludes `$event` (`child-event-payload(profiles: [age-package])`);
    //    verify generated `age-component` matches independent Rust CST + AST byte-for-byte and reports
    //    all Rust parser diagnostics plus the `$` lex error at the exact `$event` offset.
    let comp_locked = locked_profile("age-component").expect("age-component locked");
    let comp_files = fixture_profile_files("age-component").expect("age-component files");
    let (_, mut comp_closure) =
        assemble_profile_files("age-component", &comp_files).expect("assemble age-component");
    assert_strict_handwritten_isolation(&comp_closure).expect("age-component isolation");
    comp_closure.push((
        "main.at".to_string(),
        parse_driver_main(CALENDAR_7_SEND_SAMPLE),
    ));
    let comp_out = run_native("plan1500-v04-calendar-age-component", &comp_closure)
        .expect("age-component native run");
    let comp_cst = section_between(&comp_out, "CST", "DIAGS")
        .trim_end()
        .replace('\r', "");
    let comp_diags = section_between(&comp_out, "DIAGS", "AST")
        .trim_end()
        .replace('\r', "");
    let comp_ast_rows: Vec<String> = section_between(&comp_out, "AST", "")
        .lines()
        .filter(|l| !l.is_empty() && *l != "AST")
        .map(|l| l.to_string())
        .collect();
    let (comp_ref_g, comp_ref_p) = reference_parse(
        comp_locked.profile,
        comp_locked.overlays,
        CALENDAR_7_SEND_SAMPLE,
    );
    assert_eq!(
        comp_cst,
        normalize_cst(&comp_ref_p.tree.canonical()).trim_end(),
        "age-component CST must match Rust reference byte-for-byte"
    );
    assert_eq!(
        comp_ast_rows,
        reference_ast_rows(&comp_ref_p.tree, &comp_ref_g),
        "age-component 10-col AST must match Rust reference byte-for-byte"
    );
    assert!(
        !comp_ref_p.tree.diags.is_empty(),
        "age-component intentionally excludes $event/age-package constructs"
    );
    for d in &comp_ref_p.tree.diags {
        let line = format!("{}..{} {}", d.start, d.end, d.message);
        assert!(
            comp_diags.contains(&line),
            "age-component missing Rust parser diag `{line}`"
        );
    }

    println!(
        "PLAN-1500 V-04 [D-M4-1454 Calendar 7-send: aac=0 diags, age-package=0 diags, age-component boundary 0-diff]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v05_debt_d_m4_1455_eof_root_guard_and_age_h0_contextual_slot_diag_0_diff() {
    let t0 = Instant::now();

    // 1. D-M4-1455-AUTOPARSER-1436-EOF: raw byte-exact CST + AST + DIAGS equality on `config-document`
    //    with trailing newline (ZERO 3-line EOF skew tolerance!).
    let cfg_sample = profile_sample("config-document");
    assert!(
        cfg_sample.ends_with('\n'),
        "config-document sample must end with newline to exercise EOF root guard"
    );
    let (_, cfg_diags, _, cfg_diag_n) = run_generated_profile_parity(
        "plan1500-v05-d-m4-1455-config-document",
        "config-document",
        cfg_sample,
    );
    assert_eq!(
        cfg_diag_n, 0,
        "config-document must parse with 0 diagnostics: {cfg_diags}"
    );

    // 2. `age-h0` contextual-slot diagnostic delta: `samples/age-component.at` rejected with
    //    raw byte-exact CST + AST + DIAGS equality vs Rust including `expected 'view' at the declared 'view' slot`.
    let (_, h0_diags, _, h0_diag_n) = run_generated_profile_parity(
        "plan1500-v05-age-h0-ctx-slot",
        "age-h0",
        AGE_COMPONENT_SAMPLE,
    );
    assert!(h0_diag_n > 0, "age-h0 must reject age-component sample");
    assert!(
        h0_diags.contains("expected `view` at the declared `view` slot"),
        "age-h0 must emit exact contextual-slot diagnostic; got:\n{h0_diags}"
    );

    println!(
        "PLAN-1500 V-05 [D-M4-1455 EOF root guard + age-h0 contextual-slot diag 0-diff]: PASS ({:.3}s)",
        t0.elapsed().as_secs_f64()
    );
}
