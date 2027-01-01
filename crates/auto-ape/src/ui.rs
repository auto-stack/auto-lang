use crate::abi::{require_capability, PluginStorage};
use crate::pkg::{SettingKind, SettingSpec};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const UI_PANEL_POINT: &str = "ui.panel/v1";
pub const UI_STATUS_POINT: &str = "ui.status/v1";
pub const UI_SETTINGS_POINT: &str = "ui.settings/v1";
pub const UI_EDITOR_TAB_POINT: &str = "ui.editor_tab/v1";
pub const CAP_UI_RENDER: &str = "ui.render";

pub const MAX_UI_DEPTH: usize = 16;
pub const MAX_UI_NODES: usize = 256;
pub const MAX_UI_BYTES: usize = 32 * 1024;
pub const MAX_TABLE_COLUMNS: usize = 32;
pub const MAX_TABLE_ROWS: usize = 200;
pub const MAX_TABLE_CELL_BYTES: usize = 512;
pub const MAX_EDITOR_TAB_VIEW_BYTES: usize = 512 * 1024;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    ScaleDown,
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
    Table {
        id: String,
        columns: Vec<TableColumn>,
        #[serde(default)]
        rows: Vec<TableRow>,
        total_rows: usize,
        #[serde(default)]
        offset: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row_action: Option<String>,
    },
    Image {
        asset_handle: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<u32>,
        #[serde(default)]
        fit: ImageFit,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alt: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableColumn {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_hint: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableCell {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableRow {
    pub row_id: String,
    pub cells: Vec<TableCell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_line_b: Option<usize>,
}

pub(crate) fn contains_unsafe_markup(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("<script") || lower.contains("javascript:")
}

pub fn validate_ui_node(node: &UiNode) -> Result<usize, Error> {
    validate_ui_node_inner(node, 1, 0)
}

pub fn validate_ui_view_bytes(node: &UiNode, max_bytes: usize) -> Result<usize, Error> {
    validate_ui_node(node)?;
    let encoded = serde_json::to_vec(node).map_err(|err| Error::Resource(err.to_string()))?;
    if encoded.len() > max_bytes {
        return Err(Error::Budget("ui tree bytes"));
    }
    Ok(encoded.len())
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
        UiNode::Table {
            id,
            columns,
            rows,
            total_rows,
            offset,
            row_action,
        } => {
            if id.is_empty() || id.len() > 64 || contains_unsafe_markup(id) {
                return Err(Error::Resource("invalid ui table id".into()));
            }
            if columns.is_empty() {
                return Err(Error::Resource("ui table requires at least one column".into()));
            }
            if columns.len() > MAX_TABLE_COLUMNS {
                return Err(Error::Budget("ui table columns"));
            }
            let mut col_ids = BTreeSet::new();
            for col in columns {
                if col.id.is_empty()
                    || col.id.len() > 64
                    || col.title.trim().is_empty()
                    || col.title.len() > 128
                    || contains_unsafe_markup(&col.id)
                    || contains_unsafe_markup(&col.title)
                    || col.width_hint.is_some_and(|w| w > 4096)
                {
                    return Err(Error::Resource("invalid ui table column".into()));
                }
                if !col_ids.insert(col.id.as_str()) {
                    return Err(Error::Resource("duplicate ui table column id".into()));
                }
            }
            if rows.len() > MAX_TABLE_ROWS {
                return Err(Error::Budget("ui table rows"));
            }
            if offset
                .checked_add(rows.len())
                .is_none_or(|end| end > *total_rows)
            {
                return Err(Error::Resource("ui table offset exceeds total_rows".into()));
            }
            if let Some(action) = row_action {
                if action.is_empty() || action.len() > 128 || contains_unsafe_markup(action) {
                    return Err(Error::Resource("invalid ui table row_action".into()));
                }
            }
            for row in rows {
                if row.row_id.is_empty()
                    || row.row_id.len() > 64
                    || contains_unsafe_markup(&row.row_id)
                {
                    return Err(Error::Resource("invalid ui table row_id".into()));
                }
                if row.cells.len() != columns.len() {
                    return Err(Error::Resource("ui table row cell count mismatch".into()));
                }
                for cell in &row.cells {
                    if cell.text.len() > MAX_TABLE_CELL_BYTES {
                        return Err(Error::Budget("ui table cell bytes"));
                    }
                    if contains_unsafe_markup(&cell.text) {
                        return Err(Error::Resource("unsafe ui table cell".into()));
                    }
                    if let Some(tone) = &cell.tone {
                        if tone.is_empty()
                            || tone.len() > 32
                            || contains_unsafe_markup(tone)
                            || !crate::store::valid_key(tone)
                        {
                            return Err(Error::Resource("invalid ui table cell tone".into()));
                        }
                    }
                }
            }
        }
        UiNode::Image {
            asset_handle,
            width,
            height,
            alt,
            ..
        } => {
            if !valid_image_asset_handle(asset_handle) {
                return Err(Error::Resource(
                    "invalid ui image asset_handle (only opaque handles or /api/preview/asset/<token> allowed)".into(),
                ));
            }
            if width.is_some_and(|w| w == 0 || w > 16_384)
                || height.is_some_and(|h| h == 0 || h > 16_384)
            {
                return Err(Error::Resource("invalid ui image dimensions".into()));
            }
            if let Some(alt_text) = alt {
                if alt_text.len() > 256 || contains_unsafe_markup(alt_text) {
                    return Err(Error::Resource("unsafe or oversized ui image alt".into()));
                }
            }
        }
    }
    Ok(total)
}

fn valid_image_asset_handle(handle: &str) -> bool {
    if handle.is_empty()
        || handle.len() > 160
        || handle == "."
        || handle.starts_with('.')
        || handle.starts_with(':')
        || handle.ends_with(':')
        || handle.contains("..")
        || contains_unsafe_markup(handle)
        || handle
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return false;
    }
    let lower = handle.to_ascii_lowercase();
    for scheme in [
        "http:",
        "https:",
        "file:",
        "ftp:",
        "ws:",
        "wss:",
        "data:",
        "blob:",
        "vbscript:",
        "javascript:",
        "about:",
        "chrome:",
        "tauri:",
        "filesystem:",
        "mailto:",
        "tel:",
    ] {
        if lower.starts_with(scheme) {
            return false;
        }
    }
    if let Some(token) = handle.strip_prefix("/api/preview/asset/") {
        return !token.is_empty()
            && token != "."
            && !token.starts_with('.')
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    }
    handle
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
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
