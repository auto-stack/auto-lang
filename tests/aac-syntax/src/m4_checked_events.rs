//! PLAN-1430: driving the prepared Gen1 compile entry from the M4 tests.
//!
//! The Auto ACE under test is the one `prepare-gen1` builds (PLAN-1406):
//! the shared `semantic_driver.at` plus the whole AAC subject tree, compiled
//! by the Gen0 frontend, lowered by A2R and built by rustc into
//! `aac1053-compile.exe`. Tests admit that executable from
//! `AAC1053_GEN1_DIR` and hand it a project directory; nothing here compiles
//! the compiler.
//!
//! `AAC1047_HIR=events` is the driver's checked event observation: every
//! stage of the reference pipeline, the dispatch probes of
//! `AAC1430_PROBES` and the publication entry (see `semantic_driver.at`).
//!
//! Admission binds the executable to its preparation manifest (the digest
//! of the exact bytes). The manifest's source fingerprint is verified by
//! the `ace-aac-gen1-conformance` suite, which shares this preparation
//! directory; this crate does not depend on that suite.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

pub const GEN1_DIR: &str = "AAC1053_GEN1_DIR";
pub const COMPILE_EXE: &str = "aac1053-compile.exe";
pub const COMPILE_MANIFEST: &str = "compile.manifest";

static ADMITTED: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// The prepared compile entry: `AAC1053_GEN1_DIR` must name the directory
/// `prepare-gen1` wrote, whose `compile.manifest` second line is the digest
/// of `aac1053-compile.exe`.
pub fn compile_entry() -> Result<PathBuf, String> {
    ADMITTED
        .get_or_init(|| {
            let root = std::env::var_os(GEN1_DIR).map(PathBuf::from).ok_or_else(|| {
                format!("prepare the Gen1 compile entry (prepare-gen1, PLAN-1406) and set {GEN1_DIR}")
            })?;
            if !root.is_absolute() {
                return Err(format!("{GEN1_DIR} must be absolute"));
            }
            let text = std::fs::read_to_string(root.join(COMPILE_MANIFEST))
                .map_err(|err| format!("read the Gen1 compile manifest: {err}"))?;
            let digest = text
                .lines()
                .nth(1)
                .ok_or_else(|| "the Gen1 compile manifest has no executable digest".to_string())?;
            let exe = root.join(COMPILE_EXE);
            let bytes =
                std::fs::read(&exe).map_err(|err| format!("read the Gen1 compile entry: {err}"))?;
            if blake3::hash(&bytes).to_hex().as_str() != digest {
                return Err("the Gen1 compile entry digest differs from its preparation".into());
            }
            Ok(exe)
        })
        .clone()
}

/// One project handed to the driver: modules as `(inventory entry,
/// source)`, where an entry is `module` or `package/module`, plus the
/// dispatch probe records of `AAC1430_PROBES`. Returns the report and the
/// wall seconds of the run.
pub fn run_events_project(modules: &[(&str, &str)], probes: &str) -> Result<(String, f64), String> {
    let exe = compile_entry()?;
    let dir = crate::scratch("m4-1430-project");
    let mut inventory = Vec::with_capacity(modules.len());
    for (entry, source) in modules {
        let path = dir.join(format!("{entry}.at"));
        let parent = path.parent().expect("module directory");
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("create the module directory: {err}"))?;
        std::fs::write(&path, source).map_err(|err| format!("write the module: {err}"))?;
        inventory.push(*entry);
    }
    let output = dir.join("report.txt");
    let started = Instant::now();
    let run = std::process::Command::new(exe)
        .current_dir(&dir)
        .env("AAC1047_PROJECT", &dir)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", inventory.join("\n"))
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "events")
        .env("AAC1430_PROBES", probes)
        .env("AAC1047_OUTPUT", &output)
        .output()
        .map_err(|err| format!("run the Gen1 compile entry: {err}"))?;
    let elapsed = started.elapsed().as_secs_f64();
    // The native wrapper reports a trap on its output and still exits 0.
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) || speech.contains("trap:") {
        return Err(format!(
            "the Gen1 compile entry exited {:?}: {}",
            run.status.code(),
            speech.trim()
        ));
    }
    let report = std::fs::read_to_string(&output)
        .map_err(|err| format!("read the checked event report ({speech}): {err}"))?;
    Ok((report, elapsed))
}
