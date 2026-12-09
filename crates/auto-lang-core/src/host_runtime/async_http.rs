//! VM-free async HTTP live-op table, fixed client executor, and UI message bridge
//! (extracted from `vm/ffi/async_http.rs` and `vm/ffi/stdlib/{sys_env,http_async}.rs`, PLAN-1316).
use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

pub use crate::host_runtime::http_shims::{alloc_async_id, resolve_http_base_url};

/// Plan 349 table consolidation: payload shape for the unified async result
/// table. Each variant corresponds to a former specialized table.
pub enum AsyncResult {
    /// Body string (former ASYNC_HTTP_RESULTS / ASYNC_IO_RESULTS).
    Body(String),
    /// Structured HTTP response (former ASYNC_HTTP_RESULTS_HANDLE).
    Structured {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// Auth-bearing HTTP response (former ASYNC_HTTP_RESULTS_AUTH).
    /// status is i32 to match LAST_HTTP_STATUS.
    Auth { status: i32, body: String },
}

lazy_static::lazy_static! {
    /// 统一 live-op 表：req_id（单调，永不复用）→ 操作状态机。
    pub(crate) static ref LIVE_OPS: Mutex<HashMap<u64, LiveOp>> =
        Mutex::new(HashMap::new());
}

/// 全局完成通知：完成端（任意线程）`notify_waiters()`；owner loop / 测试
/// 泵用 `notified().enable()` → 检查 → await 三段式等待。
pub(crate) static COMPLETION_NOTIFY: tokio::sync::Notify = tokio::sync::Notify::const_new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpState {
    /// 已登记、未完成（worker 执行中）。
    Pending,
    /// 结果已落表、待消费（take 的唯一可消费态）。
    Completed,
}

// LiveOp 不派生 Debug：payload（AsyncResult）无 Debug 形态，保持旧表约束。
pub(crate) struct LiveOp {
    pub state: OpState,
    pub result: Option<Result<AsyncResult, String>>,
}

/// 提交 worker **之前**登记 live 令牌。幂等（or 语义：已完成条目不覆盖）。
pub fn register_live_op(req_id: u64) {
    if let Ok(mut map) = LIVE_OPS.lock() {
        map.entry(req_id).or_insert_with(|| LiveOp {
            state: OpState::Pending,
            result: None,
        });
    }
}

/// 完成端唯一入口：只对仍 live（Pending）的令牌提交一次结果并通知。
/// 返回 `false` = 迟到/重复完成被丢弃（已取消/已消费/缺席 —— 禁止复活）。
pub fn complete_live_op(req_id: u64, result: Result<AsyncResult, String>) -> bool {
    let delivered = if let Ok(mut map) = LIVE_OPS.lock() {
        match map.get_mut(&req_id) {
            Some(op) if op.state == OpState::Pending => {
                op.state = OpState::Completed;
                op.result = Some(result);
                true
            }
            // 已取消/已消费/缺席 → 丢弃数据（含 drop 结果体），不重建。
            _ => false,
        }
    } else {
        false
    };
    if delivered {
        COMPLETION_NOTIFY.notify_waiters();
    }
    delivered
}

/// take：只消费 Completed（条目终结移除）；Pending → None（保持 live）。
pub fn take_live_op(req_id: u64) -> Option<Result<AsyncResult, String>> {
    if let Ok(mut map) = LIVE_OPS.lock() {
        let consumable = matches!(
            map.get(&req_id).map(|op| op.state),
            Some(OpState::Completed)
        );
        if consumable {
            return map.remove(&req_id).and_then(|op| op.result);
        }
    }
    None
}

/// 非夺取式就绪探测（UI resume 泵 / 引擎 drain 消费）：Completed → true，
/// Pending/缺席/已消费 → false。
pub(crate) fn live_op_ready(req_id: u64) -> bool {
    LIVE_OPS
        .lock()
        .ok()
        .and_then(|map| map.get(&req_id).map(|op| op.state == OpState::Completed))
        .unwrap_or(false)
}

/// 引擎 wake source 5 的极性（条目缺席/已终结 → true，让 CALL_NAT 重入
/// 落入"无结果"错误 fallback 而非永久等待）：Pending → false，其余 → true。
pub(crate) fn live_op_ready_or_gone(req_id: u64) -> bool {
    LIVE_OPS
        .lock()
        .ok()
        .map(|map| {
            map.get(&req_id)
                .map(|op| op.state != OpState::Pending)
                .unwrap_or(true)
        })
        .unwrap_or(true)
}

/// 幂等终结入口（引擎超时放弃 / scope 取消 / deadline）：Pending/Completed
/// 一律移除；此后的 worker 迟到完成经 [`complete_live_op`] 的 presence
/// 守卫被丢弃。
pub fn cancel_live_op(req_id: u64) {
    let handle = JOB_ABORTS
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&req_id));
    if let Some(handle) = handle {
        handle.abort();
    }
    if let Ok(mut map) = LIVE_OPS.lock() {
        map.remove(&req_id);
    }
    COMPLETION_NOTIFY.notify_waiters();
}

static JOB_ABORTS: LazyLock<Mutex<HashMap<u64, tokio::task::AbortHandle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 登记表是否仍持有该令牌（parked 不回收断言 / 泄漏探针）。
pub fn live_op_exists(req_id: u64) -> bool {
    LIVE_OPS
        .lock()
        .ok()
        .map(|map| map.contains_key(&req_id))
        .unwrap_or(false)
}

/// 登记表条目总数（资源回基线探针）。
pub fn live_op_count() -> usize {
    LIVE_OPS.lock().ok().map(|map| map.len()).unwrap_or(0)
}

/// 客户端限额（决策报告 §4 冻结值；env 覆盖在首次使用时读取一次）。
#[derive(Debug, Clone, Copy)]
pub struct ClientLimits {
    /// 固定 runtime worker 线程数。
    pub workers: usize,
    /// 活跃 job 上限（超出排队等待）。
    pub max_active: usize,
    /// 等待队列容量（队满 → 提交即终结性错误）。
    pub queue_capacity: usize,
    /// 单 job 增量响应体预算（字节）。
    pub body_limit: usize,
    /// 单 job 总期限（发送 + 重试 + 读体全程）。
    pub total_timeout: Duration,
}

impl ClientLimits {
    fn from_env() -> Self {
        let env_usize = |key: &str, default: usize| {
            std::env::var(key)
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(default)
        };
        Self {
            workers: env_usize("AUTO_HTTP_ASYNC_WORKERS", 2).min(16),
            max_active: env_usize("AUTO_HTTP_CLIENT_MAX_ACTIVE", 8),
            queue_capacity: env_usize("AUTO_HTTP_CLIENT_QUEUE", 64),
            body_limit: env_usize("AUTO_HTTP_CLIENT_BODY_LIMIT", 10 * 1024 * 1024),
            total_timeout: Duration::from_millis(
                env_usize("AUTO_HTTP_CLIENT_TIMEOUT_MS", 30_000) as u64
            ),
        }
    }
}

struct ClientExecutor {
    limits: ClientLimits,
    rt: tokio::runtime::Runtime,
    active: std::sync::Arc<tokio::sync::Semaphore>,
    queue: std::sync::Arc<tokio::sync::Semaphore>,
}

static CLIENT_EXECUTOR: OnceLock<ClientExecutor> = OnceLock::new();
static TEST_LIMITS: Mutex<Option<ClientLimits>> = Mutex::new(None);

/// 仅供测试：覆写客户端限额（首次 executor() 前调用生效）。
pub fn set_client_limits_for_test(limits: ClientLimits) {
    *TEST_LIMITS.lock().unwrap() = Some(limits);
}

fn executor() -> &'static ClientExecutor {
    CLIENT_EXECUTOR.get_or_init(|| {
        let mut limits = TEST_LIMITS.lock().unwrap().take();
        if limits.is_none() {
            limits = Some(ClientLimits::from_env());
        }
        let limits = limits.unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(limits.workers)
            .thread_name("auto-http-async")
            .enable_all()
            .build()
            .expect("http async client runtime");
        ClientExecutor {
            rt,
            active: std::sync::Arc::new(tokio::sync::Semaphore::new(limits.max_active)),
            queue: std::sync::Arc::new(tokio::sync::Semaphore::new(limits.queue_capacity)),
            limits,
        }
    })
}

/// 客户端限额快照（响应体预算等消费方读取）。
pub(crate) fn client_limits() -> ClientLimits {
    executor().limits
}

/// 共享固定 client runtime 的句柄。
pub(crate) fn client_runtime() -> tokio::runtime::Handle {
    executor().rt.handle().clone()
}

/// 提交一个 **managed** 客户端 job 到固定 async runtime。
pub fn submit_client_job(
    req_id: u64,
    job: impl std::future::Future<Output = Result<AsyncResult, String>> + Send + 'static,
) -> bool {
    let ex = executor();
    let Ok(queue_permit) = std::sync::Arc::clone(&ex.queue).try_acquire_owned() else {
        let _ = complete_live_op(req_id, Err("http client queue full".to_string()));
        return false;
    };
    let active = std::sync::Arc::clone(&ex.active);
    let limits = ex.limits;
    let task = ex.rt.spawn(async move {
        let _queue_slot = queue_permit;
        let Ok(_active_slot) = active.acquire_owned().await else {
            let _ = complete_live_op(req_id, Err("http client executor closed".to_string()));
            JOB_ABORTS.lock().unwrap().remove(&req_id);
            return;
        };
        let outcome = tokio::time::timeout(limits.total_timeout, job).await;
        let result = match outcome {
            Ok(r) => r,
            Err(_) => Err(format!(
                "http client job timed out after {:?}",
                limits.total_timeout
            )),
        };
        let _ = complete_live_op(req_id, result);
        JOB_ABORTS.lock().unwrap().remove(&req_id);
    });
    JOB_ABORTS
        .lock()
        .unwrap()
        .insert(req_id, task.abort_handle());
    let still_live = LIVE_OPS
        .lock()
        .map(|map| map.contains_key(&req_id))
        .unwrap_or(false);
    if !still_live {
        if let Some(h) = JOB_ABORTS.lock().unwrap().remove(&req_id) {
            h.abort();
        }
    }
    true
}

/// 提交一个 **detached** 客户端 job（fire-and-forget）。
pub(crate) fn submit_detached_client_job(
    job: impl std::future::Future<Output = Result<AsyncResult, String>> + Send + 'static,
) -> bool {
    let ex = executor();
    let Ok(queue_permit) = std::sync::Arc::clone(&ex.queue).try_acquire_owned() else {
        return false;
    };
    let active = std::sync::Arc::clone(&ex.active);
    let limits = ex.limits;
    let req_id = alloc_async_id();
    ex.rt.spawn(async move {
        let _queue_slot = queue_permit;
        let Ok(_active_slot) = active.acquire_owned().await else {
            return;
        };
        let outcome = tokio::time::timeout(limits.total_timeout, job).await;
        if let Ok(result) = outcome {
            let _ = complete_live_op(req_id, result);
        }
    });
    true
}

/// 增量读取响应体并强制预算：Content-Length 预检 + 分块累计超限即终结性错误。
pub(crate) async fn read_body_capped(
    resp: reqwest::Response,
    cap: usize,
) -> Result<Vec<u8>, String> {
    let content_length = resp.content_length();
    if let Some(len) = content_length {
        if len > cap as u64 {
            return Err(format!("http response body {len} exceeds budget {cap}"));
        }
    }
    let mut out: Vec<u8> = match content_length {
        Some(len) => Vec::with_capacity((len as usize).min(cap)),
        None => Vec::new(),
    };
    use futures::StreamExt;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("http response body read error: {e}"))?;
        if out.len() + chunk.len() > cap {
            return Err(format!("http response body exceeds budget {cap}"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// 资源回基线探针：managed abort 登记数。
pub fn job_abort_count() -> usize {
    JOB_ABORTS.lock().map(|m| m.len()).unwrap_or(0)
}

/// 资源回基线探针：非流式 executor 的可用 active 许可。
pub fn client_active_available() -> usize {
    executor().active.available_permits()
}

// ─── PLAN-083 T-01: 异步 HTTP 消息桥（C2 形态） ─────────────────────────────

/// 一条已完成的异步消息桥请求（派生线程 → 渲染层订阅泵）。
pub struct HttpMsgDone {
    /// 目标 store 名（IcedMessage.widget；空 = 根 handler）。
    pub widget: String,
    /// 已编码回填事件串：`{handler}\u{1F}s\u{1F}{json}`。
    pub event: String,
}

impl HttpMsgDone {
    /// 拆出 (handler 名, JSON 载荷)——首个 `\u{1F}` 段前 = handler 名。
    pub fn split_event(&self) -> (&str, &str) {
        match self.event.split_once('\u{1F}') {
            Some((name, rest)) => (name, rest.strip_prefix("s\u{1F}").unwrap_or(rest)),
            None => (self.event.as_str(), ""),
        }
    }
}

pub(crate) fn http_msg_queue() -> &'static Mutex<VecDeque<HttpMsgDone>> {
    static Q: OnceLock<Mutex<VecDeque<HttpMsgDone>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// 渲染层泵取一条已完成的回填消息（非阻塞；一次 update 一条）。
pub fn http_msg_poll_one() -> Option<HttpMsgDone> {
    http_msg_queue().lock().ok().and_then(|mut q| q.pop_front())
}

/// 仅供测试：清空队列（生产面渲染层是唯一消费者）。
pub fn http_msg_queue_clear() {
    if let Ok(mut q) = http_msg_queue().lock() {
        q.clear();
    }
}
