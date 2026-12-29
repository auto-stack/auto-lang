//! Owned-profile ownership dataflow (PLAN-821, contract-decision §5).
//!
//! The extension of 820's definite-initialization must-worklist to the
//! full slot-state lattice of the owned profile:
//!
//! * `init`    — MUST (intersection at merges): the slot has been defined.
//! * `moved`   — MAY (union at merges): killed by MOVE / CALL move-in /
//!   AGGREGATE/FIELD_SET operand transfer on ANY reachable path.
//! * `dropped` — MAY (union): explicit DROP consumed the value (T-03 gate).
//! * live borrow tokens — MAY (union): StrView slots holding an active
//!   borrow, each carrying a root-set (slots it is rooted at, plus the
//!   EXTERNAL sentinel for params that arrived as views from the caller).
//!
//! §5.5 r3 rules: reads need init ∧ ¬moved; a moved root on any path
//! blocks subsequent reads (V-11/V-12 branch-merge discrimination);
//! active tokens block root writes/moves (root-conservative); RETURN of a
//! StrView requires the root-set to be empty-or-external (borrow-escape,
//! 782). Loop back-edges iterate to a fixpoint from the optimistic empty
//! MAY states (zero-iteration loops stay conservative: anything the back
//! edge may carry flows in).
//!
//! Only slots the program actually references participate (the tokens and
//! roots ARE slot indices — no per-field explosion; worklist steps charge
//! the shared verification budget).

use crate::contract::MAX_TABLE_ENTRIES;
use crate::mir::{CalleeRef, MirInstr, MirModule, MirType, SlotKind, Terminator};
use crate::mir_verify::MirVerifyError;
use crate::SpanInfo;
use std::collections::{BTreeSet, VecDeque};
use std::ops::{Index, IndexMut};
use std::sync::Arc;

mod regions;
use regions::{Regions, States};

#[derive(Clone, Copy)]
enum Schedule {
    Whole,
    Static,
    #[cfg(test)]
    Differential,
}

/// The sentinel root bit (one past the last slot): a token whose roots
/// include it flows from a StrView PARAM (the caller's frame — the callee
/// cannot and does not enumerate it).
// The EXTERNAL sentinel root bit is index `n_slots` (set up per function);
// no standalone constant is needed.

/// Whether a type owns resources (derived classification — never
/// input-claimed): `Str`, resource records/containers, or a closure value
/// whose environment is managed by the closure runtime.
pub fn type_is_owned(m: &MirModule, ty: u32) -> bool {
    match m.types.get(ty as usize) {
        Some(t) => type_is_owned_type_of(m, t),
        None => false,
    }
}

/// Type-value form of [] (adapter-side convenience).
pub fn type_is_owned_type_of(m: &MirModule, t: &MirType) -> bool {
    match t {
        MirType::Str => true,
        MirType::Record(r) => record_reaches_resource(m, r),
        // PLAN-822: containers own (buffers/elements/payloads need drop).
        MirType::List(_)
        | MirType::Array(_)
        | MirType::Variant(_)
        | MirType::Closure(_)
        | MirType::ExternHandle(_) => true,
        _ => false,
    }
}

/// PLAN-1035 (F34): whether a record's transitive field closure reaches a
/// RESOURCE LEAF — an owned `Str`, a `List` buffer, a `Variant` payload, or a
/// closure environment. This is the derived resource classification shared
/// with layout's `is_copy` derivation; a record carrying any of these needs
/// a real transfer/drop and is therefore NOT copyable. Records reaching only
/// scalars (and borrowed views, which mirror.field-borrow rejects as fields)
/// stay pure values and keep their implicit Copy.
pub fn record_reaches_resource(m: &MirModule, r: &crate::mir::RecordTypeRef) -> bool {
    // Iterative transitive closure over the (verified acyclic) field graph.
    let mut stack: Vec<u32> = r.fields.iter().map(|f| f.ty).collect();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(t) = stack.pop() {
        if !seen.insert(t) {
            continue;
        }
        match m.types.get(t as usize) {
            Some(MirType::Str) => return true,
            // PLAN-1035: the non-Str owned leaves end the search immediately
            // (a List/Variant/Closure field is a resource edge; its inner
            // carriers are the runtime's responsibility, not this shape's).
            Some(MirType::List(_))
            | Some(MirType::Array(_))
            | Some(MirType::Variant(_))
            | Some(MirType::Closure(_))
            | Some(MirType::ExternHandle(_)) => return true,
            Some(MirType::Record(inner)) => {
                for f in &inner.fields {
                    stack.push(f.ty);
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether a slot type can ROOT a borrow (VIEW sources and FIELD_GET bases).
pub fn type_is_rootable(m: &MirModule, ty: u32) -> bool {
    matches!(
        m.types.get(ty as usize),
        Some(MirType::Str) | Some(MirType::Record(_))
    )
}

/// PLAN-822: whether the given variant arm's payload is an OWNED type (its
/// projection is a transfer; Copy payloads stay readable). `false` for
/// no-payload arms and unknown slots (typing caught those earlier).
pub fn variant_payload_is_owned(
    m: &MirModule,
    f: &crate::mir::MirFunction,
    slot: usize,
    disc: u32,
) -> bool {
    let Some(slot_ty) = f.slots.get(slot).map(|s| s.ty) else {
        return false;
    };
    let Some(MirType::Variant(v)) = m.types.get(slot_ty as usize) else {
        return false;
    };
    v.arms
        .get(disc as usize)
        .and_then(|a| a.payload)
        .map_or(false, |pt| type_is_owned(m, pt))
}

#[derive(Clone, PartialEq, Eq)]
struct Bitsets {
    words: Vec<u64>,
    n_bits: usize,
}

impl Bitsets {
    fn new(n_bits: usize) -> Self {
        Bitsets {
            words: vec![0u64; n_bits.div_ceil(64)],
            n_bits,
        }
    }
    fn set(&mut self, i: usize) {
        if i < self.n_bits {
            self.words[i / 64] |= 1 << (i % 64);
        }
    }
    fn clear(&mut self, i: usize) {
        if i < self.n_bits {
            self.words[i / 64] &= !(1 << (i % 64));
        }
    }
    fn get(&self, i: usize) -> bool {
        i < self.n_bits && (self.words[i / 64] >> (i % 64)) & 1 == 1
    }
    fn set_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.words
            .iter()
            .copied()
            .enumerate()
            .flat_map(|(word, mut bits)| {
                std::iter::from_fn(move || {
                    if bits == 0 {
                        return None;
                    }
                    let bit = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    Some(word * 64 + bit)
                })
            })
    }
    fn union_with(&mut self, o: &Bitsets) {
        for (a, b) in self.words.iter_mut().zip(o.words.iter()) {
            *a |= *b;
        }
    }
    fn intersect_with(&mut self, o: &Bitsets) {
        for (a, b) in self.words.iter_mut().zip(o.words.iter()) {
            *a &= *b;
        }
    }
    fn eq(&self, o: &Bitsets) -> bool {
        self.words == o.words
    }
}

#[derive(Clone, PartialEq, Eq)]
enum TokenRoots {
    One(usize),
    Many(Bitsets),
}

impl TokenRoots {
    fn get(&self, root: usize) -> bool {
        match self {
            Self::One(index) => *index == root,
            Self::Many(bits) => bits.get(root),
        }
    }

    fn union_with(&mut self, other: &Self, root_bits: usize) {
        match (&mut *self, other) {
            (Self::One(a), Self::One(b)) if a == b => {}
            (Self::One(a), Self::One(b)) => {
                let mut bits = Bitsets::new(root_bits);
                bits.set(*a);
                bits.set(*b);
                *self = Self::Many(bits);
            }
            (Self::One(a), Self::Many(bits)) => {
                let mut bits = bits.clone();
                bits.set(*a);
                *self = Self::Many(bits);
            }
            (Self::Many(bits), Self::One(root)) => bits.set(*root),
            (Self::Many(a), Self::Many(b)) => a.union_with(b),
        }
    }
}

/// Shared slot indices with compact, separately cloned facts for each block.
#[derive(Clone)]
struct SlotFacts<T> {
    indices: Arc<[usize]>,
    values: Vec<Option<T>>,
}

impl<T: Clone> SlotFacts<T> {
    fn new(n: usize, slots: impl IntoIterator<Item = usize>) -> Self {
        let mut slots = slots.into_iter().peekable();
        if slots.peek().is_none() {
            return Self {
                indices: Arc::from([]),
                values: Vec::new(),
            };
        }
        let mut indices = vec![usize::MAX; n];
        let mut count = 0;
        for slot in slots {
            indices[slot] = count;
            count += 1;
        }
        Self {
            indices: indices.into(),
            values: vec![None; count],
        }
    }

    fn empty_like(&self) -> Self {
        Self {
            indices: Arc::clone(&self.indices),
            values: vec![None; self.values.len()],
        }
    }

    fn get(&self, slot: usize) -> Option<&Option<T>> {
        self.values.get(*self.indices.get(slot)?)
    }

    fn get_mut(&mut self, slot: usize) -> Option<&mut Option<T>> {
        self.values.get_mut(*self.indices.get(slot)?)
    }
}

impl<T> Index<usize> for SlotFacts<T> {
    type Output = Option<T>;
    fn index(&self, slot: usize) -> &Self::Output {
        &self.values[self.indices[slot]]
    }
}

impl<T> IndexMut<usize> for SlotFacts<T> {
    fn index_mut(&mut self, slot: usize) -> &mut Self::Output {
        &mut self.values[self.indices[slot]]
    }
}

/// An over-approximation used only to charge the worst-case memory.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootSource {
    None,
    Direct(usize),
    Alias(usize),
    Resolving,
    Single,
    Many,
}

fn count_multi_root_tokens(f: &crate::mir::MirFunction, tokens: &[bool]) -> usize {
    let n = f.slots.len();
    let mut sources = vec![RootSource::None; n];
    let mut add = |slot: usize, source| {
        if tokens[slot] {
            let old = &mut sources[slot];
            *old = if *old == RootSource::None || *old == source {
                source
            } else {
                RootSource::Many
            };
        }
    };
    for (slot, shape) in f.slots.iter().enumerate() {
        if shape.kind == SlotKind::Param {
            add(slot, RootSource::Direct(n));
        }
    }
    for instr in f.blocks.iter().flat_map(|block| &block.instrs) {
        match instr {
            MirInstr::View { dst, src } | MirInstr::MutRef { dst, src } => {
                add(*dst as usize, RootSource::Direct(*src as usize));
            }
            MirInstr::FieldGet { dst, base, .. }
            | MirInstr::ListFieldGet { dst, base, .. }
            | MirInstr::ListFieldView { dst, base, .. }
            | MirInstr::ListPlace { dst, base, .. } => {
                add(*dst as usize, RootSource::Direct(*base as usize));
            }
            MirInstr::Copy { dst, src } | MirInstr::StrSlice { dst, view: src, .. } => {
                add(*dst as usize, RootSource::Alias(*src as usize));
            }
            MirInstr::Call { dst, args, .. } if tokens[*dst as usize] => {
                let source = if args.iter().any(|arg| tokens[*arg as usize]) {
                    RootSource::Many
                } else {
                    RootSource::Direct(n)
                };
                add(*dst as usize, source);
            }
            _ => {}
        }
    }
    // A slot with only one alias follows that source. A cycle consisting
    // solely of aliases has no defining root. Resolve each chain once.
    let mut chain = Vec::new();
    for first in 0..n {
        let mut slot = first;
        while let RootSource::Alias(source) = sources[slot] {
            sources[slot] = RootSource::Resolving;
            chain.push(slot);
            slot = source;
        }
        let resolved = if sources[slot] == RootSource::Many {
            RootSource::Many
        } else {
            RootSource::Single
        };
        for alias in chain.drain(..) {
            sources[alias] = resolved;
        }
    }
    sources
        .iter()
        .filter(|&&source| source == RootSource::Many)
        .count()
}

/// One program-point ownership state.
#[derive(Clone)]
struct OwnState {
    init: Bitsets,    // must
    moved: Bitsets,   // may
    dropped: Bitsets, // may
    tokens_live: Bitsets,
    /// Provenance for active borrows and retained places. Only token slots
    /// have entries. Roots are slot indices plus the EXTERNAL sentinel.
    token_roots: SlotFacts<TokenRoots>,
    /// R3-F08 per-field consumption: the set of field paths already MOVED
    /// OUT of a root via FIELD_MOVE. SPARSE — only roots that saw a
    /// FIELD_MOVE carry `Some`. A recorded path may not be extracted (or
    /// read) again; the ROOT itself stays live for its remaining fields
    /// (the internal t_MutRet wrapper is consumed field by field — the
    /// multi-mut / owned-result source shapes), while any WHOLE-root use
    /// of a partially-consumed root is a use-after-move (the language
    /// keeps rejecting partial moves of source values; FIELD_MOVE is the
    /// adapter's internal channel).
    moved_fields: SlotFacts<BTreeSet<Vec<u16>>>,
    /// PLAN-822 variant guard facts — MUST facts (intersected at joins):
    /// the (root slot, disc) pairs proven by a VARIANT_GUARD since the
    /// root's last (re)definition. Facts die on the root's redefinition,
    /// a VARIANT_SWITCH, or a possibly-writing CALL (§5.5).
    guards: std::collections::BTreeSet<(usize, u32)>,
    /// PLAN-822 payload-moved arms — MAY facts (unioned at joins): per
    /// variant root, the arms whose OWNED payload was already projected
    /// out (the arm reads as moved; Copy payloads never land here).
    variant_moved: std::collections::BTreeMap<usize, std::collections::BTreeSet<u32>>,
}

impl OwnState {
    fn clone_empty_like(&self) -> OwnState {
        OwnState {
            init: Bitsets::new(self.init.n_bits),
            moved: Bitsets::new(self.moved.n_bits),
            dropped: Bitsets::new(self.dropped.n_bits),
            tokens_live: Bitsets::new(self.tokens_live.n_bits),
            token_roots: self.token_roots.empty_like(),
            moved_fields: self.moved_fields.empty_like(),
            guards: std::collections::BTreeSet::new(),
            variant_moved: std::collections::BTreeMap::new(),
        }
    }

    /// R4-F08: an accessed path is dead when ANY moved path OVERLAPS it
    /// — an already-extracted ANCESTOR took the whole subtree with it,
    /// and a value whose DESCENDANT was extracted is no longer a
    /// complete initialized value. Exact equality is not enough (the
    /// parent-then-child shape used to slip to the executor as an
    /// unresolvable-path Infra).
    fn field_moved(&self, root: usize, path: &[u16]) -> bool {
        self.moved_fields
            .get(root)
            .and_then(Option::as_ref)
            .is_some_and(|m| {
                m.iter().any(|p| {
                    let n = p.len().min(path.len());
                    p[..n] == path[..n]
                })
            })
    }

    /// A DEFINITION establishes a fresh complete value in the slot: all
    /// whole-slot may facts reset — and (R4-F08) the per-field
    /// consumption state dies with the old owner: a re-initialized root
    /// (fresh Call wrapper, re-Aggregated record, loop-carried redefinition)
    /// is consumable again. PLAN-822: a re-defined variant root loses its
    /// guard facts and payload-moved arms with the old value.
    fn define_slot(&mut self, s: usize) {
        self.init.set(s);
        self.moved.clear(s);
        self.dropped.clear(s);
        if let Some(fields) = self.moved_fields.get_mut(s) {
            *fields = None;
        }
        self.guards.retain(|(root, _)| *root != s);
        self.variant_moved.remove(&s);
    }
}

fn words_of(n: usize) -> usize {
    n.div_ceil(64)
}

/// PLAN-1154：所有权/init 不动点工作队列的**防御性 visit 上界**（防实现 bug
/// 死循环；格单调性保证正常收敛，真正的资源闸门是循环内每 visit 检查的冻结
/// `MAX_VERIFY_WORK_STEPS`）。
///
/// 上界必须随**槽位数**缩放：单调位集下每槽位翻转有常数次上界（所有权 4 个
/// 位集 + 稀疏根集增长 ≈ 6 次，系数取 16＝2 后继 × 8 次，留 2× 余量），每次
/// 变更沿 ≤2 个后继重播 ⇒ 合法收敛 ≤ blocks×(16×n + 16) + 1024 次 visit。
/// 旧 blocks×16+1024 不随槽位缩放：031-paint 的 ColorPicker 隐藏 handler
///（261 blocks × 907 slots）实测需 5984 visit 单调收敛（≈23/block，两次运行
/// 完全一致），旧界 5200 必拒——纯误耗预算。
pub(crate) fn defensive_visit_bound(blocks: usize, slots: usize) -> u64 {
    let per_block = 16u64
        .saturating_mul(slots as u64)
        .saturating_add(16);
    (blocks as u64).saturating_mul(per_block).saturating_add(1024)
}

/// Run the ownership analysis for one function of an OWNED-profile module.
/// `steps` and `analysis_bytes` charge the shared verification budgets.
/// Errors carry the function's span mapping via `span_of`.
pub fn verify_owned_function(
    m: &MirModule,
    f: &crate::mir::MirFunction,
    steps: &mut u64,
    analysis_bytes: &mut u64,
    span_of: &dyn Fn(u32) -> Option<SpanInfo>,
) -> Result<(), MirVerifyError> {
    verify_owned_function_limited(
        m, f, steps, analysis_bytes, span_of, crate::contract::MAX_VERIFY_WORK_STEPS, false,
    )
}

pub(crate) fn verify_owned_function_limited(
    m: &MirModule,
    f: &crate::mir::MirFunction,
    steps: &mut u64,
    analysis_bytes: &mut u64,
    span_of: &dyn Fn(u32) -> Option<SpanInfo>,
    step_limit: u64,
    static_age: bool,
) -> Result<(), MirVerifyError> {
    let schedule = if static_age { Schedule::Static } else { Schedule::Whole };
    verify_owned_function_impl(m, f, steps, analysis_bytes, span_of, true, step_limit, schedule)
}
fn verify_owned_function_impl(
    m: &MirModule,
    f: &crate::mir::MirFunction,
    steps: &mut u64,
    analysis_bytes: &mut u64,
    span_of: &dyn Fn(u32) -> Option<SpanInfo>,
    compact_side_tables: bool,
    step_limit: u64,
    schedule: Schedule,
) -> Result<(), MirVerifyError> {
    let n = f.slots.len();
    let blocks = f.blocks.len();
    let root_bits = n + 1; // + EXTERNAL sentinel
    let token_slots: Vec<usize> = f
        .slots
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            matches!(
                m.types.get(s.ty as usize),
                Some(MirType::StrView)
                    | Some(MirType::MutRef)
                    // F822-R7-01: a Place slot carries a RETAINED root
                    // set (minted by LIST_PLACE, aliased by Copy) — it
                    // pays the same per-token root-matrix bound as a
                    // view token, charged BEFORE the allocations.
                    | Some(MirType::Place(_))
            )
        })
        .map(|(i, _)| i)
        .collect();
    let sw = words_of(n);
    let rw = words_of(root_bits);
    let record_count = f
        .slots
        .iter()
        .filter(|s| matches!(m.types.get(s.ty as usize), Some(MirType::Record(_))))
        .count();
    let place_count = f
        .slots
        .iter()
        .filter(|s| matches!(m.types.get(s.ty as usize), Some(MirType::Place(_))))
        .count();
    let mut field_roots = vec![false; n];
    let mut variant_roots = vec![false; n];
    for instr in f.blocks.iter().flat_map(|block| &block.instrs) {
        match instr {
            MirInstr::FieldMove { root, .. } => field_roots[*root as usize] = true,
            MirInstr::VariantProject { root, .. } => variant_roots[*root as usize] = true,
            _ => {}
        }
    }
    let variant_root_count = variant_roots.iter().filter(|&&root| root).count();
    let field_slots: Vec<_> = field_roots
        .iter()
        .enumerate()
        .filter_map(|(index, root)| root.then_some(index))
        .collect();
    let mut is_token = vec![false; n];
    for &slot in &token_slots {
        is_token[slot] = true;
    }
    // Six copies cover the block in/out states, worklist temporaries and
    // allocation growth. Two slot maps are shared by every state.
    let field_bytes = std::mem::size_of::<Option<BTreeSet<Vec<u16>>>>() + 64;
    let bitset_bytes = sw * 8 * 4;
    let block_bytes = |state_bytes: usize| {
        blocks.saturating_mul(state_bytes.saturating_mul(6).saturating_add(64))
    };
    let legacy_bound = block_bytes(
        bitset_bytes
            + record_count * field_bytes
            + n * std::mem::size_of::<Option<Bitsets>>()
            + token_slots.len() * rw * 8,
    );
    let indices = usize::from(!token_slots.is_empty()) + usize::from(!field_slots.is_empty());
    let shared_bytes =
        indices * (n * std::mem::size_of::<usize>() + 2 * std::mem::size_of::<usize>());
    let compact_state = |many: usize| {
        bitset_bytes
            + field_slots.len() * field_bytes
            + variant_root_count * std::mem::size_of::<Option<Bitsets>>()
            + token_slots.len() * std::mem::size_of::<Option<TokenRoots>>()
            + many * rw * 8
    };
    let limit = m.verify_analysis_budget();
    let mut state_bytes = compact_state(token_slots.len());
    let pessimistic = block_bytes(state_bytes).saturating_add(shared_bytes);
    let mut prepass_bytes = 0;
    let compact = if pessimistic > limit && !token_slots.is_empty() {
        // The provenance prepass finishes before state allocation. Account
        // for its source table and its longest possible alias traversal.
        prepass_bytes =
            n * (std::mem::size_of::<RootSource>() + 2 * std::mem::size_of::<usize>());
        state_bytes = compact_state(count_multi_root_tokens(f, &is_token));
        block_bytes(state_bytes).saturating_add(shared_bytes).max(prepass_bytes)
    } else {
        pessimistic
    };
    // Functions with no retained `Place` slots follow sparse `OwnState`
    // (`variant_moved: BTreeMap`, single-root `TokenRoots`) bounds; checked
    // packages (`av.aggregates/1`, AGE packages) also use sparse bounds with
    // places, while raw non-package `Place`-bearing functions retain the
    // conservative `legacy_bound` guard.
    let use_package_bound = m.capabilities.iter().any(|cap| {
        cap == crate::contract::SHARED_COLLECTION_ARGS_CAPABILITY
            || cap == crate::contract::AGE_ELEM_VIEW_CAPABILITY
            || cap == "av.aggregates/1"
    });
    let bound = if place_count == 0 || (use_package_bound && legacy_bound > limit) {
        compact
    } else {
        compact.max(legacy_bound)
    };
    let regional = match schedule {
        Schedule::Whole => false,
        Schedule::Static => bound > limit && use_package_bound && compact_side_tables,
        #[cfg(test)]
        Schedule::Differential => true,
    };
    if !regional {
        *analysis_bytes = (*analysis_bytes).max(bound as u64);
    }
    if !regional && bound > limit {
        return Err(MirVerifyError::Resource {
            kind: crate::contract::ResourceKind::VerifyMemory,
            message: format!(
                "ownership analysis for `{}` needs ~{} bytes, above the frozen {} budget",
                f.name, bound, limit
            ),
        });
    }

    let err = |code: &str, msg: String, flat: u32| MirVerifyError::Invalid {
        code: code.to_string(),
        message: msg,
        span: span_of(flat),
    };

    // CFG (same construction as check_init).
    let bases: Vec<u32> = {
        let mut v = Vec::with_capacity(blocks + 1);
        let mut acc = 0u32;
        v.push(0);
        for b in &f.blocks {
            acc += b.instrs.len() as u32;
            v.push(acc);
        }
        v
    };
    let succs: Vec<Vec<u32>> = f.blocks.iter().map(|b| b.term.successors()).collect();
    let mut preds: Vec<Vec<u32>> = vec![Vec::new(); blocks];
    let mut reachable = vec![false; blocks];
    let mut stack = vec![f.entry];
    reachable[f.entry as usize] = true;
    while let Some(b) = stack.pop() {
        for s in &succs[b as usize] {
            if !reachable[*s as usize] {
                reachable[*s as usize] = true;
                stack.push(*s);
            }
        }
    }
    for b in 0..blocks {
        if !reachable[b] {
            continue;
        }
        for s in &succs[b] {
            if !preds[*s as usize].contains(&(b as u32)) {
                preds[*s as usize].push(b as u32);
            }
        }
    }

    // Slot facts.
    let is_owned: Vec<bool> = f.slots.iter().map(|s| type_is_owned(m, s.ty)).collect();
    let is_rootable: Vec<bool> = f.slots.iter().map(|s| type_is_rootable(m, s.ty)).collect();
    let is_mutref: Vec<bool> = f
        .slots
        .iter()
        .map(|s| matches!(m.types.get(s.ty as usize), Some(MirType::MutRef)))
        .collect();
    // F822-R6: a Place slot carries RETAINED provenance (roots) that
    // propagates through joins independently of the exclusive/live-borrow
    // state, and never becomes an active borrow itself.
    let is_place: Vec<bool> = f
        .slots
        .iter()
        .map(|s| matches!(m.types.get(s.ty as usize), Some(MirType::Place(_))))
        .collect();
    // R1-F08: BORROWED view params (StrView / RecordView kinds) root
    // EXTERNALLY — a field view rooted at such a param is legal to
    // return (the caller owns the root); any other local root is not.
    let external_borrow: Vec<bool> = f
        .slots
        .iter()
        .map(|s| {
            s.kind == SlotKind::Param
                && matches!(
                    m.types.get(s.ty as usize),
                    Some(MirType::StrView) | Some(MirType::RecordView(_)) | Some(MirType::Place(_))
                )
        })
        .collect();

    let (token_roots, moved_fields) = if compact_side_tables {
        (
            SlotFacts::new(n, token_slots),
            SlotFacts::new(n, field_slots),
        )
    } else {
        // Dense comparison for the regression test.
        (SlotFacts::new(n, 0..n), SlotFacts::new(n, 0..n))
    };

    let entry_state = || -> OwnState {
        let mut st = OwnState {
            init: Bitsets::new(n),
            moved: Bitsets::new(n),
            dropped: Bitsets::new(n),
            tokens_live: Bitsets::new(n),
            token_roots: token_roots.empty_like(),
            moved_fields: moved_fields.empty_like(),
            guards: std::collections::BTreeSet::new(),
            variant_moved: std::collections::BTreeMap::new(),
        };
        for (si, s) in f.slots.iter().enumerate() {
            // PLAN-863: Unit return operands have zero width; placement is already verified.
            if matches!(m.types.get(s.ty as usize), Some(MirType::Unit)) {
                st.init.set(si);
            }
            if s.kind == SlotKind::Param {
                st.init.set(si);
                if is_token[si] && !matches!(m.types.get(s.ty as usize), Some(MirType::Place(_))) {
                    // A view param flows in LIVE, rooted EXTERNALLY.
                    st.tokens_live.set(si);
                    st.token_roots[si] = Some(TokenRoots::One(n));
                }
                if matches!(m.types.get(s.ty as usize), Some(MirType::Place(_))) {
                    // A PLACE param references the CALLER's frame — the
                    // root is external (returning it is legal while the
                    // caller lives), and a place is a retained reference,
                    // NOT an exclusive borrow (structural changes retire
                    // places via epoch, not via a live-borrow conflict).
                    st.token_roots[si] = Some(TokenRoots::One(n));
                }
            }
        }
        st
    };

    // RPO seed.
    let mut rpo: Vec<u32> = Vec::with_capacity(blocks);
    {
        let mut seen = vec![false; blocks];
        let mut st = vec![(f.entry, 0usize)];
        seen[f.entry as usize] = true;
        while let Some((b, ci)) = st.pop() {
            let ss = &succs[b as usize];
            if ci < ss.len() {
                st.push((b, ci + 1));
                let s = ss[ci];
                if !seen[s as usize] {
                    seen[s as usize] = true;
                    st.push((s, 0));
                }
            } else {
                rpo.push(b);
            }
        }
        rpo.reverse();
    }
    // Acyclic successors only consume converged predecessor states. Inside
    // each SCC all original back edges, exceptional edges and checks remain.
    let mut regions = if regional {
        let plan = Regions::new(&rpo, &preds, &succs);
        let edges = succs.iter().map(Vec::len).sum();
        let bytes = plan.bound(state_bytes, shared_bytes, n, edges).max(prepass_bytes);
        *analysis_bytes = (*analysis_bytes).max(bytes as u64);
        if bytes > limit {
            return Err(MirVerifyError::Resource {
                kind: crate::contract::ResourceKind::VerifyMemory,
                message: format!(
                    "live ownership regions for `{}` need ~{} bytes, above the frozen {} budget",
                    f.name, bytes, limit
                ),
            });
        }
        Some(plan)
    } else {
        None
    };
    // Entry starts exact. Other blocks start optimistic (all-ones init,
    // empty MAY sets). Cache the two prototypes only in the regional tier.
    let make_initial = |b: u32| {
        if b == f.entry {
            entry_state()
        } else {
            let mut st = entry_state().clone_empty_like();
            st.init.words.fill(u64::MAX);
            st
        }
    };
    let prototypes = regional.then(|| (entry_state(), make_initial(u32::MAX)));
    let initial = |b: u32| match &prototypes {
        Some((entry, _)) if b == f.entry => entry.clone(),
        Some((_, top)) => top.clone(),
        None => make_initial(b),
    };
    let mut in_state = if regional {
        States::Live(vec![None; blocks])
    } else {
        States::Full((0..blocks).map(|b| initial(b as u32)).collect())
    };
    let mut out_state = in_state.clone();
    let mut queue: VecDeque<u32> = VecDeque::new();
    let mut queued = vec![false; blocks];
    let mut visits: u64 = 0;

    loop {
        if queue.is_empty() {
            if visits != 0 {
                let Some(plan) = &mut regions else { break };
                if !plan.advance(&mut in_state, &mut out_state) {
                    break;
                }
            }
            let seed = regions.as_ref().map_or(rpo.as_slice(), Regions::current);
            for &b in seed {
                if regional {
                    let value = initial(b);
                    in_state.seed(b as usize, value.clone());
                    out_state.seed(b as usize, value);
                }
                queued[b as usize] = true;
                queue.push_back(b);
            }
        }
        let Some(b) = queue.pop_front() else { break };
        queued[b as usize] = false;
        visits += 1;
        *steps += 1 + sw as u64;
        if *steps > step_limit {
            return Err(MirVerifyError::Resource {
                kind: crate::contract::ResourceKind::VerifySteps,
                message: "ownership analysis exceeded the shared work-step budget".to_string(),
            });
        }

        // in = must-∩ init, may-∪ the rest, over reachable preds.
        // NOTE: the ENTRY block pins its must-init lattice to the param
        // seed (a first-iteration uninitialized read is still rejected),
        // but its MAY sets (moved/dropped/live tokens) MERGE back edges —
        // a loop re-entry may carry killed slots into later iterations
        // (Design44 I-05: any-path moved blocks subsequent reads).
        let mut new_in = initial(b);
        let mut first_pred = true;
        for p in preds[b as usize].iter().filter(|p| reachable[**p as usize]) {
            let predecessor = &f.blocks[*p as usize];
            let mut exceptional;
            let po = match predecessor.term {
                Terminator::Invoke {
                    unwind, message, ..
                } if unwind == b => {
                    exceptional = out_state[*p as usize].clone();
                    // A guest call consumes its arguments on dispatch. The
                    // exceptional edge also discards the result (which was
                    // never produced), and defines the owned message.
                    let result = predecessor
                        .invoke_result_slot()
                        .expect("invoke shape checked") as usize;
                    exceptional.init.clear(result);
                    exceptional.tokens_live.clear(result);
                    if let Some(roots) = exceptional.token_roots.get_mut(result) {
                        *roots = None;
                    }
                    exceptional.define_slot(message as usize);
                    &exceptional
                }
                _ => &out_state[*p as usize],
            };
            if b != f.entry {
                new_in.init.intersect_with(&po.init);
            }
            new_in.moved.union_with(&po.moved);
            new_in.dropped.union_with(&po.dropped);
            new_in.tokens_live.union_with(&po.tokens_live);
            // PLAN-822: guard facts are MUST facts — seed from the first
            // reachable predecessor, intersect the rest.
            if first_pred {
                new_in.guards = po.guards.clone();
                first_pred = false;
            } else {
                let pg = po.guards.clone();
                new_in.guards.retain(|g| pg.contains(g));
            }
            for (root, arms) in po.variant_moved.iter() {
                new_in
                    .variant_moved
                    .entry(*root)
                    .or_default()
                    .extend(arms.iter().copied());
            }
            for (roots, prior) in new_in
                .token_roots
                .values
                .iter_mut()
                .zip(&po.token_roots.values)
            {
                // Provenance is a may-fact even for retained, non-live places.
                match (roots.as_mut(), prior.as_ref()) {
                    (Some(r), Some(pr)) => r.union_with(pr, root_bits),
                    (None, Some(pr)) => *roots = Some(pr.clone()),
                    _ => {}
                }
            }
            for (fields, prior) in new_in
                .moved_fields
                .values
                .iter_mut()
                .zip(&po.moved_fields.values)
            {
                match (fields.as_mut(), prior.as_ref()) {
                    (Some(a), Some(b)) => a.extend(b.iter().cloned()),
                    (None, Some(b)) => *fields = Some(b.clone()),
                    _ => {}
                }
            }
        }

        // Walk the block.
        let mut st = new_in.clone();
        let mut fail: Option<MirVerifyError> = None;
        'blk: for (ii, instr) in f.blocks[b as usize].instrs.iter().enumerate() {
            let flat = bases[b as usize] + ii as u32;
            macro_rules! check_read {
                ($slot:expr, $what:expr) => {{
                    let s = *$slot as usize;
                    if !st.init.get(s) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!(
                                "read of uninitialized slot `{}` ({})",
                                slot_name(f, s),
                                $what
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.moved.get(s) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("read of moved slot `{}` ({})", slot_name(f, s), $what),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.dropped.get(s) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("read of dropped slot `{}` ({})", slot_name(f, s), $what),
                            flat,
                        ));
                        break 'blk;
                    }
                    // R3-F08: a WHOLE read of a partially-consumed root is
                    // a use-after-move (partial moves of source values stay
                    // rejected; FIELD_MOVE/FIELD_GET reach fields through
                    // their own path-aware checks below).
                    if st
                        .moved_fields
                        .get(s)
                        .and_then(Option::as_ref)
                        .is_some_and(|m| !m.is_empty())
                    {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!(
                                "read of partially-moved slot `{}` ({})",
                                slot_name(f, s),
                                $what
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                }};
            }
            macro_rules! check_def_conflict {
                ($slot:expr, $what:expr) => {{
                    // A def RE-INITIALIZES a moved/dropped slot (782: 完整
                    // 根重赋 is legal after a move) — only a live borrow on
                    // the destination root conflicts.
                    let s = *$slot as usize;
                    if root_has_live_token(&st, s) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "definition of root `{}` ({}) conflicts an active borrow",
                                slot_name(f, s),
                                $what
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                }};
            }
            match instr {
                // PLAN-968: scheduler operand reads (handles/futures are
                // plain i32 reads; value-producing ops define their dst).
                MirInstr::SchedSpawn { args, dst, .. } => {
                    for a in args {
                        check_read!(a, "scheduler argument");
                    }
                    check_def_conflict!(dst, "scheduler handle");
                    st.define_slot(*dst as usize);
                    continue;
                }
                MirInstr::SchedFuture { closure, dst } => {
                    check_read!(closure, "future closure");
                    check_def_conflict!(dst, "future");
                    st.define_slot(*dst as usize);
                    continue;
                }
                MirInstr::SchedDetach { future } => {
                    check_read!(future, "detached future");
                    continue;
                }
                MirInstr::SchedGo { args, .. } => {
                    for a in args {
                        check_read!(a, "scheduler argument");
                    }
                    continue;
                }
                MirInstr::SchedSend { handle, msg } => {
                    check_read!(handle, "task handle");
                    check_read!(msg, "message");
                    continue;
                }
                MirInstr::SchedAsk { handle, msg, dst } => {
                    check_read!(handle, "task handle");
                    check_read!(msg, "message");
                    check_def_conflict!(dst, "reply future");
                    st.define_slot(*dst as usize);
                    continue;
                }
                MirInstr::SchedReply { value } => {
                    check_read!(value, "reply value");
                    continue;
                }
                MirInstr::SchedStop { handle } | MirInstr::SchedSleep { ms: handle } => {
                    check_read!(handle, "scheduler operand");
                    continue;
                }
                MirInstr::SchedAwait { future, dst } => {
                    check_read!(future, "reply future");
                    check_def_conflict!(dst, "await result");
                    st.define_slot(*dst as usize);
                    continue;
                }
                MirInstr::SchedRecv { dst }
                | MirInstr::SchedPort { dst }
                | MirInstr::SchedStopping { dst } => {
                    check_def_conflict!(dst, "scheduler receive");
                    st.define_slot(*dst as usize);
                    continue;
                }
                // PLAN-939 S06: a callback lane's args entry is a
                // PLACEHOLDER (the named target rides `callbacks`); it is
                // neither read nor owned.
                MirInstr::ForeignCall {
                    declaration,
                    dst,
                    args,
                    callbacks,
                } => {
                    let mut lanes = callbacks
                        .iter()
                        .map(|(l, _)| *l as usize)
                        .collect::<Vec<_>>();
                    lanes.sort_unstable();
                    let mut li = 0usize;
                    let res_params = declaration
                        .resource()
                        .map(|r| r.params.as_slice())
                        .unwrap_or(&[]);
                    for (i, arg) in args.iter().enumerate() {
                        if li < lanes.len() && lanes[li] == i {
                            li += 1;
                            continue;
                        }
                        check_read!(arg, "foreign argument");
                        if matches!(
                            res_params.get(i),
                            Some(ace_foreign_contract::resource::ResKind::TypedHandle {
                                consume: true,
                                ..
                            })
                        ) {
                            st.moved.set(*arg as usize);
                        }
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::HostCall { arg, .. } => {
                    check_read!(arg, "console input");
                }
                MirInstr::PlatformCall { dst, args, .. } => {
                    for arg in args {
                        check_read!(arg, "platform input");
                    }
                    st.define_slot(*dst as usize);
                }
                // PLAN-108（T-03b M1）：Http 效应=读实参、定义 dst。
                MirInstr::HttpCall { dst, args, .. } => {
                    for arg in args {
                        check_read!(arg, "http input");
                    }
                    st.define_slot(*dst as usize);
                }
                // PLAN-961: a numeric conversion reads its source and
                // defines its destination (pure value flow, Copy scalars).
                MirInstr::Conv { dst, src } => {
                    check_read!(src, "conversion source");
                    st.define_slot(*dst as usize);
                }
                // PLAN-960: global cells hold scalars only in this cut; the
                // read defines `dst`, the write reads `src` and defines `dst`.
                MirInstr::GlobalGet { dst, .. } | MirInstr::GlobalTake { dst, .. } => {
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "re-initialization");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::GlobalSet { dst, src, .. } => {
                    check_read!(src, "global write");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "re-initialization");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::Const { dst, .. }
                | MirInstr::Bin { dst, .. }
                | MirInstr::Un { dst, .. } => {
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "re-initialization");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::Copy { dst, src } => {
                    check_read!(src, "copy source");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "copy destination");
                    }
                    if is_token[*dst as usize] && is_token[*src as usize] {
                        if is_place[*dst as usize] {
                            // F822-R6-02: a Place alias is RETAINED
                            // provenance, not an active borrow — the copy
                            // shares the roots without blocking the root
                            // (structural change retires it via epoch).
                            st.token_roots[*dst as usize] = st.token_roots[*src as usize].clone();
                        } else {
                            // View alias: the copy shares the borrow.
                            st.token_roots[*dst as usize] = st.token_roots[*src as usize].clone();
                            st.tokens_live.set(*dst as usize);
                        }
                    } else if is_token[*dst as usize] {
                        if let Some(roots) = st.token_roots.get_mut(*dst as usize) {
                            *roots = None;
                        }
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::Call { dst, args, callee } => {
                    // R1-F08: the kill is SIG-DRIVEN — an owned arg dies
                    // only where the callee's signature declares an OWNED
                    // param (move-in); a borrowed (RecordView/StrView)
                    // param keeps the caller's ownership (782 ABI-D).
                    let callee_sig: Option<&MirType> = match callee {
                        CalleeRef::Func(fi) => m
                            .funcs
                            .get(*fi as usize)
                            .and_then(|cf| m.types.get(cf.sig as usize)),
                        CalleeRef::Import(ii) => m
                            .imports
                            .get(*ii as usize)
                            .and_then(|imp| m.types.get(imp.sig as usize)),
                    };
                    for (ai, a) in args.iter().enumerate() {
                        check_read!(a, "call argument");
                        // PLAN-964: on the collections/closures surface a
                        // List/Variant param receives a SHARED handle (Rc
                        // alias — mutations in the callee are visible in
                        // the caller), so the arg does not move in.
                        let shared_param = m.shares_collection_arguments();
                        let param_borrows = callee_sig
                            .and_then(|t| match t {
                                MirType::Fn(sig) => sig.params.get(ai).copied(),
                                _ => None,
                            })
                            .map(|pt| {
                                !type_is_owned(m, pt)
                                    || (shared_param
                                        && matches!(
                                            m.types.get(pt as usize),
                                            Some(
                                                MirType::List(_)
                                                    | MirType::Array(_)
                                                    | MirType::Variant(_)
                                            )
                                        ))
                            })
                            .unwrap_or(false);
                        if is_owned[*a as usize] && !param_borrows {
                            // Move-in: the callee owns the value; the caller
                            // slot dies HERE (contract-decision §4 CALL).
                            if root_has_live_token(&st, *a as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "move-in argument `{}` conflicts an active borrow",
                                        slot_name(f, *a as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*a as usize);
                        }
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "call result");
                    }
                    // F821-R1-02a: a view-typed result carries the REAL
                    // provenance — the union of the VIEW arguments' roots
                    // (a callee may return a view of any borrowed param;
                    // those params are exactly the view args) plus the
                    // EXTERNAL sentinel (a static const view is always a
                    // legal return). Roots at move-in params are rejected
                    // callee-side, so they never appear here.
                    if is_token[*dst as usize] {
                        let mut roots = TokenRoots::One(n); // static/external possibility
                        for a in args {
                            if is_token[*a as usize] {
                                if let Some(ar) = st.token_roots[*a as usize].as_ref() {
                                    roots.union_with(ar, root_bits);
                                }
                            }
                        }
                        st.token_roots[*dst as usize] = Some(roots);
                        // F822-R6-02: a Place RESULT is retained provenance
                        // (an externally-rooted token passed through), not
                        // an active borrow.
                        if !is_place[*dst as usize] {
                            st.tokens_live.set(*dst as usize);
                        }
                    }
                    st.define_slot(*dst as usize);
                    // PLAN-822 (§5.5): a possibly-writing call invalidates
                    // ALL variant guard facts — conservative (any callee
                    // may re-pack/switch roots reachable through params).
                    st.guards.clear();
                }
                MirInstr::Trace { .. } => {}
                MirInstr::FieldGet { dst, base, path } => {
                    // R3-F08: the BASE check is path-aware — a
                    // partially-consumed root still serves reads of its
                    // REMAINING fields; the already-moved path itself is a
                    // use-after-move.
                    let bs = *base as usize;
                    if !st.init.get(bs) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!(
                                "read of uninitialized slot `{}` (field-get base)",
                                slot_name(f, bs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.moved.get(bs) || st.dropped.get(bs) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!(
                                "read of moved/dropped slot `{}` (field-get base)",
                                slot_name(f, bs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.field_moved(bs, path) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!(
                                "field-get of already-moved path {:?} on `{}`",
                                path,
                                slot_name(f, bs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "field-get destination");
                    }
                    // A Str-field read IS a borrow view rooted at the base
                    // (CD §4 07, 782 "字段读取=视图"): register the token so
                    // root-conservative conflicts see it across merges.
                    if is_token[*dst as usize] {
                        // F821-R1-02b: a live EXCLUSIVE borrow on the root
                        // blocks every access, reads included (782 mut).
                        if root_has_live_exclusive(&st, &is_mutref, *base as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "field read of `{}` conflicts an active exclusive borrow on the root",
                                    slot_name(f, *base as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.token_roots[*dst as usize] = Some(TokenRoots::One(*base as usize));
                        st.tokens_live.set(*dst as usize);
                    }
                    st.define_slot(*dst as usize);
                    let _ = path;
                }
                MirInstr::FieldSet { root, value, .. } => {
                    check_read!(value, "field-set value");
                    if !st.init.get(*root as usize) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!(
                                "field write through uninitialized root `{}`",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.moved.get(*root as usize) {
                        // Discriminate (V-01 vs V-02): the frozen
                        // reservation shape is a write whose VALUE was just
                        // moved OUT of the same root (self-replacement);
                        // any other dead root is a plain use-after-move
                        // (782: 字段写永不复活已移出的根). Scan back to the
                        // LAST definition of `value` in this block.
                        let last_def_is_self_move = {
                            let instrs = &f.blocks[b as usize].instrs[..ii];
                            let mut found = false;
                            'scan: for prev in instrs.iter().rev() {
                                let defines_value = match prev {
                                    MirInstr::Const { dst, .. }
                                    | MirInstr::Copy { dst, .. }
                                    | MirInstr::Bin { dst, .. }
                                    | MirInstr::Un { dst, .. }
                                    | MirInstr::Call { dst, .. }
                                    | MirInstr::FieldGet { dst, .. }
                                    | MirInstr::Aggregate { dst, .. }
                                    | MirInstr::Clone { dst, .. }
                                    | MirInstr::Move { dst, .. }
                                    | MirInstr::View { dst, .. }
                                    | MirInstr::MutRef { dst, .. }
                                    | MirInstr::StrLen { dst, .. }
                                    | MirInstr::StrLenBytes { dst, .. }
                                    | MirInstr::StrFind { dst, .. }
                                    | MirInstr::StrTrim { dst, .. }
                                    | MirInstr::StrUpper { dst, .. }
                                    | MirInstr::StrLower { dst, .. }
                                    | MirInstr::StrCharAt { dst, .. }
                                    | MirInstr::StrSlice { dst, .. }
                                    | MirInstr::StrConcat { dst, .. }
                                    | MirInstr::StrToOwned { dst, .. }
                                    | MirInstr::StrFromChar { dst, .. }
                                    | MirInstr::StrCmp { dst, .. }
                                    | MirInstr::CharToCodepoint { dst, .. }
                                    | MirInstr::CharFromCodepoint { dst, .. } => *dst == *value,
                                    _ => false,
                                };
                                if defines_value {
                                    found = matches!(
                                        prev,
                                        MirInstr::Move { dst, src } if dst == value && src == root
                                    );
                                    break 'scan;
                                }
                            }
                            found
                        };
                        fail = Some(err(
                            if last_def_is_self_move {
                                "mir.reservation-conflict"
                            } else {
                                "mir.use-after-move"
                            },
                            format!(
                                "field write through moved root `{}`",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    // 782 ROOT-CONSERVATIVE rule (observed at the source
                    // gate: "a borrow of any resource field holds the whole
                    // root"): a field replace while ANY view of the root is
                    // live is `mir.mut-conflict` — the 770 plain-text
                    // "stale read" semantics do NOT carry into records.
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "field replace of root `{}` conflicts an active borrow (a borrow of any resource field holds the whole root)",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_owned[*value as usize] {
                        // F821-R1-02d: transferring an owned value out of
                        // its slot must not strand an active loan on it.
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "field-set value `{}` conflicts an active borrow on its root",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        // The value's ownership moves into the root.
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::Aggregate { dst, operands, .. } => {
                    for o in operands {
                        check_read!(o, "aggregate operand");
                        if is_owned[*o as usize] {
                            // F821-R1-02d: an operand transfer strands any
                            // active loan rooted at the operand.
                            if root_has_live_token(&st, *o as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "aggregate operand `{}` conflicts an active borrow on its root",
                                        slot_name(f, *o as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*o as usize);
                        }
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "aggregate destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::Clone { dst, src } => {
                    check_read!(src, "clone source");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "clone destination");
                    }
                    st.define_slot(*dst as usize);
                }
                // PLAN-824: the Dyn triple is non-consuming on the source
                // side (PACK clones into the container; IS/TAKE only read)
                // and each op defines its dst like Clone does.
                MirInstr::DynPack { dst, src } => {
                    check_read!(src, "dyn-pack source");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "dyn-pack destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::DynIs { dst, src, .. } => {
                    check_read!(src, "dyn-is source");
                    st.define_slot(*dst as usize);
                }
                MirInstr::DynTake { dst, src, .. } => {
                    check_read!(src, "dyn-take source");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "dyn-take destination");
                    }
                    st.define_slot(*dst as usize);
                }
                // PLAN-964: OBJECT_NEW defines dst and reads keys/vals
                // (values are moved INTO the cell — the read check plus the
                // value slot's own lifetime governs; the cell owns the
                // value). OBJECT_GET reads obj+key and defines dst.
                // OBJECT_SET reads obj+key+value (structural mutation,
                // never a definition). TEXT_DISPLAY reads src, defines dst.
                MirInstr::ObjectNew { dst, keys, vals } => {
                    for k in keys {
                        check_read!(k, "object-new key");
                    }
                    for v in vals {
                        check_read!(v, "object-new value");
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "object-new destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ObjectGet { dst, obj, key, .. } => {
                    check_read!(obj, "object-get base");
                    check_read!(key, "object-get key");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "object-get destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ObjectSet { obj, key, value } => {
                    check_read!(obj, "object-set base");
                    check_read!(key, "object-set key");
                    check_read!(value, "object-set value");
                }
                MirInstr::TextDisplay { dst, src } => {
                    check_read!(src, "text-display source");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "text-display destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::Move { dst, src } => {
                    check_read!(src, "move source");
                    if dst == src {
                        fail = Some(err(
                            "mir.reservation-conflict",
                            "self-move overlaps source and destination".to_string(),
                            flat,
                        ));
                        break 'blk;
                    }
                    // PLAN-110（Q7）：动态列表槽接收 JSON 值域（Dyn）的 move 不是所有权
                    // 转移（值在运行期是列表 RC；非数组由视图迭代具名拒）。
                    let json_into_dynamic_list = {
                        let dst_ty = f.slots[*dst as usize].ty;
                        let src_ty = f.slots[*src as usize].ty;
                        matches!(
                            m.types.get(dst_ty as usize),
                            Some(MirType::List(list))
                                if matches!(m.types.get(list.elem as usize), Some(MirType::Dyn))
                        ) && matches!(m.types.get(src_ty as usize), Some(MirType::Dyn))
                    };
                    if !is_owned[*src as usize] && !json_into_dynamic_list {
                        fail = Some(err(
                            "mir.ownership-required",
                            format!(
                                "MOVE of copyable slot `{}` (only Str / resource records transfer)",
                                slot_name(f, *src as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if root_has_live_token(&st, *src as usize) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "MOVE of `{}` conflicts an active borrow",
                                slot_name(f, *src as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.moved.get(*dst as usize) || !st.init.get(*dst as usize) {
                        // dst is (re)initialized by the transfer; only the
                        // stale-state read matters, handled by check macros.
                    }
                    if is_rootable[*dst as usize] {
                        // MOVE defines dst — a live token rooted at dst
                        // would alias the new value; root-write gate.
                        if root_has_live_token(&st, *dst as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "MOVE destination `{}` conflicts an active borrow",
                                    slot_name(f, *dst as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                    }
                    st.moved.set(*src as usize);
                    st.define_slot(*dst as usize);
                }
                MirInstr::View { dst, src } => {
                    check_read!(src, "view source");
                    if !matches!(
                        m.types.get(f.slots[*src as usize].ty as usize),
                        Some(MirType::Str)
                    ) {
                        fail = Some(err(
                            "mir.type-op",
                            "VIEW sources must be an owned Str slot".to_string(),
                            flat,
                        ));
                        break 'blk;
                    }
                    // F821-R1-02b: a live EXCLUSIVE borrow blocks every
                    // access to the root — a new shared view included.
                    if root_has_live_exclusive(&st, &is_mutref, *src as usize) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "VIEW of `{}` conflicts an active exclusive borrow on the root",
                                slot_name(f, *src as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    st.token_roots[*dst as usize] = Some(TokenRoots::One(*src as usize));
                    st.tokens_live.set(*dst as usize);
                    st.define_slot(*dst as usize);
                }
                MirInstr::MutRef { dst, src } => {
                    check_read!(src, "mut borrow source");
                    // Root-conservative exclusivity (CD §4 0D): no other
                    // live token may hold the root when the exclusive
                    // token is created.
                    if root_has_live_token(&st, *src as usize) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "MUTREF of `{}` conflicts an active borrow on the root",
                                slot_name(f, *src as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    st.token_roots[*dst as usize] = Some(TokenRoots::One(*src as usize));
                    st.tokens_live.set(*dst as usize);
                    st.define_slot(*dst as usize);
                }
                MirInstr::FieldMove { dst, root, path } => {
                    // R3-F08: PER-FIELD consumption — the root must be
                    // live as a BASE (init, not whole-moved/dropped) but
                    // partial consumption is the point of this
                    // instruction: each DISTINCT path extracts exactly
                    // once and the root keeps serving its remaining
                    // fields. A repeated path is a use-after-move.
                    let rs = *root as usize;
                    if !st.init.get(rs) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!(
                                "read of uninitialized slot `{}` (field-move root)",
                                slot_name(f, rs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.moved.get(rs) || st.dropped.get(rs) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!(
                                "read of moved/dropped slot `{}` (field-move root)",
                                slot_name(f, rs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.field_moved(rs, path) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!(
                                "field-move of already-moved path {:?} on `{}`",
                                path,
                                slot_name(f, rs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    // Both sides must be borrow-free.
                    if root_has_live_token(&st, rs) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "field-move root `{}` conflicts an active borrow",
                                slot_name(f, rs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "field-move destination");
                    }
                    st.moved_fields[rs]
                        .get_or_insert_with(Default::default)
                        .insert(path.clone());
                    st.define_slot(*dst as usize);
                }
                MirInstr::Drop { slot } => {
                    // Explicit drop: owned + Init + not already
                    // moved/dropped (mir.drop-uninit); no live borrows on
                    // the root (root-conservative).
                    if !st.init.get(*slot as usize)
                        || st.moved.get(*slot as usize)
                        || st.dropped.get(*slot as usize)
                    {
                        fail = Some(err(
                            "mir.drop-uninit",
                            format!(
                                "DROP of an uninitialised/moved/dropped slot `{}`",
                                slot_name(f, *slot as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if root_has_live_token(&st, *slot as usize) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!(
                                "DROP of `{}` conflicts an active borrow on the root",
                                slot_name(f, *slot as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    st.dropped.set(*slot as usize);
                }
                MirInstr::BorrowEnd { token } => {
                    check_read!(token, "borrow-end token");
                    st.tokens_live.clear(*token as usize);
                }
                MirInstr::StrLen { dst, view } | MirInstr::StrLenBytes { dst, view } => {
                    check_read!(view, "str operand");
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrToOwned { dst, view } => {
                    check_read!(view, "str operand");
                    // F821-R1-02c: the materialized OWNED result is a def
                    // of its destination — the destination conflict gate
                    // applies exactly as for CLONE.
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "to-owned destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrFromChar { dst, ch } => {
                    check_read!(ch, "char operand");
                    // PLAN-975 B1: like STR_TO_OWNED, the materialized
                    // OWNED result is a def of its destination.
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "from-char destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrFind {
                    dst,
                    text,
                    pattern,
                    start,
                } => {
                    check_read!(text, "str-find text");
                    check_read!(pattern, "str-find pattern");
                    check_read!(start, "str-find start");
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrTrim { dst, view }
                | MirInstr::StrUpper { dst, view }
                | MirInstr::StrLower { dst, view } => {
                    check_read!(view, "text conversion view");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "text conversion destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrCharAt { dst, view, index } => {
                    check_read!(view, "str operand");
                    check_read!(index, "char_at index");
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrSlice {
                    dst,
                    view,
                    start,
                    end,
                } => {
                    check_read!(view, "str operand");
                    check_read!(start, "slice start");
                    check_read!(end, "slice end");
                    // A slice of a view shares the SAME root set.
                    st.token_roots[*dst as usize] = st.token_roots[*view as usize].clone();
                    st.tokens_live.set(*dst as usize);
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrConcat { dst, lhs, rhs } => {
                    check_read!(lhs, "concat lhs");
                    check_read!(rhs, "concat rhs");
                    // F821-R1-02c: same destination conflict gate.
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "concat destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::StrCmp { dst, lhs, rhs, .. } => {
                    check_read!(lhs, "cmp lhs");
                    check_read!(rhs, "cmp rhs");
                    st.define_slot(*dst as usize);
                }
                MirInstr::CharToCodepoint { dst, ch } => {
                    check_read!(ch, "char operand");
                    st.define_slot(*dst as usize);
                }
                MirInstr::CharFromCodepoint { dst, code } => {
                    check_read!(code, "codepoint operand");
                    st.define_slot(*dst as usize);
                }
                // PLAN-1355: ARRAY_NEW defines its array; every owned
                // element operand TRANSFERS into it (same rule as a push).
                MirInstr::ArrayNew { dst, elems, .. } => {
                    for e in elems {
                        check_read!(e, "array-new element");
                    }
                    for e in elems {
                        if is_owned[*e as usize] {
                            if root_has_live_token(&st, *e as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "array-new of `{}` conflicts an active borrow on the element",
                                        slot_name(f, *e as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*e as usize);
                        }
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "array-new destination");
                    }
                    st.define_slot(*dst as usize);
                }
                // -- PLAN-822 collections surface (lattice transfers) -----
                MirInstr::ListNew { dst, .. } => {
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "list-new destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListLen { dst, src } | MirInstr::ListCap { dst, src } => {
                    check_read!(src, "list source");
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListGet { dst, base, index } => {
                    check_read!(base, "list base");
                    check_read!(index, "list index");
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListPush { root, value } => {
                    // Structural change: no live borrow may straddle it.
                    check_read!(root, "list-push root");
                    check_read!(value, "list-push value");
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.list.place-borrowed",
                            format!(
                                "list-push of `{}` conflicts an active borrow on the root",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_owned[*value as usize] {
                        // Owned element: the push TRANSFERS the source.
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "list-push of `{}` conflicts an active borrow on the value",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::ListInsert { root, index, value } => {
                    check_read!(root, "list-insert root");
                    check_read!(index, "list-insert index");
                    check_read!(value, "list-insert value");
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.list.place-borrowed",
                            format!(
                                "list-insert into `{}` conflicts an active borrow on the root",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_owned[*value as usize] {
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "list-insert of `{}` conflicts an active borrow on the value",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::ListSet { root, index, value } => {
                    check_read!(root, "list-set root");
                    check_read!(index, "list-set index");
                    check_read!(value, "list-set value");
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.list.place-borrowed",
                            format!(
                                "list-set on `{}` conflicts an active borrow on the root",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_owned[*value as usize] {
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "list-set of `{}` conflicts an active borrow on the value",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::ListRemove { dst, root, index } => {
                    check_read!(root, "list-remove root");
                    check_read!(index, "list-remove index");
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.list.place-borrowed",
                            format!(
                                "list-remove from `{}` conflicts an active borrow on the root",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "list-remove destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListFieldGet {
                    dst, base, index, ..
                } => {
                    check_read!(base, "list base");
                    check_read!(index, "list index");
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "list-field-get destination");
                    }
                    if is_token[*dst as usize] {
                        st.token_roots[*dst as usize] = Some(TokenRoots::One(*base as usize));
                        st.tokens_live.set(*dst as usize);
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListFieldView {
                    dst, base, index, ..
                } => {
                    // PLAN-105 W105: same read shape as LIST_FIELD_GET — the
                    // view borrows the element's text (no list mutation, no
                    // transfer); the view slot is defined fresh.
                    check_read!(base, "list base");
                    check_read!(index, "list index");
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListFieldSet {
                    root, index, value, ..
                } => {
                    check_read!(root, "list-field-set root");
                    check_read!(index, "list-field-set index");
                    check_read!(value, "list-field-set value");
                    if root_has_live_token(&st, *root as usize) {
                        fail = Some(err(
                            "mir.list.place-borrowed",
                            format!(
                                "list-field-set on `{}` conflicts an active borrow on the root",
                                slot_name(f, *root as usize)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if is_owned[*value as usize] {
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "list-field-set of `{}` conflicts an active borrow on the value",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::VariantPack { dst, payload, .. } => {
                    if let Some(p) = payload {
                        check_read!(p, "variant-pack payload");
                        if is_owned[*p as usize] {
                            if root_has_live_token(&st, *p as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "variant-pack of `{}` conflicts an active borrow",
                                        slot_name(f, *p as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*p as usize);
                        }
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "variant-pack destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::VariantDisc { dst, src } => {
                    check_read!(src, "variant source");
                    st.define_slot(*dst as usize);
                }
                MirInstr::VariantGuard { dst, src, disc } => {
                    check_read!(src, "variant source");
                    st.define_slot(*dst as usize);
                    st.guards.insert((*src as usize, *disc));
                }
                MirInstr::VariantProject { dst, root, disc } => {
                    check_read!(root, "variant root");
                    let rs = *root as usize;
                    if !st.guards.contains(&(rs, *disc)) {
                        fail = Some(err(
                            "mir.variant.guard-missing",
                            format!(
                                "project of `{}` disc {} without a live guard fact",
                                slot_name(f, rs),
                                disc
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    if st.variant_moved.get(&rs).is_some_and(|m| m.contains(disc)) {
                        fail = Some(err(
                            "mir.variant.payload-moved",
                            format!(
                                "project of already-moved payload (disc {}) on `{}`",
                                disc,
                                slot_name(f, rs)
                            ),
                            flat,
                        ));
                        break 'blk;
                    }
                    // An OWNED payload transfers out (arm -> payload-moved);
                    // Copy payloads stay readable.
                    let payload_owned = variant_payload_is_owned(m, f, rs, *disc);
                    if payload_owned {
                        st.variant_moved.entry(rs).or_default().insert(*disc);
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "variant-project destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::ListPlace { dst, base, index } => {
                    check_read!(base, "list-place base");
                    check_read!(index, "list-place index");
                    // F822-R5-02: the minted place references THIS frame's
                    // base slot — a returned local-root place is a borrow
                    // escape (the root dies with the frame). Recorded as
                    // provenance only; a place is not an exclusive borrow.
                    st.token_roots[*dst as usize] = Some(TokenRoots::One(*base as usize));
                    st.define_slot(*dst as usize);
                }
                MirInstr::PlaceGet { dst, src } => {
                    check_read!(src, "place source");
                    st.define_slot(*dst as usize);
                }
                MirInstr::PlaceSet { place, value } => {
                    check_read!(place, "place source");
                    check_read!(value, "place-set value");
                    if is_owned[*value as usize] {
                        if root_has_live_token(&st, *value as usize) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!(
                                    "place-set of `{}` conflicts an active borrow on the value",
                                    slot_name(f, *value as usize)
                                ),
                                flat,
                            ));
                            break 'blk;
                        }
                        st.moved.set(*value as usize);
                    }
                }
                MirInstr::VariantSwitch { root, payload, .. } => {
                    if let Some(p) = payload {
                        check_read!(p, "variant-switch payload");
                        if is_owned[*p as usize] {
                            if root_has_live_token(&st, *p as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "variant-switch of `{}` conflicts an active borrow",
                                        slot_name(f, *p as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*p as usize);
                        }
                    }
                    if is_rootable[*root as usize] {
                        check_def_conflict!(root, "variant-switch root");
                    }
                    // The re-assignment kills the old value's facts: the
                    // previous live arm's cleanup is runtime work; all guard
                    // facts on the root die here (§5.5).
                    st.define_slot(*root as usize);
                }
                // -- PLAN-823 closure surface (av.closures/1) -----------------
                MirInstr::CreateClosure { dst, captures, .. } => {
                    for c in captures {
                        if c.kind == crate::mir::CaptureKind::MoveFromEnv {
                            // R1-F01: src is a PARENT ENV FIELD index, not a
                            // slot — the env-field transfer has its own
                            // conservative gate in the verify pre-scan.
                            continue;
                        }
                        check_read!(&c.src, "capture source");
                        if c.kind == crate::mir::CaptureKind::Move && is_owned[c.src as usize] {
                            // Whole-root MOVE capture: the env owns the
                            // value from commit on — the creator slot dies
                            // here (mirrors MOVE's transfer gate).
                            if root_has_live_token(&st, c.src as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "move capture of `{}` conflicts an active borrow",
                                        slot_name(f, c.src as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(c.src as usize);
                        }
                        // A CLONE capture never kills its source (the
                        // creator keeps its value).
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "closure destination");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::CallClosure {
                    dst, closure, args, ..
                } => {
                    check_read!(closure, "closure operand");
                    // Sig-driven move-in, mirroring CALL: the kill is
                    // driven by the closure signature's OWNED params (the
                    // typing pass already checked the slot's `Closure`
                    // type against the bound callee's signature).
                    let callee_sig = m.types.get(f.slots[*closure as usize].ty as usize).cloned();
                    for (ai, a) in args.iter().enumerate() {
                        check_read!(a, "closure-call argument");
                        let param_borrows = callee_sig
                            .as_ref()
                            .and_then(|t| match t {
                                MirType::Closure(sig) => sig.params.get(ai).copied(),
                                _ => None,
                            })
                            .map(|pt| !type_is_owned(m, pt))
                            .unwrap_or(false);
                        if is_owned[*a as usize] && !param_borrows {
                            if root_has_live_token(&st, *a as usize) {
                                fail = Some(err(
                                    "mir.mut-conflict",
                                    format!(
                                        "closure move-in argument `{}` conflicts an active borrow",
                                        slot_name(f, *a as usize)
                                    ),
                                    flat,
                                ));
                                break 'blk;
                            }
                            st.moved.set(*a as usize);
                        }
                    }
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "closure-call result");
                    }
                    st.define_slot(*dst as usize);
                }
                MirInstr::EnvGet { dst, .. } => {
                    // The env is not a slot: the field share materializes
                    // into `dst` (a fresh root for the shared handle).
                    if is_rootable[*dst as usize] {
                        check_def_conflict!(dst, "env-get destination");
                    }
                    st.define_slot(*dst as usize);
                }
            }
        }
        if fail.is_none() {
            // Terminator.
            let flat = bases[b as usize + 1];
            match &f.blocks[b as usize].term {
                Terminator::Jump { .. } => {}
                Terminator::Branch { cond, .. } => {
                    if !st.init.get(*cond as usize) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!(
                                "branch on uninitialized slot `{}`",
                                slot_name(f, *cond as usize)
                            ),
                            flat,
                        ));
                    } else if st.moved.get(*cond as usize) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("branch on moved slot `{}`", slot_name(f, *cond as usize)),
                            flat,
                        ));
                    }
                }
                Terminator::Return { value } => {
                    let vs = *value as usize;
                    if !st.init.get(vs) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!("return of uninitialized slot `{}`", slot_name(f, vs)),
                            flat,
                        ));
                    } else if st.moved.get(vs) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("return of moved slot `{}`", slot_name(f, vs)),
                            flat,
                        ));
                    } else if st.dropped.get(vs) {
                        // F821-R1-01: DROPPED is a terminal state — a
                        // consumed owner never rides a return as a typed
                        // zero (same family as check_read's dropped gate).
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("return of dropped slot `{}`", slot_name(f, vs)),
                            flat,
                        ));
                    } else if is_token[vs] {
                        // Borrow-escape gate (782): a returned view must be
                        // rooted EXTERNALLY (a caller view param / a
                        // callee-returned provenance) or at nothing (a
                        // static const view); roots inside this frame die
                        // with it.
                        // F821-R1-01: the root provenance gates the escape
                        // REGARDLESS of token liveness — ending the borrow
                        // does not legitimize it (the view still references
                        // this frame's slot).
                        let offending = st.token_roots[vs].as_ref().and_then(|roots| {
                            (0..n).find(|r| roots.get(*r) && !external_borrow[*r])
                        });
                        if let Some(r) = offending {
                            // Checked source copies a view into its return
                            // slot at the source expression span.
                            let at = f.blocks[b as usize]
                                .instrs
                                .iter()
                                .rposition(|instr| matches!(instr, MirInstr::Copy { dst, .. } if dst == value))
                                .map(|index| bases[b as usize] + index as u32)
                                .unwrap_or(flat);
                            fail = Some(err(
                                "mir.borrow-escape",
                                format!(
                                    "returned view `{}` is rooted at this frame's slot `{}` (dies at return)",
                                    slot_name(f, vs),
                                    slot_name(f, r)
                                ),
                                at,
                            ));
                        }
                    }
                }
                Terminator::Invoke { message, .. } => {
                    let ms = *message as usize;
                    if root_has_live_token(&st, ms) {
                        fail = Some(err(
                            "mir.mut-conflict",
                            format!("invoke message slot {} is borrowed", slot_name(f, ms)),
                            flat,
                        ));
                    }
                }
                Terminator::LangFail { message, .. } | Terminator::Raise { message, .. } => {
                    let vs = *message as usize;
                    if !st.init.get(vs) {
                        fail = Some(err(
                            "mir.uninitialized-read",
                            format!("lang fail on uninitialized slot `{}`", slot_name(f, vs)),
                            flat,
                        ));
                    } else if st.moved.get(vs) || st.dropped.get(vs) {
                        fail = Some(err(
                            "mir.use-after-move",
                            format!("lang fail on consumed slot `{}`", slot_name(f, vs)),
                            flat,
                        ));
                    } else if let Terminator::Raise { destination, .. } = f.blocks[b as usize].term
                    {
                        let ds = destination as usize;
                        if root_has_live_token(&st, ds) {
                            fail = Some(err(
                                "mir.mut-conflict",
                                format!("raise destination {} is borrowed", slot_name(f, ds)),
                                flat,
                            ));
                        } else {
                            st.define_slot(ds);
                        }
                    }
                }
            }
        }
        if let Some(e) = fail {
            return Err(e);
        }

        let new_out = st;
        if !new_in.eq_of(&in_state[b as usize])
            || !new_out.out_eq(&in_state[b as usize], &out_state[b as usize])
        {
            in_state[b as usize] = new_in;
            out_state[b as usize] = new_out;
            for s in &succs[b as usize] {
                if regions.as_ref().is_some_and(|plan| !plan.internal(*s)) {
                    continue;
                }
                if !queued[*s as usize] {
                    queued[*s as usize] = true;
                    queue.push_back(*s);
                }
            }
        } else {
            out_state[b as usize] = new_out;
        }
        // 防御 visit 上界（随槽位缩放，推导见 [`defensive_visit_bound`]）。
        if visits > defensive_visit_bound(blocks, n) {
            return Err(MirVerifyError::Resource {
                kind: crate::contract::ResourceKind::VerifySteps,
                message: "ownership worklist exceeded its defensive visit bound".to_string(),
            });
        }
    }
    let _ = MAX_TABLE_ENTRIES; // budget families live in mir_verify's run()
    Ok(())
}

impl OwnState {
    /// in-state equality (drives the worklist).
    fn eq_of(&self, o: &OwnState) -> bool {
        self.init.eq(&o.init)
            && self.moved.eq(&o.moved)
            && self.dropped.eq(&o.dropped)
            && self.tokens_live.eq(&o.tokens_live)
            // Retained places participate in the comparison even though
            // they are never live borrow tokens.
            && self.token_roots.values == o.token_roots.values
            && self.moved_fields.values == o.moved_fields.values
    }
    /// out vs the stored (in, out) pair — a may-set growth with an equal
    /// in-state still needs the stored out refreshed for later merges.
    fn out_eq(&self, pin: &OwnState, prev_out: &OwnState) -> bool {
        let _ = pin;
        self.eq_of(prev_out)
    }
}

fn root_has_live_token(st: &OwnState, root: usize) -> bool {
    st.tokens_live
        .set_indices()
        .any(|token| st.token_roots[token].as_ref().is_some_and(|r| r.get(root)))
}

/// F821-R1-02b: a live EXCLUSIVE (MutRef) borrow on the root — blocks
/// every access to it, shared reads included (782 mut semantics).
fn root_has_live_exclusive(st: &OwnState, is_mutref: &[bool], root: usize) -> bool {
    st.tokens_live.set_indices().any(|token| {
        is_mutref.get(token).copied().unwrap_or(false)
            && st.token_roots[token].as_ref().is_some_and(|r| r.get(root))
    })
}

#[cfg(test)]
#[test]
fn live_tokens_iterate_across_sparse_words() {
    let mut live = Bitsets::new(141);
    for index in [0, 2, 11, 63, 129, 140] {
        live.set(index);
    }
    live.clear(0);
    live.clear(11);

    assert_eq!(live.set_indices().collect::<Vec<_>>(), [2, 63, 129, 140]);
}

#[cfg(test)]
mod defensive_visit_bound_tests {
    use super::defensive_visit_bound;

    /// PLAN-1154 实测量级锚点：031-paint 的 ColorPicker 隐藏 handler
    ///（261 blocks × 907 slots）在放开旧界后实测 5984 visit 单调收敛
    ///（两次运行逐字节一致）——旧 blocks×16+1024＝5200 必拒；新界必须容下。
    #[test]
    fn covers_the_measured_color_picker_convergence() {
        assert!(defensive_visit_bound(261, 907) >= 5984);
        // 旧界作为对照必须被拒（防止回退）。
        assert!(261u64 * 16 + 1024 < 5984);
    }

    /// 小函数仍保持紧防御（实现 bug 快速暴露）。
    #[test]
    fn stays_tight_for_small_functions() {
        assert_eq!(defensive_visit_bound(10, 8), 10 * (16 * 8 + 16) + 1024);
        assert!(defensive_visit_bound(10, 8) < 4096);
    }

    /// 两个维度都单调增长且饱和不溢出。
    #[test]
    fn grows_with_blocks_and_slots_without_overflow() {
        let a = defensive_visit_bound(100, 10);
        let b = defensive_visit_bound(100, 20);
        let c = defensive_visit_bound(200, 10);
        assert!(b > a && c > a);
        assert_eq!(defensive_visit_bound(usize::MAX, usize::MAX), u64::MAX);
    }
}

fn slot_name(f: &crate::mir::MirFunction, s: usize) -> String {
    f.slots
        .get(s)
        .and_then(|x| x.name.clone())
        .unwrap_or_else(|| format!("slot#{}", s))
}

#[cfg(test)]
mod scalar_side_tables_tests {
    use super::*;
    use crate::mir::*;
    fn fixture(width: usize, mask: u32, extra: Option<MirType>) -> MirModule {
        let owner = OwnerScope {
            schema: crate::contract::MIR_COLLECTIONS_SCHEMA.into(),
            module: "scalar889".into(),
        };
        let mut m = MirModule::new_collections(owner.clone());
        m.types = vec![
            MirType::I32,
            MirType::Bool,
            MirType::Fn(FnSig {
                params: vec![],
                result: 0,
            }),
        ];
        m.consts = vec![MirConst::I32(42), MirConst::Bool(true)];
        let mut slots: Vec<_> = (0..width.max(4))
            .map(|_| MirSlot {
                ty: 0,
                kind: SlotKind::Temp,
                name: None,
            })
            .collect();
        slots[1].ty = 1;
        if let Some(ty) = extra {
            slots.push(MirSlot {
                ty: 3,
                kind: SlotKind::Param,
                name: None,
            });
            m.types.push(ty);
        }
        let mut init = vec![MirInstr::Const { dst: 1, value: 1 }];
        if mask & 1 == 0 {
            init.push(MirInstr::Const { dst: 0, value: 0 });
        }
        let mut left = vec![MirInstr::Copy { dst: 2, src: 0 }];
        if mask & 2 != 0 {
            left.push(MirInstr::Move { dst: 3, src: 2 });
        }
        if mask & 4 != 0 {
            left.push(MirInstr::Drop { slot: 2 });
        }
        let right = if mask & 8 == 0 {
            vec![MirInstr::Copy { dst: 2, src: 0 }]
        } else {
            vec![]
        };
        let term = if mask & 16 == 0 {
            Terminator::Return { value: 2 }
        } else {
            Terminator::Branch {
                cond: 1,
                then: 1,
                else_: 4,
            }
        };
        m.funcs.push(MirFunction {
            owner,
            name: "d_main".into(),
            sig: 2,
            slots,
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
            blocks: vec![
                MirBlock {
                    instrs: init,
                    term: Terminator::Branch {
                        cond: 1,
                        then: 1,
                        else_: 2,
                    },
                },
                MirBlock {
                    instrs: left,
                    term: Terminator::Jump { target: 3 },
                },
                MirBlock {
                    instrs: right,
                    term: Terminator::Jump { target: 3 },
                },
                MirBlock {
                    instrs: vec![],
                    term,
                },
                MirBlock {
                    instrs: vec![],
                    term: Terminator::Return { value: 0 },
                },
            ],
        });
        m
    }
    #[test]
    fn ownership_regions_match_whole_graph_on_branches_cycles_and_token_roots() {
        for width in [4, 65, 271] {
            for mask in 0..32 {
                for extra in [None, Some(MirType::Str), Some(MirType::StrView)] {
                    let m = fixture(width, mask, extra);
                    for start in [0, crate::contract::MAX_VERIFY_WORK_STEPS] {
                        let run = |schedule| {
                            let mut steps = start;
                            let mut bytes = 0;
                            let r = verify_owned_function_impl(
                                &m, &m.funcs[0], &mut steps, &mut bytes, &|_| None,
                                true, crate::contract::MAX_VERIFY_WORK_STEPS, schedule,
                            );
                            format!("{r:?}")
                        };
                        assert_eq!(
                            run(Schedule::Whole), run(Schedule::Differential),
                            "width={width} mask={mask} steps={start}",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ownership_regions_retain_invoke_outputs_through_both_successors() {
        let mut m = fixture(5, 0, None);
        m.types.push(MirType::Str);
        m.funcs[0].slots[4].ty = 3;
        m.funcs[0].blocks = vec![
            MirBlock {
                instrs: vec![MirInstr::Call {
                    callee: CalleeRef::Func(0), dst: 0, args: vec![],
                }],
                term: Terminator::Invoke { normal: 1, unwind: 2, message: 4 },
            },
            MirBlock { instrs: vec![], term: Terminator::Return { value: 0 } },
            MirBlock {
                instrs: vec![],
                term: Terminator::LangFail { message: 4, source: None },
            },
        ];
        for invalid in [false, true] {
            if invalid {
                // The result has not been defined on the exceptional edge.
                m.funcs[0].blocks[2].term = Terminator::Return { value: 0 };
            }
            for schedule in [Schedule::Whole, Schedule::Differential] {
                let mut steps = 0;
                let mut bytes = 0;
                let result = verify_owned_function_impl(
                    &m, &m.funcs[0], &mut steps, &mut bytes, &|_| None, true,
                    crate::contract::MAX_VERIFY_WORK_STEPS, schedule,
                );
                assert_eq!(result.is_err(), invalid, "{result:?}");
            }
        }
    }

    #[test]
    fn only_local_static_can_retire_snapshots_and_large_live_cycles_still_fail() {
        let mut m = fixture(32768, 0, None);
        m.capabilities.push(crate::contract::AGE_ELEM_VIEW_CAPABILITY.into());
        let mut chain = Vec::new();
        for i in 0..3000u32 {
            chain.push(MirBlock {
                instrs: if i == 0 { vec![MirInstr::Const { dst: 0, value: 0 }] } else { vec![] },
                term: if i == 2999 {
                    Terminator::Return { value: 0 }
                } else {
                    Terminator::Jump { target: i + 1 }
                },
            });
        }
        m.funcs[0].blocks = chain;
        let run = |m: &MirModule, local: bool| {
            let mut steps = 0;
            let mut bytes = 0;
            let result = verify_owned_function_limited(
                m, &m.funcs[0], &mut steps, &mut bytes, &|_| None,
                crate::contract::MAX_VERIFY_WORK_STEPS, local,
            );
            (result, steps, bytes)
        };
        assert!(matches!(run(&m, false).0, Err(MirVerifyError::Resource {
            kind: crate::contract::ResourceKind::VerifyMemory, ..
        })));
        let (result, steps, bytes) = run(&m, true);
        result.expect("a linear chain needs only the adjacent snapshot pairs");
        assert_eq!(steps, 3000 * (1 + 32768 / 64));
        assert!(bytes < m.verify_analysis_budget() as u64);
        m.funcs[0].blocks[2999].term = Terminator::Return { value: 2 };
        assert!(matches!(run(&m, true).0, Err(MirVerifyError::Invalid { .. })));
        m.funcs[0].blocks[2999].term = Terminator::Jump { target: 0 };
        assert!(matches!(run(&m, true).0, Err(MirVerifyError::Resource {
            kind: crate::contract::ResourceKind::VerifyMemory, ..
        })));
    }

    #[test]
    fn scalar_empty_tables_match_dense_results_diagnostics_and_frozen_budgets() {
        let mut success = 0;
        let mut refused = 0;
        for width in [4, 31, 64, 271] {
            for mask in 0..32 {
                for extra in [None, Some(MirType::Str), Some(MirType::StrView)] {
                    let m = fixture(width, mask, extra);
                    for initial_steps in [0, crate::contract::MAX_VERIFY_WORK_STEPS] {
                        let run = |omit| {
                            let mut steps = initial_steps;
                            let mut bytes = 0;
                            let r = verify_owned_function_impl(
                                &m,
                                &m.funcs[0],
                                &mut steps,
                                &mut bytes,
                                &|_| None,
                                omit,
                                crate::contract::MAX_VERIFY_WORK_STEPS,
                                Schedule::Whole,
                            );
                            (format!("{r:?}"), steps, bytes)
                        };
                        let actual = run(true);
                        let dense = run(false);
                        assert_eq!(
                            actual, dense,
                            "width{width}/mask{mask}/steps{initial_steps}"
                        );
                        if actual.0 == "Ok(())" {
                            success += 1
                        } else {
                            refused += 1
                        }
                    }
                }
            }
        }
        assert!(success > 0 && refused > 0);
    }
}
