//! PLAN-1007 T-C03 (AV): provider-owned, generation-bound, refcounted
//! read-only large buffer views (`ForeignView` / `ByteView`) on the AV
//! scheduler lane.
//!
//! Covers:
//! * 4 MiB payload (> 1 MiB `MAX_RUN_BYTES`) crossing `.wait` with zero
//!   payload copies and zero charge to `stubs.run_bytes()`;
//! * `view_slice` + `view_share` across tasks: owner stays alive until the
//!   last holder closes (`release_count == 0` -> `1`);
//! * explicit `view_materialize` (`to_bytes`): counted once, outlives
//!   closing the view, freed via `view_buf_free`;
//! * release-exactly-once on cancel/late completion, unclosed session
//!   teardown, and residency budget rejection (bytes + count);
//! * negative controls: closed access, double close, out-of-bounds read/slice,
//!   stale generation registration & access, and read-only write rejection.

use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::foreign_exec::{ForeignCallable, ForeignStub, ForeignStubTable};
use ace_av_core::{encode_abc, verify_mir};
use ace_foreign_contract::manual::{HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2};
use ace_foreign_contract::resource::{
    ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT,
};
use ace_foreign_contract::{
    Completion, FactsSource, FnFact, FnForm, ForeignView, InterfaceFacts, LaneKind, PortValue,
    ViewEvent, ViewReleaseReason, ViewResidencyBudget, FACTS_FORMAT,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const VIEW_SYMBOL: &str = "p1007_fetch_frame_v1";

fn manifest() -> ManualManifest {
    ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "p1007-view/1".into(),
        provider: "p1007_view".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: ace_foreign_contract::plan::TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "rust/p1007_view".into(),
            content_version: "c".repeat(16),
            source: FactsSource::Typed {
                id: "p1007-view/1".into(),
            },
            functions: vec![FnFact {
                completion: Some(Completion::EventView),
                symbol: VIEW_SYMBOL.into(),
                form: FnForm::Pure {
                    params: vec![LaneKind::I32],
                    ret: LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(ResourceSig {
                    format: RESOURCE_SIG_FORMAT.into(),
                    params: vec![ResKind::I32],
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
            source_name: "p1007_fetch_frame".into(),
            symbol: VIEW_SYMBOL.into(),
        }],
    }
}

fn authority(m: &ManualManifest) -> HostAuthority {
    HostAuthority {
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
    }
}

#[derive(Default)]
struct ProviderBuffers {
    next_owner: AtomicU64,
    buffers: Mutex<BTreeMap<u64, Vec<u8>>>,
    releases: Mutex<BTreeMap<u64, usize>>,
}

fn store() -> &'static ProviderBuffers {
    static STORE: OnceLock<ProviderBuffers> = OnceLock::new();
    STORE.get_or_init(|| ProviderBuffers {
        next_owner: AtomicU64::new(1),
        buffers: Mutex::new(BTreeMap::new()),
        releases: Mutex::new(BTreeMap::new()),
    })
}

unsafe extern "C" fn release_owner(owner: u64) {
    let mut rel = store().releases.lock().expect("releases");
    *rel.entry(owner).or_insert(0) += 1;
    store().buffers.lock().expect("buffers").remove(&owner);
}

fn alloc_owner_buffer(bytes: Vec<u8>) -> (u64, usize, u64) {
    let owner = store().next_owner.fetch_add(1, Ordering::Relaxed);
    let len = bytes.len() as u64;
    let mut bufs = store().buffers.lock().expect("buffers");
    bufs.insert(owner, bytes);
    let ptr = bufs.get(&owner).expect("inserted").as_ptr() as usize;
    (owner, ptr, len)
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

struct StartLog {
    entries: Mutex<Vec<(u64, i32)>>,
}

thread_local! {
    static LOG: std::cell::RefCell<Option<Arc<StartLog>>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "C" fn start_fetch_frame(_ctx: i64, port: u64, args: *const i32, argc: u8) -> i32 {
    let topic = if argc > 0 { *args } else { 0 };
    LOG.with(|slot| {
        slot.borrow()
            .as_ref()
            .expect("call fresh_table first")
            .entries
            .lock()
            .expect("entries")
            .push((port, topic));
    });
    0
}

fn fresh_table() -> ForeignStubTable {
    LOG.with_borrow_mut(|slot| {
        *slot = Some(Arc::new(StartLog {
            entries: Mutex::new(Vec::new()),
        }));
    });
    let m = manifest();
    let admitted = m.clone().admit(&authority(&m)).expect("admits");
    let decl = &admitted.source_declarations_ref()[0];
    let mut table = ForeignStubTable::new(1);
    table
        .insert(ForeignStub {
            provider: decl.provider.clone(),
            symbol: decl.function.symbol.clone(),
            content_version: decl.content_version.clone(),
            generation: 1,
            callable: ForeignCallable::Event {
                start: start_fetch_frame,
            },
            frame: false,
        })
        .expect("binds");
    table.views().enable_observation();
    table
}

fn wait_started(count: usize) -> u64 {
    let log = LOG.with(|slot| slot.borrow().as_ref().expect("log").clone());
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        {
            let guard = log.entries.lock().expect("entries");
            if guard.len() >= count {
                return guard[count - 1].0;
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "provider was not asked to start"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn compile_view_source(src: &str) -> ace_av_core::LoadedModule {
    let m = manifest();
    let admitted = m.clone().admit(&authority(&m)).expect("admits");
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        src,
        "p1007_view.at",
        &caps,
        &admitted,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "compile failed: {}",
            ds.iter()
                .map(|d| d.render("p1007_view.at", src))
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let mir = ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("lower");
    verify_mir(&mir).expect("mir");
    let flat = encode_abc(&mir).expect("encode").to_flat();
    let decoded = ace_av_core::decode_abc(&flat).expect("decode");
    let mut table = fresh_table();
    let _ = &mut table;
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &table).expect("admits")
}

fn run_with_table(
    src: &str,
    table: &mut ForeignStubTable,
    driver: impl FnOnce(
            Arc<ace_av_core::foreign_exec::CompletionPorts>,
            Arc<ace_av_core::foreign_exec::ForeignViewTable>,
        ) + Send
        + 'static,
) -> (ExecOutcome, String) {
    let saved_log = LOG.with(|slot| slot.borrow().clone());
    let loaded = compile_view_source(src);
    LOG.with_borrow_mut(|slot| *slot = saved_log);
    let log = LOG.with(|slot| slot.borrow().clone());
    let ports = table.completion_ports();
    let views = table.views();
    let handle = std::thread::spawn(move || {
        LOG.with_borrow_mut(|slot| *slot = log);
        driver(ports, views)
    });
    let mut console = ConsoleCapture::default();
    let cancel = Arc::new(CancelFlag::new(false));
    let grants: Vec<String> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.capability.clone())
        .chain([
            ace_foreign_contract::manual::SOURCE_CAP.to_string(),
            ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
            ace_av_core::platform_io::CAP_VIEW.to_string(),
        ])
        .collect();
    let (outcome, _) = execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        &cancel,
        &grants,
        &mut console,
        table,
    )
    .expect("authorized run");
    handle.join().expect("driver join");
    (
        outcome,
        String::from_utf8_lossy(&console.stdout).to_string(),
    )
}

#[test]
fn view_4mib_survives_await_zero_copy_and_releases_once() {
    let size = 4 * 1024 * 1024;
    let mut data = vec![0u8; size];
    data[0] = 0x11;
    data[1_234_567] = 0x7A;
    data[size - 1] = 0xFE;
    let (owner, ptr, len) = alloc_owner_buffer(data);
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(1)
    let v = f.wait
    print(view_len(v))
    print(view_at(v, 0))
    print(view_at(v, 1234567))
    print(view_at(v, 4194303))
    let s = view_slice(v, 1234566, 3)
    print(view_len(s))
    print(view_at(s, 1))
    view_close(s)
    view_close(v)
}
"#;
    let mut table = fresh_table();
    let (outcome, stdout) = run_with_table(src, &mut table, move |ports, views| {
        let port = wait_started(1);
        let view_id = views
            .register(
                ForeignView {
                    ptr: ptr as *const u8,
                    len,
                    owner,
                    generation: 1,
                },
                release_owner,
            )
            .expect("register 4 MiB view");
        ports.complete(port, PortValue::View(view_id));
    });
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "4194304\n17\n122\n254\n3\n122\n");
    assert_eq!(table.run_bytes(), 0, "no FFI copy byte charge");
    assert_eq!(table.views().materialized_count(), 0);
    assert_eq!(table.views().live_resident_bytes(), 0);
    assert_eq!(table.views().live_view_count(), 0);
    assert_eq!(release_count(owner), 1);
    assert!(table.views().events().contains(&ViewEvent::OwnerReleased {
        owner,
        reason: ViewReleaseReason::LastHolderClosed,
    }));
}

#[test]
fn view_shared_across_tasks_stays_alive_until_last_holder_closes() {
    let mut data = vec![0u8; 2048];
    data[42] = 99;
    data[2047] = 77;
    let (owner, ptr, len) = alloc_owner_buffer(data);
    let src = r#"task Reader {
    on {
        sv int -> {
            let a = view_at(sv, 42)
            let b = view_at(sv, 2047)
            view_close(sv)
            reply(a + b)
        }
    }
}
fn main() {
    let r = Task.spawn("Reader", 4)
    let f = p1007_fetch_frame(2)
    let v = f.wait
    let sv = view_share(v)
    // Main closes its own handle FIRST; Reader's shared handle keeps owner alive.
    view_close(v)
    let sum = r.ask(sv).wait
    print(sum)
}
"#;
    let mut table = fresh_table();
    let (outcome, stdout) = run_with_table(src, &mut table, move |ports, views| {
        let port = wait_started(1);
        let view_id = views
            .register(
                ForeignView {
                    ptr: ptr as *const u8,
                    len,
                    owner,
                    generation: 1,
                },
                release_owner,
            )
            .expect("register view");
        ports.complete(port, PortValue::View(view_id));
    });
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "176\n");
    assert_eq!(release_count(owner), 1);
    let events = table.views().events();
    let shared_idx = events
        .iter()
        .position(|e| matches!(e, ViewEvent::Shared { refcount: 2, .. }))
        .expect("Shared event recorded");
    let first_close_idx = events
        .iter()
        .position(|e| {
            matches!(
                e,
                ViewEvent::Closed {
                    remaining_refs: 1,
                    ..
                }
            )
        })
        .expect("first close kept refcount=1");
    let released_idx = events
        .iter()
        .position(|e| matches!(e, ViewEvent::OwnerReleased { .. }))
        .expect("OwnerReleased recorded");
    assert!(shared_idx < first_close_idx && first_close_idx < released_idx);
}

#[test]
fn view_explicit_materialization_counts_once_and_outlives_view_close() {
    let mut data = vec![0u8; 4 * 1024 * 1024];
    data[10] = 55;
    data[4_000_000] = 88;
    let (owner, ptr, len) = alloc_owner_buffer(data);
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(3)
    let v = f.wait
    let buf = view_materialize(v)
    // Closing the view releases the provider owner immediately, while the
    // explicit materialized buffer stays readable.
    view_close(v)
    print(view_buf_at(buf, 10))
    print(view_buf_at(buf, 4000000))
    view_buf_free(buf)
}
"#;
    let mut table = fresh_table();
    let (outcome, stdout) = run_with_table(src, &mut table, move |ports, views| {
        let port = wait_started(1);
        let view_id = views
            .register(
                ForeignView {
                    ptr: ptr as *const u8,
                    len,
                    owner,
                    generation: 1,
                },
                release_owner,
            )
            .expect("register view");
        ports.complete(port, PortValue::View(view_id));
    });
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "55\n88\n");
    assert_eq!(table.views().materialized_count(), 1);
    assert_eq!(table.views().materialized_bytes(), 4 * 1024 * 1024);
    assert_eq!(release_count(owner), 1);
}

#[test]
fn view_cancelled_or_late_port_completion_releases_owner_once() {
    let (owner, ptr, len) = alloc_owner_buffer(vec![1, 2, 3, 4]);
    let table = fresh_table();
    let ports = table.completion_ports();
    let views = table.views();
    views.enable_observation();

    let port = ports.register_event(VIEW_SYMBOL);
    assert!(ports.cancel(port));
    let view_id = views
        .register(
            ForeignView {
                ptr: ptr as *const u8,
                len,
                owner,
                generation: 1,
            },
            release_owner,
        )
        .expect("register view");
    let disp = ports.complete(port, PortValue::View(view_id));
    assert_eq!(disp, ace_foreign_contract::CompletionDisposition::DropLate);
    assert_eq!(release_count(owner), 1);
    assert_eq!(views.live_resident_bytes(), 0);
    assert_eq!(views.live_view_count(), 0);
    assert!(views.events().contains(&ViewEvent::OwnerReleased {
        owner,
        reason: ViewReleaseReason::Cancelled,
    }));
}

#[test]
fn view_teardown_releases_unclosed_owners_once() {
    let (owner, ptr, len) = alloc_owner_buffer(vec![7; 4096]);
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(4)
    let v = f.wait
    print(view_len(v))
    // Intentionally leak `v` without calling view_close.
}
"#;
    let mut table = fresh_table();
    let (outcome, stdout) = run_with_table(src, &mut table, move |ports, views| {
        let port = wait_started(1);
        let view_id = views
            .register(
                ForeignView {
                    ptr: ptr as *const u8,
                    len,
                    owner,
                    generation: 1,
                },
                release_owner,
            )
            .expect("register view");
        ports.complete(port, PortValue::View(view_id));
    });
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "4096\n");
    assert_eq!(release_count(owner), 0, "still live until teardown");
    table.views().teardown();
    assert_eq!(release_count(owner), 1);
    assert_eq!(table.views().live_resident_bytes(), 0);
    assert_eq!(table.views().live_view_count(), 0);
    assert!(table.views().events().contains(&ViewEvent::OwnerReleased {
        owner,
        reason: ViewReleaseReason::SessionTeardown,
    }));
    drop(table);
    assert_eq!(
        release_count(owner),
        1,
        "drop after teardown never double-frees"
    );
}

#[test]
fn view_budget_exceeded_rejects_and_releases_owner_once() {
    let table = fresh_table();
    let views = table.views();
    views.set_budget(ViewResidencyBudget {
        max_bytes: 1024,
        max_live_views: 2,
    });

    let (o_big, p_big, l_big) = alloc_owner_buffer(vec![0u8; 2048]);
    let err = views
        .register(
            ForeignView {
                ptr: p_big as *const u8,
                len: l_big,
                owner: o_big,
                generation: 1,
            },
            release_owner,
        )
        .unwrap_err();
    assert_eq!(err.code, "view.budget-bytes");
    assert_eq!(release_count(o_big), 1);

    let (o1, p1, l1) = alloc_owner_buffer(vec![1u8; 100]);
    let (o2, p2, l2) = alloc_owner_buffer(vec![2u8; 100]);
    let (o3, p3, l3) = alloc_owner_buffer(vec![3u8; 100]);
    let v1 = views
        .register(
            ForeignView {
                ptr: p1 as *const u8,
                len: l1,
                owner: o1,
                generation: 1,
            },
            release_owner,
        )
        .expect("v1");
    let v2 = views
        .register(
            ForeignView {
                ptr: p2 as *const u8,
                len: l2,
                owner: o2,
                generation: 1,
            },
            release_owner,
        )
        .expect("v2");
    let err_count = views
        .register(
            ForeignView {
                ptr: p3 as *const u8,
                len: l3,
                owner: o3,
                generation: 1,
            },
            release_owner,
        )
        .unwrap_err();
    assert_eq!(err_count.code, "view.budget-count");
    assert_eq!(release_count(o3), 1);

    views.close(v1).unwrap();
    views.close(v2).unwrap();
    assert_eq!(release_count(o1), 1);
    assert_eq!(release_count(o2), 1);
}

#[test]
fn view_negative_controls_closed_oob_stale_gen_and_readonly() {
    // 1. Direct view table negative controls (stale gen, read-only, double close, OOB).
    let mut table = fresh_table();
    let views = table.views();
    let (o_stale, p_stale, l_stale) = alloc_owner_buffer(vec![9u8; 16]);
    let err_stale = views
        .register(
            ForeignView {
                ptr: p_stale as *const u8,
                len: l_stale,
                owner: o_stale,
                generation: 99,
            },
            release_owner,
        )
        .unwrap_err();
    assert_eq!(err_stale.code, "view.stale-generation");
    assert_eq!(release_count(o_stale), 1);

    let (o_ro, p_ro, l_ro) = alloc_owner_buffer(vec![1, 2, 3, 4]);
    let vid = views
        .register(
            ForeignView {
                ptr: p_ro as *const u8,
                len: l_ro,
                owner: o_ro,
                generation: 1,
            },
            release_owner,
        )
        .expect("register");
    assert_eq!(views.reject_write(vid).unwrap_err().code, "view.read-only");
    assert_eq!(views.at(vid, 4).unwrap_err().code, "view.out-of-bounds");
    assert_eq!(
        views.slice(vid, 2, 3).unwrap_err().code,
        "view.out-of-bounds"
    );
    views.close(vid).expect("close");
    assert_eq!(views.close(vid).unwrap_err().code, "view.closed");
    assert_eq!(views.at(vid, 0).unwrap_err().code, "view.closed");
    assert_eq!(release_count(o_ro), 1);

    // 2. Generation bump invalidates live view and releases owner once.
    let (o_gen, p_gen, l_gen) = alloc_owner_buffer(vec![5u8; 8]);
    let vid_gen = views
        .register(
            ForeignView {
                ptr: p_gen as *const u8,
                len: l_gen,
                owner: o_gen,
                generation: 1,
            },
            release_owner,
        )
        .expect("register");
    table.bump_generation();
    assert_eq!(release_count(o_gen), 1);
    assert_eq!(
        views.at(vid_gen, 0).unwrap_err().code,
        "view.stale-generation"
    );

    // 3. Auto source negative controls: read after close & out-of-bounds read.
    let (o_closed, p_closed, l_closed) = alloc_owner_buffer(vec![10, 20, 30]);
    let src_closed = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(5)
    let v = f.wait
    view_close(v)
    print(view_at(v, 0))
}
"#;
    let mut t_closed = fresh_table();
    let (out_closed, _) = run_with_table(src_closed, &mut t_closed, move |ports, vs| {
        let port = wait_started(1);
        let v = vs
            .register(
                ForeignView {
                    ptr: p_closed as *const u8,
                    len: l_closed,
                    owner: o_closed,
                    generation: 1,
                },
                release_owner,
            )
            .expect("reg");
        ports.complete(port, PortValue::View(v));
    });
    match out_closed {
        ExecOutcome::Error { message, .. } => assert!(message.contains("view.closed"), "{message}"),
        other => panic!("expected view.closed error, got {other:?}"),
    }
    assert_eq!(release_count(o_closed), 1);

    let (o_oob, p_oob, l_oob) = alloc_owner_buffer(vec![10, 20, 30]);
    let src_oob = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(6)
    let v = f.wait
    print(view_at(v, 3))
}
"#;
    let mut t_oob = fresh_table();
    let (out_oob, _) = run_with_table(src_oob, &mut t_oob, move |ports, vs| {
        let port = wait_started(1);
        let v = vs
            .register(
                ForeignView {
                    ptr: p_oob as *const u8,
                    len: l_oob,
                    owner: o_oob,
                    generation: 1,
                },
                release_owner,
            )
            .expect("reg");
        ports.complete(port, PortValue::View(v));
    });
    match out_oob {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("view.out-of-bounds"), "{message}")
        }
        other => panic!("expected view.out-of-bounds error, got {other:?}"),
    }
    t_oob.views().teardown();
    assert_eq!(release_count(o_oob), 1);
}
