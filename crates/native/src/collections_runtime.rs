//! Content/build-bound preparation of the one native collections support lib.
//! All preparation belongs inside the request window; a matching stamp avoids
//! cargo, but never skips hashing the current source/dependency/library bytes.
use crate::{config, MnError};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
pub const ABI: &str = "mn.collections.runtime/3";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub abi: String,
    pub build_key: String,
    pub content_hash: String,
}
pub struct Prepared {
    pub identity: Identity,
    pub library: PathBuf,
    pub cargo_invocations: u64,
}
impl Identity {
    pub fn tag(&self, layout: &str) -> String {
        format!(
            "{};profile={};codegen={};build={};library={};layout={}",
            self.abi,
            crate::collections_layout::PROFILE,
            crate::collections_layout::CODEGEN,
            self.build_key,
            self.content_hash,
            layout
        )
    }
}
fn io(error: impl std::fmt::Display) -> MnError {
    MnError::Infra(format!("collections runtime: {error}"))
}
pub fn file_hash(path: &Path) -> Result<String, MnError> {
    let mut meter = auto_tool_execution::file_profile::Measurement::start();
    let mut file = std::fs::File::open(path).map_err(io)?;
    let mut buffer = [0u8; 65536];
    let mut h = blake3::Hasher::new();
    loop {
        let n = meter.read(&mut file, &mut buffer).map_err(io)?;
        if n == 0 {
            break;
        }
        h.update(&buffer[..n]);
    }
    let digest = h.finalize().to_hex().to_string();
    meter.finish(path, module_path!(), "blake3", &digest);
    Ok(digest)
}
fn workspace() -> Result<PathBuf, MnError> {
    let mut roots = Vec::new();
    if let Some(root) = std::env::var_os("AUTO_LANG_ROOT") {
        roots.push(PathBuf::from(root));
    }
    // Hash each ancestor Cargo config once. Walking a lexical
    // crates/native/../.. would also visit the checkout a second time,
    // invalidating the attestation when another worker uses AUTO_LANG_ROOT.
    if let Some(root) = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2) {
        roots.push(root.to_owned());
    }
    roots.push(PathBuf::from("D:/autostack/auto-lang"));
    roots
        .into_iter()
        .find(|root| root.join("crates/collections-runtime/Cargo.toml").is_file())
        .ok_or_else(|| io("runtime source workspace not found"))
}
fn source_files(root: &Path, files: &mut Vec<PathBuf>) -> Result<(), MnError> {
    for entry in std::fs::read_dir(root).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.is_dir() {
            source_files(&path, files)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    Ok(())
}
fn command(cmd: &mut Command) -> Result<ace_core::link::CapturedRun, MnError> {
    ace_core::link::run_deadlined_captured(
        cmd,
        config::BUILD_BUDGET,
        ace_core::link::CaptureCaps {
            stdout_max: config::STREAM_CAP,
            stderr_max: config::STREAM_CAP,
        },
    )
    .map_err(|e| io(format!("{e:?}")))
}
fn executable_hash(name: &str) -> Result<String, MnError> {
    let path = Path::new(name);
    if path.is_file() {
        return file_hash(path);
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            for extension in ["", ".exe", ".cmd", ".bat"] {
                let candidate = directory.join(format!("{name}{extension}"));
                if candidate.is_file() {
                    return file_hash(&candidate);
                }
            }
        }
    }
    Err(io(format!(
        "cannot bind compiler/wrapper executable {name:?}"
    )))
}
pub fn prepare(override_library: Option<&Path>) -> Result<Prepared, MnError> {
    static SERIAL: Mutex<()> = Mutex::new(());
    let _guard = SERIAL
        .lock()
        .map_err(|_| io("runtime preparation lock poisoned"))?;
    let (profile, may_build) = config::native_runtime_build()?;
    let root = workspace()?;
    let runtime = root.join("crates/collections-runtime");
    let text = root.join("crates/text-runtime");
    let mut files = vec![
        runtime.join("Cargo.toml"),
        root.join("Cargo.toml"),
        root.join("Cargo.lock"),
        text.join("Cargo.toml"),
    ];
    source_files(&runtime.join("src"), &mut files)?;
    source_files(&text.join("src"), &mut files)?;
    files.sort();
    // Cargo reads ancestor and user configuration too; bind its actual bytes,
    // not merely the nominal release profile in Cargo.toml.
    let mut configs = Vec::new();
    for parent in runtime.ancestors() {
        for name in ["config", "config.toml"] {
            let p = parent.join(".cargo").join(name);
            if p.is_file() {
                configs.push(p);
            }
        }
    }
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".cargo")));
    if let Some(home) = home {
        for name in ["config", "config.toml"] {
            let p = home.join(name);
            if p.is_file() {
                configs.push(p);
            }
        }
    }
    configs.sort();
    configs.dedup();
    let mut compiler = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    compiler.arg("-vV");
    let compiler = command(&mut compiler)?;
    if compiler.exit_code != Some(0) {
        return Err(io("rustc identity query failed"));
    }
    let mut h = blake3::Hasher::new();
    h.update(b"mn.collections.runtime-build/1");
    h.update(config::MN_TARGET.as_bytes());
    if profile == "runtime-dev" {
        h.update(profile.as_bytes());
    }
    h.update(&compiler.stdout);
    for key in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
        "RUSTC",
        "RUSTUP_TOOLCHAIN",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
    ] {
        let value = std::env::var(key).unwrap_or_default();
        h.update(&(value.len() as u64).to_le_bytes());
        h.update(value.as_bytes());
        if matches!(key, "RUSTC" | "RUSTC_WRAPPER" | "RUSTC_WORKSPACE_WRAPPER") && !value.is_empty()
        {
            h.update(executable_hash(&value)?.as_bytes());
        }
    }
    let mut extra: Vec<_> = std::env::vars()
        .filter(|(key, _)| {
            key.starts_with("CARGO_PROFILE_RELEASE_")
                || key.starts_with("CARGO_PROFILE_RUNTIME_RELEASE_")
                || (profile == "runtime-dev"
                    && (key.starts_with("CARGO_PROFILE_DEV_")
                        || key.starts_with("CARGO_PROFILE_RUNTIME_DEV_")))
                || key.starts_with("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_")
        })
        .collect();
    extra.sort();
    for (key, value) in extra {
        h.update(key.as_bytes());
        h.update(&(value.len() as u64).to_le_bytes());
        h.update(value.as_bytes());
    }
    for config in configs {
        let bytes = std::fs::read(config).map_err(io)?;
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    for file in &files {
        let bytes = std::fs::read(file).map_err(io)?;
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    let build_key = h.finalize().to_hex().to_string();
    let library = root
        .join("target")
        .join(config::MN_TARGET)
        .join(profile)
        .join("ace_collections_runtime.lib");
    let stamp = library.with_extension("identity.json");
    let old: Option<Identity> = std::fs::read(&stamp)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let mut cargo_invocations = 0;
    let identity = if old
        .as_ref()
        .is_some_and(|old| old.build_key == build_key && old.abi == ABI)
        && library.is_file()
    {
        let old = old.unwrap();
        if file_hash(&library)? != old.content_hash {
            return Err(MnError::Admit(
                "runtime-content",
                "current collections library changed without a matching build receipt".into(),
            ));
        }
        old
    } else {
        if !may_build {
            return Err(io(format!(
                "PREPARATION_REQUIRED: missing or stale {profile} runtime: {}",
                library.display()
            )));
        }
        // An unattested output cannot be blessed by cargo's mtime-only fresh
        // check. Remove only this derived, exact output so rustc recreates it.
        if library.is_file() {
            std::fs::remove_file(&library).map_err(io)?;
        }
        let mut cargo = Command::new("cargo");
        cargo
            .current_dir(&runtime)
            .args([
                "build",
                "--profile",
                profile,
                "--locked",
                "--target",
                config::MN_TARGET,
            ])
            .arg("--target-dir")
            .arg(root.join("target"))
            .env_remove("CARGO_TARGET_DIR");
        let out = command(&mut cargo)?;
        cargo_invocations = 1;
        if out.exit_code != Some(0) {
            return Err(io(format!(
                "build failed: {}",
                String::from_utf8_lossy(&out.stderr)
            )));
        }
        let identity = Identity {
            abi: ABI.into(),
            build_key,
            content_hash: file_hash(&library)?,
        };
        std::fs::write(&stamp, serde_json::to_vec(&identity).map_err(io)?).map_err(io)?;
        identity
    };
    let library = if let Some(path) = override_library {
        if file_hash(path)? != identity.content_hash {
            return Err(MnError::Admit(
                "runtime-content",
                "override does not match the source/build-bound collections runtime".into(),
            ));
        }
        path.to_path_buf()
    } else {
        library
    };
    Ok(Prepared {
        identity,
        library,
        cargo_invocations,
    })
}
