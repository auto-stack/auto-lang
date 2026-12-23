//! PLAN-1426: M4 generated-frontend incremental parity, axis-switch isolation,
//! 1424/1425 sample replay, overlay identity verification, and error-source
//! detection under `ace-aac-frontend`.
//!
//! Each test runs fast (`<= 10.000s` in debug/test profile) with zero implicit
//! builds. The standalone full generated-bundle replay (100-step scalar +
//! 100-step JSON on the `auto-parser@2f7175c` generated Auto frontend, all 4
//! overlays, and all 8 demo grammars with cold/incremental/RSS measurements) is
//! executed explicitly in `~/autostack/plan-artifacts/plan-1426/`.

use std::collections::BTreeSet;
use std::rc::Rc;

use ace_aac_syntax_conformance::{BUDGET, DIGEST_SOURCE, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::{compile as compile_grammar, compile_profile, compile_profile_overlay};
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::edit::{incremental_reparse, IncrementalResult};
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
const SCALAR_GEN_RT: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_frontend_rt.at");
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
fn chain_incremental(inc: IncrementalResult) -> ParseOutput {
    ParseOutput {
        tree: inc.tree,
        tokens: inc.tokens,
        lex_diags: inc.lex_diags,
        grafted_decls: inc.reused_decls,
    }
}

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1426-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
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

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id = std::collections::BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn run_av_auto_str(tag: &str, files: &[(String, String)]) -> String {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    });
    let dir = ace_aac_syntax_conformance::scratch(&format!("av-{tag}"));
    let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
        .unwrap_or_else(|e| panic!("{tag} av cold: {e}"));
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(30),
        ..ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default());
    drop(av);
    let _ = std::fs::remove_dir_all(&dir);
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).expect("utf8 output"),
        other => panic!("{tag} unexpected AV outcome: {other:?}"),
    }
}

/// V-01: Parser-020's exact 100-step scalar edit sequence (including syntax
/// error injection at `step % 10 == 4` and recovery at `step % 10 == 5`).
/// Every step asserts byte-exact CST + diagnostic + lossless parity against a
/// clean cold parse and confirms non-zero declaration reuse.
#[test]
fn v01_scalar_100_step_edits_and_reuse() {
    run_on_big_stack(|| {
        let program = compile_profile(AUTO_SOURCE_GRAMMAR, "scalar")
            .expect("compile auto-source scalar profile");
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
    });
}

/// T-00 / T-02b ②: repo-replayable 100-step chained JSON incremental edit
/// sequence (`old_out = chain_incremental(inc)`), including 10 syntax-error
/// steps and 10 recovery steps. Every step asserts lossless reconstruction,
/// byte-exact CST + diagnostic parity against a clean cold parse, and
/// non-zero declaration reuse across untouched top-level JSON objects.
#[test]
fn v01_json_100_step_chained_edits_and_reuse() {
    run_on_big_stack(|| {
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
            inc.tree.assert_lossless(&new_snap).expect("json inc lossless");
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
    });
}

/// T-00 / T-02b ②: real AV chained incremental replay on the locked 5-module
/// `scalar` generated bundle (`old_out = inc` across cold -> valid edit ->
/// syntax error -> recovery -> valid edit). Compares every step byte-for-byte
/// against a fresh cold generated parse, checks lossless reconstruction, and
/// asserts `reused_decls > 0`.
#[test]
fn v01_generated_scalar_chained_incremental_on_av() {
    run_on_big_stack(|| {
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
            assert_eq!(lossless, 0, "step {step_num} assert_lossless must return 0: {out}");
            assert!(reused > 0, "step {step_num} must reuse untouched decls: {out}");
            if step_num == 2 {
                assert!(diags > 0, "step 2 error edit must produce diagnostics: {out}");
            } else {
                assert_eq!(diags, 0, "step {step_num} must be diagnostic-free: {out}");
            }
        }
    });
}

/// V-01: verify `aac/syntax/syntax_incremental.at`'s new identity-bound gate
/// `incremental_lex_bound` rejects empty identity, mismatched identity, and
/// cancelled edits on real AV (leaving `toks_out` empty), while allowing an
/// identical non-empty identity to enter `incremental_lex`.
#[test]
fn v01_auto_incremental_lex_bound_gate() {
    run_on_big_stack(|| {
        let mut files = ace_aac_syntax_conformance::syntax_av_modules();
        files.retain(|(name, _)| {
            name != "paged_file.at"
                && name != "source_catalog.at"
                && name != "syntax_incremental.at"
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
    });
}

/// V-01: replay representative PLAN-1424 (CRLF/CJK/emoji + format string
/// interpolation & broken-delimiter recovery) and PLAN-1425 (ordinary fn +
/// AGE component event + config pair) samples through incremental edit and
/// assert exact parity with clean cold parse.
#[test]
fn v01_replay_1424_and_1425_samples() {
    run_on_big_stack(|| {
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
        let s1425_cfg_old = "name: \"demo\"\nversion: \"1\"\nport: 8080\nmode: \"dev\"\nowner: \"team\"\n";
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
    });
}

/// V-03: compile `auto-source.at` with all four frozen overlays, assert
/// distinct grammar identities, verify incremental == clean cold parity for
/// each overlay, and confirm an injected wrong-source copy is caught.
#[test]
fn v03_four_overlays_parity_and_error_source_injection() {
    run_on_big_stack(|| {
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
            assert_eq!(repl.len(), eq_lit.len(), "{name}: literal swap must be equal-length");
            assert_eq!(repl.len(), eq_struct.len(), "{name}: structural swap must be equal-length");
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
    });
}

/// V-02: verify Auto `store.at` and `query.at` compile cleanly under the
/// `ace-aac-frontend` lane and reject cross-axis reuse on real AV.
#[test]
fn v02_store_and_query_frontend_identity_on_av() {
    run_on_big_stack(|| {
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
    });
}
