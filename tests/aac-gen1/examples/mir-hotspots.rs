//! PLAN-1490. Spark-only observation of the direct AC compiler. The baseline
//! sampler uses the same children and running contract as gen1-cycle.
use ace_aac_gen1_conformance as gen1;
use serde_json::json;
use std::{env, path::Path, process::Command};

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
#[path = "mir-hotspots/units.rs"]
mod units;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    if !gen1::SPARK || env::current_dir()? != root {
        return Err("run in the building Spark Linux ARM64 worktree".into());
    }
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    match args.as_slice() {
        [flag] if flag == "--micro" => return units::micro(),
        [flag, dir] if flag == "--census" => return units::units(Path::new(dir), None),
        [flag, dir, names @ ..] if flag == "--units" && !names.is_empty() => {
            return units::units(Path::new(dir), Some(names))
        }
        _ => {}
    }
    if let [flag, dir] = args.as_slice() {
        if flag == "--admit" {
            // The caller supplies the producer's pin for experimental artifacts.
            // Admission reads the executable and verifies its digest and ISA proof.
            let (path, manifest) =
                gen1::admit_consumer(Path::new(dir), Some(gen1::Gen1Mode::Debug))?;
            println!(
                "{}",
                json!({
                    "exe": path, "elf": manifest.digest, "key": manifest.key,
                    "fingerprint": manifest.fingerprint, "native_id": manifest.native_id,
                    "frontend_mode": manifest.frontend_mode,
                    "handwritten_syntax_files": manifest.handwritten_syntax_files,
                    "closure": gen1::direct_ac::closure_compare(),
                })
            );
            return Ok(());
        }
    }
    let mut launcher = Command::new("python3");
    launcher
        .args(["-B", "-E", "-s"])
        .arg(root.join("tests/aac-gen1/examples/mir-hotspots/run.py"))
        .arg(env::current_exe()?)
        .arg(gen1::compile_fingerprint().to_string())
        .args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(launcher.exec().into())
    }
    #[cfg(not(unix))]
    Err("requires Unix process control".into())
}
