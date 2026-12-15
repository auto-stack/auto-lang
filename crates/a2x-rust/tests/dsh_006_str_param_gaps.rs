//! Regression tests for borrowed `Str` parameter lowering in `ace-a2x-rust`
//! (supporting PLAN-006 `vendor/cosmokit/src/string.at` & `string_consumer.at`):
//! - Returning a `Str` parameter directly (`return s`) promotes `&'a str` to `A2xStr`
//!   before exit cleanup frees run.
//! - Initializing an owned local from a multi-read `Str` parameter (`var copy = s`,
//!   followed by `copy = "/" + s`) promotes cleanly once without double-wrapping
//!   `a2x_str_clone(a2x_str_to_owned(s)?)`.
//! - Reassigning an owned `Str` local directly from a `Str` parameter (`copy = s`)
//!   promotes via `a2x_str_to_owned`.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;
use std::process::Command;

fn compile_and_run(src: &str, tag: &str) -> String {
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = compile_language_source(src, "dsh_006_gap.at", &caps)
        .unwrap_or_else(|ds| panic!("{tag}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").unwrap_or_else(|e| panic!("{tag}: lower: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("dsh_006_gap_{tag}_{}", std::process::id()));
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
fn borrowed_str_param_return_let_multi_read_and_assign() {
    let src = r#"
fn return_direct_with_locals(source Str, trim bool) Str {
    var scratch = List<int>.new()
    scratch.push(source.len())
    if trim {
        return "trimmed:" + source
    }
    return source
}

fn sanitize_like(source Str) Str {
    var prefixed = source
    if source.len() == 0 || source.char_at(0).to_codepoint() != 47 {
        prefixed = "/" + source
    }
    return prefixed
}

fn reassign_from_param(explicit Str, has_explicit bool, fallback Str, reset bool) Str {
    var out = fallback
    if has_explicit {
        out = explicit
    }
    if reset {
        out = fallback
    }
    return out
}

fn main() int {
    print(return_direct_with_locals("abc", false))
    print(return_direct_with_locals("abc", true))
    print(sanitize_like("foo"))
    print(sanitize_like("/bar"))
    print(reassign_from_param("exp", true, "fb", false))
    print(reassign_from_param("exp", true, "fb", true))
    print(reassign_from_param("exp", false, "fb", false))
    0
}
"#;
    let stdout = compile_and_run(src, "str_param_all");
    let lines: Vec<&str> = stdout.lines().map(str::trim).collect();
    assert_eq!(
        lines,
        vec![
            "abc",
            "trimmed:abc",
            "/foo",
            "/bar",
            "exp",
            "fb",
            "fb",
            "value:0",
        ]
    );
}
