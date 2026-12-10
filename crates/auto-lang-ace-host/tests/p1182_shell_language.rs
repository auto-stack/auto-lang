//! PLAN-1182 (T-01): a declared `fn main` and a top-level statement sequence
//! in one Auto source module.
//!
//! Shell scripts exit early with `return`, which the script form does not
//! allow at its top level, so they declare `fn main() { … }` and call it:
//! `fn main() { … }\n\nmain()`. The entry matrix (PLAN-862) refuses the two
//! entry forms together by name; on the Auto language face they now coexist:
//! the statement sequence is the entry and the declared `main` is an
//! ordinary function that keeps its name, signature and span.
//!
//! Pinned through the public lane the shell host uses (`run_shell_script`),
//! so the lane's own entry selection is under test:
//!   * the idiom runs; statements before and after the declaration run in
//!     source order, the call site included;
//!   * a declared `main` with parameters and a result is an ordinary
//!     function; `return` inside it returns to the caller;
//!   * a module with only the declaration still enters `main`;
//!   * diagnostics speak the user's own names — the script entry's reserved
//!     name never shows up in one.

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

fn success_stdout(report: &AceRunReport) -> String {
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "expected success, got {:?}",
        report.outcome
    );
    String::from_utf8_lossy(&report.console.as_ref().expect("console report").stdout).into_owned()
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

/// The idiom itself: the statement sequence enters and calls the declared
/// function.
#[test]
fn p1182_declared_main_and_top_level_statements_coexist() {
    let report = run("fn main() {\n    print(\"in main\")\n}\nmain()\nprint(\"after\")");
    assert_eq!(success_stdout(&report), "in main\nafter\n");
}

/// Statements between the declarations and the call, and after the call, run
/// in source order: the declaration is hoisted, the call runs where it is
/// written. (Declarations lead the module — a function written after the
/// first top-level statement is a nested item under the PLAN-1081 rule and
/// needs its annotations; that is not this case.)
#[test]
fn p1182_statements_around_the_call_run_in_source_order() {
    let report = run(concat!(
        "fn main() {\n    print(\"in main\")\n}\n",
        "fn twice(n int) int {\n    return n + n\n}\n",
        "print(\"first\")\n",
        "print(twice(21))\n",
        "main()\n",
        "var late = 2\n",
        "print(\"last \" + late.str())\n",
    ));
    assert_eq!(success_stdout(&report), "first\n42\nin main\nlast 2\n");
}

/// A declared `main` with parameters and a result is an ordinary function.
#[test]
fn p1182_declared_main_keeps_its_signature_as_an_ordinary_function() {
    let report = run("fn main(n int) int {\n    return n * 2\n}\nprint(main(21))");
    assert_eq!(success_stdout(&report), "42\n");
}

/// `return` inside the declared `main` returns to its caller, and the
/// statement sequence goes on.
#[test]
fn p1182_return_in_declared_main_returns_to_the_script() {
    let report = run(concat!(
        "fn main(stop bool) {\n",
        "    if stop { return }\n",
        "    print(\"not stopped\")\n",
        "}\n",
        "main(true)\n",
        "main(false)\n",
        "print(\"after\")\n",
    ));
    assert_eq!(success_stdout(&report), "not stopped\nafter\n");
}

/// With the declaration only (no top-level statement), `main` is still the
/// entry — the pre-existing form is unchanged.
#[test]
fn p1182_declaration_only_still_enters_main() {
    let report = run("fn helper() {\n    print(\"h\")\n}\nfn main() {\n    print(\"only main\")\n    helper()\n}");
    assert_eq!(success_stdout(&report), "only main\nh\n");
}

/// A diagnostic inside the declared `main` names the user's function and
/// the user's own names; the script entry's reserved name stays internal.
#[test]
fn p1182_diagnostics_keep_the_users_names() {
    let report = run("fn main() {\n    print(nope)\n}\nmain()");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.undefined"), "{where_}: {message}");
    assert!(message.contains("nope"), "{message}");
    assert!(
        !message.contains("__script__"),
        "the reserved entry name must not reach a diagnostic: {message}"
    );
}

/// Two declared `fn main` (neither the script) is still a duplicate.
#[test]
fn p1182_two_declared_main_are_still_a_duplicate() {
    let report = run("fn main() {\n    print(\"a\")\n}\nfn main() {\n    print(\"b\")\n}");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.duplicate"), "{where_}: {message}");
}

/// A host that echoes every command's last word followed by a newline —
/// enough to give `system` real text to thread.
struct EchoHost;

impl ShellHost for EchoHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        let word = cmd.rsplit(' ').next().unwrap_or(cmd).to_string();
        Ok(ShellRun {
            status: 0,
            stdout: format!("{word}\n").into_bytes(),
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }
}

fn run_with_host(source: &str, host: &mut dyn ShellHost) -> AceRunReport {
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
    run_shell_script(&request, host)
}

fn stdout_of(report: &AceRunReport) -> String {
    report
        .console
        .as_ref()
        .map(|c| String::from_utf8_lossy(&c.stdout).into_owned())
        .unwrap_or_default()
}

/// `exit` never comes back, so it is not a result value: a function whose
/// branches end in `print` or `exit` has no result and needs no annotation,
/// and the exit still ends the run with its own code.
#[test]
fn p1182_exit_is_not_a_result_value() {
    let report = run(concat!(
        "fn pick(ok bool) {\n",
        "    if ok { print(\"yes\"); return }\n",
        "    print(\"no\"); exit(2)\n",
        "}\n",
        "pick(true)\n",
        "print(\"after\")\n",
        "pick(false)\n",
        "print(\"unreachable\")\n",
    ));
    assert_eq!(stdout_of(&report), "yes\nafter\nno\n");
    match &report.outcome {
        AceOutcome::HostFailure { code, message } => {
            assert_eq!(code, "av.exit", "{message}");
        }
        other => panic!("exit must end the run, got {other:?}"),
    }
}

/// The text chain — host text, its methods, the list they produce — carries
/// a type, so a call site constrains an untyped parameter.
#[test]
fn p1182_text_chain_constrains_an_untyped_parameter() {
    let report = run_with_host(
        concat!(
            "fn run(m) { print(\"[\" + m + \"]\") }\n",
            "fn count(lines) { print(lines.len()) }\n",
            "fn first(parts) { print(parts[0]) }\n",
            "run(system(\"echo x\").trim())\n",
            "count(system(\"echo a\").lines())\n",
            "first(\"a,b\".split(\",\"))\n",
        ),
        &mut EchoHost,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(stdout_of(&report), "[x]\n1\na\n");
}

/// `Str.replace` is a method over the text standard library's `replace`
/// (already verified on every backend); its result is text for inference.
#[test]
fn p1182_str_replace_is_a_text_method() {
    let report = run(concat!(
        "fn swap(s) { print(s.replace(\"-\", \"_\")) }\n",
        "swap(\"a-b-c\")\n",
        "print(\"x.y\".replace(\".\", \"-\"))\n",
    ));
    assert_eq!(stdout_of(&report), "a_b_c\nx-y\n", "{:?}", report.outcome);
}

/// Texts compare lexicographically by code point in the script dialect: the
/// empty text sorts first, a prefix before its extension, equal texts are
/// neither `<` nor `>`, and the order is by code point (so an ASCII letter
/// sorts before a non-ASCII one).
#[test]
fn p1182_texts_compare_lexicographically() {
    let report = run(concat!(
        "fn verdict(a, b) {\n",
        "    if a < b { print(\"lt\") }\n",
        "    if a <= b { print(\"le\") }\n",
        "    if a > b { print(\"gt\") }\n",
        "    if a >= b { print(\"ge\") }\n",
        "    print(\"--\")\n",
        "}\n",
        "verdict(\"\", \"a\")\n",
        "verdict(\"ab\", \"abc\")\n",
        "verdict(\"same\", \"same\")\n",
        "verdict(\"b\", \"a\")\n",
        "verdict(\"z\", \"中\")\n",
    ));
    assert_eq!(
        stdout_of(&report),
        "lt\nle\n--\nlt\nle\n--\nle\nge\n--\ngt\nge\n--\nlt\nle\n--\n",
        "{:?}",
        report.outcome
    );
}

/// Ordinary Auto keeps its numeric-only comparison: two texts are a named
/// mismatch there.
#[test]
fn p1182_ordinary_auto_keeps_text_comparison_refused() {
    use ace_core::source::adapter::compile_language_source;
    let err = compile_language_source(
        "fn main() { if \"a\" < \"b\" { print(1) } }\nmain()",
        "p1182-cmp.at",
        &[],
    )
    .err()
    .unwrap_or_else(|| panic!("ordinary Auto must refuse text comparison"));
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "{err:?}"
    );
}

/// One untyped parameter fed by a literal and by host text: borrowed and
/// owned text both constrain it as text — the two call sites must not read
/// as a conflict, whichever comes first.
#[test]
fn p1182_mixed_text_arguments_do_not_conflict() {
    let show = "fn show(label, value) { print(label + \"=\" + value) }\n";
    for (calls, expected) in [
        (
            concat!(
                "show(\"literal\", \"lit\")\n",
                "show(\"host\", system(\"echo txt\").trim())\n"
            ),
            "literal=lit\nhost=txt\n",
        ),
        (
            concat!(
                "show(\"host\", system(\"echo txt\").trim())\n",
                "show(\"literal\", \"lit\")\n"
            ),
            "host=txt\nliteral=lit\n",
        ),
        // Owned host text with nothing between it and the parameter.
        (
            concat!(
                "show(\"host\", system(\"echo txt\"))\n",
                "show(\"literal\", \"lit\")\n"
            ),
            "host=txt\nliteral=lit\n",
        ),
    ] {
        let source = format!("{show}{calls}");
        let report = run_with_host(&source, &mut EchoHost);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "{:?}",
            report.outcome
        );
        assert_eq!(stdout_of(&report), expected);
    }
}

/// Nothing is guessed: a method whose result the binder does not type
/// keeps the parameter unconstrained, as before. (`find` is typed now — it
/// answers an optional — so the witness here is a method that still is not.)
#[test]
fn p1182_an_untyped_method_result_still_leaves_the_parameter_unconstrained() {
    let report = run("fn g(x) { print(x) }\ng(\"abc\".char_at(0))");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.inference"), "{where_}: {message}");
}

/// The script dialect takes text-and-number concatenation the way the legacy
/// VM does: `"n=" + 3` is text, on either side, and it is text for the
/// binder too (it flows on as text).
#[test]
fn p1182_script_dialect_concatenates_text_and_number() {
    let report = run(concat!(
        "fn labelled(label, count) { print(label + \":\" + count) }\n",
        "var n = 3\n",
        "var s Str = \"n=\" + n\n",
        "print(s)\n",
        "print(n + \"x\" + n + 1)\n",
        "labelled(\"count\", n + 1)\n",
    ));
    assert_eq!(
        stdout_of(&report),
        "n=3\n3x31\ncount:4\n",
        "{:?}",
        report.outcome
    );
}

/// The first regression for the Dyn-parameter line: one function that takes
/// a static argument and a dynamic one — adding the dynamic call, or swapping
/// the call order, leaves the static call's binding and result unchanged.
#[test]
fn p1182_static_and_dynamic_callers_of_one_function_agree() {
    let static_first = run_with_host(
        concat!(
            "fn show(label, value) { print(label + \"=\" + value) }
",
            "show(\"static\", \"lit\")
",
            "show(\"host\", system(\"echo dyn\").trim())
",
        ),
        &mut EchoHost,
    );
    let dynamic_first = run_with_host(
        concat!(
            "fn show(label, value) { print(label + \"=\" + value) }
",
            "show(\"host\", system(\"echo dyn\").trim())
",
            "show(\"static\", \"lit\")
",
        ),
        &mut EchoHost,
    );
    assert_eq!(
        stdout_of(&static_first),
        "static=lit
host=dyn
",
        "{:?}",
        static_first.outcome
    );
    assert_eq!(
        stdout_of(&dynamic_first),
        "host=dyn
static=lit
",
        "{:?}",
        dynamic_first.outcome
    );
    // The static call's own result is the same text either way.
    let only_static = run("fn show(label, value) { print(label + \"=\" + value) }
show(\"static\", \"lit\")");
    assert_eq!(
        stdout_of(&only_static),
        "static=lit
"
    );
}

/// A grafted library helper that happens to call a same-named function is not
/// a call of the user's function: one untyped function plus an annotated
/// library use must not make that function's parameter "conflict".
#[test]
fn p1182_grafted_library_calls_do_not_constrain_a_users_parameter() {
    let report = run(concat!(
        "fn f(line) { print(line) }
",
        "var xs List<Str> = List<Str>.new()
",
        "xs.push(\"x\")
",
        "f(\"a\")
",
        "print(xs.len())
",
    ));
    assert_eq!(
        stdout_of(&report),
        "a
1
",
        "{:?}",
        report.outcome
    );
}

/// Reading an element of a statically known list carries its type, so a call
/// site constrains an untyped parameter — by index and by `.get`.
#[test]
fn p1182_list_element_reads_carry_their_type() {
    let report = run(concat!(
        "fn show(v) { print(\"[\" + v + \"]\") }
",
        "var parts = \"a b\".split(\" \")
",
        "show(parts[0])
",
        "show(parts.get(1))
",
        "var literal = [\"x\", \"y\"]
",
        "show(literal.get(0))
",
    ));
    assert_eq!(
        stdout_of(&report),
        "[a]
[b]
[x]
",
        "{:?}",
        report.outcome
    );
}

/// A loop body or an `if` arm that ends in a print is not a return value: a
/// function that returns a value on its other paths keeps that value type.
#[test]
fn p1182_prints_in_loops_and_arms_are_not_return_values() {
    let report = run(concat!(
        "fn count_matches(text, needle) {
",
        "    if text.len() == 0 {
",
        "        print(\"empty\")
",
        "        return 0
",
        "    }
",
        "    var lines = text.lines()
",
        "    var shown = 0
",
        "    for l in lines {
",
        "        if shown >= 2 { break }
",
        "        if l.contains(needle) {
",
        "            print(\"  \" + l)
",
        "        }
",
        "        shown = shown + 1
",
        "    }
",
        "    return lines.len()
",
        "}
",
        "print(count_matches(\"a\nb\nc\", \"b\"))
",
        "print(count_matches(\"\", \"x\"))
",
    ));
    assert_eq!(
        stdout_of(&report),
        "  b
3
empty
0
",
        "{:?}",
        report.outcome
    );
}

/// `for l in <computed list>`: the list expression is evaluated once and
/// iterated, `continue` works in the body, and the loop variable carries
/// the element type — a call made in the body constrains its parameter.
#[test]
fn p1182_for_in_over_a_computed_list() {
    let report = run_with_host(
        concat!(
            "fn show(s) { print(\"[\" + s + \"]\") }\n",
            "for l in system(\"echo a,b,c\").split(\",\") {\n",
            "    if l == \"a\" { continue }\n",
            "    show(l)\n",
            "}\n",
            "var n = 0\n",
            "for i in 0..3 { n = n + i }\n",
            "print(\"sum=\" + n)\n",
        ),
        &mut EchoHost,
    );
    assert_eq!(
        stdout_of(&report),
        "[b]\n[c]\nsum=3\n",
        "{:?}",
        report.outcome
    );
}

/// An element of a list of owned text bound to a local — by a declaration
/// and by an assignment — is an ordinary value in the script dialect.
#[test]
fn p1182_element_bound_to_a_local_is_a_value() {
    let report = run_with_host(
        concat!(
            "var parts = (system(\"echo a\") + \" \" + system(\"echo b\")).split(\" \")\n",
            "var user = parts[0]\n",
            "print(user)\n",
            "user = parts[1]\n",
            "print(user + \"!\")\n",
        ),
        &mut EchoHost,
    );
    assert_eq!(stdout_of(&report), "a\nb!\n", "{:?}", report.outcome);
}

/// A host whose `shell_query` answers from a table: the structured result
/// of a pipeline, as the real shell hands it over (a JSON array).
struct RecordHost;

impl ShellHost for RecordHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        let body: &[u8] = match cmd {
            "emit" => br#"[{"name":"a","kind":"svc"},{"name":"b","kind":"web"},{"name":"c","kind":"svc"}]"#,
            "none" => b"[]",
            "object" => br#"{"name":"a"}"#,
            "mixed" => br#"[{"name":"a"},{"other":1}]"#,
            _ => b"",
        };
        Ok(ShellRun {
            status: 0,
            stdout: body.to_vec(),
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }
}

fn structured(query: &str, body: &str) -> String {
    format!(
        "var rows = shell_query(\"{query}\")\nvar n = 0\nfor r in rows {{\n    {body}\n    n = n + 1\n}}\nprint(\"count=\" + n)\n"
    )
}

/// The structured chain — `shell_query` → a dynamic list → field → filter →
/// print: the dynamic value iterates as the list it is, each element stays
/// dynamic, a field read flows on as text.
#[test]
fn p1182_a_dynamic_list_iterates() {
    let source = structured("emit", "if r.kind == \"svc\" { print(\"svc: \" + r.name) }");
    let report = run_with_host(&source, &mut RecordHost);
    assert_eq!(
        stdout_of(&report),
        "svc: a\nsvc: c\ncount=3\n",
        "{:?}",
        report.outcome
    );
}

/// An empty dynamic list runs the body zero times.
#[test]
fn p1182_an_empty_dynamic_list_runs_zero_rounds() {
    let report = run_with_host(
        &structured("none", "print(\"unreachable\")"),
        &mut RecordHost,
    );
    assert_eq!(stdout_of(&report), "count=0\n", "{:?}", report.outcome);
}

fn trap_code(report: &AceRunReport) -> String {
    match &report.outcome {
        AceOutcome::Diagnostic { stage, code, .. } => format!("{stage}/{code}"),
        other => panic!("expected a runtime trap, got {other:?}"),
    }
}

/// A dynamic value that is not a list does not iterate: the loop head is a
/// named runtime failure and nothing of the body ran.
#[test]
fn p1182_a_dynamic_non_list_does_not_iterate() {
    let report = run_with_host(
        &structured("object", "print(\"unreachable\")"),
        &mut RecordHost,
    );
    assert_eq!(trap_code(&report), "run/av.trap/DynTypeMismatch");
    assert_eq!(stdout_of(&report), "");
}

/// An element without the field is a named runtime failure at that read; the
/// rounds that completed before it keep their output, and the failing round
/// adds nothing.
#[test]
fn p1182_an_element_missing_the_field_traps_at_that_read() {
    let report = run_with_host(
        &structured("mixed", "print(\"row: \" + r.name)"),
        &mut RecordHost,
    );
    assert_eq!(trap_code(&report), "run/av.trap/ObjectMissing");
    assert_eq!(stdout_of(&report), "row: a\n");
}

/// A counting range whose bound is a variable or a parameter: the name right
/// before the block is the bound, not a record constructor.
#[test]
fn p1182_a_range_bound_may_be_a_variable() {
    let report = run(concat!(
        "fn sum_to(n) {\n",
        "    var total = 0\n",
        "    for i in 0..n {\n",
        "        total = total + i\n",
        "    }\n",
        "    print(\"sum=\" + total)\n",
        "}\n",
        "var limit = 3\n",
        "sum_to(limit)\n",
        "sum_to(4)\n",
        "for i in limit..5 {\n",
        "    print(\"from \" + i)\n",
        "}\n",
    ));
    assert_eq!(
        stdout_of(&report),
        "sum=3\nsum=6\nfrom 3\nfrom 4\n",
        "{:?}",
        report.outcome
    );
}

/// `var xs = List.new()` — an empty list with no type argument — takes its
/// element type from what the same function pushes into it.
#[test]
fn p1182_an_empty_list_takes_its_element_type_from_its_pushes() {
    let report = run(concat!(
        "fn fill(prefix) {\n",
        "    var names = List.new()\n",
        "    var sizes = List.new()\n",
        "    for i in 0..3 {\n",
        "        names.push(prefix + i)\n",
        "        sizes.push(i * 2)\n",
        "    }\n",
        "    print(names.len() + sizes.len())\n",
        "    print(names[1])\n",
        "}\n",
        "fill(\"id\")\n",
    ));
    assert_eq!(stdout_of(&report), "6\nid1\n", "{:?}", report.outcome);
}

/// Nothing is guessed for an empty list: one that is never pushed to, or
/// that receives more than one element type, keeps the named refusal.
#[test]
fn p1182_an_unconstrained_empty_list_is_still_refused() {
    for source in [
        "fn f() {\n    var xs = List.new()\n    print(xs.len())\n}\nf()",
        "fn g() {\n    var xs = List.new()\n    xs.push(\"a\")\n    xs.push(1)\n}\ng()",
    ] {
        let report = run(source);
        let (where_, message) = diagnostic(&report);
        assert!(
            where_.ends_with("/source.list-new-empty"),
            "{where_}: {message}"
        );
    }
}

/// Ordinary Auto source — compiled without the dialect capability — keeps
/// its rule: a mixed text/number `+` is a type mismatch. The same source
/// with the capability compiles.
#[test]
fn p1182_ordinary_auto_keeps_the_mixed_concatenation_mismatch() {
    use ace_core::source::adapter::compile_language_source;
    use auto_lang_ace_host::shell_bridge::SCRIPT_DIALECT_CAPABILITY;
    let src = "fn main() {\n    print(\"n=\" + 3)\n}\nmain()";
    let plain = compile_language_source(src, "p1182-plain.at", &[]);
    let err = plain
        .err()
        .unwrap_or_else(|| panic!("ordinary Auto must refuse the mixed `+`"));
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "{err:?}"
    );
    let script = compile_language_source(
        src,
        "p1182-script.at",
        &[SCRIPT_DIALECT_CAPABILITY.to_string()],
    );
    assert!(script.is_ok(), "with the dialect: {:?}", script.err());
}

/// A list filled in a loop and then read through a call: the element type of
/// `List.new()` comes from the pushes, and the read site feeds the callee's
/// untyped parameter — one pass cannot see both ends, so the completion pass
/// re-runs after the rewrite.
#[test]
fn p1182_a_pushed_element_type_reaches_a_later_call_site() {
    let report = run(concat!(
        "fn show(v) {\n    print(\"[\" + v + \"]\")\n}\n",
        "fn first_field(line) {\n",
        "    var fields = List.new()\n",
        "    for part in line.split(\" \") {\n",
        "        var trimmed = part.trim()\n",
        "        fields.push(trimmed.move)\n",
        "    }\n",
        "    show(fields.get(0))\n",
        "}\n",
        "first_field(\"a b\")\n",
    ));
    assert_eq!(success_stdout(&report), "[a]\n");
}

/// The same chain with the push written literally and one with an `if` arm
/// around the push (the collector walks both arms).
#[test]
fn p1182_a_literal_push_and_an_if_arm_both_constrain_the_element() {
    for source in [
        "fn show(v) {\n    print(\"[\" + v + \"]\")\n}\nfn f() {\n    var xs = List.new()\n    xs.push(\"a\")\n    show(xs.get(0))\n}\nf()",
        "fn show(v) {\n    print(\"[\" + v + \"]\")\n}\nfn f(line) {\n    var xs = List.new()\n    for p in line.split(\" \") {\n        var t = p.trim()\n        if t.len() > 0 { xs.push(t.move) }\n    }\n    show(xs.get(0))\n}\nf(\"a b\")",
    ] {
        let report = run(source);
        assert_eq!(success_stdout(&report), "[a]\n", "{source}");
    }
}

/// A call written inside `try` still constrains its callee — the walker
/// reaches `catch` and `finally` blocks too.
#[test]
fn p1182_a_call_inside_try_constrains_its_callee() {
    let report = run(concat!(
        "fn width_of(s) {\n    print(s.len())\n    return s.len()\n}\n",
        "fn f() {\n",
        "    try {\n        var n = width_of(\"abc\")\n        print(n)\n",
        "    } catch(e) {\n        print(\"caught \" + e)\n    }\n",
        "}\n",
        "f()\n",
    ));
    assert_eq!(success_stdout(&report), "3\n3\n");
}

/// PLAN-1182 (ruling 6): `for (k, v) in <map>` walks the container's own key
/// storage — insertion order — and reads the value at the same position. The
/// value face comes from the container's static type: an int map yields ints,
/// a text map yields text.
#[test]
fn p1182_a_map_iterates_in_insertion_order_with_both_bindings() {
    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_str(\"z\", \"1\")\n",
        "m.insert_str(\"a\", \"2\")\n",
        "m.insert_str(\"m\", \"3\")\n",
        "for (k, v) in m {\n    print(k + \"=\" + v)\n}\n",
    ));
    assert_eq!(success_stdout(&report), "z=1\na=2\nm=3\n");

    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_int(\"a\", 1)\n",
        "m.insert_int(\"b\", 2)\n",
        "for (k, v) in m {\n    print(k)\n    print(v)\n}\n",
    ));
    assert_eq!(success_stdout(&report), "a\n1\nb\n2\n");
}

/// Overwriting a key keeps its position; deleting and re-inserting moves it
/// to the end; an emptied map runs zero rounds.
#[test]
fn p1182_map_iteration_order_follows_the_storage() {
    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_str(\"z\", \"1\")\n",
        "m.insert_str(\"a\", \"2\")\n",
        "m.insert_str(\"z\", \"9\")\n",
        "for (k, v) in m {\n    print(k + \"=\" + v)\n}\n",
    ));
    assert_eq!(success_stdout(&report), "z=9\na=2\n");

    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_str(\"z\", \"1\")\n",
        "m.insert_str(\"a\", \"2\")\n",
        "m.remove(\"z\")\n",
        "m.insert_str(\"z\", \"3\")\n",
        "for (k, v) in m {\n    print(k + \"=\" + v)\n}\n",
    ));
    assert_eq!(success_stdout(&report), "a=2\nz=3\n");

    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_str(\"seed\", \"0\")\n",
        "m.remove(\"seed\")\n",
        "var rounds = 0\n",
        "for (k, v) in m {\n    rounds = rounds + 1\n}\n",
        "print(rounds)\n",
    ));
    assert_eq!(success_stdout(&report), "0\n");
}

/// The value binding is not pinned to text: the same form works over an int
/// map without naming `get_int` anywhere.
#[test]
fn p1182_a_map_value_keeps_its_static_face() {
    let report = run(concat!(
        "var m = HashMap.new()\n",
        "m.insert_int(\"a\", 40)\n",
        "m.insert_int(\"b\", 2)\n",
        "var total = 0\n",
        "for (k, v) in m {\n    total = total + v\n}\n",
        "print(total)\n",
    ));
    assert_eq!(success_stdout(&report), "42\n");
}

/// A plain list still iterates with one binding; the pair form is not the
/// only shape and does not steal it.
#[test]
fn p1182_plain_list_iteration_is_unchanged() {
    let report = run(concat!(
        "var xs = List.new()\n",
        "xs.push(\"a\")\n",
        "xs.push(\"b\")\n",
        "for x in xs {\n    print(x)\n}\n",
    ));
    assert_eq!(success_stdout(&report), "a\nb\n");
}

/// A pair form over something that is not a map is refused by name, and a
/// map whose value face is unknown is refused too (nothing is guessed).
#[test]
fn p1182_pair_iteration_names_its_refusals() {
    let report = run("var xs = List.new()\nxs.push(\"a\")\nfor (k, v) in xs {\n    print(k)\n}");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.iterate-scrutinee"), "{where_}: {message}");

    let report = run("var m = HashMap.new()\nfor (k, v) in m {\n    print(k)\n}");
    let (where_, message) = diagnostic(&report);
    assert!(where_.ends_with("/source.map-face-unknown"), "{where_}: {message}");
}

/// A host that answers one query with two rows — `shell_query` goes through
/// the host, so these cases cannot use `NoHost`.
struct TwoRowHost;

impl ShellHost for TwoRowHost {
    fn run(&mut self, _cmd: &str) -> Result<ShellRun, ShellHostError> {
        Ok(ShellRun {
            stdout: b"[{\"n\":1},{\"n\":2}]".to_vec(),
            stderr: Vec::new(),
            status: 0,
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }
}

fn run_with(host: &mut dyn ShellHost, source: &str) -> AceRunReport {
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
    run_shell_script(&request, host)
}

/// PLAN-984 (B-SHELL): `shell_query` hands back an erased list, so its shape
/// is not in the static type — but `.len()` is a shape-agnostic read a list
/// answers either way. The value crosses into `List<Dyn>` through the checked
/// cast, so a non-list is that cast's own runtime failure.
#[test]
fn p1182_a_dynamic_value_answers_its_length() {
    let report = run_with(
        &mut TwoRowHost,
        concat!(
            "fn main() {
",
            "    var rows = shell_query(\"query rows\")
",
            "    print(rows.len())
",
            "}
",
            "main()
",
        ),
    );
    assert_eq!(success_stdout(&report), "2
");
}

/// A field name still means nothing without the row schema: reading one stays
/// a named rejection rather than a guess.
#[test]
fn p1182_a_dynamic_row_member_read_stays_refused() {
    let report = run_with(
        &mut TwoRowHost,
        concat!(
            "fn main() {
",
            "    var rows = shell_query(\"query rows\")
",
            "    for r in rows {
        print(r.size)
    }
",
            "}
",
            "main()
",
        ),
    );
    match &report.outcome {
        AceOutcome::Diagnostic { code, .. } => {
            assert!(
                code == "source.console-argument" || code == "source.undefined",
                "{code}"
            );
        }
        other => panic!("expected a named refusal, got {other:?}"),
    }
}

/// PLAN-984 (B-SHELL): the list predicate scripts reach for — `is_empty()` is
/// `len == 0` spelled as a boolean.
#[test]
fn p1182_a_list_answers_is_empty() {
    let report = run(concat!(
        "fn main() {\n",
        "    var xs = List.new()\n",
        "    print(xs.is_empty())\n",
        "    xs.push(\"a\")\n",
        "    print(xs.is_empty())\n",
        "}\n",
        "main()\n",
    ));
    assert_eq!(success_stdout(&report), "true\nfalse\n");
}

/// A text slice carries the element type of its source, so a value pushed
/// from one reaches the list's element type (`sub` and `find` are typed).
#[test]
fn p1182_a_text_slice_and_a_find_are_typed() {
    let report = run(concat!(
        "fn show(v) {\n    print(\"[\" + v + \"]\")\n}\n",
        "fn f() {\n",
        "    var xs = List.new()\n",
        "    var s = \"abcdef\"\n",
        "    var t = s.sub(0, 2)\n",
        "    xs.push(t.move)\n",
        "    show(xs.get(0))\n",
        "}\n",
        "f()\n",
    ));
    assert_eq!(success_stdout(&report), "[ab]\n");

    let report = run(concat!(
        "fn main() {\n",
        "    var hit = -1\n",
        "    is \"abcdef\".find(\"cd\") {\n",
        "        Some(i) -> { hit = i }\n",
        "        None -> { hit = -1 }\n",
        "    }\n",
        "    print(hit)\n",
        "    is \"abcdef\".find(\"zz\") {\n",
        "        Some(i) -> { hit = i }\n",
        "        None -> { hit = -1 }\n",
        "    }\n",
        "    print(hit)\n",
        "}\n",
        "main()\n",
    ));
    assert_eq!(success_stdout(&report), "2\n-1\n");
}
