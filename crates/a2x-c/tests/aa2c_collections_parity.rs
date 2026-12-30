//! PLAN-1544 (`AA2C-04` Phase 4): Pure-Auto AA2C Collections & Tagged Union Variant
//! Differential Parity against Rust RA2C (`ace-a2x-c::CTargetProvider`, `Family::Collections`)
//! + Exhaustive Allocation-Fault Injection & Zero-Leak Ledger Audit (`A2X_RT_EVENTS=1` +
//! `A2X_RT_FAULT_ALLOC=1..N`).

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::source::{compile_aggregates_source, compile_collections_source};
use ace_core::verify::CheckedModule;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1544/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto Phase 4 aa2c binary not found at {}",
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
            "/home/zpm/autostack/plan-artifacts/plan-1544/run/coll_{tag}_{}_{id}",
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

fn serialize_collections_hir(checked: &CheckedModule, pkg_name: &str) -> String {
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
            TypeKind::Function(sig) => {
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
            other => panic!("unexpected TypeKind in Phase 4: {other:?}"),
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
                LocalRole::Binding | LocalRole::Capture => "binding",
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
                    ("variant_ctor", i64::from(variant.0), i64::from(*disc), p, "-".into())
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
                other => panic!("unexpected ExprKind in Phase 4: {other:?}"),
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
                    other => panic!("unexpected Stmt in Phase 4: {other:?}"),
                }
            }
        }
    }
    out.push_str(&format!("END\t{}\t{total_types}\n", m.defs.len()));
    out
}

fn compile_c_coll(dir: &Path, strict_werror: bool, label: &str) -> PathBuf {
    let exe = dir.join("prog");
    let mut cmd = Command::new("gcc");
    cmd.args(["-std=c11", "-O2", "-Wall", "-Wextra"]);
    if strict_werror {
        cmd.arg("-Werror");
    }
    cmd.arg("-I")
        .arg(dir)
        .arg(dir.join("main.c"))
        .arg(dir.join("generated.c"))
        .arg("-lm")
        .arg("-o")
        .arg(&exe);
    let out = cmd.output().expect("spawn gcc");
    assert!(
        out.status.success(),
        "gcc failed for {label}:\nstderr:\n{}\n--- generated.c ---\n{}",
        String::from_utf8_lossy(&out.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
    exe
}

fn run_with_rt_env(exe: &Path, fault_alloc: Option<usize>) -> (String, String, usize, usize, u64, u64) {
    let mut cmd = Command::new(exe);
    cmd.env("A2X_RT_EVENTS", "1");
    if let Some(k) = fault_alloc {
        cmd.env("A2X_RT_FAULT_ALLOC", k.to_string());
    }
    let out = cmd.output().expect("run prog");
    assert!(
        out.status.success(),
        "prog exited non-zero: {:?}\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let mut allocs = 0usize;
    let mut frees = 0usize;
    let mut alloc_bytes = 0u64;
    let mut free_bytes = 0u64;
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("rt:alloc:") {
            allocs += 1;
            alloc_bytes += rest.trim().parse::<u64>().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("rt:free:") {
            frees += 1;
            free_bytes += rest.trim().parse::<u64>().unwrap_or(0);
        }
    }
    (stdout, stderr, allocs, frees, alloc_bytes, free_bytes)
}

#[test]
fn aa2c_vs_ra2c_collections_926_and_extended_parity() {
    let bin = aa2c_bin();
    let ver = Command::new(&bin).arg("--version").output().expect("version");
    assert!(ver.status.success());
    let ver_s = String::from_utf8_lossy(&ver.stdout);
    assert!(ver_s.starts_with("aa2c/"), "expected aa2c/*, got: {ver_s}");

    let scratch = ScratchDir::new("parity");
    let corpus_dir = repo_root().join("crates/auto-lang/test/cases/a2c-hir-collections-926/src");

    // All 20 golden 926 cases
    let golden_926: Vec<(&str, &str)> = vec![
        ("FIN864A", "value:42\n"),
        ("FIN864B", "value:53\n"),
        ("L01", "value:42\n"),
        ("L02", "value:42\n"),
        ("L03", "value:0\n"),
        ("L04", "value:42\n"),
        ("L05", "value:42\n"),
        ("L06", "trap:ListIndex\n"),
        ("L07", "value:42\n"),
        ("LSTR864", "value:51\n"),
        ("N889-list-variant", "value:42\n"),
        ("N889-nested-variant", "value:42\n"),
        ("N889-optional-variant", "value:42\n"),
        ("V01", "value:42\n"),
        ("V02", "value:42\n"),
        ("V03", "value:3\n"),
        ("V04", "value:42\n"),
        ("V05", "value:42\n"),
        ("V06", "value:42\n"),
        ("V07", "value:42\n"),
    ];

    let mut cases: Vec<(String, String, String)> = Vec::new();
    for (stem, exp) in golden_926 {
        let src = fs::read_to_string(corpus_dir.join(format!("{stem}.at")))
            .unwrap_or_else(|e| panic!("read {stem}.at: {e}"));
        cases.push((stem.to_string(), src, exp.to_string()));
    }

    // Extended Phase 4 cases
    let extended: Vec<(&str, &str, &str)> = vec![
        (
            "ext-list-set-str-overwrite",
            "fn main() int {\n    var xs = List<Str>.new()\n    xs.push(\"alpha\")\n    xs.push(\"beta\")\n    xs.set(0, \"中文\")\n    xs.insert(1, \"!\")\n    return xs.get(0).len() * 100 + xs.get(1).len() * 10 + xs.get(2).len()\n}\n",
            "value:214\n",
        ),
        (
            "ext-list-index-traps-set",
            "fn main() int {\n    var xs = List<Str>.new()\n    xs.push(\"a\")\n    xs.set(5, \"leak_check\")\n    return xs.len()\n}\n",
            "trap:ListIndex\n",
        ),
        (
            "ext-list-index-traps-remove",
            "fn main() int {\n    var xs = List<int>.new()\n    xs.push(1)\n    let _ = xs.remove(-1)\n    return 0\n}\n",
            "trap:ListIndex\n",
        ),
        (
            "ext-list-of-result-overwrite",
            "type Item { name Str; n int }\nfn make_res(ok bool) Result<Item, Str> {\n    if ok { return Ok(Item(\"中文\", 30)) }\n    return Err(\"bad_err\")\n}\nfn main() int {\n    var xs = List<Result<Item, Str>>.new()\n    xs.push(make_res(false))\n    xs.push(make_res(true))\n    xs.set(0, make_res(true))\n    let a = xs.remove(0)\n    let b = xs.remove(0)\n    var sum = 0\n    is a {\n        Ok(v) -> { sum = sum + v.name.len() + v.n }\n        Err(e) -> { sum = sum + e.len() }\n    }\n    is b {\n        Ok(v) -> { sum = sum + v.name.len() + v.n }\n        Err(e) -> { sum = sum + e.len() }\n    }\n    return sum\n}\n",
            "value:64\n",
        ),
        (
            "ext-list-clear-and-refill-owned",
            "type Item { name Str; n int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"one\", 1))\n    xs.push(Item(\"two\", 2))\n    xs.clear()\n    xs.push(Item(\"three\", 37))\n    return xs.get(0).name.len() + xs.get(0).n\n}\n",
            "value:42\n",
        ),
        (
            "ext-list-grow-beyond-initial-cap",
            "fn main() int {\n    var xs = List<Str>.new()\n    var i = 0\n    loop {\n        if i >= 10 { break }\n        xs.push(\"x\")\n        i = i + 1\n    }\n    var sum = 0\n    for s in xs {\n        sum = sum + s.len()\n    }\n    return sum * 10 + xs.len()\n}\n",
            "value:110\n",
        ),
        (
            "ext-option-helper-and-loop-overwrite",
            "fn pick(i int) ?int {\n    if i % 2 == 0 { return Some(i * 10) }\n    return None\n}\nfn main() int {\n    var total = 0\n    var i = 0\n    loop {\n        if i >= 5 { break }\n        let x = pick(i)\n        is x {\n            Some(v) -> { total = total + v }\n            None -> { total = total + 1 }\n        }\n        i = i + 1\n    }\n    return total\n}\n",
            "value:62\n",
        ),
    ];
    for (name, src, exp) in extended {
        cases.push((name.to_string(), src.to_string(), exp.to_string()));
    }

    let linux_main_coll = "// Linux host wrapper for RA2C collections\n#include <inttypes.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"a2x_c_coll_runtime.h\"\na2x_result fn_main(void);\nint main(void) {\n    a2x_result r = fn_main();\n    if (r.trap == A2X_TRAP_NONE) printf(\"value:%\" PRId32 \"\\n\", r.value);\n    else printf(\"trap:%s\\n\", a2x_trap_name(r.trap));\n    return 0;\n}\n";

    let mut passed = 0usize;
    let mut fault_checks = 0usize;

    for (name, src, expected) in &cases {
        let compiled = compile_collections_source(src, name, &[])
            .unwrap_or_else(|d| panic!("compile_collections_source failed for {name}: {d:?}"));

        // 1. AA2C leg
        let hir = serialize_collections_hir(&compiled.checked, "collcase");
        let hir_path = scratch.path().join(format!("{name}.hir"));
        fs::write(&hir_path, &hir).expect("write hir");
        let aa_dir = scratch.path().join(format!("aa2c_{name}"));
        let emit = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(&aa_dir)
            .output()
            .expect("spawn aa2c");
        assert!(
            emit.status.success(),
            "aa2c emit failed for {name}:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&emit.stdout),
            String::from_utf8_lossy(&emit.stderr)
        );
        let aa_exe = compile_c_coll(&aa_dir, true, &format!("aa2c/{name}"));
        let (aa_out, aa_err, aa_allocs, aa_frees, aa_ab, aa_fb) = run_with_rt_env(&aa_exe, None);

        // 2. RA2C leg (Family::Collections)
        let view = SemanticView::from_checked(&compiled.checked).expect("SemanticView");
        let fns: Vec<&_> = view.functions().iter().collect();
        let frags = ace_a2x_c::CTargetProvider
            .produce_fragments(&view, &fns, Family::Collections)
            .unwrap_or_else(|e| panic!("RA2C fragments failed for {name}: {e:?}"));
        let rt_src = ace_a2x_c::CTargetProvider
            .runtime_source(&view, Family::Collections)
            .expect("RA2C coll runtime");
        let frag_texts: Vec<FragmentText<'_>> = fns
            .iter()
            .zip(frags.iter())
            .map(|(f, text)| FragmentText {
                def_index: f.def_index,
                source_name: f.source_name,
                sem_fp: "aa2c-coll-parity",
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
                input_hash: &compiled.input_hash,
                entry: "main",
                family: Family::Collections,
            })
            .unwrap_or_else(|e| panic!("RA2C fileset failed for {name}: {e:?}"));
        let ra_dir = scratch.path().join(format!("ra2c_{name}"));
        fs::create_dir_all(&ra_dir).expect("mkdir ra2c");
        for (p, c) in &ra_fs.files {
            if p == "main.c" {
                fs::write(ra_dir.join(p), linux_main_coll).unwrap();
            } else {
                fs::write(ra_dir.join(p), c).unwrap();
            }
        }
        let ra_exe = compile_c_coll(&ra_dir, false, &format!("ra2c/{name}"));
        let (ra_out, _, _, _, _, _) = run_with_rt_env(&ra_exe, None);

        // 3. Oracle + RA2C parity + zero-leak proof
        assert_eq!(aa_out, *expected, "AA2C oracle mismatch for {name}");
        assert_eq!(aa_out, ra_out, "AA2C vs RA2C mismatch for {name}");
        assert_eq!(
            aa_allocs, aa_frees,
            "AA2C alloc/free count leak for {name}: allocs={aa_allocs} frees={aa_frees}\nstderr:\n{aa_err}"
        );
        assert_eq!(
            aa_ab, aa_fb,
            "AA2C alloc/free byte leak for {name}: alloc_bytes={aa_ab} free_bytes={aa_fb}\nstderr:\n{aa_err}"
        );

        // 4. Exhaustive A2X_RT_FAULT_ALLOC=1..N zero-leak verification
        if aa_allocs > 0 {
            for k in 1..=aa_allocs {
                let (fout, ferr, fa, ff, fab, ffb) = run_with_rt_env(&aa_exe, Some(k));
                assert_eq!(
                    fout, "trap:Resource\n",
                    "fault alloc #{k} for {name} did not trap Resource: {fout}"
                );
                assert_eq!(
                    fa, ff,
                    "fault alloc #{k} leaked count for {name}: {fa} != {ff}\n{ferr}"
                );
                assert_eq!(
                    fab, ffb,
                    "fault alloc #{k} leaked bytes for {name}: {fab} != {ffb}\n{ferr}"
                );
                fault_checks += 1;
            }
        }
        passed += 1;
    }

    println!(
        "AA2C_COLLECTIONS_PARITY_PASS cases={passed}/{} ra2c_parity=100% fault_alloc_zero_leak={fault_checks}/{fault_checks}",
        cases.len()
    );
    assert_eq!(passed, 27);
    assert!(fault_checks >= 30);
}

#[test]
fn aa2c_collections_double_emit_determinism() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("det");
    let src = fs::read_to_string(
        repo_root().join("crates/auto-lang/test/cases/a2c-hir-collections-926/src/N889-nested-variant.at"),
    )
    .expect("read N889-nested-variant");
    let compiled = compile_collections_source(&src, "N889-nested-variant", &[]).expect("compile");
    let hir = serialize_collections_hir(&compiled.checked, "detcoll");
    let hir_path = scratch.path().join("det.hir");
    fs::write(&hir_path, &hir).unwrap();

    let d1 = scratch.path().join("out1");
    let d2 = scratch.path().join("out2");
    for d in [&d1, &d2] {
        let st = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(d)
            .status()
            .expect("emit");
        assert!(st.success());
    }
    for f in ["a2x_c_rt_runtime.h", "generated.c", "main.c", "manifest.json"] {
        assert_eq!(
            fs::read(d1.join(f)).unwrap(),
            fs::read(d2.join(f)).unwrap(),
            "non-deterministic {f}"
        );
    }
}

#[test]
fn aa2c_vs_ra2c_bitwise_i32_parity() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("bitwise");
    let linux_main_coll = "// Linux host wrapper for RA2C collections\n#include <inttypes.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"a2x_c_coll_runtime.h\"\na2x_result fn_main(void);\nint main(void) {\n    a2x_result r = fn_main();\n    if (r.trap == A2X_TRAP_NONE) printf(\"value:%\" PRId32 \"\\n\", r.value);\n    else printf(\"trap:%s\\n\", a2x_trap_name(r.trap));\n    return 0;\n}\n";
    let bw_cases = [
        (
            "bw-ops",
            "fn calc(x int, y int) int {\n    let a = x & y\n    let b = x | y\n    let c = x ^ y\n    return a + b + c\n}\nfn main() int {\n    return calc(240, 60)\n}\n",
            "value:504\n",
        ),
        (
            "bw-mask-and-xor",
            "fn mask_xor(x int) int {\n    let lo = x & 255\n    let hi = (x / 256) & 255\n    return (lo ^ hi) | 1\n}\nfn main() int {\n    return mask_xor(0x1234)\n}\n",
            "value:39\n",
        ),
    ];
    for (name, src, expected) in bw_cases {
        let compiled = compile_aggregates_source(src, name, &[])
            .unwrap_or_else(|d| panic!("compile_aggregates_source failed for {name}: {d:?}"));
        let hir = serialize_collections_hir(&compiled.checked, "bwcase");
        let hir_path = scratch.path().join(format!("{name}.hir"));
        fs::write(&hir_path, &hir).unwrap();
        let aa_dir = scratch.path().join(format!("aa2c_{name}"));
        let emit = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(&aa_dir)
            .output()
            .expect("spawn aa2c");
        assert!(emit.status.success(), "aa2c emit failed for {name}");
        let aa_exe = compile_c_coll(&aa_dir, true, &format!("aa2c/{name}"));
        let (aa_out, _, _, _, _, _) = run_with_rt_env(&aa_exe, None);

        let view = SemanticView::from_checked(&compiled.checked).expect("SemanticView");
        let fns: Vec<&_> = view.functions().iter().collect();
        let frags = ace_a2x_c::CTargetProvider
            .produce_fragments(&view, &fns, Family::Collections)
            .expect("RA2C fragments");
        let rt_src = ace_a2x_c::CTargetProvider
            .runtime_source(&view, Family::Collections)
            .expect("RA2C coll runtime");
        let frag_texts: Vec<FragmentText<'_>> = fns
            .iter()
            .zip(frags.iter())
            .map(|(f, text)| FragmentText {
                def_index: f.def_index,
                source_name: f.source_name,
                sem_fp: "aa2c-bw-parity",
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
                input_hash: &compiled.input_hash,
                entry: "main",
                family: Family::Collections,
            })
            .expect("RA2C fileset");
        let ra_dir = scratch.path().join(format!("ra2c_{name}"));
        fs::create_dir_all(&ra_dir).unwrap();
        for (p, c) in &ra_fs.files {
            if p == "main.c" {
                fs::write(ra_dir.join(p), linux_main_coll).unwrap();
            } else {
                fs::write(ra_dir.join(p), c).unwrap();
            }
        }
        let ra_exe = compile_c_coll(&ra_dir, false, &format!("ra2c/{name}"));
        let (ra_out, _, _, _, _, _) = run_with_rt_env(&ra_exe, None);
        assert_eq!(aa_out, expected, "oracle mismatch for {name}");
        assert_eq!(aa_out, ra_out, "RA2C parity mismatch for {name}");
    }
    println!("AA2C_BITWISE_PARITY_PASS cases=2/2 ra2c_parity=100%");
}
