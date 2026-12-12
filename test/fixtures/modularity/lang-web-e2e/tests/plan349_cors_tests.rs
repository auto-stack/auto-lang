//! PLAN-349: exercise preflight and ordinary requests on a live AV listener.
mod plan349_cors_tests {
    use std::{net::TcpListener, sync::Mutex, time::Duration};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use web_runtime_boundary_probe as web;

    // The boundary consumer records each service launch in a single queue.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn wire(methods: &[&str]) -> Vec<String> {
        let _guard = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let engine = web::av_text_service::AvTextServiceEngine::new(
                include_str!("../../../../../../auto-web/crates/auto-web/tests/fixtures/ace-p983/av-text-service.at"),
                "d_main",
                vec![web::http_server::HttpRoute{method:"GET".into(),path:"/text".into(),fn_name:"main".into()}]
            ).unwrap();
            let receipt = engine.receipt();
            let cfg = web::http_service_config::resolve_service_config(
                r#"{"profile":"development","listen":{"addr":"127.0.0.1","port":0}}"#,None
            ).unwrap();
            let (stop,shutdown)=tokio::sync::watch::channel(false);
            let prior=web::observations().len();
            let server = web::serve_service_owned(engine, "127.0.0.1:0".into(), std::sync::Arc::new(cfg),stop.clone(),shutdown);
            let client=async {
                let observation=loop {
                    if let Some(item)=web::observations().get(prior).cloned(){break item;}
                    tokio::time::sleep(Duration::from_millis(5)).await;
                };
                let address=loop {
                    if let Some(identity)=observation.service_identity() {
                        break identity["bound"].as_str().unwrap().to_string();
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                };
                let mut replies=Vec::new();
                for method in methods {
                    let mut stream=tokio::net::TcpStream::connect(&address).await.unwrap();
                    let preflight=if *method=="OPTIONS" {
                        "Access-Control-Request-Method: GET\r\nAccess-Control-Request-Headers: Content-Type\r\n"
                    }else{""};
                    stream.write_all(format!("{method} /text?%E4%B8%AD%E6%96%87 HTTP/1.1\r\nHost: localhost\r\nOrigin: https://app.test\r\n{preflight}Connection: close\r\n\r\n").as_bytes()).await.unwrap();
                    let mut reply=String::new();
                    stream.read_to_string(&mut reply).await.unwrap();
                    replies.push(reply.to_ascii_lowercase());
                }
                stop.send(true).unwrap();
                (address,observation,replies)
            };
            let (result,(address,observation,replies))=tokio::time::timeout(Duration::from_secs(15),async{
                tokio::join!(server,client)
            }).await.expect("AV CORS service deadline");
            result.unwrap();
            assert_eq!(receipt.av_dispatches(),methods.iter().filter(|&&m|m=="GET").count() as u64);
            assert_eq!(receipt.legacy_dispatches(),0);
            assert_eq!(observation.log_threads_active(),0);
            let _rebound=TcpListener::bind(address).unwrap();
            replies
        })
    }

    #[test]
    fn test_cors_preflight_shape() {
        let resp = &wire(&["OPTIONS"])[0];
        assert!(resp.starts_with("http/1.1 204 no content\r\n"), "{resp}");
        assert!(
            resp.contains("\r\naccess-control-allow-origin: *\r\n"),
            "{resp}"
        );
        assert!(
            resp.lines()
                .any(|l| l.starts_with("access-control-allow-methods:") && l.contains("options")),
            "{resp}"
        );
    }

    #[test]
    fn test_cors_preflight_skips_non_options() {
        let methods = ["GET", "POST", "PUT", "DELETE", "PATCH"];
        for (method, reply) in methods.iter().zip(wire(&methods)) {
            let status = if *method == "GET" { 200 } else { 404 };
            assert!(
                reply.starts_with(&format!("http/1.1 {status} ")),
                "{method}: {reply}"
            );
        }
    }

    #[test]
    fn test_cors_headers_content() {
        let resp = &wire(&["OPTIONS"])[0];
        for header in ["origin", "methods", "headers"] {
            assert!(
                resp.contains(&format!("\r\naccess-control-allow-{header}: ")),
                "{resp}"
            );
        }
        assert!(
            resp.contains("access-control-allow-origin: *\r\n"),
            "{resp}"
        );
    }

    #[test]
    fn test_cors_header_on_real_get() {
        let resp = &wire(&["GET"])[0];
        assert!(resp.starts_with("http/1.1 200 "), "{resp}");
        assert!(
            resp.contains("\r\naccess-control-allow-origin: *\r\n"),
            "{resp}"
        );
        assert!(resp.ends_with("\r\n\r\n3"), "{resp}");
    }
}
