//! PLAN-1304 (`FFI-1B`): Complete Scalar Types Matrix (`u32`, `i64`, `u64`, `f32`, `f64`, `char`, `void`).
//! - V-01: AV/C across all wide/unsigned/float/char/void scalars + mixed GP/FP Win64 stack spill + `-0.0f32` bit preservation + fallible `i64`.
//! - V-02: AV/Rust symmetric provider + negative invalid `char` surrogate (`0xD800`) rejection (`foreign.char`).
//! - V-03: AC Cranelift native PE execution parity on the exact same C source.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_dll_with, build_source, c_authority, open_c_provider, open_session_from_build,
    sdk_include_dirs, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::RESOURCE_CAP;
use std::path::PathBuf;

struct Scope(PathBuf);
impl std::ops::Deref for Scope {
    type Target = std::path::Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!("p1304-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

const C_HEADER: &str = r#"// auto-ffi-c provider p1304_c/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
#include <stdbool.h>
typedef uint32_t char32_t;

// auto-ffi-c fn c1304_u32_add form=pure ret=u32
uint32_t c1304_u32_add(uint32_t a, uint32_t b);

// auto-ffi-c fn c1304_i64_sub form=pure ret=i64
int64_t c1304_i64_sub(int64_t a, int64_t b);

// auto-ffi-c fn c1304_u64_mul form=pure ret=u64
uint64_t c1304_u64_mul(uint64_t a, uint32_t b);

// auto-ffi-c fn c1304_make_neg_zero_f32 form=pure ret=f32
float c1304_make_neg_zero_f32(void);

// auto-ffi-c fn c1304_f32_id form=pure ret=f32
float c1304_f32_id(float x);

// auto-ffi-c fn c1304_f32_bits form=pure ret=u32
uint32_t c1304_f32_bits(float x);

// auto-ffi-c fn c1304_f64_gp_fp_spill form=pure ret=f64
double c1304_f64_gp_fp_spill(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g);

// auto-ffi-c fn c1304_f64_eq_int form=pure ret=bool
bool c1304_f64_eq_int(double got, double expected);

// auto-ffi-c fn c1304_char_next form=pure ret=char
char32_t c1304_char_next(char32_t c);

// auto-ffi-c fn c1304_char_code form=pure ret=u32
uint32_t c1304_char_code(char32_t c);

// auto-ffi-c fn c1304_void_add form=pure ret=void
void c1304_void_add(uint64_t delta);

// auto-ffi-c fn c1304_void_get form=pure ret=u64
uint64_t c1304_void_get(void);

// auto-ffi-c fn c1304_fallible_i64 form=fallible ret=i64 errors=neg:-2
int32_t c1304_fallible_i64(int64_t x, int64_t* out);

// auto-ffi-c fn c1304_bad_char form=pure ret=char
char32_t c1304_bad_char(void);
"#;

const C_IMPL: &str = r#"#include "p1304_c.h"

static uint64_t g_acc = 0;

uint32_t c1304_u32_add(uint32_t a, uint32_t b) {
    return a + b;
}

int64_t c1304_i64_sub(int64_t a, int64_t b) {
    return a - b;
}

uint64_t c1304_u64_mul(uint64_t a, uint32_t b) {
    return a * (uint64_t)b;
}

float c1304_make_neg_zero_f32(void) {
    union { float f; uint32_t u; } v;
    v.u = 0x80000000u;
    return v.f;
}

float c1304_f32_id(float x) {
    return x;
}

uint32_t c1304_f32_bits(float x) {
    union { float f; uint32_t u; } v;
    v.f = x;
    return v.u;
}

double c1304_f64_gp_fp_spill(int64_t a, float b, uint32_t c, double d, float e, uint64_t f, double g) {
    return (double)a + (double)b + (double)c + d + (double)e + (double)f + g;
}

bool c1304_f64_eq_int(double got, double expected) {
    return got == expected;
}

char32_t c1304_char_next(char32_t c) {
    return c + 1;
}

uint32_t c1304_char_code(char32_t c) {
    return (uint32_t)c;
}

void c1304_void_add(uint64_t delta) {
    g_acc += delta;
}

uint64_t c1304_void_get(void) {
    return g_acc;
}

int32_t c1304_fallible_i64(int64_t x, int64_t* out) {
    if (x < 0) {
        return -2;
    }
    *out = x * 3;
    return 0;
}

char32_t c1304_bad_char(void) {
    return 0xD800u;
}
"#;

const C_SOURCE_OK: &str = r#"use.c p1304_c

fn main() int {
    let u = c1304_u32_add(2000000000.to(u32), 1000000005.to(u32))
    let expect_u = 2000000000.to(u32) + 1000000005.to(u32)
    if u != expect_u { return -1 }

    let i = c1304_i64_sub(2000000000.to(i64) * 3.to(i64), 1000000000.to(i64))
    let expect_i = 2000000000.to(i64) * 2.to(i64) + 1000000000.to(i64)
    if i != expect_i { return -2 }

    let big_u = c1304_u64_mul(1000000000.to(u64), 10.to(u32))
    let expect_big_u = 2000000000.to(u64) * 5.to(u64)
    if big_u != expect_big_u { return -3 }

    let nz = c1304_f32_id(c1304_make_neg_zero_f32())
    let nz_bits = c1304_f32_bits(nz)
    if nz_bits != (1073741824.to(u32) * 2.to(u32)) { return -4 }

    let mixed = c1304_f64_gp_fp_spill(100.to(i64), 1.5.to(f32), 20.to(u32), 2.25.to(f64), 3.5.to(f32), 40.to(u64), 0.75.to(f64))
    if !c1304_f64_eq_int(mixed, 168.0.to(f64)) { return -5 }

    let c1 = c1304_char_next('A')
    if c1304_char_code(c1) != 66.to(u32) { return -6 }
    let rocket = char.from_codepoint(128640)
    if c1304_char_code(c1304_char_next(rocket)) != 128641.to(u32) { return -7 }

    c1304_void_add(77.to(u64))
    c1304_void_add(23.to(u64))
    let acc = c1304_void_get()
    if acc != 100.to(u64) { return -8 }

    let fal = c1304_fallible_i64(2000000000.to(i64))
    if fal != (2000000000.to(i64) * 3.to(i64)) { return -9 }

    return 1304
}
"#;

fn run_foreign_av(
    source: &str,
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1304", "m1304");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_aggregates_product(
        source,
        "p1304",
        &caps,
        "p1304",
        "m1304",
        &mut query,
    )
    .expect("compiles aggregates wide foreign");
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &product.compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lowers closures wide foreign");
    ace_av_core::mir_verify::verify_mir(&mir).expect("mir verifies");
    let encoded = ace_av_core::abc::encode_abc(&mir).unwrap().to_flat();
    let decoded = ace_av_core::abc::decode_abc(&encoded).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, table).expect("admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits {
            wall: std::time::Duration::from_secs(10),
            ..Default::default()
        },
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("authorized run")
    .0
}

#[test]
fn ffi_1b_1304_v01_avc_wide_scalars_and_v03_ac_native_parity() {
    let root = scope("c");
    let proj = root.join("c-proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("p1304_c.h"), C_HEADER).unwrap();
    std::fs::write(proj.join("p1304_c.c"), C_IMPL).unwrap();

    let source_ok = C_SOURCE_OK;
    let provider = open_c_provider(&proj, "p1304_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build_c_dll_with");
    let lib = RawLibrary::load(&dll).expect("RawLibrary::load");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admits");

    let mut table = ForeignStubTable::new(1);
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib.symbol(sym).expect("symbol present");
        let sig = decl.resource().expect("resource sig");
        assert!(is_dynamic_admissible(sig), "expected dynamic-admissible {sym}");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
    }

    let av_out = run_foreign_av(&source_ok, &admitted, &mut table);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(1304), .. }),
        "AV/C expected 1304, got {av_out:?}"
    );

    // Negative test 1: fallible wide i64 error returns controlled Trap
    let src_fail = r#"use.c p1304_c
fn main() int {
    let v = c1304_fallible_i64((-5).to(i64))
    if v > 0.to(i64) { return 1 }
    return 0
}
"#;
    let av_fail = run_foreign_av(src_fail, &admitted, &mut table);
    assert!(
        matches!(av_fail, ExecOutcome::Trap { .. }),
        "AV/C fallible negative expected Trap, got {av_fail:?}"
    );

    // Negative test 2: surrogate char return 0xD800 rejects with foreign.char before guest reads it
    let src_bad_char = r#"use.c p1304_c
fn main() int {
    let ch = c1304_bad_char()
    return c1304_char_code(ch).to(int)
}
"#;
    let av_bad_char = run_foreign_av(src_bad_char, &admitted, &mut table);
    assert!(
        matches!(av_bad_char, ExecOutcome::Infra(ref msg) if msg.contains("foreign.char")),
        "AV/C invalid char expected foreign.char rejection, got {av_bad_char:?}"
    );

    // V-03: AC Cranelift native PE execution parity on the exact same source
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1304", "m1304");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        &source_ok,
        "p1304_native",
        &caps,
        &admitted,
        &mut query,
    )
    .expect("compile_source_units");
    let mut objects = Vec::new();
    for unit in &units {
        objects.push(
            ace_native::emit::emit_foreign_unit_coff(unit, &admitted)
                .expect("emit_foreign_unit_coff"),
        );
    }
    let wrapper = ace_native::emit::emit_wrapper_coff(&objects[0].symbol).expect("wrapper");
    let rt_dir = root.join("rt");
    std::fs::create_dir_all(&rt_dir).unwrap();
    std::fs::write(
        rt_dir.join("runtime.c"),
        "int _fltused = 1;\nint ac_rt_char_from_codepoint(int cp) { return (cp < 0 || cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) ? -1 : cp; }\nvoid ace_foreign_fail(int status);\n__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\nvoid ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
    )
    .unwrap();
    let rt_obj = rt_dir.join("runtime.obj");
    ace_abi::ctool::compile_c(&rt_dir.join("runtime.c"), &rt_dir, &rt_obj).unwrap();

    let mut inputs: Vec<ace_native::link_driver::ObjectInput> = objects
        .iter()
        .enumerate()
        .map(|(i, o)| ace_native::link_driver::ObjectInput {
            name: format!("caller-{i}"),
            bytes: o.bytes.clone(),
        })
        .collect();
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "provider".into(),
        bytes: std::fs::read(&provider.object).unwrap(),
    });
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "runtime".into(),
        bytes: std::fs::read(&rt_obj).unwrap(),
    });
    let run_dir = root.join("native-run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &[],
        "plan1304 wide scalars ac parity",
    )
    .expect("link_and_run");
    assert_eq!(run.exit_code, Some(1304), "AC native parity must match AV/C (1304)");
}

const RS_PROVIDER: &str = r#"//! auto-ffi provider p1304_rs/1 target=x86_64-pc-windows-msvc profile=p1304_rs.v1

use std::sync::atomic::{AtomicU64, Ordering};

static G_RS_ACC: AtomicU64 = AtomicU64::new(0);

// auto-ffi fn rs_u32_add symbol=p1304.rs_u32_add.v1 form=pure ret=u32
pub fn rs_u32_add(a: u32, b: u32) -> u32 {
    a.wrapping_add(b)
}

// auto-ffi fn rs_i64_sub symbol=p1304.rs_i64_sub.v1 form=pure ret=i64
pub fn rs_i64_sub(a: i64, b: i64) -> i64 {
    a - b
}

// auto-ffi fn rs_u64_mul symbol=p1304.rs_u64_mul.v1 form=pure ret=u64
pub fn rs_u64_mul(a: u64, b: u32) -> u64 {
    a * (b as u64)
}

// auto-ffi fn rs_make_neg_zero_f32 symbol=p1304.rs_make_neg_zero_f32.v1 form=pure ret=f32
pub fn rs_make_neg_zero_f32() -> f32 {
    -0.0f32
}

// auto-ffi fn rs_f32_id symbol=p1304.rs_f32_id.v1 form=pure ret=f32
pub fn rs_f32_id(x: f32) -> f32 {
    x
}

// auto-ffi fn rs_f32_bits symbol=p1304.rs_f32_bits.v1 form=pure ret=u32
pub fn rs_f32_bits(x: f32) -> u32 {
    x.to_bits()
}

// auto-ffi fn rs_f64_gp_fp_spill symbol=p1304.rs_f64_gp_fp_spill.v1 form=pure ret=f64
pub fn rs_f64_gp_fp_spill(a: i64, b: f32, c: u32, d: f64, e: f32, f: u64, g: f64) -> f64 {
    (a as f64) + (b as f64) + (c as f64) + d + (e as f64) + (f as f64) + g
}

// auto-ffi fn rs_f64_eq symbol=p1304.rs_f64_eq.v1 form=pure ret=bool
pub fn rs_f64_eq(a: f64, b: f64) -> bool {
    a == b
}

// auto-ffi fn rs_char_next symbol=p1304.rs_char_next.v1 form=pure ret=char
pub fn rs_char_next(c: char) -> char {
    char::from_u32((c as u32) + 1).unwrap()
}

// auto-ffi fn rs_char_code symbol=p1304.rs_char_code.v1 form=pure ret=u32
pub fn rs_char_code(c: char) -> u32 {
    c as u32
}

// auto-ffi fn rs_void_add symbol=p1304.rs_void_add.v1 form=pure ret=void
pub fn rs_void_add(delta: u64) {
    G_RS_ACC.fetch_add(delta, Ordering::SeqCst);
}

// auto-ffi fn rs_void_get symbol=p1304.rs_void_get.v1 form=pure ret=u64
pub fn rs_void_get() -> u64 {
    G_RS_ACC.load(Ordering::SeqCst)
}

// auto-ffi fn rs_fallible_i64 symbol=p1304.rs_fallible_i64.v1 form=fallible errors=neg:-2
pub fn rs_fallible_i64(x: i64) -> Option<i64> {
    if x < 0 {
        None
    } else {
        Some(x * 3)
    }
}
"#;

#[test]
fn ffi_1b_1304_v02_avrs_wide_scalars_and_negative_char_surrogate() {
    let root = scope("rs");
    let build = build_source(&root, RS_PROVIDER).expect("build Rust provider");
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");

    let src = r#"use.rs p1304_rs

fn main() int {
    let u = rs_u32_add(2000000000.to(u32), 1000000005.to(u32))
    let expect_u = 2000000000.to(u32) + 1000000005.to(u32)
    if u != expect_u { return -1 }

    let i = rs_i64_sub(2000000000.to(i64) * 3.to(i64), 1000000000.to(i64))
    let expect_i = 2000000000.to(i64) * 2.to(i64) + 1000000000.to(i64)
    if i != expect_i { return -2 }

    let big_u = rs_u64_mul(1000000000.to(u64), 10.to(u32))
    let expect_big_u = 2000000000.to(u64) * 5.to(u64)
    if big_u != expect_big_u { return -3 }

    let nz = rs_f32_id(rs_make_neg_zero_f32())
    if rs_f32_bits(nz) != (1073741824.to(u32) * 2.to(u32)) { return -4 }

    let mixed = rs_f64_gp_fp_spill(100.to(i64), 1.5.to(f32), 20.to(u32), 2.25.to(f64), 3.5.to(f32), 40.to(u64), 0.75.to(f64))
    if !rs_f64_eq(mixed, 168.0.to(f64)) { return -5 }

    let c1 = rs_char_next('A')
    if rs_char_code(c1) != 66.to(u32) { return -6 }
    let rocket = char.from_codepoint(128640)
    if rs_char_code(rs_char_next(rocket)) != 128641.to(u32) { return -7 }

    rs_void_add(77.to(u64))
    rs_void_add(23.to(u64))
    if rs_void_get() != 100.to(u64) { return -8 }

    if rs_fallible_i64(2000000000.to(i64)) != (2000000000.to(i64) * 3.to(i64)) { return -9 }
    return 1304
}
"#;

    let out = run_foreign_av(src, &session.admitted, session.session.table());
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1304), .. }),
        "AV/Rust expected 1304, got {out:?}"
    );

    // Negative check: passing surrogate char 0xD800 via dynamic dispatch rejects BEFORE callee runs
    let decl_ch = session
        .admitted
        .source_declarations_ref()
        .iter()
        .find(|d| d.function.symbol == "p1304_rs_char_next_v1")
        .expect("rs_char_next decl")
        .clone();
    let before = session.session.table().callee_count();
    let err = session
        .session
        .table()
        .dispatch_dynamic(
            &decl_ch,
            &[ace_av_core::foreign_exec::DynamicArg::Char(0xD800)],
            &ace_av_core::av::CancelFlag::new(false),
        )
        .unwrap_err();
    assert!(
        matches!(
            err,
            ace_av_core::foreign_exec::ForeignExecError::Reject(ref r) if r.code == "foreign.char"
        ),
        "{err:?}"
    );
    assert_eq!(session.session.table().callee_count(), before);
}
