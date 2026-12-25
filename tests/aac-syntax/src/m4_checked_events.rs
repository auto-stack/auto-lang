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

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub const GEN1_DIR: &str = "AAC1053_GEN1_DIR";
pub const COMPILE_EXE: &str = "aac1053-compile.exe";
pub const COMPILE_MANIFEST: &str = "compile.manifest";

static ADMITTED: OnceLock<Mutex<HashMap<(PathBuf, Option<String>), Result<PathBuf, String>>>> =
    OnceLock::new();

fn mode_contract(mode: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match mode {
        "debug" => Some((
            "direct-ac",
            "cranelift",
            "direct-ac",
            "aapcs64/priv-i32-bool-v1",
        )),
        "release" => Some(("a2r", "rustc-llvm", "a2r", "aapcs64-linux-gnu")),
        _ => None,
    }
}

/// Admit one prepared Gen1 directory for an out-of-process consumer
/// (PLAN-1454 F-01): the same v3-format, public-mode, path/backend/purpose,
/// target/ABI and executable-digest checks as `compile_entry`, addressed by an
/// absolute path instead of `AAC1053_GEN1_DIR`. `baseline-a2r` and old
/// two-line manifests are refused here too.
pub fn admit_producer_entry(root: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("preparation directory must be absolute".into());
    }
    admit_at(root, &None)
}

/// The prepared compile entry: `AAC1053_GEN1_DIR` must name the directory
/// `prepare-gen1` wrote, whose `compile.manifest` declares a public mode and
/// whose second line is the digest of `aac1053-compile.exe`. An optional
/// `ACE_GEN1_MODE` expected mode is enforced when present.
pub fn compile_entry() -> Result<PathBuf, String> {
    let root = std::env::var_os(GEN1_DIR)
        .map(PathBuf::from)
        .ok_or_else(|| {
            format!("prepare the Gen1 compile entry (prepare-gen1, PLAN-1406) and set {GEN1_DIR}")
        })?;
    if !root.is_absolute() {
        return Err(format!("{GEN1_DIR} must be absolute"));
    }
    let expected = match std::env::var("ACE_GEN1_MODE") {
        Ok(value) => {
            let value = value.trim().to_owned();
            if !matches!(value.as_str(), "debug" | "release") {
                return Err(format!("ACE_GEN1_MODE `{value}` is not debug or release"));
            }
            Some(value)
        }
        Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err("ACE_GEN1_MODE must be valid UTF-8".into()),
    };
    let key = (root.clone(), expected.clone());
    let mut map = ADMITTED
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .map_err(|_| "Gen1 admission cache mutex poisoned".to_owned())?;
    if let Some(entry) = map.get(&key) {
        return entry.clone();
    }
    let result = admit_at(&root, &expected);
    map.insert(key, result.clone());
    result
}

fn admit_at(root: &Path, expected: &Option<String>) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(root.join(COMPILE_MANIFEST))
        .map_err(|err| format!("read the Gen1 compile manifest: {err}"))?;
    let mut lines = text.lines();
    let fingerprint = lines.next().ok_or("the Gen1 compile manifest is empty")?;
    if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the Gen1 compile manifest has no valid source fingerprint".into());
    }
    let digest = lines
        .next()
        .ok_or_else(|| "the Gen1 compile manifest has no executable digest".to_string())?;
    let mut fields = HashMap::new();
    for line in lines {
        if let Some((field, value)) = line.split_once('=') {
            fields.insert(field, value);
        }
    }
    if fields.get("format").copied() != Some("gen1-compile-manifest/3") {
        return Err("the Gen1 compile manifest is not the mode-bearing format".into());
    }
    let mode = fields
        .get("mode")
        .copied()
        .ok_or("the Gen1 compile manifest is missing mode")?;
    let (path, backend, purpose_backend, abi) = mode_contract(mode)
        .ok_or_else(|| format!("the Gen1 compile manifest mode `{mode}` is not public"))?;
    if let Some(expected) = expected {
        if mode != expected {
            return Err(format!(
                "Gen1 preparation mode `{mode}` does not match expected `{expected}`"
            ));
        }
    }
    if fields.get("compile_path").copied() != Some(path)
        || fields.get("codegen_backend").copied() != Some(backend)
        || fields.get("backend").copied() != Some(purpose_backend)
        || fields.get("purpose").copied() != Some("gen1-compile-entry")
    {
        return Err("the Gen1 compile manifest path/backend does not match its mode".into());
    }
    if fields.get("target").copied() != Some("aarch64-unknown-linux-gnu")
        || fields.get("execution_target").copied() != Some("aarch64-unknown-linux-gnu")
        || fields.get("abi").copied() != Some(abi)
    {
        return Err(
            "the Gen1 compile manifest target/ABI does not match the Spark contract".into(),
        );
    }
    let exe = root.join(COMPILE_EXE);
    let bytes = std::fs::read(&exe).map_err(|err| format!("read the Gen1 compile entry: {err}"))?;
    if blake3::hash(&bytes).to_hex().as_str() != digest {
        return Err("the Gen1 compile entry digest differs from its preparation".into());
    }
    Ok(exe)
}

#[cfg(test)]
mod admission_tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "m4-checked-events-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest(mode: &str, digest: &str) -> String {
        let (path, backend, abi) = match mode {
            "debug" => ("direct-ac", "cranelift", "aapcs64/priv-i32-bool-v1"),
            "release" => ("a2r", "rustc-llvm", "aapcs64-linux-gnu"),
            _ => ("direct-ac", "cranelift", "aapcs64/priv-i32-bool-v1"),
        };
        format!(
            "{fp}\n{digest}\nruntime\ntool\nrustc_args=\nkey=key123\npurpose=gen1-compile-entry\nbackend={path}\nmode={mode}\ncompile_path={path}\ncodegen_backend={backend}\ntarget=aarch64-unknown-linux-gnu\nabi={abi}\nfrontend=semantic-driver/1\nimplementation=independent-m5-ace-impl\nexecution_target=aarch64-unknown-linux-gnu\nformat=gen1-compile-manifest/3\n",
            fp = "a".repeat(64)
        )
    }

    #[test]
    fn m4_reader_rejects_non_public_mixed_and_digest_tampered_manifests() {
        let root = temp_root("admit");
        let bytes = b"compiler-bytes";
        let digest = blake3::hash(bytes).to_hex().to_string();
        std::fs::write(root.join(COMPILE_EXE), bytes).unwrap();
        let good = manifest("debug", &digest);
        std::fs::write(root.join(COMPILE_MANIFEST), &good).unwrap();
        assert_eq!(admit_at(&root, &None).unwrap(), root.join(COMPILE_EXE));
        assert_eq!(
            admit_at(&root, &Some("debug".to_owned())).unwrap(),
            root.join(COMPILE_EXE)
        );
        assert!(admit_at(&root, &Some("release".to_owned()))
            .unwrap_err()
            .contains("does not match expected"));

        let cases = [
            (
                "mode swap",
                good.replace("mode=debug", "mode=release"),
                "path/backend",
            ),
            (
                "non-public baseline",
                good.replace("mode=debug", "mode=baseline-a2r"),
                "not public",
            ),
            (
                "old format",
                good.replace("gen1-compile-manifest/3", "gen1-compile-manifest/2"),
                "mode-bearing format",
            ),
            (
                "abi swap",
                good.replace("aapcs64/priv-i32-bool-v1", "other-abi"),
                "target/ABI",
            ),
            (
                "path swap",
                good.replace("compile_path=direct-ac", "compile_path=a2r"),
                "path/backend",
            ),
        ];
        for (label, text, needle) in cases {
            std::fs::write(root.join(COMPILE_MANIFEST), text).unwrap();
            let err = admit_at(&root, &None).unwrap_err();
            assert!(
                err.contains(needle),
                "{label}: expected `{needle}` in {err}"
            );
        }
        std::fs::write(
            root.join(COMPILE_MANIFEST),
            format!("{}\n{}\n", "a".repeat(64), digest),
        )
        .unwrap();
        assert!(admit_at(&root, &None)
            .unwrap_err()
            .contains("mode-bearing format"));
        std::fs::write(
            root.join(COMPILE_MANIFEST),
            manifest("debug", &"0".repeat(64)),
        )
        .unwrap();
        assert!(admit_at(&root, &None)
            .unwrap_err()
            .contains("digest differs"));
        std::fs::write(root.join(COMPILE_MANIFEST), &good).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }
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
