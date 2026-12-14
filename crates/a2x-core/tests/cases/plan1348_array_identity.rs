//! PLAN-1348 (Phase D, V-04): a fixed length is part of a function's
//! semantic identity. The canonical signature and the semantic fingerprint of
//! both the declared function and its caller must separate `[2]int` from
//! `[3]int` and from `[]int`, so a stale cached caller cannot be reused after
//! an exported length changes.

use ace_a2x_core::{semantic_fingerprint, SemanticView};
use ace_core::source::compile_language_source;

fn facts(src: &str, focus: &str) -> (String, String) {
    let checked = compile_language_source(src, "main.as", &[])
        .unwrap_or_else(|d| panic!("compile: {d:?}"))
        .checked;
    let view = SemanticView::from_checked(&checked).expect("view");
    let f = view
        .functions()
        .iter()
        .find(|f| f.source_name == focus)
        .unwrap_or_else(|| panic!("`{focus}` not in view"));
    (
        view.canonical_signature(f),
        semantic_fingerprint(&view, f).expect("fingerprint"),
    )
}

fn callee(len: &str) -> String {
    format!("pub fn take(x [{len}]int) int {{\n    return x[0]\n}}")
}

/// The caller declares `[<len>]int` from `elems`, so its own text differs only
/// where the length is written.
fn caller_with(len: &str, elems: &str) -> String {
    format!(
        "{}
fn main() int {{
    var a [{len}]int = [{elems}]
    return take(a)
}}",
        callee(len)
    )
}

fn caller(len: &str) -> String {
    caller_with(len, "1, 2")
}

#[allow(dead_code)]
fn _unused(len: &str) -> String {
    format!(
        "{}\nfn main() int {{\n    var a [{len}]int = [1, 2]\n    return take(a)\n}}",
        callee(len)
    )
}

#[test]
fn declared_length_is_part_of_the_callee_signature_and_fingerprint() {
    let (sig2, fp2) = facts(&callee("2"), "take");
    let (sig3, fp3) = facts(&callee("3"), "take");
    let (sig_dyn, fp_dyn) = facts(&callee(""), "take");
    assert_eq!(sig2, "([2]i32)->i32", "{sig2}");
    assert_eq!(sig3, "([3]i32)->i32", "{sig3}");
    assert_eq!(sig_dyn, "(List<i32>)->i32", "{sig_dyn}");
    assert_ne!(fp2, fp3);
    assert_ne!(fp2, fp_dyn);
}

/// A caller's identity carries the callee signature: changing only the
/// exported `2` to `3` invalidates the caller even though its own text and
/// the argument's literal are unchanged in shape.
#[test]
fn changing_an_exported_length_invalidates_the_caller_fingerprint() {
    let (sig_a, fp_a) = facts(&caller("2"), "main");
    let (sig_b, fp_b) = facts(&caller_with("3", "1, 2, 3"), "main");
    assert_eq!(sig_a, "()->i32");
    assert_eq!(sig_b, "()->i32");
    assert_ne!(
        fp_a, fp_b,
        "caller fingerprint must carry the callee length"
    );
}

#[test]
fn same_lengths_keep_the_fingerprint_stable() {
    let (_, fp_a) = facts(&caller_with("2", "1, 2"), "main");
    let (_, fp_b) = facts(&caller("2"), "main");
    assert_eq!(fp_a, fp_b);
}
