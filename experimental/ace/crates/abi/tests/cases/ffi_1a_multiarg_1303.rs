//! PLAN-1303 (`FFI-1A`): Universal multi-arg ABI & dynamic/native dispatch.
//! - V-01: AV/C multi-arg (`0`-arg, `6`-scalar stack spill, `(str, str)->bool`,
//!         mixed reordered `7`-slot, fallible multi-arg).
//! - V-02: AV/Rust multi-arg symmetric provider + invalid UTF-8 on 2nd `&str` reject.
//! - V-03: AC Cranelift native PE execution parity on the exact same C multi-arg source.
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
    let root = std::env::temp_dir().join(format!("p1303-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

const C_HEADER: &str = r#"// auto-ffi-c provider p1303_c/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
#include <stdbool.h>

// auto-ffi-c fn c1303_zero form=pure ret=i32
int32_t c1303_zero(void);

// auto-ffi-c fn c1303_sum6 form=pure ret=i32
int32_t c1303_sum6(int32_t a, int32_t b, int32_t c, int32_t d, int32_t e, int32_t f);

// auto-ffi-c fn c1303_str_eq form=pure ret=bool
bool c1303_str_eq(const uint8_t* a_ptr, uint64_t a_len, const uint8_t* b_ptr, uint64_t b_len);

// auto-ffi-c fn c1303_mix form=pure ret=i32
int32_t c1303_mix(bool flag, const uint8_t* a_ptr, uint64_t a_len, int32_t k, const uint8_t* b_ptr, uint64_t b_len, int32_t m);

// auto-ffi-c fn c1303_checked_cat_len form=fallible errors=too_long:-2
int32_t c1303_checked_cat_len(const uint8_t* a_ptr, uint64_t a_len, const uint8_t* b_ptr, uint64_t b_len, int32_t max_len, int32_t* out);
"#;

const C_IMPL: &str = r#"#include "p1303_c.h"

int32_t c1303_zero(void) {
    return 1000;
}

int32_t c1303_sum6(int32_t a, int32_t b, int32_t c, int32_t d, int32_t e, int32_t f) {
    return a + b + c + d + e + f;
}

bool c1303_str_eq(const uint8_t* a_ptr, uint64_t a_len, const uint8_t* b_ptr, uint64_t b_len) {
    if (a_len != b_len) return false;
    for (uint64_t i = 0; i < a_len; ++i) {
        if (a_ptr[i] != b_ptr[i]) return false;
    }
    return true;
}

int32_t c1303_mix(bool flag, const uint8_t* a_ptr, uint64_t a_len, int32_t k, const uint8_t* b_ptr, uint64_t b_len, int32_t m) {
    (void)a_ptr;
    (void)b_ptr;
    int32_t sel = flag ? k : m;
    return sel + (int32_t)a_len * 10 + (int32_t)b_len;
}

int32_t c1303_checked_cat_len(const uint8_t* a_ptr, uint64_t a_len, const uint8_t* b_ptr, uint64_t b_len, int32_t max_len, int32_t* out) {
    (void)a_ptr;
    (void)b_ptr;
    int32_t total = (int32_t)(a_len + b_len);
    if (total > max_len) {
        return -2;
    }
    *out = total;
    return 0;
}
"#;

const C_SOURCE_OK: &str = r#"use.c p1303_c

fn main() int {
    let z = c1303_zero()
    let s6 = c1303_sum6(1, 2, 3, 4, 5, 6)
    if !c1303_str_eq("auto", "auto") { return -1 }
    if c1303_str_eq("auto", "rust") { return -2 }
    let m1 = c1303_mix(true, "abc", 100, "xy", 50)
    let m2 = c1303_mix(false, "ab", 100, "z", 50)
    let c1 = c1303_checked_cat_len("hi", "auto", 10)
    return z + s6 + m1 + m2 + c1
}
"#;

fn run_foreign_av(
    source: &str,
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1303", "m1303");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "p1303",
        &caps,
        "p1303",
        "m1303",
        &mut query,
    )
    .expect("compiles");
    let mir = ace_lowering::hir_adapter::lower_checked_owned(
        &product.compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lowers");
    ace_av_core::mir_verify::verify_mir(&mir).expect("mir");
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
fn ffi_1a_1303_v01_avc_multiarg_and_v03_ac_native_parity() {
    let root = scope("c");
    let proj = root.join("c-proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("p1303_c.h"), C_HEADER).unwrap();
    std::fs::write(proj.join("p1303_c.c"), C_IMPL).unwrap();

    let provider = open_c_provider(&proj, "p1303_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build_c_dll");
    let lib = RawLibrary::load(&dll).expect("RawLibrary::load");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admits");

    // V-01: AV/C dynamic dispatch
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

    // z=1000, s6=21, m1=100+30+2=132, m2=50+20+1=71, c1=6 -> 1230
    let av_out = run_foreign_av(C_SOURCE_OK, &admitted, &mut table);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(1230), .. }),
        "AV/C expected 1230, got {av_out:?}"
    );

    // Fallible negative check on AV/C (max_len=3 < "hi"+"auto"=6 -> controlled failure)
    let src_fail = r#"use.c p1303_c
fn main() int {
    return c1303_checked_cat_len("hi", "auto", 3)
}
"#;
    let av_fail = run_foreign_av(src_fail, &admitted, &mut table);
    assert!(
        matches!(av_fail, ExecOutcome::Trap { .. }),
        "AV/C fallible failure expected Trap, got {av_fail:?}"
    );

    // V-03: AC Cranelift native PE execution parity on the exact same C_SOURCE_OK
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1303", "m1303");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        C_SOURCE_OK,
        "p1303_native",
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
        "void ace_foreign_fail(int status);\n__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\nvoid ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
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
        "plan1303 multiarg ac parity",
    )
    .expect("link_and_run");
    assert_eq!(run.exit_code, Some(1230), "AC native parity must match AV/C (1230)");
}

const RS_PROVIDER: &str = r#"//! auto-ffi provider p1303_rs/1 target=x86_64-pc-windows-msvc profile=p1303_rs.v1

// auto-ffi fn rs_zero symbol=p1303.rs_zero.v1 form=pure ret=i32
pub fn rs_zero() -> i32 {
    1000
}

// auto-ffi fn rs_sum6 symbol=p1303.rs_sum6.v1 form=pure ret=i32
pub fn rs_sum6(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) -> i32 {
    a + b + c + d + e + f
}

// auto-ffi fn rs_str_eq symbol=p1303.rs_str_eq.v1 form=pure ret=bool
pub fn rs_str_eq(a: &str, b: &str) -> bool {
    a == b
}

// auto-ffi fn rs_mix symbol=p1303.rs_mix.v1 form=pure ret=i32
pub fn rs_mix(flag: bool, a: &str, k: i32, b: &str, m: i32) -> i32 {
    let sel = if flag { k } else { m };
    sel + (a.len() as i32) * 10 + (b.len() as i32)
}

// auto-ffi fn rs_checked_cat_len symbol=p1303.rs_checked_cat_len.v1 form=fallible errors=too_long:-2
pub fn rs_checked_cat_len(a: &str, b: &str, max_len: i32) -> Option<i32> {
    let total = (a.len() + b.len()) as i32;
    if total > max_len {
        None
    } else {
        Some(total)
    }
}
"#;

#[test]
fn ffi_1a_1303_v02_avrs_multiarg_and_negative_utf8_2nd_arg() {
    let root = scope("rs");
    let build = build_source(&root, RS_PROVIDER).expect("build Rust provider");
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");

    let src = r#"use.rs p1303_rs

fn main() int {
    let z = rs_zero()
    let s6 = rs_sum6(1, 2, 3, 4, 5, 6)
    if !rs_str_eq("auto", "auto") { return -1 }
    if rs_str_eq("auto", "rust") { return -2 }
    let m1 = rs_mix(true, "abc", 100, "xy", 50)
    let m2 = rs_mix(false, "ab", 100, "z", 50)
    let c1 = rs_checked_cat_len("hi", "auto", 10)
    return z + s6 + m1 + m2 + c1
}
"#;

    let out = run_foreign_av(src, &session.admitted, session.session.table());
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1230), .. }),
        "AV/Rust expected 1230, got {out:?}"
    );

    // Negative control: invalid UTF-8 in the 2nd `&str` argument must fail BEFORE callee runs
    let decl_eq = session
        .admitted
        .source_declarations_ref()
        .iter()
        .find(|d| d.function.symbol == "p1303_rs_str_eq_v1")
        .expect("rs_str_eq decl")
        .clone();
    let before = session.session.table().callee_count();
    let err = session
        .session
        .table()
        .dispatch_dynamic(
            &decl_eq,
            &[
                ace_av_core::foreign_exec::DynamicArg::ViewText(b"ok"),
                ace_av_core::foreign_exec::DynamicArg::ViewText(&[0xFF, 0xFE]),
            ],
            &ace_av_core::av::CancelFlag::new(false),
        )
        .unwrap_err();
    assert!(
        matches!(
            err,
            ace_av_core::foreign_exec::ForeignExecError::Reject(ref r) if r.code == "foreign.utf8"
        ),
        "{err:?}"
    );
    assert_eq!(session.session.table().callee_count(), before);
}
