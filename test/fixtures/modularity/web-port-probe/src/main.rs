//! External SDK consumer. The controller owns stdin and only this listener.
use auto_host_runtime::{
    host_runtime::http_service_launch::{with_http_service_launch_async, HttpServiceLaunch},
    http_service_config as configuration,
};
#[cfg(not(feature = "external-runtime"))]
use auto_web as web;
use std::{io::BufRead, path::PathBuf, sync::Arc};
#[cfg(feature = "external-runtime")]
use web_runtime_boundary_probe as web;

#[cfg(feature = "compile-fail-owner-send")]
fn reject_moving_owner_to_network_thread(engine: web::av_service::AvServiceEngine) {
    fn requires_send<T: Send>(_: T) {}
    requires_send(engine);
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("source path required")?);
    let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let installed = args.any(|a| a == "--install-adapter");
    if !installed {
        if let Ok(service) = web::av_service::AvServiceEngine::new(
            &source,
            path.parent().ok_or("no scratch parent")?,
        ) {
            if !service.routes().is_empty() {
                return Err("HTTP service host adapter is not installed".into());
            }
        }
        let program =
            ace_av::console_host::compile(&source, "d_main").map_err(|e| format!("{e:?}"))?;
        let mut host = ace_av::console_host::ConsoleCapture::default();
        let (out, _) = program
            .run(
                &["console.stdout".to_owned()],
                &Default::default(),
                &ace_av_core::av::CancelFlag::new(false),
                &mut host,
            )
            .map_err(|e| format!("{e:?}"))?;
        if !matches!(out, ace_av_core::contract::ExecOutcome::Success { .. }) {
            return Err(format!("{out:?}"));
        }
        let value = String::from_utf8(host.stdout).map_err(|e| e.to_string())?;
        println!("value={:?}", value.trim_end());
        return Ok(());
    }
    let engine =
        web::av_service::AvServiceEngine::new(&source, path.parent().ok_or("no scratch parent")?)?;
    eprintln!("explicit probe adapter: {} route(s)", engine.routes().len());
    let receipt = engine.receipt();
    let mut launch = None;
    let audit = std::env::var_os("PLAN890_AUDIT_ACTIVE_CONFIG");
    if let Some(ref path) = audit {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let cfg = Arc::new(
            configuration::resolve_service_config(&text, None).map_err(|e| e.to_string())?,
        );
        eprintln!(
            "probe expected config_hash={:016x}",
            cfg.effective_config_hash()
        );
        if std::env::var("PLAN890_EXPLICIT_LAUNCH").as_deref() == Ok("1") {
            launch = Some(HttpServiceLaunch::new(cfg));
        } else {
            configuration::set_active_service_config(cfg)
        }
    }
    let address = format!(
        "127.0.0.1:{}",
        std::env::var("AUTO_HTTP_PORT").map_err(|e| e.to_string())?
    );
    let stopped = std::env::var("PLAN890_PRESTOPPED").as_deref() == Ok("1");
    let (stop, rx) = tokio::sync::watch::channel(stopped);
    let control = stop.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if matches!(line.as_deref(), Ok("shutdown")) {
                eprintln!("probe shutdown delivered={}", control.send(true).is_ok());
                break;
            }
        }
    });
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    #[cfg(feature = "external-runtime")]
    let service = web::serve_owned(engine, address, stop, rx);
    #[cfg(not(feature = "external-runtime"))]
    let service = async move {
        let cfg = web::http_transport::TransportConfig::from_env();
        web::http_server::serve_av(engine, &address, cfg, rx).await
    };
    tokio::task::LocalSet::new()
        .block_on(&executor, with_http_service_launch_async(launch, service))
        .map_err(|e| e.to_string())?;
    if audit.is_some() {
        eprintln!(
            "probe audit active_config_unconsumed={}",
            configuration::take_active_service_config().is_some()
        );
    }
    #[cfg(feature = "external-runtime")]
    {
        let tails = web::http_transport::live_network_tails();
        eprintln!("probe terminal network_tails={tails}");
        assert_eq!(tails, 0);
    }
    let scopes = web::http_server::live_scope_count();
    eprintln!(
        "probe terminal scopes={scopes} av={} legacy={}",
        receipt.av_dispatches(),
        receipt.legacy_dispatches()
    );
    assert_eq!(scopes, 0);
    assert_eq!(receipt.legacy_dispatches(), 0);
    if !stopped {
        assert!(receipt.av_dispatches() > 0);
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("SDK execution failed: {error}");
        std::process::exit(1);
    }
}
