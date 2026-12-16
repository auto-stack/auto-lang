//! PLAN-1359 (T-04b, V-05): A2C controlled rejection tests for `[N]T`.
//! Legal Auto fixed-length array programs pass the frontend (`compile_language_source`
//! -> `SemanticView::from_checked`) and are explicitly rejected at the C backend's
//! `Family::Collections` lowering (`a2x.unsupported-type` naming `Array`),
//! while same-family dynamic lists lower cleanly to non-empty C output.

use ace_a2x_core::{Family, SemanticView, TargetProvider};
use ace_core::source::compile_language_source;

fn lower_collections(src: &str, tag: &str) -> Result<Vec<String>, ace_a2x_core::A2xReject> {
    let compiled = compile_language_source(src, "p1359_a2c.at", &[])
        .unwrap_or_else(|ds| panic!("{tag}: frontend compile failed unexpectedly: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked)
        .unwrap_or_else(|e| panic!("{tag}: SemanticView failed unexpectedly: {e:?}"));
    let fns: Vec<&_> = view.functions().iter().collect();
    ace_a2x_c::CTargetProvider.produce_fragments(&view, &fns, Family::Collections)
}

#[test]
fn a2c_rejects_fixed_array_param_by_name() {
    let src = r#"fn take3(x [3]int) int {
    return x[0] + x[1] + x[2]
}
fn main() int {
    var a [3]int = [1, 2, 3]
    return take3(a)
}
"#;
    let err = lower_collections(src, "param").unwrap_err();
    assert_eq!(err.code, "a2x.unsupported-type", "{err:?}");
    assert!(
        err.detail.contains("Array"),
        "expected Array in rejection detail, got: {err:?}"
    );
}

#[test]
fn a2c_rejects_fixed_array_local_construction_by_name() {
    let src = r#"fn main() int {
    var a [3]int = [1, 2, 3]
    a[1] = 9
    return a[0] + a[1] + a[2] + a.len()
}
"#;
    let err = lower_collections(src, "local").unwrap_err();
    assert_eq!(err.code, "a2x.unsupported-type", "{err:?}");
    assert!(
        err.detail.contains("Array"),
        "expected Array in rejection detail, got: {err:?}"
    );
}

#[test]
fn a2c_rejects_nested_fixed_array_by_name() {
    let src = r#"fn main() int {
    var rows [][3]int = []
    rows.push([1, 2, 3].move)
    return rows[0][2]
}
"#;
    let err = lower_collections(src, "nested").unwrap_err();
    assert_eq!(err.code, "a2x.unsupported-type", "{err:?}");
    assert!(
        err.detail.contains("Array"),
        "expected Array in rejection detail, got: {err:?}"
    );
}

#[test]
fn a2c_same_family_dynamic_list_control_succeeds() {
    let src = r#"fn main() int {
    var a []int = [1, 2, 3]
    a[1] = 9
    return a[0] + a[1] + a[2] + a.len()
}
"#;
    let frags = lower_collections(src, "dynamic-control")
        .expect("dynamic list in Family::Collections must succeed");
    assert!(
        frags.iter().any(|f| !f.trim().is_empty()),
        "expected non-empty C fragment for dynamic list control"
    );
}
