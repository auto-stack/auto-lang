//! PLAN-1150 (T-04): the public Shell host bridge — a real embedding host
//! composing `run_shell_script` over the two public crates only. Each case
//! names the plan row it closes (PLAN-1150 §6); the host is scripted, so the
//! oracle is the call sequence, the console report and the terminal outcome.

#![cfg(windows)]

use std::cell::RefCell;
use std::sync::atomic::AtomicBool;

use auto_lang_ace_host::shell_bridge::{
    run_shell_script, ShellHost, ShellHostError, ShellRun,
};
use auto_lang_core::{AceOutcome, AceRequest, AceRunReport};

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
}

impl FakeHost {
    fn new() -> Self {
        FakeHost {
            calls: RefCell::new(Vec::new()),
            deny: false,
            cancel: None,
            reenter: RefCell::new(None),
            status: 0,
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
            return Ok(ShellRun { status: 0, stdout: b"reentered\n".to_vec(), stderr: Vec::new() });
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
            other => format!("{other}-out\n").into_bytes(),
        };
        self.status = i32::from(cmd == "fail");
        if cmd == "fail" {
            self.status = 3;
        }
        Ok(ShellRun { status: self.status, stdout, stderr: Vec::new() })
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError> {
        self.calls.borrow_mut().push(format!("export {key}={value}"));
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
        AceOutcome::Diagnostic { stage, code, message, .. } => (format!("{stage}/{code}"), message.clone()),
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
        &request("print(\"a\")\nprint(system(\"echo marker\"))\nprint(\"b\")", true),
        &mut host,
    );
    assert!(matches!(report.outcome, AceOutcome::Success { .. }), "{:?}", report.outcome);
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
    assert!(matches!(report.outcome, AceOutcome::Success { .. }), "{:?}", report.outcome);
    assert_eq!(console_stdout(&report), "a.txt:b.txt\necho marker-out\n");
    assert_eq!(host.calls(), vec!["ls | sort .name", "echo marker"]);
}

/// V-04 (through the public entry): a host refusal is the run's own
/// diagnostic with the host's text; the host is not called again.
#[test]
fn v04_a_host_denial_is_the_runs_diagnostic() {
    let mut host = FakeHost::new();
    host.deny = true;
    let report = run_shell_script(&request("print(\"a\")\nvar m = system(\"x\")\nvar n = system(\"y\")", true), &mut host);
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
    let mut req = request("print(\"a\")\nvar m = system(\"one\")\nvar n = system(\"two\")\nprint(\"b\")", true);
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
    let report = run_shell_script(&request("var m = system(\"reenter\")\nprint(m)", true), &mut host);
    assert!(matches!(report.outcome, AceOutcome::Success { .. }), "{:?}", report.outcome);
    assert_eq!(console_stdout(&report), "reentered\n");
    let inner = host.reenter.borrow().clone().expect("the host started a nested run");
    assert!(inner.contains("host.reentry"), "{inner}");
}

/// V-10: `export` reaches the host with both texts; `exit(code)` is the
/// `av.exit` host failure carrying the code.
#[test]
fn v10_export_reaches_the_host_and_exit_carries_the_code() {
    let mut host = FakeHost::new();
    let report = run_shell_script(&request("print(\"before\")\nlet rc = export(\"K\", \"V\")\nexit(3)\nprint(\"after\")", true), &mut host);
    match &report.outcome {
        AceOutcome::HostFailure { code, message } => {
            assert_eq!(code, "av.exit");
            assert!(message.contains('3'), "{message}");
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
    assert_eq!(denied_code(&run_shell_script(&req, &mut host)), "ace.args/unsupported");

    let mut req = request("print(\"x\")", true);
    req.input = Some("payload");
    assert_eq!(denied_code(&run_shell_script(&req, &mut host)), "ace.input/unsupported");

    let mut req = request("print(\"x\")", true);
    req.entry_def_id = "d_other";
    assert_eq!(denied_code(&run_shell_script(&req, &mut host)), "ace.entry/unsupported");

    let caps = ["foreign.scalar".to_string()];
    let mut req = request("print(\"x\")", true);
    req.capabilities = &caps;
    assert_eq!(denied_code(&run_shell_script(&req, &mut host)), "ace.capability/unsupported");

    // A script that prints without the console lane selected fails closed.
    let report = run_shell_script(&request("print(\"x\")", false), &mut host);
    assert_eq!(denied_code(&report), "ace.console/required");
    assert!(host.calls().is_empty(), "no request reached the host: {:?}", host.calls());
}

/// A source error is reported with its own stage; nothing runs. (Float
/// literals are legal on this lane, so the error here is an unknown function.)
#[test]
fn a_source_error_is_reported_before_anything_runs() {
    let mut host = FakeHost::new();
    let report = run_shell_script(&request("print(nosuchfn(1))", true), &mut host);
    let (code, message) = diagnostic(&report);
    assert!(code.starts_with("bind/") || code.starts_with("text/"), "{code}");
    assert!(message.contains("nosuchfn"), "{message}");
    assert!(host.calls().is_empty());
}
