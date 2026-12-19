use crate::pkg::{is_safe_rel_path, is_valid_sha256_hex};
use crate::store::{valid_key, Payload};
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// Computes lowercase hex SHA-256 digest (reused by `auto-parser-core` with zero extra deps).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let out = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in out {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Extension point ID for compiler dialect plugins (`compiler.dialect/v1`).
pub const COMPILER_DIALECT_POINT: &str = "compiler.dialect/v1";

/// Manifest schema version stored in the `compiler.dialect/v1` resource entry.
pub const COMPILER_DIALECT_SCHEMA: &str = "compiler.dialect.manifest/v1";

/// Max byte size of `dialect_manifest.json`.
pub const MAX_COMPILER_DIALECT_MANIFEST_BYTES: usize = 64 * 1024;

/// Max byte size of each embedded dialect asset (`grammar.apg`, `dialect.apd`, `lower.abc`).
pub const MAX_COMPILER_DIALECT_ASSET_BYTES: usize = 256 * 1024;

/// Hard upper bounds on optional pure-compute CTE execution budget.
pub const MAX_CTE_FUEL: u64 = 50_000_000;
pub const MAX_CTE_MEM_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_CTE_OUTPUT_NODES: u64 = 65_536;

/// JSON manifest binding a `compiler.dialect/v1` contribution to its embedded
/// `.apg`, `.apd`, and optional pure-compute `.abc` lowering plugin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompilerDialectManifest {
    pub schema: String,
    pub dialect_id: String,
    pub grammar_id: String,
    pub grammar_entry: String,
    pub grammar_sha256: String,
    pub grammar_blake3: String,
    pub apd_entry: String,
    pub apd_sha256: String,
    pub apd_blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_abc_entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_abc_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_abc_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cte_budget: BTreeMap<String, u64>,
}

impl CompilerDialectManifest {
    /// Returns all asset SHA-256 digests referenced by this manifest.
    pub fn asset_sha256_digests(&self) -> Vec<&str> {
        let mut out = vec![self.grammar_sha256.as_str(), self.apd_sha256.as_str()];
        if let Some(d) = &self.lower_abc_sha256 {
            out.push(d.as_str());
        }
        out
    }

    /// Returns `(entry_path, expected_sha256)` pairs for all assets referenced by this manifest.
    pub fn asset_entries(&self) -> Vec<(&str, &str)> {
        let mut out = vec![
            (self.grammar_entry.as_str(), self.grammar_sha256.as_str()),
            (self.apd_entry.as_str(), self.apd_sha256.as_str()),
        ];
        if let (Some(e), Some(d)) = (&self.lower_abc_entry, &self.lower_abc_sha256) {
            out.push((e.as_str(), d.as_str()));
        }
        out
    }
}

/// Verified raw bytes of a `compiler.dialect/v1` bundle loaded from `PackageStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialectBundleBytes {
    pub manifest: CompilerDialectManifest,
    pub grammar_apg: Vec<u8>,
    pub dialect_apd: Vec<u8>,
    pub lower_abc: Option<Vec<u8>>,
}

fn is_valid_grammar_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_graphic())
}

/// Strictly parses and validates a `compiler.dialect.manifest/v1` JSON payload.
pub fn parse_compiler_dialect_manifest(bytes: &[u8]) -> Result<CompilerDialectManifest, Error> {
    if bytes.len() > MAX_COMPILER_DIALECT_MANIFEST_BYTES {
        return Err(Error::Budget("compiler dialect manifest bytes"));
    }
    let manifest: CompilerDialectManifest =
        serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    if manifest.schema != COMPILER_DIALECT_SCHEMA {
        return Err(Error::Compatibility(format!(
            "unsupported compiler dialect manifest schema {}",
            manifest.schema
        )));
    }
    if !valid_key(&manifest.dialect_id) {
        return Err(Error::Manifest(format!(
            "invalid dialect_id {}",
            manifest.dialect_id
        )));
    }
    if !is_valid_grammar_id(&manifest.grammar_id) {
        return Err(Error::Manifest(format!(
            "invalid grammar_id {}",
            manifest.grammar_id
        )));
    }
    if !is_safe_rel_path(&manifest.grammar_entry) || !is_safe_rel_path(&manifest.apd_entry) {
        return Err(Error::Manifest(
            "unsafe asset path in compiler dialect manifest".into(),
        ));
    }
    if !is_valid_sha256_hex(&manifest.grammar_sha256)
        || !is_valid_sha256_hex(&manifest.grammar_blake3)
        || !is_valid_sha256_hex(&manifest.apd_sha256)
        || !is_valid_sha256_hex(&manifest.apd_blake3)
    {
        return Err(Error::Manifest(
            "invalid asset digest in compiler dialect manifest".into(),
        ));
    }
    let mut seen_paths = BTreeSet::new();
    seen_paths.insert(manifest.grammar_entry.as_str());
    if !seen_paths.insert(manifest.apd_entry.as_str()) {
        return Err(Error::Manifest(
            "duplicate asset path in compiler dialect manifest".into(),
        ));
    }
    match (
        &manifest.lower_abc_entry,
        &manifest.lower_abc_sha256,
        &manifest.lower_abc_blake3,
    ) {
        (None, None, None) => {}
        (Some(entry), Some(s256), Some(b3)) => {
            if !is_safe_rel_path(entry) {
                return Err(Error::Manifest(format!(
                    "unsafe lower_abc_entry path {entry}"
                )));
            }
            if !seen_paths.insert(entry.as_str()) {
                return Err(Error::Manifest(
                    "duplicate lower_abc_entry path in compiler dialect manifest".into(),
                ));
            }
            if !is_valid_sha256_hex(s256) || !is_valid_sha256_hex(b3) {
                return Err(Error::Manifest(
                    "invalid lower_abc digest in compiler dialect manifest".into(),
                ));
            }
        }
        _ => {
            return Err(Error::Manifest(
                "lower_abc_entry, lower_abc_sha256, and lower_abc_blake3 must all be present or all omitted"
                    .into(),
            ));
        }
    }
    for (k, &v) in &manifest.cte_budget {
        let max_val = match k.as_str() {
            "max_fuel" => MAX_CTE_FUEL,
            "max_mem_bytes" => MAX_CTE_MEM_BYTES,
            "max_output_nodes" => MAX_CTE_OUTPUT_NODES,
            other => {
                return Err(Error::Manifest(format!(
                    "unknown cte_budget key `{other}` in compiler dialect manifest"
                )));
            }
        };
        if v == 0 || v > max_val {
            return Err(Error::Manifest(format!(
                "cte_budget `{k}` value {v} out of range 1..={max_val}"
            )));
        }
    }
    Ok(manifest)
}

/// Enforces the `compiler.dialect/v1` zero-host-capability redline.
///
/// Compiler dialect plugins may only carry a `Payload::Resource` manifest binding
/// `.apg`/`.apd`/optional pure-compute `.abc`. Requesting any host permission
/// (`fs.*`, `net.*`, `process.*`, `editor.*`, `ui.*`, `storage.*`, etc.) is rejected fail-closed.
pub fn validate_compiler_dialect_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != COMPILER_DIALECT_POINT {
        return Ok(());
    }
    if payload != Payload::Resource {
        return Err(Error::Compatibility(
            "compiler.dialect/v1 supports resource manifest payload".into(),
        ));
    }
    if !permissions.is_empty() {
        return Err(Error::Permission(format!(
            "compiler.dialect/v1 forbids host permissions ({})",
            permissions.join(", ")
        )));
    }
    Ok(())
}
