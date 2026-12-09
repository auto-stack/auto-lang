//! PLAN-1297 Phase 2: High-value semantic and negative behavioral
//! regressions harvested from legacy `crates/auto-lang/src/tests/` and
//! `crates/auto-lang-core/src/vm/` suites into ACE (`ace-av`), with zero
//! legacy `auto_lang_core::{vm,trans,interpreter}` dependencies.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::verify_mir;
use ace_core::source::adapter::compile_language_source_with;
use ace_core::source::compile_language_source;

fn eval_i32(src: &str) -> i32 {
    let caps: Vec<String> = Vec::new();
    let compiled = compile_language_source_with(src, "sem_1297.at", &caps, |p| {
        ace_source_query::instances::instantiate_auto_program(p, "sem_1297.at", &caps)
    })
    .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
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
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        other => panic!("expected Success(I32), got {other:?}"),
    }
}

fn eval_stdout(src: &str) -> String {
    let caps: Vec<String> = Vec::new();
    let compiled = compile_language_source_with(src, "sem_1297.at", &caps, |p| {
        ace_source_query::instances::instantiate_auto_program(p, "sem_1297.at", &caps)
    })
    .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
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
    match out {
        ExecOutcome::Success { .. } => String::from_utf8_lossy(&cap.stdout).into_owned(),
        other => panic!("expected Success, got {other:?}"),
    }
}

fn expect_compile_diag(src: &str) -> String {
    match compile_language_source(src, "sem_neg_1297.at", &[]) {
        Ok(_) => panic!("expected compile diagnostic for:\n{src}"),
        Err(ds) => ds[0].code.to_string(),
    }
}

// ---- 1. Field access & mutation (`field_access_tests.rs`) ----

#[test]
fn p1297_sem_field_access_basic_and_no_move() {
    let src = r#"
type Point {
    x int
    y int
}
fn main() int {
    let p = Point { x: 10, y: 32 }
    return p.x + p.y + p.x - 10
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_field_mutation_and_nested_records() {
    let src = r#"
type Inner {
    val int
}
type Outer {
    inner Inner
    bonus int
}
fn main() int {
    var o = Outer { inner: Inner { val: 20 }, bonus: 5 }
    o.inner.val = 37
    return o.inner.val + o.bonus
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_method_on_record_with_args() {
    let src = r#"
type Acc {
    total int
    fn add(v int) int {
        return self.total + v
    }
}
fn main() int {
    let a = Acc { total: 15 }
    return a.add(27)
}
"#;
    assert_eq!(eval_i32(src), 42);
}

// ---- 2. Immutable assignment & ownership (`immutable_assign_920.rs`, `ownership_tests.rs`, `plan667_memory_safety_tests.rs`) ----

#[test]
fn p1297_sem_immutable_let_reassignment_rejected() {
    let code = expect_compile_diag("fn main() int {\n    let x = 10\n    x = 20\n    return x\n}");
    assert!(!code.is_empty(), "expected non-empty diagnostic code");
}

#[test]
fn p1297_sem_immutable_param_reassignment_rejected() {
    let code = expect_compile_diag("fn f(x int) int {\n    x = 99\n    return x\n}\nfn main() int { return f(1) }");
    assert!(!code.is_empty());
}

#[test]
fn p1297_sem_var_allows_reassignment_and_compound_update() {
    let src = r#"
fn main() int {
    var x = 10
    x = x + 12
    x += 20
    return x
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_type_mismatch_assignment_rejected() {
    let code = expect_compile_diag(r#"
fn main() int {
    let x int = "wrong_type"
    return x
}
"#);
    assert!(!code.is_empty());
}

// ---- 3. Known VM limits & scalar method chains (`tests_known_limits.rs`) ----

#[test]
fn p1297_sem_list_len_and_str_method_chain() {
    let src = r#"
fn main() {
    let l = [10, 20, 30]
    print(l.len().str())
}
"#;
    assert_eq!(eval_stdout(src).trim(), "3");
}

#[test]
fn p1297_sem_compound_struct_return_and_field_read() {
    let src = r#"
type Pair {
    a int
    b int
}
fn make_pair(x int, y int) Pair {
    return Pair { a: x, b: y }
}
fn main() int {
    let p = make_pair(19, 23)
    return p.a + p.b
}
"#;
    assert_eq!(eval_i32(src), 42);
}

// ---- 4. String hazards, FStr interpolation, UTF-8 (`tests_json_hazards.rs`, `dstr_tests.rs`, `string_tests.rs`) ----

#[test]
fn p1297_sem_string_equality_in_if_and_loop() {
    let src = r#"
fn main() int {
    let a = "hello world"
    let b = "hello " + "world"
    var hits = 0
    for i in 0..5 {
        if a == b {
            hits += 1
        }
    }
    return hits
}
"#;
    assert_eq!(eval_i32(src), 5);
}

#[test]
fn p1297_sem_string_trim_and_contains() {
    let src = r#"
fn main() {
    let s = "  auto-lang  "
    let t = s.trim()
    print(t)
    print(t.contains("lang"))
}
"#;
    assert_eq!(eval_stdout(src).trim().replace("\r\n", "\n"), "auto-lang\ntrue");
}

#[test]
fn p1297_sem_fstr_interpolation_expressions() {
    let src = r#"
fn main() {
    let x = 6
    let y = 7
    print(f"prod=${x * y}")
}
"#;
    assert_eq!(eval_stdout(src).trim(), "prod=42");
}

#[test]
fn p1297_sem_loop_string_accumulation_zero_leak() {
    let src = r#"
fn main() int {
    var acc = ""
    for i in 0..10 {
        acc = acc + "x"
    }
    return acc.len()
}
"#;
    assert_eq!(eval_i32(src), 10);
}

// ---- 5. Collections & HOF (`list_tests.rs`, `tests_collections.rs`) ----

#[test]
fn p1297_sem_list_push_pop_and_indexing() {
    let src = r#"
fn main() int {
    var xs = [1, 2, 3]
    xs.push(4)
    xs.push(5)
    let last = xs.pop()
    return xs.len() * 10 + last.unwrap_or(0) - 3
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_list_map_filter_reduce() {
    let src = r#"
fn main() int {
    let xs = [1, 2, 3, 4, 5, 6]
    let sum = xs.filter((x int) => x % 2 == 0).map((x int) => x * 2).reduce(0, (acc int, x int) => acc + x)
    return sum
}
"#;
    assert_eq!(eval_i32(src), 24);
}

// ---- 6. Option / Result / Pattern matching (`may_tests.rs`, `phase3_tests.rs`) ----

#[test]
fn p1297_sem_option_some_none_and_coalesce() {
    let src = r#"
fn maybe(flag bool) ?int {
    if flag { return Some(42) }
    return None
}
fn main() int {
    let a = maybe(true) ?? 0
    let b = maybe(false) ?? 10
    return a + b - 10
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_is_pattern_literal_and_binding() {
    let src = r#"
fn classify(n int) int {
    return is n {
        0 => 100
        1 => 200
        _ => n + 10
    }
}
fn main() int {
    return classify(0) + classify(1) + classify(32) - 300
}
"#;
    assert_eq!(eval_i32(src), 42);
}

// ---- 7. Control flow, recursion & closures (`phase3_tests.rs`, `tests_closures_borrow_check.rs`) ----

#[test]
fn p1297_sem_recursive_fibonacci() {
    let src = r#"
fn fib(n int) int {
    if n <= 1 { return n }
    return fib(n - 1) + fib(n - 2)
}
fn main() int {
    return fib(9) + 8
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_closure_captures_scalar_and_executes() {
    let src = r#"
fn apply(f fn(int) int, x int) int {
    return f(x)
}
fn main() int {
    let base = 12
    return apply((v int) => v + base, 30)
}
"#;
    assert_eq!(eval_i32(src), 42);
}

// ---- 8. Arithmetic, wide types & geometry (`tests_chart_geometry.rs`) ----

#[test]
fn p1297_sem_integer_truncation_and_modulo() {
    let src = r#"
fn main() int {
    let a = -7 / 2
    let b = -7 % 2
    if a == -3 && b == -1 { return 42 }
    return 0
}
"#;
    assert_eq!(eval_i32(src), 42);
}

#[test]
fn p1297_sem_min_max_over_records() {
    let src = r#"
type Sample { v int }
fn main() int {
    let xs = [Sample { v: 12 }, Sample { v: 42 }, Sample { v: 7 }]
    var mx = xs[0].v
    for s in xs {
        if s.v > mx { mx = s.v }
    }
    return mx
}
"#;
    assert_eq!(eval_i32(src), 42);
}

// ---- 9. Parser / expression depth budget (`tests_parser_stack.rs`) ----

#[test]
fn p1297_sem_deep_nested_expression_within_budget() {
    let mut expr = "0".to_string();
    for i in 1..=20 {
        expr = format!("({expr} + {i})");
    }
    let src = format!("fn main() int {{ return {expr} }}");
    assert_eq!(eval_i32(&src), 210);
}

#[test]
fn p1297_sem_rc_scope_overwrite_zero_arena_leak() {
    let src = r#"
fn main() int {
    var s = "alpha"
    s = "beta"
    s = "gamma-delta"
    return s.len()
}
"#;
    assert_eq!(eval_i32(src), 11);
}
