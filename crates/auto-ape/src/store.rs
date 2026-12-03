use crate::trust::{KeyPairFile, TrustConfig};
use crate::{
    validate_query_source, Error, OutlineProvider, OutlineRules, Provider, Rules, MAX_QUERY_BYTES,
    OUTLINE_POINT, SYNTAX_POINT,
};
use auto_atom::AtomParser;
use auto_val::AtomSource;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub(crate) const MAX_MANIFEST: usize = 2 * 1024;
pub(crate) const MAX_CATALOG: usize = 128 * 1024;
const MAX_PLUGINS: usize = 32;
const MAX_PAYLOAD: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Payload {
    Resource,
    Source,
    Abc,
    TreesitterQuery,
}

impl Payload {
    pub(crate) fn filename_for(self, point: &str) -> &'static str {
        match (self, point) {
            (Self::Resource, OUTLINE_POINT) => "outline.json",
            (Self::Resource, _) => "syntax.json",
            (Self::Source, _) => "highlight.at",
            (Self::Abc, _) => "highlight.abc",
            (Self::TreesitterQuery, _) => "highlights.scm",
        }
    }

    fn size_limit(self) -> usize {
        match self {
            Self::Resource => Rules::MAX_BYTES.max(OutlineRules::MAX_BYTES),
            Self::Source | Self::Abc => MAX_PAYLOAD,
            Self::TreesitterQuery => MAX_QUERY_BYTES,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    schema: String,
    id: String,
    version: String,
    point: String,
    language: String,
    suffix: String,
    payload: Payload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    publisher: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    permissions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parser_abi: Option<u32>,
}

pub(crate) fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_' | b'.')
        })
        && s.as_bytes()[0].is_ascii_alphanumeric()
}

impl Declaration {
    fn verify(&self) -> Result<(), Error> {
        if self.schema != "ape.plugin/v1"
            || (self.point != SYNTAX_POINT && self.point != OUTLINE_POINT)
        {
            return Err(Error::Compatibility(self.point.clone()));
        }
        if !valid_key(&self.id)
            || !valid_key(&self.version)
            || !valid_key(&self.language)
            || !self
                .suffix
                .strip_prefix('.')
                .is_some_and(|s| valid_key(s) && !s.contains('.'))
        {
            return Err(Error::Manifest("invalid identity or suffix".into()));
        }
        if let Some(host) = &self.host {
            if !valid_key(host) {
                return Err(Error::Manifest("invalid host".into()));
            }
        }
        if let Some(publisher) = &self.publisher {
            if !valid_key(publisher) {
                return Err(Error::Manifest("invalid publisher".into()));
            }
        }
        if self.permissions.len() > 16 || self.permissions.iter().any(|p| !valid_key(p)) {
            return Err(Error::Manifest("invalid permissions".into()));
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
                if self.point == OUTLINE_POINT {
                    return Err(Error::Compatibility(
                        "editor.outline/v1 supports resource payload".into(),
                    ));
                }
                if self.parser.is_some() || self.parser_abi.is_some() {
                    return Err(Error::Manifest(
                        "parser metadata is only valid for treesitter_query payload".into(),
                    ));
                }
            }
            Payload::Resource => {
                if self.parser.is_some() || self.parser_abi.is_some() {
                    return Err(Error::Manifest(
                        "parser metadata is only valid for treesitter_query payload".into(),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    declaration: Declaration,
    digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signature: Option<String>,
}

impl Package {
    pub fn id(&self) -> &str {
        &self.declaration.id
    }
    pub fn version(&self) -> &str {
        &self.declaration.version
    }
    pub fn language(&self) -> &str {
        &self.declaration.language
    }
    pub fn point(&self) -> &str {
        &self.declaration.point
    }
    pub fn suffix(&self) -> &str {
        &self.declaration.suffix
    }
    pub fn host(&self) -> Option<&str> {
        self.declaration.host.as_deref()
    }
    pub fn publisher(&self) -> Option<&str> {
        self.declaration.publisher.as_deref()
    }
    pub fn permissions(&self) -> &[String] {
        &self.declaration.permissions
    }
    pub fn key_id(&self) -> Option<&str> {
        self.key_id.as_deref()
    }
    pub fn signature(&self) -> Option<&str> {
        self.signature.as_deref()
    }
    pub fn payload(&self) -> Payload {
        self.declaration.payload
    }
    pub fn parser(&self) -> Option<&str> {
        self.declaration.parser.as_deref()
    }
    pub fn parser_abi(&self) -> Option<u32> {
        self.declaration.parser_abi
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn signing_preimage(&self) -> Vec<u8> {
        let mut perms: Vec<&str> = self
            .declaration
            .permissions
            .iter()
            .map(String::as_str)
            .collect();
        perms.sort_unstable();
        perms.dedup();
        let payload_name = match self.declaration.payload {
            Payload::Resource => "resource",
            Payload::Source => "source",
            Payload::Abc => "abc",
            Payload::TreesitterQuery => "treesitter_query",
        };
        format!(
            "ape.sig/v1\nschema={}\nid={}\nversion={}\npublisher={}\nkey_id={}\npoint={}\nhost={}\nlanguage={}\nsuffix={}\npayload={}\npermissions={}\ndigest={}\n",
            self.declaration.schema,
            self.declaration.id,
            self.declaration.version,
            self.declaration.publisher.as_deref().unwrap_or(""),
            self.key_id.as_deref().unwrap_or(""),
            self.declaration.point,
            self.declaration.host.as_deref().unwrap_or(""),
            self.declaration.language,
            self.declaration.suffix,
            payload_name,
            perms.join(","),
            self.digest,
        )
        .into_bytes()
    }

    fn verify(&self) -> Result<(), Error> {
        self.declaration.verify()?;
        if self.digest.len() != 64 || !self.digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::Integrity);
        }
        Ok(())
    }
}

fn default_authorized() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Versions {
    active: Package,
    previous: Option<Package>,
    generation: u64,
    #[serde(default = "default_authorized")]
    authorized: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    granted_permissions: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<Package>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Catalog {
    revision: u64,
    #[serde(default)]
    policy_version: u64,
    plugins: BTreeMap<String, Versions>,
}

impl Catalog {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn policy_version(&self) -> u64 {
        self.policy_version
    }

    pub fn active_version(&self, id: &str) -> Option<&str> {
        self.plugins.get(id).map(|record| record.active.version())
    }

    pub fn pending_for(&self, id: &str) -> Option<&Package> {
        self.plugins.get(id).and_then(|record| record.pending.as_ref())
    }

    pub fn granted_permissions(&self, id: &str) -> Option<&BTreeSet<String>> {
        self.plugins.get(id).map(|record| &record.granted_permissions)
    }

    pub fn is_active(&self, generation: u64) -> bool {
        self.plugins
            .values()
            .any(|record| record.authorized && record.generation == generation)
    }

    pub fn is_authorized(&self, id: &str) -> Option<bool> {
        self.plugins.get(id).map(|record| record.authorized)
    }

    pub fn select(&self, suffix: &str) -> Result<Option<(&Package, u64)>, Error> {
        self.select_for_point(SYNTAX_POINT, suffix)
    }

    pub fn select_for_point(
        &self,
        point: &str,
        suffix: &str,
    ) -> Result<Option<(&Package, u64)>, Error> {
        let mut candidates = self.plugins.values().filter(|record| {
            record.active.declaration.point == point
                && record
                    .active
                    .declaration
                    .suffix
                    .eq_ignore_ascii_case(suffix)
        });
        let Some(first) = candidates.next() else {
            return Ok(None);
        };
        if candidates.next().is_some() {
            return Err(Error::Conflict(format!(
                "multiple providers for {point} {suffix}"
            )));
        }
        if !first.authorized {
            return Err(Error::Permission(format!(
                "plugin {} is revoked",
                first.active.id()
            )));
        }
        Ok(Some((&first.active, first.generation)))
    }
}

pub enum Command<'a> {
    Install(&'a Path),
    Update(&'a Path),
    ApproveUpdate(&'a str),
    Rollback(&'a str),
    Uninstall(&'a str),
    Authorize(&'a str),
    Revoke(&'a str),
}

#[derive(Clone)]
pub struct PackageStore {
    root: PathBuf,
    host_id: Option<String>,
}

impl PackageStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            host_id: None,
        }
    }

    pub fn for_host(
        root: impl Into<PathBuf>,
        host_id: impl Into<String>,
    ) -> Result<Self, Error> {
        let host_id = host_id.into();
        if !valid_key(&host_id) {
            return Err(Error::Manifest("invalid host_id".into()));
        }
        Ok(Self {
            root: root.into().join("hosts").join(&host_id),
            host_id: Some(host_id),
        })
    }

    pub fn host_id(&self) -> Option<&str> {
        self.host_id.as_deref()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn catalog(&self) -> Result<Catalog, Error> {
        let bytes = match read_bounded(&self.root.join("catalog.json"), MAX_CATALOG) {
            Ok(bytes) => bytes,
            Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(Catalog::default());
            }
            Err(err) => return Err(err),
        };
        let catalog: Catalog =
            serde_json::from_slice(&bytes).map_err(|err| Error::Manifest(err.to_string()))?;
        for (id, record) in &catalog.plugins {
            record.active.verify()?;
            if record.active.id() != id || !(1..=catalog.revision).contains(&record.generation) {
                return Err(Error::Manifest("invalid catalog entry".into()));
            }
            if let Some(previous) = &record.previous {
                previous.verify()?;
                if previous.id() != id {
                    return Err(Error::Manifest("mismatched rollback package".into()));
                }
            }
        }
        Ok(catalog)
    }

    pub fn read_payload(&self, package: &Package) -> Result<Vec<u8>, Error> {
        package.verify()?;
        let bytes = read_bounded(&self.blob(package.digest()), package.payload().size_limit())?;
        verify_digest(package, &bytes)?;
        Ok(bytes)
    }

    /// Compare the catalog revision captured before staging. The lock is OS
    /// owned and released even if a writer exits during staging or publication.
    pub fn apply(&self, expected: u64, command: Command<'_>) -> Result<Catalog, Error> {
        self.apply_with(expected, command, |package, bytes| {
            admit_candidate_for_point(package.point(), package.payload(), bytes)
        })
    }

    pub fn trust_config(&self) -> Result<TrustConfig, Error> {
        let bytes = match read_bounded(&self.root.join("trust.json"), MAX_CATALOG) {
            Ok(bytes) => bytes,
            Err(Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(TrustConfig::default());
            }
            Err(err) => return Err(err),
        };
        serde_json::from_slice(&bytes).map_err(|err| Error::Trust(err.to_string()))
    }

    pub fn update_trust<F>(&self, mutate: F) -> Result<(TrustConfig, Catalog), Error>
    where
        F: FnOnce(&mut TrustConfig) -> Result<(), Error>,
    {
        fs::create_dir_all(&self.root)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("catalog.lock"))?;
        lock.lock()?;

        let mut trust = self.trust_config()?;
        mutate(&mut trust)?;
        trust.policy_version = trust
            .policy_version
            .checked_add(1)
            .ok_or(Error::Budget("policy_version"))?;
        let trust_bytes =
            serde_json::to_vec_pretty(&trust).map_err(|err| Error::Trust(err.to_string()))?;
        atomic_write(&self.root.join("trust.json"), &trust_bytes)?;

        let mut catalog = self.catalog()?;
        let mut changed = false;
        let next_gen = catalog
            .revision
            .checked_add(1)
            .ok_or(Error::Budget("generations"))?;
        for record in catalog.plugins.values_mut() {
            if record.authorized && trust.verify_package(&record.active).is_err() {
                record.authorized = false;
                record.generation = next_gen;
                changed = true;
            }
            if let Some(pending) = &record.pending {
                if trust.verify_package(pending).is_err() {
                    record.pending = None;
                    changed = true;
                }
            }
        }
        catalog.policy_version = trust.policy_version;
        if changed || catalog.revision > 0 || !catalog.plugins.is_empty() {
            catalog.revision = next_gen;
            let bytes =
                serde_json::to_vec(&catalog).map_err(|err| Error::Manifest(err.to_string()))?;
            if bytes.len() > MAX_CATALOG {
                return Err(Error::Budget("catalog bytes"));
            }
            atomic_write(&self.root.join("catalog.json"), &bytes)?;
            self.collect_unreferenced(&catalog);
        }
        Ok((trust, catalog))
    }

    /// Apply a catalog mutation using an additional host-supplied admission hook.
    pub fn apply_with<F>(
        &self,
        expected: u64,
        command: Command<'_>,
        mut admit: F,
    ) -> Result<Catalog, Error>
    where
        F: FnMut(&Package, &[u8]) -> Result<(), Error>,
    {
        fs::create_dir_all(&self.root)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("catalog.lock"))?;
        lock.lock()?;

        let trust = self.trust_config()?;
        let mut catalog = self.catalog()?;
        if expected != catalog.revision {
            return Err(Error::Conflict("catalog changed".into()));
        }
        let generation = catalog
            .revision
            .checked_add(1)
            .ok_or(Error::Budget("generations"))?;
        match command {
            Command::Install(directory) => {
                let (package, bytes) = open_distribution(directory)?;
                if let (Some(store_host), Some(pkg_host)) = (&self.host_id, package.host()) {
                    if store_host != pkg_host {
                        return Err(Error::Compatibility(format!(
                            "package targets host {pkg_host}, not {store_host}"
                        )));
                    }
                }
                if catalog.plugins.contains_key(package.id()) {
                    return Err(Error::Conflict(package.id().into()));
                }
                if catalog.plugins.len() == MAX_PLUGINS {
                    return Err(Error::Budget("installed plugins"));
                }
                trust.verify_package(&package)?;
                admit_candidate_for_point(package.point(), package.payload(), &bytes)?;
                admit(&package, &bytes)?;
                let granted_permissions: BTreeSet<String> =
                    package.permissions().iter().cloned().collect();
                atomic_write(&self.blob(package.digest()), &bytes)?;
                catalog.plugins.insert(
                    package.id().into(),
                    Versions {
                        active: package,
                        previous: None,
                        generation,
                        authorized: true,
                        granted_permissions,
                        pending: None,
                    },
                );
            }
            Command::Update(directory) => {
                let (package, bytes) = open_distribution(directory)?;
                if let (Some(store_host), Some(pkg_host)) = (&self.host_id, package.host()) {
                    if store_host != pkg_host {
                        return Err(Error::Compatibility(format!(
                            "package targets host {pkg_host}, not {store_host}"
                        )));
                    }
                }
                let existing = catalog
                    .plugins
                    .get(package.id())
                    .ok_or_else(|| Error::Conflict(package.id().into()))?;
                trust.verify_package(&package)?;
                admit_candidate_for_point(package.point(), package.payload(), &bytes)?;
                admit(&package, &bytes)?;
                let candidate_perms: BTreeSet<String> =
                    package.permissions().iter().cloned().collect();
                let escalates = !candidate_perms.is_subset(&existing.granted_permissions);
                atomic_write(&self.blob(package.digest()), &bytes)?;
                if escalates {
                    let record = catalog.plugins.get_mut(package.id()).unwrap();
                    record.pending = Some(package);
                } else {
                    let previous = Some(existing.active.clone());
                    let authorized = existing.authorized;
                    let granted_permissions = existing.granted_permissions.clone();
                    catalog.plugins.insert(
                        package.id().into(),
                        Versions {
                            active: package,
                            previous,
                            generation,
                            authorized,
                            granted_permissions,
                            pending: None,
                        },
                    );
                }
            }
            Command::ApproveUpdate(id) => {
                let record = catalog
                    .plugins
                    .get_mut(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                let pending = record
                    .pending
                    .take()
                    .ok_or_else(|| Error::Conflict("no pending update".into()))?;
                trust.verify_package(&pending)?;
                let bytes = self.read_payload(&pending)?;
                admit_candidate_for_point(pending.point(), pending.payload(), &bytes)?;
                admit(&pending, &bytes)?;
                record
                    .granted_permissions
                    .extend(pending.permissions().iter().cloned());
                let old_active = std::mem::replace(&mut record.active, pending);
                record.previous = Some(old_active);
                record.generation = generation;
                record.authorized = true;
            }
            Command::Rollback(id) => {
                let record = catalog
                    .plugins
                    .get_mut(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                let previous = record
                    .previous
                    .as_mut()
                    .ok_or_else(|| Error::Conflict("no prior version".into()))?;
                trust.verify_package(previous)?;
                let bytes = self.read_payload(previous)?;
                admit_candidate_for_point(previous.point(), previous.payload(), &bytes)?;
                admit(previous, &bytes)?;
                std::mem::swap(&mut record.active, previous);
                record.generation = generation;
            }
            Command::Uninstall(id) => {
                if catalog.plugins.remove(id).is_none() {
                    // A previous publication may have retired a blob while
                    // another process still held a non-delete-sharing handle.
                    self.collect_unreferenced(&catalog);
                    return Ok(catalog);
                }
            }
            Command::Authorize(id) => {
                let record = catalog
                    .plugins
                    .get_mut(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                trust.verify_package(&record.active)?;
                record.authorized = true;
                record.generation = generation;
            }
            Command::Revoke(id) => {
                let record = catalog
                    .plugins
                    .get_mut(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                record.authorized = false;
                record.generation = generation;
            }
        }
        catalog.revision = generation;
        catalog.policy_version = trust.policy_version;
        let bytes = serde_json::to_vec(&catalog).map_err(|err| Error::Manifest(err.to_string()))?;
        if bytes.len() > MAX_CATALOG {
            return Err(Error::Budget("catalog bytes"));
        }
        atomic_write(&self.root.join("catalog.json"), &bytes)?;
        self.collect_unreferenced(&catalog);
        Ok(catalog)
    }

    fn blob(&self, digest: &str) -> PathBuf {
        self.root.join(format!("{digest}.blob"))
    }

    fn collect_unreferenced(&self, catalog: &Catalog) {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(digest) = name.to_str().and_then(|name| name.strip_suffix(".blob")) else {
                continue;
            };
            if digest.len() == 64
                && digest.bytes().all(|c| c.is_ascii_hexdigit())
                && !catalog.plugins.values().any(|record| {
                    record.active.digest() == digest
                        || record
                            .previous
                            .as_ref()
                            .is_some_and(|old| old.digest() == digest)
                        || record
                            .pending
                            .as_ref()
                            .is_some_and(|pend| pend.digest() == digest)
                })
            {
                if let Err(error) = fs::remove_file(entry.path()) {
                    if error.kind() != io::ErrorKind::NotFound {
                        eprintln!("ape.cleanup: {digest}: {error}");
                    }
                }
            }
        }
    }
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::Budget("file bytes"));
    }
    Ok(bytes)
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn verify_digest(package: &Package, bytes: &[u8]) -> Result<(), Error> {
    if package.digest != digest(bytes) {
        return Err(Error::Integrity);
    }
    Ok(())
}

fn decode_declaration(bytes: &[u8]) -> Result<auto_val::Value, Error> {
    let text = std::str::from_utf8(bytes).map_err(|err| Error::Manifest(err.to_string()))?;
    let atom = AtomParser::parse(text).map_err(|err| Error::Manifest(err.to_string()))?;
    Ok(atom.to_value())
}

fn admit_candidate_for_point(point: &str, payload: Payload, bytes: &[u8]) -> Result<(), Error> {
    if point == OUTLINE_POINT {
        OutlineProvider::prepare(payload, bytes)?.outline("# Title\n")?;
        return Ok(());
    }
    match payload {
        Payload::TreesitterQuery => {
            validate_query_source(bytes)?;
        }
        Payload::Resource | Payload::Source | Payload::Abc => {
            Provider::prepare(payload, bytes)?.highlight("é = true\n")?;
        }
    }
    Ok(())
}

/// Project a static Auto object into a data-only Atom package envelope.
pub fn pack(source: &Path, payload: &Path, output: &Path) -> Result<(), Error> {
    let declaration: Declaration = decode_declaration(&read_bounded(source, MAX_MANIFEST)?)?
        .deserialize_into()
        .map_err(|err| Error::Manifest(err.to_string()))?;
    declaration.verify()?;
    let bytes = read_bounded(payload, declaration.payload.size_limit())?;
    admit_candidate_for_point(&declaration.point, declaration.payload, &bytes)?;
    let filename = declaration.payload.filename_for(&declaration.point);
    let package = Package {
        declaration,
        digest: digest(&bytes),
        key_id: None,
        signature: None,
    };
    let atom = auto_val::to_value(&package).map_err(|err| Error::Manifest(err.to_string()))?;
    let auto_val::Value::Obj(atom) = atom else {
        return Err(Error::Manifest(
            "package projection must be an object".into(),
        ));
    };
    fs::create_dir(output)?;
    atomic_write(&output.join(filename), &bytes)?;
    atomic_write(
        &output.join("plugin.atom"),
        auto_atom::Atom::obj(*atom).to_at_source().as_bytes(),
    )?;
    Ok(())
}

/// Sign an already-packed distribution directory using a publisher Ed25519 key.
pub fn sign_package_dir(
    key: &KeyPairFile,
    publisher: &str,
    directory: &Path,
) -> Result<(), Error> {
    if !valid_key(publisher) {
        return Err(Error::Trust("invalid publisher id".into()));
    }
    let (mut package, _) = open_distribution(directory)?;
    package.declaration.publisher = Some(publisher.to_string());
    package.key_id = Some(key.key_id.clone());
    package.signature = Some(key.sign(&package.signing_preimage())?);
    let atom = auto_val::to_value(&package).map_err(|err| Error::Manifest(err.to_string()))?;
    let auto_val::Value::Obj(atom) = atom else {
        return Err(Error::Manifest(
            "package projection must be an object".into(),
        ));
    };
    atomic_write(
        &directory.join("plugin.atom"),
        auto_atom::Atom::obj(*atom).to_at_source().as_bytes(),
    )?;
    Ok(())
}

pub(crate) fn open_distribution(directory: &Path) -> Result<(Package, Vec<u8>), Error> {
    let package: Package =
        decode_declaration(&read_bounded(&directory.join("plugin.atom"), MAX_MANIFEST)?)?
            .deserialize_into()
            .map_err(|err| Error::Manifest(err.to_string()))?;
    package.verify()?;
    let bytes = read_bounded(
        &directory.join(package.payload().filename_for(package.point())),
        package.payload().size_limit(),
    )?;
    verify_digest(&package, &bytes)?;
    Ok((package, bytes))
}
