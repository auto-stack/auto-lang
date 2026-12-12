// ============================================================================
// http_e2e_plan736（真 TCP；P729-D1 drain 窗 wire）
// ============================================================================

include!(concat!(env!("OUT_DIR"), "/service.rs"));

const CRLF: &str = "\r\n";

fn raw_get(port: u16, path: &str) -> Option<String> {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    let req = format!(
        "GET {path} HTTP/1.1{c}Host: 127.0.0.1{c}Connection: close{c}{c}",
        c = CRLF
    );
    stream.write_all(req.as_bytes()).ok()?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .ok()?;
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    Some(buf)
}

/// P729-D1 专项：在途文件 body 在 shutdown drain 窗内自然完成（729 在途 FS
/// 不中断）+ drain 期 ready 不再 200 + 端口释放重绑。真 TCP、注入关停（与
/// Ctrl+C 汇入同一 watch——headless 的确定性注入路径，实机信号面见 SD-01）。
#[test]
fn http_e2e_plan736_file_body_drain_window_and_rebind() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let blob = dir.join("drain-blob.bin");
    let payload: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
    std::fs::write(&blob, &payload).unwrap();
    let dir_s = dir.to_string_lossy().replace('\\', "/");
    let port: u16 = 18610;

    // 服务面装配（显式 config seam）：drain 窗 2s，port 固定。
    let cfg = std::sync::Arc::new(
        auto_web::http_service_config::resolve_service_config(
            r#"{"profile":"development","listen":{"port":18610},"limits":{"drain_timeout_ms":2000}}"#,
            None,
        )
        .unwrap(),
    );
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let app = axum::Router::new().route(
                "/api/blob",
                axum::routing::get(
                    move |method: axum::http::Method, headers: axum::http::HeaderMap| async move {
                        let descriptor =
                            a2r_std::http::file_response(&dir_s, "drain-blob.bin", "{}");
                        __file_reply(descriptor, &method, &headers).await
                    },
                ),
            );
            serve(
                tokio::net::TcpListener::from_std(listener).unwrap(),
                app,
                cfg,
            )
            .await;
        });
    });

    // ready：health/ready 200（非纯 TCP——身份门）。
    let mut ready = false;
    for _ in 0..100 {
        if let Some(resp) = raw_get(port, "/__auto/health/ready") {
            if resp.starts_with("HTTP/1.1 200") {
                ready = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    assert!(ready, "service did not become ready");

    // 在途下载：读到 headers 末尾（\r\n\r\n），body 保持部分未读（在途）。
    let mut dl = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let req = format!(
        "GET /api/blob HTTP/1.1{c}Host: 127.0.0.1{c}Connection: close{c}{c}",
        c = CRLF
    );
    dl.write_all(req.as_bytes()).unwrap();
    dl.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let head_end;
    let mut received: Vec<u8> = Vec::new();
    loop {
        let mut chunk = [0u8; 4096];
        let n = dl.read(&mut chunk).expect("read during flight");
        if n == 0 {
            panic!("stream ended before headers");
        }
        received.extend_from_slice(&chunk[..n]);
        if let Some(pos) = received.windows(4).position(|w| w == b"\r\n\r\n") {
            head_end = pos + 4;
            break;
        }
    }
    assert!(
        received.starts_with(b"HTTP/1.1 200"),
        "{}",
        String::from_utf8_lossy(&received[..head_end.min(received.len())])
    );
    let body_so_far = received.split_off(head_end);

    // 注入关停（同一 watch）：draining 期 ready 不得再 200。
    assert!(
        __SHUTDOWN_TX.get().unwrap().send(true).is_ok(),
        "shutdown trigger must be registered"
    );
    std::thread::sleep(Duration::from_millis(150));
    if let Some(resp) = raw_get(port, "/__auto/health/ready") {
        assert!(
            !resp.starts_with("HTTP/1.1 200"),
            "ready must not be 200 during drain: {}",
            &resp[..44.min(resp.len())]
        );
    }

    // 在途 body 必须完整收完（729 在途 FS 不中断；drain 窗 2s 覆盖本地读）。
    let mut rest = Vec::new();
    dl.read_to_end(&mut rest).expect("in-flight body completes");
    drop(dl);
    let mut full_body = body_so_far;
    full_body.extend_from_slice(&rest);
    assert_eq!(
        full_body.len(),
        payload.len(),
        "in-flight file body delivered in full across drain"
    );
    assert_eq!(full_body, payload, "in-flight body bytes identical");

    // 端口释放重绑（P729-D1 收尾面，与 699 同证）。
    server.join().unwrap();
    let mut rebound = false;
    for _ in 0..20 {
        match std::net::TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => {
                rebound = true;
                drop(l);
                break;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        }
    }
    assert!(rebound, "port must be releasable after drain completes");
}
