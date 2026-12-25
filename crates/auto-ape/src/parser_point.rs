use crate::pkg::{is_safe_rel_path, is_valid_sha256_hex};
use crate::store::Payload;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Extension point ID for zero-permission incremental parser bundles (`editor.parser/v1`).
pub const EDITOR_PARSER_POINT: &str = "editor.parser/v1";

/// Manifest schema version stored in the `editor.parser/v1` resource entry (`parser_manifest.json`).
pub const EDITOR_PARSER_SCHEMA: &str = "editor.parser.manifest/v1";

/// Max byte size of `parser_manifest.json`.
pub const MAX_EDITOR_PARSER_MANIFEST_BYTES: usize = 64 * 1024;

/// Max byte size of each embedded parser asset (`grammar.apg`, optional `symbols` table).
pub const MAX_EDITOR_PARSER_ASSET_BYTES: usize = 512 * 1024;

/// JSON manifest binding an `editor.parser/v1` contribution to its embedded
/// `.apg` (`APG1`/`APG2`) compiled grammar artifact and optional `SYM1` symbols asset.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EditorParserManifest {
    pub schema: String,
    pub grammar_id: String,
    pub grammar_entry: String,
    pub grammar_sha256: String,
    pub grammar_blake3: String,
    pub container_version: u16,
    pub scanner_abi: u16,
    pub parser_abi: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbols_entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbols_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbols_blake3: Option<String>,
}

impl EditorParserManifest {
    /// Returns all asset SHA-256 digests referenced by this manifest.
    pub fn asset_sha256_digests(&self) -> Vec<&str> {
        let mut out = vec![self.grammar_sha256.as_str()];
        if let Some(d) = &self.symbols_sha256 {
            out.push(d.as_str());
        }
        out
    }

    /// Returns `(entry_path, expected_sha256)` pairs for all assets referenced by this manifest.
    pub fn asset_entries(&self) -> Vec<(&str, &str)> {
        let mut out = vec![(self.grammar_entry.as_str(), self.grammar_sha256.as_str())];
        if let (Some(e), Some(d)) = (&self.symbols_entry, &self.symbols_sha256) {
            out.push((e.as_str(), d.as_str()));
        }
        out
    }
}

/// Verified raw bytes of an `editor.parser/v1` bundle loaded from `PackageStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorParserBundleBytes {
    pub manifest: EditorParserManifest,
    pub grammar_apg: Vec<u8>,
    pub symbols: Option<Vec<u8>>,
}

fn is_valid_grammar_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_graphic())
}

/// Strictly parses and validates an `editor.parser.manifest/v1` JSON payload.
pub fn parse_editor_parser_manifest(bytes: &[u8]) -> Result<EditorParserManifest, Error> {
    if bytes.len() > MAX_EDITOR_PARSER_MANIFEST_BYTES {
        return Err(Error::Budget("editor parser manifest bytes"));
    }
    let manifest: EditorParserManifest =
        serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    if manifest.schema != EDITOR_PARSER_SCHEMA {
        return Err(Error::Compatibility(format!(
            "unsupported editor parser manifest schema {}",
            manifest.schema
        )));
    }
    if !is_valid_grammar_id(&manifest.grammar_id) {
        return Err(Error::Manifest(format!(
            "invalid grammar_id {}",
            manifest.grammar_id
        )));
    }
    if !is_safe_rel_path(&manifest.grammar_entry) {
        return Err(Error::Manifest(
            "unsafe grammar_entry path in editor parser manifest".into(),
        ));
    }
    if !is_valid_sha256_hex(&manifest.grammar_sha256)
        || !is_valid_sha256_hex(&manifest.grammar_blake3)
    {
        return Err(Error::Manifest(
            "invalid grammar digest in editor parser manifest".into(),
        ));
    }
    if !(1..=2).contains(&manifest.container_version) {
        return Err(Error::Compatibility(format!(
            "unsupported APG container_version {} in editor parser manifest",
            manifest.container_version
        )));
    }
    if manifest.scanner_abi < 1 || manifest.parser_abi < 1 {
        return Err(Error::Manifest(
            "scanner_abi and parser_abi must be >= 1 in editor parser manifest".into(),
        ));
    }
    let mut seen_paths = BTreeSet::new();
    seen_paths.insert(manifest.grammar_entry.as_str());
    match (
        &manifest.symbols_entry,
        &manifest.symbols_sha256,
        &manifest.symbols_blake3,
    ) {
        (None, None, None) => {}
        (Some(entry), Some(s256), Some(b3)) => {
            if !is_safe_rel_path(entry) {
                return Err(Error::Manifest(format!(
                    "unsafe symbols_entry path {entry}"
                )));
            }
            if !seen_paths.insert(entry.as_str()) {
                return Err(Error::Manifest(
                    "duplicate symbols_entry path in editor parser manifest".into(),
                ));
            }
            if !is_valid_sha256_hex(s256) || !is_valid_sha256_hex(b3) {
                return Err(Error::Manifest(
                    "invalid symbols digest in editor parser manifest".into(),
                ));
            }
        }
        _ => {
            return Err(Error::Manifest(
                "symbols_entry, symbols_sha256, and symbols_blake3 must all be present or all omitted"
                    .into(),
            ));
        }
    }
    Ok(manifest)
}

/// Enforces the `editor.parser/v1` zero-host-capability redline.
///
/// Editor parser bundles may only carry a `Payload::Resource` manifest binding
/// `.apg` (and optional `SYM1` symbols asset). Requesting any host permission
/// (`fs.*`, `net.*`, `process.*`, `editor.*`, `ui.*`, `storage.*`, etc.) is rejected fail-closed.
pub fn validate_editor_parser_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != EDITOR_PARSER_POINT {
        return Ok(());
    }
    if payload != Payload::Resource {
        return Err(Error::Compatibility(
            "editor.parser/v1 supports resource manifest payload".into(),
        ));
    }
    if !permissions.is_empty() {
        return Err(Error::Permission(format!(
            "editor.parser/v1 forbids host permissions ({})",
            permissions.join(", ")
        )));
    }
    Ok(())
}
