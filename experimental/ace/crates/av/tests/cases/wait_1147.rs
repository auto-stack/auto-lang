//! PLAN-1147 T-04 probes: what the current platform layer lets Auto observe
//! about waiting — monotonic clock, sleep, would-block, timeout, I/O error and
//! host cancellation. Each leg records the OBSERVED status; the decision
//! record in the plan is written from these results.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::AssemblyBackend;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use ace_av::modules::packages::PackageAvTarget;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/wait1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn grants() -> Vec<String> {
    // The assembled std set declares its whole surface; the AV packages
    // admission grants by set (T-01 evidence), so name all of them plus net.
    vec![
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.stdin".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
        "platform.file".into(),
        "platform.file.path".into(),
        "platform.env".into(),
        "platform.clock".into(),
        "platform.entropy".into(),
        "platform.process".into(),
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]
}

fn compile(src: &str) -> PackageProduct {
    let src = &format!("{PRELUDE}{src}");
    use ace_core::source::packages::{PackageAssemblyContext, ProviderChoice, TargetOs};
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Auto,
        TargetOs::Windows,
    );
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn run(src: &str, tag: &str, cancel: Option<&ace_av_core::CancelFlag>) -> String {
    let prod = compile(src);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let owned = std::sync::atomic::AtomicBool::new(false);
    let flag: &ace_av_core::CancelFlag = cancel.unwrap_or(&owned);
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 64_000_000,
            wall: std::time::Duration::from_secs(30),
            ..ace_av_core::ExecLimits::default()
        },
        flag,
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => format!("ok:{value:?}"),
        Ok((other, _)) => format!("other:{other:?}"),
        Err(e) => format!("err:{e}"),
    }
}

/// Externs the packages face resolves by name (prepended to every source).
const PRELUDE: &str = "use std.time.mono_ms
use std.time.sleep_ms
use std.sysplat_win.pf_open
use std.sysplat_win.pf_read_some
use std.sysplat_win.pf_write_some
use std.sysplat_win.pf_close
use std.sysplat_win.OPEN_READ
use std.sysplat_win.OPEN_WRITE
use std.sysplat_win.OPEN_CREATE
use std.sysplat_win.OPEN_TRUNCATE
";

/// Clock + sleep are Auto-visible and monotone; sleep takes real wall time.
#[test]
fn wait_1147_clock_and_sleep_av() {
    let src = r#"
fn main() int {
    let t0 = mono_ms()
    let s = sleep_ms(60)
    let t1 = mono_ms()
    if (s != 0) { return 1000 - s }
    let d = t1 - t0
    if (d < 50i64) { return 2000 }
    if (d > 3000i64) { return 3000 }
    return 0
}
"#;
    let out = run(src, "clock_av", None);
    eprintln!("[wait_1147] clock+sleep AV: {out}");
    assert_eq!(out, "ok:I32(0)", "clock and sleep: {out}");
}

/// A net read on a peer that has not sent yet reports WOULD-BLOCK (-10) and the
/// program keeps going; the data arrives afterwards.
#[test]
fn wait_1147_would_block_then_data_av() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(900));
        sock.write_all(b"READY").unwrap();
        sock.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
    });
    let src = format!(
        r#"
fn main() int {{
    let s = net_tcp_connect("127.0.0.1", {port})
    if (s <= 0) {{ return 1000 - s }}
    let r = mem_alloc(64)
    if (r < 0) {{ return 2000 - r }}
    var nb = 0
    var n = 0
    var round = 0
    for round < 10 {{
        n = net_tcp_read_into(s, r, 0, 64)
        if (n == -10) {{ nb = nb + 1 }}
        if (n > 0) {{ round = 10 }}
        round = round + 1
    }}
    let c = net_tcp_close(s)
    let f = mem_free(r)
    if (n != 5) {{ return 3000 + n }}
    if (nb < 1) {{ return 4000 }}
    if (c != 0) {{ return 5000 - c }}
    return 0
}}
"#
    );
    let out = run(&src, "wb_av", None);
    server.join().unwrap();
    eprintln!("[wait_1147] would-block AV: {out}");
    assert_eq!(out, "ok:I32(0)", "would-block then data: {out}");
}

/// Host cancellation ends the run and leaves no file behind: the file open
/// happens AFTER the cancelled sleep, so a cancelled run cannot have created
/// the target.
#[test]
fn wait_1147_host_cancel_stops_before_file_side_effect_av() {
    let dir = scratch("cancel_av_data");
    let target = fwd(&dir.join("after_cancel.bin"));
    let src = format!(
        r#"
fn main() int {{
    let r = mem_alloc(16)
    if (r < 0) {{ return 1000 - r }}
    var i = 0
    for i < 200 {{
        let s = sleep_ms(20)
        if (s != 0) {{ return 2000 - s }}
        i = i + 1
    }}
    let h = pf_open("{target}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{ return 3000 - h }}
    let w = pf_write_some(h, r, 0, 16)
    let c = pf_close(h)
    if (w < 0) {{ return 4000 - w }}
    if (c != 0) {{ return 5000 - c }}
    return 0
}}
"#
    );
    let flag = std::sync::Arc::new(ace_av_core::CancelFlag::new(false));
    let f = flag.clone();
    let setter = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        f.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let out = run(&src, "cancel_av", Some(&*flag));
    setter.join().unwrap();
    let existed = dir.join("after_cancel.bin").exists();
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("[wait_1147] cancel AV: {out} file_existed={existed}");
    assert!(
        out.starts_with("err:") || out.contains("Cancelled") || out.contains("cancel"),
        "a cancelled run ends with an error: {out}"
    );
    assert!(!existed, "no file side effect after the cancel point");
}

/// I/O errors stay distinguishable from would-block: a released handle is
/// INVALID_HANDLE (-2), a closed net socket is an OS failure, and neither is
/// -10.
#[test]
fn wait_1147_io_error_vs_would_block_av() {
    let src = r#"
fn main() int {
    let r = mem_alloc(8)
    if (r < 0) { return 1000 - r }
    let h = pf_open("C:/nonexistent-plan1147/x.bin", OPEN_READ())
    if (h > 0) { return 2000 }
    let closed = pf_close(4242)
    let f = mem_free(r)
    // A never-connected socket handle: not a valid socket -> negative, not -10.
    let s = net_tcp_close(4242)
    if (closed == -10 || s == -10) { return 3000 }
    if (closed >= 0 || s >= 0) { return 4000 }
    return 0
}
"#;
    let out = run(src, "ioerr_av", None);
    eprintln!("[wait_1147] io-error vs would-block AV: {out}");
    assert_eq!(out, "ok:I32(0)", "error codes stay distinct: {out}");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn wait_1147_clock_and_sleep_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let src = &format!("{PRELUDE}{}", r#"
fn main() int {
    let t0 = mono_ms()
    let s = sleep_ms(60)
    let t1 = mono_ms()
    if (s != 0) { return 1000 - s }
    let d = t1 - t0
    if (d < 50i64) { return 2000 }
    if (d > 3000i64) { return 3000 }
    return 0
}
"#);
    let prod = {
        use ace_core::source::packages::{PackageAssemblyContext, ProviderChoice, TargetOs};
        let mut ctx = PackageAssemblyContext::new(
            AssemblyBackend::A2R,
            ProviderChoice::Auto,
            TargetOs::Windows,
        );
        let inputs = assemble_stdlib_sys_inputs(
            &[("main.at".to_string(), src.to_string())],
            "app::main",
            &mut ctx,
        )
        .unwrap();
        compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx).unwrap()
    };
    let store = scratch("clock_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store, "wait1147", "app", 16 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch("clock_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("wait.exe");
    let mut cmd = std::process::Command::new(
        std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()),
    );
    cmd.args(["--edition", "2021", "main.rs", "-o"]).arg(&exe).current_dir(&bdir);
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
    let out = std::process::Command::new(&exe).current_dir(&bdir).output().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    eprintln!(
        "[wait_1147] clock+sleep A2R: exit={:?} stdout={:?}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(out.status.code(), Some(0), "A2R clock+sleep");
}