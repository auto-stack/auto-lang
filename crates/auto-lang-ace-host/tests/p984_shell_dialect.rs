//! PLAN-984 (B-SHELL): the shell script dialect on the Auto source profile.
//!
//! The shell scripts in the wild exit a function early with a bare
//! `return` (`fn main() { … if bad { print(usage); return } … }`) and loop
//! with plain `while`. Before this batch the shared grammar had no
//! valueless `return`: the bare form was a parse error, and the error
//! walker re-labelled it as a missing return-type annotation (35 of the 36
//! example scripts died on it). `while` was a named refusal on this face.
//!
//! Contract pinned here, through the same public lane the shell host uses:
//!   * a bare `return` returns Unit; a function whose returns are all bare
//!     is a function with no result (no annotation needed);
//!   * a bare `return` mixed with a value return keeps the named
//!     conflicting-return-types rejection (the profile is statically typed);
//!   * a bare `return` in a function that declares a result type is a named
//!     mismatch, never a silent zero;
//!   * `return <expr>` is unchanged, and a script's top level still refuses
//!     `return` by name;
//!   * plain `while` loops exactly like the conditional `for` (L-26), with
//!     `break`, `continue` and a bare `return` leaving the loop. The narrow
//!     faces keep refusing `while`
//!     (`core/tests/cases/scalar_source.rs`).

#![cfg(windows)]

use auto_lang_ace_host::shell_bridge::{run_shell_script, ShellHost, ShellHostError, ShellRun};
use auto_host_runtime::{AceOutcome, AceRequest, AceRunReport};

/// A host that answers nothing: these scripts make no host call, so any
/// call reaching it is a failure of the test's own premise.
struct NoHost;

impl ShellHost for NoHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        panic!("no host call expected, got `{cmd}`")
    }

    fn last_status(&mut self) -> i32 {
        panic!("no host call expected")
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError> {
        panic!("no host call expected, got `export {key}={value}`")
    }
}

fn run(source: &str) -> AceRunReport {
    let request = AceRequest {
        source,
        entry_def_id: "d_main",
        capabilities: &[],
        grants: &[],
        provider: None,
        wall: None,
        cancel: None,
        console: true,
        args: &[],
        input: None,
    };
    run_shell_script(&request, &mut NoHost)
}

fn stdout(report: &AceRunReport) -> String {
    String::from_utf8_lossy(&report.console.as_ref().expect("console report").stdout).into_owned()
}

fn success_stdout(report: &AceRunReport) -> String {
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected success, got {:?}",
        report.outcome
    );
    stdout(report)
}

fn diagnostic(report: &AceRunReport) -> (String, String) {
    match &report.outcome {
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            ..
        } => (format!("{stage}/{code}"), message.clone()),
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

/// An early bare `return` inside a conditional: the statements after it do
/// not run for that call, and do run when the branch is not taken.
#[test]
fn p984_bare_return_exits_an_unannotated_function() {
    let report = run(concat!(
        "fn flag(ok bool) { if ok { print(\"yes\"); return }\n",
        "print(\"no\") }\n",
        "flag(true)\n",
        "flag(false)",
    ));
    assert_eq!(success_stdout(&report), "yes\nno\n");
}

/// The bare form on its own line, followed by another statement.
#[test]
fn p984_bare_return_on_its_own_line() {
    let report = run("fn f() { return }\nf()\nprint(\"after\")");
    assert_eq!(success_stdout(&report), "after\n");
}

/// A bare `return` and a value return in one body is the existing named
/// conflict — the bare form is Unit, not "anything".
#[test]
fn p984_bare_return_mixed_with_a_value_return_is_a_named_conflict() {
    let report = run("fn f(n int) { if n == 0 { return }\nreturn n }\nprint(f(3))");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.inference"), "{where_}: {message}");
    assert!(
        message.contains("conflicting return types") && message.contains("bVoid"),
        "{message}"
    );
    assert!(
        report.console.as_ref().is_none_or(|c| c.stdout.is_empty()),
        "a diagnosed script prints nothing"
    );
}

/// A bare `return` where the signature promises a value is a named
/// mismatch.
#[test]
fn p984_bare_return_in_a_function_with_a_result_is_a_named_mismatch() {
    let report = run("fn f() int { return }\nprint(f())");
    let (where_, message) = diagnostic(&report);
    assert!(
        where_.ends_with("/source.type-mismatch"),
        "{where_}: {message}"
    );
    assert!(message.contains("valueless `return`"), "{message}");
}

/// `return <expr>` is unchanged, bare or annotated alike.
#[test]
fn p984_value_return_is_unchanged() {
    let annotated = run("fn f() int { return 7 }\nprint(f())");
    assert_eq!(success_stdout(&annotated), "7\n");

    let inferred = run("fn f(n int) { if n > 1 { return n * 10 }\nreturn n }\nprint(f(4))");
    assert_eq!(success_stdout(&inferred), "40\n");
}

/// The script's top level still refuses `return` by name (a script's result
/// is its trailing expression).
#[test]
fn p984_a_bare_return_at_the_script_top_level_is_refused_by_name() {
    let report = run("print(\"a\")\nreturn\nprint(\"b\")");
    let (where_, message) = diagnostic(&report);
    assert_eq!(where_, "text/source.entry-top-return", "{message}");
}

/// One counting loop, spelled with `while` and with the conditional `for`:
/// `continue` skips one round, `break` leaves early, both agree. Rounds
/// i = 1, 2, 3, 4, 5: 2 is skipped, 5 breaks, so 1 + 3 + 4 = 8.
fn counting_loop(head: &str) -> String {
    format!(
        "var i = 0\nvar total = 0\n{head} i < 5 {{\n    i = i + 1\n    if i == 2 {{ continue }}\n    if i == 5 {{ break }}\n    total = total + i\n}}\nprint(total)"
    )
}

#[test]
fn p984_while_loops_like_the_conditional_for() {
    let for_loop = success_stdout(&run(&counting_loop("for")));
    let while_loop = success_stdout(&run(&counting_loop("while")));
    assert_eq!(for_loop, "8\n");
    assert_eq!(while_loop, "8\n", "`while` and `for <cond>` must agree");
}

/// A zero-trip `while` body never runs; the condition is re-read per round.
#[test]
fn p984_while_re_evaluates_its_condition_each_round() {
    let report = run("var i = 3\nvar rounds = 0\nwhile i < 3 {\n    rounds = rounds + 1\n}\nwhile i > 0 {\n    i = i - 1\n    rounds = rounds + 1\n}\nprint(rounds)");
    assert_eq!(success_stdout(&report), "3\n");
}

/// A bare `return` inside a `while` leaves the loop and the function.
#[test]
fn p984_bare_return_inside_a_while_leaves_the_loop() {
    let report = run(concat!(
        "fn first_over(limit int) {\n",
        "    var i = 0\n",
        "    while true {\n",
        "        i = i + 1\n",
        "        if i > limit { print(\"done\"); return }\n",
        "    }\n",
        "}\n",
        "first_over(3)\n",
        "print(\"after\")",
    ));
    assert_eq!(success_stdout(&report), "done\nafter\n");
}
