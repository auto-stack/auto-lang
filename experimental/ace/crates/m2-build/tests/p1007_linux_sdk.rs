//! PLAN-1007 T-C04: `ace-m2-build` Linux `TargetAxis::host()`, provider build,
//! SDK pack + relocation + `run_sdk` over `libprovider.so`.
#![cfg(all(target_os = "linux", not(target_env = "musl")))]

use ace_m2_build::compat::TargetAxis;
use ace_m2_build::driver::{M2Build, ProjectInputs, RustProjectInputs};
use ace_m2_build::identity::TargetKind;
use std::path::PathBuf;

struct Scope(PathBuf);
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh_scope(tag: &str) -> Scope {
    let dir = std::env::temp_dir().join(format!(
        "p1007-m2-linux-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp scope");
    Scope(dir)
}

#[test]
fn linux_m2_build_packs_relocates_and_runs_rust_provider_sdk() {
    let host = TargetAxis::host();
    assert_eq!(host.os, "linux");
    assert_eq!(host.arch, "x86_64");
    assert_eq!(host.env, "gnu");
    assert_eq!(host.bits, 64);

    let scope = fresh_scope("sdk");
    let dev = scope.0.join("dev");
    let sdk = scope.0.join("sdk");
    let moved = scope.0.join("moved-sdk");

    let provider_src = ace_abi::rust_provider::f0_text_provider_source_for_host();
    let app_src = "use.rs f0_text\nfn main() int {\n    return text_byte_len(\"A中😀\\0\")\n}\n";
    let mut inputs = ProjectInputs::new("linux-f0", "main", "main.at", app_src);
    inputs.caps = vec![
        "ac.source.language.av/v1".into(),
        ace_foreign_contract::manual::SOURCE_CAP.into(),
        ace_foreign_contract::resource::RESOURCE_CAP.into(),
    ];
    inputs.rust_provider = Some(RustProjectInputs {
        source: provider_src,
        cargo_lock: None,
        prepared: None,
    });

    let mut driver = M2Build::new(&dev);
    let outcome = driver
        .build(TargetKind::Av, &inputs)
        .expect("M2Build::build on Linux");
    assert_eq!(
        outcome.run.as_ref().and_then(|r| r.exit_code),
        Some(9),
        "{outcome:?}"
    );
    assert!(
        outcome
            .products
            .iter()
            .any(|(path, _)| path == "providers/rust/libprovider.so"),
        "expected providers/rust/libprovider.so in products"
    );

    let recipe = driver
        .build_sdk(&inputs, &[TargetKind::Av], &sdk, vec![], "grant:p1007")
        .expect("build_sdk on Linux");
    assert_eq!(recipe.consumer_requirements.target, host);
    assert_eq!(recipe.consumer_requirements.abi_domain, "sysv64");
    assert!(
        recipe
            .run_dependencies
            .iter()
            .any(|d| d.detail == "ELF DT_NEEDED of the selected Rust provider"),
        "{:?}",
        recipe.run_dependencies
    );

    std::fs::remove_dir_all(&dev).expect("delete dev cache before relocated SDK run");
    std::fs::rename(&sdk, &moved).expect("relocate SDK");
    let mut relocated = M2Build::new(&scope.0.join("consumer"));
    let obs = relocated
        .run_sdk(&moved, TargetKind::Av, "grant:p1007")
        .expect("relocated run_sdk on Linux");
    assert_eq!(obs.exit_code, Some(9));
}
