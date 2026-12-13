//! PLAN-939 CA-D3: the SINGLE core authority for foreign RESOURCE
//! declarations — how a resource signature (plan §5.1 matrix) projects
//! onto the checked source type system, and the per-call ownership /
//! exclusivity facts the backends consume without re-deriving.
//!
//! Every reader of a resource declaration (cold/warm signature tables,
//! the type checker, the HIR adapter, the decl-env page and the verifier)
//! goes through [`source_sig`] / [`source_sig_readonly`]; no site keeps
//! its own lane→type table (the 938 `Bool→bool else i32` closure is the
//! scalar special case of this mapping).
//!
//! Frozen T-02 source mapping:
//! * `I32`/`Bool`             → `int`/`bool`;
//! * `ViewText`               → `str` view argument;
//! * `Rec{rec, role}`         → the nominal source record `rec` whose field
//!                               closure EXACTLY matches the declared one
//!                               (same names, same order, same kinds; same
//!                               shape under another name is rejected).
//!                               `Mut` AND `Out` require the `.mut` call-site
//!                               borrow (both write the caller's storage; the
//!                               bridge shadows and commits only on success —
//!                               Mut copies the old bytes in, Out starts from
//!                               a zeroed shadow the provider must not read);
//!                               `Const` takes the plain view argument;
//! * `Handle{..}`             → `int` (physical i64, bridge-checked);
//! * `Callback{..}`           → a NAMED top-level source function
//!                               `fn cb(ctx int, item int) int` referenced
//!                               by name in the callback lane position
//!                               (the thin trampoline: no first-class
//!                               closure value — the text-record domain has
//!                               none; the bridge emits a static
//!                               i64→i32→i64 adapter), the i32 ctx seed
//!                               travels as the next ordinary `int`.
//!
//! Results: pure/fallible value lanes reach the source as `int` (`Bool` as
//! `bool`); wide physical lanes are checked-converted by the bridge.

use crate::hir;
use crate::source::resolve::{
    ClosureFnType, ResolvedExternHandle, ResolvedRecord, ResolvedVariant, VT,
};
use ace_foreign_contract::manual::{SourceDecl, SourceResultKind};
use ace_foreign_contract::resource::{
    CFieldType, CStructDef, CallbackVal, FieldKind, ResKind, ResOut, ResourceForm, SliceElem,
    StructuredReturn, ViewRole,
};

/// Diagnostic code for resource-declaration/source mismatches.
pub const CODE_RECORD: &str = "source.foreign.record";
/// Diagnostic code for declarations requiring a collections profile (e.g. `List<u8>`).
pub const CODE_PROFILE_SUBSET: &str = "source.foreign.profile-subset";
/// Diagnostic code for an unsupported (non-matrix) resource shape.
pub const CODE_SHAPE: &str = "source.foreign.resource-shape";

/// The resource-aware source-visible signature of one foreign declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignSourceSig {
    pub params: Vec<VT>,
    /// Per-param: the argument must be an explicit `.mut` borrow
    /// (`Rec{role: Mut | Out}`). Scalar/view/handle/callback params are
    /// `false`.
    pub mut_params: Vec<bool>,
    /// PLAN-1307 (`FFI-2B`): per-param move-out flag for `TypedHandle { consume: true }`.
    pub consume_params: Vec<bool>,
    pub result: VT,
}

/// The one callback shape the source may hand to a foreign callback lane.
pub fn callback_type() -> ClosureFnType {
    ClosureFnType {
        params: vec![VT::I32, VT::I32],
        result: VT::I32,
    }
}

fn field_vt(kind: FieldKind) -> Option<VT> {
    match kind {
        FieldKind::I32 => Some(VT::I32),
        FieldKind::Bool => Some(VT::Bool),
        _ => None,
    }
}

/// Nominal record lookup with EXACT field-closure match (plan §5.1:
/// same layout under a different nominal name is a rejection; a
/// different field set under the same name is a rejection).
pub fn record_index(
    rec: &str,
    fields: &[(String, FieldKind)],
    records: &[ResolvedRecord],
) -> Result<usize, (&'static str, String)> {
    let Some(i) = records.iter().position(|r| r.name == rec) else {
        return Err((
            CODE_RECORD,
            format!("foreign record view `{rec}` names no source record type"),
        ));
    };
    let r = &records[i];
    if r.fields.len() != fields.len() {
        return Err((
            CODE_RECORD,
            format!(
                "foreign record view `{rec}` declares {} fields but the source record has {}",
                fields.len(),
                r.fields.len()
            ),
        ));
    }
    for (src, (name, kind)) in r.fields.iter().zip(fields) {
        let Some(want) = field_vt(*kind) else {
            return Err((
                CODE_SHAPE,
                format!(
                    "foreign record view `{rec}` field `{name}` kind {} is outside the checked source record domain",
                    kind.spell()
                ),
            ));
        };
        if src.name != *name || src.vt != want {
            return Err((
                CODE_RECORD,
                format!(
                    "foreign record view `{rec}` field closure differs from the source record (`{}`: {} vs declared `{name}`: {})",
                    src.name,
                    src.vt.as_str(),
                    want.as_str()
                ),
            ));
        }
    }
    Ok(i)
}

fn intern_vt_list(elem_vt: VT, lists: &mut Vec<VT>) -> VT {
    if let Some(i) = lists.iter().position(|t| *t == elem_vt) {
        VT::List(i)
    } else {
        lists.push(elem_vt);
        VT::List(lists.len() - 1)
    }
}

fn lookup_vt_list(elem_vt: VT, lists: &[VT], ctx: &str) -> Result<VT, (&'static str, String)> {
    lists
        .iter()
        .position(|t| *t == elem_vt)
        .map(VT::List)
        .ok_or_else(|| {
            (
                CODE_SHAPE,
                format!("foreign {ctx} lane has no interned list type"),
            )
        })
}

fn intern_u8_list(lists: &mut Vec<VT>) -> VT {
    intern_vt_list(VT::U8, lists)
}

fn lookup_u8_list(lists: &[VT]) -> Result<VT, (&'static str, String)> {
    lookup_vt_list(VT::U8, lists, "bytes list")
}

fn slice_elem_vt(
    elem: &SliceElem,
    records: &[ResolvedRecord],
    ro_lists: Option<&[VT]>,
) -> Result<VT, (&'static str, String)> {
    Ok(match elem {
        SliceElem::I8 => VT::I8,
        SliceElem::U8 => VT::U8,
        SliceElem::I16 => VT::I32,
        SliceElem::U16 => VT::U32,
        SliceElem::I32 => VT::I32,
        SliceElem::U32 => VT::U32,
        SliceElem::I64 => VT::I64,
        SliceElem::U64 => VT::U64,
        SliceElem::F32 => VT::F32,
        SliceElem::F64 => VT::F64,
        SliceElem::Bool => VT::Bool,
        SliceElem::Char => VT::Char,
        SliceElem::Rec(def) => VT::Rec(cstruct_record_index(def, records, ro_lists)?),
    })
}

fn cfield_matches_vt(
    ty: &CFieldType,
    vt: VT,
    records: &[ResolvedRecord],
    lists: Option<&[VT]>,
) -> Result<bool, (&'static str, String)> {
    Ok(match ty {
        CFieldType::I8 => vt == VT::I8,
        CFieldType::U8 => vt == VT::U8,
        CFieldType::I16 => vt == VT::I32,
        CFieldType::U16 => vt == VT::U32,
        CFieldType::I32 => vt == VT::I32,
        CFieldType::U32 => vt == VT::U32,
        CFieldType::I64 => vt == VT::I64,
        CFieldType::U64 => vt == VT::U64,
        CFieldType::F32 => vt == VT::F32,
        CFieldType::F64 => vt == VT::F64,
        CFieldType::Bool => vt == VT::Bool,
        CFieldType::Char => vt == VT::Char,
        CFieldType::RawPtr => vt == VT::U64,
        CFieldType::CStr => matches!(vt, VT::Str | VT::StrOwned),
        CFieldType::CEnum { unsigned, .. } => {
            if *unsigned {
                vt == VT::U32
            } else {
                vt == VT::I32
            }
        }
        CFieldType::Struct(sub) => {
            let sub_idx = cstruct_record_index(sub, records, lists)?;
            vt == VT::Rec(sub_idx)
        }
        CFieldType::Array { elem, .. } => {
            let Some(list_tbl) = lists else {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign array field requires a collections profile".into(),
                ));
            };
            match vt {
                VT::List(li) => {
                    let Some(&elem_vt) = list_tbl.get(li) else {
                        return Ok(false);
                    };
                    cfield_matches_vt(elem, elem_vt, records, lists)?
                }
                _ => false,
            }
        }
    })
}

/// FFI-2A: Nominal lookup for a `#[repr(C)]` struct definition with exact
/// field name, order, and type closure match (including nested structs and
/// fixed-length arrays mapped to `List<T>`).
pub fn cstruct_record_index(
    def: &CStructDef,
    records: &[ResolvedRecord],
    lists: Option<&[VT]>,
) -> Result<usize, (&'static str, String)> {
    let Some(i) = records.iter().position(|r| r.name == def.name) else {
        return Err((
            CODE_RECORD,
            format!(
                "foreign repr(C) record `{}` names no source record type",
                def.name
            ),
        ));
    };
    let r = &records[i];
    if r.fields.len() != def.fields.len() {
        return Err((
            CODE_RECORD,
            format!(
                "foreign repr(C) record `{}` declares {} fields but the source record has {}",
                def.name,
                def.fields.len(),
                r.fields.len()
            ),
        ));
    }
    for (src, (name, ty)) in r.fields.iter().zip(&def.fields) {
        if src.name != *name || !cfield_matches_vt(ty, src.vt, records, lists)? {
            return Err((
                CODE_RECORD,
                format!(
                    "foreign repr(C) record `{}` field closure differs from the source record (`{}`: {} vs declared `{}`: {})",
                    def.name,
                    src.name,
                    src.vt.as_str(),
                    name,
                    ty.spell()
                ),
            ));
        }
    }
    Ok(i)
}

fn callback_val_vt(
    v: &CallbackVal,
    lists: Option<&mut Vec<VT>>,
    ro_lists: Option<&[VT]>,
) -> Result<VT, (&'static str, String)> {
    Ok(match v {
        CallbackVal::I32 => VT::I32,
        CallbackVal::U32 => VT::U32,
        CallbackVal::I64 | CallbackVal::RawPtr => VT::I64,
        CallbackVal::U64 => VT::U64,
        CallbackVal::F32 => VT::F32,
        CallbackVal::F64 => VT::F64,
        CallbackVal::Bool => VT::Bool,
        CallbackVal::Char => VT::Char,
        CallbackVal::ViewText => VT::Str,
        CallbackVal::ViewBytes => {
            if let Some(list_tbl) = lists {
                intern_u8_list(list_tbl)
            } else if let Some(list_tbl) = ro_lists {
                lookup_u8_list(list_tbl)?
            } else {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign callback bytes param requires a collections profile".into(),
                ));
            }
        }
        CallbackVal::Void => VT::Unit,
    })
}

fn extern_handle_index(
    name: &str,
    extern_handles: &[ResolvedExternHandle],
) -> Result<usize, (&'static str, String)> {
    extern_handles
        .iter()
        .position(|h| h.name == name)
        .ok_or_else(|| {
            (
                CODE_RECORD,
                format!("foreign typed handle `{name}` names no `extern type` in this module"),
            )
        })
}

fn inner_res_out_vt(
    out: &ResOut,
    res: &ace_foreign_contract::resource::ResourceSig,
    records: &[ResolvedRecord],
    extern_handles: &[ResolvedExternHandle],
    mut lists: Option<&mut Vec<VT>>,
    ro_lists: Option<&[VT]>,
) -> Result<VT, (&'static str, String)> {
    Ok(match out {
        ResOut::OwnedStr if res.owned_bytes => VT::StrOwned,
        ResOut::OwnedBytes if res.owned_bytes => {
            if let Some(ref mut list_tbl) = lists {
                intern_u8_list(list_tbl)
            } else if let Some(list_tbl) = ro_lists {
                lookup_u8_list(list_tbl)?
            } else {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign Bytes return requires a collections profile".into(),
                ));
            }
        }
        ResOut::RecVal(def) => {
            let lslice = lists.as_deref().map(|v| v.as_slice()).or(ro_lists);
            VT::Rec(cstruct_record_index(def, records, lslice)?)
        }
        ResOut::CEnum(e) => {
            if e.unsigned {
                VT::U32
            } else {
                VT::I32
            }
        }
        ResOut::TypedHandle(def) => {
            if !res.typed_handles {
                return Err((
                    CODE_SHAPE,
                    "foreign typed handle return requires `typed_handles`".into(),
                ));
            }
            VT::ExternHandle(extern_handle_index(&def.name, extern_handles)?)
        }
        ResOut::Bool => VT::Bool,
        ResOut::U32 if res.wide_scalars => VT::U32,
        ResOut::I64 if res.wide_scalars => VT::I64,
        ResOut::U64 if res.wide_scalars => VT::U64,
        ResOut::F32 if res.wide_scalars => VT::F32,
        ResOut::F64 if res.wide_scalars => VT::F64,
        ResOut::Char if res.wide_scalars => VT::Char,
        ResOut::Void if res.wide_scalars => VT::Unit,
        _ => VT::I32,
    })
}

fn resolve_structured_variant(
    name: &str,
    arms: Vec<(String, Option<VT>)>,
    variants: Option<&mut Vec<ResolvedVariant>>,
    ro_variants: Option<&[ResolvedVariant]>,
) -> Result<VT, (&'static str, String)> {
    if let Some(vars) = variants {
        if let Some(i) = vars.iter().position(|v| v.name == name && v.arms == arms) {
            return Ok(VT::Variant(i));
        }
        let i = vars.len();
        vars.push(ResolvedVariant {
            name: name.to_string(),
            name_span: crate::atom_text::Span { start: 0, end: 0 },
            methods: Vec::new(),
            arms,
        });
        return Ok(VT::Variant(i));
    }
    let Some(vars) = ro_variants else {
        return Err((
            CODE_PROFILE_SUBSET,
            "foreign Result/Option return requires a collections profile".into(),
        ));
    };
    vars.iter()
        .position(|v| v.name == name && v.arms == arms)
        .map(VT::Variant)
        .ok_or_else(|| {
            (
                CODE_SHAPE,
                format!("foreign `{name}` variant shape is not interned"),
            )
        })
}

fn result_vt_with(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    extern_handles: &[ResolvedExternHandle],
    lists: Option<&mut Vec<VT>>,
    variants: Option<&mut Vec<ResolvedVariant>>,
) -> Result<VT, (&'static str, String)> {
    if let Some(res) = decl.resource() {
        if let Some(sr) = res.structured_error {
            if lists.is_none() {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign Result/Option return requires a collections profile".into(),
                ));
            }
            let ok_vt = match &res.form {
                ResourceForm::Pure { ret } | ResourceForm::Fallible { out: Some(ret), .. } => {
                    inner_res_out_vt(ret, res, records, extern_handles, lists, None)?
                }
                ResourceForm::Fallible { out: None, .. } => VT::I32,
            };
            let (name, arms) = match sr {
                StructuredReturn::ResultI32 => (
                    "Result",
                    vec![
                        ("Ok".to_string(), Some(ok_vt)),
                        ("Err".to_string(), Some(VT::I32)),
                    ],
                ),
                StructuredReturn::Option => (
                    "Option",
                    vec![("Some".to_string(), Some(ok_vt)), ("None".to_string(), None)],
                ),
            };
            return resolve_structured_variant(name, arms, variants, None);
        }
    }
    Ok(match decl.source_result_kind() {
        SourceResultKind::Bool => VT::Bool,
        SourceResultKind::I32 => VT::I32,
        SourceResultKind::U32 => VT::U32,
        SourceResultKind::I64 => VT::I64,
        SourceResultKind::U64 => VT::U64,
        SourceResultKind::F32 => VT::F32,
        SourceResultKind::F64 => VT::F64,
        SourceResultKind::Char => VT::Char,
        SourceResultKind::Void => VT::Unit,
        SourceResultKind::OwnedStr => VT::StrOwned,
        SourceResultKind::OwnedBytes => {
            let Some(lists) = lists else {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign Bytes return requires a collections profile".into(),
                ));
            };
            intern_u8_list(lists)
        }
        SourceResultKind::RecVal => {
            let Some(res) = decl.resource() else {
                return Err((
                    CODE_SHAPE,
                    "foreign record return requires a resource signature".into(),
                ));
            };
            let def = match &res.form {
                ResourceForm::Pure {
                    ret: ResOut::RecVal(d),
                }
                | ResourceForm::Fallible {
                    out: Some(ResOut::RecVal(d)),
                    ..
                } => d,
                _ => {
                    return Err((
                        CODE_SHAPE,
                        "foreign record return missing RecVal outcome".into(),
                    ));
                }
            };
            VT::Rec(cstruct_record_index(
                def,
                records,
                lists.as_deref().map(|v| v.as_slice()),
            )?)
        }
        SourceResultKind::TypedHandle => {
            let Some(res) = decl.resource() else {
                return Err((
                    CODE_SHAPE,
                    "foreign handle return requires a resource signature".into(),
                ));
            };
            let def = match &res.form {
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(d),
                }
                | ResourceForm::Fallible {
                    out: Some(ResOut::TypedHandle(d)),
                    ..
                } => d,
                _ => {
                    return Err((
                        CODE_SHAPE,
                        "foreign handle return missing TypedHandle outcome".into(),
                    ));
                }
            };
            VT::ExternHandle(extern_handle_index(&def.name, extern_handles)?)
        }
        SourceResultKind::ResultI32 | SourceResultKind::Option => {
            return Err((
                CODE_SHAPE,
                "structured Result/Option requires resource signature".into(),
            ));
        }
        // Not reachable for admitted source declarations (exactly one
        // value out is required); defensively spelled as the status lane.
        SourceResultKind::UnitStatus => VT::I32,
    })
}

fn result_vt_readonly(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    extern_handles: &[ResolvedExternHandle],
    lists: Option<&[VT]>,
    variants: Option<&[ResolvedVariant]>,
) -> Result<VT, (&'static str, String)> {
    if let Some(res) = decl.resource() {
        if let Some(sr) = res.structured_error {
            let ok_vt = match &res.form {
                ResourceForm::Pure { ret } | ResourceForm::Fallible { out: Some(ret), .. } => {
                    inner_res_out_vt(ret, res, records, extern_handles, None, lists)?
                }
                ResourceForm::Fallible { out: None, .. } => VT::I32,
            };
            let (name, arms) = match sr {
                StructuredReturn::ResultI32 => (
                    "Result",
                    vec![
                        ("Ok".to_string(), Some(ok_vt)),
                        ("Err".to_string(), Some(VT::I32)),
                    ],
                ),
                StructuredReturn::Option => (
                    "Option",
                    vec![("Some".to_string(), Some(ok_vt)), ("None".to_string(), None)],
                ),
            };
            return resolve_structured_variant(name, arms, None, variants);
        }
    }
    Ok(match decl.source_result_kind() {
        SourceResultKind::Bool => VT::Bool,
        SourceResultKind::I32 => VT::I32,
        SourceResultKind::U32 => VT::U32,
        SourceResultKind::I64 => VT::I64,
        SourceResultKind::U64 => VT::U64,
        SourceResultKind::F32 => VT::F32,
        SourceResultKind::F64 => VT::F64,
        SourceResultKind::Char => VT::Char,
        SourceResultKind::Void => VT::Unit,
        SourceResultKind::OwnedStr => VT::StrOwned,
        SourceResultKind::OwnedBytes => {
            let Some(lists) = lists else {
                return Err((
                    CODE_PROFILE_SUBSET,
                    "foreign Bytes return requires a collections profile".into(),
                ));
            };
            lookup_u8_list(lists)?
        }
        SourceResultKind::RecVal => {
            let Some(res) = decl.resource() else {
                return Err((
                    CODE_SHAPE,
                    "foreign record return requires a resource signature".into(),
                ));
            };
            let def = match &res.form {
                ResourceForm::Pure {
                    ret: ResOut::RecVal(d),
                }
                | ResourceForm::Fallible {
                    out: Some(ResOut::RecVal(d)),
                    ..
                } => d,
                _ => {
                    return Err((
                        CODE_SHAPE,
                        "foreign record return missing RecVal outcome".into(),
                    ));
                }
            };
            VT::Rec(cstruct_record_index(def, records, lists)?)
        }
        SourceResultKind::TypedHandle => {
            let Some(res) = decl.resource() else {
                return Err((
                    CODE_SHAPE,
                    "foreign handle return requires a resource signature".into(),
                ));
            };
            let def = match &res.form {
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(d),
                }
                | ResourceForm::Fallible {
                    out: Some(ResOut::TypedHandle(d)),
                    ..
                } => d,
                _ => {
                    return Err((
                        CODE_SHAPE,
                        "foreign handle return missing TypedHandle outcome".into(),
                    ));
                }
            };
            VT::ExternHandle(extern_handle_index(&def.name, extern_handles)?)
        }
        SourceResultKind::ResultI32 | SourceResultKind::Option => {
            return Err((
                CODE_SHAPE,
                "structured Result/Option requires resource signature".into(),
            ));
        }
        SourceResultKind::UnitStatus => VT::I32,
    })
}

fn wide_scalar_param_vt(p: &ResKind) -> Option<VT> {
    Some(match p {
        ResKind::U32 => VT::U32,
        ResKind::I64 => VT::I64,
        ResKind::U64 => VT::U64,
        ResKind::F32 => VT::F32,
        ResKind::F64 => VT::F64,
        ResKind::Char => VT::Char,
        _ => return None,
    })
}

/// Resource-aware signature; interns the callback closure type and `List<u8>`
/// (when `lists` is `Some`) in append-only tables.
pub fn source_sig(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    function_types: &mut Vec<ClosureFnType>,
) -> Result<ForeignSourceSig, (&'static str, String)> {
    source_sig_with_lists(decl, records, function_types, None)
}

pub fn source_sig_with_lists(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    function_types: &mut Vec<ClosureFnType>,
    lists: Option<&mut Vec<VT>>,
) -> Result<ForeignSourceSig, (&'static str, String)> {
    source_sig_full(decl, records, &[], function_types, lists, None)
}

pub fn source_sig_full(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    extern_handles: &[ResolvedExternHandle],
    function_types: &mut Vec<ClosureFnType>,
    mut lists: Option<&mut Vec<VT>>,
    variants: Option<&mut Vec<ResolvedVariant>>,
) -> Result<ForeignSourceSig, (&'static str, String)> {
    let Some(res) = decl.resource() else {
        return Ok(scalar_sig(decl));
    };
    let mut params = Vec::with_capacity(res.params.len());
    let mut mut_params = Vec::with_capacity(res.params.len());
    let mut consume_params = Vec::with_capacity(res.params.len());
    for p in &res.params {
        let (vt, is_mut, is_consume) = match p {
            ResKind::I32 => (VT::I32, false, false),
            ResKind::Bool => (VT::Bool, false, false),
            ResKind::ViewText => (VT::Str, false, false),
            ResKind::ViewBytes => {
                if !res.owned_bytes {
                    return Err((
                        CODE_SHAPE,
                        "foreign bytes view requires `owned_bytes`".into(),
                    ));
                }
                let Some(ref mut list_tbl) = lists else {
                    return Err((
                        CODE_PROFILE_SUBSET,
                        "foreign bytes view requires a collections profile".into(),
                    ));
                };
                (intern_u8_list(list_tbl), false, false)
            }
            ResKind::OutBytes => (VT::I32, false, false),
            ResKind::Rec { rec, fields, role } => (
                VT::Rec(record_index(rec, fields, records)?),
                matches!(role, ViewRole::Mut | ViewRole::Out),
                false,
            ),
            ResKind::RecVal(def) => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign by-value struct lane requires `repr_c`".into(),
                    ));
                }
                let ro_lists = lists.as_deref().map(|v| v.as_slice());
                (
                    VT::Rec(cstruct_record_index(def, records, ro_lists)?),
                    false,
                    false,
                )
            }
            ResKind::RecPtr { def, role } => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign repr(C) pointer lane requires `repr_c`".into(),
                    ));
                }
                let ro_lists = lists.as_deref().map(|v| v.as_slice());
                (
                    VT::Rec(cstruct_record_index(def, records, ro_lists)?),
                    matches!(role, ViewRole::Mut | ViewRole::Out),
                    false,
                )
            }
            ResKind::CEnum(def) => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign C enum lane requires `repr_c`".into(),
                    ));
                }
                (
                    if def.unsigned { VT::U32 } else { VT::I32 },
                    false,
                    false,
                )
            }
            ResKind::TypedHandle { def, consume } => {
                if !res.typed_handles {
                    return Err((
                        CODE_SHAPE,
                        "foreign typed handle lane requires `typed_handles`".into(),
                    ));
                }
                (
                    VT::ExternHandle(extern_handle_index(&def.name, extern_handles)?),
                    false,
                    *consume,
                )
            }
            ResKind::Handle { .. } => (VT::I32, false, false),
            // PLAN-939 S07: typed-peer-only wide lanes have NO checked
            // source mapping (the contract validator rejects them for
            // source sigs; this arm keeps the core authority exhaustive).
            ResKind::BufViewI64 => {
                return Err((
                    CODE_SHAPE,
                    "typed-peer-only resource lane has no checked-source mapping".into(),
                ));
            }
            ResKind::I64
            | ResKind::U32
            | ResKind::U64
            | ResKind::F32
            | ResKind::F64
            | ResKind::Char => {
                if res.wide_scalars {
                    (wide_scalar_param_vt(p).expect("wide scalar vt"), false, false)
                } else {
                    return Err((
                        CODE_SHAPE,
                        "wide scalar resource lane requires `wide_scalars`".into(),
                    ));
                }
            }
            ResKind::Callback { .. } => {
                let sig = callback_type();
                let idx = match function_types.iter().position(|s| *s == sig) {
                    Some(i) => i,
                    None => {
                        function_types.push(sig);
                        function_types.len() - 1
                    }
                };
                (VT::Function(idx), false, false)
            }
            ResKind::GeneralCallback(cb) => {
                if !res.general_callbacks {
                    return Err((
                        CODE_SHAPE,
                        "foreign general callback requires `general_callbacks`".into(),
                    ));
                }
                let mut cb_params = Vec::with_capacity(cb.params.len());
                for p in &cb.params {
                    cb_params.push(callback_val_vt(p, lists.as_deref_mut(), None)?);
                }
                let cb_ret = callback_val_vt(&cb.ret, lists.as_deref_mut(), None)?;
                let sig = ClosureFnType {
                    params: cb_params,
                    result: cb_ret,
                };
                let idx = match function_types.iter().position(|s| *s == sig) {
                    Some(i) => i,
                    None => {
                        function_types.push(sig);
                        function_types.len() - 1
                    }
                };
                (VT::Function(idx), false, false)
            }
            ResKind::TypedSlice { elem, role } => {
                if !res.typed_slices {
                    return Err((
                        CODE_SHAPE,
                        "foreign typed slice lane requires `typed_slices`".into(),
                    ));
                }
                let Some(list_tbl) = lists.as_deref_mut() else {
                    return Err((
                        CODE_PROFILE_SUBSET,
                        "foreign typed slice lane requires a collections profile".into(),
                    ));
                };
                let elem_vt = {
                    let ro = list_tbl.as_slice();
                    slice_elem_vt(elem, records, Some(ro))?
                };
                (
                    intern_vt_list(elem_vt, list_tbl),
                    matches!(role, ViewRole::Mut | ViewRole::Out),
                    false,
                )
            }
            ResKind::RawPtr { .. } => {
                if !res.typed_slices {
                    return Err((
                        CODE_SHAPE,
                        "foreign raw pointer lane requires `typed_slices`".into(),
                    ));
                }
                (VT::U64, false, false)
            }
        };
        params.push(vt);
        mut_params.push(is_mut);
        consume_params.push(is_consume);
    }
    let result = if decl.is_event() {
        // PLAN-1007 C01: the call starts the job; `await` yields the value.
        let sig = ClosureFnType {
            params: Vec::new(),
            result: if decl.is_event_unit() {
                VT::Unit
            } else {
                result_vt_with(decl, records, extern_handles, lists, variants)?
            },
        };
        let idx = match function_types.iter().position(|s| *s == sig) {
            Some(i) => i,
            None => {
                function_types.push(sig);
                function_types.len() - 1
            }
        };
        VT::Deferred(idx)
    } else {
        result_vt_with(decl, records, extern_handles, lists, variants)?
    };
    Ok(ForeignSourceSig {
        params,
        mut_params,
        consume_params,
        result,
    })
}

/// PLAN-939 S06: true when the declaration's resource parameter at `lane`
/// is a callback lane (callers without a foreign-contract dependency ask
/// the core authority instead of re-deriving).
pub fn lane_is_callback(decl: &SourceDecl, lane: usize) -> bool {
    decl.resource()
        .map(|r| lane < r.params.len() && matches!(r.params[lane], ResKind::Callback { .. }))
        .unwrap_or(false)
}

/// Read-only variant for consumers that must not grow the type tables
/// (type checker, HIR adapter, verifier): the callback closure type must
/// already be interned by the signature pass.
pub fn source_sig_readonly(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    function_types: &[ClosureFnType],
) -> Result<ForeignSourceSig, (&'static str, String)> {
    source_sig_readonly_with_lists(decl, records, function_types, None)
}

pub fn source_sig_readonly_with_lists(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    function_types: &[ClosureFnType],
    lists: Option<&[VT]>,
) -> Result<ForeignSourceSig, (&'static str, String)> {
    source_sig_readonly_full(decl, records, &[], function_types, lists, None)
}

pub fn source_sig_readonly_full(
    decl: &SourceDecl,
    records: &[ResolvedRecord],
    extern_handles: &[ResolvedExternHandle],
    function_types: &[ClosureFnType],
    lists: Option<&[VT]>,
    variants: Option<&[ResolvedVariant]>,
) -> Result<ForeignSourceSig, (&'static str, String)> {
    let Some(res) = decl.resource() else {
        return Ok(scalar_sig(decl));
    };
    let mut params = Vec::with_capacity(res.params.len());
    let mut mut_params = Vec::with_capacity(res.params.len());
    let mut consume_params = Vec::with_capacity(res.params.len());
    for p in &res.params {
        let (vt, is_mut, is_consume) = match p {
            ResKind::I32 => (VT::I32, false, false),
            ResKind::Bool => (VT::Bool, false, false),
            ResKind::ViewText => (VT::Str, false, false),
            ResKind::ViewBytes => {
                if !res.owned_bytes {
                    return Err((
                        CODE_SHAPE,
                        "foreign bytes view requires `owned_bytes`".into(),
                    ));
                }
                let Some(list_tbl) = lists else {
                    return Err((
                        CODE_PROFILE_SUBSET,
                        "foreign bytes view requires a collections profile".into(),
                    ));
                };
                (lookup_u8_list(list_tbl)?, false, false)
            }
            ResKind::OutBytes => (VT::I32, false, false),
            ResKind::Rec { rec, fields, role } => (
                VT::Rec(record_index(rec, fields, records)?),
                matches!(role, ViewRole::Mut | ViewRole::Out),
                false,
            ),
            ResKind::RecVal(def) => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign by-value struct lane requires `repr_c`".into(),
                    ));
                }
                (
                    VT::Rec(cstruct_record_index(def, records, lists)?),
                    false,
                    false,
                )
            }
            ResKind::RecPtr { def, role } => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign repr(C) pointer lane requires `repr_c`".into(),
                    ));
                }
                (
                    VT::Rec(cstruct_record_index(def, records, lists)?),
                    matches!(role, ViewRole::Mut | ViewRole::Out),
                    false,
                )
            }
            ResKind::CEnum(def) => {
                if !res.repr_c {
                    return Err((
                        CODE_SHAPE,
                        "foreign C enum lane requires `repr_c`".into(),
                    ));
                }
                (
                    if def.unsigned { VT::U32 } else { VT::I32 },
                    false,
                    false,
                )
            }
            ResKind::TypedHandle { def, consume } => {
                if !res.typed_handles {
                    return Err((
                        CODE_SHAPE,
                        "foreign typed handle lane requires `typed_handles`".into(),
                    ));
                }
                (
                    VT::ExternHandle(extern_handle_index(&def.name, extern_handles)?),
                    false,
                    *consume,
                )
            }
            ResKind::Handle { .. } => (VT::I32, false, false),
            // PLAN-939 S07: typed-peer-only wide lanes have NO checked
            // source mapping (the contract validator rejects them for
            // source sigs; this arm keeps the core authority exhaustive).
            ResKind::BufViewI64 => {
                return Err((
                    CODE_SHAPE,
                    "typed-peer-only resource lane has no checked-source mapping".into(),
                ));
            }
            ResKind::I64
            | ResKind::U32
            | ResKind::U64
            | ResKind::F32
            | ResKind::F64
            | ResKind::Char => {
                if res.wide_scalars {
                    (wide_scalar_param_vt(p).expect("wide scalar vt"), false, false)
                } else {
                    return Err((
                        CODE_SHAPE,
                        "wide scalar resource lane requires `wide_scalars`".into(),
                    ));
                }
            }
            ResKind::Callback { .. } => {
                let sig = callback_type();
                let Some(idx) = function_types.iter().position(|s| *s == sig) else {
                    return Err((
                        CODE_SHAPE,
                        format!(
                            "foreign callback lane of `{}` has no interned closure signature",
                            decl.name
                        ),
                    ));
                };
                (VT::Function(idx), false, false)
            }
            ResKind::GeneralCallback(cb) => {
                if !res.general_callbacks {
                    return Err((
                        CODE_SHAPE,
                        "foreign general callback requires `general_callbacks`".into(),
                    ));
                }
                let mut cb_params = Vec::with_capacity(cb.params.len());
                for p in &cb.params {
                    cb_params.push(callback_val_vt(p, None, lists)?);
                }
                let cb_ret = callback_val_vt(&cb.ret, None, lists)?;
                let sig = ClosureFnType {
                    params: cb_params,
                    result: cb_ret,
                };
                let Some(idx) = function_types.iter().position(|s| *s == sig) else {
                    return Err((
                        CODE_SHAPE,
                        format!(
                            "foreign general callback lane of `{}` has no interned closure signature",
                            decl.name
                        ),
                    ));
                };
                (VT::Function(idx), false, false)
            }
            ResKind::TypedSlice { elem, role } => {
                if !res.typed_slices {
                    return Err((
                        CODE_SHAPE,
                        "foreign typed slice lane requires `typed_slices`".into(),
                    ));
                }
                let Some(list_tbl) = lists else {
                    return Err((
                        CODE_PROFILE_SUBSET,
                        "foreign typed slice lane requires a collections profile".into(),
                    ));
                };
                let elem_vt = slice_elem_vt(elem, records, Some(list_tbl))?;
                (
                    lookup_vt_list(elem_vt, list_tbl, "typed slice")?,
                    matches!(role, ViewRole::Mut | ViewRole::Out),
                    false,
                )
            }
            ResKind::RawPtr { .. } => {
                if !res.typed_slices {
                    return Err((
                        CODE_SHAPE,
                        "foreign raw pointer lane requires `typed_slices`".into(),
                    ));
                }
                (VT::U64, false, false)
            }
        };
        params.push(vt);
        mut_params.push(is_mut);
        consume_params.push(is_consume);
    }
    let result = if decl.is_event() {
        // PLAN-1007 C01: the same deferred result `source_sig` interns.
        // This variant cannot grow the type tables, so the signature must
        // already be there (the signature pass ran first).
        let sig = ClosureFnType {
            params: Vec::new(),
            result: if decl.is_event_unit() {
                VT::Unit
            } else {
                result_vt_readonly(decl, records, extern_handles, lists, variants)?
            },
        };
        match function_types.iter().position(|s| *s == sig) {
            Some(i) => VT::Deferred(i),
            None => {
                return Err((
                    CODE_SHAPE,
                    "event result signature was not interned by the signature pass".into(),
                ));
            }
        }
    } else {
        result_vt_readonly(decl, records, extern_handles, lists, variants)?
    };
    Ok(ForeignSourceSig {
        params,
        mut_params,
        consume_params,
        result,
    })
}

/// The 938 scalar mapping (the resource-free special case).
pub fn scalar_sig(decl: &SourceDecl) -> ForeignSourceSig {
    let vt = |k: ace_foreign_contract::LaneKind| {
        if k == ace_foreign_contract::LaneKind::Bool {
            VT::Bool
        } else {
            VT::I32
        }
    };
    ForeignSourceSig {
        params: decl.params().iter().copied().map(vt).collect(),
        mut_params: vec![false; decl.params().len()],
        consume_params: vec![false; decl.params().len()],
        result: vt(decl.result()),
    }
}

/// Resource lane classification used by backends when marshalling the
/// argument at position `pos` (None for scalar declarations).
pub fn param_kind(decl: &SourceDecl, pos: usize) -> Option<&ResKind> {
    decl.resource().and_then(|r| r.params.get(pos))
}

// ---------------------------------------------------------------------------
// PLAN-939 T-04 (§5.2): the UNIQUE per-body foreign resource credential
// plan. Computed by the core verifier from the checked declarations and
// the call sites; carried on the CheckedModule and exposed through the
// semantic view. Backends consume it for every OWNERSHIP-bearing fact of
// a foreign call — who borrows what (view extent), which lanes are
// exclusive (shadow/commit), which handle credentials cross in/out, and
// which callback lanes invoke which named targets — and never re-derive
// those facts. Physical MARSHALLING (private representation conversion)
// stays the backends' own job per the plan §2 split.
// ---------------------------------------------------------------------------

/// The credential rows of ONE foreign call site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignCallCredential {
    /// The foreign def index in the owning module.
    pub def: u32,
    /// The reviewed provider symbol.
    pub symbol: String,
    /// Borrowed view lanes (`ViewText` and const `Rec` views):
    /// (lane, owner local). `None` owner = a static literal (immortal)
    /// or a call-materialized temp — the consumer extent is the call by
    /// construction. The owner's storage outlives the WHOLE call (V-02:
    /// owned temps live to the last consumer; the text plan schedules
    /// frees at exits, structurally after every call).
    pub view_borrows: Vec<(u32, Option<u32>)>,
    /// Exclusive lanes (`Rec` Mut/Out views): the adapter shadows and
    /// commits once on success — a failure leaves every caller byte
    /// untouched (V-13; the sig's `atomic` promise is checked at
    /// admission for exactly these lanes).
    pub exclusive: Vec<u32>,
    /// Handle credentials crossing IN: (lane, owning provider). The
    /// provider runtime's ledger owns identity/generation (§5.4); the
    /// plan pins the provider tag each lane expects so a mismatched
    /// credential is a controlled rejection, never a silent rebind.
    pub handles_in: Vec<(u32, String)>,
    /// A fresh handle credential is CREATED by this call (a pure
    /// handle-return): the new credential's provider (V-03 owned
    /// returns; the provider lease to its real last release is the
    /// runtime's, T-08).
    pub owned_out: Option<String>,
    /// Callback lanes: (lane, named target def) — strictly synchronous
    /// per-call (noescape is a sig admission requirement); the target is
    /// a top-level source function, never a stored value.
    pub callbacks: Vec<(u32, u32)>,
    /// The fallible ctx binding symbol (the 938 context lane), if the
    /// declaration names one. The symbol is a module-level static —
    /// borrow returns are outside this package's matrix (§5.2 clause
    /// recorded as a frozen boundary: no foreign entry returns a
    /// borrow).
    pub ctx_symbol: Option<String>,
    /// The sig's failure-atomicity promise (shadow/commit discipline of
    /// the exclusive lanes).
    pub atomic: bool,
}

/// The per-bundle foreign resource credential plan: (module, body) →
/// per-call credentials keyed by the CALL expression id. Present only
/// for text-record bundles that actually contain resource foreign calls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForeignResourcePlan {
    pub bodies: std::collections::BTreeMap<
        (usize, u32),
        std::collections::BTreeMap<u32, ForeignCallCredential>,
    >,
}

impl ForeignResourcePlan {
    pub fn is_empty(&self) -> bool {
        self.bodies.values().all(|m| m.is_empty())
    }
}

/// Derive the owner local of one view-lane argument, when the argument
/// names a place (a local read or a borrow of a local base). Literals
/// and constructor temps have no owner local — their extent is the call.
fn view_owner(body: &hir::Body, arg: u32) -> Option<u32> {
    match &body.exprs[arg as usize].kind {
        hir::ExprKind::ReadLocal { local } => Some(local.0),
        hir::ExprKind::BorrowMut { local } => Some(local.0),
        hir::ExprKind::BorrowView { base } => match &body.exprs[base.0 as usize].kind {
            hir::ExprKind::ReadLocal { local } => Some(local.0),
            _ => None,
        },
        _ => None,
    }
}

/// Compute one body's per-call credentials. Only calls whose callee is a
/// FOREIGN def with a resource sig produce rows; scalar foreign calls
/// (938) and ordinary calls produce nothing (their facts live on the 938
/// scalar chain / the ordinary verifier).
pub fn body_foreign_plan(
    m: &hir::Module,
    body: &hir::Body,
) -> std::collections::BTreeMap<u32, ForeignCallCredential> {
    use ace_foreign_contract::resource::ResourceForm;
    let mut out = std::collections::BTreeMap::new();
    for (ei, e) in body.exprs.iter().enumerate() {
        let hir::ExprKind::Call {
            callee, bindings, ..
        } = &e.kind
        else {
            continue;
        };
        let Some(hir::DefKind::Foreign { declaration, .. }) =
            m.defs.get(callee.0 as usize).map(|d| &d.kind)
        else {
            continue;
        };
        let Some(res) = declaration.resource() else {
            continue;
        };
        let arg_of = |lane: usize| -> Option<u32> {
            bindings
                .iter()
                .find(|b| b.param as usize == lane)
                .map(|b| b.arg)
        };
        let mut cred = ForeignCallCredential {
            def: callee.0,
            symbol: declaration.function.symbol.clone(),
            view_borrows: Vec::new(),
            exclusive: Vec::new(),
            handles_in: Vec::new(),
            owned_out: None,
            callbacks: Vec::new(),
            ctx_symbol: declaration.context_symbol.clone(),
            atomic: res.atomic,
        };
        for (lane, p) in res.params.iter().enumerate() {
            let lane = lane as u32;
            match p {
                ResKind::ViewText | ResKind::ViewBytes => {
                    let owner = arg_of(lane as usize).and_then(|a| view_owner(body, a));
                    cred.view_borrows.push((lane, owner));
                }
                ResKind::OutBytes => {
                    let owner = arg_of(lane as usize).and_then(|a| view_owner(body, a));
                    cred.view_borrows.push((lane, owner));
                }
                ResKind::Rec { role, .. }
                | ResKind::RecPtr { role, .. }
                | ResKind::TypedSlice { role, .. } => match role {
                    ViewRole::Const => {
                        let owner = arg_of(lane as usize).and_then(|a| view_owner(body, a));
                        cred.view_borrows.push((lane, owner));
                    }
                    ViewRole::Mut | ViewRole::Out => {
                        cred.exclusive.push(lane);
                    }
                },
                ResKind::RecVal(_) | ResKind::CEnum(_) => {}
                ResKind::TypedHandle { def, .. } => {
                    cred.handles_in.push((lane, def.provider.clone()));
                }
                ResKind::Handle { provider } => {
                    cred.handles_in.push((lane, provider.clone()));
                }
                ResKind::Callback { .. } => {
                    if let Some(a) = arg_of(lane as usize) {
                        if let hir::ExprKind::CallbackRef { def } = &body.exprs[a as usize].kind {
                            cred.callbacks.push((lane, def.0));
                        }
                    }
                }
                ResKind::I32
                | ResKind::Bool
                | ResKind::U32
                | ResKind::U64
                | ResKind::F32
                | ResKind::F64
                | ResKind::Char
                | ResKind::RawPtr { .. } => {}
                // Typed-peer-only lanes never reach a checked source
                // module (admission rejects them before verification).
                ResKind::BufViewI64 | ResKind::I64 | ResKind::GeneralCallback(_) => {}
            }
        }
        if let ResourceForm::Pure {
            ret: ResOut::Handle { provider } | ResOut::TypedHandle(ace_foreign_contract::resource::OpaqueHandleDef { provider, .. }),
        } = &res.form
        {
            cred.owned_out = Some(provider.clone());
        }
        out.insert(ei as u32, cred);
    }
    out
}

/// Compute the whole bundle's foreign resource plan; `None` when no body
/// contains a resource foreign call (plain 782 modules keep their exact
/// previous shape).
pub fn bundle_foreign_plan(bundle: &hir::Bundle) -> Option<ForeignResourcePlan> {
    let mut plan = ForeignResourcePlan::default();
    for (mi, m) in bundle.modules.iter().enumerate() {
        for (bi, body) in m.bodies.iter().enumerate() {
            let rows = body_foreign_plan(m, body);
            if !rows.is_empty() {
                plan.bodies.insert((mi, bi as u32), rows);
            }
        }
    }
    if plan.is_empty() {
        None
    } else {
        Some(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atom_text::Span;
    use crate::source::resolve::ResolvedField;
    use ace_foreign_contract::resource::{ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT};
    use ace_foreign_contract::{ErrorModel, FnFact, FnForm, LaneKind};

    fn decl(params: Vec<ResKind>, form: ResourceForm, atomic: bool, noescape: bool) -> SourceDecl {
        let fallible = matches!(form, ResourceForm::Fallible { .. });
        SourceDecl {
            name: "t939".into(),
            provider: "r939".into(),
            logical: "r939/v1".into(),
            content_version: "v1".into(),
            review_id: "review".into(),
            header_digest: "a".repeat(64),
            physical_table_digest: "b".repeat(64),
            context_symbol: None,
            function: FnFact {
                completion: None,
                symbol: "t939".into(),
                form: FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                error_model: if fallible {
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-1, "fail".into())],
                    })
                } else {
                    None
                },
                semantic_ref: None,
                resource: Some(ResourceSig {
                    format: RESOURCE_SIG_FORMAT.into(),
                    params,
                    form,
                    atomic,
                    noescape,
                    typed_peer: false,
                    wide_scalars: false,
                    owned_bytes: false,
                    repr_c: false,
                    typed_handles: false,
                    structured_error: None,
                    general_callbacks: false,
                    typed_slices: false,
                    async_completion: false,
                }),
            },
            effects: vec!["checked".into()],
            capabilities: vec!["foreign.scalar".into(), "foreign.resource".into()],
        }
    }

    fn counter() -> ResolvedRecord {
        ResolvedRecord {
            name: "Counter".into(),
            name_span: Span { start: 0, end: 0 },
            fields: vec![ResolvedField {
                name: "value".into(),
                vt: VT::I32,
                readonly: false,
                span: Span { start: 0, end: 0 },
            }],
            methods: vec![],
        }
    }

    #[test]
    fn view_text_maps_to_str_and_result_i32() {
        let d = decl(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::U64 },
            false,
            false,
        );
        let s = source_sig(&d, &[], &mut vec![]).unwrap();
        assert_eq!(s.params, vec![VT::Str]);
        assert_eq!(s.result, VT::I32);
        assert_eq!(s.mut_params, vec![false]);
    }

    #[test]
    fn rec_mut_requires_exact_nominal_closure() {
        let fields = vec![("value".to_string(), FieldKind::I32)];
        let d = decl(
            vec![
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: fields.clone(),
                    role: ViewRole::Mut,
                },
                ResKind::I32,
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            true,
            false,
        );
        let s = source_sig(&d, &[counter()], &mut vec![]).unwrap();
        assert_eq!(s.params, vec![VT::Rec(0), VT::I32]);
        assert_eq!(s.mut_params, vec![true, false]);
        // same shape, different nominal name -> reject
        let mut other = counter();
        other.name = "Gauge".into();
        let e = source_sig(&d, &[other], &mut vec![]).unwrap_err();
        assert_eq!(e.0, CODE_RECORD);
        // same name, different field closure -> reject
        let mut wide = counter();
        wide.fields.push(ResolvedField {
            name: "extra".into(),
            vt: VT::Bool,
            readonly: false,
            span: Span { start: 0, end: 0 },
        });
        let e = source_sig(&d, &[wide], &mut vec![]).unwrap_err();
        assert_eq!(e.0, CODE_RECORD);
    }

    #[test]
    fn callback_interns_once_and_readonly_finds_it() {
        let d = decl(
            vec![ResKind::Callback { ctx: true }, ResKind::I32],
            ResourceForm::Pure { ret: ResOut::I64 },
            false,
            true,
        );
        let mut table = vec![];
        let s = source_sig(&d, &[], &mut table).unwrap();
        assert_eq!(s.params, vec![VT::Function(0), VT::I32]);
        assert_eq!(table.len(), 1);
        let s2 = source_sig(&d, &[], &mut table).unwrap();
        assert_eq!(s2, s);
        assert_eq!(table.len(), 1);
        let ro = source_sig_readonly(&d, &[], &table).unwrap();
        assert_eq!(ro, s);
        assert!(source_sig_readonly(&d, &[], &[]).is_err());
    }

    fn local(id: &str, name: &str) -> hir::LocalDef {
        hir::LocalDef {
            id_text: format!("l_{id}"),
            ty: hir::TypeUse::Builtin(hir::BuiltinType::I32),
            name: name.into(),
            role: hir::LocalRole::Binding,
            index: None,
            mutable: true,
            mutable_explicit: false,
            param_mode: hir::ParamMode::View,
            span: Span { start: 0, end: 0 },
        }
    }

    fn plan_expr(kind: hir::ExprKind) -> hir::Expr {
        hir::Expr {
            id_text: String::new(),
            ty: hir::TypeUse::Builtin(hir::BuiltinType::I32),
            kind,
            span: Span { start: 0, end: 0 },
        }
    }

    fn foreign_def(name: &str, declaration: SourceDecl) -> hir::Def {
        hir::Def {
            id_text: name.into(),
            kind: hir::DefKind::Foreign {
                ty: hir::TypeId(0),
                declaration,
            },
            span: Span { start: 0, end: 0 },
        }
    }

    fn call(callee: u32, bindings: Vec<(u32, u32)>, eval: Vec<u32>) -> hir::Expr {
        plan_expr(hir::ExprKind::Call {
            callee: hir::DefId(callee),
            eval_args: eval.into_iter().map(hir::ExprId).collect(),
            bindings: bindings
                .into_iter()
                .map(|(param, arg)| hir::CallBinding {
                    param,
                    arg,
                    moved: false,
                })
                .collect(),
        })
    }

    /// T-04: the credential plan derives every ownership row of every
    /// resource call — view borrow (owner), exclusive lanes, handle
    /// credentials in/out, callback targets — from the checked
    /// declaration + call site alone.
    #[test]
    fn body_foreign_plan_carries_every_credential_row() {
        use ace_foreign_contract::resource::{ResOut, ResourceForm, ViewRole};
        let fields = vec![("value".to_string(), FieldKind::I32)];
        // def 0: two MUT Counter lanes (atomic) — the S03 shape
        let pair = decl(
            vec![
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: fields.clone(),
                    role: ViewRole::Mut,
                },
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields,
                    role: ViewRole::Mut,
                },
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            true,
            false,
        );
        // def 1: the named callback target (an ordinary fn def)
        let cb_def = || hir::Def {
            id_text: "cb".into(),
            kind: hir::DefKind::Function {
                name: "cb".into(),
                ty: hir::TypeId(0),
                body: hir::BodyId(0),
            },
            span: Span { start: 0, end: 0 },
        };
        // def 2: callback + ctx seed
        let fold = decl(
            vec![ResKind::Callback { ctx: true }, ResKind::I32],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            false,
            true,
        );
        // def 3: text view
        let blen = decl(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::U64 },
            false,
            false,
        );
        // def 4: handle create (pure handle return)
        let create = decl(
            vec![ResKind::I32],
            ResourceForm::Pure {
                ret: ResOut::Handle {
                    provider: "r939".into(),
                },
            },
            false,
            false,
        );
        // def 5: handle get (handle in)
        let get = decl(
            vec![ResKind::Handle {
                provider: "r939".into(),
            }],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            false,
            false,
        );
        let mut m = hir::Module {
            id_text: "m".into(),
            path: None,
            types: vec![],
            defs: vec![
                foreign_def("t939_pair", pair),
                cb_def(),
                foreign_def("t939_fold", fold),
                foreign_def("t939_byte_length", blen),
                foreign_def("t939_create", create),
                foreign_def("t939_get", get),
            ],
            bodies: vec![],
            span: Span { start: 0, end: 0 },
        };
        // body exprs:
        //  0 ReadLocal(local 0)  1/2 BorrowMut(local 1/2)
        //  3 CallbackRef(def 1)  4 I32 literal (seed)
        //  5 Call byte_length{view: arg0}
        //  6 Call pair{mut: arg1, mut: arg2}
        //  7 Call fold{cb: arg3, seed: arg4}
        //  8 Call create{size: arg4}
        //  9 Call get{handle: arg4}
        let mut exprs = vec![
            plan_expr(hir::ExprKind::ReadLocal {
                local: hir::LocalId(0),
            }),
            plan_expr(hir::ExprKind::BorrowMut {
                local: hir::LocalId(1),
            }),
            plan_expr(hir::ExprKind::BorrowMut {
                local: hir::LocalId(2),
            }),
            plan_expr(hir::ExprKind::CallbackRef { def: hir::DefId(1) }),
            plan_expr(hir::ExprKind::Constant { value: 7 }),
            call(3, vec![(0, 0)], vec![0]),
            call(0, vec![(0, 1), (1, 2)], vec![1, 2]),
            call(2, vec![(0, 3), (1, 4)], vec![3, 4]),
            call(4, vec![(0, 4)], vec![4]),
            call(5, vec![(0, 4)], vec![4]),
        ];
        exprs[0].ty = hir::TypeUse::Builtin(hir::BuiltinType::StrSlice);
        let body = hir::Body {
            id_text: "main".into(),
            owner: hir::DefId(1),
            entry: hir::BlockId(0),
            locals: vec![local("s", "s"), local("a", "a"), local("b", "b")],
            places: vec![],
            exprs,
            blocks: vec![],
            loops: vec![],
            span: Span { start: 0, end: 0 },
        };
        m.bodies.push(body);
        let rows = body_foreign_plan(&m, &m.bodies[0]);
        assert_eq!(rows.len(), 5, "every resource call has a row");
        // byte_length: one view borrow with a DERIVED owner local
        let bl = &rows[&5];
        assert_eq!(bl.symbol, "t939"); // the shared test-helper symbol
        assert_eq!(bl.view_borrows, vec![(0, Some(0))]);
        assert!(bl.exclusive.is_empty());
        // pair: two exclusive lanes, atomic promise
        let pr = &rows[&6];
        assert_eq!(pr.exclusive, vec![0, 1]);
        assert!(pr.atomic);
        assert!(pr.view_borrows.is_empty());
        // fold: the callback target def rides the plan (no re-derivation)
        let fd = &rows[&7];
        assert_eq!(fd.callbacks, vec![(0, 1)]);
        // create: fresh credential out
        let cr = &rows[&8];
        assert_eq!(cr.owned_out.as_deref(), Some("r939"));
        // get: credential in with its provider tag
        let gt = &rows[&9];
        assert_eq!(gt.handles_in, vec![(0, "r939".to_string())]);
        // bundle plan: present, one body
        let bundle = hir::Bundle {
            domain: hir::HirDomain::TextRecord,
            modules: vec![m],
            requires: vec![],
        };
        let plan = bundle_foreign_plan(&bundle).expect("plan present");
        assert_eq!(plan.bodies.len(), 1);
    }

    #[test]
    fn handle_is_source_int() {
        let d = decl(
            vec![ResKind::Handle {
                provider: "r939".into(),
            }],
            ResourceForm::Pure {
                ret: ResOut::Handle {
                    provider: "r939".into(),
                },
            },
            false,
            false,
        );
        let s = source_sig(&d, &[], &mut vec![]).unwrap();
        assert_eq!(s.params, vec![VT::I32]);
        assert_eq!(s.result, VT::I32);
    }

    #[test]
    fn event_view_types_as_deferred_handle() {
        let mut d = decl(
            vec![ResKind::I32],
            ResourceForm::Pure { ret: ResOut::I32 },
            false,
            false,
        );
        d.function.completion = Some(ace_foreign_contract::Completion::EventView);
        let mut fns = Vec::new();
        let s = source_sig(&d, &[], &mut fns).unwrap();
        let sr = source_sig_readonly(&d, &[], &fns).unwrap();
        assert_eq!(s, sr);
        match s.result {
            VT::Deferred(idx) => assert_eq!(fns[idx].result, VT::I32),
            other => panic!("expected Deferred(() -> I32), got {other:?}"),
        }
    }

    #[test]
    fn general_callback_interns_closure_fn_type() {
        use ace_foreign_contract::resource::{CallbackMode, CallbackSig};
        let mut d = decl(
            vec![ResKind::GeneralCallback(CallbackSig {
                params: vec![CallbackVal::F64, CallbackVal::ViewBytes],
                ret: CallbackVal::Void,
                userdata_pos: Some(2),
                mode: CallbackMode::Sync,
            })],
            ResourceForm::Pure { ret: ResOut::I32 },
            false,
            true,
        );
        d.function.resource.as_mut().unwrap().general_callbacks = true;
        let mut ft = Vec::new();
        let mut lists = Vec::new();
        let s = source_sig_full(&d, &[], &[], &mut ft, Some(&mut lists), None).unwrap();
        assert_eq!(s.params, vec![VT::Function(0)]);
        assert_eq!(ft[0].params, vec![VT::F64, VT::List(0)]);
        assert_eq!(ft[0].result, VT::Unit);
        let ro = source_sig_readonly_full(&d, &[], &[], &ft, Some(&lists), None).unwrap();
        assert_eq!(ro.params, vec![VT::Function(0)]);
    }

    #[test]
    fn typed_slice_and_raw_ptr_project_cleanly() {
        let mut d = decl(
            vec![
                ResKind::TypedSlice {
                    elem: SliceElem::F32,
                    role: ViewRole::Const,
                },
                ResKind::TypedSlice {
                    elem: SliceElem::I32,
                    role: ViewRole::Mut,
                },
                ResKind::RawPtr {
                    elem: SliceElem::U8,
                    mutable: true,
                },
            ],
            ResourceForm::Pure { ret: ResOut::I32 },
            false,
            true,
        );
        d.function.resource.as_mut().unwrap().typed_slices = true;
        let mut ft = Vec::new();
        let mut lists = Vec::new();
        let s = source_sig_full(&d, &[], &[], &mut ft, Some(&mut lists), None).unwrap();
        assert_eq!(s.params, vec![VT::List(0), VT::List(1), VT::U64]);
        assert_eq!(s.mut_params, vec![false, true, false]);
        assert_eq!(lists, vec![VT::F32, VT::I32]);
        let ro = source_sig_readonly_full(&d, &[], &[], &ft, Some(&lists), None).unwrap();
        assert_eq!(ro.params, vec![VT::List(0), VT::List(1), VT::U64]);
    }
}
