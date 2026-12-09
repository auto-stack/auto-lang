//! PLAN-987 T-02/T-04/T-08/T-09 permanent retirement gate:
//! verifies legacy `auto-vm` crate/group removal, zero legacy VM/trans/escape
//! reachability in ACE workspace crates, negative-control rejection of synthetic
//! legacy injection, A2C C emission replacement (`S-25`), and relocated `B01.at`
//! AV + Native SDK execution without legacy fallback.

mod common;

use std::path::{Path, PathBuf};

use ace_m2_build::driver::M2Build;
use ace_m2_build::identity::TargetKind;
use common::{b01_inputs, scratch};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check_retirement_invariants(
    cargo_toml: &str,
    test_groups: &str,
    auto_vm_exists: bool,
    ace_sources: &[(&str, &str)],
) -> Result<(), String> {
    if auto_vm_exists {
        return Err("legacy crate directory `crates/auto-vm` still exists".into());
    }
    if cargo_toml.contains("\"crates/auto-vm\"") {
        return Err("root Cargo.toml still lists `crates/auto-vm`".into());
    }
    if test_groups.contains("name = \"auto-vm\"") {
        return Err("scripts/test-groups.toml still registers `auto-vm` group".into());
    }
    let forbidden = [
        "auto_lang_core::vm",
        "auto_lang_core::trans",
        "trans::escape",
        "AutoInterpreter",
        "execution_engine",
        "MUSK_BACKEND=vm",
    ];
    for (rel, body) in ace_sources {
        for marker in forbidden {
            if body.contains(marker) {
                return Err(format!("{rel} references retired legacy marker `{marker}`"));
            }
        }
    }
    Ok(())
}

fn walk_rs(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_rs(&p, base, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            let rel = p
                .strip_prefix(base)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if let Ok(body) = std::fs::read_to_string(&p) {
                out.push((rel, body));
            }
        }
    }
}

#[test]
fn p987_auto_vm_crate_and_group_retired() {
    let root = repo_root();
    let cargo_toml = std::fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
    let test_groups =
        std::fs::read_to_string(root.join("scripts/test-groups.toml")).expect("test-groups.toml");
    let auto_vm_exists = root.join("crates/auto-vm").exists();
    check_retirement_invariants(&cargo_toml, &test_groups, auto_vm_exists, &[])
        .expect("auto-vm crate and test group must be retired");
}

#[test]
fn p987_ace_workspace_zero_legacy_and_escape_reachability() {
    let ace_crates = repo_root().join("crates");
    const ACE_CRATE_DIRS: &[&str] = &[
        "a2x-c", "a2x-core", "a2x-python", "a2x-rust", "a2x-store", "a2x-ts", "a2x-worker",
        "aac-bridge", "abi", "artifacts", "av", "av-core", "ace-session-host", "case-worker",
        "collections-runtime", "comptime", "comptime-contract", "comptime-core", "core",
        "data-runtime", "foreign-contract", "lowering", "m2-build", "native", "sched-runtime",
        "semantics", "semantics-contract", "semantics-store", "source-cte", "source-query",
        "sqlite-provider", "stdlib-native", "syntax-artifacts", "syntax-core", "syntax-grammar",
        "syntax-runtime", "text-runtime", "tls-stream-provider", "trace-runtime",
        "typed-entry-runtime",
    ];
    let mut sources = Vec::new();
    for name in ACE_CRATE_DIRS {
        let src_dir = ace_crates.join(name).join("src");
        if src_dir.is_dir() {
            walk_rs(&src_dir, &ace_crates, &mut sources);
        }
    }
    assert!(!sources.is_empty(), "expected ACE crate sources");
    check_retirement_invariants("", "", false, &sources.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>())
        .expect("ACE workspace crates must have zero legacy/escape references");
}

#[test]
fn p987_negative_control_detects_legacy_injection() {
    let err1 = check_retirement_invariants(
        "members = [\n    \"crates/auto-vm\",\n]",
        "",
        false,
        &[],
    )
    .unwrap_err();
    assert!(err1.contains("auto-vm"), "unexpected: {err1}");

    let err2 = check_retirement_invariants("", "name = \"auto-vm\"", false, &[]).unwrap_err();
    assert!(err2.contains("test-groups.toml"), "unexpected: {err2}");

    let err3 = check_retirement_invariants(
        "",
        "",
        false,
        &[("probe/src/lib.rs", "use crate::trans::escape::EscapeAnalyzer;")],
    )
    .unwrap_err();
    assert!(err3.contains("trans::escape"), "unexpected: {err3}");

    let err4 = check_retirement_invariants(
        "",
        "",
        false,
        &[("probe/src/lib.rs", "let _ = AutoInterpreter::new();")],
    )
    .unwrap_err();
    assert!(err4.contains("AutoInterpreter"), "unexpected: {err4}");
}

#[test]
fn p987_a2c_replaces_legacy_c_stdio_assembly() {
    let tmp = scratch("p987-a2c");
    let mut driver = M2Build::new(&tmp.join("build"));
    let sdk = tmp.join("sdk");
    let recipe = driver
        .build_sdk(&b01_inputs(), &[TargetKind::A2c], &sdk, vec![], "run:p987-a2c")
        .expect("C target SDK pack");
    assert!(recipe.targets.iter().any(|t| t == "a2c"));
    let checks = M2Build::verify_sdk(&sdk).expect("verify C SDK");
    assert!(!checks.is_empty(), "C SDK verify must return checks");
}

#[test]
fn p987_b01_relocated_sdk_zero_legacy_av_and_native() {
    let tmp = scratch("p987-b01");
    let installed = tmp.join("parent").join("installed-sdk");
    std::fs::create_dir_all(installed.parent().unwrap()).expect("parent");
    {
        let mut driver = M2Build::new(&tmp.join("build"));
        driver
            .install_sdk(
                &b01_inputs(),
                &[TargetKind::Av, TargetKind::Native],
                &installed,
                vec![],
                "run:p987-b01",
                None,
            )
            .expect("install B01");
    }
    // Remove build tree to prove zero dev/build-tree dependency at runtime.
    std::fs::remove_dir_all(tmp.join("build")).expect("remove build");

    let checks = M2Build::verify_sdk(&installed).expect("verify installed");
    assert!(!checks.is_empty(), "installed SDK verify must pass");

    let mut runner = M2Build::new(&tmp.join("run-scratch"));
    let av_run = runner
        .run_sdk(&installed, TargetKind::Av, "run:p987-b01")
        .expect("run AV");
    assert_eq!(av_run.exit_code, Some(14), "AV B01 must return 14");

    let nat_run = runner
        .run_sdk(&installed, TargetKind::Native, "run:p987-b01")
        .expect("run Native");
    assert_eq!(nat_run.exit_code, Some(14), "Native B01 must return 14");
}

#[test]
fn p1317_zero_legacy_engine_files_physically_absent() {
    let core_src = repo_root().join("crates/auto-lang-core/src");
    let retired = [
        "vm",
        "vm.rs",
        "trans",
        "trans.rs",
        "interpreter",
        "execution_engine.rs",
        "script_entry.rs",
        "autovm_client.rs",
        "autovm_daemon.rs",
        "autovm_persistent.rs",
        "autovm_repl.rs",
        "runtime.rs",
        "multi_mode.rs",
        "test_runner.rs",
        "legacy_doc_for_trans.rs",
        "entry",
        "entry.rs",
    ];
    for rel in retired {
        assert!(
            !core_src.join(rel).exists(),
            "retired legacy engine path must remain physically absent: {}",
            core_src.join(rel).display()
        );
    }
}
