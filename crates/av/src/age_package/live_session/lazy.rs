//! Phase 2 (`SP2-C`): On-demand widget handler compilation backend + `ManagedStore` lazy unit cache.
//!
//! Every cold handler materialized here traverses the exact same static semantic &
//! security admission pipeline (`compile_age_package_widget_runtime_lazy(SingleHandler)` ->
//! `ace_lowering::lower_checked_age_package` -> `verify_mir` -> `admit_unit_mir` ->
//! `ProgramSnapshot::materialize_stub`) or restores a previously verified unit bundle
//! from [`WidgetCacheStore`] (`WireCodec::LegacyAbc::admit_bytes`). ZERO untyped fallback,
//! ZERO `unsafe`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::{QueryKey, RefKind};
use ace_artifacts::store::PutRequest;
use ace_av_core::contract::{
    ABC_SCHEMA, ABC_SEMANTICS, AV_SEMANTICS, MIR_SCHEMA, MIR_SEMANTICS, PRODUCER_ID,
    TEXT_RUNTIME_CAPABILITY,
};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::{
    FnSig, ListTypeRef, MirFieldDef, MirGlobal, MirInstr, MirModule, MirType, OwnerScope,
    RecordTypeRef, VariantArm, VariantTypeRef,
};
use ace_av_core::program_snapshot::{
    LazyCompileHook, LazyCompileOutput, LazyCompileRequest, LazyGlobalDef,
};
use ace_av_core::span_map::SpanSegments;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_widget_runtime_lazy, PackageLazyHints, WidgetLazyMode,
};
use ace_core::source::packages::PackageModuleInput;
use serde::{Deserialize, Serialize};

use super::cache::{
    compute_widget_package_cache_key, envelope_wrap, get_by_artifact_id, get_enveloped_opt,
    ABC_LAYER, EnvelopeIdentity, WidgetCacheStore, WIDGET_PROGRAM_CACHE_VERSION,
};
use super::{add_cell_call_named, find_function, live_view};
use crate::wire::WireCodec;

const LAZY_BUNDLE_OWNER: &str = "age.package/lazy-handler-bundle";

/// Caller configuration required to compile untouched handlers lazily on demand.
#[derive(Clone, Debug)]
pub struct WidgetLazyConfig {
    pub inputs: Vec<PackageModuleInput>,
    pub entry: String,
    pub alias: LegacyWidgetAlias,
    pub capabilities: Vec<String>,
    pub package_key: String,
    pub cache_dir: Option<PathBuf>,
}

impl WidgetLazyConfig {
    /// Construct a config, computing `package_key` automatically via [`compute_widget_package_cache_key`].
    pub fn new(
        inputs: Vec<PackageModuleInput>,
        entry: impl Into<String>,
        alias: LegacyWidgetAlias,
        capabilities: Vec<String>,
        cache_dir: Option<PathBuf>,
    ) -> Self {
        let entry = entry.into();
        let alias_tag = if alias.is_accept() { "Accept" } else { "Reject" };
        let borrowed: Vec<(&str, &str, &str, &str, Option<(&str, &str)>)> = inputs
            .iter()
            .map(|u| {
                let prov = u.provider.as_ref().map(|p| (p.kind.label(), p.source.as_str()));
                (
                    u.package.as_str(),
                    u.version.as_str(),
                    u.id.as_str(),
                    u.source.as_str(),
                    prov,
                )
            })
            .collect();
        let package_key = compute_widget_package_cache_key(&entry, alias_tag, &capabilities, &borrowed);
        Self {
            inputs,
            entry,
            alias,
            capabilities,
            package_key,
            cache_dir,
        }
    }
}

/// Metadata describing one lazy stubbed handler entry registered on [`ProgramSnapshot`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LazyHandlerSpec {
    pub node: usize,
    pub component_module: String,
    pub component_name: String,
    pub message: String,
    pub entry_name: String,
    pub input_cells: Vec<u32>,
    pub model_cell: u32,
    pub closure_hash: String,
}

/// Snapshot of lazy compilation metrics exposed for diagnostics & `SP2-D` gate checks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetLazyStats {
    pub total_handlers: usize,
    pub eager_handlers: usize,
    pub lazy_stubs: usize,
    pub materialized_handlers: usize,
    pub on_demand_compiles: u64,
    pub on_demand_cache_hits: u64,
}

impl WidgetLazyStats {
    /// Percentage of declared component handlers untouched so far (`0.0..=100.0`).
    pub fn untouched_pct(&self) -> f64 {
        if self.total_handlers == 0 {
            return 100.0;
        }
        let untouched = self.lazy_stubs.saturating_sub(self.materialized_handlers);
        (untouched as f64) * 100.0 / (self.total_handlers as f64)
    }
}

#[derive(Debug)]
pub(crate) struct WidgetLazyMetrics {
    pub total_handlers: usize,
    pub eager_handlers: usize,
    pub lazy_stubs: usize,
    pub on_demand_compiles: AtomicU64,
    pub on_demand_cache_hits: AtomicU64,
    pub compiled_entries: Mutex<BTreeSet<String>>,
}

impl WidgetLazyMetrics {
    pub(crate) fn new(eager_handlers: usize, lazy_stubs: usize) -> Self {
        Self {
            total_handlers: eager_handlers + lazy_stubs,
            eager_handlers,
            lazy_stubs,
            on_demand_compiles: AtomicU64::new(0),
            on_demand_cache_hits: AtomicU64::new(0),
            compiled_entries: Mutex::new(BTreeSet::new()),
        }
    }

    pub(crate) fn snapshot(&self) -> WidgetLazyStats {
        let materialized = self.compiled_entries.lock().map(|g| g.len()).unwrap_or(0);
        WidgetLazyStats {
            total_handlers: self.total_handlers,
            eager_handlers: self.eager_handlers,
            lazy_stubs: self.lazy_stubs,
            materialized_handlers: materialized,
            on_demand_compiles: self.on_demand_compiles.load(Ordering::Relaxed),
            on_demand_cache_hits: self.on_demand_cache_hits.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug)]
pub(crate) struct WidgetLazyBackend {
    pub config: WidgetLazyConfig,
    pub hints: PackageLazyHints,
    pub startup_owner: OwnerScope,
    pub startup_capabilities: Vec<String>,
    pub startup_types: Vec<MirType>,
    pub startup_globals: Vec<MirGlobal>,
    pub specs: BTreeMap<String, LazyHandlerSpec>,
    pub compiled_cache: Mutex<BTreeMap<String, Vec<Arc<FunctionCode>>>>,
    pub appended_globals: Mutex<Vec<MirGlobal>>,
    pub metrics: Arc<WidgetLazyMetrics>,
}

#[derive(Debug)]
pub(crate) struct WidgetSessionLazyHook(pub Arc<WidgetLazyBackend>);

impl LazyCompileHook for WidgetSessionLazyHook {
    fn compile_unit(&self, request: &LazyCompileRequest<'_>) -> Result<LazyCompileOutput, String> {
        self.0.compile_entry(request)
    }
}

#[derive(Serialize, Deserialize)]
struct LazyBundleManifestDto {
    format_version: String,
    package_key: String,
    entry_name: String,
    closure_hash: String,
    units: Vec<LazyBundledUnitDto>,
}

#[derive(Serialize, Deserialize)]
struct LazyBundledUnitDto {
    name: String,
    artifact_id: String,
    body_fp: String,
    owner_schema: String,
    owner_module: String,
}

fn lazy_bundle_key(package_key: &str, entry_name: &str, closure_hash: &str) -> QueryKey {
    QueryKey::new(
        &ABC_LAYER,
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            ("owner".into(), LAZY_BUNDLE_OWNER.into()),
            ("kind".into(), "widget-lazy-handler-bundle".into()),
            ("package-key".into(), package_key.into()),
            ("entry".into(), entry_name.into()),
            ("closure-hash".into(), closure_hash.into()),
            ("mir-schema".into(), MIR_SCHEMA.into()),
            ("mir-sem".into(), MIR_SEMANTICS.0.to_string()),
            ("abc-schema".into(), ABC_SCHEMA.into()),
            ("abc-sem".into(), ABC_SEMANTICS.0.to_string()),
            ("av-sem".into(), AV_SEMANTICS.0.to_string()),
            ("abc-codec".into(), WireCodec::LegacyAbc.schema().into()),
            ("cache-ver".into(), WIDGET_PROGRAM_CACHE_VERSION.into()),
        ],
    )
}

fn lazy_unit_query_key(owner_key: &str, unit_name: &str, body_fp: &str) -> QueryKey {
    QueryKey::new(
        &ABC_LAYER,
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            ("owner".into(), owner_key.into()),
            ("kind".into(), "widget-abc-unit".into()),
            ("unit".into(), unit_name.into()),
            ("body-sig".into(), body_fp.into()),
            ("abc-codec".into(), WireCodec::LegacyAbc.schema().into()),
            ("cache-ver".into(), WIDGET_PROGRAM_CACHE_VERSION.into()),
        ],
    )
}

fn lazy_bundle_snapshot_hash(package_key: &str, entry_name: &str, closure_hash: &str) -> u64 {
    ace_av_core::contract::fnv1a64_parts(&[
        WIDGET_PROGRAM_CACHE_VERSION.as_bytes(),
        package_key.as_bytes(),
        entry_name.as_bytes(),
        closure_hash.as_bytes(),
    ])
}

fn diag_enabled() -> bool {
    std::env::var_os("AUTO_AV_CACHE_DIAG").is_some()
}

fn short_entry_slug(entry_name: &str) -> String {
    let hash = ace_core::source::item_tree::sha256(entry_name.as_bytes()).to_hex();
    format!("lz_{}_", &hash[..12])
}

/// Bottom-up intern a `MirType` (and any types it references) from `src_types` into `dst.types`.
fn intern_type_tree(
    dst: &mut MirModule,
    src_types: &[MirType],
    ty_id: u32,
    memo: &mut Vec<Option<u32>>,
) -> Result<u32, String> {
    if let Some(Some(cached)) = memo.get(ty_id as usize) {
        return Ok(*cached);
    }
    let ty = src_types
        .get(ty_id as usize)
        .ok_or_else(|| format!("lazy global intern: type #{ty_id} out of range"))?
        .clone();
    let interned = match ty {
        MirType::I32
        | MirType::Bool
        | MirType::I64
        | MirType::U64
        | MirType::F32
        | MirType::F64
        | MirType::I8
        | MirType::U8
        | MirType::U32
        | MirType::Char
        | MirType::Str
        | MirType::StrView
        | MirType::MutRef
        | MirType::Unit
        | MirType::Dyn
        | MirType::Nil
        | MirType::ExternHandle(_) => dst.intern_type(ty),
        MirType::List(l) => {
            let elem = intern_type_tree(dst, src_types, l.elem, memo)?;
            dst.intern_type(MirType::List(ListTypeRef { elem }))
        }
        MirType::Array(a) => {
            let elem = intern_type_tree(dst, src_types, a.elem, memo)?;
            dst.intern_type(MirType::Array(ace_av_core::mir::ArrayTypeRef { len: a.len, elem }))
        }
        MirType::Place(l) => {
            let elem = intern_type_tree(dst, src_types, l.elem, memo)?;
            dst.intern_type(MirType::Place(ListTypeRef { elem }))
        }
        MirType::Object { elem } => {
            let elem = intern_type_tree(dst, src_types, elem, memo)?;
            dst.intern_type(MirType::Object { elem })
        }
        MirType::Fn(sig) => {
            let mut params = Vec::with_capacity(sig.params.len());
            for p in sig.params {
                params.push(intern_type_tree(dst, src_types, p, memo)?);
            }
            let result = intern_type_tree(dst, src_types, sig.result, memo)?;
            dst.intern_type(MirType::Fn(FnSig { params, result }))
        }
        MirType::Closure(sig) => {
            let mut params = Vec::with_capacity(sig.params.len());
            for p in sig.params {
                params.push(intern_type_tree(dst, src_types, p, memo)?);
            }
            let result = intern_type_tree(dst, src_types, sig.result, memo)?;
            dst.intern_type(MirType::Closure(FnSig { params, result }))
        }
        MirType::Record(r) => {
            let mut fields = Vec::with_capacity(r.fields.len());
            for f in r.fields {
                fields.push(MirFieldDef {
                    name: f.name,
                    ty: intern_type_tree(dst, src_types, f.ty, memo)?,
                });
            }
            dst.intern_type(MirType::Record(RecordTypeRef {
                owner_module: r.owner_module,
                name: r.name,
                fields,
            }))
        }
        MirType::RecordView(r) => {
            let mut fields = Vec::with_capacity(r.fields.len());
            for f in r.fields {
                fields.push(MirFieldDef {
                    name: f.name,
                    ty: intern_type_tree(dst, src_types, f.ty, memo)?,
                });
            }
            dst.intern_type(MirType::RecordView(RecordTypeRef {
                owner_module: r.owner_module,
                name: r.name,
                fields,
            }))
        }
        MirType::Variant(v) => {
            let mut arms = Vec::with_capacity(v.arms.len());
            for a in v.arms {
                let payload = a
                    .payload
                    .map(|p| intern_type_tree(dst, src_types, p, memo))
                    .transpose()?;
                arms.push(VariantArm {
                    name: a.name,
                    payload,
                });
            }
            dst.intern_type(MirType::Variant(VariantTypeRef {
                owner_module: v.owner_module,
                name: v.name,
                arms,
            }))
        }
    };
    if let Some(slot) = memo.get_mut(ty_id as usize) {
        *slot = Some(interned);
    }
    Ok(interned)
}

impl WidgetLazyBackend {
    pub(crate) fn is_lazy_entry(&self, entry_name: &str) -> bool {
        self.specs.contains_key(entry_name)
    }

    pub(crate) fn stats(&self) -> WidgetLazyStats {
        self.metrics.snapshot()
    }

    fn save_bundle(
        dir: &Path,
        package_key: &str,
        entry_name: &str,
        closure_hash: &str,
        units: &[Arc<FunctionCode>],
    ) -> Result<(), String> {
        let store = WidgetCacheStore::open(dir)?;
        let wire = WireCodec::LegacyAbc;
        let mut encoded = Vec::with_capacity(units.len());
        for code in units {
            let unit = code.unit().module();
            let abc_bytes = wire
                .encode(unit)
                .map_err(|e| format!("encode lazy unit `{}`: {e:?}", code.name()))?;
            let body_fp = blake3::hash(&abc_bytes).to_hex().to_string();
            let owner_key = format!("{}:{}", unit.owner.schema, unit.owner.module);
            let qkey = lazy_unit_query_key(&owner_key, code.name(), &body_fp);
            encoded.push((
                code.name().to_owned(),
                unit.owner.schema.clone(),
                unit.owner.module.clone(),
                owner_key,
                body_fp,
                abc_bytes,
                qkey,
            ));
        }

        let mut unit_dtos = Vec::with_capacity(encoded.len());
        let mut edges = Vec::with_capacity(encoded.len());
        let mut pending = Vec::new();
        let mut resolved_ids: Vec<Option<String>> = vec![None; encoded.len()];
        for (idx, (name, _, _, owner_key, body_fp, abc_bytes, qkey)) in encoded.iter().enumerate() {
            if let Ok(Some(existing)) = store.store_ref().get_artifact(ABC_LAYER.id, qkey) {
                if existing.kind == ChunkKind::LayoutData {
                    resolved_ids[idx] = Some(existing.artifact_id);
                    continue;
                }
            }
            let payload = envelope_wrap(abc_bytes, &EnvelopeIdentity::abc_bound(owner_key, name, body_fp));
            pending.push((
                idx,
                PutRequest {
                    layer: ABC_LAYER.id,
                    key: qkey.clone(),
                    kind: ChunkKind::LayoutData,
                    payload,
                    edges: Vec::new(),
                    project: None,
                },
            ));
        }
        if !pending.is_empty() {
            let idxs: Vec<usize> = pending.iter().map(|(idx, _)| *idx).collect();
            let ids = crate::cache::put_batch_with_budget_gc(store.store_ref(), || {
                pending
                    .iter()
                    .map(|(_, req)| PutRequest {
                        layer: req.layer,
                        key: req.key.clone(),
                        kind: req.kind,
                        payload: req.payload.clone(),
                        edges: req.edges.clone(),
                        project: req.project.clone(),
                    })
                    .collect()
            })
            .map_err(|e| format!("store lazy handler batch: {e}"))?;
            for (idx, id) in idxs.into_iter().zip(ids.into_iter()) {
                resolved_ids[idx] = Some(id);
            }
        }
        for (idx, (name, owner_schema, owner_module, _, body_fp, _, _)) in
            encoded.into_iter().enumerate()
        {
            let artifact_id = resolved_ids[idx]
                .take()
                .ok_or_else(|| format!("missing artifact id for lazy unit `{name}`"))?;
            edges.push((artifact_id.clone(), RefKind::RequiredData));
            unit_dtos.push(LazyBundledUnitDto {
                name,
                artifact_id,
                body_fp,
                owner_schema,
                owner_module,
            });
        }
        let manifest = LazyBundleManifestDto {
            format_version: WIDGET_PROGRAM_CACHE_VERSION.to_owned(),
            package_key: package_key.to_owned(),
            entry_name: entry_name.to_owned(),
            closure_hash: closure_hash.to_owned(),
            units: unit_dtos,
        };
        let manifest_bytes =
            serde_json::to_vec(&manifest).map_err(|e| format!("serialize lazy manifest: {e}"))?;
        let mkey = lazy_bundle_key(package_key, entry_name, closure_hash);
        let mhash = lazy_bundle_snapshot_hash(package_key, entry_name, closure_hash);
        crate::cache::put_enveloped(
            store.store_ref(),
            &mkey,
            ABC_LAYER.id,
            &EnvelopeIdentity::manifest(LAZY_BUNDLE_OWNER, mhash),
            &manifest_bytes,
            edges,
            None,
        )
        .map_err(|e| format!("store lazy manifest: {e}"))?;
        Ok(())
    }

    fn restore_bundle(
        dir: &Path,
        package_key: &str,
        entry_name: &str,
        closure_hash: &str,
        expected_owner: &OwnerScope,
    ) -> Result<Option<Vec<Arc<FunctionCode>>>, String> {
        let store = WidgetCacheStore::open(dir)?;
        let mkey = lazy_bundle_key(package_key, entry_name, closure_hash);
        let mhash = lazy_bundle_snapshot_hash(package_key, entry_name, closure_hash);
        let Some(manifest_bytes) = get_enveloped_opt(
            store.store_ref(),
            &mkey,
            ABC_LAYER.id,
            &EnvelopeIdentity::manifest(LAZY_BUNDLE_OWNER, mhash),
        )
        .map_err(|e| format!("read lazy bundle manifest: {e}"))?
        else {
            return Ok(None);
        };
        let manifest: LazyBundleManifestDto = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| format!("decode lazy bundle manifest: {e}"))?;
        if manifest.format_version != WIDGET_PROGRAM_CACHE_VERSION
            || manifest.package_key != package_key
            || manifest.entry_name != entry_name
            || manifest.closure_hash != closure_hash
            || manifest.units.is_empty()
        {
            return Err("lazy bundle manifest identity mismatch".into());
        }
        let wire = WireCodec::LegacyAbc;
        let mut codes = Vec::with_capacity(manifest.units.len());
        for entry in &manifest.units {
            let owner_key = format!("{}:{}", entry.owner_schema, entry.owner_module);
            let abc_bytes = get_by_artifact_id(
                store.store_ref(),
                &entry.artifact_id,
                &EnvelopeIdentity::abc_bound(&owner_key, &entry.name, &entry.body_fp),
            )
            .map_err(|e| format!("read cached lazy unit `{}`: {e}", entry.name))?;
            if blake3::hash(&abc_bytes).to_hex().as_str() != entry.body_fp {
                return Err(format!("cached lazy unit `{}` fingerprint mismatch", entry.name));
            }
            if entry.owner_schema != expected_owner.schema
                || entry.owner_module != expected_owner.module
            {
                return Err(format!("cached lazy unit `{}` owner mismatch", entry.name));
            }
            let loaded = wire
                .admit_bytes(&abc_bytes, expected_owner)
                .map_err(|e| format!("admit cached lazy unit `{}`: {e:?}", entry.name))?;
            let fn_code = FunctionCode::admit_unit(loaded, 0)?;
            if fn_code.name() != entry.name {
                return Err(format!(
                    "cached lazy unit name mismatch: `{}` != `{}`",
                    fn_code.name(),
                    entry.name
                ));
            }
            codes.push(Arc::new(fn_code));
        }
        Ok(Some(codes))
    }

    pub(crate) fn compile_entry(
        &self,
        request: &LazyCompileRequest<'_>,
    ) -> Result<LazyCompileOutput, String> {
        let entry_name = request.unit_name;
        let spec = self
            .specs
            .get(entry_name)
            .cloned()
            .ok_or_else(|| format!("av.lazy.unknown: unknown lazy handler `{entry_name}`"))?;

        // 1) In-process memory cache hit across sessions sharing this WidgetProgram.
        if let Some(units) = self
            .compiled_cache
            .lock()
            .ok()
            .and_then(|g| g.get(entry_name).cloned())
        {
            let _ = self
                .metrics
                .compiled_entries
                .lock()
                .map(|mut g| g.insert(entry_name.to_owned()));
            return Ok(LazyCompileOutput {
                code: Arc::clone(&units[0]),
                span_map: SpanSegments::default(),
                new_globals: Vec::new(),
                extra_units: units[1..]
                    .iter()
                    .map(|u| (Arc::clone(u), SpanSegments::default()))
                    .collect(),
            });
        }

        // 2) Persistent Phase 1 ManagedStore cache hit (admitted via verify_abc!).
        if let Some(dir) = self.config.cache_dir.as_deref() {
            let t0 = Instant::now();
            match Self::restore_bundle(
                dir,
                &self.config.package_key,
                entry_name,
                &spec.closure_hash,
                &self.startup_owner,
            ) {
                Ok(Some(units)) => {
                    self.metrics
                        .on_demand_cache_hits
                        .fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut g) = self.compiled_cache.lock() {
                        g.insert(entry_name.to_owned(), units.clone());
                    }
                    let _ = self
                        .metrics
                        .compiled_entries
                        .lock()
                        .map(|mut g| g.insert(entry_name.to_owned()));
                    if diag_enabled() {
                        eprintln!(
                            "[ace-lazy] CACHE-HIT entry={} msg={} units={} ms={}",
                            entry_name,
                            spec.message,
                            units.len(),
                            t0.elapsed().as_millis()
                        );
                    }
                    return Ok(LazyCompileOutput {
                        code: Arc::clone(&units[0]),
                        span_map: SpanSegments::default(),
                        new_globals: Vec::new(),
                        extra_units: units[1..]
                            .iter()
                            .map(|u| (Arc::clone(u), SpanSegments::default()))
                            .collect(),
                    });
                }
                Ok(None) => {}
                Err(error) => {
                    if diag_enabled() {
                        eprintln!("[ace-lazy] cache restore rejected for `{entry_name}`: {error}");
                    }
                }
            }
        }

        // 3) Cold miss: run full static frontend -> lowering -> mir_verify -> admit_unit_mir
        // for ONLY this handler (+ its transitive St_* callees).
        let compile_t0 = Instant::now();
        let mode = WidgetLazyMode::SingleHandler {
            target_component: (spec.component_module.clone(), spec.component_name.clone()),
            target_message: spec.message.clone(),
            hints: self.hints.clone(),
        };
        let compiled = compile_age_package_widget_runtime_lazy(
            &self.config.inputs,
            &self.config.entry,
            self.config.alias,
            &self.config.capabilities,
            &mode,
        )
        .map_err(|ds| {
            ds.into_iter()
                .map(|d| format!("{}: {} @{}..{}", d.code, d.message, d.span.start, d.span.end))
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let runtime = compiled
            .widget_runtime
            .iter()
            .find(|r| {
                compiled
                    .description
                    .components
                    .get(r.node)
                    .is_some_and(|c| {
                        c.module == spec.component_module && c.name == spec.component_name
                    })
            })
            .ok_or_else(|| {
                format!(
                    "lazy runtime component `{}` ({}) missing after SingleHandler compile",
                    spec.component_name, spec.component_module
                )
            })?;
        let handler_entry = runtime
            .handlers
            .iter()
            .find(|h| h.message == spec.message)
            .ok_or_else(|| {
                format!(
                    "lazy handler `{}` missing in compiled widget runtime",
                    spec.message
                )
            })?;
        let target_sym = compiled
            .symbol_of_in(&spec.component_module, &handler_entry.function)
            .ok_or_else(|| {
                format!(
                    "missing checked symbol for lazy handler `{}::{}`",
                    spec.component_module, handler_entry.function
                )
            })?;
        let target_def = format!("d_{target_sym}");

        let mut mini_mir =
            ace_lowering::lower_checked_age_package(&compiled.checked, &target_def, 0x981)
                .map_err(|error| format!("lower lazy handler `{}`: {error:?}", spec.message))?;
        mini_mir.init.clear();

        if mini_mir.owner.schema != self.startup_owner.schema
            || mini_mir.owner.module != self.startup_owner.module
        {
            return Err(format!(
                "lazy owner mismatch for `{}`: `{}::{}` != `{}::{}`",
                spec.message,
                mini_mir.owner.module,
                mini_mir.owner.schema,
                self.startup_owner.module,
                self.startup_owner.schema
            ));
        }
        if self
            .startup_capabilities
            .iter()
            .any(|c| c == TEXT_RUNTIME_CAPABILITY)
            && !mini_mir.has_text_entry_capability()
        {
            mini_mir.capabilities.push(TEXT_RUNTIME_CAPABILITY.into());
        }

        // Align `mini_mir.globals` ordinals with startup `self.startup_globals` (and append any unseen globals).
        let mut type_memo = vec![None; self.startup_types.len()];
        let mut aligned_globals = Vec::with_capacity(
            request
                .existing_globals
                .max(self.startup_globals.len()),
        );
        for sg in &self.startup_globals {
            let ty = intern_type_tree(&mut mini_mir, &self.startup_types, sg.ty, &mut type_memo)?;
            aligned_globals.push(MirGlobal {
                name: sg.name.clone(),
                ty,
                mutable: sg.mutable,
            });
        }
        let dummy_ty = mini_mir.intern_type(MirType::I32);
        let prev_appended = self
            .appended_globals
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let mut extra_idx = 0usize;
        while aligned_globals.len() < request.existing_globals {
            if let Some(prev) = prev_appended.get(extra_idx) {
                let ty = intern_type_tree(&mut mini_mir, &self.startup_types, prev.ty, &mut type_memo)
                    .unwrap_or(dummy_ty);
                aligned_globals.push(MirGlobal {
                    name: prev.name.clone(),
                    ty,
                    mutable: prev.mutable,
                });
            } else {
                aligned_globals.push(MirGlobal {
                    name: format!("__lazy_pad_{}", aligned_globals.len()),
                    ty: dummy_ty,
                    mutable: true,
                });
            }
            extra_idx += 1;
        }
        let mut new_globals = Vec::new();
        let mut global_remap: BTreeMap<usize, u32> = BTreeMap::new();
        for (old_idx, old_g) in mini_mir.globals.iter().enumerate() {
            if let Some(pos) = aligned_globals.iter().position(|g| g.name == old_g.name) {
                global_remap.insert(old_idx, pos as u32);
            } else {
                let new_idx = aligned_globals.len() as u32;
                let g_copy = old_g.clone();
                aligned_globals.push(g_copy.clone());
                global_remap.insert(old_idx, new_idx);
                if let Ok(mut app) = self.appended_globals.lock() {
                    app.push(g_copy.clone());
                }
                new_globals.push(LazyGlobalDef {
                    global: g_copy,
                    initial_value: None,
                });
            }
        }
        mini_mir.globals = aligned_globals;
        for instr in mini_mir
            .funcs
            .iter_mut()
            .flat_map(|f| &mut f.blocks)
            .flat_map(|b| &mut b.instrs)
        {
            match instr {
                MirInstr::GlobalGet { global, .. }
                | MirInstr::GlobalTake { global, .. }
                | MirInstr::GlobalSet { global, .. } => {
                    let mapped = global_remap.get(&(*global as usize)).copied().ok_or_else(|| {
                        format!("lazy handler `{}` unmapped global #{global}", spec.message)
                    })?;
                    *global = mapped;
                }
                _ => {}
            }
        }

        let target_idx = find_function(&mini_mir, &target_def)?;
        add_cell_call_named(
            &mut mini_mir,
            target_idx,
            &spec.input_cells,
            Some(spec.model_cell),
            entry_name.to_owned(),
        )?;
        let entry_idx = find_function(&mini_mir, entry_name)?;
        mini_mir.init.clear();
        mini_mir.entry = entry_idx;
        live_view::retain_closures(&mut mini_mir, &[entry_idx])?;
        ace_av_core::mir_verify::validate_mir(&mini_mir)
            .map_err(|error| format!("verify lazy handler `{}` MIR: {error:?}", spec.message))?;

        // Namespace helper functions deterministically BEFORE `split_units` so zero
        // helper names can collide with startup or sibling lazy handlers.
        let slug = short_entry_slug(entry_name);
        for func in &mut mini_mir.funcs {
            if func.name != entry_name {
                func.name = format!("{slug}{}", func.name);
            }
        }

        // Appended cells still need the entry unit's complete type mapping.
        let split = if new_globals.is_empty() {
            crate::cache::split_widget_units(&mini_mir)?
        } else {
            crate::cache::split_units(&mini_mir)?
        };
        let mut units = split
            .into_iter()
            .map(|unit| {
                let name = unit.funcs[0].name.clone();
                let owner = unit.owner.clone();
                let loaded = ace_av_core::admit_unit_mir(unit, &owner)
                    .map_err(|error| format!("admit lazy `{name}`: {error:?}"))?;
                FunctionCode::admit_unit(loaded, 0).map(Arc::new)
            })
            .collect::<Result<Vec<_>, _>>()?;

        let entry_pos = units
            .iter()
            .position(|u| u.name() == entry_name)
            .ok_or_else(|| format!("lazy unit `{entry_name}` missing after split_units"))?;
        if entry_pos != 0 {
            units.swap(0, entry_pos);
        }

        if let Some(dir) = self.config.cache_dir.as_deref() {
            if let Err(error) = Self::save_bundle(
                dir,
                &self.config.package_key,
                entry_name,
                &spec.closure_hash,
                &units,
            ) {
                if diag_enabled() {
                    eprintln!("[ace-lazy] cache save warning for `{entry_name}`: {error}");
                }
            }
        }

        self.metrics.on_demand_compiles.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut g) = self.compiled_cache.lock() {
            g.insert(entry_name.to_owned(), units.clone());
        }
        let _ = self
            .metrics
            .compiled_entries
            .lock()
            .map(|mut g| g.insert(entry_name.to_owned()));

        if diag_enabled() {
            eprintln!(
                "[ace-lazy] COMPILE entry={} msg={} units={} ms={}",
                entry_name,
                spec.message,
                units.len(),
                compile_t0.elapsed().as_millis()
            );
        }

        Ok(LazyCompileOutput {
            code: Arc::clone(&units[0]),
            span_map: SpanSegments::default(),
            new_globals,
            extra_units: units[1..]
                .iter()
                .map(|u| (Arc::clone(u), SpanSegments::default()))
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::age_package::live_session::{WidgetProgram, WidgetStoreOwner};
    use crate::age_package::ExecLimits;
    use ace_core::source::age_package::{compile_age_package_widget_runtime_lazy, WidgetLazyMode};
    use ace_core::source::packages::PACKAGES_CAPABILITY;

    struct TempDirGuard(PathBuf);
    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let uniq = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("ace-lazy-test-{label}-{uniq}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn unit(id: &str, source: String) -> PackageModuleInput {
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source,
            provider: None,
        }
    }

    fn twenty_handler_fixture() -> Vec<PackageModuleInput> {
        let mut store_msgs = String::new();
        let mut store_arms = String::new();
        let mut app_msgs = String::from("Init, Alpha, Beta, ");
        let mut app_arms = String::from(
            "        .Init -> { .init_flag = 1 }\n\
             \x20       .Alpha -> {\n\
             \x20           .alpha_hits += 1\n\
             \x20           store.Work()\n\
             \x20       }\n\
             \x20       .Beta -> {\n\
             \x20           .beta_hits += 10\n\
             \x20           store.ExtraWork()\n\
             \x20       }\n",
        );
        for i in 1..=17 {
            let msg = format!("Unused{i:02}");
            if i > 1 {
                store_msgs.push_str(", ");
                app_msgs.push_str(", ");
            }
            store_msgs.push_str(&msg);
            app_msgs.push_str(&msg);
            store_arms.push_str(&format!("        .{msg} -> {{ .work_total += {i} }}\n"));
            app_arms.push_str(&format!("        .{msg} -> {{ store.{msg}() }}\n"));
        }

        let app_src = format!(
            "use work_store: WorkStore\n\
             widget App {{\n\
             \x20   msg {{ {app_msgs} }}\n\
             \x20   model {{\n\
             \x20       var init_flag int = 0\n\
             \x20       var alpha_hits int = 0\n\
             \x20       var beta_hits int = 0\n\
             \x20   }}\n\
             \x20   on {{\n\
             {app_arms}\
             \x20   }}\n\
             \x20   view {{\n\
             \x20       col {{\n\
             \x20           text f\"init=${{.init_flag}} a=${{.alpha_hits}} b=${{.beta_hits}} w=${{.store.work_total}}\" {{}}\n\
             \x20       }}\n\
             \x20   }}\n\
             }}\n"
        );
        let store_src = format!(
            "store WorkStore {{\n\
             \x20   model {{ var work_total int = 0 }}\n\
             \x20   msg {{ Work, ExtraWork, {store_msgs} }}\n\
             \x20   on {{\n\
             \x20       .Work -> {{ .work_total += 100 }}\n\
             \x20       .ExtraWork -> {{ .work_total += 200 }}\n\
             {store_arms}\
             \x20   }}\n\
             }}\n"
        );
        vec![unit("app", app_src), unit("work_store", store_src)]
    }

    #[test]
    fn g_demand_cold_start_leaves_untouched_handlers_uncompiled() {
        let inputs = twenty_handler_fixture();
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();

        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();
        let stats0 = program.lazy_stats().expect("lazy stats present");
        assert!(
            stats0.untouched_pct() >= 85.0,
            "expected >= 85% untouched at boot, got {}% ({stats0:?})",
            stats0.untouched_pct()
        );
        assert_eq!(stats0.on_demand_compiles, 0);

        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        assert_eq!(session.lazy_compile_count(), 0);
        assert!(session.is_handler_compiled("Init"));
        assert!(!session.is_handler_compiled("Alpha"));
        assert!(!session.is_handler_compiled("Beta"));
        assert!(!session.is_handler_compiled("Unused01"));

        let v0 = format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap());
        assert!(v0.contains("init=1 a=0 b=0 w=0"), "unexpected boot view: {v0}");

        // Dispatch Alpha on demand: compiles ONLY Alpha (+ StoreWork), preserves live model state!
        session.dispatch("Alpha", &[], &limits).unwrap();
        assert_eq!(session.lazy_compile_count(), 1);
        assert!(session.is_handler_compiled("Alpha"));
        assert!(!session.is_handler_compiled("Beta"));
        for i in 1..=17 {
            assert!(!session.is_handler_compiled(&format!("Unused{i:02}")));
        }

        let v1 = format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap());
        assert!(v1.contains("init=1 a=1 b=0 w=100"), "unexpected post-Alpha view: {v1}");
    }

    #[test]
    fn g_ord_dispatch_order_independence() {
        let inputs = twenty_handler_fixture();
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compile_fresh = || {
            let compiled = compile_age_package_widget_runtime_lazy(
                &inputs,
                "app::app",
                LegacyWidgetAlias::Accept,
                &caps,
                &WidgetLazyMode::LazyStartup,
            )
            .unwrap();
            let cfg = WidgetLazyConfig::new(
                inputs.clone(),
                "app::app",
                LegacyWidgetAlias::Accept,
                caps.clone(),
                None,
            );
            let prog = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();
            (compiled, prog)
        };

        let limits = ExecLimits::default();
        let (c1, p1) = compile_fresh();
        let s1 = p1.open(1, &limits).unwrap();
        s1.dispatch("Alpha", &[], &limits).unwrap();
        s1.dispatch("Beta", &[], &limits).unwrap();
        let v1 = format!("{:?}", s1.package_view(&c1.description, &c1.widget_refs, &limits).unwrap());

        let (c2, p2) = compile_fresh();
        let s2 = p2.open(1, &limits).unwrap();
        s2.dispatch("Beta", &[], &limits).unwrap();
        s2.dispatch("Alpha", &[], &limits).unwrap();
        let v2 = format!("{:?}", s2.package_view(&c2.description, &c2.widget_refs, &limits).unwrap());

        assert_eq!(v1, v2);
        assert!(v1.contains("init=1 a=1 b=10 w=300"), "unexpected commutative state: {v1}");
    }

    #[test]
    fn lazy_child_component_handler_with_shared_store() {
        let inputs = vec![
            unit(
                "app",
                r#"
use child: ChildPanel
use shared_store: SharedStore
widget App {
    msg { Init, RootOnly }
    model { var root_val int = 5 }
    on {
        .Init -> { .root_val = 7 }
        .RootOnly -> { .root_val += 1 }
    }
    view {
        col {
            text f"root=${.root_val} shared=${.store.total}" {}
            ChildPanel {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "child",
                r#"
use shared_store: SharedStore
widget ChildPanel {
    msg { BumpChild }
    model { var child_val int = 2 }
    on {
        .BumpChild -> {
            .child_val += 3
            store.AddShared(10)
        }
    }
    view {
        text f"child=${.child_val} cshared=${.store.total}" {}
    }
}
"#
                .to_owned(),
            ),
            unit(
                "shared_store",
                r#"
store SharedStore {
    model { var total int = 0 }
    msg { AddShared(int) }
    on {
        .AddShared(delta) -> { .total += delta }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let view0 = session
            .start_routed(&limits, || {
                session.package_view(&compiled.description, &compiled.widget_refs, &limits)
            })
            .unwrap();
        let s0 = format!("{view0:?}");
        assert!(s0.contains("root=7 shared=0") && s0.contains("child=2 cshared=0"), "{s0}");
        assert_eq!(session.lazy_compile_count(), 0);
        assert!(!session.is_child_handler_compiled(1, "BumpChild"));

        session.dispatch_child(&[0, 1], "BumpChild", &[], &limits).unwrap();
        assert_eq!(session.lazy_compile_count(), 1);
        assert!(session.is_child_handler_compiled(1, "BumpChild"));

        let view1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(
            view1.contains("root=7 shared=10") && view1.contains("child=5 cshared=10"),
            "{view1}"
        );
    }

    #[test]
    fn lazy_cache_store_warm_restore_and_unit_cache_hit() {
        let dir = TempDirGuard::new("warm-hit");
        let store = WidgetCacheStore::open(&dir.0).unwrap();
        let inputs = twenty_handler_fixture();
        let caps = vec![PACKAGES_CAPABILITY.into()];

        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(
            inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            caps,
            Some(dir.0.clone()),
        );
        let pkg_key = cfg.package_key.clone();
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();
        program.save_to_cache(&store, &pkg_key, None).unwrap();

        let limits = ExecLimits::default();
        let cold_sess = program.open(1, &limits).unwrap();
        cold_sess.dispatch("Alpha", &[], &limits).unwrap();
        let cold_stats = program.lazy_stats().unwrap();
        assert_eq!(cold_stats.on_demand_compiles, 1);
        assert_eq!(cold_stats.on_demand_cache_hits, 0);

        // Warm restore from ManagedStore: startup restores only eager units, Alpha hits cache!
        let (warm_prog, _, restore_stats) = WidgetProgram::restore_from_cache(&store, &pkg_key)
            .unwrap()
            .expect("warm lazy manifest restore must hit");
        assert!(restore_stats.manifest_hit);

        let warm_sess = warm_prog.open(1, &limits).unwrap();
        assert!(!warm_sess.is_handler_compiled("Alpha"));
        warm_sess.dispatch("Alpha", &[], &limits).unwrap();
        let warm_stats_1 = warm_prog.lazy_stats().unwrap();
        assert_eq!(warm_stats_1.on_demand_cache_hits, 1);
        assert_eq!(warm_stats_1.on_demand_compiles, 0);

        // Cold handler Beta wasn't persisted yet -> compiles once cleanly and caches!
        warm_sess.dispatch("Beta", &[], &limits).unwrap();
        let warm_stats_2 = warm_prog.lazy_stats().unwrap();
        assert_eq!(warm_stats_2.on_demand_cache_hits, 1);
        assert_eq!(warm_stats_2.on_demand_compiles, 1);

        let view = format!(
            "{:?}",
            warm_sess
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view.contains("init=1 a=1 b=10 w=300"), "{view}");
    }

    #[test]
    fn lazy_outbound_deferred_handler_preserves_queue_local() {
        let inputs = vec![
            unit(
                "app",
                r#"
use tree_stub: TreeStub
widget App {
    msg { Init, GotToggle(str) }
    model { var last_toggle str = "none" }
    on {
        .Init -> { .last_toggle = "ready" }
        .GotToggle(id str) -> { .last_toggle = id }
    }
    view {
        col {
            text f"toggled=${.last_toggle}" {}
            TreeStub(on_toggle: .GotToggle($event)) {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "tree_stub",
                r#"
widget TreeStub (on_toggle: msg) {
    msg { Init, WantToggle(str), "toggle"(str) }
    model { var ready int = 0 }
    on {
        .Init -> { .ready = 1 }
        .WantToggle(id str) -> { ."toggle"(id) }
    }
    view {
        text f"ready=${.ready}" {}
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .expect("LazyStartup must synthesize outbound queue local for eager handlers even when outbound senders are deferred");
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let view0 = format!(
            "{:?}",
            session
                .start_routed(&limits, || {
                    session.package_view(&compiled.description, &compiled.widget_refs, &limits)
                })
                .unwrap()
        );
        assert!(view0.contains("toggled=ready") && view0.contains("ready=1"), "{view0}");
        assert!(!session.is_child_handler_compiled(1, "WantToggle"));

        session
            .dispatch_child(
                &[0, 1],
                "WantToggle",
                &[crate::age_package::ComponentFieldValue::Str("node-42".into())],
                &limits,
            )
            .unwrap();
        assert!(session.is_child_handler_compiled(1, "WantToggle"));

        let view1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view1.contains("toggled=node-42"), "{view1}");
    }

    #[test]
    fn lazy_legacy_widget_delegation_preserves_int_payload_in_view() {
        let inputs = vec![
            unit(
                "app",
                r#"
use pick_store: PickStore
widget App {
    view {
        col {
            text f"picked=${.store.picked}" {}
            for idx, row in .store.rows {
                button (text: row) {
                    onclick: .Pick(idx)
                }
            }
        }
    }
    on {
        .Init -> { store.Init() }
        .Pick(i) -> { store.PickAt(i) }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "pick_store",
                r#"
store PickStore {
    model {
        var rows List<str> = []
        var picked str = "none"
    }
    msg { Init, PickAt(int) }
    on {
        .Init -> {
            .rows = ["alpha", "beta"]
        }
        .PickAt(i) -> {
            .picked = .rows[i]
        }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .expect("LazyStartup must preserve int payload inferred via legacy delegation");
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let sess = program.open(1, &limits).unwrap();
        sess.dispatch("Init", &[], &limits).unwrap();
        assert!(!sess.is_handler_compiled("Pick"));

        sess.dispatch("Pick", &[crate::age_package::ComponentFieldValue::Int(1)], &limits)
            .unwrap();
        assert!(sess.is_handler_compiled("Pick"));

        let view = format!(
            "{:?}",
            sess.package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view.contains("picked=beta"), "{view}");
    }

    #[test]
    fn lazy_deferred_handler_with_ui_focus_matches_startup_model_cell() {
        let inputs = vec![
            unit(
                "app",
                r#"
use focus_box: FocusBox
widget App {
    msg { Init }
    model { var ok int = 1 }
    on {
        .Init -> { .ok = 1 }
    }
    view {
        col {
            text f"ok=${.ok}" {}
            FocusBox {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "focus_box",
                r#"
widget FocusBox {
    msg { Init, Tick, Target }
    model { var focused int = 0 }
    on {
        .Init -> { .focused = 0 }
        .Target -> { .focused = 2 }
        .Tick -> {
            .focused = 1
            ui.focus(".Target")
        }
    }
    view {
        col {
            text f"focused=${.focused}" {}
            button "Target" { onclick: .Target }
        }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let _ = session
            .start_routed(&limits, || {
                session.package_view(&compiled.description, &compiled.widget_refs, &limits)
            })
            .unwrap();
        assert!(!session.is_child_handler_compiled(1, "Tick"));

        session.dispatch_child(&[0, 1], "Tick", &[], &limits).unwrap();
        assert!(session.is_child_handler_compiled(1, "Tick"));

        let view = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view.contains("focused=1"), "{view}");
    }

    #[test]
    fn lazy_deferred_handler_preserves_widget_list_promoted_view_data_model() {
        let inputs = vec![
            unit(
                "app",
                r#"
use panel_host: PanelHost
widget App {
    msg { Init, Tick }
    model {
        var panels List = [{id: "a", title: "Alpha"}]
        var ticks int = 0
    }
    on {
        .Init -> { .ticks = 0 }
        .Tick -> { .ticks += 1 }
    }
    view {
        col {
            text f"ticks=${.ticks}" {}
            PanelHost(panels: .panels) {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "panel_host",
                r#"
widget PanelHost (panels: List = []) {
    msg { Bump }
    model { var count int = 0 }
    on {
        .Bump -> { .count += 1 }
    }
    view {
        col {
            for p in .panels {
                text p.title {}
            }
            text f"count=${.count}" {}
        }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let _ = session
            .start_routed(&limits, || {
                session.package_view(&compiled.description, &compiled.widget_refs, &limits)
            })
            .unwrap();
        assert!(!session.is_handler_compiled("Tick"));
        assert!(!session.is_child_handler_compiled(1, "Bump"));

        session.dispatch("Tick", &[], &limits).unwrap();
        assert!(session.is_handler_compiled("Tick"));

        session.dispatch_child(&[0, 1], "Bump", &[], &limits).unwrap();
        assert!(session.is_child_handler_compiled(1, "Bump"));

        let view = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view.contains("ticks=1") && view.contains("Alpha") && view.contains("count=1"), "{view}");
    }

    #[test]
    fn lazy_deferred_handler_preserves_imported_store_and_widget_list_reproject() {
        let inputs = vec![
            unit(
                "app",
                r#"
use app_store: AppStore
use panel_host: PanelHost
widget App {
    msg { Init, Tick }
    model {
        var panels List = [{id: "a", title: "Alpha"}]
        var init_panels List = [{id: "b", title: "Beta"}]
        var pokes int = 0
    }
    on {
        .Init -> {
            let seeded = .init_panels
            if seeded.len() > 0 {
                store.LoadWorkspace()
            }
        }
        .Tick -> {
            .pokes += 1
            store.Poke()
        }
    }
    view {
        col {
            text f"pokes=${.pokes} exp=${.store.expanded_count}" {}
            PanelHost(panels: .panels) {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "app_store",
                r#"
store AppStore {
    model {
        var expanded_count int = 1
    }
    msg { LoadWorkspace, Poke }
    on {
        .LoadWorkspace -> {
            .expanded_count = 2
        }
        .Poke -> {
            .expanded_count += 1
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "panel_host",
                r#"
widget PanelHost (panels: List = []) {
    msg { Bump }
    model { var clicks int = 0 }
    on {
        .Bump -> { .clicks += 1 }
    }
    view {
        col {
            for p in .panels {
                text p.title {}
            }
            text f"clicks=${.clicks}" {}
        }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let view0 = format!(
            "{:?}",
            session
                .start_routed(&limits, || {
                    session.package_view(&compiled.description, &compiled.widget_refs, &limits)
                })
                .unwrap()
        );
        assert!(view0.contains("Alpha") && view0.contains("exp=2"), "{view0}");
        assert!(!session.is_handler_compiled("Tick"));
        assert!(!session.is_child_handler_compiled(1, "Bump"));

        session.dispatch("Tick", &[], &limits).unwrap();
        assert!(session.is_handler_compiled("Tick"));

        session.dispatch_child(&[0, 1], "Bump", &[], &limits).unwrap();
        assert!(session.is_child_handler_compiled(1, "Bump"));

        let view1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view1.contains("pokes=1 exp=3") && view1.contains("clicks=1"), "{view1}");
    }

    #[test]
    fn lazy_deferred_handler_promotes_empty_view_data_lists_matching_startup_cell() {
        let inputs = vec![
            unit(
                "app",
                r#"
use file_dialog_stub: FileDialogStub
widget App {
    msg { Init }
    model { var ok int = 1 }
    on {
        .Init -> { .ok = 1 }
    }
    view {
        col {
            text f"ok=${.ok}" {}
            FileDialogStub {}
        }
    }
}
"#
                .to_owned(),
            ),
            unit(
                "file_dialog_stub",
                r#"
widget FileDialogStub (filters: List = []) {
    msg { Init, Tick, Target }
    model {
        var entries = []
        var roots = []
        var ready int = 0
    }
    on {
        .Init -> { .ready = 1 }
        .Target -> { .ready = 2 }
        .Tick -> {
            .entries = []
            .roots = []
            ui.focus(".Target")
        }
    }
    view {
        col {
            for r in .roots {
                text r {}
            }
            for e in .entries {
                text e {}
            }
            button "Target" { onclick: .Target }
        }
    }
}
"#
                .to_owned(),
            ),
        ];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let owner = WidgetStoreOwner::default();
        let session = program.link_routed(1, 0, &owner, "inst-1").unwrap();
        let _ = session
            .start_routed(&limits, || {
                session.package_view(&compiled.description, &compiled.widget_refs, &limits)
            })
            .unwrap();
        assert!(!session.is_child_handler_compiled(1, "Tick"));

        session.dispatch_child(&[0, 1], "Tick", &[], &limits).unwrap();
        assert!(session.is_child_handler_compiled(1, "Tick"));
    }

    fn explorer_like_fixture() -> Vec<PackageModuleInput> {
        vec![unit(
            "app",
            r#"
fn is_image_ext(e str) bool {
    return e == "png" || e == "jpg"
}
widget App {
    msg { Init, Tick }
    model {
        var ready int = 0
        var d_ext = []
        var files_view = [
            {
                id: 0,
                name: "",
                sel: false
            }
        ]
    }
    on {
        .Init -> {
            .ready = 1
        }
        .Tick -> {
            var exts_l = []
            exts_l.push("md")
            exts_l.push("png")
            .d_ext = exts_l
            var fv = []
            var i int = 0
            while i < .d_ext.len() {
                let mark bool = is_image_ext(.d_ext[i])
                fv.push({
                    id: i,
                    name: .d_ext[i],
                    sel: mark
                })
                i = i + 1
            }
            .files_view = fv
        }
    }
    view {
        col {
            text f"ready=${.ready}" {}
            for item in .files_view {
                text f"${item.id}:${item.name}:${item.sel}" {}
            }
        }
    }
}
"#
            .to_owned(),
        )]
    }

    #[test]
    fn lazy_deferred_handler_matches_startup_for_built_scalar_list_and_object_view_data() {
        let inputs = explorer_like_fixture();
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        assert!(!session.is_handler_compiled("Tick"));

        session.dispatch("Tick", &[], &limits).unwrap();
        assert!(session.is_handler_compiled("Tick"));
        let view = session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let rendered = format!("{view:?}");
        assert!(rendered.contains("1:png:true"), "unexpected view: {rendered}");
    }

    #[test]
    fn lazy_deferred_handler_preserves_startup_inferred_record_list_when_init_stubbed() {
        let inputs = vec![unit(
            "app",
            r#"
widget App {
    msg { Init, Touch }
    model {
        var rows = []
        var hits int = 0
    }
    on {
        .Init -> {
            var r = []
            r.push({ title: "hello" })
            .rows = r
        }
        .Touch -> {
            .hits = .hits + 1
        }
    }
    view {
        col {
            text f"hits=${.hits}" {}
            for row in .rows {
                text row.title {}
            }
        }
    }
}
"#
            .to_owned(),
        )];
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(inputs, "app::app", LegacyWidgetAlias::Accept, caps, None);
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();

        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        assert!(!session.is_handler_compiled("Touch"));

        session.dispatch("Touch", &[], &limits).unwrap();
        assert!(session.is_handler_compiled("Touch"));
        let view = session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let rendered = format!("{view:?}");
        assert!(rendered.contains("hits=1"), "unexpected view: {rendered}");
        assert!(rendered.contains("hello"), "unexpected view: {rendered}");
    }

    #[test]
    fn lazy_cache_store_preserves_model_data_and_frozen_list_hints() {
        let dir = TempDirGuard::new("lazy-model-hints-cache");
        let store = WidgetCacheStore::open(&dir.0).unwrap();
        let inputs = explorer_like_fixture();
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let compiled = compile_age_package_widget_runtime_lazy(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            &WidgetLazyMode::LazyStartup,
        )
        .unwrap();
        let cfg = WidgetLazyConfig::new(
            inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            caps,
            Some(dir.0.clone()),
        );
        let pkg_key = cfg.package_key.clone();
        let program = WidgetProgram::prepare_lazy(&compiled, "app::app", cfg).unwrap();
        program.save_to_cache(&store, &pkg_key, None).unwrap();

        let (restored, _, restore_stats) = WidgetProgram::restore_from_cache(&store, &pkg_key)
            .unwrap()
            .expect("expected warm lazy cache hit");
        assert!(restore_stats.manifest_hit);

        let limits = ExecLimits::default();
        let session = restored.open(1, &limits).unwrap();
        assert!(!session.is_handler_compiled("Tick"));

        session.dispatch("Tick", &[], &limits).unwrap();
        assert!(session.is_handler_compiled("Tick"));
        let view = session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let rendered = format!("{view:?}");
        assert!(rendered.contains("1:png:true"), "unexpected view: {rendered}");
    }
}
