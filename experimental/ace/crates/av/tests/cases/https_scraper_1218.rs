//! PLAN-1218:
//! - V-01: AV streaming HTTPS (CL, chunked, http->https redirect, cross-origin
//!   Authorization strip, untrusted CA -14, hostname mismatch -15, missing
//!   trust -16, timeout -6, cancel -18, resource cleanup).
//! - V-02: AC Windows PE over HTTPS + `audit_ordinary_net_pe_imports` vs
//!   `audit_ordinary_pe_imports` boundary verification.
//! - V-03: End-to-end migration of `examples/a2rs/03_image_scraper.at` across
//!   AV, AC PE, and real `rustc` A2R against a local loopback HTTPS gallery.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{
    audit_ordinary_net_pe_imports, audit_ordinary_pe_imports, ALLOWED_ORDINARY_WS2_32_IMPORTS,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CA_TEST_PEM: &[u8] = include_bytes!("../../../abi/tests/fixtures/tls1123/ca-test.cert.pem");
const LEAF_OK_SERVER: &[u8] =
    include_bytes!("../../../abi/tests/fixtures/tls1123/leaf-ok.server.pem");
const LEAF_CA_SERVER: &[u8] =
    include_bytes!("../../../abi/tests/fixtures/tls1123/leaf-ca.server.pem");
const LEAF_NAME_SERVER: &[u8] =
    include_bytes!("../../../abi/tests/fixtures/tls1123/leaf-name.server.pem");
const SCRAPER_SOURCE: &str = include_str!("../../../../../../examples/a2rs/03_image_scraper.at");

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/https1218/{tag}"));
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

fn compile_sys_http_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "url" | "syscommon" | "sysplat_win" | "datetime" | "time" | "httpwire" | "httpclient"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_sys_scraper_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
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
                    | "env"
                    | "file"
                    | "path"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn full_grants() -> Vec<String> {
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
        "platform.process.argv".into(),
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]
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
        .map(|r| r.unwrap())
        .collect();
    let key = PrivateKeyDer::from_pem_slice(pem).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .unwrap();
    let cfg = Arc::new(cfg);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let stop_c = stop.clone();
    let reqs_c = requests.clone();
    let handler = Arc::new(handler);
    std::thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((tcp, _)) => {
                    let _ = tcp.set_nonblocking(false);
                    let _ = tcp.set_read_timeout(Some(Duration::from_secs(3)));
                    let _ = tcp.set_write_timeout(Some(Duration::from_secs(3)));
                    let cfg_c = cfg.clone();
                    let reqs_t = reqs_c.clone();
                    let h_t = handler.clone();
                    std::thread::spawn(move || {
                        let Ok(conn) = rustls::ServerConnection::new(cfg_c) else {
                            return;
                        };
                        let mut tls = rustls::StreamOwned::new(conn, tcp);
                        let mut buf = Vec::new();
                        let mut tmp = [0u8; 1024];
                        loop {
                            match tls.read(&mut tmp) {
                                Ok(0) | Err(_) => return,
                                Ok(n) => {
                                    buf.extend_from_slice(&tmp[..n]);
                                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                                    {
                                        let req_str =
                                            String::from_utf8_lossy(&buf[..pos + 4]).to_string();
                                        reqs_t.lock().unwrap().push(req_str.clone());
                                        h_t(&req_str, &mut tls);
                                        let _ = tls.flush();
                                        return;
                                    }
                                }
                            }
                        }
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

fn write_http_response(
    tls: &mut rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>,
    status: &str,
    content_type: &str,
    body: &[u8],
) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = tls.write_all(head.as_bytes());
    let _ = tls.write_all(body);
    let _ = tls.flush();
}

fn spawn_gallery_server(png_bytes: Vec<u8>, jpg_bytes: Vec<u8>) -> TlsPeer {
    spawn_tls_peer(LEAF_OK_SERVER, move |req, tls| {
        let first_line = req.lines().next().unwrap_or("");
        if first_line.starts_with("GET / ") {
            let html = b"<html><body>\
                <img src=\"/img/a.png\">\
                <img src=\"data:image/png;base64,AA==\">\
                <a href=\"b.jpg\">pic</a>\
                <img src=\"/not_img.txt\">\
                </body></html>";
            write_http_response(tls, "200 OK", "text/html; charset=utf-8", html);
        } else if first_line.starts_with("GET /img/a.png ") {
            write_http_response(tls, "200 OK", "image/png", &png_bytes);
        } else if first_line.starts_with("GET /b.jpg ") {
            write_http_response(tls, "200 OK", "image/jpeg", &jpg_bytes);
        } else if first_line.starts_with("GET /not_img.txt ") {
            write_http_response(tls, "200 OK", "text/plain", b"not-an-image");
        } else {
            write_http_response(tls, "404 Not Found", "text/plain", b"missing");
        }
    })
}

fn write_ca_file(dir: &std::path::Path) -> String {
    let ca = dir.join("ca-test.cert.pem");
    std::fs::write(&ca, CA_TEST_PEM).unwrap();
    format!("file:{}", ca.to_string_lossy().replace('\\', "/"))
}

fn sha256_bytes(b: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b);
    h.finalize().into()
}

#[test]
fn https_1218_v01_av_streaming_tls_and_rejections() {
    let t0 = Instant::now();
    let dir = scratch("v01_av");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();

    let peer_ok = spawn_tls_peer(LEAF_OK_SERVER, |req, tls| {
        let first = req.lines().next().unwrap_or("");
        if first.starts_with("GET /cl ") {
            write_http_response(tls, "200 OK", "text/plain", b"hello-https-cl");
        } else if first.starts_with("GET /chunked ") {
            let head = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
            let _ = tls.write_all(head);
            let _ = tls.write_all(b"5\r\nhello\r\n");
            let _ = tls.write_all(b"6\r\n world\r\n0\r\n\r\n");
            let _ = tls.flush();
        } else if first.starts_with("GET /after_redir ") {
            write_http_response(tls, "200 OK", "text/plain", b"redirected-ok");
        } else if first.starts_with("GET /slow ") {
            std::thread::sleep(Duration::from_millis(250));
            write_http_response(tls, "200 OK", "text/plain", b"too-late");
        } else if first.starts_with("GET /cancel ") {
            let _ = tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nabcd");
            let _ = tls.flush();
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    let peer_untrusted = spawn_tls_peer(LEAF_CA_SERVER, |_, _| {});
    let peer_bad_name = spawn_tls_peer(LEAF_NAME_SERVER, |_, _| {});

    // Plaintext HTTP -> HTTPS redirect peer
    let redir_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let redir_port = redir_listener.local_addr().unwrap().port();
    let ok_port = peer_ok.addr.port();
    let redir_srv = std::thread::spawn(move || {
        if let Ok((mut s, _)) = redir_listener.accept() {
            let mut buf = [0u8; 512];
            let _ = s.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 302 Found\r\nLocation: https://127.0.0.1:{ok_port}/after_redir\r\nContent-Length: 0\r\n\r\n"
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_header
use std.httpclient.http_req_trust
use std.httpclient.http_req_timeout
use std.httpclient.http_req_max_redirects
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_read_into
use std.httpclient.http_body_cancel
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_TLS_UNTRUSTED
use std.httpclient.HTTP_ERR_TLS_HOSTNAME
use std.httpclient.HTTP_ERR_TLS_TRUST
use std.httpclient.HTTP_ERR_TIMEOUT
use std.httpclient.HTTP_ERR_CANCELLED

fn main() int {{
    let tr Str = "{trust}"
    // 1. Content-Length HTTPS
    let r1 = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{ok_port}/cl"), tr.clone()))
    if (!r1.ok || r1.status != 200) {{ return 10 }}
    let b1 = http_body_read_text(r1.body_handle, 4096)
    if (!b1.ok || b1.text != "hello-https-cl") {{ return 11 }}

    // 2. Chunked HTTPS
    let r2 = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{ok_port}/chunked"), tr.clone()))
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let b2 = http_body_read_text(r2.body_handle, 4096)
    if (!b2.ok || b2.text != "hello world") {{ return 21 }}

    // 3. HTTP -> HTTPS redirect + cross-origin Authorization strip
    var q3 = http_request("GET", "http://127.0.0.1:{redir_port}/go")
    q3 = http_req_header(q3, "Authorization", "Bearer secret-tok")
    q3 = http_req_max_redirects(q3, 2)
    q3 = http_req_trust(q3, tr.clone())
    let r3 = http_send(q3)
    if (!r3.ok || r3.status != 200 || r3.redirects_followed != 1) {{ return 30 }}
    let b3 = http_body_read_text(r3.body_handle, 4096)
    if (!b3.ok || b3.text != "redirected-ok") {{ return 31 }}

    // 4. Rejections: untrusted CA, hostname mismatch, missing trust
    let ru = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pu}/x"), tr.clone()))
    if (ru.ok || ru.err != HTTP_ERR_TLS_UNTRUSTED()) {{ return 40 }}
    let rn = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{pn}/x"), tr.clone()))
    if (rn.ok || rn.err != HTTP_ERR_TLS_HOSTNAME()) {{ return 41 }}
    let rm = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{ok_port}/x"), "file:Z:/no_such_ca_1218.pem"))
    if (rm.ok || rm.err != HTTP_ERR_TLS_TRUST()) {{ return 42 }}

    // 5. Timeout
    let rt = http_send(http_req_timeout(http_req_trust(http_request("GET", "https://127.0.0.1:{ok_port}/slow"), tr.clone()), 80))
    if (rt.ok || rt.err != HTTP_ERR_TIMEOUT()) {{ return 50 }}

    // 6. Cancel mid-body
    let rc = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{ok_port}/cancel"), tr))
    if (!rc.ok) {{ return 60 }}
    let _cc = http_body_cancel(rc.body_handle)
    let reg = mem_alloc(64)
    let rd = http_body_read_into(rc.body_handle, reg, 0, 64)
    let _fr = mem_free(reg)
    let _cl = http_body_close(rc.body_handle)
    if (rd != HTTP_ERR_CANCELLED()) {{ return 61 }}

    return 0
}}"#,
        pu = peer_untrusted.addr.port(),
        pn = peer_bad_name.addr.port(),
    );

    let prod = compile_sys_http_minimal(AssemblyBackend::Av, &src);
    let store = scratch("v01_av_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    backend.set_tls_provider(dll);
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &full_grants(),
        &mut backend,
    );
    redir_srv.join().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&dir);

    let code = match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        other => panic!("V-01 AV unexpected outcome: {other:?}"),
    };
    assert_eq!(code, 0, "V-01 AV exited with {code}");
    assert_eq!(peer_untrusted.requests.lock().unwrap().len(), 0);
    assert_eq!(peer_bad_name.requests.lock().unwrap().len(), 0);
    let ok_reqs = peer_ok.requests.lock().unwrap();
    assert!(
        ok_reqs.iter().any(|r| r.starts_with("GET /after_redir "))
            && !ok_reqs.iter().any(|r| r.contains("secret-tok")),
        "cross-origin Authorization must be stripped on redirect: {ok_reqs:?}"
    );
    eprintln!(
        "[https_1218] V-01 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn https_1218_v02_ac_pe_https_and_import_audit() {
    let t0 = Instant::now();
    let dir = scratch("v02_ac_pe");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();

    let peer_ok = spawn_tls_peer(LEAF_OK_SERVER, |_, tls| {
        write_http_response(tls, "200 OK", "text/plain", b"ac-pe-https-ok");
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_trust
use std.httpclient.http_send
use std.httpclient.http_body_read_text

fn main() int {{
    let resp = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{}/ok"), "{trust}"))
    if (!resp.ok || resp.status != 200) {{ return 1 }}
    let body = http_body_read_text(resp.body_handle, 4096)
    if (!body.ok || body.text != "ac-pe-https-ok") {{ return 2 }}
    return 0
}}"#,
        peer_ok.addr.port()
    );

    let prod = compile_sys_http_minimal(AssemblyBackend::Ac, &src);
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1218,
            &full_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("net PE audit");
    for (d, sym) in &report.symbols {
        if d.eq_ignore_ascii_case("ws2_32.dll") {
            assert!(
                ALLOWED_ORDINARY_WS2_32_IMPORTS.contains(&sym.as_str()),
                "unexpected ws2_32 symbol {sym}"
            );
        }
    }
    // Non-net audit MUST reject this PE (LoadLibraryW/GetProcAddress/ws2_32 forbidden).
    assert!(
        audit_ordinary_pe_imports(&pe_bytes).is_err(),
        "audit_ordinary_pe_imports must reject net/TLS PE"
    );

    let run = std::process::Command::new(&built.exe_path)
        .env("AUTO_ACE_TLS_PROVIDER", &dll)
        .current_dir(&dir)
        .output()
        .expect("run AC PE");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-02 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[https_1218] V-02 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn https_1218_v03_image_scraper_av() {
    let t0 = Instant::now();
    let dir = scratch("v03_scraper_av");
    let out_dir = dir.join("imgs");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();
    let png_bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
    let jpg_bytes = vec![0xFFu8, 0xD8, 0xFF, 0xE0, 5, 6, 7, 8];
    let peer = spawn_gallery_server(png_bytes.clone(), jpg_bytes.clone());

    let prod = compile_sys_scraper_minimal(AssemblyBackend::Av, SCRAPER_SOURCE);
    let store = scratch("v03_scraper_av_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    backend.set_tls_provider(dll);

    let url = format!("https://127.0.0.1:{}/", peer.addr.port());
    let out_str = out_dir.to_string_lossy().replace('\\', "/");
    std::env::set_var("AUTO_SCRAPER_URL", &url);
    std::env::set_var("AUTO_SCRAPER_OUT", &out_str);
    std::env::set_var("AUTO_SCRAPER_TRUST", &trust);
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &full_grants(),
        &mut backend,
    );
    std::env::remove_var("AUTO_SCRAPER_URL");
    std::env::remove_var("AUTO_SCRAPER_OUT");
    std::env::remove_var("AUTO_SCRAPER_TRUST");

    let code = match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        other => panic!("V-03 AV scraper unexpected outcome: {other:?}"),
    };
    assert_eq!(code, 0, "V-03 AV scraper exited with {code}");
    let got_png = std::fs::read(out_dir.join("a.png")).expect("a.png written");
    let got_jpg = std::fs::read(out_dir.join("b.jpg")).expect("b.jpg written");
    assert_eq!(sha256_bytes(&got_png), sha256_bytes(&png_bytes));
    assert_eq!(sha256_bytes(&got_jpg), sha256_bytes(&jpg_bytes));
    assert!(!out_dir.join("not_img.txt").exists());
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[https_1218] V-03 Scraper AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn https_1218_v03_image_scraper_ac_pe() {
    let t0 = Instant::now();
    let dir = scratch("v03_scraper_ac");
    let out_dir = dir.join("imgs");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();
    let png_bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 9, 8, 7, 6];
    let jpg_bytes = vec![0xFFu8, 0xD8, 0xFF, 0xE0, 4, 3, 2, 1];
    let peer = spawn_gallery_server(png_bytes.clone(), jpg_bytes.clone());

    let prod = compile_sys_scraper_minimal(AssemblyBackend::Ac, SCRAPER_SOURCE);
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1218,
            &full_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");

    let url = format!("https://127.0.0.1:{}/", peer.addr.port());
    let out_str = out_dir.to_string_lossy().replace('\\', "/");
    let run = std::process::Command::new(&built.exe_path)
        .env("AUTO_ACE_TLS_PROVIDER", &dll)
        .env("AUTO_SCRAPER_URL", &url)
        .env("AUTO_SCRAPER_OUT", &out_str)
        .env("AUTO_SCRAPER_TRUST", &trust)
        .current_dir(&dir)
        .output()
        .expect("run AC PE scraper");
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-03 AC PE scraper exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    let got_png = std::fs::read(out_dir.join("a.png")).expect("a.png written");
    let got_jpg = std::fs::read(out_dir.join("b.jpg")).expect("b.jpg written");
    assert_eq!(sha256_bytes(&got_png), sha256_bytes(&png_bytes));
    assert_eq!(sha256_bytes(&got_jpg), sha256_bytes(&jpg_bytes));
    assert!(!out_dir.join("not_img.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[https_1218] V-03 Scraper AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
fn scraper_a2r_artifact_paths() -> (PathBuf, PathBuf) {
    let exe = std::env::current_exe().unwrap();
    let deps_dir = exe.parent().unwrap();
    let debug_dir = deps_dir.parent().unwrap();
    (
        debug_dir.join("scraper1218_a2r.exe"),
        debug_dir.join("scraper1218_a2r.sha256"),
    )
}

#[cfg(feature = "test-toolchain")]
fn scraper_a2r_source_hash(src: &str) -> String {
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
    let mut h = Sha256::new();
    for m in &inputs {
        if m.package == "app"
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
                    | "env"
                    | "file"
                    | "path"
            )
        {
            h.update(m.id.as_bytes());
            h.update(b"\0");
            h.update(m.source.as_bytes());
            h.update(b"\0");
        }
    }
    format!("{:x}", h.finalize())
}

#[cfg(feature = "test-toolchain")]
#[test]
#[ignore = "pre-test build stage: prepares target/debug/scraper1218_a2r.exe and .sha256"]
fn prepare_1218_scraper_a2r_exe() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile_sys_scraper_minimal(AssemblyBackend::A2R, SCRAPER_SOURCE);
    let store = scratch("prep_scraper_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "scraper1218",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("prep_scraper_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let (exe_out, sha_out) = scraper_a2r_artifact_paths();
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "-A", "warnings", "main.rs", "-o"])
        .arg(&exe_out)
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
    let digest = scraper_a2r_source_hash(SCRAPER_SOURCE);
    std::fs::write(&sha_out, &digest).unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
}

#[cfg(feature = "test-toolchain")]
#[test]
fn https_1218_v03_image_scraper_a2r() {
    let t0 = Instant::now();
    let dir = scratch("v03_scraper_a2r");
    let out_dir = dir.join("imgs");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();
    let png_bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 11, 22, 33, 44];
    let jpg_bytes = vec![0xFFu8, 0xD8, 0xFF, 0xE0, 55, 66, 77, 88];
    let peer = spawn_gallery_server(png_bytes.clone(), jpg_bytes.clone());

    let fresh_digest = scraper_a2r_source_hash(SCRAPER_SOURCE);
    let (exe, sha_path) = scraper_a2r_artifact_paths();
    let prepared_digest = std::fs::read_to_string(&sha_path).unwrap_or_default();
    assert!(
        exe.is_file() && prepared_digest.trim() == fresh_digest,
        "prepared A2R scraper binary missing or stale at {} (run `cargo test -p ace-av --features test-toolchain --test conformance prepare_1218_scraper_a2r_exe -- --ignored` in pre-test stage)",
        exe.display()
    );
    let url = format!("https://127.0.0.1:{}/", peer.addr.port());
    let out_str = out_dir.to_string_lossy().replace('\\', "/");
    let run = std::process::Command::new(&exe)
        .env("AUTO_ACE_TLS_PROVIDER", &dll)
        .env("AUTO_SCRAPER_URL", &url)
        .env("AUTO_SCRAPER_OUT", &out_str)
        .env("AUTO_SCRAPER_TRUST", &trust)
        .current_dir(&dir)
        .output()
        .expect("run A2R scraper");
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-03 A2R scraper exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    let got_png = std::fs::read(out_dir.join("a.png")).expect("a.png written");
    let got_jpg = std::fs::read(out_dir.join("b.jpg")).expect("b.jpg written");
    assert_eq!(sha256_bytes(&got_png), sha256_bytes(&png_bytes));
    assert_eq!(sha256_bytes(&got_jpg), sha256_bytes(&jpg_bytes));
    assert!(!out_dir.join("not_img.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[https_1218] V-03 Scraper A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn https_1300_zero_env_stdlib_native_av_and_ac_pe() {
    let t0 = Instant::now();
    let dir = scratch("p1300_zero_env");
    let trust = write_ca_file(&dir);
    let dll = prepared_tls_provider_dll();

    let target_triple = ace_stdlib_native::host_target_triple();
    let pack_root = dir.join("offline_pack");
    ace_stdlib_native::build_offline_pack_dir(
        &pack_root,
        target_triple,
        ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION,
        &[(ace_stdlib_native::NativeLibId::Tls, &dll)],
    )
    .expect("build offline pack");

    let peer_ok = spawn_tls_peer(LEAF_OK_SERVER, |_, tls| {
        write_http_response(tls, "200 OK", "text/plain", b"p1300-zero-env-ok");
    });
    let peer_ok2 = spawn_tls_peer(LEAF_OK_SERVER, |_, tls| {
        write_http_response(tls, "200 OK", "text/plain", b"p1300-zero-env-ok");
    });

    // 1. AV leg via ace_stdlib_native::resolve_library (no AUTO_ACE_TLS_PROVIDER)
    let av_ctx = ace_stdlib_native::ResolveContext {
        app_exe_dir: None,
        override_dir: Some(pack_root.clone()),
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target_triple.to_string(),
    };
    let resolved_tls =
        ace_stdlib_native::resolve_library(ace_stdlib_native::NativeLibId::Tls, &av_ctx)
            .expect("resolve tls from offline pack");

    let src_av = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_trust
use std.httpclient.http_send
use std.httpclient.http_body_read_text

fn main() int {{
    let resp = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{}/ok"), "{trust}"))
    if (!resp.ok || resp.status != 200) {{ return 1 }}
    let body = http_body_read_text(resp.body_handle, 4096)
    if (!body.ok || body.text != "p1300-zero-env-ok") {{ return 2 }}
    return 0
}}"#,
        peer_ok.addr.port()
    );
    let prod_av = compile_sys_http_minimal(AssemblyBackend::Av, &src_av);
    let store = scratch("p1300_av_store");
    let target = PackageAvTarget::cold(&store, &prod_av).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    backend.set_tls_provider(resolved_tls.path.clone());
    let av_out = target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &full_grants(),
            &mut backend,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        matches!(
            av_out.0,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(0),
                ..
            }
        ),
        "AV leg failed: {:?}",
        av_out.0
    );

    // 2. AC PE leg: compile once, test both AUTO_STDLIB_NATIVE_DIR and AppSibling (zero env vars!)
    let src_ac = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_trust
use std.httpclient.http_send
use std.httpclient.http_body_read_text

fn main() int {{
    let resp = http_send(http_req_trust(http_request("GET", "https://127.0.0.1:{}/ok"), "{trust}"))
    if (!resp.ok || resp.status != 200) {{ return 1 }}
    let body = http_body_read_text(resp.body_handle, 4096)
    if (!body.ok || body.text != "p1300-zero-env-ok") {{ return 2 }}
    return 0
}}"#,
        peer_ok2.addr.port()
    );
    let prod_ac = compile_sys_http_minimal(AssemblyBackend::Ac, &src_ac);
    let mut driver = MnDriver::ephemeral();
    let ac_build_dir = dir.join("ac_build");
    std::fs::create_dir_all(&ac_build_dir).unwrap();
    let built = driver
        .build_checked_with_capabilities(
            &prod_ac.compiled.checked,
            "d_main",
            &ac_build_dir,
            None,
            None,
            1300,
            &full_grants(),
        )
        .expect("AC build_checked_with_capabilities");

    // 2a. AC PE with ONLY AUTO_STDLIB_NATIVE_DIR (no AUTO_ACE_TLS_PROVIDER, no sibling DLL)
    let run_ov = std::process::Command::new(&built.exe_path)
        .env_remove("AUTO_ACE_TLS_PROVIDER")
        .env("AUTO_STDLIB_NATIVE_DIR", &pack_root)
        .current_dir(&dir)
        .output()
        .expect("run AC PE with AUTO_STDLIB_NATIVE_DIR");
    assert_eq!(
        run_ov.status.code(),
        Some(0),
        "AC PE with AUTO_STDLIB_NATIVE_DIR failed: stderr={}",
        String::from_utf8_lossy(&run_ov.stderr)
    );

    // 2b. AC PE with AppSibling staged (BOTH AUTO_ACE_TLS_PROVIDER and AUTO_STDLIB_NATIVE_DIR removed!)
    let dist_dir = dir.join("dist");
    std::fs::create_dir_all(&dist_dir).unwrap();
    let dist_exe = dist_dir.join("https_app.exe");
    std::fs::copy(&built.exe_path, &dist_exe).unwrap();
    ace_stdlib_native::stage_for_app_output(
        ace_stdlib_native::NativeLibId::Tls,
        &av_ctx,
        &dist_dir,
    )
    .expect("stage_for_app_output");

    let run_sib = std::process::Command::new(&dist_exe)
        .env_remove("AUTO_ACE_TLS_PROVIDER")
        .env_remove("AUTO_STDLIB_NATIVE_DIR")
        .current_dir(&dist_dir)
        .output()
        .expect("run AC PE with sibling DLL and zero env vars");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run_sib.status.code(),
        Some(0),
        "AC PE with sibling DLL (zero env vars) failed: stderr={}",
        String::from_utf8_lossy(&run_sib.stderr)
    );
    eprintln!(
        "[https_1218] P1300 zero-env AV + AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
