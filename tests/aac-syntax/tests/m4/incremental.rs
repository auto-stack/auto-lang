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

use ace_aac_syntax_conformance::{DIGEST_SOURCE, PAGED_SOURCE};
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
const STORE_AT: &str = include_str!("../../../../aac/store/store.at");
const QUERY_AT: &str = include_str!("../../../../aac/driver/query.at");
const SYNTAX_INCREMENTAL_AT: &str = include_str!("../../../../aac/syntax/syntax_incremental.at");
const SCALAR_GEN_RT: &str = include_str!("../../fixtures/aace-frontend/scalar/aace_frontend_rt.at");
const SCALAR_GEN_KINDS: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_kinds.at");
const SCALAR_GEN_LEXER: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_lexer.at");
const SCALAR_GEN_PARSER: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_parser.at");
const SCALAR_GEN_AST: &str = include_str!("../../fixtures/aace-frontend/scalar/aace_gen_ast.at");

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
    ace_aac_syntax_conformance::m4_native::run_native(tag, files)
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
    let files = vec![
        ("aace_frontend_rt.at".to_string(), SCALAR_GEN_RT.to_string()),
        ("aace_gen_kinds.at".to_string(), SCALAR_GEN_KINDS.to_string()),
        ("aace_gen_lexer.at".to_string(), SCALAR_GEN_LEXER.to_string()),
        ("aace_gen_parser.at".to_string(), SCALAR_GEN_PARSER.to_string()),
        ("aace_gen_ast.at".to_string(), SCALAR_GEN_AST.to_string()),
        (
            "main.at".to_string(),
            r#"
use app.aace_frontend_rt.paged_new
use app.aace_frontend_rt.paged_len
use app.aace_frontend_rt.paged_get
use app.aace_frontend_rt.paged_push
use app.aace_frontend_rt.paged_push2
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.abs_range
use app.aace_frontend_rt.assert_lossless
use app.aace_frontend_rt.cst_canonical
use app.aace_gen_lexer.lex_all
use app.aace_gen_lexer.incremental_lex
use app.aace_gen_lexer.tok_count
use app.aace_gen_lexer.tok_start
use app.aace_gen_lexer.tok_end
use app.aace_gen_parser.parse_tokens_with_reuse

fn find_tok_range(toks List<List<int>>, start int, end int, out List<int>) int {
    let nt = tok_count(toks)
    var lo = 0
    for (lo < nt && tok_end(toks, lo) <= start) { lo = lo + 1 }
    var hi = lo
    for (hi < nt && tok_start(toks, hi) < end) { hi = hi + 1 }
    out.set(0, lo)
    out.set(1, hi)
    return 0
}

fn copy_bytes(src List<List<int>>, lo int, hi int, out List<List<int>>) int {
    var i = lo
    for (i < hi) {
        paged_push(out, paged_get(src, i))
        i = i + 1
    }
    return 0
}

fn apply_edit(old_b List<List<int>>, e_start int, e_end int, ins Str) List<List<int>> {
    let ins_b = rt_str_to_paged_bytes(ins)
    var out = paged_new()
    copy_bytes(old_b, 0, e_start, out)
    copy_bytes(ins_b, 0, paged_len(ins_b), out)
    copy_bytes(old_b, e_end, paged_len(old_b), out)
    return out
}

fn step_diags(dmsg List<List<int>>) Str {
    // `p_diag` stores 4 ints per diagnostic: (kind, start, end, param).
    let nd = paged_len(dmsg) / 4
    var s = rt_int_to_str(nd)
    var i = 0
    for (i < nd) {
        let b = i * 4
        s = s + ":" + rt_int_to_str(paged_get(dmsg, b)) + "@" + rt_int_to_str(paged_get(dmsg, b + 1)) + ".." + rt_int_to_str(paged_get(dmsg, b + 2)) + ":" + rt_int_to_str(paged_get(dmsg, b + 3))
        i = i + 1
    }
    return s
}

fn run_step(
    label Str,
    old_b List<List<int>>,
    old_toks List<List<int>>,
    ot List<List<int>>,
    oef List<List<int>>,
    odecls List<List<int>>,
    e_start int,
    e_end int,
    ins Str,
    new_b_out List<List<int>>,
    new_toks_out List<List<int>>,
    it List<List<int>>,
    ief List<List<int>>,
    idecls List<List<int>>,
) Str {
    let new_b = apply_edit(old_b, e_start, e_end, ins)
    copy_bytes(new_b, 0, paged_len(new_b), new_b_out)
    let delta = paged_len(new_b) - paged_len(old_b)

    var splice = paged_new()
    let inc_ok = incremental_lex(old_toks, new_b, paged_len(new_b), e_start, e_end, delta, new_toks_out, splice)
    if (inc_ok == 0) {
        return label + "=LEX_FB:" + rt_int_to_str(paged_get(splice, 1))
    }
    var gcand = paged_new()
    var rng = paged_new()
    paged_push2(rng, 0, 0)
    var tr = List<int>.new()
    tr.push(0)
    tr.push(0)
    let nd = paged_len(odecls) / 3
    var di = 0
    for (di < nd) {
        let onode = paged_get(odecls, di * 3 + 1)
        abs_range(ot, odecls, onode, rng)
        let ds = paged_get(rng, 0)
        let de = paged_get(rng, 1)
        if (de <= e_start || ds >= e_end) {
            find_tok_range(old_toks, ds, de, tr)
            if (tr.get(1) > tr.get(0)) {
                paged_push2(gcand, tr.get(0), di)
                paged_push2(gcand, tr.get(0), tr.get(1))
            }
        }
        di = di + 1
    }
    var gshift = paged_new()
    paged_push2(gshift, e_end, delta)
    var ginfo = paged_new()
    paged_push2(ginfo, 1, paged_get(splice, 3))
    paged_push2(ginfo, paged_get(splice, 4), paged_get(splice, 5))
    paged_push2(ginfo, 0, 0)
    var idmsg = paged_new()
    let iroot = parse_tokens_with_reuse(new_toks_out, new_b, it, ief, idecls, idmsg, ot, oef, odecls, gcand, paged_new(), gshift, ginfo, 1048576, 67108864, paged_get(splice, 6), List<int>.new())
    if (iroot < 0) { return label + "=INC_ERR:" + rt_int_to_str(iroot) }
    let inc_lossless = assert_lossless(it, ief, idecls, iroot, paged_len(new_b))
    let inc_canon = cst_canonical(it, ief, idecls, iroot)
    let inc_diags = step_diags(idmsg)
    let reused = paged_get(ginfo, 4)

    var ftoks = paged_new()
    var flexd = paged_new()
    let _sc = lex_all(new_b, -1, ftoks, flexd)
    var ft = paged_new()
    var fef = paged_new()
    var fdecls = paged_new()
    var fdmsg = paged_new()
    var cold_info = paged_new()
    paged_push(cold_info, 0)
    let froot = parse_tokens_with_reuse(ftoks, new_b, ft, fef, fdecls, fdmsg, paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), cold_info, 1048576, 67108864, tok_count(ftoks), List<int>.new())
    if (froot < 0) { return label + "=COLD_ERR:" + rt_int_to_str(froot) }
    let cold_lossless = assert_lossless(ft, fef, fdecls, froot, paged_len(new_b))
    let cold_canon = cst_canonical(ft, fef, fdecls, froot)
    let cold_diags = step_diags(fdmsg)

    var m = 0
    if (inc_canon == cold_canon && inc_diags == cold_diags && inc_lossless == 0 && cold_lossless == 0) { m = 1 }
    return label + "=" + rt_int_to_str(m) + ":" + rt_int_to_str(reused) + ":" + rt_int_to_str(paged_len(idmsg) / 4) + ":" + rt_int_to_str(inc_lossless)
}

fn main() Str {
    let b0 = rt_str_to_paged_bytes("fn f0() int { return 0 }\nfn f1() int { return 1 }\nfn f2() int { return 2 }\nfn f3() int { return 3 }\n")
    var toks0 = paged_new()
    var lexd0 = paged_new()
    let _s0 = lex_all(b0, -1, toks0, lexd0)
    var t0 = paged_new()
    var ef0 = paged_new()
    var d0 = paged_new()
    var dm0 = paged_new()
    var ci0 = paged_new()
    paged_push(ci0, 0)
    let r0 = parse_tokens_with_reuse(toks0, b0, t0, ef0, d0, dm0, paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), ci0, 1048576, 67108864, tok_count(toks0), List<int>.new())
    if (r0 < 0) { return "INIT_ERR" }

    // Step 1: f2 return 2 -> 20 (valid edit)
    var b1 = paged_new()
    var toks1 = paged_new()
    var t1 = paged_new()
    var ef1 = paged_new()
    var d1 = paged_new()
    let s1 = run_step("S1", b0, toks0, t0, ef0, d0, 71, 72, "20", b1, toks1, t1, ef1, d1)

    // Step 2: chained from S1 incremental state; break f2 return 20 -> return
    var b2 = paged_new()
    var toks2 = paged_new()
    var t2 = paged_new()
    var ef2 = paged_new()
    var d2 = paged_new()
    let s2 = run_step("S2", b1, toks1, t1, ef1, d1, 64, 73, "return", b2, toks2, t2, ef2, d2)

    // Step 3: chained from S2 broken incremental state; recover f2 return -> return 2
    var b3 = paged_new()
    var toks3 = paged_new()
    var t3 = paged_new()
    var ef3 = paged_new()
    var d3 = paged_new()
    let s3 = run_step("S3", b2, toks2, t2, ef2, d2, 64, 70, "return 2", b3, toks3, t3, ef3, d3)

    // Step 4: chained from S3 recovered incremental state; f2 return 2 -> 42
    var b4 = paged_new()
    var toks4 = paged_new()
    var t4 = paged_new()
    var ef4 = paged_new()
    var d4 = paged_new()
    let s4 = run_step("S4", b3, toks3, t3, ef3, d3, 64, 72, "return 42", b4, toks4, t4, ef4, d4)

    return s1 + "|" + s2 + "|" + s3 + "|" + s4
}
"#
            .to_string(),
        ),
    ];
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
    let mut files = ace_aac_syntax_conformance::syntax_av_modules();
    files.retain(|(name, _)| {
        name != "paged_file.at" && name != "source_catalog.at" && name != "syntax_incremental.at"
    });
    files.push((
        "syntax_incremental.at".to_string(),
        SYNTAX_INCREMENTAL_AT.to_string(),
    ));
    files.push((
        "main.at".to_string(),
        "\
use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.syntax_incremental.incremental_lex_bound
use std.conv.from_int
fn check(old_id Str, new_id Str, cancelled int) Str {
    var pg = List<int>.new()
    var pi = 0
    for (pi < 4) {
        pg.push(0)
        pi = pi + 1
    }
    var cs = List<int>.new()
    var ci = 0
    for (ci < 257) {
        cs.push(0)
        ci = ci + 1
    }
    cs.set(256, 257)
    let old_toks = paged_new()
    let srcb = paged_new()
    let toks_out = paged_new()
    let out = paged_new()
    let rc = incremental_lex_bound(pg, cs, old_toks, srcb, 0, 0, 0, 0, old_id, new_id, cancelled, toks_out, out)
    return from_int(rc) + \":\" + from_int(paged_get(out, 1)) + \":\" + from_int(paged_len(toks_out))
}
fn main() Str {
    let a = check(\"fe-a\", \"fe-b\", 0)
    let b = check(\"\", \"fe-a\", 0)
    let c = check(\"fe-a\", \"\", 0)
    let d = check(\"fe-a\", \"fe-a\", 1)
    let e = check(\"fe-a\", \"fe-a\", 0)
    return a + \"|\" + b + \"|\" + c + \"|\" + d + \"|\" + e
}
"
        .to_string(),
    ));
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
    let files = vec![
        ("paged.at".to_string(), PAGED_SOURCE.to_string()),
        ("digest.at".to_string(), DIGEST_SOURCE.to_string()),
        ("store.at".to_string(), STORE_AT.to_string()),
        (
            "identity_report.at".to_string(),
            include_str!("../../../../tests/incremental/support/frontend_identity_report.at").to_string(),
        ),
        ("query.at".to_string(), QUERY_AT.to_string()),
        (
            "main.at".to_string(),
            "\
use app.identity_report.frontend_identity_report
use app.identity_report.bound_identity_report
use app.store.frontend_store_codes
use app.query.frontend_query_codes
fn main() Str {
    return frontend_store_codes() + \"|\" + frontend_query_codes() + \"|\" + frontend_identity_report() + \"|\" + bound_identity_report()
}
"
            .to_string(),
        ),
    ];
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

/// Auto driver: `run_chain(src, steps, ins, sub_cold, tamper_at, tamper_kind)`.
///
/// `steps` is a flat `[start0, end0, len0, start1, end1, len1, ...]` list of
/// byte ranges in the coordinates of the text BEFORE that step, followed by
/// that step's inserted byte count; `ins` is the flat list of all inserted
/// bytes. `sub_cold = 1` cold-builds every step instead of chaining (recorded
/// as `fb = 9`); `sub_cold = 2` keeps the incremental lexer but offers no
/// graft candidates (reuse disabled). `tamper_at`/`tamper_kind` inject one
/// negative control: `1` shifts the untouched suffix token coordinates by +1
/// after the splice, `2` drops the last recorded lex diagnostic of the
/// previous state.
///
/// Row: `step:match:fb:reused:reusedc:ndiags:rescan:tokdiff:canondiff:diagdiff:astdiff:lossless:cands:oldlexd`.
const GEN_CHAIN_DRIVER: &str = r#"
use app.aace_frontend_rt.paged_new
use app.aace_frontend_rt.paged_len
use app.aace_frontend_rt.paged_get
use app.aace_frontend_rt.paged_set
use app.aace_frontend_rt.paged_push
use app.aace_frontend_rt.paged_push2
use app.aace_frontend_rt.paged_truncate
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.nk
use app.aace_frontend_rt.nfc
use app.aace_frontend_rt.ncc
use app.aace_frontend_rt.abs_range
use app.aace_frontend_rt.has_error_nodes
use app.aace_frontend_rt.assert_lossless
use app.aace_frontend_rt.cst_canonical
use app.aace_gen_lexer.lex_all
use app.aace_gen_lexer.tok_count
use app.aace_gen_lexer.tok_token
use app.aace_gen_lexer.tok_start
use app.aace_gen_lexer.tok_end
use app.aace_gen_lexer.tok_error
use app.aace_gen_lexer.tok_trivia
use app.aace_gen_lexer.incremental_lex_diags
use app.aace_gen_kinds.rule_kind_base
use app.aace_gen_kinds.rule_is_reuse
use app.aace_gen_parser.parse_tokens_with_reuse
use app.aace_gen_ast.project_ast
use app.aace_gen_ast.ast_canonical

fn copy_range(src List<List<int>>, lo int, hi int, out List<List<int>>) int {
    var i = lo
    for (i < hi) {
        paged_push(out, paged_get(src, i))
        i = i + 1
    }
    return 0
}

fn copy_plain(src List<int>, lo int, hi int, out List<List<int>>) int {
    var i = lo
    for (i < hi) {
        paged_push(out, src.get(i))
        i = i + 1
    }
    return 0
}

fn merge_lex(lexd List<List<int>>, dmsg List<List<int>>) int {
    let n = paged_len(lexd) / 2
    var i = 0
    for (i < n) {
        paged_push2(dmsg, 12, paged_get(lexd, i * 2))
        paged_push2(dmsg, paged_get(lexd, i * 2 + 1), 0)
        i = i + 1
    }
    return 0
}

fn cold_parse(b List<List<int>>, toks List<List<int>>, lexd List<List<int>>, t List<List<int>>, ef List<List<int>>, decls List<List<int>>, dmsg List<List<int>>) int {
    let _l = lex_all(b, -1, toks, lexd)
    var gi = paged_new()
    paged_push(gi, 0)
    let root = parse_tokens_with_reuse(toks, b, t, ef, decls, dmsg, paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), paged_new(), gi, 1048576, 67108864, tok_count(toks), List<int>.new())
    merge_lex(lexd, dmsg)
    return root
}

fn find_tok_range(toks List<List<int>>, start int, end int, out List<int>) int {
    let nt = tok_count(toks)
    var lo = 0
    for (lo < nt && tok_end(toks, lo) <= start) { lo = lo + 1 }
    var hi = lo
    for (hi < nt && tok_start(toks, hi) < end) { hi = hi + 1 }
    out.set(0, lo)
    out.set(1, hi)
    return 0
}

fn collect_decl_cands(t List<List<int>>, ef List<List<int>>, decls List<List<int>>, toks List<List<int>>, e_start int, e_end int, out List<List<int>>) int {
    var rng = paged_new()
    paged_push2(rng, 0, 0)
    var tr = List<int>.new()
    tr.push(0)
    tr.push(0)
    let nd = paged_len(decls) / 3
    var di = 0
    for (di < nd) {
        let onode = paged_get(decls, di * 3 + 1)
        abs_range(t, decls, onode, rng)
        let ds = paged_get(rng, 0)
        let de = paged_get(rng, 1)
        if ((de <= e_start || ds >= e_end) && !has_error_nodes(t, ef, onode)) {
            find_tok_range(toks, ds, de, tr)
            if (tr.get(1) > tr.get(0)) {
                paged_push2(out, tr.get(0), di)
                paged_push2(out, tr.get(0), tr.get(1))
            }
        }
        di = di + 1
    }
    return 0
}

fn collect_reuse(t List<List<int>>, ef List<List<int>>, decls List<List<int>>, toks List<List<int>>, root int, e_start int, e_end int, out List<List<int>>) int {
    var stack = paged_new()
    var rng = paged_new()
    paged_push2(rng, 0, 0)
    var tr = List<int>.new()
    tr.push(0)
    tr.push(0)
    paged_push(stack, root)
    var sp = 1
    for (sp > 0) {
        sp = sp - 1
        let node = paged_get(stack, sp)
        let k = nk(t, node)
        if (node != root && k >= rule_kind_base() && rule_is_reuse(k - rule_kind_base()) && !has_error_nodes(t, ef, node)) {
            abs_range(t, decls, node, rng)
            let s = paged_get(rng, 0)
            let e = paged_get(rng, 1)
            if (e > s) {
                find_tok_range(toks, s, e, tr)
                if (tr.get(1) > tr.get(0) && (e <= e_start || s >= e_end)) {
                    paged_push2(out, k - rule_kind_base(), tr.get(0))
                    paged_push2(out, node, s)
                    paged_push2(out, tr.get(0), tr.get(1))
                }
            }
        }
        let cc = ncc(t, node)
        let fc = nfc(t, node)
        var c = cc - 1
        for (c >= 0) {
            let cn = paged_get(ef, (fc + c) * 2)
            if (sp == paged_len(stack)) {
                paged_push(stack, cn)
            } else {
                paged_set(stack, sp, cn)
            }
            sp = sp + 1
            c = c - 1
        }
    }
    return 0
}

fn render_diags(dmsg List<List<int>>) Str {
    var s = ""
    let dn = paged_len(dmsg) / 4
    var i = 0
    for (i < dn) {
        s = s + rt_int_to_str(paged_get(dmsg, i * 4)) + "@" + rt_int_to_str(paged_get(dmsg, i * 4 + 1)) + ".." + rt_int_to_str(paged_get(dmsg, i * 4 + 2)) + ":" + rt_int_to_str(paged_get(dmsg, i * 4 + 3)) + ";"
        i = i + 1
    }
    return s
}

pub fn run_chain(src Str, steps List<int>, ins List<int>, sub_cold int, tamper_at int, tamper_kind int) Str {
    var b = rt_str_to_paged_bytes(src)
    var toks = paged_new()
    var lexd = paged_new()
    var t = paged_new()
    var ef = paged_new()
    var decls = paged_new()
    var dmsg = paged_new()
    var root = cold_parse(b, toks, lexd, t, ef, decls, dmsg)
    if (root < 0) { return "INIT_ERR:" + rt_int_to_str(root) + "\n" }
    var s = "INIT " + rt_int_to_str(paged_len(decls) / 3) + " " + rt_int_to_str(paged_len(dmsg) / 4) + "\n"
    let n = steps.len() / 3
    var off = 0
    var i = 0
    for (i < n) {
        let e_start = steps.get(i * 3)
        let e_end = steps.get(i * 3 + 1)
        let ins_len = steps.get(i * 3 + 2)
        if (e_start < 0 || e_end < e_start || e_end > paged_len(b)) {
            return s + "BAD_BOUNDS " + rt_int_to_str(i) + "\n"
        }
        var nb = paged_new()
        copy_range(b, 0, e_start, nb)
        copy_plain(ins, off, off + ins_len, nb)
        copy_range(b, e_end, paged_len(b), nb)
        off = off + ins_len
        let delta = ins_len - (e_end - e_start)
        var old_lexd = lexd
        if (tamper_at == i && tamper_kind == 2) {
            var pl = paged_new()
            copy_range(lexd, 0, paged_len(lexd) - 2, pl)
            old_lexd = pl
        }
        var itoks = paged_new()
        var ilexd = paged_new()
        var splice = paged_new()
        var inc_ok = 0
        var fb = 9
        var rescan = 0
        var reused = 0
        var reusedc = 0
        var cands = 0
        if (sub_cold != 1) {
            inc_ok = incremental_lex_diags(toks, old_lexd, nb, paged_len(nb), e_start, e_end, delta, itoks, ilexd, splice)
            fb = paged_get(splice, 1)
            rescan = paged_get(splice, 2)
        }
        var it = paged_new()
        var ief = paged_new()
        var idecls = paged_new()
        var idmsg = paged_new()
        var iroot = -1
        if (inc_ok == 0) {
            paged_truncate(itoks, 0)
            paged_truncate(ilexd, 0)
            iroot = cold_parse(nb, itoks, ilexd, it, ief, idecls, idmsg)
        } else {
            if (tamper_at == i && tamper_kind == 1) {
                let new_base = paged_get(splice, 3)
                var k = new_base
                for (k < tok_count(itoks)) {
                    paged_set(itoks, k * 5 + 1, paged_get(itoks, k * 5 + 1) + 1)
                    paged_set(itoks, k * 5 + 2, paged_get(itoks, k * 5 + 2) + 1)
                    k = k + 1
                }
            }
            var gcand = paged_new()
            var greuse = paged_new()
            if (sub_cold != 2) {
                collect_decl_cands(t, ef, decls, toks, e_start, e_end, gcand)
                collect_reuse(t, ef, decls, toks, root, e_start, e_end, greuse)
            }
            var gshift = paged_new()
            paged_push2(gshift, e_end, delta)
            var ginfo = paged_new()
            paged_push2(ginfo, 1, paged_get(splice, 3))
            paged_push2(ginfo, paged_get(splice, 4), paged_get(splice, 5))
            paged_push2(ginfo, 0, 0)
            if (sub_cold == 2) { paged_set(ginfo, 0, 0) }
            iroot = parse_tokens_with_reuse(itoks, nb, it, ief, idecls, idmsg, t, ef, decls, gcand, greuse, gshift, ginfo, 1048576, 67108864, tok_count(itoks), List<int>.new())
            reused = paged_get(ginfo, 4)
            reusedc = paged_get(ginfo, 5)
            if (sub_cold != 2) { cands = paged_len(gcand) / 4 }
            merge_lex(ilexd, idmsg)
        }
        var ftoks = paged_new()
        var flexd = paged_new()
        var ft = paged_new()
        var fef = paged_new()
        var fdecls = paged_new()
        var fdmsg = paged_new()
        let froot = cold_parse(nb, ftoks, flexd, ft, fef, fdecls, fdmsg)
        var tokdiff = 0
        var canondiff = 0
        var diagdiff = 0
        var astdiff = 0
        var lossless = -1
        if (iroot < 0 || froot < 0) {
            canondiff = -1
        } else {
            let ic = tok_count(itoks)
            let fc = tok_count(ftoks)
            if (ic != fc) { tokdiff = 1 }
            var q = 0
            for (q < ic && q < fc) {
                if (tok_token(itoks, q) != tok_token(ftoks, q) || tok_start(itoks, q) != tok_start(ftoks, q) || tok_end(itoks, q) != tok_end(ftoks, q) || tok_error(itoks, q) != tok_error(ftoks, q) || tok_trivia(itoks, q) != tok_trivia(ftoks, q)) { tokdiff = 1 }
                q = q + 1
            }
            if (cst_canonical(it, ief, idecls, iroot) != cst_canonical(ft, fef, fdecls, froot)) { canondiff = 1 }
            let idn = paged_len(idmsg) / 4
            let fdn = paged_len(fdmsg) / 4
            if (idn != fdn) { diagdiff = 1 }
            var r = 0
            for (r < idn && r < fdn) {
                if (paged_get(idmsg, r * 4) != paged_get(fdmsg, r * 4) || paged_get(idmsg, r * 4 + 1) != paged_get(fdmsg, r * 4 + 1) || paged_get(idmsg, r * 4 + 2) != paged_get(fdmsg, r * 4 + 2) || paged_get(idmsg, r * 4 + 3) != paged_get(fdmsg, r * 4 + 3)) { diagdiff = 1 }
                r = r + 1
            }
            if (idn == 0 && fdn == 0) {
                var iast = paged_new()
                var fast = paged_new()
                let ia = project_ast(it, ief, idecls, iroot, paged_len(nb), 0, 0, iast)
                let fa = project_ast(ft, fef, fdecls, froot, paged_len(nb), 0, 0, fast)
                if (ia < 0 || fa < 0) { astdiff = -1 } else {
                    if (ast_canonical(iast) != ast_canonical(fast)) { astdiff = 1 }
                }
            }
            let il = assert_lossless(it, ief, idecls, iroot, paged_len(nb))
            let fl = assert_lossless(ft, fef, fdecls, froot, paged_len(nb))
            if (il == 0 && fl == 0) { lossless = 0 } else { lossless = 1 }
        }
        var matched = 0
        if (tokdiff == 0 && canondiff == 0 && diagdiff == 0 && astdiff == 0 && lossless == 0) { matched = 1 }
        s = s + rt_int_to_str(i) + ":" + rt_int_to_str(matched) + ":" + rt_int_to_str(fb) + ":" + rt_int_to_str(reused) + ":" + rt_int_to_str(reusedc) + ":" + rt_int_to_str(paged_len(idmsg) / 4) + ":" + rt_int_to_str(rescan) + ":" + rt_int_to_str(tokdiff) + ":" + rt_int_to_str(canondiff) + ":" + rt_int_to_str(diagdiff) + ":" + rt_int_to_str(astdiff) + ":" + rt_int_to_str(lossless) + ":" + rt_int_to_str(cands) + ":" + rt_int_to_str(paged_len(old_lexd) / 2) + "\n"
        s = s + "INC " + render_diags(idmsg) + "\n"
        s = s + "FRESH " + render_diags(fdmsg) + "\n"
        if (sub_cold != 1 && tamper_at != i) {
            toks = itoks
            lexd = ilexd
            t = it
            ef = ief
            decls = idecls
            dmsg = idmsg
            root = iroot
        }
        b = nb
        i = i + 1
    }
    return s
}
"#;

/// One byte-range edit in the coordinates of the text before the step.
/// `validate` refuses ranges that are not `0 <= start <= end <= len` or that
/// do not sit on UTF-8 scalar boundaries before any step is emitted.
#[derive(Clone, Debug)]
struct GenStep {
    start: usize,
    end: usize,
    insert: Vec<u8>,
}

fn checked_step(text: &str, start: usize, end: usize, insert: &[u8]) -> Option<GenStep> {
    if start <= end
        && end <= text.len()
        && text.is_char_boundary(start)
        && text.is_char_boundary(end)
    {
        Some(GenStep {
            start,
            end,
            insert: insert.to_vec(),
        })
    } else {
        None
    }
}

fn gen_step(text: &str, start: usize, end: usize, insert: &[u8]) -> GenStep {
    checked_step(text, start, end, insert)
        .unwrap_or_else(|| panic!("edit range {start}..{end} of {} bytes", text.len()))
}

fn gen_steps_main(
    steps: &[GenStep],
    src: &str,
    sub_cold: usize,
    tamper_at: i64,
    tamper_kind: usize,
) -> String {
    let mut main = String::from(
        "use app.chain.run_chain\nfn main() Str {\n    var st = List<int>.new()\n    var ins = List<int>.new()\n",
    );
    for step in steps {
        main.push_str(&format!(
            "    st.push({})\n    st.push({})\n    st.push({})\n",
            step.start,
            step.end,
            step.insert.len()
        ));
        for byte in &step.insert {
            main.push_str(&format!("    ins.push({byte})\n"));
        }
    }
    main.push_str(&format!(
        "    return run_chain({src:?}, st, ins, {sub_cold}, {tamper_at}, {tamper_kind})\n}}\n"
    ));
    main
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
    let mut mods = ace_aac_syntax_conformance::m4_profiles::fixture_profile_files(profile)
        .unwrap_or_else(|e| panic!("validated {profile} relock: {e}"));
    mods.push(("chain.at".to_string(), GEN_CHAIN_DRIVER.to_string()));
    mods.push((
        "main.at".to_string(),
        gen_steps_main(steps, src, sub_cold, tamper_at, tamper_kind),
    ));
    // The chained driver performs two full parses plus canonical/lossless/AST
    // projections per step; the a2x default work budget (2^24 WU) is exhausted
    // after ~25 such steps (`trap:Budget`), so the explicit runtime budget is
    // raised for the native run only. 2^27 is the smallest power of two that
    // completes the 100-step case (measured 2026-12-24, Spark ARM64).
    let program = ace_aac_syntax_conformance::m4_native::native_program(tag, &mods)
        .unwrap_or_else(|e| panic!("{tag}: {e}"));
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

/// The 100-step mixed sequence of `v01_scalar_100_step_edits_and_reuse`,
/// materialized as byte-range steps for the generated driver.
fn mixed_100_steps(base: &str) -> (String, Vec<GenStep>) {
    let mut cur = base.to_string();
    let mut steps = Vec::new();
    for step in 0..100usize {
        let (start, end, ins): (usize, usize, String) = if step % 10 == 4 {
            let pos = cur.find("return 3").expect("return 3 marker");
            (pos, pos + "return 3".len(), "return".to_string())
        } else if step % 10 == 5 {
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
        steps.push(gen_step(&cur, start, end, ins.as_bytes()));
        cur = format!("{}{ins}{}", &cur[..start], &cur[end..]);
    }
    (cur, steps)
}

fn scalar_program() -> (GrammarProgram, CompiledScanner) {
    let program =
        compile_profile(AUTO_SOURCE_GRAMMAR, "scalar").expect("compile auto-source scalar profile");
    let scanner = CompiledScanner::compile(&program).expect("compile scanner");
    (program, scanner)
}

/// Positions of every `@` in `text`, in byte order: the scalar profile scans
/// each one as a lexical error (`LEX p..p+1`).
fn at_positions(text: &str) -> Vec<usize> {
    text.bytes()
        .enumerate()
        .filter(|(_, b)| *b == b'@')
        .map(|(i, _)| i)
        .collect()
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

fn apply(text: &str, step: &GenStep) -> String {
    format!(
        "{}{}{}",
        &text[..step.start],
        String::from_utf8_lossy(&step.insert),
        &text[step.end..]
    )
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
    let mut base = String::new();
    for i in 0..8 {
        base.push_str(&format!("fn f{i}() int {{ return {i} }}\n"));
    }
    let (_, steps) = mixed_100_steps(&base);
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
    // 1096: drop the last `}` (error), restore it (repair), edit the callee.
    let src1096 = "fn twice(x int) int { return x * 3 }\nfn main() int { return twice(21) }";
    let brace = src1096.len() - 1;
    let mul = src1096.find("x * 3").expect("callee body") + "x * ".len();
    let steps1096 = vec![
        gen_step(src1096, brace, brace + 1, b""),
        gen_step(&src1096[..brace], brace, brace, b"}"),
        gen_step(src1096, mul, mul + 1, b"4"),
    ];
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
    let cfg_src = "title: \"app\"\r\nretries: 3\r\nport: 8080\r\nname: \"demo\"\r\nmode: \"dev\"\r\nowner: \"team\"\r\nlevel: 7\r\nflag: true\r\n";
    let at = cfg_src.find("8080").unwrap();
    let cfg_steps = vec![gen_step(cfg_src, at, at + 4, b"9090")];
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

fn lex_source_and_steps() -> (&'static str, String, Vec<GenStep>, usize) {
    let s0: &'static str = "fn a() int { return @ }\nfn b() int { return 1 }\nfn c() int { return 2 }\n@ \nfn d() int { return 3 }\nfn e() int { return @ }\nfn tail() int { return 9 }\n";
    assert_eq!(at_positions(s0).len(), 3);
    let mut cur = s0.to_string();
    let mut steps = Vec::new();
    // 1. CJK + CRLF inserted before the rescanned middle error.
    let at = cur.find("fn c()").unwrap();
    let ins = "// 中文\r\n";
    let cjk_delta = ins.len();
    steps.push(gen_step(&cur, at, at, ins.as_bytes()));
    cur = apply(&cur, steps.last().unwrap());
    // 2. Remove the rescanned-area error line.
    let line = cur.find("@ \n").unwrap();
    steps.push(gen_step(&cur, line, line + 3, b""));
    cur = apply(&cur, steps.last().unwrap());
    // 3. Create a new error in the rescanned area, then repair it.
    let d = cur.find("return 3").unwrap();
    steps.push(gen_step(&cur, d, d + 8, b"return @"));
    cur = apply(&cur, steps.last().unwrap());
    let d2 = cur.find("return @").unwrap();
    steps.push(gen_step(&cur, d2, d2 + 8, b"return 3"));
    cur = apply(&cur, steps.last().unwrap());
    (s0, cur, steps, cjk_delta)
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

/// A clean `scalar` source whose `return 22` digits straddle byte 256 (the
/// internal page width) and whose `return 44` digits straddle byte 512.
fn page_straddling_source() -> String {
    let pad = "// pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad pad\n";
    let tail = "fn p() int { return 1 }\nfn q() int { return 22 }\nfn r() int { return 3 }\nfn s() int { return 44 }\nfn t() int { return 5 }\nfn u() int { return 6 }\n";
    let digits = |text: &str, needle: &str| text.find(needle).expect("needle") + "return ".len();
    for lines in 0..8 {
        for fill in 0..160 {
            let head = format!("{}// {}\n{tail}", pad.repeat(lines), "x".repeat(fill));
            let q = digits(&head, "return 22");
            if q < 256 && q + 2 > 256 {
                for gap in 0..260 {
                    let text =
                        head.replacen("fn s()", &format!("// {}\nfn s()", "y".repeat(gap)), 1);
                    let r = digits(&text, "return 44");
                    if r < 512 && r + 2 > 512 {
                        return text;
                    }
                }
            }
        }
    }
    unreachable!("a straddling source exists")
}

/// V-02 (T-02): edits that straddle the 256-byte internal page boundary and
/// the 512-byte one match the independent cold parse; an out-of-range edit
/// is refused before that step is parsed.
#[test]
fn v02_generated_edits_across_page_boundary_and_out_of_range() {
    let started = std::time::Instant::now();
    let padded = page_straddling_source();
    let q = padded.find("return 22").expect("q value") + "return ".len();
    let r = padded.find("return 44").expect("s value") + "return ".len();
    assert!(
        q < 256 && q + 2 > 256,
        "the q digits must straddle byte 256: {q}"
    );
    assert!(
        r < 512 && r + 2 > 512,
        "the s digits must straddle byte 512: {r}"
    );
    let pb_steps = vec![
        gen_step(&padded, q, q + 2, b"12345"),
        gen_step(&padded, r, r + 2, b"9"),
    ];
    let pb = run_gen_chain("scalar", "p1453-v02-page", &padded, &pb_steps, 0, -1, 0);
    assert_chained_rows(&pb, 2);
    assert_eq!((pb.rows[0].fb, pb.rows[1].fb), (0, 0), "{:?}", pb.rows);
    assert!(pb.rows.iter().all(|row| row.cands >= 1), "{:?}", pb.rows);

    let (s0, _, steps, _) = lex_source_and_steps();
    let after_two = steps
        .iter()
        .take(2)
        .fold(s0.to_string(), |t, s| apply(&t, s));
    let mut bad = steps[..2].to_vec();
    bad.push(GenStep {
        start: 0,
        end: after_two.len() + 1,
        insert: Vec::new(),
    });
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
    let s_ctl = "fn a() int { return @ }\nfn b() int { return 1 }\nfn c() int { return 2 }\nfn d() int { return 3 }\nfn e() int { return 4 }\nfn f() int { return 5 }\n";
    let ctl_at = s_ctl.find("return 2").unwrap() + "return ".len();
    let ctl_steps = vec![gen_step(s_ctl, ctl_at, ctl_at + 1, b"7")];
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

const V03_SRC: &str = "fn f0() int { return 0 }\nfn f1() int { return 1 }\n// middle comment\nfn f2() int { return 2 }\nfn f3() int { return 3 }\nfn f4() int { return 4 }\n";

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
    let mid = V03_SRC.find("// middle").unwrap();
    let reopen = vec![GenStep {
        start: mid,
        end: mid,
        insert: Vec::new(),
    }];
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
    let f3 = V03_SRC.find("return 3").unwrap();
    let edit = vec![gen_step(V03_SRC, f3, f3 + 1, b"30")];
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
    let f3 = V03_SRC.find("return 3").unwrap();
    let edit = vec![gen_step(V03_SRC, f3, f3 + 1, b"30")];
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
    let f3 = V03_SRC.find("return 3").unwrap();
    let brk = gen_step(V03_SRC, f3, f3 + 1, b"");
    let after = apply(V03_SRC, &brk);
    let f2 = after.find("return 2").unwrap() + "return ".len();
    let steps = vec![brk, gen_step(&after, f2, f2 + 1, b"20")];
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
    let fns = |n: usize| -> String {
        (0..n)
            .map(|i| format!("fn f{i}() int {{ return {i} }}\n"))
            .collect()
    };
    let cases: [(&str, String, usize); 6] = [
        ("3-mid", fns(3), 1),
        ("4-head", fns(4), 0),
        ("4-second", fns(4), 1),
        ("4-third", fns(4), 2),
        ("6-fourth", fns(6), 3),
        ("8-fourth", fns(8), 3),
    ];
    let mut mods = ace_aac_syntax_conformance::m4_profiles::fixture_profile_files("scalar")
        .expect("validated scalar relock");
    let mut main = String::from(
        "use app.aace_gen_ast.aace_incremental_report\nfn main() Str {\n    var s = \"\"\n",
    );
    for (name, old, target) in &cases {
        let at = old.find(&format!("return {target}")).expect("target");
        let payload = format!(
            "{at}|{}|{}|{}\n{old}return {target}{target}",
            at + 8,
            9,
            old.len()
        );
        main.push_str(&format!(
            "    s = s + \"== {name} ==\\n\" + aace_incremental_report({payload:?})\n"
        ));
    }
    main.push_str("    return s\n}\n");
    mods.push(("main.at".to_string(), main));
    let out = ace_aac_syntax_conformance::m4_native::run_native("p1453-v03-graft", &mods)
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
