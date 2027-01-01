//! `explorer.preview/v1` extension point, hosting-mode selection contract
//! (Design 70 §14), and `native_cdylib` platform artifact manifest validation.

use crate::abi::require_capability;
use crate::pkg::{is_safe_rel_path, is_valid_sha256_hex};
use crate::store::Payload;
use crate::ui::CAP_UI_RENDER;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Extension point ID for AutoExplorer rich preview contributions.
pub const EXPLORER_PREVIEW_POINT: &str = "explorer.preview/v1";

/// Schema version for `native_manifest.json` carried by `Payload::NativeCdylib`.
pub const NATIVE_CDYLIB_MANIFEST_SCHEMA: &str = "ape.native-cdylib/v1";

/// Single-file read-only preview token capability granted by the host.
pub const CAP_PREVIEW_FILE_READ: &str = "preview.file.read";

/// Capability required to load a signed native dynamic library in-process.
pub const CAP_CODE_NATIVE_CDYLIB: &str = "code.native_cdylib";

/// Maximum byte size of `native_manifest.json`.
pub const MAX_NATIVE_CDYLIB_MANIFEST_BYTES: usize = 64 * 1024;

/// Maximum byte size of a single `native/` dynamic library artifact inside `.apepkg`.
pub const MAX_NATIVE_CDYLIB_BYTES: usize = 16 * 1024 * 1024;

/// Maximum total byte size of an `.apepkg` archive that carries `native/` artifacts.
pub const MAX_APEPKG_NATIVE_BYTES: usize = 32 * 1024 * 1024;

/// Maximum number of target-triple entries declared in `native_manifest.json`.
pub const MAX_NATIVE_CDYLIB_ARTIFACTS: usize = 16;

/// Initial tier-1 target triples supported for native `cdylib` packaging.
pub const DEFAULT_NATIVE_TARGETS: &[&str] = &[
    "x86_64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
];

/// State & scheduling model declared by a plugin (Design 70 §14.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StateModel {
    /// Pure deterministic algorithm with no shared mutable state or global quota scheduling.
    Stateless,
    /// Shares mutable cross-app state or exclusive resources; must run as a managed service.
    SharedState,
    /// Requires global concurrency/quota/credential scheduling; must run as a managed service.
    Scheduled,
}

impl StateModel {
    pub const fn requires_service(self) -> bool {
        matches!(self, Self::SharedState | Self::Scheduled)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stateless => "stateless",
            Self::SharedState => "shared_state",
            Self::Scheduled => "scheduled",
        }
    }
}

/// Physical hosting mode selected for an APE plugin (Design 70 §14.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HostingMode {
    /// Build-time static link into the host binary.
    Static,
    /// Runtime in-process trusted native dynamic library (`cdylib`).
    Cdylib,
    /// Runtime sandboxed AV bytecode (`abc`).
    Abc,
    /// Out-of-process managed OS Service (including `ape-service-host` wrapping a `cdylib`).
    Service,
}

impl HostingMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Cdylib => "cdylib",
            Self::Abc => "abc",
            Self::Service => "service",
        }
    }
}

/// Declarative hosting constraints in `ape.plugin/v2` manifests.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostingSpec {
    pub supported: Vec<HostingMode>,
    pub default: HostingMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abi: Option<String>,
}

impl HostingSpec {
    /// Validates internal consistency and compatibility with `state_model`.
    pub fn verify(&self, state_model: Option<StateModel>) -> Result<(), Error> {
        if self.supported.is_empty() {
            return Err(Error::Manifest(
                "hosting.supported must not be empty".into(),
            ));
        }
        let mut seen = BTreeSet::new();
        for mode in &self.supported {
            if !seen.insert(mode.as_str()) {
                return Err(Error::Manifest(format!(
                    "duplicate hosting mode `{}` in hosting.supported",
                    mode.as_str()
                )));
            }
        }
        if !self.supported.contains(&self.default) {
            return Err(Error::Manifest(format!(
                "hosting.default `{}` must be listed in hosting.supported",
                self.default.as_str()
            )));
        }
        if state_model.is_some_and(StateModel::requires_service)
            && (self.supported != [HostingMode::Service] || self.default != HostingMode::Service)
        {
            return Err(Error::Manifest(
                "shared_state/scheduled plugins may only declare hosting.supported = [\"service\"]"
                    .into(),
            ));
        }
        if let Some(abi) = &self.abi {
            if !valid_abi_id(abi) {
                return Err(Error::Manifest(format!("invalid hosting.abi `{abi}`")));
            }
        }
        Ok(())
    }

    /// Canonical compact representation used in `ape.sig/v2` signing preimages.
    pub fn canonical_summary(&self) -> String {
        let mut modes: Vec<&str> = self.supported.iter().map(|m| m.as_str()).collect();
        modes.sort_unstable();
        format!(
            "supported={}|default={}|abi={}",
            modes.join(","),
            self.default.as_str(),
            self.abi.as_deref().unwrap_or("")
        )
    }
}

/// Resolves the effective hosting mode given plugin declarations, optional host/user
/// override, and whether the current trust policy allows in-process `cdylib` loading.
pub fn resolve_effective_hosting_mode(
    state_model: Option<StateModel>,
    hosting: Option<&HostingSpec>,
    requested_override: Option<HostingMode>,
    trust_allows_inproc_cdylib: bool,
) -> Result<HostingMode, Error> {
    if let Some(spec) = hosting {
        spec.verify(state_model)?;
    }
    let candidate = requested_override.unwrap_or_else(|| {
        if let Some(spec) = hosting {
            spec.default
        } else if state_model.is_some_and(StateModel::requires_service) {
            HostingMode::Service
        } else {
            HostingMode::Abc
        }
    });
    if let Some(spec) = hosting {
        if !spec.supported.contains(&candidate) {
            return Err(Error::Compatibility(format!(
                "hosting mode `{}` is not supported by plugin",
                candidate.as_str()
            )));
        }
    }
    if state_model.is_some_and(StateModel::requires_service) && candidate != HostingMode::Service {
        return Err(Error::Permission(format!(
            "state_model `{}` requires hosting mode `service`, refusing `{}`",
            state_model.unwrap().as_str(),
            candidate.as_str()
        )));
    }
    if candidate == HostingMode::Cdylib && !trust_allows_inproc_cdylib {
        return Err(Error::Permission(
            "trust policy forbids in-process cdylib hosting; use `abc` or isolated `service`"
                .into(),
        ));
    }
    Ok(candidate)
}

/// One target-triple dynamic library artifact entry inside `native_manifest.json`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeArtifactEntry {
    pub file: String,
    pub sha256: String,
}

/// Manifest carried by `Payload::NativeCdylib` (`native_manifest.json`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCdylibManifest {
    pub schema: String,
    pub abi: String,
    pub artifacts: BTreeMap<String, NativeArtifactEntry>,
}

impl NativeCdylibManifest {
    pub fn asset_entries(&self) -> Vec<(&str, &str)> {
        self.artifacts
            .values()
            .map(|entry| (entry.file.as_str(), entry.sha256.as_str()))
            .collect()
    }

    pub fn asset_sha256_digests(&self) -> Vec<&str> {
        self.artifacts
            .values()
            .map(|entry| entry.sha256.as_str())
            .collect()
    }

    pub fn artifact_for_target(&self, target: &str) -> Option<&NativeArtifactEntry> {
        self.artifacts.get(target)
    }
}

/// Parses and validates a `native_manifest.json` payload.
pub fn parse_native_cdylib_manifest(bytes: &[u8]) -> Result<NativeCdylibManifest, Error> {
    if bytes.len() > MAX_NATIVE_CDYLIB_MANIFEST_BYTES {
        return Err(Error::Budget("native cdylib manifest bytes"));
    }
    let manifest: NativeCdylibManifest =
        serde_json::from_slice(bytes).map_err(|err| Error::Manifest(err.to_string()))?;
    if manifest.schema != NATIVE_CDYLIB_MANIFEST_SCHEMA {
        return Err(Error::Compatibility(format!(
            "unsupported native cdylib manifest schema `{}`",
            manifest.schema
        )));
    }
    if !valid_abi_id(&manifest.abi) {
        return Err(Error::Manifest(format!(
            "invalid native cdylib abi `{}`",
            manifest.abi
        )));
    }
    if manifest.artifacts.is_empty() {
        return Err(Error::Manifest(
            "native cdylib manifest requires at least one target artifact".into(),
        ));
    }
    if manifest.artifacts.len() > MAX_NATIVE_CDYLIB_ARTIFACTS {
        return Err(Error::Budget("native cdylib artifacts"));
    }
    let mut seen_files = BTreeSet::new();
    for (target, entry) in &manifest.artifacts {
        if !valid_target_triple(target) {
            return Err(Error::Manifest(format!(
                "invalid native cdylib target triple `{target}`"
            )));
        }
        if !is_safe_rel_path(&entry.file)
            || !entry.file.starts_with("native/")
            || !has_native_lib_extension(&entry.file)
        {
            return Err(Error::Manifest(format!(
                "native cdylib artifact path `{}` must be a safe native/*.{{dll,so,dylib}} path",
                entry.file
            )));
        }
        if !seen_files.insert(entry.file.as_str()) {
            return Err(Error::Manifest(format!(
                "duplicate native cdylib artifact file `{}`",
                entry.file
            )));
        }
        if !is_valid_sha256_hex(&entry.sha256) {
            return Err(Error::Integrity);
        }
    }
    Ok(manifest)
}

/// Validates permissions required for an `explorer.preview/v1` contribution.
pub fn validate_preview_permissions(
    point: &str,
    payload: Payload,
    granted: &[String],
) -> Result<(), Error> {
    if point != EXPLORER_PREVIEW_POINT {
        return Ok(());
    }
    let perms: BTreeSet<&str> = granted.iter().map(String::as_str).collect();
    if payload == Payload::NativeCdylib && !perms.contains(CAP_CODE_NATIVE_CDYLIB) {
        return Err(Error::Permission(format!(
            "native_cdylib payload requires {CAP_CODE_NATIVE_CDYLIB} permission"
        )));
    }
    if payload == Payload::Abc && !perms.contains("code.abc") {
        return Err(Error::Permission(
            "explorer.preview/v1 abc payload requires code.abc permission".into(),
        ));
    }
    Ok(())
}

/// Runtime capability gate invoked by an AutoExplorer host before dispatching a preview request.
pub fn require_preview_runtime_capabilities(
    granted: &BTreeSet<String>,
    payload: Payload,
) -> Result<(), Error> {
    require_capability(granted, CAP_PREVIEW_FILE_READ)?;
    require_capability(granted, CAP_UI_RENDER)?;
    match payload {
        Payload::NativeCdylib => require_capability(granted, CAP_CODE_NATIVE_CDYLIB)?,
        Payload::Abc => require_capability(granted, "code.abc")?,
        Payload::Resource => {}
        Payload::Source | Payload::TreesitterQuery => {
            return Err(Error::Compatibility(format!(
                "{EXPLORER_PREVIEW_POINT} does not allow payload {payload:?}"
            )));
        }
    }
    Ok(())
}

fn valid_abi_id(abi: &str) -> bool {
    !abi.is_empty()
        && abi.len() <= 64
        && !abi.contains("..")
        && abi.as_bytes()[0].is_ascii_alphanumeric()
        && abi.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-' | b'/')
        })
}

fn valid_target_triple(target: &str) -> bool {
    !target.is_empty()
        && target.len() <= 64
        && target.bytes().filter(|&b| b == b'-').count() >= 2
        && target.split('-').all(|seg| !seg.is_empty())
        && target.as_bytes()[0].is_ascii_alphanumeric()
        && target
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

fn has_native_lib_extension(path: &str) -> bool {
    path.ends_with(".dll") || path.ends_with(".so") || path.ends_with(".dylib")
}
