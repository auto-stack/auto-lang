//! Native Linux execution for linked ELF and the prepared Linux AV runner.

use crate::config::{RUN_BUDGET, STREAM_CAP};
use crate::MnError;
use ace_core::link::CaptureCaps;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

#[derive(Debug)]
pub struct LinuxRun {
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn run_elf_console_lane(executable: &Path) -> Result<LinuxRun, MnError> {
    run_linux_argv(
        executable,
        &[] as &[&OsStr],
        RUN_BUDGET,
        CaptureCaps {
            stdout_max: STREAM_CAP,
            stderr_max: STREAM_CAP,
        },
    )
}

pub fn run_linux_argv(
    executable: &Path,
    args: &[impl AsRef<OsStr>],
    budget: Duration,
    caps: CaptureCaps,
) -> Result<LinuxRun, MnError> {
    use auto_tool_execution::{
        run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
    };

    if !executable.is_absolute() {
        return Err(MnError::Infra(format!(
            "Linux executable must have an absolute path: {}",
            executable.display()
        )));
    }
    let mut spec = ExecutionSpec::new(
        std::iter::once(executable.as_os_str()).chain(args.iter().map(AsRef::as_ref)),
    );
    spec.tree_scope = TreeScope::ProcessTree;
    spec.stdin = StdioPolicy::Null;
    spec.stdout = StdioPolicy::Piped;
    spec.stderr = StdioPolicy::Piped;
    let policy = BoundedPolicy {
        exec_deadline: budget,
        cleanup_deadline: Duration::from_secs(2),
        stdout_cap: Some(caps.stdout_max),
        stderr_cap: Some(caps.stderr_max),
    };
    let result = run_bounded(&spec, &policy)
        .map_err(|error| MnError::Infra(format!("Linux run {}: {error}", executable.display())))?;
    let (exit_code, signal) = match result.kind {
        ExitKind::Success => (Some(0), None),
        ExitKind::Failure(code) => (Some(code), None),
        ExitKind::Terminated { signal } => (None, Some(signal)),
        other => {
            return Err(MnError::Infra(format!(
                "unexpected Linux terminal state: {other:?}"
            )))
        }
    };

    Ok(LinuxRun {
        exit_code,
        signal,
        stdout: result.stdout.unwrap_or_default(),
        stderr: result.stderr.unwrap_or_default(),
    })
}
