use crate::store::{atomic_write, open_distribution, valid_key, MAX_CATALOG, MAX_MANIFEST};
use crate::{Catalog, Command, Error, PackageStore, Payload};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

const REMOTE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_PAYLOAD_DOWNLOAD: usize = 256 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RemoteConfig {
    pub source_url: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RemoteCatalog {
    pub schema: String,
    pub source: String,
    pub entries: Vec<RemoteEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RemoteEntry {
    pub id: String,
    pub version: String,
    pub point: String,
    pub language: String,
    pub suffix: String,
    pub payload: Payload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    pub digest: String,
    pub manifest_path: String,
    pub payload_path: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RemotePackageStatus {
    pub id: String,
    pub version: String,
    pub point: String,
    pub language: String,
    pub suffix: String,
    pub payload: Payload,
    pub publisher: Option<String>,
    pub digest: String,
    pub installed_version: Option<String>,
    pub active: bool,
    pub authorized: bool,
    pub pending_version: Option<String>,
    pub cached: bool,
}

fn normalize_base_url(raw: &str) -> Result<String, Error> {
    let trimmed = raw.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| Error::Trust("only http:// or https:// remote sources are supported".into()))?;
    if rest.is_empty()
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains('@')
        || rest.bytes().any(|b| b.is_ascii_control() || b == b' ')
    {
        return Err(Error::Trust("invalid remote source url".into()));
    }
    Ok(trimmed.to_string())
}

fn validate_rel_path(rel: &str) -> Result<&str, Error> {
    let cleaned = rel.trim_start_matches("./");
    if cleaned.is_empty()
        || cleaned.starts_with('/')
        || cleaned.contains('\\')
        || cleaned.contains(':')
        || cleaned.contains('?')
        || cleaned.contains('#')
        || cleaned.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Err(Error::Manifest(format!("invalid remote relative path: {rel}")));
    }
    Ok(cleaned)
}

fn parse_http_url(url: &str) -> Result<(String, u16, String, String), Error> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| Error::Trust("only http:// urls are supported".into()))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = if let Some((h, p)) = authority.rsplit_once(':') {
        let port: u16 = p
            .parse()
            .map_err(|_| Error::Trust("invalid port in remote url".into()))?;
        (h.to_string(), port)
    } else {
        (authority.to_string(), 80)
    };
    if host.is_empty() {
        return Err(Error::Trust("empty host in remote url".into()));
    }
    Ok((host, port, authority.to_string(), path.to_string()))
}

pub(crate) fn http_get_bounded(url: &str, max_bytes: usize) -> Result<Vec<u8>, Error> {
    http_get_bounded_with_roots(url, max_bytes, None)
}

pub(crate) fn http_get_bounded_with_roots(
    url: &str,
    max_bytes: usize,
    extra_roots: Option<&rustls::RootCertStore>,
) -> Result<Vec<u8>, Error> {
    if url.starts_with("https://") {
        return https_get_bounded(url, max_bytes, extra_roots);
    }
    let (host, port, authority, path) = parse_http_url(url)?;
    let addr = (host.as_str(), port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| Error::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "resolve failed")))?;
    let mut stream = TcpStream::connect_timeout(&addr, REMOTE_TIMEOUT)?;
    stream.set_read_timeout(Some(REMOTE_TIMEOUT))?;
    stream.set_write_timeout(Some(REMOTE_TIMEOUT))?;

    let req = format!("GET {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes())?;

    let mut raw = Vec::new();
    let cap = max_bytes.saturating_add(16 * 1024);
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        if raw.len() + n > cap {
            return Err(Error::Budget("remote download bytes"));
        }
        raw.extend_from_slice(&chunk[..n]);
    }

    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| Error::Resource("malformed http response".into()))?;
    let head = std::str::from_utf8(&raw[..header_end])
        .map_err(|_| Error::Resource("non-utf8 http headers".into()))?;
    let body = &raw[header_end + 4..];

    let mut lines = head.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| Error::Resource("missing http status line".into()))?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| Error::Resource("invalid http status line".into()))?;
    if (300..400).contains(&status_code) {
        return Err(Error::Trust("http redirect refused".into()));
    }
    if status_code != 200 {
        return Err(Error::Resource(format!("http status {status_code}")));
    }

    let mut content_length: Option<usize> = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                let len: usize = value
                    .trim()
                    .parse()
                    .map_err(|_| Error::Resource("invalid content-length".into()))?;
                if len > max_bytes {
                    return Err(Error::Budget("remote download bytes"));
                }
                content_length = Some(len);
            }
        }
    }
    if body.len() > max_bytes {
        return Err(Error::Budget("remote download bytes"));
    }
    if let Some(expected) = content_length {
        if body.len() != expected {
            return Err(Error::Integrity);
        }
    }
    Ok(body.to_vec())
}

fn https_get_bounded(
    url: &str,
    max_bytes: usize,
    extra_roots: Option<&rustls::RootCertStore>,
) -> Result<Vec<u8>, Error> {
    let roots = match extra_roots {
        Some(custom) => custom.clone(),
        None => {
            let mut store = rustls::RootCertStore::empty();
            store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            store
        }
    };
    let tls_config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| Error::Trust(format!("tls config error: {e}")))?
    .with_root_certificates(roots)
    .with_no_client_auth();

    let agent = ureq::AgentBuilder::new()
        .tls_config(std::sync::Arc::new(tls_config))
        .redirects(0)
        .timeout(REMOTE_TIMEOUT)
        .build();

    let resp = match agent.get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            if (300..400).contains(&code) {
                return Err(Error::Trust("http redirect refused".into()));
            }
            return Err(Error::Resource(format!("http status {code}")));
        }
        Err(ureq::Error::Transport(t)) => {
            return Err(Error::Trust(format!("https transport error: {t}")));
        }
    };
    if (300..400).contains(&resp.status()) {
        return Err(Error::Trust("http redirect refused".into()));
    }
    let content_length = resp
        .header("content-length")
        .and_then(|v| v.trim().parse::<usize>().ok());
    if let Some(len) = content_length {
        if len > max_bytes {
            return Err(Error::Budget("remote download bytes"));
        }
    }
    let mut out = Vec::new();
    resp.into_reader()
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut out)?;
    if out.len() > max_bytes {
        return Err(Error::Budget("remote download bytes"));
    }
    if let Some(expected) = content_length {
        if out.len() != expected {
            return Err(Error::Integrity);
        }
    }
    Ok(out)
}

impl PackageStore {
    pub fn remote_config(&self) -> Result<Option<RemoteConfig>, Error> {
        let path = self.root().join("remote.json");
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        if bytes.len() > MAX_MANIFEST {
            return Err(Error::Budget("remote config bytes"));
        }
        let cfg: RemoteConfig =
            serde_json::from_slice(&bytes).map_err(|err| Error::Manifest(err.to_string()))?;
        Ok(Some(RemoteConfig {
            source_url: normalize_base_url(&cfg.source_url)?,
        }))
    }

    pub fn set_remote_source(&self, base_url: &str) -> Result<RemoteConfig, Error> {
        let cfg = RemoteConfig {
            source_url: normalize_base_url(base_url)?,
        };
        fs::create_dir_all(self.root())?;
        let bytes =
            serde_json::to_vec_pretty(&cfg).map_err(|err| Error::Manifest(err.to_string()))?;
        atomic_write(&self.root().join("remote.json"), &bytes)?;
        Ok(cfg)
    }

    pub fn fetch_remote_catalog(
        &self,
        expected_source: Option<&str>,
    ) -> Result<RemoteCatalog, Error> {
        let cfg = self
            .remote_config()?
            .ok_or_else(|| Error::Trust("no remote source configured".into()))?;
        if let Some(expected) = expected_source {
            let norm = normalize_base_url(expected)?;
            if norm != cfg.source_url {
                return Err(Error::Trust(format!(
                    "unconfigured remote source {norm}, expected {}",
                    cfg.source_url
                )));
            }
        }
        let bytes = http_get_bounded(&format!("{}/catalog.json", cfg.source_url), MAX_CATALOG)?;
        let catalog: RemoteCatalog =
            serde_json::from_slice(&bytes).map_err(|err| Error::Manifest(err.to_string()))?;
        if catalog.schema != "ape.remote-catalog/v1" {
            return Err(Error::Compatibility(catalog.schema));
        }
        let catalog_source = normalize_base_url(&catalog.source)?;
        if catalog_source != cfg.source_url {
            return Err(Error::Trust(format!(
                "remote catalog source {} does not match configured {}",
                catalog_source, cfg.source_url
            )));
        }
        let mut seen = BTreeSet::new();
        for entry in &catalog.entries {
            if !valid_key(&entry.id)
                || !valid_key(&entry.version)
                || entry.digest.len() != 64
                || !entry.digest.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err(Error::Manifest("invalid remote catalog entry".into()));
            }
            validate_rel_path(&entry.manifest_path)?;
            validate_rel_path(&entry.payload_path)?;
            if !seen.insert((entry.id.clone(), entry.version.clone())) {
                return Err(Error::Conflict(format!(
                    "duplicate remote entry {}@{}",
                    entry.id, entry.version
                )));
            }
        }
        Ok(catalog)
    }

    pub fn remote_list(&self) -> Result<Vec<RemotePackageStatus>, Error> {
        let remote = self.fetch_remote_catalog(None)?;
        let local = self.catalog()?;
        let mut out = Vec::with_capacity(remote.entries.len());
        for entry in remote.entries {
            let installed_version = local.active_version(&entry.id).map(str::to_string);
            let active = installed_version.as_deref() == Some(entry.version.as_str());
            let authorized = local.is_authorized(&entry.id).unwrap_or(false);
            let pending_version = local.pending_for(&entry.id).map(|p| p.version().to_string());
            let cached = self.cache_dir(&entry.digest).join("plugin.atom").exists();
            out.push(RemotePackageStatus {
                id: entry.id,
                version: entry.version,
                point: entry.point,
                language: entry.language,
                suffix: entry.suffix,
                payload: entry.payload,
                publisher: entry.publisher,
                digest: entry.digest,
                installed_version,
                active,
                authorized,
                pending_version,
                cached,
            });
        }
        Ok(out)
    }

    pub fn remote_stage(&self, id: &str, version: &str) -> Result<(PathBuf, bool), Error> {
        let cfg = self
            .remote_config()?
            .ok_or_else(|| Error::Trust("no remote source configured".into()))?;
        let remote = self.fetch_remote_catalog(Some(&cfg.source_url))?;
        let entry = remote
            .entries
            .into_iter()
            .find(|e| e.id == id && e.version == version)
            .ok_or_else(|| Error::Conflict(format!("remote package {id}@{version} not found")))?;

        let trust = self.trust_config()?;
        let cache_dir = self.cache_dir(&entry.digest);
        if cache_dir.join("plugin.atom").exists() {
            if let Ok((pkg, _)) = open_distribution(&cache_dir) {
                if pkg.id() == entry.id
                    && pkg.version() == entry.version
                    && pkg.digest() == entry.digest
                    && pkg.publisher() == entry.publisher.as_deref()
                {
                    trust.verify_package(&pkg)?;
                    return Ok((cache_dir, true));
                }
            }
        }

        let manifest_rel = validate_rel_path(&entry.manifest_path)?;
        let payload_rel = validate_rel_path(&entry.payload_path)?;
        let manifest_bytes =
            http_get_bounded(&format!("{}/{manifest_rel}", cfg.source_url), MAX_MANIFEST)?;
        let payload_bytes = http_get_bounded(
            &format!("{}/{payload_rel}", cfg.source_url),
            MAX_PAYLOAD_DOWNLOAD,
        )?;

        fs::create_dir_all(self.root())?;
        let stage = tempfile::tempdir_in(self.root())?;
        fs::write(stage.path().join("plugin.atom"), &manifest_bytes)?;
        let payload_name = entry.payload.filename_for(&entry.point);
        fs::write(stage.path().join(payload_name), &payload_bytes)?;

        let (pkg, verified_bytes) = open_distribution(stage.path())?;
        if pkg.id() != entry.id
            || pkg.version() != entry.version
            || pkg.digest() != entry.digest
            || pkg.publisher() != entry.publisher.as_deref()
            || pkg.point() != entry.point
            || pkg.payload() != entry.payload
        {
            return Err(Error::Manifest(
                "remote manifest does not match catalog entry".into(),
            ));
        }
        trust.verify_package(&pkg)?;

        fs::create_dir_all(&cache_dir)?;
        atomic_write(&cache_dir.join(payload_name), &verified_bytes)?;
        atomic_write(&cache_dir.join("plugin.atom"), &manifest_bytes)?;
        Ok((cache_dir, false))
    }

    pub fn remote_install_with<F>(
        &self,
        id: &str,
        version: &str,
        admit: F,
    ) -> Result<(Catalog, bool), Error>
    where
        F: FnMut(&crate::Package, &[u8]) -> Result<(), Error>,
    {
        let (staged, cache_hit) = self.remote_stage(id, version)?;
        let rev = self.catalog()?.revision();
        let cat = self.apply_with(rev, Command::Install(&staged), admit)?;
        Ok((cat, cache_hit))
    }

    pub fn remote_update_with<F>(
        &self,
        id: &str,
        version: &str,
        admit: F,
    ) -> Result<(Catalog, bool), Error>
    where
        F: FnMut(&crate::Package, &[u8]) -> Result<(), Error>,
    {
        let (staged, cache_hit) = self.remote_stage(id, version)?;
        let rev = self.catalog()?.revision();
        let cat = self.apply_with(rev, Command::Update(&staged), admit)?;
        Ok((cat, cache_hit))
    }

    fn cache_dir(&self, digest: &str) -> PathBuf {
        self.root().join("cache").join(digest)
    }
}
