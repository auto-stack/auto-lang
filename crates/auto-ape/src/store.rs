use crate::pkg::{
    is_valid_sha256_hex, read_apepkg, validate_activation_event, verify_host_api, write_apepkg,
    Contribution, Dependency, SettingSpec, CURRENT_HOST_API,
};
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

pub(crate) const MAX_MANIFEST: usize = 16 * 1024;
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
    NativeCdylib,
}

impl Payload {
    pub(crate) fn filename_for(self, point: &str) -> &'static str {
        match (self, point) {
            (Self::NativeCdylib, _) => "native_manifest.json",
            (Self::Resource, OUTLINE_POINT) => "outline.json",
            (Self::Resource, crate::abi::COMMAND_POINT) => "commands.json",
            (Self::Resource, crate::abi::DIAGNOSTICS_POINT) => "diagnostics.json",
            (Self::Resource, crate::abi::ACTION_POINT) => "actions.json",
            (Self::Resource, crate::ui::UI_PANEL_POINT) => "panel.json",
            (Self::Resource, crate::ui::UI_STATUS_POINT) => "status.json",
            (Self::Resource, crate::ui::UI_SETTINGS_POINT) => "settings_ui.json",
            (Self::Resource, crate::ui::UI_EDITOR_TAB_POINT) => "editor_tab.json",
            (Self::Resource, crate::lsp::LANG_INTELLIGENCE_POINT) => "intelligence.json",
            (Self::Resource, crate::lsp::LANG_LSP_POINT) => "lsp.json",
            (Self::Resource, crate::task::PROCESS_TASK_POINT) => "tasks.json",
            (Self::Resource, crate::diff::DIFF_FILTER_POINT) => "diff_filter.json",
            (Self::Resource, crate::editor_view::SYNTAX_V2_POINT) => "syntax_v2.json",
            (Self::Resource, crate::editor_view::FOLDING_POINT) => "folding.json",
            (Self::Resource, crate::editor_view::DECORATION_POINT) => "decorations.json",
            (Self::Resource, crate::parser_point::EDITOR_PARSER_POINT) => "parser_manifest.json",
            (Self::Resource, _) => "syntax.json",
            (Self::Source, _) => "highlight.at",
            (Self::Abc, _) => "highlight.abc",
            (Self::TreesitterQuery, _) => "highlights.scm",
        }
    }

    fn size_limit_for(self, point: &str) -> usize {
        match (self, point) {
            (Self::Resource, crate::diff::DIFF_FILTER_POINT) => {
                crate::diff::MAX_DIFF_FILTER_RESOURCE_BYTES
            }
            (Self::Resource, crate::ui::UI_EDITOR_TAB_POINT) => crate::ui::MAX_UI_BYTES,
            (Self::Resource, crate::task::PROCESS_TASK_POINT) => {
                crate::task::MAX_TASK_RESOURCE_BYTES
            }
            (Self::Resource, crate::dialect::COMPILER_DIALECT_POINT) => {
                crate::dialect::MAX_COMPILER_DIALECT_MANIFEST_BYTES
            }
            (Self::Resource, crate::parser_point::EDITOR_PARSER_POINT) => {
                crate::parser_point::MAX_EDITOR_PARSER_MANIFEST_BYTES
            }
            (Self::NativeCdylib, _) => crate::preview::MAX_NATIVE_CDYLIB_MANIFEST_BYTES,
            (
                Self::Resource,
                crate::editor_view::SYNTAX_V2_POINT
                | crate::editor_view::FOLDING_POINT
                | crate::editor_view::DECORATION_POINT,
            ) => crate::editor_view::MAX_VIEW_RULES_BYTES,
            (Self::Resource, _) => Rules::MAX_BYTES.max(OutlineRules::MAX_BYTES),
            (Self::Source | Self::Abc, _) => MAX_PAYLOAD,
            (Self::TreesitterQuery, _) => MAX_QUERY_BYTES,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    schema: String,
    id: String,
    version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    point: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    language: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    suffix: String,
    #[serde(default = "default_payload")]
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    contributes: Vec<Contribution>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    activation_events: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host_api: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<Dependency>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    settings: BTreeMap<String, SettingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lifecycle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state_model: Option<crate::preview::StateModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hosting: Option<crate::preview::HostingSpec>,
}

fn default_payload() -> Payload {
    Payload::Resource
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
        if !valid_key(&self.id) || !valid_key(&self.version) {
            return Err(Error::Manifest("invalid identity or version".into()));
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
        if self.permissions.len() > 16
            || self
                .permissions
                .iter()
                .any(|p| !crate::abi::valid_permission_spec(p))
        {
            return Err(Error::Manifest("invalid permissions".into()));
        }
        match self.schema.as_str() {
            "ape.plugin/v1" => {
                if !self.contributes.is_empty()
                    || !self.activation_events.is_empty()
                    || self.host_api.is_some()
                    || !self.dependencies.is_empty()
                    || !self.settings.is_empty()
                    || self.lifecycle.is_some()
                    || self.state_model.is_some()
                    || self.hosting.is_some()
                {
                    return Err(Error::Manifest(
                        "v2 fields are not allowed in ape.plugin/v1".into(),
                    ));
                }
                if self.point != SYNTAX_POINT && self.point != OUTLINE_POINT {
                    return Err(Error::Compatibility(self.point.clone()));
                }
                if !valid_key(&self.language)
                    || !self
                        .suffix
                        .strip_prefix('.')
                        .is_some_and(|s| valid_key(s) && !s.contains('.'))
                {
                    return Err(Error::Manifest("invalid identity or suffix".into()));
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
                    Payload::NativeCdylib => {
                        return Err(Error::Compatibility(
                            "native_cdylib payload requires ape.plugin/v2".into(),
                        ));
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
            "ape.plugin/v2" => {
                if self.contributes.is_empty() {
                    return Err(Error::Manifest(
                        "ape.plugin/v2 requires at least one contribution".into(),
                    ));
                }
                if self.contributes.len() > 16 {
                    return Err(Error::Budget("contributions"));
                }
                let mut seen_ids = BTreeSet::new();
                for contrib in &self.contributes {
                    contrib.verify_decl()?;
                    crate::diff::validate_diff_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    crate::editor_tab::validate_editor_tab_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    crate::task::validate_process_task_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    crate::dialect::validate_compiler_dialect_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    crate::parser_point::validate_editor_parser_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    crate::preview::validate_preview_permissions(
                        &contrib.point,
                        contrib.payload,
                        &self.permissions,
                    )?;
                    if !seen_ids.insert(contrib.id.as_str()) {
                        return Err(Error::Manifest(format!(
                            "duplicate contribution id {}",
                            contrib.id
                        )));
                    }
                }
                if self.activation_events.len() > 32 {
                    return Err(Error::Budget("activation events"));
                }
                for ev in &self.activation_events {
                    validate_activation_event(ev)?;
                }
                if let Some(host_api) = &self.host_api {
                    verify_host_api(host_api, CURRENT_HOST_API)?;
                }
                if self.dependencies.len() > 16 {
                    return Err(Error::Budget("dependencies"));
                }
                let mut seen_deps = BTreeSet::new();
                for dep in &self.dependencies {
                    dep.verify()?;
                    if dep.id == self.id {
                        return Err(Error::Manifest("package cannot depend on itself".into()));
                    }
                    if !seen_deps.insert(dep.id.as_str()) {
                        return Err(Error::Manifest(format!(
                            "duplicate dependency {}",
                            dep.id
                        )));
                    }
                }
                if self.settings.len() > 32 {
                    return Err(Error::Budget("settings"));
                }
                for (key, spec) in &self.settings {
                    spec.verify(key)?;
                }
                if let Some(lifecycle) = &self.lifecycle {
                    match lifecycle.as_str() {
                        "stateless" => {}
                        "resident" => {
                            if !self.permissions.iter().any(|p| p == "code.abc") {
                                return Err(Error::Permission(
                                    "resident lifecycle requires code.abc permission".into(),
                                ));
                            }
                        }
                        other => {
                            return Err(Error::Manifest(format!("invalid lifecycle {other}")));
                        }
                    }
                }
                if let Some(hosting) = &self.hosting {
                    hosting.verify(self.state_model)?;
                }
                if self
                    .contributes
                    .iter()
                    .any(|c| c.payload == Payload::NativeCdylib)
                    && self
                        .state_model
                        .is_some_and(crate::preview::StateModel::requires_service)
                    && self.hosting.is_none()
                {
                    return Err(Error::Manifest(
                        "shared_state/scheduled native_cdylib plugins must declare hosting.supported = [\"service\"]"
                            .into(),
                    ));
                }
                Ok(())
            }
            other => Err(Error::Compatibility(other.to_string())),
        }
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
    pub fn schema(&self) -> &str {
        &self.declaration.schema
    }
    pub fn id(&self) -> &str {
        &self.declaration.id
    }
    pub fn version(&self) -> &str {
        &self.declaration.version
    }
    pub fn language(&self) -> &str {
        if !self.declaration.language.is_empty() {
            &self.declaration.language
        } else {
            self.declaration
                .contributes
                .first()
                .and_then(|c| c.language.as_deref())
                .unwrap_or("")
        }
    }
    pub fn point(&self) -> &str {
        if !self.declaration.point.is_empty() {
            &self.declaration.point
        } else {
            self.declaration
                .contributes
                .first()
                .map(|c| c.point.as_str())
                .unwrap_or("")
        }
    }
    pub fn suffix(&self) -> &str {
        if !self.declaration.suffix.is_empty() {
            &self.declaration.suffix
        } else {
            self.declaration
                .contributes
                .first()
                .map(Contribution::primary_suffix)
                .unwrap_or("")
        }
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
        if self.declaration.schema == "ape.plugin/v2" {
            self.declaration
                .contributes
                .first()
                .map(|c| c.payload)
                .unwrap_or(self.declaration.payload)
        } else {
            self.declaration.payload
        }
    }
    pub fn parser(&self) -> Option<&str> {
        self.declaration.parser.as_deref().or_else(|| {
            self.declaration
                .contributes
                .first()
                .and_then(|c| c.parser.as_deref())
        })
    }
    pub fn parser_abi(&self) -> Option<u32> {
        self.declaration.parser_abi.or_else(|| {
            self.declaration
                .contributes
                .first()
                .and_then(|c| c.parser_abi)
        })
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn activation_events(&self) -> &[String] {
        &self.declaration.activation_events
    }
    pub fn host_api(&self) -> Option<&str> {
        self.declaration.host_api.as_deref()
    }
    pub fn dependencies(&self) -> &[Dependency] {
        &self.declaration.dependencies
    }
    pub fn settings(&self) -> &BTreeMap<String, SettingSpec> {
        &self.declaration.settings
    }

    pub fn lifecycle(&self) -> Option<&str> {
        self.declaration.lifecycle.as_deref()
    }

    pub fn state_model(&self) -> Option<crate::preview::StateModel> {
        self.declaration.state_model
    }

    pub fn hosting(&self) -> Option<&crate::preview::HostingSpec> {
        self.declaration.hosting.as_ref()
    }

    pub fn contributions(&self) -> Vec<Contribution> {
        if self.declaration.schema == "ape.plugin/v2" {
            return self.declaration.contributes.clone();
        }
        vec![Contribution {
            id: "default".into(),
            point: self.declaration.point.clone(),
            language: Some(self.declaration.language.clone()),
            suffixes: vec![self.declaration.suffix.clone()],
            payload: self.declaration.payload,
            file: self
                .declaration
                .payload
                .filename_for(&self.declaration.point)
                .into(),
            digest: self.digest.clone(),
            entry: None,
            parser: self.declaration.parser.clone(),
            parser_abi: self.declaration.parser_abi,
        }]
    }

    pub fn all_digests(&self) -> Vec<&str> {
        if self.declaration.schema == "ape.plugin/v2" {
            self.declaration
                .contributes
                .iter()
                .map(|c| c.digest.as_str())
                .collect()
        } else {
            vec![self.digest.as_str()]
        }
    }

    pub fn projected(&self, contrib: &Contribution) -> Package {
        let mut decl = self.declaration.clone();
        decl.schema = "ape.plugin/v1".into();
        decl.point = contrib.point.clone();
        decl.language = contrib
            .language
            .clone()
            .unwrap_or_else(|| self.declaration.id.clone());
        decl.suffix = contrib.primary_suffix().to_string();
        decl.payload = contrib.payload;
        decl.parser = contrib.parser.clone();
        decl.parser_abi = contrib.parser_abi;
        decl.contributes.clear();
        decl.activation_events.clear();
        decl.host_api = None;
        decl.dependencies.clear();
        decl.settings.clear();
        decl.state_model = None;
        decl.hosting = None;
        Package {
            declaration: decl,
            digest: contrib.digest.clone(),
            key_id: self.key_id.clone(),
            signature: self.signature.clone(),
        }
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
        if self.declaration.schema == "ape.plugin/v2" {
            let mut acts: Vec<&str> = self
                .declaration
                .activation_events
                .iter()
                .map(String::as_str)
                .collect();
            acts.sort_unstable();
            acts.dedup();
            let mut deps: Vec<String> = self
                .declaration
                .dependencies
                .iter()
                .map(|d| format!("{}={}", d.id, d.version))
                .collect();
            deps.sort_unstable();
            let mut contribs: Vec<String> = self
                .declaration
                .contributes
                .iter()
                .map(|c| {
                    let mut sufs = c.suffixes.clone();
                    sufs.sort_unstable();
                    format!(
                        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
                        c.id,
                        c.point,
                        c.language.as_deref().unwrap_or(""),
                        sufs.join(","),
                        payload_str(c.payload),
                        c.file,
                        c.digest,
                        c.parser.as_deref().unwrap_or(""),
                        c.parser_abi.map(|v| v.to_string()).unwrap_or_default()
                    )
                })
                .collect();
            contribs.sort_unstable();
            let settings_json = serde_json::to_string(&self.declaration.settings).unwrap_or_default();
            let lc_line = self
                .declaration
                .lifecycle
                .as_deref()
                .map(|lc| format!("lifecycle={lc}\n"))
                .unwrap_or_default();
            let sm_line = self
                .declaration
                .state_model
                .map(|sm| format!("state_model={}\n", sm.as_str()))
                .unwrap_or_default();
            let hosting_line = self
                .declaration
                .hosting
                .as_ref()
                .map(|h| format!("hosting={}\n", h.canonical_summary()))
                .unwrap_or_default();
            return format!(
                "ape.sig/v2\nschema={}\nid={}\nversion={}\npublisher={}\nkey_id={}\nhost={}\nhost_api={}\n{lc_line}{sm_line}{hosting_line}permissions={}\nactivation_events={}\ndependencies={}\nsettings={}\ncontributes={}\ndigest={}\n",
                self.declaration.schema,
                self.declaration.id,
                self.declaration.version,
                self.declaration.publisher.as_deref().unwrap_or(""),
                self.key_id.as_deref().unwrap_or(""),
                self.declaration.host.as_deref().unwrap_or(""),
                self.declaration.host_api.as_deref().unwrap_or(""),
                perms.join(","),
                acts.join(","),
                deps.join(","),
                settings_json,
                contribs.join(";"),
                self.digest,
            )
            .into_bytes();
        }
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
            payload_str(self.declaration.payload),
            perms.join(","),
            self.digest,
        )
        .into_bytes()
    }

    fn verify(&self) -> Result<(), Error> {
        self.declaration.verify()?;
        if !is_valid_sha256_hex(&self.digest) {
            return Err(Error::Integrity);
        }
        if self.declaration.schema == "ape.plugin/v2" {
            for contrib in &self.declaration.contributes {
                contrib.verify_with_digest()?;
            }
        }
        Ok(())
    }
}

fn payload_str(payload: Payload) -> &'static str {
    match payload {
        Payload::Resource => "resource",
        Payload::Source => "source",
        Payload::Abc => "abc",
        Payload::TreesitterQuery => "treesitter_query",
        Payload::NativeCdylib => "native_cdylib",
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

/// Public read-only summary of one installed plugin in [`Catalog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPluginSummary {
    pub id: String,
    pub active_version: String,
    pub generation: u64,
    pub authorized: bool,
    pub pending_version: Option<String>,
    pub pending_new_permissions: Vec<String>,
}

impl Catalog {
    /// Returns read-only summaries of all plugins in this catalog snapshot.
    pub fn summaries(&self) -> Vec<CatalogPluginSummary> {
        self.plugins
            .iter()
            .map(|(id, record)| {
                let (pending_version, pending_new_permissions) = match &record.pending {
                    Some(pending) => {
                        let new_perms = pending
                            .permissions()
                            .iter()
                            .filter(|p| !record.granted_permissions.contains(*p))
                            .cloned()
                            .collect();
                        (Some(pending.version().to_string()), new_perms)
                    }
                    None => (None, Vec::new()),
                };
                CatalogPluginSummary {
                    id: id.clone(),
                    active_version: record.active.version().to_string(),
                    generation: record.generation,
                    authorized: record.authorized,
                    pending_version,
                    pending_new_permissions,
                }
            })
            .collect()
    }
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

    pub fn matching_activation(&self, event: &str) -> Vec<&str> {
        self.plugins
            .values()
            .filter(|record| {
                record.authorized
                    && record
                        .active
                        .activation_events()
                        .iter()
                        .any(|ev| ev == event)
            })
            .map(|record| record.active.id())
            .collect()
    }

    pub fn matching_document_event(
        &self,
        event_prefix: &str,
        language: &str,
        suffix: &str,
    ) -> Vec<String> {
        let lang_ev = (!language.is_empty()).then(|| format!("{event_prefix}:{language}"));
        let suf_ev = (!suffix.is_empty()).then(|| format!("{event_prefix}:{suffix}"));
        let wild_ev = format!("{event_prefix}:*");
        let mut out = Vec::new();
        for record in self.plugins.values() {
            if !record.authorized {
                continue;
            }
            let matched = record.active.activation_events().iter().any(|ev| {
                ev == &wild_ev
                    || lang_ev.as_deref().is_some_and(|l| ev == l)
                    || suf_ev.as_deref().is_some_and(|s| ev.eq_ignore_ascii_case(s))
            });
            if matched {
                out.push(record.active.id().to_string());
            }
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn select_contribution(
        &self,
        point: &str,
        suffix: &str,
    ) -> Result<Option<(&Package, Contribution, u64)>, Error> {
        let mut matched: Option<(&Package, Contribution, u64, bool)> = None;
        for record in self.plugins.values() {
            for contrib in record.active.contributions() {
                if contrib.point == point && contrib.matches_suffix(suffix) {
                    if matched.is_some() {
                        return Err(Error::Conflict(format!(
                            "multiple providers for {point} {suffix}"
                        )));
                    }
                    matched = Some((&record.active, contrib, record.generation, record.authorized));
                }
            }
        }
        let Some((pkg, contrib, gen, authorized)) = matched else {
            return Ok(None);
        };
        if !authorized {
            return Err(Error::Permission(format!(
                "plugin {} is revoked",
                pkg.id()
            )));
        }
        Ok(Some((pkg, contrib, gen)))
    }

    pub fn select_for_point(
        &self,
        point: &str,
        suffix: &str,
    ) -> Result<Option<(&Package, u64)>, Error> {
        Ok(self
            .select_contribution(point, suffix)?
            .map(|(pkg, _, gen)| (pkg, gen)))
    }

    pub fn select_all_for_point(
        &self,
        point: &str,
    ) -> Result<Vec<(&Package, crate::pkg::Contribution, u64)>, Error> {
        let mut out = Vec::new();
        for record in self.plugins.values() {
            if !record.authorized {
                continue;
            }
            for contrib in record.active.contributions() {
                if contrib.point == point {
                    out.push((&record.active, contrib, record.generation));
                }
            }
        }
        Ok(out)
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

    pub fn plugin_storage(
        &self,
        plugin_id: &str,
        catalog: &Catalog,
    ) -> Result<crate::abi::PluginStorage, Error> {
        let Some(granted) = catalog.granted_permissions(plugin_id) else {
            return Err(Error::Permission(format!(
                "plugin {plugin_id} is not installed"
            )));
        };
        crate::abi::PluginStorage::open(&self.root, plugin_id, granted)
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
        let bytes = read_bounded(
            &self.blob(package.digest()),
            package.payload().size_limit_for(package.point()),
        )?;
        verify_digest(package, &bytes)?;
        Ok(bytes)
    }

    /// Reads and SHA-256-verifies a `compiler.dialect/v1` manifest and all its
    /// referenced asset blobs (`grammar.apg`, `dialect.apd`, optional `lower.abc`).
    pub fn read_dialect_bundle(
        &self,
        package: &Package,
        contrib: &Contribution,
    ) -> Result<crate::dialect::DialectBundleBytes, Error> {
        if contrib.point != crate::dialect::COMPILER_DIALECT_POINT {
            return Err(Error::Compatibility(format!(
                "contribution {} is {}, not {}",
                contrib.id,
                contrib.point,
                crate::dialect::COMPILER_DIALECT_POINT
            )));
        }
        let manifest_bytes = self.read_contribution_payload(package, contrib)?;
        let manifest = crate::dialect::parse_compiler_dialect_manifest(&manifest_bytes)?;
        let read_asset = |expected_sha256: &str| -> Result<Vec<u8>, Error> {
            let bytes = read_bounded(
                &self.blob(expected_sha256),
                crate::dialect::MAX_COMPILER_DIALECT_ASSET_BYTES,
            )?;
            if digest(&bytes) != expected_sha256 {
                return Err(Error::Integrity);
            }
            Ok(bytes)
        };
        let grammar_apg = read_asset(&manifest.grammar_sha256)?;
        let dialect_apd = read_asset(&manifest.apd_sha256)?;
        let lower_abc = manifest
            .lower_abc_sha256
            .as_deref()
            .map(read_asset)
            .transpose()?;
        Ok(crate::dialect::DialectBundleBytes {
            manifest,
            grammar_apg,
            dialect_apd,
            lower_abc,
        })
    }

    /// Reads and SHA-256-verifies an `editor.parser/v1` manifest and all its
    /// referenced asset blobs (`grammar.apg` and optional `symbols` table).
    pub fn read_editor_parser_bundle(
        &self,
        package: &Package,
        contrib: &Contribution,
    ) -> Result<crate::parser_point::EditorParserBundleBytes, Error> {
        if contrib.point != crate::parser_point::EDITOR_PARSER_POINT {
            return Err(Error::Compatibility(format!(
                "contribution {} is {}, not {}",
                contrib.id,
                contrib.point,
                crate::parser_point::EDITOR_PARSER_POINT
            )));
        }
        let manifest_bytes = self.read_contribution_payload(package, contrib)?;
        let manifest = crate::parser_point::parse_editor_parser_manifest(&manifest_bytes)?;
        let read_asset = |expected_sha256: &str| -> Result<Vec<u8>, Error> {
            let bytes = read_bounded(
                &self.blob(expected_sha256),
                crate::parser_point::MAX_EDITOR_PARSER_ASSET_BYTES,
            )?;
            if digest(&bytes) != expected_sha256 {
                return Err(Error::Integrity);
            }
            Ok(bytes)
        };
        let grammar_apg = read_asset(&manifest.grammar_sha256)?;
        let symbols = manifest
            .symbols_sha256
            .as_deref()
            .map(read_asset)
            .transpose()?;
        Ok(crate::parser_point::EditorParserBundleBytes {
            manifest,
            grammar_apg,
            symbols,
        })
    }

    /// Reads and SHA-256-verifies the `native_cdylib` manifest and the platform binary
    /// matching `target_triple`.
    pub fn read_native_cdylib_artifact(
        &self,
        package: &Package,
        contrib: &Contribution,
        target_triple: &str,
    ) -> Result<(crate::preview::NativeCdylibManifest, Vec<u8>), Error> {
        if contrib.payload != Payload::NativeCdylib {
            return Err(Error::Compatibility(format!(
                "contribution {} payload is {:?}, not NativeCdylib",
                contrib.id, contrib.payload
            )));
        }
        let manifest_bytes = self.read_contribution_payload(package, contrib)?;
        let manifest = crate::preview::parse_native_cdylib_manifest(&manifest_bytes)?;
        let entry = manifest.artifact_for_target(target_triple).ok_or_else(|| {
            Error::Compatibility(format!(
                "native_cdylib plugin {} has no artifact for target {target_triple}",
                package.id()
            ))
        })?;
        let binary = read_bounded(
            &self.blob(&entry.sha256),
            crate::preview::MAX_NATIVE_CDYLIB_BYTES,
        )?;
        if digest(&binary) != entry.sha256 {
            return Err(Error::Integrity);
        }
        Ok((manifest, binary))
    }

    pub fn read_contribution_payload(
        &self,
        package: &Package,
        contrib: &Contribution,
    ) -> Result<Vec<u8>, Error> {
        package.verify()?;
        let bytes = read_bounded(
            &self.blob(&contrib.digest),
            contrib.payload.size_limit_for(&contrib.point),
        )?;
        if digest(&bytes) != contrib.digest {
            return Err(Error::Integrity);
        }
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
            Command::Install(path) => {
                let (package, payloads) = open_distribution_any(path)?;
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
                verify_dependencies(&catalog, &package)?;
                admit_all_contributions(&package, &payloads, &mut admit)?;
                let granted_permissions: BTreeSet<String> =
                    package.permissions().iter().cloned().collect();
                for (digest_hex, bytes) in &payloads {
                    atomic_write(&self.blob(digest_hex), bytes)?;
                }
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
            Command::Update(path) => {
                let (package, payloads) = open_distribution_any(path)?;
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
                verify_dependencies(&catalog, &package)?;
                admit_all_contributions(&package, &payloads, &mut admit)?;
                let candidate_perms: BTreeSet<String> =
                    package.permissions().iter().cloned().collect();
                let escalates = !candidate_perms.is_subset(&existing.granted_permissions);
                for (digest_hex, bytes) in &payloads {
                    atomic_write(&self.blob(digest_hex), bytes)?;
                }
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
                    .get(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                let pending = record
                    .pending
                    .clone()
                    .ok_or_else(|| Error::Conflict("no pending update".into()))?;
                trust.verify_package(&pending)?;
                verify_dependencies(&catalog, &pending)?;
                let payloads = self.read_all_payloads(&pending)?;
                admit_all_contributions(&pending, &payloads, &mut admit)?;
                let record = catalog.plugins.get_mut(id).unwrap();
                record.pending = None;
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
                    .get(id)
                    .ok_or_else(|| Error::Conflict(id.into()))?;
                let previous = record
                    .previous
                    .clone()
                    .ok_or_else(|| Error::Conflict("no prior version".into()))?;
                trust.verify_package(&previous)?;
                verify_dependencies(&catalog, &previous)?;
                let payloads = self.read_all_payloads(&previous)?;
                admit_all_contributions(&previous, &payloads, &mut admit)?;
                let record = catalog.plugins.get_mut(id).unwrap();
                let prev = record.previous.as_mut().unwrap();
                std::mem::swap(&mut record.active, prev);
                record.generation = generation;
            }
            Command::Uninstall(id) => {
                if let Some((dep_owner, _)) = catalog.plugins.iter().find(|(other_id, record)| {
                    *other_id != id && record.active.dependencies().iter().any(|d| d.id == id)
                }) {
                    return Err(Error::Conflict(format!(
                        "plugin {id} is required by {dep_owner}"
                    )));
                }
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

    fn read_all_payloads(&self, package: &Package) -> Result<BTreeMap<String, Vec<u8>>, Error> {
        let mut out = BTreeMap::new();
        for contrib in package.contributions() {
            let bytes = self.read_contribution_payload(package, &contrib)?;
            if contrib.point == crate::dialect::COMPILER_DIALECT_POINT {
                let manifest = crate::dialect::parse_compiler_dialect_manifest(&bytes)?;
                for (_, expected_sha256) in manifest.asset_entries() {
                    let asset = read_bounded(
                        &self.blob(expected_sha256),
                        crate::dialect::MAX_COMPILER_DIALECT_ASSET_BYTES,
                    )?;
                    if digest(&asset) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    out.insert(expected_sha256.to_string(), asset);
                }
            }
            if contrib.point == crate::parser_point::EDITOR_PARSER_POINT {
                let manifest = crate::parser_point::parse_editor_parser_manifest(&bytes)?;
                for (_, expected_sha256) in manifest.asset_entries() {
                    let asset = read_bounded(
                        &self.blob(expected_sha256),
                        crate::parser_point::MAX_EDITOR_PARSER_ASSET_BYTES,
                    )?;
                    if digest(&asset) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    out.insert(expected_sha256.to_string(), asset);
                }
            }
            if contrib.payload == Payload::NativeCdylib {
                let manifest = crate::preview::parse_native_cdylib_manifest(&bytes)?;
                for (_, expected_sha256) in manifest.asset_entries() {
                    let asset = read_bounded(
                        &self.blob(expected_sha256),
                        crate::preview::MAX_NATIVE_CDYLIB_BYTES,
                    )?;
                    if digest(&asset) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    out.insert(expected_sha256.to_string(), asset);
                }
            }
            out.insert(contrib.digest, bytes);
        }
        Ok(out)
    }

    fn collect_live_digests(&self, catalog: &Catalog) -> BTreeSet<String> {
        let mut live = BTreeSet::new();
        let mut visit_pkg = |pkg: &Package| {
            for d in pkg.all_digests() {
                live.insert(d.to_string());
            }
            for contrib in pkg.contributions() {
                if contrib.point == crate::dialect::COMPILER_DIALECT_POINT {
                    if let Ok(bytes) = read_bounded(
                        &self.blob(&contrib.digest),
                        crate::dialect::MAX_COMPILER_DIALECT_MANIFEST_BYTES,
                    ) {
                        if digest(&bytes) == contrib.digest {
                            if let Ok(manifest) =
                                crate::dialect::parse_compiler_dialect_manifest(&bytes)
                            {
                                for ad in manifest.asset_sha256_digests() {
                                    live.insert(ad.to_string());
                                }
                            }
                        }
                    }
                }
                if contrib.point == crate::parser_point::EDITOR_PARSER_POINT {
                    if let Ok(bytes) = read_bounded(
                        &self.blob(&contrib.digest),
                        crate::parser_point::MAX_EDITOR_PARSER_MANIFEST_BYTES,
                    ) {
                        if digest(&bytes) == contrib.digest {
                            if let Ok(manifest) =
                                crate::parser_point::parse_editor_parser_manifest(&bytes)
                            {
                                for ad in manifest.asset_sha256_digests() {
                                    live.insert(ad.to_string());
                                }
                            }
                        }
                    }
                }
                if contrib.payload == Payload::NativeCdylib {
                    if let Ok(bytes) = read_bounded(
                        &self.blob(&contrib.digest),
                        crate::preview::MAX_NATIVE_CDYLIB_MANIFEST_BYTES,
                    ) {
                        if digest(&bytes) == contrib.digest {
                            if let Ok(manifest) =
                                crate::preview::parse_native_cdylib_manifest(&bytes)
                            {
                                for ad in manifest.asset_sha256_digests() {
                                    live.insert(ad.to_string());
                                }
                            }
                        }
                    }
                }
            }
        };
        for record in catalog.plugins.values() {
            visit_pkg(&record.active);
            if let Some(old) = &record.previous {
                visit_pkg(old);
            }
            if let Some(pend) = &record.pending {
                visit_pkg(pend);
            }
        }
        live
    }

    fn collect_unreferenced(&self, catalog: &Catalog) {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return;
        };
        let live = self.collect_live_digests(catalog);
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(digest) = name.to_str().and_then(|name| name.strip_suffix(".blob")) else {
                continue;
            };
            if digest.len() == 64
                && digest.bytes().all(|c| c.is_ascii_hexdigit())
                && !live.contains(digest)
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
    if point == crate::abi::COMMAND_POINT
        || point == crate::host_sdk::TOOL_COMMAND_POINT
        || point == crate::host_sdk::HARNESS_TOOL_POINT
    {
        return match payload {
            Payload::Resource => {
                let cmds: Vec<crate::abi::CommandDescriptor> =
                    serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
                crate::abi::validate_commands(&cmds)
            }
            Payload::Source | Payload::Abc => Ok(()),
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::abi::DIAGNOSTICS_POINT || point == crate::abi::ACTION_POINT {
        return match payload {
            Payload::Resource => {
                serde_json::from_slice::<serde_json::Value>(bytes)
                    .map_err(|err| Error::Resource(err.to_string()))?;
                Ok(())
            }
            Payload::Source | Payload::Abc => Ok(()),
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::ui::UI_PANEL_POINT {
        return match payload {
            Payload::Resource => {
                let panel: crate::ui::PanelDescriptor =
                    serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
                crate::ui::validate_panel_descriptor(&panel, None)
            }
            Payload::Source | Payload::Abc => Ok(()),
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::ui::UI_EDITOR_TAB_POINT {
        return match payload {
            Payload::Resource => {
                let tab: crate::editor_tab::TabDescriptor =
                    serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
                crate::editor_tab::validate_tab_descriptor(&tab, None)
            }
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::editor_tab::EditorTabCodeRunner::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::ui::UI_STATUS_POINT {
        return match payload {
            Payload::Resource => {
                let item: crate::ui::StatusItemDescriptor =
                    serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
                crate::ui::validate_status_item(&item, None)
            }
            Payload::Source | Payload::Abc => Ok(()),
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::ui::UI_SETTINGS_POINT || point == crate::lsp::LANG_INTELLIGENCE_POINT {
        return match payload {
            Payload::Resource => {
                serde_json::from_slice::<serde_json::Value>(bytes)
                    .map_err(|err| Error::Resource(err.to_string()))?;
                Ok(())
            }
            Payload::Source | Payload::Abc => Ok(()),
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::lsp::LANG_LSP_POINT {
        return match payload {
            Payload::Resource => {
                let spec: crate::lsp::LspServerSpec =
                    serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
                crate::lsp::validate_lsp_server_spec(&spec, None, None)
            }
            Payload::Source | Payload::Abc | Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::task::PROCESS_TASK_POINT {
        return match payload {
            Payload::Resource => {
                crate::task::parse_task_specs_resource(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc | Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::dialect::COMPILER_DIALECT_POINT {
        return match payload {
            Payload::Resource => {
                crate::dialect::parse_compiler_dialect_manifest(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc | Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::parser_point::EDITOR_PARSER_POINT {
        return match payload {
            Payload::Resource => {
                crate::parser_point::parse_editor_parser_manifest(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc | Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::preview::EXPLORER_PREVIEW_POINT {
        return match payload {
            Payload::Resource => {
                let node: crate::ui::UiNode = serde_json::from_slice(bytes)
                    .map_err(|err| Error::Resource(err.to_string()))?;
                crate::ui::validate_ui_node(&node)?;
                Ok(())
            }
            Payload::Abc => Ok(()),
            Payload::NativeCdylib => {
                crate::preview::parse_native_cdylib_manifest(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::TreesitterQuery => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::diff::DIFF_FILTER_POINT {
        return match payload {
            Payload::Resource => {
                crate::diff::parse_diff_filter_resource(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::diff::DiffFilterCodeRunner::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::diff::DIFF_PROVIDER_POINT {
        return match payload {
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::diff::DiffProviderRunner::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::Resource | Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::editor_view::SYNTAX_V2_POINT {
        return match payload {
            Payload::Resource => {
                crate::editor_view::ViewportSyntaxRules::parse(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::editor_view::ViewportSyntaxProvider::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::editor_view::FOLDING_POINT {
        return match payload {
            Payload::Resource => {
                crate::editor_view::FoldingRules::parse(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::editor_view::FoldingProvider::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    if point == crate::editor_view::DECORATION_POINT {
        return match payload {
            Payload::Resource => {
                crate::editor_view::DecorationRules::parse(bytes)?;
                Ok(())
            }
            Payload::Source | Payload::Abc => {
                #[cfg(feature = "av")]
                {
                    crate::editor_view::DecorationProvider::prepare(payload, bytes)?;
                }
                Ok(())
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                Err(Error::Compatibility(point.to_string()))
            }
        };
    }
    match payload {
        Payload::TreesitterQuery => {
            validate_query_source(bytes)?;
        }
        Payload::NativeCdylib => {
            return Err(Error::Compatibility(point.to_string()));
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
    let bytes = read_bounded(
        payload,
        declaration.payload.size_limit_for(&declaration.point),
    )?;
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
        package.payload().size_limit_for(package.point()),
    )?;
    verify_digest(&package, &bytes)?;
    Ok((package, bytes))
}

fn verify_dependencies(catalog: &Catalog, package: &Package) -> Result<(), Error> {
    for dep in package.dependencies() {
        let Some(record) = catalog.plugins.get(&dep.id) else {
            return Err(Error::Conflict(format!(
                "missing dependency {} ({})",
                dep.id, dep.version
            )));
        };
        if !record.authorized {
            return Err(Error::Permission(format!(
                "dependency {} is revoked",
                dep.id
            )));
        }
        if !dep.matches_version(record.active.version())? {
            return Err(Error::Compatibility(format!(
                "dependency {} requires {}, found {}",
                dep.id,
                dep.version,
                record.active.version()
            )));
        }
        if has_dependency_path(catalog, &dep.id, package.id(), &mut BTreeSet::new()) {
            return Err(Error::Conflict(format!(
                "dependency cycle involving {} -> {}",
                package.id(),
                dep.id
            )));
        }
    }
    Ok(())
}

fn has_dependency_path(
    catalog: &Catalog,
    from: &str,
    target: &str,
    visited: &mut BTreeSet<String>,
) -> bool {
    if from == target {
        return true;
    }
    if !visited.insert(from.to_string()) {
        return false;
    }
    let Some(record) = catalog.plugins.get(from) else {
        return false;
    };
    record
        .active
        .dependencies()
        .iter()
        .any(|dep| has_dependency_path(catalog, &dep.id, target, visited))
}

fn admit_all_contributions<F>(
    package: &Package,
    payloads: &BTreeMap<String, Vec<u8>>,
    admit: &mut F,
) -> Result<(), Error>
where
    F: FnMut(&Package, &[u8]) -> Result<(), Error>,
{
    for contrib in package.contributions() {
        let bytes = payloads
            .get(&contrib.digest)
            .ok_or(Error::Integrity)?;
        admit_candidate_for_point(&contrib.point, contrib.payload, bytes)?;
        let projected = package.projected(&contrib);
        admit(&projected, bytes)?;
    }
    Ok(())
}

fn root_digest_for_v2(declaration: &Declaration) -> String {
    let mut parts = Vec::with_capacity(declaration.contributes.len());
    for c in &declaration.contributes {
        parts.push(format!("{}:{}:{}", c.id, c.file, c.digest));
    }
    parts.sort_unstable();
    digest(parts.join("\n").as_bytes())
}

fn open_distribution_any(path: &Path) -> Result<(Package, BTreeMap<String, Vec<u8>>), Error> {
    if path.is_file() {
        let entries = read_apepkg(path)?;
        let atom_bytes = entries
            .get("plugin.atom")
            .ok_or_else(|| Error::Manifest("apepkg missing plugin.atom".into()))?;
        if atom_bytes.len() > MAX_MANIFEST {
            return Err(Error::Budget("manifest bytes"));
        }
        let package: Package = decode_declaration(atom_bytes)?
            .deserialize_into()
            .map_err(|err| Error::Manifest(err.to_string()))?;
        package.verify()?;
        let mut payloads = BTreeMap::new();
        let mut declared_native_files = BTreeSet::new();
        for contrib in package.contributions() {
            let bytes = entries
                .get(&contrib.file)
                .ok_or_else(|| Error::Manifest(format!("apepkg missing {}", contrib.file)))?;
            if bytes.len() > contrib.payload.size_limit_for(&contrib.point) {
                return Err(Error::Budget("payload bytes"));
            }
            if digest(bytes) != contrib.digest {
                return Err(Error::Integrity);
            }
            if contrib.point == crate::dialect::COMPILER_DIALECT_POINT {
                let manifest = crate::dialect::parse_compiler_dialect_manifest(bytes)?;
                for (entry_path, expected_sha256) in manifest.asset_entries() {
                    let asset_bytes = entries.get(entry_path).ok_or_else(|| {
                        Error::Manifest(format!("apepkg missing dialect asset {entry_path}"))
                    })?;
                    if asset_bytes.len() > crate::dialect::MAX_COMPILER_DIALECT_ASSET_BYTES {
                        return Err(Error::Budget("compiler dialect asset bytes"));
                    }
                    if digest(asset_bytes) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    payloads.insert(expected_sha256.to_string(), asset_bytes.clone());
                }
            }
            if contrib.point == crate::parser_point::EDITOR_PARSER_POINT {
                let manifest = crate::parser_point::parse_editor_parser_manifest(bytes)?;
                for (entry_path, expected_sha256) in manifest.asset_entries() {
                    let asset_bytes = entries.get(entry_path).ok_or_else(|| {
                        Error::Manifest(format!("apepkg missing editor parser asset {entry_path}"))
                    })?;
                    if asset_bytes.len() > crate::parser_point::MAX_EDITOR_PARSER_ASSET_BYTES {
                        return Err(Error::Budget("editor parser asset bytes"));
                    }
                    if digest(asset_bytes) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    payloads.insert(expected_sha256.to_string(), asset_bytes.clone());
                }
            }
            if contrib.payload == Payload::NativeCdylib {
                let manifest = crate::preview::parse_native_cdylib_manifest(&bytes)?;
                for (entry_path, expected_sha256) in manifest.asset_entries() {
                    let asset_bytes = entries.get(entry_path).ok_or_else(|| {
                        Error::Manifest(format!("apepkg missing native cdylib asset {entry_path}"))
                    })?;
                    if asset_bytes.len() > crate::preview::MAX_NATIVE_CDYLIB_BYTES {
                        return Err(Error::Budget("native cdylib asset bytes"));
                    }
                    if digest(asset_bytes) != expected_sha256 {
                        return Err(Error::Integrity);
                    }
                    declared_native_files.insert(entry_path.to_string());
                    payloads.insert(expected_sha256.to_string(), asset_bytes.clone());
                }
            }
            payloads.insert(contrib.digest, bytes.clone());
        }
        for key in entries.keys() {
            if key.starts_with("native/") && !declared_native_files.contains(key) {
                return Err(Error::Manifest(format!(
                    "unreferenced native entry {key} in apepkg"
                )));
            }
        }
        if package.schema() == "ape.plugin/v2"
            && package.digest() != root_digest_for_v2(&package.declaration)
        {
            return Err(Error::Integrity);
        }
        return Ok((package, payloads));
    }
    let atom_bytes = read_bounded(&path.join("plugin.atom"), MAX_MANIFEST)?;
    let package: Package = decode_declaration(&atom_bytes)?
        .deserialize_into()
        .map_err(|err| Error::Manifest(err.to_string()))?;
    package.verify()?;
    let mut payloads = BTreeMap::new();
    for contrib in package.contributions() {
        let rel = if package.schema() == "ape.plugin/v1" {
            contrib.payload.filename_for(&contrib.point).to_string()
        } else {
            contrib.file.clone()
        };
        let bytes = read_bounded(
            &path.join(&rel),
            contrib.payload.size_limit_for(&contrib.point),
        )?;
        if digest(&bytes) != contrib.digest {
            return Err(Error::Integrity);
        }
        if contrib.point == crate::dialect::COMPILER_DIALECT_POINT {
            let manifest = crate::dialect::parse_compiler_dialect_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &path.join(entry_path),
                    crate::dialect::MAX_COMPILER_DIALECT_ASSET_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                payloads.insert(expected_sha256.to_string(), asset_bytes);
            }
        }
        if contrib.point == crate::parser_point::EDITOR_PARSER_POINT {
            let manifest = crate::parser_point::parse_editor_parser_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &path.join(entry_path),
                    crate::parser_point::MAX_EDITOR_PARSER_ASSET_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                payloads.insert(expected_sha256.to_string(), asset_bytes);
            }
        }
        if contrib.payload == Payload::NativeCdylib {
            let manifest = crate::preview::parse_native_cdylib_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &path.join(entry_path),
                    crate::preview::MAX_NATIVE_CDYLIB_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                payloads.insert(expected_sha256.to_string(), asset_bytes);
            }
        }
        payloads.insert(contrib.digest, bytes);
    }
    Ok((package, payloads))
}

/// Pack a multi-contribution `ape.plugin/v2` declaration directory into an `.apepkg` archive.
pub fn pack_apepkg(source: &Path, payload_root: &Path, out_pkg: &Path) -> Result<(), Error> {
    let mut declaration: Declaration = decode_declaration(&read_bounded(source, MAX_MANIFEST)?)?
        .deserialize_into()
        .map_err(|err| Error::Manifest(err.to_string()))?;
    declaration.verify()?;
    if declaration.schema != "ape.plugin/v2" {
        return Err(Error::Compatibility(declaration.schema));
    }
    let mut entries = BTreeMap::new();
    for contrib in &mut declaration.contributes {
        let bytes = read_bounded(
            &payload_root.join(&contrib.file),
            contrib.payload.size_limit_for(&contrib.point),
        )?;
        admit_candidate_for_point(&contrib.point, contrib.payload, &bytes)?;
        if contrib.point == crate::dialect::COMPILER_DIALECT_POINT {
            let manifest = crate::dialect::parse_compiler_dialect_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &payload_root.join(entry_path),
                    crate::dialect::MAX_COMPILER_DIALECT_ASSET_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                entries.insert(entry_path.to_string(), asset_bytes);
            }
        }
        if contrib.point == crate::parser_point::EDITOR_PARSER_POINT {
            let manifest = crate::parser_point::parse_editor_parser_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &payload_root.join(entry_path),
                    crate::parser_point::MAX_EDITOR_PARSER_ASSET_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                entries.insert(entry_path.to_string(), asset_bytes);
            }
        }
        if contrib.payload == Payload::NativeCdylib {
            let manifest = crate::preview::parse_native_cdylib_manifest(&bytes)?;
            for (entry_path, expected_sha256) in manifest.asset_entries() {
                let asset_bytes = read_bounded(
                    &payload_root.join(entry_path),
                    crate::preview::MAX_NATIVE_CDYLIB_BYTES,
                )?;
                if digest(&asset_bytes) != expected_sha256 {
                    return Err(Error::Integrity);
                }
                entries.insert(entry_path.to_string(), asset_bytes);
            }
        }
        contrib.digest = digest(&bytes);
        entries.insert(contrib.file.clone(), bytes);
    }
    let root_dig = root_digest_for_v2(&declaration);
    let package = Package {
        declaration,
        digest: root_dig,
        key_id: None,
        signature: None,
    };
    let atom = auto_val::to_value(&package).map_err(|err| Error::Manifest(err.to_string()))?;
    let auto_val::Value::Obj(atom) = atom else {
        return Err(Error::Manifest(
            "package projection must be an object".into(),
        ));
    };
    entries.insert(
        "plugin.atom".into(),
        auto_atom::Atom::obj(*atom).to_at_source().into_bytes(),
    );
    write_apepkg(&entries, out_pkg)
}

/// Sign an `.apepkg` single-file archive in place using `ape.sig/v2`.
pub fn sign_apepkg(key: &KeyPairFile, publisher: &str, pkg_path: &Path) -> Result<(), Error> {
    if !valid_key(publisher) {
        return Err(Error::Trust("invalid publisher id".into()));
    }
    let mut entries = read_apepkg(pkg_path)?;
    let atom_bytes = entries
        .get("plugin.atom")
        .ok_or_else(|| Error::Manifest("apepkg missing plugin.atom".into()))?;
    let mut package: Package = decode_declaration(atom_bytes)?
        .deserialize_into()
        .map_err(|err| Error::Manifest(err.to_string()))?;
    package.verify()?;
    package.declaration.publisher = Some(publisher.to_string());
    package.key_id = Some(key.key_id.clone());
    package.signature = Some(key.sign(&package.signing_preimage())?);
    let atom = auto_val::to_value(&package).map_err(|err| Error::Manifest(err.to_string()))?;
    let auto_val::Value::Obj(atom) = atom else {
        return Err(Error::Manifest(
            "package projection must be an object".into(),
        ));
    };
    entries.insert(
        "plugin.atom".into(),
        auto_atom::Atom::obj(*atom).to_at_source().into_bytes(),
    );
    write_apepkg(&entries, pkg_path)
}

/// Inspect and verify an `.apepkg` archive, returning its parsed `Package`.
pub fn inspect_apepkg(pkg_path: &Path) -> Result<Package, Error> {
    let (package, _) = open_distribution_any(pkg_path)?;
    Ok(package)
}
