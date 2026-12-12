//! PLAN-707: TCP → A2R client kernel SSE decoder → Axum body → TCP.
//! Each relay owns its kernel, so permit accounting is independent of other tests.
use a2r_std::http::client::{HttpClientStream, KernelInstance, StreamItem, StreamMode, StreamSpec};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
mod common;

fn open(kernel: &KernelInstance, port: u16) -> HttpClientStream {
    kernel.open_stream(StreamSpec {
        method: "GET".into(),
        url: format!("http://127.0.0.1:{port}/sse"),
        headers: vec![],
        body: None,
        mode: StreamMode::Sse,
    })
}
fn relay(kernel: Arc<KernelInstance>, port: u16) -> common::Server {
    let app = axum07::Router::new().route(
        "/api/relay",
        axum07::routing::get(move || async move {
            let body = futures::stream::unfold(open(&kernel, port), |mut input| async move {
                match input.next().await {
                    Some(StreamItem::Data(s)) => {
                        Some((axum07::response::sse::Event::default().json_data(s), input))
                    }
                    Some(StreamItem::Failed(error)) => panic!("{error}"),
                    _ => None,
                }
            });
            axum07::response::Sse::new(body)
        }),
    );
    common::start_server(app)
}

fn check_released(kernel: &KernelInstance, baseline: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while kernel.stream_active_available() != baseline {
        assert!(Instant::now() < deadline, "stream permit leak");
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// 上游 SSE 服务器：accept 一连接，回 headers + frames（间隔 gap_ms），
/// 之后**握住连接**不 EOF（由客户端断连/取消收尾）。返回关闭观测通道。
fn serve_upstream_sse(
    frames: Vec<String>,
    gap_ms: u64,
) -> (u16, std::sync::mpsc::Receiver<&'static str>) {
    serve_sse(true, frames, gap_ms)
}
fn serve_sse(
    hold: bool,
    frames: Vec<String>,
    gap_ms: u64,
) -> (u16, std::sync::mpsc::Receiver<&'static str>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind upstream");
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel::<&'static str>();
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            let _ = tx.send("accept-failed");
            return;
        };
        use std::io::{Read, Write};
        let _ = stream.set_nodelay(true);
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        );
        for f in &frames {
            if stream.write_all(f.as_bytes()).is_err() {
                let _ = tx.send("write-failed");
                return;
            }
            let _ = stream.flush();
            std::thread::sleep(std::time::Duration::from_millis(gap_ms));
        }
        if !hold {
            tx.send("complete").unwrap();
            return;
        }
        // 发完帧后握住：观察读端何时断（下游断连 → 上游被取消的信号）。
        stream
            .set_read_timeout(Some(std::time::Duration::from_millis(100)))
            .ok();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let mut probe = [0u8; 64];
            match stream.read(&mut probe) {
                Ok(0) => {
                    let _ = tx.send("eof");
                    return;
                }
                Err(ref e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    if std::time::Instant::now() > deadline {
                        let _ = tx.send("timeout");
                        return;
                    }
                }
                Err(_) => {
                    let _ = tx.send("reset");
                    return;
                }
                Ok(_) => {}
            }
        }
    });
    (port, rx)
}

/// SSE 下游客户端：GET 后逐帧读取（data 行），带总期限。返回 (帧, 事件间隔 ms, 终结形态)。
fn sse_client_read(
    port: u16,
    path: &str,
    max_wait_ms: u64,
) -> (Vec<String>, Vec<u128>, &'static str) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect server");
    stream
        .set_read_timeout(Some(std::time::Duration::from_millis(500)))
        .ok();
    use std::io::{BufRead, BufReader, Write};
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write req");
    let mut reader = BufReader::new(stream);
    // 跳过响应头。
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).expect("header read");
        if n == 0 || line == "\r\n" {
            break;
        }
    }
    let started = std::time::Instant::now();
    let mut frames = Vec::new();
    let mut at = Vec::new();
    let mut end = "timeout";
    let deadline = started + std::time::Duration::from_millis(max_wait_ms);
    loop {
        if std::time::Instant::now() > deadline {
            break;
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                end = "eof";
                break;
            }
            Ok(_) => {
                let t = line.trim_end();
                if let Some(data) = t.strip_prefix("data: ") {
                    frames.push(data.to_string());
                    at.push(started.elapsed().as_millis());
                } else if t == "data:" {
                    frames.push(String::new());
                    at.push(started.elapsed().as_millis());
                }
                if frames.len() >= 2 && started.elapsed().as_millis() > 800 {
                    // 两帧已收 + 800ms 无第三事件 → 视为稳态终结检查点。
                    end = "steady";
                    break;
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if frames.len() >= 2 {
                    end = "steady";
                    break;
                }
            }
            Err(_) => {
                end = "reset";
                break;
            }
        }
    }
    (frames, at, end)
}

/// AC-02/AC-05：本地 SSE 上游 → A2R client::StreamMode::Sse → Sse →
/// 真 TCP 下游；两帧分时到达、末尾仅终结一次；上游流经请求资源组登记。
#[test]
fn http_e2e_plan707_relay_frames_timed_single_termination() {
    let kernel = Arc::new(KernelInstance::new(Default::default(), Default::default()));
    let baseline = kernel.stream_active_available();

    // 上游：两帧间隔 250ms。
    let (up_port, _up_rx) = serve_upstream_sse(
        vec!["data: alpha\n\n".to_string(), "data: beta\n\n".to_string()],
        250,
    );

    let server = relay(kernel.clone(), up_port);
    let server_port = server.port;

    let (frames, at, end) = sse_client_read(server_port, "/api/relay", 8000);
    // SSE 帧载荷为 JSON 值形态——线上
    // 契约即如此（017-chat publisher 同形）。
    assert_eq!(
        frames,
        vec!["\"alpha\"".to_string(), "\"beta\"".to_string()],
        "帧序列"
    );
    assert!(
        at.len() == 2 && at[1] - at[0] >= 150,
        "两帧应分时到达（间隔 ≥150ms，实际 {:?}）",
        at
    );
    assert!(
        matches!(end, "eof" | "steady" | "reset"),
        "末尾终结形态异常: {end}"
    );

    check_released(&kernel, baseline);
}

/// AC-03：下游断连 → 上游连接在限定等待内被取消（请求资源组收口判据：
/// 上游读端观测到连接关闭，而非 timeout）。
#[test]
fn http_e2e_plan707_relay_downstream_disconnect_cancels_upstream() {
    let kernel = Arc::new(KernelInstance::new(Default::default(), Default::default()));
    let baseline = kernel.stream_active_available();

    // 上游发 1 帧后握住——下游收帧后立即断连，上游读端应观测到关闭。
    let (up_port, up_rx) = serve_upstream_sse(vec!["data: only\n\n".to_string()], 0);

    let server = relay(kernel.clone(), up_port);
    let server_port = server.port;

    // 下游：收 1 帧后 RST（SO_LINGER 0 硬断）。
    {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", server_port)).expect("connect");
        use std::io::{BufRead, BufReader, Write};
        let req = "GET /api/relay HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
        stream.write_all(req.as_bytes()).expect("write");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line).expect("hdr");
            if n == 0 || line == "\r\n" {
                break;
            }
        }
        // 读到首帧 data。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            line.clear();
            let n = reader.read_line(&mut line).expect("frame");
            assert!(n > 0, "首帧前不应 EOF");
            if line.trim_start().starts_with("data:") {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
        }
        // RST 断连。
        drop(reader);
        let _ = std::net::TcpStream::shutdown(&mut stream, std::net::Shutdown::Both);
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(stream);
    }

    // 上游读端应在限定等待内观测到连接关闭（eof/reset），而非 timeout。
    let observed = up_rx.recv_timeout(std::time::Duration::from_secs(8));
    assert!(
        matches!(observed, Ok("eof") | Ok("reset")),
        "下游断连后上游应被取消（观测到 {observed:?}；timeout=上游未断）"
    );

    check_released(&kernel, baseline);
}

/// AC-03：显式 close 路径（无 request scope）——open 后 close，资源出表、
/// 上游连接终结；两轮无增长（风暴收口的直接证据面）。
#[test]
fn http_e2e_plan707_stream_explicit_close_two_rounds_baseline() {
    let kernel = Arc::new(KernelInstance::new(Default::default(), Default::default()));
    let baseline = kernel.stream_active_available();

    for _ in 0..2 {
        let (port, rx) = serve_upstream_sse(vec!["data: ready\n\n".into()], 0);
        let mut stream = open(&kernel, port);
        let item = kernel.handle().block_on(async {
            tokio::time::timeout(Duration::from_secs(5), stream.next())
                .await
                .unwrap()
        });
        assert_eq!(item, Some(StreamItem::Data("ready".into())));
        assert_eq!(kernel.stream_active_available() + 1, baseline);
        stream.close();
        stream.close();
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(8)),
            Ok("eof" | "reset")
        ));
        check_released(&kernel, baseline);
    }
}
/// 起 SSE 上游：headers + 首事件立即发送，随后**握住**直到放行栅栏。
/// 返回 (port, open_tx, done_rx)——open_tx 发送后补发第二事件。
fn serve_gated_sse() -> (
    u16,
    std::sync::mpsc::Sender<()>,
    std::sync::mpsc::Receiver<()>,
) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let (open_tx, open_rx) = std::sync::mpsc::channel::<()>();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        use std::io::{Read, Write};
        let _ = stream.set_nodelay(true);
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        );
        let _ = stream.write_all(b"data: first\n\n");
        let _ = stream.flush();
        // gate：收到放行信号后补发第二事件（OS channel 阻塞读）。
        let _ = open_rx.recv();
        let _ = stream.write_all(b"data: second\n\n");
        let _ = stream.flush();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = done_tx.send(());
        std::thread::sleep(std::time::Duration::from_millis(100));
    });
    (port, open_tx, done_rx)
}

#[test]
fn plan707_wait_generator_park_drive_count_static() {
    use std::future::{poll_fn, Future};
    let kernel = KernelInstance::new(Default::default(), Default::default());
    let baseline = kernel.stream_active_available();
    let (port, gate, _done) = serve_gated_sse();
    let mut stream = open(&kernel, port);
    kernel.handle().block_on(async {
        use tokio::time::timeout;
        let limit = Duration::from_secs(5);
        assert_eq!(
            timeout(limit, stream.next()).await.unwrap(),
            Some(StreamItem::Data("first".into()))
        );
        {
            let pending = stream.next();
            tokio::pin!(pending);
            let polls = std::cell::Cell::new(0);
            let mut counted = poll_fn(|cx| {
                polls.set(polls.get() + 1);
                pending.as_mut().poll(cx)
            });
            for _ in 0..3 {
                assert!(timeout(Duration::from_millis(200), &mut counted)
                    .await
                    .is_err());
            }
            assert!(polls.get() < 30, "{} polls while gated", polls.get());
            gate.send(()).unwrap();
            assert_eq!(
                timeout(limit, counted).await.unwrap(),
                Some(StreamItem::Data("second".into()))
            );
        }
        assert_eq!(
            timeout(Duration::from_secs(3), stream.next())
                .await
                .unwrap(),
            Some(StreamItem::Eof)
        );
        assert_eq!(timeout(limit, stream.next()).await.unwrap(), None);
    });
    check_released(&kernel, baseline);
}

// PLAN-840: no VM task-id map in this host. Drive a nested pull on the
// same single-thread executor, require one value, one EOF and both joins.
#[tokio::test(flavor = "current_thread")]
async fn plan840_nested_generator_single_executor_completes() {
    let (port, closed) = serve_sse(false, vec!["data: nested\n\n".into()], 0);
    let outer = tokio::spawn(async move {
        let mut stream = a2r_std::http::client::open_stream(StreamSpec {
            method: "GET".into(),
            url: format!("http://127.0.0.1:{port}/sse"),
            headers: vec![],
            body: None,
            mode: StreamMode::Sse,
        });
        let child = tokio::spawn(async move {
            let item = stream.next().await;
            (item, stream)
        });
        let (item, mut stream) = child.await.unwrap();
        assert_eq!(item, Some(StreamItem::Data("nested".into())));
        assert_eq!(stream.next().await, Some(StreamItem::Eof));
        assert_eq!(stream.next().await, None);
    });
    tokio::time::timeout(Duration::from_secs(5), outer)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        closed.recv_timeout(Duration::from_secs(5)),
        Ok("complete")
    ));
}
