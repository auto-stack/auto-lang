//! Process module — process arguments and detached process spawning.
//!
//! Plan 013 G6: provides the runtime for transpiled `process.spawn(args)`,
//! used by the auto-ai-client daemon bootstrap. `args` is a Vec<String> whose
//! first element is the program path; the rest are arguments. Returns the
//! spawned child's PID (>0 on success, 0 on failure) — matching Auto's
//! `process.spawn` contract.
//!
//! PLAN-050: provides `process.args()` matching `stdlib/auto/process.at:8`,
//! returning the current process's UTF-8/lossy command-line arguments.

use std::process::{Command, Stdio};

/// Return the current process's command-line arguments (first element is the
/// program name), matching `stdlib/auto/process.at:8` (`pub fn args() []str`).
pub fn args() -> Vec<String> {
    std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

/// Spawn a detached process. `args[0]` is the program; `args[1..]` are args.
/// Returns the child PID on success, 0 on failure.
pub fn spawn(args: Vec<String>) -> u32 {
    if args.is_empty() {
        return 0;
    }
    let prog = &args[0];
    let rest = &args[1..];
    match Command::new(prog)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child.id(),
        Err(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_matches_current_process_argv() {
        let got = args();
        let expected: Vec<String> = std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(!got.is_empty(), "process argv must include program name");
        assert_eq!(got, expected);
    }
}
