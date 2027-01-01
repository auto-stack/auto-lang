//! `diff.filter/v1` and `diff.provider/v1` contracts, admission, and bounded
//! execution/fallback pipeline (PLAN-1239 / Wave VI-A1 supply pack 供②③).

use crate::{Error, Payload};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[cfg(feature = "av")]
use std::sync::atomic::{AtomicBool, Ordering};

pub const DIFF_FILTER_POINT: &str = "diff.filter/v1";
pub const DIFF_PROVIDER_POINT: &str = "diff.provider/v1";
pub const DIFF_FILTER_SCHEMA: &str = "ape.diff-filter/v1";

pub const MAX_DIFF_FILTER_RESOURCE_BYTES: usize = 16 * 1024;
pub const MAX_DIFF_FILTER_RULES: usize = 64;
pub const MAX_DIFF_FILTER_REGEX_BYTES: usize = 256;
pub const MAX_DIFF_FILTER_CODE_INPUT_BYTES: usize = 256 * 1024;

pub const DEFAULT_DIFF_PROVIDER_INPUT_BYTES: usize = 512 * 1024;
pub const MAX_DIFF_PROVIDER_INPUT_BYTES: usize = 1024 * 1024;
pub const MAX_DIFF_PROVIDER_LINES: usize = 32_768;
pub const MAX_DIFF_PROVIDER_LINE_BYTES: usize = 16 * 1024;
pub const MAX_DIFF_PROVIDER_DIAGNOSTICS: usize = 64;
pub const MAX_DIFF_PROVIDER_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

const REGEX_SIZE_LIMIT: usize = 256 * 1024;
const REGEX_DFA_SIZE_LIMIT: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiffFilterDocument {
    pub schema: String,
    pub rules: Vec<DiffFilterRule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DiffFilterRule {
    IgnoreLeadingTrailingWs { id: String },
    IgnoreAllWs { id: String },
    LineCommentPrefixes { id: String, prefixes: Vec<String> },
    UnimportantRegex { id: String, pattern: String },
}

impl DiffFilterRule {
    pub fn id(&self) -> &str {
        match self {
            Self::IgnoreLeadingTrailingWs { id }
            | Self::IgnoreAllWs { id }
            | Self::LineCommentPrefixes { id, .. }
            | Self::UnimportantRegex { id, .. } => id,
        }
    }
}

/// Validate and parse a declarative `diff.filter/v1` resource JSON payload.
pub fn parse_diff_filter_resource(bytes: &[u8]) -> Result<DiffFilterDocument, Error> {
    if bytes.len() > MAX_DIFF_FILTER_RESOURCE_BYTES {
        return Err(Error::Budget("diff filter bytes"));
    }
    let doc: DiffFilterDocument =
        serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    if doc.schema != DIFF_FILTER_SCHEMA {
        return Err(Error::Resource(format!(
            "unsupported diff filter schema {}",
            doc.schema
        )));
    }
    if doc.rules.len() > MAX_DIFF_FILTER_RULES {
        return Err(Error::Budget("diff filter rules"));
    }
    let mut seen_ids = BTreeSet::new();
    for rule in &doc.rules {
        let id = rule.id();
        if id.trim().is_empty() || id.len() > 64 {
            return Err(Error::Resource(format!("invalid diff filter rule id `{id}`")));
        }
        if !seen_ids.insert(id) {
            return Err(Error::Resource(format!(
                "duplicate diff filter rule id `{id}`"
            )));
        }
        match rule {
            DiffFilterRule::IgnoreLeadingTrailingWs { .. }
            | DiffFilterRule::IgnoreAllWs { .. } => {}
            DiffFilterRule::LineCommentPrefixes { id, prefixes } => {
                if prefixes.is_empty() || prefixes.len() > 16 {
                    return Err(Error::Resource(format!(
                        "diff filter rule `{id}` requires 1..=16 prefixes"
                    )));
                }
                if prefixes.iter().any(|p| p.is_empty() || p.len() > 32) {
                    return Err(Error::Resource(format!(
                        "diff filter rule `{id}` has invalid comment prefix"
                    )));
                }
            }
            DiffFilterRule::UnimportantRegex { id, pattern } => {
                if pattern.is_empty() {
                    return Err(Error::Resource(format!(
                        "diff filter rule `{id}` has empty regex pattern"
                    )));
                }
                if pattern.len() > MAX_DIFF_FILTER_REGEX_BYTES {
                    return Err(Error::Budget("diff filter regex bytes"));
                }
                RegexBuilder::new(pattern)
                    .size_limit(REGEX_SIZE_LIMIT)
                    .dfa_size_limit(REGEX_DFA_SIZE_LIMIT)
                    .build()
                    .map_err(|err| {
                        Error::Resource(format!("diff filter rule `{id}` invalid regex: {err}"))
                    })?;
            }
        }
    }
    Ok(doc)
}

/// Enforce pure-data sandbox boundaries for `diff.filter/v1` and `diff.provider/v1`.
pub fn validate_diff_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != DIFF_FILTER_POINT && point != DIFF_PROVIDER_POINT {
        return Ok(());
    }
    if permissions
        .iter()
        .any(|p| p.starts_with("fs.") || p.starts_with("net."))
    {
        return Err(Error::Permission(
            "diff extension points forbid fs.* and net.* capabilities".into(),
        ));
    }
    if point == DIFF_PROVIDER_POINT {
        match payload {
            Payload::Abc => {
                if !permissions.iter().any(|p| p == "code.abc") {
                    return Err(Error::Permission(
                        "diff.provider/v1 abc payload requires code.abc permission".into(),
                    ));
                }
            }
            Payload::Source => {}
            Payload::Resource | Payload::TreesitterQuery | Payload::NativeCdylib => {
                return Err(Error::Compatibility(
                    "diff.provider/v1 supports abc or first-party source payload".into(),
                ));
            }
        }
    } else if point == DIFF_FILTER_POINT {
        match payload {
            Payload::Abc => {
                if !permissions.iter().any(|p| p == "code.abc") {
                    return Err(Error::Permission(
                        "diff.filter/v1 abc payload requires code.abc permission".into(),
                    ));
                }
            }
            Payload::Resource | Payload::Source => {}
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                return Err(Error::Compatibility(
                    "diff.filter/v1 does not support treesitter_query or native_cdylib payload"
                        .into(),
                ));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiffProviderInput {
    pub path_a: String,
    pub path_b: String,
    pub text_a: String,
    pub text_b: String,
    #[serde(default)]
    pub settings: serde_json::Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableDiffRowStatus {
    Same,
    Added,
    Deleted,
    Modified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructuredTableRow {
    pub row_id: String,
    pub status: TableDiffRowStatus,
    pub cells: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed_cells: Vec<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_line_a: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_line_b: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DiffProviderOutput {
    CanonicalLines {
        lines_a: Vec<String>,
        lines_b: Vec<String>,
        orig_line_a: Vec<usize>,
        orig_line_b: Vec<usize>,
        #[serde(default)]
        unimportant_lines_a: Vec<usize>,
        #[serde(default)]
        unimportant_lines_b: Vec<usize>,
        #[serde(default)]
        diagnostics: Vec<String>,
    },
    StructuredTable {
        columns: Vec<crate::ui::TableColumn>,
        rows: Vec<StructuredTableRow>,
        #[serde(default)]
        diagnostics: Vec<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffFilterCodeOutput {
    #[serde(default)]
    pub unimportant_lines_a: Vec<usize>,
    #[serde(default)]
    pub unimportant_lines_b: Vec<usize>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffFallbackNotice {
    pub degraded: bool,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String>,
}

impl DiffFallbackNotice {
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        plugin_id: Option<&str>,
    ) -> Self {
        Self {
            degraded: true,
            code: code.into(),
            message: message.into(),
            plugin_id: plugin_id.map(str::to_string),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffProviderConfig {
    pub max_input_bytes: usize,
    pub max_steps: u64,
    pub max_frames: usize,
    pub max_slot_bytes: usize,
    pub wall_ms: u64,
}

impl Default for DiffProviderConfig {
    fn default() -> Self {
        Self {
            max_input_bytes: DEFAULT_DIFF_PROVIDER_INPUT_BYTES,
            max_steps: 500_000,
            max_frames: 32,
            max_slot_bytes: 2 * 1024 * 1024,
            wall_ms: 150,
        }
    }
}

impl DiffProviderConfig {
    pub fn clamped_max_input_bytes(&self) -> usize {
        self.max_input_bytes.clamp(1, MAX_DIFF_PROVIDER_INPUT_BYTES)
    }
}

/// Validate structural and size invariants on a `diff.provider/v1` output payload.
pub fn validate_diff_provider_output(out: &DiffProviderOutput) -> Result<(), Error> {
    match out {
        DiffProviderOutput::CanonicalLines {
            lines_a,
            lines_b,
            orig_line_a,
            orig_line_b,
            unimportant_lines_a,
            unimportant_lines_b,
            diagnostics,
        } => {
            if lines_a.len() != orig_line_a.len() || lines_b.len() != orig_line_b.len() {
                return Err(Error::Result);
            }
            if lines_a.len() > MAX_DIFF_PROVIDER_LINES || lines_b.len() > MAX_DIFF_PROVIDER_LINES {
                return Err(Error::Budget("diff provider lines"));
            }
            for line in lines_a.iter().chain(lines_b.iter()) {
                if line.len() > MAX_DIFF_PROVIDER_LINE_BYTES {
                    return Err(Error::Budget("diff provider line bytes"));
                }
            }
            if unimportant_lines_a.iter().any(|&idx| idx >= lines_a.len())
                || unimportant_lines_b.iter().any(|&idx| idx >= lines_b.len())
            {
                return Err(Error::Result);
            }
            if diagnostics.len() > MAX_DIFF_PROVIDER_DIAGNOSTICS {
                return Err(Error::Budget("diff provider diagnostics"));
            }
            for diag in diagnostics {
                if diag.len() > 512 {
                    return Err(Error::Budget("diff provider diagnostic bytes"));
                }
            }
            Ok(())
        }
        DiffProviderOutput::StructuredTable {
            columns,
            rows,
            diagnostics,
        } => {
            if columns.is_empty() {
                return Err(Error::Result);
            }
            if columns.len() > crate::ui::MAX_TABLE_COLUMNS {
                return Err(Error::Budget("ui table columns"));
            }
            let mut col_ids = BTreeSet::new();
            for col in columns {
                if col.id.is_empty()
                    || col.id.len() > 64
                    || col.title.trim().is_empty()
                    || col.title.len() > 128
                    || crate::ui::contains_unsafe_markup(&col.id)
                    || crate::ui::contains_unsafe_markup(&col.title)
                {
                    return Err(Error::Result);
                }
                if !col_ids.insert(col.id.as_str()) {
                    return Err(Error::Result);
                }
            }
            if rows.len() > MAX_DIFF_PROVIDER_LINES {
                return Err(Error::Budget("diff provider lines"));
            }
            for row in rows {
                if row.row_id.is_empty()
                    || row.row_id.len() > 64
                    || crate::ui::contains_unsafe_markup(&row.row_id)
                    || row.cells.len() != columns.len()
                    || (!row.changed_cells.is_empty() && row.changed_cells.len() != columns.len())
                {
                    return Err(Error::Result);
                }
                for cell in &row.cells {
                    if cell.len() > crate::ui::MAX_TABLE_CELL_BYTES {
                        return Err(Error::Budget("ui table cell bytes"));
                    }
                    if crate::ui::contains_unsafe_markup(cell) {
                        return Err(Error::Result);
                    }
                }
            }
            if diagnostics.len() > MAX_DIFF_PROVIDER_DIAGNOSTICS {
                return Err(Error::Budget("diff provider diagnostics"));
            }
            for diag in diagnostics {
                if diag.len() > 512 {
                    return Err(Error::Budget("diff provider diagnostic bytes"));
                }
            }
            Ok(())
        }
    }
}

/// Project a validated `StructuredTable` viewport slice into `UiNode::Table`.
pub fn structured_table_to_ui_node(
    id: &str,
    columns: &[crate::ui::TableColumn],
    rows: &[StructuredTableRow],
    offset: usize,
    limit: usize,
    row_action: Option<&str>,
) -> Result<crate::ui::UiNode, Error> {
    let total_rows = rows.len();
    let clamped_offset = offset.min(total_rows);
    let end = clamped_offset
        .saturating_add(limit.min(crate::ui::MAX_TABLE_ROWS))
        .min(total_rows);
    let view_rows = rows[clamped_offset..end]
        .iter()
        .map(|row| {
            let status_tone = match row.status {
                TableDiffRowStatus::Same => None,
                TableDiffRowStatus::Added => Some("added"),
                TableDiffRowStatus::Deleted => Some("deleted"),
                TableDiffRowStatus::Modified => Some("modified"),
            };
            let cells = row
                .cells
                .iter()
                .enumerate()
                .map(|(idx, text)| {
                    let cell_changed = row.changed_cells.get(idx).copied().unwrap_or(false);
                    let tone = if cell_changed {
                        Some("modified".to_string())
                    } else {
                        status_tone.map(str::to_string)
                    };
                    crate::ui::TableCell {
                        text: text.clone(),
                        tone,
                    }
                })
                .collect();
            crate::ui::TableRow {
                row_id: row.row_id.clone(),
                cells,
                source_line: row.orig_line_a,
                source_line_b: row.orig_line_b,
            }
        })
        .collect();
    let node = crate::ui::UiNode::Table {
        id: id.to_string(),
        columns: columns.to_vec(),
        rows: view_rows,
        total_rows,
        offset: clamped_offset,
        row_action: row_action.map(str::to_string),
    };
    crate::ui::validate_ui_node(&node)?;
    Ok(node)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffProviderRunOutcome {
    Ok(DiffProviderOutput),
    Fallback(DiffFallbackNotice),
}

#[cfg(feature = "av")]
pub struct DiffProviderRunner(crate::av::TextStrCodeProvider);

#[cfg(feature = "av")]
impl DiffProviderRunner {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let code = match payload {
            Payload::Source => {
                let abc = crate::av::compile_text_str_abc(bytes)?;
                crate::av::TextStrCodeProvider::load(&abc)?
            }
            Payload::Abc => crate::av::TextStrCodeProvider::load(bytes)?,
            _ => {
                return Err(Error::Compatibility(
                    "diff.provider/v1 supports abc or first-party source payload".into(),
                ));
            }
        };
        Ok(Self(code))
    }

    pub fn run_with_cancel(
        &self,
        plugin_id: &str,
        input: &DiffProviderInput,
        cfg: &DiffProviderConfig,
        cancel: &AtomicBool,
    ) -> DiffProviderRunOutcome {
        let limit = cfg.clamped_max_input_bytes();
        if input.text_a.len() > limit || input.text_b.len() > limit {
            return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                "input_too_large",
                format!(
                    "diff.provider/v1 input exceeds {limit} bytes (a={}, b={}); falling back to native text diff",
                    input.text_a.len(),
                    input.text_b.len()
                ),
                Some(plugin_id),
            ));
        }
        if cancel.load(Ordering::Relaxed) {
            return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                "av_cancelled",
                "diff.provider/v1 execution cancelled",
                Some(plugin_id),
            ));
        }
        let Ok(payload_json) = serde_json::to_string(input) else {
            return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                "invalid_input",
                "failed to serialize diff.provider/v1 input",
                Some(plugin_id),
            ));
        };
        let limits = ace_av_core::av::ExecLimits {
            max_steps: cfg.max_steps,
            max_frames: cfg.max_frames,
            max_slot_bytes: cfg.max_slot_bytes,
            max_trace_bytes: 0,
            wall: std::time::Duration::from_millis(cfg.wall_ms.max(1)),
            ..ace_av_core::av::ExecLimits::default()
        };
        let raw = match self.0.call_with_cancel(&payload_json, &limits, cancel) {
            Ok(s) => s,
            Err(Error::Cancelled) => {
                return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                    "av_cancelled",
                    "diff.provider/v1 execution cancelled",
                    Some(plugin_id),
                ));
            }
            Err(Error::Budget(kind)) => {
                return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                    "av_budget",
                    format!("diff.provider/v1 exceeded budget ({kind}); falling back to native text diff"),
                    Some(plugin_id),
                ));
            }
            Err(err) => {
                return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                    "av_trap",
                    format!("diff.provider/v1 execution failed ({err}); falling back to native text diff"),
                    Some(plugin_id),
                ));
            }
        };
        if raw.len() > MAX_DIFF_PROVIDER_OUTPUT_BYTES {
            return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                "invalid_output",
                "diff.provider/v1 output exceeded byte limit",
                Some(plugin_id),
            ));
        }
        let parsed: DiffProviderOutput = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(err) => {
                return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                    "invalid_output",
                    format!("diff.provider/v1 returned invalid JSON: {err}"),
                    Some(plugin_id),
                ));
            }
        };
        if let Err(err) = validate_diff_provider_output(&parsed) {
            let code = match err {
                Error::Compatibility(_) => "unsupported_mode",
                _ => "invalid_output",
            };
            return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                code,
                format!("diff.provider/v1 output rejected ({err})"),
                Some(plugin_id),
            ));
        }
        if let DiffProviderOutput::CanonicalLines { diagnostics, .. } = &parsed {
            if !diagnostics.is_empty() {
                return DiffProviderRunOutcome::Fallback(DiffFallbackNotice::new(
                    "provider_diagnostic",
                    diagnostics.join("; "),
                    Some(plugin_id),
                ));
            }
        }
        DiffProviderRunOutcome::Ok(parsed)
    }
}

#[cfg(feature = "av")]
pub struct DiffFilterCodeRunner(crate::av::TextStrCodeProvider);

#[cfg(feature = "av")]
impl DiffFilterCodeRunner {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let code = match payload {
            Payload::Source => {
                let abc = crate::av::compile_text_str_abc(bytes)?;
                crate::av::TextStrCodeProvider::load(&abc)?
            }
            Payload::Abc => crate::av::TextStrCodeProvider::load(bytes)?,
            _ => {
                return Err(Error::Compatibility(
                    "diff.filter/v1 code runner requires abc or source payload".into(),
                ));
            }
        };
        Ok(Self(code))
    }

    pub fn run_with_cancel(
        &self,
        input: &DiffProviderInput,
        line_count_a: usize,
        line_count_b: usize,
        cancel: &AtomicBool,
    ) -> Result<DiffFilterCodeOutput, Error> {
        if input.text_a.len() > MAX_DIFF_FILTER_CODE_INPUT_BYTES
            || input.text_b.len() > MAX_DIFF_FILTER_CODE_INPUT_BYTES
        {
            return Err(Error::Budget("diff filter code input bytes"));
        }
        let payload_json =
            serde_json::to_string(input).map_err(|err| Error::Resource(err.to_string()))?;
        let limits = ace_av_core::av::ExecLimits {
            max_steps: 250_000,
            max_frames: 32,
            max_slot_bytes: 1024 * 1024,
            max_trace_bytes: 0,
            wall: std::time::Duration::from_millis(50),
            ..ace_av_core::av::ExecLimits::default()
        };
        let raw = self.0.call_with_cancel(&payload_json, &limits, cancel)?;
        if raw.len() > MAX_DIFF_PROVIDER_OUTPUT_BYTES {
            return Err(Error::Budget("diff filter code output bytes"));
        }
        let out: DiffFilterCodeOutput =
            serde_json::from_str(&raw).map_err(|_| Error::Result)?;
        if out.unimportant_lines_a.iter().any(|&i| i >= line_count_a)
            || out.unimportant_lines_b.iter().any(|&i| i >= line_count_b)
        {
            return Err(Error::Result);
        }
        Ok(out)
    }
}
