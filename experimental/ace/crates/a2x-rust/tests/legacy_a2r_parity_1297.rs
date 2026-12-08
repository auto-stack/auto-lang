//! PLAN-1297 Phase 2: Legacy `test/a2r/` cases lowered through ACE's
//! `ace-a2x-rust` (`compile_language_source` -> `SemanticView` ->
//! `lower_language_program`), with zero legacy `trans::rust` imports.

use ace_a2x_core::SemanticView;
use ace_core::source::compile_language_source;

fn assert_lowers_to_rust(src: &str, rel: &str) {
    let wrapped;
    let run_src = if src.contains("fn main") { src } else { wrapped = format!("fn main() {{\n{src}\n}}"); wrapped.as_str() };
    let compiled = compile_language_source(run_src, "legacy_a2r.at", &["ac.source.language.av/v1".to_string()])
        .unwrap_or_else(|ds| panic!("{rel}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).unwrap_or_else(|e| panic!("{rel}: view failed: {e:?}"));
    let prog = ace_a2x_rust::lower_language_program(&view, "main")
        .unwrap_or_else(|e| panic!("{rel}: lower failed: {e:?}"));
    assert!(!prog.functions.is_empty(), "{rel}: expected lowered Rust functions");
}

/// Legacy source: `crates/auto-lang/test/a2r/01_basics/001_hello/hello.case.ad` (`legacy.a2r.01_basics.001_hello`)
#[test]
fn p1297_a2r_c_001_hello_hello_case() {
    assert_lowers_to_rust(r#"print("hello, world!")
"#, r#"crates/auto-lang/test/a2r/01_basics/001_hello/hello.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/01_basics/004_doc_comments/doc_comments.case.ad` (`legacy.a2r.01_basics.004_doc_comments`)
#[test]
fn p1297_a2r_c_004_doc_comments_doc_comments_case() {
    assert_lowers_to_rust(r#"/// This is a test function
/// With multiple lines
fn test_func(x int) int {
    x + 1
}

fn main() {
    let result = test_func(5)
    print(result)
}
"#, r#"crates/auto-lang/test/a2r/01_basics/004_doc_comments/doc_comments.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/02_types/001_struct/struct.case.ad` (`legacy.a2r.02_types.001_struct`)
#[test]
fn p1297_a2r_c_001_struct_struct_case() {
    assert_lowers_to_rust(r#"type Point {
    x int
    y int
}

type Circle {
    radius float
    border uint
    center Point
}

fn main() {
    var p = Point(1, 2)
    p.x = 3
    print(`P: ${p.x}, ${p.y}`)

    let circle = Circle(5.0, 1, Point(50, 50))
    print(`C: ${circle.center.x}, ${circle.center.y}, ${circle.radius}`)
}
"#, r#"crates/auto-lang/test/a2r/02_types/001_struct/struct.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/02_types/002_enum/enum.case.ad` (`legacy.a2r.02_types.002_enum`)
#[test]
fn p1297_a2r_c_002_enum_enum_case() {
    assert_lowers_to_rust(r#"enum Color {
    RED = 1
    GREEN = 2
    BLUE = 3
}

fn main() {
    let color Color = Color.BLUE;
    print(`The color is ${color}`)
}


"#, r#"crates/auto-lang/test/a2r/02_types/002_enum/enum.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/001_if_basic/if_basic.case.ad` (`legacy.a2r.03_control_flow.001_if_basic`)
#[test]
fn p1297_a2r_c_001_if_basic_if_basic_case() {
    assert_lowers_to_rust(r#"fn main() {
    let x = 2

    if x > 1 {
        print("Great!")
    } else {
        print("Small!")
    }
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/001_if_basic/if_basic.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/002_if_nested/if_nested.case.ad` (`legacy.a2r.03_control_flow.002_if_nested`)
#[test]
fn p1297_a2r_c_002_if_nested_if_nested_case() {
    assert_lowers_to_rust(r#"fn main() {
    let x = 10
    if x > 5 {
        if x > 8 {
            print("large")
        } else {
            print("medium")
        }
    } else {
        print("small")
    }
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/002_if_nested/if_nested.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/003_if_multistmt/if_multistmt.case.ad` (`legacy.a2r.03_control_flow.003_if_multistmt`)
#[test]
fn p1297_a2r_c_003_if_multistmt_if_multistmt_case() {
    assert_lowers_to_rust(r#"fn main() {
    var x = 0
    loop {
        x = x + 1
        if x >= 3 {
            print(x)
            break
        }
    }
    print("done")
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/003_if_multistmt/if_multistmt.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/004_if_return/if_return.case.ad` (`legacy.a2r.03_control_flow.004_if_return`)
#[test]
fn p1297_a2r_c_004_if_return_if_return_case() {
    assert_lowers_to_rust(r#"fn abs(x int) int {
    if x < 0 {
        return -x
    }
    return x
}

fn main() {
    print(abs(-5))
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/004_if_return/if_return.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/005_for_range/for_range.case.ad` (`legacy.a2r.03_control_flow.005_for_range`)
#[test]
fn p1297_a2r_c_005_for_range_for_range_case() {
    assert_lowers_to_rust(r#"fn main() {
    for j in 0..10 {
        print(j)
    }

    let arr = [1, 2, 3]
    for n in arr {
        print(n)
    }
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/005_for_range/for_range.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/006_for_conditions/for_conditions.case.ad` (`legacy.a2r.03_control_flow.006_for_conditions`)
#[test]
fn p1297_a2r_c_006_for_conditions_for_conditions_case() {
    assert_lowers_to_rust(r#"// Test for loops with conditions

fn main() {
    var i = 0
    var max = 5

    for i < max {
        print(i)
        i = i + 1
    }
    
    print("done!")
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/006_for_conditions/for_conditions.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/007_while_loop/while_loop.case.ad` (`legacy.a2r.03_control_flow.007_while_loop`)
#[test]
fn p1297_a2r_c_007_while_loop_while_loop_case() {
    assert_lowers_to_rust(r#"fn main() {
    var count = 0
    loop {
        if count >= 10 {
            break
        }
        print(count)
        count = count + 1
    }
    print("done")
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/007_while_loop/while_loop.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/008_is_match/is_match.case.ad` (`legacy.a2r.03_control_flow.008_is_match`)
#[test]
fn p1297_a2r_c_008_is_match_is_match_case() {
    assert_lowers_to_rust(r#"fn main() {
    let x = 10

    is x {
        0 -> print("X is ZERO")
        1 -> print("X is ONE")
        else -> print("X is Large")
    }
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/008_is_match/is_match.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/03_control_flow/009_is_multi_stmt/is_multi_stmt.case.ad` (`legacy.a2r.03_control_flow.009_is_multi_stmt`)
#[test]
fn p1297_a2r_c_009_is_multi_stmt_is_multi_stmt_case() {
    assert_lowers_to_rust(r#"// Plan 159 Phase 6B-1: is statement with multi-statement match arms

fn main() {
    let x = 10

    is x {
        0 -> print("zero")
        1 -> {
            let msg = "one"
            print(msg)
        }
        else -> print("other")
    }
}
"#, r#"crates/auto-lang/test/a2r/03_control_flow/009_is_multi_stmt/is_multi_stmt.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/04_strings/001_fstring/fstring.case.ad` (`legacy.a2r.04_strings.001_fstring`)
#[test]
fn p1297_a2r_c_001_fstring_fstring_case() {
    assert_lowers_to_rust(r#"fn main() {
    let name = "AutoLang"
    let age = 1

    // Simple interpolation
    let greeting = f"Hello, $name"
    print(greeting)

    // Multiple variables
    let info = f"Name: $name, Age: $age"
    print(info)

    // With expressions
    let x = 10
    let y = 20
    let result = f"Result: ${x + y}"
    print(result)

    // Mixed literals and variables
    let msg = f"The value is $x and ${y * 2}"
    print(msg)

    // Direct print with f-string
    print(f"Direct: $name is $age years old")

    // Complex expression in f-string
    let a = 5
    let b = 3
    print(f"Sum: ${a + b}, Product: ${a * b}")
}
"#, r#"crates/auto-lang/test/a2r/04_strings/001_fstring/fstring.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/04_strings/002_fstring_edge/fstring_edge.case.ad` (`legacy.a2r.04_strings.002_fstring_edge`)
#[test]
fn p1297_a2r_c_002_fstring_edge_fstring_edge_case() {
    assert_lowers_to_rust(r#"fn main() {
    // Simple f-string
    let x = 42
    let simple = f"Value: $x"
    print(simple)

    // F-string with expression
    let a = 5
    let b = 10
    let expr = f"Sum: ${a + b}"
    print(expr)

    // Direct print with f-string
    let name = "World"
    print(f"Hello $name")
}
"#, r#"crates/auto-lang/test/a2r/04_strings/002_fstring_edge/fstring_edge.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/05_expressions/005_ref_expr/ref_expr.case.ad` (`legacy.a2r.05_expressions.005_ref_expr`)
#[test]
fn p1297_a2r_c_005_ref_expr_ref_expr_case() {
    assert_lowers_to_rust(r#"fn main() {
    let x = 42
    print(x)
}
"#, r#"crates/auto-lang/test/a2r/05_expressions/005_ref_expr/ref_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/06_pattern_matching/001_enum_pattern/enum_pattern.case.ad` (`legacy.a2r.06_pattern_matching.001_enum_pattern`)
#[test]
fn p1297_a2r_c_001_enum_pattern_enum_pattern_case() {
    assert_lowers_to_rust(r#"fn main() {
    let x = 10
    let y = 20

    is x {
        10 -> print("X is 10")
        20 -> print("X is 20")
        else -> print("X is something else")
    }

    is y {
        5 -> print("Y is 5")
        10 -> print("Y is 10")
        15 -> print("Y is 15")
        else -> print("Y is unknown")
    }
}
"#, r#"crates/auto-lang/test/a2r/06_pattern_matching/001_enum_pattern/enum_pattern.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/06_pattern_matching/003_empty_variant_match/empty_variant_match.case.ad` (`legacy.a2r.06_pattern_matching.003_empty_variant_match`)
#[test]
fn p1297_a2r_c_003_empty_variant_match_empty_variant_match_case() {
    assert_lowers_to_rust(r#"// Test: empty variant enum pattern matching in is statement

enum Coin {
    Penny
    Nickel
    Dime
    Quarter
}

fn main() {
    let c = Coin.Penny
    is c {
        Coin.Penny -> print("Penny!")
        Coin.Nickel -> print("Nickel!")
        else -> print("Other")
    }
}
"#, r#"crates/auto-lang/test/a2r/06_pattern_matching/003_empty_variant_match/empty_variant_match.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/06_pattern_matching/008_hetero_enum_multistmt/hetero_enum_multistmt.case.ad` (`legacy.a2r.06_pattern_matching.008_hetero_enum_multistmt`)
#[test]
fn p1297_a2r_c_008_hetero_enum_multistmt_hetero_enum_multistmt_case() {
    assert_lowers_to_rust(r#"enum Message {
    Quit
    Move int
    Write str
}

fn handle(msg Message) int {
    is msg {
        Message.Quit -> 0
        Message.Move(dist) -> {
            print("Moving:")
            print(dist)
            return dist
        }
        Message.Write(text) -> {
            print(text)
            return text.len()
        }
    }
}

fn main() {
    let m1 = Message.Move(10)
    let r1 = handle(m1)
    print(r1)

    let m2 = Message.Write("hello")
    let r2 = handle(m2)
    print(r2)
}
"#, r#"crates/auto-lang/test/a2r/06_pattern_matching/008_hetero_enum_multistmt/hetero_enum_multistmt.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/07_ownership/004_borrow_conflicts/borrow_conflicts.case.ad` (`legacy.a2r.07_ownership.004_borrow_conflicts`)
#[test]
fn p1297_a2r_c_004_borrow_conflicts_borrow_conflicts_case() {
    assert_lowers_to_rust(r#"// Test borrow conflicts - multiple borrows of the same value
fn main() {
    let s = "hello"

    // Multiple view borrows - should be OK
    let v1 = s.view
    let v2 = s.view

    // Note: In the evaluator, borrow checking would catch conflicts
    // but for C transpilation, these just become regular assignments
    print(v1)
    print(v2)
}
"#, r#"crates/auto-lang/test/a2r/07_ownership/004_borrow_conflicts/borrow_conflicts.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/08_generics/001_type_alias/type_alias.case.ad` (`legacy.a2r.08_generics.001_type_alias`)
#[test]
fn p1297_a2r_c_001_type_alias_type_alias_case() {
    assert_lowers_to_rust(r#"type List<T> = List<T, Heap>;

fn main() {
    let list = List.new();
    list.push(1);
    list.push(2);
}
"#, r#"crates/auto-lang/test/a2r/08_generics/001_type_alias/type_alias.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/08_generics/003_generic_field/generic_field.case.ad` (`legacy.a2r.08_generics.003_generic_field`)
#[test]
fn p1297_a2r_c_003_generic_field_generic_field_case() {
    assert_lowers_to_rust(r#"// Test generic type fields in structs (Plan 059 Phase 1)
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

/// Legacy source: `crates/auto-lang/test/a2r/08_generics/006_map_type/map_type.case.ad` (`legacy.a2r.08_generics.006_map_type`)
#[test]
fn p1297_a2r_c_006_map_type_map_type_case() {
    assert_lowers_to_rust(r#"// Test Map<K, V> type transpilation (Plan 160)

type Config {
    env Map<str, str>
    ports List<int>
}

fn main() {
    let headers Map<str, str> = { "Authorization": "Bearer xxx", "Content-Type": "application/json" }
    let counts Map<str, int> = { "hello": 3, "world": 5 }
    let x = 42
}
"#, r#"crates/auto-lang/test/a2r/08_generics/006_map_type/map_type.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/001_option/option.case.ad` (`legacy.a2r.09_option_result.001_option`)
#[test]
fn p1297_a2r_c_001_option_option_case() {
    assert_lowers_to_rust(r#"// Plan 120: Option type test

fn main() {
    // Simple test with existing syntax
    let x = 10

    is x {
        0 -> print("X is ZERO")
        else -> print("X is Large")
    }
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/001_option/option.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/002_option_construct/option_construct.case.ad` (`legacy.a2r.09_option_result.002_option_construct`)
#[test]
fn p1297_a2r_c_002_option_construct_option_construct_case() {
    assert_lowers_to_rust(r#"// Plan 159: Option/Result constructor transpilation test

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
fn p1297_a2r_c_020_question_arithmetic_question_arithmetic_case() {
    assert_lowers_to_rust(r#"fn add_values() ?int {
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
fn p1297_a2r_c_021_question_comparison_question_comparison_case() {
    assert_lowers_to_rust(r#"fn check_value() ?bool {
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
fn p1297_a2r_c_022_question_literal_question_literal_case() {
    assert_lowers_to_rust(r#"fn get_literal() ?int {
    May.val(42)
}

fn main() {
    let val = get_literal()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/022_question_literal/question_literal.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/023_question_negation/question_negation.case.ad` (`legacy.a2r.09_option_result.023_question_negation`)
#[test]
fn p1297_a2r_c_023_question_negation_question_negation_case() {
    assert_lowers_to_rust(r#"fn negate_value() ?int {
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
fn p1297_a2r_c_024_question_zero_question_zero_case() {
    assert_lowers_to_rust(r#"fn get_zero() ?int {
    May.val(0)
}

fn main() {
    let zero = get_zero()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/024_question_zero/question_zero.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/025_question_negative/question_negative.case.ad` (`legacy.a2r.09_option_result.025_question_negative`)
#[test]
fn p1297_a2r_c_025_question_negative_question_negative_case() {
    assert_lowers_to_rust(r#"fn get_negative() ?int {
    May.val(-100)
}

fn main() {
    let neg = get_negative()
}
"#, r#"crates/auto-lang/test/a2r/09_option_result/025_question_negative/question_negative.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/09_option_result/027_list_methods/list_methods.case.ad` (`legacy.a2r.09_option_result.027_list_methods`)
#[test]
fn p1297_a2r_c_027_list_methods_list_methods_case() {
    assert_lowers_to_rust(r#"fn main() {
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
fn p1297_a2r_c_028_list_may_list_may_case() {
    assert_lowers_to_rust(r#"fn main() {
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
fn p1297_a2r_c_033_result_is_match_result_is_match_case() {
    assert_lowers_to_rust(r#"// Plan 204 Phase 3: is result { Ok/Err } pattern match test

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
fn p1297_a2r_c_034_result_bang_type_result_bang_type_case() {
    assert_lowers_to_rust(r#"// Plan 204 Phase 3: !T return type with full Result usage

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

/// Legacy source: `crates/auto-lang/test/a2r/10_collections/001_array/array.case.ad` (`legacy.a2r.10_collections.001_array`)
#[test]
fn p1297_a2r_c_001_array_array_case() {
    assert_lowers_to_rust(r#"fn main() {
    let array = [1, 2, 3, 4, 5]
    print(array[1])

    let a = array[0]
    print(a)
}
"#, r#"crates/auto-lang/test/a2r/10_collections/001_array/array.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/10_collections/003_map_func/map_func.case.ad` (`legacy.a2r.10_collections.003_map_func`)
#[test]
fn p1297_a2r_c_003_map_func_map_func_case() {
    assert_lowers_to_rust(r#"// Test Map<K, V> in function parameters and return types (Plan 160)

fn get_headers() Map<str, str> {
    let h Map<str, str> = { "Accept": "application/json" }
    return h
}

fn process(data Map<str, int>) int {
    return 0
}

fn main() {
    let m Map<str, int> = { "count": 10, "total": 100 }
    let result = process(m)
}
"#, r#"crates/auto-lang/test/a2r/10_collections/003_map_func/map_func.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/10_collections/005_method_chain/method_chain.case.ad` (`legacy.a2r.10_collections.005_method_chain`)
#[test]
fn p1297_a2r_c_005_method_chain_method_chain_case() {
    assert_lowers_to_rust(r#"// Plan 159: Method chain transpilation test

fn main() {
    let s = "hello world"
    let upper = s.to_upper()
    let trimmed = "  hello  ".trim()
    let parts = "a,b,c".split(",")
    let x = 42
}
"#, r#"crates/auto-lang/test/a2r/10_collections/005_method_chain/method_chain.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/11_methods/003_closure/closure.case.ad` (`legacy.a2r.11_methods.003_closure`)
#[test]
fn p1297_a2r_c_003_closure_closure_case() {
    assert_lowers_to_rust(r#"fn main() {
    let add = (a int, b int) => a + b
    let result = add(5, 3)
    print(result)
}
"#, r#"crates/auto-lang/test/a2r/11_methods/003_closure/closure.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/11_methods/004_static_fn/static_fn.case.ad` (`legacy.a2r.11_methods.004_static_fn`)
#[test]
fn p1297_a2r_c_004_static_fn_static_fn_case() {
    assert_lowers_to_rust(r#"// Plan 163 Step 1: static fn support

type Foo {
    value int

    static fn new(v int) Foo {
        return Foo(v)
    }

    fn get_value() int {
        return .value
    }
}

fn main() {
    let f = Foo.new(42)
    print(f.get_value())
}
"#, r#"crates/auto-lang/test/a2r/11_methods/004_static_fn/static_fn.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/11_methods/005_func_literal_return/func_literal_return.case.ad` (`legacy.a2r.11_methods.005_func_literal_return`)
#[test]
fn p1297_a2r_c_005_func_literal_return_func_literal_return_case() {
    assert_lowers_to_rust(r#"fn five() int {
    5
}

fn main() {
    print(five())
}
"#, r#"crates/auto-lang/test/a2r/11_methods/005_func_literal_return/func_literal_return.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/12_specs/004_default_body/default_body.case.ad` (`legacy.a2r.12_specs.004_default_body`)
#[test]
fn p1297_a2r_c_004_default_body_default_body_case() {
    assert_lowers_to_rust(r#"// Test spec with a value-returning default method body (Plan 359 DIV-TRAIT-A2R-1).
//
// Before the fix, a2r wrapped the default body as `{ expr; }` -> unit, so a
// default method declared `fn f() int { return 42 }` produced a trait method
// `fn f(&self) -> i32 { { 42; } }` and failed E0308 ("expected i32, found ()").
// After the fix, the body keeps its tail expression and returns i32 correctly.
//
// The default body here deliberately uses only a literal return (no field or
// method access) to isolate DIV-TRAIT-A2R-1. Spec method bodies that access
// fields or call sibling methods hit a separate, deeper a2r gap (the body's
// `self.` prefix is not emitted) — see DIV-TRAIT-A2R-3 in known-divergences.md.

spec Answer {
    fn base() int
    // value-returning default method
    fn doubled() int {
        return 42
    }
}

type Fixed as Answer {
    fn base() int { return 7 }
    // re-declaration (VM-2 workaround); the Rust side would inherit the default.
    fn doubled() int { return 42 }
}

pub fn main() {
    var a = Fixed()
    print(a.doubled())
}
"#, r#"crates/auto-lang/test/a2r/12_specs/004_default_body/default_body.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/12_specs/005_generic_impl/generic_impl.case.ad` (`legacy.a2r.12_specs.005_generic_impl`)
#[test]
fn p1297_a2r_c_005_generic_impl_generic_impl_case() {
    assert_lowers_to_rust(r#"// Test generic spec implementation with concrete type arguments
// (Plan 359 DIV-TRAIT-A2R-2).
//
// Before the fix, `type ScoreCmp as Comparable<int>` transpiled to
// `impl Comparable for ScoreCmp` (dropping `<i32>`), failing E0107
// ("missing generics for trait Comparable"). After the fix, a2r threads
// the concrete type args from `type_decl.spec_impls` into the impl,
// producing `impl Comparable<i32> for ScoreCmp`.
//
// Field/method access inside the spec method body uses Auto's leading-dot
// self convention (`.score`), which a2r translates to `self.score`. (Earlier
// drafts used bare `score`, which is not valid Auto for self-field access and
// surfaced a non-bug — that's why there's no DIV-TRAIT-A2R-3.)

spec Comparable<T> {
    fn compare(other T) int
}

type ScoreCmp as Comparable<int> {
    score int
    fn compare(other int) int {
        return .score - other
    }
}

pub fn main() {
    var a = ScoreCmp(10)
    print(a.compare(5))
}
"#, r#"crates/auto-lang/test/a2r/12_specs/005_generic_impl/generic_impl.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/12_specs/011_associated_types/associated_types.case.ad` (`legacy.a2r.12_specs.011_associated_types`)
#[test]
fn p1297_a2r_c_011_associated_types_associated_types_case() {
    assert_lowers_to_rust(r#"// Test spec associated types (Plan 417-E2, DIV-TRAIT-LANG-1).
//
// `spec Container { type Item; fn get(i int) Item }` — the spec declares an
// associated type; the implementer binds it at the impl clause with named
// syntax `as Container<Item=int>`. a2r emits the trait with `type Item;` and
// `Self::Item` in method signatures, and the impl block with `type Item = i32;`.

spec Container {
    type Item
    fn get(i int) Item
    fn first() Item
}

type IntBox as Container<Item=int> {
    data List<int>

    fn get(i int) int {
        return self.data[i]
    }

    // Plan 417-E2 followup (F1): the implementer may keep the assoc name in
    // its own signature and body — both render as the binding in Rust.
    fn first() Item {
        var x Item = self.data[0]
        return x
    }
}

pub fn main() {
    var b = IntBox { data: [7, 8, 9] }
    print(b.get(1))
    print(b.first())
}
"#, r#"crates/auto-lang/test/a2r/12_specs/011_associated_types/associated_types.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/12_specs/013_generic_spec_typed_impl/generic_spec_typed_impl.case.ad` (`legacy.a2r.12_specs.013_generic_spec_typed_impl`)
#[test]
fn p1297_a2r_c_013_generic_spec_typed_impl_generic_spec_typed_impl_case() {
    assert_lowers_to_rust(r#"// Plan 417-followup (DIV-TRAIT-A2R-2 checker/VM side): a generic spec whose
// method signature references the spec's own type param in BOTH the param and
// the return position (`fn compare(other T) T`), implemented with a concrete
// type argument (`as Comparable<int>`).
//
// The a2r impl emission was already fixed (005_generic_impl); this case locks
// the two remaining halves: the trait declaration's `-> T` must render bare
// (never `impl T`), and the VM trait checker must substitute the positional
// type args into the spec signature before comparing (`T` -> `int`) instead
// of rejecting the implementer.

spec Comparable<T> {
    fn compare(other T) T
}

type ScoreCmp as Comparable<int> {
    val int
    fn compare(other int) int {
        return self.val - other
    }
}

fn main() {
    var s ScoreCmp = ScoreCmp { val: 10 }
    print(s.compare(4))
}
"#, r#"crates/auto-lang/test/a2r/12_specs/013_generic_spec_typed_impl/generic_spec_typed_impl.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/14_modules/008_derive_attr/derive_attr.case.ad` (`legacy.a2r.14_modules.008_derive_attr`)
#[test]
fn p1297_a2r_c_008_derive_attr_derive_attr_case() {
    assert_lowers_to_rust(r#"// Plan 159 Phase 6B-2.3: derive attribute passthrough

#[derive(Debug, Clone)]
type Point {
    x int
    y int
}

fn main() {
    let p = Point(1, 2)
    print(p.x)
}
"#, r#"crates/auto-lang/test/a2r/14_modules/008_derive_attr/derive_attr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/16_interop/003_field_attrs/field_attrs.case.ad` (`legacy.a2r.16_interop.003_field_attrs`)
#[test]
fn p1297_a2r_c_003_field_attrs_field_attrs_case() {
    assert_lowers_to_rust(r#"// Plan 163 Step 5: per-field serde attributes

type Role {
    #[serde(rename = "role_id")]
    id int
    #[serde(rename = "role_name")]
    name str
}

fn main() {
    let r = Role(1, "admin")
    print(r.id)
}
"#, r#"crates/auto-lang/test/a2r/16_interop/003_field_attrs/field_attrs.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/16_interop/024_nested_async_await/nested_async_await.case.ad` (`legacy.a2r.16_interop.024_nested_async_await`)
#[test]
fn p1297_a2r_c_024_nested_async_await_nested_async_await_case() {
    assert_lowers_to_rust(r#"// Plan 394 Phase C: nested async fn .await inside ~{} (a2r structural golden).
// VM-only natives (delay_async/future_all) are not in a2r scope; this corpus
// pins composition of internal async fns → async move + .await.

fn work(n int) ~int {
    return n
}

fn main() {
    let f = ~{
        work(1).await + work(2).await
    }
    print(f.await)
}
"#, r#"crates/auto-lang/test/a2r/16_interop/024_nested_async_await/nested_async_await.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/19_ownership/003_return_escape/return_escape.case.ad` (`legacy.a2r.19_ownership.003_return_escape`)
#[test]
fn p1297_a2r_c_003_return_escape_return_escape_case() {
    assert_lowers_to_rust(r#"// Plan 310 Phase 2: returning a value escapes — the binding must not
// be lowered to a borrow even if it has a View use site.
fn helper() int {
    let n int = 42
    let m = n.view
    return n
}

fn main() {
    let r = helper()
    print(r)
}
"#, r#"crates/auto-lang/test/a2r/19_ownership/003_return_escape/return_escape.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/19_ownership/004_move_hint/move_hint.case.ad` (`legacy.a2r.19_ownership.004_move_hint`)
#[test]
fn p1297_a2r_c_004_move_hint_move_hint_case() {
    assert_lowers_to_rust(r#"// Plan 310 Phase 2: move hint is unconditional ownership transfer.
// x.move generates plain `x` (no borrow, no clone).
fn main() {
    let a int = 5
    let b = a.move
    print(b)
}
"#, r#"crates/auto-lang/test/a2r/19_ownership/004_move_hint/move_hint.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/19_ownership/008_indirect_self/indirect_self.case.ad` (`legacy.a2r.19_ownership.008_indirect_self`)
#[test]
fn p1297_a2r_c_008_indirect_self_indirect_self_case() {
    assert_lowers_to_rust(r#"// Plan 310 Phase 4: indirect self-reference via List is legal.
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

/// Legacy source: `crates/auto-lang/test/a2r/21_generators/001_simple_yield/simple_yield.case.ad` (`legacy.a2r.21_generators.001_simple_yield`)
#[test]
fn p1297_a2r_c_001_simple_yield_simple_yield_case() {
    assert_lowers_to_rust(r#"// Plan 321: Simple yield generator test
fn counter() ~Iter<int> {
    yield 1
    yield 2
    yield 3
}

pub fn main() {
    var sum = 0
    for n in counter() {
        sum = sum + n
    }
    print(sum)
}
"#, r#"crates/auto-lang/test/a2r/21_generators/001_simple_yield/simple_yield.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/001_start_hook/start_hook.case.ad` (`legacy.a2r.22_actors.001_start_hook`)
#[test]
fn p1297_a2r_c_001_start_hook_start_hook_case() {
    assert_lowers_to_rust(r#"task Greeter {
    fn start() ! {
        print("Greeter started")
    }
    on {
        1 -> {
            print("got msg")
        }
    }
}

fn main() {
    let h = Task.spawn("Greeter", 16)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/001_start_hook/start_hook.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/002_message_handler/message_handler.case.ad` (`legacy.a2r.22_actors.002_message_handler`)
#[test]
fn p1297_a2r_c_002_message_handler_message_handler_case() {
    assert_lowers_to_rust(r#"task Echo {
    fn start() ! {
    }
    on {
        1 -> {
            print("got one")
        }
        2 -> {
            print("got two")
        }
    }
}

fn main() {
    let h = Task.spawn("Echo", 16)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/002_message_handler/message_handler.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/003_multi_message/multi_message.case.ad` (`legacy.a2r.22_actors.003_multi_message`)
#[test]
fn p1297_a2r_c_003_multi_message_multi_message_case() {
    assert_lowers_to_rust(r#"task Echo {
    fn start() ! {
    }
    on {
        1 -> {
            print("got one")
        }
        2 -> {
            print("got two")
        }
    }
}

fn main() {
    let h = Task.spawn("Echo", 16)
    h.send(1)
    h.send(2)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/003_multi_message/multi_message.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/004_else_handler/else_handler.case.ad` (`legacy.a2r.22_actors.004_else_handler`)
#[test]
fn p1297_a2r_c_004_else_handler_else_handler_case() {
    assert_lowers_to_rust(r#"task Router {
    fn start() ! {
    }
    on {
        1 -> {
            print("matched one")
        }
        else -> {
            print("fell through")
        }
    }
}

fn main() {
    let h = Task.spawn("Router", 16)
    h.send(99)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/004_else_handler/else_handler.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/005_state_write/state_write.case.ad` (`legacy.a2r.22_actors.005_state_write`)
#[test]
fn p1297_a2r_c_005_state_write_state_write_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    fn start() ! {
    }
    on {
        1 -> {
            count = 42
            print("handler ran")
        }
    }
}

fn main() {
    let h = Task.spawn("Counter", 16)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/005_state_write/state_write.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/006_state_increment/state_increment.case.ad` (`legacy.a2r.22_actors.006_state_increment`)
#[test]
fn p1297_a2r_c_006_state_increment_state_increment_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    fn start() ! {
    }
    on {
        1 -> {
            count = count + 1
            if count == 2 {
                print("reached two")
            }
            if count == 3 {
                print("reached three")
            }
        }
    }
}

fn main() {
    let h = Task.spawn("Counter", 16)
    h.send(1)
    h.send(1)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/006_state_increment/state_increment.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/007_named_variants/named_variants.case.ad` (`legacy.a2r.22_actors.007_named_variants`)
#[test]
fn p1297_a2r_c_007_named_variants_named_variants_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    fn start() ! {
    }
    on {
        Add(val) -> {
            count = count + val
            if count == 8 {
                print("reached eight")
            }
        }
        Reset -> {
            count = 0
            print("reset")
        }
    }
}

fn main() {
    let h = Task.spawn("Counter", 16)
    h.send(Add(3))
    h.send(Add(5))
    h.send(Reset)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/007_named_variants/named_variants.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/008_string_pattern/string_pattern.case.ad` (`legacy.a2r.22_actors.008_string_pattern`)
#[test]
fn p1297_a2r_c_008_string_pattern_string_pattern_case() {
    assert_lowers_to_rust(r#"task Echo {
    fn start() ! {
    }
    on {
        "ping" -> {
            print("pong")
        }
        "bye" -> {
            print("farewell")
        }
        else -> {
            print("unknown")
        }
    }
}

fn main() {
    let h = Task.spawn("Echo", 16)
    h.send("ping")
    h.send("bye")
    h.send("what")
}
"#, r#"crates/auto-lang/test/a2r/22_actors/008_string_pattern/string_pattern.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/009_stop_hook/stop_hook.case.ad` (`legacy.a2r.22_actors.009_stop_hook`)
#[test]
fn p1297_a2r_c_009_stop_hook_stop_hook_case() {
    assert_lowers_to_rust(r#"task Worker {
    fn start() ! {
        print("started")
    }
    fn stop() ! {
        print("stopped")
    }
    on {
        1 -> {
            print("got one")
        }
    }
}

fn main() {
    let h = Task.spawn("Worker", 16)
    h.send(1)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/009_stop_hook/stop_hook.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/010_handle_cross_fn/handle_cross_fn.case.ad` (`legacy.a2r.22_actors.010_handle_cross_fn`)
#[test]
fn p1297_a2r_c_010_handle_cross_fn_handle_cross_fn_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    fn start() ! {
    }
    on {
        1 -> {
            count = count + 1
            print("got one")
        }
    }
}

fn spawn_and_send() {
    let h = Task.spawn("Counter", 16)
    h.send(1)
    h.send(1)
}

fn main() {
    spawn_and_send()
}
"#, r#"crates/auto-lang/test/a2r/22_actors/010_handle_cross_fn/handle_cross_fn.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/011_handle_param/handle_param.case.ad` (`legacy.a2r.22_actors.011_handle_param`)
#[test]
fn p1297_a2r_c_011_handle_param_handle_param_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    fn start() ! {
    }
    on {
        1 -> {
            count = count + 1
            print("got one")
        }
    }
}

fn forward(h TaskRef<i64>) {
    h.send(1)
    h.send(1)
}

fn main() {
    let h = Task.spawn("Counter", 16)
    forward(h)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/011_handle_param/handle_param.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/012_external_enum_msg/external_enum_msg.case.ad` (`legacy.a2r.22_actors.012_external_enum_msg`)
#[test]
fn p1297_a2r_c_012_external_enum_msg_external_enum_msg_case() {
    assert_lowers_to_rust(r#"pub enum Event {
    A
    B(str)
}

task Sink {
    fn start() ! {
    }
    on {
        ev Event -> {
            is ev {
                Event.A -> {
                    print("got A")
                }
                Event.B(s) -> {
                    print("got B")
                    print(s)
                }
            }
        }
    }
}

fn main() {
    let h = Task.spawn("Sink", 16)
    h.send(Event.A)
    h.send(Event.B("hello"))
}
"#, r#"crates/auto-lang/test/a2r/22_actors/012_external_enum_msg/external_enum_msg.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/013_forward_event/forward_event.case.ad` (`legacy.a2r.22_actors.013_forward_event`)
#[test]
fn p1297_a2r_c_013_forward_event_forward_event_case() {
    assert_lowers_to_rust(r#"pub enum Event {
    A
    B(str)
}

fn handle(ev Event) {
    is ev {
        Event.A -> {
            print("got A")
        },
        Event.B(s) -> {
            print("got B")
            print(s)
        }
    }
}

task Sink {
    on {
        ev Event -> {
            handle(ev)
        }
    }
}

fn main() {
    let h = Task.spawn("Sink", 16)
    h.send(Event.A)
    h.send(Event.B("hello"))
}
"#, r#"crates/auto-lang/test/a2r/22_actors/013_forward_event/forward_event.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/016_actor_methods/actor_methods.case.ad` (`legacy.a2r.22_actors.016_actor_methods`)
#[test]
fn p1297_a2r_c_016_actor_methods_actor_methods_case() {
    assert_lowers_to_rust(r#"task Sink {
    on {
        1 -> {
            print("got one")
        }
        2 -> {
            print("got two")
        }
    }
}

pub type Worker {
    sink TaskRef<i64>
}

ext Worker {
    fn emit() {
        .sink.send(1)
    }
}

fn main() {
    let w = Worker(Task.spawn("Sink", 4))
    w.emit()
    let h = w.sink
    h.send(2)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/016_actor_methods/actor_methods.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/017_cross_task_variants/cross_task_variants.case.ad` (`legacy.a2r.22_actors.017_cross_task_variants`)
#[test]
fn p1297_a2r_c_017_cross_task_variants_cross_task_variants_case() {
    assert_lowers_to_rust(r#"task Counter {
    count = 0
    on {
        Add(val) -> {
            count = count + val
            if count == 3 {
                print("counter three")
            }
        }
    }
}

task Ledger {
    on {
        Add(val) -> {
            print("ledger add")
        }
    }
}

fn main() {
    let c = Task.spawn("Counter", 4)
    let l = Task.spawn("Ledger", 4)
    c.send(Add(1))
    c.send(Add(2))
    l.send(Add(9))
}
"#, r#"crates/auto-lang/test/a2r/22_actors/017_cross_task_variants/cross_task_variants.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/019_guards/guards.case.ad` (`legacy.a2r.22_actors.019_guards`)
#[test]
fn p1297_a2r_c_019_guards_guards_case() {
    assert_lowers_to_rust(r#"task Filter {
    on {
        Add(val) if val > 1 -> {
            print("big")
        }
        Add(val) -> {
            print("small")
        }
    }
}

fn main() {
    let h = Task.spawn("Filter", 4)
    h.send(Add(5))
    h.send(Add(0))
}
"#, r#"crates/auto-lang/test/a2r/22_actors/019_guards/guards.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/020_spawn_with_state/spawn_with_state.case.ad` (`legacy.a2r.22_actors.020_spawn_with_state`)
#[test]
fn p1297_a2r_c_020_spawn_with_state_spawn_with_state_case() {
    assert_lowers_to_rust(r#"// Plan 390 §5 Phase B (M1): Task.spawn with initialization parameters.
// `Task.spawn("Name", cap, v1, v2)` forwards v1/v2 as positional initializers
// for the task's state fields (declaration order), overriding the defaults.

task Counter {
    count = 0
    label = "default"
    on { n int -> {
        count = count + n
        print(f"{label}: {count}")
    } }
}

fn main() {
    // Spawn with init args: count=10, label="mycounter"
    let h = Task.spawn("Counter", 16, 10, "mycounter")
    h.send(5)
}
"#, r#"crates/auto-lang/test/a2r/22_actors/020_spawn_with_state/spawn_with_state.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/22_actors/021_handle_struct_field/handle_struct_field.case.ad` (`legacy.a2r.22_actors.021_handle_struct_field`)
#[test]
fn p1297_a2r_c_021_handle_struct_field_handle_struct_field_case() {
    assert_lowers_to_rust(r#"task Sink {
    fn start() ! {
    }
    on {
        1 -> {
            print("sink got one")
        }
    }
}

type Worker {
    handle TaskRef<i64>

    fn emit() {
        self.handle.send(1)
        self.handle.send(1)
    }
}

fn main() {
    let h = Task.spawn("Sink", 16)
    let w = Worker { handle: h }
    w.emit()
}
"#, r#"crates/auto-lang/test/a2r/22_actors/021_handle_struct_field/handle_struct_field.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/25_lifecycle/002_non_escaping_stays_plain/non_escaping_stays_plain.case.ad` (`legacy.a2r.25_lifecycle.002_non_escaping_stays_plain`)
#[test]
fn p1297_a2r_c_002_non_escaping_stays_plain_non_escaping_stays_plain_case() {
    assert_lowers_to_rust(r#"// Plan 419 §4.5: a local that never escapes (no capture, no return of a
// reference) stays a plain Rust value — no Rc/RefCell overhead.
fn main() {
    var total int = 0
    let items = List<int>.new([1, 2, 3])
    for i in items {
        total = total + i
    }
    print(total)
}
"#, r#"crates/auto-lang/test/a2r/25_lifecycle/002_non_escaping_stays_plain/non_escaping_stays_plain.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/25_lifecycle/005_write_capture_explicit_move/write_capture_explicit_move.case.ad` (`legacy.a2r.25_lifecycle.005_write_capture_explicit_move`)
#[test]
fn p1297_a2r_c_005_write_capture_explicit_move_write_capture_explicit_move_case() {
    assert_lowers_to_rust(r#"// PLAN-993 H-05: write-captured closure WITH the explicit `move` prefix.
// The write-capture clone block already forces move semantics (the closure
// owns its Rc clones); the explicit `move` must not emit a second keyword
// (`move move |..|` is a rustc syntax error — K06). Two calls observe ONE
// shared cell: f(20) -> 21, f(0) -> 21, total 42.
fn main() {
    var base int = 1
    var f = move (n int) => {
        base = base + n
        return base
    }
    print(f(20) + f(0))
}
"#, r#"crates/auto-lang/test/a2r/25_lifecycle/005_write_capture_explicit_move/write_capture_explicit_move.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/25_lifecycle/006_write_capture_no_move/write_capture_no_move.case.ad` (`legacy.a2r.25_lifecycle.006_write_capture_no_move`)
#[test]
fn p1297_a2r_c_006_write_capture_no_move_write_capture_no_move_case() {
    assert_lowers_to_rust(r#"// PLAN-993 H-05 control: write capture WITHOUT the explicit `move` keyword.
// Bytes must stay exactly the historical single-`move` form (clone block +
// one move); the self-referencing cell assignment `base = base + n` is
// hoisted (`let __a2r_wc = *base.borrow() + n; *base.borrow_mut() =
// __a2r_wc;`) — the direct one-statement form panics (BorrowMutError:
// the RHS Ref outlives the LHS borrow_mut). Shared cell across two calls:
// 21 + 21 = 42.
fn main() {
    var base int = 1
    var f = (n int) => {
        base = base + n
        return base
    }
    print(f(20) + f(0))
}
"#, r#"crates/auto-lang/test/a2r/25_lifecycle/006_write_capture_no_move/write_capture_no_move.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/25_lifecycle/007_multi_write_capture_move/multi_write_capture_move.case.ad` (`legacy.a2r.25_lifecycle.007_multi_write_capture_move`)
#[test]
fn p1297_a2r_c_007_multi_write_capture_move_multi_write_capture_move_case() {
    assert_lowers_to_rust(r#"// PLAN-993 H-05: MULTIPLE write captures + explicit move + cross-call
// shared state. Both cells are cloned into the closure once; every call
// mutates the SAME cells (a per-call clone would give 23+23=46).
// f(20): a=21, b=2+21=23; f(0): a=21, b=23+21=44; total 67.
fn main() {
    var a int = 1
    var b int = 2
    var f = move (n int) => {
        a = a + n
        b = b + a
        return b
    }
    print(f(20) + f(0))
}
"#, r#"crates/auto-lang/test/a2r/25_lifecycle/007_multi_write_capture_move/multi_write_capture_move.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/27_c_abi/001_export_basic/export_basic.case.ad` (`legacy.a2r.27_c_abi.001_export_basic`)
#[test]
fn p1297_a2r_c_001_export_basic_export_basic_case() {
    assert_lowers_to_rust(r#"// Plan 610 ⑤ (T-02): `#[export]` cdylib export face, MVP shape. The fn keeps
// Auto semantics (int = i64 inside the safe body); a2r emits a sibling
// wrapper module bridging the C ABI widths (int → i32 boundary casts, both
// directions). The exported symbol equals the fn name (no_mangle ignores the
// module path), and in-product callers keep calling the safe i64 body.
#[export]
fn add(a int, b int) int {
    return a + b
}

#[export(system)]
fn area(cols int, rows int) int {
    return cols * rows
}

fn main() {
    print(add(2, 3))
    print(area(4, 5))
}
"#, r#"crates/auto-lang/test/a2r/27_c_abi/001_export_basic/export_basic.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/001_int_add/input.case.ad` (`legacy.conf.001_int_add`)
#[test]
fn p1297_a2r_c_001_int_add_input_case() {
    assert_lowers_to_rust(r#"// Conformance 001: Integer addition
fn main() {
    print(1 + 2)
    print(10 + 20)
    print(0 + 0)
    print(-5 + 3)
}
"#, r#"crates/auto-lang/test/a2r/conformance/001_int_add/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/002_str_concat/input.case.ad` (`legacy.conf.002_str_concat`)
#[test]
fn p1297_a2r_c_002_str_concat_input_case() {
    assert_lowers_to_rust(r#"// Conformance 002: String concatenation
fn main() {
    print("hello" + " " + "world")
    print("a" + "b")
    print("" + "x")
}
"#, r#"crates/auto-lang/test/a2r/conformance/002_str_concat/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/003_if_else/input.case.ad` (`legacy.conf.003_if_else`)
#[test]
fn p1297_a2r_c_003_if_else_input_case() {
    assert_lowers_to_rust(r#"// Conformance 003: if/else
fn main() {
    let x = 10
    if x > 5 {
        print("big")
    } else {
        print("small")
    }
    if x < 5 {
        print("small")
    } else {
        print("big")
    }
    let y = 0
    if y == 0 {
        print("zero")
    } else if y == 1 {
        print("one")
    } else {
        print("other")
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/003_if_else/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/004_for_range/input.case.ad` (`legacy.conf.004_for_range`)
#[test]
fn p1297_a2r_c_004_for_range_input_case() {
    assert_lowers_to_rust(r#"// Conformance 004: for range loops
fn main() {
    for i in 0..3 {
        print(i)
    }
    for j in 0..=2 {
        print(j)
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/004_for_range/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/005_fstring/input.case.ad` (`legacy.conf.005_fstring`)
#[test]
fn p1297_a2r_c_005_fstring_input_case() {
    assert_lowers_to_rust(r#"// Conformance 005: f-string interpolation
fn main() {
    let name = "Auto"
    let x = 10
    print(f"hello $name")
    print(f"$x + 1 = ${x + 1}")
}
"#, r#"crates/auto-lang/test/a2r/conformance/005_fstring/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/006_struct_access/input.case.ad` (`legacy.conf.006_struct_access`)
#[test]
fn p1297_a2r_c_006_struct_access_input_case() {
    assert_lowers_to_rust(r#"// Conformance 006: struct field access
type Point {
    x int
    y int
}

fn main() {
    let p = Point(3, 4)
    print(p.x)
    print(p.y)
}
"#, r#"crates/auto-lang/test/a2r/conformance/006_struct_access/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/007_func_call/input.case.ad` (`legacy.conf.007_func_call`)
#[test]
fn p1297_a2r_c_007_func_call_input_case() {
    assert_lowers_to_rust(r#"// Conformance 007: function definition and call
fn add(a int, b int) int {
    return a + b
}

fn greet(name str) str {
    return f"hello $name"
}

fn main() {
    print(add(3, 4))
    print(greet("world"))
}
"#, r#"crates/auto-lang/test/a2r/conformance/007_func_call/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/008_arithmetic/input.case.ad` (`legacy.conf.008_arithmetic`)
#[test]
fn p1297_a2r_c_008_arithmetic_input_case() {
    assert_lowers_to_rust(r#"// Conformance 008: arithmetic operators
fn main() {
    print(7 + 3)
    print(7 - 3)
    print(7 * 3)
    print(7 / 3)
    print(7 % 3)
    print(-5 + 10)
}
"#, r#"crates/auto-lang/test/a2r/conformance/008_arithmetic/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/009_comparison/input.case.ad` (`legacy.conf.009_comparison`)
#[test]
fn p1297_a2r_c_009_comparison_input_case() {
    assert_lowers_to_rust(r#"// Conformance 009: comparison operators
fn main() {
    print(3 == 3)
    print(3 != 4)
    print(3 < 4)
    print(4 > 3)
    print(3 <= 3)
    print(4 >= 4)
}
"#, r#"crates/auto-lang/test/a2r/conformance/009_comparison/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/010_array_index/input.case.ad` (`legacy.conf.010_array_index`)
#[test]
fn p1297_a2r_c_010_array_index_input_case() {
    assert_lowers_to_rust(r#"// Conformance 010: array creation and indexing
fn main() {
    let arr = [10, 20, 30]
    print(arr[0])
    print(arr[1])
    print(arr[2])
    print(arr.len())
}
"#, r#"crates/auto-lang/test/a2r/conformance/010_array_index/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/011_int_div/input.case.ad` (`legacy.conf.011_int_div`)
#[test]
fn p1297_a2r_c_011_int_div_input_case() {
    assert_lowers_to_rust(r#"// Conformance 011: Integer division (truncation toward zero)
fn main() {
    print(7 / 2)
    print(-7 / 2)
    print(7 / -2)
    print(-7 / -2)
    print(0 / 5)
}
"#, r#"crates/auto-lang/test/a2r/conformance/011_int_div/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/012_int_mod/input.case.ad` (`legacy.conf.012_int_mod`)
#[test]
fn p1297_a2r_c_012_int_mod_input_case() {
    assert_lowers_to_rust(r#"// Conformance 012: Integer modulo
fn main() {
    print(7 % 3)
    print(-7 % 3)
    print(7 % -3)
    print(10 % 5)
    print(3 % 7)
}
"#, r#"crates/auto-lang/test/a2r/conformance/012_int_mod/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/014_float_arith/input.case.ad` (`legacy.conf.014_float_arith`)
#[test]
fn p1297_a2r_c_014_float_arith_input_case() {
    assert_lowers_to_rust(r#"// Conformance 014: Float arithmetic
fn main() {
    print(1.5 + 2.5)
    print(5.0 - 1.5)
    print(3.0 * 2.0)
    print(7.0 / 2.0)
}
"#, r#"crates/auto-lang/test/a2r/conformance/014_float_arith/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/015_nested_if/input.case.ad` (`legacy.conf.015_nested_if`)
#[test]
fn p1297_a2r_c_015_nested_if_input_case() {
    assert_lowers_to_rust(r#"// Conformance 015: Nested if/else
fn main() {
    let x = 15
    if x > 20 {
        print("big")
    } else if x > 10 {
        print("medium")
    } else if x > 5 {
        print("small")
    } else {
        print("tiny")
    }
    if x > 10 {
        if x > 20 {
            print("huge")
        } else {
            print("ok")
        }
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/015_nested_if/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/016_loop_break/input.case.ad` (`legacy.conf.016_loop_break`)
#[test]
fn p1297_a2r_c_016_loop_break_input_case() {
    assert_lowers_to_rust(r#"// Conformance 016: loop with break
fn main() {
    var i = 0
    loop {
        if i >= 3 {
            break
        }
        print(i)
        i += 1
    }
    print("done")
}
"#, r#"crates/auto-lang/test/a2r/conformance/016_loop_break/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/017_loop_continue/input.case.ad` (`legacy.conf.017_loop_continue`)
#[test]
fn p1297_a2r_c_017_loop_continue_input_case() {
    assert_lowers_to_rust(r#"// Conformance 017: loop with continue
fn main() {
    var i = 0
    for i < 6 {
        i += 1
        if i % 2 == 0 {
            continue
        }
        print(i)
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/017_loop_continue/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/018_for_iterator/input.case.ad` (`legacy.conf.018_for_iterator`)
#[test]
fn p1297_a2r_c_018_for_iterator_input_case() {
    assert_lowers_to_rust(r#"// Conformance 018: for-in iterator over array
fn main() {
    let items = [10, 20, 30]
    for item in items {
        print(item)
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/018_for_iterator/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/019_enum_scalar/input.case.ad` (`legacy.conf.019_enum_scalar`)
#[test]
fn p1297_a2r_c_019_enum_scalar_input_case() {
    assert_lowers_to_rust(r#"// Conformance 019: Scalar enum with values
enum Color {
    RED = 1
    GREEN = 2
    BLUE = 3
}

fn main() {
    print(Color.RED)
    print(Color.GREEN)
    print(Color.BLUE)
}
"#, r#"crates/auto-lang/test/a2r/conformance/019_enum_scalar/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/021_string_methods/input.case.ad` (`legacy.conf.021_string_methods`)
#[test]
fn p1297_a2r_c_021_string_methods_input_case() {
    assert_lowers_to_rust(r#"// Conformance 021: String methods
fn main() {
    print("hello".len())
    print("  hi  ".trim())
    print("a-b-c".replace("-", "_"))
    print("hello world".contains("world"))
}
"#, r#"crates/auto-lang/test/a2r/conformance/021_string_methods/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/022_list_push_pop/input.case.ad` (`legacy.conf.022_list_push_pop`)
#[test]
fn p1297_a2r_c_022_list_push_pop_input_case() {
    assert_lowers_to_rust(r#"// Conformance 022: List push and pop
fn main() {
    let list = List.new()
    list.push(10)
    list.push(20)
    list.push(30)
    print(list.len())
    print(list.get(0))
    print(list.get(1))
    print(list.get(2))
}
"#, r#"crates/auto-lang/test/a2r/conformance/022_list_push_pop/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/025_option_basic/input.case.ad` (`legacy.conf.025_option_basic`)
#[test]
fn p1297_a2r_c_025_option_basic_input_case() {
    assert_lowers_to_rust(r#"// Conformance 025: Option type basics
fn maybe(x int) ?int {
    if x > 0 {
        return Some(x)
    }
    return None
}

fn main() {
    let a = maybe(5)
    let b = maybe(-1)
    is a {
        Some(v) -> print(v),
        None -> print("none")
    }
    is b {
        Some(v) -> print(v),
        None -> print("none")
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/025_option_basic/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/026_result_basic/input.case.ad` (`legacy.conf.026_result_basic`)
#[test]
fn p1297_a2r_c_026_result_basic_input_case() {
    assert_lowers_to_rust(r#"// Conformance 026: Result type basics
fn divide(a int, b int) Result<int, str> {
    if b == 0 {
        return Err("division by zero")
    }
    return Ok(a / b)
}

fn main() {
    let r1 = divide(10, 3)
    let r2 = divide(10, 0)
    is r1 {
        Ok(v) -> print(v),
        Err(e) -> print(e)
    }
    is r2 {
        Ok(v) -> print(v),
        Err(e) -> print(e)
    }
}
"#, r#"crates/auto-lang/test/a2r/conformance/026_result_basic/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/027_nested_func/input.case.ad` (`legacy.conf.027_nested_func`)
#[test]
fn p1297_a2r_c_027_nested_func_input_case() {
    assert_lowers_to_rust(r#"// Conformance 027: Nested function calls
fn double(x int) int {
    return x * 2
}

fn add_one(x int) int {
    return x + 1
}

fn main() {
    print(double(add_one(4)))
    print(add_one(double(3)))
}
"#, r#"crates/auto-lang/test/a2r/conformance/027_nested_func/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/028_recursive_func/input.case.ad` (`legacy.conf.028_recursive_func`)
#[test]
fn p1297_a2r_c_028_recursive_func_input_case() {
    assert_lowers_to_rust(r#"// Conformance 028: Recursive function (fibonacci)
fn fib(n int) int {
    if n <= 1 {
        return n
    }
    return fib(n - 1) + fib(n - 2)
}

fn main() {
    print(fib(0))
    print(fib(1))
    print(fib(5))
    print(fib(10))
}
"#, r#"crates/auto-lang/test/a2r/conformance/028_recursive_func/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/029_multi_param/input.case.ad` (`legacy.conf.029_multi_param`)
#[test]
fn p1297_a2r_c_029_multi_param_input_case() {
    assert_lowers_to_rust(r#"// Conformance 029: Multi-parameter function
fn make_pair(x int, y int, sep str) str {
    return f"$x$sep$y"
}

fn main() {
    print(make_pair(1, 2, "-"))
    print(make_pair(10, 20, ", "))
}
"#, r#"crates/auto-lang/test/a2r/conformance/029_multi_param/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/030_str_to_int/input.case.ad` (`legacy.conf.030_str_to_int`)
#[test]
fn p1297_a2r_c_030_str_to_int_input_case() {
    assert_lowers_to_rust(r#"// Conformance 030: Type conversion and to_string
fn main() {
    let x = 42
    print(x.to_string())
    let s = "hello"
    print(s.len())
    print(42.to_string())
}
"#, r#"crates/auto-lang/test/a2r/conformance/030_str_to_int/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/040_while_basic/input.case.ad` (`legacy.conf.040_while_basic`)
#[test]
fn p1297_a2r_c_040_while_basic_input_case() {
    assert_lowers_to_rust(r#"// Conformance 040: while loop basic
fn main() {
    var i = 0
    while (i < 3) {
        print(i)
        i += 1
    }
    print("done")
}
"#, r#"crates/auto-lang/test/a2r/conformance/040_while_basic/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/042_try_no_error/input.case.ad` (`legacy.conf.042_try_no_error`)
#[test]
fn p1297_a2r_c_042_try_no_error_input_case() {
    assert_lowers_to_rust(r#"// Conformance 042: try with no error runs body, skips catch
fn main() {
    try {
        print("in try")
    } catch {
        print("in catch")
    }
    print("after")
}
"#, r#"crates/auto-lang/test/a2r/conformance/042_try_no_error/input.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/043_try_catch_param/input.case.ad` (`legacy.conf.043_try_catch_param`)
#[test]
fn p1297_a2r_c_043_try_catch_param_input_case() {
    assert_lowers_to_rust(r#"// Conformance 043: try catches a runtime error, binds it to param
fn main() {
    var a = 10
    var b = 0
    try {
        // division by zero triggers a runtime error
        var c = a / b
        print("should not reach")
    } catch (e) {
        print("caught")
    }
    print("after")
}
"#, r#"crates/auto-lang/test/a2r/conformance/043_try_catch_param/input.case.ad"#);
}
