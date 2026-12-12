//! Drive the externally compiled server, including its network-thread teardown.
#![cfg(feature = "boundary")]
use std::{net::TcpListener, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use web_runtime_boundary_probe as external;

fn service() -> external::av_text_service::AvTextServiceEngine {
    external::av_text_service::AvTextServiceEngine::new(
        include_str!(
            "../../../../../../auto-web/crates/auto-web/tests/fixtures/ace-p983/av-text-service.at"
        ),
        "d_main",
        vec![external::http_server::HttpRoute {
            method: "GET".into(),
            path: "/text".into(),
            fn_name: "main".into(),
        }],
    )
    .expect("AV text entry")
}

#[tokio::test(flavor = "current_thread")]
async fn externally_owned_av_preserves_requests_and_joins_transport() {
    let engine = service();
    let receipt = engine.receipt();
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    external::http_server::reset_serve_state();
    let client = async {
        let address = loop {
            if let Some(addr) = external::http_server::bound_addr_snapshot() {
                break addr;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        for (query, expected) in [("%E4%B8%AD%E6%96%87", "3"), ("%E6%97%A5%E6%96%87", "4")] {
            let mut stream = tokio::net::TcpStream::connect(&address).await.unwrap();
            stream.write_all(format!("GET /text?{query} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            let (head, body) = response.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 200 "), "{response}");
            assert_eq!(body, expected);
        }
        stop.send(true).unwrap();
        address
    };
    let server = external::serve_owned(engine, "127.0.0.1:0".to_owned(), stop.clone(), shutdown);
    let (result, address) = tokio::time::timeout(Duration::from_secs(15), async {
        tokio::join!(server, client)
    })
    .await
    .expect("service deadline");
    result.expect("graceful shutdown");
    assert_eq!(receipt.compile_count(), 1);
    assert_eq!(receipt.av_dispatches(), 2);
    assert_eq!(receipt.legacy_dispatches(), 0);
    assert_eq!(external::http_server::live_scope_count(), 0);
    assert_eq!(external::http_transport::live_network_tails(), 0);
    let _rebound = TcpListener::bind(address).expect("listener released");
}

#[tokio::test(flavor = "current_thread")]
async fn failed_bind_joins_and_preserves_the_existing_listener() {
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = occupied.local_addr().unwrap();
    external::http_server::reset_serve_state();
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    let engine = service();
    let receipt = engine.receipt();
    let error = tokio::time::timeout(
        Duration::from_secs(10),
        external::serve_owned(engine, address.to_string(), stop, shutdown),
    )
    .await
    .expect("owner hung after bind failure")
    .expect_err("occupied bind succeeded");
    assert!(error.to_string().contains("bind failed"), "{error}");
    assert_eq!(receipt.av_dispatches(), 0);
    assert!(external::http_server::serve_fatal_snapshot()
        .unwrap()
        .contains("bind failed"));
    assert_eq!(external::http_server::live_scope_count(), 0);
    assert_eq!(external::http_transport::live_network_tails(), 0);
    assert!(TcpListener::bind(address).is_err());
    drop(occupied);
    let _rebound = TcpListener::bind(address).unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn wrong_launch_settings_are_rejected_before_starting_transport() {
    use auto_host_runtime::host_runtime::http_service_launch::{
        with_http_service_launch_async, HttpServiceLaunch,
    };
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    let bad = HttpServiceLaunch::new(std::sync::Arc::new("not a service configuration"));
    let future = external::serve_owned(service(), "127.0.0.1:0".into(), stop, shutdown);
    let result = tokio::time::timeout(
        Duration::from_secs(3),
        with_http_service_launch_async(Some(bad), future),
    )
    .await
    .unwrap();
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("unsupported HTTP launch settings type"));
    assert_eq!(external::http_transport::live_network_tails(), 0);
}
