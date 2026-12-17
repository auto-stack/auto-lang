//! Program snapshot: the transactional install root (PLAN-828 T-01 first
//! case; T-05 unit dispatch).
//!
//! A `ProgramSnapshot` holds one revision's resident function-code set and
//! the LINK-TIME BINDING TABLE over it. Construction ([`link`]) is the
//! checked linking environment: every cross-function call site (`fn:<name>`
//! unit import) resolves to another admitted unit's code slot with a
//! structurally equal signature (checked through a scratch interned type
//! table — the same content equality the merged space used). This is
//! signature-checked binding over ALREADY-VERIFIED units — no whole-closure
//! codec roundtrip and no whole-module re-verification runs here; unchanged
//! functions enter by `Arc` identity from the previous snapshot.
//!
//! T-05: the snapshot no longer materializes a merged execution payload
//! (blocks/slots/spans copies per revision). Execution reads each
//! function's ORIGINAL immutable unit payload through [`UnitView`], with
//! cross-function calls resolved by the link-time binding table. Snapshots
//! stay immutable once linked: a new revision is a new snapshot object,
//! in-flight executions keep the old one alive, and a failed candidate
//! never becomes one.

use crate::contract::MIR_SCHEMA;
use crate::function_code::FunctionCode;
use crate::mir::{
    ArrayTypeRef, CalleeRef, FnSig, ListTypeRef, MirFieldDef, MirModule, MirType, RecordTypeRef,
    VariantArm,
    VariantTypeRef,
};
use std::sync::Arc;

mod heap_transaction;
mod host_input;
mod lazy;
mod saved_cells;
mod store;
pub use host_input::HostInput;
pub use lazy::{
    BindingTarget, LazyCompileHook, LazyCompileOutput, LazyCompileRequest, LazyGlobalDef,
    LazyUnitId,
};
pub use saved_cells::SavedGlobalCells;
pub use store::{StoreLayout, StoreState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InitState {
    Pending,
    Running,
    Ready,
}

/// Reset the unpublished cells if initialization does not reach commit.
pub(crate) struct Initialization<'a>(&'a ProgramSnapshot);

impl Initialization<'_> {
    pub(crate) fn commit(self) {
        self.0.initialization.set(InitState::Ready);
    }
}

impl Drop for Initialization<'_> {
    fn drop(&mut self) {
        if self.0.initialization.get() == InitState::Running {
            self.0.reset_global_cells();
            self.0.initialization.set(InitState::Pending);
        }
    }
}

/// One immutable program revision: resident code set + link-time bindings.
#[derive(Debug)]
pub struct ProgramSnapshot {
    revision: u64,
    entry: String,
    /// The entry's code slot (link-computed). `u32::MAX` on a vacant root —
    /// dispatch's entry guard turns it into a controlled `Infra`.
    entry_slot: u32,
    code: Vec<Arc<FunctionCode>>,
    /// LINK-TIME BINDING TABLE (T-05): per code slot, per import index →
    /// the resolved target code slot. Built ONLY by
    /// [`ProgramSnapshot::link_with_maps`] with signature checks; `None` =
    /// an unresolved import (a non-`fn:` import — a dispatch-time
    /// admission violation, exactly as unresolved imports always were).
    bindings: Vec<Vec<Option<u32>>>,
    /// Per-code-slot diagnostics-only source maps: sorted edit regions
    /// `(start, len, delta)` in the CURRENT source's coordinates; a
    /// position x maps to x + Σ delta of regions with `start < x`.
    /// Executor span-bearing outcomes map through this immutable
    /// snapshot-owned view (F-828-R1-04/R3a).
    span_maps: Vec<crate::span_map::SpanSegments>,
    loaded: crate::loaded_program::ResidentProgram,
    /// PLAN-960: module global cells (program-scoped; never persisted) and
    /// the init functions' code slots in dependency order.
    globals: Vec<crate::mir::MirGlobal>,
    cells: std::cell::RefCell<Vec<Option<crate::av::GlobalValue>>>,
    init_slots: Vec<u32>,
    initialization: std::cell::Cell<InitState>,
    host_inputs: Vec<u32>,
    cell_owner: std::rc::Rc<()>,
    /// PLAN-946 (T-02): link-computed — EVERY linked unit is a
    /// collections-family MIR profile (`av.collections/1`/`av.closures/1`).
    /// Drives the unit view's shared-param answer so a List/Variant
    /// argument crossing a linked unit boundary KEEPS the caller's
    /// ownership (Rc alias) exactly as the single-module collections
    /// execution does; a mixed/text-record program keeps move-in.
    collections_family: bool,
    /// SP2-A: optional on-demand `CompileLazy` stub & append-only slots/globals.
    lazy: Option<Box<lazy::LazyRuntime>>,
}

impl ProgramSnapshot {
    /// PLAN-960: link with module global cells and init functions (by
    /// function name, dependency order). Missing init names fail the link.
    pub fn link_with_globals(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
        globals: Vec<crate::mir::MirGlobal>,
        init_names: &[String],
    ) -> Result<ProgramSnapshot, String> {
        let mut snap = Self::link_with_maps_and_previous(code, entry, revision, span_maps, None)?;
        let mut slots = Vec::with_capacity(init_names.len());
        for name in init_names {
            let slot = snap
                .code
                .iter()
                .position(|c| c.name() == name)
                .ok_or_else(|| format!("init function `{name}` is not linked"))?;
            slots.push(slot as u32);
        }
        snap.cells = std::cell::RefCell::new(vec![
            Some(crate::av::GlobalValue::plain(
                crate::contract::Value::I32(0)
            ));
            globals.len()
        ]);
        snap.globals = globals;
        snap.init_slots = slots;
        Ok(snap)
    }
    /// Recheck the portable units' globals against the producer's typed
    /// table before installing a package generation. Unit ABC carries
    /// local slot types and global ordinals; mutable cells are link-owned.
    pub fn link_with_checked_globals(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
        producer: &MirModule,
        init_names: &[String],
    ) -> Result<Self, String> {
        Self::link_with_host_inputs(code, entry, revision, span_maps, producer, init_names, &[])
    }

    /// Link a program with designated, immutable cells for scoped host inputs.
    pub fn link_with_host_inputs(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
        producer: &MirModule,
        init_names: &[String],
        host_inputs: &[u32],
    ) -> Result<Self, String> {
        use crate::mir::MirInstr;

        for &input in host_inputs {
            if !producer.globals.get(input as usize).is_some_and(|global| !global.mutable) {
                return Err(format!("global.host-input: cell #{input} must be immutable"));
            }
        }
        let mut scratch = MirModule::new(producer.owner.clone());
        let global_types = merge_types(&mut scratch, producer);
        for code_unit in &code {
            let unit = code_unit.unit().module();
            if !unit
                .funcs
                .iter()
                .flat_map(|f| &f.blocks)
                .flat_map(|b| &b.instrs)
                .any(|instr| {
                    matches!(
                        instr,
                        MirInstr::GlobalGet { .. }
                            | MirInstr::GlobalTake { .. }
                            | MirInstr::GlobalSet { .. }
                    )
                })
            {
                continue;
            }
            let unit_types = merge_types(&mut scratch, unit);
            for func in &unit.funcs {
                for instr in func.blocks.iter().flat_map(|block| &block.instrs) {
                    let (ordinal, slot, take) = match instr {
                        MirInstr::GlobalGet { dst, global } => (*global, *dst, false),
                        MirInstr::GlobalTake { dst, global } => (*global, *dst, true),
                        MirInstr::GlobalSet { src, global, .. } => (*global, *src, false),
                        _ => continue,
                    };
                    if host_inputs.contains(&ordinal) && !matches!(instr, MirInstr::GlobalGet { .. }) {
                        return Err(format!("global.host-input: code cannot write cell #{ordinal}"));
                    }
                    let global = producer
                        .globals
                        .get(ordinal as usize)
                        .ok_or_else(|| format!("global.reference: cell #{ordinal} missing"))?;
                    let expected = global_types[global.ty as usize];
                    let actual = unit_types[func.slots[slot as usize].ty as usize];
                    if expected == u32::MAX || expected != actual {
                        return Err(format!(
                            "global.type: cell `{}` has a different type in unit `{}`",
                            global.name, func.name
                        ));
                    }
                    if take && !global.mutable {
                        return Err(format!(
                            "global.immutable: cell `{}` cannot be moved",
                            global.name
                        ));
                    }
                }
            }
        }
        let mut snapshot = Self::link_with_globals(
            code,
            entry,
            revision,
            span_maps,
            producer.globals.clone(),
            init_names,
        )?;
        snapshot.host_inputs = host_inputs.to_vec();
        Ok(snapshot)
    }

    pub fn initialized(&self) -> bool {
        self.initialization.get() == InitState::Ready
    }
    pub(crate) fn begin_initialization(&self) -> Result<Option<Initialization<'_>>, &'static str> {
        match self.initialization.get() {
            InitState::Ready => Ok(None),
            InitState::Running => {
                Err("av.module.init-reentrant: module initialization is already running")
            }
            InitState::Pending => {
                self.initialization.set(InitState::Running);
                self.reset_global_cells();
                Ok(Some(Initialization(self)))
            }
        }
    }
    pub(crate) fn init_slots(&self) -> &[u32] {
        &self.init_slots
    }
    pub(crate) fn reset_global_cells(&self) {
        let mut cells = self.cells.borrow_mut();
        for (idx, c) in cells.iter_mut().enumerate() {
            if idx < self.globals.len() {
                *c = Some(crate::av::GlobalValue::plain(crate::contract::Value::I32(
                    0,
                )));
            } else if let Some(lazy) = &self.lazy {
                *c = Some(lazy.default_appended_cell(idx - self.globals.len()));
            }
        }
    }
    /// PLAN-960: the global cell table (for observation; never serialized).
    pub fn global_cells(&self) -> Vec<crate::contract::Value> {
        self.cells
            .borrow()
            .iter()
            .map(|cell| {
                cell.as_ref()
                    .map(|value| value.value.clone())
                    .unwrap_or(crate::contract::Value::Nil)
            })
            .collect()
    }

    /// Keep the current global cells if an operation fails. Save their complete
    /// runtime storage, including any environment owned by a global closure.
    pub fn with_global_transaction<T, E>(
        &self,
        operation: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let initialization = self.initialization.get();
        let previous = self.cells.borrow().clone();
        let result = operation();
        if result.is_err() {
            let prev_len = previous.len();
            let mut cells = self.cells.borrow_mut();
            if cells.len() <= prev_len {
                *cells = previous;
            } else {
                for (dst, prev) in cells[..prev_len].iter_mut().zip(previous.into_iter()) {
                    *dst = prev;
                }
                if let Some(lazy) = &self.lazy {
                    for idx in prev_len..cells.len() {
                        cells[idx] = Some(lazy.default_appended_cell(idx - self.globals.len()));
                    }
                }
            }
            drop(cells);
            self.initialization.set(initialization);
        }
        result
    }

    /// Restore mutable containers reachable from globals when an event fails.
    /// Keep object and list identities, since several cells can refer to the
    /// same allocation. The checkpoint is bounded by the scene's slot budget.
    pub fn with_global_heap_transaction<T>(
        &self,
        limits: &crate::av::ExecLimits,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let checkpoint = {
            let cells = self.cells.borrow();
            heap_transaction::HeapCheckpoint::capture(cells.iter().flatten(), limits)?
        };
        self.with_global_transaction(|| {
            let result = operation();
            if result.is_err() {
                checkpoint.restore();
            }
            result
        })
    }

    /// Run a global transaction with an isolated list buffer at one cell.
    /// The caller owns the snapshot exclusively, bounds the list, and only
    /// mutates its structure. Record/text elements are shared read-only.
    /// Fresh module initialization already creates an isolated cell table.
    pub fn with_forked_global_list<T, E>(
        &self,
        index: usize,
        invalid_list: impl FnOnce() -> E,
        operation: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.with_global_transaction(|| {
            if self.initialized() {
                use crate::contract::Value;
                let mut cells = self.cells.borrow_mut();
                let Some(cell) = cells.get_mut(index).and_then(Option::as_mut) else {
                    return Err(invalid_list());
                };
                let Value::List(list) = &cell.value else {
                    return Err(invalid_list());
                };
                let elements = list.rc.borrow().elems.clone();
                let len = elements.len();
                let fork = crate::owned_text::StrArena::new()
                    .try_alloc_list(elements, len)
                    .map_err(|_| invalid_list())?;
                *cell = crate::av::GlobalValue::plain(Value::List(fork));
            }
            operation()
        })
    }

    /// Evaluate a candidate update and restore the original cells. Its result
    /// and full state can be committed later by the same snapshot.
    pub fn preview_global_update<T, E>(
        &self,
        operation: impl FnOnce() -> Result<T, E>,
    ) -> Result<PreparedGlobalUpdate<'_, T>, E> {
        let original = self.cells.borrow().clone();
        let initialization = self.initialization.get();
        let result = operation();
        let candidate = self.cells.replace(original);
        let candidate_initialization = self.initialization.replace(initialization);
        result.map(|value| PreparedGlobalUpdate {
            snapshot: self,
            candidate,
            initialization: candidate_initialization,
            value,
        })
    }

    /// PLAN-1134（T-02，字段增量提交）：只替换**一个**全局 cell（越界 = 具名拒）。
    /// 供会话层在续跑的事件完成后，把别的并发事件已提交的模型字段并回该事件
    /// 刚写出的模型记录——只动这一个 cell，其余 cell（含闭包环境）原样保留。
    pub fn replace_global_cell(
        &self,
        index: usize,
        value: crate::contract::Value,
    ) -> Result<(), String> {
        let mut cells = self.cells.borrow_mut();
        let len = cells.len();
        let cell = cells.get_mut(index).ok_or_else(|| {
            format!("global cell replace out of range: {index} for {len} cells")
        })?;
        *cell = Some(crate::av::GlobalValue::plain(value));
        Ok(())
    }

    /// PLAN-1106（事件事务回滚）：整表恢复全局 cell（长度必须与 globals
    /// 一致；逐槽写回）。会话层在 handler 派发前备份、失败（trap/预算/取消）
    /// 时恢复——失败不发布半状态。这不是公开的任意写口：恢复值只能来自
    /// 同一快照的 [`ProgramSnapshot::global_cells`] 备份。
    pub fn restore_global_cells(&self, values: &[crate::contract::Value]) -> Result<(), String> {
        let total = self.total_globals_count();
        if values.len() != total {
            return Err(format!(
                "global cell restore arity mismatch: {} values for {} cells",
                values.len(),
                total
            ));
        }
        let mut cells = self.cells.borrow_mut();
        for (c, v) in cells.iter_mut().zip(values.iter()) {
            *c = Some(crate::av::GlobalValue::plain(v.clone()));
        }
        Ok(())
    }
    pub fn globals(&self) -> &[crate::mir::MirGlobal] {
        &self.globals
    }
    pub fn unit_view_at(&self, entry: u32) -> UnitView<'_> {
        UnitView {
            snap: self,
            use_loaded: true,
            entry_override: Some(entry),
        }
    }
    pub fn reference_unit_view_at(&self, entry: u32) -> UnitView<'_> {
        UnitView {
            snap: self,
            use_loaded: false,
            entry_override: Some(entry),
        }
    }
    /// Link an ordered code set into one program snapshot. Fails (leaving
    /// the caller's previous root untouched) on duplicate function names,
    /// unresolved `fn:<name>` callees, signature mismatches or a missing
    /// entry.
    pub fn link(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
    ) -> Result<ProgramSnapshot, String> {
        let span_maps = (0..code.len())
            .map(|_| crate::span_map::SpanSegments::default())
            .collect();
        Self::link_with_maps(code, entry, revision, span_maps)
    }

    /// Link with per-code-slot source maps (see the field docs). This is
    /// the checked linking environment: it interns every unit's types into
    /// a SCRATCH table solely to check call-site↔callee signature equality
    /// (interned equality is content equality), resolves each unit's
    /// `fn:<name>` imports to code slots, and stores the binding table.
    /// NO blocks, slots, spans or instruction payloads are copied — the
    /// execution view is the units themselves.
    pub fn link_with_maps(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
    ) -> Result<ProgramSnapshot, String> {
        Self::link_with_maps_and_previous(code, entry, revision, span_maps, None)
    }

    pub fn link_with_maps_and_previous(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
        previous: Option<&ProgramSnapshot>,
    ) -> Result<ProgramSnapshot, String> {
        // Scratch interned type space: used ONLY for signature equality
        // checks (content equality), never retained.
        let mut scratch = MirModule::new(crate::mir::OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: format!("snap-{revision}-types"),
        });
        // (unit sig mapped into the scratch space, unit function name)
        let mut sigs: Vec<(u32, String)> = Vec::with_capacity(code.len());
        let mut ty_maps: Vec<Vec<u32>> = Vec::with_capacity(code.len());
        let mut envs: Vec<Option<Vec<u32>>> = Vec::with_capacity(code.len());
        // B2-C01 owner context: a snapshot is ONE module's program — every
        // unit's admission owner (schema + module id) must be the SAME
        // owner. A unit verified for another owner — however matching its
        // name and signature — is a foreign callee and is refused here,
        // before any dispatch could run it.
        let mut snapshot_owner: Option<(String, String)> = None;
        for c in &code {
            let u = c.unit().module();
            let owner = (u.owner.schema.clone(), u.owner.module.clone());
            match &snapshot_owner {
                None => snapshot_owner = Some(owner),
                Some(expected) => {
                    if &owner != expected {
                        return Err(format!(
                            "owner mismatch for code `{}`: unit owner `{}::{}` != snapshot owner `{}::{}` (foreign unit refused)",
                            c.name(), owner.1, owner.0, expected.1, expected.0
                        ));
                    }
                }
            }
            if u.funcs.len() != 1 {
                return Err(format!(
                    "code `{}` does not hold exactly one function",
                    c.name()
                ));
            }
            let ty_map = merge_types(&mut scratch, u);
            let sig = ty_map[u.funcs[0].sig as usize];
            if !matches!(scratch.types.get(sig as usize), Some(MirType::Fn(_))) {
                return Err(format!("code `{}` sig is not a function type", c.name()));
            }
            sigs.push((sig, u.funcs[0].name.clone()));
            ty_maps.push(ty_map);
            // PLAN-823 r8: the unit's DECLARED env layout, mapped into the
            // merged table — the link's env-equivalence axis (V-13
            // sub-case 3: a layout drift refuses the binding precisely).
            envs.push(u.funcs[0].env.as_ref().map(|e| {
                e.iter()
                    .map(|t| ty_maps.last().expect("just pushed")[*t as usize])
                    .collect::<Vec<u32>>()
            }));
        }
        {
            let mut sorted: Vec<&str> = sigs.iter().map(|(_, n)| n.as_str()).collect();
            sorted.sort_unstable();
            sorted.dedup();
            if sorted.len() != sigs.len() {
                return Err("duplicate function names in snapshot".to_string());
            }
        }
        // The binding table: each unit's `fn:<name>` imports resolve to a
        // code slot with an interned-equal (content-equal) signature.
        let mut bindings: Vec<Vec<Option<u32>>> = Vec::with_capacity(code.len());
        for (si, c) in code.iter().enumerate() {
            let u = c.unit().module();
            let mut slot_binds = Vec::with_capacity(u.imports.len());
            for imp in u.imports.iter() {
                let bound = match imp_target(imp.symbol.as_str()) {
                    Some(target) => {
                        let tslot =
                            code.iter()
                                .position(|c| c.name() == target)
                                .ok_or_else(|| {
                                    format!(
                                    "snapshot import `fn:{target}` does not resolve to any function"
                                )
                                })?;
                        let call_site_sig = ty_maps[si][imp.sig as usize];
                        if sigs[tslot].0 != call_site_sig {
                            return Err(format!(
                                "snapshot signature mismatch for `fn:{target}`: call site type #{} != unit type #{}",
                                call_site_sig, sigs[tslot].0
                            ));
                        }
                        // PLAN-823 r8 env contract: an import that BINDS a
                        // closure body declares the env layout it captures
                        // against — the target unit's declaration must be
                        // interned-equal (a drift refuses the link BEFORE
                        // the snapshot turns executable; a None import
                        // binding a body unit is the same refusal).
                        if imp.env.is_some() || envs[tslot].is_some() {
                            let want = imp.env.as_ref().map(|e| {
                                e.iter()
                                    .map(|t| ty_maps[si][*t as usize])
                                    .collect::<Vec<u32>>()
                            });
                            if want != envs[tslot] {
                                return Err(format!(
                                    "snapshot env-contract mismatch for `fn:{target}`: call site declares {:?} != unit declares {:?}",
                                    imp.env, envs[tslot]
                                ));
                            }
                        }
                        Some(tslot as u32)
                    }
                    // A non-`fn:` import stays unbound: dispatch refuses it
                    // as an admission violation (the same contract an
                    // unresolved import always had).
                    None => None,
                };
                slot_binds.push(bound);
            }
            bindings.push(slot_binds);
        }
        // B2-C02 call closure: an import that a unit's instructions
        // ACTUALLY CALL must carry a link-time binding BEFORE the
        // snapshot becomes executable. Import METADATA that is never
        // called may stay unbound (a dispatch-time admission violation,
        // as before) — but a called-but-unbound import used to surface
        // only at the Call itself, AFTER earlier guest instructions had
        // already produced side effects. The real frontend lowers test
        // marks to Trace instructions, so a Call on an unbound import is
        // a foreign payload shape; refuse it at the checked link.
        for (si, c) in code.iter().enumerate() {
            let u = c.unit().module();
            for b in u.funcs[0].blocks.iter() {
                for instr in b.instrs.iter() {
                    if let crate::mir::MirInstr::Call { callee, .. } = instr {
                        if let CalleeRef::Import(ix) = callee {
                            let bound = bindings[si].get(*ix as usize).and_then(|b| *b);
                            let sym_opt = u.imports.get(*ix as usize).map(|i| i.symbol.as_str());
                            let is_gfx_host = sym_opt.is_some_and(crate::age_gfx::is_host_symbol);
                            if bound.is_none() && !is_gfx_host {
                                return Err(format!(
                                    "code `{}` calls import #{} (`{}`), which has no link-time binding — the call closure is unresolvable",
                                    c.name(),
                                    ix,
                                    sym_opt.unwrap_or("?")
                                ));
                            }
                        }
                    }
                }
            }
        }
        let entry_slot = code
            .iter()
            .position(|c| c.name() == entry)
            .ok_or_else(|| format!("entry function `{entry}` not among code units"))?
            as u32;
        let loaded =
            crate::loaded_program::ResidentProgram::prepare(&code, previous.map(|p| &p.loaded))
                .map_err(|e| format!("loaded-program preparation: {e}"))?;
        let collections_family = code.iter().all(|c| {
            let m = c.unit().module();
            m.shares_collection_arguments()
        });
        Ok(ProgramSnapshot {
            revision,
            entry: entry.to_string(),
            entry_slot,
            code,
            bindings,
            span_maps,
            loaded,
            globals: Vec::new(),
            cells: std::cell::RefCell::new(Vec::new()),
            init_slots: Vec::new(),
            initialization: std::cell::Cell::new(InitState::Pending),
            host_inputs: Vec::new(),
            cell_owner: std::rc::Rc::new(()),
            collections_family,
            lazy: None,
        })
    }

    /// SP2-A: link an initial resident code slice together with lazy function
    /// stubs and an append-only global cell table backed by [`LazyCompileHook`].
    #[allow(clippy::too_many_arguments)]
    pub fn link_lazy(
        code: Vec<Arc<FunctionCode>>,
        entry: &str,
        revision: u64,
        span_maps: Vec<crate::span_map::SpanSegments>,
        producer_globals: &[crate::mir::MirGlobal],
        global_types_module: Option<&MirModule>,
        init_names: &[String],
        host_inputs: &[u32],
        lazy_entries: &[String],
        hook: Arc<dyn LazyCompileHook>,
    ) -> Result<ProgramSnapshot, String> {
        use crate::mir::MirInstr;
        use std::collections::BTreeMap;

        for &input in host_inputs {
            if !producer_globals
                .get(input as usize)
                .is_some_and(|global| !global.mutable)
            {
                return Err(format!("global.host-input: cell #{input} must be immutable"));
            }
        }

        let mut type_interner = MirModule::new(crate::mir::OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: format!("snap-{revision}-types"),
        });
        let mut global_interned_types = Vec::with_capacity(producer_globals.len());
        if let Some(gmod) = global_types_module {
            let gmap = merge_types(&mut type_interner, gmod);
            for global in producer_globals {
                let Some(&mapped) = gmap.get(global.ty as usize) else {
                    return Err(format!(
                        "global.type: cell `{}` type #{} out of range",
                        global.name, global.ty
                    ));
                };
                if mapped == u32::MAX {
                    return Err(format!(
                        "global.type: cell `{}` type #{} failed to intern",
                        global.name, global.ty
                    ));
                }
                global_interned_types.push(mapped);
            }
        } else if !producer_globals.is_empty() {
            return Err("global.type: non-empty producer_globals requires global_types_module".into());
        }

        let mut snapshot_owner: Option<crate::mir::OwnerScope> = None;
        let mut name_to_slot: BTreeMap<String, u32> = BTreeMap::new();
        let mut unit_sigs: BTreeMap<u32, (u32, Option<Vec<u32>>)> = BTreeMap::new();
        let mut ty_maps: Vec<Vec<u32>> = Vec::with_capacity(code.len());

        for (slot_idx, c) in code.iter().enumerate() {
            let u = c.unit().module();
            match &snapshot_owner {
                None => snapshot_owner = Some(u.owner.clone()),
                Some(expected) => {
                    if u.owner.schema != expected.schema || u.owner.module != expected.module {
                        return Err(format!(
                            "owner mismatch for code `{}`: unit owner `{}::{}` != snapshot owner `{}::{}` (foreign unit refused)",
                            c.name(), u.owner.module, u.owner.schema, expected.module, expected.schema
                        ));
                    }
                }
            }
            if u.funcs.len() != 1 || u.funcs[0].name != c.name() {
                return Err(format!("code `{}` must hold a single matching function", c.name()));
            }
            if name_to_slot
                .insert(c.name().to_string(), slot_idx as u32)
                .is_some()
            {
                return Err("duplicate function names in snapshot".to_string());
            }
            let ty_map = merge_types(&mut type_interner, u);
            let sig = ty_map[u.funcs[0].sig as usize];
            if !matches!(type_interner.types.get(sig as usize), Some(MirType::Fn(_))) {
                return Err(format!("code `{}` sig is not a function type", c.name()));
            }
            let env = u.funcs[0].env.as_ref().map(|e| {
                e.iter()
                    .map(|t| ty_map[*t as usize])
                    .collect::<Vec<u32>>()
            });
            unit_sigs.insert(slot_idx as u32, (sig, env));
            ty_maps.push(ty_map);
        }

        let owner = snapshot_owner.ok_or_else(|| {
            format!("entry function `{entry}` not among code units (0 units)")
        })?;

        for (si, c) in code.iter().enumerate() {
            let u = c.unit().module();
            for instr in u.funcs[0].blocks.iter().flat_map(|b| &b.instrs) {
                let (ordinal, slot, take) = match instr {
                    MirInstr::GlobalGet { dst, global } => (*global, *dst, false),
                    MirInstr::GlobalTake { dst, global } => (*global, *dst, true),
                    MirInstr::GlobalSet { src, global, .. } => (*global, *src, false),
                    _ => continue,
                };
                if host_inputs.contains(&ordinal) && !matches!(instr, MirInstr::GlobalGet { .. }) {
                    return Err(format!("global.host-input: code cannot write cell #{ordinal}"));
                }
                let global = producer_globals
                    .get(ordinal as usize)
                    .ok_or_else(|| format!("global.reference: cell #{ordinal} missing"))?;
                let expected = global_interned_types[ordinal as usize];
                let actual = ty_maps[si][u.funcs[0].slots[slot as usize].ty as usize];
                if expected == u32::MAX || expected != actual {
                    return Err(format!(
                        "global.type: cell `{}` has a different type in unit `{}`",
                        global.name, c.name()
                    ));
                }
                if take && !global.mutable {
                    return Err(format!(
                        "global.immutable: cell `{}` cannot be moved",
                        global.name
                    ));
                }
            }
        }

        let mut stubs: Vec<lazy::LazyStub> = Vec::new();
        let mut name_to_stub: BTreeMap<String, LazyUnitId> = BTreeMap::new();
        let mut eager_bindings: Vec<Vec<BindingTarget>> = Vec::with_capacity(code.len());

        for (si, c) in code.iter().enumerate() {
            let u = c.unit().module();
            let mut slot_binds = Vec::with_capacity(u.imports.len());
            for imp in &u.imports {
                let Some(target) = imp_target(imp.symbol.as_str()) else {
                    slot_binds.push(BindingTarget::Unbound);
                    continue;
                };
                let call_sig = ty_maps[si][imp.sig as usize];
                let call_env = imp.env.as_ref().map(|e| {
                    e.iter()
                        .map(|t| ty_maps[si][*t as usize])
                        .collect::<Vec<u32>>()
                });
                if let Some(&tslot) = name_to_slot.get(target) {
                    let &(callee_sig, ref callee_env) = &unit_sigs[&tslot];
                    if callee_sig != call_sig {
                        return Err(format!(
                            "snapshot signature mismatch for `fn:{target}`: call site type #{} != unit type #{}",
                            call_sig, callee_sig
                        ));
                    }
                    if (call_env.is_some() || callee_env.is_some()) && &call_env != callee_env {
                        return Err(format!(
                            "snapshot env-contract mismatch for `fn:{target}`: call site declares {:?} != unit declares {:?}",
                            imp.env, callee_env
                        ));
                    }
                    slot_binds.push(BindingTarget::Bound(tslot));
                } else if let Some(&stub_id) = name_to_stub.get(target) {
                    let stub = &stubs[stub_id.0 as usize];
                    if let Some(exp_sig) = stub.expected_sig {
                        if exp_sig != call_sig {
                            return Err(format!(
                                "snapshot signature mismatch for lazy `fn:{target}`: call site #{} != prior stub #{}",
                                call_sig, exp_sig
                            ));
                        }
                    }
                    if let Some(exp_env) = &stub.expected_env {
                        if exp_env != &call_env {
                            return Err(format!(
                                "snapshot env-contract mismatch for lazy `fn:{target}`: {:?} != {:?}",
                                call_env, exp_env
                            ));
                        }
                    }
                    slot_binds.push(BindingTarget::Lazy(stub_id));
                } else {
                    let id = LazyUnitId(stubs.len() as u32);
                    stubs.push(lazy::LazyStub {
                        name: target.to_string(),
                        expected_sig: Some(call_sig),
                        expected_env: Some(call_env),
                        resolved_slot: None,
                        in_progress: false,
                    });
                    name_to_stub.insert(target.to_string(), id);
                    slot_binds.push(BindingTarget::Lazy(id));
                }
            }

            for b in &u.funcs[0].blocks {
                for instr in &b.instrs {
                    let import_idx = match instr {
                        MirInstr::Call {
                            callee: CalleeRef::Import(ix),
                            ..
                        }
                        | MirInstr::CreateClosure {
                            callee: CalleeRef::Import(ix),
                            ..
                        } => *ix,
                        _ => continue,
                    };
                    let sym_opt = u.imports.get(import_idx as usize).map(|i| i.symbol.as_str());
                    let is_gfx_host = sym_opt.is_some_and(crate::age_gfx::is_host_symbol);
                    if matches!(slot_binds.get(import_idx as usize), None | Some(BindingTarget::Unbound))
                        && !is_gfx_host
                    {
                        return Err(format!(
                            "code `{}` calls import #{} (`{}`), which has no link-time binding — the call closure is unresolvable",
                            c.name(),
                            import_idx,
                            sym_opt.unwrap_or("?")
                        ));
                    }
                }
            }
            eager_bindings.push(slot_binds);
        }

        for lazy_name in lazy_entries {
            if name_to_slot.contains_key(lazy_name) {
                return Err(format!(
                    "duplicate function name `{lazy_name}` across eager and lazy units"
                ));
            }
            if !name_to_stub.contains_key(lazy_name) {
                let id = LazyUnitId(stubs.len() as u32);
                stubs.push(lazy::LazyStub {
                    name: lazy_name.clone(),
                    expected_sig: None,
                    expected_env: None,
                    resolved_slot: None,
                    in_progress: false,
                });
                name_to_stub.insert(lazy_name.clone(), id);
            }
        }

        let mut init_slots = Vec::with_capacity(init_names.len());
        for name in init_names {
            let &slot = name_to_slot
                .get(name)
                .ok_or_else(|| format!("init function `{name}` is not linked"))?;
            init_slots.push(slot);
        }

        let entry_slot = *name_to_slot
            .get(entry)
            .ok_or_else(|| format!("entry function `{entry}` not among code units"))?;
        let loaded = crate::loaded_program::ResidentProgram::prepare(&code, None)
            .map_err(|e| format!("loaded-program preparation: {e}"))?;
        let collections_family = code
            .iter()
            .all(|c| c.unit().module().shares_collection_arguments());
        let eager_code_len = code.len();
        let eager_globals = producer_globals.to_vec();
        let eager_global_mutables: Vec<bool> = eager_globals.iter().map(|g| g.mutable).collect();
        let cells = std::cell::RefCell::new(vec![
            Some(crate::av::GlobalValue::plain(crate::contract::Value::I32(
                0
            )));
            eager_globals.len()
        ]);
        let lazy_rt = Box::new(lazy::LazyRuntime {
            owner,
            eager_code_len,
            eager_globals_len: eager_globals.len(),
            eager_global_mutables,
            host_inputs: host_inputs.to_vec(),
            collections_family,
            hook,
            units: lazy::AppendOnlySlots::new(),
            appended_globals: lazy::AppendOnlySlots::new(),
            state: std::cell::RefCell::new(lazy::LazyMutableState {
                type_interner,
                name_to_slot,
                unit_sigs,
                stubs,
                name_to_stub,
                eager_bindings,
                lazy_bindings: Vec::new(),
                global_interned_types,
                global_defaults: Vec::new(),
                compile_count: 0,
                materialized_order: Vec::new(),
            }),
        });

        Ok(ProgramSnapshot {
            revision,
            entry: entry.to_string(),
            entry_slot,
            code,
            bindings: Vec::new(),
            span_maps,
            loaded,
            globals: eager_globals,
            cells,
            init_slots,
            initialization: std::cell::Cell::new(InitState::Pending),
            host_inputs: host_inputs.to_vec(),
            cell_owner: std::rc::Rc::new(()),
            collections_family,
            lazy: Some(lazy_rt),
        })
    }

    /// A terminal VACANT root for a CLOSED session (PLAN-828 F-05b):
    /// owns no code, bindings, span maps or payloads. Direct execution is
    /// a CONTROLLED `Infra` (dispatch's entry guard), so a closed session's
    /// `current` accessor stays total — it never hands back the released
    /// program and never panics.
    pub fn vacant(entry: &str, revision: u64) -> ProgramSnapshot {
        ProgramSnapshot {
            revision,
            entry: entry.to_string(),
            entry_slot: u32::MAX,
            code: Vec::new(),
            bindings: Vec::new(),
            span_maps: Vec::new(),
            loaded: crate::loaded_program::ResidentProgram::vacant(),
            globals: Vec::new(),
            cells: std::cell::RefCell::new(Vec::new()),
            init_slots: Vec::new(),
            initialization: std::cell::Cell::new(InitState::Pending),
            host_inputs: Vec::new(),
            cell_owner: std::rc::Rc::new(()),
            collections_family: false,
            lazy: None,
        }
    }

    /// The per-slot source maps this snapshot maps through.
    pub fn span_maps(&self) -> &[crate::span_map::SpanSegments] {
        &self.span_maps
    }

    pub fn loaded_program(&self) -> &crate::loaded_program::ResidentProgram {
        &self.loaded
    }

    /// PLAN-828 D-02/T-05: the UNIT dispatch view over this snapshot's
    /// ORIGINAL code payloads — blocks/slots/PC/consts/types are read
    /// unit-locally (the immutable `FunctionCode` objects the F-02
    /// identity gate requires), and cross-function calls resolve through
    /// the LINK-TIME binding table (no runtime name lookup, no merged
    /// copy).
    pub fn unit_view(&self) -> UnitView<'_> {
        UnitView {
            snap: self,
            use_loaded: true,
            entry_override: None,
        }
    }

    pub fn reference_unit_view(&self) -> UnitView<'_> {
        UnitView {
            snap: self,
            use_loaded: false,
            entry_override: None,
        }
    }

    /// PLAN-828 D-02 binding-rejection control: every code slot holds a
    /// unit payload, every unit's imports carry a link-time binding, and
    /// the entry slot resolves. A snapshot whose unit bindings are
    /// incomplete refuses unit dispatch.
    pub fn unit_binding_complete(&self) -> Result<(), String> {
        if let Some(lazy) = &self.lazy {
            if self.code.is_empty() || self.entry_slot == u32::MAX {
                return Err(format!(
                    "entry function `{}` not among code units (0 units)",
                    self.entry
                ));
            }
            if (self.entry_slot as usize) >= self.total_code_count() {
                return Err(format!("entry slot {} out of range", self.entry_slot));
            }
            return lazy.check_binding_completeness(&self.code);
        }
        if self.code.is_empty() || self.entry_slot == u32::MAX {
            return Err(format!(
                "entry function `{}` not among code units (0 units)",
                self.entry
            ));
        }
        if self.entry_slot as usize >= self.code.len() {
            return Err(format!("entry slot {} out of range", self.entry_slot));
        }
        for (i, c) in self.code.iter().enumerate() {
            let u = c.unit().module();
            let Some(f) = u.funcs.first() else {
                return Err(format!("code slot {i} (`{}`) has no function", c.name()));
            };
            if f.name != c.name() {
                return Err(format!(
                    "code slot {i} name `{}` != unit function `{}`",
                    c.name(),
                    f.name
                ));
            }
            let binds = self
                .bindings
                .get(i)
                .ok_or_else(|| format!("code slot {i} has no binding row"))?;
            if binds.len() != u.imports.len() {
                return Err(format!("code slot {i} binding row is incomplete"));
            }
            for (ix, b) in binds.iter().enumerate() {
                if b.is_none() {
                    return Err(format!(
                        "unit `{}` import #{} `{}` is unbound",
                        c.name(),
                        ix,
                        u.imports[ix].symbol
                    ));
                }
            }
        }
        Ok(())
    }

    /// PLAN-828 D-02/T-05 observation: whether the payload AV actually
    /// CONSUMES for function `fn_index` (the dispatched unit payload, the
    /// DEFAULT path since T-05) is the SAME OBJECT across two snapshots.
    /// Green by construction on the unit path — unchanged functions enter
    /// by `Arc` identity; any copy turns it red.
    pub fn dispatched_payload_same_object(&self, other: &ProgramSnapshot, fn_index: usize) -> bool {
        match (self.code.get(fn_index), other.code.get(fn_index)) {
            (Some(x), Some(y)) => Arc::ptr_eq(x, y),
            _ => false,
        }
    }

    /// Same-slot CONTENT view of the D-02 observation: the dispatched
    /// unit payloads must be content-equal across snapshots even where an
    /// identity comparison is red (a forced same-content copy).
    pub fn dispatched_payload_same_content(
        &self,
        other: &ProgramSnapshot,
        fn_index: usize,
    ) -> bool {
        match (self.unit_function(fn_index), other.unit_function(fn_index)) {
            (Some(x), Some(y)) => format!("{x:?}") == format!("{y:?}"),
            _ => false,
        }
    }

    fn unit_function(&self, fn_index: usize) -> Option<&crate::mir::MirFunction> {
        self.code_at(fn_index)?.unit().module().funcs.first()
    }

    pub(crate) fn code_at(&self, slot: usize) -> Option<&Arc<FunctionCode>> {
        if slot < self.code.len() {
            self.code.get(slot)
        } else {
            self.lazy
                .as_deref()?
                .units
                .get(slot - self.code.len())
                .map(|entry| &entry.code)
        }
    }

    pub(crate) fn span_map_at(&self, slot: usize) -> Option<&crate::span_map::SpanSegments> {
        if slot < self.span_maps.len() {
            self.span_maps.get(slot)
        } else {
            self.lazy
                .as_deref()?
                .units
                .get(slot - self.code.len())
                .map(|entry| &entry.span_map)
        }
    }

    pub(crate) fn global_at(&self, idx: usize) -> Option<&crate::mir::MirGlobal> {
        if idx < self.globals.len() {
            self.globals.get(idx)
        } else {
            self.lazy
                .as_deref()?
                .appended_globals
                .get(idx - self.globals.len())
        }
    }

    /// Resolve a resident entry slot by name, compiling it on demand if registered
    /// as a lazy entry stub in this snapshot.
    pub fn resolve_or_compile_entry(&self, name: &str) -> Result<u32, String> {
        if let Some(pos) = self.code.iter().position(|c| c.name() == name) {
            return Ok(pos as u32);
        }
        if let Some(lazy) = &self.lazy {
            if let Some(slot) = lazy.resolve_or_compile_entry(name, &self.cells)? {
                return Ok(slot);
            }
        }
        Err(format!(
            "entry-at: function `{name}` is not linked in this snapshot"
        ))
    }

    pub fn is_materialized(&self, name: &str) -> bool {
        self.code.iter().any(|c| c.name() == name)
            || self
                .lazy
                .as_deref()
                .is_some_and(|lazy| lazy.is_materialized(name))
    }

    pub fn lazy_compile_count(&self) -> u64 {
        self.lazy.as_deref().map_or(0, |lazy| lazy.compile_count())
    }

    pub fn materialized_lazy_names(&self) -> Vec<String> {
        self.lazy
            .as_deref()
            .map_or_else(Vec::new, |lazy| lazy.materialized_names())
    }

    pub fn total_code_count(&self) -> usize {
        self.lazy
            .as_deref()
            .map_or(self.code.len(), |lazy| lazy.total_code_count())
    }

    pub fn total_globals_count(&self) -> usize {
        self.lazy
            .as_deref()
            .map_or(self.globals.len(), |lazy| lazy.total_globals_count())
    }

    /// This snapshot's revision counter.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The entry function name.
    pub fn entry(&self) -> &str {
        &self.entry
    }

    /// The resident code set; unchanged functions keep their `Arc` identity
    /// across revisions.
    pub fn code(&self) -> &[Arc<FunctionCode>] {
        &self.code
    }

    /// Stable-id lookup: find the resident code of one function by its
    /// cross-revision def id (the identity axis — never a positional
    /// index).
    pub fn find_code(&self, def_id: &str) -> Option<&Arc<FunctionCode>> {
        self.code.iter().find(|c| c.name() == def_id).or_else(|| {
            self.lazy
                .as_deref()?
                .units
                .find_by(|entry| entry.code.name() == def_id)
                .map(|entry| &entry.code)
        })
    }

    /// The generation (mint revision) of one function's resident code in
    /// THIS snapshot; unchanged functions report an unchanged generation.
    pub fn generation_of(&self, def_id: &str) -> Option<u64> {
        self.find_code(def_id).map(|c| c.generation())
    }
}

/// A checked branch of an update that belongs to one mounted snapshot.
pub struct PreparedGlobalUpdate<'a, T> {
    snapshot: &'a ProgramSnapshot,
    candidate: Vec<Option<crate::av::GlobalValue>>,
    initialization: InitState,
    value: T,
}

impl<T> PreparedGlobalUpdate<'_, T> {
    pub fn commit(mut self) -> T {
        let mut cells = self.snapshot.cells.borrow_mut();
        if cells.len() > self.candidate.len() {
            let start = self.candidate.len();
            self.candidate.extend(cells[start..].iter().cloned());
        }
        *cells = self.candidate;
        drop(cells);
        self.snapshot.initialization.set(self.initialization);
        self.value
    }
}

fn type_children(t: &MirType, out: &mut Vec<usize>) {
    match t {
        MirType::Object { elem } => out.push(*elem as usize),
        MirType::Place(l) | MirType::List(l) => out.push(l.elem as usize),
        // PLAN-1355: an array's element is a type-table child too.
        MirType::Array(a) => out.push(a.elem as usize),
        MirType::Record(r) | MirType::RecordView(r) => {
            for f in &r.fields {
                out.push(f.ty as usize);
            }
        }
        MirType::Variant(v) => {
            for a in &v.arms {
                if let Some(p) = a.payload {
                    out.push(p as usize);
                }
            }
        }
        MirType::Fn(sig) | MirType::Closure(sig) => {
            for p in &sig.params {
                out.push(*p as usize);
            }
            out.push(sig.result as usize);
        }
        _ => {}
    }
}

fn nominal_in_cycle(u: &MirModule, map: &[u32], start: usize) -> bool {
    let mut stack = Vec::new();
    let mut visited = vec![false; u.types.len()];
    type_children(&u.types[start], &mut stack);
    while let Some(cur) = stack.pop() {
        if cur == start {
            return true;
        }
        if cur >= u.types.len() || visited[cur] || map[cur] != u32::MAX {
            continue;
        }
        visited[cur] = true;
        type_children(&u.types[cur], &mut stack);
    }
    false
}

fn find_matching_nominal(merged: &MirModule, t: &MirType) -> Option<u32> {
    merged.types.iter().enumerate().find_map(|(idx, cand)| {
        let same = match (t, cand) {
            (MirType::Record(a), MirType::Record(b))
            | (MirType::RecordView(a), MirType::RecordView(b)) => {
                a.owner_module == b.owner_module
                    && a.name == b.name
                    && a.fields.len() == b.fields.len()
                    && a.fields
                        .iter()
                        .zip(b.fields.iter())
                        .all(|(fa, fb)| fa.name == fb.name)
            }
            (MirType::Variant(a), MirType::Variant(b)) => {
                a.owner_module == b.owner_module
                    && a.name == b.name
                    && a.arms.len() == b.arms.len()
                    && a.arms
                        .iter()
                        .zip(b.arms.iter())
                        .all(|(aa, ab)| aa.name == ab.name && aa.payload.is_some() == ab.payload.is_some())
            }
            _ => false,
        };
        same.then_some(idx as u32)
    })
}

fn nominal_matches_mapped(merged: &MirModule, existing: u32, orig: &MirType, map: &[u32]) -> bool {
    match (orig, merged.types.get(existing as usize)) {
        (MirType::Record(a), Some(MirType::Record(b)))
        | (MirType::RecordView(a), Some(MirType::RecordView(b))) => {
            a.owner_module == b.owner_module
                && a.name == b.name
                && a.fields.len() == b.fields.len()
                && a.fields
                    .iter()
                    .zip(b.fields.iter())
                    .all(|(fa, fb)| fa.name == fb.name && map[fa.ty as usize] == fb.ty)
        }
        (MirType::Variant(a), Some(MirType::Variant(b))) => {
            a.owner_module == b.owner_module
                && a.name == b.name
                && a.arms.len() == b.arms.len()
                && a.arms.iter().zip(b.arms.iter()).all(|(aa, ab)| {
                    aa.name == ab.name && aa.payload.map(|p| map[p as usize]) == ab.payload
                })
        }
        _ => false,
    }
}

fn merge_types_pass(merged: &mut MirModule, u: &MirModule, map: &mut [u32]) {
    // Scalars intern immediately; Fn sigs and record types intern once their
    // children are mapped (fixpoint loop, general over nested sigs/records).
    loop {
        let mut progress = false;
        for (i, t) in u.types.iter().enumerate() {
            if map[i] != u32::MAX {
                continue;
            }
            match t {
                MirType::I32
                | MirType::Bool
                | MirType::I64
                | MirType::U64
                | MirType::F32
                | MirType::F64
                // PLAN-961 numeric surface.
                | MirType::I8
                | MirType::U8
                | MirType::U32
                | MirType::Char
                | MirType::Str
                | MirType::StrView
                | MirType::MutRef
                // PLAN-824: the erased Dyn type interns atomically (it has
                // no type-table children).
                | MirType::Dyn
                // PLAN-862: Unit is atomic (no children).
                | MirType::Unit
                // PLAN-964: Nil interns atomically; Object interns once its
                // elem type is mapped (same fixpoint rule as Place).
                | MirType::Nil
                | MirType::ExternHandle(_) => {
                    map[i] = merged.intern_type(t.clone());
                    progress = true;
                }
                MirType::Object { elem } => {
                    if map[*elem as usize] != u32::MAX {
                        map[i] = merged.intern_type(MirType::Object {
                            elem: map[*elem as usize],
                        });
                        progress = true;
                    }
                }
                // PLAN-822 R3: a Place interns once its REFERENT element
                // type is mapped (same fixpoint rule as List).
                MirType::Place(l) => {
                    if map[l.elem as usize] != u32::MAX {
                        let np = ListTypeRef {
                            elem: map[l.elem as usize],
                        };
                        map[i] = merged.intern_type(MirType::Place(np));
                        progress = true;
                    }
                }
                // Record-view types intern once every FIELD type is
                // mapped (PLAN-821 R1-F08) - same nominal identity rule.
                MirType::RecordView(r) => {
                    let pending = r.fields.iter().any(|f| map[f.ty as usize] == u32::MAX);
                    if !pending {
                        let nr = RecordTypeRef {
                            owner_module: r.owner_module.clone(),
                            name: r.name.clone(),
                            fields: r
                                .fields
                                .iter()
                                .map(|f| MirFieldDef {
                                    name: f.name.clone(),
                                    ty: map[f.ty as usize],
                                })
                                .collect(),
                        };
                        let idx = merged.intern_type(MirType::RecordView(nr));
                        map[i] = idx;
                        progress = true;
                    }
                }
                // Record types intern once every FIELD type is mapped
                // (PLAN-820): nominal structure (owner+name+fields) interns
                // by the frozen structural-equality rule.
                MirType::Record(r) => {
                    let pending = r.fields.iter().any(|f| map[f.ty as usize] == u32::MAX);
                    if !pending {
                        let nr = RecordTypeRef {
                            owner_module: r.owner_module.clone(),
                            name: r.name.clone(),
                            fields: r
                                .fields
                                .iter()
                                .map(|f| MirFieldDef {
                                    name: f.name.clone(),
                                    ty: map[f.ty as usize],
                                })
                                .collect(),
                        };
                        let idx = merged.intern_type(MirType::Record(nr));
                        map[i] = idx;
                        progress = true;
                    }
                }
                // PLAN-822: List interns once its element type is mapped;
                // Variant interns once every PAYLOAD type is mapped (same
                // fixpoint rule as records).
                MirType::List(l) => {
                    if map[l.elem as usize] != u32::MAX {
                        let nl = ListTypeRef {
                            elem: map[l.elem as usize],
                        };
                        map[i] = merged.intern_type(MirType::List(nl));
                        progress = true;
                    }
                }
                // PLAN-1355: an array interns once its element is mapped;
                // the length is part of the interned value (its identity).
                MirType::Array(a) => {
                    if map[a.elem as usize] != u32::MAX {
                        let na = ArrayTypeRef {
                            len: a.len,
                            elem: map[a.elem as usize],
                        };
                        map[i] = merged.intern_type(MirType::Array(na));
                        progress = true;
                    }
                }
                MirType::Variant(v) => {
                    let pending = v
                        .arms
                        .iter()
                        .any(|a| a.payload.map_or(false, |t| map[t as usize] == u32::MAX));
                    if !pending {
                        let nv = VariantTypeRef {
                            owner_module: v.owner_module.clone(),
                            name: v.name.clone(),
                            arms: v
                                .arms
                                .iter()
                                .map(|a| VariantArm {
                                    name: a.name.clone(),
                                    payload: a.payload.map(|t| map[t as usize]),
                                })
                                .collect(),
                        };
                        let idx = merged.intern_type(MirType::Variant(nv));
                        map[i] = idx;
                        progress = true;
                    }
                }
                MirType::Fn(sig) => {
                    let pending = sig
                        .params
                        .iter()
                        .chain(std::iter::once(&sig.result))
                        .any(|p| map[*p as usize] == u32::MAX);
                    if !pending {
                        let mut ns = FnSig {
                            params: Vec::with_capacity(sig.params.len()),
                            result: 0,
                        };
                        for p in &sig.params {
                            ns.params.push(map[*p as usize]);
                        }
                        ns.result = map[sig.result as usize];
                        let idx = merged.intern_type(MirType::Fn(ns));
                        map[i] = idx;
                        progress = true;
                    }
                }
                // PLAN-823: a Closure type interns like Fn (its signature's
                // children map first).
                MirType::Closure(sig) => {
                    let pending = sig
                        .params
                        .iter()
                        .chain(std::iter::once(&sig.result))
                        .any(|p| map[*p as usize] == u32::MAX);
                    if !pending {
                        let mut ns = FnSig {
                            params: Vec::with_capacity(sig.params.len()),
                            result: 0,
                        };
                        for p in &sig.params {
                            ns.params.push(map[*p as usize]);
                        }
                        ns.result = map[sig.result as usize];
                        let idx = merged.intern_type(MirType::Closure(ns));
                        map[i] = idx;
                        progress = true;
                    }
                }
            }
        }
        if !progress {
            break;
        }
    }
}

pub fn merge_types(merged: &mut MirModule, u: &MirModule) -> Vec<u32> {
    let mut map = vec![u32::MAX; u.types.len()];
    merge_types_pass(merged, u, &mut map);
    if !map.contains(&u32::MAX) {
        return map;
    }

    // Indirectly recursive nominal types (e.g. `type Selector { parts []Selector }`)
    // form a cycle through heap indirection (`List`/`Place`/`Object`) that the
    // acyclic fixpoint pass cannot resolve alone. Pre-bind cyclic nominal nodes
    // either to an existing matching nominal entry in `merged` (so cross-unit
    // recursive signatures unify to identical TypeIdx) or to a freshly reserved
    // placeholder, finish the fixpoint pass, then patch placeholders and verify
    // any reused entries.
    let base_map = map.clone();
    let base_len = merged.types.len();
    let cyclic_nominals: Vec<usize> = (0..u.types.len())
        .filter(|&i| {
            map[i] == u32::MAX
                && matches!(
                    u.types[i],
                    MirType::Record(_) | MirType::RecordView(_) | MirType::Variant(_)
                )
                && nominal_in_cycle(u, &map, i)
        })
        .collect();
    if cyclic_nominals.is_empty() {
        return map;
    }

    let mut try_merge = |allow_reuse: bool| -> (Vec<u32>, bool) {
        let mut cur_map = base_map.clone();
        merged.types.truncate(base_len);
        let mut placeholders: Vec<(usize, u32)> = Vec::new();
        let mut reused: Vec<(usize, u32)> = Vec::new();
        for &i in &cyclic_nominals {
            if allow_reuse {
                if let Some(existing) = find_matching_nominal(merged, &u.types[i]) {
                    cur_map[i] = existing;
                    reused.push((i, existing));
                    continue;
                }
            }
            let idx = merged.types.len() as u32;
            let placeholder = match &u.types[i] {
                MirType::Record(r) => MirType::Record(RecordTypeRef {
                    owner_module: r.owner_module.clone(),
                    name: r.name.clone(),
                    fields: r
                        .fields
                        .iter()
                        .map(|f| MirFieldDef {
                            name: f.name.clone(),
                            ty: 0,
                        })
                        .collect(),
                }),
                MirType::RecordView(r) => MirType::RecordView(RecordTypeRef {
                    owner_module: r.owner_module.clone(),
                    name: r.name.clone(),
                    fields: r
                        .fields
                        .iter()
                        .map(|f| MirFieldDef {
                            name: f.name.clone(),
                            ty: 0,
                        })
                        .collect(),
                }),
                MirType::Variant(v) => MirType::Variant(VariantTypeRef {
                    owner_module: v.owner_module.clone(),
                    name: v.name.clone(),
                    arms: v
                        .arms
                        .iter()
                        .map(|a| VariantArm {
                            name: a.name.clone(),
                            payload: a.payload.map(|_| 0),
                        })
                        .collect(),
                }),
                _ => unreachable!(),
            };
            merged.types.push(placeholder);
            cur_map[i] = idx;
            placeholders.push((i, idx));
        }
        merge_types_pass(merged, u, &mut cur_map);
        for (i, idx) in placeholders {
            let patched = match &u.types[i] {
                MirType::Record(r) => MirType::Record(RecordTypeRef {
                    owner_module: r.owner_module.clone(),
                    name: r.name.clone(),
                    fields: r
                        .fields
                        .iter()
                        .map(|f| MirFieldDef {
                            name: f.name.clone(),
                            ty: cur_map[f.ty as usize],
                        })
                        .collect(),
                }),
                MirType::RecordView(r) => MirType::RecordView(RecordTypeRef {
                    owner_module: r.owner_module.clone(),
                    name: r.name.clone(),
                    fields: r
                        .fields
                        .iter()
                        .map(|f| MirFieldDef {
                            name: f.name.clone(),
                            ty: cur_map[f.ty as usize],
                        })
                        .collect(),
                }),
                MirType::Variant(v) => MirType::Variant(VariantTypeRef {
                    owner_module: v.owner_module.clone(),
                    name: v.name.clone(),
                    arms: v
                        .arms
                        .iter()
                        .map(|a| VariantArm {
                            name: a.name.clone(),
                            payload: a.payload.map(|p| cur_map[p as usize]),
                        })
                        .collect(),
                }),
                _ => unreachable!(),
            };
            merged.types[idx as usize] = patched;
        }
        let reuse_ok = reused
            .iter()
            .all(|&(i, existing)| nominal_matches_mapped(merged, existing, &u.types[i], &cur_map));
        (cur_map, reuse_ok)
    };

    let (cur_map, reuse_ok) = try_merge(true);
    if reuse_ok {
        cur_map
    } else {
        try_merge(false).0
    }
}

/// The link-time import-name convention: `fn:<name>` targets the code
/// slot whose unit function is `<name>`.
fn imp_target(symbol: &str) -> Option<&str> {
    symbol.strip_prefix("fn:")
}

/// PLAN-828 D-02/T-05: the unit-local dispatch view (see
/// [`ProgramSnapshot::unit_view`]). Lifetime-bound to the snapshot; the
/// payloads it hands the interpreter are the SAME immutable objects the
/// identity gate observes, and cross-function calls resolve through the
/// snapshot's link-time binding table.
pub struct UnitView<'a> {
    snap: &'a ProgramSnapshot,
    use_loaded: bool,
    /// PLAN-960: dispatch entry override (module init functions).
    entry_override: Option<u32>,
}

impl crate::av::ModuleView for UnitView<'_> {
    /// PLAN-982（aggregates 文本入口裁定，2026-11-19）：入口实参准入按**入口
    /// 所属单元**的声明回答——车道门在入口带借用 `str` 形参时把
    /// `ac.runtime.text.v1` 写入受检产物（`split_units` 逐单元携带），
    /// `execute_program_text_platform` 的入口单元核对同源。
    fn has_text_entry_capability(&self) -> bool {
        self.snap
            .code_at(self.entry() as usize)
            .map(|c| c.unit().module().has_text_entry_capability())
            .unwrap_or(false)
    }

    /// PLAN-973: host imports resolve against the OWNING unit's module
    /// (indices are unit-local on the split-unit link path).
    fn host_import_at(&self, func: u32, idx: u32) -> Option<crate::mir::MirHostImport> {
        self.snap
            .code_at(func as usize)?
            .unit()
            .module()
            .host_imports
            .get(idx as usize)
            .cloned()
    }

    fn import_symbol_at(&self, func: u32, idx: u32) -> Option<&str> {
        self.snap
            .code_at(func as usize)?
            .unit()
            .module()
            .imports
            .get(idx as usize)
            .map(|i| i.symbol.as_str())
    }

    /// PLAN-946 (T-02): the linked-program answer for the collections
    /// family — List/Variant params share their cell across unit calls.
    fn shares_collection_arguments(&self) -> bool {
        self.snap.collections_family
    }
    fn fn_at(&self, idx: u32) -> Option<&crate::mir::MirFunction> {
        self.snap.unit_function(idx as usize)
    }
    fn const_at(&self, func: u32, idx: u32) -> Option<crate::mir::MirConst> {
        let u = self.snap.code_at(func as usize)?.unit().module();
        u.consts.get(idx as usize).cloned()
    }
    fn zero_of(&self, func: u32, ty: u32) -> crate::contract::Value {
        let u = self.snap.code_at(func as usize).unwrap().unit().module();
        crate::av::typed_zero(u.types.get(ty as usize))
    }
    fn scalar_shape_of(&self, func: u32, ty: u32) -> Option<crate::mir::ScalarShape> {
        let u = self.snap.code_at(func as usize)?.unit().module();
        u.type_shape(ty)
    }
    // PLAN-821 T-09: the unit view resolves types against the OWNING
    // unit's own table (slot type indices are unit-local — the merged
    // table's indices never matched them).
    fn is_strview_type(&self, func: u32, ty: u32) -> bool {
        let Some(u) = self.snap.code_at(func as usize) else {
            return false;
        };
        matches!(
            u.unit().module().types.get(ty as usize),
            Some(crate::mir::MirType::StrView)
        )
    }
    fn mir_type_of(&self, func: u32, ty: u32) -> Option<&crate::mir::MirType> {
        self.snap
            .code_at(func as usize)?
            .unit()
            .module()
            .types
            .get(ty as usize)
    }
    fn type_is_owned(&self, func: u32, ty: u32) -> bool {
        let Some(u) = self.snap.code_at(func as usize) else {
            return false;
        };
        crate::ownership::type_is_owned(u.unit().module(), ty)
    }
    fn resolve_callee(&self, func: u32, callee: &crate::mir::CalleeRef) -> Option<u32> {
        match callee {
            // Unit payloads carry their calls as imports; the LINK-TIME
            // binding table resolves each import to its target code slot.
            CalleeRef::Import(ix) => {
                if let Some(lazy) = &self.snap.lazy {
                    return lazy.resolve_binding_if_resident(func, *ix);
                }
                let binds = self.snap.bindings.get(func as usize)?;
                *binds.get(*ix as usize)?
            }
            // Unit-local instructions never carry merged-space Func
            // indices; one showing up is a foreign index space.
            CalleeRef::Func(_) => None,
        }
    }
    fn resolve_callee_checked(
        &self,
        func: u32,
        callee: &crate::mir::CalleeRef,
    ) -> Result<u32, String> {
        match callee {
            CalleeRef::Import(ix) => {
                if let Some(lazy) = &self.snap.lazy {
                    return lazy.resolve_or_materialize_binding(func, *ix, &self.snap.cells);
                }
                self.resolve_callee(func, callee).ok_or_else(|| {
                    format!("callee resolution failed in func #{func}: {callee:?}")
                })
            }
            CalleeRef::Func(_) => Err(format!(
                "callee resolution failed in func #{func}: {callee:?}"
            )),
        }
    }
    fn logical_pc(&self, func: u32, block: u32, ip: usize) -> Option<(bool, u32)> {
        if self.use_loaded && self.snap.loaded.has_function(func) {
            self.snap
                .loaded
                .logical_pc(func, block, ip)
                .map(|pc| (true, pc))
        } else {
            self.fn_at(func)
                .map(|f| (false, f.block_base(block) + ip as u32))
        }
    }
    fn param_slots(&self, func: u32) -> Option<&[u32]> {
        if self.use_loaded {
            self.snap.loaded.param_slots(func)
        } else {
            None
        }
    }
    fn entry(&self) -> u32 {
        self.entry_override.unwrap_or(self.snap.entry_slot)
    }
    fn global_read(&self, idx: u32) -> Option<Option<crate::av::GlobalValue>> {
        self.snap.cells.borrow().get(idx as usize).cloned()
    }
    fn global_can_take(&self, idx: u32) -> bool {
        self.snap
            .global_at(idx as usize)
            .is_some_and(|cell| cell.mutable)
    }
    fn clear_global(&self, idx: u32) {
        let old = self.snap.cells.borrow_mut()[idx as usize].take();
        drop(old);
    }
    fn global_write(&self, idx: u32, value: crate::av::GlobalValue) -> Result<(), String> {
        let mut cells = self.snap.cells.borrow_mut();
        let Some(cell) = cells.get_mut(idx as usize) else {
            return Err(format!("global.reference: cell #{idx} missing"));
        };
        let old = cell.replace(value);
        drop(cells);
        drop(old);
        Ok(())
    }

    /// B2-C03: a trap span of the function executing in frame slot
    /// `func` maps through THAT slot's source map — payload func numbers
    /// are per-producer coordinates (two real same-owner units may share
    /// one), the executing slot is unique. The published `func` field
    /// keeps the payload's stable identity axis.
    fn map_span(&self, func: u32, span: crate::contract::SpanInfo) -> crate::contract::SpanInfo {
        match self.snap.span_map_at(func as usize) {
            Some(segs) => {
                let (s, e) = segs.map_span(span.start as u64, span.end as u64);
                crate::contract::SpanInfo {
                    func: span.func,
                    start: s as u32,
                    end: e as u32,
                }
            }
            None => span,
        }
    }
}
