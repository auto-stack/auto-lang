//! Function-body lowering: the frozen MIR→CLIF instruction table
//! (contract-decision §2; PLAN-870 extends it over the av.data/1 record
//! subset and the av.owned/1 text/text-record subset — freeze §2/§3).
//! MIR blocks map to pre-created, pre-sealed CLIF blocks (the CFG is
//! static and complete); typed mutable slots map to Cranelift variables
//! (I32 physical for i32/bool/char — bool keeps logical 0/1), (I64,I32)
//! pairs for Str/StrView, aggregate stack slots for records, one I64
//! address variable for record views; the FunctionBuilder bridges to
//! SSA. Arithmetic mirrors the landed checked algorithms exactly:
//! explicit pre-target overflow / divide guards branching to the
//! ExitProcess(70) trap block — a hardware divide never sees a zero or
//! −1 divisor, and a trap on an unexecuted branch stays latent (no
//! constant folding into unconditional failures).
//!
//! PLAN-870 ownership discipline over flat native memory (freeze §2):
//! a dead slot is a zeroed pointer. Entry zeroes every owned-capable
//! own-storage slot; every kill (Move/FieldMove out, Aggregate/FieldSet
//! transfer, Str move-out of a param) zeroes the source; `own_free`
//! treats null as an uncounted no-op. Every exit (Return minus the
//! result slot, and every trap branch) sweeps owned slots by
//! LAST-OWNING-WRITE position descending (record fields in declaration
//! order) — the static image of AV's runtime `min_buffer_id` frame
//! sweep. Scalar-only units emit none of this (their objects stay
//! byte-identical to the pre-870 surface).

use crate::emit::event_symbol;
use crate::layout::{self, RecordLayout};
use ace_av_core::contract::{AV_DATA_PROFILE, AV_OWNED_PROFILE};
use ace_av_core::mir::*;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, BlockArg, FuncRef, InstBuilder, MemFlags, Signature, StackSlot,
    StackSlotData, TrapCode, Value,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{Linkage, Module};
use std::collections::BTreeMap;

/// Which ABI generation this lowering serves (PLAN-891). `Legacy` is the
/// frozen scalar/owned surface — wide slots stay the named rejection they
/// always were. `Typed` is the six-scalar typed-data ABI: wide slots ride
/// integer bit carriers (I64/U64/F64 → I64, F32 → I32, 4/8-byte storage)
/// and checked-arithmetic traps route to the bounded typed trap frame
/// helper instead of exit 70.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowerMode {
    Legacy,
    Typed,
    /// PLAN-961: the numeric source surface — Legacy behavior plus the
    /// numeric carriers (i8/u8/u32/f32 ride I32, i64/u64/f64 ride I64),
    /// typed numeric ops (checked ints, IEEE floats, shift bounds) and the
    /// conversion matrix. Objects for numeric-free programs are identical
    /// to Legacy.
    Numeric,
    /// Numeric units linked with the checked program's scalar global storage.
    Program,
    /// PLAN-1165: the stateful lane — the `Program` value surface with the
    /// cells addressed through a caller-owned instance state root. Every
    /// function's machine frame gains a leading `state: i64`; there is no
    /// module data object for cells. The MIR itself is unchanged (the
    /// state word is a machine-ABI addition only).
    Stateful,
    /// PLAN-1000 F-1000-01 (owner option a): the trap-probe observation
    /// build — the `Numeric` value surface point for point, except trap
    /// branches carry their bounded reason to the typed runtime's
    /// `mn_typed_trap` helper (named trap frames) instead of the frozen
    /// exit-70 block. Probe objects are standalone observation builds:
    /// never cached, never published, never production artifacts — the
    /// production pipeline still lowers `Numeric` and its objects keep
    /// their frozen bytes.
    TrapProbe,
    /// PLAN-947: the console lane — the `Legacy` value surface plus the
    /// console/1 `HostCall` emission. A host call formats its single
    /// argument guest-side (decimal/bool/UTF-8/bytes plus exactly one LF),
    /// enforces the per-call console/1 byte budget, and dispatches to the
    /// shim (`mn_console_write`), which keeps the cumulative run budget
    /// and performs one atomic OS write per call. Non-zero shim status
    /// exits with the console reject code; nothing half-commits.
    Console,
    /// PLAN-1067: the scheduler lane — the `Numeric` value surface (the
    /// scheduler profile is an aggregates superset) plus the SCHED_* task
    /// operations and the console/1 host imports scheduler modules carry.
    Sched,
    /// PLAN-1163 (T-03): the ordinary-language native lane — the `Numeric`
    /// value surface point for point, plus the two facts the ordinary
    /// Auto source form needs that the frozen source lanes never carried:
    /// (a) console/1 `HostCall` emission (the same guest-side formatting +
    /// `mn_console_write` shim the console lane owns), and (b) the
    /// language lowering's `Unit` value (script `fn main()` bodies and
    /// print-intrinsic slots) as a zero-representation token. Everything
    /// else — wide carriers, checked numerics, the data/owned instruction
    /// set — is identical to `Numeric`, so the lane cannot silently widen
    /// the frozen surface.
    Language,
}

impl LowerMode {
    /// The PLAN-961 numeric emission lane (carriers, typed numeric ops,
    /// conversion matrix) — `TrapProbe` mirrors production `Numeric`
    /// semantics exactly. PLAN-1067's scheduler lane is the same value
    /// surface plus the SCHED_* operations.
    pub fn numeric_lane(self) -> bool {
        matches!(
            self,
            LowerMode::Numeric
                | LowerMode::Program
                | LowerMode::TrapProbe
                | LowerMode::Sched
                | LowerMode::Language
                | LowerMode::Stateful
        )
    }

    /// Wide typed carriers (I64/U64/F64 on I64, F32 on I32) are live.
    pub fn wide_carriers(self) -> bool {
        matches!(
            self,
            LowerMode::Typed
                | LowerMode::Numeric
                | LowerMode::Program
                | LowerMode::TrapProbe
                | LowerMode::Sched
                | LowerMode::Language
                | LowerMode::Stateful
        )
    }

    /// Trap branches carry a bounded reason code (typed trap helper), not
    /// the frozen unlabelled exit-70 block.
    pub fn trap_carries_reason(self) -> bool {
        matches!(self, LowerMode::Typed | LowerMode::TrapProbe)
    }

    pub(crate) fn allows_unit_result(self, conv: cranelift_codegen::isa::CallConv) -> bool {
        matches!(self, LowerMode::Language | LowerMode::Stateful)
            || (self == LowerMode::Console && conv == cranelift_codegen::isa::CallConv::SystemV)
    }

    /// The lane admits console/1 host calls (console/1 lane, the scheduler
    /// modules that print from main and from task drivers, and PLAN-1163's
    /// ordinary-language lane where `print` is the shared source surface).
    pub fn allows_host_calls(self) -> bool {
        matches!(
            self,
            LowerMode::Console | LowerMode::Sched | LowerMode::Language
        )
    }

    /// PLAN-1305: `List<u8>` collections primitives are also lowered on
    /// `Numeric` foreign units (`ViewBytes`/`OwnedBytes`).
    pub fn allows_collections(self) -> bool {
        matches!(
            self,
            LowerMode::Stateful | LowerMode::Numeric | LowerMode::Language
        )
    }
}

/// PLAN-1067: the value kind one scheduler callee parameter crosses the
/// spawn thunk as. Owned text is named out of the first cut (the runtime
/// has to materialize into the text runtime's own allocator shape — T-03);
/// i32/bool ride the `SchedVal` payload word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchedArgKind {
    I32,
    Bool,
    /// Owned text: crosses the handoff as a (ptr, len) pair and is
    /// materialized into a fresh owned buffer by the runtime (the receiver
    /// owns and frees it).
    Str,
    /// PLAN-1170 (T-02): a wide integer word (i64/u64) rides the payload
    /// word unchanged — the ordinary-language profile types an `int`
    /// message handler as I64 (tag 3, an additive `mn.sched.runtime/1` tag).
    I64,
}

/// One scheduler callee (a desugared `__task_<Name>` driver or a plain
/// `go` target) as the spawn/go site sees it: the linked symbol and the
/// parameter kinds of its own unit signature.
#[derive(Clone, Debug)]
pub struct SchedCallee {
    pub symbol: String,
    pub params: Vec<SchedArgKind>,
    /// PLAN-1067 review3 T-1067-1: the callee own unit signature, exactly as
    /// its own emission declares it. The spawn thunk must declare the SAME
    /// signature (return shape included) — declaring `returns: []` collided
    /// with an existing declaration whenever the unit also called the callee
    /// directly, and the build failed with an internal lowering error.
    pub sig: Signature,
    /// The callee returns owned text: the thunk frees the discarded result so
    /// a `go f()` that produces text leaks nothing (the drain audit would
    /// otherwise report it).
    pub result_text: bool,
}

/// The lane-level callee table, indexed by the MIR function index the
/// SCHED_SPAWN/SCHED_GO instruction carries (indices stay program-scoped;
/// the per-function unit split never rewrites them).
#[derive(Clone, Debug, Default)]
pub struct SchedCtx {
    pub callees: Vec<SchedCallee>,
    pub report_spans: bool,
}

/// Emit the single function of `unit` into `ctx.func`, declaring callees
/// in `om`. The caller owns `ctx` and performs `define_function` after
/// this returns. Errors are backend-lowering messages (wrapped by the
/// caller as `mn.backend.lowering`).
#[allow(clippy::too_many_arguments)]
pub fn emit_function(
    unit: &MirModule,
    om: &mut cranelift_object::ObjectModule,
    fid: cranelift_module::FuncId,
    import_ids: &[cranelift_module::FuncId],
    trace_ids: &[(String, cranelift_module::FuncId)],
    exit_id: cranelift_module::FuncId,
    ctx: &mut cranelift_codegen::Context,
    mode: LowerMode,
    console_write: Option<cranelift_module::FuncId>,
    conv: cranelift_codegen::isa::CallConv,
    sched: Option<&SchedCtx>,
) -> Result<(), String> {
    emit_function_with(
        unit,
        om,
        fid,
        &import_ids.iter().copied().map(Some).collect::<Vec<_>>(),
        trace_ids,
        exit_id,
        ctx,
        mode,
        console_write,
        conv,
        sched,
        false,
    )
}

/// `emit_function` for one unit of a program that carries language-error
/// edges (PLAN-1170 T-03, D-1170-04): `lang_err` admits the failure-value
/// propagation on the ordinary-language route; `false` is the frozen
/// emission, byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn emit_function_with(
    unit: &MirModule,
    om: &mut cranelift_object::ObjectModule,
    _fid: cranelift_module::FuncId,
    import_ids: &[Option<cranelift_module::FuncId>],
    trace_ids: &[(String, cranelift_module::FuncId)],
    exit_id: cranelift_module::FuncId,
    ctx: &mut cranelift_codegen::Context,
    mode: LowerMode,
    console_write: Option<cranelift_module::FuncId>,
    conv: cranelift_codegen::isa::CallConv,
    // PLAN-1067: the scheduler lane's program-scoped callee table (the
    // SCHED_SPAWN/SCHED_GO driver symbols + their parameter kinds); `None`
    // on every other lane — SCHED_* stays the named rejection there.
    sched: Option<&SchedCtx>,
    // PLAN-1170 T-03 (D-1170-04): the PROGRAM carries language-error edges
    // and this is the ordinary-language route — the unit then propagates a
    // failure through the link's language-error record (checked at every
    // return) and implements `Invoke` / `Raise` / `LangFail`. `false` is the
    // frozen emission, byte for byte.
    lang_err: bool,
) -> Result<(), String> {
    let f = &unit.funcs[0];
    // PLAN-1190 (D-1174-01): the state-root lane's catchable form. A unit
    // with error edges routes every failure of an `Invoke`-guarded block to
    // that `Invoke`'s unwind edge instead of the frame's status exit.
    let catchable = lang_err && mode == LowerMode::Stateful;
    let lang_err = lang_err && mode == LowerMode::Language;

    let mut fb_ctx = FunctionBuilderContext::new();
    let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);

    // Block creation order: the MIR entry block FIRST (it becomes the
    // cranelift function entry and receives the signature params), the
    // rest in MIR order.
    let n_blocks = f.blocks.len();
    let mut order: Vec<usize> = Vec::with_capacity(n_blocks);
    order.push(f.entry as usize);
    for i in 0..n_blocks {
        if i != f.entry as usize {
            order.push(i);
        }
    }
    let mut blocks: Vec<Option<cranelift_codegen::ir::Block>> =
        (0..n_blocks).map(|_| None).collect();
    for i in &order {
        blocks[*i] = Some(fb.create_block());
    }
    let blocks: Vec<cranelift_codegen::ir::Block> =
        blocks.into_iter().map(|b| b.expect("created")).collect();

    // Predecessor counts from the MIR CFG (a Branch with both arms on the
    // same block counts once — emit_term normalizes it to a Jump). Blocks
    // are sealed LAZILY: sealing asserts that no further predecessor will
    // be declared, so a target is sealed exactly when its last predecessor
    // terminator has been emitted (back edges stay unsealed until the
    // latch, which is the deferred-use case the SSA builder supports).
    let mut remaining: Vec<u32> = vec![0; n_blocks];
    for b in &f.blocks {
        match &b.term {
            Terminator::Jump { target } => remaining[*target as usize] += 1,
            Terminator::Branch { then, else_, .. } => {
                remaining[*then as usize] += 1;
                if else_ != then {
                    remaining[*else_ as usize] += 1;
                }
            }
            // PLAN-1170 T-03: an error edge is ordinary control flow (a
            // Branch with both arms on one block counts once, as below).
            Terminator::Invoke { normal, unwind, .. } => {
                remaining[*normal as usize] += 1;
                if unwind != normal {
                    remaining[*unwind as usize] += 1;
                }
                // PLAN-1190: on the stateful lane the guarded block's catch
                // exit is one more predecessor of the unwind edge.
                if catchable {
                    remaining[*unwind as usize] += 1;
                }
            }
            Terminator::Raise { target, .. } => remaining[*target as usize] += 1,
            Terminator::Return { .. } | Terminator::LangFail { .. } => {}
        }
    }
    let mut sealed = vec![false; n_blocks];

    // ---- slot representation plan (PLAN-870 freeze §2) ------------------
    let owned_domain = unit.profile == AV_OWNED_PROFILE;
    // PLAN-1190: when a function holds many `Str`/`StrView` locals (e.g. a
    // wide tree literal in `filetree.at`), backing them with SSA `Variable`s
    // makes `status_fail`'s exit sweep thread V×P phi edges across every
    // checked call site. Spill large frames' text pairs to 16-byte stack slots
    // instead so IR growth stays O(V + P).
    let use_pair_stack_slots = f
        .slots
        .iter()
        .filter(|s| matches!(unit.types.get(s.ty as usize), Some(MirType::Str | MirType::StrView)))
        .count()
        > 32;
    let mut layouts: BTreeMap<u32, RecordLayout> = BTreeMap::new();
    let mut str_paths: BTreeMap<u32, Vec<Vec<u16>>> = BTreeMap::new();
    let mut reps: Vec<SlotRep> = Vec::with_capacity(f.slots.len());
    for (si, s) in f.slots.iter().enumerate() {
        let rep = match unit.types.get(s.ty as usize) {
            Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char) => {
                SlotRep::Scalar(fb.declare_var(types::I32))
            }
            // PLAN-961: narrow integers ride the I32 carrier in Numeric
            // mode (sign/zero-extended by construction — every op maintains
            // the invariant); the frozen Legacy surface keeps its rejection.
            Some(MirType::I8 | MirType::U8 | MirType::U32) if mode.numeric_lane() => {
                SlotRep::Wide(fb.declare_var(types::I32))
            }
            Some(MirType::I8 | MirType::U8 | MirType::U32) => {
                return Err(format!(
                    "narrow numeric slot type {} is outside the frozen legacy mn surface",
                    s.ty
                ))
            }
            Some(MirType::Str) | Some(MirType::StrView) => {
                if use_pair_stack_slots {
                    let ss = fb.create_sized_stack_slot(StackSlotData::new(
                        cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                        16,
                        3,
                    ));
                    SlotRep::PairSlot(ss)
                } else {
                    SlotRep::Pair {
                        ptr: fb.declare_var(types::I64),
                        len: fb.declare_var(types::I32),
                    }
                }
            }
            Some(MirType::Record(r)) => {
                let l = layout::record_layout(unit, s.ty, r, &mut layouts)
                    .map_err(|e| format!("slot {si}: {e:?}"))?;
                let paths =
                    layout::str_field_paths(unit, s.ty).map_err(|e| format!("slot {si}: {e:?}"))?;
                str_paths.insert(s.ty, paths);
                if s.kind == SlotKind::Param && owned_domain {
                    // Owned-domain record param: the CALLER's memory,
                    // addressed through the incoming pointer (write-through
                    // + zero-through discipline, freeze §3).
                    SlotRep::Agg {
                        size: l.size,
                        slot: None,
                        incoming: Some(fb.declare_var(types::I64)),
                    }
                } else {
                    // Own storage: locals, temps, and data-domain params
                    // (the latter entry-copy into the private slot).
                    let ss = fb.create_sized_stack_slot(StackSlotData::new(
                        cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                        l.size.max(1) as u32,
                        l.align_log2 as u8,
                    ));
                    SlotRep::Agg {
                        size: l.size,
                        slot: Some(ss),
                        incoming: None,
                    }
                }
            }
            Some(MirType::RecordView(_)) => SlotRep::View(fb.declare_var(types::I64)),
            Some(MirType::MutRef) => SlotRep::Token,
            // PLAN-1163 (T-03): the language lane's Unit value is a
            // zero-representation token (script `fn main()` results and the
            // print intrinsics' call slots). No instruction may READ a
            // Unit slot — verify already forces every consumer to be
            // unit-typed; the token simply carries no machine value.
            Some(MirType::Unit) if mode.allows_unit_result(conv) || mode.wide_carriers() => {
                SlotRep::Token
            }
            // PLAN-891 typed carriers: I64/U64/F64 ride I64, F32 rides
            // I32 (low 32 bits, 4-byte storage). Logical kinds stay
            // distinct in admission/fingerprints; the carrier is machine
            // representation only.
            Some(MirType::I64) | Some(MirType::U64) | Some(MirType::F64)
                if mode.wide_carriers() =>
            {
                SlotRep::Wide(fb.declare_var(types::I64))
            }
            Some(MirType::F32) if mode.wide_carriers() => {
                SlotRep::Wide(fb.declare_var(types::I32))
            }
            // PLAN-1167 T-01b1: a list value is the collections runtime's
            // `Cell { bits, owned }` image (16 bytes), so `mn_coll_*` can take
            // its address; the root cell uses the same 16-byte image.
            Some(MirType::List(_))
            | Some(MirType::Array(_))
            | Some(MirType::Variant(_))
            | Some(MirType::Place(_))
            | Some(MirType::Dyn)
            | Some(MirType::Object { .. })
            | Some(MirType::ExternHandle(_))
            | Some(MirType::Closure(_))
                if mode.wide_carriers() =>
            {
                let ss = fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    16,
                    3,
                ));
                SlotRep::Agg {
                    size: 16,
                    slot: Some(ss),
                    incoming: None,
                }
            }
            // PLAN-1097 T-03b（D-1097-18）: a `Nil` value on the wide-carrier
            // lane is the zero Cell (the dynamic lane's zero word) — the
            // entry placeholder a `Dyn`-typed local is initialized with.
            Some(MirType::Nil) if mode.wide_carriers() => {
                let ss = fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    16,
                    3,
                ));
                SlotRep::Agg {
                    size: 16,
                    slot: Some(ss),
                    incoming: None,
                }
            }
            // A list/place slot in the scalar-only lane stays a named
            // rejection (PLAN-1167 admits it only where wide carriers exist).
            // PLAN-1355: fixed-length arrays are rejected at native
            // admission (PLAN-1357 lowers them); reject here too as defense
            // in depth.
            Some(MirType::Array(_)) => {
                return Err(format!(
                    "fixed-length array slot type {} is not lowered by the native backend yet",
                    s.ty
                ))
            }
            Some(
                MirType::List(_)
                | MirType::Place(_)
                | MirType::Dyn
                | MirType::Object { .. }
                | MirType::ExternHandle(_),
            ) => {
                return Err(format!(
                    "slot {si} type {} (list/place/dyn/object) needs the wide-carrier lane",
                    s.ty
                ))
            }
            Some(
                MirType::I64
                | MirType::U64
                | MirType::F32
                | MirType::F64
                | MirType::Fn(_)
                | MirType::Variant(_)
                | MirType::Closure(_)
                // PLAN-862's entry-unit Unit type (av.entry-unit/1) is a
                // fourth profile's value — a named rejection keeps mn's
                // admitted set frozen at the three shared profiles.
                | MirType::Unit
                // PLAN-1167: Object slots are the collections OBJECT image.
            // PLAN-964: Nil is a zero-width null value; Object is the
                // shared object cell — both outside the mn data/owned
                // surface (the instruction gate below already rejects the
                // object opcodes; these arms keep the type match total).
                // Named rejection: the dynamic/object face is called out so
                // consumers can tell it from the scalar/container faces.
                | MirType::Nil
                | MirType::Object { .. },
            ) => {
                // PLAN-964: the dynamic/object faces are called out BY NAME
                // so consumers can tell them from the scalar/container faces.
                if matches!(
                    unit.types.get(s.ty as usize),
                    Some(MirType::Dyn | MirType::Nil | MirType::Object { .. })
                ) {
                    return Err(format!(
                        "object/dynamic slot type {} is outside the mn data/owned surface",
                        s.ty
                    ));
                }
                return Err(format!(
                    "slot {si} type {} ({:?}) is outside the mn data/owned surface",
                    s.ty,
                    unit.types.get(s.ty as usize)
                ))
            }
            None => return Err(format!("slot {si} type {} is missing", s.ty)),
        };
        reps.push(rep);
    }

    // The sweep set: slots that may own buffers at an exit, ordered by
    // last-owning-write position DESC (ties by slot id DESC) — the static
    // image of AV's descending `min_buffer_id` frame sweep.
    let sweep = sweep_order(unit, f, &str_paths, owned_domain);

    let mut fx = FnLowerer {
        state: None,
        fb: &mut fb,
        om,
        unit,
        exit_id,
        mode,
        conv,
        reps,
        layouts,
        str_paths,
        sweep,
        sweep_live: false,
        out_agg: None,
        import_refs: BTreeMap::new(),
        trace_refs: BTreeMap::new(),
        rt_refs: BTreeMap::new(),
        typed_refs: BTreeMap::new(),
        fmod_refs: BTreeMap::new(),
        platform_refs: BTreeMap::new(),
        slots: &f.slots,
        lit_ids: BTreeMap::new(),
        dyn_rec_to_obj: BTreeMap::new(),
        dyn_list_to_dyn_list: BTreeMap::new(),
        outlen_slot: None,
        trap_block: None,
        status_fail: None,
        status_channel: false,
        suspend_exit: None,
        call_suspends: false,
        type_descriptors: None,
        json_words: None,
        json_table: None,
        typed_trap_block: None,
        console_write: None,
        console_scratch: None,
        console_reject_block: None,
        sched_ctx: sched,
        sched_span: None,
        sched_refs: BTreeMap::new(),
        sched_callee_refs: BTreeMap::new(),
        lang_err,
        catchable,
        catch_exit: None,
        catch_exits: Vec::new(),
        catch_msgs: Vec::new(),
        lang_error_ref: None,
        lang_sweep_block: None,
        lang_zero_block: None,
        lang_invoke_result: None,
        emitted_cb_tramps: Vec::new(),
        blocks,
    };
    fx.sweep_live = !fx.sweep.is_empty();
    fx.console_write = console_write.map(|id| fx.om.declare_func_in_func(id, fx.fb.func));
    let _ = AV_DATA_PROFILE; // profile intent documented above; admission lives in emit.rs

    // Function refs for imports.
    for (i, id) in import_ids.iter().enumerate() {
        if let Some(id) = id {
            let r = fx.om.declare_func_in_func(*id, fx.fb.func);
            fx.import_refs.insert(i as u32, r);
        }
    }
    for (sym, id) in trace_ids {
        let r = fx.om.declare_func_in_func(*id, fx.fb.func);
        fx.trace_refs.insert(sym.clone(), r);
    }

    // Entry block: signature params in order define the param slots
    // (verify guarantees param slots come first, in signature order). A
    // block with no remaining predecessors (the common entry shape) seals
    // right away; a looped entry stays open until its latch emits.
    let entry_block = fx.blocks[f.entry as usize];
    fx.fb.switch_to_block(entry_block);
    fx.fb.append_block_params_for_function_params(entry_block);
    let n_params = fx.fb.func.signature.params.len();
    let params: Vec<_> = (0..n_params)
        .map(|i| fx.fb.block_params(entry_block)[i])
        .collect();
    // PLAN-1165: the stateful lane's leading `state` word is not a MIR
    // slot; every MIR parameter starts one machine parameter later.
    if fx.mode == LowerMode::Stateful {
        fx.state = Some(params[0]);
        fx.status_channel = crate::emit::stateful_carries_status(&fx.unit, f.sig);
    }
    {
        // Entry zeroing FIRST (freeze §2): every own-storage owned-capable
        // slot starts as a zeroed pointer; machine params then overwrite
        // the param slots. Scalar-only units emit nothing here.
        fx.emit_entry_zeroing()?;
        if (fx.mode == LowerMode::Numeric || fx.mode == LowerMode::Language)
            && f.name == "d_main"
            && (unit.types.iter().any(|t| {
                matches!(
                    t,
                    MirType::ExternHandle(_) | MirType::Variant(_) | MirType::Closure(_)
                )
            }) || unit.funcs.iter().any(|uf| {
                uf.blocks.iter().any(|b| {
                    b.instrs.iter().any(|ins| {
                        matches!(
                            ins,
                            MirInstr::ListNew { .. }
                                | MirInstr::ListLen { .. }
                                | MirInstr::ListCap { .. }
                                | MirInstr::ListGet { .. }
                                | MirInstr::ListPush { .. }
                                | MirInstr::ListInsert { .. }
                                | MirInstr::ListSet { .. }
                                | MirInstr::ListRemove { .. }
                                | MirInstr::VariantPack { .. }
                                | MirInstr::VariantSwitch { .. }
                                | MirInstr::VariantDisc { .. }
                                | MirInstr::VariantGuard { .. }
                                | MirInstr::VariantProject { .. }
                                | MirInstr::CreateClosure { .. }
                        ) || matches!(ins, MirInstr::ForeignCall { declaration, .. } if declaration.resource().is_some_and(|r| {
                            fn has_arr(d: &ace_foreign_contract::resource::CStructDef) -> bool {
                                d.fields.iter().any(|(_, t)| match t {
                                    ace_foreign_contract::resource::CFieldType::Array { .. } => true,
                                    ace_foreign_contract::resource::CFieldType::Struct(s) => has_arr(s),
                                    _ => false,
                                })
                            }
                            r.typed_handles
                                || r.general_callbacks
                                || r.structured_error.is_some()
                                || r.typed_slices
                                || r.async_completion
                                || r.params.iter().any(|p| match p {
                                    ace_foreign_contract::ResKind::ViewBytes => true,
                                    ace_foreign_contract::ResKind::RecVal(d)
                                    | ace_foreign_contract::ResKind::RecPtr { def: d, .. } => has_arr(d),
                                    _ => false,
                                }) || matches!(
                                    &r.form,
                                    ace_foreign_contract::ResourceForm::Pure {
                                        ret: ace_foreign_contract::ResOut::OwnedBytes
                                    } | ace_foreign_contract::ResourceForm::Fallible {
                                        out: Some(ace_foreign_contract::ResOut::OwnedBytes),
                                        ..
                                    }
                                ) || matches!(
                                    &r.form,
                                    ace_foreign_contract::ResourceForm::Pure {
                                        ret: ace_foreign_contract::ResOut::RecVal(d)
                                    } | ace_foreign_contract::ResourceForm::Fallible {
                                        out: Some(ace_foreign_contract::ResOut::RecVal(d)),
                                        ..
                                    } if has_arr(d)
                                )
                        }))
                    })
                })
            }))
        {
            let zero64 = fx.fb.ins().iconst(types::I64, 0);
            let st = fx.coll_i32_call(
                "mn_coll_init_hosted",
                &[types::I64, types::I64],
                &[zero64, zero64],
            )?;
            fx.negative_guard(st)?;
        }
        let mut pi = usize::from(fx.mode == LowerMode::Stateful);
        for (si, s) in f.slots.iter().enumerate() {
            if s.kind != SlotKind::Param {
                continue;
            }
            match fx.reps[si] {
                SlotRep::Scalar(v) => {
                    let pv = params[pi];
                    pi += 1;
                    fx.fb.def_var(v, pv);
                }
                SlotRep::Wide(v) => {
                    let pv = params[pi];
                    pi += 1;
                    fx.fb.def_var(v, pv);
                }
                SlotRep::Pair { ptr, len } => {
                    let p0 = params[pi];
                    let p1 = params[pi + 1];
                    pi += 2;
                    fx.fb.def_var(ptr, p0);
                    fx.fb.def_var(len, p1);
                }
                SlotRep::PairSlot(ss) => {
                    let p0 = params[pi];
                    let p1 = params[pi + 1];
                    pi += 2;
                    fx.fb.ins().stack_store(p0, ss, 0);
                    fx.fb.ins().stack_store(p1, ss, 8);
                }
                SlotRep::Agg {
                    incoming: Some(v), ..
                } => {
                    let pv = params[pi];
                    pi += 1;
                    fx.fb.def_var(v, pv);
                }
                SlotRep::Agg { size, slot, .. } => {
                    let pv = params[pi];
                    pi += 1;
                    let ss = slot.expect("own-storage aggregate has a stack slot");
                    let dst = fx.fb.ins().stack_addr(types::I64, ss, 0);
                    let ty = s.ty;
                    // PLAN-1167 T-03 / PLAN-1190: a list/variant/dyn/object
                    // param carries the borrowed collections handle; the
                    // callee's cell image aliases it with `owned = 0`
                    // (no cross-unit free).
                    if matches!(
                        fx.mir_type(ty)?,
                        MirType::List(_)
                            | MirType::Variant(_)
                            | MirType::Dyn
                            | MirType::Object { .. }
                            | MirType::ExternHandle(_)
                            | MirType::Closure(_)
                    ) {
                        if fx.mode == LowerMode::Stateful {
                            let r = fx.coll_i32_call(
                                "mn_coll_retain_handle",
                                &[types::I64, types::I64],
                                &[dst, pv],
                            )?;
                            fx.negative_guard_reason(r, 24)?;
                        } else {
                            let flags = MemFlags::new();
                            fx.fb.ins().store(flags, pv, dst, 0);
                            let zero = fx.fb.ins().iconst(types::I64, 0);
                            fx.fb.ins().store(flags, zero, dst, 8);
                        }
                    } else {
                        // Data domain: the param gets a PRIVATE copy of the
                        // caller's aggregate (AV shares params into callee
                        // frame slots — callee writes stay private).
                        fx.copy_agg_bytes(dst, pv, size, ty);
                    }
                }
                SlotRep::View(v) => {
                    let pv = params[pi];
                    pi += 1;
                    fx.fb.def_var(v, pv);
                }
                SlotRep::Token => {}
            }
        }
        // The trailing hidden out-aggregate parameter (record result).
        if pi < params.len() {
            fx.out_agg = Some(params[pi]);
        }
    }

    // Body: blocks in MIR order; seal a block only when ALL its
    // predecessors have declared their edges — a block still expecting a
    // back edge (a loop header whose latch emits later) stays UNSEALED
    // while being filled; the SSA builder resolves its uses at seal time.
    // The prologue left us ON the entry block (params bound, zeroing
    // emitted) — re-switching to a block that is already current but
    // unfilled trips the frontend's fill discipline once the entry block
    // carries instructions (owned zeroing). Blocks are emitted in MIR
    // order with the entry first.
    debug_assert_eq!(
        f.entry, 0,
        "the delivered adapter emits entry-first functions"
    );
    let mut on_entry = true;
    // Inlined state handlers can have hundreds of early returns. Scalar
    // results never participate in the ownership sweep, so all these paths
    // have exactly the same cleanup. Keep transferring results (e.g. Str)
    // on their existing paths, which must exclude the returned slot.
    let mut scalar_exit = None;
    let share_scalar_exit = mode == LowerMode::Stateful
        && fx.sweep_live
        && f.blocks
            .iter()
            .filter(|b| matches!(b.term, Terminator::Return { .. }))
            .nth(1)
            .is_some();
    let report_spans = fx.sched_ctx.is_some_and(|ctx| ctx.report_spans);
    let mut spans = f.spans.iter().peekable();
    let mut flat = 0;
    for (bi, b) in f.blocks.iter().enumerate() {
        if !sealed[bi] && remaining[bi] == 0 {
            fx.fb.seal_block(fx.blocks[bi]);
            sealed[bi] = true;
        }
        if on_entry && bi == f.entry as usize {
            on_entry = false; // keep filling the entry block
        } else {
            fx.fb.switch_to_block(fx.blocks[bi]);
        }
        // PLAN-1190: an `Invoke`-guarded block catches its own failures.
        if fx.catchable {
            if let Terminator::Invoke { unwind, message, .. } = b.term {
                if let Some(last) = b.instrs.last() {
                    if matches!(
                        last,
                        MirInstr::Call { .. }
                            | MirInstr::CallClosure { .. }
                            | MirInstr::ListGet { .. }
                            | MirInstr::ListPlace { .. }
                            | MirInstr::ForeignCall { .. }
                            | MirInstr::HttpCall { .. }
                            | MirInstr::SchedAwait { .. }
                    ) {
                        let block = fx.fb.create_block();
                        fx.fb.append_block_param(block, types::I32);
                        fx.catch_exit = Some(CatchExit {
                            block,
                            unwind,
                            message,
                            result: None,
                        });
                    }
                }
            }
        }
        for instr in &b.instrs {
            if report_spans {
                fx.sched_span = if spans.peek().is_some_and(|entry| entry.0 == flat) {
                    spans.next().map(|entry| entry.1)
                } else {
                    None
                };
                flat += 1;
            }
            fx.emit_instr(instr)
                .map_err(|e| format!("`{}`: {e}", f.name))?;
            // PLAN-1170 T-03: with no `Invoke` guarding this block, a call
            // that failed leaves the frame at once (the frame's own
            // pending-failure exit; the record stays set for the caller).
            if fx.lang_err
                && !matches!(b.term, Terminator::Invoke { .. })
                && matches!(instr, MirInstr::Call { .. })
            {
                let set = fx
                    .lang_error_set()
                    .map_err(|e| format!("`{}`: {e}", f.name))?;
                let raise = fx.lang_sweep_return_block();
                let next = fx.fb.create_block();
                fx.fb.ins().brif(set, raise, &[], next, &[]);
                // Its one predecessor is declared — seal now (a block sealed
                // late would not see a value defined through another path).
                fx.fb.seal_block(next);
                fx.fb.switch_to_block(next);
            }
        }
        // PLAN-1170 T-03: the result slot an `Invoke` zeroes on its
        // exceptional edge (`MirBlock::invoke_result_slot` is av-core-
        // private).
        fx.lang_invoke_result = match (&b.term, b.instrs.last()) {
            (Terminator::Invoke { .. }, Some(last)) => match last {
                MirInstr::Call { dst, .. }
                | MirInstr::CallClosure { dst, .. }
                | MirInstr::ListGet { dst, .. }
                | MirInstr::ListPlace { dst, .. }
                | MirInstr::ObjectGet { dst, .. }
                | MirInstr::ForeignCall { dst, .. }
                | MirInstr::HttpCall { dst, .. }
                | MirInstr::SchedAwait { dst, .. } => Some(*dst),
                _ => None,
            },
            _ => None,
        };
        if let Some(exit) = fx.catch_exit.as_mut() {
            exit.result = fx.lang_invoke_result;
        }
        if let Some(exit) = fx.catch_exit.take() {
            fx.catch_exits.push(exit);
        }
        if fx.lang_err {
            if let (Terminator::Invoke { .. }, Some(last)) = (&b.term, b.instrs.last()) {
                if matches!(
                    last,
                    MirInstr::ListGet { .. }
                        | MirInstr::ListPlace { .. }
                        | MirInstr::ForeignCall { .. }
                        | MirInstr::HttpCall { .. }
                        | MirInstr::SchedAwait { .. }
                ) {
                    return Err(format!(
                        "`{}`: mn.invoke: a guarded {} on the generic language route keeps its named trap; the catchable form is admitted on the collections lane",
                        f.name,
                        match last {
                            MirInstr::ListGet { .. } => "list read",
                            MirInstr::ListPlace { .. } => "list place",
                            MirInstr::ForeignCall { .. } => "foreign call",
                            MirInstr::HttpCall { .. } => "http call",
                            _ => "scheduler await",
                        }
                    ));
                }
            }
        }
        if share_scalar_exit {
            if let Terminator::Return { value } = b.term {
                let ty = fx.mir_type(fx.slot_ty(value))?;
                if matches!(ty, MirType::I32 | MirType::Bool | MirType::Char) {
                    let exit = *scalar_exit.get_or_insert_with(|| {
                        let block = fx.fb.create_block();
                        fx.fb.append_block_param(block, types::I32);
                        block
                    });
                    let result = fx.fb.use_var(fx.v_scalar(value)?);
                    fx.fb.ins().jump(exit, &[result.into()]);
                    // Return has no MIR successor to seal.
                    continue;
                }
            }
        }
        fx.emit_term(&b.term)
            .map_err(|e| format!("`{}`: {e}", f.name))?;
        // The emitted terminator declared predecessors on its targets.
        let touch = |fx: &mut FnLowerer, t: u32, sealed: &mut Vec<bool>, remaining: &mut [u32]| {
            let ti = t as usize;
            remaining[ti] -= 1;
            if remaining[ti] == 0 && !sealed[ti] {
                fx.fb.seal_block(fx.blocks[ti]);
                sealed[ti] = true;
            }
        };
        match &b.term {
            Terminator::Jump { target } => {
                touch(&mut fx, *target, &mut sealed, &mut remaining);
            }
            Terminator::Branch { then, else_, .. } => {
                touch(&mut fx, *then, &mut sealed, &mut remaining);
                if else_ != then {
                    touch(&mut fx, *else_, &mut sealed, &mut remaining);
                }
            }
            Terminator::Invoke { normal, unwind, .. } => {
                touch(&mut fx, *normal, &mut sealed, &mut remaining);
                if unwind != normal {
                    touch(&mut fx, *unwind, &mut sealed, &mut remaining);
                }
            }
            Terminator::Raise { target, .. } => {
                touch(&mut fx, *target, &mut sealed, &mut remaining);
            }
            Terminator::Return { .. } | Terminator::LangFail { .. } => {}
        }
    }
    // PLAN-1190: each guarded block's catch exit, once every block is
    // lowered (a block in progress cannot be switched away from).
    while let Some(exit) = fx.catch_exits.pop() {
        fx.fill_catch_exit(exit)
            .map_err(|e| format!("`{}`: {e}", f.name))?;
    }
    // Defensive: every block's predecessors are declared by now (all
    // blocks were emitted) — seal anything left (a block no terminator
    // targets and that was skipped, e.g. the entry when it has no preds).
    for bi in 0..n_blocks {
        if !sealed[bi] {
            fx.fb.seal_block(fx.blocks[bi]);
        }
    }

    if let Some(exit) = scalar_exit {
        fx.fb.switch_to_block(exit);
        fx.fb.seal_block(exit);
        let result = fx.fb.block_params(exit)[0];
        fx.emit_exit_sweep(None)
            .map_err(|e| format!("{}: scalar return sweep: {e}", f.name))?;
        fx.ret(&[result]);
    }
    // Trap block (only when some guard referenced it): the all-exit sweep
    // already ran at each trap BRANCH site (freeze §2); the block itself
    // is ExitProcess(70) followed by an unreachable trap.
    // PLAN-1165 B-3: the stateful failure exit — return `(status, zero…)`.
    if let Some(block) = fx.status_fail.take() {
        fx.fb.switch_to_block(block);
        fx.fb.seal_block(block);
        // PLAN-1167 D-1167-03: the single failure sweep lives here.
        fx.emit_exit_sweep(None)
            .map_err(|e| format!("{}: failure sweep: {e}", f.name))?;
        let status = fx.fb.block_params(block)[0];
        // A status-carrying frame leads with the word; a text leaf's
        // `(ptr, len)` frame reports the same word as a negative length.
        let mut rets = if fx.status_channel {
            vec![status]
        } else {
            Vec::new()
        };
        let skip = usize::from(fx.status_channel);
        let widths: Vec<_> = fx
            .fb
            .func
            .signature
            .returns
            .iter()
            .skip(skip)
            .map(|r| r.value_type)
            .collect();
        for ty in widths {
            if !fx.status_channel && ty == types::I32 {
                rets.push(status);
                continue;
            }
            let zero = match ty {
                types::F32 => fx.fb.ins().f32const(0.0),
                types::F64 => fx.fb.ins().f64const(0.0),
                other => fx.fb.ins().iconst(other, 0),
            };
            rets.push(zero);
        }
        fx.fb.ins().return_(&rets);
    }
    // PLAN-1172: the zero-value exit of a suspended frame that carries no
    // status word.
    fx.finalize_suspend_exit(f)?;
    // PLAN-1170 T-03: the pending-failure exit. A frame whose error record
    // is set at a `Return` releases its own buffers here (AV's callee-frame
    // pop) and answers zero values; a `LangFail` already swept (minus its
    // message) and jumps straight to the zero return.
    if let Some(block) = fx.lang_sweep_block.take() {
        fx.fb.switch_to_block(block);
        fx.fb.seal_block(block);
        fx.emit_exit_sweep(None)
            .map_err(|e| format!("{}: failure sweep: {e}", f.name))?;
        let zero = fx.lang_zero_return_block();
        fx.fb.ins().jump(zero, &[]);
    }
    if let Some(block) = fx.lang_zero_block.take() {
        fx.fb.switch_to_block(block);
        fx.fb.seal_block(block);
        let widths: Vec<types::Type> = fx
            .fb
            .func
            .signature
            .returns
            .iter()
            .map(|r| r.value_type)
            .collect();
        let rets: Vec<Value> = widths
            .into_iter()
            .map(|ty| match ty {
                types::F32 => fx.fb.ins().f32const(0.0),
                types::F64 => fx.fb.ins().f64const(0.0),
                other => fx.fb.ins().iconst(other, 0),
            })
            .collect();
        fx.fb.ins().return_(&rets);
    }
    if let Some(trap) = fx.trap_block.take() {
        fx.fb.switch_to_block(trap);
        fx.fb.seal_block(trap);
        let code = fx
            .fb
            .ins()
            .iconst(types::I32, crate::config::TRAP_EXIT_CODE as i64);
        let exit_ref = fx.om.declare_func_in_func(fx.exit_id, fx.fb.func);
        fx.fb.ins().call(exit_ref, &[code]);
        fx.fb.ins().trap(TrapCode::INTEGER_OVERFLOW); // never reached
    }
    // Typed trap block (PLAN-891): one i32 param carries the bounded
    // reason; the helper writes the trap frame and exits. Pure-value typed
    // units have no owned buffers, so no sweep runs here.
    if let Some((trap, helper)) = fx.typed_trap_block.take() {
        fx.fb.switch_to_block(trap);
        fx.fb.seal_block(trap);
        let reason = fx.fb.block_params(trap)[0];
        fx.fb.ins().call(helper, &[reason]);
        // never reached (the helper exits); any trap code suffices
        fx.fb
            .ins()
            .trap(TrapCode::user(1).expect("valid user trap code"));
    }
    // PLAN-947 console reject block: the console/1 resource budget was
    // exceeded (per-call guard or shim status). Mirrors AV's resource
    // outcome — no guest sweep, the process exits with the reject code.
    if let Some(blk) = fx.console_reject_block.take() {
        fx.fb.switch_to_block(blk);
        fx.fb.seal_block(blk);
        let code = fx
            .fb
            .ins()
            .iconst(types::I32, crate::config::CONSOLE_REJECT_EXIT_CODE as i64);
        let exit_ref = fx.om.declare_func_in_func(fx.exit_id, fx.fb.func);
        fx.fb.ins().call(exit_ref, &[code]);
        // never reached (ExitProcess); any trap code suffices
        fx.fb
            .ins()
            .trap(TrapCode::user(1).expect("valid user trap code"));
    }
    drop(fx);
    fb.finalize();
    Ok(())
}

/// PLAN-1167: the instruction name for a rejected collections-domain op, so a
/// page's first error names what is still missing.
fn collection_instr_name(i: &MirInstr) -> &'static str {
    match i {
        MirInstr::ListNew { .. } => "list_new",
        MirInstr::ListLen { .. } => "list_len",
        MirInstr::ListCap { .. } => "list_cap",
        MirInstr::ListGet { .. } => "list_get",
        MirInstr::ListPush { .. } => "list_push",
        MirInstr::ListInsert { .. } => "list_insert",
        MirInstr::ListSet { .. } => "list_set",
        MirInstr::ListRemove { .. } => "list_remove",
        MirInstr::ListFieldGet { .. } => "list_field_get",
        MirInstr::ListFieldSet { .. } => "list_field_set",
        MirInstr::ListFieldView { .. } => "list_field_view",
        MirInstr::ListPlace { .. } => "list_place",
        MirInstr::PlaceGet { .. } => "place_get",
        MirInstr::PlaceSet { .. } => "place_set",
        MirInstr::VariantPack { .. } => "variant_pack",
        MirInstr::VariantDisc { .. } => "variant_disc",
        MirInstr::VariantGuard { .. } => "variant_guard",
        MirInstr::VariantProject { .. } => "variant_project",
        MirInstr::VariantSwitch { .. } => "variant_switch",
        _ => "collections-op",
    }
}

/// How one MIR slot lives in the emitted function.
#[derive(Clone, Copy, Debug)]
enum SlotRep {
    /// I32/Bool/Char — one I32 variable.
    Scalar(Variable),
    /// Typed wide scalar (PLAN-891) — one integer bit-carrier variable
    /// (I64 for i64/u64/f64, I32 for f32).
    Wide(Variable),
    /// Str/StrView — (ptr, len_bytes) pair.
    Pair { ptr: Variable, len: Variable },
    /// Str/StrView in a 16-byte stack slot (ptr at +0, len at +8) for large
    /// frames so `status_fail` sweeps don't create V×P SSA phis.
    PairSlot(StackSlot),
    /// Record — aggregate storage. `incoming` set: an owned-domain param
    /// addressed THROUGH the caller's memory; `slot` set: a private stack
    /// slot (locals, temps, data-domain params).
    Agg {
        size: u64,
        slot: Option<StackSlot>,
        incoming: Option<Variable>,
    },
    /// RecordView — one I64 address variable.
    View(Variable),
    /// MutRef — no runtime representation (verify-time exclusivity).
    Token,
}

/// The precomputed exit-sweep order (freeze §2): owned-capable slots by
/// last-owning-write position descending, ties by slot id descending.
/// Owned-domain record PARAMS are excluded (their memory is the caller's
/// move temp — the caller sweep owns it).
fn sweep_order(
    unit: &MirModule,
    f: &MirFunction,
    str_paths: &BTreeMap<u32, Vec<Vec<u16>>>,
    owned_domain: bool,
) -> Vec<u32> {
    // Owned-capable: a Str slot, or a record slot with ≥1 Str field path.
    let capable = |si: usize| -> bool {
        let ty = f.slots[si].ty;
        match unit.types.get(ty as usize) {
            Some(MirType::Str) => true,
            Some(MirType::Record(_)) => {
                str_paths.get(&ty).map(|p| !p.is_empty()).unwrap_or(false)
                    || layout::list_field_paths(unit, ty)
                        .map(|p| !p.is_empty())
                        .unwrap_or(false)
            }
            // PLAN-1167: a list/Dyn local owning a collections node drops it
            // at the exit sweep; a borrowed image (`owned = 0`) releases
            // nothing, so sweeping every such slot is safe.
            Some(MirType::List(_))
            | Some(MirType::Array(_))
            | Some(MirType::Place(_))
            | Some(MirType::Variant(_))
            | Some(MirType::Dyn)
            | Some(MirType::Object { .. })
            | Some(MirType::ExternHandle(_))
            | Some(MirType::Closure(_)) => true,
            _ => false,
        }
    };
    let mut last_write: Vec<Option<(usize, usize)>> = vec![None; f.slots.len()];
    for (bi, b) in f.blocks.iter().enumerate() {
        for (ii, ins) in b.instrs.iter().enumerate() {
            let dsts: Vec<u32> = match ins {
                MirInstr::Const { dst, .. }
                | MirInstr::Clone { dst, .. }
                | MirInstr::Move { dst, .. }
                | MirInstr::FieldMove { dst, .. }
                | MirInstr::StrConcat { dst, .. }
                | MirInstr::StrToOwned { dst, .. }
                | MirInstr::StrFromChar { dst, .. }
                | MirInstr::Aggregate { dst, .. }
                | MirInstr::ListPlace { dst, .. }
                | MirInstr::VariantPack { dst, .. }
                | MirInstr::VariantProject { dst, .. }
                | MirInstr::Call { dst, .. }
                | MirInstr::ForeignCall { dst, .. } => vec![*dst],
                MirInstr::FieldSet { root, .. } | MirInstr::VariantSwitch { root, .. } => {
                    vec![*root]
                }
                _ => vec![],
            };
            for d in dsts {
                if capable(d as usize) {
                    last_write[d as usize] = Some((bi, ii));
                }
            }
        }
    }
    let mut ids: Vec<u32> = (0..f.slots.len() as u32)
        .filter(|&si| {
            capable(si as usize)
                && !(owned_domain
                    && f.slots[si as usize].kind == SlotKind::Param
                    && matches!(
                        unit.types.get(f.slots[si as usize].ty as usize),
                        Some(MirType::Record(_))
                    ))
        })
        .collect();
    ids.sort_by(|a, b| {
        let ka = (last_write[*a as usize], *a);
        let kb = (last_write[*b as usize], *b);
        kb.cmp(&ka)
    });
    ids
}

mod host;

/// PLAN-1190: one `Invoke`-guarded block's catch exit.
struct CatchExit {
    /// The block every failure of the guarded block jumps to (status param).
    block: cranelift_codegen::ir::Block,
    /// The `Invoke`'s unwind edge (MIR block index).
    unwind: u32,
    /// The handler's message slot (the caught status's name lands in it).
    message: u32,
    /// The guarded instruction's result slot, killed on the exceptional edge.
    result: Option<u32>,
}

struct FnLowerer<'a, 'b> {
    fb: &'a mut FunctionBuilder<'b>,
    om: &'a mut cranelift_object::ObjectModule,
    unit: &'a MirModule,
    exit_id: cranelift_module::FuncId,
    mode: LowerMode,
    /// PLAN-1167: the module's collections descriptors (built on first Dyn use).
    type_descriptors: Option<Vec<crate::collections_layout::Descriptor>>,
    /// PLAN-1097 T-03c: the module's JSON descriptor words and its record/
    /// list type table, in read-only data (declared on first `json.*` use).
    json_words: Option<cranelift_module::DataId>,
    json_table: Option<(cranelift_module::DataId, usize)>,
    /// PLAN-1165: the instance state root of the function being lowered
    /// (the leading machine parameter; `None` outside the stateful lane).
    state: Option<Value>,
    /// PLAN-1040: the target call convention of this emission (Windows
    /// fastcall for the frozen COFF lane, System V for the Linux ELF lane).
    conv: cranelift_codegen::isa::CallConv,
    reps: Vec<SlotRep>,
    layouts: BTreeMap<u32, RecordLayout>,
    str_paths: BTreeMap<u32, Vec<Vec<u16>>>,
    /// Ordered sweep list; empty for scalar-only functions.
    sweep: Vec<u32>,
    sweep_live: bool,
    /// Trailing hidden out-aggregate address (record-result functions).
    out_agg: Option<Value>,
    import_refs: BTreeMap<u32, FuncRef>,
    trace_refs: BTreeMap<String, FuncRef>,
    /// ac_rt_* runtime function refs (owned units only).
    rt_refs: BTreeMap<&'static str, FuncRef>,
    /// Typed transport helper refs (typed units only).
    typed_refs: BTreeMap<&'static str, FuncRef>,
    /// PLAN-961: CRT fmod/fmodf import refs (float remainder).
    fmod_refs: BTreeMap<&'static str, FuncRef>,
    /// PLAN-1039: platform.* shim import refs (console mode only).
    platform_refs: BTreeMap<&'static str, FuncRef>,
    /// PLAN-961: the lowered function's slot table (type lookup).
    slots: &'a [MirSlot],
    /// Static literal data objects per Str const index.
    lit_ids: BTreeMap<u32, cranelift_module::DataId>,
    /// Per-function local helper converting a boxed declared `Record` into an
    /// `Object<Dyn>` on the `DynTake(..., Object)` fallback path (PLAN-1190).
    dyn_rec_to_obj: BTreeMap<u32, FuncRef>,
    /// Per-function local helper boxing concrete `List<E>` into `List<Dyn>`
    /// on the `DynTake(..., List<Dyn>)` fallback path (PLAN-1217).
    dyn_list_to_dyn_list: BTreeMap<u32, FuncRef>,
    /// One shared 4-byte ABI-C out-length slot per function.
    outlen_slot: Option<StackSlot>,
    trap_block: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1165 B-3: the status-failure exit of a stateful function
    /// (one i32 param = the named status word).
    status_fail: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1165 B-3: does this frame lead its returns with the status
    /// word? Every stateful frame except a text leaf's `(ptr, len)`.
    status_channel: bool,
    /// PLAN-1172: the zero-return exit of a frame without a status
    /// channel whose attempt suspended (created on first use).
    suspend_exit: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1172: whether the `Call` being emitted targets a function
    /// that can suspend (read by `emit_checked_call`).
    call_suspends: bool,
    /// Typed trap block (one i32 param = bounded reason; typed mode only).
    typed_trap_block: Option<(cranelift_codegen::ir::Block, FuncRef)>,
    /// PLAN-947: console shim call ref (console mode only).
    console_write: Option<FuncRef>,
    /// PLAN-947: unit-local console staging scratch (declared+defined once).
    console_scratch: Option<cranelift_module::DataId>,
    /// PLAN-947: console resource-reject exit block (console mode only).
    console_reject_block: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1067: the scheduler lane's callee table + runtime helper refs.
    sched_ctx: Option<&'a SchedCtx>,
    sched_span: Option<ace_av_core::SpanInfo>,
    sched_refs: BTreeMap<&'static str, FuncRef>,
    sched_callee_refs: BTreeMap<u32, FuncRef>,
    /// PLAN-1170 T-03: this unit propagates language errors (the ordinary-
    /// language route of a program with error edges).
    lang_err: bool,
    /// PLAN-1190: this stateful unit catches failures (error edges present).
    catchable: bool,
    /// PLAN-1190: the catch exit of the `Invoke`-guarded block being lowered
    /// — every status failure in it lands here (created at a guarded
    /// block's first failure site, filled once its instructions are done).
    catch_exit: Option<CatchExit>,
    /// PLAN-1190: the catch exits to fill once the block loop is done.
    catch_exits: Vec<CatchExit>,
    /// PLAN-1190: the catch-message data objects already declared.
    catch_msgs: Vec<(&'static str, cranelift_module::DataId)>,
    /// PLAN-1170 T-03: the link's language-error record accessor.
    lang_error_ref: Option<FuncRef>,
    /// PLAN-1170 T-03: the shared pending-failure exit of a return — the
    /// all-exit sweep, then the zero-return block (created on first use).
    lang_sweep_block: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1309 (FFI-3A): emitted C-ABI general callback trampolines in `om`.
    emitted_cb_tramps: Vec<(String, cranelift_module::FuncId)>,
    /// PLAN-1170 T-03: the shared zero-value return of a failed frame
    /// (created on first use).
    lang_zero_block: Option<cranelift_codegen::ir::Block>,
    /// PLAN-1170 T-03: the result slot of the fallible instruction the
    /// `Invoke` being emitted follows (set by the block loop, read by the
    /// terminator).
    lang_invoke_result: Option<u32>,
    blocks: Vec<cranelift_codegen::ir::Block>,
}

impl<'a, 'b> FnLowerer<'a, 'b> {
    fn slot_ty(&self, slot: u32) -> u32 {
        // PLAN-961: read from the lowered function's stored slot table
        // (single-function units; a missing slot is a backend shape error,
        // never an index panic — synthetic negative fixtures reach here).
        self.slots[slot as usize].ty
    }

    fn mir_type(&self, ty: u32) -> Result<&MirType, String> {
        self.unit
            .types
            .get(ty as usize)
            .ok_or_else(|| format!("type {ty} missing"))
    }

    /// An instruction-embedded record type index that dangles in the
    /// unit-local table resolves through the destination slot's type —
    /// verify guarantees the two are the same nominal record.
    fn resolve_record_ty(&self, record_ty: u32, dst: u32) -> Result<u32, String> {
        match self.unit.types.get(record_ty as usize) {
            Some(MirType::Record(_)) => Ok(record_ty),
            _ => {
                let ty = self.slot_ty(dst);
                match self.unit.types.get(ty as usize) {
                    Some(MirType::Record(_)) => Ok(ty),
                    _ => Err(format!(
                        "AGGREGATE record type {record_ty} dangles and dst slot {dst} (type {ty}) is not a record"
                    )),
                }
            }
        }
    }

    fn v_scalar(&self, slot: u32) -> Result<Variable, String> {
        match self.reps[slot as usize] {
            SlotRep::Scalar(v) => Ok(v),
            _ => Err(format!("slot {slot} is not scalar")),
        }
    }

    fn v_wide(&self, slot: u32) -> Result<Variable, String> {
        match self.reps[slot as usize] {
            SlotRep::Wide(v) => Ok(v),
            _ => Err(format!("slot {slot} is not a typed wide scalar")),
        }
    }

    fn def_wide(&mut self, slot: u32, val: Value) -> Result<(), String> {
        let v = self.v_wide(slot)?;
        self.fb.def_var(v, val);
        Ok(())
    }

    /// Declare (once) and resolve one typed transport helper.
    fn typed_ref(&mut self, sym: &'static str) -> Result<FuncRef, String> {
        if let Some(r) = self.typed_refs.get(sym) {
            return Ok(*r);
        }
        let (params, rets): (&[types::Type], &[types::Type]) = match sym {
            "mn_typed_trap" => (&[types::I32], &[]),
            "mn_typed_write_value" => (&[types::I32, types::I64], &[]),
            other => return Err(format!("unknown typed helper `{other}`")),
        };
        let sig = Signature {
            call_conv: self.conv,
            params: params.iter().map(|t| AbiParam::new(*t)).collect(),
            returns: rets.iter().map(|t| AbiParam::new(*t)).collect(),
        };
        let id = self
            .om
            .declare_function(sym, Linkage::Import, &sig)
            .map_err(|e| format!("declare {sym}: {e}"))?;
        let r = self.om.declare_func_in_func(id, self.fb.func);
        self.typed_refs.insert(sym, r);
        Ok(r)
    }

    fn def_scalar(&mut self, slot: u32, val: Value) -> Result<(), String> {
        let v = self.v_scalar(slot)?;
        self.fb.def_var(v, val);
        Ok(())
    }

    fn use_ptr(&mut self, slot: u32) -> Result<Value, String> {
        match self.reps[slot as usize] {
            SlotRep::Pair { ptr, .. } => Ok(self.fb.use_var(ptr)),
            SlotRep::PairSlot(ss) => Ok(self.fb.ins().stack_load(types::I64, ss, 0)),
            _ => Err(format!("slot {slot} is not a text pair")),
        }
    }

    fn use_len(&mut self, slot: u32) -> Result<Value, String> {
        match self.reps[slot as usize] {
            SlotRep::Pair { len, .. } => Ok(self.fb.use_var(len)),
            SlotRep::PairSlot(ss) => Ok(self.fb.ins().stack_load(types::I32, ss, 8)),
            _ => Err(format!("slot {slot} is not a text pair")),
        }
    }

    fn def_pair(&mut self, slot: u32, ptr: Value, len: Value) -> Result<(), String> {
        match self.reps[slot as usize] {
            SlotRep::Pair { ptr: p, len: l } => {
                self.fb.def_var(p, ptr);
                self.fb.def_var(l, len);
                Ok(())
            }
            SlotRep::PairSlot(ss) => {
                self.fb.ins().stack_store(ptr, ss, 0);
                self.fb.ins().stack_store(len, ss, 8);
                Ok(())
            }
            _ => Err(format!("slot {slot} is not a text pair")),
        }
    }

    fn replace_owned_text(&mut self, slot: u32, ptr: Value, len: Value) -> Result<(), String> {
        let old = self.use_ptr(slot)?;
        self.rt_free(old);
        self.def_pair(slot, ptr, len)
    }

    fn zero_pair(&mut self, slot: u32) -> Result<(), String> {
        let z = self.fb.ins().iconst(types::I64, 0);
        let zl = self.fb.ins().iconst(types::I32, 0);
        self.def_pair(slot, z, zl)
    }

    /// The memory address a record slot lives at (own stack slot or the
    /// incoming caller pointer).
    fn agg_addr(&mut self, slot: u32) -> Result<Value, String> {
        match self.reps[slot as usize] {
            SlotRep::Agg { slot: Some(ss), .. } => Ok(self.fb.ins().stack_addr(types::I64, ss, 0)),
            SlotRep::Agg {
                incoming: Some(v), ..
            } => Ok(self.fb.use_var(v)),
            _ => Err(format!(
                "slot {slot} is not an aggregate (slot type {})",
                self.slot_ty(slot)
            )),
        }
    }

    /// The memory address a record or record-view slot is READ at.
    fn view_addr(&mut self, slot: u32) -> Result<Value, String> {
        match self.reps[slot as usize] {
            SlotRep::View(v) => Ok(self.fb.use_var(v)),
            _ => self.agg_addr(slot),
        }
    }

    /// PLAN-1165 B-4: clone a record's owned leaves from `src_addr` into
    /// `dst_addr`, releasing the destination's own leaves first. Both are
    /// plain byte addresses (a root cell or an aggregate slot).
    fn clone_record_to_addr(
        &mut self,
        dst_addr: Value,
        src_addr: Value,
        ty: u32,
        size: u64,
    ) -> Result<(), String> {
        let flags = MemFlags::trusted();
        let paths = self.paths_of(ty);
        for p in &paths {
            let off = self.path_offset_of(ty, p)? as i32;
            let old = self.fb.ins().load(types::I64, flags, dst_addr, off);
            self.rt_free(old);
        }
        self.copy_agg_bytes(dst_addr, src_addr, size, ty);
        for p in &paths {
            let off = self.path_offset_of(ty, p)? as i32;
            let sp = self.fb.ins().load(types::I64, flags, src_addr, off);
            let sl = self.fb.ins().load(types::I32, flags, src_addr, off + 8);
            let (np, nl) =
                self.abic_call("ac_rt_own_clone", &[types::I64, types::I32], &[sp, sl])?;
            self.negative_guard(nl)?;
            self.fb.ins().store(flags, np, dst_addr, off);
            self.fb.ins().store(flags, nl, dst_addr, off + 8);
        }
        Ok(())
    }

    fn paths_of(&self, ty: u32) -> Vec<Vec<u16>> {
        self.str_paths.get(&ty).cloned().unwrap_or_default()
    }

    /// PLAN-1097 T-03b（D-1097-16）: the nested-list-field paths of a record
    /// type. A list field is the 16-byte Cell image at its field offset; it
    /// is an owned leaf beside the `Str` paths (same free/transfer/clone
    /// discipline, through the collections runtime). Empty off the
    /// wide-carrier lane, where a list field is a named rejection instead.
    fn list_paths_of(&self, ty: u32) -> Result<Vec<Vec<u16>>, String> {
        if !self.mode.wide_carriers() {
            return Ok(Vec::new());
        }
        layout::list_field_paths(self.unit, ty).map_err(|e| format!("list paths of {ty}: {e:?}"))
    }

    /// `mn_coll_drop` over every nested-list leaf of the record at `addr`
    /// (a zeroed/borrowed image releases nothing).
    fn drop_list_paths(&mut self, addr: Value, ty: u32) -> Result<(), String> {
        let paths = self.list_paths_of(ty)?;
        if paths.is_empty() {
            return Ok(());
        }
        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
        for p in &paths {
            let off = self.path_offset_of(ty, p)?;
            let at = self.addr_plus(addr, off as i32);
            self.fb.ins().call(drop, &[at]);
        }
        Ok(())
    }

    /// Zero every nested-list leaf of the record at `addr` (a transfer out:
    /// the image moved, the leaf no longer owns the node).
    fn zero_list_paths(&mut self, addr: Value, ty: u32) -> Result<(), String> {
        let paths = self.list_paths_of(ty)?;
        let flags = MemFlags::trusted();
        let zero = self.fb.ins().iconst(types::I64, 0);
        for p in &paths {
            let off = self.path_offset_of(ty, p)? as i32;
            self.fb.ins().store(flags, zero, addr, off);
            self.fb.ins().store(flags, zero, addr, off + 8);
        }
        Ok(())
    }

    /// `mn_coll_clone` from every nested-list leaf of the record at `src`
    /// into the same leaf of the record at `dst` (a deep copy: the runtime's
    /// checked reference copy).
    fn clone_list_paths(&mut self, dst: Value, src: Value, ty: u32) -> Result<(), String> {
        let paths = self.list_paths_of(ty)?;
        for p in &paths {
            let off = self.path_offset_of(ty, p)? as i32;
            let d = self.addr_plus(dst, off);
            let sp = self.addr_plus(src, off);
            let r = self.coll_i32_call("mn_coll_clone", &[types::I64, types::I64], &[d, sp])?;
            let r = self.coll_i32_call("mn_coll_clone", &[types::I64, types::I64], &[d, sp])?;
            self.negative_guard_reason(r, 23)?;
        }
        Ok(())
    }

    fn path_offset_of(&mut self, base_ty: u32, path: &[u16]) -> Result<u64, String> {
        layout::path_offset(self.unit, base_ty, path, &mut self.layouts)
            .map_err(|e| format!("path {path:?}: {e:?}"))
    }

    fn path_ty_of(&self, base_ty: u32, path: &[u16]) -> Result<u32, String> {
        layout::path_ty(self.unit, base_ty, path).map_err(|e| format!("path {path:?}: {e:?}"))
    }

    fn record_size_of(&mut self, ty: u32) -> Result<u64, String> {
        let r = match self.mir_type(ty)? {
            MirType::Record(r) | MirType::RecordView(r) => r.clone(),
            _ => return Err(format!("type {ty} is not a record")),
        };
        let l = layout::record_layout(self.unit, ty, &r, &mut self.layouts)
            .map_err(|e| format!("layout of {ty}: {e:?}"))?;
        Ok(l.size)
    }

    fn emit_entry_zeroing(&mut self) -> Result<(), String> {
        if !self.sweep_live && !self.mode.wide_carriers() {
            return Ok(());
        }
        let n = self.unit.funcs[0].slots.len();
        for si in 0..n as u32 {
            let ty = self.slot_ty(si);
            match self.unit.types.get(ty as usize) {
                // StrView slots never free — only owned Str pairs zero.
                Some(MirType::Str) => {
                    self.zero_pair(si)?;
                }
                Some(MirType::Record(_)) => {
                    if matches!(
                        self.reps[si as usize],
                        SlotRep::Agg {
                            incoming: Some(_),
                            ..
                        }
                    ) {
                        continue; // caller memory — never zeroed here
                    }
                    let paths = self.paths_of(ty);
                    let list_paths = self.list_paths_of(ty)?;
                    if paths.is_empty() && list_paths.is_empty() {
                        continue;
                    }
                    let addr = self.agg_addr(si)?;
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    let flags = MemFlags::trusted();
                    for p in &paths {
                        let off = self.path_offset_of(ty, p)? as i32;
                        self.fb.ins().store(flags, zero, addr, off);
                    }
                    self.zero_list_paths(addr, ty)?;
                }
                Some(
                    MirType::List(_)
                    | MirType::Place(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::Variant(_)
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_)
                    | MirType::Nil,
                ) if self.mode.wide_carriers() => {
                    // These Cell slots can be overwritten through a runtime
                    // call before the first owning write or exit sweep.
                    let addr = self.agg_addr(si)?;
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    self.store_cell(addr, zero);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Signed compare producing the profile's bool representation
    /// (i32 0/1): `icmp` yields i8 and MUST be widened before flowing
    /// into a variable, branch, call argument or return.
    fn icmp_bool(
        &mut self,
        cc: IntCC,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let c = self.fb.ins().icmp(cc, a, b);
        self.fb.ins().uextend(types::I32, c)
    }

    /// PLAN-1165 B-3: the stateful failure exit. Every guard inside a
    /// stateful function jumps here with a negative status word; the block
    /// returns `(status, zero…)` — never `ExitProcess`.
    fn ensure_status_fail_block(&mut self) -> cranelift_codegen::ir::Block {
        // PLAN-1190: inside an `Invoke`-guarded block a failure is caught,
        // not returned — the frame goes on.
        if let Some(exit) = &self.catch_exit {
            return exit.block;
        }
        if let Some(b) = self.status_fail {
            return b;
        }
        let block = self.fb.create_block();
        self.fb.append_block_param(block, types::I32);
        self.status_fail = Some(block);
        block
    }

    /// The machine returns of a call, minus the status word the callee
    /// carries (a text leaf keeps its `(ptr, len)` shape).
    fn call_results(&self, call: cranelift_codegen::ir::Inst, status: bool) -> &[Value] {
        let results = self.fb.func.dfg.inst_results(call);
        if status {
            &results[1..]
        } else {
            results
        }
    }

    /// Emit one call and, on the stateful lane, propagate a negative
    /// status: sweep the owned slots and leave through the failure block.
    fn emit_checked_call(
        &mut self,
        callee: FuncRef,
        argv: &[Value],
        status: bool,
    ) -> Result<cranelift_codegen::ir::Inst, String> {
        let call = self.emit_checked_call_inner(callee, argv, status)?;
        // PLAN-1172: a suspend-capable callee may have suspended the
        // attempt; the caller must not adopt its zero values.
        if self.call_suspends {
            self.call_suspends = false;
            self.emit_suspend_check()?;
        }
        Ok(call)
    }

    fn emit_checked_call_inner(
        &mut self,
        callee: FuncRef,
        argv: &[Value],
        status: bool,
    ) -> Result<cranelift_codegen::ir::Inst, String> {
        let call = self.fb.ins().call(callee, argv);
        // PLAN-1173: on the stateful lane, a `Str`/`StrView`-returning callee
        // carries no leading status word (`status == false`); its `status_fail`
        // block returns `(ptr = 0, len = negative_status)` (`lower.rs:800`).
        // Check `results[1] < 0` as well so host/trap errors in `~Str` helpers
        // propagate instead of being silently swallowed.
        let status_word = if status {
            Some(self.fb.func.dfg.inst_results(call)[0])
        } else if self.mode == LowerMode::Stateful {
            let results = self.fb.func.dfg.inst_results(call);
            (results.len() == 2 && self.fb.func.dfg.value_type(results[1]) == types::I32)
                .then(|| results[1])
        } else {
            None
        };
        if let Some(status_word) = status_word {
            let zero = self.fb.ins().iconst(types::I32, 0);
            let bad = self.fb.ins().icmp(IntCC::SignedLessThan, status_word, zero);
            let fail = self.ensure_status_fail_block();
            let cont = self.fb.create_block();
            // PLAN-1167 D-1167-03: the failure block owns the one sweep —
            // a per-site copy made CLIF growth quadratic in the number of
            // checked calls (regalloc2's vreg ceiling -> CodeTooLarge).
            self.fb
                .ins()
                .brif(bad, fail, &[status_word.into()], cont, &[]);
            self.fb.switch_to_block(cont);
            self.fb.seal_block(cont);
        }
        Ok(call)
    }

    /// The lane's return: status `0` leads a status-carrying frame.
    fn ret(&mut self, values: &[Value]) {
        if self.status_channel {
            let zero = self.fb.ins().iconst(types::I32, 0);
            let mut all = Vec::with_capacity(values.len() + 1);
            all.push(zero);
            all.extend_from_slice(values);
            self.fb.ins().return_(&all);
        } else {
            self.fb.ins().return_(values);
        }
    }

    fn ensure_trap_block(&mut self) -> cranelift_codegen::ir::Block {
        *self
            .trap_block
            .get_or_insert_with(|| self.fb.create_block())
    }

    /// PLAN-947: the console resource-reject exit (per-call budget, shim
    /// status). AV aborts a resource outcome without guest cleanup; the
    /// native mirror exits with [`crate::config::CONSOLE_REJECT_EXIT_CODE`]
    /// and no buffer sweep — the process dies with its memory either way.
    fn ensure_console_reject_block(&mut self) -> cranelift_codegen::ir::Block {
        *self
            .console_reject_block
            .get_or_insert_with(|| self.fb.create_block())
    }

    /// `brif(cond → reject, else cont)`; the continuation is sealed and
    /// becomes the current block (single-predecessor shape).
    fn console_guard(&mut self, cond: cranelift_codegen::ir::Value) -> Result<(), String> {
        if self.mode == LowerMode::Stateful {
            // A desktop event reports a failed write to the caller. Never
            // route a state-root error through the CLI's process exit path.
            self.branch_to_trap_on(cond, 47);
            return Ok(());
        }
        let reject = self.ensure_console_reject_block();
        let cont = self.fb.create_block();
        self.fb.ins().brif(cond, reject, &[], cont, &[]);
        self.fb.switch_to_block(cont);
        self.fb.seal_block(cont);
        Ok(())
    }

    /// PLAN-1167 T-03 (AC-HOST): `storage.get(key)` — read through a 4 KiB
    /// stack scratch, then an owned text result (absent key = empty).
    fn emit_storage_get(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let key = args
            .first()
            .copied()
            .ok_or_else(|| "storage.get needs a key argument".to_string())?;
        let (kp, kl) = (self.use_ptr(key)?, self.use_len(key)?);
        self.emit_rt_text_get(
            dst,
            "ac_rt_storage_get",
            &[types::I64, types::I32, types::I64, types::I32],
            &[kp, kl],
        )
    }

    fn emit_console_lines(&mut self, dst: u32) -> Result<(), String> {
        self.emit_rt_text_get(
            dst,
            "ac_rt_console_lines",
            &[types::I64, types::I32],
            &[],
        )
    }

    fn emit_rt_text_get(
        &mut self,
        dst: u32,
        callee: &'static str,
        sig_prefix: &[types::Type],
        arg_prefix: &[Value],
    ) -> Result<(), String> {
        const SCRATCH: u32 = 4096;
        let ss = self
            .fb
            .create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                SCRATCH,
                3,
            ));
        let buf = self.fb.ins().stack_addr(types::I64, ss, 0);
        let cap = self.fb.ins().iconst(types::I32, i64::from(SCRATCH));
        let mut call_args = arg_prefix.to_vec();
        call_args.push(buf);
        call_args.push(cap);
        let r = self.coll_i32_call(callee, sig_prefix, &call_args)?;
        let zero = self.fb.ins().iconst(types::I32, 0);
        let bad = self.fb.ins().icmp(IntCC::SignedLessThan, r, zero);
        let fail = self.ensure_status_fail_block();
        let owned = self.fb.create_block();
        self.fb.append_block_param(owned, types::I32);
        let minus_one = self.fb.ins().iconst(types::I32, -1);
        self.fb
            .ins()
            .brif(bad, fail, &[minus_one.into()], owned, &[r.into()]);
        self.fb.switch_to_block(owned);
        self.fb.seal_block(owned);
        let len = self.fb.block_params(owned)[0];
        let is_empty = self.fb.ins().icmp_imm(IntCC::Equal, len, 0);
        let ret_empty = self.fb.create_block();
        let ret_copy = self.fb.create_block();
        self.fb.ins().brif(is_empty, ret_empty, &[], ret_copy, &[]);
        self.fb.switch_to_block(ret_empty);
        self.fb.seal_block(ret_empty);
        self.zero_pair(dst)?;
        let join = self.fb.create_block();
        self.fb.ins().jump(join, &[]);
        self.fb.switch_to_block(ret_copy);
        self.fb.seal_block(ret_copy);
        let (p, l) =
            self.abic_call("ac_rt_own_from_lit", &[types::I64, types::I32], &[buf, len])?;
        self.negative_guard(l)?;
        self.replace_owned_text(dst, p, l)?;
        self.fb.ins().jump(join, &[]);
        self.fb.switch_to_block(join);
        self.fb.seal_block(join);
        Ok(())
    }

    /// PLAN-1167 T-03 (AC-HOST): `storage.set(key, value)` answers the unit
    /// status (`0`/negative).
    fn emit_storage_set(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let key = args
            .first()
            .copied()
            .ok_or_else(|| "storage.set needs a key".to_string())?;
        let value = args
            .get(1)
            .copied()
            .ok_or_else(|| "storage.set needs a value".to_string())?;
        let (kp, kl) = (self.use_ptr(key)?, self.use_len(key)?);
        let (vp, vl) = (self.use_ptr(value)?, self.use_len(value)?);
        let r = self.coll_i32_call(
            "ac_rt_storage_set",
            &[types::I64, types::I32, types::I64, types::I32],
            &[kp, kl, vp, vl],
        )?;
        self.negative_guard(r)?;
        self.def_scalar(dst, r)?;
        Ok(())
    }

    fn console_write_ref(&mut self) -> Result<FuncRef, String> {
        if let Some(r) = self.console_write {
            return Ok(r);
        }
        Err("console host call emitted without the console shim import".into())
    }

    /// Store one byte constant at `base + offset` (I64 byte pointer).
    fn console_putc(
        &mut self,
        base: cranelift_codegen::ir::Value,
        offset: cranelift_codegen::ir::Value,
        byte: i64,
    ) {
        let b = self.fb.ins().iconst(types::I8, byte);
        let addr = self.fb.ins().iadd(base, offset);
        self.fb
            .ins()
            .store(cranelift_codegen::ir::MemFlags::trusted(), b, addr, 0);
    }

    /// PLAN-1170 T-05: copy a runtime-owned text (`ptr`, `len`) into the
    /// console scratch buffer at offset 0, append the LF, answer
    /// `(buffer base, len + 1)` for the per-call budget and the dispatch.
    /// The owner stays alive until the dispatch (the slot sweep frees it
    /// afterwards, like every owned temp).
    fn console_copy_owned(
        &mut self,
        buf_base: Value,
        ptr: Value,
        len: Value,
    ) -> Result<(Value, Value), String> {
        use cranelift_codegen::ir::condcodes::IntCC;
        let flags = MemFlags::trusted();
        let zero = self.fb.ins().iconst(types::I64, 0);
        let one64 = self.fb.ins().iconst(types::I64, 1);
        let len64 = self.fb.ins().uextend(types::I64, len);
        let loop_blk = self.fb.create_block();
        let done_blk = self.fb.create_block();
        self.fb.append_block_param(loop_blk, types::I64); // i
        self.fb.ins().jump(loop_blk, &[zero.into()]);
        self.fb.switch_to_block(loop_blk);
        let i = self.fb.block_params(loop_blk)[0];
        let more = self.fb.ins().icmp(IntCC::UnsignedLessThan, i, len64);
        let body = self.fb.create_block();
        self.fb.ins().brif(more, body, &[], done_blk, &[]);
        self.fb.seal_block(body);
        self.fb.switch_to_block(body);
        let src = self.fb.ins().iadd(ptr, i);
        let byte = self.fb.ins().load(types::I8, flags, src, 0);
        let dst = self.fb.ins().iadd(buf_base, i);
        self.fb.ins().store(flags, byte, dst, 0);
        let next = self.fb.ins().iadd(i, one64);
        self.fb.ins().jump(loop_blk, &[next.into()]);
        self.fb.seal_block(loop_blk);
        self.fb.seal_block(done_blk);
        self.fb.switch_to_block(done_blk);
        self.console_putc(buf_base, len64, b'\n' as i64);
        let total = self.fb.ins().iadd(len64, one64);
        Ok((buf_base, total))
    }

    /// PLAN-947 console/1 host-call emission. Mirrors the AV interpreter
    /// arm exactly: guest-side formatting (bytes + exactly one LF), the
    /// per-call budget (formatted length including the LF <= 65536), then
    /// ONE shim dispatch that atomically writes and keeps the cumulative
    /// run budget. A rejected call exits with the console reject code and
    /// performs no partial write.
    fn emit_console_host_call(&mut self, host: u32, arg: u32) -> Result<(), String> {
        use cranelift_codegen::ir::condcodes::IntCC;
        let flags = MemFlags::trusted();
        let Some(h) = self.unit.host_imports.get(host as usize) else {
            return Err(format!("console host declaration {host} is missing"));
        };
        let Some((_, stream)) = ace_av_core::host::signature(&h.symbol) else {
            return Err(format!(
                "host symbol `{}` is not a console/1 symbol",
                h.symbol
            ));
        };
        let stream_id = match stream {
            ace_av_core::host::Stream::Stdout => 0i64,
            ace_av_core::host::Stream::Stderr => 1,
        };
        // Formatting happens in a unit-local scratch data object (the
        // fill→dispatch window contains no guest call, so a shared scratch
        // is safe even under recursion; a 64 KiB stack slot would skip the
        // stack guard page on win-x64 without probe support).
        let buf = match self.console_scratch {
            Some(id) => id,
            None => {
                let id = self
                    .om
                    .declare_data(
                        crate::config::CONSOLE_SCRATCH_SYMBOL,
                        Linkage::Local,
                        true,
                        false,
                    )
                    .map_err(|e| format!("declare console scratch: {e}"))?;
                let mut init = cranelift_module::DataDescription::new();
                init.define_zeroinit(ace_av_core::host::MAX_CALL_BYTES);
                self.om
                    .define_data(id, &init)
                    .map_err(|e| format!("define console scratch: {e}"))?;
                self.console_scratch = Some(id);
                id
            }
        };
        let buf_in_func = self.om.declare_data_in_func(buf, self.fb.func);
        let buf_base = self.fb.ins().symbol_value(types::I64, buf_in_func);
        let arg_ty = self
            .unit
            .types
            .get(self.slot_ty(arg) as usize)
            .cloned()
            .ok_or_else(|| format!("console argument slot {arg} type missing"))?;
        // (addr, total): the start address and total length (bytes + LF).
        let (addr, total): (Value, Value) = match arg_ty {
            MirType::I32 => {
                // Decimal ASCII without plus/leading zeros; MIN keeps its
                // sign via the unsigned magnitude of two's complement
                // (0 - MIN wraps to 2147483648u32 exactly).
                let v = self.fb.use_var(self.v_scalar(arg)?);
                let zero = self.fb.ins().iconst(types::I32, 0);
                let neg = self.fb.ins().icmp(IntCC::SignedLessThan, v, zero);
                let neg = self.fb.ins().uextend(types::I32, neg);
                let negated = self.fb.ins().isub(zero, v);
                let mag0 = self.fb.ins().select(neg, negated, v);
                let ten = self.fb.ins().iconst(types::I32, 10);
                let loop_blk = self.fb.create_block();
                let done_blk = self.fb.create_block();
                self.fb.append_block_param(loop_blk, types::I64); // cursor
                self.fb.append_block_param(loop_blk, types::I32); // magnitude
                self.fb.append_block_param(done_blk, types::I32); // neg
                let start11 = self.fb.ins().iconst(types::I64, 11);
                self.fb.ins().jump(loop_blk, &[start11.into(), mag0.into()]);
                self.fb.switch_to_block(loop_blk);
                let cursor0 = self.fb.block_params(loop_blk)[0];
                let mag = self.fb.block_params(loop_blk)[1];
                let one64 = self.fb.ins().iconst(types::I64, 1);
                let cursor = self.fb.ins().isub(cursor0, one64);
                let digit = self.fb.ins().urem(mag, ten);
                let bias = self.fb.ins().iconst(types::I32, b'0' as i64);
                let ascii = self.fb.ins().iadd(digit, bias);
                let byte = self.fb.ins().ireduce(types::I8, ascii);
                let slot_addr = self.fb.ins().iadd(buf_base, cursor);
                self.fb.ins().store(flags, byte, slot_addr, 0);
                let next_mag = self.fb.ins().udiv(mag, ten);
                let more = self.fb.ins().icmp(IntCC::NotEqual, next_mag, zero);
                self.fb.ins().brif(
                    more,
                    loop_blk,
                    &[cursor.into(), next_mag.into()],
                    done_blk,
                    &[neg.into()],
                );
                self.fb.seal_block(loop_blk);
                self.fb.switch_to_block(done_blk);
                self.fb.seal_block(done_blk);
                let neg = self.fb.block_params(done_blk)[0];
                // Always reserve/emit the sign cell: outside the reported
                // range when positive (cursor stays >= 1 after <=10 digits).
                let sign_at = self.fb.ins().isub(cursor, one64);
                let sign_addr = self.fb.ins().iadd(buf_base, sign_at);
                let minus = self.fb.ins().iconst(types::I8, b'-' as i64);
                self.fb.ins().store(flags, minus, sign_addr, 0);
                let start = self.fb.ins().select(neg, sign_at, cursor);
                let at11 = self.fb.ins().iconst(types::I64, 11);
                self.console_putc(buf_base, at11, b'\n' as i64);
                // digits occupy [start ..= 10], LF at 11
                let digits = self.fb.ins().isub(at11, start);
                let total = self.fb.ins().iadd(digits, one64);
                let addr = self.fb.ins().iadd(buf_base, start);
                (addr, total)
            }
            MirType::Bool => {
                // `true`/`false` exactly; bytes 0..5 via per-byte selects so
                // no dead-store ordering can leak the wrong spelling.
                let v = self.fb.use_var(self.v_scalar(arg)?);
                let one = self.fb.ins().iconst(types::I32, 1);
                let is_true = self.fb.ins().icmp(IntCC::Equal, v, one);
                let pairs = [
                    (b't' as i64, b'f' as i64),
                    (b'r' as i64, b'a' as i64),
                    (b'u' as i64, b'l' as i64),
                    (b'e' as i64, b's' as i64),
                    (-1i64, b'e' as i64), // unused when true (len = 4)
                ];
                for (i, (t, f)) in pairs.into_iter().enumerate() {
                    let tv = self.fb.ins().iconst(types::I8, t);
                    let fv = self.fb.ins().iconst(types::I8, f);
                    let sel = self.fb.ins().select(is_true, tv, fv);
                    let off = self.fb.ins().iconst(types::I64, i as i64);
                    let at = self.fb.ins().iadd(buf_base, off);
                    self.fb.ins().store(flags, sel, at, 0);
                }
                let len4 = self.fb.ins().iconst(types::I64, 4);
                let len5 = self.fb.ins().iconst(types::I64, 5);
                let len = self.fb.ins().select(is_true, len4, len5);
                self.console_putc(buf_base, len, b'\n' as i64);
                let one64 = self.fb.ins().iconst(types::I64, 1);
                let total = self.fb.ins().iadd(len, one64);
                (buf_base, total)
            }
            MirType::Char => {
                // UTF-8 of the Unicode scalar (verify excluded surrogates);
                // branch chain over the encoding width.
                let c = self.fb.use_var(self.v_scalar(arg)?);
                let c64 = self.fb.ins().uextend(types::I64, c);
                let shift6 = self.fb.ins().iconst(types::I64, 6);
                let shift12 = self.fb.ins().iconst(types::I64, 12);
                let shift18 = self.fb.ins().iconst(types::I64, 18);
                let shift0 = self.fb.ins().iconst(types::I64, 0);
                let mask6 = self.fb.ins().iconst(types::I64, 0x3F);
                let lead80 = self.fb.ins().iconst(types::I64, 0x80);
                let b1 = self.fb.create_block();
                let b2chk = self.fb.create_block();
                let b2 = self.fb.create_block();
                let b3chk = self.fb.create_block();
                let b3 = self.fb.create_block();
                let b4 = self.fb.create_block();
                let cont = self.fb.create_block();
                self.fb.append_block_param(cont, types::I32); // length
                let cond1 = self.fb.ins().icmp_imm(IntCC::UnsignedLessThan, c, 0x80);
                self.fb.ins().brif(cond1, b1, &[], b2chk, &[]);
                self.fb.seal_block(b1);
                self.fb.seal_block(b2chk);
                self.fb.switch_to_block(b1);
                {
                    let byte = self.fb.ins().ireduce(types::I8, c);
                    self.fb.ins().store(flags, byte, buf_base, 0);
                    let len1 = self.fb.ins().iconst(types::I32, 1);
                    self.fb.ins().jump(cont, &[len1.into()]);
                }
                self.fb.switch_to_block(b2chk);
                let cond2 = self.fb.ins().icmp_imm(IntCC::UnsignedLessThan, c, 0x800);
                self.fb.ins().brif(cond2, b2, &[], b3chk, &[]);
                self.fb.seal_block(b2);
                self.fb.seal_block(b3chk);
                self.fb.switch_to_block(b2);
                {
                    let lead = self.fb.ins().ushr(c64, shift6);
                    let tagc0 = self.fb.ins().iconst(types::I64, 0xC0);
                    let l2 = self.fb.ins().bor(tagc0, lead);
                    let b0 = self.fb.ins().ireduce(types::I8, l2);
                    self.fb.ins().store(flags, b0, buf_base, 0);
                    let shifted = self.fb.ins().ushr(c64, shift0);
                    let low6 = self.fb.ins().band(shifted, mask6);
                    let tail = self.fb.ins().bor(lead80, low6);
                    let tb = self.fb.ins().ireduce(types::I8, tail);
                    let off1 = self.fb.ins().iconst(types::I64, 1);
                    let at1 = self.fb.ins().iadd(buf_base, off1);
                    self.fb.ins().store(flags, tb, at1, 0);
                    let len2 = self.fb.ins().iconst(types::I32, 2);
                    self.fb.ins().jump(cont, &[len2.into()]);
                }
                self.fb.switch_to_block(b3chk);
                let cond3 = self.fb.ins().icmp_imm(IntCC::UnsignedLessThan, c, 0x10000);
                self.fb.ins().brif(cond3, b3, &[], b4, &[]);
                self.fb.seal_block(b3);
                self.fb.seal_block(b4);
                self.fb.switch_to_block(b3);
                {
                    let lead = self.fb.ins().ushr(c64, shift12);
                    let tage0 = self.fb.ins().iconst(types::I64, 0xE0);
                    let l3 = self.fb.ins().bor(tage0, lead);
                    let b0 = self.fb.ins().ireduce(types::I8, l3);
                    self.fb.ins().store(flags, b0, buf_base, 0);
                    let s1 = self.fb.ins().ushr(c64, shift6);
                    let low1 = self.fb.ins().band(s1, mask6);
                    let m1 = self.fb.ins().bor(lead80, low1);
                    let mb1 = self.fb.ins().ireduce(types::I8, m1);
                    let off1 = self.fb.ins().iconst(types::I64, 1);
                    let at1 = self.fb.ins().iadd(buf_base, off1);
                    self.fb.ins().store(flags, mb1, at1, 0);
                    let s2 = self.fb.ins().ushr(c64, shift0);
                    let low2 = self.fb.ins().band(s2, mask6);
                    let m2 = self.fb.ins().bor(lead80, low2);
                    let mb2 = self.fb.ins().ireduce(types::I8, m2);
                    let off2 = self.fb.ins().iconst(types::I64, 2);
                    let at2 = self.fb.ins().iadd(buf_base, off2);
                    self.fb.ins().store(flags, mb2, at2, 0);
                    let len3 = self.fb.ins().iconst(types::I32, 3);
                    self.fb.ins().jump(cont, &[len3.into()]);
                }
                self.fb.switch_to_block(b4);
                {
                    let lead = self.fb.ins().ushr(c64, shift18);
                    let tagf0 = self.fb.ins().iconst(types::I64, 0xF0);
                    let l4 = self.fb.ins().bor(tagf0, lead);
                    let b0 = self.fb.ins().ireduce(types::I8, l4);
                    self.fb.ins().store(flags, b0, buf_base, 0);
                    let s1 = self.fb.ins().ushr(c64, shift12);
                    let low1 = self.fb.ins().band(s1, mask6);
                    let m1 = self.fb.ins().bor(lead80, low1);
                    let mb1 = self.fb.ins().ireduce(types::I8, m1);
                    let off1 = self.fb.ins().iconst(types::I64, 1);
                    let at1 = self.fb.ins().iadd(buf_base, off1);
                    self.fb.ins().store(flags, mb1, at1, 0);
                    let s2 = self.fb.ins().ushr(c64, shift6);
                    let low2 = self.fb.ins().band(s2, mask6);
                    let m2 = self.fb.ins().bor(lead80, low2);
                    let mb2 = self.fb.ins().ireduce(types::I8, m2);
                    let off2 = self.fb.ins().iconst(types::I64, 2);
                    let at2 = self.fb.ins().iadd(buf_base, off2);
                    self.fb.ins().store(flags, mb2, at2, 0);
                    let s3 = self.fb.ins().ushr(c64, shift0);
                    let low3 = self.fb.ins().band(s3, mask6);
                    let m3 = self.fb.ins().bor(lead80, low3);
                    let mb3 = self.fb.ins().ireduce(types::I8, m3);
                    let off3 = self.fb.ins().iconst(types::I64, 3);
                    let at3 = self.fb.ins().iadd(buf_base, off3);
                    self.fb.ins().store(flags, mb3, at3, 0);
                    let len4 = self.fb.ins().iconst(types::I32, 4);
                    self.fb.ins().jump(cont, &[len4.into()]);
                }
                self.fb.switch_to_block(cont);
                self.fb.seal_block(cont);
                let len = self.fb.block_params(cont)[0];
                let len64 = self.fb.ins().uextend(types::I64, len);
                self.console_putc(buf_base, len64, b'\n' as i64);
                let one64 = self.fb.ins().iconst(types::I64, 1);
                let total = self.fb.ins().iadd(len64, one64);
                (buf_base, total)
            }
            MirType::Str | MirType::StrView => {
                // Raw UTF-8 bytes (embedded NUL/newlines preserved), then LF.
                let ptr = self.use_ptr(arg)?;
                let len32 = self.use_len(arg)?;
                let len = self.fb.ins().uextend(types::I64, len32);
                // Reserve the trailing LF before copying any guest text to
                // the fixed scratch buffer. A post-copy size check is too late.
                let limit = self.fb.ins().iconst(
                    types::I64, ace_av_core::host::MAX_CALL_BYTES as i64,
                );
                let too_long = self.fb.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, len, limit);
                self.console_guard(too_long)?;
                let loop_blk = self.fb.create_block();
                let done_blk = self.fb.create_block();
                self.fb.append_block_param(loop_blk, types::I64); // i
                let i0 = self.fb.ins().iconst(types::I64, 0);
                self.fb.ins().jump(loop_blk, &[i0.into()]);
                self.fb.switch_to_block(loop_blk);
                let i = self.fb.block_params(loop_blk)[0];
                let more = self.fb.ins().icmp(IntCC::UnsignedLessThan, i, len);
                let body = self.fb.create_block();
                self.fb.ins().brif(more, body, &[], done_blk, &[]);
                self.fb.seal_block(body);
                self.fb.switch_to_block(body);
                {
                    let src = self.fb.ins().iadd(ptr, i);
                    let byte = self.fb.ins().load(types::I8, flags, src, 0);
                    let dst = self.fb.ins().iadd(buf_base, i);
                    self.fb.ins().store(flags, byte, dst, 0);
                    let one64 = self.fb.ins().iconst(types::I64, 1);
                    let next = self.fb.ins().iadd(i, one64);
                    self.fb.ins().jump(loop_blk, &[next.into()]);
                }
                self.fb.seal_block(loop_blk);
                self.fb.seal_block(done_blk);
                self.fb.switch_to_block(done_blk);
                self.console_putc(buf_base, len, b'\n' as i64);
                let one64 = self.fb.ins().iconst(types::I64, 1);
                let total = self.fb.ins().iadd(len, one64);
                (buf_base, total)
            }
            // PLAN-1170 T-05: AV's console float text (NaN/Infinity, whole
            // numbers as integers, otherwise Rust's shortest form) is the
            // text runtime's `ac_rt_own_display_*`; the bytes ride the same
            // scratch buffer + single dispatch as a Str.
            MirType::F64 => {
                let v = self.v_num(arg)?;
                let (p, l) = self.abic_call("ac_rt_own_console_f64", &[types::I64], &[v])?;
                self.negative_guard(l)?;
                self.console_copy_owned(buf_base, p, l)?
            }
            MirType::F32 => {
                let v = self.v_num(arg)?;
                let (p, l) = self.abic_call("ac_rt_own_console_f32", &[types::I32], &[v])?;
                self.negative_guard(l)?;
                self.console_copy_owned(buf_base, p, l)?
            }
            other => {
                return Err(format!(
                    "console argument type {other:?} is outside the console/1 lanes"
                ))
            }
        };
        // Per-call budget (AV: len incl. LF > MAX_CALL_BYTES rejects before
        // any dispatch - dispatch count zero, nothing half-committed).
        let limit = self
            .fb
            .ins()
            .iconst(types::I64, ace_av_core::host::MAX_CALL_BYTES as i64);
        let over = self.fb.ins().icmp(IntCC::UnsignedGreaterThan, total, limit);
        self.console_guard(over)?;
        // Single atomic shim dispatch: the shim keeps the cumulative run
        // budget and performs one OS write for the whole line.
        let shim = self.console_write_ref()?;
        let stream_v = self.fb.ins().iconst(types::I32, stream_id);
        let call = self.fb.ins().call(shim, &[stream_v, addr, total]);
        let status = self.fb.inst_results(call)[0];
        let zero32 = self.fb.ins().iconst(types::I32, 0);
        let failed = self.fb.ins().icmp(IntCC::NotEqual, status, zero32);
        self.console_guard(failed)?;
        Ok(())
    }

    /// PLAN-1039: emit one checked `platform.io/1` / `platform.mem/1` shim call.
    fn emit_console_platform_call(
        &mut self,
        dst: u32,
        host: u32,
        args: &[u32],
    ) -> Result<(), String> {
        use ace_av_core::platform_io::{lookup_symbol, PlatformOpKind};
        let Some(h) = self.unit.host_imports.get(host as usize) else {
            return Err(format!("platform host declaration {host} is missing"));
        };
        let Some(spec) = lookup_symbol(&h.symbol) else {
            return Err(format!(
                "host symbol `{}` is not a platform.* symbol",
                h.symbol
            ));
        };
        // PLAN-974: platform.net/1 is outside the native lane's original
        // support domain — a NAMED rejection, never a silent shim.
        let net = spec.category == ace_av_core::platform_io::CATEGORY_NET;
        if net && self.sched_ctx.is_none() {
            return Err(format!(
                "native.sched-unsupported-style: platform.net `{}` is outside the native support domain",
                h.symbol
            ));
        }
        if args.len() != spec.params.len() {
            return Err(format!(
                "platform op `{}` expected {} args, got {}",
                h.symbol,
                spec.params.len(),
                args.len()
            ));
        }
        let shim_name = crate::platform_io::shim_symbol_for(spec.kind);
        let callee = if let Some(&fref) = self.platform_refs.get(shim_name) {
            fref
        } else {
            let sig = crate::platform_io::cranelift_shim_sig_for(spec.kind, self.conv);
            let id = self
                .om
                .declare_function(shim_name, Linkage::Import, &sig)
                .map_err(|e| format!("declare {shim_name}: {e}"))?;
            let fref = self.om.declare_func_in_func(id, self.fb.func);
            self.platform_refs.insert(shim_name, fref);
            fref
        };

        let mut clif_args: Vec<Value> = Vec::with_capacity(args.len() + 1);
        if crate::platform_io::is_sys973_kind(spec.kind) || net {
            // PLAN-973: sys973 marshalling derives from the frozen op
            // table (StrView -> pointer + byte length; scalars as-is).
            let mut arg_i = 0;
            for p in spec.params.iter() {
                if matches!(p, ace_av_core::mir::MirType::StrView) {
                    clif_args.push(self.use_ptr(args[arg_i])?);
                    clif_args.push(self.use_len(args[arg_i])?);
                } else {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[arg_i])?));
                }
                arg_i += 1;
            }
        } else {
            match spec.kind {
                PlatformOpKind::IoStdout
                | PlatformOpKind::IoStderr
                | PlatformOpKind::IoLastError
                | PlatformOpKind::MemPageSize
                | PlatformOpKind::MemAllocGranularity => {}
                PlatformOpKind::IoWriteSome => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.use_ptr(args[1])?);
                    clif_args.push(self.use_len(args[1])?);
                }
                PlatformOpKind::IoWriteSomeSlice => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.use_ptr(args[1])?);
                    clif_args.push(self.use_len(args[1])?);
                    clif_args.push(self.fb.use_var(self.v_scalar(args[2])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[3])?));
                }
                PlatformOpKind::MemAlloc
                | PlatformOpKind::MemFree
                | PlatformOpKind::MemLogicalLen
                | PlatformOpKind::MemMappedLen
                | PlatformOpKind::MemBorrow
                | PlatformOpKind::MemUnborrow => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                }
                PlatformOpKind::IoConsoleKind => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                }
                // PLAN-1041: (stream handle, region handle, unit off, unit len).
                PlatformOpKind::IoConsoleWrite16 => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[1])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[2])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[3])?));
                }
                PlatformOpKind::MemReadU8 => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[1])?));
                }
                PlatformOpKind::MemWriteU8 => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[1])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[2])?));
                }
                // PLAN-1040 probe seam: (dirfd, path ptr/len, flags, mode),
                // (fd, bytes ptr/len) and (fd) — same marshalling as the io
                // string ops for the buffer pair.
                PlatformOpKind::ProbeOpenat => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.use_ptr(args[1])?);
                    clif_args.push(self.use_len(args[1])?);
                    clif_args.push(self.fb.use_var(self.v_scalar(args[2])?));
                    clif_args.push(self.fb.use_var(self.v_scalar(args[3])?));
                }
                PlatformOpKind::ProbeWriteFd => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                    clif_args.push(self.use_ptr(args[1])?);
                    clif_args.push(self.use_len(args[1])?);
                }
                PlatformOpKind::ProbeClose => {
                    clif_args.push(self.fb.use_var(self.v_scalar(args[0])?));
                }
                // PLAN-973 kinds never reach this match (handled above);
                // a future kind without marshalling fails closed, not silent.
                _ => {
                    return Err(format!(
                        "ac.platform-unwired: no marshalling for {}",
                        spec.symbol
                    ));
                }
            }
        } // PLAN-973 sys973 else-arm
        let serialized = self.sched_ctx.is_some() && spec.kind != PlatformOpKind::SleepMs;
        if serialized {
            let acquire = self.sched_helper("mn_sched_platform_acquire")?;
            self.fb.ins().call(acquire, &[]);
        }
        let call = self.fb.ins().call(callee, &clif_args);
        let res = self.fb.inst_results(call)[0];
        if serialized {
            let release = self.sched_helper("mn_sched_platform_release")?;
            self.fb.ins().call(release, &[]);
        }
        self.def_scalar(dst, res)?;
        Ok(())
    }

    /// at Return (minus the escaping result slot). Null pointers are
    /// no-op frees at the runtime boundary; scalar-only functions emit
    /// nothing.
    fn emit_exit_sweep(&mut self, exclude: Option<u32>) -> Result<(), String> {
        if !self.sweep_live {
            return Ok(());
        }
        for si in self.sweep.clone() {
            if Some(si) == exclude {
                continue;
            }
            let ty = self.slot_ty(si);
            match self.unit.types.get(ty as usize) {
                Some(MirType::Str) => {
                    let p = self.use_ptr(si)?;
                    self.rt_free(p);
                }
                Some(MirType::Record(_)) => {
                    let addr = self.agg_addr(si)?;
                    let flags = MemFlags::trusted();
                    for p in self.paths_of(ty) {
                        let off = self.path_offset_of(ty, &p)? as i32;
                        let bp = self.fb.ins().load(types::I64, flags, addr, off);
                        self.rt_free(bp);
                    }
                    self.drop_list_paths(addr, ty)?;
                }
                // PlaceGet borrows a minted token. Only PlaceSet consumes
                // it, so read-only places must join the exit sweep too.
                Some(MirType::List(_))
                | Some(MirType::Place(_))
                | Some(MirType::Variant(_))
                | Some(MirType::Dyn)
                | Some(MirType::Object { .. })
                | Some(MirType::ExternHandle(_))
                | Some(MirType::Closure(_)) => {
                    let addr = self.agg_addr(si)?;
                    let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                    self.fb.ins().call(drop, &[addr]);
                }
                _ => {}
            }
        }
        Ok(())
    }

    // ---- PLAN-961 numeric emission (frozen T-01 §2/§3 matrix) -----------

    /// Declare (once) the CRT float-modulo import for the width.
    fn fmod_ref(&mut self, ty: NumTy) -> Result<FuncRef, String> {
        let (name, ft): (&'static str, cranelift_codegen::ir::types::Type) = if ty == NumTy::F32 {
            ("fmodf", types::F32)
        } else {
            ("fmod", types::F64)
        };
        if let Some(r) = self.fmod_refs.get(name) {
            return Ok(*r);
        }
        let sig = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(ft));
            s.params.push(AbiParam::new(ft));
            s.returns.push(AbiParam::new(ft));
            s
        };
        let fid = self
            .om
            .declare_function(name, Linkage::Import, &sig)
            .map_err(|e| format!("declare {name}: {e}"))?;
        let r = self.om.declare_func_in_func(fid, self.fb.func);
        self.fmod_refs.insert(name, r);
        Ok(r)
    }

    /// Numeric-mode carrier of a slot (mirrors v_wide but asserts Numeric).
    fn v_num(&mut self, slot: u32) -> Result<cranelift_codegen::ir::Value, String> {
        // The i32 surface (e.g. i32 bit ops) rides the plain scalar var —
        // same machine representation as the I32 carrier.
        match self.reps[slot as usize] {
            SlotRep::Wide(v) => Ok(self.fb.use_var(v)),
            SlotRep::Scalar(v) => Ok(self.fb.use_var(v)),
            _ => Err(format!("slot {slot} is not a numeric carrier")),
        }
    }

    fn def_num(&mut self, slot: u32, val: cranelift_codegen::ir::Value) -> Result<(), String> {
        // An I32-target conversion (e.g. `.as(i32)`) lands on the plain
        // scalar slot — the machine representation is the same variable.
        match self.reps[slot as usize] {
            SlotRep::Wide(v) => {
                self.fb.def_var(v, val);
                Ok(())
            }
            SlotRep::Scalar(v) if self.fb.func.dfg.value_type(val) == types::I32 => {
                self.fb.def_var(v, val);
                Ok(())
            }
            _ => Err(format!("slot {slot} is not a numeric carrier")),
        }
    }

    /// (min, max) inclusive range of a signed/unsigned integer NumTy as
    /// I64 constants (the math domain).
    fn int_range(
        &mut self,
        ty: NumTy,
    ) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
        let (lo, hi): (i64, u64) = match ty {
            NumTy::I8 => (i8::MIN as i64, i8::MAX as u64),
            NumTy::I32 => (i32::MIN as i64, i32::MAX as u64),
            NumTy::U8 => (0, u8::MAX as u64),
            NumTy::U32 => (0, u32::MAX as u64),
            NumTy::I64 => (i64::MIN, i64::MAX as u64),
            NumTy::U64 => (0, u64::MAX),
            _ => unreachable!("int_range on float"),
        };
        (
            self.fb.ins().iconst(types::I64, lo),
            self.fb.ins().iconst(types::I64, hi as i64),
        )
    }

    /// Widen a carrier value into the I64 math domain (sign/zero-extended
    /// per the type's signedness).
    fn num_to_i64(
        &mut self,
        v: cranelift_codegen::ir::Value,
        ty: NumTy,
    ) -> cranelift_codegen::ir::Value {
        // An I64 carrier is already the math domain (a same-type extend is
        // invalid CLIF); I32 carriers widen by signedness (the carrier
        // holds the sign/zero-extended pattern by construction).
        if self.fb.func.dfg.value_type(v) == types::I64 {
            return v;
        }
        if matches!(ty, NumTy::U8 | NumTy::U32) {
            self.fb.ins().uextend(types::I64, v)
        } else {
            self.fb.ins().sextend(types::I64, v)
        }
    }

    /// Reduce an in-range I64 value back onto the type's carrier,
    /// restoring the sign/zero-extended invariant.
    fn i64_to_carrier(
        &mut self,
        v64: cranelift_codegen::ir::Value,
        ty: NumTy,
    ) -> cranelift_codegen::ir::Value {
        match ty {
            NumTy::I64 | NumTy::U64 => v64,
            NumTy::I8 | NumTy::I32 | NumTy::U8 | NumTy::U32 | NumTy::F32 | NumTy::F64 => {
                self.fb.ins().ireduce(types::I32, v64)
            }
        }
    }

    /// Trap when `cond`; carries `reason` when `mode.trap_carries_reason()`.
    fn num_trap_on_reason(&mut self, cond: cranelift_codegen::ir::Value, reason: u32) {
        self.branch_to_trap_on(cond, reason);
    }

    /// Range-check an I64-domain value against the int type's bounds and
    /// reduce to the carrier (checked narrowing / arithmetic result).
    fn checked_reduce_with_reason(
        &mut self,
        v64: cranelift_codegen::ir::Value,
        ty: NumTy,
        reason: u32,
    ) -> cranelift_codegen::ir::Value {
        let (lo, hi) = self.int_range(ty);
        let unsigned = matches!(ty, NumTy::U8 | NumTy::U32 | NumTy::U64);
        let below = if unsigned {
            // Unsigned domains: below-zero is impossible in u64; the low
            // bound is 0 — compare unsigned against 0 not needed.
            let zero = self.fb.ins().iconst(types::I64, 0);
            self.icmp_bool(IntCC::UnsignedLessThan, v64, zero)
        } else {
            self.icmp_bool(IntCC::SignedLessThan, v64, lo)
        };
        let above = if unsigned {
            self.icmp_bool(IntCC::UnsignedGreaterThan, v64, hi)
        } else {
            self.icmp_bool(IntCC::SignedGreaterThan, v64, hi)
        };
        let bad = self.fb.ins().bor(below, above);
        self.num_trap_on_reason(bad, reason);
        self.i64_to_carrier(v64, ty)
    }

    /// Float lanes: bitcast an I32/I64 carrier to F32/F64.
    fn num_f(
        &mut self,
        v: cranelift_codegen::ir::Value,
        ty: NumTy,
    ) -> cranelift_codegen::ir::Value {
        match ty {
            NumTy::F32 => self.fb.ins().bitcast(types::F32, MemFlags::new(), v),
            NumTy::F64 => self.fb.ins().bitcast(types::F64, MemFlags::new(), v),
            _ => unreachable!("num_f on int"),
        }
    }

    /// Bitcast an F32/F64 value back onto its carrier.
    fn f_to_carrier(&mut self, f: cranelift_codegen::ir::Value) -> cranelift_codegen::ir::Value {
        if self.fb.func.dfg.value_type(f) == types::F32 {
            self.fb.ins().bitcast(types::I32, MemFlags::new(), f)
        } else {
            self.fb.ins().bitcast(types::I64, MemFlags::new(), f)
        }
    }

    /// Emission of one typed numeric binary op (operands on carriers).
    fn emit_num_bin(
        &mut self,
        op: NumOp,
        ty: NumTy,
        dst: u32,
        lhs: u32,
        rhs: u32,
    ) -> Result<(), String> {
        use NumOp::*;
        let l = self.v_num(lhs)?;
        let r = self.v_num(rhs)?;
        // Comparison result goes to the Bool scalar slot.
        let is_cmp = matches!(op, Lt | Le | Gt | Ge | Eq | Ne);
        if ty.is_float() {
            let lf = self.num_f(l, ty);
            let rf = self.num_f(r, ty);
            use cranelift_codegen::ir::condcodes::FloatCC::*;
            if is_cmp {
                let cc = match op {
                    Lt => LessThan,
                    Le => LessThanOrEqual,
                    Gt => GreaterThan,
                    Ge => GreaterThanOrEqual,
                    Eq => Equal,
                    _ => NotEqual,
                };
                let b = self.fb.ins().fcmp(cc, lf, rf);
                let bw = self.fb.ins().uextend(types::I32, b);
                return self.def_scalar(dst, bw);
            }
            let val = match op {
                Add => self.fb.ins().fadd(lf, rf),
                Sub => self.fb.ins().fsub(lf, rf),
                Mul => self.fb.ins().fmul(lf, rf),
                Div => {
                    // Frozen: divisor == ±0.0 traps DivByZero (legacy
                    // engine parity; -0.0 == 0.0 under fcmp Equal).
                    let z = match ty {
                        NumTy::F32 => self.fb.ins().f32const(0.0),
                        _ => self.fb.ins().f64const(0.0),
                    };
                    let bz = self.fb.ins().fcmp(Equal, rf, z);
                    let bz_w = self.fb.ins().uextend(types::I32, bz);
                    self.branch_to_trap_on(bz_w, crate::typed_entry::TRAP_DIV_ZERO);
                    self.fb.ins().fdiv(lf, rf)
                }
                Rem => {
                    // CLIF has no float remainder — call the CRT fmod
                    // (identical fmod semantics to Rust's `%`).
                    let fr = self.fmod_ref(ty)?;
                    let call = self.fb.ins().call(fr, &[lf, rf]);
                    self.fb.inst_results(call)[0]
                }
                _ => unreachable!("float bit op"),
            };
            let carrier = self.f_to_carrier(val);
            return self.def_num(dst, carrier);
        }
        // Integer lanes: compute in the I64 domain, range-check, reduce.
        let l64 = self.num_to_i64(l, ty);
        let r64 = self.num_to_i64(r, ty);
        if is_cmp {
            use IntCC::*;
            let cc = match op {
                Lt => {
                    if Self::unsigned_ty(ty) {
                        UnsignedLessThan
                    } else {
                        SignedLessThan
                    }
                }
                Le => {
                    if Self::unsigned_ty(ty) {
                        UnsignedLessThanOrEqual
                    } else {
                        SignedLessThanOrEqual
                    }
                }
                Gt => {
                    if Self::unsigned_ty(ty) {
                        UnsignedGreaterThan
                    } else {
                        SignedGreaterThan
                    }
                }
                Ge => {
                    if Self::unsigned_ty(ty) {
                        UnsignedGreaterThanOrEqual
                    } else {
                        SignedGreaterThanOrEqual
                    }
                }
                Eq => Equal,
                _ => NotEqual,
            };
            let b = self.icmp_bool(cc, l64, r64);
            return self.def_scalar(dst, b);
        }
        let val64 = match op {
            Add => {
                // The wrapped result alone cannot detect overflow
                // (MAX+1 == MIN) — the room technique per signedness.
                let (lo, hi) = self.int_range(ty);
                let unsigned = Self::unsigned_ty(ty);
                let ovf = if unsigned {
                    // a + b > uMAX  <=>  b != 0 && a > uMAX - b
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    let bz = self.icmp_bool(IntCC::NotEqual, r64, zero);
                    let room = self.fb.ins().isub(hi, r64);
                    let a_gt = self.icmp_bool(IntCC::UnsignedGreaterThan, l64, room);
                    let p1 = self.fb.ins().band(bz, a_gt);
                    p1
                } else {
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    let room_pos = self.fb.ins().isub(hi, r64);
                    let b_nn = self.icmp_bool(IntCC::SignedGreaterThanOrEqual, r64, zero);
                    let a_gt = self.icmp_bool(IntCC::SignedGreaterThan, l64, room_pos);
                    let ovf_pos = self.fb.ins().band(b_nn, a_gt);
                    let room_neg = self.fb.ins().isub(lo, r64);
                    let b_neg = self.icmp_bool(IntCC::SignedLessThan, r64, zero);
                    let a_lt = self.icmp_bool(IntCC::SignedLessThan, l64, room_neg);
                    let ovf_neg = self.fb.ins().band(b_neg, a_lt);
                    self.fb.ins().bor(ovf_pos, ovf_neg)
                };
                self.num_trap_on_reason(ovf, crate::typed_entry::TRAP_ADD_OVERFLOW);
                self.fb.ins().iadd(l64, r64)
            }
            Sub => {
                let (lo, hi) = self.int_range(ty);
                let unsigned = Self::unsigned_ty(ty);
                let ovf = if unsigned {
                    // a - b < 0  <=>  b != 0 && a < b (unsigned)
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    let bz = self.icmp_bool(IntCC::NotEqual, r64, zero);
                    let a_lt = self.icmp_bool(IntCC::UnsignedLessThan, l64, r64);
                    self.fb.ins().band(bz, a_lt)
                } else {
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    let room_pos = self.fb.ins().iadd(hi, r64);
                    let b_np = self.icmp_bool(IntCC::SignedLessThanOrEqual, r64, zero);
                    let a_gt = self.icmp_bool(IntCC::SignedGreaterThan, l64, room_pos);
                    let ovf_pos = self.fb.ins().band(b_np, a_gt);
                    let room_neg = self.fb.ins().iadd(lo, r64);
                    let b_pos = self.icmp_bool(IntCC::SignedGreaterThan, r64, zero);
                    let a_lt = self.icmp_bool(IntCC::SignedLessThan, l64, room_neg);
                    let ovf_neg = self.fb.ins().band(b_pos, a_lt);
                    self.fb.ins().bor(ovf_pos, ovf_neg)
                };
                self.num_trap_on_reason(ovf, crate::typed_entry::TRAP_SUB_OVERFLOW);
                self.fb.ins().isub(l64, r64)
            }
            Mul => {
                // Overflow detection via the high half: signed —
                // smulhi != arithmetic-shift(low, 63); unsigned —
                // umulhi != 0. (2^64 domain; no i128 lane exists.)
                let unsigned = Self::unsigned_ty(ty);
                let lo_prod = self.fb.ins().imul(l64, r64);
                let ovf = if unsigned {
                    let hi_prod = self.fb.ins().umulhi(l64, r64);
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    self.icmp_bool(IntCC::NotEqual, hi_prod, zero)
                } else {
                    let hi_prod = self.fb.ins().smulhi(l64, r64);
                    let k63 = self.fb.ins().iconst(types::I64, 63);
                    let low_sext = self.fb.ins().sshr(lo_prod, k63);
                    self.icmp_bool(IntCC::NotEqual, hi_prod, low_sext)
                };
                self.num_trap_on_reason(ovf, crate::typed_entry::TRAP_MUL_OVERFLOW);
                lo_prod
            }
            Div | Rem => {
                // Guards: b == 0 → DivByZero; signed MIN/-1 → overflow.
                let zero = self.fb.ins().iconst(types::I64, 0);
                let one = self.fb.ins().iconst(types::I64, 1);
                let bz = self.icmp_bool(IntCC::Equal, r64, zero);
                self.num_trap_on_reason(bz, crate::typed_entry::TRAP_DIV_ZERO);
                if !Self::unsigned_ty(ty) {
                    let (lo, _) = self.int_range(ty);
                    let m1 = self.fb.ins().iconst(types::I64, -1);
                    let is_m1 = self.icmp_bool(IntCC::Equal, r64, m1);
                    let is_min = self.icmp_bool(IntCC::Equal, l64, lo);
                    let bad = self.fb.ins().band(is_m1, is_min);
                    self.num_trap_on_reason(
                        bad,
                        if op == Div {
                            crate::typed_entry::TRAP_DIV_OVERFLOW
                        } else {
                            crate::typed_entry::TRAP_REM_OVERFLOW
                        },
                    );
                }
                // Sanitize: divisor 0/-1 never reaches the hardware op.
                let safe_z = self.fb.ins().select(bz, one, r64);
                let m1 = self.fb.ins().iconst(types::I64, -1);
                let bm1 = self.icmp_bool(IntCC::Equal, r64, m1);
                let safe = self.fb.ins().select(bm1, one, safe_z);
                if op == Div {
                    if Self::unsigned_ty(ty) {
                        self.fb.ins().udiv(l64, safe)
                    } else {
                        self.fb.ins().sdiv(l64, safe)
                    }
                } else if Self::unsigned_ty(ty) {
                    self.fb.ins().urem(l64, safe)
                } else {
                    self.fb.ins().srem(l64, safe)
                }
            }
            And => self.fb.ins().band(l64, r64),
            Or => self.fb.ins().bor(l64, r64),
            Xor => self.fb.ins().bxor(l64, r64),
            Shl | Shr => {
                // Frozen: the AMOUNT is checked (0 <= n < width); value
                // bits leaving the width are DISCARDED (no value check).
                let width: i64 = match ty {
                    NumTy::I8 | NumTy::U8 => 8,
                    NumTy::I32 | NumTy::U32 => 32,
                    NumTy::I64 | NumTy::U64 => 64,
                    _ => unreachable!("shift on float"),
                };
                let zero = self.fb.ins().iconst(types::I64, 0);
                let w = self.fb.ins().iconst(types::I64, width);
                let neg = self.icmp_bool(IntCC::SignedLessThan, r64, zero);
                let ge_w = self.icmp_bool(IntCC::SignedGreaterThanOrEqual, r64, w);
                let bad = self.fb.ins().bor(neg, ge_w);
                self.num_trap_on_reason(bad, crate::typed_entry::TRAP_ADD_OVERFLOW);
                // Sanitize the amount (the traps above fired already; safe
                // value only keeps the hardware op in-range).
                let safe = self.fb.ins().select(neg, zero, r64);
                let safe = {
                    let w1 = self.fb.ins().iconst(types::I64, width - 1);
                    self.fb.ins().select(ge_w, w1, safe)
                };
                if op == Shl {
                    let shifted = self.fb.ins().ishl(l64, safe);
                    // Restore the width invariant: discard high bits.
                    match ty {
                        NumTy::I8 => {
                            let k = self.fb.ins().iconst(types::I64, 56);
                            let low = self.fb.ins().ishl(shifted, k);
                            self.fb.ins().sshr(low, k)
                        }
                        NumTy::U8 => {
                            let mask = self.fb.ins().iconst(types::I64, 0xFF);
                            self.fb.ins().band(shifted, mask)
                        }
                        NumTy::I32 => {
                            let k = self.fb.ins().iconst(types::I64, 32);
                            let low = self.fb.ins().ishl(shifted, k);
                            self.fb.ins().sshr(low, k)
                        }
                        NumTy::U32 => {
                            let mask = self.fb.ins().iconst(types::I64, 0xFFFF_FFFF);
                            self.fb.ins().band(shifted, mask)
                        }
                        _ => shifted,
                    }
                } else if Self::unsigned_ty(ty) {
                    self.fb.ins().ushr(l64, safe)
                } else {
                    self.fb.ins().sshr(l64, safe)
                }
            }
            _ => unreachable!("non-numeric op"),
        };
        let reduce_reason = match op {
            Add => crate::typed_entry::TRAP_ADD_OVERFLOW,
            Sub => crate::typed_entry::TRAP_SUB_OVERFLOW,
            Mul => crate::typed_entry::TRAP_MUL_OVERFLOW,
            Div => crate::typed_entry::TRAP_DIV_OVERFLOW,
            Rem => crate::typed_entry::TRAP_REM_OVERFLOW,
            _ => crate::typed_entry::TRAP_ADD_OVERFLOW,
        };
        let carrier = self.checked_reduce_with_reason(val64, ty, reduce_reason);
        self.def_num(dst, carrier)
    }

    fn unsigned_ty(ty: NumTy) -> bool {
        matches!(ty, NumTy::U8 | NumTy::U32 | NumTy::U64)
    }

    /// Typed negation (signed checked / float sign flip).
    fn emit_num_neg(&mut self, ty: NumTy, dst: u32, operand: u32) -> Result<(), String> {
        let v = self.v_num(operand)?;
        if ty.is_float() {
            let f = self.num_f(v, ty);
            let neg = self.fb.ins().fneg(f);
            let carrier = self.f_to_carrier(neg);
            return self.def_num(dst, carrier);
        }
        let v64 = self.num_to_i64(v, ty);
        let (lo, _) = self.int_range(ty);
        let is_min = self.icmp_bool(IntCC::Equal, v64, lo);
        self.num_trap_on_reason(is_min, crate::typed_entry::TRAP_NEG_OVERFLOW);
        let neg = self.fb.ins().ineg(v64);
        let carrier = self.i64_to_carrier(neg, ty);
        self.def_num(dst, carrier)
    }

    /// The frozen conversion matrix (T-01 §3): int widen (sign/zero
    /// extend, never traps), int narrow/resign (checked), int→float
    /// (round-to-nearest), float→int (NaN/±Inf/out-of-range checked,
    /// truncation toward zero), f32→f64 exact, f64→f32 round-to-nearest
    /// with finite-overflow trap.
    fn emit_num_conv(&mut self, dst: u32, src: u32) -> Result<(), String> {
        let st = self.slot_num_ty(src)?;
        let dt = self.slot_num_ty(dst)?;
        let v = self.v_num(src)?;
        // int → int
        if !st.is_float() && !dt.is_float() {
            let v64 = self.num_to_i64(v, st);
            if st == dt {
                return self.def_num(dst, v);
            }
            let carrier =
                self.checked_reduce_with_reason(v64, dt, crate::typed_entry::TRAP_ADD_OVERFLOW);
            return self.def_num(dst, carrier);
        }
        // int → float: round-to-nearest via convert; never traps.
        if !st.is_float() && dt.is_float() {
            let v64 = self.num_to_i64(v, st);
            let f = if Self::unsigned_ty(st) {
                if dt == NumTy::F32 {
                    self.fb.ins().fcvt_from_uint(types::F32, v64)
                } else {
                    self.fb.ins().fcvt_from_uint(types::F64, v64)
                }
            } else if dt == NumTy::F32 {
                self.fb.ins().fcvt_from_sint(types::F32, v64)
            } else {
                self.fb.ins().fcvt_from_sint(types::F64, v64)
            };
            let carrier = self.f_to_carrier(f);
            return self.def_num(dst, carrier);
        }
        // float → int: NaN/±Inf/range checked, truncation toward zero.
        if st.is_float() && !dt.is_float() {
            let f = self.num_f(v, st);
            let zero_f = if st == NumTy::F32 {
                self.fb.ins().f32const(0.0)
            } else {
                self.fb.ins().f64const(0.0)
            };
            use cranelift_codegen::ir::condcodes::FloatCC::*;
            let eq0 = self.fb.ins().fcmp(Equal, f, zero_f);
            let ne0 = self.fb.ins().fcmp(NotEqual, f, zero_f);
            // NaN: f != f.
            let f2 = if st == NumTy::F32 {
                self.fb.ins().bitcast(types::F32, MemFlags::new(), v)
            } else {
                self.fb.ins().bitcast(types::F64, MemFlags::new(), v)
            };
            let f_ne = self.fb.ins().fcmp(NotEqual, f2, f);
            let nan = self.fb.ins().band(f_ne, f_ne);
            let nan_w = self.fb.ins().uextend(types::I32, nan);
            self.num_trap_on_reason(nan_w, crate::typed_entry::TRAP_FLOAT_TO_INT);
            let _ = (eq0, ne0);
            // Range bounds as exact float constants per destination width.
            let (lo_f, hi_f) = Self::conv_bounds(st, dt);
            let lo_v = if st == NumTy::F32 {
                self.fb.ins().f32const(lo_f as f32)
            } else {
                self.fb.ins().f64const(lo_f)
            };
            let hi_v = if st == NumTy::F32 {
                self.fb.ins().f32const(hi_f as f32)
            } else {
                self.fb.ins().f64const(hi_f)
            };
            let below = self.fb.ins().fcmp(LessThan, f, lo_v);
            let above = self.fb.ins().fcmp(GreaterThanOrEqual, f, hi_v);
            let bad = self.fb.ins().bor(below, above);
            let bad_w = self.fb.ins().uextend(types::I32, bad);
            self.num_trap_on_reason(bad_w, crate::typed_entry::TRAP_FLOAT_TO_INT);
            let i64v = if Self::unsigned_ty(dt) {
                self.fb.ins().fcvt_to_uint_sat(types::I64, f)
            } else {
                self.fb.ins().fcvt_to_sint_sat(types::I64, f)
            };
            let carrier = self.i64_to_carrier(i64v, dt);
            return self.def_num(dst, carrier);
        }
        // float → float: same-type identity keeps raw carrier;
        // f32→f64 exact; f64→f32 round-to-nearest with a
        // finite-overflow trap (a finite input whose result is ±Inf).
        if st == dt {
            return self.def_num(dst, v);
        }
        let f = self.num_f(v, st);
        let out = if dt == NumTy::F64 {
            self.fb.ins().fpromote(types::F64, f)
        } else {
            let (d, good) = guarded_fdemote(&mut self.fb, f);
            let finite_overflow = self.fb.ins().icmp_imm(IntCC::Equal, good, 0);
            let finite_overflow_w = self.fb.ins().uextend(types::I32, finite_overflow);
            self.num_trap_on_reason(finite_overflow_w, crate::typed_entry::TRAP_FLOAT_OVERFLOW);
            d
        };
        let carrier = self.f_to_carrier(out);
        self.def_num(dst, carrier)
    }

    /// Exact float bound constants for float→int checks: (low_inclusive,
    /// high_exclusive) in the SOURCE float width; truncation toward zero
    /// keeps every value in [low, high) in range.
    fn conv_bounds(st: NumTy, dt: NumTy) -> (f64, f64) {
        let (lo, hi): (i128, i128) = match dt {
            NumTy::I8 => (i8::MIN as i128, i8::MAX as i128 + 1),
            NumTy::I32 => (i32::MIN as i128, i32::MAX as i128 + 1),
            NumTy::I64 => (i64::MIN as i128, i64::MAX as i128 + 1),
            NumTy::U8 => (0, u8::MAX as i128 + 1),
            NumTy::U32 => (0, u32::MAX as i128 + 1),
            NumTy::U64 => (0, u64::MAX as u128 as i128),
            _ => unreachable!("conv_bounds on float dst"),
        };
        if st == NumTy::F32 {
            (lo as f64, hi as f64)
        } else {
            (lo as f64, hi as f64)
        }
    }

    fn slot_num_ty(&self, slot: u32) -> Result<NumTy, String> {
        let ty = self
            .slots
            .get(slot as usize)
            .map(|s| s.ty)
            .ok_or_else(|| format!("slot {slot} missing"))?;
        let t = self
            .unit
            .types
            .get(ty as usize)
            .ok_or_else(|| format!("type {ty} missing"))?;
        Ok(match t {
            MirType::I8 => NumTy::I8,
            MirType::I32 => NumTy::I32,
            MirType::U8 => NumTy::U8,
            MirType::U32 => NumTy::U32,
            MirType::I64 => NumTy::I64,
            MirType::U64 => NumTy::U64,
            MirType::F32 => NumTy::F32,
            MirType::F64 => NumTy::F64,
            other => return Err(format!("slot {slot} type {other:?} is not numeric")),
        })
    }

    /// `brif(cond → trap, else cont)`; the continuation is sealed with its
    /// single predecessor and becomes the current block. The all-exit
    /// sweep runs ONLY on the trap arm (freeze §2): a guard that does not
    /// fire must leave every buffer live. Scalar-only functions (empty
    /// sweep) keep the pre-870 two-block shape — their objects stay
    /// byte-identical. In TYPED mode the trap arm carries a bounded reason
    /// code into the typed trap helper (PLAN-891: a named trap frame, never
    /// an exit-70 guess).
    fn branch_to_trap_on(&mut self, cond: cranelift_codegen::ir::Value, reason: u32) {
        if self.mode == LowerMode::Stateful {
            let fail = self.ensure_status_fail_block();
            let cont = self.fb.create_block();
            let code = self.fb.ins().iconst(
                types::I32,
                i64::from(crate::config::STATUS_TRAP_BASE) - i64::from(reason),
            );
            self.fb.ins().brif(cond, fail, &[code.into()], cont, &[]);
            self.fb.seal_block(cont);
            self.fb.switch_to_block(cont);
            return;
        }
        if self.mode.trap_carries_reason() {
            let (trap, _) = self.ensure_typed_trap_block();
            let cont = self.fb.create_block();
            let r = self.fb.ins().iconst(types::I32, reason as i64);
            self.fb.ins().brif(cond, trap, &[r.into()], cont, &[]);
            self.fb.seal_block(cont);
            self.fb.switch_to_block(cont);
            return;
        }
        let trap = self.ensure_trap_block();
        let cont = self.fb.create_block();
        if !self.sweep_live {
            self.fb.ins().brif(cond, trap, &[], cont, &[]);
            self.fb.seal_block(cont);
            self.fb.switch_to_block(cont);
            return;
        }
        let pre = self.fb.create_block();
        self.fb.ins().brif(cond, pre, &[], cont, &[]);
        self.fb.seal_block(cont);
        self.fb.seal_block(pre);
        self.fb.switch_to_block(pre);
        let _ = self.emit_exit_sweep(None);
        self.fb.ins().jump(trap, &[]);
        self.fb.switch_to_block(cont);
    }

    fn ensure_typed_trap_block(&mut self) -> (cranelift_codegen::ir::Block, FuncRef) {
        if let Some((b, h)) = self.typed_trap_block {
            return (b, h);
        }
        let helper = self
            .typed_ref("mn_typed_trap")
            .expect("mn_typed_trap declaration cannot fail");
        let blk = self.fb.create_block();
        self.fb.append_block_param(blk, types::I32);
        self.typed_trap_block = Some((blk, helper));
        (blk, helper)
    }

    fn checked_add(
        &mut self,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let sum = self.fb.ins().iadd(a, b);
        let zero = self.fb.ins().iconst(types::I32, 0);
        let max = self.fb.ins().iconst(types::I32, i32::MAX as i64);
        let min = self.fb.ins().iconst(types::I32, i32::MIN as i64);
        let room_pos = self.fb.ins().isub(max, b);
        let b_nonneg = self.icmp_bool(IntCC::SignedGreaterThanOrEqual, b, zero);
        let a_gt_room = self.icmp_bool(IntCC::SignedGreaterThan, a, room_pos);
        let ovf_pos = self.fb.ins().band(b_nonneg, a_gt_room);
        let room_neg = self.fb.ins().isub(min, b);
        let b_neg = self.icmp_bool(IntCC::SignedLessThan, b, zero);
        let a_lt_room = self.icmp_bool(IntCC::SignedLessThan, a, room_neg);
        let ovf_neg = self.fb.ins().band(b_neg, a_lt_room);
        let ovf = self.fb.ins().bor(ovf_pos, ovf_neg);
        self.branch_to_trap_on(ovf, crate::typed_entry::TRAP_ADD_OVERFLOW);
        sum
    }

    fn checked_sub(
        &mut self,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let diff = self.fb.ins().isub(a, b);
        let zero = self.fb.ins().iconst(types::I32, 0);
        let max = self.fb.ins().iconst(types::I32, i32::MAX as i64);
        let min = self.fb.ins().iconst(types::I32, i32::MIN as i64);
        let room_pos = self.fb.ins().iadd(max, b);
        let b_nonpos = self.icmp_bool(IntCC::SignedLessThanOrEqual, b, zero);
        let a_gt_room = self.icmp_bool(IntCC::SignedGreaterThan, a, room_pos);
        let ovf_pos = self.fb.ins().band(b_nonpos, a_gt_room);
        let room_neg = self.fb.ins().iadd(min, b);
        let b_pos = self.icmp_bool(IntCC::SignedGreaterThan, b, zero);
        let a_lt_room = self.icmp_bool(IntCC::SignedLessThan, a, room_neg);
        let ovf_neg = self.fb.ins().band(b_pos, a_lt_room);
        let ovf = self.fb.ins().bor(ovf_pos, ovf_neg);
        self.branch_to_trap_on(ovf, crate::typed_entry::TRAP_SUB_OVERFLOW);
        diff
    }

    fn checked_mul(
        &mut self,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let a64 = self.fb.ins().sextend(types::I64, a);
        let b64 = self.fb.ins().sextend(types::I64, b);
        let r64 = self.fb.ins().imul(a64, b64);
        let r32 = self.fb.ins().ireduce(types::I32, r64);
        let back = self.fb.ins().sextend(types::I64, r32);
        let ovf = self.icmp_bool(IntCC::NotEqual, r64, back);
        self.branch_to_trap_on(ovf, crate::typed_entry::TRAP_MUL_OVERFLOW);
        r32
    }

    fn checked_neg(&mut self, a: cranelift_codegen::ir::Value) -> cranelift_codegen::ir::Value {
        let min = self.fb.ins().iconst(types::I32, i32::MIN as i64);
        let is_min = self.icmp_bool(IntCC::Equal, a, min);
        self.branch_to_trap_on(is_min, crate::typed_entry::TRAP_NEG_OVERFLOW);
        self.fb.ins().ineg(a)
    }

    /// `a / b` with pre-target guards: the divisor is sanitized so the
    /// hardware `sdiv` never sees 0 or −1; the exact quotient is selected
    /// back; the fixed trap rules (b == 0, MIN / −1) branch to trap70.
    fn guarded_sdiv(
        &mut self,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let zero = self.fb.ins().iconst(types::I32, 0);
        let one = self.fb.ins().iconst(types::I32, 1);
        let m1 = self.fb.ins().iconst(types::I32, -1);
        let min = self.fb.ins().iconst(types::I32, i32::MIN as i64);
        let bz = self.icmp_bool(IntCC::Equal, b, zero);
        let safe_bz = self.fb.ins().select(bz, one, b);
        let bm1 = self.icmp_bool(IntCC::Equal, b, m1);
        let safe = self.fb.ins().select(bm1, one, safe_bz);
        let raw = self.fb.ins().sdiv(a, safe);
        let neg = self.fb.ins().ineg(a);
        let q = self.fb.ins().select(bm1, neg, raw);
        let a_min = self.icmp_bool(IntCC::Equal, a, min);
        let m1_min = self.fb.ins().band(bm1, a_min);
        if self.mode.trap_carries_reason() {
            // PLAN-891: the two trap causes carry DISTINCT bounded reasons.
            self.branch_to_trap_on(bz, crate::typed_entry::TRAP_DIV_ZERO);
            self.branch_to_trap_on(m1_min, crate::typed_entry::TRAP_DIV_OVERFLOW);
        } else {
            let bad = self.fb.ins().bor(bz, m1_min);
            self.branch_to_trap_on(bad, 0);
        }
        q
    }

    /// `a % b` with the same pre-target guards; MIN % −1 traps per the
    /// scalar contract (unlike the host `%`).
    fn guarded_srem(
        &mut self,
        a: cranelift_codegen::ir::Value,
        b: cranelift_codegen::ir::Value,
    ) -> cranelift_codegen::ir::Value {
        let zero = self.fb.ins().iconst(types::I32, 0);
        let one = self.fb.ins().iconst(types::I32, 1);
        let m1 = self.fb.ins().iconst(types::I32, -1);
        let min = self.fb.ins().iconst(types::I32, i32::MIN as i64);
        let bz = self.icmp_bool(IntCC::Equal, b, zero);
        let safe_bz = self.fb.ins().select(bz, one, b);
        let bm1 = self.icmp_bool(IntCC::Equal, b, m1);
        let safe = self.fb.ins().select(bm1, one, safe_bz);
        let raw = self.fb.ins().srem(a, safe);
        // x % -1 == 0 in exact arithmetic; only the non-MIN runs select it.
        let z = self.fb.ins().iconst(types::I32, 0);
        let r = self.fb.ins().select(bm1, z, raw);
        let a_min = self.icmp_bool(IntCC::Equal, a, min);
        let m1_min = self.fb.ins().band(bm1, a_min);
        if self.mode.trap_carries_reason() {
            self.branch_to_trap_on(bz, crate::typed_entry::TRAP_DIV_ZERO);
            self.branch_to_trap_on(m1_min, crate::typed_entry::TRAP_REM_OVERFLOW);
        } else {
            let bad = self.fb.ins().bor(bz, m1_min);
            self.branch_to_trap_on(bad, 0);
        }
        r
    }

    fn trace_ref(&mut self, symbol: &str) -> Result<FuncRef, String> {
        if let Some(r) = self.trace_refs.get(symbol) {
            return Ok(*r);
        }
        if let Some(pos) = self.unit.imports.iter().position(|i| i.symbol == symbol) {
            if let Some(r) = self.import_refs.get(&(pos as u32)) {
                return Ok(*r);
            }
        }
        // Not in any table (bare Trace without a declared import): declare
        // the runtime symbol on demand — Linkage::Import, resolved by the
        // link inputs from the landed trace support library.
        let sig = trace_call_sig(self.conv);
        let id = self
            .om
            .declare_function(symbol, Linkage::Import, &sig)
            .map_err(|e| format!("declare {symbol}: {e}"))?;
        let r = self.om.declare_func_in_func(id, self.fb.func);
        self.trace_refs.insert(symbol.to_string(), r);
        Ok(r)
    }

    // ---- PLAN-870 runtime (ac_text_runtime / ac.runtime.text.v1) ------

    /// The static address of one Str const's bytes (fresh `symbol_value`
    /// per use — a cached SSA value must not cross blocks).
    fn lit_addr(&mut self, const_idx: u32) -> Result<Value, String> {
        let id = match self.lit_ids.get(&const_idx) {
            Some(id) => *id,
            None => {
                let bytes = match self.unit.consts.get(const_idx as usize) {
                    Some(MirConst::Str(b)) => b.clone(),
                    _ => return Err(format!("const {const_idx} is not a Str literal")),
                };
                let name = format!("mn8_lit_c{const_idx}");
                let id = self
                    .om
                    .declare_data(&name, Linkage::Local, false, false)
                    .map_err(|e| format!("declare literal {name}: {e}"))?;
                let mut desc = cranelift_module::DataDescription::new();
                desc.define(bytes.to_vec().into_boxed_slice());
                desc.set_align(1);
                self.om
                    .define_data(id, &desc)
                    .map_err(|e| format!("define literal {name}: {e}"))?;
                self.lit_ids.insert(const_idx, id);
                id
            }
        };
        let gv = self.om.declare_data_in_func(id, self.fb.func);
        Ok(self.fb.ins().symbol_value(types::I64, gv))
    }

    fn ensure_outlen(&mut self) -> StackSlot {
        *self.outlen_slot.get_or_insert_with(|| {
            self.fb.create_sized_stack_slot(StackSlotData::new(
                cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                4,
                2,
            ))
        })
    }

    /// Declare (once) and resolve one ac_rt_* runtime function.
    fn rt_ref(
        &mut self,
        sym: &'static str,
        params: &[types::Type],
        rets: &[types::Type],
    ) -> Result<FuncRef, String> {
        if let Some(r) = self.rt_refs.get(sym) {
            return Ok(*r);
        }
        let sig = Signature {
            call_conv: self.conv,
            params: params.iter().map(|t| AbiParam::new(*t)).collect(),
            returns: rets.iter().map(|t| AbiParam::new(*t)).collect(),
        };
        let id = self
            .om
            .declare_function(sym, Linkage::Import, &sig)
            .map_err(|e| format!("declare {sym}: {e}"))?;
        let r = self.om.declare_func_in_func(id, self.fb.func);
        self.rt_refs.insert(sym, r);
        Ok(r)
    }

    fn rt_free(&mut self, ptr: Value) {
        let r = self
            .rt_ref("ac_rt_own_free", &[types::I64], &[])
            .expect("own_free declaration cannot fail");
        self.fb.ins().call(r, &[ptr]);
    }

    /// ABI-C owned-buffer-out call: trailing `*mut i32` length/status
    /// slot; returns (ptr, len). A negative len is the caller's trap
    /// (`negative_guard`).
    fn abic_call(
        &mut self,
        sym: &'static str,
        params: &[types::Type],
        args: &[Value],
    ) -> Result<(Value, Value), String> {
        // The frozen ABI-C shape carries the trailing `*mut i32` out
        // channel as a REAL parameter (the shim's declared signature).
        let mut sig_params = params.to_vec();
        sig_params.push(types::I64);
        let r = self.rt_ref(sym, &sig_params, &[types::I64])?;
        let slot = self.ensure_outlen();
        let out_addr = self.fb.ins().stack_addr(types::I64, slot, 0);
        let mut argv = args.to_vec();
        argv.push(out_addr);
        // `ac_rt_*` shims keep their own ABI (no status word).
        let call = self.fb.ins().call(r, &argv);
        let ptr = self.fb.inst_results(call)[0];
        let len = self
            .fb
            .ins()
            .load(types::I32, MemFlags::trusted(), out_addr, 0);
        Ok((ptr, len))
    }

    /// Negative i32 → full-exit trap (a runtime text failure is trap70
    /// per freeze §5; the sweep at the branch frees partial state).
    fn negative_guard(&mut self, v: Value) -> Result<(), String> {
        let zero = self.fb.ins().iconst(types::I32, 0);
        let neg = self.icmp_bool(IntCC::SignedLessThan, v, zero);
        self.branch_to_trap_on(neg, 0);
        Ok(())
    }

    /// PLAN-1167: a negative status with a distinguishing trap reason, so a
    /// collection-runtime failure names its operation (`-1000-reason`).
    fn negative_guard_reason(&mut self, v: Value, reason: u32) -> Result<(), String> {
        let zero = self.fb.ins().iconst(types::I32, 0);
        let neg = self.icmp_bool(IntCC::SignedLessThan, v, zero);
        self.branch_to_trap_on(neg, reason);
        Ok(())
    }

    fn reject<T>(&self, code: &str, msg: &str) -> Result<T, String> {
        Err(format!("{code}: {msg}"))
    }

    fn emit_instr(&mut self, i: &MirInstr) -> Result<(), String> {
        match i {
            MirInstr::ForeignCall {
                declaration,
                dst,
                args,
                callbacks,
            } => {
                let foreign_abi = self.foreign_abi()?;
                let signature =
                    crate::foreign_lower::signature_for_abi(declaration, self.conv, foreign_abi)?;
                let id = self
                    .om
                    .declare_function(&declaration.function.symbol, Linkage::Import, &signature)
                    .map_err(|e| format!("declare foreign symbol: {e}"))?;
                let reference = self.om.declare_func_in_func(id, self.fb.func);
                if let Some(res) = declaration.resource() {
                    self.emit_resource_foreign_call(
                        res,
                        declaration,
                        reference,
                        *dst,
                        args,
                        callbacks,
                    )?;
                } else {
                    let mut values = Vec::new();
                    if let Some(symbol) = &declaration.context_symbol {
                        let data = self
                            .om
                            .declare_data(symbol, Linkage::Import, true, false)
                            .map_err(|e| format!("declare foreign context: {e}"))?;
                        let global = self.om.declare_data_in_func(data, self.fb.func);
                        values.push(self.fb.ins().global_value(types::I64, global));
                    }
                    for (slot, lane) in args.iter().zip(declaration.params()) {
                        let value = self.fb.use_var(self.v_scalar(*slot)?);
                        if *lane == ace_foreign_contract::LaneKind::Bool {
                            let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, value, 1);
                            let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                            self.foreign_failure_on(bad, status)?;
                            values.push(self.fb.ins().ireduce(types::I8, value));
                        } else {
                            values.push(value);
                        }
                    }
                    let bool_result = declaration.result() == ace_foreign_contract::LaneKind::Bool;
                    let result_type = if bool_result { types::I8 } else { types::I32 };
                    let result = if matches!(
                        declaration.function.form,
                        ace_foreign_contract::FnForm::Fallible { .. }
                    ) {
                        let slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            if bool_result { 1 } else { 4 },
                            if bool_result { 0 } else { 2 },
                        ));
                        values.push(self.fb.ins().stack_addr(types::I64, slot, 0));
                        let call = self.fb.ins().call(reference, &values);
                        let status = self.fb.inst_results(call)[0];
                        let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                        self.foreign_failure_on(bad, status)?;
                        // Out is consumed only on the success continuation.
                        self.fb.ins().stack_load(result_type, slot, 0)
                    } else {
                        let call = self.fb.ins().call(reference, &values);
                        self.fb.inst_results(call)[0]
                    };
                    let result = if bool_result {
                        let bad = self
                            .fb
                            .ins()
                            .icmp_imm(IntCC::UnsignedGreaterThan, result, 1);
                        let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                        self.foreign_failure_on(bad, status)?;
                        self.fb.ins().uextend(types::I32, result)
                    } else {
                        result
                    };
                    self.def_scalar(*dst, result)?;
                }
            }
            MirInstr::Const { dst, value } => {
                let ty = self.slot_ty(*dst);
                match self.unit.consts.get(*value as usize) {
                    Some(MirConst::I32(v)) => {
                        let val = self.fb.ins().iconst(types::I32, *v as i64);
                        self.def_scalar(*dst, val)?;
                    }
                    Some(MirConst::Bool(b)) => {
                        let val = self.fb.ins().iconst(types::I32, if *b { 1 } else { 0 });
                        self.def_scalar(*dst, val)?;
                    }
                    // PLAN-1097 T-03b（D-1097-18）: the nil literal is the
                    // zero Cell (no node, nothing owned).
                    Some(MirConst::Nil) if self.mode.wide_carriers() => {
                        let addr = self.agg_addr(*dst)?;
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        let flags = MemFlags::new();
                        self.fb.ins().store(flags, zero, addr, 0);
                        self.fb.ins().store(flags, zero, addr, 8);
                    }
                    // PLAN-870: Char crosses as its Unicode scalar value.
                    Some(MirConst::Char(c)) => {
                        let val = self.fb.ins().iconst(types::I32, *c as u32 as i64);
                        self.def_scalar(*dst, val)?;
                    }
                    // PLAN-870: one Str const serves both slot kinds — an
                    // OWNED slot materializes a fresh buffer (ledgered,
                    // `LIT` trace); a VIEW slot aliases the static bytes.
                    Some(MirConst::Str(bytes)) => match self.mir_type(ty)? {
                        MirType::Str => {
                            let addr = self.lit_addr(*value)?;
                            let len = self.fb.ins().iconst(types::I32, bytes.len() as i64);
                            let (p, l) = self.abic_call(
                                "ac_rt_own_from_lit",
                                &[types::I64, types::I32],
                                &[addr, len],
                            )?;
                            self.negative_guard(l)?;
                            self.replace_owned_text(*dst, p, l)?;
                        }
                        MirType::StrView => {
                            let addr = self.lit_addr(*value)?;
                            let len = self.fb.ins().iconst(types::I32, bytes.len() as i64);
                            self.def_pair(*dst, addr, len)?;
                        }
                        _ => {
                            return self.reject(
                                "mn.unsupported.const",
                                "Str constant into a non-text slot",
                            )
                        }
                    },
                    None => return Err(format!("out-of-range constant {value}")),
                    // PLAN-891 typed carriers: wide constants materialize
                    // their EXACT bit pattern (iconst over the raw bits —
                    // no host float conversion anywhere).
                    Some(MirConst::I64(v)) if self.mode.wide_carriers() => {
                        let val = self.fb.ins().iconst(types::I64, *v);
                        self.def_wide(*dst, val)?;
                    }
                    Some(MirConst::U64(v)) if self.mode.wide_carriers() => {
                        let val = self.fb.ins().iconst(types::I64, *v as i64);
                        self.def_wide(*dst, val)?;
                    }
                    Some(MirConst::F32Bits(b)) if self.mode.wide_carriers() => {
                        let val = self.fb.ins().iconst(types::I32, *b as i64);
                        self.def_wide(*dst, val)?;
                    }
                    Some(MirConst::F64Bits(b)) if self.mode.wide_carriers() => {
                        let val = self.fb.ins().iconst(types::I64, *b as i64);
                        self.def_wide(*dst, val)?;
                    }
                    // PLAN-961: narrow constants materialize sign/zero
                    // extended on the I32 carrier (Numeric lane only).
                    Some(MirConst::I8(v)) if self.mode.numeric_lane() => {
                        let val = self.fb.ins().iconst(types::I32, *v as i64);
                        self.def_wide(*dst, val)?;
                    }
                    Some(MirConst::U8(v)) if self.mode.numeric_lane() => {
                        let val = self.fb.ins().iconst(types::I32, *v as i64);
                        self.def_wide(*dst, val)?;
                    }
                    Some(MirConst::U32(v)) if self.mode.numeric_lane() => {
                        let val = self.fb.ins().iconst(types::I32, *v as i64);
                        self.def_wide(*dst, val)?;
                    }
                    // Wide numeric constants stay a controlled rejection
                    // (R2-N) on the legacy surface.
                    Some(_) => {
                        return Err(format!(
                            "constant {value} is a wide numeric value outside the mn surface"
                        ))
                    }
                }
            }
            MirInstr::Copy { dst, src } => {
                let ty = self.slot_ty(*src);
                match self.mir_type(ty)? {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let v = self.fb.use_var(self.v_scalar(*src)?);
                        self.def_scalar(*dst, v)?;
                    }
                    // PLAN-891: a wide copy moves the carrier — bitwise,
                    // no float round trip, sNaN payloads intact.
                    MirType::I64 | MirType::U64 | MirType::F64 if self.mode.wide_carriers() => {
                        let v = self.fb.use_var(self.v_wide(*src)?);
                        self.def_wide(*dst, v)?;
                    }
                    MirType::F32 if self.mode.wide_carriers() => {
                        let v = self.fb.use_var(self.v_wide(*src)?);
                        self.def_wide(*dst, v)?;
                    }
                    MirType::StrView => {
                        let p = self.use_ptr(*src)?;
                        let l = self.use_len(*src)?;
                        self.def_pair(*dst, p, l)?;
                    }
                    // PLAN-1097 T-03c: a runtime-owned cell (a parsed `Dyn`,
                    // a list, an object) copies as a SHARED reference —
                    // `let v = json.parse(..)` is this copy. Verify only
                    // reads the source here (no kill), and both slots are
                    // swept, so each releases its own reference.
                    MirType::Dyn
                    | MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Object { .. }
                        if self.mode.allows_collections() =>
                    {
                        let d = self.agg_addr(*dst)?;
                        let s = self.agg_addr(*src)?;
                        let r = self.coll_i32_call(
                            "mn_coll_share",
                            &[types::I64, types::I64],
                            &[d, s],
                        )?;
                        self.negative_guard_reason(r, 36)?;
                    }
                    MirType::Record(_) | MirType::RecordView(_) => {
                        // av.data/1 pure-value record copy (a resource
                        // record is not copyable — verify rejects; mn
                        // rejects defensively).
                        let paths = self.paths_of(ty);
                        if !paths.is_empty() {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "COPY of a resource record is not copy semantics",
                            );
                        }
                        let size = self.record_size_of(ty)?;
                        let d = self.agg_addr(*dst)?;
                        let s = self.agg_addr(*src)?;
                        self.copy_agg_bytes(d, s, size, ty);
                    }
                    // PLAN-961: numeric carriers copy bitwise on their
                    // machine variable (i8/u8/u32/f32 on I32; i64/u64/f64
                    // on I64 — exact bits, NaN payloads included).
                    MirType::I8
                    | MirType::U8
                    | MirType::U32
                    | MirType::I64
                    | MirType::U64
                    | MirType::F32
                    | MirType::F64 => {
                        let s = self.v_num(*src)?;
                        self.def_num(*dst, s)?;
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "COPY of an owned/non-copyable slot",
                        )
                    }
                }
            }
            MirInstr::Bin { op, dst, lhs, rhs } => {
                // PLAN-961: the typed numeric surface executes through the
                // carrier matrix (comparisons land on the Bool scalar).
                if let BinOp::Num { .. } = op {
                    let BinOp::Num { op: nop, ty } = op else {
                        unreachable!("checked above")
                    };
                    if self.mode.numeric_lane() {
                        self.emit_num_bin(*nop, *ty, *dst, *lhs, *rhs)?;
                        return Ok(());
                    }
                    return Err(
                        "mn.unsupported.num-op: the typed numeric surface requires the numeric emission lane"
                            .to_string(),
                    );
                }
                let a = self.fb.use_var(self.v_scalar(*lhs)?);
                let b = self.fb.use_var(self.v_scalar(*rhs)?);
                let r = match op {
                    BinOp::AddI32 => self.checked_add(a, b),
                    BinOp::SubI32 => self.checked_sub(a, b),
                    BinOp::MulI32 => self.checked_mul(a, b),
                    BinOp::DivI32 => self.guarded_sdiv(a, b),
                    BinOp::RemI32 => self.guarded_srem(a, b),
                    BinOp::LtI32 => self.icmp_bool(IntCC::SignedLessThan, a, b),
                    BinOp::LeI32 => self.icmp_bool(IntCC::SignedLessThanOrEqual, a, b),
                    BinOp::GtI32 => self.icmp_bool(IntCC::SignedGreaterThan, a, b),
                    BinOp::GeI32 => self.icmp_bool(IntCC::SignedGreaterThanOrEqual, a, b),
                    BinOp::EqI32 => self.icmp_bool(IntCC::Equal, a, b),
                    BinOp::NeI32 => self.icmp_bool(IntCC::NotEqual, a, b),
                    // Unreachable: the numeric branch above returns first.
                    BinOp::Num { .. } => unreachable!("numeric op handled above"),
                };
                self.def_scalar(*dst, r)?;
            }
            MirInstr::Un { op, dst, operand } => {
                match op {
                    UnOp::NegI32 => {
                        let x = self.fb.use_var(self.v_scalar(*operand)?);
                        let r = self.checked_neg(x);
                        self.def_scalar(*dst, r)?;
                    }
                    UnOp::NotBool => {
                        // Does not rely on a 0/1 precondition: compare to 0
                        // and widen — the result is strictly 0/1.
                        let x = self.fb.use_var(self.v_scalar(*operand)?);
                        let zero = self.fb.ins().iconst(types::I32, 0);
                        let r = self.icmp_bool(IntCC::Equal, x, zero);
                        self.def_scalar(*dst, r)?;
                    }
                    // PLAN-961: typed negation on the numeric lane.
                    UnOp::NegT { ty } => {
                        if self.mode.numeric_lane() {
                            self.emit_num_neg(*ty, *dst, *operand)?;
                        } else {
                            return Err(
                                "mn.unsupported.num-neg: the typed numeric surface requires the numeric emission lane"
                                    .to_string(),
                            );
                        }
                    }
                }
            }
            // PLAN-961: the frozen conversion matrix on the numeric lane.
            MirInstr::Conv { dst, src } => {
                if self.mode.numeric_lane() {
                    self.emit_num_conv(*dst, *src)?;
                } else {
                    return Err(
                        "mn.unsupported.conv: the numeric conversion matrix requires the numeric emission lane"
                            .to_string(),
                    );
                }
            }
            MirInstr::Call { callee, dst, args } => {
                let CalleeRef::Import(ii) = callee else {
                    return Err(
                        "direct Func callee in a unit — verify must reject this".to_string()
                    );
                };
                let imp = self
                    .unit
                    .imports
                    .get(*ii as usize)
                    .ok_or_else(|| format!("out-of-range import {ii}"))?;
                if let Some(service) = crate::acmod_host::age_service_id(&imp.symbol)
                    .filter(|_| self.mode == LowerMode::Stateful)
                {
                    return self.emit_host_call(service, imp.sig, args, *dst);
                }
                if self.unit.capabilities.iter().any(|c| c == "foreign.async") {
                    if let Some(rt_sym) = async_scope_builtin_rt_name(&imp.symbol, args.len()) {
                        let sig = self
                            .unit
                            .sig_of(imp.sig)
                            .ok_or_else(|| format!("import {ii} signature missing"))?
                            .clone();
                        let all_i32 = sig.params.iter().all(|p| {
                            self.mir_type(*p).is_ok_and(|t| matches!(t, MirType::I32))
                        }) && self
                            .mir_type(sig.result)
                            .is_ok_and(|t| matches!(t, MirType::I32));
                        if all_i32 {
                            let param_tys = vec![types::I32; args.len()];
                            let mut argv = Vec::with_capacity(args.len());
                            for a in args {
                                argv.push(self.fb.use_var(self.v_scalar(*a)?));
                            }
                            let rc = self.coll_i32_call(rt_sym, &param_tys, &argv)?;
                            self.def_scalar(*dst, rc)?;
                            return Ok(());
                        }
                    }
                }
                // PLAN-1172: checked after each `emit_checked_call` below.
                self.call_suspends = self.mode == LowerMode::Stateful
                    && crate::acmod_host::symbol_suspends(&imp.symbol);
                let sig = self
                    .unit
                    .sig_of(imp.sig)
                    .ok_or_else(|| format!("import {ii} signature missing"))?
                    .clone();
                let r = *self
                    .import_refs
                    .get(ii)
                    .ok_or_else(|| format!("out-of-range import {ii}"))?;
                // Marshal arguments per the frozen ABI (freeze §3).
                let mut argv: Vec<Value> = Vec::with_capacity(args.len() + 2);
                // PLAN-1165: every callee of the stateful lane takes the
                // same root first; a unit without one is a backend error.
                if self.mode == LowerMode::Stateful {
                    argv.push(
                        self.state
                            .ok_or_else(|| "stateful call without a state root".to_string())?,
                    );
                }
                let mut str_args: Vec<u32> = Vec::new();
                for (arg, pty) in args.iter().zip(sig.params.iter()) {
                    match self.mir_type(*pty)? {
                        MirType::I32 | MirType::Bool | MirType::Char => {
                            argv.push(self.fb.use_var(self.v_scalar(*arg)?));
                        }
                        // PLAN-891: wide arguments cross on their integer
                        // bit carrier — one machine value per argument.
                        MirType::I8
                        | MirType::U8
                        | MirType::U32
                        | MirType::I64
                        | MirType::U64
                        | MirType::F32
                        | MirType::F64
                            if self.mode.wide_carriers() =>
                        {
                            argv.push(self.fb.use_var(self.v_wide(*arg)?));
                        }
                        MirType::Str | MirType::StrView => {
                            argv.push(self.use_ptr(*arg)?);
                            argv.push(self.use_len(*arg)?);
                            if matches!(self.mir_type(*pty)?, MirType::Str) {
                                str_args.push(*arg);
                            }
                        }
                        // PLAN-1163 (T-03): a borrowed record parameter
                        // crosses as the caller's ADDRESS — a RecordView
                        // slot already holds that pointer (`View`), while
                        // an owned Record slot is the aggregate storage.
                        MirType::Record(_) => {
                            argv.push(self.agg_addr(*arg)?);
                        }
                        // PLAN-1097（011 真语料）/ PLAN-1190: a container or
                        // dynamic handle crosses the private ABI on its I64
                        // handle carrier (emit.rs, PLAN-946); the callee's
                        // param cell aliases it with owned=0, so the caller
                        // keeps ownership (no cross-unit free).
                        MirType::List(_)
                        | MirType::Variant(_)
                        | MirType::Dyn
                        | MirType::Object { .. }
                        | MirType::ExternHandle(_)
                        | MirType::Closure(_) => {
                            argv.push(self.list_bits(*arg)?);
                        }
                        MirType::RecordView(_) => {
                            argv.push(self.view_addr(*arg)?);
                        }
                        _ => {
                            return self.reject(
                                "mn.unsupported.param",
                                "call argument type outside the mn data/owned ABI",
                            )
                        }
                    }
                }
                // Owned text arguments transfer to the callee. Clear their
                // slots before storing the result, including when it reuses
                // an argument slot. Record storage transfers in place.
                for a in str_args {
                    self.zero_pair(a)?;
                }
                // Result marshalling (the record case appends the hidden
                // out-aggregate address).
                // PLAN-1165 B-3: does the callee lead its returns with the
                // status word? (A text leaf keeps `(ptr, len)`.)
                let channel = self.mode == LowerMode::Stateful
                    && crate::emit::stateful_carries_status(&self.unit, imp.sig);
                let result = self.mir_type(sig.result)?.clone();
                match result {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let call = self.emit_checked_call(r, &argv, channel)?;
                        let v = self.call_results(call, channel)[0];
                        self.def_scalar(*dst, v)?;
                    }
                    // PLAN-891: a wide result lands on its carrier slot.
                    MirType::I8
                    | MirType::U8
                    | MirType::U32
                    | MirType::I64
                    | MirType::U64
                    | MirType::F32
                    | MirType::F64
                        if self.mode.wide_carriers() =>
                    {
                        let call = self.emit_checked_call(r, &argv, channel)?;
                        let v = self.call_results(call, channel)[0];
                        self.def_wide(*dst, v)?;
                    }
                    MirType::Str | MirType::StrView => {
                        let call = self.emit_checked_call(r, &argv, channel)?;
                        let p = self.call_results(call, channel)[0];
                        let l = self.call_results(call, channel)[1];
                        if matches!(result, MirType::Str) {
                            self.replace_owned_text(*dst, p, l)?;
                        } else {
                            self.def_pair(*dst, p, l)?;
                        }
                    }
                    MirType::Record(_) | MirType::RecordView(_) => {
                        let out = self.agg_addr(*dst)?;
                        argv.push(out);
                        let _ = self.emit_checked_call(r, &argv, channel)?;
                    }
                    // PLAN-1097（025 真语料）/ PLAN-1190: a container or
                    // dynamic result hands its I64 node handle back
                    // (PLAN-946/1167 T-03). Non-zero handles arrive owned; a
                    // zero (`Nil`) handle lands as `owned = 0` so `validate`
                    // accepts the empty cell.
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        let call = self.emit_checked_call(r, &argv, channel)?;
                        let bits = self.call_results(call, channel)[0];
                        let addr = self.agg_addr(*dst)?;
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[addr]);
                        let flags = MemFlags::new();
                        self.fb.ins().store(flags, bits, addr, 0);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        let one = self.fb.ins().iconst(types::I64, 1);
                        let non_null = self.fb.ins().icmp(IntCC::NotEqual, bits, zero);
                        let owned = self.fb.ins().select(non_null, one, zero);
                        self.fb.ins().store(flags, owned, addr, 8);
                    }
                    // Unit has no value carrier. A stateful call still
                    // returns status, which must be checked before continuing.
                    MirType::Unit if self.mode.allows_unit_result(self.conv) => {
                        self.emit_checked_call(r, &argv, channel)?;
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.result",
                            "call result type outside the mn data/owned ABI",
                        )
                    }
                }
            }
            MirInstr::Trace { event } => {
                let r = self.trace_ref(event_symbol(*event))?;
                self.fb.ins().call(r, &[]); // result dropped — observation only
            }
            // ---- av.data/1 record instructions (PLAN-870 T-03) --------
            MirInstr::Aggregate {
                dst,
                record_ty,
                operands,
            } => {
                // split_units does not remap instruction-embedded type
                // refs (registered S-side gap): resolve the record through
                // the verify-guaranteed identity dst-slot-type ==
                // record_ty whenever the unit-local index dangles.
                let record_ty = self.resolve_record_ty(*record_ty, *dst)?;
                let r = match self.mir_type(record_ty)? {
                    MirType::Record(r) => r.clone(),
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "AGGREGATE of a non-record type",
                        )
                    }
                };
                let dst_addr = self.agg_addr(*dst)?;
                let layout = layout::record_layout(self.unit, record_ty, &r, &mut self.layouts)
                    .map_err(|e| format!("aggregate layout: {e:?}"))?;
                for (i, fd) in r.fields.iter().enumerate() {
                    let off = layout.field_off[i] as i32;
                    let op = operands[i];
                    match self.mir_type(fd.ty)?.clone() {
                        MirType::I32 | MirType::Bool | MirType::Char => {
                            let v = self.fb.use_var(self.v_scalar(op)?);
                            self.fb.ins().store(MemFlags::trusted(), v, dst_addr, off);
                        }
                        // PLAN-891: wide fields store their exact carrier
                        // width at the declaration-order aligned offset.
                        MirType::I64 | MirType::U64 | MirType::F64 => {
                            let v = self.fb.use_var(self.v_wide(op)?);
                            self.fb.ins().store(MemFlags::trusted(), v, dst_addr, off);
                        }
                        MirType::I8 | MirType::U8 | MirType::U32 | MirType::F32 => {
                            let v = self.fb.use_var(self.v_wide(op)?);
                            self.fb.ins().store(MemFlags::trusted(), v, dst_addr, off);
                        }
                        // Owned field: transfer — bytes in, source zeroed.
                        MirType::Str => {
                            let flags = MemFlags::trusted();
                            let p = self.use_ptr(op)?;
                            let l = self.use_len(op)?;
                            self.fb.ins().store(flags, p, dst_addr, off);
                            self.fb.ins().store(flags, l, dst_addr, off + 8);
                            self.zero_pair(op)?;
                        }
                        MirType::Record(_) => {
                            let src = self.agg_addr(op)?;
                            let tgt = self.addr_plus(dst_addr, off);
                            let size = self.record_size_of(fd.ty)?;
                            self.copy_agg_bytes(tgt, src, size, fd.ty);
                            // Resource-record field: transfer — zero the
                            // operand's Str paths.
                            let paths = self.paths_of(fd.ty);
                            let zero = self.fb.ins().iconst(types::I64, 0);
                            for p in paths {
                                let poff = self.path_offset_of(fd.ty, &p)? as i32;
                                self.fb.ins().store(MemFlags::trusted(), zero, src, poff);
                            }
                            self.zero_list_paths(src, fd.ty)?;
                        }
                        // PLAN-1097 T-03b（D-1097-16）/ PLAN-1190: a nested
                        // container or dynamic field takes the operand's Cell
                        // image whole (transfer in, operand zeroed).
                        MirType::List(_)
                        | MirType::Variant(_)
                        | MirType::Dyn
                        | MirType::Object { .. }
                        | MirType::ExternHandle(_)
                            if self.mode.wide_carriers() =>
                        {
                            let tgt = self.addr_plus(dst_addr, off);
                            let src = self.agg_addr(op)?;
                            self.copy_cell(src, tgt);
                            let zero = self.fb.ins().iconst(types::I64, 0);
                            let flags = MemFlags::trusted();
                            self.fb.ins().store(flags, zero, src, 0);
                            self.fb.ins().store(flags, zero, src, 8);
                        }
                        _ => {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "AGGREGATE field type outside the mn surface",
                            )
                        }
                    }
                }
            }
            MirInstr::FieldGet { dst, base, path } => {
                let base_ty = self.slot_ty(*base);
                let fty = self.path_ty_of(base_ty, path)?;
                let off = self.path_offset_of(base_ty, path)? as i32;
                let base_addr = self.view_addr(*base)?;
                match self.mir_type(fty)?.clone() {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let v = self
                            .fb
                            .ins()
                            .load(types::I32, MemFlags::trusted(), base_addr, off);
                        self.def_scalar(*dst, v)?;
                    }
                    // PLAN-891: wide fields load by exact carrier width.
                    MirType::I64 | MirType::U64 | MirType::F64 => {
                        let v = self
                            .fb
                            .ins()
                            .load(types::I64, MemFlags::trusted(), base_addr, off);
                        self.def_wide(*dst, v)?;
                    }
                    MirType::I8 | MirType::U8 | MirType::U32 | MirType::F32 => {
                        let v = self
                            .fb
                            .ins()
                            .load(types::I32, MemFlags::trusted(), base_addr, off);
                        self.def_wide(*dst, v)?;
                    }
                    // Field read = view (782): the pair copies out.
                    MirType::Str => match self.mir_type(self.slot_ty(*dst))? {
                        MirType::StrView => {
                            let flags = MemFlags::trusted();
                            let p = self.fb.ins().load(types::I64, flags, base_addr, off);
                            let l = self.fb.ins().load(types::I32, flags, base_addr, off + 8);
                            self.def_pair(*dst, p, l)?;
                        }
                        // PLAN-1170 T-05: a Str field read that lands in an
                        // OWNED Str slot (the data/collections field-read
                        // rule; the owned profile lands a view above) is a
                        // fresh owned copy. AV's `field_get_val` clones the
                        // field value and the root keeps its owner, so the
                        // same `ac_rt_own_clone` a `Clone` of a Str performs
                        // is the faithful lowering. It is never an alias of
                        // the field's buffer (a later drop would free twice).
                        MirType::Str => {
                            let flags = MemFlags::trusted();
                            let p = self.fb.ins().load(types::I64, flags, base_addr, off);
                            let l = self.fb.ins().load(types::I32, flags, base_addr, off + 8);
                            let (np, nl) = self.abic_call(
                                "ac_rt_own_clone",
                                &[types::I64, types::I32],
                                &[p, l],
                            )?;
                            self.negative_guard(nl)?;
                            self.replace_owned_text(*dst, np, nl)?;
                        }
                        _ => {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "a Str field read must land in an owned Str or a StrView slot",
                            )
                        }
                    },
                    MirType::Record(_) => {
                        let size = self.record_size_of(fty)?;
                        let d = self.agg_addr(*dst)?;
                        let s = self.addr_plus(base_addr, off);
                        self.copy_agg_bytes(d, s, size, fty);
                    }
                    // PLAN-1097 T-03b（D-1097-16）: a list field READ is a
                    // value copy — the runtime's checked reference copy
                    // into the destination's own image. (A borrowed
                    // `owned = 0` alias is not enough: the list-place ops
                    // retag the image they are given, so the reader's sweep
                    // would release the root's node.)
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                        if self.mode.wide_carriers() =>
                    {
                        if !matches!(
                            self.mir_type(self.slot_ty(*dst))?,
                            MirType::List(_)
                                | MirType::Variant(_)
                                | MirType::Dyn
                                | MirType::Object { .. }
                        ) {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "owned list field extraction must use FieldMove",
                            );
                        }
                        let d = self.agg_addr(*dst)?;
                        let sp = self.addr_plus(base_addr, off);
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[d]);
                        let r = self.coll_i32_call(
                            "mn_coll_clone",
                            &[types::I64, types::I64],
                            &[d, sp],
                        )?;
                        self.negative_guard_reason(r, 23)?;
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "field type outside the mn surface",
                        )
                    }
                }
            }
            MirInstr::FieldSet { root, path, value } => {
                let root_ty = self.slot_ty(*root);
                let fty = self.path_ty_of(root_ty, path)?;
                let off = self.path_offset_of(root_ty, path)? as i32;
                let root_addr = self.agg_addr(*root)?;
                let flags = MemFlags::trusted();
                match self.mir_type(fty)?.clone() {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let v = self.fb.use_var(self.v_scalar(*value)?);
                        self.fb.ins().store(flags, v, root_addr, off);
                    }
                    // PLAN-891: wide field replace stores the carrier bits
                    // (pure values — no buffer ownership to transfer).
                    MirType::I64 | MirType::U64 | MirType::F64 => {
                        let v = self.fb.use_var(self.v_wide(*value)?);
                        self.fb.ins().store(flags, v, root_addr, off);
                    }
                    MirType::I8 | MirType::U8 | MirType::U32 | MirType::F32 => {
                        let v = self.fb.use_var(self.v_wide(*value)?);
                        self.fb.ins().store(flags, v, root_addr, off);
                    }
                    // Owned field replace: free the old buffer, store the
                    // new pair, zero the value slot (transfer in).
                    MirType::Str => {
                        let old = self.fb.ins().load(types::I64, flags, root_addr, off);
                        let p = self.use_ptr(*value)?;
                        let l = self.use_len(*value)?;
                        self.fb.ins().store(flags, p, root_addr, off);
                        self.fb.ins().store(flags, l, root_addr, off + 8);
                        self.rt_free(old);
                        self.zero_pair(*value)?;
                    }
                    // Record field replace: free the old field's buffers,
                    // copy the new bytes, zero the source's paths.
                    MirType::Record(_) => {
                        let tgt = self.addr_plus(root_addr, off);
                        let src = self.agg_addr(*value)?;
                        let paths = self.paths_of(fty);
                        for p in &paths {
                            let poff = self.path_offset_of(fty, p)? as i32;
                            let old = self.fb.ins().load(types::I64, flags, tgt, poff);
                            self.rt_free(old);
                        }
                        self.drop_list_paths(tgt, fty)?;
                        let size = self.record_size_of(fty)?;
                        self.copy_agg_bytes(tgt, src, size, fty);
                        if !paths.is_empty() {
                            let zero = self.fb.ins().iconst(types::I64, 0);
                            for p in &paths {
                                let poff = self.path_offset_of(fty, p)? as i32;
                                self.fb.ins().store(flags, zero, src, poff);
                            }
                        }
                        self.zero_list_paths(src, fty)?;
                    }
                    // PLAN-1097 T-03b（D-1097-16）: nested list field
                    // replace — drop the old node, move the value's image
                    // in, zero the value slot (transfer in).
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                        if self.mode.wide_carriers() =>
                    {
                        let tgt = self.addr_plus(root_addr, off);
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[tgt]);
                        let src = self.agg_addr(*value)?;
                        self.copy_cell(src, tgt);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.fb.ins().store(flags, zero, src, 0);
                        self.fb.ins().store(flags, zero, src, 8);
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "field type outside the mn surface",
                        )
                    }
                }
            }
            // ---- av.owned/1 instructions (PLAN-870 T-04) --------------
            MirInstr::Clone { dst, src } => {
                let ty = self.slot_ty(*src);
                match self.mir_type(ty)?.clone() {
                    MirType::Str => {
                        let p = self.use_ptr(*src)?;
                        let l = self.use_len(*src)?;
                        let (np, nl) =
                            self.abic_call("ac_rt_own_clone", &[types::I64, types::I32], &[p, l])?;
                        self.negative_guard(nl)?;
                        self.replace_owned_text(*dst, np, nl)?;
                    }
                    MirType::Record(_) => {
                        let size = self.record_size_of(ty)?;
                        let d = self.agg_addr(*dst)?;
                        let s = self.agg_addr(*src)?;
                        self.copy_agg_bytes(d, s, size, ty);
                        // Null the temp's fields FIRST: a mid-clone failure
                        // frees only the fields cloned so far (the trap
                        // sweep reads dst, never src).
                        let paths = self.paths_of(ty);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        for p in &paths {
                            let off = self.path_offset_of(ty, p)? as i32;
                            self.fb.ins().store(MemFlags::trusted(), zero, d, off);
                        }
                        // One clone per Str path in DECLARATION order (the
                        // AV worklist's field order).
                        for p in &paths {
                            let off = self.path_offset_of(ty, p)? as i32;
                            let flags = MemFlags::trusted();
                            let sp = self.fb.ins().load(types::I64, flags, s, off);
                            let sl = self.fb.ins().load(types::I32, flags, s, off + 8);
                            let (np, nl) = self.abic_call(
                                "ac_rt_own_clone",
                                &[types::I64, types::I32],
                                &[sp, sl],
                            )?;
                            self.negative_guard(nl)?;
                            self.fb.ins().store(flags, np, d, off);
                            self.fb.ins().store(flags, nl, d, off + 8);
                        }
                        // PLAN-1097 T-03b（D-1097-16）: nested list leaves
                        // deep-copy through the runtime's checked reference
                        // copy (the byte copy aliased the source's nodes).
                        self.clone_list_paths(d, s, ty)?;
                    }
                    // PLAN-1167 T-03: a list/Dyn/place clone is the
                    // collections runtime's checked reference copy.
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::Place(_)
                    | MirType::Closure(_) => {
                        let d = self.agg_addr(*dst)?;
                        let sp = self.agg_addr(*src)?;
                        let r = self.coll_i32_call(
                            "mn_coll_clone",
                            &[types::I64, types::I64],
                            &[d, sp],
                        )?;
                        self.negative_guard_reason(r, 23)?;
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "CLONE of a copyable slot is not clone semantics",
                        )
                    }
                }
            }
            MirInstr::Move { dst, src } => {
                if self.unit.funcs[0].slots[*dst as usize].kind == SlotKind::Param {
                    return self.reject(
                        "mn.unsupported.instruction",
                        "ownership write into a parameter slot is outside the delivered adapter surface",
                    );
                }
                let ty = self.slot_ty(*src);
                match self.mir_type(ty)?.clone() {
                    // Whole-root transfer: bytes to dst (its old buffers
                    // free here — null-safe), source zeroed.
                    MirType::Str => {
                        if dst == src {
                            return Ok(());
                        }
                        let p = self.use_ptr(*src)?;
                        let l = self.use_len(*src)?;
                        self.replace_owned_text(*dst, p, l)?;
                        self.zero_pair(*src)?;
                    }
                    MirType::Record(_) => {
                        let paths = self.paths_of(ty);
                        let list_paths = self.list_paths_of(ty)?;
                        if paths.is_empty() && list_paths.is_empty() {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "MOVE of a copyable (pure) record is ownership-required",
                            );
                        }
                        let d = self.agg_addr(*dst)?;
                        let s = self.agg_addr(*src)?;
                        let flags = MemFlags::trusted();
                        // Dst's old buffers free first (entry-zeroed for
                        // locals/temps — null no-ops).
                        for p in &paths {
                            let off = self.path_offset_of(ty, p)? as i32;
                            let old = self.fb.ins().load(types::I64, flags, d, off);
                            self.rt_free(old);
                        }
                        self.drop_list_paths(d, ty)?;
                        let size = self.record_size_of(ty)?;
                        self.copy_agg_bytes(d, s, size, ty);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        for p in &paths {
                            let off = self.path_offset_of(ty, p)? as i32;
                            self.fb.ins().store(flags, zero, s, off);
                        }
                        self.zero_list_paths(s, ty)?;
                    }
                    // PLAN-1167 T-01b1 / PLAN-1190: the 16-byte Cell image
                    // transfers whole; the runtime owns the node behind `bits`.
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        if dst == src {
                            return Ok(());
                        }
                        let d = self.agg_addr(*dst)?;
                        let s = self.agg_addr(*src)?;
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[d]);
                        self.copy_cell(s, d);
                        let flags = MemFlags::new();
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.fb.ins().store(flags, zero, s, 0);
                        self.fb.ins().store(flags, zero, s, 8);
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "MOVE of a copyable/outside slot is ownership-required",
                        )
                    }
                }
            }
            MirInstr::View { dst, src } => {
                // The view roots the same buffer: pair copy (the byte
                // projection is the AV scalar range's exact image).
                let p = self.use_ptr(*src)?;
                let l = self.use_len(*src)?;
                self.def_pair(*dst, p, l)?;
            }
            MirInstr::MutRef { .. } | MirInstr::BorrowEnd { .. } => {
                // Verify-time exclusivity; zero runtime representation.
            }
            MirInstr::Drop { slot } => {
                let ty = self.slot_ty(*slot);
                match self.mir_type(ty)?.clone() {
                    MirType::Str => {
                        let p = self.use_ptr(*slot)?;
                        self.rt_free(p);
                        self.zero_pair(*slot)?;
                    }
                    MirType::Record(_) => {
                        let paths = self.paths_of(ty);
                        let addr = self.agg_addr(*slot)?;
                        let flags = MemFlags::trusted();
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        // Free in DECLARATION order (the AV worklist's
                        // field pop order), zero each freed field.
                        for p in &paths {
                            let off = self.path_offset_of(ty, p)? as i32;
                            let bp = self.fb.ins().load(types::I64, flags, addr, off);
                            self.rt_free(bp);
                            self.fb.ins().store(flags, zero, addr, off);
                        }
                        self.drop_list_paths(addr, ty)?;
                        self.zero_list_paths(addr, ty)?;
                    }
                    _ => {
                        return self
                            .reject("mn.unsupported.instruction", "DROP of a non-owned slot")
                    }
                }
            }
            MirInstr::FieldMove { dst, root, path } => {
                let root_ty = self.slot_ty(*root);
                let fty = self.path_ty_of(root_ty, path)?;
                let off = self.path_offset_of(root_ty, path)? as i32;
                // Resolve the base address along the parent segments.
                let addr = self.view_addr(*root)?;
                let flags = MemFlags::trusted();
                match self.mir_type(fty)?.clone() {
                    // Single extraction: bytes out, the leaf zeroed IN THE
                    // ROOT (through the pointer for param roots — the
                    // caller temp dies with the transfer).
                    MirType::Str => {
                        let p = self.fb.ins().load(types::I64, flags, addr, off);
                        let l = self.fb.ins().load(types::I32, flags, addr, off + 8);
                        self.replace_owned_text(*dst, p, l)?;
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.fb.ins().store(flags, zero, addr, off);
                    }
                    MirType::Record(_) => {
                        let size = self.record_size_of(fty)?;
                        let d = self.agg_addr(*dst)?;
                        let s = self.addr_plus(addr, off);
                        self.copy_agg_bytes(d, s, size, fty);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        for p in self.paths_of(fty) {
                            let poff = self.path_offset_of(fty, &p)? as i32;
                            self.fb.ins().store(flags, zero, s, poff);
                        }
                        self.zero_list_paths(s, fty)?;
                    }
                    // PLAN-1097 T-03b（D-1097-16）: a nested list leaf moves
                    // out whole (the root's image zeroed in place).
                    MirType::List(_) if self.mode.wide_carriers() => {
                        if !matches!(self.mir_type(self.slot_ty(*dst))?, MirType::List(_)) {
                            return self.reject(
                                "mn.unsupported.instruction",
                                "FIELDMOVE of a list field needs a list destination",
                            );
                        }
                        let d = self.agg_addr(*dst)?;
                        let s = self.addr_plus(addr, off);
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[d]);
                        self.copy_cell(s, d);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.fb.ins().store(flags, zero, s, 0);
                        self.fb.ins().store(flags, zero, s, 8);
                    }
                    _ => {
                        return self.reject(
                            "mn.unsupported.instruction",
                            "FIELDMOVE of a copyable field is ownership-required",
                        )
                    }
                }
            }
            MirInstr::StrLen { dst, view } => {
                let p = self.use_ptr(*view)?;
                let l = self.use_len(*view)?;
                let r =
                    self.rt_i32_call("ac_rt_text_scalars", &[types::I64, types::I32], &[p, l])?;
                self.negative_guard(r)?;
                self.def_scalar(*dst, r)?;
            }
            MirInstr::StrLenBytes { dst, view } => {
                // The pair's len IS the byte length (byte-projected views).
                let l = self.use_len(*view)?;
                self.def_scalar(*dst, l)?;
            }
            MirInstr::StrCharAt { dst, view, index } => {
                let p = self.use_ptr(*view)?;
                let l = self.use_len(*view)?;
                let ix = self.fb.use_var(self.v_scalar(*index)?);
                let r = self.rt_i32_call(
                    "ac_rt_char_at",
                    &[types::I64, types::I32, types::I32],
                    &[p, l, ix],
                )?;
                self.negative_guard(r)?;
                self.def_scalar(*dst, r)?;
            }
            MirInstr::StrSlice {
                dst,
                view,
                start,
                end,
            } => {
                let p = self.use_ptr(*view)?;
                let l = self.use_len(*view)?;
                let s = self.fb.use_var(self.v_scalar(*start)?);
                let e = self.fb.use_var(self.v_scalar(*end)?);
                let (np, nl) = self.abic_call(
                    "ac_rt_text_slice",
                    &[types::I64, types::I32, types::I32, types::I32],
                    &[p, l, s, e],
                )?;
                self.negative_guard(nl)?;
                // ac_rt_text_slice returns a borrowed view into the original
                // text. Its previous address has no destructor right.
                self.def_pair(*dst, np, nl)?;
            }
            MirInstr::StrConcat { dst, lhs, rhs } => {
                let ap = self.use_ptr(*lhs)?;
                let al = self.use_len(*lhs)?;
                let bp = self.use_ptr(*rhs)?;
                let bl = self.use_len(*rhs)?;
                let (np, nl) = self.abic_call(
                    "ac_rt_own_concat",
                    &[types::I64, types::I32, types::I64, types::I32],
                    &[ap, al, bp, bl],
                )?;
                self.negative_guard(nl)?;
                self.replace_owned_text(*dst, np, nl)?;
            }
            MirInstr::StrToOwned { dst, view } => {
                // The view's byte range is exact — a fresh copy of it is
                // own_from_lit over those bytes.
                let p = self.use_ptr(*view)?;
                let l = self.use_len(*view)?;
                let (np, nl) =
                    self.abic_call("ac_rt_own_from_lit", &[types::I64, types::I32], &[p, l])?;
                self.negative_guard(nl)?;
                self.replace_owned_text(*dst, np, nl)?;
            }
            MirInstr::StrFromChar { dst, ch } => {
                // PLAN-975 B1: char (scalar on the I32 channel) -> fresh
                // owned 1-scalar UTF-8 buffer.
                let v = self.v_scalar(*ch)?;
                let x = self.fb.use_var(v);
                let (np, nl) = self.abic_call("ac_rt_own_from_char", &[types::I32], &[x])?;
                self.negative_guard(nl)?;
                self.replace_owned_text(*dst, np, nl)?;
            }
            // Render the checked integer lane as decimal owned text; a text
            // input copies (a display leaf of a `str` is the text itself).
            MirInstr::TextDisplay { dst, src } => {
                if matches!(
                    self.unit.types.get(self.slot_ty(*src) as usize),
                    Some(MirType::Str | MirType::StrView)
                ) {
                    let (p, l) = (self.use_ptr(*src)?, self.use_len(*src)?);
                    let (np, nl) = self.abic_call(
                        "ac_rt_own_clone",
                        &[types::I64, types::I32],
                        &[p, l],
                    )?;
                    self.negative_guard(nl)?;
                    self.replace_owned_text(*dst, np, nl)?;
                    return Ok(());
                }
                // PLAN-1175 (V-02, D-1097-25): `Dyn` text display on the
                // stateful lane reads the actual boxed leaf kind (raw text,
                // int, float, f32, bool) through `mn_json_display` and traps
                // with reason 34 (`-1034`) on non-displayable aggregates / bad
                // descriptors — never masking the leaf as a fake integer.
                if self.mode == LowerMode::Stateful
                    && matches!(
                        self.unit.types.get(self.slot_ty(*src) as usize),
                        Some(MirType::Dyn)
                    )
                {
                    let bits = self.list_bits(*src)?;
                    let (words, _, _) = self.json_statics()?;
                    let ptr_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                        cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let len_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                        cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                        4,
                        2,
                    ));
                    let out_ptr = self.fb.ins().stack_addr(types::I64, ptr_slot, 0);
                    let out_len = self.fb.ins().stack_addr(types::I64, len_slot, 0);
                    let r = self.coll_i32_call(
                        "mn_json_display",
                        &[types::I64, types::I64, types::I64, types::I64],
                        &[bits, out_ptr, out_len, words],
                    )?;
                    self.negative_guard_reason(r, 34)?;
                    let flags = MemFlags::new();
                    let np = self.fb.ins().load(types::I64, flags, out_ptr, 0);
                    let nl = self.fb.ins().load(types::I32, flags, out_len, 0);
                    self.replace_owned_text(*dst, np, nl)?;
                    return Ok(());
                }
                let (symbol, ty, value) = match self.unit.types.get(self.slot_ty(*src) as usize) {
                    Some(MirType::I32) => {
                        let value = self.v_scalar(*src)?;
                        ("ac_rt_own_display_i32", types::I32, self.fb.use_var(value))
                    }
                    Some(MirType::I8 | MirType::U8) => {
                        let value = self.v_wide(*src)?;
                        ("ac_rt_own_display_i32", types::I32, self.fb.use_var(value))
                    }
                    Some(MirType::U32) => {
                        let value = self.v_wide(*src)?;
                        let bits = self.fb.use_var(value);
                        let widened = self.fb.ins().uextend(types::I64, bits);
                        ("ac_rt_own_display_u64", types::I64, widened)
                    }
                    Some(MirType::I64 | MirType::U64) => {
                        let symbol = if matches!(
                            self.unit.types[self.slot_ty(*src) as usize],
                            MirType::I64
                        ) {
                            "ac_rt_own_display_i64"
                        } else {
                            "ac_rt_own_display_u64"
                        };
                        let value = self.v_wide(*src)?;
                        (symbol, types::I64, self.fb.use_var(value))
                    }
                    Some(MirType::Bool) => {
                        // `true`/`false`, exactly what the interpreter renders.
                        let value = self.v_scalar(*src)?;
                        ("ac_rt_own_display_bool", types::I32, self.fb.use_var(value))
                    }
                    Some(MirType::F32) => {
                        // PLAN-1097（011/025 真语料）：float display leaf —
                        // shortest round-trip fixed decimal on the I32
                        // carrier bits (text runtime `ac_rt_own_display_f32`).
                        let value = self.v_wide(*src)?;
                        (
                            "ac_rt_own_display_f32",
                            types::I32,
                            self.fb.use_var(value),
                        )
                    }
                    Some(MirType::F64) => {
                        // PLAN-1190 (T-04b, 003-converter): f64 display leaf
                        // matching AV `fmt_console_f64` (`ac_rt_own_console_f64`).
                        let value = self.v_wide(*src)?;
                        (
                            "ac_rt_own_console_f64",
                            types::I64,
                            self.fb.use_var(value),
                        )
                    }
                    _ => return Err("native text display requires an integer input".into()),
                };
                let (np, nl) = self.abic_call(symbol, &[ty], &[value])?;
                self.negative_guard(nl)?;
                self.replace_owned_text(*dst, np, nl)?;
            }
            MirInstr::StrCmp { eq, dst, lhs, rhs } => {
                let ap = self.use_ptr(*lhs)?;
                let al = self.use_len(*lhs)?;
                let bp = self.use_ptr(*rhs)?;
                let bl = self.use_len(*rhs)?;
                let sym = if *eq {
                    "ac_rt_text_eq"
                } else {
                    "ac_rt_text_ne"
                };
                let r = self.rt_i32_call(
                    sym,
                    &[types::I64, types::I32, types::I64, types::I32],
                    &[ap, al, bp, bl],
                )?;
                self.negative_guard(r)?;
                self.def_scalar(*dst, r)?;
            }
            MirInstr::CharToCodepoint { dst, ch } => {
                // Char IS its codepoint in the mn representation.
                let v = self.fb.use_var(self.v_scalar(*ch)?);
                self.def_scalar(*dst, v)?;
            }
            MirInstr::CharFromCodepoint { dst, code } => {
                let c = self.fb.use_var(self.v_scalar(*code)?);
                let r = self.rt_i32_call("ac_rt_char_from_codepoint", &[types::I32], &[c])?;
                self.negative_guard(r)?;
                self.def_scalar(*dst, r)?;
            }
            // ---- PLAN-1167 T-01b1: the scalar-element list bridge --------
            // The collections runtime owns the nodes; the lane only moves
            // `Cell { bits, owned }` images. str/record elements need the
            // owned-node interop and stay refused by name (T-01b2).
            MirInstr::ListNew { dst, cap, .. } if self.mode.allows_collections() => {
                let addr = self.agg_addr(*dst)?;
                let cap = self.fb.ins().iconst(types::I64, i64::from(*cap));
                let r = self.coll_i32_call(
                    "mn_coll_list_new",
                    &[types::I64, types::I64],
                    &[addr, cap],
                )?;
                self.negative_guard_reason(r, 11)?;
                if self.mode == LowerMode::Stateful {
                    // PLAN-1097 T-03c: bind the list to its descriptor so the
                    // JSON runtime knows the element type of an immediate cell.
                    let bits = self.fb.ins().load(types::I64, MemFlags::new(), addr, 0);
                    self.bind_node_type(bits, 3, 1, self.slot_ty(*dst), 31)?;
                }
            }
            MirInstr::ListLen { dst, src } if self.mode.allows_collections() => {
                let bits = self.list_bits(*src)?;
                let r = self.coll_i32_call("mn_coll_list_len", &[types::I64], &[bits])?;
                self.negative_guard_reason(r, 12)?;
                self.def_scalar(*dst, r)?;
            }
            MirInstr::ListPush { root, value } if self.mode.allows_collections() => {
                let bits = self.list_bits(*root)?;
                let len = self.coll_i32_call("mn_coll_list_len", &[types::I64], &[bits])?;
                self.negative_guard(len)?;
                let elem = self.element_cell(*value)?;
                let r = self.coll_i32_call(
                    "mn_coll_list_insert",
                    &[types::I64, types::I32, types::I64],
                    &[bits, len, elem],
                )?;
                self.negative_guard(r)?;
            }
            MirInstr::ListInsert { root, index, value } if self.mode.allows_collections() => {
                // PLAN-1097（025 真语料）：the checked `insert(i, v)` form —
                // the same runtime entry ListPush uses, with the source index.
                let bits = self.list_bits(*root)?;
                let idx = self.index_i32(*index)?;
                let elem = self.element_cell(*value)?;
                let r = self.coll_i32_call(
                    "mn_coll_list_insert",
                    &[types::I64, types::I32, types::I64],
                    &[bits, idx, elem],
                )?;
                self.negative_guard(r)?;
            }
            MirInstr::ListSet { root, index, value } if self.mode.allows_collections() => {
                let bits = self.list_bits(*root)?;
                let idx = self.index_i32(*index)?;
                let cell = self.element_cell(*value)?;
                let r = self.coll_i32_call(
                    "mn_coll_list_set",
                    &[types::I64, types::I32, types::I64],
                    &[bits, idx, cell],
                )?;
                self.negative_guard_reason(r, 13)?;
            }
            MirInstr::ListGet { dst, base, index } if self.mode.allows_collections() => {
                let bits = self.list_bits(*base)?;
                let idx = self.index_i32(*index)?;
                let out = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, out, 0);
                let r = self.coll_i32_call(
                    "mn_coll_list_get",
                    &[types::I64, types::I64, types::I32],
                    &[addr, bits, idx],
                )?;
                self.negative_guard_reason(r, 14)?;
                // PLAN-1097 T-03e（D-1097-15 缺口 2）: the element Cell is
                // read-backed, not word-backed. `mn_coll_list_get` retains the
                // element (the copy is the borrow), so a `str` element copies
                // its bytes into a fresh owned buffer and a `List`/`Dyn`
                // element adopts the retained reference — `def_element`'s
                // raw-word view could only answer scalars and refused every
                // `str`/record element by name (`T-01b2`). 031-paint's
                // `pxs[i]` is exactly this read.
                self.def_element_from_cell(*dst, addr)?;
            }
            MirInstr::ListRemove { dst, root, index } if self.mode.allows_collections() => {
                // PLAN-1097 T-03b: `remove` transfers the element out of the
                // list, so the destination takes the cell image (a `str`
                // element is copied into an owned node, a list/Dyn element
                // takes the reference) — not the borrowed `def_element` view
                // ListGet uses.
                let bits = self.list_bits(*root)?;
                let idx = self.index_i32(*index)?;
                let out = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, out, 0);
                let r = self.coll_i32_call(
                    "mn_coll_list_remove",
                    &[types::I64, types::I64, types::I32],
                    &[addr, bits, idx],
                )?;
                self.negative_guard(r)?;
                self.def_element_from_cell(*dst, addr)?;
            }
            // ---- PLAN-1167 T-03: the list-place chain --------------------
            MirInstr::ListPlace { dst, base, index } if self.mode == LowerMode::Stateful => {
                let bits = self.list_bits(*base)?;
                let idx = self.index_i32(*index)?;
                let out = self.agg_addr(*dst)?;
                let r = self.coll_i32_call(
                    "mn_coll_place_mint",
                    &[types::I64, types::I64, types::I32],
                    &[out, bits, idx],
                )?;
                self.negative_guard_reason(r, 15)?;
            }
            MirInstr::PlaceGet { dst, src } if self.mode == LowerMode::Stateful => {
                let place = self.agg_addr(*src)?;
                let bits = self.fb.ins().load(types::I64, MemFlags::new(), place, 0);
                let cell = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
                let r = self.coll_i32_call(
                    "mn_coll_place_get",
                    &[types::I64, types::I64],
                    &[addr, bits],
                )?;
                self.negative_guard_reason(r, 16)?;
                self.def_element_from_cell(*dst, addr)?;
            }
            MirInstr::PlaceSet { place, value } if self.mode == LowerMode::Stateful => {
                let place_addr = self.agg_addr(*place)?;
                let value_cell = self.element_cell(*value)?;
                let r = self.coll_i32_call(
                    "mn_coll_place_set",
                    &[types::I64, types::I64],
                    &[place_addr, value_cell],
                )?;
                self.negative_guard_reason(r, 17)?;
            }
            // ---- PLAN-1167 T-03: the Dyn surface (packed type identity) ---
            MirInstr::DynPack { dst, src } if self.mode == LowerMode::Stateful => {
                // `src` is the TYPED value (e.g. an i32 slot): it is packed
                // through an element Cell, not addressed as an aggregate.
                let d = self.agg_addr(*dst)?;
                let sp = self.element_cell(*src)?;
                let ty = self.slot_ty(*src);
                let words = self.dyn_words(ty)?;
                let w: Vec<Value> = words
                    .iter()
                    .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                    .collect();
                let r = self.coll_i32_call(
                    "mn_coll_dyn_pack",
                    &[types::I64, types::I64, types::I64, types::I64, types::I64, types::I64],
                    &[d, sp, w[0], w[1], w[2], w[3]],
                )?;
                // DynPack retains its payload. The lowering scratch owns
                // a separate reference, including on a failed pack.
                self.drop_cell(sp)?;
                self.negative_guard_reason(r, 18)?;
            }
            MirInstr::DynIs { dst, src, ty } if self.mode == LowerMode::Stateful => {
                let bits = self.list_bits(*src)?;
                let words = self.dyn_words(*ty)?;
                let w: Vec<Value> = words
                    .iter()
                    .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                    .collect();
                let r = self.coll_i32_call(
                    "mn_coll_dyn_is",
                    &[types::I64, types::I64, types::I64, types::I64, types::I64],
                    &[bits, w[0], w[1], w[2], w[3]],
                )?;
                let zero = self.fb.ins().iconst(types::I32, 0);
                let bad = self.fb.ins().icmp(IntCC::SignedLessThan, r, zero);
                let fail = self.ensure_status_fail_block();
                let cont = self.fb.create_block();
                self.fb.ins().brif(bad, fail, &[r.into()], cont, &[]);
                self.fb.switch_to_block(cont);
                self.fb.seal_block(cont);
                let truth = self.fb.ins().icmp_imm(IntCC::NotEqual, r, 0);
                let truth = self.fb.ins().uextend(types::I32, truth);
                self.def_scalar(*dst, truth)?;
            }
            MirInstr::DynTake { dst, src, ty } if self.mode == LowerMode::Stateful => {
                let tag_reason: u32 = 19;
                // The destination is the TYPED slot, not a Cell: the runtime
                // writes a scratch Cell, then the value lands per its shape.
                let cell = self.scratch_cell();
                let d = self.fb.ins().stack_addr(types::I64, cell, 0);
                let bits = self.list_bits(*src)?;
                let words = self.dyn_words(*ty)?;
                let w: Vec<Value> = words
                    .iter()
                    .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                    .collect();
                let r = self.coll_i32_call(
                    "mn_coll_dyn_take",
                    &[types::I64, types::I64, types::I64, types::I64, types::I64, types::I64],
                    &[d, bits, w[0], w[1], w[2], w[3]],
                )?;
                if let MirType::List(list_ref) = self.mir_type(*ty)?.clone() {
                    if matches!(self.mir_type(list_ref.elem)?, MirType::Dyn) {
                        if let Some(helper) = self.ensure_dyn_list_to_dyn_list(*ty)? {
                            let zero = self.fb.ins().iconst(types::I32, 0);
                            let ok_direct =
                                self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r, zero);
                            let done_blk = self.fb.create_block();
                            let fb_blk = self.fb.create_block();
                            self.fb.ins().brif(ok_direct, done_blk, &[], fb_blk, &[]);
                            self.fb.seal_block(fb_blk);

                            self.fb.switch_to_block(fb_blk);
                            let call = self.fb.ins().call(helper, &[d, bits]);
                            let r2 = self.fb.inst_results(call)[0];
                            self.negative_guard_reason(r2, tag_reason)?;
                            let d_bits =
                                self.fb.ins().load(types::I64, MemFlags::new(), d, 0);
                            self.bind_node_type(d_bits, 3, 1, *ty, 31)?;
                            self.fb.ins().jump(done_blk, &[]);
                            self.fb.seal_block(done_blk);
                            self.fb.switch_to_block(done_blk);
                        } else {
                            self.negative_guard_reason(r, tag_reason)?;
                        }
                    } else {
                        // PLAN-1190 (T-06, Design 69 r2): match AV `dyn_materialize_to`
                        // when a `List<Dyn>` (e.g. an empty `children: []` literal or
                        // boxed element list) is taken as a concrete `List<T>`.
                        let zero = self.fb.ins().iconst(types::I32, 0);
                        let ok_direct =
                            self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r, zero);
                        let done_blk = self.fb.create_block();
                        let fb_blk = self.fb.create_block();
                        self.fb.ins().brif(ok_direct, done_blk, &[], fb_blk, &[]);
                        self.fb.seal_block(fb_blk);

                        self.fb.switch_to_block(fb_blk);
                        let jw = crate::collections_layout::json_words(&self.unit)
                            .map_err(|e| format!("dyn_take list fallback json_words: {e}"))?;
                        let lw: Vec<Value> = jw
                            .list
                            .iter()
                            .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                            .collect();
                        let src_list_cell = self.scratch_cell();
                        let src_list_addr = self.fb.ins().stack_addr(types::I64, src_list_cell, 0);
                        let r2 = self.coll_i32_call(
                            "mn_coll_dyn_take",
                            &[types::I64, types::I64, types::I64, types::I64, types::I64, types::I64],
                            &[src_list_addr, bits, lw[0], lw[1], lw[2], lw[3]],
                        )?;
                        self.negative_guard_reason(r2, 19)?;
                        let src_list_bits =
                            self.fb.ins().load(types::I64, MemFlags::new(), src_list_addr, 0);
                        let len = self.coll_i32_call(
                            "mn_coll_list_len",
                            &[types::I64],
                            &[src_list_bits],
                        )?;
                        self.negative_guard_reason(len, 19)?;
                        let cap = self.fb.ins().sextend(types::I64, len);
                        let r_new = self.coll_i32_call(
                            "mn_coll_list_new",
                            &[types::I64, types::I64],
                            &[d, cap],
                        )?;
                        self.negative_guard_reason(r_new, 19)?;
                        let d_bits = self.fb.ins().load(types::I64, MemFlags::new(), d, 0);
                        self.bind_node_type(d_bits, 3, 1, *ty, 31)?;

                        let elem_words = self.dyn_words(list_ref.elem)?;
                        let ew: Vec<Value> = elem_words
                            .iter()
                            .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                            .collect();
                        let elem_obj_helper =
                            if let MirType::Object { elem: val_ty } = self.mir_type(list_ref.elem)?.clone() {
                                self.ensure_dyn_record_to_object(val_ty)?
                            } else {
                                None
                            };
                        let idx_var = self.fb.declare_var(types::I32);
                        self.fb.def_var(idx_var, zero);
                        let loop_hdr = self.fb.create_block();
                        let loop_body = self.fb.create_block();
                        let loop_done = self.fb.create_block();
                        self.fb.ins().jump(loop_hdr, &[]);

                        self.fb.switch_to_block(loop_hdr);
                        let cur_i = self.fb.use_var(idx_var);
                        let has_more = self.fb.ins().icmp(IntCC::SignedLessThan, cur_i, len);
                        self.fb.ins().brif(has_more, loop_body, &[], loop_done, &[]);
                        self.fb.seal_block(loop_body);
                        self.fb.seal_block(loop_done);

                        self.fb.switch_to_block(loop_body);
                        let item_dyn_cell = self.scratch_cell();
                        let item_dyn_addr = self.fb.ins().stack_addr(types::I64, item_dyn_cell, 0);
                        let r_get = self.coll_i32_call(
                            "mn_coll_list_get",
                            &[types::I64, types::I64, types::I32],
                            &[item_dyn_addr, src_list_bits, cur_i],
                        )?;
                        self.negative_guard_reason(r_get, 19)?;
                        let item_dyn_bits =
                            self.fb.ins().load(types::I64, MemFlags::new(), item_dyn_addr, 0);
                        let item_out_cell = self.scratch_cell();
                        let item_out_addr = self.fb.ins().stack_addr(types::I64, item_out_cell, 0);
                        let r_take = self.coll_i32_call(
                            "mn_coll_dyn_take",
                            &[types::I64, types::I64, types::I64, types::I64, types::I64, types::I64],
                            &[item_out_addr, item_dyn_bits, ew[0], ew[1], ew[2], ew[3]],
                        )?;
                        if let Some(helper) = elem_obj_helper {
                            let ok_elem =
                                self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r_take, zero);
                            let elem_ok_blk = self.fb.create_block();
                            let elem_fb_blk = self.fb.create_block();
                            self.fb.ins().brif(ok_elem, elem_ok_blk, &[], elem_fb_blk, &[]);
                            self.fb.seal_block(elem_fb_blk);

                            self.fb.switch_to_block(elem_fb_blk);
                            let r_obj_fb = self.coll_i32_call(
                                "mn_coll_dyn_take_object",
                                &[types::I64, types::I64],
                                &[item_out_addr, item_dyn_bits],
                            )?;
                            let ok_bare =
                                self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r_obj_fb, zero);
                            let elem_rec_blk = self.fb.create_block();
                            self.fb.ins().brif(ok_bare, elem_ok_blk, &[], elem_rec_blk, &[]);
                            self.fb.seal_block(elem_rec_blk);

                            self.fb.switch_to_block(elem_rec_blk);
                            let call = self.fb.ins().call(helper, &[item_out_addr, item_dyn_bits]);
                            let r_rec = self.fb.inst_results(call)[0];
                            let bad_rec = self.fb.ins().icmp(IntCC::SignedLessThan, r_rec, zero);
                            let elem_drop_fail = self.fb.create_block();
                            self.fb.ins().brif(bad_rec, elem_drop_fail, &[], elem_ok_blk, &[]);
                            self.fb.seal_block(elem_drop_fail);
                            self.fb.switch_to_block(elem_drop_fail);
                            self.drop_cell(item_dyn_addr)?;
                            self.negative_guard_reason(r_rec, 19)?;

                            self.fb.seal_block(elem_ok_blk);
                            self.fb.switch_to_block(elem_ok_blk);
                            self.drop_cell(item_dyn_addr)?;
                        } else {
                            self.drop_cell(item_dyn_addr)?;
                            self.negative_guard_reason(r_take, 19)?;
                        }
                        let r_ins = self.coll_i32_call(
                            "mn_coll_list_insert",
                            &[types::I64, types::I32, types::I64],
                            &[d_bits, cur_i, item_out_addr],
                        )?;
                        self.drop_cell(item_out_addr)?;
                        self.negative_guard_reason(r_ins, 19)?;
                        let next_i = self.fb.ins().iadd_imm(cur_i, 1);
                        self.fb.def_var(idx_var, next_i);
                        self.fb.ins().jump(loop_hdr, &[]);
                        self.fb.seal_block(loop_hdr);

                        self.fb.switch_to_block(loop_done);
                        self.drop_cell(src_list_addr)?;
                        self.fb.ins().jump(done_blk, &[]);
                        self.fb.seal_block(done_blk);

                        self.fb.switch_to_block(done_blk);
                    }
                } else if let MirType::Object { elem: val_ty } = self.mir_type(*ty)?.clone() {
                    // PLAN-1190 (W2 026): match AV `MirInstr::DynTake` when a
                    // bare `Object` or boxed declared `Record` is taken as `Object<Dyn>`.
                    let zero = self.fb.ins().iconst(types::I32, 0);
                    let ok_direct =
                        self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r, zero);
                    let done_blk = self.fb.create_block();
                    let fb_blk = self.fb.create_block();
                    self.fb.ins().brif(ok_direct, done_blk, &[], fb_blk, &[]);
                    self.fb.seal_block(fb_blk);

                    self.fb.switch_to_block(fb_blk);
                    let r_obj_fb = self.coll_i32_call(
                        "mn_coll_dyn_take_object",
                        &[types::I64, types::I64],
                        &[d, bits],
                    )?;
                    if let Some(helper) = self.ensure_dyn_record_to_object(val_ty)? {
                        let ok_bare =
                            self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r_obj_fb, zero);
                        let rec_blk = self.fb.create_block();
                        self.fb.ins().brif(ok_bare, done_blk, &[], rec_blk, &[]);
                        self.fb.seal_block(rec_blk);

                        self.fb.switch_to_block(rec_blk);
                        let call = self.fb.ins().call(helper, &[d, bits]);
                        let r2 = self.fb.inst_results(call)[0];
                        self.negative_guard_reason(r2, tag_reason)?;
                        self.fb.ins().jump(done_blk, &[]);
                    } else {
                        self.negative_guard_reason(r_obj_fb, tag_reason)?;
                        self.fb.ins().jump(done_blk, &[]);
                    }
                    self.fb.seal_block(done_blk);
                    self.fb.switch_to_block(done_blk);
                } else {
                    self.negative_guard_reason(r, tag_reason)?;
                }
                self.def_element_from_cell(*dst, d)?;
            }
            MirInstr::ListFieldGet {
                dst,
                base,
                index,
                path,
            } if self.mode == LowerMode::Stateful => {
                // `rows[i].field…`: peek the element into a Cell, then walk
                // the record path field by field; the leaf lands per shape.
                let bits = self.list_bits(*base)?;
                let idx = self.index_i32(*index)?;
                let cell = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
                let r = self.coll_i32_call(
                    "mn_coll_list_peek",
                    &[types::I64, types::I64, types::I32],
                    &[addr, bits, idx],
                )?;
                self.negative_guard_reason(r, 25)?;
                let mut current = addr;
                let mut scratch_cells = 0;
                for step in path {
                    let step_cell = self.scratch_cell();
                    scratch_cells += 1;
                    let step_addr = self.fb.ins().stack_addr(types::I64, step_cell, 0);
                    let cur_bits = self.fb.ins().load(types::I64, MemFlags::new(), current, 0);
                    let index_v = self.fb.ins().iconst(types::I64, i64::from(*step));
                    let r = self.coll_i32_call(
                        "mn_coll_field_get",
                        &[types::I64, types::I64, types::I64],
                        &[step_addr, cur_bits, index_v],
                    )?;
                    self.negative_guard_reason(r, 26)?;
                    current = step_addr;
                }
                let _ = scratch_cells;
                self.def_element_from_cell(*dst, current)?;
            }
            // PLAN-1167 D-1167-02: `rows[i].field` as a BORROWED text view —
            // the element Cell's (record-walked) TEXT node is exposed as
            // `(data, len)` without copying; the node stays owned by the
            // element, so the view lives exactly as long as that owner is
            // untouched (the borrowed-read rule every `StrView` follows).
            MirInstr::ListFieldView {
                dst,
                base,
                index,
                path,
            } if self.mode == LowerMode::Stateful => {
                let bits = self.list_bits(*base)?;
                let idx = self.index_i32(*index)?;
                let cell = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
                let r = self.coll_i32_call(
                    "mn_coll_list_peek",
                    &[types::I64, types::I64, types::I32],
                    &[addr, bits, idx],
                )?;
                self.negative_guard_reason(r, 25)?;
                let mut current = addr;
                let mut acquired: Vec<Value> = Vec::new();
                for step in path {
                    let step_cell = self.scratch_cell();
                    let step_addr = self.fb.ins().stack_addr(types::I64, step_cell, 0);
                    let cur_bits = self.fb.ins().load(types::I64, MemFlags::new(), current, 0);
                    let index_v = self.fb.ins().iconst(types::I64, i64::from(*step));
                    let r = self.coll_i32_call(
                        "mn_coll_field_get",
                        &[types::I64, types::I64, types::I64],
                        &[step_addr, cur_bits, index_v],
                    )?;
                    self.negative_guard_reason(r, 26)?;
                    acquired.push(step_addr);
                    current = step_addr;
                }
                let node = self.fb.ins().load(types::I64, MemFlags::new(), current, 0);
                let pair = self.scratch_cell();
                let pair_addr = self.fb.ins().stack_addr(types::I64, pair, 0);
                let r = self.coll_i32_call(
                    "mn_coll_str_view",
                    &[types::I64, types::I64],
                    &[node, pair_addr],
                )?;
                self.negative_guard_reason(r, 31)?;
                let data = self.fb.ins().load(types::I64, MemFlags::new(), pair_addr, 0);
                let len = self.fb.ins().load(types::I32, MemFlags::new(), pair_addr, 8);
                for cell_addr in acquired {
                    let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                    self.fb.ins().call(drop, &[cell_addr]);
                }
                self.def_pair(*dst, data, len)?;
            }
            // ---- PLAN-1167 T-03: the Object surface -----------------------
            MirInstr::ObjectNew { dst, keys, vals } if self.mode == LowerMode::Stateful => {
                let staged = self.scratch_cell();
                let staged_addr = self.fb.ins().stack_addr(types::I64, staged, 0);
                let r = self.coll_i32_call("mn_coll_object_new", &[types::I64], &[staged_addr])?;
                self.negative_guard_reason(r, 27)?;
                let bits = self.fb.ins().load(types::I64, MemFlags::new(), staged_addr, 0);
                for (&key, &value) in keys.iter().zip(vals) {
                    self.emit_object_set(bits, key, value, true)?;
                }
                let out = self.agg_addr(*dst)?;
                let r = self.coll_i32_call(
                    "mn_coll_move",
                    &[types::I64, types::I64],
                    &[out, staged_addr],
                )?;
                self.negative_guard_reason(r, 28)?;
            }
            MirInstr::ObjectGet {
                dst,
                obj,
                key,
                elem,
            } if self.mode == LowerMode::Stateful => {
                let obj_bits = self.list_bits(*obj)?;
                let (key_addr, key_tag) = self.object_key(*key)?;
                let words = self.dyn_words(*elem)?;
                let cell = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
                let w: Vec<Value> = words
                    .iter()
                    .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
                    .collect();
                let tag = self.fb.ins().iconst(types::I64, key_tag);
                // PLAN-1190 (041): a `Dyn` destination takes any boxed entry.
                let allow_dyn = i64::from(matches!(self.mir_type(*elem), Ok(MirType::Dyn)));
                let allow_dyn = self.fb.ins().iconst(types::I64, allow_dyn);
                let r = self.coll_i32_call(
                    "mn_coll_object_get",
                    &[
                        types::I64, types::I64, types::I64, types::I64, types::I64,
                        types::I64, types::I64, types::I64, types::I64,
                    ],
                    &[addr, obj_bits, key_addr, tag, w[0], w[1], w[2], w[3], allow_dyn],
                )?;
                // ObjectGet borrows the temporary text key.
                if key_tag == 1 {
                    self.drop_cell(key_addr)?;
                }
                self.negative_guard_reason(r, 29)?;
                self.def_element_from_cell(*dst, addr)?;
            }
            MirInstr::ObjectSet { obj, key, value } if self.mode == LowerMode::Stateful => {
                let bits = self.list_bits(*obj)?;
                self.emit_object_set(bits, *key, *value, false)?;
            }
            // ---- controlled rejections (outside this Plan) -----------
            MirInstr::VariantPack {
                dst, disc, payload, ..
            }
            | MirInstr::VariantSwitch {
                root: dst,
                disc,
                payload,
            } if self.mode.allows_collections() => {
                let d = self.agg_addr(*dst)?;
                let disc_v = self.fb.ins().iconst(types::I64, *disc as i64);
                let src_cell = if let Some(p) = payload {
                    self.element_cell(*p)?
                } else {
                    self.fb.ins().iconst(types::I64, 0)
                };
                let r = self.coll_i32_call(
                    "mn_coll_variant_pack",
                    &[types::I64, types::I64, types::I64],
                    &[d, disc_v, src_cell],
                )?;
                self.negative_guard_reason(r, 37)?;
            }
            MirInstr::VariantDisc { dst, src } if self.mode.allows_collections() => {
                let bits = self.list_bits(*src)?;
                let tag = self.coll_i32_call("mn_coll_variant_disc", &[types::I64], &[bits])?;
                self.negative_guard_reason(tag, 39)?;
                self.def_scalar(*dst, tag)?;
            }
            MirInstr::VariantGuard { dst, src, disc } if self.mode.allows_collections() => {
                let bits = self.list_bits(*src)?;
                let tag = self.coll_i32_call("mn_coll_variant_disc", &[types::I64], &[bits])?;
                self.negative_guard_reason(tag, 39)?;
                let eq = self.fb.ins().icmp_imm(IntCC::Equal, tag, *disc as i64);
                let b = self.fb.ins().uextend(types::I32, eq);
                self.def_scalar(*dst, b)?;
            }
            MirInstr::VariantProject { dst, root, disc } if self.mode.allows_collections() => {
                let bits = self.list_bits(*root)?;
                let cell = self.scratch_cell();
                let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
                let disc_v = self.fb.ins().iconst(types::I64, *disc as i64);
                let borrow = self.fb.ins().iconst(types::I64, 0);
                let r = self.coll_i32_call(
                    "mn_coll_variant_project",
                    &[types::I64, types::I64, types::I64, types::I64],
                    &[addr, bits, disc_v, borrow],
                )?;
                self.negative_guard_reason(r, 38)?;
                self.def_element_from_cell(*dst, addr)?;
                if matches!(
                    self.reps[*dst as usize],
                    SlotRep::Pair { .. } | SlotRep::PairSlot(_)
                ) {
                    self.drop_cell(addr)?;
                }
            }
            MirInstr::ArrayNew { .. }
            | MirInstr::ListNew { .. }
            | MirInstr::ListLen { .. }
            | MirInstr::ListCap { .. }
            | MirInstr::ListGet { .. }
            | MirInstr::ListPush { .. }
            | MirInstr::ListInsert { .. }
            | MirInstr::ListSet { .. }
            | MirInstr::ListRemove { .. }
            | MirInstr::ListFieldGet { .. }
            | MirInstr::ListFieldSet { .. }
            | MirInstr::ListFieldView { .. }
            | MirInstr::VariantPack { .. }
            | MirInstr::VariantDisc { .. }
            | MirInstr::VariantGuard { .. }
            | MirInstr::VariantProject { .. }
            | MirInstr::VariantSwitch { .. }
            | MirInstr::ListPlace { .. }
            | MirInstr::PlaceGet { .. }
            | MirInstr::PlaceSet { .. } => {
                return Err(format!(
                    "av.collections/1 list/variant instruction `{}` is outside the mn surface",
                    collection_instr_name(i)
                ))
            }
            MirInstr::CreateClosure {
                dst,
                callee,
                captures,
            } if self.mode.wide_carriers() => {
                let callee_ref = match callee {
                    ace_av_core::mir::CalleeRef::Import(ii) => *self
                        .import_refs
                        .get(ii)
                        .ok_or_else(|| format!("CreateClosure out-of-range import {ii}"))?,
                    ace_av_core::mir::CalleeRef::Func(fi) => {
                        let f_unit = self
                            .unit
                            .funcs
                            .get(*fi as usize)
                            .ok_or_else(|| format!("CreateClosure out-of-range func {fi}"))?;
                        let f_sym = crate::symbols::function_symbol(&self.unit.owner, &f_unit.name);
                        let sig = crate::emit::cranelift_sig_of_language(
                            self.unit,
                            f_unit.sig,
                            self.conv,
                        )
                        .map_err(|e| e.to_string())?;
                        let id = self
                            .om
                            .declare_function(&f_sym, Linkage::Local, &sig)
                            .map_err(|e| format!("declare local closure `{f_sym}`: {e}"))?;
                        self.om.declare_func_in_func(id, self.fb.func)
                    }
                };
                let code = self.fb.ins().func_addr(types::I64, callee_ref);
                let len = self.fb.ins().iconst(types::I64, captures.len() as i64);
                let zero64 = self.fb.ins().iconst(types::I64, 0);
                let prep_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let prep_ptr = self.fb.ins().stack_addr(types::I64, prep_ss, 0);
                let st = self.coll_i32_call(
                    "mn_coll_env_prepare",
                    &[types::I64, types::I64, types::I64, types::I64, types::I64],
                    &[prep_ptr, len, code, zero64, zero64],
                )?;
                self.negative_guard_reason(st, 22)?;
                let prep = self.fb.ins().load(types::I64, MemFlags::new(), prep_ptr, 0);
                let mut move_agg_srcs = Vec::new();
                for (index, cap) in captures.iter().enumerate() {
                    use ace_av_core::mir::CaptureKind;
                    let idx_v = self.fb.ins().iconst(types::I64, index as i64);
                    let src_is_agg = matches!(self.reps[cap.src as usize], SlotRep::Agg { .. });
                    let src_is_str = matches!(
                        self.reps[cap.src as usize],
                        SlotRep::Pair { .. } | SlotRep::PairSlot(_)
                    );
                    let (fn_name, src_cell, drop_scratch) = match cap.kind {
                        CaptureKind::Move => {
                            if src_is_agg {
                                move_agg_srcs.push(cap.src);
                                ("mn_coll_env_stage_move", self.agg_addr(cap.src)?, false)
                            } else {
                                ("mn_coll_env_stage_move", self.element_cell(cap.src)?, src_is_str)
                            }
                        }
                        CaptureKind::Clone => {
                            if src_is_agg {
                                ("mn_coll_env_stage_clone", self.agg_addr(cap.src)?, false)
                            } else {
                                ("mn_coll_env_stage_clone", self.element_cell(cap.src)?, src_is_str)
                            }
                        }
                        CaptureKind::Shared | CaptureKind::Borrow => {
                            if src_is_agg {
                                ("mn_coll_env_stage_share", self.agg_addr(cap.src)?, false)
                            } else {
                                ("mn_coll_env_stage_share", self.element_cell(cap.src)?, src_is_str)
                            }
                        }
                        CaptureKind::MoveFromEnv => {
                            return Err("MoveFromEnv capture is outside ace-native closure surface".to_string());
                        }
                    };
                    let res_st = self.coll_i32_call(
                        fn_name,
                        &[types::I64, types::I64, types::I64],
                        &[prep, idx_v, src_cell],
                    )?;
                    if drop_scratch {
                        self.drop_cell(src_cell)?;
                    }
                    let zero32 = self.fb.ins().iconst(types::I32, 0);
                    let bad = self.fb.ins().icmp(IntCC::SignedLessThan, res_st, zero32);
                    let fail = self.fb.create_block();
                    let ok = self.fb.create_block();
                    self.fb.ins().brif(bad, fail, &[], ok, &[]);
                    self.fb.seal_block(fail);
                    self.fb.seal_block(ok);
                    self.fb.switch_to_block(fail);
                    let disc = self.rt_ref("mn_coll_env_discard", &[types::I64], &[])?;
                    self.fb.ins().call(disc, &[prep]);
                    self.negative_guard_reason(res_st, 22)?;
                    self.fb.ins().trap(TrapCode::user(22).expect("valid trap"));
                    self.fb.switch_to_block(ok);
                }
                let dstp = self.agg_addr(*dst)?;
                let c_st = self.coll_i32_call(
                    "mn_coll_env_commit",
                    &[types::I64, types::I64],
                    &[dstp, prep],
                )?;
                self.negative_guard_reason(c_st, 22)?;
                for msrc in move_agg_srcs {
                    let s_addr = self.agg_addr(msrc)?;
                    self.drop_cell(s_addr)?;
                }
            }
            MirInstr::EnvGet { dst, field } if self.mode.wide_carriers() => {
                let tmp_cell = self.scratch_cell();
                let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                let f_idx = self.fb.ins().iconst(types::I64, *field as i64);
                let st = self.coll_i32_call(
                    "mn_coll_cur_env_get",
                    &[types::I64, types::I64],
                    &[tmp_addr, f_idx],
                )?;
                self.negative_guard_reason(st, 23)?;
                if matches!(self.reps[*dst as usize], SlotRep::Agg { .. }) {
                    let dst_addr = self.agg_addr(*dst)?;
                    self.drop_cell(dst_addr)?;
                }
                self.def_element_from_cell(*dst, tmp_addr)?;
            }
            MirInstr::CallClosure { dst, closure, args } if self.mode.wide_carriers() => {
                let c_ty = self.slot_ty(*closure);
                let fn_sig = match self.mir_type(c_ty)?.clone() {
                    MirType::Closure(s) => s,
                    other => {
                        return Err(format!("CALL_CLOSURE over non-closure slot {other:?}"));
                    }
                };
                let c_addr = self.agg_addr(*closure)?;
                let prev_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let prev_ptr = self.fb.ins().stack_addr(types::I64, prev_ss, 0);
                let enter_ref = self.rt_ref(
                    "mn_coll_closure_enter",
                    &[types::I64, types::I64],
                    &[types::I64],
                )?;
                let enter_call = self.fb.ins().call(enter_ref, &[c_addr, prev_ptr]);
                let code_ptr = self.fb.inst_results(enter_call)[0];
                let bad = self.fb.ins().icmp_imm(IntCC::Equal, code_ptr, 0);
                let err_code = self.fb.ins().iconst(types::I32, -23);
                self.foreign_failure_on(bad, err_code)?;
                let prev_env = self.fb.ins().load(types::I64, MemFlags::new(), prev_ptr, 0);

                let mut argv: Vec<Value> = Vec::with_capacity(args.len() + 2);
                let mut str_args: Vec<u32> = Vec::new();
                for (arg, pty) in args.iter().zip(fn_sig.params.iter()) {
                    match self.mir_type(*pty)? {
                        MirType::I32 | MirType::Bool | MirType::Char => {
                            argv.push(self.fb.use_var(self.v_scalar(*arg)?));
                        }
                        MirType::I8
                        | MirType::U8
                        | MirType::U32
                        | MirType::I64
                        | MirType::U64
                        | MirType::F32
                        | MirType::F64 => {
                            argv.push(self.fb.use_var(self.v_wide(*arg)?));
                        }
                        MirType::Str | MirType::StrView => {
                            argv.push(self.use_ptr(*arg)?);
                            argv.push(self.use_len(*arg)?);
                            if matches!(self.mir_type(*pty)?, MirType::Str) {
                                str_args.push(*arg);
                            }
                        }
                        MirType::Record(_) => argv.push(self.agg_addr(*arg)?),
                        MirType::RecordView(_) => argv.push(self.view_addr(*arg)?),
                        MirType::List(_)
                        | MirType::Variant(_)
                        | MirType::Dyn
                        | MirType::Object { .. }
                        | MirType::ExternHandle(_)
                        | MirType::Closure(_) => argv.push(self.list_bits(*arg)?),
                        other => {
                            return Err(format!(
                                "closure argument type {other:?} outside native ABI"
                            ));
                        }
                    }
                }
                for a in str_args {
                    self.zero_pair(a)?;
                }

                let mut indirect_sig = Signature::new(self.conv);
                for pty in &fn_sig.params {
                    match self.mir_type(*pty)? {
                        MirType::I32 | MirType::Bool | MirType::Char | MirType::I8 | MirType::U8
                        | MirType::U32 | MirType::F32 => {
                            indirect_sig.params.push(AbiParam::new(types::I32));
                        }
                        MirType::Str | MirType::StrView => {
                            indirect_sig.params.push(AbiParam::new(types::I64));
                            indirect_sig.params.push(AbiParam::new(types::I32));
                        }
                        _ => {
                            indirect_sig.params.push(AbiParam::new(types::I64));
                        }
                    }
                }
                let result = self.mir_type(fn_sig.result)?.clone();
                let mut out_rec_addr = None;
                match &result {
                    MirType::I32 | MirType::Bool | MirType::Char | MirType::I8 | MirType::U8
                    | MirType::U32 | MirType::F32 => {
                        indirect_sig.returns.push(AbiParam::new(types::I32));
                    }
                    MirType::I64 | MirType::U64 | MirType::F64 => {
                        indirect_sig.returns.push(AbiParam::new(types::I64));
                    }
                    MirType::Str | MirType::StrView => {
                        indirect_sig.returns.push(AbiParam::new(types::I64));
                        indirect_sig.returns.push(AbiParam::new(types::I32));
                    }
                    MirType::Record(_) | MirType::RecordView(_) => {
                        let a = self.agg_addr(*dst)?;
                        indirect_sig.params.push(AbiParam::new(types::I64));
                        argv.push(a);
                        out_rec_addr = Some(a);
                    }
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        indirect_sig.returns.push(AbiParam::new(types::I64));
                    }
                    MirType::Unit => {}
                    other => {
                        return Err(format!(
                            "closure return type {other:?} outside native ABI"
                        ));
                    }
                }
                let sig_ref = self.fb.import_signature(indirect_sig);
                let call = self.fb.ins().call_indirect(sig_ref, code_ptr, &argv);
                let leave_ref = self.rt_ref(
                    "mn_coll_closure_leave",
                    &[types::I64, types::I64],
                    &[],
                )?;
                self.fb.ins().call(leave_ref, &[c_addr, prev_env]);

                match result {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let v = self.fb.inst_results(call)[0];
                        self.def_scalar(*dst, v)?;
                    }
                    MirType::I8 | MirType::U8 | MirType::U32 | MirType::I64 | MirType::U64
                    | MirType::F32 | MirType::F64 => {
                        let v = self.fb.inst_results(call)[0];
                        self.def_wide(*dst, v)?;
                    }
                    MirType::Str | MirType::StrView => {
                        let p = self.fb.inst_results(call)[0];
                        let l = self.fb.inst_results(call)[1];
                        self.replace_owned_text(*dst, p, l)?;
                    }
                    MirType::Record(_) | MirType::RecordView(_) => {
                        let _ = out_rec_addr;
                    }
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        let bits = self.fb.inst_results(call)[0];
                        let addr = self.agg_addr(*dst)?;
                        self.drop_cell(addr)?;
                        let flags = MemFlags::new();
                        self.fb.ins().store(flags, bits, addr, 0);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        let one = self.fb.ins().iconst(types::I64, 1);
                        let non_null = self.fb.ins().icmp(IntCC::NotEqual, bits, zero);
                        let owned = self.fb.ins().select(non_null, one, zero);
                        self.fb.ins().store(flags, owned, addr, 8);
                    }
                    MirType::Unit => {}
                    _ => unreachable!(),
                }
            }
            MirInstr::CreateClosure { .. }
            | MirInstr::CallClosure { .. }
            | MirInstr::EnvGet { .. } => {
                return Err(
                    "av.closures/1 instructions are outside the mn scalar surface".to_string(),
                );
            }
            MirInstr::HostCall { host, arg }
                if self.mode.allows_host_calls()
                    || (self.mode == LowerMode::Stateful && self.console_write.is_some()) => {
                self.emit_console_host_call(*host, *arg)?;
            }
            MirInstr::PlatformCall { dst, host, args } if self.mode.allows_host_calls() => {
                self.emit_console_platform_call(*dst, *host, args)?;
            }
            // PLAN-1167 T-03 (AC-HOST): the widget-host storage service is
            // served in-module by the collections runtime's storage table.
            MirInstr::PlatformCall { dst, host, args } if self.mode == LowerMode::Stateful => {
                let symbol = self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .map(|h| h.symbol.clone())
                    .unwrap_or_default();
                match symbol.as_str() {
                    "auto.widget.storage.get.v1" => self.emit_storage_get(*dst, args)?,
                    "auto.widget.storage.set.v1" => self.emit_storage_set(*dst, args)?,
                    "auto.widget.console.log.v1" => {
                        let line = args
                            .first()
                            .copied()
                            .ok_or_else(|| "console_log needs a message argument".to_string())?;
                        let (lp, ll) = (self.use_ptr(line)?, self.use_len(line)?);
                        let r = self.coll_i32_call(
                            "ac_rt_console_log",
                            &[types::I64, types::I32],
                            &[lp, ll],
                        )?;
                        self.negative_guard(r)?;
                        if matches!(self.reps.get(*dst as usize), Some(SlotRep::Scalar(_))) {
                            self.def_scalar(*dst, r)?;
                        }
                    }
                    "auto.widget.console.lines.v1" => self.emit_console_lines(*dst)?,
                    "auto.widget.console.clear.v1" => {
                        let r = self.coll_i32_call("ac_rt_console_clear", &[], &[])?;
                        self.negative_guard(r)?;
                        if matches!(self.reps.get(*dst as usize), Some(SlotRep::Scalar(_))) {
                            self.def_scalar(*dst, r)?;
                        }
                    }
                    "auto.widget.time.now-sec.v1" => {
                        let now = self.rt_i32_call("ac_rt_time_now_sec", &[], &[])?;
                        self.def_scalar(*dst, now)?;
                    }
                    // PLAN-1097 T-03c (Design 67 §4): the JSON value
                    // services are pure value functions — served in-module by
                    // the collections runtime, like storage, with no host.
                    "auto.json.parse.v1" => self.emit_json_parse(*dst, args)?,

                    "auto.json.stringify.v1" => self.emit_json_stringify(*dst, args)?,
                    "auto.json.has-key.v1" => self.emit_json_has_key(*dst, args)?,
                    "auto.json.number-f32.v1" => self.emit_json_number_f32(*dst, args)?,
                    "auto.json.object-i32.v1" => self.emit_json_object_i32(*dst, args)?,
                    "auto.json.object-text.v1" => self.emit_json_object_text(*dst, args)?,
                    "auto.math.round.v1" => self.emit_math_round(*dst, args)?,
                    // PLAN-1172: an immediate host service on the catalog
                    // goes through the bound table when this module has one.
                    _ if crate::acmod_host::host_present() => {
                        let service = crate::acmod_host::service_id(&symbol)
                            .filter(|id| !crate::acmod_host::SERVICES[*id as usize].suspend)
                            .ok_or_else(|| {
                                format!(
                                    "mn.unsupported.widget-host: `{symbol}` needs the hosted \
                                     widget-host service (AC-HOST) and is outside this lane"
                                )
                            })?;
                        let sig = self.unit.host_imports[*host as usize].sig;
                        self.emit_host_call(service, sig, args, *dst)?
                    }
                    _ => {
                        return Err(format!(
                            "mn.unsupported.widget-host: `{symbol}` needs the hosted widget-host \
                             service (AC-HOST) and is outside this lane"
                        ))
                    }
                }
            }
            // PLAN-1167 T-03: a widget-host call (`auto.widget.*`, e.g.
            // `storage.get` on the platform-call path) is the hosted service
            // seam — it needs the in-process widget-host bridge (AC-HOST).
            // Name it as such instead of reporting a console refusal.
            MirInstr::PlatformCall { host, .. }
                if self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .is_some_and(|h| h.symbol.starts_with("auto.widget.")) =>
            {
                let symbol = self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .map(|h| h.symbol.clone())
                    .unwrap_or_default();
                return Err(format!(
                    "mn.unsupported.widget-host: `{symbol}` needs the hosted widget-host service                      (AC-HOST) and is outside this lane"
                ));
            }
            MirInstr::HostCall { host, .. } => {
                let symbol = self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .map(|h| h.symbol.clone())
                    .unwrap_or_default();
                return Err(format!(
                    "av.host-console/1 call `{symbol}` is outside the native surface"
                ));
            }
            MirInstr::PlatformCall { host, .. } => {
                let symbol = self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .map(|h| h.symbol.clone())
                    .unwrap_or_default();
                return Err(format!(
                    "platform call `{symbol}` is outside the native surface"
                ));
            }
            // PLAN-1172: on the stateful lane of a module with a host
            // table, a catalog HTTP service is a suspendable host call.
            MirInstr::HttpCall { dst, host, args }
                if self.mode == LowerMode::Stateful && crate::acmod_host::host_present() =>
            {
                let symbol = self
                    .unit
                    .host_imports
                    .get(*host as usize)
                    .map(|h| h.symbol.clone())
                    .unwrap_or_default();
                let service = crate::acmod_host::service_id(&symbol).ok_or_else(|| {
                    format!("http.client/1 call `{symbol}` is not a host service of this lane")
                })?;
                let sig = self.unit.host_imports[*host as usize].sig;
                self.emit_host_call(service, sig, args, *dst)?
            }
            // PLAN-108（T-03b M1）：Http 效应不在 native 面（组件事件程序由
            // AV 执行器直链；具名拒绝）。
            MirInstr::HttpCall { .. } => {
                return Err("http.client/1 calls are outside the native surface".into())
            }
            // PLAN-1067: the scheduler surface executes on the dedicated
            // scheduler lane; every other lane keeps PLAN-968's named
            // rejection (the D3 arm is superseded only by the real lane).
            MirInstr::SchedSpawn { .. }
            | MirInstr::SchedSend { .. }
            | MirInstr::SchedAsk { .. }
            | MirInstr::SchedReply { .. }
            | MirInstr::SchedStop { .. }
            | MirInstr::SchedSleep { .. }
            | MirInstr::SchedAwait { .. }
            | MirInstr::SchedGo { .. }
            | MirInstr::SchedRecv { .. }
            | MirInstr::SchedPort { .. }
            | MirInstr::SchedStopping { .. }
                if self.mode == LowerMode::Sched || (self.mode == LowerMode::Language && self.sched_ctx.is_some()) =>
            {
                self.emit_sched_instr(i)?;
            }
            MirInstr::SchedSpawn { .. }
            | MirInstr::SchedSend { .. }
            | MirInstr::SchedAsk { .. }
            | MirInstr::SchedReply { .. }
            | MirInstr::SchedStop { .. }
            | MirInstr::SchedSleep { .. }
            | MirInstr::SchedAwait { .. }
            | MirInstr::SchedGo { .. }
            | MirInstr::SchedRecv { .. }
            | MirInstr::SchedPort { .. }
            | MirInstr::SchedStopping { .. }
            | MirInstr::SchedFuture { .. }
            | MirInstr::SchedDetach { .. } => {
                return Err("native.sched-unsupported: the task scheduler surface is not part of the native backend".into())
            }
            MirInstr::GlobalGet { dst, global } if self.mode == LowerMode::Program => {
                let (address, carrier) = self.global_address(*global)?;
                let carrier = carrier
                    .ok_or_else(|| "module-mode global get of a non-scalar cell".to_string())?;
                let bits = self.fb.ins().load(carrier, MemFlags::new(), address, 0);
                self.def_num(*dst, bits)?;
            }
            MirInstr::GlobalGet { dst, global } if self.mode == LowerMode::Stateful => {
                let slot = self.stateful_cell(*global)?;
                let (address, _) = self.global_address(*global)?;
                if slot.record_size > 0 {
                    let ty = self.unit.globals[*global as usize].ty;
                    if let SlotRep::View(view) = self.reps[*dst as usize] {
                        // A record view aliases the cell (no copy, no free).
                        self.fb.def_var(view, address);
                    } else {
                        let d = self.agg_addr(*dst)?;
                        self.clone_record_to_addr(
                            d,
                            address,
                            ty,
                            u64::from(slot.record_size),
                        )?;
                    }
                } else if slot.is_list {
                    // The 16-byte Cell image is copied BORROWED (`owned = 0`):
                    // the root cell keeps ownership, and a local read must not
                    // free the node at its exit sweep. Writes through the
                    // borrowed handle still reach the cell's list.
                    let d = self.agg_addr(*dst)?;
                    self.copy_cell(address, d);
                    let flags = MemFlags::new();
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    self.fb.ins().store(flags, zero, d, 8);
                } else if slot.is_str {
                    let flags = MemFlags::new();
                    let p = self.fb.ins().load(types::I64, flags, address, 0);
                    let l = self.fb.ins().load(types::I32, flags, address, 8);
                    // A `Str` destination is an owned copy (its own drop
                    // frees it); only a `StrView` may alias the cell.
                    if matches!(self.mir_type(self.slot_ty(*dst))?, MirType::Str) {
                        let (np, nl) =
                            self.abic_call("ac_rt_own_clone", &[types::I64, types::I32], &[p, l])?;
                        self.negative_guard(nl)?;
                        self.def_pair(*dst, np, nl)?;
                    } else {
                        self.def_pair(*dst, p, l)?;
                    }
                } else {
                    let carrier = slot.carrier.expect("scalar cell has a carrier");
                    let bits = self.fb.ins().load(carrier, MemFlags::new(), address, 0);
                    self.def_num(*dst, bits)?;
                }
            }
            MirInstr::GlobalSet { dst, global, src } if self.mode == LowerMode::Program => {
                let (address, carrier) = self.global_address(*global)?;
                let carrier = carrier
                    .ok_or_else(|| "module-mode global set of a non-scalar cell".to_string())?;
                let bits = self.v_num(*src)?;
                if self.fb.func.dfg.value_type(bits) != carrier {
                    return Err("global store carrier differs from its declared type".into());
                }
                self.fb.ins().store(MemFlags::new(), bits, address, 0);
                let result = self.fb.ins().iconst(types::I32, 0);
                self.def_scalar(*dst, result)?;
            }
            MirInstr::GlobalSet { dst, global, src } if self.mode == LowerMode::Stateful => {
                let slot = self.stateful_cell(*global)?;
                let (address, _) = self.global_address(*global)?;
                let flags = MemFlags::new();
                if slot.record_size > 0 {
                    let ty = self.unit.globals[*global as usize].ty;
                    let src_addr = self.view_addr(*src)?;
                    self.clone_record_to_addr(
                        address,
                        src_addr,
                        ty,
                        u64::from(slot.record_size),
                    )?;
                } else if slot.is_list {
                    // Replace the image; the old one is dropped through the
                    // collections runtime (a zero cell drops as a no-op).
                    // The write is a MOVE into the cell: the source image is
                    // zeroed after the copy, so the cell is the single owner
                    // and the local's exit sweep cannot free the node
                    // (D-1167-01: a shared image left the root dangling).
                    let src_addr = self.agg_addr(*src)?;
                    let flags = MemFlags::new();
                    // Writing the value the cell already holds (the place
                    // write-back shape) must NOT drop it: the drop would free
                    // the very node being stored (D-1167-01).
                    let old_bits = self.fb.ins().load(types::I64, flags, address, 0);
                    let new_bits = self.fb.ins().load(types::I64, flags, src_addr, 0);
                    let same = self.fb.ins().icmp(IntCC::Equal, old_bits, new_bits);
                    let same_handle = self.fb.create_block();
                    let drop_old = self.fb.create_block();
                    let stored = self.fb.create_block();
                    self.fb.ins().brif(same, same_handle, &[], drop_old, &[]);
                    self.fb.switch_to_block(same_handle);
                    self.fb.seal_block(same_handle);
                    // A borrowed place write-back must leave the root's
                    // owning cell intact. Only the incoming slot is cleared.
                    let clear = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                    self.fb.ins().call(clear, &[src_addr]);
                    self.fb.ins().jump(stored, &[]);
                    self.fb.switch_to_block(drop_old);
                    self.fb.seal_block(drop_old);
                    // PLAN-1172: under an open list snapshot the old node
                    // is retired, not freed. Only a module with a host table
                    // opens one; every other module keeps its exact imports.
                    let host_table = crate::acmod_host::host_present();
                    if std::env::var("ACE_DUMP_MIR").is_ok() {
                        eprintln!(
                            "LIST-DROP host_table={host_table} symbol={}",
                            list_drop_symbol(host_table)
                        );
                    }
                    let drop = self.rt_ref(list_drop_symbol(host_table), &[types::I64], &[])?;
                    self.fb.ins().call(drop, &[address]);
                    self.copy_cell(src_addr, address);
                    let flags = MemFlags::new();
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    self.fb.ins().store(flags, zero, src_addr, 0);
                    self.fb.ins().store(flags, zero, src_addr, 8);
                    self.fb.ins().jump(stored, &[]);
                    self.fb.switch_to_block(stored);
                    self.fb.seal_block(stored);
                } else if slot.is_str {
                    // Write: clone the source first, then replace — the old
                    // cell value is released exactly once, through the epoch
                    // queue when a call is open.
                    let sp = self.use_ptr(*src)?;
                    let sl = self.use_len(*src)?;
                    let (np, nl) =
                        self.abic_call("ac_rt_own_clone", &[types::I64, types::I32], &[sp, sl])?;
                    self.negative_guard(nl)?;
                    let old = self.fb.ins().load(types::I64, flags, address, 0);
                    self.rt_free(old);
                    self.fb.ins().store(flags, np, address, 0);
                    self.fb.ins().store(flags, nl, address, 8);
                } else {
                    let carrier = slot.carrier.expect("scalar cell has a carrier");
                    let bits = self.v_num(*src)?;
                    if self.fb.func.dfg.value_type(bits) != carrier {
                        return Err("global store carrier differs from its declared type".into());
                    }
                    self.fb.ins().store(flags, bits, address, 0);
                }
                let result = self.fb.ins().iconst(types::I32, 0);
                self.def_scalar(*dst, result)?;
            }
            MirInstr::GlobalTake { dst, global } if self.mode == LowerMode::Stateful => {
                let slot = self.stateful_cell(*global)?;
                if slot.record_size > 0 {
                    // Move the record out: bytes to the destination (its
                    // own leaves free first), the cell zeroed.
                    let ty = self.unit.globals[*global as usize].ty;
                    let (address, _) = self.global_address(*global)?;
                    let d = self.agg_addr(*dst)?;
                    let paths = self.paths_of(ty);
                    let flags = MemFlags::trusted();
                    for p in &paths {
                        let off = self.path_offset_of(ty, p)? as i32;
                        let old = self.fb.ins().load(types::I64, flags, d, off);
                        self.rt_free(old);
                    }
                    self.copy_agg_bytes(d, address, u64::from(slot.record_size), ty);
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    for p in &paths {
                        let off = self.path_offset_of(ty, p)? as i32;
                        self.fb.ins().store(flags, zero, address, off);
                    }
                    return Ok(());
                }
                if slot.is_list {
                    // Move the image out without dropping it: the value keeps
                    // moving with its owner.
                    let (address, _) = self.global_address(*global)?;
                    let d = self.agg_addr(*dst)?;
                    self.copy_cell(address, d);
                    let flags = MemFlags::new();
                    let zero = self.fb.ins().iconst(types::I64, 0);
                    self.fb.ins().store(flags, zero, address, 0);
                    self.fb.ins().store(flags, zero, address, 8);
                    return Ok(());
                }
                if !slot.is_str {
                    return Err("mn.unsupported.instruction: GlobalTake of a scalar cell".into());
                }
                let (address, _) = self.global_address(*global)?;
                let flags = MemFlags::new();
                let p = self.fb.ins().load(types::I64, flags, address, 0);
                let l = self.fb.ins().load(types::I32, flags, address, 8);
                let zero = self.fb.ins().iconst(types::I64, 0);
                self.fb.ins().store(flags, zero, address, 0);
                self.fb.ins().store(flags, zero, address, 8);
                self.replace_owned_text(*dst, p, l)?;
            }
            MirInstr::GlobalGet { .. } | MirInstr::GlobalTake { .. } | MirInstr::GlobalSet { .. } => {
                return Err(
                    "module global cells are outside the mn surface first cut (PLAN-960 follow-up)"
                        .into(),
                )
            }
            MirInstr::DynPack { .. } | MirInstr::DynIs { .. } | MirInstr::DynTake { .. } => {
                return Err(
                    "av.dynamic/1 dyn instructions are outside the mn scalar surface".to_string(),
                )
            }
            // PLAN-964: the object cell and nil-value surface are dynamic
            // values — outside the mn scalar/record/str domain (the frozen
            // "按原支持域" arm; the mn TextDisplay leg carries FStr).
            MirInstr::ObjectNew { .. }
            | MirInstr::ObjectGet { .. }
            | MirInstr::ObjectSet { .. } => {
                return Err(
                    "av.dynamic/1 object instructions are outside the mn scalar surface (PLAN-964)"
                        .to_string(),
                )
            }
            // ---- PLAN-1167 D-1167-06: the text scan family ---------------
            // `find` answers the scalar index (-1 miss, `<= -2` a runtime
            // status — the runtime never uses -1 for an error), `trim` keeps
            // space/tab/LF/CR off both ends and lands as a scalar count or an
            // owned text, exactly as the interpreter does. Admitted for the
            // stateful lane (as before PLAN-1170) and the ordinary-language
            // route only — every other lane keeps the named rejection.
            MirInstr::StrFind {
                dst,
                text,
                pattern,
                start,
            } if self.mode == LowerMode::Stateful || self.mode == LowerMode::Language => {
                let (tp, tl) = (self.use_ptr(*text)?, self.use_len(*text)?);
                let (pp, pl) = (self.use_ptr(*pattern)?, self.use_len(*pattern)?);
                let at = self.index_i32(*start)?;
                let found = self.rt_i32_call(
                    "ac_rt_str_find",
                    &[types::I64, types::I32, types::I64, types::I32, types::I32],
                    &[tp, tl, pp, pl, at],
                )?;
                let bad = self.fb.ins().icmp_imm(IntCC::SignedLessThan, found, -1);
                let fail = self.ensure_status_fail_block();
                let cont = self.fb.create_block();
                self.fb.ins().brif(bad, fail, &[found.into()], cont, &[]);
                self.fb.switch_to_block(cont);
                self.fb.seal_block(cont);
                self.def_scalar(*dst, found)?;
            }
            MirInstr::StrTrim { dst, view }
                if self.mode == LowerMode::Stateful || self.mode == LowerMode::Language =>
            {
                let (p, l) = (self.use_ptr(*view)?, self.use_len(*view)?);
                let first = self.scratch_cell();
                let first_addr = self.fb.ins().stack_addr(types::I64, first, 0);
                let kept = self.rt_i32_call(
                    "ac_rt_trim_range",
                    &[types::I64, types::I32, types::I64],
                    &[p, l, first_addr],
                )?;
                self.negative_guard(kept)?;
                let first_byte =
                    self.fb
                        .ins()
                        .load(types::I32, MemFlags::new(), first_addr, 0);
                let wide = self.fb.ins().uextend(types::I64, first_byte);
                let start = self.fb.ins().iadd(p, wide);
                match self.reps[*dst as usize] {
                    SlotRep::Scalar(_) => {
                        let count = self.rt_i32_call(
                            "ac_rt_text_scalars",
                            &[types::I64, types::I32],
                            &[start, kept],
                        )?;
                        self.negative_guard(count)?;
                        self.def_scalar(*dst, count)?;
                    }
                    SlotRep::Pair { .. } | SlotRep::PairSlot(_) => {
                        let (owned, owned_len) = self.abic_call(
                            "ac_rt_own_from_lit",
                            &[types::I64, types::I32],
                            &[start, kept],
                        )?;
                        self.negative_guard(owned_len)?;
                        self.replace_owned_text(*dst, owned, owned_len)?;
                    }
                    _ => {
                        return Err(format!(
                            "PLAN-1167: str.trim destination slot {dst} has no text/scalar carrier"
                        ))
                    }
                }
            }
            // PLAN-1170 T-05: `to_upper()` is the text runtime's owned
            // uppercase copy (full Unicode mapping) in an owned Str slot.
            // PLAN-1097 T-03d: the stateful lane admits it too — a component
            // handler on `.lower()` (028-launcher) is the same owned copy.
            MirInstr::StrUpper { dst, view }
                if self.mode == LowerMode::Language || self.mode == LowerMode::Stateful =>
            {
                let (p, l) = (self.use_ptr(*view)?, self.use_len(*view)?);
                let (owned, owned_len) =
                    self.abic_call("ac_rt_own_upper", &[types::I64, types::I32], &[p, l])?;
                self.negative_guard(owned_len)?;
                self.replace_owned_text(*dst, owned, owned_len)?;
            }
            // PLAN-1097 T-03d: the lowercase mirror. `lower_len` ignores the
            // Final_Sigma distinction (both sigma forms are 2 bytes), so the
            // size pass matches the fill pass exactly.
            MirInstr::StrLower { dst, view }
                if self.mode == LowerMode::Language || self.mode == LowerMode::Stateful =>
            {
                let (p, l) = (self.use_ptr(*view)?, self.use_len(*view)?);
                let (owned, owned_len) =
                    self.abic_call("ac_rt_own_lower", &[types::I64, types::I32], &[p, l])?;
                self.negative_guard(owned_len)?;
                self.replace_owned_text(*dst, owned, owned_len)?;
            }
            MirInstr::StrFind { .. } | MirInstr::StrTrim { .. } => {
                return Err("av.text.scan/1 instructions are outside the native profile".into());
            }
            MirInstr::StrUpper { .. } | MirInstr::StrLower { .. } => {
                return Err("av.text.case/1 instructions are outside the native profile".into());
            }
        }
        Ok(())
    }

    /// The state-root slot of `ordinal` (module-owned layout).
    fn stateful_cell(&self, ordinal: u32) -> Result<crate::acmod_state::CellSlot, String> {
        // Addressing only needs cell offsets. Any public read-back contract
        // is admitted separately when the host exports are emitted.
        let layout = crate::acmod_state::generated_layout(self.unit, false)
            .map_err(|e| format!("state-root layout: {e}"))?;
        layout
            .cells
            .get(ordinal as usize)
            .cloned()
            .ok_or_else(|| format!("missing global cell #{ordinal}"))
    }

    fn global_address(
        &mut self,
        ordinal: u32,
    ) -> Result<(Value, Option<cranelift_codegen::ir::Type>), String> {
        let global = self
            .unit
            .globals
            .get(ordinal as usize)
            .ok_or_else(|| format!("missing global cell #{ordinal}"))?;
        // PLAN-1165: under a state root the cells are `state + offset` from
        // the module's own layout (scalars 8 bytes, str pairs 16); str cells
        // have no scalar carrier. Outside the stateful lane the cell stays
        // the module's own exported data object.
        if let Some(state) = self.state {
            let slot = self.stateful_cell(ordinal)?;
            let address = self.fb.ins().iadd_imm(state, i64::from(slot.offset));
            return Ok((address, slot.carrier));
        }
        let carrier = crate::emit::scalar_global_carrier(self.unit.types.get(global.ty as usize))
            .ok_or_else(|| {
            format!("unsupported native global cell type for {}", global.name)
        })?;
        let symbol = crate::symbols::global_symbol(&self.unit.owner, ordinal);
        let id = self
            .om
            .declare_data(&symbol, Linkage::Import, true, false)
            .map_err(|error| format!("declare {symbol}: {error}"))?;
        let global = self.om.declare_data_in_func(id, self.fb.func);
        let address = self.fb.ins().global_value(types::I64, global);
        Ok((address, Some(carrier)))
    }

    /// PLAN-939: marshal ONE resource foreign call at its call site.
    ///
    /// * `ViewText` - the str pair (ptr, i32 len) crosses as (I64 ptr,
    ///   u64 len); encoding was validated before the call.
    /// * `Rec{Const}` - the record address crosses read-only.
    /// * `Rec{Mut | Out}` - a SHADOW stack copy crosses (Mut seeds from
    ///   the caller bytes, Out from zeroes); on the SUCCESS continuation
    ///   only, the shadow is copied back - a failure leaves every caller
    ///   byte untouched (V-04).
    /// * `Handle` - the i32 slot sign-extends to the i64 opaque lane.
    /// * wide results (i64/u64/handle) - CHECKED conversion to the
    ///   internal i32; out of range is the named resource rejection
    ///   status -2147483646 (`resource.wide-range`), never a truncation.
    fn validate_char_scalar(&mut self, w: Value) -> Result<(), String> {
        let lo = self.fb.ins().iconst(types::I32, 0xD800);
        let hi = self.fb.ins().iconst(types::I32, 0xDFFF);
        let max = self.fb.ins().iconst(types::I32, 0x10FFFF);
        let ge_lo = self
            .fb
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, w, lo);
        let le_hi = self.fb.ins().icmp(IntCC::UnsignedLessThanOrEqual, w, hi);
        let is_surr = self.fb.ins().band(ge_lo, le_hi);
        let too_big = self.fb.ins().icmp(IntCC::UnsignedGreaterThan, w, max);
        let bad = self.fb.ins().bor(is_surr, too_big);
        let status = self.fb.ins().iconst(types::I32, -2147483647i64);
        self.foreign_failure_on(bad, status)
    }

    /// PLAN-1474: reject unknown `CEnum` discriminants before dispatch or
    /// before committing mutable outputs.
    fn validate_cenum_discriminant(
        &mut self,
        def: &ace_foreign_contract::resource::CEnumDef,
        w: Value,
    ) -> Result<(), String> {
        let mut ok = self.fb.ins().iconst(types::I8, 0);
        for (_, val) in &def.variants {
            let imm = if def.unsigned {
                i64::from(*val as u32)
            } else {
                i64::from(*val as i32)
            };
            let eq = self.fb.ins().icmp_imm(IntCC::Equal, w, imm);
            ok = self.fb.ins().bor(ok, eq);
        }
        if def.unsigned {
            let mask = def
                .variants
                .iter()
                .fold(0u32, |acc, (_, v)| acc | (*v as u32));
            let inv = !mask;
            let extra = self.fb.ins().band_imm(w, i64::from(inv));
            let no_extra = self.fb.ins().icmp_imm(IntCC::Equal, extra, 0);
            let nonzero = self.fb.ins().icmp_imm(IntCC::NotEqual, w, 0);
            let flags_ok = self.fb.ins().band(no_extra, nonzero);
            ok = self.fb.ins().bor(ok, flags_ok);
        }
        let bad = self.fb.ins().icmp_imm(IntCC::Equal, ok, 0);
        let status = self.fb.ins().iconst(types::I32, -2147483643i64);
        self.foreign_failure_on(bad, status)
    }

    fn emit_pack_c_field(
        &mut self,
        fty: &ace_foreign_contract::resource::CFieldType,
        ace_mir_ty: u32,
        ace_addr: Value,
        c_addr: Value,
        acquired_raw_bufs: &mut Vec<Value>,
    ) -> Result<(), String> {
        use ace_foreign_contract::resource::CFieldType;
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        let flags = cranelift_codegen::ir::MemFlags::trusted();
        match fty {
            CFieldType::I8 | CFieldType::U8 => {
                let w = self.fb.ins().load(types::I32, flags, ace_addr, 0);
                let b = self.fb.ins().ireduce(types::I8, w);
                self.fb.ins().store(flags, b, c_addr, 0);
            }
            CFieldType::I16 | CFieldType::U16 => {
                let w = self.fb.ins().load(types::I32, flags, ace_addr, 0);
                let h = self.fb.ins().ireduce(types::I16, w);
                self.fb.ins().store(flags, h, c_addr, 0);
            }
            CFieldType::Bool => {
                let w = self.fb.ins().load(types::I32, flags, ace_addr, 0);
                let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, w, 1);
                let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                self.foreign_failure_on(bad, status)?;
                let b = self.fb.ins().ireduce(types::I8, w);
                self.fb.ins().store(flags, b, c_addr, 0);
            }
            CFieldType::Char => {
                let w = self.fb.ins().load(types::I32, flags, ace_addr, 0);
                self.validate_char_scalar(w)?;
                self.fb.ins().store(flags, w, c_addr, 0);
            }
            CFieldType::I32 | CFieldType::U32 | CFieldType::F32 | CFieldType::CEnum { .. } => {
                let w = self.fb.ins().load(types::I32, flags, ace_addr, 0);
                self.fb.ins().store(flags, w, c_addr, 0);
            }
            CFieldType::I64 | CFieldType::U64 | CFieldType::F64 | CFieldType::RawPtr => {
                let w = self.fb.ins().load(types::I64, flags, ace_addr, 0);
                self.fb.ins().store(flags, w, c_addr, 0);
            }
            CFieldType::CStr => {
                let str_ptr = self.fb.ins().load(types::I64, flags, ace_addr, 0);
                let str_len = self.fb.ins().load(types::I32, flags, ace_addr, 8);
                let ptr_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let out_ptr_addr = self.fb.ins().stack_addr(types::I64, ptr_ss, 0);
                let st = self.coll_i32_call(
                    "ace_foreign_cstr_from_bytes",
                    &[types::I64, types::I32, types::I64],
                    &[str_ptr, str_len, out_ptr_addr],
                )?;
                self.negative_guard_reason(st, 14)?;
                let cstr_ptr = self.fb.ins().load(types::I64, flags, out_ptr_addr, 0);
                self.fb.ins().store(flags, cstr_ptr, c_addr, 0);
                acquired_raw_bufs.push(cstr_ptr);
            }
            CFieldType::Struct(sub) => {
                self.emit_pack_c_struct(sub, ace_mir_ty, ace_addr, c_addr, acquired_raw_bufs)?;
            }
            CFieldType::Array { elem, len } => {
                let elem_mir_ty = match self.mir_type(ace_mir_ty)? {
                    MirType::List(lr) => lr.elem,
                    other => {
                        return Err(format!(
                            "repr(C) array field MIR type {ace_mir_ty} ({other:?}) is not List"
                        ))
                    }
                };
                let (elem_c_sz, _) = elem.size_align()?;
                let list_bits = self.fb.ins().load(types::I64, flags, ace_addr, 0);
                let actual_len =
                    self.coll_i32_call("mn_coll_list_len", &[types::I64], &[list_bits])?;
                self.negative_guard_reason(actual_len, 12)?;
                let want_len = self.fb.ins().iconst(types::I32, i64::from(*len));
                let bad_len = self.fb.ins().icmp(IntCC::NotEqual, actual_len, want_len);
                let len_st = self.fb.ins().iconst(types::I32, -2147483645i64);
                self.foreign_failure_on(bad_len, len_st)?;

                let elem_cell = self.scratch_cell();
                let elem_cell_addr = self.fb.ins().stack_addr(types::I64, elem_cell, 0);
                let ace_elem_sz = if let Some(MirType::Record(er)) = self.unit.types.get(elem_mir_ty as usize) {
                    let er_c = er.clone();
                    layout::record_layout(self.unit, elem_mir_ty, &er_c, &mut self.layouts)
                        .map_err(|e| format!("array struct elem layout: {e:?}"))?
                        .size
                        .max(8) as u32
                } else if matches!(&**elem, CFieldType::CStr) {
                    16
                } else {
                    8
                };
                let ace_elem_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    ace_elem_sz,
                    3,
                ));
                let ace_elem_addr = self.fb.ins().stack_addr(types::I64, ace_elem_ss, 0);

                let hdr = self.fb.create_block();
                let body = self.fb.create_block();
                let exit = self.fb.create_block();
                self.fb.append_block_param(hdr, types::I32);
                let zero_idx = self.fb.ins().iconst(types::I32, 0);
                self.fb.ins().jump(hdr, &[BlockArg::Value(zero_idx)]);

                self.fb.switch_to_block(hdr);
                let idx = self.fb.block_params(hdr)[0];
                let cond = self.fb.ins().icmp(IntCC::SignedLessThan, idx, want_len);
                self.fb.ins().brif(cond, body, &[], exit, &[]);

                self.fb.switch_to_block(body);
                let st = self.coll_i32_call(
                    "mn_coll_list_get",
                    &[types::I64, types::I64, types::I32],
                    &[elem_cell_addr, list_bits, idx],
                )?;
                self.negative_guard_reason(st, 14)?;
                let cell_bits = self.fb.ins().load(types::I64, flags, elem_cell_addr, 0);
                if matches!(&**elem, CFieldType::Struct(_)) {
                    self.def_record_node(ace_elem_addr, cell_bits, elem_mir_ty)?;
                } else if matches!(&**elem, CFieldType::CStr) {
                    let st_v = self.coll_i32_call(
                        "mn_coll_str_view",
                        &[types::I64, types::I64],
                        &[cell_bits, ace_elem_addr],
                    )?;
                    self.negative_guard_reason(st_v, 14)?;
                } else if matches!(
                    &**elem,
                    CFieldType::I64 | CFieldType::U64 | CFieldType::F64 | CFieldType::RawPtr
                ) {
                    self.fb.ins().store(flags, cell_bits, ace_elem_addr, 0);
                } else {
                    let w32 = self.fb.ins().ireduce(types::I32, cell_bits);
                    self.fb.ins().store(flags, w32, ace_elem_addr, 0);
                }
                let idx64 = self.fb.ins().uextend(types::I64, idx);
                let c_off = self.fb.ins().imul_imm(idx64, i64::from(elem_c_sz));
                let c_elem_addr = self.fb.ins().iadd(c_addr, c_off);
                self.emit_pack_c_field(
                    elem,
                    elem_mir_ty,
                    ace_elem_addr,
                    c_elem_addr,
                    acquired_raw_bufs,
                )?;
                self.drop_cell(elem_cell_addr)?;
                let next_idx = self.fb.ins().iadd_imm(idx, 1);
                self.fb.ins().jump(hdr, &[BlockArg::Value(next_idx)]);

                self.fb.seal_block(hdr);
                self.fb.seal_block(body);
                self.fb.seal_block(exit);
                self.fb.switch_to_block(exit);
            }
        }
        Ok(())
    }

    fn emit_pack_c_struct(
        &mut self,
        def: &ace_foreign_contract::resource::CStructDef,
        mir_rec_ty: u32,
        ace_addr: Value,
        c_addr: Value,
        acquired_raw_bufs: &mut Vec<Value>,
    ) -> Result<(), String> {
        let r = match self.mir_type(mir_rec_ty)? {
            MirType::Record(r) | MirType::RecordView(r) => r.clone(),
            other => {
                return Err(format!(
                    "repr(C) pack MIR type {mir_rec_ty} ({other:?}) is not a record"
                ))
            }
        };
        let ace_layout = layout::record_layout(self.unit, mir_rec_ty, &r, &mut self.layouts)
            .map_err(|e| format!("repr(C) pack ace layout: {e:?}"))?;
        let c_layout = def.layout()?;
        for (idx, ((_, fty), fd)) in def.fields.iter().zip(&r.fields).enumerate() {
            let a_off = ace_layout.field_off[idx] as i32;
            let c_off = c_layout.field_offsets[idx] as i32;
            let a_ptr = self.addr_plus(ace_addr, a_off);
            let c_ptr = self.addr_plus(c_addr, c_off);
            self.emit_pack_c_field(fty, fd.ty, a_ptr, c_ptr, acquired_raw_bufs)?;
        }
        Ok(())
    }

    fn emit_unpack_c_field(
        &mut self,
        fty: &ace_foreign_contract::resource::CFieldType,
        ace_mir_ty: u32,
        c_addr: Value,
        ace_addr: Value,
    ) -> Result<(), String> {
        use ace_foreign_contract::resource::CFieldType;
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        let flags = cranelift_codegen::ir::MemFlags::trusted();
        match fty {
            CFieldType::I8 => {
                let b = self.fb.ins().load(types::I8, flags, c_addr, 0);
                let w = self.fb.ins().sextend(types::I32, b);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::U8 => {
                let b = self.fb.ins().load(types::I8, flags, c_addr, 0);
                let w = self.fb.ins().uextend(types::I32, b);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::I16 => {
                let h = self.fb.ins().load(types::I16, flags, c_addr, 0);
                let w = self.fb.ins().sextend(types::I32, h);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::U16 => {
                let h = self.fb.ins().load(types::I16, flags, c_addr, 0);
                let w = self.fb.ins().uextend(types::I32, h);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::Bool => {
                let b = self.fb.ins().load(types::I8, flags, c_addr, 0);
                let w = self.fb.ins().uextend(types::I32, b);
                let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, w, 1);
                let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                self.foreign_failure_on(bad, status)?;
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::Char => {
                let w = self.fb.ins().load(types::I32, flags, c_addr, 0);
                self.validate_char_scalar(w)?;
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::I32 | CFieldType::U32 | CFieldType::F32 | CFieldType::CEnum { .. } => {
                let w = self.fb.ins().load(types::I32, flags, c_addr, 0);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::I64 | CFieldType::U64 | CFieldType::F64 | CFieldType::RawPtr => {
                let w = self.fb.ins().load(types::I64, flags, c_addr, 0);
                self.fb.ins().store(flags, w, ace_addr, 0);
            }
            CFieldType::CStr => {
                let cptr = self.fb.ins().load(types::I64, flags, c_addr, 0);
                let len = self.coll_i32_call("ace_foreign_cstr_len", &[types::I64], &[cptr])?;
                self.negative_guard_reason(len, 14)?;
                let empty_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let empty_addr = self.fb.ins().stack_addr(types::I64, empty_ss, 0);
                let z8 = self.fb.ins().iconst(types::I8, 0);
                self.fb.ins().store(flags, z8, empty_addr, 0);
                let zero64 = self.fb.ins().iconst(types::I64, 0);
                let is_null = self.fb.ins().icmp(IntCC::Equal, cptr, zero64);
                let safe_ptr = self.fb.ins().select(is_null, empty_addr, cptr);
                let (p, l) = self.abic_call(
                    "ac_rt_own_from_lit",
                    &[types::I64, types::I32],
                    &[safe_ptr, len],
                )?;
                self.negative_guard_reason(l, 14)?;
                self.fb.ins().store(flags, p, ace_addr, 0);
                self.fb.ins().store(flags, l, ace_addr, 8);
            }
            CFieldType::Struct(sub) => {
                self.emit_unpack_c_struct(sub, ace_mir_ty, c_addr, ace_addr)?;
            }
            CFieldType::Array { elem, len } => {
                let elem_mir_ty = match self.mir_type(ace_mir_ty)? {
                    MirType::List(lr) => lr.elem,
                    other => {
                        return Err(format!(
                            "repr(C) array field MIR type {ace_mir_ty} ({other:?}) is not List"
                        ))
                    }
                };
                let (elem_c_sz, _) = elem.size_align()?;
                let new_list_cell = self.scratch_cell();
                let new_list_addr = self.fb.ins().stack_addr(types::I64, new_list_cell, 0);
                let cap_val = self.fb.ins().iconst(types::I64, i64::from(*len));
                let st_new = self.coll_i32_call(
                    "mn_coll_list_new",
                    &[types::I64, types::I64],
                    &[new_list_addr, cap_val],
                )?;
                self.negative_guard_reason(st_new, 11)?;
                let new_list_bits = self.fb.ins().load(types::I64, flags, new_list_addr, 0);

                let elem_cell = self.scratch_cell();
                let elem_cell_addr = self.fb.ins().stack_addr(types::I64, elem_cell, 0);
                let ace_elem_sz = if let Some(MirType::Record(er)) = self.unit.types.get(elem_mir_ty as usize) {
                    let er_c = er.clone();
                    layout::record_layout(self.unit, elem_mir_ty, &er_c, &mut self.layouts)
                        .map_err(|e| format!("array struct elem layout: {e:?}"))?
                        .size
                        .max(8) as u32
                } else if matches!(&**elem, CFieldType::CStr) {
                    16
                } else {
                    8
                };
                let ace_elem_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    ace_elem_sz,
                    3,
                ));
                let ace_elem_addr = self.fb.ins().stack_addr(types::I64, ace_elem_ss, 0);

                let hdr = self.fb.create_block();
                let body = self.fb.create_block();
                let exit = self.fb.create_block();
                self.fb.append_block_param(hdr, types::I32);
                let want_len = self.fb.ins().iconst(types::I32, i64::from(*len));
                let zero_idx = self.fb.ins().iconst(types::I32, 0);
                self.fb.ins().jump(hdr, &[BlockArg::Value(zero_idx)]);

                self.fb.switch_to_block(hdr);
                let idx = self.fb.block_params(hdr)[0];
                let cond = self.fb.ins().icmp(IntCC::SignedLessThan, idx, want_len);
                self.fb.ins().brif(cond, body, &[], exit, &[]);

                self.fb.switch_to_block(body);
                let idx64 = self.fb.ins().uextend(types::I64, idx);
                let c_off = self.fb.ins().imul_imm(idx64, i64::from(elem_c_sz));
                let c_elem_addr = self.fb.ins().iadd(c_addr, c_off);
                self.emit_unpack_c_field(elem, elem_mir_ty, c_elem_addr, ace_elem_addr)?;
                if matches!(&**elem, CFieldType::Struct(_)) {
                    self.fill_record_node(elem_mir_ty, ace_elem_addr, elem_cell_addr)?;
                } else if matches!(&**elem, CFieldType::CStr) {
                    let p = self.fb.ins().load(types::I64, flags, ace_elem_addr, 0);
                    let l = self.fb.ins().load(types::I32, flags, ace_elem_addr, 8);
                    let st_lit = self.coll_i32_call(
                        "mn_coll_literal",
                        &[types::I64, types::I64, types::I32],
                        &[elem_cell_addr, p, l],
                    )?;
                    self.negative_guard(st_lit)?;
                } else if matches!(
                    &**elem,
                    CFieldType::I64 | CFieldType::U64 | CFieldType::F64 | CFieldType::RawPtr
                ) {
                    let bits = self.fb.ins().load(types::I64, flags, ace_elem_addr, 0);
                    self.store_cell(elem_cell_addr, bits);
                } else {
                    let w32 = self.fb.ins().load(types::I32, flags, ace_elem_addr, 0);
                    let bits = self.fb.ins().uextend(types::I64, w32);
                    self.store_cell(elem_cell_addr, bits);
                }
                let st_ins = self.coll_i32_call(
                    "mn_coll_list_insert",
                    &[types::I64, types::I32, types::I64],
                    &[new_list_bits, idx, elem_cell_addr],
                )?;
                self.negative_guard(st_ins)?;
                let next_idx = self.fb.ins().iadd_imm(idx, 1);
                self.fb.ins().jump(hdr, &[BlockArg::Value(next_idx)]);

                self.fb.seal_block(hdr);
                self.fb.seal_block(body);
                self.fb.seal_block(exit);
                self.fb.switch_to_block(exit);

                self.drop_cell(ace_addr)?;
                self.copy_cell(new_list_addr, ace_addr);
            }
        }
        Ok(())
    }

    fn emit_unpack_c_struct(
        &mut self,
        def: &ace_foreign_contract::resource::CStructDef,
        mir_rec_ty: u32,
        c_addr: Value,
        ace_addr: Value,
    ) -> Result<(), String> {
        let r = match self.mir_type(mir_rec_ty)? {
            MirType::Record(r) | MirType::RecordView(r) => r.clone(),
            other => {
                return Err(format!(
                    "repr(C) unpack MIR type {mir_rec_ty} ({other:?}) is not a record"
                ))
            }
        };
        let ace_layout = layout::record_layout(self.unit, mir_rec_ty, &r, &mut self.layouts)
            .map_err(|e| format!("repr(C) unpack ace layout: {e:?}"))?;
        let c_layout = def.layout()?;
        for (idx, ((_, fty), fd)) in def.fields.iter().zip(&r.fields).enumerate() {
            let a_off = ace_layout.field_off[idx] as i32;
            let c_off = c_layout.field_offsets[idx] as i32;
            let c_ptr = self.addr_plus(c_addr, c_off);
            let a_ptr = self.addr_plus(ace_addr, a_off);
            self.emit_unpack_c_field(fty, fd.ty, c_ptr, a_ptr)?;
        }
        Ok(())
    }

    fn emit_handle_drop_ptr(
        &mut self,
        def: &ace_foreign_contract::resource::OpaqueHandleDef,
    ) -> Result<Value, String> {
        if let Some(ref sym) = def.drop_symbol {
            let mut sig = Signature::new(self.conv);
            sig.params.push(AbiParam::new(types::I64));
            if def.drop_returns_i32 {
                sig.returns.push(AbiParam::new(types::I32));
            }
            let fid = self
                .om
                .declare_function(sym, Linkage::Import, &sig)
                .map_err(|e| format!("declare handle drop symbol {sym}: {e}"))?;
            let fref = self.om.declare_func_in_func(fid, self.fb.func);
            Ok(self.fb.ins().func_addr(types::I64, fref))
        } else {
            Ok(self.fb.ins().iconst(types::I64, 0))
        }
    }

    fn emit_structured_variant_pack(
        &mut self,
        dst: u32,
        arm_name: &str,
        payload_cell: Option<Value>,
    ) -> Result<(), String> {
        let dst_ty = self.slot_ty(dst);
        let disc = match self.mir_type(dst_ty)? {
            MirType::Variant(vt) => vt
                .arms
                .iter()
                .position(|a| a.name == arm_name)
                .ok_or_else(|| format!("foreign.structured: variant missing arm `{arm_name}`"))?,
            _ => return Err("foreign.structured: dst slot is not a Variant".into()),
        };
        let d = self.agg_addr(dst)?;
        let disc_v = self.fb.ins().iconst(types::I64, disc as i64);
        let src_cell = payload_cell.unwrap_or_else(|| self.fb.ins().iconst(types::I64, 0));
        let r = self.coll_i32_call(
            "mn_coll_variant_pack",
            &[types::I64, types::I64, types::I64],
            &[d, disc_v, src_cell],
        )?;
        self.negative_guard_reason(r, 37)?;
        Ok(())
    }

    fn emit_pack_typed_slice_elem(
        &mut self,
        elem: &ace_foreign_contract::resource::SliceElem,
        elem_mir_ty: u32,
        cell_addr: Value,
        c_elem_addr: Value,
        acquired_raw_bufs: &mut Vec<Value>,
    ) -> Result<(), String> {
        use ace_foreign_contract::resource::SliceElem;
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        let flags = cranelift_codegen::ir::MemFlags::trusted();
        let bits = self.fb.ins().load(types::I64, flags, cell_addr, 0);
        match elem {
            SliceElem::I8 | SliceElem::U8 => {
                let b = self.fb.ins().ireduce(types::I8, bits);
                self.fb.ins().store(flags, b, c_elem_addr, 0);
            }
            SliceElem::I16 | SliceElem::U16 => {
                let h = self.fb.ins().ireduce(types::I16, bits);
                self.fb.ins().store(flags, h, c_elem_addr, 0);
            }
            SliceElem::Bool => {
                let w32 = self.fb.ins().ireduce(types::I32, bits);
                let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, w32, 1);
                let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                self.foreign_failure_on(bad, status)?;
                let b = self.fb.ins().ireduce(types::I8, w32);
                self.fb.ins().store(flags, b, c_elem_addr, 0);
            }
            SliceElem::Char => {
                let w32 = self.fb.ins().ireduce(types::I32, bits);
                self.validate_char_scalar(w32)?;
                self.fb.ins().store(flags, w32, c_elem_addr, 0);
            }
            SliceElem::I32 | SliceElem::U32 | SliceElem::F32 => {
                let w32 = self.fb.ins().ireduce(types::I32, bits);
                self.fb.ins().store(flags, w32, c_elem_addr, 0);
            }
            SliceElem::I64 | SliceElem::U64 | SliceElem::F64 => {
                self.fb.ins().store(flags, bits, c_elem_addr, 0);
            }
            SliceElem::Rec(def) => {
                let r = match self.mir_type(elem_mir_ty)? {
                    MirType::Record(r) | MirType::RecordView(r) => r.clone(),
                    other => {
                        return Err(format!(
                            "typed slice elem MIR type {elem_mir_ty} ({other:?}) is not a record"
                        ))
                    }
                };
                let ace_layout = layout::record_layout(self.unit, elem_mir_ty, &r, &mut self.layouts)
                    .map_err(|e| format!("slice rec elem layout: {e:?}"))?;
                let ace_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    ace_layout.size.max(8) as u32,
                    3,
                ));
                let ace_elem_addr = self.fb.ins().stack_addr(types::I64, ace_ss, 0);
                self.def_record_node(ace_elem_addr, bits, elem_mir_ty)?;
                self.emit_pack_c_struct(
                    def,
                    elem_mir_ty,
                    ace_elem_addr,
                    c_elem_addr,
                    acquired_raw_bufs,
                )?;
            }
        }
        Ok(())
    }

    fn emit_unpack_typed_slice_elem(
        &mut self,
        elem: &ace_foreign_contract::resource::SliceElem,
        elem_mir_ty: u32,
        c_elem_addr: Value,
        cell_addr: Value,
    ) -> Result<(), String> {
        use ace_foreign_contract::resource::SliceElem;
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        let flags = cranelift_codegen::ir::MemFlags::trusted();
        match elem {
            SliceElem::I8 => {
                let b = self.fb.ins().load(types::I8, flags, c_elem_addr, 0);
                let w = self.fb.ins().sextend(types::I32, b);
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::U8 => {
                let b = self.fb.ins().load(types::I8, flags, c_elem_addr, 0);
                let bits = self.fb.ins().uextend(types::I64, b);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::I16 => {
                let h = self.fb.ins().load(types::I16, flags, c_elem_addr, 0);
                let w = self.fb.ins().sextend(types::I32, h);
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::U16 => {
                let h = self.fb.ins().load(types::I16, flags, c_elem_addr, 0);
                let bits = self.fb.ins().uextend(types::I64, h);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::Bool => {
                let b = self.fb.ins().load(types::I8, flags, c_elem_addr, 0);
                let w = self.fb.ins().uextend(types::I32, b);
                let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, w, 1);
                let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                self.foreign_failure_on(bad, status)?;
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::Char => {
                let w = self.fb.ins().load(types::I32, flags, c_elem_addr, 0);
                self.validate_char_scalar(w)?;
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::I32 | SliceElem::U32 | SliceElem::F32 => {
                let w = self.fb.ins().load(types::I32, flags, c_elem_addr, 0);
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::I64 | SliceElem::U64 | SliceElem::F64 => {
                let bits = self.fb.ins().load(types::I64, flags, c_elem_addr, 0);
                self.store_cell(cell_addr, bits);
            }
            SliceElem::Rec(def) => {
                let r = match self.mir_type(elem_mir_ty)? {
                    MirType::Record(r) | MirType::RecordView(r) => r.clone(),
                    other => {
                        return Err(format!(
                            "typed slice elem MIR type {elem_mir_ty} ({other:?}) is not a record"
                        ))
                    }
                };
                let ace_layout = layout::record_layout(self.unit, elem_mir_ty, &r, &mut self.layouts)
                    .map_err(|e| format!("slice rec elem layout: {e:?}"))?;
                let ace_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    ace_layout.size.max(8) as u32,
                    3,
                ));
                let ace_elem_addr = self.fb.ins().stack_addr(types::I64, ace_ss, 0);
                self.emit_unpack_c_struct(def, elem_mir_ty, c_elem_addr, ace_elem_addr)?;
                self.fill_record_node(elem_mir_ty, ace_elem_addr, cell_addr)?;
                self.drop_list_paths(ace_elem_addr, elem_mir_ty)?;
            }
        }
        Ok(())
    }

    fn foreign_abi(&self) -> Result<ace_foreign_contract::plan::ProviderAbi, String> {
        use ace_foreign_contract::plan::ProviderAbi;
        use cranelift_codegen::isa::CallConv;
        match self.conv {
            CallConv::WindowsFastcall => Ok(ProviderAbi::Win64),
            CallConv::SystemV => match self.om.isa().triple().architecture {
                target_lexicon::Architecture::X86_64 => Ok(ProviderAbi::SysV),
                target_lexicon::Architecture::Aarch64(_) => Ok(ProviderAbi::Aapcs64),
                _ => Err("foreign.abi: unsupported Linux architecture".into()),
            },
            _ => Err("foreign.abi: unsupported calling convention".into()),
        }
    }

    fn emit_resource_foreign_call(
        &mut self,
        res: &ace_foreign_contract::resource::ResourceSig,
        declaration: &ace_foreign_contract::manual::SourceDecl,
        reference: cranelift_codegen::ir::FuncRef,
        dst: u32,
        args: &[u32],
        callbacks: &[(u16, String)],
    ) -> Result<(), String> {
        use ace_foreign_contract::aggregate::{Lane, Pass};
        use ace_foreign_contract::plan::ProviderAbi;
        use ace_foreign_contract::resource::{
            win64_is_register_sized, ResKind, ResOut, ResourceForm, ViewRole,
        };
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        const WIDE_RANGE_STATUS: i64 = -2147483646;
        let mut values: Vec<Value> = Vec::new();
        let abi = self.foreign_abi()?;
        let arm = abi == ProviderAbi::Aapcs64;
        let aggregate = crate::foreign_lower::aggregate_call_for_abi(res, self.conv, abi)?;
        let sret_slot_addr: Option<(ace_foreign_contract::resource::CStructDef, Value)> =
            if !res.async_completion {
                if let ResourceForm::Pure {
                    ret: ResOut::RecVal(def),
                } = &res.form
                {
                    let cl = def.layout()?;
                    if aggregate.as_ref().map_or_else(
                        || !win64_is_register_sized(cl.size),
                        |call| call.result == Some(Pass::Indirect),
                    ) {
                        let min_align = if aggregate.is_some() { 8 } else { 4 };
                        let align_log2 = cl.align.max(min_align).trailing_zeros() as u8;
                        let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                            StackSlotKind::ExplicitSlot,
                            cl.size.max(1),
                            align_log2,
                        ));
                        let addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                        values.push(addr);
                        Some((def.clone(), addr))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
        if let ResourceForm::Fallible { ctx: Some(_), .. } = res.form {
            if let Some(symbol) = &declaration.context_symbol {
                let data = self
                    .om
                    .declare_data(symbol, Linkage::Import, true, false)
                    .map_err(|e| format!("declare foreign context: {e}"))?;
                let global = self.om.declare_data_in_func(data, self.fb.func);
                values.push(self.fb.ins().global_value(types::I64, global));
            }
        }
        struct RecShadow {
            orig: Value,
            shadow: Value,
            size: u64,
        }
        struct ReprCShadow {
            def: ace_foreign_contract::resource::CStructDef,
            mir_ty: u32,
            ace_addr: Value,
            c_addr: Value,
        }
        struct SliceShadow {
            elem: ace_foreign_contract::resource::SliceElem,
            elem_mir_ty: u32,
            elem_sz: u32,
            list_bits: Value,
            len_i32: Value,
            c_buf: Value,
        }
        let mut shadows: Vec<RecShadow> = Vec::new();
        let mut repr_c_shadows: Vec<ReprCShadow> = Vec::new();
        let mut slice_shadows: Vec<SliceShadow> = Vec::new();
        let mut acquired_out: Vec<Value> = Vec::new();
        let mut acquired_bytes: Vec<(Value, Value)> = Vec::new();
        let mut acquired_raw_bufs: Vec<Value> = Vec::new();
        let mut sync_cb_leases: Vec<(Value, bool)> = Vec::new();
        let mut sync_cb_pushed: Vec<Value> = Vec::new();
        let mut gp_used = 0usize;
        let mut fp_used = 0usize;
        for (i, p) in res.params.iter().enumerate() {
            let slot = args[i];
            match p {
                ResKind::I32 => {
                    let v = self.fb.use_var(self.v_scalar(slot)?);
                    let after_cb =
                        i > 0 && matches!(res.params[i - 1], ResKind::Callback { ctx: true });
                    if after_cb {
                        // the ctx seed: sign-extended to the i64 ctx lane
                        values.push(self.fb.ins().sextend(types::I64, v));
                    } else {
                        values.push(v);
                    }
                    gp_used = (gp_used + 1).min(8);
                }
                ResKind::Bool => {
                    let v = self.fb.use_var(self.v_scalar(slot)?);
                    let bad = self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, v, 1);
                    let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                    self.foreign_failure_on(bad, status)?;
                    values.push(self.fb.ins().ireduce(types::I8, v));
                    gp_used = (gp_used + 1).min(8);
                }
                ResKind::ViewText => {
                    let ptr = self.use_ptr(slot)?;
                    let len = self.use_len(slot)?;
                    values.push(ptr);
                    values.push(self.fb.ins().uextend(types::I64, len));
                }
                ResKind::ViewBytes if res.owned_bytes => {
                    let list_bits = self.list_bits(slot)?;
                    let ptr_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let len_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let ptr_addr = self.fb.ins().stack_addr(types::I64, ptr_ss, 0);
                    let len_addr = self.fb.ins().stack_addr(types::I64, len_ss, 0);
                    let st = self.coll_i32_call(
                        "ace_foreign_bytes_from_list",
                        &[types::I64, types::I64, types::I64],
                        &[list_bits, ptr_addr, len_addr],
                    )?;
                    let st_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    self.foreign_failure_on(st_bad, st)?;
                    let p = self.fb.ins().stack_load(types::I64, ptr_ss, 0);
                    let l = self.fb.ins().stack_load(types::I64, len_ss, 0);
                    values.push(p);
                    values.push(l);
                    acquired_bytes.push((p, l));
                }
                ResKind::ViewBytes => {
                    return Err("ViewBytes resource lane requires `owned_bytes`".into());
                }
                ResKind::OutBytes => {
                    let buf_id = self.fb.use_var(self.v_scalar(slot)?);
                    let dst_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let cap_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let dst_addr = self.fb.ins().stack_addr(types::I64, dst_ss, 0);
                    let cap_addr = self.fb.ins().stack_addr(types::I64, cap_ss, 0);
                    let mut acq_sig = Signature::new(self.conv);
                    acq_sig.params.push(AbiParam::new(types::I32));
                    acq_sig.params.push(AbiParam::new(types::I64));
                    acq_sig.params.push(AbiParam::new(types::I64));
                    acq_sig.returns.push(AbiParam::new(types::I32));
                    let acq_id = self
                        .om
                        .declare_function("ace_foreign_out_acquire", Linkage::Import, &acq_sig)
                        .map_err(|e| format!("declare ace_foreign_out_acquire: {e}"))?;
                    let acq_ref = self.om.declare_func_in_func(acq_id, self.fb.func);
                    let acq_call = self.fb.ins().call(acq_ref, &[buf_id, dst_addr, cap_addr]);
                    let acq_st = self.fb.inst_results(acq_call)[0];
                    let acq_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, acq_st, 0);
                    self.foreign_failure_on(acq_bad, acq_st)?;
                    let dst_ptr = self.fb.ins().stack_load(types::I64, dst_ss, 0);
                    let cap = self.fb.ins().stack_load(types::I64, cap_ss, 0);
                    values.push(dst_ptr);
                    values.push(cap);
                    acquired_out.push(buf_id);
                }
                ResKind::Rec { role, .. } => {
                    let addr = self.view_addr(slot)?;
                    match role {
                        ViewRole::Const => values.push(addr),
                        ViewRole::Mut | ViewRole::Out => {
                            let ty = self.unit.funcs[0].slots[slot as usize].ty;
                            let rec = match self.unit.types.get(ty as usize) {
                                Some(MirType::Record(r)) | Some(MirType::RecordView(r)) => {
                                    r.clone()
                                }
                                _ => return Err(format!("slot {slot} is not a record view")),
                            };
                            let layout = crate::layout::record_layout(
                                self.unit,
                                ty,
                                &rec,
                                &mut self.layouts,
                            )
                            .map_err(|e| format!("foreign shadow layout: {e:?}"))?;
                            let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                layout.size.max(1) as u32,
                                layout.align_log2 as u8,
                            ));
                            let shadow = self.fb.ins().stack_addr(types::I64, ss, 0);
                            if *role == ViewRole::Mut {
                                self.copy_bytes_aligned(shadow, addr, layout.size, true);
                            } else {
                                // Out: the provider must not read caller
                                // bytes; the shadow starts zeroed.
                                let flags = cranelift_codegen::ir::MemFlags::trusted();
                                let mut off = 0u64;
                                while layout.size - off >= 8 {
                                    let z = self.fb.ins().iconst(types::I64, 0);
                                    self.fb.ins().store(flags, z, shadow, off as i32);
                                    off += 8;
                                }
                                while layout.size - off >= 4 {
                                    let z = self.fb.ins().iconst(types::I32, 0);
                                    self.fb.ins().store(flags, z, shadow, off as i32);
                                    off += 4;
                                }
                                while layout.size - off >= 2 {
                                    let z = self.fb.ins().iconst(types::I16, 0);
                                    self.fb.ins().store(flags, z, shadow, off as i32);
                                    off += 2;
                                }
                                if layout.size > off {
                                    let z = self.fb.ins().iconst(types::I8, 0);
                                    self.fb.ins().store(flags, z, shadow, off as i32);
                                }
                            }
                            values.push(shadow);
                            shadows.push(RecShadow {
                                orig: addr,
                                shadow,
                                size: layout.size,
                            });
                        }
                    }
                }
                ResKind::RecVal(def) => {
                    if !res.repr_c {
                        return Err("foreign by-value struct requires `repr_c`".into());
                    }
                    let ace_addr = self.view_addr(slot)?;
                    let ace_ty = self.slot_ty(slot);
                    let cl = def.layout()?;
                    // Whole eightbyte loads and stack copies include tail padding.
                    let size = if aggregate.is_some() {
                        cl.size.next_multiple_of(8)
                    } else {
                        cl.size
                    };
                    let min_align = if aggregate.is_some() { 8 } else { 4 };
                    let align_log2 = cl.align.max(min_align).trailing_zeros() as u8;
                    let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        size.max(1),
                        align_log2,
                    ));
                    let c_addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                    let zero = self.fb.ins().iconst(types::I8, 0);
                    let flags = cranelift_codegen::ir::MemFlags::trusted();
                    for off in 0..size {
                        self.fb.ins().store(flags, zero, c_addr, off as i32);
                    }
                    self.emit_pack_c_struct(def, ace_ty, ace_addr, c_addr, &mut acquired_raw_bufs)?;
                    if let Some(call) = &aggregate {
                        if call.args[i].reference {
                            // AAPCS64 B.4: pass pointer to the caller-owned private copy.
                            values.push(c_addr);
                            gp_used = (gp_used + 1).min(8);
                        } else {
                            match &call.args[i].place {
                                Pass::Registers(lanes) => {
                                    let mut off = 0i32;
                                    for &lane in lanes {
                                        let ty = crate::foreign_lower::eightbyte_ty(lane);
                                        values.push(self.fb.ins().stack_load(ty, ss, off));
                                        off += crate::foreign_lower::lane_step(lane);
                                        if lane == Lane::Gp {
                                            gp_used = (gp_used + 1).min(8);
                                        } else {
                                            fp_used = (fp_used + 1).min(8);
                                        }
                                    }
                                }
                                Pass::Stack(words) if arm => {
                                    if crate::foreign_lower::is_aapcs64_hfa(def)? {
                                        for _ in fp_used..8 {
                                            values.push(self.fb.ins().f64const(0.0));
                                        }
                                        fp_used = 8;
                                        for idx in 0..*words {
                                            values.push(self.fb.ins().stack_load(
                                                types::F64,
                                                ss,
                                                idx as i32 * 8,
                                            ));
                                        }
                                    } else {
                                        for _ in gp_used..8 {
                                            values.push(self.fb.ins().iconst(types::I64, 0));
                                        }
                                        gp_used = 8;
                                        for idx in 0..*words {
                                            values.push(self.fb.ins().stack_load(
                                                types::I64,
                                                ss,
                                                idx as i32 * 8,
                                            ));
                                        }
                                    }
                                }
                                Pass::Stack(_) => values.push(c_addr),
                                Pass::Indirect => {
                                    unreachable!("indirect copy address uses reference=true")
                                }
                            }
                        }
                    } else if win64_is_register_sized(cl.size) {
                        let rty = match cl.size {
                            1 => types::I8,
                            2 => types::I16,
                            4 => types::I32,
                            8 => types::I64,
                            _ => unreachable!(),
                        };
                        values.push(self.fb.ins().stack_load(rty, ss, 0));
                    } else {
                        values.push(c_addr);
                    }
                }
                ResKind::RecPtr { def, role } => {
                    if !res.repr_c {
                        return Err("foreign repr(C) pointer requires `repr_c`".into());
                    }
                    let ace_addr = self.view_addr(slot)?;
                    let ace_ty = self.slot_ty(slot);
                    let cl = def.layout()?;
                    let align_log2 = cl.align.max(4).trailing_zeros() as u8;
                    let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        cl.size.max(1),
                        align_log2,
                    ));
                    let c_addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                    let zero = self.fb.ins().iconst(types::I8, 0);
                    let flags = cranelift_codegen::ir::MemFlags::trusted();
                    for off in 0..cl.size {
                        self.fb.ins().store(flags, zero, c_addr, off as i32);
                    }
                    if *role != ViewRole::Out {
                        self.emit_pack_c_struct(
                            def,
                            ace_ty,
                            ace_addr,
                            c_addr,
                            &mut acquired_raw_bufs,
                        )?;
                    }
                    values.push(c_addr);
                    gp_used = (gp_used + 1).min(8);
                    if matches!(role, ViewRole::Mut | ViewRole::Out) {
                        repr_c_shadows.push(ReprCShadow {
                            def: def.clone(),
                            mir_ty: ace_ty,
                            ace_addr,
                            c_addr,
                        });
                    }
                }
                ResKind::CEnum(def) => {
                    if !res.repr_c {
                        return Err("foreign enum param requires `repr_c`".into());
                    }
                    let v = if def.unsigned {
                        self.fb.use_var(self.v_wide(slot)?)
                    } else {
                        self.fb.use_var(self.v_scalar(slot)?)
                    };
                    self.validate_cenum_discriminant(def, v)?;
                    values.push(v);
                    gp_used = (gp_used + 1).min(8);
                }
                ResKind::Handle { .. } => {
                    let v = self.fb.use_var(self.v_scalar(slot)?);
                    values.push(self.fb.ins().sextend(types::I64, v));
                }
                ResKind::TypedHandle { consume, .. } => {
                    if !res.typed_handles {
                        return Err("typed handle param requires `typed_handles`".into());
                    }
                    let cell = self.agg_addr(slot)?;
                    let out_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let out_addr = self.fb.ins().stack_addr(types::I64, out_ss, 0);
                    let helper = if *consume {
                        "mn_coll_handle_take"
                    } else {
                        "mn_coll_handle_raw"
                    };
                    let st = self.coll_i32_call(helper, &[types::I64, types::I64], &[cell, out_addr])?;
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    self.foreign_failure_on(bad, st)?;
                    let raw = self.fb.ins().stack_load(types::I64, out_ss, 0);
                    values.push(raw);
                }
                // PLAN-939 S07: typed-peer-only wide lanes have no
                // checked-source marshalling unless `res.wide_scalars` (`FFI-1B`).
                ResKind::BufViewI64 => {
                    return Err(
                        "typed-peer-only resource lane has no checked-source marshalling".into(),
                    );
                }
                ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
                    if !res.wide_scalars =>
                {
                    return Err(
                        "wide scalar resource lane requires `wide_scalars`".into(),
                    );
                }
                ResKind::U32 | ResKind::I64 | ResKind::U64 => {
                    let v = self.fb.use_var(self.v_wide(slot)?);
                    values.push(v);
                    gp_used = (gp_used + 1).min(8);
                }
                ResKind::Char => {
                    let v = self.fb.use_var(self.v_scalar(slot)?);
                    values.push(v);
                    gp_used = (gp_used + 1).min(8);
                }
                ResKind::F32 => {
                    let bits = self.fb.use_var(self.v_wide(slot)?);
                    let f = self.fb.ins().bitcast(
                        types::F32,
                        cranelift_codegen::ir::MemFlags::new(),
                        bits,
                    );
                    values.push(f);
                    fp_used = (fp_used + 1).min(8);
                }
                ResKind::F64 => {
                    let bits = self.fb.use_var(self.v_wide(slot)?);
                    let f = self.fb.ins().bitcast(
                        types::F64,
                        cranelift_codegen::ir::MemFlags::new(),
                        bits,
                    );
                    values.push(f);
                    fp_used = (fp_used + 1).min(8);
                }
                ResKind::Callback { .. } => {
                    // PLAN-939 S06: the NAMED target rides the instruction;
                    // the physical argument is the static trampoline's
                    // address (never a guessed function pointer).
                    let (_, name) = callbacks
                        .iter()
                        .find(|(l, _)| *l as usize == i)
                        .ok_or_else(|| format!("foreign callback lane {i} has no named target"))?;
                    let tramp = self.emit_callback_trampoline(name)?;
                    values.push(tramp);
                }
                ResKind::GeneralCallback(cb_sig) => {
                    if !res.general_callbacks {
                        return Err(
                            "general callback resource parameter requires `general_callbacks`"
                                .into(),
                        );
                    }
                    let closure_addr = self.agg_addr(slot)?;
                    let storable_flag = self.fb.ins().iconst(
                        types::I32,
                        i64::from(cb_sig.mode == ace_foreign_contract::resource::CallbackMode::Storable),
                    );
                    let reg_ref = self.rt_ref(
                        "ace_cb_lease_register",
                        &[types::I64, types::I32],
                        &[types::I64],
                    )?;
                    let reg_call = self.fb.ins().call(reg_ref, &[closure_addr, storable_flag]);
                    let token = self.fb.inst_results(reg_call)[0];
                    let no_lease = self.fb.ins().icmp_imm(IntCC::Equal, token, 0);
                    let cb_err = self.fb.ins().iconst(types::I32, -2147483645i64);
                    self.foreign_failure_on(no_lease, cb_err)?;

                    match cb_sig.mode {
                        ace_foreign_contract::resource::CallbackMode::Sync => {
                            if cb_sig.userdata_pos.is_some() {
                                let tramp = self.emit_general_callback_trampoline(cb_sig, false)?;
                                values.push(tramp);
                                values.push(token);
                            } else {
                                let pool_ref = self.rt_ref(
                                    "ace_cb_pool_alloc",
                                    &[types::I64],
                                    &[types::I64],
                                )?;
                                let pool_call = self.fb.ins().call(pool_ref, &[token]);
                                let pool_idx = self.fb.inst_results(pool_call)[0];
                                let zero64 = self.fb.ins().iconst(types::I64, 0);
                                let full =
                                    self.fb.ins().icmp(IntCC::SignedLessThan, pool_idx, zero64);
                                let full_err = self.fb.ins().iconst(types::I32, -2147483645i64);
                                self.foreign_failure_on(full, full_err)?;
                                let thunks = self.emit_general_callback_pool_thunks(cb_sig)?;
                                let mut selected = thunks[0];
                                for (k, taddr) in thunks.iter().enumerate().skip(1) {
                                    let is_k = self.fb.ins().icmp_imm(IntCC::Equal, pool_idx, k as i64);
                                    selected = self.fb.ins().select(is_k, *taddr, selected);
                                }
                                values.push(selected);
                            }
                            sync_cb_leases.push((token, false));
                        }
                        ace_foreign_contract::resource::CallbackMode::Storable => {
                            if cb_sig.userdata_pos.is_some() {
                                let tramp = self.emit_general_callback_trampoline(cb_sig, false)?;
                                values.push(tramp);
                                values.push(token);
                            } else {
                                let pool_ref = self.rt_ref(
                                    "ace_cb_pool_alloc",
                                    &[types::I64],
                                    &[types::I64],
                                )?;
                                let pool_call = self.fb.ins().call(pool_ref, &[token]);
                                let pool_idx = self.fb.inst_results(pool_call)[0];
                                let zero64 = self.fb.ins().iconst(types::I64, 0);
                                let full =
                                    self.fb.ins().icmp(IntCC::SignedLessThan, pool_idx, zero64);
                                let full_err = self.fb.ins().iconst(types::I32, -2147483645i64);
                                self.foreign_failure_on(full, full_err)?;
                                let thunks = self.emit_general_callback_pool_thunks(cb_sig)?;
                                let mut selected = thunks[0];
                                for (k, taddr) in thunks.iter().enumerate().skip(1) {
                                    let is_k = self.fb.ins().icmp_imm(IntCC::Equal, pool_idx, k as i64);
                                    selected = self.fb.ins().select(is_k, *taddr, selected);
                                }
                                values.push(selected);
                            }
                        }
                    }
                }
                ResKind::TypedSlice { elem, role } => {
                    if !res.typed_slices {
                        return Err("typed slice lane requires `typed_slices`".into());
                    }
                    let list_ty = self.slot_ty(slot);
                    let elem_mir_ty = match self.mir_type(list_ty)? {
                        MirType::List(lr) => lr.elem,
                        other => {
                            return Err(format!(
                                "typed slice slot MIR type {list_ty} ({other:?}) is not List"
                            ))
                        }
                    };
                    let list_bits = self.list_bits(slot)?;
                    let len_i32 =
                        self.coll_i32_call("mn_coll_list_len", &[types::I64], &[list_bits])?;
                    self.negative_guard_reason(len_i32, 12)?;
                    let len_u64 = self.fb.ins().uextend(types::I64, len_i32);
                    let (elem_sz, _) = elem.elem_layout()?;
                    let max_elems = (1_048_576u64) / u64::from(elem_sz.max(1));
                    let max_elems_v = self.fb.ins().iconst(types::I64, max_elems as i64);
                    let over_len = self
                        .fb
                        .ins()
                        .icmp(IntCC::UnsignedGreaterThan, len_u64, max_elems_v);
                    let bounds_st = self.fb.ins().iconst(types::I32, -2147483646i64);
                    self.foreign_failure_on(over_len, bounds_st)?;
                    let byte_sz = self.fb.ins().imul_imm(len_u64, i64::from(elem_sz));
                    let alloc_ref =
                        self.rt_ref("ace_foreign_raw_alloc", &[types::I64], &[types::I64])?;
                    let alloc_call = self.fb.ins().call(alloc_ref, &[byte_sz]);
                    let c_buf = self.fb.inst_results(alloc_call)[0];
                    let zero64 = self.fb.ins().iconst(types::I64, 0);
                    let is_null = self.fb.ins().icmp(IntCC::Equal, c_buf, zero64);
                    let mem_st = self.fb.ins().iconst(types::I32, -2147483645i64);
                    self.foreign_failure_on(is_null, mem_st)?;
                    acquired_raw_bufs.push(c_buf);

                    if *role != ViewRole::Out {
                        let elem_cell = self.scratch_cell();
                        let elem_cell_addr = self.fb.ins().stack_addr(types::I64, elem_cell, 0);
                        let hdr = self.fb.create_block();
                        let body = self.fb.create_block();
                        let exit = self.fb.create_block();
                        self.fb.append_block_param(hdr, types::I32);
                        let z0 = self.fb.ins().iconst(types::I32, 0);
                        self.fb.ins().jump(hdr, &[cranelift_codegen::ir::BlockArg::Value(z0)]);

                        self.fb.switch_to_block(hdr);
                        let idx = self.fb.block_params(hdr)[0];
                        let cond = self.fb.ins().icmp(IntCC::SignedLessThan, idx, len_i32);
                        self.fb.ins().brif(cond, body, &[], exit, &[]);

                        self.fb.switch_to_block(body);
                        let st = self.coll_i32_call(
                            "mn_coll_list_get",
                            &[types::I64, types::I64, types::I32],
                            &[elem_cell_addr, list_bits, idx],
                        )?;
                        self.negative_guard_reason(st, 14)?;
                        let idx64 = self.fb.ins().uextend(types::I64, idx);
                        let off = self.fb.ins().imul_imm(idx64, i64::from(elem_sz));
                        let c_elem_addr = self.fb.ins().iadd(c_buf, off);
                        self.emit_pack_typed_slice_elem(
                            elem,
                            elem_mir_ty,
                            elem_cell_addr,
                            c_elem_addr,
                            &mut acquired_raw_bufs,
                        )?;
                        self.drop_cell(elem_cell_addr)?;
                        let next_idx = self.fb.ins().iadd_imm(idx, 1);
                        self.fb.ins().jump(
                            hdr,
                            &[cranelift_codegen::ir::BlockArg::Value(next_idx)],
                        );

                        self.fb.seal_block(hdr);
                        self.fb.seal_block(body);
                        self.fb.seal_block(exit);
                        self.fb.switch_to_block(exit);
                    }
                    values.push(c_buf);
                    values.push(len_u64);
                    if matches!(role, ViewRole::Mut | ViewRole::Out) {
                        slice_shadows.push(SliceShadow {
                            elem: elem.clone(),
                            elem_mir_ty,
                            elem_sz,
                            list_bits,
                            len_i32,
                            c_buf,
                        });
                    }
                }
                ResKind::RawPtr { .. } => {
                    if !res.typed_slices {
                        return Err("raw pointer lane requires `typed_slices`".into());
                    }
                    let v = self.fb.use_var(self.v_wide(slot)?);
                    values.push(v);
                }
            }
        }
        for (tok, needs_push) in &sync_cb_leases {
            if *needs_push {
                let st = self.coll_i32_call("ace_cb_sync_push", &[types::I64], &[*tok])?;
                let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                self.foreign_failure_on(bad, st)?;
                sync_cb_pushed.push(*tok);
            }
        }
        // Checked wide->i32 result conversion (named rejection, V-15).
        macro_rules! checked_narrow {
            ($wide:expr, $unsigned:expr) => {{
                let over = if $unsigned {
                    let limit = self.fb.ins().iconst(types::I64, i32::MAX as i64);
                    self.fb.ins().icmp(IntCC::UnsignedGreaterThan, $wide, limit)
                } else {
                    let hi = self.fb.ins().iconst(types::I64, i32::MAX as i64);
                    let lo = self.fb.ins().iconst(types::I64, i32::MIN as i64);
                    let a = self.fb.ins().icmp(IntCC::SignedGreaterThan, $wide, hi);
                    let b = self.fb.ins().icmp(IntCC::SignedLessThan, $wide, lo);
                    self.fb.ins().bor(a, b)
                };
                let status = self.fb.ins().iconst(types::I32, WIDE_RANGE_STATUS);
                self.foreign_failure_on(over, status)?;
                self.fb.ins().ireduce(types::I32, $wide)
            }};
        }
        macro_rules! release_acquired_bytes {
            () => {{
                for tok in &sync_cb_pushed {
                    let pop_ref = self.rt_ref("ace_cb_sync_pop", &[types::I64], &[])?;
                    self.fb.ins().call(pop_ref, &[*tok]);
                }
                for (tok, _) in &sync_cb_leases {
                    let rev_ref = self.rt_ref(
                        "ace_cb_lease_revoke",
                        &[types::I64],
                        &[types::I32],
                    )?;
                    self.fb.ins().call(rev_ref, &[*tok]);
                }
                if !acquired_bytes.is_empty() {
                    let rel = self.rt_ref(
                        "ace_foreign_bytes_release",
                        &[types::I64, types::I64],
                        &[],
                    )?;
                    for (bp, bl) in &acquired_bytes {
                        self.fb.ins().call(rel, &[*bp, *bl]);
                    }
                }
            }};
        }
        macro_rules! release_raw_bufs {
            () => {{
                if !acquired_raw_bufs.is_empty() {
                    let rfree = self.rt_ref("ace_foreign_raw_free", &[types::I64], &[])?;
                    for rp in &acquired_raw_bufs {
                        self.fb.ins().call(rfree, &[*rp]);
                    }
                }
            }};
        }
        macro_rules! alloc_zero_owned_buf {
            () => {{
                let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    32,
                    3,
                ));
                let addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                let z = self.fb.ins().iconst(types::I64, 0);
                let flags = cranelift_codegen::ir::MemFlags::trusted();
                for off in [0i32, 8, 16, 24] {
                    self.fb.ins().store(flags, z, addr, off);
                }
                addr
            }};
        }
        macro_rules! adopt_owned_result {
            ($buf_addr:expr, $is_str:expr) => {{
                if $is_str {
                    let out_len_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        4,
                        2,
                    ));
                    let out_len_addr = self.fb.ins().stack_addr(types::I64, out_len_ss, 0);
                    let adopt = self.rt_ref(
                        "ace_foreign_owned_str_adopt",
                        &[types::I64, types::I64],
                        &[types::I64],
                    )?;
                    let call = self.fb.ins().call(adopt, &[$buf_addr, out_len_addr]);
                    let p = self.fb.inst_results(call)[0];
                    let l = self.fb.ins().stack_load(types::I32, out_len_ss, 0);
                    let zero = self.fb.ins().iconst(types::I32, 0);
                    let bad = self.fb.ins().icmp(IntCC::SignedLessThan, l, zero);
                    self.foreign_failure_on(bad, l)?;
                    self.replace_owned_text(dst, p, l)?;
                } else {
                    let out_cell = self.agg_addr(dst)?;
                    self.drop_cell(out_cell)?;
                    let st = self.coll_i32_call(
                        "ace_foreign_owned_bytes_adopt",
                        &[types::I64, types::I64],
                        &[$buf_addr, out_cell],
                    )?;
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    self.foreign_failure_on(bad, st)?;
                }
            }};
        }
        macro_rules! commit_repr_c_shadows {
            () => {{
                for sh in &repr_c_shadows {
                    self.emit_unpack_c_struct(&sh.def, sh.mir_ty, sh.c_addr, sh.ace_addr)?;
                }
                for ss_item in &slice_shadows {
                    let tmp_cell = self.scratch_cell();
                    let tmp_cell_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                    let hdr = self.fb.create_block();
                    let body = self.fb.create_block();
                    let exit = self.fb.create_block();
                    self.fb.append_block_param(hdr, types::I32);
                    let z0 = self.fb.ins().iconst(types::I32, 0);
                    self.fb.ins().jump(hdr, &[cranelift_codegen::ir::BlockArg::Value(z0)]);

                    self.fb.switch_to_block(hdr);
                    let idx = self.fb.block_params(hdr)[0];
                    let cond = self.fb.ins().icmp(IntCC::SignedLessThan, idx, ss_item.len_i32);
                    self.fb.ins().brif(cond, body, &[], exit, &[]);

                    self.fb.switch_to_block(body);
                    let idx64 = self.fb.ins().uextend(types::I64, idx);
                    let off = self.fb.ins().imul_imm(idx64, i64::from(ss_item.elem_sz));
                    let c_elem_addr = self.fb.ins().iadd(ss_item.c_buf, off);
                    self.emit_unpack_typed_slice_elem(
                        &ss_item.elem,
                        ss_item.elem_mir_ty,
                        c_elem_addr,
                        tmp_cell_addr,
                    )?;
                    let st_set = self.coll_i32_call(
                        "mn_coll_list_set",
                        &[types::I64, types::I32, types::I64],
                        &[ss_item.list_bits, idx, tmp_cell_addr],
                    )?;
                    self.negative_guard_reason(st_set, 13)?;
                    self.drop_cell(tmp_cell_addr)?;
                    let next_idx = self.fb.ins().iadd_imm(idx, 1);
                    self.fb.ins().jump(
                        hdr,
                        &[cranelift_codegen::ir::BlockArg::Value(next_idx)],
                    );

                    self.fb.seal_block(hdr);
                    self.fb.seal_block(body);
                    self.fb.seal_block(exit);
                    self.fb.switch_to_block(exit);
                }
                release_raw_bufs!();
            }};
        }
        macro_rules! commit_all_shadows {
            () => {{
                for sh in &shadows {
                    self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                }
                commit_repr_c_shadows!();
            }};
        }
        if res.async_completion {
            let zero64 = self.fb.ins().iconst(types::I64, 0);
            let ready = self.fb.create_block();
            self.fb.append_block_param(ready, types::I32);
            self.fb.append_block_param(ready, types::I64);

            // PLAN-1480: Pre-submit scope check. If an active CancelScope is
            // already cancelled, expired, or closed, short-circuit BEFORE
            // opening a port slot or invoking the foreign provider (0 external calls).
            let pre_rc = self.coll_i32_call("ace_async_port_scope_precheck", &[], &[])?;
            let pre_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, pre_rc, 0);
            let pre_err = self.fb.create_block();
            let pre_ok = self.fb.create_block();
            self.fb.ins().brif(pre_bad, pre_err, &[], pre_ok, &[]);
            self.fb.seal_block(pre_err);
            self.fb.seal_block(pre_ok);

            self.fb.switch_to_block(pre_err);
            release_acquired_bytes!();
            self.fb.ins().jump(
                ready,
                &[
                    cranelift_codegen::ir::BlockArg::Value(pre_rc),
                    cranelift_codegen::ir::BlockArg::Value(zero64),
                ],
            );

            self.fb.switch_to_block(pre_ok);
            let open_ref = self.rt_ref("ace_async_port_open", &[], &[types::I64])?;
            let open_call = self.fb.ins().call(open_ref, &[]);
            let slot_id = self.fb.inst_results(open_call)[0];
            let bad_open = self.fb.ins().icmp(IntCC::Equal, slot_id, zero64);
            let open_st = self.fb.ins().iconst(types::I32, -2147483641i64);
            self.foreign_failure_on(bad_open, open_st)?;

            // Bind `slot_id` into the active checked wait-scope record so
            // independent cancellation propagates immediately without exposing
            // any mutable Auto List<int> address.
            let bind_rc =
                self.coll_i32_call("ace_async_port_scope_bind", &[types::I64], &[slot_id])?;
            let bind_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, bind_rc, 0);
            let bind_err = self.fb.create_block();
            let bind_ok = self.fb.create_block();
            self.fb.ins().brif(bind_bad, bind_err, &[], bind_ok, &[]);
            self.fb.seal_block(bind_err);
            self.fb.seal_block(bind_ok);

            self.fb.switch_to_block(bind_err);
            let abort_ref_bind = self.rt_ref("ace_async_port_abort_submit", &[types::I64], &[])?;
            self.fb.ins().call(abort_ref_bind, &[slot_id]);
            release_acquired_bytes!();
            self.fb.ins().jump(
                ready,
                &[
                    cranelift_codegen::ir::BlockArg::Value(bind_rc),
                    cranelift_codegen::ir::BlockArg::Value(zero64),
                ],
            );

            self.fb.switch_to_block(bind_ok);
            let done_ref = self.rt_ref("ace_async_port_done_fn", &[], &[types::I64])?;
            let done_call = self.fb.ins().call(done_ref, &[]);
            let done_fn = self.fb.inst_results(done_call)[0];
            let cptr_ref = self.rt_ref(
                "ace_async_port_cancel_flag_ptr",
                &[types::I64],
                &[types::I64],
            )?;
            let cptr_call = self.fb.ins().call(cptr_ref, &[slot_id]);
            let cancel_ptr = self.fb.inst_results(cptr_call)[0];

            values.push(done_fn);
            values.push(slot_id);
            values.push(cancel_ptr);

            let call = self.fb.ins().call(reference, &values);
            let submit_st = self.fb.inst_results(call)[0];

            let st_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                4,
                2,
            ));
            let val_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                8,
                3,
            ));
            let st_addr = self.fb.ins().stack_addr(types::I64, st_ss, 0);
            let val_addr = self.fb.ins().stack_addr(types::I64, val_ss, 0);

            let sub_ok = self.fb.create_block();
            let sub_err = self.fb.create_block();
            let sub_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, submit_st, 0);
            self.fb.ins().brif(sub_bad, sub_err, &[], sub_ok, &[]);
            self.fb.seal_block(sub_ok);
            self.fb.seal_block(sub_err);

            self.fb.switch_to_block(sub_err);
            let unbind_ref = self.rt_ref(
                "ace_async_port_scope_unbind",
                &[types::I64, types::I32],
                &[],
            )?;
            self.fb.ins().call(unbind_ref, &[slot_id, submit_st]);
            let cancel_ref = self.rt_ref("ace_async_port_abort_submit", &[types::I64], &[])?;
            self.fb.ins().call(cancel_ref, &[slot_id]);
            release_acquired_bytes!();
            self.fb.ins().jump(
                ready,
                &[
                    cranelift_codegen::ir::BlockArg::Value(submit_st),
                    cranelift_codegen::ir::BlockArg::Value(zero64),
                ],
            );

            self.fb.switch_to_block(sub_ok);
            let wait_ms = self.coll_i32_call("ace_async_port_scope_wait_timeout_ms", &[], &[])?;
            let wait_rc = self.coll_i32_call(
                "ace_async_port_wait",
                &[types::I64, types::I32, types::I64, types::I64],
                &[slot_id, wait_ms, st_addr, val_addr],
            )?;
            let classified_rc = self.coll_i32_call(
                "ace_async_port_scope_finish",
                &[types::I64, types::I32],
                &[slot_id, wait_rc],
            )?;
            release_acquired_bytes!();
            let wait_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, classified_rc, 0);
            let wait_err = self.fb.create_block();
            let wait_ok = self.fb.create_block();
            self.fb.ins().brif(wait_bad, wait_err, &[], wait_ok, &[]);
            self.fb.seal_block(wait_err);
            self.fb.seal_block(wait_ok);

            self.fb.switch_to_block(wait_err);
            self.fb.ins().jump(
                ready,
                &[
                    cranelift_codegen::ir::BlockArg::Value(classified_rc),
                    cranelift_codegen::ir::BlockArg::Value(zero64),
                ],
            );

            self.fb.switch_to_block(wait_ok);
            let done_st = self.fb.ins().stack_load(types::I32, st_ss, 0);
            let done_val = self.fb.ins().stack_load(types::I64, val_ss, 0);
            self.fb.ins().jump(
                ready,
                &[
                    cranelift_codegen::ir::BlockArg::Value(done_st),
                    cranelift_codegen::ir::BlockArg::Value(done_val),
                ],
            );

            self.fb.seal_block(ready);
            self.fb.switch_to_block(ready);
            let final_st = self.fb.block_params(ready)[0];
            let final_val = self.fb.block_params(ready)[1];

            let ret_lane = match &res.form {
                ResourceForm::Pure { ret } => Some(ret.clone()),
                ResourceForm::Fallible { out, .. } => out.clone(),
            };
            let unpack_async_val = |this: &mut Self, raw64: Value| -> Result<(), String> {
                match &ret_lane {
                    None | Some(ResOut::I32) | Some(ResOut::Handle { .. }) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        this.def_scalar(dst, w32)?;
                    }
                    Some(ResOut::Bool) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        let bad = this.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, w32, 1);
                        let bst = this.fb.ins().iconst(types::I32, -2147483647i64);
                        this.foreign_failure_on(bad, bst)?;
                        this.def_scalar(dst, w32)?;
                    }
                    Some(ResOut::CEnum(def)) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        this.validate_cenum_discriminant(def, w32)?;
                        if def.unsigned {
                            this.def_wide(dst, w32)?;
                        } else {
                            this.def_scalar(dst, w32)?;
                        }
                    }
                    Some(ResOut::U32) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        this.def_wide(dst, w32)?;
                    }
                    Some(ResOut::F32) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        this.def_wide(dst, w32)?;
                    }
                    Some(ResOut::I64 | ResOut::U64 | ResOut::F64) => {
                        this.def_wide(dst, raw64)?;
                    }
                    Some(ResOut::Char) => {
                        let w32 = this.fb.ins().ireduce(types::I32, raw64);
                        this.validate_char_scalar(w32)?;
                        this.def_scalar(dst, w32)?;
                    }
                    Some(ResOut::Void) => {}
                    Some(ResOut::TypedHandle(def)) => {
                        let is_null = this.fb.ins().icmp(IntCC::Equal, raw64, zero64);
                        let null_st = this.fb.ins().iconst(types::I32, -2147483644i64);
                        this.foreign_failure_on(is_null, null_st)?;
                        let drop_ptr = this.emit_handle_drop_ptr(def)?;
                        let dst_addr = this.agg_addr(dst)?;
                        let hst = this.coll_i32_call(
                            "mn_coll_handle_new",
                            &[types::I64, types::I64, types::I64],
                            &[dst_addr, raw64, drop_ptr],
                        )?;
                        let hbad = this.fb.ins().icmp_imm(IntCC::NotEqual, hst, 0);
                        this.foreign_failure_on(hbad, hst)?;
                    }
                    Some(other) => {
                        return Err(format!("async foreign return unsupported: {}", other.spell()))
                    }
                }
                Ok(())
            };

            if let Some(sr) = res.structured_error {
                use ace_foreign_contract::resource::StructuredReturn;
                let ok_arm = match sr {
                    StructuredReturn::ResultI32 => "Ok",
                    StructuredReturn::Option => "Some",
                };
                let fail_blk = self.fb.create_block();
                let ok_blk = self.fb.create_block();
                let done_blk = self.fb.create_block();
                let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, final_st, 0);
                self.fb.ins().brif(bad, fail_blk, &[], ok_blk, &[]);
                self.fb.seal_block(fail_blk);
                self.fb.seal_block(ok_blk);

                self.fb.switch_to_block(fail_blk);
                release_raw_bufs!();
                if sr == StructuredReturn::ResultI32 {
                    let err_cell = self.scratch_cell();
                    let err_addr = self.fb.ins().stack_addr(types::I64, err_cell, 0);
                    let sxt = self.fb.ins().sextend(types::I64, final_st);
                    self.store_cell(err_addr, sxt);
                    self.emit_structured_variant_pack(dst, "Err", Some(err_addr))?;
                } else {
                    self.emit_structured_variant_pack(dst, "None", None)?;
                }
                self.fb.ins().jump(done_blk, &[]);

                self.fb.switch_to_block(ok_blk);
                let tmp_cell = self.scratch_cell();
                let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                match &ret_lane {
                    Some(ResOut::TypedHandle(def)) => {
                        let is_null = self.fb.ins().icmp(IntCC::Equal, final_val, zero64);
                        if sr == StructuredReturn::Option {
                            let none_b = self.fb.create_block();
                            let some_b = self.fb.create_block();
                            let hd = self.fb.create_block();
                            self.fb.ins().brif(is_null, none_b, &[], some_b, &[]);
                            self.fb.seal_block(none_b);
                            self.fb.seal_block(some_b);

                            self.fb.switch_to_block(none_b);
                            self.emit_structured_variant_pack(dst, "None", None)?;
                            self.fb.ins().jump(hd, &[]);

                            self.fb.switch_to_block(some_b);
                            let drop_ptr = self.emit_handle_drop_ptr(def)?;
                            let hst = self.coll_i32_call(
                                "mn_coll_handle_new",
                                &[types::I64, types::I64, types::I64],
                                &[tmp_addr, final_val, drop_ptr],
                            )?;
                            let hbad = self.fb.ins().icmp_imm(IntCC::NotEqual, hst, 0);
                            self.foreign_failure_on(hbad, hst)?;
                            self.emit_structured_variant_pack(dst, "Some", Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                            self.fb.ins().jump(hd, &[]);

                            self.fb.seal_block(hd);
                            self.fb.switch_to_block(hd);
                        } else {
                            let null_st = self.fb.ins().iconst(types::I32, -2147483644i64);
                            self.foreign_failure_on(is_null, null_st)?;
                            let drop_ptr = self.emit_handle_drop_ptr(def)?;
                            let hst = self.coll_i32_call(
                                "mn_coll_handle_new",
                                &[types::I64, types::I64, types::I64],
                                &[tmp_addr, final_val, drop_ptr],
                            )?;
                            let hbad = self.fb.ins().icmp_imm(IntCC::NotEqual, hst, 0);
                            self.foreign_failure_on(hbad, hst)?;
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                        }
                    }
                    _ => {
                        let bits = match &ret_lane {
                            None | Some(ResOut::Void) => zero64,
                            Some(ResOut::I64 | ResOut::U64 | ResOut::F64) => final_val,
                            Some(_) => {
                                let w32 = self.fb.ins().ireduce(types::I32, final_val);
                                self.fb.ins().uextend(types::I64, w32)
                            }
                        };
                        self.store_cell(tmp_addr, bits);
                        self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                    }
                }
                commit_all_shadows!();
                self.fb.ins().jump(done_blk, &[]);
                self.fb.seal_block(done_blk);
                self.fb.switch_to_block(done_blk);
                return Ok(());
            }

            let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, final_st, 0);
            let fail_blk = self.fb.create_block();
            let ok_blk = self.fb.create_block();
            self.fb.ins().brif(bad, fail_blk, &[], ok_blk, &[]);
            self.fb.seal_block(fail_blk);
            self.fb.seal_block(ok_blk);

            self.fb.switch_to_block(fail_blk);
            release_raw_bufs!();
            let mut fsig = Signature::new(self.conv);
            fsig.params.push(AbiParam::new(types::I32));
            let fid = self
                .om
                .declare_function("ace_foreign_fail", Linkage::Import, &fsig)
                .map_err(|e| format!("declare foreign failure transport: {e}"))?;
            let fref = self.om.declare_func_in_func(fid, self.fb.func);
            self.fb.ins().call(fref, &[final_st]);
            self.fb.ins().trap(TrapCode::user(1).expect("valid trap"));

            self.fb.switch_to_block(ok_blk);
            unpack_async_val(self, final_val)?;
            commit_all_shadows!();
            return Ok(());
        }
        let structured_err = res.structured_error;
        if let Some(sr) = structured_err {
            use ace_foreign_contract::resource::StructuredReturn;
            let dst_ty = self.slot_ty(dst);
            let ok_arm = match sr {
                StructuredReturn::ResultI32 => "Ok",
                StructuredReturn::Option => "Some",
            };
            let scalar_lane_to_i64 = |this: &mut Self, lane: &ResOut, raw_val: Value| -> Result<Value, String> {
                match lane {
                    ResOut::I32 => Ok(this.fb.ins().uextend(types::I64, raw_val)),
                    ResOut::CEnum(def) => {
                        this.validate_cenum_discriminant(def, raw_val)?;
                        Ok(this.fb.ins().uextend(types::I64, raw_val))
                    }
                    ResOut::Bool => {
                        let bad = this.fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, raw_val, 1);
                        let st = this.fb.ins().iconst(types::I32, -2147483647i64);
                        this.foreign_failure_on(bad, st)?;
                        let b = this.fb.ins().uextend(types::I32, raw_val);
                        Ok(this.fb.ins().uextend(types::I64, b))
                    }
                    ResOut::U32 => Ok(this.fb.ins().uextend(types::I64, raw_val)),
                    ResOut::I64 | ResOut::U64 => Ok(raw_val),
                    ResOut::F32 => {
                        let bits = this.fb.ins().bitcast(
                            types::I32,
                            cranelift_codegen::ir::MemFlags::new(),
                            raw_val,
                        );
                        Ok(this.fb.ins().uextend(types::I64, bits))
                    }
                    ResOut::F64 => Ok(this.fb.ins().bitcast(
                        types::I64,
                        cranelift_codegen::ir::MemFlags::new(),
                        raw_val,
                    )),
                    ResOut::Char => {
                        this.validate_char_scalar(raw_val)?;
                        Ok(this.fb.ins().uextend(types::I64, raw_val))
                    }
                    _ => Err("unsupported scalar lane inside structured foreign return".into()),
                }
            };
            let pack_handle_into_variant = |this: &mut Self,
                                            def: &ace_foreign_contract::resource::OpaqueHandleDef,
                                            raw_handle: Value,
                                            commit_shadows: bool|
             -> Result<(), String> {
                let drop_ptr = this.emit_handle_drop_ptr(def)?;
                let zero64 = this.fb.ins().iconst(types::I64, 0);
                let is_null = this.fb.ins().icmp(IntCC::Equal, raw_handle, zero64);
                if sr == StructuredReturn::Option {
                    let none_blk = this.fb.create_block();
                    let some_blk = this.fb.create_block();
                    let done_blk = this.fb.create_block();
                    this.fb.ins().brif(is_null, none_blk, &[], some_blk, &[]);
                    this.fb.seal_block(none_blk);
                    this.fb.seal_block(some_blk);

                    this.fb.switch_to_block(none_blk);
                    this.emit_structured_variant_pack(dst, "None", None)?;
                    this.fb.ins().jump(done_blk, &[]);

                    this.fb.switch_to_block(some_blk);
                    let tmp_cell = this.scratch_cell();
                    let tmp_addr = this.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                    let st = this.coll_i32_call(
                        "mn_coll_handle_new",
                        &[types::I64, types::I64, types::I64],
                        &[tmp_addr, raw_handle, drop_ptr],
                    )?;
                    let bad = this.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    this.foreign_failure_on(bad, st)?;
                    this.emit_structured_variant_pack(dst, "Some", Some(tmp_addr))?;
                    this.drop_cell(tmp_addr)?;
                    this.fb.ins().jump(done_blk, &[]);

                    this.fb.seal_block(done_blk);
                    this.fb.switch_to_block(done_blk);
                } else {
                    let null_st = this.fb.ins().iconst(types::I32, -2147483644i64);
                    this.foreign_failure_on(is_null, null_st)?;
                    let tmp_cell = this.scratch_cell();
                    let tmp_addr = this.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                    let st = this.coll_i32_call(
                        "mn_coll_handle_new",
                        &[types::I64, types::I64, types::I64],
                        &[tmp_addr, raw_handle, drop_ptr],
                    )?;
                    let bad = this.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    this.foreign_failure_on(bad, st)?;
                    this.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                    this.drop_cell(tmp_addr)?;
                }
                if commit_shadows {
                    for sh in &shadows {
                        this.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                    }
                    for sh in &repr_c_shadows {
                        this.emit_unpack_c_struct(&sh.def, sh.mir_ty, sh.c_addr, sh.ace_addr)?;
                    }
                }
                Ok(())
            };
            let ok_payload_ty_opt = match self.mir_type(dst_ty)? {
                MirType::Variant(vt) => vt.arms.iter().find(|a| a.name == ok_arm).and_then(|a| a.payload),
                _ => return Err("foreign.structured: dst slot is not a Variant".into()),
            };
            match &res.form {
                ResourceForm::Pure { ret } => {
                    match ret {
                        ResOut::TypedHandle(def) => {
                            let call = self.fb.ins().call(reference, &values);
                            release_acquired_bytes!();
                            let raw_ret = self.fb.inst_results(call)[0];
                            pack_handle_into_variant(self, def, raw_ret, false)?;
                            commit_all_shadows!();
                            return Ok(());
                        }
                        ResOut::OwnedStr => {
                            let buf_addr = alloc_zero_owned_buf!();
                            values.push(buf_addr);
                            let _ = self.fb.ins().call(reference, &values);
                            release_acquired_bytes!();
                            let out_len_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                4,
                                2,
                            ));
                            let out_len_addr = self.fb.ins().stack_addr(types::I64, out_len_ss, 0);
                            let adopt = self.rt_ref(
                                "ace_foreign_owned_str_adopt",
                                &[types::I64, types::I64],
                                &[types::I64],
                            )?;
                            let acall = self.fb.ins().call(adopt, &[buf_addr, out_len_addr]);
                            let p = self.fb.inst_results(acall)[0];
                            let l = self.fb.ins().stack_load(types::I32, out_len_ss, 0);
                            let zero = self.fb.ins().iconst(types::I32, 0);
                            let bad = self.fb.ins().icmp(IntCC::SignedLessThan, l, zero);
                            self.foreign_failure_on(bad, l)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            let lr = self.coll_i32_call(
                                "mn_coll_literal",
                                &[types::I64, types::I64, types::I32],
                                &[tmp_addr, p, l],
                            )?;
                            self.negative_guard(lr)?;
                            self.rt_free(p);
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                        }
                        ResOut::OwnedBytes => {
                            let buf_addr = alloc_zero_owned_buf!();
                            values.push(buf_addr);
                            let _ = self.fb.ins().call(reference, &values);
                            release_acquired_bytes!();
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            let st = self.coll_i32_call(
                                "ace_foreign_owned_bytes_adopt",
                                &[types::I64, types::I64],
                                &[buf_addr, tmp_addr],
                            )?;
                            let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                            self.foreign_failure_on(bad, st)?;
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                        }
                        ResOut::RecVal(def) => {
                            let ok_payload_ty = ok_payload_ty_opt
                                .ok_or_else(|| "foreign.structured: missing record payload".to_string())?;
                            let c_addr = if let Some((_, saddr)) = sret_slot_addr.as_ref() {
                                let _ = self.fb.ins().call(reference, &values);
                                release_acquired_bytes!();
                                *saddr
                            } else {
                                let call = self.fb.ins().call(reference, &values);
                                release_acquired_bytes!();
                                let parts = self.fb.inst_results(call).to_vec();
                                let cl = def.layout()?;
                                let min_align = if aggregate.is_some() { 8 } else { 4 };
                                let align_log2 = cl.align.max(min_align).trailing_zeros() as u8;
                                let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                    StackSlotKind::ExplicitSlot,
                                    cl.size.next_multiple_of(8).max(1),
                                    align_log2,
                                ));
                                if let Some(Pass::Registers(lanes)) =
                                    aggregate.as_ref().and_then(|p| p.result.as_ref())
                                {
                                    let mut off = 0i32;
                                    for (part, &lane) in parts.into_iter().zip(lanes) {
                                        self.fb.ins().stack_store(part, ss, off);
                                        off += crate::foreign_lower::lane_step(lane);
                                    }
                                } else {
                                    self.fb.ins().stack_store(parts[0], ss, 0);
                                }
                                self.fb.ins().stack_addr(types::I64, ss, 0)
                            };
                            let rsize = self.record_size_of(ok_payload_ty)?;
                            let rec_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                rsize.max(1) as u32,
                                3,
                            ));
                            let tmp_rec = self.fb.ins().stack_addr(types::I64, rec_ss, 0);
                            self.emit_unpack_c_struct(def, ok_payload_ty, c_addr, tmp_rec)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            self.fill_record_node(ok_payload_ty, tmp_rec, tmp_addr)?;
                            self.drop_list_paths(tmp_rec, ok_payload_ty)?;
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                        }
                        ResOut::Void | ResOut::Handle { .. } => {
                            return Err("unsupported Pure return inside structured return".into());
                        }
                        other => {
                            let call = self.fb.ins().call(reference, &values);
                            release_acquired_bytes!();
                            let raw_ret = self.fb.inst_results(call)[0];
                            let bits = scalar_lane_to_i64(self, other, raw_ret)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            self.store_cell(tmp_addr, bits);
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                        }
                    }
                    commit_all_shadows!();
                    return Ok(());
                }
                ResourceForm::Fallible { out, .. } => {
                    enum PendingOut {
                        None,
                        OwnedBuf { buf_addr: Value, is_str: bool },
                        Rec { def: ace_foreign_contract::resource::CStructDef, c_addr: Value },
                        Scalar { lane: ResOut, ss: cranelift_codegen::ir::StackSlot, pointee: types::Type },
                    }
                    let pending = match out {
                        None => PendingOut::None,
                        Some(lane @ (ResOut::OwnedStr | ResOut::OwnedBytes)) => {
                            let buf_addr = alloc_zero_owned_buf!();
                            values.push(buf_addr);
                            PendingOut::OwnedBuf {
                                buf_addr,
                                is_str: matches!(lane, ResOut::OwnedStr),
                            }
                        }
                        Some(ResOut::RecVal(def)) => {
                            let cl = def.layout()?;
                            let align_log2 = cl.align.max(4).trailing_zeros() as u8;
                            let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                cl.size.max(1),
                                align_log2,
                            ));
                            let c_addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                            let zero = self.fb.ins().iconst(types::I8, 0);
                            let flags = cranelift_codegen::ir::MemFlags::trusted();
                            for off in 0..cl.size {
                                self.fb.ins().store(flags, zero, c_addr, off as i32);
                            }
                            values.push(c_addr);
                            PendingOut::Rec {
                                def: def.clone(),
                                c_addr,
                            }
                        }
                        Some(lane) => {
                            let (pointee, width, align) = match lane {
                                ResOut::I32 | ResOut::CEnum(_) => (types::I32, 4u32, 2u8),
                                ResOut::U32 | ResOut::Char => (types::I32, 4u32, 2u8),
                                ResOut::F32 => (types::F32, 4u32, 2u8),
                                ResOut::Bool => (types::I8, 1, 0),
                                ResOut::I64 | ResOut::U64 | ResOut::F64 | ResOut::TypedHandle(_) => {
                                    (types::I64, 8, 3)
                                }
                                _ => {
                                    return Err("unsupported fallible out in structured return".into());
                                }
                            };
                            let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                width,
                                align,
                            ));
                            values.push(self.fb.ins().stack_addr(types::I64, ss, 0));
                            PendingOut::Scalar {
                                lane: lane.clone(),
                                ss,
                                pointee,
                            }
                        }
                    };
                    let call = self.fb.ins().call(reference, &values);
                    let status = self.fb.inst_results(call)[0];
                    release_acquired_bytes!();
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                    let fail_blk = self.fb.create_block();
                    let ok_blk = self.fb.create_block();
                    let done_blk = self.fb.create_block();
                    self.fb.ins().brif(bad, fail_blk, &[], ok_blk, &[]);
                    self.fb.seal_block(fail_blk);
                    self.fb.seal_block(ok_blk);

                    self.fb.switch_to_block(fail_blk);
                    release_raw_bufs!();
                    if let PendingOut::OwnedBuf { buf_addr, .. } = pending {
                        let dr = self.rt_ref("ace_foreign_owned_buf_drop", &[types::I64], &[])?;
                        self.fb.ins().call(dr, &[buf_addr]);
                    }
                    if sr == StructuredReturn::ResultI32 {
                        let err_cell = self.scratch_cell();
                        let err_addr = self.fb.ins().stack_addr(types::I64, err_cell, 0);
                        let sxt = self.fb.ins().sextend(types::I64, status);
                        self.store_cell(err_addr, sxt);
                        self.emit_structured_variant_pack(dst, "Err", Some(err_addr))?;
                    } else {
                        self.emit_structured_variant_pack(dst, "None", None)?;
                    }
                    self.fb.ins().jump(done_blk, &[]);

                    self.fb.switch_to_block(ok_blk);
                    match pending {
                        PendingOut::None => {
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            let z = self.fb.ins().iconst(types::I64, 0);
                            self.store_cell(tmp_addr, z);
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            commit_all_shadows!();
                        }
                        PendingOut::OwnedBuf { buf_addr, is_str: true } => {
                            let out_len_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                4,
                                2,
                            ));
                            let out_len_addr = self.fb.ins().stack_addr(types::I64, out_len_ss, 0);
                            let adopt = self.rt_ref(
                                "ace_foreign_owned_str_adopt",
                                &[types::I64, types::I64],
                                &[types::I64],
                            )?;
                            let acall = self.fb.ins().call(adopt, &[buf_addr, out_len_addr]);
                            let p = self.fb.inst_results(acall)[0];
                            let l = self.fb.ins().stack_load(types::I32, out_len_ss, 0);
                            let zero = self.fb.ins().iconst(types::I32, 0);
                            let bad_l = self.fb.ins().icmp(IntCC::SignedLessThan, l, zero);
                            self.foreign_failure_on(bad_l, l)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            let lr = self.coll_i32_call(
                                "mn_coll_literal",
                                &[types::I64, types::I64, types::I32],
                                &[tmp_addr, p, l],
                            )?;
                            self.negative_guard(lr)?;
                            self.rt_free(p);
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                            commit_all_shadows!();
                        }
                        PendingOut::OwnedBuf { buf_addr, is_str: false } => {
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            let st = self.coll_i32_call(
                                "ace_foreign_owned_bytes_adopt",
                                &[types::I64, types::I64],
                                &[buf_addr, tmp_addr],
                            )?;
                            let bad_b = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                            self.foreign_failure_on(bad_b, st)?;
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                            commit_all_shadows!();
                        }
                        PendingOut::Rec { def, c_addr } => {
                            let ok_payload_ty = ok_payload_ty_opt
                                .ok_or_else(|| "foreign.structured: missing record payload".to_string())?;
                            let rsize = self.record_size_of(ok_payload_ty)?;
                            let rec_ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                                StackSlotKind::ExplicitSlot,
                                rsize.max(1) as u32,
                                3,
                            ));
                            let tmp_rec = self.fb.ins().stack_addr(types::I64, rec_ss, 0);
                            self.emit_unpack_c_struct(&def, ok_payload_ty, c_addr, tmp_rec)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            self.fill_record_node(ok_payload_ty, tmp_rec, tmp_addr)?;
                            self.drop_list_paths(tmp_rec, ok_payload_ty)?;
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            self.drop_cell(tmp_addr)?;
                            commit_all_shadows!();
                        }
                        PendingOut::Scalar {
                            lane: ResOut::TypedHandle(def),
                            ss,
                            pointee,
                        } => {
                            let loaded = self.fb.ins().stack_load(pointee, ss, 0);
                            pack_handle_into_variant(self, &def, loaded, false)?;
                            commit_all_shadows!();
                        }
                        PendingOut::Scalar { lane, ss, pointee } => {
                            let loaded = self.fb.ins().stack_load(pointee, ss, 0);
                            let bits = scalar_lane_to_i64(self, &lane, loaded)?;
                            let tmp_cell = self.scratch_cell();
                            let tmp_addr = self.fb.ins().stack_addr(types::I64, tmp_cell, 0);
                            self.store_cell(tmp_addr, bits);
                            self.emit_structured_variant_pack(dst, ok_arm, Some(tmp_addr))?;
                            commit_all_shadows!();
                        }
                    }
                    self.fb.ins().jump(done_blk, &[]);
                    self.fb.seal_block(done_blk);
                    self.fb.switch_to_block(done_blk);
                    return Ok(());
                }
            }
        }
        match &res.form {
            ResourceForm::Pure { ret } => {
                if matches!(ret, ResOut::OwnedStr | ResOut::OwnedBytes) {
                    if !res.owned_bytes {
                        return Err("owned Str/Bytes return requires `owned_bytes`".into());
                    }
                    let buf_addr = alloc_zero_owned_buf!();
                    values.push(buf_addr);
                    let _ = self.fb.ins().call(reference, &values);
                    release_acquired_bytes!();
                    adopt_owned_result!(buf_addr, matches!(ret, ResOut::OwnedStr));
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                let call = self.fb.ins().call(reference, &values);
                release_acquired_bytes!();
                if matches!(ret, ResOut::Void) {
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                if let ResOut::RecVal(def) = ret {
                    if !res.repr_c {
                        return Err("foreign by-value struct return requires `repr_c`".into());
                    }
                    let dst_addr = self.agg_addr(dst)?;
                    let dst_ty = self.slot_ty(dst);
                    if let Some((sdef, saddr)) = sret_slot_addr.as_ref() {
                        self.emit_unpack_c_struct(sdef, dst_ty, *saddr, dst_addr)?;
                    } else {
                        let cl = def.layout()?;
                        let min_align = if aggregate.is_some() { 8 } else { 4 };
                        let align_log2 = cl.align.max(min_align).trailing_zeros() as u8;
                        let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                            StackSlotKind::ExplicitSlot,
                            cl.size.next_multiple_of(8),
                            align_log2,
                        ));
                        let parts = self.fb.inst_results(call).to_vec();
                        if let Some(Pass::Registers(lanes)) =
                            aggregate.as_ref().and_then(|p| p.result.as_ref())
                        {
                            let mut off = 0i32;
                            for (part, &lane) in parts.into_iter().zip(lanes) {
                                self.fb.ins().stack_store(part, ss, off);
                                off += crate::foreign_lower::lane_step(lane);
                            }
                        } else {
                            self.fb.ins().stack_store(parts[0], ss, 0);
                        }
                        let c_addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                        self.emit_unpack_c_struct(def, dst_ty, c_addr, dst_addr)?;
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                let raw_ret = self.fb.inst_results(call)[0];
                if let ResOut::CEnum(def) = ret {
                    if !res.repr_c {
                        return Err("foreign enum return requires `repr_c`".into());
                    }
                    self.validate_cenum_discriminant(def, raw_ret)?;
                    if def.unsigned {
                        self.def_wide(dst, raw_ret)?;
                    } else {
                        self.def_scalar(dst, raw_ret)?;
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                if let ResOut::TypedHandle(def) = ret {
                    if !res.typed_handles {
                        return Err("typed handle return requires `typed_handles`".into());
                    }
                    let zero64 = self.fb.ins().iconst(types::I64, 0);
                    let is_null = self.fb.ins().icmp(IntCC::Equal, raw_ret, zero64);
                    let null_st = self.fb.ins().iconst(types::I32, -2147483644i64);
                    self.foreign_failure_on(is_null, null_st)?;
                    let drop_ptr = self.emit_handle_drop_ptr(def)?;
                    let dst_addr = self.agg_addr(dst)?;
                    let st = self.coll_i32_call(
                        "mn_coll_handle_new",
                        &[types::I64, types::I64, types::I64],
                        &[dst_addr, raw_ret, drop_ptr],
                    )?;
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    self.foreign_failure_on(bad, st)?;
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                if res.wide_scalars || res.owned_bytes || res.repr_c || res.typed_slices {
                    match ret {
                        ResOut::I32 => {
                            if !acquired_out.is_empty() {
                                for buf_id in &acquired_out {
                                    let mut cmt_sig = Signature::new(self.conv);
                                    cmt_sig.params.push(AbiParam::new(types::I32));
                                    cmt_sig.params.push(AbiParam::new(types::I32));
                                    cmt_sig.returns.push(AbiParam::new(types::I32));
                                    let cmt_id = self
                                        .om
                                        .declare_function(
                                            "ace_foreign_out_commit",
                                            Linkage::Import,
                                            &cmt_sig,
                                        )
                                        .map_err(|e| format!("declare ace_foreign_out_commit: {e}"))?;
                                    let cmt_ref = self.om.declare_func_in_func(cmt_id, self.fb.func);
                                    let cmt_call = self.fb.ins().call(cmt_ref, &[*buf_id, raw_ret]);
                                    let cmt_st = self.fb.inst_results(cmt_call)[0];
                                    let cmt_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, cmt_st, 0);
                                    self.foreign_failure_on(cmt_bad, cmt_st)?;
                                }
                            }
                            self.def_scalar(dst, raw_ret)?;
                        }
                        ResOut::Bool => {
                            let bad = self
                                .fb
                                .ins()
                                .icmp_imm(IntCC::UnsignedGreaterThan, raw_ret, 1);
                            let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                            self.foreign_failure_on(bad, status)?;
                            let b = self.fb.ins().uextend(types::I32, raw_ret);
                            self.def_scalar(dst, b)?;
                        }
                        ResOut::U32 | ResOut::I64 | ResOut::U64 => {
                            self.def_wide(dst, raw_ret)?;
                        }
                        ResOut::F32 => {
                            let bits = self.fb.ins().bitcast(
                                types::I32,
                                cranelift_codegen::ir::MemFlags::new(),
                                raw_ret,
                            );
                            self.def_wide(dst, bits)?;
                        }
                        ResOut::F64 => {
                            let bits = self.fb.ins().bitcast(
                                types::I64,
                                cranelift_codegen::ir::MemFlags::new(),
                                raw_ret,
                            );
                            self.def_wide(dst, bits)?;
                        }
                        ResOut::Char => {
                            self.validate_char_scalar(raw_ret)?;
                            self.def_scalar(dst, raw_ret)?;
                        }
                        ResOut::Handle { .. } => {
                            let narrowed = checked_narrow!(raw_ret, false);
                            self.def_scalar(dst, narrowed)?;
                        }
                        ResOut::Void
                        | ResOut::OwnedStr
                        | ResOut::OwnedBytes
                        | ResOut::RecVal(_)
                        | ResOut::CEnum(_)
                        | ResOut::TypedHandle(_) => unreachable!(),
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                let result = match ret {
                    ResOut::I32 => raw_ret,
                    ResOut::Bool => {
                        let bad = self
                            .fb
                            .ins()
                            .icmp_imm(IntCC::UnsignedGreaterThan, raw_ret, 1);
                        let status = self.fb.ins().iconst(types::I32, -2147483647i64);
                        self.foreign_failure_on(bad, status)?;
                        self.fb.ins().uextend(types::I32, raw_ret)
                    }
                    ResOut::I64 | ResOut::Handle { .. } => checked_narrow!(raw_ret, false),
                    ResOut::U64 => checked_narrow!(raw_ret, true),
                    ResOut::U32
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Char
                    | ResOut::Void
                    | ResOut::OwnedStr
                    | ResOut::OwnedBytes
                    | ResOut::RecVal(_)
                    | ResOut::CEnum(_)
                    | ResOut::TypedHandle(_) => {
                        return Err("wide/owned return requires `wide_scalars`/`owned_bytes`".into());
                    }
                };
                for buf_id in &acquired_out {
                    let mut cmt_sig = Signature::new(self.conv);
                    cmt_sig.params.push(AbiParam::new(types::I32));
                    cmt_sig.params.push(AbiParam::new(types::I32));
                    cmt_sig.returns.push(AbiParam::new(types::I32));
                    let cmt_id = self
                        .om
                        .declare_function("ace_foreign_out_commit", Linkage::Import, &cmt_sig)
                        .map_err(|e| format!("declare ace_foreign_out_commit: {e}"))?;
                    let cmt_ref = self.om.declare_func_in_func(cmt_id, self.fb.func);
                    let cmt_call = self.fb.ins().call(cmt_ref, &[*buf_id, result]);
                    let cmt_st = self.fb.inst_results(cmt_call)[0];
                    let cmt_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, cmt_st, 0);
                    self.foreign_failure_on(cmt_bad, cmt_st)?;
                }
                self.def_scalar(dst, result)?;
                commit_repr_c_shadows!();
            }
            ResourceForm::Fallible { out, .. } => {
                let Some(lane) = out else {
                    return Err("resource fallible entry without a value out".into());
                };
                if let ResOut::RecVal(def) = lane {
                    if !res.repr_c {
                        return Err("foreign fallible struct out requires `repr_c`".into());
                    }
                    let cl = def.layout()?;
                    let align_log2 = cl.align.max(4).trailing_zeros() as u8;
                    let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        cl.size.max(1),
                        align_log2,
                    ));
                    let c_addr = self.fb.ins().stack_addr(types::I64, ss, 0);
                    let zero = self.fb.ins().iconst(types::I8, 0);
                    let flags = cranelift_codegen::ir::MemFlags::trusted();
                    for off in 0..cl.size {
                        self.fb.ins().store(flags, zero, c_addr, off as i32);
                    }
                    values.push(c_addr);
                    let call = self.fb.ins().call(reference, &values);
                    let status = self.fb.inst_results(call)[0];
                    release_acquired_bytes!();
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                    self.foreign_failure_on(bad, status)?;
                    let dst_addr = self.agg_addr(dst)?;
                    let dst_ty = self.slot_ty(dst);
                    self.emit_unpack_c_struct(def, dst_ty, c_addr, dst_addr)?;
                    for sh in shadows {
                        self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                if matches!(lane, ResOut::OwnedStr | ResOut::OwnedBytes) {
                    if !res.owned_bytes {
                        return Err("owned Str/Bytes fallible out requires `owned_bytes`".into());
                    }
                    let buf_addr = alloc_zero_owned_buf!();
                    values.push(buf_addr);
                    let call = self.fb.ins().call(reference, &values);
                    let status = self.fb.inst_results(call)[0];
                    release_acquired_bytes!();
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                    let fail_blk = self.fb.create_block();
                    let ok_blk = self.fb.create_block();
                    self.fb.ins().brif(bad, fail_blk, &[], ok_blk, &[]);
                    self.fb.seal_block(fail_blk);
                    self.fb.seal_block(ok_blk);
                    self.fb.switch_to_block(fail_blk);
                    let dr = self.rt_ref("ace_foreign_owned_buf_drop", &[types::I64], &[])?;
                    self.fb.ins().call(dr, &[buf_addr]);
                    let mut fsig = Signature::new(self.conv);
                    fsig.params.push(AbiParam::new(types::I32));
                    let fid = self
                        .om
                        .declare_function("ace_foreign_fail", Linkage::Import, &fsig)
                        .map_err(|e| format!("declare foreign failure transport: {e}"))?;
                    let fref = self.om.declare_func_in_func(fid, self.fb.func);
                    self.fb.ins().call(fref, &[status]);
                    self.fb.ins().trap(TrapCode::user(1).expect("valid trap"));
                    self.fb.switch_to_block(ok_blk);
                    adopt_owned_result!(buf_addr, matches!(lane, ResOut::OwnedStr));
                    for sh in shadows {
                        self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                let (pointee, width, align) = match lane {
                    ResOut::I32 => (types::I32, 4u32, 2u8),
                    ResOut::U32 | ResOut::Char if res.wide_scalars => (types::I32, 4u32, 2u8),
                    ResOut::CEnum(_) if res.repr_c => (types::I32, 4u32, 2u8),
                    ResOut::F32 if res.wide_scalars => (types::F32, 4u32, 2u8),
                    ResOut::Bool => (types::I8, 1, 0),
                    ResOut::I64 | ResOut::U64 | ResOut::Handle { .. } | ResOut::TypedHandle(_) => {
                        (types::I64, 8, 3)
                    }
                    ResOut::F64 if res.wide_scalars => (types::F64, 8, 3),
                    ResOut::U32
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Char
                    | ResOut::Void
                    | ResOut::OwnedStr
                    | ResOut::OwnedBytes
                    | ResOut::RecVal(_)
                    | ResOut::CEnum(_) => {
                        return Err("wide/owned fallible out requires `wide_scalars`/`owned_bytes`".into());
                    }
                };
                let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    width,
                    align,
                ));
                    values.push(self.fb.ins().stack_addr(types::I64, ss, 0));
                    let call = self.fb.ins().call(reference, &values);
                    let status = self.fb.inst_results(call)[0];
                    release_acquired_bytes!();
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                    let fail_blk = self.fb.create_block();
                    let ok_blk = self.fb.create_block();
                    self.fb.ins().brif(bad, fail_blk, &[], ok_blk, &[]);
                    self.fb.seal_block(fail_blk);
                    self.fb.seal_block(ok_blk);
                    self.fb.switch_to_block(fail_blk);
                    release_raw_bufs!();
                    let mut fsig = Signature::new(self.conv);
                    fsig.params.push(AbiParam::new(types::I32));
                    let fid = self
                        .om
                        .declare_function("ace_foreign_fail", Linkage::Import, &fsig)
                        .map_err(|e| format!("declare foreign failure transport: {e}"))?;
                    let fref = self.om.declare_func_in_func(fid, self.fb.func);
                    self.fb.ins().call(fref, &[status]);
                    self.fb.ins().trap(TrapCode::user(1).expect("valid trap"));
                    self.fb.switch_to_block(ok_blk);
                    let loaded = self.fb.ins().stack_load(pointee, ss, 0);
                if let ResOut::TypedHandle(def) = lane {
                    if !res.typed_handles {
                        return Err("typed handle fallible out requires `typed_handles`".into());
                    }
                    let zero64 = self.fb.ins().iconst(types::I64, 0);
                    let is_null = self.fb.ins().icmp(IntCC::Equal, loaded, zero64);
                    let null_st = self.fb.ins().iconst(types::I32, -2147483644i64);
                    self.foreign_failure_on(is_null, null_st)?;
                    let drop_ptr = self.emit_handle_drop_ptr(def)?;
                    let dst_addr = self.agg_addr(dst)?;
                    let st = self.coll_i32_call(
                        "mn_coll_handle_new",
                        &[types::I64, types::I64, types::I64],
                        &[dst_addr, loaded, drop_ptr],
                    )?;
                    let bad = self.fb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                    self.foreign_failure_on(bad, st)?;
                    for sh in shadows {
                        self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                if res.wide_scalars || res.owned_bytes || res.repr_c || res.typed_slices {
                    match lane {
                        ResOut::I32 => self.def_scalar(dst, loaded)?,
                        ResOut::CEnum(def) => {
                            self.validate_cenum_discriminant(def, loaded)?;
                            if def.unsigned {
                                self.def_wide(dst, loaded)?;
                            } else {
                                self.def_scalar(dst, loaded)?;
                            }
                        }
                        ResOut::Bool => {
                            let bad = self
                                .fb
                                .ins()
                                .icmp_imm(IntCC::UnsignedGreaterThan, loaded, 1);
                            let st = self.fb.ins().iconst(types::I32, -2147483647i64);
                            self.foreign_failure_on(bad, st)?;
                            let b = self.fb.ins().uextend(types::I32, loaded);
                            self.def_scalar(dst, b)?;
                        }
                        ResOut::U32 | ResOut::I64 | ResOut::U64 => self.def_wide(dst, loaded)?,
                        ResOut::F32 => {
                            let bits = self.fb.ins().bitcast(
                                types::I32,
                                cranelift_codegen::ir::MemFlags::new(),
                                loaded,
                            );
                            self.def_wide(dst, bits)?;
                        }
                        ResOut::F64 => {
                            let bits = self.fb.ins().bitcast(
                                types::I64,
                                cranelift_codegen::ir::MemFlags::new(),
                                loaded,
                            );
                            self.def_wide(dst, bits)?;
                        }
                        ResOut::Char => {
                            self.validate_char_scalar(loaded)?;
                            self.def_scalar(dst, loaded)?;
                        }
                        ResOut::Handle { .. } => {
                            let narrowed = checked_narrow!(loaded, false);
                            self.def_scalar(dst, narrowed)?;
                        }
                        ResOut::Void
                        | ResOut::OwnedStr
                        | ResOut::OwnedBytes
                        | ResOut::RecVal(_)
                        | ResOut::TypedHandle(_) => unreachable!(),
                    }
                    for sh in shadows {
                        self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                    }
                    commit_repr_c_shadows!();
                    return Ok(());
                }
                let result = match lane {
                    ResOut::I32 => loaded,
                    ResOut::Bool => {
                        let bad = self
                            .fb
                            .ins()
                            .icmp_imm(IntCC::UnsignedGreaterThan, loaded, 1);
                        let st = self.fb.ins().iconst(types::I32, -2147483647i64);
                        self.foreign_failure_on(bad, st)?;
                        self.fb.ins().uextend(types::I32, loaded)
                    }
                    ResOut::I64 | ResOut::Handle { .. } => checked_narrow!(loaded, false),
                    ResOut::U64 => checked_narrow!(loaded, true),
                    ResOut::U32
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Char
                    | ResOut::Void
                    | ResOut::OwnedStr
                    | ResOut::OwnedBytes
                    | ResOut::RecVal(_)
                    | ResOut::CEnum(_)
                    | ResOut::TypedHandle(_) => {
                        unreachable!()
                    }
                };
                for buf_id in &acquired_out {
                    let mut cmt_sig = Signature::new(self.conv);
                    cmt_sig.params.push(AbiParam::new(types::I32));
                    cmt_sig.params.push(AbiParam::new(types::I32));
                    cmt_sig.returns.push(AbiParam::new(types::I32));
                    let cmt_id = self
                        .om
                        .declare_function("ace_foreign_out_commit", Linkage::Import, &cmt_sig)
                        .map_err(|e| format!("declare ace_foreign_out_commit: {e}"))?;
                    let cmt_ref = self.om.declare_func_in_func(cmt_id, self.fb.func);
                    let cmt_call = self.fb.ins().call(cmt_ref, &[*buf_id, result]);
                    let cmt_st = self.fb.inst_results(cmt_call)[0];
                    let cmt_bad = self.fb.ins().icmp_imm(IntCC::NotEqual, cmt_st, 0);
                    self.foreign_failure_on(cmt_bad, cmt_st)?;
                }
                self.def_scalar(dst, result)?;
                for sh in shadows {
                    self.copy_bytes_aligned(sh.orig, sh.shadow, sh.size, true);
                }
                commit_repr_c_shadows!();
            }
        }
        Ok(())
    }

    /// PLAN-939 S06: define ONE static callback trampoline for a named
    /// target and return its ADDRESS as an I64 call argument. The provider
    /// ABI is `long long (*)(long long, long long)`; the trampoline CHECKS
    /// the i64 domain (a violation is the `callback.domain` failure
    /// transport −2147483645, never a truncation), narrows both lanes to
    /// i32, calls the target's own unit symbol and widens the i32 result.
    /// The target fn's body trap stays the process trap it always was —
    /// never a success sentinel.
    // ---- PLAN-1067: the native scheduler lane --------------------------

    /// Declare (once) and resolve one `mn_sched_*` runtime helper.
    fn sched_helper(&mut self, sym: &'static str) -> Result<FuncRef, String> {
        if let Some(r) = self.sched_refs.get(sym) {
            return Ok(*r);
        }
        let (params, returns_status): (&[types::Type], bool) = match sym {
            "mn_sched_spawn" => (&[types::I32, types::I64, types::I32, types::I64], true),
            "mn_sched_go" => (&[types::I64, types::I32, types::I64], true),
            "mn_sched_send" => (&[types::I32, types::I64], true),
            "mn_sched_ask" => (&[types::I32, types::I64], true),
            "mn_sched_reply" => (&[types::I64], true),
            "mn_sched_await" => (&[types::I32, types::I64], true),
            "mn_sched_recv" => (&[types::I64], true),
            "mn_sched_port" => (&[], true),
            "mn_sched_platform_acquire" | "mn_sched_platform_release" => (&[], false),
            "mn_sched_fail_span" => (&[types::I32, types::I32, types::I32, types::I32], false),
            "mn_sched_stopping" => (&[], true),
            "mn_sched_stop" => (&[types::I32], true),
            "mn_sched_sleep" => (&[types::I32], true),
            "mn_sched_fail" => (&[types::I32], false),
            "mn_sched_lang_fail" => (&[types::I32], false),
            "mn_sched_lang_fail_span" => (&[types::I32, types::I32, types::I32, types::I32], false),
            other => return Err(format!("unknown scheduler helper `{other}`")),
        };
        let mut sig = Signature::new(self.conv);
        for p in params {
            sig.params.push(AbiParam::new(*p));
        }
        if returns_status {
            sig.returns.push(AbiParam::new(types::I32));
        }
        let id = self
            .om
            .declare_function(sym, Linkage::Import, &sig)
            .map_err(|e| format!("declare {sym}: {e}"))?;
        let r = self.om.declare_func_in_func(id, self.fb.func);
        self.sched_refs.insert(sym, r);
        Ok(r)
    }

    fn sched_call(&mut self, sym: &'static str, args: &[Value]) -> Result<Value, String> {
        let f = self.sched_helper(sym)?;
        let call = self.fb.ins().call(f, args);
        let results = self.fb.inst_results(call);
        results
            .first()
            .copied()
            .ok_or_else(|| format!("scheduler helper {sym} returned no status"))
    }

    /// Turn a negative runtime status into the named language error (the
    /// runtime's `mn_sched_fail` writes the frozen message and exits with
    /// the native trap code — never a silent success sentinel).
    fn sched_guard(&mut self, status: Value, positive: bool) -> Result<(), String> {
        let fail = self.fb.create_block();
        let cont = self.fb.create_block();
        let zero = self.fb.ins().iconst(types::I32, 0);
        let bad = if positive {
            self.fb
                .ins()
                .icmp(IntCC::SignedLessThanOrEqual, status, zero)
        } else {
            self.fb.ins().icmp(IntCC::SignedLessThan, status, zero)
        };
        self.fb.ins().brif(bad, fail, &[], cont, &[]);
        self.fb.seal_block(fail);
        self.fb.seal_block(cont);
        self.fb.switch_to_block(fail);
        self.sched_failure(status)?;
        self.fb.switch_to_block(cont);
        Ok(())
    }

    fn sched_failure(&mut self, status: Value) -> Result<(), String> {
        // PLAN-1170 (T-03 review): the ordinary-language scheduler route
        // reports through the language-error transport (same stderr, exit
        // 73); the PLAN-1067 lane keeps its frozen `mn_sched_fail` / 70.
        let language = self.language_sched();
        if let Some(span) = self.sched_span {
            let function = self.fb.ins().iconst(types::I32, i64::from(span.func));
            let start = self.fb.ins().iconst(types::I32, i64::from(span.start));
            let end = self.fb.ins().iconst(types::I32, i64::from(span.end));
            let fail = self.sched_helper(if language {
                "mn_sched_lang_fail_span"
            } else {
                "mn_sched_fail_span"
            })?;
            self.fb.ins().call(fail, &[status, function, start, end]);
        } else {
            let fail = self.sched_helper(if language {
                "mn_sched_lang_fail"
            } else {
                "mn_sched_fail"
            })?;
            self.fb.ins().call(fail, &[status]);
        }
        self.fb
            .ins()
            .trap(TrapCode::user(2).expect("valid user trap code"));
        Ok(())
    }

    /// The scheduler value kind a slot crosses the handoff as. The runtime
    /// materializes text with its own allocator before taking ownership.
    fn sched_arg_kind_of(&self, slot: u32) -> Result<SchedArgKind, String> {
        match self.unit.types.get(self.slot_ty(slot) as usize) {
            Some(MirType::I32) | Some(MirType::Char) => Ok(SchedArgKind::I32),
            Some(MirType::Bool) => Ok(SchedArgKind::Bool),
            Some(MirType::Str) | Some(MirType::StrView) => Ok(SchedArgKind::Str),
            Some(MirType::I64) | Some(MirType::U64) if self.language_sched() => {
                Ok(SchedArgKind::I64)
            }
            other => Err(format!(
                "native.sched-value: slot type {other:?} cannot cross the scheduler handoff"
            )),
        }
    }

    /// PLAN-1170 (T-02): the ordinary-language scheduler route (the Language
    /// emission mode carrying a lane table) admits the wide-integer value
    /// tag; the PLAN-1067 scheduler lane keeps its frozen three-tag surface.
    fn language_sched(&self) -> bool {
        self.mode == LowerMode::Language && self.sched_ctx.is_some()
    }

    /// A three-word `SchedVal` array on the stack: tag, payload, spare.
    fn sched_val_slot(&mut self, count: usize) -> (StackSlot, Value) {
        let size = (count * 24) as u32;
        let ss = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            size.max(24),
            3,
        ));
        let addr = self.fb.ins().stack_addr(types::I64, ss, 0);
        (ss, addr)
    }

    fn sched_store_val(
        &mut self,
        base: Value,
        offset: i32,
        slot: u32,
        kind: SchedArgKind,
    ) -> Result<(), String> {
        let (tag, payload, spare) = match kind {
            SchedArgKind::I32 => {
                let value = self.fb.use_var(self.v_scalar(slot)?);
                let wide = self.fb.ins().sextend(types::I64, value);
                (0i64, wide, self.fb.ins().iconst(types::I64, 0))
            }
            SchedArgKind::Bool => {
                let value = self.fb.use_var(self.v_scalar(slot)?);
                let wide = self.fb.ins().sextend(types::I64, value);
                (1i64, wide, self.fb.ins().iconst(types::I64, 0))
            }
            SchedArgKind::Str => {
                // Borrow the (ptr, len) pair: the runtime MATERIALIZES a copy
                // in the owned-text allocator, so the sender keeps ownership.
                let ptr = self.use_ptr(slot)?;
                let len = self.use_len(slot)?;
                let wide_len = self.fb.ins().sextend(types::I64, len);
                (2i64, ptr, wide_len)
            }
            SchedArgKind::I64 => {
                let wide = self.fb.use_var(self.v_wide(slot)?);
                (3i64, wide, self.fb.ins().iconst(types::I64, 0))
            }
        };
        let tagv = self.fb.ins().iconst(types::I64, tag);
        self.fb.ins().store(MemFlags::trusted(), tagv, base, offset);
        self.fb
            .ins()
            .store(MemFlags::trusted(), payload, base, offset + 8);
        self.fb
            .ins()
            .store(MemFlags::trusted(), spare, base, offset + 16);
        Ok(())
    }

    fn sched_load_val(
        &mut self,
        base: Value,
        dst: u32,
        closed: Option<Value>,
    ) -> Result<(), String> {
        let expected_tag = match self.unit.types.get(self.slot_ty(dst) as usize) {
            Some(MirType::I32 | MirType::Char) => 0,
            Some(MirType::Bool) => 1,
            Some(MirType::Str) => 2,
            Some(MirType::I64 | MirType::U64) if self.language_sched() => 3,
            other => {
                return Err(format!(
                    "native.sched-value: slot type {other:?} cannot cross the scheduler handoff"
                ));
            }
        };
        let actual_tag = self.fb.ins().load(types::I64, MemFlags::trusted(), base, 0);
        let tag_matches = self
            .fb
            .ins()
            .icmp_imm(IntCC::Equal, actual_tag, expected_tag);
        // RECV returns a zero placeholder on stop. The driver observes the
        // terminal state separately; the placeholder inhabits its slot type.
        let matches = if let Some(closed) = closed {
            let stopped = self.fb.ins().icmp_imm(IntCC::Equal, closed, 1);
            self.fb.ins().bor(tag_matches, stopped)
        } else {
            tag_matches
        };
        let valid = self.fb.create_block();
        let mismatch = self.fb.create_block();
        self.fb.ins().brif(matches, valid, &[], mismatch, &[]);
        self.fb.seal_block(mismatch);
        self.fb.switch_to_block(mismatch);

        // The receive already removed this value from its queue or port.
        // Retire a discarded text buffer before reporting the type error.
        let owned = self.fb.ins().icmp_imm(IntCC::Equal, actual_tag, 2);
        let word = self.fb.ins().load(types::I64, MemFlags::trusted(), base, 8);
        let null = self.fb.ins().iconst(types::I64, 0);
        let discarded = self.fb.ins().select(owned, word, null);
        self.rt_free(discarded);
        let status = self.fb.ins().iconst(types::I32, -8); // mn.sched.runtime/1 E_VALUE
        self.sched_failure(status)?;

        self.fb.seal_block(valid);
        self.fb.switch_to_block(valid);
        match self.unit.types.get(self.slot_ty(dst) as usize) {
            Some(MirType::I32) | Some(MirType::Char) | Some(MirType::Bool) => {
                let wide = self.fb.ins().load(types::I64, MemFlags::trusted(), base, 8);
                let value = self.fb.ins().ireduce(types::I32, wide);
                self.def_scalar(dst, value)
            }
            Some(MirType::Str) => {
                // The received owned buffer becomes the slot's value (the
                // enclosing sweep frees it at the driver's exit); a slot that
                // already held a value frees it first, exactly like MOVE.
                let ptr = self.fb.ins().load(types::I64, MemFlags::trusted(), base, 8);
                let wide_len = self
                    .fb
                    .ins()
                    .load(types::I64, MemFlags::trusted(), base, 16);
                let len = self.fb.ins().ireduce(types::I32, wide_len);
                self.replace_owned_text(dst, ptr, len)
            }
            Some(MirType::I64 | MirType::U64) => {
                let wide = self.fb.ins().load(types::I64, MemFlags::trusted(), base, 8);
                self.def_wide(dst, wide)
            }
            other => Err(format!(
                "native.sched-value: slot type {other:?} cannot cross the scheduler handoff"
            )),
        }
    }

    fn sched_callee(&self, index: u32) -> Result<SchedCallee, String> {
        let ctx = self.sched_ctx.ok_or_else(|| {
            "native.sched-context: scheduler emission without a callee table".to_string()
        })?;
        ctx.callees.get(index as usize).cloned().ok_or_else(|| {
            format!("native.sched-callee: callee index {index} is outside the lane table")
        })
    }

    /// Emit (once per callee) the unit-local spawn thunk: a uniform
    /// `extern "system" fn(*const SchedVal) -> i32` that unpacks the driver
    /// initializer words and calls the driver's own unit symbol, then
    /// returns 0. The thunk is unit-local (unique owner/unit/callee symbol),
    /// so it never joins the unit's declared import set.
    fn sched_thunk(&mut self, callee: u32, info: &SchedCallee) -> Result<FuncRef, String> {
        // PLAN-1067 review2 N-1067-2: the cache holds the thunk FuncRef, not a
        // `func_addr` Value. A callee reached from two call sites in DIFFERENT
        // blocks must materialize its address in each block, otherwise the
        // cached value loses SSA dominance (the verifier rejected exactly that
        // when a stop hook inlined twice emitted two `go` sites).
        if let Some(reference) = self.sched_callee_refs.get(&callee) {
            return Ok(*reference);
        }
        // PLAN-1067 review3 T-1067-1: declare the callee with its OWN full
        // signature (the lane table carries it). The thunk still discards the
        // result, but the declaration must match the one the same unit (or any
        // other unit) already emitted for this symbol, otherwise Cranelift
        // rejects the module with an internal signature-conflict error.
        let driver_sig = info.sig.clone();
        let driver_id = self
            .om
            .declare_function(&info.symbol, Linkage::Import, &driver_sig)
            .map_err(|e| format!("declare scheduler callee {}: {e}", info.symbol))?;
        let thunk_sym = format!(
            "ac1067tk.{}.{}.{}",
            crate::symbols::owner_axis(&self.unit.owner),
            self.unit.funcs[0].name,
            callee
        );
        let mut thunk_sig = Signature::new(self.conv);
        thunk_sig.params.push(AbiParam::new(types::I64));
        thunk_sig.returns.push(AbiParam::new(types::I32));
        // The thunk is reached only by address inside this unit. Preserve
        // the single exported function invariant of ARM unit admission.
        let linkage = if matches!(
            self.om.isa().triple().architecture,
            target_lexicon::Architecture::Aarch64(_)
        ) {
            Linkage::Local
        } else {
            Linkage::Export
        };
        let thunk_id = self
            .om
            .declare_function(&thunk_sym, linkage, &thunk_sig)
            .map_err(|e| format!("declare scheduler thunk `{thunk_sym}`: {e}"))?;
        let mut ctx = self.om.make_context();
        ctx.func.signature = thunk_sig;
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut tfb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = tfb.create_block();
            tfb.append_block_params_for_function_params(entry);
            tfb.switch_to_block(entry);
            tfb.seal_block(entry);
            let base = tfb.block_params(entry)[0];
            let mut argv = Vec::with_capacity(info.params.len());
            for (i, kind) in info.params.iter().enumerate() {
                let offset = (i * 24) as i32;
                let wide = tfb
                    .ins()
                    .load(types::I64, MemFlags::trusted(), base, offset + 8);
                match kind {
                    SchedArgKind::I32 | SchedArgKind::Bool => {
                        argv.push(tfb.ins().ireduce(types::I32, wide));
                    }
                    SchedArgKind::I64 => argv.push(wide),
                    SchedArgKind::Str => {
                        let wide_len =
                            tfb.ins()
                                .load(types::I64, MemFlags::trusted(), base, offset + 16);
                        let len = tfb.ins().ireduce(types::I32, wide_len);
                        argv.push(wide);
                        argv.push(len);
                    }
                }
            }
            let driver_ref = self.om.declare_func_in_func(driver_id, tfb.func);
            let call = tfb.ins().call(driver_ref, &argv);
            // A discarded owned-text result must be released, not leaked: the
            // reported value is dropped by `go` semantics, so its buffer dies
            // here (the drain audit counts every owned block).
            if info.result_text {
                let results = tfb.inst_results(call).to_vec();
                if let Some(ptr) = results.first().copied() {
                    let free_id = self
                        .om
                        .declare_function("ac_rt_own_free", Linkage::Import, &{
                            let mut s = Signature::new(self.conv);
                            s.params.push(AbiParam::new(types::I64));
                            s
                        })
                        .map_err(|e| format!("declare discard free: {e}"))?;
                    let free_ref = self.om.declare_func_in_func(free_id, tfb.func);
                    tfb.ins().call(free_ref, &[ptr]);
                }
            }
            if self.lang_err {
                // PLAN-1170 T-03: a driver that failed leaves the thread's
                // language-error record set — the runtime reports it (`sched:
                // <message>`, exit 73) before the thunk answers.
                let report_sig = Signature::new(self.conv);
                let report_id = self
                    .om
                    .declare_function(
                        crate::console::LANG_ERROR_SCHED_REPORT_SYMBOL,
                        Linkage::Import,
                        &report_sig,
                    )
                    .map_err(|e| format!("declare language-error report: {e}"))?;
                let report_ref = self.om.declare_func_in_func(report_id, tfb.func);
                tfb.ins().call(report_ref, &[]);
            }
            let zero = tfb.ins().iconst(types::I32, 0);
            tfb.ins().return_(&[zero]);
            tfb.finalize();
        }
        self.om
            .define_function(thunk_id, &mut ctx)
            .map_err(|e| format!("define scheduler thunk `{thunk_sym}`: {e}"))?;
        self.om.clear_context(&mut ctx);
        let thunk_ref = self.om.declare_func_in_func(thunk_id, self.fb.func);
        self.sched_callee_refs.insert(callee, thunk_ref);
        Ok(thunk_ref)
    }

    /// Marshal one spawn initializer list into a stack `SchedVal` array
    /// (arity must match the callee's own parameter list).
    fn sched_args(&mut self, args: &[u32], info: &SchedCallee) -> Result<(Value, Value), String> {
        if args.len() != info.params.len() {
            return Err(format!(
                "native.sched-arity: {} spawn initializers for a {}-parameter callee",
                args.len(),
                info.params.len()
            ));
        }
        if args.is_empty() {
            let null = self.fb.ins().iconst(types::I64, 0);
            let zero = self.fb.ins().iconst(types::I32, 0);
            return Ok((null, zero));
        }
        for (slot, kind) in args.iter().zip(info.params.iter()) {
            // Validate the source slot kind against the callee parameter.
            if self.sched_arg_kind_of(*slot)? != *kind {
                return Err(
                    "native.sched-arity: spawn initializer type does not match the callee parameter"
                        .into(),
                );
            }
        }
        let (_, base) = self.sched_val_slot(args.len());
        for (i, (slot, kind)) in args.iter().zip(info.params.iter()).enumerate() {
            self.sched_store_val(base, (i * 24) as i32, *slot, *kind)?;
        }
        let count = self.fb.ins().iconst(types::I32, args.len() as i64);
        Ok((base, count))
    }

    /// Emit one SCHED_* operation against the `mn.sched.runtime/1` ABI.
    fn emit_sched_instr(&mut self, instr: &MirInstr) -> Result<(), String> {
        use MirInstr as I;
        match instr {
            I::SchedSpawn {
                callee,
                capacity,
                args,
                dst,
                singleton,
            } => {
                if *singleton {
                    return Err(
                        "lower.sched-singleton: singleton actors require the AV scheduler".into(),
                    );
                }
                let info = self.sched_callee(*callee)?;
                let thunk_ref = self.sched_thunk(*callee, &info)?;
                let thunk = self.fb.ins().func_addr(types::I64, thunk_ref);
                let cap = self.fb.use_var(self.v_scalar(*capacity)?);
                let (base, argc) = self.sched_args(args, &info)?;
                let status = self.sched_call("mn_sched_spawn", &[cap, thunk, argc, base])?;
                self.sched_guard(status, true)?;
                self.def_scalar(*dst, status)
            }
            I::SchedGo { callee, args } => {
                let info = self.sched_callee(*callee)?;
                let thunk_ref = self.sched_thunk(*callee, &info)?;
                let thunk = self.fb.ins().func_addr(types::I64, thunk_ref);
                let (base, argc) = self.sched_args(args, &info)?;
                let status = self.sched_call("mn_sched_go", &[thunk, argc, base])?;
                self.sched_guard(status, false)
            }
            I::SchedSend { handle, msg } => {
                let h = self.fb.use_var(self.v_scalar(*handle)?);
                let kind = self.sched_arg_kind_of(*msg)?;
                let (_, base) = self.sched_val_slot(1);
                self.sched_store_val(base, 0, *msg, kind)?;
                let status = self.sched_call("mn_sched_send", &[h, base])?;
                self.sched_guard(status, false)
            }
            I::SchedAsk { handle, msg, dst } => {
                let h = self.fb.use_var(self.v_scalar(*handle)?);
                let kind = self.sched_arg_kind_of(*msg)?;
                let (_, base) = self.sched_val_slot(1);
                self.sched_store_val(base, 0, *msg, kind)?;
                let port = self.sched_call("mn_sched_ask", &[h, base])?;
                self.sched_guard(port, true)?;
                self.def_scalar(*dst, port)
            }
            I::SchedReply { value } => {
                let kind = self.sched_arg_kind_of(*value)?;
                let (_, base) = self.sched_val_slot(1);
                self.sched_store_val(base, 0, *value, kind)?;
                let status = self.sched_call("mn_sched_reply", &[base])?;
                self.sched_guard(status, false)
            }
            I::SchedStop { handle } => {
                let h = self.fb.use_var(self.v_scalar(*handle)?);
                let status = self.sched_call("mn_sched_stop", &[h])?;
                self.sched_guard(status, false)
            }
            I::SchedSleep { ms } => {
                let value = self.fb.use_var(self.v_scalar(*ms)?);
                let status = self.sched_call("mn_sched_sleep", &[value])?;
                self.sched_guard(status, false)
            }
            I::SchedAwait { future, dst } => {
                let port = self.fb.use_var(self.v_scalar(*future)?);
                let (_, base) = self.sched_val_slot(1);
                let status = self.sched_call("mn_sched_await", &[port, base])?;
                self.sched_guard(status, false)?;
                self.sched_load_val(base, *dst, None)
            }
            I::SchedRecv { dst } => {
                let (_, base) = self.sched_val_slot(1);
                let status = self.sched_call("mn_sched_recv", &[base])?;
                self.sched_guard(status, false)?;
                self.sched_load_val(base, *dst, Some(status))
            }
            I::SchedPort { dst } => {
                let port = self.sched_call("mn_sched_port", &[])?;
                self.def_scalar(*dst, port)
            }
            I::SchedStopping { dst } => {
                let stopping = self.sched_call("mn_sched_stopping", &[])?;
                self.def_scalar(*dst, stopping)
            }
            other => Err(format!("not a scheduler instruction: {other:?}")),
        }
    }

    fn emit_callback_trampoline(&mut self, name: &str) -> Result<Value, String> {
        const CALLBACK_DOMAIN_STATUS: i64 = -2147483645;
        let import_sym = crate::symbols::import_symbol(&self.unit.owner, &format!("fn:{name}"))
            .map_err(|e| e.to_string())?;
        let mut cb_sig = Signature::new(self.conv);
        cb_sig.params.push(AbiParam::new(types::I32));
        cb_sig.params.push(AbiParam::new(types::I32));
        cb_sig.returns.push(AbiParam::new(types::I32));
        let cb_id = self
            .om
            .declare_function(&import_sym, Linkage::Import, &cb_sig)
            .map_err(|e| format!("declare callback target `{name}`: {e}"))?;
        // The trampoline is unit-local: (owner axis, unit fn, target) is
        // unique across every unit linked into one executable.
        let tramp_sym = format!(
            "ac939cb.{}.{}.{}",
            crate::symbols::owner_axis(&self.unit.owner),
            self.unit.funcs[0].name,
            name
        );
        let mut tramp_sig = Signature::new(self.conv);
        tramp_sig.params.push(AbiParam::new(types::I64));
        tramp_sig.params.push(AbiParam::new(types::I64));
        tramp_sig.returns.push(AbiParam::new(types::I64));
        let tramp_id = self
            .om
            .declare_function(&tramp_sym, Linkage::Export, &tramp_sig)
            .map_err(|e| format!("declare callback trampoline `{name}`: {e}"))?;
        let mut fail_sig = Signature::new(self.conv);
        fail_sig.params.push(AbiParam::new(types::I32));
        let fail_id = self
            .om
            .declare_function("ace_foreign_fail", Linkage::Import, &fail_sig)
            .map_err(|e| format!("declare failure transport: {e}"))?;
        let mut ctx = self.om.make_context();
        ctx.func.signature = tramp_sig;
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut tfb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = tfb.create_block();
            tfb.append_block_params_for_function_params(entry);
            tfb.switch_to_block(entry);
            tfb.seal_block(entry);
            let fail_block = tfb.create_block();
            let ctx_v = tfb.block_params(entry)[0];
            let item_v = tfb.block_params(entry)[1];
            let lo = tfb.ins().iconst(types::I64, i32::MIN as i64);
            let hi = tfb.ins().iconst(types::I64, i32::MAX as i64);
            let ctx_under = tfb.ins().icmp(IntCC::SignedLessThan, ctx_v, lo);
            let ctx_over = tfb.ins().icmp(IntCC::SignedGreaterThan, ctx_v, hi);
            let item_under = tfb.ins().icmp(IntCC::SignedLessThan, item_v, lo);
            let item_over = tfb.ins().icmp(IntCC::SignedGreaterThan, item_v, hi);
            let bad_ctx = tfb.ins().bor(ctx_under, ctx_over);
            let bad_item = tfb.ins().bor(item_under, item_over);
            let bad = tfb.ins().bor(bad_ctx, bad_item);
            let cont = tfb.create_block();
            tfb.ins().brif(bad, fail_block, &[], cont, &[]);
            tfb.seal_block(fail_block);
            tfb.seal_block(cont);
            tfb.switch_to_block(fail_block);
            let fail_ref = self.om.declare_func_in_func(fail_id, tfb.func);
            let status = tfb.ins().iconst(types::I32, CALLBACK_DOMAIN_STATUS);
            tfb.ins().call(fail_ref, &[status]);
            tfb.ins().trap(TrapCode::user(2).expect("valid trap"));
            tfb.switch_to_block(cont);
            let cb_ref = self.om.declare_func_in_func(cb_id, tfb.func);
            let c32 = tfb.ins().ireduce(types::I32, ctx_v);
            let i32v = tfb.ins().ireduce(types::I32, item_v);
            let call = tfb.ins().call(cb_ref, &[c32, i32v]);
            let r = tfb.inst_results(call)[0];
            let wide = tfb.ins().sextend(types::I64, r);
            tfb.ins().return_(&[wide]);
            tfb.finalize();
        }
        self.om
            .define_function(tramp_id, &mut ctx)
            .map_err(|e| format!("define callback trampoline `{name}`: {e}"))?;
        self.om.clear_context(&mut ctx);
        let tramp_ref = self.om.declare_func_in_func(tramp_id, self.fb.func);
        Ok(self.fb.ins().func_addr(types::I64, tramp_ref))
    }

    fn cb_val_cl_types(
        val: &ace_foreign_contract::resource::CallbackVal,
    ) -> &'static [cranelift_codegen::ir::Type] {
        use ace_foreign_contract::resource::CallbackVal;
        match val {
            CallbackVal::Void => &[],
            CallbackVal::I32 | CallbackVal::U32 | CallbackVal::Char => &[types::I32],
            CallbackVal::Bool => &[types::I8],
            CallbackVal::I64 | CallbackVal::U64 | CallbackVal::RawPtr => &[types::I64],
            CallbackVal::F32 => &[types::F32],
            CallbackVal::F64 => &[types::F64],
            CallbackVal::ViewText | CallbackVal::ViewBytes => &[types::I64, types::I64],
        }
    }

    fn emit_cb_lease_dispatch_fn(
        &mut self,
        cb_sig: &ace_foreign_contract::resource::CallbackSig,
    ) -> Result<cranelift_module::FuncId, String> {
        use ace_foreign_contract::resource::CallbackVal;
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};

        let spell = cb_sig.spell();
        let mut h: u64 = 0xcbf29ce484222325;
        for b in spell.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let disp_sym = format!(
            "ac1309cb.disp.{}.{}.{h:016x}",
            crate::symbols::owner_axis(&self.unit.owner),
            self.unit.funcs[0].name
        );
        if let Some((_, existing)) = self.emitted_cb_tramps.iter().find(|(s, _)| s == &disp_sym) {
            return Ok(*existing);
        }

        let mut disp_sig = Signature::new(self.conv);
        disp_sig.params.push(AbiParam::new(types::I64)); // token
        for (idx, p) in cb_sig.params.iter().enumerate() {
            if cb_sig.userdata_pos == Some(idx) {
                disp_sig.params.push(AbiParam::new(types::I64));
            }
            for t in Self::cb_val_cl_types(p) {
                disp_sig.params.push(AbiParam::new(*t));
            }
        }
        if cb_sig.userdata_pos == Some(cb_sig.params.len()) {
            disp_sig.params.push(AbiParam::new(types::I64));
        }
        for t in Self::cb_val_cl_types(&cb_sig.ret) {
            disp_sig.returns.push(AbiParam::new(*t));
        }
        let disp_id = self
            .om
            .declare_function(&disp_sym, Linkage::Local, &disp_sig)
            .map_err(|e| format!("declare general cb dispatcher `{disp_sym}`: {e}"))?;

        let enter_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.returns.push(AbiParam::new(types::I64));
            self.om
                .declare_function("ace_cb_lease_enter", Linkage::Import, &s)
                .map_err(|e| format!("declare ace_cb_lease_enter: {e}"))?
        };
        let leave_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            self.om
                .declare_function("ace_cb_lease_leave", Linkage::Import, &s)
                .map_err(|e| format!("declare ace_cb_lease_leave: {e}"))?
        };
        let utf8_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.returns.push(AbiParam::new(types::I32));
            self.om
                .declare_function("ace_foreign_utf8_check", Linkage::Import, &s)
                .map_err(|e| format!("declare ace_foreign_utf8_check: {e}"))?
        };
        let b2l_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.params.push(AbiParam::new(types::I64));
            s.returns.push(AbiParam::new(types::I32));
            self.om
                .declare_function("ace_foreign_bytes_to_list", Linkage::Import, &s)
                .map_err(|e| format!("declare ace_foreign_bytes_to_list: {e}"))?
        };
        let drop_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            self.om
                .declare_function("mn_coll_drop", Linkage::Import, &s)
                .map_err(|e| format!("declare mn_coll_drop: {e}"))?
        };

        let mut auto_sig = Signature::new(self.conv);
        for p in &cb_sig.params {
            match p {
                CallbackVal::I32
                | CallbackVal::U32
                | CallbackVal::Bool
                | CallbackVal::Char
                | CallbackVal::F32 => auto_sig.params.push(AbiParam::new(types::I32)),
                CallbackVal::I64
                | CallbackVal::U64
                | CallbackVal::F64
                | CallbackVal::RawPtr
                | CallbackVal::ViewBytes => auto_sig.params.push(AbiParam::new(types::I64)),
                CallbackVal::ViewText => {
                    auto_sig.params.push(AbiParam::new(types::I64));
                    auto_sig.params.push(AbiParam::new(types::I32));
                }
                CallbackVal::Void => {}
            }
        }
        match cb_sig.ret {
            CallbackVal::Void => {}
            CallbackVal::I32
            | CallbackVal::U32
            | CallbackVal::Bool
            | CallbackVal::Char
            | CallbackVal::F32 => auto_sig.returns.push(AbiParam::new(types::I32)),
            CallbackVal::I64
            | CallbackVal::U64
            | CallbackVal::F64
            | CallbackVal::RawPtr => auto_sig.returns.push(AbiParam::new(types::I64)),
            CallbackVal::ViewText | CallbackVal::ViewBytes => {
                return Err("general callback cannot return Str/Bytes".into());
            }
        }

        let mut ctx = self.om.make_context();
        ctx.func.signature = disp_sig;
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut tfb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = tfb.create_block();
            tfb.append_block_params_for_function_params(entry);
            tfb.switch_to_block(entry);
            tfb.seal_block(entry);

            let bparams: Vec<Value> = tfb.block_params(entry).to_vec();
            let token = bparams[0];
            let prev_ss = tfb.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                8,
                3,
            ));
            let closure_ss = tfb.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                16,
                3,
            ));
            let prev_ptr = tfb.ins().stack_addr(types::I64, prev_ss, 0);
            let closure_ptr = tfb.ins().stack_addr(types::I64, closure_ss, 0);
            let enter_ref = self.om.declare_func_in_func(enter_id, tfb.func);
            let enter_call = tfb.ins().call(enter_ref, &[token, prev_ptr, closure_ptr]);
            let code_ptr = tfb.inst_results(enter_call)[0];
            let fail_blk = tfb.create_block();
            let run_blk = tfb.create_block();
            let is_zero = tfb.ins().icmp_imm(IntCC::Equal, code_ptr, 0);
            tfb.ins().brif(is_zero, fail_blk, &[], run_blk, &[]);
            tfb.seal_block(fail_blk);
            tfb.seal_block(run_blk);

            tfb.switch_to_block(fail_blk);
            match cb_sig.ret {
                CallbackVal::Void => tfb.ins().return_(&[]),
                CallbackVal::I32 | CallbackVal::U32 | CallbackVal::Char => {
                    let z = tfb.ins().iconst(types::I32, 0);
                    tfb.ins().return_(&[z])
                }
                CallbackVal::Bool => {
                    let z = tfb.ins().iconst(types::I8, 0);
                    tfb.ins().return_(&[z])
                }
                CallbackVal::I64 | CallbackVal::U64 | CallbackVal::RawPtr => {
                    let z = tfb.ins().iconst(types::I64, 0);
                    tfb.ins().return_(&[z])
                }
                CallbackVal::F32 => {
                    let z = tfb.ins().f32const(0.0);
                    tfb.ins().return_(&[z])
                }
                CallbackVal::F64 => {
                    let z = tfb.ins().f64const(0.0);
                    tfb.ins().return_(&[z])
                }
                CallbackVal::ViewText | CallbackVal::ViewBytes => unreachable!(),
            };

            tfb.switch_to_block(run_blk);
            let mut auto_args = Vec::new();
            let mut bytes_cells = Vec::new();
            let mut cur_p = 1usize;
            for (idx, p) in cb_sig.params.iter().enumerate() {
                if cb_sig.userdata_pos == Some(idx) {
                    cur_p += 1;
                }
                match p {
                    CallbackVal::I32 | CallbackVal::U32 | CallbackVal::Char => {
                        auto_args.push(bparams[cur_p]);
                        cur_p += 1;
                    }
                    CallbackVal::Bool => {
                        auto_args.push(tfb.ins().uextend(types::I32, bparams[cur_p]));
                        cur_p += 1;
                    }
                    CallbackVal::I64 | CallbackVal::U64 | CallbackVal::RawPtr => {
                        auto_args.push(bparams[cur_p]);
                        cur_p += 1;
                    }
                    CallbackVal::F32 => {
                        auto_args.push(tfb.ins().bitcast(
                            types::I32,
                            MemFlags::new(),
                            bparams[cur_p],
                        ));
                        cur_p += 1;
                    }
                    CallbackVal::F64 => {
                        auto_args.push(tfb.ins().bitcast(
                            types::I64,
                            MemFlags::new(),
                            bparams[cur_p],
                        ));
                        cur_p += 1;
                    }
                    CallbackVal::ViewText => {
                        let ptr = bparams[cur_p];
                        let len64 = bparams[cur_p + 1];
                        cur_p += 2;
                        let utf8_ref = self.om.declare_func_in_func(utf8_id, tfb.func);
                        let chk = tfb.ins().call(utf8_ref, &[ptr, len64]);
                        let st = tfb.inst_results(chk)[0];
                        let bad_u = tfb.ins().icmp_imm(IntCC::NotEqual, st, 0);
                        let over = tfb.ins().icmp_imm(
                            IntCC::UnsignedGreaterThan,
                            len64,
                            i32::MAX as i64,
                        );
                        let bad = tfb.ins().bor(bad_u, over);
                        let ok_b = tfb.create_block();
                        let abort_b = tfb.create_block();
                        tfb.ins().brif(bad, abort_b, &[], ok_b, &[]);
                        tfb.seal_block(abort_b);
                        tfb.seal_block(ok_b);
                        tfb.switch_to_block(abort_b);
                        let prev_env = tfb.ins().load(types::I64, MemFlags::new(), prev_ptr, 0);
                        let leave_ref = self.om.declare_func_in_func(leave_id, tfb.func);
                        tfb.ins().call(leave_ref, &[token, prev_env, closure_ptr]);
                        let z32 = tfb.ins().iconst(types::I32, 0);
                        match cb_sig.ret {
                            CallbackVal::Void => tfb.ins().return_(&[]),
                            CallbackVal::I32 | CallbackVal::U32 | CallbackVal::Char => {
                                tfb.ins().return_(&[z32])
                            }
                            CallbackVal::Bool => {
                                let z8 = tfb.ins().iconst(types::I8, 0);
                                tfb.ins().return_(&[z8])
                            }
                            CallbackVal::I64 | CallbackVal::U64 | CallbackVal::RawPtr => {
                                let z64 = tfb.ins().iconst(types::I64, 0);
                                tfb.ins().return_(&[z64])
                            }
                            CallbackVal::F32 => {
                                let fz = tfb.ins().f32const(0.0);
                                tfb.ins().return_(&[fz])
                            }
                            CallbackVal::F64 => {
                                let fz = tfb.ins().f64const(0.0);
                                tfb.ins().return_(&[fz])
                            }
                            CallbackVal::ViewText | CallbackVal::ViewBytes => unreachable!(),
                        };
                        tfb.switch_to_block(ok_b);
                        let len32 = tfb.ins().ireduce(types::I32, len64);
                        auto_args.push(ptr);
                        auto_args.push(len32);
                    }
                    CallbackVal::ViewBytes => {
                        let ptr = bparams[cur_p];
                        let len64 = bparams[cur_p + 1];
                        cur_p += 2;
                        let cell_ss = tfb.create_sized_stack_slot(StackSlotData::new(
                            StackSlotKind::ExplicitSlot,
                            16,
                            3,
                        ));
                        let cell_addr = tfb.ins().stack_addr(types::I64, cell_ss, 0);
                        let z64 = tfb.ins().iconst(types::I64, 0);
                        tfb.ins().store(MemFlags::new(), z64, cell_addr, 0);
                        tfb.ins().store(MemFlags::new(), z64, cell_addr, 8);
                        let b2l_ref = self.om.declare_func_in_func(b2l_id, tfb.func);
                        let _ = tfb.ins().call(b2l_ref, &[ptr, len64, cell_addr]);
                        let bits = tfb.ins().load(types::I64, MemFlags::new(), cell_addr, 0);
                        auto_args.push(bits);
                        bytes_cells.push(cell_addr);
                    }
                    CallbackVal::Void => {}
                }
            }
            let auto_sig_ref = tfb.import_signature(auto_sig);
            let call = tfb.ins().call_indirect(auto_sig_ref, code_ptr, &auto_args);
            let res_vals: Vec<Value> = tfb.inst_results(call).to_vec();
            let drop_ref = self.om.declare_func_in_func(drop_id, tfb.func);
            for cell_addr in bytes_cells {
                tfb.ins().call(drop_ref, &[cell_addr]);
            }
            let prev_env = tfb.ins().load(types::I64, MemFlags::new(), prev_ptr, 0);
            let leave_ref = self.om.declare_func_in_func(leave_id, tfb.func);
            tfb.ins().call(leave_ref, &[token, prev_env, closure_ptr]);
            match cb_sig.ret {
                CallbackVal::Void => tfb.ins().return_(&[]),
                CallbackVal::I32
                | CallbackVal::U32
                | CallbackVal::Char
                | CallbackVal::I64
                | CallbackVal::U64
                | CallbackVal::RawPtr => tfb.ins().return_(&[res_vals[0]]),
                CallbackVal::Bool => {
                    let b = tfb.ins().ireduce(types::I8, res_vals[0]);
                    tfb.ins().return_(&[b])
                }
                CallbackVal::F32 => {
                    let f = tfb.ins().bitcast(types::F32, MemFlags::new(), res_vals[0]);
                    tfb.ins().return_(&[f])
                }
                CallbackVal::F64 => {
                    let f = tfb.ins().bitcast(types::F64, MemFlags::new(), res_vals[0]);
                    tfb.ins().return_(&[f])
                }
                CallbackVal::ViewText | CallbackVal::ViewBytes => unreachable!(),
            };
            tfb.finalize();
        }
        self.om
            .define_function(disp_id, &mut ctx)
            .map_err(|e| format!("define general cb dispatcher `{disp_sym}`: {e}"))?;
        self.om.clear_context(&mut ctx);
        self.emitted_cb_tramps.push((disp_sym, disp_id));
        Ok(disp_id)
    }

    fn emit_general_callback_trampoline(
        &mut self,
        cb_sig: &ace_foreign_contract::resource::CallbackSig,
        sync_stack: bool,
    ) -> Result<Value, String> {
        let disp_id = self.emit_cb_lease_dispatch_fn(cb_sig)?;
        let spell = cb_sig.spell();
        let mut h: u64 = 0xcbf29ce484222325;
        for b in spell.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let kind_tag = if sync_stack { "sync" } else { "ud" };
        let tramp_sym = format!(
            "ac1309cb.{}.{}.{}.{h:016x}",
            kind_tag,
            crate::symbols::owner_axis(&self.unit.owner),
            self.unit.funcs[0].name
        );
        if let Some((_, existing)) = self.emitted_cb_tramps.iter().find(|(s, _)| s == &tramp_sym) {
            let r = self.om.declare_func_in_func(*existing, self.fb.func);
            return Ok(self.fb.ins().func_addr(types::I64, r));
        }

        let mut tramp_sig = Signature::new(self.conv);
        let mut ud_param_idx: Option<usize> = None;
        for (idx, p) in cb_sig.params.iter().enumerate() {
            if cb_sig.userdata_pos == Some(idx) {
                ud_param_idx = Some(tramp_sig.params.len());
                tramp_sig.params.push(AbiParam::new(types::I64));
            }
            for t in Self::cb_val_cl_types(p) {
                tramp_sig.params.push(AbiParam::new(*t));
            }
        }
        if cb_sig.userdata_pos == Some(cb_sig.params.len()) {
            ud_param_idx = Some(tramp_sig.params.len());
            tramp_sig.params.push(AbiParam::new(types::I64));
        }
        for t in Self::cb_val_cl_types(&cb_sig.ret) {
            tramp_sig.returns.push(AbiParam::new(*t));
        }
        let tramp_id = self
            .om
            .declare_function(&tramp_sym, Linkage::Local, &tramp_sig)
            .map_err(|e| format!("declare cb tramp `{tramp_sym}`: {e}"))?;
        let cur_id = if sync_stack {
            let mut s = Signature::new(self.conv);
            s.returns.push(AbiParam::new(types::I64));
            Some(
                self.om
                    .declare_function("ace_cb_sync_current", Linkage::Import, &s)
                    .map_err(|e| format!("declare ace_cb_sync_current: {e}"))?,
            )
        } else {
            None
        };

        let mut ctx = self.om.make_context();
        ctx.func.signature = tramp_sig;
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut tfb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = tfb.create_block();
            tfb.append_block_params_for_function_params(entry);
            tfb.switch_to_block(entry);
            tfb.seal_block(entry);
            let params: Vec<Value> = tfb.block_params(entry).to_vec();
            let token = if let Some(uidx) = ud_param_idx {
                params[uidx]
            } else {
                let cref = self
                    .om
                    .declare_func_in_func(cur_id.expect("sync_stack cur_id"), tfb.func);
                let call = tfb.ins().call(cref, &[]);
                tfb.inst_results(call)[0]
            };
            let mut args = Vec::with_capacity(1 + params.len());
            args.push(token);
            args.extend(params);
            let dref = self.om.declare_func_in_func(disp_id, tfb.func);
            let call = tfb.ins().call(dref, &args);
            let res: Vec<Value> = tfb.inst_results(call).to_vec();
            tfb.ins().return_(&res);
            tfb.finalize();
        }
        self.om
            .define_function(tramp_id, &mut ctx)
            .map_err(|e| format!("define cb tramp `{tramp_sym}`: {e}"))?;
        self.om.clear_context(&mut ctx);
        self.emitted_cb_tramps.push((tramp_sym, tramp_id));
        let r = self.om.declare_func_in_func(tramp_id, self.fb.func);
        Ok(self.fb.ins().func_addr(types::I64, r))
    }

    fn emit_general_callback_pool_thunks(
        &mut self,
        cb_sig: &ace_foreign_contract::resource::CallbackSig,
    ) -> Result<[Value; 8], String> {
        let disp_id = self.emit_cb_lease_dispatch_fn(cb_sig)?;
        let spell = cb_sig.spell();
        let mut h: u64 = 0xcbf29ce484222325;
        for b in spell.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let mut tramp_sig = Signature::new(self.conv);
        for p in &cb_sig.params {
            for t in Self::cb_val_cl_types(p) {
                tramp_sig.params.push(AbiParam::new(*t));
            }
        }
        for t in Self::cb_val_cl_types(&cb_sig.ret) {
            tramp_sig.returns.push(AbiParam::new(*t));
        }
        let pool_tok_id = {
            let mut s = Signature::new(self.conv);
            s.params.push(AbiParam::new(types::I64));
            s.returns.push(AbiParam::new(types::I64));
            self.om
                .declare_function("ace_cb_pool_token", Linkage::Import, &s)
                .map_err(|e| format!("declare ace_cb_pool_token: {e}"))?
        };
        let mut addrs = Vec::with_capacity(8);
        for k in 0..8usize {
            let sym = format!(
                "ac1309cb.pool{k}.{}.{}.{h:016x}",
                crate::symbols::owner_axis(&self.unit.owner),
                self.unit.funcs[0].name
            );
            let tid = if let Some((_, existing)) = self.emitted_cb_tramps.iter().find(|(s, _)| s == &sym) {
                *existing
            } else {
                let tid = self
                    .om
                    .declare_function(&sym, Linkage::Local, &tramp_sig)
                    .map_err(|e| format!("declare pool thunk `{sym}`: {e}"))?;
                let mut ctx = self.om.make_context();
                ctx.func.signature = tramp_sig.clone();
                {
                    let mut fbc = FunctionBuilderContext::new();
                    let mut tfb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
                    let entry = tfb.create_block();
                    tfb.append_block_params_for_function_params(entry);
                    tfb.switch_to_block(entry);
                    tfb.seal_block(entry);
                    let params: Vec<Value> = tfb.block_params(entry).to_vec();
                    let idx_v = tfb.ins().iconst(types::I64, k as i64);
                    let ptok_ref = self.om.declare_func_in_func(pool_tok_id, tfb.func);
                    let tcall = tfb.ins().call(ptok_ref, &[idx_v]);
                    let token = tfb.inst_results(tcall)[0];
                    let mut args = Vec::with_capacity(1 + params.len());
                    args.push(token);
                    args.extend(params);
                    let dref = self.om.declare_func_in_func(disp_id, tfb.func);
                    let call = tfb.ins().call(dref, &args);
                    let res: Vec<Value> = tfb.inst_results(call).to_vec();
                    tfb.ins().return_(&res);
                    tfb.finalize();
                }
                self.om
                    .define_function(tid, &mut ctx)
                    .map_err(|e| format!("define pool thunk `{sym}`: {e}"))?;
                self.om.clear_context(&mut ctx);
                self.emitted_cb_tramps.push((sym, tid));
                tid
            };
            let r = self.om.declare_func_in_func(tid, self.fb.func);
            addrs.push(self.fb.ins().func_addr(types::I64, r));
        }
        Ok([
            addrs[0], addrs[1], addrs[2], addrs[3], addrs[4], addrs[5], addrs[6], addrs[7],
        ])
    }

    fn foreign_failure_on(&mut self, condition: Value, status: Value) -> Result<(), String> {
        let mut signature = Signature::new(self.conv);
        signature.params.push(AbiParam::new(types::I32));
        let id = self
            .om
            .declare_function("ace_foreign_fail", Linkage::Import, &signature)
            .map_err(|e| format!("declare foreign failure transport: {e}"))?;
        let reference = self.om.declare_func_in_func(id, self.fb.func);
        let failure = self.fb.create_block();
        let continuation = self.fb.create_block();
        self.fb
            .ins()
            .brif(condition, failure, &[], continuation, &[]);
        self.fb.seal_block(failure);
        self.fb.seal_block(continuation);
        self.fb.switch_to_block(failure);
        self.fb.ins().call(reference, &[status]);
        self.fb.ins().trap(TrapCode::user(1).expect("valid trap"));
        self.fb.switch_to_block(continuation);
        Ok(())
    }

    fn addr_plus(&mut self, base: Value, off: i32) -> Value {
        if off == 0 {
            return base;
        }
        let d = self.fb.ins().iconst(types::I64, off as i64);
        self.fb.ins().iadd(base, d)
    }

    /// Aggregate copy with per-type alignment knowledge (8-byte chunks
    /// only for 8-aligned layouts — the landed reference's chunking).
    fn copy_agg_bytes(&mut self, dst: Value, src: Value, size: u64, ty: u32) {
        let align8 = self
            .layouts
            .get(&ty)
            .map(|l| l.align_log2 >= 3)
            .unwrap_or(false);
        self.copy_bytes_aligned(dst, src, size, align8);
    }

    fn copy_bytes_aligned(&mut self, dst: Value, src: Value, size: u64, align8: bool) {
        let flags = MemFlags::trusted();
        let mut off = 0u64;
        if align8 {
            while size - off >= 8 {
                let v = self.fb.ins().load(types::I64, flags, src, off as i32);
                self.fb.ins().store(flags, v, dst, off as i32);
                off += 8;
            }
        }
        while size - off >= 4 {
            let v = self.fb.ins().load(types::I32, flags, src, off as i32);
            self.fb.ins().store(flags, v, dst, off as i32);
            off += 4;
        }
        if size - off >= 2 {
            let v = self.fb.ins().load(types::I16, flags, src, off as i32);
            self.fb.ins().store(flags, v, dst, off as i32);
            off += 2;
        }
        if size - off >= 1 {
            let v = self.fb.ins().load(types::I8, flags, src, off as i32);
            self.fb.ins().store(flags, v, dst, off as i32);
        }
    }

    /// A collections-runtime call (Fastcall import, status-first `i32`).
    fn coll_i32_call(
        &mut self,
        sym: &'static str,
        params: &[types::Type],
        args: &[Value],
    ) -> Result<Value, String> {
        let r = self.rt_ref(sym, params, &[types::I32])?;
        let call = self.fb.ins().call(r, args);
        Ok(self.fb.inst_results(call)[0])
    }

    /// A fresh 16-byte `Cell { bits, owned }`. Collection copy-out calls
    /// release the destination's former owner, so an untouched stack slot
    /// must present the empty cell before any runtime call can write it.
    fn scratch_cell(&mut self) -> StackSlot {
        let cell = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            16,
            3,
        ));
        let address = self.fb.ins().stack_addr(types::I64, cell, 0);
        let zero = self.fb.ins().iconst(types::I64, 0);
        self.store_cell(address, zero);
        cell
    }

    /// Copy a 16-byte `Cell { bits, owned }` image.
    fn copy_cell(&mut self, from: Value, to: Value) {
        let flags = MemFlags::new();
        for off in [0, 8] {
            let word = self.fb.ins().load(types::I64, flags, from, off);
            self.fb.ins().store(flags, word, to, off);
        }
    }

    /// The `bits` word of a list slot's Cell image.
    fn list_bits(&mut self, slot: u32) -> Result<Value, String> {
        let addr = self.agg_addr(slot)?;
        Ok(self.fb.ins().load(types::I64, MemFlags::new(), addr, 0))
    }

    /// Fill a scratch Cell for one element and return its address.
    ///
    /// Scalars land as `bits = value, owned = 0`; an owned `str` becomes a
    /// TEXT node through `mn_coll_literal` (the runtime copies the bytes); a
    /// record becomes a RECORD node whose fields are filled recursively.
    fn element_cell(&mut self, slot: u32) -> Result<Value, String> {
        let cell = self.scratch_cell();
        let addr = self.fb.ins().stack_addr(types::I64, cell, 0);
        match self.reps[slot as usize] {
            SlotRep::Scalar(v) => {
                let w = self.fb.use_var(v);
                let bits = self.fb.ins().uextend(types::I64, w);
                self.store_cell(addr, bits);
                Ok(addr)
            }
            SlotRep::Wide(v) => {
                let w = self.fb.use_var(v);
                let bits = if self.fb.func.dfg.value_type(w) == types::I32 {
                    self.fb.ins().uextend(types::I64, w)
                } else {
                    w
                };
                self.store_cell(addr, bits);
                Ok(addr)
            }
            SlotRep::Pair { .. } | SlotRep::PairSlot(_) => {
                // An owned `str` element becomes a TEXT node.
                let ptr = self.use_ptr(slot)?;
                let len = self.use_len(slot)?;
                let r = self.coll_i32_call(
                    "mn_coll_literal",
                    &[types::I64, types::I64, types::I32],
                    &[addr, ptr, len],
                )?;
                self.negative_guard(r)?;
                Ok(addr)
            }
            SlotRep::Agg { .. } => {
                let ty = self.slot_ty(slot);
                let src = self.agg_addr(slot)?;
                match self.mir_type(ty)? {
                    MirType::Record(_) | MirType::RecordView(_) => {
                        self.fill_record_node(ty, src, addr)?
                    }
                    // PLAN-1097 T-03b（D-1097-18）: a nil value packs as the
                    // empty Cell under its own descriptor (the dynamic lane's
                    // zero word + nil identity).
                    MirType::Nil => {
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.store_cell(addr, zero);
                    }
                    MirType::ExternHandle(_) => {
                        let r = self.coll_i32_call(
                            "mn_coll_move",
                            &[types::I64, types::I64],
                            &[addr, src],
                        )?;
                        self.negative_guard_reason(r, 24)?;
                    }
                    // A list/Dyn value used as an element is shared, not deep
                    // copied: the element Cell receives a runtime reference.
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. } => {
                        let r = self.coll_i32_call(
                            "mn_coll_clone",
                            &[types::I64, types::I64],
                            &[addr, src],
                        )?;
                        self.negative_guard_reason(r, 24)?;
                    }
                    other => {
                        return Err(format!(
                            "PLAN-1167 T-02b: {other:?} as a list element has no node bridge"
                        ))
                    }
                }
                Ok(addr)
            }
            _ => Err("PLAN-1167 T-01b2: this list element shape has no node bridge".to_string()),
        }
    }

    /// PLAN-1167 T-03: the key Cell and the runtime's key tag for an object
    /// key (`1` text, `2` i32, `3` bool — the frozen object-key mapping).
    fn object_key(&mut self, slot: u32) -> Result<(Value, i64), String> {
        let tag = match self.mir_type(self.slot_ty(slot))? {
            MirType::Str | MirType::StrView => 1,
            MirType::I32 => 2,
            MirType::Bool => 3,
            other => {
                return Err(format!(
                    "PLAN-1167: object key type {other:?} is outside the frozen mapping"
                ))
            }
        };
        let addr = self.element_cell(slot)?;
        Ok((addr, tag))
    }

    /// PLAN-1167 T-03: one `mn_coll_object_set` over the value's identity
    /// words (the `initializing` flag distinguishes construction).
    fn emit_object_set(
        &mut self,
        bits: Value,
        key: u32,
        value: u32,
        initializing: bool,
    ) -> Result<(), String> {
        let (key_addr, key_tag) = self.object_key(key)?;
        let value_ty = self.slot_ty(value);
        let value_addr = self.element_cell(value)?;
        let words = self.dyn_words(value_ty)?;
        let w: Vec<Value> = words
            .iter()
            .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
            .collect();
        let tag = self.fb.ins().iconst(types::I64, key_tag);
        let init = self.fb.ins().iconst(types::I64, i64::from(initializing));
        let r = self.coll_i32_call(
            "mn_coll_object_set",
            &[
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
            ],
            &[
                bits, key_addr, tag, w[0], w[1], w[2], w[3], value_addr, init,
            ],
        )?;
        // ObjectSet retains its own owners on success. Always release the
        // independently constructed input cells before propagating status.
        self.drop_cell(value_addr)?;
        if key_tag == 1 {
            self.drop_cell(key_addr)?;
        }
        self.negative_guard_reason(r, 30)?;
        Ok(())
    }

    fn store_cell(&mut self, addr: Value, bits: Value) {
        let flags = MemFlags::new();
        self.fb.ins().store(flags, bits, addr, 0);
        let zero = self.fb.ins().iconst(types::I64, 0);
        self.fb.ins().store(flags, zero, addr, 8);
    }

    /// Fill `addr` with a RECORD node built from the record value at
    /// `src_addr`: each field is one `mn_coll_record_put`, which takes the
    /// field Cell (the runtime moves its value into the node).
    fn fill_record_node(&mut self, ty: u32, src_addr: Value, addr: Value) -> Result<(), String> {
        let r = match self.mir_type(ty)? {
            MirType::Record(r) | MirType::RecordView(r) => r.clone(),
            _ => return Err(format!("list element type {ty} is not a record")),
        };
        let l = layout::record_layout(self.unit, ty, &r, &mut self.layouts)
            .map_err(|e| format!("record layout of {ty}: {e:?}"))?;
        let count = self.fb.ins().iconst(types::I64, r.fields.len() as i64);
        let status = self.coll_i32_call(
            "mn_coll_record_new",
            &[types::I64, types::I64],
            &[addr, count],
        )?;
        self.negative_guard(status)?;
        let node = self.fb.ins().load(types::I64, MemFlags::new(), addr, 0);
        for (index, field) in r.fields.iter().enumerate() {
            let off = l.field_off[index] as i32;
            let field_cell = self.scratch_cell();
            let field_addr = self.fb.ins().stack_addr(types::I64, field_cell, 0);
            let flags = MemFlags::new();
            match self.mir_type(field.ty)?.clone() {
                MirType::I32
                | MirType::Bool
                | MirType::Char
                | MirType::I8
                | MirType::U8
                | MirType::U32
                | MirType::F32 => {
                    let w = self.fb.ins().load(types::I32, flags, src_addr, off);
                    let bits = self.fb.ins().uextend(types::I64, w);
                    self.store_cell(field_addr, bits);
                }
                MirType::I64 | MirType::U64 | MirType::F64 => {
                    let bits = self.fb.ins().load(types::I64, flags, src_addr, off);
                    self.store_cell(field_addr, bits);
                }
                MirType::Str | MirType::StrView => {
                    let ptr = self.fb.ins().load(types::I64, flags, src_addr, off);
                    let len = self.fb.ins().load(types::I32, flags, src_addr, off + 8);
                    let status = self.coll_i32_call(
                        "mn_coll_literal",
                        &[types::I64, types::I64, types::I32],
                        &[field_addr, ptr, len],
                    )?;
                    self.negative_guard(status)?;
                }
                MirType::Record(_) => {
                    let sub = self.fb.ins().iadd_imm(src_addr, i64::from(off));
                    self.fill_record_node(field.ty, sub, field_addr)?;
                }
                // PLAN-1097 T-03b（D-1097-16）/ PLAN-1190: a nested container
                // or dynamic field is a reference to the field's node.
                MirType::List(_)
                | MirType::Variant(_)
                | MirType::Dyn
                | MirType::Object { .. } => {
                    let sub = self.fb.ins().iadd_imm(src_addr, i64::from(off));
                    let status = self.coll_i32_call(
                        "mn_coll_clone",
                        &[types::I64, types::I64],
                        &[field_addr, sub],
                    )?;
                    self.negative_guard_reason(status, 24)?;
                }
                other => {
                    return Err(format!(
                        "PLAN-1167 T-01b2: record field type {other:?} has no node bridge"
                    ))
                }
            }
            let index_v = self.fb.ins().iconst(types::I64, index as i64);
            let status = self.coll_i32_call(
                "mn_coll_record_put",
                &[types::I64, types::I64, types::I64],
                &[node, index_v, field_addr],
            )?;
            self.negative_guard(status)?;
        }
        // PLAN-1097 T-03c: the node now has its full arity — bind it to the
        // record's descriptor so the JSON runtime can name its fields.
        self.bind_node_type(node, 2, r.fields.len() as u32, ty, 31)?;
        Ok(())
    }

    /// PLAN-1097 T-03c: bind a fresh record/list node to its type descriptor
    /// (`mn_coll_type`, mode 1). RECORD and LIST nodes store cells in order;
    /// the descriptor is the only key the JSON runtime has to their names.
    fn bind_node_type(
        &mut self,
        bits: Value,
        kind: u32,
        arity: u32,
        ty: u32,
        reason: u32,
    ) -> Result<(), String> {
        let words = self.dyn_words(ty)?;
        let w: Vec<Value> = words
            .iter()
            .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
            .collect();
        // `(bits, kind: u32, arity: u32, a, b, c, d, mode: u32) -> i32`.
        let kind = self.fb.ins().iconst(types::I32, i64::from(kind));
        let arity = self.fb.ins().iconst(types::I32, i64::from(arity));
        let bind = self.fb.ins().iconst(types::I32, 1);
        let r = self.coll_i32_call(
            "mn_coll_type",
            &[
                types::I64,
                types::I32,
                types::I32,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I32,
            ],
            &[bits, kind, arity, w[0], w[1], w[2], w[3], bind],
        )?;
        self.negative_guard_reason(r, reason)?;
        Ok(())
    }

    /// PLAN-1097 T-03c: the read-only JSON statics of this module and the
    /// table's length: `(words address, type table address, table length)`.
    fn json_statics(&mut self) -> Result<(Value, Value, Value), String> {
        let words = match self.json_words {
            Some(id) => id,
            None => {
                let bytes = crate::collections_layout::json_words(self.unit)
                    .map_err(|e| format!("json words: {e}"))?
                    .bytes();
                let id = self
                    .om
                    .declare_data("mn_json_words", Linkage::Local, false, false)
                    .map_err(|e| format!("declare json words: {e}"))?;
                let mut desc = cranelift_module::DataDescription::new();
                desc.define(bytes.into_boxed_slice());
                desc.set_align(8);
                self.om
                    .define_data(id, &desc)
                    .map_err(|e| format!("define json words: {e}"))?;
                self.json_words = Some(id);
                id
            }
        };
        let (table, table_len) = match self.json_table {
            Some((id, len)) => (id, len),
            None => {
                let bytes = crate::collections_layout::json_type_table(self.unit)
                    .map_err(|e| format!("json type table: {e}"))?;
                let len = bytes.len();
                let id = self
                    .om
                    .declare_data("mn_json_table", Linkage::Local, false, false)
                    .map_err(|e| format!("declare json type table: {e}"))?;
                let mut desc = cranelift_module::DataDescription::new();
                desc.define(bytes.into_boxed_slice());
                desc.set_align(8);
                self.om
                    .define_data(id, &desc)
                    .map_err(|e| format!("define json type table: {e}"))?;
                self.json_table = Some((id, len));
                (id, len)
            }
        };
        let words_in_func = self.om.declare_data_in_func(words, self.fb.func);
        let words_addr = self.fb.ins().symbol_value(types::I64, words_in_func);
        let table_in_func = self.om.declare_data_in_func(table, self.fb.func);
        let table_addr = self.fb.ins().symbol_value(types::I64, table_in_func);
        let table_len = self.fb.ins().iconst(types::I32, table_len as i64);
        Ok((words_addr, table_addr, table_len))
    }

    /// PLAN-1097 T-03c: `json.parse(text) -> Dyn`.
    fn emit_json_parse(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let text = args
            .first()
            .copied()
            .ok_or_else(|| "json.parse needs text".to_string())?;
        let (ptr, len) = (self.use_ptr(text)?, self.use_len(text)?);
        let (words, _, _) = self.json_statics()?;
        let out = self.agg_addr(dst)?;
        let r = self.coll_i32_call(
            "mn_json_parse",
            &[types::I64, types::I32, types::I64, types::I64],
            &[ptr, len, out, words],
        )?;
        self.negative_guard_reason(r, 32)
    }

    /// PLAN-1097 T-03c: `json.stringify(value) -> str`. The runtime sizes
    /// and allocates the output; on a negative status the destination slot
    /// is never written.
    fn emit_json_stringify(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let value = args
            .first()
            .copied()
            .ok_or_else(|| "json.stringify needs a value".to_string())?;
        let bits = self.list_bits(value)?;
        let (words, table, table_len) = self.json_statics()?;
        let ptr_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            8,
            3,
        ));
        let len_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            4,
            2,
        ));
        let ptr_addr = self.fb.ins().stack_addr(types::I64, ptr_slot, 0);
        let len_addr = self.fb.ins().stack_addr(types::I64, len_slot, 0);
        let r = self.coll_i32_call(
            "mn_json_stringify",
            &[
                types::I64,
                types::I64,
                types::I32,
                types::I64,
                types::I64,
                types::I64,
            ],
            &[bits, table, table_len, ptr_addr, len_addr, words],
        )?;
        self.negative_guard_reason(r, 33)?;
        let ptr = self.fb.ins().load(types::I64, MemFlags::new(), ptr_addr, 0);
        let len = self.fb.ins().load(types::I32, MemFlags::new(), len_addr, 0);
        self.def_pair(dst, ptr, len)
    }

    /// PLAN-1190 (W2 041 dock-layout): `json.object_i32(raw, key, fallback)`
    /// parses the raw JSON text and answers one integer field (fallback when
    /// the text/key/value is absent or of another kind).
    fn emit_json_object_i32(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let [raw, key, fallback] = args else {
            return Err("json.object_i32 needs (raw, key, fallback)".to_string());
        };
        let (rptr, rlen) = (self.use_ptr(*raw)?, self.use_len(*raw)?);
        let (kptr, klen) = (self.use_ptr(*key)?, self.use_len(*key)?);
        let fb = self.fb.use_var(self.v_scalar(*fallback)?);
        let (words, _, _) = self.json_statics()?;
        let r = self.coll_i32_call(
            "mn_json_object_i32",
            &[types::I64, types::I32, types::I64, types::I32, types::I32, types::I64],
            &[rptr, rlen, kptr, klen, fb, words],
        )?;
        self.def_scalar(dst, r)
    }

    /// PLAN-1190 (W2 041 dock-layout): `json.object_text(raw, key, fallback)`
    /// — the text field materialized as one owned `Str` (fallback text when
    /// absent), sized by the runtime like `json.stringify`.
    fn emit_json_object_text(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let [raw, key, fallback] = args else {
            return Err("json.object_text needs (raw, key, fallback)".to_string());
        };
        let (rptr, rlen) = (self.use_ptr(*raw)?, self.use_len(*raw)?);
        let (kptr, klen) = (self.use_ptr(*key)?, self.use_len(*key)?);
        let (fbptr, fblen) = (self.use_ptr(*fallback)?, self.use_len(*fallback)?);
        let (words, _, _) = self.json_statics()?;
        let ptr_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            8,
            3,
        ));
        let len_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            4,
            2,
        ));
        let ptr_addr = self.fb.ins().stack_addr(types::I64, ptr_slot, 0);
        let len_addr = self.fb.ins().stack_addr(types::I64, len_slot, 0);
        let r = self.coll_i32_call(
            "mn_json_object_text",
            &[
                types::I64,
                types::I32,
                types::I64,
                types::I32,
                types::I64,
                types::I32,
                types::I64,
                types::I64,
                types::I64,
            ],
            &[rptr, rlen, kptr, klen, fbptr, fblen, ptr_addr, len_addr, words],
        )?;
        self.negative_guard_reason(r, 35)?;
        let ptr = self.fb.ins().load(types::I64, MemFlags::new(), ptr_addr, 0);
        let len = self.fb.ins().load(types::I32, MemFlags::new(), len_addr, 0);
        self.def_pair(dst, ptr, len)
    }

    /// PLAN-1097 T-03c: `json.has_key(value, key) -> bool`. The key is a
    /// dynamic text when the resolver boxed it (a literal) and a plain
    /// borrowed text when it is a parameter; the latter is boxed here for
    /// the call and the temporary is released after it.
    fn emit_json_has_key(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let [value, key] = args else {
            return Err("json.has_key needs a value and a key".to_string());
        };
        let bits = self.list_bits(*value)?;
        let key_ty = self.slot_ty(*key);
        let (key_bits, temporary) = match self.mir_type(key_ty)? {
            MirType::Dyn => (self.list_bits(*key)?, None),
            MirType::Str | MirType::StrView => {
                let text = self.scratch_cell();
                let text_addr = self.fb.ins().stack_addr(types::I64, text, 0);
                let (ptr, len) = (self.use_ptr(*key)?, self.use_len(*key)?);
                let r = self.coll_i32_call(
                    "mn_coll_literal",
                    &[types::I64, types::I64, types::I32],
                    &[text_addr, ptr, len],
                )?;
                self.negative_guard(r)?;
                let packed = self.scratch_cell();
                let packed_addr = self.fb.ins().stack_addr(types::I64, packed, 0);
                self.pack_dynamic(packed_addr, text_addr, key_ty)?;
                // `mn_coll_literal` left the scratch owning the text node;
                // the packed value holds the only reference it needs. The
                // drop returns nothing (the same declaration the sweep uses).
                let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                self.fb.ins().call(drop, &[text_addr]);
                let bits = self
                    .fb
                    .ins()
                    .load(types::I64, MemFlags::new(), packed_addr, 0);
                (bits, Some(packed_addr))
            }
            other => {
                return Err(format!(
                    "PLAN-1097 T-03c: json.has_key key type {other:?} is not text"
                ))
            }
        };
        // PLAN-1190 (041 dock-layout): the runtime parses a JSON text operand
        // (the VM dialect's `has_key(stringify(obj), key)`), so it needs the
        // one shared JsonWords descriptor.
        let (words, _, _) = self.json_statics()?;
        let r = self.coll_i32_call(
            "mn_json_has_key",
            &[types::I64, types::I64, types::I64],
            &[bits, key_bits, words],
        )?;
        self.negative_guard_reason(r, 34)?;
        if let Some(packed_addr) = temporary {
            let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
            self.fb.ins().call(drop, &[packed_addr]);
        }
        let zero = self.fb.ins().iconst(types::I32, 0);
        let truth = self.icmp_bool(IntCC::NotEqual, r, zero);
        self.def_scalar(dst, truth)
    }

    /// PLAN-1097 T-03c: box the cell at `src` into a dynamic node at `dst`
    /// under the words of type `ty` (the shape `DynPack` lowers to).
    fn pack_dynamic(&mut self, dst: Value, src: Value, ty: u32) -> Result<(), String> {
        let words = self.dyn_words(ty)?;
        let w: Vec<Value> = words
            .iter()
            .map(|word| self.fb.ins().iconst(types::I64, *word as i64))
            .collect();
        let r = self.coll_i32_call(
            "mn_coll_dyn_pack",
            &[
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
            ],
            &[dst, src, w[0], w[1], w[2], w[3]],
        )?;
        self.negative_guard_reason(r, 18)
    }

    /// PLAN-1097 T-03c: `json.number_f32(value) -> f32`.
    fn emit_json_number_f32(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let value = args
            .first()
            .copied()
            .ok_or_else(|| "json.number_f32 needs a value".to_string())?;
        let bits = self.list_bits(value)?;
        let (words, _, _) = self.json_statics()?;
        let out = self.fb.create_sized_stack_slot(StackSlotData::new(
            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
            4,
            2,
        ));
        let out_addr = self.fb.ins().stack_addr(types::I64, out, 0);
        let r = self.coll_i32_call(
            "mn_json_number_f32",
            &[types::I64, types::I64, types::I64],
            &[bits, out_addr, words],
        )?;
        self.negative_guard_reason(r, 35)?;
        // The result is an `f32` on its wide carrier, not a bool/int scalar
        // (PLAN-1172: the arm had never been reached by a real page).
        let v = self.fb.ins().load(types::I32, MemFlags::new(), out_addr, 0);
        self.def_wide(dst, v)
    }

    /// PLAN-1190 (T-04b): bit-exact IEEE-754 `f64::round` (ties away from zero,
    /// preserves `-0.0`, `±inf`, `NaN`) for `auto.math.round.v1 (f64) -> f64`.
    fn emit_math_round(&mut self, dst: u32, args: &[u32]) -> Result<(), String> {
        let value = args
            .first()
            .copied()
            .ok_or_else(|| "auto.math.round.v1 needs an f64 argument".to_string())?;
        let raw = self.fb.use_var(self.v_wide(value)?);
        let x = self.fb.ins().bitcast(types::F64, MemFlags::new(), raw);
        let abs_x = self.fb.ins().fabs(x);
        let limit = self.fb.ins().f64const(4503599627370496.0_f64); // 2^52
        let passthrough = self.fb.ins().fcmp(
            cranelift_codegen::ir::condcodes::FloatCC::UnorderedOrGreaterThanOrEqual,
            abs_x,
            limit,
        );
        // 0.5 - 2^-54: exact IEEE-754 threshold so `trunc(x + copysign(c, x))`
        // rounds half away from zero and preserves `-0.0` for `(-0.5, -0.0]`.
        let half_minus_ulp = self.fb.ins().f64const(f64::from_bits(0x3fdfffffffffffff));
        let delta = self.fb.ins().fcopysign(half_minus_ulp, x);
        let shifted = self.fb.ins().fadd(x, delta);
        // Baseline x86-64 SSE2 truncation (`cvttsd2si` + `cvtsi2sd`, zero
        // libcalls): safe because `passthrough` guards `|x| >= 2^52 || NaN`,
        // so `|shifted| <= 2^52` is always strictly inside `i64`. Re-apply
        // `x`'s sign bit so `(-0.5, -0.0]` produces `-0.0`.
        let trunc_i = self.fb.ins().fcvt_to_sint_sat(types::I64, shifted);
        let trunc_f = self.fb.ins().fcvt_from_sint(types::F64, trunc_i);
        let rounded = self.fb.ins().fcopysign(trunc_f, x);
        let result = self.fb.ins().select(passthrough, x, rounded);
        let out_bits = self.fb.ins().bitcast(types::I64, MemFlags::new(), result);
        self.def_wide(dst, out_bits)
    }

    /// The packed type-identity words of `ty` (the collections descriptor).
    fn dyn_words(&mut self, ty: u32) -> Result<[u64; 4], String> {
        if self.type_descriptors.is_none() {
            let descs = crate::collections_layout::descriptors(self.unit)
                .map_err(|e| format!("type descriptors: {e}"))?;
            self.type_descriptors = Some(descs);
        }
        let descs = self.type_descriptors.as_ref().expect("descriptors");
        descs
            .get(ty as usize)
            .map(|d| d.words())
            .ok_or_else(|| format!("no type descriptor for {ty}"))
    }

    /// Emit at most one local helper per `.obj` that projects any boxed declared
    /// `Record` in `self.unit.types` into a dynamic `Object<Dyn>` on the
    /// `DynTake(..., Object)` fallback path (PLAN-1190 W2 026).
    fn ensure_dyn_record_to_object(&mut self, val_ty: u32) -> Result<Option<FuncRef>, String> {
        if let Some(&fref) = self.dyn_rec_to_obj.get(&val_ty) {
            return Ok(Some(fref));
        }
        if !matches!(self.mir_type(val_ty), Ok(MirType::Dyn)) {
            return Ok(None);
        }
        let val_words = self.dyn_words(val_ty)?;
        let mut eligible: Vec<(u32, [u64; 4], Vec<(String, Option<[u64; 4]>)>)> = Vec::new();
        for (ti, t) in self.unit.types.iter().enumerate() {
            let MirType::Record(rec_ref) = t else {
                continue;
            };
            let ti_u32 = ti as u32;
            let Ok(rec_words) = self.dyn_words(ti_u32) else {
                continue;
            };
            let mut fields = Vec::with_capacity(rec_ref.fields.len());
            let mut all_ok = true;
            for f in &rec_ref.fields {
                if matches!(self.mir_type(f.ty), Ok(MirType::Dyn)) {
                    fields.push((f.name.clone(), None));
                } else if let Ok(fw) = self.dyn_words(f.ty) {
                    fields.push((f.name.clone(), Some(fw)));
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                eligible.push((ti_u32, rec_words, fields));
            }
        }
        if eligible.is_empty() {
            return Ok(None);
        }

        let helper_name = format!("mn8_dyn_rec_to_obj_{val_ty}");
        if let Some(cranelift_module::FuncOrDataId::Func(helper_id)) =
            self.om.get_name(&helper_name)
        {
            let fref = self.om.declare_func_in_func(helper_id, self.fb.func);
            self.dyn_rec_to_obj.insert(val_ty, fref);
            return Ok(Some(fref));
        }
        let helper_sig = Signature {
            call_conv: self.conv,
            params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
            returns: vec![AbiParam::new(types::I32)],
        };
        let helper_id = self
            .om
            .declare_function(&helper_name, Linkage::Local, &helper_sig)
            .map_err(|e| format!("declare {helper_name}: {e}"))?;

        let decl_rt = |om: &mut cranelift_object::ObjectModule,
                       func: &mut cranelift_codegen::ir::Function,
                       conv: cranelift_codegen::isa::CallConv,
                       name: &str,
                       params: &[cranelift_codegen::ir::Type],
                       ret: Option<cranelift_codegen::ir::Type>|
         -> Result<FuncRef, String> {
            let sig = Signature {
                call_conv: conv,
                params: params.iter().copied().map(AbiParam::new).collect(),
                returns: ret.into_iter().map(AbiParam::new).collect(),
            };
            let id = om
                .declare_function(name, Linkage::Import, &sig)
                .map_err(|e| format!("declare {name}: {e}"))?;
            Ok(om.declare_func_in_func(id, func))
        };

        let mut ctx = self.om.make_context();
        ctx.func.signature = helper_sig;
        let mut fb_ctx = FunctionBuilderContext::new();
        {
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let fn_dyn_take = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_dyn_take",
                &[
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                ],
                Some(types::I32),
            )?;
            let fn_obj_new = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_object_new",
                &[types::I64],
                Some(types::I32),
            )?;
            let fn_field_get = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_field_get",
                &[types::I64, types::I64, types::I64],
                Some(types::I32),
            )?;
            let fn_dyn_pack = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_dyn_pack",
                &[
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                ],
                Some(types::I32),
            )?;
            let fn_literal = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_literal",
                &[types::I64, types::I64, types::I32],
                Some(types::I32),
            )?;
            let fn_obj_set = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_object_set",
                &[
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                ],
                Some(types::I32),
            )?;
            let fn_drop = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_drop",
                &[types::I64],
                None,
            )?;

            let cell_slot = |fb: &mut FunctionBuilder| {
                fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    16,
                    3,
                ))
            };
            let rec_slot = cell_slot(&mut fb);
            let fld_slot = cell_slot(&mut fb);
            let pack_slot = cell_slot(&mut fb);
            let key_slot = cell_slot(&mut fb);

            let entry = fb.create_block();
            fb.append_block_params_for_function_params(entry);
            fb.switch_to_block(entry);
            fb.seal_block(entry);
            let dst_cell = fb.block_params(entry)[0];
            let bits = fb.block_params(entry)[1];

            let zero32 = fb.ins().iconst(types::I32, 0);
            let key_tag = fb.ins().iconst(types::I64, 1);
            let init_flag = fb.ins().iconst(types::I64, 1);
            let vw: [Value; 4] = [
                fb.ins().iconst(types::I64, val_words[0] as i64),
                fb.ins().iconst(types::I64, val_words[1] as i64),
                fb.ins().iconst(types::I64, val_words[2] as i64),
                fb.ins().iconst(types::I64, val_words[3] as i64),
            ];
            let rec_addr = fb.ins().stack_addr(types::I64, rec_slot, 0);
            let fld_addr = fb.ins().stack_addr(types::I64, fld_slot, 0);
            let pack_addr = fb.ins().stack_addr(types::I64, pack_slot, 0);
            let key_addr = fb.ins().stack_addr(types::I64, key_slot, 0);

            let fail_ret = fb.create_block();
            fb.append_block_param(fail_ret, types::I32);

            let check_neg = |fb: &mut FunctionBuilder, status: Value| {
                let neg = fb.ins().icmp(IntCC::SignedLessThan, status, zero32);
                let cont = fb.create_block();
                fb.ins().brif(neg, fail_ret, &[status.into()], cont, &[]);
                fb.switch_to_block(cont);
                fb.seal_block(cont);
            };

            let mut cur_try = fb.create_block();
            fb.ins().jump(cur_try, &[]);
            fb.seal_block(cur_try);

            for (rec_ty_idx, rec_words, fields) in eligible {
                fb.switch_to_block(cur_try);
                let rw = [
                    fb.ins().iconst(types::I64, rec_words[0] as i64),
                    fb.ins().iconst(types::I64, rec_words[1] as i64),
                    fb.ins().iconst(types::I64, rec_words[2] as i64),
                    fb.ins().iconst(types::I64, rec_words[3] as i64),
                ];
                let c_take = fb
                    .ins()
                    .call(fn_dyn_take, &[rec_addr, bits, rw[0], rw[1], rw[2], rw[3]]);
                let r_rec = fb.inst_results(c_take)[0];
                let matched = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r_rec, zero32);
                let hit_blk = fb.create_block();
                let next_blk = fb.create_block();
                fb.ins().brif(matched, hit_blk, &[], next_blk, &[]);
                fb.seal_block(hit_blk);
                fb.seal_block(next_blk);

                fb.switch_to_block(hit_blk);
                let rec_bits = fb.ins().load(types::I64, MemFlags::new(), rec_addr, 0);
                let c_obj = fb.ins().call(fn_obj_new, &[dst_cell]);
                let r_obj = fb.inst_results(c_obj)[0];
                check_neg(&mut fb, r_obj);
                let obj_bits = fb.ins().load(types::I64, MemFlags::new(), dst_cell, 0);

                for (fi, (fname, fw_opt)) in fields.iter().enumerate() {
                    let fi_v = fb.ins().iconst(types::I64, fi as i64);
                    let c_get = fb.ins().call(fn_field_get, &[fld_addr, rec_bits, fi_v]);
                    let r_get = fb.inst_results(c_get)[0];
                    check_neg(&mut fb, r_get);

                    let val_addr = if let Some(fw) = fw_opt {
                        let fwv = [
                            fb.ins().iconst(types::I64, fw[0] as i64),
                            fb.ins().iconst(types::I64, fw[1] as i64),
                            fb.ins().iconst(types::I64, fw[2] as i64),
                            fb.ins().iconst(types::I64, fw[3] as i64),
                        ];
                        let c_pack = fb.ins().call(
                            fn_dyn_pack,
                            &[pack_addr, fld_addr, fwv[0], fwv[1], fwv[2], fwv[3]],
                        );
                        let r_pack = fb.inst_results(c_pack)[0];
                        fb.ins().call(fn_drop, &[fld_addr]);
                        check_neg(&mut fb, r_pack);
                        pack_addr
                    } else {
                        fld_addr
                    };

                    let sym_name = format!("mn8_recfld_{rec_ty_idx}_{fi}");
                    let data_id = match self.om.get_name(&sym_name) {
                        Some(cranelift_module::FuncOrDataId::Data(id)) => id,
                        _ => {
                            let id = self
                                .om
                                .declare_data(&sym_name, Linkage::Local, false, false)
                                .map_err(|e| format!("declare field {sym_name}: {e}"))?;
                            let mut desc = cranelift_module::DataDescription::new();
                            desc.define(fname.as_bytes().to_vec().into_boxed_slice());
                            desc.set_align(1);
                            self.om
                                .define_data(id, &desc)
                                .map_err(|e| format!("define field {sym_name}: {e}"))?;
                            id
                        }
                    };
                    let gv = self.om.declare_data_in_func(data_id, fb.func);
                    let key_ptr = fb.ins().symbol_value(types::I64, gv);
                    let key_len = fb.ins().iconst(types::I32, fname.len() as i64);
                    let c_lit = fb.ins().call(fn_literal, &[key_addr, key_ptr, key_len]);
                    let r_lit = fb.inst_results(c_lit)[0];
                    if r_lit != zero32 {
                        let neg = fb.ins().icmp(IntCC::SignedLessThan, r_lit, zero32);
                        let cont = fb.create_block();
                        let cleanup = fb.create_block();
                        fb.ins().brif(neg, cleanup, &[], cont, &[]);
                        fb.seal_block(cleanup);
                        fb.seal_block(cont);
                        fb.switch_to_block(cleanup);
                        fb.ins().call(fn_drop, &[val_addr]);
                        fb.ins().jump(fail_ret, &[r_lit.into()]);
                        fb.switch_to_block(cont);
                    }

                    let c_set = fb.ins().call(
                        fn_obj_set,
                        &[
                            obj_bits, key_addr, key_tag, vw[0], vw[1], vw[2], vw[3], val_addr,
                            init_flag,
                        ],
                    );
                    let r_set = fb.inst_results(c_set)[0];
                    fb.ins().call(fn_drop, &[key_addr]);
                    fb.ins().call(fn_drop, &[val_addr]);
                    check_neg(&mut fb, r_set);
                }

                fb.ins().call(fn_drop, &[rec_addr]);
                fb.ins().return_(&[zero32]);
                cur_try = next_blk;
            }

            fb.switch_to_block(cur_try);
            let miss = fb.ins().iconst(types::I32, -19);
            fb.ins().return_(&[miss]);

            fb.switch_to_block(fail_ret);
            fb.seal_block(fail_ret);
            let err_code = fb.block_params(fail_ret)[0];
            fb.ins().call(fn_drop, &[rec_addr]);
            fb.ins().return_(&[err_code]);
            fb.finalize();
        }
        self.om
            .define_function(helper_id, &mut ctx)
            .map_err(|e| format!("define {helper_name}: {e:?}"))?;
        let fref = self.om.declare_func_in_func(helper_id, self.fb.func);
        self.dyn_rec_to_obj.insert(val_ty, fref);
        Ok(Some(fref))
    }

    /// Generate (once per module, cached per function) a local helper boxing
    /// concrete `List<E>` (e.g. `List<Str>`, `List<I32>`, `List<Object>`,
    /// `List<Record>`) into `List<Dyn>` on the `DynTake(..., List<Dyn>)`
    /// fallback path (PLAN-1217, matching AV `dyn_materialize_to`).
    fn ensure_dyn_list_to_dyn_list(
        &mut self,
        list_dyn_ty: u32,
    ) -> Result<Option<FuncRef>, String> {
        if let Some(&fref) = self.dyn_list_to_dyn_list.get(&list_dyn_ty) {
            return Ok(Some(fref));
        }
        let mut eligible: Vec<([u64; 4], [u64; 4])> = Vec::new();
        let mut seen_list_words = std::collections::BTreeSet::new();
        let jw = crate::collections_layout::json_words(&self.unit)
            .map_err(|e| format!("dyn_list_to_dyn_list json_words: {e}"))?;
        for ew in [
            jw.text,
            jw.int,
            jw.boolean,
            jw.float32,
            jw.float,
            crate::collections_layout::i64_words(),
            jw.object,
            jw.list,
        ] {
            let lw = crate::collections_layout::list_words(ew);
            if seen_list_words.insert(lw) {
                eligible.push((lw, ew));
            }
        }
        for (ti, t) in self.unit.types.iter().enumerate() {
            let MirType::List(list_ref) = t else {
                continue;
            };
            if matches!(self.mir_type(list_ref.elem), Ok(MirType::Dyn)) {
                continue;
            }
            let Ok(lw) = self.dyn_words(ti as u32) else {
                continue;
            };
            let Ok(ew) = self.dyn_words(list_ref.elem) else {
                continue;
            };
            if seen_list_words.insert(lw) {
                eligible.push((lw, ew));
            }
        }
        if eligible.is_empty() {
            return Ok(None);
        }

        let helper_name = format!("mn8_dyn_list_to_dyn_list_{list_dyn_ty}");
        if let Some(cranelift_module::FuncOrDataId::Func(helper_id)) =
            self.om.get_name(&helper_name)
        {
            let fref = self.om.declare_func_in_func(helper_id, self.fb.func);
            self.dyn_list_to_dyn_list.insert(list_dyn_ty, fref);
            return Ok(Some(fref));
        }
        let helper_sig = Signature {
            call_conv: self.conv,
            params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
            returns: vec![AbiParam::new(types::I32)],
        };
        let helper_id = self
            .om
            .declare_function(&helper_name, Linkage::Local, &helper_sig)
            .map_err(|e| format!("declare {helper_name}: {e}"))?;

        let decl_rt = |om: &mut cranelift_object::ObjectModule,
                       func: &mut cranelift_codegen::ir::Function,
                       conv: cranelift_codegen::isa::CallConv,
                       name: &str,
                       params: &[cranelift_codegen::ir::Type],
                       ret: Option<cranelift_codegen::ir::Type>|
         -> Result<FuncRef, String> {
            let sig = Signature {
                call_conv: conv,
                params: params.iter().copied().map(AbiParam::new).collect(),
                returns: ret.into_iter().map(AbiParam::new).collect(),
            };
            let id = om
                .declare_function(name, Linkage::Import, &sig)
                .map_err(|e| format!("declare {name}: {e}"))?;
            Ok(om.declare_func_in_func(id, func))
        };

        let mut ctx = self.om.make_context();
        ctx.func.signature = helper_sig;
        let mut fb_ctx = FunctionBuilderContext::new();
        {
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let fn_dyn_take = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_dyn_take",
                &[
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                ],
                Some(types::I32),
            )?;
            let fn_list_len = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_list_len",
                &[types::I64],
                Some(types::I32),
            )?;
            let fn_list_new = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_list_new",
                &[types::I64, types::I64],
                Some(types::I32),
            )?;
            let fn_list_get = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_list_get",
                &[types::I64, types::I64, types::I32],
                Some(types::I32),
            )?;
            let fn_dyn_pack = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_dyn_pack",
                &[
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                    types::I64,
                ],
                Some(types::I32),
            )?;
            let fn_list_insert = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_list_insert",
                &[types::I64, types::I32, types::I64],
                Some(types::I32),
            )?;
            let fn_drop = decl_rt(
                self.om,
                fb.func,
                self.conv,
                "mn_coll_drop",
                &[types::I64],
                None,
            )?;

            let cell_slot = |fb: &mut FunctionBuilder| {
                fb.create_sized_stack_slot(StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    16,
                    3,
                ))
            };
            let src_slot = cell_slot(&mut fb);
            let item_slot = cell_slot(&mut fb);
            let pack_slot = cell_slot(&mut fb);

            let entry = fb.create_block();
            fb.append_block_params_for_function_params(entry);
            fb.switch_to_block(entry);
            fb.seal_block(entry);
            let dst_cell = fb.block_params(entry)[0];
            let bits = fb.block_params(entry)[1];

            let zero32 = fb.ins().iconst(types::I32, 0);
            let src_addr = fb.ins().stack_addr(types::I64, src_slot, 0);
            let item_addr = fb.ins().stack_addr(types::I64, item_slot, 0);
            let pack_addr = fb.ins().stack_addr(types::I64, pack_slot, 0);

            let fail_ret = fb.create_block();
            fb.append_block_param(fail_ret, types::I32);

            let check_neg = |fb: &mut FunctionBuilder, status: Value| {
                let neg = fb.ins().icmp(IntCC::SignedLessThan, status, zero32);
                let cont = fb.create_block();
                fb.ins().brif(neg, fail_ret, &[status.into()], cont, &[]);
                fb.switch_to_block(cont);
                fb.seal_block(cont);
            };

            let mut cur_try = fb.create_block();
            fb.ins().jump(cur_try, &[]);
            fb.seal_block(cur_try);

            for (lw, ew) in eligible {
                fb.switch_to_block(cur_try);
                let lwv = [
                    fb.ins().iconst(types::I64, lw[0] as i64),
                    fb.ins().iconst(types::I64, lw[1] as i64),
                    fb.ins().iconst(types::I64, lw[2] as i64),
                    fb.ins().iconst(types::I64, lw[3] as i64),
                ];
                let c_take = fb
                    .ins()
                    .call(fn_dyn_take, &[src_addr, bits, lwv[0], lwv[1], lwv[2], lwv[3]]);
                let r_src = fb.inst_results(c_take)[0];
                let matched = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, r_src, zero32);
                let hit_blk = fb.create_block();
                let next_blk = fb.create_block();
                fb.ins().brif(matched, hit_blk, &[], next_blk, &[]);
                fb.seal_block(hit_blk);
                fb.seal_block(next_blk);

                fb.switch_to_block(hit_blk);
                let src_bits = fb.ins().load(types::I64, MemFlags::new(), src_addr, 0);
                let c_len = fb.ins().call(fn_list_len, &[src_bits]);
                let len = fb.inst_results(c_len)[0];
                check_neg(&mut fb, len);
                let cap = fb.ins().sextend(types::I64, len);
                let c_new = fb.ins().call(fn_list_new, &[dst_cell, cap]);
                let r_new = fb.inst_results(c_new)[0];
                check_neg(&mut fb, r_new);
                let dst_bits = fb.ins().load(types::I64, MemFlags::new(), dst_cell, 0);

                let idx_var = fb.declare_var(types::I32);
                fb.def_var(idx_var, zero32);
                let loop_hdr = fb.create_block();
                let loop_body = fb.create_block();
                let loop_done = fb.create_block();
                fb.ins().jump(loop_hdr, &[]);

                fb.switch_to_block(loop_hdr);
                let cur_i = fb.use_var(idx_var);
                let has_more = fb.ins().icmp(IntCC::SignedLessThan, cur_i, len);
                fb.ins().brif(has_more, loop_body, &[], loop_done, &[]);
                fb.seal_block(loop_body);
                fb.seal_block(loop_done);

                fb.switch_to_block(loop_body);
                let c_get = fb.ins().call(fn_list_get, &[item_addr, src_bits, cur_i]);
                let r_get = fb.inst_results(c_get)[0];
                check_neg(&mut fb, r_get);
                let ewv = [
                    fb.ins().iconst(types::I64, ew[0] as i64),
                    fb.ins().iconst(types::I64, ew[1] as i64),
                    fb.ins().iconst(types::I64, ew[2] as i64),
                    fb.ins().iconst(types::I64, ew[3] as i64),
                ];
                let c_pack = fb.ins().call(
                    fn_dyn_pack,
                    &[pack_addr, item_addr, ewv[0], ewv[1], ewv[2], ewv[3]],
                );
                let r_pack = fb.inst_results(c_pack)[0];
                fb.ins().call(fn_drop, &[item_addr]);
                check_neg(&mut fb, r_pack);
                let c_ins = fb.ins().call(fn_list_insert, &[dst_bits, cur_i, pack_addr]);
                let r_ins = fb.inst_results(c_ins)[0];
                fb.ins().call(fn_drop, &[pack_addr]);
                check_neg(&mut fb, r_ins);
                let next_i = fb.ins().iadd_imm(cur_i, 1);
                fb.def_var(idx_var, next_i);
                fb.ins().jump(loop_hdr, &[]);
                fb.seal_block(loop_hdr);

                fb.switch_to_block(loop_done);
                fb.ins().call(fn_drop, &[src_addr]);
                fb.ins().return_(&[zero32]);
                cur_try = next_blk;
            }

            fb.switch_to_block(cur_try);
            let miss = fb.ins().iconst(types::I32, -30);
            fb.ins().return_(&[miss]);

            fb.switch_to_block(fail_ret);
            fb.seal_block(fail_ret);
            let err_code = fb.block_params(fail_ret)[0];
            fb.ins().call(fn_drop, &[src_addr]);
            fb.ins().return_(&[err_code]);
            fb.finalize();
        }
        self.om
            .define_function(helper_id, &mut ctx)
            .map_err(|e| format!("define {helper_name}: {e:?}"))?;
        let fref = self.om.declare_func_in_func(helper_id, self.fb.func);
        self.dyn_list_to_dyn_list.insert(list_dyn_ty, fref);
        Ok(Some(fref))
    }

    /// A list index slot as the runtime's `i32`.
    fn index_i32(&mut self, slot: u32) -> Result<Value, String> {
        let v = self.v_num(slot)?;
        Ok(if self.fb.func.dfg.value_type(v) == types::I64 {
            self.fb.ins().ireduce(types::I32, v)
        } else {
            v
        })
    }

    /// Land one element Cell (as `mn_coll_place_get`/`list_get` produced it)
    /// into a destination slot: scalars read the bits word, `str` copies the
    /// text node's bytes into an owned buffer; record elements need the host
    /// value model (T-02b).
    fn def_element_from_cell(&mut self, dst: u32, cell: Value) -> Result<(), String> {
        match self.reps[dst as usize] {
            SlotRep::Scalar(_) | SlotRep::Wide(_) => {
                let bits = self.fb.ins().load(types::I64, MemFlags::new(), cell, 0);
                self.def_element(dst, bits)
            }
            SlotRep::Pair { .. } | SlotRep::PairSlot(_) => {
                let node = self.fb.ins().load(types::I64, MemFlags::new(), cell, 0);
                const SCRATCH: u32 = 4096;
                let ss =
                    self.fb
                        .create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            SCRATCH,
                            3,
                        ));
                let buf = self.fb.ins().stack_addr(types::I64, ss, 0);
                let cap = self.fb.ins().iconst(types::I32, i64::from(SCRATCH));
                let len = self.coll_i32_call(
                    "mn_coll_str_copy",
                    &[types::I64, types::I32, types::I64],
                    &[buf, cap, node],
                )?;
                let zero = self.fb.ins().iconst(types::I32, 0);
                let bad = self.fb.ins().icmp(IntCC::SignedLessThan, len, zero);
                let fail = self.ensure_status_fail_block();
                let owned = self.fb.create_block();
                self.fb.append_block_param(owned, types::I32);
                let minus_one = self.fb.ins().iconst(types::I32, -1);
                self.fb
                    .ins()
                    .brif(bad, fail, &[minus_one.into()], owned, &[len.into()]);
                self.fb.switch_to_block(owned);
                self.fb.seal_block(owned);
                let len = self.fb.block_params(owned)[0];
                let (p, l) =
                    self.abic_call("ac_rt_own_from_lit", &[types::I64, types::I32], &[buf, len])?;
                self.negative_guard(l)?;
                self.drop_cell(cell)?;
                self.replace_owned_text(dst, p, l)?;
                Ok(())
            }
            SlotRep::Agg { .. } => {
                // PLAN-1177: a TYPED record destination unpacks the record
                // node field by field (owned text cloned, scalars copied,
                // nested records/lists followed). Copying the Cell image
                // into a record slot was the pre-1177 behavior and only
                // suits list/Dyn destinations.
                let ty = self.slot_ty(dst);
                if matches!(self.mir_type(ty)?, MirType::Record(_)) {
                    let to = self.agg_addr(dst)?;
                    let bits = self.fb.ins().load(types::I64, MemFlags::new(), cell, 0);
                    self.def_record_node(to, bits, ty)?;
                    self.drop_cell(cell)?;
                    return Ok(());
                }
                // An element read hands us an owned cell. Loop iterations
                // reuse the same destination slot. Commit the new owner and
                // release the previous element before the next iteration.
                // A bare cell copy leaks every element except the final one.
                let to = self.agg_addr(dst)?;
                let status = self.coll_i32_call(
                    "mn_coll_move",
                    &[types::I64, types::I64],
                    &[to, cell],
                )?;
                self.negative_guard(status)?;
                Ok(())
            }
            _ => Err("PLAN-1167 T-02b: record list elements need the host value model".to_string()),
        }
    }

    /// PLAN-1177: materialize a RECORD node's fields into the record buffer at
    /// `dst_addr`. Each field is one `mn_coll_field_get` (a retained Cell);
    /// owned text is copied out (`mn_coll_str_copy` + `ac_rt_own_from_lit`),
    /// scalars are copied, nested records recurse on the field's node bits and
    /// nested lists clone their reference. Every field Cell is released after
    /// the extraction (the node keeps its own reference).
    fn def_record_node(&mut self, dst_addr: Value, bits: Value, ty: u32) -> Result<(), String> {
        let r = match self.mir_type(ty)? {
            MirType::Record(r) => r.clone(),
            _ => return Err(format!("record element type {ty} is not a record")),
        };
        for (index, field) in r.fields.iter().enumerate() {
            let off = self.path_offset_of(ty, &[index as u16])? as i32;
            let field_cell = self.scratch_cell();
            let field_addr = self.fb.ins().stack_addr(types::I64, field_cell, 0);
            let at = self.fb.ins().iconst(types::I64, index as i64);
            let status = self.coll_i32_call(
                "mn_coll_field_get",
                &[types::I64, types::I64, types::I64],
                &[field_addr, bits, at],
            )?;
            self.negative_guard(status)?;
            match self.mir_type(field.ty)?.clone() {
                MirType::I32
                | MirType::Bool
                | MirType::Char
                | MirType::I8
                | MirType::U8
                | MirType::U32
                | MirType::F32 => {
                    let w = self.fb.ins().load(types::I32, MemFlags::new(), field_addr, 0);
                    self.fb.ins().store(MemFlags::trusted(), w, dst_addr, off);
                }
                MirType::I64 | MirType::U64 | MirType::F64 => {
                    let w = self.fb.ins().load(types::I64, MemFlags::new(), field_addr, 0);
                    self.fb.ins().store(MemFlags::trusted(), w, dst_addr, off);
                }
                MirType::Str | MirType::StrView => {
                    let node = self.fb.ins().load(types::I64, MemFlags::new(), field_addr, 0);
                    const SCRATCH: u32 = 4096;
                    let ss = self.fb.create_sized_stack_slot(
                        cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            SCRATCH,
                            3,
                        ),
                    );
                    let buf = self.fb.ins().stack_addr(types::I64, ss, 0);
                    let cap = self.fb.ins().iconst(types::I32, i64::from(SCRATCH));
                    let len = self.coll_i32_call(
                        "mn_coll_str_copy",
                        &[types::I64, types::I32, types::I64],
                        &[buf, cap, node],
                    )?;
                    self.negative_guard(len)?;
                    let (p, l) = self.abic_call(
                        "ac_rt_own_from_lit",
                        &[types::I64, types::I32],
                        &[buf, len],
                    )?;
                    self.negative_guard(l)?;
                    self.fb.ins().store(MemFlags::trusted(), p, dst_addr, off);
                    self.fb.ins().store(MemFlags::trusted(), l, dst_addr, off + 8);
                }
                MirType::Record(_) => {
                    let sub_bits = self.fb.ins().load(types::I64, MemFlags::new(), field_addr, 0);
                    let sub = self.fb.ins().iadd_imm(dst_addr, i64::from(off));
                    self.def_record_node(sub, sub_bits, field.ty)?;
                }
                MirType::List(_)
                | MirType::Variant(_)
                | MirType::Dyn
                | MirType::Object { .. } => {
                    let sub = self.fb.ins().iadd_imm(dst_addr, i64::from(off));
                    let r = self.coll_i32_call(
                        "mn_coll_clone",
                        &[types::I64, types::I64],
                        &[sub, field_addr],
                    )?;
                    self.negative_guard_reason(r, 24)?;
                }
                other => {
                    return Err(format!(
                        "record field {index} of {ty} has type {other:?} outside the record element read bridge"
                    ))
                }
            }
            self.drop_cell(field_addr)?;
        }
        Ok(())
    }

    /// Release one retained runtime Cell (scratch reads hand back `owned=1`).
    fn drop_cell(&mut self, addr: Value) -> Result<(), String> {
        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
        self.fb.ins().call(drop, &[addr]);
        Ok(())
    }

    /// Land a scalar element's `bits` word into its slot.
    fn def_element(&mut self, slot: u32, bits: Value) -> Result<(), String> {
        match self.reps[slot as usize] {
            SlotRep::Scalar(_) => {
                let w = self.fb.ins().ireduce(types::I32, bits);
                self.def_scalar(slot, w)
            }
            SlotRep::Wide(v) => {
                let current = self.fb.use_var(v);
                if self.fb.func.dfg.value_type(current) == types::I32 {
                    let w = self.fb.ins().ireduce(types::I32, bits);
                    self.fb.def_var(v, w);
                    Ok(())
                } else {
                    self.def_num(slot, bits)
                }
            }
            _ => Err(
                "PLAN-1167 T-01b2: str/record list elements need the owned-node bridge".to_string(),
            ),
        }
    }

    fn rt_i32_call(
        &mut self,
        sym: &'static str,
        params: &[types::Type],
        args: &[Value],
    ) -> Result<Value, String> {
        let r = self.rt_ref(sym, params, &[types::I32])?;
        let call = self.fb.ins().call(r, args);
        Ok(self.fb.inst_results(call)[0])
    }

    /// PLAN-1170 T-03: the link's language-error record accessor (`i64
    /// mn_lang_error()` — a static record on the generic route, the
    /// scheduler runtime's thread-local one on the scheduler route).
    fn lang_error_fn(&mut self) -> Result<FuncRef, String> {
        if let Some(r) = self.lang_error_ref {
            return Ok(r);
        }
        let sig = Signature {
            call_conv: self.conv,
            params: vec![],
            returns: vec![AbiParam::new(types::I64)],
        };
        let id = self
            .om
            .declare_function(crate::console::LANG_ERROR_SYMBOL, Linkage::Import, &sig)
            .map_err(|e| format!("declare {}: {e}", crate::console::LANG_ERROR_SYMBOL))?;
        let r = self.om.declare_func_in_func(id, self.fb.func);
        self.lang_error_ref = Some(r);
        Ok(r)
    }

    /// PLAN-1170 T-03: the record address (one accessor call per use — a
    /// cached SSA value must not cross blocks).
    fn lang_error_address(&mut self) -> Result<Value, String> {
        let r = self.lang_error_fn()?;
        let call = self.fb.ins().call(r, &[]);
        Ok(self.fb.inst_results(call)[0])
    }

    /// PLAN-1170 T-03: `bool` — is a language error pending?
    fn lang_error_set(&mut self) -> Result<Value, String> {
        let record = self.lang_error_address()?;
        let flag = self
            .fb
            .ins()
            .load(types::I32, MemFlags::trusted(), record, 0);
        let zero = self.fb.ins().iconst(types::I32, 0);
        Ok(self.icmp_bool(IntCC::NotEqual, flag, zero))
    }

    fn lang_sweep_return_block(&mut self) -> cranelift_codegen::ir::Block {
        if let Some(b) = self.lang_sweep_block {
            return b;
        }
        let b = self.fb.create_block();
        self.lang_sweep_block = Some(b);
        b
    }

    fn lang_zero_return_block(&mut self) -> cranelift_codegen::ir::Block {
        if let Some(b) = self.lang_zero_block {
            return b;
        }
        let b = self.fb.create_block();
        self.lang_zero_block = Some(b);
        b
    }

    /// PLAN-1170 T-03: make slot `slot` look moved-out — its buffer(s) die
    /// (null-safe) and its representation reads as zero (the entry-zeroing
    /// invariant every later read relies on).
    fn kill_slot(&mut self, slot: u32) -> Result<(), String> {
        match self.reps[slot as usize] {
            SlotRep::Scalar(_) => {
                let zero = self.fb.ins().iconst(types::I32, 0);
                self.def_scalar(slot, zero)
            }
            SlotRep::Wide(_) => {
                let zero = self.fb.ins().iconst(types::I64, 0);
                self.def_wide(slot, zero)
            }
            SlotRep::Pair { .. } | SlotRep::PairSlot(_) => {
                let p = self.use_ptr(slot)?;
                self.rt_free(p);
                self.zero_pair(slot)
            }
            SlotRep::Agg { .. } => {
                let ty = self.slot_ty(slot);
                let addr = self.agg_addr(slot)?;
                let flags = MemFlags::trusted();
                match self.mir_type(ty)?.clone() {
                    MirType::Record(_) => {
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        for p in self.paths_of(ty) {
                            let off = self.path_offset_of(ty, &p)? as i32;
                            let bp = self.fb.ins().load(types::I64, flags, addr, off);
                            self.rt_free(bp);
                            self.fb.ins().store(flags, zero, addr, off);
                        }
                        Ok(())
                    }
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        let drop = self.rt_ref("mn_coll_drop", &[types::I64], &[])?;
                        self.fb.ins().call(drop, &[addr]);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        self.fb.ins().store(flags, zero, addr, 0);
                        self.fb.ins().store(flags, zero, addr, 8);
                        Ok(())
                    }
                    _ => Ok(()),
                }
            }
            SlotRep::View(_) | SlotRep::Token => Ok(()),
        }
    }

    /// PLAN-1190: fill a guarded block's catch exit. The failing status
    /// becomes the handler's message (its named text; the previous buffer
    /// dies), the guarded result slot looks moved-out, and control takes the
    /// `Invoke`'s unwind edge. No sweep: the frame goes on.
    fn fill_catch_exit(&mut self, exit: CatchExit) -> Result<(), String> {
        let CatchExit {
            block,
            unwind,
            message,
            result,
        } = exit;
        self.fb.switch_to_block(block);
        self.fb.seal_block(block);
        let status = self.fb.block_params(block)[0];
        let (p, l) = self.status_text(status)?;
        self.replace_owned_text(message, p, l)?;
        if let Some(result) = result {
            self.kill_slot(result)?;
        }
        let unwind = self.blocks[unwind as usize];
        self.fb.ins().jump(unwind, &[]);
        Ok(())
    }

    /// PLAN-1190: an owned copy of a static text (one data object per name).
    fn static_text(&mut self, name: &'static str, bytes: &[u8]) -> Result<(Value, Value), String> {
        let id = match self.catch_msgs.iter().find(|(n, _)| *n == name) {
            Some((_, id)) => *id,
            None => {
                let symbol = format!("mn1190_msg_{name}");
                let id = self
                    .om
                    .declare_data(&symbol, Linkage::Local, false, false)
                    .map_err(|e| format!("declare {symbol}: {e}"))?;
                let mut desc = cranelift_module::DataDescription::new();
                desc.define(bytes.to_vec().into_boxed_slice());
                desc.set_align(1);
                self.om
                    .define_data(id, &desc)
                    .map_err(|e| format!("define {symbol}: {e}"))?;
                self.catch_msgs.push((name, id));
                id
            }
        };
        let gv = self.om.declare_data_in_func(id, self.fb.func);
        let ptr = self.fb.ins().symbol_value(types::I64, gv);
        let len = self.fb.ins().iconst(types::I32, bytes.len() as i64);
        self.abic_call("ac_rt_own_from_lit", &[types::I64, types::I32], &[ptr, len])
    }

    /// PLAN-1190: the handler message for a caught status — the status's
    /// name when it has one (`DivByZero`, `ac.host.deadline`, …), else
    /// `error`. (AV words the message at the failing site; the state lane
    /// carries only the status word.)
    fn status_text(&mut self, status: Value) -> Result<(Value, Value), String> {
        // Typed trap guards (`-1000 - reason`, PLAN-960 reasons 1..=6)
        // and the host-service words carry names; later guard families and
        // unnamed statuses answer the fallback.
        let mut named: Vec<(i32, &'static str)> = (1..=6)
            .filter_map(|reason| {
                crate::typed_entry::trap_label(reason)
                    .map(|label| (crate::config::STATUS_TRAP_BASE - reason as i32, label))
            })
            .collect();
        named.extend(
            (-1112..=-1101)
                .filter_map(|code| crate::acmod_state::status_name(code).map(|name| (code, name))),
        );
        if let Some(name) = crate::acmod_state::status_name(crate::config::STATUS_LANG_FAIL) {
            named.push((crate::config::STATUS_LANG_FAIL, name));
        }
        let done = self.fb.create_block();
        self.fb.append_block_param(done, types::I64);
        self.fb.append_block_param(done, types::I32);
        for (code, name) in named {
            let hit = self.fb.create_block();
            let next = self.fb.create_block();
            let eq = self.fb.ins().icmp_imm(IntCC::Equal, status, i64::from(code));
            self.fb.ins().brif(eq, hit, &[], next, &[]);
            self.fb.switch_to_block(hit);
            self.fb.seal_block(hit);
            let (p, l) = self.static_text(name, name.as_bytes())?;
            self.fb.ins().jump(done, &[p.into(), l.into()]);
            self.fb.switch_to_block(next);
            self.fb.seal_block(next);
        }
        let (p, l) = self.static_text("error", b"error")?;
        self.fb.ins().jump(done, &[p.into(), l.into()]);
        self.fb.switch_to_block(done);
        self.fb.seal_block(done);
        let params = self.fb.block_params(done);
        Ok((params[0], params[1]))
    }

    fn emit_term(&mut self, t: &Terminator) -> Result<(), String> {
        match t {
            Terminator::Jump { target } => {
                let b = self.blocks[*target as usize];
                self.fb.ins().jump(b, &[]);
            }
            Terminator::Branch { cond, then, else_ } if then == else_ => {
                // Both polarities reach the same block: a brif with
                // duplicated targets would declare the same predecessor
                // twice — an unconditional jump is semantically identical
                // (the cond read itself has no observable effect).
                let _ = cond;
                let b = self.blocks[*then as usize];
                self.fb.ins().jump(b, &[]);
            }
            Terminator::Branch { cond, then, else_ } => {
                let c = self.fb.use_var(self.v_scalar(*cond)?);
                let tb = self.blocks[*then as usize];
                let eb = self.blocks[*else_ as usize];
                self.fb.ins().brif(c, tb, &[], eb, &[]);
            }
            Terminator::Return { value } => {
                // PLAN-1170 T-03: a pending failure floats through this
                // return (the record stays set; the caller's `Invoke`
                // selects its unwind edge).
                if self.lang_err {
                    let set = self.lang_error_set()?;
                    let fail = self.lang_sweep_return_block();
                    let normal = self.fb.create_block();
                    self.fb.ins().brif(set, fail, &[], normal, &[]);
                    self.fb.seal_block(normal);
                    self.fb.switch_to_block(normal);
                }
                // All-exit cleanup BEFORE the result leaves (the result
                // slot is excluded — its responsibility transfers out).
                self.emit_exit_sweep(Some(*value))?;
                let ty = self.slot_ty(*value);
                match self.mir_type(ty)?.clone() {
                    MirType::I32 | MirType::Bool | MirType::Char => {
                        let v = self.fb.use_var(self.v_scalar(*value)?);
                        self.ret(&[v]);
                    }
                    // PLAN-891: a wide result returns on its carrier —
                    // the machine's own register width, bit-exact.
                    MirType::I64 | MirType::U64 | MirType::F64 => {
                        let v = self.fb.use_var(self.v_wide(*value)?);
                        self.ret(&[v]);
                    }
                    MirType::F32 => {
                        let v = self.fb.use_var(self.v_wide(*value)?);
                        self.ret(&[v]);
                    }
                    MirType::Str | MirType::StrView => {
                        let p = self.use_ptr(*value)?;
                        let l = self.use_len(*value)?;
                        self.ret(&[p, l]);
                    }
                    MirType::Record(_) => {
                        let out = self
                            .out_agg
                            .ok_or_else(|| "record result without an out slot".to_string())?;
                        let size = self.record_size_of(ty)?;
                        let src = self.agg_addr(*value)?;
                        self.copy_agg_bytes(out, src, size, ty);
                        self.ret(&[]);
                    }
                    // PLAN-1167 T-03 / PLAN-1174 / PLAN-1190: a container or
                    // dynamic result transfers an owned handle to the caller.
                    // If the local cell is owned (`owned != 0`), move it out
                    // and zero the cell; if it is a non-null borrowed handle
                    // (`owned == 0 && bits != 0`, e.g. returning a parameter),
                    // deep-clone it via `mn_coll_clone` so the caller adopts an
                    // independent owned node without double-freeing its argument.
                    MirType::List(_)
                    | MirType::Variant(_)
                    | MirType::Dyn
                    | MirType::Object { .. }
                    | MirType::ExternHandle(_)
                    | MirType::Closure(_) => {
                        let addr = self.agg_addr(*value)?;
                        let flags = MemFlags::new();
                        let bits = self.fb.ins().load(types::I64, flags, addr, 0);
                        let owned = self.fb.ins().load(types::I64, flags, addr, 8);
                        let zero = self.fb.ins().iconst(types::I64, 0);
                        let one = self.fb.ins().iconst(types::I64, 1);
                        let is_owned = self.fb.ins().icmp(IntCC::NotEqual, owned, zero);
                        let is_null = self.fb.ins().icmp(IntCC::Equal, bits, zero);
                        let direct = self.fb.ins().bor(is_owned, is_null);
                        let direct_blk = self.fb.create_block();
                        let clone_blk = self.fb.create_block();
                        self.fb.ins().brif(direct, direct_blk, &[], clone_blk, &[]);
                        self.fb.seal_block(direct_blk);
                        self.fb.seal_block(clone_blk);

                        self.fb.switch_to_block(direct_blk);
                        self.fb.ins().store(flags, zero, addr, 0);
                        self.fb.ins().store(flags, zero, addr, 8);
                        self.ret(&[bits]);

                        self.fb.switch_to_block(clone_blk);
                        let src_slot = self.scratch_cell();
                        let dst_slot = self.scratch_cell();
                        let src_addr = self.fb.ins().stack_addr(types::I64, src_slot, 0);
                        let dst_addr = self.fb.ins().stack_addr(types::I64, dst_slot, 0);
                        self.fb.ins().store(flags, bits, src_addr, 0);
                        self.fb.ins().store(flags, one, src_addr, 8);
                        let status = self.coll_i32_call(
                            "mn_coll_clone",
                            &[types::I64, types::I64],
                            &[dst_addr, src_addr],
                        )?;
                        self.negative_guard_reason(status, 23)?;
                        let cloned = self.fb.ins().load(types::I64, flags, dst_addr, 0);
                        self.fb.ins().store(flags, zero, dst_addr, 0);
                        self.fb.ins().store(flags, zero, dst_addr, 8);
                        self.ret(&[cloned]);
                    }
                    MirType::Unit
                        if self.mode.allows_unit_result(self.conv) || self.mode.wide_carriers() =>
                    {
                        self.ret(&[]);
                    }
                    other => {
                        return Err(format!(
                            "return of {other:?} is outside the mn data/owned ABI"
                        ))
                    }
                }
            }
            Terminator::Invoke {
                normal,
                unwind,
                message,
            } => {
                // PLAN-1190: the stateful lane caught the failure at its
                // site; a block that reaches its `Invoke` succeeded.
                if self.catchable {
                    let normal = self.blocks[*normal as usize];
                    self.fb.ins().jump(normal, &[]);
                    return Ok(());
                }
                if !self.lang_err {
                    return Err("mn.invoke: language-error unwind is supported by AV".into());
                }
                let set = self.lang_error_set()?;
                let prep = self.fb.create_block();
                self.fb
                    .ins()
                    .brif(set, prep, &[], self.blocks[*normal as usize], &[]);
                self.fb.switch_to_block(prep);
                // A pending failure: consume it. The message lands in the
                // handler slot (its previous buffer dies), the result slot
                // looks moved-out, and the exceptional edge is taken.
                let record = self.lang_error_address()?;
                let flags = MemFlags::trusted();
                let zero32 = self.fb.ins().iconst(types::I32, 0);
                self.fb.ins().store(flags, zero32, record, 0);
                let p = self.fb.ins().load(types::I64, flags, record, 8);
                let l = self.fb.ins().load(types::I32, flags, record, 16);
                self.replace_owned_text(*message, p, l)?;
                if let Some(result) = self.lang_invoke_result {
                    self.kill_slot(result)?;
                }
                let unwind = self.blocks[*unwind as usize];
                self.fb.ins().jump(unwind, &[]);
                self.fb.seal_block(prep);
            }
            Terminator::Raise {
                message,
                target,
                destination,
                ..
            } => {
                if !self.lang_err && !self.catchable {
                    return Err("mn.invoke: language-error unwind is supported by AV".into());
                }
                // Same-frame delivery: the owned message moves into the
                // handler slot (the source empties — no double free).
                if destination != message {
                    let p = self.use_ptr(*message)?;
                    let l = self.use_len(*message)?;
                    self.replace_owned_text(*destination, p, l)?;
                    self.zero_pair(*message)?;
                }
                let target = self.blocks[*target as usize];
                self.fb.ins().jump(target, &[]);
            }
            Terminator::LangFail { message, .. } if self.lang_err => {
                // PLAN-1170 T-03: the message (ptr, len) moves into the
                // link's language-error record — it is EXCLUDED from the
                // sweep (the catcher owns it) — and the frame answers zero.
                let p = self.use_ptr(*message)?;
                let l = self.use_len(*message)?;
                self.emit_exit_sweep(Some(*message))?;
                self.zero_pair(*message)?;
                let record = self.lang_error_address()?;
                let flags = MemFlags::trusted();
                let one = self.fb.ins().iconst(types::I32, 1);
                self.fb.ins().store(flags, one, record, 0);
                self.fb.ins().store(flags, p, record, 8);
                self.fb.ins().store(flags, l, record, 16);
                let zero = self.lang_zero_return_block();
                self.fb.ins().jump(zero, &[]);
                return Ok(());
            }
            Terminator::LangFail { .. } => {
                if self.mode != LowerMode::Stateful {
                    self.emit_exit_sweep(None)?;
                }
                if self.mode == LowerMode::Stateful {
                    let fail = self.ensure_status_fail_block();
                    let code = self
                        .fb
                        .ins()
                        .iconst(types::I32, i64::from(crate::config::STATUS_LANG_FAIL));
                    self.fb.ins().jump(fail, &[code.into()]);
                    return Ok(());
                }
                let trap = self.ensure_trap_block();
                self.fb.ins().jump(trap, &[]);
            }
        }
        Ok(())
    }
}

fn trace_call_sig(conv: cranelift_codegen::isa::CallConv) -> cranelift_codegen::ir::Signature {
    cranelift_codegen::ir::Signature {
        call_conv: conv,
        params: vec![],
        returns: vec![cranelift_codegen::ir::AbiParam::new(types::I32)],
    }
}

/// PLAN-1172: the runtime entry a root list's replaced node is dropped
/// through. Only a module with a host table opens list snapshots (its
/// suspend-capable entries), so only such a module retires the node; every
/// other module keeps the drop it always had. (The build installs its
/// context for EVERY module, with offset 0 when there is no table — so the
/// test is `host_present`, never `host_offset().is_some()`.)
pub(crate) fn list_drop_symbol(host_table: bool) -> &'static str {
    if host_table {
        "mn_coll_drop_deferred"
    } else {
        "mn_coll_drop"
    }
}

/// Demote an `f64` value to `f32` and return `(demoted_f32, good_i8)` where
/// `good_i8` is `0` iff a finite input overflowed to `±inf` (PLAN-1358 / m2-numbers).
pub(crate) fn guarded_fdemote(fb: &mut FunctionBuilder<'_>, v: Value) -> (Value, Value) {
    use cranelift_codegen::ir::condcodes::FloatCC;
    let d = fb.ins().fdemote(types::F32, v);
    let inf32 = fb.ins().f32const(f32::INFINITY);
    let ninf32 = fb.ins().f32const(f32::NEG_INFINITY);
    let not_pinf = fb.ins().fcmp(FloatCC::NotEqual, d, inf32);
    let not_ninf = fb.ins().fcmp(FloatCC::NotEqual, d, ninf32);
    let res_not_inf = fb.ins().band(not_pinf, not_ninf);
    let inf64 = fb.ins().f64const(f64::INFINITY);
    let ninf64 = fb.ins().f64const(f64::NEG_INFINITY);
    let p64 = fb.ins().fcmp(FloatCC::Equal, v, inf64);
    let n64 = fb.ins().fcmp(FloatCC::Equal, v, ninf64);
    let was_inf = fb.ins().bor(p64, n64);
    let good = fb.ins().bor(res_not_inf, was_inf);
    (d, good)
}

/// PLAN-1480: Map canonical `std.cancel` async-scope bridge calls to their
/// zero-CRT `collections-runtime` checked wait-scope exports when `foreign.async`
/// is active. Only scalar `i32` handles/reasons/timeouts cross the boundary.
fn async_scope_builtin_rt_name(symbol: &str, argc: usize) -> Option<&'static str> {
    let bare = symbol.strip_prefix("fn:").unwrap_or(symbol);
    let tail = bare.rsplit("__").next().unwrap_or(bare);
    let name = tail.strip_prefix("d_").unwrap_or(tail);
    match (name, argc) {
        ("async_scope_enter", 4) => Some("ace_async_port_scope_enter"),
        ("async_scope_exit", 1) => Some("ace_async_port_scope_exit"),
        ("async_scope_cancel", 2) => Some("ace_async_port_scope_cancel"),
        ("async_scope_last_status", 0) => Some("ace_async_port_scope_last_status"),
        _ => None,
    }
}

#[cfg(test)]
mod plan1172_tests {
    #[test]
    fn the_deferred_drop_is_chosen_only_for_a_module_with_a_host_table() {
        assert_eq!(super::list_drop_symbol(false), "mn_coll_drop");
        assert_eq!(super::list_drop_symbol(true), "mn_coll_drop_deferred");
    }
}
