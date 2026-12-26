//! PLAN-924: shared closures-profile MIR -> native CLIF/COFF.
//!
//! A SEPARATE admission + emission family from the collections recipes: the
//! shared `av.closures/1` verify contract stays untouched (the AV side keeps
//! its full surface); THIS module admits only the frozen native closure
//! domain — explicit `move` captures of `Str`/owned records, by-value
//! scalars, typed-only deep-clone captures, `Closure` values over
//! i32-lambda signatures — and emits real machine code: CreateClosure is a
//! staged runtime transaction, CallClosure is a genuine Cranelift
//! `call_indirect` through the pre-admitted target, EnvGet is a handle
//! share. No instruction dispatch, no constant folding of the K02 factory
//! into `42`, no interpreter.

use crate::gen1_codegen::Audit;
use crate::gen1_trace as detail;
use crate::{emit, symbols, MnError};
use ace_av_core::contract::AV_CLOSURES_PROFILE;
use ace_av_core::mir::*;
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    types, AbiParam, Block, FuncRef, InstBuilder, MemFlags, Signature, StackSlotData,
    StackSlotKind, TrapCode, Type, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, DataDescription, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::BTreeMap;

pub use crate::closures_layout::{Descriptor, ABI};

fn unsupported(kind: &'static str, message: impl Into<String>) -> MnError {
    MnError::Unsupported(kind, message.into())
}
fn backend(e: impl std::fmt::Display) -> MnError {
    MnError::Backend(e.to_string())
}

/// The value domain a capture/factory operand may carry on the native
/// closure surface: scalars, owned `Str`, non-recursive owned records
/// (fields in the same resource domain) and closure values.
///
/// PLAN-1170 (T-04): `language` selects the ordinary-language route's
/// widened domain — a frozen caller (`false`) admits and rejects exactly
/// the pre-1170 surface.
fn capture_value_domain(m: &MirModule, ty: TypeIdx, language: bool) -> Result<(), MnError> {
    match m.types.get(ty as usize) {
        Some(MirType::I32)
        | Some(MirType::Bool)
        | Some(MirType::Str)
        | Some(MirType::Record(_)) => Ok(()),
        // PLAN-1170 (T-04): List/Variant cells capture like any other
        // runtime cell (env staging is type-generic: validate + retain) —
        // a Shared capture's one-element List cell included.
        Some(MirType::List(_)) | Some(MirType::Array(_)) | Some(MirType::Variant(_)) if language => Ok(()),
        other => Err(unsupported(
            "capture",
            format!(
                "capture type {other:?} is outside the native closure domain (i32/bool \
                 by value, explicit move Str, non-recursive owned records{}{}",
                // PLAN-1170 (T-04): the widened route names its extra cells.
                if language {
                    ", List \\\n                 and Variant cells"
                } else {
                    ""
                },
                "; closures, dyn and wide scalars stay \
                 unsupported (§5.1))"
            ),
        )),
    }
}
/// Lambda signatures: i32 params, i32 result (the frozen K02 shape).
///
/// PLAN-1170 (T-04): `language` admits a signature carrying a component
/// outside that shape when every component sits in the ordinary-fn value
/// domain (the cells ABI carries a closure's params/result exactly like a
/// call's); a frozen caller keeps the K02-only rejection.
fn lambda_signature_domain(m: &MirModule, sig: &FnSig, language: bool) -> Result<(), MnError> {
    let k02 = !sig.params.is_empty()
        && sig
            .params
            .iter()
            .all(|p| matches!(m.types.get(*p as usize), Some(MirType::I32)))
        && matches!(m.types.get(sig.result as usize), Some(MirType::I32));
    if k02 {
        return Ok(());
    }
    // Round-2 review: `language == false` is the base behavior exactly
    // (1791e9abf8) — an i32 result over any parameter list, the empty
    // list included; the non-empty requirement is the K02 shape only.
    if !language {
        for p in &sig.params {
            if !matches!(m.types.get(*p as usize), Some(MirType::I32)) {
                return Err(unsupported(
                    "closure-sig",
                    "native closure lambda parameters must be i32",
                ));
            }
        }
        if !matches!(m.types.get(sig.result as usize), Some(MirType::I32)) {
            return Err(unsupported(
                "closure-sig",
                "native closure lambda results must be i32",
            ));
        }
        return Ok(());
    }
    fn_signature_domain(m, sig, language, false).map_err(|e| match e {
        MnError::Unsupported(kind, message) => unsupported(
            if kind == "param" {
                "closure-sig-param"
            } else {
                "closure-sig-result"
            },
            format!(
                "native closure lambda {message} (the frozen K02 shape is i32 params/i32 result)"
            ),
        ),
        other => other,
    })
}
/// Factory/ordinary `fn` signatures on this surface: params/results stay in
/// the value domain (no container parameters/results).
///
/// PLAN-1170 (T-04): `language` widens the value domain to the container /
/// view / char carriers (a frozen caller keeps "no container
/// parameters/results").
fn fn_signature_domain(
    m: &MirModule,
    sig: &FnSig,
    language: bool,
    platform: bool,
) -> Result<(), MnError> {
    let check = |t: TypeIdx, face: &'static str| -> Result<(), MnError> {
        match m.types.get(t as usize) {
            Some(MirType::I32)
            | Some(MirType::Bool)
            | Some(MirType::Str)
            | Some(MirType::Record(_))
            | Some(MirType::Closure(_)) => Ok(()),
            // PLAN-1170 (T-04): container params/results cross on the I64
            // handle carrier (the collections lane's PLAN-946 admission).
            Some(MirType::List(_)) | Some(MirType::Array(_)) | Some(MirType::Variant(_)) | Some(MirType::Place(_))
                if language =>
            {
                Ok(())
            }
            // PLAN-1147 T-02b: the program type table's stdlib signatures
            // (e.g. the i64-returning file queries) are declared, not called,
            // by an ordinary package project. PLAN-1448: the same authorized
            // route carries the compiler's typed numeric functions (u64
            // literal magnitude helpers and their scalar conversions).
            Some(MirType::I64)
            | Some(MirType::U64)
            | Some(MirType::I8)
            | Some(MirType::U8)
            | Some(MirType::U32)
            | Some(MirType::F32)
            | Some(MirType::F64)
                if platform =>
            {
                Ok(())
            }
            // PLAN-1170 (T-04): read-only view params (a method's text
            // slice argument) and the char scalar ride the same carrier.
            Some(MirType::StrView) | Some(MirType::RecordView(_)) | Some(MirType::Char)
                if language =>
            {
                Ok(())
            }
            // PLAN-1163 (T-03): the language lane's Unit signature
            // component (print intrinsics return Unit; script entries are
            // Unit-result) — a value-less shape, never a payload.
            Some(MirType::Unit) => Ok(()),
            other => Err(unsupported(
                face,
                format!(
                    "fn signature component {other:?} is outside the native closure source ABI"
                ),
            )),
        }
    };
    for p in &sig.params {
        check(*p, "param")?;
    }
    check(sig.result, "result")
}

/// Native admission for ONE closures-profile unit: profile door, shared
/// verify, the limited type/instruction/capture whitelists (named
/// rejections — never silent widening of the AV contract), then layout
/// descriptors.
pub fn admit_layouts(m: &MirModule) -> Result<Vec<Descriptor>, MnError> {
    admit_layouts_with(m, false)
}

/// PLAN-1147 T-02b (ruling 6a): the explicit authorized platform-call route
/// of the ordinary package lane. `language` still selects the widened
/// container domain; `platform` additionally admits `PlatformCall`, which
/// every frozen caller (and the default entry) keeps rejecting by name.
pub fn admit_layouts_platform(
    m: &MirModule,
    language: bool,
    platform: bool,
) -> Result<Vec<Descriptor>, MnError> {
    crate::reject_fixed_arrays(m)?;
    admit_layouts_impl(m, language, platform)
}

/// PLAN-1170 (T-04): `language` selects the ordinary-language route's
/// widened domain (container cells next to closures). Every frozen caller —
/// the closures tiers, the incremental session, the cold producer, the cache
/// re-admission — keeps the pre-1170 whitelist: a container there is still
/// the named type-face rejection its suites pin.
pub fn admit_layouts_with(m: &MirModule, language: bool) -> Result<Vec<Descriptor>, MnError> {
    admit_layouts_impl(m, language, false)
}

fn admit_layouts_impl(
    m: &MirModule,
    language: bool,
    platform: bool,
) -> Result<Vec<Descriptor>, MnError> {
    let _layout = detail::stage("layout");
    crate::reject_fixed_arrays(m)?;
    // PLAN-1147 T-02b (ruling 6a): the authorized platform-call route is the
    // CLOSURE/CONTAINER emitter path — it rides the widened domain that
    // PLAN-1170 put on the ordinary-language route (the std.file face returns
    // `?List<int>`), plus the checked platform calls below.
    let language = language || platform;
    if m.profile != AV_CLOSURES_PROFILE {
        return Err(unsupported(
            "profile",
            "closures emitter requires av.closures/1",
        ));
    }
    if !m.is_unit || m.funcs.len() != 1 {
        return Err(unsupported(
            "unit-shape",
            "closures codegen requires one function unit",
        ));
    }
    let verify = detail::stage("verify_mir");
    ace_av_core::verify_mir(m).map_err(|e| MnError::Admit("mir", format!("{e:?}")))?;
    drop(verify);
    for ty in &m.types {
        match ty {
            MirType::I32
            | MirType::Bool
            | MirType::Str
            | MirType::StrView
            | MirType::Record(_)
            | MirType::RecordView(_)
            | MirType::Fn(_)
            | MirType::Closure(_)
            // PLAN-1170 (T-04): the char scalar (its codepoint) — the text
            // arms below read and write it.
            => {}
            MirType::Char if language => {}
            // PLAN-1147 T-02b: the program-level type table of an authorized
            // package project carries the stdlib module signatures (e.g. the
            // i64-returning file queries) even when this unit never uses
            // them; no instruction reads such a type here, so admission lets
            // the table through on the authorized route only.
            MirType::I64
            | MirType::U64
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::F32
            | MirType::F64
                if platform => {}
            // PLAN-1170 (T-04): the container surface a closures-lane unit
            // may carry next to its closure vocabulary (ported from the
            // collections lane's `admit_layouts`; same cells, same
            // `mn_coll_*` runtime).
            | MirType::List(_)
            | MirType::Array(_)
            | MirType::Variant(_)
                if language => {}
            MirType::Place(p) if language => {
                // PLAN-1223: match `collections_lower.rs:201` — `av.aggregates/1`
                // widens owned-element places alongside `BorrowEnd` drop.
                let aggregates = m.capabilities.iter().any(|c| c == "av.aggregates/1");
                if !matches!(m.types[p.elem as usize], MirType::I32 | MirType::Bool) && !aggregates
                {
                    return Err(unsupported(
                        "place",
                        "place element must be Copy (i32/bool)",
                    ));
                }
            }
            // PLAN-1163 (T-03): the language lane's Unit token (print call
            // slots, script entry results) — kind 0, no machine value.
            | MirType::Unit => {}
            other => {
                return Err(unsupported(
                    "type",
                    format!(
                        "closures native type {other:?} is not supported — the native \
                         closure domain is scalars/Str/owned records/closures{} (§5.1)",
                        // PLAN-1170 (T-04): the widened route names its extra cells.
                        if language {
                            "/List/Variant/checked places"
                        } else {
                            ""
                        }
                    ),
                ))
            }
        }
    }
    for ty in &m.types {
        match ty {
            // Non-recursive owned records whose fields stay in the resource
            // domain (scalars + owned text) — a record field never carries a
            // container/closure (verify already forbids containers; the
            // closure arm is this family's own named rejection).
            MirType::Record(r) | MirType::RecordView(r) => {
                for f in &r.fields {
                    // PLAN-1170 (T-04): on the language route a field may
                    // hold any value the fn domain carries (List/Variant
                    // cells included — a method's `events` list, an `Option`
                    // field); closures and places stay out (no destructor
                    // story in a field). A frozen caller keeps the
                    // pre-1170 field whitelist and its message.
                    let widened = language
                        && matches!(
                            m.types.get(f.ty as usize),
                            Some(MirType::StrView)
                                | Some(MirType::List(_))
                                | Some(MirType::Array(_))
                                | Some(MirType::Variant(_))
                                | Some(MirType::Record(_))
                                | Some(MirType::Unit)
                                | Some(MirType::Char)
                        );
                    let ok = widened
                        || matches!(
                            m.types.get(f.ty as usize),
                            Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Str)
                        );
                    if !ok {
                        return Err(unsupported(
                            "record-field",
                            if language {
                                "native closure record fields must be \
                                 i32/bool/Str/char/List/Variant/records"
                            } else {
                                "native closure record fields must be i32/bool/Str"
                            },
                        ));
                    }
                }
            }
            MirType::Fn(s) => fn_signature_domain(m, s, language, platform)?,
            MirType::Closure(s) => lambda_signature_domain(m, s, language)?,
            MirType::List(l) if language => {
                let _ = l;
                let elem = m.types.get(l.elem as usize);
                if matches!(
                    elem,
                    Some(MirType::Place(_)) | Some(MirType::Fn(_)) | Some(MirType::Closure(_))
                ) {
                    return Err(unsupported(
                        "list-element",
                        "list element must be a value (not a place/fn/closure)",
                    ));
                }
            }
            _ => {}
        }
    }
    let f = &m.funcs[0];
    // A closure BODY's declared env stays in the capture value domain; the
    // ENTRY shape (zero-param i32, env=None) is the driver's entry check.
    if let Some(env) = &f.env {
        for ty in env {
            capture_value_domain(m, *ty, language)?;
        }
    }
    for block in &f.blocks {
        for i in &block.instrs {
            if let MirInstr::CreateClosure { captures, .. } = i {
                for c in captures {
                    match c.kind {
                        CaptureKind::Move | CaptureKind::Clone => {
                            capture_value_domain(m, f.slots[c.src as usize].ty, language)?
                        }
                        CaptureKind::Borrow | CaptureKind::MoveFromEnv | CaptureKind::Shared => {
                            return Err(unsupported(
                                "capture",
                                format!(
                                    "{:?} captures are outside the native closure domain \
                                     (explicit move, by-value scalars and typed-only deep \
                                     clones; the shared/AV contracts keep their own support)",
                                    c.kind
                                ),
                            ))
                        }
                    }
                }
            }
            if let MirInstr::Call {
                callee: CalleeRef::Func(_),
                ..
            } = i
            {
                return Err(unsupported(
                    "callee",
                    "closure units require imported function calls",
                ));
            }
            if let MirInstr::Call {
                callee: CalleeRef::Import(ii),
                ..
            } = i
            {
                // PLAN-1362: a named function item is also a zero-capture
                // closure, so its unit has a (empty) environment ABI. A
                // direct call to it is valid when the caller materializes
                // that empty environment; a capturing closure body still
                // has no value to supply and stays rejected.
                if m.imports[*ii as usize]
                    .env
                    .as_ref()
                    .is_some_and(|env| !env.is_empty())
                {
                    return Err(unsupported(
                        "call",
                        "a closure body is invoked through its closure value, never directly",
                    ));
                }
            }
            // PLAN-1170 (T-04): the frozen instruction whitelist; the
            // widened arms below ride ONLY the ordinary-language route.
            let frozen = matches!(
                i,
                MirInstr::Const { .. }
                    | MirInstr::Copy { .. }
                    | MirInstr::Bin { .. }
                    | MirInstr::Un { .. }
                    | MirInstr::Call { .. }
                    | MirInstr::Aggregate { .. }
                    | MirInstr::FieldGet { .. }
                    | MirInstr::Clone { .. }
                    | MirInstr::Move { .. }
                    | MirInstr::View { .. }
                    | MirInstr::BorrowEnd { .. }
                    | MirInstr::Drop { .. }
                    | MirInstr::StrLen { .. }
                    | MirInstr::CreateClosure { .. }
                    | MirInstr::CallClosure { .. }
                    | MirInstr::EnvGet { .. }
                    // PLAN-1163 (T-03): console/1 print — formatted by the
                    // collections runtime helpers.
                    | MirInstr::HostCall { .. }
            );
            // PLAN-1170 (T-04): the container arms ported from the
            // collections lane (List/Variant/Place + the record
            // FieldMove/FieldSet they read through), the text/char
            // expression arms (ported from the collections lane; char IS its
            // codepoint), text scan `find` over text cells, and integer →
            // owned text (f-strings).
            let widened = language
                && matches!(
                    i,
                    MirInstr::FieldMove { .. }
                        | MirInstr::FieldSet { .. }
                        | MirInstr::ArrayNew { .. }
                        | MirInstr::ListNew { .. }
                        | MirInstr::ListLen { .. }
                        | MirInstr::ListPush { .. }
                        | MirInstr::ListInsert { .. }
                        | MirInstr::ListGet { .. }
                        | MirInstr::ListSet { .. }
                        | MirInstr::ListRemove { .. }
                        | MirInstr::ListFieldGet { .. }
                        | MirInstr::ListFieldView { .. }
                        | MirInstr::ListPlace { .. }
                        | MirInstr::PlaceGet { .. }
                        | MirInstr::PlaceSet { .. }
                        | MirInstr::VariantPack { .. }
                        | MirInstr::VariantSwitch { .. }
                        | MirInstr::VariantGuard { .. }
                        | MirInstr::VariantProject { .. }
                        | MirInstr::StrLenBytes { .. }
                        | MirInstr::StrCmp { .. }
                        | MirInstr::StrCharAt { .. }
                        | MirInstr::StrSlice { .. }
                        | MirInstr::StrToOwned { .. }
                        | MirInstr::StrFromChar { .. }
                        | MirInstr::StrConcat { .. }
                        | MirInstr::CharToCodepoint { .. }
                        | MirInstr::CharFromCodepoint { .. }
                        | MirInstr::StrFind { .. }
                        | MirInstr::StrTrim { .. }
                        | MirInstr::TextDisplay { .. }
                        | MirInstr::Conv { .. }
                );
            // PLAN-1147 T-02b (ruling 6a): ONLY the explicitly authorized
            // ordinary-package route admits platform calls; every frozen
            // caller keeps the named rejection below.
            let platform_call = platform && matches!(i, MirInstr::PlatformCall { .. });
            if !frozen && !widened && !platform_call {
                return Err(unsupported(
                    "instruction",
                    format!("closures native instruction {i:?} is not supported"),
                ));
            }
        }
    }
    for import in &m.imports {
        if !import.symbol.starts_with("fn:") {
            return Err(unsupported(
                "import",
                format!("non-function closure import {}", import.symbol),
            ));
        }
        if let Some(env) = &import.env {
            for ty in env {
                capture_value_domain(m, *ty, language)?;
            }
        }
    }
    if platform {
        // PLAN-1147 T-02b (ruling 7b): the authorized route lays out only the
        // types its unit uses (slots + own signature, closed under children);
        // an unused stdlib declaration never reaches the layout contract.
        let f = &m.funcs[0];
        let mut roots: Vec<TypeIdx> = f.slots.iter().map(|s| s.ty).collect();
        if let Some(sig) = m.sig_of(f.sig) {
            roots.extend(sig.params.iter().copied());
            roots.push(sig.result);
        }
        return crate::closures_layout::descriptors_reachable(m, Some(&roots));
    }
    crate::closures_layout::descriptors(m)
}

fn signature(count: usize) -> Signature {
    signature_for(count, CallConv::WindowsFastcall)
}

fn signature_for(count: usize, call_conv: CallConv) -> Signature {
    Signature {
        call_conv,
        params: (0..count)
            .map(|_| AbiParam::new(types::I64))
            .chain([AbiParam::new(types::I64)]) // trailing out-cell
            .collect(),
        returns: vec![],
    }
}

pub fn emit_unit_coff(m: &MirModule) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts(m)?;
    emit_admitted(m, &layouts, false, false, false)
}

/// PLAN-1147 T-02b: the authorized ordinary-package unit object (the widened
/// container domain plus checked platform calls).
pub fn emit_unit_coff_platform(m: &MirModule, lang_err: bool) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_platform(m, true, true)?;
    emit_admitted(m, &layouts, lang_err, true, true)
}

/// PLAN-1063: Linux System V ELF counterpart of `emit_unit_coff_platform`.
pub fn emit_unit_elf_platform(m: &MirModule, lang_err: bool) -> Result<emit::UnitObject, MnError> {
    emit_unit_elf_for(
        crate::mn_target::TargetDesc::LINUX_X86_64,
        m,
        lang_err,
        true,
    )
}

/// PLAN-1170 (T-04): the ordinary-language route's unit object (the widened
/// container domain).
pub fn emit_unit_coff_language(m: &MirModule) -> Result<emit::UnitObject, MnError> {
    emit_unit_coff_language_with(m, false)
}

/// PLAN-1170 T-03 (D-1170-04): the ordinary-language route's unit object for
/// a program that carries language-error edges (`lang_err`; see the
/// collections lowerer's `emit_unit_coff_language`).
pub fn emit_unit_coff_language_with(
    m: &MirModule,
    lang_err: bool,
) -> Result<emit::UnitObject, MnError> {
    let layouts = admit_layouts_with(m, true)?;
    emit_admitted(m, &layouts, lang_err, true, false)
}

/// PLAN-1063: Linux System V ELF counterpart of `emit_unit_coff_language_with`.
pub fn emit_unit_elf_language_with(
    m: &MirModule,
    lang_err: bool,
) -> Result<emit::UnitObject, MnError> {
    emit_unit_elf_for(
        crate::mn_target::TargetDesc::LINUX_X86_64,
        m,
        lang_err,
        false,
    )
}

pub(crate) fn emit_unit_elf_for(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    platform: bool,
) -> Result<emit::UnitObject, MnError> {
    emit_unit_elf_audited(target, m, lang_err, platform, None)
}

pub(crate) fn emit_unit_elf_audited(
    target: crate::mn_target::TargetDesc,
    m: &MirModule,
    lang_err: bool,
    platform: bool,
    audit: Option<&mut Audit<'_>>,
) -> Result<emit::UnitObject, MnError> {
    let layouts = if platform {
        admit_layouts_platform(m, true, true)?
    } else {
        admit_layouts_with(m, true)?
    };
    emit_admitted_for(m, &layouts, lang_err, true, platform, target, audit)
}

/// PLAN-1147 T-02b: the platform axis of the object cache identity — the
/// granted module's platform import set. A unit with a different call set
/// (or none) never aliases this object.
pub fn platform_cache_axis(unit: &MirModule) -> String {
    let mut symbols: Vec<&str> = unit.host_imports.iter().map(|h| h.symbol.as_str()).collect();
    symbols.sort_unstable();
    symbols.dedup();
    format!(
        "platform=1:{}",
        &crate::cache::content_hash(symbols.join(",").as_bytes())[..16]
    )
}
/// `language` is the route: the ordinary-language route's emission may
/// carry the widened container/text domain; a frozen caller (`false`) is
/// emitted exactly as before PLAN-1170.
fn emit_admitted(
    m: &MirModule,
    layouts: &[Descriptor],
    lang_err: bool,
    language: bool,
    platform: bool,
) -> Result<emit::UnitObject, MnError> {
    emit_admitted_for(
        m,
        layouts,
        lang_err,
        language,
        platform,
        crate::mn_target::TargetDesc::WINDOWS_X86_64,
        None,
    )
}

fn emit_admitted_for(
    m: &MirModule,
    layouts: &[Descriptor],
    lang_err: bool,
    language: bool,
    platform: bool,
    target: crate::mn_target::TargetDesc,
    audit: Option<&mut Audit<'_>>,
) -> Result<emit::UnitObject, MnError> {
    // PLAN-1147 T-02b: the authorized route emits the widened domain too.
    let language = language || platform;
    let call_conv = target.call_conv();
    let isa_timer = detail::stage("isa");
    let isa = match &audit {
        Some(audit) => audit.make_isa(target)?,
        None => emit::make_isa_for_target(target)?,
    };
    drop(isa_timer);
    detail::isa(isa.as_ref());
    let object_timer = detail::stage("object_module");
    let mut om = ObjectModule::new(
        ObjectBuilder::new(isa, "mn-closures", default_libcall_names()).map_err(backend)?,
    );
    drop(object_timer);
    let f = &m.funcs[0];
    let mir_sig = m
        .sig_of(f.sig)
        .ok_or_else(|| unsupported("fn-sig", "missing signature"))?
        .clone();
    // A closure BODY carries its env as the LEADING machine param
    // (§5.2: env + out/result + the declared params).
    let env_body = f.env.is_some();
    let sig = signature_for(mir_sig.params.len() + env_body as usize, call_conv);
    let symbol = symbols::function_symbol(&m.owner, &f.name);
    if let Some(audit) = audit {
        audit.record(om.isa(), &symbol)?;
    }
    let id = om
        .declare_function(&symbol, Linkage::Export, &sig)
        .map_err(backend)?;
    let context_timer = detail::stage("context");
    let mut context = om.make_context();
    drop(context_timer);
    context.func.signature = sig;
    let mut imports = Vec::new();
    for import in &m.imports {
        let name = symbols::import_symbol(&m.owner, &import.symbol)?;
        let import_sig = m
            .sig_of(import.sig)
            .ok_or_else(|| unsupported("fn-sig", "missing import signature"))?
            .clone();
        let sig = signature_for(import_sig.params.len() + import.env.is_some() as usize, call_conv);
        let declared = om
            .declare_function(&name, Linkage::Import, &sig)
            .map_err(backend)?;
        imports.push((import.symbol.clone(), name, declared));
    }
    let builder_timer = detail::stage("function_builder_context");
    let mut fb_context = FunctionBuilderContext::new();
    drop(builder_timer);
    {
        let builder = detail::stage("function_builder");
        let mut fb = FunctionBuilder::new(&mut context.func, &mut fb_context);
        drop(builder);
        let _clif = detail::stage("clif");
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
        let frame_slot =
            // size_of::<runtime Frame>() = 5 × u64 — keep in lockstep with
            // collections-runtime's `Frame`.
            fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 40, 3));
        let frame = fb.ins().stack_addr(types::I64, frame_slot, 0);
        let zero = fb.ins().iconst(types::I64, 0);
        let trap = fb.create_block();
        fb.append_block_param(trap, types::I32);
        // PLAN-1170 T-03: the failure return of a language-error unit (one
        // shared block, filled below when the unit propagates failures).
        let lang_fail = fb.create_block();
        let import_refs = imports
            .iter()
            .map(|(_, _, declared)| om.declare_func_in_func(*declared, fb.func))
            .collect();
        let mut lower = Lower {
            fb,
            om: &mut om,
            m,
            blocks,
            trap,
            cells: zero,
            output: *params.last().unwrap(),
            env_param: env_body.then(|| params[0]),
            param_base: env_body as usize,
            helpers: BTreeMap::new(),
            literals: BTreeMap::new(),
            import_refs,
            scratch: f.slots.len() as u32,
            descriptors: layouts.to_vec(),
            language,
            platform,
            lang_err: None,
            lang_fail,
            lang_invoke: None,
            lang_lit: 0,
            lang_invoke_index: None,
            lang_under_invoke: false,
            lang_frame: Some(frame),
            lang_raise: None,
            lang_env: None,
            verified_slots: vec![false; f.slots.len()],
            call_conv,
        };
        lower.lang_env = lower.env_param;
        // The env pin precedes every fallible prologue step: an in-flight
        // call keeps the environment alive past its last closure owner.
        if let Some(env) = lower.env_param {
            lower.checked("mn_coll_env_pin", &[(env, types::I64)])?;
        }
        // PLAN-1170 T-03: a language-error unit stages the index-error
        // message in five cells past the frame's own two.
        let count = lower.i64(f.slots.len() as i64 + 2 + if lang_err { 5 } else { 0 });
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
        if lang_err {
            lower.lang_err = Some(lower.lang_error_address()?);
        }
        for (i, slot) in f
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == SlotKind::Param)
        {
            let dst = lower.addr(i as u32);
            if matches!(
                m.types[slot.ty as usize],
                MirType::StrView | MirType::RecordView(_)
            ) {
                let bits = lower.fb.ins().load(
                    types::I64,
                    MemFlags::new(),
                    params[i + lower.param_base],
                    0,
                );
                lower.fb.ins().store(MemFlags::new(), bits, dst, 0);
            } else {
                // PLAN-1170 (T-04): container (List/Variant) params SHARE —
                // the collections lane's PLAN-946 rule (the callee's facts
                // never drop a view param).
                let container = matches!(
                    m.types[slot.ty as usize],
                    MirType::List(_) | MirType::Array(_) | MirType::Variant(_)
                );
                let name = if container || !ace_av_core::ownership::type_is_owned(m, slot.ty) {
                    "mn_coll_share"
                } else {
                    "mn_coll_move"
                };
                lower.checked(
                    name,
                    &[
                        (dst, types::I64),
                        (params[i + lower.param_base], types::I64),
                    ],
                )?;
            }
            lower.check_slot(i as u32, false)?;
        }
        let mut immutable_verified = vec![false; f.slots.len()];
        for (i, slot) in f
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == SlotKind::Param)
        {
            let kind = layouts[slot.ty as usize].kind;
            if kind != 0 && kind != 5 {
                immutable_verified[i] = true;
            }
        }
        for block in &f.blocks {
            for instr in &block.instrs {
                for s in invalidated_slots(m, instr) {
                    if let Some(v) = immutable_verified.get_mut(s as usize) {
                        *v = false;
                    }
                }
            }
            match &block.term {
                Terminator::Invoke { message, .. } => {
                    if let Some(v) = immutable_verified.get_mut(*message as usize) {
                        *v = false;
                    }
                }
                Terminator::Raise { destination, .. } => {
                    if let Some(v) = immutable_verified.get_mut(*destination as usize) {
                        *v = false;
                    }
                }
                _ => {}
            }
        }
        let mut order: Vec<_> = (0..f.blocks.len()).collect();
        order.retain(|i| *i != f.entry as usize);
        order.insert(0, f.entry as usize);
        for (ordinal, bi) in order.into_iter().enumerate() {
            if ordinal != 0 {
                lower.fb.switch_to_block(lower.blocks[bi]);
            }
            lower.verified_slots.clone_from(&immutable_verified);
            lower.lang_invoke = lower.lang_invoke_of(bi);
            // PLAN-1170 T-03: with no `Invoke` guarding this block, a call
            // that failed leaves the frame immediately.
            lower.lang_under_invoke = matches!(f.blocks[bi].term, Terminator::Invoke { .. });
            for instruction in &f.blocks[bi].instrs {
                let is_call = matches!(
                    instruction,
                    MirInstr::Call { .. } | MirInstr::CallClosure { .. }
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
                    // return — the frame is NOT swept here and the out cell
                    // is zeroed instead.
                    if lower.lang_err.is_some() {
                        let set = lower.lang_error_set();
                        let normal = lower.fb.create_block();
                        let raise = lower.lang_raise_block();
                        lower.fb.ins().brif(set, raise, &[], normal, &[]);
                        lower.fb.switch_to_block(normal);
                    }
                    lower.check_slot(*value, false)?;
                    let src = lower.addr(*value);
                    let name =
                        if ace_av_core::ownership::type_is_owned(m, f.slots[*value as usize].ty) {
                            "mn_coll_move"
                        } else {
                            "mn_coll_share"
                        };
                    lower.checked(name, &[(lower.output, types::I64), (src, types::I64)])?;
                    if let Some(env) = lower.env_param {
                        lower.checked("mn_coll_env_unpin", &[(env, types::I64)])?;
                    }
                    lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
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
                    if let Some(env) = lower.env_param {
                        lower.checked("mn_coll_env_unpin", &[(env, types::I64)])?;
                    }
                    lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
                    let fail = lower.lang_fail;
                    lower.fb.ins().jump(fail, &[]);
                }
                Terminator::LangFail { .. } => {
                    if let Some(env) = lower.env_param {
                        lower.checked("mn_coll_env_unpin", &[(env, types::I64)])?;
                    }
                    lower.checked("mn_coll_frame_leave", &[(frame, types::I64)])?;
                    let err = lower.fb.ins().iconst(types::I32, 9);
                    lower.fb.ins().jump(trap, &[err.into()]);
                }
            }
        }
        if lang_err {
            lower.lang_emit_raise_block(false)?;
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
    detail::define(|| om.define_function(id, &mut context)).map_err(backend)?;
    detail::code(&context);
    let finish = detail::stage("finish");
    let product = om.finish();
    drop(finish);
    let emit = detail::stage("object_emit");
    let bytes = product.emit().map_err(backend)?;
    drop(emit);
    if bytes.len() > crate::config::MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "object-size",
            "closures COFF over budget".into(),
        ));
    }
    Ok(emit::UnitObject {
        symbol,
        bytes,
        imports: imports
            .into_iter()
            .map(|(symbol, resolved, _)| (symbol, resolved))
            .collect(),
    })
}

struct Lower<'a, 'b> {
    fb: FunctionBuilder<'a>,
    om: &'b mut ObjectModule,
    m: &'b MirModule,
    blocks: Vec<Block>,
    trap: Block,
    cells: Value,
    output: Value,
    /// The env handle of the body being emitted (leading machine param).
    env_param: Option<Value>,
    /// Machine param index offset (1 for env bodies).
    param_base: usize,
    helpers: BTreeMap<&'static str, FuncRef>,
    literals: BTreeMap<u32, cranelift_module::DataId>,
    import_refs: Vec<FuncRef>,
    scratch: u32,
    descriptors: Vec<Descriptor>,
    call_conv: CallConv,
    /// PLAN-1170 (T-04): is this the ordinary-language route? Gates the
    /// emission that differs from the frozen admission (`BorrowEnd` drops
    /// the token cell there instead of only zeroing it).
    language: bool,
    /// PLAN-1147 T-02b (ruling 6a): the explicit authorized platform-call
    /// route. Only this route emits `PlatformCall` (through the same
    /// `mn-platform-shim` symbols the console/scheduler lanes link).
    platform: bool,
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
    /// PLAN-1170 T-03: a closure body's env handle — the raise exit unpins
    /// it before the frame leaves, exactly like the body's own return.
    lang_env: Option<Value>,
    verified_slots: Vec<bool>,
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
                    && !matches!(m.types[ty as usize], MirType::List(_) | MirType::Array(_) | MirType::Variant(_))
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
    /// Move the pending message into the handler slot as a fresh owned TEXT
    /// node (the record clears); the slot's own descriptor binds it.
    fn lang_take(&mut self, message: SlotId) -> Result<(), MnError> {
        let record = self.lang_err.expect("language-error unit");
        let cells = self.cells;
        let index = self.i64(i64::from(message));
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
        let index = self.i64(i64::from(message));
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
        if let Some(env) = self.lang_env {
            self.checked("mn_coll_env_unpin", &[(env, types::I64)])?;
        }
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
        // kind 0 = scalar, kind 5 = closure env handle: no runtime type
        // binding (the env admission runs at target/pin time).
        if desc.kind == 0 || desc.kind == 5 {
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
        if !bind && self.verified_slots.get(slot as usize).copied().unwrap_or(false) {
            return Ok(());
        }
        let ty = self.m.funcs[0].slots[slot as usize].ty;
        let kind = self.descriptors[ty as usize].kind;
        if kind != 0 && kind != 5 {
            let bits = self.bits(slot);
            self.check_bits(bits, ty, bind)?;
            if let Some(v) = self.verified_slots.get_mut(slot as usize) {
                *v = true;
            }
        }
        Ok(())
    }
    fn i64(&mut self, n: i64) -> Value {
        self.fb.ins().iconst(types::I64, n)
    }
    fn i32(&mut self, n: i32) -> Value {
        self.fb.ins().iconst(types::I32, n as i64)
    }
    fn addr(&mut self, s: u32) -> Value {
        self.fb.ins().iadd_imm(self.cells, s as i64 * 16)
    }
    fn bits(&mut self, s: u32) -> Value {
        let a = self.addr(s);
        self.fb.ins().load(types::I64, MemFlags::new(), a, 0)
    }
    fn scalar(&mut self, s: u32) -> Value {
        let v = self.bits(s);
        self.fb.ins().ireduce(types::I32, v)
    }
    fn word_to(&mut self, s: u32, value: Value) {
        let a = self.addr(s);
        self.fb.ins().store(MemFlags::new(), value, a, 0);
    }
    fn float_of(&mut self, fty: Type, bits: Value) -> Value {
        if fty == types::F32 {
            let narrow = self.fb.ins().ireduce(types::I32, bits);
            self.fb.ins().bitcast(types::F32, MemFlags::new(), narrow)
        } else {
            self.fb.ins().bitcast(fty, MemFlags::new(), bits)
        }
    }
    fn float_word(&mut self, value: Value, fty: Type) -> Value {
        if fty == types::F32 {
            let narrow = self.fb.ins().bitcast(types::I32, MemFlags::new(), value);
            self.fb.ins().uextend(types::I64, narrow)
        } else {
            self.fb.ins().bitcast(types::I64, MemFlags::new(), value)
        }
    }
    fn scalar_to(&mut self, s: u32, value: Value) {
        let a = self.addr(s);
        let bits = self.fb.ins().uextend(types::I64, value);
        self.fb.ins().store(MemFlags::new(), bits, a, 0);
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
    /// A staging guard: on failure the runtime DISCARDS the partially
    /// staged env (reverse order, allocation-free) before the trap fires,
    /// so a failed CreateClosure leaves no live env bytes.
    fn discard_guard(&mut self, okay: Value, error: Value, prep: Value) {
        let next = self.fb.create_block();
        let bad = self.fb.create_block();
        self.fb.ins().brif(okay, next, &[], bad, &[]);
        self.fb.switch_to_block(bad);
        let _ = self.call("mn_coll_env_discard", &[(prep, types::I64)], None);
        self.fb.ins().jump(self.trap, &[error.into()]);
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
    fn instruction(&mut self, instruction: &MirInstr) -> Result<(), MnError> {
        use MirInstr::*;
        let reads = match instruction {
            Copy { src, .. } | Move { src, .. } | Clone { src, .. } | View { src, .. } => {
                vec![*src]
            }
            BorrowEnd { .. } => vec![],
            Drop { slot } => vec![*slot],
            StrLen { view, .. } | StrLenBytes { view, .. } | Conv { src: view, .. } => vec![*view],
            StrCmp { lhs, rhs, .. } => vec![*lhs, *rhs],
            StrCharAt { view, index, .. }
            | StrSlice {
                view, start: index, ..
            } => {
                vec![*view, *index]
            }
            StrToOwned { view, .. } => vec![*view],
            StrFind {
                text,
                pattern,
                start,
                ..
            } => vec![*text, *pattern, *start],
            StrTrim { view, .. } => vec![*view],
            TextDisplay { src, .. } => vec![*src],
            StrConcat { lhs, rhs, .. } => vec![*lhs, *rhs],
            StrFromChar { ch, .. }
            | CharToCodepoint { ch, .. }
            | CharFromCodepoint { code: ch, .. } => {
                vec![*ch]
            }
            FieldGet { base, .. } | FieldMove { root: base, .. } => vec![*base],
            FieldSet { root, value, .. } => vec![*root, *value],
            ListLen { src, .. } | VariantGuard { src, .. } => vec![*src],
            ListPlace { base, index, .. }
            | ListFieldView { base, index, .. } => vec![*base, *index],
            PlaceGet { src, .. } => vec![*src],
            PlaceSet { place, value } => vec![*place, *value],
            ListPush { root, value }
            | ListInsert { root, value, .. }
            | ListSet { root, value, .. } => vec![*root, *value],
            ListGet { base, .. } | ListFieldGet { base, .. } => vec![*base],
            ListRemove { root, .. } | VariantProject { root, .. } => vec![*root],
            VariantPack { payload, .. } | VariantSwitch { payload, .. } => {
                payload.iter().copied().collect()
            }
            Aggregate { operands, .. } | Call { args: operands, .. } => operands.clone(),
            CreateClosure { captures, .. } => captures.iter().map(|c| c.src).collect(),
            CallClosure { closure, args, .. } => std::iter::once(*closure)
                .chain(args.iter().copied())
                .collect(),
            _ => vec![],
        };
        for slot in reads {
            self.check_slot(slot, false)?;
        }
        let propagate_verified = match instruction {
            Copy { dst, src } | Move { dst, src } | View { dst, src } => {
                let src_ok = self.verified_slots.get(*src as usize).copied().unwrap_or(false);
                let d_ty = self.m.funcs[0].slots[*dst as usize].ty as usize;
                let s_ty = self.m.funcs[0].slots[*src as usize].ty as usize;
                let dd = &self.descriptors[d_ty];
                let sd = &self.descriptors[s_ty];
                src_ok
                    && dd.kind != 0
                    && dd.kind != 5
                    && dd.kind == sd.kind
                    && dd.arity == sd.arity
                    && dd.words() == sd.words()
            }
            _ => false,
        };
        for s in invalidated_slots(self.m, instruction) {
            if let Some(v) = self.verified_slots.get_mut(s as usize) {
                *v = false;
            }
        }
        self.instruction_inner(instruction)?;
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
            | ListFieldView { dst, .. }
            | ListPlace { dst, .. }
            | PlaceGet { dst, .. }
            | VariantPack { dst, .. }
            | VariantProject { dst, .. }
            | StrSlice { dst, .. }
            | StrConcat { dst, .. }
            | StrFromChar { dst, .. }
            | StrToOwned { dst, .. }
            | StrTrim { dst, .. }
            | StrUpper { dst, .. }
            | StrLower { dst, .. }
            | TextDisplay { dst, .. }
            | CreateClosure { dst, .. }
            | CallClosure { dst, .. }
            | EnvGet { dst, .. }
            | Conv { dst, .. }
            | Call { dst, .. } => Some(*dst),
            VariantSwitch { root, .. } => Some(*root),
            _ => None,
        };
        if let Some(dst) = dst {
            let bind = matches!(
                instruction,
                Const { .. }
                    | Aggregate { .. }
                    | CreateClosure { .. }
                    | ArrayNew { .. }
                    | ListNew { .. }
                    | VariantPack { .. }
                    | VariantSwitch { .. }
                    // fresh text allocations bind their type too
                    | StrSlice { .. }
                    | StrConcat { .. }
                    | StrFromChar { .. }
                    | StrToOwned { .. }
                    | StrTrim { .. }
                    | StrUpper { .. }
                    | StrLower { .. }
                    | TextDisplay { .. }
            );
            if propagate_verified && !bind {
                if let Some(v) = self.verified_slots.get_mut(dst as usize) {
                    *v = true;
                }
            } else {
                // PLAN-1170 T-03: a failed callee answers zero values, so its
                // result cell is not a value to check (see the collections
                // lowerer's `instruction`).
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
    fn instruction_inner(&mut self, instruction: &MirInstr) -> Result<(), MnError> {
        use MirInstr::*;
        match instruction {
            Const { dst, value } => match &self.m.consts[*value as usize] {
                MirConst::I32(n) => {
                    let v = self.i32(*n);
                    self.scalar_to(*dst, v);
                }
                MirConst::Bool(b) => {
                    let v = self.i32(*b as i32);
                    self.scalar_to(*dst, v);
                }
                // PLAN-1170 (T-04): a char constant is its codepoint.
                MirConst::Char(c) => {
                    let v = self.i32(*c as u32 as i32);
                    self.scalar_to(*dst, v);
                }
                MirConst::I64(n) => {
                    let v = self.fb.ins().iconst(types::I64, *n);
                    self.word_to(*dst, v);
                }
                MirConst::F64Bits(n) => {
                    let v = self.fb.ins().iconst(types::I64, *n as i64);
                    self.word_to(*dst, v);
                }
                MirConst::F32Bits(n) => {
                    let v = self.fb.ins().iconst(types::I64, *n as i64);
                    self.word_to(*dst, v);
                }
                MirConst::U64(n) => {
                    let v = self.fb.ins().iconst(types::I64, *n as i64);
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
                                &format!("mn_clslit_{value}"),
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
                c => return Err(unsupported("const", format!("closures constant {c:?}"))),
            },
            Copy { dst, src } | Move { dst, src } | Clone { dst, src } => {
                let (dst, src) = (self.addr(*dst), self.addr(*src));
                let name = match instruction {
                    Clone { .. } => "mn_coll_clone",
                    Move { .. } => "mn_coll_move",
                    _ => "mn_coll_share",
                };
                self.checked(name, &[(dst, types::I64), (src, types::I64)])?;
            }
            View { dst, src } => {
                let bits = self.bits(*src);
                let dst = self.addr(*dst);
                let zero = self.i64(0);
                self.fb.ins().store(MemFlags::new(), bits, dst, 0);
                self.fb.ins().store(MemFlags::new(), zero, dst, 8);
            }
            BorrowEnd { token } => {
                let dst = self.addr(*token);
                if self.language {
                    // PLAN-1170 (T-04): the collections lane's rule — DROP
                    // the token cell. A literal-backed operand ended as a
                    // borrowed view owns its native materialization and must
                    // release it (measured: a text-scan pattern literal
                    // ended by BorrowEnd leaked under the old zero-only
                    // clear → `collections-live`); a true view carries no
                    // ownership, and the runtime's drop of a non-owned cell
                    // only writes EMPTY (safe to repeat).
                    self.call("mn_coll_drop", &[(dst, types::I64)], None)?;
                } else {
                    // The frozen emission (byte-identical): zero-only clear.
                    let zero = self.i64(0);
                    self.fb.ins().store(MemFlags::new(), zero, dst, 0);
                }
            }
            Drop { slot } => {
                let p = self.addr(*slot);
                self.call("mn_coll_drop", &[(p, types::I64)], None)?;
            }
            StrLen { dst, view } => {
                let v = self.bits(*view);
                let n = self.checked("mn_coll_str_len", &[(v, types::I64)])?;
                self.scalar_to(*dst, n);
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
            FieldGet { dst, base, path } => self.field(*dst, *base, path)?,
            // ---- PLAN-1170 (T-04): the container arms, ported from the
            // collections lane's `collections_lower::Lower::instruction_inner`
            // (same `mn_coll_*` helpers, same 16-byte cells).
            FieldMove {
                dst,
                root: base,
                path,
            } => self.field(*dst, *base, path)?,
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
                let elem_ty = match &self.m.types[ty as usize] { MirType::List(l) => l.elem, MirType::Array(a) => a.elem, _ => return Err(MnError::Unsupported("list", "expected list/array".into())) };
                let l = ace_av_core::mir::ListTypeRef { elem: elem_ty };
                if false {
                    return Err(unsupported("field", "LIST_FIELD_GET over a non-list slot"));
                };
                self.field_typed(*dst, self.scratch, l.elem, path)?;
            }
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
                // PLAN-1362: named functions used as values become
                // zero-capture closure bodies with an empty environment ABI.
                // A direct call (including a recursive self-call) therefore
                // needs the same leading environment argument as an indirect
                // call. Materialize one empty environment for this call and
                // release our reference as soon as the call returns; the
                // callee's prologue/epilogue pin keeps it alive through the
                // body. Capturing closure bodies are refused at admission
                // above and are never given this synthesized environment.
                let import = &self.m.imports[*i as usize];
                let empty_env = match &import.env {
                    None => false,
                    Some(env) if env.is_empty() => true,
                    Some(_) => {
                        return Err(unsupported(
                            "call",
                            "a closure body is invoked through its closure value, never directly",
                        ))
                    }
                };
                let mut owned_empty_env = None;
                if empty_env {
                    let unit_name = import
                        .symbol
                        .strip_prefix("fn:")
                        .ok_or_else(|| unsupported("import", "closure body import must be fn:"))?
                        .to_string();
                    let sig = self
                        .m
                        .sig_of(import.sig)
                        .cloned()
                        .ok_or_else(|| unsupported("fn-sig", "missing import signature"))?;
                    let sid = crate::closures_layout::sig_id(&sig, &self.descriptors);
                    let oid = crate::closures_layout::owner_id(self.m, &unit_name);
                    let import_ref = self.import_refs[*i as usize];
                    let env_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let prep_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                        StackSlotKind::ExplicitSlot,
                        8,
                        3,
                    ));
                    let env_ptr = self.fb.ins().stack_addr(types::I64, env_slot, 0);
                    let prep_ptr = self.fb.ins().stack_addr(types::I64, prep_slot, 0);
                    // The stack cell is an owning destination, not a MIR
                    // frame slot: initialize it to EMPTY before commit so
                    // `commit` cannot release stale stack bytes as a handle.
                    let zero_cell = self.i64(0);
                    self.fb
                        .ins()
                        .store(MemFlags::new(), zero_cell, env_ptr, 0);
                    let code = self.fb.ins().func_addr(types::I64, import_ref);
                    let zero = self.i64(0);
                    let sid_v = self.i64(sid as i64);
                    let oid_v = self.i64(oid as i64);
                    let status = self
                        .call(
                            "mn_coll_env_prepare",
                            &[
                                (prep_ptr, types::I64),
                                (zero, types::I64),
                                (code, types::I64),
                                (sid_v, types::I64),
                                (oid_v, types::I64),
                            ],
                            Some(types::I32),
                        )?
                        .unwrap();
                    let okay = self
                        .fb
                        .ins()
                        .icmp_imm(IntCC::SignedGreaterThanOrEqual, status, 0);
                    self.guard(okay, status);
                    let prep = self
                        .fb
                        .ins()
                        .load(types::I64, MemFlags::new(), prep_ptr, 0);
                    let live = self.fb.ins().icmp_imm(IntCC::NotEqual, prep, 0);
                    let invalid = self.i32(-23);
                    self.guard(live, invalid);
                    self.checked(
                        "mn_coll_env_commit",
                        &[(env_ptr, types::I64), (prep, types::I64)],
                    )?;
                    let env_bits = self
                        .fb
                        .ins()
                        .load(types::I64, MemFlags::new(), env_ptr, 0);
                    pointers.insert(0, env_bits);
                    owned_empty_env = Some(env_ptr);
                }
                self.fb.ins().call(self.import_refs[*i as usize], &pointers);
                if let Some(env_ptr) = owned_empty_env {
                    self.call("mn_coll_drop", &[(env_ptr, types::I64)], None)?;
                }
            }
            // ---- the PLAN-924 closure trio --------------------------------
            CreateClosure {
                dst,
                callee,
                captures,
            } => {
                let CalleeRef::Import(ii) = callee else {
                    return Err(unsupported(
                        "callee",
                        "closure units create through imported bodies",
                    ));
                };
                let import = &self.m.imports[*ii as usize];
                let unit_name = import
                    .symbol
                    .strip_prefix("fn:")
                    .ok_or_else(|| unsupported("import", "closure body import must be fn:"))?;
                let sig = self
                    .m
                    .sig_of(import.sig)
                    .cloned()
                    .ok_or_else(|| unsupported("fn-sig", "missing import signature"))?;
                let callee_ref = self.import_refs[*ii as usize];
                // The machine code pointer binds into THIS linked image via
                // relocation; persisted artifacts keep only the symbol.
                let code = self.fb.ins().func_addr(types::I64, callee_ref);
                let sid = crate::closures_layout::sig_id(&sig, &self.descriptors);
                let oid = crate::closures_layout::owner_id(self.m, unit_name);
                let len = self.i64(captures.len() as i64);
                let sid_v = self.i64(sid as i64);
                let oid_v = self.i64(oid as i64);
                // The prepare status carries the named error (an injected
                // S9 hit traps 25, a real budget refusal 22); the staging
                // pointer comes back through the out slot.
                let prep_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let prep_ptr = self.fb.ins().stack_addr(types::I64, prep_slot, 0);
                let status = self
                    .call(
                        "mn_coll_env_prepare",
                        &[
                            (prep_ptr, types::I64),
                            (len, types::I64),
                            (code, types::I64),
                            (sid_v, types::I64),
                            (oid_v, types::I64),
                        ],
                        Some(types::I32),
                    )?
                    .unwrap();
                let okay = self
                    .fb
                    .ins()
                    .icmp_imm(IntCC::SignedGreaterThanOrEqual, status, 0);
                self.guard(okay, status);
                let prep = self.fb.ins().load(types::I64, MemFlags::new(), prep_ptr, 0);
                let live = self.fb.ins().icmp_imm(IntCC::NotEqual, prep, 0);
                let invalid = self.i32(-23);
                self.guard(live, invalid);
                for (index, capture) in captures.iter().enumerate() {
                    let idx = self.i64(index as i64);
                    let src = self.addr(capture.src);
                    let name: &'static str = match capture.kind {
                        CaptureKind::Move => "mn_coll_env_stage_move",
                        CaptureKind::Clone => "mn_coll_env_stage_clone",
                        other => {
                            return Err(unsupported(
                                "capture",
                                format!("{other:?} captures are outside the native closure domain"),
                            ))
                        }
                    };
                    let result = self
                        .call(
                            name,
                            &[(prep, types::I64), (idx, types::I64), (src, types::I64)],
                            Some(types::I32),
                        )?
                        .unwrap();
                    let okay = self
                        .fb
                        .ins()
                        .icmp_imm(IntCC::SignedGreaterThanOrEqual, result, 0);
                    self.discard_guard(okay, result, prep);
                }
                let dstp = self.addr(*dst);
                self.checked(
                    "mn_coll_env_commit",
                    &[(dstp, types::I64), (prep, types::I64)],
                )?;
                // The staged retains made the env a co-owner; killing each
                // move source NOW leaves the env the sole owner (Copy
                // captures have no destructor right — their sources stay).
                for capture in captures.iter().filter(|c| c.kind == CaptureKind::Move) {
                    let src = self.addr(capture.src);
                    self.call("mn_coll_drop", &[(src, types::I64)], None)?;
                }
            }
            CallClosure { dst, closure, args } => {
                let ty = self.m.funcs[0].slots[*closure as usize].ty;
                let sig = match self.m.types.get(ty as usize) {
                    Some(MirType::Closure(s)) => s.clone(),
                    other => {
                        return Err(unsupported(
                            "closure-type",
                            format!("CALL_CLOSURE over a non-closure slot {other:?}"),
                        ))
                    }
                };
                let sid = crate::closures_layout::sig_id(&sig, &self.descriptors);
                let bits = self.bits(*closure);
                let sid_v = self.i64(sid as i64);
                // Pre-dispatch admission: registry lookup + signature match
                // BEFORE the machine call; a refused target never dispatches.
                let target = self
                    .call(
                        "mn_coll_closure_target",
                        &[(bits, types::I64), (sid_v, types::I64)],
                        Some(types::I64),
                    )?
                    .unwrap();
                let okay = self.fb.ins().icmp_imm(IntCC::NotEqual, target, 0);
                let invalid = self.i32(-23);
                self.guard(okay, invalid);
                // The REAL indirect machine call: env handle first, then the
                // declared params, then the out cell.
                let mut pointers: Vec<Value> = vec![bits];
                pointers.extend(args.iter().map(|s| self.addr(*s)));
                pointers.push(self.addr(*dst));
                let indirect = signature_for(sig.params.len() + 1, self.call_conv);
                let indirect_sig = self.fb.import_signature(indirect);
                self.fb.ins().call_indirect(indirect_sig, target, &pointers);
            }
            EnvGet { dst, field } => {
                let env = self
                    .env_param
                    .ok_or_else(|| unsupported("env-get", "ENV_GET outside a closure body unit"))?;
                let f = self.i64(*field as i64);
                let dstp = self.addr(*dst);
                self.checked(
                    "mn_coll_env_get",
                    &[(dstp, types::I64), (env, types::I64), (f, types::I64)],
                )?;
            }
            // ---- PLAN-1170 (T-04): text/char, ported from the collections lane
            // PLAN-1170 (T-04): text scan `find` — the text cells lend
            // their borrowed (data, len) views through `mn_coll_str_view`
            // and the text runtime's own `ac_rt_str_find` answers the scalar
            // index (-1 miss; a status below -1 traps, carrying its code).
            StrFind {
                dst,
                text,
                pattern,
                start,
            } => {
                let (tp, tl) = self.text_view(*text)?;
                let (pp, pl) = self.text_view(*pattern)?;
                let at = self.scalar(*start);
                let found = self
                    .call(
                        "ac_rt_str_find",
                        &[
                            (tp, types::I64),
                            (tl, types::I32),
                            (pp, types::I64),
                            (pl, types::I32),
                            (at, types::I32),
                        ],
                        Some(types::I32),
                    )?
                    .unwrap();
                let okay = self
                    .fb
                    .ins()
                    .icmp_imm(IntCC::SignedGreaterThanOrEqual, found, -1);
                self.guard(okay, found);
                self.scalar_to(*dst, found);
            }
            // PLAN-1170 (T-04): text scan `trim` — the text runtime's
            // `ac_rt_trim_range` answers the kept byte count and the first
            // kept offset; a scalar destination reports the kept scalar
            // count, a text destination slices the kept range.
            StrTrim { dst, view } => {
                let (p, l) = self.text_view(*view)?;
                let first_slot = self.fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ));
                let first_ptr = self.fb.ins().stack_addr(types::I64, first_slot, 0);
                let kept = self
                    .call(
                        "ac_rt_trim_range",
                        &[(p, types::I64), (l, types::I32), (first_ptr, types::I64)],
                        Some(types::I32),
                    )?
                    .unwrap();
                let okay = self
                    .fb
                    .ins()
                    .icmp_imm(IntCC::SignedGreaterThanOrEqual, kept, 0);
                self.guard(okay, kept);
                let first_raw = self
                    .fb
                    .ins()
                    .load(types::I32, MemFlags::new(), first_ptr, 0);
                let dst_ty = self.m.funcs[0].slots[*dst as usize].ty;
                match &self.m.types[dst_ty as usize] {
                    MirType::I32 => {
                        let wide = self.fb.ins().uextend(types::I64, first_raw);
                        let start = self.fb.ins().iadd(p, wide);
                        let count = self
                            .call(
                                "ac_rt_text_scalars",
                                &[(start, types::I64), (kept, types::I32)],
                                Some(types::I32),
                            )?
                            .unwrap();
                        let okay =
                            self.fb
                                .ins()
                                .icmp_imm(IntCC::SignedGreaterThanOrEqual, count, 0);
                        self.guard(okay, count);
                        self.scalar_to(*dst, count);
                    }
                    MirType::Str | MirType::StrView => {
                        let v = self.bits(*view);
                        let end = self.fb.ins().iadd(first_raw, kept);
                        let d = self.addr(*dst);
                        self.checked(
                            "mn_coll_str_slice",
                            &[
                                (d, types::I64),
                                (v, types::I64),
                                (first_raw, types::I32),
                                (end, types::I32),
                            ],
                        )?;
                    }
                    _ => {
                        return Err(unsupported(
                            "text-trim",
                            "trim destination type is outside the native text helpers",
                        ))
                    }
                }
            }
            // PLAN-1170 (T-04): integer → owned text, ported from the
            // collections lane (`mn_coll_str_display` formats guest-side).
            TextDisplay { dst, src } => {
                let target = self.addr(*dst);
                let ty = self.m.funcs[0].slots[*src as usize].ty;
                let (word, signed) = match self.m.types[ty as usize] {
                    MirType::I8 | MirType::I32 => {
                        let value = self.scalar(*src);
                        (self.fb.ins().sextend(types::I64, value), true)
                    }
                    MirType::U8 | MirType::U32 => {
                        let value = self.scalar(*src);
                        (self.fb.ins().uextend(types::I64, value), false)
                    }
                    MirType::I64 => (self.bits(*src), true),
                    MirType::U64 => (self.bits(*src), false),
                    _ => {
                        return Err(unsupported(
                            "text-display",
                            "native text display requires an integer input",
                        ))
                    }
                };
                let signed = self.fb.ins().iconst(types::I32, i64::from(signed));
                self.checked(
                    "mn_coll_str_display",
                    &[
                        (target, types::I64),
                        (word, types::I64),
                        (signed, types::I32),
                    ],
                )?;
            }
            StrLenBytes { dst, view } => {
                let v = self.bits(*view);
                let n = self.checked("mn_coll_str_len_bytes", &[(v, types::I64)])?;
                self.scalar_to(*dst, n);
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
            StrFromChar { dst, ch } => {
                let d = self.addr(*dst);
                let c = self.scalar(*ch);
                self.checked("mn_coll_str_from_char", &[(d, types::I64), (c, types::I32)])?;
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
                    // PLAN-961: typed negation. PLAN-972 T-03: checked I64
                    // negation (MIN traps) and the float lanes share the
                    // collections emitter's encoding; narrower integer
                    // widths keep the named rejection.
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
            // PLAN-1163 (T-03): the ordinary-language console/1 print face
            // (the same runtime helpers the collections lane uses).
            HostCall { host, arg } => {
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
            Conv { dst, src } => {
                #[derive(Copy, Clone, PartialEq, Eq)]
                enum ConvNumTy {
                    I8,
                    U8,
                    I32,
                    U32,
                    I64,
                    U64,
                }
                let from = self.m.funcs[0].slots[*src as usize].ty;
                let to = self.m.funcs[0].slots[*dst as usize].ty;
                let float_ty = |t: &MirType| -> Option<Type> {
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
                        let e = self.fb.ins().iconst(types::I32, -30);
                        self.guard(good, e);
                        d
                    } else {
                        v
                    };
                    let w = self.float_word(r, fto);
                    self.word_to(*dst, w);
                    return Ok(());
                }
                let num = |t: &MirType| -> Result<ConvNumTy, MnError> {
                    Ok(match t {
                        MirType::I8 => ConvNumTy::I8,
                        MirType::U8 => ConvNumTy::U8,
                        MirType::I32 => ConvNumTy::I32,
                        MirType::U32 => ConvNumTy::U32,
                        MirType::I64 => ConvNumTy::I64,
                        MirType::U64 => ConvNumTy::U64,
                        other => {
                            return Err(unsupported(
                                "instruction",
                                format!("closures native Conv {other:?} is not supported"),
                            ))
                        }
                    })
                };
                match (
                    float_ty(&self.m.types[from as usize]),
                    float_ty(&self.m.types[to as usize]),
                ) {
                    (Some(_), Some(_)) => unreachable!("float↔float handled above"),
                    (Some(fty), None) => {
                        let ta = num(&self.m.types[to as usize])?;
                        let bits = self.bits(*src);
                        let fv = if fty == types::F32 {
                            let f32v = self.float_of(types::F32, bits);
                            self.fb.ins().fpromote(types::F64, f32v)
                        } else {
                            self.float_of(types::F64, bits)
                        };
                        let (lo, hi): (f64, f64) = match ta {
                            ConvNumTy::I8 => (i8::MIN as f64, 128.0),
                            ConvNumTy::U8 => (0.0, 256.0),
                            ConvNumTy::I32 => (-2147483648.0, 2147483648.0),
                            ConvNumTy::U32 => (0.0, 4294967296.0),
                            ConvNumTy::I64 => (-9223372036854775808.0, 9223372036854775808.0),
                            ConvNumTy::U64 => (0.0, 18446744073709551616.0),
                        };
                        let lo_c = self.fb.ins().f64const(lo);
                        let hi_c = self.fb.ins().f64const(hi);
                        let ok_lo = self.fb.ins().fcmp(FloatCC::GreaterThanOrEqual, fv, lo_c);
                        let ok_hi = self.fb.ins().fcmp(FloatCC::LessThan, fv, hi_c);
                        let good = self.fb.ins().band(ok_lo, ok_hi);
                        let e = self.fb.ins().iconst(types::I32, -30);
                        self.guard(good, e);
                        let iv = if matches!(ta, ConvNumTy::U8 | ConvNumTy::U32 | ConvNumTy::U64) {
                            self.fb.ins().fcvt_to_uint_sat(types::I64, fv)
                        } else {
                            self.fb.ins().fcvt_to_sint_sat(types::I64, fv)
                        };
                        if matches!(ta, ConvNumTy::I64 | ConvNumTy::U64) {
                            self.word_to(*dst, iv);
                        } else {
                            let n = self.fb.ins().ireduce(types::I32, iv);
                            self.scalar_to(*dst, n);
                        }
                        return Ok(());
                    }
                    (None, Some(fty)) => {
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
                            None => bits,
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
                let bits_of = |t: ConvNumTy| -> u32 {
                    match t {
                        ConvNumTy::I8 | ConvNumTy::U8 => 8,
                        ConvNumTy::I32 | ConvNumTy::U32 => 32,
                        ConvNumTy::I64 | ConvNumTy::U64 => 64,
                    }
                };
                let signed_from = matches!(fa, ConvNumTy::I8 | ConvNumTy::I32 | ConvNumTy::I64);
                let signed_to = matches!(ta, ConvNumTy::I8 | ConvNumTy::I32 | ConvNumTy::I64);
                let wide = types::I128;
                let v = self.bits(*src);
                let v = if bits_of(fa) <= 32 {
                    let narrow = if bits_of(fa) == 8 { types::I8 } else { types::I32 };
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
                    let v64 = self.fb.ins().ireduce(types::I64, v);
                    let (lo, hi): (i64, i64) = match ta {
                        ConvNumTy::I8 => (i8::MIN as i64, i8::MAX as i64),
                        ConvNumTy::U8 => (0, u8::MAX as i64),
                        ConvNumTy::I32 => (i32::MIN as i64, i32::MAX as i64),
                        ConvNumTy::U32 => (0, u32::MAX as i64),
                        ConvNumTy::I64 => (i64::MIN, i64::MAX),
                        ConvNumTy::U64 => (0, -1),
                    };
                    let (low, high) = if signed_to {
                        (
                            self.fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, v64, lo),
                            self.fb.ins().icmp_imm(IntCC::SignedLessThanOrEqual, v64, hi),
                        )
                    } else {
                        (
                            self.fb.ins().icmp_imm(IntCC::UnsignedGreaterThanOrEqual, v64, lo),
                            self.fb.ins().icmp_imm(IntCC::UnsignedLessThanOrEqual, v64, hi),
                        )
                    };
                    let good = self.fb.ins().band(low, high);
                    let e = self.fb.ins().iconst(types::I32, -30);
                    self.guard(good, e);
                }
                let target_ty = if ta == ConvNumTy::I64 || ta == ConvNumTy::U64 {
                    types::I64
                } else if ta == ConvNumTy::I32 || ta == ConvNumTy::U32 {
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
            }
            // PLAN-1147 T-02b (ruling 6a): the checked platform call of the
            // explicitly authorized package route — the same resolver and
            // shim symbol the collections lane uses, so one call convention
            // serves every lane. Admission already rejected an ungranted or
            // unknown import before this point.
            PlatformCall { dst, host, args } if self.platform => {
                use ace_av_core::mir::MirType;
                let spec = crate::collections_lower::scalar_platform_import_with_net(
                    self.m,
                    *host,
                    args.len(),
                    true,
                )?;
                let mut cargs: Vec<(Value, Type)> = Vec::with_capacity(args.len());
                for (arg, param) in args.iter().zip(spec.params.iter()) {
                    match param {
                        MirType::Str | MirType::StrView => {
                            let bits = self.bits(*arg);
                            let ptr = self
                                .call("mn_coll_str_data", &[(bits, types::I64)], Some(types::I64))?
                                .expect("text pointer carrier");
                            let len = self.checked("mn_coll_str_len_bytes", &[(bits, types::I64)])?;
                            cargs.push((ptr, types::I64));
                            cargs.push((len, types::I32));
                        }
                        _ => cargs.push((self.scalar(*arg), types::I32)),
                    }
                }
                let name = crate::platform_io::shim_symbol_for(spec.kind);
                let status = self
                    .call(name, &cargs, Some(types::I32))?
                    .expect("platform status carrier");
                self.scalar_to(*dst, status);
            }
            _ => {
                return Err(unsupported(
                    "instruction",
                    format!("unhandled admitted instruction {instruction:?}"),
                ))
            }
        }
        Ok(())
    }
    fn field(&mut self, dst: u32, base: u32, path: &[u16]) -> Result<(), MnError> {
        let ty = self.m.funcs[0].slots[base as usize].ty;
        self.field_typed(dst, base, ty, path)
    }
    /// `ty` is the base cell's type: a peeked List element reads through the
    /// scratch cell, whose slot type is not the element's.
    fn field_typed(
        &mut self,
        dst: u32,
        base: u32,
        mut ty: TypeIdx,
        path: &[u16],
    ) -> Result<(), MnError> {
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
    /// The borrowed `(data pointer, byte length)` view of a text cell
    /// (`mn_coll_str_view`: nothing allocated or retained; the node stays
    /// with its owner).
    fn text_view(&mut self, slot: u32) -> Result<(Value, Value), MnError> {
        let out =
            self.fb
                .create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 3));
        let out = self.fb.ins().stack_addr(types::I64, out, 0);
        let bits = self.bits(slot);
        self.checked("mn_coll_str_view", &[(bits, types::I64), (out, types::I64)])?;
        let data = self.fb.ins().load(types::I64, MemFlags::new(), out, 0);
        let raw = self.fb.ins().load(types::I64, MemFlags::new(), out, 8);
        let len = self.fb.ins().ireduce(types::I32, raw);
        Ok((data, len))
    }
    fn binary(&mut self, op: BinOp, dst: u32, lhs: u32, rhs: u32) -> Result<(), MnError> {
        if let BinOp::Num { op, ty } = op {
            return self.binary_num(op, ty, dst, lhs, rhs);
        }
        // PLAN-1069: the i32 lane is emitted by the family-shared
        // `lower_arith` owner (byte-identical emission).
        let a = self.scalar(lhs);
        let b = self.scalar(rhs);
        let value = crate::lower_arith::emit_i32_binary(&mut self.fb, self.trap, op, a, b)
            .unwrap_or_else(|| unreachable!("non-i32 binary op reached the closures emitter"));
        self.scalar_to(dst, value);
        Ok(())
    }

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
                let narrow = if matches!(ty, I8 | U8) {
                    types::I8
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
            And | Or | Xor => match op {
                And => self.fb.ins().band(a, b),
                Or => self.fb.ins().bor(a, b),
                _ => self.fb.ins().bxor(a, b),
            },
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
