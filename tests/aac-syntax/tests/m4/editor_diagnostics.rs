//! PLAN-1431: M4 editor diagnostics on the generated frontend — file-level
//! diagnostic projection, the receiving-end gate over REAL check results, and
//! the identity-bound incremental lex.
//!
//! T-01 freezes the two LSP fixture documents (`auto-ui`
//! `lsp_ace_diagnostics_971.rs`, Windows-only) with their version sequence and
//! platform-independent coordinate expectations, so the Spark delivery can be
//! replayed against the real generated frontend (V-01..V-03).
//!
//! Every AV case keeps its closure reachable from the entry and stays within
//! the per-case budget; no case builds anything.

use std::path::{Path, PathBuf};

use ace_aac_syntax_conformance::{scratch, syntax_av_modules};

use super::generated_project::{auto_lit, generated_project_closure, prepare_av};

// ---------------------------------------------------------------------------
// T-01: the frozen LSP inputs (verbatim from the 971 fixture) and their
// platform-independent expectations.
// ---------------------------------------------------------------------------

pub const UTIL_GOOD: &str = "pub fn hello() int { return 1 }\n";
pub const UTIL_BAD: &str = "pub fn hello() int { return nosuch }\n";
pub const MAIN_GOOD: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
pub const MAIN_BAD: &str = "use ws.util.hello\nfn main() int { return nosuch_main }\n";
pub const MAIN_BAD_2: &str = "use ws.util.hello\nfn main() int { return also_bad() }\n";
/// V-01 "missing `)`": the entry document's own syntax error.
pub const MAIN_UNCLOSED: &str = "use ws.util.hello\nfn main() int { return hello(\n";
/// V-01 CJK / emoji / CRLF prefix in front of the offending token.
pub const UTIL_CJK: &str = "// 中文 😀\r\npub fn hello() int { return nosuch }\r\n";

/// The version sequence of the 971 fixture, step by step (document, version,
/// text): open clean, util breaks, util is fixed, main breaks, the rapid
/// two-step change, the out-of-order older change that must be dropped.
pub const LSP_VERSION_SEQUENCE: &[(&str, i32, &str)] = &[
    ("util.at", 1, UTIL_GOOD),
    ("main.at", 1, MAIN_GOOD),
    ("util.at", 2, UTIL_BAD),
    ("util.at", 3, UTIL_GOOD),
    ("main.at", 2, MAIN_BAD),
    ("main.at", 3, MAIN_BAD_2),
    ("main.at", 4, MAIN_GOOD),
    ("main.at", 2, MAIN_BAD), // older than 4: dropped, never resurrects
];

/// Independent byte range of `token` in `text` (the oracle for "the range
/// points at the offending token").
fn range_of(text: &str, token: &str) -> (usize, usize) {
    let start = text
        .find(token)
        .unwrap_or_else(|| panic!("{token:?} not in {text:?}"));
    (start, start + token.len())
}

/// Independent (line, UTF-16 column) of a byte offset — 1-based.
fn line_col16(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = before.matches('\n').count() + 1;
    let mut units = 0usize;
    for ch in text[line_start..offset].chars() {
        units += ch.len_utf16();
    }
    (line, units + 1)
}

#[test]
fn t01_lsp_inputs_frozen_with_independent_positions() {
    // The 971 expectations, restated without the Windows producer:
    // `return nosuch` in util is diagnosed at exactly `nosuch`.
    assert_eq!(range_of(UTIL_BAD, "nosuch"), (28, 34));
    assert_eq!(range_of(MAIN_BAD, "nosuch_main"), (41, 52));
    assert_eq!(
        range_of(UTIL_CJK, "nosuch"),
        (44, 50),
        "CJK comment (2×3 B) + emoji (4 B) + CRLF precede the token"
    );
    assert_eq!(line_col16(UTIL_BAD, 28), (1, 29));
    assert_eq!(line_col16(UTIL_BAD, 34), (1, 35));
    // The token sits on line 2 after plain ASCII: the astral emoji on line 1
    // is two UTF-16 units but does not reach this line.
    assert_eq!(line_col16(UTIL_CJK, 44), (2, 29));
    assert_eq!(line_col16(UTIL_CJK, 50), (2, 35));
    // Versions strictly increase per document; the older out-of-order main
    // change (v2 after v4) is the one the receiver must drop.
    let mut last: Vec<(String, i32)> = Vec::new();
    for (doc, version, text) in LSP_VERSION_SEQUENCE {
        assert!(*version >= 1, "{doc} v{version}");
        assert!(!text.is_empty());
        match last.iter_mut().find(|(d, _)| d == doc) {
            None => last.push((doc.to_string(), *version)),
            Some(prev) => prev.1 = prev.1.max(*version),
        }
    }
    assert_eq!(last[0].1, 3, "util ends fixed at v3");
    assert_eq!(last[1].1, 4, "the dropped older main change never advances");
}

// ---------------------------------------------------------------------------
// AV drivers (Auto) over the production `aac/source/project_diagnostics.at`
// ---------------------------------------------------------------------------

const DIAGNOSTICS_MODULE: &str = include_str!("../../../../aac/source/project_diagnostics.at");

fn project_driver() -> String {
    r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_set
use app.source_catalog.catalog_file_identity
use app.source_catalog.catalog_locate
use app.source_catalog.byte_text_range
use app.source_catalog.from_int
use app.semantic_frontend.frontend_ast_stride as ast_stride
use app.semantic_frontend.frontend_ast_kind_name as ast_kind_name
use app.semantic_frontend.frontend_ast_start as ast_start
use app.semantic_frontend.frontend_ast_end as ast_end
use app.project_diagnostics.project_check
use app.project_diagnostics.diagnostic_report
use app.project_diagnostics.snapshot_key
use app.project_diagnostics.admit_codes
use std.env.get
use std.text.split

fn join_inv(raw Str) Str {
    var inv = ""
    let parts = split(raw.clone(), ",")
    for (parts.len() > 0) {
        if (inv.len() > 0) { inv = inv + "\n" }
        inv = inv + parts.remove(0)
    }
    return inv
}

fn read_rows(label Str, want Str, files List<List<int>>, inv Str, ast List<List<int>>, src List<List<int>>) Str {
    var out = ""
    var shown = 0
    var row = 0
    for (row < paged_len(ast) / ast_stride() && shown < 4) {
        let at = row * ast_stride()
        if (ast_kind_name(List<int>.new(), paged_get(ast, at + 2)) == want) {
            let s = paged_get(ast, at + ast_start())
            out = out + "READ " + label + " " + catalog_locate(files, inv.clone(), ast, row) + " [" + byte_text_range(src, s, paged_get(ast, at + ast_end())) + "]\n"
            shown = shown + 1
        }
        row = row + 1
    }
    return out
}

fn run_one(label Str, dir Str, inv Str, mutate Str, read Str) Str {
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    var files = paged_new()
    var rows = paged_new()
    var syntax = paged_new()
    var caps = paged_new()
    let outcome = project_check("aac", "ws", dir, inv.clone(), src, ast, bases, roots, modules, files, rows, syntax, caps)
    var out = "===" + label + "===\n" + outcome + "\n"
    out = out + "AST_ROWS " + from_int(paged_len(ast) / ast_stride()) + " CAPS " + from_int(paged_len(caps) / 4) + "\n"
    if (mutate == "shift") {
        paged_set(rows, 3, paged_get(rows, 3) + 1)
        paged_set(rows, 4, paged_get(rows, 4) + 1)
    }
    if (mutate == "owner") {
        paged_set(rows, 2, 1 - paged_get(rows, 2))
    }
    // Inside the emoji's 4-byte scalar (`// ` + 中文 = 9, space = 10).
    if (mutate == "utf8") {
        paged_set(rows, 3, 11)
    }
    out = out + diagnostic_report(files, inv.clone(), src, ast, rows)
    if (read == "raw") { out = out + "RAW " + from_int(paged_len(syntax) / 5) + "\n" + raw_rows(syntax) }
    if (read != "-") { out = out + read_rows(label, read, files, inv, ast, src) }
    return out
}

// V-03: EVERY raw diagnostic of the tolerant observation, in producer order
// and untranslated (source id, kind, raw start, raw end, param) — no cut.
fn raw_rows(syntax List<List<int>>) Str {
    var out = ""
    var i = 0
    for (i < paged_len(syntax) / 5) {
        out = out + "RAW " + from_int(paged_get(syntax, i * 5)) + " " + from_int(paged_get(syntax, i * 5 + 1)) + " " + from_int(paged_get(syntax, i * 5 + 2)) + ".." + from_int(paged_get(syntax, i * 5 + 3)) + " " + from_int(paged_get(syntax, i * 5 + 4)) + "\n"
        i = i + 1
    }
    return out
}

fn main() Str {
    let raw = get("AAC1431_SCENARIOS")
    let rows = split(raw, ";")
    var out = ""
    for (rows.len() > 0) {
        let row = rows.remove(0)
        let f = split(row.clone(), "|")
        if (f.len() >= 4) {
            out = out + run_one(f.get(0).clone(), f.get(1).clone(), join_inv(f.get(2).clone()), f.get(3).clone(), f.get(4).clone())
        }
    }
    return out + "CODES " + admit_codes() + "\nSNAP " + from_int(snapshot_key("docs", "cfg", "fe").len()) + " " + from_int(snapshot_key("", "cfg", "fe").len()) + "\n"
}
"#
    .to_string()
}

fn session_driver() -> String {
    r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.source_catalog.from_int
use app.project_diagnostics.project_check
use app.project_diagnostics.diagnostic_report
use app.project_diagnostics.documents_key
use app.project_diagnostics.entry_state
use app.project_diagnostics.admit_result
use app.project_diagnostics.receive_publication
use app.project_diagnostics.rows_per_file
use app.project_diagnostics.admit_codes
use app.project_diagnostics.receive_codes
use std.env.get
use std.text.split

fn num(raw Str) int {
    var v = 0
    var i = 0
    for (i < raw.len()) {
        v = v * 10 + (raw.char_at(i).to_codepoint() - 48)
        i = i + 1
    }
    return v
}

fn ints(raw Str) List<int> {
    var out = List<int>.new()
    let parts = split(raw, ",")
    for (parts.len() > 0) {
        out.push(num(parts.remove(0)))
    }
    return out
}

fn join_inv(raw Str) Str {
    var inv = ""
    let parts = split(raw.clone(), ",")
    for (parts.len() > 0) {
        if (inv.len() > 0) { inv = inv + "\n" }
        inv = inv + parts.remove(0)
    }
    return inv
}

fn main() Str {
    let raw = get("AAC1431_STEPS")
    let rows = split(raw, ";")
    var docs = List<Str>.new()
    var entries = List<Str>.new()
    var cfgs = List<Str>.new()
    var fes = List<Str>.new()
    var counts = List<int>.new()
    var epochs = List<int>.new()
    var widths = List<int>.new()
    var out = ""
    var step = 0
    for (rows.len() > 0) {
        let row = rows.remove(0)
        let f = split(row.clone(), "|")
        let inv = join_inv(f.get(1).clone())
        let v = ints(f.get(2).clone())
        let e = ints(f.get(3).clone())
        let cfg = f.get(4).clone()
        let fe = f.get(5).clone()
        let dk = documents_key(inv.clone(), v, e)
        docs.push(dk.clone())
        entries.push(entry_state(v.get(0), e.get(0)))
        cfgs.push(cfg.clone())
        fes.push(fe.clone())
        var src = paged_new()
        var ast = paged_new()
        var bases = paged_new()
        var roots = paged_new()
        var modules = paged_new()
        var files = paged_new()
        var drows = paged_new()
        var syntax = paged_new()
        var caps = paged_new()
        let outcome = project_check("aac", "ws", f.get(0).clone(), inv.clone(), src, ast, bases, roots, modules, files, drows, syntax, caps)
        var pc = List<int>.new()
        rows_per_file(files, drows, pc)
        var d = 0
        for (d < pc.len()) {
            counts.push(pc.get(d))
            epochs.push(e.get(d))
            d = d + 1
        }
        widths.push(pc.len())
        out = out + "===step " + from_int(step) + "===\n" + outcome + "\n" + diagnostic_report(files, inv, src, ast, drows)
        step = step + 1
    }
    out = out + "CODES " + admit_codes() + "\nRECEIVE " + receive_codes() + "\n"
    let base = List<int>.new()
    var b = 0
    for (b < widths.get(0)) { base.push(-1); b = b + 1 }
    let dl = split(get("AAC1431_DELIVER"), ";")
    for (dl.len() > 0) {
        let item = dl.remove(0)
        let g = split(item.clone(), "|")
        let r = num(g.get(0).clone())
        let c = num(g.get(1).clone())
        var cancelled = 0
        if (g.len() > 2) { cancelled = num(g.get(2).clone()) }
        let admit = admit_result(docs.get(r).clone(), entries.get(r).clone(), cfgs.get(r).clone(), fes.get(r).clone(), docs.get(c).clone(), entries.get(c).clone(), cfgs.get(c).clone(), fes.get(c).clone(), cancelled)
        var line = "DELIVER " + from_int(r) + "->" + from_int(c) + " admit=" + from_int(admit)
        var ro = 0
        var co = 0
        var i = 0
        for (i < r) { ro = ro + widths.get(i); i = i + 1 }
        i = 0
        for (i < c) { co = co + widths.get(i); i = i + 1 }
        var final = ""
        var d = 0
        for (d < widths.get(c)) {
            var count = 0
            if (d < widths.get(r)) { count = counts.get(ro + d) }
            let rc = receive_publication(admit, d, count, epochs.get(co + d), base)
            line = line + " " + from_int(rc)
            final = final + "," + from_int(base.get(d))
            d = d + 1
        }
        out = out + line + " published=" + final + "\n"
    }
    return out
}
"#
    .to_string()
}

const PROJECT_DIAGNOSTICS: &str = DIAGNOSTICS_MODULE;

fn project_diagnostics_closure() -> Vec<(String, String)> {
    let mut mods = generated_project_closure();
    mods.push((
        "project_diagnostics.at".to_string(),
        PROJECT_DIAGNOSTICS.to_string(),
    ));
    mods
}

fn write_project(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir.to_path_buf()
}

fn scenario(label: &str, dir: &Path, inventory: &str, mutate: &str, read: &str) -> String {
    // Trailing fields are never empty: the driver reads all five by index.
    let mutate = if mutate.is_empty() { "-" } else { mutate };
    let read = if read.is_empty() { "-" } else { read };
    format!("{label}|{}|{inventory}|{mutate}|{read}", dir.to_str().unwrap())
}

fn section<'a>(out: &'a str, name: &str) -> &'a str {
    let marker = format!("==={name}===\n");
    let start = out
        .find(&marker)
        .unwrap_or_else(|| panic!("missing section {name}:\n{out}"))
        + marker.len();
    let rest = &out[start..];
    let end = ["\n===", "\nCODES ", "\nSNAP "]
        .iter()
        .filter_map(|marker| rest.find(marker).map(|i| start + i))
        .min()
        .unwrap_or(out.len());
    &out[start..end]
}

fn diagnostics_of(section: &str) -> Vec<&str> {
    section
        .lines()
        .filter(|l| {
            l.starts_with(|c: char| c.is_ascii_digit())
                && (l.contains(" ordinary ")
                    || l.contains(" synthetic ")
                    || l.contains(" domain ")
                    || l.contains("OWNER-MISMATCH")
                    || l.contains("BAD-BOUNDARY"))
        })
        .collect()
}

/// V-01 (generated `aac` frontend): the frozen LSP two-file project through the
/// REAL tolerant project read, binder and type checker. Only util is
/// diagnosed, at exactly `nosuch` in util's own raw bytes; the repair is a
/// clean publish.
#[test]
fn v01_project_diagnostics_name_the_own_file_and_raw_range() {
    run(|| {
        let base = scratch("m4-1431-v01");
        let util_bad =
            write_project(&base.join("util-bad"), &[("main.at", MAIN_GOOD), ("util.at", UTIL_BAD)]);
        let util_fixed =
            write_project(&base.join("util-fixed"), &[("main.at", MAIN_GOOD), ("util.at", UTIL_GOOD)]);
        let scenarios = [
            scenario("utilbad", &util_bad, "main.at,util.at", "", ""),
            scenario("utilfixed", &util_fixed, "main.at,util.at", "", ""),
        ]
        .join(";");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v01", &mods);
        let out = av.run_env("v01", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");

        // Only util is diagnosed, at exactly `nosuch` in util's own text.
        let utilbad = section(&out, "utilbad");
        assert!(utilbad.starts_with("CHECK bind "), "{utilbad}");
        let rows = diagnostics_of(utilbad);
        assert_eq!(rows.len(), 1, "one diagnostic, on util only: {utilbad}");
        let (s, e) = range_of(UTIL_BAD, "nosuch");
        let (ls, cs) = line_col16(UTIL_BAD, s);
        let (le, ce) = line_col16(UTIL_BAD, e);
        assert!(
            rows[0].starts_with(&format!(
                "0 ordinary bind.unresolved util.at {s}..{e} L{ls}:{cs}-{le}:{ce} class=0 [nosuch] DECL item "
            )),
            "{}",
            rows[0]
        );
        // The related declaration is hello's own item in util's raw bytes.
        let (ds, de) = range_of(UTIL_BAD, "pub fn hello() int { return nosuch }");
        assert!(rows[0].ends_with(&format!("DECL item {ds}..{de}")), "{}", rows[0]);
        assert!(!utilbad.contains(" main.at "), "main is not diagnosed: {utilbad}");

        // The fix clears: the repaired read is a clean publish with no
        // diagnostic left behind.
        let utilfixed = section(&out, "utilfixed");
        assert!(utilfixed.starts_with("PUBLISH "), "{utilfixed}");
        assert!(utilfixed.contains("DIAGNOSTICS 0"), "{utilfixed}");
        // Gate taxonomy (policy): publish / stale entry / dependency / close /
        // reopen / config / frontend / cancelled / unknown identity.
        assert!(out.ends_with("CODES 012223456\nSNAP 64 0\n"), "{out}");
    });
}

/// V-01 (generated frontend): breaking the entry file instead of the dependency
/// is diagnosed in main's own raw bytes, never on util.
#[test]
fn v01_entry_error_is_diagnosed_in_the_entry_file() {
    run(|| {
        let base = scratch("m4-1431-v01c");
        let main_bad =
            write_project(&base.join("main-bad"), &[("main.at", MAIN_BAD), ("util.at", UTIL_GOOD)]);
        let scenarios = scenario("mainbad", &main_bad, "main.at,util.at", "", "");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v01c", &mods);
        let out = av.run_env("v01c", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        let mainbad = section(&out, "mainbad");
        assert!(mainbad.starts_with("CHECK bind "), "{mainbad}");
        let rows = diagnostics_of(mainbad);
        assert_eq!(rows.len(), 1, "{mainbad}");
        let (ms, me) = range_of(MAIN_BAD, "nosuch_main");
        let (ls, cs) = line_col16(MAIN_BAD, ms);
        let (le, ce) = line_col16(MAIN_BAD, me);
        assert!(
            rows[0].starts_with(&format!(
                "0 ordinary bind.unresolved main.at {ms}..{me} L{ls}:{cs}-{le}:{ce} class=0 [nosuch_main] "
            )),
            "{}",
            rows[0]
        );
        let (fs, fe) = range_of(MAIN_BAD, "fn main() int { return nosuch_main }");
        assert!(rows[0].ends_with(&format!("DECL item {fs}..{fe}")), "{}", rows[0]);
        assert!(!mainbad.contains(" util.at "), "{mainbad}");
    });
}

/// V-03 (generated frontend): a range shifted by one byte is a different
/// original slice (never silently re-aligned); a range claimed by another
/// module is named through the row's own binding, never relocated.
#[test]
fn v03_shifted_and_wrong_module_ranges_are_told_apart() {
    run(|| {
        let base = scratch("m4-1431-v03");
        let util_bad =
            write_project(&base.join("util-bad"), &[("main.at", MAIN_GOOD), ("util.at", UTIL_BAD)]);
        let scenarios = [
            scenario("shift", &util_bad, "main.at,util.at", "shift", ""),
            scenario("owner", &util_bad, "main.at,util.at", "owner", ""),
        ]
        .join(";");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v03", &mods);
        let out = av.run_env("v03", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        // One byte off: a different original slice — never re-aligned.
        let (s, e) = range_of(UTIL_BAD, "nosuch");
        let shift = section(&out, "shift");
        assert!(shift.contains(&format!(" util.at {}..{} ", s + 1, e + 1)), "{shift}");
        assert!(shift.contains("[osuch ]"), "{shift}");
        // The bind row really lives in util: claiming main for it is named by
        // the row's own binding.
        let owner = section(&out, "owner");
        assert!(
            owner.contains("OWNER-MISMATCH main.at row=") && owner.contains(&format!(" {s}..{e}")),
            "{owner}"
        );
    });
}

/// V-01 (generated frontend): an unclosed entry document keeps its adjacent
/// valid nodes readable through the tolerant read, is diagnosed in its own
/// file only, and publishes nothing.
#[test]
fn v01_unclosed_source_stays_readable_and_refuses_publish() {
    run(|| {
        let base = scratch("m4-1431-v01b");
        let unclosed = write_project(
            &base.join("unclosed"),
            &[("main.at", MAIN_UNCLOSED), ("util.at", UTIL_GOOD)],
        );
        let scenarios = scenario("unclosed", &unclosed, "main.at,util.at", "", "use-path");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v01b", &mods);
        let out = av.run_env("v01b", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        let unclosed = section(&out, "unclosed");
        assert!(unclosed.starts_with("CHECK syntax "), "{unclosed}");
        assert!(!unclosed.contains("PUBLISH"), "{unclosed}");
        // The adjacent valid `use` node of the SAME broken file is readable.
        let (ps, pe) = range_of(MAIN_UNCLOSED, "ws.util.hello");
        assert!(
            unclosed.contains(&format!("READ unclosed 0 main.at {ps}..{pe} [ws.util.hello]")),
            "{unclosed}"
        );
        let rows = diagnostics_of(unclosed);
        assert_eq!(rows.len(), 1, "{unclosed}");
        // The raw parser diagnostic covers the recovered declaration in main's
        // own bytes: the recovered node starts at the preceding line break and
        // ends where the source ends.
        let (fs, fe) = range_of(MAIN_UNCLOSED, "fn main() int { return hello(");
        assert_eq!(fs, 18, "the declaration text");
        assert_eq!(MAIN_UNCLOSED.as_bytes()[17], b'\n');
        assert!(
            rows[0].contains(&format!(" main.at 17..{fe} ")),
            "{}",
            rows[0]
        );
        // The (multi-line) original slice is read back verbatim.
        assert!(
            unclosed.contains(&format!("[\nfn main() int {{ return hello(] DECL item 17..{fe}")),
            "{unclosed}"
        );
    });
}

/// V-01 (generated frontend): CJK / emoji / CRLF coordinates come from the
/// file's own bytes as UTF-16 (independent oracle), and a range that cuts a
/// multi-byte scalar is refused by name.
#[test]
fn v01_cjk_emoji_crlf_ranges_and_scalar_boundary() {
    run(|| {
        let base = scratch("m4-1431-v01d");
        let cjk = write_project(&base.join("cjk"), &[("main.at", MAIN_GOOD), ("util.at", UTIL_CJK)]);
        let scenarios = [
            scenario("cjk", &cjk, "main.at,util.at", "", ""),
            scenario("cjkboundary", &cjk, "main.at,util.at", "utf8", ""),
        ]
        .join(";");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v01d", &mods);
        let out = av.run_env("v01d", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        let cjk = section(&out, "cjk");
        let (s, e) = range_of(UTIL_CJK, "nosuch");
        let (ls, cs) = line_col16(UTIL_CJK, s);
        let (le, ce) = line_col16(UTIL_CJK, e);
        assert!(
            cjk.contains(&format!(
                " util.at {s}..{e} L{ls}:{cs}-{le}:{ce} class=0 [nosuch] "
            )),
            "{cjk}"
        );
        let (hs, he) = range_of(UTIL_CJK, "pub fn hello() int { return nosuch }");
        assert!(cjk.contains(&format!("DECL item {hs}..{he}")), "{cjk}");
        // A start inside the emoji's 4-byte scalar (`// ` + 中文 = 9, space =
        // 10, emoji = 10..14) is refused by name.
        let cjkboundary = section(&out, "cjkboundary");
        assert!(
            cjkboundary.contains(&format!("BAD-BOUNDARY util.at 11..{e}")),
            "{cjkboundary}"
        );
    });
}

/// One snapshot generation of the editor session: the project directory,
/// the open-document inventory and each document's content version / open
/// epoch, the configuration and the generated frontend.
struct Step {
    dir: PathBuf,
    inventory: &'static str,
    versions: &'static str,
    epochs: &'static str,
    config: &'static str,
    frontend: &'static str,
}

const UTIL_NINE: &str = "pub fn hello() int { return 9 }\n";

fn step(
    dir: &str,
    inventory: &'static str,
    versions: &'static str,
    epochs: &'static str,
    config: &'static str,
    frontend: &'static str,
) -> Step {
    Step {
        dir: PathBuf::from(dir),
        inventory,
        versions,
        epochs,
        config,
        frontend,
    }
}

/// Run REAL project checks for every step, then feed the results to the
/// receiving gate in `deliver` order (`result|current[|cancelled];...`).
/// A step names one of the generation directories by label.
fn run_session(tag: &str, base: &Path, steps: &[Step], deliver: &str) -> String {
    let two = |name: &str, util: &str| {
        write_project(&base.join(name), &[("main.at", MAIN_GOOD), ("util.at", util)])
    };
    let dirs: Vec<PathBuf> = steps
        .iter()
        .map(|st| match st.dir.to_str().unwrap() {
            "good" => two("good", UTIL_GOOD),
            "bad" => two("bad", UTIL_BAD),
            "nine" => two("nine", UTIL_NINE),
            // util closed: the module set is the open documents.
            _ => write_project(&base.join("closed"), &[("main.at", MAIN_GOOD)]),
        })
        .collect();
    let steps: Vec<String> = steps
        .iter()
        .zip(&dirs)
        .map(|(st, dir)| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                dir.to_str().unwrap(),
                st.inventory,
                st.versions,
                st.epochs,
                st.config,
                st.frontend
            )
        })
        .collect();
    let steps = steps.join(";");
    let mut mods = project_diagnostics_closure();
    mods.push(("main.at".into(), session_driver()));
    let t0 = std::time::Instant::now();
    let av = prepare_av(tag, &mods);
    let t1 = std::time::Instant::now();
    let out = av.run_env(tag, &[("AAC1431_STEPS", &steps), ("AAC1431_DELIVER", deliver)]);
    eprintln!("TIMING {tag}: modules={} prepare={:?} run={:?}", mods.len(), t1 - t0, t1.elapsed());
    out
}

fn deliver_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("DELIVER ")).collect()
}

/// V-02 (T-03) part 1: REAL check results delivered late. The old task really
/// ran and produced a located result; the receiver publishes it while current,
/// CLEARS it on the fix and refuses its late arrival.
#[test]
fn v02_late_result_is_refused_and_fix_clears() {
    run(|| {
        let base = scratch("m4-1431-v02a");
        let out = run_session(
            "v02a",
            &base,
            &[
                step("bad", "main.at,util.at", "1,2", "1,1", "rules-v1", "gen-a"),
                step("good", "main.at,util.at", "1,3", "1,1", "rules-v1", "gen-a"),
            ],
            "0|0;1|1;0|1",
        );
        eprintln!("{out}");
        // The old task really ran and produced a located result ...
        let s0 = section(&out, "step 0");
        assert!(s0.starts_with("CHECK bind "), "{s0}");
        let (s, e) = range_of(UTIL_BAD, "nosuch");
        assert!(
            s0.contains(&format!(" ordinary bind.unresolved util.at {s}..{e} ")),
            "{s0}"
        );
        // ... the fix is a clean publish.
        assert!(section(&out, "step 1").starts_with("PUBLISH "), "{out}");
        let lines = deliver_lines(&out);
        let expected = [
            // bad generation current: util gets 1, main stays 0
            "DELIVER 0->0 admit=0 0 0 published=,0,1",
            // the fix is current: util's old diagnostic is CLEARED
            "DELIVER 1->1 admit=0 0 0 published=,0,0",
            // the late bad result arrives after the fix: refused, not resurrected
            "DELIVER 0->1 admit=2 2 2 published=,0,0",
        ];
        assert_eq!(lines, expected, "{out}");
    });
}

/// V-02 (T-03) part 2: a dependency edit is detected although the entry
/// file's own version never moved — comparing only the entry file cannot pass.
#[test]
fn v02_dependency_edit_is_detected_with_entry_unchanged() {
    run(|| {
        let base = scratch("m4-1431-v02d");
        let out = run_session(
            "v02d",
            &base,
            &[
                step("good", "main.at,util.at", "1,1", "1,1", "rules-v1", "gen-a"),
                step("nine", "main.at,util.at", "1,4", "1,1", "rules-v1", "gen-a"),
            ],
            "0|0;1|1;0|1",
        );
        eprintln!("{out}");
        // Both generations are clean and really checked ...
        assert!(section(&out, "step 0").starts_with("PUBLISH "), "{out}");
        assert!(section(&out, "step 1").starts_with("PUBLISH "), "{out}");
        let lines = deliver_lines(&out);
        let expected = [
            "DELIVER 0->0 admit=0 0 0 published=,0,0",
            "DELIVER 1->1 admit=0 0 0 published=,0,0",
            // main is still v1 in both; util moved 1 -> 4: refused (2)
            "DELIVER 0->1 admit=2 2 2 published=,0,0",
        ];
        assert_eq!(lines, expected, "{out}");
    });
}

/// V-02 (T-03) part 3: closing the imported document is detected (the
/// pre-close result is refused) and is a hard, named failure for the importer
/// — never a stale green.
#[test]
fn v02_close_is_detected_and_not_stale_green() {
    run(|| {
        let base = scratch("m4-1431-v02b");
        let out = run_session(
            "v02b",
            &base,
            &[
                step("nine", "main.at,util.at", "1,4", "1,1", "rules-v1", "gen-a"),
                step("closed", "main.at", "1", "1", "rules-v1", "gen-a"),
            ],
            "0|0;0|1",
        );
        eprintln!("{out}");
        assert!(section(&out, "step 0").starts_with("PUBLISH "), "{out}");
        let closed = section(&out, "step 1");
        assert!(closed.starts_with("CHECK MODULE_ERR"), "{closed}");
        assert!(closed.contains("DIAGNOSTICS 0"), "{closed}");
        let lines = deliver_lines(&out);
        let expected = [
            "DELIVER 0->0 admit=0 0 0 published=,0,0",
            // util closed: the pre-close result is refused (one-document set)
            "DELIVER 0->1 admit=2 published=",
        ];
        assert_eq!(lines, expected, "{out}");
    });
}

/// V-02 (T-03) part 4: reopening the imported document under the SAME name
/// at the SAME content version is detected by the open epoch; the reopened
/// generation equals the pre-close clean generation; a cancelled check
/// publishes nothing.
#[test]
fn v02_same_name_reopen_is_detected_by_epoch() {
    run(|| {
        let base = scratch("m4-1431-v02e");
        let out = run_session(
            "v02e",
            &base,
            &[
                step("nine", "main.at,util.at", "1,4", "1,1", "rules-v1", "gen-a"),
                // same content version as before the close; only the open
                // epoch moved
                step("nine", "main.at,util.at", "1,4", "1,2", "rules-v1", "gen-a"),
            ],
            "0|0;1|1;0|1;1|1|1",
        );
        eprintln!("{out}");
        assert_eq!(section(&out, "step 1"), section(&out, "step 0"));
        let lines = deliver_lines(&out);
        let expected = [
            "DELIVER 0->0 admit=0 0 0 published=,0,0",
            "DELIVER 1->1 admit=0 0 0 published=,0,0",
            // same-name reopen at the same content version: refused by epoch
            "DELIVER 0->1 admit=2 2 2 published=,0,0",
            // cancelled
            "DELIVER 1->1 admit=5 5 5 published=,0,0",
        ];
        assert_eq!(lines, expected, "{out}");
        assert!(out.contains("CODES 012223456"), "{out}");
        // V-02: a late result for a CLOSED document (epoch 0) is refused by
        // the landing itself and leaves the last applied count untouched.
        assert!(out.contains("RECEIVE 007277 0"), "{out}");
    });
}

/// V-02 (T-03) part 5: a configuration (rules version) switch refuses results
/// computed under the previous rules, for an unchanged document set.
#[test]
fn v02_config_switch_refuses_unchanged_documents() {
    run(|| {
        let base = scratch("m4-1431-v02c");
        let out = run_session(
            "v02c",
            &base,
            &[
                step("bad", "main.at,util.at", "1,2", "1,1", "rules-v1", "gen-a"),
                step("bad", "main.at,util.at", "1,2", "1,1", "rules-v2", "gen-a"),
            ],
            "0|0;0|1;1|1",
        );
        eprintln!("{out}");
        for name in ["step 0", "step 1"] {
            assert!(section(&out, name).contains(" bind.unresolved util.at "), "{out}");
        }
        let lines = deliver_lines(&out);
        let expected = [
            // current under its own configuration: published (util: 1)
            "DELIVER 0->0 admit=0 0 0 published=,0,1",
            // configuration switch: refused, the published set is untouched
            "DELIVER 0->1 admit=3 3 3 published=,0,1",
            "DELIVER 1->1 admit=0 0 0 published=,0,1",
        ];
        assert_eq!(lines, expected, "{out}");
    });
}

/// V-02 (T-03) part 6: a generated-package switch refuses results computed by
/// the previous package, for an unchanged document set and configuration.
#[test]
fn v02_frontend_switch_refuses_unchanged_documents() {
    run(|| {
        let base = scratch("m4-1431-v02f");
        let out = run_session(
            "v02f",
            &base,
            &[
                step("bad", "main.at,util.at", "1,2", "1,1", "rules-v1", "gen-a"),
                step("bad", "main.at,util.at", "1,2", "1,1", "rules-v1", "gen-b"),
            ],
            "0|0;0|1",
        );
        eprintln!("{out}");
        for name in ["step 0", "step 1"] {
            assert!(section(&out, name).contains(" bind.unresolved util.at "), "{out}");
        }
        let lines = deliver_lines(&out);
        let expected = [
            "DELIVER 0->0 admit=0 0 0 published=,0,1",
            // generated-package switch
            "DELIVER 0->1 admit=4 4 4 published=,0,1",
        ];
        assert_eq!(lines, expected, "{out}");
    });
}

fn run<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1431-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

/// T-02b ③ (1426 gap ④): the identity-bound incremental lex on a REAL token
/// stream. A matching non-empty identity reuses (rc=1, non-empty output equal
/// to the cold lex); a mismatched identity and cancellation refuse by name
/// with an empty output; the production reparse path takes the bound gate and
/// records the accepted splice.
#[test]
fn v02_incremental_lex_bound_real_reuse_and_refusal() {
    run(|| {
        // The scalar profile has no format normalization, so the plain
        // (non-format) reparse path and its bound gate are the ones exercised.
        // One grammar decode per call is the dominant cost: four calls.
        let sample = "fn a() int { return 1 }\nfn b() int { return 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 10 + 11 }\nfn c() int { return 3 }\n";
        let needle = "return 2 + 3";
        let insert = "return 20 + 3";
        let at = sample.find(needle).unwrap();
        let main_src = format!(
            r#"use app.syntax_program.decode_program_parts
use app.syntax_frontend.fetch_parts
use app.syntax_smoke.frontend_identity
use app.syntax_smoke.bound_lex_case
use app.syntax_smoke.edit_bound_case

fn main() Str {{
    let pg = decode_program_parts(fetch_parts("scalar"))
    let fe = frontend_identity(pg)
    let ok = bound_lex_case("scalar", {sample}, {at}, {end}, {ins}, fe.clone(), fe.clone(), 0)
    let mismatch = bound_lex_case("scalar", {sample}, {at}, {end}, {ins}, "fe-other", fe.clone(), 0)
    let cancelled = bound_lex_case("scalar", {sample}, {at}, {end}, {ins}, fe.clone(), fe.clone(), 1)
    let bound_ok = edit_bound_case("scalar", {sample}, {at}, {end}, {ins}, fe.clone(), fe.clone(), 0)
    return "FE " + fe + "<<>>" + ok + "<<>>" + mismatch + "<<>>" + cancelled + "<<>>" + bound_ok
}}
"#,
            sample = auto_lit(sample),
            at = at,
            end = at + needle.len(),
            ins = auto_lit(insert),
        );
        let mut mods = syntax_av_modules();
        mods.push(("main.at".into(), main_src));
        let av = prepare_av("v02-lex", &mods);
        let out = av.run("v02-lex");
        eprintln!("{out}");
        let parts: Vec<&str> = out.split("<<>>").collect();
        assert_eq!(parts.len(), 5, "{out}");
        assert!(parts[0].starts_with("FE fe/1:"), "frontend identity: {out}");
        // Matching identity: rc=1 and the reused stream is non-empty and
        // equals a cold lex of the edited source.
        let ok = parts[1].strip_prefix("BOUND rc=1 fb=0 ").expect(&out);
        let field = |f: &str, k: &str| -> usize {
            f.split(' ')
                .find_map(|t| t.strip_prefix(k).and_then(|v| v.parse().ok()))
                .unwrap_or_else(|| panic!("{k} missing in {f}"))
        };
        let (old, toks, cold) = (field(ok, "old="), field(ok, "toks="), field(ok, "cold="));
        assert!(old > 0 && toks > 0, "{out}");
        assert_eq!(toks, cold, "{out}");
        assert!(ok.ends_with("same=1"), "{out}");
        // Mismatched identity: refused by name (fb=5), nothing reused.
        assert_eq!(
            parts[2],
            format!("BOUND rc=0 fb=5 old={old} toks=0 cold={cold} same=0"),
            "{out}"
        );
        // Cancellation: refused by name (fb=6), nothing reused.
        assert_eq!(
            parts[3],
            format!("BOUND rc=0 fb=6 old={old} toks=0 cold={cold} same=0"),
            "{out}"
        );
        // The production reparse path records the accepted splice through the
        // bound gate (ok=1, fallback=0) and reports the edited tree.
        assert!(parts[4].starts_with("LEX 1 0\nINCR|CANON\n"), "{out}");
    });
}

// ---------------------------------------------------------------------------
// V-03: source classes — synthetic (format normalization), ordinary, domain.
// ---------------------------------------------------------------------------

/// 1428's delimiter-mismatch sample (an f-string whose `${` is closed by the
/// quote) and its 1424 CJK / emoji / CRLF variant.
const FSTR_BAD: &str = "fn main() int { let s = f\"abc ${1 + 2\" }";
const FSTR_BAD_CJK: &str =
    "// first line\r\nfn main() int { let s = f\"😀 ${1 + 2)\"\r\n return 1 }";

/// V-03: format-string diagnostics on the generated `aac` frontend. The
/// producer's raw diagnostic (an end-of-source `fstr-syntax` record) is
/// projected in main's own bytes and classified as synthetic source; the
/// projected count equals the produced count; nothing is published.
#[test]
fn v03_format_string_diagnostic_is_synthetic_and_refuses_publish() {
    run(|| {
        let base = scratch("m4-1431-v03f");
        let plain = write_project(&base.join("plain"), &[("main.at", FSTR_BAD)]);
        let cjk = write_project(&base.join("cjk"), &[("main.at", FSTR_BAD_CJK)]);
        let scenarios = [
            scenario("plain", &plain, "main.at", "", ""),
            scenario("cjk", &cjk, "main.at", "", ""),
        ]
        .join(";");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v03f", &mods);
        let out = av.run_env("v03f", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        for (label, src) in [("plain", FSTR_BAD), ("cjk", FSTR_BAD_CJK)] {
            let sec = section(&out, label);
            assert!(sec.starts_with("CHECK syntax "), "{sec}");
            assert!(!sec.contains("PUBLISH"), "{sec}");
            // The projected count equals the producer's raw count.
            let produced: usize = sec
                .split("CHECK syntax ")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| panic!("{sec}"));
            let rows = diagnostics_of(sec);
            assert_eq!(rows.len(), produced, "{label}: {sec}");
            // The raw record sits at the end of main's own bytes (an empty
            // range: the normalization ran out of source) and is synthetic.
            let n = src.len();
            assert!(
                sec.contains(&format!("0 synthetic source.fstr-syntax main.at {n}..{n} ")),
                "{label}: {sec}"
            );
            assert!(sec.contains("class=2 []"), "{label}: {sec}");
        }
    });
}

/// V-03 (1424 sample, generated `aac` frontend): every raw diagnostic the
/// producer emits is handed over COMPLETE and untranslated — each record with
/// its own raw byte range inside its own file, the projected rows numbering
/// exactly as many, the LAST record not cut. Nothing is published.
///
/// What this frontend really emits for the sample: the mismatch is a single
/// end-of-source format record (no primary-position record is produced here;
/// that position is only in `normalize_semantic_formats`'s return code, see
/// `source_map::v03_delimiter_mismatch_raw_span_and_swapped_flags_on_av`).
/// The handwritten stack's three records for the same sample, INCLUDING the
/// primary position, are proven by the ignored native case below (it needs
/// the full `auto` grammar: ~48 s on AV, outside the per-case budget).
#[test]
fn v03_delimiter_mismatch_lists_every_raw_record() {
    run(|| {
        let sample = "// first line\r\nfn main() int { let s = f\"😀 ${1 + 2)\"\r\n return 1 }";
        let mut no_brace = sample.to_owned();
        no_brace.remove(sample.rfind('}').unwrap());
        let base = scratch("m4-1431-v03m");
        let scenarios = [
            scenario("mismatch", &write_project(&base.join("mismatch"), &[("main.at", sample)]), "main.at", "", "raw"),
            scenario("no-brace", &write_project(&base.join("nobrace"), &[("main.at", &no_brace)]), "main.at", "", "raw"),
        ]
        .join(";");
        let mut mods = project_diagnostics_closure();
        mods.push(("main.at".into(), project_driver()));
        let av = prepare_av("v03m", &mods);
        let out = av.run_env("v03m", &[("AAC1431_SCENARIOS", &scenarios)]);
        eprintln!("{out}");
        for (label, src) in [("mismatch", sample), ("no-brace", no_brace.as_str())] {
            let sec = section(&out, label);
            assert!(sec.starts_with("CHECK syntax "), "{sec}");
            assert!(!sec.contains("PUBLISH"), "{sec}");
            let count: usize = sec
                .split("CHECK syntax ")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| panic!("{sec}"));
            let raw: Vec<&str> = sec.lines().filter(|l| l.starts_with("RAW ")).collect();
            // the header line plus exactly one line per produced record
            assert_eq!(raw.len(), count + 1, "{label}: {sec}");
            for line in &raw[1..] {
                let f: Vec<&str> = line.split_whitespace().collect();
                assert_eq!(f[1], "0", "every record names its own file: {line}");
                let (lo, hi) = f[3].split_once("..").unwrap_or_else(|| panic!("{label}: {line}"));
                let (lo, hi): (usize, usize) = (lo.parse().unwrap(), hi.parse().unwrap());
                assert!(lo <= hi && hi <= src.len(), "{label}: {line}");
            }
            // every raw record becomes a located diagnostic of this file
            assert_eq!(diagnostics_of(sec).len(), count, "{label}: {sec}");
        }
        // Pinned raw listing of this frontend for the two samples.
        let expected = [
            "===mismatch===\nCHECK syntax 1",
            "RAW 0 10 68..68 0",
            "===no-brace===\nCHECK syntax 2",
            "RAW 0 2 0..66 219",
            "RAW 0 10 67..67 0",
        ];
        for e in expected {
            assert!(out.contains(e), "missing {e:?}:\n{out}");
        }
    });
}

/// Native check (NOT part of the suite: the handwritten Auto syntax machine
/// decodes the full `auto` grammar and takes ~48 s on AV even for a correct
/// source). Run explicitly and keep the output as evidence:
/// `cargo nextest run -p ace-aac-syntax-conformance --features portable-frontend
///  --test portable_frontend --config-file .config/nextest-full.toml
///  -E 'test(v03_handwritten_delimiter_records_native)' --run-ignored ignored --no-capture`
/// 1424's sample on the handwritten stack yields SEVERAL raw diagnostics and
/// every one keeps its original position: two recovery records, THEN the
/// format-string record (kind 10) at the closing quote — the primary position
/// a first-diagnostic cut would lose.
#[test]
#[ignore = "native check: ~48 s on AV (full auto grammar on the handwritten machine)"]
fn v03_handwritten_delimiter_records_native() {
    run(|| {
        // 1424's sample: the f-string's `${` is closed by `)`, then the quote.
        let sample = "// first line\r\nfn main() int { let s = f\"😀 ${1 + 2)\"\r\n return 1 }";
        // The closing quote of the broken f-string.
        let quote = sample.rfind('"').unwrap();
        let main_src = format!(
            r#"use app.syntax_smoke.diagnostic_positions_case
fn main() Str {{
    return diagnostic_positions_case("auto", {})
}}
"#,
            auto_lit(sample)
        );
        let mut mods = syntax_av_modules();
        mods.push(("main.at".into(), main_src));
        let av = prepare_av("v03m-native", &mods);
        let out = av.run("v03m-native");
        eprintln!("{out}");
        let rows: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
            .collect();
        // Three raw diagnostics: two recovery records, THEN the format-string
        // record. A first-diagnostic cut drops the primary position.
        let kinds: Vec<&str> = rows.iter().map(|r| r.split(' ').next().unwrap()).collect();
        assert_eq!(kinds, ["2", "3", "10"], "{out}");
        for row in &rows {
            let range = row.split(' ').nth(1).unwrap();
            let (lo, hi) = range.split_once("..").unwrap();
            let (lo, hi): (usize, usize) = (lo.parse().unwrap(), hi.parse().unwrap());
            assert!(hi <= sample.len() && lo <= hi, "{row}");
        }
        assert!(out.contains(&format!("10 {quote}..{} ", quote + 1)), "{out}");
    });
}

/// V-03: the domain producer on this line hands over STRINGS only (a code and
/// a detail) — no row, no offset. The projection keeps the code and reports
/// the diagnostic UNLOCATED; it never recovers a file or offset from the
/// message text. Typed rows of the three source classes over the same real
/// AST stay distinguishable (`ordinary` / `domain` / `synthetic`).
#[test]
fn v03_domain_string_producer_is_unlocated_and_classes_stay_apart() {
    const AGE: &str = "node M {\n    msg Msg {\n        Add(int)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"t\" {}\n    }\n}\n";
    const DOMAINS_AT: &str = include_str!("../../../../aac/semantics/domains/domains.at");
    const DOMAIN_ROWS_AT: &str =
        include_str!("../../../../aac/semantics/domains/domain_rows.at");
    run(|| {
        let base = scratch("m4-1431-v03d");
        let dir = write_project(&base.join("age"), &[("main.at", AGE)]);
        let main_src = format!(
            r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_push
use app.paged.paged_set
use app.semantic_frontend.frontend_catalog_program
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_extract_domain_role_rows
use app.semantic_frontend.frontend_ast_stride as ast_stride
use app.semantic_frontend.frontend_ast_start as ast_start
use app.semantic_frontend.frontend_ast_end as ast_end
use app.semantic_frontend.frontend_ast_source as ast_source
use app.source_catalog.catalog_observe_project
use app.source_catalog.from_int
use app.domain_rows.domain_rows_validate
use app.project_diagnostics.diagnostic_report
use app.project_diagnostics.unlocated_report
use app.project_diagnostics.stage_ordinary
use app.project_diagnostics.stage_domain
use app.project_diagnostics.stage_synthetic
use app.project_diagnostics.diag_fstr_syntax

fn typed(rows List<List<int>>, stage int, code int, id int, start int, end int, ast_row int) int {{
    paged_push(rows, stage)
    paged_push(rows, code)
    paged_push(rows, id)
    paged_push(rows, start)
    paged_push(rows, end)
    paged_push(rows, ast_row)
    paged_push(rows, 0)
    paged_push(rows, 0)
    paged_push(rows, 0)
    return 0
}}

fn main() Str {{
    let pg = frontend_catalog_program("age-component")
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    var files = paged_new()
    var imports = paged_new()
    var itext = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    var counts = paged_new()
    let err = catalog_observe_project("age-component", "ws", "{}", "main.at", src, ast, bases, roots, modules, files, imports, itext, diags, caps, counts)
    if (err.len() > 0) {{ return "OBSERVE " + err }}
    var rrows = paged_new()
    let n = frontend_extract_domain_role_rows(ast, rrows)
    // The real domain producer over its real role rows with the first row's
    // index moved: its verdict is strings only.
    var m1 = paged_new()
    var i = 0
    for (i < paged_len(rrows)) {{ paged_push(m1, paged_get(rrows, i)); i = i + 1 }}
    paged_set(m1, 0, paged_get(rrows, 0) + 1)
    var errs = List<Str>.new()
    let v = domain_rows_validate(pg, ast, src, m1, modules, bases, roots, frontend_domain_map_hash(), errs)
    var out = "DOMAIN v=" + from_int(v) + " errs=" + from_int(errs.len()) + "\n"
    out = out + unlocated_report(errs.get(0).clone(), errs.get(1).clone())
    // Typed rows over the SAME real AST row: the three source classes.
    var rows = paged_new()
    let id = paged_get(ast, ast_source())
    let s = paged_get(ast, ast_start())
    let e = paged_get(ast, ast_end())
    typed(rows, stage_ordinary(), -11, id, s, e, 0)
    typed(rows, stage_domain(), 0, id, s, e, 0)
    typed(rows, stage_synthetic(), diag_fstr_syntax(), id, s, e, -1)
    out = out + "ROWS " + from_int(n) + "\n" + diagnostic_report(files, "main.at", src, ast, rows)
    return out
}}
"#,
            dir.to_str().unwrap()
        );
        use super::generated_project::project_closure_for;
        let mut mods = project_closure_for("age-component");
        mods.push((
            "digest.at".to_string(),
            ace_aac_syntax_conformance::DIGEST_SOURCE.to_string(),
        ));
        mods.push(("domains.at".to_string(), DOMAINS_AT.to_string()));
        mods.push(("domain_rows.at".to_string(), DOMAIN_ROWS_AT.to_string()));
        mods.push(("project_diagnostics.at".to_string(), PROJECT_DIAGNOSTICS.to_string()));
        mods.push(("main.at".into(), main_src));
        let av = prepare_av("v03d", &mods);
        let out = av.run("v03d");
        eprintln!("{out}");
        // The real producer refused (strings only) ...
        let v: i64 = out
            .split("DOMAIN v=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("{out}"));
        assert!(v != 0, "{out}");
        // ... and the projection keeps its code WITHOUT inventing a location.
        let unlocated = out
            .lines()
            .find(|l| l.starts_with("UNLOCATED domain "))
            .unwrap_or_else(|| panic!("{out}"));
        assert!(unlocated.starts_with("UNLOCATED domain domain."), "{unlocated}");
        assert!(!unlocated.contains(" main.at ") && !unlocated.contains(".."), "{unlocated}");
        // Typed rows over the same real AST: classes are told apart by name.
        let classes: Vec<&str> = out
            .lines()
            .filter_map(|l| l.strip_prefix(|c: char| c.is_ascii_digit()))
            .filter_map(|l| {
                l.strip_prefix(' ').and_then(|l| {
                    ["ordinary", "domain", "synthetic"]
                        .iter()
                        .find(|c| l.starts_with(&format!("{c} ")))
                })
            })
            .map(|c| *c)
            .collect();
        assert_eq!(classes, ["ordinary", "domain", "synthetic"], "{out}");
    });
}
