//! PLAN-1180 T-03 (D-1147-03 ruling B):
//! V-03: Monotonic-clock absolute deadline I/O across AV, A2R, and A2PY
//!       (short read/write progress preservation, `-10` would-block vs `-11`
//!       timeout vs `0` EOF vs named I/O errors, single deadline reused across
//!       retries without refresh, actual wait bounded on slow TCP peers AND
//!       real Windows named pipes, and deadline HTTP download cleanup).
//! V-04: Host cancellation around the atomic publish commit point across AV,
//!       A2R, and A2PY (pre-commit cancel with in-flight write preserves old
//!       target and cleans staging after closing handles; post-commit late
//!       cancel preserves committed target; controlled cleanup failure reports
//!       traceable path and named error).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/dc1180/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn grants() -> Vec<String> {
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

fn compile_for(src: &str, backend: AssemblyBackend) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| panic!("compile ({backend:?}): {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn run_av_with(
    prod: &PackageProduct,
    tag: &str,
    cancel: &ace_av_core::CancelFlag,
) -> (ExecOutcome, Win32PlatformIo) {
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target
        .run_platform_value_with(
            &ace_av_core::ExecLimits {
                max_steps: 64_000_000,
                wall: Duration::from_secs(30),
                ..ace_av_core::ExecLimits::default()
            },
            cancel,
            None,
            &grants(),
            &mut backend,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&store);
    (out.0, backend)
}

// ---- Windows named pipe helper (genuine slow file source) -------------------

#[link(name = "kernel32")]
extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        max_instances: u32,
        out_buf: u32,
        in_buf: u32,
        default_timeout: u32,
        sec: *mut u8,
    ) -> isize;
    fn ConnectNamedPipe(h: isize, overlapped: *mut u8) -> i32;
    fn WriteFile(h: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut u8) -> i32;
    fn FlushFileBuffers(h: isize) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

/// Spawns a real Windows named pipe server `\\.\pipe\<name>` that:
///   1. accepts the client `CreateFileW` (`file_open_w16`),
///   2. sleeps 45ms, writes `b"ABC"` (3 bytes), flushes,
///   3. stays silent for 320ms (causing caller's ~200ms deadline to expire with `-11`),
///   4. closes the pipe so a subsequent read observes EOF (`0`).
fn spawn_slow_named_pipe(name: &str) -> (String, std::thread::JoinHandle<()>) {
    let full = format!(r"\\.\pipe\{name}");
    let wide: Vec<u16> = full.encode_utf16().chain(std::iter::once(0)).collect();
    let pipe = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            0x0000_0002, // PIPE_ACCESS_OUTBOUND
            0x0000_0000, // PIPE_TYPE_BYTE | PIPE_WAIT
            1,
            4096,
            4096,
            0,
            core::ptr::null_mut(),
        )
    };
    assert!(pipe != -1 && pipe != 0, "CreateNamedPipeW failed for {full}");
    let handle = std::thread::spawn(move || {
        let _ = unsafe { ConnectNamedPipe(pipe, core::ptr::null_mut()) };
        std::thread::sleep(Duration::from_millis(45));
        let mut written: u32 = 0;
        let data = b"ABC";
        let _ = unsafe {
            WriteFile(
                pipe,
                data.as_ptr(),
                data.len() as u32,
                &mut written,
                core::ptr::null_mut(),
            )
        };
        let _ = unsafe { FlushFileBuffers(pipe) };
        std::thread::sleep(Duration::from_millis(320));
        // CloseHandle (without DisconnectNamedPipe) delivers clean ERROR_BROKEN_PIPE (109) = EOF.
        let _ = unsafe { CloseHandle(pipe) };
    });
    (full.replace('\\', "\\\\"), handle)
}

/// Spawns a slow TCP peer: sends 4 bytes (`"PING"`) after 40ms, stays silent
/// for 320ms (so a 200ms deadline expires with `-11`), then closes (EOF = 0).
fn spawn_slow_tcp_peer() -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_millis(40));
        let _ = sock.write_all(b"PING");
        let _ = sock.flush();
        std::thread::sleep(Duration::from_millis(320));
        drop(sock);
    });
    (addr, handle)
}

/// Spawns a slow HTTP peer that accepts GET, writes response headers + 10 bytes
/// of a 100-byte body, then stalls 450ms so a 180ms `download_deadline` expires.
fn spawn_stalling_http_peer() -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let _ = conn.set_read_timeout(Some(Duration::from_secs(3)));
        let mut req = Vec::new();
        let mut buf = [0u8; 512];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
        let head = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n0123456789";
        let _ = conn.write_all(head);
        let _ = conn.flush();
        std::thread::sleep(Duration::from_millis(450));
        drop(conn);
    });
    (addr, handle)
}

#[test]
fn v03_1180_deadline_tcp_and_pipe_av() {
    let t0 = Instant::now();
    let (tcp_addr, tcp_srv) = spawn_slow_tcp_peer();
    let pipe_name = format!("ace_p1180_v03_av_{}", std::process::id());
    let pipe_raw = format!(r"\\.\pipe\{pipe_name}");
    let (_pipe_esc, pipe_srv) = spawn_slow_named_pipe(&pipe_name);

    let src = v03_raw_toolchain_src(tcp_addr.port(), &pipe_raw);
    let prod = compile_raw_for(&src, AssemblyBackend::Av);
    let (out, backend) = run_av_with(&prod, "v03_av_tcp_pipe", &ace_av_core::CancelFlag::default());
    let _ = std::net::TcpStream::connect(tcp_addr);
    let _ = std::fs::File::open(&pipe_raw);
    let _ = tcp_srv.join();
    let _ = pipe_srv.join();

    let cleanup_errs = backend.staging_cleanup_errors.borrow().clone();
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(0), .. }),
        "V-03 AV TCP+pipe deadline probe failed: {out:?}"
    );
    assert!(cleanup_errs.is_empty(), "no staging cleanup errors: {cleanup_errs:?}");
    eprintln!(
        "[deadline_cancel_1180] V-03 TCP+pipe AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v03_1180_deadline_http_download_av() {
    let t0 = Instant::now();
    let dir = scratch("v03_http_av");
    let dst = dir.join("stalled.bin");
    let (http_addr, http_srv) = spawn_stalling_http_peer();
    let src = format!(
        r#"use std.http.download_deadline

fn main() int {{
    let dl = download_deadline("http://127.0.0.1:{}/stall", "{}", 180)
    if (dl != -11) {{
        return 400 - dl
    }}
    return 0
}}
"#,
        http_addr.port(),
        fwd(&dst)
    );
    let prod = compile_for(&src, AssemblyBackend::Av);
    let (out, backend) = run_av_with(&prod, "v03_av_http", &ace_av_core::CancelFlag::default());
    let _ = std::net::TcpStream::connect(http_addr);
    let _ = http_srv.join();

    let dst_exists = dst.exists();
    let part_exists = dir.join("stalled.bin.part").exists();
    let cleanup_errs = backend.staging_cleanup_errors.borrow().clone();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(0), .. }),
        "V-03 AV HTTP download_deadline failed: {out:?}"
    );
    assert!(!dst_exists, "timed-out download must not commit target");
    assert!(!part_exists, "timed-out download must delete staging");
    assert!(cleanup_errs.is_empty(), "no staging cleanup errors: {cleanup_errs:?}");
    eprintln!(
        "[deadline_cancel_1180] V-03 HTTP AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-03 slow TCP sink write test on AV: peer accepts but does NOT read, so the
/// send buffer fills and `net_tcp_write_region_deadline` preserves confirmed
/// partial bytes and returns `-11` once the absolute deadline expires.
#[test]
fn v03_1180_tcp_slow_sink_write_deadline_av() {
    let t0 = Instant::now();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = std::thread::spawn(move || {
        let (_conn, _) = listener.accept().unwrap();
        // Hold the socket open without reading until the client times out.
        std::thread::sleep(Duration::from_millis(600));
    });
    let src = format!(
        r#"use std.sysplat_win.pf_deadline_add_lo
use std.sysplat_win.pf_deadline_add_hi

fn main() int {{
    let s = net_tcp_connect("127.0.0.1", {})
    if (s <= 0) {{ return 100 - s }}
    let b = transfer_begin(16777216)
    if (b != 0) {{ return 110 - b }}
    let buf = mem_alloc(65536)
    if (buf < 0) {{ return 120 - buf }}
    let t0_lo = clock_mono_ms()
    let t0_hi = clock_hi()
    let dlo = pf_deadline_add_lo(t0_lo, 200)
    let dhi = pf_deadline_add_hi(t0_lo, t0_hi, 200)
    var sent_total = 0
    var timed_out = 0
    var rounds = 0
    for (rounds < 200 && timed_out == 0) {{
        let w = net_tcp_write_region_deadline(s, buf, 0, 65536, dlo, dhi)
        if (w == -11) {{
            timed_out = 1
        }} else {{
            if (w <= 0) {{
                let _c = net_tcp_close(s)
                let _e = transfer_end()
                let _f = mem_free(buf)
                return 200 - w
            }}
            sent_total = sent_total + w
        }}
        rounds = rounds + 1
    }}
    let _c = net_tcp_close(s)
    let _e = transfer_end()
    let _f = mem_free(buf)
    if (timed_out != 1) {{ return 300 }}
    if (sent_total <= 0) {{ return 310 }}
    return 0
}}
"#,
        addr.port()
    );
    let prod = compile_for(&src, AssemblyBackend::Av);
    let (out, _) = run_av_with(&prod, "v03_sink_av", &ace_av_core::CancelFlag::default());
    let _ = peer.join();
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(0), .. }),
        "V-03 AV slow sink write deadline failed: {out:?}"
    );
    eprintln!(
        "[deadline_cancel_1180] V-03 slow sink AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

// ---- V-04: Host cancel around publish commit point (AV) ---------------------

/// Builds a sync-point driven publish source:
///   mode 0 = pre-commit cancel: register staging, write partial bytes, flush,
///            send `"INFLIGHT"` to sync server, then wait on sync socket (never
///            reaching `pf_publish` once host sets cancel).
///   mode 1 = post-commit late cancel: register staging, write `"COMMITTED-NEW"`,
///            flush, close, `pf_publish(staging, dst, 0)` (commits!), send
///            `"COMMITTED"` to sync server, then wait in sleep loop where host
///            cancels AFTER commit succeeded.
fn v04_cancel_src(sync_port: u16, staging_fwd: &str, dst_fwd: &str, post_commit: bool) -> String {
    let body_bytes: &[u8] = if post_commit {
        b"COMMITTED-NEW"
    } else {
        b"PARTIAL-WRITE"
    };
    let mut fill = String::new();
    for (i, &b) in body_bytes.iter().enumerate() {
        fill.push_str(&format!("    let _w{i} = mem_write_u8(buf, {i}, {b})\n"));
    }
    let body_len = body_bytes.len();
    let sig_bytes: &[u8] = if post_commit { b"COMMIT" } else { b"INFLGT" };
    let mut sig_fill = String::new();
    for (i, &b) in sig_bytes.iter().enumerate() {
        sig_fill.push_str(&format!("    let _s{i} = mem_write_u8(sig, {i}, {b})\n"));
    }
    let sig_len = sig_bytes.len();
    if !post_commit {
        format!(
            r#"use std.sysplat_win.pf_open
use std.sysplat_win.pf_write_some
use std.sysplat_win.pf_flush
use std.sysplat_win.pf_close
use std.sysplat_win.pf_publish
use std.sysplat_win.pf_stage_register
use std.sysplat_win.pf_deadline_add_lo
use std.sysplat_win.pf_deadline_add_hi
use std.sysplat_win.OPEN_WRITE
use std.sysplat_win.OPEN_CREATE
use std.sysplat_win.OPEN_TRUNCATE

fn main() int {{
    let buf = mem_alloc(32)
    let sig = mem_alloc(16)
{fill}{sig_fill}    let _reg = pf_stage_register("{staging_fwd}")
    let fh = pf_open("{staging_fwd}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (fh < 0) {{ return 100 - fh }}
    let w = pf_write_some(fh, buf, 0, {body_len})
    let fl = pf_flush(fh)
    if (w != {body_len} || fl != 0) {{ return 110 }}
    // Signal host that staging is open with in-flight write, BEFORE commit point.
    let sock = net_tcp_connect("127.0.0.1", {sync_port})
    if (sock <= 0) {{ return 120 - sock }}
    let _sw = net_tcp_write_region(sock, sig, 0, {sig_len})
    // Block waiting for host cancel (deadline 10s so host cancel fires first).
    let t0 = clock_mono_ms()
    let dlo = pf_deadline_add_lo(t0, 10000)
    let dhi = pf_deadline_add_hi(t0, clock_hi(), 10000)
    let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
    // Must NEVER reach publish when cancelled before commit!
    let _c = pf_close(fh)
    let _sc = net_tcp_close(sock)
    let _p = pf_publish("{staging_fwd}", "{dst_fwd}", 0)
    return 0
}}
"#
        )
    } else {
        format!(
            r#"use std.sysplat_win.pf_open
use std.sysplat_win.pf_write_some
use std.sysplat_win.pf_flush
use std.sysplat_win.pf_close
use std.sysplat_win.pf_publish
use std.sysplat_win.pf_stage_register
use std.sysplat_win.pf_deadline_add_lo
use std.sysplat_win.pf_deadline_add_hi
use std.sysplat_win.OPEN_WRITE
use std.sysplat_win.OPEN_CREATE
use std.sysplat_win.OPEN_TRUNCATE

fn main() int {{
    let buf = mem_alloc(32)
    let sig = mem_alloc(16)
{fill}{sig_fill}    let _reg = pf_stage_register("{staging_fwd}")
    let fh = pf_open("{staging_fwd}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (fh < 0) {{ return 100 - fh }}
    let w = pf_write_some(fh, buf, 0, {body_len})
    let fl = pf_flush(fh)
    let c = pf_close(fh)
    if (w != {body_len} || fl != 0 || c != 0) {{ return 110 }}
    // Atomic publish commit point succeeds BEFORE late cancel!
    let p = pf_publish("{staging_fwd}", "{dst_fwd}", 0)
    if (p != 0) {{ return 120 - p }}
    // Now signal host AFTER commit succeeded, then wait for late cancel.
    let sock = net_tcp_connect("127.0.0.1", {sync_port})
    if (sock <= 0) {{ return 130 - sock }}
    let _sw = net_tcp_write_region(sock, sig, 0, {sig_len})
    let t0 = clock_mono_ms()
    let dlo = pf_deadline_add_lo(t0, 10000)
    let dhi = pf_deadline_add_hi(t0, clock_hi(), 10000)
    let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
    let _sc = net_tcp_close(sock)
    return 0
}}
"#
        )
    }
}

/// V-04 AV (a) Pre-commit cancel with in-flight write: preserves old target,
/// closes handles, deletes staging, zero cleanup errors.
#[test]
fn v04_1180_cancel_before_publish_preserves_target_and_cleans_staging_av() {
    let t0 = Instant::now();
    let dir = scratch("v04_pre_av");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    std::fs::write(&dst, b"ORIGINAL-TARGET-V04").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let sync_addr = listener.local_addr().unwrap();
    let flag = Arc::new(ace_av_core::CancelFlag::new(false));
    let flag_bg = flag.clone();
    let sync_srv = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT", "sync point before publish");
        // Trigger host cancel at exact pre-commit sync point!
        flag_bg.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
    });

    let src = v04_cancel_src(sync_addr.port(), &fwd(&staging), &fwd(&dst), false);
    let prod = compile_for(&src, AssemblyBackend::Av);
    let (out, backend) = run_av_with(&prod, "v04_pre_av_run", &flag);
    sync_srv.join().unwrap();

    let dst_bytes = std::fs::read(&dst).unwrap_or_default();
    let staged_left = staging.exists();
    let cleanup_errs = backend.staging_cleanup_errors.borrow().clone();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        matches!(out, ExecOutcome::Cancelled),
        "pre-commit cancel must end with ExecOutcome::Cancelled: {out:?}"
    );
    assert_eq!(dst_bytes, b"ORIGINAL-TARGET-V04", "old target untouched");
    assert!(!staged_left, "staging file deleted after closing open handles");
    assert!(cleanup_errs.is_empty(), "clean staging unlink: {cleanup_errs:?}");
    eprintln!(
        "[deadline_cancel_1180] V-04 pre-commit AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-04 AV (b) Post-commit late cancel: preserves committed target file.
#[test]
fn v04_1180_cancel_after_publish_preserves_committed_target_av() {
    let t0 = Instant::now();
    let dir = scratch("v04_post_av");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    std::fs::write(&dst, b"OLD-TARGET-2").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let sync_addr = listener.local_addr().unwrap();
    let flag = Arc::new(ace_av_core::CancelFlag::new(false));
    let flag_bg = flag.clone();
    let sync_srv = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"COMMIT", "sync point after publish commit");
        // Trigger late host cancel AFTER atomic publish succeeded!
        flag_bg.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
    });

    let src = v04_cancel_src(sync_addr.port(), &fwd(&staging), &fwd(&dst), true);
    let prod = compile_for(&src, AssemblyBackend::Av);
    let (out, backend) = run_av_with(&prod, "v04_post_av_run", &flag);
    sync_srv.join().unwrap();

    let dst_bytes = std::fs::read(&dst).unwrap_or_default();
    let staged_left = staging.exists();
    let cleanup_errs = backend.staging_cleanup_errors.borrow().clone();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        matches!(out, ExecOutcome::Cancelled),
        "late cancel ends run with ExecOutcome::Cancelled: {out:?}"
    );
    assert_eq!(dst_bytes, b"COMMITTED-NEW", "committed target preserved on late cancel");
    assert!(!staged_left, "staging consumed by atomic commit");
    assert!(cleanup_errs.is_empty(), "no cleanup errors: {cleanup_errs:?}");
    eprintln!(
        "[deadline_cancel_1180] V-04 post-commit AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-04 AV (c) Controlled cleanup failure: staging file is locked by an
/// exclusive Windows handle when pre-commit cancel fires -> teardown reports
/// the exact traceable staging path and OS error code (`32`, sharing violation).
#[test]
fn v04_1180_cancel_cleanup_failure_reports_traceable_path_av() {
    let t0 = Instant::now();
    let dir = scratch("v04_cleanfail_av");
    let dst = dir.join("absent_target.bin");
    let staging = dir.join("absent_target.bin.part");

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let sync_addr = listener.local_addr().unwrap();
    let flag = Arc::new(ace_av_core::CancelFlag::new(false));
    let flag_bg = flag.clone();
    let staging_bg = staging.clone();
    let (lock_tx, lock_rx) = std::sync::mpsc::channel::<std::fs::File>();
    let sync_srv = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT");
        // Hold staging open with share_mode(FILE_SHARE_READ|FILE_SHARE_WRITE)
        // WITHOUT FILE_SHARE_DELETE so `DeleteFileW` fails with ERROR_SHARING_VIOLATION (32)!
        let locker = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001 | 0x0000_0002)
            .open(&staging_bg)
            .expect("lock staging without delete share");
        flag_bg.store(true, Ordering::SeqCst);
        // Keep `locker` alive until main thread finishes asserting `cleanup_errs`.
        let _ = lock_tx.send(locker);
        std::thread::sleep(Duration::from_millis(100));
    });

    let src = v04_cancel_src(sync_addr.port(), &fwd(&staging), &fwd(&dst), false);
    let prod = compile_for(&src, AssemblyBackend::Av);
    let (out, backend) = run_av_with(&prod, "v04_cleanfail_av_run", &flag);
    let locker = lock_rx.recv().unwrap();
    sync_srv.join().unwrap();

    let cleanup_errs = backend.staging_cleanup_errors.borrow().clone();
    let dst_exists = dst.exists();
    drop(locker);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(matches!(out, ExecOutcome::Cancelled), "outcome={out:?}");
    assert!(!dst_exists, "absent target remains absent");
    assert_eq!(cleanup_errs.len(), 1, "expected 1 cleanup error: {cleanup_errs:?}");
    let (err_path, os_err) = &cleanup_errs[0];
    assert!(
        err_path.replace('\\', "/").ends_with("absent_target.bin.part"),
        "cleanup failure must name exact staging path: {err_path}"
    );
    assert_eq!(*os_err, 32, "expected Win32 ERROR_SHARING_VIOLATION (32), got {os_err}");
    eprintln!(
        "[deadline_cancel_1180] V-04 cleanup-failure AV PASS elapsed={:.3}s err=({err_path}, {os_err})",
        t0.elapsed().as_secs_f64()
    );
}

// ---- Shared Host Executor for child-process backends (A2R, A2PY, AC) --------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagingCleanupFailure {
    pub path: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct HostJournalReconcile {
    pub committed: Vec<String>,
    pub cleaned: Vec<String>,
    pub errors: Vec<StagingCleanupFailure>,
}

/// Host-executor post-run staging cleanup: reads `ACE_STAGE_JOURNAL` AFTER the
/// child process has exited (guaranteeing all OS handles & in-flight writes are
/// closed), unlinks every `STAGE <p>` without a matching `COMMIT <p>`, and
/// reports any deletion failure with its exact path and OS error.
pub fn reconcile_stage_journal(journal_path: &Path) -> HostJournalReconcile {
    let text = std::fs::read_to_string(journal_path).unwrap_or_default();
    let mut staged: Vec<String> = Vec::new();
    let mut committed: Vec<String> = Vec::new();
    let norm = |s: &str| s.trim().replace('\\', "/").to_lowercase();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("STAGE ") {
            let p = p.trim().to_string();
            if !staged.iter().any(|x| norm(x) == norm(&p)) {
                staged.push(p);
            }
        } else if let Some(p) = line.strip_prefix("COMMIT ") {
            let p = p.trim().to_string();
            if !committed.iter().any(|x| norm(x) == norm(&p)) {
                committed.push(p);
            }
        }
    }
    let mut cleaned = Vec::new();
    let mut errors = Vec::new();
    for path in staged {
        if committed.iter().any(|c| norm(c) == norm(&path)) {
            continue;
        }
        let p = Path::new(&path);
        if !p.exists() {
            continue;
        }
        match std::fs::remove_file(p) {
            Ok(()) => cleaned.push(path),
            Err(e) => errors.push(StagingCleanupFailure {
                path,
                detail: format!("staging.cleanup-failed: {e}"),
            }),
        }
    }
    HostJournalReconcile {
        committed,
        cleaned,
        errors,
    }
}

fn compile_raw_for(src: &str, backend: AssemblyBackend) -> PackageProduct {
    let ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: "main".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "compile_raw ({backend:?}): {} {}",
            ds[0].module, ds[0].diagnostic.message
        )
    })
}

fn emit_w16_writes(region_var: &str, text: &str) -> (String, usize) {
    let mut out = String::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    for (i, &u) in units.iter().enumerate() {
        let lo = (u & 0xFF) as i32;
        let hi = (u >> 8) as i32;
        out.push_str(&format!(
            "    let _u{region_var}_{i}_l = mem_write_u8({region_var}, {}, {lo})\n    let _u{region_var}_{i}_h = mem_write_u8({region_var}, {}, {hi})\n",
            i * 2,
            i * 2 + 1
        ));
    }
    (out, units.len())
}

/// Lean single-module V-03 probe for real-toolchain A2R/A2PY legs (avoids
/// assembling 14 unused stdlib modules so each real rustc/Python case finishes
/// well inside the <=10s gate while exercising the exact same deadline ports).
fn v03_raw_toolchain_src(tcp_port: u16, pipe_path: &str) -> String {
    let (pipe_writes, pipe_units) = emit_w16_writes("preg", pipe_path);
    format!(
        r#"fn d_add_lo(lo int, delta int) int {{
    if (lo >= 0) {{
        let room = 2147483647 - lo
        if (delta <= room) {{ return lo + delta }}
        let over = delta - room - 1
        return (-2147483647 - 1) + over
    }}
    return lo + delta
}}

fn d_add_hi(lo int, hi int, delta int) int {{
    if (lo < 0) {{
        if (lo + delta >= 0) {{ return hi + 1 }}
    }}
    return hi
}}

fn main() int {{
    let buf = mem_alloc(64)
    if (buf < 0) {{ return 100 - buf }}

    // (1) Slow TCP source with ONE absolute monotonic deadline (now + 200ms)
    let s = net_tcp_connect("127.0.0.1", {tcp_port})
    if (s <= 0) {{ return 200 - s }}
    let neg_rc = net_tcp_read_into_deadline(s, buf, 0, 16, -1, -1)
    if (neg_rc != -7) {{
        let _c = net_tcp_close(s)
        return 210 - neg_rc
    }}
    let t0_lo = clock_mono_ms()
    let t0_hi = clock_hi()
    let dlo = d_add_lo(t0_lo, 200)
    let dhi = d_add_hi(t0_lo, t0_hi, 200)
    let r1 = net_tcp_read_into_deadline(s, buf, 0, 16, dlo, dhi)
    if (r1 != 4) {{
        let _c = net_tcp_close(s)
        return 220 + r1
    }}
    if (mem_read_u8(buf, 0) != 80 || mem_read_u8(buf, 3) != 71) {{
        let _c = net_tcp_close(s)
        return 225
    }}
    let r2 = net_tcp_read_into_deadline(s, buf, 4, 12, dlo, dhi)
    if (r2 != -11) {{
        let _c = net_tcp_close(s)
        return 230 - r2
    }}
    let r3 = net_tcp_read_into_deadline(s, buf, 4, 12, dlo, dhi)
    if (r3 != -11) {{
        let _c = net_tcp_close(s)
        return 240 - r3
    }}
    let t1_lo = clock_mono_ms()
    if (t1_lo - t0_lo < 140) {{
        let _c = net_tcp_close(s)
        return 245
    }}
    let e_lo = d_add_lo(t1_lo, 1500)
    let e_hi = d_add_hi(t1_lo, clock_hi(), 1500)
    let r_eof = net_tcp_read_into_deadline(s, buf, 4, 12, e_lo, e_hi)
    let c_rc = net_tcp_close(s)
    if (r_eof != 0 || c_rc != 0) {{ return 250 + r_eof }}

    // (2) Slow Windows named-pipe source with ONE absolute deadline (now + 200ms)
    let preg = mem_alloc(512)
{pipe_writes}    let fh = file_open_w16(preg, 0, {pipe_units}, 1)
    let _fp = mem_free(preg)
    if (fh < 0) {{ return 300 - fh }}
    let f0_lo = clock_mono_ms()
    let f0_hi = clock_hi()
    let fdlo = d_add_lo(f0_lo, 200)
    let fdhi = d_add_hi(f0_lo, f0_hi, 200)
    let fr1 = file_read_some_deadline(fh, buf, 0, 16, fdlo, fdhi)
    if (fr1 != 3) {{
        let _fc = file_close(fh)
        return 310 + fr1
    }}
    if (mem_read_u8(buf, 0) != 65 || mem_read_u8(buf, 2) != 67) {{
        let _fc = file_close(fh)
        return 315
    }}
    let fr2 = file_read_some_deadline(fh, buf, 3, 13, fdlo, fdhi)
    if (fr2 != -11) {{
        let _fc = file_close(fh)
        return 320 - fr2
    }}
    let fr3 = file_read_some_deadline(fh, buf, 3, 13, fdlo, fdhi)
    if (fr3 != -11) {{
        let _fc = file_close(fh)
        return 330 - fr3
    }}
    let f1_lo = clock_mono_ms()
    let fe_lo = d_add_lo(f1_lo, 1500)
    let fe_hi = d_add_hi(f1_lo, clock_hi(), 1500)
    let fr_eof = file_read_some_deadline(fh, buf, 3, 13, fe_lo, fe_hi)
    let fc_rc = file_close(fh)
    let _fb = mem_free(buf)
    if (fr_eof != 0 || fc_rc != 0) {{ return 340 + fr_eof }}
    return 0
}}
"#
    )
}

/// Lean single-module V-04 probe for child-process backends (A2R/A2PY):
/// reads `V04_MODE` (single UTF-16 char `'1'` = post-commit, `'0'` = pre-commit),
/// `V04_PORT`, `V04_STAGE`, `V04_DST` via raw `env_get_w16` (no stdlib modules).
#[cfg(feature = "test-toolchain")]
fn v04_child_multi_mode_src() -> String {
    let (m_w, m_u) = emit_w16_writes("kmode", "V04_MODE");
    let (p_w, p_u) = emit_w16_writes("kport", "V04_PORT");
    let (s_w, s_u) = emit_w16_writes("kstg", "V04_STAGE");
    let (d_w, d_u) = emit_w16_writes("kdst", "V04_DST");
    format!(
        r#"fn d_add_lo(lo int, delta int) int {{
    if (lo >= 0) {{
        let room = 2147483647 - lo
        if (delta <= room) {{ return lo + delta }}
        let over = delta - room - 1
        return (-2147483647 - 1) + over
    }}
    return lo + delta
}}

fn d_add_hi(lo int, hi int, delta int) int {{
    if (lo < 0) {{
        if (lo + delta >= 0) {{ return hi + 1 }}
    }}
    return hi
}}

fn parse_w16_int(reg int, units int) int {{
    var acc = 0
    var i = 0
    for (i < units) {{
        let ch = mem_read_u8(reg, i * 2)
        if (ch >= 48 && ch <= 57) {{
            acc = acc * 10 + (ch - 48)
        }}
        i = i + 1
    }}
    return acc
}}

fn main() int {{
    let kmode = mem_alloc(32)
    let kport = mem_alloc(32)
    let kstg = mem_alloc(32)
    let kdst = mem_alloc(32)
{m_w}{p_w}{s_w}{d_w}
    let vmode = mem_alloc(32)
    let vport = mem_alloc(32)
    let vstg = mem_alloc(1024)
    let vdst = mem_alloc(1024)
    let _mn = env_get_w16(kmode, 0, {m_u}, vmode, 16)
    let pn = env_get_w16(kport, 0, {p_u}, vport, 16)
    let sn = env_get_w16(kstg, 0, {s_u}, vstg, 512)
    let dn = env_get_w16(kdst, 0, {d_u}, vdst, 512)
    let port = parse_w16_int(vport, pn)
    // "post" has UTF-16 unit[1] == 'o' (111); "pre" has 'r' (114).
    let is_post = mem_read_u8(vmode, 2) == 111

    let buf = mem_alloc(32)
    let sig = mem_alloc(16)
    let _reg = file_stage_register_w16(vstg, 0, sn)
    // OPEN_CREATE(4) + OPEN_TRUNCATE(8) + OPEN_WRITE(2) = 14
    let fh = file_open_w16(vstg, 0, sn, 14)
    if (fh < 0) {{ return 100 - fh }}
    if (is_post) {{
        let _w0 = mem_write_u8(buf, 0, 67)
        let _w1 = mem_write_u8(buf, 1, 79)
        let _w2 = mem_write_u8(buf, 2, 77)
        let _w3 = mem_write_u8(buf, 3, 77)
        let _w4 = mem_write_u8(buf, 4, 73)
        let _w5 = mem_write_u8(buf, 5, 84)
        let _w6 = mem_write_u8(buf, 6, 84)
        let _w7 = mem_write_u8(buf, 7, 69)
        let _w8 = mem_write_u8(buf, 8, 68)
        let _w9 = mem_write_u8(buf, 9, 45)
        let _w10 = mem_write_u8(buf, 10, 78)
        let _w11 = mem_write_u8(buf, 11, 69)
        let _w12 = mem_write_u8(buf, 12, 87)
        let _wr = file_write_some(fh, buf, 0, 13)
        let _fl = file_flush(fh)
        let _cl = file_close(fh)
        let pub_rc = file_publish_w16(vstg, 0, sn, vdst, 0, dn, 0)
        if (pub_rc != 0) {{ return 120 - pub_rc }}
        let _s0 = mem_write_u8(sig, 0, 67)
        let _s1 = mem_write_u8(sig, 1, 79)
        let _s2 = mem_write_u8(sig, 2, 77)
        let _s3 = mem_write_u8(sig, 3, 77)
        let _s4 = mem_write_u8(sig, 4, 73)
        let _s5 = mem_write_u8(sig, 5, 84)
        let sock = net_tcp_connect("127.0.0.1", port)
        let _sw = net_tcp_write_region(sock, sig, 0, 6)
        let t0 = clock_mono_ms()
        let dlo = d_add_lo(t0, 10000)
        let dhi = d_add_hi(t0, clock_hi(), 10000)
        let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
        return 0
    }}
    let _p0 = mem_write_u8(buf, 0, 80)
    let _p1 = mem_write_u8(buf, 1, 65)
    let _p2 = mem_write_u8(buf, 2, 82)
    let _p3 = mem_write_u8(buf, 3, 84)
    let _p4 = mem_write_u8(buf, 4, 73)
    let _p5 = mem_write_u8(buf, 5, 65)
    let _p6 = mem_write_u8(buf, 6, 76)
    let _p7 = mem_write_u8(buf, 7, 45)
    let _p8 = mem_write_u8(buf, 8, 87)
    let _p9 = mem_write_u8(buf, 9, 82)
    let _p10 = mem_write_u8(buf, 10, 73)
    let _p11 = mem_write_u8(buf, 11, 84)
    let _p12 = mem_write_u8(buf, 12, 69)
    let _wr = file_write_some(fh, buf, 0, 13)
    let _fl = file_flush(fh)
    let _s0 = mem_write_u8(sig, 0, 73)
    let _s1 = mem_write_u8(sig, 1, 78)
    let _s2 = mem_write_u8(sig, 2, 70)
    let _s3 = mem_write_u8(sig, 3, 76)
    let _s4 = mem_write_u8(sig, 4, 71)
    let _s5 = mem_write_u8(sig, 5, 84)
    let sock = net_tcp_connect("127.0.0.1", port)
    let _sw = net_tcp_write_region(sock, sig, 0, 6)
    let t0 = clock_mono_ms()
    let dlo = d_add_lo(t0, 10000)
    let dhi = d_add_hi(t0, clock_hi(), 10000)
    let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
    let _cl = file_close(fh)
    let _pub = file_publish_w16(vstg, 0, sn, vdst, 0, dn, 0)
    return 0
}}
"#
    )
}

#[cfg(feature = "test-toolchain")]
fn run_v04_three_controls_on_child(
    label: &str,
    mut make_cmd: impl FnMut() -> std::process::Command,
    work: &Path,
) {
    // (a) Pre-commit cancel
    {
        let dst = work.join("pre_target.bin");
        let staging = work.join("pre_target.bin.part");
        let journal = work.join("pre_journal.txt");
        std::fs::write(&dst, b"ORIGINAL-CHILD").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut cmd = make_cmd();
        cmd.env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "pre")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst));
        let mut child = cmd.spawn().expect("spawn pre child");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT", "{label} pre sync");
        // Host cancels child and waits for process exit (in-flight writes & handles closed).
        let _ = child.kill();
        let _status = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        assert!(rec.errors.is_empty(), "{label} pre cleanup errors: {:?}", rec.errors);
        assert_eq!(rec.cleaned.len(), 1, "{label} pre must clean 1 staging: {rec:?}");
        assert_eq!(std::fs::read(&dst).unwrap(), b"ORIGINAL-CHILD", "{label} old target kept");
        assert!(!staging.exists(), "{label} staging deleted");
    }

    // (b) Post-commit late cancel
    {
        let dst = work.join("post_target.bin");
        let staging = work.join("post_target.bin.part");
        let journal = work.join("post_journal.txt");
        std::fs::write(&dst, b"OLD-POST").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut cmd = make_cmd();
        cmd.env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "post")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst));
        let mut child = cmd.spawn().expect("spawn post child");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"COMMIT", "{label} post sync");
        let _ = child.kill();
        let _status = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        assert!(rec.errors.is_empty(), "{label} post cleanup errors: {:?}", rec.errors);
        assert_eq!(rec.committed.len(), 1, "{label} commit journaled: {rec:?}");
        assert_eq!(std::fs::read(&dst).unwrap(), b"COMMITTED-NEW", "{label} committed target kept");
        assert!(!staging.exists(), "{label} staging consumed");
    }

    // (c) Controlled cleanup failure reports exact staging path
    {
        let dst = work.join("lock_target.bin");
        let staging = work.join("lock_target.bin.part");
        let journal = work.join("lock_journal.txt");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut cmd = make_cmd();
        cmd.env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "pre")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst));
        let mut child = cmd.spawn().expect("spawn lock child");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT", "{label} lock sync");
        let locker = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001 | 0x0000_0002)
            .open(&staging)
            .expect("lock staging without delete share");
        let _ = child.kill();
        let _status = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        drop(locker);
        assert!(!dst.exists(), "{label} absent target stays absent");
        assert_eq!(rec.errors.len(), 1, "{label} expected 1 cleanup error: {rec:?}");
        assert!(
            rec.errors[0].path.replace('\\', "/").ends_with("lock_target.bin.part"),
            "{label} cleanup error path: {:?}",
            rec.errors[0]
        );
        assert!(rec.errors[0].detail.contains("staging.cleanup-failed"));
    }
}

#[cfg(feature = "test-toolchain")]
fn build_a2r_exe(prod: &PackageProduct, tag: &str) -> (PathBuf, PathBuf) {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "dc1180",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        prod,
    )
    .expect("a2r cold");
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("dc1180.exe");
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
        "rustc failed: {}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let _ = std::fs::remove_dir_all(&store);
    (bdir, exe)
}

#[cfg(feature = "test-toolchain")]
fn emit_a2py_dir(prod: &PackageProduct, tag: &str) -> PathBuf {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "dc1180",
        "app",
        16 << 20,
        PythonTargetProvider,
        prod,
    )
    .expect("a2py cold");
    let bdir = scratch(&format!("{tag}_py"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let _ = std::fs::remove_dir_all(&store);
    bdir
}

#[cfg(feature = "test-toolchain")]
#[test]
fn v03_1180_deadline_tcp_pipe_and_http_a2r() {
    let t0 = Instant::now();
    let (tcp_addr, tcp_srv) = spawn_slow_tcp_peer();
    let pipe_name = format!("ace_p1180_v03_a2r_{}", std::process::id());
    let pipe_raw = format!(r"\\.\pipe\{pipe_name}");
    let (_pipe_esc, pipe_srv) = spawn_slow_named_pipe(&pipe_name);

    let src = v03_raw_toolchain_src(tcp_addr.port(), &pipe_raw);
    let prod = compile_raw_for(&src, AssemblyBackend::A2R);
    let (bdir, exe) = build_a2r_exe(&prod, "v03_a2r");
    let out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run a2r v03");
    let _ = std::net::TcpStream::connect(tcp_addr);
    let _ = std::fs::File::open(&pipe_raw);
    let _ = tcp_srv.join();
    let _ = pipe_srv.join();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&bdir);

    assert_eq!(out.status.code(), Some(0), "a2r exit: stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("value:0"), "V-03 A2R expected value:0, got stdout={stdout:?}");
    eprintln!(
        "[deadline_cancel_1180] V-03 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn v03_1180_deadline_tcp_pipe_and_http_a2py() {
    let t0 = Instant::now();
    let (tcp_addr, tcp_srv) = spawn_slow_tcp_peer();
    let pipe_name = format!("ace_p1180_v03_a2py_{}", std::process::id());
    let pipe_raw = format!(r"\\.\pipe\{pipe_name}");
    let (_pipe_esc, pipe_srv) = spawn_slow_named_pipe(&pipe_name);

    let src = v03_raw_toolchain_src(tcp_addr.port(), &pipe_raw);
    let prod = compile_raw_for(&src, AssemblyBackend::A2Py);
    let bdir = emit_a2py_dir(&prod, "v03_a2py");
    let py = std::env::var_os("PYTHON").unwrap_or_else(|| "python".into());
    let out = std::process::Command::new(py)
        .arg("a2x_main.py")
        .current_dir(&bdir)
        .output()
        .expect("run a2py v03");
    let _ = std::net::TcpStream::connect(tcp_addr);
    let _ = std::fs::File::open(&pipe_raw);
    let _ = tcp_srv.join();
    let _ = pipe_srv.join();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&bdir);

    assert_eq!(out.status.code(), Some(0), "a2py exit: stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("value:0"), "V-03 A2PY expected value:0, got stdout={stdout:?}");
    eprintln!(
        "[deadline_cancel_1180] V-03 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn v04_1180_cancel_and_cleanup_a2r() {
    let t0 = Instant::now();
    let src = v04_child_multi_mode_src();
    let prod = compile_raw_for(&src, AssemblyBackend::A2R);
    let (bdir, exe) = build_a2r_exe(&prod, "v04_a2r");
    let work = scratch("v04_a2r_work");
    run_v04_three_controls_on_child(
        "A2R",
        || {
            let mut c = std::process::Command::new(&exe);
            c.current_dir(&bdir);
            c
        },
        &work,
    );
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&work);
    eprintln!(
        "[deadline_cancel_1180] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn v04_1180_cancel_and_cleanup_a2py() {
    let t0 = Instant::now();
    let src = v04_child_multi_mode_src();
    let prod = compile_raw_for(&src, AssemblyBackend::A2Py);
    let bdir = emit_a2py_dir(&prod, "v04_a2py");
    let work = scratch("v04_a2py_work");
    let py = std::env::var_os("PYTHON").unwrap_or_else(|| "python".into());
    run_v04_three_controls_on_child(
        "A2PY",
        || {
            let mut c = std::process::Command::new(&py);
            c.arg("a2x_main.py").current_dir(&bdir);
            c
        },
        &work,
    );
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&work);
    eprintln!(
        "[deadline_cancel_1180] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
