//! PLAN-1157 (T-03): the state-carry builtins through the public bridge — a
//! real embedding host carrying a table across several `run_shell_script`
//! calls, over the two public crates only. Each case names the plan row it
//! closes (PLAN-1157 §6); the host is scripted, so the oracle is the call
//! sequence, the table, the console report and the terminal outcome.

#![cfg(windows)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

use auto_lang_ace_host::shell_bridge::{
    run_shell_script, ShellHost, ShellHostError, ShellRun, StateValue, NO_STATE_CARRY,
};
use auto_host_runtime::{AceOutcome, AceRequest, AceRunReport};

const ROWS: &str = r#"[{"name":"a.txt","n":3},{"name":"b.txt","n":4}]"#;

/// An embedding host with a carry table. Every saved value is kept as JSON
/// text — what `load` hands back — and every call is logged.
struct CarryHost {
    calls: RefCell<Vec<String>>,
    saves: RefCell<Vec<(String, StateValue)>>,
    table: RefCell<HashMap<String, String>>,
    /// What `run` answers; `run` is not logged in `calls` (the lane's own
    /// calls are what the cases count), but in `runs`.
    stdout: Vec<u8>,
    runs: RefCell<Vec<String>>,
}

fn json_of(value: &StateValue) -> String {
    match value {
        StateValue::Text(text) => format!("\"{text}\""),
        StateValue::Int(int) => int.to_string(),
        StateValue::Bool(true) => "true".to_string(),
        StateValue::Bool(false) => "false".to_string(),
        StateValue::Float(float) if float.fract() == 0.0 => format!("{float:.1}"),
        StateValue::Float(float) => float.to_string(),
        StateValue::Records(json) => json.clone(),
    }
}

impl CarryHost {
    fn new() -> Self {
        CarryHost {
            calls: RefCell::new(Vec::new()),
            saves: RefCell::new(Vec::new()),
            table: RefCell::new(HashMap::new()),
            stdout: b"x\n".to_vec(),
            runs: RefCell::new(Vec::new()),
        }
    }

    /// A host whose `run` answers with `stdout`.
    fn serving(stdout: &[u8]) -> Self {
        CarryHost {
            stdout: stdout.to_vec(),
            ..Self::new()
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl ShellHost for CarryHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        self.runs.borrow_mut().push(format!("run {cmd}"));
        Ok(ShellRun {
            status: 0,
            stdout: self.stdout.clone(),
            stderr: Vec::new(),
        })
    }

    fn query(&mut self, _cmd: &str) -> Result<String, ShellHostError> {
        Ok(ROWS.to_string())
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }

    fn save(&mut self, key: &str, value: StateValue) -> Result<(), ShellHostError> {
        self.calls.borrow_mut().push(format!("save {key}"));
        self.saves
            .borrow_mut()
            .push((key.to_string(), value.clone()));
        self.table
            .borrow_mut()
            .insert(key.to_string(), json_of(&value));
        Ok(())
    }

    fn load(&mut self, key: &str) -> Result<String, ShellHostError> {
        self.calls.borrow_mut().push(format!("load {key}"));
        self.table
            .borrow()
            .get(key)
            .cloned()
            .ok_or_else(|| ShellHostError::Failed(format!("nothing saved under `{key}`")))
    }
}

/// The PLAN-1150 surface only: `save` and `load` keep their defaults.
struct PlainHost;

impl ShellHost for PlainHost {
    fn run(&mut self, _cmd: &str) -> Result<ShellRun, ShellHostError> {
        Ok(ShellRun {
            status: 0,
            stdout: Vec::new(),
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

/// A host whose `save` starts a nested run that reads the table again.
struct ReenteringHost {
    inner: RefCell<Option<String>>,
}

impl ShellHost for ReenteringHost {
    fn run(&mut self, _cmd: &str) -> Result<ShellRun, ShellHostError> {
        Ok(ShellRun {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }

    fn save(&mut self, _key: &str, _value: StateValue) -> Result<(), ShellHostError> {
        let request = request("var n = state_load_int(\"k\")", None);
        let report = run_shell_script(&request, self);
        *self.inner.borrow_mut() = Some(format!("{:?}", report.outcome));
        Ok(())
    }
}

fn request<'a>(source: &'a str, cancel: Option<&'a AtomicBool>) -> AceRequest<'a> {
    AceRequest {
        source,
        entry_def_id: "d_main",
        capabilities: &[],
        grants: &[],
        provider: None,
        wall: None,
        cancel,
        console: true,
        args: &[],
        input: None,
    }
}

fn stdout_of(report: &AceRunReport) -> String {
    report
        .console
        .as_ref()
        .map(|c| String::from_utf8_lossy(&c.stdout).into_owned())
        .unwrap_or_default()
}

fn message_of(report: &AceRunReport) -> (String, String, String) {
    match &report.outcome {
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            ..
        } => (stage.clone(), code.clone(), message.clone()),
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

/// V-03 / V-04: records and scalars survive to later runs with their
/// members readable and their static types restored.
#[test]
fn v03_v04_state_crosses_three_runs_through_the_public_entry() {
    let mut host = CarryHost::new();
    let first = run_shell_script(
        &request(
            r#"var rows = shell_query("ls")
state_save("rows", rows)
state_save("greeting", "你好")
state_save("n", 5)
state_save("f", 1.5)
var xs = [1, 2]
state_save("xs", xs)
var fs = [1.5, 2.5]
state_save("fs", fs)"#,
            None,
        ),
        &mut host,
    );
    assert!(
        matches!(first.outcome, AceOutcome::Success { .. }),
        "{:?}",
        first.outcome
    );
    assert_eq!(
        *host.saves.borrow(),
        vec![
            ("rows".to_string(), StateValue::Records(ROWS.to_string())),
            ("greeting".to_string(), StateValue::Text("你好".to_string())),
            ("n".to_string(), StateValue::Int(5)),
            ("f".to_string(), StateValue::Float(1.5)),
            ("xs".to_string(), StateValue::Records("[1,2]".to_string())),
            (
                "fs".to_string(),
                StateValue::Records("[1.5,2.5]".to_string())
            ),
        ]
    );

    let second = run_shell_script(
        &request(
            r#"var rows = state_load("rows")
var xs = state_load("xs")
var greeting = state_load_text("greeting")
var n = state_load_int("n")
var f = state_load_float("f")
print(rows[0].name + ":" + rows[1].name)
print((rows[0].n + rows[1].n).to_str())
print((xs[0] + xs[1]).to_str())
var fs = state_load("fs")
print(greeting)
print(n)
print(f.to_str())
state_save("n", n + 1)"#,
            None,
        ),
        &mut host,
    );
    assert!(
        matches!(second.outcome, AceOutcome::Success { .. }),
        "{:?}",
        second.outcome
    );
    // A loaded list is dynamic: its int elements add, its float elements do
    // not (the lane's dynamic arithmetic is int-only, with or without the
    // carry) — the float list is loaded and left alone.
    assert_eq!(stdout_of(&second), "a.txt:b.txt\n7\n3\n你好\n5\n1.5\n");

    let third = run_shell_script(
        &request(
            r#"var n = state_load_int("n")
print(n)"#,
            None,
        ),
        &mut host,
    );
    assert_eq!(stdout_of(&third), "6\n");
    assert_eq!(
        host.calls(),
        vec![
            "save rows",
            "save greeting",
            "save n",
            "save f",
            "save xs",
            "save fs",
            "load rows",
            "load xs",
            "load greeting",
            "load n",
            "load f",
            "load fs",
            "save n",
            "load n",
        ]
    );
}

/// V-05: a host that does not carry state refuses by name — the run's own
/// diagnostic carrying the bridge's text, for every state builtin.
#[test]
fn v05_a_host_without_a_carry_table_refuses_by_name() {
    let mut host = PlainHost;
    let expected = format!("shell.failed: {NO_STATE_CARRY}");
    assert_eq!(
        expected,
        "shell.failed: state carry is not supported by this host"
    );
    for source in [
        "state_save(\"k\", 1)",
        "var v = state_load(\"k\")",
        "var v = state_load_int(\"k\")",
        "var v = state_load_text(\"k\")",
        "var v = state_load_bool(\"k\")",
        "var v = state_load_float(\"k\")",
    ] {
        let report = run_shell_script(&request(source, None), &mut host);
        assert_eq!(
            message_of(&report),
            ("run".to_string(), "av.error".to_string(), expected.clone()),
            "{source}"
        );
    }
}

/// V-07: a cancel flag raised before the run is seen before the first
/// callback — nothing reaches the host.
#[test]
fn v07_a_preset_cancel_flag_stops_the_run_before_the_host() {
    let mut host = CarryHost::new();
    let flag = AtomicBool::new(true);
    let report = run_shell_script(
        &request(
            "state_save(\"k\", 1)\nvar n = state_load_int(\"k\")",
            Some(&flag),
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Cancelled),
        "{:?}",
        report.outcome
    );
    assert!(host.calls().is_empty(), "{:?}", host.calls());
}

/// V-08: console output and the two builtins interleave in program order.
#[test]
fn v08_console_and_state_calls_stay_in_program_order() {
    let mut host = CarryHost::new();
    let report = run_shell_script(
        &request(
            r#"print("a")
state_save("s", "later")
print("b")
var s = state_load_text("s")
print(s)
print("c")"#,
            None,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(stdout_of(&report), "a\nb\nlater\nc\n");
    assert_eq!(host.calls(), vec!["save s", "load s"]);
}

/// V-06: state over the text budget is a resource denial through the bridge.
#[test]
fn v06_oversized_state_is_a_resource_denial() {
    let mut host = CarryHost::new();
    host.table
        .borrow_mut()
        .insert("wide".to_string(), "x".repeat((1 << 20) + 1));
    let report = run_shell_script(&request("var rows = state_load(\"wide\")", None), &mut host);
    assert!(
        matches!(report.outcome, AceOutcome::ResourceDenied { ref kind, .. } if kind == "DynTypeNodes"),
        "{:?}",
        report.outcome
    );
}

/// A function is refused where the call resolves: a source diagnostic naming
/// the builtin, before anything runs.
#[test]
fn a_function_value_is_a_source_diagnostic_before_anything_runs() {
    let mut host = CarryHost::new();
    let report = run_shell_script(
        &request(
            r#"fn double(x int) int {
    return x * 2
}
print("before")
state_save("double", double)"#,
            None,
        ),
        &mut host,
    );
    let (stage, code, message) = message_of(&report);
    assert_eq!(stage, "bind");
    assert_eq!(code, "source.shell-host-argument");
    assert!(
        message.contains(
            "cannot carry a value of type `function` (`function`): a function is carried as source"
        ),
        "{message}"
    );
    assert!(stdout_of(&report).is_empty(), "nothing ran");
    assert!(host.calls().is_empty());
}

/// A nested run started from inside `save` cannot reach the host again: it
/// is refused by name, and the outer run completes.
#[test]
fn a_nested_run_from_inside_a_save_is_refused_by_name() {
    let mut host = ReenteringHost {
        inner: RefCell::new(None),
    };
    let report = run_shell_script(&request("state_save(\"k\", 1)", None), &mut host);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    let inner = host
        .inner
        .borrow()
        .clone()
        .expect("the nested run happened");
    assert!(inner.contains("host.reentry"), "{inner}");
}

/// A missing key is the host's own refusal: the run ends with its text and
/// nothing after the call runs.
#[test]
fn a_missing_key_is_the_hosts_refusal() {
    let mut host = CarryHost::new();
    let report = run_shell_script(
        &request(
            "print(\"a\")\nvar n = state_load_int(\"nope\")\nprint(\"b\")",
            None,
        ),
        &mut host,
    );
    let (_, _, message) = message_of(&report);
    assert_eq!(message, "shell.failed: nothing saved under `nope`");
    assert_eq!(stdout_of(&report), "a\n");
}

/// A function anywhere inside the saved value's type is a source
/// diagnostic naming the builtin, with the argument's span; the verifier
/// never sees it.
#[test]
fn a_container_holding_a_function_is_a_source_diagnostic() {
    for (tail, argument) in [
        ("var v = [double, double]", "list"),
        ("var v = (double, 1)", "tuple"),
        ("var v = Some(double)", "variant"),
    ] {
        let mut host = CarryHost::new();
        let report = run_shell_script(
            &request(
                &format!(
                    "fn double(x int) int {{\n    return x * 2\n}}\n{tail}\nstate_save(\"v\", v)"
                ),
                None,
            ),
            &mut host,
        );
        let (stage, code, message) = message_of(&report);
        assert_eq!(stage, "bind", "{argument}");
        assert_eq!(code, "source.shell-host-argument", "{argument}");
        assert!(
            message.contains("cannot carry a value of type")
                && message.contains("(`function`): a function is carried as source"),
            "{argument}: {message}"
        );
        assert!(host.calls().is_empty(), "{argument}");
    }
}

/// A stored number past the range of `float` is refused by name through
/// the bridge, never handed over as an infinity.
#[test]
fn a_number_past_the_float_range_is_refused_by_name() {
    let mut host = CarryHost::new();
    host.table
        .borrow_mut()
        .insert("huge".to_string(), "1e39".to_string());
    let report = run_shell_script(
        &request(
            "var f = state_load_float(\"huge\")\nprint(f.to_str())",
            None,
        ),
        &mut host,
    );
    assert_eq!(
        message_of(&report),
        (
            "run".to_string(),
            "av.error".to_string(),
            "auto.shell.load-float.v1: state for `huge` is not a finite number".to_string()
        )
    );
    assert!(stdout_of(&report).is_empty());
}

/// An integer other than `int` is a source diagnostic too, with the
/// argument's span: it never reaches the verifier (whose refusal has none).
#[test]
fn an_integer_other_than_int_is_a_source_diagnostic() {
    for (source, leaf) in [
        ("state_save(\"x\", 1u8)", "u8"),
        ("state_save(\"x\", [1u8])", "u8"),
        ("state_save(\"x\", 7i64)", "i64"),
    ] {
        let mut host = CarryHost::new();
        let report = run_shell_script(&request(source, None), &mut host);
        let (stage, code, message) = message_of(&report);
        assert_eq!(stage, "bind", "{source}");
        assert_eq!(code, "source.shell-host-argument", "{source}");
        assert!(
            message.contains("cannot carry a value of type")
                && message.contains(&format!("(`{leaf}`): only `int` has a typed read")),
            "{source}: {message}"
        );
        assert!(host.calls().is_empty(), "{source}");
    }
}

/// Inside a container whose static element type is dynamic the call's gate
/// has no leaf to find, so a 64-bit integer reaches the save: `i64` crosses
/// as a JSON number — an `int` on the way back while it fits 32 bits, a
/// double otherwise — and `u64` is refused there by name. Pinned as it is.
#[test]
fn a_64_bit_integer_inside_a_dynamic_element_container_reaches_the_save() {
    for (source, json) in [
        ("var v = [1, 7i64]\nstate_save(\"x\", v)", "[1,7]"),
        (
            "var v = [1, 5000000000i64]\nstate_save(\"x\", v)",
            "[1,5000000000]",
        ),
    ] {
        let mut host = CarryHost::new();
        let report = run_shell_script(&request(source, None), &mut host);
        assert!(
            matches!(report.outcome, AceOutcome::Success { .. }),
            "{source}: {:?}",
            report.outcome
        );
        let saves = host.saves.borrow();
        assert_eq!(saves.len(), 1, "{source}");
        assert!(
            matches!(&saves[0].1, StateValue::Records(found) if found == json),
            "{source}: {:?}",
            saves[0].1
        );
    }
    // Past 32 bits the element comes back a double, which is no integer to
    // the dynamic arithmetic.
    let mut host = CarryHost::new();
    host.table
        .borrow_mut()
        .insert("k".to_string(), "[1,5000000000]".to_string());
    let report = run_shell_script(
        &request(
            "var rows = state_load(\"k\")\nprint((rows[1] + 0).to_str())",
            None,
        ),
        &mut host,
    );
    assert_eq!(
        message_of(&report).1,
        "av.trap/DynTypeMismatch",
        "{:?}",
        report.outcome
    );
    // `u64` is refused at the save; the host is not reached.
    let mut host = CarryHost::new();
    let report = run_shell_script(
        &request("var v = [1, 1u64]\nstate_save(\"x\", v)", None),
        &mut host,
    );
    assert_eq!(
        message_of(&report).2,
        "auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize u64"
    );
    assert!(host.calls().is_empty());

    // A function in such a container is refused by the verifier at the
    // literal's own coercion, with the function's span, before any call.
    for (tail, function_at) in [
        ("var v = {\"f\": double}", "var v = {\"f\": ".len()),
        ("var v = [1, 2, double]", "var v = [1, 2, ".len()),
    ] {
        let mut host = CarryHost::new();
        let source =
            format!("fn double(x int) int {{\n    return x * 2\n}}\n{tail}\nstate_save(\"x\", v)");
        let report = run_shell_script(&request(&source, None), &mut host);
        let (stage, code, _) = message_of(&report);
        assert_eq!(
            (stage.as_str(), code.as_str()),
            ("verify", "verify.dyn-cast"),
            "{tail}"
        );
        let AceOutcome::Diagnostic {
            span: Some(span), ..
        } = &report.outcome
        else {
            panic!("{tail}: {:?}", report.outcome)
        };
        let covered = &source[span.start as usize..span.end as usize];
        assert_eq!(covered, "double", "{tail}: {covered:?}");
        assert!(host.calls().is_empty(), "{tail}");
    }
}

/// The save measures the JSON text, and not every byte of it was paid for
/// in steps: inside a container, the escapes of a text are 2 to 6 bytes
/// each, and a text `system()` returned cost no steps at all. Both reach
/// the save-side text budget under the default budget — a resource denial,
/// host untouched — where the same text saved bare fits. Pinned as they are.
#[test]
fn escaped_and_host_text_reach_the_save_budget_inside_a_container() {
    // 300,000 lines of `ab` from a command: 899,999 bytes bare, over 1 MiB
    // once every line break is written as `\n`.
    let mut host = CarryHost::serving(&"ab\n".repeat(300_000).into_bytes());
    let report = run_shell_script(
        &request(
            "var t = system(\"cat log.txt\")\nvar o = {\"t\": t}\nstate_save(\"k\", o)",
            None,
        ),
        &mut host,
    );
    assert!(
        matches!(
            &report.outcome,
            AceOutcome::ResourceDenied { kind, .. } if kind == "DynTypeNodes"
        ),
        "{:?}",
        report.outcome
    );
    assert_eq!(
        *host.calls.borrow(),
        Vec::<String>::new(),
        "no save reached the host"
    );
    assert_eq!(*host.runs.borrow(), vec!["run cat log.txt".to_string()]);

    let mut host = CarryHost::serving(&"ab\n".repeat(300_000).into_bytes());
    let report = run_shell_script(
        &request(
            "var t = system(\"cat log.txt\")\nstate_save(\"k\", t)",
            None,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert!(matches!(
        &host.saves.borrow()[0].1,
        StateValue::Text(text) if text.len() == 899_999
    ));

    // A text literal pays a step a byte, but each of its newlines is two
    // bytes in the JSON: the edge is 524,284 newlines in an object literal.
    for (newlines, over) in [(524_284, false), (524_285, true)] {
        let source = format!(
            "var o = {{\"a\": \"{}\"}}\nstate_save(\"k\", o)",
            "\n".repeat(newlines)
        );
        let mut host = CarryHost::new();
        let report = run_shell_script(&request(&source, None), &mut host);
        if over {
            assert!(
                matches!(
                    &report.outcome,
                    AceOutcome::ResourceDenied { kind, .. } if kind == "DynTypeNodes"
                ),
                "{newlines}: {:?}",
                report.outcome
            );
            assert!(host.calls().is_empty(), "{newlines}");
        } else {
            assert!(
                matches!(report.outcome, AceOutcome::Success { .. }),
                "{newlines}: {:?}",
                report.outcome
            );
            let saves = host.saves.borrow();
            assert!(
                matches!(&saves[0].1, StateValue::Records(json) if json.len() == 1_048_576),
                "{newlines}: {:?}",
                saves[0].1
            );
        }
    }
}

/// A list of long-spelled numbers reaches the save-side text budget under
/// the default budget with no host call: numbers are written from their
/// binary value whatever produced them, so a script-computed `double` (300
/// divisions, 318 characters) grows a list the way a host's `1e-300` does.
/// Concatenated text cannot — it pays a step a byte (escaped or host-read
/// text can: the next case). A resource denial, host untouched; ten
/// elements fewer fit.
#[test]
fn a_script_built_list_of_long_spelled_numbers_reaches_the_save_budget() {
    for (count, over) in [(3_280, false), (3_290, true)] {
        let source = format!(
            "var d = 1.0d\nfor i in 0..300 {{\n    d = d / 10.0d\n}}\nvar xs = [{}]\nstate_save(\"k\", xs)",
            vec!["d"; count].join(",")
        );
        let mut host = CarryHost::new();
        let report = run_shell_script(&request(&source, None), &mut host);
        if over {
            assert!(
                matches!(
                    &report.outcome,
                    AceOutcome::ResourceDenied { kind, .. } if kind == "DynTypeNodes"
                ),
                "{:?}",
                report.outcome
            );
            assert!(host.calls().is_empty(), "no save reached the host");
        } else {
            assert!(
                matches!(report.outcome, AceOutcome::Success { .. }),
                "{:?}",
                report.outcome
            );
            let saves = host.saves.borrow();
            assert!(matches!(&saves[0].1, StateValue::Records(json) if json.len() == 1_046_321));
        }
    }
}

/// A value read back from the host can grow when it is saved again: the
/// json primitive writes numbers positionally (`1e-300` is 302 bytes), so
/// a modest stored table crosses the save-side text budget under the
/// default fuel budget — a resource denial, host untouched.
#[test]
fn a_resaved_host_value_can_exceed_the_save_budget_under_the_default_budget() {
    let small = format!("[{}]", vec!["1e-300"; 3_460].join(","));
    let at_edge = format!("[{}]", vec!["1e-300"; 3_461].join(","));
    for (stored, over) in [(small, false), (at_edge, true)] {
        let mut host = CarryHost::new();
        host.table.borrow_mut().insert("k".to_string(), stored);
        let report = run_shell_script(
            &request("state_save(\"k2\", state_load(\"k\"))", None),
            &mut host,
        );
        if over {
            assert!(
                matches!(
                    &report.outcome,
                    AceOutcome::ResourceDenied { kind, .. } if kind == "DynTypeNodes"
                ),
                "{:?}",
                report.outcome
            );
            assert_eq!(
                *host.calls.borrow(),
                vec!["load k".to_string()],
                "no save reached the host"
            );
        } else {
            assert!(
                matches!(report.outcome, AceOutcome::Success { .. }),
                "{:?}",
                report.outcome
            );
            let saves = host.saves.borrow();
            assert!(matches!(&saves[0].1, StateValue::Records(json) if json.len() > 1_000_000));
        }
    }
}

/// A number that is not finite has no JSON spelling: bare or in a
/// container it is refused by name and the host is not reached.
#[test]
fn a_number_that_is_not_finite_is_refused_at_the_save() {
    for source in [
        "state_save(\"n\", 5.0 % 0.0)",
        "state_save(\"n\", [5.0 % 0.0])",
    ] {
        let mut host = CarryHost::new();
        let report = run_shell_script(&request(source, None), &mut host);
        assert_eq!(
            message_of(&report),
            (
                "run".to_string(),
                "av.error".to_string(),
                "auto.shell.save.v1: value cannot be serialized: a number that is not finite has \
                 no JSON spelling"
                    .to_string()
            ),
            "{source}"
        );
        assert!(host.calls().is_empty(), "{source}");
    }
}
