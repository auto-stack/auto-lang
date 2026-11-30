//! PLAN-1150: the `shell.host/1` builtin lane end to end on AV.
//!
//! Ordinary Auto source with `shell.host/1` requested and a fake host attached
//! for the run (the PLAN-1124 recipe). Each case names the plan row it
//! closes (PLAN-1150 §6). The host is a script: it records every call it
//! receives and answers from a table, so the oracle is the call sequence, the
//! captured console bytes, the terminal outcome and the guest arena's ledger —
//! never the host's own echo.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::host::HostError;
use ace_av_core::shell_host::{ShellHostProvider, ShellRun, MAX_TEXT_BYTES};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const SHELL: &str = "shell.host/1";
const ROWS: &[u8] = br#"[{"name":"a.txt"},{"name":"b.txt"}]"#;

/// A scripted shell host.
struct FakeHost {
    calls: Arc<Mutex<Vec<String>>>,
    deny: bool,
    oversized: bool,
    /// Set (by address) inside `run`: the callback raises the run's cancel flag.
    cancel: Option<Arc<AtomicBool>>,
    status: i32,
}

impl ShellHostProvider for FakeHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, HostError> {
        self.calls.lock().unwrap().push(cmd.to_string());
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::SeqCst);
        }
        if self.deny {
            return Err(HostError::Io("policy: blocked".into()));
        }
        if self.oversized {
            return Ok(ShellRun {
                status: 0,
                stdout: vec![b'x'; MAX_TEXT_BYTES + 1],
                stderr: Vec::new(),
            });
        }
        let (stdout, stderr): (Vec<u8>, Vec<u8>) = match cmd {
            "ls | sort .name" => (ROWS.to_vec(), Vec::new()),
            "empty" => (b"[]".to_vec(), Vec::new()),
            "noisy" => (b"out\n".to_vec(), b"err\n".to_vec()),
            "flood" => (vec![b'o'; 600 * 1024], vec![b'e'; 600 * 1024]),
            "huge" => (
                format!("[{}]", vec!["0"; 70_000].join(",")).into_bytes(),
                Vec::new(),
            ),
            "many" => {
                let record = format!("{{\"name\":\"a.txt\",\"pad\":\"{}\"}}", "p".repeat(200));
                (
                    format!("[{}]", vec![record.as_str(); 3_000].join(",")).into_bytes(),
                    Vec::new(),
                )
            }
            other => (format!("{other}-out\n").into_bytes(), Vec::new()),
        };
        self.status = i32::from(cmd == "fail");
        if cmd == "fail" {
            self.status = 3;
        }
        Ok(ShellRun {
            status: self.status,
            stdout,
            stderr,
        })
    }

    fn last_status(&mut self) -> i32 {
        self.status
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), HostError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("export {key}={value}"));
        Ok(())
    }
}

struct Opts {
    capability: bool,
    deny: bool,
    oversized: bool,
    cancel: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            capability: true,
            deny: false,
            oversized: false,
            cancel: false,
        }
    }
}

fn compile(source: &str, capability: bool) -> Result<LoadedModule, Vec<String>> {
    let caps: Vec<String> = if capability {
        vec![SHELL.to_string()]
    } else {
        Vec::new()
    };
    let path = "plan1150.at";
    let checked =
        ace_core::source::adapter::compile_language_source_with(source, path, &caps, |program| {
            ace_source_query::instances::instantiate_auto_program(program, path, &caps)
        })
        .map_err(|ds| {
            let lines: Vec<String> = ds
                .iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect();
            lines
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
    stderr: String,
    calls: Vec<String>,
    arena: ExecTrace,
}

fn run(source: &str, opts: Opts) -> Observed {
    let loaded = compile(source, opts.capability).unwrap_or_else(|ds| panic!("compile: {ds:?}"));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let cancel = Arc::new(AtomicBool::new(false));
    let host = Arc::new(Mutex::new(FakeHost {
        calls: calls.clone(),
        deny: opts.deny,
        oversized: opts.oversized,
        cancel: if opts.cancel {
            Some(cancel.clone())
        } else {
            None
        },
        status: 0,
    }));
    let shared: Arc<Mutex<dyn ShellHostProvider>> = host;
    let mut capture = ConsoleCapture::default();
    let (outcome, arena) = ace_av_core::shell_host::with_host(Some(shared), || {
        execute_sched(&loaded, &ExecLimits::default(), &cancel, &mut capture)
    });
    let calls = calls.lock().unwrap().clone();
    Observed {
        outcome,
        stdout: String::from_utf8(capture.stdout).expect("console UTF-8"),
        stderr: String::from_utf8(capture.stderr).expect("console UTF-8"),
        calls,
        arena,
    }
}

/// The arena ledger closes: every allocation is released.
fn assert_arena_closed(arena: &ExecTrace) -> usize {
    let arena = arena.arena.as_ref().expect("text and list arena");
    let mut allocations: Vec<_> = arena.alloc_events().into_iter().map(|e| e.id).collect();
    let mut releases: Vec<_> = arena.free_events().into_iter().map(|e| e.id).collect();
    allocations.sort_unstable();
    releases.sort_unstable();
    assert_eq!(allocations, releases);
    assert_eq!(arena.live(), 0);
    allocations.len()
}

const PILOT: &str = r#"var rows = shell_query("ls | sort .name")
print(rows[0].name + ":" + rows[1].name)
var marker = system("echo marker")
print(marker)"#;

/// V-01: with the capability the bare name resolves to a host import of the
/// catalog's symbol.
#[test]
fn v01_shell_names_resolve_to_host_imports_when_requested() {
    let loaded = compile(
        r#"var m = system("x")
print(m)"#,
        true,
    )
    .expect("compile");
    let symbols: Vec<&str> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.symbol.as_str())
        .collect();
    assert!(symbols.contains(&"auto.shell.system.v1"), "{symbols:?}");
}

/// V-01: without the capability the catalog stays out of resolution — a
/// named source diagnostic, the same text an unknown function gets.
#[test]
fn v01_shell_names_stay_unresolved_without_the_capability() {
    let diags = compile(
        r#"var m = system("x")
print(m)"#,
        false,
    )
    .expect_err("must not resolve");
    assert!(
        diags
            .iter()
            .any(|d| d.contains("no function named `system`")),
        "{diags:?}"
    );
}

/// V-01: the script's own function wins over the builtin; the host is never called.
#[test]
fn v01_the_scripts_own_function_wins_over_the_builtin() {
    let observed = run(
        r#"fn system(x) {
    return "mine"
}
print(system("echo marker"))"#,
        Opts::default(),
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    assert_eq!(observed.stdout, "mine\n");
    assert!(observed.calls.is_empty(), "{:?}", observed.calls);
}

/// V-01: a wrong argument type picks no overload — a named diagnostic.
#[test]
fn v01_a_wrong_argument_type_is_a_named_diagnostic() {
    let diags = compile(r#"let m = system(42)"#, true).expect_err("no overload");
    assert!(
        diags
            .iter()
            .any(|d| d.contains("shell host builtin `system` has no overload")),
        "{diags:?}"
    );
}

/// V-02: `system()` returns the captured stdout minus its trailing newline.
#[test]
fn v02_system_returns_stdout_without_the_trailing_newline() {
    let observed = run(
        r#"var marker = system("echo marker")
print(marker)"#,
        Opts::default(),
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    assert_eq!(observed.stdout, "echo marker-out\n");
    assert_eq!(observed.calls, vec!["echo marker"]);
}

/// V-03: multi-byte text crosses byte for byte on both streams of the call.
#[test]
fn v03_multi_byte_text_round_trips() {
    let observed = run(
        r#"let m = system("中文😀")
print(m)
print(m.len())"#,
        Opts::default(),
    );
    assert!(matches!(observed.outcome, ExecOutcome::Success { .. }));
    // "中文😀-out" is seven Unicode scalars.
    assert_eq!(observed.stdout, "中文😀-out\n7\n");
}

/// V-04: a host denial ends the evaluation with the host's own text; the host
/// is not called again in that run and nothing after the call prints.
#[test]
fn v04_a_host_denial_ends_the_run_with_the_hosts_text() {
    let observed = run(
        r#"print("a")
var m = system("x")
print(m)
var n = system("y")"#,
        Opts {
            deny: true,
            ..Opts::default()
        },
    );
    match observed.outcome {
        ExecOutcome::Error { message, span } => {
            assert_eq!(message, "policy: blocked");
            assert!(span.is_some(), "the failing call carries its span");
        }
        other => panic!("expected Error, got {other:?}"),
    }
    assert_eq!(observed.stdout, "a\n");
    assert_eq!(observed.calls, vec!["x"]);
}

/// V-05: over the text budget is a resource denial, never a truncated success.
#[test]
fn v05_over_the_text_budget_is_a_resource_denial() {
    let observed = run(
        r#"var m = system("big")
print(m)"#,
        Opts {
            oversized: true,
            ..Opts::default()
        },
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Resource { .. }),
        "{:?}",
        observed.outcome
    );
    assert!(observed.stdout.is_empty());
}

/// V-05: records over the json node budget are the same kind of resource
/// denial — not a text error dressed up as one.
#[test]
fn v05_records_over_the_json_budget_are_a_resource_denial() {
    let observed = run(
        r#"var rows = shell_query("huge")
print("unreachable")"#,
        Opts::default(),
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Resource { .. }),
        "{:?}",
        observed.outcome
    );
    assert!(observed.stdout.is_empty());
}

/// V-06: host values live in the guest's slots under the live-slot budget.
/// Records and captured texts are detached Rust-owned values, not arena
/// allocations (the release itself is measured with a counting allocator in
/// `tests/p1150_release.rs`); what this lane case pins is the bound: holding
/// more than the budget allows ends the run as `Resource { SlotBytes }`, and
/// the arena ledger still closes.
#[test]
fn v06_host_values_are_bounded_by_the_live_slot_budget() {
    // Twelve held answers of 3,000 padded records each: well over the
    // 8 MiB live-slot budget once they sit in the script's variables.
    let mut source = String::new();
    for i in 0..12 {
        source.push_str(&format!("let a{i} = shell_query(\"many\")\n"));
    }
    source.push_str("print(\"unreachable\")");
    let observed = run(&source, Opts::default());
    assert!(
        matches!(
            observed.outcome,
            ExecOutcome::Resource {
                kind: ace_av_core::contract::ResourceKind::SlotBytes,
                ..
            }
        ),
        "{:?}",
        observed.outcome
    );
    assert!(observed.stdout.is_empty());
    assert_arena_closed(&observed.arena);
}

/// V-07: a cancel raised inside the callback is observed right after it — the
/// next builtin is not dispatched and the next print produces nothing.
#[test]
fn v07_a_cancel_raised_inside_the_callback_stops_the_next_dispatch() {
    let observed = run(
        r#"print("a")
var m = system("one")
var n = system("two")
print("b")"#,
        Opts {
            cancel: true,
            ..Opts::default()
        },
    );
    assert_eq!(observed.outcome, ExecOutcome::Cancelled);
    assert_eq!(observed.stdout, "a\n");
    assert_eq!(observed.calls, vec!["one"]);
}

/// V-11: records from `shell_query` read by index and by field — the
/// auto-shell PLAN-084 pilot script, verbatim.
#[test]
fn v11_records_from_shell_query_read_by_index_and_field() {
    let observed = run(PILOT, Opts::default());
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "a.txt:b.txt\necho marker-out\n");
    assert_eq!(observed.calls, vec!["ls | sort .name", "echo marker"]);
    assert_arena_closed(&observed.arena);
}

/// V-12: an empty query is an empty list; the script goes on.
#[test]
fn v12_an_empty_query_is_an_empty_list() {
    let observed = run(
        r#"var rows = shell_query("empty")
print("ok")"#,
        Opts::default(),
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "ok\n");
}

/// V-08 (lane half): console printing and shell callbacks share one run, in order.
#[test]
fn v08_console_and_callbacks_share_one_run() {
    let observed = run(
        r#"print("a")
print(system("echo marker"))
print("b")"#,
        Opts::default(),
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "a\necho marker-out\nb\n");
}

/// V-10 (lane half): `export` reaches the host with both texts and reports 0;
/// `system_status` reads back the last run's status.
#[test]
fn v10_export_reaches_the_host_and_status_reads_back() {
    let observed = run(
        r#"let rc = export("K", "V")
let s = system("fail")
print(rc)
print(system_status())"#,
        Opts::default(),
    );
    assert_eq!(observed.stdout, "0\n3\n");
    assert_eq!(observed.calls, vec!["export K=V", "fail"]);
}

/// V-10 (lane half): `exit(code)` ends the evaluation with that code.
#[test]
fn v10_exit_ends_the_evaluation_with_the_code() {
    let observed = run(
        r#"print("before")
exit(3)
print("after")"#,
        Opts::default(),
    );
    assert_eq!(observed.outcome, ExecOutcome::Exit { code: 3 });
    assert_eq!(observed.stdout, "before\n");
}

/// `shell_run` reports the status of a run the host itself printed, and its
/// captured streams are the run's console output — in program order, stdout
/// and stderr each on its own stream, nothing trimmed.
#[test]
fn shell_run_writes_its_streams_to_the_console_and_returns_the_status() {
    let observed = run(
        r#"print("before")
let rc = shell_run("noisy")
print(rc)
print(system_status())"#,
        Opts::default(),
    );
    assert!(
        matches!(observed.outcome, ExecOutcome::Success { .. }),
        "{:?}",
        observed.outcome
    );
    assert_eq!(observed.stdout, "before\nout\n0\n0\n");
    assert_eq!(observed.stderr, "err\n");
    assert_eq!(observed.calls, vec!["noisy"]);
}

/// With no host attached the builtin fails closed by name — it never
/// pretends the call succeeded.
#[test]
fn without_an_attached_host_the_builtin_fails_closed() {
    let loaded = compile(
        r#"var m = system("x")
print(m)"#,
        true,
    )
    .expect("compile");
    let mut capture = ConsoleCapture::default();
    let (outcome, _) = execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut capture,
    );
    match outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("no host attached"), "{message}");
        }
        other => panic!("expected a named Error, got {other:?}"),
    }
    assert!(capture.stdout.is_empty());
}

/// `shell_run` output past the console run budget is the same resource
/// denial as a print that overflows it. The step budget is raised here so
/// that the byte budget, not the fuel, is what gives.
#[test]
fn shell_run_output_over_the_console_run_budget_is_a_resource_denial() {
    let loaded = compile(r#"let rc = shell_run("flood")"#, true).expect("compile");
    let calls = Arc::new(Mutex::new(Vec::new()));
    let shared: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(FakeHost {
        calls: calls.clone(),
        deny: false,
        oversized: false,
        cancel: None,
        status: 0,
    }));
    let limits = ExecLimits {
        max_steps: 10_000_000,
        ..ExecLimits::default()
    };
    let mut capture = ConsoleCapture::default();
    let (outcome, _) = ace_av_core::shell_host::with_host(Some(shared), || {
        execute_sched(&loaded, &limits, &CancelFlag::new(false), &mut capture)
    });
    assert!(
        matches!(
            outcome,
            ExecOutcome::Resource {
                kind: ace_av_core::contract::ResourceKind::ConsoleOutput,
                ..
            }
        ),
        "{outcome:?}"
    );
    assert_eq!(calls.lock().unwrap().as_slice(), ["flood"]);
}
