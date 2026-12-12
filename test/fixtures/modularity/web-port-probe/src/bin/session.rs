//! Failure followed by a configured service and actual future cancellation.
#[cfg(feature = "external-runtime")]
fn main() {
    use auto_host_runtime::host_runtime::http_service_launch::*;
    use std::{io::BufRead, path::Path, sync::Arc};
    use web_runtime_boundary_probe as web;
    let args: Vec<_> = std::env::args().skip(1).collect();
    let sources = [
        std::fs::read_to_string(&args[0]).unwrap(),
        std::fs::read_to_string(&args[1]).unwrap(),
    ];
    let configs: Vec<_> = args[2..4]
        .iter()
        .map(|path| {
            Arc::new(
                auto_host_runtime::http_service_config::resolve_service_config(
                    &std::fs::read_to_string(path).unwrap(),
                    None,
                )
                .unwrap(),
            )
        })
        .collect();
    let engine = |i: usize| {
        let root = Path::new(&args[i]).with_extension("scratch");
        std::fs::create_dir(&root).unwrap();
        web::av_service::AvServiceEngine::new(&sources[i], &root).unwrap()
    };
    let (commands, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let controller = std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            let final_command = line == "cancel" || line == "shutdown";
            if commands.send(line).is_err() || final_command {
                break;
            }
        }
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, async {
        let (stop_a, rx_a) = tokio::sync::watch::channel(false);
        let first_engine = engine(0);
        let first_receipt = first_engine.receipt();
        let failure = with_http_service_launch_async(
            Some(HttpServiceLaunch::new(configs[0].clone())),
            web::serve_owned(first_engine, "127.0.0.1:0".into(), stop_a, rx_a),
        )
        .await
        .unwrap_err();
        assert!(failure.to_string().contains("bind failed"));
        let first = web_runtime_boundary_probe::observations().remove(0);
        assert_eq!(first.log_threads_active(), 0);
        assert!(
            first.service_identity().is_none(),
            "failed instance must never be ready"
        );
        assert_eq!(first_receipt.av_dispatches(), 0);
        assert!(current_http_service_launch().is_none());
        let (stop, rx) = tokio::sync::watch::channel(false);
        let second_engine = engine(1);
        let receipt = second_engine.receipt();
        let service = with_http_service_launch_async(
            Some(HttpServiceLaunch::new(configs[1].clone())),
            web::serve_owned(second_engine, "127.0.0.1:0".into(), stop.clone(), rx),
        );
        // AV dispatch is synchronous. Park its owner while the real transport
        // admits a request, then cancel with a live queued scope.
        let (park, parked) = tokio::sync::oneshot::channel();
        let (ack, ready) = tokio::sync::oneshot::channel();
        let task = tokio::task::spawn_local(async move {
            tokio::pin!(service);
            tokio::select! {
                result = &mut service => result,
                Ok(()) = parked => {
                    ack.send(()).unwrap();
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    service.await
                }
            }
        });
        assert!(current_http_service_launch().is_none());
        println!("failed A propagated; B launched independently");
        let mut command = receiver.recv().await.unwrap();
        if command == "park" {
            park.send(()).unwrap();
            ready.await.unwrap();
            assert_eq!(web::http_server::live_scope_count(), 0);
            println!("owner parked");
            command = receiver.recv().await.unwrap();
            assert_eq!(command, "cancel");
        }

        if command == "cancel" {
            assert!(
                web_runtime_boundary_probe::http_server::live_scope_count() > 0,
                "cancel must reach a real in-flight request"
            );
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
        } else {
            assert_eq!(command, "shutdown");
            stop.send(true).unwrap();
            task.await.unwrap().unwrap();
        }
        let session = web_runtime_boundary_probe::sessions()[1].clone();
        tokio::time::timeout(std::time::Duration::from_secs(5), session.wait_cleanup())
            .await
            .unwrap()
            .unwrap();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let observations = web_runtime_boundary_probe::observations();
            let second = &observations[1];
            if second.service_state() == auto_web::http_service_observability::ServiceState::Stopped
                && second.log_threads_active() == 0
                && web_runtime_boundary_probe::http_transport::live_network_tails() == 0
            {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "actual session join did not finish"
            );
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert_eq!(
            web_runtime_boundary_probe::http_server::live_scope_count(),
            0
        );
        assert!(receipt.av_dispatches() >= 2);
        assert_eq!(receipt.legacy_dispatches(), 0);
        assert_eq!(web::http_file_service::file_active_count(), 0);
        assert_eq!(web::http_file_service::file_queued_count(), 0);
        assert_eq!(web::http_upload_service::upload_session_count(), 0);
        assert_eq!(web::http_upload_service::upload_staged_count(), 0);
        for observation in web::observations() {
            assert_eq!(observation.counters().snapshot()["connections_active"], 0);
        }
        println!("session actual network/log joins and resource registries clean");
    });
    // Closing the parent's stdin lets the controller finish; it owns no AV service.
    controller.join().unwrap();
}

#[cfg(not(feature = "external-runtime"))]
fn main() {
    panic!("session probe requires external-runtime");
}
