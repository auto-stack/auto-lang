//! PLAN-889: shared collections MIR -> native CLIF/COFF.
//! Arithmetic, branches and calls are emitted as machine code. Runtime calls
//! operate on machine cells/containers; no instruction stream is dispatched.
//! The explicit collections driver/CLI/worker all consume this same emitter.
use crate::{emit, symbols, MnError};
use ace_av_core::mir::*;
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    types, AbiParam, Block, FuncRef, InstBuilder, MemFlags, Signature, StackSlot, StackSlotData,
    StackSlotKind, TrapCode, Type, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{default_libcall_names, DataDescription, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::BTreeMap;

pub const ABI: &str = "mn.collections.cell/3";

/// PLAN-923 seam ids — keep in lockstep with
/// `collections-runtime/src/lib.rs` (the embedded runtime's own constants).
pub const SEAM_GLOBAL: u32 = 0;
pub const SEAM_NODE: u32 = 1;
pub const SEAM_DATA: u32 = 2;
pub const SEAM_GROW: u32 = 3;
pub const SEAM_FRAME: u32 = 4;
pub const SEAM_CLONEWORK: u32 = 5;
pub const SEAM_TEXT: u32 = 6;
pub const SEAM_TEXTMETA: u32 = 7;
pub const SEAM_TOKEN: u32 = 8;

thread_local! {
    static TEST_OMIT_FRAME_FREE: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};
    static TEST_OMITTED_RETURNS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
/// Sensitivity control for an isolated ephemeral compiler. The caller must
/// never persist these intentionally incorrect objects under production keys.
pub fn test_omit_frame_free(omit: bool) {
    TEST_OMIT_FRAME_FREE.with(|flag| flag.set(omit));
    TEST_OMITTED_RETURNS.with(|count| count.set(0));
}
pub fn test_omitted_returns() -> usize {
    TEST_OMITTED_RETURNS.with(|count| count.get())
}
pub(crate) fn test_frame_free_omitted() -> bool {
    TEST_OMIT_FRAME_FREE.with(|flag| flag.get())
}

/// A process-local admission result over immutable owned MIR. It has no wire
/// representation and cannot be constructed from a serialized "verified" bit.
#[derive(Clone)]
pub(crate) struct CheckedCollectionUnit {
    module: std::rc::Rc<MirModule>,
    layouts: std::rc::Rc<Vec<crate::collections_layout::Descriptor>>,
}
impl CheckedCollectionUnit {
    pub(crate) fn admit(module: std::rc::Rc<MirModule>) -> Result<Self, MnError> {
        let layouts = admit_layouts(&module)?;
        Ok(Self {
            module,
            layouts: std::rc::Rc::new(layouts),
        })
    }
    pub(crate) fn module(&self) -> &MirModule {
        &self.module
    }
    pub(crate) fn module_rc(&self) -> std::rc::Rc<MirModule> {
        self.module.clone()
    }
    pub(crate) fn layouts(&self) -> &[crate::collections_layout::Descriptor] {
        &self.layouts
    }
}

fn unsupported(kind: &'static str, message: impl Into<String>) -> MnError {
    MnError::Unsupported(kind, message.into())
}
fn backend(e: impl std::fmt::Display) -> MnError {
    MnError::Backend(e.to_string())
}

/// Admission remains before object production. The whitelist is explicit;
/// profile4 never grants the whole typed collections instruction surface.
pub fn admit_unit(m: &MirModule) -> Result<(), MnError> {
    admit_layouts(m).map(|_| ())
}

pub fn admit_unit_language(m: &MirModule) -> Result<(), MnError> {
    admit_layouts_lane(m, false, true).map(|_| ())
}

/// PLAN-1142 T-04: the hosted lane's pre-emission admission (the platform
/// shim and text runtime are linked for the whole program, so closures-family
/// units without their own host import are admitted).
pub fn admit_hosted_unit(m: &MirModule) -> Result<(), MnError> {
    admit_layouts_lane(m, true, false).map(|_| ())
}

/// PLAN-1486: second-pass hosted-language admission returning layout descriptors
/// so cache lookup runs only after BOTH hosted admission conditions `(true,false)`
/// and `(true,true)` succeed.
pub fn admit_hosted_unit_language_layouts(
    m: &MirModule,
) -> Result<Vec<crate::collections_layout::Descriptor>, MnError> {
    admit_layouts_lane(m, true, true)
}

/// PLAN-1486: ordinary-language admission returning layout descriptors.
pub fn admit_ordinary_unit_language_layouts(
    m: &MirModule,
) -> Result<Vec<crate::collections_layout::Descriptor>, MnError> {
    admit_layouts_lane(m, false, true)
}
pub(crate) fn admit_layouts(
    m: &MirModule,
) -> Result<Vec<crate::collections_layout::Descriptor>, MnError> {
    admit_layouts_lane(m, false, false)
}

/// PLAN-1142 T-04: the hosted lane links the platform shim and the text
/// runtime for the whole program, so a closures-family unit is admitted even
/// when that particular unit carries no host import of its own (the family is
/// a module-level fact; only the shim-carrying units own import lists).
pub(crate) fn admit_layouts_lane(
    m: &MirModule,
    hosted: bool,
    language_program: bool,
) -> Result<Vec<crate::collections_layout::Descriptor>, MnError> {
    crate::reject_fixed_arrays(m)?;
    let dynamic = m.profile == ace_av_core::contract::AV_DYNAMIC_PROFILE
        || m.capabilities
            .iter()
            .any(|cap| cap == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY);
    if !dynamic && m.profile != ace_av_core::contract::AV_COLLECTIONS_PROFILE
        && !(m.profile == ace_av_core::contract::AV_CLOSURES_PROFILE && language_program)
        // PLAN-962: aggregates documents lower through the closures-family
        // entry (profile av.closures/1) — the av.aggregates/1 capability
        // is the admission key (mir_verify's precedent).
        && !(m.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
            && m.capabilities.iter().any(|c| {
                c == "av.aggregates/1"
                    || c == ace_av_core::contract::TEXT_CASE_CAPABILITY
                    || c == ace_av_core::contract::GLOBAL_TAKE_CAPABILITY
                    || c == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY
            }))
        // PLAN-1142 T-04: the hosted collections mode links the platform
        // shim for the declared host imports, and the closures family is the
        // wire family that carries both the collections tags and the host
        // section (`WireFamily::carries_host_section`). A closures unit with
        // real host imports is the hosted lane's own shape, so it admits
        // here even without an aggregate capability.
        && !(m.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
            && (hosted || !m.host_imports.is_empty()))
        // PLAN-1252: closures units with Unit/Str/List/Variant/Closure types,
        // LangFail/Raise/Invoke terminators, EnvGet, or Sched* ops belong to
        // the collections lane.
        && !(m.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
            && (m.types.iter().any(|ty| {
                matches!(
                    ty,
                    MirType::Unit
                        | MirType::Str
                        | MirType::List(_)
            | MirType::Array(_)
                        | MirType::Array(_)
                        | MirType::Variant(_)
                        | MirType::Closure(_)
                )
            }) || m.funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    matches!(
                        b.term,
                        Terminator::LangFail { .. }
                            | Terminator::Raise { .. }
                            | Terminator::Invoke { .. }
                    ) || b.instrs.iter().any(|i| {
                        matches!(
                            i,
                            MirInstr::EnvGet { .. }
                                | MirInstr::CreateClosure { .. }
                                | MirInstr::CallClosure { .. }
                                | MirInstr::SchedSpawn { .. }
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
                                | MirInstr::SchedDetach { .. }
                        )
                    })
                })
            })))
        // PLAN-1142 T-04: a module cell without a scalar carrier (text, a
        // list) lives in the collections runtime's cell and is shared, moved
        // and released like any other collection node, so a closures unit
        // that carries such a cell belongs to this lane.
        && !(m.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
            && m.globals.iter().any(|global| {
                !matches!(
                    m.types.get(global.ty as usize),
                    Some(
                        MirType::I32
                            | MirType::Bool
                            | MirType::Char
                            | MirType::I8
                            | MirType::U8
                            | MirType::U32
                            | MirType::F32
                            | MirType::I64
                            | MirType::U64
                            | MirType::F64
                    )
                )
            }))
    {
        return Err(unsupported(
            "profile",
            "collections emitter requires av.collections/1",
        ));
    }
    if !m.is_unit || m.funcs.len() != 1 {
        return Err(unsupported(
            "unit-shape",
            "collections codegen requires one function unit",
        ));
    }
    ace_av_core::verify_mir(m).map_err(|e| MnError::Admit("mir", format!("{e:?}")))?;
    for ty in &m.types {
        match ty {
            MirType::I32
            | MirType::Bool
            | MirType::Str
            | MirType::StrView
            | MirType::Record(_)
            | MirType::RecordView(_)
            | MirType::List(_)
            | MirType::Array(_)
            | MirType::Variant(_) => {}
            // PLAN-972 (T-03): the char/numeric scalars ride the immediate
            // kind-0 carrier (char IS its codepoint; typed scalars are cell
            // word immediates like i32).
            MirType::Char
            | MirType::I64
            | MirType::U64
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::F32
            | MirType::F64 => {}
            // PLAN-1163 (T-03): the language lane's Unit token (script
            // `fn main()` results, print call slots) — kind 0, zero cell.
            MirType::Unit => {}
            MirType::Dyn | MirType::Nil | MirType::Object { .. } if dynamic => {}
            // PLAN-972 (T-03): capture-free closure VALUES — the inlined
            // unit carries the closure slot type; construction/call instrs
            // are named-rejected below if any survive inlining.
            MirType::Closure(_) => {}
            // PLAN-923: the checked place is a Copy element witness over a
            // List — frozen to i32/bool this revision; List<Str>/owned
            // record read-only views stay out of the native place surface
            // (named rejection, never silent widening).
            MirType::Place(p) => {
                // PLAN-962: the aggregates surface reads whole owned
                // elements through places (the LIST_PLACE+PLACE_GET
                // lowering; the alias temp is never free-scheduled — the
                // mir_verify admission holds Temp-dst only). Native
                // widening keyed on the same capability.
                let aggregates = m.capabilities.iter().any(|c| c == "av.aggregates/1");
                if !matches!(m.types[p.elem as usize], MirType::I32 | MirType::Bool) && !aggregates
                {
                    return Err(unsupported(
                        "place",
                        "place element must be Copy (i32/bool)",
                    ));
                }
            }
            MirType::Fn(_) => {
                // PLAN-946: container params/results cross on the I64 handle
                // carrier (View-mode source params keep the caller's
                // ownership — no cross-unit free; the ABI gate in emit.rs
                // carries the same admission).
            }
            other => {
                return Err(unsupported(
                    "type",
                    format!("collections native type {other:?} is not supported"),
                ))
            }
        }
    }
    for block in &m.funcs[0].blocks {
        for i in &block.instrs {
            if matches!(
                i,
                MirInstr::Call {
                    callee: CalleeRef::Func(_),
                    ..
                }
            ) {
                return Err(unsupported(
                    "callee",
                    "collection units require imported function calls",
                ));
            }
            if let MirInstr::GlobalGet { global, .. }
            | MirInstr::GlobalTake { global, .. }
            | MirInstr::GlobalSet { global, .. } = i
            {
                if m.globals.get(*global as usize).is_none() {
                    return Err(unsupported(
                        "global.reference",
                        "missing typed collection global",
                    ));
                }
                continue;
            }
            if let MirInstr::PlatformCall { host, args, .. } = i {
                scalar_platform_import(m, *host, args.len())?;
                continue;
            }
            if let MirInstr::TextDisplay { src, .. } = i {
                let ty = m.funcs[0].slots[*src as usize].ty;
                if !matches!(
                    m.types[ty as usize],
                    MirType::I8
                        | MirType::U8
                        | MirType::I32
                        | MirType::U32
                        | MirType::I64
                        | MirType::U64
                        | MirType::Bool
                        | MirType::F32
                        | MirType::F64
                ) {
                    return Err(unsupported(
                        "text-display",
                        "native text display requires a scalar input",
                    ));
                }
                continue;
            }
            if !matches!(
                i,
                MirInstr::Const { .. }
                    | MirInstr::Copy { .. }
                    | MirInstr::Bin { .. }
                    | MirInstr::Un { .. }
                    | MirInstr::Call { .. }
                    | MirInstr::Aggregate { .. }
                    | MirInstr::FieldGet { .. }
                    | MirInstr::FieldMove { .. }
                    | MirInstr::FieldSet { .. }
                    | MirInstr::Clone { .. }
                    | MirInstr::Move { .. }
                    | MirInstr::View { .. }
                    | MirInstr::BorrowEnd { .. }
                    | MirInstr::Drop { .. }
                    | MirInstr::StrLen { .. }
                    | MirInstr::ArrayNew { .. }
                    | MirInstr::ListNew { .. }
                    | MirInstr::ListLen { .. }
                    | MirInstr::ListPush { .. }
                    | MirInstr::ListInsert { .. }
                    | MirInstr::ListGet { .. }
                    | MirInstr::ListSet { .. }
                    | MirInstr::ListRemove { .. }
                    | MirInstr::ListFieldGet { .. }
                    | MirInstr::ListPlace { .. }
                    | MirInstr::PlaceGet { .. }
                    | MirInstr::PlaceSet { .. }
                    | MirInstr::VariantPack { .. }
                    | MirInstr::VariantSwitch { .. }
                    | MirInstr::VariantGuard { .. }
                    | MirInstr::VariantProject { .. }
                    // PLAN-972 (T-03): the text/char expression surface
                    // (mn_coll_* over TEXT cells; char rides its codepoint).
                    | MirInstr::StrLenBytes { .. }
                    | MirInstr::StrCmp { .. }
                    | MirInstr::StrCharAt { .. }
                    | MirInstr::StrSlice { .. }
                    | MirInstr::StrToOwned { .. }
                    | MirInstr::StrFromChar { .. }
                    | MirInstr::StrConcat { .. }
                    // PLAN-1170 T-05: the text scan/case surface and the
                    // borrowed element text view (mn_coll_* over the same
                    // TEXT cells; no new import surface).
                    | MirInstr::StrFind { .. }
                    | MirInstr::StrTrim { .. }
                    | MirInstr::StrUpper { .. }
                    | MirInstr::ListFieldView { .. }
                    | MirInstr::CharToCodepoint { .. }
                    | MirInstr::CharFromCodepoint { .. }
                    // PLAN-972 (T-03): capture-free closure values — the
                    // callee binds through its unit import (split_units
                    // rewrote Func→Import); the indirect call rides the
                    // cells ABI.
                    | MirInstr::CreateClosure { .. }
                    | MirInstr::CallClosure { .. }
                    // PLAN-972 (T-03): integer conversions (checked
                    // narrowing; sign-aware widening).
                    | MirInstr::Conv { .. }
                    | MirInstr::DynPack { .. }
                    | MirInstr::DynIs { .. }
                    | MirInstr::DynTake { .. }
                    | MirInstr::ObjectNew { .. }
                    | MirInstr::ObjectGet { .. }
                    | MirInstr::ObjectSet { .. }
                    // PLAN-1163 (T-03): console/1 print — formatted by the
                    // runtime helpers above.
                    | MirInstr::HostCall { .. }
                    // PLAN-1252: capturing closure env + cooperative scheduler ops
                    | MirInstr::EnvGet { .. }
                    | MirInstr::SchedSpawn { .. }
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
                    | MirInstr::SchedDetach { .. }
            ) {
                return Err(unsupported(
                    "instruction",
                    format!("collections native instruction {i:?} is not supported"),
                ));
            }
        }
    }
    for import in &m.imports {
        if !import.symbol.starts_with("fn:") {
            return Err(unsupported(
                "import",
                format!("non-function collection import {}", import.symbol),
            ));
        }
    }
    crate::collections_layout::descriptors(m)
}

/// The hosted collections lane uses the same Windows status/handle carriers
/// as the syscall shim. PLAN-1142 T-04 adds the two text-bearing carriers the
/// console write needs: a `Str`/`StrView` argument becomes the TEXT node's
/// byte pointer plus its byte length (`io_write_some`'s pointer/length pair);
/// every other lane keeps the all-I32 rule.
pub(crate) fn scalar_platform_import(
    module: &MirModule,
    host: u32,
    argc: usize,
) -> Result<&'static ace_av_core::platform_io::PlatformOpSpec, MnError> {
    scalar_platform_import_with_net(module, host, argc, false)
}

/// PLAN-1180 T-02: same checked platform-import resolution with an explicit
/// `allow_net` gate. Only the authorized ordinary AC closures route enables
/// `allow_net`, and `module.capabilities` still enforces per-op authorization.
pub(crate) fn scalar_platform_import_with_net(
    module: &MirModule,
    host: u32,
    argc: usize,
    allow_net: bool,
) -> Result<&'static ace_av_core::platform_io::PlatformOpSpec, MnError> {
    use ace_av_core::mir::MirType;
    let decl = module
        .host_imports
        .get(host as usize)
        .ok_or_else(|| unsupported("platform-import", "missing platform declaration"))?;
    let spec = ace_av_core::platform_io::lookup_symbol(&decl.symbol).ok_or_else(|| {
        unsupported(
            "platform-import",
            format!("unknown platform symbol {}", decl.symbol),
        )
    })?;
    let shim = crate::platform_io::cranelift_shim_sig_for(spec.kind, CallConv::WindowsFastcall);
    let mut carriers: Vec<types::Type> = Vec::new();
    for param in spec.params.iter() {
        match param {
            MirType::I32 => carriers.push(types::I32),
            MirType::Str | MirType::StrView => {
                carriers.push(types::I64);
                carriers.push(types::I32);
            }
            _ => carriers.push(types::I64),
        }
    }
    let carriers_match = shim.params.len() == carriers.len()
        && shim
            .params
            .iter()
            .zip(carriers.iter())
            .all(|(abi, expected)| abi.value_type == *expected);
    if (!allow_net && spec.category == ace_av_core::platform_io::CATEGORY_NET)
        || spec.params.len() != argc
        || !carriers_match
        || shim.returns.len() != 1
        || shim.returns[0].value_type != types::I32
    {
        return Err(unsupported(
            "platform-carrier",
            format!("unsupported hosted collections operation {}", decl.symbol),
        ));
    }
    ace_av_core::platform_io::validate_import(module, decl, spec).map_err(|error| {
        unsupported(
            "platform-import",
            format!("{}: {}", error.code, error.message),
        )
    })?;
    if !module.capabilities.iter().any(|cap| cap == spec.capability) {
        return Err(unsupported(
            "platform-capability",
            format!("{} requires {}", decl.symbol, spec.capability),
        ));
    }
    Ok(spec)
}

fn signature_for(count: usize, call_conv: CallConv) -> Signature {
    Signature {
        call_conv,
        params: (0..count + 1).map(|_| AbiParam::new(types::I64)).collect(),
        returns: vec![],
    }
}

#[derive(Clone, Debug)]
pub struct CollSchedCallee {
    pub symbol: String,
    pub arity: usize,
}

pub fn emit_unit_coff(m: &MirModule) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts(m)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa()?,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        false,
        &[],
        None,
    )
}

/// PLAN-1170 T-03 (D-1170-04): the ordinary-language route's unit object.
/// `lang_err` says the PROGRAM carries language-error edges (`Invoke` /
/// `Raise` / `LangFail`): the unit then propagates failures through the
/// link's language-error record. `false` is the frozen emission, byte for
/// byte.
pub fn emit_unit_coff_language(m: &MirModule, lang_err: bool) -> Result<emit::UnitObject, MnError> {
    emit_unit_coff_language_with_sched(m, lang_err, &[])
}

pub fn emit_unit_coff_language_with_sched(
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, false, true)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa()?,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        lang_err,
        sched_callees,
        None,
    )
}

/// PLAN-1181: Linux System V ELF counterpart of `emit_unit_coff_language`.
pub fn emit_unit_elf_language(m: &MirModule, lang_err: bool) -> Result<emit::UnitObject, MnError> {
    emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_X86_64, m, lang_err)
}

pub(crate) fn emit_unit_elf_for(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts(m)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa_for_target(target)?,
        target,
        lang_err,
        &[],
        None,
    )
}

pub fn emit_hosted_unit_coff(m: &MirModule) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, true, false)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa_speed()?,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        false,
        &[],
        None,
    )
}

pub fn emit_hosted_unit_coff_language(
    m: &MirModule,
    lang_err: bool,
) -> Result<emit::UnitObject, MnError> {
    emit_hosted_unit_coff_language_with_sched(m, lang_err, &[])
}

pub fn emit_hosted_unit_coff_language_with_sched(
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, true, true)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa_speed()?,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        lang_err,
        sched_callees,
        None,
    )
}

/// PLAN-1501: Linux ELF language collections unit emitter for an explicit
/// target (Spark AArch64 counterpart of `emit_unit_coff_language_with_sched`).
pub fn emit_unit_elf_language_with_sched_for_target(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, false, true)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa_for_target(target)?,
        target,
        lang_err,
        sched_callees,
        None,
    )
}

/// PLAN-1521: Audited ordinary-collections ELF unit emitter that constructs
/// the ISA through the frozen experimental config and reads back `ObjectModule::isa()`.
pub fn emit_unit_elf_language_with_sched_for_target_audited(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
    audit: &mut crate::gen1_codegen::Audit<'_>,
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, false, true)?;
    let isa = audit.make_isa(target)?;
    emit_admitted(
        m,
        &layouts,
        isa,
        target,
        lang_err,
        sched_callees,
        Some(audit),
    )
}

/// PLAN-1497: Linux ELF hosted-compiler unit emitter for an explicit target
/// (Spark AArch64 counterpart of `emit_hosted_unit_coff_language_with_sched`).
pub fn emit_hosted_unit_elf_for_target(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, true, true)?;
    emit_admitted(
        m,
        &layouts,
        emit::make_isa_for_target_speed(target)?,
        target,
        lang_err,
        sched_callees,
        None,
    )
}

/// PLAN-1521: Audited hosted-collections ELF unit emitter that constructs
/// the ISA through the frozen experimental config and reads back `ObjectModule::isa()`.
pub fn emit_hosted_unit_elf_for_target_audited(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
    audit: &mut crate::gen1_codegen::Audit<'_>,
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_lane(m, true, true)?;
    let isa = audit.make_isa(target)?;
    emit_admitted(
        m,
        &layouts,
        isa,
        target,
        lang_err,
        sched_callees,
        Some(audit),
    )
}

pub(crate) fn emit_checked(checked: &CheckedCollectionUnit) -> Result<emit::UnitObject, MnError> {
    emit_admitted(
        checked.module(),
        checked.layouts(),
        emit::make_isa()?,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        false,
        &[],
        None,
    )
}
fn emit_admitted(
    m: &MirModule,
    layouts: &[crate::collections_layout::Descriptor],
    isa: cranelift_codegen::isa::OwnedTargetIsa,
    target: crate::mn_target::TargetDesc,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
    audit: Option<&mut crate::gen1_codegen::Audit<'_>>,
) -> Result<emit::UnitObject, MnError> {
    let call_conv = target.call_conv();
    let mut om = ObjectModule::new(
        ObjectBuilder::new(isa, "mn-collections", default_libcall_names()).map_err(backend)?,
    );
    let f = &m.funcs[0];
    let sig = signature_for(
        m.sig_of(f.sig)
            .ok_or_else(|| unsupported("fn-sig", "missing signature"))?
            .params
            .len(),
        call_conv,
    );
    let symbol = symbols::function_symbol(&m.owner, &f.name);
    if let Some(audit) = audit {
        audit.record(om.isa(), &symbol)?;
    }
    let id = om
        .declare_function(&symbol, Linkage::Export, &sig)
        .map_err(backend)?;
    let mut context = om.make_context();
    context.func.signature = sig;
    let mut imports = Vec::new();
    let mut import_ids = Vec::new();
    for import in &m.imports {
        let name = symbols::import_symbol(&m.owner, &import.symbol)?;
        let sig = signature_for(
            m.sig_of(import.sig)
                .ok_or_else(|| unsupported("fn-sig", "missing import signature"))?
                .params
                .len(),
            call_conv,
        );
        import_ids.push(
            om.declare_function(&name, Linkage::Import, &sig)
                .map_err(backend)?,
        );
        imports.push((import.symbol.clone(), name));
    }
    let mut fb_context = FunctionBuilderContext::new();
    {
        let mut fb = FunctionBuilder::new(&mut context.func, &mut fb_context);
        let mut blocks = Vec::new();
        let entry = fb.create_block();
        for i in 0..f.blocks.len() {
            blocks.push(if i == f.entry as usize {
                entry
            } else {
                fb.create_block()
            });
        }
        fb.switch_to_block(entry);
        fb.append_block_params_for_function_params(entry);
        let params = fb.block_params(entry).to_vec();
        let zero = fb.ins().iconst(types::I64, 0);
        // PLAN-1583: partition slots into read-only borrowed container params,
        // SSA scalar variables, native-stack scalar cells, and compacted managed
        // frame cells so pure scalars and non-escaping container params skip
        // `mn_coll_share` and `mn_coll_frame_leave` sweep work.
        let addr_taken = collect_addr_taken_slots(m, f);
        let mut slot_locs = Vec::with_capacity(f.slots.len());
        let mut managed_slot_count: u32 = 0;
        for (i, slot) in f.slots.iter().enumerate() {
            if can_borrow_container_param(m, f, i as SlotId) {
                slot_locs.push(SlotLoc::BorrowedParam(params[i]));
            } else if is_plain_scalar_type(&m.types[slot.ty as usize]) {
                if !addr_taken[i] {
                    let var = fb.declare_var(types::I64);
                    fb.def_var(var, zero);
                    slot_locs.push(SlotLoc::ScalarVar(var));
                } else {
                    let ss = fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        16,
                        3,
                    ));
                    let p = fb.ins().stack_addr(types::I64, ss, 0);
                    fb.ins().store(MemFlags::new(), zero, p, 0);
                    fb.ins().store(MemFlags::new(), zero, p, 8);
                    slot_locs.push(SlotLoc::ScalarStack(ss));
                }
            } else {
                let idx = managed_slot_count;
                managed_slot_count += 1;
                slot_locs.push(SlotLoc::Managed(idx));
            }
        }
        let needed_scratch = needed_scratch_cells(m, f, lang_err);
        let frameless = is_frameless_unit(m, f, lang_err, managed_slot_count, needed_scratch);
        let frame = if frameless {
            None
        } else {
            let frame_slot =
                // size_of::<runtime Frame>() = 5 × u64 (prev/cells/count/
                // charge + the PLAN-919 activation `seq`) — keep in lockstep
                // with collections-runtime's `Frame`.
                fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 40, 3));
            Some(fb.ins().stack_addr(types::I64, frame_slot, 0))
        };
        let trap = fb.create_block();
        fb.append_block_param(trap, types::I32);
        // PLAN-1170 T-03: the failure return of a language-error unit (one
        // shared block; unused — and unsealed-but-empty-free — otherwise).
        let lang_fail = fb.create_block();
        let import_refs = import_ids
            .iter()
            .map(|id| om.declare_func_in_func(*id, fb.func))
            .collect();
        let mut may_be_sched_empty = vec![false; f.slots.len()];
        let mut changed = true;
        while changed {
            changed = false;
            for b in &f.blocks {
                for instr in &b.instrs {
                    match instr {
                        MirInstr::SchedRecv { dst } => {
                            if let Some(flag) = may_be_sched_empty.get_mut(*dst as usize) {
                                if !*flag {
                                    *flag = true;
                                    changed = true;
                                }
                            }
                        }
                        MirInstr::Copy { dst, src } | MirInstr::Move { dst, src } => {
                            let src_empty = may_be_sched_empty
                                .get(*src as usize)
                                .copied()
                                .unwrap_or(false);
                            if src_empty {
                                if let Some(flag) = may_be_sched_empty.get_mut(*dst as usize) {
                                    if !*flag {
                                        *flag = true;
                                        changed = true;
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut lower = Lower {
            fb,
            om: &mut om,
            m,
            call_conv,
            blocks,
            trap,
            cells: zero,
            output: *params.last().unwrap(),
            helpers: BTreeMap::new(),
            literals: BTreeMap::new(),
            import_refs,
            scratch: f.slots.len() as u32,
            managed_slot_count,
            slot_locs,
            descriptors: layouts.to_vec(),
            lang_err: None,
            lang_fail,
            lang_invoke: None,
            lang_lit: 0,
            lang_invoke_index: None,
            lang_under_invoke: false,
            lang_frame: frame,
            lang_raise: None,
            sched_callees,
            sched_callee_refs: BTreeMap::new(),
            may_be_sched_empty,
            verified_slots: vec![false; f.slots.len()],
        };
        if let Some(frame) = frame {
            // PLAN-1170 T-03: a language-error unit stages the index-error
            // message in five cells past the frame's own two.
            let count = lower.i64(i64::from(managed_slot_count + needed_scratch));
            let cells = lower
                .call(
                    "mn_coll_frame_open",
                    &[(frame, types::I64), (count, types::I64)],
                    Some(types::I64),
                )?
                .unwrap();
            lower.cells = cells;
            let nonzero = lower.fb.ins().icmp_imm(IntCC::NotEqual, cells, 0);
            let resource = lower.i32(-22);
            lower.guard(nonzero, resource);
        }
        if lang_err {
            lower.lang_err = Some(lower.lang_error_address()?);
        }
        for (i, slot) in f
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == SlotKind::Param)
        {
            if matches!(lower.slot_locs[i], SlotLoc::BorrowedParam(_)) {
                // PLAN-1583: read-only/forwarded container param aliases the
                // caller's live cell directly (owned=1 preserved for callees).
                lower.check_slot(i as u32, false)?;
                continue;
            }
            if is_plain_scalar_type(&m.types[slot.ty as usize]) {
                // PLAN-1583: plain scalars have owned=0 and zero runtime events.
                let bits = lower
                    .fb
                    .ins()
                    .load(types::I64, MemFlags::new(), params[i], 0);
                lower.word_to(i as u32, bits);
                lower.check_slot(i as u32, false)?;
                continue;
            }
            let dst = lower.addr(i as u32);
            if matches!(
                m.types[slot.ty as usize],
                MirType::StrView | MirType::RecordView(_)
            ) {
                let bits = lower
                    .fb
                    .ins()
                    .load(types::I64, MemFlags::new(), params[i], 0);
                lower.fb.ins().store(MemFlags::new(), bits, dst, 0);
            } else {
                // PLAN-946: container (List/Variant) params SHARE — the
                // source View semantics keep the caller's ownership (the
                // callee's facts never drop a view param; the 889 corpus
                // never carried container params, so the move branch was
                // dead for them). Str/record params keep the 889 move.
                let container = matches!(
                    m.types[slot.ty as usize],
                    MirType::List(_) | MirType::Array(_) | MirType::Variant(_)
                );
                let name = if container || !ace_av_core::ownership::type_is_owned(m, slot.ty) {
                    "mn_coll_share"
                } else {
                    "mn_coll_move"
                };
                lower.checked(name, &[(dst, types::I64), (params[i], types::I64)])?;
            }
            lower.check_slot(i as u32, false)?;
        }
        let verified_in = compute_verified_in(m, layouts, lang_err, &lower.may_be_sched_empty);
        let mut order: Vec<_> = (0..f.blocks.len()).collect();
        order.retain(|i| *i != f.entry as usize);
        order.insert(0, f.entry as usize);
        for (ordinal, bi) in order.into_iter().enumerate() {
            if ordinal != 0 {
                lower.fb.switch_to_block(lower.blocks[bi]);
            }
            lower.verified_slots.clone_from(&verified_in[bi]);
            lower.lang_invoke = lower.lang_invoke_of(bi);
            // PLAN-1170 T-03: with no `Invoke` guarding this block, a call
            // that failed leaves the frame immediately.
            lower.lang_under_invoke = matches!(f.blocks[bi].term, Terminator::Invoke { .. });
            for instruction in &f.blocks[bi].instrs {
                let is_call = matches!(
                    instruction,
                    MirInstr::Call { .. }
                        | MirInstr::CallClosure { .. }
                        | MirInstr::SchedSpawn { .. }
                        | MirInstr::SchedSend { .. }
                        | MirInstr::SchedAsk { .. }
                        | MirInstr::SchedReply { .. }
                        | MirInstr::SchedStop { .. }
                        | MirInstr::SchedDetach { .. }
                        | MirInstr::SchedAwait { .. }
                        | MirInstr::SchedRecv { .. }
                );
                lower.instruction(instruction)?;
                if is_call && lower.lang_err.is_some() && !lower.lang_under_invoke {
                    let set = lower.lang_error_set();
                    let next = lower.fb.create_block();
                    let raise = lower.lang_raise_block();
                    lower.fb.ins().brif(set, raise, &[], next, &[]);
                    lower.fb.switch_to_block(next);
                }
            }
            match &f.blocks[bi].term {
                Terminator::Jump { target } => {
                    lower.fb.ins().jump(lower.blocks[*target as usize], &[]);
                }
                Terminator::Branch { cond, then, else_ } => {
                    let condition = lower.scalar(*cond);
                    lower.fb.ins().brif(
                        condition,
                        lower.blocks[*then as usize],
                        &[],
                        lower.blocks[*else_ as usize],
                        &[],
                    );
                }
                Terminator::Return { value } => {
                    // PLAN-1170 T-03: a pending failure floats through this
                    // return — the frame is NOT swept here (its message
                    // already left) and the out cell is zeroed instead.
                    if lower.lang_err.is_some() {
                        let set = lower.lang_error_set();
                        let normal = lower.fb.create_block();
                        let raise = lower.lang_raise_block();
                        lower.fb.ins().brif(set, raise, &[], normal, &[]);
                        lower.fb.switch_to_block(normal);
                    }
                    lower.check_slot(*value, false)?;
                    let result_ty = f.slots[*value as usize].ty;
                    if !matches!(m.types[result_ty as usize], MirType::Unit) {
                        if is_plain_scalar_type(&m.types[result_ty as usize]) {
                            let bits = lower.bits(*value);
                            let out = lower.output;
                            lower.fb.ins().store(MemFlags::new(), bits, out, 0);
                            let zero = lower.i64(0);
                            lower.fb.ins().store(MemFlags::new(), zero, out, 8);
                        } else {
                            let src = lower.addr(*value);
                            let name = if ace_av_core::ownership::type_is_owned(m, result_ty) {
                                "mn_coll_move"
                            } else {
                                "mn_coll_share"
                            };
                            lower
                                .checked(name, &[(lower.output, types::I64), (src, types::I64)])?;
                        }
                    }
                    if let Some(frame) = frame {
                        if TEST_OMIT_FRAME_FREE.with(|flag| flag.get()) {
                            TEST_OMITTED_RETURNS.with(|count| count.set(count.get() + 1));
                        } else {
                            lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
                        }
                    }
                    lower.fb.ins().return_(&[]);
                }
                Terminator::Invoke {
                    normal,
                    unwind,
                    message,
                } => {
                    // PLAN-1170 T-03: only a language-error unit selects the
                    // exceptional edge; every other admission stays named.
                    if lower.lang_err.is_none() {
                        return Err(unsupported(
                            "mn.invoke",
                            "language-error unwind is supported by AV",
                        ));
                    }
                    let result = invoke_result_slot(m, bi).ok_or_else(|| {
                        unsupported("mn.invoke", "Invoke follows no fallible instruction")
                    })?;
                    let set = lower.lang_error_set();
                    let prep = lower.fb.create_block();
                    let normal_block = lower.blocks[*normal as usize];
                    lower.fb.ins().brif(set, prep, &[], normal_block, &[]);
                    lower.fb.switch_to_block(prep);
                    // The message lands in the handler slot; the result
                    // slot looks moved-out.
                    lower.lang_take(*message)?;
                    let out = lower.addr(result);
                    lower.call("mn_coll_drop", &[(out, types::I64)], None)?;
                    let unwind = lower.blocks[*unwind as usize];
                    lower.fb.ins().jump(unwind, &[]);
                }
                Terminator::Raise {
                    message,
                    target,
                    destination,
                    ..
                } => {
                    if lower.lang_err.is_none() {
                        return Err(unsupported(
                            "mn.invoke",
                            "language-error unwind is supported by AV",
                        ));
                    }
                    // Same-frame delivery: the owned message moves into the
                    // handler slot (the source empties — no double free).
                    let dst = lower.addr(*destination);
                    let src = lower.addr(*message);
                    lower.checked("mn_coll_move", &[(dst, types::I64), (src, types::I64)])?;
                    let target = lower.blocks[*target as usize];
                    lower.fb.ins().jump(target, &[]);
                }
                Terminator::LangFail { message, .. } if lower.lang_err.is_some() => {
                    // PLAN-1170 T-03: the message moves into the link's
                    // language-error record; the frame is swept without it.
                    lower.lang_put(*message)?;
                    if let Some(frame) = frame {
                        if !TEST_OMIT_FRAME_FREE.with(|flag| flag.get()) {
                            lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
                        }
                    }
                    let fail = lower.lang_fail;
                    lower.fb.ins().jump(fail, &[]);
                }
                Terminator::LangFail { .. } => {
                    if let Some(frame) = frame {
                        if !TEST_OMIT_FRAME_FREE.with(|flag| flag.get()) {
                            lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
                        }
                    }
                    let err = lower.fb.ins().iconst(types::I32, 9);
                    lower.fb.ins().jump(trap, &[err.into()]);
                }
            }
        }
        if lang_err {
            lower.lang_emit_raise_block(TEST_OMIT_FRAME_FREE.with(|flag| flag.get()))?;
        }
        if lang_err {
            // PLAN-1170 T-03: the failure return — zero values for the
            // unit's own result (the caller's `Invoke` selects its unwind
            // edge next).
            lower.fb.switch_to_block(lang_fail);
            let zero = lower.i64(0);
            let out = lower.output;
            lower.fb.ins().store(MemFlags::new(), zero, out, 0);
            lower.fb.ins().store(MemFlags::new(), zero, out, 8);
            lower.fb.ins().return_(&[]);
        }
        lower.fb.switch_to_block(trap);
        let error = lower.fb.block_params(trap)[0];
        lower.call("mn_coll_abort", &[(error, types::I32)], None)?;
        lower.fb.ins().trap(TrapCode::unwrap_user(1));
        lower.fb.seal_all_blocks();
        lower.fb.finalize();
    }
    emit::prepare_elf_data(target, &mut context);
    om.define_function(id, &mut context).map_err(backend)?;
    let bytes = om.finish().emit().map_err(backend)?;
    if bytes.len() > crate::config::MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "object-size",
            "collections COFF over budget".into(),
        ));
    }
    Ok(emit::UnitObject {
        symbol,
        bytes,
        imports,
    })
}

#[derive(Clone, Copy)]
enum SlotLoc {
    Managed(u32),
    ScalarStack(StackSlot),
    ScalarVar(Variable),
    BorrowedParam(Value),
}

/// PLAN-1583: non-owning scalar types whose `Cell.owned` is always 0 and
/// which never participate in heap refcounts, frame sweeps, or observe events.
pub fn is_plain_scalar_type(ty: &MirType) -> bool {
    matches!(
        ty,
        MirType::I32
            | MirType::Bool
            | MirType::I64
            | MirType::U64
            | MirType::F32
            | MirType::F64
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::Char
            | MirType::Unit
            | MirType::Nil
    )
}

/// PLAN-1583: exhaustive address-taken analysis for MIR slots. Any slot where
/// `Lower::addr(slot)` may be invoked is marked `true` so it receives a real
/// 16-byte stack/managed `Cell` rather than an SSA `Variable`.
fn collect_addr_taken_slots(m: &MirModule, f: &MirFunction) -> Vec<bool> {
    use MirInstr::*;
    let mut taken = vec![false; f.slots.len()];
    let mut mark = |s: SlotId| {
        if let Some(flag) = taken.get_mut(s as usize) {
            *flag = true;
        }
    };
    let is_scalar_slot = |s: SlotId| {
        f.slots
            .get(s as usize)
            .is_some_and(|sl| is_plain_scalar_type(&m.types[sl.ty as usize]))
    };
    for (bi, b) in f.blocks.iter().enumerate() {
        for instr in &b.instrs {
            match instr {
                GlobalGet { dst, .. } | GlobalTake { dst, .. } => mark(*dst),
                GlobalSet { src, .. } => mark(*src),
                Const { dst, value } => {
                    if matches!(m.consts[*value as usize], MirConst::Str(_)) {
                        mark(*dst);
                    }
                }
                Copy { dst, src } | Move { dst, src } | Clone { dst, src } => {
                    if !(is_scalar_slot(*dst) && is_scalar_slot(*src)) {
                        mark(*dst);
                        mark(*src);
                    }
                }
                Bin { .. } | Un { .. } | Conv { .. } => {}
                CharToCodepoint { .. } | CharFromCodepoint { .. } => {}
                StrLen { .. }
                | StrLenBytes { .. }
                | StrCharAt { .. }
                | StrCmp { .. }
                | StrFind { .. }
                | Trace { .. } => {}
                StrTrim { dst, .. }
                | StrUpper { dst, .. }
                | StrLower { dst, .. }
                | StrSlice { dst, .. }
                | StrConcat { dst, .. }
                | StrToOwned { dst, .. }
                | StrFromChar { dst, .. }
                | TextDisplay { dst, .. } => mark(*dst),
                View { dst, .. } => mark(*dst),
                MutRef { dst, .. } => mark(*dst),
                BorrowEnd { token } => {
                    if !is_scalar_slot(*token) {
                        mark(*token);
                    }
                }
                Drop { slot } => {
                    if !is_scalar_slot(*slot) {
                        mark(*slot);
                    }
                }
                Aggregate { dst, operands, .. } => {
                    mark(*dst);
                    for s in operands {
                        mark(*s);
                    }
                }
                FieldGet { dst, .. } | FieldMove { dst, .. } => mark(*dst),
                FieldSet { value, .. } | ListFieldSet { value, .. } => mark(*value),
                ListNew { dst, .. } => mark(*dst),
                ArrayNew { dst, elems, .. } => {
                    mark(*dst);
                    for e in elems {
                        mark(*e);
                    }
                }
                ListLen { .. } | ListCap { .. } => {}
                ListGet { dst, .. }
                | ListRemove { dst, .. }
                | ListFieldGet { dst, .. }
                | ListFieldView { dst, .. }
                | ListPlace { dst, .. }
                | PlaceGet { dst, .. } => mark(*dst),
                ListPush { value, .. } | ListInsert { value, .. } | ListSet { value, .. } => {
                    mark(*value);
                }
                PlaceSet { place, value } => {
                    mark(*place);
                    mark(*value);
                }
                VariantPack { dst, payload, .. } => {
                    mark(*dst);
                    if let Some(p) = payload {
                        mark(*p);
                    }
                }
                VariantSwitch { root, payload, .. } => {
                    mark(*root);
                    if let Some(p) = payload {
                        mark(*p);
                    }
                }
                VariantDisc { .. } | VariantGuard { .. } => {}
                VariantProject { dst, .. } => mark(*dst),
                Call { dst, args, .. } => {
                    mark(*dst);
                    for s in args {
                        mark(*s);
                    }
                }
                CreateClosure { dst, captures, .. } => {
                    if !captures.is_empty() {
                        mark(*dst);
                        for cap in captures {
                            mark(cap.src);
                        }
                    }
                }
                CallClosure { dst, closure, args } => {
                    mark(*dst);
                    mark(*closure);
                    for s in args {
                        mark(*s);
                    }
                }
                EnvGet { dst, .. } => mark(*dst),
                DynPack { dst, src } => {
                    mark(*dst);
                    mark(*src);
                }
                DynIs { .. } => {}
                DynTake { dst, .. } => mark(*dst),
                ObjectNew { dst, keys, vals } => {
                    mark(*dst);
                    for k in keys {
                        mark(*k);
                    }
                    for v in vals {
                        mark(*v);
                    }
                }
                ObjectGet { dst, key, .. } => {
                    mark(*dst);
                    mark(*key);
                }
                ObjectSet { key, value, .. } => {
                    mark(*key);
                    mark(*value);
                }
                ForeignCall { dst, args, .. }
                | PlatformCall { dst, args, .. }
                | HttpCall { dst, args, .. } => {
                    mark(*dst);
                    for s in args {
                        mark(*s);
                    }
                }
                HostCall { arg, .. } => mark(*arg),
                SchedSpawn { dst, args, .. } => {
                    mark(*dst);
                    for s in args {
                        mark(*s);
                    }
                }
                SchedGo { args, .. } => {
                    for s in args {
                        mark(*s);
                    }
                }
                SchedSend { msg, .. } => mark(*msg),
                SchedAsk { dst, msg, .. } => {
                    mark(*dst);
                    mark(*msg);
                }
                SchedReply { value } => mark(*value),
                SchedAwait { dst, .. }
                | SchedFuture { dst, .. }
                | SchedRecv { dst }
                | SchedPort { dst }
                | SchedStopping { dst } => mark(*dst),
                SchedStop { .. } | SchedSleep { .. } | SchedDetach { .. } => {}
            }
        }
        match &b.term {
            Terminator::Jump { .. } | Terminator::Branch { .. } => {}
            Terminator::Return { value } => {
                if !is_scalar_slot(*value) {
                    mark(*value);
                }
            }
            Terminator::Invoke { message, .. } => {
                mark(*message);
                if let Some(res) = invoke_result_slot(m, bi) {
                    mark(res);
                }
            }
            Terminator::Raise {
                message,
                destination,
                ..
            } => {
                mark(*message);
                mark(*destination);
            }
            Terminator::LangFail { message, .. } => mark(*message),
        }
    }
    taken
}

/// PLAN-1583: true when container param `param_slot` (`List`/`Array`/`Variant`)
/// is never written, moved out, dropped, returned, captured, or sent inside
/// `f`, so it can alias the caller's live `*const Cell` (`params[i]`) without
/// `mn_coll_share` at entry or `mn_coll_frame_leave` decrement at exit.
fn can_borrow_container_param(m: &MirModule, f: &MirFunction, param_slot: SlotId) -> bool {
    use MirInstr::*;
    let Some(slot) = f.slots.get(param_slot as usize) else {
        return false;
    };
    if slot.kind != SlotKind::Param {
        return false;
    }
    if !matches!(
        m.types[slot.ty as usize],
        MirType::List(_) | MirType::Array(_) | MirType::Variant(_)
    ) {
        return false;
    }
    for b in &f.blocks {
        for instr in &b.instrs {
            let ok = match instr {
                ListLen { dst, .. } | ListCap { dst, .. } => *dst != param_slot,
                ListGet { dst, index, .. }
                | ListPlace { dst, index, .. }
                | ListFieldGet { dst, index, .. }
                | ListFieldView { dst, index, .. } => *dst != param_slot && *index != param_slot,
                ListPush { value, .. } => *value != param_slot,
                ListInsert { index, value, .. }
                | ListSet { index, value, .. }
                | ListFieldSet { index, value, .. } => *index != param_slot && *value != param_slot,
                ListRemove { dst, index, .. } => *dst != param_slot && *index != param_slot,
                VariantDisc { dst, .. } | VariantGuard { dst, .. } => *dst != param_slot,
                Copy { dst, .. } | Clone { dst, .. } => *dst != param_slot,
                Call { dst, .. } => {
                    // Callees always receive List/Array/Variant params via
                    // read-only `*const Cell` (`mn_coll_share` or borrowed).
                    *dst != param_slot
                }
                // Any other instruction must NOT mention `param_slot` at all.
                Move { dst, src } => *dst != param_slot && *src != param_slot,
                GlobalGet { dst, .. } | GlobalTake { dst, .. } => *dst != param_slot,
                GlobalSet { dst, src, .. } => *dst != param_slot && *src != param_slot,
                Const { dst, .. } => *dst != param_slot,
                Bin { dst, lhs, rhs, .. } => {
                    *dst != param_slot && *lhs != param_slot && *rhs != param_slot
                }
                Un { dst, operand, .. } => *dst != param_slot && *operand != param_slot,
                Conv { dst, src, .. }
                | View { dst, src }
                | MutRef { dst, src }
                | DynPack { dst, src }
                | DynIs { dst, src, .. }
                | DynTake { dst, src, .. }
                | TextDisplay { dst, src } => *dst != param_slot && *src != param_slot,
                StrToOwned { dst, view } => *dst != param_slot && *view != param_slot,
                StrFromChar { dst, ch } | CharToCodepoint { dst, ch } => {
                    *dst != param_slot && *ch != param_slot
                }
                CharFromCodepoint { dst, code } => *dst != param_slot && *code != param_slot,
                BorrowEnd { token } => *token != param_slot,
                Drop { slot } => *slot != param_slot,
                Trace { .. } => true,
                StrLen { dst, view }
                | StrLenBytes { dst, view }
                | StrTrim { dst, view }
                | StrUpper { dst, view }
                | StrLower { dst, view } => *dst != param_slot && *view != param_slot,
                StrCharAt { dst, view, index } => {
                    *dst != param_slot && *view != param_slot && *index != param_slot
                }
                StrSlice {
                    dst,
                    view,
                    start,
                    end,
                } => {
                    *dst != param_slot
                        && *view != param_slot
                        && *start != param_slot
                        && *end != param_slot
                }
                StrConcat { dst, lhs, rhs } | StrCmp { dst, lhs, rhs, .. } => {
                    *dst != param_slot && *lhs != param_slot && *rhs != param_slot
                }
                StrFind {
                    dst,
                    text,
                    pattern,
                    start,
                } => {
                    *dst != param_slot
                        && *text != param_slot
                        && *pattern != param_slot
                        && *start != param_slot
                }
                FieldGet { dst, base, .. } => *dst != param_slot && *base != param_slot,
                FieldMove { dst, root, .. } => *dst != param_slot && *root != param_slot,
                FieldSet { root, value, .. } => *root != param_slot && *value != param_slot,
                Aggregate { dst, operands, .. } => {
                    *dst != param_slot && !operands.contains(&param_slot)
                }
                ListNew { dst, .. } => *dst != param_slot,
                ArrayNew { dst, elems, .. } => *dst != param_slot && !elems.contains(&param_slot),
                PlaceGet { dst, src } => *dst != param_slot && *src != param_slot,
                PlaceSet { place, value } => *place != param_slot && *value != param_slot,
                VariantPack { dst, payload, .. } => {
                    *dst != param_slot && *payload != Some(param_slot)
                }
                VariantSwitch { root, payload, .. } => {
                    *root != param_slot && *payload != Some(param_slot)
                }
                VariantProject { dst, root, .. } => *dst != param_slot && *root != param_slot,
                CreateClosure { dst, captures, .. } => {
                    *dst != param_slot && captures.iter().all(|c| c.src != param_slot)
                }
                CallClosure { dst, closure, args } => {
                    *dst != param_slot && *closure != param_slot && !args.contains(&param_slot)
                }
                EnvGet { dst, .. } => *dst != param_slot,
                ObjectNew { dst, keys, vals } => {
                    *dst != param_slot && !keys.contains(&param_slot) && !vals.contains(&param_slot)
                }
                ObjectGet { dst, obj, key, .. } => {
                    *dst != param_slot && *obj != param_slot && *key != param_slot
                }
                ObjectSet { obj, key, value } => {
                    *obj != param_slot && *key != param_slot && *value != param_slot
                }
                ForeignCall { dst, args, .. }
                | PlatformCall { dst, args, .. }
                | HttpCall { dst, args, .. } => *dst != param_slot && !args.contains(&param_slot),
                HostCall { arg, .. } => *arg != param_slot,
                SchedSpawn { dst, args, .. } => *dst != param_slot && !args.contains(&param_slot),
                SchedGo { args, .. } => !args.contains(&param_slot),
                SchedSend { handle, msg } => *handle != param_slot && *msg != param_slot,
                SchedAsk { dst, handle, msg } => {
                    *dst != param_slot && *handle != param_slot && *msg != param_slot
                }
                SchedReply { value } => *value != param_slot,
                SchedStop { handle } => *handle != param_slot,
                SchedDetach { future } => *future != param_slot,
                SchedSleep { ms } => *ms != param_slot,
                SchedAwait { dst, future } => *dst != param_slot && *future != param_slot,
                SchedFuture { dst, closure } => *dst != param_slot && *closure != param_slot,
                SchedRecv { dst } | SchedPort { dst } | SchedStopping { dst } => *dst != param_slot,
            };
            if !ok {
                return false;
            }
        }
        let term_ok = match &b.term {
            Terminator::Jump { .. } => true,
            Terminator::Branch { cond, .. } => *cond != param_slot,
            Terminator::Return { value } => *value != param_slot,
            Terminator::Invoke { message, .. } => *message != param_slot,
            Terminator::Raise {
                message,
                destination,
                ..
            } => *message != param_slot && *destination != param_slot,
            Terminator::LangFail { message, .. } => *message != param_slot,
        };
        if !term_ok {
            return false;
        }
    }
    true
}

/// PLAN-1583: true when `transfer_arg(s)` will stage a non-owned `Record` into
/// `self.scratch + 1`.
fn transfer_uses_scratch(m: &MirModule, f: &MirFunction, s: SlotId) -> bool {
    let ty = f.slots[s as usize].ty;
    !ace_av_core::ownership::type_is_owned(m, ty)
        && matches!(m.types[ty as usize], MirType::Record(_))
}

/// PLAN-1583: exact scratch cell count needed in the managed frame.
fn needed_scratch_cells(m: &MirModule, f: &MirFunction, lang_err: bool) -> u32 {
    use MirInstr::*;
    if lang_err {
        return 7;
    }
    for b in &f.blocks {
        for instr in &b.instrs {
            let needs = match instr {
                FieldGet { .. }
                | FieldMove { .. }
                | ListFieldGet { .. }
                | ListFieldView { .. }
                | ListFieldSet { .. }
                | ObjectNew { .. }
                | DynPack { .. } => true,
                FieldSet { path, value, .. } => {
                    path.len() > 1 || transfer_uses_scratch(m, f, *value)
                }
                ListPush { value, .. }
                | ListInsert { value, .. }
                | ListSet { value, .. }
                | PlaceSet { value, .. }
                | ObjectSet { value, .. } => transfer_uses_scratch(m, f, *value),
                Aggregate { operands, .. } => {
                    operands.iter().any(|s| transfer_uses_scratch(m, f, *s))
                }
                ArrayNew { elems, .. } => elems.iter().any(|s| transfer_uses_scratch(m, f, *s)),
                VariantPack { payload, .. } | VariantSwitch { payload, .. } => {
                    payload.is_some_and(|s| transfer_uses_scratch(m, f, s))
                }
                _ => false,
            };
            if needs {
                return 2;
            }
        }
    }
    0
}

/// PLAN-1583: frameless predicate for units that own zero managed cells and
/// need zero scratch cells (and have no `lang_err` edges or leak-probe flag).
/// Because the unit owns zero heap resources, omitting `mn_coll_frame_open(0)`
/// and `mn_coll_frame_leave` preserves abort/unwind cleanup and zero-leak
/// invariants while eliminating per-call frame registration overhead on
/// zero-allocation helpers and parser rules.
fn is_frameless_unit(
    m: &MirModule,
    f: &MirFunction,
    lang_err: bool,
    managed_slot_count: u32,
    needed_scratch: u32,
) -> bool {
    if lang_err || managed_slot_count != 0 || needed_scratch != 0 {
        return false;
    }
    if TEST_OMIT_FRAME_FREE.with(|flag| flag.get()) {
        return false;
    }
    let is_scalar_slot = |s: SlotId| {
        f.slots
            .get(s as usize)
            .is_some_and(|sl| is_plain_scalar_type(&m.types[sl.ty as usize]))
    };
    for b in &f.blocks {
        let term_ok = match &b.term {
            Terminator::Jump { .. } | Terminator::Branch { .. } => true,
            Terminator::Return { value } => is_scalar_slot(*value),
            Terminator::Invoke { .. } | Terminator::Raise { .. } | Terminator::LangFail { .. } => {
                false
            }
        };
        if !term_ok {
            return false;
        }
    }
    true
}

struct Lower<'a, 'b> {
    fb: FunctionBuilder<'a>,
    om: &'b mut ObjectModule,
    m: &'b MirModule,
    call_conv: CallConv,
    blocks: Vec<Block>,
    trap: Block,
    cells: Value,
    output: Value,
    helpers: BTreeMap<&'static str, FuncRef>,
    literals: BTreeMap<u32, cranelift_module::DataId>,
    import_refs: Vec<FuncRef>,
    scratch: u32,
    managed_slot_count: u32,
    slot_locs: Vec<SlotLoc>,
    descriptors: Vec<crate::collections_layout::Descriptor>,
    /// PLAN-1170 T-03: the link's language-error record address (`None` on
    /// every frozen admission — that emission stays byte-identical).
    lang_err: Option<Value>,
    /// PLAN-1170 T-03: the shared failure return of a language-error unit.
    lang_fail: Block,
    /// PLAN-1170 T-03: the `Invoke` in flight while the current block is
    /// emitted, `(unwind block, result slot, index slot, message slot)` — set
    /// only when the block's last instruction is a list access.
    lang_invoke: Option<(u32, SlotId, SlotId, SlotId)>,
    /// PLAN-1170 T-03: unique-name counter of the staged message literals.
    lang_lit: u32,
    /// PLAN-1170 T-03: the index slot of the list access being emitted.
    lang_invoke_index: Option<SlotId>,
    /// PLAN-1170 T-03: is the block being emitted guarded by an `Invoke`?
    lang_under_invoke: bool,
    /// PLAN-1170 T-03: the frame header (`mn_coll_frame_leave`) and the
    /// shared cross-frame raise exit of a language-error unit (created on
    /// first use): leave the frame, then answer zero values.
    lang_frame: Option<Value>,
    lang_raise: Option<Block>,
    sched_callees: &'b [CollSchedCallee],
    sched_callee_refs: BTreeMap<u32, FuncRef>,
    may_be_sched_empty: Vec<bool>,
    verified_slots: Vec<bool>,
}

fn reads_of(instruction: &MirInstr) -> Vec<SlotId> {
    use MirInstr::*;
    match instruction {
        Copy { src, .. }
        | Move { src, .. }
        | Clone { src, .. }
        | View { src, .. }
        | ListLen { src, .. }
        | VariantGuard { src, .. }
        | DynPack { src, .. }
        | DynIs { src, .. }
        | DynTake { src, .. }
        | GlobalSet { src, .. } => vec![*src],
        ListPlace { base, index, .. } => vec![*base, *index],
        ObjectNew { keys, vals, .. } => keys.iter().chain(vals).copied().collect(),
        ObjectGet { obj, key, .. } => vec![*obj, *key],
        ObjectSet { obj, key, value } => vec![*obj, *key, *value],
        PlaceGet { src, .. } => vec![*src],
        PlaceSet { place, value } => vec![*place, *value],
        BorrowEnd { .. } => vec![],
        Drop { slot } => vec![*slot],
        StrLen { view, .. } => vec![*view],
        StrCmp { lhs, rhs, .. } => vec![*lhs, *rhs],
        FieldGet { base, .. } | FieldMove { root: base, .. } => vec![*base],
        FieldSet { root, value, .. } => vec![*root, *value],
        Aggregate { operands, .. } | Call { args: operands, .. } => operands.clone(),
        ListPush { root, value } | ListInsert { root, value, .. } | ListSet { root, value, .. } => {
            vec![*root, *value]
        }
        ListGet { base, .. } | ListFieldGet { base, .. } => vec![*base],
        StrFind {
            text,
            pattern,
            start,
            ..
        } => vec![*text, *pattern, *start],
        StrTrim { view, .. } | StrUpper { view, .. } => vec![*view],
        ListFieldView { base, index, .. } => vec![*base, *index],
        ListRemove { root, .. } | VariantProject { root, .. } => vec![*root],
        VariantPack { payload, .. } => payload.iter().copied().collect(),
        VariantSwitch { payload, .. } => payload.iter().copied().collect(),
        _ => vec![],
    }
}

fn dst_and_bind(instruction: &MirInstr) -> Option<(SlotId, bool)> {
    use MirInstr::*;
    let dst = match instruction {
        Const { dst, .. }
        | Copy { dst, .. }
        | Move { dst, .. }
        | Clone { dst, .. }
        | View { dst, .. }
        | Aggregate { dst, .. }
        | FieldGet { dst, .. }
        | FieldMove { dst, .. }
        | ArrayNew { dst, .. }
        | ListNew { dst, .. }
        | ListGet { dst, .. }
        | ListRemove { dst, .. }
        | ListFieldGet { dst, .. }
        | ListPlace { dst, .. }
        | PlaceGet { dst, .. }
        | VariantPack { dst, .. }
        | VariantProject { dst, .. }
        | Call { dst, .. }
        | DynPack { dst, .. }
        | DynTake { dst, .. }
        | ObjectNew { dst, .. }
        | ObjectGet { dst, .. }
        | GlobalGet { dst, .. }
        | GlobalTake { dst, .. }
        | StrSlice { dst, .. }
        | StrConcat { dst, .. }
        | StrFromChar { dst, .. }
        | TextDisplay { dst, .. }
        | StrToOwned { dst, .. }
        | StrTrim { dst, .. }
        | StrUpper { dst, .. }
        | ListFieldView { dst, .. } => Some(*dst),
        VariantSwitch { root, .. } => Some(*root),
        _ => None,
    }?;
    let bind = matches!(
        instruction,
        Const { .. }
            | Aggregate { .. }
            | ArrayNew { .. }
            | ListNew { .. }
            | VariantPack { .. }
            | VariantSwitch { .. }
            | DynPack { .. }
            | ObjectNew { .. }
            | StrSlice { .. }
            | StrConcat { .. }
            | StrFromChar { .. }
            | TextDisplay { .. }
            | StrToOwned { .. }
            | StrUpper { .. }
            | StrTrim { .. }
    );
    Some((dst, bind))
}

fn invalidated_slots(m: &MirModule, instr: &MirInstr) -> Vec<SlotId> {
    use MirInstr::*;
    let f = &m.funcs[0];
    let mut out = Vec::new();
    match instr {
        ForeignCall { dst, .. }
        | SchedSpawn { dst, .. }
        | SchedAsk { dst, .. }
        | SchedAwait { dst, .. }
        | SchedFuture { dst, .. }
        | SchedRecv { dst }
        | SchedPort { dst }
        | SchedStopping { dst }
        | PlatformCall { dst, .. }
        | HttpCall { dst, .. }
        | GlobalGet { dst, .. }
        | GlobalTake { dst, .. }
        | GlobalSet { dst, .. }
        | Const { dst, .. }
        | Copy { dst, .. }
        | Bin { dst, .. }
        | Un { dst, .. }
        | Conv { dst, .. }
        | FieldGet { dst, .. }
        | Clone { dst, .. }
        | View { dst, .. }
        | MutRef { dst, .. }
        | StrLen { dst, .. }
        | StrLenBytes { dst, .. }
        | StrFind { dst, .. }
        | StrTrim { dst, .. }
        | StrUpper { dst, .. }
        | StrLower { dst, .. }
        | StrCharAt { dst, .. }
        | StrSlice { dst, .. }
        | StrConcat { dst, .. }
        | StrToOwned { dst, .. }
        | StrFromChar { dst, .. }
        | StrCmp { dst, .. }
        | CharToCodepoint { dst, .. }
        | CharFromCodepoint { dst, .. }
        | ArrayNew { dst, .. }
        | ListNew { dst, .. }
        | ListLen { dst, .. }
        | ListCap { dst, .. }
        | ListGet { dst, .. }
        | ListRemove { dst, .. }
        | ListFieldGet { dst, .. }
        | ListFieldView { dst, .. }
        | VariantDisc { dst, .. }
        | VariantGuard { dst, .. }
        | VariantProject { dst, .. }
        | ListPlace { dst, .. }
        | PlaceGet { dst, .. }
        | EnvGet { dst, .. }
        | DynPack { dst, .. }
        | DynIs { dst, .. }
        | DynTake { dst, .. }
        | ObjectNew { dst, .. }
        | ObjectGet { dst, .. }
        | TextDisplay { dst, .. } => out.push(*dst),
        Move { dst, src } => {
            out.push(*dst);
            out.push(*src);
        }
        FieldMove { dst, root, .. } => {
            out.push(*dst);
            out.push(*root);
        }
        Drop { slot } | BorrowEnd { token: slot } => out.push(*slot),
        FieldSet { value, .. }
        | ListPush { value, .. }
        | ListInsert { value, .. }
        | ListSet { value, .. }
        | ListFieldSet { value, .. }
        | ObjectSet { value, .. } => out.push(*value),
        Aggregate { dst, operands, .. } => {
            out.push(*dst);
            out.extend_from_slice(operands);
        }
        VariantPack { dst, payload, .. } => {
            out.push(*dst);
            if let Some(p) = payload {
                out.push(*p);
            }
        }
        ArrayNew { dst, elems, .. } => {
            out.push(*dst);
            out.extend_from_slice(elems);
        }
        VariantSwitch { root, payload, .. } => {
            out.push(*root);
            if let Some(p) = payload {
                out.push(*p);
            }
        }
        PlaceSet { place, value } => {
            out.push(*place);
            out.push(*value);
        }
        CreateClosure { dst, captures, .. } => {
            out.push(*dst);
            for c in captures {
                out.push(c.src);
            }
        }
        Call { dst, args, .. } | CallClosure { dst, args, .. } => {
            out.push(*dst);
            for &a in args {
                let ty = f.slots[a as usize].ty;
                if ace_av_core::ownership::type_is_owned(m, ty)
                    && !matches!(
                        m.types[ty as usize],
                        MirType::List(_) | MirType::Array(_) | MirType::Variant(_)
                    )
                {
                    out.push(a);
                }
            }
        }
        SchedSend { .. }
        | SchedReply { .. }
        | SchedStop { .. }
        | SchedSleep { .. }
        | SchedDetach { .. }
        | SchedGo { .. }
        | HostCall { .. }
        | Trace { .. } => {}
    }
    out
}

fn can_propagate_desc(
    m: &MirModule,
    layouts: &[crate::collections_layout::Descriptor],
    may_be_sched_empty: &[bool],
    instr: &MirInstr,
    verified: &[bool],
) -> bool {
    match instr {
        MirInstr::Copy { dst, src } | MirInstr::Move { dst, src } | MirInstr::View { dst, src } => {
            let src_ok = verified.get(*src as usize).copied().unwrap_or(false);
            let src_empty = may_be_sched_empty
                .get(*src as usize)
                .copied()
                .unwrap_or(false);
            let dst_empty = may_be_sched_empty
                .get(*dst as usize)
                .copied()
                .unwrap_or(false);
            if !src_ok || src_empty || dst_empty {
                return false;
            }
            let d_ty = m.funcs[0].slots[*dst as usize].ty as usize;
            let s_ty = m.funcs[0].slots[*src as usize].ty as usize;
            let dd = &layouts[d_ty];
            let sd = &layouts[s_ty];
            dd.kind != 0 && dd.kind == sd.kind && dd.arity == sd.arity && dd.words() == sd.words()
        }
        _ => false,
    }
}

fn compute_verified_in(
    m: &MirModule,
    layouts: &[crate::collections_layout::Descriptor],
    lang_err: bool,
    may_be_sched_empty: &[bool],
) -> Vec<Vec<bool>> {
    let f = &m.funcs[0];
    let n_blocks = f.blocks.len();
    let n_slots = f.slots.len();
    let mut entry_in = vec![false; n_slots];
    for (i, slot) in f.slots.iter().enumerate() {
        if slot.kind == SlotKind::Param
            && layouts[slot.ty as usize].kind != 0
            && !may_be_sched_empty.get(i).copied().unwrap_or(false)
        {
            entry_in[i] = true;
        }
    }
    let mut in_v = vec![vec![true; n_slots]; n_blocks];
    let entry_idx = f.entry as usize;
    if entry_idx < n_blocks {
        in_v[entry_idx] = entry_in;
    }
    let mut visited = vec![false; n_blocks];
    if entry_idx < n_blocks {
        visited[entry_idx] = true;
    }
    let mut changed = true;
    while changed {
        changed = false;
        for bi in 0..n_blocks {
            if !visited[bi] {
                continue;
            }
            let mut cur = in_v[bi].clone();
            for instr in &f.blocks[bi].instrs {
                for r in reads_of(instr) {
                    let ri = r as usize;
                    if layouts[f.slots[ri].ty as usize].kind != 0
                        && !may_be_sched_empty.get(ri).copied().unwrap_or(false)
                    {
                        cur[ri] = true;
                    }
                }
                let prop = can_propagate_desc(m, layouts, may_be_sched_empty, instr, &cur);
                for s in invalidated_slots(m, instr) {
                    if let Some(v) = cur.get_mut(s as usize) {
                        *v = false;
                    }
                }
                if let Some((dst, bind)) = dst_and_bind(instr) {
                    let di = dst as usize;
                    let kind_nz = layouts[f.slots[di].ty as usize].kind != 0;
                    if kind_nz && !may_be_sched_empty.get(di).copied().unwrap_or(false) {
                        let pending_after_call = lang_err
                            && matches!(
                                instr,
                                MirInstr::Call { .. } | MirInstr::CallClosure { .. }
                            );
                        if (prop && !bind) || !pending_after_call {
                            cur[di] = true;
                        } else {
                            cur[di] = false;
                        }
                    }
                }
            }
            let merge = |succ: usize,
                         src: &[bool],
                         visited: &mut [bool],
                         in_v: &mut [Vec<bool>],
                         changed: &mut bool| {
                if succ >= visited.len() {
                    return;
                }
                if !visited[succ] {
                    visited[succ] = true;
                    in_v[succ] = src.to_vec();
                    *changed = true;
                } else {
                    for k in 0..src.len() {
                        if in_v[succ][k] && !src[k] {
                            in_v[succ][k] = false;
                            *changed = true;
                        }
                    }
                }
            };
            match &f.blocks[bi].term {
                Terminator::Jump { target } => {
                    merge(
                        *target as usize,
                        &cur,
                        &mut visited,
                        &mut in_v,
                        &mut changed,
                    );
                }
                Terminator::Branch { then, else_, .. } => {
                    merge(*then as usize, &cur, &mut visited, &mut in_v, &mut changed);
                    merge(*else_ as usize, &cur, &mut visited, &mut in_v, &mut changed);
                }
                Terminator::Invoke {
                    normal,
                    unwind,
                    message,
                } => {
                    merge(
                        *normal as usize,
                        &cur,
                        &mut visited,
                        &mut in_v,
                        &mut changed,
                    );
                    let mut cur_u = cur;
                    if let Some(v) = cur_u.get_mut(*message as usize) {
                        *v = false;
                    }
                    if let Some(r) = invoke_result_slot(m, bi) {
                        if let Some(v) = cur_u.get_mut(r as usize) {
                            *v = false;
                        }
                    }
                    merge(
                        *unwind as usize,
                        &cur_u,
                        &mut visited,
                        &mut in_v,
                        &mut changed,
                    );
                }
                Terminator::Raise {
                    target,
                    destination,
                    ..
                } => {
                    let mut cur_r = cur;
                    if let Some(v) = cur_r.get_mut(*destination as usize) {
                        *v = false;
                    }
                    merge(
                        *target as usize,
                        &cur_r,
                        &mut visited,
                        &mut in_v,
                        &mut changed,
                    );
                }
                Terminator::Return { .. } | Terminator::LangFail { .. } => {}
            }
        }
    }
    for bi in 0..n_blocks {
        if !visited[bi] {
            in_v[bi].fill(false);
        }
    }
    in_v
}

/// PLAN-1170 T-03: does the (whole) program carry a language-error edge? A
/// language unit of such a program propagates failures; every other program
/// keeps its frozen emission byte for byte.
pub fn module_has_error_edges(module: &MirModule) -> bool {
    module.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            matches!(
                b.term,
                Terminator::Invoke { .. } | Terminator::Raise { .. } | Terminator::LangFail { .. }
            )
        })
    })
}

/// PLAN-1170 T-03: the catchable index refusal of the collections runtime
/// (`mn_coll_list_get` / `mn_coll_place_mint` answer it for an out-of-range
/// index).
const LANG_INDEX_STATUS: i64 = -21;

/// PLAN-1170 T-03: the result slot of the fallible instruction the block
/// `bi`'s `Invoke` follows (`MirBlock::invoke_result_slot` is av-core-private).
fn invoke_result_slot(m: &MirModule, bi: usize) -> Option<SlotId> {
    {
        match m.funcs[0].blocks[bi].instrs.last()? {
            MirInstr::Call { dst, .. }
            | MirInstr::CallClosure { dst, .. }
            | MirInstr::ListGet { dst, .. }
            | MirInstr::ListPlace { dst, .. }
            | MirInstr::ObjectGet { dst, .. }
            | MirInstr::ForeignCall { dst, .. }
            | MirInstr::HttpCall { dst, .. }
            | MirInstr::SchedAwait { dst, .. } => Some(*dst),
            _ => None,
        }
    }
}

impl Lower<'_, '_> {
    /// PLAN-1170 T-03: the catchable list access guarded by the block's
    /// `Invoke`, if any: `(unwind block, result slot, index slot, message
    /// slot)`.
    fn lang_invoke_of(&self, bi: usize) -> Option<(u32, SlotId, SlotId, SlotId)> {
        if self.lang_err.is_none() {
            return None;
        }
        let block = &self.m.funcs[0].blocks[bi];
        let Terminator::Invoke {
            unwind, message, ..
        } = block.term
        else {
            return None;
        };
        match block.instrs.last()? {
            MirInstr::ListGet { dst, index, .. } | MirInstr::ListPlace { dst, index, .. } => {
                Some((unwind, *dst, *index, message))
            }
            _ => None,
        }
    }
    /// The address of the link's language-error record (one accessor call
    /// per unit, in the entry block — it dominates every later use).
    fn lang_error_address(&mut self) -> Result<Value, MnError> {
        self.call("mn_lang_error", &[], Some(types::I64))?
            .ok_or_else(|| backend("mn_lang_error returned no address"))
    }
    /// A `bool` value: is a language error pending in the record?
    fn lang_error_set(&mut self) -> Value {
        let record = self.lang_err.expect("language-error unit");
        let flag = self.fb.ins().load(types::I32, MemFlags::new(), record, 0);
        self.fb.ins().icmp_imm(IntCC::NotEqual, flag, 0)
    }
    fn managed_cell_index(&self, s: u32) -> u32 {
        if s >= self.scratch {
            self.managed_slot_count + (s - self.scratch)
        } else {
            match self.slot_locs[s as usize] {
                SlotLoc::Managed(idx) => idx,
                _ => unreachable!("slot {s} is not a managed frame cell"),
            }
        }
    }
    /// Move the pending message into the handler slot as a fresh owned TEXT
    /// node (the record clears); the slot's own descriptor binds it.
    fn lang_take(&mut self, message: SlotId) -> Result<(), MnError> {
        let record = self.lang_err.expect("language-error unit");
        let cells = self.cells;
        let index = self.i64(i64::from(self.managed_cell_index(message)));
        self.checked(
            "mn_coll_lang_take",
            &[
                (record, types::I64),
                (cells, types::I64),
                (index, types::I64),
            ],
        )?;
        self.check_slot(message, true)
    }
    /// Move an owned TEXT frame slot into the language-error record.
    fn lang_put(&mut self, message: SlotId) -> Result<(), MnError> {
        let record = self.lang_err.expect("language-error unit");
        let cells = self.cells;
        let index = self.i64(i64::from(self.managed_cell_index(message)));
        self.checked(
            "mn_coll_lang_put",
            &[
                (cells, types::I64),
                (index, types::I64),
                (record, types::I64),
            ],
        )?;
        Ok(())
    }
    /// A fresh owned literal in the staging cell `cell` (descriptor-free
    /// scratch).
    fn lang_literal(&mut self, cell: u32, bytes: &'static [u8]) -> Result<(), MnError> {
        self.lang_lit += 1;
        let id = self
            .om
            .declare_data(
                &format!("mn_lang_lit_{}", self.lang_lit),
                Linkage::Local,
                false,
                false,
            )
            .map_err(backend)?;
        let mut data = DataDescription::new();
        data.define(bytes.to_vec().into_boxed_slice());
        self.om.define_data(id, &data).map_err(backend)?;
        let global = self.om.declare_data_in_func(id, self.fb.func);
        let address = self.fb.ins().global_value(types::I64, global);
        let len = self.i32(bytes.len() as i32);
        let dst = self.addr(cell);
        self.checked(
            "mn_coll_literal",
            &[(dst, types::I64), (address, types::I64), (len, types::I32)],
        )?;
        Ok(())
    }
    fn lang_concat(&mut self, cell: u32, lhs: Value, rhs: Value) -> Result<(), MnError> {
        let dst = self.addr(cell);
        self.checked(
            "mn_coll_str_concat",
            &[(dst, types::I64), (lhs, types::I64), (rhs, types::I64)],
        )?;
        Ok(())
    }
    /// The cross-frame raise exit: the frame is swept (the message already
    /// left for the record) and the failure return answers zero values.
    fn lang_emit_raise_block(&mut self, omit_frame_free: bool) -> Result<(), MnError> {
        let Some(raise) = self.lang_raise.take() else {
            return Ok(());
        };
        self.fb.switch_to_block(raise);
        if !omit_frame_free {
            let frame = self.lang_frame.expect("language-error unit");
            self.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
        }
        let fail = self.lang_fail;
        self.fb.ins().jump(fail, &[]);
        Ok(())
    }

    /// Build `IndexError: index {i} out of range` (the AV text) into the
    /// language-error record.
    fn lang_index_message(&mut self, index: SlotId) -> Result<(), MnError> {
        // The staged nodes are scratch: nothing reads them through a typed
        // slot, so they carry no descriptor binding (a unit's type table
        // need not hold `Str` at all).
        // Five staging cells past the frame's own two.
        let base = self.scratch + 1;
        self.lang_literal(base, b"IndexError: index ")?;
        let head = self.bits(base);
        let shown = self.addr(base + 1);
        let index = self.scalar(index);
        let value = self.fb.ins().sextend(types::I64, index);
        let signed = self.i32(1);
        self.checked(
            "mn_coll_str_display",
            &[
                (shown, types::I64),
                (value, types::I64),
                (signed, types::I32),
            ],
        )?;
        let number = self.bits(base + 1);
        self.lang_concat(base + 2, head, number)?;
        self.lang_literal(base + 3, b" out of range")?;
        let head = self.bits(base + 2);
        let tail = self.bits(base + 3);
        self.lang_concat(base + 4, head, tail)?;
        self.lang_put(base + 4)
    }

    /// The guarded form: the message for the record, then the result slot
    /// emptied (it must look moved-out on the exceptional edge).
    fn lang_index_error(
        &mut self,
        index: SlotId,
        result: SlotId,
        message: SlotId,
    ) -> Result<(), MnError> {
        self.lang_index_message(index)?;
        self.lang_take(message)?;
        let out = self.addr(result);
        self.call("mn_coll_drop", &[(out, types::I64)], None)?;
        Ok(())
    }
    /// PLAN-1170 T-03 (D-1170-04): a list access in a language-error unit.
    /// The INDEX refusal becomes the AV message
    /// `IndexError: index {i} out of range` in the language-error record and
    /// unwinds — to the guarding `Invoke`'s exceptional edge (the result slot
    /// emptied), or — with none paused in this frame, exactly AV's
    /// `unwind_to_invoke(from_instruction = true)` — out of the frame toward
    /// the nearest handler. Every other negative status keeps the frozen
    /// trap.
    fn checked_index(&mut self, name: &'static str, args: &[(Value, Type)]) -> Result<(), MnError> {
        let guarded = self.lang_invoke;
        let index = self
            .lang_invoke_index
            .expect("the index slot of the list access");
        let status = self.call(name, args, Some(types::I32))?.unwrap();
        let okay = self
            .fb
            .ins()
            .icmp_imm(IntCC::SignedGreaterThanOrEqual, status, 0);
        let next = self.fb.create_block();
        let bad = self.fb.create_block();
        self.fb.ins().brif(okay, next, &[], bad, &[]);
        self.fb.switch_to_block(bad);
        let is_index = self
            .fb
            .ins()
            .icmp_imm(IntCC::Equal, status, LANG_INDEX_STATUS);
        let exceptional = self.fb.create_block();
        let trap = self.trap;
        self.fb
            .ins()
            .brif(is_index, exceptional, &[], trap, &[status.into()]);
        self.fb.switch_to_block(exceptional);
        match guarded {
            Some((unwind, result, _, message)) => {
                // Same frame: the message is delivered to the handler slot
                // and the record is spent (exactly the `Invoke` edge below).
                self.lang_index_error(index, result, message)?;
                let unwind = self.blocks[unwind as usize];
                self.fb.ins().jump(unwind, &[]);
            }
            None => {
                self.lang_index_message(index)?;
                let raise = self.lang_raise_block();
                self.fb.ins().jump(raise, &[]);
            }
        }
        self.fb.switch_to_block(next);
        Ok(())
    }

    fn coll_sched_callee(&mut self, callee: u32) -> Result<(Value, usize), MnError> {
        let info = self
            .sched_callees
            .get(callee as usize)
            .ok_or_else(|| {
                unsupported(
                    "sched-callee",
                    format!("scheduler callee index {callee} out of range"),
                )
            })?
            .clone();
        let func_ref = if let Some(r) = self.sched_callee_refs.get(&callee) {
            *r
        } else {
            let sig = signature_for(info.arity, self.call_conv);
            let id = self
                .om
                .declare_function(&info.symbol, Linkage::Import, &sig)
                .map_err(backend)?;
            let r = self.om.declare_func_in_func(id, self.fb.func);
            self.sched_callee_refs.insert(callee, r);
            r
        };
        let addr = self.fb.ins().func_addr(types::I64, func_ref);
        Ok((addr, info.arity))
    }

    fn coll_sched_arg_ptrs(&mut self, args: &[SlotId]) -> (Value, usize) {
        if args.is_empty() {
            return (self.i64(0), 0);
        }
        let slot = self.fb.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            (args.len() * 8) as u32,
            3,
        ));
        let base = self.fb.ins().stack_addr(types::I64, slot, 0);
        for (i, a) in args.iter().enumerate() {
            let ptr = self.addr(*a);
            self.fb
                .ins()
                .store(MemFlags::new(), ptr, base, (i * 8) as i32);
        }
        (base, args.len())
    }

    fn lang_raise_block(&mut self) -> Block {
        if let Some(b) = self.lang_raise {
            return b;
        }
        let b = self.fb.create_block();
        self.lang_raise = Some(b);
        b
    }
    fn check_bits(&mut self, bits: Value, ty: TypeIdx, bind: bool) -> Result<(), MnError> {
        let desc = self.descriptors[ty as usize].clone();
        if desc.kind == 0 {
            return Ok(());
        }
        let mut args = vec![(bits, types::I64)];
        args.push((self.i32(desc.kind as i32), types::I32));
        args.push((self.i32(desc.arity as i32), types::I32));
        for word in desc.words() {
            args.push((self.i64(word as i64), types::I64));
        }
        args.push((self.i32(bind as i32), types::I32));
        self.checked("mn_coll_type", &args)?;
        Ok(())
    }
    fn check_slot(&mut self, slot: SlotId, bind: bool) -> Result<(), MnError> {
        let sched_empty = self
            .may_be_sched_empty
            .get(slot as usize)
            .copied()
            .unwrap_or(false);
        if !bind
            && !sched_empty
            && self
                .verified_slots
                .get(slot as usize)
                .copied()
                .unwrap_or(false)
        {
            return Ok(());
        }
        let ty = self.m.funcs[0].slots[slot as usize].ty;
        if self.descriptors[ty as usize].kind != 0 {
            let bits = self.bits(slot);
            if !bind && sched_empty {
                let nonzero = self.fb.ins().icmp_imm(IntCC::NotEqual, bits, 0);
                let check_bb = self.fb.create_block();
                let after_bb = self.fb.create_block();
                self.fb.ins().brif(nonzero, check_bb, &[], after_bb, &[]);
                self.fb.switch_to_block(check_bb);
                self.check_bits(bits, ty, bind)?;
                self.fb.ins().jump(after_bb, &[]);
                self.fb.switch_to_block(after_bb);
            } else {
                self.check_bits(bits, ty, bind)?;
                if let Some(v) = self.verified_slots.get_mut(slot as usize) {
                    *v = true;
                }
            }
        }
        Ok(())
    }
    /// The float value of a cell word — an F32 rides the word's low 32
    /// bits, so a 64-bit word must be narrowed before the bitcast.
    /// PLAN-1170 T-03: every F32 site used to bitcast the whole i64 word
    /// (an invalid instruction the Cranelift verifier rejects).
    fn float_of(&mut self, fty: Type, bits: Value) -> Value {
        if fty == types::F32 {
            let narrow = self.fb.ins().ireduce(types::I32, bits);
            self.fb.ins().bitcast(types::F32, MemFlags::new(), narrow)
        } else {
            self.fb.ins().bitcast(fty, MemFlags::new(), bits)
        }
    }

    /// The cell word of a float value (the inverse of `float_of`).
    fn float_word(&mut self, value: Value, fty: Type) -> Value {
        if fty == types::F32 {
            let narrow = self.fb.ins().bitcast(types::I32, MemFlags::new(), value);
            self.fb.ins().uextend(types::I64, narrow)
        } else {
            self.fb.ins().bitcast(types::I64, MemFlags::new(), value)
        }
    }

    fn i64(&mut self, n: i64) -> Value {
        self.fb.ins().iconst(types::I64, n)
    }
    fn i32(&mut self, n: i32) -> Value {
        self.fb.ins().iconst(types::I32, n as i64)
    }
    fn addr(&mut self, s: u32) -> Value {
        if s >= self.scratch {
            let idx = self.managed_slot_count + (s - self.scratch);
            return self.fb.ins().iadd_imm(self.cells, idx as i64 * 16);
        }
        match self.slot_locs[s as usize] {
            SlotLoc::Managed(idx) => self.fb.ins().iadd_imm(self.cells, idx as i64 * 16),
            SlotLoc::ScalarStack(ss) => self.fb.ins().stack_addr(types::I64, ss, 0),
            SlotLoc::BorrowedParam(ptr) => ptr,
            SlotLoc::ScalarVar(_) => {
                unreachable!("PLAN-1583: addr() called on non-addr-taken ScalarVar slot {s}")
            }
        }
    }
    fn bits(&mut self, s: u32) -> Value {
        if s < self.scratch {
            if let SlotLoc::ScalarVar(var) = self.slot_locs[s as usize] {
                return self.fb.use_var(var);
            }
        }
        let a = self.addr(s);
        self.fb.ins().load(types::I64, MemFlags::new(), a, 0)
    }
    fn scalar(&mut self, s: u32) -> Value {
        let v = self.bits(s);
        self.fb.ins().ireduce(types::I32, v)
    }
    fn scalar_to(&mut self, s: u32, value: Value) {
        let bits = self.fb.ins().uextend(types::I64, value);
        if s < self.scratch {
            if let SlotLoc::ScalarVar(var) = self.slot_locs[s as usize] {
                self.fb.def_var(var, bits);
                return;
            }
        }
        let a = self.addr(s);
        self.fb.ins().store(MemFlags::new(), bits, a, 0);
    }
    /// PLAN-972 (T-03): full 64-bit cell-word store (typed scalar
    /// immediates wider than i32 — I64/U64 constants and typed results).
    fn word_to(&mut self, s: u32, value: Value) {
        if s < self.scratch {
            if let SlotLoc::ScalarVar(var) = self.slot_locs[s as usize] {
                self.fb.def_var(var, value);
                return;
            }
        }
        let a = self.addr(s);
        self.fb.ins().store(MemFlags::new(), value, a, 0);
    }
    fn call(
        &mut self,
        name: &'static str,
        args: &[(Value, Type)],
        result: Option<Type>,
    ) -> Result<Option<Value>, MnError> {
        let r = if let Some(r) = self.helpers.get(name) {
            *r
        } else {
            let sig = Signature {
                call_conv: self.call_conv,
                params: args.iter().map(|(_, ty)| AbiParam::new(*ty)).collect(),
                returns: result.into_iter().map(AbiParam::new).collect(),
            };
            let id = self
                .om
                .declare_function(name, Linkage::Import, &sig)
                .map_err(backend)?;
            let r = self.om.declare_func_in_func(id, self.fb.func);
            self.helpers.insert(name, r);
            r
        };
        let call = self
            .fb
            .ins()
            .call(r, &args.iter().map(|(v, _)| *v).collect::<Vec<_>>());
        Ok(result.map(|_| self.fb.inst_results(call)[0]))
    }
    fn guard(&mut self, okay: Value, error: Value) {
        let next = self.fb.create_block();
        self.fb
            .ins()
            .brif(okay, next, &[], self.trap, &[error.into()]);
        self.fb.switch_to_block(next);
    }
    fn checked(&mut self, name: &'static str, args: &[(Value, Type)]) -> Result<Value, MnError> {
        let result = self.call(name, args, Some(types::I32))?.unwrap();
        let okay = self
            .fb
            .ins()
            .icmp_imm(IntCC::SignedGreaterThanOrEqual, result, 0);
        self.guard(okay, result);
        Ok(result)
    }
    /// PLAN-1170 T-05: `find`'s answer — `-1` is an ordinary miss, every
    /// other negative word is a runtime status (trapped like `checked`).
    fn checked_find(&mut self, args: &[(Value, Type)]) -> Result<Value, MnError> {
        let result = self
            .call("mn_coll_str_find", args, Some(types::I32))?
            .unwrap();
        let okay = self
            .fb
            .ins()
            .icmp_imm(IntCC::SignedGreaterThanOrEqual, result, -1);
        self.guard(okay, result);
        Ok(result)
    }
    fn transfer_arg(&mut self, s: u32) -> Result<Value, MnError> {
        let ty = self.m.funcs[0].slots[s as usize].ty;
        let src = self.addr(s);
        if !ace_av_core::ownership::type_is_owned(self.m, ty)
            && matches!(self.m.types[ty as usize], MirType::Record(_))
        {
            let temp = self.addr(self.scratch + 1);
            self.checked("mn_coll_share", &[(temp, types::I64), (src, types::I64)])?;
            Ok(temp)
        } else {
            Ok(src)
        }
    }
    fn field(&mut self, dst: u32, base: u32, mut ty: TypeIdx, path: &[u16]) -> Result<(), MnError> {
        let temp = self.addr(self.scratch);
        let mut bits = self.bits(base);
        for &index in path {
            self.check_bits(bits, ty, false)?;
            let r = match &self.m.types[ty as usize] {
                MirType::Record(r) | MirType::RecordView(r) => r,
                _ => return Err(unsupported("field", "non-record field path")),
            };
            ty = r.fields[index as usize].ty;
            let index = self.i64(index as i64);
            self.checked(
                "mn_coll_field_get",
                &[(temp, types::I64), (bits, types::I64), (index, types::I64)],
            )?;
            bits = self.bits(self.scratch);
        }
        self.check_bits(bits, ty, false)?;
        let dst = self.addr(dst);
        self.checked("mn_coll_move", &[(dst, types::I64), (temp, types::I64)])?;
        Ok(())
    }
    fn instruction(&mut self, instruction: &MirInstr) -> Result<(), MnError> {
        use MirInstr::*;
        for slot in reads_of(instruction) {
            self.check_slot(slot, false)?;
        }
        let propagate_verified = can_propagate_desc(
            self.m,
            &self.descriptors,
            &self.may_be_sched_empty,
            instruction,
            &self.verified_slots,
        );
        for s in invalidated_slots(self.m, instruction) {
            if let Some(v) = self.verified_slots.get_mut(s as usize) {
                *v = false;
            }
        }
        self.instruction_inner(instruction)?;
        if let Some((dst, bind)) = dst_and_bind(instruction) {
            if propagate_verified && !bind {
                if let Some(v) = self.verified_slots.get_mut(dst as usize) {
                    *v = true;
                }
            } else {
                // PLAN-1170 T-03: a failed callee answers zero values, so its
                // result cell is not a value to check. Under the block's
                // `Invoke` the check is skipped (the exceptional edge takes over
                // right below); with no handler paused in this frame the
                // failure leaves the frame at once — exactly AV's
                // `unwind_to_invoke`, which pops a non-paused frame before any
                // further instruction of it runs.
                let pending_after_call = self.lang_err.is_some()
                    && matches!(instruction, Call { .. } | CallClosure { .. })
                    && self.descriptors[self.m.funcs[0].slots[dst as usize].ty as usize].kind != 0;
                if pending_after_call {
                    let set = self.lang_error_set();
                    let checked = self.fb.create_block();
                    let skip = self.fb.create_block();
                    self.fb.ins().brif(set, skip, &[], checked, &[]);
                    self.fb.switch_to_block(checked);
                    self.check_slot(dst, bind)?;
                    self.fb.ins().jump(skip, &[]);
                    self.fb.switch_to_block(skip);
                    if let Some(v) = self.verified_slots.get_mut(dst as usize) {
                        *v = false;
                    }
                } else {
                    self.check_slot(dst, bind)?;
                }
            }
        }
        Ok(())
    }
    fn erased_words(&self, ty: TypeIdx) -> [u64; 4] {
        if matches!(self.m.types[ty as usize], MirType::Object { .. }) {
            crate::collections_layout::erased_object_words()
        } else {
            self.descriptors[ty as usize].words()
        }
    }

    fn object_key_tag(&self, slot: SlotId) -> Result<i64, MnError> {
        let ty = self.m.funcs[0].slots[slot as usize].ty;
        match self.m.types[ty as usize] {
            MirType::Str | MirType::StrView => Ok(1),
            MirType::I32 => Ok(2),
            MirType::Bool => Ok(3),
            _ => Err(unsupported(
                "object-key",
                "object key must be text, I32 or Bool",
            )),
        }
    }

    fn object_set(
        &mut self,
        bits: Value,
        key: SlotId,
        value: SlotId,
        initializing: bool,
    ) -> Result<(), MnError> {
        let key_tag = self.object_key_tag(key)?;
        let mut args = vec![
            (bits, types::I64),
            (self.addr(key), types::I64),
            (self.i64(key_tag), types::I64),
        ];
        let ty = self.m.funcs[0].slots[value as usize].ty;
        for word in self.descriptors[ty as usize].words() {
            args.push((self.i64(word as i64), types::I64));
        }
        args.push((self.addr(value), types::I64));
        args.push((self.i64(i64::from(initializing)), types::I64));
        self.checked("mn_coll_object_set", &args)?;
        Ok(())
    }

    fn instruction_inner(&mut self, instruction: &MirInstr) -> Result<(), MnError> {
        use MirInstr::*;
        match instruction {
            GlobalGet { dst, global } | GlobalTake { dst, global } => {
                let cell = self.addr(*dst);
                let index = self.i64(i64::from(*global));
                let take = self.i32(i32::from(matches!(instruction, GlobalTake { .. })));
                self.checked(
                    "mn_coll_global_get",
                    &[(cell, types::I64), (index, types::I64), (take, types::I32)],
                )?;
            }
            GlobalSet { dst, global, src } => {
                let cell = self.addr(*src);
                let index = self.i64(i64::from(*global));
                let result = self.checked(
                    "mn_coll_global_set",
                    &[(cell, types::I64), (index, types::I64)],
                )?;
                self.scalar_to(*dst, result);
            }

            Const { dst, value } => match &self.m.consts[*value as usize] {
                MirConst::I32(n) => {
                    let v = self.i32(*n);
                    self.scalar_to(*dst, v);
                }
                MirConst::Bool(b) => {
                    let v = self.i32(*b as i32);
                    self.scalar_to(*dst, v);
                }
                // PLAN-972 (T-03): typed scalar constants ride the cell
                // word as exact-value immediates (loads narrow per use).
                MirConst::Char(c) => {
                    let v = self.i32(*c as u32 as i32);
                    self.scalar_to(*dst, v);
                }
                MirConst::I64(n) => {
                    let v = self.i64(*n);
                    self.word_to(*dst, v);
                }
                // PLAN-972 (T-09): float constants ride the cell word as
                // their raw IEEE bit pattern (loads bitcast to F32/F64).
                MirConst::F64Bits(n) => {
                    let v = self.i64(*n as i64);
                    self.word_to(*dst, v);
                }
                MirConst::F32Bits(n) => {
                    let v = self.i64(*n as i64);
                    self.word_to(*dst, v);
                }
                MirConst::U64(n) => {
                    let v = self.i64(*n as i64);
                    self.word_to(*dst, v);
                }
                MirConst::I8(n) => {
                    let v = self.i32(*n as i32);
                    self.scalar_to(*dst, v);
                }
                MirConst::U8(n) => {
                    let v = self.i32(*n as i32);
                    self.scalar_to(*dst, v);
                }
                MirConst::U32(n) => {
                    let v = self.i32(*n as i32);
                    self.scalar_to(*dst, v);
                }
                MirConst::Str(bytes) => {
                    let id = if let Some(id) = self.literals.get(value) {
                        *id
                    } else {
                        let id = self
                            .om
                            .declare_data(
                                &format!("mn_coll_lit_{value}"),
                                Linkage::Local,
                                false,
                                false,
                            )
                            .map_err(backend)?;
                        let mut data = DataDescription::new();
                        data.define(bytes.clone());
                        self.om.define_data(id, &data).map_err(backend)?;
                        self.literals.insert(*value, id);
                        id
                    };
                    let global = self.om.declare_data_in_func(id, self.fb.func);
                    let address = self.fb.ins().global_value(types::I64, global);
                    let dst = self.addr(*dst);
                    let len = self.i32(bytes.len() as i32);
                    self.checked(
                        "mn_coll_literal",
                        &[(dst, types::I64), (address, types::I64), (len, types::I32)],
                    )?;
                }
                MirConst::Nil => {
                    let nil = self.i64(0);
                    self.word_to(*dst, nil);
                }
            },
            Copy { dst, src } | Move { dst, src } | Clone { dst, src } => {
                let dst_ty = self.m.funcs[0].slots[*dst as usize].ty;
                let src_ty = self.m.funcs[0].slots[*src as usize].ty;
                if is_plain_scalar_type(&self.m.types[dst_ty as usize])
                    && is_plain_scalar_type(&self.m.types[src_ty as usize])
                {
                    if dst != src {
                        let bits = self.bits(*src);
                        self.word_to(*dst, bits);
                    }
                } else {
                    let (dst, src) = (self.addr(*dst), self.addr(*src));
                    let name = match instruction {
                        Clone { .. } => "mn_coll_clone",
                        Move { .. } => "mn_coll_move",
                        _ => "mn_coll_share",
                    };
                    self.checked(name, &[(dst, types::I64), (src, types::I64)])?;
                }
            }
            DynPack { dst, src } => {
                let ty = self.m.funcs[0].slots[*src as usize].ty;
                if matches!(self.m.types[ty as usize], MirType::StrView) {
                    // PLAN-1164 (T-03): a boxed `Dyn` value may outlive the frame
                    // (e.g. `if cond { "a" } else { "b" }` as a script tail result).
                    // Materialize a borrowed `StrView` into an owned TEXT node and
                    // bind its type descriptor before packing, so `mn_coll_dyn_pack`
                    // retains a real owner instead of a frame-bound view handle.
                    let staged = self.addr(self.scratch);
                    let bits = self.bits(*src);
                    self.checked(
                        "mn_coll_str_to_owned",
                        &[(staged, types::I64), (bits, types::I64)],
                    )?;
                    let staged_bits = self.bits(self.scratch);
                    self.check_bits(staged_bits, ty, true)?;
                    let mut args = vec![(self.addr(*dst), types::I64), (staged, types::I64)];
                    for word in self.erased_words(ty) {
                        args.push((self.i64(word as i64), types::I64));
                    }
                    self.checked("mn_coll_dyn_pack", &args)?;
                    self.call("mn_coll_drop", &[(staged, types::I64)], None)?;
                } else {
                    let mut args =
                        vec![(self.addr(*dst), types::I64), (self.addr(*src), types::I64)];
                    for word in self.erased_words(ty) {
                        args.push((self.i64(word as i64), types::I64));
                    }
                    self.checked("mn_coll_dyn_pack", &args)?;
                }
            }
            DynIs { dst, src, ty } => {
                let mut args = vec![(self.bits(*src), types::I64)];
                for word in self.erased_words(*ty) {
                    args.push((self.i64(word as i64), types::I64));
                }
                let result = self.checked("mn_coll_dyn_is", &args)?;
                self.scalar_to(*dst, result);
            }
            DynTake { dst, src, ty } => {
                let mut args = vec![(self.addr(*dst), types::I64), (self.bits(*src), types::I64)];
                for word in self.erased_words(*ty) {
                    args.push((self.i64(word as i64), types::I64));
                }
                self.checked("mn_coll_dyn_take", &args)?;
            }
            ObjectNew { dst, keys, vals } => {
                let staged = self.addr(self.scratch);
                self.checked("mn_coll_object_new", &[(staged, types::I64)])?;
                let bits = self.bits(self.scratch);
                for (&key, &value) in keys.iter().zip(vals) {
                    self.object_set(bits, key, value, true)?;
                }
                let ty = self.m.funcs[0].slots[*dst as usize].ty;
                let output = self.addr(*dst);
                if matches!(self.m.types[ty as usize], MirType::Dyn) {
                    let mut args = vec![(output, types::I64), (staged, types::I64)];
                    for word in crate::collections_layout::erased_object_words() {
                        args.push((self.i64(word as i64), types::I64));
                    }
                    self.checked("mn_coll_dyn_pack", &args)?;
                    self.call("mn_coll_drop", &[(staged, types::I64)], None)?;
                } else {
                    self.checked(
                        "mn_coll_move",
                        &[(output, types::I64), (staged, types::I64)],
                    )?;
                }
            }
            ObjectGet {
                dst,
                obj,
                key,
                elem,
            } => {
                let key_tag = self.object_key_tag(*key)?;
                let mut args = vec![
                    (self.addr(*dst), types::I64),
                    (self.bits(*obj), types::I64),
                    (self.addr(*key), types::I64),
                    (self.i64(key_tag), types::I64),
                ];
                for word in self.descriptors[*elem as usize].words() {
                    args.push((self.i64(word as i64), types::I64));
                }
                self.checked("mn_coll_object_get", &args)?;
            }
            ObjectSet { obj, key, value } => {
                let bits = self.bits(*obj);
                self.object_set(bits, *key, *value, false)?;
            }
            View { dst, src } => {
                let bits = self.bits(*src);
                let dst = self.addr(*dst);
                self.call("mn_coll_drop", &[(dst, types::I64)], None)?;
                self.fb.ins().store(MemFlags::new(), bits, dst, 0);
            }
            BorrowEnd { token } => {
                let ty = self.m.funcs[0].slots[*token as usize].ty;
                if is_plain_scalar_type(&self.m.types[ty as usize]) {
                    let zero = self.i64(0);
                    self.word_to(*token, zero);
                } else {
                    let dst = self.addr(*token);
                    // A literal-backed view may own the native materialization.
                    // Dropping the cell releases that owner, while a true view
                    // has no destructor right and clears without a free.
                    self.call("mn_coll_drop", &[(dst, types::I64)], None)?;
                }
            }
            Drop { slot } => {
                let ty = self.m.funcs[0].slots[*slot as usize].ty;
                if is_plain_scalar_type(&self.m.types[ty as usize]) {
                    let zero = self.i64(0);
                    self.word_to(*slot, zero);
                } else {
                    let p = self.addr(*slot);
                    self.call("mn_coll_drop", &[(p, types::I64)], None)?;
                }
            }
            StrCmp { eq, dst, lhs, rhs } => {
                let left = self.bits(*lhs);
                let right = self.bits(*rhs);
                let equal =
                    self.checked("mn_coll_str_eq", &[(left, types::I64), (right, types::I64)])?;
                let result = if *eq {
                    equal
                } else {
                    self.fb.ins().bxor_imm(equal, 1)
                };
                self.scalar_to(*dst, result);
            }
            StrLen { dst, view } => {
                let v = self.bits(*view);
                let n = self.checked("mn_coll_str_len", &[(v, types::I64)])?;
                self.scalar_to(*dst, n);
            }
            // PLAN-972 (T-03): the text/char expression surface —
            // mn_coll_* over TEXT cells; char IS its codepoint here.
            StrLenBytes { dst, view } => {
                let v = self.bits(*view);
                let n = self.checked("mn_coll_str_len_bytes", &[(v, types::I64)])?;
                self.scalar_to(*dst, n);
            }
            StrCharAt { dst, view, index } => {
                let v = self.bits(*view);
                let i = self.scalar(*index);
                let c = self.checked("mn_coll_str_char_at", &[(v, types::I64), (i, types::I32)])?;
                self.scalar_to(*dst, c);
            }
            StrSlice {
                dst,
                view,
                start,
                end,
            } => {
                let d = self.addr(*dst);
                let v = self.bits(*view);
                let a = self.scalar(*start);
                let b = self.scalar(*end);
                self.checked(
                    "mn_coll_str_slice",
                    &[
                        (d, types::I64),
                        (v, types::I64),
                        (a, types::I32),
                        (b, types::I32),
                    ],
                )?;
            }
            StrConcat { dst, lhs, rhs } => {
                let d = self.addr(*dst);
                let a = self.bits(*lhs);
                let b = self.bits(*rhs);
                self.checked(
                    "mn_coll_str_concat",
                    &[(d, types::I64), (a, types::I64), (b, types::I64)],
                )?;
            }
            StrToOwned { dst, view } => {
                let d = self.addr(*dst);
                let v = self.bits(*view);
                self.checked("mn_coll_str_to_owned", &[(d, types::I64), (v, types::I64)])?;
            }
            // PLAN-1170 T-05: `find` — the scalar index of the hit, `-1`
            // for a miss (not a status; see `checked_find`).
            StrFind {
                dst,
                text,
                pattern,
                start,
            } => {
                let t = self.bits(*text);
                let p = self.bits(*pattern);
                let at = self.scalar(*start);
                let found =
                    self.checked_find(&[(t, types::I64), (p, types::I64), (at, types::I32)])?;
                self.scalar_to(*dst, found);
            }
            // PLAN-1170 T-05: `trim` — the owned copy of the kept range, or
            // the scalar count of its characters (the two result shapes the
            // interpreter lands).
            StrTrim { dst, view } => {
                let v = self.bits(*view);
                let ty = self.m.funcs[0].slots[*dst as usize].ty;
                if matches!(self.m.types[ty as usize], MirType::Str) {
                    let d = self.addr(*dst);
                    self.checked("mn_coll_str_trim", &[(d, types::I64), (v, types::I64)])?;
                } else {
                    let n = self.checked("mn_coll_str_trim_count", &[(v, types::I64)])?;
                    self.scalar_to(*dst, n);
                }
            }
            // PLAN-1170 T-05: `to_upper()` — a fresh owned node.
            StrUpper { dst, view } => {
                let d = self.addr(*dst);
                let v = self.bits(*view);
                self.checked("mn_coll_str_upper", &[(d, types::I64), (v, types::I64)])?;
            }
            // PLAN-1170 T-05: `rows[i].field` as a BORROWED text view — a
            // non-owning read of the element's (record-walked) TEXT node.
            // `mn_coll_list_peek` borrows the element, each path step
            // retains its node into the scratch cell, and that retain is
            // released again once the view holds the bits: the list stays
            // the only owner, exactly as the `View` instruction's cell.
            ListFieldView {
                dst,
                base,
                index,
                path,
            } => {
                let list = self.bits(*base);
                let idx = self.scalar(*index);
                let peek = self.addr(self.scratch);
                self.checked(
                    "mn_coll_list_peek",
                    &[(peek, types::I64), (list, types::I64), (idx, types::I32)],
                )?;
                let step = self.addr(self.scratch + 1);
                let mut current = self.bits(self.scratch);
                for &field in path {
                    let f = self.i64(i64::from(field));
                    self.checked(
                        "mn_coll_field_get",
                        &[(step, types::I64), (current, types::I64), (f, types::I64)],
                    )?;
                    current = self.bits(self.scratch + 1);
                }
                // The peek cell itself is a pure borrow: nothing to release.
                self.call("mn_coll_drop", &[(peek, types::I64)], None)?;
                let ty = self.m.funcs[0].slots[*dst as usize].ty;
                let owned = matches!(self.m.types[ty as usize], MirType::Str);
                if path.is_empty() {
                    if owned {
                        let d = self.addr(*dst);
                        self.checked(
                            "mn_coll_str_to_owned",
                            &[(d, types::I64), (current, types::I64)],
                        )?;
                    } else {
                        let d = self.addr(*dst);
                        self.call("mn_coll_drop", &[(d, types::I64)], None)?;
                        self.fb.ins().store(MemFlags::new(), current, d, 0);
                    }
                } else if owned {
                    let d = self.addr(*dst);
                    self.checked("mn_coll_move", &[(d, types::I64), (step, types::I64)])?;
                } else {
                    let d = self.addr(*dst);
                    self.call("mn_coll_drop", &[(d, types::I64)], None)?;
                    self.fb.ins().store(MemFlags::new(), current, d, 0);
                    self.call("mn_coll_drop", &[(step, types::I64)], None)?;
                }
            }
            StrFromChar { dst, ch } => {
                let d = self.addr(*dst);
                let c = self.scalar(*ch);
                self.checked("mn_coll_str_from_char", &[(d, types::I64), (c, types::I32)])?;
            }
            TextDisplay { dst, src } => {
                let target = self.addr(*dst);
                let ty = self.m.funcs[0].slots[*src as usize].ty;
                let (word, kind_tag) = match self.m.types[ty as usize] {
                    MirType::I8 | MirType::I32 => {
                        let value = self.scalar(*src);
                        (self.fb.ins().sextend(types::I64, value), 1i64)
                    }
                    MirType::U8 | MirType::U32 => {
                        let value = self.scalar(*src);
                        (self.fb.ins().uextend(types::I64, value), 0i64)
                    }
                    MirType::I64 => (self.bits(*src), 1i64),
                    MirType::U64 => (self.bits(*src), 0i64),
                    MirType::Bool => {
                        let value = self.scalar(*src);
                        (self.fb.ins().uextend(types::I64, value), 2i64)
                    }
                    MirType::F32 => (self.bits(*src), 3i64),
                    MirType::F64 => (self.bits(*src), 4i64),
                    _ => {
                        return Err(unsupported(
                            "text-display",
                            "native text display requires a scalar input",
                        ))
                    }
                };
                let signed = self.fb.ins().iconst(types::I32, kind_tag);
                self.checked(
                    "mn_coll_str_display",
                    &[
                        (target, types::I64),
                        (word, types::I64),
                        (signed, types::I32),
                    ],
                )?;
            }
            CharToCodepoint { dst, ch } => {
                let v = self.scalar(*ch);
                self.scalar_to(*dst, v);
            }
            CharFromCodepoint { dst, code } => {
                let c = self.scalar(*code);
                let v = self.checked("mn_coll_char_from_codepoint", &[(c, types::I32)])?;
                self.scalar_to(*dst, v);
            }
            // PLAN-972 (T-03/T-08): integer conversion — widening extends
            // with the SOURCE's signedness and needs NO range check (an
            // in-source-range value is in every wider target's range by
            // construction); narrowing range-checks at the SOURCE's own
            // I64 reduction and traps (-30, the checked contract) outside
            // the target domain. The earlier I128-width `icmp_imm` range
            // compare misbehaved on x64 for negative values (a valid
            // I32→I64 widening of -421 trapped); I64-width compares are
            // exact here because the source never exceeds 64 bits.
            Conv { dst, src } => {
                let from = self.m.funcs[0].slots[*src as usize].ty;
                let to = self.m.funcs[0].slots[*dst as usize].ty;
                // PLAN-972 (T-09): float conversions — int→float promotes
                // the sign-restored integer to F64 (F32 targets demote);
                // float→int range-checks at the target's f64 bounds and
                // converts toward zero (fcvt_to_sint_sat keeps out-of-
                // contract inputs defined; the guard traps first, parity
                // with the C/Rust checked conversion helpers); F32↔F64
                // promote/demote exactly.
                let float_ty = |t: &MirType| -> Option<cranelift_codegen::ir::Type> {
                    match t {
                        MirType::F32 => Some(types::F32),
                        MirType::F64 => Some(types::F64),
                        _ => None,
                    }
                };
                if let (Some(ffrom), Some(fto)) = (
                    float_ty(&self.m.types[from as usize]),
                    float_ty(&self.m.types[to as usize]),
                ) {
                    let bits = self.bits(*src);
                    let v = self.float_of(ffrom, bits);
                    let r = if fto == types::F64 && ffrom == types::F32 {
                        self.fb.ins().fpromote(types::F64, v)
                    } else if fto == types::F32 && ffrom == types::F64 {
                        let (d, good) = crate::lower::guarded_fdemote(&mut self.fb, v);
                        let e = self.i32(-30);
                        self.guard(good, e);
                        d
                    } else {
                        v
                    };
                    let w = self.float_word(r, fto);
                    self.word_to(*dst, w);
                    return Ok(());
                }
                let num = |t: &MirType| -> Result<NumTy, MnError> {
                    Ok(match t {
                        MirType::I8 => NumTy::I8,
                        MirType::U8 => NumTy::U8,
                        MirType::I32 => NumTy::I32,
                        MirType::U32 => NumTy::U32,
                        MirType::I64 => NumTy::I64,
                        MirType::U64 => NumTy::U64,
                        other => {
                            return Err(unsupported(
                                "instruction",
                                format!("PLAN-972 non-integer conversion {other:?} awaits the numeric backend unit"),
                            ))
                        }
                    })
                };
                // PLAN-972 (T-09): mixed int↔float conversions.
                let from_f = float_ty(&self.m.types[from as usize]);
                let to_f = float_ty(&self.m.types[to as usize]);
                match (from_f, to_f) {
                    (Some(_), Some(_)) => unreachable!("float↔float handled above"),
                    (Some(fty), None) => {
                        // float → int: range-check at the target's exact
                        // power-of-two f64 bounds (rounding-safe strict
                        // upper), then convert toward zero.
                        let ta = num(&self.m.types[to as usize])?;
                        let bits = self.bits(*src);
                        let fv = if fty == types::F32 {
                            let f32v = self.float_of(types::F32, bits);
                            self.fb.ins().fpromote(types::F64, f32v)
                        } else {
                            self.float_of(types::F64, bits)
                        };
                        let (lo, hi): (f64, f64) = match ta {
                            NumTy::I8 => (i8::MIN as f64, 128.0),
                            NumTy::U8 => (0.0, 256.0),
                            NumTy::I32 => (-2147483648.0, 2147483648.0),
                            NumTy::U32 => (0.0, 4294967296.0),
                            NumTy::I64 => (-9223372036854775808.0, 9223372036854775808.0),
                            NumTy::U64 => (0.0, 18446744073709551616.0),
                            NumTy::F32 | NumTy::F64 => unreachable!("int side here"),
                        };
                        let lo_c = self.fb.ins().f64const(lo);
                        let hi_c = self.fb.ins().f64const(hi);
                        let ok_lo = self.fb.ins().fcmp(FloatCC::GreaterThanOrEqual, fv, lo_c);
                        let ok_hi = self.fb.ins().fcmp(FloatCC::LessThan, fv, hi_c);
                        let good = self.fb.ins().band(ok_lo, ok_hi);
                        let e = self.i32(-30);
                        self.guard(good, e);
                        let iv = if matches!(ta, NumTy::U8 | NumTy::U32 | NumTy::U64) {
                            self.fb.ins().fcvt_to_uint_sat(types::I64, fv)
                        } else {
                            self.fb.ins().fcvt_to_sint_sat(types::I64, fv)
                        };
                        if matches!(ta, NumTy::I64 | NumTy::U64) {
                            self.word_to(*dst, iv);
                        } else {
                            let n = self.fb.ins().ireduce(types::I32, iv);
                            self.scalar_to(*dst, n);
                        }
                        return Ok(());
                    }
                    (None, Some(fty)) => {
                        // int → float: restore the source's sign from the
                        // zero-extended cell word, convert from the I64
                        // integer domain, demote for F32 targets.
                        let bits = self.bits(*src);
                        let src_ty = &self.m.types[from as usize];
                        let narrow = match src_ty {
                            MirType::I8 | MirType::U8 => Some(types::I8),
                            MirType::I32 | MirType::U32 => Some(types::I32),
                            _ => None,
                        };
                        let iv = match narrow {
                            Some(nt) => {
                                let n = self.fb.ins().ireduce(nt, bits);
                                if matches!(src_ty, MirType::I8 | MirType::I32) {
                                    self.fb.ins().sextend(types::I64, n)
                                } else {
                                    self.fb.ins().uextend(types::I64, n)
                                }
                            }
                            None => {
                                // An I64/U64 source already rides the cell
                                // word (a `sextend` of an i64 value is not a
                                // valid instruction).
                                bits
                            }
                        };
                        let f64v = if matches!(src_ty, MirType::U8 | MirType::U32 | MirType::U64) {
                            self.fb.ins().fcvt_from_uint(types::F64, iv)
                        } else {
                            self.fb.ins().fcvt_from_sint(types::F64, iv)
                        };
                        let r = if fty == types::F32 {
                            self.fb.ins().fdemote(types::F32, f64v)
                        } else {
                            f64v
                        };
                        let w = self.float_word(r, fty);
                        self.word_to(*dst, w);
                        return Ok(());
                    }
                    (None, None) => {}
                }
                let (fa, ta) = (
                    num(&self.m.types[from as usize])?,
                    num(&self.m.types[to as usize])?,
                );
                let bits_of = |t: NumTy| -> u32 {
                    match t {
                        NumTy::I8 | NumTy::U8 => 8,
                        NumTy::I32 | NumTy::U32 => 32,
                        NumTy::I64 | NumTy::U64 => 64,
                        NumTy::F32 | NumTy::F64 => unreachable!("filtered above"),
                    }
                };
                let signed_from = matches!(fa, NumTy::I8 | NumTy::I32 | NumTy::I64);
                let signed_to = matches!(ta, NumTy::I8 | NumTy::I32 | NumTy::I64);
                let wide = types::I128;
                let v = self.bits(*src);
                // PLAN-972 (T-08): narrow scalar cells hold ZERO-extended
                // words (`scalar_to` uextends on store) — re-narrow to the
                // SOURCE's width first so the signed extension restores the
                // sign bits (a negative I32→I64 widening previously read
                // the zero-extended word: -421 became 4294966875, wrong
                // arithmetic and a spurious narrowing trap).
                let v = if bits_of(fa) <= 32 {
                    let narrow = if bits_of(fa) == 8 {
                        types::I8
                    } else {
                        types::I32
                    };
                    let v = self.fb.ins().ireduce(narrow, v);
                    if signed_from {
                        self.fb.ins().sextend(wide, v)
                    } else {
                        self.fb.ins().uextend(wide, v)
                    }
                } else if signed_from {
                    self.fb.ins().sextend(wide, v)
                } else {
                    self.fb.ins().uextend(wide, v)
                };
                if bits_of(ta) < bits_of(fa) {
                    // narrowing: compare the exact I64 reduction against
                    // the target bounds (both fit i64 for every ≤64-bit
                    // target; u64::MAX rides the bit pattern under the
                    // unsigned CC, which cannot occur from a signed
                    // source this lane admits).
                    let v64 = self.fb.ins().ireduce(types::I64, v);
                    let (lo, hi): (i64, i64) = match ta {
                        NumTy::I8 => (i8::MIN as i64, i8::MAX as i64),
                        NumTy::U8 => (0, u8::MAX as i64),
                        NumTy::I32 => (i32::MIN as i64, i32::MAX as i64),
                        NumTy::U32 => (0, u32::MAX as i64),
                        // I64/U64 targets never narrow (64-bit sources
                        // only); the match keeps the bound table total.
                        NumTy::I64 => (i64::MIN, i64::MAX),
                        NumTy::U64 => (0, -1),
                        NumTy::F32 | NumTy::F64 => unreachable!("filtered above"),
                    };
                    let (low, high) = if signed_to {
                        (
                            self.fb
                                .ins()
                                .icmp_imm(IntCC::SignedGreaterThanOrEqual, v64, lo),
                            self.fb
                                .ins()
                                .icmp_imm(IntCC::SignedLessThanOrEqual, v64, hi),
                        )
                    } else {
                        (
                            self.fb
                                .ins()
                                .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, v64, lo),
                            self.fb
                                .ins()
                                .icmp_imm(IntCC::UnsignedLessThanOrEqual, v64, hi),
                        )
                    };
                    let good = self.fb.ins().band(low, high);
                    let e = self.i32(-30);
                    self.guard(good, e);
                }
                let target_ty = if ta == NumTy::I64 || ta == NumTy::U64 {
                    types::I64
                } else if ta == NumTy::I32 || ta == NumTy::U32 {
                    types::I32
                } else {
                    types::I8
                };
                let r = self.fb.ins().ireduce(target_ty, v);
                if target_ty == types::I64 {
                    self.word_to(*dst, r);
                } else {
                    self.scalar_to(*dst, r);
                }
                let _ = signed_to;
            }
            Aggregate { dst, operands, .. } => {
                let pointer = self.addr(*dst);
                let count = self.i64(operands.len() as i64);
                self.checked(
                    "mn_coll_record_new",
                    &[(pointer, types::I64), (count, types::I64)],
                )?;
                for (index, src) in operands.iter().enumerate() {
                    let bits = self.bits(*dst);
                    let i = self.i64(index as i64);
                    let src = self.transfer_arg(*src)?;
                    self.checked(
                        "mn_coll_record_put",
                        &[(bits, types::I64), (i, types::I64), (src, types::I64)],
                    )?;
                }
            }
            FieldGet { dst, base, path }
            | FieldMove {
                dst,
                root: base,
                path,
            } => self.field(*dst, *base, self.m.funcs[0].slots[*base as usize].ty, path)?,
            FieldSet { root, path, value } => {
                if path.is_empty() {
                    return Err(unsupported("field", "empty field-set path"));
                }
                let val_ptr = self.transfer_arg(*value)?;
                let mut ty = self.m.funcs[0].slots[*root as usize].ty;
                let mut bits = self.bits(*root);
                let last = path.len() - 1;
                let temp = self.addr(self.scratch);
                for &index in &path[..last] {
                    self.check_bits(bits, ty, false)?;
                    let r = match &self.m.types[ty as usize] {
                        MirType::Record(r) | MirType::RecordView(r) => r,
                        _ => return Err(unsupported("field", "non-record field path")),
                    };
                    ty = r.fields[index as usize].ty;
                    let idx = self.i64(index as i64);
                    self.checked(
                        "mn_coll_field_get",
                        &[(temp, types::I64), (bits, types::I64), (idx, types::I64)],
                    )?;
                    bits = self.bits(self.scratch);
                }
                self.check_bits(bits, ty, false)?;
                let last_idx = self.i64(path[last] as i64);
                self.checked(
                    "mn_coll_record_put",
                    &[
                        (bits, types::I64),
                        (last_idx, types::I64),
                        (val_ptr, types::I64),
                    ],
                )?;
                if last > 0 {
                    self.call("mn_coll_drop", &[(temp, types::I64)], None)?;
                }
            }
            ArrayNew { dst, elems, .. } => {
                let dst_addr = self.addr(*dst);
                let cap = self.i64(elems.len() as i64);
                self.checked(
                    "mn_coll_list_new",
                    &[(dst_addr, types::I64), (cap, types::I64)],
                )?;
                let bits = self.bits(*dst);
                for (idx, &el) in elems.iter().enumerate() {
                    let i = self.i32(idx as i32);
                    let src = self.transfer_arg(el)?;
                    self.checked(
                        "mn_coll_list_insert",
                        &[(bits, types::I64), (i, types::I32), (src, types::I64)],
                    )?;
                }
                // PLAN-1357: the buffer is complete — seal its length.
                self.checked("mn_coll_array_seal", &[(bits, types::I64)])?;
            }
            ListNew { dst, cap, .. } => {
                let dst = self.addr(*dst);
                let cap = self.i64(*cap as i64);
                self.checked("mn_coll_list_new", &[(dst, types::I64), (cap, types::I64)])?;
            }
            ListLen { dst, src } => {
                let src = self.bits(*src);
                let n = self.checked("mn_coll_list_len", &[(src, types::I64)])?;
                self.scalar_to(*dst, n);
            }
            ListPush { root, value } | ListInsert { root, value, .. } => {
                let bits = self.bits(*root);
                let i = if let ListInsert { index, .. } = instruction {
                    self.scalar(*index)
                } else {
                    self.checked("mn_coll_list_len", &[(bits, types::I64)])?
                };
                let src = self.transfer_arg(*value)?;
                self.checked(
                    "mn_coll_list_insert",
                    &[(bits, types::I64), (i, types::I32), (src, types::I64)],
                )?;
            }
            ListSet { root, index, value } => {
                let bits = self.bits(*root);
                let i = self.scalar(*index);
                let src = self.transfer_arg(*value)?;
                self.checked(
                    "mn_coll_list_set",
                    &[(bits, types::I64), (i, types::I32), (src, types::I64)],
                )?;
            }
            ListRemove { dst, root, index }
            | ListGet {
                dst,
                base: root,
                index,
            } => {
                let bits = self.bits(*root);
                let i = self.scalar(*index);
                let dst = self.addr(*dst);
                let name = if matches!(instruction, ListGet { .. }) {
                    "mn_coll_list_get"
                } else {
                    "mn_coll_list_remove"
                };
                if let ListGet { index, .. } = instruction {
                    let guarded = self
                        .lang_invoke
                        .is_some_and(|(_, _, slot, _)| slot == *index);
                    let args = [(dst, types::I64), (bits, types::I64), (i, types::I32)];
                    if guarded || self.lang_err.is_some() {
                        self.lang_invoke_index = Some(*index);
                        self.checked_index(name, &args)?;
                    } else {
                        self.checked(name, &args)?;
                    }
                } else {
                    self.checked(
                        "mn_coll_list_remove",
                        &[(dst, types::I64), (bits, types::I64), (i, types::I32)],
                    )?;
                }
            }
            ListFieldGet {
                dst,
                base,
                index,
                path,
            } => {
                let bits = self.bits(*base);
                let i = self.scalar(*index);
                let temp = self.addr(self.scratch);
                self.checked(
                    "mn_coll_list_peek",
                    &[(temp, types::I64), (bits, types::I64), (i, types::I32)],
                )?;
                let ty = self.m.funcs[0].slots[*base as usize].ty;
                let elem_ty = match &self.m.types[ty as usize] {
                    MirType::List(l) => l.elem,
                    MirType::Array(a) => a.elem,
                    _ => return Err(MnError::Unsupported("list", "expected list/array".into())),
                };
                let l = ace_av_core::mir::ListTypeRef { elem: elem_ty };
                if false {
                    unreachable!()
                };
                self.field(*dst, self.scratch, l.elem, path)?;
            }
            // PLAN-923: the checked List-place machine chain.
            ListPlace { dst, base, index } => {
                let bits = self.bits(*base);
                let i = self.scalar(*index);
                let dst = self.addr(*dst);
                let guarded = self
                    .lang_invoke
                    .is_some_and(|(_, _, slot, _)| slot == *index);
                let args = [(dst, types::I64), (bits, types::I64), (i, types::I32)];
                if guarded || self.lang_err.is_some() {
                    self.lang_invoke_index = Some(*index);
                    self.checked_index("mn_coll_place_mint", &args)?;
                } else {
                    self.checked("mn_coll_place_mint", &args)?;
                }
            }
            PlaceGet { dst, src } => {
                let bits = self.bits(*src);
                let dst = self.addr(*dst);
                self.checked(
                    "mn_coll_place_get",
                    &[(dst, types::I64), (bits, types::I64)],
                )?;
            }
            PlaceSet { place, value } => {
                let p = self.addr(*place);
                let v = self.addr(*value);
                self.checked("mn_coll_place_set", &[(p, types::I64), (v, types::I64)])?;
            }
            VariantPack {
                dst, disc, payload, ..
            }
            | VariantSwitch {
                root: dst,
                disc,
                payload,
            } => {
                let dst = self.addr(*dst);
                let disc = self.i64(*disc as i64);
                let src = if let Some(src) = payload {
                    self.transfer_arg(*src)?
                } else {
                    self.i64(0)
                };
                self.checked(
                    "mn_coll_variant_pack",
                    &[(dst, types::I64), (disc, types::I64), (src, types::I64)],
                )?;
            }
            VariantGuard { dst, src, disc } => {
                let src = self.bits(*src);
                let tag = self.checked("mn_coll_variant_disc", &[(src, types::I64)])?;
                let b = self.fb.ins().icmp_imm(IntCC::Equal, tag, *disc as i64);
                let b = self.fb.ins().uextend(types::I32, b);
                self.scalar_to(*dst, b);
            }
            VariantProject { dst, root, disc } => {
                let ty = self.m.funcs[0].slots[*dst as usize].ty;
                let moving = self.i64(ace_av_core::ownership::type_is_owned(self.m, ty) as i64);
                let dst = self.addr(*dst);
                let root = self.bits(*root);
                let disc = self.i64(*disc as i64);
                self.checked(
                    "mn_coll_variant_project",
                    &[
                        (dst, types::I64),
                        (root, types::I64),
                        (disc, types::I64),
                        (moving, types::I64),
                    ],
                )?;
            }
            Call { callee, dst, args } => {
                let CalleeRef::Import(i) = callee else {
                    return Err(unsupported("callee", "unit calls must use imports"));
                };
                let mut pointers: Vec<_> = args.iter().map(|s| self.addr(*s)).collect();
                pointers.push(self.addr(*dst));
                self.fb.ins().call(self.import_refs[*i as usize], &pointers);
            }
            // PLAN-972 (T-03): capture-free closure VALUES — the cell word
            // holds the callee's code address (the unit import carries the
            // (params+1)-cell ABI signature; capturing closures stay with
            // the closure-env unit, named rejection).
            CreateClosure {
                dst,
                callee,
                captures,
            } => {
                let CalleeRef::Import(i) = callee else {
                    return Err(unsupported("callee", "closure creation must use imports"));
                };
                let f = self.import_refs[*i as usize];
                let fn_addr = self.fb.ins().func_addr(types::I64, f);
                if captures.is_empty() {
                    self.word_to(*dst, fn_addr);
                } else {
                    let prep_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let prep_out = self.fb.ins().stack_addr(types::I64, prep_slot, 0);
                    let cap_len = self.i64(captures.len() as i64);
                    let zero = self.i64(0);
                    self.checked(
                        "mn_coll_env_prepare",
                        &[
                            (prep_out, types::I64),
                            (cap_len, types::I64),
                            (fn_addr, types::I64),
                            (zero, types::I64),
                            (zero, types::I64),
                        ],
                    )?;
                    let prep = self.fb.ins().load(types::I64, MemFlags::new(), prep_out, 0);
                    for (idx, cap) in captures.iter().enumerate() {
                        let helper = if cap.kind == CaptureKind::Move {
                            "mn_coll_env_stage_move"
                        } else {
                            "mn_coll_env_stage_clone"
                        };
                        let idx_v = self.i64(idx as i64);
                        let src_v = self.addr(cap.src);
                        self.checked(
                            helper,
                            &[(prep, types::I64), (idx_v, types::I64), (src_v, types::I64)],
                        )?;
                    }
                    let dst_v = self.addr(*dst);
                    self.checked(
                        "mn_coll_env_commit",
                        &[(dst_v, types::I64), (prep, types::I64)],
                    )?;
                }
            }
            CallClosure { dst, closure, args } => {
                let prev_env_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let prev_env_addr = self.fb.ins().stack_addr(types::I64, prev_env_slot, 0);
                let closure_addr = self.addr(*closure);
                let fn_ptr = self
                    .call(
                        "mn_coll_closure_enter",
                        &[(closure_addr, types::I64), (prev_env_addr, types::I64)],
                        Some(types::I64),
                    )?
                    .unwrap();
                let mut pointers: Vec<_> = args.iter().map(|s| self.addr(*s)).collect();
                pointers.push(self.addr(*dst));
                let sig = signature_for(args.len(), self.call_conv);
                let sigref = self.fb.func.import_signature(sig);
                self.fb.ins().call_indirect(sigref, fn_ptr, &pointers);
                let prev_env = self
                    .fb
                    .ins()
                    .load(types::I64, MemFlags::new(), prev_env_addr, 0);
                self.call(
                    "mn_coll_closure_leave",
                    &[(closure_addr, types::I64), (prev_env, types::I64)],
                    None,
                )?;
            }
            EnvGet { dst, field } => {
                let dst_v = self.addr(*dst);
                let field_v = self.i64(*field as i64);
                self.checked(
                    "mn_coll_cur_env_get",
                    &[(dst_v, types::I64), (field_v, types::I64)],
                )?;
            }
            SchedSpawn {
                callee,
                capacity,
                args,
                dst,
                singleton,
            } => {
                let (fn_addr, arity) = self.coll_sched_callee(*callee)?;
                let (args_ptrs, _) = self.coll_sched_arg_ptrs(args);
                let cap = self.scalar(*capacity);
                let sing = self.i32(*singleton as i32);
                let dst_addr = self.addr(*dst);
                let arity_v = self.i32(arity as i32);
                self.call(
                    "mn_coll_sched_spawn",
                    &[
                        (dst_addr, types::I64),
                        (fn_addr, types::I64),
                        (arity_v, types::I32),
                        (cap, types::I32),
                        (args_ptrs, types::I64),
                        (sing, types::I32),
                    ],
                    Some(types::I32),
                )?;
            }
            SchedGo { callee, args } => {
                let (fn_addr, arity) = self.coll_sched_callee(*callee)?;
                let (args_ptrs, _) = self.coll_sched_arg_ptrs(args);
                let arity_v = self.i32(arity as i32);
                self.call(
                    "mn_coll_sched_go",
                    &[
                        (fn_addr, types::I64),
                        (arity_v, types::I32),
                        (args_ptrs, types::I64),
                    ],
                    Some(types::I32),
                )?;
            }
            SchedSend { handle, msg } => {
                let h = self.scalar(*handle);
                let m = self.addr(*msg);
                self.call(
                    "mn_coll_sched_send",
                    &[(h, types::I32), (m, types::I64)],
                    Some(types::I32),
                )?;
            }
            SchedAsk { handle, msg, dst } => {
                let h = self.scalar(*handle);
                let m = self.addr(*msg);
                let d = self.addr(*dst);
                self.call(
                    "mn_coll_sched_ask",
                    &[(d, types::I64), (h, types::I32), (m, types::I64)],
                    Some(types::I32),
                )?;
            }
            SchedReply { value } => {
                let v = self.addr(*value);
                self.call("mn_coll_sched_reply", &[(v, types::I64)], Some(types::I32))?;
            }
            SchedStop { handle } => {
                let h = self.scalar(*handle);
                self.call("mn_coll_sched_stop", &[(h, types::I32)], Some(types::I32))?;
            }
            SchedSleep { ms } => {
                let v = self.scalar(*ms);
                self.call("mn_coll_sched_sleep", &[(v, types::I32)], Some(types::I32))?;
            }
            SchedFuture { closure, dst } => {
                let d = self.addr(*dst);
                let c = self.addr(*closure);
                self.call(
                    "mn_coll_sched_future",
                    &[(d, types::I64), (c, types::I64)],
                    Some(types::I32),
                )?;
            }
            SchedDetach { future } => {
                let f = self.scalar(*future);
                self.call("mn_coll_sched_detach", &[(f, types::I32)], Some(types::I32))?;
            }
            SchedAwait { future, dst } => {
                let d = self.addr(*dst);
                let f = self.scalar(*future);
                self.call(
                    "mn_coll_sched_await",
                    &[(d, types::I64), (f, types::I32)],
                    Some(types::I32),
                )?;
            }
            SchedRecv { dst } => {
                let d = self.addr(*dst);
                self.call("mn_coll_sched_recv", &[(d, types::I64)], Some(types::I32))?;
            }
            SchedPort { dst } => {
                let d = self.addr(*dst);
                self.call("mn_coll_sched_port", &[(d, types::I64)], Some(types::I32))?;
            }
            SchedStopping { dst } => {
                let d = self.addr(*dst);
                self.call(
                    "mn_coll_sched_stopping",
                    &[(d, types::I64)],
                    Some(types::I32),
                )?;
            }
            Bin { op, dst, lhs, rhs } => self.binary(*op, *dst, *lhs, *rhs)?,
            Un { op, dst, operand } => {
                let v = self.scalar(*operand);
                let result = match op {
                    UnOp::NotBool => {
                        let b = self.fb.ins().icmp_imm(IntCC::Equal, v, 0);
                        self.fb.ins().uextend(types::I32, b)
                    }
                    UnOp::NegI32 => {
                        let good = self.fb.ins().icmp_imm(IntCC::NotEqual, v, i32::MIN as i64);
                        let error = self.i32(-30);
                        self.guard(good, error);
                        self.fb.ins().ineg(v)
                    }
                    // PLAN-961: typed negation awaits the numeric backend
                    // unit — named rejection, never an i32 fallback.
                    // PLAN-972 (T-03): checked I64 negation (MIN traps);
                    // narrower/float typed negation stays with the numeric
                    // backend unit.
                    UnOp::NegT { ty: NumTy::I64 } => {
                        let v = self.bits(*operand);
                        let min = self.fb.ins().icmp_imm(IntCC::NotEqual, v, i64::MIN);
                        let e = self.i32(-30);
                        self.guard(min, e);
                        let r = self.fb.ins().ineg(v);
                        self.word_to(*dst, r);
                        return Ok(());
                    }
                    UnOp::NegT {
                        ty: NumTy::F64 | NumTy::F32,
                    } => {
                        // PLAN-972 (T-09): float negation — the cell
                        // word's raw IEEE bits bitcast, fneg, bitcast
                        // back (the word IS the value channel).
                        let fty = if matches!(op, UnOp::NegT { ty: NumTy::F64 }) {
                            types::F64
                        } else {
                            types::F32
                        };
                        let bits = self.bits(*operand);
                        let v = self.float_of(fty, bits);
                        let r = self.fb.ins().fneg(v);
                        let w = self.float_word(r, fty);
                        self.word_to(*dst, w);
                        return Ok(());
                    }
                    UnOp::NegT { .. } => {
                        return Err(unsupported(
                            "instruction",
                            "PLAN-972 narrow typed negation awaits the numeric backend unit",
                        ))
                    }
                };
                self.scalar_to(*dst, result);
            }
            MirInstr::PlatformCall { dst, host, args } => {
                use ace_av_core::mir::MirType;
                let spec = scalar_platform_import(self.m, *host, args.len())?;
                let mut clif_args: Vec<(Value, Type)> = Vec::with_capacity(args.len());
                for (arg, param) in args.iter().zip(spec.params.iter()) {
                    match param {
                        // PLAN-1142 T-04: a text argument ships the TEXT
                        // node's byte pointer and byte length.
                        MirType::Str | MirType::StrView => {
                            let bits = self.bits(*arg);
                            let ptr = self
                                .call("mn_coll_str_data", &[(bits, types::I64)], Some(types::I64))?
                                .expect("text pointer carrier");
                            let len =
                                self.checked("mn_coll_str_len_bytes", &[(bits, types::I64)])?;
                            clif_args.push((ptr, types::I64));
                            clif_args.push((len, types::I32));
                        }
                        _ => clif_args.push((self.scalar(*arg), types::I32)),
                    }
                }
                let name = crate::platform_io::shim_symbol_for(spec.kind);
                let status = self
                    .call(name, &clif_args, Some(types::I32))?
                    .expect("platform status carrier");
                self.scalar_to(*dst, status);
            }
            // PLAN-1163 (T-03): the ordinary-language console/1 print face.
            // The runtime helpers format guest-side (decimal / true-false /
            // UTF-8 char / raw text + one LF) and write one line per call.
            MirInstr::HostCall { host, arg } => {
                let h = self.m.host_imports.get(*host as usize).ok_or_else(|| {
                    unsupported("host-console", "missing console host declaration")
                })?;
                let (arg_ty, stream) = ace_av_core::host::signature(&h.symbol)
                    .ok_or_else(|| unsupported("host-console", "host symbol is not console/1"))?;
                let stream = self.i32(if matches!(stream, ace_av_core::host::Stream::Stdout) {
                    0
                } else {
                    1
                });
                match arg_ty {
                    MirType::Str | MirType::StrView => {
                        let bits = self.bits(*arg);
                        self.checked(
                            "mn_coll_console_text",
                            &[(bits, types::I64), (stream, types::I32)],
                        )?;
                    }
                    MirType::I32 => {
                        let v = self.scalar(*arg);
                        self.checked(
                            "mn_coll_console_i32",
                            &[(stream, types::I32), (v, types::I32)],
                        )?;
                    }
                    MirType::Bool => {
                        let v = self.scalar(*arg);
                        self.checked(
                            "mn_coll_console_bool",
                            &[(stream, types::I32), (v, types::I32)],
                        )?;
                    }
                    MirType::Char => {
                        let v = self.scalar(*arg);
                        self.checked(
                            "mn_coll_console_char",
                            &[(stream, types::I32), (v, types::I32)],
                        )?;
                    }
                    // PLAN-1170 T-05: AV's console float text (NaN/Infinity,
                    // whole numbers as integers, otherwise Rust's shortest
                    // form) — formatted by the runtime, one write per line.
                    MirType::F64 => {
                        let v = self.bits(*arg);
                        self.checked(
                            "mn_coll_console_f64",
                            &[(stream, types::I32), (v, types::I64)],
                        )?;
                    }
                    MirType::F32 => {
                        let v = self.scalar(*arg);
                        self.checked(
                            "mn_coll_console_f32",
                            &[(stream, types::I32), (v, types::I32)],
                        )?;
                    }
                    other => {
                        return Err(unsupported(
                            "host-console",
                            format!(
                            "console argument type {other:?} is outside the native print helper"
                        ),
                        ))
                    }
                }
            }
            _ => return Err(unsupported("instruction", "unhandled admitted instruction")),
        }
        Ok(())
    }
    fn binary(&mut self, op: BinOp, dst: u32, lhs: u32, rhs: u32) -> Result<(), MnError> {
        // PLAN-972 (T-03): the 961 typed numeric surface — integer
        // compares over every integer width and checked I64/U64 arithmetic
        // use the collections emitter.
        // PLAN-1069: the i32 lane itself is emitted by the family-shared
        // `lower_arith` owner (byte-identical emission).
        if let BinOp::Num { op, ty } = op {
            return self.binary_num(op, ty, dst, lhs, rhs);
        }
        let a = self.scalar(lhs);
        let b = self.scalar(rhs);
        let value = crate::lower_arith::emit_i32_binary(&mut self.fb, self.trap, op, a, b)
            .unwrap_or_else(|| unreachable!("non-i32 binary op reached the collections emitter"));
        self.scalar_to(dst, value);
        Ok(())
    }

    /// Typed integer compares (all widths) and checked I64/U64
    /// add/sub/mul/div/rem. Values live in the cell word; narrow loads
    /// reduce with the operand's signedness.
    fn binary_num(
        &mut self,
        op: NumOp,
        ty: NumTy,
        dst: u32,
        lhs: u32,
        rhs: u32,
    ) -> Result<(), MnError> {
        use NumOp::*;
        use NumTy::*;
        let signed = matches!(ty, I8 | I32 | I64);
        // PLAN-972 (T-09): the float lanes — the cell word carries raw
        // IEEE bits; bitcast per use. Compares via fcmp (Eq/Ne included);
        // arith native; div traps ±0 (parity with the C/Rust checked
        // helpers); rem/bit ops stay named rejections.
        if matches!(ty, F32 | F64) {
            let fty = if ty == F64 { types::F64 } else { types::F32 };
            let lhs_bits = self.bits(lhs);
            let rhs_bits = self.bits(rhs);
            let fa = self.float_of(fty, lhs_bits);
            let fbv = self.float_of(fty, rhs_bits);
            let fcc = match op {
                Lt => Some(FloatCC::LessThan),
                Le => Some(FloatCC::LessThanOrEqual),
                Gt => Some(FloatCC::GreaterThan),
                Ge => Some(FloatCC::GreaterThanOrEqual),
                Eq => Some(FloatCC::Equal),
                Ne => Some(FloatCC::NotEqual),
                _ => None,
            };
            if let Some(c) = fcc {
                let r = self.fb.ins().fcmp(c, fa, fbv);
                let r = self.fb.ins().uextend(types::I32, r);
                self.scalar_to(dst, r);
                return Ok(());
            }
            let zero = if ty == F64 {
                self.fb.ins().f64const(0.0)
            } else {
                self.fb.ins().f32const(0.0)
            };
            let value = match op {
                Add => self.fb.ins().fadd(fa, fbv),
                Sub => self.fb.ins().fsub(fa, fbv),
                Mul => self.fb.ins().fmul(fa, fbv),
                Div => {
                    let nz = self.fb.ins().fcmp(FloatCC::NotEqual, fbv, zero);
                    let e = self.i32(-31);
                    self.guard(nz, e);
                    self.fb.ins().fdiv(fa, fbv)
                }
                Rem | And | Or | Xor | Shl | Shr => {
                    return Err(unsupported(
                        "instruction",
                        "PLAN-972 float rem/bit emission stays a named follow-up",
                    ))
                }
                _ => return Err(unsupported("instruction", "float op mismatch")),
            };
            let w = self.float_word(value, fty);
            self.word_to(dst, w);
            return Ok(());
        }
        let (a, b) = match ty {
            I64 | U64 => (self.bits(lhs), self.bits(rhs)),
            I8 | U8 | U32 | I32 => {
                let a = self.bits(lhs);
                let b = self.bits(rhs);
                let narrow = if ty == I8 {
                    types::I8
                } else if ty == U8 {
                    types::I8
                } else if ty == U32 {
                    types::I32
                } else {
                    types::I32
                };
                let a = self.fb.ins().ireduce(narrow, a);
                let b = self.fb.ins().ireduce(narrow, b);
                (a, b)
            }
            F32 | F64 => unreachable!("handled above"),
        };
        let cc = |op: NumOp| -> Option<IntCC> {
            Some(match op {
                Lt => {
                    if signed {
                        IntCC::SignedLessThan
                    } else {
                        IntCC::UnsignedLessThan
                    }
                }
                Le => {
                    if signed {
                        IntCC::SignedLessThanOrEqual
                    } else {
                        IntCC::UnsignedLessThanOrEqual
                    }
                }
                Gt => {
                    if signed {
                        IntCC::SignedGreaterThan
                    } else {
                        IntCC::UnsignedGreaterThan
                    }
                }
                Ge => {
                    if signed {
                        IntCC::SignedGreaterThanOrEqual
                    } else {
                        IntCC::UnsignedGreaterThanOrEqual
                    }
                }
                Eq => IntCC::Equal,
                Ne => IntCC::NotEqual,
                _ => return None,
            })
        };
        if let Some(c) = cc(op) {
            let r = self.fb.ins().icmp(c, a, b);
            let r = self.fb.ins().uextend(types::I32, r);
            self.scalar_to(dst, r);
            return Ok(());
        }
        if ty == U64 {
            let value = self.binary_u64(op, a, b)?;
            self.word_to(dst, value);
            return Ok(());
        }
        if matches!(op, And | Or | Xor | Shl | Shr) && ty == I32 {
            // PLAN-1045 T-02: the typed I32 bit ops this lane's AAC hosted
            // consumption needs (`digest.at` folds chunk flags as i32
            // `flags | chunk_flag`, and page/UTF-8 indexing uses checked I32
            // shifts `0 <= b < 32`). Both operands are already ireduce'd to
            // I32 above (the lane's narrow read), the op runs at I32 width and
            // stores via `scalar_to` cleanly mirroring AV `eval_num`.
            let v = match op {
                And => self.fb.ins().band(a, b),
                Or => self.fb.ins().bor(a, b),
                Xor => self.fb.ins().bxor(a, b),
                Shl | Shr => {
                    let zero = self.fb.ins().iconst(types::I32, 0);
                    let width = self.fb.ins().iconst(types::I32, 32);
                    let ge_zero = self.fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, b, zero);
                    let lt_width = self.fb.ins().icmp(IntCC::SignedLessThan, b, width);
                    let good = self.fb.ins().band(ge_zero, lt_width);
                    let e = self.i32(-30);
                    self.guard(good, e);
                    if op == Shl {
                        self.fb.ins().ishl(a, b)
                    } else {
                        self.fb.ins().sshr(a, b)
                    }
                }
                _ => unreachable!(),
            };
            self.scalar_to(dst, v);
            return Ok(());
        }
        if ty != I64 {
            return Err(unsupported(
                "instruction",
                "PLAN-972 narrow typed arithmetic awaits the numeric backend unit",
            ));
        }
        // checked I64 arithmetic: add/sub/mul compute in I128 with an
        // explicit range check, trap -30. div/rem run at I64 width — x64
        // has no I128 sdiv/srem lowering (the previous I128-shaped rem hit
        // a codegen unwrap; PLAN-972 S-03/S-06 std modules first exercised
        // it) — and the divisor/overflow guards below already pin the
        // result inside the i64 range, so no separate range check is
        // needed (the pre-guarded MIN % -1 also never reaches idiv).
        let value = match op {
            Add | Sub | Mul => {
                let wide = types::I128;
                let a = self.fb.ins().sextend(wide, a);
                let b = self.fb.ins().sextend(wide, b);
                let value = match op {
                    Add => self.fb.ins().iadd(a, b),
                    Sub => self.fb.ins().isub(a, b),
                    _ => self.fb.ins().imul(a, b),
                };
                let low =
                    self.fb
                        .ins()
                        .icmp_imm(IntCC::SignedGreaterThanOrEqual, value, i64::MIN as i64);
                let high =
                    self.fb
                        .ins()
                        .icmp_imm(IntCC::SignedLessThanOrEqual, value, i64::MAX as i64);
                let good = self.fb.ins().band(low, high);
                let e = self.i32(-30);
                self.guard(good, e);
                self.fb.ins().ireduce(types::I64, value)
            }
            Div | Rem => {
                let nz = self.fb.ins().icmp_imm(IntCC::NotEqual, b, 0);
                let e = self.i32(-31);
                self.guard(nz, e);
                let min = self.fb.ins().icmp_imm(IntCC::Equal, a, i64::MIN as i64);
                let neg = self.fb.ins().icmp_imm(IntCC::Equal, b, -1);
                let overflow = self.fb.ins().band(min, neg);
                let good = self.fb.ins().icmp_imm(IntCC::Equal, overflow, 0);
                let e = self.i32(-30);
                self.guard(good, e);
                if op == Div {
                    self.fb.ins().sdiv(a, b)
                } else {
                    self.fb.ins().srem(a, b)
                }
            }
            And | Or | Xor => {
                // PLAN-1045 T-02: the typed i64 bit ops this lane's AAC
                // hosted consumption needs (the exact-digest algorithms are
                // xor-heavy; no shift operators exist on the
                // packages-aggregates-ct face — shifts are expressed via
                // mul/div, so Shl/Shr keep the named rejection below).
                // Total operations at I64 width — no range guards (AV
                // `eval_num` applies `wrap_int(I64, ..)`, a no-op here).
                match op {
                    And => self.fb.ins().band(a, b),
                    Or => self.fb.ins().bor(a, b),
                    _ => self.fb.ins().bxor(a, b),
                }
            }
            Shl | Shr => {
                return Err(unsupported(
                    "instruction",
                    "PLAN-972 typed bit/shift emission awaits the numeric backend unit",
                ))
            }
            _ => return Err(unsupported("instruction", "typed numeric op mismatch")),
        };
        self.word_to(dst, value);
        Ok(())
    }

    fn binary_u64(&mut self, op: NumOp, lhs: Value, rhs: Value) -> Result<Value, MnError> {
        use NumOp::*;
        if matches!(op, Div | Rem) {
            let nonzero = self.fb.ins().icmp_imm(IntCC::NotEqual, rhs, 0);
            let error = self.i32(-31);
            self.guard(nonzero, error);
            return Ok(match op {
                Div => self.fb.ins().udiv(lhs, rhs),
                _ => self.fb.ins().urem(lhs, rhs),
            });
        }

        let (value, overflow) = match op {
            Add => self.fb.ins().uadd_overflow(lhs, rhs),
            Sub => self.fb.ins().usub_overflow(lhs, rhs),
            Mul => self.fb.ins().umul_overflow(lhs, rhs),
            _ => {
                return Err(unsupported(
                    "instruction",
                    "U64 bit/shift emission is unsupported",
                ))
            }
        };
        let fits = self.fb.ins().icmp_imm(IntCC::Equal, overflow, 0);
        let error = self.i32(-30);
        self.guard(fits, error);
        Ok(value)
    }
}

/// PLAN-919: the R06 exit knobs + observation switch baked into the entry
/// wrapper — `mn_coll_observe_enable` / `mn_coll_set_budget` /
/// `mn_coll_cancel_after_work` / `mn_coll_fail_nth` run BEFORE the entry.
/// All-off is the historical wrapper (no extra instructions, no behavior
/// change); expectations never ride here.
/// PLAN-923: `fail_seam` is the per-seam injection knob
/// (`mn_coll_fail_nth_seam(seam, n)`); `fail_text_nth` / `fail_ledger_nth`
/// forward to the embedded text runtime's own seams (`ac_rt_fail_nth_alloc`
/// / `ac_rt_fail_ledger_nth`). The legacy global `fail_nth` remains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrapperKnobs {
    pub observe: bool,
    /// Disable per-operation text tracing for bounded native runs.
    pub quiet_text: bool,
    pub budget_bytes: Option<u64>,
    pub cancel_after_work: Option<u64>,
    pub fail_nth: Option<u64>,
    pub fail_seam: Option<(u32, u64)>,
    pub fail_text_nth: Option<u64>,
    pub fail_ledger_nth: Option<u64>,
    /// PLAN-1170 T-03: the program carries language-error edges — the
    /// wrapper reports an uncaught one (`MN-LANG-ERROR: …`, exit 70) right
    /// after the entry returns, before any drain or audit.
    pub lang_error: bool,
    /// PLAN-1180 T-02: the ordinary AC build links `mn-platform-shim` —
    /// bind its 4 ledger hooks into `ace-collections-runtime` before `entry`.
    pub bind_platform_ledger: bool,
    /// PLAN-1180 T-02: the ordinary AC build uses authorized WinSock calls —
    /// drain open sockets and call `WSACleanup` before `ExitProcess`.
    pub net_drain: bool,
    /// PLAN-1164: per-request language-lane nonce installed via
    /// `mn_coll_set_lang_nonce` before `entry` (0 outside the language lane).
    pub lang_nonce: u64,
    pub sched_drain: bool,
}

/// Adapt the collection internal out-cell ABI to the unchanged zero-argument
/// i32 process result. No expected value is supplied to the child.
pub fn emit_wrapper_coff(entry_symbol: &str, knobs: &WrapperKnobs) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::Cell,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
    )
}

/// PLAN-1181: Linux System V ELF counterpart of `emit_wrapper_coff`.
pub fn emit_wrapper_elf(entry_symbol: &str, knobs: &WrapperKnobs) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::Cell,
        crate::mn_target::TargetDesc::LINUX_X86_64,
    )
}

/// PLAN-1258: Linux ELF wrapper with optional wide-exit (`MN-LANG-EXIT`) reporting.
pub fn emit_wrapper_elf_with_wide_exit(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper_impl(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::Cell,
        crate::mn_target::TargetDesc::LINUX_X86_64,
        report_wide_exit,
    )
}

/// PLAN-1163 (T-03): the language lane's script entry with a `Dyn` result
/// — the wrapper unboxes the dynamic cell through `mn_coll_dyn_take` with
/// the i32 descriptor and exits with the payload (the AV script-exit
/// contract). A refused take keeps the frozen trap exit (70).
pub fn emit_wrapper_coff_dyn_entry(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    i32_words: [u64; 4],
) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::DynI32(i32_words),
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
    )
}

/// PLAN-1181: Linux System V ELF counterpart of `emit_wrapper_coff_dyn_entry`.
pub fn emit_wrapper_elf_dyn_entry(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    i32_words: [u64; 4],
) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::DynI32(i32_words),
        crate::mn_target::TargetDesc::LINUX_X86_64,
    )
}

/// PLAN-1258: Linux `DynI32` ELF wrapper with optional wide-exit (`MN-LANG-EXIT`) reporting.
pub fn emit_wrapper_elf_dyn_entry_with_wide_exit(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    i32_words: [u64; 4],
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper_impl(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::DynI32(i32_words),
        crate::mn_target::TargetDesc::LINUX_X86_64,
        report_wide_exit,
    )
}

pub fn emit_wrapper_coff_hosted(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper_coff_hosted_mode(entry_symbol, knobs, hosted_caps, ExitMode::Cell)
}

pub fn emit_wrapper_coff_hosted_mode(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    exit_mode: ExitMode,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        hosted_caps,
        &[],
        0,
        exit_mode,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
    )
}

pub fn emit_program_wrapper_coff(module: &MirModule) -> Result<Vec<u8>, MnError> {
    emit_program_wrapper_coff_with_knobs(module, &WrapperKnobs::default())
}

pub fn emit_program_wrapper_coff_with_knobs(
    module: &MirModule,
    knobs: &WrapperKnobs,
) -> Result<Vec<u8>, MnError> {
    emit_program_wrapper_coff_hosted(module, knobs, None)
}

pub fn emit_program_wrapper_coff_hosted(
    module: &MirModule,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
) -> Result<Vec<u8>, MnError> {
    emit_program_wrapper_coff_hosted_mode(module, knobs, hosted_caps, ExitMode::Cell)
}

pub fn emit_program_wrapper_coff_hosted_mode(
    module: &MirModule,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    exit_mode: ExitMode,
) -> Result<Vec<u8>, MnError> {
    emit_program_wrapper_hosted_mode_for(
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        module,
        knobs,
        hosted_caps,
        exit_mode,
        false,
    )
}

/// PLAN-1497: target-explicit hosted collections startup wrapper (Spark AArch64
/// ELF counterpart of `emit_wrapper_coff_hosted_mode`).
pub fn emit_wrapper_elf_hosted_mode_for(
    target: crate::mn_target::TargetDesc,
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    exit_mode: ExitMode,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper_impl(
        entry_symbol,
        knobs,
        hosted_caps,
        &[],
        0,
        exit_mode,
        target,
        report_wide_exit,
    )
}

/// PLAN-1497: target-explicit stateful hosted collections startup wrapper.
pub fn emit_program_wrapper_hosted_mode_for(
    target: crate::mn_target::TargetDesc,
    module: &MirModule,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    exit_mode: ExitMode,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| unsupported("entry", "missing collections entry"))?;
    let mut initializers = Vec::with_capacity(module.init.len());
    for &index in &module.init {
        let function = module
            .funcs
            .get(index as usize)
            .ok_or_else(|| unsupported("global-initializer", "missing collections initializer"))?;
        if !module.sig_of(function.sig).is_some_and(|sig| {
            sig.params.is_empty()
                && matches!(module.types.get(sig.result as usize), Some(MirType::I32))
        }) {
            return Err(unsupported(
                "global-initializer",
                "collections initializer needs zero arguments and I32 result",
            ));
        }
        initializers.push(symbols::function_symbol(&module.owner, &function.name));
    }
    emit_wrapper_impl(
        &symbols::function_symbol(&module.owner, &entry.name),
        knobs,
        hosted_caps,
        &initializers,
        module.globals.len(),
        exit_mode,
        target,
        report_wide_exit,
    )
}

/// PLAN-1163 (T-03) / PLAN-1164 (T-03): how the wrapper derives the process
/// exit (and optional text/object result frame) from the entry's out cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExitMode {
    /// The out cell IS the i32 result (the frozen cell ABI).
    #[default]
    Cell,
    /// The out cell holds a `Dyn` node; unbox an i32 through
    /// `mn_coll_dyn_take` (descriptor words carried) and exit with it.
    DynI32([u64; 4]),
    /// PLAN-1164 (T-03): dispatch a language-lane `Dyn` (or direct Text/List/
    /// Object) result through `mn_coll_dyn_result` — scalar i32/bool returns
    /// directly as exit code; Str/List/Object/Nil emits a nonce-authenticated
    /// `MN-LANG-RESULT` frame on stderr and exits 0.
    DynAuto,
}

/// PLAN-1164 (T-03): Windows COFF wrapper using `ExitMode::DynAuto`.
pub fn emit_wrapper_coff_dyn_auto(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::DynAuto,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
    )
}

/// PLAN-1164 / PLAN-1181: Linux ELF counterpart of `emit_wrapper_coff_dyn_auto`.
pub fn emit_wrapper_elf_dyn_auto(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper(
        entry_symbol,
        knobs,
        None,
        &[],
        0,
        ExitMode::DynAuto,
        crate::mn_target::TargetDesc::LINUX_X86_64,
    )
}

fn emit_wrapper(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    initializers: &[String],
    globals: usize,
    exit_mode: ExitMode,
    target: crate::mn_target::TargetDesc,
) -> Result<Vec<u8>, MnError> {
    emit_wrapper_impl(
        entry_symbol,
        knobs,
        hosted_caps,
        initializers,
        globals,
        exit_mode,
        target,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_wrapper_impl(
    entry_symbol: &str,
    knobs: &WrapperKnobs,
    hosted_caps: Option<(u64, u64)>,
    initializers: &[String],
    globals: usize,
    exit_mode: ExitMode,
    target: crate::mn_target::TargetDesc,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    let call_conv = target.call_conv();
    let exit_symbol = target.exit_import();
    let mut om = ObjectModule::new(
        ObjectBuilder::new(
            emit::make_isa_for_target(target)?,
            "mn-coll-start",
            default_libcall_names(),
        )
        .map_err(backend)?,
    );
    let entry = om
        .declare_function(entry_symbol, Linkage::Import, &signature_for(0, call_conv))
        .map_err(backend)?;
    let start_sig = Signature {
        call_conv,
        params: vec![],
        returns: vec![],
    };
    let start = om
        .declare_function(crate::config::START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(backend)?;
    let mut context = om.make_context();
    context.func.signature = start_sig;
    let mut fb_context = FunctionBuilderContext::new();
    {
        let mut fb = FunctionBuilder::new(&mut context.func, &mut fb_context);
        let block = fb.create_block();
        fb.switch_to_block(block);
        let slot =
            fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 3));
        let out = fb.ins().stack_addr(types::I64, slot, 0);
        let zero = fb.ins().iconst(types::I64, 0);
        fb.ins().store(MemFlags::new(), zero, out, 0);
        fb.ins().store(MemFlags::new(), zero, out, 8);
        // PLAN-919: install the observation switch / exit knobs before the
        // entry runs (plain u64-arg void calls; emitted only when set).
        {
            fn knob_u64(
                om: &mut ObjectModule,
                fb: &mut FunctionBuilder,
                call_conv: CallConv,
                name: &str,
                value: u64,
            ) -> Result<(), MnError> {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let f = om
                    .declare_function(name, Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let v = fb.ins().iconst(types::I64, value as i64);
                fb.ins().call(r, &[v]);
                Ok(())
            }
            if knobs.observe {
                let sig = Signature {
                    call_conv,
                    params: vec![],
                    returns: vec![],
                };
                let f = om
                    .declare_function("mn_coll_observe_enable", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                fb.ins().call(r, &[]);
            }
            if knobs.quiet_text {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I32)],
                    returns: vec![],
                };
                let f = om
                    .declare_function("ac_rt_trace_switch", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let off = fb.ins().iconst(types::I32, 0);
                fb.ins().call(r, &[off]);
            }
            if let Some((guest, managed)) = hosted_caps {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let f = om
                    .declare_function("mn_coll_set_hosted_caps", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let g = fb.ins().iconst(types::I64, guest as i64);
                let m = fb.ins().iconst(types::I64, managed as i64);
                fb.ins().call(r, &[g, m]);
            }
            if let Some(b) = knobs.budget_bytes {
                knob_u64(&mut om, &mut fb, call_conv, "mn_coll_set_budget", b)?;
            }
            if let Some(w) = knobs.cancel_after_work {
                knob_u64(&mut om, &mut fb, call_conv, "mn_coll_cancel_after_work", w)?;
            }
            if let Some(n) = knobs.fail_nth {
                knob_u64(&mut om, &mut fb, call_conv, "mn_coll_fail_nth", n)?;
            }
            if knobs.lang_nonce != 0 {
                knob_u64(
                    &mut om,
                    &mut fb,
                    call_conv,
                    "mn_coll_set_lang_nonce",
                    knobs.lang_nonce,
                )?;
            }
            if let Some((seam, n)) = knobs.fail_seam {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I32), AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let f = om
                    .declare_function("mn_coll_fail_nth_seam", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let s = fb.ins().iconst(types::I32, seam as i64);
                let v = fb.ins().iconst(types::I64, n as i64);
                fb.ins().call(r, &[s, v]);
            }
            // PLAN-923 S6/S7: the embedded text runtime owns its backing and
            // ledger-metadata injection (i32 channels).
            if let Some(n) = knobs.fail_text_nth {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I32)],
                    returns: vec![],
                };
                let f = om
                    .declare_function("ac_rt_fail_nth_alloc", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let v = fb.ins().iconst(types::I32, n as i64);
                fb.ins().call(r, &[v]);
            }
            if let Some(n) = knobs.fail_ledger_nth {
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I32)],
                    returns: vec![],
                };
                let f = om
                    .declare_function("ac_rt_fail_ledger_nth", Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let v = fb.ins().iconst(types::I32, n as i64);
                fb.ins().call(r, &[v]);
            }
        }
        let globals_frame = if globals > 0 {
            let slot =
                fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 40, 3));
            let frame = fb.ins().stack_addr(types::I64, slot, 0);
            let sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
                returns: vec![],
            };
            let open = om
                .declare_function("mn_coll_globals_open", Linkage::Import, &sig)
                .map_err(backend)?;
            let open = om.declare_func_in_func(open, fb.func);
            let count = fb.ins().iconst(types::I64, globals as i64);
            fb.ins().call(open, &[frame, count]);
            Some(frame)
        } else {
            None
        };
        for symbol in initializers {
            let callee = om
                .declare_function(symbol, Linkage::Import, &signature_for(0, call_conv))
                .map_err(backend)?;
            let callee = om.declare_func_in_func(callee, fb.func);
            fb.ins().call(callee, &[out]);
        }
        // PLAN-1170 T-03: the per-operation text trace is off before the
        // entry runs, so the uncaught-error message line is not buried in
        // it (the worker reads the transport line nearest before the
        // trailer).
        if knobs.lang_error {
            let sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I32)],
                returns: vec![],
            };
            let ops = om
                .declare_function(crate::console::LANG_TRACE_OPS_SYMBOL, Linkage::Import, &sig)
                .map_err(backend)?;
            let ops = om.declare_func_in_func(ops, fb.func);
            let off = fb.ins().iconst(types::I32, 0);
            fb.ins().call(ops, &[off]);
        }
        if knobs.bind_platform_ledger {
            let fn_sig = Signature {
                call_conv,
                params: vec![],
                returns: vec![AbiParam::new(types::I64)],
            };
            let find_sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I32), AbiParam::new(types::I32)],
                returns: vec![AbiParam::new(types::I64)],
            };
            let alloc_sig = Signature {
                call_conv,
                params: vec![
                    AbiParam::new(types::I32),
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I32),
                ],
                returns: vec![AbiParam::new(types::I32)],
            };
            let bind_sig = Signature {
                call_conv,
                params: vec![
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I64),
                    AbiParam::new(types::I64),
                ],
                returns: vec![],
            };
            let st_id = om
                .declare_function("mn_pio_state_address", Linkage::Import, &fn_sig)
                .map_err(backend)?;
            let xf_id = om
                .declare_function("mn_pio_xfer_state_address", Linkage::Import, &fn_sig)
                .map_err(backend)?;
            let fd_id = om
                .declare_function("mn_pio_local_find_slot", Linkage::Import, &find_sig)
                .map_err(backend)?;
            let al_id = om
                .declare_function("mn_pio_local_alloc_slot", Linkage::Import, &alloc_sig)
                .map_err(backend)?;
            let bind_id = om
                .declare_function("mn_pio_bind_ledger", Linkage::Import, &bind_sig)
                .map_err(backend)?;
            let st_ref = om.declare_func_in_func(st_id, fb.func);
            let xf_ref = om.declare_func_in_func(xf_id, fb.func);
            let fd_ref = om.declare_func_in_func(fd_id, fb.func);
            let al_ref = om.declare_func_in_func(al_id, fb.func);
            let bind_ref = om.declare_func_in_func(bind_id, fb.func);
            let st_addr = fb.ins().func_addr(types::I64, st_ref);
            let xf_addr = fb.ins().func_addr(types::I64, xf_ref);
            let fd_addr = fb.ins().func_addr(types::I64, fd_ref);
            let al_addr = fb.ins().func_addr(types::I64, al_ref);
            fb.ins()
                .call(bind_ref, &[st_addr, xf_addr, fd_addr, al_addr]);
        }
        if knobs.sched_drain {
            let le_addr = if knobs.lang_error {
                let sig = Signature {
                    call_conv,
                    params: vec![],
                    returns: vec![AbiParam::new(types::I64)],
                };
                let f = om
                    .declare_function(crate::console::LANG_ERROR_SYMBOL, Linkage::Import, &sig)
                    .map_err(backend)?;
                let r = om.declare_func_in_func(f, fb.func);
                let call = fb.ins().call(r, &[]);
                fb.inst_results(call)[0]
            } else {
                fb.ins().iconst(types::I64, 0)
            };
            let init_sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I64)],
                returns: vec![],
            };
            let init_id = om
                .declare_function("mn_coll_sched_init", Linkage::Import, &init_sig)
                .map_err(backend)?;
            let init_ref = om.declare_func_in_func(init_id, fb.func);
            fb.ins().call(init_ref, &[le_addr]);
        }
        let r = om.declare_func_in_func(entry, fb.func);
        fb.ins().call(r, &[out]);
        if knobs.sched_drain {
            let drain_sig = Signature {
                call_conv,
                params: vec![],
                returns: vec![],
            };
            let drain_id = om
                .declare_function("mn_coll_sched_drain", Linkage::Import, &drain_sig)
                .map_err(backend)?;
            let drain_ref = om.declare_func_in_func(drain_id, fb.func);
            fb.ins().call(drain_ref, &[]);
        }
        // PLAN-1170 T-03: an uncaught language error prints its marker line
        // here (the record clears); the process still leaves through the
        // lane's own exit audit below, with the language-error exit (73).
        let pending = if knobs.lang_error {
            let pending_sig = Signature {
                call_conv,
                params: vec![],
                returns: vec![AbiParam::new(types::I32)],
            };
            let pending = om
                .declare_function(
                    crate::console::LANG_ERROR_PENDING_SYMBOL,
                    Linkage::Import,
                    &pending_sig,
                )
                .map_err(backend)?;
            let pending = om.declare_func_in_func(pending, fb.func);
            // The pending bit is read FIRST — the print spends the record.
            let call = fb.ins().call(pending, &[]);
            let bit = fb.inst_results(call)[0];
            let pending = fb.ins().icmp_imm(IntCC::NotEqual, bit, 0);
            let void_sig = Signature {
                call_conv,
                params: vec![],
                returns: vec![],
            };
            let print = om
                .declare_function(
                    crate::console::LANG_ERROR_PRINT_SYMBOL,
                    Linkage::Import,
                    &void_sig,
                )
                .map_err(backend)?;
            let print = om.declare_func_in_func(print, fb.func);
            fb.ins().call(print, &[]);
            Some(pending)
        } else {
            None
        };
        let result = match exit_mode {
            ExitMode::Cell => fb.ins().load(types::I32, MemFlags::new(), out, 0),
            ExitMode::DynI32(_words) if pending.is_some() => {
                // PLAN-1170 T-03: an uncaught failure leaves a zero out cell —
                // the unbox is skipped (the exit below is 73 anyway).
                let unbox = fb.create_block();
                let failed = fb.create_block();
                fb.ins().brif(pending.unwrap(), failed, &[], unbox, &[]);
                fb.seal_block(failed);
                fb.seal_block(unbox);
                fb.switch_to_block(failed);
                let drop_sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let drop = om
                    .declare_function("mn_coll_drop", Linkage::Import, &drop_sig)
                    .map_err(backend)?;
                let drop = om.declare_func_in_func(drop, fb.func);
                fb.ins().call(drop, &[out]);
                fb.ins().iconst(types::I32, 0)
            }
            ExitMode::DynI32(words) => {
                // PLAN-1163: unbox the Dyn result cell into an i32 cell.
                let slot = fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    16,
                    3,
                ));
                let value_cell = fb.ins().stack_addr(types::I64, slot, 0);
                let zero = fb.ins().iconst(types::I64, 0);
                fb.ins().store(MemFlags::new(), zero, value_cell, 0);
                fb.ins().store(MemFlags::new(), zero, value_cell, 8);
                let bits = fb.ins().load(types::I64, MemFlags::new(), out, 0);
                let sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
                    returns: vec![AbiParam::new(types::I32)],
                };
                let mut sig = sig;
                for _ in 0..4 {
                    sig.params.push(AbiParam::new(types::I64));
                }
                let take = om
                    .declare_function("mn_coll_dyn_take", Linkage::Import, &sig)
                    .map_err(backend)?;
                let take = om.declare_func_in_func(take, fb.func);
                let mut args = vec![value_cell, bits];
                for word in words {
                    args.push(fb.ins().iconst(types::I64, word as i64));
                }
                let call = fb.ins().call(take, &args);
                let status = fb.inst_results(call)[0];
                // Refusal keeps the frozen trap exit (70) — the unit-level
                // checked() convention, one layer up.
                let ok = fb
                    .ins()
                    .icmp_imm(IntCC::SignedGreaterThanOrEqual, status, 0);
                let good = fb.create_block();
                let bad = fb.create_block();
                fb.ins().brif(ok, good, &[], bad, &[]);
                fb.switch_to_block(bad);
                fb.seal_block(bad);
                let trap_code = fb.ins().iconst(types::I32, 70);
                let exit_sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I32)],
                    returns: vec![],
                };
                let exit = om
                    .declare_function(exit_symbol, Linkage::Import, &exit_sig)
                    .map_err(backend)?;
                let exit = om.declare_func_in_func(exit, fb.func);
                fb.ins().call(exit, &[trap_code]);
                fb.ins().return_(&[]);
                fb.switch_to_block(good);
                fb.seal_block(good);
                let value = fb.ins().load(types::I32, MemFlags::new(), value_cell, 0);
                // Release the entry's moved Dyn cell and the unboxed value
                // cell — the process is about to exit and the live audit
                // runs first (mn_coll_summary).
                let drop_sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let drop = om
                    .declare_function("mn_coll_drop", Linkage::Import, &drop_sig)
                    .map_err(backend)?;
                let drop = om.declare_func_in_func(drop, fb.func);
                fb.ins().call(drop, &[value_cell]);
                fb.ins().call(drop, &[out]);
                value
            }
            ExitMode::DynAuto => {
                // PLAN-1164 (T-03): define the canonical 6-entry type table in
                // read-only COFF data and invoke `mn_coll_dyn_result(out, &table)`.
                let table = crate::collections_layout::canonical_result_type_table();
                let mut raw = Vec::with_capacity(6 * 32);
                for words in &table {
                    for w in words {
                        raw.extend_from_slice(&w.to_le_bytes());
                    }
                }
                let data_id = om
                    .declare_data("mn_lang_result_types", Linkage::Local, false, false)
                    .map_err(backend)?;
                let mut dd = DataDescription::new();
                dd.define(raw.into_boxed_slice());
                om.define_data(data_id, &dd).map_err(backend)?;
                let table_gv = om.declare_data_in_func(data_id, fb.func);

                let dyn_res_sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
                    returns: vec![AbiParam::new(types::I32)],
                };
                let dyn_res = om
                    .declare_function("mn_coll_dyn_result", Linkage::Import, &dyn_res_sig)
                    .map_err(backend)?;
                let dyn_res = om.declare_func_in_func(dyn_res, fb.func);

                let drop_sig = Signature {
                    call_conv,
                    params: vec![AbiParam::new(types::I64)],
                    returns: vec![],
                };
                let drop = om
                    .declare_function("mn_coll_drop", Linkage::Import, &drop_sig)
                    .map_err(backend)?;
                let drop = om.declare_func_in_func(drop, fb.func);

                if let Some(pending_flag) = pending {
                    let ok_blk = fb.create_block();
                    let fail_blk = fb.create_block();
                    let merge = fb.create_block();
                    fb.append_block_param(merge, types::I32);
                    fb.ins().brif(pending_flag, fail_blk, &[], ok_blk, &[]);
                    fb.seal_block(fail_blk);
                    fb.seal_block(ok_blk);

                    fb.switch_to_block(fail_blk);
                    fb.ins().call(drop, &[out]);
                    let zero_exit = fb.ins().iconst(types::I32, 0);
                    fb.ins().jump(merge, &[zero_exit.into()]);

                    fb.switch_to_block(ok_blk);
                    let table_ptr = fb.ins().global_value(types::I64, table_gv);
                    let call = fb.ins().call(dyn_res, &[out, table_ptr]);
                    let val = fb.inst_results(call)[0];
                    fb.ins().call(drop, &[out]);
                    fb.ins().jump(merge, &[val.into()]);

                    fb.switch_to_block(merge);
                    fb.seal_block(merge);
                    fb.block_params(merge)[0]
                } else {
                    let table_ptr = fb.ins().global_value(types::I64, table_gv);
                    let call = fb.ins().call(dyn_res, &[out, table_ptr]);
                    let val = fb.inst_results(call)[0];
                    fb.ins().call(drop, &[out]);
                    val
                }
            }
        };
        if let Some(frame) = globals_frame {
            let sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I64)],
                returns: vec![],
            };
            let close = om
                .declare_function("mn_coll_globals_close", Linkage::Import, &sig)
                .map_err(backend)?;
            let close = om.declare_func_in_func(close, fb.func);
            fb.ins().call(close, &[frame]);
        }
        if knobs.net_drain {
            let drain_sig = Signature {
                call_conv,
                params: vec![],
                returns: vec![AbiParam::new(types::I32)],
            };
            let drain = om
                .declare_function("mn_pio_net_drain", Linkage::Import, &drain_sig)
                .map_err(backend)?;
            let drain_ref = om.declare_func_in_func(drain, fb.func);
            fb.ins().call(drain_ref, &[]);
        }
        let summary_sig = Signature {
            call_conv,
            params: vec![],
            returns: vec![],
        };
        let summary = om
            .declare_function("mn_coll_summary", Linkage::Import, &summary_sig)
            .map_err(backend)?;
        let r = om.declare_func_in_func(summary, fb.func);
        fb.ins().call(r, &[]);
        let exit_sig = Signature {
            call_conv,
            params: vec![AbiParam::new(types::I32)],
            returns: vec![],
        };
        let exit = om
            .declare_function(exit_symbol, Linkage::Import, &exit_sig)
            .map_err(backend)?;
        let r = om.declare_func_in_func(exit, fb.func);
        // PLAN-1170 T-03: an uncaught language error is the language-error
        // exit (73). Round-2 review: the exit alone is guest-reachable, so
        // a pending failure ALSO writes the worker's trailer line as the
        // LAST stderr line, right before `ExitProcess` (after the exit
        // audit, which may print its own summary lines).
        if let Some(pending) = pending {
            let failed = fb.create_block();
            let clean = fb.create_block();
            fb.ins().brif(pending, failed, &[], clean, &[]);
            fb.switch_to_block(failed);
            crate::console::emit_lang_error_trailer_for(&mut om, &mut fb, call_conv)?;
            fb.ins().jump(clean, &[]);
            fb.seal_block(failed);
            fb.seal_block(clean);
            fb.switch_to_block(clean);
        }
        let result = match pending {
            Some(pending) => {
                let is_pending = fb.ins().icmp_imm(IntCC::NotEqual, pending, 0);
                let trap = fb
                    .ins()
                    .iconst(types::I32, crate::config::LANG_ERROR_EXIT_CODE as i64);
                fb.ins().select(is_pending, trap, result)
            }
            None => result,
        };
        if report_wide_exit
            && target.os() == crate::mn_target::TargetOs::Linux
            && matches!(exit_mode, ExitMode::Cell | ExitMode::DynI32(_))
        {
            let wide_sig = Signature {
                call_conv,
                params: vec![AbiParam::new(types::I32)],
                returns: vec![],
            };
            let wide_id = om
                .declare_function(
                    crate::console::LANG_EXIT_REPORT_SYMBOL,
                    Linkage::Import,
                    &wide_sig,
                )
                .map_err(backend)?;
            let wide_ref = om.declare_func_in_func(wide_id, fb.func);
            fb.ins().call(wide_ref, &[result]);
        }
        fb.ins().call(r, &[result]);
        fb.ins().return_(&[]);
        fb.seal_all_blocks();
        fb.finalize();
    }
    emit::prepare_elf_data(target, &mut context);
    om.define_function(start, &mut context).map_err(backend)?;
    om.finish().emit().map_err(backend)
}

#[cfg(test)]
mod checked_unit_tests {
    use super::*;
    #[test]
    fn live_admission_keeps_exact_coff_fingerprint_and_metadata() {
        let source="enum Token { Data(Str)\nEnd }\nfn make() Token { return Token.Data(\"中\") }\nfn main() int { var xs=List<Token>.new()\n let made=make()\n xs.push(made.move)\n let t=xs.remove(0)\n is t { Data(s) -> { return s.len()+41 } End -> { return 0 } } }";
        let cold = crate::collections_frontend::cold(source, "mn.at").unwrap();
        let runtime = crate::collections_runtime::Identity {
            abi: crate::collections_runtime::ABI.into(),
            build_key: "proof-control".into(),
            content_hash: "proof-control".into(),
        };
        for raw in cold.units {
            let raw_fp = crate::fingerprint::unit_fingerprint(&raw).unwrap();
            let raw_bytes = emit_unit_coff(&raw).unwrap().bytes;
            let expected =
                crate::cache::CoffMeta::for_collections_unit(&raw, raw_fp.clone(), &runtime)
                    .unwrap();
            let checked = CheckedCollectionUnit::admit(std::rc::Rc::new(raw)).unwrap();
            let mut alias = checked.module_rc();
            assert!(std::rc::Rc::get_mut(&mut alias).is_none());
            assert_eq!(
                crate::fingerprint::checked_collection_fp(&checked).unwrap(),
                raw_fp
            );
            assert_eq!(emit_checked(&checked).unwrap().bytes, raw_bytes);
            assert_eq!(
                crate::cache::CoffMeta::for_checked_collections(&checked, &runtime).unwrap(),
                expected
            );
        }
    }
    #[test]
    fn live_admission_still_rejects_unchecked_or_wrong_profile_modules() {
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        unit.funcs[0].sig = u32::MAX;
        assert!(CheckedCollectionUnit::admit(std::rc::Rc::new(unit)).is_err());
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        unit.profile = ace_av_core::contract::AV_PROFILE.into();
        assert!(CheckedCollectionUnit::admit(std::rc::Rc::new(unit)).is_err());
    }
    #[test]
    fn checked_i32_shift_emits_coff_and_rejects_narrow_variants() {
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        let t_i32 = unit.intern_type(MirType::I32);
        let c1 = unit.consts.len() as u32;
        unit.consts.push(ace_av_core::mir::MirConst::I32(21));
        let c2 = unit.consts.len() as u32;
        unit.consts.push(ace_av_core::mir::MirConst::I32(1));
        unit.funcs[0].slots = vec![
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks[0].instrs = vec![
            MirInstr::Const { dst: 0, value: c1 },
            MirInstr::Const { dst: 1, value: c2 },
            MirInstr::Bin {
                op: BinOp::Num {
                    op: NumOp::Shl,
                    ty: NumTy::I32,
                },
                dst: 2,
                lhs: 0,
                rhs: 1,
            },
        ];
        unit.funcs[0].blocks[0].term = ace_av_core::mir::Terminator::Return { value: 2 };
        let coff = emit_unit_coff(&unit).expect("i32 Shl emits COFF");
        assert!(!coff.bytes.is_empty());
        unit.funcs[0].blocks[0].instrs[2] = MirInstr::Bin {
            op: BinOp::Num {
                op: NumOp::Shr,
                ty: NumTy::I32,
            },
            dst: 2,
            lhs: 0,
            rhs: 1,
        };
        assert!(!emit_unit_coff(&unit)
            .expect("i32 Shr emits COFF")
            .bytes
            .is_empty());
        let t_u32 = unit.intern_type(MirType::U32);
        let u1 = unit.consts.len() as u32;
        unit.consts.push(ace_av_core::mir::MirConst::U32(21));
        let u2 = unit.consts.len() as u32;
        unit.consts.push(ace_av_core::mir::MirConst::U32(1));
        unit.funcs[0].slots = vec![
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_u32,
                name: None,
            },
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_u32,
                name: None,
            },
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_u32,
                name: None,
            },
            ace_av_core::mir::MirSlot {
                kind: ace_av_core::mir::SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks[0].instrs = vec![
            MirInstr::Const { dst: 0, value: u1 },
            MirInstr::Const { dst: 1, value: u2 },
            MirInstr::Bin {
                op: BinOp::Num {
                    op: NumOp::Shl,
                    ty: NumTy::U32,
                },
                dst: 2,
                lhs: 0,
                rhs: 1,
            },
            MirInstr::Const { dst: 3, value: c1 },
        ];
        unit.funcs[0].blocks[0].term = ace_av_core::mir::Terminator::Return { value: 3 };
        let err = emit_unit_coff(&unit).expect_err("U32 shift remains named unsupported");
        assert_eq!(err.code(), "mn.unsupported.instruction");
    }

    #[test]
    fn plan1583_scalar_leaf_frameless_and_zero_share() {
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        let t_i32 = unit.intern_type(MirType::I32);
        let t_i64 = unit.intern_type(MirType::I64);
        let t_bool = unit.intern_type(MirType::Bool);
        let t_f64 = unit.intern_type(MirType::F64);
        let sig = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_i32, t_i64, t_bool, t_f64],
            result: t_i32,
        }));
        let c1 = unit.consts.len() as u32;
        unit.consts.push(MirConst::I32(1));
        unit.funcs[0].sig = sig;
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i32,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i64,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Param,
                ty: t_bool,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Param,
                ty: t_f64,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].spans.clear();
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![
                MirInstr::Const { dst: 4, value: c1 },
                MirInstr::Copy { dst: 5, src: 0 },
                MirInstr::Bin {
                    op: BinOp::AddI32,
                    dst: 6,
                    lhs: 5,
                    rhs: 4,
                },
            ],
            term: Terminator::Return { value: 6 },
        }];
        let elf = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("scalar leaf emits ELF");
        let raw = String::from_utf8_lossy(&elf.bytes);
        assert!(
            !raw.contains("mn_coll_frame_open"),
            "pure scalar leaf must omit mn_coll_frame_open"
        );
        assert!(
            !raw.contains("mn_coll_frame_leave"),
            "pure scalar leaf must omit mn_coll_frame_leave"
        );
        assert!(
            !raw.contains("mn_coll_share"),
            "pure scalar leaf must omit mn_coll_share"
        );

        // Negative control 1: lang_err == true retains managed frame.
        let elf_le = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, true)
            .expect("lang_err unit emits ELF");
        let raw_le = String::from_utf8_lossy(&elf_le.bytes);
        assert!(
            raw_le.contains("mn_coll_frame_open"),
            "lang_err must keep frame_open"
        );
        assert!(
            raw_le.contains("mn_coll_frame_leave"),
            "lang_err must keep frame_leave"
        );
        assert!(
            !raw_le.contains("mn_coll_share"),
            "lang_err scalar unit still avoids mn_coll_share"
        );

        // Negative control 2: TEST_OMIT_FRAME_FREE retains frame_open (non-frameless).
        test_omit_frame_free(true);
        let elf_omit = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("omit flag unit emits ELF");
        let omitted_returns = test_omitted_returns();
        test_omit_frame_free(false);
        assert_eq!(
            omitted_returns, 1,
            "TEST_OMIT_FRAME_FREE probe must still count return"
        );
        assert!(String::from_utf8_lossy(&elf_omit.bytes).contains("mn_coll_frame_open"));
    }

    #[test]
    fn plan1583_borrowed_list_param_and_negative_controls() {
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        let t_i32 = unit.intern_type(MirType::I32);
        let t_list = unit.intern_type(MirType::List(ListTypeRef { elem: t_i32 }));
        let t_str = unit.intern_type(MirType::Str);
        let sig_len = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_list],
            result: t_i32,
        }));
        unit.funcs[0].sig = sig_len;
        unit.funcs[0].spans.clear();
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_list,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![MirInstr::ListLen { dst: 1, src: 0 }],
            term: Terminator::Return { value: 1 },
        }];
        assert!(can_borrow_container_param(&unit, &unit.funcs[0], 0));
        let elf = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("list_len_leaf emits ELF");
        let raw = String::from_utf8_lossy(&elf.bytes);
        assert!(
            !raw.contains("mn_coll_share"),
            "read-only List param must skip mn_coll_share"
        );
        assert!(
            !raw.contains("mn_coll_frame_open"),
            "read-only ListLen leaf must skip frame_open"
        );
        assert!(
            !raw.contains("mn_coll_frame_leave"),
            "read-only ListLen leaf must skip frame_leave"
        );

        // Negative control 3: returning List param disables BorrowedParam & frameless.
        let sig_id = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_list],
            result: t_list,
        }));
        unit.funcs[0].sig = sig_id;
        unit.funcs[0].blocks[0].instrs.clear();
        unit.funcs[0].blocks[0].term = Terminator::Return { value: 0 };
        assert!(
            !can_borrow_container_param(&unit, &unit.funcs[0], 0),
            "returning a List param must not borrow caller cell"
        );
        let elf_ret = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("returning List emits ELF");
        let raw_ret = String::from_utf8_lossy(&elf_ret.bytes);
        assert!(raw_ret.contains("mn_coll_share"));
        assert!(raw_ret.contains("mn_coll_frame_open"));

        // Negative control 4: owned Str local disables frameless.
        let c_str = unit.consts.len() as u32;
        unit.consts
            .push(MirConst::Str(b"hi".to_vec().into_boxed_slice()));
        unit.funcs[0].sig = sig_len;
        unit.funcs[0].slots.push(MirSlot {
            kind: SlotKind::Temp,
            ty: t_str,
            name: None,
        });
        unit.funcs[0].blocks[0].instrs = vec![
            MirInstr::Const {
                dst: 2,
                value: c_str,
            },
            MirInstr::ListLen { dst: 1, src: 0 },
        ];
        unit.funcs[0].blocks[0].term = Terminator::Return { value: 1 };
        let elf_str = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("owned Str local emits ELF");
        let raw_str = String::from_utf8_lossy(&elf_str.bytes);
        assert!(
            raw_str.contains("mn_coll_frame_open"),
            "owned Str local must keep frame_open"
        );
        assert!(
            raw_str.contains("mn_coll_frame_leave"),
            "owned Str local must keep frame_leave"
        );

        // Positive control 5: zero-managed-slot scalar Call unit also omits frame_open/leave.
        let callee_sig = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_i32],
            result: t_i32,
        }));
        unit.imports.push(MirImport {
            symbol: "fn:helper".into(),
            sig: callee_sig,
            effect: Effect::Pure,
            env: None,
        });
        unit.funcs[0].sig = callee_sig;
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i32,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks[0].instrs = vec![MirInstr::Call {
            callee: CalleeRef::Import(0),
            dst: 1,
            args: vec![0],
        }];
        unit.funcs[0].blocks[0].term = Terminator::Return { value: 1 };
        let elf_call = emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("scalar Call unit emits ELF");
        let raw_call = String::from_utf8_lossy(&elf_call.bytes);
        assert!(
            !raw_call.contains("mn_coll_frame_open"),
            "zero-managed-slot Call unit omits frame_open"
        );
        assert!(
            !raw_call.contains("mn_coll_frame_leave"),
            "zero-managed-slot Call unit omits frame_leave"
        );
        assert!(
            !raw_call.contains("mn_coll_share"),
            "scalar Call unit avoids mn_coll_share"
        );
    }

    #[test]
    fn plan1583_needed_scratch_cells_array_new_and_nested_field_set() {
        let mut unit = crate::collections_frontend::cold("fn main() int { return 42 }", "mn.at")
            .unwrap()
            .units
            .remove(0);
        let t_i32 = unit.intern_type(MirType::I32);
        let t_pt = unit.intern_type(MirType::Record(ace_av_core::mir::RecordTypeRef {
            owner_module: "mn".into(),
            name: "Pt".into(),
            fields: vec![ace_av_core::mir::MirFieldDef {
                name: "x".into(),
                ty: t_i32,
            }],
        }));
        let t_outer = unit.intern_type(MirType::Record(ace_av_core::mir::RecordTypeRef {
            owner_module: "mn".into(),
            name: "Outer".into(),
            fields: vec![ace_av_core::mir::MirFieldDef {
                name: "inner".into(),
                ty: t_pt,
            }],
        }));
        let t_arr_pt = unit.intern_type(MirType::Array(ace_av_core::mir::ArrayTypeRef {
            elem: t_pt,
            len: 1,
        }));
        let t_arr_i32 = unit.intern_type(MirType::Array(ace_av_core::mir::ArrayTypeRef {
            elem: t_i32,
            len: 1,
        }));

        // F-01: ArrayNew with non-owned Record element needs scratch cells (transfer_arg stages scratch+1).
        let sig_arr_pt = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_pt],
            result: t_arr_pt,
        }));
        unit.funcs[0].sig = sig_arr_pt;
        unit.funcs[0].spans.clear();
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_pt,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_arr_pt,
                name: None,
            },
        ];
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![MirInstr::ArrayNew {
                dst: 1,
                array_ty: t_arr_pt,
                elems: vec![0],
            }],
            term: Terminator::Return { value: 1 },
        }];
        assert_eq!(
            needed_scratch_cells(&unit, &unit.funcs[0], false),
            2,
            "ArrayNew of non-owned Record must reserve 2 scratch cells"
        );
        emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("ArrayNew<Pt> emits ELF cleanly");

        // Positive contrast: ArrayNew<I32> needs 0 scratch cells.
        let sig_arr_i32 = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_i32],
            result: t_arr_i32,
        }));
        unit.funcs[0].sig = sig_arr_i32;
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i32,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: t_arr_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![MirInstr::ArrayNew {
                dst: 1,
                array_ty: t_arr_i32,
                elems: vec![0],
            }],
            term: Terminator::Return { value: 1 },
        }];
        assert_eq!(
            needed_scratch_cells(&unit, &unit.funcs[0], false),
            0,
            "ArrayNew of plain scalar I32 needs 0 scratch cells"
        );

        // F-02: nested FieldSet (path.len() > 1) with scalar value must reserve 2 scratch cells.
        let sig_fset = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_outer, t_i32],
            result: t_i32,
        }));
        unit.funcs[0].sig = sig_fset;
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_outer,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![MirInstr::FieldSet {
                root: 0,
                path: vec![0, 0],
                value: 1,
            }],
            term: Terminator::Return { value: 1 },
        }];
        assert_eq!(
            needed_scratch_cells(&unit, &unit.funcs[0], false),
            2,
            "nested FieldSet (path.len() > 1) must reserve 2 scratch cells"
        );
        emit_unit_elf_for(crate::mn_target::TargetDesc::LINUX_AARCH64, &unit, false)
            .expect("nested FieldSet emits ELF cleanly");

        // Positive contrast: single-hop FieldSet (path.len() == 1) with scalar value needs 0 scratch cells.
        let sig_fset1 = unit.intern_type(MirType::Fn(FnSig {
            params: vec![t_pt, t_i32],
            result: t_i32,
        }));
        unit.funcs[0].sig = sig_fset1;
        unit.funcs[0].slots = vec![
            MirSlot {
                kind: SlotKind::Param,
                ty: t_pt,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Param,
                ty: t_i32,
                name: None,
            },
        ];
        unit.funcs[0].blocks = vec![MirBlock {
            instrs: vec![MirInstr::FieldSet {
                root: 0,
                path: vec![0],
                value: 1,
            }],
            term: Terminator::Return { value: 1 },
        }];
        assert_eq!(
            needed_scratch_cells(&unit, &unit.funcs[0], false),
            0,
            "single-hop FieldSet with scalar value needs 0 scratch cells"
        );
    }
}
