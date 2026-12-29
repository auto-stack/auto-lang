//! PLAN-1531. Keep the published cargo run entry points and the direct
//! invocation used by M8. Only explicit Cargo preparation can build a
//! companion. An installed launcher always requires its prepared sibling.

use std::env;
use std::path::Path;
use std::process::Command;

pub fn launch(example: &str) {
    let hirs_only = env::args_os().skip(1).any(|arg| arg == "--hirs-only");
    assert!(
        cfg!(target_os = "linux") || hirs_only,
        "use --hirs-only OUT_DIR on this host"
    );
    let launcher = env::current_exe().expect("locate AA2R preparation launcher");
    let companion = launcher.with_file_name(format!("{example}{}", env::consts::EXE_SUFFIX));
    let mut prepare = Command::new(&companion);
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    if env::var_os("CARGO").is_some()
        && env::var_os("CARGO_MANIFEST_DIR").as_deref() == Some(manifest.as_os_str())
        && env::var("CARGO_PKG_NAME").as_deref() == Ok(env!("CARGO_PKG_NAME"))
    {
        // Preserve --target-dir and the profile of the outer cargo run.
        let profile = launcher
            .ancestors()
            .nth(2)
            .expect("Cargo profile directory");
        let name = profile
            .file_name()
            .and_then(|n| n.to_str())
            .expect("profile");
        let target = profile.parent().expect("Cargo target directory");
        let build = |options: &[&str]| {
            let status = Command::new(env::var_os("CARGO").expect("explicit Cargo preparation"))
                .args(["build", "--offline", "--locked", "--manifest-path"])
                .arg(manifest.join("../av/Cargo.toml"))
                .arg("--target-dir")
                .arg(target)
                .args(options)
                .status()
                .expect("build M7 AA2R preparation tool or runtime");
            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
        };
        build(&[
            "--profile",
            if name == "debug" { "dev" } else { name },
            "-p",
            "ace-av",
            "--example",
            example,
        ]);
        if cfg!(target_os = "linux") && !hirs_only && env::var_os("ACE_AAC_COLLECTIONS_LIB").is_none() {
            build(&[
                "--profile",
                "runtime-dev",
                "--target",
                "aarch64-unknown-linux-gnu",
                "-p",
                "ace-collections-runtime",
            ]);
            prepare.env(
                "ACE_AAC_COLLECTIONS_LIB",
                target.join("aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"),
            );
        }
    }
    assert!(
        companion.is_file(),
        "missing prepared {}. Run cargo build --offline --locked -p ace-av --example {example} in the same target directory",
        companion.display()
    );
    let status = prepare
        .args(env::args_os().skip(1))
        .status()
        .unwrap_or_else(|e| panic!("launch {}: {e}", companion.display()));
    std::process::exit(status.code().unwrap_or(1));
}
