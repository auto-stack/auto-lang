//! PLAN-1234 T-05:
//! - V-01: Pure-Auto zero-OS `std.reactor` (sources, timers, `next_deadline_ms`,
//!   `reactor_tick`) and `std.taskgroup` (`CancelScope` linkage, `cancel_on_error`,
//!   `tg_first_error`, `tg_is_settled`) across AV, AC PE (`audit_ordinary_pe_imports`),
//!   and A2R (`rustc --edition 2021`).
//! - V-02: Opt-in `std.netpoll` (`net_poll_ready`) over real loopback TCP
//!   readiness & timeout + missing `platform.net.recv` capability denial across
//!   AV and AC PE (`audit_ordinary_net_pe_imports`).

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{audit_ordinary_net_pe_imports, audit_ordinary_pe_imports};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/reactor_taskgroup_1234/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_asm(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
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

fn netpoll_grants(include_recv: bool) -> Vec<String> {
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
        "platform.net.connect".to_string(),
        "platform.net.send".to_string(),
        "platform.net.close".to_string(),
    ];
    if include_recv {
        g.push("platform.net.read".to_string());
    }
    g
}

fn run_av_check(prod: &PackageProduct, tag: &str, grants: &[String], expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(10),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            grants,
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

const V01_REACTOR_TASKGROUP_SRC: &str = r#"
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_is_cancelled
use std.reactor.REACTOR_READ
use std.reactor.REACTOR_WRITE
use std.reactor.REACTOR_TIMER
use std.reactor.reactor_new
use std.reactor.reactor_register
use std.reactor.reactor_modify
use std.reactor.reactor_deregister
use std.reactor.reactor_add_timer
use std.reactor.reactor_cancel_timer
use std.reactor.reactor_next_deadline_ms
use std.reactor.reactor_inject_ready
use std.reactor.reactor_tick
use std.reactor.reactor_active_sources
use std.reactor.reactor_active_timers
use std.taskgroup.TASK_READY
use std.taskgroup.TASK_RUNNING
use std.taskgroup.TASK_DONE
use std.taskgroup.TASK_FAILED
use std.taskgroup.TASK_CANCELLED
use std.taskgroup.tg_new
use std.taskgroup.tg_scope_id
use std.taskgroup.tg_spawn
use std.taskgroup.tg_task_state
use std.taskgroup.tg_task_result
use std.taskgroup.tg_mark_running
use std.taskgroup.tg_complete
use std.taskgroup.tg_fail
use std.taskgroup.tg_next_ready
use std.taskgroup.tg_pending_count
use std.taskgroup.tg_first_error
use std.taskgroup.tg_is_settled

fn main() int {
    // 1. Reactor sources + timers + tick
    let r = reactor_new()
    let s0 = reactor_register(r, 10, REACTOR_READ(), 101)
    let s1 = reactor_register(r, 11, REACTOR_WRITE(), 102)
    if (s0 < 0 || s1 < 0) { return 101 }
    if (reactor_active_sources(r) != 2) { return 102 }
    if (reactor_modify(r, s0, REACTOR_READ() + REACTOR_WRITE()) != 0) { return 103 }
    if (reactor_deregister(r, s1) != 0) { return 104 }
    if (reactor_active_sources(r) != 1) { return 105 }

    let t0 = reactor_add_timer(r, 1050, 0, 201)
    let t1 = reactor_add_timer(r, 1200, 0, 202)
    let t2 = reactor_add_timer(r, 1010, 0, 203)
    if (t0 < 0 || t1 < 0 || t2 < 0) { return 106 }
    if (reactor_cancel_timer(r, t2) != 0) { return 107 }
    if (reactor_active_timers(r) != 2) { return 108 }
    if (reactor_next_deadline_ms(r, 1000, 0) != 50) { return 109 }

    let _inj = reactor_inject_ready(r, 101, REACTOR_READ())
    let toks = List<int>.new()
    let revs = List<int>.new()
    let fired = reactor_tick(r, 1100, 0, toks, revs)
    if (fired != 2 || toks.len() != 2) { return 110 }
    if (toks.get(0) != 101 || revs.get(0) != REACTOR_READ()) { return 111 }
    if (toks.get(1) != 201 || revs.get(1) != REACTOR_TIMER()) { return 112 }
    if (reactor_active_timers(r) != 1) { return 113 }

    // 2. TaskGroup + CancelScope failure propagation
    let tree = scope_tree_new()
    let root = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    let tg = tg_new(tree, root, true)
    let tid0 = tg_spawn(tg, tree, 1, 10)
    let tid1 = tg_spawn(tg, tree, 1, 20)
    let tid2 = tg_spawn(tg, tree, 1, 30)
    if (tg_pending_count(tg) != 3) { return 201 }
    if (tg_next_ready(tg) != tid0) { return 202 }
    if (tg_task_state(tg, tid0) != TASK_READY()) { return 203 }

    if (tg_mark_running(tg, tid0) != 0) { return 204 }
    if (tg_task_state(tg, tid0) != TASK_RUNNING()) { return 205 }
    if (tg_complete(tg, tid0, 42) != 0) { return 206 }
    if (tg_task_state(tg, tid0) != TASK_DONE() || tg_task_result(tg, tid0) != 42) { return 207 }

    if (tg_fail(tg, tree, tid1, -55) != 0) { return 208 }
    if (tg_task_state(tg, tid1) != TASK_FAILED() || tg_first_error(tg) != -55) { return 209 }
    if (!scope_is_cancelled(tree, tg_scope_id(tg))) { return 210 }
    if (tg_task_state(tg, tid2) != TASK_CANCELLED()) { return 211 }
    if (!tg_is_settled(tg)) { return 212 }

    return 1234
}
"#;

fn make_netpoll_src(port: u16) -> String {
    format!(
        r#"
use std.netpoll.POLL_READ
use std.netpoll.POLL_WRITE
use std.netpoll.netpoll_wait_one

fn main() int {{
    let sock = net_tcp_connect("127.0.0.1", {port})
    if (sock <= 0) {{ return 301 }}
    let w = netpoll_wait_one(sock, POLL_WRITE(), 1000)
    if (w < 0) {{ return 302 }}
    let r = netpoll_wait_one(sock, POLL_READ(), 2000)
    if (r <= 0) {{ return 303 }}
    let _c = net_tcp_close(sock)
    return 1234
}}
"#
    )
}

#[test]
fn reactor_taskgroup_1234_v01_reactor_taskgroup_av_ac() {
    let t0 = Instant::now();
    // 1. Zero-OS isolation check
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), V01_REACTOR_TASKGROUP_SRC.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "zip", "gzipfile",
        "tty", "signal", "sysplat_sig", "netpoll", "sysplat_netpoll", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "std.reactor/taskgroup must not pull std.{}",
                m.id
            );
        }
    }

    let keep = ["cancel", "reactor", "taskgroup"];
    let av_prod = compile_asm(AssemblyBackend::Av, V01_REACTOR_TASKGROUP_SRC, &keep);
    run_av_check(&av_prod, "v01_av", &[], 1234);

    let ac_prod = compile_asm(AssemblyBackend::Ac, V01_REACTOR_TASKGROUP_SRC, &keep);
    let store = scratch("v01_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &store, "v01_ac_pe", 1234)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
            "bare-metal reactor/taskgroup PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(out.status.code(), Some(1234));

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[reactor_taskgroup_1234] V-01 AV/AC PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV/AC exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn reactor_taskgroup_1234_v01_reactor_taskgroup_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let keep = ["cancel", "reactor", "taskgroup"];
    let a2r_prod = compile_asm(AssemblyBackend::A2R, V01_REACTOR_TASKGROUP_SRC, &keep);
    let store = scratch("v01_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "reactor_1234",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .unwrap();
    let bdir = scratch("v01_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("reactor_1234.exe");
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
    assert!(text.contains("value:1234"), "V-01 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[reactor_taskgroup_1234] V-01 A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 A2R exceeded 10s: {elapsed:.3}s");
}

#[test]
fn reactor_taskgroup_1234_v02_netpoll_loopback_av() {
    let t0 = Instant::now();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"pong");
            let _ = stream.flush();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    });

    let src = make_netpoll_src(port);
    let keep = ["bytes", "text", "syscommon", "sysplat_win", "sysplat_netpoll", "netpoll"];
    let prod = compile_sys(AssemblyBackend::Av, &src, &keep);
    run_av_check(&prod, "v02_netpoll_av", &netpoll_grants(true), 1234);
    let _ = srv.join();

    // Negative control: missing platform.net.recv must be denied
    let store = scratch("v02_netpoll_no_recv");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 10_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(5),
        ..ace_av_core::ExecLimits::default()
    };
    let denied = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &netpoll_grants(false),
        &mut pio,
    );
    let _ = std::fs::remove_dir_all(&store);
    match denied {
        Err(e) => {
            let msg = format!("{e:?}");
            assert!(
                msg.contains("platform.net.read"),
                "expected platform.net.read denial, got {msg}"
            );
        }
        Ok((out, _)) => panic!("expected capability denial, got {out:?}"),
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[reactor_taskgroup_1234] V-02 netpoll AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn reactor_taskgroup_1234_v02_netpoll_loopback_ac_pe() {
    let t0 = Instant::now();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"pong");
            let _ = stream.flush();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    });

    let src = make_netpoll_src(port);
    let keep = ["bytes", "text", "syscommon", "sysplat_win", "sysplat_netpoll", "netpoll"];
    let prod = compile_sys(AssemblyBackend::Ac, &src, &keep);
    let store = scratch("v02_netpoll_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &store,
            None,
            None,
            1234,
            &netpoll_grants(true),
        )
        .expect("ac build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let _report = audit_ordinary_net_pe_imports(&pe_bytes).expect("ordinary net PE audit");
    let run_out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = srv.join();
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(1234),
        "V-02 netpoll AC PE failed; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[reactor_taskgroup_1234] V-02 netpoll AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}
