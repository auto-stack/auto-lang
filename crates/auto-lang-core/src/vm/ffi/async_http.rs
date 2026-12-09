//! PLAN-705 / PLAN-1316: Re-exports VM-free live-op/executor primitives from
//! `crate::host_runtime::async_http` and retains VM-specific External Future
//! completion glue until PLAN-1317 removes `vm/`.

pub use crate::host_runtime::async_http::{
    cancel_live_op, client_active_available, complete_live_op, job_abort_count, live_op_count,
    live_op_exists, register_live_op, set_client_limits_for_test, submit_client_job,
    take_live_op, ClientLimits,
};
pub(crate) use crate::host_runtime::async_http::{
    client_limits, client_runtime, live_op_ready, live_op_ready_or_gone, read_body_capped,
    submit_detached_client_job, COMPLETION_NOTIFY,
};

/// External Future 的跨线程完成入口（不持 AutoVM——AutoVM/AutoTask/RC
/// 不跨线程）：写 state/result 后发全局完成通知。
pub(crate) fn complete_external_future(
    future: &std::sync::Arc<std::sync::RwLock<crate::vm::engine::FutureValue>>,
    result: Result<auto_val::Value, String>,
) {
    {
        let mut f = future.write().unwrap();
        match result {
            Ok(v) => {
                f.result = Some(v);
                f.state = crate::vm::engine::FutureState::Ready;
            }
            Err(_) => {
                f.state = crate::vm::engine::FutureState::Failed;
            }
        }
    }
    COMPLETION_NOTIFY.notify_waiters();
}
