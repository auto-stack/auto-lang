//! PLAN-1157: the state-carry builtins end to end on AV.
//!
//! Ordinary Auto source with `shell.host/1` requested and a host that keeps
//! a carry table (the PLAN-1124 recipe, as in `plan1150_shell_host.rs`). Each
//! case names the plan row it closes (PLAN-1157 §6). The oracle is the call
//! sequence, the table's contents, the captured console bytes and the
//! terminal outcome — never the host's own echo.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, ResourceKind, TrapKind};
use ace_av_core::host::HostError;
use ace_av_core::shell_host::{
    ShellHostProvider, ShellRun, StateValue, MAX_TEXT_BYTES, NO_STATE_CARRY,
};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

const SHELL: &str = "shell.host/1";
const ROWS: &str = r#"[{"name":"a.txt","n":3},{"name":"b.txt","n":4}]"#;

/// A host with a carry table. Every saved value is kept as JSON text — what
/// `load` hands back — and every call is logged.
#[derive(Clone)]
struct CarryHost {
    calls: Arc<Mutex<Vec<String>>>,
    saves: Arc<Mutex<Vec<(String, StateValue)>>>,
    table: Arc<Mutex<HashMap<String, String>>>,
    /// `load` answers with this text instead of the table.
    stored: Option<String>,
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

impl ShellHostProvider for CarryHost {
    fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
        Ok(ShellRun {
            status: 0,
            stdout: b"x\n".to_vec(),
            stderr: Vec::new(),
        })
    }

    fn query(&mut self, cmd: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("query {cmd}"));
        Ok(ROWS.to_string())
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
        Ok(())
    }

    fn save(&mut self, key: &str, value: StateValue) -> Result<(), HostError> {
        self.calls.lock().unwrap().push(format!("save {key}"));
        self.saves
            .lock()
            .unwrap()
            .push((key.to_string(), value.clone()));
        self.table
            .lock()
            .unwrap()
            .insert(key.to_string(), json_of(&value));
        Ok(())
    }

    fn load(&mut self, key: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("load {key}"));
        if let Some(text) = &self.stored {
            return Ok(text.clone());
        }
        self.table
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| HostError::Io(format!("nothing saved under `{key}`")))
    }
}

impl CarryHost {
    fn new() -> Self {
        CarryHost {
            calls: Arc::new(Mutex::new(Vec::new())),
            saves: Arc::new(Mutex::new(Vec::new())),
            table: Arc::new(Mutex::new(HashMap::new())),
            stored: None,
        }
    }

    fn answering(stored: &str) -> Self {
        CarryHost {
            stored: Some(stored.to_string()),
            ..Self::new()
        }
    }
}

/// The PLAN-1150 surface only: `save` and `load` keep their refusing defaults.
struct PlainHost;

impl ShellHostProvider for PlainHost {
    fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
        Ok(ShellRun {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
        Ok(())
    }
}

fn compile(source: &str, capability: bool) -> Result<LoadedModule, Vec<String>> {
    let caps: Vec<String> = if capability {
        vec![SHELL.to_string()]
    } else {
        Vec::new()
    };
    let path = "plan1157.at";
    let checked =
        ace_core::source::adapter::compile_language_source_with(source, path, &caps, |program| {
            ace_source_query::instances::instantiate_auto_program(program, path, &caps)
        })
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
        })?;
    let mir = ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0)
        .map_err(|e| vec![format!("lower: {e:?}")])?;
    ace_av_core::verify_mir(&mir).map_err(|e| vec![format!("verify: {e:?}")])?;
    let abc = encode_abc(&mir).map_err(|e| vec![format!("encode: {e:?}")])?;
    verify_abc_bytes(&abc.to_flat(), &mir.owner).map_err(|e| vec![format!("admit: {e:?}")])
}

struct Observed {
    outcome: ExecOutcome,
    stdout: String,
    calls: Vec<String>,
}

/// Run a loaded module once with `host` attached; the console is captured.
fn execute(
    loaded: &LoadedModule,
    host: Arc<Mutex<dyn ShellHostProvider>>,
    cancel: &AtomicBool,
    limits: &ExecLimits,
) -> (ExecOutcome, String) {
    let mut capture = ConsoleCapture::default();
    let (outcome, _arena) = ace_av_core::shell_host::with_host(Some(host), || {
        execute_sched(loaded, limits, cancel, &mut capture)
    });
    let stdout = String::from_utf8(capture.stdout).expect("console UTF-8");
    (outcome, stdout)
}

/// One script on a carry host; a clone shares the table and the logs.
fn run(source: &str, host: &CarryHost, preset_cancel: bool) -> Observed {
    run_on(source, host.clone(), preset_cancel)
}

fn run_on(source: &str, host: CarryHost, preset_cancel: bool) -> Observed {
    let loaded = compile(source, true).unwrap_or_else(|ds| panic!("compile: {ds:?}"));
    let calls = host.calls.clone();
    let cancel = Arc::new(AtomicBool::new(preset_cancel));
    let shared: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(host));
    let (outcome, stdout) = execute(&loaded, shared, &cancel, &ExecLimits::default());
    let calls = calls.lock().unwrap().clone();
    Observed {
        outcome,
        stdout,
        calls,
    }
}

/// One script on a carry host under explicit limits: what it takes to reach
/// a save of a value the default fuel budget cannot afford to build.
fn run_limited(source: &str, host: &CarryHost, limits: &ExecLimits) -> Observed {
    let loaded = compile(source, true).unwrap_or_else(|ds| panic!("compile: {ds:?}"));
    let calls = host.calls.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let shared: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(host.clone()));
    let (outcome, stdout) = execute(&loaded, shared, &cancel, limits);
    let calls = calls.lock().unwrap().clone();
    Observed {
        outcome,
        stdout,
        calls,
    }
}

/// Several scripts in order on one carry table: the cross-run shape.
fn session(sources: &[&str]) -> Vec<Observed> {
    let host = CarryHost::new();
    sources
        .iter()
        .map(|source| run(source, &host, false))
        .collect()
}

fn saved(sources: &[&str]) -> Vec<(String, StateValue)> {
    let host = CarryHost::new();
    for source in sources {
        run(source, &host, false);
    }
    let saves = host.saves.lock().unwrap().clone();
    saves
}

fn error_message(observed: &Observed) -> String {
    match &observed.outcome {
        ExecOutcome::Error { message, .. } => message.clone(),
        other => panic!("expected Error, got {other:?}"),
    }
}

/// V-01: with the capability the six names resolve to host imports of the
/// catalog's symbols.
#[test]
fn v01_state_names_resolve_to_host_imports_when_requested() {
    let loaded = compile(
        r#"state_save("k", 1)
var rows = state_load("k")
var n = state_load_int("n")
var s = state_load_text("s")
var b = state_load_bool("b")
var f = state_load_float("f")
print(n.to_str())"#,
        true,
    )
    .expect("compile");
    let symbols: Vec<&str> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.symbol.as_str())
        .collect();
    for symbol in [
        "auto.shell.save.v1",
        "auto.shell.load.v1",
        "auto.shell.load-int.v1",
        "auto.shell.load-text.v1",
        "auto.shell.load-bool.v1",
        "auto.shell.load-float.v1",
    ] {
        assert!(
            symbols.contains(&symbol),
            "{symbol} missing from {symbols:?}"
        );
    }
}

/// V-01: without the capability the catalog stays out of resolution — the
/// same named diagnostic an unknown function gets.
#[test]
fn v01_state_names_stay_unresolved_without_the_capability() {
    let diags = compile(r#"state_save("k", 1)"#, false).expect_err("must not resolve");
    assert!(
        diags
            .iter()
            .any(|d| d.contains("no function named `state_save`")),
        "{diags:?}"
    );
}

/// V-01: the script's own function wins over the builtin; the host is never called.
#[test]
fn v01_the_scripts_own_function_wins_over_the_builtin() {
    let host = CarryHost::new();
    let observed = run(
        r#"fn state_load_int(key str) int {
    return 7
}
var n = state_load_int("k")
print(n)"#,
        &host,
        false,
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    assert_eq!(observed.stdout, "7\n");
    assert!(observed.calls.is_empty(), "{:?}", observed.calls);
}

/// V-01: the key is text and the arity is fixed — a wrong shape is a named
/// diagnostic; any value type is admitted.
#[test]
fn v01_a_wrong_key_or_arity_is_a_named_diagnostic() {
    for (source, text) in [
        (r#"state_save("k")"#, "has no overload for (str)"),
        (r#"state_save(1, 2)"#, "has no overload for (i32, i32)"),
        (r#"var n = state_load_int()"#, "has no overload for ()"),
        (r#"var n = state_load_int(1)"#, "has no overload for (i32)"),
    ] {
        let diags = compile(source, true).expect_err(source);
        assert!(
            diags.iter().any(|d| d.contains(text)),
            "{source}: {diags:?}"
        );
    }
    // `Unit` is never a value: saving a `Unit` call does not resolve.
    let diags = compile(r#"state_save("k", state_save("j", 1))"#, true).expect_err("no Unit");
    assert!(
        diags.iter().any(|d| d.contains("state_save")
            && d.contains("has no overload for (str, ")
            && !d.contains("(str, str)")
            && !d.contains("(str, i32)")),
        "{diags:?}"
    );
}

/// V-02: scalars reach the host with their type — values, text and a text
/// view alike.
#[test]
fn v02_scalars_reach_the_host_typed() {
    let saves = saved(&[r#"var n = 5
var b = true
var f = 7.5
var s = "你好"
var t = s[0..1]
state_save("n", n)
state_save("b", b)
state_save("f", f)
state_save("s", s)
state_save("t", t)
state_save("sum", n + 1)"#]);
    assert_eq!(
        saves,
        vec![
            ("n".to_string(), StateValue::Int(5)),
            ("b".to_string(), StateValue::Bool(true)),
            ("f".to_string(), StateValue::Float(7.5)),
            ("s".to_string(), StateValue::Text("你好".to_string())),
            ("t".to_string(), StateValue::Text("你".to_string())),
            ("sum".to_string(), StateValue::Int(6)),
        ]
    );
}

/// V-02: a typed list and a dynamic value cross as the json primitive's
/// serialization.
#[test]
fn v02_containers_reach_the_host_as_json() {
    let saves = saved(&[
        r#"var xs = [1, 2, 3]
state_save("xs", xs)"#,
        r#"var rows = shell_query("ls")
state_save("rows", rows)"#,
    ]);
    assert_eq!(
        saves[0],
        ("xs".to_string(), StateValue::Records("[1,2,3]".to_string()))
    );
    // The saved JSON is exactly what `shell_query` handed the script.
    assert_eq!(
        saves[1],
        ("rows".to_string(), StateValue::Records(ROWS.to_string()))
    );
}

/// V-03: a record list survives to a later run with its members readable.
#[test]
fn v03_records_round_trip_through_the_host() {
    let observed = session(&[
        r#"var rows = shell_query("ls")
state_save("rows", rows)"#,
        r#"var rows = state_load("rows")
print(rows[0].name + ":" + rows[1].name)
print((rows[0].n + rows[1].n).to_str())"#,
    ]);
    assert!(
        matches!(observed[1].outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed[1].outcome
    );
    assert_eq!(observed[1].stdout, "a.txt:b.txt\n7\n");
}

/// V-04: the typed reads give back static types — printable and usable in
/// arithmetic.
#[test]
fn v04_typed_reads_restore_static_types() {
    let observed = session(&[
        r#"state_save("n", 5)
state_save("s", "你好")
state_save("b", true)
state_save("f", 1.5)"#,
        r#"var n = state_load_int("n")
var s = state_load_text("s")
var b = state_load_bool("b")
var f = state_load_float("f")
print(n)
print(s)
print(b)
print(f.to_str())
print((n + 1).to_str())
print((f + 0.5).to_str())
if b {
    print("yes")
}"#,
    ]);
    assert!(
        matches!(observed[1].outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed[1].outcome
    );
    assert_eq!(observed[1].stdout, "5\n你好\ntrue\n1.5\n6\n2\nyes\n");
}

/// V-04: a stored value of another shape is a named failure that carries the
/// symbol and the key; a whole number still reads as a float.
#[test]
fn v04_a_wrong_shape_is_a_named_failure() {
    for (stored, source, text) in [
        (
            "1.5",
            r#"var n = state_load_int("k")"#,
            "auto.shell.load-int.v1: state for `k` is not an integer",
        ),
        (
            "\"x\"",
            r#"var n = state_load_int("k")"#,
            "auto.shell.load-int.v1: state for `k` is not an integer",
        ),
        (
            "5",
            r#"var s = state_load_text("k")"#,
            "auto.shell.load-text.v1: state for `k` is not text",
        ),
        (
            "\"x\"",
            r#"var b = state_load_bool("k")"#,
            "auto.shell.load-bool.v1: state for `k` is not a bool",
        ),
        (
            "\"x\"",
            r#"var f = state_load_float("k")"#,
            "auto.shell.load-float.v1: state for `k` is not a number",
        ),
        (
            "[]",
            r#"var n = state_load_int("k")"#,
            "auto.shell.load-int.v1: state for `k` is not an integer",
        ),
    ] {
        let observed = run_on(source, CarryHost::answering(stored), false);
        assert!(
            error_message(&observed).contains(text),
            "{stored} / {source}: {:?}",
            observed.outcome
        );
    }
    let observed = run_on(
        r#"var f = state_load_float("k")
print(f.to_str())"#,
        CarryHost::answering("6"),
        false,
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    assert_eq!(observed.stdout, "6\n");
}

/// V-04: empty, blank and non-JSON state is a named failure — there is no
/// "blank means empty" rule for carried state.
#[test]
fn v04_state_that_is_not_json_is_a_named_failure() {
    for stored in ["", "   ", "not json", "[1,]"] {
        let observed = run_on(
            r#"var rows = state_load("k")"#,
            CarryHost::answering(stored),
            false,
        );
        let message = error_message(&observed);
        assert!(
            message.starts_with("auto.shell.load.v1: state for `k` is not valid JSON: "),
            "{stored:?}: {message}"
        );
    }
}

/// V-05: a host that does not carry state refuses by name, for every builtin.
#[test]
fn v05_a_host_without_state_carry_refuses_by_name() {
    let sources = [
        r#"state_save("k", 1)"#,
        r#"var v = state_load("k")"#,
        r#"var v = state_load_int("k")"#,
        r#"var v = state_load_text("k")"#,
        r#"var v = state_load_bool("k")"#,
        r#"var v = state_load_float("k")"#,
    ];
    // The lane host with the four PLAN-1150 methods only: the default
    // methods refuse.
    for source in sources {
        let loaded = compile(source, true).expect("compile");
        let plain: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(PlainHost));
        let cancel = AtomicBool::new(false);
        let (outcome, _) = execute(&loaded, plain, &cancel, &ExecLimits::default());
        match outcome {
            ExecOutcome::Error { message, .. } => assert_eq!(message, NO_STATE_CARRY, "{source}"),
            other => panic!("{source}: expected Error, got {other:?}"),
        }
    }
}

/// V-06: state over the text budget is a resource denial, not a truncated
/// success — on the read, and on both save paths (a text scalar, and a
/// container whose JSON is over budget). The save-side denials need a
/// raised fuel budget to be reached: building a megabyte by concatenation
/// costs a step a byte, so under the default budget the same script dies
/// of `InstrSteps` before the save, and the host is not reached either way.
#[test]
fn v06_oversized_state_is_a_resource_denial() {
    let over_budget = |observed: &Observed| {
        matches!(
            &observed.outcome,
            ExecOutcome::Resource { kind, .. } if *kind == ResourceKind::DynTypeNodes
        )
    };
    let observed = run_on(
        r#"var rows = state_load("k")"#,
        CarryHost::answering(&"x".repeat(MAX_TEXT_BYTES + 1)),
        false,
    );
    assert!(over_budget(&observed), "{:?}", observed.outcome);

    // A 600-byte seed doubled eleven times is over 1 MiB of text.
    let seed = "x".repeat(600);
    let text_script =
        format!("var s = \"{seed}\"\nfor i in 0..11 {{\n    s = s + s\n}}\nstate_save(\"s\", s)");
    let list_script = format!(
        "var s = \"{seed}\"\nfor i in 0..10 {{\n    s = s + s\n}}\nvar xs = [s + \"\", s + \"\"]\nstate_save(\"xs\", xs)"
    );
    let afford = ExecLimits {
        max_steps: 8_000_000,
        ..ExecLimits::default()
    };

    let host = CarryHost::new();
    let observed = run_limited(&text_script, &host, &afford);
    assert!(over_budget(&observed), "{:?}", observed.outcome);
    assert!(
        host.saves.lock().unwrap().is_empty(),
        "the host was not reached"
    );

    // Two 600 KiB texts in a list: each is under the budget, the JSON of
    // the list is not (the elements are fresh values: a list literal does
    // not take a binding's owned value without `.move`).
    let host = CarryHost::new();
    let observed = run_limited(&list_script, &host, &afford);
    assert!(over_budget(&observed), "{:?}", observed.outcome);
    assert!(
        host.saves.lock().unwrap().is_empty(),
        "the host was not reached"
    );

    // The default budget: the fuel runs out first, and the host is not
    // reached either way.
    for script in [&text_script, &list_script] {
        let host = CarryHost::new();
        let observed = run(script, &host, false);
        assert!(
            matches!(
                &observed.outcome,
                ExecOutcome::Resource { kind, .. } if *kind == ResourceKind::InstrSteps
            ),
            "{:?}",
            observed.outcome
        );
        assert!(
            host.calls.lock().unwrap().is_empty(),
            "the host was not reached"
        );
    }
}

/// The save has no node budget of its own: a list longer than 65,536
/// elements is refused at the push that would exceed the list's own limit,
/// and a list literal that long does not even verify (the function's table
/// entries). Neither reaches the save.
#[test]
fn a_list_past_the_element_limit_never_reaches_the_save() {
    let host = CarryHost::new();
    let observed = run(
        r#"var xs = [0]
for i in 0..70000 {
    xs.push(0)
}
state_save("xs", xs)"#,
        &host,
        false,
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Resource { ref kind, .. } if *kind == ResourceKind::ListElems),
        "{:?}",
        observed.outcome
    );
    assert!(
        host.saves.lock().unwrap().is_empty(),
        "the host was not reached"
    );

    // A literal costs three table entries per element; 23,000 elements are
    // already past the frozen budget of 65,536 entries.
    let wide = format!("var xs = [{}]", vec!["0"; 23_000].join(","));
    let diags = compile(&wide, true).expect_err("too many table entries");
    assert!(
        diags.iter().any(|d| d.contains("TableEntries")),
        "{diags:?}"
    );
}

/// V-07: a cancel flag raised before the run is seen before the first
/// callback — nothing reaches the host.
#[test]
fn v07_a_preset_cancel_flag_stops_the_run_before_the_host() {
    let host = CarryHost::new();
    let observed = run(
        r#"state_save("k", 1)
var n = state_load_int("k")"#,
        &host,
        true,
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Cancelled),
        "{:?}",
        observed.outcome
    );
    assert!(observed.calls.is_empty(), "{:?}", observed.calls);
}

/// V-08: console output and the two builtins interleave in program order.
#[test]
fn v08_console_and_state_calls_stay_in_program_order() {
    let host = CarryHost::new();
    let observed = run(
        r#"print("a")
state_save("s", "later")
print("b")
var s = state_load_text("s")
print(s)
print("c")"#,
        &host,
        false,
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    assert_eq!(observed.stdout, "a\nb\nlater\nc\n");
    assert_eq!(observed.calls, vec!["save s", "load s"]);
}

/// A value the json primitive cannot serialize is a named failure at the
/// call: nothing reaches the host and the run ends there.
#[test]
fn a_value_that_cannot_be_serialized_is_a_named_failure() {
    let host = CarryHost::new();
    let observed = run(
        r#"print("a")
state_save("c", 'x')
print("b")"#,
        &host,
        false,
    );
    assert!(
        error_message(&observed).starts_with("auto.shell.save.v1: value cannot be serialized: "),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "a\n");
    assert!(
        host.saves.lock().unwrap().is_empty(),
        "the host was not reached"
    );
}

/// A function or a closure is the one value type the dynamic cast does not
/// pack. It is refused where the call resolves — by name, with the call's
/// span — rather than by the verifier (PLAN-1157 §10: a host carries
/// function declarations as source, not through the table).
#[test]
fn a_function_value_is_refused_by_name_at_the_call() {
    for source in [
        r#"fn double(x int) int {
    return x * 2
}
state_save("double", double)"#,
        r#"var add = fn(x int) int {
    return x + 1
}
state_save("add", add)"#,
    ] {
        let diags = compile(source, true).expect_err(source);
        assert!(
            diags
                .iter()
                .any(|d| d.contains("source.shell-host-argument")
                    && d.contains("cannot carry a value of type `function` (`function`): a function is carried as source")),
            "{source}: {diags:?}"
        );
    }
    // A function declaration of the host's own is not a value: `Unit`.
    let diags = compile(
        r#"fn nothing() {
}
state_save("u", nothing())"#,
        true,
    )
    .expect_err("no Unit");
    assert!(
        diags
            .iter()
            .any(|d| d.contains("has no overload for (str, ")),
        "{diags:?}"
    );
}

/// A missing key is the host's own refusal: the script gets it by name.
#[test]
fn a_missing_key_is_the_hosts_refusal() {
    let observed = run(
        r#"var n = state_load_int("nope")"#,
        &CarryHost::new(),
        false,
    );
    assert_eq!(error_message(&observed), "nothing saved under `nope`");
}

/// The arena ledger closes after a run that saved and loaded values.
#[test]
fn the_arena_closes_after_saving_and_loading() {
    let loaded = compile(
        r#"var rows = shell_query("ls")
state_save("rows", rows)
var back = state_load("rows")
print(back[0].name + "")"#,
        true,
    )
    .expect("compile");
    let host: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(CarryHost::new()));
    let cancel = AtomicBool::new(false);
    let mut capture = ConsoleCapture::default();
    let (outcome, arena): (ExecOutcome, ExecTrace) =
        ace_av_core::shell_host::with_host(Some(host), || {
            execute_sched(&loaded, &ExecLimits::default(), &cancel, &mut capture)
        });
    assert!(matches!(outcome, ExecOutcome::Success { .. }));
    let ledger = arena.arena.as_ref().expect("text and list arena");
    let mut allocations: Vec<_> = ledger.alloc_events().into_iter().map(|e| e.id).collect();
    let mut releases: Vec<_> = ledger.free_events().into_iter().map(|e| e.id).collect();
    allocations.sort_unstable();
    releases.sort_unstable();
    assert_eq!(allocations, releases);
    assert_eq!(ledger.live(), 0);
}

/// The same table read after another run: a value saved in the second run
/// replaces the first, and the typed reads follow.
#[test]
fn a_later_save_replaces_the_earlier_value() {
    let observed = session(&[
        r#"state_save("n", 1)"#,
        r#"var n = state_load_int("n")
state_save("n", n + 1)"#,
        r#"var n = state_load_int("n")
print(n)"#,
    ]);
    assert_eq!(observed[2].stdout, "2\n");
}

/// The split follows the value's runtime shape: a scalar read out of a
/// dynamic value is a scalar, the dynamic value itself is JSON. Containers
/// with a float, nested lists, an object and `nil` all cross as JSON
/// (PLAN-1157 adds the `F32` arm the serializer lacked).
#[test]
fn the_split_follows_the_runtime_shape() {
    let saves = saved(&[r#"var rows = shell_query("ls")
state_save("name", rows[0].name)
state_save("n", rows[0].n)
state_save("row", rows[0])
var xs = [1.5, 2.5]
state_save("floats", xs)
state_save("nested", [[1, 2], [3]])
var o = {"a": 1}
state_save("object", o)
var nothing = nil
state_save("nil", nothing)"#]);
    let saves: Vec<(String, StateValue)> = saves;
    assert_eq!(
        saves[0],
        ("name".to_string(), StateValue::Text("a.txt".to_string()))
    );
    assert_eq!(saves[1], ("n".to_string(), StateValue::Int(3)));
    assert_eq!(
        saves[2],
        (
            "row".to_string(),
            StateValue::Records(r#"{"name":"a.txt","n":3}"#.to_string())
        )
    );
    assert_eq!(
        saves[3],
        (
            "floats".to_string(),
            StateValue::Records("[1.5,2.5]".to_string())
        )
    );
    assert_eq!(
        saves[4],
        (
            "nested".to_string(),
            StateValue::Records("[[1,2],[3]]".to_string())
        )
    );
    assert_eq!(
        saves[5],
        (
            "object".to_string(),
            StateValue::Records(r#"{"a":1}"#.to_string())
        )
    );
    assert_eq!(
        saves[6],
        ("nil".to_string(), StateValue::Records("null".to_string()))
    );
}

/// Saving hands the host a copy: the script's own binding is still usable
/// after the call.
#[test]
fn a_saved_binding_stays_usable() {
    let host = CarryHost::new();
    let observed = run(
        r#"var xs = [1, 2]
state_save("xs", xs)
var n = 5
state_save("n", n)
print(xs.len())
print(n)
xs.push(3)
print(xs.len())"#,
        &host,
        false,
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "2\n5\n3\n");
}

/// Variants can be packed but not serialized: a save of one is a named
/// failure at the call and the host is not reached (a variant is not part
/// of the JSON value domain, like `char`).
#[test]
fn a_variant_is_refused_by_name_at_the_save() {
    for source in [
        "enum Color { Red, Green }\nvar c = Color.Green\nstate_save(\"c\", c)",
        "var s = Some(1)\nstate_save(\"s\", s)",
        "var n = None\nstate_save(\"n\", n)",
    ] {
        let host = CarryHost::new();
        let observed = run(source, &host, false);
        let message = error_message(&observed);
        assert!(
            message.starts_with("auto.shell.save.v1: value cannot be serialized: ")
                && message.ends_with("cannot serialize variant"),
            "{source}: {message}"
        );
        assert!(host.saves.lock().unwrap().is_empty(), "{source}");
    }
}

/// A function anywhere inside the argument's type is refused where the
/// call resolves — by name, with the argument's span — not by the
/// verifier's closure check, which carries no source span. A list, a
/// tuple and a variant payload are all seen through.
#[test]
fn a_container_holding_a_function_is_refused_by_name_at_the_call() {
    for (label, tail) in [
        ("a list of functions", "var v = [double, double]"),
        ("a tuple holding a function", "var v = (double, 1)"),
        ("a variant holding a function", "var v = Some(double)"),
        ("a list of lists of functions", "var v = [[double]]"),
    ] {
        let diags = compile(
            &format!(
                r#"fn double(x int) int {{
    return x * 2
}}
{tail}
state_save("v", v)"#
            ),
            true,
        )
        .expect_err(label);
        assert!(
            diags.iter().any(|d| {
                d.contains("source.shell-host-argument")
                    && d.contains("cannot carry a value of type")
                    && d.contains("(`function`): a function is carried as source")
            }),
            "{label}: {diags:?}"
        );
    }
}

/// A stored number past the range of `float` is refused by name, never
/// handed over as an infinity.
#[test]
fn a_number_past_the_float_range_is_refused_by_name() {
    for stored in ["1e39", "-1e39"] {
        let observed = run_on(
            r#"var f = state_load_float("k")"#,
            CarryHost::answering(stored),
            false,
        );
        assert_eq!(
            error_message(&observed),
            "auto.shell.load-float.v1: state for `k` is not a finite number",
            "{stored}"
        );
    }
}

/// The read side has limits of its own besides the text budget: the json
/// parser's erasure admits 128 levels of nesting (deeper is a named
/// failure on text that is valid JSON), and a list of tens of thousands of
/// elements is bounded by the run's live slot bytes — so the largest list
/// a save takes can never be read back whole.
#[test]
fn a_deep_or_huge_stored_value_meets_the_read_side_limits() {
    let deep = format!("[{}0{}]", "[".repeat(130), "]".repeat(130));
    let observed = run_on(
        r#"var v = state_load("k")"#,
        CarryHost::answering(&deep),
        false,
    );
    let message = error_message(&observed);
    assert!(
        message.starts_with("auto.shell.load.v1: state for `k` is not valid JSON: ")
            && message.contains("dyn-depth"),
        "{message}"
    );

    let huge = format!("[{}]", vec!["0"; 60_000].join(","));
    let observed = run_on(
        r#"var v = state_load("k")"#,
        CarryHost::answering(&huge),
        false,
    );
    assert!(
        matches!(
            &observed.outcome,
            ExecOutcome::Resource { kind, .. } if *kind == ResourceKind::SlotBytes
        ),
        "{:?}",
        observed.outcome
    );
}

/// More value shapes cross as JSON: `double` values (kept at f64), tuples
/// (as position-keyed objects), nominal records, `nil` inside a list or an
/// object. A `char` inside a container is the same named failure as a
/// bare one.
#[test]
fn doubles_tuples_records_and_nil_cross_as_json() {
    let saves = saved(&[
        r#"var a double = 0.1d
state_save("a", a)
var t = (1, "a")
state_save("t", t)"#,
        r#"type Note { id int; title Str }
var n = Note { id: 1, title: "hello" }
state_save("note", n)"#,
        r#"var xs = [1, nil, 3]
var o = {"a": nil, "b": 2}
state_save("xs", xs)
state_save("o", o)"#,
    ]);
    assert_eq!(saves[0], ("a".to_string(), StateValue::Float(0.1)));
    assert_eq!(
        saves[1],
        (
            "t".to_string(),
            StateValue::Records("{\"0\":1,\"1\":\"a\"}".to_string())
        )
    );
    assert_eq!(
        saves[2],
        (
            "note".to_string(),
            StateValue::Records("{\"id\":1,\"title\":\"hello\"}".to_string())
        )
    );
    assert_eq!(
        saves[3],
        (
            "xs".to_string(),
            StateValue::Records("[1,null,3]".to_string())
        )
    );
    assert_eq!(
        saves[4],
        (
            "o".to_string(),
            StateValue::Records("{\"a\":null,\"b\":2}".to_string())
        )
    );

    let host = CarryHost::new();
    let observed = run("var xs = ['a', 'b']\nstate_save(\"xs\", xs)", &host, false);
    assert!(
        error_message(&observed).ends_with("cannot serialize char"),
        "{:?}",
        observed.outcome
    );
    assert!(host.saves.lock().unwrap().is_empty());
}

/// A host whose `save` raises the run's cancel flag.
struct CancellingHost {
    flag: Arc<AtomicBool>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl ShellHostProvider for CancellingHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, HostError> {
        self.calls.lock().unwrap().push(cmd.to_string());
        Ok(ShellRun {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
        Ok(())
    }

    fn save(&mut self, _key: &str, _value: StateValue) -> Result<(), HostError> {
        self.calls.lock().unwrap().push("save".to_string());
        self.flag.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

/// V-07: a cancel flag the host raises inside `save` ends the run as
/// `Cancelled` before the next statement — nothing after the call runs,
/// and the host is not called again.
#[test]
fn a_cancel_raised_inside_a_save_ends_the_run_before_the_next_statement() {
    let flag = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let loaded = compile(
        r#"print("a")
state_save("k", 1)
print("b")
shell_run("late")
state_load_int("k")
print("c")"#,
        true,
    )
    .expect("compile");
    let host: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(CancellingHost {
        flag: flag.clone(),
        calls: calls.clone(),
    }));
    let (outcome, stdout) = execute(&loaded, host, &flag, &ExecLimits::default());
    assert!(matches!(outcome, ExecOutcome::Cancelled), "{outcome:?}");
    assert_eq!(stdout, "a\n");
    assert_eq!(*calls.lock().unwrap(), vec!["save".to_string()]);
}

/// Integers other than `int` are refused the same way: the narrow ones
/// would otherwise fall to the verifier with no source span, and the
/// 64-bit ones have no typed read (a saved `i64` used to reach the host
/// as the text `7`, and `state_load_int` refused the wide ones). Bare, in
/// a list and in a record field alike.
#[test]
fn integers_other_than_int_are_refused_by_name_at_the_call() {
    for (label, tail, leaf) in [
        ("u8", "var v = 1u8", "u8"),
        ("i8", "var v = 1i8", "i8"),
        ("u32", "var v = 1u32", "u32"),
        ("u64", "var v = 1u64", "u64"),
        ("i64", "var v = 7i64", "i64"),
        ("a list of u8", "var v = [1u8]", "u8"),
        (
            "a record with a u8 field",
            "type B { n u8 }\nvar v = B { n: 1 }",
            "u8",
        ),
    ] {
        let diags = compile(&format!("{tail}\nstate_save(\"v\", v)"), true).expect_err(label);
        assert!(
            diags.iter().any(|d| {
                d.contains("source.shell-host-argument")
                    && d.contains("cannot carry a value of type")
                    && d.contains(&format!("(`{leaf}`): only `int` has a typed read"))
            }),
            "{label}: {diags:?}"
        );
    }
    // A narrowing that lands on `int` is carried.
    let saves = saved(&[r#"var v = 5
state_save("v", v)"#]);
    assert_eq!(saves[0], ("v".to_string(), StateValue::Int(5)));
}

/// A container whose static element type is dynamic — an object literal, a
/// mixed list literal — has no leaf for the call's gate to find, so what is
/// inside it is left to the literal's own coercion and to the save. That
/// is not the typed route above, and it is pinned as it is: `i64` crosses
/// as a JSON number and reads back as `int` while it fits 32 bits, as a
/// double otherwise (which does no dynamic integer arithmetic); `u64` is
/// refused at the save; a narrow integer is refused by the verifier at the
/// literal's own coercion, before any call.
#[test]
fn integers_inside_a_dynamic_element_container_reach_the_save() {
    let saves = saved(&[r#"var v = [1, 7i64]
state_save("x", v)"#]);
    assert_eq!(
        saves[0],
        ("x".to_string(), StateValue::Records("[1,7]".to_string()))
    );
    let saves = saved(&[r#"var o = {"xs": [1, 7i64]}
state_save("x", o)"#]);
    assert_eq!(
        saves[0],
        (
            "x".to_string(),
            StateValue::Records("{\"xs\":[1,7]}".to_string())
        )
    );

    // Read back: an `int` while it fits 32 bits.
    let runs = session(&[
        r#"var v = [1, 7i64]
state_save("k", v)"#,
        r#"var rows = state_load("k")
print((rows[1] + 0).to_str())"#,
    ]);
    assert!(
        matches!(runs[1].outcome, ExecOutcome::Success { .. }),
        "{:?}",
        runs[1].outcome
    );
    assert_eq!(runs[1].stdout, "7\n");

    // Past 32 bits it comes back as a double, and a double is no integer
    // to the dynamic arithmetic.
    let runs = session(&[
        r#"var v = [1, 5000000000i64]
state_save("k", v)"#,
        r#"var rows = state_load("k")
print((rows[1] + 0).to_str())"#,
    ]);
    assert!(
        matches!(
            &runs[1].outcome,
            ExecOutcome::Trap {
                kind: TrapKind::DynTypeMismatch,
                ..
            }
        ),
        "{:?}",
        runs[1].outcome
    );
    assert_eq!(runs[1].stdout, "");

    // `u64` is refused at the save; the host is not reached.
    let host = CarryHost::new();
    let observed = run(
        r#"var v = [1, 1u64]
state_save("x", v)"#,
        &host,
        false,
    );
    assert_eq!(
        error_message(&observed),
        "auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize u64"
    );
    assert!(host.calls.lock().unwrap().is_empty());

    // A narrow integer does not get that far: the literal's own coercion
    // is refused by the verifier, with or without the call. A function in
    // such a container is refused there too, by the dynamic cast.
    for source in ["var v = [1, 1u8]", "var v = [1, 1u8]\nstate_save(\"x\", v)"] {
        let diags = compile(source, true).expect_err("a narrow integer in a mixed list");
        assert!(
            diags.iter().any(|d| d.contains("mir.dyn.whitelist")),
            "{source}: {diags:?}"
        );
    }
    for tail in ["var v = {\"f\": double}", "var v = [1, 2, double]"] {
        let source =
            format!("fn double(x int) int {{\n    return x * 2\n}}\n{tail}\nstate_save(\"x\", v)");
        let diags = compile(&source, true).expect_err("a function in a dynamic-element container");
        assert!(
            diags.iter().any(|d| d.contains("dyn-cast")),
            "{tail}: {diags:?}"
        );
    }
}

/// A number that is not finite has no JSON spelling. Bare or inside a
/// container it is refused by name and the host is not reached — it would
/// otherwise come back as text (`[NaN]`) that the reads refuse.
#[test]
fn a_number_that_is_not_finite_is_refused_at_the_save() {
    let refused = "auto.shell.save.v1: value cannot be serialized: a number that is not finite has no JSON spelling";
    for (label, source) in [
        ("NaN bare", r#"state_save("n", 5.0 % 0.0)"#),
        ("NaN in a list", r#"state_save("n", [5.0 % 0.0])"#),
        (
            "infinity in a list",
            r#"var big = 1.0
for i in 0..200 {
    big = big * 10000000.0
}
state_save("n", [big, 1.5])"#,
        ),
        (
            "NaN in a record",
            r#"type P { x float; y float }
var p = P { x: 1.5, y: 5.0 % 0.0 }
state_save("n", p)"#,
        ),
    ] {
        let host = CarryHost::new();
        let observed = run(source, &host, false);
        assert_eq!(error_message(&observed), refused, "{label}");
        assert!(host.saves.lock().unwrap().is_empty(), "{label}");
    }
    // A text that merely contains the spelling is carried as text.
    let saves = saved(&[r#"state_save("s", "[NaN]")"#]);
    assert_eq!(
        saves[0],
        ("s".to_string(), StateValue::Text("[NaN]".to_string()))
    );
    // A list whose text element contains it is still JSON.
    let saves = saved(&[r#"var xs = ["aNaNb", "infinite"]
state_save("xs", xs)"#]);
    assert_eq!(
        saves[0],
        (
            "xs".to_string(),
            StateValue::Records(r#"["aNaNb","infinite"]"#.to_string())
        )
    );
}

/// A host that writes non-BMP text as `\u` escapes gets replacement
/// characters back: the json primitive's parser does not pair surrogates
/// (a PLAN-117 boundary). A host that stores UTF-8 verbatim round-trips.
#[test]
fn surrogate_escapes_in_host_json_read_back_as_replacement_characters() {
    let observed = run_on(
        r#"var s = state_load_text("k")
print(s.len().to_str())"#,
        CarryHost::answering(r#""\ud83d\ude00""#),
        false,
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "2\n", "two U+FFFD");
    let observed = run_on(
        r#"var s = state_load_text("k")
print(s.len().to_str())"#,
        CarryHost::answering("\"a😀b\""),
        false,
    );
    assert_eq!(observed.stdout, "3\n", "verbatim UTF-8 round-trips");
}
