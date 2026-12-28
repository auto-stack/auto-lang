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
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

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
        "00010208070801|0001050506|same|11111111111111|0,1,0,0"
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
    assert_eq!(ace_av::session::admit_frontend_record(&record, &legacy), Ok(()));
    let _ = FrontendRecord::Admitted;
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

/// PLAN-1437 V-01: when `frontend-identity.env` is absent, the legacy
/// `restore` entry preserves PLAN-828/1431 compatibility (counts absent and
/// still warms 3 units), whereas `restore_strict` refuses BEFORE reading the
/// manifest or any cached unit, runs a persisted cold rebuild, heals the
/// identity record, and warms cleanly on the next strict reopen.
#[test]
fn strict_restore_refuses_absent_frontend_record_and_heals_on_reopen() {
    use ace_av::session::{
        restore_strict, restore_with_policy, FrontendRestorePolicy, FRONTEND_IDENTITY_RECORD,
    };
    let dir = scratch("strict-v01");
    let original = dir.join("original");
    drop(warmup_persisted(SOURCE, "d_main", &[], &original, PROJECT).unwrap());

    // Matched store warms identically under both compat and strict entries.
    let compat_ok = restore(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    assert_eq!(compat_ok.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(compat_ok.counters().get("restore_manifest_matched"), 1);
    assert_eq!(compat_ok.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&compat_ok), 3);
    drop(compat_ok);

    let strict_ok = restore_strict(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    assert_eq!(strict_ok.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(strict_ok.counters().get("restore_manifest_matched"), 1);
    assert_eq!(strict_ok.counters().get("restore_units_admitted"), 3);
    assert_eq!(strict_ok.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(strict_ok.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(value(&strict_ok), 3);
    drop(strict_ok);

    // Prepare isolated copies with `frontend-identity.env` removed.
    let compat_absent = dir.join("compat-absent");
    copy_store(&original, &compat_absent);
    fs::remove_file(compat_absent.join(FRONTEND_IDENTITY_RECORD)).unwrap();

    let strict_absent = dir.join("strict-absent");
    copy_store(&original, &strict_absent);
    fs::remove_file(strict_absent.join(FRONTEND_IDENTITY_RECORD)).unwrap();

    // Legacy compat path keeps per-unit warm admission when record is absent.
    let on_compat = restore(SOURCE, "d_main", &[], &compat_absent, PROJECT).unwrap();
    assert_eq!(on_compat.counters().get("restore_frontend_record_absent"), 1);
    assert_eq!(on_compat.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(on_compat.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(on_compat.counters().get("restore_manifest_matched"), 1);
    assert_eq!(on_compat.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&on_compat), 3);
    drop(on_compat);

    // Strict entry refuses absent frontend record before manifest or unit reads.
    let on_strict = restore_with_policy(
        SOURCE,
        "d_main",
        &[],
        &strict_absent,
        PROJECT,
        WireCodec::LegacyAbc,
        FrontendRestorePolicy::Strict,
    )
    .unwrap();
    assert_eq!(on_strict.counters().get("restore_frontend_record_absent"), 1);
    assert_eq!(on_strict.counters().get("restore_frontend_rejected:absent"), 1);
    assert_eq!(on_strict.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(on_strict.counters().get("restore_units_admitted"), 0);
    assert_eq!(on_strict.counters().get("restore_manifest_matched"), 0);
    assert_eq!(on_strict.counters().get("restore_manifest_absent"), 0);
    assert_eq!(on_strict.counters().get("restore_manifest_rejected"), 0);
    assert_eq!(value(&on_strict), 3);
    assert!(
        strict_absent.join(FRONTEND_IDENTITY_RECORD).is_file(),
        "strict cold rebuild must write a fresh frontend-identity.env"
    );
    drop(on_strict);

    // Next process reopen on healed store warms cleanly under strict policy.
    let reopened = restore_strict(SOURCE, "d_main", &[], &strict_absent, PROJECT).unwrap();
    assert_eq!(reopened.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(reopened.counters().get("restore_manifest_matched"), 1);
    assert_eq!(reopened.counters().get("restore_units_admitted"), 3);
    assert_eq!(reopened.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(reopened.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(value(&reopened), 3);
    drop(reopened);

    // Original store remains untouched and warm.
    let orig_check = restore_strict(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    assert_eq!(orig_check.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(orig_check.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&orig_check), 3);
    drop(orig_check);

    fs::remove_dir_all(dir).unwrap();
}

/// PLAN-1437 V-02: strict restore separates manifest-only absence (keeps
/// per-unit path when frontend record matches), double absence (refuses
/// missing frontend first), and corrupt / foreign / capability-switched /
/// codec-switched records (keeps exact named rejection reasons).
#[test]
fn strict_restore_distinguishes_manifest_absent_both_absent_and_corrupt_or_switched_records() {
    use ace_av::session::{
        restore_strict, restore_strict_with_codec, FRONTEND_IDENTITY_RECORD,
    };
    let dir = scratch("strict-v02");
    let original = dir.join("original");
    let seed = warmup_persisted(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    let id = seed.frontend_identity().unwrap().id().to_string();
    drop(seed);

    // 1. Manifest-only absent, frontend record intact -> per-unit warm path preserved.
    let manifest_only = dir.join("manifest-only");
    copy_store(&original, &manifest_only);
    {
        let st = open_store(&manifest_only).unwrap();
        let removed = st.remove_roots(PROJECT, "session-manifest").unwrap();
        assert!(removed >= 1);
    }
    let m_only = restore_strict(SOURCE, "d_main", &[], &manifest_only, PROJECT).unwrap();
    assert_eq!(m_only.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(m_only.counters().get("restore_manifest_absent"), 1);
    assert_eq!(m_only.counters().get("restore_units_admitted"), 3);
    assert_eq!(m_only.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(m_only.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(value(&m_only), 3);
    drop(m_only);

    // 2. Both frontend record and manifest roots absent -> strict refuses absent frontend FIRST.
    let both_absent = dir.join("both-absent");
    copy_store(&original, &both_absent);
    fs::remove_file(both_absent.join(FRONTEND_IDENTITY_RECORD)).unwrap();
    {
        let st = open_store(&both_absent).unwrap();
        let removed = st.remove_roots(PROJECT, "session-manifest").unwrap();
        assert!(removed >= 1);
    }
    let both = restore_strict(SOURCE, "d_main", &[], &both_absent, PROJECT).unwrap();
    assert_eq!(both.counters().get("restore_frontend_record_absent"), 1);
    assert_eq!(both.counters().get("restore_frontend_rejected:absent"), 1);
    assert_eq!(both.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(both.counters().get("restore_units_admitted"), 0);
    assert_eq!(both.counters().get("restore_manifest_absent"), 0);
    assert_eq!(both.counters().get("restore_manifest_matched"), 0);
    assert_eq!(value(&both), 3);
    drop(both);

    let both_reopen = restore_strict(SOURCE, "d_main", &[], &both_absent, PROJECT).unwrap();
    assert_eq!(both_reopen.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(both_reopen.counters().get("restore_manifest_matched"), 1);
    assert_eq!(both_reopen.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&both_reopen), 3);
    drop(both_reopen);

    // 3. Corrupt checksum keeps `checksum-mismatch` (never downgraded to absent).
    let bad_sum = dir.join("bad-checksum");
    copy_store(&original, &bad_sum);
    fs::write(
        bad_sum.join(FRONTEND_IDENTITY_RECORD),
        format!("{id}\n{}\n", "0".repeat(64)),
    )
    .unwrap();
    let s_bad = restore_strict(SOURCE, "d_main", &[], &bad_sum, PROJECT).unwrap();
    assert_eq!(
        s_bad
            .counters()
            .get("restore_frontend_rejected:checksum-mismatch"),
        1
    );
    assert_eq!(s_bad.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(s_bad.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(s_bad.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(s_bad.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&s_bad), 3);
    drop(s_bad);

    // 4. Valid record naming another frontend keeps `frontend-mismatch`.
    let other_dir = dir.join("other-frontend");
    copy_store(&original, &other_dir);
    let other = "b".repeat(64);
    fs::write(other_dir.join(FRONTEND_IDENTITY_RECORD), record_of(&other)).unwrap();
    let s_other = restore_strict(SOURCE, "d_main", &[], &other_dir, PROJECT).unwrap();
    assert_eq!(
        s_other
            .counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    assert_eq!(s_other.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(s_other.counters().get("restore_frontend_rejected:absent"), 0);
    assert_eq!(s_other.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(s_other.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&s_other), 3);
    drop(s_other);

    // 5. Capability switch and wire codec switch keep `frontend-mismatch`.
    let caps = ["ac.runtime.text.v1".to_string()];
    let cap_dir = dir.join("cap-switch");
    copy_store(&original, &cap_dir);
    let s_cap = restore_strict(SOURCE, "d_main", &caps, &cap_dir, PROJECT).unwrap();
    assert_eq!(
        s_cap
            .counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    assert_eq!(s_cap.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(s_cap.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(s_cap.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&s_cap), 3);
    drop(s_cap);

    let codec_dir = dir.join("codec-switch");
    copy_store(&original, &codec_dir);
    let s_codec = restore_strict_with_codec(
        SOURCE,
        "d_main",
        &[],
        &codec_dir,
        PROJECT,
        WireCodec::CompactAbc,
    )
    .unwrap();
    assert_eq!(
        s_codec
            .counters()
            .get("restore_frontend_rejected:frontend-mismatch"),
        1
    );
    assert_eq!(s_codec.counters().get("restore_frontend_record_absent"), 0);
    assert_eq!(s_codec.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(s_codec.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&s_codec), 3);
    drop(s_codec);

    fs::remove_dir_all(dir).unwrap();
}

/// PLAN-1437 V-03: a failing strict cold rebuild on an absent-identity store
/// returns an error without publishing `frontend-identity.env` and keeps the
/// original session untouched; restoring valid input still refuses stale
/// absence, heals cleanly, edits `b` to `4`, and reopens at `4` matching an
/// independent cold compile. Also verifies conflicting unit bytes under an
/// existing `A09` key fail closed without stamping `frontend-identity.env`.
#[test]
fn strict_restore_cold_failure_preserves_session_and_rejects_residue_then_edits_to_4() {
    use ace_av::cache::{abc_unit_key_with_codec, put_enveloped, EnvelopeIdentity};
    use ace_av::session::{restore_strict, FRONTEND_IDENTITY_RECORD};

    let dir = scratch("strict-v03");
    let original = dir.join("original");
    let live_orig = warmup_persisted(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    let owner = live_orig.current().code()[0]
        .unit()
        .module()
        .owner
        .module
        .clone();
    let b_cv = live_orig.resident_content_version("b").unwrap();
    assert_eq!(value(&live_orig), 3);

    // 1. Invalid source cold-build failure never publishes a valid identity record.
    let fail_copy = dir.join("fail-copy");
    copy_store(&original, &fail_copy);
    fs::remove_file(fail_copy.join(FRONTEND_IDENTITY_RECORD)).unwrap();
    let invalid_src =
        "fn b() int { return true }\nfn a() int { return b() }\nfn main() int { return a() }";
    let err = restore_strict(invalid_src, "d_main", &[], &fail_copy, PROJECT);
    assert!(err.is_err(), "invalid source must fail strict cold rebuild");
    assert!(
        !fail_copy.join(FRONTEND_IDENTITY_RECORD).exists(),
        "failed strict cold rebuild must not publish frontend-identity.env"
    );
    assert_eq!(value(&live_orig), 3, "original live session stays intact");

    // 2. Subsequent valid strict restore STILL refuses absent identity (no residue hit).
    let mut healed = restore_strict(SOURCE, "d_main", &[], &fail_copy, PROJECT).unwrap();
    assert_eq!(healed.counters().get("restore_frontend_record_absent"), 1);
    assert_eq!(healed.counters().get("restore_frontend_rejected:absent"), 1);
    assert_eq!(healed.counters().get("restore_frontend_admitted"), 0);
    assert_eq!(healed.counters().get("restore_units_admitted"), 0);
    assert_eq!(value(&healed), 3);

    // 3. Edit b from 3 to 4, verify live execution, reopen, and match independent cold build.
    let at = SOURCE.find('3').unwrap() as u64;
    let edit = healed.edit(at, at + 1, b"4".to_vec()).unwrap();
    assert!(edit.ok, "{edit:?}");
    let edited = SOURCE.replace('3', "4");
    assert_eq!(healed.src(), edited);
    assert_eq!(value(&healed), 4);
    drop(healed);

    let cold = warmup(&edited, "d_main", &[]).unwrap();
    assert_eq!(value(&cold), 4);
    let reopened = restore_strict(&edited, "d_main", &[], &fail_copy, PROJECT).unwrap();
    assert_eq!(reopened.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(reopened.counters().get("restore_manifest_matched"), 1);
    assert_eq!(reopened.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&reopened), value(&cold));
    drop((reopened, cold));

    // 4. Conflicting bytes under an existing A09 unit key fail closed on strict rebuild
    //    without stamping `frontend-identity.env`.
    let poisoned_copy = dir.join("poisoned-copy");
    fs::create_dir(&poisoned_copy).unwrap();
    {
        let st = open_store(&poisoned_copy).unwrap();
        let key = abc_unit_key_with_codec(
            &owner,
            "d_b",
            &b_cv,
            &caps_fingerprint(&[]),
            WireCodec::LegacyAbc.schema(),
        );
        let expect = EnvelopeIdentity::abc_bound(&owner, "d_b", &b_cv);
        put_enveloped(&st, &key, "A09", &expect, b"conflicting-old-unit", vec![], None).unwrap();
    }
    let conflict_err = restore_strict(SOURCE, "d_main", &[], &poisoned_copy, PROJECT)
        .err()
        .expect("expected conflicting unit refusal, got Ok");
    assert!(
        conflict_err.contains("conflicting cached unit"),
        "expected conflicting unit refusal, got {conflict_err}"
    );
    assert!(
        !poisoned_copy.join(FRONTEND_IDENTITY_RECORD).exists(),
        "conflicting unit refusal must not publish frontend-identity.env"
    );

    // Original store remains isolated and still returns 3.
    assert_eq!(value(&live_orig), 3);
    drop(live_orig);
    let orig_reopen = restore_strict(SOURCE, "d_main", &[], &original, PROJECT).unwrap();
    assert_eq!(orig_reopen.counters().get("restore_frontend_admitted"), 1);
    assert_eq!(orig_reopen.counters().get("restore_units_admitted"), 3);
    assert_eq!(value(&orig_reopen), 3);
    drop(orig_reopen);

    fs::remove_dir_all(dir).unwrap();
}

// ---------------------------------------------------------------------------
// PLAN-1453: independent-process restore of the persistent AV session.
// ---------------------------------------------------------------------------

const PROBE_ENV: &str = "PLAN1453_SESSION_PROBE";

fn probe_source(digit: &str) -> String {
    SOURCE.replacen('3', digit, 1)
}

/// Child entry. Without `PLAN1453_SESSION_PROBE` it is a standalone check
/// that a fresh persisted store warms under the strict entry. With the
/// variable set to `restore\t<store>\t<digit>\t<to>` or
/// `restore_edit\t<store>\t<digit>\t<to>` it performs that operation in
/// THIS process and reports the counters, the value and the edit outcome.
#[test]
fn child_process_restore_probe() {
    use ace_av::session::restore_strict;
    let spec = match std::env::var(PROBE_ENV) {
        Ok(spec) => spec,
        Err(_) => {
            let dir = scratch("probe-standalone");
            drop(warmup_persisted(SOURCE, "d_main", &[], &dir, PROJECT).unwrap());
            // Each session owns the journal until it drops, including on reopen.
            for _ in 0..2 {
                let session = restore_strict(SOURCE, "d_main", &[], &dir, PROJECT).unwrap();
                assert_eq!(session.counters().get("restore_frontend_admitted"), 1);
                assert_eq!(session.counters().get("restore_units_admitted"), 3);
                assert_eq!(value(&session), 3);
            }
            fs::remove_dir_all(&dir).unwrap();
            assert!(!dir.try_exists().unwrap());
            return;
        }
    };
    let fields: Vec<&str> = spec.split('\t').collect();
    assert_eq!(fields.len(), 4, "probe spec {spec}");
    let store = Path::new(fields[1]);
    let mut session = restore_strict(&probe_source(fields[2]), "d_main", &[], store, PROJECT)
        .unwrap_or_else(|e| panic!("probe restore: {e}"));
    let mut edit = String::from("-");
    if fields[0] == "restore_edit" {
        let at = session.src().find(fields[2]).unwrap() as u64;
        let out = session
            .edit(at, at + 1, fields[3].as_bytes().to_vec())
            .unwrap_or_else(|e| panic!("probe edit: {e}"));
        edit = format!("{}:{}", out.ok, out.install_set.join(","));
    }
    let val = value(&session);
    for (key, count) in session.counters().snapshot() {
        println!("PLAN1453\tcounter:{key}\t{count}");
    }
    println!("PLAN1453\tvalue\t{val}");
    println!("PLAN1453\tsrc\t{}", session.src());
    println!("PLAN1453\tedit\t{edit}");
}

/// Run `child_process_restore_probe` of this test binary in a NEW process
/// and return its report.
fn child_probe(spec: &str) -> BTreeMap<String, String> {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_process_restore_probe", "--nocapture"])
        .env(PROBE_ENV, spec)
        .output()
        .expect("spawn probe process");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(
        output.status.success(),
        "probe process failed: {:?}\n{}\n{}",
        output.status.code(),
        stdout,
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix("PLAN1453\t"))
        .map(|rest| {
            let (key, value) = rest.split_once('\t').expect("probe report field");
            (key.to_string(), value.to_string())
        })
        .collect()
}

fn probe_count(report: &BTreeMap<String, String>, counter: &str) -> u64 {
    report
        .get(&format!("counter:{counter}"))
        .map(|v| v.parse().expect("counter value"))
        .unwrap_or(0)
}

/// PLAN-1453 V-04: a deleted, foreign, corrupted or trailing frontend
/// identity record is refused by a NEW process under the strict entry with
/// the named reason and zero admitted units, the program still runs, and
/// the strict cold rebuild of that process lets the next process warm.
#[test]
fn v04_new_process_refuses_bad_identity_records_then_heals() {
    use ace_av::session::FRONTEND_IDENTITY_RECORD;
    let dir = scratch("p1453-v04");
    let original = dir.join("original");
    drop(warmup_persisted(SOURCE, "d_main", &[], &original, PROJECT).unwrap());
    let record = fs::read(original.join(FRONTEND_IDENTITY_RECORD)).unwrap();

    fn delete_record(store: &Path, _record: &[u8]) {
        fs::remove_file(store.join(FRONTEND_IDENTITY_RECORD)).unwrap();
    }
    fn foreign_record(store: &Path, _record: &[u8]) {
        fs::write(
            store.join(FRONTEND_IDENTITY_RECORD),
            record_of("plan1453-other-frontend"),
        )
        .unwrap();
    }
    fn corrupt_record(store: &Path, record: &[u8]) {
        let mut bytes = record.to_vec();
        let checksum_line = bytes.len() - 65;
        bytes[checksum_line] = if bytes[checksum_line] == b'0' {
            b'1'
        } else {
            b'0'
        };
        fs::write(store.join(FRONTEND_IDENTITY_RECORD), bytes).unwrap();
    }
    fn trailing_record(store: &Path, record: &[u8]) {
        let mut bytes = record.to_vec();
        bytes.push(b'\n');
        fs::write(store.join(FRONTEND_IDENTITY_RECORD), bytes).unwrap();
    }

    let cases: [(&str, fn(&Path, &[u8]), &str); 4] = [
        ("deleted", delete_record, "absent"),
        ("foreign", foreign_record, "frontend-mismatch"),
        ("corrupt", corrupt_record, "checksum-mismatch"),
        ("trailing", trailing_record, "trailing-bytes"),
    ];
    for (name, plant, reason) in cases {
        let store = dir.join(name);
        copy_store(&original, &store);
        plant(&store, &record);
        let refused = child_probe(&format!("restore\t{}\t3\t3", store.display()));
        assert_eq!(
            probe_count(&refused, &format!("restore_frontend_rejected:{reason}")),
            1,
            "{name}: {refused:?}"
        );
        assert_eq!(
            probe_count(&refused, "restore_frontend_admitted"),
            0,
            "{name}"
        );
        assert_eq!(probe_count(&refused, "restore_units_admitted"), 0, "{name}");
        assert_eq!(
            refused.get("value").map(String::as_str),
            Some("3"),
            "{name}: cold result"
        );
        // The refused process rebinds the store to the current frontend and
        // persists its cold rebuild; the next process warms.
        let healed = child_probe(&format!("restore\t{}\t3\t3", store.display()));
        assert_eq!(
            probe_count(&healed, "restore_frontend_admitted"),
            1,
            "{name}: {healed:?}"
        );
        assert_eq!(
            probe_count(&healed, "restore_manifest_matched"),
            1,
            "{name}"
        );
        assert_eq!(
            probe_count(&healed, "restore_units_admitted"),
            3,
            "{name}: {healed:?}"
        );
        assert_eq!(healed.get("value").map(String::as_str), Some("3"));
    }
    let untouched = child_probe(&format!("restore\t{}\t3\t3", original.display()));
    assert_eq!(probe_count(&untouched, "restore_units_admitted"), 3);
    fs::remove_dir_all(dir).unwrap();
}

/// PLAN-1453 V-05: a rejected edit and a cancelled or stale candidate never
/// replace the latest good publication; a NEW process observes that latest
/// good value with all units warm, and a session restored in a new process
/// edits again to the same value as an independent rebuild.
#[test]
fn v05_new_process_observes_latest_good_and_restored_edit_matches_rebuild() {
    let dir = scratch("p1453-v05");
    let store = dir.join("store");
    let mut session = warmup_persisted(SOURCE, "d_main", &[], &store, PROJECT).unwrap();
    let at = SOURCE.find('3').unwrap() as u64;
    let published = session.edit(at, at + 1, b"4".to_vec()).unwrap();
    assert!(published.ok, "{published:?}");

    // A bad edit keeps the last good snapshot.
    let bad = session.edit(at, at + 1, b"true".to_vec()).unwrap();
    assert!(!bad.ok);
    assert_eq!(value(&session), 4);
    // A candidate prepared on the current revision is stale once a newer
    // edit is committed; committing it is refused and changes nothing.
    let stale = session
        .prepare_edit(at, at + 1, b"5".to_vec())
        .expect("prepare_edit transport")
        .expect("candidate prepares");
    let newer = session.edit(at, at + 1, b"6".to_vec()).unwrap();
    assert!(newer.ok, "{newer:?}");
    let refused = session.commit(stale);
    assert!(!refused.ok, "stale candidate must be refused");
    assert_eq!(value(&session), 6);
    // A cancelled candidate is not published either.
    let prepared = session
        .prepare_edit(at, at + 1, b"7".to_vec())
        .expect("prepare_edit transport")
        .expect("candidate prepares");
    let cancelled = session.cancel_prepared(prepared);
    assert!(!cancelled.ok);
    assert_eq!(value(&session), 6);
    assert_eq!(session.src(), probe_source("6"));
    drop(session);

    // An independent process observes the latest good publication.
    let observed = child_probe(&format!("restore\t{}\t6\t6", store.display()));
    assert_eq!(observed.get("value").map(String::as_str), Some("6"));
    assert_eq!(probe_count(&observed, "restore_frontend_admitted"), 1);
    assert_eq!(probe_count(&observed, "restore_manifest_matched"), 1);
    assert_eq!(
        probe_count(&observed, "restore_units_admitted"),
        3,
        "{observed:?}"
    );

    // A session restored in another process edits again; the result equals
    // an independent cold rebuild and the edit is persisted for the next one.
    let edited = child_probe(&format!("restore_edit\t{}\t6\t9", store.display()));
    assert_eq!(
        edited.get("edit").map(String::as_str),
        Some("true:d_b"),
        "{edited:?}"
    );
    assert_eq!(edited.get("value").map(String::as_str), Some("9"));
    let rebuilt = warmup(&probe_source("9"), "d_main", &[]).unwrap();
    assert_eq!(value(&rebuilt), 9);
    assert_eq!(value(&reopen(&probe_source("9"), &store)), 9);
    fs::remove_dir_all(dir).unwrap();
}
