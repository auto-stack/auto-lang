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

/// Execute the exact bytes admitted at link time. A sealed descriptor keeps
/// path replacement and in-place writes out of the verify-to-exec interval.
#[cfg(target_arch = "aarch64")]
pub fn run_aarch64_elf(
    link: &crate::link_driver::ElfLink,
    args: &[impl AsRef<OsStr>],
) -> Result<LinuxRun, MnError> {
    use std::os::fd::AsRawFd;
    let file = open_aarch64_elf(link)?;
    let path = format!("/proc/self/fd/{}", file.as_raw_fd());
    run_linux_argv(
        Path::new(&path),
        args,
        RUN_BUDGET,
        CaptureCaps {
            stdout_max: STREAM_CAP,
            stderr_max: STREAM_CAP,
        },
    )
}

/// Keep the handle live when running a checked image under a process-tree
/// harness. A grandchild may open /proc/<holder pid>/fd/<fd> while it lives.
#[cfg(target_arch = "aarch64")]
pub fn open_aarch64_elf(link: &crate::link_driver::ElfLink) -> Result<std::fs::File, MnError> {
    use rustix::fs::{fcntl_add_seals, memfd_create, MemfdFlags, SealFlags};
    use std::io::Write;
    let bytes = crate::link_driver::read_console_image(&link.exe_path)?;
    crate::platform_io_linux::audit_elf_for_target(
        crate::mn_target::TargetDesc::LINUX_AARCH64,
        &bytes,
        rustix::param::page_size() as u64,
    )?;
    if Some(blake3::hash(&bytes)) != link.arm_digest() {
        return Err(MnError::Admit("elf", "image changed since link".into()));
    }
    let fd = memfd_create(
        "ace-console",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )
    .map_err(|e| MnError::Infra(format!("ELF memfd: {e}")))?;
    let mut file = std::fs::File::from(fd);
    file.write_all(&bytes)
        .map_err(|e| MnError::Infra(format!("ELF snapshot: {e}")))?;
    fcntl_add_seals(
        &file,
        SealFlags::SEAL | SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE,
    )
    .map_err(|e| MnError::Infra(format!("ELF seal: {e}")))?;
    Ok(file)
}
