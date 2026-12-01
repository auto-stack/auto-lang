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
{pushes}    let rc = download_to_staging(\"127.0.0.1\", {port}, req, \"{staging}\")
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