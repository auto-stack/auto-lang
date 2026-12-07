//! PLAN-1257 T-02: macOS (Darwin) `sysplat_mac` + `sysplat_mac_proc` assembly,
//! typecheck, A2R/A2PY compile-only verification on Windows host, and
//! Windows/Linux isolation gate.
//!
//! Note: Darwin native runtime execution is platform-excluded on Windows and
//! belongs to a macOS host.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/mac_sysplat_1257/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn mac_1257_target_os_macos_assembles_and_compiles_sysplat_mac() {
    let src = r#"
use std.sysplat_mac.MAC_ERRNO_EAGAIN
use std.sysplat_mac.MAC_EVFILT_READ
use std.sysplat_mac_proc.MAC_SIGCHLD
use std.sysplat_mac_proc.mac_wifexited
use std.path.join
use std.env.get_or

fn main() int {
    let p = join("/tmp", "darwin.txt")
    let _v = get_or("HOME", "/Users/dev")
    var acc = MAC_ERRNO_EAGAIN() + MAC_EVFILT_READ() + MAC_SIGCHLD()
    if (mac_wifexited(0) && p.len() > 0) {
        acc = acc + 1
    }
    return acc
}
"#;
    let mut mac_ctx =
        PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, TargetOs::Macos);
    let mac_inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut mac_ctx,
    )
    .expect("TargetOs::Macos assemble");
    assert!(
        mac_inputs.iter().any(|m| m.id == "sysplat_mac"),
        "TargetOs::Macos must include sysplat_mac"
    );
    assert!(
        mac_inputs.iter().any(|m| m.id == "sysplat_mac_proc"),
        "TargetOs::Macos must include sysplat_mac_proc"
    );

    let prod = compile_assembled_aggregates_inputs(
        &mac_inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &mac_ctx,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "TargetOs::Macos compile failed: {} {} @{:?}",
            ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
        )
    });

    // Emit A2R and A2PY filesets (compile/emit verification on Windows host).
    let a2r_store = scratch("mac_a2r");
    let rust_tgt = PackageA2xTarget::cold_aggregates(
        &a2r_store,
        "mac1257r",
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .expect("TargetOs::Macos A2R emit");
    assert!(rust_tgt.current.files.iter().any(|(p, _)| p.ends_with(".rs")));
    let _ = std::fs::remove_dir_all(&a2r_store);

    let a2py_store = scratch("mac_a2py");
    let py_tgt = PackageA2xTarget::cold_aggregates(
        &a2py_store,
        "mac1257py",
        "app",
        32 << 20,
        PythonTargetProvider,
        &prod,
    )
    .expect("TargetOs::Macos A2PY emit");
    assert!(py_tgt.current.files.iter().any(|(p, _)| p.ends_with(".py")));
    let _ = std::fs::remove_dir_all(&a2py_store);

    // Windows & Linux assemblies must NOT pull sysplat_mac / sysplat_mac_proc
    // when consuming standard sys.* APIs.
    let win_src = "use std.path.join\nfn main() int { return join(\"a\", \"b\").len() }\n";
    for os in [TargetOs::Windows, TargetOs::Linux] {
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, os);
        let inputs = assemble_stdlib_sys_inputs(
            &[("main.at".to_string(), win_src.to_string())],
            "app::main",
            &mut ctx,
        )
        .unwrap();
        assert!(
            inputs.iter().all(|m| m.id != "sysplat_mac" && m.id != "sysplat_mac_proc"),
            "{os:?} must not pull sysplat_mac*"
        );
    }
}
