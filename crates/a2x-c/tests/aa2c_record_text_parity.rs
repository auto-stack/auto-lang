//! PLAN-1543 (`AA2C-03` Phase 3): Pure-Auto AA2C Record & UTF-8 Text Differential Parity
//! against Rust RA2C (`ace-a2x-c::CTargetProvider`, `Family::RecordText`) + Allocation-Fault
//! Injection & Zero-Leak Ledger Audit (`A2X_RT_EVENTS=1` + `A2X_RT_FAULT_ALLOC=1..N`).

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::compile_text_record_source;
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
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1543/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto Phase 3 aa2c binary not found at {}",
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
            "/home/zpm/autostack/plan-artifacts/plan-1543/run/rt_{tag}_{}_{id}",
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
    for b in s.as_bytes() {
        match *b {
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0 => out.push_str("\\0"),
            b'"' => out.push_str("\\\""),
            _ => out.push(*b as char),
        }
    }
    if s.is_ascii() {
        return out;
    }
    // Preserve raw UTF-8 bytes cleanly while escaping control/backslash/NUL
    let mut out2 = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out2.push_str("\\\\"),
            '\n' => out2.push_str("\\n"),
            '\r' => out2.push_str("\\r"),
            '\t' => out2.push_str("\\t"),
            '\0' => out2.push_str("\\0"),
            '"' => out2.push_str("\\\""),
            c => out2.push(c),
        }
    }
    out2
}

fn serialize_record_text_hir(checked: &CheckedModule, pkg_name: &str) -> String {
    let m = &checked.bundle().modules[0];

    let mut builtin_map: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (tid, td) in m.types.iter().enumerate() {
        let key = match &td.kind {
            TypeKind::I8 => Some("i8"),
            TypeKind::U8 => Some("u8"),
            TypeKind::I32 => Some("i32"),
            TypeKind::U32 => Some("u32"),
            TypeKind::I64 => Some("i64"),
            TypeKind::U64 => Some("u64"),
            TypeKind::F32 => Some("f32"),
            TypeKind::F64 => Some("f64"),
            TypeKind::Bool => Some("bool"),
            TypeKind::Char => Some("char"),
            TypeKind::Str => Some("str"),
            TypeKind::StrOwned => Some("Str"),
            _ => None,
        };
        if let Some(k) = key {
            builtin_map.entry(k).or_insert(tid);
        }
    }

    let base_type_count = m.types.len();
    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let mut ensure_builtin = |b: BuiltinType| {
        let k = builtin_kind_str(b);
        if !builtin_map.contains_key(k) {
            let tid = base_type_count + extra_builtins.len();
            builtin_map.insert(k, tid);
            extra_builtins.push(b);
        }
    };
    for td in &m.types {
        match &td.kind {
            TypeKind::Function(sig) | TypeKind::Closure(sig) => {
                if let TypeUse::Builtin(b) = sig.result {
                    ensure_builtin(b);
                }
                for p in &sig.params {
                    if let TypeUse::Builtin(b) = *p {
                        ensure_builtin(b);
                    }
                }
            }
            TypeKind::Record(r) => {
                for f in &r.fields {
                    if let TypeUse::Builtin(b) = f.ty {
                        ensure_builtin(b);
                    }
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
        for pl in &body.places {
            if let TypeUse::Builtin(b) = pl.ty {
                ensure_builtin(b);
            }
        }
        for ex in &body.exprs {
            if let TypeUse::Builtin(b) = ex.ty {
                ensure_builtin(b);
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
    let is_char_ty = |tu: TypeUse| -> bool {
        match tu {
            TypeUse::Builtin(BuiltinType::Char) => true,
            TypeUse::Ref(tid) => matches!(m.types[tid.0 as usize].kind, TypeKind::Char),
            _ => false,
        }
    };

    let clean_def_name = |d: &hir::Def| -> String {
        match &d.kind {
            DefKind::Method { record, name, .. } => {
                let rname = m.types[record.0 as usize].id_text.clone();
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
            TypeKind::Record(r) => {
                out.push_str(&format!(
                    "TYPE\t{tid}\trecord\t0\t{}\t{}\n",
                    td.id_text,
                    r.fields.len()
                ));
                for (fi, f) in r.fields.iter().enumerate() {
                    out.push_str(&format!(
                        "FIELD\t{fi}\t{}\t{}\n",
                        f.name,
                        resolve_ty(f.ty)
                    ));
                }
            }
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
            }
            other => panic!("unexpected TypeKind in Phase 3: {other:?}"),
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
                other => panic!("unexpected ExprKind in Phase 3: {other:?}"),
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
                    other => panic!("unexpected Stmt in Phase 3: {other:?}"),
                }
            }
        }
    }

    out.push_str(&format!("END\t{}\t{}\n", m.defs.len(), total_types));
    out
}

fn compile_c_rt(dir: &Path, strict: bool, label: &str) -> PathBuf {
    let exe = dir.join("case_rt_bin");
    let mut cmd = Command::new("gcc");
    cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
    if !strict {
        cmd.args(["-Wno-unused-but-set-variable", "-Wno-unused-function"]);
    }
    let cc = cmd
        .args(["-o", exe.to_str().unwrap(), "main.c", "generated.c", "-lm"])
        .current_dir(dir)
        .output()
        .expect("spawn gcc");
    assert!(
        cc.status.success(),
        "gcc failed for {label}:\nstderr:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
    exe
}

fn run_with_rt_env(exe: &Path, fault_alloc: Option<usize>) -> (String, String, usize, usize, u64, u64) {
    let mut cmd = Command::new(exe);
    cmd.env("A2X_RT_EVENTS", "1");
    if let Some(n) = fault_alloc {
        cmd.env("A2X_RT_FAULT_ALLOC", n.to_string());
    }
    let out = cmd.output().expect("run compiled binary");
    assert!(out.status.success(), "binary non-zero exit");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let mut allocs = 0usize;
    let mut frees = 0usize;
    let mut alloc_bytes = 0u64;
    let mut free_bytes = 0u64;
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("rt:alloc:") {
            allocs += 1;
            alloc_bytes += rest.parse::<u64>().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("rt:free:") {
            frees += 1;
            free_bytes += rest.parse::<u64>().unwrap_or(0);
        }
    }
    (stdout, stderr, allocs, frees, alloc_bytes, free_bytes)
}

fn case925(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../auto-lang/test/cases/a2c-hir-record-text-925/src")
        .join(name);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

#[test]
fn aa2c_vs_ra2c_record_text_925_and_extended_parity() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("rt_parity");

    let cases: Vec<(&str, String, &str)> = vec![
        // ---- Frozen PLAN-925 golden 5 cases ----
        ("c925-C04", case925("C04.at"), "value:42\n"),
        ("c925-R07", case925("R07.at"), "value:42\n"),
        ("c925-R08", case925("R08.at"), "value:42\n"),
        ("c925-T03", case925("T03.at"), "value:23\n"),
        ("c925-T05", case925("T05.at"), "value:42\n"),
        // ---- Extended UTF-8, char, slice, traps, nested owned records, borrows, temp cleanup ----
        (
            "ext-utf8-len-bytes",
            "fn main() int {\n    let s str = \"a中🚀\"\n    return s.len() * 100 + s.len_bytes()\n}\n".into(),
            "value:308\n",
        ),
        (
            "ext-utf8-char-at-slice",
            "fn main() int {\n    let s str = \"a中🚀b\"\n    let c char = s.char_at(1)\n    let sl str = s.slice(1, 3)\n    let own Str = sl.to(Str)\n    return c.to_codepoint() + own.len() * 10 + own.len_bytes()\n}\n".into(),
            "value:20040\n",
        ),
        (
            "ext-char-from-cp-and-str",
            "fn main() int {\n    let c char = char.from_codepoint(20013)\n    let s Str = c.to(Str)\n    let sv str = s.to(str)\n    if sv == \"中\" { return c.to_codepoint() }\n    return 0\n}\n".into(),
            "value:20013\n",
        ),
        (
            "ext-trap-char-at-oob",
            "fn main() int {\n    let s str = \"hi\"\n    let c char = s.char_at(5)\n    return c.to_codepoint()\n}\n".into(),
            "trap:TextIndex\n",
        ),
        (
            "ext-trap-slice-neg",
            "fn main() int {\n    let s str = \"hi\"\n    let sl str = s.slice(-1, 1)\n    return sl.len()\n}\n".into(),
            "trap:TextIndex\n",
        ),
        (
            "ext-trap-invalid-scalar",
            "fn main() int {\n    let c char = char.from_codepoint(55296)\n    return c.to_codepoint()\n}\n".into(),
            "trap:InvalidScalar\n",
        ),
        (
            "ext-nested-owned-record-clone",
            "type Inner { tag Str; n int }\ntype Outer { inner Inner; label Str }\nfn inspect(o Outer) int { return o.inner.tag.len() * 100 + o.inner.n * 10 + o.label.len() }\nfn main() int {\n    let a Outer = Outer(Inner(\"ab\", 3), \"xyz\")\n    let b Outer = a.clone()\n    return inspect(a) + inspect(b)\n}\n".into(),
            "value:466\n",
        ),
        (
            "ext-mut-nested-field-overwrite",
            "type Boxed { name Str; count int }\nfn rename(mut b Boxed, suffix str) int {\n    b.name = b.name + suffix\n    b.count = b.count + 1\n    return b.name.len() * 10 + b.count\n}\nfn main() int {\n    var b Boxed = Boxed(\"hi\", 1)\n    let r1 int = rename(b.mut, \"!\")\n    let r2 int = rename(b.mut, \"中\")\n    return r1 * 100 + r2\n}\n".into(),
            "value:3243\n",
        ),
        (
            "ext-temp-owned-expr-cleanup",
            "fn main() int {\n    let n int = (\"ab\" + \"cde\").len()\n    var acc Str = \"x\"\n    var i int = 0\n    for i < 3 {\n        acc = acc + \"y\"\n        i = i + 1\n    }\n    return n * 10 + acc.len()\n}\n".into(),
            "value:54\n",
        ),
        (
            "ext-str-view-param-and-return",
            "fn greet(prefix str, who Str) Str {\n    return prefix + who\n}\nfn main() int {\n    let w Str = \"世界\"\n    let out Str = greet(\"hi:\", w)\n    return out.len() * 10 + w.len()\n}\n".into(),
            "value:52\n",
        ),
    ];

    let linux_main_rt = "// Linux host wrapper for RA2C record-text\n#include <inttypes.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"a2x_c_rt_runtime.h\"\na2x_result fn_main(void);\nint main(void) {\n    a2x_result r = fn_main();\n    if (r.trap == A2X_TRAP_NONE) printf(\"value:%\" PRId32 \"\\n\", r.value);\n    else printf(\"trap:%s\\n\", a2x_trap_name(r.trap));\n    return 0;\n}\n";

    let mut passed = 0usize;
    let mut fault_checks = 0usize;
    for (name, src, expected) in &cases {
        let compiled = compile_text_record_source(src, name, &[])
            .unwrap_or_else(|d| panic!("compile_text_record_source failed for {name}: {d:?}"));

        // 1. AA2C leg
        let hir = serialize_record_text_hir(&compiled.checked, "rtcase");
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
        let aa_exe = compile_c_rt(&aa_dir, true, &format!("aa2c/{name}"));
        let (aa_out, aa_err, aa_allocs, aa_frees, aa_ab, aa_fb) = run_with_rt_env(&aa_exe, None);

        // 2. RA2C leg
        let view = SemanticView::from_checked(&compiled.checked).expect("SemanticView");
        let fns: Vec<&_> = view.functions().iter().collect();
        let frags = ace_a2x_c::CTargetProvider
            .produce_fragments(&view, &fns, Family::RecordText)
            .unwrap_or_else(|e| panic!("RA2C fragments failed for {name}: {e:?}"));
        let rt_src = ace_a2x_c::CTargetProvider
            .runtime_source(&view, Family::RecordText)
            .expect("RA2C rt runtime");
        let frag_texts: Vec<FragmentText<'_>> = fns
            .iter()
            .zip(frags.iter())
            .map(|(f, text)| FragmentText {
                def_index: f.def_index,
                source_name: f.source_name,
                sem_fp: "aa2c-rt-parity",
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
                family: Family::RecordText,
            })
            .unwrap_or_else(|e| panic!("RA2C fileset failed for {name}: {e:?}"));
        let ra_dir = scratch.path().join(format!("ra2c_{name}"));
        fs::create_dir_all(&ra_dir).expect("mkdir ra2c");
        for (p, c) in &ra_fs.files {
            if p == "main.c" {
                fs::write(ra_dir.join(p), linux_main_rt).unwrap();
            } else {
                fs::write(ra_dir.join(p), c).unwrap();
            }
        }
        let ra_exe = compile_c_rt(&ra_dir, false, &format!("ra2c/{name}"));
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

        // 4. Exhaustive A2X_RT_FAULT_ALLOC=1..N injection: EVERY allocation failure must return
        //    `trap:Resource` AND leak ZERO bytes!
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
        "AA2C_RECORD_TEXT_PARITY_PASS cases={passed}/{} ra2c_parity=100% fault_alloc_zero_leak={fault_checks}/{fault_checks}",
        cases.len()
    );
}

#[test]
fn aa2c_record_text_double_emit_determinism() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("rt_det");
    let compiled = compile_text_record_source(&case925("T03.at"), "t03", &[]).unwrap();
    let hir = serialize_record_text_hir(&compiled.checked, "t03");
    let hir_path = scratch.path().join("t03.hir");
    fs::write(&hir_path, &hir).unwrap();
    let o1 = scratch.path().join("r1");
    let o2 = scratch.path().join("r2");
    for o in [&o1, &o2] {
        let st = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(o)
            .output()
            .expect("aa2c");
        assert!(st.status.success());
    }
    for f in ["a2x_c_rt_runtime.h", "generated.c", "main.c", "manifest.json"] {
        let h1 = sha256_hex(&fs::read(o1.join(f)).unwrap());
        let h2 = sha256_hex(&fs::read(o2.join(f)).unwrap());
        assert_eq!(h1, h2, "non-deterministic {f}");
    }
}
