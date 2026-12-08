//! Phase 2 (`SP2-A`): on-demand `CompileLazy` stub & append-only slots/globals for
//! [`ProgramSnapshot`].
//!
//! Safety & ownership invariant: ZERO `unsafe`. Resident lazy code payloads,
//! span maps, and appended [`MirGlobal`] definitions live inside [`AppendOnlySlots`]
//! (stable chunked `OnceCell` storage), so borrowed references obtained from
//! `ModuleView` remain valid even as later lazy compilations append new slots
//! in the same program generation.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::function_code::FunctionCode;
use crate::mir::{CalleeRef, MirGlobal, MirInstr, MirModule, MirType, OwnerScope};
use crate::span_map::SpanSegments;

const CHUNK_COUNT: usize = 20;
const BASE_CHUNK_LEN: usize = 64;

/// Stable chunked append-only storage with zero `unsafe`.
///
/// Chunks never reallocate or move once allocated (`Box<[OnceCell<T>]>` behind
/// a fixed-size `[OnceCell<...>; 20]` header array), so `&T` references returned by
/// [`AppendOnlySlots::get`] live for `&self` regardless of subsequent appends.
#[derive(Debug)]
pub(crate) struct AppendOnlySlots<T> {
    chunks: [OnceCell<Box<[OnceCell<T>]>>; CHUNK_COUNT],
    len: Cell<usize>,
}

impl<T> AppendOnlySlots<T> {
    pub(crate) fn new() -> Self {
        Self {
            chunks: std::array::from_fn(|_| OnceCell::new()),
            len: Cell::new(0),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len.get()
    }

    fn slot_location(idx: usize) -> Option<(usize, usize, usize)> {
        if idx < BASE_CHUNK_LEN {
            return Some((0, BASE_CHUNK_LEN, idx));
        }
        let bit = (idx >> 6).ilog2() as usize;
        let chunk = 1 + bit;
        if chunk >= CHUNK_COUNT {
            return None;
        }
        let chunk_len = BASE_CHUNK_LEN << bit;
        let offset = idx - chunk_len;
        Some((chunk, chunk_len, offset))
    }

    pub(crate) fn get(&self, idx: usize) -> Option<&T> {
        if idx >= self.len.get() {
            return None;
        }
        let (chunk_idx, _, offset) = Self::slot_location(idx)?;
        let slice = self.chunks[chunk_idx].get()?;
        slice.get(offset)?.get()
    }

    pub(crate) fn push(&self, value: T) -> Result<usize, String> {
        let idx = self.len.get();
        let (chunk_idx, chunk_len, offset) = Self::slot_location(idx)
            .ok_or_else(|| format!("av.lazy.capacity: slot index {idx} exceeds append limit"))?;
        let slice = self.chunks[chunk_idx].get_or_init(|| {
            (0..chunk_len)
                .map(|_| OnceCell::new())
                .collect::<Vec<_>>()
                .into_boxed_slice()
        });
        if slice[offset].set(value).is_err() {
            return Err(format!("av.lazy.internal: slot {idx} already populated"));
        }
        self.len.set(idx + 1);
        Ok(idx)
    }

    pub(crate) fn find_by(&self, mut pred: impl FnMut(&T) -> bool) -> Option<&T> {
        for idx in 0..self.len.get() {
            if let Some(item) = self.get(idx) {
                if pred(item) {
                    return Some(item);
                }
            }
        }
        None
    }
}

/// Logical handle to a lazy stub registered in [`ProgramSnapshot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LazyUnitId(pub u32);

/// Resolved link target for a single unit import slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingTarget {
    Bound(u32),
    Lazy(LazyUnitId),
    Unbound,
}

/// Request delivered to [`LazyCompileHook::compile_unit`].
#[derive(Clone, Debug)]
pub struct LazyCompileRequest<'a> {
    pub unit_name: &'a str,
    pub owner: &'a OwnerScope,
    pub existing_globals: usize,
}

/// Optional new global cell contributed by a lazily compiled unit.
#[derive(Clone, Debug)]
pub struct LazyGlobalDef {
    pub global: MirGlobal,
    pub initial_value: Option<crate::contract::Value>,
}

/// Checked compilation output returned by [`LazyCompileHook::compile_unit`].
///
/// All `FunctionCode` entries must already hold verified admission credentials
/// (`admit_unit_mir` or `verify_abc`), matching `ProgramSnapshot`'s invariants.
#[derive(Clone, Debug)]
pub struct LazyCompileOutput {
    pub code: Arc<FunctionCode>,
    pub span_map: SpanSegments,
    pub new_globals: Vec<LazyGlobalDef>,
    pub extra_units: Vec<(Arc<FunctionCode>, SpanSegments)>,
}

impl LazyCompileOutput {
    pub fn unit(code: Arc<FunctionCode>) -> Self {
        Self {
            code,
            span_map: SpanSegments::default(),
            new_globals: Vec::new(),
            extra_units: Vec::new(),
        }
    }
}

/// Host callback used by [`ProgramSnapshot`] to materialize a lazy unit on first touch.
pub trait LazyCompileHook: std::fmt::Debug {
    fn compile_unit(&self, request: &LazyCompileRequest<'_>) -> Result<LazyCompileOutput, String>;
}

#[derive(Debug)]
pub(crate) struct LazyUnitEntry {
    pub(crate) code: Arc<FunctionCode>,
    pub(crate) span_map: SpanSegments,
}

#[derive(Clone, Debug)]
pub(crate) struct LazyStub {
    pub(crate) name: String,
    pub(crate) expected_sig: Option<u32>,
    /// `None` = unconstrained (pre-declared entry stub);
    /// `Some(None)` = called/imported with non-closure signature;
    /// `Some(Some(env))` = closure capture contract.
    pub(crate) expected_env: Option<Option<Vec<u32>>>,
    pub(crate) resolved_slot: Option<u32>,
    pub(crate) in_progress: bool,
}

#[derive(Debug)]
pub(crate) struct LazyMutableState {
    pub(crate) type_interner: MirModule,
    pub(crate) name_to_slot: BTreeMap<String, u32>,
    pub(crate) unit_sigs: BTreeMap<u32, (u32, Option<Vec<u32>>)>,
    pub(crate) stubs: Vec<LazyStub>,
    pub(crate) name_to_stub: BTreeMap<String, LazyUnitId>,
    pub(crate) eager_bindings: Vec<Vec<BindingTarget>>,
    pub(crate) lazy_bindings: Vec<Vec<BindingTarget>>,
    pub(crate) global_interned_types: Vec<u32>,
    pub(crate) global_defaults: Vec<crate::av::GlobalValue>,
    pub(crate) compile_count: u64,
    pub(crate) materialized_order: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct LazyRuntime {
    pub(crate) owner: OwnerScope,
    pub(crate) eager_code_len: usize,
    pub(crate) eager_globals_len: usize,
    pub(crate) eager_global_mutables: Vec<bool>,
    pub(crate) host_inputs: Vec<u32>,
    pub(crate) collections_family: bool,
    pub(crate) hook: Arc<dyn LazyCompileHook>,
    pub(crate) units: AppendOnlySlots<LazyUnitEntry>,
    pub(crate) appended_globals: AppendOnlySlots<MirGlobal>,
    pub(crate) state: RefCell<LazyMutableState>,
}

struct InProgressGuard<'a> {
    state: &'a RefCell<LazyMutableState>,
    stub_idx: usize,
    armed: bool,
}

impl Drop for InProgressGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            if let Ok(mut st) = self.state.try_borrow_mut() {
                if let Some(stub) = st.stubs.get_mut(self.stub_idx) {
                    stub.in_progress = false;
                }
            }
        }
    }
}

impl LazyRuntime {
    pub(crate) fn is_materialized(&self, name: &str) -> bool {
        self.state.borrow().name_to_slot.contains_key(name)
    }

    pub(crate) fn compile_count(&self) -> u64 {
        self.state.borrow().compile_count
    }

    pub(crate) fn materialized_names(&self) -> Vec<String> {
        self.state.borrow().materialized_order.clone()
    }

    pub(crate) fn total_code_count(&self) -> usize {
        self.eager_code_len + self.units.len()
    }

    pub(crate) fn total_globals_count(&self) -> usize {
        self.eager_globals_len + self.appended_globals.len()
    }

    pub(crate) fn default_appended_cell(&self, appended_idx: usize) -> crate::av::GlobalValue {
        self.state
            .borrow()
            .global_defaults
            .get(appended_idx)
            .cloned()
            .unwrap_or_else(|| crate::av::GlobalValue::plain(crate::contract::Value::I32(0)))
    }

    pub(crate) fn resolve_binding_if_resident(&self, func: u32, ix: u32) -> Option<u32> {
        let st = self.state.borrow();
        let row = if (func as usize) < self.eager_code_len {
            st.eager_bindings.get(func as usize)
        } else {
            st.lazy_bindings.get(func as usize - self.eager_code_len)
        };
        match row?.get(ix as usize).copied()? {
            BindingTarget::Bound(slot) => Some(slot),
            BindingTarget::Lazy(_) | BindingTarget::Unbound => None,
        }
    }

    pub(crate) fn resolve_or_materialize_binding(
        &self,
        func: u32,
        ix: u32,
        snap_cells: &RefCell<Vec<Option<crate::av::GlobalValue>>>,
    ) -> Result<u32, String> {
        let target = {
            let st = self.state.borrow();
            let row = if (func as usize) < self.eager_code_len {
                st.eager_bindings.get(func as usize)
            } else {
                st.lazy_bindings.get(func as usize - self.eager_code_len)
            };
            row.and_then(|binds| binds.get(ix as usize).copied())
                .ok_or_else(|| {
                    format!("callee resolution failed in func #{func}: Import({ix}) out of range")
                })?
        };
        match target {
            BindingTarget::Bound(slot) => Ok(slot),
            BindingTarget::Lazy(stub_id) => {
                let slot = self.materialize_stub(stub_id, snap_cells)?;
                let mut st = self.state.borrow_mut();
                let row = if (func as usize) < self.eager_code_len {
                    st.eager_bindings.get_mut(func as usize)
                } else {
                    st.lazy_bindings
                        .get_mut(func as usize - self.eager_code_len)
                };
                if let Some(entry) = row.and_then(|binds| binds.get_mut(ix as usize)) {
                    *entry = BindingTarget::Bound(slot);
                }
                Ok(slot)
            }
            BindingTarget::Unbound => Err(format!(
                "callee resolution failed in func #{func}: Import({ix}) is unbound"
            )),
        }
    }

    pub(crate) fn resolve_or_compile_entry(
        &self,
        name: &str,
        snap_cells: &RefCell<Vec<Option<crate::av::GlobalValue>>>,
    ) -> Result<Option<u32>, String> {
        let stub_id = {
            let st = self.state.borrow();
            if let Some(&slot) = st.name_to_slot.get(name) {
                return Ok(Some(slot));
            }
            let Some(&stub_id) = st.name_to_stub.get(name) else {
                return Ok(None);
            };
            if let Some(slot) = st.stubs[stub_id.0 as usize].resolved_slot {
                return Ok(Some(slot));
            }
            stub_id
        };
        let slot = self.materialize_stub(stub_id, snap_cells)?;
        Ok(Some(slot))
    }

    pub(crate) fn materialize_stub(
        &self,
        stub_id: LazyUnitId,
        snap_cells: &RefCell<Vec<Option<crate::av::GlobalValue>>>,
    ) -> Result<u32, String> {
        let (unit_name, existing_globals) = {
            let mut st = self.state.borrow_mut();
            let stub = st
                .stubs
                .get_mut(stub_id.0 as usize)
                .ok_or_else(|| format!("av.lazy.stub: missing stub #{}", stub_id.0))?;
            if let Some(slot) = stub.resolved_slot {
                return Ok(slot);
            }
            if stub.in_progress {
                return Err(format!(
                    "av.lazy.reentrant: unit `{}` is already compiling",
                    stub.name
                ));
            }
            stub.in_progress = true;
            let name = stub.name.clone();
            let globals = st.global_interned_types.len();
            (name, globals)
        };

        let mut guard = InProgressGuard {
            state: &self.state,
            stub_idx: stub_id.0 as usize,
            armed: true,
        };

        // Call host compile hook with NO RefCell borrows held.
        let req = LazyCompileRequest {
            unit_name: &unit_name,
            owner: &self.owner,
            existing_globals,
        };
        let output = self.hook.compile_unit(&req)?;

        // Stage and verify every invariant before mutating LazyMutableState or AppendOnlySlots.
        let mut incoming: Vec<(Arc<FunctionCode>, SpanSegments)> =
            Vec::with_capacity(1 + output.extra_units.len());
        incoming.push((output.code, output.span_map));
        incoming.extend(output.extra_units);

        if incoming[0].0.name() != unit_name {
            return Err(format!(
                "av.lazy.name-mismatch: requested `{}` but hook returned `{}`",
                unit_name,
                incoming[0].0.name()
            ));
        }

        let st_read = self.state.borrow();
        let mut batch_names: BTreeMap<String, u32> = BTreeMap::new();
        let base_slot = (self.eager_code_len + self.units.len()) as u32;
        let mut scratch_types = st_read.type_interner.clone();
        let mut ty_maps: Vec<Vec<u32>> = Vec::with_capacity(incoming.len());
        let mut incoming_sigs: Vec<(u32, Option<Vec<u32>>)> = Vec::with_capacity(incoming.len());

        for (offset, (code, _)) in incoming.iter().enumerate() {
            let u = code.unit().module();
            if u.owner.schema != self.owner.schema || u.owner.module != self.owner.module {
                return Err(format!(
                    "owner mismatch for code `{}`: unit owner `{}::{}` != snapshot owner `{}::{}` (foreign unit refused)",
                    code.name(),
                    u.owner.module,
                    u.owner.schema,
                    self.owner.module,
                    self.owner.schema
                ));
            }
            if u.funcs.len() != 1 || u.funcs[0].name != code.name() {
                return Err(format!(
                    "code `{}` must hold a single matching function",
                    code.name()
                ));
            }
            if self.collections_family && !u.shares_collection_arguments() {
                return Err(format!(
                    "av.lazy.profile: code `{}` does not match snapshot collections profile",
                    code.name()
                ));
            }
            if st_read.name_to_slot.contains_key(code.name()) {
                return Err(format!(
                    "duplicate function name `{}` in lazy compile batch",
                    code.name()
                ));
            }
            let slot = base_slot + offset as u32;
            if batch_names
                .insert(code.name().to_string(), slot)
                .is_some()
            {
                return Err(format!(
                    "duplicate function name `{}` inside lazy batch",
                    code.name()
                ));
            }

            let ty_map = super::merge_types(&mut scratch_types, u);
            let fn_sig = ty_map[u.funcs[0].sig as usize];
            if !matches!(scratch_types.types.get(fn_sig as usize), Some(MirType::Fn(_))) {
                return Err(format!("code `{}` sig is not a function type", code.name()));
            }
            let fn_env = u.funcs[0].env.as_ref().map(|env| {
                env.iter()
                    .map(|t| ty_map[*t as usize])
                    .collect::<Vec<u32>>()
            });

            // Check against any existing stub constraints (call-site expectations or closure contracts).
            if let Some(&existing_stub_id) = st_read.name_to_stub.get(code.name()) {
                let stub = &st_read.stubs[existing_stub_id.0 as usize];
                if let Some(expected_sig) = stub.expected_sig {
                    if expected_sig != fn_sig {
                        return Err(format!(
                            "snapshot signature mismatch for `fn:{}`: expected type #{} != unit type #{}",
                            code.name(),
                            expected_sig,
                            fn_sig
                        ));
                    }
                }
                if let Some(expected_env) = &stub.expected_env {
                    if expected_env != &fn_env {
                        return Err(format!(
                            "snapshot env-contract mismatch for `fn:{}`: expected {:?} != unit declares {:?}",
                            code.name(),
                            expected_env,
                            fn_env
                        ));
                    }
                }
            }

            ty_maps.push(ty_map);
            incoming_sigs.push((fn_sig, fn_env));
        }

        // Validate appended global definitions against the primary unit's type table.
        let mut staged_global_types = st_read.global_interned_types.clone();
        let mut staged_global_muts: Vec<bool> = Vec::with_capacity(output.new_globals.len());
        let mut staged_defaults = Vec::with_capacity(output.new_globals.len());
        let primary_module = incoming[0].0.unit().module();
        for gdef in &output.new_globals {
            let Some(&mapped_ty) = ty_maps[0].get(gdef.global.ty as usize) else {
                return Err(format!(
                    "global.type: new global `{}` type #{} out of range",
                    gdef.global.name, gdef.global.ty
                ));
            };
            if mapped_ty == u32::MAX {
                return Err(format!(
                    "global.type: new global `{}` type #{} failed to intern",
                    gdef.global.name, gdef.global.ty
                ));
            }
            let val = match &gdef.initial_value {
                Some(v) => v.clone(),
                None => crate::av::typed_zero(primary_module.types.get(gdef.global.ty as usize)),
            };
            staged_global_types.push(mapped_ty);
            staged_global_muts.push(gdef.global.mutable);
            staged_defaults.push(crate::av::GlobalValue::plain(val));
        }

        // Validate GlobalGet/Take/Set types across every incoming unit, AND resolve imports / stage stubs.
        let mut staged_stubs: Vec<(LazyUnitId, LazyStub)> = Vec::new();
        let mut staged_stub_names: BTreeMap<String, LazyUnitId> = BTreeMap::new();
        let mut refined_stubs: BTreeMap<LazyUnitId, (u32, Option<Vec<u32>>)> = BTreeMap::new();
        let mut staged_bindings: Vec<Vec<BindingTarget>> = Vec::with_capacity(incoming.len());
        let next_stub_base = st_read.stubs.len();

        for (i, (code, _)) in incoming.iter().enumerate() {
            let u = code.unit().module();
            for instr in u.funcs[0].blocks.iter().flat_map(|b| &b.instrs) {
                let (ordinal, slot, take) = match instr {
                    MirInstr::GlobalGet { dst, global } => (*global, *dst, false),
                    MirInstr::GlobalTake { dst, global } => (*global, *dst, true),
                    MirInstr::GlobalSet { src, global, .. } => (*global, *src, false),
                    _ => continue,
                };
                if self.host_inputs.contains(&ordinal) && !matches!(instr, MirInstr::GlobalGet { .. })
                {
                    return Err(format!("global.host-input: code cannot write cell #{ordinal}"));
                }
                let Some(&expected_ty) = staged_global_types.get(ordinal as usize) else {
                    return Err(format!("global.reference: cell #{ordinal} missing"));
                };
                let actual_ty = ty_maps[i][u.funcs[0].slots[slot as usize].ty as usize];
                if expected_ty == u32::MAX || expected_ty != actual_ty {
                    return Err(format!(
                        "global.type: cell #{} has a different type in unit `{}`",
                        ordinal, u.funcs[0].name
                    ));
                }
                if take {
                    let is_mut = if (ordinal as usize) < self.eager_globals_len {
                        self.eager_global_mutables
                            .get(ordinal as usize)
                            .copied()
                            .unwrap_or(false)
                    } else if (ordinal as usize)
                        < self.eager_globals_len + self.appended_globals.len()
                    {
                        self.appended_globals
                            .get(ordinal as usize - self.eager_globals_len)
                            .is_some_and(|g| g.mutable)
                    } else {
                        staged_global_muts
                            .get(
                                ordinal as usize
                                    - self.eager_globals_len
                                    - self.appended_globals.len(),
                            )
                            .copied()
                            .unwrap_or(false)
                    };
                    if !is_mut {
                        return Err(format!(
                            "global.immutable: cell #{ordinal} cannot be moved"
                        ));
                    }
                }
            }

            let mut row = Vec::with_capacity(u.imports.len());
            for imp in &u.imports {
                let Some(target) = super::imp_target(imp.symbol.as_str()) else {
                    row.push(BindingTarget::Unbound);
                    continue;
                };
                let call_sig = ty_maps[i][imp.sig as usize];
                let call_env = imp.env.as_ref().map(|e| {
                    e.iter()
                        .map(|t| ty_maps[i][*t as usize])
                        .collect::<Vec<u32>>()
                });

                if let Some(&resident_slot) = st_read.name_to_slot.get(target) {
                    let &(callee_sig, ref callee_env) = st_read
                        .unit_sigs
                        .get(&resident_slot)
                        .ok_or_else(|| format!("missing sig metadata for `{target}`"))?;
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
                    row.push(BindingTarget::Bound(resident_slot));
                } else if let Some(&batch_slot) = batch_names.get(target) {
                    let batch_idx = (batch_slot - base_slot) as usize;
                    let (callee_sig, ref callee_env) = incoming_sigs[batch_idx];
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
                    row.push(BindingTarget::Bound(batch_slot));
                } else if let Some(&existing_stub_id) = st_read.name_to_stub.get(target) {
                    let stub = &st_read.stubs[existing_stub_id.0 as usize];
                    let prev = refined_stubs.get(&existing_stub_id);
                    let exp_sig = prev.map(|p| p.0).or(stub.expected_sig);
                    let exp_env = prev.map(|p| &p.1).or(stub.expected_env.as_ref());
                    if let Some(exp_sig) = exp_sig {
                        if exp_sig != call_sig {
                            return Err(format!(
                                "snapshot signature mismatch for lazy `fn:{target}`: call site #{} != prior stub #{}",
                                call_sig, exp_sig
                            ));
                        }
                    }
                    if let Some(exp_env) = exp_env {
                        if exp_env != &call_env {
                            return Err(format!(
                                "snapshot env-contract mismatch for lazy `fn:{target}`: {:?} != {:?}",
                                call_env, exp_env
                            ));
                        }
                    }
                    if stub.expected_sig.is_none() && prev.is_none() {
                        refined_stubs.insert(existing_stub_id, (call_sig, call_env));
                    }
                    row.push(BindingTarget::Lazy(existing_stub_id));
                } else if let Some(&staged_id) = staged_stub_names.get(target) {
                    let (_, ref stub) = staged_stubs[staged_id.0 as usize - next_stub_base];
                    if stub.expected_sig != Some(call_sig) {
                        return Err(format!(
                            "snapshot signature mismatch for lazy `fn:{target}`: call site #{} != staged stub #{:?}",
                            call_sig, stub.expected_sig
                        ));
                    }
                    if stub.expected_env.as_ref() != Some(&call_env) {
                        return Err(format!(
                            "snapshot env-contract mismatch for lazy `fn:{target}`: {:?} != {:?}",
                            call_env, stub.expected_env
                        ));
                    }
                    row.push(BindingTarget::Lazy(staged_id));
                } else {
                    let new_id = LazyUnitId((next_stub_base + staged_stubs.len()) as u32);
                    let new_stub = LazyStub {
                        name: target.to_string(),
                        expected_sig: Some(call_sig),
                        expected_env: Some(call_env),
                        resolved_slot: None,
                        in_progress: false,
                    };
                    staged_stubs.push((new_id, new_stub));
                    staged_stub_names.insert(target.to_string(), new_id);
                    row.push(BindingTarget::Lazy(new_id));
                }
            }

            // B2-C02: reject instructions calling or creating closures against Unbound imports.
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
                    if matches!(row.get(import_idx as usize), None | Some(BindingTarget::Unbound)) {
                        return Err(format!(
                            "code `{}` references import #{} (`{}`), which has no link-time binding — the call closure is unresolvable",
                            code.name(),
                            import_idx,
                            u.imports
                                .get(import_idx as usize)
                                .map(|i| i.symbol.as_str())
                                .unwrap_or("?")
                        ));
                    }
                }
            }
            staged_bindings.push(row);
        }

        // Wait — verify any GlobalTake against immutable eager globals if eager_globals_len > 0!
        // Snapshot caller holds eager `self.globals`, handled by keeping `eager_global_mutables` on LazyRuntime?
        // Actually we should validate immutable GlobalTake on eager globals too! Let's store `global_mutables` or check it cleanly.
        drop(st_read);

        // Commit phase: every check succeeded! Append globals, units, stubs, and bindings atomically.
        for gdef in output.new_globals {
            self.appended_globals.push(gdef.global)?;
        }
        {
            let mut cells = snap_cells.borrow_mut();
            for val in &staged_defaults {
                cells.push(Some(val.clone()));
            }
        }
        for (code, span_map) in incoming {
            self.units.push(LazyUnitEntry { code, span_map })?;
        }

        let mut st_write = self.state.borrow_mut();
        st_write.type_interner = scratch_types;
        st_write.global_interned_types = staged_global_types;
        st_write.global_defaults.extend(staged_defaults);

        for (stub_id_ref, (sig, env)) in refined_stubs {
            if let Some(stub) = st_write.stubs.get_mut(stub_id_ref.0 as usize) {
                stub.expected_sig = Some(sig);
                stub.expected_env = Some(env);
            }
        }

        for (id, stub) in staged_stubs {
            debug_assert_eq!(id.0 as usize, st_write.stubs.len());
            st_write.name_to_stub.insert(stub.name.clone(), id);
            st_write.stubs.push(stub);
        }

        for (offset, (name, slot)) in batch_names
            .iter()
            .map(|(n, s)| (n.clone(), *s))
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            let _ = offset;
            st_write.name_to_slot.insert(name.clone(), slot);
            st_write.materialized_order.push(name.clone());
            if let Some(&id) = st_write.name_to_stub.get(&name) {
                st_write.stubs[id.0 as usize].resolved_slot = Some(slot);
            }
        }
        for (idx, (sig, env)) in incoming_sigs.into_iter().enumerate() {
            let slot = base_slot + idx as u32;
            st_write.unit_sigs.insert(slot, (sig, env));
        }
        st_write.lazy_bindings.extend(staged_bindings);

        // Update any eager/existing stub fields constraints if newly refined, and finish primary stub.
        if let Some(stub) = st_write.stubs.get_mut(stub_id.0 as usize) {
            stub.in_progress = false;
            stub.resolved_slot = Some(base_slot);
        }
        st_write.compile_count += 1;
        guard.armed = false;

        Ok(base_slot)
    }

    pub(crate) fn check_binding_completeness(
        &self,
        eager_code: &[Arc<FunctionCode>],
    ) -> Result<(), String> {
        let st = self.state.borrow();
        let all_slots = self.eager_code_len + self.units.len();
        for slot in 0..all_slots {
            let unit_arc = if slot < self.eager_code_len {
                &eager_code[slot]
            } else {
                &self
                    .units
                    .get(slot - self.eager_code_len)
                    .ok_or_else(|| format!("lazy unit slot {slot} missing"))?
                    .code
            };
            let u = unit_arc.unit().module();
            let Some(f) = u.funcs.first() else {
                return Err(format!("code slot {slot} (`{}`) has no function", unit_arc.name()));
            };
            if f.name != unit_arc.name() {
                return Err(format!(
                    "code slot {slot} name `{}` != unit function `{}`",
                    unit_arc.name(),
                    f.name
                ));
            }
            let binds = if slot < self.eager_code_len {
                st.eager_bindings.get(slot)
            } else {
                st.lazy_bindings.get(slot - self.eager_code_len)
            }
            .ok_or_else(|| format!("code slot {slot} has no binding row"))?;
            if binds.len() != u.imports.len() {
                return Err(format!("code slot {slot} binding row is incomplete"));
            }
            for (ix, b) in binds.iter().enumerate() {
                if matches!(b, BindingTarget::Unbound) {
                    return Err(format!(
                        "unit `{}` import #{} `{}` is unbound",
                        unit_arc.name(),
                        ix,
                        u.imports[ix].symbol
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abc_verify::admit_unit_mir;
    use crate::av::{
        execute_program, execute_program_entry_args, CancelFlag, EntryArg, ExecLimits,
    };
    use crate::contract::{
        ExecOutcome, Value, AV_CLOSURES_PROFILE, AV_PROFILE, MIR_CLOSURES_SCHEMA, MIR_SCHEMA,
    };
    use crate::mir::{
        BinOp, CaptureKind, CaptureOperand, Effect, FnSig, MirBlock, MirConst, MirFunction,
        MirImport, MirSlot, SlotKind, Terminator,
    };
    use crate::program_snapshot::ProgramSnapshot;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    fn test_owner() -> OwnerScope {
        OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: "lazy.test".to_string(),
        }
    }

    fn admit(unit: MirModule, owner: &OwnerScope) -> Arc<FunctionCode> {
        let loaded = admit_unit_mir(unit, owner).expect("unit admits cleanly");
        Arc::new(FunctionCode::admit_unit(loaded, 1).expect("admit_unit succeeds"))
    }

    fn ok_val(out: ExecOutcome) -> Value {
        match out {
            ExecOutcome::Success { value, .. } => value,
            other => panic!("expected ExecOutcome::Success, got {other:?}"),
        }
    }

    /// Build a standalone verified `fn name(...) -> ret` scalar/closure-profile unit.
    fn make_unit(
        owner: &OwnerScope,
        profile: &str,
        name: &str,
        params: Vec<MirType>,
        ret: MirType,
        extra_types: Vec<MirType>,
        extra_slots: Vec<MirType>,
        consts: Vec<MirConst>,
        imports: Vec<(String, u32, Option<Vec<u32>>)>,
        globals: Vec<MirGlobal>,
        env: Option<Vec<u32>>,
        blocks: Vec<MirBlock>,
    ) -> Arc<FunctionCode> {
        let mut m = MirModule::new(owner.clone());
        m.profile = profile.to_string();
        m.is_unit = true;
        let mut param_indices = Vec::with_capacity(params.len());
        let mut slots = Vec::new();
        for (idx, ty) in params.iter().enumerate() {
            let ti = m.intern_type(ty.clone());
            param_indices.push(ti);
            slots.push(MirSlot {
                name: Some(format!("p{idx}")),
                kind: SlotKind::Param,
                ty: ti,
            });
        }
        let ret_ty = m.intern_type(ret);
        let sig_ty = m.intern_type(MirType::Fn(FnSig {
            params: param_indices,
            result: ret_ty,
        }));
        for ty in extra_types {
            m.intern_type(ty);
        }
        for (idx, ty) in extra_slots.into_iter().enumerate() {
            let ti = m.intern_type(ty);
            slots.push(MirSlot {
                name: Some(format!("l{idx}")),
                kind: SlotKind::Local,
                ty: ti,
            });
        }
        m.consts = consts;
        m.globals = globals;
        for (sym, imp_sig, imp_env) in imports {
            m.imports.push(MirImport {
                symbol: sym,
                effect: Effect::Pure,
                sig: imp_sig,
                env: imp_env,
            });
        }
        m.funcs.push(MirFunction {
            owner: owner.clone(),
            name: name.to_string(),
            sig: sig_ty,
            slots,
            blocks,
            entry: 0,
            source_snapshot: 1,
            spans: Vec::new(),
            env,
        });
        admit(m, owner)
    }

    #[derive(Debug)]
    struct MapHook {
        units: BTreeMap<String, LazyCompileOutput>,
        calls: Mutex<Vec<String>>,
        fail_for: Option<String>,
    }

    impl MapHook {
        fn new(units: BTreeMap<String, LazyCompileOutput>) -> Self {
            Self {
                units,
                calls: Mutex::new(Vec::new()),
                fail_for: None,
            }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl LazyCompileHook for MapHook {
        fn compile_unit(
            &self,
            request: &LazyCompileRequest<'_>,
        ) -> Result<LazyCompileOutput, String> {
            self.calls
                .lock()
                .unwrap()
                .push(request.unit_name.to_string());
            if self.fail_for.as_deref() == Some(request.unit_name) {
                return Err(format!("hook intentionally failed for {}", request.unit_name));
            }
            self.units
                .get(request.unit_name)
                .cloned()
                .ok_or_else(|| format!("missing lazy unit `{}`", request.unit_name))
        }
    }

    #[test]
    fn append_only_slots_preserves_references_across_chunk_growth() {
        let slots = AppendOnlySlots::<String>::new();
        let mut refs: Vec<(usize, *const String)> = Vec::new();
        for i in 0..320usize {
            let idx = slots.push(format!("slot-{i}")).unwrap();
            let item = slots.get(idx).unwrap();
            refs.push((idx, item as *const String));
        }
        assert_eq!(slots.len(), 320);
        for (idx, ptr) in refs {
            let current = slots.get(idx).unwrap();
            assert_eq!(current, &format!("slot-{idx}"));
            assert_eq!(current as *const String, ptr);
        }
    }

    #[test]
    fn lazy_call_compiles_once_patches_binding_and_skips_uncalled_branch() {
        let owner = test_owner();
        // `main(branch: i32)`: when `branch == 0` calls `fn:hot`, else `fn:cold`.
        // Types inside eager main: I32=0, Fn((I32)->I32)=1, Fn(()->I32)=2, Bool=3
        let helper_sig_idx = 2;
        let main_unit = make_unit(
            &owner,
            AV_PROFILE,
            "main",
            vec![MirType::I32], // p0 (slot 0)
            MirType::I32,
            vec![
                MirType::Fn(FnSig {
                    params: vec![],
                    result: 0,
                }),
                MirType::Bool,
            ],
            vec![MirType::I32, MirType::Bool, MirType::I32], // slots 1(zero), 2(cond), 3(res)
            vec![MirConst::I32(0)],
            vec![
                ("fn:hot".into(), helper_sig_idx, None),
                ("fn:cold".into(), helper_sig_idx, None),
            ],
            vec![],
            None,
            vec![
                MirBlock {
                    instrs: vec![
                        MirInstr::Const { dst: 1, value: 0 },
                        MirInstr::Bin {
                            op: BinOp::EqI32,
                            dst: 2,
                            lhs: 0,
                            rhs: 1,
                        },
                    ],
                    term: Terminator::Branch {
                        cond: 2,
                        then: 1,
                        else_: 2,
                    },
                },
                MirBlock {
                    instrs: vec![MirInstr::Call {
                        callee: CalleeRef::Import(0),
                        dst: 3,
                        args: vec![],
                    }],
                    term: Terminator::Return { value: 3 },
                },
                MirBlock {
                    instrs: vec![MirInstr::Call {
                        callee: CalleeRef::Import(1),
                        dst: 3,
                        args: vec![],
                    }],
                    term: Terminator::Return { value: 3 },
                },
            ],
        );

        let hot_unit = make_unit(
            &owner,
            AV_PROFILE,
            "hot",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(77)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );
        let cold_unit = make_unit(
            &owner,
            AV_PROFILE,
            "cold",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(99)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );

        let mut map = BTreeMap::new();
        map.insert("hot".into(), LazyCompileOutput::unit(hot_unit));
        map.insert("cold".into(), LazyCompileOutput::unit(cold_unit));
        let hook = Arc::new(MapHook::new(map));

        let snap = ProgramSnapshot::link_lazy(
            vec![main_unit],
            "main",
            1,
            vec![SpanSegments::default()],
            &[],
            None,
            &[],
            &[],
            &[],
            hook.clone(),
        )
        .expect("link_lazy succeeds");

        // Neither hot nor cold has compiled yet.
        assert!(!snap.is_materialized("hot"));
        assert!(!snap.is_materialized("cold"));
        assert_eq!(snap.lazy_compile_count(), 0);

        // Passing 0 runs block 1 -> fn:hot; fn:cold stays untouched.
        let (out1, _) = execute_program_entry_args(
            &snap,
            "main",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[EntryArg::Value(Value::I32(0))],
        );
        assert_eq!(ok_val(out1), Value::I32(77));
        assert!(snap.is_materialized("hot"));
        assert!(!snap.is_materialized("cold"));
        assert_eq!(snap.lazy_compile_count(), 1);
        assert_eq!(hook.calls(), vec!["hot".to_string()]);

        // Re-running must reuse the patched binding with zero new compiles.
        let (out2, _) = execute_program_entry_args(
            &snap,
            "main",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[EntryArg::Value(Value::I32(0))],
        );
        assert_eq!(ok_val(out2), Value::I32(77));
        assert_eq!(snap.lazy_compile_count(), 1);
        assert_eq!(hook.calls(), vec!["hot".to_string()]);
        assert!(!snap.is_materialized("cold"));
    }

    #[test]
    fn lazy_transitive_discovery_compiles_chain_on_demand() {
        let owner = test_owner();
        // main -> fn:step1 -> fn:step2 (step2 is NOT in eager code or initial stubs).
        let sig_ty = 1; // I32=0, Fn(()->I32)=1
        let main_unit = make_unit(
            &owner,
            AV_PROFILE,
            "main",
            vec![],
            MirType::I32,
            vec![MirType::Fn(FnSig {
                params: vec![],
                result: 0,
            })],
            vec![MirType::I32],
            vec![],
            vec![("fn:step1".into(), sig_ty, None)],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Call {
                    callee: CalleeRef::Import(0),
                    dst: 0,
                    args: vec![],
                }],
                term: Terminator::Return { value: 0 },
            }],
        );
        let step1_unit = make_unit(
            &owner,
            AV_PROFILE,
            "step1",
            vec![],
            MirType::I32,
            vec![MirType::Fn(FnSig {
                params: vec![],
                result: 0,
            })],
            vec![MirType::I32, MirType::I32, MirType::I32],
            vec![MirConst::I32(10)],
            vec![("fn:step2".into(), sig_ty, None)],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::Call {
                        callee: CalleeRef::Import(0),
                        dst: 0,
                        args: vec![],
                    },
                    MirInstr::Const { dst: 1, value: 0 },
                    MirInstr::Bin {
                        op: BinOp::AddI32,
                        dst: 2,
                        lhs: 0,
                        rhs: 1,
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
        );
        let step2_unit = make_unit(
            &owner,
            AV_PROFILE,
            "step2",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(32)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );

        let mut map = BTreeMap::new();
        map.insert("step1".into(), LazyCompileOutput::unit(step1_unit));
        map.insert("step2".into(), LazyCompileOutput::unit(step2_unit));
        let hook = Arc::new(MapHook::new(map));

        let snap = ProgramSnapshot::link_lazy(
            vec![main_unit],
            "main",
            1,
            vec![SpanSegments::default()],
            &[],
            None,
            &[],
            &[],
            &[],
            hook.clone(),
        )
        .unwrap();

        let (out, _) = execute_program(&snap, &ExecLimits::default(), &CancelFlag::default());
        assert_eq!(ok_val(out), Value::I32(42));
        assert_eq!(
            snap.materialized_lazy_names(),
            vec!["step1".to_string(), "step2".to_string()]
        );
        assert_eq!(snap.total_code_count(), 3);
    }

    #[test]
    fn lazy_entry_dispatch_preserves_live_global_cells_and_appends_new_globals() {
        let owner = test_owner();
        let mut gmod = MirModule::new(owner.clone());
        let g_i32 = gmod.intern_type(MirType::I32);
        let g0 = MirGlobal {
            name: "eager_counter".into(),
            ty: g_i32,
            mutable: true,
        };
        gmod.globals.push(g0.clone());

        let g1 = MirGlobal {
            name: "lazy_acc".into(),
            ty: g_i32,
            mutable: true,
        };

        let init_unit = make_unit(
            &owner,
            AV_PROFILE,
            "main",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32],
            vec![MirConst::I32(5)],
            vec![],
            vec![g0.clone()],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: 0 },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 0,
                        src: 0,
                    },
                    MirInstr::GlobalGet { dst: 1, global: 0 },
                ],
                term: Terminator::Return { value: 1 },
            }],
        );

        // handler_a reads global 0, writes global 0 + global 1 (newly appended with initial=100).
        let handler_a = make_unit(
            &owner,
            AV_PROFILE,
            "handler_a",
            vec![MirType::I32], // p0 at slot 0
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32, MirType::I32], // slots 1,2,3
            vec![],
            vec![],
            vec![g0.clone(), g1.clone()],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::GlobalGet { dst: 1, global: 0 },
                    MirInstr::Bin {
                        op: BinOp::AddI32,
                        dst: 2,
                        lhs: 1,
                        rhs: 0,
                    },
                    MirInstr::GlobalSet {
                        dst: 3,
                        global: 0,
                        src: 2,
                    },
                    MirInstr::GlobalGet { dst: 1, global: 1 },
                    MirInstr::Bin {
                        op: BinOp::AddI32,
                        dst: 2,
                        lhs: 1,
                        rhs: 2,
                    },
                    MirInstr::GlobalSet {
                        dst: 3,
                        global: 1,
                        src: 2,
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
        );

        // handler_b returns (global[0] + global[1]).
        let handler_b = make_unit(
            &owner,
            AV_PROFILE,
            "handler_b",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32, MirType::I32],
            vec![],
            vec![],
            vec![g0.clone(), g1.clone()],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::GlobalGet { dst: 0, global: 0 },
                    MirInstr::GlobalGet { dst: 1, global: 1 },
                    MirInstr::Bin {
                        op: BinOp::AddI32,
                        dst: 2,
                        lhs: 0,
                        rhs: 1,
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
        );

        let mut map = BTreeMap::new();
        map.insert(
            "handler_a".into(),
            LazyCompileOutput {
                code: handler_a,
                span_map: SpanSegments::default(),
                new_globals: vec![LazyGlobalDef {
                    global: g1.clone(),
                    initial_value: Some(Value::I32(100)),
                }],
                extra_units: vec![],
            },
        );
        map.insert("handler_b".into(), LazyCompileOutput::unit(handler_b));
        let hook = Arc::new(MapHook::new(map));

        let snap = ProgramSnapshot::link_lazy(
            vec![init_unit],
            "main",
            1,
            vec![SpanSegments::default()],
            &[g0],
            Some(&gmod),
            &["main".into()],
            &[],
            &["handler_a".into(), "handler_b".into()],
            hook,
        )
        .unwrap();

        // Dispatch lazy entry handler_a(7): runs init `main` first (global[0]=5), then handler_a:
        // global[0] becomes 5+7=12, global[1] becomes 100+12=112.
        let (out_a, _) = execute_program_entry_args(
            &snap,
            "handler_a",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[EntryArg::Value(Value::I32(7))],
        );
        assert_eq!(ok_val(out_a), Value::I32(112));
        assert_eq!(snap.total_globals_count(), 2);
        assert_eq!(snap.global_cells(), vec![Value::I32(12), Value::I32(112)]);

        // Dispatch lazy entry handler_b: must see global[0]=12 (not re-init'd!) and global[1]=112.
        let (out_b, _) = execute_program_entry_args(
            &snap,
            "handler_b",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );
        assert_eq!(ok_val(out_b), Value::I32(124));
    }

    #[test]
    fn global_transaction_rollback_after_lazy_global_append_preserves_table_integrity() {
        let owner = test_owner();
        let mut gmod = MirModule::new(owner.clone());
        let g_i32 = gmod.intern_type(MirType::I32);
        let g0 = MirGlobal {
            name: "g0".into(),
            ty: g_i32,
            mutable: true,
        };
        gmod.globals.push(g0.clone());
        let g1 = MirGlobal {
            name: "g1".into(),
            ty: g_i32,
            mutable: true,
        };

        let main_unit = make_unit(
            &owner,
            AV_PROFILE,
            "main",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(10)],
            vec![],
            vec![g0.clone()],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::GlobalGet { dst: 0, global: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );

        let appender = make_unit(
            &owner,
            AV_PROFILE,
            "appender",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32],
            vec![MirConst::I32(55)],
            vec![],
            vec![g0.clone(), g1.clone()],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: 0 },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 0,
                        src: 0,
                    },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 1,
                        src: 0,
                    },
                    MirInstr::GlobalGet { dst: 1, global: 1 },
                ],
                term: Terminator::Return { value: 1 },
            }],
        );

        let reader = make_unit(
            &owner,
            AV_PROFILE,
            "reader",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![],
            vec![],
            vec![g0.clone(), g1.clone()],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::GlobalGet { dst: 0, global: 1 }],
                term: Terminator::Return { value: 0 },
            }],
        );

        let mut map = BTreeMap::new();
        map.insert(
            "appender".into(),
            LazyCompileOutput {
                code: appender,
                span_map: SpanSegments::default(),
                new_globals: vec![LazyGlobalDef {
                    global: g1,
                    initial_value: Some(Value::I32(20)),
                }],
                extra_units: vec![],
            },
        );
        map.insert("reader".into(), LazyCompileOutput::unit(reader));
        let hook = Arc::new(MapHook::new(map));

        let snap = ProgramSnapshot::link_lazy(
            vec![main_unit],
            "main",
            1,
            vec![SpanSegments::default()],
            &[g0],
            Some(&gmod),
            &[],
            &[],
            &["appender".into(), "reader".into()],
            hook,
        )
        .unwrap();

        snap.replace_global_cell(0, Value::I32(10)).unwrap();
        let res: Result<(), &str> = snap.with_global_transaction(|| {
            let (out, _) = execute_program_entry_args(
                &snap,
                "appender",
                &ExecLimits::default(),
                &CancelFlag::default(),
                &[],
            );
            assert_eq!(ok_val(out), Value::I32(55));
            Err("simulated trap rollback")
        });
        assert!(res.is_err());

        // Rollback must restore cell #0 to 10 AND reset newly appended cell #1 to its
        // registered default (20), keeping `cells.len() == total_globals_count()`.
        assert_eq!(snap.total_globals_count(), 2);
        assert_eq!(snap.global_cells(), vec![Value::I32(10), Value::I32(20)]);

        let (read_out, _) = execute_program_entry_args(
            &snap,
            "reader",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );
        assert_eq!(ok_val(read_out), Value::I32(20));
    }

    #[test]
    fn lazy_closure_creation_materializes_body_and_checks_env_contract() {
        let owner = OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.to_string(),
            module: "lazy.closures.test".to_string(),
        };
        // Type table of eager `main`:
        // 0: I32
        // 1: Fn(())->I32 (main sig)
        // 2: Closure((I32)->I32) (dst slot type)
        // 3: Fn((I32)->I32) (callee sig)
        let mut m = MirModule::new(owner.clone());
        m.profile = AV_CLOSURES_PROFILE.to_string();
        m.is_unit = true;
        let t_i32 = m.intern_type(MirType::I32);
        let t_main_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let t_clos = m.intern_type(MirType::Closure(FnSig {
            params: vec![t_i32],
            result: t_i32,
        }));
        let t_body_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![t_i32],
            result: t_i32,
        }));
        m.consts = vec![MirConst::I32(30), MirConst::I32(12)];
        m.imports.push(MirImport {
            symbol: "fn:clos_body".into(),
            effect: Effect::Pure,
            sig: t_body_sig,
            env: Some(vec![t_i32]),
        });
        m.funcs.push(MirFunction {
            owner: owner.clone(),
            name: "main".into(),
            sig: t_main_sig,
            slots: vec![
                MirSlot {
                    name: Some("cap".into()),
                    kind: SlotKind::Local,
                    ty: t_i32,
                },
                MirSlot {
                    name: Some("c".into()),
                    kind: SlotKind::Local,
                    ty: t_clos,
                },
                MirSlot {
                    name: Some("arg".into()),
                    kind: SlotKind::Local,
                    ty: t_i32,
                },
                MirSlot {
                    name: Some("res".into()),
                    kind: SlotKind::Local,
                    ty: t_i32,
                },
            ],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: 0 },
                    MirInstr::CreateClosure {
                        dst: 1,
                        callee: CalleeRef::Import(0),
                        captures: vec![CaptureOperand {
                            src: 0,
                            kind: CaptureKind::Clone,
                        }],
                    },
                    MirInstr::Const { dst: 2, value: 1 },
                    MirInstr::CallClosure {
                        dst: 3,
                        closure: 1,
                        args: vec![2],
                    },
                ],
                term: Terminator::Return { value: 3 },
            }],
            entry: 0,
            source_snapshot: 1,
            spans: vec![],
            env: None,
        });
        let main_unit = admit(m, &owner);

        let body_unit = make_unit(
            &owner,
            AV_CLOSURES_PROFILE,
            "clos_body",
            vec![MirType::I32], // p0 = arg at slot 0
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32], // slots 1, 2
            vec![],
            vec![],
            vec![],
            Some(vec![0]), // env = [I32]
            vec![MirBlock {
                instrs: vec![
                    MirInstr::EnvGet { dst: 1, field: 0 },
                    MirInstr::Bin {
                        op: BinOp::AddI32,
                        dst: 2,
                        lhs: 1,
                        rhs: 0,
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
        );

        let mut map = BTreeMap::new();
        map.insert("clos_body".into(), LazyCompileOutput::unit(body_unit));
        let hook = Arc::new(MapHook::new(map));
        let snap = ProgramSnapshot::link_lazy(
            vec![main_unit.clone()],
            "main",
            1,
            vec![SpanSegments::default()],
            &[],
            None,
            &[],
            &[],
            &[],
            hook,
        )
        .unwrap();

        let (out, _) = execute_program(&snap, &ExecLimits::default(), &CancelFlag::default());
        assert_eq!(ok_val(out), Value::I32(42));

        // Env mismatch must fail closed at CreateClosure materialization.
        let bad_body = make_unit(
            &owner,
            AV_CLOSURES_PROFILE,
            "clos_body",
            vec![MirType::I32],
            MirType::I32,
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            None, // missing env contract!
            vec![MirBlock {
                instrs: vec![],
                term: Terminator::Return { value: 0 },
            }],
        );
        let mut bad_map = BTreeMap::new();
        bad_map.insert("clos_body".into(), LazyCompileOutput::unit(bad_body));
        let bad_snap = ProgramSnapshot::link_lazy(
            vec![main_unit],
            "main",
            2,
            vec![SpanSegments::default()],
            &[],
            None,
            &[],
            &[],
            &[],
            Arc::new(MapHook::new(bad_map)),
        )
        .unwrap();
        let (bad_out, _) =
            execute_program(&bad_snap, &ExecLimits::default(), &CancelFlag::default());
        assert!(
            matches!(bad_out, ExecOutcome::Infra(ref msg) if msg.contains("env-contract mismatch")),
            "expected env-contract mismatch Infra, got {bad_out:?}"
        );
    }

    #[test]
    fn lazy_materialization_rejects_foreign_owner_bad_sig_bad_global_and_reentrancy() {
        let owner = test_owner();
        let foreign_owner = OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: "foreign.mod".into(),
        };

        let mut gmod = MirModule::new(owner.clone());
        let g_i32 = gmod.intern_type(MirType::I32);
        let g0 = MirGlobal {
            name: "host_ro".into(),
            ty: g_i32,
            mutable: false,
        };
        gmod.globals.push(g0.clone());

        let caller_sig = 1; // I32=0, Fn(()->I32)=1
        let make_caller = |target: &str| {
            make_unit(
                &owner,
                AV_PROFILE,
                "main",
                vec![],
                MirType::I32,
                vec![MirType::Fn(FnSig {
                    params: vec![],
                    result: 0,
                })],
                vec![MirType::I32],
                vec![],
                vec![(format!("fn:{target}"), caller_sig, None)],
                vec![],
                None,
                vec![MirBlock {
                    instrs: vec![MirInstr::Call {
                        callee: CalleeRef::Import(0),
                        dst: 0,
                        args: vec![],
                    }],
                    term: Terminator::Return { value: 0 },
                }],
            )
        };

        // 1. Foreign owner rejected (B2-C01) and initialized live cell stays untouched.
        let ok_init = make_unit(
            &owner,
            AV_PROFILE,
            "init_ro",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(0)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );
        let foreign_unit = make_unit(
            &foreign_owner,
            AV_PROFILE,
            "target",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(1)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );
        let mut f_map = BTreeMap::new();
        f_map.insert("target".into(), LazyCompileOutput::unit(foreign_unit));
        let snap_f = ProgramSnapshot::link_lazy(
            vec![ok_init, make_caller("target")],
            "main",
            1,
            vec![SpanSegments::default(), SpanSegments::default()],
            &[g0.clone()],
            Some(&gmod),
            &[],
            &[0],
            &[],
            Arc::new(MapHook::new(f_map)),
        )
        .unwrap();
        // Run non-lazy init_ro once so InitState becomes Ready, then populate cell #0 = 7.
        let (init_out, _) = execute_program_entry_args(
            &snap_f,
            "init_ro",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );
        assert_eq!(ok_val(init_out), Value::I32(0));
        snap_f.replace_global_cell(0, Value::I32(7)).unwrap();
        let (out_f, _) = execute_program(&snap_f, &ExecLimits::default(), &CancelFlag::default());
        assert!(matches!(out_f, ExecOutcome::Infra(msg) if msg.contains("owner mismatch")));
        assert_eq!(snap_f.global_cells(), vec![Value::I32(7)]);

        // 2. Signature mismatch rejected
        let wrong_sig_unit = make_unit(
            &owner,
            AV_PROFILE,
            "target",
            vec![MirType::I32],
            MirType::I32,
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![],
                term: Terminator::Return { value: 0 },
            }],
        );
        let mut s_map = BTreeMap::new();
        s_map.insert("target".into(), LazyCompileOutput::unit(wrong_sig_unit));
        let snap_s = ProgramSnapshot::link_lazy(
            vec![make_caller("target")],
            "main",
            1,
            vec![SpanSegments::default()],
            &[],
            None,
            &[],
            &[],
            &[],
            Arc::new(MapHook::new(s_map)),
        )
        .unwrap();
        let (out_s, _) = execute_program(&snap_s, &ExecLimits::default(), &CancelFlag::default());
        assert!(matches!(out_s, ExecOutcome::Infra(msg) if msg.contains("signature mismatch")));

        // 3. host_input write rejected
        let bad_global_unit = make_unit(
            &owner,
            AV_PROFILE,
            "target",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32, MirType::I32],
            vec![MirConst::I32(9)],
            vec![],
            vec![g0.clone()],
            None,
            vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: 0 },
                    MirInstr::GlobalSet {
                        dst: 1,
                        global: 0,
                        src: 0,
                    },
                ],
                term: Terminator::Return { value: 0 },
            }],
        );
        let mut g_map = BTreeMap::new();
        g_map.insert("target".into(), LazyCompileOutput::unit(bad_global_unit));
        let snap_g = ProgramSnapshot::link_lazy(
            vec![make_caller("target")],
            "main",
            1,
            vec![SpanSegments::default()],
            &[g0.clone()],
            Some(&gmod),
            &[],
            &[0],
            &[],
            Arc::new(MapHook::new(g_map)),
        )
        .unwrap();
        let (out_g, _) = execute_program(&snap_g, &ExecLimits::default(), &CancelFlag::default());
        assert!(matches!(out_g, ExecOutcome::Infra(msg) if msg.contains("global.host-input")));

        // 4. Reentrant compile rejected cleanly and clears `in_progress` flag
        #[derive(Debug)]
        struct ReentrantHook {
            snap: Mutex<Option<Arc<ProgramSnapshot>>>,
            attempts: std::sync::atomic::AtomicUsize,
            fallback: LazyCompileOutput,
        }
        impl LazyCompileHook for ReentrantHook {
            fn compile_unit(
                &self,
                request: &LazyCompileRequest<'_>,
            ) -> Result<LazyCompileOutput, String> {
                if self
                    .attempts
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                    == 0
                {
                    let snap = self.snap.lock().unwrap().as_ref().unwrap().clone();
                    snap.resolve_or_compile_entry(request.unit_name)?;
                    unreachable!("reentrant call must fail")
                } else {
                    Ok(self.fallback.clone())
                }
            }
        }
        let fallback_target = make_unit(
            &owner,
            AV_PROFILE,
            "target",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(123)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );
        let r_hook = Arc::new(ReentrantHook {
            snap: Mutex::new(None),
            attempts: std::sync::atomic::AtomicUsize::new(0),
            fallback: LazyCompileOutput::unit(fallback_target),
        });
        let snap_r = Arc::new(
            ProgramSnapshot::link_lazy(
                vec![make_caller("target")],
                "main",
                1,
                vec![SpanSegments::default()],
                &[],
                None,
                &[],
                &[],
                &["target".into()],
                r_hook.clone(),
            )
            .unwrap(),
        );
        *r_hook.snap.lock().unwrap() = Some(snap_r.clone());
        let err = snap_r.resolve_or_compile_entry("target").unwrap_err();
        assert!(err.contains("av.lazy.reentrant"), "unexpected err: {err}");
        // Guard cleared `in_progress` on drop, so a follow-up compile recovers cleanly.
        assert!(snap_r.resolve_or_compile_entry("target").is_ok());
    }

    #[test]
    fn lazy_entry_order_independence() {
        let owner = test_owner();
        let mut gmod = MirModule::new(owner.clone());
        let g_i32 = gmod.intern_type(MirType::I32);
        let g0 = MirGlobal {
            name: "sum".into(),
            ty: g_i32,
            mutable: true,
        };
        gmod.globals.push(g0.clone());

        let make_adder = |name: &str, delta: i32| {
            make_unit(
                &owner,
                AV_PROFILE,
                name,
                vec![],
                MirType::I32,
                vec![],
                vec![MirType::I32, MirType::I32, MirType::I32],
                vec![MirConst::I32(delta)],
                vec![],
                vec![g0.clone()],
                None,
                vec![MirBlock {
                    instrs: vec![
                        MirInstr::GlobalGet { dst: 0, global: 0 },
                        MirInstr::Const { dst: 1, value: 0 },
                        MirInstr::Bin {
                            op: BinOp::AddI32,
                            dst: 2,
                            lhs: 0,
                            rhs: 1,
                        },
                        MirInstr::GlobalSet {
                            dst: 0,
                            global: 0,
                            src: 2,
                        },
                    ],
                    term: Terminator::Return { value: 2 },
                }],
            )
        };

        let root = make_unit(
            &owner,
            AV_PROFILE,
            "main",
            vec![],
            MirType::I32,
            vec![],
            vec![MirType::I32],
            vec![MirConst::I32(0)],
            vec![],
            vec![],
            None,
            vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
                term: Terminator::Return { value: 0 },
            }],
        );

        let build_snap = || {
            let mut map = BTreeMap::new();
            map.insert(
                "add_a".into(),
                LazyCompileOutput::unit(make_adder("add_a", 10)),
            );
            map.insert(
                "add_b".into(),
                LazyCompileOutput::unit(make_adder("add_b", 5)),
            );
            ProgramSnapshot::link_lazy(
                vec![root.clone()],
                "main",
                1,
                vec![SpanSegments::default()],
                &[g0.clone()],
                Some(&gmod),
                &[],
                &[],
                &["add_a".into(), "add_b".into()],
                Arc::new(MapHook::new(map)),
            )
            .unwrap()
        };

        let s1 = build_snap();
        let (r1a, _) = execute_program_entry_args(
            &s1,
            "add_a",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );
        let (r1b, _) = execute_program_entry_args(
            &s1,
            "add_b",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );

        let s2 = build_snap();
        let (r2b, _) = execute_program_entry_args(
            &s2,
            "add_b",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );
        let (r2a, _) = execute_program_entry_args(
            &s2,
            "add_a",
            &ExecLimits::default(),
            &CancelFlag::default(),
            &[],
        );

        assert_eq!(ok_val(r1a), Value::I32(10));
        assert_eq!(ok_val(r1b), Value::I32(15));
        assert_eq!(ok_val(r2b), Value::I32(5));
        assert_eq!(ok_val(r2a), Value::I32(15));
        assert_eq!(s1.global_cells(), s2.global_cells());
    }
}
