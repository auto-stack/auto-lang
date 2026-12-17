//! PLAN-1184 T-04/T-05:
//! - V-01: RFC 3986 URL parsing, relative resolution, IPv6 `[::1]:port`,
//!   empty vs absent query/fragment, `%2F` preservation, ordered query/form
//!   pairs, percent-decode & UTF-8 validation.
//! - V-02: HTTP/1.1 framing (CL, chunked, EOF, HEAD/204/304, 100->200),
//!   short reads, segmented headers/chunks, multi-value headers, IPv6 `[::1]`
//!   loopback, bad framing/truncation, pre-dispatch rejections (`https://`,
//!   CR/LF headers), early close & requested/received stats.
//! - V-03: Redirects (default off, multi-hop relative Location, 303 POST->GET,
//!   307/308 replayable POST, 301/302 GET follow vs POST return, cross-origin
//!   Authorization/Cookie stripping, cap/loop, https:// redirect refusal,
//!   shared monotonic deadline across hops).
//! - V-04: Same-source ordinary Auto HTTP+URL consumer across AV, real linked
//!   ordinary AC Windows PE (`audit_ordinary_net_pe_imports`), real `rustc` A2R,
//!   and real Python A2PY.
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{audit_ordinary_net_pe_imports, ALLOWED_ORDINARY_WS2_32_IMPORTS};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/hc1184/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_sys(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

#[cfg(feature = "test-toolchain")]
fn compile_sys_http_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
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
                    | "time"
                    | "httpwire"
                    | "httpclient"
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

fn run_av(src: &str, tag: &str) -> (i32, Win32PlatformIo) {
    let prod = compile_sys(AssemblyBackend::Av, src);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &full_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let value = match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av run: {e}"),
    };
    let code = match value {
        Value::I32(v) => v,
        other => panic!("{tag} expected I32, got {other:?}"),
    };
    (code, backend)
}

fn read_http_req(conn: &mut std::net::TcpStream) -> Vec<u8> {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut req = Vec::new();
    let mut buf = [0u8; 4096];
    while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
        match conn.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(k) => req.extend_from_slice(&buf[..k]),
        }
    }
    if let Some(pos) = req.windows(4).position(|w| w == [13, 10, 13, 10]) {
        let head = String::from_utf8_lossy(&req[..pos]).to_ascii_lowercase();
        let cl: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let need = pos + 4 + cl;
        while req.len() < need {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
    }
    req
}

#[test]
fn hc_1184_v01_url_rfc3986_and_encoding_av() {
    let t0 = Instant::now();
    let src = r#"use std.url.url_parse
use std.url.url_parse_absolute
use std.url.url_format
use std.url.url_authority
use std.url.url_request_target
use std.url.url_resolve
use std.url.url_same_origin
use std.url.url_encode
use std.url.url_encode_path_segment
use std.url.url_encode_query_component
use std.url.url_encode_form_component
use std.url.url_decode
use std.url.url_decode_form
use std.url.url_decode_bytes
use std.url.url_parse_query
use std.url.url_parse_form
use std.url.url_query_get
use std.url.url_query_get_all
use std.url.url_encode_query_pairs
use std.url.url_encode_form_pairs
use std.url.URL_ERR_PERCENT
use std.url.URL_ERR_PORT
use std.url.URL_ERR_HOST
use std.url.URL_ERR_UTF8

fn str_or(o ?Str, d Str) Str {
    var out = d.clone()
    is o {
        Some(v) -> { out = v }
        None -> {}
    }
    return out
}

fn main() int {
    // 1. IPv6 + empty query + empty fragment preserved
    let u1 = url_parse("HTTP://[::1]:8080/a/b%2Fc?#!frag")
    if (!u1.ok || u1.scheme != "http" || u1.host != "::1" || !u1.is_ipv6 || u1.port != 8080) { return 1 }
    if (!u1.has_query || u1.query != "" || !u1.has_fragment || u1.fragment != "!frag") { return 2 }
    if (url_authority(u1) != "[::1]:8080") { return 3 }
    if (url_request_target(u1) != "/a/b%2Fc?") { return 4 }
    if (url_format(u1) != "http://[::1]:8080/a/b%2Fc?#!frag") { return 5 }

    // 2. Absent query/fragment vs empty
    let u2 = url_parse("http://Example.COM/base/page")
    if (!u2.ok || u2.host != "example.com" || u2.port != -1 || u2.has_query || u2.has_fragment) { return 6 }
    if (!url_same_origin(url_parse("http://example.com:80/x"), u2)) { return 7 }

    // 3. RFC 3986 relative resolution without decoding %2F
    let base = url_parse("http://a/b/c/d;p?q")
    let r1 = url_resolve(base, "g")
    if (url_format(r1) != "http://a/b/c/g") { return 10 }
    let r2 = url_resolve(base, "./g")
    if (url_format(r2) != "http://a/b/c/g") { return 11 }
    let r3 = url_resolve(base, "/g")
    if (url_format(r3) != "http://a/g") { return 12 }
    let r4 = url_resolve(base, "?y")
    if (url_format(r4) != "http://a/b/c/d;p?y") { return 13 }
    let r5 = url_resolve(base, "../x%2Fy/../z")
    if (url_format(r5) != "http://a/b/z") { return 14 }
    let r6 = url_resolve(base, "../x%2F../z")
    if (url_format(r6) != "http://a/b/x%2F../z") {
        // %2F is NOT a '/', so "x%2F.." is a single segment, never popped by ".."
        return 15
    }
    let r7 = url_resolve(base, "../x%2Fy/z")
    if (url_format(r7) != "http://a/b/x%2Fy/z") { return 16 }

    // 4. Rejections: bad %, bad port, unclosed IPv6, missing scheme on absolute
    let e1 = url_parse("http://a/%ZZ")
    if (e1.ok || e1.err != URL_ERR_PERCENT()) { return 20 }
    let e2 = url_parse("http://a:70000/x")
    if (e2.ok || e2.err != URL_ERR_PORT()) { return 21 }
    let e3 = url_parse("http://[::1/x")
    if (e3.ok || e3.err != URL_ERR_HOST()) { return 22 }
    let e4 = url_parse_absolute("/rel/only")
    if (e4.ok) { return 23 }

    // 5. Query vs Form '+' handling & ordered duplicate keys
    let qp = url_parse_query("a=1+2&b=x%20y&a=3")
    if (str_or(url_query_get(qp, "a"), "") != "1+2") { return 30 }
    let qall = url_query_get_all(qp, "a")
    if (qall.len() != 2 || qall.remove(0) != "1+2" || qall.remove(0) != "3") { return 31 }
    let fp = url_parse_form("a=1+2&b=x%20y")
    if (str_or(url_query_get(fp, "a"), "") != "1 2") { return 32 }
    if (url_encode_query_component("a b+c") != "a%20b%2Bc") { return 33 }
    if (url_encode_form_component("a b+c") != "a+b%2Bc") { return 34 }
    if (url_encode_path_segment("a/b") != "a%2Fb") { return 35 }
    if (url_encode("a/b") != "a%2Fb") { return 36 }
    if (url_encode_query_pairs(qp) != "a=1%2B2&b=x%20y&a=3") { return 37 }
    if (url_encode_form_pairs(fp) != "a=1+2&b=x+y") { return 38 }

    // 6. Invalid UTF-8 rejected in text decode, preserved in byte decode
    let bad_u8 = url_decode("%FF%FE")
    if (bad_u8.ok || bad_u8.err != URL_ERR_UTF8()) { return 40 }
    let raw_b = url_decode_bytes("%FF%FE", false)
    let raw_bs = raw_b.bytes
    if (!raw_b.ok || raw_bs.len() != 2 || raw_bs.get(0) != 255 || raw_bs.get(1) != 254) {
        return 41
    }
    let bad_f = url_decode_form("a+b%2")
    if (bad_f.ok || bad_f.err != URL_ERR_PERCENT()) { return 42 }
    return 0
}
"#;
    let (code, _) = run_av(src, "v01_url_av");
    assert_eq!(code, 0, "V-01 URL suite exited with {code}");
    eprintln!(
        "[httpclient_1184] V-01 URL PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn hc_1184_v02_http_framing_headers_and_ipv6_av() {
    let t0 = Instant::now();
    let v4_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let v4_port = v4_listener.local_addr().unwrap().port();
    let v4_reqs: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let v4_reqs_srv = Arc::clone(&v4_reqs);

    let srv4 = std::thread::spawn(move || {
        // Expect 7 connections:
        // 1: /chunked (segmented 100-Continue + segmented chunked body + duplicate X-Tag)
        // 2: /eof (EOF-delimited body)
        // 3: /head (HEAD 200 with Content-Length: 999 but 0 bytes sent)
        // 4: /204 (204 No Content)
        // 5: /conflict (conflicting TE + CL -> rejected)
        // 6: /trunc (CL 10 but closes after 3 bytes -> truncated)
        // 7: /early (CL 1000, closed after reading 4 bytes)
        for _ in 0..7 {
            let (mut conn, _) = v4_listener.accept().unwrap();
            v4_reqs_srv.fetch_add(1, Ordering::SeqCst);
            let req = read_http_req(&mut conn);
            let first = String::from_utf8_lossy(&req)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            if first.contains(" /chunked ") {
                let _ = conn.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                let _ = conn.flush();
                std::thread::sleep(Duration::from_millis(10));
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nX-Tag: alpha\r\n");
                let _ = conn.flush();
                std::thread::sleep(Duration::from_millis(10));
                let _ = conn
                    .write_all(b"x-tag: beta\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n");
                let _ = conn.flush();
                std::thread::sleep(Duration::from_millis(10));
                let _ = conn.write_all(b"6\r\n world\r\n0\r\nX-Trailer: 1\r\n\r\n");
                let _ = conn.flush();
            } else if first.contains(" /eof ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\neof-body");
                let _ = conn.flush();
            } else if first.contains(" /head ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 999\r\nConnection: close\r\n\r\n",
                );
                let _ = conn.flush();
            } else if first.contains(" /204 ") {
                let _ = conn.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                let _ = conn.flush();
            } else if first.contains(" /conflict ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
                let _ = conn.flush();
            } else if first.contains(" /trunc ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc",
                );
                let _ = conn.flush();
            } else if first.contains(" /early ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n0123456789");
                let _ = conn.flush();
            }
        }
    });

    // IPv6 loopback listener
    let v6_listener = TcpListener::bind("[::1]:0").unwrap();
    let v6_port = v6_listener.local_addr().unwrap().port();
    let srv6 = std::thread::spawn(move || {
        let (mut conn, _) = v6_listener.accept().unwrap();
        let req = read_http_req(&mut conn);
        let req_str = String::from_utf8_lossy(&req).to_string();
        assert!(
            req_str.contains(&format!("Host: [::1]:{v6_port}\r\n")),
            "IPv6 Host header missing brackets: {req_str}"
        );
        let _ = conn
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nipv6");
        let _ = conn.flush();
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_header
use std.httpclient.http_send
use std.httpclient.http_header_get_all
use std.httpclient.http_header_join
use std.httpclient.http_body_read_text
use std.httpclient.http_body_read_into
use std.httpclient.http_body_stats
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_UNSUPPORTED_SCHEME
use std.httpclient.HTTP_ERR_INVALID_HEADER
use std.httpclient.HTTP_ERR_FRAMING
use std.httpclient.HTTP_ERR_TRUNCATED

fn str_or(o ?Str, d Str) Str {{
    var out = d.clone()
    is o {{
        Some(v) -> {{ out = v }}
        None -> {{}}
    }}
    return out
}}

fn main() int {{
    // 0. Pre-dispatch rejections (0 network requests)
    let r_https = http_send(http_request("GET", "https://127.0.0.1:{v4_port}/nope"))
    if (r_https.ok || r_https.err != HTTP_ERR_UNSUPPORTED_SCHEME()) {{ return 1 }}
    let r_crlf = http_send(http_req_header(http_request("GET", "http://127.0.0.1:{v4_port}/nope"), "X-Bad", "a\r\nb"))
    if (r_crlf.ok || r_crlf.err != HTTP_ERR_INVALID_HEADER()) {{ return 2 }}

    // 1. /chunked (100 -> 200, multi-value headers, segmented chunked)
    let r1 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/chunked"))
    if (!r1.ok || r1.status != 200) {{ return 10 }}
    let tags = http_header_get_all(r1.headers, "X-TAG")
    if (tags.len() != 2 || tags.remove(0) != "alpha" || tags.remove(0) != "beta") {{ return 11 }}
    if (str_or(http_header_join(r1.headers, "x-tag"), "") != "alpha, beta") {{ return 12 }}
    let t1 = http_body_read_text(r1.body_handle, 4096)
    if (!t1.ok || t1.text != "hello world") {{ return 13 }}

    // 2. /eof
    let r2 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/eof"))
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let t2 = http_body_read_text(r2.body_handle, 4096)
    if (!t2.ok || t2.text != "eof-body") {{ return 21 }}

    // 3. HEAD 200 (must not read 999 body bytes)
    let r3 = http_send(http_request("HEAD", "http://127.0.0.1:{v4_port}/head"))
    if (!r3.ok || r3.status != 200) {{ return 30 }}
    let t3 = http_body_read_text(r3.body_handle, 4096)
    if (!t3.ok || t3.text != "") {{ return 31 }}

    // 4. 204 No Content
    let r4 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/204"))
    if (!r4.ok || r4.status != 204) {{ return 40 }}
    let _c4 = http_body_close(r4.body_handle)

    // 5. Conflicting TE + CL
    let r5 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/conflict"))
    if (r5.ok || r5.err != HTTP_ERR_FRAMING()) {{ return 50 }}

    // 6. Truncated CL body
    let r6 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/trunc"))
    if (!r6.ok) {{ return 60 }}
    let t6 = http_body_read_text(r6.body_handle, 4096)
    if (t6.ok || t6.err != HTTP_ERR_TRUNCATED()) {{ return 61 }}

    // 7. Early close & requested/received stats
    let r7 = http_send(http_request("GET", "http://127.0.0.1:{v4_port}/early"))
    if (!r7.ok) {{ return 70 }}
    let reg = mem_alloc(16)
    let got = http_body_read_into(r7.body_handle, reg, 0, 4)
    let _fr = mem_free(reg)
    if (got != 4) {{ return 71 }}
    let st = http_body_stats(r7.body_handle)
    if (st.requested != 4 || st.received != 4 || st.closed) {{ return 72 }}
    let _c7 = http_body_close(r7.body_handle)

    // 8. IPv6 loopback [::1]
    let r8 = http_send(http_request("GET", "http://[::1]:{v6_port}/v6"))
    if (!r8.ok || r8.status != 200) {{ return 80 }}
    let t8 = http_body_read_text(r8.body_handle, 4096)
    if (!t8.ok || t8.text != "ipv6") {{ return 81 }}

    return 0
}}
"#
    );
    let (code, _) = run_av(&src, "v02_http_av");
    srv4.join().unwrap();
    srv6.join().unwrap();
    assert_eq!(code, 0, "V-02 HTTP suite exited with {code}");
    assert_eq!(
        v4_reqs.load(Ordering::SeqCst),
        7,
        "pre-dispatch rejections must send 0 requests"
    );
    eprintln!(
        "[httpclient_1184] V-02 HTTP PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn hc_1184_v03_redirects_and_shared_deadline_av() {
    let t0 = Instant::now();
    let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
    let p1 = l1.local_addr().unwrap().port();
    let l2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let p2 = l2.local_addr().unwrap().port();

    let s1_reqs: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let s1_reqs_srv = Arc::clone(&s1_reqs);

    let srv1 = std::thread::spawn(move || {
        // 1: /rel -> 302 /step2
        // 2: /step2 -> 302 http://127.0.0.1:{p2}/cross
        // 3: /p303 -> 303 /final_get
        // 4: /final_get -> 200 "got"
        // 5: /p307 -> 307 /final_post
        // 6: /final_post -> 200 "posted"
        // 7: /p302 -> 302 /final_get (POST -> NOT followed)
        // 8: /loop -> 302 /loop
        // 9: /loop -> 302 /loop (cap=1 -> 2 requests total)
        // 10: /to_https -> 302 https://example.com/sec
        // 11: /slow -> 302 /slow2 (sleeps 120ms)
        // 12: /slow2 -> sleeps 200ms -> shared 150ms deadline expires!
        for _ in 0..12 {
            let (mut conn, _) = l1.accept().unwrap();
            s1_reqs_srv.fetch_add(1, Ordering::SeqCst);
            let req = read_http_req(&mut conn);
            let s = String::from_utf8_lossy(&req).to_string();
            let first = s.lines().next().unwrap_or("").to_string();
            if first.contains(" /rel ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /step2\r\nContent-Length: 0\r\n\r\n",
                );
            } else if first.contains(" /step2 ") {
                let r = format!("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{p2}/cross\r\nContent-Length: 0\r\n\r\n");
                let _ = conn.write_all(r.as_bytes());
            } else if first.contains(" /p303 ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 303 See Other\r\nLocation: /final_get\r\nContent-Length: 0\r\n\r\n",
                );
            } else if first.contains("GET /final_get ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\ngot");
            } else if first.contains("POST /p307 ") {
                let _ = conn.write_all(b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /final_post\r\nContent-Length: 0\r\n\r\n");
            } else if first.contains("POST /final_post ") {
                assert!(s.ends_with("hello-body"), "307 must replay body: {s}");
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nposted");
            } else if first.contains("POST /p302 ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /final_get\r\nContent-Length: 4\r\n\r\nr302",
                );
            } else if first.contains(" /loop ") {
                let _ = conn.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /loop\r\nContent-Length: 0\r\n\r\n",
                );
            } else if first.contains(" /to_https ") {
                let _ = conn.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://example.com/sec\r\nContent-Length: 0\r\n\r\n");
            } else if first.contains(" /slow ") {
                std::thread::sleep(Duration::from_millis(90));
                let _ = conn.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /slow2\r\nContent-Length: 0\r\n\r\n",
                );
            } else if first.contains(" /slow2 ") {
                std::thread::sleep(Duration::from_millis(200));
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
            let _ = conn.flush();
        }
    });

    let srv2 = std::thread::spawn(move || {
        let (mut conn, _) = l2.accept().unwrap();
        let req = read_http_req(&mut conn);
        let s = String::from_utf8_lossy(&req).to_ascii_lowercase();
        assert!(
            !s.contains("authorization:"),
            "cross-origin must strip Authorization: {s}"
        );
        assert!(
            !s.contains("cookie:"),
            "cross-origin must strip Cookie: {s}"
        );
        assert!(
            s.contains("x-keep: yes"),
            "non-auth header must survive: {s}"
        );
        let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\ncross");
        let _ = conn.flush();
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_req_header
use std.httpclient.http_req_body_text
use std.httpclient.http_req_max_redirects
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_TOO_MANY_REDIRECTS
use std.httpclient.HTTP_ERR_UNSUPPORTED_SCHEME
use std.httpclient.HTTP_ERR_TIMEOUT

fn main() int {{
    // 1. Multi-hop relative + cross-origin auth/cookie strip
    var q1 = http_request("GET", "http://127.0.0.1:{p1}/rel")
    q1 = http_req_header(q1, "Authorization", "Bearer secret")
    q1 = http_req_header(q1, "Cookie", "sid=123")
    q1 = http_req_header(q1, "X-Keep", "yes")
    q1 = http_req_max_redirects(q1, 3)
    let r1 = http_send(q1)
    if (!r1.ok || r1.status != 200 || r1.redirects_followed != 2) {{ return 10 }}
    let t1 = http_body_read_text(r1.body_handle, 4096)
    if (!t1.ok || t1.text != "cross") {{ return 11 }}

    // 2. 303 POST -> GET
    var q2 = http_req_max_redirects(http_req_body_text(http_request("POST", "http://127.0.0.1:{p1}/p303"), "drop"), 2)
    let r2 = http_send(q2)
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let t2 = http_body_read_text(r2.body_handle, 4096)
    if (!t2.ok || t2.text != "got") {{ return 21 }}

    // 3. 307 POST -> replayable POST body
    var q3 = http_req_max_redirects(http_req_body_text(http_request("POST", "http://127.0.0.1:{p1}/p307"), "hello-body"), 2)
    let r3 = http_send(q3)
    if (!r3.ok || r3.status != 200) {{ return 30 }}
    let t3 = http_body_read_text(r3.body_handle, 4096)
    if (!t3.ok || t3.text != "posted") {{ return 31 }}

    // 4. 302 on POST returns 302 without following
    var q4 = http_req_max_redirects(http_req_body_text(http_request("POST", "http://127.0.0.1:{p1}/p302"), "x"), 2)
    let r4 = http_send(q4)
    if (!r4.ok || r4.status != 302) {{ return 40 }}
    let _c4 = http_body_close(r4.body_handle)

    // 5. Loop cap=1 -> HTTP_ERR_TOO_MANY_REDIRECTS
    var q5 = http_req_max_redirects(http_request("GET", "http://127.0.0.1:{p1}/loop"), 1)
    let r5 = http_send(q5)
    if (r5.ok || r5.err != HTTP_ERR_TOO_MANY_REDIRECTS()) {{ return 50 }}

    // 6. Redirect to https:// -> HTTP_ERR_UNSUPPORTED_SCHEME
    var q6 = http_req_max_redirects(http_request("GET", "http://127.0.0.1:{p1}/to_https"), 2)
    let r6 = http_send(q6)
    if (r6.ok || r6.err != HTTP_ERR_UNSUPPORTED_SCHEME()) {{ return 60 }}

    // 7. Shared monotonic deadline across hops
    var q7 = http_req_timeout(http_req_max_redirects(http_request("GET", "http://127.0.0.1:{p1}/slow"), 2), 150)
    let r7 = http_send(q7)
    if (r7.ok || r7.err != HTTP_ERR_TIMEOUT()) {{ return 70 }}

    return 0
}}
"#
    );
    let (code, _) = run_av(&src, "v03_redir_av");
    srv1.join().unwrap();
    srv2.join().unwrap();
    assert_eq!(code, 0, "V-03 redirect suite exited with {code}");
    assert_eq!(s1_reqs.load(Ordering::SeqCst), 12);
    eprintln!(
        "[httpclient_1184] V-03 Redirects/Deadline PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn spawn_consumer_server(count: usize) -> (u16, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        for _ in 0..count {
            let (mut conn, _) = listener.accept().unwrap();
            let req = read_http_req(&mut conn);
            let first = String::from_utf8_lossy(&req)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            if first.contains(" /index.html ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 9\r\n\r\n/img/a.bm");
            } else if first.contains(" /img/a.bm ") {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: image/bmp\r\nContent-Length: 4\r\n\r\nBM\x01\x02");
            } else {
                let _ = conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            }
            let _ = conn.flush();
        }
    });
    (port, handle)
}

fn consumer_source(port: u16) -> String {
    format!(
        r#"use std.url.url_parse
use std.url.url_resolve
use std.url.url_format
use std.httpclient.http_request
use std.httpclient.http_req_header
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_header_get
use std.httpclient.http_body_read_text
use std.httpclient.http_body_read_into
use std.httpclient.http_body_close

fn str_or(o ?Str, d Str) Str {{
    var out = d.clone()
    is o {{
        Some(v) -> {{ out = v }}
        None -> {{}}
    }}
    return out
}}

fn main() int {{
    let base_str Str = "http://127.0.0.1:{port}/index.html"
    let r1 = http_send(http_req_timeout(http_request("GET", base_str.clone()), 3000))
    if (!r1.ok || r1.status != 200) {{ return 10 }}
    let body1 = http_body_read_text(r1.body_handle, 4096)
    if (!body1.ok) {{ return 11 }}

    let base_u = url_parse(base_str)
    let img_u = url_resolve(base_u, body1.text)
    if (!img_u.ok) {{ return 12 }}

    var req2 = http_request("GET", url_format(img_u))
    req2 = http_req_header(req2, "User-Agent", "AutoLang-ImageScraper/1.0")
    req2 = http_req_timeout(req2, 3000)
    let r2 = http_send(req2)
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let ct Str = str_or(http_header_get(r2.headers, "content-type"), "")
    if (ct != "image/bmp") {{ return 21 }}
    let breg = mem_alloc(16)
    let got2 = http_body_read_into(r2.body_handle, breg, 0, 16)
    let _cb2 = http_body_close(r2.body_handle)
    if (got2 != 4) {{
        let _fb = mem_free(breg)
        return 22
    }}
    let b0 = mem_read_u8(breg, 0)
    let b3 = mem_read_u8(breg, 3)
    let _fb = mem_free(breg)
    if (b0 != 66 || b3 != 2) {{ return 23 }}
    return 0
}}
"#
    )
}

#[test]
fn hc_1184_v04_consumer_av() {
    let t0 = Instant::now();
    let (p_av, srv_av) = spawn_consumer_server(2);
    let (code_av, _) = run_av(&consumer_source(p_av), "v04_av");
    srv_av.join().unwrap();
    assert_eq!(code_av, 0, "V-04 AV consumer exited with {code_av}");
    eprintln!(
        "[httpclient_1184] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn hc_1184_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let (p_ac, srv_ac) = spawn_consumer_server(2);
    let prod = compile_sys(AssemblyBackend::Ac, &consumer_source(p_ac));
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &bdir,
            None,
            None,
            1184,
            &full_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        if dll.eq_ignore_ascii_case("ws2_32.dll") {
            assert!(
                ALLOWED_ORDINARY_WS2_32_IMPORTS.contains(&sym.as_str()),
                "unexpected ws2_32 symbol {sym}"
            );
        }
    }
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&bdir)
        .output()
        .expect("run AC PE");
    srv_ac.join().unwrap();
    let _ = std::fs::remove_dir_all(&bdir);
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-04 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[httpclient_1184] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn hc_1184_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let (port, srv) = spawn_consumer_server(2);
    let prod = compile_sys_http_minimal(AssemblyBackend::A2R, &consumer_source(port));
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "hc1184",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v04_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("hc1184.exe");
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
    assert!(text.contains("value:0"), "V-04 A2R consumer: {text}");
    srv.join().unwrap();
    eprintln!(
        "[httpclient_1184] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn hc_1184_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let (port, srv) = spawn_consumer_server(2);
    let prod = compile_sys_http_minimal(AssemblyBackend::A2Py, &consumer_source(port));
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "hc1184",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    )
    .unwrap();
    let pdir = scratch("v04_a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let text = format!(
        "exit={:?} stdout={:?} stderr={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim(),
        String::from_utf8_lossy(&run.stderr).trim()
    );
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        text.contains("value:0"),
        "V-04 A2PY consumer ({}): {text}",
        pdir.display()
    );
    let _ = std::fs::remove_dir_all(&pdir);
    srv.join().unwrap();
    eprintln!(
        "[httpclient_1184] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn plan1369_v03_v04_v05_http_framing_errors_recovery_cross_end() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let spawn_p1369_server = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_srv = Arc::clone(&seen);
        let handle = std::thread::spawn(move || {
            for _ in 0..9 {
                let (mut conn, _) = listener.accept().unwrap();
                let req = read_http_req(&mut conn);
                let first = String::from_utf8_lossy(&req)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                seen_srv.lock().unwrap().push(first.clone());
                if first.starts_with("GET /fixed ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\n");
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"Content-Length: 5\r\nConnection: close\r\n\r\nhe");
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"llo");
                    let _ = conn.flush();
                } else if first.starts_with("GET /chunked ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nhe\r\n",
                    );
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"3\r\nllo\r\n0\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("HEAD /head ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 999\r\nConnection: close\r\n\r\n",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /204 ") {
                    let _ = conn.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("GET /conflict ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("GET /trunc ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /slow ") {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /early ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n0123456789");
                    let _ = conn.flush();
                } else if first.starts_with("GET /ok-final ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nrecover",
                    );
                    let _ = conn.flush();
                }
            }
        });
        (port, seen, handle)
    };

    let build_src = |port: u16| {
        format!(
            r#"use std.httpclient.http_request
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_read_into
use std.httpclient.http_body_stats
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_FRAMING
use std.httpclient.HTTP_ERR_TRUNCATED
use std.httpclient.HTTP_ERR_TIMEOUT

fn main() int {{
    // 1. /fixed (segmented headers + split Content-Length body)
    let r1 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/fixed"), 3000))
    if (!r1.ok || r1.status != 200) {{ return 10 }}
    let b1 = http_body_read_text(r1.body_handle, 4096)
    if (!b1.ok || b1.text != "hello") {{ return 11 }}

    // 2. /chunked (segmented chunks, byte-equal to /fixed)
    let r2 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/chunked"), 3000))
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let b2 = http_body_read_text(r2.body_handle, 4096)
    if (!b2.ok || b2.text != b1.text || b2.text != "hello") {{ return 21 }}

    // 3. HEAD /head (non-zero CL, zero body bytes)
    let r3 = http_send(http_req_timeout(http_request("HEAD", "http://127.0.0.1:{port}/head"), 3000))
    if (!r3.ok || r3.status != 200) {{ return 30 }}
    let b3 = http_body_read_text(r3.body_handle, 4096)
    if (!b3.ok || b3.text != "") {{ return 31 }}

    // 4. GET /204
    let r4 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/204"), 3000))
    if (!r4.ok || r4.status != 204) {{ return 40 }}
    let _c4 = http_body_close(r4.body_handle)

    // 5. GET /conflict -> HTTP_ERR_FRAMING (-8)
    let r5 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/conflict"), 3000))
    if (r5.ok || r5.err != HTTP_ERR_FRAMING()) {{ return 50 }}

    // 6. GET /trunc -> send ok, body read returns HTTP_ERR_TRUNCATED (-9)
    let r6 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/trunc"), 3000))
    if (!r6.ok) {{ return 60 }}
    let b6 = http_body_read_text(r6.body_handle, 4096)
    if (b6.ok || b6.err != HTTP_ERR_TRUNCATED()) {{ return 61 }}

    // 7. GET /slow -> library timeout HTTP_ERR_TIMEOUT (-6)
    let r7 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/slow"), 80))
    if (r7.ok || r7.err != HTTP_ERR_TIMEOUT()) {{ return 70 }}

    // 8. GET /early -> read 4 bytes, check requested/received stats, close explicitly
    let r8 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/early"), 3000))
    if (!r8.ok) {{ return 80 }}
    let reg = mem_alloc(16)
    let got = http_body_read_into(r8.body_handle, reg, 0, 4)
    let _fr = mem_free(reg)
    if (got != 4) {{ return 81 }}
    let st = http_body_stats(r8.body_handle)
    if (st.requested != 4 || st.received != 4 || st.closed) {{ return 82 }}
    let _c8 = http_body_close(r8.body_handle)

    // 9. GET /ok-final -> recovery after errors & closes
    let r9 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/ok-final"), 3000))
    if (!r9.ok || r9.status != 200) {{ return 90 }}
    let b9 = http_body_read_text(r9.body_handle, 4096)
    if (!b9.ok || b9.text != "recover") {{ return 91 }}
    return 0
}}
"#
        )
    };

    let expected_reqs = vec![
        "GET /fixed HTTP/1.1",
        "GET /chunked HTTP/1.1",
        "HEAD /head HTTP/1.1",
        "GET /204 HTTP/1.1",
        "GET /conflict HTTP/1.1",
        "GET /trunc HTTP/1.1",
        "GET /slow HTTP/1.1",
        "GET /early HTTP/1.1",
        "GET /ok-final HTTP/1.1",
    ];

    // 1. AV
    {
        let (port, seen, srv) = spawn_p1369_server();
        let (code, _) = run_av(&build_src(port), "p1369_http_av");
        srv.join().unwrap();
        assert_eq!(code, 0, "AV p1369 http exited with {code}");
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }

    // 2. Direct AC PE
    {
        let (port, seen, srv) = spawn_p1369_server();
        let prod = compile_sys(AssemblyBackend::Ac, &build_src(port));
        let bdir = scratch("p1369_http_ac_pe");
        let mut driver = MnDriver::ephemeral();
        let built = driver
            .build_checked_with_capabilities(
                &prod.compiled.checked,
                "d_main",
                &bdir,
                None,
                None,
                1369,
                &full_grants(),
            )
            .expect("AC p1369 build");
        let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
        let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
        for (dll, sym) in &report.symbols {
            if dll.eq_ignore_ascii_case("ws2_32.dll") {
                assert!(
                    ALLOWED_ORDINARY_WS2_32_IMPORTS.contains(&sym.as_str()),
                    "unexpected ws2_32 symbol {sym}"
                );
            }
        }
        let run = std::process::Command::new(&built.exe_path)
            .current_dir(&bdir)
            .output()
            .expect("run AC PE");
        srv.join().unwrap();
        let _ = std::fs::remove_dir_all(&bdir);
        assert_eq!(
            run.status.code(),
            Some(0),
            "AC PE p1369 http exit={:?} stderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }

    // 3. A2R (real rustc)
    {
        let (port, seen, srv) = spawn_p1369_server();
        let prod = compile_sys(AssemblyBackend::A2R, &build_src(port));
        let store = scratch("p1369_http_a2r_store");
        let target = PackageA2xTarget::cold_aggregates(
            &store,
            "p1369hc",
            "app",
            16 << 20,
            RustTargetProvider::v1(),
            &prod,
        )
        .unwrap();
        let bdir = scratch("p1369_http_a2r_build");
        for (p, c) in &target.current.files {
            let path = bdir.join(p);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, c).unwrap();
        }
        let exe = bdir.join("p1369hc.exe");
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
        srv.join().unwrap();
        let _ = std::fs::remove_dir_all(&store);
        let _ = std::fs::remove_dir_all(&bdir);
        assert!(text.contains("value:0"), "A2R p1369 http: {text}");
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }

    // 4. A2PY (real Python)
    {
        let (port, seen, srv) = spawn_p1369_server();
        let prod = compile_sys(AssemblyBackend::A2Py, &build_src(port));
        let store = scratch("p1369_http_a2py_store");
        let target = PackageA2xTarget::cold_aggregates(
            &store,
            "p1369hcpy",
            "app",
            16 << 20,
            PythonTargetProvider,
            &prod,
        )
        .unwrap();
        let pdir = scratch("p1369_http_a2py_build");
        for (p, c) in &target.current.files {
            std::fs::write(pdir.join(p), c).unwrap();
        }
        let rt = ace_a2x_python::python_runtime_source(&[]);
        let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
        let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
        let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
        let text = format!(
            "exit={:?} stdout={:?} stderr={:?}",
            run.exit_code,
            String::from_utf8_lossy(&run.stdout).trim(),
            String::from_utf8_lossy(&run.stderr).trim()
        );
        srv.join().unwrap();
        let _ = std::fs::remove_dir_all(&store);
        let _ = std::fs::remove_dir_all(&pdir);
        assert!(text.contains("value:0"), "A2PY p1369 http: {text}");
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }
}

#[test]
fn plan1369_v05_http_unauthorized_no_request_and_recovery_av() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = Arc::clone(&hits);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_srv = Arc::clone(&stop);

    let srv = std::thread::spawn(move || {
        while !stop_srv.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut conn, _)) => {
                    hits_srv.fetch_add(1, Ordering::SeqCst);
                    let _ = read_http_req(&mut conn);
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    );
                    let _ = conn.flush();
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accept err: {e}"),
            }
        }
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_send
use std.httpclient.http_body_read_text

fn main() int {{
    let r = http_send(http_request("GET", "http://127.0.0.1:{port}/check"))
    if (!r.ok || r.status != 200) {{ return 1 }}
    let b = http_body_read_text(r.body_handle, 1024)
    if (!b.ok || b.text != "ok") {{ return 2 }}
    return 0
}}
"#
    );
    let prod = compile_sys(AssemblyBackend::Av, &src);
    let store = scratch("p1369_http_unauth_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();

    let denied_grants: Vec<String> = full_grants()
        .into_iter()
        .filter(|g| g != "platform.net.connect")
        .collect();
    let denied = target.run_platform_value(&denied_grants, &mut backend);
    match denied {
        Err(e) => {
            let msg = format!("{e}");
            assert!(
                msg.contains("host.unauthorized") || msg.contains("platform.net"),
                "unexpected deny error: {msg}"
            );
        }
        Ok((outcome, _)) => match outcome {
            ace_av_core::contract::ExecOutcome::Trap { kind, .. } => {
                assert!(
                    format!("{kind:?}").contains("Unauthorized")
                        || format!("{kind:?}").contains("unauthorized"),
                    "unexpected trap: {kind:?}"
                );
            }
            other => panic!("expected unauthorized trap/err, got {other:?}"),
        },
    }
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "denied request must not connect to loopback server"
    );

    let (ok_val, _) = target
        .run_platform_value(&full_grants(), &mut backend)
        .expect("authorized recovery");
    stop.store(true, Ordering::SeqCst);
    srv.join().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        ok_val,
        ace_av_core::contract::ExecOutcome::Success {
            value: Value::I32(0),
            steps: match ok_val {
                ace_av_core::contract::ExecOutcome::Success { steps, .. } => steps,
                _ => 0,
            }
        }
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}
