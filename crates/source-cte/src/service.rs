//! The source-CTE service: one CT demand → key → cache-or-real-AV →
//! freeze (PLAN-936 §5.3/§5.4).
//!
//! Counter discipline (the trust anchors, §5.8.2):
//!
//! * `ct_execute` counts only attempts that actually REACHED the AV —
//!   success, trap, resource and cancel alike. A frontend/lowering
//!   rejection never counts.
//! * a cache HIT never executes: `ct_hits` grows, `ct_execute` does not,
//!   and the frozen value answers from the page's own bytes.
//! * `forbid_av` is the counter control (the 817 `set_forbid_av`
//!   discipline): a MISS under it fails with `cte.infra/av-forbidden`,
//!   proving a "hit" was really served from the page and a miss really
//!   needs the AV.
//!
//! Only a SUCCESSFUL real execution mints an envelope (§5.2: "只有成功
//! 值可发布executed冻结"); failures never pollute the store. A hit is
//! re-admitted against the CURRENT request — expected type and value tag
//! are strictly re-checked, and the page's key must equal the caller's
//! current key (the freshness axis T-08 widens to the typed dependency
//! closure).

use crate::envelope::{CtExecutedV1, EnvelopeError};
use crate::executor::{CtExecError, ExecCtl};
use crate::identity::{ct_hash, exec_key_of, ClosureVersion, CtValue, ExpectTy, UseBinding};
use crate::store::{verify_frozen_type, CtEnvelopeSink};
use ace_av_core::CancelFlag;
use ace_core::source::ast::{ExprKind, Item, ParamMode, Program, Stmt, TypeRef, TypeWord};
use ace_source_query::{OwnerFactRecord, QueryServiceResponse, ServiceOutcomeKind};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Execution stage presented to the CT scheduler/service (PLAN-1478).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CtStage {
    CompileTime,
    RuntimeOnly,
    QueryReadOnly,
}

impl CtStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CompileTime => "compile-time",
            Self::RuntimeOnly => "runtime-only",
            Self::QueryReadOnly => "query-read-only",
        }
    }
}

/// Effect envelope admitted for a CT scheduling request (PLAN-1478).
/// External host I/O is ALWAYS forbidden in CT (`external_host_io == false`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CtAllowedEffects {
    pub pure_scalar: bool,
    pub meta_fields: bool,
    pub external_host_io: bool,
}

impl CtAllowedEffects {
    pub const fn pure_ct() -> Self {
        Self {
            pure_scalar: true,
            meta_fields: false,
            external_host_io: false,
        }
    }

    pub const fn pure_ct_with_meta() -> Self {
        Self {
            pure_scalar: true,
            meta_fields: true,
            external_host_io: false,
        }
    }

    pub fn validate_for_ct(self) -> Result<(), CtExecError> {
        if self.external_host_io {
            return Err(CtExecError {
                code: "cte.effect/external-forbidden".into(),
                message: "external host I/O or foreign effects are forbidden in compile-time stage"
                    .into(),
                av_reached: false,
            });
        }
        if !self.pure_scalar {
            return Err(CtExecError {
                code: "cte.effect/unsupported".into(),
                message: "compile-time evaluation requires pure_scalar effect admission".into(),
                av_reached: false,
            });
        }
        Ok(())
    }
}

/// Phase at which current CT authority is re-verified (PLAN-1478).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CtAuthorityPhase {
    Schedule,
    CacheProbe,
    CacheHitConsume,
    AvExecute,
    FreezePublish,
}

/// Current-request context handed to a `CtAuthorityVerifier` before cache
/// probe, hit consumption, AV execution, or frozen-page publication.
#[derive(Clone, Debug)]
pub struct CtAuthorityRequest<'a> {
    pub phase: CtAuthorityPhase,
    pub stage: CtStage,
    pub effects: CtAllowedEffects,
    pub exec_key_hash: &'a str,
    pub package: &'a str,
    pub module: &'a str,
    pub owner: &'a str,
    pub expect: ExpectTy,
    pub query_snapshot_sha256: Option<&'a str>,
    pub query_generation: Option<u64>,
}

/// Neutral authority hook implemented by upper hosts (e.g. bridging
/// `auto_host_runtime::service_authority::HostAuthorityRegistry`) without
/// inverting Cargo dependency direction (L01-L04).
pub trait CtAuthorityVerifier: Send + Sync {
    fn verify_ct_authority(&self, req: &CtAuthorityRequest<'_>) -> Result<(), CtExecError>;
}

#[derive(Debug)]
struct RevocableCtAuthorityState {
    authorized: bool,
    revoke_reason: String,
    required_stage: CtStage,
    required_snapshot: Option<String>,
    required_generation: Option<u64>,
    expires_at: Option<Instant>,
    fail_on_phase: Option<CtAuthorityPhase>,
    phase_checks: Vec<CtAuthorityPhase>,
    denials: u64,
}

/// Built-in revocable CT authority verifier for hosts and integration tests.
/// Revoking it immediately blocks cache probe, cache hit consumption, AV
/// execution, and frozen-page publication; re-granting restores verified access.
#[derive(Debug)]
pub struct RevocableCtAuthority {
    inner: Mutex<RevocableCtAuthorityState>,
}

impl RevocableCtAuthority {
    pub fn granted() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(RevocableCtAuthorityState {
                authorized: true,
                revoke_reason: String::new(),
                required_stage: CtStage::CompileTime,
                required_snapshot: None,
                required_generation: None,
                expires_at: None,
                fail_on_phase: None,
                phase_checks: Vec::new(),
                denials: 0,
            }),
        })
    }

    pub fn denied(reason: impl Into<String>) -> Arc<Self> {
        let auth = Self::granted();
        auth.revoke(reason);
        auth
    }

    pub fn revoke(&self, reason: impl Into<String>) {
        let mut s = self.inner.lock().expect("ct authority mutex");
        s.authorized = false;
        s.revoke_reason = reason.into();
    }

    pub fn regrant(&self) {
        let mut s = self.inner.lock().expect("ct authority mutex");
        s.authorized = true;
        s.revoke_reason.clear();
        s.fail_on_phase = None;
    }

    pub fn set_required_stage(&self, stage: CtStage) {
        self.inner
            .lock()
            .expect("ct authority mutex")
            .required_stage = stage;
    }

    pub fn set_required_snapshot(&self, snapshot: Option<String>) {
        self.inner
            .lock()
            .expect("ct authority mutex")
            .required_snapshot = snapshot;
    }

    pub fn set_required_generation(&self, generation: Option<u64>) {
        self.inner
            .lock()
            .expect("ct authority mutex")
            .required_generation = generation;
    }

    pub fn set_expires_at(&self, deadline: Option<Instant>) {
        self.inner.lock().expect("ct authority mutex").expires_at = deadline;
    }

    pub fn set_fail_on_phase(&self, phase: Option<CtAuthorityPhase>) {
        self.inner.lock().expect("ct authority mutex").fail_on_phase = phase;
    }

    pub fn is_authorized(&self) -> bool {
        let s = self.inner.lock().expect("ct authority mutex");
        s.authorized && s.expires_at.is_none_or(|d| Instant::now() < d)
    }

    pub fn phase_checks(&self) -> Vec<CtAuthorityPhase> {
        self.inner
            .lock()
            .expect("ct authority mutex")
            .phase_checks
            .clone()
    }

    pub fn denials(&self) -> u64 {
        self.inner.lock().expect("ct authority mutex").denials
    }
}

impl CtAuthorityVerifier for RevocableCtAuthority {
    fn verify_ct_authority(&self, req: &CtAuthorityRequest<'_>) -> Result<(), CtExecError> {
        let mut s = self.inner.lock().expect("ct authority mutex");
        s.phase_checks.push(req.phase);
        if !s.authorized {
            s.denials += 1;
            return Err(CtExecError {
                code: "cte.authority/denied".into(),
                message: if s.revoke_reason.is_empty() {
                    format!("CT authority revoked at phase {:?}", req.phase)
                } else {
                    format!(
                        "CT authority revoked at phase {:?}: {}",
                        req.phase, s.revoke_reason
                    )
                },
                av_reached: false,
            });
        }
        if let Some(deadline) = s.expires_at {
            if Instant::now() >= deadline {
                s.denials += 1;
                return Err(CtExecError {
                    code: "cte.authority/expired".into(),
                    message: format!("CT authority expired before phase {:?}", req.phase),
                    av_reached: false,
                });
            }
        }
        if req.stage != s.required_stage {
            s.denials += 1;
            return Err(CtExecError {
                code: "cte.stage/denied".into(),
                message: format!(
                    "stage `{}` does not match authorized stage `{}`",
                    req.stage.as_str(),
                    s.required_stage.as_str()
                ),
                av_reached: false,
            });
        }
        if let Err(err) = req.effects.validate_for_ct() {
            s.denials += 1;
            return Err(err);
        }
        if let Some(want_snap) = s.required_snapshot.clone() {
            if req.query_snapshot_sha256 != Some(want_snap.as_str()) {
                s.denials += 1;
                return Err(CtExecError {
                    code: "cte.authority/snapshot-mismatch".into(),
                    message: format!(
                        "query snapshot {:?} != authorized snapshot `{want_snap}`",
                        req.query_snapshot_sha256
                    ),
                    av_reached: false,
                });
            }
        }
        if let Some(want_gen) = s.required_generation {
            if req.query_generation != Some(want_gen) {
                s.denials += 1;
                return Err(CtExecError {
                    code: "cte.authority/generation-mismatch".into(),
                    message: format!(
                        "query generation {:?} != authorized generation {want_gen}",
                        req.query_generation
                    ),
                    av_reached: false,
                });
            }
        }
        if s.fail_on_phase == Some(req.phase) {
            s.denials += 1;
            return Err(CtExecError {
                code: "cte.authority/denied".into(),
                message: format!("CT authority revoked immediately before {:?}", req.phase),
                av_reached: false,
            });
        }
        Ok(())
    }
}

/// Admitted read-only query facts from PLAN-1477 `ace-source-query::QueryService`
/// consumed by the CT scheduler/service (read-only facts NEVER grant execution).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CtQueryFacts {
    pub request_id: String,
    pub generation: u64,
    pub snapshot_sha256: String,
    pub frontend_identity_digest: String,
    pub owners: BTreeMap<String, OwnerFactRecord>,
}

impl CtQueryFacts {
    /// Admit a neutral `QueryServiceResponse` from PLAN-1477 as read-only CT
    /// scheduling facts. Enforces `grants_execution_permit == false`,
    /// `ct_executed == false`, `outcome == Facts`, and non-empty identity pins.
    pub fn from_query_response(resp: &QueryServiceResponse) -> Result<Self, CtExecError> {
        if resp.grants_execution_permit || resp.ct_executed {
            return Err(CtExecError {
                code: "cte.query-facts/invariant-violation".into(),
                message: "read-only query facts cannot carry execution permit or CT side-effects"
                    .into(),
                av_reached: false,
            });
        }
        if resp.outcome != ServiceOutcomeKind::Facts {
            return Err(CtExecError {
                code: "cte.query-facts/not-admitted".into(),
                message: format!(
                    "query service response outcome {:?} cannot feed CT scheduling",
                    resp.outcome
                ),
                av_reached: false,
            });
        }
        if resp.snapshot_sha256.trim().is_empty() || resp.frontend_identity_digest.trim().is_empty()
        {
            return Err(CtExecError {
                code: "cte.query-facts/missing-identity".into(),
                message:
                    "query facts require non-empty snapshot_sha256 and frontend_identity_digest"
                        .into(),
                av_reached: false,
            });
        }
        let mut owners = BTreeMap::new();
        for rec in &resp.owners {
            owners.insert(rec.owner.clone(), rec.clone());
        }
        Ok(Self {
            request_id: resp.request_id.clone(),
            generation: resp.generation,
            snapshot_sha256: resp.snapshot_sha256.clone(),
            frontend_identity_digest: resp.frontend_identity_digest.clone(),
            owners,
        })
    }

    /// Verify every closure member against admitted query facts and derive a
    /// canonical dependency axis for the CT `ExecKey`.
    pub fn dependency_axis(&self, closure: &[ClosureVersion]) -> Result<String, CtExecError> {
        let mut parts: Vec<String> = Vec::new();
        parts.push(format!("frontend={}", self.frontend_identity_digest));
        let mut matched = false;
        let mut sorted_closure: Vec<&ClosureVersion> = closure.iter().collect();
        sorted_closure.sort_by(|a, b| a.name.cmp(&b.name).then(a.logical.cmp(&b.logical)));
        for member in sorted_closure {
            if let Some(rec) = self.owners.get(&member.name) {
                matched = true;
                if rec.sig_version != member.sig_version || rec.body_version != member.body_version
                {
                    return Err(CtExecError {
                        code: "cte.query-facts/dependency-drift".into(),
                        message: format!(
                            "query facts for `{}` (sig={}, body={}) disagree with current program (sig={}, body={})",
                            member.name,
                            rec.sig_version,
                            rec.body_version,
                            member.sig_version,
                            member.body_version
                        ),
                        av_reached: false,
                    });
                }
                let mut pos: Vec<String> = rec
                    .positive_reads
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect();
                pos.sort();
                let mut neg: Vec<String> = rec
                    .negative_reads
                    .iter()
                    .map(|n| format!("{}:{}", n.domain, n.name))
                    .collect();
                neg.sort();
                parts.push(format!(
                    "owner={}|key={}|pos=[{}]|neg=[{}]",
                    rec.owner,
                    rec.bound_query_key,
                    pos.join(","),
                    neg.join(",")
                ));
            }
        }
        if !matched {
            for rec in self.owners.values() {
                parts.push(format!("owner={}|key={}", rec.owner, rec.bound_query_key));
            }
        }
        let joined = parts.join(";");
        let digest = ct_hash("ac1478/query-facts-axis/v1", &[joined.as_bytes()]);
        Ok(format!("query-facts/1:{digest}"))
    }
}

/// One REAL execution-boundary fact (§5.8.2: the execute hook correlates
/// every attempt — success AND failure — with its request/ExecKey; the
/// log is written at the boundary, never reconstructed).
#[derive(Clone, Debug)]
pub struct ExecLogEntry {
    /// The execution key's content hash that owned the attempt.
    pub key_hash: String,
    /// 1-based attempt ordinal within this service instance.
    pub attempt: u64,
    /// "ok" | "cte.trap/<code>" | "cte.resource/<kind>" | "cte.cancelled" ...
    pub outcome: String,
    pub steps: u64,
    pub wall_ms: u64,
    /// True when the entry records a frozen-page hit (no AV ran).
    pub from_cache: bool,
}

/// The service counters (all real observables; none reconstructed).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CtCounters {
    /// Real AV attempts — only executions that reached the AV (success,
    /// trap, resource, cancel).
    pub ct_execute: u64,
    /// Envelope hits served without any AV execution.
    pub ct_hits: u64,
    /// Envelopes minted AND published (successful real executions only).
    pub ct_freeze_publishes: u64,
    /// Controlled rejections (unknown callee, tag mismatch, capability,
    /// resource, forbidden-AV miss, admission failures).
    pub ct_rejections: u64,
}

/// One CT demand: the callee, its literal arguments, the expected type
/// and THIS owner's use binding.
pub struct CtRequest {
    pub callee: String,
    pub args: Vec<CtValue>,
    pub expect: ExpectTy,
    pub binding: UseBinding,
}

/// A fully typed scalar return over literals and parameters has no lookups
/// outside its own signature and body. Keep the complete source closure in
/// cache admission for calls that can consult declarations, including
/// metadata, constructors, globals and transitive callees.
fn is_closed_scalar_call(program: &Program, callee: &str) -> bool {
    let Some(function) = program.items.iter().find_map(|item| match item {
        Item::Fn(function) if function.name.name == callee => Some(function),
        _ => None,
    }) else {
        return false;
    };
    let scalar = |ty: &TypeRef| {
        matches!(
            ty,
            TypeRef::Builtin(TypeWord::Int | TypeWord::I32 | TypeWord::Bool)
        )
    };
    if !scalar(&function.ret.kind)
        || !function.type_params.is_empty()
        || function.params.iter().any(|param| {
            !scalar(&param.ty.kind) || param.default.is_some() || param.mode != ParamMode::Default
        })
    {
        return false;
    }
    let [Stmt::Return { value, .. }] = function.body.stmts.as_slice() else {
        return false;
    };
    let mut expressions = vec![value];
    while let Some(expr) = expressions.pop() {
        match &expr.kind {
            ExprKind::IntLit(_) | ExprKind::BoolLit(_) => {}
            ExprKind::Var(name)
                if function
                    .params
                    .iter()
                    .any(|param| param.name.name == name.name) => {}
            ExprKind::Binary { lhs, rhs, .. } => expressions.extend([lhs.as_ref(), rhs.as_ref()]),
            ExprKind::Unary { operand, .. } => expressions.push(operand),
            _ => return false,
        }
    }
    true
}

/// The answer to one CT demand.
#[derive(Clone, Debug)]
pub struct CtAnswer {
    pub value: CtValue,
    /// True when the value came from a frozen envelope (no AV ran).
    pub from_cache: bool,
    pub steps: u64,
    pub wall_ms: u64,
    /// The execution key that answered (canonical string).
    pub exec_key: String,
}

/// The service. One instance owns one sink; hosts compose it at their
/// root (worker/product hosts inject the store-backed sink, cold test
/// lanes the memory sink).
pub struct CtService<S: CtEnvelopeSink> {
    sink: S,
    counters: CtCounters,
    forbid_av: bool,
    cancel: CancelFlag,
    wall_budget: std::time::Duration,
    profile: ace_core::source::SourceProfile,
    execution_axes: Vec<String>,
    source_closure_identity: Option<String>,
    /// PLAN-1478: explicit stage, allowed effects, current-authority verifier,
    /// read-only query facts, and optional request deadline.
    stage: CtStage,
    allowed_effects: CtAllowedEffects,
    authority: Option<Arc<dyn CtAuthorityVerifier>>,
    query_facts: Option<CtQueryFacts>,
    request_deadline: Option<Instant>,
    /// The real execute-boundary log (correlated to ExecKeys).
    exec_log: Vec<ExecLogEntry>,
}

impl<S: CtEnvelopeSink> CtService<S> {
    pub fn new(sink: S) -> Self {
        CtService {
            sink,
            counters: CtCounters::default(),
            forbid_av: false,
            cancel: CancelFlag::new(false),
            wall_budget: crate::MAX_CALL_WALL,
            profile: ace_core::source::SourceProfile::Scalar,
            execution_axes: vec![crate::CT_PROFILE.to_string()],
            source_closure_identity: None,
            stage: CtStage::CompileTime,
            allowed_effects: CtAllowedEffects::pure_ct_with_meta(),
            authority: None,
            query_facts: None,
            request_deadline: None,
            exec_log: Vec::new(),
        }
    }

    pub fn for_auto(sink: S, mut execution_axes: Vec<String>) -> Self {
        execution_axes.push(ace_core::source::AUTO_SOURCE_PROFILE.into());
        execution_axes.sort();
        execution_axes.dedup();
        let mut service = Self::new(sink);
        service.profile = ace_core::source::SourceProfile::Auto;
        service.execution_axes = execution_axes;
        service
    }

    pub fn bind_source_closure(&mut self, identity: String) {
        self.source_closure_identity = Some(identity);
    }

    fn source_axes(&self, closed_scalar_call: bool) -> Vec<String> {
        let mut axes = self.execution_axes.clone();
        if let Some(identity) = &self.source_closure_identity {
            if closed_scalar_call {
                axes.push("ordinary-ct/closed-scalar-call/1".into());
            } else {
                axes.push(identity.clone());
            }
        }
        axes
    }

    pub(crate) fn is_auto(&self) -> bool {
        self.profile == ace_core::source::SourceProfile::Auto
    }

    pub fn counters(&self) -> &CtCounters {
        &self.counters
    }

    /// The execution-boundary log (per key, ordered; attempts recorded
    /// for successes and AV-reached failures alike).
    pub fn exec_log(&self) -> &[ExecLogEntry] {
        &self.exec_log
    }

    /// The sink's R-window metering (§5.5 real read facts).
    pub fn r_window(&self) -> (u64, u64, u64) {
        self.sink.r_window()
    }

    /// The counter control (a miss must fail, not fold).
    pub fn set_forbid_av(&mut self, on: bool) {
        self.forbid_av = on;
    }

    /// PLAN-936（T-05）：root 累计预算收窄每次调用的墙钟（min(2s, remaining)；
    /// 不重置。由调度层按当前 root 剩余设置）。
    pub fn set_wall_budget(&mut self, budget: std::time::Duration) {
        self.wall_budget = budget;
    }

    pub fn cancel(&self) -> &CancelFlag {
        &self.cancel
    }

    pub fn stage(&self) -> CtStage {
        self.stage
    }

    pub fn set_stage(&mut self, stage: CtStage) {
        self.stage = stage;
    }

    pub fn allowed_effects(&self) -> CtAllowedEffects {
        self.allowed_effects
    }

    pub fn set_allowed_effects(&mut self, effects: CtAllowedEffects) {
        self.allowed_effects = effects;
    }

    pub fn set_authority(&mut self, authority: Option<Arc<dyn CtAuthorityVerifier>>) {
        self.authority = authority;
    }

    pub fn set_request_deadline(&mut self, deadline: Option<Instant>) {
        self.request_deadline = deadline;
    }

    pub fn query_facts(&self) -> Option<&CtQueryFacts> {
        self.query_facts.as_ref()
    }

    pub fn set_query_facts(&mut self, facts: Option<CtQueryFacts>) {
        self.query_facts = facts;
    }

    /// Admit a PLAN-1477 read-only `QueryServiceResponse` into this CT service.
    /// Rejects non-`Facts` responses or invariant violations without mutating
    /// any previously installed facts.
    pub fn admit_query_response(&mut self, resp: &QueryServiceResponse) -> Result<(), CtExecError> {
        let facts = CtQueryFacts::from_query_response(resp).inspect_err(|_| {
            self.counters.ct_rejections += 1;
        })?;
        self.query_facts = Some(facts);
        Ok(())
    }

    pub(crate) fn verify_current_authority(
        &mut self,
        phase: CtAuthorityPhase,
        exec_key_hash: &str,
        package: &str,
        module: &str,
        owner: &str,
        expect: ExpectTy,
        av_reached: bool,
    ) -> Result<(), CtExecError> {
        if self.stage != CtStage::CompileTime {
            self.counters.ct_rejections += 1;
            return Err(CtExecError {
                code: "cte.stage/denied".into(),
                message: format!(
                    "CT service refused stage `{}` at phase {:?}",
                    self.stage.as_str(),
                    phase
                ),
                av_reached,
            });
        }
        if let Err(mut err) = self.allowed_effects.validate_for_ct() {
            self.counters.ct_rejections += 1;
            err.av_reached = av_reached;
            return Err(err);
        }
        if self.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            self.counters.ct_rejections += 1;
            return Err(CtExecError {
                code: "cte.cancelled".into(),
                message: format!("CT request cancelled before phase {:?}", phase),
                av_reached,
            });
        }
        if let Some(deadline) = self.request_deadline {
            if Instant::now() >= deadline {
                self.counters.ct_rejections += 1;
                return Err(CtExecError {
                    code: "cte.authority/expired".into(),
                    message: format!("CT request deadline expired before phase {:?}", phase),
                    av_reached,
                });
            }
        }
        if let Some(auth) = &self.authority {
            let req = CtAuthorityRequest {
                phase,
                stage: self.stage,
                effects: self.allowed_effects,
                exec_key_hash,
                package,
                module,
                owner,
                expect,
                query_snapshot_sha256: self
                    .query_facts
                    .as_ref()
                    .map(|f| f.snapshot_sha256.as_str()),
                query_generation: self.query_facts.as_ref().map(|f| f.generation),
            };
            if let Err(mut err) = auth.verify_ct_authority(&req) {
                self.counters.ct_rejections += 1;
                err.av_reached = av_reached;
                return Err(err);
            }
        }
        Ok(())
    }

    /// Answer one CT demand against the owner's parsed program.
    ///
    /// `program`/`src` are the owner's current parse and text (nothing
    /// re-parses); the callee's CURRENT signature/body versions and the
    /// transitive closure versions are derived from `program`, so a
    /// helper edit between requests produces a different key and a real
    /// miss.
    pub fn execute_ct(
        &mut self,
        program: &Program,
        src: &str,
        module_path: &str,
        req: &CtRequest,
    ) -> Result<CtAnswer, CtExecError> {
        let closed_scalar =
            self.source_closure_identity.is_some() && is_closed_scalar_call(program, &req.callee);
        let mut key = exec_key_of(
            program,
            &req.binding.package,
            &req.binding.module,
            &req.callee,
            &req.args,
            req.expect,
            &self.source_axes(closed_scalar),
        )
        .map_err(|m| {
            self.counters.ct_rejections += 1;
            CtExecError {
                code: "cte.query/key".into(),
                message: m,
                av_reached: false,
            }
        })?;
        if self.is_auto() {
            use ace_av_core::contract::{
                ABC_CLOSURES_SCHEMA, AV_CLOSURES_PROFILE, MIR_CLOSURES_SCHEMA,
            };
            key.engine.av_profile = AV_CLOSURES_PROFILE.into();
            key.engine.mir_schema = MIR_CLOSURES_SCHEMA.into();
            key.engine.abc_schema = ABC_CLOSURES_SCHEMA.into();
        }
        if let Some(facts) = &self.query_facts {
            let axis = facts.dependency_axis(&key.closure).inspect_err(|_| {
                self.counters.ct_rejections += 1;
            })?;
            key.caps.push(axis);
        }
        let key_hash = key.hash();
        // PLAN-1478: re-verify current stage, effects, cancellation, deadline,
        // and active authority BEFORE probing the frozen-page store.
        self.verify_current_authority(
            CtAuthorityPhase::CacheProbe,
            &key_hash,
            &req.binding.package,
            &req.binding.module,
            &req.binding.owner,
            req.expect,
            false,
        )?;
        match self.sink.probe_typed(&key, req.expect) {
            Ok(Some(env)) => {
                // Re-verify active authority right before handing the frozen
                // value back to the consumer (zero stale-authority reads).
                self.verify_current_authority(
                    CtAuthorityPhase::CacheHitConsume,
                    &key_hash,
                    &req.binding.package,
                    &req.binding.module,
                    &req.binding.owner,
                    req.expect,
                    false,
                )?;
                self.counters.ct_hits += 1;
                self.exec_log.push(ExecLogEntry {
                    key_hash,
                    attempt: 0,
                    outcome: "hit".into(),
                    steps: env.exec_steps,
                    wall_ms: env.exec_wall_ms,
                    from_cache: true,
                });
                return Ok(CtAnswer {
                    value: env.value,
                    from_cache: true,
                    steps: env.exec_steps,
                    wall_ms: env.exec_wall_ms,
                    exec_key: key.canonical(),
                });
            }
            Ok(None) => {}
            Err(EnvelopeError::TagMismatch { declared }) => {
                self.counters.ct_rejections += 1;
                return Err(CtExecError {
                    code: "cte.admission/expect-type".into(),
                    message: format!(
                        "frozen value is `{declared}` but this site expects `{}`",
                        req.expect.as_str()
                    ),
                    av_reached: false,
                });
            }
            Err(e) => {
                self.counters.ct_rejections += 1;
                return Err(CtExecError {
                    code: "cte.admission/envelope".into(),
                    message: e.to_string(),
                    av_reached: false,
                });
            }
        }
        // Re-verify current authority BEFORE entering AV execution.
        self.verify_current_authority(
            CtAuthorityPhase::AvExecute,
            &key_hash,
            &req.binding.package,
            &req.binding.module,
            &req.binding.owner,
            req.expect,
            false,
        )?;
        // Real miss: execute for real, account the attempt faithfully.
        let ctl = ExecCtl {
            forbid_av: self.forbid_av,
            cancel: &self.cancel,
            wall_budget: self.wall_budget,
        };
        let attempt = self.counters.ct_execute + 1;
        match crate::executor::execute_call_profile(
            program,
            src,
            module_path,
            &req.callee,
            &req.args,
            req.expect,
            &ctl,
            self.profile,
        ) {
            Ok(out) => {
                self.counters.ct_execute += 1;
                self.exec_log.push(ExecLogEntry {
                    key_hash: key_hash.clone(),
                    attempt,
                    outcome: "ok".into(),
                    steps: out.steps,
                    wall_ms: out.wall_ms,
                    from_cache: false,
                });
                // Re-verify current authority, cancellation, and deadline
                // BEFORE writing a reusable frozen page.
                self.verify_current_authority(
                    CtAuthorityPhase::FreezePublish,
                    &key_hash,
                    &req.binding.package,
                    &req.binding.module,
                    &req.binding.owner,
                    req.expect,
                    true,
                )?;
                let env = CtExecutedV1 {
                    exec_key_canonical: key.canonical(),
                    value: out.value,
                    declared_type: req.expect,
                    callee: req.callee.clone(),
                    callee_logical: key.callee_logical.clone(),
                    closure: key.closure.clone(),
                    exec_steps: out.steps,
                    exec_wall_ms: out.wall_ms,
                    engine: key.engine.clone(),
                    schema: crate::identity::CT_SCHEMA,
                    producer: crate::identity::CT_PRODUCER,
                    profile: crate::identity::CT_PROFILE,
                    algo: crate::identity::CT_ALGO,
                };
                if let Err(e) = verify_frozen_type(&env, req.expect) {
                    self.counters.ct_rejections += 1;
                    return Err(CtExecError {
                        code: "cte.freeze/type".into(),
                        message: e.to_string(),
                        av_reached: true,
                    });
                }
                match self.sink.publish(&key, &env) {
                    Ok(()) => self.counters.ct_freeze_publishes += 1,
                    Err(e) => {
                        self.counters.ct_rejections += 1;
                        return Err(CtExecError {
                            code: "cte.freeze/publish".into(),
                            message: e.to_string(),
                            // The AV really ran and produced this value: a
                            // failed publication is a POST-execution failure,
                            // so the reached fact stays true (it is counted
                            // in ct_execute and the execute-boundary log).
                            av_reached: true,
                        });
                    }
                }
                Ok(CtAnswer {
                    value: out.value,
                    from_cache: false,
                    steps: out.steps,
                    wall_ms: out.wall_ms,
                    exec_key: key.canonical(),
                })
            }
            Err(e) => {
                if e.av_reached {
                    self.counters.ct_execute += 1;
                    self.exec_log.push(ExecLogEntry {
                        key_hash,
                        attempt,
                        outcome: e.code.clone(),
                        steps: 0,
                        wall_ms: 0,
                        from_cache: false,
                    });
                }
                self.counters.ct_rejections += 1;
                Err(e)
            }
        }
    }

    /// PLAN-936（T-06）：一般表达式 CT 需求——同一缓存/准入/计数/执行
    /// 日志纪律；键 = 表达式规范哈希 + 调用闭包版本轴
    /// （[`crate::identity::exec_key_of_expr`]）。
    #[allow(clippy::too_many_arguments)]
    pub fn execute_expr_ct(
        &mut self,
        program: &Program,
        src: &str,
        module_path: &str,
        expr: &ace_core::source::ast::Expr,
        expr_is_bool: bool,
        expect: ExpectTy,
        binding: &crate::identity::UseBinding,
    ) -> Result<CtAnswer, CtExecError> {
        let mut key = crate::identity::exec_key_of_expr(
            program,
            &binding.package,
            &binding.module,
            expr,
            expect,
            &self.source_axes(false),
        )
        .map_err(|m| {
            self.counters.ct_rejections += 1;
            CtExecError {
                code: "cte.query/key".into(),
                message: m,
                av_reached: false,
            }
        })?;
        if self.is_auto() {
            use ace_av_core::contract::{
                ABC_CLOSURES_SCHEMA, AV_CLOSURES_PROFILE, MIR_CLOSURES_SCHEMA,
            };
            key.engine.av_profile = AV_CLOSURES_PROFILE.into();
            key.engine.mir_schema = MIR_CLOSURES_SCHEMA.into();
            key.engine.abc_schema = ABC_CLOSURES_SCHEMA.into();
        }
        if let Some(facts) = &self.query_facts {
            let axis = facts.dependency_axis(&key.closure).inspect_err(|_| {
                self.counters.ct_rejections += 1;
            })?;
            key.caps.push(axis);
        }
        let key_hash = key.hash();
        self.verify_current_authority(
            CtAuthorityPhase::CacheProbe,
            &key_hash,
            &binding.package,
            &binding.module,
            &binding.owner,
            expect,
            false,
        )?;
        match self.sink.probe_typed(&key, expect) {
            Ok(Some(env)) => {
                self.verify_current_authority(
                    CtAuthorityPhase::CacheHitConsume,
                    &key_hash,
                    &binding.package,
                    &binding.module,
                    &binding.owner,
                    expect,
                    false,
                )?;
                self.counters.ct_hits += 1;
                self.exec_log.push(ExecLogEntry {
                    key_hash,
                    attempt: 0,
                    outcome: "hit".into(),
                    steps: env.exec_steps,
                    wall_ms: env.exec_wall_ms,
                    from_cache: true,
                });
                return Ok(CtAnswer {
                    value: env.value,
                    from_cache: true,
                    steps: env.exec_steps,
                    wall_ms: env.exec_wall_ms,
                    exec_key: key.canonical(),
                });
            }
            Ok(None) => {}
            Err(EnvelopeError::TagMismatch { declared }) => {
                self.counters.ct_rejections += 1;
                return Err(CtExecError {
                    code: "cte.admission/expect-type".into(),
                    message: format!(
                        "frozen value is `{declared}` but this site expects `{}`",
                        expect.as_str()
                    ),
                    av_reached: false,
                });
            }
            Err(e) => {
                self.counters.ct_rejections += 1;
                return Err(CtExecError {
                    code: "cte.admission/envelope".into(),
                    message: e.to_string(),
                    av_reached: false,
                });
            }
        }
        self.verify_current_authority(
            CtAuthorityPhase::AvExecute,
            &key_hash,
            &binding.package,
            &binding.module,
            &binding.owner,
            expect,
            false,
        )?;
        let ctl = ExecCtl {
            forbid_av: self.forbid_av,
            cancel: &self.cancel,
            wall_budget: self.wall_budget,
        };
        let attempt = self.counters.ct_execute + 1;
        match crate::executor::execute_expr_profile(
            program,
            src,
            module_path,
            expr,
            expr_is_bool,
            expect,
            &ctl,
            self.profile,
        ) {
            Ok(out) => {
                self.counters.ct_execute += 1;
                self.exec_log.push(ExecLogEntry {
                    key_hash: key_hash.clone(),
                    attempt,
                    outcome: "ok".into(),
                    steps: out.steps,
                    wall_ms: out.wall_ms,
                    from_cache: false,
                });
                self.verify_current_authority(
                    CtAuthorityPhase::FreezePublish,
                    &key_hash,
                    &binding.package,
                    &binding.module,
                    &binding.owner,
                    expect,
                    true,
                )?;
                let env = CtExecutedV1 {
                    exec_key_canonical: key.canonical(),
                    value: out.value,
                    declared_type: expect,
                    callee: crate::identity::CT_EXPR_ENTRY.to_string(),
                    callee_logical: crate::identity::CT_EXPR_ENTRY.to_string(),
                    closure: key.closure.clone(),
                    exec_steps: out.steps,
                    exec_wall_ms: out.wall_ms,
                    engine: key.engine.clone(),
                    schema: crate::identity::CT_SCHEMA,
                    producer: crate::identity::CT_PRODUCER,
                    profile: crate::identity::CT_PROFILE,
                    algo: crate::identity::CT_ALGO,
                };
                if let Err(e) = verify_frozen_type(&env, expect) {
                    self.counters.ct_rejections += 1;
                    return Err(CtExecError {
                        code: "cte.freeze/type".into(),
                        message: e.to_string(),
                        av_reached: true,
                    });
                }
                match self.sink.publish(&key, &env) {
                    Ok(()) => self.counters.ct_freeze_publishes += 1,
                    Err(e) => {
                        self.counters.ct_rejections += 1;
                        return Err(CtExecError {
                            code: "cte.freeze/publish".into(),
                            message: e.to_string(),
                            // Same post-execution fact as the call entry: the
                            // AV ran, so the publication failure cannot claim
                            // it did not.
                            av_reached: true,
                        });
                    }
                }
                Ok(CtAnswer {
                    value: out.value,
                    from_cache: false,
                    steps: out.steps,
                    wall_ms: out.wall_ms,
                    exec_key: key.canonical(),
                })
            }
            Err(e) => {
                if e.av_reached {
                    self.counters.ct_execute += 1;
                    self.exec_log.push(ExecLogEntry {
                        key_hash,
                        attempt,
                        outcome: e.code.clone(),
                        steps: 0,
                        wall_ms: 0,
                        from_cache: false,
                    });
                }
                self.counters.ct_rejections += 1;
                Err(e)
            }
        }
    }
}
