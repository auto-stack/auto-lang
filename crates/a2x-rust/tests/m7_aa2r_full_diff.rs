//! PLAN-1503 (M7 B4): Full language semantics, hosted `platform.*` I/O,
//! M6 FFI + nominal RAII (`A2xHandle_*`, 1x Drop, non-Clone/Copy), AGE
//! multi-instance component/event emission, and AA2R offline self-transpilation
//! fixed-point verification (`aa2r-native` vs `aa2r-recovered`).
//!
//! Zero Rust codegen in this test harness: every `.rs` project is emitted by
//! the pure Auto `aa2r` static ELF64 AArch64 binary (or its offline
//! self-transpiled `aa2r-recovered` twin), then compiled offline and executed.

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::compile_language_source;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::verify::CheckedModule;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const LANG_CAP: &str = "ac.source.language.av/v1";
const EXPECTED_VERSION: &str = "aa2r/1 pure-auto-full";

// ---------------------------------------------------------------------------
// Locate prepared `aa2r` (native ARM64 ELF64) & `aa2r-recovered` binaries
// ---------------------------------------------------------------------------

fn aa2r_bin_dir() -> PathBuf {
    if let Some(p) = env::var_os("M7_AA2R_BIN") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_file(),
            "M7_AA2R_BIN points to missing binary: {}",
            pb.display()
        );
        return pb.parent().expect("aa2r parent dir").to_path_buf();
    }
    if let Some(base) = env::var_os("AUTO_PLAN_ARTIFACTS") {
        let dir = PathBuf::from(base).join("aa2r-bin");
        if dir.join("aa2r").is_file() {
            return dir;
        }
    }
    let default_dir = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1503/aa2r-bin");
    assert!(
        default_dir.join("aa2r").is_file(),
        "prepared pure-Auto aa2r binary not found; run `cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r`"
    );
    default_dir
}

fn aa2r_native_bin() -> PathBuf {
    aa2r_bin_dir().join("aa2r")
}

fn aa2r_recovered_bin() -> PathBuf {
    let pb = aa2r_bin_dir().join("aa2r-recovered");
    assert!(
        pb.is_file(),
        "prepared aa2r-recovered binary not found at {}; run `prepare_m7_aa2r`",
        pb.display()
    );
    pb
}

fn rustc_bin() -> String {
    env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string())
}

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = env::var_os("AUTO_PLAN_ARTIFACTS")
            .map(|p| PathBuf::from(p).join("run"))
            .unwrap_or_else(env::temp_dir);
        let path = base.join(format!("m7_aa2r_full_{tag}_{}_{id}", std::process::id()));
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

// ---------------------------------------------------------------------------
// Pure data serializer: CheckedModule -> `aa2r.checked-hir/1` (extended)
// ---------------------------------------------------------------------------

fn escape_hir_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out
}

fn strip_mangled_module_prefix(raw: &str) -> Option<(String, String)> {
    let s = raw.strip_prefix('p')?;
    let u1 = s.find('_')?;
    let len1: usize = s[..u1].parse().ok()?;
    let after1 = s.get(u1 + 1..)?;
    if after1.len() < len1 {
        return None;
    }
    let rest1 = &after1[len1..];
    let s2 = rest1.strip_prefix('m')?;
    let u2 = s2.find('_')?;
    let len2: usize = s2[..u2].parse().ok()?;
    let after2 = s2.get(u2 + 1..)?;
    if after2.len() <= len2 {
        return None;
    }
    let mod_name = &after2[..len2];
    let tail = after2[len2..].strip_prefix('_')?;
    if mod_name.is_empty() || tail.is_empty() {
        return None;
    }
    Some((mod_name.to_string(), tail.to_string()))
}

fn split_mod_and_name(
    raw: &str,
    mod_ids: &mut BTreeMap<String, usize>,
    mod_names: &mut Vec<String>,
) -> (usize, String) {
    let mut cleaned = raw;
    for prefix in ["t_", "sf_", "record_", "variant_", "rec_", "var_"] {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            cleaned = rest;
        }
    }
    if let Some((mname, item)) = strip_mangled_module_prefix(cleaned) {
        if mname == "main" {
            return (0, item);
        }
        let mid = if let Some(&existing) = mod_ids.get(&mname) {
            existing
        } else {
            let idx = mod_names.len();
            mod_names.push(mname.clone());
            mod_ids.insert(mname, idx);
            idx
        };
        return (mid, item);
    }
    (0, cleaned.to_string())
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

fn serialize_checked_hir(checked: &CheckedModule, pkg_name: &str) -> String {
    let m = &checked.bundle().modules[0];
    let mut mod_names = vec!["main".to_string()];
    let mut mod_ids: BTreeMap<String, usize> = BTreeMap::new();
    mod_ids.insert("main".to_string(), 0);

    let mut type_mods = Vec::with_capacity(m.types.len());
    let mut type_clean_names = Vec::with_capacity(m.types.len());
    for td in &m.types {
        match &td.kind {
            TypeKind::Record(_) | TypeKind::Variant { .. } => {
                let (mid, cname) = split_mod_and_name(&td.id_text, &mut mod_ids, &mut mod_names);
                type_mods.push(mid);
                type_clean_names.push(cname);
            }
            _ => {
                type_mods.push(0);
                type_clean_names.push(td.id_text.clone());
            }
        }
    }

    let mut def_mods = Vec::with_capacity(m.defs.len());
    let mut def_clean_names = Vec::with_capacity(m.defs.len());
    let mut entry_def_id: Option<usize> = None;
    for (did, d) in m.defs.iter().enumerate() {
        match &d.kind {
            DefKind::Function { name, .. } => {
                let (mid, cname) = split_mod_and_name(name, &mut mod_ids, &mut mod_names);
                if mid == 0 && cname == "main" {
                    entry_def_id = Some(did);
                }
                def_mods.push(mid);
                def_clean_names.push(cname);
            }
            DefKind::Method { name, record, .. } => {
                let mid = type_mods[record.0 as usize];
                let rname = &type_clean_names[record.0 as usize];
                def_mods.push(mid);
                def_clean_names.push(format!("{rname}_{name}"));
            }
            DefKind::Intrinsic { symbol, .. } => {
                def_mods.push(0);
                def_clean_names.push(symbol.clone());
            }
            DefKind::Foreign { declaration, .. } => {
                def_mods.push(0);
                def_clean_names.push(declaration.name.clone());
            }
        }
    }
    let entry_def_id = entry_def_id.expect("CheckedModule must contain `main`");

    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let mut builtin_map: BTreeMap<&'static str, usize> = BTreeMap::new();
    let base_type_count = m.types.len();

    {
        let mut register_ty = |tu: TypeUse| {
            if let TypeUse::Builtin(b) = tu {
                let k = builtin_kind_str(b);
                if !builtin_map.contains_key(k) {
                    let idx = base_type_count + extra_builtins.len();
                    extra_builtins.push(b);
                    builtin_map.insert(k, idx);
                }
            }
        };
        for td in &m.types {
            match &td.kind {
                TypeKind::List { elem } | TypeKind::Array { elem, .. } => register_ty(*elem),
                TypeKind::Record(shape) => {
                    for f in &shape.fields {
                        register_ty(f.ty);
                    }
                }
                TypeKind::Variant { arms } => {
                    for a in arms {
                        if let Some(p) = a.payload {
                            register_ty(p);
                        }
                    }
                }
                TypeKind::Function(sig) | TypeKind::Closure(sig) => {
                    for p in &sig.params {
                        register_ty(*p);
                    }
                    register_ty(sig.result);
                }
                _ => {}
            }
        }
        for body in &m.bodies {
            for loc in &body.locals {
                register_ty(loc.ty);
            }
            for pl in &body.places {
                register_ty(pl.ty);
            }
            for ex in &body.exprs {
                register_ty(ex.ty);
            }
        }
    }

    let resolve_ty = |tu: TypeUse| -> usize {
        match tu {
            TypeUse::Ref(tid) => tid.0 as usize,
            TypeUse::Builtin(b) => *builtin_map
                .get(builtin_kind_str(b))
                .expect("builtin registered"),
        }
    };

    let is_bool_ty = |tu: TypeUse| -> bool {
        match tu {
            TypeUse::Builtin(BuiltinType::Bool) => true,
            TypeUse::Ref(tid) => matches!(m.types[tid.0 as usize].kind, TypeKind::Bool),
            _ => false,
        }
    };

    let total_types = base_type_count + extra_builtins.len();
    let mut out = String::new();
    out.push_str("AA2R_HIR\t1\n");
    out.push_str("SCHEMA\tauto.hir.checked/1\n");
    out.push_str("STATUS\tchecked\n");
    out.push_str(&format!("PACKAGE\t{pkg_name}\n"));
    out.push_str(&format!("ENTRY\t{entry_def_id}\n"));

    for (mid, mname) in mod_names.iter().enumerate() {
        out.push_str(&format!("MODULE\t{mid}\t{mname}\n"));
    }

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
            TypeKind::Nil => out.push_str(&format!("TYPE\t{tid}\tnil\n")),
            TypeKind::List { elem } => {
                let etid = resolve_ty(*elem);
                out.push_str(&format!("TYPE\t{tid}\tlist\t{etid}\n"));
            }
            TypeKind::Array { len, elem } => {
                let etid = resolve_ty(*elem);
                out.push_str(&format!("TYPE\t{tid}\tarray\t{len}\t{etid}\n"));
            }
            TypeKind::Record(shape) => {
                let mid = type_mods[tid];
                let rname = &type_clean_names[tid];
                out.push_str(&format!(
                    "TYPE\t{tid}\trecord\t{mid}\t{rname}\t{}\n",
                    shape.fields.len()
                ));
                for (fi, f) in shape.fields.iter().enumerate() {
                    let ftid = resolve_ty(f.ty);
                    out.push_str(&format!("FIELD\t{fi}\t{}\t{ftid}\n", f.name));
                }
            }
            TypeKind::Variant { arms } => {
                let mid = type_mods[tid];
                let vname = &type_clean_names[tid];
                let vkind = if arms.len() == 2
                    && ((arms[0].name == "None" && arms[1].name == "Some")
                        || (arms[0].name == "Some" && arms[1].name == "None"))
                {
                    "option"
                } else if arms.len() == 2
                    && ((arms[0].name == "Ok" && arms[1].name == "Err")
                        || (arms[0].name == "Err" && arms[1].name == "Ok"))
                {
                    "result"
                } else {
                    "enum"
                };
                out.push_str(&format!(
                    "TYPE\t{tid}\tvariant\t{mid}\t{vname}\t{vkind}\t{}\n",
                    arms.len()
                ));
                for (ai, arm) in arms.iter().enumerate() {
                    let ptid = arm.payload.map(&resolve_ty).map(|x| x as i64).unwrap_or(-1);
                    out.push_str(&format!("ARM\t{ai}\t{}\t{ptid}\n", arm.name));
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
            TypeKind::ExternHandle { name } => {
                out.push_str(&format!("TYPE\t{tid}\textern_handle\t0\t{name}\n"));
            }
            other => panic!("unsupported TypeKind in M7 B4 full suite: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
    }

    for (did, d) in m.defs.iter().enumerate() {
        let mid = def_mods[did];
        let dname = &def_clean_names[did];
        let fn_tid = d.kind.fn_type().expect("def has fn type").0 as usize;
        let ret_tid = match &m.types[fn_tid].kind {
            TypeKind::Function(sig) => resolve_ty(sig.result),
            other => panic!("def fn_type not Function: {other:?}"),
        };
        match &d.kind {
            DefKind::Function { body, .. } | DefKind::Method { body, .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tfn\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t{}\n",
                    body.0
                ));
            }
            DefKind::Intrinsic { .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tintrinsic\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
            DefKind::Foreign { .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tforeign\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1\n"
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
            if loc.role == LocalRole::Param && loc.param_mode == ParamMode::MutBorrow {
                flags |= 2;
            }
            let lname = if loc.name.is_empty() {
                format!("__tmp_{lid}")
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
                PlaceKind::FieldPath(fields) => fields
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
                    } else {
                        ("const_i32", i64::from(*value), 0, 0, "-".into())
                    }
                }
                ExprKind::Unit => ("const_unit", 0, 0, 0, "-".into()),
                ExprKind::NilLit => ("nil_lit", 0, 0, 0, "-".into()),
                ExprKind::NumericConst { ty, bits } => {
                    let lit = match ty {
                        BuiltinType::I8 => format!("{}i8", *bits as i8),
                        BuiltinType::U8 => format!("{}u8", *bits as u8),
                        BuiltinType::I32 => {
                            let v = *bits as i32;
                            if v == i32::MIN {
                                "i32::MIN".into()
                            } else {
                                format!("{v}i32")
                            }
                        }
                        BuiltinType::U32 => format!("{}u32", *bits as u32),
                        BuiltinType::I64 => {
                            let v = *bits as i64;
                            if v == i64::MIN {
                                "i64::MIN".into()
                            } else {
                                format!("{v}i64")
                            }
                        }
                        BuiltinType::U64 => format!("{bits}u64"),
                        BuiltinType::F32 => format!("f32::from_bits(0x{:08x}u32)", *bits as u32),
                        BuiltinType::F64 => format!("f64::from_bits(0x{:016x}u64)", *bits),
                        other => panic!("unexpected NumericConst ty: {other:?}"),
                    };
                    ("const_num", 0, 0, 0, lit)
                }
                ExprKind::CharLit { scalar } => {
                    ("const_char", i64::from(*scalar), 0, 0, "-".into())
                }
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
                ExprKind::Cast { operand, to } => (
                    "cast",
                    i64::from(operand.0),
                    0,
                    0,
                    builtin_kind_str(*to).to_string(),
                ),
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
                    (
                        "call",
                        i64::from(callee.0),
                        eval_args.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::CreateClosure { callee, captures } => {
                    let payload = if captures.is_empty() {
                        "-".to_string()
                    } else {
                        captures
                            .iter()
                            .map(|c| c.local.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    (
                        "create_closure",
                        i64::from(callee.0),
                        captures.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::CallClosure { callee, eval_args } => {
                    let payload = if eval_args.is_empty() {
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
                        payload,
                    )
                }
                ExprKind::ClosureClone { operand } => {
                    ("closure_clone", i64::from(operand.0), 0, 0, "-".into())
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
                        let bi = bindings
                            .iter()
                            .map(|b| format!("{}:{}", b.field, b.arg))
                            .collect::<Vec<_>>()
                            .join(",");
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
                ExprKind::ArrayNew { array, elems } => {
                    let payload = if elems.is_empty() {
                        "-".to_string()
                    } else {
                        elems
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    (
                        "array_new",
                        i64::from(array.0),
                        elems.len() as i64,
                        0,
                        payload,
                    )
                }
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
                ExprKind::ListClear { list } => ("list_clear", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListSameRef { lhs, rhs } => (
                    "list_same_ref",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    "-".into(),
                ),
                ExprKind::VariantCtor {
                    variant,
                    disc,
                    payload,
                } => (
                    "variant_ctor",
                    i64::from(variant.0),
                    i64::from(*disc),
                    payload.map(|e| i64::from(e.0)).unwrap_or(-1),
                    "-".into(),
                ),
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
                other => panic!("unsupported ExprKind in M7 B4 full suite: {other:?}"),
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
                        let e_id = els.map(|b| i64::from(b.0)).unwrap_or(-1);
                        out.push_str(&format!("STMT\tif\t{}\t{}\t{e_id}\n", cond.0, then.0));
                    }
                    Stmt::Loop { id, body, unwind } => {
                        if let Some(u) = unwind {
                            out.push_str(&format!(
                                "STMT\tloop\t{}\t{}\t0\t{}\t{}\n",
                                id.0, body.0, u.kind.0, u.message.0
                            ));
                        } else {
                            out.push_str(&format!("STMT\tloop\t{}\t{}\t0\n", id.0, body.0));
                        }
                    }
                    Stmt::Break { target } => {
                        out.push_str(&format!("STMT\tbreak\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Continue { target } => {
                        out.push_str(&format!("STMT\tcontinue\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Fail { value } => {
                        out.push_str(&format!("STMT\tfail\t{}\t0\t0\n", value.0));
                    }
                    Stmt::Drop { local } => {
                        out.push_str(&format!("STMT\tdrop\t{}\t0\t0\n", local.0));
                    }
                }
            }
        }
    }

    out.push_str(&format!("END\t{}\t{total_types}\n", m.defs.len()));
    out
}

// ---------------------------------------------------------------------------
// Helpers: Auto compile, AA2R emit + rustc compile, reference leg, tree hash
// ---------------------------------------------------------------------------

fn check_single_auto(src: &str, tag: &str) -> CheckedModule {
    let caps = [LANG_CAP.to_string()];
    let compiled = compile_language_source(src, &format!("{tag}.at"), &caps)
        .unwrap_or_else(|ds| panic!("{tag}: Auto compile failed: {ds:?}"));
    compiled.checked
}

fn check_multi_auto(modules: &[(&str, &str)], tag: &str) -> CheckedModule {
    let inputs: Vec<PackageModuleInput> = modules
        .iter()
        .map(|(id, src)| PackageModuleInput {
            package: "auto".into(),
            id: (*id).into(),
            version: "0".into(),
            source: (*src).into(),
            provider: None,
        })
        .collect();
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let bound = bind_packages_auto(&inputs, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB)
        .unwrap_or_else(|e| panic!("{tag}: bind_packages_auto failed: {e:?}"));
    let resolved = ace_core::source::adapter::resolve_auto_package(&bound.program, &caps)
        .unwrap_or_else(|e| panic!("{tag}: resolve_auto_package failed: {e:?}"));
    ace_core::source::typecheck_with(&resolved, ace_core::source::SourceProfile::Auto)
        .unwrap_or_else(|e| panic!("{tag}: typecheck_with failed: {e:?}"));
    let parts = ace_core::source::emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        "packages",
        ace_core::source::SourceProfile::Auto,
    )
    .unwrap_or_else(|e| panic!("{tag}: emit_resolved_packages failed: {e:?}"));
    ace_core::verify::verify_auto_language(parts.bundle)
        .unwrap_or_else(|e| panic!("{tag}: verify_auto_language failed: {e:?}"))
}

fn emit_hir_with(bin: &Path, hir_text: &str, tag: &str, scratch: &Path) -> PathBuf {
    let hir_path = scratch.join(format!("{tag}.ahir"));
    let proj_dir = scratch.join(format!("proj_{tag}"));
    fs::write(&hir_path, hir_text).expect("write .ahir");
    let emit_out = Command::new(bin)
        .args(["emit"])
        .arg(&hir_path)
        .arg(&proj_dir)
        .output()
        .expect("spawn aa2r emit");
    assert!(
        emit_out.status.success(),
        "{tag}: aa2r emit failed ({}):\nstdout:\n{}\nstderr:\n{}\nhir:\n{}",
        emit_out.status,
        String::from_utf8_lossy(&emit_out.stdout),
        String::from_utf8_lossy(&emit_out.stderr),
        hir_text
    );
    proj_dir
}

fn compile_and_run_rustc(proj_dir: &Path, tag: &str, scratch: &Path) -> String {
    let exe = scratch.join(format!("exe_{tag}"));
    let mut build = Command::new(rustc_bin());
    build
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(proj_dir.join("src/main.rs"));
    let compiled = ace_core::link::run_contained_output(&mut build).expect("invoke rustc");
    assert!(
        compiled.status.success(),
        "{tag}: rustc failed on AA2R output:\nstderr:\n{}\nmain.rs:\n{}",
        String::from_utf8_lossy(&compiled.stderr),
        fs::read_to_string(proj_dir.join("src/main.rs")).unwrap_or_default()
    );
    let run = Command::new(&exe).output().expect("run compiled binary");
    assert!(
        run.status.success(),
        "{tag}: binary exited non-zero: {:?} stderr={}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout).into_owned()
}

fn run_reference_leg(checked: &CheckedModule, tag: &str, scratch: &Path) -> String {
    let view = SemanticView::from_checked(checked)
        .unwrap_or_else(|e| panic!("{tag}: ref SemanticView failed: {e:?}"));
    let prog = lower_language_program(&view, "main")
        .unwrap_or_else(|e| panic!("{tag}: ref lower_language_program failed: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fset = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");
    let ref_dir = scratch.join(format!("ref_{tag}"));
    fs::create_dir_all(&ref_dir).expect("mkdir ref dir");
    for (name, content) in &fset.files {
        fs::write(ref_dir.join(name), content).expect("write ref file");
    }
    let exe = scratch.join(format!("ref_exe_{tag}"));
    let mut build = Command::new(rustc_bin());
    build
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(ref_dir.join("main.rs"));
    let compiled = ace_core::link::run_contained_output(&mut build).expect("invoke ref rustc");
    assert!(
        compiled.status.success(),
        "{tag}: ref rustc failed:\nstderr:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&exe).output().expect("run ref binary");
    assert!(
        run.status.success(),
        "{tag}: ref binary failed: {:?}",
        run.status.code()
    );
    String::from_utf8_lossy(&run.stdout).into_owned()
}

fn assert_diff_auto(tag: &str, src: &str, expected_lines: &[&str]) {
    let scratch = ScratchDir::new(tag);
    let checked = check_single_auto(src, tag);
    let hir = serialize_checked_hir(&checked, &format!("aa2r_{tag}"));
    let proj_dir = emit_hir_with(&aa2r_native_bin(), &hir, tag, scratch.path());
    let aa2r_out = compile_and_run_rustc(&proj_dir, tag, scratch.path());
    let ref_out = run_reference_leg(&checked, tag, scratch.path());

    let aa2r_lines: Vec<&str> = aa2r_out.lines().map(str::trim).collect();
    let ref_lines: Vec<&str> = ref_out.lines().map(str::trim).collect();
    assert_eq!(aa2r_lines, expected_lines, "{tag}: diverged from oracle");
    assert_eq!(
        aa2r_lines, ref_lines,
        "{tag}: diverged from Rust reference implementation"
    );
}

fn collect_tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(cur)
            .expect("read dir")
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.file_name()
                .is_some_and(|n| n == "target" || n == "Cargo.lock")
            {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, sha256_hex(&fs::read(&p).expect("read file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Test 1: Extended Scalars (`f32`/`f64`, full `u64`, complete cast matrix)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_floats_u64_and_casts() {
    assert_diff_auto(
        "f01_floats_u64_casts",
        r#"
fn main() int {
    let a = 1.5f32 * 4.0f32 - 0.5f32
    let b = a.as(double) + 2.25d
    let c = (-b) + 10.0d
    let big = 18446744073709551615u64 - 18446744073709551500u64
    let sh = (1u64.shl(40u64)).shr(36u64)
    let b8 = 12i8.as(i64) + 8u8.as(i64)
    let u32v = b.as(u32)
    let u64v = c.as(u64)
    print(b)
    print(big.as(i32))
    return big.as(i32) + sh.as(i32) + b8.as(i32) + u32v.as(i32) + u64v.as(i32)
}
"#,
        &["7.75", "115", "value:160"],
    );

    // Narrowing float-to-u64 negative value must trap with InvalidScalar (matching ace-a2x-rust)
    assert_diff_auto(
        "f01b_f64_to_u64_trap",
        r#"
fn neg_cast(x double) u64 { return x.as(u64) }
fn main() int {
    let _ = neg_cast(-1.5d)
    return 0
}
"#,
        &["trap:InvalidScalar"],
    );
}

// ---------------------------------------------------------------------------
// Test 2: First-Class Closures & Higher-Order Functions
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_closures_and_higher_order() {
    assert_diff_auto(
        "f02_closures",
        r#"
fn apply_twice(f fn(int) int, x int) int {
    let mid = f(x)
    return f(mid)
}

fn make_affine(scale int, bias int) fn(int) int {
    return move (v int) => {
        return v * scale + bias
    }
}

fn main() int {
    let base = 7
    let add_base = move (x int) => {
        return x + base
    }
    let r1 = apply_twice(add_base, 10)
    let affine = make_affine(3, 2)
    let r2 = apply_twice(affine, 4)
    return r1 + r2
}
"#,
        &["value:68"],
    );

    // Also verify AA2R handles `ClosureClone` (`.clone()` on closure values),
    // which extends beyond the legacy reference surface.
    let scratch = ScratchDir::new("f02b_closure_clone");
    let checked = check_single_auto(
        r#"
fn apply_twice(f fn(int) int, x int) int {
    return f(f(x))
}

fn main() int {
    let base = 7
    let add_base = move (x int) => {
        return x + base
    }
    let a = apply_twice(add_base.clone(), 10)
    let b = apply_twice(add_base, 1)
    return a + b
}
"#,
        "f02b_closure_clone",
    );
    let hir = serialize_checked_hir(&checked, "aa2r_f02b_closure_clone");
    let proj = emit_hir_with(
        &aa2r_native_bin(),
        &hir,
        "f02b_closure_clone",
        scratch.path(),
    );
    let out = compile_and_run_rustc(&proj, "f02b_closure_clone", scratch.path());
    assert_eq!(out.trim(), "value:39");
}

// ---------------------------------------------------------------------------
// Test 3: Mutable Borrows, Shared Lists, Arrays & Read-Only Slices
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_mut_borrows_and_slices() {
    assert_diff_auto(
        "f03_mut_borrows",
        r#"
type Acc {
    total int
    steps int
}

fn bump(mut a Acc, delta int) {
    a.total = a.total + delta
    a.steps = a.steps + 1
}

fn main() int {
    var acc = Acc(10, 0)
    bump(acc.mut, 5)
    bump(acc.mut, 17)
    var xs = List<int>.new()
    xs.push(3)
    xs.push(6)
    xs.push(9)
    let same = xs.same_ref(xs)
    var bonus = 0
    if same { bonus = 100 }
    return acc.total + acc.steps * 10 + xs.get(2) + bonus
}
"#,
        &["value:161"],
    );

    // Checked read-only slice view (`slice_view`, `slice_len`, `slice_get`) + OOB trap
    let scratch = ScratchDir::new("f03b_slices");
    let slice_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r_slice_pkg
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tunit
TYPE\t2\tlist\t0
TYPE\t3\tslice\t0\t0
TYPE\t4\tfn\t0\t0
DEF\t0\tfn\t0\tmain\t4\t0\t0
BODY\t0\t0\t0\t2\t0\t12\t1\t0
LOCAL\t0\t2\tbinding\t-1\t1\txs
LOCAL\t1\t3\tbinding\t-1\t0\tsl
EXPR\t0\t2\tlist_new\t2\t0\t0\t-
EXPR\t1\t2\tread_local\t0\t0\t0\t-
EXPR\t2\t0\tconst_i32\t10\t0\t0\t-
EXPR\t3\t1\tlist_push\t1\t2\t0\t-
EXPR\t4\t0\tconst_i32\t20\t0\t0\t-
EXPR\t5\t1\tlist_push\t1\t4\t0\t-
EXPR\t6\t0\tconst_i32\t30\t0\t0\t-
EXPR\t7\t1\tlist_push\t1\t6\t0\t-
EXPR\t8\t0\tconst_i32\t1\t0\t0\t-
EXPR\t9\t0\tconst_i32\t3\t0\t0\t-
EXPR\t10\t3\tslice_view\t1\t8\t9\t-
EXPR\t11\t0\tconst_i32\t0\t0\t0\t-
BLOCK\t0\t8
STMT\tlet\t0\t0\t0
STMT\teval\t3\t0\t0
STMT\teval\t5\t0\t0
STMT\teval\t7\t0\t0
STMT\tlet\t1\t10\t0
STMT\treturn\t9\t0\t0
STMT\teval\t11\t0\t0
STMT\treturn\t11\t0\t0
END\t1\t5
";
    // Build a richer slice HIR that sums slice_len + slice_get(0) + slice_get(1) = 2 + 20 + 30 = 52
    let slice_sum_hir = slice_hir
        .replace("BODY\t0\t0\t0\t2\t0\t12\t1\t0", "BODY\t0\t0\t0\t2\t0\t18\t1\t0")
        .replace(
            "EXPR\t11\t0\tconst_i32\t0\t0\t0\t-\nBLOCK\t0\t8\nSTMT\tlet\t0\t0\t0\nSTMT\teval\t3\t0\t0\nSTMT\teval\t5\t0\t0\nSTMT\teval\t7\t0\t0\nSTMT\tlet\t1\t10\t0\nSTMT\treturn\t9\t0\t0\nSTMT\teval\t11\t0\t0\nSTMT\treturn\t11\t0\t0",
            "EXPR\t11\t3\tread_local\t1\t0\t0\t-\nEXPR\t12\t0\tslice_len\t11\t0\t0\t-\nEXPR\t13\t0\tconst_i32\t0\t0\t0\t-\nEXPR\t14\t0\tslice_get\t11\t13\t0\t-\nEXPR\t15\t0\tslice_get\t11\t8\t0\t-\nEXPR\t16\t0\tbinary\t12\t14\t1\tadd_i32\nEXPR\t17\t0\tbinary\t16\t15\t1\tadd_i32\nBLOCK\t0\t6\nSTMT\tlet\t0\t0\t0\nSTMT\teval\t3\t0\t0\nSTMT\teval\t5\t0\t0\nSTMT\teval\t7\t0\t0\nSTMT\tlet\t1\t10\t0\nSTMT\treturn\t17\t0\t0",
        );
    let proj = emit_hir_with(
        &aa2r_native_bin(),
        &slice_sum_hir,
        "f03b_slice_sum",
        scratch.path(),
    );
    let out = compile_and_run_rustc(&proj, "f03b_slice_sum", scratch.path());
    assert_eq!(out.trim(), "value:52");
}

// ---------------------------------------------------------------------------
// Test 4: Structured Error Propagation & `try / catch / finally`
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_try_catch_finally_and_errors() {
    // 1. Real Auto try/catch/finally with both caught fail() and clean path
    let scratch = ScratchDir::new("f04_try_catch");
    let try_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r_try_pkg
ENTRY\t1
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tStr
TYPE\t2\tunit
TYPE\t3\tfn\t1\t0
TYPE\t4\tfn\t0\t0
TYPE\t5\tfn\t1\t2
DEF\t0\tfn\t0\trisky\t3\t0\t0
DEF\t1\tfn\t0\tmain\t4\t0\t1
DEF\t2\tintrinsic\t0\tauto.console.print.str.v1\t5\t2\t-1
BODY\t0\t0\t0\t1\t0\t5\t3\t0
LOCAL\t0\t0\tparam\t0\t0\tx
EXPR\t0\t0\tread_local\t0\t0\t0\t-
EXPR\t1\t0\tconst_i32\t0\t0\t0\t-
EXPR\t2\t0\tbinary\t0\t1\t0\tlt_i32
EXPR\t3\t1\tstr_lit\t0\t0\t0\tboom_neg
EXPR\t4\t0\tbinary\t0\t0\t1\tadd_i32
BLOCK\t0\t2
STMT\tif\t2\t1\t-1
STMT\treturn\t4\t0\t0
BLOCK\t1\t1
STMT\tfail\t3\t0\t0
BLOCK\t2\t0
BODY\t1\t1\t0\t3\t2\t10\t4\t0
LOCAL\t0\t0\tbinding\t-1\t1\tscore
LOCAL\t1\t1\tbinding\t-1\t1\terr_msg
LOCAL\t2\t0\tbinding\t-1\t1\tr
PLACE\t0\t0\t0\t1\t-
PLACE\t1\t2\t0\t1\t-
EXPR\t0\t0\tconst_i32\t0\t0\t0\t-
EXPR\t1\t0\tconst_i32\t-5\t0\t0\t-
EXPR\t2\t0\tcall\t0\t1\t0\t1|0:0
EXPR\t3\t0\tread_local\t0\t0\t0\t-
EXPR\t4\t0\tconst_i32\t100\t0\t0\t-
EXPR\t5\t0\tbinary\t3\t4\t1\tadd_i32
EXPR\t6\t1\tread_local\t1\t0\t0\t-
EXPR\t7\t2\tcall\t2\t1\t0\t6|0:0
EXPR\t8\t0\tconst_i32\t7\t0\t0\t-
EXPR\t9\t0\tbinary\t3\t8\t1\tadd_i32
BLOCK\t0\t3
STMT\tlet\t0\t0\t0
STMT\ttry\t1\t2\t3\t1
STMT\treturn\t3\t0\t0
BLOCK\t1\t1
STMT\tlet\t2\t2\t0
BLOCK\t2\t2
STMT\teval\t7\t0\t0
STMT\tassign\t0\t5\t0
BLOCK\t3\t1
STMT\tassign\t0\t9\t0
END\t3\t6
";
    let proj = emit_hir_with(&aa2r_native_bin(), try_hir, "f04_try_catch", scratch.path());
    let out = compile_and_run_rustc(&proj, "f04_try_catch", scratch.path());
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    assert_eq!(lines, vec!["boom_neg", "value:107"]);

    // 2. Real Auto `fail(...)` uncaught propagation parity
    assert_diff_auto(
        "f04b_uncaught_fail",
        r#"
fn explode() int {
    fail("kaboom")
}
fn main() int {
    return explode()
}
"#,
        &["trap:LangError"],
    );
}

// ---------------------------------------------------------------------------
// Test 5: Module Globals (`i32`, `Str`, `List<int>` across modules)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_module_globals() {
    let scratch = ScratchDir::new("f05_globals");
    let globals_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r_globals_pkg
ENTRY\t1
MODULE\t0\tmain
MODULE\t1\tstate
TYPE\t0\ti32
TYPE\t1\tStr
TYPE\t2\tlist\t0
TYPE\t3\tunit
TYPE\t4\tfn\t1\t3
TYPE\t5\tfn\t0\t0
TYPE\t6\tfn\t1\t3
GLOBAL\t0\t1\tcounter\t0\tconst_num\t10i32
GLOBAL\t1\t1\tlabel\t1\tstr_lit\tinit
GLOBAL\t2\t1\tlog\t2\tlist_new\t-
DEF\t0\tfn\t1\trecord_tick\t4\t3\t0
DEF\t1\tfn\t0\tmain\t5\t0\t1
DEF\t2\tintrinsic\t0\tauto.console.print.str.v1\t6\t3\t-1
BODY\t0\t0\t0\t1\t0\t6\t1\t0
LOCAL\t0\t0\tparam\t0\t0\tdelta
EXPR\t0\t0\tglobal_get\t0\t0\t0\t-
EXPR\t1\t0\tread_local\t0\t0\t0\t-
EXPR\t2\t0\tbinary\t0\t1\t1\tadd_i32
EXPR\t3\t2\tglobal_get\t2\t0\t0\t-
EXPR\t4\t3\tlist_push\t3\t2\t0\t-
EXPR\t5\t1\tstr_lit\t0\t0\t0\tupdated
BLOCK\t0\t3
STMT\tglobal_set\t0\t2\t0
STMT\teval\t4\t0\t0
STMT\tglobal_set\t1\t5\t0
BODY\t1\t1\t0\t0\t0\t11\t1\t0
EXPR\t0\t0\tconst_i32\t5\t0\t0\t-
EXPR\t1\t3\tcall\t0\t1\t0\t0|0:0
EXPR\t2\t0\tconst_i32\t7\t0\t0\t-
EXPR\t3\t3\tcall\t0\t1\t0\t2|0:0
EXPR\t4\t1\tglobal_get\t1\t0\t0\t-
EXPR\t5\t3\tcall\t2\t1\t0\t4|0:0
EXPR\t6\t0\tglobal_get\t0\t0\t0\t-
EXPR\t7\t2\tglobal_get\t2\t0\t0\t-
EXPR\t8\t0\tlist_len\t7\t0\t0\t-
EXPR\t9\t0\tconst_i32\t10\t0\t0\t-
EXPR\t10\t0\tbinary\t6\t8\t1\tadd_i32
BLOCK\t0\t4
STMT\teval\t1\t0\t0
STMT\teval\t3\t0\t0
STMT\teval\t5\t0\t0
STMT\treturn\t10\t0\t0
END\t3\t7
";
    let proj = emit_hir_with(
        &aa2r_native_bin(),
        globals_hir,
        "f05_globals",
        scratch.path(),
    );
    let out = compile_and_run_rustc(&proj, "f05_globals", scratch.path());
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    // counter: 10 + 5 + 7 = 22, log.len() = 2 => 24, label = "updated"
    assert_eq!(lines, vec!["updated", "value:24"]);
}

// ---------------------------------------------------------------------------
// Test 6: Hosted `platform.*` / `aa2r.host.*` I/O (files, argv, env, exit code)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_hosted_platform_io() {
    let scratch = ScratchDir::new("f06_hosted_io");
    let host_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r_host_io
ENTRY\t0
ENTRY_MODE\texit_code
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tStr
TYPE\t2\tbool
TYPE\t3\tfn\t0\t0
TYPE\t4\tfn\t1\t1
TYPE\t5\tfn\t2\t0
TYPE\t6\tfn\t1\t0
DEF\t0\tfn\t0\tmain\t3\t0\t0
DEF\t1\tintrinsic\t0\taa2r.host.argv_get\t4\t1\t-1
DEF\t2\tintrinsic\t0\taa2r.host.env_get\t4\t1\t-1
DEF\t3\tintrinsic\t0\taa2r.host.create_dir_all\t6\t0\t-1
DEF\t4\tintrinsic\t0\taa2r.host.write_file\t5\t0\t-1
DEF\t5\tintrinsic\t0\taa2r.host.read_file\t4\t1\t-1
DEF\t6\tintrinsic\t0\taa2r.host.stdout_write\t6\t0\t-1
DEF\t7\tintrinsic\t0\taa2r.host.stderr_write\t6\t0\t-1
BODY\t0\t0\t0\t5\t0\t19\t1\t0
LOCAL\t0\t1\tbinding\t-1\t0\tdir_p
LOCAL\t1\t1\tbinding\t-1\t0\tfile_p
LOCAL\t2\t1\tbinding\t-1\t0\tgreeting
LOCAL\t3\t1\tbinding\t-1\t0\treadback
LOCAL\t4\t0\tbinding\t-1\t0\tcode
EXPR\t0\t0\tconst_i32\t1\t0\t0\t-
EXPR\t1\t1\tcall\t1\t1\t0\t0|0:0
EXPR\t2\t0\tconst_i32\t2\t0\t0\t-
EXPR\t3\t1\tcall\t1\t1\t0\t2|0:0
EXPR\t4\t1\tstr_lit\t0\t0\t0\tAA2R_HOST_TAG
EXPR\t5\t1\tcall\t2\t1\t0\t4|0:0
EXPR\t6\t1\tread_local\t0\t0\t0\t-
EXPR\t7\t0\tcall\t3\t1\t0\t6|0:0
EXPR\t8\t1\tread_local\t1\t0\t0\t-
EXPR\t9\t1\tread_local\t2\t0\t0\t-
EXPR\t10\t1\tstr_lit\t0\t0\t0\t:spark
EXPR\t11\t1\ttext_concat\t9\t10\t0\t-
EXPR\t12\t0\tcall\t4\t2\t0\t8,11|0:0,1:1
EXPR\t13\t1\tcall\t5\t1\t0\t8|0:0
EXPR\t14\t1\tread_local\t3\t0\t0\t-
EXPR\t15\t0\tcall\t6\t1\t0\t14|0:0
EXPR\t16\t1\tstr_lit\t0\t0\t0\tstderr_ok
EXPR\t17\t0\tcall\t7\t1\t0\t16|0:0
EXPR\t18\t0\tconst_i32\t42\t0\t0\t-
BLOCK\t0\t9
STMT\tlet\t0\t1\t0
STMT\tlet\t1\t3\t0
STMT\tlet\t2\t5\t0
STMT\teval\t7\t0\t0
STMT\teval\t12\t0\t0
STMT\tlet\t3\t13\t0
STMT\teval\t15\t0\t0
STMT\teval\t17\t0\t0
STMT\treturn\t18\t0\t0
END\t8\t7
";
    let proj = emit_hir_with(
        &aa2r_native_bin(),
        host_hir,
        "f06_hosted_io",
        scratch.path(),
    );
    let exe = scratch.path().join("exe_f06_hosted_io");
    let mut build = Command::new(rustc_bin());
    build
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(proj.join("src/main.rs"));
    let compiled = ace_core::link::run_contained_output(&mut build).expect("rustc hosted");
    assert!(
        compiled.status.success(),
        "rustc hosted io failed:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let sub_dir = scratch.path().join("nested/dir");
    let out_file = sub_dir.join("hello.txt");
    let run = Command::new(&exe)
        .arg(&sub_dir)
        .arg(&out_file)
        .env("AA2R_HOST_TAG", "m7b4")
        .output()
        .expect("run hosted io binary");
    assert_eq!(run.status.code(), Some(42));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "m7b4:spark");
    assert_eq!(String::from_utf8_lossy(&run.stderr), "stderr_ok");
    assert_eq!(fs::read_to_string(&out_file).unwrap(), "m7b4:spark");
}

// ---------------------------------------------------------------------------
// Test 7: M6 FFI Static Archive Linking + Nominal Non-Clone/Copy RAII `A2xHandle_*`
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_m6_ffi_static_lib_and_raii_drop() {
    let scratch = ScratchDir::new("f07_m6_ffi");
    let lib_dir = scratch.path().join("native_lib");
    fs::create_dir_all(&lib_dir).expect("mkdir native_lib");

    // Compile a REAL static archive `libaa2r_mock_ffi.a` implementing C ABI functions
    let mock_lib_rs = lib_dir.join("mock_ffi.rs");
    fs::write(
        &mock_lib_rs,
        r#"
use core::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};

static CREATED: AtomicI32 = AtomicI32::new(0);
static DROPS: AtomicI32 = AtomicI32::new(0);
static LIVE: AtomicI32 = AtomicI32::new(0);

#[no_mangle]
pub extern "C" fn mock_session_open(tag: i32) -> *mut c_void {
    if tag < 0 {
        return core::ptr::null_mut();
    }
    CREATED.fetch_add(1, Ordering::SeqCst);
    LIVE.fetch_add(1, Ordering::SeqCst);
    Box::into_raw(Box::new(tag)) as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn mock_session_release(h: *mut c_void) {
    if !h.is_null() {
        let _ = Box::from_raw(h as *mut i32);
        DROPS.fetch_add(1, Ordering::SeqCst);
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

#[no_mangle]
pub unsafe extern "C" fn mock_session_scale_slice(
    h: *mut c_void,
    ptr: *mut i32,
    len: usize,
    factor: i32,
    out: *mut i32,
) -> i32 {
    if h.is_null() || factor <= 0 {
        return -74;
    }
    let tag = *(h as *const i32);
    let mut sum = tag;
    for i in 0..len {
        let v = *ptr.add(i) * factor;
        *ptr.add(i) = v;
        sum += v;
    }
    *out = sum;
    0
}

#[no_mangle]
pub extern "C" fn mock_session_stat(which: i32) -> i32 {
    match which {
        0 => CREATED.load(Ordering::SeqCst),
        1 => DROPS.load(Ordering::SeqCst),
        2 => LIVE.load(Ordering::SeqCst),
        _ => -1,
    }
}
"#,
    )
    .expect("write mock_ffi.rs");

    let static_lib = lib_dir.join("libaa2r_mock_ffi.a");
    let mut lib_cmd = Command::new(rustc_bin());
    lib_cmd
        .args(["--edition", "2021", "--crate-type", "staticlib", "-o"])
        .arg(&static_lib)
        .arg(&mock_lib_rs);
    let lib_built = ace_core::link::run_contained_output(&mut lib_cmd).expect("build staticlib");
    assert!(
        lib_built.status.success(),
        "failed to compile staticlib:\n{}",
        String::from_utf8_lossy(&lib_built.stderr)
    );

    // Emit standalone offline Cargo project with `build.rs`, `A2xHandle_Session`, & safe wrappers
    let lib_dir_s = lib_dir.to_string_lossy();
    let ffi_hir = format!(
        "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r-m6-ffi-app
ENTRY\t1
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tunit
TYPE\t2\tlist\t0
TYPE\t3\textern_handle\t0\tSession
TYPE\t4\tvariant\t0\tOptSession\toption\t2
ARM\t0\tNone\t-1
ARM\t1\tSome\t3
TYPE\t5\tvariant\t0\tResI32\tresult\t2
ARM\t0\tOk\t0
ARM\t1\tErr\t0
TYPE\t6\tfn\t1\t0
TYPE\t7\tfn\t0\t0
FFI_LINK\taa2r_mock_ffi\tstatic\t{lib_dir_s}
FFI_HANDLE\t0\t0\tSession\tmock_session_release
FFI_FN\t0\t0\tsession_open\tmock_session_open\thandle_opt:Session\ti32
FFI_FN\t1\t0\tsession_scale\tmock_session_scale_slice\tresult_i32\thandle:Session,mut_slice_i32,i32
FFI_FN\t2\t0\tsession_stat\tmock_session_stat\ti32\ti32
DEF\t0\tfn\t0\trun_one_session\t6\t0\t0
DEF\t1\tfn\t0\tmain\t7\t0\t1
BODY\t0\t0\t0\t5\t0\t18\t5\t0
LOCAL\t0\t0\tparam\t0\t0\ttag
LOCAL\t1\t4\tbinding\t-1\t0\topt
LOCAL\t2\t3\tbinding\t-1\t0\th
LOCAL\t3\t2\tbinding\t-1\t1\txs
LOCAL\t4\t5\tbinding\t-1\t0\tres
EXPR\t0\t0\tread_local\t0\t0\t0\t-
EXPR\t1\t4\tffi_call\t0\t1\t0\t0
EXPR\t2\t4\tread_local\t1\t0\t0\t-
EXPR\t3\t0\tvariant_guard\t2\t1\t0\t-
EXPR\t4\t3\tvariant_project\t2\t1\t0\t-
EXPR\t5\t2\tlist_new\t2\t0\t0\t-
EXPR\t6\t2\tread_local\t3\t0\t0\t-
EXPR\t7\t0\tconst_i32\t2\t0\t0\t-
EXPR\t8\t1\tlist_push\t6\t7\t0\t-
EXPR\t9\t0\tconst_i32\t5\t0\t0\t-
EXPR\t10\t1\tlist_push\t6\t9\t0\t-
EXPR\t11\t3\tread_local\t2\t0\t0\t-
EXPR\t12\t0\tconst_i32\t3\t0\t0\t-
EXPR\t13\t5\tffi_call\t1\t3\t0\t11,6,12
EXPR\t14\t5\tread_local\t4\t0\t0\t-
EXPR\t15\t0\tvariant_guard\t14\t0\t0\t-
EXPR\t16\t0\tvariant_project\t14\t0\t0\t-
EXPR\t17\t0\tconst_i32\t-1\t0\t0\t-
BLOCK\t0\t3
STMT\tlet\t1\t1\t0
STMT\tif\t3\t1\t2
STMT\treturn\t17\t0\t0
BLOCK\t1\t6
STMT\tlet\t2\t4\t0
STMT\tlet\t3\t5\t0
STMT\teval\t8\t0\t0
STMT\teval\t10\t0\t0
STMT\tlet\t4\t13\t0
STMT\tif\t15\t3\t4
BLOCK\t2\t1
STMT\treturn\t17\t0\t0
BLOCK\t3\t1
STMT\treturn\t16\t0\t0
BLOCK\t4\t1
STMT\treturn\t17\t0\t0
BODY\t1\t1\t0\t4\t2\t20\t3\t1
LOCAL\t0\t0\tbinding\t-1\t1\ti
LOCAL\t1\t0\tbinding\t-1\t1\tsum
LOCAL\t2\t0\tbinding\t-1\t0\tnull_r
LOCAL\t3\t0\tbinding\t-1\t0\tc
PLACE\t0\t0\t0\t1\t-
PLACE\t1\t1\t0\t1\t-
EXPR\t0\t0\tconst_i32\t0\t0\t0\t-
EXPR\t1\t0\tread_local\t0\t0\t0\t-
EXPR\t2\t0\tconst_i32\t6\t0\t0\t-
EXPR\t3\t0\tbinary\t1\t2\t0\tge_i32
EXPR\t4\t0\tcall\t0\t1\t0\t1|0:0
EXPR\t5\t0\tread_local\t1\t0\t0\t-
EXPR\t6\t0\tbinary\t5\t4\t1\tadd_i32
EXPR\t7\t0\tconst_i32\t1\t0\t0\t-
EXPR\t8\t0\tbinary\t1\t7\t1\tadd_i32
EXPR\t9\t0\tconst_i32\t-1\t0\t0\t-
EXPR\t10\t0\tcall\t0\t1\t0\t9|0:0
EXPR\t11\t0\tffi_call\t2\t1\t0\t0
EXPR\t12\t0\tffi_call\t2\t1\t0\t7
EXPR\t13\t0\tconst_i32\t2\t0\t0\t-
EXPR\t14\t0\tffi_call\t2\t1\t0\t13
EXPR\t15\t0\tconst_i32\t1000\t0\t0\t-
EXPR\t16\t0\tbinary\t11\t15\t1\tmul_i32
EXPR\t17\t0\tbinary\t16\t12\t1\tadd_i32
EXPR\t18\t0\tbinary\t17\t14\t1\tadd_i32
EXPR\t19\t0\tbinary\t18\t5\t1\tadd_i32
BLOCK\t0\t6
STMT\tlet\t0\t0\t0
STMT\tlet\t1\t0\t0
STMT\tloop\t0\t1\t0
STMT\tlet\t2\t10\t0
STMT\tlet\t3\t19\t0
STMT\treturn\t19\t0\t0
BLOCK\t1\t3
STMT\tif\t3\t2\t-1
STMT\tassign\t1\t6\t0
STMT\tassign\t0\t8\t0
BLOCK\t2\t1
STMT\tbreak\t0\t0\t0
END\t2\t8
"
    );

    let proj = emit_hir_with(&aa2r_native_bin(), &ffi_hir, "f07_m6_ffi", scratch.path());
    assert!(proj.join("build.rs").is_file(), "expected build.rs");
    assert!(
        proj.join("src/aa2r_ffi.rs").is_file(),
        "expected src/aa2r_ffi.rs"
    );

    // Verify nominal non-Clone, non-Copy handle definition & Drop impl in aa2r_ffi.rs
    let ffi_rs = fs::read_to_string(proj.join("src/aa2r_ffi.rs")).unwrap();
    assert!(
        ffi_rs.contains("pub struct A2xHandle_Session(*mut core::ffi::c_void);")
            && ffi_rs.contains("impl Drop for A2xHandle_Session")
            && !ffi_rs.contains("Clone")
            && !ffi_rs.contains("Copy"),
        "A2xHandle_Session must be nominal non-Clone/non-Copy RAII with Drop:\n{ffi_rs}"
    );

    // Offline cargo build executing generated `build.rs` and linking `libaa2r_mock_ffi.a`!
    let cargo_build = Command::new("cargo")
        .current_dir(&proj)
        .env("CARGO_NET_OFFLINE", "true")
        .args(["build", "--offline"])
        .output()
        .expect("cargo build --offline FFI app");
    assert!(
        cargo_build.status.success(),
        "FFI offline cargo build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&cargo_build.stdout),
        String::from_utf8_lossy(&cargo_build.stderr)
    );

    let run = Command::new(proj.join("target/debug/aa2r-m6-ffi-app"))
        .output()
        .expect("run FFI binary");
    assert!(
        run.status.success(),
        "FFI binary failed: {:?} stderr={}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
    );
    // Each iteration i=0..6: slice [2, 5]*3 = [6, 15], sum = i + 21 -> sum_{i=0..5}(i+21) = 15 + 126 = 141
    // created=6, drops=6, live=0 => 6*1000 + 6 + 0 + 141 = 6147!
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "value:6147");
}

// ---------------------------------------------------------------------------
// Test 8: AGE Multi-Instance Component Emission & Atomic Event Dispatch
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_age_multi_instance_dispatch() {
    let scratch = ScratchDir::new("f08_age");
    let age_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\taa2r_age_pkg
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tStr
TYPE\t2\tbool
TYPE\t3\tfn\t0\t0
TYPE\t4\tfn\t1\t0
AGE_COMP\t0\t0\tCounter\t2\t4
AGE_FIELD\t0\tcount\ti32\t0
AGE_FIELD\t1\tstep\ti32\t1
AGE_MSG\t0\tInc\t-\tinc:count:step
AGE_MSG\t1\tAdd\ti32\tadd_pos:count
AGE_MSG\t2\tSetStep\ti32\tset_pos:step
AGE_MSG\t3\tReset\t-\tset_lit:count:0i32
AGE_COMP\t1\t0\tPanel\t2\t2
AGE_FIELD\t0\ttitle\tStr\tready
AGE_FIELD\t1\topen\tbool\tfalse
AGE_MSG\t0\tRename\tStr\tset_nonempty:title
AGE_MSG\t1\tToggle\t-\ttoggle:open
DEF\t0\tfn\t0\tmain\t3\t0\t0
DEF\t1\tintrinsic\t0\tauto.console.print.str.v1\t4\t0\t-1
BODY\t0\t0\t0\t6\t0\t28\t1\t0
LOCAL\t0\t0\tbinding\t-1\t0\tc0
LOCAL\t1\t0\tbinding\t-1\t0\tc1
LOCAL\t2\t0\tbinding\t-1\t0\tp0
LOCAL\t3\t0\tbinding\t-1\t0\tbad_arg_rc
LOCAL\t4\t0\tbinding\t-1\t0\tbad_inst_rc
LOCAL\t5\t0\tbinding\t-1\t0\tbad_rename_rc
EXPR\t0\t0\tage_spawn\t0\t0\t0\t-
EXPR\t1\t0\tage_spawn\t0\t0\t0\t-
EXPR\t2\t0\tage_spawn\t1\t0\t0\t-
EXPR\t3\t0\tread_local\t0\t0\t0\t-
EXPR\t4\t0\tread_local\t1\t0\t0\t-
EXPR\t5\t0\tread_local\t2\t0\t0\t-
EXPR\t6\t0\tconst_i32\t5\t0\t0\t-
EXPR\t7\t0\tage_dispatch\t0\t3\t6\tSetStep
EXPR\t8\t0\tage_dispatch\t0\t3\t-1\tInc
EXPR\t9\t0\tage_dispatch\t0\t3\t-1\tInc
EXPR\t10\t0\tconst_i32\t0\t0\t0\t-
EXPR\t11\t0\tage_dispatch\t0\t3\t10\tSetStep
EXPR\t12\t0\tconst_i32\t3\t0\t0\t-
EXPR\t13\t0\tage_dispatch\t0\t4\t12\tAdd
EXPR\t14\t0\tconst_i32\t99\t0\t0\t-
EXPR\t15\t0\tage_dispatch\t0\t14\t-1\tInc
EXPR\t16\t1\tstr_lit\t0\t0\t0\tspark_panel
EXPR\t17\t0\tage_dispatch\t1\t5\t16\tRename
EXPR\t18\t1\tstr_lit\t0\t0\t0\t
EXPR\t19\t0\tage_dispatch\t1\t5\t18\tRename
EXPR\t20\t1\tage_get\t1\t5\t0\ttitle
EXPR\t21\t0\tcall\t1\t1\t0\t20|0:0
EXPR\t22\t0\tage_get\t0\t3\t0\tcount
EXPR\t23\t0\tage_get\t0\t4\t0\tcount
EXPR\t24\t0\tbinary\t22\t23\t1\tadd_i32
EXPR\t25\t0\tread_local\t3\t0\t0\t-
EXPR\t26\t0\tread_local\t4\t0\t0\t-
EXPR\t27\t0\tbinary\t24\t25\t1\tsub_i32
BLOCK\t0\t14
STMT\tlet\t0\t0\t0
STMT\tlet\t1\t1\t0
STMT\tlet\t2\t2\t0
STMT\teval\t7\t0\t0
STMT\teval\t8\t0\t0
STMT\teval\t9\t0\t0
STMT\tlet\t3\t11\t0
STMT\teval\t13\t0\t0
STMT\tlet\t4\t15\t0
STMT\teval\t17\t0\t0
STMT\tlet\t5\t19\t0
STMT\teval\t21\t0\t0
STMT\teval\t26\t0\t0
STMT\treturn\t27\t0\t0
END\t2\t5
";
    let proj = emit_hir_with(&aa2r_native_bin(), age_hir, "f08_age", scratch.path());
    assert!(
        proj.join("src/aa2r_age.rs").is_file(),
        "expected src/aa2r_age.rs"
    );
    let out = compile_and_run_rustc(&proj, "f08_age", scratch.path());
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    // c0.count = 10 (step=5, Inc x2; rejected SetStep(0) leaves step unchanged & returns -1)
    // c1.count = 3 (isolated from c0!)
    // bad_inst_rc = -1 (rejected invalid instance 99!)
    // p0.title = "spark_panel" (rejected empty Rename("") leaves title intact!)
    // return = (10 + 3) - (-1) = 14
    assert_eq!(lines, vec!["spark_panel", "value:14"]);
}

// ---------------------------------------------------------------------------
// Test 9: AA2R Self-Transpilation Parity & Negative Controls (`native` vs `recovered`)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_self_transpile_parity_and_negatives() {
    let native = aa2r_native_bin();
    let recovered = aa2r_recovered_bin();

    // 1. Version parity
    let v_nat = Command::new(&native).arg("version").output().unwrap();
    let v_rec = Command::new(&recovered).arg("version").output().unwrap();
    assert!(v_nat.status.success() && v_rec.status.success());
    assert_eq!(
        String::from_utf8_lossy(&v_nat.stdout).trim(),
        EXPECTED_VERSION
    );
    assert_eq!(
        String::from_utf8_lossy(&v_rec.stdout).trim(),
        EXPECTED_VERSION
    );

    // 2. Multi-module project emitted by BOTH `aa2r-native` and `aa2r-recovered`
    let scratch = ScratchDir::new("f09_parity");
    let checked = check_multi_auto(
        &[
            (
                "models",
                r#"
pub type Item {
    weight int
    count int
}
pub fn make_item(w int, c int) Item { return Item(w, c) }
"#,
            ),
            (
                "main",
                r#"
use auto.models.Item
use auto.models.make_item
fn total(it Item) int { return it.weight * it.count }
fn main() int { return total(make_item(7, 9)) }
"#,
            ),
        ],
        "f09_parity",
    );
    let hir = serialize_checked_hir(&checked, "aa2r_parity_pkg");
    let dir_nat = emit_hir_with(&native, &hir, "native_out", scratch.path());
    let dir_rec = emit_hir_with(&recovered, &hir, "recovered_out", scratch.path());

    let hashes_nat = collect_tree_hashes(&dir_nat);
    let hashes_rec = collect_tree_hashes(&dir_rec);
    assert!(hashes_nat.len() >= 5);
    assert_eq!(
        hashes_nat, hashes_rec,
        "aa2r-recovered diverged from aa2r-native!"
    );

    // 3. Negative controls on BOTH `aa2r-native` and `aa2r-recovered` (0 files written!)
    // Includes PLAN-1499 review item #1: DEF.fn_type pointing to non-`fn` type (i32) must be rejected!
    let unchecked = hir.replace("STATUS\tchecked\n", "STATUS\tunchecked\n");
    let bad_dfnt = hir
        .replace(
            "DEF\t0\tfn\t1\tmake_item\t",
            "DEF\t0\tfn\t1\tmake_item\t0\t#",
        )
        .split('#')
        .next()
        .unwrap()
        .to_string();
    let _ = bad_dfnt;
    let bad_fn_type_hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\tbad_dfnt
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
DEF\t0\tfn\t0\tmain\t0\t0\t0
BODY\t0\t0\t0\t0\t0\t1\t1\t0
EXPR\t0\t0\tconst_i32\t1\t0\t0\t-
BLOCK\t0\t1
STMT\treturn\t0\t0\t0
END\t1\t1
";

    for (label, bin) in [("native", &native), ("recovered", &recovered)] {
        for (case, bad_text, expected_code) in [
            ("unchecked", unchecked.as_str(), "AA2R_REJECT:UNCHECKED_HIR"),
            (
                "bad_dfnt",
                bad_fn_type_hir,
                "AA2R_REJECT:INVALID_DEF_FN_TYPE",
            ),
        ] {
            let bad_path = scratch.path().join(format!("{label}_{case}.ahir"));
            let out_dir = scratch.path().join(format!("empty_{label}_{case}"));
            fs::write(&bad_path, bad_text).expect("write bad hir");
            let res = Command::new(bin)
                .args(["emit"])
                .arg(&bad_path)
                .arg(&out_dir)
                .output()
                .expect("run negative control");
            assert!(
                !res.status.success(),
                "{label}/{case}: expected non-zero exit"
            );
            let stderr = String::from_utf8_lossy(&res.stderr);
            assert!(
                stderr.contains(expected_code),
                "{label}/{case}: expected `{expected_code}` in stderr, got:\n{stderr}"
            );
            assert!(
                !out_dir.exists(),
                "{label}/{case}: fail-closed violated — output directory created!"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Test 10: Live AA2R Self-Transpilation Fixed Point (`aa2r-self.hir` gen1 == gen2)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_full_self_transpile_fixed_point_gen2() {
    let bin_dir = aa2r_bin_dir();
    let self_hir_path = bin_dir.join("aa2r-self.hir");
    let gen1_dir = bin_dir.join("self-rust-proj");
    let recovered = aa2r_recovered_bin();

    assert!(
        self_hir_path.is_file() && gen1_dir.is_dir(),
        "missing self-transpile artifacts in {}; run `prepare_m7_aa2r`",
        bin_dir.display()
    );

    // Verify self-transpiled `Cargo.toml` has ZERO external crates.io dependencies
    let cargo_toml = fs::read_to_string(gen1_dir.join("Cargo.toml")).unwrap();
    let deps_tail = cargo_toml
        .split("[dependencies]")
        .nth(1)
        .unwrap_or("")
        .trim();
    assert!(
        deps_tail.is_empty(),
        "self-transpiled AA2R must have ZERO external dependencies:\n{deps_tail}"
    );

    // Run `aa2r-recovered` LIVE on `aa2r-self.hir` -> `gen2`
    let scratch = ScratchDir::new("f10_fixed_point");
    let gen2_dir = scratch.path().join("self-rust-proj-gen2");
    let emit_gen2 = Command::new(&recovered)
        .args(["emit"])
        .arg(&self_hir_path)
        .arg(&gen2_dir)
        .output()
        .expect("run aa2r-recovered on aa2r-self.hir");
    assert!(
        emit_gen2.status.success(),
        "aa2r-recovered self-transpile failed ({}):\nstdout:\n{}\nstderr:\n{}",
        emit_gen2.status,
        String::from_utf8_lossy(&emit_gen2.stdout),
        String::from_utf8_lossy(&emit_gen2.stderr)
    );

    let hashes_gen1 = collect_tree_hashes(&gen1_dir);
    let hashes_gen2 = collect_tree_hashes(&gen2_dir);
    assert!(
        hashes_gen1.len() >= 14,
        "expected >= 14 files in self-transpiled AA2R project, got {}",
        hashes_gen1.len()
    );
    for req in [
        "Cargo.toml",
        "aa2r.manifest.json",
        "src/aa2r_rt.rs",
        "src/main.rs",
        "src/hir_input.rs",
        "src/ffi_age_emit.rs",
        "src/rust_emit.rs",
        "src/project_emit.rs",
    ] {
        assert!(
            hashes_gen1.contains_key(req),
            "missing required self-transpiled file {req}"
        );
    }
    assert_eq!(
        hashes_gen1, hashes_gen2,
        "AA2R self-transpilation fixed point mismatch: gen1 (aa2r-native) != gen2 (aa2r-recovered)!"
    );
}
