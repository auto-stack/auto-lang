//! PLAN-1150: the public Shell host bridge — [`ShellHost`] and
//! [`run_shell_script`].
//!
//! An embedding host hands its shell operations to AV scripts through the
//! `shell.host/1` builtins (`system`, `shell_query`, `shell_run`,
//! `system_status`, `export`, `exit`). The source compiles on the ordinary
//! Auto lane (PLAN-1124) — top-level statements need no `fn main` — and runs
//! once on the calling thread with the host attached. Nothing here retries the
//! AutoVM or a system shell: a host refusal comes back as the run's own error,
//! carrying the host's text.
//!
//! The signatures carry no ACE internal type. `ShellHost` is implemented by
//! the embedder and `run_shell_script` takes the same `AceRequest` every other
//! entry takes: `console` authorizes printing, `cancel` is the host's own
//! flag (the host may raise it inside a callback), `wall` bounds the run.

use std::cell::Cell;

use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::{execute_sched, CancelFlag};
use ace_av_core::host::HostError;
use ace_av_core::shell_host::ShellHostProvider;
use auto_lang_core::{AceConsoleReport, AceRequest, AceRunReport};

/// The capability the script is compiled with; it is what makes the bare
/// builtin names resolve (a script's own function of the same name wins).
pub const SHELL_HOST_CAPABILITY: &str = "shell.host/1";

/// One shell run as the host reports it: the exit status plus the captured
/// streams. A non-zero status is a normal result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellRun {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Why the host could not serve a call. Both carry the host's own diagnostic
/// text; the run ends with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellHostError {
    /// The host's policy refused the command.
    Denied(String),
    /// The command could not be run at all.
    Failed(String),
}

impl ShellHostError {
    fn to_host(self) -> HostError {
        match self {
            ShellHostError::Denied(text) => HostError::Io(format!("shell.denied: {text}")),
            ShellHostError::Failed(text) => HostError::Io(format!("shell.failed: {text}")),
        }
    }
}

/// The embedding host's shell operations behind the `shell.host/1` builtins.
/// Every method is called synchronously on the thread that called
/// [`run_shell_script`].
pub trait ShellHost {
    /// Run `cmd` through the host shell and capture its output. Print nothing
    /// here for `system()`'s sake — the captured stdout is the return value.
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError>;
    /// Export an environment variable.
    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError>;
}

/// Bridges a borrowed `ShellHost` to the executor's provider trait for the
/// duration of one run.
struct HostAdapter<'a> {
    host: &'a mut dyn ShellHost,
    last_status: Cell<i32>,
}

// SAFETY: the adapter never leaves the thread `run_shell_script` was called
// on — `attach_borrowed` stores it in this thread's slot and its scope ends
// before that function returns. The provider trait requires `Send` for the
// shared (Arc) attachment form, which this bridge does not use.
unsafe impl Send for HostAdapter<'_> {}

impl ShellHostProvider for HostAdapter<'_> {
    fn run(&mut self, cmd: &str) -> Result<ace_av_core::shell_host::ShellRun, HostError> {
        let run = self.host.run(cmd).map_err(ShellHostError::to_host)?;
        self.last_status.set(run.status);
        Ok(ace_av_core::shell_host::ShellRun {
            status: run.status,
            stdout: run.stdout,
            stderr: run.stderr,
        })
    }

    fn last_status(&mut self) -> i32 {
        self.last_status.get()
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), HostError> {
        self.host.export(key, value).map_err(ShellHostError::to_host)
    }
}

/// Run one script through the `shell.host/1` builtins on the calling thread.
///
/// `request.source` is ordinary Auto source — top-level statements are the
/// script body — compiled with the shell host capability and executed once
/// with `host` attached. The console report carries what the script printed
/// (authorized by `request.console`). The outcome is the run's own terminal
/// state: a host refusal is `Diagnostic { stage: "run", .. }` with the host's
/// text, the cancel flag yields `Cancelled`, `exit(code)` is the `av.exit`
/// host failure whose message carries the code.
pub fn run_shell_script(request: &AceRequest<'_>, host: &mut dyn ShellHost) -> AceRunReport {
    if ace_av_core::shell_host::inside_host_call() {
        return crate::denied_report(
            "host.reentry",
            "reentrant shell host call: a script run started from inside a shell host callback is refused",
        );
    }
    if !request.args.is_empty() {
        return crate::denied_report(
            "ace.args/unsupported",
            "the shell script lane takes no argv; the request is refused rather than silently dropped",
        );
    }
    if request.input.is_some() {
        return crate::denied_report(
            "ace.input/unsupported",
            "the shell script lane takes no stdin text; the request is refused rather than silently dropped",
        );
    }
    if request.entry_def_id != "d_main" {
        return crate::denied_report(
            "ace.entry/unsupported",
            "the shell script lane runs the script's implicit entry `d_main`",
        );
    }
    if !request.capabilities.is_empty() {
        return crate::denied_report(
            "ace.capability/unsupported",
            "the shell script lane grants exactly `shell.host/1`; other capabilities are refused",
        );
    }

    let caps = vec![SHELL_HOST_CAPABILITY.to_string()];
    let path = "p1150.at";
    let checked = match ace_core::source::adapter::compile_language_source_with(
        request.source,
        path,
        &caps,
        |program| ace_source_query::instances::instantiate_auto_program(program, path, &caps),
    ) {
        Ok(checked) => checked,
        Err(diags) => return crate::diag_list_report(&diags),
    };
    let mir = match ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0) {
        Ok(mir) => mir,
        Err(e) => return crate::diag_report("lower", &e.code(), format!("{e:?}"), None),
    };
    if let Err(e) = ace_av_core::verify_mir(&mir) {
        return crate::diag_report("verify", "ace.mir/verify-failed", format!("{e:?}"), None);
    }
    let loaded = match crate::wire_admit(&mir, None) {
        Ok(loaded) => loaded,
        Err(report) => return report,
    };

    let mut adapter = HostAdapter { host, last_status: Cell::new(0) };
    let mut cap = ConsoleCapture::default();
    let fallback = CancelFlag::new(false);
    let (outcome, _trace) = {
        let _scope = ace_av_core::shell_host::attach_borrowed(&mut adapter);
        execute_sched(&loaded, &crate::limits_from(request), crate::cancel_flag(request, &fallback), &mut cap)
    };
    if !request.console && cap.dispatches > 0 {
        return crate::denied_report(
            "ace.console/required",
            "the script prints but the request did not select the console lane",
        );
    }
    let mut out = crate::map_outcome(outcome, None, None);
    out.console = Some(AceConsoleReport {
        stdout: cap.stdout.clone(),
        stderr: cap.stderr.clone(),
        dispatches: cap.dispatches,
    });
    out
}
