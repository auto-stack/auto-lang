//! Two independent compiled AV programs on the same local owner thread.
use auto_host_runtime::{
    host_runtime::http_service_launch::{
        current_http_service_launch, with_http_service_launch_async, HttpServiceLaunch,
    },
    http_service_config::resolve_service_config,
};
#[cfg(not(feature = "external-runtime"))]
use auto_web as web;
use std::{io::BufRead, path::Path, sync::Arc, time::Duration};
use tokio::{sync::watch, task::JoinHandle};
#[cfg(feature = "external-runtime")]
use web_runtime_boundary_probe as web;

fn flag(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

struct Service {
    stop: watch::Sender<bool>,
    task: JoinHandle<auto_host_runtime::AutoResult<()>>,
    receipt: Arc<web::av_service::AvServiceReceipt>,
}

impl Service {
    async fn drain(self) {
        let _ = self.stop.send(true);
        self.task.await.unwrap().unwrap();
        assert_eq!(self.receipt.legacy_dispatches(), 0);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let gap = flag("PLAN890_METADATA_GAP");
    let ordinary = flag("PLAN890_ORDINARY_FIRST");
    let configs = [0, 1].map(|index| {
        args.get(4 + index).map(|path| {
            let cfg = Arc::new(
                resolve_service_config(&std::fs::read_to_string(path).unwrap(), None).unwrap(),
            );
            eprintln!(
                "launch config index={} expected_hash={:016x}",
                index,
                cfg.effective_config_hash()
            );
            cfg
        })
    });
    let mut launches = configs.map(|cfg| cfg.map(HttpServiceLaunch::new));
    if flag("PLAN890_SWAP_LAUNCH_NEGATIVE") {
        launches.swap(0, 1);
    }
    let (commands, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let controller = std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            let shutdown = line == "shutdown";
            if commands.send(line).is_err() || shutdown {
                break;
            }
        }
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, async {
        let mut services = Vec::new();
        let mut ordinary_task = None;
        let (activated, mut order) = tokio::sync::mpsc::unbounded_channel();
        for (index, launch) in launches.into_iter().enumerate() {
            if index == 1 && !gap {
                assert_eq!(receiver.recv().await.as_deref(), Some("second"));
            }
            let source = std::fs::read_to_string(&args[index]).unwrap();
            if index == 0 && ordinary {
                let program = ace_av::console_host::compile(&source, "d_main").unwrap();
                ordinary_task = Some(tokio::task::spawn_local(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    assert!(current_http_service_launch().is_none());
                    let mut host = ace_av::console_host::ConsoleCapture::default();
                    let (out, _) = program
                        .run(
                            &["console.stdout".to_owned()],
                            &Default::default(),
                            &ace_av_core::av::CancelFlag::new(false),
                            &mut host,
                        )
                        .unwrap();
                    assert!(matches!(
                        out,
                        ace_av_core::contract::ExecOutcome::Success { .. }
                    ));
                    println!(
                        "gap first result={}",
                        String::from_utf8(host.stdout).unwrap().trim_end()
                    );
                }));
                continue;
            }
            let scratch = Path::new(&args[index]).with_extension("owner");
            let engine = web::av_service::AvServiceEngine::new(&source, &scratch).unwrap();
            let receipt = engine.receipt();
            let address = format!("127.0.0.1:{}", args[2 + index]);
            let (stop, rx) = watch::channel(false);
            let sender = stop.clone();
            let label = ["first", "second"][index];
            let notify = activated.clone();
            let task =
                tokio::task::spawn_local(with_http_service_launch_async(launch, async move {
                    if gap && index == 0 {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                    }
                    eprintln!("isolation host={label} activated");
                    notify.send(index).unwrap();
                    #[cfg(feature = "external-runtime")]
                    {
                        eprintln!("isolation runtime=external");
                        web::serve_owned(engine, address, sender, rx).await
                    }
                    #[cfg(not(feature = "external-runtime"))]
                    {
                        let _keep = sender;
                        assert!(current_http_service_launch().is_none());
                        web::http_server::serve_av(
                            engine,
                            &address,
                            web::http_transport::TransportConfig::from_env(),
                            rx,
                        )
                        .await
                    }
                }));
            services.push((
                index,
                Service {
                    stop,
                    task,
                    receipt,
                },
            ));
            // Poll the first invocation before constructing the second owner.
            tokio::task::yield_now().await;
            assert!(current_http_service_launch().is_none());
        }
        drop(activated);
        let first_index = order.recv().await.unwrap();
        if gap {
            assert_eq!(first_index, 1);
        }
        if let Some(handle) = ordinary_task {
            handle.await.unwrap();
        }
        let mut command = receiver.recv().await.unwrap();
        if command == "stop-first" {
            let pos = services
                .iter()
                .position(|(id, _)| *id == first_index)
                .unwrap();
            services.remove(pos).1.drain().await;
            println!("first owner drained independently");
            command = receiver.recv().await.unwrap();
        }
        assert_eq!(command, "shutdown");
        for (_, service) in services {
            service.drain().await;
        }
        assert_eq!(web::http_server::live_scope_count(), 0);
        assert_eq!(web::http_file_service::file_active_count(), 0);
        assert_eq!(web::http_file_service::file_queued_count(), 0);
        assert_eq!(web::http_upload_service::upload_session_count(), 0);
        assert_eq!(web::http_upload_service::upload_staged_count(), 0);
        #[cfg(feature = "external-runtime")]
        assert_eq!(web::http_transport::live_network_tails(), 0);
        println!("two owners drained");
    });
    controller.join().unwrap();
}
