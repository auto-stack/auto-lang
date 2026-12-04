use crate::remote::RemoteEntry;
use crate::store::{atomic_write, valid_key};
use crate::trust::{verify_ed25519, KeyPairFile};
use crate::{Catalog, Command, Error, Package, PackageStore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteSource {
    pub id: String,
    pub url: String,
    pub priority: i32,
    #[serde(default)]
    pub allow_override: bool,
    pub root_key_id: String,
    pub root_pubkey_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRegistry {
    pub schema: String,
    #[serde(default)]
    pub sources: Vec<RemoteSource>,
    #[serde(default)]
    pub watermarks: BTreeMap<String, u64>,
    #[serde(default)]
    pub pinned_sources: BTreeMap<String, String>,
}

impl Default for SourceRegistry {
    fn default() -> Self {
        Self {
            schema: "ape.sources/v1".into(),
            sources: Vec::new(),
            watermarks: BTreeMap::new(),
            pinned_sources: BTreeMap::new(),
        }
    }
}

pub fn validate_marketplace_url(url: &str) -> Result<(), Error> {
    if url.is_empty()
        || url.len() > 256
        || url.contains('?')
        || url.contains('#')
        || url.contains('@')
        || url.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err(Error::Manifest(format!("invalid marketplace url {url}")));
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or("");
        if host.is_empty() {
            return Err(Error::Manifest("empty marketplace host".into()));
        }
        return Ok(());
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("");
        let host = host_port.split(':').next().unwrap_or("");
        if host == "127.0.0.1" || host == "localhost" {
            return Ok(());
        }
        return Err(Error::Trust(format!(
            "non-loopback marketplace source requires https:// ({url})"
        )));
    }
    Err(Error::Manifest(format!("unsupported marketplace scheme {url}")))
}

impl SourceRegistry {
    pub fn load(root: &Path) -> Result<Self, Error> {
        let path = root.join("remote_sources.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = fs::read(path)?;
        let reg: Self =
            serde_json::from_slice(&bytes).map_err(|err| Error::Manifest(err.to_string()))?;
        if reg.schema != "ape.sources/v1" {
            return Err(Error::Compatibility(reg.schema));
        }
        Ok(reg)
    }

    pub fn save(&self, root: &Path) -> Result<(), Error> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|err| Error::Manifest(err.to_string()))?;
        atomic_write(&root.join("remote_sources.json"), &bytes)
    }

    pub fn upsert_source(&mut self, source: RemoteSource) -> Result<(), Error> {
        if !valid_key(&source.id) || !valid_key(&source.root_key_id) {
            return Err(Error::Manifest("invalid remote source id or key_id".into()));
        }
        validate_marketplace_url(&source.url)?;
        if let Some(existing) = self.sources.iter_mut().find(|s| s.id == source.id) {
            *existing = source;
        } else {
            self.sources.push(source);
        }
        self.sources.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedRemoteCatalog {
    pub schema: String,
    pub source_id: String,
    pub catalog_version: u64,
    pub expires_at: u64,
    pub key_id: String,
    pub signature_hex: String,
    pub entries: Vec<RemoteEntry>,
}

pub fn tuf_catalog_preimage(cat: &SignedRemoteCatalog) -> Result<Vec<u8>, Error> {
    let mut entries = cat.entries.clone();
    entries.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.version.cmp(&b.version)));
    let entries_json =
        serde_json::to_string(&entries).map_err(|err| Error::Manifest(err.to_string()))?;
    Ok(format!(
        "ape.tuf-catalog/v1\nsource_id={}\ncatalog_version={}\nexpires_at={}\nkey_id={}\nentries={}\n",
        cat.source_id, cat.catalog_version, cat.expires_at, cat.key_id, entries_json
    )
    .into_bytes())
}

pub fn sign_tuf_catalog(
    source_id: &str,
    catalog_version: u64,
    expires_at: u64,
    entries: Vec<RemoteEntry>,
    keypair: &KeyPairFile,
) -> Result<SignedRemoteCatalog, Error> {
    let mut cat = SignedRemoteCatalog {
        schema: "ape.tuf-catalog/v1".into(),
        source_id: source_id.into(),
        catalog_version,
        expires_at,
        key_id: keypair.key_id.clone(),
        signature_hex: String::new(),
        entries,
    };
    let preimage = tuf_catalog_preimage(&cat)?;
    cat.signature_hex = keypair.sign(&preimage)?;
    Ok(cat)
}

pub fn verify_and_advance_tuf_catalog(
    registry: &mut SourceRegistry,
    signed: &SignedRemoteCatalog,
    now_epoch_secs: u64,
) -> Result<(), Error> {
    if signed.schema != "ape.tuf-catalog/v1" {
        return Err(Error::Compatibility(signed.schema.clone()));
    }
    let Some(source) = registry
        .sources
        .iter()
        .find(|s| s.id == signed.source_id)
        .cloned()
    else {
        return Err(Error::Trust(format!(
            "unknown marketplace source {}",
            signed.source_id
        )));
    };
    if signed.key_id != source.root_key_id {
        return Err(Error::Trust("tuf catalog key_id mismatch".into()));
    }
    let preimage = tuf_catalog_preimage(signed)?;
    verify_ed25519(&source.root_pubkey_hex, &preimage, &signed.signature_hex)?;
    if signed.expires_at <= now_epoch_secs {
        return Err(Error::Trust("tuf catalog expired".into()));
    }
    let min_ver = registry.watermarks.get(&source.id).copied().unwrap_or(0);
    if signed.catalog_version < min_ver {
        return Err(Error::Trust(format!(
            "tuf catalog downgrade rejected: {} < {}",
            signed.catalog_version, min_ver
        )));
    }
    for entry in &signed.entries {
        if let Some(pinned) = registry.pinned_sources.get(&entry.id) {
            if pinned != &source.id && !source.allow_override {
                return Err(Error::Conflict(format!(
                    "cross-source hijack rejected: {} pinned to {}, offered by {}",
                    entry.id, pinned, source.id
                )));
            }
        }
    }
    registry
        .watermarks
        .insert(source.id.clone(), signed.catalog_version);
    for entry in &signed.entries {
        if !registry.pinned_sources.contains_key(&entry.id) || source.allow_override {
            registry
                .pinned_sources
                .insert(entry.id.clone(), source.id.clone());
        }
    }
    Ok(())
}

pub fn sideload_apepkg(
    store: &PackageStore,
    expected_revision: u64,
    apkg_path: &Path,
    admit: impl FnMut(&Package, &[u8]) -> Result<(), Error>,
) -> Result<Catalog, Error> {
    store.apply_with(expected_revision, Command::Install(apkg_path), admit)
}

/// Fetches a signed TUF-lite catalog over HTTPS/HTTP, verifies its signature/expiry/watermark,
/// and advances `registry` watermarks & source pins in memory.
pub fn fetch_and_verify_tuf_catalog_with_roots(
    registry: &mut SourceRegistry,
    source_id: &str,
    catalog_url: &str,
    now_epoch_secs: u64,
    extra_roots: Option<&rustls::RootCertStore>,
) -> Result<SignedRemoteCatalog, Error> {
    validate_marketplace_url(catalog_url)?;
    let raw = crate::remote::http_get_bounded_with_roots(
        catalog_url,
        crate::store::MAX_CATALOG,
        extra_roots,
    )?;
    let signed: SignedRemoteCatalog =
        serde_json::from_slice(&raw).map_err(|e| Error::Resource(e.to_string()))?;
    if signed.source_id != source_id {
        return Err(Error::Trust(format!(
            "catalog source_id mismatch: expected {}, got {}",
            source_id, signed.source_id
        )));
    }
    verify_and_advance_tuf_catalog(registry, &signed, now_epoch_secs)?;
    Ok(signed)
}

pub fn fetch_and_verify_tuf_catalog(
    registry: &mut SourceRegistry,
    source_id: &str,
    catalog_url: &str,
    now_epoch_secs: u64,
) -> Result<SignedRemoteCatalog, Error> {
    fetch_and_verify_tuf_catalog_with_roots(registry, source_id, catalog_url, now_epoch_secs, None)
}

/// Downloads and installs an `.apepkg` package from a verified TUF-lite HTTPS/HTTP source.
pub fn install_from_tuf_source_with_roots(
    store: &PackageStore,
    registry: &mut SourceRegistry,
    source_id: &str,
    catalog_url: &str,
    pkg_id: &str,
    version: &str,
    now_epoch_secs: u64,
    extra_roots: Option<&rustls::RootCertStore>,
    admit: impl FnMut(&Package, &[u8]) -> Result<(), Error>,
) -> Result<Catalog, Error> {
    let signed = fetch_and_verify_tuf_catalog_with_roots(
        registry,
        source_id,
        catalog_url,
        now_epoch_secs,
        extra_roots,
    )?;
    let entry = signed
        .entries
        .iter()
        .find(|e| e.id == pkg_id && e.version == version)
        .ok_or_else(|| Error::Resource(format!("package {pkg_id}@{version} not in catalog")))?;
    validate_marketplace_url(&entry.payload_path)?;
    let bytes = crate::remote::http_get_bounded_with_roots(
        &entry.payload_path,
        256 * 1024,
        extra_roots,
    )?;
    use sha2::{Digest, Sha256};
    let actual_hex: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual_hex != entry.digest.to_ascii_lowercase() {
        return Err(Error::Integrity);
    }
    let stage = tempfile::tempdir_in(store.root())?;
    let pkg_path = stage.path().join(format!("{pkg_id}-{version}.apepkg"));
    fs::write(&pkg_path, &bytes)?;
    let rev = store.catalog()?.revision();
    sideload_apepkg(store, rev, &pkg_path, admit)
}
