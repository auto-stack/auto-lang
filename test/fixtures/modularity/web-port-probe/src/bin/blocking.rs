//! Synchronous SDK caller driving the checked AV service on its owner thread.
use auto_web::web_host_port::{WebHostedService, WebListenKind, WebListenRequest, WebRouteDecl};
use std::{io::BufRead, path::Path};
use tokio::sync::watch;

fn listen(engine: auto_web::av_service::AvServiceEngine, address: &str) -> Result<(), String> {
    let routes = engine.routes().to_vec();
    let declarations: Vec<_> = routes
        .iter()
        .map(|r| WebRouteDecl::new(&r.method, &r.path, &r.fn_name))
        .collect();
    WebHostedService::admit(
        &declarations,
        &WebListenRequest::new(address, WebListenKind::ServerHandle),
    )
    .map_err(|e| e.message())?;
    let owner = std::thread::current().id();
    let receipt = engine.receipt();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let (stop, shutdown) = watch::channel(false);
    let controller = std::thread::spawn(move || {
        let line = std::io::stdin().lock().lines().next();
        let requested = matches!(line,Some(Ok(ref s)) if s=="shutdown");
        stop.send(true).is_ok() && requested
    });
    let metadata = std::sync::Arc::new(auto_web::http_server::HttpProgramMetadata {
        routes,
        ..Default::default()
    });
    let before = auto_web::http_server::live_scope_count();
    let result = tokio::task::LocalSet::new().block_on(
        &runtime,
        auto_web::http_server::with_owner_metadata(metadata, async {
            auto_web::http_server::serve_av(
                engine,
                address,
                auto_web::http_transport::TransportConfig::from_env(),
                shutdown,
            )
            .await
        }),
    );
    result.map_err(|e| e.to_string())?;
    assert!(controller.join().expect("shutdown controller"));
    assert_eq!(owner, std::thread::current().id());
    assert_eq!(before, auto_web::http_server::live_scope_count());
    assert_eq!(receipt.legacy_dispatches(), 0);
    let _released = std::net::TcpListener::bind(address).map_err(|e| e.to_string())?;
    eprintln!("blocking shutdown wake=true controller_joined=true owner_thread_preserved=true scopes_delta=0 av={}",receipt.av_dispatches());
    Ok(())
}

type Listener = fn(auto_web::av_service::AvServiceEngine, &str) -> Result<(), String>;
struct Host {
    blocking: Option<Listener>,
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let path = Path::new(args.first().ok_or("missing service source")?);
    let address = args.get(1).ok_or("missing address")?;
    let has = |flag: &str| args[2..].iter().any(|a| a == flag);
    if has("--legacy") || has("--swap-legacy-grade") {
        return Err("ace.web/vm-retired: LegacyStdnet is retired".into());
    }
    let host = if has("--async-only") {
        Some(Host { blocking: None })
    } else if has("--install-adapter") {
        Some(Host {
            blocking: Some(listen),
        })
    } else {
        None
    };
    let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let engine = auto_web::av_service::AvServiceEngine::new(
        &source,
        path.parent().ok_or("missing parent")?,
    )?;
    let installed = host.ok_or("HTTP service host adapter is not installed")?;
    let drive = installed
        .blocking
        .ok_or("HTTP service host does not support blocking listeners")?;
    drive(engine, address)?;
    println!("blocking returned=true");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("blocking SDK failed: {e}");
        std::process::exit(1);
    }
}
