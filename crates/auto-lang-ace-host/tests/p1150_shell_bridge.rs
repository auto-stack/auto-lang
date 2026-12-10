//! PLAN-1150 (T-04): the public Shell host bridge — a real embedding host
//! composing `run_shell_script` over the two public crates only. Each case
//! names the plan row it closes (PLAN-1150 §6); the host is scripted, so the
//! oracle is the call sequence, the console report and the terminal outcome.

#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::sync::atomic::AtomicBool;

use auto_lang_ace_host::shell_bridge::{run_shell_script, ShellHost, ShellHostError, ShellRun};
use auto_host_runtime::{AceOutcome, AceRequest, AceRunReport};

const PILOT: &str = r#"var rows = shell_query("ls | sort .name")
print(rows[0].name + ":" + rows[1].name)
var marker = system("echo marker")
print(marker)"#;

/// A scripted shell host. It answers from a table and records what it was asked.
struct FakeHost {
    calls: RefCell<Vec<String>>,
    deny: bool,
    /// The run's cancel flag (the same `AtomicBool` the request passes):
    /// raised inside the callback.
    cancel: Option<*const AtomicBool>,
    /// From inside `run`, start a nested `run_shell_script` and keep its
    /// outcome code.
    reenter: RefCell<Option<String>>,
    status: i32,
    /// Answer the one query with a nested member chain.
    deep: bool,
}

impl FakeHost {
    fn new() -> Self {
        FakeHost {
            calls: RefCell::new(Vec::new()),
            deny: false,
            cancel: None,
            reenter: RefCell::new(None),
            status: 0,
            deep: false,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl ShellHost for FakeHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        self.calls.borrow_mut().push(cmd.to_string());
        if cmd == "reenter" {
            let request = AceRequest::simple("var m = system(\"inner\")\nprint(m)");
            let report = run_shell_script(&request, self);
            *self.reenter.borrow_mut() = Some(format!("{:?}", report.outcome));
            return Ok(ShellRun {
                status: 0,
                stdout: b"reentered\n".to_vec(),
                stderr: Vec::new(),
            });
        }
        if let Some(flag) = self.cancel {
            // SAFETY: the test owns the flag for the whole run.
            unsafe { (*flag).store(true, std::sync::atomic::Ordering::SeqCst) };
        }
        if self.deny {
            return Err(ShellHostError::Denied("policy: blocked".into()));
        }
        let stdout: Vec<u8> = match cmd {
            "ls | sort .name" => br#"[{"name":"a.txt"},{"name":"b.txt"}]"#.to_vec(),
            "x" if self.deep => br#"[{"a":{"b":{"c":"deep"}}}]"#.to_vec(),
            // A query answered with records, by a command that exited 3.
            "jfail" => b"[]".to_vec(),
            other => format!("{other}-out\n").into_bytes(),
        };
        self.status = i32::from(cmd == "fail");
        if cmd == "fail" || cmd == "jfail" {
            self.status = 3;
        }
        Ok(ShellRun {
            status: self.status,
            stdout,
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        self.status
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError> {
        self.calls
            .borrow_mut()
            .push(format!("export {key}={value}"));
        Ok(())
    }
}

fn request<'a>(source: &'a str, console: bool) -> AceRequest<'a> {
    AceRequest {
        source,
        entry_def_id: "d_main",
        capabilities: &[],
        grants: &[],
        provider: None,
        wall: None,
        cancel: None,
        console,
        args: &[],
        input: None,
    }
}

fn console_stdout(report: &AceRunReport) -> String {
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

fn denied_code(report: &AceRunReport) -> String {
    match &report.outcome {
        AceOutcome::Denied { code, .. } => code.clone(),
        other => panic!("expected a denial, got {other:?}"),
    }
}

/// V-08: printing and the callbacks share one run, in source order.
#[test]
fn v08_console_and_callbacks_share_one_run() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request(
            "print(\"a\")\nprint(system(\"echo marker\"))\nprint(\"b\")",
            true,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "a\necho marker-out\nb\n");
    assert_eq!(host.calls(), vec!["echo marker"]);
    assert_eq!(report.engine, "av");
}

/// V-11 (through the public entry): the auto-shell PLAN-084 pilot script,
/// verbatim — records read by index and field, text captured by `system()`.
#[test]
fn v11_the_pilot_script_runs_through_the_public_entry() {
    let mut host = FakeHost::new();
    let report = run_shell_script(&request(PILOT, true), &mut host);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "a.txt:b.txt\necho marker-out\n");
    assert_eq!(host.calls(), vec!["ls | sort .name", "echo marker"]);
}

/// V-04 (through the public entry): a host refusal is the run's own
/// diagnostic with the host's text; the host is not called again.
#[test]
fn v04_a_host_denial_is_the_runs_diagnostic() {
    let mut host = FakeHost::new();
    host.deny = true;
    let report = run_shell_script(
        &request(
            "print(\"a\")\nvar m = system(\"x\")\nvar n = system(\"y\")",
            true,
        ),
        &mut host,
    );
    let (code, message) = diagnostic(&report);
    assert_eq!(code, "run/av.error");
    assert_eq!(message, "shell.denied: policy: blocked");
    assert_eq!(console_stdout(&report), "a\n");
    assert_eq!(host.calls(), vec!["x"]);
}

/// V-07 (through the public entry): the request's own cancel flag, raised
/// inside the callback, ends the run; the next builtin never reaches the host.
#[test]
fn v07_the_requests_cancel_flag_ends_the_run() {
    let flag = Box::new(AtomicBool::new(false));
    let mut host = FakeHost::new();
    host.cancel = Some(&*flag as *const AtomicBool);
    let mut req = request(
        "print(\"a\")\nvar m = system(\"one\")\nvar n = system(\"two\")\nprint(\"b\")",
        true,
    );
    req.cancel = Some(&flag);
    let report = run_shell_script(&req, &mut host);
    assert_eq!(report.outcome, AceOutcome::Cancelled);
    assert_eq!(console_stdout(&report), "a\n");
    assert_eq!(host.calls(), vec!["one"]);
}

/// V-09: a run started from inside a host callback is refused by name; the
/// outer run goes on to completion.
#[test]
fn v09_a_nested_run_from_a_host_callback_is_refused_by_name() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request("var m = system(\"reenter\")\nprint(m)", true),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "reentered\n");
    let inner = host
        .reenter
        .borrow()
        .clone()
        .expect("the host started a nested run");
    assert!(inner.contains("host.reentry"), "{inner}");
}

/// V-10: `export` reaches the host with both texts; `exit(code)` is the
/// `av.exit` host failure carrying the code.
#[test]
fn v10_export_reaches_the_host_and_exit_carries_the_code() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request(
            "print(\"before\")\nlet rc = export(\"K\", \"V\")\nexit(3)\nprint(\"after\")",
            true,
        ),
        &mut host,
    );
    match &report.outcome {
        AceOutcome::HostFailure { code, message } => {
            assert_eq!(code, "av.exit");
            assert_eq!(message, "process exit requested: 3");
        }
        other => panic!("expected av.exit, got {other:?}"),
    }
    assert_eq!(console_stdout(&report), "before\n");
    assert_eq!(host.calls(), vec!["export K=V"]);
}

/// The request's unsupported inputs are named refusals, never silent drops.
#[test]
fn unsupported_request_inputs_are_refused_by_name() {
    let mut host = FakeHost::new();
    let mut req = request("print(\"x\")", true);
    req.args = &["--flag"];
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.args/unsupported"
    );

    let mut req = request("print(\"x\")", true);
    req.input = Some("payload");
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.input/unsupported"
    );

    let mut req = request("print(\"x\")", true);
    req.entry_def_id = "d_other";
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.entry/unsupported"
    );

    let caps = ["foreign.scalar".to_string()];
    let mut req = request("print(\"x\")", true);
    req.capabilities = &caps;
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.capability/unsupported"
    );

    // Per-run grants and a provider are not this lane's to take: refused by
    // name, never ignored.
    let grants = ["console.stdout".to_string()];
    let mut req = request("print(\"x\")", true);
    req.grants = &grants;
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.grant/unsupported"
    );

    let mut req = request("print(\"x\")", true);
    req.provider = Some("foreign.scalar");
    assert_eq!(
        denied_code(&run_shell_script(&req, &mut host)),
        "ace.provider/unsupported"
    );

    assert!(
        host.calls().is_empty(),
        "no request reached the host: {:?}",
        host.calls()
    );
}

/// A script that writes to the console — by printing or through `shell_run` —
/// needs the console lane, and the refusal comes BEFORE any host callback:
/// `Denied` means nothing ran.
#[test]
fn a_console_script_without_the_console_lane_is_refused_before_any_host_call() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request("var m = system(\"side-effect\")\nprint(m)", false),
        &mut host,
    );
    assert_eq!(denied_code(&report), "ace.console/required");
    assert!(
        host.calls().is_empty(),
        "the host was never called: {:?}",
        host.calls()
    );
    assert!(
        report.console.is_none(),
        "nothing was captured: {:?}",
        report.console
    );

    let report = run_shell_script(
        &request("let rc = shell_run(\"side-effect\")", false),
        &mut host,
    );
    assert_eq!(denied_code(&report), "ace.console/required");
    assert!(
        host.calls().is_empty(),
        "the host was never called: {:?}",
        host.calls()
    );

    // A script that only talks to the host needs no console lane.
    let report = run_shell_script(&request("export(\"K\", \"V\")", false), &mut host);
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(host.calls(), vec!["export K=V"]);
}

/// `shell_run`'s captured streams are the run's console output: they land in
/// the console report in program order, and the status is the return value.
#[test]
fn shell_run_output_reaches_the_console_report_in_program_order() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request(
            "print(\"before\")\nlet rc = shell_run(\"noisy\")\nprint(rc)",
            true,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "before\nnoisy-out\n0\n");
    assert_eq!(host.calls(), vec!["noisy"]);
}

/// A host whose shell has a structured query path serves `shell_query` from
/// it for the pipelines it knows; any other query falls back to the default
/// through its named entry point.
struct SplitHost {
    runs: RefCell<Vec<String>>,
    queries: RefCell<Vec<String>>,
    status: Cell<i32>,
}

impl ShellHost for SplitHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
        self.runs.borrow_mut().push(cmd.to_string());
        // The one command the fallback test uses answers with records and
        // exits 5.
        let (stdout, status) = if cmd == "dir /b" {
            (b"[\"a.txt\"]".to_vec(), 5)
        } else {
            (format!("{cmd}-out\n").into_bytes(), 0)
        };
        self.status.set(status);
        Ok(ShellRun {
            status,
            stdout,
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        self.status.get()
    }

    fn query(&mut self, cmd: &str) -> Result<String, ShellHostError> {
        self.queries.borrow_mut().push(cmd.to_string());
        if cmd != "ls" {
            // Not this path's to answer: the default, by name. Calling
            // `query` here would be this override again.
            return self.query_from_run(cmd);
        }
        Ok("[{\"name\":\"q.txt\"}]".into())
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
        Ok(())
    }
}

/// `shell_query` goes to the host's `query`, `system` to its `run`: one host,
/// two paths, each called for its own builtin.
#[test]
fn shell_query_is_served_by_the_hosts_query_path() {
    let mut host = SplitHost {
        runs: RefCell::new(Vec::new()),
        queries: RefCell::new(Vec::new()),
        status: Cell::new(0),
    };
    // A record member is Dyn: it reaches `print` through a text join.
    let report = run_shell_script(
        &request("var rows = shell_query(\"ls\")\nprint(rows[0].name + \"\")\nprint(system(\"echo hi\"))", true),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "q.txt\necho hi-out\n");
    assert_eq!(*host.queries.borrow(), vec!["ls"]);
    assert_eq!(*host.runs.borrow(), vec!["echo hi"]);
}

/// V-22: a `query` override that serves only some pipelines falls back to the
/// captured stdout for the rest, by the default's name — no recursion — and
/// the fallback command's exit status is what `system_status()` reports.
#[test]
fn a_query_override_falls_back_to_the_captured_stdout_by_name() {
    let mut host = SplitHost {
        runs: RefCell::new(Vec::new()),
        queries: RefCell::new(Vec::new()),
        status: Cell::new(0),
    };
    let report = run_shell_script(
        &request(
            "var list = shell_query(\"dir /b\")\nprint(list[0] + \"\")\nprint(system_status())",
            true,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    assert_eq!(console_stdout(&report), "a.txt\n5\n");
    assert_eq!(*host.queries.borrow(), vec!["dir /b"]);
    assert_eq!(*host.runs.borrow(), vec!["dir /b"]);
}

/// V-21: `system_status()` is the host's own notion of the last command's
/// exit status. A query served by the default path ran a command too, and
/// that command's status is what the script reads afterwards — the same as
/// after a `shell_run`.
#[test]
fn system_status_after_a_default_query_reports_that_commands_exit_code() {
    let mut host = FakeHost::new();
    let report = run_shell_script(
        &request(
            "var rows = shell_query(\"jfail\")\nprint(system_status())\nshell_run(\"fail\")\nprint(system_status())",
            true,
        ),
        &mut host,
    );
    assert!(
        matches!(report.outcome, AceOutcome::Success { .. }),
        "{:?}",
        report.outcome
    );
    // `shell_run` shows what it captured, so its stdout is in the console
    // between the two status lines.
    assert_eq!(console_stdout(&report), "3\nfail-out\n3\n");
    assert_eq!(host.calls(), vec!["jfail", "fail"]);
}

/// The entry is safe to call from a 1 MiB thread (the Windows main-thread
/// default): a member chain deep enough to overflow the front end on a small
/// stack compiles on the VM-stack thread and runs on the caller's.
#[test]
fn a_deep_member_chain_compiles_on_a_small_caller_stack() {
    let result = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let mut host = FakeHost::new();
            host.deep = true;
            let report = run_shell_script(
                &request(
                    "var rows = shell_query(\"x\")\nprint(rows[0].a.b.c + \"\")",
                    true,
                ),
                &mut host,
            );
            (
                matches!(report.outcome, AceOutcome::Success { .. }),
                console_stdout(&report),
            )
        })
        .expect("spawn the 1 MiB thread")
        .join()
        .expect("the 1 MiB thread does not overflow");
    assert_eq!(result, (true, "deep\n".to_string()));
}

/// A source error is reported with its own stage; nothing runs. (Float
/// literals are legal on this lane, so the error here is an unknown function.)
#[test]
fn a_source_error_is_reported_before_anything_runs() {
    let mut host = FakeHost::new();
    let report = run_shell_script(&request("print(nosuchfn(1))", true), &mut host);
    let (code, message) = diagnostic(&report);
    assert!(
        code.starts_with("bind/") || code.starts_with("text/"),
        "{code}"
    );
    assert!(message.contains("nosuchfn"), "{message}");
    assert!(host.calls().is_empty());
}
