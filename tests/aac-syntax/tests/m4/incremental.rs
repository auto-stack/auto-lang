//! PLAN-1426: M4 generated-frontend incremental parity, axis-switch isolation,
//! 1424/1425 sample replay, overlay identity verification, and error-source
//! detection under `ace-aac-frontend`.
//!
//! Each test runs fast (`<= 10.000s` in debug/test profile) with zero implicit
//! builds. The standalone full generated-bundle replay (100-step scalar +
//! 100-step JSON on the `auto-parser@c72274c` generated Auto frontend, all 4
//! overlays, and all 8 demo grammars with cold/incremental/RSS measurements) is
//! executed explicitly in `~/autostack/plan-artifacts/plan-1426/`.

use std::collections::BTreeSet;
use std::rc::Rc;

use ace_syntax_grammar::{compile as compile_grammar, compile_profile, compile_profile_overlay};
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::edit::{incremental_reparse, FallbackReason, IncrementalResult};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{Budget as SyntaxBudget, GrammarProgram};
use ace_syntax_runtime::snapshot::{Edit, EditRequest, PageStore, Snapshot};
use auto_test_case::sha256::{hex as sha256_hex, sha256};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");

/// Frozen JSON grammar matching `auto-parser/grammars/json/grammar.at`
/// (SHA-256 `cc35784d84bb14dcc1d2dcbb2314a5a864c2d99622fd8875578f4f86b7221f2d`).
const JSON_GRAMMAR: &str = r#"
grammar(name: "json", revision: 1, newline: false, sync: ["comma", "rbrace", "rbracket"]) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        lbrace { literal: "{" }
        rbrace { literal: "}" }
        lbracket { literal: "[" }
        rbracket { literal: "]" }
        colon { literal: ":" }
        comma { literal: "," }
        kw-true { literal: "true" }
        kw-false { literal: "false" }
        kw-null { literal: "null" }
        string { quote: "\"", escape: true }
        number { charset: "0-9-", cont: "0-9.eE+-" }
    }

    rules {
        program { list { ref(of: "value") } }
        value {
            alt { ref(of: "object") }
            alt { ref(of: "array") }
            alt { tok(of: "string") }
            alt { tok(of: "number") }
            alt { tok(of: "kw-true") }
            alt { tok(of: "kw-false") }
            alt { tok(of: "kw-null") }
        }
        object {
            tok(of: "lbrace")
            opt { ref(of: "members") }
            tok(of: "rbrace")
        }
        members {
            ref(of: "pair")
            many { ref(of: "comma-pair") }
        }
        comma-pair(reuse: true) {
            tok(of: "comma")
            ref(of: "pair")
        }
        pair(reuse: true) {
            tok(of: "string", field: "key")
            tok(of: "colon")
            ref(of: "value", field: "value")
        }
        array {
            tok(of: "lbracket")
            opt { ref(of: "elements") }
            tok(of: "rbracket")
        }
        elements {
            ref(of: "value")
            many { ref(of: "comma-elem") }
        }
        comma-elem(reuse: true) {
            tok(of: "comma")
            ref(of: "value")
        }
    }
}
"#;

/// Carry the actual incremental output (tree + tokens + lex_diags) into the
/// next edit step so multi-step sequences cannot hide drift by resetting to a
/// clean cold parse.
pub(crate) fn chain_incremental(inc: IncrementalResult) -> ParseOutput {
    ParseOutput {
        tree: inc.tree,
        tokens: inc.tokens,
        lex_diags: inc.lex_diags,
        grafted_decls: inc.reused_decls,
    }
}

fn canonical_cst(tree: &CstTree, snap: &Snapshot) -> String {
    let bytes = snap.read_bytes(0, snap.len()).expect("read snapshot bytes");
    let src_hash = sha256_hex(&sha256(&bytes));
    let mut s = format!("SRC_SHA256={src_hash}\n{}", tree.canonical());
    s.push_str(&format!("\nDIAGS={}\n", tree.diags.len()));
    for d in &tree.diags {
        s.push_str(&format!("D {} {} {}\n", d.start, d.end, d.message));
    }
    s
}

struct LocalSnapText<'a>(&'a Snapshot);

impl CtxTokenText for LocalSnapText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .read_bytes(start, end)
            .map(|b| b.as_slice() == want.as_bytes())
            .unwrap_or(false)
    }
}

fn parse_cold(program: &GrammarProgram, scanner: &CompiledScanner, snap: &Snapshot) -> ParseOutput {
    let ctx = LocalSnapText(snap);
    parse_snapshot_with_ctx(program, scanner, snap, &SyntaxBudget::default(), Some(&ctx))
        .expect("cold parse must succeed")
}

fn run_av_auto_str(tag: &str, files: &[(String, String)]) -> String {
    incremental_program(tag, files)
        .and_then(|p| ace_aac_syntax_conformance::m4_native::run_native_env(&p, tag, &[]))
        .unwrap_or_else(|e| panic!("{tag}: {e}"))
}

/// V-01: Parser-020's exact 100-step scalar edit sequence (including syntax
/// error injection at `step % 10 == 4` and recovery at `step % 10 == 5`).
/// Every step asserts byte-exact CST + diagnostic + lossless parity against a
/// clean cold parse and confirms non-zero declaration reuse.
#[test]
fn v01_scalar_100_step_edits_and_reuse() {
    let program =
        compile_profile(AUTO_SOURCE_GRAMMAR, "scalar").expect("compile auto-source scalar profile");
    let scanner = CompiledScanner::compile(&program).expect("compile scanner");
    let store = Rc::new(PageStore::new());

    let mut base = String::new();
    for i in 0..8 {
        base.push_str(&format!("fn f{i}() int {{ return {i} }}\n"));
    }
    let mut cur = base;
    let mut old_snap = Snapshot::from_text(&store, &cur);
    let mut old_out = parse_cold(&program, &scanner, &old_snap);
    let mut total_reused = 0usize;
    let mut error_steps = 0usize;
    let mut recovery_steps = 0usize;

    for step in 0..100usize {
        let (e_start, e_end, ins) = if step % 10 == 4 {
            error_steps += 1;
            let pos = cur.find("return 3").expect("return 3 marker");
            (pos, pos + "return 3".len(), "return".to_string())
        } else if step % 10 == 5 {
            recovery_steps += 1;
            let needle = "fn f3() int { return }";
            let at = cur.find(needle).expect("broken f3 marker");
            (
                at,
                at + needle.len(),
                "fn f3() int { return 3 }".to_string(),
            )
        } else {
            let marker = "fn f3() int { return ";
            let pos = cur.find(marker).expect("f3 marker") + marker.len();
            let close = cur[pos..].find(' ').expect("space after return value") + pos;
            let new_val = if step % 2 == 0 {
                format!("{}", 100 + step)
            } else {
                "3".to_string()
            };
            (pos, close, new_val)
        };

        let edit = Edit {
            start: e_start as u64,
            end: e_end as u64,
            insert: ins.as_bytes().to_vec(),
        };
        let new_snap = old_snap
            .edit(&EditRequest {
                base_revision: old_snap.revision(),
                edits: vec![edit.clone()],
            })
            .expect("snapshot edit");
        let next_cur = format!("{}{ins}{}", &cur[..e_start], &cur[e_end..]);
        assert_eq!(
            new_snap.read_bytes(0, new_snap.len()).unwrap(),
            next_cur.as_bytes()
        );

        let inc = incremental_reparse(
            &program,
            &scanner,
            &old_out,
            &old_snap,
            &new_snap,
            &[edit],
            &SyntaxBudget::default(),
        )
        .expect("incremental reparse");
        let cold = parse_cold(&program, &scanner, &new_snap);
        inc.tree.assert_lossless(&new_snap).expect("inc lossless");
        cold.tree.assert_lossless(&new_snap).expect("cold lossless");

        assert_eq!(
            canonical_cst(&inc.tree, &new_snap),
            canonical_cst(&cold.tree, &new_snap),
            "step {step} incremental CST/diags diverged from clean cold parse"
        );
        if step % 10 == 4 {
            assert!(
                !cold.tree.diags.is_empty(),
                "step {step} injected syntax error must emit diagnostics"
            );
        } else if step % 10 == 5 {
            assert!(
                cold.tree.diags.is_empty(),
                "step {step} recovery must restore zero diagnostics"
            );
        }
        total_reused += inc.reused_decls;

        cur = next_cur;
        old_snap = new_snap;
        old_out = chain_incremental(inc);
    }
    assert_eq!(error_steps, 10);
    assert_eq!(recovery_steps, 10);
    assert!(
        total_reused > 0,
        "100-step scalar sequence must reuse untouched declarations"
    );
}

/// T-00 / T-02b ②: repo-replayable 100-step chained JSON incremental edit
/// sequence (`old_out = chain_incremental(inc)`), including 10 syntax-error
/// steps and 10 recovery steps. Every step asserts lossless reconstruction,
/// byte-exact CST + diagnostic parity against a clean cold parse, and
/// non-zero declaration reuse across untouched top-level JSON objects.
#[test]
fn v01_json_100_step_chained_edits_and_reuse() {
    let program = compile_grammar(JSON_GRAMMAR).expect("compile frozen JSON grammar");
    let scanner = CompiledScanner::compile(&program).expect("compile JSON scanner");
    let store = Rc::new(PageStore::new());

    let mut base = String::new();
    for i in 0..8 {
        base.push_str(&format!("{{\"id\": {i}, \"ok\": true}}\n"));
    }
    let mut cur = base;
    let mut old_snap = Snapshot::from_text(&store, &cur);
    let mut old_out = parse_cold(&program, &scanner, &old_snap);
    let mut total_reused = 0usize;
    let mut error_steps = 0usize;
    let mut recovery_steps = 0usize;

    for step in 0..100usize {
        let (e_start, e_end, ins) = if step % 10 == 4 {
            error_steps += 1;
            let needle = "{\"id\": 3, \"ok\": true}";
            let pos = cur.find(needle).expect("item 3 marker");
            (pos, pos + needle.len(), "{\"id\": 3, \"ok\": }".to_string())
        } else if step % 10 == 5 {
            recovery_steps += 1;
            let needle = "{\"id\": 3, \"ok\": }";
            let pos = cur.find(needle).expect("broken item 3 marker");
            (
                pos,
                pos + needle.len(),
                "{\"id\": 3, \"ok\": true}".to_string(),
            )
        } else {
            let marker = "{\"id\": 3, \"ok\": ";
            let pos = cur.find(marker).expect("item 3 value marker") + marker.len();
            let close = cur[pos..].find('}').expect("closing brace") + pos;
            let new_val = if step % 2 == 0 { "false" } else { "true" };
            (pos, close, new_val.to_string())
        };

        let edit = Edit {
            start: e_start as u64,
            end: e_end as u64,
            insert: ins.as_bytes().to_vec(),
        };
        let new_snap = old_snap
            .edit(&EditRequest {
                base_revision: old_snap.revision(),
                edits: vec![edit.clone()],
            })
            .expect("json snapshot edit");
        let next_cur = format!("{}{ins}{}", &cur[..e_start], &cur[e_end..]);
        assert_eq!(
            new_snap.read_bytes(0, new_snap.len()).unwrap(),
            next_cur.as_bytes()
        );

        let inc = incremental_reparse(
            &program,
            &scanner,
            &old_out,
            &old_snap,
            &new_snap,
            &[edit],
            &SyntaxBudget::default(),
        )
        .expect("json incremental reparse");
        let cold = parse_cold(&program, &scanner, &new_snap);
        inc.tree
            .assert_lossless(&new_snap)
            .expect("json inc lossless");
        cold.tree
            .assert_lossless(&new_snap)
            .expect("json cold lossless");
        assert_eq!(
            canonical_cst(&inc.tree, &new_snap),
            canonical_cst(&cold.tree, &new_snap),
            "json step {step} incremental CST/diags diverged from clean cold parse"
        );
        if step % 10 == 4 {
            assert!(
                !cold.tree.diags.is_empty(),
                "json step {step} syntax error must emit diagnostics"
            );
        } else if step % 10 == 5 {
            assert!(
                cold.tree.diags.is_empty(),
                "json step {step} recovery must restore zero diagnostics"
            );
        }
        total_reused += inc.reused_decls;

        cur = next_cur;
        old_snap = new_snap;
        old_out = chain_incremental(inc);
    }
    assert_eq!(error_steps, 10);
    assert_eq!(recovery_steps, 10);
    assert!(
        total_reused > 0,
        "100-step chained JSON sequence must reuse untouched top-level items"
    );
}

/// T-00 / T-02b ②: real AV chained incremental replay on the locked 5-module
/// `scalar` generated bundle (`old_out = inc` across cold -> valid edit ->
/// syntax error -> recovery -> valid edit). Compares every step byte-for-byte
/// against a fresh cold generated parse, checks lossless reconstruction, and
/// asserts `reused_decls > 0`.
#[test]
fn v01_generated_scalar_chained_incremental_on_av() {
    let files = scalar_chain_modules();
    let out = run_av_auto_str("v01-gen-scalar-chain", &files);
    let parts: Vec<&str> = out.split('|').collect();
    assert_eq!(parts.len(), 4, "unexpected AV chain report: {out}");
    for (idx, p) in parts.iter().enumerate() {
        let step_num = idx + 1;
        let rhs = p
            .split_once('=')
            .unwrap_or_else(|| panic!("bad step {step_num} report: {out}"))
            .1;
        let fields: Vec<&str> = rhs.split(':').collect();
        assert_eq!(fields.len(), 4, "step {step_num} fields: {out}");
        let matched: usize = fields[0].parse().expect("matched");
        let reused: usize = fields[1].parse().expect("reused");
        let diags: usize = fields[2].parse().expect("diags");
        let lossless: usize = fields[3].parse().expect("lossless");
        assert_eq!(matched, 1, "step {step_num} mismatch vs cold: {out}");
        assert_eq!(
            lossless, 0,
            "step {step_num} assert_lossless must return 0: {out}"
        );
        assert!(
            reused > 0,
            "step {step_num} must reuse untouched decls: {out}"
        );
        if step_num == 2 {
            assert!(
                diags > 0,
                "step 2 error edit must produce diagnostics: {out}"
            );
        } else {
            assert_eq!(diags, 0, "step {step_num} must be diagnostic-free: {out}");
        }
    }
}

/// V-01: verify `aac/syntax/syntax_incremental.at`'s new identity-bound gate
/// `incremental_lex_bound` rejects empty identity, mismatched identity, and
/// cancelled edits on real AV (leaving `toks_out` empty), while allowing an
/// identical non-empty identity to enter `incremental_lex`.
#[test]
fn v01_auto_incremental_lex_bound_gate() {
    let files = lex_bound_modules();
    let out = run_av_auto_str("v01-lex-bound", &files);
    // Mismatch/empty -> rc=0, fb=5 (fb_frontend_mismatch), toks_out len=0.
    // Cancelled -> rc=0, fb=6 (fb_cancelled), toks_out len=0.
    // Same non-empty id -> passes gate into incremental_lex on empty input -> rc=0, fb=2 (fb_no_convergence), toks_out len=0.
    assert_eq!(out, "0:5:0|0:5:0|0:5:0|0:6:0|0:2:0");
}

/// V-01: replay representative PLAN-1424 (CRLF/CJK/emoji + format string
/// interpolation & broken-delimiter recovery) and PLAN-1425 (ordinary fn +
/// AGE component event + config pair) samples through incremental edit and
/// assert exact parity with clean cold parse.
#[test]
fn v01_replay_1424_and_1425_samples() {
    let store = Rc::new(PageStore::new());

    // 1424 samples on auto-source (`auto` profile).
    let base_prog = compile_profile(AUTO_SOURCE_GRAMMAR, "auto").expect("auto-source program");
    let base_scan = CompiledScanner::compile(&base_prog).expect("auto-source scanner");

    let s1424_cjk_old =
        "fn helper() int { return 1 }\nfn main() int {\r\n    // 中文注释 😀\r\n    return 1\r\n}\r\nfn tail() int { return 2 }\n";
    let s1424_cjk_new =
        "fn helper() int { return 1 }\nfn main() int {\r\n    // 中文注释 😀\r\n    return 2\r\n}\r\nfn tail() int { return 2 }\n";
    let p_old = s1424_cjk_old.find("return 1\r\n").unwrap();
    let edit_cjk = Edit {
        start: p_old as u64,
        end: (p_old + "return 1".len()) as u64,
        insert: b"return 2".to_vec(),
    };
    let sn0 = Snapshot::from_text(&store, s1424_cjk_old);
    let sn1 = sn0
        .edit(&EditRequest {
            base_revision: 0,
            edits: vec![edit_cjk.clone()],
        })
        .unwrap();
    assert_eq!(
        sn1.read_bytes(0, sn1.len()).unwrap(),
        s1424_cjk_new.as_bytes()
    );
    let o0 = parse_cold(&base_prog, &base_scan, &sn0);
    let inc_cjk = incremental_reparse(
        &base_prog,
        &base_scan,
        &o0,
        &sn0,
        &sn1,
        &[edit_cjk],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let cold_cjk = parse_cold(&base_prog, &base_scan, &sn1);
    inc_cjk.tree.assert_lossless(&sn1).unwrap();
    assert_eq!(
        canonical_cst(&inc_cjk.tree, &sn1),
        canonical_cst(&cold_cjk.tree, &sn1)
    );
    assert!(cold_cjk.tree.diags.is_empty());
    assert!(
        inc_cjk.reused_decls > 0,
        "1424 CJK/CRLF edit must reuse untouched fn helper()"
    );

    // 1424 real f-string interpolation (`f"..."`, parsed natively under
    // `age-package` via `age-format-string`) break -> chained repair.
    let fstr_prog = compile_profile(AUTO_SOURCE_GRAMMAR, "age-package")
        .expect("age-package program for native f-string");
    let fstr_scan = CompiledScanner::compile(&fstr_prog).expect("age-package scanner");
    let s1424_fstr_ok = "// first line\r\nfn helper() int { return 1 }\r\nfn main() int { let s = f\"😀 ${1 + 2}\"\r\n return 1 }\r\nfn tail() int { return 2 }\r\n";
    let s1424_fstr_bad = "// first line\r\nfn helper() int { return 1 }\r\nfn main() int { let s = f\"😀 ${1 + 2}\r\n return 1 }\r\nfn tail() int { return 2 }\r\n";
    let fx_at = s1424_fstr_ok.find("}\"\r\n").unwrap();
    let e_break = Edit {
        start: fx_at as u64,
        end: (fx_at + "}".len() + 1) as u64,
        insert: b"}".to_vec(),
    };
    let fs0 = Snapshot::from_text(&store, s1424_fstr_ok);
    let fs_bad = fs0
        .edit(&EditRequest {
            base_revision: 0,
            edits: vec![e_break.clone()],
        })
        .unwrap();
    assert_eq!(
        fs_bad.read_bytes(0, fs_bad.len()).unwrap(),
        s1424_fstr_bad.as_bytes()
    );
    let fo0 = parse_cold(&fstr_prog, &fstr_scan, &fs0);
    let finc_bad = incremental_reparse(
        &fstr_prog,
        &fstr_scan,
        &fo0,
        &fs0,
        &fs_bad,
        &[e_break],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let fcold_bad = parse_cold(&fstr_prog, &fstr_scan, &fs_bad);
    assert_eq!(
        canonical_cst(&finc_bad.tree, &fs_bad),
        canonical_cst(&fcold_bad.tree, &fs_bad)
    );
    assert!(
        !fcold_bad.tree.diags.is_empty(),
        "broken real f-string must diagnose"
    );
    // Unclosed quote naturally scans to EOF, so incremental_lex may fall back
    // without grafting; parity with clean cold parse must still hold.

    let e_fix = Edit {
        start: fx_at as u64,
        end: (fx_at + "}".len()) as u64,
        insert: b"}\"".to_vec(),
    };
    let fs_fix = fs_bad
        .edit(&EditRequest {
            base_revision: fs_bad.revision(),
            edits: vec![e_fix.clone()],
        })
        .unwrap();
    let finc_bad_out = chain_incremental(finc_bad);
    let finc_fix = incremental_reparse(
        &fstr_prog,
        &fstr_scan,
        &finc_bad_out,
        &fs_bad,
        &fs_fix,
        &[e_fix],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let fcold_fix = parse_cold(&fstr_prog, &fstr_scan, &fs_fix);
    finc_fix.tree.assert_lossless(&fs_fix).unwrap();
    assert_eq!(
        canonical_cst(&finc_fix.tree, &fs_fix),
        canonical_cst(&fcold_fix.tree, &fs_fix)
    );
    assert!(
        fcold_fix.tree.diags.is_empty(),
        "repaired real f-string must be clean: {:?}",
        fcold_fix.tree.diags
    );

    // Chain one balanced edit inside the real f-string to assert declaration reuse.
    let val_at = s1424_fstr_ok.find("1 + 2").unwrap() + "1 + ".len();
    let e_fval = Edit {
        start: val_at as u64,
        end: (val_at + 1) as u64,
        insert: b"9".to_vec(),
    };
    let fs_val = fs_fix
        .edit(&EditRequest {
            base_revision: fs_fix.revision(),
            edits: vec![e_fval.clone()],
        })
        .unwrap();
    let finc_fix_out = chain_incremental(finc_fix);
    let finc_val = incremental_reparse(
        &fstr_prog,
        &fstr_scan,
        &finc_fix_out,
        &fs_fix,
        &fs_val,
        &[e_fval],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let fcold_val = parse_cold(&fstr_prog, &fstr_scan, &fs_val);
    finc_val.tree.assert_lossless(&fs_val).unwrap();
    assert_eq!(
        canonical_cst(&finc_val.tree, &fs_val),
        canonical_cst(&fcold_val.tree, &fs_val)
    );
    assert!(fcold_val.tree.diags.is_empty());
    assert!(
        finc_val.reused_decls > 0,
        "balanced real f-string edit must reuse untouched declarations"
    );

    // 1425 AGE event sample on auto-age overlay (`age-component` profile)
    // with an untouched sibling declaration so reuse is asserted.
    let age_prog =
        compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some("age-component"), &[OVERLAY_AGE])
            .expect("auto-age overlay program");
    let age_scan = CompiledScanner::compile(&age_prog).expect("auto-age scanner");
    let s1425_age_old = "node Other {\n    view {\n        text \"x\" {}\n    }\n}\nnode M {\n    msg Msg {\n        Add(int)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"t\" {}\n    }\n}\nnode Tail {\n    view {\n        text \"z\" {}\n    }\n}\n";
    let age_pos = s1425_age_old.find(".count += delta").unwrap();
    let e_age = Edit {
        start: age_pos as u64,
        end: (age_pos + ".count += delta".len()) as u64,
        insert: b".count += 7".to_vec(),
    };
    let a0 = Snapshot::from_text(&store, s1425_age_old);
    let a1 = a0
        .edit(&EditRequest {
            base_revision: 0,
            edits: vec![e_age.clone()],
        })
        .unwrap();
    let ao0 = parse_cold(&age_prog, &age_scan, &a0);
    let ainc = incremental_reparse(
        &age_prog,
        &age_scan,
        &ao0,
        &a0,
        &a1,
        &[e_age],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let acold = parse_cold(&age_prog, &age_scan, &a1);
    ainc.tree.assert_lossless(&a1).unwrap();
    assert_eq!(
        canonical_cst(&ainc.tree, &a1),
        canonical_cst(&acold.tree, &a1)
    );
    assert!(acold.tree.diags.is_empty());
    assert!(
        ainc.reused_decls > 0,
        "1425 AGE edit must reuse untouched node Other"
    );

    // 1425 config-document sample on auto-config overlay with untouched
    // top-level declarations so reuse is asserted.
    let cfg_prog = compile_profile_overlay(
        AUTO_SOURCE_GRAMMAR,
        Some("config-document"),
        &[OVERLAY_CONFIG],
    )
    .expect("auto-config overlay program");
    let cfg_scan = CompiledScanner::compile(&cfg_prog).expect("auto-config scanner");
    let s1425_cfg_old =
        "name: \"demo\"\nversion: \"1\"\nport: 8080\nmode: \"dev\"\nowner: \"team\"\n";
    let cfg_pos = s1425_cfg_old.find("8080").unwrap();
    let e_cfg = Edit {
        start: cfg_pos as u64,
        end: (cfg_pos + 4) as u64,
        insert: b"9090".to_vec(),
    };
    let c0 = Snapshot::from_text(&store, s1425_cfg_old);
    let c1 = c0
        .edit(&EditRequest {
            base_revision: 0,
            edits: vec![e_cfg.clone()],
        })
        .unwrap();
    let co0 = parse_cold(&cfg_prog, &cfg_scan, &c0);
    let cinc = incremental_reparse(
        &cfg_prog,
        &cfg_scan,
        &co0,
        &c0,
        &c1,
        &[e_cfg],
        &SyntaxBudget::default(),
    )
    .unwrap();
    let ccold = parse_cold(&cfg_prog, &cfg_scan, &c1);
    cinc.tree.assert_lossless(&c1).unwrap();
    assert_eq!(
        canonical_cst(&cinc.tree, &c1),
        canonical_cst(&ccold.tree, &c1)
    );
    assert!(ccold.tree.diags.is_empty());
    // Note: `auto-config.at` wraps all `cfg-line` entries inside a single
    // top-level `cfg-document-item` rule with no `reuse: true` attribute, so
    // `cinc.reused_decls` is legitimately 0 for config-only documents.
    // We assert the exact observed reuse count rather than hiding it; when
    // upstream adds `reuse: true` on `cfg-line`/`cfg-pair` this will flip > 0.
    assert_eq!(
        cinc.reused_decls, 0,
        "update expectation if auto-config overlay gains per-entry reuse"
    );
}

/// V-03: compile `auto-source.at` with all four frozen overlays, assert
/// distinct grammar identities, verify incremental == clean cold parity for
/// each overlay, and confirm an injected wrong-source copy is caught.
#[test]
fn v03_four_overlays_parity_and_error_source_injection() {
    let store = Rc::new(PageStore::new());
    let cases: [(&str, Option<&str>, &str, &str, &str, &str, &str, &str); 4] = [
        (
            "auto-age.at",
            Some("age-component"),
            OVERLAY_AGE,
            "node A {\n    model {\n        count int = 0\n    }\n    view {\n        text \"a\" {}\n    }\n}\n",
            "0",
            "1",
            "9",
            "x",
        ),
        (
            "auto-config.at",
            Some("config-document"),
            OVERLAY_CONFIG,
            "title: \"app\"\nretries: 3\n",
            "3",
            "5",
            "7",
            "z",
        ),
        (
            "auto-file-mode.at",
            Some("auto"),
            OVERLAY_FILE_MODE,
            "#[script]\nfn main() int { return 1 }\n",
            "1",
            "2",
            "8",
            "k",
        ),
        (
            "auto-ui-component.at",
            Some("age-component"),
            OVERLAY_UI_COMPONENT,
            "node Card { view { text \"hi\" {} } }\n",
            "hi",
            "yo",
            "zz",
            "\"\"",
        ),
    ];

    let mut seen_hashes = BTreeSet::new();
    for (name, profile, ov_src, src, needle, repl, eq_lit, eq_struct) in cases {
        assert_eq!(
            repl.len(),
            eq_lit.len(),
            "{name}: literal swap must be equal-length"
        );
        assert_eq!(
            repl.len(),
            eq_struct.len(),
            "{name}: structural swap must be equal-length"
        );
        let ov_sha = sha256_hex(&sha256(ov_src.as_bytes()));
        assert!(
            seen_hashes.insert(ov_sha),
            "overlay {name} must have unique digest"
        );
        let prog = compile_profile_overlay(AUTO_SOURCE_GRAMMAR, profile, &[ov_src])
            .unwrap_or_else(|e| panic!("compile overlay {name}: {e:?}"));
        let scan = CompiledScanner::compile(&prog)
            .unwrap_or_else(|e| panic!("compile scanner {name}: {e:?}"));
        let pos = src.find(needle).unwrap();
        let edit = Edit {
            start: pos as u64,
            end: (pos + needle.len()) as u64,
            insert: repl.as_bytes().to_vec(),
        };
        let expected_src = format!("{}{repl}{}", &src[..pos], &src[pos + needle.len()..]);
        let s0 = Snapshot::from_text(&store, src);
        let s1 = s0
            .edit(&EditRequest {
                base_revision: 0,
                edits: vec![edit.clone()],
            })
            .unwrap();
        let o0 = parse_cold(&prog, &scan, &s0);
        let inc = incremental_reparse(
            &prog,
            &scan,
            &o0,
            &s0,
            &s1,
            &[edit],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let cold = parse_cold(&prog, &scan, &s1);
        inc.tree.assert_lossless(&s1).unwrap();
        let inc_dump = canonical_cst(&inc.tree, &s1);
        let cold_dump = canonical_cst(&cold.tree, &s1);
        assert_eq!(
            inc_dump, cold_dump,
            "overlay {name}: incremental must equal clean cold parse"
        );
        assert!(
            cold.tree.diags.is_empty(),
            "overlay {name} unexpected diags"
        );

        // Negative control 1: equal-length same-kind literal swap (caught by SRC_SHA256-bound dump).
        let tampered_lit = format!("{}{eq_lit}{}", &src[..pos], &src[pos + needle.len()..]);
        assert_eq!(tampered_lit.len(), expected_src.len());
        assert_ne!(tampered_lit, expected_src);
        let s_wrong_lit = Snapshot::from_text(&store, &tampered_lit);
        let wrong_lit_dump =
            canonical_cst(&parse_cold(&prog, &scan, &s_wrong_lit).tree, &s_wrong_lit);
        assert_ne!(
            inc_dump, wrong_lit_dump,
            "overlay {name}: comparator must detect equal-length literal swap"
        );

        // Negative control 2: equal-length token-kind/structural swap (caught by raw CST itself).
        let tampered_struct = format!("{}{eq_struct}{}", &src[..pos], &src[pos + needle.len()..]);
        assert_eq!(tampered_struct.len(), expected_src.len());
        assert_ne!(tampered_struct, expected_src);
        let s_wrong_struct = Snapshot::from_text(&store, &tampered_struct);
        let wrong_struct_tree = parse_cold(&prog, &scan, &s_wrong_struct).tree;
        assert_ne!(
            inc.tree.canonical(),
            wrong_struct_tree.canonical(),
            "overlay {name}: raw CST must diverge on equal-length structural swap"
        );
    }
    assert_eq!(seen_hashes.len(), 4);
}

/// V-02: verify Auto `store.at` and `query.at` compile cleanly under the
/// `ace-aac-frontend` lane and reject cross-axis reuse on real AV.
#[test]
fn v02_store_and_query_frontend_identity_on_av() {
    let files = store_query_modules();
    let out = run_av_auto_str("v02-store-query-av", &files);
    let mut parts = out.split('|');
    assert_eq!(parts.next(), Some("00010203040506070800010203040506"));
    assert_eq!(parts.next(), Some("00010203040506"));
    let ids: Vec<&str> = parts.next().unwrap().split(',').collect();
    assert_eq!(ids.len(), 9);
    assert_eq!(ids[0], ids[7], "switch-back must restore baseline key");
    for i in 1..7 {
        assert_ne!(ids[0], ids[i], "axis switch #{i} must invalidate key");
    }
    // PLAN-1431 (1426 gap ③): the report re-digests the SAME overlay list
    // after the baseline derivation — equal only if `overlay_order_digest`
    // left the caller's list intact (the old `remove(0)` loop drained it).
    assert_eq!(ids[8].len(), 64, "the overlay digest itself: {ids:?}");
    assert!(ids[8].bytes().all(|b| b.is_ascii_hexdigit()));
    // PLAN-1431: bound-restore taxonomy 0 admit / 1 no record / 2 corrupt /
    // 8 frontend switched / 7 cancelled / 8 empty current frontend /
    // 1 both empty; bound-reuse 0 / 1 / 5 / 5 / 6; every empty axis fails
    // closed; `"" == ""` never matches.
    assert_eq!(parts.next(), Some("00010208070801"));
    assert_eq!(parts.next(), Some("0001050506"));
    assert_eq!(parts.next(), Some("same"));
    assert_eq!(parts.next(), Some("11111111111111"));
    assert_eq!(parts.next(), Some("0,1,0,0"));
    assert_eq!(parts.next(), None);
}

// ---------------------------------------------------------------------------
// PLAN-1453: generated-frontend chained incremental state, independent cold
// expectation, explicit cold-build/fallback recording and reuse witnesses.
//
// The chained driver below is composed only from PUBLIC entry points of the
// relocked generated bundle (PLAN-1451, auto-parser@c72274c): the diag-aware
// incremental lexer, the reuse-aware parser, the CST/AST canonical forms and
// the tree accessors. Each step carries the ACTUAL previous incremental
// output (tokens, lex diagnostics, tree) into the next step; the cold parse of
// the new text is computed independently and compared once per step. A step
// that cannot take the incremental path is cold-built with a recorded reason
// (`fb`), never silently passed off as reuse.
// ---------------------------------------------------------------------------

include!("incremental_inputs.rs");

fn incremental_program(
    tag: &str,
    mods: &[(String, String)],
) -> Result<ace_aac_syntax_conformance::m4_native::NativeProgram, String> {
    #[cfg(not(windows))]
    {
        ace_aac_syntax_conformance::m4_native::native_program(tag, mods)
    }
    #[cfg(windows)]
    {
        use ace_aac_syntax_conformance::m4_generated_replay::closure_identity;
        use ace_aac_syntax_conformance::m4_native::NativeProgram;
        use std::path::PathBuf;

        // The Win64 compiler can exceed the original 10 s case budget on its
        // own. Preparation never runs an edit. Each timed case verifies its
        // inputs and starts the real driver, including both cold controls.
        let root = std::env::var_os("M4_INCREMENTAL_REPLAY_ROOT")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("M4_GENERATED_REPLAY_ROOT").map(|p| PathBuf::from(p).join("incremental")))
            .ok_or("run m4-generated-replay prepare-native-incremental all <dir> and set M4_INCREMENTAL_REPLAY_ROOT")?;
        if !root.is_absolute() {
            return Err("incremental replay root must be absolute".into());
        }
        let dir = root.join(tag);
        let exe = dir.join("driver");
        // Windows can select driver.exe instead of an extensionless driver.
        // Admit only the three files emitted by publish_native.
        let mut entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .map(|entry| entry.map(|e| e.file_name()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        entries.sort();
        if entries != ["IDENTITY", "MANIFEST", "driver"] {
            return Err(format!("unexpected incremental replay members: {tag}"));
        }
        let read = |name: &str| {
            use std::os::windows::fs::MetadataExt;
            let path = dir.join(name);
            let meta = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
            if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
                return Err(format!("not a regular replay input: {}", path.display()));
            }
            std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))
        };
        let driver = read("driver")?;
        let manifest = format!(
            "m4-1452-replay-native/1\nkind\tincremental\nconfig\t{tag}\nclosure\t{}\ndriver\t{}\t{}\n",
            closure_identity(mods), driver.len(), blake3::hash(&driver).to_hex()
        );
        let id = blake3::hash(format!("m4-1452-native/1|{manifest}").as_bytes());
        if read("MANIFEST")? != manifest.as_bytes()
            || read("IDENTITY")? != format!("{}\n", id.to_hex()).as_bytes()
        {
            return Err(format!("stale or changed incremental driver: {tag}"));
        }
        Ok(NativeProgram { dir, exe })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ChainRow {
    step: usize,
    matched: usize,
    fb: usize,
    reused: usize,
    reusedc: usize,
    diags: usize,
    rescan: usize,
    tokdiff: i64,
    canondiff: i64,
    diagdiff: i64,
    astdiff: i64,
    lossless: i64,
    /// Top-level declarations offered as graft candidates in this step.
    cands: usize,
    /// Lex diagnostics carried from the previous state into this step.
    old_lexd: usize,
    inc_diags: String,
    fresh_diags: String,
}

#[derive(Debug)]
struct ChainReport {
    decls: usize,
    init_diags: usize,
    rows: Vec<ChainRow>,
    /// Set when the driver refused a step before parsing it.
    bad_bounds: Option<usize>,
    raw: String,
}

fn run_gen_chain(
    profile: &str,
    tag: &str,
    src: &str,
    steps: &[GenStep],
    sub_cold: usize,
    tamper_at: i64,
    tamper_kind: usize,
) -> ChainReport {
    let started = std::time::Instant::now();
    let mods = chain_modules(profile, src, steps, sub_cold, tamper_at, tamper_kind);
    // The chained driver performs two full parses plus canonical/lossless/AST
    // projections per step; the a2x default work budget (2^24 WU) is exhausted
    // after ~25 such steps (`trap:Budget`), so the explicit runtime budget is
    // raised for the native run only. 2^27 is the smallest power of two that
    // completes the 100-step case (measured 2026-12-24, Spark ARM64).
    let program = incremental_program(tag, &mods).unwrap_or_else(|e| panic!("{tag}: {e}"));
    let out = ace_aac_syntax_conformance::m4_native::run_native_env(
        &program,
        tag,
        &[("A2X_RT_BUDGET", "134217728")],
    )
    .unwrap_or_else(|e| panic!("{tag}: {e}"));
    let mut lines = out.lines();
    let init = lines
        .next()
        .unwrap_or_else(|| panic!("{tag}: empty report"));
    let init_fields: Vec<&str> = init.split(' ').collect();
    assert_eq!(init_fields[0], "INIT", "{tag}: {out}");
    let (decls, init_diags): (usize, usize) = (
        init_fields[1].parse().expect("decl count"),
        init_fields[2].parse().expect("diag count"),
    );
    let mut rows = Vec::new();
    let mut bad_bounds = None;
    let mut rest: Vec<&str> = lines.collect();
    while let Some(line) = rest.first() {
        if let Some(step) = line.strip_prefix("BAD_BOUNDS ") {
            bad_bounds = Some(step.parse().expect("bad bounds step"));
            rest.remove(0);
            continue;
        }
        let fields: Vec<&str> = line.split(':').collect();
        assert!(fields.len() == 14, "{tag}: malformed row {line:?} in {out}");
        let inc = rest[1].strip_prefix("INC ").expect("INC diag line");
        let fresh = rest[2].strip_prefix("FRESH ").expect("FRESH diag line");
        let p = |i: usize| fields[i].parse().expect("row field");
        rows.push(ChainRow {
            step: p(0),
            matched: p(1),
            fb: p(2),
            reused: p(3),
            reusedc: p(4),
            diags: p(5),
            rescan: p(6),
            tokdiff: fields[7].parse().expect("tokdiff"),
            canondiff: fields[8].parse().expect("canondiff"),
            diagdiff: fields[9].parse().expect("diagdiff"),
            astdiff: fields[10].parse().expect("astdiff"),
            lossless: fields[11].parse().expect("lossless"),
            cands: fields[12].parse().expect("cands"),
            old_lexd: fields[13].parse().expect("oldlexd"),
            inc_diags: inc.to_string(),
            fresh_diags: fresh.to_string(),
        });
        rest.drain(..3);
    }
    println!(
        "PLAN-1453 {tag}: {} steps in {:.3}s",
        rows.len(),
        started.elapsed().as_secs_f64()
    );
    ChainReport {
        decls,
        init_diags,
        rows,
        bad_bounds,
        raw: out,
    }
}

fn assert_chained_rows(report: &ChainReport, steps: usize) {
    assert_eq!(report.bad_bounds, None, "{}", report.raw);
    assert_eq!(report.rows.len(), steps, "{}", report.raw);
    for row in &report.rows {
        assert_eq!(
            (row.matched, row.lossless, row.astdiff),
            (1, 0, 0),
            "step {} diverged from the independent cold parse: {:?}",
            row.step,
            row
        );
        assert_eq!(row.inc_diags, row.fresh_diags, "step {}", row.step);
    }
}

/// Independent Rust reference: the same steps through
/// `ace_syntax_runtime::edit::incremental_reparse`, recording the runtime's
/// own fallback reason and reuse counters per step.
struct RustRow {
    fb: Option<&'static str>,
    reused: usize,
    diags: usize,
}

fn rust_chain(
    program: &GrammarProgram,
    scanner: &CompiledScanner,
    src: &str,
    steps: &[GenStep],
) -> Vec<RustRow> {
    let store = Rc::new(PageStore::new());
    let mut text = src.to_string();
    let mut snap = Snapshot::from_text(&store, &text);
    let mut out = parse_cold(program, scanner, &snap);
    let mut rows = Vec::new();
    for step in steps {
        let edit = Edit {
            start: step.start as u64,
            end: step.end as u64,
            insert: step.insert.clone(),
        };
        let next = snap
            .edit(&EditRequest {
                base_revision: snap.revision(),
                edits: vec![edit.clone()],
            })
            .expect("rust snapshot edit");
        text = format!(
            "{}{}{}",
            &text[..step.start],
            String::from_utf8_lossy(&step.insert),
            &text[step.end..]
        );
        assert_eq!(next.read_bytes(0, next.len()).unwrap(), text.as_bytes());
        let inc = incremental_reparse(
            program,
            scanner,
            &out,
            &snap,
            &next,
            &[edit],
            &SyntaxBudget::default(),
        )
        .expect("rust incremental reparse");
        let cold = parse_cold(program, scanner, &next);
        inc.tree.assert_lossless(&next).expect("rust inc lossless");
        assert_eq!(
            canonical_cst(&inc.tree, &next),
            canonical_cst(&cold.tree, &next),
            "rust step {} diverged",
            rows.len()
        );
        rows.push(RustRow {
            fb: inc.fallback.as_ref().map(|f| match f {
                FallbackReason::UnterminatedAtCheckpoint => "unterminated",
                FallbackReason::NoConvergence => "no-convergence",
                FallbackReason::ComplexEdits => "complex",
                FallbackReason::ContextualLineText => "contextual",
            }),
            reused: inc.reused_decls,
            diags: cold.tree.diags.len(),
        });
        snap = next;
        out = chain_incremental(inc);
    }
    rows
}

fn scalar_program() -> (GrammarProgram, CompiledScanner) {
    let program =
        compile_profile(AUTO_SOURCE_GRAMMAR, "scalar").expect("compile auto-source scalar profile");
    let scanner = CompiledScanner::compile(&program).expect("compile scanner");
    (program, scanner)
}

/// The `12@p..p+1` lex diagnostics of a rendered list.
fn lex_diag_positions(rendered: &str) -> Vec<usize> {
    rendered
        .split(';')
        .filter(|e| e.starts_with("12@"))
        .map(|e| {
            e[3..]
                .split_once("..")
                .expect("range")
                .0
                .parse()
                .expect("offset")
        })
        .collect()
}

/// V-01 (T-02): 100 chained valid/error/repair edits on the SAME relocked
/// generated `scalar` configuration as the 4-step 1426 case. Every step
/// carries the real previous incremental state, matches the independent cold
/// parse on tokens, CST, diagnostics (kind/span/order) and the projected AST,
/// and takes the same incremental/cold-build path as the independent Rust
/// runtime.
#[test]
fn v01_generated_scalar_100_step_chained_mixed_edits() {
    let started = std::time::Instant::now();
    let (base, steps) = scalar_mixed_inputs();
    let report = run_gen_chain("scalar", "p1453-v01-scalar-100", &base, &steps, 0, -1, 0);
    assert_chained_rows(&report, 100);
    let (program, scanner) = scalar_program();
    let rust = rust_chain(&program, &scanner, &base, &steps);
    let mut error_steps = 0usize;
    let mut reused_total = 0usize;
    for (gen, r) in report.rows.iter().zip(&rust) {
        assert_eq!(
            (gen.fb != 0, r.fb.is_some()),
            (false, false),
            "step {}: incremental path expected on both sides (gen fb={}, rust {:?})",
            gen.step,
            gen.fb,
            r.fb
        );
        // PLAN-1453 F-01 (frozen, handed to auto-parser): the relocked
        // generated parser grafts at most ONE declaration per parse and only
        // from the unchanged prefix; the suffix-aligned candidates are always
        // reparsed although offered. The Rust runtime grafts all but one
        // adjacent declaration (6 of the 7 candidates; 5 on the whole-line
        // repair steps). The trees stay equal, so this is a reuse deficit,
        // not a content divergence.
        assert_eq!((gen.cands, gen.reused), (7, 1), "step {}", gen.step);
        assert_eq!(
            r.reused,
            if gen.step % 10 == 5 { 5 } else { 6 },
            "rust step {}",
            gen.step
        );
        assert_eq!(gen.diags, r.diags, "step {} diagnostic count", gen.step);
        if gen.diags > 0 {
            error_steps += 1;
        }
        reused_total += gen.reused;
    }
    assert_eq!(error_steps, 10, "ten injected syntax-error steps");
    assert_eq!(reused_total, 100);
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
    println!(
        "PLAN-1453 V-01 generated 100-step chain: PASS reused_total={reused_total} ({:.3}s)",
        started.elapsed().as_secs_f64()
    );
}

/// V-01 (T-01): replay 1096 on its generated bundle and name the cause of
/// each zero-reuse step; replay a Config document and name its zero reuse.
#[test]
fn v01_generated_replays_1096_and_config_with_reuse_causes() {
    let started = std::time::Instant::now();
    let (src1096, steps1096) = replay_1096_inputs();
    let r1096 = run_gen_chain("scalar", "p1453-v01-1096", src1096, &steps1096, 0, -1, 0);
    assert_chained_rows(&r1096, 3);
    assert_eq!(r1096.decls, 2);
    let (program, scanner) = scalar_program();
    let rust1096 = rust_chain(&program, &scanner, src1096, &steps1096);
    for (gen, r) in r1096.rows.iter().zip(&rust1096) {
        assert_eq!(gen.fb != 0, r.fb.is_some(), "1096 step {}", gen.step);
    }
    // Cause of the two frozen zero-reuse values (PLAN-1432): the sample ends
    // at the closing brace, so deleting and re-inserting it leaves no suffix
    // the rescanner can align on (K = 8). Both steps are classified cold
    // builds (`fb = 2`, runtime `NoConvergence`) — an explicit fallback, not a
    // grammar limit and not silent reuse.
    assert_eq!(
        (r1096.rows[0].fb, r1096.rows[0].reused, r1096.rows[0].cands),
        (2, 0, 0),
        "{:?}",
        r1096.rows[0]
    );
    assert_eq!(
        (r1096.rows[1].fb, r1096.rows[1].reused, r1096.rows[1].cands),
        (2, 0, 0),
        "{:?}",
        r1096.rows[1]
    );
    assert_eq!(
        (rust1096[0].fb, rust1096[1].fb),
        (Some("no-convergence"), Some("no-convergence"))
    );
    assert_eq!((r1096.rows[0].diags, r1096.rows[1].diags), (1, 0));
    // The third edit is inside `fn twice`, away from the end: a true
    // incremental step. Its only untouched declaration (`fn main`) lies in
    // the suffix; neither runtime grafts it here (generated: F-01; the Rust
    // runtime reports 0 on the same step). Reuse 0 is recorded, not hidden.
    assert_eq!(
        (
            r1096.rows[2].fb,
            r1096.rows[2].reused,
            r1096.rows[2].cands,
            r1096.rows[2].diags
        ),
        (0, 0, 1, 0),
        "{:?}",
        r1096.rows[2]
    );
    assert_eq!(
        (rust1096[2].fb, rust1096[2].reused, rust1096[2].diags),
        (None, 0, 0)
    );

    // Config: one `cfg-document-item` holds every line and no profile of the
    // relock declares an `@reuse` container, so an edit intersects the only
    // top-level declaration. The step takes the incremental lexer path
    // (`fb = 0`), offers no candidate and reuses nothing — a grammar
    // applicability fact, not a fallback.
    let (cfg_src, cfg_steps) = config_inputs();
    let cfg = run_gen_chain(
        "config-document",
        "p1453-v01-config",
        cfg_src,
        &cfg_steps,
        0,
        -1,
        0,
    );
    assert_chained_rows(&cfg, 1);
    assert_eq!(cfg.decls, 1, "{}", cfg.raw);
    assert_eq!(
        (
            cfg.rows[0].fb,
            cfg.rows[0].reused,
            cfg.rows[0].reusedc,
            cfg.rows[0].cands
        ),
        (0, 0, 0, 0)
    );
    for profile in [
        "aac",
        "age-component",
        "age-h0",
        "age-package",
        "auto",
        "auto-plain",
        "config-document",
        "scalar",
    ] {
        let kinds = std::fs::read_to_string(format!(
            "{}/../../tests/aac-syntax/fixtures/aace-frontend/{profile}/aace_gen_kinds.at",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("locked kinds module");
        assert!(
            kinds.contains("pub fn rule_is_reuse(id int) bool { return false }"),
            "{profile}: the relock declares an @reuse container; revisit the Config finding"
        );
    }
    let cfg_prog = compile_profile_overlay(
        AUTO_SOURCE_GRAMMAR,
        Some("config-document"),
        &[OVERLAY_CONFIG],
    )
    .expect("auto-config overlay program");
    let cfg_scan = CompiledScanner::compile(&cfg_prog).expect("auto-config scanner");
    let rust_cfg = rust_chain(&cfg_prog, &cfg_scan, cfg_src, &cfg_steps);
    assert_eq!((rust_cfg[0].fb, rust_cfg[0].reused), (None, 0));
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
}

/// V-02 (T-02): lexical diagnostics across chained steps on the generated
/// `scalar` bundle. An insertion of CJK text and CRLF before an old error
/// keeps the prefix error at its byte and shifts the later errors by the byte
/// delta; a later edit removes the rescanned error and a new one is created
/// then repaired. No diagnostic is duplicated, dropped or leaked. A forced
/// cold build per step yields the same content; only the path record tells it
/// from the real chained run.
#[test]
fn v02_generated_lex_diags_prefix_rescan_suffix() {
    let started = std::time::Instant::now();
    let (s0, final_text, steps, cjk_delta) = lex_source_and_steps();
    let report = run_gen_chain("scalar", "p1453-v02-lexdiags", s0, &steps, 0, -1, 0);
    assert_chained_rows(&report, 4);
    let mut text = s0.to_string();
    assert!(report.init_diags >= 3, "{}", report.raw);
    // Step 1 (CJK/CRLF inserted before the middle error): the prefix error
    // keeps its byte and the middle and suffix errors move by exactly the
    // byte delta; the count is unchanged (nothing duplicated or dropped).
    text = apply(&text, &steps[0]);
    let expected = at_positions(&text);
    assert_eq!(expected[0], at_positions(s0)[0]);
    assert_eq!(expected[1], at_positions(s0)[1] + cjk_delta);
    assert_eq!(expected[2], at_positions(s0)[2] + cjk_delta);
    assert_eq!(lex_diag_positions(&report.rows[0].inc_diags), expected);
    assert_eq!(report.rows[0].diags, report.init_diags);
    // Step 2: the rescanned-area error is removed together with the parser
    // diagnostic of its stray top-level token, and only those two.
    text = apply(&text, &steps[1]);
    assert_eq!(
        lex_diag_positions(&report.rows[1].inc_diags),
        at_positions(&text)
    );
    assert_eq!(
        report.rows[1].diags,
        report.rows[0].diags - 2,
        "{}",
        report.raw
    );
    // Step 3 creates one new error in the rescanned area (one lex and one
    // parser diagnostic); step 4 repairs it.
    text = apply(&text, &steps[2]);
    assert_eq!(
        lex_diag_positions(&report.rows[2].inc_diags),
        at_positions(&text)
    );
    assert_eq!(
        report.rows[2].diags,
        report.rows[1].diags + 2,
        "{}",
        report.raw
    );
    text = apply(&text, &steps[3]);
    assert_eq!(
        lex_diag_positions(&report.rows[3].inc_diags),
        at_positions(&text)
    );
    assert_eq!(
        report.rows[3].diags,
        report.rows[2].diags - 2,
        "{}",
        report.raw
    );
    assert_eq!(final_text, text);
    // Every step takes the incremental lexer path over a bounded segment.
    // The generated report lists the parser diagnostics first and the lex
    // diagnostics after; each block is in byte order and equals the cold one.
    for row in &report.rows {
        assert_eq!(row.fb, 0, "step {} must not fall back: {row:?}", row.step);
        assert!(row.rescan > 0 && row.rescan < text.len(), "step {row:?}");
        let mut last = 0usize;
        for e in row.inc_diags.split(';').filter(|e| !e.is_empty()) {
            let start = e
                .split_once('@')
                .unwrap()
                .1
                .split_once("..")
                .unwrap()
                .0
                .parse::<usize>()
                .unwrap();
            if e.starts_with("12@") {
                continue;
            }
            assert!(
                start >= last,
                "step {} parser diagnostics out of order: {}",
                row.step,
                row.inc_diags
            );
            last = start;
        }
        let mut lex = lex_diag_positions(&row.inc_diags);
        let mut sorted = lex.clone();
        sorted.sort_unstable();
        assert_eq!(
            lex, sorted,
            "step {} lex diagnostics out of order: {}",
            row.step, row.inc_diags
        );
        lex.dedup();
        assert_eq!(
            lex.len(),
            sorted.len(),
            "step {} duplicate lex diagnostic: {}",
            row.step,
            row.inc_diags
        );
    }
    // Control: a forced cold build per step yields the same content; the path
    // record (not the content) tells it from the chained run.
    let cold = run_gen_chain("scalar", "p1453-v02-coldsub", s0, &steps, 1, -1, 0);
    assert_chained_rows(&cold, 4);
    assert_eq!(
        report
            .rows
            .iter()
            .map(|r| (r.fb, r.cands))
            .collect::<Vec<_>>(),
        vec![(0, 4), (0, 4), (0, 3), (0, 3)],
        "{}",
        report.raw
    );
    for (c, g) in cold.rows.iter().zip(&report.rows) {
        assert_eq!(
            (c.fb, c.reused, c.cands),
            (9, 0, 0),
            "forced cold step {}",
            c.step
        );
        assert_ne!(
            (c.fb, c.cands),
            (g.fb, g.cands),
            "path record must differ at step {}",
            c.step
        );
        assert_eq!(c.inc_diags, g.inc_diags);
        assert_eq!(
            g.fb, 0,
            "chained step {} must take the incremental path: {g:?}",
            g.step
        );
        // Six declarations; `fn a` carries a parser error and is never
        // offered, and `fn d` drops out once it is broken (steps 3-4). None is
        // grafted in this chain (F-01).
    }
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
}

/// V-02 (T-02): edits that straddle the 256-byte internal page boundary and
/// the 512-byte one match the independent cold parse; an out-of-range edit
/// is refused before that step is parsed.
#[test]
fn v02_generated_edits_across_page_boundary_and_out_of_range() {
    let started = std::time::Instant::now();
    let (padded, pb_steps) = page_inputs();
    let pb = run_gen_chain("scalar", "p1453-v02-page", &padded, &pb_steps, 0, -1, 0);
    assert_chained_rows(&pb, 2);
    assert_eq!((pb.rows[0].fb, pb.rows[1].fb), (0, 0), "{:?}", pb.rows);
    assert!(pb.rows.iter().all(|row| row.cands >= 1), "{:?}", pb.rows);

    let (s0, after_two, bad) = invalid_bounds_inputs();
    let refused = run_gen_chain("scalar", "p1453-v02-badbounds", s0, &bad, 0, -1, 0);
    assert_eq!(refused.bad_bounds, Some(2), "{}", refused.raw);
    assert_eq!(refused.rows.len(), 2, "{}", refused.raw);
    for row in &refused.rows {
        assert_eq!(
            (row.matched, row.inc_diags.as_str()),
            (1, row.fresh_diags.as_str()),
            "{row:?}"
        );
    }
    // The Rust side refuses the same range before any step is emitted.
    assert!(checked_step(&after_two, 0, after_two.len() + 1, b"").is_none());
    let cjk = "// 中\nfn f() int { return 1 }\n";
    assert!(
        checked_step(cjk, 4, 4, b"x").is_none(),
        "inside a CJK scalar is not a boundary"
    );
    assert!(checked_step(cjk, 3, 6, b"").is_some());
    assert!(checked_step(s0, 0, s0.len(), b"").is_some());
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
}

/// V-02 (T-02): negative control. A corrupted suffix token coordinate in the
/// state carried into the last step is detected by the comparison against
/// the independent cold parse; the three intact steps before it still match.
#[test]
fn v02_generated_comparator_detects_corrupted_suffix_coordinates() {
    let started = std::time::Instant::now();
    let (s0, _, steps, _) = lex_source_and_steps();
    let tampered = run_gen_chain("scalar", "p1453-v02-tok", s0, &steps, 0, 3, 1);
    assert_eq!(tampered.bad_bounds, None, "{}", tampered.raw);
    assert_eq!(tampered.rows.len(), 4, "{}", tampered.raw);
    for row in &tampered.rows[..3] {
        assert_eq!(
            (row.matched, row.tokdiff, row.diagdiff),
            (1, 0, 0),
            "{row:?}"
        );
    }
    let last = tampered.rows.last().expect("tampered row");
    assert_eq!(
        (last.matched, last.tokdiff, last.canondiff, last.diagdiff),
        (0, 1, 1, 1),
        "{last:?}"
    );
    assert_ne!(last.inc_diags, last.fresh_diags);
    under_10s(started);
}

/// V-02 (T-02): negative control with its accepted baseline. A dropped lex
/// diagnostic of the previous state makes the incremental step lose that
/// prefix error while the cold parse still reports it.
#[test]
fn v02_generated_comparator_detects_dropped_prior_diagnostic() {
    let started = std::time::Instant::now();
    let (s_ctl, ctl_steps) = prior_diagnostic_inputs();
    // Accepted control: the same step with the intact carried state.
    let kept = run_gen_chain("scalar", "p1453-v02-diagbase", s_ctl, &ctl_steps, 0, -1, 0);
    assert_chained_rows(&kept, 1);
    assert_eq!(
        (kept.rows[0].fb, kept.rows[0].cands, kept.rows[0].old_lexd),
        (0, 4, 1),
        "{:?}",
        kept.rows[0]
    );
    // Finding: the previous state's lex record is dropped.
    let dropped = run_gen_chain("scalar", "p1453-v02-diag", s_ctl, &ctl_steps, 0, 0, 2);
    let last = dropped.rows.last().expect("dropped row");
    assert_eq!(
        (last.matched, last.tokdiff, last.diagdiff),
        (0, 0, 1),
        "{last:?}"
    );
    assert_eq!(lex_diag_positions(&last.fresh_diags).len(), 1);
    assert_eq!(lex_diag_positions(&last.inc_diags).len(), 0);
    assert_eq!(
        (last.fb, last.cands),
        (0, 4),
        "same path, different content: {last:?}"
    );
    assert_eq!(last.old_lexd, 0);
    under_10s(started);
}

fn under_10s(started: std::time::Instant) {
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
}

/// V-03 (T-02): the same input reopened (a zero-length edit inside a
/// comment) leaves every declaration untouched: all five are offered and the
/// generated parser grafts one of the three prefix declarations (F-01). An
/// edit inside one declaration removes exactly that declaration from the
/// offered set; the other four stay offered.
#[test]
fn v03_generated_reopen_and_invalidation_witnesses() {
    let started = std::time::Instant::now();
    let reopen = reopen_steps();
    let re = run_gen_chain("scalar", "p1453-v03-reopen", V03_SRC, &reopen, 0, -1, 0);
    assert_chained_rows(&re, 1);
    assert_eq!(
        (
            re.rows[0].fb,
            re.rows[0].cands,
            re.rows[0].reused,
            re.rows[0].reusedc
        ),
        (0, 5, 1, 0),
        "{:?}",
        re.rows[0]
    );
    assert!(re.rows[0].rescan < V03_SRC.len(), "{:?}", re.rows[0]);
    let edit = edit_steps();
    let ed = run_gen_chain("scalar", "p1453-v03-edit", V03_SRC, &edit, 0, -1, 0);
    assert_chained_rows(&ed, 1);
    assert_eq!(
        (ed.rows[0].fb, ed.rows[0].cands, ed.rows[0].reused),
        (0, 4, 1),
        "{:?}",
        ed.rows[0]
    );
    under_10s(started);
}

/// V-03 (T-02): reuse disabled on the same edit (incremental lexer, no
/// offered candidate): identical content and the same rescanned bytes, but no
/// graft — the count identifies the difference.
#[test]
fn v03_generated_reuse_disabled_same_output_different_path() {
    let started = std::time::Instant::now();
    let edit = edit_steps();
    let ed = run_gen_chain("scalar", "p1453-v03-edit", V03_SRC, &edit, 0, -1, 0);
    assert_chained_rows(&ed, 1);
    let dis = run_gen_chain("scalar", "p1453-v03-disabled", V03_SRC, &edit, 2, -1, 0);
    assert_chained_rows(&dis, 1);
    assert_eq!(
        (dis.rows[0].fb, dis.rows[0].cands, dis.rows[0].reused),
        (0, 0, 0),
        "{:?}",
        dis.rows[0]
    );
    assert_eq!(dis.rows[0].inc_diags, ed.rows[0].inc_diags);
    assert_eq!(dis.rows[0].diags, ed.rows[0].diags);
    assert_eq!(dis.rows[0].rescan, ed.rows[0].rescan, "same lexical path");
    assert_eq!(ed.rows[0].reused, 1);
    under_10s(started);
}

/// V-03 (T-02): an edit that leaves a syntax error in one declaration
/// removes it from the offered set of the NEXT step too; the Rust runtime
/// agrees on the content of both steps.
#[test]
fn v03_generated_error_declaration_not_offered_on_next_step() {
    let started = std::time::Instant::now();
    let steps = after_error_steps();
    let er = run_gen_chain("scalar", "p1453-v03-aftererror", V03_SRC, &steps, 0, -1, 0);
    assert_chained_rows(&er, 2);
    assert!(er.rows[0].diags > 0, "{:?}", er.rows[0]);
    assert_eq!(
        (
            er.rows[0].cands,
            er.rows[1].cands,
            er.rows[0].reused,
            er.rows[1].reused
        ),
        (4, 3, 1, 1),
        "broken fn f3 must no longer be offered"
    );
    let (program, scanner) = scalar_program();
    let rust = rust_chain(&program, &scanner, V03_SRC, &steps);
    // `fn f3` stays broken through the second step, so both steps diagnose
    // and the two runtimes agree on the counts.
    assert!(rust[0].diags > 0 && rust[1].diags > 0);
    assert_eq!(
        (rust[0].diags, rust[1].diags),
        (er.rows[0].diags, er.rows[1].diags)
    );
    under_10s(started);
}

/// V-03 (T-01 finding): the generated parser's graft deficit, recorded
/// through PLAN-1451's own single-step entry (independent of the chained
/// driver) against the Rust runtime on the same edits. At most one prefix
/// declaration is grafted per parse and no suffix-aligned declaration ever
/// is; the Rust runtime grafts every untouched declaration except one
/// neighbour.
#[test]
fn v03_generated_graft_deficit_frozen_against_rust_runtime() {
    let started = std::time::Instant::now();
    let (cases, mods) = graft_inputs();
    let program = incremental_program("p1453-v03-graft", &mods).expect("prepared graft probe");
    let out =
        ace_aac_syntax_conformance::m4_native::run_native_env(&program, "p1453-v03-graft", &[])
            .expect("graft probe");
    let (program, scanner) = scalar_program();
    let expected_gen = [1usize, 0, 1, 1, 1, 1];
    let expected_rust = [1usize, 2, 2, 2, 4, 6];
    for (idx, (name, old, target)) in cases.iter().enumerate() {
        let at = old.find(&format!("return {target}")).unwrap();
        let step = gen_step(
            old,
            at,
            at + 8,
            format!("return {target}{target}").as_bytes(),
        );
        let row = section_of(&out, name);
        assert!(row.contains("MATCH 1"), "{name}: {row}");
        let reused: usize = row
            .split("REUSED_DECLS ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("{name}: {row}"));
        let rust = rust_chain(&program, &scanner, old, &[step]);
        assert_eq!((rust[0].fb, rust[0].diags), (None, 0), "{name}");
        // PLAN-1453 F-01, frozen: update when auto-parser grafts every
        // offered declaration.
        assert_eq!(reused, expected_gen[idx], "{name}: {row}");
        println!("P1453GRAFT {name} gen={reused} rust={}", rust[0].reused);
        assert_eq!(rust[0].reused, expected_rust[idx], "{name}: rust reuse");
    }
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "new case exceeds 10s: {:.3}s",
        started.elapsed().as_secs_f64()
    );
}

fn section_of<'a>(report: &'a str, name: &str) -> &'a str {
    let marker = format!("== {name} ==\n");
    let rest = report
        .split_once(&marker)
        .unwrap_or_else(|| panic!("missing section {name} in {report}"))
        .1;
    rest.split_once("== ").map_or(rest, |(body, _)| body)
}
