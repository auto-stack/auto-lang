//! PLAN-1430: run an Auto closure as a native program instead of
//! interpreting it on the AV.
//!
//! The M4 tests build small Auto closures (`app::*` modules plus a `main.at`
//! whose `fn main() Str` is the case). On the AV lane the whole closure,
//! including the Auto ACE it exercises, is compiled to AV units and
//! interpreted on every run. Here the same closure is compiled by the Gen0
//! frontend once, lowered by the language-channel A2R and built by rustc
//! into an executable; the executable is cached under the Cargo target
//! directory by the content of its closure, so repeated runs only start a
//! process.
//!
//! The case's `fn main() Str` result is the process output.

use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const CACHE_DIR: &str = "native-closures";

// Native project checkers recurse through the generated grammar on the
// main thread. rustc is invoked directly here, outside Cargo's link flags.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
const DRIVER_LINK_FLAGS: &[&str] = &["-C", "link-arg=/STACK:33554432"];
#[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
const DRIVER_LINK_FLAGS: &[&str] = &[];

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
        std::collections::BTreeMap::new();
    for input in std_inputs {
        by_id.insert(input.id.clone(), input);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            if let Some(rest) = line.trim().strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(input) = by_id.get(&id) {
            collect(&input.source, &mut queue);
        }
    }
    by_id
        .into_values()
        .filter(|input| keep.contains(&input.id))
        .collect()
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target")
                .canonicalize()
                .expect("the workspace target directory")
        })
}

/// A built native program: its cache directory and executable.
pub struct NativeProgram {
    pub dir: PathBuf,
    pub exe: PathBuf,
}

/// Build (or reuse) the native program of `files`.
pub fn native_program(tag: &str, files: &[(String, String)]) -> Result<NativeProgram, String> {
    let toolchain = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .arg("-vV")
        .output()
        .map_err(|err| format!("{tag} rustc identity: {err}"))?;
    let mut identity = blake3::Hasher::new();
    for (name, source) in files {
        identity.update(name.as_bytes());
        identity.update(&[0]);
        identity.update(source.as_bytes());
        identity.update(&[0]);
    }
    identity.update(&toolchain.stdout);
    identity.update(include_str!("../../../Cargo.lock").as_bytes());
    for flag in DRIVER_LINK_FLAGS {
        identity.update(&[0]);
        identity.update(flag.as_bytes());
    }
    let key = identity.finalize().to_hex().to_string();
    let dir = target_dir().join(CACHE_DIR).join(&key);
    let exe = dir.join("case");
    if !exe.is_file() {
        std::fs::create_dir_all(&dir).map_err(|err| format!("{tag} cache dir: {err}"))?;
        // Tests run in parallel and several can ask for the same closure:
        // one process builds it, the others wait for the executable.
        let lock = dir.join("building");
        let waited = Instant::now();
        let entered = loop {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock)
            {
                Ok(_) => break true,
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    if exe.is_file() {
                        break false;
                    }
                    if waited.elapsed() > std::time::Duration::from_secs(600) {
                        return Err(format!(
                            "{tag} cache: another build holds {}",
                            lock.display()
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(err) => return Err(format!("{tag} cache lock: {err}")),
            }
        };
        let built = entered.then(|| build_native(tag, files, &dir)).transpose();
        let _ = std::fs::remove_file(&lock);
        if !exe.is_file() {
            built?;
        }
    }
    Ok(NativeProgram { dir, exe })
}

/// Build (or reuse) the native program of `files` and return its output.
pub fn run_native(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    let program = native_program(tag, files)?;
    run_native_env(&program, tag, &[])
}

/// Start a built program with `env` added to its environment and return
/// its `fn main() Str` result.
pub fn run_native_env(
    program: &NativeProgram,
    tag: &str,
    env: &[(&str, &str)],
) -> Result<String, String> {
    let NativeProgram { dir, exe } = program;
    let mut command = Command::new(exe);
    command.current_dir(dir);
    for (key, value) in env {
        command.env(key, value);
    }
    let run = command
        .output()
        .map_err(|err| format!("{tag} run: {err}"))?;
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) || speech.contains("trap:") {
        return Err(format!(
            "{tag} native exit {:?}: {}",
            run.status.code(),
            speech.trim()
        ));
    }
    // The wrapper prints `value:` followed by the whole result and one
    // final newline of its own; a trap is its own line.
    let at = speech
        .find("value:")
        .ok_or_else(|| format!("{tag} native run: {}", speech.trim()))?;
    let mut result = speech[at + "value:".len()..].to_string();
    if result.ends_with('\n') {
        result.pop();
        if result.ends_with('\r') {
            result.pop();
        }
    }
    Ok(result)
}

/// Compile the closure in `dir` and publish it as `dir/case`.
fn build_native(tag: &str, files: &[(String, String)], dir: &Path) -> Result<(), String> {
    let mut timings = String::new();
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    let mut inputs = retain_reachable_std_inputs(raw_std, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let step = Instant::now();
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        crate::BUDGET,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    timings.push_str(&format!("gen0 {:.1}s", step.elapsed().as_secs_f64()));
    let step = Instant::now();
    let view = ace_a2x_rust::SemanticView::from_checked(&product.compiled.checked)
        .map_err(|reject| format!("{tag} a2r view: {reject:?}"))?;
    let program = ace_a2x_rust::lower_coll::lower_language_program(&view, "main")
        .map_err(|reject| format!("{tag} a2r lower: {reject:?}"))?;
    let config = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let set = ace_a2x_rust::assemble_language_file_set(
        &view,
        &program,
        &product.compiled.input_hash,
        "1430",
        &config,
        "main",
    );
    timings.push_str(&format!(" a2r {:.1}s", step.elapsed().as_secs_f64()));
    let generated = dir.join("generated");
    std::fs::create_dir_all(&generated).map_err(|err| format!("{tag} generated dir: {err}"))?;
    for (path, source) in &set.files {
        std::fs::write(generated.join(path), source)
            .map_err(|err| format!("{tag} write generated: {err}"))?;
    }
    let step = Instant::now();
    let compiler = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(DRIVER_LINK_FLAGS)
        .args([
            "--edition",
            "2021",
            "-C",
            "opt-level=1",
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
            "main.rs",
            "-o",
        ])
        .arg(dir.join("case.part"))
        .current_dir(&generated)
        .output()
        .map_err(|err| format!("{tag} rustc: {err}"))?;
    std::fs::write(dir.join("rustc.log"), &compiler.stderr).map_err(|err| err.to_string())?;
    if !compiler.status.success() {
        return Err(format!(
            "{tag} rustc failed; see {}",
            dir.join("rustc.log").display()
        ));
    }
    timings.push_str(&format!(" rustc {:.1}s", step.elapsed().as_secs_f64()));
    std::fs::rename(dir.join("case.part"), dir.join("case"))
        .map_err(|err| format!("{tag} publish: {err}"))?;
    Ok(())
}
