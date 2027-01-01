use crate::pkg::Contribution;
use crate::store::{
    Catalog, CatalogPluginSummary, Command, Package, PackageStore,
};
use crate::{sideload_apepkg, Error, ExtensionPointDescriptor, ExtensionRegistry, Payload};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Extension point ID for `auto-man` CLI tool command plugins (`tool.command/v1`).
pub const TOOL_COMMAND_POINT: &str = "tool.command/v1";

/// Extension point ID for harness tool plugins (`harness.tool/v1`): an ABC
/// `str -> str` tool contribution whose bounded execution, budget and
/// permission checks belong to the host.
pub const HARNESS_TOOL_POINT: &str = "harness.tool/v1";

impl ExtensionRegistry {
    /// Default extension registry for the `auto-man` (`automan`) host.
    pub fn automan_default() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(ExtensionPointDescriptor {
            id: TOOL_COMMAND_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::task::PROCESS_TASK_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::dialect::COMPILER_DIALECT_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::parser_point::EDITOR_PARSER_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::editor_view::SYNTAX_V2_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::editor_view::FOLDING_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::OUTLINE_POINT.into(),
            host_id: "automan".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        reg
    }

    /// Default extension registry for the `auto-explorer` (`autoexplorer`) host.
    pub fn autoexplorer_default() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::preview::EXPLORER_PREVIEW_POINT.into(),
            host_id: "autoexplorer".into(),
            allowed_payloads: vec![
                Payload::Resource,
                Payload::Abc,
                Payload::NativeCdylib,
            ],
        });
        reg
    }
}

/// Runtime invocation metrics tracked per plugin inside [`ApeHostSdk`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostPluginMetrics {
    pub invocations: u64,
    pub total_fuel: u64,
    pub error_count: u64,
    pub last_error: Option<String>,
}

/// Snapshot of host-wide plugin statuses and metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostMetricsSnapshot {
    pub host_id: String,
    pub catalog_revision: u64,
    pub plugins: Vec<CatalogPluginSummary>,
    pub metrics: BTreeMap<String, HostPluginMetrics>,
}

/// UI-agnostic universal host SDK for embedding APE in any host application.
pub struct ApeHostSdk {
    host_id: String,
    root: PathBuf,
    store: PackageStore,
    registry: ExtensionRegistry,
    metrics: BTreeMap<String, HostPluginMetrics>,
}

impl ApeHostSdk {
    /// Opens an [`ApeHostSdk`] bound to `host_id`, `root`, and `registry`.
    pub fn open(
        host_id: impl Into<String>,
        root: impl AsRef<Path>,
        registry: ExtensionRegistry,
    ) -> Result<Self, Error> {
        let host_id = host_id.into();
        let root = root.as_ref().to_path_buf();
        let store = PackageStore::for_host(&root, &host_id)?;
        Ok(Self {
            host_id,
            root,
            store,
            registry,
            metrics: BTreeMap::new(),
        })
    }

    /// Convenience constructor for the `auto-man` third host (`automan`).
    pub fn for_automan(root: impl AsRef<Path>) -> Result<Self, Error> {
        Self::open("automan", root, ExtensionRegistry::automan_default())
    }

    /// Convenience constructor for the `auto-explorer` host (`autoexplorer`).
    pub fn for_autoexplorer(root: impl AsRef<Path>) -> Result<Self, Error> {
        Self::open("autoexplorer", root, ExtensionRegistry::autoexplorer_default())
    }

    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn store(&self) -> &PackageStore {
        &self.store
    }

    pub fn registry(&self) -> &ExtensionRegistry {
        &self.registry
    }

    pub fn catalog(&self) -> Result<Catalog, Error> {
        self.store.catalog()
    }

    pub fn active_summaries(&self) -> Result<Vec<CatalogPluginSummary>, Error> {
        Ok(self.store.catalog()?.summaries())
    }

    fn admit_for_host(&self, pkg: &Package) -> Result<(), Error> {
        if let Some(target_host) = pkg.host() {
            if target_host != self.host_id {
                return Err(Error::Compatibility(format!(
                    "plugin {} targets host {}, not {}",
                    pkg.id(),
                    target_host,
                    self.host_id
                )));
            }
        }
        for contrib in pkg.contributions() {
            let Some(desc) = self.registry.get(&contrib.point) else {
                return Err(Error::Compatibility(format!(
                    "host {} does not expose extension point {}",
                    self.host_id, contrib.point
                )));
            };
            if !desc.allowed_payloads.contains(&contrib.payload) {
                return Err(Error::Compatibility(format!(
                    "extension point {} does not allow payload {:?}",
                    contrib.point, contrib.payload
                )));
            }
        }
        Ok(())
    }

    /// Installs a package directory or `.apepkg` archive with host extension-point admission.
    pub fn install_package(&self, path: &Path) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        self.store
            .apply_with(rev, Command::Install(path), |pkg, _| self.admit_for_host(pkg))
    }

    /// Sideloads an `.apepkg` archive with host extension-point admission.
    pub fn sideload(&self, apkg_path: &Path) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        sideload_apepkg(&self.store, rev, apkg_path, |pkg, _| self.admit_for_host(pkg))
    }

    /// Updates an already-installed plugin from `path` with host extension-point admission.
    pub fn update_package(&self, path: &Path) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        self.store
            .apply_with(rev, Command::Update(path), |pkg, _| self.admit_for_host(pkg))
    }

    /// Approves a pending privilege-escalating update for `plugin_id`.
    pub fn approve_pending(&self, plugin_id: &str) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        self.store.apply(rev, Command::ApproveUpdate(plugin_id))
    }

    /// Revokes authorization for `plugin_id` without deleting its package.
    pub fn revoke(&self, plugin_id: &str) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        self.store.apply(rev, Command::Revoke(plugin_id))
    }

    /// Re-authorizes a previously revoked `plugin_id`.
    pub fn authorize(&self, plugin_id: &str) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        self.store.apply(rev, Command::Authorize(plugin_id))
    }

    /// Uninstalls `plugin_id` from this host store.
    pub fn uninstall(&mut self, plugin_id: &str) -> Result<Catalog, Error> {
        let rev = self.store.catalog()?.revision();
        let cat = self.store.apply(rev, Command::Uninstall(plugin_id))?;
        self.metrics.remove(plugin_id);
        Ok(cat)
    }

    /// Selects the active authorized contribution for `point` matching `suffix`.
    pub fn select_contribution(
        &self,
        point: &str,
        suffix: &str,
    ) -> Result<Option<(Package, Contribution, u64)>, Error> {
        let cat = self.store.catalog()?;
        Ok(cat
            .select_contribution(point, suffix)?
            .map(|(pkg, contrib, gen_num)| (pkg.clone(), contrib, gen_num)))
    }

    /// Selects and reads a verified `compiler.dialect/v1` bundle matching `suffix`.
    pub fn select_dialect_bundle(
        &self,
        suffix: &str,
    ) -> Result<Option<(Package, Contribution, u64, crate::dialect::DialectBundleBytes)>, Error> {
        let Some((pkg, contrib, gen_num)) =
            self.select_contribution(crate::dialect::COMPILER_DIALECT_POINT, suffix)?
        else {
            return Ok(None);
        };
        let bundle = self.store.read_dialect_bundle(&pkg, &contrib)?;
        Ok(Some((pkg, contrib, gen_num, bundle)))
    }

    /// Records a plugin invocation outcome for host monitoring.
    pub fn record_invocation(
        &mut self,
        plugin_id: &str,
        fuel_used: u64,
        error: Option<String>,
    ) {
        let entry = self.metrics.entry(plugin_id.to_string()).or_default();
        entry.invocations = entry.invocations.saturating_add(1);
        entry.total_fuel = entry.total_fuel.saturating_add(fuel_used);
        if let Some(err) = error {
            entry.error_count = entry.error_count.saturating_add(1);
            entry.last_error = Some(err);
        }
    }

    /// Returns a combined snapshot of catalog entries and runtime metrics.
    pub fn metrics_snapshot(&self) -> Result<HostMetricsSnapshot, Error> {
        let cat = self.store.catalog()?;
        Ok(HostMetricsSnapshot {
            host_id: self.host_id.clone(),
            catalog_revision: cat.revision(),
            plugins: cat.summaries(),
            metrics: self.metrics.clone(),
        })
    }
}
