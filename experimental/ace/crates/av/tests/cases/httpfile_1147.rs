//! PLAN-1147 T-09 slice 2: GET download -> same-directory staging ->
//! Content-Length accounting -> atomic publish, on the packages face.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/hf1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

const PRELUDE: &str = "use std.httpfile.download_to_staging
use std.sysplat_win.pf_publish
";

fn src(port: u16, staging: &str, dst: &str, mode: i32) -> String {
    // The request bytes are built numerically: a CRLF written as an escape in
    // a Rust string literal is normalised away, so the probe would send bare
    // LF and a real HTTP peer would wait for the terminator forever.
    let mut request: Vec<u8> = Vec::new();
    request.extend_from_slice(b"GET /f HTTP/1.1");
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Host: 127.0.0.1:");
    request.extend_from_slice(port.to_string().as_bytes());
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Connection: close");
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Accept-Encoding: identity");
    request.extend_from_slice(&[13, 10, 13, 10]);
    let mut pushes = String::new();
    for b in &request {
        pushes.push_str(&format!("    req.push({b})
"));
    }
    format!(
        "{PRELUDE}fn main() int {{
    let req = List<int>.new()
{pushes}    let rc = download_to_staging(\"127.0.0.1\", {port}, req, \"{staging}\", 0)
    if (rc != 0) {{ return 3000 + rc }}
    return pf_publish(\"{staging}\", \"{dst}\", {mode})
}}
"
    )
}

/// One request/response HTTP peer: `payload: Some` answers 200 with that body
/// and Content-Length, `None` answers 404 with an empty body.
fn http_peer(
    payload: Option<Vec<u8>>,
) -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == b"\r\n\r\n") {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        match payload {
            Some(body) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = conn.write_all(head.as_bytes());
                let _ = conn.write_all(&body);
                let _ = conn.flush();
                body.len()
            }
            None => {
                let head = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = conn.write_all(head.as_bytes());
                let _ = conn.flush();
                0
            }
        }
    });
    (addr, handle)
}

/// A 206 peer: serves `full[start..]` with Content-Range and Content-Length.
fn http_peer_range(
    full: Vec<u8>,
    start: usize,
) -> (std::net::SocketAddr, std::thread::JoinHandle<(usize, Vec<u8>)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        // The response head is built numerically: CRLF written as a Rust
        // string escape is normalised away by the source.
        let body = full[start..].to_vec();
        let mut head: Vec<u8> = Vec::new();
        head.extend_from_slice(b"HTTP/1.1 206 Partial Content");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Content-Length: ");
        head.extend_from_slice(body.len().to_string().as_bytes());
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Content-Range: bytes ");
        head.extend_from_slice(start.to_string().as_bytes());
        head.extend_from_slice(b"-");
        head.extend_from_slice((full.len() - 1).to_string().as_bytes());
        head.extend_from_slice(b"/");
        head.extend_from_slice(full.len().to_string().as_bytes());
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Connection: close");
        head.extend_from_slice(&[13, 10, 13, 10]);
        let _ = conn.write_all(&head);
        let _ = conn.write_all(&body);
        let _ = conn.flush();
        (body.len(), req)
    });
    (addr, handle)
}

/// The resume program: copy the target prefix into staging, resume the rest,
/// then commit. Every path is its own literal (the face moves Str on use).
fn resume_src(port: u16, staging: &str, dst: &str, offset: i32) -> String {
    let mut request: Vec<u8> = Vec::new();
    request.extend_from_slice(b"GET /f HTTP/1.1");
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Host: 127.0.0.1:");
    request.extend_from_slice(port.to_string().as_bytes());
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Range: bytes=");
    request.extend_from_slice(offset.to_string().as_bytes());
    request.extend_from_slice(b"-");
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Accept-Encoding: identity");
    request.extend_from_slice(&[13, 10, 13, 10]);
    resume_program(&request, port, staging, dst, offset, "resume_into_staging")
}

/// The If-Range resume: `resume_checked` refuses to send anything without a
/// strong validator, so the whole request (including the validator) is built
/// here and the entry inspects those exact bytes.
fn resume_if_src(
    port: u16,
    staging: &str,
    dst: &str,
    offset: i32,
    validator: Option<&str>,
    entry: &str,
) -> String {
    let mut request: Vec<u8> = Vec::new();
    request.extend_from_slice(b"GET /f HTTP/1.1");
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Host: 127.0.0.1:");
    request.extend_from_slice(port.to_string().as_bytes());
    request.extend_from_slice(&[13, 10]);
    request.extend_from_slice(b"Range: bytes=");
    request.extend_from_slice(offset.to_string().as_bytes());
    request.extend_from_slice(b"-");
    request.extend_from_slice(&[13, 10]);
    if let Some(v) = validator {
        request.extend_from_slice(b"If-Range: ");
        request.extend_from_slice(v.as_bytes());
        request.extend_from_slice(&[13, 10]);
    }
    request.extend_from_slice(b"Accept-Encoding: identity");
    request.extend_from_slice(&[13, 10, 13, 10]);
    resume_program(&request, port, staging, dst, offset, entry)
}

fn resume_program(
    request: &[u8],
    port: u16,
    staging: &str,
    dst: &str,
    offset: i32,
    entry: &str,
) -> String {
    let mut pushes = String::new();
    for b in request {
        pushes.push_str(&format!("    req.push({b})
"));
    }
    format!(
        "use std.httpfile.copy_prefix
use std.httpfile.{entry}
use std.sysplat_win.pf_publish
use std.sysplat_win.pf_delete
fn main() int {{
    let pre = copy_prefix(\"{dst}\", \"{staging}\", {offset})
    if (pre != {offset}) {{ return 1000 + pre }}
    let req = List<int>.new()
{pushes}    let got = {entry}(\"127.0.0.1\", {port}, req, \"{staging}\", {offset}, 0)
    if (got < 0) {{
        // A refused resume aborts the transaction: the half-built staging copy
        // must not survive (the target itself is untouched).
        let gone = pf_delete(\"{staging}\")
        return 3000 - got
    }}
    return pf_publish(\"{staging}\", \"{dst}\", 0)
}}"
    )
}

fn compile(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message)
        })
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
        &vec![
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
            "platform.net.connect".to_string(),
            "platform.net.write".to_string(),
            "platform.net.read".to_string(),
            "platform.net.close".to_string(),
        ],
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    }
}

fn body(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

#[test]
fn httpfile_1147_get_download_commits_atomically_av() {
    let dir = scratch("get");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(Some(body(300)));
    let prod = compile(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0));
    let v = run_av(&prod, "get_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] get v={v:?} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "GET download commits");
    assert_eq!(served, 300, "the peer sent the declared body");
    assert_eq!(disk, body(300), "the target is the body byte-exact");
    assert!(!staged, "the staging file is consumed by the commit");
}

#[test]
fn httpfile_1147_get_404_fails_without_target_av() {
    let dir = scratch("notfound");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(None);
    let prod = compile(&src(addr.port(), &fwd(&staging), &fwd(&dst), 1));
    let v = run_av(&prod, "notfound_store");
    let _ = peer.join().unwrap();
    let exists = dst.exists();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] 404 v={v:?} target={exists} staged={staged}");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 1904), "status 404 is surfaced as 1500 + 404, wrapped by the probe");
    assert!(!exists, "no target is created on a non-200");
    assert!(!staged, "no staging file is left behind");
}

#[test]
fn httpfile_1147_get_overwrites_existing_target_av() {
    let dir = scratch("overwrite");
    let dst = dir.join("target.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(Some(body(512)));
    let prod = compile(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0));
    let v = run_av(&prod, "overwrite_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] overwrite v={v:?} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "overwrite download commits");
    assert_eq!(disk, body(512), "the target is the new body");
}

// ---- A2R / A2PY legs: the same program and the same host HTTP peer ----

#[cfg(feature = "test-toolchain")]
fn compile_end(src: &str, backend: AssemblyBackend) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!("compile {backend:?}: {} {}", ds[0].module, ds[0].diagnostic.message)
        })
}

#[cfg(feature = "test-toolchain")]
fn run_a2r(src: &str, tag: &str) -> String {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile_end(src, AssemblyBackend::A2R);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "hf1147", "app", 32 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("hf.exe");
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
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[cfg(feature = "test-toolchain")]
fn run_a2py(src: &str, tag: &str) -> String {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile_end(src, AssemblyBackend::A2Py);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "hf1147", "app", 16 << 20, PythonTargetProvider, &prod,
    )
    .unwrap();
    let pdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    String::from_utf8_lossy(&run.stdout).trim().to_string()
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_get_download_a2r() {
    let dir = scratch("a2r");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(Some(body(300)));
    let text = run_a2r(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0), "a2r");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2R {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R GET commits: {text}");
    assert_eq!(served, 300);
    assert_eq!(disk, body(300), "A2R target byte-exact");
    assert!(!staged, "A2R staging consumed");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_get_404_a2r() {
    let dir = scratch("a2r404");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(None);
    let text = run_a2r(&src(addr.port(), &fwd(&staging), &fwd(&dst), 1), "a2r404");
    let _ = peer.join().unwrap();
    let exists = dst.exists();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2R 404 {text} target={exists} staged={staged}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:4904"), "A2R 404 surfaced: {text}");
    assert!(!exists && !staged, "A2R leaves nothing behind");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_get_download_a2py() {
    let dir = scratch("a2py");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let (addr, peer) = http_peer(Some(body(300)));
    let text = run_a2py(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0), "a2py");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2PY {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY GET commits: {text}");
    assert_eq!(served, 300);
    assert_eq!(disk, body(300), "A2PY target byte-exact");
    assert!(!staged, "A2PY staging consumed");
}

#[test]
fn httpfile_1147_resume_206_commits_the_complete_file_av() {
    let dir = scratch("resume");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let prod = compile(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100));
    let v = run_av(&prod, "resume_store");
    let (served, _req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] resume v={v:?} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "206 resume commits");
    assert_eq!(served, 200, "the peer served the remaining bytes");
    assert_eq!(disk, full, "the target is the complete file, byte-exact");
    assert!(!staged, "the staging file is consumed");
}

#[test]
fn httpfile_1147_resume_200_is_not_partial_av() {
    let dir = scratch("resume200");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    // A 200 response must NOT be spliced onto the prefix.
    let (addr, peer) = http_peer(Some(full.clone()));
    let prod = compile(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100));
    let v = run_av(&prod, "resume200_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] resume-200 v={v:?} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 28), "200 is NOT_PARTIAL (-28), wrapped");
    assert_eq!(disk, full[..100].to_vec(), "the existing target is untouched");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_resume_206_commits_a2r() {
    let dir = scratch("a2r_resume");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let text = run_a2r(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100), "a2r_resume");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2R resume {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(req.windows(12).any(|w| w == b"Range: bytes"), "the resume request carries Range");
    assert!(text.contains("value:0"), "A2R 206 resume commits: {text}");
    assert_eq!(served, 200, "the peer served the remaining bytes");
    assert_eq!(disk, full, "A2R target is the complete file");
    assert!(!staged, "A2R staging consumed");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_resume_206_commits_a2py() {
    let dir = scratch("a2py_resume");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let text = run_a2py(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100), "a2py_resume");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2PY resume {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(req.windows(12).any(|w| w == b"Range: bytes"), "the resume request carries Range");
    assert!(text.contains("value:0"), "A2PY 206 resume commits: {text}");
    assert_eq!(served, 200, "the peer served the remaining bytes");
    assert_eq!(disk, full, "A2PY target is the complete file");
    assert!(!staged, "A2PY staging consumed");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_resume_200_is_not_partial_a2r() {
    let dir = scratch("a2r_resume200");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer(Some(full.clone()));
    let text = run_a2r(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100), "a2r_resume200");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2R resume-200 {text} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:3028"), "A2R 200 is NOT_PARTIAL: {text}");
    assert_eq!(disk, full[..100].to_vec(), "A2R target untouched");
    assert!(!staged, "A2R staging is cleaned up by the probe");
}

#[test]
fn httpfile_1147_resume_wrong_range_start_is_refused_av() {
    let dir = scratch("resumerange");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    // The server answers a range that starts elsewhere: not spliceable.
    let (addr, peer) = http_peer_range(full.clone(), 50);
    let prod = compile(&resume_src(addr.port(), &fwd(&staging), &fwd(&dst), 100));
    let v = run_av(&prod, "resumerange_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] resume-bad-range v={v:?} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 29), "a wrong range start is BAD_RANGE (-29)");
    assert_eq!(disk, full[..100].to_vec(), "the existing target is untouched");
}

// ---- If-Range: the validator must be strong, and a mismatch is not spliced --

#[test]
fn httpfile_1147_resume_if_range_strong_commits_av() {
    let dir = scratch("ifrange");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let src = resume_if_src(addr.port(), &fwd(&staging), &fwd(&dst), 100, Some("\"v1\""), "resume_checked");
    let prod = compile(&src);
    let v = run_av(&prod, "ifrange_store");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] if-range v={v:?} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "a strong If-Range resume commits");
    assert_eq!(served, 200);
    assert!(
        req.windows(14).any(|w| w.eq_ignore_ascii_case(b"If-Range: \"v1\"")),
        "the request carries the strong validator"
    );
    assert_eq!(disk, full, "the target is the complete file");
    assert!(!staged, "the staging file is consumed");
}

#[test]
fn httpfile_1147_resume_weak_validator_is_refused_before_connect_av() {
    let dir = scratch("ifrangeweak");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    // No peer at all: the refusal must happen before a socket is opened.
    let src = resume_if_src(9, &fwd(&staging), &fwd(&dst), 100, Some("W/\"v1\""), "resume_checked");
    let prod = compile(&src);
    let v = run_av(&prod, "ifrangeweak_store");
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] weak-validator v={v:?} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 30), "a weak validator is WEAK_RANGE_VALIDATOR (-30)");
    assert_eq!(disk, full[..100].to_vec(), "the target is untouched");
    assert!(!staged, "the aborted staging copy is deleted");
}

#[test]
fn httpfile_1147_resume_missing_validator_is_refused_av() {
    let dir = scratch("ifrangenone");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let src = resume_if_src(9, &fwd(&staging), &fwd(&dst), 100, None, "resume_checked");
    let prod = compile(&src);
    let v = run_av(&prod, "ifrangenone_store");
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] no-validator v={v:?} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 31), "no validator is NO_RANGE_VALIDATOR (-31)");
    assert_eq!(disk, full[..100].to_vec(), "the target is untouched");
    assert!(!staged, "the aborted staging copy is deleted");
}

#[test]
fn httpfile_1147_resume_if_range_mismatch_200_is_not_committed_av() {
    let dir = scratch("ifrangemiss");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    // The validator no longer matches, so a real server re-sends the whole
    // representation with 200; splicing that onto the prefix is forbidden.
    let (addr, peer) = http_peer(Some(full.clone()));
    let src = resume_if_src(addr.port(), &fwd(&staging), &fwd(&dst), 100, Some("\"v2\""), "resume_checked");
    let prod = compile(&src);
    let v = run_av(&prod, "ifrangemiss_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] if-range-mismatch v={v:?} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 28), "200 is NOT_PARTIAL (-28), wrapped");
    assert_eq!(disk, full[..100].to_vec(), "the stale target is untouched");
    assert!(!staged, "the aborted staging copy is deleted");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_resume_if_range_strong_a2r() {
    let dir = scratch("a2r_ifrange");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let src = resume_if_src(addr.port(), &fwd(&staging), &fwd(&dst), 100, Some("\"v1\""), "resume_checked");
    let text = run_a2r(&src, "a2r_ifrange");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2R if-range {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R If-Range resume commits: {text}");
    assert!(req.windows(14).any(|w| w.eq_ignore_ascii_case(b"If-Range: \"v1\"")), "A2R sends the validator");
    assert_eq!(disk, full, "A2R target is the complete file");
    assert!(!staged, "A2R staging consumed");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_resume_if_range_strong_a2py() {
    let dir = scratch("a2py_ifrange");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let src = resume_if_src(addr.port(), &fwd(&staging), &fwd(&dst), 100, Some("\"v1\""), "resume_checked");
    let text = run_a2py(&src, "a2py_ifrange");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] A2PY if-range {text} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY If-Range resume commits: {text}");
    assert!(req.windows(14).any(|w| w.eq_ignore_ascii_case(b"If-Range: \"v1\"")), "A2PY sends the validator");
    assert_eq!(disk, full, "A2PY target is the complete file");
    assert!(!staged, "A2PY staging consumed");
}

// ---- streaming upload: raw and multipart, with a protocol receipt ---------

/// Builds a byte-list literal push block for `bytes`.
fn pushes(name: &str, bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in bytes {
        out.push_str(&format!("    {name}.push({b})\n"));
    }
    out
}

/// The upload program. `part`/`tail` are empty for raw. The probe reads the
/// receipt back and only returns 0 when the counts are the expected ones.
fn upload_src(
    port: u16,
    path: &str,
    file_len: i32,
    part: &[u8],
    tail: &[u8],
    receipt_status: i32,
    entry: &str,
) -> String {
    let mut head: Vec<u8> = Vec::new();
    head.extend_from_slice(b"PUT /up HTTP/1.1");
    head.extend_from_slice(&[13, 10]);
    head.extend_from_slice(b"Host: 127.0.0.1:");
    head.extend_from_slice(port.to_string().as_bytes());
    head.extend_from_slice(&[13, 10]);
    head.extend_from_slice(b"Connection: close");
    head.extend_from_slice(&[13, 10]);
    format!(
        "use std.httpfile.{entry}
fn rd32(r int, off int) int {{
    let a = mem_read_u8(r, off)
    let b = mem_read_u8(r, off + 1)
    let c = mem_read_u8(r, off + 2)
    let d = mem_read_u8(r, off + 3)
    if (a < 0 || b < 0 || c < 0 || d < 0) {{ return -1 }}
    return a + b * 256 + c * 65536 + d * 16777216
}}
fn main() int {{
    let rec = mem_alloc(32)
    if (rec < 0) {{ return 100 - rec }}
    let head = List<int>.new()
{head_pushes}    let part = List<int>.new()
{part_pushes}    let tail = List<int>.new()
{tail_pushes}    let b = transfer_begin(16777216)
    if (b != 0) {{ return 200 - b }}
    let rc = upload_file(\"127.0.0.1\", {port}, \"{path}\", head, part, tail, rec)
    let net = transfer_stat(2)
    let e = transfer_end()
    if (e != 0) {{ return 300 - e }}
    if (rc != 0) {{ return 3000 - rc }}
    let status = rd32(rec, 0)
    let bo = rd32(rec, 4)
    let total = rd32(rec, 8)
    let done = rd32(rec, 16)
    let ho = rd32(rec, 20)
    let hi = rd32(rec, 24)
    let bi = rd32(rec, 28)
    if (status != {receipt_status}) {{ return 4000 + status }}
    if (bo != {file_len}) {{ return 4100 + bo }}
    if (total != {file_len}) {{ return 4150 + total }}
    if (done != 1) {{ return 4170 + done }}
    if (ho <= 0) {{ return 4200 }}
    if (hi <= 0) {{ return 4300 }}
    if (bi != 2) {{ return 4400 + bi }}
    // The Auto-computed payload must match the platform's wire counter: the
    // platform charges a read by its request size, so `net` may exceed the
    // delivered bytes by at most one read window, never fall short.
    let sum = ho + bo + hi + bi
    let slack = net - sum
    if (slack < 0 || slack > 8192) {{ return 5000 + slack }}
    return 0
}}
",
        head_pushes = pushes("head", &head),
        part_pushes = pushes("part", part),
        tail_pushes = pushes("tail", tail),
    )
}

/// One upload peer: reads the whole request (head + Content-Length body),
/// records it, and answers `status` with a two-byte body.
fn upload_peer(
    status: u16,
) -> (std::net::SocketAddr, std::thread::JoinHandle<(Vec<u8>, usize)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 4096];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let head_end = req
            .windows(4)
            .position(|w| w == [13, 10, 13, 10])
            .map(|p| p + 4)
            .unwrap_or(req.len());
        let head_text = String::from_utf8_lossy(&req[..head_end]).to_ascii_lowercase();
        let mut declared = 0usize;
        for line in head_text.split("\r\n") {
            if let Some(v) = line.strip_prefix("content-length:") {
                declared = v.trim().parse().unwrap_or(0);
            }
        }
        while req.len() < head_end + declared {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let body_len = req.len().saturating_sub(head_end);
        let head = format!(
            "HTTP/1.1 {status} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n",
        );
        let _ = conn.write_all(head.as_bytes());
        let _ = conn.write_all(b"ok");
        let _ = conn.flush();
        (req, body_len)
    });
    (addr, handle)
}

#[test]
fn httpfile_1147_upload_raw_streams_the_file_av() {
    let dir = scratch("upload_raw");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let (addr, peer) = upload_peer(201);
    let prog = upload_src(addr.port(), &fwd(&src), 300, &[], &[], 201, "upload_file");
    let prod = compile(&prog);
    let v = run_av(&prod, "upload_raw_store");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] raw upload v={v:?} wire={} body={body_len}", req.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "raw upload: receipt counts and net agree");
    assert!(req.starts_with(b"PUT /up HTTP/1.1\r\n"));
    assert_eq!(&req[req.len() - 300..], &full[..], "the wire body is the file byte-exact");
    assert_eq!(body_len, 300);
}

#[test]
fn httpfile_1147_upload_multipart_keeps_the_part_av() {
    let dir = scratch("upload_mp");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let part: Vec<u8> = b"--BND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"payload.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n".to_vec();
    let tail: Vec<u8> = b"\r\n--BND--\r\n".to_vec();
    let (addr, peer) = upload_peer(201);
    let prog = upload_src(addr.port(), &fwd(&src), 300, &part, &tail, 201, "upload_file");
    let prod = compile(&prog);
    let v = run_av(&prod, "upload_mp_store");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] multipart upload v={v:?} wire={} body={body_len}", req.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "multipart upload: receipt counts and net agree");
    let mut expected = part.clone();
    expected.extend_from_slice(&full);
    expected.extend_from_slice(&tail);
    assert_eq!(body_len, expected.len());
    assert_eq!(&req[req.len() - expected.len()..], &expected[..], "part + file + tail byte-exact");
}

#[test]
fn httpfile_1147_upload_500_is_a_named_failure_av() {
    let dir = scratch("upload_500");
    let src = dir.join("payload.bin");
    std::fs::write(&src, body(120)).unwrap();
    let (addr, peer) = upload_peer(500);
    let prog = upload_src(addr.port(), &fwd(&src), 120, &[], &[], 500, "upload_file");
    let prod = compile(&prog);
    let v = run_av(&prod, "upload_500_store");
    let (_req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] upload 500 v={v:?} body={body_len}");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(3000 + 34), "a non-2xx answer is UPLOAD_STATUS (-34)");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_upload_raw_a2r() {
    let dir = scratch("a2r_upload");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let (addr, peer) = upload_peer(201);
    let prog = upload_src(addr.port(), &fwd(&src), 300, &[], &[], 201, "upload_file");
    let text = run_a2r(&prog, "a2r_upload");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] A2R upload {text} wire={} body={body_len}", req.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R raw upload: {text}");
    assert_eq!(&req[req.len() - 300..], &full[..], "A2R wire body byte-exact");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_upload_multipart_a2py() {
    let dir = scratch("a2py_upload");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let part: Vec<u8> = b"--BND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"payload.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n".to_vec();
    let tail: Vec<u8> = b"\r\n--BND--\r\n".to_vec();
    let (addr, peer) = upload_peer(201);
    let prog = upload_src(addr.port(), &fwd(&src), 300, &part, &tail, 201, "upload_file");
    let text = run_a2py(&prog, "a2py_upload");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] A2PY upload {text} wire={} body={body_len}", req.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY multipart upload: {text}");
    let mut expected = part.clone();
    expected.extend_from_slice(&full);
    expected.extend_from_slice(&tail);
    assert_eq!(&req[req.len() - expected.len()..], &expected[..], "A2PY part + file + tail");
}

// ---- C-01 .. C-04: the legacy-shaped compatibility entries ----------------

fn compat_download_src(port: u16, dst: &str) -> String {
    format!(
        "use std.http.download
fn main() int {{
    if (download(\"http://127.0.0.1:{port}/f\", \"{dst}\")) {{ return 0 }}
    return 1
}}
"
    )
}

fn compat_resume_src(port: u16, dst: &str, offset: i32) -> String {
    format!(
        "use std.http.download_resume
fn main() int {{
    if (download_resume(\"http://127.0.0.1:{port}/f\", \"{dst}\", {offset})) {{ return 0 }}
    return 1
}}
"
    )
}

const RD32: &str = r#"
fn rd32(r int, off int) int {
    let a = mem_read_u8(r, off)
    let b = mem_read_u8(r, off + 1)
    let c = mem_read_u8(r, off + 2)
    let d = mem_read_u8(r, off + 3)
    if (a < 0 || b < 0 || c < 0 || d < 0) { return -1 }
    return a + b * 256 + c * 65536 + d * 16777216
}
"#;

fn compat_c04_src(port: u16, dst: &str, status: i32, bytes: i32, cls: i32, wait: i32) -> String {
    format!(
        "use std.http.transfer_download
use std.http.transfer_wait
{RD32}
fn main() int {{
    let rec = mem_alloc(32)
    if (rec < 0) {{ return 100 - rec }}
    let c = transfer_download(\"http://127.0.0.1:{port}/f\", \"{dst}\", rec)
    let w = transfer_wait(rec)
    let status = rd32(rec, 0)
    let moved = rd32(rec, 4)
    let total = rd32(rec, 8)
    let done = rd32(rec, 16)
    if (c != {cls}) {{ return 1000 + c }}
    if (w != {wait}) {{ return 2000 + w }}
    if (status != {status}) {{ return 3000 + status }}
    if (moved != {bytes}) {{ return 4000 + moved }}
    if (done != 1) {{ return 5000 }}
    if ({cls} == 0 && total != {bytes}) {{ return 6000 + total }}
    return 0
}}
"
    )
}

fn compat_upload_src(port: u16, src: &str, len: i32) -> String {
    format!(
        "use std.http.upload
{RD32}
fn main() int {{
    let rec = mem_alloc(32)
    if (rec < 0) {{ return 100 - rec }}
    let cls = upload(\"http://127.0.0.1:{port}/up\", \"{src}\", rec)
    if (cls != 0) {{ return 1000 + cls }}
    let status = rd32(rec, 0)
    let bytes = rd32(rec, 4)
    let total = rd32(rec, 8)
    let done = rd32(rec, 16)
    let bi = rd32(rec, 28)
    if (status != 201) {{ return 2000 + status }}
    if (bytes != {len}) {{ return 3000 + bytes }}
    if (total != {len}) {{ return 4000 + total }}
    if (done != 1) {{ return 5000 }}
    if (bi != 2) {{ return 6000 + bi }}
    return 0
}}
"
    )
}

/// Serves the same 200 body on two successive connections; returns both
/// request heads.
fn http_peer_twice(full: Vec<u8>) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for _ in 0..2 {
            let (mut conn, _) = listener.accept().unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 1024];
            while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
                match conn.read(&mut buf) {
                    Ok(0) => break,
                    Ok(k) => req.extend_from_slice(&buf[..k]),
                    Err(_) => break,
                }
            }
            let mut head: Vec<u8> = Vec::new();
            head.extend_from_slice(b"HTTP/1.1 200 OK");
            head.extend_from_slice(&[13, 10]);
            head.extend_from_slice(b"Content-Length: ");
            head.extend_from_slice(full.len().to_string().as_bytes());
            head.extend_from_slice(&[13, 10]);
            head.extend_from_slice(b"Connection: close");
            head.extend_from_slice(&[13, 10, 13, 10]);
            let _ = conn.write_all(&head);
            let _ = conn.write_all(&full);
            let _ = conn.flush();
            seen.push(req);
        }
        seen
    });
    (addr, handle)
}

#[test]
fn http_1147_c01_download_true_and_file_exact_av() {
    let dir = scratch("c01");
    let dst = dir.join("c01.bin");
    let (addr, peer) = http_peer(Some(body(300)));
    let prod = compile(&compat_download_src(addr.port(), &fwd(&dst)));
    let v = run_av(&prod, "c01_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = dir.join("c01.bin.part").exists();
    eprintln!("[httpfile_1147] C-01 v={v:?} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-01: 2xx and published is true");
    assert_eq!(disk, body(300), "C-01: the target is the body byte-exact");
    assert!(!staged, "C-01: no staging file survives");
}

#[test]
fn http_1147_c01_download_404_is_false_av() {
    let dir = scratch("c01_404");
    let dst = dir.join("c01.bin");
    let (addr, peer) = http_peer(None);
    let prod = compile(&compat_download_src(addr.port(), &fwd(&dst)));
    let v = run_av(&prod, "c01_404_store");
    let _ = peer.join().unwrap();
    let exists = dst.exists();
    let staged = dir.join("c01.bin.part").exists();
    eprintln!("[httpfile_1147] C-01 404 v={v:?} target={exists} staged={staged}");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(1), "C-01: a non-2xx answer is false");
    assert!(!exists && !staged, "C-01: nothing is left behind");
}

#[test]
fn http_1147_c02_resume_206_completes_av() {
    let dir = scratch("c02");
    let dst = dir.join("c02.bin");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_range(full.clone(), 100);
    let prod = compile(&compat_resume_src(addr.port(), &fwd(&dst), 100));
    let v = run_av(&prod, "c02_store");
    let (served, req) = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-02 v={v:?} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-02: a 206 splices and commits");
    assert!(req.windows(14).any(|w| w == b"Range: bytes=1"), "the request carries the offset");
    assert_eq!(disk, full, "C-02: the target is the complete file");
}

#[test]
fn http_1147_c02_resume_200_restarts_whole_av() {
    let dir = scratch("c02_200");
    let dst = dir.join("c02.bin");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_twice(full.clone());
    let prod = compile(&compat_resume_src(addr.port(), &fwd(&dst), 100));
    let v = run_av(&prod, "c02_200_store");
    let seen = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-02 200-restart v={v:?} requests={} disk={}", seen.len(), disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-02: a 200 restarts the whole download");
    assert_eq!(seen.len(), 2, "the range attempt and the restart");
    assert!(seen[0].windows(14).any(|w| w == b"Range: bytes=1"));
    assert!(!seen[1].windows(14).any(|w| w == b"Range: bytes=1"), "the restart is a plain GET");
    assert_eq!(disk, full, "C-02: the restart leaves the complete file");
}

#[test]
fn http_1147_c02_offset_mismatch_is_false_av() {
    let dir = scratch("c02_off");
    let dst = dir.join("c02.bin");
    std::fs::write(&dst, body(100)).unwrap();
    // No peer: a target that is not exactly `offset` bytes must be refused
    // before any request.
    let prod = compile(&compat_resume_src(9, &fwd(&dst), 120));
    let v = run_av(&prod, "c02_off_store");
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-02 offset v={v:?} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(1), "C-02: the target length must equal the offset");
    assert_eq!(disk, body(100), "the target is untouched");
}

#[test]
fn http_1147_c03_upload_multipart_and_status_av() {
    let dir = scratch("c03");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let (addr, peer) = upload_peer(201);
    let prod = compile(&compat_upload_src(addr.port(), &fwd(&src), 300));
    let v = run_av(&prod, "c03_store");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] C-03 v={v:?} wire={} body={body_len}", req.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-03: class, status, counts and done");
    assert!(req.starts_with(b"PUT /up HTTP/1.1\r\n"));
    let text = String::from_utf8_lossy(&req);
    assert!(text.contains("filename=\"payload.bin\""), "the file part carries the base name");
    let body_start = req.windows(4).position(|w| w == [13, 10, 13, 10]).unwrap() + 4;
    let body = &req[body_start..];
    assert!(body.windows(300).any(|w| w == &full[..]), "the part carries the file bytes");
    assert!(String::from_utf8_lossy(body).contains("--ACE1147BND--"), "the closing delimiter");
}

#[test]
fn http_1147_c04_transfer_download_and_wait_av() {
    let dir = scratch("c04");
    let dst = dir.join("c04.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let (addr, peer) = http_peer(Some(body(300)));
    let prod = compile(&compat_c04_src(addr.port(), &fwd(&dst), 200, 300, 0, 0));
    let v = run_av(&prod, "c04_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-04 v={v:?} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-04: terminal status, bytes/total, done and wait agree");
    assert_eq!(disk, body(300), "C-04: the existing target is replaced byte-exact");
}

#[test]
fn http_1147_c04_failure_keeps_the_existing_target_av() {
    let dir = scratch("c04_404");
    let dst = dir.join("c04.bin");
    std::fs::write(&dst, b"OLD").unwrap();
    let (addr, peer) = http_peer(None);
    let prod = compile(&compat_c04_src(addr.port(), &fwd(&dst), 404, 0, 1, 1));
    let v = run_av(&prod, "c04_404_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = dir.join("c04.bin.part").exists();
    eprintln!("[httpfile_1147] C-04 404 v={v:?} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-04: the failure terminal state is reported");
    assert_eq!(disk, b"OLD".to_vec(), "C-04: a failed transfer never replaces the target");
    assert!(!staged, "C-04: no staging file survives");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn http_1147_c01_download_a2r() {
    let dir = scratch("a2r_c01");
    let dst = dir.join("c01.bin");
    let (addr, peer) = http_peer(Some(body(300)));
    let text = run_a2r(&compat_download_src(addr.port(), &fwd(&dst)), "a2r_c01");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] A2R C-01 {text} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R C-01: {text}");
    assert_eq!(disk, body(300), "A2R C-01 target byte-exact");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn http_1147_c01_download_a2py() {
    let dir = scratch("a2py_c01");
    let dst = dir.join("c01.bin");
    let (addr, peer) = http_peer(Some(body(300)));
    let text = run_a2py(&compat_download_src(addr.port(), &fwd(&dst)), "a2py_c01");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] A2PY C-01 {text} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY C-01: {text}");
    assert_eq!(disk, body(300), "A2PY C-01 target byte-exact");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn http_1147_c03_upload_a2py() {
    let dir = scratch("a2py_c03");
    let src = dir.join("payload.bin");
    let full = body(300);
    std::fs::write(&src, &full).unwrap();
    let (addr, peer) = upload_peer(201);
    let text = run_a2py(&compat_upload_src(addr.port(), &fwd(&src), 300), "a2py_c03");
    let (req, body_len) = peer.join().unwrap();
    eprintln!("[httpfile_1147] A2PY C-03 {text} body={body_len}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2PY C-03: {text}");
    let body_start = req.windows(4).position(|w| w == [13, 10, 13, 10]).unwrap() + 4;
    assert!(req[body_start..].windows(300).any(|w| w == &full[..]), "A2PY part carries the file");
}

// ---- response framing: chunked and EOF-delimited bodies ------------------

/// A chunked peer: `Transfer-Encoding: chunked`, chunks of `chunk` bytes.
fn http_peer_chunked(
    full: Vec<u8>,
    chunk: usize,
) -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let mut head: Vec<u8> = Vec::new();
        head.extend_from_slice(b"HTTP/1.1 200 OK");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Transfer-Encoding: chunked");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Connection: close");
        head.extend_from_slice(&[13, 10, 13, 10]);
        let _ = conn.write_all(&head);
        for part in full.chunks(chunk) {
            let mut line = format!("{:x}", part.len()).into_bytes();
            line.extend_from_slice(&[13, 10]);
            let _ = conn.write_all(&line);
            let _ = conn.write_all(part);
            let _ = conn.write_all(&[13, 10]);
        }
        let _ = conn.write_all(b"0\r\n\r\n");
        let _ = conn.flush();
        full.len()
    });
    (addr, handle)
}

/// An EOF-delimited peer: no Content-Length, no Transfer-Encoding, close.
fn http_peer_eof(full: Vec<u8>) -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let mut head: Vec<u8> = Vec::new();
        head.extend_from_slice(b"HTTP/1.1 200 OK");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Connection: close");
        head.extend_from_slice(&[13, 10, 13, 10]);
        let _ = conn.write_all(&head);
        let _ = conn.write_all(&full);
        let _ = conn.flush();
        full.len()
    });
    (addr, handle)
}

#[test]
fn httpfile_1147_get_chunked_body_commits_av() {
    let dir = scratch("chunked");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    let (addr, peer) = http_peer_chunked(full.clone(), 100);
    let prod = compile(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0));
    let v = run_av(&prod, "chunked_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = staging.exists();
    eprintln!("[httpfile_1147] chunked v={v:?} served={served} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "a chunked body commits");
    assert_eq!(disk, full, "the de-chunked payload is the target");
    assert!(!staged, "staging consumed");
}

#[test]
fn httpfile_1147_get_eof_body_commits_av() {
    let dir = scratch("eof");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    let (addr, peer) = http_peer_eof(full.clone());
    let prod = compile(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0));
    let v = run_av(&prod, "eof_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] eof v={v:?} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "an EOF-delimited body commits");
    assert_eq!(disk, full, "the target is the whole body");
}

#[test]
fn http_1147_c04_chunked_totals_av() {
    let dir = scratch("c04_chunked");
    let dst = dir.join("c04.bin");
    let full = body(300);
    let (addr, peer) = http_peer_chunked(full.clone(), 64);
    let prod = compile(&compat_c04_src(addr.port(), &fwd(&dst), 200, 300, 0, 0));
    let v = run_av(&prod, "c04_chunked_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-04 chunked v={v:?} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-04 reports the de-chunked payload as bytes/total");
    assert_eq!(disk, full, "the target is the de-chunked body");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpfile_1147_get_chunked_body_a2r() {
    let dir = scratch("a2r_chunked");
    let dst = dir.join("target.bin");
    let staging = dir.join("target.bin.part");
    let full = body(300);
    let (addr, peer) = http_peer_chunked(full.clone(), 100);
    let text = run_a2r(&src(addr.port(), &fwd(&staging), &fwd(&dst), 0), "a2r_chunked");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] A2R chunked {text} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "A2R chunked commit: {text}");
    assert_eq!(disk, full, "A2R de-chunked target");
}

#[test]
fn http_1147_c01_unicode_target_path_av() {
    // The URL stays ASCII; the *target* path is a real Windows Unicode name
    // (the publish path crosses the UTF-16 boundary in the platform port).
    let dir = scratch("c01_uni");
    let dst = dir.join("数据-1147.bin");
    let (addr, peer) = http_peer(Some(body(300)));
    let prod = compile(&compat_download_src(addr.port(), &fwd(&dst)));
    let v = run_av(&prod, "c01_uni_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-01 unicode v={v:?} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "C-01 publishes a Unicode target path");
    assert_eq!(disk, body(300), "Unicode target byte-exact");
}

#[test]
fn http_1147_examples_compile_av() {
    // The example client project is a real program, so it must keep compiling
    // through the same packages face the tests use.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../examples/stdlib/file-transfer");
    for name in ["download.at", "resume.at", "upload.at"] {
        let text = std::fs::read_to_string(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let prod = compile(&text);
        // A cold AV target proves the module assembles end to end.
        let store = scratch(&format!("ex_{}", name.replace('.', "_")));
        let _target = PackageAvTarget::cold(&store, &prod).expect("av cold");
        let _ = std::fs::remove_dir_all(&store);
    }
}

/// A 416 peer: the range is unsatisfiable.
fn http_peer_416() -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
                Err(_) => break,
            }
        }
        let mut head: Vec<u8> = Vec::new();
        head.extend_from_slice(b"HTTP/1.1 416 Range Not Satisfiable");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Content-Length: 0");
        head.extend_from_slice(&[13, 10]);
        head.extend_from_slice(b"Connection: close");
        head.extend_from_slice(&[13, 10, 13, 10]);
        let _ = conn.write_all(&head);
        let _ = conn.flush();
        0
    });
    (addr, handle)
}

#[test]
fn http_1147_c02_resume_416_is_false_and_keeps_target_av() {
    let dir = scratch("c02_416");
    let dst = dir.join("c02.bin");
    let full = body(300);
    std::fs::write(&dst, &full[..100]).unwrap();
    let (addr, peer) = http_peer_416();
    let prod = compile(&compat_resume_src(addr.port(), &fwd(&dst), 100));
    let v = run_av(&prod, "c02_416_store");
    let _ = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    let staged = dir.join("c02.bin.part").exists();
    eprintln!("[httpfile_1147] C-02 416 v={v:?} disk={} staged={staged}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(1), "C-02: 416 is a failure");
    assert_eq!(disk, full[..100].to_vec(), "C-02: the target is untouched");
    assert!(!staged, "C-02: no staging file survives");
}

#[test]
fn http_1147_c01_rnt_segments_path_av() {
    // The handover contract asks for real Windows paths whose segments start
    // with r/n/t, plus Unicode: these are the shapes that legacy escaping got
    // wrong.
    let dir = scratch("c01_rnt");
    let sub = dir.join("r1147").join("n1147").join("t1147");
    std::fs::create_dir_all(&sub).unwrap();
    let dst = sub.join("数据-1147.bin");
    let (addr, peer) = http_peer(Some(body(300)));
    let prod = compile(&compat_download_src(addr.port(), &fwd(&dst)));
    let v = run_av(&prod, "c01_rnt_store");
    let served = peer.join().unwrap();
    let disk = std::fs::read(&dst).unwrap_or_default();
    eprintln!("[httpfile_1147] C-01 rnt v={v:?} served={served} disk={}", disk.len());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(v, Value::I32(0), "r/n/t-prefixed Unicode path publishes");
    assert_eq!(disk, body(300), "r/n/t-prefixed target byte-exact");
}
