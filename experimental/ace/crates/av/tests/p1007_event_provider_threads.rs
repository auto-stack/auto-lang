//! PLAN-1007 T-C02 (AV): provider-thread event completion (`AceEventHostCtx` /
//! `ace_port_complete`), bounded subscription queues (`DropOldest` / `DropNewest`),
//! late-session safety, and preservation of cross-thread sync callback rejection.

use ace_av_core::foreign_exec::{
    ace_port_complete, ForeignCallable, ForeignStub, ForeignStubTable,
};
use ace_foreign_contract::manual::{HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2};
use ace_foreign_contract::resource::{
    ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT,
};
use ace_foreign_contract::{
    AceEventHostCtx, FactsSource, FnFact, FnForm, ForeignView, InterfaceFacts, LaneKind, PortValue,
    SubOverflowPolicy, ViewEvent, ViewReleaseReason, DISPOSITION_DROP_LATE,
    DISPOSITION_INVALID_CTX, DISPOSITION_PUBLISH, EVENT_KIND_I32, FACTS_FORMAT, SUB_PUSH_CLOSED,
    SUB_PUSH_DROPPED_CANCELLED, SUB_PUSH_DROPPED_NEWEST, SUB_PUSH_ENQUEUED,
    SUB_PUSH_EVICTED_OLDEST, SUB_PUSH_UNKNOWN,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Default)]
struct OwnerStore {
    next_owner: AtomicU64,
    buffers: Mutex<BTreeMap<u64, Vec<u8>>>,
    releases: Mutex<BTreeMap<u64, usize>>,
}

fn store() -> &'static OwnerStore {
    static STORE: OnceLock<OwnerStore> = OnceLock::new();
    STORE.get_or_init(OwnerStore::default)
}

fn alloc_owner(bytes: Vec<u8>) -> (u64, *const u8, u64) {
    let owner = store().next_owner.fetch_add(1, Ordering::Relaxed) + 1;
    let len = bytes.len() as u64;
    let mut bufs = store().buffers.lock().expect("buffers");
    bufs.insert(owner, bytes);
    let ptr = bufs.get(&owner).expect("inserted").as_ptr();
    (owner, ptr, len)
}

unsafe extern "C" fn release_owner(owner: u64) {
    *store()
        .releases
        .lock()
        .expect("releases")
        .entry(owner)
        .or_insert(0) += 1;
    store().buffers.lock().expect("buffers").remove(&owner);
}

fn release_count(owner: u64) -> usize {
    store()
        .releases
        .lock()
        .expect("releases")
        .get(&owner)
        .copied()
        .unwrap_or(0)
}

fn callback_manifest() -> (ManualManifest, ace_foreign_contract::manual::SourceDecl) {
    let m = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "p1007-cb-neg/1".into(),
        provider: "p1007_cb_neg".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: ace_foreign_contract::plan::TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "rust/p1007_cb_neg".into(),
            content_version: "c".repeat(16),
            source: FactsSource::Typed {
                id: "p1007-cb-neg/1".into(),
            },
            functions: vec![FnFact {
                completion: None,
                symbol: "p1007_cb_invoke_v1".into(),
                form: FnForm::Pure {
                    params: vec![LaneKind::I32, LaneKind::I32],
                    ret: LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(ResourceSig {
                    format: RESOURCE_SIG_FORMAT.into(),
                    params: vec![ResKind::Callback { ctx: true }, ResKind::I32, ResKind::I32],
                    form: ResourceForm::Pure { ret: ResOut::I32 },
                    atomic: false,
                    noescape: true,
                    typed_peer: false,
                    wide_scalars: false,
                    owned_bytes: false,
                    repr_c: false,
                    typed_handles: false,
                    structured_error: None,
                    general_callbacks: false,
                    typed_slices: false,
                    async_completion: false,
                }),
            }],
            effects: vec!["checked".into()],
            capabilities: vec![
                ace_foreign_contract::manual::SOURCE_CAP.into(),
                ace_foreign_contract::resource::RESOURCE_CAP.into(),
            ],
        },
        declarations: vec![ManualDecl {
            context_symbol: None,
            source_name: "p1007_cb_invoke".into(),
            symbol: "p1007_cb_invoke_v1".into(),
        }],
    };
    let auth = HostAuthority {
        review_id: m.review_id.clone(),
        contract_digest: m.contract_digest().unwrap(),
        provider: m.provider.clone(),
        provider_digest: "d".repeat(64),
        header_digest: m.header_digest.clone(),
        physical_table_digest: m.physical_table_digest.clone(),
        target: m.target.clone(),
        capabilities: m.facts.capabilities.iter().cloned().collect(),
        available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
        binding_generation: 1,
    };
    let admitted = m.clone().admit(&auth).expect("admits");
    let decl = admitted.source_declarations_ref()[0].clone();
    (m, decl)
}

#[test]
fn cross_thread_sync_callback_bridge_remains_rejected() {
    static OFF_THREAD_RET: AtomicU64 = AtomicU64::new(0);

    unsafe extern "C" fn provider_spawns_callback_thread(
        cb: extern "C" fn(i64, i64) -> i64,
        ctx: i64,
        item: i32,
    ) -> i32 {
        let on_executor = cb(ctx, i64::from(item));
        let spawned_val = std::thread::spawn(move || cb(ctx, i64::from(item)))
            .join()
            .expect("join thread");
        OFF_THREAD_RET.store(spawned_val as u64, Ordering::SeqCst);
        on_executor as i32
    }

    let (_, decl) = callback_manifest();
    let mut table = ForeignStubTable::new(1);
    table
        .insert(ForeignStub {
            provider: decl.provider.clone(),
            symbol: decl.function.symbol.clone(),
            content_version: decl.content_version.clone(),
            generation: 1,
            callable: ForeignCallable::Callback(provider_spawns_callback_thread),
            frame: false,
        })
        .expect("binds callback stub");

    let cb_calls = Arc::new(AtomicUsize::new(0));
    let cb_calls_inner = Arc::clone(&cb_calls);
    let dispatch = table
        .dispatch_callback(&decl, 10, 32, move |c, x| {
            cb_calls_inner.fetch_add(1, Ordering::SeqCst);
            Some(c + x)
        })
        .expect("dispatch completes");
    assert_eq!(
        dispatch,
        ace_av_core::foreign_exec::ForeignDispatch::PureI32(42)
    );
    assert_eq!(
        cb_calls.load(Ordering::SeqCst),
        1,
        "Auto callback ran on executor thread only, never on spawned provider thread"
    );
    assert_eq!(
        OFF_THREAD_RET.load(Ordering::SeqCst) as i64,
        i64::MIN,
        "cross-thread sync callback invocation must return i64::MIN rejection"
    );
}

#[test]
fn late_completions_after_table_drop_fail_safely_and_release_view_once() {
    let table = ForeignStubTable::new(1);
    let ctx_ptr = table.event_host_ctx();
    let ports = table.completion_ports();
    let subs = table.subscriptions();
    let sub_id = subs.open(2, SubOverflowPolicy::DropOldest);
    let port = ports.register_event("p1007_late_v1");

    let host = unsafe { ace_foreign_contract::validate_event_host_ctx(ctx_ptr) }
        .expect("live host ctx is valid");
    assert_eq!(host.host_id, unsafe {
        ace_foreign_contract::validate_event_host_ctx(ctx_ptr)
            .unwrap()
            .host_id
    });

    drop(table);

    let d1 = ace_port_complete(ctx_ptr, port, EVENT_KIND_I32, 99);
    assert_eq!(d1, DISPOSITION_DROP_LATE);

    let (owner_cv, ptr_cv, len_cv) = alloc_owner(vec![1u8, 2, 3]);
    let d2 = unsafe {
        (host.complete_view)(
            host.host_id,
            port,
            ptr_cv,
            len_cv,
            owner_cv,
            1,
            release_owner,
        )
    };
    assert_eq!(d2, DISPOSITION_DROP_LATE);
    assert_eq!(release_count(owner_cv), 1);

    let (owner_sv, ptr_sv, len_sv) = alloc_owner(vec![4u8, 5, 6]);
    let d3 = unsafe {
        (host.sub_push_view)(
            host.host_id,
            sub_id,
            ptr_sv,
            len_sv,
            owner_sv,
            1,
            release_owner,
        )
    };
    assert_eq!(d3, SUB_PUSH_CLOSED);
    assert_eq!(release_count(owner_sv), 1);
}

#[test]
fn bounded_subscription_drop_oldest_evicts_and_releases_once() {
    let table = ForeignStubTable::new(1);
    let views = table.views();
    views.enable_observation();
    let ports = table.completion_ports();
    let subs = table.subscriptions();
    let sub_id = subs.open(2, SubOverflowPolicy::DropOldest);
    assert_ne!(sub_id, 0);

    let o1 = alloc_owner(vec![11; 16]);
    let o2 = alloc_owner(vec![22; 16]);
    let o3 = alloc_owner(vec![33; 16]);
    let o4 = alloc_owner(vec![44; 16]);

    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o1.1,
                len: o1.2,
                owner: o1.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_ENQUEUED
    );
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o2.1,
                len: o2.2,
                owner: o2.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_ENQUEUED
    );
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o3.1,
                len: o3.2,
                owner: o3.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_EVICTED_OLDEST
    );
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o4.1,
                len: o4.2,
                owner: o4.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_EVICTED_OLDEST
    );

    assert_eq!(subs.dropped_count(sub_id), Some(2));
    assert_eq!(subs.queue_len(sub_id), Some(2));
    assert_eq!(release_count(o1.0), 1);
    assert_eq!(release_count(o2.0), 1);
    assert_eq!(release_count(o3.0), 0);
    assert_eq!(release_count(o4.0), 0);

    assert!(views.events().contains(&ViewEvent::OwnerReleased {
        owner: o1.0,
        reason: ViewReleaseReason::DroppedOverflow,
    }));

    let p3 = ports.register_event("sub_recv");
    assert_eq!(subs.recv_bind(sub_id, p3, &ports), 0);
    let PortValue::View(v3) = ports.take_event(p3).expect("view 3 delivered") else {
        panic!("expected PortValue::View");
    };
    assert_eq!(views.at(v3, 0).unwrap(), 33);
    views.close(v3).unwrap();
    assert_eq!(release_count(o3.0), 1);

    let p4 = ports.register_event("sub_recv");
    assert_eq!(subs.recv_bind(sub_id, p4, &ports), 0);
    let PortValue::View(v4) = ports.take_event(p4).expect("view 4 delivered") else {
        panic!("expected PortValue::View");
    };
    assert_eq!(views.at(v4, 0).unwrap(), 44);
    views.close(v4).unwrap();
    assert_eq!(release_count(o4.0), 1);
}

#[test]
fn bounded_subscription_drop_newest_and_cancel_race_release_once() {
    let mut table = ForeignStubTable::new(1);
    let views = table.views();
    let ports = table.completion_ports();
    let subs = table.subscriptions();
    let sub_id = subs.open(2, SubOverflowPolicy::DropNewest);

    let o1 = alloc_owner(vec![1; 8]);
    let o2 = alloc_owner(vec![2; 8]);
    let o3 = alloc_owner(vec![3; 8]);
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o1.1,
                len: o1.2,
                owner: o1.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_ENQUEUED
    );
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o2.1,
                len: o2.2,
                owner: o2.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_ENQUEUED
    );
    assert_eq!(
        subs.push_view(
            sub_id,
            ForeignView {
                ptr: o3.1,
                len: o3.2,
                owner: o3.0,
                generation: 1
            },
            release_owner,
            &views,
            &ports
        ),
        SUB_PUSH_DROPPED_NEWEST
    );
    assert_eq!(release_count(o3.0), 1);
    assert_eq!(subs.dropped_count(sub_id), Some(1));

    // Generation bump drains remaining buffered views cleanly.
    table.bump_generation();
    assert_eq!(release_count(o1.0), 1);
    assert_eq!(release_count(o2.0), 1);

    // Cancel race: waiter binds and cancels before provider pushes.
    let sub2 = subs.open(2, SubOverflowPolicy::DropOldest);
    let pw = ports.register_event("sub_recv_wait");
    assert_eq!(subs.recv_bind(sub2, pw, &ports), 0);
    assert!(ports.cancel(pw));
    let o4 = alloc_owner(vec![9; 8]);
    let rc = subs.push_view(
        sub2,
        ForeignView {
            ptr: o4.1,
            len: o4.2,
            owner: o4.0,
            generation: table.generation(),
        },
        release_owner,
        &views,
        &ports,
    );
    assert_eq!(rc, SUB_PUSH_DROPPED_CANCELLED);
    assert_eq!(release_count(o4.0), 1);

    assert_eq!(subs.push_i32(999_999, 1, &ports, &views), SUB_PUSH_UNKNOWN);
}

#[test]
fn invalid_and_corrupted_host_ctx_rejected() {
    assert_eq!(
        ace_port_complete(0, 1, EVENT_KIND_I32, 7),
        DISPOSITION_INVALID_CTX
    );
    assert_eq!(
        ace_port_complete(8, 1, EVENT_KIND_I32, 7),
        DISPOSITION_INVALID_CTX
    );

    unsafe extern "C" fn noop_complete(_: u64, _: u64, _: u8, _: i32) -> i32 {
        DISPOSITION_PUBLISH
    }
    unsafe extern "C" fn noop_cv(
        _: u64,
        _: u64,
        _: *const u8,
        _: u64,
        _: u64,
        _: u64,
        _: ace_foreign_contract::ViewReleaseFn,
    ) -> i32 {
        DISPOSITION_PUBLISH
    }
    unsafe extern "C" fn noop_open(_: u64, _: u32, _: u8) -> u64 {
        0
    }
    unsafe extern "C" fn noop_push_i32(_: u64, _: u64, _: i32) -> i32 {
        0
    }
    unsafe extern "C" fn noop_push_v(
        _: u64,
        _: u64,
        _: *const u8,
        _: u64,
        _: u64,
        _: u64,
        _: ace_foreign_contract::ViewReleaseFn,
    ) -> i32 {
        0
    }
    unsafe extern "C" fn noop_rb(_: u64, _: u64, _: u64) -> i32 {
        0
    }
    unsafe extern "C" fn noop_close(_: u64, _: u64) -> i32 {
        0
    }
    let bad = AceEventHostCtx {
        magic: 0x1111_2222_3333_4444,
        version: 1,
        _reserved: 0,
        host_id: 1,
        complete: noop_complete,
        complete_view: noop_cv,
        sub_open: noop_open,
        sub_push_i32: noop_push_i32,
        sub_push_view: noop_push_v,
        sub_recv_bind: noop_rb,
        sub_close: noop_close,
    };
    let bad_ptr = &bad as *const AceEventHostCtx as i64;
    assert_eq!(
        ace_port_complete(bad_ptr, 1, EVENT_KIND_I32, 7),
        DISPOSITION_INVALID_CTX
    );
}
