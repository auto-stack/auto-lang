//! PLAN-1297 Phase 2: Legacy cases lowered through ACE's `ace-a2x-ts`
//! (`compile_language_source` -> `SemanticView` ->
//! `TypeScriptTargetProvider` + `JavaScriptTargetProvider`), zero legacy `trans::javascript` imports.

use ace_a2x_core::{Family, SemanticView, TargetProvider};
use ace_a2x_ts::lower::mentions_legacy_emitter;
use ace_core::source::compile_language_source;

fn assert_lowers_to_ts_and_js(src: &str, rel: &str) {
    let wrapped;
    let run_src = if src.contains("fn main") { src } else { wrapped = format!("fn main() {{\n{src}\n}}"); wrapped.as_str() };
    let compiled = compile_language_source(run_src, "legacy_a2ts.at", &[])
        .unwrap_or_else(|ds| panic!("{rel}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).unwrap_or_else(|e| panic!("{rel}: view failed: {e:?}"));
    let fns: Vec<&_> = view.functions().iter().collect();
    let ts_frags = ace_a2x_ts::TypeScriptTargetProvider
        .produce_fragments(&view, &fns, Family::Collections)
        .unwrap_or_else(|e| panic!("{rel}: TS lower failed: {e:?}"));
    assert!(ts_frags.iter().any(|f| !f.trim().is_empty()), "{rel}: empty TS");
    assert!(ts_frags.iter().all(|f| !mentions_legacy_emitter(f)), "{rel}: legacy emitter leak");
    let js_frags = ace_a2x_ts::JavaScriptTargetProvider
        .produce_fragments(&view, &fns, Family::Collections)
        .unwrap_or_else(|e| panic!("{rel}: JS lower failed: {e:?}"));
    assert!(js_frags.iter().any(|f| !f.trim().is_empty()), "{rel}: empty JS");
}

/// Legacy source: `crates/auto-lang/test/a2r/08_generics/001_type_alias/type_alias.case.ad` (`legacy.a2r.08_generics.001_type_alias`)
#[test]
fn p1297_a2ts_c_001_type_alias_type_alias_case() {
    assert_lowers_to_ts_and_js(r#"type List<T> = List<T, Heap>;

fn main() {
    let list = List.new();
    list.push(1);
    list.push(2);
}
"#, r#"crates/auto-lang/test/a2r/08_generics/001_type_alias/type_alias.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/08_generics/003_generic_field/generic_field.case.ad` (`legacy.a2r.08_generics.003_generic_field`)
#[test]
fn p1297_a2ts_c_003_generic_field_generic_field_case() {
    assert_lowers_to_ts_and_js(r#"// Test generic type fields in structs (Plan 059 Phase 1)
// Simplified test: just checks that generic type in field declaration works

type Box<T> {
    value T
}

type Container {
    data Box<int>
}

fn main() {
    let x = 42
}
"#, r#"crates/auto-lang/test/a2r/08_generics/003_generic_field/generic_field.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/002_option_construct/option_construct.case.ad` (`legacy.a2r.09_option_result.002_option_construct`)
#[test]
fn p1297_a2ts_c_002_option_construct_option_construct_case() {
    assert_lowers_to_ts_and_js(r#"// Plan 159: Option/Result constructor transpilation test

fn maybe_value(x int) ?int {
    if x > 0 {
        return Some(x)
    }
    return None
}

fn divide(a int, b int) !int {
    if b == 0 {
        return Err("division by zero")
    }
    return Ok(a / b)
}

fn main() {
    let a = Some(42)
    let b = None
    let c = Ok(100)
    let d = Err("something went wrong")

    let result1 = maybe_value(10)
    let result2 = divide(10, 2)
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/002_option_construct/option_construct.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/020_question_arithmetic/question_arithmetic.case.ad` (`legacy.a2r.09_option_result.020_question_arithmetic`)
#[test]
fn p1297_a2ts_c_020_question_arithmetic_question_arithmetic_case() {
    assert_lowers_to_ts_and_js(r#"fn add_values() ?int {
    let a = 10
    let b = 20
    let result = a + b
    May.val(result)
}

fn main() {
    let sum = add_values()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/020_question_arithmetic/question_arithmetic.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/021_question_comparison/question_comparison.case.ad` (`legacy.a2r.09_option_result.021_question_comparison`)
#[test]
fn p1297_a2ts_c_021_question_comparison_question_comparison_case() {
    assert_lowers_to_ts_and_js(r#"fn check_value() ?bool {
    let x = 42
    let is_positive = x > 0
    May.val(is_positive)
}

fn main() {
    let result = check_value()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/021_question_comparison/question_comparison.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/022_question_literal/question_literal.case.ad` (`legacy.a2r.09_option_result.022_question_literal`)
#[test]
fn p1297_a2ts_c_022_question_literal_question_literal_case() {
    assert_lowers_to_ts_and_js(r#"fn get_literal() ?int {
    May.val(42)
}

fn main() {
    let val = get_literal()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/022_question_literal/question_literal.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/023_question_negation/question_negation.case.ad` (`legacy.a2r.09_option_result.023_question_negation`)
#[test]
fn p1297_a2ts_c_023_question_negation_question_negation_case() {
    assert_lowers_to_ts_and_js(r#"fn negate_value() ?int {
    let x = 10
    let neg = -x
    May.val(neg)
}

fn main() {
    let result = negate_value()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/023_question_negation/question_negation.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/024_question_zero/question_zero.case.ad` (`legacy.a2r.09_option_result.024_question_zero`)
#[test]
fn p1297_a2ts_c_024_question_zero_question_zero_case() {
    assert_lowers_to_ts_and_js(r#"fn get_zero() ?int {
    May.val(0)
}

fn main() {
    let zero = get_zero()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/024_question_zero/question_zero.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/025_question_negative/question_negative.case.ad` (`legacy.a2r.09_option_result.025_question_negative`)
#[test]
fn p1297_a2ts_c_025_question_negative_question_negative_case() {
    assert_lowers_to_ts_and_js(r#"fn get_negative() ?int {
    May.val(-100)
}

fn main() {
    let neg = get_negative()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/025_question_negative/question_negative.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/027_list_methods/list_methods.case.ad` (`legacy.a2r.09_option_result.027_list_methods`)
#[test]
fn p1297_a2ts_c_027_list_methods_list_methods_case() {
    assert_lowers_to_ts_and_js(r#"fn main() {
    let list = List.new()

    // Test basic methods
    let len = list.len()
    let is_empty = list.is_empty()

    // Test modification methods
    list.push(10)
    list.push(20)
    list.push(30)

    let new_len = list.len()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/027_list_methods/list_methods.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/028_list_may/list_may.case.ad` (`legacy.a2r.09_option_result.028_list_may`)
#[test]
fn p1297_a2ts_c_028_list_may_list_may_case() {
    assert_lowers_to_ts_and_js(r#"fn main() {
    let list = List.new()
    list.push(1)
    list.push(2)
    list.push(3)

    // Test index access with May type
    let first = list[0]
    let second = list[1]
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/028_list_may/list_may.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/033_result_is_match/result_is_match.case.ad` (`legacy.a2r.09_option_result.033_result_is_match`)
#[test]
fn p1297_a2ts_c_033_result_is_match_result_is_match_case() {
    assert_lowers_to_ts_and_js(r#"// Plan 204 Phase 3: is result { Ok/Err } pattern match test

fn process(res !int) int {
    is res {
        Ok(v) -> v
        Err(e) -> -1
    }
}

fn main() {
    let r1 = Ok(42)
    let r2 = Err("bad value")
    let a = process(r1)
    let b = process(r2)
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/033_result_is_match/result_is_match.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/034_result_bang_type/result_bang_type.case.ad` (`legacy.a2r.09_option_result.034_result_bang_type`)
#[test]
fn p1297_a2ts_c_034_result_bang_type_result_bang_type_case() {
    assert_lowers_to_ts_and_js(r#"// Plan 204 Phase 3: !T return type with full Result usage

fn safe_divide(a int, b int) !int {
    if b == 0 {
        return Err("division by zero")
    }
    Ok(a / b)
}

fn chain(a int) !int {
    let x = safe_divide(a, 2).?
    Ok(x + 1)
}

fn main() {
    let r1 = safe_divide(10, 2)
    let r2 = chain(10)
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/034_result_bang_type/result_bang_type.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/10_collections/005_method_chain/method_chain.case.ad` (`legacy.a2r.10_collections.005_method_chain`)
#[test]
fn p1297_a2ts_c_005_method_chain_method_chain_case() {
    assert_lowers_to_ts_and_js(r#"// Plan 159: Method chain transpilation test

fn main() {
    let s = "hello world"
    let upper = s.to_upper()
    let trimmed = "  hello  ".trim()
    let parts = "a,b,c".split(",")
    let x = 42
}
"#, r#"crates/auto-lang/test/a2r/10_collections/005_method_chain/method_chain.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/19_ownership/008_indirect_self/indirect_self.case.ad` (`legacy.a2r.19_ownership.008_indirect_self`)
#[test]
fn p1297_a2ts_c_008_indirect_self_indirect_self_case() {
    assert_lowers_to_ts_and_js(r#"// Plan 310 Phase 4: indirect self-reference via List is legal.
// type Tree { children List<Tree> } compiles fine (Vec<Tree> is finite size),
// but gets a W0008 warning about potential reference cycles.
type Tree {
    value int
    children List<Tree>
}

fn main() {
    let t = Tree(1, [])
}
"#, r#"crates/auto-lang/test/a2r/19_ownership/008_indirect_self/indirect_self.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/02_types/007_bool/bool.case.ad` (`legacy.02_types.007_bool`)
#[test]
fn p1297_a2ts_c_007_bool_bool_case() {
    assert_lowers_to_ts_and_js(r#"fn test_bool_return() bool {
    1 == 1
}

fn main() {
    let result = test_bool_return()
}
"#, r#"crates/auto-lang/test/a2c/02_types/007_bool/bool.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/03_control_flow/005_mut_counter/mut_counter.case.ad` (`legacy.03_control_flow.005_mut_counter`)
#[test]
fn p1297_a2ts_c_005_mut_counter_mut_counter_case() {
    assert_lowers_to_ts_and_js(r#"fn main() int {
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
fn p1297_a2ts_c_006_mut_accumulator_mut_accumulator_case() {
    assert_lowers_to_ts_and_js(r#"fn main() int {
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
fn p1297_a2ts_c_008_mut_multiple_mut_multiple_case() {
    assert_lowers_to_ts_and_js(r#"fn main() int {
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

/// Legacy source: `crates/auto-lang/test/a2c/08_generics/002_generic_field/generic_field.case.ad` (`legacy.08_generics.002_generic_field`)
#[test]
fn p1297_a2ts_c_002_generic_field_generic_field_case() {
    assert_lowers_to_ts_and_js(r#"// Test generic type fields in structs (Plan 059 Phase 1)
// Simplified test: just checks that generic type in field declaration works

type Box<T> {
    value T
}

type Container {
    data Box<int>
}

fn main() {
    let x = 42
}
"#, r#"crates/auto-lang/test/a2c/08_generics/002_generic_field/generic_field.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/08_generics/005_generic_specs/generic_specs.case.ad` (`legacy.08_generics.005_generic_specs`)
#[test]
fn p1297_a2ts_c_005_generic_specs_generic_specs_case() {
    assert_lowers_to_ts_and_js(r#"// Test generic spec declaration - Plan 057
spec Storage<T> {
    fn get() T
}

fn main() {
    let x = 42
}
"#, r#"crates/auto-lang/test/a2c/08_generics/005_generic_specs/generic_specs.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/09_option_result/003_closure/closure.case.ad` (`legacy.09_option_result.003_closure`)
#[test]
fn p1297_a2ts_c_003_closure_closure_case() {
    assert_lowers_to_ts_and_js(r#"fn main() {
    let add = (a int, b int) => a + b
    let result = add(5, 3)
}
"#, r#"crates/auto-lang/test/a2c/09_option_result/003_closure/closure.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/21_storage/003_plan055_auto_storage/plan055_auto_storage.case.ad` (`legacy.21_storage.003_plan055_auto_storage`)
#[test]
fn p1297_a2ts_c_003_plan055_auto_storage_plan055_auto_storage_case() {
    assert_lowers_to_ts_and_js(r#"fn main() {
    let list = List.new();
    list.push(1);
    list.push(2);
}
"#, r#"crates/auto-lang/test/a2c/21_storage/003_plan055_auto_storage/plan055_auto_storage.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/22_iterators/001_iter_specs/iter_specs.case.ad` (`legacy.22_iterators.001_iter_specs`)
#[test]
fn p1297_a2ts_c_001_iter_specs_iter_specs_case() {
    assert_lowers_to_ts_and_js(r#"// Test iterator spec declarations - Plan 051 Phase 1

spec Iter<T> {
    fn next() May<T>
}

spec Iterable<T> {
    fn iter() Iter<T>
}

fn main() {
    let x = 42
}
"#, r#"crates/auto-lang/test/a2c/22_iterators/001_iter_specs/iter_specs.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2c/22_iterators/002_map_adapter/map_adapter.case.ad` (`legacy.22_iterators.002_map_adapter`)
#[test]
fn p1297_a2ts_c_002_map_adapter_map_adapter_case() {
    assert_lowers_to_ts_and_js(r#"// Test Map adapter - Plan 051 Phase 2
// Test that generic type fields work in adapter types

type MapIter<I, T, U> {
    iter I  // Generic type field
}

fn main() {
    let x = 42
}
"#, r#"crates/auto-lang/test/a2c/22_iterators/002_map_adapter/map_adapter.case.ad"#);
}
