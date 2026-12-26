//! Spark-only, opt-in measurement. No compiler or consumer in this long-lived
//! process may admit a post-edit artifact. Always launch fresh child tools.
use std::{env, path::Path, process::Command};

#[path = "gen1-cycle/experiment.rs"]
mod experiment;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !cfg!(all(
        target_arch = "aarch64",
        target_os = "linux",
        target_env = "gnu"
    )) {
        return Err("requires Spark Linux ARM64".into());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    if env::current_dir()? != root {
        return Err("start in the building plan worktree".into());
    }
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("event-admission") if args.len() == 1 => {
            ace_aac_syntax_conformance::m4_checked_events::compile_entry()
                .map_err(|err| format!("event admission: {err}"))?;
            return Ok(());
        }
        Some("prepare-experiment") => return experiment::prepare(&args[1..]),
        Some("reopen-experiment") => return experiment::reopen(&args[1..]),
        _ => {}
    }
    let mut launcher = Command::new("python3");
    launcher
        .args(["-B", "-E", "-s"])
        .arg(root.join("tests/aac-gen1/examples/gen1-cycle/cycle.py"))
        .arg(
            ace_aac_gen1_conformance::compile_fingerprint()
                .to_hex()
                .as_str(),
        )
        .args(env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(launcher.exec().into())
    }
    #[cfg(not(unix))]
    Err("requires Unix process control".into())
}
