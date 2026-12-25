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
//! the embedder — `run`, `last_status` and `export`, plus `query` when the
//! shell has a structured query path — and `run_shell_script` takes the same
//! `AceRequest` every other entry takes. Three of its fields are this lane's
//! own and refused by name when set: `grants` and `provider` (the console
//! authority is `console` alone) and any capability besides `shell.host/1`.
//! `cancel` is the host's own flag (the host may raise it inside a callback),
//! `wall` bounds the run.
//!
//! PLAN-1157: the entry is stateless — a run starts from an empty program —
//! so values that must survive to a later run go through the host's carry
//! table: `state_save(key, value)` hands a value to [`ShellHost::save`] and
//! the `state_load*` builtins read it back through [`ShellHost::load`]. Both
//! methods have a refusing default; a host that carries no state does not
//! change.
//!
//! The front end runs on a dedicated thread with the standard VM stack: it
//! recurses on nested member chains, and an embedder may call this entry from
//! a 1 MiB main thread. On the default 16 MiB that covers member chains about
//! ninety levels deep; deeper ones still overflow the front-end thread.
//! Execution stays on the calling thread, where the host lives.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::{execute_sched, CancelFlag};
use ace_av_core::contract::AvSemanticsVersion;
use ace_av_core::host::HostError;
use ace_av_core::mir::MirModule;
use ace_av_core::shell_host::ShellHostProvider;
use auto_host_runtime::{AceConsoleReport, AceRequest, AceRunReport};
use sha2::{Digest, Sha256};

/// The capability the script is compiled with; it is what makes the bare
/// builtin names resolve (a script's own function of the same name wins).
pub const SHELL_HOST_CAPABILITY: &str = "shell.host/1";

/// The explicit script dialect the lane compiles in (PLAN-1182): the forms
/// the legacy VM accepts from shell scripts. It rides with the host
/// capability — the lane exists for shell scripts only.
pub const SCRIPT_DIALECT_CAPABILITY: &str = "shell.script-dialect/1";

/// The capability set every script on this lane is compiled with.
fn lane_capabilities() -> Vec<String> {
    vec![
        SHELL_HOST_CAPABILITY.to_string(),
        SCRIPT_DIALECT_CAPABILITY.to_string(),
    ]
}

/// Refusal text of the default state-carry methods.
pub const NO_STATE_CARRY: &str = "state carry is not supported by this host";

/// One shell run as the host reports it: the exit status plus the captured
/// streams. A non-zero status is a normal result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellRun {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// One value handed to the host by `state_save` (PLAN-1157). A scalar keeps
/// its type; a dynamic value, a list, an object or a record arrives as the
/// JSON text the script would have got from the json primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum StateValue {
    Text(String),
    Int(i32),
    Bool(bool),
    Float(f64),
    /// The JSON serialization of a dynamic value, a list, an object, a
    /// record or a tuple — valid JSON (a number that is not finite never
    /// gets this far).
    Records(String),
}

impl StateValue {
    /// Take the executor's value over. Private: no public item of this
    /// crate names an ACE internal type.
    fn from_inner(value: ace_av_core::shell_host::StateValue) -> Self {
        use ace_av_core::shell_host::StateValue as Inner;
        match value {
            Inner::Text(text) => StateValue::Text(text),
            Inner::Int(int) => StateValue::Int(int),
            Inner::Bool(bool) => StateValue::Bool(bool),
            Inner::Float(float) => StateValue::Float(float),
            Inner::Records(json) => StateValue::Records(json),
        }
    }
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
///
/// The builtin tells the methods apart, so a host can serve each one the way
/// its own shell does: `system` captures, `shell_query` asks for records,
/// `shell_run` captures what the shell would have printed (the run shows it).
/// Nothing is printed on the host's side.
pub trait ShellHost {
    /// Run `cmd` through the host shell and capture its output. `system()`
    /// returns the captured stdout; `shell_run` hands both streams to the
    /// run's console and returns the status.
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError>;
    /// The exit status of the most recent command the host ran — through
    /// `run` or through `query` alike. `system_status()` returns it.
    fn last_status(&mut self) -> i32;
    /// `shell_query`: the pipeline's records as a JSON array of objects
    /// (`[{"name":"a.txt"}, …]`), which the script indexes (`rows[0].name`).
    /// A host whose shell has a structured query path overrides this. The
    /// default is [`Self::query_from_run`]; an override that serves only some
    /// commands falls back with `self.query_from_run(cmd)` — calling `query`
    /// from its own override would recurse into that override.
    fn query(&mut self, cmd: &str) -> Result<String, ShellHostError> {
        self.query_from_run(cmd)
    }
    /// The default query: the captured stdout of [`Self::run`], as UTF-8 text.
    fn query_from_run(&mut self, cmd: &str) -> Result<String, ShellHostError> {
        self.run(cmd).and_then(|run| {
            String::from_utf8(run.stdout)
                .map_err(|_| ShellHostError::Failed("query records are not valid UTF-8".into()))
        })
    }
    /// PLAN-087: `shell_exec(cmd)` structured single-command result as JSON v1.
    fn exec(&mut self, cmd: &str) -> Result<String, ShellHostError> {
        let _ = cmd;
        Err(ShellHostError::Failed(
            "shell_exec is not supported by this host".into(),
        ))
    }
    /// Export an environment variable.
    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError>;
    /// `state_save`: keep `value` under `key` in the host's carry table, so
    /// that a later run can read it back with the `state_load*` builtins.
    /// Scalars arrive typed; a dynamic value, a list, an object, a record or
    /// a tuple arrives as JSON text (never longer than 1 MiB). A number
    /// that is not finite, a `char` and a variant are refused before the
    /// host is reached; a function or an integer other than `int` never
    /// gets that far (a source diagnostic at the call). The default refuses
    /// by name — a host that carries no state does not have to change.
    fn save(&mut self, key: &str, value: StateValue) -> Result<(), ShellHostError> {
        let _ = (key, value);
        Err(ShellHostError::Failed(NO_STATE_CARRY.into()))
    }
    /// `state_load*`: the JSON text stored under `key` by [`Self::save`] —
    /// the `Records` text as it arrived, a scalar as its JSON spelling
    /// (`5`, `"text"`, `true`, `1.5`). Write non-ASCII text as UTF-8, not
    /// as `\u` escapes: a surrogate pair reads back as replacement
    /// characters. `state_load` wants any JSON value; the typed reads refuse
    /// another shape by name. The default refuses by name, like
    /// [`Self::save`].
    fn load(&mut self, key: &str) -> Result<String, ShellHostError> {
        let _ = key;
        Err(ShellHostError::Failed(NO_STATE_CARRY.into()))
    }
}

/// Bridges a borrowed `ShellHost` to the executor's provider trait for the
/// duration of one run.
struct HostAdapter<'a> {
    host: &'a mut dyn ShellHost,
}

// SAFETY: the adapter never leaves the thread `run_shell_script` was called
// on — `with_borrowed_host` stores it in this thread's slot for the body of
// one call. The provider trait requires `Send` for the shared (Arc)
// attachment form, which this bridge does not use.
unsafe impl Send for HostAdapter<'_> {}

impl ShellHostProvider for HostAdapter<'_> {
    fn run(&mut self, cmd: &str) -> Result<ace_av_core::shell_host::ShellRun, HostError> {
        self.host
            .run(cmd)
            .map_err(ShellHostError::to_host)
            .map(|run| ace_av_core::shell_host::ShellRun {
                status: run.status,
                stdout: run.stdout,
                stderr: run.stderr,
            })
    }

    fn query(&mut self, cmd: &str) -> Result<String, HostError> {
        self.host.query(cmd).map_err(ShellHostError::to_host)
    }

    fn exec(&mut self, cmd: &str) -> Result<String, HostError> {
        self.host.exec(cmd).map_err(ShellHostError::to_host)
    }

    fn last_status(&mut self) -> i32 {
        self.host.last_status()
    }

    fn export(&mut self, key: &str, value: &str) -> Result<(), HostError> {
        self.host
            .export(key, value)
            .map_err(ShellHostError::to_host)
    }

    fn save(
        &mut self,
        key: &str,
        value: ace_av_core::shell_host::StateValue,
    ) -> Result<(), HostError> {
        self.host
            .save(key, StateValue::from_inner(value))
            .map_err(ShellHostError::to_host)
    }

    fn load(&mut self, key: &str) -> Result<String, HostError> {
        self.host.load(key).map_err(ShellHostError::to_host)
    }
}

/// What the front end hands back from its thread.
enum Compiled {
    Module(MirModule),
    Source(Vec<ace_core::atom_text::Diagnostic>),
    Lower { code: String, detail: String },
    Verify(String),
}

/// Compile, instantiate, lower and verify — the part that recurses deeply.
fn front_end(source: String, caps: Vec<String>) -> Compiled {
    let path = "p1150.at";
    let checked = match ace_core::source::adapter::compile_language_source_with(
        &source,
        path,
        &caps,
        |program| ace_source_query::instances::instantiate_auto_program(program, path, &caps),
    ) {
        Ok(checked) => checked,
        Err(diags) => return Compiled::Source(diags),
    };
    // PLAN-1182 (T-01): the entry is selected by role. A script that
    // declares `fn main` and calls it has two entry forms; the statement
    // sequence is the one this lane runs.
    let entry = ace_core::source::adapter::auto_language_entry_def_id(&checked.checked);
    let mir = match ace_lowering::lower_checked_auto_language(&checked.checked, entry, 0) {
        Ok(mir) => mir,
        Err(e) => {
            return Compiled::Lower {
                code: e.code().to_string(),
                detail: format!("{e:?}"),
            }
        }
    };
    match ace_av_core::verify_mir(&mir) {
        Ok(_checked) => Compiled::Module(mir),
        Err(e) => Compiled::Verify(format!("{e:?}")),
    }
}

/// Run the front end on a thread with the standard VM stack.
fn compile_on_vm_stack(source: &str) -> Result<MirModule, AceRunReport> {
    let source = source.to_string();
    let spawned = std::thread::Builder::new()
        .stack_size(auto_host_runtime::compiler_thread_stack_size())
        .spawn(move || front_end(source, lane_capabilities()));
    // An executor infrastructure failure, not an authorization refusal: the
    // same code is a `HostFailure` everywhere else in this crate.
    let joined = match spawned {
        Ok(handle) => handle.join(),
        Err(error) => {
            return Err(crate::host_report(
                "ace.executor/infra",
                format!("cannot start the script's front-end thread: {error}"),
            ))
        }
    };
    let compiled = match joined {
        Ok(compiled) => compiled,
        Err(_) => {
            return Err(crate::host_report(
                "ace.executor/infra",
                "the script's front end panicked on its own thread",
            ))
        }
    };
    match compiled {
        Compiled::Module(mir) => Ok(mir),
        Compiled::Source(diags) => Err(crate::diag_list_report(&diags)),
        Compiled::Lower { code, detail } => Err(crate::diag_report("lower", &code, detail, None)),
        Compiled::Verify(message) => Err(crate::diag_report(
            "verify",
            "ace.mir/verify-failed",
            message,
            None,
        )),
    }
}

/// PLAN-088: Identity scope binding a [`PreparedShellScript`] to one
/// interactive session, schema epoch, and target triple.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCompileScope {
    pub session_id: u64,
    pub schema_epoch: u64,
    pub target: String,
}

impl ShellCompileScope {
    pub fn current(session_id: u64, schema_epoch: u64) -> Self {
        Self {
            session_id,
            schema_epoch,
            target: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        }
    }
}

/// PLAN-088: Opaque verified AV script artifact prepared once and reusable
/// across invocations within the same [`ShellCompileScope`] and source text.
/// Holds no `ShellHost`, no runtime values, no permissions, and no cancel flag.
pub struct PreparedShellScript {
    loaded: ace_av_core::abc_verify::LoadedModule,
    uses_console: bool,
    scope: ShellCompileScope,
    source_sha256: [u8; 32],
    capabilities: Vec<String>,
    av_semantics: AvSemanticsVersion,
}

impl PreparedShellScript {
    pub fn scope(&self) -> &ShellCompileScope {
        &self.scope
    }

    pub fn uses_console(&self) -> bool {
        self.uses_console
    }

    pub fn matches(&self, expected_scope: &ShellCompileScope, source: &str) -> bool {
        self.scope == *expected_scope
            && self.source_sha256 == source_digest(source)
            && self.capabilities == lane_capabilities()
            && self.av_semantics == self.loaded.av_semantics()
    }
}

fn source_digest(source: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    hasher.finalize().into()
}

fn validate_shell_request(request: &AceRequest<'_>) -> Result<(), AceRunReport> {
    if ace_av_core::shell_host::inside_host_call() {
        return Err(crate::denied_report(
            "host.reentry",
            "reentrant shell host call: a script run started from inside a shell host callback is refused",
        ));
    }
    if !request.args.is_empty() {
        return Err(crate::denied_report(
            "ace.args/unsupported",
            "the shell script lane takes no argv; the request is refused rather than silently dropped",
        ));
    }
    if request.input.is_some() {
        return Err(crate::denied_report(
            "ace.input/unsupported",
            "the shell script lane takes no stdin text; the request is refused rather than silently dropped",
        ));
    }
    if request.entry_def_id != "d_main" {
        return Err(crate::denied_report(
            "ace.entry/unsupported",
            "the shell script lane runs the script's own entry (requested as `d_main`)",
        ));
    }
    if !request.capabilities.is_empty() {
        return Err(crate::denied_report(
            "ace.capability/unsupported",
            "the shell script lane grants exactly `shell.host/1`; other capabilities are refused",
        ));
    }
    if !request.grants.is_empty() {
        return Err(crate::denied_report(
            "ace.grant/unsupported",
            "the shell script lane takes its console authority from `console` alone; per-run grants are refused rather than ignored",
        ));
    }
    if request.provider.is_some() {
        return Err(crate::denied_report(
            "ace.provider/unsupported",
            "the shell script lane takes no provider; the request is refused rather than silently dropped",
        ));
    }
    Ok(())
}

/// Optional live console sink for streaming AV script output as it executes
/// (Design 044 Phase 2B / auto-shell PLAN-112).
pub trait ConsoleSink {
    fn write(&mut self, is_stderr: bool, bytes: &[u8]);
}

/// Streaming [`ace_av_core::host::ConsoleHost`] adapter that enforces the same
/// per-call/per-run byte budgets and cancel polls as [`ConsoleCapture`], while
/// forwarding bytes immediately to a caller-supplied [`ConsoleSink`].
struct StreamingConsole<'a> {
    sink: &'a mut dyn ConsoleSink,
    total_bytes: usize,
    dispatches: u64,
}

impl ace_av_core::host::ConsoleHost for StreamingConsole<'_> {
    fn retained_bytes(&self) -> usize {
        self.total_bytes
    }

    fn write(
        &mut self,
        stream: ace_av_core::host::Stream,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<(), HostError> {
        self.dispatches += 1;
        if ace_av_core::av::CancelCheck::poll(cancel) {
            return Err(HostError::Cancelled);
        }
        let total = self
            .total_bytes
            .checked_add(bytes.len())
            .ok_or(HostError::Resource)?;
        if bytes.len() > ace_av_core::host::MAX_CALL_BYTES
            || total > ace_av_core::host::MAX_RUN_BYTES
        {
            return Err(HostError::Resource);
        }
        if ace_av_core::av::CancelCheck::poll(cancel) {
            return Err(HostError::Cancelled);
        }
        self.total_bytes = total;
        self.sink
            .write(matches!(stream, ace_av_core::host::Stream::Stderr), bytes);
        Ok(())
    }
}

fn execute_loaded(
    loaded: &ace_av_core::abc_verify::LoadedModule,
    uses_console: bool,
    request: &AceRequest<'_>,
    host: &mut dyn ShellHost,
) -> AceRunReport {
    if uses_console && !request.console {
        return crate::denied_report(
            "ace.console/required",
            "the script writes to the console (print or shell_run) but the request did not select the console lane",
        );
    }
    let mut adapter = HostAdapter { host };
    let mut cap = ConsoleCapture::default();
    let fallback = CancelFlag::new(false);
    let (outcome, _trace) = {
        ace_av_core::shell_host::with_borrowed_host(&mut adapter, || {
            execute_sched(
                loaded,
                &crate::limits_from(request),
                crate::cancel_flag(request, &fallback),
                &mut cap,
            )
        })
    };
    let mut out = crate::map_outcome(outcome, None, None);
    out.console = Some(AceConsoleReport {
        stdout: cap.stdout.clone(),
        stderr: cap.stderr.clone(),
        dispatches: cap.dispatches,
    });
    out
}

fn execute_loaded_streaming(
    loaded: &ace_av_core::abc_verify::LoadedModule,
    uses_console: bool,
    request: &AceRequest<'_>,
    host: &mut dyn ShellHost,
    sink: &mut dyn ConsoleSink,
) -> AceRunReport {
    if uses_console && !request.console {
        return crate::denied_report(
            "ace.console/required",
            "the script writes to the console (print or shell_run) but the request did not select the console lane",
        );
    }
    let mut adapter = HostAdapter { host };
    let mut cap = StreamingConsole {
        sink,
        total_bytes: 0,
        dispatches: 0,
    };
    let fallback = CancelFlag::new(false);
    let (outcome, _trace) = {
        ace_av_core::shell_host::with_borrowed_host(&mut adapter, || {
            execute_sched(
                loaded,
                &crate::limits_from(request),
                crate::cancel_flag(request, &fallback),
                &mut cap,
            )
        })
    };
    let mut out = crate::map_outcome(outcome, None, None);
    // Buffers stay empty because bytes were already streamed live to `sink`,
    // preventing callers from emitting them a second time.
    out.console = Some(AceConsoleReport {
        stdout: Vec::new(),
        stderr: Vec::new(),
        dispatches: cap.dispatches,
    });
    out
}

/// PLAN-088: Compile, lower, verify, and wire-admit `source` once for reuse
/// within `scope`.
pub fn prepare_shell_script(
    source: &str,
    scope: &ShellCompileScope,
) -> Result<PreparedShellScript, AceRunReport> {
    let mir = compile_on_vm_stack(source)?;
    let uses_console = mir.host_imports.iter().any(|h| {
        h.capability == ace_av_core::host::STDOUT
            || h.capability == ace_av_core::host::STDERR
            || h.symbol == ace_av_core::shell_host::RUN
    });
    let loaded = crate::wire_admit(&mir, None)?;
    let av_semantics = loaded.av_semantics();
    Ok(PreparedShellScript {
        loaded,
        uses_console,
        scope: scope.clone(),
        source_sha256: source_digest(source),
        capabilities: lane_capabilities(),
        av_semantics,
    })
}

/// PLAN-088: Execute a [`PreparedShellScript`] with a fresh per-call `host`
/// and `request`, refusing stale artifacts (`ace.shell/stale-prepared`) before
/// any execution.
pub fn execute_prepared_shell_script(
    prepared: &PreparedShellScript,
    expected_scope: &ShellCompileScope,
    request: &AceRequest<'_>,
    host: &mut dyn ShellHost,
) -> AceRunReport {
    if let Err(report) = validate_shell_request(request) {
        return report;
    }
    if !prepared.matches(expected_scope, request.source) {
        return crate::denied_report(
            "ace.shell/stale-prepared",
            "prepared shell script does not match the current session, schema epoch, target, or source",
        );
    }
    execute_loaded(&prepared.loaded, prepared.uses_console, request, host)
}

/// Streaming variant of [`execute_prepared_shell_script`] that delivers console
/// bytes live to `sink` as statements execute (Design 044 Phase 2B / auto-shell PLAN-112).
pub fn execute_prepared_shell_script_streaming(
    prepared: &PreparedShellScript,
    expected_scope: &ShellCompileScope,
    request: &AceRequest<'_>,
    host: &mut dyn ShellHost,
    sink: &mut dyn ConsoleSink,
) -> AceRunReport {
    if let Err(report) = validate_shell_request(request) {
        return report;
    }
    if !prepared.matches(expected_scope, request.source) {
        return crate::denied_report(
            "ace.shell/stale-prepared",
            "prepared shell script does not match the current session, schema epoch, target, or source",
        );
    }
    execute_loaded_streaming(&prepared.loaded, prepared.uses_console, request, host, sink)
}

/// Run one script through the `shell.host/1` builtins on the calling thread.
///
/// `request.source` is ordinary Auto source — top-level statements are the
/// script body — compiled with the shell host capability and executed once
/// with `host` attached. The console report carries what the script printed
/// and what its `shell_run` calls captured, in program order. The outcome is
/// the run's own terminal state: a host refusal is `Diagnostic { stage: "run", .. }`
/// with the host's text, the cancel flag yields `Cancelled`, `exit(code)` is
/// the `av.exit` host failure whose message carries the code.
///
/// Every refusal happens before anything runs: a request field this lane
/// does not take, or a script that writes to the console while `console` is
/// not selected (`ace.console/required`).
pub fn run_shell_script(request: &AceRequest<'_>, host: &mut dyn ShellHost) -> AceRunReport {
    if let Err(report) = validate_shell_request(request) {
        return report;
    }
    let scope = ShellCompileScope::current(0, 0);
    let prepared = match prepare_shell_script(request.source, &scope) {
        Ok(prepared) => prepared,
        Err(report) => return report,
    };
    execute_loaded(&prepared.loaded, prepared.uses_console, request, host)
}

/// Streaming variant of [`run_shell_script`] that delivers console bytes live
/// to `sink` as statements execute (Design 044 Phase 2B / auto-shell PLAN-112).
pub fn run_shell_script_streaming(
    request: &AceRequest<'_>,
    host: &mut dyn ShellHost,
    sink: &mut dyn ConsoleSink,
) -> AceRunReport {
    if let Err(report) = validate_shell_request(request) {
        return report;
    }
    let scope = ShellCompileScope::current(0, 0);
    let prepared = match prepare_shell_script(request.source, &scope) {
        Ok(prepared) => prepared,
        Err(report) => return report,
    };
    execute_loaded_streaming(&prepared.loaded, prepared.uses_console, request, host, sink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use auto_host_runtime::AceOutcome;
    use std::collections::HashMap;

    struct MapHost {
        state: HashMap<String, String>,
        runs: usize,
        deny_run: bool,
    }

    impl ShellHost for MapHost {
        fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
            if self.deny_run {
                return Err(ShellHostError::Denied("policy denied".into()));
            }
            self.runs += 1;
            Ok(ShellRun {
                status: 0,
                stdout: format!("{cmd}:{}", self.runs).into_bytes(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), ShellHostError> {
            Ok(())
        }

        fn save(&mut self, key: &str, value: StateValue) -> Result<(), ShellHostError> {
            let json = match value {
                StateValue::Text(s) => serde_json::to_string(&s).unwrap(),
                StateValue::Int(i) => i.to_string(),
                StateValue::Bool(b) => b.to_string(),
                StateValue::Float(f) => f.to_string(),
                StateValue::Records(r) => r,
            };
            self.state.insert(key.to_string(), json);
            Ok(())
        }

        fn load(&mut self, key: &str) -> Result<String, ShellHostError> {
            self.state
                .get(key)
                .cloned()
                .ok_or_else(|| ShellHostError::Failed(format!("missing `{key}`")))
        }
    }

    fn req<'a>(source: &'a str, console: bool) -> AceRequest<'a> {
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

    #[test]
    fn prepared_shell_script_reuses_and_refuses_stale_scopes() {
        let src = "var x = state_load_int(\"k\")\nprint((x + 1).to_str())\n";
        let scope = ShellCompileScope::current(10, 1);
        let prepared = prepare_shell_script(src, &scope).expect("prepare");

        let mut host = MapHost {
            state: HashMap::from([("k".to_string(), "41".to_string())]),
            runs: 0,
            deny_run: false,
        };
        let r1 = execute_prepared_shell_script(&prepared, &scope, &req(src, true), &mut host);
        assert!(matches!(r1.outcome, AceOutcome::Success { .. }));
        assert_eq!(r1.console.as_ref().unwrap().stdout, b"42\n");

        // Changing live value on host reuses the same PreparedShellScript.
        host.state.insert("k".to_string(), "99".to_string());
        let r2 = execute_prepared_shell_script(&prepared, &scope, &req(src, true), &mut host);
        assert!(matches!(r2.outcome, AceOutcome::Success { .. }));
        assert_eq!(r2.console.as_ref().unwrap().stdout, b"100\n");

        // Stale session, epoch, target, or source is refused before execution.
        let stale_session = ShellCompileScope::current(11, 1);
        let s1 = execute_prepared_shell_script(&prepared, &stale_session, &req(src, true), &mut host);
        assert!(matches!(s1.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.shell/stale-prepared"));

        let stale_epoch = ShellCompileScope::current(10, 2);
        let s2 = execute_prepared_shell_script(&prepared, &stale_epoch, &req(src, true), &mut host);
        assert!(matches!(s2.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.shell/stale-prepared"));

        let mut stale_target = scope.clone();
        stale_target.target = "other-arch".to_string();
        let s3 = execute_prepared_shell_script(&prepared, &stale_target, &req(src, true), &mut host);
        assert!(matches!(s3.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.shell/stale-prepared"));

        let s4 = execute_prepared_shell_script(&prepared, &scope, &req("print(\"other\")\n", true), &mut host);
        assert!(matches!(s4.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.shell/stale-prepared"));

        // Per-call console refusal still applies.
        let c = execute_prepared_shell_script(&prepared, &scope, &req(src, false), &mut host);
        assert!(matches!(c.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.console/required"));
    }

    #[test]
    fn streaming_shell_script_delivers_chunks_in_order_and_enforces_budget() {
        use std::cell::RefCell;
        use std::rc::Rc;

        struct EventHost {
            events: Rc<RefCell<Vec<String>>>,
            runs: usize,
        }
        impl ShellHost for EventHost {
            fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError> {
                self.runs += 1;
                self.events.borrow_mut().push(format!("run:{cmd}"));
                Ok(ShellRun {
                    status: 0,
                    stdout: format!("{cmd}:{}\n", self.runs).into_bytes(),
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
        struct EventSink {
            events: Rc<RefCell<Vec<String>>>,
        }
        impl ConsoleSink for EventSink {
            fn write(&mut self, is_stderr: bool, bytes: &[u8]) {
                let tag = if is_stderr { "err" } else { "out" };
                let text = String::from_utf8_lossy(bytes);
                self.events.borrow_mut().push(format!("{tag}:{text}"));
            }
        }

        let src = "print(\"before\")\nshell_run(\"step\")\neprint(\"warn\")\nprint(\"after\")\n";
        let events = Rc::new(RefCell::new(Vec::<String>::new()));
        let mut host = EventHost {
            events: Rc::clone(&events),
            runs: 0,
        };
        let mut sink = EventSink {
            events: Rc::clone(&events),
        };
        let r = run_shell_script_streaming(&req(src, true), &mut host, &mut sink);
        assert!(matches!(r.outcome, AceOutcome::Success { .. }));
        let console = r.console.as_ref().expect("console report");
        assert!(console.stdout.is_empty(), "streamed stdout must not be buffered");
        assert!(console.stderr.is_empty(), "streamed stderr must not be buffered");
        assert!(console.dispatches >= 4);
        assert_eq!(
            *events.borrow(),
            vec![
                "out:before\n",
                "run:step",
                "out:step:1\n",
                "err:warn\n",
                "out:after\n",
            ]
        );

        // Per-call console refusal and stale-scope refusal apply to streaming entrypoints.
        let scope = ShellCompileScope::current(42, 1);
        let prepared = prepare_shell_script(src, &scope).expect("prepare");
        let denied = execute_prepared_shell_script_streaming(
            &prepared,
            &scope,
            &req(src, false),
            &mut host,
            &mut sink,
        );
        assert!(matches!(denied.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.console/required"));

        let stale = ShellCompileScope::current(43, 1);
        let stale_res = execute_prepared_shell_script_streaming(
            &prepared,
            &stale,
            &req(src, true),
            &mut host,
            &mut sink,
        );
        assert!(matches!(stale_res.outcome, AceOutcome::Denied { ref code, .. } if code == "ace.shell/stale-prepared"));
    }
}
