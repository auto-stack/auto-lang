use std::path::PathBuf;

use ace_aac_gen1_conformance::{prepare_gen1_with_options, PrepareOptions};

/// Build/integration preparation lane (PLAN-1053 T-02, PLAN-1447):
/// compile the whole AAC subject tree S with the bound Gen0 toolchain and
/// link the Gen1 native compile entry with the pinned collections runtime.
///
/// Usage:
///   prepare-gen1 <new-absolute-directory>
///   prepare-gen1 --cache-dir <absolute-cache-root> [--cold] <new-absolute-directory>
///
/// The original single-directory form is unchanged (no cache; optional
/// ACE_PREPARE_GEN1_RUSTC_INCR). With `--cache-dir`, the cache root owns the
/// final-compiler entries, isolated rustc incremental directories and locks;
/// `--cold` ignores any cached entry and disables the shared incremental
/// directory for that round. An explicit cache root and the legacy
/// ACE_PREPARE_GEN1_RUSTC_INCR are both accepted only when they resolve to
/// the same cache-owned incremental root; a conflict is refused.
///
/// Requires ACE_AAC_COLLECTIONS_LIB (absolute path of the prepared
/// ace-collections-runtime library, profile runtime-release recommended;
/// runtime-dev also accepted). Writes the compiler, worker, bridge and their
/// manifests plus preparation.receipt.json into the new output directory.
/// Daily tests consume the result via AAC1053_GEN1_DIR and never rebuild it.
/// On Spark use ACE_PREPARE_GEN1_COMPILE_ONLY=1 and explicit ACE_AAC1053_BRIDGE
/// and ACE_AAC1053_WORKER. The compile entry is an ARM64 ELF, not the PE boot.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).peekable();
    let mut cache_dir: Option<PathBuf> = None;
    let mut cold = false;
    let mut output: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            "--cache-dir" => {
                if cache_dir.is_some() {
                    return Err("--cache-dir may only be given once".into());
                }
                let value = args.next().ok_or("--cache-dir requires an absolute path")?;
                let path = PathBuf::from(value);
                if !path.is_absolute() {
                    return Err("--cache-dir requires an absolute path".into());
                }
                cache_dir = Some(path);
            }
            "--cold" => {
                if cold {
                    return Err("--cold may only be given once".into());
                }
                cold = true;
            }
            "-h" | "--help" => {
                println!(
                    "usage: prepare-gen1 [--cache-dir <absolute-root>] [--cold] <new-absolute-directory>"
                );
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown prepare-gen1 option `{other}`").into());
            }
            _ => {
                if output.is_some() {
                    return Err("expected exactly one new absolute preparation directory".into());
                }
                output = Some(PathBuf::from(arg));
            }
        }
    }
    let root = output.ok_or("pass a new absolute preparation directory")?;
    if !root.is_absolute() {
        return Err("expected a new absolute preparation directory".into());
    }
    let runtime = PathBuf::from(
        std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
            .ok_or("set ACE_AAC_COLLECTIONS_LIB to the absolute path of the prepared runtime")?,
    );
    let incremental_env = std::env::var("ACE_PREPARE_GEN1_RUSTC_INCR")
        .ok()
        .map(PathBuf::from);
    let options = PrepareOptions {
        output_dir: root,
        cache_dir,
        cold,
        incremental_env,
    };
    let report = prepare_gen1_with_options(&options, &runtime)?;
    println!(
        "{} {}",
        report.exe.display(),
        report.exe.file_name().unwrap().to_string_lossy()
    );
    Ok(())
}
