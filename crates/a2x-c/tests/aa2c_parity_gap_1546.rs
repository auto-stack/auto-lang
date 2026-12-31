//! PLAN-1546 (`AA2C-06`): Pure-Auto AA2C Full Language & Budget/Cancel Runtime Parity
//! against Rust RA2C (`ace-a2x-c::CTargetProvider`, `Family::Collections`):
//!   1. Non-capturing closures (`CreateClosure` empty captures, `CallClosure`) + fail-closed
//!      rejection of capturing closures.
//!   2. `Stmt::Fail` (`A2X_TRAP_LANG_ERROR` / `"LangError"`) with full LIFO local + temp cleanup
//!      and zero-leak ledger audit (`A2X_RT_EVENTS=1`).
//!   3. Full-width checked numeric runtime (`i8`, `u8`, `i32`, `u32`, `i64`, `u64`, `f32`, `f64`)
//!      arithmetic, bitwise, shifts, overflow/div0/invalid-shift traps, and checked casts.
//!   4. Budget exhaustion (`A2X_RT_BUDGET`) and cooperative cancellation (`A2X_RT_CANCEL=1`) on
//!      loop back-edges & `continue`, with zero-leak cleanup on both `emit` and `emit-opt`.

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::source::compile_language_source;
use ace_core::verify::CheckedModule;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1546/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto Phase 6 aa2c binary not found at {}",
        default_pb.display()
    );
    default_pb
}

struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1546/run/p6_{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

fn serialize_full_hir(checked: &CheckedModule, pkg_name: &str) -> String {
    let m = &checked.bundle().modules[0];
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

    let entry_def_id = m
        .defs
        .iter()
        .enumerate()
        .find(|(_, d)| clean_def_name(d) == "main")
        .map(|(i, _)| i)
        .expect("main def missing");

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
            other => panic!("unexpected TypeKind in Phase 6: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
    }

    for (did, d) in m.defs.iter().enumerate() {
        let fn_tid = d.kind.fn_type().expect("fn type").0 as usize;
        let ret_tid = match &m.types[fn_tid].kind {
            TypeKind::Function(sig) => resolve_ty(sig.result),
            other => panic!("def fn_type not Function: {other:?}"),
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
                ExprKind::NumericConst { bits, .. } => {
                    ("const_num", 0, 0, 0, format!("{bits}"))
                }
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
                ExprKind::Cast { operand, .. } => {
                    ("cast", i64::from(operand.0), 0, 0, "-".into())
                }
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
                    (
                        "create_closure",
                        i64::from(callee.0),
                        captures.len() as i64,
                        0,
                        caps,
                    )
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
                    (
                        "call_closure",
                        i64::from(callee.0),
                        eval_args.len() as i64,
                        0,
                        args,
                    )
                }
                ExprKind::TextLen { operand } => {
                    ("text_len", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextLenBytes { operand } => {
                    ("text_len_bytes", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextCharAt { operand, index } => (
                    "text_char_at",
                    i64::from(operand.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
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
                ExprKind::TextConcat { lhs, rhs } => (
                    "text_concat",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    "-".into(),
                ),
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
                    (
                        "record_ctor",
                        i64::from(record.0),
                        eval_args.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::FieldGet { base, path } => {
                    let p = path
                        .iter()
                        .map(|f| f.0.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    ("field_get", i64::from(base.0), 0, 0, p)
                }
                ExprKind::BorrowView { base } => {
                    ("borrow_view", i64::from(base.0), 0, 0, "-".into())
                }
                ExprKind::BorrowMut { local } => {
                    ("borrow_mut", i64::from(local.0), 0, 0, "-".into())
                }
                ExprKind::RecordClone { record, base } => (
                    "record_clone",
                    i64::from(record.0),
                    i64::from(base.0),
                    0,
                    "-".into(),
                ),
                ExprKind::OwnedClone { operand } => {
                    ("owned_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::Move { inner } => ("move", i64::from(inner.0), 0, 0, "-".into()),
                ExprKind::ListNew { list } => ("list_new", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListLen { list } => ("list_len", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListPush { list, value } => (
                    "list_push",
                    i64::from(list.0),
                    i64::from(value.0),
                    0,
                    "-".into(),
                ),
                ExprKind::ListGet { list, index } => (
                    "list_get",
                    i64::from(list.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
                ExprKind::ListSet { list, index, value } => (
                    "list_set",
                    i64::from(list.0),
                    i64::from(index.0),
                    i64::from(value.0),
                    "-".into(),
                ),
                ExprKind::ListRemove { list, index } => (
                    "list_remove",
                    i64::from(list.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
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
                    (
                        "variant_ctor",
                        i64::from(variant.0),
                        i64::from(*disc),
                        p,
                        "-".into(),
                    )
                }
                ExprKind::VariantGuardTest { root, disc } => (
                    "variant_guard",
                    i64::from(root.0),
                    i64::from(*disc),
                    0,
                    "-".into(),
                ),
                ExprKind::VariantProject { root, disc } => (
                    "variant_project",
                    i64::from(root.0),
                    i64::from(*disc),
                    0,
                    "-".into(),
                ),
                other => panic!("unexpected ExprKind in Phase 6: {other:?}"),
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
    out
}

fn compile_c(dir: &Path, strict_werror: bool, label: &str) -> PathBuf {
    let exe = dir.join("prog");
    let mut cmd = Command::new("gcc");
    cmd.args(["-std=c11", "-O2", "-Wall", "-Wextra"]);
    if strict_werror {
        cmd.arg("-Werror");
    }
    let out = cmd
        .arg(dir.join("main.c"))
        .arg(dir.join("generated.c"))
        .arg("-o")
        .arg(&exe)
        .arg("-lm")
        .output()
        .expect("invoke gcc");
    assert!(
        out.status.success(),
        "[{label}] gcc failed:\nstdout:\n{}\nstderr:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
    exe
}

fn run_exe(exe: &Path, envs: &[(&str, &str)], label: &str) -> (String, String) {
    let mut cmd = Command::new(exe);
    cmd.env_remove("A2X_RT_FAULT_ALLOC")
        .env_remove("A2X_RT_EVENTS")
        .env_remove("A2X_RT_BUDGET")
        .env_remove("A2X_RT_CANCEL");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("run compiled binary");
    assert!(
        out.status.success(),
        "[{label}] non-zero exit {:?}\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn emit_ra2c(checked: &CheckedModule, input_hash: &str, dir: &Path) {
    let linux_main_coll = "// Linux host wrapper for RA2C collections\n#include <inttypes.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"a2x_c_coll_runtime.h\"\na2x_result fn_main(void);\nint main(void) {\n    a2x_result r = fn_main();\n    if (r.trap == A2X_TRAP_NONE) printf(\"value:%\" PRId32 \"\\n\", r.value);\n    else printf(\"trap:%s\\n\", a2x_trap_name(r.trap));\n    return 0;\n}\n";
    let view = SemanticView::from_checked(checked).expect("RA2C SemanticView");
    let fns: Vec<&_> = view.functions().iter().collect();
    let frags = ace_a2x_c::CTargetProvider
        .produce_fragments(&view, &fns, Family::Collections)
        .expect("RA2C produce_fragments");
    let rt_src = ace_a2x_c::CTargetProvider
        .runtime_source(&view, Family::Collections)
        .expect("RA2C runtime_source");
    let frag_texts: Vec<FragmentText<'_>> = fns
        .iter()
        .zip(frags.iter())
        .map(|(f, text)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: "aa2c-06-parity",
            text: text.as_str(),
        })
        .collect();
    let ra_fs = ace_a2x_c::CTargetProvider
        .assemble_fileset(FilesetRequest {
            view: Some(&view),
            fragments: &frag_texts,
            origins: None,
            runtime: &rt_src,
            prelude_seed: None,
            source_sha256: None,
            input_hash,
            entry: "main",
            family: Family::Collections,
        })
        .expect("RA2C assemble_fileset");
    for (rel, content) in &ra_fs.files {
        let dest = dir.join(rel);
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p).unwrap();
        }
        if rel == "main.c" {
            fs::write(&dest, linux_main_coll).unwrap();
        } else {
            fs::write(&dest, content).unwrap();
        }
    }
}

fn emit_aa2c(hir_path: &Path, dir: &Path, opt: bool, label: &str) {
    let cmd = if opt { "emit-opt" } else { "emit" };
    let out = Command::new(aa2c_bin())
        .args([cmd, hir_path.to_str().unwrap(), dir.to_str().unwrap()])
        .output()
        .expect("invoke aa2c");
    assert!(
        out.status.success(),
        "[{label}] aa2c {cmd} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn count_rt_events(stderr: &str) -> (usize, usize) {
    let mut allocs = 0usize;
    let mut frees = 0usize;
    for line in stderr.lines() {
        if line.starts_with("rt:alloc:") {
            allocs += 1;
        } else if line.starts_with("rt:free:") {
            frees += 1;
        }
    }
    (allocs, frees)
}

fn assert_parity_case(name: &str, src: &str, expected_stdout: &str) {
    let compiled = compile_language_source(src, name, &[])
        .unwrap_or_else(|e| panic!("[{name}] compile_language_source failed: {e:?}"));
    let hir = serialize_full_hir(&compiled.checked, name);
    let scratch = ScratchDir::new(name);
    let hir_path = scratch.path().join("input.hir");
    fs::write(&hir_path, &hir).unwrap();

    let ra_dir = scratch.path().join("ra2c");
    let aa_std_dir = scratch.path().join("aa2c_std");
    let aa_opt_dir = scratch.path().join("aa2c_opt");
    fs::create_dir_all(&ra_dir).unwrap();

    emit_ra2c(&compiled.checked, &compiled.input_hash, &ra_dir);
    emit_aa2c(&hir_path, &aa_std_dir, false, name);
    emit_aa2c(&hir_path, &aa_opt_dir, true, name);

    let ra_exe = compile_c(&ra_dir, false, &format!("ra2c/{name}"));
    let aa_std_exe = compile_c(&aa_std_dir, true, &format!("aa2c-std/{name}"));
    let aa_opt_exe = compile_c(&aa_opt_dir, true, &format!("aa2c-opt/{name}"));

    let (ra_out, ra_err) = run_exe(&ra_exe, &[], &format!("ra2c/{name}"));
    let (std_out, std_err) = run_exe(&aa_std_exe, &[("A2X_RT_EVENTS", "1")], &format!("aa2c-std/{name}"));
    let (opt_out, opt_err) = run_exe(&aa_opt_exe, &[("A2X_RT_EVENTS", "1")], &format!("aa2c-opt/{name}"));

    assert_eq!(ra_out, expected_stdout, "[{name}] RA2C expected mismatch");
    assert_eq!(std_out, ra_out, "[{name}] AA2C-std stdout diverged from RA2C");
    assert_eq!(opt_out, ra_out, "[{name}] AA2C-opt stdout diverged from RA2C");

    let (sa, sf) = count_rt_events(&std_err);
    assert_eq!(sa, sf, "[{name}] AA2C-std leaked allocations: allocs={sa} frees={sf}\n{std_err}");
    let (oa, of) = count_rt_events(&opt_err);
    assert_eq!(oa, of, "[{name}] AA2C-opt leaked allocations: allocs={oa} frees={of}\n{opt_err}");
    let _ = ra_err;
}

#[test]
fn aa2c_06_full_width_checked_numeric_and_casts_parity() {
    let ver = Command::new(aa2c_bin()).arg("version").output().expect("aa2c version");
    assert!(ver.status.success());
    let ver_s = String::from_utf8_lossy(&ver.stdout);
    assert!(ver_s.starts_with("aa2c/"), "unexpected version: {ver_s}");

    let cases: &[(&str, &str, &str)] = &[
        (
            "num_i8_arith",
            r#"
fn main() int {
    let a = 40i8
    let b = 20i8
    let c = a + b
    let d = c - 10i8
    let e = d * 2i8
    let f = e / 5i8
    let g = f % 7i8
    return (e.as(i32) + f.as(i32) + g.as(i32))
}
"#,
            "value:126\n",
        ),
        (
            "num_i8_overflow",
            r#"
fn main() int {
    let a = 100i8
    let b = 50i8
    let c = a + b
    return c.as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_u8_arith_and_bit",
            r#"
fn main() int {
    let a = 200u8
    let b = 50u8
    let c = a + b
    let d = (c & 240u8) | 5u8
    let e = d ^ 15u8
    let f = 1u8.shl(4u8).shr(1u8)
    return e.as(i32) + f.as(i32)
}
"#,
            "value:258\n",
        ),
        (
            "num_u8_sub_underflow",
            r#"
fn main() int {
    let a = 5u8
    let b = 10u8
    let c = a - b
    return c.as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_u32_large_and_bit",
            r#"
fn main() int {
    let a = 3000000000u32
    let b = 1000000000u32
    let c = a + b
    let d = c.shr(28u32) & 15u32
    return d.as(i32)
}
"#,
            "value:14\n",
        ),
        (
            "num_u32_overflow",
            r#"
fn main() int {
    let a = 4000000000u32
    let b = 1000000000u32
    let c = a + b
    return (c & 1u32).as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_i64_arith_bit_shift",
            r#"
fn main() int {
    let a = 1000000000i64
    let b = a * 1000i64
    let c = b / 25000000000i64
    let d = 1i64.shl(40i64).shr(38i64) | 3i64
    return (c + d).as(i32)
}
"#,
            "value:47\n",
        ),
        (
            "num_i64_mul_overflow",
            r#"
fn main() int {
    let a = 1000000000000i64
    let b = 1000000000000i64
    let c = a * b
    return (c & 1i64).as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_i64_bad_shift",
            r#"
fn main() int {
    let a = 1i64
    let b = a.shl(64i64)
    return b.as(i32)
}
"#,
            "trap:InvalidScalar\n",
        ),
        (
            "num_u64_arith_and_overflow",
            r#"
fn main() int {
    let a = 1u64.shl(40u64)
    let b = a + 7u64
    let c = (b - a) * 6u64
    return c.as(i32)
}
"#,
            "value:42\n",
        ),
        (
            "num_u64_mul_overflow",
            r#"
fn main() int {
    let a = 1u64.shl(40u64)
    let b = a * a
    return (b & 1u64).as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_f64_arith_rem_cast",
            r#"
fn main() int {
    let a = 10.5f64
    let b = 2.0f64
    let c = (a * b) + 1.0f64
    let d = c - 0.5f64
    let e = d % 10.0f64
    return (d.as(i32) * 10) + e.as(i32)
}
"#,
            "value:211\n",
        ),
        (
            "num_f64_div_zero",
            r#"
fn main() int {
    let a = 5.0f64
    let b = 0.0f64
    let c = a / b
    return c.as(i32)
}
"#,
            "trap:DivByZero\n",
        ),
        (
            "num_cast_narrow_overflow",
            r#"
fn main() int {
    let a = 300i64
    let b = a.as(u8)
    return b.as(i32)
}
"#,
            "trap:Overflow\n",
        ),
        (
            "num_cast_signed_to_unsigned_neg",
            r#"
fn main() int {
    let a = -1
    let b = a.as(u32)
    return b.as(i32)
}
"#,
            "trap:Overflow\n",
        ),
    ];

    for &(name, src, expected) in cases {
        assert_parity_case(name, src, expected);
    }
}

#[test]
fn aa2c_06_stmt_fail_and_zero_leak_cleanup_parity() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "fail_direct",
            r#"
fn main() int {
    fail("boom")
}
"#,
            "trap:LangError\n",
        ),
        (
            "fail_nested_with_owned_resources",
            r#"
type BoxRec {
    label Str
    val int
}

fn inner(n int) int {
    let s = "inner_" + n.to(Str)
    var xs = List<Str>.new()
    xs.push(s.clone())
    xs.push("extra".to(Str))
    let r = BoxRec(s.move, n)
    if (r.val > 0) {
        fail("nested_err")
    }
    return xs.len()
}

fn main() int {
    let outer_s = "outer_prefix_12345".to(Str)
    var ys = List<Str>.new()
    ys.push(outer_s.move)
    let k = inner(7)
    return k + ys.len()
}
"#,
            "trap:LangError\n",
        ),
    ];

    for &(name, src, expected) in cases {
        assert_parity_case(name, src, expected);
    }
}

#[test]
fn aa2c_06_non_capturing_closures_parity_and_capture_reject() {
    // 1. Direct HOF closure cases (RA2C + AA2C-std + AA2C-opt 3-way parity)
    let ra2c_cases: &[(&str, &str, &str)] = &[
        (
            "closure_higher_order_param",
            r#"
fn apply_twice(f fn(int)int, x int) int {
    return f(f(x))
}

fn main() int {
    return apply_twice((v int) => v * 2 + 1, 5)
}
"#,
            "value:23\n",
        ),
        (
            "closure_trap_propagates_zero_leak",
            r#"
fn run_with_str(f fn(int)int, n int) int {
    let s = "alive_before_closure_trap".to(Str)
    var xs = List<Str>.new()
    xs.push(s.move)
    let r = f(n)
    return r + xs.len()
}

fn main() int {
    return run_with_str((x int) => 100 / x, 0)
}
"#,
            "trap:DivByZero\n",
        ),
    ];

    for &(name, src, expected) in ra2c_cases {
        assert_parity_case(name, src, expected);
    }

    // 2. AA2C strict-superset case: local closure binding (even where RA2C collections
    // rejects Closure in local value position, AA2C emits typed function pointer typedefs!)
    let local_cl_src = r#"
fn main() int {
    let f = (x int) => x * 3 + 1
    let g = (a int, b int) => a + b
    return g(f(4), f(5))
}
"#;
    let cl_comp = compile_language_source(local_cl_src, "closure_local_call", &[])
        .expect("compile closure_local_call");
    let cl_hir = serialize_full_hir(&cl_comp.checked, "closure_local_call");
    let cl_scratch = ScratchDir::new("closure_local_call");
    let cl_hp = cl_scratch.path().join("cl.hir");
    fs::write(&cl_hp, &cl_hir).unwrap();
    for opt in [false, true] {
        let dir = cl_scratch.path().join(if opt { "opt" } else { "std" });
        emit_aa2c(&cl_hp, &dir, opt, "closure_local_call");
        let exe = compile_c(&dir, true, "aa2c/closure_local_call");
        let (out, err) = run_exe(&exe, &[("A2X_RT_EVENTS", "1")], "aa2c/closure_local_call");
        assert_eq!(out, "value:29\n");
        let (a, f) = count_rt_events(&err);
        assert_eq!(a, f);
    }

    // Negative fail-closed test: capturing closure MUST be rejected with AA2C_REJECT:UNSUPPORTED
    // and MUST NOT create the output directory.
    let cap_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\tcap_reject
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tfn\t0\t0
TYPE\t2\tfn\t1\t0
TYPE\t3\tclosure\t1\t0\t0
DEF\t0\tfn\t0\tmain\t1\t0\t0
DEF\t1\tfn\t0\tlam\t2\t0\t1
BODY\t0\t0\t0\t1\t0\t2\t1\t0
LOCAL\t0\t0\tbinding\t-1\t0\tk
EXPR\t0\t0\tconst_i32\t7\t0\t0\t-
EXPR\t1\t3\tcreate_closure\t1\t1\t0\t0
BLOCK\t0\t2
STMT\tlet\t0\t0\t0
STMT\treturn\t0\t0\t0
BODY\t1\t1\t0\t1\t0\t1\t1\t0
LOCAL\t0\t0\tparam\t0\t0\tx
EXPR\t0\t0\tread_local\t0\t0\t0\t-
BLOCK\t0\t1
STMT\treturn\t0\t0\t0
END\t2\t4
";
    let scratch = ScratchDir::new("cap_reject");
    let hir_path = scratch.path().join("cap.hir");
    fs::write(&hir_path, cap_hir).unwrap();
    let out_dir = scratch.path().join("should_not_exist");
    let out = Command::new(aa2c_bin())
        .args(["emit", hir_path.to_str().unwrap(), out_dir.to_str().unwrap()])
        .output()
        .expect("invoke aa2c on capturing closure");
    assert!(!out.status.success(), "capturing closure must be rejected");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("AA2C_REJECT:UNSUPPORTED"),
        "expected AA2C_REJECT:UNSUPPORTED, got: {err}"
    );
    assert!(
        !out_dir.exists(),
        "fail-closed rejection must not create out-dir"
    );
}

#[test]
fn aa2c_06_budget_exhaustion_and_cancel_zero_leak_parity() {
    let loop_src = r#"
fn main() int {
    var xs = List<Str>.new()
    var i = 0
    loop {
        if i >= 50 { break }
        let s = "item_" + i.to(Str)
        xs.push(s.move)
        i = i + 1
    }
    let n = xs.len()
    return n
}
"#;
    let compiled = compile_language_source(loop_src, "budget_cancel_loop", &[]).expect("compile loop_src");
    let hir = serialize_full_hir(&compiled.checked, "budget_cancel_loop");
    let scratch = ScratchDir::new("budget_cancel_loop");
    let hir_path = scratch.path().join("loop.hir");
    fs::write(&hir_path, &hir).unwrap();

    let ra_dir = scratch.path().join("ra2c");
    let aa_std_dir = scratch.path().join("aa2c_std");
    let aa_opt_dir = scratch.path().join("aa2c_opt");
    fs::create_dir_all(&ra_dir).unwrap();

    emit_ra2c(&compiled.checked, &compiled.input_hash, &ra_dir);
    emit_aa2c(&hir_path, &aa_std_dir, false, "budget_loop");
    emit_aa2c(&hir_path, &aa_opt_dir, true, "budget_loop");

    let ra_exe = compile_c(&ra_dir, false, "ra2c/budget_loop");
    let aa_std_exe = compile_c(&aa_std_dir, true, "aa2c-std/budget_loop");
    let aa_opt_exe = compile_c(&aa_opt_dir, true, "aa2c-opt/budget_loop");

    // 1. Default budget: exact value:50 + 0 leaks
    let (ra_ok, _) = run_exe(&ra_exe, &[], "ra2c/default");
    let (std_ok, std_err) = run_exe(&aa_std_exe, &[("A2X_RT_EVENTS", "1")], "aa2c-std/default");
    let (opt_ok, opt_err) = run_exe(&aa_opt_exe, &[("A2X_RT_EVENTS", "1")], "aa2c-opt/default");
    assert_eq!(ra_ok, "value:50\n");
    assert_eq!(std_ok, ra_ok);
    assert_eq!(opt_ok, ra_ok);
    let (sa, sf) = count_rt_events(&std_err);
    assert_eq!(sa, sf, "default std leak: {sa} vs {sf}");
    let (oa, of) = count_rt_events(&opt_err);
    assert_eq!(oa, of, "default opt leak: {oa} vs {of}");

    // 2. Tight A2X_RT_BUDGET=40: trap:Budget on RA2C, AA2C-std, AA2C-opt + 0 leaks!
    let (ra_b, _) = run_exe(&ra_exe, &[("A2X_RT_BUDGET", "40")], "ra2c/budget");
    let (std_b, std_be) = run_exe(
        &aa_std_exe,
        &[("A2X_RT_BUDGET", "40"), ("A2X_RT_EVENTS", "1")],
        "aa2c-std/budget",
    );
    let (opt_b, opt_be) = run_exe(
        &aa_opt_exe,
        &[("A2X_RT_BUDGET", "40"), ("A2X_RT_EVENTS", "1")],
        "aa2c-opt/budget",
    );
    assert_eq!(ra_b, "trap:Budget\n");
    assert_eq!(std_b, "trap:Budget\n");
    assert_eq!(opt_b, "trap:Budget\n");
    let (sba, sbf) = count_rt_events(&std_be);
    assert_eq!(sba, sbf, "budget std leak: allocs={sba} frees={sbf}\n{std_be}");
    let (oba, obf) = count_rt_events(&opt_be);
    assert_eq!(oba, obf, "budget opt leak: allocs={oba} frees={obf}\n{opt_be}");

    // 3. Cooperative cancel A2X_RT_CANCEL=1: trap:Cancelled on RA2C, AA2C-std, AA2C-opt + 0 leaks!
    let (ra_c, _) = run_exe(&ra_exe, &[("A2X_RT_CANCEL", "1")], "ra2c/cancel");
    let (std_c, std_ce) = run_exe(
        &aa_std_exe,
        &[("A2X_RT_CANCEL", "1"), ("A2X_RT_EVENTS", "1")],
        "aa2c-std/cancel",
    );
    let (opt_c, opt_ce) = run_exe(
        &aa_opt_exe,
        &[("A2X_RT_CANCEL", "1"), ("A2X_RT_EVENTS", "1")],
        "aa2c-opt/cancel",
    );
    assert_eq!(ra_c, "trap:Cancelled\n");
    assert_eq!(std_c, "trap:Cancelled\n");
    assert_eq!(opt_c, "trap:Cancelled\n");
    let (sca, scf) = count_rt_events(&std_ce);
    assert_eq!(sca, scf, "cancel std leak: allocs={sca} frees={scf}\n{std_ce}");
    let (oca, ocf) = count_rt_events(&opt_ce);
    assert_eq!(oca, ocf, "cancel opt leak: allocs={oca} frees={ocf}\n{opt_ce}");

    // 4. Loop with `continue` back-edge polling under A2X_RT_CANCEL=1 and A2X_RT_BUDGET=25
    let cont_src = r#"
fn main() int {
    var xs = List<Str>.new()
    var i = 0
    loop {
        if i >= 100 { break }
        i = i + 1
        if i % 2 == 0 {
            continue
        }
        xs.push("odd".to(Str))
    }
    return xs.len()
}
"#;
    let c2 = compile_language_source(cont_src, "continue_poll", &[]).expect("compile cont_src");
    let hir2 = serialize_full_hir(&c2.checked, "continue_poll");
    let s2 = ScratchDir::new("continue_poll");
    let hp2 = s2.path().join("cont.hir");
    fs::write(&hp2, &hir2).unwrap();
    let aa2 = s2.path().join("aa2c");
    emit_aa2c(&hp2, &aa2, false, "continue_poll");
    let exe2 = compile_c(&aa2, true, "aa2c/continue_poll");
    let (c_out, c_err) = run_exe(&exe2, &[("A2X_RT_CANCEL", "1"), ("A2X_RT_EVENTS", "1")], "cont/cancel");
    assert_eq!(c_out, "trap:Cancelled\n");
    let (ca, cf) = count_rt_events(&c_err);
    assert_eq!(ca, cf, "continue cancel leak: {ca} vs {cf}");
    let (b_out, b_err) = run_exe(&exe2, &[("A2X_RT_BUDGET", "25"), ("A2X_RT_EVENTS", "1")], "cont/budget");
    assert_eq!(b_out, "trap:Budget\n");
    let (ba, bf) = count_rt_events(&b_err);
    assert_eq!(ba, bf, "continue budget leak: {ba} vs {bf}");
}
