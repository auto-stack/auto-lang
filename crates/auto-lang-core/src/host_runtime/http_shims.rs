//! Neutral HTTP/SSE/media host helpers extracted from `vm/ffi/stdlib/` (PLAN-1314).
use std::sync::atomic::{AtomicU64, Ordering};

/// Global handle counter for net/http resources (single source of truth).
pub(crate) static NET_HANDLE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// HTTP Response data stored in thread-local registry.
#[derive(Debug, Clone, Default)]
pub(crate) struct HttpResponseData {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

thread_local! {
    pub(crate) static HTTP_RESPONSES: std::cell::RefCell<std::collections::HashMap<u64, HttpResponseData>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

lazy_static::lazy_static! {
    // Plan 352: Middleware chain — list of handler names to execute before handler.
    pub static ref MIDDLEWARE_CHAIN: std::sync::Mutex<Vec<String>> =
        std::sync::Mutex::new(Vec::new());
}

/// PLAN-698 T-02/SD-02: In-process SSE event bus shared by host and adapters.
pub(crate) static EVENT_BUS: std::sync::LazyLock<tokio::sync::broadcast::Sender<String>> =
    std::sync::LazyLock::new(|| {
        let (tx, _rx) = tokio::sync::broadcast::channel(256);
        tx
    });

/// Broadcast an SSE event JSON payload onto the in-process event bus.
pub fn bus_broadcast(json: String) {
    let _ = EVENT_BUS.send(json);
}

/// Test-only helper: acquire a bus subscriber.
#[doc(hidden)]
pub fn bus_subscribe_for_test() -> tokio::sync::broadcast::Receiver<String> {
    EVENT_BUS.subscribe()
}

/// Allocate a new async stream/resource handle ID.
pub fn alloc_async_id() -> u64 {
    NET_HANDLE_COUNTER.fetch_add(1, Ordering::SeqCst)
}

/// Server-side / host lookup of a pending structured HTTP response by handle.
pub fn lookup_http_response(handle: u64) -> Option<(u16, Vec<(String, String)>, Vec<u8>)> {
    HTTP_RESPONSES.with(|r| {
        r.borrow()
            .get(&handle)
            .map(|res| (res.status, res.headers.clone(), res.body.clone()))
    })
}

/// Allocate and store a structured HTTP response on the calling thread and return its handle.
pub fn insert_http_response(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> u64 {
    let handle = NET_HANDLE_COUNTER.fetch_add(1, Ordering::SeqCst);
    HTTP_RESPONSES.with(|r| {
        r.borrow_mut().insert(
            handle,
            HttpResponseData {
                status,
                headers,
                body,
            },
        );
    });
    handle
}

/// Resolve a relative URL path against `AUTO_HTTP_BASE` or `AUTO_HTTP_PORT`.
pub fn resolve_http_base_url(url: &str) -> String {
    if !url.starts_with('/') {
        return url.to_string();
    }
    if let Ok(base) = std::env::var("AUTO_HTTP_BASE") {
        let base = base.trim().trim_end_matches('/').to_string();
        if !base.is_empty() {
            return format!("{}{}", base, url);
        }
    }
    if let Ok(port) = std::env::var("AUTO_HTTP_PORT") {
        let port = port.trim();
        if !port.is_empty() {
            return format!("http://127.0.0.1:{}{}", port, url);
        }
    }
    url.to_string()
}

/// Resolve renderer-neutral media content for an HTTP request.
pub fn media_response_for_vm_request(
    method: &str,
    path: &str,
    if_none_match: Option<&str>,
) -> Option<auto_media_core::image_pipeline::MediaHttpResponse> {
    if !path.starts_with("/api/__auto/media/") {
        return None;
    }
    let path = path.split_once('?').map(|(path, _)| path).unwrap_or(path);
    Some(auto_media_core::image_pipeline::media_http_response(
        auto_media_core::image_pipeline::global_media_registry(),
        method,
        path,
        if_none_match,
    ))
}
