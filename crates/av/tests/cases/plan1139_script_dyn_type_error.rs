//! PLAN-1139 T-05b (AC-05, spec delta SD-04): the auto-script lane's
//! Python-compatible dynamic type error.
//!
//! 2026-11-25 user ruling: a dynamic type mismatch in the ordinary AV
//! arithmetic face becomes a CATCHABLE language error whose text follows
//! Python (`TypeError: unsupported operand type(s) for <op>: '<L>' and '<R>'`),
//! so the language corpus case `av.parity.1084.boxed-nil-arithmetic-script-catch`
//! (`values.missing + 1` with `null`, catch returns 42) passes through the
//! real source entry.
//!
//! The lane is selected by the module path (`.as` = auto-script, the same
//! rule the case contract uses); plain `.at` AV keeps the frozen
//! `av.trap.dyn-type` behaviour. The guard must run BEFORE the PLAN-117
//! single-side `Dyn` coercion, otherwise the operand is already taken to
//! `i32` and the guard can never see a `Dyn`.
//!
//! Boundary recorded in SD-04: the exact Python text is produced for the
//! `nil` (Python `NoneType`) operand. A non-nil dynamic mismatch (e.g. a
//! boxed string in an `int` arithmetic slot) still ends as the frozen
//! `av.trap.dyn-type`; naming those types needs a runtime dyn-type-name
//! branch and is a named follow-up, not silently claimed here.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, LanguageErrorKind, TrapKind, Value};
use ace_av_core::mir::MirModule;
use ace_core::source::adapter::compile_language_source_with;

fn lower(source: &str, path: &str) -> MirModule {
    let caps: Vec<String> = Vec::new();
    let checked = match compile_language_source_with(source, path, &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, path, &caps)
    }) {
        Ok(c) => c,
        Err(ds) => panic!("compile {path}: {ds:?}; SRC={source}"),
    };
    ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0).expect("lower to MIR")
}

fn load(mir: &MirModule) -> LoadedModule {
    ace_av_core::verify_mir(mir).expect("verify MIR");
    let abc = encode_abc(mir).expect("encode ABC");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit ABC")
}

fn run(source: &str, path: &str) -> (ExecOutcome, ExecTrace) {
    let loaded = load(&lower(source, path));
    let mut capture = ace_av::console_host::ConsoleCapture::default();
    execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut capture,
    )
}

fn success_i32(source: &str, path: &str) -> (i32, ExecTrace) {
    let (outcome, trace) = run(source, path);
    match outcome {
        ExecOutcome::Success {
            value: Value::I32(v), ..
        } => (v, trace),
        other => panic!("expected success i32, got {other:?}; SRC={source}"),
    }
}

/// A program whose catch compares the error text to `want` and returns 42 on
/// a match, 7 otherwise; `expr` is the arithmetic under test.
fn catch_program(expr: &str, want: &str) -> String {
    format!(
        "fn main() int {{\n    let values = {{ missing: null, amount: 1 }}\n    try {{\n        return {expr}\n    }} catch err {{\n        if err == \"{want}\" {{ return 42 }}\n        return 7\n    }}\n    return 0\n}}\n"
    )
}

/// The ruling's oracle: the Python text for `null <op> int` is catchable and
/// the catch sees it verbatim; the trace records one handled language error.
#[test]
fn plan1139_t05b_nil_arithmetic_is_a_catchable_python_type_error() {
    let cases = [
        ("values.missing + 1", "TypeError: unsupported operand type(s) for +: 'NoneType' and 'int'"),
        ("values.missing - 1", "TypeError: unsupported operand type(s) for -: 'NoneType' and 'int'"),
        ("values.missing * 2", "TypeError: unsupported operand type(s) for *: 'NoneType' and 'int'"),
        ("values.missing / 2", "TypeError: unsupported operand type(s) for /: 'NoneType' and 'int'"),
        ("values.missing % 2", "TypeError: unsupported operand type(s) for %: 'NoneType' and 'int'"),
        ("1 + values.missing", "TypeError: unsupported operand type(s) for +: 'int' and 'NoneType'"),
    ];
    for (expr, want) in cases {
        let (code, trace) = success_i32(&catch_program(expr, want), "dyn.as");
        assert_eq!(code, 42, "{expr}: catch saw {want}");
        assert_eq!(trace.handled_language_errors, 1, "{expr}");
        let origin = trace.last_language_error.expect("origin recorded");
        assert_eq!(origin.kind, LanguageErrorKind::Explicit, "{expr}");
        assert!(origin.span.is_some());
    }
}

/// Uncaught, the same operation is a language error (not a bare trap): the
/// program fails with the Python text.
#[test]
fn plan1139_t05b_uncaught_nil_arithmetic_reports_the_python_text() {
    let source = "fn main() int {\n    let values = { missing: null, amount: 1 }\n    return values.missing + 1\n}\n";
    let (outcome, trace) = run(source, "dyn.as");
    match outcome {
        ExecOutcome::Error { message, span } => {
            assert_eq!(
                message,
                "TypeError: unsupported operand type(s) for +: 'NoneType' and 'int'"
            );
            assert!(span.is_some());
        }
        other => panic!("expected an uncaught language error, got {other:?}"),
    }
    assert_eq!(trace.handled_language_errors, 0);
    assert_eq!(
        trace.last_language_error.map(|o| o.kind),
        Some(LanguageErrorKind::Explicit)
    );
}

/// The plain `.at` AV face keeps the frozen trap: the Python-script lane is
/// selected by the module path, and widening the ordinary face is not part of
/// this plan.
#[test]
fn plan1139_t05b_plain_av_keeps_the_dyn_type_trap() {
    let source = "fn main() int {\n    let values = { missing: null, amount: 1 }\n    return values.missing + 1\n}\n";
    let (outcome, trace) = run(source, "dyn.at");
    match outcome {
        ExecOutcome::Trap { kind, .. } => assert_eq!(kind, TrapKind::DynTypeMismatch),
        other => panic!("expected the frozen dyn-type trap, got {other:?}"),
    }
    assert_eq!(trace.handled_language_errors, 0);
}

/// The successfully-typed operations are untouched: `1 + 2` in the script
/// lane still computes, and a nil operand in `==`/`!=` (the null check) still
/// compares instead of raising.
#[test]
fn plan1139_t05b_script_lane_keeps_typed_arithmetic_and_null_compare() {
    let source = "fn main() int {\n    let values = { missing: null, amount: 1 }\n    var code = 0\n    if values.amount + 1 == 2 { code = code + 10 }\n    if values.missing == null { code = code + 5 }\n    if values.missing != null { code = code + 100 }\n    return code\n}\n";
    let (code, trace) = success_i32(source, "dyn.as");
    assert_eq!(code, 15);
    assert_eq!(trace.handled_language_errors, 0);
}
