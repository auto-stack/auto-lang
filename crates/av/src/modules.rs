//! Finite source-module consumer: existing unit lowering, ABC envelope,
//! FunctionCode admission and ProgramSnapshot linking, with source/query
//! preparation owned by ace-source-query. No source parser lives here.
use crate::{
    cache::{
        abc_unit_key, caps_fingerprint, envelope_unwrap, split_units,
        EnvelopeIdentity,
    },
    wire::WireCodec,
};
use ace_artifacts::{
    codec::ChunkKind,
    identity::{QueryKey, RefKind},
    store::{ManagedStore, PutRequest},
};
use ace_av_core::{
    contract::{ExecOutcome, Value},
    function_code::FunctionCode,
    program_snapshot::ProgramSnapshot,
    span_map::SpanSegments,
    CancelFlag, ExecLimits,
};
use ace_core::source::modules::BoundModules;
use ace_semantics_contract::assembly::Manifest;
use ace_source_query::modules::{ModuleProduct, ModuleReceipt, PreparedModuleEdit};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};
const SCHEMA: &str = "av-source-modules/1";
const ASSEMBLY_SCHEMA: &str = "av-source-modules/2";
mod assembly;
pub mod packages;
pub use assembly::assembly_consumer;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Unit {
    name: String,
    artifact: String,
    body_fp: String,
    mint: (usize, usize),
    #[serde(default, skip_serializing_if = "String::is_empty")]
    context: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    schema: String,
    source: String,
    caps: Vec<String>,
    entry: String,
    owner: String,
    units: Vec<Unit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assembly: Option<Manifest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    requirements: Vec<String>,
}
pub struct ModuleAvTarget {
    store: ManagedStore,
    current: Arc<ProgramSnapshot>,
    root: Root,
    pub lowered: u64,
}
pub struct ModuleAvEdit {
    base: String,
    snapshot: Arc<ProgramSnapshot>,
    root: Root,
}
fn span(bound: &BoundModules, name: &str) -> Result<(usize, usize), String> {
    bound
        .program
        .items
        .iter()
        .find_map(|i| match i {
            ace_core::source::ast::Item::Fn(f) if format!("d_{}", f.name.name) == name => {
                Some((f.span.start, f.span.end))
            }
            _ => None,
        })
        .ok_or_else(|| format!("module AV owner `{name}` absent"))
}
fn link(
    root: &Root,
    bound: &BoundModules,
    codes: Vec<Arc<FunctionCode>>,
    revision: u64,
) -> Result<Arc<ProgramSnapshot>, String> {
    let maps = root
        .units
        .iter()
        .map(|u| {
            span(bound, &u.name)
                .map(|s| SpanSegments::identity_range(u.mint.0 as u64, u.mint.1 as u64, s.0 as u64))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Arc::new(ProgramSnapshot::link_with_maps(
        codes,
        &root.entry,
        revision,
        maps,
    )?))
}
fn persist_unit(
    store: &ManagedStore,
    unit: &ace_av_core::mir::MirModule,
    mint: (usize, usize),
    caps: &[String],
    revision: u64,
) -> Result<(Unit, Arc<FunctionCode>), String> {
    persist_unit_with_context(store, unit, mint, caps, revision, "")
}
fn unit_fingerprint(bytes: &[u8], context: &str) -> String {
    if context.is_empty() {
        format!(
            "module-unit-wire/1:{}",
            ace_core::runtime_contract::sha256_hex(bytes)
        )
    } else {
        format!(
            "module-unit-wire/2:{}:{}",
            context,
            ace_core::runtime_contract::sha256_hex(bytes)
        )
    }
}
fn root_revision(root: &Root) -> String {
    ace_core::runtime_contract::sha256_hex(&serde_json::to_vec(root).unwrap())
}
pub(crate) enum UnitPersistError {
    Verify(ace_av_core::MirVerifyError),
    Other(String),
}

impl std::fmt::Display for UnitPersistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UnitPersistError::Verify(e) => write!(f, "{e:?}"),
            UnitPersistError::Other(msg) => f.write_str(msg),
        }
    }
}

pub(crate) fn persist_unit_detailed(
    store: &ManagedStore,
    unit: &ace_av_core::mir::MirModule,
    mint: (usize, usize),
    caps: &[String],
    revision: u64,
    context: &str,
) -> Result<(Unit, Arc<FunctionCode>), UnitPersistError> {
    let (request, code, body_fp) = encode_unit(unit, &caps_fingerprint(caps), revision, context)?;
    let artifact = store
        .put_artifact(request)
        .map_err(|e| UnitPersistError::Other(e.to_string()))?;
    Ok((
        Unit {
            name: unit.funcs[0].name.clone(),
            artifact,
            body_fp,
            mint,
            context: context.into(),
        },
        code,
    ))
}

// The package linker publishes the same verified ABC envelopes together.
// Neither wire admission nor per-function code verification is shared.
fn encode_unit(
    unit: &ace_av_core::mir::MirModule,
    caps_fp: &str,
    revision: u64,
    context: &str,
) -> Result<(PutRequest, Arc<FunctionCode>, String), UnitPersistError> {
    let wire = WireCodec::LegacyAbc;
    let bytes = wire
        .encode(unit)
        .map_err(|e| UnitPersistError::Other(format!("{e:?}")))?;
    let body_fp = unit_fingerprint(&bytes, context);
    let name = unit.funcs[0].name.clone();
    let key = abc_unit_key(&unit.owner.module, &name, &body_fp, caps_fp);
    let envelope = EnvelopeIdentity::abc_bound(&unit.owner.module, &name, &body_fp);
    let loaded = wire.admit_bytes(&bytes, &unit.owner).map_err(|e| match e {
        ace_av_core::AbcAdmissionError::Verify(v) => UnitPersistError::Verify(v),
        other => UnitPersistError::Other(format!("{other:?}")),
    })?;
    let code = Arc::new(
        FunctionCode::admit_unit(loaded, revision).map_err(UnitPersistError::Other)?,
    );
    let request = PutRequest {
        layer: "A09",
        key,
        kind: ChunkKind::LayoutData,
        payload: crate::cache::envelope_wrap(&bytes, &envelope),
        edges: Vec::new(),
        project: None,
    };
    Ok((request, code, body_fp))
}

fn persist_unit_with_context(
    store: &ManagedStore,
    unit: &ace_av_core::mir::MirModule,
    mint: (usize, usize),
    caps: &[String],
    revision: u64,
    context: &str,
) -> Result<(Unit, Arc<FunctionCode>), String> {
    persist_unit_detailed(store, unit, mint, caps, revision, context).map_err(|e| e.to_string())
}
impl ModuleAvTarget {
    pub fn cold(path: &Path, product: &ModuleProduct) -> Result<Self, String> {
        Self::cold_inner(path, product, None)
    }
    fn cold_inner(
        path: &Path,
        product: &ModuleProduct,
        assembly: Option<&Manifest>,
    ) -> Result<Self, String> {
        if let Some(manifest) = assembly {
            self::assembly::admit_manifest(&product.bound, manifest)?;
        }
        let store = ManagedStore::open(path).map_err(|e| e.to_string())?;
        let mir = ace_lowering::lower_checked(&product.compiled.checked, "d_main", 0)
            .map_err(|e| format!("{e:?}"))?;
        let mut root = Root {
            schema: if assembly.is_some() {
                ASSEMBLY_SCHEMA
            } else {
                SCHEMA
            }
            .into(),
            source: product.bound.input_hash.clone(),
            caps: product.bound.capabilities.clone(),
            entry: "d_main".into(),
            owner: mir.owner.module.clone(),
            units: Vec::new(),
            assembly: assembly.cloned(),
            requirements: assembly
                .map(|m| ace_source_query::assembly::entry_requirements(&product.bound, m))
                .transpose()?
                .unwrap_or_default(),
        };
        let mut codes = Vec::new();
        let contexts = assembly
            .map(|m| ace_source_query::assembly::function_input_versions(&product.bound, m))
            .transpose()?
            .unwrap_or_default();
        for unit in split_units(&mir)? {
            let mint = span(&product.bound, &unit.funcs[0].name)?;
            let context = assembly
                .map(|_| {
                    contexts
                        .get(
                            unit.funcs[0]
                                .name
                                .strip_prefix("d_")
                                .ok_or("AV assembly def identity")?,
                        )
                        .cloned()
                        .ok_or("AV assembly context owner absent")
                })
                .transpose()?
                .unwrap_or_default();
            let (record, code) =
                persist_unit_with_context(&store, &unit, mint, &root.caps, 0, &context)?;
            root.units.push(record);
            codes.push(code);
        }
        let lowered = codes.len() as u64;
        let current = link(&root, &product.bound, codes, 0)?;
        Ok(Self {
            store,
            current,
            root,
            lowered,
        })
    }
    pub fn current(&self) -> &Arc<ProgramSnapshot> {
        &self.current
    }
    pub fn run(&self) -> Result<i32, String> {
        if self.root.assembly.is_some() {
            return Err("assembly.current-run-admission-required".into());
        }
        self.execute_current()
    }
    fn execute_current(&self) -> Result<i32, String> {
        let (out, _) = ace_av_core::execute_program(
            &self.current,
            &ExecLimits::default(),
            &CancelFlag::new(false),
        );
        match out {
            ExecOutcome::Success {
                value: Value::I32(n),
                ..
            } => Ok(n),
            other => Err(format!("{other:?}")),
        }
    }
    pub fn prepare(&mut self, edit: &PreparedModuleEdit) -> Result<ModuleAvEdit, String> {
        if self.root.assembly.is_some() {
            return Err("assembly.requires-batch-preparation".into());
        }
        if self.root.source != edit.base_source() {
            return Err("module AV source base mismatch".into());
        }
        if self.root.caps != edit.bound.capabilities {
            return Err("AV module capabilities changed".into());
        }
        let def = format!("d_{}", edit.owner);
        let parts = edit.candidate.parts();
        let index = parts.bundle.modules[0]
            .defs
            .iter()
            .position(|d| d.id_text == def)
            .ok_or("AV module candidate def absent")?;
        ace_core::verify::verify_function_ref(&parts.bundle, index)
            .map_err(|e| format!("{e:?}"))?;
        self.lowered += 1;
        let unit = ace_lowering::lower_function_unit(
            &parts.bundle,
            &def,
            &parts.bundle.requires,
            self.current.revision() + 1,
        )
        .map_err(|e| format!("{e:?}"))?;
        let (record, code) = persist_unit(
            &self.store,
            &unit,
            span(&edit.bound, &def)?,
            &self.root.caps,
            self.current.revision() + 1,
        )?;
        let mut root = Root {
            schema: SCHEMA.into(),
            source: edit.bound.input_hash.clone(),
            caps: self.root.caps.clone(),
            entry: self.root.entry.clone(),
            owner: self.root.owner.clone(),
            units: self.root.units.clone(),
            assembly: None,
            requirements: Vec::new(),
        };
        let slot = root
            .units
            .iter()
            .position(|u| u.name == def)
            .ok_or("AV module candidate owner absent")?;
        root.units[slot] = record;
        let mut codes = self.current.code().to_vec();
        codes[slot] = code;
        let snapshot = link(&root, &edit.bound, codes, self.current.revision() + 1)?;
        Ok(ModuleAvEdit {
            base: root_revision(&self.root),
            snapshot,
            root,
        })
    }
    pub fn validate(&self, edit: &ModuleAvEdit) -> Result<(), String> {
        if edit.base != root_revision(&self.root) {
            return Err("stale AV module edit".into());
        }
        Ok(())
    }
    pub fn commit(&mut self, edit: ModuleAvEdit) -> Result<(), String> {
        self.validate(&edit)?;
        self.current = edit.snapshot;
        self.root = edit.root;
        Ok(())
    }
    pub fn receipt(&self) -> Result<ModuleReceipt, String> {
        write_root(&self.store, &self.root)
    }
    pub fn prepared_receipt(&self, edit: &ModuleAvEdit) -> Result<ModuleReceipt, String> {
        if edit.base != root_revision(&self.root) {
            return Err("stale AV module receipt".into());
        }
        write_root(&self.store, &edit.root)
    }
    pub fn restore(
        path: &Path,
        receipt: &ModuleReceipt,
        bound: &BoundModules,
    ) -> Result<Self, String> {
        Self::restore_inner(path, receipt, bound, None)
    }
    fn restore_inner(
        path: &Path,
        receipt: &ModuleReceipt,
        bound: &BoundModules,
        expected: Option<&Manifest>,
    ) -> Result<Self, String> {
        if let Some(manifest) = expected {
            self::assembly::admit_manifest(bound, manifest)?;
        }
        let store = ManagedStore::open(path).map_err(|e| e.to_string())?;
        let a = store
            .get_artifact_by_id_bounded(&receipt.artifact, 512 * 1024)
            .map_err(|e| e.to_string())?
            .ok_or("AV module root absent")?;
        if a.kind != ChunkKind::SnapshotRecord
            || ace_core::runtime_contract::sha256_hex(&a.payload) != receipt.digest
        {
            return Err("AV module root receipt mismatch".into());
        }
        let root: Root = serde_json::from_slice(&a.payload).map_err(|e| e.to_string())?;
        if root.schema
            != if expected.is_some() {
                ASSEMBLY_SCHEMA
            } else {
                SCHEMA
            }
            || root.assembly.as_ref() != expected
            || root.source != bound.input_hash
            || root.caps != bound.capabilities
            || root.entry != "d_main"
        {
            return Err("AV module source/schema/capability mismatch".into());
        }
        let requirements = expected
            .map(|m| ace_source_query::assembly::entry_requirements(bound, m))
            .transpose()?
            .unwrap_or_default();
        if root.requirements != requirements {
            return Err("AV assembly requirement closure mismatch".into());
        }
        let required: std::collections::BTreeSet<_> =
            root.units.iter().map(|u| u.artifact.clone()).collect();
        if store
            .required_targets(&receipt.artifact)
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            != required
        {
            return Err("AV module required edges mismatch".into());
        }
        let mut codes = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        let contexts = expected
            .map(|m| ace_source_query::assembly::function_input_versions(bound, m))
            .transpose()?
            .unwrap_or_default();
        for u in &root.units {
            let context = expected
                .map(|_| {
                    contexts
                        .get(
                            u.name
                                .strip_prefix("d_")
                                .ok_or("AV assembly def identity")?,
                        )
                        .cloned()
                        .ok_or("AV assembly context owner absent")
                })
                .transpose()?
                .unwrap_or_default();
            if u.context != context {
                return Err("AV assembly unit context mismatch".into());
            }
            if !names.insert(u.name.clone()) {
                return Err("duplicate AV module unit".into());
            }
            let a = store
                .get_artifact_by_id_bounded(&u.artifact, 8 * 1024 * 1024)
                .map_err(|e| e.to_string())?
                .ok_or("AV module unit absent")?;
            if a.kind != ChunkKind::LayoutData {
                return Err("AV module unit carrier mismatch".into());
            }
            let bytes = envelope_unwrap(
                &a.payload,
                &EnvelopeIdentity::abc_bound(&root.owner, &u.name, &u.body_fp),
            )
            .map_err(|e| e.to_string())?;
            if unit_fingerprint(&bytes, &u.context) != u.body_fp {
                return Err("AV module unit digest mismatch".into());
            }
            let expected = ace_av_core::mir::OwnerScope {
                schema: ace_av_core::MIR_SCHEMA.into(),
                module: root.owner.clone(),
            };
            let loaded = WireCodec::LegacyAbc
                .admit_bytes(&bytes, &expected)
                .map_err(|e| format!("{e:?}"))?;
            let code = Arc::new(FunctionCode::admit_unit(loaded, 0)?);
            if code.name() != u.name {
                return Err("AV module unit name mismatch".into());
            }
            codes.push(code);
        }
        if names.len() != bound.origins.len() {
            return Err("AV module owner set mismatch".into());
        }
        let current = link(&root, bound, codes, 0)?;
        Ok(Self {
            store,
            current,
            root,
            lowered: 0,
        })
    }
}
fn write_root(store: &ManagedStore, root: &Root) -> Result<ModuleReceipt, String> {
    let payload = serde_json::to_vec(root).map_err(|e| e.to_string())?;
    if payload.len() > 512 * 1024 {
        return Err("AV module root resource budget".into());
    }
    let digest = ace_core::runtime_contract::sha256_hex(&payload);
    let artifact = store
        .put_artifact(PutRequest {
            layer: "AVM950",
            key: QueryKey {
                layer: "AVM950",
                components: vec![
                    ("schema".into(), root.schema.clone()),
                    ("digest".into(), digest.clone()),
                ],
            },
            kind: ChunkKind::SnapshotRecord,
            payload,
            edges: root
                .units
                .iter()
                .map(|u| (u.artifact.clone(), RefKind::RequiredData))
                .collect(),
            project: None,
        })
        .map_err(|e| e.to_string())?;
    Ok(ModuleReceipt { artifact, digest })
}
