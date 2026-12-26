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

#[test]
fn p1470_real_ace_host_run_report_and_core_diag_project_to_neutral_envelope() {
    use auto_host_runtime::service_diagnostic::{
        byte_span_to_utf16_range, decode_service_diagnostic, encode_service_diagnostic,
        from_ace_run_report, ByteSpan, PublishIntent, RequestCorrelation, ServiceDiagSource,
        ServiceTerminalKind, Utf16Position,
    };
    use auto_host_runtime::{run_ace, AceRequest};
    use std::sync::atomic::AtomicBool;

    let started = Instant::now();
    install().expect("install RACE host executor");

    // 1. Real AceOutcome::Success
    let ok_req = AceRequest::simple("fn main() int { return 42 }\n");
    let ok_rep = run_ace(AceEngineChoice::AceAV, &ok_req);
    let ok_env = from_ace_run_report(
        "run",
        &ok_rep,
        RequestCorrelation {
            request_id: Some("p1470-ok".into()),
            ..Default::default()
        },
    )
    .expect("project success");
    assert_eq!(ok_env.terminal, ServiceTerminalKind::Success);
    assert_eq!(ok_env.publish_intent, PublishIntent::PublishCleanClear);
    assert_eq!(
        decode_service_diagnostic(&encode_service_diagnostic(&ok_env).unwrap()).unwrap(),
        ok_env
    );

    // 2. Real AceOutcome::Diagnostic from `nosuch`
    let bad_src = "fn main() int { return nosuch }\n";
    let bad_rep = run_ace(AceEngineChoice::AceAV, &AceRequest::simple(bad_src));
    let bad_env = from_ace_run_report(
        "run",
        &bad_rep,
        RequestCorrelation {
            request_id: Some("p1470-bad".into()),
            file_id: Some("main.at".into()),
            ..Default::default()
        },
    )
    .expect("project diagnostic");
    assert_eq!(bad_env.source, ServiceDiagSource::HostRuntime);
    assert_eq!(bad_env.terminal, ServiceTerminalKind::SourceDiagnostic);
    assert_eq!(bad_env.publish_intent, PublishIntent::PublishDiagnostics);
    assert!(!bad_env.diagnostics.is_empty());
    let span = bad_env.diagnostics[0].span.expect("nosuch span");
    assert_eq!(span, ByteSpan { start: 23, end: 29 });
    let u16r = byte_span_to_utf16_range(bad_src, span).unwrap();
    assert_eq!(u16r.start, Utf16Position { line: 0, col: 23 });
    assert_eq!(u16r.end, Utf16Position { line: 0, col: 29 });

    // 3. Real AceOutcome::Denied (unsupported argv) — never downgraded to SourceDiagnostic
    let mut denied_req = AceRequest::simple("fn main() int { return 1 }\n");
    denied_req.args = &["extra"];
    let denied_rep = run_ace(AceEngineChoice::AceAV, &denied_req);
    let denied_env =
        from_ace_run_report("run", &denied_rep, RequestCorrelation::default()).unwrap();
    assert_eq!(
        denied_env.terminal,
        ServiceTerminalKind::AuthorizationDenied
    );
    assert_eq!(denied_env.publish_intent, PublishIntent::RetainLastGood);

    // 4. Real AceOutcome::ResourceDenied via tight recursion/wall budget
    let spin_src = "fn spin(n int) int {\n    if n <= 0 { return 0 }\n    return 1 + spin(n - 1)\n}\nfn main() int { return spin(100000) }\n";
    let mut res_req = AceRequest::simple(spin_src);
    res_req.wall = Some(std::time::Duration::from_nanos(1));
    let res_rep = run_ace(AceEngineChoice::AceAV, &res_req);
    let res_env = from_ace_run_report("run", &res_rep, RequestCorrelation::default()).unwrap();
    assert_eq!(res_env.terminal, ServiceTerminalKind::ResourceDenied);
    assert_eq!(res_env.publish_intent, PublishIntent::RetainLastGood);

    // 5. Real AceOutcome::Cancelled via pre-set CancelFlag on a real loop
    let cancel = AtomicBool::new(true);
    let mut cancel_req = AceRequest::simple(spin_src);
    cancel_req.cancel = Some(&cancel);
    let cancel_rep = run_ace(AceEngineChoice::AceAV, &cancel_req);
    let cancel_env =
        from_ace_run_report("run", &cancel_rep, RequestCorrelation::default()).unwrap();
    assert_eq!(cancel_env.terminal, ServiceTerminalKind::Cancelled);
    assert_eq!(cancel_env.publish_intent, PublishIntent::RetainLastGood);

    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "exceeded 10s: {:?}",
        started.elapsed()
    );
}
