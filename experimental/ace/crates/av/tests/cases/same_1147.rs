//! PLAN-1147 T-08: ONE ordinary multi-file project, through the formal
//! packages entry, closes buffer -> file -> TCP -> close on AV, A2R and A2PY.
//! The host is the independent peer: it serves the loopback, checks the bytes
//! it received, and re-reads the file the program left behind.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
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
use std::path::{Path, PathBuf};

const WIRE: &str = r#"
// The helper module of the ordinary project: payload fill/verify and the
// loopback pump used over one buffer region.
pub fn fill(region int, n int, k int) int {
    if (k + 8 <= n) {
        let a = mem_write_u8(region, k, k % 251)
        let b = mem_write_u8(region, k + 1, (k + 1) % 251)
        let c = mem_write_u8(region, k + 2, (k + 2) % 251)
        let d = mem_write_u8(region, k + 3, (k + 3) % 251)
        let e = mem_write_u8(region, k + 4, (k + 4) % 251)
        let f = mem_write_u8(region, k + 5, (k + 5) % 251)
        let g = mem_write_u8(region, k + 6, (k + 6) % 251)
        let h = mem_write_u8(region, k + 7, (k + 7) % 251)
        return fill(region, n, k + 8)
    }
    if (k >= n) {
        return 0
    }
    let one = mem_write_u8(region, k, k % 251)
    return fill(region, n, k + 1)
}

pub fn check(region int, n int, k int) int {
    if (k + 4 <= n) {
        let a = mem_read_u8(region, k)
        let b = mem_read_u8(region, k + 1)
        let c = mem_read_u8(region, k + 2)
        let d = mem_read_u8(region, k + 3)
        if (a != k % 251) { return k }
        if (b != (k + 1) % 251) { return k + 1 }
        if (c != (k + 2) % 251) { return k + 2 }
        if (d != (k + 3) % 251) { return k + 3 }
        return check(region, n, k + 4)
    }
    if (k >= n) {
        return -1
    }
    let one = mem_read_u8(region, k)
    if (one != k % 251) { return k }
    return check(region, n, k + 1)
}

fn read_bounded(sock int, region int, n int, round int) int {
    if (round >= 40) { return -10 }
    let got = net_tcp_read_into(sock, region, 0, n)
    if (got == -10) {
        let z = sleep_ms(5)
        return read_bounded(sock, region, n, round + 1)
    }
    return got
}

pub fn pump(sock int, obuf int, ibuf int, n int) int {
    let w = net_tcp_write_region(sock, obuf, 0, n)
    if (w != n) { return 1000 + w }
    let got = read_bounded(sock, ibuf, n, 0)
    if (got != n) { return 2000 + got }
    let bad = check(ibuf, n, 0)
    if (bad >= 0) { return 3000 + bad }
    return 0
}
"#;

const MAIN: &str = r#"
use std.buffer.create
use std.buffer.write_u8
use std.buffer.read_u8
use wire.fill
use wire.check
use wire.pump
use std.sysplat_win.pf_open
use std.sysplat_win.pf_read_some
use std.sysplat_win.pf_write_some
use std.sysplat_win.pf_flush
use std.sysplat_win.pf_close
use std.sysplat_win.OPEN_READ
use std.sysplat_win.OPEN_WRITE
use std.sysplat_win.OPEN_CREATE
use std.sysplat_win.OPEN_TRUNCATE
use std.time.sleep_ms

fn main() int {
    let obuf = create(512)
    if (obuf < 0) { return 100 - obuf }
    let f = fill(obuf, 300, 0)
    if (f != 0) { return 150 - f }

    // 1. buffer -> file
    let h = pf_open("__PATH__", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) { return 200 - h }
    var off = 0
    var wrc = 0
    for off < 300 {
        let w = pf_write_some(h, obuf, off, 300 - off)
        if (w <= 0) { wrc = w }
        if (w > 0) { off = off + w }
        if (wrc != 0) { off = 300 }
    }
    let fl = pf_flush(h)
    let c = pf_close(h)
    if (wrc != 0) { return 300 - wrc }
    if (fl != 0) { return 350 - fl }
    if (c != 0) { return 400 - c }

    // 2. reopen -> buffer -> verify
    let ibuf = create(512)
    if (ibuf < 0) { return 500 - ibuf }
    let rd = pf_open("__PATH__", OPEN_READ())
    if (rd < 0) { return 600 - rd }
    let n = pf_read_some(rd, ibuf, 0, 300)
    let c2 = pf_close(rd)
    if (n != 300) { return 700 + n }
    if (c2 != 0) { return 750 - c2 }
    let bad = check(ibuf, 300, 0)
    if (bad >= 0) { return 800 + bad }

    // 3. buffer -> TCP -> echo -> buffer -> verify -> close
    let sock = net_tcp_connect("127.0.0.1", __PORT__)
    if (sock <= 0) { return 900 - sock }
    let p = pump(sock, obuf, ibuf, 300)
    let cs = net_tcp_close(sock)
    if (p != 0) { return 1000 - p }
    if (cs != 0) { return 1100 - cs }
    return 0
}
"#;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/same1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(dir: &Path, path: &Path, port: u16) {
    std::fs::write(dir.join("wire.at"), WIRE).unwrap();
    let main = MAIN
        .replace("__PATH__", &fwd(path))
        .replace("__PORT__", &port.to_string());
    std::fs::write(dir.join("main.at"), main).unwrap();
}

fn compile(dir: &Path, backend: AssemblyBackend) -> PackageProduct {
    // The ordinary project is TWO files; the std system set (buffer,
    // bytestream, file, time) is assembled by the same sys inputs call.
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[
            ("main.at".to_string(), std::fs::read_to_string(dir.join("main.at")).unwrap()),
            ("wire.at".to_string(), std::fs::read_to_string(dir.join("wire.at")).unwrap()),
        ],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {}",
                ds[0].module, ds[0].diagnostic.message
            )
        })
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

fn expected(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// The independent peer: read `n` bytes, echo them, then wait for EOF.
fn echo_peer(
    listener: TcpListener,
    n: usize,
) -> (std::net::SocketAddr, std::thread::JoinHandle<(usize, Vec<u8>)>) {
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 512];
        while got.len() < n {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => got.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let _ = conn.write_all(&got);
        let _ = conn.flush();
        (got.len(), got)
    });
    (addr, handle)
}

fn run_av(prod: &PackageProduct, tag: &str) -> Value {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 64_000_000,
            wall: std::time::Duration::from_secs(60),
            ..ace_av_core::ExecLimits::default()
        },
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    }
}

#[test]
fn same_1147_project_closes_buffer_file_tcp_av() {
    let dir = scratch("av_proj");
    let data = dir.join("same.bin");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (addr, peer) = echo_peer(listener, 300);
    project(&dir, &data, addr.port());
    let prod = compile(&dir, AssemblyBackend::Av);
    let v = run_av(&prod, "av_store");
    let (seen, got) = peer.join().unwrap();
    let disk = std::fs::read(&data).unwrap_or_default();
    eprintln!("[same_1147] AV value={v:?} peer={seen} disk={} ", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "AV closes the whole project");
    assert_eq!(seen, 300, "the peer received the payload");
    assert_eq!(got, expected(300), "the peer's bytes are the buffer payload");
    assert_eq!(disk, expected(300), "the host re-reads the file byte-exact");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn same_1147_project_closes_buffer_file_tcp_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let dir = scratch("a2r_proj");
    let data = dir.join("same.bin");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (addr, peer) = echo_peer(listener, 300);
    project(&dir, &data, addr.port());
    let prod = compile(&dir, AssemblyBackend::A2R);
    let store = scratch("a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store, "same1147", "app", 16 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch("a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("same.exe");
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
    let (seen, got) = peer.join().unwrap();
    let disk = std::fs::read(&data).unwrap_or_default();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    eprintln!("[same_1147] A2R {text} peer={seen} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R closes the whole project: {text}");
    assert_eq!(seen, 300, "A2R peer received the payload");
    assert_eq!(got, expected(300), "A2R peer's bytes are the buffer payload");
    assert_eq!(disk, expected(300), "A2R file byte-exact");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn same_1147_project_closes_buffer_file_tcp_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let dir = scratch("a2py_proj");
    let data = dir.join("same.bin");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (addr, peer) = echo_peer(listener, 300);
    project(&dir, &data, addr.port());
    let prod = compile(&dir, AssemblyBackend::A2Py);
    let store = scratch("a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store, "same1147", "app", 16 << 20, PythonTargetProvider, &prod,
    )
    .unwrap();
    let pdir = scratch("a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let (seen, got) = peer.join().unwrap();
    let disk = std::fs::read(&data).unwrap_or_default();
    let text = format!(
        "exit={:?} stdout={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim()
    );
    eprintln!("[same_1147] A2PY {text} peer={seen} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY closes the whole project: {text}");
    assert_eq!(seen, 300, "A2PY peer received the payload");
    assert_eq!(got, expected(300), "A2PY peer's bytes are the buffer payload");
    assert_eq!(disk, expected(300), "A2PY file byte-exact");
}