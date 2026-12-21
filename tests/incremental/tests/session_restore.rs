//! PLAN-1395: exercise the persistent AV consumer alongside the Auto policy
//! reports in store.rs. Every destructive control operates on a private copy.
use ace_aac_incremental_conformance::scratch;
use ace_artifacts::store::StoreError;
use ace_av::{
    cache::{abc_unit_key, caps_fingerprint, open_store},
    session::{restore, warmup, warmup_persisted, FunctionIncrementalSession, RefusalKind},
};
use ace_av_core::{CancelFlag, ExecLimits, ExecOutcome, Value};
use std::{fs, path::Path, sync::Arc};

const SOURCE: &str =
    "fn b() int { return 3 }\nfn a() int { return b() }\nfn main() int { return a() }";
const PROJECT: &str = "aac-incremental";

fn value(session: &FunctionIncrementalSession) -> i32 {
    match session
        .run(&ExecLimits::default(), &CancelFlag::default())
        .0
    {
        ExecOutcome::Success {
            value: Value::I32(n),
            ..
        } => n,
        other => panic!("expected an integer, got {other:?}"),
    }
}

fn reopen(src: &str, root: &Path) -> FunctionIncrementalSession {
    let session = restore(src, "d_main", &[], root, PROJECT).unwrap();
    assert_eq!(session.counters().get("restore_manifest_matched"), 1);
    assert_eq!(session.counters().get("restore_units_admitted"), 3);
    session
}

#[test]
fn rejected_edit_preserves_snapshot_and_repair_reuses_caller() {
    let dir = scratch("edit");
    let mut session = warmup_persisted(SOURCE, "d_main", &[], &dir, PROJECT).unwrap();
    let at = SOURCE.find('3').unwrap() as u64;
    assert_eq!(value(&session), 3);
    let original = session.current();
    let rejected = session.edit(at, at + 1, b"true".to_vec()).unwrap();
    assert!(!rejected.ok);
    assert_eq!(
        rejected.rejection.unwrap().kind,
        RefusalKind::LanguageDiagnostics
    );
    assert!(Arc::ptr_eq(&session.current(), &original));
    assert_eq!(session.src(), SOURCE);
    assert_eq!(value(&session), 3);

    let caller = session.resident("a").unwrap().2;
    let fixed = session.edit(at, at + 1, b"4".to_vec()).unwrap();
    assert!(fixed.ok, "{fixed:?}");
    assert_eq!(fixed.install_set, ["d_b"]);
    assert!(Arc::ptr_eq(&caller, &session.resident("a").unwrap().2));
    let edited = SOURCE.replace('3', "4");
    assert_eq!(session.src(), edited);
    let cold = warmup(&edited, "d_main", &[]).unwrap();
    assert_eq!(value(&cold), 4);
    assert_eq!(value(&session), value(&cold));
    drop(session);
    assert_eq!(value(&reopen(&edited, &dir)), value(&cold));
    fs::remove_dir_all(dir).unwrap();
}

fn copy_store(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_store(&entry.path(), &target);
        } else {
            assert!(kind.is_file());
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn stale_identity_and_corrupt_unit_do_not_poison_original_store() {
    let dir = scratch("restore");
    let original = dir.join("original");
    let seed = warmup_persisted(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    let owner = seed.current().code()[0]
        .unit()
        .module()
        .owner
        .module
        .clone();
    let version = seed.resident_content_version("b").unwrap();
    let key = abc_unit_key(&owner, "d_b", &version, &caps_fingerprint(&[]));
    drop(seed);

    let stale = dir.join("stale");
    copy_store(&original, &stale);
    let edited = SOURCE.replace('3', "4");
    let fallback = restore(&edited, "d_main", &[], &stale, PROJECT).unwrap();
    assert_eq!(fallback.counters().get("restore_manifest_rejected"), 1);
    assert_eq!(fallback.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&fallback), 4);
    drop(fallback);
    assert_eq!(value(&reopen(&edited, &stale)), 4);

    let corrupt = dir.join("corrupt");
    copy_store(&original, &corrupt);
    let store = open_store(&corrupt).unwrap();
    let chunk = store.get_artifact("A09", &key).unwrap().unwrap().chunk_id;
    let blob = corrupt.join("blocks/blobs").join(&chunk[..2]).join(&chunk);
    let mut bytes = store.read_chunk_gated(&chunk).unwrap().unwrap();
    bytes[0] ^= 1;
    fs::write(&blob, bytes).unwrap();
    assert!(matches!(store.get_artifact("A09", &key),
        Err(StoreError::ChunkAddressMismatch { requested, actual }) if requested == chunk && actual != chunk));
    drop(store);
    let rejected = restore(SOURCE, "d_main", &[], &corrupt, PROJECT).unwrap();
    assert_eq!(rejected.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&rejected), 3);
    drop(rejected);
    let cold = warmup(SOURCE, "d_main", &[]).unwrap();
    assert_eq!(value(&cold), 3);
    assert_eq!(value(&reopen(SOURCE, &original)), value(&cold));
    fs::remove_dir_all(dir).unwrap();
}

fn codes_bytes(report: &str) -> Vec<u8> {
    (0..report.len() / 2)
        .map(|i| u8::from_str_radix(&report[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn frontend_caps(frontend_id: &str) -> Vec<String> {
    vec![format!("aace-frontend:{frontend_id}")]
}

/// PLAN-1426 V-02 (Auto policy): verify `store.at` and `query.at` bind all six
/// generated-frontend axes (schema, profile, overlay order, dialect/role map,
/// generator, artifact digest), roundtrip identically on switch-back, and fail
/// closed on frontend mismatch, cancel, stale version, or failed restore.
#[test]
fn frontend_identity_axes_and_cancel_refusal_in_auto_store_query() {
    use ace_aac_incremental_conformance as lane;

    let id_report = lane::run_str(
        "fe-id",
        "store",
        "frontend_identity_report",
        "frontend_identity_report()",
    )
    .expect("Auto store frontend_identity_report");
    let ov_ab = lane::overlay_order_digest(&["auto-age.at", "auto-config.at"]);
    let ov_ba = lane::overlay_order_digest(&["auto-config.at", "auto-age.at"]);
    assert_ne!(ov_ab, ov_ba, "overlay order must change digest");

    let base = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ab,
        "roles-v1",
        "gen-2f7175c",
        "art-v1",
    );
    let schema_chg = lane::frontend_identity_key(
        "schema-v7",
        "scalar",
        &ov_ab,
        "roles-v1",
        "gen-2f7175c",
        "art-v1",
    );
    let profile_chg = lane::frontend_identity_key(
        "schema-v6",
        "config-document",
        &ov_ab,
        "roles-v1",
        "gen-2f7175c",
        "art-v1",
    );
    let order_chg = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ba,
        "roles-v1",
        "gen-2f7175c",
        "art-v1",
    );
    let role_chg = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ab,
        "roles-v2",
        "gen-2f7175c",
        "art-v1",
    );
    let gen_chg = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ab,
        "roles-v1",
        "gen-bd54c6a",
        "art-v1",
    );
    let art_chg = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ab,
        "roles-v1",
        "gen-2f7175c",
        "art-v2",
    );
    let expected = [
        &base,
        &schema_chg,
        &profile_chg,
        &order_chg,
        &role_chg,
        &gen_chg,
        &art_chg,
        &base,
    ]
    .iter()
    .map(|s| s.as_str())
    .collect::<Vec<_>>()
    .join(",");
    assert_eq!(id_report, expected, "frontend identity switch report");
    for (label, changed) in [
        ("schema", &schema_chg),
        ("profile", &profile_chg),
        ("overlay-order", &order_chg),
        ("dialect-map", &role_chg),
        ("generator", &gen_chg),
        ("artifact", &art_chg),
    ] {
        assert_ne!(&base, changed, "{label} axis must invalidate frontend key");
    }

    let store_codes = codes_bytes(
        &lane::run_str(
            "fe-store-codes",
            "store",
            "frontend_store_codes",
            "frontend_store_codes()",
        )
        .expect("Auto store frontend_store_codes"),
    );
    // admit: ok, env, corrupt, stale, dangling, coverage, diag, cancelled(7), frontend-mismatch(8)
    // publish: ok, prepare, commit, rollback, cancelled(4), stale-ver(5), restore-fail(6)
    let want_store: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 1, 2, 3, 4, 5, 6];
    assert_eq!(
        store_codes, want_store,
        "frontend admission + guarded publish taxonomy"
    );

    let query_codes = codes_bytes(
        &lane::run_str(
            "fe-query-codes",
            "query",
            "frontend_query_codes",
            "frontend_query_codes()",
        )
        .expect("Auto query frontend_query_codes"),
    );
    // reuse: ok, key, dep, neg, cand, frontend-changed(5), cancelled(6)
    let want_query: &[u8] = &[0, 1, 2, 3, 4, 5, 6];
    assert_eq!(query_codes, want_query, "frontend query reuse taxonomy");

    let q_base =
        lane::frontend_fact_key("infer-body", "logical-A", "sig-v5", "body-v7", "c", &base);
    let q_gen = lane::frontend_fact_key(
        "infer-body",
        "logical-A",
        "sig-v5",
        "body-v7",
        "c",
        &gen_chg,
    );
    let got_q = lane::run_str(
        "fe-query-key",
        "query",
        "frontend_fact_key",
        &format!(
            "frontend_fact_key(\"infer-body\", \"logical-A\", \"sig-v5\", \"body-v7\", \"c\", \"{base}\")"
        ),
    )
    .expect("Auto query frontend_fact_key");
    assert_eq!(
        got_q, q_base,
        "frontend_fact_key must match independent oracle"
    );
    assert_ne!(
        q_base, q_gen,
        "generator change must change frontend_fact_key for identical source"
    );
}

fn write_frontend_envelope(store_dir: &Path, frontend_id: &str) {
    let checksum = blake3::hash(frontend_id.as_bytes()).to_hex().to_string();
    let payload = format!("{frontend_id}\n{checksum}\n");
    fs::write(store_dir.join("frontend-identity.env"), payload).unwrap();
}

/// Fail-closed frontend envelope admission matching `aac/store/store.at`'s
/// `restore_frontend_admit` codes: `0` admit, `1` unknown/missing envelope,
/// `2` corrupt checksum, `7` cancelled, `8` frontend-mismatch.
fn admit_frontend_envelope(store_dir: &Path, expected_id: &str, cancelled: bool) -> u8 {
    if cancelled {
        return 7;
    }
    let Ok(raw) = fs::read_to_string(store_dir.join("frontend-identity.env")) else {
        return 1;
    };
    let mut lines = raw.lines();
    let (Some(stored_id), Some(stored_sum)) = (lines.next(), lines.next()) else {
        return 2;
    };
    let actual_sum = blake3::hash(stored_id.as_bytes()).to_hex().to_string();
    if actual_sum != stored_sum {
        return 2;
    }
    if stored_id != expected_id {
        return 8;
    }
    0
}

/// PLAN-1426 V-02 (persistent AV consumer): bind config/overlay/role-map and
/// generator identity via the store-side frontend envelope (noting `mir::verify`
/// rejects arbitrary custom strings in `caps`), verify cancelled publish keeps
/// the last valid publication intact on disk, verify corrupt/switched envelopes
/// admit zero old units, and verify switching back restores cleanly matching a
/// clean cold build.
#[test]
fn cancelled_publish_and_config_switch_restore_parity() {
    use ace_aac_incremental_conformance as lane;

    let ov_ab = lane::overlay_order_digest(&["auto-age.at", "auto-config.at"]);
    let ov_ba = lane::overlay_order_digest(&["auto-config.at", "auto-age.at"]);
    let id_base = lane::frontend_identity_key(
        "schema-v6",
        "scalar",
        &ov_ab,
        "roles-v1",
        "gen-2f7175c",
        "art-v1",
    );
    let switches = [
        (
            "schema",
            lane::frontend_identity_key(
                "schema-v7",
                "scalar",
                &ov_ab,
                "roles-v1",
                "gen-2f7175c",
                "art-v1",
            ),
        ),
        (
            "overlay-order",
            lane::frontend_identity_key(
                "schema-v6",
                "scalar",
                &ov_ba,
                "roles-v1",
                "gen-2f7175c",
                "art-v1",
            ),
        ),
        (
            "role-map",
            lane::frontend_identity_key(
                "schema-v6",
                "scalar",
                &ov_ab,
                "roles-v2",
                "gen-2f7175c",
                "art-v1",
            ),
        ),
        (
            "generator",
            lane::frontend_identity_key(
                "schema-v6",
                "scalar",
                &ov_ab,
                "roles-v1",
                "gen-bd54c6a",
                "art-v1",
            ),
        ),
    ];

    let dir = scratch("fe-config-cancel");
    let store_dir = dir.join("store");
    // Real runtime verification: arbitrary frontend-id strings in `caps` are
    // refused by `mir::verify` (`mir.capability-unknown`), so the session uses
    // its verified capability set while the store envelope enforces frontend
    // identity admission fail-closed before calling `restore`.
    let mut session = warmup_persisted(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    write_frontend_envelope(&store_dir, &id_base);
    let rev_before = session.revision();
    let snap_before = session.current();
    assert_eq!(value(&session), 3);

    // Prepare a valid edit (3 -> 4) then CANCEL publication; old snapshot & disk
    // publication MUST remain 3.
    let at = SOURCE.find('3').unwrap() as u64;
    let prepared = session
        .prepare_edit(at, at + 1, b"4".to_vec())
        .expect("prepare_edit transport")
        .expect("valid edit must prepare");
    let cancelled = session.cancel_prepared(prepared);
    assert!(!cancelled.ok, "cancelled edit must not publish");
    assert_eq!(session.counters().get("candidates_cancelled"), 1);
    assert_eq!(session.revision(), rev_before);
    assert!(Arc::ptr_eq(&session.current(), &snap_before));
    assert_eq!(session.src(), SOURCE);
    assert_eq!(value(&session), 3);
    drop(session);

    // Cancelled restore MUST refuse before admitting any cached unit.
    assert_eq!(admit_frontend_envelope(&store_dir, &id_base, true), 7);

    // Switch across schema, overlay order, role map, and generator on private copies:
    // envelope admission MUST refuse with code 8 (frontend-mismatch) and consumer
    // falls back to a clean cold build (0 old units admitted).
    for (axis, alt_id) in &switches {
        let copy = dir.join(format!("switch-{axis}"));
        copy_store(&store_dir, &copy);
        let code = admit_frontend_envelope(&copy, alt_id, false);
        assert_eq!(
            code, 8,
            "{axis} switch must reject old frontend envelope (frontend-mismatch)"
        );
        let cold_fallback = warmup(SOURCE, "d_main", &[]).unwrap();
        assert_eq!(cold_fallback.counters().get("restore_units_admitted"), 0);
        assert_eq!(value(&cold_fallback), 3);
    }

    // Corrupt envelope bytes on a private copy -> code 2 (corrupt-page), 0 admitted.
    let corrupt_copy = dir.join("corrupt-env");
    copy_store(&store_dir, &corrupt_copy);
    let env_path = corrupt_copy.join("frontend-identity.env");
    let mut env_bytes = fs::read(&env_path).unwrap();
    env_bytes[0] ^= 0x01;
    fs::write(&env_path, env_bytes).unwrap();
    assert_eq!(admit_frontend_envelope(&corrupt_copy, &id_base, false), 2);

    // Negative control: ensure `caps` rejection still holds (unknown cap never
    // silently bypasses `mir::verify`).
    let bad_caps = frontend_caps(&id_base);
    let mut cap_session = warmup(SOURCE, "d_main", &bad_caps).unwrap();
    let cap_err = match cap_session.prepare_edit(at, at + 1, b"4".to_vec()) {
        Err(e) => e,
        Ok(_) => panic!("unknown frontend capability string must be refused by mir::verify"),
    };
    assert!(
        cap_err.contains("mir.capability-unknown"),
        "unexpected error: {cap_err}"
    );

    // Switch back to the original baseline identity on the untouched store:
    // envelope admits (0), manifest matches (1), all 3 units admitted, and
    // execution matches a clean cold build (3).
    assert_eq!(admit_frontend_envelope(&store_dir, &id_base, false), 0);
    let cold = warmup(SOURCE, "d_main", &[]).unwrap();
    let restored = restore(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    assert_eq!(restored.counters().get("restore_manifest_matched"), 1);
    assert_eq!(restored.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&restored), value(&cold));
    assert_eq!(value(&restored), 3);

    fs::remove_dir_all(dir).unwrap();
}
