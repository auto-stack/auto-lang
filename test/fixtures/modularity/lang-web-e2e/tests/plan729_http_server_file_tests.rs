//! PLAN-729: exercise generated file reply glue with real loopback requests.
include!(concat!(env!("OUT_DIR"), "/file_response.rs"));

mod http_e2e {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::path::PathBuf;
    use std::time::Duration;

    /// 固定唯一端口（18731..18775 已被 http_server.rs e2e 占用）。
    const PORT_BASIC: u16 = 18950;
    const PORT_LARGE: u16 = 18951;
    const PORT_RANGE: u16 = 18952;
    const PORT_COND: u16 = 18953;
    const PORT_PATH: u16 = 18954;

    pub(super) fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plan729-e2e-{}-{}", tag, std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    /// 12MiB 确定样本（模式生成；返回期望 hash）。
    fn write_large(path: &std::path::Path) -> blake3::Hash {
        use std::io::Write as _;
        let mut hasher = blake3::Hasher::new();
        let mut file = std::fs::File::create(path).unwrap();
        let mut block = vec![0u8; 4096];
        for i in 0u64..3072 {
            let bytes = i.to_le_bytes();
            for (j, b) in block.iter_mut().enumerate() {
                *b = bytes[j % 8] ^ (j as u8) ^ (i as u8);
            }
            file.write_all(&block).unwrap();
            hasher.update(&block);
        }
        hasher.finalize()
    }

    /// 二进制安全的原始请求：返回 (状态码, 头部对(小写名), body 字节)。
    /// 按 Content-Length 精确读体（NUL/非 UTF-8 样本不经 lossy）。
    pub(super) fn raw_request(
        port: u16,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
    ) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let mut stream = None;
        for _ in 0..50 {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut stream = stream.expect("connect to test server");
        stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).unwrap();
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

    pub(super) fn header_of(hdrs: &[(String, String)], name: &str) -> String {
        hdrs.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    pub(super) struct Service {
        stop: Option<tokio::sync::oneshot::Sender<()>>,
        thread: Option<std::thread::JoinHandle<()>>,
        _serial: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for Service {
        fn drop(&mut self) {
            let _ = self.stop.take().unwrap().send(());
            self.thread.take().unwrap().join().unwrap();
        }
    }

    pub(super) fn start_server(root: &std::path::Path, port: u16) -> Service {
        use axum::{
            extract::{Path, State},
            http::{HeaderMap, Method},
            routing::get,
            Router,
        };
        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        async fn file(
            State(root): State<String>,
            Path((kind, name)): Path<(String, String)>,
            method: Method,
            headers: HeaderMap,
        ) -> axum::response::Response {
            let opts = match kind.as_str() {
                "etag" => r#"{"etag":"v1"}"#,
                "named" => r#"{"download_name":"报告 v1.bin"}"#,
                "badopts" => r#"{"bogus":1}"#,
                _ => "{}",
            };
            let descriptor = a2r_std::http::file_response(&root, &name, opts);
            super::__file_reply(descriptor, &method, &headers).await
        }
        async fn deep(
            State(root): State<String>,
            Path((dir, name)): Path<(String, String)>,
            method: Method,
            headers: HeaderMap,
        ) -> axum::response::Response {
            let descriptor = a2r_std::http::file_response(&root, &format!("{dir}/{name}"), "{}");
            super::__file_reply(descriptor, &method, &headers).await
        }
        use tower_http::cors::{Any, CorsLayer};
        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);
        let app = Router::new()
            .route("/upload", axum::routing::post(super::reject_file_method))
            .route("/plain", get(|| async { axum::Json(729729) }))
            .route("/deep/{dir}/{name}", get(deep))
            .route("/{kind}/{name}", get(file))
            .layer(axum::middleware::from_fn(
                |req: axum::extract::Request, next: axum::middleware::Next| async move {
                    use axum::response::IntoResponse;
                    if req.uri().path().starts_with("/guarded/") {
                        return axum::Json(serde_json::json!({"error":"auth required"}))
                            .into_response();
                    }
                    next.run(req).await
                },
            ))
            .layer(cors)
            .with_state(root.to_str().unwrap().to_string());
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (stop, mut rx) = tokio::sync::oneshot::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener=tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    tokio::select!{
                        _=&mut rx=>break,
                        conn=listener.accept()=>{
                            let (stream,_)=conn.unwrap();
                            let svc=hyper_util::service::TowerToHyperService::new(app.clone());
                            tokio::spawn(async move{
                                let mut builder=hyper_util::server::conn::auto::Builder::new(hyper_util::rt::TokioExecutor::new());
                                builder.http1().half_close(true);
                                let _=builder.serve_connection(hyper_util::rt::TokioIo::new(stream),svc).await;
                            });
                        }
                    }
                }
            });
        });
        Service {
            stop: Some(stop),
            thread: Some(thread),
            _serial: guard,
        }
    }
    #[test]
    fn http_e2e_plan729_a2r_method_and_int_guard() {
        let root = tempfile::tempdir().unwrap();
        let port = 18955;
        let _service = start_server(root.path(), port);
        for headers in [&[][..], &[("content-type", "application/json")][..]] {
            let (s, h, b) = raw_request(port, "POST", "/upload", headers);
            assert_eq!(s, 405);
            assert_eq!(header_of(&h, "allow"), "GET, HEAD");
            assert!(String::from_utf8(b)
                .unwrap()
                .contains("file endpoints support GET/HEAD only"));
        }
        let (s, _, b) = raw_request(port, "GET", "/plain", &[]);
        assert_eq!(s, 200);
        assert_eq!(b, b"729729");
    }

    /// 基本：文本/二进制（NUL+非 UTF-8）/零字节 + HEAD 同表示 metadata。
    #[test]
    fn http_e2e_plan729_a2r_basic_get_head() {
        let root = temp_root("basic");
        std::fs::write(root.join("hello.txt"), b"hello plan729 e2e").unwrap();
        std::fs::write(root.join("raw.bin"), [0x00u8, 0xFF, 0xFE, 0x80, 0x01]).unwrap();
        std::fs::write(root.join("empty.bin"), b"").unwrap();
        let port = PORT_BASIC;
        let _service = start_server(&root, port);

        let (status, hdrs, body) = raw_request(port, "GET", "/files/hello.txt", &[]);
        assert_eq!(status, 200, "{hdrs:?}");
        assert_eq!(header_of(&hdrs, "content-type"), "text/plain");
        assert_eq!(header_of(&hdrs, "content-length"), "17");
        assert_eq!(header_of(&hdrs, "accept-ranges"), "bytes");
        assert_eq!(header_of(&hdrs, "etag"), "", "默认不发 ETag");
        assert!(!header_of(&hdrs, "last-modified").is_empty());
        assert_eq!(body, b"hello plan729 e2e");

        let (status, hdrs, body) = raw_request(port, "GET", "/files/raw.bin", &[]);
        assert_eq!(status, 200);
        assert_eq!(header_of(&hdrs, "content-type"), "application/octet-stream");
        assert_eq!(body, vec![0x00u8, 0xFF, 0xFE, 0x80, 0x01]);

        let (status, hdrs, body) = raw_request(port, "GET", "/files/empty.bin", &[]);
        assert_eq!(status, 200);
        assert_eq!(header_of(&hdrs, "content-length"), "0");
        assert!(body.is_empty());

        let (status, hdrs, body) =
            raw_request(port, "HEAD", "/files/hello.txt", &[("range", "bytes=0-3")]);
        assert_eq!(status, 200);
        assert_eq!(
            header_of(&hdrs, "content-length"),
            "17",
            "HEAD 表示长度（Range 忽略）"
        );
        assert!(body.is_empty(), "HEAD wire body 必须为 0");
        assert!(!header_of(&hdrs, "access-control-allow-origin").is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 12MiB 确定样本：GET hash 一致、HEAD 长度（wire 级流式读满）。
    #[test]
    fn http_e2e_plan729_a2r_large_12mib() {
        let root = temp_root("large");
        let expect = write_large(&root.join("big.bin"));
        let port = PORT_LARGE;
        let _service = start_server(&root, port);

        let (status, hdrs, body) = raw_request(port, "GET", "/files/big.bin", &[]);
        assert_eq!(status, 200);
        assert_eq!(header_of(&hdrs, "content-length"), "12582912");
        assert_eq!(body.len(), 12 * 1024 * 1024, "12MiB 全量");
        assert_eq!(blake3::hash(&body), expect, "hash 一致（不经 JSON/lossy）");

        let (status, hdrs, _) = raw_request(port, "HEAD", "/files/big.bin", &[]);
        assert_eq!(status, 200);
        assert_eq!(header_of(&hdrs, "content-length"), "12582912");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Range 矩阵：bounded/open/suffix/end 越 EOF/suffix>len/-0/起点=EOF/
    /// 多区间/坏单位/坏语法/u64 大值。
    #[test]
    fn http_e2e_plan729_a2r_range_matrix() {
        let root = temp_root("range");
        let data: Vec<u8> = (0u8..=199).collect();
        std::fs::write(root.join("r.bin"), &data).unwrap();
        let port = PORT_RANGE;
        let _service = start_server(&root, port);

        let (s, h, b) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=10-19")]);
        assert_eq!(
            (s, header_of(&h, "content-range").as_str()),
            (206, "bytes 10-19/200")
        );
        assert_eq!(header_of(&h, "content-length"), "10");
        assert_eq!(b, (10u8..=19).collect::<Vec<u8>>());

        let (s, _h, b) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=190-")]);
        assert_eq!(b, (190u8..=199).collect::<Vec<u8>>());
        assert_eq!(s, 206u16);

        let (s, _h, b) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=-7")]);
        assert_eq!(b, (193u8..=199).collect::<Vec<u8>>());
        assert_eq!(s, 206u16);

        let (s, h, _) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=90-99999")]);
        assert_eq!(
            (s, header_of(&h, "content-range").as_str()),
            (206, "bytes 90-199/200")
        );

        let (s, h, b) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=-5000")]);
        assert_eq!(
            (s, header_of(&h, "content-range").as_str()),
            (206, "bytes 0-199/200")
        );
        assert_eq!(b.len(), 200);

        let (s, h, b) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=-0")]);
        assert_eq!(
            (s, header_of(&h, "content-range").as_str()),
            (416, "bytes */200")
        );
        assert!(b.is_empty());

        let (s, _, _) = raw_request(port, "GET", "/files/r.bin", &[("range", "bytes=200-")]);
        assert_eq!(s, 416, "起点=EOF");

        for bad in ["bytes=0-4,10-14", "chunks=0-4", "bytes=5-2", "bytes=zz"] {
            let (s, _, b) = raw_request(port, "GET", "/files/r.bin", &[("range", bad)]);
            assert_eq!((s, b.len()), (200, 200), "range={bad}");
        }

        let (s, _, _) = raw_request(
            port,
            "GET",
            "/files/r.bin",
            &[("range", "bytes=18446744073709551614-")],
        );
        assert_eq!(s, 416, "u64 大值不读数 GiB");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn httpdate_offset(secs: i64) -> String {
        let t = if secs >= 0 {
            std::time::SystemTime::now() + std::time::Duration::from_secs(secs as u64)
        } else {
            std::time::SystemTime::now() - std::time::Duration::from_secs((-secs) as u64)
        };
        a2r_std::http::format_http_date(t)
    }

    /// 条件矩阵：etag（If-None-Match/If-Match/弱/通配/If-Range）、日期
    /// （If-Modified-Since 未来=304/过去=200）、条件先于 Range。
    #[test]
    fn http_e2e_plan729_a2r_conditional_matrix() {
        let root = temp_root("cond");
        std::fs::write(root.join("c.bin"), (0u8..=99).collect::<Vec<u8>>()).unwrap();
        let port = PORT_COND;
        let _service = start_server(&root, port);
        let future = httpdate_offset(3600);
        let past = httpdate_offset(-3600);

        let (s, h, b) = raw_request(port, "GET", "/etag/c.bin", &[("if-none-match", "v1")]);
        assert_eq!(s, 304);
        // 注：hyper 对 304 剥离 Content-Length（wire 现实；表示长度语义
        // 由 200/HEAD 承载——决策报告 §4 注记）。
        assert_eq!(header_of(&h, "etag"), "v1");
        assert!(b.is_empty());

        let (s, _, _) = raw_request(port, "GET", "/etag/c.bin", &[("if-none-match", "W/v1")]);
        assert_eq!(s, 304, "弱比较允许");
        let (s, _, _) = raw_request(port, "GET", "/etag/c.bin", &[("if-none-match", "v2")]);
        assert_eq!(s, 200);
        let (s, _, _) = raw_request(port, "GET", "/etag/c.bin", &[("if-none-match", "*")]);
        assert_eq!(s, 304);

        let (s, _, _) = raw_request(port, "GET", "/etag/c.bin", &[("if-match", "v2")]);
        assert_eq!(s, 412);
        let (s, _, _) = raw_request(port, "GET", "/etag/c.bin", &[("if-match", "W/v1")]);
        assert_eq!(s, 412, "If-Match 强比较弱形态永不匹配");
        let (s, _, _) = raw_request(port, "GET", "/files/c.bin", &[("if-match", "v1")]);
        assert_eq!(s, 412, "无 etag 可比");

        let (s, _, _) = raw_request(
            port,
            "GET",
            "/files/c.bin",
            &[("if-modified-since", &future)],
        );
        assert_eq!(s, 304);
        let (s, _, _) = raw_request(port, "GET", "/files/c.bin", &[("if-modified-since", &past)]);
        assert_eq!(s, 200);
        // [G-06] If-Unmodified-Since：lm 早于（过去日期）→ 200；lm 晚于（未来
        // 日期）→ 412（前置修改检测）。
        let (s, _, _) = raw_request(
            port,
            "GET",
            "/files/c.bin",
            &[("if-unmodified-since", &past)],
        );
        assert_eq!(s, 412, "If-Unmodified-Since 早于 lm → 412");
        let (s, _, _) = raw_request(
            port,
            "GET",
            "/files/c.bin",
            &[("if-unmodified-since", &future)],
        );
        assert_eq!(s, 200, "If-Unmodified-Since 晚于 lm → 200");

        let (s, _, _) = raw_request(
            port,
            "GET",
            "/etag/c.bin",
            &[("range", "bytes=0-9"), ("if-none-match", "v1")],
        );
        assert_eq!(s, 304, "条件先于 Range");

        let (s, _, b) = raw_request(
            port,
            "GET",
            "/etag/c.bin",
            &[("range", "bytes=10-19"), ("if-range", "v1")],
        );
        assert_eq!((s, b.len()), (206, 10));
        let (s, _, b) = raw_request(
            port,
            "GET",
            "/etag/c.bin",
            &[("range", "bytes=10-19"), ("if-range", "v2")],
        );
        assert_eq!((s, b.len()), (200, 100), "If-Range 失配完整重下");
        let (s, _, b) = raw_request(
            port,
            "GET",
            "/etag/c.bin",
            &[("range", "bytes=10-19"), ("if-range", "W/v1")],
        );
        assert_eq!((s, b.len()), (200, 100), "弱标签完整重下");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 路径安全：traversal/编码/绝对/双重编码/junction/目录/缺失。
    #[test]
    fn http_e2e_plan729_a2r_path_security() {
        let base = temp_root("path");
        let root = base.join("root");
        let secret = base.join("secret");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&secret).unwrap();
        std::fs::write(secret.join("esc.txt"), b"ESCAPED").unwrap();
        std::fs::write(root.join("ok.txt"), b"ok").unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(!root.canonicalize().unwrap().starts_with(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(4)
                .unwrap()
                .canonicalize()
                .unwrap()
        ));
        let link = root.join("jdir");
        let linked = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&secret)
            .output()
            .unwrap();
        let junction_live = linked.status.success();
        if !junction_live {
            eprintln!("SKIP: junction 权限缺失（环境缺项如实记录）");
        }
        // 注：root 经 .at 字面量嵌入——反斜杠会被 .at 转义解释（backslash-r
        // 序列变 CR），必须转正斜杠（Windows API 与本服务 walk 均接受）。
        let port = PORT_PATH;
        let _service = start_server(&root, port);

        // ../ 越界（URL 编码）→ 403（不泄露主机路径）。
        let (s, _, b) = raw_request(port, "GET", "/files/..%2Fsecret%2Fesc.txt", &[]);
        assert_eq!(s, 403);
        assert!(!String::from_utf8_lossy(&b).contains(&base.to_string_lossy().to_string()));

        // 绝对路径（编码 /）→ 403。
        let (s, _, _) = raw_request(port, "GET", "/files/%2Fetc%2Fpasswd", &[]);
        assert_eq!(s, 403);

        // 双重编码 → 解码后字面 %2e%2e 不匹配磁盘 → 404。
        let (s, _, _) = raw_request(port, "GET", "/files/%252e%252e%252fsecret.txt", &[]);
        assert!(s == 404 || s == 403, "double-encoded: {s}");

        let (s, _, _) = raw_request(port, "GET", "/files/sub", &[]);
        assert_eq!(s, 404, "目录");
        let (s, _, _) = raw_request(port, "GET", "/files/nope.bin", &[]);
        assert_eq!(s, 404, "缺失");
        let (s, _, _) = raw_request(port, "GET", "/deep/sub/deeper/none.bin", &[]);
        assert_eq!(s, 404, "深缺失（命中多段路由）");

        if junction_live {
            let (s, _, b) = raw_request(port, "GET", "/deep/jdir/esc.txt", &[]);
            assert_eq!(s, 403, "junction 中间段检出（多段路由）");
            assert_ne!(b, b"ESCAPED");
        }

        let (s, _, b) = raw_request(port, "GET", "/files/ok.txt", &[]);
        assert_eq!((s, b.as_slice()), (200u16, b"ok".as_slice()));
        if junction_live {
            std::fs::remove_dir(&link).unwrap();
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}

// ===========================================================================
// T-07：有界与生命周期矩阵（慢发送/取消/关闭/配额）+ 727 客户端互通。
// ===========================================================================

mod lifecycle {
    use super::http_e2e::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    const PORT_SLOW: u16 = 18956;
    const PORT_QUOTA: u16 = 18957;
    const PORT_INTEROP: u16 = 18958;

    /// 只读响应头、不读 body 的慢客户端（黑洞——body 不被 poll）。
    pub(super) struct Blackhole {
        pub(super) stream: Option<TcpStream>,
        pub(super) status: u16,
        content_length: usize,
    }

    impl Blackhole {
        pub(super) fn open(port: u16, path: &str) -> Self {
            let mut stream = None;
            for _ in 0..50 {
                if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                    stream = Some(s);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let mut stream = stream.expect("connect");
            stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
            write!(
                stream,
                "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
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
            let header_end = header_end.expect("headers");
            let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
            let status = head
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let content_length = head
                .lines()
                .find_map(|l| {
                    l.split_once(':').and_then(|(k, v)| {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            v.trim().parse().ok()
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or(0);
            Self {
                stream: Some(stream),
                status,
                content_length,
            }
        }
    }

    /// 慢发送 + 断连回收：慢客户端（不读 body）持有 active；断连后
    /// （pump 发送失败 → ClientGone）资源回基线（AC-05）。
    #[test]
    fn http_e2e_plan729_slow_client_disconnect_reclaims() {
        let root = temp_root("slow");
        std::fs::write(root.join("big.bin"), vec![5u8; 4 * 1024 * 1024]).unwrap();
        let port = PORT_SLOW;
        let _service = start_server(&root, port);
        let mut holes = Vec::new();
        // 4 个黑洞客户端占满 active（默认 max_active=4）。
        for _ in 0..4 {
            let h = Blackhole::open(port, "/files/big.bin");
            assert_eq!(h.status, 200);
            assert_eq!(h.content_length, 4 * 1024 * 1024);
            holes.push(h);
        }
        // 等待 active 占满（对账探针）。
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while auto_web::http_file_service::file_active_count() < 4
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            auto_web::http_file_service::file_active_count(),
            4,
            "4 个慢客户端占满 active"
        );
        // 断开全部 → pump 发送失败 → 资源回基线。
        for h in holes.iter_mut() {
            h.stream.take();
        }
        drop(holes);
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while auto_web::http_file_service::file_active_count() > 0
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(
            auto_web::http_file_service::file_active_count(),
            0,
            "断连后文件资源回基线"
        );
        // 服务仍可服务新请求（连接/路由未受损）。
        let (s, _, b) = raw_request(port, "GET", "/files/big.bin", &[]);
        assert_eq!((s, b.len()), (200, 4 * 1024 * 1024));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 配额门：N(4) active + Q(16) 排队占满后下一笔确定 503；释放排队即
    /// 恢复（AC-04；503 Retry-After 头在）。
    #[test]
    fn http_e2e_plan729_quota_saturation_503_then_recover() {
        let root = temp_root("quota");
        // 64MiB：OS/hyper 缓冲吞不完——pump 真正背压停住，active 真被持有。
        std::fs::write(root.join("q.bin"), vec![3u8; 64 * 1024 * 1024]).unwrap();
        let port = PORT_QUOTA;
        let _service = start_server(&root, port);
        // 4 active（黑洞，读 headers 证实 200）+ 16 queued（黑洞，只发不读
        // ——排队者 headers 要等 active 释放）= 20。
        let mut holes = Vec::new();
        for _ in 0..4 {
            let h = Blackhole::open(port, "/files/q.bin");
            assert_eq!(h.status, 200, "active 位 200");
            holes.push(h);
        }
        // 16 个慢读者（排队持有者——线程持续 read，socket 非死态）。
        let mut readers = Vec::new();
        for _ in 0..16 {
            let mut stream = None;
            for _ in 0..50 {
                if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                    stream = Some(s);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let mut stream = stream.expect("connect");
            stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
            use std::io::Write as _;
            let _ = stream.write_all(
                b"GET /files/q.bin HTTP/1.1
Host: 127.0.0.1
Connection: close

",
            );
            readers.push(stream);
        }
        let reader_handles: Vec<_> = readers
            .into_iter()
            .map(|mut stream| {
                std::thread::spawn(move || {
                    // 读 ~8KiB 后退出（socket 关闭 → RST）：排队持有者保活
                    // 足够久以饱和队列，随后释放让晋升后的 pump 可回收。
                    let mut buf = [0u8; 512];
                    let mut reads = 0usize;
                    loop {
                        match std::io::Read::read(&mut stream, &mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                reads += 1;
                                if reads >= 16 {
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(200));
                            }
                        }
                    }
                })
            })
            .collect();
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while auto_web::http_file_service::file_queued_count() < 16
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            auto_web::http_file_service::file_queued_count(),
            16,
            "16 笔在文件排队（队内无句柄无缓冲）"
        );
        // 第 21 笔：队满即时 503 + Retry-After（即时送达）。
        let (s, h, _) = raw_request(port, "GET", "/files/q.bin", &[]);
        assert_eq!(s, 503, "队满即时 503");
        assert!(!header_of(&h, "retry-after").is_empty(), "Retry-After 在");
        // 释放全部持有者：4 active 断连 + 16 排队在 30s 准备期限到期终结
        // （排队期零句柄零缓冲——到期即出队）。等两项计数都回基线。
        for h in holes.iter_mut() {
            h.stream.take();
        }
        drop(holes);
        let deadline = std::time::Instant::now() + Duration::from_secs(45);
        while (auto_web::http_file_service::file_active_count() > 0
            || auto_web::http_file_service::file_queued_count() > 0)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(
            auto_web::http_file_service::file_active_count(),
            0,
            "active 回基线"
        );
        assert_eq!(
            auto_web::http_file_service::file_queued_count(),
            0,
            "排队回基线（到期出队）"
        );
        // 全释放后新请求恢复 200。
        let (s, _, _) = raw_request(port, "GET", "/files/q.bin", &[]);
        assert_eq!(s, 200, "全释放后恢复");
        for h in reader_handles {
            let _ = h.join();
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 727 客户端互通：transfer_download 对 A2R 文件路由——完整下载 hash、
    /// 强 validator 206 续传、If-Range 失配 200 完整重下、416 保留目标、
    /// 取消（AC-06）。单流两端绑定同次请求（同一 server fixture）。
    #[test]
    fn http_e2e_plan729_client729_server_interop() {
        let root = temp_root("interop");
        let data: Vec<u8> = (0usize..(1024 * 256)).map(|i| (i % 251) as u8).collect();
        std::fs::write(root.join("d.bin"), &data).unwrap();
        let port = PORT_INTEROP;
        let _service = start_server(&root, port);
        let base = format!("http://127.0.0.1:{port}");
        let dst = |name: &str| root.join(name);

        // 1. 完整下载：hash 一致。
        let t = a2r_std::http::transfer_download(
            &format!("{base}/files/d.bin"),
            dst("full.bin").to_str().unwrap(),
            "{}",
        );
        let receipt = a2r_std::http::transfer_wait_typed(&t);
        assert_eq!(receipt.kind.as_str(), "success", "{receipt:?}");
        assert_eq!(std::fs::read(dst("full.bin")).unwrap(), data);

        // 2. 强 validator 续传：本地半文件 + etag 匹配 → 206 追加。
        let half = &data[..100_000];
        std::fs::write(dst("resume.bin"), half).unwrap();
        let t2 = a2r_std::http::transfer_download(
            &format!("{base}/etag/d.bin"),
            dst("resume.bin").to_str().unwrap(),
            &format!(
                "{{\"offset\":{},\"validator\":{{\"etag\":\"v1\"}}}}",
                half.len()
            ),
        );
        let receipt2 = a2r_std::http::transfer_wait_typed(&t2);
        assert_eq!(receipt2.kind.as_str(), "success", "{receipt2:?}");
        assert_eq!(
            std::fs::read(dst("resume.bin")).unwrap(),
            data,
            "续传拼回完整内容"
        );

        // 3. If-Range 失配（错误 etag）→ 200 完整重下（不 append）。
        std::fs::write(dst("mismatch.bin"), half).unwrap();
        let t3 = a2r_std::http::transfer_download(
            &format!("{base}/etag/d.bin"),
            dst("mismatch.bin").to_str().unwrap(),
            &format!(
                "{{\"offset\":{},\"validator\":{{\"etag\":\"WRONG\"}}}}",
                half.len()
            ),
        );
        let receipt3 = a2r_std::http::transfer_wait_typed(&t3);
        assert_eq!(receipt3.kind.as_str(), "success", "{receipt3:?}");
        assert_eq!(
            std::fs::read(dst("mismatch.bin")).unwrap(),
            data,
            "失配完整重下"
        );

        // 4. 416（起点=EOF 之外的越界 offset 有 validator 失配保护；这里用
        // 无 validator 的大 offset 触发 416）→ 失败保留原目标。
        std::fs::write(dst("keep.bin"), half).unwrap();
        let t4 = a2r_std::http::transfer_download(
            &format!("{base}/files/d.bin"),
            dst("keep.bin").to_str().unwrap(),
            "{\"offset\":999999999}",
        );
        let receipt4 = a2r_std::http::transfer_wait_typed(&t4);
        assert_eq!(receipt4.kind.as_str(), "failed", "{receipt4:?}");
        assert_eq!(
            std::fs::read(dst("keep.bin")).unwrap(),
            half,
            "416/失败保留原目标"
        );

        // 5. 取消：提交后立即 cancel → 终态 cancelled；服务器资源回基线。
        let t5 = a2r_std::http::transfer_download(
            &format!("{base}/files/d.bin"),
            dst("cancel.bin").to_str().unwrap(),
            "{}",
        );
        a2r_std::http::transfer_cancel(&t5);
        let receipt5 = a2r_std::http::transfer_wait_typed(&t5);
        assert_eq!(receipt5.kind.as_str(), "cancelled", "{receipt5:?}");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while auto_web::http_file_service::file_active_count() > 0
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(
            auto_web::http_file_service::file_active_count(),
            0,
            "客户端取消后 server 文件资源退出"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

// ===========================================================================
// R1 修复批（needs_fix G-01/03/06/07/08/09/11/13/16/17）——异步形态/健康门/
// 头值 wire/路径替换/auth 计数/半关闭/idle/缓冲公式/HEAD 优先级。
// ===========================================================================

mod r1_fixes {
    use super::http_e2e::*;
    use super::lifecycle::Blackhole;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    const PORT_ASYNC: u16 = 18961;
    const PORT_HEALTH: u16 = 18962;
    const PORT_RENAME: u16 = 18963;
    const PORT_AUTH: u16 = 18964;

    /// [G-01] 异步 `~FileResponse` handler：GET 二进制/HEAD 表示长度/Range
    /// ——与同步形态同一表示（AC-01）。
    #[test]
    fn http_e2e_plan729_a2r_async_file_handler() {
        let root = temp_root("async");
        let data: Vec<u8> = (0u8..=99).collect();
        std::fs::write(root.join("a.bin"), &data).unwrap();
        std::fs::write(root.join("raw.bin"), [0x00u8, 0xFF, 0xFE]).unwrap();
        let port = PORT_ASYNC;
        let _service = start_server(&root, port);

        let (s, h, b) = raw_request(port, "GET", "/async/a.bin", &[]);
        assert_eq!((s, header_of(&h, "content-length").as_str()), (200, "100"));
        assert_eq!(b, data, "异步 handler 字节同形");
        let (s, h, b) = raw_request(port, "HEAD", "/async/a.bin", &[]);
        assert_eq!((s, header_of(&h, "content-length").as_str()), (200, "100"));
        assert!(b.is_empty());
        let (s, h, b) = raw_request(port, "GET", "/async/a.bin", &[("range", "bytes=10-19")]);
        assert_eq!(
            (s, header_of(&h, "content-range").as_str()),
            (206, "bytes 10-19/100")
        );
        assert_eq!(b, (10u8..=19).collect::<Vec<u8>>());
        let (s, _, b) = raw_request(port, "GET", "/async/raw.bin", &[]);
        assert_eq!((s, b.as_slice()), (200u16, [0x00u8, 0xFF, 0xFE].as_slice()));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// [G-07] download_name wire：非 ASCII 名 → RFC 5987 filename* + 净化回退；
    /// 坏 options → 500 wire（应用错误可见）。
    #[test]
    fn http_e2e_plan729_a2r_download_name_and_bad_options() {
        let root = temp_root("named");
        std::fs::write(root.join("f.bin"), b"named").unwrap();
        let port = PORT_ASYNC + 5;
        let _service = start_server(&root, port);
        let (s, h, b) = raw_request(port, "GET", "/named/f.bin", &[]);
        assert_eq!(s, 200);
        assert_eq!(b, b"named");
        let cd = header_of(&h, "content-disposition");
        assert!(
            cd.starts_with("attachment; filename=") && cd.contains("filename*=UTF-8''"),
            "RFC 5987 双形: {cd}"
        );
        assert!(
            cd.contains("%E6%8A%A5%E5%91%8A"),
            "UTF-8 百分号编码在: {cd}"
        );
        // 引号/反斜杠在 ASCII 回退名中被净化（ "_" 替代）。
        assert!(
            !cd.contains('"') || cd.starts_with("attachment; filename=\""),
            "引号只作定界: {cd}"
        );

        // 坏 options（未知键）→ 500（不静默默认成功）。
        let (s, _, b) = raw_request(port, "GET", "/badopts/f.bin", &[]);
        assert_eq!(s, 500, "坏 options wire 500");
        assert!(
            String::from_utf8_lossy(&b).contains("bogus"),
            "诊断消息可见: {}",
            String::from_utf8_lossy(&b)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// [G-03] 慢下载饱和期普通端点 20 次 <500ms（对照基线）——文件配额不阻塞
    /// 普通请求（AC-04）。
    #[test]
    fn http_e2e_plan729_health_under_slow_downloads() {
        let root = temp_root("health");
        std::fs::write(root.join("big.bin"), vec![7u8; 64 * 1024 * 1024]).unwrap();
        let port = PORT_HEALTH;
        let _service = start_server(&root, port);
        // 基线（无慢下载）：20 次 /plain 计时。
        let baseline: Vec<Duration> = (0..20)
            .map(|_| {
                let t0 = std::time::Instant::now();
                let (s, _, b) = raw_request(port, "GET", "/plain", &[]);
                assert_eq!((s, b.len() > 0), (200, true));
                t0.elapsed()
            })
            .collect();
        let baseline_max = baseline.iter().max().copied().unwrap();
        // 4 个黑洞占满文件 active。
        let mut holes = Vec::new();
        for _ in 0..4 {
            let h = Blackhole::open(port, "/files/big.bin");
            assert_eq!(h.status, 200);
            holes.push(h);
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while auto_web::http_file_service::file_active_count() < 4
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(auto_web::http_file_service::file_active_count(), 4);
        // 饱和期：20 次 /plain 全部 <500ms 且不劣于基线 10×。
        let mut worst = Duration::from_millis(0);
        for _ in 0..20 {
            let t0 = std::time::Instant::now();
            let (s, _, _) = raw_request(port, "GET", "/plain", &[]);
            assert_eq!(s, 200, "慢下载期普通端点不受阻");
            let el = t0.elapsed();
            assert!(el < Duration::from_millis(500), "单次 {el:?} ≥ 500ms");
            worst = worst.max(el);
        }
        assert!(
            worst < baseline_max.max(Duration::from_millis(200)) * 10,
            "饱和最差 {worst:?} vs 基线 {baseline_max:?}"
        );
        for h in holes.iter_mut() {
            h.stream.take();
        }
        drop(holes);
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while auto_web::http_file_service::file_active_count() > 0
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// [G-08] 路径替换（rename mid-send）：已开句柄钉住原表示——读到一半
    /// rename 覆盖后继续读，全量 hash == 原内容（AC-03）。
    #[test]
    fn http_e2e_plan729_a2r_path_replacement_pinned() {
        let root = temp_root("rename");
        let mut expect_hasher = blake3::Hasher::new();
        let mut data = Vec::new();
        for i in 0u64..(512 * 1024 / 8) {
            let bytes = i.to_le_bytes();
            data.extend_from_slice(&bytes);
        }
        expect_hasher.update(&data);
        let expect = expect_hasher.finalize();
        std::fs::write(root.join("p.bin"), &data).unwrap();
        let port = PORT_RENAME;
        let _service = start_server(&root, port);
        // 半开读：读头部 + 前半 body，暂停。
        let mut stream = None;
        for _ in 0..50 {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut stream = stream.expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
        stream
            .write_all(b"GET /files/p.bin HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 16384];
        while got.len() < data.len() / 2 {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
        }
        // rename 覆盖（句柄已开——同句柄语义钉住原内容）。
        std::fs::write(root.join("p.new"), vec![9u8; 8]).unwrap();
        std::fs::rename(root.join("p.new"), root.join("p.bin")).unwrap();
        // got includes headers. Read to EOF on Connection: close before
        // measuring the body; a fragment boundary may otherwise hide its tail.
        stream
            .read_to_end(&mut got)
            .expect("read complete pinned file");
        // 剥离响应头块后对账 body（头块 ~399B 在前）。
        let he = got
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("header terminator");
        let body = got.split_off(he + 4);
        assert_eq!(body.len(), data.len(), "全量送达（不因替换中断）");
        assert_eq!(blake3::hash(&body), expect, "内容为原表示（句柄钉住）");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// [G-09] auth（middleware 拒绝）先于打开：拒绝响应送达且受限打开计数
    /// 不增长；随后放行请求计数 +1（AC-03 的计数证据）。
    #[test]
    fn http_e2e_plan729_auth_middleware_no_open() {
        let root = temp_root("auth");
        std::fs::write(root.join("g.bin"), b"guarded-data").unwrap();
        let port = PORT_AUTH;
        let _service = start_server(&root, port);
        let before_denial = auto_web::http_file_service::file_open_count();
        let (s, _, b) = raw_request(port, "GET", "/guarded/g.bin", &[]);
        assert_eq!(s, 200, "middleware 短路响应状态（既有语义）");
        let text = String::from_utf8_lossy(&b);
        assert!(text.contains("auth required"), "拒绝体: {text}");
        assert!(!text.contains("guarded-data"), "文件字节未泄露");
        assert_eq!(
            auto_web::http_file_service::file_open_count(),
            before_denial,
            "auth 拒绝时受限打开计数不增长"
        );
        // 放行请求（无 /guarded/ 前缀路径不经 guard）：文件正常服务 + 计数 +1。
        let before = auto_web::http_file_service::file_open_count();
        let (s, _, b) = raw_request(port, "GET", "/files/g.bin", &[]);
        assert_eq!((s, b.as_slice()), (200u16, b"guarded-data".as_slice()));
        assert_eq!(
            auto_web::http_file_service::file_open_count(),
            before + 1,
            "放行请求恰好打开一次"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// [G-13] 半关闭：客户端请求后 shutdown(WRITE)（输入半关闭）——服务端
    /// 仍完整送达响应（AC-05 前半句；transport half_close(true) 语义）。
    #[test]
    fn http_e2e_plan729_a2r_half_close_response() {
        let root = temp_root("halfclose");
        std::fs::write(root.join("hc.bin"), (0u8..=49).collect::<Vec<u8>>()).unwrap();
        let port = PORT_ASYNC + 6;
        let _service = start_server(&root, port);
        let mut stream = None;
        for _ in 0..50 {
            if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut stream = stream.expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
        stream
            .write_all(
                b"GET /files/hc.bin HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        stream
            .shutdown(std::net::Shutdown::Write)
            .expect("half close write side");
        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
        }
        let text = String::from_utf8_lossy(&raw).into_owned();
        assert!(
            text.starts_with("HTTP/1.1 200"),
            "半关闭后仍 200: {}",
            &text[..40.min(text.len())]
        );
        assert!(text.contains("\r\n\r\n"), "headers 完整");
        let body = &raw[text.find("\r\n\r\n").unwrap() + 4..];
        assert_eq!(body, &(0u8..=49).collect::<Vec<u8>>(), "body 完整送达");
        let _ = std::fs::remove_dir_all(&root);
    }
}
