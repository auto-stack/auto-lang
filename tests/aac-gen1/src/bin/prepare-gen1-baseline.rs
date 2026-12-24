//! Comparison-only PLAN-1449 entry (not a public mode, not used as fallback).
//!
//! Cold-builds the same-version source and tools with the 1406 original A2R
//! codegen parameters (no explicit optimization level) so the two public
//! modes can be checked against the original baseline. Its manifest declares
//! `mode=baseline-a2r`, which every normal consumer refuses.

use std::path::PathBuf;

use ace_aac_gen1_conformance::{prepare_gen1_baseline_with_options, PrepareCli, PrepareOptions};

fn parse_args() -> Result<PrepareCli, String> {
    let mut args = std::env::args_os().skip(1);
    let mut output: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: prepare-gen1-baseline [--cold] <new-absolute-directory>  (comparison-only 1406 A2R parameters)"
                );
                std::process::exit(0);
            }
            "--cold" => {}
            other if other.starts_with('-') => {
                return Err(format!("unknown prepare-gen1-baseline option `{other}`"));
            }
            _ => {
                if output.is_some() {
                    return Err("expected exactly one new absolute directory".into());
                }
                output = Some(PathBuf::from(arg));
            }
        }
    }
    let output_dir = output.ok_or("pass a new absolute preparation directory")?;
    if !output_dir.is_absolute() {
        return Err("expected a new absolute preparation directory".into());
    }
    Ok(PrepareCli {
        output_dir,
        cache_dir: None,
        cold: true,
        mode: None,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = parse_args()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;
    let runtime = PathBuf::from(
        std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
            .ok_or("set ACE_AAC_COLLECTIONS_LIB to the absolute path of the prepared runtime")?,
    );
    let options = PrepareOptions {
        output_dir: cli.output_dir,
        cache_dir: None,
        cold: true,
        incremental_env: None,
        mode: None,
    };
    let report = prepare_gen1_baseline_with_options(&options, &runtime)?;
    println!(
        "{} {}",
        report.exe.display(),
        report.exe.file_name().unwrap().to_string_lossy()
    );
    Ok(())
}
