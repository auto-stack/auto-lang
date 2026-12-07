//! PLAN-1195 T-02 (V-01): Package-level A2R HTTPS + SSE + cancellation
//! verification using the prebuilt `ace_tls_stream_provider.dll` and PLAN-1123
//! loopback test PKI.

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CA_TEST_PEM: &[u8] = include_bytes!("../fixtures/tls1123/ca-test.cert.pem");
const LEAF_OK_SERVER: &[u8] = include_bytes!("../fixtures/tls1123/leaf-ok.server.pem");
const LEAF_CA_SERVER: &[u8] = include_bytes!("../fixtures/tls1123/leaf-ca.server.pem");
const LEAF_NAME_SERVER: &[u8] = include_bytes!("../fixtures/tls1123/leaf-name.server.pem");

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/p1195_v01/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn prepared_tls_provider_dll() -> PathBuf {
    if let Some(p) = std::env::var_os("ACE_TLS_STREAM_PROVIDER_DLL") {
        let p = PathBuf::from(p);
        assert!(
            p.is_file(),
            "ACE_TLS_STREAM_PROVIDER_DLL missing at {}",
            p.display()
        );
        return p;
    }
    let exe = std::env::current_exe().unwrap();
    let deps_dir = exe.parent().unwrap();
    let debug_dir = deps_dir.parent().unwrap();
    let cand = debug_dir.join("ace_tls_stream_provider.dll");
    if cand.is_file() {
        return cand;
    }
    let fallback = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/ace_tls_stream_provider.dll");
    assert!(
        fallback.is_file(),
        "prepared TLS provider DLL missing at {} (build ace-tls-stream-provider in pre-test step)",
        fallback.display()
    );
    fallback
}

fn compile_sys_http(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes"
                    | "text"
                    | "url"
                    | "syscommon"
                    | "sysplat_win"
                    | "datetime"
                    | "time"
                    | "httpwire"
                    | "httpclient"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile A2R: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn build_and_run_a2r(tag: &str, src: &str) -> String {
    let prod = compile_sys_http(src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "v01",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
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
    let exe = bdir.join("v01.exe");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = std::process::Command::new(rustc);
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let (code, _out, err) =
        ace_core::link::run_deadlined_split(&mut cmd, std::time::Duration::from_secs(120))
            .expect("rustc spawn");
    assert_eq!(code, Some(0), "rustc failed: {err}");
    let dll = prepared_tls_provider_dll();
    let run = std::process::Command::new(&exe)
        .env("AUTO_ACE_TLS_PROVIDER", &dll)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(
        run.status.success(),
        "v01 exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout).trim().to_string()
}

struct TlsPeer {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Drop for TlsPeer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn spawn_tls_peer(
    pem: &[u8],
    handler: impl Fn(&str, &mut rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>)
        + Send
        + Sync
        + 'static,
) -> TlsPeer {
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(pem)
        .filter_map(Result::ok)
        .collect();
    let key = PrivateKeyDer::from_pem_slice(pem).expect("private key");
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .unwrap(),
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let stop_c = stop.clone();
    let reqs_c = requests.clone();
    let handler = Arc::new(handler);
    std::thread::spawn(move || {
        while !stop_c.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let cfg = cfg.clone();
                    let reqs = reqs_c.clone();
                    let h = handler.clone();
                    std::thread::spawn(move || {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                        let Ok(conn) = rustls::ServerConnection::new(cfg) else {
                            return;
                        };
                        let mut tls = rustls::StreamOwned::new(conn, stream);
                        let mut buf = [0u8; 4096];
                        let mut req = Vec::new();
                        while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                            match tls.read(&mut buf) {
                                Ok(0) | Err(_) => return,
                                Ok(n) => req.extend_from_slice(&buf[..n]),
                            }
                        }
                        let pos = req.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
                        let head = String::from_utf8_lossy(&req[..pos]).to_ascii_lowercase();
                        let cl: usize = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                        while req.len() < pos + 4 + cl {
                            match tls.read(&mut buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => req.extend_from_slice(&buf[..n]),
                            }
                        }
                        let req_str = String::from_utf8_lossy(&req).into_owned();
                        reqs.lock().unwrap().push(req_str.clone());
                        h(&req_str, &mut tls);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });
    TlsPeer {
        addr,
        stop,
        requests,
    }
}

#[test]
fn v01_https_auth_and_sse_a2r() {
    let t0 = Instant::now();
    let dir = scratch("ca_ok");
    let ca_path = dir.join("ca.pem");
    std::fs::write(&ca_path, CA_TEST_PEM).unwrap();
    let trust = format!("file:{}", ca_path.to_string_lossy().replace('\\', "/"));

    let peer = spawn_tls_peer(LEAF_OK_SERVER, |req, tls| {
        let first = req.lines().next().unwrap_or("");
        if first.contains(" /v1/messages ") {
            let lower = req.to_ascii_lowercase();
            let ok = lower.contains("x-api-key: sk-ant-test")
                && lower.contains("anthropic-version: 2023-06-01");
            let body = if ok { "{\"ok\":true}" } else { "{\"ok\":false}" };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = tls.write_all(resp.as_bytes());
            let _ = tls.flush();
            tls.conn.send_close_notify();
            let _ = tls.conn.complete_io(&mut tls.sock);
        } else if first.contains(" /v1/chat ") {
            let lower = req.to_ascii_lowercase();
            let ok = lower.contains("authorization: bearer sk-oai-test");
            let body = if ok { "{\"bearer\":true}" } else { "{\"bearer\":false}" };
            let resp = format!(
                "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = tls.write_all(resp.as_bytes());
            let _ = tls.flush();
            tls.conn.send_close_notify();
            let _ = tls.conn.complete_io(&mut tls.sock);
        } else if first.contains(" /sse ") {
            let head = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
            let _ = tls.write_all(head);
            let _ = tls.flush();
            let c1 = b": ping\n\nevent: delta\nid: 1\ndata: hel";
            let c2 = b"lo\ndata: world\n\n";
            let c3 = b"event: done\r\ndata: [DONE]\r\n\r\n";
            for chunk in [c1.as_slice(), c2.as_slice(), c3.as_slice()] {
                let hdr = format!("{:x}\r\n", chunk.len());
                let _ = tls.write_all(hdr.as_bytes());
                let _ = tls.write_all(chunk);
                let _ = tls.write_all(b"\r\n");
                let _ = tls.flush();
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = tls.write_all(b"0\r\n\r\n");
            let _ = tls.flush();
            tls.conn.send_close_notify();
            let _ = tls.conn.complete_io(&mut tls.sock);
        } else if first.contains(" /sse_cancel ") {
            let head = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
            let _ = tls.write_all(head);
            let _ = tls.write_all(b"data: first\n\n");
            let _ = tls.flush();
            std::thread::sleep(Duration::from_millis(250));
            let _ = tls.write_all(b"data: second\n\n");
            let _ = tls.flush();
        } else if first.contains(" /after_cancel ") {
            let resp = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            let _ = tls.write_all(resp);
            let _ = tls.flush();
            tls.conn.send_close_notify();
            let _ = tls.conn.complete_io(&mut tls.sock);
        }
    });

    let port = peer.addr.port();
    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_trust
use std.httpclient.http_send
use std.httpclient.http_sse_next
use std.httpclient.http_body_cancel
use std.httpclient.http_body_close
use std.httpclient.http_body_read_text
use std.httpclient.http_post_with_key
use std.httpclient.http_post_bearer

fn main() int {{
    let tr = "{trust}"
    let r1 = http_post_with_key("https://127.0.0.1:{port}/v1/messages", "{{\"a\":1}}", "sk-ant-test", tr)
    if (!r1.ok || r1.status != 200 || r1.body != "{{\"ok\":true}}") {{ return 1 }}

    let r2 = http_post_bearer("https://127.0.0.1:{port}/v1/chat", "{{\"b\":2}}", "sk-oai-test", tr)
    if (!r2.ok || r2.status != 201 || r2.body != "{{\"bearer\":true}}") {{ return 2 }}

    let sreq = http_req_trust(http_request("GET", "https://127.0.0.1:{port}/sse"), tr)
    let sresp = http_send(sreq)
    if (!sresp.ok || sresp.status != 200) {{ return 3 }}
    let e1 = http_sse_next(sresp.body_handle)
    if (!e1.ok || e1.done || e1.event != "delta" || e1.id != "1" || e1.data != "hello\nworld") {{ return 4 }}
    let e2 = http_sse_next(sresp.body_handle)
    if (!e2.ok || e2.done || e2.event != "done" || e2.data != "[DONE]") {{ return 5 }}
    let e3 = http_sse_next(sresp.body_handle)
    if (!e3.ok || !e3.done) {{ return 6 }}
    let _c1 = http_body_close(sresp.body_handle)

    let creq = http_req_trust(http_request("GET", "https://127.0.0.1:{port}/sse_cancel"), tr)
    let cresp = http_send(creq)
    if (!cresp.ok) {{ return 7 }}
    let ce1 = http_sse_next(cresp.body_handle)
    if (!ce1.ok || ce1.data != "first") {{ return 8 }}
    let _can = http_body_cancel(cresp.body_handle)
    let ce2 = http_sse_next(cresp.body_handle)
    if (ce2.ok) {{ return 9 }}
    let _c2 = http_body_close(cresp.body_handle)

    let areq = http_req_trust(http_request("GET", "https://127.0.0.1:{port}/after_cancel"), tr)
    let aresp = http_send(areq)
    if (!aresp.ok || aresp.status != 200) {{ return 10 }}
    let abody = http_body_read_text(aresp.body_handle, 64)
    let _c3 = http_body_close(aresp.body_handle)
    if (!abody.ok || abody.text != "ok") {{ return 11 }}
    return 0
}}"#
    );
    let out = build_and_run_a2r("v01_pos", &src);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "value:0", "V-01 positive failed: {out}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[tls_sse_1195] v01_https_auth_and_sse_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}

#[test]
fn v01_https_tls_rejections_and_cancel_a2r() {
    let t0 = Instant::now();
    let dir = scratch("ca_neg");
    let ca_path = dir.join("ca.pem");
    std::fs::write(&ca_path, CA_TEST_PEM).unwrap();
    let trust = format!("file:{}", ca_path.to_string_lossy().replace('\\', "/"));

    let untrusted_peer = spawn_tls_peer(LEAF_CA_SERVER, |_, _| {});
    let badname_peer = spawn_tls_peer(LEAF_NAME_SERVER, |_, _| {});
    let midframe_peer = spawn_tls_peer(LEAF_OK_SERVER, |req, tls| {
        let first = req.lines().next().unwrap_or("");
        if first.contains(" /half ") {
            let _ = tls.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: half",
            );
            let _ = tls.flush();
            let _ = tls.sock.shutdown(Shutdown::Both);
        } else if first.contains(" /slow ") {
            std::thread::sleep(Duration::from_millis(400));
        }
    });

    let pu = untrusted_peer.addr.port();
    let pn = badname_peer.addr.port();
    let pm = midframe_peer.addr.port();
    let missing_trust = format!("file:{}/missing.pem", dir.to_string_lossy().replace('\\', "/"));

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_trust
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_sse_next
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_TLS_UNTRUSTED
use std.httpclient.HTTP_ERR_TLS_HOSTNAME
use std.httpclient.HTTP_ERR_TLS_TRUST
use std.httpclient.HTTP_ERR_TIMEOUT
use std.httpclient.HTTP_ERR_TRUNCATED

fn main() int {{
    let tr = "{trust}"
    let r_untrust = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pu}/x"), tr))
    if (r_untrust.ok || r_untrust.err != HTTP_ERR_TLS_UNTRUSTED()) {{ return 1 }}

    let r_name = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pn}/x"), tr))
    if (r_name.ok || r_name.err != HTTP_ERR_TLS_HOSTNAME()) {{ return 2 }}

    let r_missing = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pm}/x"), "{missing_trust}"))
    if (r_missing.ok || r_missing.err != HTTP_ERR_TLS_TRUST()) {{ return 3 }}

    let r_half = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pm}/half"), tr))
    if (!r_half.ok) {{ return 4 }}
    let ev = http_sse_next(r_half.body_handle)
    let _c1 = http_body_close(r_half.body_handle)
    if (ev.ok || ev.err != HTTP_ERR_TRUNCATED()) {{ return 5 }}

    let r_slow = http_send(http_req_timeout(http_req_trust(http_request("GET", "https://127.0.0.1:{pm}/slow"), tr), 120))
    if (r_slow.ok || r_slow.err != HTTP_ERR_TIMEOUT()) {{ return 6 }}

    return 0
}}"#
    );
    let out = build_and_run_a2r("v01_neg", &src);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "value:0", "V-01 negative failed: {out}");
    assert!(
        untrusted_peer.requests.lock().unwrap().is_empty(),
        "untrusted peer must receive 0 request bytes"
    );
    assert!(
        badname_peer.requests.lock().unwrap().is_empty(),
        "bad-hostname peer must receive 0 request bytes"
    );
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[tls_sse_1195] v01_https_tls_rejections_and_cancel_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}
