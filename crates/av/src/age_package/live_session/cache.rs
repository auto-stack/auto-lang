//! Persistent `ManagedStore` cache for compiled `WidgetProgram` packages (Design 76 Phase 1 / SP1-B).
//!
//! Each compiled function/adapter unit is encoded as an independent ABC unit
//! (`WireCodec::LegacyAbc`), content-hashed, deduplicated against `ABC_LAYER`,
//! and committed via bounded `ManagedStore::put_artifact_batch` transactions.
//! A package manifest binds `package_key` (over producer, schema/semantic
//! versions, capabilities, and all source/provider inputs) to the ordered unit
//! `artifact_id` list via `RefKind::RequiredData` edges plus lightweight
//! runtime metadata (`WidgetProgramMetaDto` and opaque host `extra_meta`).
//!
//! Restore never trusts persisted bytes on faith (Invariant I-2): every restored
//! unit passes through `WireCodec::LegacyAbc.admit_bytes` (`decode_abc` +
//! `verify_abc` + `verify_mir_with_deadline`), and the assembled `WidgetProgram`
//! passes `ProgramSnapshot::link_with_host_inputs` link-time admission before
//! returning.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::{QueryKey, RefKind};
use ace_artifacts::store::PutRequest;
use ace_av_core::contract::{
    fnv1a64_parts, ABC_SCHEMA, ABC_SEMANTICS, AV_SEMANTICS, MIR_SCHEMA, MIR_SEMANTICS,
    PRODUCER_ID,
};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::{
    ExternHandleRef,
    FnSig, ListTypeRef, MirFieldDef, MirGlobal, MirModule, MirType, OwnerScope, RecordTypeRef,
    VariantArm, VariantTypeRef,
};
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::span_map::SpanSegments;
use ace_core::source::age_component::ImportedStore;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    AgeWidgetWatchSource, ForwardLiteral, FrozenListElementHint, ModelDataLazyHint,
    PackageLazyHints, AGE_PACKAGE_DOMAIN, FILE_LIST_BINDING, TODO_SERVICE_BINDING,
};
use ace_core::source::packages::{PackageImplLayer, PackageModuleInput, ProviderKind};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

use super::children::{Child, ChildrenProgram, Outbound, Property, Site, StoreFields, Timer};
use super::lazy::{LazyHandlerSpec, WidgetLazyBackend, WidgetLazyConfig, WidgetLazyMetrics, WidgetSessionLazyHook};
use super::watch::Watch;
use super::{HostEntry, WidgetProgram};
pub(super) use crate::cache::{
    envelope_wrap, get_by_artifact_id, get_enveloped_opt, open_store, put_enveloped, ABC_LAYER,
    EnvelopeIdentity,
};
use crate::wire::WireCodec;

pub const WIDGET_PROGRAM_CACHE_VERSION: &str = "ace.widget-program-cache/v8";
const MANIFEST_ENVELOPE_OWNER: &str = "age.package/widget-program";
/// Keep each staging batch well below half of `ManagedStore::STAGING_BUDGET` (8 MiB),
/// since `put_batch_inner` reserves `2 * total_framed`.
const MAX_BATCH_FRAMED_BYTES: u64 = 2 * 1024 * 1024;
const MAX_BATCH_UNITS: usize = 256;

/// Opaque handle to an opened `ManagedStore` used by `WidgetProgram` caching.
pub struct WidgetCacheStore {
    root: PathBuf,
    store: ace_artifacts::store::ManagedStore,
}

impl WidgetCacheStore {
    /// Open or create a `ManagedStore` at `root`.
    pub fn open(root: &Path) -> Result<Self, String> {
        let store = open_store(root).map_err(|error| format!("open widget cache store: {error}"))?;
        Ok(Self {
            root: root.to_path_buf(),
            store,
        })
    }

    pub(super) fn store_ref(&self) -> &ace_artifacts::store::ManagedStore {
        &self.store
    }
}

/// Telemetry returned by `WidgetProgram::save_to_cache` and `WidgetProgram::restore_from_cache`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetCacheStats {
    pub manifest_hit: bool,
    pub units_total: usize,
    pub units_written: usize,
    pub units_reused: usize,
    pub units_restored: usize,
    pub encode_ms: u64,
    pub store_ms: u64,
    pub restore_verify_ms: u64,
}

/// Compute a collision-resistant cache key for an assembled AGE widget package.
///
/// Each module tuple is `(package, version, id, source, provider_kind, provider_source)`.
pub fn compute_widget_package_cache_key(
    entry: &str,
    alias_tag: &str,
    capabilities: &[String],
    modules: &[(&str, &str, &str, &str, Option<(&str, &str)>)],
) -> String {
    let mut hasher = blake3::Hasher::new();
    let feed = |hasher: &mut blake3::Hasher, bytes: &[u8]| {
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    feed(&mut hasher, WIDGET_PROGRAM_CACHE_VERSION.as_bytes());
    feed(&mut hasher, PRODUCER_ID.as_bytes());
    feed(&mut hasher, MIR_SCHEMA.as_bytes());
    feed(&mut hasher, &MIR_SEMANTICS.0.to_le_bytes());
    feed(&mut hasher, ABC_SCHEMA.as_bytes());
    feed(&mut hasher, &ABC_SEMANTICS.0.to_le_bytes());
    feed(&mut hasher, &AV_SEMANTICS.0.to_le_bytes());
    feed(&mut hasher, WireCodec::LegacyAbc.schema().as_bytes());
    feed(&mut hasher, AGE_PACKAGE_DOMAIN.as_bytes());
    feed(&mut hasher, entry.as_bytes());
    feed(&mut hasher, alias_tag.as_bytes());

    let mut caps: Vec<&str> = capabilities.iter().map(String::as_str).collect();
    caps.sort_unstable();
    hasher.update(&(caps.len() as u64).to_le_bytes());
    for cap in caps {
        feed(&mut hasher, cap.as_bytes());
    }

    hasher.update(&(modules.len() as u64).to_le_bytes());
    for (package, version, id, source, provider) in modules {
        feed(&mut hasher, package.as_bytes());
        feed(&mut hasher, version.as_bytes());
        feed(&mut hasher, id.as_bytes());
        feed(&mut hasher, source.as_bytes());
        match provider {
            Some((kind, psrc)) => {
                hasher.update(&[1]);
                feed(&mut hasher, kind.as_bytes());
                feed(&mut hasher, psrc.as_bytes());
            }
            None => {
                hasher.update(&[0]);
            }
        }
    }
    hasher.finalize().to_hex().to_string()
}

fn manifest_key(package_key: &str) -> QueryKey {
    QueryKey::new(
        &ABC_LAYER,
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            ("owner".into(), MANIFEST_ENVELOPE_OWNER.into()),
            ("kind".into(), "widget-program-manifest".into()),
            ("package-key".into(), package_key.into()),
            ("abc-codec".into(), WireCodec::LegacyAbc.schema().into()),
            ("av-sem".into(), AV_SEMANTICS.0.to_string()),
            ("cache-ver".into(), WIDGET_PROGRAM_CACHE_VERSION.into()),
        ],
    )
}

fn unit_key(owner_key: &str, unit_name: &str, body_fp: &str) -> QueryKey {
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

fn manifest_snapshot_hash(package_key: &str) -> u64 {
    fnv1a64_parts(&[WIDGET_PROGRAM_CACHE_VERSION.as_bytes(), package_key.as_bytes()])
}

#[derive(Serialize, Deserialize)]
struct WidgetManifestDto {
    format_version: String,
    package_key: String,
    owner_schema: String,
    owner_module: String,
    profile: String,
    capabilities: Vec<String>,
    mir_types: Vec<MirTypeDto>,
    mir_globals: Vec<MirGlobalDto>,
    init_names: Vec<String>,
    widget_meta: WidgetProgramMetaDto,
    units: Vec<CachedUnitEntryDto>,
    extra_meta_b64: Option<String>,
    #[serde(default)]
    lazy_manifest: Option<WidgetLazyManifestDto>,
}

#[derive(Serialize, Deserialize)]
struct WidgetLazyManifestDto {
    source_bundle_artifact_id: String,
    source_bundle_fp: String,
    specs: Vec<LazyHandlerSpec>,
    hints: PackageLazyHintsDto,
    eager_handlers: usize,
}

#[derive(Serialize, Deserialize)]
struct ModelDataLazyHintDto {
    module_key: String,
    component: String,
    assigned_fields: Vec<String>,
    handler_iterated_fields: Vec<String>,
    view_iterated_fields: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum FrozenListElementHintDto {
    Scalar(String),
    Record(Vec<(String, String)>),
    Dynamic,
}

#[derive(Serialize, Deserialize)]
struct PackageLazyHintsDto {
    uses_text_split: bool,
    uses_checked_text_methods: bool,
    needs_linked_text_predicates: bool,
    uses_substr: bool,
    uses_http: bool,
    force_auto_profile: bool,
    component_queues: Vec<(String, String, bool, bool, bool)>,
    #[serde(default)]
    view_data_overrides: Vec<(String, String, Vec<String>, Vec<String>)>,
    #[serde(default)]
    model_data_hints: Vec<ModelDataLazyHintDto>,
    #[serde(default)]
    frozen_built_lists: Vec<(String, String, Vec<(String, FrozenListElementHintDto)>)>,
}

#[derive(Serialize, Deserialize)]
struct SourceBundleDto {
    entry: String,
    alias_accept: bool,
    capabilities: Vec<String>,
    inputs: Vec<ModuleInputDto>,
}

#[derive(Serialize, Deserialize)]
struct ModuleInputDto {
    package: String,
    version: String,
    id: String,
    source: String,
    provider: Option<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct CachedUnitEntryDto {
    name: String,
    artifact_id: String,
    body_fp: String,
    owner_schema: String,
    owner_module: String,
}

#[derive(Serialize, Deserialize)]
enum MirTypeDto {
    I32,
    Bool,
    Fn(FnSigDto),
    I64,
    U64,
    F32,
    F64,
    I8,
    U8,
    U32,
    Record(RecordTypeRefDto),
    RecordView(RecordTypeRefDto),
    Char,
    Str,
    StrView,
    MutRef,
    List(ListTypeRefDto),
    Array(ArrayTypeRefDto),
    Variant(VariantTypeRefDto),
    Place(ListTypeRefDto),
    Closure(FnSigDto),
    Unit,
    Dyn,
    Nil,
    Object { elem: u32 },
    ExternHandle { owner_module: String, name: String },
}

#[derive(Serialize, Deserialize)]
struct FnSigDto {
    params: Vec<u32>,
    result: u32,
}

#[derive(Serialize, Deserialize)]
struct MirFieldDefDto {
    name: String,
    ty: u32,
}

#[derive(Serialize, Deserialize)]
struct RecordTypeRefDto {
    owner_module: String,
    name: String,
    fields: Vec<MirFieldDefDto>,
}

#[derive(Serialize, Deserialize)]
struct ListTypeRefDto {
    elem: u32,
}

/// PLAN-1355: the `(len, elem)` of a fixed-length array type.
#[derive(Serialize, Deserialize)]
struct ArrayTypeRefDto {
    len: u32,
    elem: u32,
}

#[derive(Serialize, Deserialize)]
struct VariantArmDto {
    name: String,
    payload: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct VariantTypeRefDto {
    owner_module: String,
    name: String,
    arms: Vec<VariantArmDto>,
}

#[derive(Serialize, Deserialize)]
struct MirGlobalDto {
    name: String,
    ty: u32,
    mutable: bool,
}

#[derive(Serialize, Deserialize)]
struct HostEntryDto {
    key: String,
    message: String,
    entry: String,
    cell: u32,
}

#[derive(Serialize, Deserialize)]
struct ImportedStoreDto {
    module: String,
    name: String,
    fields: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum WatchSourceDto {
    Property(usize),
    Model(usize),
}

#[derive(Serialize, Deserialize)]
struct WatchDto {
    entry: String,
    sources: Vec<WatchSourceDto>,
    immediate: bool,
}

#[derive(Serialize, Deserialize)]
struct TimerDto {
    message: String,
    every_ms: u32,
    condition: Option<String>,
}

#[derive(Serialize, Deserialize)]
enum ForwardLiteralDto {
    Str(String),
    Int(i32),
    Bool(bool),
}

#[derive(Serialize, Deserialize)]
struct OutboundDto {
    field: usize,
    messages: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize)]
struct StoreFieldsDto {
    from_root: Vec<(usize, usize)>,
    to_root: Vec<(usize, usize)>,
}

#[derive(Serialize, Deserialize)]
enum PropertyDto {
    Evaluated(String),
    Scoped {
        name: String,
        setter: String,
        ty: String,
    },
}

#[derive(Serialize, Deserialize)]
struct SiteDto {
    owner: usize,
    span_start: usize,
    node: usize,
    props: Vec<PropertyDto>,
    channels: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
struct ChildDto {
    id: usize,
    initialize: Option<String>,
    inputs: Vec<u32>,
    model: Option<u32>,
    name: String,
    field_names: Vec<(String, String)>,
    view: String,
    handlers: BTreeMap<String, String>,
    context_handler: Option<String>,
    viewport_handler: Option<String>,
    watches: Vec<WatchDto>,
    timers: Vec<TimerDto>,
    forwards: BTreeMap<String, (String, Vec<ForwardLiteralDto>)>,
    outbound: Option<OutboundDto>,
    focus_field: Option<usize>,
    navigation_field: Option<usize>,
    store: Vec<StoreFieldsDto>,
}

#[derive(Serialize, Deserialize)]
struct ChildrenProgramDto {
    root: usize,
    root_model: u32,
    root_watches: Vec<WatchDto>,
    components: Vec<ChildDto>,
    sites: Vec<SiteDto>,
    scratch: Vec<u32>,
    entries: Vec<u32>,
    host_messages: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
struct WidgetProgramMetaDto {
    init: String,
    view: String,
    timers: Vec<Option<String>>,
    handlers: BTreeMap<String, String>,
    context_handler: Option<String>,
    host_replies: Vec<HostEntryDto>,
    child_views: Vec<((String, String), String)>,
    children: Option<ChildrenProgramDto>,
    input_setters: Vec<((u32, String), String)>,
    payload_ctors: BTreeMap<String, (String, Vec<String>)>,
    uses_http: bool,
    fields: Vec<(String, String)>,
    model_cell: usize,
    outbound: bool,
    focus_field: Option<usize>,
    navigation_field: Option<usize>,
    store: Vec<ImportedStoreDto>,
}

fn host_binding_static_key(key: &str) -> Result<&'static str, String> {
    if key == FILE_LIST_BINDING {
        Ok(FILE_LIST_BINDING)
    } else if key == TODO_SERVICE_BINDING {
        Ok(TODO_SERVICE_BINDING)
    } else {
        Err(format!("unknown host reply binding `{key}` in cached manifest"))
    }
}

fn scoped_scalar_static_ty(ty: &str) -> Result<&'static str, String> {
    match ty {
        "str" => Ok("str"),
        "i32" => Ok("i32"),
        "bool" => Ok("bool"),
        other => Err(format!("unknown scoped scalar type `{other}` in cached manifest")),
    }
}

fn mir_type_to_dto(ty: &MirType) -> MirTypeDto {
    match ty {
        MirType::I32 => MirTypeDto::I32,
        MirType::Bool => MirTypeDto::Bool,
        MirType::Fn(sig) => MirTypeDto::Fn(FnSigDto {
            params: sig.params.clone(),
            result: sig.result,
        }),
        MirType::I64 => MirTypeDto::I64,
        MirType::U64 => MirTypeDto::U64,
        MirType::F32 => MirTypeDto::F32,
        MirType::F64 => MirTypeDto::F64,
        MirType::I8 => MirTypeDto::I8,
        MirType::U8 => MirTypeDto::U8,
        MirType::U32 => MirTypeDto::U32,
        MirType::Record(r) => MirTypeDto::Record(RecordTypeRefDto {
            owner_module: r.owner_module.clone(),
            name: r.name.clone(),
            fields: r
                .fields
                .iter()
                .map(|f| MirFieldDefDto {
                    name: f.name.clone(),
                    ty: f.ty,
                })
                .collect(),
        }),
        MirType::RecordView(r) => MirTypeDto::RecordView(RecordTypeRefDto {
            owner_module: r.owner_module.clone(),
            name: r.name.clone(),
            fields: r
                .fields
                .iter()
                .map(|f| MirFieldDefDto {
                    name: f.name.clone(),
                    ty: f.ty,
                })
                .collect(),
        }),
        MirType::Char => MirTypeDto::Char,
        MirType::Str => MirTypeDto::Str,
        MirType::StrView => MirTypeDto::StrView,
        MirType::MutRef => MirTypeDto::MutRef,
        MirType::List(l) => MirTypeDto::List(ListTypeRefDto { elem: l.elem }),
        MirType::Array(a) => MirTypeDto::Array(ArrayTypeRefDto {
            len: a.len,
            elem: a.elem,
        }),
        MirType::Variant(v) => MirTypeDto::Variant(VariantTypeRefDto {
            owner_module: v.owner_module.clone(),
            name: v.name.clone(),
            arms: v
                .arms
                .iter()
                .map(|a| VariantArmDto {
                    name: a.name.clone(),
                    payload: a.payload,
                })
                .collect(),
        }),
        MirType::Place(l) => MirTypeDto::Place(ListTypeRefDto { elem: l.elem }),
        MirType::Closure(sig) => MirTypeDto::Closure(FnSigDto {
            params: sig.params.clone(),
            result: sig.result,
        }),
        MirType::Unit => MirTypeDto::Unit,
        MirType::Dyn => MirTypeDto::Dyn,
        MirType::Nil => MirTypeDto::Nil,
        MirType::Object { elem } => MirTypeDto::Object { elem: *elem },
        MirType::ExternHandle(h) => MirTypeDto::ExternHandle {
            owner_module: h.owner_module.clone(),
            name: h.name.clone(),
        },
    }
}

fn mir_type_from_dto(dto: MirTypeDto) -> MirType {
    match dto {
        MirTypeDto::I32 => MirType::I32,
        MirTypeDto::Bool => MirType::Bool,
        MirTypeDto::Fn(sig) => MirType::Fn(FnSig {
            params: sig.params,
            result: sig.result,
        }),
        MirTypeDto::I64 => MirType::I64,
        MirTypeDto::U64 => MirType::U64,
        MirTypeDto::F32 => MirType::F32,
        MirTypeDto::F64 => MirType::F64,
        MirTypeDto::I8 => MirType::I8,
        MirTypeDto::U8 => MirType::U8,
        MirTypeDto::U32 => MirType::U32,
        MirTypeDto::Record(r) => MirType::Record(RecordTypeRef {
            owner_module: r.owner_module,
            name: r.name,
            fields: r
                .fields
                .into_iter()
                .map(|f| MirFieldDef {
                    name: f.name,
                    ty: f.ty,
                })
                .collect(),
        }),
        MirTypeDto::RecordView(r) => MirType::RecordView(RecordTypeRef {
            owner_module: r.owner_module,
            name: r.name,
            fields: r
                .fields
                .into_iter()
                .map(|f| MirFieldDef {
                    name: f.name,
                    ty: f.ty,
                })
                .collect(),
        }),
        MirTypeDto::Char => MirType::Char,
        MirTypeDto::Str => MirType::Str,
        MirTypeDto::StrView => MirType::StrView,
        MirTypeDto::MutRef => MirType::MutRef,
        MirTypeDto::List(l) => MirType::List(ListTypeRef { elem: l.elem }),
        MirTypeDto::Array(a) => MirType::Array(ace_av_core::mir::ArrayTypeRef {
            len: a.len,
            elem: a.elem,
        }),
        MirTypeDto::Variant(v) => MirType::Variant(VariantTypeRef {
            owner_module: v.owner_module,
            name: v.name,
            arms: v
                .arms
                .into_iter()
                .map(|a| VariantArm {
                    name: a.name,
                    payload: a.payload,
                })
                .collect(),
        }),
        MirTypeDto::Place(l) => MirType::Place(ListTypeRef { elem: l.elem }),
        MirTypeDto::Closure(sig) => MirType::Closure(FnSig {
            params: sig.params,
            result: sig.result,
        }),
        MirTypeDto::Unit => MirType::Unit,
        MirTypeDto::Dyn => MirType::Dyn,
        MirTypeDto::Nil => MirType::Nil,
        MirTypeDto::Object { elem } => MirType::Object { elem },
        MirTypeDto::ExternHandle { owner_module, name } => {
            MirType::ExternHandle(ExternHandleRef { owner_module, name })
        }
    }
}

fn watch_to_dto(w: &Watch) -> WatchDto {
    WatchDto {
        entry: w.entry.clone(),
        sources: w
            .sources()
            .iter()
            .map(|s| match s {
                AgeWidgetWatchSource::Property(i) => WatchSourceDto::Property(*i),
                AgeWidgetWatchSource::Model(i) => WatchSourceDto::Model(*i),
            })
            .collect(),
        immediate: w.immediate(),
    }
}

fn watch_from_dto(dto: WatchDto) -> Watch {
    Watch::from_parts(
        dto.entry,
        dto.sources
            .into_iter()
            .map(|s| match s {
                WatchSourceDto::Property(i) => AgeWidgetWatchSource::Property(i),
                WatchSourceDto::Model(i) => AgeWidgetWatchSource::Model(i),
            })
            .collect(),
        dto.immediate,
    )
}

fn children_to_dto(c: &ChildrenProgram) -> ChildrenProgramDto {
    ChildrenProgramDto {
        root: c.root,
        root_model: c.root_model,
        root_watches: c.root_watches.iter().map(watch_to_dto).collect(),
        components: c
            .components
            .iter()
            .map(|(&id, child)| ChildDto {
                id,
                initialize: child.initialize.clone(),
                inputs: child.inputs.clone(),
                model: child.model,
                name: child.name.clone(),
                field_names: child.field_names.clone(),
                view: child.view.clone(),
                handlers: child.handlers.clone(),
                context_handler: child.context_handler.clone(),
                viewport_handler: child.viewport_handler.clone(),
                watches: child.watches.iter().map(watch_to_dto).collect(),
                timers: child
                    .timers
                    .iter()
                    .map(|t| TimerDto {
                        message: t.message.clone(),
                        every_ms: t.every_ms,
                        condition: t.condition.clone(),
                    })
                    .collect(),
                forwards: child
                    .forwards
                    .iter()
                    .map(|(k, (target, lits))| {
                        (
                            k.clone(),
                            (
                                target.clone(),
                                lits.iter()
                                    .map(|l| match l {
                                        ForwardLiteral::Str(s) => ForwardLiteralDto::Str(s.clone()),
                                        ForwardLiteral::Int(i) => ForwardLiteralDto::Int(*i),
                                        ForwardLiteral::Bool(b) => ForwardLiteralDto::Bool(*b),
                                    })
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
                outbound: child.outbound.as_ref().map(|o| OutboundDto {
                    field: o.field,
                    messages: o.messages.clone(),
                }),
                focus_field: child.focus_field,
                navigation_field: child.navigation_field,
                store: child
                    .store
                    .iter()
                    .map(|sf| StoreFieldsDto {
                        from_root: sf.from_root.clone(),
                        to_root: sf.to_root.clone(),
                    })
                    .collect(),
            })
            .collect(),
        sites: c
            .sites
            .iter()
            .map(|(&(owner, span_start), site)| SiteDto {
                owner,
                span_start,
                node: site.node,
                props: site
                    .props
                    .iter()
                    .map(|p| match p {
                        Property::Evaluated(e) => PropertyDto::Evaluated(e.clone()),
                        Property::Scoped { name, setter, ty } => PropertyDto::Scoped {
                            name: name.clone(),
                            setter: setter.clone(),
                            ty: (*ty).to_owned(),
                        },
                    })
                    .collect(),
                channels: site.channels.clone(),
            })
            .collect(),
        scratch: c.scratch.clone(),
        entries: c.entries.clone(),
        host_messages: c.host_messages.clone(),
    }
}

fn children_from_dto(dto: ChildrenProgramDto) -> Result<ChildrenProgram, String> {
    let mut components = BTreeMap::new();
    for child in dto.components {
        components.insert(
            child.id,
            Child {
                initialize: child.initialize,
                inputs: child.inputs,
                model: child.model,
                name: child.name,
                field_names: child.field_names,
                view: child.view,
                handlers: child.handlers,
                context_handler: child.context_handler,
                viewport_handler: child.viewport_handler,
                watches: child.watches.into_iter().map(watch_from_dto).collect(),
                timers: child
                    .timers
                    .into_iter()
                    .map(|t| Timer {
                        message: t.message,
                        every_ms: t.every_ms,
                        condition: t.condition,
                    })
                    .collect(),
                forwards: child
                    .forwards
                    .into_iter()
                    .map(|(k, (target, lits))| {
                        (
                            k,
                            (
                                target,
                                lits.into_iter()
                                    .map(|l| match l {
                                        ForwardLiteralDto::Str(s) => ForwardLiteral::Str(s),
                                        ForwardLiteralDto::Int(i) => ForwardLiteral::Int(i),
                                        ForwardLiteralDto::Bool(b) => ForwardLiteral::Bool(b),
                                    })
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
                outbound: child.outbound.map(|o| Outbound {
                    field: o.field,
                    messages: o.messages,
                }),
                focus_field: child.focus_field,
                navigation_field: child.navigation_field,
                store: child
                    .store
                    .into_iter()
                    .map(|sf| StoreFields {
                        from_root: sf.from_root,
                        to_root: sf.to_root,
                    })
                    .collect(),
            },
        );
    }
    let mut sites = BTreeMap::new();
    for site in dto.sites {
        let mut props = Vec::with_capacity(site.props.len());
        for p in site.props {
            props.push(match p {
                PropertyDto::Evaluated(e) => Property::Evaluated(e),
                PropertyDto::Scoped { name, setter, ty } => Property::Scoped {
                    name,
                    setter,
                    ty: scoped_scalar_static_ty(&ty)?,
                },
            });
        }
        sites.insert(
            (site.owner, site.span_start),
            Site {
                node: site.node,
                props,
                channels: site.channels,
            },
        );
    }
    Ok(ChildrenProgram {
        root: dto.root,
        root_model: dto.root_model,
        root_watches: dto.root_watches.into_iter().map(watch_from_dto).collect(),
        components,
        sites,
        scratch: dto.scratch,
        entries: dto.entries,
        host_messages: dto.host_messages,
    })
}

impl WidgetProgram {
    /// Persist this compiled `WidgetProgram` and optional opaque host metadata into
    /// `ManagedStore`, deduplicating per-unit ABC blobs and flushing new units via
    /// bounded `put_artifact_batch` transactions.
    pub fn save_to_cache(
        &self,
        cache: &WidgetCacheStore,
        package_key: &str,
        extra_meta: Option<&[u8]>,
    ) -> Result<WidgetCacheStats, String> {
        let wire = WireCodec::LegacyAbc;
        let encode_start = Instant::now();
        let mut encoded_units = Vec::with_capacity(self.codes.len());
        for code in &self.codes {
            let unit = code.unit().module();
            let abc_bytes = wire
                .encode(unit)
                .map_err(|error| format!("encode widget unit `{}`: {error:?}", code.name()))?;
            let body_fp = blake3::hash(&abc_bytes).to_hex().to_string();
            let owner_key = format!("{}:{}", unit.owner.schema, unit.owner.module);
            let qkey = unit_key(&owner_key, code.name(), &body_fp);
            encoded_units.push((
                code.name().to_owned(),
                unit.owner.schema.clone(),
                unit.owner.module.clone(),
                owner_key,
                body_fp,
                abc_bytes,
                qkey,
            ));
        }
        let encode_ms = encode_start.elapsed().as_millis() as u64;

        let store_start = Instant::now();
        let mut resolved_ids: Vec<Option<String>> = vec![None; encoded_units.len()];
        let mut pending: Vec<(usize, PutRequest)> = Vec::new();
        let mut units_reused = 0usize;
        let mut units_written = 0usize;

        for (idx, (name, _, _, owner_key, body_fp, abc_bytes, qkey)) in
            encoded_units.iter().enumerate()
        {
            if let Ok(Some(existing)) = cache.store.get_artifact(ABC_LAYER.id, qkey) {
                if existing.kind == ChunkKind::LayoutData {
                    resolved_ids[idx] = Some(existing.artifact_id);
                    units_reused += 1;
                    continue;
                }
            }
            let payload = envelope_wrap(
                abc_bytes,
                &EnvelopeIdentity::abc_bound(owner_key, name, body_fp),
            );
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

        fn flush_batch(
            cache: &WidgetCacheStore,
            batch: &mut Vec<(usize, PutRequest)>,
            resolved_ids: &mut [Option<String>],
            units_written: &mut usize,
        ) -> Result<(), String> {
            if batch.is_empty() {
                return Ok(());
            }
            let indices: Vec<usize> = batch.iter().map(|(idx, _)| *idx).collect();
            let ids = crate::cache::put_batch_with_budget_gc(&cache.store, || {
                batch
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
            .map_err(|error| format!("store widget unit batch: {error}"))?;
            batch.clear();
            for (idx, id) in indices.into_iter().zip(ids.into_iter()) {
                resolved_ids[idx] = Some(id);
                *units_written += 1;
            }
            Ok(())
        }

        let mut batch: Vec<(usize, PutRequest)> = Vec::new();
        let mut batch_framed: u64 = 0;
        for (idx, req) in pending {
            let framed = (req.payload.len() + ace_artifacts::codec::CHUNK_HEADER_LEN) as u64;
            if framed.saturating_mul(2) > ace_artifacts::store::ManagedStore::STAGING_BUDGET {
                flush_batch(cache, &mut batch, &mut resolved_ids, &mut units_written)?;
                batch_framed = 0;
                let id = crate::cache::put_with_budget_gc(&cache.store, || PutRequest {
                    layer: req.layer,
                    key: req.key.clone(),
                    kind: req.kind,
                    payload: req.payload.clone(),
                    edges: req.edges.clone(),
                    project: req.project.clone(),
                })
                .map_err(|error| format!("store oversized widget unit: {error}"))?;
                resolved_ids[idx] = Some(id);
                units_written += 1;
                continue;
            }
            if !batch.is_empty()
                && (batch.len() >= MAX_BATCH_UNITS
                    || batch_framed.saturating_add(framed) > MAX_BATCH_FRAMED_BYTES)
            {
                flush_batch(cache, &mut batch, &mut resolved_ids, &mut units_written)?;
                batch_framed = 0;
            }
            batch_framed = batch_framed.saturating_add(framed);
            batch.push((idx, req));
        }
        flush_batch(cache, &mut batch, &mut resolved_ids, &mut units_written)?;

        let mut unit_entries = Vec::with_capacity(encoded_units.len());
        let mut edges = Vec::with_capacity(encoded_units.len());
        for (idx, (name, owner_schema, owner_module, _, body_fp, _, _)) in
            encoded_units.into_iter().enumerate()
        {
            let artifact_id = resolved_ids[idx]
                .take()
                .ok_or_else(|| format!("missing artifact id for `{name}`"))?;
            edges.push((artifact_id.clone(), RefKind::RequiredData));
            unit_entries.push(CachedUnitEntryDto {
                name,
                artifact_id,
                body_fp,
                owner_schema,
                owner_module,
            });
        }

        let lazy_manifest = if let Some(backend) = &self.lazy_backend {
            let bundle = SourceBundleDto {
                entry: backend.config.entry.clone(),
                alias_accept: backend.config.alias.is_accept(),
                capabilities: backend.config.capabilities.clone(),
                inputs: backend
                    .config
                    .inputs
                    .iter()
                    .map(|u| ModuleInputDto {
                        package: u.package.clone(),
                        version: u.version.clone(),
                        id: u.id.clone(),
                        source: u.source.clone(),
                        provider: u
                            .provider
                            .as_ref()
                            .map(|p| (p.kind.label().to_owned(), p.source.clone())),
                    })
                    .collect(),
            };
            let bundle_bytes = serde_json::to_vec(&bundle)
                .map_err(|e| format!("serialize lazy source bundle: {e}"))?;
            let bundle_fp = blake3::hash(&bundle_bytes).to_hex().to_string();
            let bkey = unit_key("age.package/lazy-source", "source-bundle", &bundle_fp);
            let bundle_id = match cache.store.get_artifact(ABC_LAYER.id, &bkey) {
                Ok(Some(existing)) if existing.kind == ChunkKind::LayoutData => existing.artifact_id,
                _ => {
                    let payload = envelope_wrap(
                        &bundle_bytes,
                        &EnvelopeIdentity::abc_bound(
                            "age.package/lazy-source",
                            "source-bundle",
                            &bundle_fp,
                        ),
                    );
                    crate::cache::put_with_budget_gc(&cache.store, || PutRequest {
                        layer: ABC_LAYER.id,
                        key: bkey.clone(),
                        kind: ChunkKind::LayoutData,
                        payload: payload.clone(),
                        edges: Vec::new(),
                        project: None,
                    })
                    .map_err(|e| format!("store lazy source bundle: {e}"))?
                }
            };
            edges.push((bundle_id.clone(), RefKind::RequiredData));
            Some(WidgetLazyManifestDto {
                source_bundle_artifact_id: bundle_id,
                source_bundle_fp: bundle_fp,
                specs: backend.specs.values().cloned().collect(),
                hints: PackageLazyHintsDto {
                    uses_text_split: backend.hints.uses_text_split,
                    uses_checked_text_methods: backend.hints.uses_checked_text_methods,
                    needs_linked_text_predicates: backend.hints.needs_linked_text_predicates,
                    uses_substr: backend.hints.uses_substr,
                    uses_http: backend.hints.uses_http,
                    force_auto_profile: backend.hints.force_auto_profile,
                    component_queues: backend
                        .hints
                        .component_queues
                        .iter()
                        .map(|((m, n), &(o, f, nav))| (m.clone(), n.clone(), o, f, nav))
                        .collect(),
                    view_data_overrides: backend
                        .hints
                        .view_data_overrides
                        .iter()
                        .map(|((m, n), (mutated, used))| {
                            (
                                m.clone(),
                                n.clone(),
                                mutated.iter().cloned().collect(),
                                used.iter().cloned().collect(),
                            )
                        })
                        .collect(),
                    model_data_hints: backend
                        .hints
                        .model_data_hints
                        .iter()
                        .map(|((m, n), h)| ModelDataLazyHintDto {
                            module_key: m.clone(),
                            component: n.clone(),
                            assigned_fields: h.assigned_fields.iter().cloned().collect(),
                            handler_iterated_fields: h
                                .handler_iterated_fields
                                .iter()
                                .cloned()
                                .collect(),
                            view_iterated_fields: h.view_iterated_fields.iter().cloned().collect(),
                        })
                        .collect(),
                    frozen_built_lists: backend
                        .hints
                        .frozen_built_lists
                        .iter()
                        .map(|((m, n), fields)| {
                            let encoded = fields
                                .iter()
                                .map(|(f, h)| {
                                    let dto = match h {
                                        FrozenListElementHint::Scalar(w) => {
                                            FrozenListElementHintDto::Scalar(w.clone())
                                        }
                                        FrozenListElementHint::Record(r) => {
                                            FrozenListElementHintDto::Record(r.clone())
                                        }
                                        FrozenListElementHint::Dynamic => {
                                            FrozenListElementHintDto::Dynamic
                                        }
                                    };
                                    (f.clone(), dto)
                                })
                                .collect();
                            (m.clone(), n.clone(), encoded)
                        })
                        .collect(),
                },
                eager_handlers: backend.metrics.eager_handlers,
            })
        } else {
            None
        };

        let manifest = WidgetManifestDto {
            format_version: WIDGET_PROGRAM_CACHE_VERSION.to_owned(),
            package_key: package_key.to_owned(),
            owner_schema: self.mir.owner.schema.clone(),
            owner_module: self.mir.owner.module.clone(),
            profile: self.mir.profile.clone(),
            capabilities: self.mir.capabilities.clone(),
            mir_types: self.mir.types.iter().map(mir_type_to_dto).collect(),
            mir_globals: self
                .mir
                .globals
                .iter()
                .map(|g| MirGlobalDto {
                    name: g.name.clone(),
                    ty: g.ty,
                    mutable: g.mutable,
                })
                .collect(),
            init_names: self.init_names.clone(),
            widget_meta: WidgetProgramMetaDto {
                init: self.init.clone(),
                view: self.view.clone(),
                timers: self.timers.clone(),
                handlers: self.handlers.clone(),
                context_handler: self.context_handler.clone(),
                host_replies: self
                    .host_replies
                    .iter()
                    .map(|(k, v)| HostEntryDto {
                        key: (*k).to_owned(),
                        message: v.message.clone(),
                        entry: v.entry.clone(),
                        cell: v.cell,
                    })
                    .collect(),
                child_views: self
                    .child_views
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
                children: self.children.as_ref().map(children_to_dto),
                input_setters: self
                    .input_setters
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
                payload_ctors: self.payload_ctors.clone(),
                uses_http: self.uses_http,
                fields: self.fields.clone(),
                model_cell: self.model_cell,
                outbound: self.outbound,
                focus_field: self.focus_field,
                navigation_field: self.navigation_field,
                store: self
                    .store
                    .iter()
                    .map(|s| ImportedStoreDto {
                        module: s.module.clone(),
                        name: s.name.clone(),
                        fields: s.fields.clone(),
                    })
                    .collect(),
            },
            units: unit_entries,
            extra_meta_b64: extra_meta.map(|bytes| BASE64_STANDARD.encode(bytes)),
            lazy_manifest,
        };
        let manifest_bytes = serde_json::to_vec(&manifest)
            .map_err(|error| format!("serialize widget cache manifest: {error}"))?;
        let mkey = manifest_key(package_key);
        let mhash = manifest_snapshot_hash(package_key);
        put_enveloped(
            &cache.store,
            &mkey,
            ABC_LAYER.id,
            &EnvelopeIdentity::manifest(MANIFEST_ENVELOPE_OWNER, mhash),
            &manifest_bytes,
            edges,
            None,
        )
        .map_err(|error| format!("store widget cache manifest: {error}"))?;
        let store_ms = store_start.elapsed().as_millis() as u64;

        Ok(WidgetCacheStats {
            manifest_hit: false,
            units_total: self.codes.len(),
            units_written,
            units_reused,
            units_restored: 0,
            encode_ms,
            store_ms,
            restore_verify_ms: 0,
        })
    }

    /// Attempt to restore a persisted `WidgetProgram` and optional opaque host metadata
    /// from `ManagedStore`.
    ///
    /// Returns `Ok(None)` on a clean cache miss. Returns `Err(_)` on corrupt, tampered,
    /// mismatched, or non-admissible payloads (fail-closed, never returning unverified code).
    pub fn restore_from_cache(
        cache: &WidgetCacheStore,
        package_key: &str,
    ) -> Result<Option<(Arc<Self>, Option<Vec<u8>>, WidgetCacheStats)>, String> {
        let mkey = manifest_key(package_key);
        let mhash = manifest_snapshot_hash(package_key);
        let Some(manifest_bytes) = get_enveloped_opt(
            &cache.store,
            &mkey,
            ABC_LAYER.id,
            &EnvelopeIdentity::manifest(MANIFEST_ENVELOPE_OWNER, mhash),
        )
        .map_err(|error| format!("read widget cache manifest: {error}"))?
        else {
            return Ok(None);
        };

        let verify_start = Instant::now();
        let manifest: WidgetManifestDto = serde_json::from_slice(&manifest_bytes)
            .map_err(|error| format!("decode widget cache manifest: {error}"))?;
        if manifest.format_version != WIDGET_PROGRAM_CACHE_VERSION {
            return Err(format!(
                "widget manifest version mismatch: `{}` != `{}`",
                manifest.format_version, WIDGET_PROGRAM_CACHE_VERSION
            ));
        }
        if manifest.package_key != package_key {
            return Err("widget manifest package key mismatch".into());
        }

        let wire = WireCodec::LegacyAbc;
        let mut codes = Vec::with_capacity(manifest.units.len());
        for entry in &manifest.units {
            let owner_key = format!("{}:{}", entry.owner_schema, entry.owner_module);
            let abc_bytes = get_by_artifact_id(
                &cache.store,
                &entry.artifact_id,
                &EnvelopeIdentity::abc_bound(&owner_key, &entry.name, &entry.body_fp),
            )
            .map_err(|error| format!("read cached widget unit `{}`: {error}", entry.name))?;
            let actual_fp = blake3::hash(&abc_bytes).to_hex().to_string();
            if actual_fp != entry.body_fp {
                return Err(format!(
                    "cached widget unit `{}` fingerprint mismatch",
                    entry.name
                ));
            }
            let expected_owner = OwnerScope {
                schema: entry.owner_schema.clone(),
                module: entry.owner_module.clone(),
            };
            let loaded = wire
                .admit_bytes(&abc_bytes, &expected_owner)
                .map_err(|error| format!("admit cached widget unit `{}`: {error:?}", entry.name))?;
            let fn_code = FunctionCode::admit_unit(loaded, 0)?;
            if fn_code.name() != entry.name {
                return Err(format!(
                    "cached widget unit name mismatch: expected `{}`, got `{}`",
                    entry.name,
                    fn_code.name()
                ));
            }
            codes.push(Arc::new(fn_code));
        }

        let mut mir = MirModule::new(OwnerScope {
            schema: manifest.owner_schema,
            module: manifest.owner_module,
        });
        mir.profile = manifest.profile;
        mir.capabilities = manifest.capabilities;
        mir.types = manifest.mir_types.into_iter().map(mir_type_from_dto).collect();
        mir.globals = manifest
            .mir_globals
            .into_iter()
            .map(|g| MirGlobal {
                name: g.name,
                ty: g.ty,
                mutable: g.mutable,
            })
            .collect();

        let meta = manifest.widget_meta;
        let mut host_replies = BTreeMap::new();
        for hr in meta.host_replies {
            let static_key = host_binding_static_key(&hr.key)?;
            host_replies.insert(
                static_key,
                HostEntry {
                    message: hr.message,
                    entry: hr.entry,
                    cell: hr.cell,
                },
            );
        }
        let host_inputs: Vec<u32> = host_replies.values().map(|r| r.cell).collect();
        let (lazy_entries, lazy_backend) = if let Some(lm) = manifest.lazy_manifest {
            let bundle_bytes = get_by_artifact_id(
                &cache.store,
                &lm.source_bundle_artifact_id,
                &EnvelopeIdentity::abc_bound(
                    "age.package/lazy-source",
                    "source-bundle",
                    &lm.source_bundle_fp,
                ),
            )
            .map_err(|e| format!("read cached lazy source bundle: {e}"))?;
            if blake3::hash(&bundle_bytes).to_hex().as_str() != lm.source_bundle_fp {
                return Err("cached lazy source bundle fingerprint mismatch".into());
            }
            let bundle: SourceBundleDto = serde_json::from_slice(&bundle_bytes)
                .map_err(|e| format!("decode cached lazy source bundle: {e}"))?;
            let inputs: Vec<PackageModuleInput> = bundle
                .inputs
                .into_iter()
                .map(|m| {
                    let provider = m
                        .provider
                        .map(|(k, s)| -> Result<PackageImplLayer, String> {
                            let kind = match k.as_str() {
                                "at" => ProviderKind::At,
                                "c" => ProviderKind::C,
                                "rs" => ProviderKind::Rs,
                                "py" => ProviderKind::Py,
                                other => {
                                    return Err(format!("unknown provider kind `{other}`"))
                                }
                            };
                            Ok(PackageImplLayer { kind, source: s })
                        })
                        .transpose()?;
                    Ok(PackageModuleInput {
                        package: m.package,
                        version: m.version,
                        id: m.id,
                        source: m.source,
                        provider,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let alias = if bundle.alias_accept {
                LegacyWidgetAlias::Accept
            } else {
                LegacyWidgetAlias::Reject
            };
            let config = WidgetLazyConfig {
                inputs,
                entry: bundle.entry,
                alias,
                capabilities: bundle.capabilities,
                package_key: package_key.to_owned(),
                cache_dir: Some(cache.root.clone()),
            };
            let mut component_queues = BTreeMap::new();
            for (m, n, o, f, nav) in lm.hints.component_queues {
                component_queues.insert((m, n), (o, f, nav));
            }
            let mut view_data_overrides = BTreeMap::new();
            for (m, n, mutated, used) in lm.hints.view_data_overrides {
                view_data_overrides.insert(
                    (m, n),
                    (mutated.into_iter().collect(), used.into_iter().collect()),
                );
            }
            let mut model_data_hints = BTreeMap::new();
            for dto in lm.hints.model_data_hints {
                model_data_hints.insert(
                    (dto.module_key, dto.component),
                    ModelDataLazyHint {
                        assigned_fields: dto.assigned_fields.into_iter().collect(),
                        handler_iterated_fields: dto.handler_iterated_fields.into_iter().collect(),
                        view_iterated_fields: dto.view_iterated_fields.into_iter().collect(),
                    },
                );
            }
            let mut frozen_built_lists = BTreeMap::new();
            for (m, n, fields) in lm.hints.frozen_built_lists {
                let mut map = BTreeMap::new();
                for (f, h) in fields {
                    let hint = match h {
                        FrozenListElementHintDto::Scalar(w) => FrozenListElementHint::Scalar(w),
                        FrozenListElementHintDto::Record(r) => FrozenListElementHint::Record(r),
                        FrozenListElementHintDto::Dynamic => FrozenListElementHint::Dynamic,
                    };
                    map.insert(f, hint);
                }
                frozen_built_lists.insert((m, n), map);
            }
            let hints = PackageLazyHints {
                uses_text_split: lm.hints.uses_text_split,
                uses_checked_text_methods: lm.hints.uses_checked_text_methods,
                needs_linked_text_predicates: lm.hints.needs_linked_text_predicates,
                uses_substr: lm.hints.uses_substr,
                uses_http: lm.hints.uses_http,
                force_auto_profile: lm.hints.force_auto_profile,
                component_queues,
                view_data_overrides,
                model_data_hints,
                frozen_built_lists,
            };
            let mut specs = BTreeMap::new();
            let mut entries = Vec::with_capacity(lm.specs.len());
            for s in lm.specs {
                entries.push(s.entry_name.clone());
                specs.insert(s.entry_name.clone(), s);
            }
            let metrics = Arc::new(WidgetLazyMetrics::new(lm.eager_handlers, specs.len()));
            let backend = Arc::new(WidgetLazyBackend {
                config,
                hints,
                startup_owner: mir.owner.clone(),
                startup_capabilities: mir.capabilities.clone(),
                startup_types: mir.types.clone(),
                startup_globals: mir.globals.clone(),
                specs,
                compiled_cache: Mutex::new(BTreeMap::new()),
                appended_globals: Mutex::new(Vec::new()),
                metrics,
            });
            let _ = ProgramSnapshot::link_lazy(
                codes.clone(),
                &meta.init,
                0,
                vec![SpanSegments::default(); codes.len()],
                &mir.globals,
                Some(&mir),
                &manifest.init_names,
                &host_inputs,
                &entries,
                Arc::new(WidgetSessionLazyHook(Arc::clone(&backend))),
            )?;
            (entries, Some(backend))
        } else {
            // Verify full link-time compatibility against restored unit types, globals,
            // host_inputs, and init_names before trusting the restored WidgetProgram.
            let _ = ProgramSnapshot::link_with_host_inputs(
                codes.clone(),
                &meta.init,
                0,
                vec![SpanSegments::default(); codes.len()],
                &mir,
                &manifest.init_names,
                &host_inputs,
            )?;
            (Vec::new(), None)
        };

        let extra_meta = match manifest.extra_meta_b64 {
            Some(b64) => Some(
                BASE64_STANDARD
                    .decode(b64.as_bytes())
                    .map_err(|error| format!("decode widget cache extra_meta: {error}"))?,
            ),
            None => None,
        };

        let restored_count = codes.len();
        let program = Arc::new(Self {
            mir,
            codes,
            init_names: manifest.init_names,
            init: meta.init,
            view: meta.view,
            timers: meta.timers,
            handlers: meta.handlers,
            context_handler: meta.context_handler,
            host_replies,
            child_views: meta.child_views.into_iter().collect(),
            children: meta.children.map(children_from_dto).transpose()?,
            input_setters: meta.input_setters.into_iter().collect(),
            payload_ctors: meta.payload_ctors,
            uses_http: meta.uses_http,
            fields: meta.fields,
            model_cell: meta.model_cell,
            outbound: meta.outbound,
            focus_field: meta.focus_field,
            navigation_field: meta.navigation_field,
            store: meta
                .store
                .into_iter()
                .map(|s| ImportedStore {
                    module: s.module,
                    name: s.name,
                    fields: s.fields,
                })
                .collect(),
            lazy_entries,
            lazy_backend,
        });

        let restore_verify_ms = verify_start.elapsed().as_millis() as u64;
        let stats = WidgetCacheStats {
            manifest_hit: true,
            units_total: restored_count,
            units_written: 0,
            units_reused: 0,
            units_restored: restored_count,
            encode_ms: 0,
            store_ms: 0,
            restore_verify_ms,
        };
        Ok(Some((program, extra_meta, stats)))
    }

    /// Restore from cache or return `None` cleanly on corrupt/stale cache entries so
    /// the caller can recompile cold and heal the cache. Emits diagnostics when
    /// `AUTO_AV_CACHE_DIAG=1`.
    pub fn restore_from_cache_or_miss(
        cache: &WidgetCacheStore,
        package_key: &str,
    ) -> Option<(Arc<Self>, Option<Vec<u8>>, WidgetCacheStats)> {
        match Self::restore_from_cache(cache, package_key) {
            Ok(found) => found,
            Err(error) => {
                if std::env::var_os("AUTO_AV_CACHE_DIAG").is_some() {
                    eprintln!("[ace-cache] restore rejected, falling back to cold compile: {error}");
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::age_package::ExecLimits;
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);
    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let uniq = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("ace-widget-cache-test-{label}-{uniq}"));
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

    fn sample_inputs(root_extra_text: &str) -> Vec<PackageModuleInput> {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.trim().into(),
            provider: None,
        };
        vec![
            unit(
                "app",
                &format!(
                    r#"
use child: Child
use counter_store: CounterStore
widget App {{
    msg {{ Increment }}
    model {{ var title str = "{root_extra_text}" }}
    on {{
        .Increment -> {{ store.Increment() }}
    }}
    view {{
        col {{
            text f"root ${{.store.count}} ${{.title}}" {{}}
            Child {{}}
        }}
    }}
}}
"#
                ),
            ),
            unit(
                "child",
                r#"
use counter_store: CounterStore
widget Child {
    msg { Increment }
    model { var draft int = 0 }
    on {
        .Increment -> {
            .draft += 1
            store.Increment()
        }
    }
    view { text f"child ${.store.count} draft ${.draft}" {} }
}
"#,
            ),
            unit(
                "counter_store",
                r#"
store CounterStore {
    model { var count int = 0 }
    msg { Increment }
    on { .Increment -> { .count += 1 } }
}
"#,
            ),
        ]
    }

    fn key_for(inputs: &[PackageModuleInput], caps: &[String]) -> String {
        let borrowed: Vec<(&str, &str, &str, &str, Option<(&str, &str)>)> = inputs
            .iter()
            .map(|u| (u.package.as_str(), u.version.as_str(), u.id.as_str(), u.source.as_str(), None))
            .collect();
        compute_widget_package_cache_key("app::app", "Accept", caps, &borrowed)
    }

    #[test]
    fn admit_unit_mir_enforces_is_unit_and_profile_boundaries() {
        let mut non_unit = MirModule::new(OwnerScope {
            schema: "s".into(),
            module: "m".into(),
        });
        non_unit.is_unit = false;
        let err = ace_av_core::admit_unit_mir(non_unit.clone(), &non_unit.owner).unwrap_err();
        assert!(format!("{err:?}").contains("is_unit"));

        let mut bad_prof = MirModule::new(OwnerScope {
            schema: "s".into(),
            module: "m".into(),
        });
        bad_prof.is_unit = true;
        bad_prof.profile = "unknown.profile/99".into();
        let err = ace_av_core::admit_unit_mir(bad_prof.clone(), &bad_prof.owner).unwrap_err();
        assert!(format!("{err:?}").contains("unknown.profile/99"));
    }

    #[test]
    fn widget_program_roundtrips_through_managed_store_and_executes_identically() {
        let dir = TempDirGuard::new("roundtrip");
        let store = WidgetCacheStore::open(&dir.0).unwrap();
        let caps = vec![PACKAGES_CAPABILITY.into()];
        let inputs = sample_inputs("hello");
        let key = key_for(&inputs, &caps);

        let compiled = compile_age_package_widget_runtime(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
        )
        .unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let extra = b"bridge-meta-v1-payload";
        let save_stats = program.save_to_cache(&store, &key, Some(extra)).unwrap();
        assert!(!save_stats.manifest_hit);
        assert!(save_stats.units_total > 0);
        assert_eq!(save_stats.units_written, save_stats.units_total);

        let (restored, restored_meta, restore_stats) =
            WidgetProgram::restore_from_cache(&store, &key)
                .unwrap()
                .expect("warm restore must hit");
        assert!(restore_stats.manifest_hit);
        assert_eq!(restore_stats.units_restored, save_stats.units_total);
        assert_eq!(restored_meta.as_deref(), Some(extra.as_slice()));

        let limits = ExecLimits::default();
        let cold_session = program.open(1, &limits).unwrap();
        let warm_session = restored.open(1, &limits).unwrap();

        let cold_initial = cold_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let warm_initial = warm_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        assert_eq!(format!("{cold_initial:?}"), format!("{warm_initial:?}"));

        cold_session.dispatch("Increment", &[], &limits).unwrap();
        warm_session.dispatch("Increment", &[], &limits).unwrap();
        let cold_mid = cold_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let warm_mid = warm_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        assert_eq!(format!("{cold_mid:?}"), format!("{warm_mid:?}"));

        cold_session.dispatch_child(&[0, 1], "Increment", &[], &limits).unwrap();
        warm_session.dispatch_child(&[0, 1], "Increment", &[], &limits).unwrap();

        let cold_view = cold_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let warm_view = warm_session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        assert_eq!(format!("{cold_view:?}"), format!("{warm_view:?}"));
        assert!(format!("{warm_view:?}").contains("root 2 hello"));
        assert!(format!("{warm_view:?}").contains("child 2 draft 1"));
    }

    #[test]
    fn widget_cache_invalidates_on_edit_reuses_unchanged_units_and_rejects_corruption() {
        let dir = TempDirGuard::new("inval-corrupt");
        let store = WidgetCacheStore::open(&dir.0).unwrap();
        let caps = vec![PACKAGES_CAPABILITY.into()];

        let inputs_v1 = sample_inputs("v1");
        let key_v1 = key_for(&inputs_v1, &caps);
        let compiled_v1 = compile_age_package_widget_runtime(
            &inputs_v1,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
        )
        .unwrap();
        let prog_v1 = WidgetProgram::prepare(&compiled_v1, "app::app").unwrap();
        let stats_v1 = prog_v1.save_to_cache(&store, &key_v1, None).unwrap();
        assert_eq!(stats_v1.units_written, stats_v1.units_total);

        let inputs_v2 = sample_inputs("v2");
        let key_v2 = key_for(&inputs_v2, &caps);
        assert_ne!(key_v1, key_v2);
        // Clean miss on edited package key before saving v2
        assert!(WidgetProgram::restore_from_cache(&store, &key_v2).unwrap().is_none());

        let compiled_v2 = compile_age_package_widget_runtime(
            &inputs_v2,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
        )
        .unwrap();
        let prog_v2 = WidgetProgram::prepare(&compiled_v2, "app::app").unwrap();
        let stats_v2 = prog_v2.save_to_cache(&store, &key_v2, None).unwrap();
        // Unchanged child & store units are deduplicated and reused!
        assert!(
            stats_v2.units_reused > 0,
            "expected unchanged units to be reused, stats={stats_v2:?}"
        );

        // Tamper stored chunk files under blocks/ and verify fail-closed rejection.
        let blocks_dir = dir.0.join("blocks");
        let mut corrupted = 0usize;
        let mut stack = vec![blocks_dir];
        while let Some(path) = stack.pop() {
            if let Ok(entries) = std::fs::read_dir(&path) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.is_file() {
                        let mut bytes = std::fs::read(&p).unwrap();
                        if bytes.len() > 64 {
                            let idx = bytes.len() - 12;
                            bytes[idx] ^= 0xff;
                            std::fs::write(&p, bytes).unwrap();
                            corrupted += 1;
                        }
                    }
                }
            }
        }
        assert!(corrupted > 0);
        assert!(WidgetProgram::restore_from_cache(&store, &key_v2).is_err());
        assert!(WidgetProgram::restore_from_cache_or_miss(&store, &key_v2).is_none());
    }
}
