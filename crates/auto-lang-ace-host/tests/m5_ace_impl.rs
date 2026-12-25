//! PLAN-1460 (M5): RACE-side host integration tests for ACE implementation
//! selection, orthogonality, and default independence (zero AACE visibility).
//!
//! These tests run inside `cargo test -p auto-lang-ace-host` (and the
//! `ace-facade` fixed group) with ZERO external AACE binaries or
//! `AAC1053_GEN1_DIR` prerequisites, proving AC-01: default RACE runs
//! independently without AACE present. Full parent->child RACE vs AACE tests
//! live in `examples/m5-ace-impl.rs`.

use std::time::Instant;

use auto_host_runtime::{
    check_ace_project, packages_capabilities, parse_ace_engine, parse_ace_impl_with_env,
    verify_child_ace_impl, AceCheckOutcome, AceCheckRequest, AceEngineChoice, AceGen1BuildMode,
    AceImplChoice, AceImplExecutionIdentity, AceImplOrigin, AceModuleSpec, AceSpan,
};
use auto_lang_ace_host::{install, ENGINE_ID};

const SHARED_MAIN: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
const SHARED_UTIL_VALID: &str = "pub fn hello() int { return 42 }\n";
const SHARED_UTIL_BAD_BIND: &str = "pub fn hello() int { return nosuch }\n";

#[test]
fn p1460_default_race_check_runs_without_aace_and_records_orthogonal_axes() {
    let started = Instant::now();
    install().expect("install RACE host executor");

    // Omitted `--ace-impl` resolves to default Rust (RACE) without inspecting disk.
    let (sel, rest) =
        parse_ace_impl_with_env(["check", "--engine", "av"], None).expect("default parse");
    assert_eq!(sel.choice, AceImplChoice::Rust);
    assert_eq!(sel.origin, AceImplOrigin::DefaultOmitted);
    assert_eq!(rest, vec!["check", "--engine", "av"]);

    // Engine axis stays orthogonal and backward compatible.
    let engine = parse_ace_engine("av").expect("av engine");
    assert_eq!(engine, AceEngineChoice::AceAV);

    let caps = packages_capabilities();
    let valid_modules = [
        AceModuleSpec {
            package: "ws",
            version: "1.0.0",
            id: "main",
            source: SHARED_MAIN,
        },
        AceModuleSpec {
            package: "ws",
            version: "1.0.0",
            id: "util",
            source: SHARED_UTIL_VALID,
        },
    ];
    let valid_req = AceCheckRequest::new(&valid_modules, "ws::main", &caps);
    let valid_report = check_ace_project(engine, &valid_req);
    assert_eq!(valid_report.engine, ENGINE_ID);
    assert_eq!(valid_report.outcome, AceCheckOutcome::Clean);
    assert!(valid_report
        .declarations
        .iter()
        .any(|d| d.module == "ws::util" && d.name == "hello"));

    // Invalid bind sample locates exact `nosuch` byte span 28..34 in `ws::util`.
    let bad_modules = [
        AceModuleSpec {
            package: "ws",
            version: "1.0.0",
            id: "main",
            source: SHARED_MAIN,
        },
        AceModuleSpec {
            package: "ws",
            version: "1.0.0",
            id: "util",
            source: SHARED_UTIL_BAD_BIND,
        },
    ];
    let bad_req = AceCheckRequest::new(&bad_modules, "ws::main", &caps);
    let bad_report = check_ace_project(engine, &bad_req);
    match bad_report.outcome {
        AceCheckOutcome::Diagnostics(diags) => {
            assert!(
                diags.iter().any(|d| {
                    d.module == "ws::util"
                        && d.stage == "bind"
                        && d.span == Some(AceSpan { start: 28, end: 34 })
                }),
                "expected bind diagnostic at 28..34 in ws::util, got {diags:?}"
            );
        }
        other => panic!("expected diagnostics, got {other:?}"),
    }

    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "exceeded 10s: {:?}",
        started.elapsed()
    );
}

#[test]
fn p1460_child_identity_and_cross_impl_isolation_fail_closed() {
    let started = Instant::now();

    assert_eq!(
        verify_child_ace_impl(None, None, Some(AceImplChoice::Rust))
            .unwrap_err()
            .code,
        "ace.impl/missing-identity"
    );
    assert_eq!(
        verify_child_ace_impl(Some("auto"), Some("auto"), Some(AceImplChoice::Rust))
            .unwrap_err()
            .code,
        "ace.impl/identity-mismatch"
    );
    assert_eq!(
        verify_child_ace_impl(Some("rust"), Some("auto"), Some(AceImplChoice::Rust))
            .unwrap_err()
            .code,
        "ace.impl/conflict"
    );

    let race_id = AceImplExecutionIdentity::new(
        AceImplChoice::Rust,
        AceEngineChoice::AceAV,
        AceGen1BuildMode::None,
        "race-packages-v1",
        "m5-ace-impl:race-child",
        "/path/m5-ace-impl",
        "race-host/0.1.0",
        "race-builtin",
        "auto-source",
        "gen0-race",
        "aarch64-unknown-linux-gnu",
        "aapcs64/linux-gnu",
    );
    let aace_id = AceImplExecutionIdentity::new(
        AceImplChoice::Auto,
        AceEngineChoice::AceAV,
        AceGen1BuildMode::Debug,
        "rules-v1",
        "m4-project-check",
        "/path/m4-project-check",
        "m4-project-check/1",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "aac",
        "gen1-aace",
        "aarch64-unknown-linux-gnu",
        "av-value/1",
    );
    assert_ne!(race_id.isolation_key(), aace_id.isolation_key());
    assert_eq!(
        aace_id
            .verify_compatible(&race_id, "ace.session")
            .unwrap_err()
            .code,
        "ace.session/mismatch-ace_impl"
    );

    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "exceeded 10s: {:?}",
        started.elapsed()
    );
}
