// Exact native inputs shared by the timed tests and the Windows preparation command.

use ace_aac_syntax_conformance::{DIGEST_SOURCE, PAGED_SOURCE};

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

fn scalar_chain_modules() -> Vec<(String, String)> {
    vec![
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
    ]
}

fn lex_bound_modules() -> Vec<(String, String)> {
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
    files
}

fn store_query_modules() -> Vec<(String, String)> {
    vec![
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
    ]
}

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

/// Positions of every `@` in `text`, in byte order: the scalar profile scans
/// each one as a lexical error (`LEX p..p+1`).
fn at_positions(text: &str) -> Vec<usize> {
    text.bytes()
        .enumerate()
        .filter(|(_, b)| *b == b'@')
        .map(|(i, _)| i)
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

const V03_SRC: &str = "fn f0() int { return 0 }\nfn f1() int { return 1 }\n// middle comment\nfn f2() int { return 2 }\nfn f3() int { return 3 }\nfn f4() int { return 4 }\n";

fn scalar_mixed_inputs() -> (String, Vec<GenStep>) {
    let mut base = String::new();
    for i in 0..8 {
        base.push_str(&format!("fn f{i}() int {{ return {i} }}\n"));
    }
    let (_, steps) = mixed_100_steps(&base);
    (base, steps)
}

fn replay_1096_inputs() -> (&'static str, Vec<GenStep>) {
    // 1096: drop the last `}` (error), restore it (repair), edit the callee.
    let src1096 = "fn twice(x int) int { return x * 3 }\nfn main() int { return twice(21) }";
    let brace = src1096.len() - 1;
    let mul = src1096.find("x * 3").expect("callee body") + "x * ".len();
    let steps1096 = vec![
        gen_step(src1096, brace, brace + 1, b""),
        gen_step(&src1096[..brace], brace, brace, b"}"),
        gen_step(src1096, mul, mul + 1, b"4"),
    ];
    (src1096, steps1096)
}

fn config_inputs() -> (&'static str, Vec<GenStep>) {
    let cfg_src = "title: \"app\"\r\nretries: 3\r\nport: 8080\r\nname: \"demo\"\r\nmode: \"dev\"\r\nowner: \"team\"\r\nlevel: 7\r\nflag: true\r\n";
    let at = cfg_src.find("8080").unwrap();
    let cfg_steps = vec![gen_step(cfg_src, at, at + 4, b"9090")];
    (cfg_src, cfg_steps)
}

fn page_inputs() -> (String, Vec<GenStep>) {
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
    (padded, pb_steps)
}

fn invalid_bounds_inputs() -> (&'static str, String, Vec<GenStep>) {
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
    (s0, after_two, bad)
}

fn prior_diagnostic_inputs() -> (&'static str, Vec<GenStep>) {
    let s_ctl = "fn a() int { return @ }\nfn b() int { return 1 }\nfn c() int { return 2 }\nfn d() int { return 3 }\nfn e() int { return 4 }\nfn f() int { return 5 }\n";
    let ctl_at = s_ctl.find("return 2").unwrap() + "return ".len();
    let ctl_steps = vec![gen_step(s_ctl, ctl_at, ctl_at + 1, b"7")];
    (s_ctl, ctl_steps)
}

fn reopen_steps() -> Vec<GenStep> {
    let mid = V03_SRC.find("// middle").unwrap();
    let reopen = vec![GenStep {
        start: mid,
        end: mid,
        insert: Vec::new(),
    }];
    reopen
}

fn edit_steps() -> Vec<GenStep> {
    let f3 = V03_SRC.find("return 3").unwrap();
    let edit = vec![gen_step(V03_SRC, f3, f3 + 1, b"30")];
    edit
}

fn after_error_steps() -> Vec<GenStep> {
    let f3 = V03_SRC.find("return 3").unwrap();
    let brk = gen_step(V03_SRC, f3, f3 + 1, b"");
    let after = apply(V03_SRC, &brk);
    let f2 = after.find("return 2").unwrap() + "return ".len();
    let steps = vec![brk, gen_step(&after, f2, f2 + 1, b"20")];
    steps
}

type GraftCases = [(&'static str, String, usize); 6];

fn graft_inputs() -> (GraftCases, Vec<(String, String)>) {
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
    (cases, mods)
}

fn chain_modules(
    profile: &str,
    src: &str,
    steps: &[GenStep],
    sub_cold: usize,
    tamper_at: i64,
    tamper_kind: usize,
) -> Vec<(String, String)> {
    let mut mods = ace_aac_syntax_conformance::m4_profiles::fixture_profile_files(profile)
        .unwrap_or_else(|e| panic!("validated {profile} relock: {e}"));
    mods.push(("chain.at".to_string(), GEN_CHAIN_DRIVER.to_string()));
    mods.push((
        "main.at".to_string(),
        gen_steps_main(steps, src, sub_cold, tamper_at, tamper_kind),
    ));
    mods
}
