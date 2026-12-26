//! PLAN-1476 (M6 B3): Neutral in-process service value, ownership, view,
//! publication expectation, metrics, and error contracts.
//!
//! Architectural boundaries:
//!   * Lives in neutral `auto-host-runtime` with ZERO dependencies on
//!     `ace-core`, `auto-lang-ace-host`, `ace-av`, `ace-av-core`, UI, or
//!     test crates (L04).
//!   * Never exposes raw pointers, Rust container layout assumptions,
//!     `ProgramSnapshot`, or `AvValue` across the public boundary.
//!   * Expresses read-only scoped borrows (`ScopedStrView` + `BorrowViewToken`),
//!     explicit detached copies, and zero-copy ownership transfers
//!     (`OwnedServiceStr`) with exact last-owner drop accounting.

use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::service_session::is_hex64;

/// Compute canonical lowercase 64-hex BLAKE3 digest for artifact binding.
pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

// ---------------------------------------------------------------------------
// Neutral value & type contracts
// ---------------------------------------------------------------------------

/// Neutral value types crossing the in-process Rust <-> Auto boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceValueType {
    Unit,
    Bool,
    I32,
    I64,
    U64,
    F32,
    F64,
    Char,
    /// Owned UTF-8 text (non-scalar; may contain embedded NUL bytes).
    Str,
    /// Borrowed UTF-8 text view (valid only within the active call scope).
    StrView,
}

impl ServiceValueType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Bool => "bool",
            Self::I32 => "int",
            Self::I64 => "i64",
            Self::U64 => "u64",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::Char => "char",
            Self::Str => "Str",
            Self::StrView => "str",
        }
    }

    pub fn is_non_scalar(self) -> bool {
        matches!(self, Self::Str | Self::StrView)
    }
}

impl fmt::Display for ServiceValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Typed argument passed into an in-process Auto export.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ServiceArg<'a> {
    Unit,
    Bool(bool),
    I32(i32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Char(char),
    /// Borrowed UTF-8 byte slice (validated before dispatch; NUL is valid data).
    StrView(&'a [u8]),
}

impl<'a> ServiceArg<'a> {
    pub fn str_view(s: &'a str) -> Self {
        Self::StrView(s.as_bytes())
    }

    pub fn value_type(&self) -> ServiceValueType {
        match self {
            Self::Unit => ServiceValueType::Unit,
            Self::Bool(_) => ServiceValueType::Bool,
            Self::I32(_) => ServiceValueType::I32,
            Self::I64(_) => ServiceValueType::I64,
            Self::U64(_) => ServiceValueType::U64,
            Self::F32(_) => ServiceValueType::F32,
            Self::F64(_) => ServiceValueType::F64,
            Self::Char(_) => ServiceValueType::Char,
            Self::StrView(_) => ServiceValueType::StrView,
        }
    }
}

/// Detached plain value snapshot (scalars or detached UTF-8 text).
#[derive(Debug, Clone, PartialEq)]
pub enum ServiceValue {
    Unit,
    Bool(bool),
    I32(i32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Char(char),
    Str(String),
}

impl ServiceValue {
    pub fn value_type(&self) -> ServiceValueType {
        match self {
            Self::Unit => ServiceValueType::Unit,
            Self::Bool(_) => ServiceValueType::Bool,
            Self::I32(_) => ServiceValueType::I32,
            Self::I64(_) => ServiceValueType::I64,
            Self::U64(_) => ServiceValueType::U64,
            Self::F32(_) => ServiceValueType::F32,
            Self::F64(_) => ServiceValueType::F64,
            Self::Char(_) => ServiceValueType::Char,
            Self::Str(_) => ServiceValueType::Str,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::I32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn byte_len(&self) -> usize {
        match self {
            Self::Str(s) => s.len(),
            _ => 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Ownership, view, transfer, copy, and real drop-accounting contracts
// ---------------------------------------------------------------------------

/// How an exported non-scalar result crosses the in-process boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultTransferPolicy {
    /// Read-only scoped borrow only (caller reads inside hook; no detached copy
    /// or ownership transfer escapes the call).
    BorrowOnly,
    /// Copy bytes into a fresh host-owned detached buffer under `max_result_bytes`.
    CopyDetached,
    /// Zero-copy ownership transfer of the underlying runtime buffer under
    /// `max_result_bytes` (retains original buffer address until last drop).
    TransferOwned,
}

/// Observed ownership mode of an owned handle or drop record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultOwnershipMode {
    BorrowedView,
    CopiedDetached,
    TransferredOwned,
}

/// Record emitted exactly once when an owned handle releases its final backing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropRecord {
    pub handle_id: u64,
    pub mode: ResultOwnershipMode,
    pub byte_len: usize,
    pub byte_addr: usize,
    pub origin_instance: String,
    pub origin_generation: u64,
}

/// Opaque trait implemented by concrete host runtimes (e.g. `auto-lang-ace-host`
/// wrapping `ace_av_core::contract::StrHandle`) or detached byte buffers so
/// `OwnedServiceStr` holds real runtime ownership without exposing `AvValue`.
pub trait OwnedStrBacking: fmt::Debug {
    fn as_bytes(&self) -> &[u8];
    fn byte_addr(&self) -> usize {
        self.as_bytes().as_ptr() as usize
    }
}

#[derive(Debug)]
struct DetachedBytesBacking {
    bytes: Box<[u8]>,
}

impl OwnedStrBacking for DetachedBytesBacking {
    fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Shared ownership & view lifecycle accounting attached to a service host.
#[derive(Debug, Default)]
pub struct OwnershipLedger {
    next_handle_id: AtomicU64,
    next_view_id: AtomicU64,
    live_owned_bytes: AtomicUsize,
    active_views: AtomicUsize,
    total_views_minted: AtomicU64,
    total_transfers: AtomicU64,
    total_copies: AtomicU64,
    total_drops: AtomicU64,
    drop_records: Mutex<Vec<DropRecord>>,
}

impl OwnershipLedger {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn next_handle_id(&self) -> u64 {
        self.next_handle_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn next_view_id(&self) -> u64 {
        self.next_view_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn record_view_enter(&self) {
        self.total_views_minted.fetch_add(1, Ordering::Relaxed);
        self.active_views.fetch_add(1, Ordering::AcqRel);
    }

    pub fn record_view_exit(&self) {
        self.active_views.fetch_sub(1, Ordering::AcqRel);
    }

    pub fn live_owned_bytes(&self) -> usize {
        self.live_owned_bytes.load(Ordering::Acquire)
    }

    pub fn active_views(&self) -> usize {
        self.active_views.load(Ordering::Acquire)
    }

    pub fn total_views_minted(&self) -> u64 {
        self.total_views_minted.load(Ordering::Relaxed)
    }

    pub fn total_transfers(&self) -> u64 {
        self.total_transfers.load(Ordering::Relaxed)
    }

    pub fn total_copies(&self) -> u64 {
        self.total_copies.load(Ordering::Relaxed)
    }

    pub fn total_drops(&self) -> u64 {
        self.total_drops.load(Ordering::Relaxed)
    }

    pub fn drop_records(&self) -> Vec<DropRecord> {
        self.drop_records
            .lock()
            .expect("ownership ledger drop records")
            .clone()
    }
}

/// Independent read-only owned string handle returned across the boundary.
///
/// * Intentionally move-only (not `Copy` and not implicitly `Clone`).
/// * Survives dropping the source input, replacing the producing instance, and
///   shutting down the service host until its own final `Drop`.
/// * Cannot be used to re-dispatch into any service instance.
/// * On `Drop`, releases its backing storage (`Box<dyn OwnedStrBacking>`) and
///   records exact 1x drop accounting in `OwnershipLedger`.
#[derive(Debug)]
pub struct OwnedServiceStr {
    handle_id: u64,
    mode: ResultOwnershipMode,
    origin_instance: String,
    origin_generation: u64,
    byte_len: usize,
    byte_addr: usize,
    backing: Option<Box<dyn OwnedStrBacking>>,
    ledger: Arc<OwnershipLedger>,
}

impl OwnedServiceStr {
    /// Construct a zero-copy transferred handle wrapping a runtime-owned backing.
    pub fn from_transferred(
        backing: Box<dyn OwnedStrBacking>,
        origin_instance: impl Into<String>,
        origin_generation: u64,
        max_bytes: usize,
        ledger: Arc<OwnershipLedger>,
    ) -> Result<Self, InProcessError> {
        let bytes = backing.as_bytes();
        let byte_len = bytes.len();
        if byte_len > max_bytes {
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.budget-exceeded",
                format!("transferred result of {byte_len} bytes exceeds budget {max_bytes}"),
            ));
        }
        if std::str::from_utf8(bytes).is_err() {
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.invalid-encoding",
                "transferred string result is not valid UTF-8",
            ));
        }
        let byte_addr = backing.byte_addr();
        let handle_id = ledger.next_handle_id();
        ledger
            .live_owned_bytes
            .fetch_add(byte_len, Ordering::AcqRel);
        ledger.total_transfers.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            handle_id,
            mode: ResultOwnershipMode::TransferredOwned,
            origin_instance: origin_instance.into(),
            origin_generation,
            byte_len,
            byte_addr,
            backing: Some(backing),
            ledger,
        })
    }

    /// Construct an explicit detached copy under `max_bytes` (with optional
    /// fault injection for allocation-failure negative controls).
    pub fn from_copied_bytes(
        bytes: &[u8],
        origin_instance: impl Into<String>,
        origin_generation: u64,
        max_bytes: usize,
        fail_alloc: bool,
        ledger: Arc<OwnershipLedger>,
    ) -> Result<Self, InProcessError> {
        let byte_len = bytes.len();
        if byte_len > max_bytes {
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.budget-exceeded",
                format!("copied result of {byte_len} bytes exceeds budget {max_bytes}"),
            ));
        }
        if std::str::from_utf8(bytes).is_err() {
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.invalid-encoding",
                "copied string result is not valid UTF-8",
            ));
        }
        if fail_alloc {
            return Err(InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.alloc-failed",
                format!("injected host copy allocation failure for {byte_len} bytes"),
            ));
        }
        let mut vec = Vec::new();
        vec.try_reserve_exact(byte_len).map_err(|_| {
            InProcessError::new(
                InProcessErrorStage::PreCommit,
                "inprocess.alloc-failed",
                format!("host copy allocation failed for {byte_len} bytes"),
            )
        })?;
        vec.extend_from_slice(bytes);
        let boxed = vec.into_boxed_slice();
        let backing: Box<dyn OwnedStrBacking> = Box::new(DetachedBytesBacking { bytes: boxed });
        let byte_addr = backing.byte_addr();
        let handle_id = ledger.next_handle_id();
        ledger
            .live_owned_bytes
            .fetch_add(byte_len, Ordering::AcqRel);
        ledger.total_copies.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            handle_id,
            mode: ResultOwnershipMode::CopiedDetached,
            origin_instance: origin_instance.into(),
            origin_generation,
            byte_len,
            byte_addr,
            backing: Some(backing),
            ledger,
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.backing
            .as_deref()
            .map(OwnedStrBacking::as_bytes)
            .unwrap_or(&[])
    }

    pub fn as_str(&self) -> Result<&str, InProcessError> {
        std::str::from_utf8(self.as_bytes()).map_err(|_| {
            InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.invalid-encoding",
                "owned string handle contains invalid UTF-8",
            )
        })
    }

    pub fn byte_len(&self) -> usize {
        self.byte_len
    }

    pub fn byte_addr(&self) -> usize {
        self.byte_addr
    }

    pub fn handle_id(&self) -> u64 {
        self.handle_id
    }

    pub fn ownership_mode(&self) -> ResultOwnershipMode {
        self.mode
    }

    pub fn origin_instance(&self) -> &str {
        &self.origin_instance
    }

    pub fn origin_generation(&self) -> u64 {
        self.origin_generation
    }

    /// Explicitly copy into a brand-new detached buffer bounded by `max_bytes`.
    pub fn copy_detached(&self, max_bytes: usize) -> Result<Self, InProcessError> {
        Self::from_copied_bytes(
            self.as_bytes(),
            self.origin_instance.clone(),
            self.origin_generation,
            max_bytes,
            false,
            Arc::clone(&self.ledger),
        )
    }
}

impl Drop for OwnedServiceStr {
    fn drop(&mut self) {
        // Drop the real backing FIRST (which drops the underlying AV StrHandle
        // when transferred) and then record the exact 1x release.
        let _ = self.backing.take();
        self.ledger
            .live_owned_bytes
            .fetch_sub(self.byte_len, Ordering::AcqRel);
        self.ledger.total_drops.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut log) = self.ledger.drop_records.lock() {
            log.push(DropRecord {
                handle_id: self.handle_id,
                mode: self.mode,
                byte_len: self.byte_len,
                byte_addr: self.byte_addr,
                origin_instance: self.origin_instance.clone(),
                origin_generation: self.origin_generation,
            });
        }
    }
}

/// Typed value returned from an in-process dispatch.
#[derive(Debug)]
pub enum OwnedServiceValue {
    Unit,
    Bool(bool),
    I32(i32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Char(char),
    Str(OwnedServiceStr),
}

impl OwnedServiceValue {
    pub fn value_type(&self) -> ServiceValueType {
        match self {
            Self::Unit => ServiceValueType::Unit,
            Self::Bool(_) => ServiceValueType::Bool,
            Self::I32(_) => ServiceValueType::I32,
            Self::I64(_) => ServiceValueType::I64,
            Self::U64(_) => ServiceValueType::U64,
            Self::F32(_) => ServiceValueType::F32,
            Self::F64(_) => ServiceValueType::F64,
            Self::Char(_) => ServiceValueType::Char,
            Self::Str(_) => ServiceValueType::Str,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::I32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str_handle(&self) -> Option<&OwnedServiceStr> {
        match self {
            Self::Str(h) => Some(h),
            _ => None,
        }
    }

    pub fn into_str_handle(self) -> Option<OwnedServiceStr> {
        match self {
            Self::Str(h) => Some(h),
            _ => None,
        }
    }
}

/// Opaque runtime identity of a scoped read-only view.
///
/// Can be retained after a borrow scope exits ONLY as a token to verify that
/// expired/stale/wrong-generation view reads are rejected without dereference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowViewToken {
    view_id: u64,
    service_id: u64,
    instance_id: String,
    generation: u64,
    byte_len: usize,
    byte_addr: usize,
}

impl BorrowViewToken {
    pub fn new_internal(
        view_id: u64,
        service_id: u64,
        instance_id: String,
        generation: u64,
        byte_len: usize,
        byte_addr: usize,
    ) -> Self {
        Self {
            view_id,
            service_id,
            instance_id,
            generation,
            byte_len,
            byte_addr,
        }
    }

    pub fn view_id(&self) -> u64 {
        self.view_id
    }

    pub fn service_id(&self) -> u64 {
        self.service_id
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn byte_len(&self) -> usize {
        self.byte_len
    }

    pub fn byte_addr(&self) -> usize {
        self.byte_addr
    }
}

/// Read-only borrowed string view valid strictly inside the active borrow scope.
///
/// Compile-time lifetime `'a` prevents escaping the borrow callback; runtime
/// view-table revocation ensures any saved `BorrowViewToken` is rejected as
/// expired immediately when the scope exits.
#[derive(Debug)]
pub struct ScopedStrView<'a> {
    token: BorrowViewToken,
    bytes: &'a [u8],
}

impl<'a> ScopedStrView<'a> {
    pub fn new_internal(token: BorrowViewToken, bytes: &'a [u8]) -> Self {
        Self { token, bytes }
    }

    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn as_str(&self) -> Result<&'a str, InProcessError> {
        std::str::from_utf8(self.bytes).map_err(|_| {
            InProcessError::new(
                InProcessErrorStage::View,
                "inprocess.invalid-encoding",
                "borrowed view contains invalid UTF-8",
            )
        })
    }

    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    pub fn byte_addr(&self) -> usize {
        self.bytes.as_ptr() as usize
    }

    pub fn token(&self) -> BorrowViewToken {
        self.token.clone()
    }
}

// ---------------------------------------------------------------------------
// Publication & trusted expectation contracts
// ---------------------------------------------------------------------------

/// Publisher identity matching PLAN-1475 / M4CE/1 / checked-module provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublisherIdentity {
    pub publisher_id: String,
    pub compiler_digest: String,
    pub package_digest: String,
    pub checker_id: String,
}

impl PublisherIdentity {
    pub fn validate(&self, stage: InProcessErrorStage) -> Result<(), InProcessError> {
        if self.publisher_id.trim().is_empty() {
            return Err(InProcessError::new(
                stage,
                "inprocess.missing-field",
                "publisher_id must be non-empty",
            ));
        }
        if !is_hex64(&self.compiler_digest) {
            return Err(InProcessError::new(
                stage,
                "inprocess.publisher-invalid",
                format!(
                    "compiler_digest `{}` is not a 64-hex BLAKE3 digest",
                    self.compiler_digest
                ),
            ));
        }
        if !is_hex64(&self.package_digest) {
            return Err(InProcessError::new(
                stage,
                "inprocess.publisher-invalid",
                format!(
                    "package_digest `{}` is not a 64-hex BLAKE3 digest",
                    self.package_digest
                ),
            ));
        }
        if self.checker_id.trim().is_empty() {
            return Err(InProcessError::new(
                stage,
                "inprocess.missing-field",
                "checker_id must be non-empty",
            ));
        }
        Ok(())
    }
}

/// Whether a published artifact carries executable verified ABC or check-only
/// diagnostic output (check-only components MUST NOT be instantiated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactPayloadKind {
    ExecutableAbc {
        abc_bytes: Vec<u8>,
        abc_blake3: String,
    },
    CheckOnlyDiagnostics {
        diag_count: usize,
    },
}

/// Declared module global cell specification checked against decoded MIR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalSlotSpec {
    pub index: usize,
    pub name: String,
    pub ty: ServiceValueType,
    pub mutable: bool,
}

/// Declared exported callable function checked against decoded MIR signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFnSpec {
    pub export_name: String,
    pub def_id: String,
    pub params: Vec<ServiceValueType>,
    pub ret: ServiceValueType,
}

/// Module initializer reference (by function def_id or decoded function index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitSpec {
    DefId(String),
    FuncIndex(usize),
}

/// Neutral published service artifact submitted for admission & linking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedServiceArtifact {
    pub publisher: PublisherIdentity,
    pub source_snapshot_hash: String,
    pub config_id: String,
    pub request_id: String,
    pub generation: u64,
    pub module_owner: String,
    pub payload: ArtifactPayloadKind,
    pub globals: Vec<GlobalSlotSpec>,
    pub exports: Vec<ExportFnSpec>,
    pub inits: Vec<InitSpec>,
}

/// Host-side trusted expectations verified against BOTH artifact metadata AND
/// the actually decoded MIR/ABC payload before instantiation or dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedServiceExpectation {
    pub expected_publisher: PublisherIdentity,
    pub expected_source_snapshot_hash: String,
    pub expected_config_id: String,
    pub expected_request_id: String,
    pub expected_generation: u64,
    pub expected_module_owner: String,
    pub expected_abc_blake3: Option<String>,
    pub required_globals: Vec<GlobalSlotSpec>,
    pub required_exports: Vec<ExportFnSpec>,
    pub require_init: bool,
}

// ---------------------------------------------------------------------------
// Instance ticket, dispatch budgets, outcomes, metrics, and errors
// ---------------------------------------------------------------------------

/// Opaque ticket bound to one live instance epoch & generation.
///
/// Replacing or closing an instance immediately invalidates older tickets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceTicket {
    service_id: u64,
    instance_id: String,
    instance_epoch: u64,
    generation: u64,
    snapshot_hash: String,
    abc_blake3: String,
}

impl InstanceTicket {
    pub fn new_internal(
        service_id: u64,
        instance_id: String,
        instance_epoch: u64,
        generation: u64,
        snapshot_hash: String,
        abc_blake3: String,
    ) -> Self {
        Self {
            service_id,
            instance_id,
            instance_epoch,
            generation,
            snapshot_hash,
            abc_blake3,
        }
    }

    pub fn service_id(&self) -> u64 {
        self.service_id
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn instance_epoch(&self) -> u64 {
        self.instance_epoch
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn snapshot_hash(&self) -> &str {
        &self.snapshot_hash
    }

    pub fn abc_blake3(&self) -> &str {
        &self.abc_blake3
    }
}

/// Explicit per-dispatch resource & fault-injection budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispatchBudget {
    /// Maximum owned/copied non-scalar result byte budget.
    pub max_result_bytes: usize,
    /// AV instruction step cap.
    pub max_steps: u64,
    /// AV live slot bytes cap.
    pub max_slot_bytes: usize,
    /// Optional AV allocation fault seam (`ExecLimits::fault_after_allocs`).
    pub fault_after_allocs: Option<u64>,
    /// Optional host copy allocation failure injection (negative control).
    pub fail_host_copy_alloc: bool,
}

impl Default for DispatchBudget {
    fn default() -> Self {
        Self {
            max_result_bytes: 64 * 1024,
            max_steps: 1_000_000,
            max_slot_bytes: 8 * 1024 * 1024,
            fault_after_allocs: None,
            fail_host_copy_alloc: false,
        }
    }
}

/// Committed result of one in-process dispatch.
#[derive(Debug)]
pub struct DispatchOutcome {
    pub value: OwnedServiceValue,
    pub globals_snapshot: Vec<ServiceValue>,
    pub av_execution_seq: u64,
    pub steps: u64,
    pub borrowed_view_addr: Option<usize>,
    pub borrowed_view_token: Option<BorrowViewToken>,
}

/// Observable runtime counters for an `InProcessServiceHost`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InProcessServiceMetrics {
    pub check_ops: u64,
    pub inprocess_dispatches: u64,
    pub rejected_pre_dispatch: u64,
    pub rejected_pre_commit: u64,
    pub rolled_back_updates: u64,
    pub external_process_spawns: u64,
    pub live_instances: usize,
    pub active_call_leases: usize,
    pub active_views: usize,
    pub total_views_minted: u64,
    pub total_transfers: u64,
    pub total_copies: u64,
    pub total_drops: u64,
    pub live_owned_bytes: usize,
    pub last_av_execution_seq: u64,
}

/// Rejection/failure stage for deterministic auditability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InProcessErrorStage {
    Admission,
    PreDispatch,
    Execution,
    PreCommit,
    View,
    Lifecycle,
}

impl InProcessErrorStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admission => "admission",
            Self::PreDispatch => "pre-dispatch",
            Self::Execution => "execution",
            Self::PreCommit => "pre-commit",
            Self::View => "view",
            Self::Lifecycle => "lifecycle",
        }
    }
}

impl fmt::Display for InProcessErrorStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Named error returned across the neutral in-process service boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InProcessError {
    pub stage: InProcessErrorStage,
    pub code: &'static str,
    pub message: String,
}

impl InProcessError {
    pub fn new(stage: InProcessErrorStage, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            stage,
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for InProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.stage, self.code, self.message)
    }
}

impl std::error::Error for InProcessError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_str_budget_encoding_copy_and_exact_drop_accounting() {
        let ledger = OwnershipLedger::new();
        let payload = "A中😀\0";
        assert_eq!(payload.len(), 9);

        // Off-by-1 budget rejected before allocation.
        let err = OwnedServiceStr::from_copied_bytes(
            payload.as_bytes(),
            "inst-a",
            1,
            8,
            false,
            Arc::clone(&ledger),
        )
        .unwrap_err();
        assert_eq!(err.code, "inprocess.budget-exceeded");
        assert_eq!(ledger.live_owned_bytes(), 0);
        assert_eq!(ledger.total_copies(), 0);

        // Invalid UTF-8 rejected.
        let bad = OwnedServiceStr::from_copied_bytes(
            &[0xFF, 0xFE],
            "inst-a",
            1,
            64,
            false,
            Arc::clone(&ledger),
        )
        .unwrap_err();
        assert_eq!(bad.code, "inprocess.invalid-encoding");

        // Injected alloc failure rejected with zero leak.
        let oom = OwnedServiceStr::from_copied_bytes(
            payload.as_bytes(),
            "inst-a",
            1,
            9,
            true,
            Arc::clone(&ledger),
        )
        .unwrap_err();
        assert_eq!(oom.code, "inprocess.alloc-failed");
        assert_eq!(ledger.live_owned_bytes(), 0);

        // Exact 9-byte budget succeeds and drops cleanly once.
        let h1 = OwnedServiceStr::from_copied_bytes(
            payload.as_bytes(),
            "inst-a",
            1,
            9,
            false,
            Arc::clone(&ledger),
        )
        .expect("exact budget copy");
        assert_eq!(h1.as_str().unwrap(), payload);
        assert_eq!(h1.byte_len(), 9);
        assert_eq!(ledger.live_owned_bytes(), 9);
        assert_eq!(ledger.total_copies(), 1);
        assert_eq!(ledger.total_drops(), 0);

        let h2 = h1.copy_detached(9).expect("detached clone");
        assert_ne!(h1.byte_addr(), h2.byte_addr());
        assert_eq!(ledger.live_owned_bytes(), 18);
        assert_eq!(ledger.total_copies(), 2);

        drop(h1);
        assert_eq!(ledger.live_owned_bytes(), 9);
        assert_eq!(ledger.total_drops(), 1);
        assert_eq!(h2.as_str().unwrap(), payload);

        drop(h2);
        assert_eq!(ledger.live_owned_bytes(), 0);
        assert_eq!(ledger.total_drops(), 2);
        assert_eq!(ledger.drop_records().len(), 2);
    }
}
