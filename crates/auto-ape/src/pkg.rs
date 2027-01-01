use crate::store::{valid_key, Payload};
use crate::{Error, OUTLINE_POINT, SYNTAX_POINT};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const APEPKG_MAGIC: &[u8; 8] = b"APEPKG\x00\x02";
pub const MAX_APEPKG_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_APEPKG_HEADER: usize = 64 * 1024;
pub const MAX_APEPKG_ENTRIES: usize = 64;
pub const MAX_APEPKG_ENTRY_BYTES: usize = 256 * 1024;
pub const CURRENT_HOST_API: (u32, u32, u32) = (1, 0, 0);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Contribution {
    pub id: String,
    pub point: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suffixes: Vec<String>,
    pub payload: Payload,
    pub file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parser_abi: Option<u32>,
}

impl Contribution {
    pub fn primary_suffix(&self) -> &str {
        self.suffixes.first().map(String::as_str).unwrap_or("")
    }

    pub fn matches_suffix(&self, suffix: &str) -> bool {
        self.suffixes
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(suffix))
    }

    pub fn verify_decl(&self) -> Result<(), Error> {
        if !valid_key(&self.id) {
            return Err(Error::Manifest(format!("invalid contribution id {}", self.id)));
        }
        if !matches!(
            self.point.as_str(),
            SYNTAX_POINT
                | OUTLINE_POINT
                | crate::abi::COMMAND_POINT
                | crate::abi::DIAGNOSTICS_POINT
                | crate::abi::ACTION_POINT
                | crate::ui::UI_PANEL_POINT
                | crate::ui::UI_STATUS_POINT
                | crate::ui::UI_SETTINGS_POINT
                | crate::ui::UI_EDITOR_TAB_POINT
                | crate::lsp::LANG_INTELLIGENCE_POINT
                | crate::lsp::LANG_LSP_POINT
                | crate::task::PROCESS_TASK_POINT
                | crate::diff::DIFF_FILTER_POINT
                | crate::diff::DIFF_PROVIDER_POINT
                | crate::editor_view::SYNTAX_V2_POINT
                | crate::editor_view::FOLDING_POINT
                | crate::editor_view::DECORATION_POINT
                | crate::host_sdk::TOOL_COMMAND_POINT
                | crate::host_sdk::HARNESS_TOOL_POINT
                | crate::dialect::COMPILER_DIALECT_POINT
                | crate::parser_point::EDITOR_PARSER_POINT
                | crate::preview::EXPLORER_PREVIEW_POINT
        ) {
            return Err(Error::Compatibility(self.point.clone()));
        }
        if let Some(lang) = &self.language {
            if !valid_key(lang) {
                return Err(Error::Manifest(format!("invalid contribution language {lang}")));
            }
        }
        if self.suffixes.len() > 16 {
            return Err(Error::Budget("contribution suffixes"));
        }
        for s in &self.suffixes {
            if !valid_suffix(s) {
                return Err(Error::Manifest(format!("invalid contribution suffix {s}")));
            }
        }
        if !is_safe_rel_path(&self.file) {
            return Err(Error::Manifest(format!("unsafe contribution path {}", self.file)));
        }
        if let Some(entry) = &self.entry {
            if !valid_key(entry) {
                return Err(Error::Manifest("invalid contribution entry".into()));
            }
        }
        match self.payload {
            Payload::TreesitterQuery => {
                if self.point != SYNTAX_POINT {
                    return Err(Error::Compatibility(
                        "treesitter_query is only supported for editor.syntax/v1".into(),
                    ));
                }
                if !self.parser.as_deref().is_some_and(valid_key)
                    || !self.parser_abi.is_some_and(|abi| abi > 0)
                {
                    return Err(Error::Manifest(
                        "treesitter_query requires valid parser and parser_abi".into(),
                    ));
                }
            }
            Payload::Source | Payload::Abc => {
                if self.point == OUTLINE_POINT
                    || self.point == crate::task::PROCESS_TASK_POINT
                    || self.point == crate::dialect::COMPILER_DIALECT_POINT
                    || self.point == crate::parser_point::EDITOR_PARSER_POINT
                {
                    return Err(Error::Compatibility(format!(
                        "{} supports resource payload",
                        self.point
                    )));
                }
                if self.parser.is_some() || self.parser_abi.is_some() {
                    return Err(Error::Manifest(
                        "parser metadata is only valid for treesitter_query payload".into(),
                    ));
                }
            }
            Payload::NativeCdylib => {
                if self.point != crate::preview::EXPLORER_PREVIEW_POINT {
                    return Err(Error::Compatibility(
                        "native_cdylib is only supported for explorer.preview/v1".into(),
                    ));
                }
                if self.parser.is_some() || self.parser_abi.is_some() {
                    return Err(Error::Manifest(
                        "parser metadata is only valid for treesitter_query payload".into(),
                    ));
                }
            }
            Payload::Resource => {
                if self.point == crate::diff::DIFF_PROVIDER_POINT {
                    return Err(Error::Compatibility(
                        "diff.provider/v1 supports abc or first-party source payload".into(),
                    ));
                }
                if self.parser.is_some() || self.parser_abi.is_some() {
                    return Err(Error::Manifest(
                        "parser metadata is only valid for treesitter_query payload".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn verify_with_digest(&self) -> Result<(), Error> {
        self.verify_decl()?;
        if !is_valid_sha256_hex(&self.digest) {
            return Err(Error::Integrity);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub id: String,
    pub version: String,
}

impl Dependency {
    pub fn verify(&self) -> Result<(), Error> {
        if !valid_key(&self.id) {
            return Err(Error::Manifest(format!("invalid dependency id {}", self.id)));
        }
        parse_semver_constraint(&self.version)?;
        Ok(())
    }

    pub fn matches_version(&self, actual: &str) -> Result<bool, Error> {
        let ver = parse_semver_triple(actual)?;
        let req = parse_semver_constraint(&self.version)?;
        Ok(req.matches(ver))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SettingKind {
    Bool,
    Int,
    Str,
    Enum,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub kind: SettingKind,
    pub default: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
}

impl SettingSpec {
    pub fn verify(&self, key: &str) -> Result<(), Error> {
        if !valid_key(key) {
            return Err(Error::Manifest(format!("invalid setting key {key}")));
        }
        if let (Some(min), Some(max)) = (self.min, self.max) {
            if min > max {
                return Err(Error::Manifest(format!("invalid setting range for {key}")));
            }
        }
        if self.kind == SettingKind::Enum && self.values.is_empty() {
            return Err(Error::Manifest(format!("enum setting {key} requires values")));
        }
        self.validate_value(&self.default).map_err(|err| {
            Error::Manifest(format!("invalid default for setting {key}: {err}"))
        })
    }

    pub fn validate_value(&self, val: &serde_json::Value) -> Result<(), Error> {
        match self.kind {
            SettingKind::Bool => {
                if !val.is_boolean() {
                    return Err(Error::Manifest("expected bool".into()));
                }
            }
            SettingKind::Int => {
                let n = val
                    .as_i64()
                    .ok_or_else(|| Error::Manifest("expected int".into()))?;
                if let Some(min) = self.min {
                    if n < min {
                        return Err(Error::Manifest("int below min".into()));
                    }
                }
                if let Some(max) = self.max {
                    if n > max {
                        return Err(Error::Manifest("int above max".into()));
                    }
                }
            }
            SettingKind::Str => {
                let s = val
                    .as_str()
                    .ok_or_else(|| Error::Manifest("expected str".into()))?;
                if s.len() > 256 {
                    return Err(Error::Manifest("str exceeds 256 bytes".into()));
                }
            }
            SettingKind::Enum => {
                let s = val
                    .as_str()
                    .ok_or_else(|| Error::Manifest("expected enum str".into()))?;
                if !self.values.iter().any(|v| v == s) {
                    return Err(Error::Manifest("enum value not allowed".into()));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApePkgEntry {
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApePkgHeader {
    schema: String,
    entries: Vec<ApePkgEntry>,
}

pub fn valid_suffix(s: &str) -> bool {
    s.strip_prefix('.')
        .is_some_and(|rest| valid_key(rest) && !rest.contains('.'))
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

pub fn is_safe_rel_path(path: &str) -> bool {
    if path.is_empty()
        || path.len() > 128
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path.contains('\0')
    {
        return false;
    }
    path.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

pub fn validate_activation_event(event: &str) -> Result<(), Error> {
    if event == "on_startup" {
        return Ok(());
    }
    if let Some(lang) = event.strip_prefix("on_language:") {
        if valid_key(lang) {
            return Ok(());
        }
    } else if let Some(suf) = event.strip_prefix("on_suffix:") {
        if valid_suffix(suf) {
            return Ok(());
        }
    } else if let Some(cmd) = event.strip_prefix("on_command:") {
        if valid_key(cmd) {
            return Ok(());
        }
    } else if let Some(view) = event.strip_prefix("on_view:") {
        if valid_key(view) {
            return Ok(());
        }
    } else if let Some(rel) = event.strip_prefix("on_workspace_contains:") {
        if is_safe_rel_path(rel) {
            return Ok(());
        }
    } else if let Some(target) = event
        .strip_prefix("on_did_save:")
        .or_else(|| event.strip_prefix("on_did_change:"))
        .or_else(|| event.strip_prefix("on_did_open:"))
        .or_else(|| event.strip_prefix("on_did_close:"))
    {
        if target == "*" || valid_key(target) || valid_suffix(target) {
            return Ok(());
        }
    }
    Err(Error::Manifest(format!("invalid activation event `{event}`")))
}

#[derive(Clone, Copy)]
enum SemverReq {
    Exact((u32, u32, u32)),
    Gte((u32, u32, u32)),
    Caret((u32, u32, u32)),
}

impl SemverReq {
    fn matches(self, actual: (u32, u32, u32)) -> bool {
        match self {
            Self::Exact(req) => actual == req,
            Self::Gte(req) => actual >= req,
            Self::Caret(req) => {
                if actual < req {
                    return false;
                }
                if req.0 > 0 {
                    actual.0 == req.0
                } else if req.1 > 0 {
                    actual.0 == 0 && actual.1 == req.1
                } else {
                    actual == req
                }
            }
        }
    }
}

fn parse_semver_triple(s: &str) -> Result<(u32, u32, u32), Error> {
    let mut parts = s.split('.');
    let major = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .ok_or_else(|| Error::Manifest(format!("invalid semver `{s}`")))?;
    let minor = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .ok_or_else(|| Error::Manifest(format!("invalid semver `{s}`")))?;
    let patch = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .ok_or_else(|| Error::Manifest(format!("invalid semver `{s}`")))?;
    if parts.next().is_some() {
        return Err(Error::Manifest(format!("invalid semver `{s}`")));
    }
    Ok((major, minor, patch))
}

fn parse_semver_constraint(s: &str) -> Result<SemverReq, Error> {
    if let Some(rest) = s.strip_prefix(">=") {
        Ok(SemverReq::Gte(parse_semver_triple(rest)?))
    } else if let Some(rest) = s.strip_prefix('^') {
        Ok(SemverReq::Caret(parse_semver_triple(rest)?))
    } else {
        Ok(SemverReq::Exact(parse_semver_triple(s)?))
    }
}

pub fn verify_host_api(constraint: &str, current: (u32, u32, u32)) -> Result<(), Error> {
    let req = parse_semver_constraint(constraint)?;
    if !req.matches(current) {
        return Err(Error::Compatibility(format!(
            "host_api {constraint} is incompatible with {}.{}.{}",
            current.0, current.1, current.2
        )));
    }
    Ok(())
}

pub(crate) fn is_native_binary_entry(path: &str) -> bool {
    path.starts_with("native/")
        && (path.ends_with(".dll") || path.ends_with(".so") || path.ends_with(".dylib"))
}

pub fn write_apepkg(entries: &BTreeMap<String, Vec<u8>>, out_path: &Path) -> Result<(), Error> {
    if entries.len() > MAX_APEPKG_ENTRIES {
        return Err(Error::Budget("apepkg entries"));
    }
    let has_native = entries.keys().any(|path| is_native_binary_entry(path));
    let total_limit = if has_native {
        crate::preview::MAX_APEPKG_NATIVE_BYTES
    } else {
        MAX_APEPKG_BYTES
    };
    let mut header_entries = Vec::with_capacity(entries.len());
    let mut total_payload = 0usize;
    let mut non_native_payload = 0usize;
    for (path, bytes) in entries {
        if !is_safe_rel_path(path) {
            return Err(Error::Manifest(format!("unsafe apepkg path {path}")));
        }
        let is_native = is_native_binary_entry(path);
        let entry_limit = if is_native {
            crate::preview::MAX_NATIVE_CDYLIB_BYTES
        } else {
            MAX_APEPKG_ENTRY_BYTES
        };
        if bytes.len() > entry_limit {
            return Err(Error::Budget("apepkg entry bytes"));
        }
        total_payload = total_payload
            .checked_add(bytes.len())
            .ok_or(Error::Budget("apepkg bytes"))?;
        if !is_native {
            non_native_payload = non_native_payload
                .checked_add(bytes.len())
                .ok_or(Error::Budget("apepkg bytes"))?;
        }
        header_entries.push(ApePkgEntry {
            path: path.clone(),
            size: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        });
    }
    let header = ApePkgHeader {
        schema: "ape.pkg/v2".into(),
        entries: header_entries,
    };
    let header_bytes =
        serde_json::to_vec(&header).map_err(|err| Error::Manifest(err.to_string()))?;
    if header_bytes.len() > MAX_APEPKG_HEADER {
        return Err(Error::Budget("apepkg header bytes"));
    }
    let non_native_total = APEPKG_MAGIC
        .len()
        .checked_add(4)
        .and_then(|n| n.checked_add(header_bytes.len()))
        .and_then(|n| n.checked_add(non_native_payload))
        .ok_or(Error::Budget("apepkg bytes"))?;
    if non_native_total > MAX_APEPKG_BYTES {
        return Err(Error::Budget("apepkg total bytes"));
    }
    let total_bytes = APEPKG_MAGIC
        .len()
        .checked_add(4)
        .and_then(|n| n.checked_add(header_bytes.len()))
        .and_then(|n| n.checked_add(total_payload))
        .ok_or(Error::Budget("apepkg bytes"))?;
    if total_bytes > total_limit {
        return Err(Error::Budget("apepkg total bytes"));
    }
    let mut out = Vec::with_capacity(total_bytes);
    out.extend_from_slice(APEPKG_MAGIC);
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    for bytes in entries.values() {
        out.extend_from_slice(bytes);
    }
    crate::store::atomic_write(out_path, &out)
}

pub fn read_apepkg(path: &Path) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut file = File::open(path)?;
    let mut prefix = [0u8; 12];
    file.read_exact(&mut prefix).map_err(|err| {
        if err.kind() == std::io::ErrorKind::UnexpectedEof {
            Error::Manifest("invalid apepkg magic".into())
        } else {
            Error::Io(err)
        }
    })?;
    if &prefix[..8] != APEPKG_MAGIC {
        return Err(Error::Manifest("invalid apepkg magic".into()));
    }
    let header_len = u32::from_le_bytes(prefix[8..12].try_into().unwrap()) as usize;
    if header_len == 0 || header_len > MAX_APEPKG_HEADER {
        return Err(Error::Budget("apepkg header bytes"));
    }
    let mut header_bytes = vec![0u8; header_len];
    file.read_exact(&mut header_bytes).map_err(|err| {
        if err.kind() == std::io::ErrorKind::UnexpectedEof {
            Error::Manifest("truncated apepkg header".into())
        } else {
            Error::Io(err)
        }
    })?;
    let header: ApePkgHeader =
        serde_json::from_slice(&header_bytes).map_err(|err| Error::Manifest(err.to_string()))?;
    if header.schema != "ape.pkg/v2" {
        return Err(Error::Compatibility(header.schema));
    }
    if header.entries.len() > MAX_APEPKG_ENTRIES {
        return Err(Error::Budget("apepkg entries"));
    }
    let has_native = header
        .entries
        .iter()
        .any(|e| is_native_binary_entry(&e.path));
    let total_limit = if has_native {
        crate::preview::MAX_APEPKG_NATIVE_BYTES
    } else {
        MAX_APEPKG_BYTES
    };
    let mut seen = BTreeSet::new();
    let mut prev_path: Option<String> = None;
    let mut validated_entries = Vec::with_capacity(header.entries.len());
    let mut total_payload = 0usize;
    let mut non_native_payload = 0usize;
    for entry in header.entries {
        if !is_safe_rel_path(&entry.path) {
            return Err(Error::Manifest(format!("unsafe apepkg path {}", entry.path)));
        }
        if !seen.insert(entry.path.clone()) {
            return Err(Error::Manifest(format!("duplicate apepkg path {}", entry.path)));
        }
        if let Some(prev) = &prev_path {
            if &entry.path <= prev {
                return Err(Error::Manifest("apepkg entries must be sorted".into()));
            }
        }
        prev_path = Some(entry.path.clone());
        let size = usize::try_from(entry.size).map_err(|_| Error::Budget("apepkg entry bytes"))?;
        let is_native = is_native_binary_entry(&entry.path);
        let entry_limit = if is_native {
            crate::preview::MAX_NATIVE_CDYLIB_BYTES
        } else {
            MAX_APEPKG_ENTRY_BYTES
        };
        if size > entry_limit {
            return Err(Error::Budget("apepkg entry bytes"));
        }
        total_payload = total_payload
            .checked_add(size)
            .ok_or(Error::Budget("apepkg bytes"))?;
        if !is_native {
            non_native_payload = non_native_payload
                .checked_add(size)
                .ok_or(Error::Budget("apepkg bytes"))?;
        }
        validated_entries.push((entry, size));
    }
    let header_total = APEPKG_MAGIC
        .len()
        .checked_add(4)
        .and_then(|n| n.checked_add(header_len))
        .ok_or(Error::Budget("apepkg bytes"))?;
    let non_native_total = header_total
        .checked_add(non_native_payload)
        .ok_or(Error::Budget("apepkg bytes"))?;
    if non_native_total > MAX_APEPKG_BYTES {
        return Err(Error::Budget("apepkg total bytes"));
    }
    let expected_total = header_total
        .checked_add(total_payload)
        .ok_or(Error::Budget("apepkg bytes"))?;
    if expected_total > total_limit {
        return Err(Error::Budget("apepkg total bytes"));
    }
    let mut payload_buf = Vec::with_capacity(total_payload);
    file.take((total_payload + 1) as u64)
        .read_to_end(&mut payload_buf)?;
    if payload_buf.len() > total_payload {
        return Err(Error::Manifest("trailing bytes in apepkg".into()));
    }
    if payload_buf.len() < total_payload {
        return Err(Error::Manifest("truncated apepkg payload".into()));
    }
    let mut cursor = 0usize;
    let mut out = BTreeMap::new();
    for (entry, size) in validated_entries {
        let end = cursor + size;
        let slice = &payload_buf[cursor..end];
        let actual = format!("{:x}", Sha256::digest(slice));
        if actual != entry.sha256 {
            return Err(Error::Integrity);
        }
        out.insert(entry.path, slice.to_vec());
        cursor = end;
    }
    Ok(out)
}
