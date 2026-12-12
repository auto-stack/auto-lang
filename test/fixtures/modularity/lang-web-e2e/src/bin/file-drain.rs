//! Real generated service loop and file adapter used by the PLAN-890 drain oracle.
include!(concat!(env!("OUT_DIR"), "/service.rs"));

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let cfg = auto_web::http_service_config::resolve_service_config(
        &serde_json::json!({"profile": "development", "listen": {"port": port},
            "limits": {"drain_timeout_ms": 5000}})
        .to_string(),
        None,
    )
    .unwrap();
    let dir = std::env::current_dir()
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    let app = axum::Router::new().route(
        "/drain-file",
        axum::routing::get(
            move |method: axum::http::Method, headers: axum::http::HeaderMap| async move {
                let descriptor = a2r_std::http::file_response(&dir, "drain.bin", "{}");
                __file_reply(descriptor, &method, &headers).await
            },
        ),
    );
    serve(listener, app, std::sync::Arc::new(cfg)).await;
}
