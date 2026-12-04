//! PLAN-1230 T-05:
//! - V-01: L2 `std.cancel` (`CancelScope` tree cascade/isolation, born-cancelled
//!   child, tighter `Deadline` inheritance, `10^9` rollover, `scope_close`)
//!   across AV and native AC PE (zero OS imports).
//! - V-02: L2 `std.sync` (`Mutex`, writer-preference `RwLock`, `Condvar` +
//!   cancellation/deadline wakeup, bounded `Channel` with close-and-drain)
//!   across AV and native AC PE.
//! - V-03: Zero-OS dependency gate + same-source A2R parity (`rustc --edition 2021`).

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/sync_cancel_1230/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_minimal(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn run_av_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 20_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
            &mut pio,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        matches!(
            out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(v),
                ..
            } if v == expected
        ),
        "{tag} AV expected {expected}, got {out:?}"
    );
}

fn run_ac_pe_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1230)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let run_out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(expected),
        "{tag} AC PE expected {expected}; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
}

const V01_CANCEL_SRC: &str = r#"
use std.cancel.CANCEL_OK
use std.cancel.CANCEL_ERR_CLOSED
use std.cancel.CANCEL_ERR_DEADLINE_EXCEEDED
use std.cancel.DEADLINE_NONE
use std.cancel.deadline_from_offset
use std.cancel.deadline_expired
use std.cancel.deadline_remaining_ms
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_child
use std.cancel.scope_cancel
use std.cancel.scope_is_cancelled
use std.cancel.scope_reason
use std.cancel.scope_deadline_lo
use std.cancel.scope_deadline_hi
use std.cancel.scope_check
use std.cancel.scope_close

fn main() int {
    // 1. Deadline rollover across 1_000_000_000 ms
    var dl = List<int>.new()
    if (deadline_from_offset(999999500, 1, 1000, dl) != CANCEL_OK()) { return 1 }
    if (dl.get(0) != 500 || dl.get(1) != 2) { return 2 }
    if (deadline_expired(dl.get(0), dl.get(1), 499, 2)) { return 3 }
    if (!deadline_expired(dl.get(0), dl.get(1), 500, 2)) { return 4 }
    if (deadline_remaining_ms(dl.get(0), dl.get(1), 999999500, 1) != 1000) { return 5 }

    // 2. CancelScope tree: root -> (child_a -> grandchild_a, child_b)
    var tree = scope_tree_new()
    let root = scope_root(tree, 5000, 0)
    // child_a has looser deadline (9000) -> must inherit parent's tighter 5000
    let child_a = scope_child(tree, root, 9000, 0)
    // child_b has tighter deadline (2000) -> keeps 2000
    let child_b = scope_child(tree, root, 2000, 0)
    let grand_a = scope_child(tree, child_a, DEADLINE_NONE(), DEADLINE_NONE())

    if (scope_deadline_lo(tree, child_a) != 5000 || scope_deadline_hi(tree, child_a) != 0) { return 6 }
    if (scope_deadline_lo(tree, grand_a) != 5000) { return 7 }
    if (scope_deadline_lo(tree, child_b) != 2000) { return 8 }

    // Cancel child_a -> cascades to grand_a, leaves root and child_b active
    if (scope_cancel(tree, child_a, -77) != CANCEL_OK()) { return 9 }
    if (!scope_is_cancelled(tree, child_a) || !scope_is_cancelled(tree, grand_a)) { return 10 }
    if (scope_reason(tree, grand_a) != -77) { return 11 }
    if (scope_is_cancelled(tree, root) || scope_is_cancelled(tree, child_b)) { return 12 }

    // Born-cancelled child from cancelled parent
    let born_cancelled = scope_child(tree, child_a, DEADLINE_NONE(), DEADLINE_NONE())
    if (!scope_is_cancelled(tree, born_cancelled) || scope_reason(tree, born_cancelled) != -77) { return 13 }

    // Deadline check on child_b (2000 ms) vs root (5000 ms)
    if (scope_check(tree, child_b, 1999, 0) != CANCEL_OK()) { return 14 }
    if (scope_check(tree, child_b, 2000, 0) != CANCEL_ERR_DEADLINE_EXCEEDED()) { return 15 }
    if (scope_check(tree, root, 2000, 0) != CANCEL_OK()) { return 16 }

    // Close scope -> rejects new child and check
    if (scope_close(tree, child_b) != CANCEL_OK()) { return 17 }
    if (scope_child(tree, child_b, DEADLINE_NONE(), DEADLINE_NONE()) != CANCEL_ERR_CLOSED()) { return 18 }
    if (scope_check(tree, child_b, 0, 0) != CANCEL_ERR_CLOSED()) { return 19 }

    return 1230
}
"#;

const V02_SYNC_SRC: &str = r#"
use std.cancel.CANCEL_OK
use std.cancel.CANCEL_ERR_DEADLINE_EXCEEDED
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_cancel
use std.sync.SYNC_OK
use std.sync.SYNC_ERR_WOULD_BLOCK
use std.sync.SYNC_ERR_NOT_OWNER
use std.sync.SYNC_ERR_POISONED
use std.sync.SYNC_ERR_CLOSED
use std.sync.SYNC_ERR_FULL
use std.sync.SYNC_ERR_EMPTY
use std.sync.SYNC_WAIT_PENDING
use std.sync.SYNC_WAIT_NOTIFIED
use std.sync.mutex_new
use std.sync.mutex_try_lock
use std.sync.mutex_unlock
use std.sync.mutex_mark_poisoned
use std.sync.mutex_is_locked
use std.sync.mutex_is_poisoned
use std.sync.rwlock_new
use std.sync.rwlock_request_write
use std.sync.rwlock_try_read
use std.sync.rwlock_read_unlock
use std.sync.rwlock_try_write
use std.sync.rwlock_write_unlock
use std.sync.rwlock_reader_count
use std.sync.cond_new
use std.sync.cond_wait_begin
use std.sync.cond_notify_one
use std.sync.cond_notify_all
use std.sync.cond_poll_waiter
use std.sync.cond_waiting_count
use std.sync.chan_new
use std.sync.chan_len
use std.sync.chan_try_send
use std.sync.chan_try_recv
use std.sync.chan_send_with_scope
use std.sync.chan_recv_with_scope
use std.sync.chan_close

fn main() int {
    // 1. Mutex: lock, contention, wrong-owner unlock, poison
    var m = mutex_new()
    if (mutex_try_lock(m, 1) != SYNC_OK() || !mutex_is_locked(m)) { return 1 }
    if (mutex_try_lock(m, 2) != SYNC_ERR_WOULD_BLOCK()) { return 2 }
    if (mutex_unlock(m, 2) != SYNC_ERR_NOT_OWNER()) { return 3 }
    if (mutex_unlock(m, 1) != SYNC_OK() || mutex_is_locked(m)) { return 4 }
    if (mutex_mark_poisoned(m) != SYNC_OK() || !mutex_is_poisoned(m)) { return 5 }
    if (mutex_try_lock(m, 1) != SYNC_ERR_POISONED()) { return 6 }

    // 2. RwLock: multi-reader, writer-preference blocks new readers, exclusive write
    var rw = rwlock_new()
    if (rwlock_try_read(rw) != SYNC_OK() || rwlock_try_read(rw) != SYNC_OK() || rwlock_reader_count(rw) != 2) { return 7 }
    if (rwlock_try_write(rw, 10) != SYNC_ERR_WOULD_BLOCK()) { return 8 }
    if (rwlock_request_write(rw) != SYNC_OK()) { return 9 }
    // Writer waiting -> new reader must block (writer-preference)
    if (rwlock_try_read(rw) != SYNC_ERR_WOULD_BLOCK()) { return 10 }
    if (rwlock_read_unlock(rw) != SYNC_OK() || rwlock_read_unlock(rw) != SYNC_OK()) { return 11 }
    if (rwlock_try_write(rw, 10) != SYNC_OK() || rwlock_write_unlock(rw, 10) != SYNC_OK()) { return 12 }

    // 3. Condvar + CancelScope/Deadline wakeup
    var tree = scope_tree_new()
    let sc = scope_root(tree, 500, 0)
    var m2 = mutex_new()
    var cv = cond_new()
    if (mutex_try_lock(m2, 1) != SYNC_OK()) { return 13 }
    if (cond_wait_begin(cv, m2, 1, 101) != SYNC_OK() || mutex_is_locked(m2)) { return 14 }
    if (mutex_try_lock(m2, 2) != SYNC_OK() || cond_wait_begin(cv, m2, 2, 102) != SYNC_OK()) { return 15 }
    if (cond_waiting_count(cv) != 2) { return 16 }
    if (cond_poll_waiter(cv, tree, sc, 100, 0, 101) != SYNC_WAIT_PENDING()) { return 17 }
    if (cond_notify_one(cv) != 1) { return 18 }
    if (cond_poll_waiter(cv, tree, sc, 100, 0, 101) != SYNC_WAIT_NOTIFIED()) { return 19 }
    // Waiter 102 hits deadline at 500ms
    if (cond_poll_waiter(cv, tree, sc, 500, 0, 102) != CANCEL_ERR_DEADLINE_EXCEEDED()) { return 20 }

    // notify_all test
    if (mutex_try_lock(m2, 3) != SYNC_OK() || cond_wait_begin(cv, m2, 3, 103) != SYNC_OK()) { return 21 }
    if (cond_notify_all(cv) != 1 || cond_poll_waiter(cv, tree, sc, 100, 0, 103) != SYNC_WAIT_NOTIFIED()) { return 22 }

    // 4. Bounded Channel: FIFO wrap-around, full backpressure, close-and-drain, cancel abort
    var ch = chan_new(2)
    if (chan_try_send(ch, 11) != SYNC_OK() || chan_try_send(ch, 22) != SYNC_OK()) { return 23 }
    if (chan_try_send(ch, 33) != SYNC_ERR_FULL()) { return 24 }
    var out = List<int>.new()
    if (chan_try_recv(ch, out) != SYNC_OK() || out.get(0) != 11) { return 25 }
    if (chan_try_send(ch, 33) != SYNC_OK() || chan_len(ch) != 2) { return 26 }
    if (chan_close(ch) != SYNC_OK() || chan_try_send(ch, 44) != SYNC_ERR_CLOSED()) { return 27 }
    // Close-and-drain: 22 and 33 must still be readable before SYNC_ERR_CLOSED
    if (chan_try_recv(ch, out) != SYNC_OK() || out.get(1) != 22) { return 28 }
    if (chan_try_recv(ch, out) != SYNC_OK() || out.get(2) != 33) { return 29 }
    if (chan_try_recv(ch, out) != SYNC_ERR_CLOSED()) { return 30 }

    // CancelScope abort on Channel
    var ch2 = chan_new(2)
    let sc2 = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    if (chan_send_with_scope(ch2, tree, sc2, 0, 0, 99) != SYNC_OK()) { return 31 }
    if (scope_cancel(tree, sc2, -88) != CANCEL_OK()) { return 32 }
    if (chan_send_with_scope(ch2, tree, sc2, 0, 0, 100) != -88) { return 33 }
    if (chan_recv_with_scope(ch2, tree, sc2, 0, 0, out) != -88) { return 34 }
    if (chan_try_recv(ch2, out) != SYNC_OK() || out.get(3) != 99) { return 35 }
    if (chan_try_recv(ch2, out) != SYNC_ERR_EMPTY()) { return 36 }

    return 1231
}
"#;

#[test]
fn sync_cancel_1230_v01_cancelscope_and_deadline_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Av, V01_CANCEL_SRC, &["cancel"]);
    run_av_check(&prod, "v01_av", 1230);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[sync_cancel_1230] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn sync_cancel_1230_v01_cancelscope_and_deadline_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Ac, V01_CANCEL_SRC, &["cancel"]);
    run_ac_pe_check(&prod, "v01_ac_pe", 1230);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[sync_cancel_1230] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn sync_cancel_1230_v02_sync_primitives_and_channel_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Av, V02_SYNC_SRC, &["memstorage", "cancel", "sync"]);
    run_av_check(&prod, "v02_av", 1231);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[sync_cancel_1230] V-02 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn sync_cancel_1230_v02_sync_primitives_and_channel_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Ac, V02_SYNC_SRC, &["memstorage", "cancel", "sync"]);
    run_ac_pe_check(&prod, "v02_ac_pe", 1231);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[sync_cancel_1230] V-02 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn sync_cancel_1230_v03_zero_os_dependency_and_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    // 1. Default assembly must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), V02_SYNC_SRC.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "std.cancel+std.sync assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Real rustc A2R parity
    let prod = compile_minimal(AssemblyBackend::A2R, V02_SYNC_SRC, &["memstorage", "cancel", "sync"]);
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "sync_cancel_1230",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v03_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("sync_cancel_1230.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(
        compile.kind,
        auto_tool_execution::ExitKind::Success,
        "{}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:1231"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[sync_cancel_1230] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
