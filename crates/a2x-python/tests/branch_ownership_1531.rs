//! PLAN-1531 R3. Exercise the real A2PY provider and its explicit release ledger.
use ace_a2x_core::{
    A2xReject, Family, FileSet, FilesetRequest, FragmentText, SemanticView, TargetProvider,
};
use ace_a2x_python::{
    lower::{lower_language_fn_py, print_fragment},
    provider::is_py_lane_helper,
    PythonTargetProvider,
};
use std::process::Command;

fn lower(body: &str, language: bool) -> Result<FileSet, A2xReject> {
    let source = format!("type UrlQuery {{\n    raw Str\n}}\n{body}");
    let checked = ace_core::source::compile_language_source(&source, "branch_ownership.as", &[])
        .unwrap_or_else(|ds| panic!("frontend rejected fixture: {ds:?}"))
        .checked;
    let view = SemanticView::from_checked(&checked).expect("semantic view");
    let fns: Vec<_> = view
        .functions()
        .iter()
        .filter(|f| !is_py_lane_helper(f.name))
        .collect();
    let provider = PythonTargetProvider;
    let family = Family::Collections;
    let texts = if language {
        fns.iter()
            .map(|f| lower_language_fn_py(&view, f).map(|f| print_fragment(&f)))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        provider.produce_fragments(&view, &fns, family)?
    };
    let fragments: Vec<_> = fns
        .iter()
        .zip(&texts)
        .map(|(f, text)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: "",
            text,
        })
        .collect();
    provider.assemble_fileset(FilesetRequest {
        entry: "main",
        input_hash: "branch_ownership",
        family,
        fragments: &fragments,
        view: Some(&view),
        runtime: &provider.runtime_source(&view, family)?,
        prelude_seed: None,
        origins: None,
        source_sha256: None,
    })
}

fn runs_cleanly(source: &str, language: bool) {
    let fileset = lower(source, language).expect("reachable code owns its inputs");
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in fileset.files {
        std::fs::write(dir.path().join(name), content).unwrap();
    }
    let python = std::env::var_os("A2PY_PYTHON")
        .or_else(|| std::env::var_os("PYO3_PYTHON"))
        .unwrap_or_else(|| (if cfg!(windows) { "python" } else { "python3" }).into());
    let trace = dir.path().join("ledger.json");
    let run = Command::new(python)
        .current_dir(dir.path())
        .args(["-I", "-B", "a2x_main.py"])
        .env("A2X_PY_TRACE_JSON", &trace)
        .output()
        .expect("execute generated Python");
    assert!(run.status.success(), "{run:?}");
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        "value:0",
        "{run:?}"
    );
    let ledger: serde_json::Value = serde_json::from_slice(&std::fs::read(trace).unwrap()).unwrap();
    assert!(ledger["alloc_count"].as_u64().unwrap() > 0, "{ledger}");
    assert_eq!(ledger["alloc_count"], ledger["free_count"], "{ledger}");
    assert_eq!(ledger["double_free_count"], 0, "{ledger}");
    assert_eq!(ledger["live_bytes"], 0, "{ledger}");
    assert_eq!(ledger["live_strs"], serde_json::json!([]), "{ledger}");
}

fn rejects_moved_root(source: &str, language: bool) {
    let err = lower(source, language)
        .err()
        .expect("expected a moved root rejection");
    assert_eq!(err.code, "a2x.unsupported-expr", "{err:?}");
    assert!(
        err.detail.contains("use-after-move") && err.detail.contains("_out"),
        "{err:?}"
    );
}

#[test]
fn parse_query_with_early_record_return_does_not_move_the_surviving_path() {
    // Reduced from stdlib/ace/asm/url.at. Keep a two-parameter signature, the
    // early RecordCtor, read-modify-write and the cloned field on the other exit.
    runs_cleanly(
        r#"
fn parse_query_with(q Str, plus_as_space bool) UrlQuery {
    var out Str = ""
    if (q.len() == 0) { return UrlQuery { raw: out } }
    out = out + q
    return UrlQuery { raw: out.clone() }
}
fn main() int {
    let empty Str = ""
    let query Str = "key=value"
    let a = parse_query_with(empty, false)
    let b = parse_query_with(query, true)
    if (a.raw.len() != 0) { return 1 }
    if (b.raw != query) { return 2 }
    return 0
}
"#,
        false,
    );
}

#[test]
fn sibling_reads_entry_and_a_whole_assignment_revives_the_join() {
    runs_cleanly(
        r#"
fn recover(take bool) int {
    var out Str = "old"
    if (take) {
        let saved = UrlQuery { raw: out }
        if (saved.raw.len() != 3) { return 1 }
    } else {
        if (out.len() != 3) { return 2 }
    }
    out = "newer"
    return out.len()
}
fn main() int {
    if (recover(true) != 5) { return 1 }
    if (recover(false) != 5) { return 2 }
    return 0
}
"#,
        false,
    );
}

#[test]
fn nested_early_returns_and_reinitialized_continue_do_not_poison_loop_exit() {
    runs_cleanly(
        r#"
fn choose(stop bool, take bool) UrlQuery {
    var out Str = "a"
    var i = 0
    for (i < 2) {
        if (stop) {
            if (take) {
                return UrlQuery { raw: out }
            } else {
                return UrlQuery { raw: out.clone() }
            }
        }
        if (i == 0) {
            let saved = UrlQuery { raw: out }
            out = saved.raw.clone()
            i = i + 1
            continue
        }
        out = out + out
        break
    }
    return UrlQuery { raw: out }
}
fn main() int {
    let x = choose(true, true)
    let y = choose(true, false)
    let z = choose(false, false)
    if (x.raw.len() != 1) { return 1 }
    if (y.raw.len() != 1) { return 2 }
    if (z.raw.len() != 2) { return 3 }
    return 0
}
"#,
        false,
    );
}

#[test]
fn repeated_record_binding_releases_every_previous_owner() {
    // The generated Python slot outlives each lexical loop iteration.
    // Resetting the moved root alone must not leak the previous record.
    runs_cleanly(
        r#"
fn main() int {
    var out Str = "again"
    var i = 0
    for (i < 3) {
        let saved = UrlQuery { raw: out }
        out = saved.raw.clone()
        i = i + 1
    }
    if (out.len() != 5) { return 1 }
    return 0
}
"#,
        false,
    );
}

#[test]
fn a_reaching_move_survives_sibling_assignment_and_missing_else() {
    for sibling in ["", "else { out = \"replaced\" }"] {
        let src = format!(
            r#"
fn select_path(take bool) int {{
    var out Str = "old"
    if (take) {{ let saved = UrlQuery {{ raw: out }} }} {sibling}
    return out.len()
}}
fn main() int {{ return select_path(true) }}
"#
        );
        rejects_moved_root(&src, false);
    }
}

#[test]
fn back_edges_and_break_preserve_unrecovered_moves() {
    for edge in ["continue", "", "break"] {
        let after = if edge == "break" { "out.len()" } else { "0" };
        let src = format!(
            r#"
fn main() int {{
    var out Str = "old"
    var i = 0
    for (i < 2) {{
        if (out.len() == 0) {{ return 1 }}
        let saved = UrlQuery {{ raw: out }}
        i = i + 1
        {edge}
    }}
    return {after}
}}
"#
        );
        rejects_moved_root(&src, false);
    }
}

#[test]
fn language_copy_keeps_text_live_but_list_transfer_kills_the_root() {
    runs_cleanly(
        r#"
fn main() int {
    let out Str = "keep"
    let other = out.move
    if (other.len() != 4) { return 1 }
    if (out.len() != 4) { return 2 }
    return 0
}
"#,
        true,
    );
    rejects_moved_root(
        r#"
fn main() int {
    let out = List<int>.new()
    let other = out.move
    return out.len()
}
"#,
        true,
    );
}

#[test]
fn loop_releases_each_record_returned_by_a_call() {
    runs_cleanly(
        r#"
fn make() UrlQuery {
    var out Str = "again"
    return UrlQuery { raw: out }
}
fn main() int {
    var i = 0
    for (i < 3) {
        let saved = make()
        if (saved.raw.len() != 5) { return 1 }
        i = i + 1
    }
    return 0
}
"#,
        false,
    );
}

#[test]
fn field_write_after_move() {
    rejects_moved_root(
        r#"
type A { n int }
type B { q A }
fn use_path(take bool) int {
    var out = A { n: 1 }
    if (take) { let saved = B { q: out } }
    out.n = 2
    return 0
}
fn main() int { return use_path(true) }
"#,
        false,
    );
}

#[test]
fn loop_list_aliased_to_outer_var_not_cleared() {
    runs_cleanly(
        r#"
fn make_list(v int) List<int> {
    var xs = List<int>.new()
    xs.push(v)
    return xs
}
fn main() int {
    let tag Str = "ok"
    var prev = make_list(0)
    var i = 1
    for (i < 4) {
        let cur = make_list(i)
        if (prev.get(0) != i - 1) { return 1 }
        prev = cur
        i = i + 1
    }
    if (prev.get(0) != 3 || tag.len() != 2) { return 2 }
    return 0
}
"#,
        false,
    );
}
