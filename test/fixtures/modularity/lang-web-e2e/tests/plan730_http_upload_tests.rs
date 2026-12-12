//! PLAN-730: upload and download against production A2R transport adapters.
include!(concat!(env!("OUT_DIR"), "/upload.rs"));
mod http_e2e {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::path::PathBuf;
    use std::time::Duration;

    /// 固定唯一端口（729 已占 18950-18966；http_server e2e 已占 18731-18775）。
    const PORT_MP: u16 = 18970;
    const PORT_RAW: u16 = 18971;
    const PORT_AUTH: u16 = 18972;
    const PORT_CONF: u16 = 18973;
    const PORT_SLOW: u16 = 18974;
    const PORT_LEGACY: u16 = 18975;

    fn temp_roots(tag: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("plan730-e2e-{}-{}", tag, std::process::id()));
        std::fs::create_dir(&base).unwrap();
        let root = base.join("public");
        let staging = base.join("private-staging");
        std::fs::create_dir_all(root.join("mp")).unwrap();
        std::fs::create_dir_all(root.join("raw")).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        (root, staging)
    }

    struct Service {
        stop: Option<tokio::sync::oneshot::Sender<()>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl Drop for Service {
        fn drop(&mut self) {
            let _ = self.stop.take().unwrap().send(());
            self.thread.take().unwrap().join().unwrap();
        }
    }
    fn start_server(root: &std::path::Path, staging: &std::path::Path, port: u16) -> Service {
        use super::{__file_reply, __upload_reply, __upload_request};
        use a2r_std::http::{
            file_response, upload_commit, upload_error, upload_metadata, upload_receive,
            upload_reject,
        };
        use axum::{
            extract::{Path, Request, State},
            http::{HeaderMap, Method},
            routing::{get, post},
            Router,
        };
        auto_web::http_upload_service::install_upload_executor_service();
        type Roots = (String, String);
        async fn upload(
            State((root, staging)): State<Roots>,
            Path(kind): Path<String>,
            method: Method,
            headers: HeaderMap,
            request: Request,
        ) -> axum::response::Response {
            let (options, target) = match kind.as_str() {
                "mp" | "required" => (
                    r#"{"mode":"multipart","text_fields":["note","alpha","beta"]}"#,
                    "mp/blob.bin",
                ),
                "raw" => (r#"{"mode":"raw"}"#, "raw/data.bin"),
                _ => return __upload_reply(upload_error(404, "unknown upload kind")),
            };
            let session = upload_receive(
                __upload_request(&method, &headers, request),
                root,
                staging,
                options,
            )
            .await;
            let meta = upload_metadata(&session);
            if meta.contains(r#"{"state":"failed""#) {
                let failure: serde_json::Value = serde_json::from_str(&meta).unwrap();
                let message = failure["message"].as_str().unwrap();
                return __upload_reply(upload_reject(session, 0, message).await);
            }
            if kind == "required" {
                let info: serde_json::Value = serde_json::from_str(&meta).unwrap();
                for name in ["alpha", "beta"] {
                    if !info["fields"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item["name"] == name)
                    {
                        return __upload_reply(
                            upload_reject(session, 400, "missing required field").await,
                        );
                    }
                }
            }
            if meta.contains(r#""value":"deny""#) {
                return __upload_reply(upload_reject(session, 422, "business check failed").await);
            }
            __upload_reply(upload_commit(session, target).await)
        }
        async fn download(
            State((root, _)): State<Roots>,
            Path((dir, name)): Path<(String, String)>,
            method: Method,
            headers: HeaderMap,
        ) -> axum::response::Response {
            __file_reply(
                file_response(&root, &format!("{dir}/{name}"), "{}"),
                &method,
                &headers,
            )
            .await
        }
        async fn guarded(
            State((root, staging)): State<Roots>,
            method: Method,
            headers: HeaderMap,
            request: Request,
        ) -> axum::response::Response {
            let session = upload_receive(
                __upload_request(&method, &headers, request),
                root,
                staging,
                r#"{"mode":"multipart"}"#,
            )
            .await;
            __upload_reply(upload_commit(session, "mp/guarded.bin").await)
        }
        let app = Router::new()
            .route("/plain", get(|| async { axum::Json(730730) }))
            .route("/api/files/{dir}/{name}", get(download))
            .route("/api/uploads/{kind}", post(upload))
            .route(
                "/api/early",
                post(|| async { __upload_reply(upload_error(401, "missing token")) }),
            )
            .route("/guarded/mp", post(guarded))
            .route("/guarded/block", post(guarded))
            .layer(axum::middleware::from_fn(
                |req: Request, next: axum::middleware::Next| async move {
                    use axum::response::IntoResponse;
                    if req.uri().path() == "/guarded/block" {
                        return axum::Json(serde_json::json!({"error":"blocked"})).into_response();
                    }
                    if req.uri().path().starts_with("/guarded/") {
                        return axum::Json(serde_json::json!({"error":"auth required"}))
                            .into_response();
                    }
                    next.run(req).await
                },
            ))
            .with_state((
                root.to_str().unwrap().to_owned(),
                staging.to_str().unwrap().to_owned(),
            ));
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (stop, rx) = tokio::sync::oneshot::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener=tokio::net::TcpListener::from_std(listener).unwrap();
                tokio::select!{
                    _=rx=>{},
                    result=std::future::IntoFuture::into_future(axum::serve(listener,app))=>result.unwrap(),
                }
            });
        });
        Service {
            stop: Some(stop),
            thread: Some(thread),
        }
    }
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
        stream.set_read_timeout(Some(Duration::from_secs(60))).ok();
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        let has_cl = headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if !has_cl {
            req.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).unwrap();
        if !body.is_empty() {
            stream.write_all(body).unwrap();
        }
        let _ = stream.flush();
        read_response(&mut stream)
    }

    fn read_response(stream: &mut TcpStream) -> (u16, Vec<(String, String)>, Vec<u8>) {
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
        let status_line = lines.next().unwrap_or_default().to_string();
        let status: u16 = status_line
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
        let mut body = raw[header_end..].to_vec();
        while body.len() < cl {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n]);
        }
        body.truncate(cl);
        (status, hdrs, body)
    }

    fn multipart_body(boundary: &str, note: &str, file: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
        b.extend_from_slice(b"Content-Disposition: form-data; name=\"note\"\r\n\r\n");
        b.extend_from_slice(note.as_bytes());
        b.extend_from_slice(b"\r\n");
        b.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
        b.extend_from_slice(
            b"Content-Disposition: form-data; name=\"file\"; filename=\"blob.bin\"\r\n\r\n",
        );
        b.extend_from_slice(file);
        b.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());
        b
    }

    fn staging_is_empty(staging: &std::path::Path) -> bool {
        std::fs::read_dir(staging).unwrap().next().is_none()
    }

    fn connect(port: u16) -> TcpStream {
        for _ in 0..60 {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("connect to {port}");
    }

    /// multipart 上传→commit 201→729 路由下载同字节（12MiB>普通 10MiB）。
    #[test]
    fn http_e2e_plan730_a2r_multipart_upload_commit_download() {
        let (root, staging) = temp_roots("mp");
        let port = PORT_MP;
        let _service = start_server(&root, &staging, port);
        let payload: Vec<u8> = (0..12usize * 1024 * 1024)
            .map(|i| (i % 253) as u8)
            .collect();
        let body = multipart_body("P730BOUND", "hello", &payload);
        let (status, _hdrs, resp) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=P730BOUND")],
            &body,
        );
        assert_eq!(status, 201, "{}", String::from_utf8_lossy(&resp));
        let text = String::from_utf8_lossy(&resp).to_string();
        assert!(text.contains("\"ok\":true"), "{text}");
        assert!(text.contains("\"size\":\"12582912\""), "{text}");
        assert!(text.contains("\"path\":\"mp/blob.bin\""), "{text}");
        assert!(
            text.contains("\"name\":\"note\",\"value\":\"hello\""),
            "{text}"
        );
        assert!(staging_is_empty(&staging), "staging cleaned after commit");
        let on_disk = std::fs::read(root.join("mp/blob.bin")).unwrap();
        assert_eq!(on_disk.len(), payload.len());
        // 729 下载路由读同文件（字节相同——上传后下载互通，T-08 前置）。
        let (s2, _h2, downloaded) =
            raw_request_with_body(port, "GET", "/api/files/mp/blob.bin", &[], b"");
        assert_eq!(s2, 200);
        assert_eq!(downloaded, on_disk, "download bytes identical");
        // 同名再传 → 409（原文件不变）。
        let body2 = multipart_body("P730BOUND", "again", b"second");
        let (s3, _h3, r3) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=P730BOUND")],
            &body2,
        );
        assert_eq!(s3, 409, "{}", String::from_utf8_lossy(&r3));
        assert_eq!(std::fs::read(root.join("mp/blob.bin")).unwrap(), on_disk);
    }

    /// raw 上传 + 业务拒绝（字段 deny → 422，无公开文件，staging 清零）。
    #[test]
    fn http_e2e_plan730_a2r_raw_upload_and_business_reject() {
        let (root, staging) = temp_roots("raw");
        let port = PORT_RAW;
        let _service = start_server(&root, &staging, port);
        let (s1, _h1, b1) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/raw",
            &[("Content-Type", "application/octet-stream")],
            b"RAWPAYLOAD-bytes",
        );
        assert_eq!(s1, 201, "{}", String::from_utf8_lossy(&b1));
        assert_eq!(
            std::fs::read(root.join("raw/data.bin")).unwrap(),
            b"RAWPAYLOAD-bytes"
        );
        // 业务拒绝：multipart note=deny → 422，无公开文件、staging 清零。
        let body = multipart_body("B2", "deny", b"SECRET");
        let (s2, _h2, b2) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=B2")],
            &body,
        );
        assert_eq!(s2, 422, "{}", String::from_utf8_lossy(&b2));
        assert!(
            !root.join("mp/blob.bin").exists(),
            "rejected upload not published"
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !staging_is_empty(&staging) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(staging_is_empty(&staging), "staging cleaned after reject");
    }

    /// 鉴权先于存储：404 不解析不落盘；早拒（Expect: 100-continue 只发
    /// headers）不接收文件、staging 零创建；middleware 拒绝零落盘。
    #[test]
    fn http_e2e_plan730_a2r_auth_before_storage() {
        let (root, staging) = temp_roots("auth");
        let port = PORT_AUTH;
        let _service = start_server(&root, &staging, port);
        // 404：multipart 打未知路径——零文件零 staging（T-07 顺序修复证据）。
        let body = multipart_body("B3", "x", b"SHOULD-NOT-LAND");
        let (s1, _h1, _b1) = raw_request_with_body(
            port,
            "POST",
            "/api/nope",
            &[("Content-Type", "multipart/form-data; boundary=B3")],
            &body,
        );
        assert_eq!(s1, 404);
        assert!(staging_is_empty(&staging), "404 must not stage anything");
        // 早拒：Expect 100-continue 只发 headers——401 立即返回，无需发体。
        let mut stream = connect(port);
        stream.set_read_timeout(Some(Duration::from_secs(20))).ok();
        let req = "POST /api/early HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
                   Content-Type: multipart/form-data; boundary=B\r\n\
                   Expect: 100-continue\r\nContent-Length: 1000000\r\n\r\n";
        stream.write_all(req.as_bytes()).unwrap();
        let (s2, _h2, b2) = read_response(&mut stream);
        assert_eq!(s2, 401, "{}", String::from_utf8_lossy(&b2));
        assert!(String::from_utf8_lossy(&b2).contains("missing token"));
        assert!(staging_is_empty(&staging), "early reject stages nothing");
        // middleware 拒绝（短路体 legacy 200 形状）：零落盘（授权先于存储）。
        let (s3, _h3, b3) = raw_request_with_body(
            port,
            "POST",
            "/guarded/mp",
            &[("Content-Type", "application/octet-stream")],
            b"GUARDED",
        );
        assert_eq!(
            s3,
            200,
            "middleware short-circuit keeps legacy reply shape: {}",
            String::from_utf8_lossy(&b3)
        );
        assert!(
            staging_is_empty(&staging),
            "middleware reject stages nothing"
        );
        assert!(
            std::fs::read_dir(root.join("mp")).unwrap().next().is_none(),
            "no published file"
        );
    }

    /// 超限与畸形：CL 超 wire 预算 413（读体前）；坏 multipart 400 无发布。
    #[test]
    fn http_e2e_plan730_a2r_wire_caps_and_malformed() {
        let (root, staging) = temp_roots("cap");
        let port = PORT_CONF;
        let _service = start_server(&root, &staging, port);
        let mut stream = connect(port);
        stream.set_read_timeout(Some(Duration::from_secs(20))).ok();
        let req = "POST /api/uploads/mp HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
                   Content-Type: multipart/form-data; boundary=B\r\n\
                   Content-Length: 104857600\r\n\r\n";
        stream.write_all(req.as_bytes()).unwrap();
        let (s1, _h1, _b1) = read_response(&mut stream);
        assert_eq!(
            s1, 413,
            "declared CL over upload wire cap rejected pre-read"
        );
        assert!(staging_is_empty(&staging));
        // 坏 multipart（截断缺 closing boundary）→ 400，无公开文件。
        let mut truncated = multipart_body("B4", "n", b"DATA");
        truncated.truncate(truncated.len() - 12);
        let (s2, _h2, b2) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=B4")],
            &truncated,
        );
        assert_eq!(s2, 400, "{}", String::from_utf8_lossy(&b2));
        assert!(!root.join("mp/blob.bin").exists());
    }

    /// >30s 受控慢上传仍合法成功（期限切换：30s handler deadline 不杀上传）。
    #[test]
    fn http_e2e_plan730_a2r_slow_upload_survives_handler_deadline() {
        let (root, staging) = temp_roots("slow");
        let port = PORT_SLOW;
        let _service = start_server(&root, &staging, port);
        let payload: Vec<u8> = vec![0x5A; 12 * 1024 * 1024];
        let body = multipart_body("SLOWB", "slow", &payload);
        let mut stream = connect(port);
        stream.set_read_timeout(Some(Duration::from_secs(120))).ok();
        let head = format!(
            "POST /api/uploads/mp HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
             Content-Type: multipart/form-data; boundary=SLOWB\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        // 受控慢发：~36s 总时长（>30s 普通请求期限）。
        let started = std::time::Instant::now();
        for chunk in body.chunks(512 * 1024) {
            stream.write_all(chunk).unwrap();
            let _ = stream.flush();
            std::thread::sleep(Duration::from_millis(1500));
        }
        let (status, _hdrs, resp) = read_response(&mut stream);
        let elapsed = started.elapsed();
        assert!(elapsed.as_secs() > 30, "upload spanned >30s ({elapsed:?})");
        assert_eq!(status, 201, "{}", String::from_utf8_lossy(&resp));
        assert_eq!(
            std::fs::read(root.join("mp/blob.bin")).unwrap().len(),
            payload.len()
        );
    }

    /// R1 F-3：chunked 上传（Transfer-Encoding，无声明 Content-Length）——
    /// 逐块 wire 计数承载总量（不能只信声明值）；raw 201 字节一致。
    #[test]
    fn http_e2e_plan730_a2r_chunked_upload() {
        let (root, staging) = temp_roots("chunked");
        let port = 18981;
        let _service = start_server(&root, &staging, port);
        let payload: Vec<u8> = (0..300_000usize).map(|i| (i % 251) as u8).collect();
        let mut stream = connect(port);
        stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
        // keep-alive（无 Connection: close）：hyper 应答后不关闭连接——避免
        // 快速应答 + 客户端仍在写的 RST 竞态丢弃未读响应（loopback 14ms 收完）。
        let head = "POST /api/uploads/raw HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
        stream.write_all(head.as_bytes()).unwrap();
        for chunk in payload.chunks(64 * 1024) {
            let frame = format!("{:x}\r\n", chunk.len());
            stream.write_all(frame.as_bytes()).unwrap();
            stream.write_all(chunk).unwrap();
            stream.write_all(b"\r\n").unwrap();
        }
        // 终块：keep-alive 下无关闭竞态——严格写入。
        stream.write_all(b"0\r\n\r\n").expect("last chunk");
        let (status, _h, b) = read_response(&mut stream);
        assert_eq!(status, 201, "{}", String::from_utf8_lossy(&b));
        assert_eq!(std::fs::read(root.join("raw/data.bin")).unwrap(), payload);
    }

    /// R1 F-2/F-4：quoted boundary wire + 配额满 503（active=1/queue=1 旋钮：
    /// 慢上传占住 active，第二笔在队列 600ms 期限后 503）+ 慢传输期间
    /// 20 次 health 独立连接均 <500ms（owner 不被接收阻塞）。
    #[test]
    fn http_e2e_plan730_a2r_quota_and_health_under_load() {
        // The host samples quotas once per process. Start this case with its
        // own limits even when a libtest run has already served other requests.
        let limits = [
            ("AUTO_HTTP_UPLOAD_ACTIVE", "1"),
            ("AUTO_HTTP_UPLOAD_QUEUE", "1"),
            ("AUTO_HTTP_UPLOAD_QUEUE_TIMEOUT_MS", "600"),
        ];
        if !limits
            .iter()
            .all(|(key, value)| std::env::var(key).as_deref() == Ok(*value))
        {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .envs(limits)
                .args([
                    "--exact",
                    "http_e2e::http_e2e_plan730_a2r_quota_and_health_under_load",
                ])
                .output()
                .unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let (root, staging) = temp_roots("quota");
        let port = 18982;
        let _service = start_server(&root, &staging, port);
        // 占位连接：raw 慢上传（占住唯一 active 许可）。
        let mut holder = connect(port);
        holder.set_read_timeout(Some(Duration::from_secs(60))).ok();
        let head = "POST /api/uploads/raw HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/octet-stream\r\nContent-Length: 524288\r\n\r\n";
        holder.write_all(head.as_bytes()).unwrap();
        holder.write_all(&vec![b'H'; 64 * 1024]).unwrap();
        // health 探测（20 次独立连接，每次 <500ms——owner 在接收 park 期仍服务）。
        for i in 0..20 {
            let t0 = std::time::Instant::now();
            let (s, _h, b) = raw_request_with_body(port, "GET", "/plain", &[], b"");
            let dt = t0.elapsed();
            assert_eq!(s, 200, "health #{i}: {}", String::from_utf8_lossy(&b));
            assert!(
                dt.as_millis() < 500,
                "health #{i} took {dt:?} (owner blocked?)"
            );
            std::thread::sleep(Duration::from_millis(60));
        }
        // 第二笔上传：queue=1 满且 active 被占 → 600ms 队列期限 → 503。
        let t0 = std::time::Instant::now();
        let (s2, h2, b2) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/raw",
            &[("Content-Type", "application/octet-stream")],
            b"SECOND",
        );
        let dt2 = t0.elapsed();
        assert_eq!(s2, 503, "{}", String::from_utf8_lossy(&b2));
        // R1 F-4 修复后走真实配额路径：queue_full 收据 + 准入期限（~600ms）内。
        assert!(
            String::from_utf8_lossy(&b2).contains("queue_full"),
            "queue-full receipt: {dt2:?} {b2:?}"
        );
        assert!(
            dt2.as_secs() < 5,
            "admission deadline bounds the wait: {dt2:?}"
        );
        assert!(
            h2.iter().any(|(k, _)| k == "content-type"),
            "receipt JSON reply"
        );
        // holder 完成（写完剩余 body）→ 201（active 释放、字节完整）。
        let rest = vec![b'H'; 524288 - 64 * 1024];
        holder.write_all(&rest).unwrap();
        let (sh, _hh, bh) = read_response(&mut holder);
        assert_eq!(
            sh,
            201,
            "holder completes: {}",
            String::from_utf8_lossy(&bh)
        );
        assert_eq!(
            std::fs::read(root.join("raw/data.bin")).unwrap().len(),
            524288
        );
    }

    /// R1 F-2：quoted boundary wire（独立测试——默认配额环境）。
    #[test]
    fn http_e2e_plan730_a2r_quoted_boundary_wire() {
        let (root, staging) = temp_roots("quoted");
        let port = 18983;
        let _service = start_server(&root, &staging, port);
        let payload: Vec<u8> = (0..4096usize).map(|i| (i % 251) as u8).collect();
        let body = multipart_body("QB730", "hi", &payload);
        let (sq, _hq, bq) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=\"QB730\"")],
            &body,
        );
        assert_eq!(sq, 201, "quoted boundary: {}", String::from_utf8_lossy(&bq));
        assert_eq!(std::fs::read(root.join("mp/blob.bin")).unwrap(), payload);
    }

    /// R1 F-5：断连收口——接收中途客户端关连接 → staging 清理（无残留）。
    #[test]
    fn http_e2e_plan730_a2r_disconnect_cleans_staging() {
        let (root, staging) = temp_roots("disc");
        let port = 18983;
        let _service = start_server(&root, &staging, port);
        let mut s = connect(port);
        let head = "POST /api/uploads/raw HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: application/octet-stream\r\nContent-Length: 524288\r\n\r\n";
        s.write_all(head.as_bytes()).unwrap();
        s.write_all(&vec![b'D'; 128 * 1024]).unwrap();
        let _ = s.flush();
        // 确证断连：drop（close）客户端侧。
        drop(s);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while (std::fs::read_dir(&staging).unwrap().next().is_some()
            || auto_web::http_upload_service::upload_session_count() > 0)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(
            std::fs::read_dir(&staging).unwrap().next().is_none(),
            "disconnect mid-upload cleans staging"
        );
        assert_eq!(auto_web::http_upload_service::upload_session_count(), 0);
        assert!(!root.join("raw/data.bin").exists(), "nothing published");
    }

    /// T-08 互通闭环：727 客户端 transfer_upload（multipart/raw/字段）→
    /// 730 服务端 201 → 729 路由下载比对 → 727 transfer_download 落盘比对
    /// （同 hash 链，不是两组各自 mock）；拒绝/超限路径客户端收到非 2xx。
    #[test]
    fn http_e2e_plan730_client730_server_interop() {
        let (root, staging) = temp_roots("interop");
        let port = 18980;
        let _service = start_server(&root, &staging, port);
        let base = format!("http://127.0.0.1:{port}");
        let src_file = root.parent().unwrap().join("client-src.bin");
        let data: Vec<u8> = (0usize..(2 * 1024 * 1024))
            .map(|i| (i % 249) as u8)
            .collect();
        std::fs::write(&src_file, &data).unwrap();

        // 1. 727 multipart 上传 → 201（note 字段随行）。
        let t = a2r_std::http::transfer_upload(
            &format!("{base}/api/uploads/mp"),
            src_file.to_str().unwrap(),
            r#"{"field":"file","fields":{"note":"from727"}}"#,
        );
        let receipt = a2r_std::http::transfer_wait_typed(&t);
        assert_eq!(receipt.kind.as_str(), "success", "{receipt:?}");
        assert_eq!(receipt.status, Some(201), "201 committed: {receipt:?}");
        // 服务端落盘字节一致。
        assert_eq!(std::fs::read(root.join("mp/blob.bin")).unwrap(), data);

        // 2. 729 下载路由（服务端同文件）：客户端 transfer_download 比对。
        let dl_dst = root.parent().unwrap().join("client-dl.bin");
        let t2 = a2r_std::http::transfer_download(
            &format!("{base}/api/files/mp/blob.bin"),
            dl_dst.to_str().unwrap(),
            "{}",
        );
        let receipt2 = a2r_std::http::transfer_wait_typed(&t2);
        assert_eq!(receipt2.kind.as_str(), "success", "{receipt2:?}");
        assert_eq!(std::fs::read(&dl_dst).unwrap(), data, "上传后下载同字节");

        // 3. raw 上传 → 201（无字段）。
        let t3 = a2r_std::http::transfer_upload(
            &format!("{base}/api/uploads/raw"),
            src_file.to_str().unwrap(),
            r#"{"mode":"raw"}"#,
        );
        let receipt3 = a2r_std::http::transfer_wait_typed(&t3);
        assert_eq!(receipt3.kind.as_str(), "success", "{receipt3:?}");
        assert_eq!(std::fs::read(root.join("raw/data.bin")).unwrap(), data);

        // 4. 同名冲突（客户端视角）：非 2xx 失败（不重放 POST 覆盖）。
        let t4 = a2r_std::http::transfer_upload(
            &format!("{base}/api/uploads/mp"),
            src_file.to_str().unwrap(),
            r#"{"field":"file"}"#,
        );
        let receipt4 = a2r_std::http::transfer_wait_typed(&t4);
        assert_eq!(
            receipt4.kind.as_str(),
            "failed",
            "conflict is a failure: {receipt4:?}"
        );
        assert_eq!(receipt4.status, Some(409), "{receipt4:?}");
        assert_eq!(
            std::fs::read(root.join("mp/blob.bin")).unwrap(),
            data,
            "冲突后原文件不变"
        );

        // 5. 业务拒绝（note=deny → 422）：客户端收到非 2xx。
        let deny_src = root.parent().unwrap().join("client-deny.bin");
        std::fs::write(&deny_src, b"DENY-ME").unwrap();
        let t5 = a2r_std::http::transfer_upload(
            &format!("{base}/api/uploads/mp"),
            deny_src.to_str().unwrap(),
            r#"{"field":"file","fields":{"note":"deny"}}"#,
        );
        let receipt5 = a2r_std::http::transfer_wait_typed(&t5);
        assert_eq!(receipt5.kind.as_str(), "failed", "{receipt5:?}");
        assert_eq!(receipt5.status, Some(422), "{receipt5:?}");
        // staging 清零（拒绝清理收口）。
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while staging_is_empty(&staging) == false && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(staging_is_empty(&staging), "拒绝后 staging 清零");
    }

    /// 上传路由存在时普通端点不受影响（普通 int 反例不被上传收据门误判）。
    #[test]
    fn http_e2e_plan730_a2r_plain_endpoint_untouched() {
        let (root, staging) = temp_roots("plain");
        let port = PORT_LEGACY;
        let _service = start_server(&root, &staging, port);
        let (s, _h, b) = raw_request_with_body(port, "GET", "/plain", &[], b"");
        assert_eq!(s, 200);
        assert_eq!(
            b, b"730730",
            "plain int endpoint not hijacked by upload gates"
        );
    }

    /// PLAN-1317 removed VM multipart storage. The typed adapter admits one
    /// file, short circuits denied requests and leaves the admitted file intact.
    #[test]
    fn http_e2e_plan730_legacy_middleware_reject_no_write() {
        let (root, staging) = temp_roots("legacy-mw");
        let port = 18977;
        let _service = start_server(&root, &staging, port);
        let (s, _, _) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=L1")],
            &multipart_body("L1", "x", b"LEGACY-DATA"),
        );
        assert_eq!(s, 201);
        let (s, _, b) = raw_request_with_body(
            port,
            "POST",
            "/guarded/block",
            &[("Content-Type", "multipart/form-data; boundary=L2")],
            &multipart_body("L2", "y", b"LEGACY-DATA-2"),
        );
        assert_eq!(s, 200);
        assert!(String::from_utf8_lossy(&b).contains("blocked"));
        assert_eq!(std::fs::read_dir(root.join("mp")).unwrap().count(), 1);
        assert_eq!(
            std::fs::read(root.join("mp/blob.bin")).unwrap(),
            b"LEGACY-DATA"
        );
        assert!(staging_is_empty(&staging));
    }

    #[test]
    fn http_e2e_plan730_legacy_write_failure_500() {
        let (root, staging) = temp_roots("legacy-wf");
        let blocker = staging.join("blocker.file");
        std::fs::write(&blocker, b"not a dir").unwrap();
        let port = 18978;
        let _service = start_server(&root, &blocker.join("uploads"), port);
        let (s, _, b) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/mp",
            &[("Content-Type", "multipart/form-data; boundary=W1")],
            &multipart_body("W1", "x", b"LEGACY"),
        );
        let text = String::from_utf8(b).unwrap();
        assert_eq!(s, 500, "{text}");
        assert!(
            text.contains("staging") || text.contains("storage"),
            "{text}"
        );
        assert!(!root.join("mp/blob.bin").exists());
        assert_eq!(std::fs::read(blocker).unwrap(), b"not a dir");
    }

    #[test]
    fn http_e2e_plan730_legacy_bind_failure_cleans() {
        let (root, staging) = temp_roots("legacy-bind");
        let port = 18979;
        let _service = start_server(&root, &staging, port);
        let (s, _, b) = raw_request_with_body(
            port,
            "POST",
            "/api/uploads/required",
            &[("Content-Type", "multipart/form-data; boundary=B1")],
            &multipart_body("B1", "x", b"LEGACY"),
        );
        assert_eq!(s, 400, "{}", String::from_utf8_lossy(&b));
        assert!(String::from_utf8_lossy(&b).contains("missing required field"));
        assert!(staging_is_empty(&staging));
        assert!(!root.join("mp/blob.bin").exists());
    }
}
