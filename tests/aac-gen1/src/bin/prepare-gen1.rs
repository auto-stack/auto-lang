use std::path::PathBuf;

use ace_aac_gen1_conformance::{
    parse_prepare_cli, prepare_gen1_with_options, PrepareCliAction, PrepareOptions,
};

/// Build/integration preparation lane (PLAN-1053 T-02, PLAN-1447, PLAN-1449):
/// compile the whole AAC subject tree S with the bound Gen0 toolchain and
/// link the Gen1 native compile entry with the pinned collections runtime.
///
/// Usage:
///   prepare-gen1 <new-absolute-directory>
///   prepare-gen1 [--mode debug|release] [--cache-dir <absolute-cache-root>] [--cold] <new-absolute-directory>
///
/// On Spark the default mode when `--mode` is omitted is `debug` (direct AC
/// -> Cranelift, no A2R/rustc generation). `release` currently uses A2R ->
/// rustc/LLVM at the fixed measured optimization level. Unknown modes,
/// duplicated/conflicting arguments and missing tools are refused before any
/// output is published. Windows defaults to the public release (A2R) route
/// and also prepares the boot PE unless ACE_PREPARE_GEN1_COMPILE_ONLY=1.
///
/// Requires ACE_AAC_COLLECTIONS_LIB (absolute path of the prepared
/// ace-collections-runtime library, profile runtime-release recommended;
/// runtime-dev also accepted). Writes the compiler, worker, bridge and their
/// manifests plus preparation.receipt.json into the new output directory.
/// Daily tests consume the result via AAC1053_GEN1_DIR and never rebuild it.
/// On Spark use ACE_PREPARE_GEN1_COMPILE_ONLY=1 and explicit ACE_AAC1053_BRIDGE
/// and ACE_AAC1053_WORKER. Debug additionally needs ACE_LINUX_ELF_LINKER.
fn usage() -> &'static str {
    "usage: prepare-gen1 [--mode debug|release] [--cache-dir <absolute-root>] [--cold] <new-absolute-directory>"
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let action = parse_prepare_cli(std::env::args_os().skip(1))?;
    let cli = match action {
        PrepareCliAction::Help => {
            println!("{}", usage());
            return Ok(());
        }
        PrepareCliAction::Run(cli) => cli,
    };
    let runtime = PathBuf::from(
        std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
            .ok_or("set ACE_AAC_COLLECTIONS_LIB to the absolute path of the prepared runtime")?,
    );
    let incremental_env = std::env::var("ACE_PREPARE_GEN1_RUSTC_INCR")
        .ok()
        .map(PathBuf::from);
    let options = PrepareOptions {
        output_dir: cli.output_dir,
        cache_dir: cli.cache_dir,
        cold: cli.cold,
        incremental_env,
        mode: cli.mode,
    };
    let report = prepare_gen1_with_options(&options, &runtime)?;
    println!(
        "{} {}",
        report.exe.display(),
        report.exe.file_name().unwrap().to_string_lossy()
    );
    Ok(())
}
