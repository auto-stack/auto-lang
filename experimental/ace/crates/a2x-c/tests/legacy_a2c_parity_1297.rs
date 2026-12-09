//! PLAN-1297 Phase 2: Legacy `test/a2c/` cases lowered through ACE's
//! `ace-a2x-c` (`compile_language_source` -> `SemanticView` -> `CTargetProvider`),
//! zero legacy `trans::c` imports.

use ace_a2x_core::{Family, SemanticView, TargetProvider};
use ace_core::source::compile_language_source;

fn assert_lowers_to_c(src: &str, rel: &str) {
    let wrapped;
    let run_src = if src.contains("fn main") { src } else { wrapped = format!("fn main() {{\n{src}\n}}"); wrapped.as_str() };
    let compiled = compile_language_source(run_src, "legacy_a2c.at", &[])
        .unwrap_or_else(|ds| panic!("{rel}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).unwrap_or_else(|e| panic!("{rel}: view failed: {e:?}"));
    let fns: Vec<&_> = view.functions().iter().collect();
    let frags = ace_a2x_c::CTargetProvider
        .produce_fragments(&view, &fns, Family::Collections)
        .or_else(|_| ace_a2x_c::CTargetProvider.produce_fragments(&view, &fns, Family::RecordText))
        .or_else(|_| ace_a2x_c::CTargetProvider.produce_fragments(&view, &fns, Family::Scalar))
        .unwrap_or_else(|e| panic!("{rel}: C lower failed: {e:?}"));
    assert!(frags.iter().any(|f| !f.trim().is_empty()), "{rel}: empty C output");
}

/// Legacy source: `crates/auto-lang/test/a2c/03_control_flow/005_mut_counter/mut_counter.case.ad` (`legacy.03_control_flow.005_mut_counter`)
#[test]
fn p1297_a2c_c_005_mut_counter_mut_counter_case() {
    assert_lowers_to_c(r#"fn main() int {
    var i = 0
    for i < 5 {
        i = i + 1
    }
    i
}
"#, r#"crates/auto-lang/test/a2c/03_control_flow/005_mut_counter/mut_counter.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/03_control_flow/006_mut_accumulator/mut_accumulator.case.ad` (`legacy.03_control_flow.006_mut_accumulator`)
#[test]
fn p1297_a2c_c_006_mut_accumulator_mut_accumulator_case() {
    assert_lowers_to_c(r#"fn main() int {
    var sum = 0
    var i = 0
    for i < 10 {
        sum = sum + i
        i = i + 1
    }
    sum
}
"#, r#"crates/auto-lang/test/a2c/03_control_flow/006_mut_accumulator/mut_accumulator.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/03_control_flow/008_mut_multiple/mut_multiple.case.ad` (`legacy.03_control_flow.008_mut_multiple`)
#[test]
fn p1297_a2c_c_008_mut_multiple_mut_multiple_case() {
    assert_lowers_to_c(r#"fn main() int {
    var sum = 0
    var product = 1
    var i = 1
    for i < 5 {
        sum = sum + i
        product = product * i
        i = i + 1
    }
    sum + product
}
"#, r#"crates/auto-lang/test/a2c/03_control_flow/008_mut_multiple/mut_multiple.case.ad"#);
}
