//! PLAN-1007 T-C01 (C01-AV part 2c): an EVENT provider through the REAL
//! pipeline — annotations → bindgen → generated start shim → rustc cdylib
//! → loaded on the AV scheduler.
//!
//! Scope of this leg: the START half (the export the generated shim
//! provides, called with `(ctx, port, args)`). Completing the port from
//! inside a real provider DLL needs the host export `ace_port_complete`,
//! which is C02's wiring; here the provider only starts (or refuses) jobs.
#![cfg(windows)]

use ace_abi::rust_provider::RawLibrary;
use ace_av_core::av::{execute_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::foreign_exec::{EventStartFn, ForeignCallable, ForeignStub, ForeignStubTable};
use ace_foreign_contract::manual::AdmittedForeign;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Scope(std::path::PathBuf);
impl std::ops::Deref for Scope {
    type Target = std::path::Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Both functions take the host lanes `(ctx: i64, port: u64)`. `refuse`
/// answers the negative status it is given; `accept` answers 0 and the
/// job stays pending (nobody completes it in this leg). `begin` is a UNIT
/// job (`ret=unit`): its return is still the start status, the wait yields
/// no value.
const PROVIDER: &str = r#"//! auto-ffi provider p1007_event/1 target=x86_64-pc-windows-msvc profile=f0-text.v1
//!
//! PLAN-1007 C01: event starts.

// The annotation carries the DOTTED logical symbol; bindgen derives the
// physical export name (`p1007_refuse_v1`) from it.
// auto-ffi fn refuse symbol=p1007.refuse.v1 form=complete_event
pub fn refuse(_ctx: i64, _port: u64, code: i32) -> i32 {
    -code.abs()
}

// auto-ffi fn accept symbol=p1007.accept.v1 form=complete_event
pub fn accept(_ctx: i64, _port: u64, _w: i32) -> i32 {
    0
}

// auto-ffi fn begin symbol=p1007.begin.v1 form=complete_event ret=unit
pub fn begin(_ctx: i64, _port: u64, code: i32) -> i32 {
    if code < 0 { code } else { 0 }
}
"#;

const TASK: &str = "task W {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\n";

/// The REAL pipeline: build the cdylib, bind every export as the kind the
/// annotations declare. The scope keeps the build directory alive while
/// the library is loaded.
struct RealProvider {
    _scope: Scope,
    /// Keeps the image loaded: the bound exports are addresses in it.
    _library: RawLibrary,
    environment: AdmittedForeign,
    table: ForeignStubTable,
}

fn real_provider(tag: &str) -> RealProvider {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-event-{tag}-{}", std::process::id())));
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build =
        ace_abi::rust_provider::build_source(&scope, PROVIDER).expect("the Rust provider builds");
    assert!(
        build.manifest.functions.iter().all(|f| matches!(
            f.completion,
            Some(
                auto_bindgen::rust_import::RustCompletion::Event
                    | auto_bindgen::rust_import::RustCompletion::EventUnit
            )
        )),
        "every function imports as an event start"
    );
    assert_eq!(
        build
            .manifest
            .functions
            .iter()
            .filter(|f| f.completion == Some(auto_bindgen::rust_import::RustCompletion::EventUnit))
            .count(),
        1,
        "exactly `begin` is the unit job"
    );
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");
    assert!(
        environment
            .source_declarations_ref()
            .iter()
            .all(|decl| decl.is_event()),
        "the admitted manifest carries the event kind"
    );
    let library = RawLibrary::load(&build.cdylib).expect("the cdylib loads");
    let mut table = ForeignStubTable::new(1);
    for decl in environment.source_declarations_ref() {
        let export = build
            .manifest
            .functions
            .iter()
            .find(|f| f.export == decl.function.symbol)
            .map(|f| f.export.clone())
            .expect("provider function present in manifest");
        let raw = library
            .symbol(&export)
            .expect("the generated start export is present");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Event {
                    start: unsafe { std::mem::transmute::<_, EventStartFn>(raw) },
                },
                frame: false,
            })
            .expect("binds");
    }
    assert_eq!(table.generation(), 1);
    RealProvider {
        _scope: scope,
        _library: library,
        environment,
        table,
    }
}

fn compile(source: &str, provider: &RealProvider) -> ace_av_core::LoadedModule {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007.at",
        &caps,
        &provider.environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lowers");
    ace_av_core::mir_verify::verify_mir(&mir).expect("mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &provider.table)
        .expect("admits against the real provider")
}

fn run(source: &str, tag: &str, cancel_after: Option<Duration>) -> (ExecOutcome, Duration) {
    let provider = real_provider(tag);
    let loaded = compile(source, &provider);
    let mut table = provider.table;
    let cancel = Arc::new(CancelFlag::new(false));
    if let Some(delay) = cancel_after {
        let flag = Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let started = Instant::now();
    let (outcome, _) = execute_foreign(&loaded, &ExecLimits::default(), &cancel, &mut table)
        .expect("authorized run");
    (outcome, started.elapsed())
}

/// A refusal through the REAL generated shim: the provider's negative
/// status fails the await, exactly as the in-process stub does.
#[test]
fn real_event_start_refusal_fails_the_await() {
    let source = format!("{TASK}fn main() {{\n let f = refuse(8)\n let v = f.wait\n}}\n");
    let (outcome, _) = run(&source, "refuse", None);
    match outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -8"), "{message}");
        }
        other => panic!("expected the refusal to fail the await, got {other:?}"),
    }
}

/// An accepted start through the REAL generated shim: the chain parks on
/// the port (nobody completes it here) until the host cancels.
#[test]
fn real_event_start_parks_the_chain_until_cancel() {
    let source = format!("{TASK}fn main() {{\n let f = accept(640)\n let v = f.wait\n}}\n");
    let (outcome, elapsed) = run(&source, "accept", Some(Duration::from_millis(300)));
    assert!(
        matches!(outcome, ExecOutcome::Cancelled),
        "expected the parked chain to be cancelled, got {outcome:?}"
    );
    // It really parked: the run lived until the cancel.
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
}

/// A unit job that REFUSES through the REAL generated shim: the start
/// status survives `ret=unit`, and `f.wait` is where it is named.
#[test]
fn real_unit_job_refusal_fails_the_wait() {
    let source = format!("{TASK}fn main() {{\n let f = begin(-5)\n f.wait\n}}\n");
    let (outcome, _) = run(&source, "unit-refuse", None);
    match outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -5"), "{message}");
        }
        other => panic!("expected the refusal to fail the wait, got {other:?}"),
    }
}

/// An accepted unit job through the REAL generated shim: `f.wait` as a
/// statement parks the chain (nobody completes it in this leg) until the
/// host cancels.
#[test]
fn real_unit_job_wait_parks_the_chain_until_cancel() {
    let source = format!("{TASK}fn main() {{\n let f = begin(1)\n f.wait\n}}\n");
    let (outcome, elapsed) = run(&source, "unit-accept", Some(Duration::from_millis(300)));
    assert!(
        matches!(outcome, ExecOutcome::Cancelled),
        "expected the parked chain to be cancelled, got {outcome:?}"
    );
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
}

fn compile_and_run_a2r_real(source: &str, tag: &str) -> std::process::Command {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-event-a2r-{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&scope.0);
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build =
        ace_abi::rust_provider::build_source(&scope, PROVIDER).expect("the Rust provider builds");
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");

    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_a2r.at",
        &caps,
        &environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let view = ace_a2x_core::SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = ace_a2x_rust::lower_collections_program(&view, "main")
        .expect("lowers event program to A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = ace_a2x_rust::assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_a2r_real_sha",
        &cfg,
        "main",
    );

    let out_dir = scope.join("fileset");
    std::fs::create_dir_all(&out_dir).expect("fileset dir");
    for (name, content) in &fs.files {
        std::fs::write(out_dir.join(name), content).expect("write fileset");
    }
    let dll_name = build
        .cdylib
        .file_name()
        .expect("cdylib filename")
        .to_owned();
    let lib_src = build.cdylib.with_file_name("f0_text_provider.dll.lib");
    std::fs::copy(&build.cdylib, out_dir.join(&dll_name)).expect("stage cdylib");
    std::fs::copy(&lib_src, out_dir.join("f0_text_provider.lib")).expect("stage import lib");

    let exe = out_dir.join("p1007_a2r_real.exe");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut cmd = std::process::Command::new(&rustc);
    cmd.args([
        "--edition",
        "2021",
        "main.rs",
        "-o",
        exe.to_str().unwrap(),
        "-L",
        out_dir.to_str().unwrap(),
        "-l",
        "f0_text_provider",
    ]);
    cmd.current_dir(&out_dir);
    let compiled_bin = ace_core::link::run_deadlined_typed(
        &mut cmd,
        Duration::from_secs(120),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .expect("rustc spawn");
    assert_eq!(
        compiled_bin.exit_code,
        Some(0),
        "rustc failed: {}",
        String::from_utf8_lossy(&compiled_bin.stderr)
    );
    // Keep the temp scope on disk until the caller finishes running `exe` by
    // returning a command whose current_dir holds the staged DLL, and clean up
    // via a wrapper in the tests below.
    let _ = std::mem::ManuallyDrop::new(scope);
    let mut run_cmd = std::process::Command::new(exe);
    run_cmd.current_dir(out_dir);
    run_cmd
}

#[test]
fn real_a2r_event_start_refusal_fails_the_await() {
    let source = format!("{TASK}fn main() {{\n let f = refuse(8)\n let v = f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "refuse");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run a2r real binary");
    assert_eq!(out.status.code(), Some(70));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("status -8"), "{stderr}");
}

#[test]
fn real_a2r_unit_job_refusal_fails_the_wait() {
    let source = format!("{TASK}fn main() {{\n let f = begin(-5)\n f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "unit-refuse");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run a2r real binary");
    assert_eq!(out.status.code(), Some(70));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("status -5"), "{stderr}");
}

#[test]
fn real_a2r_event_start_parks_on_wait() {
    let source = format!("{TASK}fn main() {{\n let f = accept(640)\n let v = f.wait\n}}\n");
    let mut cmd = compile_and_run_a2r_real(&source, "accept-park");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let mut child = cmd.spawn().expect("spawn a2r real binary");
    std::thread::sleep(Duration::from_millis(250));
    let polled = child.try_wait().expect("poll child");
    assert!(
        polled.is_none(),
        "expected A2R binary to remain parked on uncompleted event port, got {polled:?}"
    );
    let _ = child.kill();
    let _ = child.wait();
}

// ---- PLAN-1007 T-C02: real provider OS threads + bounded subscriptions ----

const ASYNC_PROVIDER: &str = r#"//! auto-ffi provider p1007_async/1 target=x86_64-pc-windows-msvc profile=f0-text.v1
//!
//! PLAN-1007 T-C02: real provider OS threads calling `ace_port_complete*` and
//! bounded subscription queue APIs across AV and A2R.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct AsyncState {
    next_owner: AtomicU64,
    buffers: Mutex<BTreeMap<u64, Vec<u8>>>,
    threads: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

fn state() -> &'static AsyncState {
    static STATE: OnceLock<AsyncState> = OnceLock::new();
    STATE.get_or_init(AsyncState::default)
}

static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);
static DUP_DROP_OBSERVED: AtomicI32 = AtomicI32::new(0);
static DROP_NEWEST_OBSERVED: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn release_async_buf(owner: u64) {
    RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
    state().buffers.lock().unwrap().remove(&owner);
}

fn alloc_async_buf(bytes: Vec<u8>) -> (u64, *const u8, u64) {
    let owner = state().next_owner.fetch_add(1, Ordering::Relaxed) + 1;
    let len = bytes.len() as u64;
    let mut bufs = state().buffers.lock().unwrap();
    bufs.insert(owner, bytes);
    let ptr = bufs.get(&owner).unwrap().as_ptr();
    (owner, ptr, len)
}

fn record_thread(h: std::thread::JoinHandle<()>) {
    state().threads.lock().unwrap().push(h);
}

#[no_mangle]
pub extern "C" fn p1007_async_join_all() {
    let handles: Vec<_> = {
        let mut guard = state().threads.lock().unwrap();
        std::mem::take(&mut *guard)
    };
    for h in handles {
        let _ = h.join();
    }
}

// auto-ffi fn async_fetch_i32 symbol=p1007.async.fetch_i32.v1 form=complete_event
pub fn async_fetch_i32(ctx: i64, port: u64, val: i32) -> i32 {
    let start_tid = std::thread::current().id();
    let h = std::thread::spawn(move || {
        assert_ne!(std::thread::current().id(), start_tid);
        std::thread::sleep(std::time::Duration::from_millis(15));
        let _ = ace_port_complete_i32(ctx, port, val * 10);
    });
    record_thread(h);
    0
}

// auto-ffi fn async_notify_unit symbol=p1007.async.notify_unit.v1 form=complete_event ret=unit
pub fn async_notify_unit(ctx: i64, port: u64, delay_ms: i32) -> i32 {
    let ms = delay_ms.max(1) as u64;
    let h = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let d1 = ace_port_complete_unit(ctx, port);
        let d2 = ace_port_complete_unit(ctx, port);
        if d1 == 0 && d2 == 1 {
            DUP_DROP_OBSERVED.store(1, Ordering::SeqCst);
        }
    });
    record_thread(h);
    0
}

// auto-ffi fn async_fetch_view symbol=p1007.async.fetch_view.v1 form=complete_event ret=view
pub fn async_fetch_view(ctx: i64, port: u64, fill: i32) -> i32 {
    let h = std::thread::spawn(move || {
        let size = 4 * 1024 * 1024;
        let mut buf = vec![0u8; size];
        buf[0] = (fill & 0xff) as u8;
        buf[1_234_567] = ((fill + 5) & 0xff) as u8;
        buf[size - 1] = 0xAA;
        let (owner, ptr, len) = alloc_async_buf(buf);
        std::thread::sleep(std::time::Duration::from_millis(15));
        let _ = ace_port_complete_view(ctx, port, ptr, len, owner, 1, release_async_buf);
    });
    record_thread(h);
    0
}

// auto-ffi fn async_sub_start symbol=p1007.async.sub_start.v1 form=complete_event
pub fn async_sub_start(ctx: i64, port: u64, cap: i32, policy: i32, total: i32) -> i32 {
    let sub_id = ace_sub_open(ctx, cap as u32, policy as u8);
    if sub_id == 0 {
        return -1;
    }
    let h = std::thread::spawn(move || {
        let mut drop_newest_hits = 0;
        for idx in 1..=total {
            let mut frame = vec![0u8; 4096];
            frame[0] = (idx & 0xff) as u8;
            frame[4095] = ((idx * 3) & 0xff) as u8;
            let (owner, ptr, len) = alloc_async_buf(frame);
            let rc = ace_sub_push_view(ctx, sub_id, ptr, len, owner, 1, release_async_buf);
            if rc == 2 {
                drop_newest_hits += 1;
            }
        }
        DROP_NEWEST_OBSERVED.store(drop_newest_hits, Ordering::SeqCst);
        let _ = ace_port_complete_i32(ctx, port, sub_id as i32);
    });
    record_thread(h);
    0
}

// auto-ffi fn async_sub_recv symbol=p1007.async.sub_recv.v1 form=complete_event ret=view
pub fn async_sub_recv(ctx: i64, port: u64, sub_id: i32) -> i32 {
    let rc = ace_sub_recv_bind(ctx, sub_id as u64, port);
    if rc == 0 {
        0
    } else {
        rc
    }
}

// auto-ffi fn async_sub_stop symbol=p1007.async.sub_stop.v1 form=complete_event
pub fn async_sub_stop(ctx: i64, port: u64, sub_id: i32) -> i32 {
    let rc = ace_sub_close(ctx, sub_id as u64);
    let _ = ace_port_complete_i32(ctx, port, rc);
    0
}

// auto-ffi fn async_release_count symbol=p1007.async.release_count.v1 form=complete_event
pub fn async_release_count(ctx: i64, port: u64, _tag: i32) -> i32 {
    p1007_async_join_all();
    let count = RELEASE_COUNT.load(Ordering::SeqCst) as i32;
    let _ = ace_port_complete_i32(ctx, port, count);
    0
}

// auto-ffi fn async_dup_and_drop_stats symbol=p1007.async.stats.v1 form=complete_event
pub fn async_dup_and_drop_stats(ctx: i64, port: u64, mode: i32) -> i32 {
    p1007_async_join_all();
    let v = if mode == 0 {
        DUP_DROP_OBSERVED.load(Ordering::SeqCst)
    } else {
        DROP_NEWEST_OBSERVED.load(Ordering::SeqCst)
    };
    let _ = ace_port_complete_i32(ctx, port, v);
    0
}
"#;

fn build_provider_with_source(tag: &str, provider_src: &str) -> RealProvider {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-event-{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&scope.0);
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build = ace_abi::rust_provider::build_source(&scope, provider_src)
        .expect("the Rust provider builds");
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");
    let library = RawLibrary::load(&build.cdylib).expect("the cdylib loads");
    let mut table = ForeignStubTable::new(1);
    for decl in environment.source_declarations_ref() {
        let export = build
            .manifest
            .functions
            .iter()
            .find(|f| f.export == decl.function.symbol)
            .map(|f| f.export.clone())
            .expect("provider function present in manifest");
        let raw = library
            .symbol(&export)
            .expect("the generated start export is present");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Event {
                    start: unsafe { std::mem::transmute::<_, EventStartFn>(raw) },
                },
                frame: false,
            })
            .expect("binds");
    }
    RealProvider {
        _scope: scope,
        _library: library,
        environment,
        table,
    }
}

fn compile_with_view_caps(source: &str, provider: &RealProvider) -> ace_av_core::LoadedModule {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_async.at",
        &caps,
        &provider.environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lowers");
    ace_av_core::mir_verify::verify_mir(&mir).expect("mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &provider.table)
        .expect("admits against the real provider")
}

fn run_async_av(source: &str, tag: &str) -> (ExecOutcome, String, RealProvider) {
    let mut provider = build_provider_with_source(tag, ASYNC_PROVIDER);
    let loaded = compile_with_view_caps(source, &provider);
    let mut console = ace_av::console_host::ConsoleCapture::default();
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
    let (outcome, _) = ace_av_core::av::execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        &cancel,
        &grants,
        &mut console,
        &mut provider.table,
    )
    .expect("authorized run");
    if let Some(join_sym) = provider._library.symbol("p1007_async_join_all") {
        let join_all: unsafe extern "C" fn() = unsafe { std::mem::transmute(join_sym) };
        unsafe { join_all() };
    }
    let stdout = String::from_utf8_lossy(&console.stdout).to_string();
    (outcome, stdout, provider)
}

fn compile_and_run_async_a2r(source: &str, tag: &str) -> std::process::Command {
    let scope =
        Scope(std::env::temp_dir().join(format!("p1007-async-a2r-{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&scope.0);
    std::fs::create_dir_all(&scope.0).expect("scope directory");
    let build = ace_abi::rust_provider::build_source(&scope, ASYNC_PROVIDER)
        .expect("the Rust provider builds");
    let authority = ace_abi::rust_provider::f0_authority(&build, 1);
    let environment = build.manual.clone().admit(&authority).expect("admits");

    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_async_a2r.at",
        &caps,
        &environment,
    )
    .unwrap_or_else(|ds| panic!("compiles: {ds:?}"));
    let view = ace_a2x_core::SemanticView::from_checked(&compiled.checked).expect("semantic view");
    let prog = ace_a2x_rust::lower_collections_program(&view, "main")
        .expect("lowers async event program to A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs = ace_a2x_rust::assemble_collections_file_set(
        &view,
        &prog,
        &compiled.input_hash,
        "p1007_async_a2r_sha",
        &cfg,
        "main",
    );

    let out_dir = scope.join("fileset");
    std::fs::create_dir_all(&out_dir).expect("fileset dir");
    for (name, content) in &fs.files {
        std::fs::write(out_dir.join(name), content).expect("write fileset");
    }
    let dll_name = build
        .cdylib
        .file_name()
        .expect("cdylib filename")
        .to_owned();
    let lib_src = build.cdylib.with_file_name("f0_text_provider.dll.lib");
    std::fs::copy(&build.cdylib, out_dir.join(&dll_name)).expect("stage cdylib");
    std::fs::copy(&lib_src, out_dir.join("f0_text_provider.lib")).expect("stage import lib");

    let exe = out_dir.join("p1007_async_a2r.exe");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut cmd = std::process::Command::new(&rustc);
    cmd.args([
        "--edition",
        "2021",
        "main.rs",
        "-o",
        exe.to_str().unwrap(),
        "-L",
        out_dir.to_str().unwrap(),
        "-l",
        "f0_text_provider",
    ]);
    cmd.current_dir(&out_dir);
    let compiled_bin = ace_core::link::run_deadlined_typed(
        &mut cmd,
        Duration::from_secs(120),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 20,
            stderr_max: 1 << 20,
        },
        vec![],
    )
    .expect("rustc spawn");
    assert_eq!(
        compiled_bin.exit_code,
        Some(0),
        "rustc failed: {}",
        String::from_utf8_lossy(&compiled_bin.stderr)
    );
    let _ = std::mem::ManuallyDrop::new(scope);
    let mut run_cmd = std::process::Command::new(exe);
    run_cmd.current_dir(out_dir);
    run_cmd
}

#[test]
fn real_provider_thread_completes_i32_and_resumes_av_on_executor_thread() {
    let source = format!(
        "{TASK}fn main() {{\n    let f = async_fetch_i32(42)\n    let v = f.wait\n    print(v)\n}}\n"
    );
    let (outcome, stdout, _) = run_async_av(&source, "async-i32");
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "420\n");
}

#[test]
fn real_provider_thread_completes_unit_and_resumes_once() {
    let source = format!(
        "{TASK}fn main() {{\n    let f = async_notify_unit(20)\n    f.wait\n    let dup = async_dup_and_drop_stats(0).wait\n    print(dup)\n}}\n"
    );
    let (outcome, stdout, _) = run_async_av(&source, "async-unit");
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "1\n");
}

#[test]
fn real_provider_thread_completes_4mib_view_zero_copy_and_releases_once() {
    let source = format!(
        "{TASK}fn main() {{\n    let f = async_fetch_view(33)\n    let v = f.wait\n    print(view_len(v))\n    print(view_at(v, 0))\n    print(view_at(v, 1234567))\n    print(view_at(v, 4194303))\n    view_close(v)\n    let rels = async_release_count(0).wait\n    print(rels)\n}}\n"
    );
    let (outcome, stdout, provider) = run_async_av(&source, "async-view-4mib");
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "4194304\n33\n38\n170\n1\n");
    assert_eq!(provider.table.run_bytes(), 0);
}

#[test]
fn real_provider_thread_bounded_sub_drop_oldest_and_drop_newest() {
    let src_oldest = format!(
        "{TASK}fn main() {{\n    let sub = async_sub_start(2, 0, 4).wait\n    let v1 = async_sub_recv(sub).wait\n    let v2 = async_sub_recv(sub).wait\n    print(view_at(v1, 0))\n    print(view_at(v2, 0))\n    view_close(v1)\n    view_close(v2)\n    let _rc = async_sub_stop(sub).wait\n    print(async_release_count(0).wait)\n}}\n"
    );
    let (out_o, stdout_o, _) = run_async_av(&src_oldest, "async-sub-oldest");
    assert!(matches!(out_o, ExecOutcome::Success { .. }), "{out_o:?}");
    assert_eq!(stdout_o, "3\n4\n4\n");

    let src_newest = format!(
        "{TASK}fn main() {{\n    let sub = async_sub_start(2, 1, 5).wait\n    let drops = async_dup_and_drop_stats(1).wait\n    let v1 = async_sub_recv(sub).wait\n    let v2 = async_sub_recv(sub).wait\n    print(drops)\n    print(view_at(v1, 0))\n    print(view_at(v2, 0))\n    view_close(v1)\n    view_close(v2)\n    let _rc = async_sub_stop(sub).wait\n    print(async_release_count(0).wait)\n}}\n"
    );
    let (out_n, stdout_n, _) = run_async_av(&src_newest, "async-sub-newest");
    assert!(matches!(out_n, ExecOutcome::Success { .. }), "{out_n:?}");
    assert_eq!(stdout_n, "3\n1\n2\n5\n");
}

#[test]
fn real_provider_thread_concurrent_tasks_wake_independently() {
    let source = "task Worker {\n    on {\n        n int -> {\n            let v = async_fetch_i32(n).wait\n            reply(v)\n        }\n    }\n}\nfn main() {\n    let t1 = Task.spawn(\"Worker\", 8)\n    let t2 = Task.spawn(\"Worker\", 8)\n    let f1 = t1.ask(3)\n    let f2 = t2.ask(7)\n    let a = f1.wait\n    let b = f2.wait\n    print(a + b)\n}\n";
    let (outcome, stdout, _) = run_async_av(source, "async-concurrent");
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    assert_eq!(stdout, "100\n");
}

#[test]
fn real_a2r_provider_thread_completes_i32_unit_and_4mib_view() {
    let source = format!(
        "{TASK}fn main() {{\n    let n = async_fetch_i32(9).wait\n    print(n)\n    let u = async_notify_unit(15)\n    u.wait\n    let f = async_fetch_view(77)\n    let v = f.wait\n    print(view_len(v))\n    print(view_at(v, 0))\n    print(view_at(v, 1234567))\n    print(view_at(v, 4194303))\n    view_close(v)\n    print(async_dup_and_drop_stats(0).wait)\n    print(async_release_count(0).wait)\n}}\n"
    );
    let mut cmd = compile_and_run_async_a2r(&source, "async-combo");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run async a2r binary");
    assert!(
        out.status.success(),
        "status={:?} stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "90\n4194304\n77\n82\n170\n1\n1\nvalue:0\n"
    );
}

#[test]
fn real_a2r_provider_thread_bounded_sub_drop_oldest() {
    let source = format!(
        "{TASK}fn main() {{\n    let sub = async_sub_start(2, 0, 4).wait\n    let v1 = async_sub_recv(sub).wait\n    let v2 = async_sub_recv(sub).wait\n    print(view_at(v1, 0))\n    print(view_at(v2, 0))\n    view_close(v1)\n    view_close(v2)\n    let _rc = async_sub_stop(sub).wait\n    print(async_release_count(0).wait)\n}}\n"
    );
    let mut cmd = compile_and_run_async_a2r(&source, "async-sub-oldest");
    let scope_dir = cmd
        .get_current_dir()
        .expect("fileset dir")
        .parent()
        .expect("scope dir")
        .to_path_buf();
    let _cleanup = Scope(scope_dir);
    let out = cmd.output().expect("run async a2r sub binary");
    assert!(
        out.status.success(),
        "status={:?} stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3\n4\n4\nvalue:0\n");
}
