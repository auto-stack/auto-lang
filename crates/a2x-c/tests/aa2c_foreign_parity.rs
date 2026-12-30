//! PLAN-1542 (`AA2C-02` Phase 2): Pure-Auto AA2C Foreign Scalar & Freestanding MCU Library Mode
//! Differential Parity against Rust RA2C (`ace-a2x-c::foreign::assemble_library`) + Real AutoOS
//! `kernel.at` / `kernel_v2.at` Host, ESP32-P4/C6/S3 Cross-Audit & QEMU RV32 4-Task Bare-Metal Proof.

use ace_a2x_core::SemanticView;
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::source::{emit_resolved_parts, parse_program_with, resolve, SourceProfile};
use ace_core::verify::CheckedModule;
use ace_foreign_contract::manual::{
    AdmittedForeign, HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP,
};
use ace_foreign_contract::plan::{ProviderAbi, PROFILE};
use ace_foreign_contract::{
    blake3_hex, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, ResKind, ResOut,
    ResourceForm, ResourceSig, FACTS_FORMAT, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct ScratchDir {
    path: PathBuf,
}
impl ScratchDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1542/test-scratch/{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create scratch dir");
        Self { path: dir }
    }
    fn path(&self) -> &Path {
        &self.path
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn aa2c_bin() -> PathBuf {
    if let Ok(p) = std::env::var("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN does not exist: {}", pb.display());
        return pb;
    }
    let default = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1542/aa2c-bin/aa2c");
    assert!(
        default.is_file(),
        "aa2c Phase 2 binary not found at {}; build with prepare_aa2c_native or set AA2C_BIN",
        default.display()
    );
    default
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

fn lane_str(k: LaneKind) -> &'static str {
    match k {
        LaneKind::Bool => "bool",
        _ => "i32",
    }
}

/// Serialize a CheckedModule (including `DefKind::Foreign` + `FFI_FN` metadata,
/// and optional `ENTRY -1` for library modules without `main`) into `auto.hir.checked/1`.
fn serialize_checked_hir_with_foreign(
    checked: &CheckedModule,
    pkg_name: &str,
    allow_no_entry: bool,
) -> String {
    let m = &checked.bundle().modules[0];

    // Only serialize scalar/fn types referenced by defs or bodies (TextRecord pre-interns
    // unused `str`/`Str` slots even for pure-scalar kernels like AutoOS `kernel.at`).
    let mut type_remap: Vec<Option<usize>> = vec![None; m.types.len()];
    let mut emitted_types: Vec<usize> = Vec::new();
    let mut builtin_map: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (tid, td) in m.types.iter().enumerate() {
        match &td.kind {
            TypeKind::I32 => {
                let nid = emitted_types.len();
                type_remap[tid] = Some(nid);
                emitted_types.push(tid);
                builtin_map.entry("i32").or_insert(nid);
            }
            TypeKind::Bool => {
                let nid = emitted_types.len();
                type_remap[tid] = Some(nid);
                emitted_types.push(tid);
                builtin_map.entry("bool").or_insert(nid);
            }
            TypeKind::Function(_) => {
                let nid = emitted_types.len();
                type_remap[tid] = Some(nid);
                emitted_types.push(tid);
            }
            TypeKind::Str | TypeKind::StrOwned | TypeKind::Char => {
                // Skip unreferenced TextRecord pre-interned string/char slots
            }
            other => panic!("unexpected TypeKind in Phase 2 scalar/foreign: {other:?}"),
        }
    }

    let base_type_count = emitted_types.len();
    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let mut ensure_builtin = |b: BuiltinType| {
        let k = builtin_kind_str(b);
        if !builtin_map.contains_key(k) {
            let tid = base_type_count + extra_builtins.len();
            builtin_map.insert(k, tid);
            extra_builtins.push(b);
        }
    };
    for &orig_tid in &emitted_types {
        if let TypeKind::Function(sig) | TypeKind::Closure(sig) = &m.types[orig_tid].kind {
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
            TypeUse::Ref(tid) => type_remap[tid.0 as usize]
                .unwrap_or_else(|| panic!("referenced non-scalar tid {}", tid.0)),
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
    let entry_def_id: i64 = m
        .defs
        .iter()
        .enumerate()
        .find(|(_, d)| {
            matches!(d.kind, DefKind::Function { .. })
                && clean_def_name(d.name_for_diagnostic()) == "main"
        })
        .map(|(i, _)| i as i64)
        .unwrap_or(-1);
    if !allow_no_entry {
        assert!(entry_def_id >= 0, "entry `main` missing for exe HIR");
    }

    let total_types = base_type_count + extra_builtins.len();
    let mut out = String::new();
    out.push_str("AA2R_HIR\t1\n");
    out.push_str("SCHEMA\tauto.hir.checked/1\n");
    out.push_str("STATUS\tchecked\n");
    out.push_str(&format!("PACKAGE\t{pkg_name}\n"));
    out.push_str(&format!("ENTRY\t{entry_def_id}\n"));
    out.push_str("MODULE\t0\tmain\n");

    for (new_tid, &orig_tid) in emitted_types.iter().enumerate() {
        match &m.types[orig_tid].kind {
            TypeKind::I32 => out.push_str(&format!("TYPE\t{new_tid}\ti32\n")),
            TypeKind::Bool => out.push_str(&format!("TYPE\t{new_tid}\tbool\n")),
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{new_tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
            }
            other => panic!("unexpected TypeKind in Phase 2 scalar/foreign: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
    }

    let mut ffi_lines = Vec::new();
    let mut fid = 0usize;
    for (did, d) in m.defs.iter().enumerate() {
        let orig_fn_tid = d.kind.fn_type().expect("fn type").0 as usize;
        let fn_tid = type_remap[orig_fn_tid].expect("fn type remapped");
        let ret_tid = match &m.types[orig_fn_tid].kind {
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
            DefKind::Foreign { declaration, .. } => {
                let rlane = lane_str(declaration.result());
                let fallible = matches!(declaration.function.form, FnForm::Fallible { .. });
                let rspec = match (&declaration.context_symbol, fallible) {
                    (Some(ctx), true) => format!("fallible_ctx:{ctx}:{rlane}"),
                    (Some(ctx), false) => format!("pure_ctx:{ctx}:{rlane}"),
                    (None, true) => format!("fallible:{rlane}"),
                    (None, false) => rlane.to_string(),
                };
                let pcsv = if declaration.params().is_empty() {
                    "-".to_string()
                } else {
                    declaration
                        .params()
                        .iter()
                        .map(|k| lane_str(*k))
                        .collect::<Vec<_>>()
                        .join(",")
                };
                ffi_lines.push(format!(
                    "FFI_FN\t{fid}\t0\t{}\t{}\t{rspec}\t{pcsv}\n",
                    declaration.name, declaration.function.symbol
                ));
                fid += 1;
                out.push_str(&format!(
                    "DEF\t{did}\tforeign\t0\t{}\t{fn_tid}\t{ret_tid}\t-1\n",
                    declaration.name
                ));
            }
        }
    }
    for line in ffi_lines {
        out.push_str(&line);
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
                other => panic!("unexpected ExprKind in Phase 2: {other:?}"),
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
                    other => panic!("unexpected Stmt in Phase 2: {other:?}"),
                }
            }
        }
    }

    out.push_str(&format!("END\t{}\t{}\n", m.defs.len(), total_types));
    out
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
        .expect("spawn freestanding gcc");
    assert!(
        cc.status.success(),
        "freestanding gcc failed for {label}:\nstderr:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
    );
}

fn compile_foreign_source_scalar(
    src: &str,
    module_path: &str,
    caps: &[String],
    foreign: &AdmittedForeign,
) -> (CheckedModule, String) {
    let program = parse_program_with(src, SourceProfile::TextRecord)
        .unwrap_or_else(|d| panic!("parse failed for {module_path}: {d:?}"));
    let supply = resolve::ForeignOnlySupply::new(foreign);
    let resolved = resolve::resolve_text_record_with_foreign(
        &program,
        caps,
        SourceProfile::TextRecord,
        &supply,
    )
    .unwrap_or_else(|d| panic!("resolve failed for {module_path}: {d:?}"));
    let parts = emit_resolved_parts(&resolved, src, module_path, SourceProfile::Scalar)
        .unwrap_or_else(|d| panic!("emit parts failed for {module_path}: {d:?}"));
    let checked = ace_core::verify::verify_foreign_scalar(parts.bundle, foreign)
        .unwrap_or_else(|d| panic!("verify_foreign_scalar failed for {module_path}: {d:?}"));
    (checked, parts.input_hash)
}

fn compile_foreign_source_text_record(
    src: &str,
    module_path: &str,
    caps: &[String],
    foreign: &AdmittedForeign,
) -> (CheckedModule, String) {
    let program = parse_program_with(src, SourceProfile::TextRecord)
        .unwrap_or_else(|d| panic!("parse failed for {module_path}: {d:?}"));
    let supply = resolve::ForeignOnlySupply::new(foreign);
    let resolved = resolve::resolve_text_record_with_foreign(
        &program,
        caps,
        SourceProfile::TextRecord,
        &supply,
    )
    .unwrap_or_else(|d| panic!("resolve failed for {module_path}: {d:?}"));
    let parts = emit_resolved_parts(&resolved, src, module_path, SourceProfile::TextRecord)
        .unwrap_or_else(|d| panic!("emit parts failed for {module_path}: {d:?}"));
    let checked = ace_core::verify::verify_foreign_text_record(parts.bundle, foreign)
        .unwrap_or_else(|d| panic!("verify_foreign_text_record failed for {module_path}: {d:?}"));
    (checked, parts.input_hash)
}

const C938_PROVIDER_C: &str = r#"
#include <stdint.h>

static int32_t g_calls = 0;
static int32_t g_trace = 0;
unsigned char provider_ctx = 7;

int32_t provider_add(int32_t a, int32_t b) {
    g_calls += 1;
    return a + b;
}

uint8_t provider_not(uint8_t x) {
    g_calls += 1;
    return x ? 0u : 1u;
}

int32_t provider_div(void *ctx, int32_t a, int32_t b, int32_t *out) {
    g_calls += 1;
    if (!ctx || (*(unsigned char *)ctx) != 7) { return -9; }
    if (b == 0) { return -2; }
    if (a == INT32_MIN && b == -1) { return -3; }
    *out = a / b;
    return 0;
}

int32_t provider_tick(int32_t v) {
    g_calls += 1;
    g_trace = g_trace * 10 + v;
    return v;
}

int32_t provider_trace(void) {
    return g_trace;
}

int32_t provider_calls(void) {
    return g_calls;
}

int32_t provider_mix(int32_t a, uint8_t b, int32_t c, uint8_t d, int32_t e) {
    g_calls += 1;
    return a * 100 + (b ? 10 : 0) + c * 2 + (d ? 1 : 0) + e;
}
"#;

const C938_DRIVER_C: &str = r#"
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include "a2x_c_runtime.h"

extern a2x_result fn_main(void);

int main(void) {
    a2x_result r = fn_main();
    if (r.trap == A2X_TRAP_NONE) {
        printf("value:%" PRId32 "\n", r.value);
    } else {
        printf("trap:%s\n", a2x_trap_name(r.trap));
    }
    return 0;
}
"#;

#[derive(serde::Deserialize)]
struct Deck938 {
    source: String,
    module: String,
    manifest: ManualManifest,
}

#[test]
fn aa2c_vs_ra2c_938_foreign_scalar_parity() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("938_parity");
    let cases_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../auto-lang/test/cases/ace-ca-d-source-938/src");

    // All 12 valid executable foreign scalar decks from PLAN-938:
    let decks: &[(&str, i32, &str, &str)] = &[
        ("add", 0, "value:42\n", ""),
        ("and", 0, "value:0\n", ""),
        ("bias", 0, "value:42\n", ""),
        ("bool-false", 0, "value:42\n", ""),
        ("bool-true", 0, "value:42\n", ""),
        ("fallible", 0, "value:42\n", ""),
        ("mixed", 0, "value:117\n", ""),
        ("named-order", 0, "value:325\n", ""),
        ("or", 0, "value:0\n", ""),
        ("order", 0, "value:5233\n", ""),
        ("overflow", 70, "", "foreign.status=-3\n"),
        ("zero", 70, "", "foreign.status=-2\n"),
    ];

    let mut passed = 0usize;
    for &(name, exp_code, exp_out, exp_err) in decks {
        let deck_text = fs::read_to_string(cases_dir.join(format!("{name}.atomdata")))
            .unwrap_or_else(|e| panic!("read {name}.atomdata: {e}"));
        let deck: Deck938 = serde_json::from_str(&deck_text)
            .unwrap_or_else(|e| panic!("parse {name}.atomdata: {e}"));
        let mut available: std::collections::BTreeSet<String> = deck
            .manifest
            .facts
            .functions
            .iter()
            .map(|f| f.symbol.clone())
            .collect();
        for d in &deck.manifest.declarations {
            if let Some(ctx) = &d.context_symbol {
                available.insert(ctx.clone());
            }
        }
        let authority = HostAuthority {
            review_id: deck.manifest.review_id.clone(),
            contract_digest: deck.manifest.contract_digest().expect("contract digest"),
            provider: deck.manifest.provider.clone(),
            provider_digest: blake3_hex(C938_PROVIDER_C.as_bytes()),
            header_digest: deck.manifest.header_digest.clone(),
            physical_table_digest: deck.manifest.physical_table_digest.clone(),
            target: deck.manifest.target.clone(),
            capabilities: deck.manifest.facts.capabilities.iter().cloned().collect(),
            available_symbols: available,
            binding_generation: 1,
        };
        let caps = deck.manifest.facts.capabilities.clone();
        let foreign = deck.manifest.admit(&authority).expect("admit manifest");
        let (checked, input_hash) =
            compile_foreign_source_scalar(&deck.source, &deck.module, &caps, &foreign);

        // 1. AA2C leg (`aa2c emit-lib`)
        let hir_text = serialize_checked_hir_with_foreign(&checked, &deck.module, false);
        let hir_path = scratch.path().join(format!("{name}.hir"));
        fs::write(&hir_path, &hir_text).expect("write hir");
        let aa_dir = scratch.path().join(format!("aa2c_{name}"));
        let emit = Command::new(&bin)
            .args(["emit-lib"])
            .arg(&hir_path)
            .arg(&aa_dir)
            .output()
            .expect("run aa2c emit-lib");
        assert!(
            emit.status.success(),
            "aa2c emit-lib failed for {name}:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&emit.stdout),
            String::from_utf8_lossy(&emit.stderr)
        );
        assert!(
            !aa_dir.join("main.c").exists(),
            "emit-lib must NOT write main.c for {name}"
        );
        assert!(aa_dir.join("foreign_imports.h").is_file());
        assert!(aa_dir.join("foreign_runtime.c").is_file());
        check_freestanding_gcc(&aa_dir, &format!("aa2c/{name}"));

        // 2. RA2C leg (`ace_a2x_c::foreign::assemble_library`)
        let view = SemanticView::from_checked(&checked).expect("SemanticView");
        let ra_fs = ace_a2x_c::foreign::assemble_library(&view, &foreign, &input_hash)
            .unwrap_or_else(|e| panic!("RA2C assemble_library failed for {name}: {e:?}"));
        let ra_dir = scratch.path().join(format!("ra2c_{name}"));
        fs::create_dir_all(&ra_dir).expect("mkdir ra2c");
        for (p, c) in &ra_fs.files {
            fs::write(ra_dir.join(p), c).expect("write ra2c file");
        }

        // 3. Compile & execute BOTH with real gcc -std=c11 -O2 -Wall -Werror
        let run_leg = |dir: &Path, strict: bool, label: &str| -> (i32, String, String) {
            fs::write(dir.join("provider.c"), C938_PROVIDER_C).expect("write provider.c");
            fs::write(dir.join("driver.c"), C938_DRIVER_C).expect("write driver.c");
            let exe = dir.join("run_938");
            let mut cmd = Command::new("gcc");
            cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
            if !strict {
                cmd.arg("-Wno-unused-but-set-variable");
            }
            let cc = cmd
                .args([
                    "-o",
                    exe.to_str().unwrap(),
                    "driver.c",
                    "generated.c",
                    "foreign_runtime.c",
                    "provider.c",
                ])
                .current_dir(dir)
                .output()
                .expect("gcc");
            assert!(
                cc.status.success(),
                "gcc failed for {label}:\n{}\ngenerated.c:\n{}",
                String::from_utf8_lossy(&cc.stderr),
                fs::read_to_string(dir.join("generated.c")).unwrap_or_default()
            );
            let run = Command::new(&exe).current_dir(dir).output().expect("run");
            (
                run.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&run.stdout).to_string(),
                String::from_utf8_lossy(&run.stderr).to_string(),
            )
        };

        let (aa_code, aa_out, aa_err) = run_leg(&aa_dir, true, &format!("aa2c/{name}"));
        let (ra_code, ra_out, ra_err) = run_leg(&ra_dir, false, &format!("ra2c/{name}"));

        assert_eq!(aa_code, exp_code, "AA2C exit code mismatch for {name}");
        assert_eq!(aa_out, exp_out, "AA2C stdout mismatch for {name}");
        assert_eq!(aa_err, exp_err, "AA2C stderr mismatch for {name}");
        assert_eq!(aa_code, ra_code, "AA2C vs RA2C exit mismatch for {name}");
        assert_eq!(aa_out, ra_out, "AA2C vs RA2C stdout mismatch for {name}");
        assert_eq!(aa_err, ra_err, "AA2C vs RA2C stderr mismatch for {name}");
        passed += 1;
    }

    println!(
        "AA2C_FOREIGN_938_PARITY_PASS cases={passed}/{} freestanding=ok ra2c_parity=100%",
        decks.len()
    );
}

fn autoos_git_show(rev_path: &str) -> Option<String> {
    let repo = Path::new("/home/zpm/autostack/auto-os");
    if !repo.is_dir() {
        return None;
    }
    let out = Command::new("git")
        .args(["-C", repo.to_str().unwrap(), "show", rev_path])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn build_autoos_port_foreign(observe_h: &str, observe_c: &str, gen_num: u64) -> AdmittedForeign {
    let imports = ["port_load", "port_observe", "port_store"];
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let sig = ResourceSig {
        format: RESOURCE_SIG_FORMAT.into(),
        params: vec![ResKind::I32, ResKind::I32],
        form: ResourceForm::Pure { ret: ResOut::I32 },
        atomic: false,
        noescape: false,
        typed_peer: false,
        wide_scalars: false,
        owned_bytes: false,
        repr_c: false,
        typed_handles: false,
        structured_error: None,
        general_callbacks: false,
        typed_slices: false,
        async_completion: false,
    };
    let table = imports
        .iter()
        .map(|name| format!("{name}(i32,i32)->i32"))
        .collect::<Vec<_>>()
        .join("\n");
    let abi = ProviderAbi::current().expect("current host ABI");
    let manifest = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "os126-port-v2".into(),
        provider: "autoos-port".into(),
        header_digest: blake3_hex(observe_h.as_bytes()),
        physical_table_digest: blake3_hex(table.as_bytes()),
        target: abi.target().into(),
        profile: PROFILE.into(),
        callconv: abi.callconv().into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "autoos/port".into(),
            content_version: "v2".into(),
            source: FactsSource::Typed {
                id: "os126-port-v2".into(),
            },
            functions: imports
                .iter()
                .map(|name| FnFact {
                    symbol: (*name).into(),
                    completion: None,
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32; 2],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(sig.clone()),
                })
                .collect(),
            effects: vec!["checked".into()],
            capabilities: caps.clone(),
        },
        declarations: imports
            .iter()
            .map(|name| ManualDecl {
                source_name: (*name).into(),
                symbol: (*name).into(),
                context_symbol: None,
            })
            .collect(),
    };
    let authority = HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: manifest.contract_digest().expect("digest"),
        provider: manifest.provider.clone(),
        provider_digest: blake3_hex(observe_c.as_bytes()),
        header_digest: manifest.header_digest.clone(),
        physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(),
        capabilities: caps.iter().cloned().collect(),
        available_symbols: imports.iter().map(|s| (*s).to_string()).collect(),
        binding_generation: gen_num,
    };
    manifest.admit(&authority).expect("admit autoos port")
}

#[test]
fn aa2c_autoos_kernel_v1_and_v2_host_and_rv32_qemu_parity() {
    let Some(kernel_v2_at) =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/core/kernel_v2.at")
    else {
        panic!("auto-os origin/plan-126-dev kernel_v2.at not found");
    };
    let kernel_v1_at =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/core/kernel.at")
            .expect("kernel.at");
    let choose_at = autoos_git_show(
        "origin/plan-126-dev:experimental/auto-kernel/esp32/port/generator/choose.at",
    )
    .expect("choose.at");
    let observe_h = autoos_git_show(
        "origin/plan-126-dev:experimental/auto-kernel/esp32/port/generator/observe.h",
    )
    .expect("observe.h");
    let observe_v1_c =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/esp32/port/observe.c")
            .expect("observe.c");
    let observe_v2_c =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/esp32/port/observe_v2.c")
            .expect("observe_v2.c");
    let kernel_v1_h =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/esp32/port/kernel.h")
            .expect("kernel.h");
    let kernel_v2_h =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/esp32/port/kernel_v2.h")
            .expect("kernel_v2.h");
    let clock54_h = autoos_git_show(
        "origin/plan-126-dev:experimental/auto-kernel/esp32/port/clock54.h",
    )
    .expect("clock54.h");
    let replay_c =
        autoos_git_show("origin/plan-126-dev:experimental/auto-kernel/esp32/host/replay.c")
            .expect("replay.c");
    let test_v2_c = autoos_git_show(
        "origin/plan-126-dev:experimental/auto-kernel/esp32/host/test_kernel_v2.c",
    )
    .expect("test_kernel_v2.c");

    let bin = aa2c_bin();
    let scratch = ScratchDir::new("autoos_kernels");
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];

    // ---- 1. AutoOS v1 kernel.at (+ choose.at): AA2C emit-lib vs RA2C + host replay.c ----
    let v1_src = format!("{choose_at}\n{kernel_v1_at}");
    let v1_foreign = build_autoos_port_foreign(&observe_h, &observe_v1_c, 1);
    let (v1_checked, v1_hash) =
        compile_foreign_source_text_record(&v1_src, "kernel_v1.at", &caps, &v1_foreign);
    let v1_hir = serialize_checked_hir_with_foreign(&v1_checked, "autoos_v1", true);
    let v1_hir_path = scratch.path().join("kernel_v1.hir");
    fs::write(&v1_hir_path, &v1_hir).expect("write v1 hir");
    let v1_aa = scratch.path().join("v1_aa2c");
    let st = Command::new(&bin)
        .args(["emit-lib"])
        .arg(&v1_hir_path)
        .arg(&v1_aa)
        .output()
        .expect("aa2c emit-lib v1");
    assert!(
        st.status.success(),
        "aa2c emit-lib v1 failed: {}",
        String::from_utf8_lossy(&st.stderr)
    );
    check_freestanding_gcc(&v1_aa, "aa2c/autoos_kernel_v1");

    let v1_view = SemanticView::from_checked(&v1_checked).expect("v1 view");
    let v1_ra_fs =
        ace_a2x_c::foreign::assemble_library(&v1_view, &v1_foreign, &v1_hash).expect("v1 ra2c");
    let v1_ra = scratch.path().join("v1_ra2c");
    fs::create_dir_all(&v1_ra).expect("mkdir v1_ra");
    for (p, c) in &v1_ra_fs.files {
        fs::write(v1_ra.join(p), c).expect("write v1 ra");
    }

    let run_v1_replay = |dir: &Path, strict: bool, tag: &str| -> String {
        fs::write(dir.join("clock54.h"), &clock54_h).unwrap();
        fs::write(dir.join("observe.h"), &observe_h).unwrap();
        fs::write(dir.join("observe.c"), &observe_v1_c).unwrap();
        fs::write(dir.join("kernel.h"), &kernel_v1_h).unwrap();
        fs::write(dir.join("replay.c"), &replay_c).unwrap();
        let exe = dir.join("replay_bin");
        let mut cmd = Command::new("gcc");
        cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
        if !strict {
            cmd.arg("-Wno-unused-but-set-variable");
        }
        let cc = cmd
            .args([
                "-I.",
                "-o",
                exe.to_str().unwrap(),
                "replay.c",
                "observe.c",
                "generated.c",
            ])
            .current_dir(dir)
            .output()
            .expect("gcc replay");
        assert!(
            cc.status.success(),
            "gcc replay failed ({tag}):\n{}",
            String::from_utf8_lossy(&cc.stderr)
        );
        let run = Command::new(&exe).current_dir(dir).output().expect("run replay");
        assert!(
            run.status.success(),
            "replay failed ({tag}): {}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).to_string()
    };
    let v1_aa_out = run_v1_replay(&v1_aa, true, "aa2c/v1");
    let v1_ra_out = run_v1_replay(&v1_ra, false, "ra2c/v1");
    assert_eq!(v1_aa_out, v1_ra_out, "AutoOS v1 replay AA2C vs RA2C mismatch");

    // ---- 2. AutoOS v2 kernel_v2.at: AA2C emit-lib vs RA2C + host test_kernel_v2.c ----
    let v2_foreign = build_autoos_port_foreign(&observe_h, &observe_v2_c, 2);
    let (v2_checked, v2_hash) =
        compile_foreign_source_text_record(&kernel_v2_at, "kernel_v2.at", &caps, &v2_foreign);
    let v2_hir = serialize_checked_hir_with_foreign(&v2_checked, "autoos_v2", true);
    let v2_hir_path = scratch.path().join("kernel_v2.hir");
    fs::write(&v2_hir_path, &v2_hir).expect("write v2 hir");
    let v2_aa = scratch.path().join("v2_aa2c");
    let st2 = Command::new(&bin)
        .args(["emit-lib"])
        .arg(&v2_hir_path)
        .arg(&v2_aa)
        .output()
        .expect("aa2c emit-lib v2");
    assert!(
        st2.status.success(),
        "aa2c emit-lib v2 failed: {}",
        String::from_utf8_lossy(&st2.stderr)
    );
    check_freestanding_gcc(&v2_aa, "aa2c/autoos_kernel_v2");

    let v2_view = SemanticView::from_checked(&v2_checked).expect("v2 view");
    let v2_ra_fs =
        ace_a2x_c::foreign::assemble_library(&v2_view, &v2_foreign, &v2_hash).expect("v2 ra2c");
    let v2_ra = scratch.path().join("v2_ra2c");
    fs::create_dir_all(&v2_ra).expect("mkdir v2_ra");
    for (p, c) in &v2_ra_fs.files {
        fs::write(v2_ra.join(p), c).expect("write v2 ra");
    }

    let run_v2_host = |dir: &Path, strict: bool, tag: &str| -> String {
        fs::write(dir.join("observe.h"), &observe_h).unwrap();
        fs::write(dir.join("observe_v2.c"), &observe_v2_c).unwrap();
        fs::write(dir.join("kernel_v2.h"), &kernel_v2_h).unwrap();
        fs::write(dir.join("test_kernel_v2.c"), &test_v2_c).unwrap();
        let exe = dir.join("test_v2_bin");
        let mut cmd = Command::new("gcc");
        cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
        if !strict {
            cmd.arg("-Wno-unused-but-set-variable");
        }
        let cc = cmd
            .args([
                "-I.",
                "-o",
                exe.to_str().unwrap(),
                "test_kernel_v2.c",
                "observe_v2.c",
                "generated.c",
            ])
            .current_dir(dir)
            .output()
            .expect("gcc test_kernel_v2");
        assert!(
            cc.status.success(),
            "gcc test_kernel_v2 failed ({tag}):\n{}",
            String::from_utf8_lossy(&cc.stderr)
        );
        let run = Command::new(&exe).current_dir(dir).output().expect("run v2");
        assert!(
            run.status.success(),
            "test_kernel_v2 failed ({tag}): {}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).to_string()
    };
    let v2_aa_out = run_v2_host(&v2_aa, true, "aa2c/v2");
    let v2_ra_out = run_v2_host(&v2_ra, false, "ra2c/v2");
    assert_eq!(v2_aa_out, v2_ra_out, "AutoOS v2 host AA2C vs RA2C mismatch");

    // ---- 3. Spark ESP32-P4/C6/C3/S3 Cross-Compile + Zero-Leak + QEMU RV32 4-Task Bare-Metal Proof ----
    let activate = Path::new("/home/zpm/autostack/plan-artifacts/plan-126/sdk/activate-local.sh");
    assert!(
        activate.is_file(),
        "Spark ESP-IDF SDK activate-local.sh missing at {}",
        activate.display()
    );
    let rv_dir = scratch.path().join("rv32_baremetal");
    fs::create_dir_all(&rv_dir).unwrap();
    for rel in [
        "entry.S",
        "v2_baremetal.c",
        "context.h",
        "machine.h",
        "soc.h",
        "boot_p4.ld",
        "boot_c6.ld",
        "boot_c3.ld",
    ] {
        let content = autoos_git_show(&format!(
            "origin/plan-126-dev:experimental/auto-kernel/esp32/port/riscv32/{rel}"
        ))
        .unwrap_or_else(|| panic!("missing riscv32/{rel}"));
        fs::write(rv_dir.join(rel), content).unwrap();
    }
    fs::write(rv_dir.join("clock54.h"), &clock54_h).unwrap();

    let script = format!(
        r#"set -euo pipefail
source "{activate}"
V2="{v2}"
RV="{rv}"
OUT="{out}"
mkdir -p "$OUT/p4" "$OUT/c6" "$OUT/c3" "$OUT/s3" "$OUT/logs"

# Cross-compile AA2C kernel_v2 generated.c with STRICT -Wall -Werror (ZERO -Wno-unused-but-set-variable!)
riscv32-esp-elf-gcc -O2 -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"$V2" -c "$V2/generated.c" -o "$OUT/p4/generated.o"
riscv32-esp-elf-gcc -O2 -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imac_zicsr_zifencei  -mabi=ilp32 -I"$V2" -c "$V2/generated.c" -o "$OUT/c6/generated.o"
xtensa-esp32s3-elf-gcc -O2 -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -mabi=call0 -I"$V2" -c "$V2/generated.c" -o "$OUT/s3/generated.o"

# Symbol leak audit: 0 libc / 0 FreeRTOS undefined symbols across P4, C6, S3
for pair in "p4:riscv32-esp-elf-nm" "c6:riscv32-esp-elf-nm" "s3:xtensa-esp32s3-elf-nm"; do
    arch="${{pair%%:*}}"
    nmbin="${{pair#*:}}"
    undefs=$("$nmbin" -u "$OUT/$arch/generated.o" | awk '{{print $NF}}')
    for sym in printf fprintf puts malloc calloc realloc free vTaskStartScheduler xTaskCreate xQueueCreate vTaskDelay; do
        if echo "$undefs" | grep -qx "$sym"; then
            echo "LEAK:$arch:$sym" >&2
            exit 1
        fi
    done
done

# Build -nostdlib 4-task bare-metal AutoOS v2 ELF & Flash image for ESP32-C3 using AA2C generated.c!
CFLAGS="-I$RV -I$V2 -std=c11 -O2 -g -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imc_zicsr_zifencei -mabi=ilp32 -DOS126_CHIP_ESP32C3"
riscv32-esp-elf-gcc $CFLAGS -c "$RV/entry.S"        -o "$OUT/c3/entry.o"
riscv32-esp-elf-gcc $CFLAGS -c "$RV/v2_baremetal.c" -o "$OUT/c3/v2_baremetal.o"
riscv32-esp-elf-gcc $CFLAGS -c "$V2/observe_v2.c"   -o "$OUT/c3/observe_v2.o"
riscv32-esp-elf-gcc $CFLAGS -c "$V2/generated.c"    -o "$OUT/c3/generated.o"
riscv32-esp-elf-gcc -march=rv32imc_zicsr_zifencei -mabi=ilp32 -nostdlib -T "$RV/boot_c3.ld" \
    "$OUT/c3/entry.o" "$OUT/c3/v2_baremetal.o" "$OUT/c3/observe_v2.o" "$OUT/c3/generated.o" \
    -o "$OUT/c3/v2_own.elf"
esptool.py --chip esp32c3 elf2image --elf-sha256-offset 0x20 --flash_size 4MB \
    --flash_mode dio --flash_freq 40m --pad-to-size 4MB \
    -o "$OUT/c3/v2_own.bin" "$OUT/c3/v2_own.elf" >/dev/null
riscv32-esp-elf-size "$OUT/c3/v2_own.elf"

# Cold-boot AA2C-compiled bare-metal 4-task AutoOS v2 on qemu-system-riscv32!
/usr/bin/python3 - "$OUT" <<'PY'
import re, subprocess, sys, time
from pathlib import Path
out = Path(sys.argv[1])
image = out / "c3/v2_own.bin"
uart = out / "logs/c3.uart"
logf = out / "logs/c3.log"
found = list(Path("/home/zpm/autostack/plan-artifacts/plan-126/tools").rglob("esp32c3-rom.bin"))
assert found, "esp32c3-rom.bin not found"
cmd = [
    "qemu-system-riscv32", "-machine", "esp32c3", "-L", str(found[0].parent),
    "-display", "none", "-monitor", "none",
    "-serial", f"file:{{uart}}",
    "-drive", f"file={{image}},if=mtd,format=raw,readonly=on",
    "-no-reboot",
    "-icount", "shift=5,align=off,sleep=off",
]
with logf.open("wb") as lf:
    proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=lf, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 8.0
        while time.monotonic() < deadline and proc.poll() is None:
            data = uart.read_bytes() if uart.exists() else b""
            if re.search(rb"OS126 V2_RV32 (?:PASS|FAIL)[^\n]*\r?\n", data):
                break
            time.sleep(0.02)
        else:
            raise SystemExit("QEMU timeout: " + (uart.read_text(errors="replace") if uart.exists() else "<empty>"))
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(timeout=2)
text = uart.read_text(errors="replace")
for line in text.splitlines():
    if line.startswith("OS126 "):
        print(line)
assert "OS126 V2_RV32 PASS " in text, f"QEMU failed:\n{{text}}"
assert "pip_boosts=1" in text and "pip_beat_mid=1" in text and "guards=ok" in text, f"PIP check failed:\n{{text}}"
print("AA2C_QEMU_RV32_V2_PASS")
PY
"#,
        activate = activate.display(),
        v2 = v2_aa.display(),
        rv = rv_dir.display(),
        out = scratch.path().join("esp32_out").display(),
    );

    let sh = Command::new("bash")
        .args(["-c", &script])
        .output()
        .expect("run esp32 cross-compile + qemu");
    let sh_out = String::from_utf8_lossy(&sh.stdout);
    let sh_err = String::from_utf8_lossy(&sh.stderr);
    assert!(
        sh.status.success(),
        "ESP32 cross-compile / QEMU RV32 failed:\nstdout:\n{sh_out}\nstderr:\n{sh_err}"
    );
    assert!(sh_out.contains("AA2C_QEMU_RV32_V2_PASS"));
    println!("AA2C_AUTOOS_V1_V2_ESP32_QEMU_PASS\n{sh_out}");
}

#[test]
fn aa2c_emit_lib_determinism_and_negative_controls() {
    let bin = aa2c_bin();
    let scratch = ScratchDir::new("lib_det_neg");

    // 1. Library HIR with ENTRY -1 + foreign import
    let lib_hir = "\
AA2R_HIR\t1\n\
SCHEMA\tauto.hir.checked/1\n\
STATUS\tchecked\n\
PACKAGE\tdetlib\n\
ENTRY\t-1\n\
MODULE\t0\tmain\n\
TYPE\t0\ti32\n\
TYPE\t1\tfn\t2\t0\n\
DEF\t0\tforeign\t0\tport_add\t1\t0\t-1\n\
DEF\t1\tfn\t0\thelper\t1\t0\t0\n\
FFI_FN\t0\t0\tport_add\tc_port_add\ti32\ti32,i32\n\
BODY\t0\t1\t0\t2\t0\t3\t1\t0\n\
LOCAL\t0\t0\tparam\t0\t0\ta\n\
LOCAL\t1\t0\tparam\t1\t0\tb\n\
EXPR\t0\t0\tread_local\t0\t0\t0\t-\n\
EXPR\t1\t0\tread_local\t1\t0\t0\t-\n\
EXPR\t2\t0\tcall\t0\t2\t0\t0,1|0:0,1:1\n\
BLOCK\t0\t1\n\
STMT\treturn\t2\t0\t0\n\
END\t2\t2\n";
    let hir_path = scratch.path().join("detlib.hir");
    fs::write(&hir_path, lib_hir).unwrap();

    // Negative control: `aa2c emit` (exe mode) MUST reject ENTRY -1 fail-closed with zero files created!
    let bad_exe_out = scratch.path().join("should_not_exist");
    let bad = Command::new(&bin)
        .args(["emit"])
        .arg(&hir_path)
        .arg(&bad_exe_out)
        .output()
        .expect("run aa2c emit on lib");
    assert!(!bad.status.success(), "exe emit must reject ENTRY -1");
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("AA2C_REJECT:MISSING_ENTRY:"),
        "expected MISSING_ENTRY reject, got: {stderr}"
    );
    assert!(
        !bad_exe_out.exists(),
        "fail-closed exe emit must not create output directory"
    );

    // Determinism: double `aa2c emit-lib` must match byte-for-byte across all 5 files
    let out1 = scratch.path().join("lib1");
    let out2 = scratch.path().join("lib2");
    for out in [&out1, &out2] {
        let st = Command::new(&bin)
            .args(["emit-lib"])
            .arg(&hir_path)
            .arg(out)
            .output()
            .expect("emit-lib");
        assert!(
            st.status.success(),
            "emit-lib failed: {}",
            String::from_utf8_lossy(&st.stderr)
        );
        assert!(!out.join("main.c").exists(), "emit-lib must not emit main.c");
    }
    for fname in [
        "a2x_c_runtime.h",
        "generated.c",
        "foreign_imports.h",
        "foreign_runtime.c",
        "manifest.json",
    ] {
        let b1 = fs::read(out1.join(fname)).expect(fname);
        let b2 = fs::read(out2.join(fname)).expect(fname);
        assert_eq!(b1, b2, "double emit-lib mismatch for {fname}");
    }
}
