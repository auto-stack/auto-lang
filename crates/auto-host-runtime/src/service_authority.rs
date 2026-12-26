//! PLAN-1478 (M6 B4): Neutral host-owned service execution authority.
//!
//! Architectural boundaries:
//!   * Lives in neutral `auto-host-runtime` with ZERO dependencies on
//!     `ace-core`, `auto-lang-ace-host`, `ace-av`, `ace-source-query`,
//!     `ace-source-cte`, UI, or test crates (L04).
//!   * Separates read-only check/hold/query results from execution authority:
//!     passing `M5PS/1`, `M4CE/1`, or semantic query checks NEVER grants an
//!     execution permit.
//!   * Permits (`ServiceExecPermit`) are opaque, host-minted, registry-bound,
//!     and intentionally non-serializable: diagnostics, ABC payloads, frozen
//!     pages, and cross-process requests cannot self-issue or persist permits.
//!   * Integrates with PLAN-1475's `ConnectionInvalidation` and `SessionIdentity`
//!     so disconnect/timeout/reconnect immediately blocks both new execution and
//!     late-arrival publication, while read-only holds continue to release
//!     cleanly via PLAN-1475 without granting execution.
//!   * Supports UI-296 generated-product verification execution bound to exact
//!     `candidate_artifact_digest` without depending on PLAN-1476's in-process
//!     ABC execution entry.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use crate::ace_impl::AceImplChoice;
use crate::service_session::{ConnectionInvalidation, SessionIdentity};

static NEXT_REGISTRY_ID: AtomicU64 = AtomicU64::new(1);

// ---------------------------------------------------------------------------
// Execution operations & bound scope
// ---------------------------------------------------------------------------

/// Service operation class authorized by a `ServiceExecPermit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PermitOperation {
    /// AGE checked event dispatch execution.
    AgeDispatch,
    /// Component checked send/handler execution.
    ComponentExecute,
    /// Component generated-product verification execution (UI-296; requires
    /// binding `candidate_artifact_digest` to exact candidate artifact identity).
    ComponentVerifyProduct,
    /// Compile-time evaluation and frozen-result consumption/publication.
    CompileTimeEval,
}

impl PermitOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AgeDispatch => "age.dispatch",
            Self::ComponentExecute => "component.execute",
            Self::ComponentVerifyProduct => "component.verify-product",
            Self::CompileTimeEval => "ct.eval",
        }
    }

    /// True if this operation requires binding an explicit non-empty
    /// `candidate_artifact_digest` (UI-296).
    pub fn requires_candidate_artifact_digest(self) -> bool {
        matches!(self, Self::ComponentVerifyProduct)
    }
}

impl fmt::Display for PermitOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Exact immutable execution scope bound into a host-issued permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermitScope {
    pub holder: String,
    pub operation: PermitOperation,
    pub impl_choice: AceImplChoice,
    pub connection_gen: u64,
    pub session_id: String,
    pub open_gen: u64,
    pub instance_id: String,
    pub source_snapshot_hash: String,
    pub published_result_gen: u64,
    /// Optional candidate generated-product identity digest (required for
    /// `PermitOperation::ComponentVerifyProduct` so swapping the generated
    /// candidate artifact on the same snapshot invalidates prior permits).
    pub candidate_artifact_digest: Option<String>,
}

impl PermitScope {
    pub fn validate(&self) -> Result<(), AuthorityError> {
        if self.holder.trim().is_empty() {
            return Err(AuthorityError::InvalidScope {
                field: "holder",
                reason: "holder must be non-empty".into(),
            });
        }
        if self.connection_gen == 0 {
            return Err(AuthorityError::InvalidScope {
                field: "connection_gen",
                reason: "connection_gen must be non-zero".into(),
            });
        }
        if self.session_id.trim().is_empty() {
            return Err(AuthorityError::InvalidScope {
                field: "session_id",
                reason: "session_id must be non-empty".into(),
            });
        }
        if self.open_gen == 0 {
            return Err(AuthorityError::InvalidScope {
                field: "open_gen",
                reason: "open_gen must be non-zero".into(),
            });
        }
        if self.instance_id.trim().is_empty() {
            return Err(AuthorityError::InvalidScope {
                field: "instance_id",
                reason: "instance_id must be non-empty".into(),
            });
        }
        if self.source_snapshot_hash.trim().is_empty() {
            return Err(AuthorityError::InvalidScope {
                field: "source_snapshot_hash",
                reason: "source_snapshot_hash must be non-empty".into(),
            });
        }
        if self.published_result_gen == 0 {
            return Err(AuthorityError::InvalidScope {
                field: "published_result_gen",
                reason: "published_result_gen must be non-zero".into(),
            });
        }
        match &self.candidate_artifact_digest {
            Some(digest) if digest.trim().is_empty() => {
                return Err(AuthorityError::InvalidScope {
                    field: "candidate_artifact_digest",
                    reason: "candidate_artifact_digest cannot be empty when present".into(),
                });
            }
            None if self.operation.requires_candidate_artifact_digest() => {
                return Err(AuthorityError::InvalidScope {
                    field: "candidate_artifact_digest",
                    reason: format!(
                        "operation `{}` requires an explicit candidate_artifact_digest",
                        self.operation
                    ),
                });
            }
            _ => {}
        }
        Ok(())
    }
}

/// Request handed by trusted host code to `HostAuthorityRegistry::grant`.
#[derive(Debug, Clone)]
pub struct PermitGrantRequest {
    pub scope: PermitScope,
    pub connection_invalidation: Option<ConnectionInvalidation>,
    pub expires_at: Option<Instant>,
    pub max_uses: Option<u64>,
}

impl PermitGrantRequest {
    pub fn new(scope: PermitScope) -> Self {
        Self {
            scope,
            connection_invalidation: None,
            expires_at: None,
            max_uses: None,
        }
    }

    /// Construct a grant request bound directly to a PLAN-1475 `SessionIdentity`
    /// (carrying its `connection_gen`, `impl_choice`, `owner`, and live
    /// `ConnectionInvalidation` signal).
    pub fn for_session(
        session: &SessionIdentity,
        operation: PermitOperation,
        open_gen: u64,
        instance_id: impl Into<String>,
        source_snapshot_hash: impl Into<String>,
        published_result_gen: u64,
    ) -> Self {
        let scope = PermitScope {
            holder: session.owner.clone(),
            operation,
            impl_choice: session.impl_choice,
            connection_gen: session.connection_gen,
            session_id: format!("{}:{}", session.owner, session.wire_token),
            open_gen,
            instance_id: instance_id.into(),
            source_snapshot_hash: source_snapshot_hash.into(),
            published_result_gen,
            candidate_artifact_digest: None,
        };
        Self {
            scope,
            connection_invalidation: Some(session.invalidation.clone()),
            expires_at: None,
            max_uses: None,
        }
    }

    pub fn with_candidate_artifact_digest(mut self, digest: impl Into<String>) -> Self {
        self.scope.candidate_artifact_digest = Some(digest.into());
        self
    }

    pub fn with_connection_invalidation(mut self, inv: ConnectionInvalidation) -> Self {
        self.connection_invalidation = Some(inv);
        self
    }

    pub fn with_expires_at(mut self, expires_at: Instant) -> Self {
        self.expires_at = Some(expires_at);
        self
    }

    pub fn with_max_uses(mut self, max_uses: u64) -> Self {
        self.max_uses = Some(max_uses);
        self
    }
}

/// Target execution/publication context checked against an issued permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermitVerifyTarget {
    pub holder: String,
    pub operation: PermitOperation,
    pub impl_choice: AceImplChoice,
    pub connection_gen: u64,
    pub session_id: String,
    pub open_gen: u64,
    pub instance_id: String,
    pub source_snapshot_hash: String,
    pub published_result_gen: u64,
    pub candidate_artifact_digest: Option<String>,
}

impl PermitVerifyTarget {
    pub fn from_scope(scope: &PermitScope) -> Self {
        Self {
            holder: scope.holder.clone(),
            operation: scope.operation,
            impl_choice: scope.impl_choice,
            connection_gen: scope.connection_gen,
            session_id: scope.session_id.clone(),
            open_gen: scope.open_gen,
            instance_id: scope.instance_id.clone(),
            source_snapshot_hash: scope.source_snapshot_hash.clone(),
            published_result_gen: scope.published_result_gen,
            candidate_artifact_digest: scope.candidate_artifact_digest.clone(),
        }
    }

    pub fn with_holder(mut self, holder: impl Into<String>) -> Self {
        self.holder = holder.into();
        self
    }

    pub fn with_operation(mut self, operation: PermitOperation) -> Self {
        self.operation = operation;
        self
    }

    pub fn with_impl_choice(mut self, impl_choice: AceImplChoice) -> Self {
        self.impl_choice = impl_choice;
        self
    }

    pub fn with_connection_gen(mut self, connection_gen: u64) -> Self {
        self.connection_gen = connection_gen;
        self
    }

    pub fn with_session_id(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = session_id.into();
        self
    }

    pub fn with_open_gen(mut self, open_gen: u64) -> Self {
        self.open_gen = open_gen;
        self
    }

    pub fn with_instance_id(mut self, instance_id: impl Into<String>) -> Self {
        self.instance_id = instance_id.into();
        self
    }

    pub fn with_source_snapshot_hash(mut self, source_snapshot_hash: impl Into<String>) -> Self {
        self.source_snapshot_hash = source_snapshot_hash.into();
        self
    }

    pub fn with_published_result_gen(mut self, published_result_gen: u64) -> Self {
        self.published_result_gen = published_result_gen;
        self
    }

    pub fn with_candidate_artifact_digest(mut self, digest: Option<String>) -> Self {
        self.candidate_artifact_digest = digest;
        self
    }
}

/// Opaque, host-minted execution permit.
///
/// Intentionally has private fields and does NOT implement `Serialize` or
/// `Deserialize` so permits cannot be forged from diagnostics, ABC payloads,
/// frozen pages, or cross-process messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceExecPermit {
    permit_id: u64,
    registry_id: u64,
    scope: PermitScope,
}

impl ServiceExecPermit {
    pub fn permit_id(&self) -> u64 {
        self.permit_id
    }

    pub fn scope(&self) -> &PermitScope {
        &self.scope
    }
}

/// Proof returned by `HostAuthorityRegistry` after admitting a verify,
/// consume, or pre-publish re-verification check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermitVerificationReceipt {
    pub permit_id: u64,
    pub use_seq: u64,
    pub operation: PermitOperation,
    pub holder: String,
    pub published_result_gen: u64,
}

/// Observable authority accounting (never reconstructed).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AuthorityStats {
    pub issued: u64,
    pub active: usize,
    pub revoked: u64,
    pub verified_ok: u64,
    pub consumed_ok: u64,
    pub publish_verified_ok: u64,
    pub denied: u64,
}

// ---------------------------------------------------------------------------
// Named error taxonomy
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityError {
    InvalidScope {
        field: &'static str,
        reason: String,
    },
    ForeignRegistry {
        permit_id: u64,
    },
    UnknownPermit {
        permit_id: u64,
    },
    PermitRevoked {
        permit_id: u64,
        reason: String,
    },
    ConnectionInvalidated {
        connection_gen: u64,
        reason: String,
    },
    PermitExpired {
        permit_id: u64,
    },
    PermitExhausted {
        permit_id: u64,
        max_uses: u64,
    },
    HolderMismatch {
        expected: String,
        actual: String,
    },
    OperationMismatch {
        expected: PermitOperation,
        actual: PermitOperation,
    },
    ImplMismatch {
        expected: AceImplChoice,
        actual: AceImplChoice,
    },
    ConnectionGenMismatch {
        expected: u64,
        actual: u64,
    },
    SessionMismatch {
        expected_session: String,
        actual_session: String,
        expected_open_gen: u64,
        actual_open_gen: u64,
    },
    InstanceMismatch {
        expected: String,
        actual: String,
    },
    SnapshotMismatch {
        expected: String,
        actual: String,
    },
    PublishedGenMismatch {
        expected: u64,
        actual: u64,
    },
    CandidateArtifactMismatch {
        expected: Option<String>,
        actual: Option<String>,
    },
    SelfIssuanceForbidden {
        source: &'static str,
    },
}

impl AuthorityError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidScope { .. } => "authority.invalid-scope",
            Self::ForeignRegistry { .. } => "authority.foreign-registry",
            Self::UnknownPermit { .. } => "authority.unknown-permit",
            Self::PermitRevoked { .. } => "authority.revoked",
            Self::ConnectionInvalidated { .. } => "authority.connection-invalidated",
            Self::PermitExpired { .. } => "authority.expired",
            Self::PermitExhausted { .. } => "authority.exhausted",
            Self::HolderMismatch { .. } => "authority.holder-mismatch",
            Self::OperationMismatch { .. } => "authority.operation-mismatch",
            Self::ImplMismatch { .. } => "authority.impl-mismatch",
            Self::ConnectionGenMismatch { .. } => "authority.connection-gen-mismatch",
            Self::SessionMismatch { .. } => "authority.session-mismatch",
            Self::InstanceMismatch { .. } => "authority.instance-mismatch",
            Self::SnapshotMismatch { .. } => "authority.snapshot-mismatch",
            Self::PublishedGenMismatch { .. } => "authority.published-gen-mismatch",
            Self::CandidateArtifactMismatch { .. } => "authority.candidate-artifact-mismatch",
            Self::SelfIssuanceForbidden { .. } => "authority.self-issuance-forbidden",
        }
    }
}

impl fmt::Display for AuthorityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScope { field, reason } => {
                write!(f, "{}: field `{field}`: {reason}", self.code())
            }
            Self::ForeignRegistry { permit_id } => {
                write!(
                    f,
                    "{}: permit #{permit_id} was not issued by this host authority registry",
                    self.code()
                )
            }
            Self::UnknownPermit { permit_id } => {
                write!(f, "{}: permit #{permit_id} is unknown", self.code())
            }
            Self::PermitRevoked { permit_id, reason } => {
                write!(
                    f,
                    "{}: permit #{permit_id} was revoked ({reason})",
                    self.code()
                )
            }
            Self::ConnectionInvalidated {
                connection_gen,
                reason,
            } => {
                write!(
                    f,
                    "{}: connection_gen={connection_gen} is invalidated ({reason})",
                    self.code()
                )
            }
            Self::PermitExpired { permit_id } => {
                write!(f, "{}: permit #{permit_id} has expired", self.code())
            }
            Self::PermitExhausted {
                permit_id,
                max_uses,
            } => {
                write!(
                    f,
                    "{}: permit #{permit_id} exhausted max_uses={max_uses}",
                    self.code()
                )
            }
            Self::HolderMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target holder `{expected}` != permit holder `{actual}`",
                    self.code()
                )
            }
            Self::OperationMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target operation `{expected}` != permit operation `{actual}`",
                    self.code()
                )
            }
            Self::ImplMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target impl `{expected}` != permit impl `{actual}`",
                    self.code()
                )
            }
            Self::ConnectionGenMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target connection_gen={expected} != permit connection_gen={actual}",
                    self.code()
                )
            }
            Self::SessionMismatch {
                expected_session,
                actual_session,
                expected_open_gen,
                actual_open_gen,
            } => {
                write!(
                    f,
                    "{}: target session `{expected_session}` (open_gen={expected_open_gen}) != permit session `{actual_session}` (open_gen={actual_open_gen})",
                    self.code()
                )
            }
            Self::InstanceMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target instance `{expected}` != permit instance `{actual}`",
                    self.code()
                )
            }
            Self::SnapshotMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target snapshot `{expected}` != permit snapshot `{actual}`",
                    self.code()
                )
            }
            Self::PublishedGenMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target published_result_gen={expected} != permit published_result_gen={actual}",
                    self.code()
                )
            }
            Self::CandidateArtifactMismatch { expected, actual } => {
                write!(
                    f,
                    "{}: target candidate_artifact_digest={expected:?} != permit candidate_artifact_digest={actual:?}",
                    self.code()
                )
            }
            Self::SelfIssuanceForbidden { source } => {
                write!(
                    f,
                    "{}: untrusted source `{source}` cannot self-issue execution permits",
                    self.code()
                )
            }
        }
    }
}

impl std::error::Error for AuthorityError {}

// ---------------------------------------------------------------------------
// Host-owned registry
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct PermitRecord {
    scope: PermitScope,
    connection_invalidation: Option<ConnectionInvalidation>,
    expires_at: Option<Instant>,
    max_uses: Option<u64>,
    uses: u64,
    revoked_reason: Option<String>,
}

#[derive(Debug, Default)]
struct RegistryInner {
    next_permit_id: u64,
    records: BTreeMap<u64, PermitRecord>,
    issued: u64,
    revoked: u64,
    verified_ok: u64,
    consumed_ok: u64,
    publish_verified_ok: u64,
    denied: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckMode {
    VerifyOnly,
    Consume,
    VerifyForPublish,
}

/// Host-owned execution authority registry.
///
/// Only the trusted host holds write/issuance/revocation rights on this
/// registry. Execution boundaries call `verify`, `consume`, and
/// `verify_for_publish` against an explicit `PermitVerifyTarget`.
#[derive(Debug)]
pub struct HostAuthorityRegistry {
    registry_id: u64,
    inner: Mutex<RegistryInner>,
}

impl Default for HostAuthorityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl HostAuthorityRegistry {
    pub fn new() -> Self {
        Self {
            registry_id: NEXT_REGISTRY_ID.fetch_add(1, Ordering::Relaxed),
            inner: Mutex::new(RegistryInner::default()),
        }
    }

    pub fn registry_id(&self) -> u64 {
        self.registry_id
    }

    /// Mint a new execution permit bound to `req.scope`.
    pub fn grant(&self, req: PermitGrantRequest) -> Result<ServiceExecPermit, AuthorityError> {
        let mut inner = self.inner.lock().expect("authority registry mutex");
        if let Err(err) = req.scope.validate() {
            inner.denied += 1;
            return Err(err);
        }
        if let Some(inv) = &req.connection_invalidation {
            if inv.connection_gen() != req.scope.connection_gen {
                inner.denied += 1;
                return Err(AuthorityError::ConnectionGenMismatch {
                    expected: req.scope.connection_gen,
                    actual: inv.connection_gen(),
                });
            }
            if !inv.is_valid() {
                inner.denied += 1;
                return Err(AuthorityError::ConnectionInvalidated {
                    connection_gen: inv.connection_gen(),
                    reason: inv
                        .invalidation_reason()
                        .unwrap_or_else(|| "connection invalidated".into()),
                });
            }
        }
        if let Some(max_uses) = req.max_uses {
            if max_uses == 0 {
                inner.denied += 1;
                return Err(AuthorityError::InvalidScope {
                    field: "max_uses",
                    reason: "max_uses must be >= 1 when specified".into(),
                });
            }
        }
        if let Some(deadline) = req.expires_at {
            if Instant::now() >= deadline {
                inner.denied += 1;
                return Err(AuthorityError::InvalidScope {
                    field: "expires_at",
                    reason: "permit deadline is already in the past".into(),
                });
            }
        }
        inner.next_permit_id += 1;
        let permit_id = inner.next_permit_id;
        inner.issued += 1;
        inner.records.insert(
            permit_id,
            PermitRecord {
                scope: req.scope.clone(),
                connection_invalidation: req.connection_invalidation,
                expires_at: req.expires_at,
                max_uses: req.max_uses,
                uses: 0,
                revoked_reason: None,
            },
        );
        Ok(ServiceExecPermit {
            permit_id,
            registry_id: self.registry_id,
            scope: req.scope,
        })
    }

    /// Non-consuming verification of a permit against `target`.
    pub fn verify(
        &self,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
    ) -> Result<PermitVerificationReceipt, AuthorityError> {
        self.check_internal(permit, target, CheckMode::VerifyOnly)
    }

    /// Atomically verify and consume one execution use of `permit` for `target`.
    pub fn consume(
        &self,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
    ) -> Result<PermitVerificationReceipt, AuthorityError> {
        self.check_internal(permit, target, CheckMode::Consume)
    }

    /// Re-verify permit liveness, revocation, connection validity, expiry, and
    /// full scope match immediately before publishing a (possibly late-arriving)
    /// execution or verification result.
    pub fn verify_for_publish(
        &self,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
    ) -> Result<PermitVerificationReceipt, AuthorityError> {
        self.check_internal(permit, target, CheckMode::VerifyForPublish)
    }

    fn check_internal(
        &self,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        mode: CheckMode,
    ) -> Result<PermitVerificationReceipt, AuthorityError> {
        let mut inner = self.inner.lock().expect("authority registry mutex");
        if permit.registry_id != self.registry_id {
            inner.denied += 1;
            return Err(AuthorityError::ForeignRegistry {
                permit_id: permit.permit_id,
            });
        }
        let check_res = {
            let Some(rec) = inner.records.get_mut(&permit.permit_id) else {
                inner.denied += 1;
                return Err(AuthorityError::UnknownPermit {
                    permit_id: permit.permit_id,
                });
            };
            if let Some(reason) = &rec.revoked_reason {
                Err(AuthorityError::PermitRevoked {
                    permit_id: permit.permit_id,
                    reason: reason.clone(),
                })
            } else if let Some(inv) = &rec.connection_invalidation {
                if !inv.is_valid() {
                    Err(AuthorityError::ConnectionInvalidated {
                        connection_gen: inv.connection_gen(),
                        reason: inv
                            .invalidation_reason()
                            .unwrap_or_else(|| "connection invalidated".into()),
                    })
                } else {
                    Self::check_deadline_uses_and_scope(permit.permit_id, rec, target, mode)
                }
            } else {
                Self::check_deadline_uses_and_scope(permit.permit_id, rec, target, mode)
            }
        };
        match check_res {
            Ok(receipt) => {
                match mode {
                    CheckMode::VerifyOnly => inner.verified_ok += 1,
                    CheckMode::Consume => inner.consumed_ok += 1,
                    CheckMode::VerifyForPublish => inner.publish_verified_ok += 1,
                }
                Ok(receipt)
            }
            Err(err) => {
                inner.denied += 1;
                Err(err)
            }
        }
    }

    fn check_deadline_uses_and_scope(
        permit_id: u64,
        rec: &mut PermitRecord,
        target: &PermitVerifyTarget,
        mode: CheckMode,
    ) -> Result<PermitVerificationReceipt, AuthorityError> {
        if let Some(deadline) = rec.expires_at {
            if Instant::now() >= deadline {
                return Err(AuthorityError::PermitExpired { permit_id });
            }
        }
        if mode != CheckMode::VerifyForPublish {
            if let Some(max_uses) = rec.max_uses {
                if rec.uses >= max_uses {
                    return Err(AuthorityError::PermitExhausted {
                        permit_id,
                        max_uses,
                    });
                }
            }
        }
        let scope = &rec.scope;
        if scope.holder != target.holder {
            return Err(AuthorityError::HolderMismatch {
                expected: target.holder.clone(),
                actual: scope.holder.clone(),
            });
        }
        if scope.operation != target.operation {
            return Err(AuthorityError::OperationMismatch {
                expected: target.operation,
                actual: scope.operation,
            });
        }
        if scope.impl_choice != target.impl_choice {
            return Err(AuthorityError::ImplMismatch {
                expected: target.impl_choice,
                actual: scope.impl_choice,
            });
        }
        if scope.connection_gen != target.connection_gen {
            return Err(AuthorityError::ConnectionGenMismatch {
                expected: target.connection_gen,
                actual: scope.connection_gen,
            });
        }
        if scope.session_id != target.session_id || scope.open_gen != target.open_gen {
            return Err(AuthorityError::SessionMismatch {
                expected_session: target.session_id.clone(),
                actual_session: scope.session_id.clone(),
                expected_open_gen: target.open_gen,
                actual_open_gen: scope.open_gen,
            });
        }
        if scope.instance_id != target.instance_id {
            return Err(AuthorityError::InstanceMismatch {
                expected: target.instance_id.clone(),
                actual: scope.instance_id.clone(),
            });
        }
        if scope.source_snapshot_hash != target.source_snapshot_hash {
            return Err(AuthorityError::SnapshotMismatch {
                expected: target.source_snapshot_hash.clone(),
                actual: scope.source_snapshot_hash.clone(),
            });
        }
        if scope.published_result_gen != target.published_result_gen {
            return Err(AuthorityError::PublishedGenMismatch {
                expected: target.published_result_gen,
                actual: scope.published_result_gen,
            });
        }
        if scope.candidate_artifact_digest != target.candidate_artifact_digest {
            return Err(AuthorityError::CandidateArtifactMismatch {
                expected: target.candidate_artifact_digest.clone(),
                actual: scope.candidate_artifact_digest.clone(),
            });
        }
        if mode == CheckMode::Consume {
            rec.uses += 1;
        }
        Ok(PermitVerificationReceipt {
            permit_id,
            use_seq: rec.uses,
            operation: scope.operation,
            holder: scope.holder.clone(),
            published_result_gen: scope.published_result_gen,
        })
    }

    /// Explicitly revoke one permit by ID. Returns true if it was active.
    pub fn revoke(&self, permit_id: u64, reason: impl Into<String>) -> bool {
        let mut inner = self.inner.lock().expect("authority registry mutex");
        let reason = reason.into();
        if let Some(rec) = inner.records.get_mut(&permit_id) {
            if rec.revoked_reason.is_none() {
                rec.revoked_reason = Some(reason);
                inner.revoked += 1;
                return true;
            }
        }
        false
    }

    /// Revoke every active permit bound to `connection_gen`.
    pub fn revoke_connection(&self, connection_gen: u64, reason: impl Into<String>) -> usize {
        self.revoke_where(reason, |r| r.scope.connection_gen == connection_gen)
    }

    /// Revoke every active permit bound to `(session_id, open_gen)`.
    pub fn revoke_session(
        &self,
        session_id: &str,
        open_gen: u64,
        reason: impl Into<String>,
    ) -> usize {
        self.revoke_where(reason, |r| {
            r.scope.session_id == session_id && r.scope.open_gen == open_gen
        })
    }

    /// Revoke every active permit held by `holder`.
    pub fn revoke_holder(&self, holder: &str, reason: impl Into<String>) -> usize {
        self.revoke_where(reason, |r| r.scope.holder == holder)
    }

    /// Revoke every active permit for `operation`.
    pub fn revoke_operation(&self, operation: PermitOperation, reason: impl Into<String>) -> usize {
        self.revoke_where(reason, |r| r.scope.operation == operation)
    }

    /// Revoke all currently active permits in this registry.
    pub fn revoke_all(&self, reason: impl Into<String>) -> usize {
        self.revoke_where(reason, |_| true)
    }

    fn revoke_where<F>(&self, reason: impl Into<String>, pred: F) -> usize
    where
        F: Fn(&PermitRecord) -> bool,
    {
        let mut inner = self.inner.lock().expect("authority registry mutex");
        let reason = reason.into();
        let mut count = 0usize;
        for rec in inner.records.values_mut() {
            if rec.revoked_reason.is_none() && pred(rec) {
                rec.revoked_reason = Some(reason.clone());
                count += 1;
            }
        }
        inner.revoked += count as u64;
        count
    }

    /// Explicitly record and return a refusal when untrusted data (diagnostics,
    /// ABC payload, frozen page, cross-process wire message) attempts to
    /// self-issue an execution permit.
    pub fn refuse_self_issuance(&self, source: &'static str) -> AuthorityError {
        let mut inner = self.inner.lock().expect("authority registry mutex");
        inner.denied += 1;
        AuthorityError::SelfIssuanceForbidden { source }
    }

    /// True if `permit_id` exists in this registry, has not been revoked, its
    /// bound connection is still valid, and it has not expired.
    pub fn is_active(&self, permit_id: u64) -> bool {
        let inner = self.inner.lock().expect("authority registry mutex");
        inner.records.get(&permit_id).is_some_and(|rec| {
            rec.revoked_reason.is_none()
                && rec
                    .connection_invalidation
                    .as_ref()
                    .is_none_or(ConnectionInvalidation::is_valid)
                && rec.expires_at.is_none_or(|d| Instant::now() < d)
        })
    }

    pub fn stats(&self) -> AuthorityStats {
        let inner = self.inner.lock().expect("authority registry mutex");
        let now = Instant::now();
        let active = inner
            .records
            .values()
            .filter(|rec| {
                rec.revoked_reason.is_none()
                    && rec
                        .connection_invalidation
                        .as_ref()
                        .is_none_or(ConnectionInvalidation::is_valid)
                    && rec.expires_at.is_none_or(|d| now < d)
            })
            .count();
        AuthorityStats {
            issued: inner.issued,
            active,
            revoked: inner.revoked,
            verified_ok: inner.verified_ok,
            consumed_ok: inner.consumed_ok,
            publish_verified_ok: inner.publish_verified_ok,
            denied: inner.denied,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn sample_scope(operation: PermitOperation) -> PermitScope {
        PermitScope {
            holder: "age-host".into(),
            operation,
            impl_choice: AceImplChoice::Auto,
            connection_gen: 7,
            session_id: "age-host:1".into(),
            open_gen: 2,
            instance_id: "panel-1".into(),
            source_snapshot_hash: "a".repeat(64),
            published_result_gen: 3,
            candidate_artifact_digest: if operation.requires_candidate_artifact_digest() {
                Some("b".repeat(64))
            } else {
                None
            },
        }
    }

    #[test]
    fn grant_verify_consume_and_publish_succeed_for_all_operations() {
        let registry = HostAuthorityRegistry::new();
        for op in [
            PermitOperation::AgeDispatch,
            PermitOperation::ComponentExecute,
            PermitOperation::ComponentVerifyProduct,
            PermitOperation::CompileTimeEval,
        ] {
            let scope = sample_scope(op);
            let target = PermitVerifyTarget::from_scope(&scope);
            let permit = registry
                .grant(PermitGrantRequest::new(scope.clone()).with_max_uses(1))
                .expect("grant permit");
            assert!(registry.is_active(permit.permit_id()));

            let v = registry.verify(&permit, &target).expect("verify");
            assert_eq!(v.use_seq, 0);
            let c = registry.consume(&permit, &target).expect("consume");
            assert_eq!(c.use_seq, 1);
            assert_eq!(c.operation, op);

            // Second consume hits max_uses=1.
            let err = registry
                .consume(&permit, &target)
                .expect_err("second consume must fail");
            assert_eq!(err.code(), "authority.exhausted");

            // Pre-publish re-verification still admits the in-flight execution's
            // own result while the permit remains unrevoked & live.
            let p = registry
                .verify_for_publish(&permit, &target)
                .expect("verify_for_publish");
            assert_eq!(p.permit_id, permit.permit_id());
            assert_eq!(p.use_seq, 1);
        }
        let stats = registry.stats();
        assert_eq!(stats.issued, 4);
        assert_eq!(stats.active, 4);
        assert_eq!(stats.verified_ok, 4);
        assert_eq!(stats.consumed_ok, 4);
        assert_eq!(stats.publish_verified_ok, 4);
        assert_eq!(stats.denied, 4);
    }

    #[test]
    fn single_field_flips_are_all_rejected_with_zero_consumption() {
        let registry = HostAuthorityRegistry::new();
        let scope = sample_scope(PermitOperation::ComponentVerifyProduct);
        let permit = registry
            .grant(PermitGrantRequest::new(scope.clone()))
            .expect("grant");
        let base = PermitVerifyTarget::from_scope(&scope);

        let cases: Vec<(&str, PermitVerifyTarget, &str)> = vec![
            (
                "holder",
                base.clone().with_holder("other-host"),
                "authority.holder-mismatch",
            ),
            (
                "operation",
                base.clone()
                    .with_operation(PermitOperation::ComponentExecute),
                "authority.operation-mismatch",
            ),
            (
                "impl_choice",
                base.clone().with_impl_choice(AceImplChoice::Rust),
                "authority.impl-mismatch",
            ),
            (
                "connection_gen",
                base.clone().with_connection_gen(8),
                "authority.connection-gen-mismatch",
            ),
            (
                "session_id",
                base.clone().with_session_id("age-host:2"),
                "authority.session-mismatch",
            ),
            (
                "open_gen",
                base.clone().with_open_gen(3),
                "authority.session-mismatch",
            ),
            (
                "instance_id",
                base.clone().with_instance_id("panel-2"),
                "authority.instance-mismatch",
            ),
            (
                "source_snapshot_hash",
                base.clone().with_source_snapshot_hash("f".repeat(64)),
                "authority.snapshot-mismatch",
            ),
            (
                "published_result_gen",
                base.clone().with_published_result_gen(4),
                "authority.published-gen-mismatch",
            ),
            (
                "candidate_artifact_digest_swapped",
                base.clone()
                    .with_candidate_artifact_digest(Some("c".repeat(64))),
                "authority.candidate-artifact-mismatch",
            ),
            (
                "candidate_artifact_digest_missing",
                base.clone().with_candidate_artifact_digest(None),
                "authority.candidate-artifact-mismatch",
            ),
        ];

        for (label, bad_target, expected_code) in cases {
            let err = registry
                .consume(&permit, &bad_target)
                .expect_err(&format!("{label}: consume must fail"));
            assert_eq!(err.code(), expected_code, "{label}: {err}");
            let pub_err = registry
                .verify_for_publish(&permit, &bad_target)
                .expect_err(&format!("{label}: verify_for_publish must fail"));
            assert_eq!(pub_err.code(), expected_code, "{label}: {pub_err}");
        }

        // Valid target still succeeds with use_seq == 1 (none of the failures consumed).
        let ok = registry.consume(&permit, &base).expect("valid target");
        assert_eq!(ok.use_seq, 1);
    }

    #[test]
    fn ui296_component_verify_product_requires_candidate_digest_and_invalidates_on_swap() {
        let registry = HostAuthorityRegistry::new();
        let mut missing_digest = sample_scope(PermitOperation::ComponentVerifyProduct);
        missing_digest.candidate_artifact_digest = None;
        let err = registry
            .grant(PermitGrantRequest::new(missing_digest))
            .expect_err("ComponentVerifyProduct without candidate_artifact_digest must fail");
        assert_eq!(err.code(), "authority.invalid-scope");

        let scope_v1 = sample_scope(PermitOperation::ComponentVerifyProduct);
        let permit_v1 = registry
            .grant(PermitGrantRequest::new(scope_v1.clone()))
            .expect("grant candidate v1");
        let target_v1 = PermitVerifyTarget::from_scope(&scope_v1);
        assert!(registry.consume(&permit_v1, &target_v1).is_ok());

        // Same source snapshot, same session, same published_result_gen, DIFFERENT candidate artifact.
        let target_v2 = target_v1
            .clone()
            .with_candidate_artifact_digest(Some("d".repeat(64)));
        let swap_err = registry
            .consume(&permit_v1, &target_v2)
            .expect_err("old permit must not authorize swapped generated artifact");
        assert_eq!(swap_err.code(), "authority.candidate-artifact-mismatch");

        // Fresh permit for candidate v2 succeeds.
        let mut scope_v2 = scope_v1;
        scope_v2.candidate_artifact_digest = Some("d".repeat(64));
        let permit_v2 = registry
            .grant(PermitGrantRequest::new(scope_v2))
            .expect("grant candidate v2");
        assert!(registry.consume(&permit_v2, &target_v2).is_ok());
    }

    #[test]
    fn revocation_and_connection_invalidation_block_execution_and_late_publish() {
        let registry = HostAuthorityRegistry::new();
        let inv = ConnectionInvalidation::new(42);
        let session = SessionIdentity {
            connection_gen: 42,
            impl_choice: AceImplChoice::Auto,
            wire_impl_id: "aace".into(),
            owner: "comp-host".into(),
            wire_token: 3,
            invalidation: inv.clone(),
        };

        let req = PermitGrantRequest::for_session(
            &session,
            PermitOperation::ComponentExecute,
            1,
            "calendar-1",
            "1".repeat(64),
            5,
        );
        let target = PermitVerifyTarget::from_scope(&req.scope);
        let permit_a = registry.grant(req.clone()).expect("grant a");
        let permit_b = registry.grant(req.clone()).expect("grant b");

        // Explicit revocation immediately blocks both consume and late-arrival publish.
        assert!(registry.revoke(permit_a.permit_id(), "user cancelled"));
        assert!(!registry.is_active(permit_a.permit_id()));
        assert_eq!(
            registry.consume(&permit_a, &target).unwrap_err().code(),
            "authority.revoked"
        );
        assert_eq!(
            registry
                .verify_for_publish(&permit_a, &target)
                .unwrap_err()
                .code(),
            "authority.revoked"
        );

        // permit_b is still live until connection is invalidated (PLAN-1475 signal).
        assert!(registry.consume(&permit_b, &target).is_ok());
        inv.invalidate("service disconnected");
        assert!(!registry.is_active(permit_b.permit_id()));
        assert_eq!(
            registry.consume(&permit_b, &target).unwrap_err().code(),
            "authority.connection-invalidated"
        );
        assert_eq!(
            registry
                .verify_for_publish(&permit_b, &target)
                .unwrap_err()
                .code(),
            "authority.connection-invalidated"
        );
        // Granting a new permit on the dead connection is also refused immediately.
        assert_eq!(
            registry.grant(req).unwrap_err().code(),
            "authority.connection-invalidated"
        );
    }

    #[test]
    fn foreign_registry_self_issuance_and_runtime_to_ct_isolation_are_enforced() {
        let reg_a = HostAuthorityRegistry::new();
        let reg_b = HostAuthorityRegistry::new();

        let runtime_scope = sample_scope(PermitOperation::AgeDispatch);
        let runtime_permit = reg_a
            .grant(PermitGrantRequest::new(runtime_scope.clone()))
            .expect("grant runtime permit");

        // Cross-registry forgery rejected.
        let err = reg_b
            .consume(
                &runtime_permit,
                &PermitVerifyTarget::from_scope(&runtime_scope),
            )
            .expect_err("foreign registry must reject");
        assert_eq!(err.code(), "authority.foreign-registry");

        // Runtime permit forwarded into CT boundary rejected with zero consumption.
        let ct_target = PermitVerifyTarget::from_scope(&runtime_scope)
            .with_operation(PermitOperation::CompileTimeEval);
        let ct_err = reg_a
            .consume(&runtime_permit, &ct_target)
            .expect_err("runtime permit must not authorize CT");
        assert_eq!(ct_err.code(), "authority.operation-mismatch");
        assert_eq!(reg_a.stats().consumed_ok, 0);

        // Untrusted sources cannot self-issue permits.
        for source in [
            "diagnostic-envelope",
            "abc-payload",
            "frozen-page",
            "wire-request",
        ] {
            let err = reg_a.refuse_self_issuance(source);
            assert_eq!(err.code(), "authority.self-issuance-forbidden");
        }
    }

    #[test]
    fn bulk_revocations_and_deadline_expiry_work() {
        let registry = HostAuthorityRegistry::new();
        let scope = sample_scope(PermitOperation::CompileTimeEval);
        let target = PermitVerifyTarget::from_scope(&scope);

        let p1 = registry
            .grant(PermitGrantRequest::new(scope.clone()))
            .expect("p1");
        let p2 = registry
            .grant(PermitGrantRequest::new(scope.clone()))
            .expect("p2");
        assert_eq!(
            registry.revoke_session(&scope.session_id, scope.open_gen, "session closed"),
            2
        );
        assert!(!registry.is_active(p1.permit_id()));
        assert!(!registry.is_active(p2.permit_id()));

        // Short expiry rejects after deadline passes.
        let p3 = registry
            .grant(
                PermitGrantRequest::new(scope)
                    .with_expires_at(Instant::now() + Duration::from_millis(15)),
            )
            .expect("p3");
        std::thread::sleep(Duration::from_millis(25));
        assert!(!registry.is_active(p3.permit_id()));
        assert_eq!(
            registry.consume(&p3, &target).unwrap_err().code(),
            "authority.expired"
        );
        assert_eq!(
            registry
                .verify_for_publish(&p3, &target)
                .unwrap_err()
                .code(),
            "authority.expired"
        );
    }
}
