//! PLAN-1476 (M6 B3): End-to-end integration tests for production in-process
//! Rust <-> Auto dispatch, non-scalar owned `Str` globals, scoped borrow views,
//! detached copies, ownership transfer, PLAN-1338 negative controls, graceful
//! shutdown, and W4 30-round accounting.
//!
//! Zero external processes are spawned during linking or dispatch, and zero
//! implicit `cargo`/`rustc`/`cc` invocations occur in these tests.

use std::time::Instant;

use auto_host_runtime::ace_impl::AceImplChoice;
use auto_host_runtime::inprocess_contract::{
    blake3_hex, ArtifactPayloadKind, BorrowViewToken, DispatchBudget, InProcessError,
    InProcessErrorStage, InitSpec, ResultOwnershipMode, ResultTransferPolicy, ServiceArg,
    ServiceValue, ServiceValueType,
};
use auto_host_runtime::service_authority::{
    HostAuthorityRegistry, PermitGrantRequest, PermitOperation, PermitScope, PermitVerifyTarget,
    ServiceExecPermit,
};
use auto_host_runtime::service_session::HostConnectionAnchor;
use auto_lang_ace_host::inprocess_service::{
    compile_checked_auto_module_artifact, AdmittedServiceUnit, InProcessServiceHost,
};

const PANEL_SERVICE_SRC: &str = r#"var count int = 0
var d int = 0
var last int = 0

pub fn add(delta int) int {
    count = count + delta
    last = delta
    return count
}

pub fn select_day(day str, v int) int {
    d = v
    return d
}

pub fn main() int {
    return count
}
"#;

const OWNED_STR_SERVICE_SRC: &str = r#"var label Str = "".clone()
var updates int = 0

pub fn set_label(next str) Str {
    label = next.clone()
    updates = updates + 1
    return label.clone()
}

pub fn get_label() Str {
    return label.clone()
}

pub fn label_updates() int {
    return updates
}

pub fn main() int {
    return updates
}
"#;

fn mint_permit(
    registry: &HostAuthorityRegistry,
    anchor: &HostConnectionAnchor,
    operation: PermitOperation,
    instance_id: &str,
    unit: &AdmittedServiceUnit,
) -> (ServiceExecPermit, PermitVerifyTarget) {
    let scope = PermitScope {
        holder: "plan1476-host".to_string(),
        operation,
        impl_choice: AceImplChoice::Auto,
        connection_gen: anchor.connection_gen(),
        session_id: format!("inproc:{}", anchor.connection_gen()),
        open_gen: 1,
        instance_id: instance_id.to_string(),
        source_snapshot_hash: unit.source_snapshot_hash().to_string(),
        published_result_gen: unit.generation(),
        candidate_artifact_digest: None,
    };
    let target = PermitVerifyTarget::from_scope(&scope);
    let permit = registry
        .grant(PermitGrantRequest::new(scope).with_connection_invalidation(anchor.signal()))
        .expect("grant permit");
    (permit, target)
}

#[test]
fn p1476_v01_dual_instance_isolation_and_zero_external_spawns() {
    let started = Instant::now();
    let (artifact, expectation) = compile_checked_auto_module_artifact(
        "app",
        "panel_svc",
        PANEL_SERVICE_SRC,
        "main",
        &["add", "select_day"],
        "checked-auto-module-v1",
        "req-v01-panel-1",
        1,
    )
    .expect("compile checked panel module");

    let host = InProcessServiceHost::new();
    let unit = host
        .admit_artifact(&artifact, &expectation)
        .expect("admit panel unit");
    let ticket_a = host.instantiate("panel-a", &unit).expect("instantiate A");
    let ticket_b = host.instantiate("panel-b", &unit).expect("instantiate B");

    let registry = HostAuthorityRegistry::new();
    let inv = HostConnectionAnchor::new(1);
    let (permit_a, target_a) = mint_permit(
        &registry,
        &inv,
        PermitOperation::AgeDispatch,
        "panel-a",
        &unit,
    );
    let budget = DispatchBudget::default();

    // Instance A: Add(7) -> count=7, d=0, last=7
    let idx_of = |name: &str| {
        unit.globals()
            .iter()
            .find(|g| g.name == name)
            .expect("global slot")
            .index
    };
    let count_idx = idx_of("count");
    let d_idx = idx_of("d");
    let last_idx = idx_of("last");
    let tuple = |vals: &[ServiceValue]| {
        vec![
            vals[count_idx].as_i32().unwrap(),
            vals[d_idx].as_i32().unwrap(),
            vals[last_idx].as_i32().unwrap(),
        ]
    };

    let out1 = host
        .dispatch(
            &registry,
            &permit_a,
            &target_a,
            &ticket_a,
            "add",
            &[ServiceArg::I32(7)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .expect("Add(7) on A");
    assert_eq!(out1.value.as_i32(), Some(7));
    assert_eq!(tuple(&out1.globals_snapshot), vec![7, 0, 7]);
    assert!(out1.av_execution_seq > 0);

    // Instance A: Add(5) -> count=12, d=0, last=5
    let out2 = host
        .dispatch(
            &registry,
            &permit_a,
            &target_a,
            &ticket_a,
            "add",
            &[ServiceArg::I32(5)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .expect("Add(5) on A");
    assert_eq!(out2.value.as_i32(), Some(12));
    assert_eq!(tuple(&out2.globals_snapshot), vec![12, 0, 5]);
    assert!(out2.av_execution_seq > out1.av_execution_seq);

    // Instance B stays completely isolated at [0, 0, 0] with 0 dispatches.
    assert_eq!(
        tuple(&host.read_globals(&ticket_b).expect("read B")),
        vec![0, 0, 0]
    );
    assert_eq!(host.instance_dispatch_count("panel-a"), 2);
    assert_eq!(host.instance_dispatch_count("panel-b"), 0);

    let m = host.metrics();
    assert_eq!(m.inprocess_dispatches, 2);
    assert_eq!(m.external_process_spawns, 0);
    assert_eq!(m.live_instances, 2);
    assert_eq!(m.active_call_leases, 0);
    assert_eq!(m.last_av_execution_seq, out2.av_execution_seq);

    host.shutdown().expect("shutdown");
    assert_eq!(host.metrics().live_instances, 0);
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn p1476_v01_pre_dispatch_rejects_check_only_wrong_abc_owner_type_gen_and_permit() {
    let started = Instant::now();
    let (artifact, expectation) = compile_checked_auto_module_artifact(
        "app",
        "panel_svc",
        PANEL_SERVICE_SRC,
        "main",
        &["add", "select_day"],
        "checked-auto-module-v1",
        "req-v01-neg-1",
        1,
    )
    .expect("compile checked panel module");

    let host = InProcessServiceHost::new();

    // 1. Check-only component without execution payload MUST NOT be instantiated.
    let mut check_only = artifact.clone();
    check_only.payload = ArtifactPayloadKind::CheckOnlyDiagnostics { diag_count: 1 };
    let err = host.admit_artifact(&check_only, &expectation).unwrap_err();
    assert_eq!(err.stage, InProcessErrorStage::Admission);
    assert_eq!(err.code, "inprocess.check-only-no-payload");

    // 2. Wrong publisher digest.
    let mut bad_pub = artifact.clone();
    bad_pub.publisher.compiler_digest = "0".repeat(64);
    assert_eq!(
        host.admit_artifact(&bad_pub, &expectation)
            .unwrap_err()
            .code,
        "inprocess.publisher-mismatch"
    );

    // 3. Wrong source snapshot, wrong config, wrong request, wrong generation.
    let mut bad_src = artifact.clone();
    bad_src.source_snapshot_hash = "f".repeat(64);
    assert_eq!(
        host.admit_artifact(&bad_src, &expectation)
            .unwrap_err()
            .code,
        "inprocess.source-mismatch"
    );

    let mut bad_cfg = artifact.clone();
    bad_cfg.config_id = "wrong-config".into();
    assert_eq!(
        host.admit_artifact(&bad_cfg, &expectation)
            .unwrap_err()
            .code,
        "inprocess.config-mismatch"
    );

    let mut bad_req = artifact.clone();
    bad_req.request_id = "wrong-request".into();
    assert_eq!(
        host.admit_artifact(&bad_req, &expectation)
            .unwrap_err()
            .code,
        "inprocess.request-mismatch"
    );

    let mut bad_gen = artifact.clone();
    bad_gen.generation = 2;
    assert_eq!(
        host.admit_artifact(&bad_gen, &expectation)
            .unwrap_err()
            .code,
        "inprocess.generation-mismatch"
    );

    // 4. Wrong ABC digest and corrupted ABC bytes.
    let mut bad_abc_digest = artifact.clone();
    if let ArtifactPayloadKind::ExecutableAbc { abc_blake3, .. } = &mut bad_abc_digest.payload {
        *abc_blake3 = "1".repeat(64);
    }
    assert_eq!(
        host.admit_artifact(&bad_abc_digest, &expectation)
            .unwrap_err()
            .code,
        "inprocess.abc-digest-mismatch"
    );

    let mut corrupt_abc = artifact.clone();
    let corrupt_bytes = b"not-valid-abc".to_vec();
    let corrupt_hash = blake3_hex(&corrupt_bytes);
    corrupt_abc.payload = ArtifactPayloadKind::ExecutableAbc {
        abc_bytes: corrupt_bytes,
        abc_blake3: corrupt_hash.clone(),
    };
    let mut corrupt_exp = expectation.clone();
    corrupt_exp.expected_abc_blake3 = Some(corrupt_hash);
    assert_eq!(
        host.admit_artifact(&corrupt_abc, &corrupt_exp)
            .unwrap_err()
            .code,
        "inprocess.abc-decode-failed"
    );

    // 5. Wrong module owner rejected before dispatch.
    let mut bad_owner = artifact.clone();
    bad_owner.module_owner = "evil::mod".into();
    assert_eq!(
        host.admit_artifact(&bad_owner, &expectation)
            .unwrap_err()
            .code,
        "inprocess.owner-mismatch"
    );

    // 6. Export signature mismatch, duplicate export, missing required export.
    let mut bad_sig = artifact.clone();
    bad_sig.exports[0].params = vec![ServiceValueType::Bool];
    let mut bad_sig_exp = expectation.clone();
    bad_sig_exp.required_exports[0].params = vec![ServiceValueType::Bool];
    assert_eq!(
        host.admit_artifact(&bad_sig, &bad_sig_exp)
            .unwrap_err()
            .code,
        "inprocess.export-sig-mismatch"
    );

    let mut dup_exp = artifact.clone();
    let first = dup_exp.exports[0].clone();
    dup_exp.exports.push(first);
    assert_eq!(
        host.admit_artifact(&dup_exp, &expectation)
            .unwrap_err()
            .code,
        "inprocess.export-duplicate"
    );

    let mut missing_exp = artifact.clone();
    missing_exp.exports.pop();
    assert_eq!(
        host.admit_artifact(&missing_exp, &expectation)
            .unwrap_err()
            .code,
        "inprocess.export-missing"
    );

    // 7. Global duplicate, out-of-bounds index, wrong type, immutable write.
    let mut dup_global = artifact.clone();
    let g0 = dup_global.globals[0].clone();
    dup_global.globals.push(g0);
    assert_eq!(
        host.admit_artifact(&dup_global, &expectation)
            .unwrap_err()
            .code,
        "inprocess.global-duplicate"
    );

    let mut oob_global = artifact.clone();
    oob_global.globals[2].index = 99;
    assert_eq!(
        host.admit_artifact(&oob_global, &expectation)
            .unwrap_err()
            .code,
        "inprocess.global-oob"
    );

    let mut wrong_global_ty = artifact.clone();
    wrong_global_ty.globals[0].ty = ServiceValueType::Bool;
    let mut wrong_global_exp = expectation.clone();
    wrong_global_exp.required_globals[0].ty = ServiceValueType::Bool;
    let ty_err = host
        .admit_artifact(&wrong_global_ty, &wrong_global_exp)
        .unwrap_err();
    assert!(
        ty_err.code == "inprocess.global-type-missing"
            || ty_err.code == "inprocess.unit-verify-failed"
            || ty_err.code == "inprocess.link-failed",
        "unexpected error: {ty_err}"
    );

    let mut immut_global = artifact.clone();
    immut_global.globals[0].mutable = false;
    let mut immut_exp = expectation.clone();
    immut_exp.required_globals[0].mutable = false;
    assert_eq!(
        host.admit_artifact(&immut_global, &immut_exp)
            .unwrap_err()
            .code,
        "inprocess.global-immutable-write"
    );

    // 8. Missing init, duplicate init, out-of-bounds init index.
    let mut no_init = artifact.clone();
    no_init.inits.clear();
    assert_eq!(
        host.admit_artifact(&no_init, &expectation)
            .unwrap_err()
            .code,
        "inprocess.init-missing"
    );

    let mut dup_init = artifact.clone();
    let i0 = dup_init.inits[0].clone();
    dup_init.inits.push(i0);
    assert_eq!(
        host.admit_artifact(&dup_init, &expectation)
            .unwrap_err()
            .code,
        "inprocess.init-duplicate"
    );

    let mut oob_init = artifact.clone();
    oob_init.inits = vec![InitSpec::FuncIndex(999)];
    assert_eq!(
        host.admit_artifact(&oob_init, &expectation)
            .unwrap_err()
            .code,
        "inprocess.init-oob"
    );

    // 9. Valid admission -> pre-dispatch rejection on wrong arg type, wrong
    //    permit, foreign registry, revoked permit, invalidated connection.
    let unit = host
        .admit_artifact(&artifact, &expectation)
        .expect("admit valid");
    let ticket = host.instantiate("inst-neg", &unit).expect("instantiate");
    let registry = HostAuthorityRegistry::new();
    let other_registry = HostAuthorityRegistry::new();
    let inv = HostConnectionAnchor::new(7);
    let (permit, target) = mint_permit(
        &registry,
        &inv,
        PermitOperation::AgeDispatch,
        "inst-neg",
        &unit,
    );
    let (foreign_permit, _) = mint_permit(
        &other_registry,
        &inv,
        PermitOperation::AgeDispatch,
        "inst-neg",
        &unit,
    );
    let budget = DispatchBudget::default();

    // Wrong arg type before dispatch.
    assert_eq!(
        host.dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "add",
            &[ServiceArg::Bool(true)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "inprocess.arg-type-mismatch"
    );

    // Foreign registry permit rejected.
    assert_eq!(
        host.dispatch(
            &registry,
            &foreign_permit,
            &target,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "authority.foreign-registry"
    );

    // Wrong generation target rejected.
    let bad_gen_target = target.clone().with_published_result_gen(99);
    assert_eq!(
        host.dispatch(
            &registry,
            &permit,
            &bad_gen_target,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "authority.published-gen-mismatch"
    );

    // Wrong operation target rejected.
    let bad_op_target = target
        .clone()
        .with_operation(PermitOperation::CompileTimeEval);
    assert_eq!(
        host.dispatch(
            &registry,
            &permit,
            &bad_op_target,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "authority.operation-mismatch"
    );

    // Real matching `CompileTimeEval` permit + target MUST ALSO be rejected
    // BEFORE `registry.consume` (PLAN-1478 phase isolation: CT permit cannot
    // authorize runtime in-process dispatch; 0 permit consumption, 0 dispatch).
    let (ct_permit, ct_target) = mint_permit(
        &registry,
        &inv,
        PermitOperation::CompileTimeEval,
        "inst-neg",
        &unit,
    );
    let ct_err = host
        .dispatch(
            &registry,
            &ct_permit,
            &ct_target,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err();
    assert_eq!(ct_err.stage, InProcessErrorStage::PreDispatch);
    assert_eq!(ct_err.code, "authority.operation-mismatch");
    assert_eq!(registry.stats().consumed_ok, 0);

    // Revoked permit rejected.
    assert!(registry.revoke(permit.permit_id(), "pre-dispatch-revoke"));
    assert_eq!(
        host.dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "authority.revoked"
    );

    // Invalidated PLAN-1475 connection rejected.
    let (permit2, target2) = mint_permit(
        &registry,
        &inv,
        PermitOperation::AgeDispatch,
        "inst-neg",
        &unit,
    );
    inv.invalidate("session-disconnected");
    assert_eq!(
        host.dispatch(
            &registry,
            &permit2,
            &target2,
            &ticket,
            "add",
            &[ServiceArg::I32(1)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .unwrap_err()
        .code,
        "authority.connection-invalidated"
    );

    // Zero dispatches actually ran and zero permits were consumed!
    let m = host.metrics();
    assert_eq!(m.inprocess_dispatches, 0);
    assert_eq!(m.external_process_spawns, 0);
    assert_eq!(m.rejected_pre_dispatch, 7);
    assert_eq!(registry.stats().consumed_ok, 0);
    assert_eq!(
        host.read_globals(&ticket).unwrap(),
        vec![
            ServiceValue::I32(0),
            ServiceValue::I32(0),
            ServiceValue::I32(0)
        ]
    );

    host.shutdown().expect("shutdown");
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn p1476_v02_owned_str_global_borrow_copy_transfer_and_exact_drops() {
    let started = Instant::now();
    let (artifact_g1, expectation_g1) = compile_checked_auto_module_artifact(
        "app",
        "str_svc",
        OWNED_STR_SERVICE_SRC,
        "main",
        &["set_label", "get_label", "label_updates"],
        "checked-auto-module-v1",
        "req-v02-g1",
        1,
    )
    .expect("compile checked owned-Str module g1");
    let (artifact_g2, expectation_g2) = compile_checked_auto_module_artifact(
        "app",
        "str_svc",
        OWNED_STR_SERVICE_SRC,
        "main",
        &["set_label", "get_label", "label_updates"],
        "checked-auto-module-v1",
        "req-v02-g2",
        2,
    )
    .expect("compile checked owned-Str module g2");

    // Verify expected global table includes owned Str `label` and `updates`.
    assert!(artifact_g1
        .globals
        .iter()
        .any(|g| { g.name == "label" && g.ty == ServiceValueType::Str && g.mutable }));

    let host = InProcessServiceHost::new();
    let unit_g1 = host
        .admit_artifact(&artifact_g1, &expectation_g1)
        .expect("admit g1");
    let unit_g2 = host
        .admit_artifact(&artifact_g2, &expectation_g2)
        .expect("admit g2");
    let ticket_g1 = host.instantiate("svc-str", &unit_g1).expect("inst g1");

    let registry = HostAuthorityRegistry::new();
    let inv = HostConnectionAnchor::new(2);
    let (permit_g1, target_g1) = mint_permit(
        &registry,
        &inv,
        PermitOperation::ComponentExecute,
        "svc-str",
        &unit_g1,
    );
    let budget = DispatchBudget::default();

    // Independent Rust reference values: "" -> "A中😀\0" (9 bytes) -> "overwritten" (11 bytes)
    let ref_empty = String::new();
    let ref_nul = String::from("A中😀\0");
    assert_eq!(ref_nul.len(), 9);
    assert_eq!(
        ref_nul.as_bytes(),
        &[0x41, 0xE4, 0xB8, 0xAD, 0xF0, 0x9F, 0x98, 0x80, 0x00]
    );
    let ref_overwrite = String::from("overwritten");

    // 0. Uninitialized Str global read_globals returns typed Str("") and empty
    //    instance_id on replace_instance is rejected cleanly.
    let pre_init_globals = host.read_globals(&ticket_g1).expect("pre-init read");
    assert_eq!(pre_init_globals[0].as_str(), Some(""));
    assert_eq!(
        host.replace_instance("   ", &unit_g1).unwrap_err().code,
        "inprocess.missing-field"
    );

    // 1. Trigger init and verify initial empty string "" (0 bytes).
    let init_out = host
        .dispatch(
            &registry,
            &permit_g1,
            &target_g1,
            &ticket_g1,
            "label_updates",
            &[],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .expect("initial read");
    assert_eq!(init_out.value.as_i32(), Some(0));
    assert_eq!(
        init_out.globals_snapshot[0].as_str(),
        Some(ref_empty.as_str())
    );

    // 2. Pass owned source String "A中😀\0", capture zero-copy BorrowView inside
    //    hook, transfer ownership out, then DROP the source String immediately!
    let mut source_input = ref_nul.clone();
    let mut hook_observed_bytes = Vec::new();
    let mut hook_observed_addr = 0usize;
    let out_transfer = host
        .dispatch_with_hook(
            &registry,
            &permit_g1,
            &target_g1,
            &ticket_g1,
            "set_label",
            &[ServiceArg::str_view(&source_input)],
            ResultTransferPolicy::TransferOwned,
            &budget,
            |h, maybe_view| {
                let view = maybe_view.expect("Str export provides ScopedStrView");
                hook_observed_bytes = view.as_bytes().to_vec();
                hook_observed_addr = view.byte_addr();
                assert_eq!(view.byte_len(), 9);
                assert_eq!(h.metrics().active_views, 1);
                // Live token read succeeds inside borrow scope.
                assert_eq!(h.read_view_byte(&view.token(), 0)?, b'A');
                assert_eq!(h.read_view_byte(&view.token(), 8)?, 0u8);
                Ok(())
            },
        )
        .expect("set_label transfer");
    // Drop & overwrite source buffer immediately — service global and returned
    // owned handle MUST remain intact!
    source_input.clear();
    drop(source_input);

    assert_eq!(hook_observed_bytes, ref_nul.as_bytes());
    let expired_call_token = out_transfer
        .borrowed_view_token
        .clone()
        .expect("call view token");
    // Borrow view is immediately invalidated after call scope exits!
    assert_eq!(host.metrics().active_views, 0);
    assert_eq!(
        host.read_view_byte(&expired_call_token, 0)
            .unwrap_err()
            .code,
        "inprocess.view-expired"
    );

    let transferred_handle = out_transfer
        .value
        .into_str_handle()
        .expect("transferred OwnedServiceStr");
    assert_eq!(
        transferred_handle.ownership_mode(),
        ResultOwnershipMode::TransferredOwned
    );
    assert_eq!(transferred_handle.as_str().unwrap(), ref_nul);
    assert_eq!(transferred_handle.byte_len(), 9);
    // Zero-copy transfer keeps the EXACT AV StrHandle buffer address!
    assert_eq!(transferred_handle.byte_addr(), hook_observed_addr);
    assert_eq!(host.metrics().total_transfers, 1);
    assert_eq!(host.metrics().total_drops, 0);
    assert_eq!(host.metrics().live_owned_bytes, 9);

    // 3. Detached copy via CopyDetached policy: DIFFERENT buffer address!
    let out_copy = host
        .dispatch(
            &registry,
            &permit_g1,
            &target_g1,
            &ticket_g1,
            "get_label",
            &[],
            ResultTransferPolicy::CopyDetached,
            &budget,
        )
        .expect("get_label copy");
    let copied_handle = out_copy
        .value
        .into_str_handle()
        .expect("copied OwnedServiceStr");
    assert_eq!(
        copied_handle.ownership_mode(),
        ResultOwnershipMode::CopiedDetached
    );
    assert_eq!(copied_handle.as_str().unwrap(), ref_nul);
    assert_eq!(copied_handle.byte_len(), 9);
    assert_ne!(
        copied_handle.byte_addr(),
        out_copy.borrowed_view_addr.expect("av source addr")
    );
    assert_ne!(copied_handle.byte_addr(), transferred_handle.byte_addr());
    assert_eq!(host.metrics().total_copies, 1);
    assert_eq!(host.metrics().live_owned_bytes, 18);

    // 4. Scoped read-only borrow directly from the live global cell: zero drops,
    //    expired immediately upon closure exit.
    let drops_before_borrow = host.metrics().total_drops;
    let ((borrowed_len, borrowed_addr), global_borrow_token) = host
        .read_global_borrow(&ticket_g1, "label", |v| {
            assert_eq!(v.as_str().unwrap(), ref_nul);
            (v.byte_len(), v.byte_addr())
        })
        .expect("read_global_borrow");
    assert_eq!(borrowed_len, 9);
    assert!(borrowed_addr != 0);
    assert_eq!(host.metrics().active_views, 0);
    assert_eq!(host.metrics().total_drops, drops_before_borrow);
    assert_eq!(
        host.read_view_byte(&global_borrow_token, 0)
            .unwrap_err()
            .code,
        "inprocess.view-expired"
    );

    // 5. Overwrite global in place ("A中😀\0" -> "overwritten"):
    //    existing transferred & copied handles remain completely unpolluted!
    let out_overwrite = host
        .dispatch(
            &registry,
            &permit_g1,
            &target_g1,
            &ticket_g1,
            "set_label",
            &[ServiceArg::str_view(&ref_overwrite)],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .expect("overwrite label");
    assert_eq!(out_overwrite.value.value_type(), ServiceValueType::Unit);
    assert_eq!(
        out_overwrite.globals_snapshot[0].as_str(),
        Some(ref_overwrite.as_str())
    );
    assert_eq!(out_overwrite.globals_snapshot[1].as_i32(), Some(2));
    assert_eq!(transferred_handle.as_str().unwrap(), ref_nul);
    assert_eq!(copied_handle.as_str().unwrap(), ref_nul);

    // 6. Transfer global handle before replacing the instance (gen1 -> gen2).
    let old_global_handle = host
        .read_global_transferred(&ticket_g1, "label", 64)
        .expect("transfer global before swap");
    assert_eq!(old_global_handle.as_str().unwrap(), ref_overwrite);
    assert_eq!(host.metrics().total_transfers, 2);
    assert_eq!(host.metrics().live_owned_bytes, 9 + 9 + 11);

    let ticket_g2 = host
        .replace_instance("svc-str", &unit_g2)
        .expect("replace instance");
    // Old ticket MUST be rejected immediately after instance swap!
    assert_eq!(
        host.read_globals(&ticket_g1).unwrap_err().code,
        "inprocess.stale-ticket"
    );

    // New instance gen2 starts cleanly at "" and updates independently.
    let (permit_g2, target_g2) = mint_permit(
        &registry,
        &inv,
        PermitOperation::ComponentExecute,
        "svc-str",
        &unit_g2,
    );
    let out_g2 = host
        .dispatch(
            &registry,
            &permit_g2,
            &target_g2,
            &ticket_g2,
            "set_label",
            &[ServiceArg::str_view("gen2-fresh")],
            ResultTransferPolicy::BorrowOnly,
            &budget,
        )
        .expect("gen2 dispatch");
    assert_eq!(out_g2.globals_snapshot[0].as_str(), Some("gen2-fresh"));
    assert_eq!(out_g2.globals_snapshot[1].as_i32(), Some(1));

    // Old owned handles survive instance replacement AND host shutdown!
    host.shutdown().expect("graceful shutdown");
    assert_eq!(host.metrics().live_instances, 0);
    assert_eq!(transferred_handle.as_str().unwrap(), ref_nul);
    assert_eq!(copied_handle.as_str().unwrap(), ref_nul);
    assert_eq!(old_global_handle.as_str().unwrap(), ref_overwrite);
    // Real AV StrArena still has live buffers pinned by the two transferred handles!
    assert_eq!(host.live_av_arena_buffers(), 2);

    // Drop handles one by one and verify exact 1x drop accounting & real arena frees.
    let id1 = transferred_handle.handle_id();
    let id2 = copied_handle.handle_id();
    let id3 = old_global_handle.handle_id();

    drop(transferred_handle);
    assert_eq!(host.metrics().total_drops, 1);
    assert_eq!(host.metrics().live_owned_bytes, 9 + 11);
    assert_eq!(host.live_av_arena_buffers(), 1);

    drop(copied_handle);
    assert_eq!(host.metrics().total_drops, 2);
    assert_eq!(host.metrics().live_owned_bytes, 11);
    assert_eq!(host.live_av_arena_buffers(), 1);

    drop(old_global_handle);
    assert_eq!(host.metrics().total_drops, 3);
    assert_eq!(host.metrics().live_owned_bytes, 0);
    assert_eq!(host.live_av_arena_buffers(), 0);

    let (allocs, frees, live) = host.av_arena_stats();
    assert!(allocs > 0 && allocs == frees && live == 0);
    let records = host.drop_records();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].handle_id, id1);
    assert_eq!(records[0].mode, ResultOwnershipMode::TransferredOwned);
    assert_eq!(records[1].handle_id, id2);
    assert_eq!(records[1].mode, ResultOwnershipMode::CopiedDetached);
    assert_eq!(records[2].handle_id, id3);
    assert_eq!(records[2].mode, ResultOwnershipMode::TransferredOwned);
    assert_eq!(host.metrics().external_process_spawns, 0);
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn p1476_v03_all_seven_1338_negative_controls_rollback_and_recovery() {
    let started = Instant::now();
    let (artifact, expectation) = compile_checked_auto_module_artifact(
        "app",
        "str_neg",
        OWNED_STR_SERVICE_SRC,
        "main",
        &["set_label", "get_label", "label_updates"],
        "checked-auto-module-v1",
        "req-v03-1",
        1,
    )
    .expect("compile str_neg");

    let host = InProcessServiceHost::new();
    let unit = host
        .admit_artifact(&artifact, &expectation)
        .expect("admit str_neg");
    let ticket = host.instantiate("svc-neg", &unit).expect("inst");
    let registry = HostAuthorityRegistry::new();
    let inv = HostConnectionAnchor::new(3);
    let (permit, target) = mint_permit(
        &registry,
        &inv,
        PermitOperation::ComponentExecute,
        "svc-neg",
        &unit,
    );

    // Commit baseline state: "A中😀\0" (9 bytes), updates = 1.
    let baseline = "A中😀\0";
    assert_eq!(baseline.len(), 9);
    let baseline_handle = host
        .dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view(baseline)],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
        )
        .expect("commit baseline")
        .value
        .into_str_handle()
        .expect("baseline handle");
    assert_eq!(baseline_handle.as_str().unwrap(), baseline);

    let assert_baseline_intact = |h: &InProcessServiceHost| {
        let g = h.read_globals(&ticket).expect("read baseline globals");
        assert_eq!(g[0].as_str(), Some(baseline));
        assert_eq!(g[1].as_i32(), Some(1));
        assert_eq!(baseline_handle.as_str().unwrap(), baseline);
        let m = h.metrics();
        assert_eq!(m.active_call_leases, 0);
        assert_eq!(m.active_views, 0);
        // Only the live global ("A中😀\0") + baseline_handle ("A中😀\0") are live!
        assert_eq!(h.live_av_arena_buffers(), 2);
    };
    assert_baseline_intact(&host);

    // --- Control 1: Byte budget off-by-1 (budget = 8 for 9-byte result) ---
    let tight_budget = DispatchBudget {
        max_result_bytes: 8,
        ..DispatchBudget::default()
    };
    let err_budget = host
        .dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("B中😀\0")], // 9 bytes > 8!
            ResultTransferPolicy::CopyDetached,
            &tight_budget,
        )
        .unwrap_err();
    assert_eq!(err_budget.stage, InProcessErrorStage::PreCommit);
    assert_eq!(err_budget.code, "inprocess.budget-exceeded");
    assert_baseline_intact(&host);

    // --- Control 2: Allocation failure (both AV fault seam & host copy OOM) ---
    let av_oom_budget = DispatchBudget {
        fault_after_allocs: Some(1),
        ..DispatchBudget::default()
    };
    let err_av_oom = host
        .dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("oom-av")],
            ResultTransferPolicy::TransferOwned,
            &av_oom_budget,
        )
        .unwrap_err();
    assert_eq!(err_av_oom.stage, InProcessErrorStage::Execution);
    assert_eq!(err_av_oom.code, "inprocess.alloc-failed");
    assert_baseline_intact(&host);

    let host_oom_budget = DispatchBudget {
        fail_host_copy_alloc: true,
        ..DispatchBudget::default()
    };
    let err_host_oom = host
        .dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("oom-host")],
            ResultTransferPolicy::CopyDetached,
            &host_oom_budget,
        )
        .unwrap_err();
    assert_eq!(err_host_oom.stage, InProcessErrorStage::PreCommit);
    assert_eq!(err_host_oom.code, "inprocess.alloc-failed");
    assert_baseline_intact(&host);

    // --- Control 3: Invalid encoding & invalid/expired/OOB view ---
    let err_utf8 = host
        .dispatch(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::StrView(&[0xFF, 0xFE, 0x80])],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
        )
        .unwrap_err();
    assert_eq!(err_utf8.stage, InProcessErrorStage::PreDispatch);
    assert_eq!(err_utf8.code, "inprocess.invalid-encoding");
    assert_baseline_intact(&host);

    let (_, expired_tok) = host
        .read_global_borrow(&ticket, "label", |v| {
            // OOB offset inside live view rejected cleanly.
            assert_eq!(
                host.read_view_byte(&v.token(), 99).unwrap_err().code,
                "inprocess.view-oob"
            );
        })
        .expect("borrow");
    assert_eq!(
        host.read_view_byte(&expired_tok, 0).unwrap_err().code,
        "inprocess.view-expired"
    );
    let forged_tok =
        BorrowViewToken::new_internal(999_999, host.service_id(), "svc-neg".into(), 1, 9, 0);
    assert_eq!(
        host.read_view_byte(&forged_tok, 0).unwrap_err().code,
        "inprocess.view-invalid"
    );
    assert_baseline_intact(&host);

    // --- Control 4: Callback reentrancy (dispatch, replace, shutdown) ---
    let mut reentrant_codes = Vec::new();
    let err_reent = host
        .dispatch_with_hook(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("reent-try")],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
            |h, _view| {
                reentrant_codes.push(
                    h.dispatch(
                        &registry,
                        &permit,
                        &target,
                        &ticket,
                        "get_label",
                        &[],
                        ResultTransferPolicy::BorrowOnly,
                        &DispatchBudget::default(),
                    )
                    .unwrap_err()
                    .code,
                );
                reentrant_codes.push(h.replace_instance("svc-neg", &unit).unwrap_err().code);
                reentrant_codes.push(h.shutdown().unwrap_err().code);
                Err(InProcessError::new(
                    InProcessErrorStage::PreCommit,
                    "inprocess.reentrant-dispatch",
                    "hook aborted after verifying reentrancy guards",
                ))
            },
        )
        .unwrap_err();
    assert_eq!(err_reent.code, "inprocess.reentrant-dispatch");
    assert_eq!(
        reentrant_codes,
        vec![
            "inprocess.reentrant-dispatch",
            "inprocess.reentrant-replace",
            "inprocess.reentrant-shutdown"
        ]
    );
    assert_baseline_intact(&host);

    // --- Control 5: Catchable panic (NEVER unwinds across ABI!) ---
    let err_panic = host
        .dispatch_with_hook(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("panic-try")],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
            |_h, _view| {
                panic!("injected-abi-boundary-panic");
            },
        )
        .unwrap_err();
    assert_eq!(err_panic.stage, InProcessErrorStage::PreCommit);
    assert_eq!(err_panic.code, "inprocess.caught-panic");
    assert!(err_panic.message.contains("injected-abi-boundary-panic"));
    assert_baseline_intact(&host);

    // --- Control 6: Mid-execution revocation (revoked BEFORE commit!) ---
    let err_mid_revoke = host
        .dispatch_with_hook(
            &registry,
            &permit,
            &target,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("revoked-mid-call")],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
            |_h, _view| {
                assert!(registry.revoke(permit.permit_id(), "mid-exec-revoke"));
                Ok(())
            },
        )
        .unwrap_err();
    assert_eq!(err_mid_revoke.stage, InProcessErrorStage::PreCommit);
    assert_eq!(err_mid_revoke.code, "authority.revoked");
    assert_baseline_intact(&host);

    // Re-authorize with fresh permit and verify exact 9-byte budget succeeds!
    let (permit_ok, target_ok) = mint_permit(
        &registry,
        &inv,
        PermitOperation::ComponentExecute,
        "svc-neg",
        &unit,
    );
    let exact_budget = DispatchBudget {
        max_result_bytes: 9,
        ..DispatchBudget::default()
    };
    let pre_shutdown_handle = host
        .dispatch(
            &registry,
            &permit_ok,
            &target_ok,
            &ticket,
            "get_label",
            &[],
            ResultTransferPolicy::CopyDetached,
            &exact_budget,
        )
        .expect("exact 9-byte budget succeeds after re-auth")
        .value
        .into_str_handle()
        .expect("handle");
    assert_eq!(pre_shutdown_handle.as_str().unwrap(), baseline);

    // --- Control 7: Graceful shutdown & post-close late arrival ---
    host.shutdown().expect("shutdown");
    let err_late = host
        .dispatch(
            &registry,
            &permit_ok,
            &target_ok,
            &ticket,
            "set_label",
            &[ServiceArg::str_view("late-after-close")],
            ResultTransferPolicy::BorrowOnly,
            &DispatchBudget::default(),
        )
        .unwrap_err();
    assert_eq!(err_late.stage, InProcessErrorStage::PreDispatch);
    assert_eq!(err_late.code, "inprocess.service-closed");

    // Pre-shutdown independent read-only results stay readable until final drop!
    assert_eq!(baseline_handle.as_str().unwrap(), baseline);
    assert_eq!(pre_shutdown_handle.as_str().unwrap(), baseline);
    drop(baseline_handle);
    drop(pre_shutdown_handle);

    let final_m = host.metrics();
    assert_eq!(final_m.live_instances, 0);
    assert_eq!(final_m.active_call_leases, 0);
    assert_eq!(final_m.active_views, 0);
    assert_eq!(final_m.live_owned_bytes, 0);
    assert_eq!(
        final_m.total_drops,
        final_m.total_transfers + final_m.total_copies
    );
    assert_eq!(final_m.external_process_spawns, 0);
    assert_eq!(host.live_av_arena_buffers(), 0);

    // --- Clean recovery after reopen & re-authorization ---
    let reopened = InProcessServiceHost::new();
    let reopened_unit = reopened
        .admit_artifact(&artifact, &expectation)
        .expect("reopen admit");
    let reopened_ticket = reopened
        .instantiate("svc-neg", &reopened_unit)
        .expect("reopen inst");
    let inv2 = HostConnectionAnchor::new(4);
    let (permit_rec, target_rec) = mint_permit(
        &registry,
        &inv2,
        PermitOperation::ComponentExecute,
        "svc-neg",
        &reopened_unit,
    );
    let rec_out = reopened
        .dispatch(
            &registry,
            &permit_rec,
            &target_rec,
            &reopened_ticket,
            "set_label",
            &[ServiceArg::str_view("recovered")],
            ResultTransferPolicy::TransferOwned,
            &DispatchBudget::default(),
        )
        .expect("reopened dispatch");
    let rec_handle = rec_out.value.into_str_handle().expect("recovered handle");
    assert_eq!(rec_handle.as_str().unwrap(), "recovered");
    reopened.shutdown().expect("reopened shutdown");
    drop(rec_handle);
    assert_eq!(reopened.metrics().live_owned_bytes, 0);
    assert_eq!(reopened.live_av_arena_buffers(), 0);
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn p1476_v04_w4_30_rounds_external_consumer_and_quiescent_shutdown() {
    let started = Instant::now();
    let host = InProcessServiceHost::new();
    let registry = HostAuthorityRegistry::new();
    let inv = HostConnectionAnchor::new(10);

    // Prepare Panel-like scalar service + owned non-scalar Str service.
    let (panel_art, panel_exp) = compile_checked_auto_module_artifact(
        "app",
        "w4_panel",
        PANEL_SERVICE_SRC,
        "main",
        &["add", "select_day"],
        "checked-auto-module-v1",
        "w4-panel-1",
        1,
    )
    .expect("compile panel");
    let panel_unit = host
        .admit_artifact(&panel_art, &panel_exp)
        .expect("admit panel");
    let panel_ticket = host
        .instantiate("panel-a", &panel_unit)
        .expect("inst panel-a");
    let panel_b_ticket = host
        .instantiate("panel-b", &panel_unit)
        .expect("inst panel-b");
    let (panel_permit, panel_target) = mint_permit(
        &registry,
        &inv,
        PermitOperation::AgeDispatch,
        "panel-a",
        &panel_unit,
    );

    let mut str_gen = 1u64;
    let (str_art, str_exp) = compile_checked_auto_module_artifact(
        "app",
        "w4_str",
        OWNED_STR_SERVICE_SRC,
        "main",
        &["set_label", "get_label", "label_updates"],
        "checked-auto-module-v1",
        "w4-str-1",
        str_gen,
    )
    .expect("compile str");
    let mut str_unit = host.admit_artifact(&str_art, &str_exp).expect("admit str");
    let mut str_ticket = host.instantiate("str-a", &str_unit).expect("inst str-a");
    let (mut str_permit, mut str_target) = mint_permit(
        &registry,
        &inv,
        PermitOperation::ComponentExecute,
        "str-a",
        &str_unit,
    );

    let budget = DispatchBudget::default();
    let mut expected_panel_sum = 0i32;
    let mut expected_str_updates = 0i32;
    let mut revoked_rollbacks = 0u64;
    let mut replacements = 0u64;
    let mut surviving_handle = None;

    for round in 1..=30u64 {
        // Record check-phase work separately from execution work (W4 accounting).
        host.record_check_op();

        // Panel scalar dispatch every round on panel-a (panel-b stays zero).
        let delta = (round % 7 + 1) as i32;
        let p_out = host
            .dispatch(
                &registry,
                &panel_permit,
                &panel_target,
                &panel_ticket,
                "add",
                &[ServiceArg::I32(delta)],
                ResultTransferPolicy::BorrowOnly,
                &budget,
            )
            .expect("panel dispatch");
        expected_panel_sum += delta;
        assert_eq!(p_out.value.as_i32(), Some(expected_panel_sum));

        // Every 6th round: inject mid-execution revocation & rollback, then re-authorize.
        if round % 6 == 0 {
            let err = host
                .dispatch_with_hook(
                    &registry,
                    &str_permit,
                    &str_target,
                    &str_ticket,
                    "set_label",
                    &[ServiceArg::str_view("must-rollback")],
                    ResultTransferPolicy::TransferOwned,
                    &budget,
                    |_h, _v| {
                        assert!(registry.revoke(str_permit.permit_id(), "w4-revoke"));
                        Ok(())
                    },
                )
                .unwrap_err();
            assert_eq!(err.code, "authority.revoked");
            revoked_rollbacks += 1;
            let (new_p, new_t) = mint_permit(
                &registry,
                &inv,
                PermitOperation::ComponentExecute,
                "str-a",
                &str_unit,
            );
            str_permit = new_p;
            str_target = new_t;
        }

        // Non-scalar owned Str update alternating BorrowOnly / CopyDetached / TransferOwned.
        let payload = format!("r{round}:A中😀\0");
        let policy = match round % 3 {
            0 => ResultTransferPolicy::TransferOwned,
            1 => ResultTransferPolicy::CopyDetached,
            _ => ResultTransferPolicy::BorrowOnly,
        };
        let s_out = host
            .dispatch(
                &registry,
                &str_permit,
                &str_target,
                &str_ticket,
                "set_label",
                &[ServiceArg::str_view(&payload)],
                policy,
                &budget,
            )
            .expect("str dispatch");
        expected_str_updates += 1;
        assert_eq!(s_out.globals_snapshot[0].as_str(), Some(payload.as_str()));
        assert_eq!(
            s_out.globals_snapshot[1].as_i32(),
            Some(expected_str_updates)
        );

        // Pure read-only global borrow check.
        let (blen, tok) = host
            .read_global_borrow(&str_ticket, "label", |v| {
                assert_eq!(v.as_str().unwrap(), payload);
                v.byte_len()
            })
            .expect("borrow");
        assert_eq!(blen, payload.len());
        assert_eq!(
            host.read_view_byte(&tok, 0).unwrap_err().code,
            "inprocess.view-expired"
        );

        if let Some(handle) = s_out.value.into_str_handle() {
            assert_eq!(handle.as_str().unwrap(), payload);
            if round == 30 {
                // Keep final round's handle alive across shutdown!
                surviving_handle = Some((handle, payload));
            } else {
                drop(handle);
            }
        }

        // Every 10th round (rounds 10 and 20): replace str-a with a new generation
        // and verify old ticket is rejected!
        if round == 10 || round == 20 {
            str_gen += 1;
            let (next_art, next_exp) = compile_checked_auto_module_artifact(
                "app",
                "w4_str",
                OWNED_STR_SERVICE_SRC,
                "main",
                &["set_label", "get_label", "label_updates"],
                "checked-auto-module-v1",
                &format!("w4-str-{str_gen}"),
                str_gen,
            )
            .expect("compile next str gen");
            let next_unit = host
                .admit_artifact(&next_art, &next_exp)
                .expect("admit next");
            let old_ticket = str_ticket.clone();
            str_ticket = host
                .replace_instance("str-a", &next_unit)
                .expect("replace str-a");
            assert_eq!(
                host.read_globals(&old_ticket).unwrap_err().code,
                "inprocess.stale-ticket"
            );
            str_unit = next_unit;
            let (new_p, new_t) = mint_permit(
                &registry,
                &inv,
                PermitOperation::ComponentExecute,
                "str-a",
                &str_unit,
            );
            str_permit = new_p;
            str_target = new_t;
            expected_str_updates = 0;
            replacements += 1;
        }
    }

    // Panel-B remained untouched throughout all 30 rounds.
    assert_eq!(
        host.read_globals(&panel_b_ticket).expect("panel-b"),
        vec![
            ServiceValue::I32(0),
            ServiceValue::I32(0),
            ServiceValue::I32(0)
        ]
    );
    assert_eq!(revoked_rollbacks, 5);
    assert_eq!(replacements, 2);

    let pre_shutdown = host.metrics();
    assert_eq!(pre_shutdown.check_ops, 34); // 4 admissions + 30 round checks
    assert_eq!(pre_shutdown.inprocess_dispatches, 60); // 30 panel + 30 str
    assert_eq!(pre_shutdown.rolled_back_updates, 5);
    assert_eq!(pre_shutdown.external_process_spawns, 0);
    assert_eq!(pre_shutdown.live_instances, 3);
    assert_eq!(pre_shutdown.active_call_leases, 0);
    assert_eq!(pre_shutdown.active_views, 0);
    assert_eq!(pre_shutdown.total_transfers, 10);
    assert_eq!(pre_shutdown.total_copies, 10);

    // Graceful shutdown: pre-shutdown independent handle stays readable until drop!
    host.shutdown().expect("graceful shutdown");
    let (final_handle, final_expected) = surviving_handle.expect("round 30 transferred handle");
    assert_eq!(final_handle.as_str().unwrap(), final_expected);
    assert_eq!(host.metrics().live_instances, 0);
    assert_eq!(host.metrics().live_owned_bytes, final_expected.len());
    drop(final_handle);

    let post_shutdown = host.metrics();
    assert_eq!(post_shutdown.live_instances, 0);
    assert_eq!(post_shutdown.active_call_leases, 0);
    assert_eq!(post_shutdown.active_views, 0);
    assert_eq!(post_shutdown.live_owned_bytes, 0);
    assert_eq!(
        post_shutdown.total_drops,
        post_shutdown.total_transfers + post_shutdown.total_copies
    );
    assert_eq!(post_shutdown.external_process_spawns, 0);
    assert_eq!(host.live_av_arena_buffers(), 0);
    let (allocs, frees, live) = host.av_arena_stats();
    assert!(allocs > 0 && allocs == frees && live == 0);

    // Also verify pure read-only metrics query did not mutate anything (1338 V-06).
    let post_shutdown_again = host.metrics();
    assert_eq!(post_shutdown, post_shutdown_again);
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn p1480_v02_inprocess_service_permit_ct_and_callback_lease_controls() {
    use ace_av_core::callback_bridge::{
        allocate_session_id, drop_session, register_lease, revoke_lease_for_session,
        session_accounting, set_session_generation, BridgedArg, LiveAvHookGuard, Win64RawRet,
    };
    use ace_av_core::contract::ClosureRefV;
    use ace_foreign_contract::resource::{CallbackMode, CallbackSig, CallbackVal};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let started = Instant::now();
    let (artifact, expectation) = compile_checked_auto_module_artifact(
        "app",
        "panel_cb_svc",
        PANEL_SERVICE_SRC,
        "main",
        &["add", "select_day"],
        "checked-auto-module-v1",
        "req-1480-v02-cb-1",
        1,
    )
    .expect("compile checked panel module");

    let host = InProcessServiceHost::new();
    let unit = host
        .admit_artifact(&artifact, &expectation)
        .expect("admit panel unit");
    let ticket = host.instantiate("panel-cb", &unit).expect("instantiate");
    let registry = HostAuthorityRegistry::new();
    let anchor = HostConnectionAnchor::new(1);
    let (permit_ok, target_ok) = mint_permit(
        &registry,
        &anchor,
        PermitOperation::AgeDispatch,
        "panel-cb",
        &unit,
    );
    let (permit_ct, target_ct) = mint_permit(
        &registry,
        &anchor,
        PermitOperation::CompileTimeEval,
        "panel-cb",
        &unit,
    );

    static CB_HITS: AtomicUsize = AtomicUsize::new(0);
    CB_HITS.store(0, Ordering::SeqCst);

    fn panel_cb_hook(
        _ctx: *mut (),
        _cref: ClosureRefV,
        _sig: &CallbackSig,
        args: &[BridgedArg],
    ) -> Result<Win64RawRet, (String, String)> {
        let [BridgedArg::I32(n)] = args else {
            return Err(("test".into(), "bad args".into()));
        };
        CB_HITS.fetch_add(1, Ordering::SeqCst);
        Ok(Win64RawRet {
            gp: ((*n * 3) as u32) as u64,
            xmm: 0,
        })
    }

    let cb_sid = allocate_session_id(1);
    let sig = CallbackSig {
        params: vec![CallbackVal::I32],
        ret: CallbackVal::I32,
        userdata_pos: Some(0),
        mode: CallbackMode::Storable,
    };
    let cref = ClosureRefV {
        func: 14809,
        sig: 0,
        env: 1,
        gen: 1,
    };
    let lease = register_lease(cb_sid, 1, sig, cref, None).expect("register lease");
    let _hook = LiveAvHookGuard::push(std::ptr::null_mut(), panel_cb_hook);
    let cb_fn: extern "C" fn(u64, i32) -> i32 = unsafe { std::mem::transmute(lease.fn_ptr) };
    let cb_ud = lease.userdata.unwrap();

    let budget = DispatchBudget::default();

    // 1. Negative: CompileTimeEval permit MUST be rejected pre-dispatch -> 0 callbacks, 0 state mutation!
    let ct_err = host
        .dispatch_with_hook(
            &registry,
            &permit_ct,
            &target_ct,
            &ticket,
            "add",
            &[ServiceArg::I32(21)],
            ResultTransferPolicy::CopyDetached,
            &budget,
            |_, _| {
                let _ = cb_fn(cb_ud, 21);
                Ok(())
            },
        )
        .expect_err("CompileTimeEval must be rejected");
    assert_eq!(ct_err.stage, InProcessErrorStage::PreDispatch);
    assert_eq!(CB_HITS.load(Ordering::SeqCst), 0);
    assert_eq!(host.read_globals(&ticket).unwrap()[0], ServiceValue::I32(0));

    // 2. Positive: authorized AgeDispatch executes in-process & authorized callback yields 63!
    let mut cb_result = 0i32;
    let ok_out = host
        .dispatch_with_hook(
            &registry,
            &permit_ok,
            &target_ok,
            &ticket,
            "add",
            &[ServiceArg::I32(21)],
            ResultTransferPolicy::CopyDetached,
            &budget,
            |_, _| {
                cb_result = cb_fn(cb_ud, 21);
                Ok(())
            },
        )
        .expect("authorized dispatch");
    assert_eq!(cb_result, 63);
    assert_eq!(CB_HITS.load(Ordering::SeqCst), 1);
    assert_eq!(ok_out.value.as_i32(), Some(21));

    // 3. Negative: switched session / invalidated connection rejects pre-dispatch -> 0 callbacks!
    anchor.invalidate("switched session");
    let sw_err = host
        .dispatch_with_hook(
            &registry,
            &permit_ok,
            &target_ok,
            &ticket,
            "add",
            &[ServiceArg::I32(10)],
            ResultTransferPolicy::CopyDetached,
            &budget,
            |_, _| {
                let _ = cb_fn(cb_ud, 10);
                Ok(())
            },
        )
        .expect_err("invalidated connection session must reject");
    assert_eq!(sw_err.stage, InProcessErrorStage::PreDispatch);
    assert_eq!(CB_HITS.load(Ordering::SeqCst), 1);
    assert_eq!(
        host.read_globals(&ticket).unwrap()[0],
        ServiceValue::I32(21)
    );

    // 4. Revocation & generation advance block callback entry (0 additional hits) and return accounting to 0!
    assert!(revoke_lease_for_session(cb_sid, lease.token));
    assert_eq!(cb_fn(cb_ud, 21), i32::MIN);
    assert_eq!(CB_HITS.load(Ordering::SeqCst), 1);
    set_session_generation(cb_sid, 2);
    assert_eq!(cb_fn(cb_ud, 21), i32::MIN);
    assert_eq!(CB_HITS.load(Ordering::SeqCst), 1);
    assert_eq!(session_accounting(cb_sid).active_leases, 0);
    assert_eq!(session_accounting(cb_sid).in_flight_calls, 0);

    drop(_hook);
    drop_session(cb_sid);
    host.shutdown().expect("shutdown");
    assert_eq!(host.metrics().live_instances, 0);
    assert_eq!(host.metrics().external_process_spawns, 0);
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}
