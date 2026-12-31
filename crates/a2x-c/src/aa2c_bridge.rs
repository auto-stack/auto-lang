//! PLAN-1547 (`AA2C-07`): Opt-in host driver switch allowing `ace-a2x-c` callers to dispatch
//! C11 code generation to either Rust RA2C (`CBackendKind::Ra2c`, default — RACE production
//! path untouched) or the pure-Auto native `aa2c` binary (`CBackendKind::Aa2c`).

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::verify::CheckedModule;
use ace_foreign_contract::{
    resource::{ResKind, ResOut, ResourceForm, SliceElem, ViewRole},
    FnForm, LaneKind,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// Selectable C11 transpilation backend. Defaults to `Ra2c` so all existing RACE
/// production paths remain 100% untouched unless callers explicitly opt into `Aa2c`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CBackendKind {
    #[default]
    Ra2c,
    Aa2c,
}

/// Emission mode for the pure-Auto `aa2c` driver.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aa2cEmitMode {
    Exe,
    ExeOpt,
    Lib,
    LibOpt,
    CAbi,
}

impl Aa2cEmitMode {
    pub fn cli_subcommand(self) -> &'static str {
        match self {
            Aa2cEmitMode::Exe => "emit",
            Aa2cEmitMode::ExeOpt => "emit-opt",
            Aa2cEmitMode::Lib => "emit-lib",
            Aa2cEmitMode::LibOpt => "emit-lib-opt",
            Aa2cEmitMode::CAbi => "emit-c-abi",
        }
    }
}

/// Structured result of an `aa2c` invocation.
#[derive(Clone, Debug)]
pub struct Aa2cEmitReport {
    pub binary: PathBuf,
    pub mode: Aa2cEmitMode,
    pub out_dir: PathBuf,
    pub stdout: String,
}

/// Resolve the pure-Auto `aa2c` executable (`AA2C_BIN` env var or standard prepared artifact).
pub fn resolve_aa2c_binary() -> Result<PathBuf, String> {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Ok(pb);
        }
        return Err(format!("AA2C_BIN points to missing file: {}", pb.display()));
    }
    let candidates = [
        "/home/zpm/autostack/plan-artifacts/plan-1548/aa2c-bin/aa2c",
        "/home/zpm/autostack/plan-artifacts/plan-1547/aa2c-bin/aa2c",
        "/home/zpm/autostack/plan-artifacts/plan-1546/aa2c-bin/aa2c",
        "/home/zpm/autostack/plan-artifacts/plan-1545/aa2c-bin/aa2c",
    ];
    for c in candidates {
        let pb = PathBuf::from(c);
        if pb.is_file() {
            return Ok(pb);
        }
    }
    Err("pure-Auto aa2c binary not found; set AA2C_BIN or build prepare_aa2c_native".into())
}

fn builtin_kind_str(b: BuiltinType) -> &'static str {
    match b {
        BuiltinType::I8 => "i8",
        BuiltinType::U8 => "u8",
        BuiltinType::I32 => "i32",
        BuiltinType::U32 => "u32",
        BuiltinType::I64 => "i64",
        BuiltinType::U64 => "u64",
        BuiltinType::F32 => "f32",
        BuiltinType::F64 => "f64",
        BuiltinType::Bool => "bool",
        BuiltinType::Char => "char",
        BuiltinType::Unit => "unit",
        BuiltinType::StrSlice => "str",
        BuiltinType::StrOwned => "Str",
    }
}

fn escape_hir_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

fn slice_elem_wire(e: &SliceElem) -> &'static str {
    match e {
        SliceElem::I8 => "i8",
        SliceElem::U8 => "u8",
        SliceElem::I32 => "i32",
        SliceElem::U32 | SliceElem::Char => "u32",
        SliceElem::I64 => "i64",
        SliceElem::U64 => "u64",
        SliceElem::F32 => "f32",
        SliceElem::F64 => "f64",
        SliceElem::Bool => "bool",
        _ => "i32",
    }
}

fn res_param_wire(p: &ResKind) -> String {
    match p {
        ResKind::I32 => "i32".into(),
        ResKind::U32 => "u32".into(),
        ResKind::I64 | ResKind::Handle { .. } | ResKind::TypedHandle { .. } => "i64".into(),
        ResKind::U64 => "u64".into(),
        ResKind::F32 => "f32".into(),
        ResKind::F64 => "f64".into(),
        ResKind::Char => "char".into(),
        ResKind::Bool => "bool".into(),
        ResKind::ViewText => "view_text".into(),
        ResKind::ViewBytes => "view_bytes".into(),
        ResKind::RawPtr { mutable: true, .. } => "rawptr_mut".into(),
        ResKind::RawPtr { mutable: false, .. } => "rawptr".into(),
        ResKind::RecVal(def) => format!("rec_val:{}", def.name),
        ResKind::RecPtr { def, role } => match role {
            ViewRole::Const => format!("rec_const:{}", def.name),
            ViewRole::Mut => format!("rec_mut:{}", def.name),
            ViewRole::Out => format!("rec_out:{}", def.name),
        },
        ResKind::TypedSlice { elem, role } => {
            let pfx = match role {
                ViewRole::Const => "slice_const",
                ViewRole::Mut => "slice_mut",
                ViewRole::Out => "slice_out",
            };
            format!("{pfx}:{}", slice_elem_wire(elem))
        }
        _ => "i32".into(),
    }
}

fn res_out_wire(o: &ResOut) -> String {
    match o {
        ResOut::I32 => "i32".into(),
        ResOut::U32 => "u32".into(),
        ResOut::Bool => "bool".into(),
        ResOut::I64 | ResOut::Handle { .. } | ResOut::TypedHandle(_) => "i64".into(),
        ResOut::U64 => "u64".into(),
        ResOut::F32 => "f32".into(),
        ResOut::F64 => "f64".into(),
        ResOut::Char => "char".into(),
        ResOut::Void => "void".into(),
        ResOut::OwnedStr => "owned_str".into(),
        ResOut::OwnedBytes => "owned_bytes".into(),
        ResOut::RecVal(def) => format!("rec_val:{}", def.name),
        ResOut::CEnum(_) => "i32".into(),
    }
}

/// Serialize a verified `CheckedModule` into canonical `AA2R_HIR\t1` wire format
/// accepted by the pure-Auto `aa2c` binary.
pub fn serialize_checked_to_aa2c_hir(
    checked: &CheckedModule,
    pkg_name: &str,
) -> Result<String, String> {
    let m = checked
        .bundle()
        .modules
        .first()
        .ok_or_else(|| "checked bundle has no modules".to_string())?;
    let base_type_count = m.types.len();

    let mut builtin_map: BTreeMap<u8, usize> = BTreeMap::new();
    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let builtin_tag = |b: BuiltinType| -> u8 {
        match b {
            BuiltinType::I8 => 1,
            BuiltinType::U8 => 2,
            BuiltinType::I32 => 3,
            BuiltinType::U32 => 4,
            BuiltinType::I64 => 5,
            BuiltinType::U64 => 6,
            BuiltinType::F32 => 7,
            BuiltinType::F64 => 8,
            BuiltinType::Bool => 9,
            BuiltinType::Char => 10,
            BuiltinType::Unit => 11,
            BuiltinType::StrSlice => 12,
            BuiltinType::StrOwned => 13,
        }
    };
    let mut ensure_builtin = |b: BuiltinType| -> usize {
        for (i, td) in m.types.iter().enumerate() {
            let matched = matches!(
                (&td.kind, b),
                (TypeKind::I8, BuiltinType::I8)
                    | (TypeKind::U8, BuiltinType::U8)
                    | (TypeKind::I32, BuiltinType::I32)
                    | (TypeKind::U32, BuiltinType::U32)
                    | (TypeKind::I64, BuiltinType::I64)
                    | (TypeKind::U64, BuiltinType::U64)
                    | (TypeKind::F32, BuiltinType::F32)
                    | (TypeKind::F64, BuiltinType::F64)
                    | (TypeKind::Bool, BuiltinType::Bool)
                    | (TypeKind::Char, BuiltinType::Char)
                    | (TypeKind::Str, BuiltinType::StrSlice)
                    | (TypeKind::StrOwned, BuiltinType::StrOwned)
            );
            if matched {
                return i;
            }
        }
        let tag = builtin_tag(b);
        if let Some(&id) = builtin_map.get(&tag) {
            return id;
        }
        let id = base_type_count + extra_builtins.len();
        extra_builtins.push(b);
        builtin_map.insert(tag, id);
        id
    };

    for td in &m.types {
        match &td.kind {
            TypeKind::Function(sig) | TypeKind::Closure(sig) => {
                for p in &sig.params {
                    if let TypeUse::Builtin(b) = *p {
                        ensure_builtin(b);
                    }
                }
                if let TypeUse::Builtin(b) = sig.result {
                    ensure_builtin(b);
                }
            }
            TypeKind::Record(r) => {
                for f in &r.fields {
                    if let TypeUse::Builtin(b) = f.ty {
                        ensure_builtin(b);
                    }
                }
            }
            TypeKind::Variant { arms, .. } => {
                for a in arms {
                    if let Some(TypeUse::Builtin(b)) = a.payload {
                        ensure_builtin(b);
                    }
                }
            }
            TypeKind::List { elem } => {
                if let TypeUse::Builtin(b) = *elem {
                    ensure_builtin(b);
                }
            }
            _ => {}
        }
    }
    for body in &m.bodies {
        for loc in &body.locals {
            if let TypeUse::Builtin(b) = loc.ty {
                ensure_builtin(b);
            }
        }
        for p in &body.places {
            if let TypeUse::Builtin(b) = p.ty {
                ensure_builtin(b);
            }
        }
        for ex in &body.exprs {
            if let TypeUse::Builtin(b) = ex.ty {
                ensure_builtin(b);
            }
        }
    }

    let resolve_ty = |t: TypeUse| -> usize {
        match t {
            TypeUse::Ref(d) => d.0 as usize,
            TypeUse::Builtin(b) => {
                for (i, td) in m.types.iter().enumerate() {
                    let matched = matches!(
                        (&td.kind, b),
                        (TypeKind::I8, BuiltinType::I8)
                            | (TypeKind::U8, BuiltinType::U8)
                            | (TypeKind::I32, BuiltinType::I32)
                            | (TypeKind::U32, BuiltinType::U32)
                            | (TypeKind::I64, BuiltinType::I64)
                            | (TypeKind::U64, BuiltinType::U64)
                            | (TypeKind::F32, BuiltinType::F32)
                            | (TypeKind::F64, BuiltinType::F64)
                            | (TypeKind::Bool, BuiltinType::Bool)
                            | (TypeKind::Char, BuiltinType::Char)
                            | (TypeKind::Str, BuiltinType::StrSlice)
                            | (TypeKind::StrOwned, BuiltinType::StrOwned)
                    );
                    if matched {
                        return i;
                    }
                }
                builtin_map[&builtin_tag(b)]
            }
        }
    };

    let is_bool_ty = |t: TypeUse| -> bool {
        matches!(t, TypeUse::Builtin(BuiltinType::Bool))
            || matches!(t, TypeUse::Ref(d) if matches!(m.types[d.0 as usize].kind, TypeKind::Bool))
    };
    let is_char_ty = |t: TypeUse| -> bool {
        matches!(t, TypeUse::Builtin(BuiltinType::Char))
            || matches!(t, TypeUse::Ref(d) if matches!(m.types[d.0 as usize].kind, TypeKind::Char))
    };

    let clean_def_name = |d: &hir::Def| -> String {
        match &d.kind {
            DefKind::Method { record, name, .. } => {
                let rname = &m.types[record.0 as usize].id_text;
                format!("{rname}_{name}")
            }
            _ => {
                let raw = d.name_for_diagnostic();
                raw.strip_prefix("sf_").unwrap_or(raw).to_string()
            }
        }
    };

    let entry_def_id: i64 = m
        .defs
        .iter()
        .enumerate()
        .find(|(_, d)| clean_def_name(d) == "main")
        .map(|(i, _)| i as i64)
        .unwrap_or(-1);

    let total_types = base_type_count + extra_builtins.len();
    let mut out = String::new();
    out.push_str("AA2R_HIR\t1\n");
    out.push_str("SCHEMA\tauto.hir.checked/1\n");
    out.push_str("STATUS\tchecked\n");
    out.push_str(&format!("PACKAGE\t{pkg_name}\n"));
    out.push_str(&format!("ENTRY\t{entry_def_id}\n"));
    out.push_str("MODULE\t0\tmain\n");

    for (tid, td) in m.types.iter().enumerate() {
        match &td.kind {
            TypeKind::I8 => out.push_str(&format!("TYPE\t{tid}\ti8\n")),
            TypeKind::U8 => out.push_str(&format!("TYPE\t{tid}\tu8\n")),
            TypeKind::I32 => out.push_str(&format!("TYPE\t{tid}\ti32\n")),
            TypeKind::U32 => out.push_str(&format!("TYPE\t{tid}\tu32\n")),
            TypeKind::I64 => out.push_str(&format!("TYPE\t{tid}\ti64\n")),
            TypeKind::U64 => out.push_str(&format!("TYPE\t{tid}\tu64\n")),
            TypeKind::F32 => out.push_str(&format!("TYPE\t{tid}\tf32\n")),
            TypeKind::F64 => out.push_str(&format!("TYPE\t{tid}\tf64\n")),
            TypeKind::Bool => out.push_str(&format!("TYPE\t{tid}\tbool\n")),
            TypeKind::Char => out.push_str(&format!("TYPE\t{tid}\tchar\n")),
            TypeKind::Str => out.push_str(&format!("TYPE\t{tid}\tstr\n")),
            TypeKind::StrOwned => out.push_str(&format!("TYPE\t{tid}\tStr\n")),
            TypeKind::List { elem } => {
                out.push_str(&format!("TYPE\t{tid}\tlist\t{}\n", resolve_ty(*elem)));
            }
            TypeKind::Record(r) => {
                out.push_str(&format!(
                    "TYPE\t{tid}\trecord\t0\t{}\t{}\n",
                    td.id_text,
                    r.fields.len()
                ));
                for (fi, f) in r.fields.iter().enumerate() {
                    out.push_str(&format!("FIELD\t{fi}\t{}\t{}\n", f.name, resolve_ty(f.ty)));
                }
            }
            TypeKind::Variant { arms, .. } => {
                let vk = if td.id_text.starts_with("Option") {
                    "option"
                } else if td.id_text.starts_with("Result") {
                    "result"
                } else {
                    "enum"
                };
                out.push_str(&format!(
                    "TYPE\t{tid}\tvariant\t0\t{}\t{vk}\t{}\n",
                    td.id_text,
                    arms.len()
                ));
                for (ai, a) in arms.iter().enumerate() {
                    let pt: i64 = match a.payload {
                        Some(p) => resolve_ty(p) as i64,
                        None => -1,
                    };
                    out.push_str(&format!("ARM\t{ai}\t{}\t{pt}\n", a.name));
                }
            }
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
            }
            TypeKind::Closure(sig) => {
                let rtid = resolve_ty(sig.result);
                let pcsv = if sig.params.is_empty() {
                    "-".to_string()
                } else {
                    sig.params
                        .iter()
                        .map(|p| resolve_ty(*p).to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                out.push_str(&format!(
                    "TYPE\t{tid}\tclosure\t{}\t{rtid}\t{pcsv}\n",
                    sig.params.len()
                ));
            }
            other => {
                return Err(format!("unsupported TypeKind for AA2C bridge: {other:?}"));
            }
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
    }

    let mut ffi_id = 0usize;
    for (did, d) in m.defs.iter().enumerate() {
        let fn_tid = d
            .kind
            .fn_type()
            .ok_or_else(|| format!("def {did} missing fn type"))?
            .0 as usize;
        let ret_tid = match &m.types[fn_tid].kind {
            TypeKind::Function(sig) => resolve_ty(sig.result),
            other => return Err(format!("def fn_type not Function: {other:?}")),
        };
        match &d.kind {
            DefKind::Function { body, .. } | DefKind::Method { body, .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tfn\t0\t{}\t{fn_tid}\t{ret_tid}\t{}\n",
                    clean_def_name(d),
                    body.0
                ));
            }
            DefKind::Intrinsic { symbol, .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tintrinsic\t0\t{symbol}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
            DefKind::Foreign { declaration, .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tforeign\t0\t{}\t{fn_tid}\t{ret_tid}\t-1\n",
                    declaration.name
                ));
                let (rspec, pcsv) = if let Some(res) = declaration.resource() {
                    let p = if res.params.is_empty() {
                        "-".to_string()
                    } else {
                        res.params
                            .iter()
                            .map(res_param_wire)
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    let r = if res.async_completion {
                        let lane = match &res.form {
                            ResourceForm::Pure { ret } => res_out_wire(ret),
                            ResourceForm::Fallible { out: Some(o), .. } => res_out_wire(o),
                            ResourceForm::Fallible { out: None, .. } => "void".into(),
                        };
                        if let Some(ctx) = &declaration.context_symbol {
                            format!("async_ctx:{ctx}:{lane}")
                        } else {
                            format!("async:{lane}")
                        }
                    } else {
                        match &res.form {
                            ResourceForm::Pure { ret } => {
                                let lane = res_out_wire(ret);
                                if let Some(ctx) = &declaration.context_symbol {
                                    format!("pure_ctx:{ctx}:{lane}")
                                } else {
                                    format!("pure:{lane}")
                                }
                            }
                            ResourceForm::Fallible { out: Some(o), .. } => {
                                let lane = res_out_wire(o);
                                if let Some(ctx) = &declaration.context_symbol {
                                    format!("fallible_ctx:{ctx}:{lane}")
                                } else {
                                    format!("fallible:{lane}")
                                }
                            }
                            ResourceForm::Fallible { out: None, .. } => {
                                if let Some(ctx) = &declaration.context_symbol {
                                    format!("fallible_ctx:{ctx}:void")
                                } else {
                                    "fallible:void".into()
                                }
                            }
                        }
                    };
                    (r, p)
                } else {
                    let lane_s = |k: LaneKind| match k {
                        LaneKind::Bool => "bool",
                        LaneKind::I32 => "i32",
                        LaneKind::U32 => "u32",
                        LaneKind::I64 => "i64",
                        LaneKind::U64 => "u64",
                        LaneKind::F64 => "f64",
                        LaneKind::Char => "char",
                    };
                    let p = if declaration.params().is_empty() {
                        "-".to_string()
                    } else {
                        declaration
                            .params()
                            .iter()
                            .map(|k| lane_s(*k))
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    let rl = lane_s(declaration.result());
                    let is_f = matches!(declaration.function.form, FnForm::Fallible { .. });
                    let r = match (is_f, &declaration.context_symbol) {
                        (true, Some(c)) => format!("fallible_ctx:{c}:{rl}"),
                        (true, None) => format!("fallible:{rl}"),
                        (false, Some(c)) => format!("pure_ctx:{c}:{rl}"),
                        (false, None) => format!("pure:{rl}"),
                    };
                    (r, p)
                };
                out.push_str(&format!(
                    "FFI_FN\t{ffi_id}\t0\t{}\t{}\t{rspec}\t{pcsv}\n",
                    declaration.name, declaration.function.symbol
                ));
                ffi_id += 1;
            }
        }
    }

    for (bid, body) in m.bodies.iter().enumerate() {
        out.push_str(&format!(
            "BODY\t{bid}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            body.owner.0,
            body.entry.0,
            body.locals.len(),
            body.places.len(),
            body.exprs.len(),
            body.blocks.len(),
            body.loops.len(),
        ));
        for (lid, loc) in body.locals.iter().enumerate() {
            let ltid = resolve_ty(loc.ty);
            let role = match loc.role {
                LocalRole::Param => "param",
                LocalRole::Binding => "binding",
                LocalRole::Capture => "capture",
            };
            let pidx: i64 = loc.index.map(|x| x as i64).unwrap_or(-1);
            let mut flags = if loc.mutable { 1 } else { 0 };
            if loc.role == LocalRole::Param {
                match loc.param_mode {
                    ParamMode::MutBorrow => flags |= 2,
                    ParamMode::View => flags |= 4,
                    _ => {}
                }
            }
            let lname = if loc.name.is_empty() {
                format!("tmp_{lid}")
            } else {
                loc.name.clone()
            };
            out.push_str(&format!(
                "LOCAL\t{lid}\t{ltid}\t{role}\t{pidx}\t{flags}\t{lname}\n"
            ));
        }
        for (pid, pl) in body.places.iter().enumerate() {
            let ptid = resolve_ty(pl.ty);
            let pmut = match pl.access {
                hir::Access::Mutable => 1,
                hir::Access::ReadOnly => 0,
            };
            let path_s = match &pl.kind {
                PlaceKind::Local => "-".to_string(),
                PlaceKind::FieldPath(fs) => fs
                    .iter()
                    .map(|f| f.0.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            };
            out.push_str(&format!(
                "PLACE\t{pid}\t{}\t{ptid}\t{pmut}\t{path_s}\n",
                pl.local.0
            ));
        }
        for (eid, ex) in body.exprs.iter().enumerate() {
            let etid = resolve_ty(ex.ty);
            let (op, a1, a2, a3, pay): (&str, i64, i64, i64, String) = match &ex.kind {
                ExprKind::Constant { value } => {
                    if is_bool_ty(ex.ty) {
                        ("const_bool", i64::from(*value), 0, 0, "-".into())
                    } else if is_char_ty(ex.ty) {
                        ("const_char", i64::from(*value as u32), 0, 0, "-".into())
                    } else {
                        ("const_i32", i64::from(*value), 0, 0, "-".into())
                    }
                }
                ExprKind::NumericConst { bits, .. } => ("const_num", 0, 0, 0, format!("{bits}")),
                ExprKind::Unit => ("const_unit", 0, 0, 0, "-".into()),
                ExprKind::StrLit { value } => ("str_lit", 0, 0, 0, escape_hir_str(value)),
                ExprKind::ReadLocal { local } => {
                    ("read_local", i64::from(local.0), 0, 0, "-".into())
                }
                ExprKind::Binary { op, lhs, rhs, .. } => {
                    let op_s = match op {
                        BinOp::Num { op, ty } => hir::num_op_atom(*op, *ty),
                        other => other.as_str().to_string(),
                    };
                    let ovf = if op.has_overflow_field() { 1 } else { 0 };
                    ("binary", i64::from(lhs.0), i64::from(rhs.0), ovf, op_s)
                }
                ExprKind::Unary { op, operand } => {
                    ("unary", i64::from(operand.0), 0, 0, op.atom_word())
                }
                ExprKind::Logical { op, lhs, rhs } => (
                    "logical",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    op.as_str().to_string(),
                ),
                ExprKind::Cast { operand, .. } => ("cast", i64::from(operand.0), 0, 0, "-".into()),
                ExprKind::Call {
                    callee,
                    eval_args,
                    bindings,
                } => {
                    let payload = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        let ea = eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",");
                        let bi = if bindings.is_empty() {
                            (0..eval_args.len())
                                .map(|i| format!("{i}:{i}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        } else {
                            bindings
                                .iter()
                                .map(|b| format!("{}:{}", b.param, b.arg))
                                .collect::<Vec<_>>()
                                .join(",")
                        };
                        format!("{ea}|{bi}")
                    };
                    ("call", i64::from(callee.0), eval_args.len() as i64, 0, payload)
                }
                ExprKind::CreateClosure { callee, captures } => {
                    let caps = if captures.is_empty() {
                        "-".to_string()
                    } else {
                        captures
                            .iter()
                            .map(|e| e.local.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    ("create_closure", i64::from(callee.0), captures.len() as i64, 0, caps)
                }
                ExprKind::CallClosure { callee, eval_args } => {
                    let args = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    ("call_closure", i64::from(callee.0), eval_args.len() as i64, 0, args)
                }
                ExprKind::TextLen { operand } => ("text_len", i64::from(operand.0), 0, 0, "-".into()),
                ExprKind::TextLenBytes { operand } => {
                    ("text_len_bytes", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextCharAt { operand, index } => {
                    ("text_char_at", i64::from(operand.0), i64::from(index.0), 0, "-".into())
                }
                ExprKind::TextSlice {
                    operand,
                    start,
                    end,
                } => (
                    "text_slice",
                    i64::from(operand.0),
                    i64::from(start.0),
                    i64::from(end.0),
                    "-".into(),
                ),
                ExprKind::TextConcat { lhs, rhs } => {
                    ("text_concat", i64::from(lhs.0), i64::from(rhs.0), 0, "-".into())
                }
                ExprKind::TextClone { operand } => {
                    ("text_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextToOwned { operand } => {
                    ("text_to_owned", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextToBorrowed { operand } => {
                    ("text_to_borrowed", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextDisplay { operand } => {
                    ("text_display", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextFromChar { operand } => {
                    ("text_from_char", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::CharToCodepoint { operand } => {
                    ("char_to_cp", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::CharFromCodepoint { operand } => {
                    ("char_from_cp", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::RecordCtor {
                    record,
                    eval_args,
                    bindings,
                } => {
                    let payload = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        let ea = eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",");
                        let bi = if bindings.is_empty() {
                            (0..eval_args.len())
                                .map(|i| format!("{i}:{i}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        } else {
                            bindings
                                .iter()
                                .map(|b| format!("{}:{}", b.field, b.arg))
                                .collect::<Vec<_>>()
                                .join(",")
                        };
                        format!("{ea}|{bi}")
                    };
                    ("record_ctor", i64::from(record.0), eval_args.len() as i64, 0, payload)
                }
                ExprKind::FieldGet { base, path } => {
                    let p = path.iter().map(|f| f.0.to_string()).collect::<Vec<_>>().join(",");
                    ("field_get", i64::from(base.0), 0, 0, p)
                }
                ExprKind::BorrowView { base } => {
                    ("borrow_view", i64::from(base.0), 0, 0, "-".into())
                }
                ExprKind::BorrowMut { local } => {
                    ("borrow_mut", i64::from(local.0), 0, 0, "-".into())
                }
                ExprKind::RecordClone { record, base } => {
                    ("record_clone", i64::from(record.0), i64::from(base.0), 0, "-".into())
                }
                ExprKind::OwnedClone { operand } => {
                    ("owned_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::Move { inner } => ("move", i64::from(inner.0), 0, 0, "-".into()),
                ExprKind::ListNew { list } => ("list_new", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListLen { list } => ("list_len", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListPush { list, value } => {
                    ("list_push", i64::from(list.0), i64::from(value.0), 0, "-".into())
                }
                ExprKind::ListGet { list, index } => {
                    ("list_get", i64::from(list.0), i64::from(index.0), 0, "-".into())
                }
                ExprKind::ListSet { list, index, value } => (
                    "list_set",
                    i64::from(list.0),
                    i64::from(index.0),
                    i64::from(value.0),
                    "-".into(),
                ),
                ExprKind::ListRemove { list, index } => {
                    ("list_remove", i64::from(list.0), i64::from(index.0), 0, "-".into())
                }
                ExprKind::ListInsert { list, index, value } => (
                    "list_insert",
                    i64::from(list.0),
                    i64::from(index.0),
                    i64::from(value.0),
                    "-".into(),
                ),
                ExprKind::ListClear { list } => {
                    ("list_clear", i64::from(list.0), 0, 0, "-".into())
                }
                ExprKind::VariantCtor {
                    variant,
                    disc,
                    payload,
                } => {
                    let p = payload.map(|x| i64::from(x.0)).unwrap_or(-1);
                    ("variant_ctor", i64::from(variant.0), i64::from(*disc), p, "-".into())
                }
                ExprKind::VariantGuardTest { root, disc } => {
                    ("variant_guard", i64::from(root.0), i64::from(*disc), 0, "-".into())
                }
                ExprKind::VariantProject { root, disc } => {
                    ("variant_project", i64::from(root.0), i64::from(*disc), 0, "-".into())
                }
                other => {
                    return Err(format!("unsupported ExprKind for AA2C bridge: {other:?}"));
                }
            };
            out.push_str(&format!(
                "EXPR\t{eid}\t{etid}\t{op}\t{a1}\t{a2}\t{a3}\t{pay}\n"
            ));
        }
        for (blkid, blk) in body.blocks.iter().enumerate() {
            out.push_str(&format!("BLOCK\t{blkid}\t{}\n", blk.stmts.len()));
            for stmt in &blk.stmts {
                match stmt {
                    Stmt::Let { local, value } => {
                        out.push_str(&format!("STMT\tlet\t{}\t{}\t0\n", local.0, value.0));
                    }
                    Stmt::Assign { place, value } => {
                        out.push_str(&format!("STMT\tassign\t{}\t{}\t0\n", place.0, value.0));
                    }
                    Stmt::Eval { value } => {
                        out.push_str(&format!("STMT\teval\t{}\t0\t0\n", value.0));
                    }
                    Stmt::Return { value } => {
                        out.push_str(&format!("STMT\treturn\t{}\t0\t0\n", value.0));
                    }
                    Stmt::If { cond, then, els } => {
                        let eb = els.map(|b| b.0 as i64).unwrap_or(-1);
                        out.push_str(&format!("STMT\tif\t{}\t{}\t{eb}\n", cond.0, then.0));
                    }
                    Stmt::Loop { id, body, .. } => {
                        out.push_str(&format!("STMT\tloop\t{}\t{}\t0\n", id.0, body.0));
                    }
                    Stmt::Break { target } => {
                        out.push_str(&format!("STMT\tbreak\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Continue { target } => {
                        out.push_str(&format!("STMT\tcontinue\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Drop { local } => {
                        out.push_str(&format!("STMT\tdrop\t{}\t0\t0\n", local.0));
                    }
                    Stmt::Fail { value } => {
                        out.push_str(&format!("STMT\tfail\t{}\t0\t0\n", value.0));
                    }
                }
            }
        }
    }
    out.push_str(&format!("END\t{}\t{total_types}\n", m.defs.len()));
    Ok(out)
}

/// Emit a C11 fileset directly through the pure-Auto `aa2c` binary.
pub fn emit_fileset_via_aa2c(
    checked: &CheckedModule,
    pkg_name: &str,
    mode: Aa2cEmitMode,
    out_dir: &Path,
) -> Result<Aa2cEmitReport, String> {
    let bin = resolve_aa2c_binary()?;
    let hir = serialize_checked_to_aa2c_hir(checked, pkg_name)?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let parent = out_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(env::temp_dir);
    fs::create_dir_all(&parent).map_err(|e| format!("create parent dir failed: {e}"))?;
    let hir_path = parent.join(format!(".aa2c_bridge_{}_{id}.hir", std::process::id()));
    fs::write(&hir_path, &hir).map_err(|e| format!("write temp hir failed: {e}"))?;
    let output = Command::new(&bin)
        .args([
            mode.cli_subcommand(),
            hir_path.to_str().ok_or("non-utf8 hir path")?,
            out_dir.to_str().ok_or("non-utf8 out_dir")?,
        ])
        .output()
        .map_err(|e| format!("spawn aa2c failed: {e}"))?;
    let _ = fs::remove_file(&hir_path);
    if !output.status.success() {
        return Err(format!(
            "aa2c {} failed: {}",
            mode.cli_subcommand(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(Aa2cEmitReport {
        binary: bin,
        mode,
        out_dir: out_dir.to_path_buf(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
    })
}

/// Unified opt-in backend switcher (`Ra2c` default vs `Aa2c` pure-Auto).
pub fn emit_c_fileset_with_backend(
    backend: CBackendKind,
    checked: &CheckedModule,
    family: Family,
    pkg_name: &str,
    input_hash: &str,
    out_dir: &Path,
) -> Result<(), String> {
    match backend {
        CBackendKind::Aa2c => {
            let _ = emit_fileset_via_aa2c(checked, pkg_name, Aa2cEmitMode::Exe, out_dir)?;
            Ok(())
        }
        CBackendKind::Ra2c => {
            let view = SemanticView::from_checked(checked)
                .map_err(|e| format!("RA2C SemanticView failed: {e:?}"))?;
            let fns: Vec<&_> = view.functions().iter().collect();
            let frags = crate::CTargetProvider
                .produce_fragments(&view, &fns, family)
                .map_err(|e| format!("RA2C produce_fragments failed: {e:?}"))?;
            let rt_src = crate::CTargetProvider
                .runtime_source(&view, family)
                .map_err(|e| format!("RA2C runtime_source failed: {e:?}"))?;
            let frag_texts: Vec<FragmentText<'_>> = fns
                .iter()
                .zip(frags.iter())
                .map(|(f, text)| FragmentText {
                    def_index: f.def_index,
                    source_name: f.source_name,
                    sem_fp: "ace-a2x-c-bridge",
                    text: text.as_str(),
                })
                .collect();
            let fs_plan = crate::CTargetProvider
                .assemble_fileset(FilesetRequest {
                    view: Some(&view),
                    fragments: &frag_texts,
                    origins: None,
                    runtime: &rt_src,
                    prelude_seed: None,
                    source_sha256: None,
                    input_hash,
                    entry: "main",
                    family,
                })
                .map_err(|e| format!("RA2C assemble_fileset failed: {e:?}"))?;
            fs::create_dir_all(out_dir).map_err(|e| format!("mkdir out_dir failed: {e}"))?;
            for (rel, content) in &fs_plan.files {
                let dest = out_dir.join(rel);
                if let Some(p) = dest.parent() {
                    fs::create_dir_all(p).map_err(|e| format!("mkdir failed: {e}"))?;
                }
                fs::write(&dest, content).map_err(|e| format!("write {rel} failed: {e}"))?;
            }
            fs::write(out_dir.join("manifest.json"), &fs_plan.manifest)
                .map_err(|e| format!("write manifest.json failed: {e}"))?;
            Ok(())
        }
    }
}
