//! Ordinary Auto package execution for a script whose modules were discovered by its caller.

use std::time::{Duration, Instant};

use ace_av::console_host::ConsoleCapture;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::ExecLimits;
use ace_av_core::host::ConsoleHost;
use ace_av_core::platform_io::{PlatformIoBackend, StreamKind, Win32PlatformIo};
use ace_av_core::CancelFlag;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    parse_package_source_auto, stdlib_assembled_files, stdlib_sys_argv_process_source,
    stdlib_sys_files, PackageAssemblyContext, PackageModuleInput, IN_CAPABILITY, STDLIB_PACKAGE,
    STDLIB_VERSION,
};
use ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context;
use auto_host_runtime::{
    AceConsoleReport, AceModuleSpec, AceOutcome, AceRequest, AceRunReport, AceSpan,
};

use crate::project::{generation_limits, ScratchStore};

/// Local module candidates for each parsed import. The binder resolves ambiguity,
/// visibility and imported names against the sources the caller actually found.
pub fn local_import_candidates(source: &str, module: &str) -> Option<Vec<String>> {
    let imports = parse_package_source_auto(source, FrontBudget::WORK_OWNED_64MIB)
        .ok()?
        .imports;
    if !imports.iter().any(|import| {
        let mut path = import.path.iter().map(String::as_str);
        match path.next() {
            Some("std") => path.next() == Some("env"),
            Some(_) => true,
            None => false,
        }
    }) {
        return None;
    }
    Some(
        imports
            .into_iter()
            .flat_map(|import| {
                ace_core::source::packages::local_package_import_candidates(module, &import.path)
            })
            .collect(),
    )
}

/// Host-only environment variable for the per-run project script step budget.
pub const PROJECT_MAX_STEPS_ENV: &str = "AUTO_ACE_PROJECT_MAX_STEPS";
/// Host-only environment variable for the per-run project script slot-byte budget.
pub const PROJECT_MAX_SLOT_BYTES_ENV: &str = "AUTO_ACE_PROJECT_MAX_SLOT_BYTES";
/// Existing project script step floor when the host does not set a valid budget.
pub const DEFAULT_PROJECT_MAX_STEPS: u64 = 50_000_000;
/// Hard ceiling for any host-selected project script step budget.
pub const HARD_CAP_PROJECT_MAX_STEPS: u64 = 1_000_000_000;
/// Hard ceiling for any host-selected project script slot-byte budget (256 MiB).
pub const HARD_CAP_PROJECT_MAX_SLOT_BYTES: u64 = 268_435_456;

fn parse_capped_budget(raw: Option<&str>, hard_cap: u64) -> Option<u64> {
    let text = raw?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u64 = text.parse().ok()?;
    (1..=hard_cap).contains(&value).then_some(value)
}

/// Parse the host-set project script step budget. Only a non-empty ASCII decimal
/// positive integer in `1..=HARD_CAP_PROJECT_MAX_STEPS` is accepted. Unset, empty,
/// zero, negative, non-digit, overflowing and above-cap strings yield `None`, so
/// a malformed value can never relax the default step limit. Manuscript and
/// template parameters are never consulted; `ExecLimits::default()` and global
/// environment APIs are unchanged.
pub fn project_max_steps_from(raw: Option<&str>) -> Option<u64> {
    parse_capped_budget(raw, HARD_CAP_PROJECT_MAX_STEPS)
}

/// Parse the host-set project script slot-byte budget with the same admission
/// rules (`1..=HARD_CAP_PROJECT_MAX_SLOT_BYTES`, else `None`). Setting a valid
/// budget never disables `SlotBytes` enforcement: `limits.max_slot_bytes` is
/// bounded by this finite value for this invocation only.
pub fn project_max_slot_bytes_from(raw: Option<&str>) -> Option<usize> {
    parse_capped_budget(raw, HARD_CAP_PROJECT_MAX_SLOT_BYTES).map(|v| v as usize)
}

fn resolve_project_max_steps(raw: Option<&str>, base_max_steps: u64) -> u64 {
    project_max_steps_from(raw).unwrap_or(base_max_steps.max(DEFAULT_PROJECT_MAX_STEPS))
}

fn resolve_project_max_slot_bytes(raw: Option<&str>, base_max_slot_bytes: usize) -> usize {
    project_max_slot_bytes_from(raw).unwrap_or(base_max_slot_bytes)
}

/// Execute files already selected by the consumer. Environment access is explicitly
/// selected per invocation. Arguments and stdin use the existing script request.
/// Each call resolves its own finite step and slot-byte budgets from
/// [`PROJECT_MAX_STEPS_ENV`] and [`PROJECT_MAX_SLOT_BYTES_ENV`]; wall, cancellation,
/// frame, console and resource limits remain enforced on every run.
pub fn run(
    modules: &[AceModuleSpec<'_>],
    entry_module: &str,
    request: &AceRequest<'_>,
    allow_env_read: bool,
    allow_argv: bool,
) -> AceRunReport {
    let start = Instant::now();
    let deadline = start + request.wall.unwrap_or(Duration::from_secs(2));
    let local_cancel = CancelFlag::new(false);
    let cancel = request.cancel.unwrap_or(&local_cancel);
    let raw_steps = std::env::var(PROJECT_MAX_STEPS_ENV).ok();
    let raw_slot_bytes = std::env::var(PROJECT_MAX_SLOT_BYTES_ENV).ok();

    let mut report = run_with_deadline(
        modules,
        entry_module,
        request,
        allow_env_read,
        allow_argv,
        deadline,
        cancel,
        raw_steps.as_deref(),
        raw_slot_bytes.as_deref(),
    );
    report.wall_ms = start.elapsed().as_secs_f64() * 1_000.0;
    report
}

fn run_with_deadline(
    modules: &[AceModuleSpec<'_>],
    entry_module: &str,
    request: &AceRequest<'_>,
    allow_env_read: bool,
    allow_argv: bool,
    deadline: Instant,
    cancel: &CancelFlag,
    raw_max_steps: Option<&str>,
    raw_max_slot_bytes: Option<&str>,
) -> AceRunReport {
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return crate::report(AceOutcome::Cancelled, 0, None, None);
    }
    if !allow_argv && !request.args.is_empty() {
        return crate::denied_report(
            "ace.args/unsupported",
            "this project script lane does not carry argv",
        );
    }
    if request.provider.is_some() {
        return crate::denied_report(
            "ace.provider/unsupported",
            "project scripts use the built-in providers",
        );
    }

    let mut inputs: Vec<_> = modules
        .iter()
        .map(|unit| input(unit.package, unit.version, unit.id, unit.source.to_owned()))
        .collect();
    let mut env = false;
    let mut argv = false;
    let mut sys_codec = false;
    let mut aliases = std::collections::BTreeSet::new();
    let mut base_std = false;
    for unit in modules {
        let Ok(syntax) = parse_package_source_auto(unit.source, FrontBudget::WORK_OWNED_64MIB)
        else {
            continue; // the compiler returns the original module diagnostic
        };
        for import in syntax.imports {
            let path: Vec<&str> = import.path.iter().map(String::as_str).collect();
            match path.as_slice() {
                ["std", "env", ..] => env = true,
                ["std", "math" | "text", ..] => base_std = true,
                ["std", "bytes" | "syscommon", ..] => sys_codec = true,
                ["std", "process", ..] if allow_argv => argv = true,
                [id @ ("env" | "process"), ..]
                    if (*id == "env" || allow_argv)
                        && !modules
                            .iter()
                            .any(|m| m.package == unit.package && m.id == *id) =>
                {
                    env |= *id == "env";
                    argv |= *id == "process";
                    aliases.insert((unit.package, unit.version, (*id).to_owned()));
                }
                _ => {}
            }
        }
    }
    for (pkg, version, id) in aliases {
        let source = match id.as_str() {
            "env" => "pub use std.env.get\npub use std.env.get_or\npub use std.env.home_dir\npub use std.env.local_data_dir\npub use std.env.set\npub use std.env.remove\n",
            _ => "pub use std.process.args\n",
        };
        inputs.push(input(pkg, version, &id, source.to_owned()));
    }

    if env || argv || sys_codec {
        for (name, source) in stdlib_sys_files()
            .into_iter()
            .chain(stdlib_assembled_files())
        {
            let id = name.trim_end_matches(".at");
            if matches!(id, "syscommon" | "bytes") || (env && matches!(id, "env" | "sysplat_win")) {
                inputs.push(input(STDLIB_PACKAGE, STDLIB_VERSION, id, source));
            }
        }
    }
    if argv {
        inputs.push(input(
            STDLIB_PACKAGE,
            STDLIB_VERSION,
            "process",
            stdlib_sys_argv_process_source().into(),
        ));
    }

    if base_std {
        inputs.extend(ace_core::source::packages::stdlib_inputs());
    }
    let mut capabilities = request.capabilities.to_vec();
    if (env || argv || sys_codec) && !capabilities.iter().any(|cap| cap == IN_CAPABILITY) {
        capabilities.push(IN_CAPABILITY.to_owned());
    }
    let context = PackageAssemblyContext::local_av();
    let mut product = match compile_package_product_auto_prepared_with_context(
        &inputs,
        entry_module,
        &capabilities,
        FrontBudget::WORK_OWNED_64MIB,
        Some(&context),
        |_| Ok(()),
    ) {
        Ok(product) => product,
        Err(diags) => {
            if let Some(d) = diags.first() {
                let primary_message = match &d.function {
                    Some(func) => format!("{}: [fn {}] {}", d.module, func, d.diagnostic.message),
                    None => format!("{}: {}", d.module, d.diagnostic.message),
                };
                let mut out = crate::report(
                    AceOutcome::Diagnostic {
                        stage: d.diagnostic.stage.as_str().to_owned(),
                        code: d.diagnostic.code.clone(),
                        message: primary_message,
                        span: Some(AceSpan {
                            start: d.diagnostic.span.start as u64,
                            end: d.diagnostic.span.end as u64,
                        }),
                    },
                    diags.len(),
                    None,
                    None,
                );
                out.diagnostics = diags
                    .iter()
                    .map(|diag| auto_host_runtime::AceDiagnostic {
                        module: diag.module.clone(),
                        function: diag.function.clone(),
                        stage: diag.diagnostic.stage.as_str().to_owned(),
                        code: diag.diagnostic.code.clone(),
                        message: diag.diagnostic.message.clone(),
                        span: Some(AceSpan {
                            start: diag.diagnostic.span.start as u64,
                            end: diag.diagnostic.span.end as u64,
                        }),
                    })
                    .collect();
                return out;
            }
            return crate::denied_report(
                "ace.project/empty-diagnostics",
                "project rejected without a diagnostic",
            );
        }
    };

    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return crate::report(AceOutcome::Cancelled, 0, None, None);
    }
    if Instant::now() >= deadline {
        return crate::report(
            AceOutcome::ResourceDenied {
                kind: "wall".into(),
                message: "project wall budget exhausted before entry execution".into(),
            },
            0,
            None,
            None,
        );
    }
    if request.input.is_some() {
        product
            .compiled
            .checked
            .require_capability(ace_core::text_resources::RUNTIME_TEXT_CAPABILITY);
    }
    let scratch = match ScratchStore::new() {
        Ok(scratch) => scratch,
        Err(error) => return failure("ace.project/scratch-open", error),
    };
    let target = match PackageAvTarget::cold_script_entry_detailed(
        &scratch.path,
        &product,
        request.entry_def_id,
    ) {
        Ok(target) => target,
        Err(link_err) => {
            if let Some(d) = link_err.diagnostics.first() {
                let primary_message = match (&d.function, d.line) {
                    (Some(func), Some(line)) if !d.module.is_empty() => {
                        format!("{}: [fn {}] (line {}) {}", d.module, func, line, d.message)
                    }
                    (Some(func), None) if !d.module.is_empty() => {
                        format!("{}: [fn {}] {}", d.module, func, d.message)
                    }
                    (None, Some(line)) if !d.module.is_empty() => {
                        format!("{}: (line {}) {}", d.module, line, d.message)
                    }
                    _ if !d.module.is_empty() => format!("{}: {}", d.module, d.message),
                    (Some(func), _) => format!("[fn {}] {}", func, d.message),
                    (None, _) => d.message.clone(),
                };
                let mut out = crate::report(
                    AceOutcome::Diagnostic {
                        stage: "link".to_owned(),
                        code: d.code.clone(),
                        message: primary_message,
                        span: d.span.map(|(start, end)| AceSpan { start, end }),
                    },
                    link_err.diagnostics.len(),
                    None,
                    None,
                );
                out.diagnostics = link_err
                    .diagnostics
                    .iter()
                    .map(|diag| auto_host_runtime::AceDiagnostic {
                        module: diag.module.clone(),
                        function: diag.function.clone(),
                        stage: "link".to_owned(),
                        code: diag.code.clone(),
                        message: match diag.line {
                            Some(line) => format!("(line {line}) {}", diag.message),
                            None => diag.message.clone(),
                        },
                        span: diag.span.map(|(start, end)| AceSpan { start, end }),
                    })
                    .collect();
                return out;
            }
            return failure("ace.project/link", link_err);
        }
    };

    let mut backend = ProjectPlatform(Win32PlatformIo::default());
    let mut grants = Vec::new();
    if request.console {
        grants.extend(["console.stdout".into(), "console.stderr".into()]);
    }
    if env && allow_env_read {
        grants.extend(["platform.mem".into(), "platform.env".into()]);
    }
    if argv {
        let line = crate::sys_argv_line(request.args);
        if line.len() > 32768 {
            return crate::denied_report(
                "ace.sys/argv-overlimit",
                "the project script argv exceeds 32768 UTF-16 units",
            );
        }
        backend.0.set_run_argv_w16(line);
        grants.extend([
            "platform.mem".into(),
            "platform.clock".into(),
            "platform.process.argv".into(),
        ]);
    }

    let mut limits = generation_limits(deadline);
    // Project CLI scripts process multi-module documents (e.g. AutoDown
    // publishing templates) and emit large JSON payloads to stdout;
    // wall-clock, slot-bytes, and cancel still bound every run. A host-set
    // valid finite budget overrides this call's local step cap only.
    limits.max_steps = resolve_project_max_steps(raw_max_steps, limits.max_steps);
    limits.max_slot_bytes =
        resolve_project_max_slot_bytes(raw_max_slot_bytes, limits.max_slot_bytes);
    limits.max_console_call_bytes = limits.max_console_call_bytes.max(4 * 1024 * 1024);
    limits.max_console_run_bytes = limits.max_console_run_bytes.max(16 * 1024 * 1024);
    let mut capture = ScriptConsoleCapture {
        stdout: Vec::new(),
        stderr: Vec::new(),
        dispatches: 0,
        max_call_bytes: limits.max_console_call_bytes,
        max_run_bytes: limits.max_console_run_bytes,
    };
    let console = request
        .console
        .then_some(&mut capture as &mut dyn ConsoleHost);
    let outcome = match request.input {
        Some(text) => target.run_platform_text_value_with(
            &limits,
            cancel,
            console,
            &grants,
            &mut backend,
            &[text.as_bytes()],
        ),
        None => target.run_platform_value_with(&limits, cancel, console, &grants, &mut backend),
    };
    let mut report = match outcome {
        Ok((outcome, _)) => crate::map_outcome(outcome, None, None),
        Err(error) => return crate::denied_report("ace.project/host-admission", error),
    };
    if request.console {
        report.console = Some(AceConsoleReport {
            stdout: capture.stdout,
            stderr: capture.stderr,
            dispatches: capture.dispatches,
        });
    }
    report
}

fn input(package: &str, version: &str, id: &str, source: String) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: version.into(),
        id: id.into(),
        source,
        provider: None,
    }
}

fn failure(code: &str, error: impl std::fmt::Display) -> AceRunReport {
    crate::report(
        AceOutcome::HostFailure {
            code: code.into(),
            message: error.to_string(),
        },
        0,
        None,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_step_budget_parser_and_resolution_matrix() {
        assert_eq!(DEFAULT_PROJECT_MAX_STEPS, 50_000_000);
        assert_eq!(HARD_CAP_PROJECT_MAX_STEPS, 1_000_000_000);
        assert_eq!(project_max_steps_from(None), None);
        assert_eq!(
            resolve_project_max_steps(None, ExecLimits::default().max_steps),
            50_000_000
        );

        for (raw, expected) in [
            ("1", Some(1)),
            ("10000", Some(10_000)),
            ("50000000", Some(50_000_000)),
            ("60000000", Some(60_000_000)),
            ("1000000000", Some(1_000_000_000)),
        ] {
            assert_eq!(project_max_steps_from(Some(raw)), expected, "valid {raw}");
            assert_eq!(
                resolve_project_max_steps(Some(raw), 1_000_000),
                expected.unwrap()
            );
        }
        for raw in [
            "",
            "   ",
            " 60000000",
            "60000000 ",
            "0",
            "-1",
            "-50000000",
            "+60000000",
            "6e7",
            "abc",
            "60000000x",
            "1000000001",
            "999999999999",
            "18446744073709551615",
            "18446744073709551616",
        ] {
            assert_eq!(project_max_steps_from(Some(raw)), None, "invalid {raw:?}");
            assert_eq!(
                resolve_project_max_steps(Some(raw), 1_000_000),
                50_000_000,
                "fallback {raw:?}"
            );
        }
        assert_eq!(project_max_steps_from(None), None);
        assert_eq!(
            ExecLimits::default().max_steps,
            1_000_000,
            "global ExecLimits default unchanged"
        );
    }

    #[test]
    fn project_slot_budget_parser_and_resolution_matrix() {
        let base = 8 * 1024 * 1024;
        assert_eq!(HARD_CAP_PROJECT_MAX_SLOT_BYTES, 268_435_456);
        assert_eq!(project_max_slot_bytes_from(None), None);
        assert_eq!(resolve_project_max_slot_bytes(None, base), base);
        for (raw, expected) in [
            ("1", 1usize),
            ("65536", 65_536),
            ("8388608", 8_388_608),
            ("67108864", 67_108_864),
            ("268435456", 268_435_456),
        ] {
            assert_eq!(project_max_slot_bytes_from(Some(raw)), Some(expected));
            assert_eq!(resolve_project_max_slot_bytes(Some(raw), base), expected);
        }
        for raw in [
            "",
            " 67108864",
            "0",
            "-1",
            "+65536",
            "64m",
            "268435457",
            "18446744073709551615",
            "18446744073709551616",
        ] {
            assert_eq!(
                project_max_slot_bytes_from(Some(raw)),
                None,
                "invalid slot {raw:?}"
            );
            assert_eq!(
                resolve_project_max_slot_bytes(Some(raw), base),
                base,
                "slot fallback {raw:?}"
            );
        }
        assert_eq!(
            ExecLimits::default().max_slot_bytes,
            8_388_608,
            "global slot default unchanged"
        );
    }
}

struct ScriptConsoleCapture {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dispatches: u64,
    max_call_bytes: usize,
    max_run_bytes: usize,
}

impl ConsoleHost for ScriptConsoleCapture {
    fn retained_bytes(&self) -> usize {
        self.stdout.len().saturating_add(self.stderr.len())
    }
    fn write(
        &mut self,
        stream: ace_av_core::host::Stream,
        bytes: &[u8],
        cancel: &ace_av_core::av::CancelFlag,
    ) -> Result<(), ace_av_core::host::HostError> {
        self.dispatches += 1;
        if ace_av_core::av::CancelCheck::poll(cancel) {
            return Err(ace_av_core::host::HostError::Cancelled);
        }
        let total = self
            .retained_bytes()
            .checked_add(bytes.len())
            .ok_or(ace_av_core::host::HostError::Resource)?;
        if bytes.len() > self.max_call_bytes || total > self.max_run_bytes {
            return Err(ace_av_core::host::HostError::Resource);
        }
        let out = match stream {
            ace_av_core::host::Stream::Stdout => &mut self.stdout,
            ace_av_core::host::Stream::Stderr => &mut self.stderr,
        };
        out.try_reserve_exact(bytes.len())
            .map_err(|_| ace_av_core::host::HostError::Resource)?;
        if ace_av_core::av::CancelCheck::poll(cancel) {
            return Err(ace_av_core::host::HostError::Cancelled);
        }
        out.extend_from_slice(bytes);
        Ok(())
    }
}

// The platform env capability groups read and write opcodes. This backend only
// implements the read side, so admitting the shared capability cannot mutate
// the process environment.
struct ProjectPlatform(Win32PlatformIo);

impl PlatformIoBackend for ProjectPlatform {
    fn std_handle(&mut self, stream: StreamKind) -> Result<usize, u32> {
        self.0.std_handle(stream)
    }
    fn write_some(
        &mut self,
        stream: StreamKind,
        handle: usize,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<usize, u32> {
        self.0.write_some(stream, handle, bytes, cancel)
    }
    fn system_info(&mut self) -> (u32, u32) {
        self.0.system_info()
    }
    fn virtual_alloc(&mut self, size: usize) -> Result<*mut u8, u32> {
        self.0.virtual_alloc(size)
    }
    fn virtual_free(&mut self, base: *mut u8, size: usize) -> Result<(), u32> {
        self.0.virtual_free(base, size)
    }
    fn env_get_w16(&mut self, key: &[u16], output: &mut [u16]) -> Result<usize, u32> {
        self.0.env_get_w16(key, output)
    }
    fn clock_mono_ms(&mut self) -> Result<i64, u32> {
        self.0.clock_mono_ms()
    }
    fn clock_unix_ms(&mut self) -> Result<i64, u32> {
        self.0.clock_unix_ms()
    }
    fn proc_run_argv_w16(&mut self, output: &mut [u16]) -> Result<usize, u32> {
        self.0.proc_run_argv_w16(output)
    }
}
