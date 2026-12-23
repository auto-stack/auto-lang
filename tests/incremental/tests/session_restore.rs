//! PLAN-1395: exercise the persistent AV consumer alongside the Auto policy
//! reports in store.rs. Every destructive control operates on a private copy.
use ace_aac_incremental_conformance::scratch;
use ace_artifacts::store::StoreError;
use ace_av::{
    cache::{abc_unit_key, caps_fingerprint, open_store},
    session::{
        restore, warmup, warmup_persisted, FrontendIdentity, FrontendRecord, FrontendReject,
        FunctionIncrementalSession, RefusalKind,
    },
    wire::WireCodec,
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

    let id_report = lane::run_files_str(
        "fe-id",
        &lane::identity_report_modules(),
        "identity_report",
        "frontend_identity_report",
        "frontend_identity_report()",
    )
    .expect("Auto identity_report frontend_identity_report");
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
    // The report's last field re-digests the SAME overlay list after all
    // eight keys were derived: equal to the first digest only when
    // `overlay_order_digest` leaves the caller's list intact (PLAN-1431).
    assert_eq!(
        id_report,
        format!("{expected},{ov_ab}"),
        "frontend identity switch report"
    );
    // PLAN-1431 (1426 gap ③): bound entries and fail-closed empty axes.
    let build = lane::six_axis_key(
        "aac-build/1",
        "mn-windows-x64/1",
        "stdlib-a/1",
        "grammar-v2/1",
        "pass-lower/1",
        "bridge-ac/1",
    );
    let fe = lane::frontend_identity_key("schema-v6", "scalar", &ov_ab, "roles-v1", "gen-a", "art-v1");
    let bound = lane::bound_build_identity(&build, &fe);
    assert_ne!(bound, "");
    // Independent expectations: restore 0 admit / 1 no record / 2 corrupt /
    // 8 frontend switched / 7 cancelled / 8 empty current frontend / 1 both
    // empty; bound reuse 0 / 1 / 5 / 5 / 6; nine fail-closed flags; the
    // `"" == ""` pair never matches.
    assert_eq!(
        lane::run_files_str(
            "fe-bound",
            &lane::identity_report_modules(),
            "identity_report",
            "bound_identity_report",
            "bound_identity_report()"
        )
        .expect("Auto identity_report bound_identity_report"),
        "00010208070801|0001050506|same|111111111|0,1,0,0"
    );
    let _ = &bound;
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

fn record_of(id: &str) -> Vec<u8> {
    let mut bytes = id.as_bytes().to_vec();
    bytes.push(b'\n');
    bytes.extend_from_slice(blake3::hash(id.as_bytes()).to_hex().as_bytes());
    bytes.push(b'\n');
    bytes
}

fn checksum_of(id: &str) -> String {
    blake3::hash(id.as_bytes()).to_hex().to_string()
}

/// Every named refusal of the REAL `session::restore` frontend gate. Each
/// case plants a record on a private copy of a genuinely persisted store and
/// asserts: the real `restore` returns a session carrying the named
/// rejection counter with ZERO cached units admitted, the session still runs
/// the correct program (cold), the store is rebound to the current frontend
/// and the NEXT real restore warms again (reopen == cold value).
fn assert_named_rejections(cases: Vec<(&'static str, Vec<u8>, FrontendReject)>) {
    use ace_av::session::FRONTEND_IDENTITY_RECORD;
    let dir = scratch("fe-gate");
    let origin = dir.join("store");
    let seed = warmup_persisted(SOURCE, "d_main", &[], &origin, PROJECT).unwrap();
    let id = seed.frontend_identity().unwrap().id().to_string();
    drop(seed);
    let cold = warmup(SOURCE, "d_main", &[]).unwrap();
    let cold_value = value(&cold);
    let current = FrontendIdentity::current(&[], &WireCodec::LegacyAbc).unwrap();
    assert_eq!(current.id(), id.as_str(), "identity derivation is stable");
    for (label, bytes, reason) in cases {
        let copy = dir.join(format!("case-{label}"));
        copy_store(&origin, &copy);
        fs::write(copy.join(FRONTEND_IDENTITY_RECORD), &bytes).unwrap();
        // Unit evidence over the exact bytes ...
        assert_eq!(
            ace_av::session::admit_frontend_record(&bytes, &current),
            Err(reason),
            "{label}"
        );
        // ... and the REAL restore entry (never a `warmup` stand-in).
        let rejected = restore(SOURCE, "d_main", &[], &copy, PROJECT).unwrap();
        assert_eq!(
            rejected
                .counters()
                .get(&format!("restore_frontend_rejected:{}", reason.name())),
            1,
            "{label}: named rejection"
        );
        assert_eq!(rejected.counters().get("restore_units_admitted"), 0, "{label}");
        assert_eq!(rejected.counters().get("restore_frontend_admitted"), 0, "{label}");
        assert_eq!(value(&rejected), cold_value, "{label}: cold value");
        assert_eq!(
            rejected.frontend_identity().map(|f| f.id()),
            Some(current.id()),
            "{label}: rebound to the current frontend"
        );
        assert_eq!(
            fs::read(copy.join(FRONTEND_IDENTITY_RECORD)).unwrap(),
            record_of(current.id()),
            "{label}: store rebound"
        );
        drop(rejected);
        // The valid new generation publishes and a reopen equals the cold check.
        let reopened = restore(SOURCE, "d_main", &[], &copy, PROJECT).unwrap();
        assert_eq!(reopened.counters().get("restore_frontend_admitted"), 1, "{label}");
        assert_eq!(reopened.counters().get("restore_units_admitted"), 3, "{label}");
        assert_eq!(value(&reopened), cold_value, "{label}: reopen == cold");
        drop(reopened);
        fs::remove_dir_all(&copy).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

/// PLAN-1431 V-02 (1426 gap ②): the real restore gate refuses empty,
/// trailing-byte, newline-injected and malformed records by name.
#[test]
fn real_restore_gate_refuses_empty_trailing_and_injected_records() {
    let id = "a".repeat(64);
    let sum = checksum_of(&id);
    assert_named_rejections(vec![
        ("double-empty", b"\n\n".to_vec(), FrontendReject::EmptyIdentity),
        (
            "empty-id",
            format!("\n{sum}\n").into_bytes(),
            FrontendReject::EmptyIdentity,
        ),
        (
            "trailing-garbage",
            format!("{id}\n{sum}\njunk").into_bytes(),
            FrontendReject::TrailingBytes,
        ),
        (
            "trailing-newline",
            format!("{id}\n{sum}\n\n").into_bytes(),
            FrontendReject::TrailingBytes,
        ),
        (
            "newline-injection",
            format!("{id}\n{sum}\n{id}\n{sum}\n").into_bytes(),
            FrontendReject::TrailingBytes,
        ),
        (
            "no-terminator",
            format!("{id}\n{sum}").into_bytes(),
            FrontendReject::MalformedRecord,
        ),
        (
            "crlf",
            format!("{id}\r\n{sum}\r\n").into_bytes(),
            FrontendReject::MalformedRecord,
        ),
    ]);
}

/// PLAN-1431 V-02 (1426 gap ②): checksum forgery, another frontend's valid
/// record, a configuration (capability) switch and a generated-package (wire
/// schema) switch are refused by the REAL restore entry; the record a
/// persisted session writes is exactly the admitted shape.
#[test]
fn real_restore_gate_refuses_checksum_other_frontend_and_switches() {
    use ace_av::session::{restore_with_codec, FRONTEND_IDENTITY_RECORD};
    let dir = scratch("fe-switch");
    let store_dir = dir.join("store");
    let seed = warmup_persisted(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    let id = seed.frontend_identity().unwrap().id().to_string();
    drop(seed);
    // The persisted record is the exact two-line shape the gate admits.
    let record = fs::read(store_dir.join(FRONTEND_IDENTITY_RECORD)).unwrap();
    assert_eq!(record, record_of(&id));
    let mut lines = std::str::from_utf8(&record).unwrap().split('\n');
    assert_eq!(lines.next(), Some(id.as_str()));
    assert_eq!(lines.next(), Some(checksum_of(&id).as_str()));
    assert_eq!(lines.next(), Some(""));
    assert_eq!(lines.next(), None);
    let legacy = FrontendIdentity::current(&[], &WireCodec::LegacyAbc).unwrap();
    assert_eq!(legacy.id(), id.as_str());
    assert_eq!(
        FrontendRecord::Admitted,
        ace_av::session::admit_frontend_record(&record, &legacy)
    );
    // A store without any record is a legacy store: counted, never matched.
    let legacy_copy = dir.join("legacy");
    copy_store(&store_dir, &legacy_copy);
    fs::remove_file(legacy_copy.join(FRONTEND_IDENTITY_RECORD)).unwrap();
    let on_legacy = restore(SOURCE, "d_main", &[], &legacy_copy, PROJECT).unwrap();
    assert_eq!(on_legacy.counters().get("restore_frontend_record_absent"), 1);
    assert_eq!(on_legacy.counters().get("restore_frontend_admitted"), 0);
    drop(on_legacy);

    // Configuration and generated-package switches move the REAL identity.
    let caps = ["ac.runtime.text.v1".to_string()];
    let with_cap = FrontendIdentity::current(&caps, &WireCodec::LegacyAbc).unwrap();
    let compact_cap = FrontendIdentity::current(&caps, &WireCodec::CompactAbc).unwrap();
    assert_ne!(with_cap.id(), legacy.id());
    assert_ne!(compact_cap.id(), legacy.id());

    let other = "b".repeat(64);
    assert_named_rejections(vec![
        (
            "bad-checksum",
            format!("{id}\n{}\n", "0".repeat(64)).into_bytes(),
            FrontendReject::ChecksumMismatch,
        ),
        (
            "other-frontend",
            record_of(&other),
            FrontendReject::FrontendMismatch,
        ),
    ]);

    // Real configuration switch (capability set) against the persisted store.
    let cap_switch = restore(SOURCE, "d_main", &caps, &store_dir, PROJECT).unwrap();
    assert_eq!(
        cap_switch
            .counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    assert_eq!(cap_switch.counters().get("restore_units_admitted"), 0);
    assert_eq!(
        cap_switch.frontend_identity().map(|f| f.id()),
        Some(with_cap.id())
    );
    drop(cap_switch);
    // Real generated-package switch (ABC wire schema) on the rebound store.
    let wire_switch = restore_with_codec(SOURCE, "d_main", &caps, &store_dir, PROJECT, WireCodec::CompactAbc)
        .unwrap();
    assert_eq!(
        wire_switch
            .counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    assert_eq!(wire_switch.counters().get("restore_units_admitted"), 0);
    assert_eq!(
        wire_switch.frontend_identity().map(|f| f.id()),
        Some(compact_cap.id())
    );
    drop(wire_switch);
    // Switching back to the original configuration is refused once (the
    // store names the switched frontend), rebinds, and then warms again.
    let back = restore(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    assert_eq!(
        back.counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    drop(back);
    let warm = restore(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    assert_eq!(warm.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(warm.counters().get("restore_units_admitted"), 3);
    let cold = warmup(SOURCE, "d_main", &[]).unwrap();
    assert_eq!(value(&warm), value(&cold));
    drop((warm, cold));
    fs::remove_dir_all(dir).unwrap();
}

/// PLAN-1426 V-02 (real session, kept from the retired fixture-envelope
/// test): a cancelled publication preserves the last valid publication.
#[test]
fn cancelled_publish_keeps_last_valid_publication() {
    let dir = scratch("fe-cancel");
    let store_dir = dir.join("store");
    let mut session = warmup_persisted(SOURCE, "d_main", &[], &store_dir, PROJECT).unwrap();
    let rev_before = session.revision();
    let snap_before = session.current();
    assert_eq!(value(&session), 3);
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
    assert_eq!(value(&reopen(SOURCE, &store_dir)), 3);
    fs::remove_dir_all(dir).unwrap();
}
