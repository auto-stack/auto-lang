//! PLAN-1477 (M6 B4): Neutral, versioned semantic query service interface.
//!
//! Architectural boundary (PLAN-1477 §2, §5.2–§5.4):
//! * Sits in `ace-source-query` between the approved generated frontend
//!   layers (F: `semantic_frontend`, T: `semantic_tree`) and downstream
//!   consumers (AV / Native / A2X / CT scheduler).
//! * Preserves L03 strictly: ZERO dependencies on `ace-source-cte`, `ace-av`,
//!   `ace-native`, `ace-lowering`, `ace-abi`, `ace-a2x-*`, or UI crates.
//! * Never exposes Rust private AST types (`ace_core::source::ast::Program`,
//!   `ResolvedProgram`, etc.) across the service request/response boundary;
//!   all service requests and responses are portable, versioned values
//!   serializable as canonical UTF-8 JSON.
//! * Never executes CT and never grants execution permits
//!   (`grants_execution_permit == false`, `ct_executed == false`).
//! * Strictly validates approved frontend identity, source snapshot digest,
//!   logical owner, capabilities, and F/T-extracted author spans & direct
//!   call relations before admitting or publishing facts.
//! * Preserves `last_good` and resident cache state on any refusal,
//!   diagnostic failure, unsupported construct, cancellation, or late
//!   (stale-generation) arrival.

use crate::consumer::{compile_scalar_product, ProductCompile};
use crate::facts::{InferBodyFacts, NegativeDep};
use crate::ident::{owner_logical, sq_hash};
use crate::keys::QueryKey;
use crate::produce::ProduceError;
use crate::restore::{restore_bind, restore_verify};
use crate::session::{Counters, QueryError, SourceQuerySession};
use crate::store::{ManagedStoreSink, SQ_LAYER};
use crate::walk::walk_body;
use ace_core::atom_text::Diagnostic;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::ast::{Item, Program};
use ace_core::source::{emit_resolved_parts, parse_program_with, CompiledSource, SourceProfile};
use ace_core::verify::verify_scalar;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Service contract schema & version.
pub const QUERY_SERVICE_SCHEMA: &str = "auto.source-query-service/1";
pub const QUERY_SERVICE_VERSION: u32 = 1;

/// Aligned diagnostic schema marker (PLAN-1470 `auto.service-diagnostic/1`,
/// kept without adding a reverse Cargo dependency on `auto-host-runtime`).
pub const ALIGNED_DIAGNOSTIC_SCHEMA: &str = "auto.service-diagnostic/1";

/// Persisted reopen manifest file stored alongside the `ManagedStore`.
pub const SERVICE_REOPEN_RECORD_FILE: &str = "service-query-reopen.json";
const SERVICE_REOPEN_SCHEMA: &str = "auto.source-query-reopen/1";
const SERVICE_REOPEN_VERSION: u32 = 1;

/// Half-open UTF-8 author byte interval `[start, end)` (aligned with
/// `auto.service-diagnostic/1::ByteSpan`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceByteSpan {
    pub start: u64,
    pub end: u64,
}

impl ServiceByteSpan {
    pub fn slice<'a>(self, source: &'a str) -> Option<&'a str> {
        if self.end < self.start {
            return None;
        }
        let start = usize::try_from(self.start).ok()?;
        let end = usize::try_from(self.end).ok()?;
        source.get(start..end)
    }
}

/// Approved generated-frontend identity bound into every query request and
/// persisted reopen check. Mirrors the fail-closed axis discipline of
/// `aac/driver/query.at::frontend_fact_key` (any empty required axis fails
/// closed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontendIdentityBinding {
    pub config: String,
    pub profile: String,
    pub layer: String,
    pub frontend_id: String,
    pub grammar_name: String,
    pub grammar_id: String,
    pub source_hash: String,
    pub domain_map_hash: String,
    pub modules_digest: String,
    pub contract_version: u32,
    pub codec_version: u32,
}

impl FrontendIdentityBinding {
    /// Validate that every required axis is populated and comes from an
    /// approved generated frontend (`generated-auto-av`, layer `F` or `T`).
    pub fn validate(&self) -> Result<(), String> {
        if self.config.is_empty()
            || self.profile.is_empty()
            || self.frontend_id.is_empty()
            || self.grammar_name.is_empty()
            || self.grammar_id.is_empty()
            || self.source_hash.is_empty()
            || self.domain_map_hash.is_empty()
            || self.modules_digest.is_empty()
        {
            return Err("frontend identity has an empty required axis".into());
        }
        if self.layer != "F" && self.layer != "T" {
            return Err(format!(
                "frontend layer `{}` must be `F` or `T`",
                self.layer
            ));
        }
        if self.frontend_id != "generated-auto-av" {
            return Err(format!(
                "frontend_id `{}` is not an approved generated frontend (`generated-auto-av`)",
                self.frontend_id
            ));
        }
        if self.contract_version == 0 || self.codec_version == 0 {
            return Err("frontend contract_version and codec_version must be non-zero".into());
        }
        Ok(())
    }

    /// Canonical, domain-separated digest over all approved frontend axes
    /// (independent of layer F/T traversal mode, or layer-sensitive when
    /// binding a specific layer invocation).
    pub fn identity_digest(&self) -> Result<String, String> {
        self.validate()?;
        let cv = self.contract_version.to_le_bytes();
        let codec = self.codec_version.to_le_bytes();
        Ok(sq_hash(
            "ac1477/frontend-identity/v1",
            &[
                self.config.as_bytes(),
                self.profile.as_bytes(),
                self.frontend_id.as_bytes(),
                self.grammar_name.as_bytes(),
                self.grammar_id.as_bytes(),
                self.source_hash.as_bytes(),
                self.domain_map_hash.as_bytes(),
                self.modules_digest.as_bytes(),
                &cv,
                &codec,
            ],
        ))
    }
}

/// One direct call site observed by real Layer F or Layer T.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontendCallFact {
    pub callee: String,
    pub call_span: ServiceByteSpan,
    pub callee_span: ServiceByteSpan,
}

/// One free function observed by real Layer F or Layer T, carrying exact
/// author byte spans and direct call targets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontendFunctionFact {
    pub name: String,
    pub item_span: ServiceByteSpan,
    pub name_span: ServiceByteSpan,
    pub body_span: ServiceByteSpan,
    pub param_names: Vec<String>,
    pub direct_calls: Vec<FrontendCallFact>,
}

/// Structured observation produced by real Layer F (`semantic_frontend`) or
/// Layer T (`semantic_tree`) for a single source snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontendSourceFacts {
    pub layer: String,
    pub source_sha256: String,
    pub row_count: usize,
    pub functions: Vec<FrontendFunctionFact>,
    #[serde(default)]
    pub syntax_diagnostics: Vec<ServiceDiagnosticItem>,
}

/// What kind of query the consumer is requesting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceQueryKind {
    ModuleFacts,
    FnSig { owner: String },
    InferBody { owner: String },
}

/// Versioned neutral query service request (contains NO Rust AST layout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryServiceRequest {
    pub schema: String,
    pub version: u32,
    pub request_id: String,
    pub generation: u64,
    pub package: String,
    pub module: String,
    pub file_id: String,
    pub doc_version: u64,
    pub source_text: String,
    pub source_sha256: String,
    pub frontend: FrontendIdentityBinding,
    pub frontend_facts: FrontendSourceFacts,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_owner: Option<String>,
    pub query_kind: ServiceQueryKind,
}

impl QueryServiceRequest {
    #[allow(clippy::too_many_arguments)]
    pub fn module_facts(
        request_id: impl Into<String>,
        generation: u64,
        package: impl Into<String>,
        module: impl Into<String>,
        file_id: impl Into<String>,
        doc_version: u64,
        source_text: impl Into<String>,
        frontend: FrontendIdentityBinding,
        frontend_facts: FrontendSourceFacts,
        capabilities: Vec<String>,
    ) -> Self {
        let source_text = source_text.into();
        let source_sha256 = sha256_hex(source_text.as_bytes());
        Self {
            schema: QUERY_SERVICE_SCHEMA.to_string(),
            version: QUERY_SERVICE_VERSION,
            request_id: request_id.into(),
            generation,
            package: package.into(),
            module: module.into(),
            file_id: file_id.into(),
            doc_version,
            source_text,
            source_sha256,
            frontend,
            frontend_facts,
            capabilities,
            expected_owner: None,
            query_kind: ServiceQueryKind::ModuleFacts,
        }
    }
}

/// Structured diagnostic item aligned with `auto.service-diagnostic/1::ServiceDiagItem`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDiagnosticItem {
    pub stage: String,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<ServiceByteSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// Top-level terminal classification of a query service response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceOutcomeKind {
    /// Clean, admitted semantic facts produced (still grants NO execution permit).
    Facts,
    /// Language diagnostics (syntax or semantic); prior published facts preserved.
    Diagnostics,
    /// Construct or capability outside query surface (e.g. CT execution); prior state preserved.
    Unsupported,
    /// Protocol, frontend identity, frontend-fact mismatch, owner, stale, or cancel refusal.
    Refused,
}

/// Explicit publication intent aligned with `auto.service-diagnostic/1::PublishIntent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServicePublishIntent {
    PublishCleanFacts,
    PublishDiagnostics,
    RetainLastGood,
}

/// Specific reuse / invalidation / refusal reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InvalidationReason {
    Hit,
    RestoredHit,
    Cold,
    FrontendIdentityChanged,
    CapabilitiesChanged,
    SignatureChanged,
    BodyChanged,
    PositiveDepChanged,
    NegativeFlipped,
    OwnerMismatch,
    StaleGeneration,
    Cancelled,
    FrontendFactMismatch,
    UnsupportedSurface,
    SourceDiagnostic,
    CorruptStore,
}

/// Serializable negative dependency item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceNegativeRead {
    pub domain: String,
    pub name: String,
}

impl From<&NegativeDep> for ServiceNegativeRead {
    fn from(dep: &NegativeDep) -> Self {
        Self {
            domain: dep.domain.clone(),
            name: dep.name.clone(),
        }
    }
}

/// Portable per-owner fact summary returned across the neutral service boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerFactRecord {
    pub owner: String,
    pub logical_id: String,
    pub sig_version: String,
    pub body_version: String,
    pub bound_query_key: String,
    pub sig_hit: bool,
    pub body_hit: bool,
    pub invalidation: InvalidationReason,
    pub positive_reads: Vec<(String, String)>,
    pub negative_reads: Vec<ServiceNegativeRead>,
    pub expr_fact_count: usize,
    pub binding_fact_count: usize,
    pub author_span: ServiceByteSpan,
    pub observed_calls: Vec<FrontendCallFact>,
    pub solver_steps: u64,
}

/// Real producer-side counters reported by the query service.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryServiceCounters {
    pub solver_runs: u64,
    pub sig_hits: u64,
    pub sig_misses: u64,
    pub body_hits: u64,
    pub body_misses: u64,
    pub restored_hits: u64,
    pub rejections: u64,
    pub cancellations: u64,
    pub stale_drops: u64,
}

/// Versioned neutral query service response (portable JSON, zero Rust AST).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryServiceResponse {
    pub schema: String,
    pub version: u32,
    pub diagnostic_schema: String,
    pub request_id: String,
    pub generation: u64,
    pub snapshot_sha256: String,
    pub frontend_identity_digest: String,
    pub outcome: ServiceOutcomeKind,
    pub publish_intent: ServicePublishIntent,
    pub invalidation_summary: InvalidationReason,
    #[serde(default)]
    pub owners: Vec<OwnerFactRecord>,
    #[serde(default)]
    pub diagnostics: Vec<ServiceDiagnosticItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub counters: QueryServiceCounters,
    /// Invariant: the query service NEVER grants execution permits.
    pub grants_execution_permit: bool,
    /// Invariant: the query service NEVER executes CT.
    pub ct_executed: bool,
}

/// Two-phase prepared candidate for explicit cancellation & late-arrival control.
pub struct PreparedQueryCandidate {
    base_generation: u64,
    request_generation: u64,
    frontend_digest: String,
    capabilities: Vec<String>,
    candidates_fp: String,
    response: QueryServiceResponse,
    product: ProductCompile,
    pages: BTreeMap<String, (QueryKey, InferBodyFacts, Vec<(String, String)>)>,
    session_checkpoint: crate::session::QueryCacheCheckpoint,
    session_counters: Counters,
}

impl PreparedQueryCandidate {
    pub fn response(&self) -> &QueryServiceResponse {
        &self.response
    }

    pub fn base_generation(&self) -> u64 {
        self.base_generation
    }

    pub fn request_generation(&self) -> u64 {
        self.request_generation
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedOwnerEntry {
    owner: String,
    logical_id: String,
    sig_version: String,
    body_version: String,
    canonical_key: String,
    bound_query_key: String,
    artifact_id: String,
    positive_reads: Vec<(String, String)>,
    negative_reads: Vec<ServiceNegativeRead>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedReopenManifest {
    schema: String,
    version: u32,
    package: String,
    module: String,
    frontend_identity_digest: String,
    capabilities: Vec<String>,
    source_sha256: String,
    candidates_fp: String,
    generation: u64,
    owners: Vec<PersistedOwnerEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedReopenEnvelope {
    payload_blake3: String,
    manifest: PersistedReopenManifest,
}

#[derive(Clone)]
struct LastGoodState {
    response: QueryServiceResponse,
    pages: BTreeMap<String, InferBodyFacts>,
}

/// Compute the bound query key pairing a canonical `QueryKey` with an approved
/// frontend identity digest (aligned with `aac/driver/query.at::frontend_fact_key`).
pub fn bound_query_key(query_key: &QueryKey, frontend_identity_digest: &str) -> String {
    if frontend_identity_digest.is_empty() {
        return String::new();
    }
    sq_hash(
        "ac1477/bound-query-key/v1",
        &[
            query_key.canonical().as_bytes(),
            frontend_identity_digest.as_bytes(),
        ],
    )
}

fn normalise_caps(caps: &[String]) -> Vec<String> {
    let mut v = caps.to_vec();
    v.sort();
    v.dedup();
    v
}

fn core_diag_to_service(
    diag: &Diagnostic,
    file_id: &str,
    source: &str,
    owner: Option<String>,
) -> ServiceDiagnosticItem {
    let span = ServiceByteSpan {
        start: diag.span.start as u64,
        end: diag.span.end as u64,
    };
    let slice = span.slice(source).map(|s| s.to_string());
    ServiceDiagnosticItem {
        stage: diag.stage.as_str().to_string(),
        code: diag.code.to_string(),
        message: diag.message.clone(),
        span: Some(span),
        file_id: Some(file_id.to_string()),
        slice,
        owner,
    }
}

/// Neutral semantic query service owning a `SourceQuerySession`, optional
/// persisted `ManagedStoreSink`, and transactional `last_good` state.
pub struct QueryService {
    package: String,
    module: String,
    session: SourceQuerySession,
    store_root: Option<PathBuf>,
    project: Option<String>,
    sink: Option<ManagedStoreSink>,
    last_good: Option<LastGoodState>,
    last_published_generation: u64,
    active_frontend_digest: Option<String>,
    active_capabilities: Option<Vec<String>>,
    /// Negative reads observed on the most recent diagnostic attempt, tracked
    /// separately so `last_good` and resident cache pages stay unpolluted.
    observed_negatives: BTreeMap<String, (String, Vec<NegativeDep>)>,
    restored_hits: u64,
    rejections: u64,
    cancellations: u64,
    stale_drops: u64,
}

impl QueryService {
    pub fn new(package: impl Into<String>, module: impl Into<String>) -> Self {
        let package = package.into();
        let module = module.into();
        let session = SourceQuerySession::new(&package, &module);
        Self {
            package,
            module,
            session,
            store_root: None,
            project: None,
            sink: None,
            last_good: None,
            last_published_generation: 0,
            active_frontend_digest: None,
            active_capabilities: None,
            observed_negatives: BTreeMap::new(),
            restored_hits: 0,
            rejections: 0,
            cancellations: 0,
            stale_drops: 0,
        }
    }

    /// Open a query service backed by the unified `ManagedStore` (`S934` pages)
    /// and a checksummed reopen manifest (`service-query-reopen.json`).
    pub fn open_persisted(
        package: impl Into<String>,
        module: impl Into<String>,
        store_root: &Path,
        project: impl Into<String>,
    ) -> Result<Self, String> {
        let package = package.into();
        let module = module.into();
        let project = project.into();
        let sink = ManagedStoreSink::open(store_root, Some(&project))
            .map_err(|e| format!("open managed store {}: {e}", store_root.display()))?;
        let mut svc = Self::new(package, module);
        svc.store_root = Some(store_root.to_path_buf());
        svc.project = Some(project);
        svc.sink = Some(sink);
        Ok(svc)
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn module(&self) -> &str {
        &self.module
    }

    pub fn last_published_generation(&self) -> u64 {
        self.last_published_generation
    }

    pub fn last_good(&self) -> Option<&QueryServiceResponse> {
        self.last_good.as_ref().map(|g| &g.response)
    }

    pub fn last_good_page(&self, owner: &str) -> Option<&InferBodyFacts> {
        self.last_good.as_ref().and_then(|g| g.pages.get(owner))
    }

    pub fn session(&self) -> &SourceQuerySession {
        &self.session
    }

    pub fn counters(&self) -> QueryServiceCounters {
        self.counters_from(self.session.counters())
    }

    fn counters_from(&self, sc: Counters) -> QueryServiceCounters {
        QueryServiceCounters {
            solver_runs: sc.solver_runs,
            sig_hits: sc.sig_hits,
            sig_misses: sc.sig_misses,
            body_hits: sc.body_hits,
            body_misses: sc.body_misses,
            restored_hits: self.restored_hits,
            rejections: self.rejections + sc.rejections,
            cancellations: self.cancellations,
            stale_drops: self.stale_drops,
        }
    }

    fn make_refusal(
        &self,
        req: &QueryServiceRequest,
        frontend_digest: String,
        outcome: ServiceOutcomeKind,
        invalidation: InvalidationReason,
        code: &str,
        message: impl Into<String>,
    ) -> QueryServiceResponse {
        QueryServiceResponse {
            schema: QUERY_SERVICE_SCHEMA.to_string(),
            version: QUERY_SERVICE_VERSION,
            diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
            request_id: req.request_id.clone(),
            generation: req.generation,
            snapshot_sha256: req.source_sha256.clone(),
            frontend_identity_digest: frontend_digest,
            outcome,
            publish_intent: ServicePublishIntent::RetainLastGood,
            invalidation_summary: invalidation,
            owners: Vec::new(),
            diagnostics: Vec::new(),
            error_code: Some(code.to_string()),
            error_message: Some(message.into()),
            counters: self.counters(),
            grants_execution_permit: false,
            ct_executed: false,
        }
    }

    fn validate_request_preflight(
        &mut self,
        req: &QueryServiceRequest,
        cancel: Option<&Arc<AtomicBool>>,
        check_generation_monotone: bool,
    ) -> Result<(String, Vec<String>), QueryServiceResponse> {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            self.cancellations += 1;
            return Err(self.make_refusal(
                req,
                req.frontend.identity_digest().unwrap_or_default(),
                ServiceOutcomeKind::Refused,
                InvalidationReason::Cancelled,
                "query.cancelled",
                "query request cancelled before execution",
            ));
        }
        if req.schema != QUERY_SERVICE_SCHEMA || req.version != QUERY_SERVICE_VERSION {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                String::new(),
                ServiceOutcomeKind::Refused,
                InvalidationReason::FrontendFactMismatch,
                "query.unsupported-schema",
                format!(
                    "unsupported request schema `{}` v{} (expected `{QUERY_SERVICE_SCHEMA}` v{QUERY_SERVICE_VERSION})",
                    req.schema, req.version
                ),
            ));
        }
        if req.request_id.is_empty() || req.file_id.is_empty() {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                String::new(),
                ServiceOutcomeKind::Refused,
                InvalidationReason::OwnerMismatch,
                "query.empty-identity",
                "request_id and file_id must be non-empty",
            ));
        }
        if req.package != self.package || req.module != self.module {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                req.frontend.identity_digest().unwrap_or_default(),
                ServiceOutcomeKind::Refused,
                InvalidationReason::OwnerMismatch,
                "query.owner-mismatch",
                format!(
                    "request package/module `{}`/`{}` does not match service `{}`/`{}`",
                    req.package, req.module, self.package, self.module
                ),
            ));
        }
        let frontend_digest = match req.frontend.identity_digest() {
            Ok(d) => d,
            Err(err) => {
                self.rejections += 1;
                return Err(self.make_refusal(
                    req,
                    String::new(),
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendIdentityChanged,
                    "query.invalid-frontend-identity",
                    err,
                ));
            }
        };
        if req.frontend_facts.layer != req.frontend.layer {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::FrontendFactMismatch,
                "query.layer-mismatch",
                format!(
                    "frontend_facts layer `{}` != frontend binding layer `{}`",
                    req.frontend_facts.layer, req.frontend.layer
                ),
            ));
        }
        // Query service NEVER executes CT or grants execution permits.
        if req
            .capabilities
            .iter()
            .any(|c| c.starts_with("ac.source.cte.") || c == ace_core::source::cst::CT_CAPABILITY)
        {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Unsupported,
                InvalidationReason::UnsupportedSurface,
                "query.ct-execution-forbidden",
                "query service never executes CT or grants execution permits",
            ));
        }
        let actual_sha = sha256_hex(req.source_text.as_bytes());
        if req.source_sha256 != actual_sha {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::FrontendFactMismatch,
                "query.snapshot-mismatch",
                format!(
                    "request source_sha256 `{}` != actual `{actual_sha}`",
                    req.source_sha256
                ),
            ));
        }
        if req.frontend_facts.source_sha256 != actual_sha {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::FrontendFactMismatch,
                "query.frontend-fact-mismatch",
                format!(
                    "frontend_facts source_sha256 `{}` != snapshot `{actual_sha}`",
                    req.frontend_facts.source_sha256
                ),
            ));
        }
        if check_generation_monotone && req.generation < self.last_published_generation {
            self.stale_drops += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::StaleGeneration,
                "query.stale-generation",
                format!(
                    "request generation {} is older than last published generation {}",
                    req.generation, self.last_published_generation
                ),
            ));
        }
        // Validate F/T author byte spans and slices BEFORE entering solver/binder.
        if req.frontend_facts.syntax_diagnostics.is_empty() {
            if let Err(err) = validate_frontend_source_facts(&req.source_text, &req.frontend_facts)
            {
                self.rejections += 1;
                return Err(self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendFactMismatch,
                    "query.frontend-fact-mismatch",
                    err,
                ));
            }
            if let Some(ref exp_owner) = req.expected_owner {
                if !req
                    .frontend_facts
                    .functions
                    .iter()
                    .any(|f| &f.name == exp_owner)
                {
                    self.rejections += 1;
                    return Err(self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::OwnerMismatch,
                        "query.owner-mismatch",
                        format!("expected owner `{exp_owner}` not present in frontend facts"),
                    ));
                }
            }
            match &req.query_kind {
                ServiceQueryKind::FnSig { owner } | ServiceQueryKind::InferBody { owner } => {
                    if !req
                        .frontend_facts
                        .functions
                        .iter()
                        .any(|f| &f.name == owner)
                    {
                        self.rejections += 1;
                        return Err(self.make_refusal(
                            req,
                            frontend_digest,
                            ServiceOutcomeKind::Refused,
                            InvalidationReason::OwnerMismatch,
                            "query.owner-mismatch",
                            format!("requested owner `{owner}` not present in frontend facts"),
                        ));
                    }
                }
                ServiceQueryKind::ModuleFacts => {}
            }
        }
        Ok((frontend_digest, normalise_caps(&req.capabilities)))
    }

    fn read_reopen_manifest(&self) -> Result<Option<PersistedReopenManifest>, String> {
        let Some(root) = &self.store_root else {
            return Ok(None);
        };
        let path = root.join(SERVICE_REOPEN_RECORD_FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let raw = std::fs::read(&path)
            .map_err(|e| format!("read reopen record {}: {e}", path.display()))?;
        let env: PersistedReopenEnvelope = serde_json::from_slice(&raw)
            .map_err(|e| format!("decode reopen record {}: {e}", path.display()))?;
        let manifest_bytes = serde_json::to_vec(&env.manifest)
            .map_err(|e| format!("canonicalize reopen manifest: {e}"))?;
        let actual_hash = blake3::hash(&manifest_bytes).to_hex().to_string();
        if actual_hash != env.payload_blake3 {
            return Err(format!(
                "reopen record checksum mismatch: stored {} != actual {}",
                env.payload_blake3, actual_hash
            ));
        }
        if env.manifest.schema != SERVICE_REOPEN_SCHEMA
            || env.manifest.version != SERVICE_REOPEN_VERSION
        {
            return Err(format!(
                "reopen record unsupported schema `{}` v{}",
                env.manifest.schema, env.manifest.version
            ));
        }
        Ok(Some(env.manifest))
    }

    fn write_reopen_manifest(&self, manifest: &PersistedReopenManifest) -> Result<(), String> {
        let Some(root) = &self.store_root else {
            return Ok(());
        };
        let manifest_bytes =
            serde_json::to_vec(manifest).map_err(|e| format!("encode reopen manifest: {e}"))?;
        let payload_blake3 = blake3::hash(&manifest_bytes).to_hex().to_string();
        let env = PersistedReopenEnvelope {
            payload_blake3,
            manifest: manifest.clone(),
        };
        let out =
            serde_json::to_vec_pretty(&env).map_err(|e| format!("encode reopen envelope: {e}"))?;
        let target = root.join(SERVICE_REOPEN_RECORD_FILE);
        let staging = root.join(format!(
            "{SERVICE_REOPEN_RECORD_FILE}.tmp-{}",
            std::process::id()
        ));
        std::fs::write(&staging, &out)
            .map_err(|e| format!("write staging {}: {e}", staging.display()))?;
        std::fs::rename(&staging, &target).map_err(|e| {
            let _ = std::fs::remove_file(&staging);
            format!("publish {}: {e}", target.display())
        })?;
        Ok(())
    }

    /// Seed any valid persisted `S934` pages from disk into `self.session`
    /// ONLY when package/module, approved frontend identity, and capabilities
    /// match exactly. Returns the set of owner names seeded from disk without
    /// running the solver.
    fn try_seed_from_persisted_store(
        &mut self,
        program: &Program,
        frontend_digest: &str,
        caps: &[String],
    ) -> Result<(BTreeSet<String>, Option<InvalidationReason>), String> {
        let manifest = match self.read_reopen_manifest() {
            Ok(Some(m)) => m,
            Ok(None) => return Ok((BTreeSet::new(), None)),
            Err(err) => return Err(err),
        };
        if manifest.package != self.package || manifest.module != self.module {
            return Ok((BTreeSet::new(), Some(InvalidationReason::OwnerMismatch)));
        }
        if manifest.frontend_identity_digest != frontend_digest {
            return Ok((
                BTreeSet::new(),
                Some(InvalidationReason::FrontendIdentityChanged),
            ));
        }
        if manifest.capabilities != caps {
            return Ok((
                BTreeSet::new(),
                Some(InvalidationReason::CapabilitiesChanged),
            ));
        }
        let Some(sink) = &self.sink else {
            return Ok((BTreeSet::new(), None));
        };
        let mut seeded = BTreeSet::new();
        self.session.set_capabilities(caps.iter().cloned());
        for entry in &manifest.owners {
            // Look up the persisted page by artifact id & verify envelope/body.
            let Some(loaded) = sink
                .store()
                .get_artifact_by_id(&entry.artifact_id)
                .map_err(|e| format!("store read {}: {e}", entry.artifact_id))?
            else {
                continue;
            };
            let (stored_key, page) = crate::store::decode_page(&loaded.payload)
                .map_err(|e| format!("decode page `{}`: {e}", entry.owner))?;
            if stored_key != entry.canonical_key {
                return Err(format!(
                    "persisted page `{}` key mismatch: {} != {}",
                    entry.owner, stored_key, entry.canonical_key
                ));
            }
            if page.logical.as_str() != entry.logical_id {
                return Err(format!(
                    "persisted page `{}` logical id mismatch",
                    entry.owner
                ));
            }
            // Only seed if the current program still has this function with matching
            // body & signature dependencies (stale bodies stay unseeded and re-solve).
            if let Ok(cur_key) = self.session.body_key(program, &entry.owner) {
                if cur_key.canonical() == entry.canonical_key
                    && self.session.seed(program, &page).is_ok()
                {
                    seeded.insert(entry.owner.clone());
                }
            }
        }
        self.active_frontend_digest = Some(frontend_digest.to_string());
        self.active_capabilities = Some(caps.to_vec());
        Ok((seeded, None))
    }

    /// Read-only reopen from the persisted `ManagedStore` with the solver
    /// strictly DISABLED (`solver_runs == 0`).
    ///
    /// Succeeds ONLY when every function in the request matches the persisted
    /// frontend identity, capabilities, logical owner, signature/body keys,
    /// positive dependencies, and F/T facts. Any mismatch is a named refusal
    /// with zero solver invocations and zero mutation of `last_good`.
    pub fn reopen_read_only(
        &mut self,
        req: &QueryServiceRequest,
    ) -> (QueryServiceResponse, Option<ProductCompile>) {
        let (frontend_digest, caps) = match self.validate_request_preflight(req, None, false) {
            Ok(v) => v,
            Err(resp) => return (resp, None),
        };
        if !req.frontend_facts.syntax_diagnostics.is_empty() {
            return (
                QueryServiceResponse {
                    schema: QUERY_SERVICE_SCHEMA.to_string(),
                    version: QUERY_SERVICE_VERSION,
                    diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                    request_id: req.request_id.clone(),
                    generation: req.generation,
                    snapshot_sha256: req.source_sha256.clone(),
                    frontend_identity_digest: frontend_digest,
                    outcome: ServiceOutcomeKind::Diagnostics,
                    publish_intent: ServicePublishIntent::PublishDiagnostics,
                    invalidation_summary: InvalidationReason::SourceDiagnostic,
                    owners: Vec::new(),
                    diagnostics: req.frontend_facts.syntax_diagnostics.clone(),
                    error_code: None,
                    error_message: None,
                    counters: self.counters(),
                    grants_execution_permit: false,
                    ct_executed: false,
                },
                None,
            );
        }
        let manifest = match self.read_reopen_manifest() {
            Ok(Some(m)) => m,
            Ok(None) => {
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::Cold,
                        "query.reopen-absent",
                        "no persisted query reopen manifest in store",
                    ),
                    None,
                );
            }
            Err(err) => {
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-corrupt",
                        err,
                    ),
                    None,
                );
            }
        };
        if manifest.package != req.package || manifest.module != req.module {
            self.rejections += 1;
            return (
                self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::OwnerMismatch,
                    "query.reopen-owner-mismatch",
                    format!(
                        "persisted manifest owner `{}`/`{}` != request `{}`/`{}`",
                        manifest.package, manifest.module, req.package, req.module
                    ),
                ),
                None,
            );
        }
        if manifest.frontend_identity_digest != frontend_digest {
            self.rejections += 1;
            let msg = format!(
                "persisted frontend identity `{}` != current `{}`",
                manifest.frontend_identity_digest, frontend_digest
            );
            return (
                self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendIdentityChanged,
                    "query.reopen-frontend-mismatch",
                    msg,
                ),
                None,
            );
        }
        if manifest.capabilities != caps {
            self.rejections += 1;
            return (
                self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::CapabilitiesChanged,
                    "query.reopen-capabilities-mismatch",
                    format!(
                        "persisted capabilities {:?} != current {:?}",
                        manifest.capabilities, caps
                    ),
                ),
                None,
            );
        }
        let Some(sink) = &self.sink else {
            self.rejections += 1;
            return (
                self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::Cold,
                    "query.no-store",
                    "query service has no persisted store configured",
                ),
                None,
            );
        };
        let program = match parse_program_with(&req.source_text, SourceProfile::Scalar) {
            Ok(p) => p,
            Err(d) => {
                return (
                    QueryServiceResponse {
                        schema: QUERY_SERVICE_SCHEMA.to_string(),
                        version: QUERY_SERVICE_VERSION,
                        diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                        request_id: req.request_id.clone(),
                        generation: req.generation,
                        snapshot_sha256: req.source_sha256.clone(),
                        frontend_identity_digest: frontend_digest,
                        outcome: ServiceOutcomeKind::Diagnostics,
                        publish_intent: ServicePublishIntent::PublishDiagnostics,
                        invalidation_summary: InvalidationReason::SourceDiagnostic,
                        owners: Vec::new(),
                        diagnostics: vec![core_diag_to_service(
                            &d,
                            &req.file_id,
                            &req.source_text,
                            None,
                        )],
                        error_code: None,
                        error_message: None,
                        counters: self.counters(),
                        grants_execution_permit: false,
                        ct_executed: false,
                    },
                    None,
                );
            }
        };
        if let Err(err) = cross_check_program_against_frontend_facts(&program, &req.frontend_facts)
        {
            self.rejections += 1;
            return (
                self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendFactMismatch,
                    "query.frontend-fact-mismatch",
                    err,
                ),
                None,
            );
        }
        let checkpoint = self.session.cache_checkpoint();
        self.session.set_capabilities(caps.iter().cloned());
        let catalog = match self.session.catalog(&program) {
            Ok(c) => c,
            Err(err) => {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Unsupported,
                        InvalidationReason::UnsupportedSurface,
                        "query.unsupported-catalog",
                        err.to_string(),
                    ),
                    None,
                );
            }
        };
        let mut pages: BTreeMap<String, InferBodyFacts> = BTreeMap::new();
        let mut owner_records: Vec<OwnerFactRecord> = Vec::new();
        let manifest_by_owner: BTreeMap<&str, &PersistedOwnerEntry> = manifest
            .owners
            .iter()
            .map(|e| (e.owner.as_str(), e))
            .collect();

        for fn_fact in &req.frontend_facts.functions {
            let Some(entry) = manifest_by_owner.get(fn_fact.name.as_str()) else {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::Cold,
                        "query.reopen-missing-owner",
                        format!("persisted manifest missing owner `{}`", fn_fact.name),
                    ),
                    None,
                );
            };
            let cur_key = match self.session.body_key(&program, &fn_fact.name) {
                Ok(k) => k,
                Err(err) => {
                    self.session.restore_cache(checkpoint);
                    self.rejections += 1;
                    return (
                        self.make_refusal(
                            req,
                            frontend_digest,
                            ServiceOutcomeKind::Refused,
                            InvalidationReason::OwnerMismatch,
                            "query.reopen-key-error",
                            err.to_string(),
                        ),
                        None,
                    );
                }
            };
            if cur_key.canonical() != entry.canonical_key {
                let reason = if cur_key
                    .body_version
                    .as_ref()
                    .map(|v| v.as_str())
                    .unwrap_or("")
                    != entry.body_version
                {
                    InvalidationReason::BodyChanged
                } else {
                    InvalidationReason::SignatureChanged
                };
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        reason,
                        "query.reopen-key-mismatch",
                        format!(
                            "persisted key for `{}` does not match current source",
                            fn_fact.name
                        ),
                    ),
                    None,
                );
            }
            // Positive dependency revalidation
            for (dep_name, dep_ver) in &entry.positive_reads {
                if catalog.version(dep_name).map(|v| v.as_str()) != Some(dep_ver.as_str()) {
                    self.session.restore_cache(checkpoint);
                    self.rejections += 1;
                    return (
                        self.make_refusal(
                            req,
                            frontend_digest,
                            ServiceOutcomeKind::Refused,
                            InvalidationReason::PositiveDepChanged,
                            "query.reopen-dep-changed",
                            format!(
                                "positive dependency `{dep_name}` changed for `{}`",
                                fn_fact.name
                            ),
                        ),
                        None,
                    );
                }
            }
            // Negative dependency revalidation
            if entry.negative_reads.iter().any(|n| n.domain == "fn")
                && manifest.candidates_fp != catalog.candidates_fp()
            {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::NegativeFlipped,
                        "query.reopen-negative-flipped",
                        format!(
                            "negative dependency candidate set changed for `{}`",
                            fn_fact.name
                        ),
                    ),
                    None,
                );
            }
            let page = match sink.get_checked(&entry.artifact_id, &cur_key) {
                Ok(p) => p,
                Err(err) => {
                    self.session.restore_cache(checkpoint);
                    self.rejections += 1;
                    return (
                        self.make_refusal(
                            req,
                            frontend_digest,
                            ServiceOutcomeKind::Refused,
                            InvalidationReason::CorruptStore,
                            "query.reopen-page-invalid",
                            format!("persisted page `{}` rejected: {err}", fn_fact.name),
                        ),
                        None,
                    );
                }
            };
            if let Err(err) = restore_verify(
                &program,
                &req.package,
                &req.module,
                &fn_fact.name,
                Some(&page),
            ) {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-verify-failed",
                        err.to_string(),
                    ),
                    None,
                );
            }
            if let Err(err) = cross_check_calls_against_facts(fn_fact, &page, &catalog) {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::FrontendFactMismatch,
                        "query.frontend-fact-mismatch",
                        err,
                    ),
                    None,
                );
            }
            if let Err(err) = self.session.seed(&program, &page) {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-seed-failed",
                        err.to_string(),
                    ),
                    None,
                );
            }
            let bkey = bound_query_key(&cur_key, &frontend_digest);
            owner_records.push(OwnerFactRecord {
                owner: fn_fact.name.clone(),
                logical_id: page.logical.as_str().to_string(),
                sig_version: cur_key.sig_version.as_str().to_string(),
                body_version: page.body_version.as_str().to_string(),
                bound_query_key: bkey,
                sig_hit: true,
                body_hit: true,
                invalidation: InvalidationReason::RestoredHit,
                positive_reads: entry.positive_reads.clone(),
                negative_reads: page
                    .negatives
                    .iter()
                    .map(ServiceNegativeRead::from)
                    .collect(),
                expr_fact_count: page.nodes.len(),
                binding_fact_count: page.bindings.len(),
                author_span: fn_fact.item_span,
                observed_calls: fn_fact.direct_calls.clone(),
                solver_steps: page.steps,
            });
            pages.insert(fn_fact.name.clone(), page);
        }

        // Bind strictly from restored pages (ZERO solver runs!).
        let (resolved, applied, supply) = match restore_bind(
            &program,
            &caps,
            &req.package,
            &req.module,
            &pages,
            SourceProfile::Scalar,
        ) {
            Ok(v) => v,
            Err(err) => {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-bind-failed",
                        err.to_string(),
                    ),
                    None,
                );
            }
        };
        let parts = match emit_resolved_parts(
            &resolved,
            &req.source_text,
            &req.file_id,
            SourceProfile::Scalar,
        ) {
            Ok(p) => p,
            Err(ds) => {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-emit-failed",
                        format!("emit failed: {} diagnostic(s)", ds.len()),
                    ),
                    None,
                );
            }
        };
        let checked = match verify_scalar(parts.bundle) {
            Ok(c) => c,
            Err(ds) => {
                self.session.restore_cache(checkpoint);
                self.rejections += 1;
                return (
                    self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-verify-hir-failed",
                        format!("verify failed: {} diagnostic(s)", ds.len()),
                    ),
                    None,
                );
            }
        };
        self.restored_hits += owner_records.len() as u64;
        self.active_frontend_digest = Some(frontend_digest.clone());
        self.active_capabilities = Some(caps.clone());
        let resp = QueryServiceResponse {
            schema: QUERY_SERVICE_SCHEMA.to_string(),
            version: QUERY_SERVICE_VERSION,
            diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
            request_id: req.request_id.clone(),
            generation: req.generation,
            snapshot_sha256: req.source_sha256.clone(),
            frontend_identity_digest: frontend_digest.clone(),
            outcome: ServiceOutcomeKind::Facts,
            publish_intent: ServicePublishIntent::PublishCleanFacts,
            invalidation_summary: InvalidationReason::RestoredHit,
            owners: owner_records,
            diagnostics: Vec::new(),
            error_code: None,
            error_message: None,
            counters: self.counters(),
            grants_execution_permit: false,
            ct_executed: false,
        };
        self.last_published_generation = self.last_published_generation.max(req.generation);
        self.last_good = Some(LastGoodState {
            response: resp.clone(),
            pages,
        });
        let product = ProductCompile {
            compiled: CompiledSource {
                profile: parts.profile,
                input_hash: parts.input_hash,
                atom_text: parts.atom_text,
                checked,
            },
            lane: crate::consumer::CompileLane::Facts,
            applied,
            supply,
            instances: Vec::new(),
            program,
        };
        (resp, Some(product))
    }

    /// Two-phase Phase 1: prepare a candidate against the current session &
    /// F/T facts WITHOUT publishing into `last_good` or disk.
    pub fn prepare_scalar_product(
        &mut self,
        req: &QueryServiceRequest,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Result<PreparedQueryCandidate, QueryServiceResponse> {
        let (frontend_digest, caps) =
            self.validate_request_preflight(req, cancel.as_ref(), true)?;

        // Syntax diagnostics reported directly by Layer F / Layer T.
        if !req.frontend_facts.syntax_diagnostics.is_empty() {
            return Err(QueryServiceResponse {
                schema: QUERY_SERVICE_SCHEMA.to_string(),
                version: QUERY_SERVICE_VERSION,
                diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                request_id: req.request_id.clone(),
                generation: req.generation,
                snapshot_sha256: req.source_sha256.clone(),
                frontend_identity_digest: frontend_digest,
                outcome: ServiceOutcomeKind::Diagnostics,
                publish_intent: ServicePublishIntent::PublishDiagnostics,
                invalidation_summary: InvalidationReason::SourceDiagnostic,
                owners: Vec::new(),
                diagnostics: req.frontend_facts.syntax_diagnostics.clone(),
                error_code: None,
                error_message: None,
                counters: self.counters(),
                grants_execution_permit: false,
                ct_executed: false,
            });
        }

        let program = match parse_program_with(&req.source_text, SourceProfile::Scalar) {
            Ok(p) => p,
            Err(d) => {
                return Err(QueryServiceResponse {
                    schema: QUERY_SERVICE_SCHEMA.to_string(),
                    version: QUERY_SERVICE_VERSION,
                    diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                    request_id: req.request_id.clone(),
                    generation: req.generation,
                    snapshot_sha256: req.source_sha256.clone(),
                    frontend_identity_digest: frontend_digest,
                    outcome: ServiceOutcomeKind::Diagnostics,
                    publish_intent: ServicePublishIntent::PublishDiagnostics,
                    invalidation_summary: InvalidationReason::SourceDiagnostic,
                    owners: Vec::new(),
                    diagnostics: vec![core_diag_to_service(
                        &d,
                        &req.file_id,
                        &req.source_text,
                        None,
                    )],
                    error_code: None,
                    error_message: None,
                    counters: self.counters(),
                    grants_execution_permit: false,
                    ct_executed: false,
                });
            }
        };

        if let Err(err) = cross_check_program_against_frontend_facts(&program, &req.frontend_facts)
        {
            self.rejections += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::FrontendFactMismatch,
                "query.frontend-fact-mismatch",
                err,
            ));
        }

        // Snapshot session state so any failure/cancel leaves resident cache clean.
        let saved_checkpoint = self.session.cache_checkpoint();
        let base_generation = self.last_published_generation;

        // Determine coarse frontend/capability invalidation before querying.
        let mut global_reason: Option<InvalidationReason> = None;
        let mut seeded_from_disk = BTreeSet::new();

        if self.active_frontend_digest.is_none() && self.sink.is_some() {
            match self.try_seed_from_persisted_store(&program, &frontend_digest, &caps) {
                Ok((seeded, maybe_reason)) => {
                    seeded_from_disk = seeded;
                    if let Some(r) = maybe_reason {
                        global_reason = Some(r);
                    }
                }
                Err(err) => {
                    self.session.restore_cache(saved_checkpoint);
                    self.rejections += 1;
                    return Err(self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::CorruptStore,
                        "query.reopen-corrupt",
                        err,
                    ));
                }
            }
        } else if let Some(ref active_fe) = self.active_frontend_digest {
            if active_fe != &frontend_digest {
                // Approved frontend identity changed: cached pages under the old
                // frontend identity MUST NOT be reused even for identical source!
                self.session.clear();
                global_reason = Some(InvalidationReason::FrontendIdentityChanged);
            } else if let Some(ref active_caps) = self.active_capabilities {
                if active_caps != &caps {
                    global_reason = Some(InvalidationReason::CapabilitiesChanged);
                }
            }
        }

        // Audit existing cached pages BEFORE solving so we capture exact
        // per-owner invalidation reasons (`body-changed`, `signature-changed`,
        // `dep-changed`, `negative-flipped`, etc.).
        self.session.set_capabilities(caps.iter().cloned());
        let pre_audit: BTreeMap<String, &'static str> = self
            .session
            .audit(&program)
            .unwrap_or_default()
            .into_iter()
            .map(|a| (a.name, a.reason))
            .collect();
        let catalog_pre = self.session.catalog(&program).ok();

        // Install optional cancel flag on the session for the solver call.
        self.session.set_cancel(cancel.clone());
        if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            self.session.set_cancel(None);
            self.session.restore_cache(saved_checkpoint);
            self.cancellations += 1;
            return Err(self.make_refusal(
                req,
                frontend_digest,
                ServiceOutcomeKind::Refused,
                InvalidationReason::Cancelled,
                "query.cancelled",
                "query cancelled before compile_scalar_product",
            ));
        }

        // Run the REAL existing product query path!
        let compiled = compile_scalar_product(
            &req.source_text,
            &req.file_id,
            &caps,
            &req.package,
            &req.module,
            &mut self.session,
        );
        self.session.set_cancel(None);

        let product = match compiled {
            Ok(p) => p,
            Err(ds) => {
                // Capture any real negative reads recorded by the solver on this
                // failing module BEFORE rolling back the cache checkpoint so the
                // next repair can observe `InvalidationReason::NegativeFlipped`.
                let mut neg_records: Vec<ServiceNegativeRead> = Vec::new();
                if let Some(cat) = &catalog_pre {
                    for fn_fact in &req.frontend_facts.functions {
                        if let Some((facts, _)) = self.session.resident_page(&fn_fact.name) {
                            if !facts.negatives.is_empty() {
                                self.observed_negatives.insert(
                                    fn_fact.name.clone(),
                                    (cat.candidates_fp().to_string(), facts.negatives.clone()),
                                );
                                neg_records
                                    .extend(facts.negatives.iter().map(ServiceNegativeRead::from));
                            }
                        }
                    }
                }
                // Roll back resident cache to preserve last_good cleanly!
                self.session.restore_cache(saved_checkpoint);

                let is_cancelled = ds.iter().any(|d| d.code == "source.fact-cancelled");
                if is_cancelled {
                    self.cancellations += 1;
                    return Err(self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::Cancelled,
                        "query.cancelled",
                        "semantic query cancelled",
                    ));
                }
                let is_unsupported = ds
                    .iter()
                    .all(|d| d.code == "source.unsupported" || d.code == "source.fact-resource");
                if is_unsupported {
                    self.rejections += 1;
                    let items: Vec<ServiceDiagnosticItem> = ds
                        .iter()
                        .map(|d| core_diag_to_service(d, &req.file_id, &req.source_text, None))
                        .collect();
                    return Err(QueryServiceResponse {
                        schema: QUERY_SERVICE_SCHEMA.to_string(),
                        version: QUERY_SERVICE_VERSION,
                        diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                        request_id: req.request_id.clone(),
                        generation: req.generation,
                        snapshot_sha256: req.source_sha256.clone(),
                        frontend_identity_digest: frontend_digest,
                        outcome: ServiceOutcomeKind::Unsupported,
                        publish_intent: ServicePublishIntent::RetainLastGood,
                        invalidation_summary: InvalidationReason::UnsupportedSurface,
                        owners: Vec::new(),
                        diagnostics: items,
                        error_code: Some(ds[0].code.to_string()),
                        error_message: Some(ds[0].message.clone()),
                        counters: self.counters(),
                        grants_execution_permit: false,
                        ct_executed: false,
                    });
                }

                // Language diagnostics: attach owner & F/T author spans cleanly.
                let items: Vec<ServiceDiagnosticItem> = ds
                    .iter()
                    .map(|d| {
                        let owner = find_enclosing_owner(
                            &req.frontend_facts.functions,
                            d.span.start as u64,
                            d.span.end as u64,
                        );
                        core_diag_to_service(d, &req.file_id, &req.source_text, owner)
                    })
                    .collect();
                // Populate lightweight diagnostic owner summaries carrying observed negatives.
                let mut diag_owners = Vec::new();
                if !neg_records.is_empty() {
                    for fn_fact in &req.frontend_facts.functions {
                        if let Some((_, negs)) = self.observed_negatives.get(&fn_fact.name) {
                            diag_owners.push(OwnerFactRecord {
                                owner: fn_fact.name.clone(),
                                logical_id: owner_logical(&req.package, &req.module, &fn_fact.name)
                                    .as_str()
                                    .to_string(),
                                sig_version: String::new(),
                                body_version: String::new(),
                                bound_query_key: String::new(),
                                sig_hit: false,
                                body_hit: false,
                                invalidation: InvalidationReason::SourceDiagnostic,
                                positive_reads: Vec::new(),
                                negative_reads: negs
                                    .iter()
                                    .map(ServiceNegativeRead::from)
                                    .collect(),
                                expr_fact_count: 0,
                                binding_fact_count: 0,
                                author_span: fn_fact.item_span,
                                observed_calls: fn_fact.direct_calls.clone(),
                                solver_steps: 0,
                            });
                        }
                    }
                }
                return Err(QueryServiceResponse {
                    schema: QUERY_SERVICE_SCHEMA.to_string(),
                    version: QUERY_SERVICE_VERSION,
                    diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
                    request_id: req.request_id.clone(),
                    generation: req.generation,
                    snapshot_sha256: req.source_sha256.clone(),
                    frontend_identity_digest: frontend_digest,
                    outcome: ServiceOutcomeKind::Diagnostics,
                    publish_intent: ServicePublishIntent::PublishDiagnostics,
                    invalidation_summary: InvalidationReason::SourceDiagnostic,
                    owners: diag_owners,
                    diagnostics: items,
                    error_code: None,
                    error_message: None,
                    counters: self.counters(),
                    grants_execution_permit: false,
                    ct_executed: false,
                });
            }
        };

        let catalog = match self.session.catalog(&product.program) {
            Ok(c) => c,
            Err(err) => {
                self.session.restore_cache(saved_checkpoint);
                self.rejections += 1;
                return Err(self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::UnsupportedSurface,
                    "query.catalog-failed",
                    err.to_string(),
                ));
            }
        };

        let applied_by_name: BTreeMap<&str, &crate::apply::AppliedFn> = product
            .applied
            .iter()
            .map(|a| (a.name.as_str(), a))
            .collect();

        let mut owner_records = Vec::with_capacity(req.frontend_facts.functions.len());
        let mut pages = BTreeMap::new();
        let mut any_recomputed = false;
        let mut summary_reason = InvalidationReason::Hit;

        for fn_fact in &req.frontend_facts.functions {
            let Some((facts, sig_deps)) = self.session.resident_page(&fn_fact.name) else {
                self.session.restore_cache(saved_checkpoint);
                self.rejections += 1;
                return Err(self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendFactMismatch,
                    "query.missing-resident-page",
                    format!("owner `{}` has no resident fact page", fn_fact.name),
                ));
            };
            // Cross-check real F/T direct call targets against solver `sig_reads`!
            if let Err(err) = cross_check_calls_against_facts(fn_fact, facts, &catalog) {
                self.session.restore_cache(saved_checkpoint);
                self.rejections += 1;
                return Err(self.make_refusal(
                    req,
                    frontend_digest,
                    ServiceOutcomeKind::Refused,
                    InvalidationReason::FrontendFactMismatch,
                    "query.frontend-fact-mismatch",
                    err,
                ));
            }
            let key = match self.session.body_key(&product.program, &fn_fact.name) {
                Ok(k) => k,
                Err(err) => {
                    self.session.restore_cache(saved_checkpoint);
                    self.rejections += 1;
                    return Err(self.make_refusal(
                        req,
                        frontend_digest,
                        ServiceOutcomeKind::Refused,
                        InvalidationReason::OwnerMismatch,
                        "query.body-key-failed",
                        err.to_string(),
                    ));
                }
            };
            let app = applied_by_name.get(fn_fact.name.as_str()).copied();
            let sig_hit = app.map(|a| a.sig_hit).unwrap_or(false);
            let body_hit = app.map(|a| a.body_hit).unwrap_or(false);

            let owner_reason = if body_hit {
                if seeded_from_disk.contains(&fn_fact.name) {
                    InvalidationReason::RestoredHit
                } else {
                    InvalidationReason::Hit
                }
            } else {
                any_recomputed = true;
                if let Some(gr) = global_reason {
                    gr
                } else if let Some((prev_fp, prev_negs)) =
                    self.observed_negatives.get(&fn_fact.name)
                {
                    if prev_fp != catalog.candidates_fp()
                        && prev_negs
                            .iter()
                            .any(|n| n.domain == "fn" && catalog.get(&n.name).is_some())
                    {
                        InvalidationReason::NegativeFlipped
                    } else {
                        classify_pre_audit(pre_audit.get(&fn_fact.name).copied())
                    }
                } else {
                    classify_pre_audit(pre_audit.get(&fn_fact.name).copied())
                }
            };
            if !body_hit {
                summary_reason = owner_reason;
            } else if !any_recomputed && owner_reason == InvalidationReason::RestoredHit {
                summary_reason = InvalidationReason::RestoredHit;
            }

            let pos_reads: Vec<(String, String)> = sig_deps
                .iter()
                .map(|(n, v)| (n.clone(), v.as_str().to_string()))
                .collect();
            let bkey = bound_query_key(&key, &frontend_digest);
            owner_records.push(OwnerFactRecord {
                owner: fn_fact.name.clone(),
                logical_id: facts.logical.as_str().to_string(),
                sig_version: key.sig_version.as_str().to_string(),
                body_version: facts.body_version.as_str().to_string(),
                bound_query_key: bkey,
                sig_hit,
                body_hit,
                invalidation: owner_reason,
                positive_reads: pos_reads.clone(),
                negative_reads: facts
                    .negatives
                    .iter()
                    .map(ServiceNegativeRead::from)
                    .collect(),
                expr_fact_count: facts.nodes.len(),
                binding_fact_count: facts.bindings.len(),
                author_span: fn_fact.item_span,
                observed_calls: fn_fact.direct_calls.clone(),
                solver_steps: facts.steps,
            });
            pages.insert(fn_fact.name.clone(), (key, facts.clone(), pos_reads));
        }

        // Capture candidate checkpoint, then roll back live session until commit!
        let candidate_checkpoint = self.session.cache_checkpoint();
        let candidate_counters = self.session.counters();
        self.session.restore_cache(saved_checkpoint);

        if !seeded_from_disk.is_empty() {
            let disk_hits = owner_records
                .iter()
                .filter(|r| r.invalidation == InvalidationReason::RestoredHit)
                .count() as u64;
            self.restored_hits += disk_hits;
        }

        let response = QueryServiceResponse {
            schema: QUERY_SERVICE_SCHEMA.to_string(),
            version: QUERY_SERVICE_VERSION,
            diagnostic_schema: ALIGNED_DIAGNOSTIC_SCHEMA.to_string(),
            request_id: req.request_id.clone(),
            generation: req.generation,
            snapshot_sha256: req.source_sha256.clone(),
            frontend_identity_digest: frontend_digest.clone(),
            outcome: ServiceOutcomeKind::Facts,
            publish_intent: ServicePublishIntent::PublishCleanFacts,
            invalidation_summary: summary_reason,
            owners: owner_records,
            diagnostics: Vec::new(),
            error_code: None,
            error_message: None,
            counters: self.counters_from(candidate_counters),
            grants_execution_permit: false,
            ct_executed: false,
        };

        Ok(PreparedQueryCandidate {
            base_generation,
            request_generation: req.generation,
            frontend_digest,
            capabilities: caps,
            candidates_fp: catalog.candidates_fp().to_string(),
            response,
            product,
            pages,
            session_checkpoint: candidate_checkpoint,
            session_counters: candidate_counters,
        })
    }

    /// Two-phase Phase 2: revalidate cancel flag & base generation, persist
    /// pages to `ManagedStore` (if configured), and atomically publish into
    /// `last_good`. Any cancellation or late arrival leaves `last_good` and
    /// disk untouched.
    pub fn commit_prepared(
        &mut self,
        candidate: PreparedQueryCandidate,
        cancel: Option<&AtomicBool>,
    ) -> (QueryServiceResponse, Option<ProductCompile>) {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            self.cancellations += 1;
            let mut resp = candidate.response;
            resp.outcome = ServiceOutcomeKind::Refused;
            resp.publish_intent = ServicePublishIntent::RetainLastGood;
            resp.invalidation_summary = InvalidationReason::Cancelled;
            resp.owners.clear();
            resp.error_code = Some("query.cancelled".to_string());
            resp.error_message = Some("prepared candidate cancelled before commit".to_string());
            resp.counters = self.counters();
            return (resp, None);
        }
        if candidate.base_generation != self.last_published_generation
            || candidate.request_generation < self.last_published_generation
        {
            self.stale_drops += 1;
            let mut resp = candidate.response;
            resp.outcome = ServiceOutcomeKind::Refused;
            resp.publish_intent = ServicePublishIntent::RetainLastGood;
            resp.invalidation_summary = InvalidationReason::StaleGeneration;
            resp.owners.clear();
            resp.error_code = Some("query.stale-generation".to_string());
            resp.error_message = Some(format!(
                "late candidate (base={}, req={}) rejected at published generation {}",
                candidate.base_generation,
                candidate.request_generation,
                self.last_published_generation
            ));
            resp.counters = self.counters();
            return (resp, None);
        }

        // Persist S934 pages + reopen manifest if a store is configured.
        if let Some(sink) = &mut self.sink {
            use crate::host::PageSink as _;
            let mut persisted_owners = Vec::with_capacity(candidate.pages.len());
            for owner_rec in &candidate.response.owners {
                if let Some((key, facts, pos_reads)) = candidate.pages.get(&owner_rec.owner) {
                    let artifact_id = match sink.put(key, facts) {
                        Ok(id) => id,
                        Err(err) => {
                            self.rejections += 1;
                            let mut resp = candidate.response;
                            resp.outcome = ServiceOutcomeKind::Refused;
                            resp.publish_intent = ServicePublishIntent::RetainLastGood;
                            resp.invalidation_summary = InvalidationReason::CorruptStore;
                            resp.owners.clear();
                            resp.error_code = Some("query.store-put-failed".to_string());
                            resp.error_message = Some(err);
                            resp.counters = self.counters();
                            return (resp, None);
                        }
                    };
                    persisted_owners.push(PersistedOwnerEntry {
                        owner: owner_rec.owner.clone(),
                        logical_id: owner_rec.logical_id.clone(),
                        sig_version: owner_rec.sig_version.clone(),
                        body_version: owner_rec.body_version.clone(),
                        canonical_key: key.canonical(),
                        bound_query_key: owner_rec.bound_query_key.clone(),
                        artifact_id,
                        positive_reads: pos_reads.clone(),
                        negative_reads: owner_rec.negative_reads.clone(),
                    });
                }
            }
            let manifest = PersistedReopenManifest {
                schema: SERVICE_REOPEN_SCHEMA.to_string(),
                version: SERVICE_REOPEN_VERSION,
                package: self.package.clone(),
                module: self.module.clone(),
                frontend_identity_digest: candidate.frontend_digest.clone(),
                capabilities: candidate.capabilities.clone(),
                source_sha256: candidate.response.snapshot_sha256.clone(),
                candidates_fp: candidate.candidates_fp.clone(),
                generation: candidate.request_generation,
                owners: persisted_owners,
            };
            if let Err(err) = self.write_reopen_manifest(&manifest) {
                self.rejections += 1;
                let mut resp = candidate.response;
                resp.outcome = ServiceOutcomeKind::Refused;
                resp.publish_intent = ServicePublishIntent::RetainLastGood;
                resp.invalidation_summary = InvalidationReason::CorruptStore;
                resp.owners.clear();
                resp.error_code = Some("query.store-manifest-failed".to_string());
                resp.error_message = Some(err);
                resp.counters = self.counters();
                return (resp, None);
            }
        }

        // Atomic publish into live session and `last_good`.
        self.session.restore_cache(candidate.session_checkpoint);
        self.active_frontend_digest = Some(candidate.frontend_digest.clone());
        self.active_capabilities = Some(candidate.capabilities.clone());
        self.last_published_generation = candidate.request_generation;
        self.observed_negatives.clear();

        let mut final_resp = candidate.response;
        final_resp.counters = self.counters_from(candidate.session_counters);
        let page_map: BTreeMap<String, InferBodyFacts> = candidate
            .pages
            .into_iter()
            .map(|(k, (_, f, _))| (k, f))
            .collect();
        self.last_good = Some(LastGoodState {
            response: final_resp.clone(),
            pages: page_map,
        });
        (final_resp, Some(candidate.product))
    }

    /// Single-step convenience entry: prepare + commit against the real
    /// `compile_scalar_product` path.
    pub fn execute_scalar_product(
        &mut self,
        req: &QueryServiceRequest,
        cancel: Option<Arc<AtomicBool>>,
    ) -> (QueryServiceResponse, Option<ProductCompile>) {
        match self.prepare_scalar_product(req, cancel.clone()) {
            Ok(candidate) => self.commit_prepared(candidate, cancel.as_deref()),
            Err(resp) => (resp, None),
        }
    }

    /// Verify persisted `S934` page layer constant (helper for consumers).
    pub fn persisted_layer_id() -> &'static str {
        SQ_LAYER
    }
}

fn classify_pre_audit(reason: Option<&'static str>) -> InvalidationReason {
    match reason {
        None => InvalidationReason::Cold,
        Some("ok") => InvalidationReason::Hit,
        Some("body-changed") => InvalidationReason::BodyChanged,
        Some("signature-changed") => InvalidationReason::SignatureChanged,
        Some("dep-changed") => InvalidationReason::PositiveDepChanged,
        Some("negative-flipped") => InvalidationReason::NegativeFlipped,
        Some(_) => InvalidationReason::BodyChanged,
    }
}

fn find_enclosing_owner(
    functions: &[FrontendFunctionFact],
    start: u64,
    end: u64,
) -> Option<String> {
    functions
        .iter()
        .find(|f| start >= f.item_span.start && end <= f.item_span.end)
        .map(|f| f.name.clone())
}

/// Validate author byte spans and call-site slices reported by F/T against
/// `source_text` BEFORE entering the binder/solver.
fn validate_frontend_source_facts(
    source_text: &str,
    facts: &FrontendSourceFacts,
) -> Result<(), String> {
    if facts.row_count == 0 && !facts.functions.is_empty() {
        return Err("frontend_facts has functions but row_count == 0".into());
    }
    let mut seen_fns = BTreeSet::new();
    for f in &facts.functions {
        if f.name.is_empty() {
            return Err("frontend_facts function has empty name".into());
        }
        if !seen_fns.insert(f.name.clone()) {
            return Err(format!("duplicate function `{}` in frontend_facts", f.name));
        }
        if f.item_span.slice(source_text).is_none() {
            return Err(format!(
                "function `{}` item_span {}..{} is invalid in source",
                f.name, f.item_span.start, f.item_span.end
            ));
        }
        let Some(name_slice) = f.name_span.slice(source_text) else {
            return Err(format!(
                "function `{}` name_span {}..{} is invalid in source",
                f.name, f.name_span.start, f.name_span.end
            ));
        };
        if name_slice != f.name {
            return Err(format!(
                "function `{}` name_span slice `{name_slice}` disagrees with reported name",
                f.name
            ));
        }
        if f.body_span.slice(source_text).is_none() {
            return Err(format!(
                "function `{}` body_span {}..{} is invalid in source",
                f.name, f.body_span.start, f.body_span.end
            ));
        }
        for call in &f.direct_calls {
            if call.call_span.slice(source_text).is_none() {
                return Err(format!(
                    "function `{}` call `{}` has invalid call_span {}..{}",
                    f.name, call.callee, call.call_span.start, call.call_span.end
                ));
            }
            let Some(callee_slice) = call.callee_span.slice(source_text) else {
                return Err(format!(
                    "function `{}` call `{}` has invalid callee_span {}..{}",
                    f.name, call.callee, call.callee_span.start, call.callee_span.end
                ));
            };
            if callee_slice != call.callee {
                return Err(format!(
                    "function `{}` call target `{}` disagrees with author source slice `{callee_slice}` at {}..{}",
                    f.name, call.callee, call.callee_span.start, call.callee_span.end
                ));
            }
            if call.call_span.start < f.body_span.start || call.call_span.end > f.body_span.end {
                return Err(format!(
                    "function `{}` call `{}` span {}..{} falls outside body_span {}..{}",
                    f.name,
                    call.callee,
                    call.call_span.start,
                    call.call_span.end,
                    f.body_span.start,
                    f.body_span.end
                ));
            }
        }
    }
    Ok(())
}

/// Cross-check the parsed Rust AST free-function list against real F/T
/// `FrontendSourceFacts` (proving F/T facts match the exact declaration set
/// and author spans).
fn cross_check_program_against_frontend_facts(
    program: &Program,
    facts: &FrontendSourceFacts,
) -> Result<(), String> {
    let mut ast_fns: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for item in &program.items {
        if let Item::Fn(f) = item {
            ast_fns.insert(
                f.name.name.clone(),
                (f.name.span.start as u64, f.name.span.end as u64),
            );
        }
    }
    if ast_fns.len() != facts.functions.len() {
        return Err(format!(
            "frontend_facts declared {} function(s), source has {}",
            facts.functions.len(),
            ast_fns.len()
        ));
    }
    for f in &facts.functions {
        let Some(&(start, end)) = ast_fns.get(&f.name) else {
            return Err(format!(
                "frontend_facts function `{}` missing from parsed module",
                f.name
            ));
        };
        if f.name_span.start != start || f.name_span.end != end {
            return Err(format!(
                "frontend_facts function `{}` name_span {}..{} != parsed {}..{}",
                f.name, f.name_span.start, f.name_span.end, start, end
            ));
        }
    }
    Ok(())
}

/// Cross-check F/T direct call targets against the solver's real `sig_reads`
/// (positive dependencies) and `negatives`. A single swapped same-shape call
/// target (e.g. `b` swapped to `c`) is caught and refused here as well as in
/// author-span validation.
fn cross_check_calls_against_facts(
    fn_fact: &FrontendFunctionFact,
    facts: &InferBodyFacts,
    catalog: &crate::catalog::SignatureCatalog,
) -> Result<(), String> {
    let ft_resolved_calls: BTreeSet<&str> = fn_fact
        .direct_calls
        .iter()
        .map(|c| c.callee.as_str())
        .filter(|name| catalog.get(name).is_some())
        .collect();
    let solved_reads: BTreeSet<&str> = facts.sig_reads.iter().map(|s| s.as_str()).collect();
    for callee in &ft_resolved_calls {
        if !solved_reads.contains(callee) {
            return Err(format!(
                "function `{}`: F/T observed call to `{callee}` absent from solver sig_reads {:?}",
                fn_fact.name, facts.sig_reads
            ));
        }
    }
    for read in &solved_reads {
        if *read != fn_fact.name && !ft_resolved_calls.contains(read) {
            return Err(format!(
                "function `{}`: solver read `{read}` absent from F/T direct_calls {:?}",
                fn_fact.name, ft_resolved_calls
            ));
        }
    }
    Ok(())
}

/// Helper to build a synthetic `QueryError` description (keeps `ProduceError`
/// and `walk_body` linkages checked).
#[allow(dead_code)]
fn _assert_types_reachable(_: &ProduceError, _: &QueryError) {
    let _ = walk_body;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_store_dir(tag: &str) -> PathBuf {
        let base = std::env::var_os("AUTO_PLAN_ARTIFACTS")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!(
            "sq-service-{tag}-{}-{}",
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir temp store");
        dir
    }

    fn sample_frontend(config: &str, layer: &str) -> FrontendIdentityBinding {
        FrontendIdentityBinding {
            config: config.to_string(),
            profile: if config == "aac" { "aac" } else { "auto" }.to_string(),
            layer: layer.to_string(),
            frontend_id: "generated-auto-av".to_string(),
            grammar_name: format!("auto-source/{config}"),
            grammar_id: format!("gid-{config}-0001"),
            source_hash: format!("sh-{config}-0001"),
            domain_map_hash: format!("dmh-{config}-0001"),
            modules_digest: format!("md-{config}-0001"),
            contract_version: 2,
            codec_version: 6,
        }
    }

    fn extract_unit_facts(src: &str, layer: &str) -> FrontendSourceFacts {
        let program = parse_program_with(src, SourceProfile::Scalar).expect("parse");
        let mut functions = Vec::new();
        for item in &program.items {
            if let Item::Fn(f) = item {
                let mut calls = Vec::new();
                collect_calls_in_block(&f.body, src, &mut calls);
                functions.push(FrontendFunctionFact {
                    name: f.name.name.clone(),
                    item_span: ServiceByteSpan {
                        start: f.span.start as u64,
                        end: f.span.end as u64,
                    },
                    name_span: ServiceByteSpan {
                        start: f.name.span.start as u64,
                        end: f.name.span.end as u64,
                    },
                    body_span: ServiceByteSpan {
                        start: f.body.span.start as u64,
                        end: f.body.span.end as u64,
                    },
                    param_names: f.params.iter().map(|p| p.name.name.clone()).collect(),
                    direct_calls: calls,
                });
            }
        }
        FrontendSourceFacts {
            layer: layer.to_string(),
            source_sha256: sha256_hex(src.as_bytes()),
            row_count: functions.len() * 6,
            functions,
            syntax_diagnostics: Vec::new(),
        }
    }

    fn collect_calls_in_block(
        block: &ace_core::source::ast::Block,
        src: &str,
        out: &mut Vec<FrontendCallFact>,
    ) {
        use ace_core::source::ast::{Expr, ExprKind, Stmt};
        fn visit_expr(e: &Expr, src: &str, out: &mut Vec<FrontendCallFact>) {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    let call_slice = &src[e.span.start..e.span.end];
                    let rel = call_slice.find(callee.name.as_str()).unwrap_or(0);
                    let c_start = (e.span.start + rel) as u64;
                    let c_end = c_start + callee.name.len() as u64;
                    out.push(FrontendCallFact {
                        callee: callee.name.clone(),
                        call_span: ServiceByteSpan {
                            start: e.span.start as u64,
                            end: e.span.end as u64,
                        },
                        callee_span: ServiceByteSpan {
                            start: c_start,
                            end: c_end,
                        },
                    });
                    for a in args {
                        match a {
                            ace_core::source::ast::Arg::Pos(e)
                            | ace_core::source::ast::Arg::MovePos(e)
                            | ace_core::source::ast::Arg::Named { value: e, .. } => {
                                visit_expr(e, src, out);
                            }
                        }
                    }
                }
                ExprKind::Binary { lhs, rhs, .. } => {
                    visit_expr(lhs, src, out);
                    visit_expr(rhs, src, out);
                }
                ExprKind::Unary { operand, .. } => visit_expr(operand, src, out),
                _ => {}
            }
        }
        for stmt in &block.stmts {
            match stmt {
                Stmt::Return { value, .. }
                | Stmt::Let { value, .. }
                | Stmt::Assign { value, .. }
                | Stmt::ExprStmt { value, .. } => visit_expr(value, src, out),
                Stmt::If {
                    cond, then, els, ..
                } => {
                    visit_expr(cond, src, out);
                    collect_calls_in_block(then, src, out);
                    if let Some(el) = els {
                        collect_calls_in_block(el, src, out);
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn service_body_edit_keeps_caller_warm_and_forbids_ct_and_permits() {
        let src3 =
            "fn b() int { return 3 }\nfn a() int { return b() }\nfn main() int { return a() }";
        let src4 =
            "fn b() int { return 4 }\nfn a() int { return b() }\nfn main() int { return a() }";
        let fe = sample_frontend("aac", "F");
        let mut svc = QueryService::new("app", "main");

        let req1 = QueryServiceRequest::module_facts(
            "req-1",
            1,
            "app",
            "main",
            "main.at",
            1,
            src3,
            fe.clone(),
            extract_unit_facts(src3, "F"),
            vec![],
        );
        let (r1, p1) = svc.execute_scalar_product(&req1, None);
        assert_eq!(r1.outcome, ServiceOutcomeKind::Facts);
        assert!(p1.is_some());
        assert!(!r1.grants_execution_permit);
        assert!(!r1.ct_executed);
        assert_eq!(r1.counters.solver_runs, 3);
        assert_eq!(r1.diagnostic_schema, ALIGNED_DIAGNOSTIC_SCHEMA);

        // JSON wire roundtrip (no Rust AST layout).
        let json = serde_json::to_vec(&r1).expect("encode response");
        let decoded: QueryServiceResponse = serde_json::from_slice(&json).expect("decode response");
        assert_eq!(decoded, r1);

        // Body-only edit of b: only b re-solves, a stays warm HIT.
        let req2 = QueryServiceRequest::module_facts(
            "req-2",
            2,
            "app",
            "main",
            "main.at",
            2,
            src4,
            fe.clone(),
            extract_unit_facts(src4, "F"),
            vec![],
        );
        let (r2, p2) = svc.execute_scalar_product(&req2, None);
        assert_eq!(r2.outcome, ServiceOutcomeKind::Facts);
        assert!(p2.is_some());
        assert_eq!(r2.counters.solver_runs, 4);
        let b_rec = r2.owners.iter().find(|o| o.owner == "b").unwrap();
        let a_rec = r2.owners.iter().find(|o| o.owner == "a").unwrap();
        assert_eq!(b_rec.invalidation, InvalidationReason::BodyChanged);
        assert!(!b_rec.body_hit);
        assert!(a_rec.sig_hit && a_rec.body_hit);
        assert_eq!(a_rec.invalidation, InvalidationReason::Hit);

        // CT capability is forbidden at query service boundary.
        let ct_req = QueryServiceRequest::module_facts(
            "req-ct",
            3,
            "app",
            "main",
            "main.at",
            2,
            src4,
            fe,
            extract_unit_facts(src4, "F"),
            vec![ace_core::source::cst::CT_CAPABILITY.to_string()],
        );
        let (r_ct, p_ct) = svc.execute_scalar_product(&ct_req, None);
        assert_eq!(r_ct.outcome, ServiceOutcomeKind::Unsupported);
        assert!(p_ct.is_none());
        assert!(!r_ct.ct_executed && !r_ct.grants_execution_permit);
        assert_eq!(
            r_ct.error_code.as_deref(),
            Some("query.ct-execution-forbidden")
        );
    }

    #[test]
    fn service_single_swap_call_target_refused_and_cancel_late_preserves_last_good() {
        let src = "fn b() int { return 3 }\nfn c() int { return 9 }\nfn a() int { return b() }\nfn main() int { return a() }";
        let fe = sample_frontend("auto-plain", "F");
        let mut svc = QueryService::new("app", "main");

        let req1 = QueryServiceRequest::module_facts(
            "req-ok",
            1,
            "app",
            "main",
            "main.at",
            1,
            src,
            fe.clone(),
            extract_unit_facts(src, "F"),
            vec![],
        );
        let (r1, p1) = svc.execute_scalar_product(&req1, None);
        assert_eq!(r1.outcome, ServiceOutcomeKind::Facts);
        assert!(p1.is_some());

        // Tamper F/T facts: swap a's call target "b" -> "c" (same signature!).
        let mut tampered_facts = extract_unit_facts(src, "F");
        for f in &mut tampered_facts.functions {
            if f.name == "a" {
                f.direct_calls[0].callee = "c".to_string();
            }
        }
        let req_bad = QueryServiceRequest::module_facts(
            "req-tamper",
            2,
            "app",
            "main",
            "main.at",
            1,
            src,
            fe.clone(),
            tampered_facts,
            vec![],
        );
        let (r_bad, p_bad) = svc.execute_scalar_product(&req_bad, None);
        assert_eq!(r_bad.outcome, ServiceOutcomeKind::Refused);
        assert!(p_bad.is_none());
        assert_eq!(
            r_bad.error_code.as_deref(),
            Some("query.frontend-fact-mismatch")
        );
        assert_eq!(svc.last_good().unwrap().generation, 1);

        // Prepare candidate at base gen=1, cancel it before commit.
        let src2 = src.replace('3', "4");
        let req_cancel = QueryServiceRequest::module_facts(
            "req-cancel",
            2,
            "app",
            "main",
            "main.at",
            2,
            &src2,
            fe.clone(),
            extract_unit_facts(&src2, "F"),
            vec![],
        );
        let cand_cancel = svc
            .prepare_scalar_product(&req_cancel, None)
            .expect("prepare");
        let flag = AtomicBool::new(true);
        let (r_can, p_can) = svc.commit_prepared(cand_cancel, Some(&flag));
        assert_eq!(r_can.outcome, ServiceOutcomeKind::Refused);
        assert_eq!(r_can.invalidation_summary, InvalidationReason::Cancelled);
        assert!(p_can.is_none());
        assert_eq!(svc.last_good().unwrap().generation, 1);

        // Interleaved late arrival: prepare A at base=1, commit B at gen=2, then late A fails.
        let cand_late = svc
            .prepare_scalar_product(&req_cancel, None)
            .expect("prepare late");
        let src3 = src.replace('3', "7");
        let req_win = QueryServiceRequest::module_facts(
            "req-win",
            2,
            "app",
            "main",
            "main.at",
            3,
            &src3,
            fe,
            extract_unit_facts(&src3, "F"),
            vec![],
        );
        let (r_win, p_win) = svc.execute_scalar_product(&req_win, None);
        assert_eq!(r_win.outcome, ServiceOutcomeKind::Facts);
        assert!(p_win.is_some());
        assert_eq!(svc.last_published_generation(), 2);

        let (r_late, p_late) = svc.commit_prepared(cand_late, None);
        assert_eq!(r_late.outcome, ServiceOutcomeKind::Refused);
        assert_eq!(
            r_late.invalidation_summary,
            InvalidationReason::StaleGeneration
        );
        assert!(p_late.is_none());
        assert_eq!(svc.last_good().unwrap().request_id, "req-win");
    }

    #[test]
    fn service_persisted_reopen_hits_and_rejects_identity_or_cap_change() {
        let dir = temp_store_dir("reopen");
        let src =
            "fn b() int { return 3 }\nfn a() int { return b() }\nfn main() int { return a() }";
        let fe_aac = sample_frontend("aac", "T");
        let fe_plain = sample_frontend("auto-plain", "T");

        {
            let mut svc = QueryService::open_persisted("app", "main", &dir, "p1477").expect("open");
            let req = QueryServiceRequest::module_facts(
                "seed",
                1,
                "app",
                "main",
                "main.at",
                1,
                src,
                fe_aac.clone(),
                extract_unit_facts(src, "T"),
                vec![],
            );
            let (resp, prod) = svc.execute_scalar_product(&req, None);
            assert_eq!(resp.outcome, ServiceOutcomeKind::Facts);
            assert!(prod.is_some());
            assert_eq!(resp.counters.solver_runs, 3);
        }

        // Reopen with identical request -> 0 solver runs, 3 restored hits.
        let mut reopened =
            QueryService::open_persisted("app", "main", &dir, "p1477").expect("reopen");
        let req_same = QueryServiceRequest::module_facts(
            "reopen-same",
            2,
            "app",
            "main",
            "main.at",
            1,
            src,
            fe_aac.clone(),
            extract_unit_facts(src, "T"),
            vec![],
        );
        let (r_same, p_same) = reopened.reopen_read_only(&req_same);
        assert_eq!(r_same.outcome, ServiceOutcomeKind::Facts);
        assert!(p_same.is_some());
        assert_eq!(r_same.counters.solver_runs, 0);
        assert_eq!(r_same.counters.restored_hits, 3);
        assert_eq!(r_same.invalidation_summary, InvalidationReason::RestoredHit);

        // Reopen with switched frontend identity -> refused.
        let req_fe = QueryServiceRequest::module_facts(
            "reopen-fe",
            3,
            "app",
            "main",
            "main.at",
            1,
            src,
            fe_plain,
            extract_unit_facts(src, "T"),
            vec![],
        );
        let (r_fe, p_fe) = reopened.reopen_read_only(&req_fe);
        assert_eq!(r_fe.outcome, ServiceOutcomeKind::Refused);
        assert!(p_fe.is_none());
        assert_eq!(
            r_fe.invalidation_summary,
            InvalidationReason::FrontendIdentityChanged
        );

        // Reopen with changed capabilities -> refused.
        let req_caps = QueryServiceRequest::module_facts(
            "reopen-caps",
            4,
            "app",
            "main",
            "main.at",
            1,
            src,
            fe_aac,
            extract_unit_facts(src, "T"),
            vec!["ac.runtime.text.v1".to_string()],
        );
        let (r_caps, p_caps) = reopened.reopen_read_only(&req_caps);
        assert_eq!(r_caps.outcome, ServiceOutcomeKind::Refused);
        assert!(p_caps.is_none());
        assert_eq!(
            r_caps.invalidation_summary,
            InvalidationReason::CapabilitiesChanged
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
