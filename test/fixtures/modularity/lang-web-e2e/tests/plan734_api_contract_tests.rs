//! PLAN-734. Execute the generated Auto functions directly and over TCP.
//! The API integer ABI is i64. The scalar console ABI is i32.
#[test]
fn plan734_probe_i64_literal_arith_json() {
    let x = __auto_api_scope::big();
    assert_eq!(x, 5_000_000_000_i64);
    assert_eq!(__auto_api_scope::bigparam(x), 5_000_000_001_i64);
    assert_eq!(__auto_api_scope::encoded(), "5000000001");
}

#[test]
fn plan734_probe_i64_roundtrip() {
    assert_eq!(__auto_api_scope::label(), "id=5000000000");
}

#[test]
fn plan734_merged_direct_call_returns_business_value() {
    let record = __auto_api_scope::calc();
    assert_eq!(record.op, "sum");
    assert_eq!(record.value, 42);
    let note = __auto_api_scope::errorfield();
    assert_eq!(note.error, "business-rejected");
    assert_eq!(note.value, 7);
}

#[test]
fn plan734_merged_missing_impl_fails_locatable() {
    use ace_a2x_rust::web_lib::{emit_web_module, WebLibOptions};
    let source = "pub fn broken() int {return no_such_api_fn(1)}";
    let err = emit_web_module(
        source,
        &WebLibOptions {
            module_name: "missing".into(),
            ..Default::default()
        },
    )
    .err()
    .expect("undefined fn accepted");
    let err = format!("{err:?}");
    assert!(err.contains("no_such_api_fn"), "{err}");
}
extern crate axum07 as axum;
include!(concat!(env!("OUT_DIR"), "/api734.rs"));

mod common;
mod http_e2e {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    fn raw_request_with_body(
        port: u16,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let mut stream = None;
        for _ in 0..60 {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut stream = stream.expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
        stream.write_all(req.as_bytes()).unwrap();
        if !body.is_empty() {
            stream.write_all(body).unwrap();
        }
        let _ = stream.flush();
        let mut raw = Vec::new();
        let mut buf = [0u8; 65536];
        let header_end = loop {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break None;
            }
            raw.extend_from_slice(&buf[..n]);
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                break Some(pos + 4);
            }
        };
        let header_end = header_end.expect("response headers");
        let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
        let mut lines = head.split("\r\n");
        let status: u16 = lines
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut hdrs = Vec::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                hdrs.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
            }
        }
        let cl: usize = hdrs
            .iter()
            .find(|(k, _)| k == "content-length")
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);
        let mut resp = raw[header_end..].to_vec();
        while resp.len() < cl {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            resp.extend_from_slice(&buf[..n]);
        }
        resp.truncate(cl);
        (status, hdrs, resp)
    }

    /// 参数校验（AC-02）：错形态 400（业务不执行）；正确 200 值一致。
    #[test]
    fn http_e2e_plan734_a2r_param_validation() {
        let server = super::common::start_server(super::router());
        let port = server.port;
        let (s, _h, b) = raw_request_with_body(
            port,
            "POST",
            "/api/echo",
            &[("Content-Type", "application/json")],
            br#"{"n":42,"tag":"hi"}"#,
        );
        assert_eq!(s, 200);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&b).unwrap(),
            serde_json::json!({"n":42,"tag":"hi","ok":true})
        );

        let (s2, _h2, b2) = raw_request_with_body(
            port,
            "POST",
            "/api/echo",
            &[("Content-Type", "application/json")],
            br#"{"n":"forty-two","tag":"hi"}"#,
        );
        assert_eq!(
            s2,
            400,
            "str-for-int must 400: {}",
            String::from_utf8_lossy(&b2)
        );

        let error: serde_json::Value = serde_json::from_slice(&b2).unwrap();
        assert_eq!(error["param"], "body");
        assert!(!error["error"].as_str().unwrap().contains("forty-two"));
        let (s3, _h3, _b3) = raw_request_with_body(
            port,
            "POST",
            "/api/echo",
            &[("Content-Type", "application/json")],
            br#"{"tag":"hi"}"#,
        );
        assert_eq!(s3, 400, "missing required param must 400");

        let (s4, _h4, _b4) = raw_request_with_body(
            port,
            "POST",
            "/api/echo",
            &[("Content-Type", "text/plain")],
            b"not-json",
        );
        assert_eq!(s4, 400, "unparseable body + multi-param endpoint must 400");
    }

    #[test]
    fn plan734_transport_limit_is_still_413() {
        let server = super::common::start_server(
            super::router().layer(axum::extract::DefaultBodyLimit::max(8)),
        );
        let (s, _, _) = raw_request_with_body(
            server.port,
            "POST",
            "/api/echo",
            &[("Content-Type", "application/json")],
            br#"{"n":42,"tag":"hi"}"#,
        );
        assert_eq!(s, 413);
    }

    /// i64 全域 wire（AC-02/AC-03；E3/E4 修复锁定）：返回大整数完整十进制；
    /// path 参数大整数不截断。
    #[test]
    fn http_e2e_plan734_a2r_i64_wire() {
        let server = super::common::start_server(super::router());
        let port = server.port;
        let (s, _h, b) = raw_request_with_body(port, "GET", "/api/big", &[], b"");
        assert_eq!(s, 200);
        assert_eq!(
            b,
            b"5000000000",
            "i64 response (E3 fixed, was null): {}",
            String::from_utf8_lossy(&b)
        );

        let (s2, _h2, b2) =
            raw_request_with_body(port, "GET", "/api/bigparam/5000000000", &[], b"");
        assert_eq!(s2, 200, "{}", String::from_utf8_lossy(&b2));
        assert_eq!(
            b2,
            b"5000000001",
            "i64 path param (E4 fixed, was truncated): {}",
            String::from_utf8_lossy(&b2)
        );
    }

    /// 错误收敛（D3/AC-03）：业务 record 含 error 字段 = 200 数据。
    #[test]
    fn http_e2e_plan734_a2r_error_field_is_data() {
        let server = super::common::start_server(super::router());
        let port = server.port;
        let (s, _h, b) = raw_request_with_body(port, "GET", "/api/errorfield", &[], b"");
        assert_eq!(s, 200, "error field is data, not prefix-guessed 500");
        let body = String::from_utf8_lossy(&b);
        assert!(body.contains("business-rejected"), "{body}");
        assert!(body.contains("7"), "{body}");
    }

    /// AC-03 反例：普通 int 不被 iterator/response-handle id 误判。
    #[test]
    fn http_e2e_plan734_a2r_plain_int_not_hijacked() {
        let server = super::common::start_server(super::router());
        let port = server.port;
        let (s, _h, b) = raw_request_with_body(port, "GET", "/api/plain", &[], b"");
        assert_eq!(s, 200);
        assert_eq!(b, b"734734", "plain int as JSON number");
    }

    #[test]
    fn plan705_e2e_async_return_final_value_and_int_counterexample() {
        let server = super::common::start_server(super::router());
        for (path, expected) in [("/api/async-later", "150"), ("/api/plain-int", "240")] {
            let (s, _, body) = raw_request_with_body(server.port, "GET", path, &[], b"");
            assert_eq!(s, 200);
            assert_eq!(body, expected.as_bytes());
        }
    }

    #[test]
    fn http_e2e_plan776_async_terminal_i64_full_width() {
        let server = super::common::start_server(super::router());
        let (s, _, body) = raw_request_with_body(server.port, "GET", "/api/async-big", &[], b"");
        assert_eq!(s, 200);
        assert_eq!(body, b"5000000000");
    }

    #[test]
    fn http_e2e_plan776_async_terminal_record_json() {
        let server = super::common::start_server(super::router());
        let (s, _, body) = raw_request_with_body(server.port, "GET", "/api/async-note", &[], b"");
        assert_eq!(s, 200);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"id":7,"title":"plan776"})
        );
    }
}
