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
