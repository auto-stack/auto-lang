//! PLAN-824 `av.dynamic/1` — the DynValue container (T-10 module subset,
//! contract-decision.md §2–§3/§7; r2: D822 whitelist expansion).
//!
//! Same-source note: this file is NOT declared in core's `lib.rs` (the
//! T-10 private module). The `parallel/824` harness compiles it via
//! `#[path]`; `crate::contract` resolves through the harness's re-export of
//! the delivered public core modules — and against core's own module
//! unchanged after the T-02/T-03 core window registers `mod dynamic;`.
//!
//! Contract surface (frozen in docs/plans/attachments/824/contract-decision.md):
//! - `pack` is the ONLY constructor of `DynValue`: explicit type erasure of
//!   the delivered whitelist (r1: bool/scalars/char/owned Str/pure owned
//!   records; r2: + `List`/`Variant` from PLAN-822). `StrView`/`MutRef`/
//!   `Place` are rejected at ANY depth (§5.1.1); Fn/closure has no category
//!   here at all.
//! - Type equivalence mirrors the frozen MIR rules: records and variants
//!   are NOMINAL (owner + name + fields/arms in declaration order), lists
//!   are STRUCTURAL (element type alone). Same-width different-name records
//!   never compare equal; no cross-kind coercion anywhere.
//! - `borrow_as` grants a read-only share (no drop/copy right); `take_as`
//!   on a wrong type is a RUNTIME CHECKED failure that returns the source
//!   unconsumed (§5.5); copying must go through the budgeted `deep_clone`.
//! - Every traversal in this module is ITERATIVE and budgeted (nodes /
//!   steps / bytes / depth, §7 "有界显式遍历"): no host-stack recursion,
//!   so no value tree can stack-bomb a later freeze/clone/drop.

use crate::contract::{
    ListHandle, ObjectData, ObjectKey, RecordValue, StrHandle, Value, VariantValue,
    CANCEL_CHECK_INTERVAL, MAX_LIST_ELEMS, MAX_RECORD_FIELDS,
};
use std::collections::HashSet;
use std::rc::Rc;

/// Value-tree node ceiling shared by freeze/unfreeze/deep_clone (§7).
pub const MAX_DYN_NODES: u32 = 65_536;
/// Traversal work-step ceiling (every node/element counts one step).
pub const MAX_DYN_STEPS: u64 = 2_000_000;
/// Data-byte ceiling: frozen payload size, unfreeze input size and rebuilt
/// value estimate all share this one 8 MiB line (§5.2 值数据合计口径).
pub const MAX_DYN_BYTES: usize = 8 * 1024 * 1024;
/// Value-tree depth ceiling. Source-derived values are frontend-nesting
/// bounded (≤128); 256 covers that with margin while keeping every later
/// recursive `Rc` drop trivially stack-safe. Also bounds the portable
/// type-descriptor nesting (contract §4).
pub const MAX_DYN_DEPTH: u32 = 256;
/// Design 69 r2 (U-1): each recursive type closure may expand at most 256 type
/// nodes and record at most 256 back-edges, counted separately.
pub const MAX_RECURSIVE_TYPE_NODES: usize = 256;
pub const MAX_RECURSIVE_BACK_EDGES: usize = 256;

// ---------------------------------------------------------------------------
// Budgeted traversal core (shared with portable.rs)
// ---------------------------------------------------------------------------

/// Options carried by every budgeted operation. `fail_after_nodes` is the
/// deterministic fault seam (V-06/V-07 anchor): the Nth node fails with the
/// SAME resource classification as the node budget — injected faults are
/// resource-boundary equivalents, never a separate error state.
pub struct TraversalOptions<'a> {
    pub fail_after_nodes: Option<u32>,
    pub cancel: Option<&'a dyn Fn() -> bool>,
}

impl Default for TraversalOptions<'_> {
    fn default() -> Self {
        TraversalOptions {
            fail_after_nodes: None,
            cancel: None,
        }
    }
}

/// The resource/cancel stop states of a budgeted traversal (distinct from
/// the language-checked failures — §5.2 分态).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TraversalStop {
    Nodes,
    Steps,
    Bytes,
    Depth,
    Cancelled,
}

impl TraversalStop {
    pub fn code(&self) -> &'static str {
        match self {
            TraversalStop::Nodes => "av.resource.dyn-nodes",
            TraversalStop::Steps => "av.resource.dyn-steps",
            TraversalStop::Bytes => "av.resource.dyn-bytes",
            TraversalStop::Depth => "av.resource.dyn-depth",
            TraversalStop::Cancelled => "av.dyn.cancelled",
        }
    }
}

pub(crate) struct Traversal<'a> {
    opts: &'a TraversalOptions<'a>,
    nodes: u32,
    steps: u64,
    bytes: usize,
    since_cancel: u32,
    max_bytes: usize,
}

impl<'a> Traversal<'a> {
    pub(crate) fn new(opts: &'a TraversalOptions<'a>, max_bytes: usize) -> Self {
        Traversal {
            opts,
            nodes: 0,
            steps: 0,
            bytes: 0,
            since_cancel: 0,
            max_bytes,
        }
    }

    /// Enter (count) one node at `depth`. Depth first (structural safety),
    /// then the node ceiling, the fault seam (same class as the ceiling),
    /// one step per node, and the cancellation probe every
    /// `CANCEL_CHECK_INTERVAL` nodes (same interval as the executor).
    pub(crate) fn enter_node(&mut self, depth: u32) -> Result<(), TraversalStop> {
        if depth > MAX_DYN_DEPTH {
            return Err(TraversalStop::Depth);
        }
        self.nodes += 1;
        if self.nodes > MAX_DYN_NODES {
            return Err(TraversalStop::Nodes);
        }
        if let Some(n) = self.opts.fail_after_nodes {
            if n == self.nodes {
                return Err(TraversalStop::Nodes);
            }
        }
        self.charge_steps(1)
    }

    /// Charge traversal work and poll at each work interval, including type
    /// descriptors and bulk work. Poll before the caller performs that work.
    pub(crate) fn charge_steps(&mut self, n: u64) -> Result<(), TraversalStop> {
        self.steps = self.steps.saturating_add(n);
        if self.steps > MAX_DYN_STEPS {
            return Err(TraversalStop::Steps);
        }
        let interval = CANCEL_CHECK_INTERVAL as u64;
        let total = self.since_cancel as u64 + n;
        self.since_cancel = (total % interval) as u32;
        for _ in 0..total / interval {
            if let Some(cancel) = self.opts.cancel {
                if cancel() {
                    return Err(TraversalStop::Cancelled);
                }
            }
        }
        Ok(())
    }

    /// Charge `n` data bytes against the shared 8 MiB line (emitted bytes
    /// on freeze, rebuilt value estimate on unfreeze/clone).
    pub(crate) fn charge_bytes(&mut self, n: usize) -> Result<(), TraversalStop> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > self.max_bytes {
            return Err(TraversalStop::Bytes);
        }
        Ok(())
    }

    /// Check a yet-uncommitted temporary buffer before it grows. Its bytes
    /// are charged once when that buffer is appended to the final output.
    pub(crate) fn check_pending_bytes(&self, n: usize) -> Result<(), TraversalStop> {
        if self.bytes.saturating_add(n) > self.max_bytes {
            Err(TraversalStop::Bytes)
        } else {
            Ok(())
        }
    }

    pub(crate) fn bytes_used(&self) -> usize {
        self.bytes
    }

    /// Release a temporary descriptor after it has been compared and dropped.
    pub(crate) fn release_bytes(&mut self, n: usize) {
        self.bytes = self.bytes.saturating_sub(n);
    }

    /// Nodes entered so far (freeze patches the wire header with this).
    pub(crate) fn node_count(&self) -> u32 {
        self.nodes
    }
}

// ---------------------------------------------------------------------------
// DynType — the self-contained whitelisted type tree
// ---------------------------------------------------------------------------

/// The whitelisted dynamic type tree (§2; r2 adds List/Variant mirroring
/// PLAN-822's `MirType` rules: records/variants nominal, lists structural).
/// Derived `PartialEq` IS the frozen type-equivalence applied at `is` /
/// `borrow_as` / `take_as`. No Fn/closure/borrow/Place category exists here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DynType {
    Bool,
    I32,
    I64,
    U64,
    F32,
    F64,
    Char,
    Str,
    Record {
        owner: String,
        name: String,
        fields: Vec<DynField>,
    },
    /// Structural: identity is the element type alone (MirType::List).
    List(Box<DynType>),
    /// Nominal: owner + name + arms in declaration order (MirType::Variant;
    /// Option/Result/enums lower to this shape).
    Variant {
        owner: String,
        name: String,
        arms: Vec<DynArm>,
    },
    /// PLAN-964 (L-21): the null value category.
    Nil,
    /// PLAN-964 (L-16/L-20): a shared mutable string-keyed object map.
    /// Structural — any object cell (entry content is compared by the
    /// value's own equality, not the descriptor).
    Object,
    /// Element representation of an ordinary heterogeneous list. Each
    /// element carries its own checked descriptor and payload.
    Dyn,
    /// PLAN-964 (INT-1026/IF-VAL): a neutral external value/callable
    /// reference, identified by provider + kind label. External identity
    /// is the provider-owned cell; no portable freeze is admitted while
    /// live.
    External {
        provider: String,
        kind: u32,
    },
    /// PLAN-964 (L-22): a callable value (a `Value::Closure` reference).
    /// The ONLY category whose pack admits a closure payload (the escape
    /// capture law is unchanged — pack is an explicit erasure surface).
    Callable,
    /// Design 69 r2 (PLAN-1190 T-06): recursive record back-edge. Produced
    /// only when a record appears again on the current type-expansion path
    /// through a record field or single `List<record>` edge (never top-level
    /// and never through a variant payload). Compared by checked nominal
    /// identity `(owner, name)`.
    Handle {
        owner: String,
        name: String,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DynField {
    pub name: String,
    pub ty: DynType,
}

/// One variant arm: a name and an optional payload type (PLAN-822 shape).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DynArm {
    pub name: String,
    pub payload: Option<DynType>,
}

impl DynType {
    /// Stable human-readable descriptor used in mismatch diagnostics (the
    /// same text a wrong-type `take_as` reports).
    pub fn describe(&self) -> String {
        match self {
            DynType::Bool => "bool".into(),
            DynType::I32 => "i32".into(),
            DynType::I64 => "i64".into(),
            DynType::U64 => "u64".into(),
            DynType::F64 => "f64".into(),
            DynType::F32 => "f32".into(),
            DynType::Char => "char".into(),
            DynType::Str => "Str".into(),
            DynType::Record {
                owner,
                name,
                fields,
            } => {
                format!("record {}/{}[{}]", owner, name, fields.len())
            }
            DynType::List(elem) => format!("List<{}>", elem.describe()),
            DynType::Variant { owner, name, arms } => {
                format!("variant {}/{}[{}]", owner, name, arms.len())
            }
            DynType::Nil => "nil".into(),
            DynType::Object => "object".into(),
            DynType::Dyn => "Dyn".into(),
            DynType::External { provider, kind } => {
                format!("external {provider}[{kind}]")
            }
            DynType::Callable => "callable".into(),
            DynType::Handle { owner, name } => format!("handle {owner}/{name}"),
        }
    }

    pub fn handle(owner: &str, name: &str) -> DynType {
        DynType::Handle {
            owner: owner.to_string(),
            name: name.to_string(),
        }
    }

    /// Locate the materialized `DynType::Record` matching `(owner, name)` in
    /// this descriptor tree (used when resolving a `DynType::Handle`).
    pub fn find_record<'a>(&'a self, owner: &str, name: &str) -> Option<&'a DynType> {
        let mut stack = vec![self];
        while let Some(ty) = stack.pop() {
            match ty {
                DynType::Record {
                    owner: ro,
                    name: rn,
                    fields,
                } => {
                    if ro == owner && rn == name {
                        return Some(ty);
                    }
                    for f in fields {
                        stack.push(&f.ty);
                    }
                }
                DynType::List(elem) => stack.push(elem),
                DynType::Variant { arms, .. } => {
                    for a in arms {
                        if let Some(p) = &a.payload {
                            stack.push(p);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Reify a sub-descriptor extracted from `root` so any `Handle` whose
    /// target record is not already an ancestor inside `self` is expanded once
    /// from `root`, keeping the result self-contained and packable.
    pub fn reify_subtype(&self, root: &DynType) -> DynType {
        fn go(ty: &DynType, root: &DynType, ancestors: &mut Vec<(String, String)>) -> DynType {
            match ty {
                DynType::Handle { owner, name } => {
                    if ancestors.iter().any(|(o, n)| o == owner && n == name) {
                        DynType::Handle {
                            owner: owner.clone(),
                            name: name.clone(),
                        }
                    } else if let Some(target) = root.find_record(owner, name) {
                        go(target, root, ancestors)
                    } else {
                        DynType::Handle {
                            owner: owner.clone(),
                            name: name.clone(),
                        }
                    }
                }
                DynType::List(elem) => DynType::List(Box::new(go(elem, root, ancestors))),
                DynType::Record {
                    owner,
                    name,
                    fields,
                } => {
                    ancestors.push((owner.clone(), name.clone()));
                    let out = DynType::Record {
                        owner: owner.clone(),
                        name: name.clone(),
                        fields: fields
                            .iter()
                            .map(|f| DynField {
                                name: f.name.clone(),
                                ty: go(&f.ty, root, ancestors),
                            })
                            .collect(),
                    };
                    ancestors.pop();
                    out
                }
                DynType::Variant { owner, name, arms } => DynType::Variant {
                    owner: owner.clone(),
                    name: name.clone(),
                    arms: arms
                        .iter()
                        .map(|a| DynArm {
                            name: a.name.clone(),
                            payload: a.payload.as_ref().map(|p| go(p, root, ancestors)),
                        })
                        .collect(),
                },
                other => other.clone(),
            }
        }
        go(self, root, &mut Vec::new())
    }

    /// Design 69 r2 (Q-69-03): load-time handle audit against the module's
    /// checked MIR type table. Every `Handle { owner, name }` must:
    /// 1) resolve to a `MirType::Record` in `module.types` (`dyn.handle.unresolved`);
    /// 2) reach back to an initiating recursive record in finite steps through
    ///    valid record-field / single-`List<record>` edges (`dyn.handle.not-recursive`).
    pub fn audit_handles(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<(), (&'static str, String)> {
        use crate::mir::MirType;
        fn reaches_target(
            module: &crate::mir::MirModule,
            start: usize,
            target: usize,
        ) -> bool {
            let mut visited = std::collections::HashSet::new();
            // (idx, list_depth)
            let mut stack = vec![(start, 0u8)];
            while let Some((idx, list_depth)) = stack.pop() {
                if !visited.insert((idx, list_depth)) {
                    continue;
                }
                match module.types.get(idx) {
                    Some(MirType::Record(r)) => {
                        for f in &r.fields {
                            let next = f.ty as usize;
                            if next == target {
                                return true;
                            }
                            stack.push((next, 0));
                        }
                    }
                    Some(MirType::List(l)) if list_depth == 0 => {
                        let next = l.elem as usize;
                        if next == target {
                            return true;
                        }
                        stack.push((next, 1));
                    }
                    _ => {}
                }
            }
            false
        }
        enum Frame<'a> {
            Visit(&'a DynType, u32, bool),
            PopRecord,
        }
        let mut stack = vec![Frame::Visit(self, 1, false)];
        let mut ancestors: Vec<(&str, &str)> = Vec::new();
        while let Some(frame) = stack.pop() {
            match frame {
                Frame::PopRecord => {
                    ancestors.pop();
                }
                Frame::Visit(ty, depth, in_variant) => match ty {
                    DynType::Handle { owner, name } => {
                        if depth == 1 {
                            return Err((
                                "dyn.handle.not-recursive",
                                format!("top-level handle `{owner}/{name}` has no enclosing record"),
                            ));
                        }
                        if in_variant {
                            return Err((
                                "dyn.handle.not-recursive",
                                format!(
                                    "handle `{owner}/{name}` appears inside a variant payload"
                                ),
                            ));
                        }
                        let Some(target_idx) = module.types.iter().position(|t| {
                            matches!(
                                t,
                                MirType::Record(r) if r.owner_module == *owner && r.name == *name
                            )
                        }) else {
                            return Err((
                                "dyn.handle.unresolved",
                                format!(
                                    "handle `{owner}/{name}` does not resolve to a record in module types"
                                ),
                            ));
                        };
                        if !ancestors
                            .iter()
                            .any(|&(ao, an)| ao == owner.as_str() && an == name.as_str())
                            || !reaches_target(module, target_idx, target_idx)
                        {
                            return Err((
                                "dyn.handle.not-recursive",
                                format!(
                                    "handle `{owner}/{name}` does not close a valid recursive record edge"
                                ),
                            ));
                        }
                    }
                    DynType::Record {
                        owner,
                        name,
                        fields,
                    } => {
                        ancestors.push((owner.as_str(), name.as_str()));
                        stack.push(Frame::PopRecord);
                        for f in fields.iter().rev() {
                            stack.push(Frame::Visit(&f.ty, depth + 1, in_variant));
                        }
                    }
                    DynType::List(elem) => {
                        stack.push(Frame::Visit(elem, depth + 1, in_variant));
                    }
                    DynType::Variant { arms, .. } => {
                        for a in arms.iter().rev() {
                            if let Some(p) = &a.payload {
                                stack.push(Frame::Visit(p, depth + 1, true));
                            }
                        }
                    }
                    _ => {}
                },
            }
        }
        Ok(())
    }

    /// Convenience constructor from `(&str, DynType)` field pairs.
    pub fn record(owner: &str, name: &str, fields: Vec<(&str, DynType)>) -> DynType {
        DynType::Record {
            owner: owner.to_string(),
            name: name.to_string(),
            fields: fields
                .into_iter()
                .map(|(n, ty)| DynField {
                    name: n.to_string(),
                    ty,
                })
                .collect(),
        }
    }

    /// Convenience constructor from `(name, Option<DynType>)` arm pairs.
    pub fn variant(owner: &str, name: &str, arms: Vec<(&str, Option<DynType>)>) -> DynType {
        DynType::Variant {
            owner: owner.to_string(),
            name: name.to_string(),
            arms: arms
                .into_iter()
                .map(|(n, p)| DynArm {
                    name: n.to_string(),
                    payload: p,
                })
                .collect(),
        }
    }

    pub fn list(elem: DynType) -> DynType {
        DynType::List(Box::new(elem))
    }
}

// ---------------------------------------------------------------------------
// Pack admission
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DynPackError {
    /// Recursive whitelist rejection: `str-view` / `mut-ref` / `place` at
    /// any depth (r2 adds the PLAN-822 index-token category).
    Unsupported { category: &'static str, depth: u32 },
    /// Value shape does not match the declared type (kind, arity, arm).
    TypeMismatch {
        expected: String,
        actual: String,
        depth: u32,
    },
    /// The declared type itself is malformed (duplicate field/arm names,
    /// width guards) or a list value longer than `MAX_LIST_ELEMS`.
    InvalidType { reason: &'static str },
    /// Traversal budget rejection (depth/nodes — §7; the carried code is
    /// the authoritative stop reason: `av.resource.dyn-depth` or
    /// `av.resource.dyn-nodes`).
    Budget { code: &'static str },
}

impl DynPackError {
    pub fn code(&self) -> &'static str {
        match self {
            DynPackError::Unsupported { .. } => "av.dyn.unsupported",
            DynPackError::TypeMismatch { .. } => "av.dyn.pack-type",
            DynPackError::InvalidType { .. } => "av.dyn.invalid-type",
            DynPackError::Budget { code } => code,
        }
    }
}

/// The type-erased whitelisted value. Constructed ONLY by `pack` (and the
/// portable decoder through the crate-private `from_parts`); the
/// (value, type) pair invariant — whitelist-clean and structurally
/// consistent — holds by construction for every `DynValue` that exists.
#[derive(Debug, PartialEq, Eq)]
pub struct DynValue {
    pub(crate) value: Value,
    pub(crate) ty: DynType,
}

/// Copy an owned descriptor with the same depth bound enforced by pack.
/// Charge and poll during the actual copy, before each allocation.
fn copy_type(ty: &DynType, t: &mut Traversal, embedded: bool) -> Result<DynType, TraversalStop> {
    t.charge_steps(1)?;
    if !embedded {
        t.charge_bytes(std::mem::size_of::<DynType>())?;
    }
    Ok(match ty {
        DynType::Bool => DynType::Bool,
        DynType::I32 => DynType::I32,
        DynType::I64 => DynType::I64,
        DynType::U64 => DynType::U64,
        DynType::F32 => DynType::F32,
        DynType::F64 => DynType::F64,
        DynType::Char => DynType::Char,
        DynType::Str => DynType::Str,
        DynType::Nil => DynType::Nil,
        DynType::Object => DynType::Object,
        DynType::Dyn => DynType::Dyn,
        DynType::External { provider, kind } => {
            t.charge_bytes(provider.len())?;
            DynType::External {
                provider: provider.clone(),
                kind: *kind,
            }
        }
        DynType::Callable => DynType::Callable,
        DynType::Handle { owner, name } => {
            t.charge_bytes(owner.len().saturating_add(name.len()))?;
            DynType::Handle {
                owner: owner.clone(),
                name: name.clone(),
            }
        }
        DynType::List(elem) => DynType::List(Box::new(copy_type(elem, t, false)?)),
        DynType::Record {
            owner,
            name,
            fields,
        } => {
            t.charge_bytes(
                owner
                    .len()
                    .saturating_add(name.len())
                    .saturating_add(fields.len().saturating_mul(std::mem::size_of::<DynField>())),
            )?;
            let mut copied = Vec::with_capacity(fields.len());
            for field in fields {
                t.charge_steps(1)?;
                t.charge_bytes(field.name.len())?;
                copied.push(DynField {
                    name: field.name.clone(),
                    ty: copy_type(&field.ty, t, true)?,
                });
            }
            DynType::Record {
                owner: owner.clone(),
                name: name.clone(),
                fields: copied,
            }
        }
        DynType::Variant { owner, name, arms } => {
            t.charge_bytes(
                owner
                    .len()
                    .saturating_add(name.len())
                    .saturating_add(arms.len().saturating_mul(std::mem::size_of::<DynArm>())),
            )?;
            let mut copied = Vec::with_capacity(arms.len());
            for arm in arms {
                t.charge_steps(1)?;
                t.charge_bytes(arm.name.len())?;
                let payload = match &arm.payload {
                    Some(p) => Some(copy_type(p, t, true)?),
                    None => None,
                };
                copied.push(DynArm {
                    name: arm.name.clone(),
                    payload,
                });
            }
            DynType::Variant {
                owner: owner.clone(),
                name: name.clone(),
                arms: copied,
            }
        }
    })
}

impl DynValue {
    /// Explicit type erasure with full recursive admission (§2): the value
    /// must contain only whitelisted categories at every depth AND match
    /// `ty` structurally. Consumes `value` (move semantics — §5.1.2);
    /// rejected values are dropped with normal cleanup before returning.
    pub fn pack(value: Value, ty: DynType) -> Result<DynValue, DynPackError> {
        Self::pack_with_work(value, ty, &mut || true)
    }

    /// Executor seam: its fuel/cancel check runs during admission, including
    /// wide inactive arms and the value-shape walk. The callback's owner
    /// carries the actual resource or cancellation outcome.
    pub(crate) fn pack_with_work(
        value: Value,
        ty: DynType,
        work: &mut dyn FnMut() -> bool,
    ) -> Result<DynValue, DynPackError> {
        validate_type(&ty, work)?;
        check_shape(&value, &ty, work)?;
        Ok(DynValue { value, ty })
    }

    /// Crate-private trust boundary for the portable decoder: the wire
    /// parse has structurally enforced the whitelist (only whitelisted
    /// tags decode), UTF-8 and char domains; this skips re-validation.
    pub(crate) fn from_parts(value: Value, ty: DynType) -> DynValue {
        DynValue { value, ty }
    }

    pub fn ty(&self) -> &DynType {
        &self.ty
    }

    /// Read-only untyped view (same sharing as `borrow_as`; a shared
    /// reference grants no release or copy right).
    pub fn as_value(&self) -> &Value {
        &self.value
    }

    pub fn is(&self, ty: &DynType) -> bool {
        self.ty == *ty
    }

    /// Checked typed borrow: `Some(&Value)` only when `ty` equals this
    /// value's type under the frozen equivalence; a share grants no
    /// release right and never clones.
    pub fn borrow_as(&self, ty: &DynType) -> Option<&Value> {
        if self.is(ty) {
            Some(&self.value)
        } else {
            None
        }
    }

    /// Checked recovery. A wrong type is a RUNTIME CHECKED failure (§5.5),
    /// not bad input: `Err` carries the original `DynValue` back — the
    /// source stays readable, take-able and owned (V-01/V-12/V-14b).
    pub fn take_as(self, ty: &DynType) -> Result<Value, DynTakeError> {
        if self.ty == *ty {
            Ok(self.value)
        } else {
            Err(DynTakeError {
                expected: ty.describe(),
                actual: self.ty.describe(),
                source: self,
            })
        }
    }

    /// Explicit independent deep copy (§3): fresh `Rc`s, fresh Str buffers
    /// and fresh list buffers — a shared DAG is EXPANDED into a tree
    /// (expanded nodes are what the node budget counts). Budgeted and
    /// cancellable like every traversal; module-level copies mint detached
    /// Str/List handles (id 0, no arena) — in-execution clones route
    /// through the real arena at T-02+.
    pub fn deep_clone(&self, opts: &TraversalOptions) -> Result<DynValue, TraversalStop> {
        enum Rebuild {
            Record(u32),
            List,
            Variant { ty: u32, disc: u32 },
            Object(Vec<ObjectKey>),
            Dyn(DynType),
        }

        enum Work {
            Enter(Value, u32),
            Exit(Rebuild, usize),
        }

        let mut traversal = Traversal::new(opts, MAX_DYN_BYTES);
        let ty = copy_type(&self.ty, &mut traversal, false)?;
        let mut work = vec![Work::Enter(self.value.clone(), 1)];
        let mut values = Vec::new();
        while let Some(task) = work.pop() {
            match task {
                Work::Enter(value, depth) => {
                    traversal.enter_node(depth)?;
                    let child_depth = depth + 1;
                    let base = values.len();
                    match value {
                        Value::Record(record) => {
                            traversal.charge_bytes(byte_cost_cell() + byte_cost_record_extra())?;
                            work.push(Work::Exit(Rebuild::Record(record.ty), base));
                            for child in record.fields.iter().rev() {
                                work.push(Work::Enter(child.clone(), child_depth));
                            }
                        }
                        Value::List(list) => {
                            traversal.charge_bytes(byte_cost_cell() + byte_cost_list_extra())?;
                            work.push(Work::Exit(Rebuild::List, base));
                            for child in list.rc.borrow().elems.iter().rev() {
                                work.push(Work::Enter(child.clone(), child_depth));
                            }
                        }
                        Value::Variant(variant) => {
                            traversal.charge_bytes(byte_cost_cell())?;
                            work.push(Work::Exit(
                                Rebuild::Variant {
                                    ty: variant.ty,
                                    disc: variant.disc,
                                },
                                base,
                            ));
                            if let Some(payload) = variant.payload {
                                work.push(Work::Enter(payload.as_ref().clone(), child_depth));
                            }
                        }
                        Value::Object(object) => {
                            traversal.charge_bytes(byte_cost_cell() + byte_cost_record_extra())?;
                            let object = object.borrow();
                            let mut keys = Vec::new();
                            for (key, _) in &object.entries {
                                traversal.charge_steps(1)?;
                                traversal.charge_bytes(key.text_bytes().map_or(0, <[u8]>::len))?;
                                keys.push(key.clone().detached());
                            }
                            work.push(Work::Exit(Rebuild::Object(keys), base));
                            for (_, child) in object.entries.iter().rev() {
                                work.push(Work::Enter(child.clone(), child_depth));
                            }
                        }
                        Value::Dyn(dynamic) => {
                            traversal.charge_bytes(byte_cost_cell())?;
                            let ty = copy_type(dynamic.ty(), &mut traversal, false)?;
                            work.push(Work::Exit(Rebuild::Dyn(ty), base));
                            work.push(Work::Enter(dynamic.as_value().clone(), child_depth));
                        }
                        leaf => {
                            traversal.charge_bytes(leaf_cost(&leaf))?;
                            values.push(clone_leaf(&leaf));
                        }
                    }
                }
                Work::Exit(rebuild, base) => {
                    let mut children = values.split_off(base);
                    let value = match rebuild {
                        Rebuild::Record(ty) => Value::Record(Rc::new(RecordValue {
                            ty,
                            fields: children,
                        })),
                        Rebuild::List => Value::List(ListHandle::detached(children)),
                        Rebuild::Variant { ty, disc } => Value::Variant(VariantValue {
                            ty,
                            disc,
                            payload: children.pop().map(Rc::new),
                        }),
                        Rebuild::Object(keys) => {
                            Value::Object(Rc::new(std::cell::RefCell::new(ObjectData {
                                entries: keys.into_iter().zip(children).collect(),
                            })))
                        }
                        Rebuild::Dyn(ty) => Value::Dyn(Rc::new(DynValue::from_parts(
                            children.pop().expect("box has one child"),
                            ty,
                        ))),
                    };
                    values.push(value);
                }
            }
        }
        values
            .pop()
            .map(|value| DynValue::from_parts(value, ty))
            .ok_or(TraversalStop::Nodes)
    }
}

/// Wrong-type `take_as` failure: `source` is the unconsumed original.
/// (Deliberately NOT `Clone`: a container copy would silently share the
/// payload — independent copies go through `deep_clone`.)
#[derive(Debug)]
pub struct DynTakeError {
    pub expected: String,
    pub actual: String,
    pub source: DynValue,
}

impl DynTakeError {
    pub fn code(&self) -> &'static str {
        "av.dyn.take-type"
    }
    /// Recover the untouched original value container.
    pub fn into_source(self) -> DynValue {
        self.source
    }
}

// ---------------------------------------------------------------------------
// Pack helpers (iterative — no host-stack recursion anywhere)
// ---------------------------------------------------------------------------

/// Validate the TYPE tree itself: unique field/arm names, the core width
/// guards (`MAX_RECORD_FIELDS`; arms reuse it, r2-frozen), per-node depth,
/// and a node ceiling (`MAX_DYN_NODES` — a hand-built owned tree wider
/// than what freeze/unfreeze/clone would ever admit is rejected here, at
/// the single constructor gate every DynValue passes through).
fn validate_type(ty: &DynType, work: &mut dyn FnMut() -> bool) -> Result<(), DynPackError> {
    enum Step<'a> {
        Visit(&'a DynType, u32, bool, u8),
        PopRecord,
    }
    let mut stack: Vec<Step<'_>> = vec![Step::Visit(ty, 1, false, 0)];
    let mut ancestors: Vec<(&str, &str)> = Vec::new();
    let mut nodes: u32 = 0;
    let mut back_edges: usize = 0;
    while let Some(step) = stack.pop() {
        let (t, depth, in_variant, list_depth) = match step {
            Step::PopRecord => {
                ancestors.pop();
                continue;
            }
            Step::Visit(t, depth, in_variant, list_depth) => (t, depth, in_variant, list_depth),
        };
        if !work() {
            return Err(DynPackError::Budget {
                code: "av.dyn.work-stopped",
            });
        }
        if depth > MAX_DYN_DEPTH {
            return Err(DynPackError::Budget {
                code: "av.resource.dyn-depth",
            });
        }
        if !matches!(t, DynType::Handle { .. }) {
            nodes += 1;
            if nodes > MAX_DYN_NODES {
                return Err(DynPackError::Budget {
                    code: "av.resource.dyn-nodes",
                });
            }
        }
        match t {
            DynType::Record {
                owner,
                name,
                fields,
            } => {
                if fields.len() > MAX_RECORD_FIELDS {
                    return Err(DynPackError::InvalidType {
                        reason: "field-count",
                    });
                }
                let mut names: HashSet<&str> = HashSet::new();
                ancestors.push((owner.as_str(), name.as_str()));
                stack.push(Step::PopRecord);
                for f in fields.iter().rev() {
                    if !work() {
                        return Err(DynPackError::Budget {
                            code: "av.dyn.work-stopped",
                        });
                    }
                    if !names.insert(f.name.as_str()) {
                        return Err(DynPackError::InvalidType {
                            reason: "duplicate-field",
                        });
                    }
                    stack.push(Step::Visit(&f.ty, depth + 1, in_variant, 0));
                }
            }
            DynType::Variant { arms, .. } => {
                if arms.len() > MAX_RECORD_FIELDS {
                    return Err(DynPackError::InvalidType {
                        reason: "arm-count",
                    });
                }
                let mut names: HashSet<&str> = HashSet::new();
                for a in arms.iter().rev() {
                    if !work() {
                        return Err(DynPackError::Budget {
                            code: "av.dyn.work-stopped",
                        });
                    }
                    if !names.insert(a.name.as_str()) {
                        return Err(DynPackError::InvalidType {
                            reason: "duplicate-arm",
                        });
                    }
                    if let Some(p) = &a.payload {
                        stack.push(Step::Visit(p, depth + 1, true, 0));
                    }
                }
            }
            DynType::List(elem) => {
                stack.push(Step::Visit(
                    elem,
                    depth + 1,
                    in_variant,
                    list_depth.saturating_add(1),
                ));
            }
            DynType::Handle { owner, name } => {
                if depth == 1 {
                    return Err(DynPackError::InvalidType {
                        reason: "top-level-handle",
                    });
                }
                if in_variant {
                    return Err(DynPackError::InvalidType {
                        reason: "handle-in-variant",
                    });
                }
                if list_depth > 1 {
                    return Err(DynPackError::InvalidType {
                        reason: "non-record-cycle",
                    });
                }
                if !ancestors
                    .iter()
                    .any(|&(ao, an)| ao == owner.as_str() && an == name.as_str())
                {
                    return Err(DynPackError::InvalidType {
                        reason: "unresolved-handle",
                    });
                }
                back_edges += 1;
                if back_edges > MAX_RECURSIVE_BACK_EDGES {
                    return Err(DynPackError::Budget {
                        code: "av.resource.dyn-nodes",
                    });
                }
            }
            _ => {}
        }
    }
    if back_edges > 0 && (nodes as usize) > MAX_RECURSIVE_TYPE_NODES {
        return Err(DynPackError::Budget {
            code: "av.resource.dyn-nodes",
        });
    }
    Ok(())
}

/// Recursive-shape admission of (value, type): whitelist at every depth +
/// structural match, with the same per-node depth rule freeze applies
/// (a packable tree is exactly a freezable one). The work stack holds
/// SHALLOW-cloned values (handle bumps — RefCell buffers are read once,
/// guards never outlive an iteration).
fn check_shape(
    value: &Value,
    ty: &DynType,
    work: &mut dyn FnMut() -> bool,
) -> Result<(), DynPackError> {
    enum Step<'a> {
        Visit(Value, &'a DynType, u32),
        PopValue(usize),
    }
    let mut active_containers: Vec<usize> = Vec::new();
    let mut stack: Vec<Step<'_>> = vec![Step::Visit(value.clone(), ty, 1)];
    while let Some(step) = stack.pop() {
        let (v, t, depth) = match step {
            Step::PopValue(ptr) => {
                if let Some(pos) = active_containers.iter().rposition(|&p| p == ptr) {
                    active_containers.remove(pos);
                }
                continue;
            }
            Step::Visit(v, t, depth) => (v, t, depth),
        };
        if !work() {
            return Err(DynPackError::Budget {
                code: "av.dyn.work-stopped",
            });
        }
        if depth > MAX_DYN_DEPTH {
            return Err(DynPackError::Budget {
                code: "av.resource.dyn-depth",
            });
        }
        use DynType as T;
        let ok = match (&v, t) {
            (Value::Bool(_), T::Bool)
            | (Value::I32(_), T::I32)
            | (Value::I64(_), T::I64)
            | (Value::U64(_), T::U64)
            | (Value::F32(_), T::F32)
            | (Value::F64(_), T::F64)
            | (Value::Char(_), T::Char)
            | (Value::Str(_), T::Str) => true,
            (Value::Record(_), T::Handle { owner, name }) => {
                let Some(resolved) = ty.find_record(owner, name) else {
                    return Err(DynPackError::InvalidType {
                        reason: "unresolved-handle",
                    });
                };
                stack.push(Step::Visit(v.clone(), resolved, depth));
                true
            }
            (Value::Record(rec), T::Record { fields, .. }) => {
                let ptr = std::rc::Rc::as_ptr(rec) as usize;
                if active_containers.contains(&ptr) {
                    return Err(DynPackError::InvalidType {
                        reason: "cyclic-value",
                    });
                }
                if rec.fields.len() != fields.len() {
                    return Err(DynPackError::TypeMismatch {
                        expected: t.describe(),
                        actual: format!("record with {} fields", rec.fields.len()),
                        depth,
                    });
                }
                active_containers.push(ptr);
                stack.push(Step::PopValue(ptr));
                for (fv, ft) in rec.fields.iter().zip(fields.iter()) {
                    if !work() {
                        return Err(DynPackError::Budget {
                            code: "av.dyn.work-stopped",
                        });
                    }
                    stack.push(Step::Visit(fv.clone(), &ft.ty, depth + 1));
                }
                true
            }
            (Value::List(h), T::List(elem)) => {
                let ptr = std::rc::Rc::as_ptr(&h.rc) as usize;
                if active_containers.contains(&ptr) {
                    return Err(DynPackError::InvalidType {
                        reason: "cyclic-value",
                    });
                }
                let n = h.rc.borrow().elems.len();
                if n > MAX_LIST_ELEMS {
                    return Err(DynPackError::InvalidType {
                        reason: "list-length",
                    });
                }
                let elems = h.rc.borrow().elems.clone();
                active_containers.push(ptr);
                stack.push(Step::PopValue(ptr));
                for ev in elems.iter() {
                    if !work() {
                        return Err(DynPackError::Budget {
                            code: "av.dyn.work-stopped",
                        });
                    }
                    stack.push(Step::Visit(ev.clone(), elem, depth + 1));
                }
                true
            }
            (Value::Variant(var), T::Variant { arms, .. }) => {
                let arm = match arms.get(var.disc as usize) {
                    Some(a) => a,
                    None => {
                        return Err(DynPackError::TypeMismatch {
                            expected: t.describe(),
                            actual: format!("arm #{} out of range", var.disc),
                            depth,
                        })
                    }
                };
                match (&var.payload, &arm.payload) {
                    (Some(p), Some(pt)) => {
                        stack.push(Step::Visit((**p).clone(), pt, depth + 1));
                        true
                    }
                    (None, None) => true,
                    _ => {
                        return Err(DynPackError::TypeMismatch {
                            expected: t.describe(),
                            actual: "arm payload presence mismatch".to_string(),
                            depth,
                        })
                    }
                }
            }
            // Whitelist rejections fire BEFORE the generic mismatch arm: a
            // borrow/index-token category is unsupported at any depth even
            // when the declared type would otherwise disagree (§5.1.1, V-12).
            (Value::StrView(_), _) => {
                return Err(DynPackError::Unsupported {
                    category: "str-view",
                    depth,
                })
            }
            (Value::MutRef(_), _) => {
                return Err(DynPackError::Unsupported {
                    category: "mut-ref",
                    depth,
                })
            }
            (Value::Place(_), _) => {
                return Err(DynPackError::Unsupported {
                    category: "place",
                    depth,
                })
            }
            // PLAN-964: a closure payload is admitted ONLY under the
            // declared Callable category (the pack surface is the explicit
            // erasure gate; the escape capture law is unchanged). This
            // whitelist arm must precede the generic closure rejection.
            (Value::Closure(_), T::Callable) => true,
            (Value::Closure(_), _) => {
                return Err(DynPackError::Unsupported {
                    category: "closure",
                    depth,
                })
            }
            (Value::Nil, T::Nil) => true,
            (Value::Dyn(value), T::Dyn) if depth > 1 => {
                check_whitelist(value.as_value(), work, depth + 1)?;
                true
            }
            (Value::Object(o), T::Object) => {
                let cell = o.borrow();
                let entries: Vec<(ObjectKey, Value)> = cell.entries.clone();
                for (_k, v) in entries.into_iter() {
                    if !work() {
                        return Err(DynPackError::Budget {
                            code: "av.dyn.work-stopped",
                        });
                    }
                    check_whitelist(&v, work, depth + 1)?;
                }
                true
            }
            (Value::External(e), T::External { provider, kind }) => {
                let cell = e.borrow();
                cell.provider == *provider && cell.kind == *kind
            }
            (Value::Nil, _) => {
                return Err(DynPackError::TypeMismatch {
                    expected: t.describe(),
                    actual: "nil".to_string(),
                    depth,
                })
            }
            (Value::Object(_), _) => {
                return Err(DynPackError::TypeMismatch {
                    expected: t.describe(),
                    actual: "object".to_string(),
                    depth,
                })
            }
            (Value::External(_), _) => {
                return Err(DynPackError::TypeMismatch {
                    expected: t.describe(),
                    actual: "external".to_string(),
                    depth,
                })
            }
            _ => false,
        };
        if !ok {
            return Err(DynPackError::TypeMismatch {
                expected: t.describe(),
                actual: v.type_name().to_string(),
                depth,
            });
        }
    }
    Ok(())
}

/// PLAN-964: whitelist-cleanliness walk over an OBJECT ENTRY value — no
/// declared descriptor exists for entries (the object's DynType is the
/// structural `Object`), so this admits only the whitelisted categories at
/// every depth and rejects borrow/index-token/closure categories exactly
/// like `check_shape`'s unsupported arm. Budgeted by depth and work.
fn check_whitelist(
    value: &Value,
    work: &mut dyn FnMut() -> bool,
    depth: u32,
) -> Result<(), DynPackError> {
    let mut stack: Vec<(Value, u32)> = vec![(value.clone(), depth)];
    while let Some((v, d)) = stack.pop() {
        if !work() {
            return Err(DynPackError::Budget {
                code: "av.dyn.work-stopped",
            });
        }
        if d > MAX_DYN_DEPTH {
            return Err(DynPackError::Budget {
                code: "av.resource.dyn-depth",
            });
        }
        match &v {
            Value::Bool(_)
            | Value::I32(_)
            | Value::I64(_)
            | Value::U64(_)
            | Value::F32(_)
            | Value::F64(_)
            | Value::Char(_)
            | Value::Str(_)
            | Value::I8(_)
            | Value::U8(_)
            | Value::U32(_)
            | Value::Unit
            | Value::Nil => {}
            Value::Record(rec) => {
                for f in rec.fields.iter() {
                    stack.push((f.clone(), d + 1));
                }
            }
            Value::List(h) => {
                let elems = h.rc.borrow().elems.clone();
                for e in elems.into_iter() {
                    stack.push((e, d + 1));
                }
            }
            Value::Variant(var) => {
                if let Some(p) = var.payload.as_ref() {
                    stack.push((p.as_ref().clone(), d + 1));
                }
            }
            Value::Object(o) => {
                let cell = o.borrow();
                let entries: Vec<(ObjectKey, Value)> = cell.entries.clone();
                for (_k, ev) in entries.into_iter() {
                    stack.push((ev, d + 1));
                }
            }
            Value::StrView(_) => {
                return Err(DynPackError::Unsupported {
                    category: "str-view",
                    depth: d,
                })
            }
            Value::MutRef(_) => {
                return Err(DynPackError::Unsupported {
                    category: "mut-ref",
                    depth: d,
                })
            }
            Value::Place(_) => {
                return Err(DynPackError::Unsupported {
                    category: "place",
                    depth: d,
                })
            }
            Value::Closure(_) => {
                return Err(DynPackError::Unsupported {
                    category: "closure",
                    depth: d,
                })
            }
            Value::External(_) => {
                return Err(DynPackError::Unsupported {
                    category: "external",
                    depth: d,
                })
            }
            Value::Dyn(value) => stack.push((value.as_value().clone(), d + 1)),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Shared size accounting (same cost model as Value::deep_size, computed
// iteratively by the callers so every node is charged exactly ONCE: one
// `Value` cell per node, container headers at container nodes, Str payload
// bytes at their leaf)
// ---------------------------------------------------------------------------

pub(crate) fn byte_cost_cell() -> usize {
    std::mem::size_of::<Value>()
}

pub(crate) fn byte_cost_record_extra() -> usize {
    std::mem::size_of::<Vec<Value>>()
}

/// A list rebuild allocates `elems` AND `elem_gens` (two Vec headers).
pub(crate) fn byte_cost_list_extra() -> usize {
    std::mem::size_of::<Vec<Value>>() * 2
}

pub(crate) fn leaf_cost(v: &Value) -> usize {
    byte_cost_cell()
        + match v {
            Value::Str(s) => s.bytes().len(),
            _ => 0,
        }
}

fn clone_leaf(v: &Value) -> Value {
    match v {
        Value::Str(h) => Value::Str(StrHandle::detached(h.bytes().to_vec().into_boxed_slice())),
        other => other.clone(),
    }
}
