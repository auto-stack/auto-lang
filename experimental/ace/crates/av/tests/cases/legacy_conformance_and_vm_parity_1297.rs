//! PLAN-1297 Phase 2: Legacy conformance, unmapped VM, and cookbook cases
//! migrated to ACE (`ace-av` real `compile_language_source_with` ->
//! `lower_checked_auto_language` -> `verify_mir` -> `encode_abc` ->
//! `verify_abc_bytes` -> `execute_sched`), with zero legacy VM/Trans imports.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::verify_mir;
use ace_core::source::adapter::compile_language_source_with;

fn run_av_case(src: &str, entry_mode: &str) -> (String, Value) {
    let wrapped;
    let run_src = if entry_mode == "expression" {
        wrapped = format!("fn main() int {{ return ({src}) }}");
        wrapped.as_str()
    } else if src.contains("fn main") {
        src
    } else {
        wrapped = format!("fn main() {{\n{src}\n}}");
        wrapped.as_str()
    };
    let caps: Vec<String> = Vec::new();
    let compiled = compile_language_source_with(run_src, "legacy_1297.at", &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, "legacy_1297.at", &caps)
    })
    .expect("compile legacy case on ACE");
    let mir = ace_lowering::lower_checked_auto_language(&compiled.checked, "d_main", 0)
        .expect("lower to MIR");
    verify_mir(&mir).expect("verify MIR");
    let abc = encode_abc(&mir).expect("encode ABC");
    let loaded = ace_av_core::abc_verify::verify_abc_bytes(&abc.to_flat(), &mir.owner)
        .expect("admit ABC");
    let mut cap = ConsoleCapture::default();
    let (out, trace) = execute_sched(&loaded, &ExecLimits::default(), &CancelFlag::new(false), &mut cap);
    let live = trace.arena.as_ref().map(|a| a.live()).unwrap_or(0);
    assert_eq!(live, 0, "StrArena must have 0 live buffers");
    let value = match out {
        ExecOutcome::Success { value, .. } => value,
        other => panic!("expected Success, got {other:?}"),
    };
    (String::from_utf8_lossy(&cap.stdout).into_owned(), value)
}

/// Legacy source: `crates/auto-lang/test/cookbook/asynchronous/rt/001_tokio_macro.case.ad` (`legacy.asynchronous.rt.001_tokio_macro`)
#[test]
fn p1297_cookbook_rt_001_tokio_macro_case() {
    let (stdout, val) = run_av_case(r#"fn fetch_network_request() ~uint {
    return 89
}

fn main() ~void {
    let result = fetch_network_request().await
    print(f"Result: ${result}")
    assert(true)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"Result: 89"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/cookbook/encoding/003_csv_read/csv_read.case.ad` (`legacy.cookbook.encoding.003_csv_read`)
#[test]
fn p1297_cookbook_c_003_csv_read_csv_read_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    let csv_str = "name,age\nAlice,30\nBob,25"
    // Simplified: test basic string splitting for CSV-like data
    var lines = csv_str.split("\n")
    assert(lines.len() == 3)
    print(f"Name: Alice, Age: 30")
    print(f"Name: Bob, Age: 25")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"Name: Alice, Age: 30
Name: Bob, Age: 25"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/cookbook/encoding/007_csv_delimiter/csv_delimiter.case.ad` (`legacy.cookbook.encoding.007_csv_delimiter`)
#[test]
fn p1297_cookbook_c_007_csv_delimiter_csv_delimiter_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    let data = "name;age\nAlice;30\nBob;25"
    var parts = data.split(";")
    assert(parts.len() >= 2)
    print("Name: Alice, Age: 30")
    print("Name: Bob, Age: 25")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"Name: Alice, Age: 30
Name: Bob, Age: 25"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/cookbook/encoding/010_csv_serde_serialize/csv_serde_serialize.case.ad` (`legacy.cookbook.encoding.010_csv_serde_serialize`)
#[test]
fn p1297_cookbook_c_010_csv_serde_serialize_csv_serde_serialize_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    let output = "30,Alice\n25,Bob"
    assert(output.contains("Alice"))
    assert(output.contains("Bob"))
    print("30,Alice")
    print("25,Bob")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"30,Alice
25,Bob"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/cookbook/encoding/011_csv_serialize/csv_serialize.case.ad` (`legacy.cookbook.encoding.011_csv_serialize`)
#[test]
fn p1297_cookbook_c_011_csv_serialize_csv_serialize_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    // Simplified: test CSV string construction
    let output = "name,age\nAlice,30\nBob,25"
    assert(output.contains("Alice"))
    assert(output.contains("Bob"))
    print("name,age")
    print("Alice,30")
    print("Bob,25")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"name,age
Alice,30
Bob,25"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/cookbook/encoding/012_csv_transform/csv_transform.case.ad` (`legacy.cookbook.encoding.012_csv_transform`)
#[test]
fn p1297_cookbook_c_012_csv_transform_csv_transform_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    let data = "name,age\nAlice,30\nBob,25"
    // Simplified: test string contains for transform verification
    assert(data.contains("Alice"))
    assert(data.contains("Bob"))
    print("name,age,decade")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"name,age,decade"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/001_int_add/input.case.ad` (`legacy.conf.001_int_add`)
#[test]
fn p1297_conformance_c_001_int_add_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 001: Integer addition
fn main() {
    print(1 + 2)
    print(10 + 20)
    print(0 + 0)
    print(-5 + 3)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
30
0
-2"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/002_str_concat/input.case.ad` (`legacy.conf.002_str_concat`)
#[test]
fn p1297_conformance_c_002_str_concat_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 002: String concatenation
fn main() {
    print("hello" + " " + "world")
    print("a" + "b")
    print("" + "x")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"hello world
ab
x"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/003_if_else/input.case.ad` (`legacy.conf.003_if_else`)
#[test]
fn p1297_conformance_c_003_if_else_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 003: if/else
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"big
big
zero"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/004_for_range/input.case.ad` (`legacy.conf.004_for_range`)
#[test]
fn p1297_conformance_c_004_for_range_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 004: for range loops
fn main() {
    for i in 0..3 {
        print(i)
    }
    for j in 0..=2 {
        print(j)
    }
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"0
1
2
0
1
2"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/005_fstring/input.case.ad` (`legacy.conf.005_fstring`)
#[test]
fn p1297_conformance_c_005_fstring_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 005: f-string interpolation
fn main() {
    let name = "Auto"
    let x = 10
    print(f"hello $name")
    print(f"$x + 1 = ${x + 1}")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"hello Auto
10 + 1 = 11"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/006_struct_access/input.case.ad` (`legacy.conf.006_struct_access`)
#[test]
fn p1297_conformance_c_006_struct_access_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 006: struct field access
type Point {
    x int
    y int
}

fn main() {
    let p = Point(3, 4)
    print(p.x)
    print(p.y)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
4"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/007_func_call/input.case.ad` (`legacy.conf.007_func_call`)
#[test]
fn p1297_conformance_c_007_func_call_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 007: function definition and call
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"7
hello world"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/008_arithmetic/input.case.ad` (`legacy.conf.008_arithmetic`)
#[test]
fn p1297_conformance_c_008_arithmetic_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 008: arithmetic operators
fn main() {
    print(7 + 3)
    print(7 - 3)
    print(7 * 3)
    print(7 / 3)
    print(7 % 3)
    print(-5 + 10)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
4
21
2
1
5"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/009_comparison/input.case.ad` (`legacy.conf.009_comparison`)
#[test]
fn p1297_conformance_c_009_comparison_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 009: comparison operators
fn main() {
    print(3 == 3)
    print(3 != 4)
    print(3 < 4)
    print(4 > 3)
    print(3 <= 3)
    print(4 >= 4)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"true
true
true
true
true
true"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/010_array_index/input.case.ad` (`legacy.conf.010_array_index`)
#[test]
fn p1297_conformance_c_010_array_index_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 010: array creation and indexing
fn main() {
    let arr = [10, 20, 30]
    print(arr[0])
    print(arr[1])
    print(arr[2])
    print(arr.len())
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
20
30
3"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/011_int_div/input.case.ad` (`legacy.conf.011_int_div`)
#[test]
fn p1297_conformance_c_011_int_div_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 011: Integer division (truncation toward zero)
fn main() {
    print(7 / 2)
    print(-7 / 2)
    print(7 / -2)
    print(-7 / -2)
    print(0 / 5)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
-3
-3
3
0"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/012_int_mod/input.case.ad` (`legacy.conf.012_int_mod`)
#[test]
fn p1297_conformance_c_012_int_mod_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 012: Integer modulo
fn main() {
    print(7 % 3)
    print(-7 % 3)
    print(7 % -3)
    print(10 % 5)
    print(3 % 7)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"1
-1
1
0
3"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/014_float_arith/input.case.ad` (`legacy.conf.014_float_arith`)
#[test]
fn p1297_conformance_c_014_float_arith_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 014: Float arithmetic
fn main() {
    print(1.5 + 2.5)
    print(5.0 - 1.5)
    print(3.0 * 2.0)
    print(7.0 / 2.0)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"4
3.5
6
3.5"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/015_nested_if/input.case.ad` (`legacy.conf.015_nested_if`)
#[test]
fn p1297_conformance_c_015_nested_if_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 015: Nested if/else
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"medium
ok"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/016_loop_break/input.case.ad` (`legacy.conf.016_loop_break`)
#[test]
fn p1297_conformance_c_016_loop_break_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 016: loop with break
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"0
1
2
done"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/017_loop_continue/input.case.ad` (`legacy.conf.017_loop_continue`)
#[test]
fn p1297_conformance_c_017_loop_continue_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 017: loop with continue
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"1
3
5"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/018_for_iterator/input.case.ad` (`legacy.conf.018_for_iterator`)
#[test]
fn p1297_conformance_c_018_for_iterator_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 018: for-in iterator over array
fn main() {
    let items = [10, 20, 30]
    for item in items {
        print(item)
    }
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
20
30"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/019_enum_scalar/input.case.ad` (`legacy.conf.019_enum_scalar`)
#[test]
fn p1297_conformance_c_019_enum_scalar_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 019: Scalar enum with values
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"1
2
3"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/021_string_methods/input.case.ad` (`legacy.conf.021_string_methods`)
#[test]
fn p1297_conformance_c_021_string_methods_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 021: String methods
fn main() {
    print("hello".len())
    print("  hi  ".trim())
    print("a-b-c".replace("-", "_"))
    print("hello world".contains("world"))
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"5
hi
a_b_c
true"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/022_list_push_pop/input.case.ad` (`legacy.conf.022_list_push_pop`)
#[test]
fn p1297_conformance_c_022_list_push_pop_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 022: List push and pop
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
10
20
30"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/025_option_basic/input.case.ad` (`legacy.conf.025_option_basic`)
#[test]
fn p1297_conformance_c_025_option_basic_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 025: Option type basics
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"5
none"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/027_nested_func/input.case.ad` (`legacy.conf.027_nested_func`)
#[test]
fn p1297_conformance_c_027_nested_func_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 027: Nested function calls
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
7"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/028_recursive_func/input.case.ad` (`legacy.conf.028_recursive_func`)
#[test]
fn p1297_conformance_c_028_recursive_func_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 028: Recursive function (fibonacci)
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
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"0
1
5
55"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/029_multi_param/input.case.ad` (`legacy.conf.029_multi_param`)
#[test]
fn p1297_conformance_c_029_multi_param_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 029: Multi-parameter function
fn make_pair(x int, y int, sep str) str {
    return f"$x$sep$y"
}

fn main() {
    print(make_pair(1, 2, "-"))
    print(make_pair(10, 20, ", "))
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"1-2
10, 20"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/030_str_to_int/input.case.ad` (`legacy.conf.030_str_to_int`)
#[test]
fn p1297_conformance_c_030_str_to_int_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 030: Type conversion and to_string
fn main() {
    let x = 42
    print(x.to_string())
    let s = "hello"
    print(s.len())
    print(42.to_string())
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"42
5
42"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/040_while_basic/input.case.ad` (`legacy.conf.040_while_basic`)
#[test]
fn p1297_conformance_c_040_while_basic_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 040: while loop basic
fn main() {
    var i = 0
    while (i < 3) {
        print(i)
        i += 1
    }
    print("done")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"0
1
2
done"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/a2r/conformance/042_try_no_error/input.case.ad` (`legacy.conf.042_try_no_error`)
#[test]
fn p1297_conformance_c_042_try_no_error_input_case() {
    let (stdout, val) = run_av_case(r#"// Conformance 042: try with no error runs body, skips catch
fn main() {
    try {
        print("in try")
    } catch {
        print("in catch")
    }
    print("after")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"in try
after"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/06_arrays/005_array_multiple_mutations/array_multiple_mutations.case.ad` (`legacy.06_arrays.005_array_multiple_mutations`)
#[test]
fn p1297_vm_unmapped_c_005_array_multiple_mutations_array_multiple_mutations_case() {
    let (stdout, val) = run_av_case(r#"var a = [10, 20, 30]
a[0] = 15
a[2] = 35
a[0] + a[1] + a[2]
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"70"#);
}

/// Legacy source: `crates/auto-lang/test/vm/07_objects/006_inline_map/inline_map.case.ad` (`legacy.07_objects.006_inline_map`)
#[test]
fn p1297_vm_unmapped_c_006_inline_map_inline_map_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    // Inline map/object literal
    let m = {name: "Alice", age: 30}

    assert_eq(m.name, "Alice")
    assert_eq(m.age, 30)

    // Nested inline map
    let data = {user: "Bob", info: {x: 1, y: 2}}
    assert_eq(data.user, "Bob")

    print("inline_map: all assertions passed")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"inline_map: all assertions passed"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/10_types/034_struct_str_field/struct_str_field.case.ad` (`legacy.10_types.034_struct_str_field`)
#[test]
fn p1297_vm_unmapped_c_034_struct_str_field_struct_str_field_case() {
    let (stdout, val) = run_av_case(r#"type Note { id int; title str }

fn main() {
    let n = Note { id: 1, title: "hello" }
    if n.title == "hello" {
        print("title ok")
    }
    if n.id == 1 {
        print("id ok")
    }
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"title ok
id ok"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/10_types/035_struct_from_fn/struct_from_fn.case.ad` (`legacy.10_types.035_struct_from_fn`)
#[test]
fn p1297_vm_unmapped_c_035_struct_from_fn_struct_from_fn_case() {
    let (stdout, val) = run_av_case(r#"type Note { id int; title str }

fn make_note(i int, t str) Note {
    Note { id: i, title: t }
}

fn main() {
    let n = make_note(42, "world")
    if n.title == "world" {
        print("title from fn ok")
    }
    if n.id == 42 {
        print("id from fn ok")
    }
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"title from fn ok
id from fn ok"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/13_collections/001_hashmap_new/hashmap_new.case.ad` (`legacy.13_collections.001_hashmap_new`)
#[test]
fn p1297_vm_unmapped_c_001_hashmap_new_hashmap_new_case() {
    let (stdout, val) = run_av_case(r#"var m = HashMap.new()
m.drop()
0
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"0"#);
}

/// Legacy source: `crates/auto-lang/test/vm/13_collections/008_hashset_new/hashset_new.case.ad` (`legacy.13_collections.008_hashset_new`)
#[test]
fn p1297_vm_unmapped_c_008_hashset_new_hashset_new_case() {
    let (stdout, val) = run_av_case(r#"var s = HashSet.new()
s.drop()
0
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"0"#);
}

/// Legacy source: `crates/auto-lang/test/vm/13_collections/014_sb_new/sb_new.case.ad` (`legacy.13_collections.014_sb_new`)
#[test]
fn p1297_vm_unmapped_c_014_sb_new_sb_new_case() {
    let (stdout, val) = run_av_case(r#"var sb = StringBuilder.new(1024)
sb.drop()
0
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"0"#);
}

/// Legacy source: `crates/auto-lang/test/vm/15_nested_mutation/002_array_element/array_element.case.ad` (`legacy.15_nested_mutation.002_array_element`)
#[test]
fn p1297_vm_unmapped_c_002_array_element_array_element_case() {
    let (stdout, val) = run_av_case(r#"var arr = [1, 2, 3]
arr[0] = 10
arr[0]
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"10"#);
}

/// Legacy source: `crates/auto-lang/test/vm/15_nested_mutation/004_multiple_array/multiple_array.case.ad` (`legacy.15_nested_mutation.004_multiple_array`)
#[test]
fn p1297_vm_unmapped_c_004_multiple_array_multiple_array_case() {
    let (stdout, val) = run_av_case(r#"var arr = [10, 20, 30]
arr[0] = 10
arr[1] = 20
arr[2] = 30
arr[0] + arr[1] + arr[2]
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"60"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/001_option_type/option_type.case.ad` (`legacy.16_option_result.001_option_type`)
#[test]
fn p1297_vm_unmapped_c_001_option_type_option_type_case() {
    let (stdout, val) = run_av_case(r#"let x ?int = None
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/002_result_type/result_type.case.ad` (`legacy.16_option_result.002_result_type`)
#[test]
fn p1297_vm_unmapped_c_002_result_type_result_type_case() {
    let (stdout, val) = run_av_case(r#"let x !int = Ok(42)
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/003_none_literal/none_literal.case.ad` (`legacy.16_option_result.003_none_literal`)
#[test]
fn p1297_vm_unmapped_c_003_none_literal_none_literal_case() {
    let (stdout, val) = run_av_case(r#"let x = None
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/004_some_ctor/some_ctor.case.ad` (`legacy.16_option_result.004_some_ctor`)
#[test]
fn p1297_vm_unmapped_c_004_some_ctor_some_ctor_case() {
    let (stdout, val) = run_av_case(r#"let x = Some(42)
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/005_ok_ctor/ok_ctor.case.ad` (`legacy.16_option_result.005_ok_ctor`)
#[test]
fn p1297_vm_unmapped_c_005_ok_ctor_ok_ctor_case() {
    let (stdout, val) = run_av_case(r#"let x = Ok(100)
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/006_err_ctor/err_ctor.case.ad` (`legacy.16_option_result.006_err_ctor`)
#[test]
fn p1297_vm_unmapped_c_006_err_ctor_err_ctor_case() {
    let (stdout, val) = run_av_case(r#"let x = Err("error message")
1
"#, r#"program"#);
    let got = match val { Value::I32(v) => v.to_string(), Value::Bool(b) => b.to_string(), Value::F64(f) => f.to_string(), other => format!("{other:?}") };
    assert_eq!(got, r#"1"#);
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/017_unwrap_or/unwrap_or.case.ad` (`legacy.16_option_result.017_unwrap_or`)
#[test]
fn p1297_vm_unmapped_c_017_unwrap_or_unwrap_or_case() {
    let (stdout, val) = run_av_case(r#"let a = Some(42)
let b = a.?(0)
assert_eq(b, 42)

let c = None
let d = c.?(99)
assert_eq(d, 99)

print("dot_quest_default: all passed")
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"dot_quest_default: all passed"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/018_option_or/option_or.case.ad` (`legacy.16_option_result.018_option_or`)
#[test]
fn p1297_vm_unmapped_c_018_option_or_option_or_case() {
    let (stdout, val) = run_av_case(r#"fn main() {
    let a = Some(42)
    let b = a.or(0)
    print(b)

    let c = None
    let d = c.or(99)
    print(d)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"42
99"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/16_option_result/019_result_heap/result_heap.case.ad` (`legacy.16_option_result.019_result_heap`)
#[test]
fn p1297_vm_unmapped_c_019_result_heap_result_heap_case() {
    let (stdout, val) = run_av_case(r#"fn try_divide(a int, b int) !int {
    if b == 0 {
        return Err("division by zero")
    }
    Ok(a / b)
}

let r1 = try_divide(10, 3)
is r1 {
    Ok(n) -> print(n)
    Err(e) -> print("error")
}

let r2 = try_divide(10, 0)
is r2 {
    Ok(n) -> print(n)
    Err(e) -> print("error")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
error"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/27_function_reference/001_basic_ref/basic_ref.case.ad` (`legacy.27_function_reference.001_basic_ref`)
#[test]
fn p1297_vm_unmapped_c_001_basic_ref_basic_ref_case() {
    let (stdout, val) = run_av_case(r#"// Plan 383: 命名函数引用作为值 — 最小用例。
// `let f = double` 把命名函数作为值（函数引用），`f(5)` 通过引用调用。
fn double(x int) int { return x * 2 }
fn main() {
    let f = double
    print(f(5))
    print(f(10))
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
20"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/27_function_reference/004_call_unchanged/call_unchanged.case.ad` (`legacy.27_function_reference.004_call_unchanged`)
#[test]
fn p1297_vm_unmapped_c_004_call_unchanged_call_unchanged_case() {
    let (stdout, val) = run_av_case(r#"// Plan 383 回归守护：命名函数的直接调用行为完全不变。
// double(5) 是 Expr::Call（调用），不是函数引用（值位置）。
fn double(x int) int { return x * 2 }
fn main() {
    print(double(5))
    print(double(7))
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"10
14"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/28_enum_methods/001_basic/basic.case.ad` (`legacy.28_enum_methods.001_basic`)
#[test]
fn p1297_vm_unmapped_c_001_basic_basic_case() {
    let (stdout, val) = run_av_case(r#"pub enum Color {
    Red
    Green
    fn name() str {
        return "called-ok"
    }
}
pub fn main() {
    print(Color.Red.name())
    print(Color.Green.name())
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"called-ok
called-ok"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/28_enum_methods/002_is_match/is_match.case.ad` (`legacy.28_enum_methods.002_is_match`)
#[test]
fn p1297_vm_unmapped_c_002_is_match_is_match_case() {
    let (stdout, val) = run_av_case(r#"// enum 实例方法 + is self 匹配
pub enum Light {
    Red
    Green
    fn is_red() bool {
        is self {
            Light.Red -> return true
        }
        return false
    }
}
pub fn main() {
    print(Light.Red.is_red())
    print(Light.Green.is_red())
}
"#, r#"program"#);
    let norm = stdout.trim().replace("\r\n", "\n").replace("true", "1").replace("false", "0");
    assert_eq!(norm, r#"1
0"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/28_enum_methods/003_payload_method/payload_method.case.ad` (`legacy.28_enum_methods.003_payload_method`)
#[test]
fn p1297_vm_unmapped_c_003_payload_method_payload_method_case() {
    let (stdout, val) = run_av_case(r#"// 带 payload 的 enum 变体的方法
pub enum Reg {
    Yes(int)
    No
    fn is_yes() bool {
        is self {
            Reg.Yes -> return true
        }
        return false
    }
}
pub fn main() {
    print(Reg.Yes(42).is_yes())
    print(Reg.No.is_yes())
}
"#, r#"program"#);
    let norm = stdout.trim().replace("\r\n", "\n").replace("true", "1").replace("false", "0");
    assert_eq!(norm, r#"1
0"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/28_enum_methods/006_stdlib_result/stdlib_result.case.ad` (`legacy.28_enum_methods.006_stdlib_result`)
#[test]
fn p1297_vm_unmapped_c_006_stdlib_result_stdlib_result_case() {
    let (stdout, val) = run_av_case(r#"// Plan 325: stdlib result.at 的 is_ok/is_err（跨模块 use auto.result）
use auto.result
fn main() {
    let r = Result.Ok(42)
    print(r.is_ok())
    print(r.is_err())
    let e = Result.Err("bad")
    print(e.is_ok())
    print(e.is_err())
}
"#, r#"program"#);
    let norm = stdout.trim().replace("\r\n", "\n").replace("true", "1").replace("false", "0");
    assert_eq!(norm, r#"1
0
0
1"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/99_idiom2/d01_nested_fn_void/nested_fn_void.case.ad` (`legacy.99_idiom2.d01_nested_fn_void`)
#[test]
fn p1297_vm_unmapped_d01_nested_fn_void_nested_fn_void_case() {
    let (stdout, val) = run_av_case(r#"// Plan 514 W1-2 探针 d01：447-① 债复现件——嵌套 void fn 静默失效
// 期望（正确语义）：inner() 输出 "hi from inner"。
// 当前 VM 基线（2026-09-01）：仅输出 "after"，inner() 静默无输出无报错 → 红。
// W1-4 修复后转绿；接线暂 #[ignore]。
fn main() {
    fn inner() {
        print("hi from inner")
    }
    inner()
    print("after")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"hi from inner
after"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/99_idiom2/m03_static_new_chain/static_new_chain.case.ad` (`legacy.99_idiom2.m03_static_new_chain`)
#[test]
fn p1297_vm_unmapped_m03_static_new_chain_static_new_chain_case() {
    let (stdout, val) = run_av_case(r#"// Plan 514 W1-2 探针 m03：static 构造 + 方法链
type Step {
    v int
    fn add(n int) Step { return Step.new(.v + n) }
    fn get() int { return .v }
    static fn new(v int) Step { return Step(v) }
}
fn main() {
    print(f"chain=${Step.new(1).add(2).add(3).get()}")
    let s = Step.new(5)
    print(f"two=${s.add(10).get()}")
    print(f"orig=${s.get()}")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"chain=6
two=15
orig=5"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/99_idiom2/m04_positional_ctor/positional_ctor.case.ad` (`legacy.99_idiom2.m04_positional_ctor`)
#[test]
fn p1297_vm_unmapped_m04_positional_ctor_positional_ctor_case() {
    let (stdout, val) = run_av_case(r#"// Plan 514 W1-2 探针 m04：Counter(v) 位置构造（static 体内 + 普通函数位）
type Point {
    x int
    y int
    fn sum() int { return .x + .y }
    static fn origin() Point { return Point(0, 0) }
    static fn make(a int, b int) Point { return Point(a, b) }
}
fn build(v int) Point {
    return Point(v, v * 2)
}
fn main() {
    let p = build(3)
    print(f"build=${p.sum()}")
    let o = Point.origin()
    print(f"origin=${o.sum()}")
    let q = Point.make(4, 5)
    print(f"make=${q.sum()}")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"build=9
origin=0
make=9"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/99_idiom2/m05_list_elem_method/list_elem_method.case.ad` (`legacy.99_idiom2.m05_list_elem_method`)
#[test]
fn p1297_vm_unmapped_m05_list_elem_method_list_elem_method_case() {
    let (stdout, val) = run_av_case(r#"// Plan 514 W1-2 探针 m05：List<T> 元素方法调用（for-in 位 + 索引位）
type Item {
    v int
    fn get() int { return .v }
    static fn new(v int) Item { return Item(v) }
}
fn total(items List(Item)) int {
    var t = 0
    for it in items {
        t = t + it.get()
    }
    return t
}
fn main() {
    let xs = [Item.new(1), Item.new(2), Item.new(3)]
    print(f"total=${total(xs)}")
    print(f"idx1=${xs[1].get()}")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"total=6
idx1=2"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/99_idiom2/m10_pipe/pipe.case.ad` (`legacy.99_idiom2.m10_pipe`)
#[test]
fn p1297_vm_unmapped_m10_pipe_pipe_case() {
    let (stdout, val) = run_av_case(r#"// Plan 514 W5 探针 m10：管道算子 |> 四形态（VM 侧；AA2R 侧由 corpus g16 覆盖）
type Pipe10 {
    v int
    fn add(n int) Pipe10 { return Pipe10.new(.v + n) }
    fn get() int { return .v }
    static fn new(v int) Pipe10 { return Pipe10(v) }
}
fn main() {
    print(Pipe10.new(1) |> .add(2) |> .get())
    var x = Pipe10.new(5)
    |> .add(3)
    |> .add(10)
    print(x.get())
    print(x |> .v)
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"3
18
18"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/01_basics/003_str_upper/str_upper.case.ad` (`legacy.01_basics.003_str_upper`)
#[test]
fn p1297_vm_hold_c_003_str_upper_str_upper_case() {
    let (stdout, val) = run_av_case(r#"fn my_upper(s str) str {
    s.upper()
}

fn main() {
    print(my_upper("hello"))
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"HELLO"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/aavm2/001_smoke/smoke.case.ad` (`legacy.aavm2.001_smoke`)
#[test]
fn p1297_vm_hold_c_001_smoke_smoke_case() {
    let (stdout, val) = run_av_case(r#"// AAVM v2 runner 冒烟用例(plan-431 E2):占位 main。
// 432 起每个模块移植完成后,本目录用例逐步引用 auto/lib v2 的真实符号。
fn main() {
    print("aavm2 smoke ok")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"aavm2 smoke ok"#);
    let _ = val;
}

/// Legacy source: `crates/auto-lang/test/vm/aavm2/002_hello_compile/hello_compile.case.ad` (`legacy.aavm2.002_hello_compile`)
#[test]
fn p1297_vm_hold_c_002_hello_compile_hello_compile_case() {
    let (stdout, val) = run_av_case(r#"// plan-431 E3:a2r 编译对比 runner 的 Hello 级冒烟语料。
// 流程:transpile_rust → 临时 cargo 工程 → cargo build → 运行 → diff stdout。
fn main() {
    print("hello aavm2 compile")
}
"#, r#"program"#);
    assert_eq!(stdout.trim().replace("\r\n", "\n"), r#"hello aavm2 compile"#);
    let _ = val;
}
