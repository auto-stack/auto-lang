//! Canonical, span-free semantic rendering of a MIR unit — the content
//! axis of A09' keys (contract-decision §9.2). Type indices and const
//! indices are resolved to SHAPES and VALUES so per-unit table remapping
//! (798 `split_units`) does not change the fingerprint; spans/snapshot
//! never enter. `fn:<name>` imports carry the callee's structural
//! signature, so a callee signature change flows into every caller's
//! fingerprint (callee-sig invalidation), while a body-only edit does not.

use crate::MnError;
use ace_av_core::contract::fnv1a64;
use ace_av_core::mir::*;

pub(crate) fn shape(m: &MirModule, idx: TypeIdx) -> String {
    match m.types.get(idx as usize) {
        Some(MirType::I32) => "i32".into(),
        // PLAN-961 numeric surface names (distinct cache keys per width).
        Some(MirType::I8) => "i8".into(),
        Some(MirType::U8) => "u8".into(),
        Some(MirType::U32) => "u32".into(),
        Some(MirType::Bool) => "bool".into(),
        // PLAN-870 (freeze §6): the data/owned shapes render DISTINCT,
        // nominal labels — the old defensive "fn"/"avdata" labels collided
        // (a Record slot and an Fn param hashed identically), which would
        // have made unit cache keys unsound for owned units.
        Some(MirType::Char) => "char".into(),
        Some(MirType::Str) => "str".into(),
        Some(MirType::StrView) => "strview".into(),
        Some(MirType::Fn(_)) => "fn".into(),
        Some(MirType::MutRef) => "mutref".into(),
        // PLAN-891: the wide scalars render DISTINCT logical labels (the
        // old defensive "unsupported" collided across kinds — an i64 and an
        // f64 slot of one unit hashed identically). The typed ABI keeps
        // logical types distinct even where carriers coincide.
        Some(MirType::I64) => "i64".into(),
        Some(MirType::U64) => "u64".into(),
        Some(MirType::F32) => "f32".into(),
        Some(MirType::F64) => "f64".into(),
        Some(MirType::Record(r)) => record_shape(m, r),
        Some(MirType::RecordView(r)) => format!("view:{}", record_shape(m, r)),
        // PLAN-964: Nil is a zero-width null-value type; Object renders
        // as a distinct nominal label (opaque shared-cell reference).
        Some(MirType::Nil) => "nil".into(),
        // PLAN-1355: the array's length is part of its cache identity —
        // never the defensive "unsupported" label (it would collide with
        // every other container and with arrays of other lengths).
        Some(MirType::Array(a)) => format!("array:{}:{}", a.len, shape(m, a.elem)),
        Some(MirType::Object { .. }) => "object".into(),
        Some(MirType::ExternHandle(eh)) => {
            format!("extern_handle:{}:{}", eh.owner_module, eh.name)
        }
        Some(
            MirType::List(_)
            | MirType::Variant(_)
            | MirType::Place(_)
            | MirType::Closure(_)
            | MirType::Dyn
            // PLAN-862's entry-unit Unit type: outside mn's three admitted
            // profiles; a defensive distinct label keeps the render total.
            | MirType::Unit,
        ) => "unsupported".into(),
        None => "missing".into(),
    }
}

/// Nominal record shape: identity is (owner, name, ordered field shapes)
/// — same-width different-name records never render alike (Design44).
fn record_shape(m: &MirModule, r: &RecordTypeRef) -> String {
    let fields = r
        .fields
        .iter()
        .map(|f| format!("{}:{}", f.name, shape(m, f.ty)))
        .collect::<Vec<_>>()
        .join(",");
    format!("rec({}|{}:{})", r.owner_module, r.name, fields)
}

/// Resolved signature shape text (pub(crate) for the typed import-closure
/// check: cross-unit comparisons must compare SHAPES, never per-table
/// type indices).
pub fn sig_shape(m: &MirModule, idx: TypeIdx) -> String {
    match m.sig_of(idx) {
        Some(s) => format!(
            "({})->{}",
            s.params
                .iter()
                .map(|p| shape(m, *p))
                .collect::<Vec<_>>()
                .join(","),
            shape(m, s.result)
        ),
        None => shape(m, idx).to_string(),
    }
}

fn const_value(m: &MirModule, idx: u32) -> String {
    match m.consts.get(idx as usize) {
        Some(c) => const_repr(c),
        None => "MISSING".to_string(),
    }
}

fn const_repr(c: &MirConst) -> String {
    match c {
        MirConst::I32(v) => format!("i32:{v}"),
        MirConst::Bool(b) => format!("bool:{}", if *b { 1 } else { 0 }),
        // PLAN-870 (freeze §6): Char/Str consts render by VALUE — the old
        // discriminant label made every string literal hash identically.
        MirConst::Char(ch) => format!("char:{}", *ch as u32),
        MirConst::Str(bytes) => format!("str:{}:{:016x}", bytes.len(), fnv1a64(bytes)),
        // PLAN-891: wide constants render by EXACT bit pattern — signed
        // zeros, sNaN payloads and equal-low-32-bit values never collide.
        // (The legacy emission surface still rejects wide constants before
        // fingerprinting; these arms are the typed data face.)
        MirConst::I64(v) => format!("i64:{v}"),
        // PLAN-961: narrow consts render by exact value.
        MirConst::I8(v) => format!("i8:{v}"),
        MirConst::U8(v) => format!("u8:{v}"),
        MirConst::U32(v) => format!("u32:{v}"),
        MirConst::U64(v) => format!("u64:{v}"),
        MirConst::F32Bits(b) => format!("f32:{b:08x}"),
        MirConst::F64Bits(b) => format!("f64:{b:016x}"),
        // PLAN-964: nil renders by name (zero-width null value).
        MirConst::Nil => "nil".to_string(),
    }
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n")
}

/// Canonical text rendering of one unit (single function).
pub fn render_unit(unit: &MirModule) -> Result<String, MnError> {
    if unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE {
        return render_collections(unit);
    }
    if unit.is_host_console_profile() || !unit.host_imports.is_empty() {
        return Err(MnError::Unsupported(
            "host-console",
            "console declarations are outside the native fingerprint contract".into(),
        ));
    }

    if !unit.is_unit || unit.funcs.len() != 1 {
        return Err(MnError::Unsupported(
            "unit-shape",
            "fingerprint input must be a single-function unit".to_string(),
        ));
    }
    let f = &unit.funcs[0];
    let mut caps = unit.capabilities.clone();
    caps.sort();
    let mut s = String::new();
    s.push_str(&format!(
        "mir-schema {}\nprofile {}\nowner {}|{}\nunit {}\ncaps {}\n",
        escape(&unit.owner.schema),
        escape(&unit.profile),
        escape(&unit.owner.schema),
        escape(&unit.owner.module),
        escape(&f.name),
        caps.join(",")
    ));
    s.push_str(&format!("sig {}\n", sig_shape(unit, f.sig)));
    s.push_str(&format!(
        "slots {}\n",
        f.slots
            .iter()
            .map(|sl| format!("{}:{}", kind_tag(sl.kind), shape(unit, sl.ty)))
            .collect::<Vec<_>>()
            .join(",")
    ));
    s.push_str(&format!(
        "imports {}\n",
        unit.imports
            .iter()
            .map(|i| format!("{}|{}", escape(&i.symbol), sig_shape(unit, i.sig)))
            .collect::<Vec<_>>()
            .join(",")
    ));
    s.push_str(&format!(
        "consts {}\n",
        unit.consts
            .iter()
            .map(const_repr)
            .collect::<Vec<_>>()
            .join(",")
    ));
    for (bi, b) in f.blocks.iter().enumerate() {
        s.push_str(&format!("block {bi}\n"));
        for i in &b.instrs {
            s.push_str(&render_instr(unit, i)?);
            s.push('\n');
        }
        s.push_str(&render_term(&b.term)?);
        s.push('\n');
    }
    Ok(s)
}

fn kind_tag(k: SlotKind) -> &'static str {
    match k {
        SlotKind::Param => "p",
        SlotKind::Local => "l",
        SlotKind::Temp => "t",
    }
}

fn render_instr(m: &MirModule, i: &MirInstr) -> Result<String, MnError> {
    Ok(match i {
        MirInstr::ForeignCall {
            declaration,
            dst,
            args,
            callbacks,
        } => format!(
            "foreign {} {} {:?} {:?}",
            declaration.digest(),
            dst,
            args,
            callbacks
        ),
        MirInstr::Const { dst, value } => format!("const {} = {}", dst, const_value(m, *value)),
        MirInstr::Copy { dst, src } => format!("copy {} <- {}", dst, src),
        // PLAN-961: conversions render by slot types (cache-key complete).
        MirInstr::Conv { dst, src } => format!(
            "conv {} <- {} as {}",
            dst,
            src,
            shape(
                m,
                m.funcs
                    .iter()
                    .find_map(|f| f.slots.get(*src as usize).map(|s| s.ty))
                    .unwrap_or(0)
            )
        ),
        MirInstr::GlobalGet { dst, global } => format!("global_get {} <- g{}", dst, global),
        MirInstr::GlobalTake { dst, global } => format!("global_take {} <- g{}", dst, global),
        MirInstr::GlobalSet { dst, global, src } => {
            format!("global_set g{} <- {} ; {} = 0", global, src, dst)
        }
        MirInstr::Bin { op, dst, lhs, rhs } => format!("bin {:?} {} {} {}", op, dst, lhs, rhs),
        MirInstr::Un { op, dst, operand } => format!("un {:?} {} {}", op, dst, operand),
        MirInstr::Call { callee, dst, args } => match callee {
            CalleeRef::Func(_) => {
                return Err(MnError::Unsupported(
                    "unit-callee",
                    "a unit must address callees through imports".to_string(),
                ))
            }
            CalleeRef::Import(ii) => {
                let Some(imp) = m.imports.get(*ii as usize) else {
                    return Err(MnError::Unsupported(
                        "import-ref",
                        format!("call references out-of-range import {ii}"),
                    ));
                };
                format!(
                    "call {} {} ({})",
                    escape(&imp.symbol),
                    dst,
                    args.iter()
                        .map(|a| a.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
        },
        // PLAN-968: scheduler ops never reach an admitted native module
        // (the lowering rejects them by name); a stable tag keeps the
        // renderer total.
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
        | MirInstr::SchedDetach { .. } => "sched-op".to_string(),
        MirInstr::HostCall { host, arg } => {
            let h = m
                .host_imports
                .get(*host as usize)
                .map(|hi| format!("{}:{}", escape(&hi.category), escape(&hi.symbol)))
                .unwrap_or_else(|| format!("host#{host}"));
            format!("host_call {} {}", h, arg)
        }
        MirInstr::HttpCall { dst, host, args } => {
            let h = m
                .host_imports
                .get(*host as usize)
                .map(|hi| format!("{}:{}", hi.category, escape(&hi.symbol)))
                .unwrap_or_else(|| "http:?".to_string());
            format!("http_call {} {} {:?}", dst, h, args)
        }
        MirInstr::PlatformCall { dst, host, args } => {
            let h = m
                .host_imports
                .get(*host as usize)
                .map(|hi| {
                    format!(
                        "{}:{}:{}",
                        escape(&hi.category),
                        escape(&hi.symbol),
                        escape(&hi.capability)
                    )
                })
                .unwrap_or_else(|| format!("host#{host}"));
            format!(
                "platform_call {} <- {} ({})",
                dst,
                h,
                args.iter()
                    .map(|a| a.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
        MirInstr::Trace { event } => format!("trace {event:?}"),
        // PLAN-820 shared-core widening: the data-profile instructions are
        // outside mn's frozen instruction surface — a fingerprint render
        // (pure formatting) must not panic on them.
        MirInstr::FieldGet { dst, base, path } => {
            format!("fieldget {dst} {base} {:?}", path)
        }
        MirInstr::FieldSet { root, path, value } => {
            format!("fieldset {root} {:?} {value}", path)
        }
        MirInstr::Aggregate {
            dst,
            record_ty,
            operands,
        } => {
            format!("aggregate {dst} {record_ty} {:?}", operands)
        }
        // PLAN-821 shared-core widening: the owned-profile instructions
        // render (pure formatting — a fingerprint must not panic on
        // them); the lower surface rejects them below.
        MirInstr::Clone { dst, src } => format!("clone {dst} {src}"),
        MirInstr::Move { dst, src } => format!("move {dst} {src}"),
        MirInstr::View { dst, src } => format!("view {dst} {src}"),
        MirInstr::MutRef { dst, src } => format!("mutref {dst} {src}"),
        MirInstr::BorrowEnd { token } => format!("borrowend {token}"),
        MirInstr::Drop { slot } => format!("drop {slot}"),
        MirInstr::StrLen { dst, view } => format!("strlen {dst} {view}"),
        MirInstr::StrLenBytes { dst, view } => format!("strlenbytes {dst} {view}"),
        MirInstr::StrCharAt { dst, view, index } => {
            format!("strcharat {dst} {view} {index}")
        }
        MirInstr::StrSlice {
            dst,
            view,
            start,
            end,
        } => format!("strslice {dst} {view} {start} {end}"),
        MirInstr::StrConcat { dst, lhs, rhs } => format!("strconcat {dst} {lhs} {rhs}"),
        MirInstr::StrToOwned { dst, view } => format!("toowned {dst} {view}"),
        MirInstr::StrFromChar { dst, ch } => format!("fromchar {dst} {ch}"),
        MirInstr::StrCmp { eq, dst, lhs, rhs } => format!("strcmp {eq} {dst} {lhs} {rhs}"),
        MirInstr::StrFind {
            dst,
            text,
            pattern,
            start,
        } => {
            format!("strfind {dst} {text} {pattern} {start}")
        }
        MirInstr::StrTrim { dst, view } => format!("strtrim {dst} {view}"),
        MirInstr::StrUpper { dst, view } => format!("strupper {dst} {view}"),
        MirInstr::StrLower { dst, view } => format!("strlower {dst} {view}"),
        MirInstr::CharToCodepoint { dst, ch } => format!("char2cp {dst} {ch}"),
        MirInstr::CharFromCodepoint { dst, code } => format!("cp2char {dst} {code}"),
        // PLAN-821 R2-F08' widening: the write-back extraction renders;
        // the lower surface rejects it below.
        MirInstr::FieldMove { dst, root, path } => {
            format!("fieldmove {dst} {root} {:?}", path)
        }
        // PLAN-822 shared-core widening: the collections-profile
        // instructions render (pure formatting — a fingerprint must not
        // panic on them); the lower surface rejects them.
        MirInstr::ArrayNew {
            dst,
            array_ty,
            elems,
        } => {
            let es = elems
                .iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join(",");
            format!("arraynew {dst} t{array_ty} [{es}]")
        }
        MirInstr::ListNew { dst, list_ty, cap } => {
            format!("listnew {dst} t{list_ty} c{cap}")
        }
        MirInstr::ListLen { dst, src } => format!("listlen {dst} {src}"),
        MirInstr::ListCap { dst, src } => format!("listcap {dst} {src}"),
        MirInstr::ListGet { dst, base, index } => {
            format!("listget {dst} {base} {index}")
        }
        MirInstr::ListPush { root, value } => format!("listpush {root} {value}"),
        MirInstr::ListInsert { root, index, value } => {
            format!("listinsert {root} {index} {value}")
        }
        MirInstr::ListSet { root, index, value } => {
            format!("listset {root} {index} {value}")
        }
        MirInstr::ListRemove { dst, root, index } => {
            format!("listremove {dst} {root} {index}")
        }
        MirInstr::ListFieldGet {
            dst,
            base,
            index,
            path,
        } => format!("listfieldget {dst} {base} {index} {:?}", path),
        MirInstr::ListFieldView {
            dst,
            base,
            index,
            path,
        } => format!("listfieldview {dst} {base} {index} {:?}", path),
        MirInstr::ListFieldSet {
            root,
            index,
            path,
            value,
        } => format!("listfieldset {root} {index} {:?} {value}", path),
        MirInstr::VariantPack {
            dst,
            variant_ty,
            disc,
            payload,
        } => format!(
            "variantpack {dst} t{variant_ty} d{disc} p{}",
            payload.map(|p| p.to_string()).unwrap_or_else(|| "-".into())
        ),
        MirInstr::VariantDisc { dst, src } => format!("variantdisc {dst} {src}"),
        MirInstr::VariantGuard { dst, src, disc } => {
            format!("variantguard {dst} {src} d{disc}")
        }
        MirInstr::VariantProject { dst, root, disc } => {
            format!("variantproject {dst} {root} d{disc}")
        }
        MirInstr::VariantSwitch {
            root,
            disc,
            payload,
        } => format!(
            "variantswitch {root} d{disc} p{}",
            payload.map(|p| p.to_string()).unwrap_or_else(|| "-".into())
        ),
        MirInstr::ListPlace { dst, base, index } => {
            format!("listplace {dst} {base} {index}")
        }
        MirInstr::PlaceGet { dst, src } => format!("placeget {dst} {src}"),
        MirInstr::PlaceSet { place, value } => format!("placeset {place} {value}"),
        // PLAN-1309 extends the PLAN-972 capture-free surface with
        // capturing bodies. Include each environment field in cache identity.
        MirInstr::CreateClosure {
            dst,
            callee,
            captures,
        } => format!("createclosure {dst} {callee:?} c{captures:?}"),
        MirInstr::CallClosure { dst, closure, args } => {
            format!("callclosure {dst} {closure} a{args:?}")
        }
        MirInstr::EnvGet { dst, field } => format!("envget {dst} f{field}"),
        // PLAN-824 shared-core widening: the dynamic-profile instructions
        // render (pure formatting — a fingerprint must not panic on
        // them); the lower surface rejects them below.
        MirInstr::DynPack { dst, src } => format!("dynpack {dst} {src}"),
        MirInstr::DynIs { dst, src, ty } => format!("dynis {dst} {src} t{ty}"),
        MirInstr::DynTake { dst, src, ty } => format!("dyntake {dst} {src} t{ty}"),
        // PLAN-964 object/display surface: pure formatting — a fingerprint
        // must not panic on the widened instruction set; the lower surface
        // rejects the object instructions below.
        MirInstr::ObjectNew { dst, keys, vals } => {
            format!("object-new {dst} {keys:?} {vals:?}")
        }
        MirInstr::ObjectGet {
            dst,
            obj,
            key,
            elem,
        } => format!("object-get {dst} {obj} {key} t{elem}"),
        MirInstr::ObjectSet { obj, key, value } => {
            format!("object-set {obj} {key} {value}")
        }
        MirInstr::TextDisplay { dst, src } => format!("text-display {dst} {src}"),
    })
}

fn render_term(t: &Terminator) -> Result<String, MnError> {
    Ok(match t {
        Terminator::Jump { target } => format!("jump {target}"),
        Terminator::Branch { cond, then, else_ } => format!("branch {cond} {then} {else_}"),
        Terminator::Return { value } => format!("return {value}"),
        Terminator::LangFail { message, .. } => format!("lang-fail {message}"),
        Terminator::Raise {
            message,
            target,
            destination,
            source: (start, end),
        } => format!("raise {message} {target} {destination} {start} {end}"),
        Terminator::Invoke {
            normal,
            unwind,
            message,
        } => format!("invoke {normal} {unwind} {message}"),
    })
}

/// FNV-1a64 over the canonical rendering (change detector, 783/798 key
/// primitive; the object's own content binds separately via blake3).
pub fn unit_fingerprint(unit: &MirModule) -> Result<String, MnError> {
    if unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE {
        return Ok(blake3::hash(render_unit(unit)?.as_bytes())
            .to_hex()
            .to_string());
    }
    Ok(format!("{:016x}", fnv1a64(render_unit(unit)?.as_bytes())))
}

fn render_collections(m: &MirModule) -> Result<String, MnError> {
    let descriptors = crate::collections_lower::admit_layouts(m)?;
    render_collection_parts(m, &descriptors)
}
pub(crate) fn checked_collection_fp(
    checked: &crate::collections_lower::CheckedCollectionUnit,
) -> Result<String, MnError> {
    Ok(
        blake3::hash(render_collection_parts(checked.module(), checked.layouts())?.as_bytes())
            .to_hex()
            .to_string(),
    )
}
fn render_collection_parts(
    m: &MirModule,
    descriptors: &[crate::collections_layout::Descriptor],
) -> Result<String, MnError> {
    let shape = |ty: TypeIdx| {
        format!(
            "{}:{}",
            blake3::Hash::from(descriptors[ty as usize].fingerprint),
            descriptors[ty as usize].borrowed as u8
        )
    };
    let constant = |idx: u32| match &m.consts[idx as usize] {
        MirConst::Str(bytes) => format!("utf8:{}:{}", bytes.len(), blake3::hash(bytes)),
        other => const_repr(other),
    };
    let f = &m.funcs[0];
    let mut caps = m.capabilities.clone();
    caps.sort();
    let mut s = format!(
        "collections-mir-fp/1\nowner {:?}\nprofile {:?}\nunit {:?}\nsig {}\ncaps {:?}\n",
        (&m.owner.schema, &m.owner.module),
        m.profile,
        f.name,
        shape(f.sig),
        caps
    );
    for slot in &f.slots {
        s.push_str(&format!(
            "slot {} {}\n",
            kind_tag(slot.kind),
            shape(slot.ty)
        ));
    }
    let mut imports: Vec<_> = m
        .imports
        .iter()
        .map(|i| format!("{:?} {:?} {}", i.symbol, i.effect, shape(i.sig)))
        .collect();
    imports.sort();
    for import in imports {
        s.push_str(&format!("import {import}\n"));
    }
    for (bi, block) in f.blocks.iter().enumerate() {
        s.push_str(&format!("block {bi}\n"));
        for i in &block.instrs {
            let line = match i {
                MirInstr::Const { dst, value } => format!("const {dst} {}", constant(*value)),
                MirInstr::Aggregate {
                    dst,
                    record_ty,
                    operands,
                } => format!("aggregate {dst} {} {operands:?}", shape(*record_ty)),
                MirInstr::ListNew { dst, list_ty, cap } => {
                    format!("listnew {dst} {} {cap}", shape(*list_ty))
                }
                MirInstr::VariantPack {
                    dst,
                    variant_ty,
                    disc,
                    payload,
                } => format!(
                    "variantpack {dst} {} {disc} {payload:?}",
                    shape(*variant_ty)
                ),
                other => render_instr(m, other)?,
            };
            s.push_str(&line);
            s.push('\n');
        }
        s.push_str(&render_term(&block.term)?);
        s.push('\n');
    }
    Ok(s)
}
