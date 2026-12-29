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
use std::time::Instant;

pub const GEN1_DIR: &str = "AAC1053_GEN1_DIR";
pub const COMPILE_EXE: &str = "aac1053-compile.exe";
pub const COMPILE_MANIFEST: &str = "compile.manifest";

// The compiler runs on the host, even when a later stage emits a foreign target.
const WIN64: bool = cfg!(all(
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
));
const LINUX_X64: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
const PRODUCER_TARGET: &str = if WIN64 {
    "x86_64-pc-windows-msvc"
} else if LINUX_X64 {
    "x86_64-unknown-linux-gnu"
} else {
    "aarch64-unknown-linux-gnu"
};

fn mode_contract(mode: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match mode {
        "debug" if WIN64 => Some((
            "direct-ac",
            "cranelift",
            "direct-ac",
            "msvc-x64/priv-i32-bool-v1",
        )),
        "release" if WIN64 => Some(("a2r", "rustc-llvm", "a2r", "x86_64-pc-windows-msvc")),
        "debug" if LINUX_X64 => Some((
            "direct-ac",
            "cranelift",
            "direct-ac",
            "sysv-x64/priv-i32-bool-v1",
        )),
        "release" if LINUX_X64 => Some(("a2r", "rustc-llvm", "a2r", "x86_64-unknown-linux-gnu")),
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
/// target/ABI, frontend identity and executable digest checks as `compile_entry`,
/// using an absolute path instead of `AAC1053_GEN1_DIR`. Reject `baseline-a2r`
/// and old two-line manifests here too.
pub fn admit_producer_entry(root: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("preparation directory must be absolute".into());
    }
    if std::env::var_os("ACE_GEN1_EXPERIMENT_EXPECT").is_some() {
        return Err("public producer admission cannot consume an experimental expectation".into());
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
    // Directory contents can change after both success and rejection.
    let pin = std::env::var_os("ACE_GEN1_EXPERIMENT_EXPECT")
        .map(|s| {
            s.into_string()
                .map_err(|_| "invalid experiment expectation")
        })
        .transpose()?;
    admit_bound(&root, &expected, pin.as_deref())
}

fn admit_at(root: &Path, expected: &Option<String>) -> Result<PathBuf, String> {
    admit_bound(root, expected, None)
}

fn admit_bound(
    root: &Path,
    expected: &Option<String>,
    pin: Option<&str>,
) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(root.join(COMPILE_MANIFEST))
        .map_err(|err| format!("read the Gen1 compile manifest: {err}"))?;
    let mut lines = text.lines();
    let fingerprint = lines.next().ok_or("the Gen1 compile manifest is empty")?;
    let fingerprint = if pin.is_some() {
        fingerprint
            .strip_prefix("exp1:")
            .ok_or("experiment fingerprint missing")?
    } else {
        fingerprint
    };
    if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the Gen1 compile manifest has no valid source fingerprint".into());
    }
    let digest = lines
        .next()
        .ok_or_else(|| "the Gen1 compile manifest has no executable digest".to_string())?;
    let mut fields = HashMap::new();
    for line in lines {
        if let Some((field, value)) = line.split_once('=') {
            if !matches!(
                field,
                "rustc_args"
                    | "rustc_args_json"
                    | "key"
                    | "purpose"
                    | "mode"
                    | "compile_path"
                    | "codegen_backend"
                    | "backend"
                    | "target"
                    | "abi"
                    | "frontend"
                    | "frontend_mode"
                    | "handwritten_syntax_files"
                    | "implementation"
                    | "execution_target"
                    | "format"
                    | "linker_identity"
                    | "rustc_identity_digest"
                    | "native_id"
                    | "native_proof"
            ) {
                // The direct tool identity precedes the argument fields.
                if line.starts_with("direct-ac-cranelift|") && fields.is_empty() {
                    continue;
                }
                return Err(format!("unknown compile manifest field {field}"));
            }
            if fields.insert(field, value).is_some() {
                return Err(format!("duplicate compile manifest field {field}"));
            }
        }
    }
    let key = fields.get("key").copied().unwrap_or_default();
    if let Some(expected) = pin {
        if !key.starts_with("exp1-")
            || fields.get("format").copied() != Some("gen1-compile-experiment/1")
            || fields.get("mode").copied() != Some("debug")
        {
            return Err("wrong experiment mode or domain".into());
        }
        let hash = |name: &str| {
            std::fs::read(root.join(name))
                .map(|v| blake3::hash(&v).to_hex().to_string())
                .map_err(|e| e.to_string())
        };
        let id = fields.get("native_id").ok_or("missing native_id")?;
        let actual = format!(
            "{id}:{key}:{digest}:{}:{}:{}",
            blake3::hash(text.as_bytes()).to_hex(),
            hash("tools.manifest")?,
            hash("preparation.receipt.json")?
        );
        if actual != expected {
            return Err("experiment expectation mismatch".into());
        }
    } else if key.starts_with("exp1-")
        || fields.get("format").copied() != Some("gen1-compile-manifest/3")
    {
        return Err("the Gen1 compile manifest is not the mode-bearing format".into());
    }
    if key.starts_with("ac1-") || pin.is_some() {
        for k in ["native_id", "native_proof"] {
            if !fields
                .get(k)
                .is_some_and(|v| blake3::Hash::from_hex(v).is_ok())
            {
                return Err(format!("missing or invalid native field {k}"));
            }
        }
        if fields.get("mode").copied() != Some("debug")
            || fields.get("rustc_args").copied() != Some("")
            || fields.get("rustc_args_json").copied() != Some("[]")
        {
            return Err("wrong native manifest".into());
        }
    } else if fields.contains_key("native_id") || fields.contains_key("native_proof") {
        return Err("unexpected native identity".into());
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
    if fields.get("target").copied() != Some(PRODUCER_TARGET)
        || fields.get("execution_target").copied() != Some(PRODUCER_TARGET)
        || fields.get("abi").copied() != Some(abi)
    {
        return Err("the Gen1 compile manifest target/ABI does not match the host contract".into());
    }
    // Match Gen1's generated frontend contract even for release preparations
    // without a native proof. A package and an executable digest alone do
    // not identify the frontend that produced the checked events.
    for (field, required) in [
        ("frontend", "semantic-driver/1"),
        ("frontend_mode", "generated-auto-av"),
        ("handwritten_syntax_files", "0"),
        ("implementation", "independent-m5-ace-impl"),
    ] {
        if fields.get(field).copied() != Some(required) {
            return Err(format!(
                "the Gen1 compile manifest requires {field}={required}"
            ));
        }
    }
    let exe = root.join(COMPILE_EXE);
    let bytes = std::fs::read(&exe).map_err(|err| format!("read the Gen1 compile entry: {err}"))?;
    if blake3::hash(&bytes).to_hex().as_str() != digest {
        return Err("the Gen1 compile entry digest differs from its preparation".into());
    }
    crate::gen1_native_record::admit_record(
        root,
        &fields,
        &text,
        fingerprint,
        digest,
        bytes.len(),
        pin.is_some(),
    )?;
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
        let target = if WIN64 {
            "x86_64-pc-windows-msvc"
        } else {
            "aarch64-unknown-linux-gnu"
        };
        let (path, backend, abi) = match mode {
            "debug" if WIN64 => ("direct-ac", "cranelift", "msvc-x64/priv-i32-bool-v1"),
            "release" if WIN64 => ("a2r", "rustc-llvm", "x86_64-pc-windows-msvc"),
            "debug" => ("direct-ac", "cranelift", "aapcs64/priv-i32-bool-v1"),
            "release" => ("a2r", "rustc-llvm", "aapcs64-linux-gnu"),
            _ => ("direct-ac", "cranelift", "aapcs64/priv-i32-bool-v1"),
        };
        format!(
            "{fp}\n{digest}\nruntime\ntool\nrustc_args=\nkey=key123\npurpose=gen1-compile-entry\nbackend={path}\nmode={mode}\ncompile_path={path}\ncodegen_backend={backend}\ntarget={target}\nabi={abi}\nfrontend=semantic-driver/1\nfrontend_mode=generated-auto-av\nhandwritten_syntax_files=0\nimplementation=independent-m5-ace-impl\nexecution_target={target}\nformat=gen1-compile-manifest/3\n",
            fp = "a".repeat(64)
        )
    }

    #[test]
    fn m4_reader_rejects_non_public_mixed_and_digest_tampered_manifests() {
        let root = temp_root("admit");
        let bytes = b"compiler-bytes";
        let digest = blake3::hash(bytes).to_hex().to_string();
        std::fs::write(root.join(COMPILE_EXE), bytes).unwrap();
        let release = manifest("release", &digest);
        std::fs::write(root.join(COMPILE_MANIFEST), &release).unwrap();
        assert_eq!(
            admit_at(&root, &Some("release".into())).unwrap(),
            root.join(COMPILE_EXE)
        );
        let foreign = if WIN64 {
            "aarch64-unknown-linux-gnu"
        } else {
            "x86_64-pc-windows-msvc"
        };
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
                good.replace(
                    if WIN64 {
                        "msvc-x64/priv-i32-bool-v1"
                    } else {
                        "aapcs64/priv-i32-bool-v1"
                    },
                    "other-abi",
                ),
                "target/ABI",
            ),
            (
                "foreign execution host",
                good.replace(
                    &format!("execution_target={PRODUCER_TARGET}"),
                    &format!("execution_target={foreign}"),
                ),
                "target/ABI",
            ),
            (
                "foreign producer target",
                good.replacen(
                    &format!("target={PRODUCER_TARGET}"),
                    &format!("target={foreign}"),
                    1,
                ),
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
