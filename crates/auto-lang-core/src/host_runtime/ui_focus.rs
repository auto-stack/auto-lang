//! VM-free UI focus request slot (extracted from `vm/native.rs`, PLAN-1316).
use std::sync::Mutex;

/// PLAN-095 T-04: `ui.focus(target_key)` 请求槽（进程级，renderer update
/// 轮询消费）。
pub static UI_FOCUS_REQUEST: Mutex<Option<String>> = Mutex::new(None);

/// 提交一次 UI 聚焦请求。
pub fn request_ui_focus(target_key: String) {
    if let Ok(mut slot) = UI_FOCUS_REQUEST.lock() {
        *slot = Some(target_key);
    }
}

/// renderer 侧取走一次聚焦请求（take 语义，防重复消费）。
pub fn take_ui_focus_request() -> Option<String> {
    UI_FOCUS_REQUEST
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}
