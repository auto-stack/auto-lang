//! VM-free autodown engine capability port (extracted from `vm/autodown_natives.rs`, PLAN-1316).
use std::sync::{Arc, RwLock};

/// autodown 文档引擎端口（对象安全；方法面 = 原实现 mod 的 fn 面）。
pub trait AutodownEngine: Send + Sync {
    fn parse_to_json(&self, src: &str, is_final: bool) -> Result<String, String>;
    fn serialize_from_json(&self, doc: &str, emit_ids: bool) -> Result<String, String>;
    fn text_from_json(&self, doc: &str, block_id: &str) -> Result<String, String>;
    fn find_in_json(&self, doc: &str, block_id: &str) -> Result<bool, String>;
    fn insert_text_json(
        &self,
        doc: &str,
        block_id: &str,
        offset: i64,
        text: &str,
    ) -> Result<String, String>;
    fn insert_template_json(
        &self,
        doc: &str,
        md: &str,
        parent_id: &str,
        index: i64,
    ) -> Result<String, String>;
    /// 编辑壳当前全文（key 未注册/引擎无编辑面 → None=空串语义保持）。
    fn editor_text(&self, key: &str) -> Option<String>;
}

static AUTODOWN_ENGINE: RwLock<Option<Arc<dyn AutodownEngine>>> = RwLock::new(None);

/// 注册 autodown 引擎（显式注册权威——上层 autodown feature 装配点调用；
/// 纯 SDK 不注册，natives 保持构建错误回退）。
pub fn set_autodown_engine(engine: Arc<dyn AutodownEngine>) {
    *AUTODOWN_ENGINE.write().unwrap() = Some(engine);
}

pub fn autodown_engine() -> Option<Arc<dyn AutodownEngine>> {
    AUTODOWN_ENGINE.read().unwrap().clone()
}
