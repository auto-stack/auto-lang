use crate::abi::{require_capability, PluginStorage};
use crate::pkg::{SettingKind, SettingSpec};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const UI_PANEL_POINT: &str = "ui.panel/v1";
pub const UI_STATUS_POINT: &str = "ui.status/v1";
pub const UI_SETTINGS_POINT: &str = "ui.settings/v1";
pub const CAP_UI_RENDER: &str = "ui.render";

pub const MAX_UI_DEPTH: usize = 16;
pub const MAX_UI_NODES: usize = 256;
pub const MAX_UI_BYTES: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelLocation {
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusAlignment {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiNode {
    Column {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Row {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Text {
        value: String,
    },
    Button {
        label: String,
        action: String,
    },
    Badge {
        label: String,
    },
    Input {
        id: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        placeholder: Option<String>,
    },
    Toggle {
        id: String,
        label: String,
        #[serde(default)]
        checked: bool,
    },
    Select {
        id: String,
        #[serde(default)]
        options: Vec<String>,
        #[serde(default)]
        value: String,
    },
    Divider,
    List {
        #[serde(default)]
        items: Vec<UiNode>,
    },
}

fn contains_unsafe_markup(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("<script") || lower.contains("javascript:")
}

pub fn validate_ui_node(node: &UiNode) -> Result<usize, Error> {
    validate_ui_node_inner(node, 1, 0)
}

fn validate_ui_node_inner(node: &UiNode, depth: usize, count: usize) -> Result<usize, Error> {
    if depth > MAX_UI_DEPTH {
        return Err(Error::Budget("ui tree depth"));
    }
    let mut total = count + 1;
    if total > MAX_UI_NODES {
        return Err(Error::Budget("ui tree nodes"));
    }
    match node {
        UiNode::Column { children } | UiNode::Row { children } => {
            for child in children {
                total = validate_ui_node_inner(child, depth + 1, total)?;
            }
        }
        UiNode::List { items } => {
            for item in items {
                total = validate_ui_node_inner(item, depth + 1, total)?;
            }
        }
        UiNode::Text { value } | UiNode::Badge { label: value } => {
            if value.len() > 1024 || contains_unsafe_markup(value) {
                return Err(Error::Resource("unsafe or oversized ui text".into()));
            }
        }
        UiNode::Button { label, action } => {
            if label.is_empty()
                || action.is_empty()
                || label.len() > 128
                || action.len() > 128
                || contains_unsafe_markup(label)
                || contains_unsafe_markup(action)
            {
                return Err(Error::Resource("invalid ui button".into()));
            }
        }
        UiNode::Input {
            id,
            value,
            placeholder,
        } => {
            if id.is_empty()
                || id.len() > 64
                || value.len() > 1024
                || contains_unsafe_markup(value)
                || placeholder
                    .as_deref()
                    .is_some_and(|p| p.len() > 256 || contains_unsafe_markup(p))
            {
                return Err(Error::Resource("invalid ui input".into()));
            }
        }
        UiNode::Toggle { id, label, .. } => {
            if id.is_empty()
                || id.len() > 64
                || label.is_empty()
                || label.len() > 128
                || contains_unsafe_markup(label)
            {
                return Err(Error::Resource("invalid ui toggle".into()));
            }
        }
        UiNode::Select { id, options, value } => {
            if id.is_empty()
                || id.len() > 64
                || options.len() > 64
                || options.iter().any(|o| contains_unsafe_markup(o))
                || contains_unsafe_markup(value)
            {
                return Err(Error::Resource("invalid ui select".into()));
            }
        }
        UiNode::Divider => {}
    }
    Ok(total)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PanelDescriptor {
    pub id: String,
    pub title: String,
    pub location: PanelLocation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub view: UiNode,
}

pub fn validate_panel_descriptor(
    panel: &PanelDescriptor,
    granted: Option<&BTreeSet<String>>,
) -> Result<(), Error> {
    if let Some(perms) = granted {
        require_capability(perms, CAP_UI_RENDER)?;
    }
    if panel.id.is_empty() || panel.id.len() > 64 || panel.title.trim().is_empty() {
        return Err(Error::Manifest("invalid panel id or title".into()));
    }
    validate_ui_node(&panel.view)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusItemDescriptor {
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    pub alignment: StatusAlignment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

pub fn validate_status_item(
    item: &StatusItemDescriptor,
    granted: Option<&BTreeSet<String>>,
) -> Result<(), Error> {
    if let Some(perms) = granted {
        require_capability(perms, CAP_UI_RENDER)?;
    }
    if item.id.is_empty()
        || item.id.len() > 64
        || item.text.trim().is_empty()
        || item.text.len() > 128
        || contains_unsafe_markup(&item.text)
    {
        return Err(Error::Manifest("invalid status item".into()));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SettingsFormField {
    pub key: String,
    pub kind: SettingKind,
    pub value: serde_json::Value,
    pub default: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

pub fn validate_setting_value(spec: &SettingSpec, value: &serde_json::Value) -> Result<(), Error> {
    match spec.kind {
        SettingKind::Bool => {
            if !value.is_boolean() {
                return Err(Error::Resource("expected bool setting".into()));
            }
        }
        SettingKind::Int => {
            let Some(n) = value.as_i64() else {
                return Err(Error::Resource("expected integer setting".into()));
            };
            if spec.min.is_some_and(|min| n < min) || spec.max.is_some_and(|max| n > max) {
                return Err(Error::Resource("integer setting out of range".into()));
            }
        }
        SettingKind::Str => {
            let Some(s) = value.as_str() else {
                return Err(Error::Resource("expected string setting".into()));
            };
            if s.len() > 1024 || contains_unsafe_markup(s) {
                return Err(Error::Resource("invalid string setting".into()));
            }
        }
        SettingKind::Enum => {
            let Some(s) = value.as_str() else {
                return Err(Error::Resource("expected enum string setting".into()));
            };
            if !spec.values.iter().any(|opt| opt == s) {
                return Err(Error::Resource("enum setting not in options".into()));
            }
        }
    }
    Ok(())
}

pub fn derive_settings_form(
    settings: &BTreeMap<String, SettingSpec>,
    storage: Option<&PluginStorage>,
) -> Result<Vec<SettingsFormField>, Error> {
    let mut fields = Vec::with_capacity(settings.len());
    for (key, spec) in settings {
        let mut value = spec.default.clone();
        if let Some(store) = storage {
            if let Some(raw) = store.get(&format!("settings.{key}"))? {
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if validate_setting_value(spec, &parsed).is_ok() {
                        value = parsed;
                    }
                }
            }
        }
        fields.push(SettingsFormField {
            key: key.clone(),
            kind: spec.kind,
            value,
            default: spec.default.clone(),
            description: spec.description.clone(),
            min: spec.min,
            max: spec.max,
            options: spec.values.clone(),
        });
    }
    Ok(fields)
}

pub fn validate_and_persist_setting(
    key: &str,
    spec: &SettingSpec,
    value: &serde_json::Value,
    storage: &PluginStorage,
) -> Result<(), Error> {
    validate_setting_value(spec, value)?;
    let encoded = serde_json::to_string(value).map_err(|err| Error::Resource(err.to_string()))?;
    storage.set(&format!("settings.{key}"), &encoded)
}
