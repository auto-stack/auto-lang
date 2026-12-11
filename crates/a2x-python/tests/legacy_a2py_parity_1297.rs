//! PLAN-1297 Phase 2: Legacy `test/a2p/` cases lowered through ACE's
//! `ace-a2x-python` (`compile_language_source` -> `SemanticView` ->
//! `PythonTargetProvider::produce_fragments`), with zero legacy `trans::python` imports.

use ace_a2x_core::{Family, SemanticView, TargetProvider};
use ace_core::source::compile_language_source;

fn assert_lowers_to_python(src: &str, rel: &str) {
    let wrapped;
    let run_src = if src.contains("fn main") { src } else { wrapped = format!("fn main() {{\n{src}\n}}"); wrapped.as_str() };
    let compiled = compile_language_source(run_src, "legacy_a2py.at", &["ac.source.language.av/v1".to_string()])
        .unwrap_or_else(|ds| panic!("{rel}: compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).unwrap_or_else(|e| panic!("{rel}: view failed: {e:?}"));
    let fns: Vec<&_> = view.functions().iter().collect();
    let frags = ace_a2x_python::PythonTargetProvider
        .produce_fragments(&view, &fns, Family::Collections)
        .unwrap_or_else(|e| panic!("{rel}: lower failed: {e:?}"));
    assert!(!frags.is_empty(), "{rel}: expected Python fragments");
    assert!(frags.iter().any(|f| !f.trim().is_empty()), "{rel}: empty Python body");
}

/// Legacy source: `crates/auto-lang/test/a2p/000_hello/hello.case.ad` (`legacy.a2p.000_hello`)
#[test]
fn p1297_a2py_c_000_hello_hello_case() {
    assert_lowers_to_python(r#"fn main() {
    print("hello, world!")
}
"#, r#"crates/auto-lang/test/a2p/000_hello/hello.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/002_array/array.case.ad` (`legacy.a2p.002_array`)
#[test]
fn p1297_a2py_c_002_array_array_case() {
    assert_lowers_to_python(r#"fn main() {
    let array = [1, 2, 3, 4, 5]
    print(array[1])

    let a = array[0]
    print(a)
}
"#, r#"crates/auto-lang/test/a2p/002_array/array.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/003_func/func.case.ad` (`legacy.a2p.003_func`)
#[test]
fn p1297_a2py_c_003_func_func_case() {
    assert_lowers_to_python(r#"fn add(a int, b int) int {
    a + b
}

fn main() {
    let result = add(5, 3)
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/003_func/func.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/006_struct/struct.case.ad` (`legacy.a2p.006_struct`)
#[test]
fn p1297_a2py_c_006_struct_struct_case() {
    assert_lowers_to_python(r#"type Point {
    x int
    y int
}

fn main() {
    print("Struct defined")
}
"#, r#"crates/auto-lang/test/a2p/006_struct/struct.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/007_enum/enum.case.ad` (`legacy.a2p.007_enum`)
#[test]
fn p1297_a2py_c_007_enum_enum_case() {
    assert_lowers_to_python(r#"enum Color {
    Red
    Green
    Blue
}

fn main() {
    print("Enum defined")
}
"#, r#"crates/auto-lang/test/a2p/007_enum/enum.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/008_method/method.case.ad` (`legacy.a2p.008_method`)
#[test]
fn p1297_a2py_c_008_method_method_case() {
    assert_lowers_to_python(r#"type Point {
    x int
    y int

    fn modulus() int {
        .x * .x + .y * .y
    }
}

fn main() {
    print("Method defined")
}
"#, r#"crates/auto-lang/test/a2p/008_method/method.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/010_if/if.case.ad` (`legacy.a2p.010_if`)
#[test]
fn p1297_a2py_c_010_if_if_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 10
    if x > 5 {
        print("Greater than 5")
    }
}
"#, r#"crates/auto-lang/test/a2p/010_if/if.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/011_for/for.case.ad` (`legacy.a2p.011_for`)
#[test]
fn p1297_a2py_c_011_for_for_case() {
    assert_lowers_to_python(r#"fn main() {
    for i in 0..5 {
        print(i)
    }
}
"#, r#"crates/auto-lang/test/a2p/011_for/for.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/012_is/is.case.ad` (`legacy.a2p.012_is`)
#[test]
fn p1297_a2py_c_012_is_is_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 10
    is x {
        0 -> print("X is ZERO")
        1 -> print("X is ONE")
        else -> print("X is Large")
    }
}
"#, r#"crates/auto-lang/test/a2p/012_is/is.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/015_str/str.case.ad` (`legacy.a2p.015_str`)
#[test]
fn p1297_a2py_c_015_str_str_case() {
    assert_lowers_to_python(r#"fn main() {
    let name = "World"
    print(f"Hello, $name!")
    print(f"Result: ${1 + 2}")
}
"#, r#"crates/auto-lang/test/a2p/015_str/str.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/030_typed_func/typed_func.case.ad` (`legacy.a2p.01_basics.030_typed_func`)
#[test]
fn p1297_a2py_c_030_typed_func_typed_func_case() {
    assert_lowers_to_python(r#"fn add(a int, b int) int {
    a + b
}

fn greet(name str) str {
    name
}

fn main() {
    let result = add(5, 3)
    let greeting = greet("world")
    print(result)
    print(greeting)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/030_typed_func/typed_func.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/031_typed_vars/typed_vars.case.ad` (`legacy.a2p.01_basics.031_typed_vars`)
#[test]
fn p1297_a2py_c_031_typed_vars_typed_vars_case() {
    assert_lowers_to_python(r#"fn main() {
    let x int = 42
    let name str = "hello"
    let pi float = 3.14
    let flag bool = true
    print(x)
    print(name)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/031_typed_vars/typed_vars.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/040_comments/comments.case.ad` (`legacy.a2p.01_basics.040_comments`)
#[test]
fn p1297_a2py_c_040_comments_comments_case() {
    assert_lowers_to_python(r#"fn main() {
    // This is a comment
    let x = 42
    print(x)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/040_comments/comments.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/041_unary_neg/unary_neg.case.ad` (`legacy.a2p.01_basics.041_unary_neg`)
#[test]
fn p1297_a2py_c_041_unary_neg_unary_neg_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 10
    let y = -x
    print(y)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/041_unary_neg/unary_neg.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/042_unary_not/unary_not.case.ad` (`legacy.a2p.01_basics.042_unary_not`)
#[test]
fn p1297_a2py_c_042_unary_not_unary_not_case() {
    assert_lowers_to_python(r#"fn main() {
    let flag = true
    let result = !flag
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/042_unary_not/unary_not.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/043_multi_expr/multi_expr.case.ad` (`legacy.a2p.01_basics.043_multi_expr`)
#[test]
fn p1297_a2py_c_043_multi_expr_multi_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = 1
    let b = 2
    let c = a + b
    print(c)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/043_multi_expr/multi_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/045_nested_call/nested_call.case.ad` (`legacy.a2p.01_basics.045_nested_call`)
#[test]
fn p1297_a2py_c_045_nested_call_nested_call_case() {
    assert_lowers_to_python(r#"fn double(x int) int {
    x * 2
}

fn main() {
    let result = double(double(3))
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/045_nested_call/nested_call.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/046_boolean_ops/boolean_ops.case.ad` (`legacy.a2p.01_basics.046_boolean_ops`)
#[test]
fn p1297_a2py_c_046_boolean_ops_boolean_ops_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = true
    let b = false
    let c = a && b
    let d = a || b
    print(c)
    print(d)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/046_boolean_ops/boolean_ops.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/047_arithmetic/arithmetic.case.ad` (`legacy.a2p.01_basics.047_arithmetic`)
#[test]
fn p1297_a2py_c_047_arithmetic_arithmetic_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = 10
    let b = 3
    let sum = a + b
    let diff = a - b
    let prod = a * b
    let quot = a / b
    let mod_ = a % b
    print(sum)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/047_arithmetic/arithmetic.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/050_range_expr/range_expr.case.ad` (`legacy.a2p.01_basics.050_range_expr`)
#[test]
fn p1297_a2py_c_050_range_expr_range_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    for i in 0..10 {
        print(i)
    }
}
"#, r#"crates/auto-lang/test/a2p/01_basics/050_range_expr/range_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/051_var_mutable/var_mutable.case.ad` (`legacy.a2p.01_basics.051_var_mutable`)
#[test]
fn p1297_a2py_c_051_var_mutable_var_mutable_case() {
    assert_lowers_to_python(r#"fn main() {
    var x = 10
    x = 20
    print(x)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/051_var_mutable/var_mutable.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/052_multi_assign/multi_assign.case.ad` (`legacy.a2p.01_basics.052_multi_assign`)
#[test]
fn p1297_a2py_c_052_multi_assign_multi_assign_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = 1
    let b = 2
    let c = 3
    print(a)
    print(b)
    print(c)
}
"#, r#"crates/auto-lang/test/a2p/01_basics/052_multi_assign/multi_assign.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/01_basics/053_print_var/print_var.case.ad` (`legacy.a2p.01_basics.053_print_var`)
#[test]
fn p1297_a2py_c_053_print_var_print_var_case() {
    assert_lowers_to_python(r#"fn main() {
    let name = "World"
    print(f"Hello, $name!")
}
"#, r#"crates/auto-lang/test/a2p/01_basics/053_print_var/print_var.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/003_union/union.case.ad` (`legacy.a2p.02_types.003_union`)
#[test]
fn p1297_a2py_c_003_union_union_case() {
    assert_lowers_to_python(r#"union MyUnion {
    i int
    f float
}

fn main() {
    print("Union defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/003_union/union.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/005_tag/tag.case.ad` (`legacy.a2p.02_types.005_tag`)
#[test]
fn p1297_a2py_c_005_tag_tag_case() {
    assert_lowers_to_python(r#"enum Shape {
    Circle
    Rect
}

fn main() {
    print("Tag defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/005_tag/tag.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/006_nested_struct/nested_struct.case.ad` (`legacy.a2p.02_types.006_nested_struct`)
#[test]
fn p1297_a2py_c_006_nested_struct_nested_struct_case() {
    assert_lowers_to_python(r#"type Point {
    x int
    y int
}

type Rect {
    p1 Point
    p2 Point
}

fn main() {
    print("Nested struct defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/006_nested_struct/nested_struct.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/007_type_with_methods/type_with_methods.case.ad` (`legacy.a2p.02_types.007_type_with_methods`)
#[test]
fn p1297_a2py_c_007_type_with_methods_type_with_methods_case() {
    assert_lowers_to_python(r#"type Counter {
    count int

    fn increment() {
        .count = .count + 1
    }
}

fn main() {
    print("Type with methods defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/007_type_with_methods/type_with_methods.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/008_enum_simple/enum_simple.case.ad` (`legacy.a2p.02_types.008_enum_simple`)
#[test]
fn p1297_a2py_c_008_enum_simple_enum_simple_case() {
    assert_lowers_to_python(r#"enum Direction {
    North
    South
    East
    West
}

fn main() {
    print("Enum defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/008_enum_simple/enum_simple.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/009_struct_empty/struct_empty.case.ad` (`legacy.a2p.02_types.009_struct_empty`)
#[test]
fn p1297_a2py_c_009_struct_empty_struct_empty_case() {
    assert_lowers_to_python(r#"type Empty {
}

fn main() {
    print("Empty struct defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/009_struct_empty/struct_empty.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/02_types/010_struct_many_fields/struct_many_fields.case.ad` (`legacy.a2p.02_types.010_struct_many_fields`)
#[test]
fn p1297_a2py_c_010_struct_many_fields_struct_many_fields_case() {
    assert_lowers_to_python(r#"type Person {
    name str
    age int
    height float
    active bool
}

fn main() {
    print("Person struct defined")
}
"#, r#"crates/auto-lang/test/a2p/02_types/010_struct_many_fields/struct_many_fields.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/03_control_flow/043_nested_loop/nested_loop.case.ad` (`legacy.a2p.03_control_flow.043_nested_loop`)
#[test]
fn p1297_a2py_c_043_nested_loop_nested_loop_case() {
    assert_lowers_to_python(r#"fn main() {
    for i in 0..3 {
        for j in 0..3 {
            print(i * 3 + j)
        }
    }
}
"#, r#"crates/auto-lang/test/a2p/03_control_flow/043_nested_loop/nested_loop.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/03_control_flow/044_if_elif/if_elif.case.ad` (`legacy.a2p.03_control_flow.044_if_elif`)
#[test]
fn p1297_a2py_c_044_if_elif_if_elif_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 5
    if x > 10 {
        print("big")
    } else if x > 3 {
        print("medium")
    } else {
        print("small")
    }
}
"#, r#"crates/auto-lang/test/a2p/03_control_flow/044_if_elif/if_elif.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/03_control_flow/045_for_inclusive/for_inclusive.case.ad` (`legacy.a2p.03_control_flow.045_for_inclusive`)
#[test]
fn p1297_a2py_c_045_for_inclusive_for_inclusive_case() {
    assert_lowers_to_python(r#"fn main() {
    for i in 0..=5 {
        print(i)
    }
}
"#, r#"crates/auto-lang/test/a2p/03_control_flow/045_for_inclusive/for_inclusive.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/04_strings/001_string_basic/string_basic.case.ad` (`legacy.a2p.04_strings.001_string_basic`)
#[test]
fn p1297_a2py_c_001_string_basic_string_basic_case() {
    assert_lowers_to_python(r#"fn main() {
    let greeting = "hello"
    print(greeting)
}
"#, r#"crates/auto-lang/test/a2p/04_strings/001_string_basic/string_basic.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/04_strings/002_fstring_expr/fstring_expr.case.ad` (`legacy.a2p.04_strings.002_fstring_expr`)
#[test]
fn p1297_a2py_c_002_fstring_expr_fstring_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 10
    let y = 20
    print(f"Sum: ${x + y}")
}
"#, r#"crates/auto-lang/test/a2p/04_strings/002_fstring_expr/fstring_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/04_strings/003_string_concat/string_concat.case.ad` (`legacy.a2p.04_strings.003_string_concat`)
#[test]
fn p1297_a2py_c_003_string_concat_string_concat_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = "hello"
    let b = " "
    let c = "world"
    print(a + b + c)
}
"#, r#"crates/auto-lang/test/a2p/04_strings/003_string_concat/string_concat.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/010_lambda/lambda.case.ad` (`legacy.a2p.05_expressions.010_lambda`)
#[test]
fn p1297_a2py_c_010_lambda_lambda_case() {
    assert_lowers_to_python(r#"fn main() {
    let add = (a int, b int) => a + b
    let result = add(5, 3)
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/010_lambda/lambda.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/022_continue/continue.case.ad` (`legacy.a2p.05_expressions.022_continue`)
#[test]
fn p1297_a2py_c_022_continue_continue_case() {
    assert_lowers_to_python(r#"fn main() {
    for i in 0..5 {
        if i == 2 {
            continue
        }
        print(i)
    }
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/022_continue/continue.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/023_return/return.case.ad` (`legacy.a2p.05_expressions.023_return`)
#[test]
fn p1297_a2py_c_023_return_return_case() {
    assert_lowers_to_python(r#"fn add(a int, b int) int {
    return a + b
}

fn main() {
    let result = add(3, 4)
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/023_return/return.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/030_null_coalesce/null_coalesce.case.ad` (`legacy.a2p.05_expressions.030_null_coalesce`)
#[test]
fn p1297_a2py_c_030_null_coalesce_null_coalesce_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = None
    let y = x ?? 42
    print(y)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/030_null_coalesce/null_coalesce.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/031_nested_call/nested_call.case.ad` (`legacy.a2p.05_expressions.031_nested_call`)
#[test]
fn p1297_a2py_c_031_nested_call_nested_call_case() {
    assert_lowers_to_python(r#"fn add(a int, b int) int {
    a + b
}

fn main() {
    let result = add(add(1, 2), add(3, 4))
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/031_nested_call/nested_call.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/032_chained_method/chained_method.case.ad` (`legacy.a2p.05_expressions.032_chained_method`)
#[test]
fn p1297_a2py_c_032_chained_method_chained_method_case() {
    assert_lowers_to_python(r#"type Holder {
    val int

    fn get() int {
        .val
    }
}

fn main() {
    let b = Holder(val: 10)
    let v = b.get()
    print(v)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/032_chained_method/chained_method.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/033_binary_expr/binary_expr.case.ad` (`legacy.a2p.05_expressions.033_binary_expr`)
#[test]
fn p1297_a2py_c_033_binary_expr_binary_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let a = 10
    let b = 20
    let c = a + b * 2
    print(c)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/033_binary_expr/binary_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/034_index_expr/index_expr.case.ad` (`legacy.a2p.05_expressions.034_index_expr`)
#[test]
fn p1297_a2py_c_034_index_expr_index_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let arr = [10, 20, 30]
    let first = arr[0]
    print(first)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/034_index_expr/index_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/035_cast_expr/cast_expr.case.ad` (`legacy.a2p.05_expressions.035_cast_expr`)
#[test]
fn p1297_a2py_c_035_cast_expr_cast_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 42
    let y = x.as(float)
    print(y)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/035_cast_expr/cast_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/05_expressions/036_to_expr/to_expr.case.ad` (`legacy.a2p.05_expressions.036_to_expr`)
#[test]
fn p1297_a2py_c_036_to_expr_to_expr_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 42
    let s = x.to(str)
    print(s)
}
"#, r#"crates/auto-lang/test/a2p/05_expressions/036_to_expr/to_expr.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/06_pattern_matching/001_is_wildcard/is_wildcard.case.ad` (`legacy.a2p.06_pattern_matching.001_is_wildcard`)
#[test]
fn p1297_a2py_c_001_is_wildcard_is_wildcard_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 5
    is x {
        0 -> print("zero")
        1 -> print("one")
        _ -> print("other")
    }
}
"#, r#"crates/auto-lang/test/a2p/06_pattern_matching/001_is_wildcard/is_wildcard.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/06_pattern_matching/002_is_multi_pattern/is_multi_pattern.case.ad` (`legacy.a2p.06_pattern_matching.002_is_multi_pattern`)
#[test]
fn p1297_a2py_c_002_is_multi_pattern_is_multi_pattern_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = 3
    is x {
        1 -> print("one")
        2 -> print("two")
        3 -> print("three")
        else -> print("other")
    }
}
"#, r#"crates/auto-lang/test/a2p/06_pattern_matching/002_is_multi_pattern/is_multi_pattern.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/06_pattern_matching/003_is_else/is_else.case.ad` (`legacy.a2p.06_pattern_matching.003_is_else`)
#[test]
fn p1297_a2py_c_003_is_else_is_else_case() {
    assert_lowers_to_python(r#"fn main() {
    let val = 42
    is val {
        0 -> print("zero")
        else -> print("nonzero")
    }
}
"#, r#"crates/auto-lang/test/a2p/06_pattern_matching/003_is_else/is_else.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/08_generics/002_generic_struct/generic_struct.case.ad` (`legacy.a2p.08_generics.002_generic_struct`)
#[test]
fn p1297_a2py_c_002_generic_struct_generic_struct_case() {
    assert_lowers_to_python(r#"type Container<T> {
    value T
}

fn main() {
    print("Container defined")
}
"#, r#"crates/auto-lang/test/a2p/08_generics/002_generic_struct/generic_struct.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/002_option_default/option_default.case.ad` (`legacy.a2p.09_option_result.002_option_default`)
#[test]
fn p1297_a2py_c_002_option_default_option_default_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = Some(10)
    let y = x ?? 0
    print(y)

    let z = None
    let w = z ?? 42
    print(w)
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/002_option_default/option_default.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/004_option_pattern/option_pattern.case.ad` (`legacy.a2p.09_option_result.004_option_pattern`)
#[test]
fn p1297_a2py_c_004_option_pattern_option_pattern_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = Some(42)
    is x {
        Some(v) -> print(v)
        None -> print("is none")
    }
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/004_option_pattern/option_pattern.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/005_result_pattern/result_pattern.case.ad` (`legacy.a2p.09_option_result.005_result_pattern`)
#[test]
fn p1297_a2py_c_005_result_pattern_result_pattern_case() {
    assert_lowers_to_python(r#"fn main() {
    let res = Ok(42)
    is res {
        Ok(v) -> print(v)
        Err(e) -> print(e)
    }
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/005_result_pattern/result_pattern.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/010_option_chain/option_chain.case.ad` (`legacy.a2p.09_option_result.010_option_chain`)
#[test]
fn p1297_a2py_c_010_option_chain_option_chain_case() {
    assert_lowers_to_python(r#"fn main() {
    let x = Some(42)
    let y = x ?? 0
    print(y)
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/010_option_chain/option_chain.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/012_none_value/none_value.case.ad` (`legacy.a2p.09_option_result.012_none_value`)
#[test]
fn p1297_a2py_c_012_none_value_none_value_case() {
    assert_lowers_to_python(r#"fn main() {
    let val = None
    if val != None {
        print("has value")
    } else {
        print("none")
    }
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/012_none_value/none_value.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/09_option_result/016_result_func/result_func.case.ad` (`legacy.a2p.09_option_result.016_result_func`)
#[test]
fn p1297_a2py_c_016_result_func_result_func_case() {
    assert_lowers_to_python(r#"fn divide(a int, b int) int {
    if b == 0 {
        return 0
    }
    a / b
}

fn main() {
    let result = divide(10, 2)
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/09_option_result/016_result_func/result_func.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/10_collections/002_array_index/array_index.case.ad` (`legacy.a2p.10_collections.002_array_index`)
#[test]
fn p1297_a2py_c_002_array_index_array_index_case() {
    assert_lowers_to_python(r#"fn main() {
    let arr = [10, 20, 30]
    let elem = arr[1]
    print(elem)
}
"#, r#"crates/auto-lang/test/a2p/10_collections/002_array_index/array_index.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/11_methods/003_method_params/method_params.case.ad` (`legacy.a2p.11_methods.003_method_params`)
#[test]
fn p1297_a2py_c_003_method_params_method_params_case() {
    assert_lowers_to_python(r#"type Calculator {
    fn multiply(a int, b int) int {
        a * b
    }
}

fn main() {
    let c = Calculator()
    print(c.multiply(6, 7))
}
"#, r#"crates/auto-lang/test/a2p/11_methods/003_method_params/method_params.case.ad"#);
}

/// Legacy source: `crates/auto-lang/test/a2p/11_methods/004_static_decorator/static_decorator.case.ad` (`legacy.a2p.11_methods.004_static_decorator`)
#[test]
fn p1297_a2py_c_004_static_decorator_static_decorator_case() {
    assert_lowers_to_python(r#"type Math {
    static fn add(a int, b int) int {
        a + b
    }
}

fn main() {
    let result = Math.add(3, 4)
    print(result)
}
"#, r#"crates/auto-lang/test/a2p/11_methods/004_static_decorator/static_decorator.case.ad"#);
}
