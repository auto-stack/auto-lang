//! `ui.editor_tab/v1` three-layer object model (Package / Session / ViewInstance)
//! shared by AutoEdit and AutoScape (PLAN-1241 / Wave VI-A2).

use crate::abi::require_capability;
use crate::pkg::validate_activation_event;
use crate::store::{valid_key, Catalog};
use crate::ui::{
    contains_unsafe_markup, validate_ui_view_bytes, UiNode, CAP_UI_RENDER,
    MAX_EDITOR_TAB_VIEW_BYTES, UI_EDITOR_TAB_POINT,
};
use crate::{Error, Payload};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const MAX_OPEN_EDITOR_TABS: usize = 32;
pub const MAX_TAB_STATE_BYTES: usize = 64 * 1024;
pub const MAX_TAB_PAYLOAD_BYTES: usize = 64 * 1024;
pub const MAX_TAB_ACTION_BYTES: usize = 128;
pub const MAX_TAB_HOST_ACTION_BYTES: usize = 8 * 1024;
pub const MAX_TAB_REQUEST_BYTES: usize = 256 * 1024;

fn default_true() -> bool {
    true
}

/// Layer 1: Package-level editor tab declaration (`ui.editor_tab/v1`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TabDescriptor {
    pub tab_type: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activation: Vec<String>,
    #[serde(default = "default_true")]
    pub supports_multiple_instances: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<UiNode>,
}

pub fn validate_tab_descriptor(
    desc: &TabDescriptor,
    granted: Option<&BTreeSet<String>>,
) -> Result<(), Error> {
    if let Some(perms) = granted {
        require_capability(perms, CAP_UI_RENDER)?;
    }
    if !valid_key(&desc.tab_type) {
        return Err(Error::Manifest(format!("invalid tab_type `{}`", desc.tab_type)));
    }
    if desc.title.trim().is_empty()
        || desc.title.len() > 128
        || contains_unsafe_markup(&desc.title)
    {
        return Err(Error::Manifest("invalid tab title".into()));
    }
    if let Some(icon) = &desc.icon {
        if icon.is_empty() || icon.len() > 64 || contains_unsafe_markup(icon) {
            return Err(Error::Manifest("invalid tab icon".into()));
        }
    }
    if desc.activation.len() > 16 {
        return Err(Error::Budget("tab activation"));
    }
    for ev in &desc.activation {
        validate_activation_event(ev)?;
    }
    if let Some(view) = &desc.view {
        validate_ui_view_bytes(view, MAX_EDITOR_TAB_VIEW_BYTES)?;
    }
    Ok(())
}

pub fn validate_editor_tab_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != UI_EDITOR_TAB_POINT {
        return Ok(());
    }
    if !permissions.iter().any(|p| p == CAP_UI_RENDER) {
        return Err(Error::Permission(format!(
            "{UI_EDITOR_TAB_POINT} requires {CAP_UI_RENDER} permission"
        )));
    }
    match payload {
        Payload::Abc => {
            if !permissions.iter().any(|p| p == "code.abc") {
                return Err(Error::Permission(format!(
                    "{UI_EDITOR_TAB_POINT} abc payload requires code.abc permission"
                )));
            }
        }
        Payload::Resource | Payload::Source => {}
        Payload::TreesitterQuery | Payload::NativeCdylib => {
            return Err(Error::Compatibility(format!(
                "{UI_EDITOR_TAB_POINT} does not support {payload:?} payload"
            )));
        }
    }
    Ok(())
}

/// Layer 2: Execution session budget and async-serializable message boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct EditorTabExecConfig {
    pub max_steps: u64,
    pub max_frames: usize,
    pub max_slot_bytes: usize,
    pub wall_ms: u64,
}

impl Default for EditorTabExecConfig {
    fn default() -> Self {
        Self {
            max_steps: 500_000,
            max_frames: 32,
            max_slot_bytes: 2 * 1024 * 1024,
            wall_ms: 150,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EditorTabRequest {
    pub op: String,
    pub tab_id: String,
    pub tab_type: String,
    pub request_gen: u64,
    #[serde(default)]
    pub init: serde_json::Value,
    #[serde(default)]
    pub state: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
    #[serde(default)]
    pub settings: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorTabReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub view: UiNode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_action: Option<serde_json::Value>,
}

pub fn validate_editor_tab_reply(reply: &EditorTabReply) -> Result<(), Error> {
    if let Some(title) = &reply.title {
        if title.trim().is_empty() || title.len() > 128 || contains_unsafe_markup(title) {
            return Err(Error::Resource("invalid editor tab reply title".into()));
        }
    }
    validate_ui_view_bytes(&reply.view, MAX_EDITOR_TAB_VIEW_BYTES)?;
    if let Some(state) = &reply.state {
        let state_bytes =
            serde_json::to_vec(state).map_err(|err| Error::Resource(err.to_string()))?;
        if state_bytes.len() > MAX_TAB_STATE_BYTES {
            return Err(Error::Budget("editor tab state bytes"));
        }
    }
    if let Some(host_action) = &reply.host_action {
        let action_str =
            serde_json::to_string(host_action).map_err(|err| Error::Resource(err.to_string()))?;
        if action_str.len() > MAX_TAB_HOST_ACTION_BYTES {
            return Err(Error::Budget("editor tab host_action bytes"));
        }
        if contains_unsafe_markup(&action_str) {
            return Err(Error::Resource("unsafe editor tab host_action".into()));
        }
    }
    Ok(())
}

#[cfg(feature = "av")]
pub struct EditorTabCodeRunner(crate::av::TextStrCodeProvider);

#[cfg(feature = "av")]
impl EditorTabCodeRunner {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let code = match payload {
            Payload::Source => {
                let abc = crate::av::compile_text_str_abc(bytes)?;
                crate::av::TextStrCodeProvider::load(&abc)?
            }
            Payload::Abc => crate::av::TextStrCodeProvider::load(bytes)?,
            _ => {
                return Err(Error::Compatibility(
                    "ui.editor_tab/v1 code runner requires abc or source payload".into(),
                ));
            }
        };
        Ok(Self(code))
    }

    pub fn run_with_cancel(
        &self,
        req: &EditorTabRequest,
        cfg: &EditorTabExecConfig,
        cancel: &AtomicBool,
    ) -> Result<EditorTabReply, Error> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let req_json = serde_json::to_string(req).map_err(|err| Error::Resource(err.to_string()))?;
        if req_json.len() > MAX_TAB_REQUEST_BYTES {
            return Err(Error::Budget("editor tab request bytes"));
        }
        let limits = ace_av_core::av::ExecLimits {
            max_steps: cfg.max_steps,
            max_frames: cfg.max_frames,
            max_slot_bytes: cfg.max_slot_bytes,
            max_trace_bytes: 0,
            wall: std::time::Duration::from_millis(cfg.wall_ms.max(1)),
            ..ace_av_core::av::ExecLimits::default()
        };
        let raw = self.0.call_with_cancel(&req_json, &limits, cancel)?;
        if raw.len() > MAX_EDITOR_TAB_VIEW_BYTES + MAX_TAB_STATE_BYTES {
            return Err(Error::Budget("editor tab output bytes"));
        }
        let reply: EditorTabReply = serde_json::from_str(&raw).map_err(|_| Error::Result)?;
        validate_editor_tab_reply(&reply)?;
        Ok(reply)
    }
}

/// Layer 3: Host-managed per-tab view instance & generation isolation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabInstanceStatus {
    Active,
    Faulted,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EditorTabViewSnapshot {
    pub ok: bool,
    pub tab_id: String,
    pub plugin_id: String,
    pub tab_type: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub status: TabInstanceStatus,
    pub request_gen: u64,
    #[serde(default)]
    pub view: Option<UiNode>,
    #[serde(default)]
    pub host_action: Option<serde_json::Value>,
    pub err: String,
}

pub struct EditorTabInstance {
    pub tab_id: String,
    pub plugin_id: String,
    pub contrib_id: String,
    pub tab_type: String,
    pub package_generation: u64,
    pub request_gen: u64,
    pub title: String,
    pub icon: Option<String>,
    pub supports_multiple_instances: bool,
    pub status: TabInstanceStatus,
    pub state: serde_json::Value,
    pub view: Option<UiNode>,
    pub last_error: Option<String>,
    pub last_host_action: Option<serde_json::Value>,
    pub cancel: Arc<AtomicBool>,
}

impl EditorTabInstance {
    pub fn snapshot(&self) -> EditorTabViewSnapshot {
        EditorTabViewSnapshot {
            ok: self.status == TabInstanceStatus::Active,
            tab_id: self.tab_id.clone(),
            plugin_id: self.plugin_id.clone(),
            tab_type: self.tab_type.clone(),
            title: self.title.clone(),
            icon: self.icon.clone(),
            status: self.status,
            request_gen: self.request_gen,
            view: self.view.clone(),
            host_action: self.last_host_action.clone(),
            err: self.last_error.clone().unwrap_or_default(),
        }
    }
}

#[derive(Default)]
pub struct EditorTabManager {
    next_tab_seq: u64,
    instances: BTreeMap<String, EditorTabInstance>,
}

impl EditorTabManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_count(&self) -> usize {
        self.instances.len()
    }

    pub fn allocate_tab_id(&mut self) -> String {
        self.next_tab_seq = self.next_tab_seq.saturating_add(1);
        format!("ape-tab-{}", self.next_tab_seq)
    }

    pub fn can_open(
        &self,
        plugin_id: &str,
        descriptor: &TabDescriptor,
        granted: &BTreeSet<String>,
    ) -> Result<(), Error> {
        validate_tab_descriptor(descriptor, Some(granted))?;
        if self.instances.len() >= MAX_OPEN_EDITOR_TABS {
            return Err(Error::Budget("open editor tabs"));
        }
        if !descriptor.supports_multiple_instances
            && self
                .instances
                .values()
                .any(|inst| inst.plugin_id == plugin_id && inst.tab_type == descriptor.tab_type)
        {
            return Err(Error::Conflict(format!(
                "tab_type `{}` does not support multiple instances",
                descriptor.tab_type
            )));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_tab(
        &mut self,
        plugin_id: &str,
        contrib_id: &str,
        package_generation: u64,
        descriptor: &TabDescriptor,
        granted: &BTreeSet<String>,
        initial_state: serde_json::Value,
        initial_reply: Option<Result<EditorTabReply, Error>>,
    ) -> Result<EditorTabViewSnapshot, Error> {
        self.can_open(plugin_id, descriptor, granted)?;
        let tab_id = self.allocate_tab_id();
        let mut title = descriptor.title.clone();
        let mut state = initial_state;
        let mut view = descriptor.view.clone();
        let mut host_action = None;
        let mut status = TabInstanceStatus::Active;
        let mut last_error = None;

        match initial_reply {
            Some(Ok(reply)) => {
                validate_editor_tab_reply(&reply)?;
                if let Some(t) = reply.title {
                    title = t;
                }
                if let Some(s) = reply.state {
                    state = s;
                }
                view = Some(reply.view);
                host_action = reply.host_action;
            }
            Some(Err(err)) => {
                status = TabInstanceStatus::Faulted;
                last_error = Some(err.to_string());
            }
            None => {
                if view.is_none() {
                    return Err(Error::Resource("editor tab missing initial view".into()));
                }
            }
        }

        let inst = EditorTabInstance {
            tab_id: tab_id.clone(),
            plugin_id: plugin_id.to_string(),
            contrib_id: contrib_id.to_string(),
            tab_type: descriptor.tab_type.clone(),
            package_generation,
            request_gen: 1,
            title,
            icon: descriptor.icon.clone(),
            supports_multiple_instances: descriptor.supports_multiple_instances,
            status,
            state,
            view,
            last_error,
            last_host_action: host_action,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let snap = inst.snapshot();
        self.instances.insert(tab_id, inst);
        Ok(snap)
    }

    pub fn begin_event(
        &mut self,
        tab_id: &str,
        action: &str,
        payload: &serde_json::Value,
        settings: serde_json::Value,
    ) -> Result<(u64, Arc<AtomicBool>, EditorTabRequest, String, String, u64), Error> {
        if action.is_empty()
            || action.len() > MAX_TAB_ACTION_BYTES
            || contains_unsafe_markup(action)
        {
            return Err(Error::Resource("invalid editor tab action".into()));
        }
        let payload_bytes =
            serde_json::to_vec(payload).map_err(|err| Error::Resource(err.to_string()))?;
        if payload_bytes.len() > MAX_TAB_PAYLOAD_BYTES {
            return Err(Error::Budget("editor tab event payload"));
        }
        let inst = self
            .instances
            .get_mut(tab_id)
            .ok_or_else(|| Error::Resource("tab not found".into()))?;
        if inst.status == TabInstanceStatus::Closed {
            return Err(Error::Resource("tab is closed".into()));
        }
        inst.cancel.store(true, Ordering::Release);
        let cancel = Arc::new(AtomicBool::new(false));
        inst.cancel = Arc::clone(&cancel);
        inst.request_gen = inst.request_gen.saturating_add(1);
        let req_gen = inst.request_gen;
        let req = EditorTabRequest {
            op: "event".into(),
            tab_id: inst.tab_id.clone(),
            tab_type: inst.tab_type.clone(),
            request_gen: req_gen,
            init: serde_json::Value::Null,
            state: inst.state.clone(),
            action: Some(action.to_string()),
            payload: Some(payload.clone()),
            settings,
        };
        Ok((
            req_gen,
            cancel,
            req,
            inst.plugin_id.clone(),
            inst.contrib_id.clone(),
            inst.package_generation,
        ))
    }

    /// Commits an async or synchronous reply only if `tab_id` still exists and
    /// `result_gen == inst.request_gen`. Returns `Ok(false)` when stale/closed.
    pub fn commit_async_result(
        &mut self,
        tab_id: &str,
        result_gen: u64,
        outcome: Result<EditorTabReply, Error>,
    ) -> Result<bool, Error> {
        let Some(inst) = self.instances.get_mut(tab_id) else {
            return Ok(false);
        };
        if inst.status == TabInstanceStatus::Closed || inst.request_gen != result_gen {
            return Ok(false);
        }
        match outcome {
            Ok(reply) => {
                if let Err(err) = validate_editor_tab_reply(&reply) {
                    inst.status = TabInstanceStatus::Faulted;
                    inst.last_error = Some(err.to_string());
                    return Ok(true);
                }
                if let Some(title) = reply.title {
                    inst.title = title;
                }
                if let Some(state) = reply.state {
                    inst.state = state;
                }
                inst.view = Some(reply.view);
                inst.last_host_action = reply.host_action;
                inst.status = TabInstanceStatus::Active;
                inst.last_error = None;
            }
            Err(err) => {
                inst.status = TabInstanceStatus::Faulted;
                inst.last_error = Some(err.to_string());
            }
        }
        Ok(true)
    }

    pub fn close_tab(&mut self, tab_id: &str) -> bool {
        if let Some(inst) = self.instances.remove(tab_id) {
            inst.cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }

    pub fn get_view(&self, tab_id: &str) -> Option<EditorTabViewSnapshot> {
        self.instances.get(tab_id).map(EditorTabInstance::snapshot)
    }

    pub fn list_snapshots(&self) -> Vec<EditorTabViewSnapshot> {
        self.instances
            .values()
            .map(EditorTabInstance::snapshot)
            .collect()
    }

    /// Cancels in-flight work and marks instances whose generation was retired or revoked.
    pub fn reconcile_catalog(&mut self, catalog: &Catalog) -> Vec<String> {
        let mut retired = Vec::new();
        for (tab_id, inst) in &mut self.instances {
            if !catalog.is_active(inst.package_generation) {
                inst.cancel.store(true, Ordering::Release);
                inst.request_gen = inst.request_gen.saturating_add(1);
                inst.status = TabInstanceStatus::Faulted;
                inst.last_error = Some("plugin generation retired or revoked".into());
                retired.push(tab_id.clone());
            }
        }
        retired
    }

    /// Cancels in-flight work on all active tabs and marks them `Faulted` while
    /// preserving each tab's `last_good_view` (e.g. on Tier-2 extension host crash).
    pub fn fault_active_tabs(&mut self, reason: &str) -> Vec<String> {
        let mut faulted = Vec::new();
        for (tab_id, inst) in &mut self.instances {
            if inst.status != TabInstanceStatus::Closed && inst.status != TabInstanceStatus::Faulted {
                inst.cancel.store(true, Ordering::Release);
                inst.request_gen = inst.request_gen.saturating_add(1);
                inst.status = TabInstanceStatus::Faulted;
                inst.last_error = Some(reason.to_string());
                faulted.push(tab_id.clone());
            }
        }
        faulted
    }
}
