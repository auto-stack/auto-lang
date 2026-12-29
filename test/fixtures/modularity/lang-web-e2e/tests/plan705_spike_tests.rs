//! PLAN-705. The A2R HTTP kernel owns jobs, deadlines and cancellation.
//! Use isolated limits for each case. Connections are real loopback TCP.
use a2r_std::http::client::{ClientError, ClientLimits, HttpRequest, KernelInstance};
use axum07::{routing::get, Json, Router};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::time::timeout;
mod common;

fn kernel() -> Arc<KernelInstance> {
    Arc::new(KernelInstance::new(
        ClientLimits {
            workers: 2,
            max_active: 8,
            queue_capacity: 64,
            body_limit: 1024,
            total_timeout: Duration::from_secs(30),
        },
        Default::default(),
    ))
}
fn request(port: u16) -> HttpRequest {
    HttpRequest::new("GET", format!("http://127.0.0.1:{port}/"))
}
fn response(text: &str, ms: u64) -> (u16, std::thread::JoinHandle<()>) {
    one_shot_server(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        ),
        ms,
    )
}
fn reclaimed(k: &KernelInstance) {
    let end = Instant::now() + Duration::from_secs(5);
    while k.active_available() != 8 || k.queue_available() != 64 {
        assert!(Instant::now() < end, "active or queue slot leak");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[tokio::test]
async fn plan705_spike_notify_owner_loop_parks_resumes_without_polling() {
    let body = r#"{"ok":true,"spike":705}"#;
    let (port, server) = response(body, 400);
    let mut req = HttpRequest::new("POST", format!("http://127.0.0.1:{port}/"));
    req.body = Some(b"q=1".to_vec());
    let started = Instant::now();
    let job = a2r_std::http::client::execute(req);
    tokio::pin!(job);
    assert!(timeout(Duration::from_millis(100), &mut job).await.is_err());
    let result = timeout(Duration::from_secs(30), job)
        .await
        .unwrap()
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(result.body, body.as_bytes());
    server.join().unwrap();
}

#[tokio::test]
async fn plan705_builder_send_parks_in_segment_mode() {
    let body = r#"{"ok":true,"built":705}"#;
    let (port, server) = response(body, 400);
    let job = a2r_std::http::request("GET", &format!("http://127.0.0.1:{port}/")).send_async();
    tokio::pin!(job);
    assert!(timeout(Duration::from_millis(100), &mut job).await.is_err());
    let res = timeout(Duration::from_secs(5), job).await.unwrap();
    assert_eq!(res.body_bytes(), body.as_bytes());
    server.join().unwrap();
}

#[test]
fn plan705_client_queue_full_terminal_error_no_thread_fallback() {
    let k = KernelInstance::new(
        ClientLimits {
            workers: 2,
            max_active: 1,
            queue_capacity: 1,
            body_limit: 1024,
            total_timeout: Duration::from_secs(30),
        },
        Default::default(),
    );
    let (port, server) = response("ok", 300);
    k.handle().block_on(async {
        let first = k.execute(request(port));
        tokio::pin!(first);
        assert!(futures::poll!(&mut first).is_pending());
        assert_eq!(k.queue_available(), 0);
        assert_eq!(k.execute(request(port)).await, Err(ClientError::QueueFull));
        assert_eq!(first.await.unwrap().body, b"ok");
    });
    server.join().unwrap();
}

#[test]
fn plan705_client_body_budget_enforced() {
    let k = KernelInstance::new(
        ClientLimits {
            body_limit: 16,
            workers: 2,
            max_active: 8,
            queue_capacity: 64,
            total_timeout: Duration::from_secs(30),
        },
        Default::default(),
    );
    let (port, server) = response(&"x".repeat(200), 0);
    assert_eq!(
        k.execute_blocking(request(port)),
        Err(ClientError::BodyTooLarge { limit: 16 })
    );
    server.join().unwrap();
    reclaimed(&k);
}

#[test]
fn plan705_client_total_deadline_terminal_error() {
    let k = KernelInstance::new(
        ClientLimits {
            body_limit: 1024,
            workers: 2,
            max_active: 8,
            queue_capacity: 64,
            total_timeout: Duration::from_millis(200),
        },
        Default::default(),
    );
    let (port, server) = response("ok", 2000);
    let started = Instant::now();
    assert_eq!(k.execute_blocking(request(port)), Err(ClientError::Timeout));
    assert!(started.elapsed() < Duration::from_millis(1500));
    server.join().unwrap();
    reclaimed(&k);
}

#[test]
fn plan705_spike_cancel_and_late_completion_single_finalization() {
    use auto_web::http_server::*;
    let before = live_scope_count();
    let scope = create_scope(705, Instant::now() + Duration::from_secs(5), 1).unwrap();
    assert!(scope_usable(&scope));
    let k = kernel();
    let (port, server) = response("late", 400);
    k.handle().block_on(async {
        let job = k.execute(request(port));
        tokio::pin!(job);
        assert!(timeout(Duration::from_millis(100), &mut job).await.is_err());
        assert!(cancel_scope(&scope));
        assert!(!cancel_scope(&scope));
        assert!(!scope_usable(&scope));
    });
    server.join().unwrap();
    assert_eq!(live_scope_count(), before);
    reclaimed(&k);
    let (port, server) = response("first", 0);
    assert_eq!(k.execute_blocking(request(port)).unwrap().body, b"first");
    server.join().unwrap();
    reclaimed(&k);
}

fn proxy(k: Arc<KernelInstance>, up: u16) -> Router {
    Router::new().route(
        "/:path",
        get(
            move |axum07::extract::Path(path): axum07::extract::Path<String>| async move {
                let mut req = HttpRequest::new("POST", format!("http://127.0.0.1:{up}/{path}"));
                req.body = Some(b"q=1".to_vec());
                let res = k.execute(req).await.unwrap();
                assert_eq!(res.status, 200);
                Json(String::from_utf8(res.body).unwrap())
            },
        ),
    )
}
#[test]
fn plan705_e2e_upstream_gate_health_two_parked() {
    let k = kernel();
    let (tx, rx) = std::sync::mpsc::channel();
    let (release, gate) = tokio::sync::watch::channel(false);
    let upstream = common::start_server(Router::new().route(
        "/:id",
        axum07::routing::post(
            move |axum07::extract::Path(id): axum07::extract::Path<String>| async move {
                let mut lock = gate.clone();
                tx.send(id.clone()).unwrap();
                lock.wait_for(|open| *open).await.unwrap();
                format!("upstream-{id}")
            },
        ),
    ));
    let app = proxy(k.clone(), upstream.port).route("/health", get(|| async { Json("ok") }));
    let server = common::start_server(app);
    let port = server.port;
    let clients =
        ["1", "2"].map(|id| std::thread::spawn(move || http_get_raw(port, &format!("/{id}"))));
    let mut started = [
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
    ];
    started.sort();
    assert_eq!(started, ["1", "2"]);
    assert_eq!(k.active_available(), 6);
    let begin = Instant::now();
    assert_eq!(http_get_raw(port, "/health"), (200, "\"ok\"".into()));
    assert!(begin.elapsed() < Duration::from_secs(3));
    release.send(true).unwrap();
    for (i, c) in clients.into_iter().enumerate() {
        assert_eq!(c.join().unwrap(), (200, format!("\"upstream-{}\"", i + 1)));
    }
    reclaimed(&k);
}

#[tokio::test]
async fn plan705_engine_closure_segment_parks_and_resumes() {
    let body = r#"{"ok":true,"closure":705}"#;
    let (port, server) = response(body, 300);
    let uri = format!("http://127.0.0.1:{port}/");
    let closure = move || async move { a2r_std::http::get_async(&uri).await.body_bytes() };
    let pending = closure();
    tokio::pin!(pending);
    assert!(timeout(Duration::from_millis(100), &mut pending)
        .await
        .is_err());
    assert_eq!(
        timeout(Duration::from_secs(5), pending).await.unwrap(),
        body.as_bytes()
    );
    server.join().unwrap();
}

#[test]
fn plan705_gate_default_callgraph_no_busy_wait() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let web = here.join("../../../../../auto-web/crates/auto-web/src");
    let mut files = vec![
        web.join("http_server.rs"),
        web.join("http_transport.rs"),
        here.join("../../../../crates/auto-native-std/src/http/client.rs"),
    ];
    files.extend(
        std::fs::read_dir(web.join("http_server"))
            .unwrap()
            .map(|f| f.unwrap().path()),
    );
    for file in files
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == "rs"))
    {
        let src = std::fs::read_to_string(&file).unwrap();
        for needle in [
            ".call_fn_by_name(",
            ".call_fn_by_name_http(",
            ".call_closure(",
            "serve_blocking_stdnet(",
        ] {
            assert!(!src.contains(needle), "{file:?} still calls {needle}");
        }
    }
}
fn one_shot_server(response: String, delay_ms: u64) -> (u16, std::thread::JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buf = [0u8; 4096];
        let _ = std::io::Read::read(&mut stream, &mut buf);
        if delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
        let _ = std::io::Write::write_all(&mut stream, response.as_bytes());
    });
    (port, handle)
}
fn http_get_raw(port: u16, path: &str) -> (u16, String) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect");
    use std::io::{Read, Write};
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write");
    stream.flush().expect("flush");
    let mut resp = String::new();
    stream.read_to_string(&mut resp).ok();
    let status: u16 = resp
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = resp
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    (status, body)
}
#[cfg(windows)]
fn current_process_thread_count() -> usize {
    #[repr(C)]
    struct THREADENTRY32 {
        dw_size: u32,
        cnt_usage: u32,
        th32_thread_id: u32,
        th32_owner_process_id: u32,
        tp_base_pri: i32,
        tp_delta_pri: i32,
        dw_flags: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Thread32First(handle: isize, entry: *mut THREADENTRY32) -> i32;
        fn Thread32Next(handle: isize, entry: *mut THREADENTRY32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn GetCurrentProcessId() -> u32;
    }
    const TH32CS_SNAPTHREAD: u32 = 0x4;
    const INVALID_HANDLE_VALUE: isize = -1;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return 0;
        }
        let mut entry = THREADENTRY32 {
            dw_size: std::mem::size_of::<THREADENTRY32>() as u32,
            cnt_usage: 0,
            th32_thread_id: 0,
            th32_owner_process_id: 0,
            tp_base_pri: 0,
            tp_delta_pri: 0,
            dw_flags: 0,
        };
        let pid = GetCurrentProcessId();
        let mut count = 0usize;
        if Thread32First(snap, &mut entry) != 0 {
            loop {
                if entry.th32_owner_process_id == pid {
                    count += 1;
                }
                if Thread32Next(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        count
    }
}
#[cfg(windows)]
fn read_request_head_blocking(stream: &mut std::net::TcpStream) {
    use std::io::Read;
    let _ = stream.set_nonblocking(false);
    let mut buf = [0u8; 4096];
    let mut got = 0;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while got < buf.len() && std::time::Instant::now() < deadline {
        match stream.read(&mut buf[got..]) {
            Ok(0) => return,
            Ok(n) => {
                got += n;
                if buf[..got].windows(4).any(|w| w == b"\r\n\r\n") {
                    return;
                }
            }
            Err(_) => return,
        }
    }
}

#[cfg(windows)]
#[test]
fn plan705_client_thread_count_stable_under_load() {
    // PLAN-712 T-17：测试复活——旧形态 handler 烤的是预热上游（listener1）
    // 的端口，而 listener1 随预热线程 join 即 drop；负载相 8 个上游 POST
    // 全部打到死端口，旧吞错契约（传输失败 → 错误 body → 200 假绿）把
    // 这一切掩盖，up2 无指向空转——测试从未真正测过「并发慢上游下的线程
    // 稳定」。候选②让传输失败冒泡 500 后该空转现形。修复：预热与负载
    // 同源指向 up2（活上游 + 40ms 慢应答语义保留），up1 退役。
    let listener2 = std::net::TcpListener::bind("127.0.0.1:0").expect("bind upstream2");
    let upstream_port = listener2.local_addr().unwrap().port();
    // 连接数 ≤ 请求数（reqwest 池对并发 job 复用连接）——accept 循环以
    // 停机标志收口，不假设固定次数。
    let up2_done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let up2_flag = up2_done.clone();
    let up2 = std::thread::spawn(move || {
        let _ = listener2.set_nonblocking(true);
        while !up2_flag.load(std::sync::atomic::Ordering::SeqCst) {
            match listener2.accept() {
                Ok((mut stream, _)) => {
                    read_request_head_blocking(&mut stream);
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    let resp =
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = std::io::Write::write_all(&mut stream, resp.as_bytes());
                }
                Err(_) => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    });
    let k = kernel();
    let server = common::start_server(proxy(k.clone(), upstream_port));
    let server_port = server.port;
    // 预热（runtime/client 池建立后的稳态为基线）——与负载同上游。
    assert_eq!(http_get_raw(server_port, "/fast").0, 200);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let before = current_process_thread_count();
    assert!(before > 0, "线程枚举失败");
    let mut clients = Vec::new();

    for i in 0..8 {
        clients.push(std::thread::spawn(move || {
            let r = http_get_raw(server_port, &format!("/fast?i={i}"));

            r
        }));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    for c in clients {
        let (status, body) = c.join().expect("client");
        assert_eq!(status, 200, "上游活路径下必须 200，得到 {status} {body:?}");
    }

    std::thread::sleep(std::time::Duration::from_millis(500));
    up2_done.store(true, std::sync::atomic::Ordering::SeqCst);
    up2.join().expect("upstream2");

    std::thread::sleep(std::time::Duration::from_millis(300));
    let after = current_process_thread_count();
    // 允许 ±2 抖动（tokio 偶发辅助线程），禁止随负载线性增长。
    assert!(
        after <= before + 2,
        "线程数随负载增长：before={before} after={after}——每请求线程回归"
    );
}

async fn fetch_factor(up: u16, chain: bool, check: bool) -> Result<String, &'static str> {
    let fetch = |path| async move {
        let response =
            a2r_std::http::post_async(&format!("http://127.0.0.1:{up}/{path}"), "q=1").await;
        assert_eq!(response.status_code(), 200);
        String::from_utf8(response.body_bytes()).unwrap()
    };
    let a = fetch("first").await;
    let b = if chain {
        fetch("second").await
    } else {
        String::new()
    };
    if check {
        10usize.checked_div(a.len() % 2).ok_or("division by zero")?;
    }
    Ok(b)
}

async fn guarded(up: u16, chain: bool, check: bool) -> String {
    match fetch_factor(up, chain, check).await {
        Ok(v) => v,
        Err("division by zero") => "caught".into(),
        Err(e) => panic!("{e}"),
    }
}

#[tokio::test]
async fn plan705_engine_deep_frame_try_recovery() {
    let (port, server) = response("aaaa", 50);
    assert_eq!(guarded(port, false, true).await, "caught");
    server.join().unwrap();
}

#[test]
fn plan705_e2e_chained_await_and_error_recovery() {
    use axum07::routing::post;
    let upstream = common::start_server(
        Router::new()
            .route(
                "/first",
                post(|| async {
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    "aaaa"
                }),
            )
            .route(
                "/second",
                post(|| async {
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    "second-body"
                }),
            ),
    );
    let up = upstream.port;
    let server = common::start_server(
        Router::new()
            .route(
                "/api/chain-plain",
                get(move || async move { Json(guarded(up, true, false).await) }),
            )
            .route(
                "/api/chain",
                get(move || async move { Json(guarded(up, true, true).await) }),
            ),
    );
    assert_eq!(
        http_get_raw(server.port, "/api/chain-plain"),
        (200, "\"second-body\"".into())
    );
    assert_eq!(
        http_get_raw(server.port, "/api/chain"),
        (200, "\"caught\"".into())
    );
}

#[test]
fn plan705_e2e_middleware_park_then_chain() {
    let (port, up) = response("ok", 300);
    let mw = axum07::middleware::from_fn(
        move |req: axum07::extract::Request, next: axum07::middleware::Next| async move {
            let resp = a2r_std::http::client::execute(request(port)).await.unwrap();
            assert_eq!(resp.body, b"ok");
            next.run(req).await
        },
    );
    let app = Router::new()
        .route("/api/after-mw", get(|| async { Json("reached") }))
        .layer(mw);
    let server = common::start_server(app);
    let started = Instant::now();
    assert_eq!(
        http_get_raw(server.port, "/api/after-mw"),
        (200, "\"reached\"".into())
    );
    assert!(started.elapsed() >= Duration::from_millis(200));
    up.join().unwrap();
}
