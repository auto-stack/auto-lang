//! PLAN-1476 (M6 B3): Production in-process Rust <-> Auto service admission,
//! linking, transactional dispatch, non-scalar global ownership, and graceful
//! shutdown over `ace-av-core` (`ProgramSnapshot` / `StrArena` / `StrHandle`).
//!
//! Architectural boundaries:
//!   * Consumes neutral value/ownership/expectation/error types from
//!     `auto_host_runtime::inprocess_contract` and ten-axis execution authority
//!     from `auto_host_runtime::service_authority` (PLAN-1478) + connection
//!     invalidation from `auto_host_runtime::service_session` (PLAN-1475).
//!   * NEVER exposes `ProgramSnapshot`, `AvValue`, raw pointers, or Rust
//!     container layouts across its public API.
//!   * Verifies BEFORE dispatch and RE-VERIFIES BEFORE commit:
//!     publisher identity, source/config digest, issued request, ABC BLAKE3,
//!     decoded module owner, export signatures, global slot types/mutability,
//!     init functions, check-only payload rejection, and live 1478 permit.
//!   * Spawns ZERO external processes during linking or in-process dispatch.

use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use ace_av_core::contract::{ExecOutcome, StrHandle, Value as AvValue};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::{FnSig, MirGlobal, MirInstr, MirModule, MirType, OwnerScope};
use ace_av_core::owned_text::StrArena;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::span_map::SpanSegments;
use ace_av_core::{CancelFlag, EntryArg, ExecLimits};
use auto_host_runtime::inprocess_contract::{
    blake3_hex, ArtifactPayloadKind, BorrowViewToken, DispatchBudget, DispatchOutcome, DropRecord,
    ExportFnSpec, GlobalSlotSpec, InProcessError, InProcessErrorStage, InProcessServiceMetrics,
    InitSpec, InstanceTicket, OwnedServiceStr, OwnedServiceValue, OwnedStrBacking, OwnershipLedger,
    PublishedServiceArtifact, PublisherIdentity, ResultTransferPolicy, ScopedStrView, ServiceArg,
    ServiceValue, ServiceValueType, TrustedServiceExpectation,
};
use auto_host_runtime::service_authority::{
    HostAuthorityRegistry, PermitOperation, PermitVerifyTarget, ServiceExecPermit,
};
use auto_host_runtime::service_session::is_hex64;

static NEXT_SERVICE_ID: AtomicU64 = AtomicU64::new(1);

// ---------------------------------------------------------------------------
// Private AV runtime backing for zero-copy OwnedServiceStr transfer
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct AvStrBacking {
    handle: StrHandle,
}

impl OwnedStrBacking for AvStrBacking {
    fn as_bytes(&self) -> &[u8] {
        self.handle.bytes()
    }

    fn byte_addr(&self) -> usize {
        self.handle.bytes().as_ptr() as usize
    }
}

// ---------------------------------------------------------------------------
// Admitted unit (verified, split, and re-admitted; zero AV types exposed)
// ---------------------------------------------------------------------------

/// Verified and pre-admitted executable call unit produced by
/// [`InProcessServiceHost::admit_artifact`].
///
/// Can instantiate multiple completely isolated instances sharing immutable
/// `Arc<FunctionCode>` units while owning separate global cell tables.
#[derive(Debug, Clone)]
pub struct AdmittedServiceUnit {
    abc_blake3: String,
    source_snapshot_hash: String,
    config_id: String,
    request_id: String,
    generation: u64,
    module_owner: String,
    publisher: PublisherIdentity,
    entry_def_id: String,
    init_names: Vec<String>,
    globals: Vec<GlobalSlotSpec>,
    exports: BTreeMap<String, ExportFnSpec>,
    producer_mir: Arc<MirModule>,
    codes: Arc<Vec<Arc<FunctionCode>>>,
}

impl AdmittedServiceUnit {
    pub fn abc_blake3(&self) -> &str {
        &self.abc_blake3
    }

    pub fn source_snapshot_hash(&self) -> &str {
        &self.source_snapshot_hash
    }

    pub fn config_id(&self) -> &str {
        &self.config_id
    }

    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn module_owner(&self) -> &str {
        &self.module_owner
    }

    pub fn publisher(&self) -> &PublisherIdentity {
        &self.publisher
    }

    pub fn globals(&self) -> &[GlobalSlotSpec] {
        &self.globals
    }

    pub fn export(&self, name: &str) -> Option<&ExportFnSpec> {
        self.exports.get(name)
    }

    pub fn export_names(&self) -> Vec<&str> {
        self.exports.keys().map(String::as_str).collect()
    }
}

// ---------------------------------------------------------------------------
// Live instance & host state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostState {
    Active,
    ShuttingDown,
    Closed,
}

#[derive(Debug)]
struct LiveInstance {
    instance_id: String,
    instance_epoch: u64,
    unit: AdmittedServiceUnit,
    snapshot: ProgramSnapshot,
    dispatch_count: Cell<u64>,
}

#[derive(Debug, Clone)]
struct ActiveViewEntry {
    token: BorrowViewToken,
    /// Snapshot of bytes accessible while the borrow scope is live.
    /// Revoked & removed the instant the borrow scope exits.
    bytes: Vec<u8>,
}

struct CallLeaseGuard<'a> {
    host: &'a InProcessServiceHost,
    instance_id: String,
}

impl Drop for CallLeaseGuard<'_> {
    fn drop(&mut self) {
        self.host
            .active_instance_calls
            .borrow_mut()
            .remove(&self.instance_id);
        let prev = self.host.in_flight_calls.get();
        self.host.in_flight_calls.set(prev.saturating_sub(1));
    }
}

struct ScopedViewGuard<'a> {
    host: &'a InProcessServiceHost,
    view_id: u64,
}

impl Drop for ScopedViewGuard<'_> {
    fn drop(&mut self) {
        self.host.active_views.borrow_mut().remove(&self.view_id);
        self.host.expired_views.borrow_mut().insert(self.view_id);
        self.host.ledger.record_view_exit();
    }
}

/// Production synchronous in-process Rust <-> Auto execution host.
pub struct InProcessServiceHost {
    service_id: u64,
    state: Cell<HostState>,
    next_epoch: Cell<u64>,
    in_flight_calls: Cell<usize>,
    active_instance_calls: RefCell<BTreeSet<String>>,
    instances: RefCell<BTreeMap<String, Rc<LiveInstance>>>,
    active_views: RefCell<BTreeMap<u64, ActiveViewEntry>>,
    expired_views: RefCell<BTreeSet<u64>>,
    arenas: RefCell<Vec<StrArena>>,
    ledger: Arc<OwnershipLedger>,
    check_ops: Cell<u64>,
    inprocess_dispatches: Cell<u64>,
    rejected_pre_dispatch: Cell<u64>,
    rejected_pre_commit: Cell<u64>,
    rolled_back_updates: Cell<u64>,
    last_av_execution_seq: Cell<u64>,
}

impl Default for InProcessServiceHost {
    fn default() -> Self {
        Self::new()
    }
}

impl InProcessServiceHost {
    pub fn new() -> Self {
        Self {
            service_id: NEXT_SERVICE_ID.fetch_add(1, Ordering::Relaxed),
            state: Cell::new(HostState::Active),
            next_epoch: Cell::new(0),
            in_flight_calls: Cell::new(0),
            active_instance_calls: RefCell::new(BTreeSet::new()),
            instances: RefCell::new(BTreeMap::new()),
            active_views: RefCell::new(BTreeMap::new()),
            expired_views: RefCell::new(BTreeSet::new()),
            arenas: RefCell::new(Vec::new()),
            ledger: OwnershipLedger::new(),
            check_ops: Cell::new(0),
            inprocess_dispatches: Cell::new(0),
            rejected_pre_dispatch: Cell::new(0),
            rejected_pre_commit: Cell::new(0),
            rolled_back_updates: Cell::new(0),
            last_av_execution_seq: Cell::new(0),
        }
    }

    pub fn service_id(&self) -> u64 {
        self.service_id
    }

    pub fn is_closed(&self) -> bool {
        self.state.get() != HostState::Active
    }

    /// Record a completed pre-check / validation operation separately from
    /// in-process execution dispatches (W4 check vs exec accounting).
    pub fn record_check_op(&self) {
        self.check_ops.set(self.check_ops.get() + 1);
    }

    pub fn drop_records(&self) -> Vec<DropRecord> {
        self.ledger.drop_records()
    }

    pub fn metrics(&self) -> InProcessServiceMetrics {
        InProcessServiceMetrics {
            check_ops: self.check_ops.get(),
            inprocess_dispatches: self.inprocess_dispatches.get(),
            rejected_pre_dispatch: self.rejected_pre_dispatch.get(),
            rejected_pre_commit: self.rejected_pre_commit.get(),
            rolled_back_updates: self.rolled_back_updates.get(),
            external_process_spawns: 0,
            live_instances: self.instances.borrow().len(),
            active_call_leases: self.in_flight_calls.get(),
            active_views: self.ledger.active_views(),
            total_views_minted: self.ledger.total_views_minted(),
            total_transfers: self.ledger.total_transfers(),
            total_copies: self.ledger.total_copies(),
            total_drops: self.ledger.total_drops(),
            live_owned_bytes: self.ledger.live_owned_bytes(),
            last_av_execution_seq: self.last_av_execution_seq.get(),
        }
    }

    /// Real AV `StrArena` statistics across all executions on this host:
    /// `(total_allocs, total_frees, live_buffers)`.
    pub fn av_arena_stats(&self) -> (usize, usize, usize) {
        let arenas = self.arenas.borrow();
        let allocs = arenas.iter().map(|a| a.alloc_events().len()).sum();
        let frees = arenas.iter().map(|a| a.free_events().len()).sum();
        let live = arenas.iter().map(StrArena::live).sum();
        (allocs, frees, live)
    }

    pub fn live_av_arena_buffers(&self) -> usize {
        self.av_arena_stats().2
    }

    pub fn instance_dispatch_count(&self, instance_id: &str) -> u64 {
        self.instances
            .borrow()
            .get(instance_id)
            .map(|inst| inst.dispatch_count.get())
            .unwrap_or(0)
    }

    /// Admit, verify against trusted expectations, decode, split, re-verify
    /// assembled units, and link-check a published service artifact.
    ///
    /// Rejects check-only artifacts, wrong source/config/request/publisher/
    /// generation/owner/ABC digest, missing/duplicate/out-of-bounds globals,
    /// exports, or inits, and signature/type/mutability mismatches BEFORE any
    /// instance is instantiated or dispatched.
    pub fn admit_artifact(
        &self,
        artifact: &PublishedServiceArtifact,
        expectation: &TrustedServiceExpectation,
    ) -> Result<AdmittedServiceUnit, InProcessError> {
        self.check_ops.set(self.check_ops.get() + 1);
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "cannot admit artifact on a shutting-down or closed service host",
            ));
        }

        // 1. Check-only components without executable payload cannot be instantiated.
        let (abc_bytes, claimed_abc_blake3) = match &artifact.payload {
            ArtifactPayloadKind::CheckOnlyDiagnostics { diag_count } => {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.check-only-no-payload",
                    format!(
                        "check-only component (diag_count={diag_count}) carries no executable ABC payload"
                    ),
                ));
            }
            ArtifactPayloadKind::ExecutableAbc {
                abc_bytes,
                abc_blake3,
            } => (abc_bytes.as_slice(), abc_blake3.as_str()),
        };

        // 2. Validate publisher, source, config, request, generation, and owner.
        artifact
            .publisher
            .validate(InProcessErrorStage::Admission)?;
        expectation
            .expected_publisher
            .validate(InProcessErrorStage::Admission)?;
        if artifact.publisher != expectation.expected_publisher {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.publisher-mismatch",
                format!(
                    "publisher `{}` / `{}` does not match trusted publisher `{}` / `{}`",
                    artifact.publisher.publisher_id,
                    artifact.publisher.compiler_digest,
                    expectation.expected_publisher.publisher_id,
                    expectation.expected_publisher.compiler_digest
                ),
            ));
        }
        if artifact.source_snapshot_hash.trim().is_empty()
            || expectation.expected_source_snapshot_hash.trim().is_empty()
        {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.missing-field",
                "source_snapshot_hash must be non-empty",
            ));
        }
        if artifact.source_snapshot_hash != expectation.expected_source_snapshot_hash {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.source-mismatch",
                format!(
                    "source_snapshot_hash `{}` != expected `{}`",
                    artifact.source_snapshot_hash, expectation.expected_source_snapshot_hash
                ),
            ));
        }
        if artifact.config_id.trim().is_empty() || expectation.expected_config_id.trim().is_empty()
        {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.missing-field",
                "config_id must be non-empty",
            ));
        }
        if artifact.config_id != expectation.expected_config_id {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.config-mismatch",
                format!(
                    "config_id `{}` != expected `{}`",
                    artifact.config_id, expectation.expected_config_id
                ),
            ));
        }
        if artifact.request_id.trim().is_empty()
            || expectation.expected_request_id.trim().is_empty()
        {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.missing-field",
                "request_id must be non-empty",
            ));
        }
        if artifact.request_id != expectation.expected_request_id {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.request-mismatch",
                format!(
                    "request_id `{}` != expected `{}`",
                    artifact.request_id, expectation.expected_request_id
                ),
            ));
        }
        if artifact.generation == 0 || artifact.generation != expectation.expected_generation {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.generation-mismatch",
                format!(
                    "generation {} != expected {}",
                    artifact.generation, expectation.expected_generation
                ),
            ));
        }
        if artifact.module_owner.trim().is_empty()
            || expectation.expected_module_owner.trim().is_empty()
        {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.missing-field",
                "module_owner must be non-empty",
            ));
        }
        if artifact.module_owner != expectation.expected_module_owner {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.owner-mismatch",
                format!(
                    "module_owner `{}` != expected `{}`",
                    artifact.module_owner, expectation.expected_module_owner
                ),
            ));
        }

        // 3. Recompute & verify ABC digest.
        if abc_bytes.is_empty() {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-empty",
                "executable ABC payload is empty",
            ));
        }
        if !is_hex64(claimed_abc_blake3) {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-digest-invalid",
                format!("abc_blake3 `{claimed_abc_blake3}` is not a 64-hex digest"),
            ));
        }
        let actual_abc_blake3 = blake3_hex(abc_bytes);
        if actual_abc_blake3 != claimed_abc_blake3 {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-digest-mismatch",
                format!(
                    "recomputed ABC digest `{actual_abc_blake3}` != claimed `{claimed_abc_blake3}`"
                ),
            ));
        }
        if let Some(expected_abc) = &expectation.expected_abc_blake3 {
            if expected_abc != &actual_abc_blake3 {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.abc-digest-mismatch",
                    format!(
                        "actual ABC digest `{actual_abc_blake3}` != trusted expected `{expected_abc}`"
                    ),
                ));
            }
        }

        // 4. Decode and verify actual ABC bytes against trusted owner scope.
        let decoded = ace_av_core::decode_abc(abc_bytes).map_err(|e| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-decode-failed",
                format!("decode_abc failed: {e:?}"),
            )
        })?;
        if !decoded.module.owner.module.is_empty()
            && decoded.module.owner.module != expectation.expected_module_owner
        {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.owner-mismatch",
                format!(
                    "decoded ABC owner `{}` != trusted expected owner `{}`",
                    decoded.module.owner.module, expectation.expected_module_owner
                ),
            ));
        }
        let expected_schema = schema_for_profile(decoded.profile);
        let owner_scope = OwnerScope {
            schema: expected_schema.into(),
            module: expectation.expected_module_owner.clone(),
        };
        let loaded = ace_av_core::verify_abc(decoded, &owner_scope).map_err(|e| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-verify-failed",
                format!("verify_abc failed: {e:?}"),
            )
        })?;
        let module = loaded.module();

        // 5. Validate global slot declarations (no duplicates, contiguous indices,
        //    supported types, match trusted required_globals).
        let mut sorted_globals = artifact.globals.clone();
        sorted_globals.sort_by_key(|g| g.index);
        let mut seen_global_names = BTreeSet::new();
        let mut seen_global_indices = BTreeSet::new();
        for g in &sorted_globals {
            if g.name.trim().is_empty() {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.missing-field",
                    format!("global slot #{} has empty name", g.index),
                ));
            }
            if !seen_global_indices.insert(g.index) {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-duplicate",
                    format!("duplicate global slot index #{}", g.index),
                ));
            }
            if !seen_global_names.insert(g.name.clone()) {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-duplicate",
                    format!("duplicate global slot name `{}`", g.name),
                ));
            }
        }
        for (expected_idx, g) in sorted_globals.iter().enumerate() {
            if g.index != expected_idx {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-oob",
                    format!(
                        "global slot index #{} is out of contiguous bounds 0..{}",
                        g.index,
                        sorted_globals.len()
                    ),
                ));
            }
        }
        for req in &expectation.required_globals {
            let Some(found) = sorted_globals.get(req.index) else {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-missing",
                    format!("required global `{}` at #{} missing", req.name, req.index),
                ));
            };
            if found != req {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-mismatch",
                    format!("global #{} `{found:?}` != trusted `{req:?}`", req.index),
                ));
            }
        }

        // Resolve MirGlobal table from decoded module's type table.
        let mut mir_globals = Vec::with_capacity(sorted_globals.len());
        for g in &sorted_globals {
            let ty_idx = find_mir_type_index(&module.types, g.ty).ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-type-missing",
                    format!(
                        "decoded ABC lacks MIR type `{}` required by global `{}`#{}",
                        g.ty, g.name, g.index
                    ),
                )
            })?;
            mir_globals.push(MirGlobal {
                name: g.name.clone(),
                ty: ty_idx,
                mutable: g.mutable,
            });
        }

        // 6. Validate init functions against decoded module.funcs (no duplicates,
        //    in-bounds, 0 parameters).
        let mut init_names = Vec::with_capacity(artifact.inits.len());
        let mut seen_inits = BTreeSet::new();
        for init in &artifact.inits {
            let func = match init {
                InitSpec::DefId(name) => {
                    if name.trim().is_empty() {
                        return Err(InProcessError::new(
                            InProcessErrorStage::Admission,
                            "inprocess.init-missing",
                            "init def_id is empty",
                        ));
                    }
                    module
                        .funcs
                        .iter()
                        .find(|f| f.name == *name)
                        .ok_or_else(|| {
                            InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.init-missing",
                                format!("init function `{name}` not found in decoded ABC"),
                            )
                        })?
                }
                InitSpec::FuncIndex(idx) => module.funcs.get(*idx).ok_or_else(|| {
                    InProcessError::new(
                        InProcessErrorStage::Admission,
                        "inprocess.init-oob",
                        format!(
                            "init function index #{idx} out of bounds (funcs={})",
                            module.funcs.len()
                        ),
                    )
                })?,
            };
            let sig = fn_sig_of(module, func.sig).ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.init-invalid-sig",
                    format!("init `{}` has non-function signature", func.name),
                )
            })?;
            if !sig.params.is_empty() {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.init-invalid-sig",
                    format!(
                        "init `{}` must take 0 parameters, found {}",
                        func.name,
                        sig.params.len()
                    ),
                ));
            }
            if !seen_inits.insert(func.name.clone()) {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.init-duplicate",
                    format!("duplicate init function `{}`", func.name),
                ));
            }
            init_names.push(func.name.clone());
        }
        if expectation.require_init && init_names.is_empty() {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.init-missing",
                "trusted expectation requires at least one init function",
            ));
        }

        // 7. Validate declared exports & required_exports against ACTUAL decoded
        //    MIR function signatures.
        if artifact.exports.is_empty() {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.export-missing",
                "artifact declares zero exports",
            ));
        }
        let mut exports_map = BTreeMap::new();
        for exp in &artifact.exports {
            if exp.export_name.trim().is_empty() || exp.def_id.trim().is_empty() {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.missing-field",
                    "export_name and def_id must be non-empty",
                ));
            }
            if exports_map.contains_key(&exp.export_name) {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-duplicate",
                    format!("duplicate export name `{}`", exp.export_name),
                ));
            }
            verify_export_against_decoded_mir(module, exp)?;
            exports_map.insert(exp.export_name.clone(), exp.clone());
        }
        for req in &expectation.required_exports {
            let Some(found) = exports_map.get(&req.export_name) else {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-missing",
                    format!("required export `{}` missing", req.export_name),
                ));
            };
            if found.params != req.params || found.ret != req.ret {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-sig-mismatch",
                    format!(
                        "export `{}` signature {:?} -> {} != trusted {:?} -> {}",
                        req.export_name, found.params, found.ret, req.params, req.ret
                    ),
                ));
            }
            if !req.def_id.is_empty() && found.def_id != req.def_id {
                return Err(InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-def-mismatch",
                    format!(
                        "export `{}` def_id `{}` != trusted `{}`",
                        req.export_name, found.def_id, req.def_id
                    ),
                ));
            }
        }

        // 8. Verify global mutability against actual GlobalSet/GlobalTake
        //    instructions BEFORE splitting units.
        for func in &module.funcs {
            for instr in func.blocks.iter().flat_map(|b| &b.instrs) {
                match instr {
                    MirInstr::GlobalSet { global, .. } => {
                        let slot = sorted_globals.get(*global as usize).ok_or_else(|| {
                            InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.global-oob",
                                format!(
                                    "function `{}` writes out-of-bounds global #{global}",
                                    func.name
                                ),
                            )
                        })?;
                        if !slot.mutable && !init_names.iter().any(|i| i == &func.name) {
                            return Err(InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.global-immutable-write",
                                format!(
                                    "function `{}` writes immutable global `{}`#{}",
                                    func.name, slot.name, slot.index
                                ),
                            ));
                        }
                    }
                    MirInstr::GlobalTake { global, .. } => {
                        let slot = sorted_globals.get(*global as usize).ok_or_else(|| {
                            InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.global-oob",
                                format!(
                                    "function `{}` moves out-of-bounds global #{global}",
                                    func.name
                                ),
                            )
                        })?;
                        if !slot.mutable {
                            return Err(InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.global-immutable-write",
                                format!(
                                    "function `{}` moves immutable global `{}`#{}",
                                    func.name, slot.name, slot.index
                                ),
                            ));
                        }
                    }
                    MirInstr::GlobalGet { global, .. } => {
                        if (*global as usize) >= sorted_globals.len() {
                            return Err(InProcessError::new(
                                InProcessErrorStage::Admission,
                                "inprocess.global-oob",
                                format!(
                                    "function `{}` reads out-of-bounds global #{global}",
                                    func.name
                                ),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }

        // 9. Split into per-function units, re-verify EVERY assembled unit
        //    (verify_mir -> encode_abc -> decode_abc -> verify_abc -> admit_unit),
        //    and run a full link_with_checked_globals + unit_binding_complete check.
        let mut mir = module.clone();
        mir.globals = mir_globals;
        let units = ace_av::cache::split_units(&mir).map_err(|e| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.unit-split-failed",
                format!("split_units failed: {e}"),
            )
        })?;
        let mut codes = Vec::with_capacity(units.len());
        for unit in units {
            let verified = ace_av_core::verify_mir(&unit).map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.unit-verify-failed",
                    format!("verify_mir failed for unit: {e:?}"),
                )
            })?;
            let unit_abc = ace_av_core::encode_abc(verified.module()).map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.unit-encode-failed",
                    format!("encode_abc failed for unit: {e:?}"),
                )
            })?;
            let unit_decoded = ace_av_core::decode_abc(&unit_abc.to_flat()).map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.unit-decode-failed",
                    format!("decode_abc failed for unit: {e:?}"),
                )
            })?;
            let unit_loaded = ace_av_core::verify_abc(unit_decoded, &verified.module().owner)
                .map_err(|e| {
                    InProcessError::new(
                        InProcessErrorStage::Admission,
                        "inprocess.unit-abc-verify-failed",
                        format!("verify_abc failed for unit: {e:?}"),
                    )
                })?;
            let code = FunctionCode::admit_unit(unit_loaded, artifact.generation).map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.unit-admit-failed",
                    format!("FunctionCode::admit_unit failed: {e}"),
                )
            })?;
            codes.push(Arc::new(code));
        }

        let entry_def_id = init_names.first().cloned().unwrap_or_else(|| {
            exports_map
                .values()
                .next()
                .expect("non-empty")
                .def_id
                .clone()
        });

        // Dry-link verification right at admission time so type/global/binding
        // errors fail BEFORE any instance exists.
        let test_snap = link_snapshot(
            &codes,
            &entry_def_id,
            artifact.generation,
            &mir,
            &init_names,
        )?;
        test_snap.unit_binding_complete().map_err(|e| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.unit-binding-incomplete",
                e,
            )
        })?;
        drop(test_snap);

        Ok(AdmittedServiceUnit {
            abc_blake3: actual_abc_blake3,
            source_snapshot_hash: artifact.source_snapshot_hash.clone(),
            config_id: artifact.config_id.clone(),
            request_id: artifact.request_id.clone(),
            generation: artifact.generation,
            module_owner: artifact.module_owner.clone(),
            publisher: artifact.publisher.clone(),
            entry_def_id,
            init_names,
            globals: sorted_globals,
            exports: exports_map,
            producer_mir: Arc::new(mir),
            codes: Arc::new(codes),
        })
    }

    /// Instantiate a brand-new isolated instance from an admitted unit.
    pub fn instantiate(
        &self,
        instance_id: &str,
        unit: &AdmittedServiceUnit,
    ) -> Result<InstanceTicket, InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "cannot instantiate on a shutting-down or closed service host",
            ));
        }
        if self.in_flight_calls.get() > 0 {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.reentrant-instantiate",
                "cannot instantiate while an in-process dispatch is active",
            ));
        }
        if instance_id.trim().is_empty() {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.missing-field",
                "instance_id must be non-empty",
            ));
        }
        if self.instances.borrow().contains_key(instance_id) {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.instance-duplicate",
                format!("instance `{instance_id}` already exists; use replace_instance to swap"),
            ));
        }
        let snapshot = link_snapshot(
            &unit.codes,
            &unit.entry_def_id,
            unit.generation,
            &unit.producer_mir,
            &unit.init_names,
        )?;
        let epoch = self.next_epoch.get() + 1;
        self.next_epoch.set(epoch);
        let live = Rc::new(LiveInstance {
            instance_id: instance_id.to_string(),
            instance_epoch: epoch,
            unit: unit.clone(),
            snapshot,
            dispatch_count: Cell::new(0),
        });
        self.instances
            .borrow_mut()
            .insert(instance_id.to_string(), live);
        Ok(InstanceTicket::new_internal(
            self.service_id,
            instance_id.to_string(),
            epoch,
            unit.generation,
            unit.source_snapshot_hash.clone(),
            unit.abc_blake3.clone(),
        ))
    }

    /// Atomically replace an existing instance with a new admitted unit.
    ///
    /// Invalidates all prior `InstanceTicket`s for `instance_id`. Independent
    /// owned handles (`OwnedServiceStr`) previously transferred or copied from
    /// the old instance remain readable until their last `Drop`.
    pub fn replace_instance(
        &self,
        instance_id: &str,
        unit: &AdmittedServiceUnit,
    ) -> Result<InstanceTicket, InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "cannot replace instance on a shutting-down or closed service host",
            ));
        }
        if self.in_flight_calls.get() > 0 {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.reentrant-replace",
                "cannot replace instance while an in-process dispatch is active",
            ));
        }
        if instance_id.trim().is_empty() {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.missing-field",
                "instance_id must be non-empty",
            ));
        }
        let snapshot = link_snapshot(
            &unit.codes,
            &unit.entry_def_id,
            unit.generation,
            &unit.producer_mir,
            &unit.init_names,
        )?;
        let epoch = self.next_epoch.get() + 1;
        self.next_epoch.set(epoch);
        let live = Rc::new(LiveInstance {
            instance_id: instance_id.to_string(),
            instance_epoch: epoch,
            unit: unit.clone(),
            snapshot,
            dispatch_count: Cell::new(0),
        });
        let old = self
            .instances
            .borrow_mut()
            .insert(instance_id.to_string(), live);
        drop(old);
        Ok(InstanceTicket::new_internal(
            self.service_id,
            instance_id.to_string(),
            epoch,
            unit.generation,
            unit.source_snapshot_hash.clone(),
            unit.abc_blake3.clone(),
        ))
    }

    /// Destroy a single instance and release its global cells.
    pub fn destroy_instance(&self, instance_id: &str) -> Result<bool, InProcessError> {
        if self.in_flight_calls.get() > 0 {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.reentrant-destroy",
                "cannot destroy instance while an in-process dispatch is active",
            ));
        }
        Ok(self.instances.borrow_mut().remove(instance_id).is_some())
    }

    /// Synchronous authorized in-process dispatch without a host hook.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        ticket: &InstanceTicket,
        export_name: &str,
        args: &[ServiceArg<'_>],
        policy: ResultTransferPolicy,
        budget: &DispatchBudget,
    ) -> Result<DispatchOutcome, InProcessError> {
        self.dispatch_with_hook(
            registry,
            permit,
            target,
            ticket,
            export_name,
            args,
            policy,
            budget,
            |_host, _view| Ok(()),
        )
    }

    /// Synchronous authorized in-process dispatch with a pre-commit scoped hook.
    ///
    /// * Verifies ticket, export signature, UTF-8 arg encoding, reentrancy, and
    ///   PLAN-1478 `ServiceExecPermit` BEFORE dispatch.
    /// * Runs AV inside `ProgramSnapshot::preview_global_update` + `catch_unwind`
    ///   so any trap, budget/alloc fault, panic, or mid-execution revocation
    ///   rolls back the candidate state with zero pollution to old state/handles.
    /// * Exposes a scoped read-only `ScopedStrView` inside `hook` (invalidated
    ///   immediately when the hook returns or unwinds).
    /// * Re-verifies service liveness, instance epoch/generation, byte budget,
    ///   UTF-8 encoding, and PLAN-1478 `verify_for_publish` BEFORE committing.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_with_hook<F>(
        &self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        ticket: &InstanceTicket,
        export_name: &str,
        args: &[ServiceArg<'_>],
        policy: ResultTransferPolicy,
        budget: &DispatchBudget,
        hook: F,
    ) -> Result<DispatchOutcome, InProcessError>
    where
        F: FnOnce(&InProcessServiceHost, Option<&ScopedStrView<'_>>) -> Result<(), InProcessError>,
    {
        // --- Phase 1: Pre-dispatch checks ---
        if self.state.get() != HostState::Active {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.service-closed",
                "service host is shutting down or closed; late dispatch rejected",
            ));
        }
        if self.in_flight_calls.get() > 0
            || self
                .active_instance_calls
                .borrow()
                .contains(ticket.instance_id())
        {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.reentrant-dispatch",
                format!(
                    "reentrant dispatch into `{}` refused while a call is already in flight",
                    ticket.instance_id()
                ),
            ));
        }

        let inst = self.resolve_live_instance(ticket).map_err(|e| {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            e
        })?;

        let export = inst.unit.exports.get(export_name).ok_or_else(|| {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.unknown-export",
                format!("export `{export_name}` not found in admitted unit"),
            )
        })?;

        if export.params.len() != args.len() {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.arity-mismatch",
                format!(
                    "export `{export_name}` expects {} args, got {}",
                    export.params.len(),
                    args.len()
                ),
            ));
        }

        let mut av_args: Vec<EntryArg<'_>> = Vec::with_capacity(args.len());
        for (idx, (expected_ty, arg)) in export.params.iter().zip(args.iter()).enumerate() {
            let actual_ty = arg.value_type();
            if !arg_type_compatible(*expected_ty, actual_ty) {
                self.rejected_pre_dispatch
                    .set(self.rejected_pre_dispatch.get() + 1);
                return Err(InProcessError::new(
                    InProcessErrorStage::PreDispatch,
                    "inprocess.arg-type-mismatch",
                    format!(
                        "export `{export_name}` arg #{idx} expects `{expected_ty}`, got `{actual_ty}`"
                    ),
                ));
            }
            match *arg {
                ServiceArg::Unit => av_args.push(EntryArg::Value(AvValue::Unit)),
                ServiceArg::Bool(b) => av_args.push(EntryArg::Value(AvValue::Bool(b))),
                ServiceArg::I32(n) => av_args.push(EntryArg::Value(AvValue::I32(n))),
                ServiceArg::I64(n) => av_args.push(EntryArg::Value(AvValue::I64(n))),
                ServiceArg::U64(n) => av_args.push(EntryArg::Value(AvValue::U64(n))),
                ServiceArg::F32(v) => av_args.push(EntryArg::Value(AvValue::F32(v))),
                ServiceArg::F64(v) => av_args.push(EntryArg::Value(AvValue::F64(v))),
                ServiceArg::Char(c) => av_args.push(EntryArg::Value(AvValue::Char(c))),
                ServiceArg::StrView(bytes) => {
                    if std::str::from_utf8(bytes).is_err() {
                        self.rejected_pre_dispatch
                            .set(self.rejected_pre_dispatch.get() + 1);
                        return Err(InProcessError::new(
                            InProcessErrorStage::PreDispatch,
                            "inprocess.invalid-encoding",
                            format!("export `{export_name}` arg #{idx} is not valid UTF-8"),
                        ));
                    }
                    av_args.push(EntryArg::Text(Cow::Borrowed(bytes)));
                }
            }
        }

        // Verify target matches live instance identity + PLAN-1478 permit consume.
        if let Err(e) = verify_target_matches_instance(target, &inst) {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            return Err(e);
        }
        if let Err(err) = registry.consume(permit, target) {
            self.rejected_pre_dispatch
                .set(self.rejected_pre_dispatch.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                err.code(),
                err.to_string(),
            ));
        }

        // --- Phase 2: Acquire call lease & execute inside transactional preview ---
        self.in_flight_calls.set(self.in_flight_calls.get() + 1);
        self.active_instance_calls
            .borrow_mut()
            .insert(inst.instance_id.clone());
        let _lease_guard = CallLeaseGuard {
            host: self,
            instance_id: inst.instance_id.clone(),
        };

        let limits = ExecLimits {
            max_steps: budget.max_steps,
            max_slot_bytes: budget.max_slot_bytes,
            fault_after_allocs: budget.fault_after_allocs,
            ..ExecLimits::default()
        };
        let cancel = CancelFlag::new(false);

        let mut exec_capture: Option<(AvValue, u64, ace_av_core::ExecTrace, Vec<ServiceValue>)> =
            None;
        let preview_res = inst.snapshot.preview_global_update(|| {
            let run_res = std::panic::catch_unwind(AssertUnwindSafe(|| {
                ace_av_core::execute_program_entry_args(
                    &inst.snapshot,
                    &export.def_id,
                    &limits,
                    &cancel,
                    &av_args,
                )
            }));
            let (outcome, trace) = match run_res {
                Ok(pair) => pair,
                Err(payload) => {
                    return Err(InProcessError::new(
                        InProcessErrorStage::Execution,
                        "inprocess.caught-panic",
                        format!(
                            "caught panic during AV execution: {}",
                            panic_message(payload)
                        ),
                    ));
                }
            };
            if let Some(arena) = trace.arena.clone() {
                self.arenas.borrow_mut().push(arena);
            }
            match outcome {
                ExecOutcome::Success { value, steps } => {
                    let globals_snapshot = snapshot_globals(&inst.snapshot, &inst.unit.globals)?;
                    exec_capture = Some((value, steps, trace, globals_snapshot));
                    Ok(())
                }
                ExecOutcome::Trap { kind, .. } => Err(InProcessError::new(
                    InProcessErrorStage::Execution,
                    "inprocess.av-trap",
                    format!("AV trap in `{export_name}`: {kind:?}"),
                )),
                ExecOutcome::Error { message, .. } => Err(InProcessError::new(
                    InProcessErrorStage::Execution,
                    "inprocess.av-error",
                    format!("AV error in `{export_name}`: {message}"),
                )),
                ExecOutcome::Resource { kind, message } => Err(InProcessError::new(
                    InProcessErrorStage::Execution,
                    "inprocess.resource-denied",
                    format!("AV resource limit ({kind:?}) in `{export_name}`: {message}"),
                )),
                ExecOutcome::Cancelled => Err(InProcessError::new(
                    InProcessErrorStage::Execution,
                    "inprocess.cancelled",
                    format!("AV execution cancelled in `{export_name}`"),
                )),
                ExecOutcome::Infra(msg) => {
                    let code = if budget.fault_after_allocs.is_some()
                        || msg.contains("alloc")
                        || msg.contains("fault")
                    {
                        "inprocess.alloc-failed"
                    } else {
                        "inprocess.av-infra"
                    };
                    Err(InProcessError::new(
                        InProcessErrorStage::Execution,
                        code,
                        format!("AV infra failure in `{export_name}`: {msg}"),
                    ))
                }
                ExecOutcome::Exit { code } => Err(InProcessError::new(
                    InProcessErrorStage::Execution,
                    "inprocess.av-exit",
                    format!("guest requested process exit {code}"),
                )),
            }
        });

        let prepared = match preview_res {
            Ok(p) => p,
            Err(err) => {
                self.rolled_back_updates
                    .set(self.rolled_back_updates.get() + 1);
                return Err(err);
            }
        };

        let (av_value, steps, trace, globals_snapshot) =
            exec_capture.expect("preview Ok implies exec_capture set");

        // --- Phase 3: Scoped borrow view + catchable hook ---
        let (borrowed_view_addr, borrowed_view_token, hook_res) =
            self.run_scoped_hook(&inst, &av_value, hook);
        if let Err(err) = hook_res {
            drop(prepared);
            drop(av_value);
            self.rejected_pre_commit
                .set(self.rejected_pre_commit.get() + 1);
            self.rolled_back_updates
                .set(self.rolled_back_updates.get() + 1);
            return Err(err);
        }

        // --- Phase 4: Pre-commit re-verification (liveness, epoch, permit, budget) ---
        if self.state.get() != HostState::Active {
            drop(prepared);
            drop(av_value);
            self.rejected_pre_commit
                .set(self.rejected_pre_commit.get() + 1);
            self.rolled_back_updates
                .set(self.rolled_back_updates.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.service-closed",
                "service closed before commit; candidate rolled back",
            ));
        }

        // Verify the same instance epoch & generation is still installed.
        if let Err(err) = self.resolve_live_instance(ticket) {
            drop(prepared);
            drop(av_value);
            self.rejected_pre_commit
                .set(self.rejected_pre_commit.get() + 1);
            self.rolled_back_updates
                .set(self.rolled_back_updates.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                err.code,
                format!("pre-commit instance check failed: {}", err.message),
            ));
        }

        // Re-verify PLAN-1478 execution permit BEFORE commit (catches mid-call revocation!).
        if let Err(err) = registry.verify_for_publish(permit, target) {
            drop(prepared);
            drop(av_value);
            self.rejected_pre_commit
                .set(self.rejected_pre_commit.get() + 1);
            self.rolled_back_updates
                .set(self.rolled_back_updates.get() + 1);
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                err.code(),
                format!("pre-commit authority re-verification failed: {err}"),
            ));
        }

        // Convert & validate return value against export signature + byte budget +
        // encoding + transfer policy BEFORE committing globals.
        let owned_value =
            match self.materialize_return_value(&inst, export.ret, av_value, policy, budget) {
                Ok(v) => v,
                Err(err) => {
                    drop(prepared);
                    self.rejected_pre_commit
                        .set(self.rejected_pre_commit.get() + 1);
                    self.rolled_back_updates
                        .set(self.rolled_back_updates.get() + 1);
                    return Err(err);
                }
            };

        // --- Phase 5: Atomic commit (infallible once all pre-commit gates pass) ---
        prepared.commit();
        inst.dispatch_count.set(inst.dispatch_count.get() + 1);
        self.inprocess_dispatches
            .set(self.inprocess_dispatches.get() + 1);
        self.last_av_execution_seq.set(trace.execution_seq);

        Ok(DispatchOutcome {
            value: owned_value,
            globals_snapshot,
            av_execution_seq: trace.execution_seq,
            steps,
            borrowed_view_addr,
            borrowed_view_token,
        })
    }

    /// Pure read-only snapshot of all global cells of a live instance.
    pub fn read_globals(
        &self,
        ticket: &InstanceTicket,
    ) -> Result<Vec<ServiceValue>, InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "service host is closed",
            ));
        }
        let inst = self.resolve_live_instance(ticket)?;
        snapshot_globals(&inst.snapshot, &inst.unit.globals)
    }

    /// Zero-copy scoped read-only borrow of a live `Str` global cell.
    ///
    /// Returns `(closure_result, expired_token)` so callers can also test that
    /// `expired_token` cannot be dereferenced after the borrow scope ends.
    pub fn read_global_borrow<R>(
        &self,
        ticket: &InstanceTicket,
        global_name: &str,
        f: impl FnOnce(&ScopedStrView<'_>) -> R,
    ) -> Result<(R, BorrowViewToken), InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "service host is closed",
            ));
        }
        let inst = self.resolve_live_instance(ticket)?;
        let handle = extract_global_str_handle(&inst, global_name)?;
        let view_id = self.ledger.next_view_id();
        let bytes = handle.bytes();
        let token = BorrowViewToken::new_internal(
            view_id,
            self.service_id,
            inst.instance_id.clone(),
            inst.unit.generation,
            bytes.len(),
            bytes.as_ptr() as usize,
        );
        self.active_views.borrow_mut().insert(
            view_id,
            ActiveViewEntry {
                token: token.clone(),
                bytes: bytes.to_vec(),
            },
        );
        self.ledger.record_view_enter();
        let _guard = ScopedViewGuard {
            host: self,
            view_id,
        };
        let view = ScopedStrView::new_internal(token.clone(), bytes);
        let out = f(&view);
        Ok((out, token))
    }

    /// Explicit detached copy of a live `Str` global cell under `max_bytes`.
    pub fn read_global_copied(
        &self,
        ticket: &InstanceTicket,
        global_name: &str,
        max_bytes: usize,
    ) -> Result<OwnedServiceStr, InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "service host is closed",
            ));
        }
        let inst = self.resolve_live_instance(ticket)?;
        let handle = extract_global_str_handle(&inst, global_name)?;
        OwnedServiceStr::from_copied_bytes(
            handle.bytes(),
            inst.instance_id.clone(),
            inst.unit.generation,
            max_bytes,
            false,
            Arc::clone(&self.ledger),
        )
    }

    /// Zero-copy ownership transfer (retained handle share of the real AV
    /// `StrHandle`) from a live `Str` global cell under `max_bytes`.
    ///
    /// Keeps the underlying AV `StrHandle` alive across instance replacement
    /// and host shutdown until the returned `OwnedServiceStr` is dropped.
    pub fn read_global_transferred(
        &self,
        ticket: &InstanceTicket,
        global_name: &str,
        max_bytes: usize,
    ) -> Result<OwnedServiceStr, InProcessError> {
        if self.state.get() != HostState::Active {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.service-closed",
                "service host is closed",
            ));
        }
        let inst = self.resolve_live_instance(ticket)?;
        let handle = extract_global_str_handle(&inst, global_name)?;
        OwnedServiceStr::from_transferred(
            Box::new(AvStrBacking { handle }),
            inst.instance_id.clone(),
            inst.unit.generation,
            max_bytes,
            Arc::clone(&self.ledger),
        )
    }

    /// Checked runtime read through a `BorrowViewToken`.
    ///
    /// Succeeds ONLY while the scoped view is actively live on this host and
    /// `offset < byte_len`; rejects expired, unknown, wrong-service, or
    /// out-of-bounds views without dereferencing freed memory.
    pub fn read_view_byte(
        &self,
        token: &BorrowViewToken,
        offset: usize,
    ) -> Result<u8, InProcessError> {
        if token.service_id() != self.service_id {
            return Err(InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.view-foreign-service",
                format!(
                    "view #{} belongs to service {}, not {}",
                    token.view_id(),
                    token.service_id(),
                    self.service_id
                ),
            ));
        }
        if self.expired_views.borrow().contains(&token.view_id()) {
            return Err(InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.view-expired",
                format!(
                    "borrow view #{} has expired after its borrow scope ended",
                    token.view_id()
                ),
            ));
        }
        let views = self.active_views.borrow();
        let Some(entry) = views.get(&token.view_id()) else {
            return Err(InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.view-invalid",
                format!("borrow view #{} is unknown or invalid", token.view_id()),
            ));
        };
        if entry.token != *token {
            return Err(InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.view-invalid",
                format!("borrow view #{} metadata mismatch", token.view_id()),
            ));
        }
        entry.bytes.get(offset).copied().ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.view-oob",
                format!(
                    "borrow view #{} offset {offset} out of bounds (len={})",
                    token.view_id(),
                    entry.bytes.len()
                ),
            )
        })
    }

    /// Graceful shutdown:
    /// 1. Block new dispatches (`ShuttingDown`).
    /// 2. Ensure all in-flight calls have exited (refuses reentrant shutdown
    ///    inside an active dispatch instead of deadlocking).
    /// 3. Destroy live instances and revoke any view entries in ownership order.
    /// 4. Mark `Closed`. Independent `OwnedServiceStr` results obtained before
    ///    shutdown remain readable until their last `Drop`, and cannot re-dispatch.
    pub fn shutdown(&self) -> Result<(), InProcessError> {
        if self.state.get() == HostState::Closed {
            return Ok(());
        }
        if self.in_flight_calls.get() > 0 {
            return Err(InProcessError::new(
                InProcessErrorStage::Lifecycle,
                "inprocess.reentrant-shutdown",
                "cannot complete shutdown while in-flight calls are still executing",
            ));
        }
        self.state.set(HostState::ShuttingDown);

        // Revoke any remaining active views first (child -> owner order).
        let active_ids: Vec<u64> = self.active_views.borrow().keys().copied().collect();
        self.active_views.borrow_mut().clear();
        for id in active_ids {
            self.expired_views.borrow_mut().insert(id);
        }

        // Destroy instances in deterministic reverse-epoch (newest -> oldest) order
        // so owned globals drop cleanly.
        let mut to_drop: Vec<Rc<LiveInstance>> = std::mem::take(&mut *self.instances.borrow_mut())
            .into_values()
            .collect();
        to_drop.sort_by_key(|inst| std::cmp::Reverse(inst.instance_epoch));
        drop(to_drop);

        self.state.set(HostState::Closed);
        Ok(())
    }

    fn resolve_live_instance(
        &self,
        ticket: &InstanceTicket,
    ) -> Result<Rc<LiveInstance>, InProcessError> {
        if ticket.service_id() != self.service_id {
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.foreign-ticket",
                format!(
                    "ticket service_id={} != host service_id={}",
                    ticket.service_id(),
                    self.service_id
                ),
            ));
        }
        let instances = self.instances.borrow();
        let Some(inst) = instances.get(ticket.instance_id()) else {
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.unknown-instance",
                format!(
                    "instance `{}` does not exist or was closed",
                    ticket.instance_id()
                ),
            ));
        };
        if inst.instance_epoch != ticket.instance_epoch()
            || inst.unit.generation != ticket.generation()
            || inst.unit.source_snapshot_hash != ticket.snapshot_hash()
            || inst.unit.abc_blake3 != ticket.abc_blake3()
        {
            return Err(InProcessError::new(
                InProcessErrorStage::PreDispatch,
                "inprocess.stale-ticket",
                format!(
                    "ticket for `{}` (epoch={}, gen={}) is stale against active (epoch={}, gen={})",
                    ticket.instance_id(),
                    ticket.instance_epoch(),
                    ticket.generation(),
                    inst.instance_epoch,
                    inst.unit.generation
                ),
            ));
        }
        Ok(Rc::clone(inst))
    }

    fn run_scoped_hook<F>(
        &self,
        inst: &LiveInstance,
        av_value: &AvValue,
        hook: F,
    ) -> (
        Option<usize>,
        Option<BorrowViewToken>,
        Result<(), InProcessError>,
    )
    where
        F: FnOnce(&InProcessServiceHost, Option<&ScopedStrView<'_>>) -> Result<(), InProcessError>,
    {
        match av_value {
            AvValue::Str(handle) => {
                let bytes = handle.bytes();
                let addr = bytes.as_ptr() as usize;
                let view_id = self.ledger.next_view_id();
                let token = BorrowViewToken::new_internal(
                    view_id,
                    self.service_id,
                    inst.instance_id.clone(),
                    inst.unit.generation,
                    bytes.len(),
                    addr,
                );
                self.active_views.borrow_mut().insert(
                    view_id,
                    ActiveViewEntry {
                        token: token.clone(),
                        bytes: bytes.to_vec(),
                    },
                );
                self.ledger.record_view_enter();
                let _guard = ScopedViewGuard {
                    host: self,
                    view_id,
                };
                let view = ScopedStrView::new_internal(token.clone(), bytes);
                let res =
                    match std::panic::catch_unwind(AssertUnwindSafe(|| hook(self, Some(&view)))) {
                        Ok(inner) => inner,
                        Err(payload) => Err(InProcessError::new(
                            InProcessErrorStage::PreCommit,
                            "inprocess.caught-panic",
                            format!("caught panic in host hook: {}", panic_message(payload)),
                        )),
                    };
                (Some(addr), Some(token), res)
            }
            _ => {
                let res = match std::panic::catch_unwind(AssertUnwindSafe(|| hook(self, None))) {
                    Ok(inner) => inner,
                    Err(payload) => Err(InProcessError::new(
                        InProcessErrorStage::PreCommit,
                        "inprocess.caught-panic",
                        format!("caught panic in host hook: {}", panic_message(payload)),
                    )),
                };
                (None, None, res)
            }
        }
    }

    fn materialize_return_value(
        &self,
        inst: &LiveInstance,
        expected_ret: ServiceValueType,
        av_value: AvValue,
        policy: ResultTransferPolicy,
        budget: &DispatchBudget,
    ) -> Result<OwnedServiceValue, InProcessError> {
        match (expected_ret, av_value) {
            (ServiceValueType::Unit, AvValue::Unit) => Ok(OwnedServiceValue::Unit),
            (ServiceValueType::Bool, AvValue::Bool(b)) => Ok(OwnedServiceValue::Bool(b)),
            (ServiceValueType::I32, AvValue::I32(n)) => Ok(OwnedServiceValue::I32(n)),
            (ServiceValueType::I64, AvValue::I64(n)) => Ok(OwnedServiceValue::I64(n)),
            (ServiceValueType::U64, AvValue::U64(n)) => Ok(OwnedServiceValue::U64(n)),
            (ServiceValueType::F32, AvValue::F32(v)) => Ok(OwnedServiceValue::F32(v)),
            (ServiceValueType::F64, AvValue::F64(v)) => Ok(OwnedServiceValue::F64(v)),
            (ServiceValueType::Char, AvValue::Char(c)) => Ok(OwnedServiceValue::Char(c)),
            (ServiceValueType::Str, AvValue::Str(handle)) => match policy {
                ResultTransferPolicy::BorrowOnly => {
                    // Validate byte budget & UTF-8 even in BorrowOnly mode, then
                    // drop the temporary return handle before returning Unit.
                    let bytes = handle.bytes();
                    if bytes.len() > budget.max_result_bytes {
                        return Err(InProcessError::new(
                            InProcessErrorStage::PreCommit,
                            "inprocess.budget-exceeded",
                            format!(
                                "borrowed result of {} bytes exceeds budget {}",
                                bytes.len(),
                                budget.max_result_bytes
                            ),
                        ));
                    }
                    if std::str::from_utf8(bytes).is_err() {
                        return Err(InProcessError::new(
                            InProcessErrorStage::PreCommit,
                            "inprocess.invalid-encoding",
                            "returned string is not valid UTF-8",
                        ));
                    }
                    drop(handle);
                    Ok(OwnedServiceValue::Unit)
                }
                ResultTransferPolicy::CopyDetached => {
                    let copied = OwnedServiceStr::from_copied_bytes(
                        handle.bytes(),
                        inst.instance_id.clone(),
                        inst.unit.generation,
                        budget.max_result_bytes,
                        budget.fail_host_copy_alloc,
                        Arc::clone(&self.ledger),
                    )?;
                    drop(handle);
                    Ok(OwnedServiceValue::Str(copied))
                }
                ResultTransferPolicy::TransferOwned => {
                    if budget.fail_host_copy_alloc {
                        return Err(InProcessError::new(
                            InProcessErrorStage::PreCommit,
                            "inprocess.alloc-failed",
                            "injected transfer handle allocation failure",
                        ));
                    }
                    let owned = OwnedServiceStr::from_transferred(
                        Box::new(AvStrBacking { handle }),
                        inst.instance_id.clone(),
                        inst.unit.generation,
                        budget.max_result_bytes,
                        Arc::clone(&self.ledger),
                    )?;
                    Ok(OwnedServiceValue::Str(owned))
                }
            },
            (expected, other) => Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.return-type-mismatch",
                format!(
                    "expected return type `{expected}`, got AV value `{}`",
                    other.type_name()
                ),
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Real artifact builders (M4CE/1 publication & checked Auto module)
// ---------------------------------------------------------------------------

/// Checked handler descriptor supplied by an `M4CE/1` checked-event producer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M4ceHandlerInput {
    pub msg: String,
    pub row: i64,
    pub param_types: Vec<String>,
}

/// Parse and convert a real `M4CE/1` publication JSON object into a neutral
/// `(PublishedServiceArtifact, TrustedServiceExpectation)` pair for admission
/// through [`InProcessServiceHost::admit_artifact`].
///
/// Rejects non-`ok` status, missing/malformed `abc_hex`, unsupported global
/// lanes, duplicate/out-of-bounds global indices, and invalid init indices.
#[allow(clippy::too_many_arguments)]
pub fn artifact_from_m4ce_publication(
    publisher: PublisherIdentity,
    source_snapshot_hash: impl Into<String>,
    config_id: impl Into<String>,
    request_id: impl Into<String>,
    generation: u64,
    module_owner: impl Into<String>,
    publication: &serde_json::Value,
    handlers: &[M4ceHandlerInput],
) -> Result<(PublishedServiceArtifact, TrustedServiceExpectation), InProcessError> {
    if publication["status"].as_str() != Some("ok") {
        return Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.publication-not-ok",
            format!(
                "M4CE/1 publication not ok: {}",
                publication["message"].as_str().unwrap_or("no publication")
            ),
        ));
    }
    let hex = publication["abc_hex"].as_str().ok_or_else(|| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.missing-field",
            "M4CE/1 publication lacks abc_hex",
        )
    })?;
    if hex.is_empty() || hex.len() % 2 != 0 {
        return Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.abc-decode-failed",
            "M4CE/1 publication abc_hex has invalid length",
        ));
    }
    let abc_bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| {
            u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.abc-decode-failed",
                    format!("abc_hex decode error: {e}"),
                )
            })
        })
        .collect::<Result<_, _>>()?;
    let abc_blake3 = blake3_hex(&abc_bytes);
    let module_owner = module_owner.into();
    if module_owner.trim().is_empty() {
        return Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.missing-field",
            "module_owner must be non-empty",
        ));
    }

    let globals_list = publication["globals"].as_array().ok_or_else(|| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.missing-field",
            "M4CE/1 publication lacks globals array",
        )
    })?;

    let mut globals = Vec::new();
    let mut inits = Vec::new();
    for item in globals_list {
        let Some(line) = item.as_str() else {
            continue;
        };
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("global ") {
            let mut words = rest.split_whitespace();
            let name_cell = words.next().ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.missing-field",
                    "global line missing name#cell",
                )
            })?;
            let lane = words.next().ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.missing-field",
                    "global line missing type lane",
                )
            })?;
            let mut_word = words.next().unwrap_or("const");
            let mutable = match mut_word {
                "mut" => true,
                "const" => false,
                other => {
                    return Err(InProcessError::new(
                        InProcessErrorStage::Admission,
                        "inprocess.global-invalid-mutability",
                        format!("unknown global mutability `{other}`"),
                    ));
                }
            };
            let (name, cell_s) = name_cell.rsplit_once('#').ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-oob",
                    format!("global `{name_cell}` missing #cell index"),
                )
            })?;
            let index: usize = cell_s.parse().map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.global-oob",
                    format!("invalid global cell index `{cell_s}`: {e}"),
                )
            })?;
            let ty = parse_m4ce_type(lane, true)?;
            globals.push(GlobalSlotSpec {
                index,
                name: name.to_string(),
                ty,
                mutable,
            });
        } else if let Some(rest) = line.strip_prefix("init ") {
            let idx: usize = rest.trim().parse().map_err(|e| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.init-oob",
                    format!("invalid init index `{rest}`: {e}"),
                )
            })?;
            inits.push(InitSpec::FuncIndex(idx));
        }
    }

    let mut exports = Vec::with_capacity(handlers.len());
    for h in handlers {
        let mut params = Vec::with_capacity(h.param_types.len());
        for pt in &h.param_types {
            params.push(parse_m4ce_type(pt, false)?);
        }
        exports.push(ExportFnSpec {
            export_name: h.msg.clone(),
            def_id: format!("d{}", h.row),
            params,
            // M4CE/1 checked handlers return i32 (0) per core_hir.at.
            ret: ServiceValueType::I32,
        });
    }

    let source_snapshot_hash = source_snapshot_hash.into();
    let config_id = config_id.into();
    let request_id = request_id.into();

    let artifact = PublishedServiceArtifact {
        publisher: publisher.clone(),
        source_snapshot_hash: source_snapshot_hash.clone(),
        config_id: config_id.clone(),
        request_id: request_id.clone(),
        generation,
        module_owner: module_owner.clone(),
        payload: ArtifactPayloadKind::ExecutableAbc {
            abc_bytes,
            abc_blake3: abc_blake3.clone(),
        },
        globals: globals.clone(),
        exports: exports.clone(),
        inits,
    };

    let expectation = TrustedServiceExpectation {
        expected_publisher: publisher,
        expected_source_snapshot_hash: source_snapshot_hash,
        expected_config_id: config_id,
        expected_request_id: request_id,
        expected_generation: generation,
        expected_module_owner: module_owner,
        expected_abc_blake3: Some(abc_blake3),
        required_globals: globals,
        required_exports: exports,
        require_init: true,
    };

    Ok((artifact, expectation))
}

/// Compile a real checked Auto module (supporting both scalar and non-scalar
/// owned `Str` globals + typed `Str`/`int`/`bool`/`unit` exports) through the
/// real ACE compiler chain (`compile_package_product_auto` ->
/// `lower_checked_auto_language_with_init` -> `verify_mir` -> `encode_abc`)
/// and wrap it as a neutral `(PublishedServiceArtifact, TrustedServiceExpectation)`.
///
/// Spawns ZERO external processes; never hand-crafts ABC or fakes global slots.
pub fn compile_checked_auto_module_artifact(
    package: &str,
    module_id: &str,
    source: &str,
    entry_fn: &str,
    exported_fns: &[&str],
    config_id: &str,
    request_id: &str,
    generation: u64,
) -> Result<(PublishedServiceArtifact, TrustedServiceExpectation), InProcessError> {
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
    use ace_core::source::AUTO_SOURCE_ADMISSION_CAP;
    use ace_source_query::modules::packages::compile_package_product_auto;

    let entry_module = format!("{package}::{module_id}");
    let inputs = [PackageModuleInput {
        package: package.to_string(),
        version: "1.0.0".to_string(),
        id: module_id.to_string(),
        source: source.to_string(),
        provider: None,
    }];
    let caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        AUTO_SOURCE_ADMISSION_CAP.to_string(),
        ace_av_core::contract::TEXT_RUNTIME_CAPABILITY.to_string(),
    ];
    let prod =
        compile_package_product_auto(&inputs, &entry_module, &caps, FrontBudget::WORK_OWNED_64MIB)
            .map_err(|diags| {
                let summary = diags
                    .iter()
                    .map(|d| {
                        format!(
                            "{}: {} ({})",
                            d.module, d.diagnostic.message, d.diagnostic.code
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.compile-failed",
                    format!("checked Auto module compilation failed: {summary}"),
                )
            })?;

    let init_names: Vec<String> = prod
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| prod.bound.module_init_fns.get(k).map(|s| format!("d_{s}")))
        .collect();

    let entry_def_id = format!("d_{entry_fn}");
    let mut mir = ace_lowering::lower_checked_auto_language_with_init(
        &prod.compiled.checked,
        &entry_def_id,
        0,
        &init_names,
    )
    .map_err(|e| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.lower-failed",
            format!("lowering failed: {e:?}"),
        )
    })?;
    if !mir.has_text_entry_capability() {
        mir.capabilities
            .push(ace_av_core::contract::TEXT_RUNTIME_CAPABILITY.to_string());
    }

    let verified = ace_av_core::verify_mir(&mir).map_err(|e| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.mir-verify-failed",
            format!("verify_mir failed: {e:?}"),
        )
    })?;
    let abc_bytes = ace_av_core::encode_abc(verified.module())
        .map_err(|e| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.abc-encode-failed",
                format!("encode_abc failed: {e:?}"),
            )
        })?
        .to_flat();
    let abc_blake3 = blake3_hex(&abc_bytes);

    let mut globals = Vec::with_capacity(mir.globals.len());
    for (index, g) in mir.globals.iter().enumerate() {
        let ty = mir_type_to_service_type(mir.types.get(g.ty as usize)).ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.global-type-unsupported",
                format!("global `{}` has unsupported MIR type #{}", g.name, g.ty),
            )
        })?;
        let source_name = prod
            .bound
            .globals
            .get(&g.name)
            .map(|decl| decl.name.clone())
            .unwrap_or_else(|| g.name.clone());
        globals.push(GlobalSlotSpec {
            index,
            name: source_name,
            ty,
            mutable: g.mutable,
        });
    }

    let mut exports = Vec::with_capacity(exported_fns.len());
    for export_name in exported_fns {
        let mangled_def = prod
            .bound
            .origins
            .iter()
            .find(|(_, (p, m, n))| p == package && m == module_id && n == *export_name)
            .map(|(sym, _)| format!("d_{sym}"));
        let expected_def = format!("d_{export_name}");
        let func = mir
            .funcs
            .iter()
            .find(|f| mangled_def.as_deref() == Some(f.name.as_str()) || f.name == expected_def)
            .ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-missing",
                    format!("exported function `{export_name}` not found in lowered MIR"),
                )
            })?;
        let sig = fn_sig_of(&mir, func.sig).ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.export-sig-mismatch",
                format!("function `{}` lacks FnSig", func.name),
            )
        })?;
        let mut params = Vec::with_capacity(sig.params.len());
        for &p in &sig.params {
            let ty = mir_type_to_service_type(mir.types.get(p as usize)).ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-sig-mismatch",
                    format!("export `{export_name}` has unsupported param MIR type #{p}"),
                )
            })?;
            params.push(ty);
        }
        let ret =
            mir_type_to_service_type(mir.types.get(sig.result as usize)).ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-sig-mismatch",
                    format!(
                        "export `{export_name}` has unsupported return MIR type #{}",
                        sig.result
                    ),
                )
            })?;
        exports.push(ExportFnSpec {
            export_name: (*export_name).to_string(),
            def_id: func.name.clone(),
            params,
            ret,
        });
    }

    let source_snapshot_hash = blake3_hex(source.as_bytes());
    let publisher = PublisherIdentity {
        publisher_id: "ace-checked-module/1".to_string(),
        compiler_digest: blake3_hex(b"ace-source-query/compile_package_product_auto/v1"),
        package_digest: blake3_hex(format!("{package}:{module_id}:1.0.0").as_bytes()),
        checker_id: "ace-checked-module/1".to_string(),
    };
    let inits: Vec<InitSpec> = init_names.into_iter().map(InitSpec::DefId).collect();
    let require_init = !inits.is_empty();
    let module_owner = mir.owner.module.clone();

    let artifact = PublishedServiceArtifact {
        publisher: publisher.clone(),
        source_snapshot_hash: source_snapshot_hash.clone(),
        config_id: config_id.to_string(),
        request_id: request_id.to_string(),
        generation,
        module_owner: module_owner.clone(),
        payload: ArtifactPayloadKind::ExecutableAbc {
            abc_bytes,
            abc_blake3: abc_blake3.clone(),
        },
        globals: globals.clone(),
        exports: exports.clone(),
        inits,
    };
    let expectation = TrustedServiceExpectation {
        expected_publisher: publisher,
        expected_source_snapshot_hash: source_snapshot_hash,
        expected_config_id: config_id.to_string(),
        expected_request_id: request_id.to_string(),
        expected_generation: generation,
        expected_module_owner: module_owner,
        expected_abc_blake3: Some(abc_blake3),
        required_globals: globals,
        required_exports: exports,
        require_init,
    };
    Ok((artifact, expectation))
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn schema_for_profile(profile: u16) -> &'static str {
    match profile {
        ace_av_core::contract::ABC_PROFILE_COLLECTIONS => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::ABC_PROFILE_OWNED => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::ABC_PROFILE_CLOSURES => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        ace_av_core::contract::ABC_PROFILE_DYNAMIC => ace_av_core::contract::MIR_DYNAMIC_SCHEMA,
        _ => ace_av_core::contract::MIR_DATA_SCHEMA,
    }
}

fn parse_m4ce_type(lane: &str, is_global: bool) -> Result<ServiceValueType, InProcessError> {
    match lane {
        "int" | "i32" => Ok(ServiceValueType::I32),
        "bool" => Ok(ServiceValueType::Bool),
        "i64" => Ok(ServiceValueType::I64),
        "u64" => Ok(ServiceValueType::U64),
        "f32" => Ok(ServiceValueType::F32),
        "f64" => Ok(ServiceValueType::F64),
        "char" => Ok(ServiceValueType::Char),
        "unit" => Ok(ServiceValueType::Unit),
        "Str" => Ok(ServiceValueType::Str),
        "str" => Ok(if is_global {
            ServiceValueType::Str
        } else {
            ServiceValueType::StrView
        }),
        "str_view" => Ok(ServiceValueType::StrView),
        other => Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.unsupported-type",
            format!("unsupported M4CE/1 type lane `{other}`"),
        )),
    }
}

fn find_mir_type_index(types: &[MirType], ty: ServiceValueType) -> Option<u32> {
    let want = match ty {
        ServiceValueType::Unit => MirType::Unit,
        ServiceValueType::Bool => MirType::Bool,
        ServiceValueType::I32 => MirType::I32,
        ServiceValueType::I64 => MirType::I64,
        ServiceValueType::U64 => MirType::U64,
        ServiceValueType::F32 => MirType::F32,
        ServiceValueType::F64 => MirType::F64,
        ServiceValueType::Char => MirType::Char,
        ServiceValueType::Str => MirType::Str,
        ServiceValueType::StrView => MirType::StrView,
    };
    types.iter().position(|t| *t == want).map(|i| i as u32)
}

fn mir_type_to_service_type(ty: Option<&MirType>) -> Option<ServiceValueType> {
    match ty? {
        MirType::Unit => Some(ServiceValueType::Unit),
        MirType::Bool => Some(ServiceValueType::Bool),
        MirType::I32 => Some(ServiceValueType::I32),
        MirType::I64 => Some(ServiceValueType::I64),
        MirType::U64 => Some(ServiceValueType::U64),
        MirType::F32 => Some(ServiceValueType::F32),
        MirType::F64 => Some(ServiceValueType::F64),
        MirType::Char => Some(ServiceValueType::Char),
        MirType::Str => Some(ServiceValueType::Str),
        MirType::StrView => Some(ServiceValueType::StrView),
        _ => None,
    }
}

fn fn_sig_of(module: &MirModule, sig_idx: u32) -> Option<&FnSig> {
    match module.types.get(sig_idx as usize) {
        Some(MirType::Fn(sig)) => Some(sig),
        _ => None,
    }
}

fn mir_param_matches(expected: ServiceValueType, actual: ServiceValueType) -> bool {
    expected == actual
        || matches!(
            (expected, actual),
            (ServiceValueType::StrView, ServiceValueType::Str)
                | (ServiceValueType::Str, ServiceValueType::StrView)
        )
}

fn arg_type_compatible(expected: ServiceValueType, actual: ServiceValueType) -> bool {
    expected == actual
        || matches!(
            (expected, actual),
            (ServiceValueType::Str, ServiceValueType::StrView)
        )
}

fn verify_export_against_decoded_mir(
    module: &MirModule,
    export: &ExportFnSpec,
) -> Result<(), InProcessError> {
    let func = module
        .funcs
        .iter()
        .find(|f| f.name == export.def_id)
        .ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.export-missing",
                format!(
                    "export `{}` def_id `{}` not present in decoded ABC",
                    export.export_name, export.def_id
                ),
            )
        })?;
    let sig = fn_sig_of(module, func.sig).ok_or_else(|| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.export-sig-mismatch",
            format!("export `{}` has non-function MIR sig", export.export_name),
        )
    })?;
    if sig.params.len() != export.params.len() {
        return Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.export-sig-mismatch",
            format!(
                "export `{}` decoded param count {} != declared {}",
                export.export_name,
                sig.params.len(),
                export.params.len()
            ),
        ));
    }
    for (idx, (&mir_p, &decl_p)) in sig.params.iter().zip(export.params.iter()).enumerate() {
        let actual_p =
            mir_type_to_service_type(module.types.get(mir_p as usize)).ok_or_else(|| {
                InProcessError::new(
                    InProcessErrorStage::Admission,
                    "inprocess.export-sig-mismatch",
                    format!(
                        "export `{}` param #{idx} has unsupported MIR type #{mir_p}",
                        export.export_name
                    ),
                )
            })?;
        if !mir_param_matches(decl_p, actual_p) {
            return Err(InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.export-sig-mismatch",
                format!(
                    "export `{}` param #{idx} decoded `{actual_p}` != declared `{decl_p}`",
                    export.export_name
                ),
            ));
        }
    }
    let actual_ret =
        mir_type_to_service_type(module.types.get(sig.result as usize)).ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::Admission,
                "inprocess.export-sig-mismatch",
                format!(
                    "export `{}` has unsupported decoded return MIR type #{}",
                    export.export_name, sig.result
                ),
            )
        })?;
    if actual_ret != export.ret {
        return Err(InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.export-sig-mismatch",
            format!(
                "export `{}` decoded return `{actual_ret}` != declared `{}`",
                export.export_name, export.ret
            ),
        ));
    }
    Ok(())
}

fn link_snapshot(
    codes: &[Arc<FunctionCode>],
    entry_def_id: &str,
    generation: u64,
    producer_mir: &MirModule,
    init_names: &[String],
) -> Result<ProgramSnapshot, InProcessError> {
    let span_maps = vec![SpanSegments::default(); codes.len()];
    ProgramSnapshot::link_with_checked_globals(
        codes.to_vec(),
        entry_def_id,
        generation,
        span_maps,
        producer_mir,
        init_names,
    )
    .map_err(|e| {
        InProcessError::new(
            InProcessErrorStage::Admission,
            "inprocess.link-failed",
            format!("ProgramSnapshot::link_with_checked_globals failed: {e}"),
        )
    })
}

fn verify_target_matches_instance(
    target: &PermitVerifyTarget,
    inst: &LiveInstance,
) -> Result<(), InProcessError> {
    if target.operation == PermitOperation::CompileTimeEval {
        return Err(InProcessError::new(
            InProcessErrorStage::PreDispatch,
            "authority.operation-mismatch",
            "compile-time evaluation permit (`ct.eval`) cannot authorize runtime in-process dispatch",
        ));
    }
    if target.instance_id != inst.instance_id {
        return Err(InProcessError::new(
            InProcessErrorStage::PreDispatch,
            "authority.instance-mismatch",
            format!(
                "permit target instance `{}` != live instance `{}`",
                target.instance_id, inst.instance_id
            ),
        ));
    }
    if target.published_result_gen != inst.unit.generation {
        return Err(InProcessError::new(
            InProcessErrorStage::PreDispatch,
            "authority.published-gen-mismatch",
            format!(
                "permit target gen {} != live instance gen {}",
                target.published_result_gen, inst.unit.generation
            ),
        ));
    }
    if target.source_snapshot_hash != inst.unit.source_snapshot_hash {
        return Err(InProcessError::new(
            InProcessErrorStage::PreDispatch,
            "authority.snapshot-mismatch",
            format!(
                "permit target snapshot `{}` != live instance snapshot `{}`",
                target.source_snapshot_hash, inst.unit.source_snapshot_hash
            ),
        ));
    }
    Ok(())
}

fn extract_global_str_handle(
    inst: &LiveInstance,
    global_name: &str,
) -> Result<StrHandle, InProcessError> {
    let slot = inst
        .unit
        .globals
        .iter()
        .find(|g| g.name == global_name)
        .ok_or_else(|| {
            InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.global-missing",
                format!(
                    "global `{global_name}` not found in instance `{}`",
                    inst.instance_id
                ),
            )
        })?;
    if slot.ty != ServiceValueType::Str {
        return Err(InProcessError::new(
            InProcessErrorStage::View,
            "inprocess.global-type-mismatch",
            format!(
                "global `{global_name}` has type `{}`, expected `Str`",
                slot.ty
            ),
        ));
    }
    let cells = inst.snapshot.global_cells();
    let val = cells.get(slot.index).ok_or_else(|| {
        InProcessError::new(
            InProcessErrorStage::View,
            "inprocess.global-oob",
            format!("global cell #{} missing", slot.index),
        )
    })?;
    match val {
        AvValue::Str(h) => Ok(h.clone()),
        AvValue::I32(0) if !inst.snapshot.initialized() => Ok(StrHandle::detached(Box::from([]))),
        other => Err(InProcessError::new(
            InProcessErrorStage::View,
            "inprocess.global-type-mismatch",
            format!(
                "global `{global_name}` holds `{}` instead of `Str`",
                other.type_name()
            ),
        )),
    }
}

fn snapshot_globals(
    snap: &ProgramSnapshot,
    declared_globals: &[GlobalSlotSpec],
) -> Result<Vec<ServiceValue>, InProcessError> {
    let initialized = snap.initialized();
    snap.global_cells()
        .into_iter()
        .enumerate()
        .map(|(idx, v)| match v {
            AvValue::Unit => Ok(ServiceValue::Unit),
            AvValue::Bool(b) => Ok(ServiceValue::Bool(b)),
            AvValue::I32(0)
                if !initialized
                    && declared_globals
                        .get(idx)
                        .is_some_and(|g| g.ty == ServiceValueType::Str) =>
            {
                Ok(ServiceValue::Str(String::new()))
            }
            AvValue::I32(n) => Ok(ServiceValue::I32(n)),
            AvValue::I64(n) => Ok(ServiceValue::I64(n)),
            AvValue::U64(n) => Ok(ServiceValue::U64(n)),
            AvValue::F32(f) => Ok(ServiceValue::F32(f)),
            AvValue::F64(f) => Ok(ServiceValue::F64(f)),
            AvValue::Char(c) => Ok(ServiceValue::Char(c)),
            AvValue::Str(h) => {
                let s = String::from_utf8(h.bytes().to_vec()).map_err(|_| {
                    InProcessError::new(
                        InProcessErrorStage::View,
                        "inprocess.invalid-encoding",
                        format!("global #{idx} Str cell contains invalid UTF-8"),
                    )
                })?;
                Ok(ServiceValue::Str(s))
            }
            other => Err(InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.unsupported-type",
                format!(
                    "global #{idx} holds unsupported value `{}`",
                    other.type_name()
                ),
            )),
        })
        .collect()
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}
