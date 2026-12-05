//! PLAN-1241 T-05:
//! - V-01: `std.atomic` (CAS, fetch_add/sub, swap, futex wait mismatch/timeout/cross-OS-thread wake,
//!   `os_mutex` multi-thread contention, invalid handle, missing `platform.atomic` denial) across AV and AC PE.
//! - V-02: `std.thread` (`current_id`, `available_parallelism`, `yield_now`, `park_timeout`/`unpark`,
//!   4-thread `spawn_atomic_inc` contention, `join_cancel` over `CancelScope`, missing `platform.thread` denial)
//!   across AV and AC PE (`audit_ordinary_pe_imports`, `<= 512 KiB`, zero extra DLLs).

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
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

const MAX_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/thread_atomic_1241/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_sys(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_sys_inputs(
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

fn thread_grants(include_thread: bool, include_atomic: bool) -> Vec<String> {
    let mut g = vec![
        "platform.io.stdout".to_string(),
        "platform.io.stderr".to_string(),
        "platform.io.stdin".to_string(),
        "platform.io.write".to_string(),
        "platform.mem".to_string(),
        "platform.file".to_string(),
        "platform.file.path".to_string(),
        "platform.env".to_string(),
        "platform.clock".to_string(),
        "platform.entropy".to_string(),
        "platform.process".to_string(),
        "platform.process.argv".to_string(),
    ];
    if include_thread {
        g.push("platform.thread".to_string());
    }
    if include_atomic {
        g.push("platform.atomic".to_string());
    }
    g
}

fn run_av_sys(tag: &str, src: &str, keep_ids: &[&str], grants: &[String]) -> Result<i32, String> {
    let prod = compile_sys(AssemblyBackend::Av, src, keep_ids);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod)?;
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(10),
        ..ace_av_core::ExecLimits::default()
    };
    let mut backend = Win32PlatformIo::default();
    let res = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let (out, _) = res.map_err(|e| format!("{e:?}"))?;
    match out {
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(n),
            ..
        } => Ok(n),
        other => Err(format!("unexpected outcome: {other:?}")),
    }
}

fn build_and_run_ac_pe(tag: &str, src: &str, keep_ids: &[&str]) -> (i32, usize) {
    let prod = compile_sys(AssemblyBackend::Ac, src, keep_ids);
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1241)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll")
                && !dll.to_ascii_lowercase().starts_with("api-ms-win-"),
            "{tag} PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        pe_len <= MAX_PE_BYTES,
        "{tag} PE size {pe_len} exceeded {MAX_PE_BYTES}"
    );
    (out.status.code().unwrap_or(-999), pe_len)
}

const ATOMIC_SRC: &str = r#"
use std.atomic.atomic_new
use std.atomic.atomic_load
use std.atomic.atomic_store
use std.atomic.atomic_swap
use std.atomic.atomic_cas
use std.atomic.atomic_fetch_add
use std.atomic.atomic_fetch_sub
use std.atomic.atomic_wait
use std.atomic.atomic_release
use std.atomic.os_mutex_new
use std.atomic.os_mutex_lock
use std.atomic.os_mutex_unlock
use std.atomic.os_mutex_release
use std.thread.spawn_atomic_wake
use std.thread.spawn_mutex_inc
use std.thread.join
use std.thread.release

fn main() int {
    let ah = atomic_new(10)
    if (ah <= 0) { return 1 }
    if (atomic_load(ah) != 10) { return 2 }
    if (atomic_store(ah, 20) != 0) { return 3 }
    if (atomic_swap(ah, 30) != 20) { return 4 }
    if (atomic_cas(ah, 30, 35) != 1) { return 5 }
    if (atomic_cas(ah, 30, 99) != 0) { return 6 }
    if (atomic_fetch_add(ah, 5) != 35) { return 7 }
    if (atomic_fetch_sub(ah, 3) != 40) { return 8 }
    if (atomic_load(ah) != 37) { return 9 }

    if (atomic_wait(ah, 99, 50) != 1) { return 10 }
    if (atomic_wait(ah, 37, 15) != -11) { return 11 }

    let th = spawn_atomic_wake(ah, 77, 25, false)
    if (th <= 0) { return 12 }
    if (atomic_wait(ah, 37, 2000) != 0) { return 13 }
    if (atomic_load(ah) != 77) { return 14 }
    if (join(th, 2000) != 77) { return 15 }
    if (release(th) != 0) { return 16 }

    if (atomic_load(-999) != -2) { return 17 }
    if (atomic_release(ah) != 0) { return 18 }
    if (atomic_load(ah) != -2) { return 19 }

    let mh = os_mutex_new()
    let ctr = atomic_new(0)
    if (mh <= 0 || ctr <= 0) { return 20 }
    let w1 = spawn_mutex_inc(mh, ctr, 500)
    let w2 = spawn_mutex_inc(mh, ctr, 500)
    if (w1 <= 0 || w2 <= 0) { return 21 }
    var i = 0
    for i < 500 {
        if (os_mutex_lock(mh) != 0) { return 22 }
        let c = atomic_load(ctr)
        let _s = atomic_store(ctr, c + 1)
        if (os_mutex_unlock(mh) != 0) { return 23 }
        i = i + 1
    }
    if (join(w1, 5000) != 500) { return 24 }
    if (join(w2, 5000) != 500) { return 25 }
    let _r1 = release(w1)
    let _r2 = release(w2)
    if (atomic_load(ctr) != 1500) { return 26 }
    let _rm = os_mutex_release(mh)
    let _rc = atomic_release(ctr)
    return 0
}
"#;

const THREAD_SRC: &str = r#"
use std.atomic.atomic_new
use std.atomic.atomic_load
use std.atomic.atomic_release
use std.thread.current_id
use std.thread.available_parallelism
use std.thread.yield_now
use std.thread.park_timeout
use std.thread.unpark
use std.thread.spawn_atomic_inc
use std.thread.spawn_unpark
use std.thread.join
use std.thread.is_finished
use std.thread.release
use std.thread.join_cancel
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_cancel
use std.cancel.CANCEL_ERR_CANCELLED

fn main() int {
    let tid = current_id()
    if (tid <= 0) { return 1 }
    if (available_parallelism() < 1) { return 2 }
    if (yield_now() != 0) { return 3 }

    if (unpark(tid) != 0) { return 4 }
    if (park_timeout(100) != 0) { return 5 }
    if (park_timeout(15) != -11) { return 6 }

    let pu = spawn_unpark(tid, 25)
    if (pu <= 0) { return 7 }
    if (park_timeout(2000) != 0) { return 8 }
    if (join(pu, 2000) != tid) { return 9 }
    let _rpu = release(pu)

    let ah = atomic_new(0)
    if (ah <= 0) { return 10 }
    let t1 = spawn_atomic_inc(ah, 2000, 64)
    let t2 = spawn_atomic_inc(ah, 2000, 64)
    let t3 = spawn_atomic_inc(ah, 2000, 64)
    let t4 = spawn_atomic_inc(ah, 2000, 64)
    if (t1 <= 0 || t2 <= 0 || t3 <= 0 || t4 <= 0) { return 11 }
    if (join(t1, 5000) != 2000) { return 12 }
    if (join(t2, 5000) != 2000) { return 13 }
    if (join(t3, 5000) != 2000) { return 14 }
    if (join(t4, 5000) != 2000) { return 15 }
    if (!is_finished(t1)) { return 16 }
    let _rt1 = release(t1)
    let _rt2 = release(t2)
    let _rt3 = release(t3)
    let _rt4 = release(t4)
    if (atomic_load(ah) != 8000) { return 17 }

    let tree = scope_tree_new()
    let root = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    let slow = spawn_unpark(tid, 500)
    let _cc = scope_cancel(tree, root, CANCEL_ERR_CANCELLED())
    if (join_cancel(slow, tree, root, 10, 2000) != CANCEL_ERR_CANCELLED()) { return 18 }
    if (join(slow, 2000) != tid) { return 19 }
    let _rs = release(slow)
    let _ra = atomic_release(ah)
    return 0
}
"#;

#[test]
fn thread_atomic_1241_v01_atomic_and_os_mutex_av_ac_pe() {
    let t0 = Instant::now();
    let keep = &["sysplat_thread", "sysplat_atomic", "atomic", "thread", "cancel"];
    let av_code = run_av_sys("av_v01", ATOMIC_SRC, keep, &thread_grants(true, true)).expect("AV v01");
    assert_eq!(av_code, 0, "AV v01 exit code");

    let denied = run_av_sys("av_v01_deny", ATOMIC_SRC, keep, &thread_grants(true, false));
    assert!(denied.is_err(), "missing platform.atomic must be denied");

    let (ac_code, pe_len) = build_and_run_ac_pe("v01_atomic", ATOMIC_SRC, keep);
    assert_eq!(ac_code, 0, "AC PE v01 exit code");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[thread_atomic_1241] V-01 PASS pe_bytes={pe_len} elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn thread_atomic_1241_v02_os_threads_park_and_cancel_av_ac_pe() {
    let t0 = Instant::now();
    let keep = &["sysplat_thread", "sysplat_atomic", "atomic", "thread", "cancel"];
    let av_code = run_av_sys("av_v02", THREAD_SRC, keep, &thread_grants(true, true)).expect("AV v02");
    assert_eq!(av_code, 0, "AV v02 exit code");

    let denied = run_av_sys("av_v02_deny", THREAD_SRC, keep, &thread_grants(false, true));
    assert!(denied.is_err(), "missing platform.thread must be denied");

    let (ac_code, pe_len) = build_and_run_ac_pe("v02_thread", THREAD_SRC, keep);
    assert_eq!(ac_code, 0, "AC PE v02 exit code");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[thread_atomic_1241] V-02 PASS pe_bytes={pe_len} elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 exceeded 10s: {elapsed:.3}s");
}
