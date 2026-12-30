//! PLAN-1541 (AA2C-01): End-to-end differential parity, freestanding C11,
//! determinism, and fail-closed verification for the pure-Auto `aa2c/`
//! scalar C11 transpiler compiled to a static Spark ARM64 ELF64 binary.
//!
//! Zero C codegen in this test harness for the AA2C leg:
//!   Auto source -> real ACE frontend + verifier (`CheckedModule`)
//!               -> pure data serialization (`auto.hir.checked/1`)
//!               -> native pure-Auto `aa2c` ARM64 ELF64 binary
//!               -> real `gcc -std=c11 -O2 -Wall -Werror` compile + run
//!               -> real `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only generated.c`
//!               -> compared byte-for-byte against independent oracle AND Rust RA2C (`ace-a2x-c`)!

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::{compile_scalar_source, compile_source, TRACE_CAPABILITY};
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
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1541/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto aa2c binary not found at {}; run `prepare_aa2c_native` first",
        default_pb.display()
    );
    default_pb
}

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = env::var_os("AUTO_PLAN_ARTIFACTS")
            .map(|p| PathBuf::from(p).join("run"))
            .unwrap_or_else(|| PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1541/run"));
        let path = base.join(format!("aa2c_{tag}_{}_{id}", std::process::id()));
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
// Pure data serializer: `CheckedModule` -> `auto.hir.checked/1` (AA2R_HIR\t1)
// Identical canonical Checked HIR wire format consumed by `aa2r/`.
// ---------------------------------------------------------------------------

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
        if let TypeKind::Function(sig) | TypeKind::Closure(sig) = &td.kind {
            if let TypeUse::Builtin(b) = sig.result {
                ensure_builtin(b);
            }
            for p in &sig.params {
                if let TypeUse::Builtin(b) = *p {
                    ensure_builtin(b);
                }
            }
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

    let clean_def_name = |raw: &str| -> String {
        raw.strip_prefix("sf_").unwrap_or(raw).to_string()
    };
    let entry_def_id = m
        .defs
        .iter()
        .enumerate()
        .find(|(_, d)| clean_def_name(d.name_for_diagnostic()) == "main")
        .map(|(i, _)| i)
        .unwrap_or_else(|| {
            let names: Vec<_> = m.defs.iter().map(|d| d.name_for_diagnostic()).collect();
            panic!("main def not found in {names:?}")
        });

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
            TypeKind::I32 => out.push_str(&format!("TYPE\t{tid}\ti32\n")),
            TypeKind::Bool => out.push_str(&format!("TYPE\t{tid}\tbool\n")),
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
            }
            other => panic!("unexpected TypeKind in scalar corpus: {other:?}"),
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
                    clean_def_name(d.name_for_diagnostic()),
                    body.0
                ));
            }
            DefKind::Intrinsic { symbol, .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tintrinsic\t0\t{symbol}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
            DefKind::Foreign { .. } => {
                out.push_str(&format!(
                    "DEF\t{did}\tforeign\t0\t{}\t{fn_tid}\t{ret_tid}\t-1\n",
                    clean_def_name(d.name_for_diagnostic())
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
            if loc.role == LocalRole::Param && loc.param_mode == ParamMode::MutBorrow {
                flags |= 2;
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
                    } else {
                        ("const_i32", i64::from(*value), 0, 0, "-".into())
                    }
                }
                ExprKind::Unit => ("const_unit", 0, 0, 0, "-".into()),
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
                other => panic!("unexpected ExprKind in scalar corpus: {other:?}"),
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
                    other => panic!("unexpected Stmt in scalar corpus: {other:?}"),
                }
            }
        }
    }

    out.push_str(&format!("END\t{}\t{}\n", m.defs.len(), total_types));
    out
}

// ---------------------------------------------------------------------------
// Frozen A2X Scalar Corpus (mirrors scalar_semantics.rs + a2c-hir-scalar-921 + legacy loops)
// ---------------------------------------------------------------------------

enum Expect {
    Value(i32),
    Trap(&'static str),
}

struct ScalarCase {
    name: &'static str,
    profile: &'static str,
    trace: bool,
    src: String,
    expect: Expect,
    marks: Vec<&'static str>,
}

fn fixture(rel: &str) -> String {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/fixtures");
    let path = base.join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn case_file(rel: &str) -> String {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../auto-lang/test/cases");
    let path = base.join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn sc(name: &'static str, profile: &'static str, src: String, expect: Expect) -> ScalarCase {
    ScalarCase {
        name,
        profile,
        trace: false,
        src,
        expect,
        marks: vec![],
    }
}

fn sc_trace(
    name: &'static str,
    profile: &'static str,
    src: String,
    expect: Expect,
    marks: Vec<&'static str>,
) -> ScalarCase {
    ScalarCase {
        name,
        profile,
        trace: true,
        src,
        expect,
        marks,
    }
}

fn full_scalar_cases() -> Vec<ScalarCase> {
    let v = Expect::Value;
    let core = |f: &str| fixture(&format!("source/valid/{f}"));
    let scalar = |f: &str| fixture(&format!("scalar-source/valid/{f}"));
    let ace_b = |f: &str| case_file(&format!("ace-m1/src/{f}"));
    let c921 = |f: &str| case_file(&format!("a2c-hir-scalar-921/src/{f}"));

    vec![
        // ---- PLAN-921 golden scalar cases (C01-C03) ----
        sc("c921-C01", "scalar", c921("C01.at"), v(42)),
        sc("c921-C02", "scalar", c921("C02.at"), Expect::Trap("DivOverflow")),
        sc("c921-C03", "scalar", c921("C03.at"), v(61)),
        // ---- PLAN-1297 legacy a2c loop parity cases ----
        sc(
            "p1297-005-mut-counter",
            "scalar",
            "fn main() int {\n    var i = 0\n    for i < 5 {\n        i = i + 1\n    }\n    return i\n}\n".into(),
            v(5),
        ),
        sc(
            "p1297-006-mut-accum",
            "scalar",
            "fn main() int {\n    var sum = 0\n    var i = 0\n    for i < 10 {\n        sum = sum + i\n        i = i + 1\n    }\n    return sum\n}\n".into(),
            v(45),
        ),
        sc(
            "p1297-008-mut-multi",
            "scalar",
            "fn main() int {\n    var sum = 0\n    var product = 1\n    var i = 1\n    for i < 5 {\n        sum = sum + i\n        product = product * i\n        i = i + 1\n    }\n    return sum + product\n}\n".into(),
            v(34),
        ),
        // ---- Frozen 745 core corpus (valid/) ----
        sc("core-c02-paren-newline", "core", core("c02-paren-newline.at"), v(3)),
        sc("core-c05-ac-start-name", "core", core("c05-ac-start-name.at"), v(3)),
        sc("core-c06-exitprocess-name", "core", core("c06-exitprocess-name.at"), v(4)),
        sc("core-d01-call-multiline", "core", core("d01-call-multiline-then-add.at"), v(5)),
        sc("core-d02-paren-multiline", "core", core("d02-paren-multiline-then-add.at"), v(6)),
        sc("core-d03-negative-multiline", "core", core("d03-negative-multiline-arg.at"), v(1)),
        sc("core-d04-nested-paren", "core", core("d04-nested-paren-multiline.at"), v(6)),
        sc("core-d05-call-no-tail", "core", core("d05-call-multiline-no-tail.at"), v(2)),
        sc("core-d07-colliding-prefix", "core", core("d07-colliding-prefix-names.at"), v(7)),
        sc("core-e01-nesting-16", "core", core("e01-paren-nesting-16.at"), v(1)),
        sc("core-f04-parens-99", "core", core("f04-parens-99.at"), v(1)),
        sc("core-f11-add-chain-100", "core", core("f11-deep-add-chain.at"), v(300)),
        sc("core-g02-parens-200", "core", core("g02-parens-200.at"), v(1)),
        sc("core-m01-comma-args", "core", core("m01-comma-binop-args.at"), v(42)),
        sc("core-m02-named-binop", "core", core("m02-named-binop-args.at"), v(42)),
        sc("core-m06-nested-call", "core", core("m06-nested-call-binop-args.at"), v(192)),
        sc("core-m07-bool-arg", "core", core("m07-bool-binop-arg.at"), v(5)),
        sc("core-m10-paren-args", "core", core("m10-parenthesized-binop-args.at"), v(42)),
        sc("core-m22-named-newline", "core", core("m22-named-args-newline.at"), v(33)),
        sc("core-p01-precedence", "core", core("p01-precedence.at"), v(14)),
        sc("core-p02-signed-pos", "core", core("p02-signed-positional.at"), v(1)),
        sc("core-p03-bool-param", "core", core("p03-bool-param-constant-encoding.at"), v(7)),
        sc("core-p04-while", "core", core("p04-while-retest.at"), v(3)),
        sc("core-p05-while-zero", "core", core("p05-while-zero.at"), v(1)),
        sc("core-p06-continue", "core", core("p06-continue-retests-condition.at"), v(3)),
        sc("core-p07-break-nearest", "core", core("p07-break-nearest-loop.at"), v(5)),
        sc("core-p08-recursion", "core", core("p08-recursion.at"), v(3)),
        sc("core-p09-forward-sig", "core", core("p09-forward-signature.at"), v(8)),
        sc("core-p10-shadow", "core", core("p10-shadow-rhs-outer.at"), v(5)),
        sc("core-p11-min-max", "core", core("p11-literal-min-max.at"), v(0)),
        sc("core-p12-unexecuted", "core", core("p12-unexecuted-trap-not-lifted-x1.at"), v(0)),
        sc("core-p13-add-overflow", "core", core("p13-add-overflow-trap.at"), Expect::Trap("Overflow")),
        sc("core-p14-mul-overflow", "core", core("p14-mul-overflow-trap.at"), Expect::Trap("Overflow")),
        sc("core-p17-hetero-named", "core", core("p17-heterogeneous-binding-map.at"), v(6)),
        sc("core-p18-bool-return", "core", core("p18-bool-return-local-branch.at"), v(4)),
        sc("core-p19-user-mark-a", "core", core("p19-user-function-not-intrinsic.at"), v(6)),
        sc("core-p20-utf8-crlf-min", "core", core("p20-utf8-crlf-negative-min.at"), v(0)),
        // ---- Frozen 767 scalar corpus (scalar-source/valid/) ----
        sc("sc-a-minus-1", "scalar", scalar("p-a-minus-1.at"), v(0)),
        sc("sc-binop-args", "scalar", scalar("p-binop-args.at"), v(0)),
        sc("sc-cmp-matrix", "scalar", scalar("p-cmp-matrix.at"), v(0)),
        sc("sc-count-digits", "scalar", scalar("p-count-digits.at"), v(0)),
        sc("sc-crlf", "scalar", scalar("p-crlf.at"), v(0)),
        sc("sc-for-loops", "scalar", scalar("p-for-loops.at"), v(0)),
        sc("sc-gcd-euclid", "scalar", scalar("p-gcd-euclid.at"), v(0)),
        sc("sc-is-digit", "scalar", scalar("p-is-digit.at"), v(0)),
        sc_trace(
            "sc-short-circuit-contexts",
            "scalar",
            scalar("p-short-circuit-contexts.at"),
            v(0),
            vec![
                "mark_a", "mark_b", "mark_a", "mark_b", "mark_a", "mark_b", "mark_a", "mark_a",
                "mark_a", "mark_a", "mark_b", "mark_a", "mark_b",
            ],
        ),
        sc_trace(
            "sc-short-circuit-trace",
            "scalar",
            scalar("p-short-circuit-trace.at"),
            v(0),
            vec!["mark_a", "mark_a", "mark_a", "mark_b", "mark_a"],
        ),
        sc("sc-short-circuit-trap", "scalar", scalar("p-short-circuit-trap.at"), Expect::Trap("DivByZero")),
        // ---- ACE-M1 B-cases ----
        sc("ace-B01", "core", ace_b("B01.at"), v(14)),
        sc("ace-B02-signed-div-rem", "scalar", ace_b("B02.at"), v(-21)),
        sc("ace-B04-shortcircuit", "scalar", ace_b("B04.at"), v(42)),
        sc("ace-B09-recursion", "scalar", ace_b("B09.at"), v(120)),
        sc("ace-B13-overflow", "core", ace_b("B13.at"), Expect::Trap("Overflow")),
        sc("ace-B14-div-zero", "scalar", ace_b("B14.at"), Expect::Trap("DivByZero")),
        // ---- Boundary synthetics ----
        sc("bd-min-literal", "scalar", "fn main() int { return -2147483648 }".into(), v(-2147483648)),
        sc("bd-min-div-minus-1", "scalar", "fn main() int { return -2147483648 / -1 }".into(), Expect::Trap("DivOverflow")),
        sc("bd-min-rem-minus-1", "scalar", "fn main() int { return -2147483648 % -1 }".into(), Expect::Trap("RemOverflow")),
        sc("bd-rem-by-zero", "scalar", "fn main() int { return 10 % 0 }".into(), Expect::Trap("RemByZero")),
        sc("bd-value70", "core", "fn main() int { return 70 }".into(), v(70)),
        sc_trace(
            "bd-named-source-order",
            "scalar",
            "fn pair(a int, b int) int { return a * 10 + b }\nfn main() int { return pair(b: mark_b(), a: mark_a()) }".into(),
            v(12),
            vec!["mark_b", "mark_a"],
        ),
        sc_trace(
            "bd-or-skips-rhs",
            "scalar",
            "fn main() int { if true || mark_b() > 99 { return 8 }; return 9 }".into(),
            v(8),
            vec![],
        ),
    ]
}

fn compile_and_run_gcc(dir: &Path, label: &str, strict_warnings: bool) -> (String, String) {
    let exe = dir.join("case_bin");
    let mut cmd = Command::new("gcc");
    cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
    if !strict_warnings {
        // RA2C (Rust reference) does not emit `(void)local;` for unused-but-set
        // locals; AA2C is still checked with strict `-Wall -Werror`.
        cmd.arg("-Wno-unused-but-set-variable");
    }
    let cc = cmd
        .arg("-o")
        .arg(&exe)
        .args(["main.c", "generated.c"])
        .current_dir(dir)
        .output()
        .expect("spawn gcc");
    assert!(
        cc.status.success(),
        "gcc failed for {label}:\nstderr:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
    let run = Command::new(&exe)
        .current_dir(dir)
        .output()
        .expect("run compiled C binary");
    assert!(
        run.status.success(),
        "compiled C binary non-zero exit for {label}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    (
        String::from_utf8_lossy(&run.stdout).to_string(),
        String::from_utf8_lossy(&run.stderr).to_string(),
    )
}

fn check_freestanding_gcc(dir: &Path, label: &str) {
    let cc = Command::new("gcc")
        .args([
            "-std=c11",
            "-ffreestanding",
            "-Wall",
            "-Werror",
            "-fsyntax-only",
            "generated.c",
        ])
        .current_dir(dir)
        .output()
        .expect("spawn gcc -ffreestanding");
    assert!(
        cc.status.success(),
        "gcc -ffreestanding failed for {label}:\nstderr:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
}

#[test]
fn aa2c_vs_ra2c_full_scalar_corpus_parity() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("scalar_parity");
    let cases = full_scalar_cases();
    assert!(cases.len() >= 60, "expected >= 60 scalar cases, got {}", cases.len());

    let linux_main_c = "// Linux/POSIX wrapper for RA2C differential run\n\
        #include <inttypes.h>\n\
        #include <stdint.h>\n\
        #include <stdio.h>\n\
        #include \"a2x_c_runtime.h\"\n\
        a2x_result fn_main(void);\n\
        int main(void) {\n\
            a2x_result outcome = fn_main();\n\
            if (outcome.trap == A2X_TRAP_NONE) {\n\
                printf(\"value:%\" PRId32 \"\\n\", outcome.value);\n\
            } else {\n\
                printf(\"trap:%s\\n\", a2x_trap_name(outcome.trap));\n\
            }\n\
            return 0;\n\
        }\n";

    let mut checked_count = 0usize;
    for c in &cases {
        let caps = if c.trace {
            vec![TRACE_CAPABILITY.to_string()]
        } else {
            vec![]
        };
        let compiled = if c.profile == "core" {
            compile_source(&c.src, "probe", &caps)
                .unwrap_or_else(|e| panic!("frontend failed for {}: {e:?}", c.name))
        } else {
            compile_scalar_source(&c.src, "probe", &caps)
                .unwrap_or_else(|e| panic!("frontend failed for {}: {e:?}", c.name))
        };

        // 1. AA2C leg: CheckedModule -> canonical Checked HIR -> native pure-Auto `aa2c` -> gcc
        let hir_text = serialize_checked_hir(&compiled.checked, c.name);
        let hir_path = scratch.path().join(format!("{}.hir", c.name));
        fs::write(&hir_path, &hir_text).expect("write hir");
        let aa2c_dir = scratch.path().join(format!("aa2c_{}", c.name));
        let emit = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(&aa2c_dir)
            .output()
            .expect("spawn aa2c");
        assert!(
            emit.status.success(),
            "aa2c emit failed for {}:\nstdout: {}\nstderr: {}",
            c.name,
            String::from_utf8_lossy(&emit.stdout),
            String::from_utf8_lossy(&emit.stderr)
        );
        check_freestanding_gcc(&aa2c_dir, c.name);
        let (aa_stdout, aa_stderr) = compile_and_run_gcc(&aa2c_dir, &format!("aa2c/{}", c.name), true);

        // 2. RA2C leg: Rust `ace-a2x-c::CTargetProvider` -> gcc
        let view = SemanticView::from_checked(&compiled.checked)
            .unwrap_or_else(|e| panic!("SemanticView failed for {}: {e:?}", c.name));
        let fns: Vec<&_> = view.functions().iter().collect();
        let frags = ace_a2x_c::CTargetProvider
            .produce_fragments(&view, &fns, Family::Scalar)
            .unwrap_or_else(|e| panic!("RA2C fragments failed for {}: {e:?}", c.name));
        let rt_src = ace_a2x_c::CTargetProvider
            .runtime_source(&view, Family::Scalar)
            .unwrap_or_else(|e| panic!("RA2C runtime failed for {}: {e:?}", c.name));
        let frag_texts: Vec<FragmentText<'_>> = fns
            .iter()
            .zip(frags.iter())
            .map(|(f, text)| FragmentText {
                def_index: f.def_index,
                source_name: f.source_name,
                sem_fp: "aa2c-parity",
                text: text.as_str(),
            })
            .collect();
        let req = FilesetRequest {
            view: Some(&view),
            fragments: &frag_texts,
            origins: None,
            runtime: &rt_src,
            prelude_seed: None,
            source_sha256: None,
            input_hash: &compiled.input_hash,
            entry: "main",
            family: Family::Scalar,
        };
        let ra_fs = ace_a2x_c::CTargetProvider
            .assemble_fileset(req)
            .unwrap_or_else(|e| panic!("RA2C fileset failed for {}: {e:?}", c.name));
        let ra2c_dir = scratch.path().join(format!("ra2c_{}", c.name));
        fs::create_dir_all(&ra2c_dir).expect("create ra2c dir");
        for (path, content) in &ra_fs.files {
            if path == "main.c" {
                fs::write(ra2c_dir.join(path), linux_main_c).expect("write linux main.c");
            } else {
                fs::write(ra2c_dir.join(path), content).expect("write ra2c file");
            }
        }
        let (ra_stdout, ra_stderr) = compile_and_run_gcc(&ra2c_dir, &format!("ra2c/{}", c.name), false);

        // 3. Oracle & AA2C == RA2C byte-for-byte parity
        let expected_line = match &c.expect {
            Expect::Value(x) => format!("value:{x}\n"),
            Expect::Trap(t) => format!("trap:{t}\n"),
        };
        assert_eq!(aa_stdout, expected_line, "AA2C oracle mismatch for {}", c.name);
        assert_eq!(aa_stdout, ra_stdout, "AA2C vs RA2C stdout mismatch for {}", c.name);
        assert_eq!(aa_stderr, ra_stderr, "AA2C vs RA2C stderr marks mismatch for {}", c.name);
        let observed_marks: Vec<&str> = aa_stderr.lines().collect();
        assert_eq!(observed_marks, c.marks, "AA2C marks oracle mismatch for {}", c.name);
        checked_count += 1;
    }

    println!("AA2C_SCALAR_PARITY_PASS cases={checked_count}/{checked_count} freestanding=ok ra2c_parity=100%");
}

#[test]
fn aa2c_double_emit_determinism() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("determinism");
    let samples = [
        ("c01", false, case_file("a2c-hir-scalar-921/src/C01.at")),
        ("gcd", false, fixture("scalar-source/valid/p-gcd-euclid.at")),
        ("trace", true, fixture("scalar-source/valid/p-short-circuit-trace.at")),
    ];
    for (tag, trace, src) in samples {
        let caps = if trace {
            vec![TRACE_CAPABILITY.to_string()]
        } else {
            vec![]
        };
        let compiled = compile_scalar_source(&src, "det", &caps).expect("compile");
        let hir = serialize_checked_hir(&compiled.checked, tag);
        let hir_path = scratch.path().join(format!("{tag}.hir"));
        fs::write(&hir_path, &hir).expect("write hir");

        let out1 = scratch.path().join(format!("{tag}_run1"));
        let out2 = scratch.path().join(format!("{tag}_run2"));
        for out in [&out1, &out2] {
            let st = Command::new(&bin)
                .args(["emit"])
                .arg(&hir_path)
                .arg(out)
                .output()
                .expect("run aa2c");
            assert!(st.status.success(), "aa2c emit failed for {tag}");
        }
        for fname in ["a2x_c_runtime.h", "generated.c", "main.c", "manifest.json"] {
            let b1 = fs::read(out1.join(fname)).expect("read run1");
            let b2 = fs::read(out2.join(fname)).expect("read run2");
            assert_eq!(
                sha256_hex(&b1),
                sha256_hex(&b2),
                "non-deterministic {fname} for {tag}"
            );
        }
    }
}

#[test]
fn aa2c_fail_closed_negative_controls() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("fail_closed");

    let valid_compiled = compile_scalar_source("fn main() int { return 7 }", "neg", &[]).unwrap();
    let valid_hir = serialize_checked_hir(&valid_compiled.checked, "neg");

    let bad_cases: Vec<(&str, String)> = vec![
        ("bad_header", valid_hir.replace("AA2R_HIR\t1\n", "AA2R_HIR\t99\n")),
        ("unchecked", valid_hir.replace("STATUS\tchecked\n", "STATUS\tunchecked\n")),
        ("truncated", valid_hir.lines().take(6).collect::<Vec<_>>().join("\n") + "\n"),
        ("bad_entry", valid_hir.replace("ENTRY\t0\n", "ENTRY\t999\n")),
        (
            "unsupported_fixed_array",
            "AA2R_HIR\t1\nSCHEMA\tauto.hir.checked/1\nSTATUS\tchecked\nPACKAGE\tneg\nENTRY\t0\nMODULE\t0\tmain\nTYPE\t0\ti32\nTYPE\t1\tarray\t0\t4\nTYPE\t2\tfn\t0\t0\nDEF\t0\tfn\t0\tmain\t2\t0\t0\nBODY\t0\t0\t0\t0\t0\t1\t1\t0\nEXPR\t0\t0\tconst_i32\t7\t0\t0\t-\nBLOCK\t0\t1\nSTMT\treturn\t0\t0\t0\nEND\t1\t3\n".to_string(),
        ),
    ];

    for (tag, bad_hir) in bad_cases {
        let hir_path = scratch.path().join(format!("{tag}.hir"));
        fs::write(&hir_path, &bad_hir).expect("write bad hir");
        let out_dir = scratch.path().join(format!("out_{tag}"));
        let res = Command::new(&bin)
            .args(["emit"])
            .arg(&hir_path)
            .arg(&out_dir)
            .output()
            .expect("spawn aa2c");
        assert!(
            !res.status.success(),
            "bad HIR `{tag}` unexpectedly succeeded! stdout={}",
            String::from_utf8_lossy(&res.stdout)
        );
        let stderr = String::from_utf8_lossy(&res.stderr);
        assert!(
            stderr.contains("AA2C_REJECT:"),
            "expected AA2C_REJECT: in stderr for `{tag}`, got: {stderr}"
        );
        assert!(
            !out_dir.exists(),
            "fail-closed violated: output directory created for bad HIR `{tag}`!"
        );
    }
}
