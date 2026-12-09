//! PLAN-937 CA-D1 bridge: the host composition that connects the REAL
//! existing stacks through the neutral foreign contract — no new FFI
//! database, no new process runner (937 plan §2/§5.4).
//!
//! Two real chains live here:
//!
//! * **typed peer chain** (V-01/V-03/V-04): typed declarations →
//!   foreign-contract facts → physical plan → descriptor/3 projection →
//!   PRE-CALL admission → real Cranelift machine code + real cl.exe
//!   objects, linked into PEs and EXECUTED (never statically "proven"):
//!   AutoABI-typed caller→C callee, C caller→AutoABI-typed callee, and
//!   the emitted↔emitted self-check — every PE carries its own oracle.
//! * **source export chain** (V-02): real Auto source → the checked
//!   frontdoor (`ace_core::source`) → the REAL C provider's fragments
//!   (per-function, cache-accounted) → the PUBLIC library fileset
//!   (assembled by `ace_a2x_c::abi_scalar`, no process main) →
//!   admission → compile with the full CRT closure → an independent
//!   hand-written C caller EXECUTES the exported surface.
//!
//! Increment/restore (V-05/V-06): every bridge artifact is produced
//! through the managed store under bridge-owned keys with per-key
//! producer counters — a hit never runs its producer, a body edit
//! reproduces exactly the one changed function's fragment, and
//! [`restore_bridge`] decodes persisted artifacts with bounded codecs
//! and re-verifies identity WITHOUT re-running any producer.
//!
//! Admission is pre-call (plan §5.3): a rejected binding produces a
//! NAMED rejection and the callee counter stays 0 — no call is made to
//! a known-incompatible surface.

use crate::ctool;
use crate::link::link_pe;
use crate::run::run_pe;
use crate::typed_emit::{emit_typed_callee, emit_typed_caller, frozen_typed_checks, TypedCheck};
use crate::validate::{admit_descriptor, ConsumerExpectation, Rejection};
use crate::{descriptor, layout, typed_decl};

use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::schema::{LayerCoverage, LayerSpec, Regeneration};
use ace_artifacts::store::{LoadedArtifact, ManagedStore, PutRequest, StoreError};
use ace_core::link::{run_deadlined_captured, CaptureCaps};
use ace_foreign_contract::codec::{facts_codec, plan_codec};
use ace_foreign_contract::lane::{LaneKind, PhysLane};
use ace_foreign_contract::plan::{PhysForm, PhysRet, PhysicalPlan};
use ace_foreign_contract::typed::TypedDecls;
use ace_foreign_contract::{ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts};
use ace_semantics_contract::codec::{encode_typedesc_bytes, TypeDesc};
use ace_semantics_contract::identity::{ContentVersion, DeclKind, DeclRef, PackageId};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Bridge-owned artifact layer (probe-owned like ABI-O1; nothing in the
/// 783/787 layer registry changes).
pub const LAYER_BRIDGE_V01: LayerSpec = LayerSpec {
    id: "ABI-BR1",
    name: "autoabi-bridge-artifact",
    schema_id: "autoabi.bridge-artifact/v1",
    producer: "ace-abi bridge (typed emit / a2x-c provider fragments / abi_scalar assembly)",
    consumers: &["ace-abi bridge restore", "bridge certification"],
    key_inputs: &[
        "kind",
        "facts-digest",
        "plan-digest",
        "sem-fp",
        "provider-inputs",
        "source-sha",
        "exports-digest",
        "toolchain",
    ],
    ref_kinds: &["provenance"],
    storage: "content-addressed blobs (facts/plan JSON, fragment text, library fileset)",
    residency: "hot after first build; reclaimed by GC when unrooted",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::ProbeSeam,
};

/// The frozen MSVC C11 flags of the bridge's CRT-closed legs (the A2C
/// channel's toolchain closure — full CRT via /MT, stdio-capable
/// runtime; the freestanding probe flags of `ctool` are NOT reused
/// mechanically). A drift test on the a2x-worker side pins these to
/// `crun::C_FLAGS`.
pub const BRIDGE_CRT_FLAGS: [&str; 7] = ["-nologo", "-std:c11", "-TC", "-W4", "-WX", "-O2", "-MT"];

/// Budgets of the bridge legs (inherited from the 797 frozen policy).
pub const BRIDGE_BUILD_DEADLINE: Duration = Duration::from_secs(60);
pub const BRIDGE_RUN_DEADLINE: Duration = Duration::from_secs(5);
pub const BRIDGE_TOTAL_DEADLINE: Duration = Duration::from_secs(70);
/// Stream caps per run (1 MiB, as frozen).
pub const BRIDGE_STREAM_CAP: usize = 1 << 20;

#[derive(Debug)]
pub struct BridgeError(pub String);

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "bridge: {}", self.0)
    }
}

impl std::error::Error for BridgeError {}

impl From<String> for BridgeError {
    fn from(e: String) -> Self {
        BridgeError(e)
    }
}

impl From<StoreError> for BridgeError {
    fn from(e: StoreError) -> Self {
        BridgeError(format!("store: {e:?}"))
    }
}

/// Named pre-call admission rejection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmissionRejection {
    pub stage: String,
    pub code: String,
    pub message: String,
}

impl AdmissionRejection {
    fn of(r: &Rejection) -> AdmissionRejection {
        let dbg = format!("{r:?}");
        AdmissionRejection {
            stage: "admission".into(),
            code: dbg
                .split(" {")
                .next()
                .unwrap_or("Rejection")
                .split('\n')
                .next()
                .unwrap_or("Rejection")
                .to_string(),
            message: dbg,
        }
    }
}

// ---------------------------------------------------------------------------
// Producer / IO counters (per key, observable by tests and receipts)
// ---------------------------------------------------------------------------

/// Per-key producer-call and payload-read counters. Producers bump
/// `producer_calls` on EVERY invocation (misses); hits never run the
/// producer. `store_gets` counts read operations issued by restore.
#[derive(Clone, Default, Debug)]
pub struct BridgeCounters {
    inner: Arc<BridgeCountersInner>,
}

#[derive(Default, Debug)]
struct BridgeCountersInner {
    producer_calls: Mutex<HashMap<String, u64>>,
    store_gets: Mutex<HashMap<String, u64>>,
    bytes_read: AtomicU64,
    bytes_written: AtomicU64,
}

impl BridgeCounters {
    pub fn new() -> BridgeCounters {
        BridgeCounters::default()
    }

    fn bump_producer(&self, key: &str) {
        *self
            .inner
            .producer_calls
            .lock()
            .unwrap()
            .entry(key.to_string())
            .or_insert(0) += 1;
    }

    pub fn producer_calls(&self, key: &str) -> u64 {
        self.inner
            .producer_calls
            .lock()
            .unwrap()
            .get(key)
            .copied()
            .unwrap_or(0)
    }

    /// Total producer invocations across all keys.
    pub fn total_producer_calls(&self) -> u64 {
        self.inner.producer_calls.lock().unwrap().values().sum()
    }

    fn bump_get(&self, key: &str) {
        *self
            .inner
            .store_gets
            .lock()
            .unwrap()
            .entry(key.to_string())
            .or_insert(0) += 1;
    }

    pub fn store_gets(&self, key: &str) -> u64 {
        self.inner
            .store_gets
            .lock()
            .unwrap()
            .get(key)
            .copied()
            .unwrap_or(0)
    }

    pub fn add_bytes_read(&self, n: u64) {
        self.inner.bytes_read.fetch_add(n, Ordering::Relaxed);
    }

    pub fn add_bytes_written(&self, n: u64) {
        self.inner.bytes_written.fetch_add(n, Ordering::Relaxed);
    }

    pub fn bytes_read(&self) -> u64 {
        self.inner.bytes_read.load(Ordering::Relaxed)
    }

    pub fn bytes_written(&self) -> u64 {
        self.inner.bytes_written.load(Ordering::Relaxed)
    }
}

/// Produce through the BRIDGE layer with counters: hit → payload, no
/// producer call; miss → producer (bumps its key) → persisted.
fn produce_counted<F>(
    store: &ManagedStore,
    counters: &BridgeCounters,
    key: &QueryKey,
    kind: ChunkKind,
    produce: F,
) -> Result<(Vec<u8>, bool), BridgeError>
where
    F: FnOnce() -> Result<Vec<u8>, String>,
{
    if let Some(LoadedArtifact { payload, .. }) = store.get_artifact(LAYER_BRIDGE_V01.id, key)? {
        counters.add_bytes_read(payload.len() as u64);
        return Ok((payload, true));
    }
    let canonical = key.canonical();
    counters.bump_producer(&canonical);
    let payload = produce().map_err(|e| BridgeError(format!("produce {canonical}: {e}")))?;
    // single-artifact budget (64 MiB, the frozen probe policy)
    if payload.len() > 64 * 1024 * 1024 {
        return Err(BridgeError(format!(
            "producer emitted {} bytes (>64MiB cap)",
            payload.len()
        )));
    }
    store.put_artifact(PutRequest {
        layer: LAYER_BRIDGE_V01.id,
        key: key.clone(),
        kind,
        payload: payload.clone(),
        edges: vec![],
        project: None,
    })?;
    counters.add_bytes_written(payload.len() as u64);
    Ok((payload, false))
}

/// Test/verification seam for the counted producer (same path the
/// chains use; exposed so resource-cap tests exercise the REAL gate).
#[doc(hidden)]
pub fn produce_counted_for_test<F>(
    store: &ManagedStore,
    counters: &BridgeCounters,
    key: &QueryKey,
    kind: ChunkKind,
    produce: F,
) -> Result<(Vec<u8>, bool), BridgeError>
where
    F: FnOnce() -> Result<Vec<u8>, String>,
{
    produce_counted(store, counters, key, kind, produce)
}

// ---------------------------------------------------------------------------
// Keys (the §5.4 key structure: logical / physical / adapter / object)
// ---------------------------------------------------------------------------

/// Logical key: interface facts (identity + signature + source).
pub fn facts_key(facts_digest: &str, source_identity: &str) -> QueryKey {
    QueryKey::new(
        &LAYER_BRIDGE_V01,
        vec![
            ("kind".into(), "bridge-facts".into()),
            ("facts-digest".into(), facts_digest.into()),
            ("source".into(), source_identity.into()),
        ],
    )
}

/// Physical key: the projected plan, keyed by the PLAN's OWN digest
/// (a pure function of the forms) + domain — an interface-preserving
/// body edit leaves the forms (and thus this key) untouched: the plan
/// page is a pure hit (plan §5.4 "不读body的caller metadata P=0").
pub fn plan_key(plan_digest: &str) -> QueryKey {
    QueryKey::new(
        &LAYER_BRIDGE_V01,
        vec![
            ("kind".into(), "bridge-plan".into()),
            ("plan-digest".into(), plan_digest.into()),
            ("domain".into(), ace_foreign_contract::plan::DOMAIN.into()),
            (
                "domain-version".into(),
                ace_foreign_contract::plan::DOMAIN_VERSION.into(),
            ),
            ("target".into(), ace_foreign_contract::plan::TARGET.into()),
            ("profile".into(), ace_foreign_contract::plan::PROFILE.into()),
        ],
    )
}

/// Adapter key: ONE source function's C fragment (per-function increment
/// unit). Mixes the semantic fingerprint (which CARRIES the function's
/// own body identity) + provider identity — deliberately NOT the whole
/// source hash: an interface-preserving body edit is a NEW sem_fp for
/// exactly the edited function, and every OTHER function's key (its
/// sem_fp unchanged) stays a pure hit (plan §5.4).
pub fn fragment_key(
    source_fn: &str,
    sem_fp: &str,
    provider_inputs: &[(String, String)],
) -> QueryKey {
    let _ = ""; // source identity is NOT a fragment-key input (see doc)
    let mut components = vec![
        ("kind".to_string(), "bridge-c-fragment".to_string()),
        ("fn".to_string(), source_fn.to_string()),
        ("sem-fp".to_string(), sem_fp.to_string()),
    ];
    for (k, v) in provider_inputs {
        components.push((k.clone(), v.clone()));
    }
    QueryKey::new(&LAYER_BRIDGE_V01, components)
}

/// Adapter key: the assembled LIBRARY fileset (what the adapter actually
/// reads: fragment digests + runtime digest + export specs + schema).
pub fn library_fileset_key(
    fragment_digests: &str,
    runtime_sha256: &str,
    exports_digest: &str,
) -> QueryKey {
    QueryKey::new(
        &LAYER_BRIDGE_V01,
        vec![
            ("kind".into(), "bridge-library-fileset".into()),
            ("fragments".into(), fragment_digests.into()),
            ("runtime".into(), runtime_sha256.into()),
            ("exports".into(), exports_digest.into()),
            ("schema".into(), ace_a2x_c::LIBRARY_FILESET_SCHEMA.into()),
        ],
    )
}

/// Object key: the typed Cranelift callee (identity = plan + emitter).
pub fn typed_callee_key(plan_digest: &str) -> QueryKey {
    QueryKey::new(
        &LAYER_BRIDGE_V01,
        vec![
            ("kind".into(), "bridge-typed-callee".into()),
            ("plan-digest".into(), plan_digest.into()),
            ("toolchain".into(), crate::cache::emitter_identity()),
            ("target".into(), layout::TARGET.into()),
        ],
    )
}

/// Object key: the PLAN-939 S07 WIDE typed Cranelift callee (identity =
/// plan + emitter; distinct kind from the scalar typed callee).
pub fn wide_callee_key(plan_digest: &str) -> QueryKey {
    QueryKey::new(
        &LAYER_BRIDGE_V01,
        vec![
            ("kind".into(), "bridge-wide-callee".into()),
            ("plan-digest".into(), plan_digest.into()),
            ("toolchain".into(), crate::cache::emitter_identity()),
            ("target".into(), layout::TARGET.into()),
        ],
    )
}

// ---------------------------------------------------------------------------
// Semantic identity through the REAL contract
// ---------------------------------------------------------------------------

pub const BRIDGE_PACKAGE: &str = "probe937";
pub const BRIDGE_MODULE: &str = "bridge";

fn lane_typedesc(k: LaneKind) -> TypeDesc {
    match k {
        LaneKind::I32 => TypeDesc::I32,
        LaneKind::U32 => TypeDesc::U32,
        LaneKind::I64 => TypeDesc::I64,
        LaneKind::U64 => TypeDesc::U64,
        LaneKind::F64 => TypeDesc::F64,
        LaneKind::Bool => TypeDesc::Bool,
        LaneKind::Char => TypeDesc::Char,
    }
}

/// Semantic binding hash over an interface's functions (nominal logicals
/// + content versions minted through the real contract; same digest
/// shape as the 797 semref binding).
pub fn interface_binding_hash(facts: &InterfaceFacts) -> Result<String, BridgeError> {
    let package = PackageId::new(BRIDGE_PACKAGE);
    let mut buf = Vec::new();
    for f in &facts.functions {
        let (params, ret) = match &f.form {
            FnForm::Pure { params, ret } => (params.clone(), Some(*ret)),
            FnForm::Fallible {
                ctx: _,
                params,
                outs,
            } => {
                // status form: params + out lanes are the semantic shape;
                // the i32 status is the declared result.
                let mut ps = params.clone();
                ps.extend(outs.iter().copied());
                (ps, Some(LaneKind::I32))
            }
        };
        let td = TypeDesc::Fn {
            params: params.iter().map(|k| lane_typedesc(*k)).collect(),
            ret: Box::new(ret.map(lane_typedesc).unwrap_or(TypeDesc::Unit)),
        };
        let canonical =
            encode_typedesc_bytes(&td).map_err(|e| BridgeError(format!("codec: {e}")))?;
        let decl = DeclRef::new(
            &package,
            BRIDGE_MODULE,
            DeclKind::Fn,
            &f.symbol,
            ContentVersion::of_canonical(&canonical),
        );
        decl.verify()
            .map_err(|e| BridgeError(format!("decl verify: {e:?}")))?;
        buf.extend_from_slice(decl.logical.as_str().as_bytes());
        buf.extend_from_slice(decl.content.as_str().as_bytes());
    }
    Ok(crate::semref::blake3_hex(&buf))
}

// ---------------------------------------------------------------------------
// Descriptor/3 projection + independent expectations
// ---------------------------------------------------------------------------

fn param_kind_of(lane: PhysLane) -> Result<descriptor::ParamKind, BridgeError> {
    Ok(match lane {
        PhysLane::I32 => descriptor::ParamKind::I32,
        PhysLane::U32 => descriptor::ParamKind::U32,
        PhysLane::I64 => descriptor::ParamKind::I64,
        PhysLane::U64 => descriptor::ParamKind::U64,
        PhysLane::F32 => {
            return Err(BridgeError(
                "descriptor ParamKind does not represent f32 wide scalars".into(),
            ));
        }
        PhysLane::F64 => descriptor::ParamKind::F64,
        PhysLane::BoolU8 => descriptor::ParamKind::Bool,
        PhysLane::CharU32 => descriptor::ParamKind::Char,
    })
}

fn ret_kind_of(r: PhysRet) -> Result<descriptor::RetKind, BridgeError> {
    Ok(match r {
        PhysRet::RaxI32 => descriptor::RetKind::I32,
        PhysRet::RaxU32 => descriptor::RetKind::U32,
        PhysRet::RaxI64 => descriptor::RetKind::I64,
        PhysRet::RaxU64 => descriptor::RetKind::U64,
        PhysRet::Xmm0F32 => {
            return Err(BridgeError(
                "descriptor RetKind does not represent f32 wide scalars".into(),
            ));
        }
        PhysRet::Xmm0F64 => descriptor::RetKind::F64,
        PhysRet::RaxBoolU8 => descriptor::RetKind::Bool,
        PhysRet::RaxCharU32 => descriptor::RetKind::Char,
        PhysRet::Void => descriptor::RetKind::Unit,
    })
}

/// Project the neutral plan into a descriptor/3 module (SAME wire
/// language the 797 consumers speak; descriptor semantics own the ctx
/// lane and out slots, so the physical param list's ctx/out pointer
/// lanes map to the FORM fields, not to params).
///
/// PLAN-939 S07: RESOURCE entries project their `ParamKind`s from the
/// resource sig (the descriptor language carries the lane semantics —
/// `buf:i64` spells the ELEMENT-count view, `rec:`/`callback:` the
/// view/fnptr lanes) and their record table from the sig's field
/// closures. Scalar entries keep the lane projection (byte-identical
/// for the 937 chain).
pub fn descriptor_from_plan(
    facts: &InterfaceFacts,
    plan: &PhysicalPlan,
) -> Result<descriptor::ModuleDescriptor, BridgeError> {
    use crate::layout::{FieldDefOwned, FieldTyOwned, RecordDefOwned, SemScalar};
    use ace_foreign_contract::resource::{FieldKind, ResKind, ResOut, ResourceForm, ViewRole};

    let semref_hash = interface_binding_hash(facts)?;
    let sem_scalar = |k: FieldKind| match k {
        FieldKind::I32 => SemScalar::I32,
        FieldKind::Bool => SemScalar::Bool,
        FieldKind::Char => SemScalar::Char,
        FieldKind::U32 => SemScalar::U32,
        FieldKind::I64 => SemScalar::I64,
        FieldKind::U64 => SemScalar::U64,
        FieldKind::F64 => SemScalar::F64,
    };
    let res_param_kind = |p: &ResKind| -> Result<descriptor::ParamKind, BridgeError> {
        Ok(match p {
            ResKind::I32 => descriptor::ParamKind::I32,
            ResKind::U32 => descriptor::ParamKind::U32,
            ResKind::I64 => descriptor::ParamKind::I64,
            ResKind::U64 => descriptor::ParamKind::U64,
            ResKind::F64 => descriptor::ParamKind::F64,
            ResKind::Char => descriptor::ParamKind::Char,
            ResKind::F32 => {
                return Err(BridgeError(
                    "descriptor ParamKind does not represent f32 wide scalars".into(),
                ));
            }
            ResKind::Bool => descriptor::ParamKind::Bool,
            ResKind::ViewText => descriptor::ParamKind::BufViewUtf8,
            ResKind::ViewBytes
            | ResKind::RecVal(_)
            | ResKind::RecPtr { .. }
            | ResKind::CEnum(_)
            | ResKind::TypedHandle { .. }
            | ResKind::GeneralCallback(_)
            | ResKind::TypedSlice { .. }
            | ResKind::RawPtr { .. } => {
                return Err(BridgeError(
                    "descriptor ParamKind does not represent binary byte slices or repr(C)/typed-handle values".into(),
                ));
            }
            ResKind::OutBytes => descriptor::ParamKind::BufViewBytes,
            ResKind::BufViewI64 => descriptor::ParamKind::BufViewI64,
            ResKind::Rec { rec, role, .. } => descriptor::ParamKind::RecView {
                rec: rec.clone(),
                view: match role {
                    ViewRole::Const => descriptor::ViewRole::Const,
                    ViewRole::Mut => descriptor::ViewRole::Mut,
                    ViewRole::Out => descriptor::ViewRole::Out,
                },
            },
            ResKind::Handle { provider } => descriptor::ParamKind::Handle {
                provider: provider.clone(),
            },
            ResKind::Callback { ctx } => descriptor::ParamKind::CallbackFn {
                ctx: if *ctx {
                    Some(Box::new(descriptor::ParamKind::I64))
                } else {
                    None
                },
                item: Box::new(descriptor::ParamKind::I64),
                ret: Box::new(descriptor::ParamKind::I64),
            },
        })
    };
    let res_out_param_kind = |r: &ResOut| -> Result<descriptor::ParamKind, BridgeError> {
        Ok(match r {
            ResOut::I32 => descriptor::ParamKind::I32,
            ResOut::U32 => descriptor::ParamKind::U32,
            ResOut::Bool => descriptor::ParamKind::Bool,
            ResOut::I64 => descriptor::ParamKind::I64,
            ResOut::U64 => descriptor::ParamKind::U64,
            ResOut::F64 => descriptor::ParamKind::F64,
            ResOut::Char => descriptor::ParamKind::Char,
            ResOut::F32
            | ResOut::Void
            | ResOut::OwnedStr
            | ResOut::OwnedBytes
            | ResOut::RecVal(_)
            | ResOut::CEnum(_)
            | ResOut::TypedHandle(_) => {
                return Err(BridgeError(
                    "descriptor ParamKind does not represent f32, void, owned buffer, or repr(C)/typed-handle out param"
                        .into(),
                ));
            }
            ResOut::Handle { provider } => descriptor::ParamKind::Handle {
                provider: provider.clone(),
            },
        })
    };
    let res_ret_kind = |r: &ResOut| -> Result<descriptor::RetKind, BridgeError> {
        Ok(match r {
            ResOut::I32 => descriptor::RetKind::I32,
            ResOut::U32 => descriptor::RetKind::U32,
            ResOut::Bool => descriptor::RetKind::Bool,
            ResOut::I64 => descriptor::RetKind::I64,
            ResOut::U64 => descriptor::RetKind::U64,
            ResOut::F64 => descriptor::RetKind::F64,
            ResOut::Char => descriptor::RetKind::Char,
            ResOut::Void => descriptor::RetKind::Unit,
            ResOut::F32
            | ResOut::OwnedStr
            | ResOut::OwnedBytes
            | ResOut::RecVal(_)
            | ResOut::CEnum(_)
            | ResOut::TypedHandle(_) => {
                return Err(BridgeError(
                    "descriptor RetKind does not represent f32, owned buffer, or repr(C)/typed-handle returns".into(),
                ));
            }
            ResOut::Handle { provider } => descriptor::RetKind::Handle {
                provider: provider.clone(),
            },
        })
    };

    let mut records: Vec<RecordDefOwned> = Vec::new();
    let mut semantic_refs: Vec<descriptor::SemanticRef> = Vec::new();
    let mut symbols = Vec::with_capacity(plan.functions.len());
    for pf in &plan.functions {
        let fact = facts
            .function(&pf.symbol)
            .ok_or_else(|| BridgeError(format!("plan symbol {} missing from facts", pf.symbol)))?;
        let form = if let Some(res) = &fact.resource {
            // record table from the sig's closures (first occurrence
            // wins; the contract validator already rejects divergent
            // closures under one name)
            for p in &res.params {
                if let ResKind::Rec { rec, fields, .. } = p {
                    if !records.iter().any(|r| &r.name == rec) {
                        records.push(RecordDefOwned {
                            name: rec.clone(),
                            fields: fields
                                .iter()
                                .map(|(n, k)| FieldDefOwned {
                                    name: n.clone(),
                                    ty: FieldTyOwned::Scalar(sem_scalar(*k)),
                                })
                                .collect(),
                        });
                    }
                }
            }
            match &res.form {
                ResourceForm::Pure { ret } => descriptor::SymbolForm::Pure {
                    params: res
                        .params
                        .iter()
                        .map(res_param_kind)
                        .collect::<Result<Vec<_>, _>>()?,
                    ret: res_ret_kind(ret)?,
                },
                ResourceForm::Fallible { ctx, out } => descriptor::SymbolForm::Fallible {
                    ctx: *ctx,
                    params: res
                        .params
                        .iter()
                        .map(res_param_kind)
                        .collect::<Result<Vec<_>, _>>()?,
                    outs: out
                        .iter()
                        .map(res_out_param_kind)
                        .collect::<Result<Vec<_>, _>>()?,
                },
            }
        } else {
            match &pf.form {
                PhysForm::Pure { params, ret } => descriptor::SymbolForm::Pure {
                    params: params
                        .iter()
                        .map(|p| param_kind_of(p.lane))
                        .collect::<Result<Vec<_>, _>>()?,
                    ret: ret_kind_of(*ret)?,
                },
                PhysForm::Fallible { ctx, params, outs } => descriptor::SymbolForm::Fallible {
                    ctx: *ctx,
                    // declared params only: the ctx lane and the trailing
                    // out-pointer lanes are FORM fields in descriptor/3.
                    params: params
                        .iter()
                        .filter(|p| {
                            p.name != "ctx"
                                && !(p.name.starts_with("out") && p.name.ends_with("_ptr"))
                        })
                        .map(|p| param_kind_of(p.lane))
                        .collect::<Result<Vec<_>, _>>()?,
                    outs: outs
                        .iter()
                        .map(|l| param_kind_of(*l))
                        .collect::<Result<Vec<_>, _>>()?,
                },
            }
        };
        symbols.push(descriptor::SymbolEntry {
            name: pf.symbol.clone(),
            form,
        });
    }
    // The frozen S07 record closure carries its semantic ref (the 797
    // contract mints it; a same-width re-spelling dies at admission).
    if records.iter().any(|r| r.name == "RecMix") {
        if let Ok(r) = crate::semref::rec_mix_ref() {
            semantic_refs.push(descriptor::SemanticRef {
                logical: r.logical.as_str().to_string(),
                content_version: r.content.as_str().to_string(),
            });
        }
    }
    Ok(descriptor::ModuleDescriptor {
        format: descriptor::DESCRIPTOR_FORMAT.into(),
        abi_domain: descriptor::ABI_DOMAIN.into(),
        abi_version: descriptor::ABI_VERSION.into(),
        target: plan.target.clone(),
        profile: plan.profile.clone(),
        packing: plan.packing.clone(),
        interface_revision: 1,
        semref_hash,
        semantic_refs,
        records,
        symbols,
        runtime: descriptor::RuntimeReqs { services: vec![] },
    })
}

/// The hand-frozen consumer expectation of the TYPED interface — spelled
/// from the independent cside header (`cside/bridge_typed.h`), never
/// from the produced descriptor.
pub fn typed_expectation(semref_hash: String) -> ConsumerExpectation {
    ConsumerExpectation {
        abi_domain: descriptor::ABI_DOMAIN.into(),
        abi_version: descriptor::ABI_VERSION.into(),
        target: layout::TARGET.into(),
        profile: layout::ABI_PROFILE.into(),
        packing: descriptor::PACKING.into(),
        required_symbols: vec![
            (
                "t937_mix".into(),
                "pure(i32,u32,i64,u64,f64,bool,char,i64)->i64".into(),
            ),
            (
                "t937_div".into(),
                "fallible(ctx:nullable,i64,i64)->status,out i64".into(),
            ),
        ],
        required_records: vec![],
        offered_services: vec![],
        semref_hash,
        semantic_refs: vec![],
    }
}

/// The hand-frozen consumer expectation of the PLAN-939 S07 WIDE typed
/// interface — spelled from the independent cside header
/// (`cside/bridge_typed.h`), never from the produced descriptor. The
/// RecMix record binding carries BOTH the consumer's own field closure
/// and the semantic ref (a same-width re-spelling dies at admission).
pub fn wide_expectation(semref_hash: String) -> ConsumerExpectation {
    use crate::layout::{FieldDefOwned, FieldTyOwned, RecordDefOwned, SemScalar};
    let rec_mix = RecordDefOwned {
        name: "RecMix".into(),
        fields: vec![
            FieldDefOwned {
                name: "flag".into(),
                ty: FieldTyOwned::Scalar(SemScalar::Bool),
            },
            FieldDefOwned {
                name: "count".into(),
                ty: FieldTyOwned::Scalar(SemScalar::I32),
            },
            FieldDefOwned {
                name: "tag".into(),
                ty: FieldTyOwned::Scalar(SemScalar::Char),
            },
            FieldDefOwned {
                name: "big".into(),
                ty: FieldTyOwned::Scalar(SemScalar::I64),
            },
        ],
    };
    let rec_ref = crate::semref::rec_mix_ref().expect("record ref mints");
    ConsumerExpectation {
        abi_domain: descriptor::ABI_DOMAIN.into(),
        abi_version: descriptor::ABI_VERSION.into(),
        target: layout::TARGET.into(),
        profile: layout::ABI_PROFILE.into(),
        packing: descriptor::PACKING.into(),
        required_symbols: vec![
            ("t939_wide_sum".into(), "pure(buf:i64)->i64".into()),
            ("t939_crec_sum".into(), "pure(rec:RecMix:const)->i64".into()),
            (
                "t939_wide_fold".into(),
                "pure(callback(ctx:i64,i64)->i64,i64,buf:i64)->i64".into(),
            ),
        ],
        required_records: vec![rec_mix],
        offered_services: vec![],
        semref_hash,
        semantic_refs: vec![descriptor::SemanticRef {
            logical: rec_ref.logical.as_str().to_string(),
            content_version: rec_ref.content.as_str().to_string(),
        }],
    }
}

/// The hand-frozen consumer expectation of the SOURCE export interface
/// (`cside/bridge_source.h` spelling: the fallible public form with the
/// value + reason out lanes).
pub fn source_expectation(
    exports: &[ace_a2x_c::abi_scalar::ExportSpec],
    semref_hash: String,
) -> ConsumerExpectation {
    use ace_a2x_c::abi_scalar::ExportLane;
    let mut required = Vec::new();
    for s in exports {
        let params = s
            .params
            .iter()
            .map(|p| p.spell())
            .collect::<Vec<_>>()
            .join(",");
        // PLAN-939 T-11: a resource-lane export's logical contract is its
        // ResourceSig form (the descriptor's resource arm) — the view
        // lanes with ONE status out. The wrapper's C-mechanical ctx and
        // reason lanes are transport, exactly like the 937 scalar form's
        // (which the scalar arm spells in full because the scalar
        // physical plan models them).
        let sig = if s
            .params
            .iter()
            .all(|p| matches!(p, ExportLane::I32 | ExportLane::Bool))
        {
            format!(
                "fallible(ctx:nullable,{params})->status,out {},i32",
                s.ret.spell()
            )
        } else {
            format!("fallible({params})->status,out {}", s.ret.spell())
        };
        required.push((s.public_symbol.clone(), sig));
    }
    ConsumerExpectation {
        abi_domain: descriptor::ABI_DOMAIN.into(),
        abi_version: descriptor::ABI_VERSION.into(),
        target: layout::TARGET.into(),
        profile: layout::ABI_PROFILE.into(),
        packing: descriptor::PACKING.into(),
        required_symbols: required,
        required_records: vec![],
        offered_services: vec![],
        semref_hash,
        semantic_refs: vec![],
    }
}

// ---------------------------------------------------------------------------
// Scratch + compile helpers
// ---------------------------------------------------------------------------

/// Namespaced scratch dir (caller-supplied root + pid + step —
/// concurrent bridge runs never collide).
pub fn bridge_scratch(root: &Path, step: &str) -> PathBuf {
    root.join(format!("bridge-937-{}-{step}", std::process::id()))
}

fn write_all(dir: &Path, files: &[(&str, &str)]) -> Result<(), BridgeError> {
    std::fs::create_dir_all(dir).map_err(|e| BridgeError(format!("mkdir: {e}")))?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)
            .map_err(|e| BridgeError(format!("write {name}: {e}")))?;
    }
    Ok(())
}

/// Compile+link the CRT-closed bridge C leg under the contained
/// executor (cl via the frozen locator; vcvars64 environment derived
/// exactly like the A2C channel; `/MT` static CRT closure — see
/// `BRIDGE_CRT_FLAGS`).
pub fn compile_bridge_crt(dir: &Path, sources: &[&str], exe: &Path) -> Result<(), BridgeError> {
    compile_bridge_crt_with_objects(dir, sources, &[], exe)
}

/// Keep independent native/provider objects on the LINK side of `/TC`.
/// Treating them as compiler inputs would interpret COFF bytes as C source.
pub fn compile_bridge_crt_with_objects(
    dir: &Path,
    sources: &[&str],
    objects: &[PathBuf],
    exe: &Path,
) -> Result<(), BridgeError> {
    compile_bridge_crt_with_objects_admitted(dir, sources, objects, exe, None)
}

/// Same CRT compiler and closure. Source composition supplies its shared
/// account. Legacy callers retain their original vcvars build path.
pub fn compile_bridge_crt_with_objects_admitted(
    dir: &Path,
    sources: &[&str],
    objects: &[PathBuf],
    exe: &Path,
    resources: Option<&ace_source_query::resources::Resources>,
) -> Result<(), BridgeError> {
    // PLAN-938 T-11 (user ruling): the legacy bridge leg reuses the SAME
    // process-resolved SDK/MSVC closure as the source leg — one platform
    // query/cl hash per (override) key per process, then direct cl
    // invocations. An explicit A2C_VCVARS64 override keeps its original
    // per-compile batch semantics through the same Toolchain. Legacy
    // callers without a shared account charge a local default account for
    // the per-request metadata; outputs keep the frozen flags and closure.
    match resources {
        Some(resources) => {
            crate::source_crt::Toolchain::resolve(resources)?.compile(dir, sources, objects, exe)
        }
        None => {
            let local = ace_source_query::resources::Resources::default();
            crate::source_crt::Toolchain::resolve(&local)?.compile(dir, sources, objects, exe)
        }
    }
}
pub fn cside_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("cside")
}

/// Compile one cside C source through the applicability-cached cl path
/// (freestanding probe closure — exactly the 797 leg-b/c discipline).
fn produce_c_object_cached(
    store: &ManagedStore,
    counters: &BridgeCounters,
    src: &Path,
    obj_out: &Path,
) -> Result<(), BridgeError> {
    let key_tag = format!(
        "cl:{}",
        src.file_name().unwrap_or_default().to_string_lossy()
    );
    let include = cside_dir();
    let obj_path = obj_out.to_path_buf();
    let (bytes, _hit) = crate::cache::produce_c_object(store, src, &include, &[], || {
        counters.bump_producer(&key_tag);
        let deps = ctool::compile_c_with_deps(src, &include, &obj_path)
            .map_err(|e| format!("cl: {e:?}"))?;
        let bytes = std::fs::read(&obj_path).map_err(|e| format!("read obj: {e}"))?;
        Ok((bytes, deps))
    })
    .map_err(|e| BridgeError(format!("c object: {e:?}")))?;
    // ALWAYS materialize the object bytes at obj_out — a store HIT does
    // not write the file, but the link step needs it on disk.
    std::fs::write(obj_out, bytes).map_err(|e| BridgeError(e.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Typed peer chain (V-01 / V-03 / V-04)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypedLeg {
    /// Emitted caller + emitted callee (baseline self-check).
    SelfCheck,
    /// Emitted caller + C callee (native -> C typed).
    NativeToC,
    /// C caller + emitted callee (C -> native typed).
    CToNative,
}

#[derive(Debug)]
pub struct TypedChainOutcome {
    pub facts_digest: String,
    pub plan_digest: String,
    pub descriptor_fingerprint: String,
    /// (leg name, PE exit code) — 0 expected on every leg.
    pub legs: Vec<(String, i32)>,
}

/// Run the typed chain: facts → plan → descriptor → PRE-CALL admission →
/// produce objects → link+run every leg. Every PE exits with its FAILED
/// check count (0 expected).
pub fn run_typed_chain(
    store: &ManagedStore,
    counters: &BridgeCounters,
    scratch_root: &Path,
    legs: &[TypedLeg],
    total_budget: Duration,
) -> Result<TypedChainOutcome, BridgeError> {
    let started = Instant::now();
    let budget_left = || {
        total_budget
            .checked_sub(started.elapsed())
            .ok_or_else(|| BridgeError("total budget exhausted".into()))
    };

    // 1) facts + plan (deterministic functions of the frozen decls).
    let decls: TypedDecls = typed_decl::typed_decls();
    let facts = decls
        .validate()
        .map_err(|e| BridgeError(format!("typed decls: {e}")))?;
    let plan =
        PhysicalPlan::project(&facts).map_err(|e| BridgeError(format!("plan projection: {e}")))?;
    let facts_digest = facts.digest().map_err(BridgeError)?;
    let plan_digest = plan.digest().map_err(BridgeError)?;

    // 2) persist the facts/plan pages (identity root of the restore
    //    path) BEFORE any object production.
    let source_identity = match &facts.source {
        FactsSource::Typed { id } => format!("typed/{id}"),
        FactsSource::CheckedSource { source_sha256, .. } => source_sha256.clone(),
    };
    let (facts_page, _) = produce_counted(
        store,
        counters,
        &facts_key(&facts_digest, &source_identity),
        ChunkKind::LayoutData,
        || facts_codec::encode(&facts).map_err(|e| e.to_string()),
    )?;
    let facts_bytes = facts_page;
    facts_codec::decode(&facts_bytes).map_err(|e| BridgeError(e.to_string()))?; // self-check
    let plan_digest_value = plan.digest().map_err(BridgeError)?;
    let (_, _) = produce_counted(
        store,
        counters,
        &plan_key(&plan_digest_value),
        ChunkKind::LayoutData,
        || plan_codec::encode(&plan).map_err(|e| e.to_string()),
    )?;

    // 3) descriptor projection + PRE-CALL admission (independent
    //    expectation; a rejection happens BEFORE any callee production).
    let semref = interface_binding_hash(&facts)?;
    let descriptor = descriptor_from_plan(&facts, &plan)?;
    let fingerprint = descriptor
        .fingerprint()
        .map_err(|e| BridgeError(e.to_string()))?;
    let expect = typed_expectation(semref);
    if let Err(rej) = admit_descriptor(&descriptor, &expect) {
        return Err(BridgeError(format!(
            "pre-call admission rejected: {:?}",
            AdmissionRejection::of(&rej)
        )));
    }

    // 3) typed callee object (Cranelift) — cached under the plan key.
    let callee_key = typed_callee_key(&plan_digest);
    let (callee_obj, _) = produce_counted(store, counters, &callee_key, ChunkKind::Object, || {
        emit_typed_callee().map_err(|e| e)
    })?;

    let mut out_legs = Vec::new();
    let scratch = bridge_scratch(scratch_root, "typed");
    let _ = std::fs::remove_dir_all(&scratch);
    for leg in legs {
        budget_left()?;
        match leg {
            TypedLeg::SelfCheck => {
                let dir = scratch.join("self");
                write_all(&dir, &[])?;
                std::fs::write(
                    dir.join("caller.obj"),
                    emit_typed_caller(&frozen_typed_checks())?,
                )
                .map_err(|e| BridgeError(e.to_string()))?;
                std::fs::write(dir.join("callee.obj"), &callee_obj)
                    .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(
                    &dir,
                    &[dir.join("caller.obj"), dir.join("callee.obj")],
                    "t937_entry",
                )
                .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("self-check".into(), run.code));
            }
            TypedLeg::NativeToC => {
                let dir = scratch.join("n2c");
                write_all(&dir, &[])?;
                let c_obj = dir.join("bridge_typed_callee.obj");
                produce_c_object_cached(
                    store,
                    counters,
                    &cside_dir().join("bridge_typed_callee.c"),
                    &c_obj,
                )?;
                std::fs::write(
                    dir.join("caller.obj"),
                    emit_typed_caller(&frozen_typed_checks())?,
                )
                .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(&dir, &[dir.join("caller.obj"), c_obj], "t937_entry")
                    .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("native-to-c".into(), run.code));
            }
            TypedLeg::CToNative => {
                let dir = scratch.join("c2n");
                write_all(&dir, &[])?;
                let c_obj = dir.join("bridge_typed_caller.obj");
                produce_c_object_cached(
                    store,
                    counters,
                    &cside_dir().join("bridge_typed_caller.c"),
                    &c_obj,
                )?;
                std::fs::write(dir.join("callee.obj"), &callee_obj)
                    .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(&dir, &[c_obj, dir.join("callee.obj")], "t937_c_entry")
                    .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("c-to-native".into(), run.code));
            }
        }
    }
    Ok(TypedChainOutcome {
        facts_digest,
        plan_digest,
        descriptor_fingerprint: fingerprint,
        legs: out_legs,
    })
}

/// Run the typed chain with a caller check-set mutation (the negative
/// control hook: an intentionally wrong expected value must FAIL the PE).
pub fn run_typed_caller_with_checks(
    store: &ManagedStore,
    counters: &BridgeCounters,
    scratch_root: &Path,
    checks: &[TypedCheck],
    entry_callee: bool,
) -> Result<i32, BridgeError> {
    let dir = bridge_scratch(scratch_root, "typed-mut");
    let _ = std::fs::remove_dir_all(&dir);
    write_all(&dir, &[])?;
    std::fs::write(dir.join("caller.obj"), emit_typed_caller(checks)?)
        .map_err(|e| BridgeError(e.to_string()))?;
    // callee from the store (same identity as the chain)
    let decls: TypedDecls = typed_decl::typed_decls();
    let facts = decls.validate().map_err(|e| BridgeError(e))?;
    let plan = PhysicalPlan::project(&facts).map_err(|e| BridgeError(e))?;
    let plan_digest = plan.digest().map_err(BridgeError)?;
    let (callee_obj, _) = produce_counted(
        store,
        counters,
        &typed_callee_key(&plan_digest),
        ChunkKind::Object,
        emit_typed_callee,
    )?;
    std::fs::write(dir.join("callee.obj"), &callee_obj).map_err(|e| BridgeError(e.to_string()))?;
    let exe = link_pe(
        &dir,
        &[dir.join("caller.obj"), dir.join("callee.obj")],
        "t937_entry",
    )
    .map_err(|e| BridgeError(format!("{e:?}")))?;
    let _ = entry_callee;
    let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
    Ok(run.code)
}

// ---------------------------------------------------------------------------
// PLAN-939 S07: the WIDE typed peer chain (element-count view / wide
// record closure / original wide callback across native/C peers).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WideLeg {
    /// Emitted wide caller + emitted wide callee (baseline self-check).
    SelfCheck,
    /// Emitted wide caller + hand-written C callee (native -> C).
    NativeToC,
    /// Hand-written C caller + emitted wide callee (C -> native; the C
    /// caller's callback travels the fnptr lane into native).
    CToNative,
}

/// Run the wide chain: facts → plan → descriptor → PRE-CALL admission →
/// produce objects → link+run every leg. Every PE exits with its FAILED
/// check count (0 expected).
pub fn run_wide_chain(
    store: &ManagedStore,
    counters: &BridgeCounters,
    scratch_root: &Path,
    legs: &[WideLeg],
    total_budget: Duration,
) -> Result<TypedChainOutcome, BridgeError> {
    use crate::typed_emit::{emit_wide_callee, emit_wide_caller, frozen_wide_checks};

    let started = Instant::now();
    let budget_left = || {
        total_budget
            .checked_sub(started.elapsed())
            .ok_or_else(|| BridgeError("total budget exhausted".into()))
    };

    // 1) facts + plan (deterministic functions of the frozen wide decls).
    let decls: TypedDecls = typed_decl::wide_decls();
    let facts = decls
        .validate()
        .map_err(|e| BridgeError(format!("wide decls: {e}")))?;
    let plan =
        PhysicalPlan::project(&facts).map_err(|e| BridgeError(format!("plan projection: {e}")))?;
    let facts_digest = facts.digest().map_err(BridgeError)?;
    let plan_digest = plan.digest().map_err(BridgeError)?;

    // 2) persist the facts/plan pages (restore identity root).
    let source_identity = match &facts.source {
        FactsSource::Typed { id } => format!("typed/{id}"),
        FactsSource::CheckedSource { source_sha256, .. } => source_sha256.clone(),
    };
    let (facts_page, _) = produce_counted(
        store,
        counters,
        &facts_key(&facts_digest, &source_identity),
        ChunkKind::LayoutData,
        || facts_codec::encode(&facts).map_err(|e| e.to_string()),
    )?;
    facts_codec::decode(&facts_page).map_err(|e| BridgeError(e.to_string()))?; // self-check
    let (_, _) = produce_counted(
        store,
        counters,
        &plan_key(&plan_digest),
        ChunkKind::LayoutData,
        || plan_codec::encode(&plan).map_err(|e| e.to_string()),
    )?;

    // 3) descriptor projection + PRE-CALL admission against the
    //    hand-frozen wide expectation (independent header spelling +
    //    the consumer's own RecMix closure and semantic ref).
    let semref = interface_binding_hash(&facts)?;
    let descriptor = descriptor_from_plan(&facts, &plan)?;
    let fingerprint = descriptor
        .fingerprint()
        .map_err(|e| BridgeError(e.to_string()))?;
    let expect = wide_expectation(semref);
    if let Err(rej) = admit_descriptor(&descriptor, &expect) {
        return Err(BridgeError(format!(
            "pre-call admission rejected: {:?}",
            AdmissionRejection::of(&rej)
        )));
    }

    // 4) the wide callee object (Cranelift) — cached under the plan key.
    let callee_key = wide_callee_key(&plan_digest);
    let (callee_obj, _) = produce_counted(store, counters, &callee_key, ChunkKind::Object, || {
        emit_wide_callee().map_err(|e| e)
    })?;

    let mut out_legs = Vec::new();
    let scratch = bridge_scratch(scratch_root, "wide");
    let _ = std::fs::remove_dir_all(&scratch);
    for leg in legs {
        budget_left()?;
        match leg {
            WideLeg::SelfCheck => {
                let dir = scratch.join("self");
                write_all(&dir, &[])?;
                std::fs::write(
                    dir.join("caller.obj"),
                    emit_wide_caller(&frozen_wide_checks())?,
                )
                .map_err(|e| BridgeError(e.to_string()))?;
                std::fs::write(dir.join("callee.obj"), &callee_obj)
                    .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(
                    &dir,
                    &[dir.join("caller.obj"), dir.join("callee.obj")],
                    crate::typed_emit::WIDE_ENTRY_SYMBOL,
                )
                .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("wide-self-check".into(), run.code));
            }
            WideLeg::NativeToC => {
                let dir = scratch.join("n2c");
                write_all(&dir, &[])?;
                let c_obj = dir.join("bridge_wide_callee.obj");
                produce_c_object_cached(
                    store,
                    counters,
                    &cside_dir().join("bridge_wide_callee.c"),
                    &c_obj,
                )?;
                std::fs::write(
                    dir.join("caller.obj"),
                    emit_wide_caller(&frozen_wide_checks())?,
                )
                .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(
                    &dir,
                    &[dir.join("caller.obj"), c_obj],
                    crate::typed_emit::WIDE_ENTRY_SYMBOL,
                )
                .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("wide-native-to-c".into(), run.code));
            }
            WideLeg::CToNative => {
                let dir = scratch.join("c2n");
                write_all(&dir, &[])?;
                let c_obj = dir.join("bridge_wide_caller.obj");
                produce_c_object_cached(
                    store,
                    counters,
                    &cside_dir().join("bridge_wide_caller.c"),
                    &c_obj,
                )?;
                std::fs::write(dir.join("callee.obj"), &callee_obj)
                    .map_err(|e| BridgeError(e.to_string()))?;
                let exe = link_pe(
                    &dir,
                    &[c_obj, dir.join("callee.obj")],
                    crate::typed_emit::WIDE_C_ENTRY_SYMBOL,
                )
                .map_err(|e| BridgeError(format!("{e:?}")))?;
                let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
                out_legs.push(("wide-c-to-native".into(), run.code));
            }
        }
    }
    Ok(TypedChainOutcome {
        facts_digest,
        plan_digest,
        descriptor_fingerprint: fingerprint,
        legs: out_legs,
    })
}

/// Run the wide chain with a caller check-set mutation (the negative
/// control hook: an intentionally wrong expected value must FAIL the PE).
pub fn run_wide_caller_with_checks(
    store: &ManagedStore,
    counters: &BridgeCounters,
    scratch_root: &Path,
    checks: &[crate::typed_emit::WideCheck],
) -> Result<i32, BridgeError> {
    use crate::typed_emit::{emit_wide_caller, WIDE_ENTRY_SYMBOL};
    let dir = bridge_scratch(scratch_root, "wide-mut");
    let _ = std::fs::remove_dir_all(&dir);
    write_all(&dir, &[])?;
    std::fs::write(dir.join("caller.obj"), emit_wide_caller(checks)?)
        .map_err(|e| BridgeError(e.to_string()))?;
    // callee from the store (same identity as the chain)
    let decls: TypedDecls = typed_decl::wide_decls();
    let facts = decls.validate().map_err(|e| BridgeError(e))?;
    let plan = PhysicalPlan::project(&facts).map_err(|e| BridgeError(e))?;
    let plan_digest = plan.digest().map_err(BridgeError)?;
    let (callee_obj, _) = produce_counted(
        store,
        counters,
        &wide_callee_key(&plan_digest),
        ChunkKind::Object,
        crate::typed_emit::emit_wide_callee,
    )?;
    std::fs::write(dir.join("callee.obj"), &callee_obj).map_err(|e| BridgeError(e.to_string()))?;
    let exe = link_pe(
        &dir,
        &[dir.join("caller.obj"), dir.join("callee.obj")],
        WIDE_ENTRY_SYMBOL,
    )
    .map_err(|e| BridgeError(format!("{e:?}")))?;
    let run = run_pe(&exe).map_err(|e| BridgeError(format!("{e:?}")))?;
    Ok(run.code)
}

// ---------------------------------------------------------------------------
// Source export chain (V-02 / V-05 / V-06)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct SourceExportRequest {
    /// Real Auto source text (compiled by the checked frontdoor — never
    /// a fixture-name body).
    pub src: String,
    pub module: String,
    /// (source function name, public symbol) pairs to export.
    pub exports: Vec<(String, String)>,
    /// The source profile the deck declares. PLAN-939 T-11: a
    /// `text-record` deck may export the resource view lanes (UTF-8
    /// views, closed records) through the RecordText fragment family;
    /// the scalar profile keeps the exact 937 surface.
    pub profile: SourceProfileTag,
    /// The INDEPENDENT caller C file (under `cside/`) that executes the
    /// exports. PLAN-939 T-11: resource-shaped decks name their own
    /// hand-audited caller; the scalar first case keeps the frozen
    /// 937 caller.
    pub caller: String,
}

/// The deck-declared source profile for a source-export leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SourceProfileTag {
    #[default]
    Scalar,
    TextRecord,
}

#[derive(Debug)]
pub struct SourceExportOutcome {
    pub facts_digest: String,
    pub library_manifest: String,
    pub caller_exit: i32,
    pub stdout: String,
    /// The restorable handle (bridge artifact identity).
    pub handle: BridgeHandle,
}

/// The frozen first-case source (V-02): `sum(20,22)=42`, `div` with the
/// controlled zero-divisor failure; a body+1 edit flips the result.
pub fn source_export_first_case() -> SourceExportRequest {
    SourceExportRequest {
        src: "fn sum(a int, b int) int { return a + b }\nfn div(n int, d int) int { return n / d }\nfn main() int { return 0 }\n".into(),
        module: "t937_source".into(),
        exports: vec![
            ("sum".into(), "t937_sum".into()),
            ("div".into(), "t937_div".into()),
        ],
        profile: SourceProfileTag::Scalar,
        caller: "bridge_source_caller.c".into(),
    }
}

/// The +1 body edit family (V-02 distinguishing oracle: the DELIVERED
/// value must flip when the real body changes).
pub fn source_export_body_edit() -> String {
    "fn sum(a int, b int) int { return a + b + 1 }\nfn div(n int, d int) int { return n / d }\nfn main() int { return 0 }\n".into()
}

use ace_a2x_c::abi_scalar::{
    assemble_library_fileset, ExportLane, ExportSpec, LibraryFilesetInputs, PublicRecDef,
    PublicRecField,
};

/// Map the source channel's compute types to public lanes.
fn lane_of_ty(ty: &ace_a2x_core::Ty) -> Result<LaneKind, BridgeError> {
    match ty {
        ace_a2x_core::Ty::I32 => Ok(LaneKind::I32),
        ace_a2x_core::Ty::Bool => Ok(LaneKind::Bool),
        other => Err(BridgeError(format!(
            "source export serves i32/bool only, not {other:?}"
        ))),
    }
}

/// PLAN-939 T-11 (D-939-CE-1 bridge arm): resolve ONE exported param to
/// its public lane against the real checked view. The resource view
/// lanes (UTF-8 view, closed record const/mut views) exist only on
/// text-record decks; the wider vocabulary (owned moves, char, lists)
/// stays a NAMED refusal — the frozen 934 signature face (D-960-1) is
/// not extended here.
fn export_lane_of(
    p: &ace_a2x_core::semantic_view::ParamFacts,
    view: &ace_a2x_core::SemanticView<'_>,
    text_record: bool,
) -> Result<ExportLane, BridgeError> {
    use ace_a2x_core::Ty;
    use ace_core::hir::ParamMode;
    match (&p.ty, p.mode) {
        (Ty::I32, _) => Ok(ExportLane::I32),
        (Ty::Bool, _) => Ok(ExportLane::Bool),
        (Ty::Str | Ty::StrOwned, ParamMode::View | ParamMode::MutBorrow) if text_record => {
            Ok(ExportLane::ViewText)
        }
        (Ty::Record(idx), ParamMode::View) if text_record => Ok(ExportLane::RecConst {
            rec: view
                .record(*idx)
                .map(|r| r.name.clone())
                .ok_or_else(|| BridgeError("unknown record type index".into()))?,
        }),
        (Ty::Record(idx), ParamMode::MutBorrow) if text_record => Ok(ExportLane::RecMut {
            rec: view
                .record(*idx)
                .map(|r| r.name.clone())
                .ok_or_else(|| BridgeError("unknown record type index".into()))?,
        }),
        (Ty::Str | Ty::StrOwned | Ty::Record(_), ParamMode::MoveOwn) => Err(BridgeError(
            "owned-move params do not cross the C export boundary (transfer needs an owned-buffer ABI — named successor)"
                .into(),
        )),
        (Ty::Char | Ty::List(_), _) => Err(BridgeError(
            "char/list params are outside the source export channel (the frozen portable vocabulary — D-960-1)"
                .into(),
        )),
        _ => Err(BridgeError(
            "resource view lanes need a text-record deck; the scalar profile exports i32/bool only"
                .into(),
        )),
    }
}

/// The closed public record definition for one nominal record (i32/bool
/// scalar fields in declaration order; wider/nested closures are a named
/// refusal — §5.1's public closure is naturally aligned scalars).
fn public_rec_def_of(
    r: &ace_a2x_core::semantic_view::RecordFacts,
) -> Result<PublicRecDef, BridgeError> {
    let mut fields = Vec::with_capacity(r.fields.len());
    for f in &r.fields {
        let ty = match f.ty {
            ace_a2x_core::Ty::I32 => PublicRecField::I32,
            ace_a2x_core::Ty::Bool => PublicRecField::Bool,
            _ => {
                return Err(BridgeError(format!(
                    "record '{}' has a non-scalar public field '{}': the public closure is i32/bool scalars",
                    r.name, f.name
                )))
            }
        };
        fields.push((f.name.clone(), ty));
    }
    Ok(PublicRecDef {
        name: r.name.clone(),
        fields,
    })
}

/// The ResourceSig of one resource-lane export: the sig's form is the
/// single authoritative form (fallible with the scalar out; the wrapper
/// discards ctx); view lanes promise noescape (the C caller's buffers
/// are never kept) and Mut record lanes promise §5.3 atomicity (the
/// fragment only writes back through the caller's pointer on success).
fn resource_sig_of(
    spec: &ExportSpec,
    recs: &[PublicRecDef],
) -> Result<ace_foreign_contract::resource::ResourceSig, BridgeError> {
    use ace_foreign_contract::resource::{FieldKind, ResKind, ResourceForm, ResourceSig, ViewRole};
    let mut atomic = false;
    let mut params = Vec::with_capacity(spec.params.len());
    for p in &spec.params {
        match p {
            ExportLane::I32 => params.push(ResKind::I32),
            ExportLane::Bool => params.push(ResKind::Bool),
            ExportLane::ViewText => params.push(ResKind::ViewText),
            ExportLane::RecConst { rec } => {
                let def = recs
                    .iter()
                    .find(|r| &r.name == rec)
                    .ok_or_else(|| BridgeError(format!("record '{rec}' undefined")))?;
                params.push(ResKind::Rec {
                    rec: def.name.clone(),
                    fields: def
                        .fields
                        .iter()
                        .map(|(n, f)| {
                            (
                                n.clone(),
                                match f {
                                    PublicRecField::I32 => FieldKind::I32,
                                    PublicRecField::Bool => FieldKind::Bool,
                                },
                            )
                        })
                        .collect(),
                    role: ViewRole::Const,
                });
            }
            ExportLane::RecMut { rec } => {
                atomic = true; // Mut lanes promise §5.3 failure atomicity
                let def = recs
                    .iter()
                    .find(|r| &r.name == rec)
                    .ok_or_else(|| BridgeError(format!("record '{rec}' undefined")))?;
                params.push(ResKind::Rec {
                    rec: def.name.clone(),
                    fields: def
                        .fields
                        .iter()
                        .map(|(n, f)| {
                            (
                                n.clone(),
                                match f {
                                    PublicRecField::I32 => FieldKind::I32,
                                    PublicRecField::Bool => FieldKind::Bool,
                                },
                            )
                        })
                        .collect(),
                    role: ViewRole::Mut,
                });
            }
        }
    }
    let out = match spec.ret {
        LaneKind::I32 => ace_foreign_contract::resource::ResOut::I32,
        LaneKind::Bool => ace_foreign_contract::resource::ResOut::Bool,
        _ => return Err(BridgeError("resource export out lane".into())),
    };
    Ok(ResourceSig {
        format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
        params,
        form: ResourceForm::Fallible {
            ctx: None,
            out: Some(out),
        },
        atomic,
        noescape: true,
        // the typed-peer-only marker lane (S07) is not a source export
        typed_peer: false,
        wide_scalars: false,
        owned_bytes: false,
        repr_c: false,
        typed_handles: false,
        structured_error: None,
        general_callbacks: false,
        typed_slices: false,
        async_completion: false,
    })
}

fn sha256_hex(text: &str) -> String {
    ace_a2x_core::sha256::sha256_hex(text.as_bytes())
}

/// Run the source export chain: frontdoor → per-function fragments
/// (cached) → library fileset (cached) → admission → CRT-closed compile
/// → the independent C caller EXECUTES the exports.
#[allow(clippy::too_many_lines)]
pub fn run_source_export(
    store: &ManagedStore,
    counters: &BridgeCounters,
    scratch_root: &Path,
    req: &SourceExportRequest,
    total_budget: Duration,
) -> Result<SourceExportOutcome, BridgeError> {
    let started = Instant::now();
    let budget_left = || {
        total_budget
            .checked_sub(started.elapsed())
            .ok_or_else(|| BridgeError("total budget exhausted".into()))
    };

    use ace_a2x_core::target::{Family, TargetProvider};
    use ace_a2x_core::{semantic_fingerprint, SemanticView};

    // 1) REAL checked source through the unified frontdoor. PLAN-939
    //    T-11: a text-record deck (resource view lanes) compiles under
    //    the TEXT-RECORD profile and emits through the RecordText
    //    fragment family; a scalar deck keeps the exact 937 path.
    let text_record = req.profile == SourceProfileTag::TextRecord;
    let compiled = if text_record {
        ace_core::source::compile_text_record_source(&req.src, &req.module, &[])
            .map_err(|e| BridgeError(format!("frontdoor: {e:?}")))?
    } else {
        ace_core::source::compile_scalar_source(&req.src, &req.module, &[])
            .map_err(|e| BridgeError(format!("frontdoor: {e:?}")))?
    };
    let view = SemanticView::from_checked(&compiled.checked)
        .map_err(|e| BridgeError(format!("semantic view: {e:?}")))?;
    let source_sha = sha256_hex(&req.src);

    // 2) Resolve the exported functions against the REAL view.
    let provider = ace_a2x_c::CTargetProvider::v1();
    let provider_inputs = provider.fragment_key_inputs("");
    let family = if text_record {
        Family::RecordText
    } else {
        Family::Scalar
    };
    let mut specs = Vec::new();
    let mut exported = Vec::new();
    let mut rec_defs: Vec<PublicRecDef> = Vec::new();
    let mut resource_lanes = false;
    for (src_name, public_symbol) in &req.exports {
        let f = view
            .functions()
            .iter()
            .find(|f| f.source_name == *src_name)
            .ok_or_else(|| {
                BridgeError(format!(
                    "export '{src_name}' not found in the checked source"
                ))
            })?;
        let mut params: Vec<ExportLane> = Vec::with_capacity(f.params.len());
        for p in &f.params {
            let lane = export_lane_of(p, &view, text_record)?;
            if !matches!(lane, ExportLane::I32 | ExportLane::Bool) {
                resource_lanes = true;
            }
            params.push(lane);
        }
        let ret = lane_of_ty(&f.result)?;
        exported.push(f);
        specs.push(ExportSpec {
            public_symbol: public_symbol.clone(),
            source_fn: ace_a2x_c::c_fn_name(src_name),
            params,
            ret,
        });
    }
    // The closed public record table: every record referenced by a lane,
    // each defined exactly once from the checked type table.
    for spec in &specs {
        for rec in spec.referenced_recs() {
            if rec_defs.iter().any(|r| r.name == rec) {
                continue;
            }
            let facts = view
                .records()
                .iter()
                .find(|r| r.name == rec)
                .ok_or_else(|| BridgeError(format!("record '{rec}' missing from the view")))?;
            rec_defs.push(public_rec_def_of(facts)?);
        }
    }

    // 3) Interface facts from the REAL checked source (every source
    //    export is FALLIBLE — checked arithmetic; the wrapper's explicit
    //    trap table is the error model, the reason lane keeps the cause).
    //    PLAN-939 T-11: a resource-lane export carries its ResourceSig
    //    (the sig's form is the single authoritative form; the scalar
    //    form keeps only the ctx + value/reason out lanes) and the
    //    facts gain the resource capability.
    let functions: Vec<FnFact> = specs
        .iter()
        .map(|s| {
            let resource = if s
                .params
                .iter()
                .any(|p| !matches!(p, ExportLane::I32 | ExportLane::Bool))
            {
                Some(resource_sig_of(s, &rec_defs)?)
            } else {
                None
            };
            // A scalar-only export's form carries its lanes (the 937
            // shape, byte-identical); a resource entry's form params are
            // IGNORED for admission/projection (the sig is authoritative)
            // — the view lanes live only in the sig.
            let scalar_params: Vec<LaneKind> = if resource.is_some() {
                Vec::new()
            } else {
                s.params
                    .iter()
                    .map(|p| match p {
                        ExportLane::I32 => LaneKind::I32,
                        ExportLane::Bool => LaneKind::Bool,
                        _ => unreachable!("resource lanes imply a sig"),
                    })
                    .collect()
            };
            Ok(FnFact {
                completion: None,
                symbol: s.public_symbol.clone(),
                form: FnForm::Fallible {
                    ctx: Some(true),
                    params: scalar_params,
                    outs: vec![s.ret, LaneKind::I32], // value + reason lanes
                },
                error_model: Some(ErrorModel {
                    kind: "status-i32".into(),
                    codes: ace_a2x_c::abi_scalar::public_error_model_rows(),
                }),
                semantic_ref: None,
                resource,
            })
        })
        .collect::<Result<_, BridgeError>>()?;
    let mut capabilities: Vec<String> = Vec::new();
    if resource_lanes {
        capabilities.push(ace_foreign_contract::resource::RESOURCE_CAP.into());
    }
    let facts = InterfaceFacts {
        format: ace_foreign_contract::FACTS_FORMAT.into(),
        logical: format!("source/{}", req.module),
        content_version: crate::semref::blake3_hex(source_sha.as_bytes()),
        source: FactsSource::CheckedSource {
            module: req.module.clone(),
            source_sha256: source_sha.clone(),
        },
        functions,
        effects: vec![],
        capabilities,
    };
    facts
        .validate()
        .map_err(|e| BridgeError(format!("source facts: {e}")))?;
    let facts_digest = facts.digest().map_err(BridgeError)?;

    // 3b) persist the facts/plan pages (restore identity root).
    let (_, _) = produce_counted(
        store,
        counters,
        &facts_key(&facts_digest, &source_sha),
        ChunkKind::LayoutData,
        || facts_codec::encode(&facts).map_err(|e| e.to_string()),
    )?;
    let plan =
        PhysicalPlan::project(&facts).map_err(|e| BridgeError(format!("plan projection: {e}")))?;
    let plan_digest_value = plan.digest().map_err(BridgeError)?;
    let plan_key_canonical = plan_key(&plan_digest_value).canonical();
    let (_, _) = produce_counted(
        store,
        counters,
        &plan_key(&plan_digest_value),
        ChunkKind::LayoutData,
        || plan_codec::encode(&plan).map_err(|e| e.to_string()),
    )?;

    // 4) Per-function C fragments through the store (per-function P0:
    //    unchanged function -> hit; edited body -> exactly one miss).
    let runtime = provider
        .runtime_source(&view, family)
        .map_err(|e| BridgeError(format!("runtime: {e:?}")))?;
    let runtime_sha = sha256_hex(&runtime);
    budget_left()?;
    let mut fragments: Vec<String> = Vec::new();
    let mut fragment_key_canonicals: Vec<String> = Vec::new();
    for f in &exported {
        let sem_fp =
            semantic_fingerprint(&view, f).map_err(|e| BridgeError(format!("sem fp: {e:?}")))?;
        let key = fragment_key(&f.source_name, &sem_fp, &provider_inputs);
        fragment_key_canonicals.push(key.canonical());
        let (bytes, _) = produce_counted(store, counters, &key, ChunkKind::SourcePage, || {
            let texts = provider
                .produce_fragments(&view, &[f], family)
                .map_err(|e| format!("fragment: {e:?}"))?;
            Ok(texts[0].clone().into_bytes())
        })?;
        fragments.push(String::from_utf8(bytes).map_err(|e| BridgeError(format!("utf8: {e}")))?);
    }

    // 5) The LIBRARY fileset (explicit assembly — no process main; the
    //    old exe form is untouched by construction).
    let frag_digest = crate::semref::blake3_hex(fragments.join("\n").as_bytes());
    let exports_digest = crate::semref::blake3_hex(
        specs
            .iter()
            .map(|s| format!("{}={}", s.public_symbol, s.source_fn))
            .chain(
                // PLAN-939 T-11: the public record closures are part of
                // the library identity — same symbols with different
                // record tables must never share one fileset key.
                rec_defs
                    .iter()
                    .map(|r| format!("{}:{}", r.name, r.fields.len())),
            )
            .collect::<Vec<_>>()
            .join(",")
            .as_bytes(),
    );
    let lib_key = library_fileset_key(&frag_digest, &runtime_sha, &exports_digest);
    let inputs = LibraryFilesetInputs {
        entry: "main".into(),
        input_hash: compiled.input_hash.clone(),
        module: req.module.clone(),
    };
    budget_left()?;
    let (lib_json, _) = produce_counted(store, counters, &lib_key, ChunkKind::LayoutData, || {
        let fs = assemble_library_fileset(
            &fragments.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            &runtime,
            &specs,
            &rec_defs,
            &inputs,
        )
        .map_err(|e| e)?;
        serde_json::to_vec(&serde_json::json!({
            "files": fs.files,
            "manifest": fs.manifest,
        }))
        .map_err(|e| e.to_string())
    })?;

    // 6) PRE-CALL admission (independent expectation: the caller's own
    //    header spelling).
    let semref = interface_binding_hash(&facts)?;
    let descriptor = descriptor_from_plan(&facts, &plan)?;
    let expect = source_expectation(&specs, semref);
    if let Err(rej) = admit_descriptor(&descriptor, &expect) {
        return Err(BridgeError(format!(
            "pre-call admission rejected: {:?}",
            AdmissionRejection::of(&rej)
        )));
    }

    // 7) Materialize + compile (CRT closure) + RUN the independent
    //    caller against the real library.
    budget_left()?;
    let lib: serde_json::Value =
        serde_json::from_slice(&lib_json).map_err(|e| BridgeError(format!("lib json: {e}")))?;
    let files: Vec<(String, String)> = lib["files"]
        .as_array()
        .ok_or_else(|| BridgeError("files missing".into()))?
        .iter()
        .map(|v| {
            let arr = v.as_array().unwrap();
            (
                arr[0].as_str().unwrap().to_string(),
                arr[1].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let manifest = lib["manifest"].as_str().unwrap_or_default().to_string();

    let dir = bridge_scratch(scratch_root, "source-export");
    let _ = std::fs::remove_dir_all(&dir);
    write_all(
        &dir,
        &files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect::<Vec<_>>(),
    )?;
    let caller_file = req.caller.clone();
    std::fs::copy(cside_dir().join(&caller_file), dir.join(&caller_file))
        .map_err(|e| BridgeError(format!("caller copy: {e}")))?;
    let exe = dir.join("source_export.exe");
    budget_left()?;
    compile_bridge_crt(
        &dir,
        &["library.c", "generated.c", caller_file.as_str()],
        &exe,
    )?;
    let mut cmd = Command::new(&exe);
    let run = run_deadlined_captured(
        &mut cmd,
        BRIDGE_RUN_DEADLINE,
        CaptureCaps {
            stdout_max: BRIDGE_STREAM_CAP,
            stderr_max: BRIDGE_STREAM_CAP,
        },
    )
    .map_err(|e| BridgeError(format!("contained run: {e:?}")))?;
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    let exit = run
        .exit_code
        .ok_or_else(|| BridgeError("source-export caller terminated abnormally".into()))?;

    Ok(SourceExportOutcome {
        facts_digest: facts_digest.clone(),
        library_manifest: manifest,
        caller_exit: exit,
        stdout,
        handle: BridgeHandle {
            facts_digest: facts_digest.clone(),
            plan_key: plan_key_canonical,
            source_sha256: source_sha.clone(),
            fragment_keys: fragment_key_canonicals,
            library_key: lib_key.canonical(),
        },
    })
}

// ---------------------------------------------------------------------------
// Restore (V-06): bounded decode + re-verify, no producers
// ---------------------------------------------------------------------------

/// The persisted bridge identity (what restore re-reads).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BridgeHandle {
    pub facts_digest: String,
    pub plan_key: String,
    pub source_sha256: String,
    pub fragment_keys: Vec<String>,
    pub library_key: String,
}

#[derive(Debug)]
pub struct RestoredBridge {
    pub facts: InterfaceFacts,
    pub plan: PhysicalPlan,
    pub library_manifest: String,
    pub payload_bytes_read: u64,
    pub producers_ran: u64,
}

/// Restore a bridge from persisted artifacts: STRICT decode + identity
/// re-verification only. No source recompile, no type inference, no
/// fragment/object production (observable via the counters).
pub fn restore_bridge(
    store: &ManagedStore,
    counters: &BridgeCounters,
    handle: &BridgeHandle,
) -> Result<RestoredBridge, BridgeError> {
    let read_key = |canonical: &str| -> Result<Vec<u8>, BridgeError> {
        let key = parse_key(canonical)?;
        counters.bump_get(canonical);
        let art = store
            .get_artifact(LAYER_BRIDGE_V01.id, &key)
            .map_err(|e| BridgeError(format!("get: {e:?}")))?
            .ok_or_else(|| BridgeError(format!("bridge page missing: {canonical}")))?;
        counters.add_bytes_read(art.payload.len() as u64);
        Ok(art.payload)
    };

    // The facts page is the identity root; the plan is re-derivable but
    // persisted alongside (physical key identity); fragments and the
    // library page are the adapter closure.
    let facts_bytes =
        read_key(&facts_key(&handle.facts_digest, &handle.source_sha256).canonical())?;
    let plan_bytes = read_key(&handle.plan_key)?;
    for k in &handle.fragment_keys {
        read_key(k)?;
    }
    let lib_bytes = read_key(&handle.library_key)?;

    let facts = facts_codec::decode(&facts_bytes).map_err(|e| BridgeError(e.to_string()))?;
    let plan = plan_codec::decode(&plan_bytes).map_err(|e| BridgeError(e.to_string()))?;
    // digest re-verification: persisted content must hash to the SAME
    // identity the handle names (a tampered/forged page mismatches).
    let fd = facts.digest().map_err(BridgeError)?;
    if fd != handle.facts_digest {
        return Err(BridgeError(format!(
            "restored facts digest mismatch: persisted {fd}, handle {}",
            handle.facts_digest
        )));
    }
    match &facts.source {
        FactsSource::CheckedSource { source_sha256, .. }
            if source_sha256 == &handle.source_sha256 => {}
        other => {
            return Err(BridgeError(format!(
                "restored facts source identity mismatch: {other:?}"
            )))
        }
    }
    let lib: serde_json::Value =
        serde_json::from_slice(&lib_bytes).map_err(|e| BridgeError(format!("lib: {e}")))?;
    let manifest = lib["manifest"].as_str().unwrap_or_default().to_string();
    if manifest.is_empty() {
        return Err(BridgeError(
            "library manifest missing in persisted page".into(),
        ));
    }
    Ok(RestoredBridge {
        facts,
        plan,
        library_manifest: manifest,
        payload_bytes_read: counters.bytes_read(),
        producers_ran: counters.total_producer_calls(),
    })
}

/// Parse a canonical `LAYER[k=v,...]` key back into a QueryKey (for
/// restore reads of persisted handles).
pub fn parse_key(canonical: &str) -> Result<QueryKey, BridgeError> {
    let inner = canonical
        .strip_prefix(&format!("{}[", LAYER_BRIDGE_V01.id))
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| BridgeError(format!("not a bridge key: {canonical}")))?;
    let mut components = Vec::new();
    if !inner.is_empty() {
        for part in inner.split(',') {
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| BridgeError(format!("bad key component '{part}'")))?;
            components.push((k.to_string(), v.to_string()));
        }
    }
    // keys are constructed sorted; restore re-sorts defensively.
    components.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(QueryKey {
        layer: LAYER_BRIDGE_V01.id,
        components,
    })
}
