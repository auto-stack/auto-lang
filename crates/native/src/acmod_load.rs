//! PLAN-1097 T-02: receipt-bound loading of a loadable module (`ac.mod/1`).
//!
//! The receipt IS the module's identity. A host never resolves an export by
//! guesswork: it reads the receipt, checks the module bytes against the
//! receipt's fingerprint and the PE export table against the symbols the
//! receipt names, and only then loads. Every disagreement is the one named
//! rejection `acmod.module.mismatch` (an import outside the frozen link set
//! is `acmod.module.import`) — raised BEFORE any entry is called, so a
//! mismatched module never produces a UI effect.
//!
//! The PE image is untrusted input: every count and address read from it is
//! bounded by the bytes actually present, so a corrupt or crafted image is a
//! named rejection and never an allocation or an out-of-bounds read.
//!
//! What this module does NOT do: dispatch an event, own an instance or
//! release a state root. Those are the host backend's duties (PLAN-1161).

use crate::{acmod, MnError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// PLAN-1165 B-3: symbols no module of this lane may import. A failure
/// exit that ends the host process (`ExitProcess`) or a runtime abort
/// would kill an in-process host instead of returning a status.
pub const FORBIDDEN_IMPORTS: &[&str] = &["ExitProcess", "mn_exit", "mn_coll_abort"];

/// The only DLLs a loadable module may import (the frozen link set:
/// `link_dll` links kernel32 + bcrypt and nothing else).
pub const IMPORT_ALLOWLIST: [&str; 2] = ["KERNEL32.dll", "BCRYPT.dll"];

/// Cells are the module's own data exports (one module copy per instance).
pub const STATE_MODE_MODULE: &str = "module";
/// PLAN-1165: cells live in a caller-owned state root and are read back
/// through per-field entries; one module serves many roots.
pub const STATE_MODE_ROOT: &str = "root";

/// The PE format's own ceiling for sections.
const MAX_SECTIONS: usize = 96;

pub fn mismatch(what: impl Into<String>) -> MnError {
    MnError::Unsupported("acmod.module.mismatch", what.into())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// PLAN-1165: the state root a `root`-mode receipt declares. The size and
/// alignment are all the host needs; the entries name the two state
/// exports.
#[derive(Clone, Debug)]
pub struct StateRoot {
    pub abi: String,
    pub size: u32,
    pub align: u32,
    pub size_entry: String,
    pub open_entry: String,
    pub release_entry: String,
    pub wave2_checkpoint: Option<String>,
}

/// PLAN-1172: the host binding a receipt declares. Present only for a
/// module whose code touches a host service; the table's shape and the
/// suspend word travel with it so a host refuses what it cannot serve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostBinding {
    pub bind_entry: String,
    pub table_abi: String,
    pub suspend_status: i32,
    /// The services the code calls: symbol, signature id, capability.
    pub services: Vec<crate::acmod_host::HostServiceReceipt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneReadKind {
    Int,
    Float,
    Bool,
    Text,
}

impl SceneReadKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Text => "str",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        match name {
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "bool" => Some(Self::Bool),
            "str" => Some(Self::Text),
            _ => None,
        }
    }
}

/// An authored property evaluated from the current root by machine code.
#[derive(Clone, Debug)]
pub struct SceneRead {
    pub row: String,
    pub attr: String,
    pub axis: Option<usize>,
    pub kind: SceneReadKind,
    pub symbol: String,
}

/// PLAN-1190: one field of a handler's binary-wire `Record` parameter schema.
#[derive(Clone, Debug)]
pub struct RecordParamLeafReceipt {
    pub name: String,
    pub is_str: bool,
    pub type_name: String,
    pub width: u32,
}

#[derive(Clone, Debug)]
pub enum RecordParamFieldKindReceipt {
    Scalar { type_name: String, width: u32 },
    Str,
    ListScalar { elem_type: String, elem_width: u32 },
    ListStr,
    ListRecord { elem_fields: Vec<RecordParamLeafReceipt> },
}

#[derive(Clone, Debug)]
pub struct RecordParamFieldReceipt {
    pub name: String,
    pub kind: RecordParamFieldKindReceipt,
}

#[derive(Clone, Debug)]
pub struct EntryFrame {
    pub kind: acmod::AcmodEntryKind,
    pub message: Option<String>,
    pub payload: Vec<String>,
    pub params: Vec<String>,
    pub result: Vec<String>,
    pub symbol: String,
    pub record_param: Option<Vec<RecordParamFieldReceipt>>,
}

#[derive(Clone, Debug)]
pub struct CellFrame {
    pub name: String,
    pub type_name: String,
    pub width: u32,
    pub symbol: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PackageSources {
    entry: String,
    modules: BTreeMap<String, String>,
}

/// PLAN-1191 F5: the root component name and source location recorded in a
/// package-lane `ac.mod/1` receipt. Legacy receipts omit this field (`None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootComponentReceipt {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

/// PLAN-1191 / D-1104-G2-AC-02 / D-1105-G3-AC-02: a handler intentionally
/// omitted from the machine export table (e.g. `body_foreign` / `emit` or
/// unsupported payload), recorded in the receipt with its named reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbsentHandlerReceipt {
    pub msg: String,
    pub reason: String,
}

impl HostBinding {
    /// A resource constructor runs inside the module initializer.
    pub fn bind_before_init(&self) -> bool {
        self.services
            .iter()
            .any(|service| crate::acmod_host::age_service_id(&service.symbol).is_some())
    }
}

/// The parts of a `.acmod.json` receipt a loader binds to.
#[derive(Clone, Debug)]
pub struct Receipt {
    pub host: Option<HostBinding>,
    pub module_sha256: String,
    /// `"module"` (cells are module data exports) or `"root"` (cells live
    /// in the caller's state root, read back through field entries).
    pub state_mode: String,
    pub state: Option<StateRoot>,
    /// Every entry's export, in receipt order.
    pub entry_symbols: Vec<String>,
    /// If provided, the entry has a validation frame with two additional
    /// `i64` words (context, callback). Indices are entry ordinals.
    pub candidate_symbols: Vec<Option<String>>,
    pub scene_reads: Vec<SceneRead>,
    pub batch_reads: Vec<BatchRead>,
    pub graphics_hook: Option<String>,
    /// Every state cell's export, in receipt order.
    pub cell_symbols: Vec<String>,
    pub entries: Vec<EntryFrame>,
    pub cells: Vec<CellFrame>,
    pub root_component: Option<RootComponentReceipt>,
    pub absent_handlers: Vec<AbsentHandlerReceipt>,
    package: Option<PackageSources>,
    symbols: BTreeSet<String>,
}

impl Receipt {
    /// Bind the cold Wave 2 projection to the same checked evaluator order
    /// used by the native producer. Parsing alone checks only the shape.
    pub fn verify_wave2_reads(
        &self,
        program: &ace_core::source::age_package::PackageEventChecked,
    ) -> Result<(), MnError> {
        if self.scene_reads.len() != program.scene_values.len() {
            return Err(mismatch("Wave 2 scene read table length differs"));
        }
        for (index, (read, checked)) in self.scene_reads.iter().zip(&program.scene_values).enumerate() {
            if read.row != checked.row
                || read.attr != checked.attr
                || read.axis != checked.axis
                || read.kind != crate::acmod::scene_read_kind(checked.ty)
                || read.symbol != crate::acmod_state::scene_read_symbol(index)
            {
                return Err(mismatch(format!("invalid Wave 2 scene read {index}")));
            }
        }
        if self.batch_reads.len() != program.batch_values.len() {
            return Err(mismatch("Wave 2 batch read table length differs"));
        }
        for (index, (read, checked)) in self.batch_reads.iter().zip(&program.batch_values).enumerate() {
            if read.ordinal as usize != index
                || read.row != checked.row
                || read.attr != checked.attr
                || read.width != checked.width
                || read.symbol != crate::acmod_state::batch_read_symbol(index)
            {
                return Err(mismatch(format!("invalid Wave 2 batch read {index}")));
            }
        }
        Ok(())
    }

    /// Every symbol the module must export: the entries and the cells.
    pub fn symbols(&self) -> &BTreeSet<String> {
        &self.symbols
    }

    /// PLAN-1191 F5: confirm the receipt's recorded root component identity
    /// and source span against the entry module source.
    ///
    /// Legacy-receipt contract:
    /// - A legacy receipt (`root_component == None`) passes when `expected_name`
    ///   is `None` (caller did not ask for explicit root verification), and is
    ///   rejected by name when `expected_name` is `Some(...)`.
    /// - A receipt carrying `root_component` must match `expected_name` (when
    ///   given) AND its `start..end` / `(line, col)` must match an actual
    ///   `node <name>` / `widget <name>` header in `entry_source`.
    pub fn verify_root_component(
        &self,
        expected_name: Option<&str>,
        entry_source: &str,
    ) -> Result<(), MnError> {
        let Some(root) = &self.root_component else {
            if let Some(want) = expected_name {
                return Err(mismatch(format!(
                    "legacy receipt has no `root_component`; cannot confirm root `{want}`"
                )));
            }
            return Ok(());
        };
        if let Some(want) = expected_name {
            if root.name != want {
                return Err(mismatch(format!(
                    "receipt `root_component.name` is `{}`, expected `{want}`",
                    root.name
                )));
            }
        }
        if root.start >= root.end
            || root.end > entry_source.len()
            || !entry_source.is_char_boundary(root.start)
            || !entry_source.is_char_boundary(root.end)
        {
            return Err(mismatch(format!(
                "receipt `root_component.span` {}..{} is out of bounds for entry source ({} bytes)",
                root.start,
                root.end,
                entry_source.len()
            )));
        }
        let slice = &entry_source[root.start..root.end];
        let mut parts = slice.split_whitespace();
        let head_ok = match (parts.next(), parts.next(), parts.next()) {
            (Some("node" | "widget"), Some(name), None) => name == root.name,
            _ => false,
        };
        if !head_ok {
            return Err(mismatch(format!(
                "receipt `root_component.span` {}..{} (`{}`) does not match component header `{}`",
                root.start, root.end, slice, root.name
            )));
        }
        let (actual_line, actual_col) =
            ace_core::source::age_component::line_col_at(entry_source, root.start);
        if (actual_line, actual_col) != (root.line, root.col) {
            return Err(mismatch(format!(
                "receipt `root_component.span` location {}:{} disagrees with entry source {}:{}",
                root.line, root.col, actual_line, actual_col
            )));
        }
        Ok(())
    }

    /// Verify both package source hashes and the selected root component
    /// identity (name + source span) against the entry module.
    pub fn verify_package_root(
        &self,
        entry: &str,
        expected_node: Option<&str>,
        sources: &[(String, &str)],
    ) -> Result<(), MnError> {
        self.verify_package_sources(entry, sources)?;
        let entry_source = sources
            .iter()
            .find(|(key, _)| key == entry)
            .map(|(_, src)| *src)
            .ok_or_else(|| mismatch(format!("missing entry module source `{entry}`")))?;
        self.verify_root_component(expected_node, entry_source)
    }

    /// Verify the actual authored modules before loading a prebuilt product.
    pub fn verify_package_sources(
        &self,
        entry: &str,
        sources: &[(String, &str)],
    ) -> Result<(), MnError> {
        let package = self
            .package
            .as_ref()
            .ok_or_else(|| mismatch("receipt has no package source manifest"))?;
        if package.entry != entry || package.modules.len() != sources.len() {
            return Err(mismatch(format!("unexpected package graph for {entry}")));
        }
        let mut seen = BTreeSet::new();
        for (key, source) in sources {
            if !seen.insert(key)
                || package
                    .modules
                    .get(key)
                    .is_none_or(|expected| *expected != sha256_hex(source.as_bytes()))
            {
                return Err(mismatch(format!("package source differs for {key}")));
            }
        }
        Ok(())
    }
}

fn row_field<'a>(
    row: &'a serde_json::Value,
    list: &str,
    field: &str,
) -> Result<&'a serde_json::Value, MnError> {
    row.get(field)
        .ok_or_else(|| mismatch(format!("receipt `{list}[].{field}` is missing")))
}

fn string_list(
    row: &serde_json::Value,
    list: &str,
    field: &str,
    carriers: bool,
) -> Result<Vec<String>, MnError> {
    let items = row_field(row, list, field)?
        .as_array()
        .ok_or_else(|| mismatch(format!("receipt `{list}[].{field}` is not an array")))?;
    items
        .iter()
        .map(|item| {
            let text = item.as_str().ok_or_else(|| {
                mismatch(format!("receipt `{list}[].{field}` holds a non-string"))
            })?;
            if carriers && !matches!(text, "i32" | "i64") {
                return Err(mismatch(format!(
                    "receipt `{list}[].{field}` names carrier `{text}`, not a machine word"
                )));
            }
            Ok(text.to_string())
        })
        .collect()
}

/// Parse a receipt and check it is COMPLETE: every key the loader or a host
/// dispatch relies on is present and well-typed, ordinals are 0..n in
/// order, and no symbol is named twice. A receipt of another ABI or state
/// mode is a mismatch, never a best-effort read.
pub fn parse_receipt(json: &str) -> Result<Receipt, MnError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| mismatch(format!("receipt is not JSON: {e}")))?;
    let abi = value.get("abi").and_then(|v| v.as_str()).unwrap_or("");
    if abi != acmod::ACMOD_ABI {
        return Err(mismatch(format!(
            "receipt abi `{abi}` is not `{}`",
            acmod::ACMOD_ABI
        )));
    }
    let module = value
        .get("module")
        .ok_or_else(|| mismatch("receipt `module` is missing"))?;
    let module_sha256 = row_field(module, "module", "sha256")?
        .as_str()
        .unwrap_or("")
        .to_ascii_lowercase();
    if module_sha256.len() != 64 || !module_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(mismatch(
            "receipt `module.sha256` is not a SHA-256 hex digest",
        ));
    }
    let state_mode = row_field(module, "module", "state_mode")?
        .as_str()
        .unwrap_or("")
        .to_string();
    if state_mode != STATE_MODE_MODULE && state_mode != STATE_MODE_ROOT {
        return Err(mismatch(format!(
            "receipt state mode `{state_mode}` is neither `{STATE_MODE_MODULE}` nor `{STATE_MODE_ROOT}`"
        )));
    }
    let root = if state_mode == STATE_MODE_ROOT {
        let state = value
            .get("state")
            .ok_or_else(|| mismatch("receipt `state` is missing in root mode"))?;
        let abi = row_field(state, "state", "abi")?.as_str().unwrap_or("");
        if abi != crate::acmod_state::STATE_ABI {
            return Err(mismatch(format!(
                "receipt `state.abi` `{abi}` is not `{}`",
                crate::acmod_state::STATE_ABI
            )));
        }
        let size = row_field(state, "state", "size")?.as_u64().unwrap_or(0);
        let align = row_field(state, "state", "align")?.as_u64().unwrap_or(0);
        if size == 0 || !(align == 8 || align == 4) {
            return Err(mismatch("receipt `state.size`/`state.align` is invalid"));
        }
        Some(StateRoot {
            abi: abi.to_string(),
            size: size as u32,
            align: align as u32,
            size_entry: row_field(state, "state", "size_entry")?
                .as_str()
                .unwrap_or("")
                .to_string(),
            open_entry: row_field(state, "state", "open_entry")?
                .as_str()
                .unwrap_or("")
                .to_string(),
            release_entry: row_field(state, "state", "release_entry")?
                .as_str()
                .unwrap_or("")
                .to_string(),
            wave2_checkpoint: value
                .get("wave2_checkpoint")
                .map(|symbol| {
                    if symbol.as_str() == Some(crate::acmod_state::WAVE2_CHECKPOINT_SYMBOL) {
                        Ok(crate::acmod_state::WAVE2_CHECKPOINT_SYMBOL.into())
                    } else {
                        Err(mismatch("invalid Wave 2 checkpoint export"))
                    }
                })
                .transpose()?,
        })
    } else {
        None
    };
    let rows = |key: &str| -> Result<&Vec<serde_json::Value>, MnError> {
        value
            .get(key)
            .and_then(|v| v.as_array())
            .ok_or_else(|| mismatch(format!("receipt `{key}` is missing")))
    };
    let entries = rows("entries")?;
    if entries.is_empty() {
        return Err(mismatch("receipt names no entry"));
    }
    let mut entry_symbols = Vec::with_capacity(entries.len());
    let mut candidate_symbols = Vec::with_capacity(entries.len());
    let mut entry_frames = Vec::with_capacity(entries.len());
    let mut thunk_symbols = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let list = "entries";
        if row_field(entry, list, "ordinal")?.as_u64() != Some(index as u64) {
            return Err(mismatch(format!(
                "receipt `entries[{index}].ordinal` is not `{index}`"
            )));
        }
        let kind = row_field(entry, list, "kind")?.as_str().unwrap_or("");
        let frame_kind = match kind {
            "init" => acmod::AcmodEntryKind::Init,
            "seed" => acmod::AcmodEntryKind::Seed,
            "handler" => acmod::AcmodEntryKind::Handler,
            "text" => acmod::AcmodEntryKind::Text,
            _ => {
                return Err(mismatch(format!(
                    "receipt `entries[{index}].kind` is `{kind}`, not an entry kind"
                )))
            }
        };
        for field in ["def_id", "symbol"] {
            if row_field(entry, list, field)?
                .as_str()
                .is_none_or(str::is_empty)
            {
                return Err(mismatch(format!(
                    "receipt `entries[{index}].{field}` is missing"
                )));
            }
        }
        let msg = row_field(entry, list, "msg")?;
        if !msg.is_null() && msg.as_str().is_none() {
            return Err(mismatch(format!(
                "receipt `entries[{index}].msg` is neither a string nor null"
            )));
        }
        // A text leaf reaches its host through a thunk; the other kinds
        // have none (`null` or absent).
        let thunk = entry.get("thunk").and_then(|v| v.as_str()).unwrap_or("");
        match (kind, thunk.is_empty()) {
            ("text", true) => {
                return Err(mismatch(format!(
                    "receipt `entries[{index}].thunk` is missing for a text leaf"
                )))
            }
            ("text", false) => {
                if !thunk_symbols.insert(thunk.to_string()) {
                    return Err(mismatch(format!(
                        "receipt names thunk `{thunk}` more than once"
                    )));
                }
            }
            (_, false) => {
                return Err(mismatch(format!(
                    "receipt `entries[{index}].thunk` is set on a `{kind}` entry"
                )))
            }
            (_, true) => {}
        }
        let payload = string_list(entry, list, "payload", false)?;
        let params = string_list(entry, list, "params", true)?;
        let result = string_list(entry, list, "result", true)?;
        // PLAN-1165: in root mode every entry frame leads with the state
        // word; a receipt that says otherwise is refused before any machine
        // code runs.
        if state_mode == STATE_MODE_ROOT
            && entry["params"].as_array().and_then(|p| p.first())
                != Some(&serde_json::Value::String("i64".to_string()))
        {
            return Err(mismatch(format!(
                "receipt `entries[{index}].params` does not lead with the state word in root mode"
            )));
        }
        let record_param = entry
            .get("record_param")
            .and_then(|v| v.as_array())
            .map(|arr| {
                let mut fields = Vec::with_capacity(arr.len());
                for item in arr {
                    let name = item["name"].as_str().unwrap_or("").to_string();
                    let kind = match item["kind"].as_str().unwrap_or("") {
                        "scalar" => RecordParamFieldKindReceipt::Scalar {
                            type_name: item["type"].as_str().unwrap_or("").to_string(),
                            width: item["width"].as_u64().unwrap_or(4) as u32,
                        },
                        "str" => RecordParamFieldKindReceipt::Str,
                        "list" => match item["elem_kind"].as_str().unwrap_or("") {
                            "scalar" => RecordParamFieldKindReceipt::ListScalar {
                                elem_type: item["elem_type"].as_str().unwrap_or("").to_string(),
                                elem_width: item["elem_width"].as_u64().unwrap_or(4) as u32,
                            },
                            "str" => RecordParamFieldKindReceipt::ListStr,
                            "record" => {
                                let sub = item["elem_fields"]
                                    .as_array()
                                    .map(|fs| {
                                        fs.iter()
                                            .map(|lf| RecordParamLeafReceipt {
                                                name: lf["name"].as_str().unwrap_or("").to_string(),
                                                is_str: lf["kind"].as_str() == Some("str"),
                                                type_name: lf["type"]
                                                    .as_str()
                                                    .unwrap_or("")
                                                    .to_string(),
                                                width: lf["width"].as_u64().unwrap_or(0) as u32,
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                RecordParamFieldKindReceipt::ListRecord { elem_fields: sub }
                            }
                            other => {
                                return Err(mismatch(format!(
                                    "receipt `entries[{index}].record_param` unknown elem_kind `{other}`"
                                )))
                            }
                        },
                        other => {
                            return Err(mismatch(format!(
                                "receipt `entries[{index}].record_param` unknown kind `{other}`"
                            )))
                        }
                    };
                    fields.push(RecordParamFieldReceipt { name, kind });
                }
                Ok(fields)
            })
            .transpose()?;
        let symbol = entry["symbol"].as_str().unwrap_or("").to_string();
        let wave2 = symbol.starts_with("acmod.w2.");
        if wave2
            && (state_mode != STATE_MODE_ROOT
                || frame_kind != acmod::AcmodEntryKind::Handler
                || symbol != crate::acmod_state::wave2_call_symbol(index as u32)
                || params != ["i64", "i64", "i32"]
                || result != ["i32"]
                || !msg.as_str().is_some_and(|name| {
                    ace_core::source::age_package::w2::matches_event_payload(name, &payload)
                }))
        {
            return Err(mismatch(format!(
                "receipt `entries[{index}]` has an invalid Wave 2 frame"
            )));
        }
        entry_symbols.push(symbol.clone());
        entry_frames.push(EntryFrame {
            kind: frame_kind,
            message: msg.as_str().map(str::to_owned),
            payload,
            params,
            result,
            symbol,
            record_param,
        });
        let candidate = entry
            .get("candidate_entry")
            .map(|symbol| {
                let name = if wave2 {
                    crate::acmod_state::wave2_candidate_symbol(index as u32)
                } else {
                    crate::acmod_state::candidate_entry_symbol(index as u32)
                };
                if kind != "handler"
                    || state_mode != STATE_MODE_ROOT
                    || symbol.as_str() != Some(name.as_str())
                    || entry["result"] != serde_json::json!(["i32"])
                {
                    return Err(mismatch(format!(
                        "receipt `entries[{index}].candidate_entry` has an invalid frame"
                    )));
                }
                Ok(name)
            })
            .transpose()?;
        if wave2 && candidate.is_none() {
            return Err(mismatch(format!(
                "receipt `entries[{index}]` has no Wave 2 candidate"
            )));
        }
        candidate_symbols.push(candidate);
    }
    let cells = rows("cells")?;
    let mut cell_symbols = Vec::with_capacity(cells.len());
    let mut cell_frames = Vec::with_capacity(cells.len());
    let mut element_symbols: Vec<String> = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        let list = "cells";
        let symbol_field = if state_mode == STATE_MODE_ROOT {
            "field_entry"
        } else {
            "symbol"
        };
        for field in ["name", "type", symbol_field] {
            if row_field(cell, list, field)?
                .as_str()
                .is_none_or(str::is_empty)
            {
                return Err(mismatch(format!(
                    "receipt `cells[{index}].{field}` is missing"
                )));
            }
        }
        // 4/8 are scalar carriers; root mode also carries the owned str
        // pair (16) and a record's byte image (a multiple of 4).
        let width = row_field(cell, list, "width")?.as_u64().unwrap_or(0);
        let width_ok = if state_mode == STATE_MODE_ROOT {
            (4..=4096).contains(&width) && width % 4 == 0
        } else {
            matches!(width, 4 | 8)
        };
        if !width_ok {
            return Err(mismatch(format!(
                "receipt `cells[{index}].width` is not a scalar carrier width"
            )));
        }
        let key = if state_mode == STATE_MODE_ROOT {
            "field_entry"
        } else {
            "symbol"
        };
        let symbol = cell[key].as_str().unwrap_or("").to_string();
        cell_symbols.push(symbol.clone());
        cell_frames.push(CellFrame {
            name: cell["name"].as_str().unwrap_or("").to_string(),
            type_name: cell["type"].as_str().unwrap_or("").to_string(),
            width: width as u32,
            symbol,
        });
        // PLAN-1167 T-02: a list cell also exports its per-element frame.
        // PLAN-1190: a record state cell also exports its serialized frame.
        if state_mode == STATE_MODE_ROOT {
            if let Some(element) = cell.get("element_entry").and_then(|v| v.as_str()) {
                if !element.is_empty() {
                    element_symbols.push(element.to_string());
                }
            }
            if let Some(record) = cell.get("record_entry").and_then(|v| v.as_str()) {
                if !record.is_empty() {
                    element_symbols.push(record.to_string());
                }
            }
        }
    }
    let mut symbols = BTreeSet::new();
    for symbol in entry_symbols
        .iter()
        .chain(candidate_symbols.iter().flatten())
        .chain(&cell_symbols)
        .chain(&element_symbols)
        .chain(&thunk_symbols)
    {
        if !symbols.insert(symbol.clone()) {
            return Err(mismatch(format!(
                "receipt names symbol `{symbol}` more than once"
            )));
        }
    }
    let scene_reads = parse_scene_reads(&value, &mut symbols, &state_mode)?;
    let batch_reads = parse_batch_reads(&value, &mut symbols, &state_mode)?;
    let graphics_hook = value
        .get("graphics_hook")
        .map(|hook| {
            let name = row_field(hook, "graphics_hook", "name")?
                .as_str()
                .filter(|name| !name.is_empty())
                .ok_or_else(|| mismatch("graphics hook has no authored name"))?;
            if state_mode != STATE_MODE_ROOT
                || hook["body"].as_str() != Some(crate::acmod_state::GRAPHICS_HOOK_SYMBOL)
                || hook["candidate"].as_str() != Some(crate::acmod_state::GRAPHICS_CANDIDATE_SYMBOL)
                || !symbols.insert(crate::acmod_state::GRAPHICS_HOOK_SYMBOL.into())
                || !symbols.insert(crate::acmod_state::GRAPHICS_CANDIDATE_SYMBOL.into())
            {
                return Err(mismatch("invalid graphics hook frame"));
            }
            Ok(name.to_owned())
        })
        .transpose()?;
    // The two state exports are part of the module's identity in root mode.
    if let Some(root) = &root {
        for entry in [&root.size_entry, &root.open_entry, &root.release_entry]
            .into_iter()
            .chain(root.wave2_checkpoint.iter())
        {
            if entry.is_empty() {
                return Err(mismatch("receipt `state` names an empty state entry"));
            }
            if !symbols.insert(entry.clone()) {
                return Err(mismatch(format!(
                    "receipt names symbol `{entry}` more than once"
                )));
            }
        }
    }
    if let Some(storage) = value.get("storage_exports") {
        if root.is_none()
            || value["build"]["profile"] != "release"
            || value["build"]["backend"] != "cranelift"
            || value["build"]["opt_level"] != "speed"
            || value["build"]["target"] != "x86_64-pc-windows-msvc"
            || storage != &serde_json::json!(acmod::release::STORAGE)
        {
            return Err(mismatch("invalid release storage export contract"));
        }
        for name in acmod::release::STORAGE {
            if !symbols.insert(name.to_owned()) {
                return Err(mismatch("duplicate release storage export"));
            }
        }
    }
    // PLAN-1172: `host` and `host_services` come together or not at all;
    // the bind entry is part of the module's export identity.
    let host = match (value.get("host"), value.get("host_services")) {
        (None, None) => None,
        (Some(host), Some(services)) => {
            let bind_entry = row_field(host, "host", "bind_entry")?
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| mismatch("receipt `host.bind_entry` is not a name"))?;
            let table_abi = row_field(host, "host", "table_abi")?
                .as_str()
                .ok_or_else(|| mismatch("receipt `host.table_abi` is not a string"))?;
            let suspend_status = row_field(host, "host", "suspend_status")?
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(|| mismatch("receipt `host.suspend_status` is not an i32"))?;
            let rows = services
                .as_array()
                .ok_or_else(|| mismatch("receipt `host_services` is not an array"))?;
            let mut seen = BTreeSet::new();
            let mut list = Vec::with_capacity(rows.len());
            for row in rows {
                let symbol = row_field(row, "host_services", "symbol")?
                    .as_str()
                    .ok_or_else(|| mismatch("receipt `host_services[].symbol` is not a string"))?;
                let sig = row_field(row, "host_services", "sig")?
                    .as_str()
                    .ok_or_else(|| mismatch("receipt `host_services[].sig` is not a string"))?;
                let capability = row_field(row, "host_services", "capability")?
                    .as_str()
                    .ok_or_else(|| {
                        mismatch("receipt `host_services[].capability` is not a string")
                    })?;
                let suspend = row_field(row, "host_services", "suspend")?
                    .as_bool()
                    .ok_or_else(|| mismatch("receipt `host_services[].suspend` is not a bool"))?;
                if crate::acmod_host::service_id(symbol).is_none() {
                    return Err(mismatch(format!(
                        "receipt `host_services[]` names `{symbol}`, which is not a catalog service"
                    )));
                }
                if let Some(id) = crate::acmod_host::age_service_id(symbol) {
                    let spec = &crate::acmod_host::SERVICES[id as usize];
                    if (sig, capability, suspend) != (spec.sig, spec.capability, spec.suspend) {
                        return Err(mismatch(format!("invalid host signature for `{symbol}`")));
                    }
                }
                if !seen.insert(symbol.to_string()) {
                    return Err(mismatch(format!(
                        "receipt `host_services[]` names `{symbol}` twice"
                    )));
                }
                list.push(crate::acmod_host::HostServiceReceipt {
                    symbol: symbol.to_string(),
                    sig: sig.to_string(),
                    capability: capability.to_string(),
                    suspend,
                });
            }
            if list.is_empty() {
                return Err(mismatch("receipt `host_services` is empty"));
            }
            let profile = crate::acmod_host::Profile {
                services: list
                    .iter()
                    .filter_map(|service| crate::acmod_host::service_id(&service.symbol))
                    .collect(),
                ..Default::default()
            };
            let (_, _, expected_abi) = profile.table_contract();
            if table_abi != expected_abi {
                return Err(mismatch(format!(
                    "receipt host services require `{expected_abi}`"
                )));
            }
            if !symbols.insert(bind_entry.to_string()) {
                return Err(mismatch(format!(
                    "receipt names symbol `{bind_entry}` more than once"
                )));
            }
            Some(HostBinding {
                bind_entry: bind_entry.to_string(),
                table_abi: table_abi.to_string(),
                suspend_status,
                services: list,
            })
        }
        _ => {
            return Err(mismatch(
                "receipt carries only one of `host` and `host_services`",
            ))
        }
    };
    let requires_host_table = candidate_symbols
        .iter()
        .flatten()
        .any(|symbol| !symbol.starts_with("acmod.w2.candidate."));
    if requires_host_table
        && !host.as_ref().is_some_and(|binding| {
            binding.bind_before_init()
                && binding
                    .services
                    .iter()
                    .all(|service| crate::acmod_host::age_service_id(&service.symbol).is_some())
        })
    {
        return Err(mismatch("candidate entries require an AGE host table"));
    }
    let package = parse_package_sources(&value)?;
    let root_component = parse_root_component(&value)?;
    let absent_handlers = parse_absent_handlers(&value)?;
    Ok(Receipt {
        host,
        module_sha256,
        state_mode,
        state: root,
        entry_symbols,
        candidate_symbols,
        scene_reads,
        batch_reads,
        graphics_hook,
        cell_symbols,
        entries: entry_frames,
        cells: cell_frames,
        root_component,
        absent_handlers,
        package,
        symbols,
    })
}

fn parse_root_component(
    value: &serde_json::Value,
) -> Result<Option<RootComponentReceipt>, MnError> {
    let Some(root) = value.get("root_component") else {
        return Ok(None);
    };
    let name = row_field(root, "root_component", "name")?
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| mismatch("receipt `root_component.name` must be a non-empty string"))?;
    let span = row_field(root, "root_component", "span")?;
    let start = row_field(span, "root_component.span", "start")?
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| mismatch("receipt `root_component.span.start` is invalid"))?;
    let end = row_field(span, "root_component.span", "end")?
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| mismatch("receipt `root_component.span.end` is invalid"))?;
    if start >= end {
        return Err(mismatch(format!(
            "receipt `root_component.span` {start}..{end} must have start < end"
        )));
    }
    let line = row_field(span, "root_component.span", "line")?
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v >= 1)
        .ok_or_else(|| mismatch("receipt `root_component.span.line` must be >= 1"))?;
    let col = row_field(span, "root_component.span", "col")?
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v >= 1)
        .ok_or_else(|| mismatch("receipt `root_component.span.col` must be >= 1"))?;
    Ok(Some(RootComponentReceipt {
        name: name.to_string(),
        start,
        end,
        line,
        col,
    }))
}

fn parse_absent_handlers(
    value: &serde_json::Value,
) -> Result<Vec<AbsentHandlerReceipt>, MnError> {
    let Some(rows) = value.get("absent_handlers") else {
        return Ok(Vec::new());
    };
    let list = rows
        .as_array()
        .ok_or_else(|| mismatch("receipt `absent_handlers` is not an array"))?;
    let mut out = Vec::with_capacity(list.len());
    for (index, row) in list.iter().enumerate() {
        let msg = row_field(row, "absent_handlers", "msg")?
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                mismatch(format!(
                    "receipt `absent_handlers[{index}].msg` must be a non-empty string"
                ))
            })?;
        let reason = row_field(row, "absent_handlers", "reason")?
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                mismatch(format!(
                    "receipt `absent_handlers[{index}].reason` must be a non-empty string"
                ))
            })?;
        out.push(AbsentHandlerReceipt {
            msg: msg.to_string(),
            reason: reason.to_string(),
        });
    }
    Ok(out)
}

fn parse_package_sources(value: &serde_json::Value) -> Result<Option<PackageSources>, MnError> {
    let (entry, modules) = match (value.get("entry"), value.get("modules")) {
        (None, None) => return Ok(None),
        (Some(entry), Some(modules)) => (
            entry
                .as_str()
                .filter(|entry| !entry.is_empty())
                .ok_or_else(|| mismatch("invalid package entry"))?,
            modules
                .as_array()
                .ok_or_else(|| mismatch("invalid package module list"))?,
        ),
        _ => return Err(mismatch("incomplete package source manifest")),
    };
    let mut sources = BTreeMap::new();
    for module in modules {
        let key = row_field(module, "modules", "key")?
            .as_str()
            .filter(|key| !key.is_empty())
            .ok_or_else(|| mismatch("invalid package key"))?;
        let sha = row_field(module, "modules", "source_sha256")?
            .as_str()
            .filter(|sha| {
                sha.len() == 64
                    && sha
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            })
            .ok_or_else(|| mismatch(format!("invalid package digest for {key}")))?;
        if sources.insert(key.to_owned(), sha.to_owned()).is_some() {
            return Err(mismatch(format!("duplicate package source {key}")));
        }
    }
    if sources.get(entry).map(String::as_str) != value["source_sha256"].as_str()
        || !sources.contains_key(entry)
    {
        return Err(mismatch(
            "package entry digest differs from the receipt source digest",
        ));
    }
    Ok(Some(PackageSources {
        entry: entry.into(),
        modules: sources,
    }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRead {
    pub ordinal: u32,
    pub row: String,
    pub attr: String,
    pub width: usize,
    pub symbol: String,
}

fn parse_batch_reads(
    value: &serde_json::Value,
    symbols: &mut BTreeSet<String>,
    state_mode: &str,
) -> Result<Vec<BatchRead>, MnError> {
    let Some(rows) = value.get("batch_reads") else {
        return Ok(Vec::new());
    };
    if state_mode != STATE_MODE_ROOT {
        return Err(mismatch("batch reads require a state root"));
    }
    let rows = rows
        .as_array()
        .ok_or_else(|| mismatch("batch_reads is not an array"))?;
    let mut reads = Vec::with_capacity(rows.len());
    let mut seen = BTreeSet::new();
    for (ordinal, read) in rows.iter().enumerate() {
        let text = |key| {
            row_field(read, "batch_reads", key)?
                .as_str()
                .filter(|text| !text.is_empty())
                .ok_or_else(|| mismatch(format!("empty or invalid batch_reads[].{key}")))
        };
        let row = text("row")?;
        let attr = text("attr")?;
        let width = row_field(read, "batch_reads", "width")?
            .as_u64()
            .filter(|w| *w == 3 || *w == 16)
            .ok_or_else(|| mismatch("batch_reads[].width must be 3 or 16"))?
            as usize;
        let symbol = crate::acmod_state::batch_read_symbol(ordinal);
        if text("symbol")? != symbol || !symbols.insert(symbol.clone()) || !seen.insert((row, attr))
        {
            return Err(mismatch(format!("invalid or repeated batch read {ordinal}")));
        }
        reads.push(BatchRead {
            ordinal: ordinal as u32,
            row: row.into(),
            attr: attr.into(),
            width,
            symbol,
        });
    }
    Ok(reads)
}

fn parse_scene_reads(
    value: &serde_json::Value,
    symbols: &mut BTreeSet<String>,
    state_mode: &str,
) -> Result<Vec<SceneRead>, MnError> {
    let Some(rows) = value.get("scene_reads") else {
        return Ok(Vec::new());
    };
    if state_mode != STATE_MODE_ROOT {
        return Err(mismatch("scene reads require a state root"));
    }
    let rows = rows
        .as_array()
        .ok_or_else(|| mismatch("scene_reads is not an array"))?;
    let mut reads = Vec::with_capacity(rows.len());
    let mut seen = BTreeSet::new();
    for (ordinal, read) in rows.iter().enumerate() {
        let text = |key| {
            row_field(read, "scene_reads", key)?
                .as_str()
                .filter(|text| !text.is_empty())
                .ok_or_else(|| mismatch(format!("empty or invalid scene_reads[].{key}")))
        };
        let row = text("row")?;
        let attr = text("attr")?;
        let rgba = matches!(
            attr,
            "rgba" | ace_core::source::age_resources::MATERIAL2D_SCENE_RGBA
        );
        let axis_count = if rgba { 4 } else { 3 };
        let axis = row_field(read, "scene_reads", "axis")?;
        let axis = if axis.is_null() {
            None
        } else {
            Some(
                axis.as_u64()
                    .filter(|axis| *axis < axis_count)
                    .ok_or_else(|| mismatch(format!("scene read axis is outside 0..{axis_count}")))?
                    as usize,
            )
        };
        let kind = SceneReadKind::parse(text("kind")?)
            .ok_or_else(|| mismatch("unknown scene read value kind"))?;
        if rgba && (axis.is_none() || kind != SceneReadKind::Float) {
            return Err(mismatch("RGBA read requires a Float channel"));
        }
        let symbol = crate::acmod_state::scene_read_symbol(ordinal);
        if text("symbol")? != symbol
            || !symbols.insert(symbol.clone())
            || !seen.insert((row, attr, axis))
        {
            return Err(mismatch(format!(
                "invalid or repeated scene read {ordinal}"
            )));
        }
        reads.push(SceneRead {
            row: row.into(),
            attr: attr.into(),
            axis,
            kind,
            symbol,
        });
    }
    Ok(reads)
}

/// Check the module bytes against the receipt: fingerprint, export set (no
/// forwarder), import set and delay-load set. Pure — nothing is loaded.
pub fn verify(receipt: &Receipt, dll_bytes: &[u8]) -> Result<(), MnError> {
    let actual = sha256_hex(dll_bytes);
    if receipt.module_sha256 != actual {
        return Err(mismatch(format!(
            "module sha256 {actual} is not the receipt's {}",
            receipt.module_sha256
        )));
    }
    let summary = inspect_bytes(dll_bytes)?;
    let expected = receipt.symbols();
    let exported: BTreeSet<String> = summary.exports.iter().cloned().collect();
    let missing: Vec<&String> = expected.difference(&exported).collect();
    if !missing.is_empty() {
        return Err(mismatch(format!(
            "module does not export {} receipt symbol(s): {}",
            missing.len(),
            missing
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let extra: Vec<&String> = exported.difference(expected).collect();
    if !extra.is_empty() {
        return Err(mismatch(format!(
            "module exports {} symbol(s) the receipt does not name: {}",
            extra.len(),
            extra
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    // The in-process lane is the root lane: its failure exits must return a
    // status. A module-mode product keeps its frozen process-exit contract
    // until it adopts the same lane.
    for name in summary
        .imports
        .iter()
        .filter(|_| receipt.state_mode == STATE_MODE_ROOT)
    {
        if FORBIDDEN_IMPORTS.iter().any(|forbidden| forbidden == name) {
            return Err(MnError::Unsupported(
                "acmod.module.forbidden-import",
                format!(
                    "module imports `{name}`, which ends the in-process host; a failure must return a status"
                ),
            ));
        }
    }
    for dll in summary.import_dlls.iter().chain(&summary.delay_import_dlls) {
        if !IMPORT_ALLOWLIST
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(dll))
        {
            return Err(MnError::Unsupported(
                "acmod.module.import",
                format!("module imports `{dll}`, outside the frozen link set"),
            ));
        }
    }
    Ok(())
}

/// The address of one exported symbol, borrowed from the module that maps
/// it. The borrow is what keeps the address from outliving the module: a
/// `Symbol` cannot be held past the `LoadedModule`'s drop, which unloads
/// the library.
#[cfg(windows)]
pub struct Symbol<'a> {
    address: *const (),
    _owner: std::marker::PhantomData<&'a LoadedModule>,
}

#[cfg(windows)]
impl Symbol<'_> {
    /// The raw address.
    ///
    /// # Safety
    ///
    /// The caller must not use the address — call it, read it or copy it
    /// out for later — after `self`'s borrow of the module ends. The entry
    /// has the machine frame its receipt row names.
    pub unsafe fn address(self) -> *const () {
        self.address
    }
}

/// A loaded module. Dropping it unloads the library; there is no other way
/// to release it, and every symbol is borrowed from it.
#[cfg(windows)]
pub struct LoadedModule {
    handle: windows_sys::Win32::Foundation::HMODULE,
    /// The receipt's symbols, kept so `symbol` can refuse anything else.
    symbols: BTreeSet<String>,
    _path: PathBuf,
}

#[cfg(windows)]
impl LoadedModule {
    /// Verify `dll_path` against `receipt`, then load it and resolve every
    /// symbol the receipt names. A resolution failure unloads the library
    /// again before returning.
    pub fn load(dll_path: &Path, receipt: &Receipt) -> Result<Self, MnError> {
        use windows_sys::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let bytes = std::fs::read(dll_path)
            .map_err(|e| MnError::Infra(format!("read {}: {e}", dll_path.display())))?;
        verify(receipt, &bytes)?;
        let wide: Vec<u16> = dll_path
            .as_os_str()
            .to_str()
            .ok_or_else(|| mismatch("module path is not UTF-16 encodable"))?
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // The module's own directory (never the process CWD) + System32:
        // the import set is audited above, so the loader only ever resolves
        // kernel32/bcrypt, from the system.
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if handle.is_null() {
            return Err(mismatch(format!(
                "LoadLibraryExW refused {}: {}",
                dll_path.display(),
                std::io::Error::last_os_error()
            )));
        }
        let loaded = Self {
            handle,
            symbols: receipt.symbols().clone(),
            _path: dll_path.to_path_buf(),
        };
        for symbol in receipt.symbols() {
            let name = std::ffi::CString::new(symbol.as_str())
                .map_err(|_| mismatch(format!("symbol `{symbol}` is not a C string")))?;
            // Safety: `handle` is live for `loaded`'s lifetime; the name is
            // a valid NUL-terminated string.
            let resolved = unsafe { GetProcAddress(handle, name.as_ptr() as *const u8) };
            if resolved.is_none() {
                return Err(mismatch(format!(
                    "module does not resolve exported symbol `{symbol}`"
                )));
            }
        }
        Ok(loaded)
    }

    /// Borrow one exported symbol by the name its receipt gives it. A name
    /// outside the receipt this module was loaded against is a mismatch:
    /// the host can only reach what the receipt binds, whatever else the
    /// image may export.
    pub fn symbol(&self, name: &str) -> Result<Symbol<'_>, MnError> {
        use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
        if !self.symbols.contains(name) {
            return Err(mismatch(format!(
                "`{name}` is not named by the receipt this module was loaded against"
            )));
        }
        let c_name = std::ffi::CString::new(name)
            .map_err(|_| mismatch(format!("symbol `{name}` is not a C string")))?;
        // Safety: `handle` is live for `self`'s lifetime; the name is a
        // valid NUL-terminated string.
        let export = unsafe { GetProcAddress(self.handle, c_name.as_ptr() as *const u8) };
        let address = export.ok_or_else(|| {
            mismatch(format!(
                "module does not export `{}`",
                c_name.to_string_lossy()
            ))
        })?;
        Ok(Symbol {
            address: address as *const (),
            _owner: std::marker::PhantomData,
        })
    }
}

#[cfg(windows)]
impl Drop for LoadedModule {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::FreeLibrary;
        // Safety: `handle` came from one successful `LoadLibraryExW` and is
        // released exactly once, here. No `Symbol` can outlive this point:
        // each one borrows `self`.
        unsafe { FreeLibrary(self.handle) };
    }
}

/// Read-only view of a PE32(+) image: enough to enumerate the exports (with
/// their address-table entries) and the ordinary and delay-load imports.
struct PeImage<'a> {
    bytes: &'a [u8],
    data_dir: usize,
    num_sections: usize,
    sections: usize,
}

impl<'a> PeImage<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, MnError> {
        let u16_at = |off: usize| -> Result<u16, MnError> {
            let b = bytes
                .get(off..off + 2)
                .ok_or_else(|| mismatch("truncated PE image"))?;
            Ok(u16::from_le_bytes([b[0], b[1]]))
        };
        let u32_at = |off: usize| -> Result<u32, MnError> {
            let b = bytes
                .get(off..off + 4)
                .ok_or_else(|| mismatch("truncated PE image"))?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        if u16_at(0)? != 0x5A4D {
            return Err(mismatch("not a PE image (no MZ signature)"));
        }
        let pe = match u32_at(0x3C)? {
            // The header offset itself is image data: bound it before it
            // is used as an index.
            offset if (offset as usize) < bytes.len() => offset as usize,
            offset => {
                return Err(mismatch(format!(
                    "PE header offset {offset:#x} is past the image"
                )))
            }
        };
        if u32_at(pe)? != 0x0000_4550 {
            return Err(mismatch("bad PE signature"));
        }
        let num_sections = u16_at(pe + 6)? as usize;
        if num_sections == 0 || num_sections > MAX_SECTIONS {
            return Err(mismatch(format!(
                "PE image declares {num_sections} sections, outside 1..={MAX_SECTIONS}"
            )));
        }
        let opt_size = u16_at(pe + 20)? as usize;
        let opt = pe + 24;
        let data_dir = match u16_at(opt)? {
            0x10B => opt + 96,
            0x20B => opt + 112,
            other => {
                return Err(mismatch(format!(
                    "unknown optional header magic {other:#x}"
                )))
            }
        };
        Ok(Self {
            bytes,
            data_dir,
            num_sections,
            sections: opt + opt_size,
        })
    }

    fn u32(&self, off: usize) -> Result<u32, MnError> {
        let b = self
            .bytes
            .get(off..off + 4)
            .ok_or_else(|| mismatch("truncated PE image"))?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// File offset of an RVA through the section table.
    fn offset_of(&self, rva: usize) -> Result<usize, MnError> {
        for index in 0..self.num_sections {
            let section = self.sections + index * 40;
            let vaddr = self.u32(section + 12)? as usize;
            let raw_size = self.u32(section + 16)? as usize;
            let raw_ptr = self.u32(section + 20)? as usize;
            if rva >= vaddr && rva < vaddr + raw_size.max(1) {
                return Ok(rva - vaddr + raw_ptr);
            }
        }
        Err(mismatch(format!("rva {rva:#x} is in no section")))
    }

    /// The data directory at `index` as `(rva, size)`.
    fn directory(&self, index: usize) -> Result<(usize, usize), MnError> {
        let base = self.data_dir + index * 8;
        Ok((self.u32(base)? as usize, self.u32(base + 4)? as usize))
    }

    fn u16(&self, off: usize) -> Result<u16, MnError> {
        let b = self
            .bytes
            .get(off..off + 2)
            .ok_or_else(|| mismatch("truncated PE image"))?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// File offset of a table of `count` entries of `width` bytes at `rva`.
    /// The count comes from the image, so it must fit in the bytes that
    /// hold it BEFORE anything is allocated or indexed for it.
    fn table(&self, rva: usize, count: usize, width: usize, what: &str) -> Result<usize, MnError> {
        let start = self.offset_of(rva)?;
        let fits = count
            .checked_mul(width)
            .and_then(|bytes| start.checked_add(bytes))
            .is_some_and(|end| end <= self.bytes.len());
        if !fits {
            return Err(mismatch(format!(
                "{what} table of {count} entries exceeds the image"
            )));
        }
        Ok(start)
    }

    fn c_string(&self, rva: usize) -> Result<String, MnError> {
        let start = self.offset_of(rva)?;
        let rest = self
            .bytes
            .get(start..)
            .ok_or_else(|| mismatch("truncated PE string"))?;
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| mismatch("unterminated PE string"))?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    /// The export NAMES of data directory 0. A name whose address-table
    /// entry points back INSIDE the export directory is a forwarder (its
    /// "code" is a string naming another DLL's export) and is rejected: it
    /// would pull a dependency the import audit never sees.
    pub fn exports(&self) -> Result<Vec<String>, MnError> {
        let (export_rva, export_size) = self.directory(0)?;
        if export_rva == 0 {
            return Ok(Vec::new());
        }
        let dir = self.offset_of(export_rva)?;
        let functions = self.u32(dir + 20)? as usize;
        let names = self.u32(dir + 24)? as usize;
        let eat = self.table(self.u32(dir + 28)? as usize, functions, 4, "export address")?;
        let name_table = self.table(self.u32(dir + 32)? as usize, names, 4, "export name")?;
        // The name→ordinal table holds 16-bit UNBIASED ordinals: indexes
        // into the address table, not the image's ordinal base.
        let ordinals = self.table(self.u32(dir + 36)? as usize, names, 2, "export ordinal")?;
        // The directory's size bounds the forwarder window (the Windows
        // loader uses the declared size), so a size that cannot even hold
        // the directory's own header and tables is refused: it would shrink
        // that window below what the tables describe.
        let minimum = 40 + 4 * functions + 6 * names;
        if export_size < minimum {
            return Err(mismatch(format!(
                "export directory size {export_size} cannot hold its own tables ({minimum} bytes), so a forwarder cannot be ruled out"
            )));
        }
        // EVERY address-table slot is inspected, not only the ones a name
        // points at: a slot that points back into the export directory is a
        // forwarder whatever reaches it.
        for slot in 0..functions {
            let rva = self.u32(eat + slot * 4)? as usize;
            if rva >= export_rva && rva - export_rva < export_size {
                return Err(mismatch(format!(
                    "export address-table slot {slot} is a forwarder to another DLL, outside the audited import set"
                )));
            }
        }
        let mut out = Vec::with_capacity(names);
        for index in 0..names {
            let name = self.c_string(self.u32(name_table + index * 4)? as usize)?;
            let ordinal = self.u16(ordinals + index * 2)? as usize;
            if ordinal >= functions {
                return Err(mismatch(format!(
                    "export `{name}` names address-table slot {ordinal}, which does not exist"
                )));
            }
            out.push(name);
        }
        out.sort();
        Ok(out)
    }

    /// Names of the imported DLLs (data directory 1).
    pub fn import_dlls(&self) -> Result<Vec<String>, MnError> {
        let (import_rva, _) = self.directory(1)?;
        if import_rva == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = self.offset_of(import_rva)?;
        loop {
            // Every field is read through `u32`, so a table that runs past
            // the image is a rejection, not a runaway loop.
            if self.u32(cursor)? == 0 && self.u32(cursor + 12)? == 0 {
                return Ok(out);
            }
            out.push(self.c_string(self.u32(cursor + 12)? as usize)?);
            cursor += 20;
        }
    }

    /// Imported symbol names (data directory 1). An ordinal import has no
    /// name; it is reported as `#<ordinal>` so an audit still sees it.
    pub fn import_symbols(&self) -> Result<Vec<String>, MnError> {
        let (import_rva, _) = self.directory(1)?;
        if import_rva == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = self.offset_of(import_rva)?;
        loop {
            if self.u32(cursor)? == 0 && self.u32(cursor + 12)? == 0 {
                return Ok(out);
            }
            let thunk_rva = self.u32(cursor)?;
            let names_rva = if thunk_rva != 0 {
                thunk_rva
            } else {
                self.u32(cursor + 16)?
            };
            if names_rva != 0 {
                let mut slot = self.offset_of(names_rva as usize)?;
                loop {
                    let lo = self.u32(slot)? as u64;
                    let hi = self.u32(slot + 4)? as u64;
                    let entry = (hi << 32) | lo;
                    if entry == 0 {
                        break;
                    }
                    if entry & (1 << 63) != 0 {
                        out.push(format!("#{}", entry & 0xffff));
                    } else {
                        out.push(self.c_string((entry + 2) as usize)?);
                    }
                    slot += 8;
                }
            }
            cursor += 20;
        }
    }

    /// Imported symbols of the DELAY-load table (data directory 13): a
    /// name there is an import the loader will resolve on first use, so the
    /// forbidden-symbol audit has to see it too.
    pub fn delay_import_symbols(&self) -> Result<Vec<String>, MnError> {
        let (delay_rva, _) = self.directory(13)?;
        if delay_rva == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = self.offset_of(delay_rva)?;
        loop {
            if self.u32(cursor)? == 0 && self.u32(cursor + 4)? == 0 {
                return Ok(out);
            }
            let attributes = self.u32(cursor)?;
            if attributes & 1 == 0 {
                return Err(mismatch(
                    "module has a VA-based delay-load import table, which is not supported",
                ));
            }
            let names_rva = self.u32(cursor + 16)?;
            if names_rva != 0 {
                let mut slot = self.offset_of(names_rva as usize)?;
                loop {
                    let lo = self.u32(slot)? as u64;
                    let hi = self.u32(slot + 4)? as u64;
                    let entry = (hi << 32) | lo;
                    if entry == 0 {
                        break;
                    }
                    if entry & (1 << 63) != 0 {
                        out.push(format!("#{}", entry & 0xffff));
                    } else {
                        out.push(self.c_string((entry + 2) as usize)?);
                    }
                    slot += 8;
                }
            }
            cursor += 32;
        }
    }

    /// Names of the DELAY-loaded DLLs (data directory 13). An import audit
    /// that ignored these would let a module name kernel32 and bcrypt while
    /// really loading anything.
    pub fn delay_import_dlls(&self) -> Result<Vec<String>, MnError> {
        let (delay_rva, _) = self.directory(13)?;
        if delay_rva == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = self.offset_of(delay_rva)?;
        loop {
            if self.u32(cursor)? == 0 && self.u32(cursor + 4)? == 0 {
                return Ok(out);
            }
            let attributes = self.u32(cursor)?;
            // Bit 0 set: the descriptor holds RVAs (32-byte form). Clear:
            // absolute VAs of the old 24-byte form, which nothing here binds.
            if attributes & 1 == 0 {
                return Err(mismatch(
                    "module has a VA-based delay-load import table, which is not supported",
                ));
            }
            out.push(self.c_string(self.u32(cursor + 4)? as usize)?);
            cursor += 32;
        }
    }
}

/// What a module image imports and exports, read from its bytes — the
/// evidence surface a receipt audit reads. No receipt is involved, so the
/// image is untrusted input.
#[derive(Debug)]
pub struct PeSummary {
    /// Sorted export names.
    pub exports: Vec<String>,
    pub import_dlls: Vec<String>,
    pub delay_import_dlls: Vec<String>,
    /// Imported symbol names (only the names matter to the audit).
    pub imports: Vec<String>,
}

pub fn inspect_bytes(bytes: &[u8]) -> Result<PeSummary, MnError> {
    let image = PeImage::parse(bytes)?;
    Ok(PeSummary {
        exports: image.exports()?,
        import_dlls: image.import_dlls()?,
        delay_import_dlls: image.delay_import_dlls()?,
        imports: {
            let mut all = image.import_symbols()?;
            all.extend(image.delay_import_symbols()?);
            all
        },
    })
}

pub fn inspect(dll_path: &Path) -> Result<PeSummary, MnError> {
    let bytes = std::fs::read(dll_path)
        .map_err(|e| MnError::Infra(format!("read {}: {e}", dll_path.display())))?;
    inspect_bytes(&bytes)
}
