//! PLAN-1007 T-C03 (A2R parity): provider-owned, generation-bound,
//! refcounted read-only large buffer views (`ForeignView` / `ByteView`)
//! compiled through `ace-a2x-rust` and executed as native `rustc` binaries.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_collections_file_set, canonical_execution_config, lower_collections_program,
};
use ace_core::source::adapter::compile_scheduler_source_with_foreign;
use ace_foreign_contract::manual::{
    AdmittedForeign, HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2,
};
use ace_foreign_contract::resource::{
    ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT,
};
use ace_foreign_contract::{
    Completion, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const VIEW_SYMBOL: &str = "p1007_fetch_frame_v1";
static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

struct Scope(PathBuf);
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_scope(tag: &str) -> Scope {
    let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "p1007_view_a2r_{tag}_{}_{}",
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    Scope(dir)
}

fn admitted_manifest() -> AdmittedForeign {
    let m = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "p1007-view-a2r/1".into(),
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
                id: "p1007-view-a2r/1".into(),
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
    m.admit(&auth).expect("admits")
}

fn compile_and_run_a2r(
    tag: &str,
    src: &str,
    provider_impl_rs: &str,
    custom_main_rs: Option<&str>,
) -> (Option<i32>, String, String) {
    let scope = temp_scope(tag);
    let admitted = admitted_manifest();
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
    ];
    let compiled =
        compile_scheduler_source_with_foreign(src, "p1007_view_a2r.at", &caps, &admitted)
            .unwrap_or_else(|ds| {
                panic!(
                    "compile failed: {}",
                    ds.iter()
                        .map(|d| d.render("p1007_view_a2r.at", src))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            });
    let view = SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = lower_collections_program(&view, "main").expect("lower_collections_program");
    let cfg = canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_view_a2r_sha",
        &cfg,
        "main",
    );
    write_compile_and_run(&scope.0, &fs.files, provider_impl_rs, custom_main_rs)
}

fn write_compile_and_run(
    dir: &Path,
    files: &[(String, String)],
    provider_impl_rs: &str,
    custom_main_rs: Option<&str>,
) -> (Option<i32>, String, String) {
    for (name, content) in files {
        if name == "main.rs" {
            let base = custom_main_rs.unwrap_or(content.as_str());
            let mut full_main = String::new();
            full_main.push_str(base);
            full_main.push_str("\nmod provider_impl {\n");
            full_main.push_str(provider_impl_rs);
            full_main.push_str("\n}\n");
            std::fs::write(dir.join(name), full_main).expect("write main.rs");
        } else {
            std::fs::write(dir.join(name), content).expect("write fileset file");
        }
    }
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let exe = dir.join("p1007_view_a2r_test.exe");
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(dir);
    let compiled = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        compiled.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&exe)
        .current_dir(dir)
        .output()
        .expect("run compiled binary");
    (
        run.status.code(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

/// 4 MiB payload across `.wait`, `view_slice`, `view_share` across tasks,
/// explicit `view_materialize` + `view_buf_at` + `view_buf_free`, and
/// release-exactly-once when the last holder closes.
#[test]
fn a2r_view_4mib_across_wait_slice_share_materialize_and_release_once() {
    let src = r#"task Reader {
    on {
        sv int -> {
            let a = view_at(sv, 1234567)
            let b = view_at(sv, 4194303)
            view_close(sv)
            reply(a + b)
        }
    }
}
fn main() {
    let r = Task.spawn("Reader", 4)
    let f = p1007_fetch_frame(1)
    let v = f.wait
    print(view_len(v))
    let s = view_slice(v, 1234566, 3)
    print(view_at(s, 1))
    view_close(s)
    let sv = view_share(v)
    let buf = view_materialize(v)
    view_close(v)
    let sum = r.ask(sv).wait
    print(sum)
    print(view_buf_at(buf, 0))
    view_buf_free(buf)
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{
        a2x_sched_event_complete_view, a2x_view_register, a2x_view_stats, A2xEventDisposition,
        A2xForeignView,
    };
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};

    static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
    pub static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);
    static BUFFERS: OnceLock<Mutex<BTreeMap<u64, Vec<u8>>>> = OnceLock::new();

    fn bufs() -> &'static Mutex<BTreeMap<u64, Vec<u8>>> {
        BUFFERS.get_or_init(|| Mutex::new(BTreeMap::new()))
    }

    unsafe extern "C" fn release_owner(owner: u64) {
        RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
        bufs().lock().unwrap().remove(&owner);
    }

    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_frame_v1(
        _ctx: i64,
        port: u64,
        _args: *const i32,
        _argc: u8,
    ) -> i32 {
        std::thread::spawn(move || {
            let size = 4 * 1024 * 1024;
            let mut data = vec![0u8; size];
            data[0] = 0x11;
            data[1_234_567] = 100;
            data[size - 1] = 50;
            let owner = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
            let mut guard = bufs().lock().unwrap();
            guard.insert(owner, data);
            let ptr = guard.get(&owner).unwrap().as_ptr();
            drop(guard);
            let vid = a2x_view_register(
                A2xForeignView {
                    ptr,
                    len: size as u64,
                    owner,
                    generation: 1,
                },
                release_owner,
            )
            .expect("register view");
            assert_eq!(
                a2x_sched_event_complete_view(port, vid),
                A2xEventDisposition::Publish
            );
        });
        0
    }

    pub fn assert_final_state() {
        let (live_bytes, live_views, mat_count, mat_bytes) = a2x_view_stats();
        assert_eq!(live_bytes, 0);
        assert_eq!(live_views, 0);
        assert_eq!(mat_count, 1);
        assert_eq!(mat_bytes, 4 * 1024 * 1024);
        assert_eq!(RELEASE_COUNT.load(Ordering::SeqCst), 1);
    }
"#;
    let custom_main = r#"
mod a2x_runtime;
mod generated;

fn main() {
    let outcome = generated::fn_main();
    a2x_runtime::a2x_sched_drain();
    assert!(outcome.is_ok(), "unexpected error: {:?}", outcome);
    provider_impl::assert_final_state();
}
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("e2e_4mib", src, provider, Some(custom_main));
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "4194304\n100\n150\n17\n", "stderr={stderr}");
}

/// Cancelled/late `a2x_sched_event_complete_view` releases owner once, and
/// unclosed live views release once on `a2x_sched_drain()`.
#[test]
fn a2r_view_late_completion_and_drain_teardown_release_once() {
    let src = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(1)
    let v = f.wait
    print(view_len(v))
    // Intentionally leave `v` open until a2x_sched_drain().
}
"#;
    let provider = r#"
    use crate::a2x_runtime::{
        a2x_sched_cancel_event, a2x_sched_event_complete_view, a2x_view_register, a2x_view_stats,
        A2xEventDisposition, A2xForeignView,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub static REL_DRAIN: AtomicUsize = AtomicUsize::new(0);
    pub static REL_LATE: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn rel_drain(_owner: u64) {
        REL_DRAIN.fetch_add(1, Ordering::SeqCst);
    }
    unsafe extern "C" fn rel_late(_owner: u64) {
        REL_LATE.fetch_add(1, Ordering::SeqCst);
    }

    static BUF: [u8; 64] = [7u8; 64];

    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_frame_v1(
        _ctx: i64,
        port: u64,
        _args: *const i32,
        _argc: u8,
    ) -> i32 {
        // Test late completion on a fresh cancelled port inside a single run:
        // port 999999 is unknown; also exercise cancel + complete_view via
        // helper call in `main`.
        let vid = a2x_view_register(
            A2xForeignView {
                ptr: BUF.as_ptr(),
                len: BUF.len() as u64,
                owner: 1,
                generation: 1,
            },
            rel_drain,
        )
        .expect("register drain view");
        assert_eq!(
            a2x_sched_event_complete_view(port, vid),
            A2xEventDisposition::Publish
        );
        0
    }

    pub fn verify_drain_and_late() {
        // Unclosed view was released once by a2x_sched_drain().
        assert_eq!(REL_DRAIN.load(Ordering::SeqCst), 1);
        let (live_bytes, live_views, _, _) = a2x_view_stats();
        assert_eq!(live_bytes, 0);
        assert_eq!(live_views, 0);

        // After drain, generation is 2: register at gen 2 and complete an
        // unknown/gen-1 port -> DropLate/UnknownPort closes view and releases once.
        a2x_sched_cancel_event(0);
        let vid_late = a2x_view_register(
            A2xForeignView {
                ptr: BUF.as_ptr(),
                len: BUF.len() as u64,
                owner: 2,
                generation: 2,
            },
            rel_late,
        )
        .expect("register gen 2 view");
        assert_eq!(
            a2x_sched_event_complete_view((1u64 << 32) | 1, vid_late),
            A2xEventDisposition::DropLate
        );
        assert_eq!(REL_LATE.load(Ordering::SeqCst), 1);
    }
"#;
    let custom_main = r#"
mod a2x_runtime;
mod generated;

fn main() {
    let outcome = generated::fn_main();
    assert!(outcome.is_ok(), "{:?}", outcome);
    assert_eq!(provider_impl::REL_DRAIN.load(std::sync::atomic::Ordering::SeqCst), 0);
    a2x_runtime::a2x_sched_drain();
    provider_impl::verify_drain_and_late();
}
"#;
    let (code, stdout, stderr) =
        compile_and_run_a2r("drain_late", src, provider, Some(custom_main));
    assert_eq!(code, Some(0), "stderr={stderr}");
    assert_eq!(stdout, "64\n", "stderr={stderr}");
}

/// Negative controls on A2R: closed access, OOB, budget rejection, stale
/// generation rejection, and read-only rejection.
#[test]
fn a2r_view_negative_controls_closed_oob_budget_gen_readonly() {
    // 1. Closed view access exits 70 with `view.closed`.
    let src_closed = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(1)
    let v = f.wait
    view_close(v)
    print(view_at(v, 0))
}
"#;
    let provider_basic = r#"
    use crate::a2x_runtime::{
        a2x_sched_event_complete_view, a2x_view_register, A2xEventDisposition, A2xForeignView,
    };
    static BUF: [u8; 4] = [1, 2, 3, 4];
    unsafe extern "C" fn rel_noop(_owner: u64) {}
    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_frame_v1(
        _ctx: i64,
        port: u64,
        _args: *const i32,
        _argc: u8,
    ) -> i32 {
        let vid = a2x_view_register(
            A2xForeignView {
                ptr: BUF.as_ptr(),
                len: BUF.len() as u64,
                owner: 1,
                generation: 1,
            },
            rel_noop,
        )
        .unwrap();
        assert_eq!(
            a2x_sched_event_complete_view(port, vid),
            A2xEventDisposition::Publish
        );
        0
    }
"#;
    let (code, stdout, stderr) =
        compile_and_run_a2r("neg_closed", src_closed, provider_basic, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stderr.contains("view.closed"), "stderr={stderr}");

    // 2. Out-of-bounds view access exits 70 with `view.out-of-bounds`.
    let src_oob = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(1)
    let v = f.wait
    print(view_at(v, 4))
}
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("neg_oob", src_oob, provider_basic, None);
    assert_eq!(code, Some(70), "stdout={stdout} stderr={stderr}");
    assert!(stderr.contains("view.out-of-bounds"), "stderr={stderr}");

    // 3. Budget, stale generation, and read-only rejection in A2R view table.
    let src_table = r#"task W {
    on { n int -> { reply(n) } }
}
fn main() {
    let f = p1007_fetch_frame(1)
    let v = f.wait
    view_close(v)
}
"#;
    let provider_neg = r#"
    use crate::a2x_runtime::{
        a2x_sched_event_complete_view, a2x_view_register, a2x_view_reject_write,
        a2x_view_set_budget, A2xEventDisposition, A2xForeignView,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    static REL_REJECTED: AtomicUsize = AtomicUsize::new(0);
    static BUF: [u8; 32] = [9u8; 32];

    unsafe extern "C" fn rel_rej(_owner: u64) {
        REL_REJECTED.fetch_add(1, Ordering::SeqCst);
    }

    #[no_mangle]
    pub unsafe extern "C" fn p1007_fetch_frame_v1(
        _ctx: i64,
        port: u64,
        _args: *const i32,
        _argc: u8,
    ) -> i32 {
        // Stale generation must reject and release once.
        assert_eq!(
            a2x_view_register(
                A2xForeignView {
                    ptr: BUF.as_ptr(),
                    len: 8,
                    owner: 10,
                    generation: 99,
                },
                rel_rej
            ),
            Err("view.stale-generation")
        );
        assert_eq!(REL_REJECTED.load(Ordering::SeqCst), 1);

        // Budget exceeded must reject and release once.
        a2x_view_set_budget(16, 4);
        assert_eq!(
            a2x_view_register(
                A2xForeignView {
                    ptr: BUF.as_ptr(),
                    len: 32,
                    owner: 11,
                    generation: 1,
                },
                rel_rej
            ),
            Err("view.budget-bytes")
        );
        assert_eq!(REL_REJECTED.load(Ordering::SeqCst), 2);

        let vid = a2x_view_register(
            A2xForeignView {
                ptr: BUF.as_ptr(),
                len: 8,
                owner: 12,
                generation: 1,
            },
            rel_rej,
        )
        .expect("in budget");
        assert_eq!(a2x_view_reject_write(vid), Err("view.read-only"));
        assert_eq!(
            a2x_sched_event_complete_view(port, vid),
            A2xEventDisposition::Publish
        );
        0
    }
"#;
    let (code, stdout, stderr) = compile_and_run_a2r("neg_table", src_table, provider_neg, None);
    assert_eq!(code, Some(0), "stdout={stdout} stderr={stderr}");
}
