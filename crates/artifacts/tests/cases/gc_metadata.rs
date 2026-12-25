//! Plan 823: terminal metadata cleanup must not remove recovery state.
use ace_artifacts::store::{run_gc, GcConfig, ManagedStore};

#[test]
fn gc_prunes_only_terminal_metadata_and_preserves_user_data() {
    let root = std::env::temp_dir().join(format!("plan823-gc-metadata-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let sentinel = root.join("user-sentinel");
    std::fs::write(&sentinel, b"keep").unwrap();
    let store = ManagedStore::open(&root.join("store")).unwrap();
    {
        let db = store.db();
        db.execute("INSERT INTO chunks(chunk_id,kind,size,state,created_epoch) VALUES ('chk0000000000000000000000000000000000000000000000000000000000000000',1,1,'deleted',0)", []).unwrap();
        db.execute("INSERT INTO chunks(chunk_id,kind,size,state,created_epoch) VALUES ('pending',1,1,'tombstoned',0)", []).unwrap();
        for phase in ["committed", "staging", "conflict", "aborted"] {
            db.execute(
                "INSERT INTO txns(txn_id,phase,detail,epoch) VALUES (?1,?1,'',0)",
                [phase],
            )
            .unwrap();
        }
    }
    let active = store.acquire_lease("active-control", 300, None).unwrap();
    let released = store.acquire_lease("released-control", 300, None).unwrap();
    released.release();
    assert!(run_gc(&store, GcConfig { high: 1, low: 0 }).unwrap().ran);
    {
        let db = store.db();
        let done: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM chunks WHERE chunk_id='chk0000000000000000000000000000000000000000000000000000000000000000'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let pending: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM chunks WHERE chunk_id='pending' AND state='tombstoned'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let committed: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM txns WHERE phase='committed'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let unfinished: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM txns WHERE phase IN ('staging','conflict','aborted')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!((done, pending, committed, unfinished), (0, 1, 0, 3));
        let active_rows: i64 = db
            .query_row("SELECT COUNT(*) FROM leases WHERE released=0", [], |r| {
                r.get(0)
            })
            .unwrap();
        let released_rows: i64 = db
            .query_row("SELECT COUNT(*) FROM leases WHERE released=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            (active_rows, released_rows),
            (1, 0),
            "GC retains a live lease and prunes released rows"
        );
    }
    assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep");
    drop(active);
    drop(store);
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[test]
fn gc_retains_busy_gate_and_retries_after_reader_release() {
    use ace_artifacts::store::FileGuard;
    let root = std::env::temp_dir().join(format!("plan823-gc-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let store = ManagedStore::open(&root.join("store")).unwrap();
    let id = format!("chk{}", "b".repeat(64));
    store.db().execute("INSERT INTO chunks(chunk_id,kind,size,state,created_epoch) VALUES (?1,1,1,'deleted',0)", [&id]).unwrap();
    let path = store.root.join("locks").join(format!("gate-{id}.lock"));
    let guard = FileGuard::try_lock(&path, false)
        .unwrap()
        .expect("held reader gate");
    run_gc(&store, GcConfig { high: 1, low: 0 }).unwrap();
    assert!(path.exists(), "busy lock name remains reachable");
    let count: i64 = store
        .db()
        .query_row(
            "SELECT COUNT(*) FROM chunks WHERE chunk_id=?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "busy metadata remains for retry");
    drop(guard);
    run_gc(&store, GcConfig { high: 1, low: 0 }).unwrap();
    assert!(!path.exists(), "quiescent lock is reclaimed");
    let count: i64 = store
        .db()
        .query_row(
            "SELECT COUNT(*) FROM chunks WHERE chunk_id=?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "terminal metadata is reclaimed after release");
    drop(store);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn gc_cascades_stay_fast_with_large_artifact_table() {
    use ace_artifacts::codec::ChunkKind;
    use ace_artifacts::identity::QueryKey;
    use ace_artifacts::store::PutRequest;
    use std::time::{Duration, Instant};

    let dir = std::env::temp_dir().join(format!(
        "gc-scale-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let store = ManagedStore::open(&dir).unwrap();
    for batch in 0..15usize {
        let reqs: Vec<PutRequest> = (0..100)
            .map(|k| {
                let i = batch * 100 + k;
                PutRequest {
                    layer: "A04",
                    key: QueryKey::new(ace_artifacts::schema::layer("A04").unwrap(), vec![("gc-scale".into(), i.to_string())]),
                    kind: ChunkKind::LayoutData,
                    payload: format!("chunk-{i}-").into_bytes().into_iter().cycle().take(4096).collect(),
                    edges: Vec::new(),
                    project: None,
                }
            })
            .collect();
        store.put_artifact_batch(reqs).unwrap();
    }
    let real_cids: Vec<String> = {
        let db = store.db();
        let mut stmt = db.prepare("SELECT chunk_id FROM chunks").unwrap();
        stmt.query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    };
    assert_eq!(real_cids.len(), 1500);
    {
        let db = store.db();
        let tx = db.unchecked_transaction().unwrap();
        for i in 0..26_000usize {
            let cid = &real_cids[i % real_cids.len()];
            tx.execute(
                "INSERT INTO artifacts(artifact_id,layer,key_hash,key_canonical,payload_chunk,created_epoch) VALUES (?1,'A08',?2,?2,?3,0)",
                rusqlite::params![format!("syn-artifact-{i}"), format!("syn-key-{i}"), cid],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }

    let t0 = Instant::now();
    let receipt = run_gc(&store, GcConfig { high: 1, low: 0 }).unwrap();
    let elapsed = t0.elapsed();
    eprintln!("gc_scale elapsed={elapsed:?} deleted_chunks={}", receipt.deleted_chunks);
    assert!(receipt.deleted_chunks >= 1000, "expected real chunks reclaimed: {receipt:?}");
    assert!(elapsed < Duration::from_secs(25), "GC cascade took too long: {elapsed:?}");

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
