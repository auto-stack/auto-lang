//! Bounded source-boundary audit of the actual ACE Web server and transport.
//! The external host owns its listeners, metadata, observations and shutdown.
pub use auto_host_runtime::{error, AutoResult};
pub use auto_web::web_host_port;
#[cfg(feature = "boundary")]
#[path = "../../../../../../auto-web/crates/auto-web/src/av_service.rs"]
pub mod av_service;
#[cfg(feature = "boundary")]
#[path = "../../../../../../auto-web/crates/auto-web/src/av_text_service.rs"]
pub mod av_text_service;
pub use auto_web::{
    http_file_service, http_service_config, http_service_observability, http_upload_service,
};

#[cfg(feature = "boundary")]
#[path = "../../../../../../auto-web/crates/auto-web/src/http_server.rs"]
pub mod http_server;
#[cfg(feature = "boundary")]
#[path = "../../../../../../auto-web/crates/auto-web/src/http_transport.rs"]
mod http_transport_impl;

/// Fixture-only thread-terminal delay after the real transport returns. The
/// entire production transport still executes from its original source.
#[cfg(feature = "boundary")]
pub mod http_transport {
    pub use super::http_transport_impl::TransportConfig;
    static LIVE_TAILS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    pub fn live_network_tails() -> usize {
        LIVE_TAILS.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(crate) async fn serve_network(
        addr: String,
        cfg: TransportConfig,
        requests: tokio::sync::mpsc::Sender<(
            crate::http_server::ApiRequest,
            tokio::sync::oneshot::Sender<crate::http_server::ApiReply>,
            u64,
        )>,
        shutdown: tokio::sync::watch::Receiver<bool>,
        ready: tokio::sync::oneshot::Sender<Result<String, String>>,
        metadata: Option<std::sync::Arc<crate::http_server::HttpProgramMetadata>>,
    ) {
        super::http_transport_impl::serve_network(addr, cfg, requests, shutdown, ready, metadata)
            .await;
        if let Ok(delay) = std::env::var("PLAN890_NETWORK_TAIL_MS") {
            let delay: u64 = delay.parse().expect("fixture network tail delay");
            assert!((1..=1000).contains(&delay));
            struct Tail;
            impl Drop for Tail {
                fn drop(&mut self) {
                    LIVE_TAILS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
            LIVE_TAILS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let _tail = Tail;
            eprintln!("probe real network thread tail started");
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
            eprintln!("probe real network thread tail completed");
        }
    }
}

/// A single-use owner publishes only immutable route metadata to the network.
#[cfg(feature = "boundary")]
pub enum Owner {
    File(Box<av_service::AvServiceEngine>),
    Text(Box<av_text_service::AvTextServiceEngine>),
}
#[cfg(feature = "boundary")]
impl From<av_service::AvServiceEngine> for Owner {
    fn from(value: av_service::AvServiceEngine) -> Self {
        Self::File(Box::new(value))
    }
}
#[cfg(feature = "boundary")]
impl From<av_text_service::AvTextServiceEngine> for Owner {
    fn from(value: av_text_service::AvTextServiceEngine) -> Self {
        Self::Text(Box::new(value))
    }
}
#[cfg(feature = "boundary")]
impl Owner {
    async fn listen(
        self,
        addr: &str,
        cfg: http_transport::TransportConfig,
        shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> AutoResult<()> {
        let routes = match &self {
            Self::File(f) => f.routes(),
            Self::Text(t) => t.routes(),
        };
        let metadata = std::sync::Arc::new(http_server::HttpProgramMetadata {
            routes: routes.to_vec(),
            ..Default::default()
        });
        http_server::with_owner_metadata(metadata, async move {
            match self {
                Self::File(f) => http_server::serve_av(*f, addr, cfg, shutdown).await,
                Self::Text(t) => http_server::serve_av_text(*t, addr, cfg, shutdown).await,
            }
        })
        .await
    }
}

#[cfg(feature = "boundary")]
pub async fn serve_owned(
    engine: impl Into<Owner>,
    address: String,
    sender: tokio::sync::watch::Sender<bool>,
    shutdown: tokio::sync::watch::Receiver<bool>,
) -> AutoResult<()> {
    let launch =
        auto_host_runtime::host_runtime::http_service_launch::current_http_service_launch();
    let configured = launch
        .map(|item| {
            item.settings::<http_service_config::HttpServiceConfig>()
                .ok_or_else(|| {
                    error::AutoError::Msg("unsupported HTTP launch settings type".into())
                })
        })
        .transpose()?;
    if let Some(config) = configured {
        let address = format!("{}:{}", config.listen_addr, config.listen_port);
        return serve_service_owned(engine, address, config, sender, shutdown).await;
    }
    engine
        .into()
        .listen(
            &address,
            http_transport::TransportConfig::from_env(),
            shutdown,
        )
        .await
}

#[cfg(feature = "boundary")]
pub async fn serve_service_owned(
    engine: impl Into<Owner>,
    address: String,
    config: std::sync::Arc<http_service_config::HttpServiceConfig>,
    sender: tokio::sync::watch::Sender<bool>,
    shutdown: tokio::sync::watch::Receiver<bool>,
) -> AutoResult<()> {
    let mut runtime = auto_web::ServiceRuntime::new(config);
    // Deliberate fixture-only mutation: the oracle must reject the old shared
    // observation model instead of accepting two listeners as isolation proof.
    if std::env::var("PLAN890_SHARED_OBSERVATION_NEGATIVE").as_deref() == Ok("1") {
        runtime.observation = auto_web::http_service_observability::process_observation();
    }
    if !runtime.bind_shutdown(sender) {
        return Err("service runtime already bound".into());
    }
    runtime
        .observation
        .install_log_sink(runtime.config.observability.log_sink_capacity);
    let observation = runtime.observation.clone();
    observations_slot()
        .lock()
        .unwrap()
        .push(observation.clone());
    let runtime = std::sync::Arc::new(runtime);
    sessions_slot().lock().unwrap().push(runtime.clone());
    let config = http_transport::TransportConfig::from_service_runtime(runtime);
    engine.into().listen(&address, config, shutdown).await?;
    assert_eq!(observation.counters().snapshot()["connections_active"], 0);
    assert_eq!(observation.log_threads_active(), 0);
    eprintln!("probe logger joined instance={}", observation.instance_id());
    Ok(())
}

#[cfg(feature = "boundary")]
fn observations_slot() -> &'static std::sync::Mutex<
    Vec<std::sync::Arc<auto_web::http_service_observability::ServiceObservation>>,
> {
    static OBS: std::sync::OnceLock<
        std::sync::Mutex<
            Vec<std::sync::Arc<auto_web::http_service_observability::ServiceObservation>>,
        >,
    > = std::sync::OnceLock::new();
    OBS.get_or_init(Default::default)
}
#[cfg(feature = "boundary")]
pub fn observations(
) -> Vec<std::sync::Arc<auto_web::http_service_observability::ServiceObservation>> {
    observations_slot().lock().unwrap().clone()
}

#[cfg(feature = "boundary")]
fn sessions_slot() -> &'static std::sync::Mutex<Vec<std::sync::Arc<auto_web::ServiceRuntime>>> {
    static SESSIONS: std::sync::OnceLock<
        std::sync::Mutex<Vec<std::sync::Arc<auto_web::ServiceRuntime>>>,
    > = std::sync::OnceLock::new();
    SESSIONS.get_or_init(Default::default)
}
#[cfg(feature = "boundary")]
pub fn sessions() -> Vec<std::sync::Arc<auto_web::ServiceRuntime>> {
    sessions_slot().lock().unwrap().clone()
}
