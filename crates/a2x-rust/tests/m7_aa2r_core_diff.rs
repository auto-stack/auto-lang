//! PLAN-1499 (M7 A4): End-to-end differential, determinism, fail-closed, and
//! relocated offline Cargo build verification for the pure Auto `aa2r/` core
//! Rust transpiler compiled to a static Spark Linux ARM64 ELF64 binary.
//!
//! Zero Rust codegen in this test harness:
//!   Auto source -> real ACE frontend + verifier (`CheckedModule`)
//!               -> pure data serialization (`aa2r.checked-hir/1`)
//!               -> native pure-Auto `aa2r` ARM64 ELF64 binary
//!               -> standalone offline Rust project (`Cargo.toml` + `src/*.rs`)
//!               -> real offline `rustc` / `cargo build --offline`
//!               -> real binary execution
//!               -> compared against independent oracle AND Rust `ace-a2x-rust`!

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

// ---------------------------------------------------------------------------
// Locate prepared native Spark ARM64 `aa2r` static ELF64 binary
// ---------------------------------------------------------------------------

fn aa2r_bin() -> PathBuf {
    if let Some(p) = env::var_os("M7_AA2R_BIN") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_file(),
            "M7_AA2R_BIN points to missing binary: {}",
            pb.display()
        );
        return pb;
    }
    if let Some(base) = env::var_os("AUTO_PLAN_ARTIFACTS") {
        let pb = PathBuf::from(base).join("aa2r-bin/aa2r");
        if pb.is_file() {
            return pb;
        }
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1499/aa2r-bin/aa2r");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto aa2r binary not found; run `cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r`"
    );
    default_pb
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
        let path = base.join(format!("m7_aa2r_{tag}_{}_{id}", std::process::id()));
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
// Pure data serializer: `CheckedModule` -> `aa2r.checked-hir/1`
// (Zero Rust codegen — only faithful structural projection of Checked HIR.)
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

    // Pre-scan types and defs to register all modules deterministically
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
    let entry_def_id = entry_def_id.expect("CheckedModule must contain `main` function");

    // Map every TypeUse to a concrete type index (module.types + synthesized builtins)
    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let mut builtin_map: BTreeMap<&'static str, usize> = BTreeMap::new();
    let base_type_count = m.types.len();

    // First pass: register all TypeUse::Builtin occurrences across types, defs, bodies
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
                TypeKind::List { elem } => register_ty(*elem),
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
                .expect("builtin registered in pass 1"),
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

    // Emit module types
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
                let etid = resolve_ty(*elem);
                out.push_str(&format!("TYPE\t{tid}\tlist\t{etid}\n"));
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
            TypeKind::Function(sig) | TypeKind::Closure(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
            }
            other => panic!("unsupported TypeKind in M7 A4 core suite: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
    }

    // Emit DEFs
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
                    "DEF\t{did}\tintrinsic\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
        }
    }

    // Emit BODY records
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
                other => panic!("unsupported ExprKind in M7 A4 core suite: {other:?}"),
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
                    Stmt::Loop { id, body, .. } => {
                        out.push_str(&format!("STMT\tloop\t{}\t{}\t0\n", id.0, body.0));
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
// Compile Auto source -> CheckedModule (single-module or multi-module)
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

// ---------------------------------------------------------------------------
// Differential runners: Pure Auto AA2R leg vs Rust `ace-a2x-rust` leg
// ---------------------------------------------------------------------------

fn run_aa2r_leg(checked: &CheckedModule, tag: &str, scratch: &Path) -> (String, PathBuf) {
    let hir_text = serialize_checked_hir(checked, &format!("aa2r_{tag}"));
    let hir_path = scratch.join(format!("{tag}.ahir"));
    let proj_dir = scratch.join(format!("aa2r_proj_{tag}"));
    fs::write(&hir_path, &hir_text).expect("write .ahir");

    let emit_out = Command::new(aa2r_bin())
        .args(["emit"])
        .arg(&hir_path)
        .arg(&proj_dir)
        .output()
        .expect("spawn pure Auto aa2r binary");
    assert!(
        emit_out.status.success(),
        "{tag}: aa2r emit failed ({}):\nstdout:\n{}\nstderr:\n{}\nhir:\n{}",
        emit_out.status,
        String::from_utf8_lossy(&emit_out.stdout),
        String::from_utf8_lossy(&emit_out.stderr),
        hir_text
    );
    assert!(
        proj_dir.join("Cargo.toml").is_file(),
        "{tag}: missing Cargo.toml"
    );
    assert!(
        proj_dir.join("src/main.rs").is_file(),
        "{tag}: missing src/main.rs"
    );
    assert!(
        proj_dir.join("src/aa2r_rt.rs").is_file(),
        "{tag}: missing src/aa2r_rt.rs"
    );
    assert!(
        proj_dir.join("aa2r.manifest.json").is_file(),
        "{tag}: missing aa2r.manifest.json"
    );

    let exe = scratch.join(format!("aa2r_exe_{tag}"));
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

    let run = Command::new(&exe)
        .output()
        .expect("run AA2R compiled binary");
    assert!(
        run.status.success(),
        "{tag}: AA2R binary exited non-zero: {:?} stderr={}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
    );
    (String::from_utf8_lossy(&run.stdout).into_owned(), proj_dir)
}

fn run_reference_a2x_rust_leg(checked: &CheckedModule, tag: &str, scratch: &Path) -> String {
    let view = SemanticView::from_checked(checked)
        .unwrap_or_else(|e| panic!("{tag}: reference SemanticView failed: {e:?}"));
    let prog = lower_language_program(&view, "main")
        .unwrap_or_else(|e| panic!("{tag}: reference lower_language_program failed: {e:?}"));
    let cfg = canonical_execution_config(tag, 0, None, false, false);
    let fset = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");
    let ref_dir = scratch.join(format!("ref_a2x_{tag}"));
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
        "{tag}: rustc failed on reference ace-a2x-rust:\nstderr:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(&exe).output().expect("run ref binary");
    assert!(
        run.status.success(),
        "{tag}: reference binary failed: {:?} stderr={}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout).into_owned()
}

fn assert_diff_single(tag: &str, src: &str, expected_lines: &[&str]) -> PathBuf {
    let scratch = ScratchDir::new(tag);
    let checked = check_single_auto(src, tag);
    let (aa2r_out, _proj_dir) = run_aa2r_leg(&checked, tag, scratch.path());
    let ref_out = run_reference_a2x_rust_leg(&checked, tag, scratch.path());

    let aa2r_lines: Vec<&str> = aa2r_out.lines().map(str::trim).collect();
    let ref_lines: Vec<&str> = ref_out.lines().map(str::trim).collect();
    assert_eq!(
        aa2r_lines, expected_lines,
        "{tag}: AA2R output diverged from independent oracle"
    );
    assert_eq!(
        aa2r_lines, ref_lines,
        "{tag}: AA2R output diverged from Rust ace-a2x-rust reference"
    );
    scratch.path().to_path_buf()
}

// ---------------------------------------------------------------------------
// Group 1 (Cases 1–4): Arithmetic, Exact Scalars, Boundary, Short-Circuit
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_arithmetic_and_scalars() {
    // Case 1: i32 arithmetic, precedence, unary negation, modulo
    assert_diff_single(
        "c01_arith_i32",
        r#"
fn main() int {
    let a = (17 + 25) * 3 - 40 / 5
    let b = -a + 130
    return b * 2 + (29 % 6)
}
"#,
        &["value:29"],
    );

    // Case 2: exact scalar types i64, u32, u64, f64, casts, bitwise ops
    assert_diff_single(
        "c02_scalars_exact",
        r#"
fn main() int {
    let big = 1000000000i64 * 3i64 + 42i64
    let lo = (big - 3000000000i64).to(i32)
    let u = 15u32 + 27u32
    let bits = (0xF0 & 0x3C) | (0x03 ^ 0x05)
    let f = 2.5 + 3.5
    print(f)
    return lo + u.to(i32) + bits
}
"#,
        &["6", "value:138"],
    );
}

#[test]
fn m7_aa2r_core_boundary_and_short_circuit() {
    // Case 3: i32::MIN boundary literal & comparisons
    assert_diff_single(
        "c03_i32_min_cmp",
        r#"
fn main() int {
    let min_v = -2147483647 - 1
    var score = 0
    if min_v < 0 { score = score + 1 }
    if min_v <= min_v { score = score + 2 }
    if 0 > min_v { score = score + 4 }
    if 0 >= min_v { score = score + 8 }
    if min_v == (-2147483647 - 1) { score = score + 16 }
    if min_v != 0 { score = score + 32 }
    return score
}
"#,
        &["value:63"],
    );

    // Case 4: short-circuit && and || prevent RHS div-by-zero trap
    assert_diff_single(
        "c04_short_circuit",
        r#"
fn boom(x int) bool {
    return (10 / x) > 0
}
fn main() int {
    var acc = 0
    if false && boom(0) { acc = acc + 100 }
    if true || boom(0) { acc = acc + 11 }
    if true && boom(2) { acc = acc + 22 }
    if false || boom(5) { acc = acc + 33 }
    return acc
}
"#,
        &["value:66"],
    );
}

// ---------------------------------------------------------------------------
// Group 2 (Cases 5–10): Overflow & Div/Rem-by-Zero Trap Parity
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_overflow_trap_parity() {
    // Case 5: i32 add overflow
    assert_diff_single(
        "c05_trap_add_ovf",
        r#"
fn add_one(x int) int { return x + 1 }
fn main() int { return add_one(2147483647) }
"#,
        &["trap:Overflow"],
    );

    // Case 6: i32 sub overflow
    assert_diff_single(
        "c06_trap_sub_ovf",
        r#"
fn sub_one(x int) int { return x - 1 }
fn main() int { return sub_one(-2147483647 - 1) }
"#,
        &["trap:Overflow"],
    );

    // Case 7: i32 mul overflow
    assert_diff_single(
        "c07_trap_mul_ovf",
        r#"
fn sq(x int) int { return x * x }
fn main() int { return sq(100000) }
"#,
        &["trap:Overflow"],
    );
}

#[test]
fn m7_aa2r_core_div_rem_trap_parity() {
    // Case 8: i32 div by zero
    assert_diff_single(
        "c08_trap_div_zero",
        r#"
fn div_it(a int, b int) int { return a / b }
fn main() int { return div_it(42, 0) }
"#,
        &["trap:DivByZero"],
    );

    // Case 9: i32 rem by zero
    assert_diff_single(
        "c09_trap_rem_zero",
        r#"
fn rem_it(a int, b int) int { return a % b }
fn main() int { return rem_it(42, 0) }
"#,
        &["trap:RemByZero"],
    );

    // Case 10: i32::MIN / -1 division overflow
    assert_diff_single(
        "c10_trap_div_min_neg1",
        r#"
fn div_it(a int, b int) int { return a / b }
fn main() int { return div_it(-2147483647 - 1, -1) }
"#,
        &["trap:DivOverflow"],
    );
}

// ---------------------------------------------------------------------------
// Group 3 (Cases 11–12): Safe Rust Reserved-Keyword Escaping
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_keyword_escaping() {
    // Case 11: functions, params, and locals named after Rust keywords
    let src_kw_fn = r#"
fn match(ref int, trait int, unsafe int) int {
    let box = ref + trait
    let crate = unsafe * 2
    let become = box + crate
    return become
}

fn dyn(async int, where int) int {
    return match(async, where, 5)
}

fn main() int {
    return dyn(10, 20)
}
"#;
    let scratch = ScratchDir::new("c11_kw_fn");
    let checked = check_single_auto(src_kw_fn, "c11_kw_fn");
    let (aa2r_out, proj_dir) = run_aa2r_leg(&checked, "c11_kw_fn", scratch.path());
    let ref_out = run_reference_a2x_rust_leg(&checked, "c11_kw_fn", scratch.path());
    assert_eq!(aa2r_out.trim(), "value:40");
    assert_eq!(aa2r_out, ref_out);
    let emitted_main = fs::read_to_string(proj_dir.join("src/main.rs")).unwrap();
    assert!(
        emitted_main.contains("pub fn r#match(")
            && emitted_main.contains("r#ref")
            && emitted_main.contains("r#unsafe")
            && emitted_main.contains("aa2r_kw_crate")
            && emitted_main.contains("r#become"),
        "expected deterministic Rust keyword escaping in emitted main.rs:\n{emitted_main}"
    );

    // Case 12: record fields named after Rust keywords (`match`, `ref`, `where`, `struct`)
    let src_kw_rec = r#"
type Item {
    match int
    ref int
    where int
    struct int
}

fn sum_item(it Item) int {
    return it.match + it.ref + it.where + it.struct
}

fn main() int {
    var it = Item(10, 20, 30, 40)
    it.match = it.match + 5
    return sum_item(it)
}
"#;
    let scratch2 = ScratchDir::new("c12_kw_rec");
    let checked2 = check_single_auto(src_kw_rec, "c12_kw_rec");
    let (aa2r_out2, proj_dir2) = run_aa2r_leg(&checked2, "c12_kw_rec", scratch2.path());
    let ref_out2 = run_reference_a2x_rust_leg(&checked2, "c12_kw_rec", scratch2.path());
    assert_eq!(aa2r_out2.trim(), "value:105");
    assert_eq!(aa2r_out2, ref_out2);
    let emitted_main2 = fs::read_to_string(proj_dir2.join("src/main.rs")).unwrap();
    assert!(
        emitted_main2.contains("pub r#match: i32")
            && emitted_main2.contains("pub r#ref: i32")
            && emitted_main2.contains("pub r#where: i32")
            && emitted_main2.contains("pub r#struct: i32"),
        "expected keyword-escaped struct fields in main.rs:\n{emitted_main2}"
    );

    // Case 12b: Checked HIR identifiers named `type` / `mod` / `impl` / `move` also escape cleanly
    let kw_hir = serialize_checked_hir(&checked2, "aa2r_kw_type")
        .replace("FIELD\t0\tmatch\t", "FIELD\t0\ttype\t")
        .replace("FIELD\t1\tref\t", "FIELD\t1\timpl\t")
        .replace("FIELD\t2\twhere\t", "FIELD\t2\tmove\t")
        .replace("FIELD\t3\tstruct\t", "FIELD\t3\tmod\t");
    let scratch3 = ScratchDir::new("c12b_kw_hir");
    let hir3 = scratch3.path().join("kw_type.ahir");
    let proj3 = scratch3.path().join("proj");
    fs::write(&hir3, &kw_hir).unwrap();
    let emit3 = Command::new(aa2r_bin())
        .args(["emit"])
        .arg(&hir3)
        .arg(&proj3)
        .output()
        .unwrap();
    assert!(emit3.status.success(), "c12b emit failed");
    let emitted3 = fs::read_to_string(proj3.join("src/main.rs")).unwrap();
    assert!(
        emitted3.contains("pub r#type: i32")
            && emitted3.contains("pub r#impl: i32")
            && emitted3.contains("pub r#move: i32")
            && emitted3.contains("pub r#mod: i32"),
        "expected r#type/r#impl/r#move/r#mod in emitted main.rs:\n{emitted3}"
    );
    let exe3 = scratch3.path().join("kw_type_exe");
    let build3 = Command::new(rustc_bin())
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe3)
        .arg(proj3.join("src/main.rs"))
        .output()
        .unwrap();
    assert!(
        build3.status.success(),
        "rustc failed on r#type/r#impl/r#move/r#mod:\n{}",
        String::from_utf8_lossy(&build3.stderr)
    );
    let run3 = Command::new(&exe3).output().unwrap();
    assert!(run3.status.success());
    assert_eq!(String::from_utf8_lossy(&run3.stdout).trim(), "value:105");
}

// ---------------------------------------------------------------------------
// Group 4 (Cases 13–16): Conditionals, Nested Loops, Break/Continue, Recursion
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_control_flow_loops() {
    // Case 13: if / else branching with mutable locals
    assert_diff_single(
        "c13_if_else",
        r#"
fn classify(n int) int {
    var res = 0
    if n < 0 {
        res = -1
    } else {
        if n == 0 {
            res = 0
        } else {
            if n < 10 {
                res = 1
            } else {
                res = 2
            }
        }
    }
    return res
}
fn main() int {
    return classify(-5) * 1000 + classify(0) * 100 + classify(7) * 10 + classify(42)
}
"#,
        &["value:-988"],
    );

    // Case 14: nested loops with break & continue
    assert_diff_single(
        "c14_loops_break_continue",
        r#"
fn main() int {
    var total = 0
    var i = 0
    for i < 10 {
        i = i + 1
        if i % 2 == 0 { continue }
        var j = 0
        for j < 10 {
            j = j + 1
            if j > i { break }
            total = total + i * j
        }
    }
    return total
}
"#,
        &["value:695"],
    );
}

#[test]
fn m7_aa2r_core_recursion() {
    // Case 15: recursion — Fibonacci & Euclidean GCD
    assert_diff_single(
        "c15_recursion_fib_gcd",
        r#"
fn fib(n int) int {
    if n <= 1 { return n }
    return fib(n - 1) + fib(n - 2)
}
fn gcd(a int, b int) int {
    if b == 0 { return a }
    return gcd(b, a % b)
}
fn main() int {
    return fib(12) * 100 + gcd(1071, 462)
}
"#,
        &["value:14421"],
    );

    // Case 16: mutual recursion
    assert_diff_single(
        "c16_mutual_recursion",
        r#"
fn is_even(n int) bool {
    if n == 0 { return true }
    return is_odd(n - 1)
}
fn is_odd(n int) bool {
    if n == 0 { return false }
    return is_even(n - 1)
}
fn main() int {
    var s = 0
    if is_even(14) { s = s + 10 }
    if is_odd(13) { s = s + 20 }
    if !is_even(9) { s = s + 4 }
    return s
}
"#,
        &["value:34"],
    );
}

// ---------------------------------------------------------------------------
// Group 5 (Cases 17–18): Records, Nested Field Updates, Mutable Params
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_records_and_updates() {
    // Case 17: record construction, field reads, in-place updates, value passing
    assert_diff_single(
        "c17_records_basic",
        r#"
type Point {
    x int
    y int
}

fn manhattan(a Point, b Point) int {
    var dx = a.x - b.x
    if dx < 0 { dx = -dx }
    var dy = a.y - b.y
    if dy < 0 { dy = -dy }
    return dx + dy
}

fn main() int {
    var p1 = Point(3, 4)
    var p2 = Point(10, 1)
    p1.x = p1.x + 2
    p2.y = p2.y + 8
    return manhattan(p1, p2)
}
"#,
        &["value:10"],
    );

    // Case 18: nested records + nested field path update + mut param
    assert_diff_single(
        "c18_records_nested_mut",
        r#"
type Vec2 {
    x int
    y int
}

type Rect {
    origin Vec2
    w int
    h int
}

fn area(r Rect) int {
    return r.w * r.h
}

fn main() int {
    var r = Rect(Vec2(2, 3), 10, 5)
    r.origin.x = 7
    r.h = r.h + 3
    return area(r) + r.origin.x * 10 + r.origin.y
}
"#,
        &["value:153"],
    );
}

// ---------------------------------------------------------------------------
// Group 6 (Cases 19–21): Enums, Option<T>, Result<T, E>, Pattern Dispatch
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_enums_option_result() {
    // Case 19: user enum with unit arms and payload arms + `is` match dispatch
    let src_enum = r#"
enum Shape {
    Empty
    Circle(int)
    Square(int)
}

fn score(s Shape) int {
    is s {
        Shape.Empty -> { return 0 }
        Shape.Circle(r) -> { return r * r * 3 }
        Shape.Square(side) -> { return side * side }
    }
}

fn main() int {
    let a = Shape.Empty
    let b = Shape.Circle(4)
    let c = Shape.Square(5)
    return score(a) + score(b) + score(c)
}
"#;
    let scratch = ScratchDir::new("c19_enum_match");
    let checked = check_single_auto(src_enum, "c19_enum_match");
    let (aa2r_out, proj_dir) = run_aa2r_leg(&checked, "c19_enum_match", scratch.path());
    let ref_out = run_reference_a2x_rust_leg(&checked, "c19_enum_match", scratch.path());
    assert_eq!(aa2r_out.trim(), "value:73");
    assert_eq!(aa2r_out, ref_out);
    let emitted = fs::read_to_string(proj_dir.join("src/main.rs")).unwrap();
    assert!(
        emitted.contains("pub enum Shape") && emitted.contains("match &("),
        "expected pub enum and match dispatch in emitted main.rs:\n{emitted}"
    );

    // Case 20: Option<T> (`?int`) Some/None creation & dispatch
    assert_diff_single(
        "c20_option_dispatch",
        r#"
fn safe_div(a int, b int) ?int {
    if b == 0 { return None }
    return Some(a / b)
}

fn unwrap_or(opt ?int, fallback int) int {
    is opt {
        Some(v) -> { return v }
        None -> { return fallback }
    }
}

fn main() int {
    let x = unwrap_or(safe_div(84, 2), -1)
    let y = unwrap_or(safe_div(10, 0), 7)
    return x + y
}
"#,
        &["value:49"],
    );

    // Case 21: Result<T, E> (`!int`) Ok/Err creation & dispatch
    assert_diff_single(
        "c21_result_dispatch",
        r#"
fn parse_pos(n int) Result<int, int> {
    if n < 0 { return Err(-n) }
    return Ok(n * 10)
}

fn eval_res(r Result<int, int>) int {
    is r {
        Ok(v) -> { return v }
        Err(e) -> { return e }
    }
}

fn main() int {
    return eval_res(parse_pos(6)) + eval_res(parse_pos(-9))
}
"#,
        &["value:69"],
    );
}

// ---------------------------------------------------------------------------
// Group 7 (Cases 22–23): Strings & Lists (including checked out-of-bounds)
// ---------------------------------------------------------------------------

#[test]
fn m7_aa2r_core_strings_and_lists() {
    // Case 22: String literals, concat, len, len_bytes, char_at, slice, print
    assert_diff_single(
        "c22_strings_ops",
        r#"
fn main() int {
    let a = "hello"
    let b = a + ", spark!"
    print(b)
    let sub = b.slice(0, 5)
    print(sub)
    let cp = b.char_at(0).to_codepoint()
    return b.len() * 100 + b.len_bytes() + cp
}
"#,
        &["hello, spark!", "hello", "value:1417"],
    );

    // Case 23a: List<int> new, push, len, get, set, remove, sum
    assert_diff_single(
        "c23_list_ops",
        r#"
fn sum_list(xs List<int>) int {
    var s = 0
    var i = 0
    for i < xs.len() {
        s = s + xs.get(i)
        i = i + 1
    }
    return s
}

fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    xs.push(30)
    xs.push(40)
    xs.set(1, 25)
    let removed = xs.remove(2)
    return sum_list(xs) + removed * 10 + xs.len()
}
"#,
        &["value:378"],
    );

    // Case 23b: List out-of-bounds checked index trap parity
    assert_diff_single(
        "c23b_list_oob_trap",
        r#"
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    return xs.get(5)
}
"#,
        &["trap:ListIndex"],
    );
}

// ---------------------------------------------------------------------------
// Group 8 (Case 24): Multi-Module `mod` / `pub` Layout
// ---------------------------------------------------------------------------

const MULTI_MODELS: &str = r#"
pub type Metric {
    base int
    scale int
}

pub enum Mode {
    Add
    Mul(int)
}

pub fn make_metric(base int, scale int) Metric {
    return Metric(base, scale)
}
"#;

const MULTI_MATH: &str = r#"
use auto.models.Metric
use auto.models.Mode

pub fn compute(m Metric, mode Mode) int {
    is mode {
        Mode.Add -> { return m.base + m.scale }
        Mode.Mul(k) -> { return m.base * m.scale * k }
    }
}
"#;

const MULTI_MAIN: &str = r#"
use auto.models.Metric
use auto.models.Mode
use auto.models.make_metric
use auto.math.compute

fn main() int {
    let m = make_metric(6, 7)
    let a = compute(m, Mode.Add)
    let b = compute(make_metric(3, 4), Mode.Mul(5))
    print(a)
    print(b)
    return a + b
}
"#;

#[test]
fn m7_aa2r_core_multi_module() {
    let scratch = ScratchDir::new("c24_multi_mod");
    let modules = [
        ("main", MULTI_MAIN),
        ("math", MULTI_MATH),
        ("models", MULTI_MODELS),
    ];
    let checked = check_multi_auto(&modules, "c24_multi_mod");
    let (aa2r_out, proj_dir) = run_aa2r_leg(&checked, "c24_multi_mod", scratch.path());
    let ref_out = run_reference_a2x_rust_leg(&checked, "c24_multi_mod", scratch.path());

    let aa2r_lines: Vec<&str> = aa2r_out.lines().map(str::trim).collect();
    let ref_lines: Vec<&str> = ref_out.lines().map(str::trim).collect();
    assert_eq!(aa2r_lines, vec!["13", "60", "value:73"]);
    assert_eq!(aa2r_lines, ref_lines);

    // Verify genuine multi-module Rust layout emitted by pure Auto aa2r!
    assert!(
        proj_dir.join("src/math.rs").is_file(),
        "missing src/math.rs"
    );
    assert!(
        proj_dir.join("src/models.rs").is_file(),
        "missing src/models.rs"
    );
    let main_rs = fs::read_to_string(proj_dir.join("src/main.rs")).unwrap();
    assert!(
        main_rs.contains("pub mod math;") && main_rs.contains("pub mod models;"),
        "expected `pub mod` declarations in src/main.rs:\n{main_rs}"
    );
}

// ---------------------------------------------------------------------------
// Control A: Determinism (Dual Emission Byte-for-Byte Identical SHA-256)
// ---------------------------------------------------------------------------

fn collect_tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(cur)
            .expect("read dir")
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, sha256_hex(&fs::read(&p).expect("read emitted file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn m7_aa2r_determinism_byte_identical() {
    let scratch = ScratchDir::new("determinism");
    let modules = [
        ("main", MULTI_MAIN),
        ("math", MULTI_MATH),
        ("models", MULTI_MODELS),
    ];
    let checked = check_multi_auto(&modules, "determinism");
    let hir_text = serialize_checked_hir(&checked, "aa2r_det_pkg");
    let hir_path = scratch.path().join("input.ahir");
    fs::write(&hir_path, &hir_text).expect("write hir");

    let dir_a = scratch.path().join("emit_a");
    let dir_b = scratch.path().join("emit_b");

    for dir in [&dir_a, &dir_b] {
        let out = Command::new(aa2r_bin())
            .args(["emit"])
            .arg(&hir_path)
            .arg(dir)
            .output()
            .expect("run aa2r emit");
        assert!(
            out.status.success(),
            "aa2r emit failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let hashes_a = collect_tree_hashes(&dir_a);
    let hashes_b = collect_tree_hashes(&dir_b);
    assert!(
        hashes_a.len() >= 6,
        "expected Cargo.toml + aa2r.manifest.json + 4 .rs files, got {:?}",
        hashes_a.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        hashes_a, hashes_b,
        "dual emission produced different SHA-256 hashes!"
    );
}

// ---------------------------------------------------------------------------
// Control B: Fail-Closed Negative Controls (Non-Zero Exit + ZERO Files Written)
// ---------------------------------------------------------------------------

fn assert_fail_closed(tag: &str, bad_hir: &str, expected_err_fragment: &str) {
    let scratch = ScratchDir::new(tag);
    let hir_path = scratch.path().join("bad.ahir");
    fs::write(&hir_path, bad_hir).expect("write bad hir");
    let out_dir = scratch.path().join("must_stay_empty");

    let res = Command::new(aa2r_bin())
        .args(["emit"])
        .arg(&hir_path)
        .arg(&out_dir)
        .output()
        .expect("spawn aa2r emit");

    assert!(
        !res.status.success(),
        "{tag}: expected non-zero exit for invalid HIR, got 0 (stdout={})",
        String::from_utf8_lossy(&res.stdout)
    );
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        stderr.contains(expected_err_fragment),
        "{tag}: expected error `{expected_err_fragment}` in stderr, got:\n{stderr}"
    );
    // CRITICAL: ZERO `.rs` / `Cargo.toml` / manifest files written!
    assert!(
        !out_dir.exists(),
        "{tag}: fail-closed violated — output directory was created with partial files!"
    );
}

#[test]
fn m7_aa2r_fail_closed_negative_controls() {
    let base_checked = check_single_auto("fn main() int { return 42 }\n", "neg_base");
    let valid_hir = serialize_checked_hir(&base_checked, "neg_pkg");

    // 1. Unchecked HIR status flag
    let unchecked = valid_hir.replace("STATUS\tchecked\n", "STATUS\tunchecked\n");
    assert_fail_closed("neg_unchecked", &unchecked, "AA2R_REJECT:UNCHECKED_HIR");

    // 2. Wrong format version
    let wrong_ver = valid_hir.replace("AA2R_HIR\t1\n", "AA2R_HIR\t99\n");
    assert_fail_closed("neg_version", &wrong_ver, "AA2R_REJECT:UNSUPPORTED_VERSION");

    // 3. Wrong schema identifier
    let wrong_schema =
        valid_hir.replace("SCHEMA\tauto.hir.checked/1\n", "SCHEMA\tauto.hir.draft/0\n");
    assert_fail_closed("neg_schema", &wrong_schema, "AA2R_REJECT:WRONG_SCHEMA");

    // 4. Corrupt / truncated HIR (missing END trailer and mid-body truncation)
    let truncated = &valid_hir[..valid_hir.len() / 2];
    assert_fail_closed("neg_truncated", truncated, "AA2R_REJECT:");

    // 5. Invalid symbol reference (out-of-bounds callee def_id = 999)
    let base_call = check_single_auto(
        "fn helper(x int) int { return x + 1 }\nfn main() int { return helper(41) }\n",
        "neg_call_base",
    );
    let call_hir = serialize_checked_hir(&base_call, "neg_call_pkg");
    let bad_callee = call_hir.replace("\tcall\t0\t1\t", "\tcall\t999\t1\t");
    assert_ne!(call_hir, bad_callee, "expected call record to mutate");
    assert_fail_closed(
        "neg_bad_callee",
        &bad_callee,
        "AA2R_REJECT:INVALID_CALLEE_REF",
    );
}

// ---------------------------------------------------------------------------
// Control C: Relocated Offline `cargo build --offline` + Execution
// ---------------------------------------------------------------------------

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("mkdir dst");
    for entry in fs::read_dir(src).expect("read src") {
        let p = entry.expect("entry").path();
        let target = dst.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir_recursive(&p, &target);
        } else {
            fs::copy(&p, &target).expect("copy file");
        }
    }
}

#[test]
fn m7_aa2r_relocated_offline_cargo_build() {
    let scratch = ScratchDir::new("relocated_offline");
    let modules = [
        ("main", MULTI_MAIN),
        ("math", MULTI_MATH),
        ("models", MULTI_MODELS),
    ];
    let checked = check_multi_auto(&modules, "relocated_offline");
    let hir_text = serialize_checked_hir(&checked, "aa2r-relocated-app");
    let hir_path = scratch.path().join("reloc.ahir");
    let emit_dir = scratch.path().join("emitted");
    fs::write(&hir_path, &hir_text).expect("write reloc hir");

    let emit_out = Command::new(aa2r_bin())
        .args(["emit"])
        .arg(&hir_path)
        .arg(&emit_dir)
        .output()
        .expect("run aa2r emit");
    assert!(
        emit_out.status.success(),
        "aa2r emit failed: {}",
        String::from_utf8_lossy(&emit_out.stderr)
    );

    // Copy emitted standalone project to a fresh relocated directory outside the repo
    // wrapped in a RAII Drop guard so cleanup runs even if an assertion fails.
    struct RelocatedGuard(PathBuf);
    impl Drop for RelocatedGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let relocated_guard = RelocatedGuard(
        env::temp_dir().join(format!("aa2r_relocated_offline_{}", std::process::id())),
    );
    let relocated_dir = &relocated_guard.0;
    let _ = fs::remove_dir_all(relocated_dir);
    copy_dir_recursive(&emit_dir, relocated_dir);

    let cargo_toml = fs::read_to_string(relocated_dir.join("Cargo.toml")).unwrap();
    assert!(
        cargo_toml.contains("edition = \"2021\"") && cargo_toml.contains("[dependencies]\n"),
        "unexpected Cargo.toml:\n{cargo_toml}"
    );
    // Verify ZERO external dependencies declared after [dependencies]
    let deps_tail = cargo_toml
        .split("[dependencies]")
        .nth(1)
        .unwrap_or("")
        .trim();
    assert!(
        deps_tail.is_empty(),
        "expected ZERO external crates.io dependencies, found:\n{deps_tail}"
    );

    let cargo_build = Command::new("cargo")
        .current_dir(relocated_dir)
        .env("CARGO_NET_OFFLINE", "true")
        .args(["build", "--offline"])
        .output()
        .expect("run cargo build --offline");
    assert!(
        cargo_build.status.success(),
        "relocated offline cargo build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&cargo_build.stdout),
        String::from_utf8_lossy(&cargo_build.stderr)
    );

    let built_bin = relocated_dir.join("target/debug/aa2r-relocated-app");
    let run = Command::new(&built_bin)
        .output()
        .expect("execute relocated cargo binary");
    drop(relocated_guard);
    assert!(
        run.status.success(),
        "relocated binary failed: {:?} stderr={}",
        run.status.code(),
        String::from_utf8_lossy(&run.stderr)
    );
    let lines: Vec<&str> = std::str::from_utf8(&run.stdout)
        .unwrap()
        .lines()
        .map(str::trim)
        .collect();
    assert_eq!(lines, vec!["13", "60", "value:73"]);
}
