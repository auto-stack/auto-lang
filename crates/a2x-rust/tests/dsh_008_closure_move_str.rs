//! Regression tests for `move` closure captures of `Str` bindings and
//! indirect `CallClosure` string arguments in `ace-a2x-rust`
//! (supporting PLAN-008 `is(type)` predicate factory returning `fn(...) bool`).

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;
use std::process::Command;

fn compile_and_run(src: &str, tag: &str) -> String {
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = compile_language_source(src, "dsh_008_closure.at", &caps)
        .unwrap_or_else(|ds| panic!("{tag}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog =
        lower_language_program(&view, "main").unwrap_or_else(|e| panic!("{tag}: lower: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("dsh_008_gap_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fs.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let exe = dir.join(if cfg!(windows) { "prog.exe" } else { "prog" });
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(dir.join("main.rs"));
    let build = ace_core::link::run_contained_output(&mut compiler).expect("invoke rustc");
    assert!(
        build.status.success(),
        "{tag}: rustc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr),
    );
    let out = Command::new(&exe).output().expect("run compiled binary");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{tag}: binary failed ({}):\nstdout:\n{}\nstderr:\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn move_closure_captures_str_and_calls_indirectly() {
    let src = r#"
fn make_eq(target Str) fn(Str) bool {
    return move (x Str) => {
        return x == target
    }
}

fn make_prefixed(prefix Str, name Str) fn(Str) bool {
    var expected = prefix + name
    var unused_tail = name + "!"
    if unused_tail == "" {
        print("empty")
    }
    return move (x Str) => {
        return x == expected
    }
}

fn make_owned_after_print(prefix Str) fn(Str) bool {
    var owned = prefix + ":"
    print(owned)
    return move (x Str) => x == owned
}

fn apply_view(pred fn(Str) bool, candidate Str) bool {
    return pred(candidate)
}

fn main() int {
    var is_date = make_eq("Date")
    var owned_date = "Da" + "te"
    print(is_date("Date"))
    print(is_date(owned_date))
    print(is_date("Array"))
    print(apply_view(make_eq("Date"), "Date"))
    print(apply_view(is_date, "RegExp"))

    var is_foo = make_prefixed("tag:", "foo")
    print(is_foo("tag:foo"))
    print(is_foo("tag:bar"))

    var is_pfx = make_owned_after_print("k")
    print(is_pfx("k:"))
    print(is_pfx("m:"))
    0
}
"#;
    let out = compile_and_run(src, "move_str");
    assert_eq!(
        out,
        "true\ntrue\nfalse\ntrue\nfalse\ntrue\nfalse\nk:\ntrue\nfalse\nvalue:0\n"
    );
}
