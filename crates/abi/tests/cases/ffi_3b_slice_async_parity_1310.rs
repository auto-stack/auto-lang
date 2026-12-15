//! PLAN-1310 (`FFI-3B`): Typed Slice Views (`&[T]`/`&mut [T]`), Controlled `Ptr<T>`,
//! Async FFI (`CompletionPorts` + cancel/late-drop), and 4-Backend Parity (`AV`/`AC`/`A2R`/`A2C`).
//!
//! - V-01 (`AV/C` via `c_auto_import`): `&[f32]`, `&mut [f32]`, `SliceElem::Rec` (`List<Point>`),
//!   `RawPtr` (`allow_unsafe`), and `UNSAFE_RAW_PTR_CAP` missing capability rejection.
//! - V-02 (`AV/Rust` via `rust_import`): `&[i32]` and fallible `Result` `&mut [i32]` verifying commit on
//!   `Ok` and full rollback on `Err`.
//! - V-03 (`AV` & `AC` Async FFI): Real OS `CreateThread` completion + mid-flight cancellation
//!   (`Registered -> Cancelled -> Released -> LateDropped`, zero UAF) + `ASYNC_FFI_CAP` rejection.
//! - V-04 (`AC` Cranelift Win64 PE): `&[f32]`, `SliceElem::Rec`, `&mut [i32]` commit & fallible
//!   rollback, and `RawPtr`.
//! - V-05 (4-Backend Parity): Identical Auto source executed on `AV`, `AC` PE, `A2R` (`rustc`), and
//!   `A2C` (`cl.exe`) against the same C provider library, asserting identical outputs.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_auto_dll, build_c_dll_with, build_source, c_authority, compile_c_unit, open_c_provider,
    open_c_provider_auto, open_session_from_build, sdk_include_dirs, CAutoProvider, CProvider,
    F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignSession,
    ForeignStub, ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{
    ASYNC_FFI_CAP, RESOURCE_CAP, UNSAFE_RAW_PTR_CAP,
};
use ace_foreign_contract::PortEvent;
use auto_bindgen::c_auto_import::CAutoImportConfig;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scope(PathBuf);
impl std::ops::Deref for Scope {
    type Target = Path;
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
    let root = std::env::temp_dir().join(format!(
        "p1310-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn load_c_table(
    provider: &CProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
) -> (RawLibrary, ForeignStubTable) {
    let mut table = ForeignStubTable::new(1);
    let lib = load_c_into_table(provider, admitted, dll, &mut table);
    (lib, table)
}

fn load_c_into_table(
    provider: &CProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
    table: &mut ForeignStubTable,
) -> RawLibrary {
    let lib = RawLibrary::load(dll).expect("load C DLL");
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib
            .symbol(sym)
            .unwrap_or_else(|| panic!("missing C DLL export {sym}"));
        let res = decl.resource().expect("resource signature");
        assert!(
            is_dynamic_admissible(res),
            "C symbol {sym} not dynamic-admissible: {res:?}"
        );
        table
            .insert(ForeignStub {
                provider: provider.manifest.provider.clone(),
                symbol: sym.to_string(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert C stub");
    }
    lib
}

fn load_c_auto_table(
    auto: &CAutoProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
) -> (RawLibrary, ForeignStubTable) {
    let lib = RawLibrary::load(dll).expect("load auto C DLL");
    let mut table = ForeignStubTable::new(1);
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib
            .symbol(sym)
            .unwrap_or_else(|| panic!("missing auto C DLL export {sym}"));
        let res = decl.resource().expect("resource signature");
        assert!(
            is_dynamic_admissible(res),
            "auto C symbol {sym} not dynamic-admissible: {res:?}"
        );
        table
            .insert(ForeignStub {
                provider: auto.provider.manifest.provider.clone(),
                symbol: sym.to_string(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert auto C stub");
    }
    (lib, table)
}

fn run_foreign_session_cancel(
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    session: &mut ForeignSession,
    cancel: &ace_av_core::av::CancelFlag,
) -> Result<ExecOutcome, String> {
    let program = ace_av::foreign_source::compile_foreign_program(
        source, "main.at", "d_main", caps, admitted,
    )
    .expect("compile_foreign_program");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, session.table())
            .expect("admits");
    session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits {
                wall: std::time::Duration::from_secs(10),
                ..Default::default()
            },
            cancel,
        )
        .map(|(out, _)| out)
        .map_err(|e| format!("{e:?}"))
}

fn run_foreign_av(
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let program = ace_av::foreign_source::compile_foreign_program(
        source, "main.at", "d_main", caps, admitted,
    )
    .expect("compile_foreign_program");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, table).expect("admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits {
            wall: std::time::Duration::from_secs(10),
            ..Default::default()
        },
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("execute_foreign")
    .0
}

fn run_avrs(source: &str, caps: &[String], session: &mut F0Session) -> ExecOutcome {
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        caps,
        &session.admitted,
    )
    .expect("avrs app compiles");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &program.owner,
        session.session.table(),
    )
    .expect("avrs admits");
    session
        .session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits {
                wall: std::time::Duration::from_secs(10),
                ..Default::default()
            },
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("avrs runs")
        .0
}

fn run_ac_pe(
    root: &Path,
    tag: &str,
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    extra_objs: &[(&str, &Path)],
) -> i32 {
    let mut query = ace_source_query::SourceQuerySession::new(tag, tag);
    let (_prod, units) =
        ace_native::foreign_lower::compile_source_units(source, tag, caps, admitted, &mut query)
            .expect("compile_source_units AC");
    let mut objects = Vec::new();
    let mut entry = None;
    for unit in &units {
        let object = ace_native::emit::emit_foreign_unit_coff(unit, admitted)
            .expect("emit_foreign_unit_coff");
        if unit.funcs.first().is_some_and(|f| f.name == "d_main") {
            entry = Some(object.symbol.clone());
        }
        objects.push(object);
    }
    let entry_symbol = entry.expect("d_main entry unit");
    let wrapper = ace_native::emit::emit_wrapper_coff(&entry_symbol).expect("wrapper");
    let rt_prep =
        ace_native::collections_runtime::prepare(None).expect("collections_runtime::prepare");
    let rt_dir = root.join(format!("rt_{tag}"));
    std::fs::create_dir_all(&rt_dir).unwrap();
    std::fs::write(
        rt_dir.join("runtime.c"),
        "__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\n\
         void ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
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
    for (name, p) in extra_objs {
        inputs.push(ace_native::link_driver::ObjectInput {
            name: (*name).to_string(),
            bytes: std::fs::read(p).unwrap(),
        });
    }
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "runtime".into(),
        bytes: std::fs::read(&rt_obj).unwrap(),
    });
    let run_dir = root.join(format!("run_{tag}"));
    std::fs::create_dir_all(&run_dir).unwrap();
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &[rt_prep.library],
        "plan1310 ac execution",
    )
    .expect("link_and_run");
    run.exit_code.expect("AC PE exit code")
}

// =========================================================================
// V-01: AV/C via `c_auto_import` (TypedSlice + SliceElem::Rec + RawPtr + cap reject)
// =========================================================================

#[test]
fn v01_av_c_typed_slice_raw_ptr_and_cap_rejection() {
    let root = scope("v01");
    let h_path = root.join("p1310_auto.h");
    let c_path = root.join("p1310_auto.c");
    std::fs::write(
        &h_path,
        r#"#include <stdint.h>
typedef uint64_t size_t;
typedef struct {
    int32_t x;
    int32_t y;
} Pt1310;

int32_t c1310_dot_f32(const float* a, size_t a_len, float* out_scaled, size_t out_len);
int32_t c1310_sum_pts(const Pt1310* pts, size_t len);
uint64_t c1310_raw_alloc(int32_t init_v);
void c1310_raw_write(void* p, int32_t v);
int32_t c1310_raw_read(const void* p);
void c1310_raw_free(void* p);
"#,
    )
    .unwrap();
    std::fs::write(
        &c_path,
        r#"#include "p1310_auto.h"
static int32_t g_v01_raw_slot = 0;

int32_t c1310_dot_f32(const float* a, size_t a_len, float* out_scaled, size_t out_len) {
    size_t n = a_len < out_len ? a_len : out_len;
    float total = 0.0f;
    for (size_t i = 0; i < n; ++i) {
        out_scaled[i] = a[i] * 2.0f;
        total += out_scaled[i];
    }
    return (int32_t)(total + 0.5f);
}

int32_t c1310_sum_pts(const Pt1310* pts, size_t len) {
    int32_t s = 0;
    for (size_t i = 0; i < len; ++i) {
        s += pts[i].x * 10 + pts[i].y;
    }
    return s;
}

uint64_t c1310_raw_alloc(int32_t init_v) {
    g_v01_raw_slot = init_v;
    return (uint64_t)(uintptr_t)&g_v01_raw_slot;
}

void c1310_raw_write(void* p, int32_t v) {
    if (p) *(int32_t*)p = v;
}

int32_t c1310_raw_read(const void* p) {
    return p ? *(const int32_t*)p : -1;
}

void c1310_raw_free(void* p) {
    (void)p;
}
"#,
    )
    .unwrap();

    let mut cfg = CAutoImportConfig::new("p1310_auto");
    cfg.allow_unsafe = true;
    let extra = sdk_include_dirs();
    let auto = open_c_provider_auto(&root, &h_path, &[c_path], &extra, &cfg)
        .expect("open_c_provider_auto");
    let authority = c_authority(&auto.provider, 1);
    let admitted = auto
        .provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit auto C");
    let dll = build_c_auto_dll(&auto, &root, &extra).expect("build auto C DLL");
    let (_lib, mut table) = load_c_auto_table(&auto, &admitted, &dll);

    let app = r#"
use.c p1310_auto

type Pt1310 { x int; y int }

fn main() int {
    var xs = List<f32>.new()
    xs.push(1.5.as(f32))
    xs.push(2.5.as(f32))
    xs.push(3.0.as(f32))
    var ys = List<f32>.new()
    ys.push(0.0.as(f32))
    ys.push(0.0.as(f32))
    ys.push(0.0.as(f32))
    let sum = c1310_dot_f32(xs, ys.mut)
    if sum != 14 { return 101 }
    if ys.get(0) < 2.9.as(f32) || ys.get(2) > 6.1.as(f32) { return 102 }

    var pts = List<Pt1310>.new()
    pts.push(Pt1310(1, 2))
    pts.push(Pt1310(3, 4))
    if c1310_sum_pts(pts) != 46 { return 103 }

    let ptr = c1310_raw_alloc(7)
    c1310_raw_write(ptr, 33)
    let got = c1310_raw_read(ptr)
    c1310_raw_free(ptr)
    return got
}
"#;

    // Missing UNSAFE_RAW_PTR_CAP must reject RawPtr calls.
    let caps_missing = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let rej = match ace_av::foreign_source::compile_foreign_program(
        app,
        "main.at",
        "d_main",
        &caps_missing,
        &admitted,
    ) {
        Ok(_) => panic!("must reject missing UNSAFE_RAW_PTR_CAP"),
        Err(e) => e,
    };
    let rej_text = rej.to_string();
    assert!(
        rej_text.contains(UNSAFE_RAW_PTR_CAP),
        "expected UNSAFE_RAW_PTR_CAP error, got: {rej_text}"
    );

    // With UNSAFE_RAW_PTR_CAP admitted -> succeeds cleanly.
    let caps_ok = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        UNSAFE_RAW_PTR_CAP.to_string(),
    ];
    let out = run_foreign_av(app, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(33), .. }),
        "expected 33 from V-01, got {out:?}"
    );
}

// =========================================================================
// V-02: AV/Rust TypedSlice `&[i32]` + Fallible `&mut [i32]` Commit & Rollback
// =========================================================================

#[test]
fn v02_av_rust_typed_slice_mut_error_rollback() {
    let root = scope("v02");
    let rust_src = r#"//! auto-ffi provider rust_slice1310/1.0 target=x86_64-pc-windows-msvc profile=ace.f0.win64/1

// auto-ffi fn r1310_dot_i32 symbol=rust1310.slice.dot.v1 form=pure ret=i32
pub fn r1310_dot_i32(xs: &[i32], ys: &[i32]) -> i32 {
    xs.iter().zip(ys.iter()).map(|(a, b)| a * b).sum()
}

// auto-ffi fn r1310_bump_fallible symbol=rust1310.slice.bump.v1 form=fallible ret=result:i32
pub fn r1310_bump_fallible(xs: &mut [i32], fail_flag: i32) -> Result<i32, i32> {
    if xs.is_empty() {
        return Ok(0);
    }
    xs[0] = 999;
    if fail_flag != 0 {
        return Err(-5);
    }
    let mut sum = 0;
    for x in xs.iter_mut() {
        *x += 10;
        sum += *x;
    }
    Ok(sum)
}
"#;
    let build = build_source(&root, rust_src).expect("build Rust slice provider");
    let mut sess = open_session_from_build(&build, 1).expect("open_session_from_build");
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let app = r#"
use.rs rust_slice1310

fn main() int {
    var a = List<int>.new()
    a.push(2)
    a.push(3)
    a.push(4)
    var b = List<int>.new()
    b.push(10)
    b.push(20)
    b.push(30)
    let d = r1310_dot_i32(a, b)
    if d != 200 { return 1 }

    var xs = List<int>.new()
    xs.push(5)
    xs.push(6)
    let fail_res = r1310_bump_fallible(xs.mut, 1)
    var got_ok = 0
    is fail_res {
        Ok(_) -> { got_ok = 1 }
        Err(_) -> { got_ok = 0 }
    }
    if got_ok != 0 { return 2 }
    // Error branch rollback MUST keep xs[0] == 5 (never 999)
    if xs.get(0) != 5 || xs.get(1) != 6 { return 3 }

    let ok_val = r1310_bump_fallible(xs.mut, 0).?(0)
    if ok_val != 1025 { return 4 }
    if xs.get(0) != 1009 || xs.get(1) != 16 { return 5 }
    return 42
}
"#;
    let out = run_avrs(app, &caps, &mut sess);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "AV/Rust rollback expected 42, got {out:?}"
    );
}

// =========================================================================
// V-03: Async FFI Completion + Cancel/Late-Drop on AV & AC Win64 PE
// =========================================================================

const ASYNC_C_HEADER: &str = r#"// auto-ffi-c provider p1310_async/1 target=x86_64-pc-windows-msvc
#include <stdint.h>

// auto-ffi-c fn c1310_async_double form=pure ret=i32 async=true
int32_t c1310_async_double(int32_t x);

// auto-ffi-c fn c1310_async_slow form=pure ret=i32 async=true
int32_t c1310_async_slow(int32_t delay_ms);

// auto-ffi-c fn c1310_check_ac_late_drop form=pure ret=i32
int32_t c1310_check_ac_late_drop(void);
"#;

const ASYNC_C_IMPL: &str = r#"#include <stdint.h>
#ifndef NULL
#define NULL ((void*)0)
#endif
typedef void* HANDLE;
typedef void* LPVOID;
typedef unsigned long DWORD;
#define WINAPI __stdcall
typedef DWORD (WINAPI *LPTHREAD_START_ROUTINE)(LPVOID);
__declspec(dllimport) HANDLE WINAPI CreateThread(void*, size_t, LPTHREAD_START_ROUTINE, LPVOID, DWORD, DWORD*);
__declspec(dllimport) int WINAPI CloseHandle(HANDLE);
__declspec(dllimport) void WINAPI Sleep(DWORD);

extern uint64_t __stdcall ace_async_port_open(void);
extern void __stdcall ace_async_port_cancel(uint64_t slot_id);
extern void ace_async_port_complete(uint64_t ctx, int32_t status, long long value);
extern uint64_t __stdcall ace_async_port_late_dropped_count(void);

typedef void (*AsyncDoneFn)(uint64_t ctx, int32_t status, long long val);

typedef struct {
    AsyncDoneFn done;
    uint64_t ctx;
    const uint8_t* cancel_flag;
    int32_t arg;
    int32_t delay_ms;
} AsyncJob;

static AsyncJob g_async_jobs[16];
static volatile long g_async_next = 0;

static AsyncJob* alloc_async_job(void) {
    long idx = _InterlockedIncrement(&g_async_next) - 1;
    return &g_async_jobs[(size_t)(idx & 15)];
}

static DWORD WINAPI async_double_worker(LPVOID p) {
    AsyncJob* job = (AsyncJob*)p;
    Sleep((DWORD)job->delay_ms);
    job->done(job->ctx, 0, (long long)(job->arg * 2));
    return 0;
}

int32_t c1310_async_double(int32_t x, AsyncDoneFn done, uint64_t ctx, const uint8_t* cancel_flag) {
    AsyncJob* job = alloc_async_job();
    job->done = done;
    job->ctx = ctx;
    job->cancel_flag = cancel_flag;
    job->arg = x;
    job->delay_ms = 25;
    HANDLE h = CreateThread(NULL, 0, async_double_worker, job, 0, NULL);
    if (!h) return -1;
    CloseHandle(h);
    return 0;
}

static DWORD WINAPI async_slow_worker(LPVOID p) {
    AsyncJob* job = (AsyncJob*)p;
    Sleep((DWORD)job->delay_ms);
    job->done(job->ctx, 0, 99);
    return 0;
}

int32_t c1310_async_slow(int32_t delay_ms, AsyncDoneFn done, uint64_t ctx, const uint8_t* cancel_flag) {
    AsyncJob* job = alloc_async_job();
    job->done = done;
    job->ctx = ctx;
    job->cancel_flag = cancel_flag;
    job->arg = 0;
    job->delay_ms = delay_ms;
    HANDLE h = CreateThread(NULL, 0, async_slow_worker, job, 0, NULL);
    if (!h) return -1;
    CloseHandle(h);
    return 0;
}

int32_t c1310_check_ac_late_drop(void) {
    uint64_t before = ace_async_port_late_dropped_count();
    uint64_t slot = ace_async_port_open();
    if (slot == 0) return -1;
    ace_async_port_cancel(slot);
    ace_async_port_complete(slot, 0, 123);
    uint64_t after = ace_async_port_late_dropped_count();
    return (after == before + 1) ? 1 : -2;
}
"#;

#[test]
fn v03_async_ffi_completion_and_cancel_late_drop_av_and_ac() {
    let root = scope("v03");
    let h_path = root.join("p1310_async.h");
    let c_path = root.join("p1310_async.c");
    std::fs::write(&h_path, ASYNC_C_HEADER).unwrap();
    // DLL for AV cannot link unresolved `ace_async_port_*` from collections-runtime,
    // so build AV DLL with weak/stub check function and full impl obj for AC PE!
    let av_c_path = root.join("p1310_async_av.c");
    let av_impl = ASYNC_C_IMPL.replace(
        "extern uint64_t __stdcall ace_async_port_open(void);\n\
         extern void __stdcall ace_async_port_cancel(uint64_t slot_id);\n\
         extern void ace_async_port_complete(uint64_t ctx, int32_t status, long long value);\n\
         extern uint64_t __stdcall ace_async_port_late_dropped_count(void);\n",
        "static uint64_t __stdcall ace_async_port_open(void) { return 1; }\n\
         static void __stdcall ace_async_port_cancel(uint64_t s) { (void)s; }\n\
         static void ace_async_port_complete(uint64_t c, int32_t st, long long v) { (void)c; (void)st; (void)v; }\n\
         static uint64_t __stdcall ace_async_port_late_dropped_count(void) { return 0; }\n",
    );
    std::fs::write(&av_c_path, &av_impl).unwrap();
    std::fs::write(&c_path, ASYNC_C_IMPL).unwrap();

    // Open provider from p1310_async.h, compile p1310_async_av.c into p1310_async.c slot or build DLL
    let av_dir = root.join("av_prov");
    std::fs::create_dir_all(&av_dir).unwrap();
    std::fs::write(av_dir.join("p1310_async.h"), ASYNC_C_HEADER).unwrap();
    std::fs::write(av_dir.join("p1310_async.c"), &av_impl).unwrap();
    let provider = open_c_provider(&av_dir, "p1310_async").expect("open async provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit async");
    let dll = build_c_dll_with(&provider, &av_dir, &[], &sdk_include_dirs()).expect("build async DLL");
    let mut session = ForeignSession::new();
    let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());

    let app_fast = r#"
use.c p1310_async

fn main() int {
    return c1310_async_double(21)
}
"#;
    // Missing ASYNC_FFI_CAP -> rejected
    let caps_no_async = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let rej = match ace_av::foreign_source::compile_foreign_program(
        app_fast,
        "main.at",
        "d_main",
        &caps_no_async,
        &admitted,
    ) {
        Ok(_) => panic!("must reject missing ASYNC_FFI_CAP"),
        Err(e) => e,
    };
    assert!(
        rej.to_string().contains(ASYNC_FFI_CAP),
        "expected foreign.async error, got: {rej}"
    );

    // AV completion success via ForeignSession + completion_ports observation
    let caps_ok = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        ASYNC_FFI_CAP.to_string(),
    ];
    let ports = session.completion_ports();
    let out = run_foreign_session_cancel(
        app_fast,
        &caps_ok,
        &admitted,
        &mut session,
        &ace_av_core::av::CancelFlag::new(false),
    )
    .expect("AV async");
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "AV async expected 42, got {out:?}"
    );
    let evs = ports.take_events();
    assert!(
        evs.iter().any(|e| matches!(e, PortEvent::Published { .. })),
        "expected Published event, got {evs:?}"
    );

    // AV mid-flight Cancel + delayed LateDropped (zero UAF)
    let app_slow = r#"
use.c p1310_async

fn main() int {
    return c1310_async_slow(140)
}
"#;
    let cancel = std::sync::Arc::new(ace_av_core::av::CancelFlag::new(false));
    let cancel_t = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        cancel_t.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    match run_foreign_session_cancel(app_slow, &caps_ok, &admitted, &mut session, &cancel) {
        Ok(ExecOutcome::Cancelled) => {}
        other => panic!("slow async call must observe Cancelled, got {other:?}"),
    }
    std::thread::sleep(std::time::Duration::from_millis(180));
    let cancel_evs = ports.take_events();
    assert!(
        cancel_evs
            .iter()
            .any(|e| matches!(e, PortEvent::Cancelled { .. }))
            && cancel_evs
                .iter()
                .any(|e| matches!(e, PortEvent::Released { .. }))
            && cancel_evs
                .iter()
                .any(|e| matches!(e, PortEvent::LateDropped { .. })),
        "expected Cancelled -> Released -> LateDropped lifecycle, got {cancel_evs:?}"
    );

    // AC Cranelift Win64 PE async completion + late_drop verification
    let obj_path = compile_c_unit(&root, &c_path).expect("compile AC async obj");
    let ac_app = r#"
use.c p1310_async

fn main() int {
    let v = c1310_async_double(21)
    let ld = c1310_check_ac_late_drop()
    return v + ld
}
"#;
    let exit_code = run_ac_pe(
        &root,
        "ac_async",
        ac_app,
        &caps_ok,
        &admitted,
        &[("async_prov", &obj_path)],
    );
    assert_eq!(exit_code, 43, "AC async PE expected 43, got {exit_code}");
}

// =========================================================================
// V-04: AC Cranelift Win64 PE TypedSlice + RecSlice + Rollback + RawPtr
// =========================================================================

#[test]
fn v04_ac_native_pe_typed_slice_raw_ptr_and_rollback() {
    let root = scope("v04");
    let h_path = root.join("p1310_ac.h");
    let c_path = root.join("p1310_ac.c");
    std::fs::write(
        &h_path,
        r#"// auto-ffi-c provider p1310_ac/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef uint64_t size_t;

typedef struct {
    int32_t x;
    int32_t y;
} AcPt1310;

// auto-ffi-c fn ac1310_sum_f32 form=pure ret=i32
int32_t ac1310_sum_f32(const float* xs, size_t len);

// auto-ffi-c fn ac1310_sum_pts form=pure ret=i32
int32_t ac1310_sum_pts(const AcPt1310* pts, size_t len);

// auto-ffi-c fn ac1310_bump_fallible form=fallible ret=result:i32
int32_t ac1310_bump_fallible(int32_t* xs, size_t len, int32_t fail_flag, int32_t* out);

// auto-ffi-c fn ac1310_raw_box form=pure ret=u64
uint64_t ac1310_raw_box(int32_t v);

// auto-ffi-c fn ac1310_raw_read_free form=pure ret=i32 ptr=p
int32_t ac1310_raw_read_free(void* p);
"#,
    )
    .unwrap();
    std::fs::write(
        &c_path,
        r#"#include "p1310_ac.h"
static int32_t g_ac_raw_slot = 0;

int32_t ac1310_sum_f32(const float* xs, size_t len) {
    float s = 0.0f;
    for (size_t i = 0; i < len; ++i) s += xs[i];
    return (int32_t)(s + 0.5f);
}

int32_t ac1310_sum_pts(const AcPt1310* pts, size_t len) {
    int32_t s = 0;
    for (size_t i = 0; i < len; ++i) s += pts[i].x + pts[i].y * 10;
    return s;
}

int32_t ac1310_bump_fallible(int32_t* xs, size_t len, int32_t fail_flag, int32_t* out) {
    if (len > 0) xs[0] = 777;
    if (fail_flag != 0) return -9;
    int32_t sum = 0;
    for (size_t i = 0; i < len; ++i) {
        xs[i] += 5;
        sum += xs[i];
    }
    *out = sum;
    return 0;
}

uint64_t ac1310_raw_box(int32_t v) {
    g_ac_raw_slot = v;
    return (uint64_t)(uintptr_t)&g_ac_raw_slot;
}

int32_t ac1310_raw_read_free(void* p) {
    return p ? *(int32_t*)p : -1;
}
"#,
    )
    .unwrap();
    let provider = open_c_provider(&root, "p1310_ac").expect("open AC C provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit AC");
    let obj_path = compile_c_unit(&root, &c_path).expect("compile AC C obj");

    let app = r#"
use.c p1310_ac

type AcPt1310 { x int; y int }

fn main() int {
    var fs = List<f32>.new()
    fs.push(1.25.as(f32))
    fs.push(2.75.as(f32))
    fs.push(6.0.as(f32))
    if ac1310_sum_f32(fs) != 10 { return 1 }

    var pts = List<AcPt1310>.new()
    pts.push(AcPt1310(2, 3))
    pts.push(AcPt1310(4, 1))
    if ac1310_sum_pts(pts) != 46 { return 2 }

    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    let fail_r = ac1310_bump_fallible(xs.mut, 1)
    var ac_ok = 0
    is fail_r {
        Ok(_) -> { ac_ok = 1 }
        Err(_) -> { ac_ok = 0 }
    }
    if ac_ok != 0 { return 3 }
    if xs.get(0) != 10 || xs.get(1) != 20 { return 4 }

    let ok_sum = ac1310_bump_fallible(xs.mut, 0).?(0)
    if ok_sum != 807 || xs.get(0) != 782 || xs.get(1) != 25 { return 5 }

    let p = ac1310_raw_box(19)
    let rv = ac1310_raw_read_free(p)
    if rv != 19 { return 6 }
    return 42
}
"#;
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        UNSAFE_RAW_PTR_CAP.to_string(),
    ];
    let exit_code = run_ac_pe(
        &root,
        "ac_slice",
        app,
        &caps,
        &admitted,
        &[("ac_prov", &obj_path)],
    );
    assert_eq!(exit_code, 42, "AC slice PE expected 42, got {exit_code}");
}

// =========================================================================
// V-05: 4-Backend Same-Source Parity (AV + AC PE + A2R rustc + A2C cl.exe)
// =========================================================================

fn parse_a2x_stdout_value(stdout: &str) -> i32 {
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("value:") {
            return rest.trim().parse::<i32>().expect("integer value:");
        }
    }
    panic!("missing value: line in stdout: {stdout}");
}

#[test]
fn v05_four_backend_same_source_parity_av_ac_a2r_a2c() {
    let root = scope("v05");
    let h_path = root.join("p1310_par.h");
    let c_path = root.join("p1310_par.c");
    std::fs::write(
        &h_path,
        r#"// auto-ffi-c provider p1310_par/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef uint64_t size_t;

// auto-ffi-c fn p1310_mix_wide form=pure ret=i32
int32_t p1310_mix_wide(int64_t a, double b, int32_t c);

// auto-ffi-c fn p1310_dot_f32 form=pure ret=i32
int32_t p1310_dot_f32(const float* xs, size_t len, int32_t mul);

// auto-ffi-c fn p1310_bump_mut form=pure ret=i32
int32_t p1310_bump_mut(int32_t* xs, size_t len, int32_t delta);

// auto-ffi-c fn p1310_raw_box form=pure ret=u64
uint64_t p1310_raw_box(int32_t v);

// auto-ffi-c fn p1310_raw_take form=pure ret=i32 ptr=p
int32_t p1310_raw_take(const void* p);

// auto-ffi-c fn p1310_async_mul form=pure ret=i32 async=true
int32_t p1310_async_mul(int32_t x, int32_t y);
"#,
    )
    .unwrap();
    std::fs::write(
        &c_path,
        r#"#include <stdint.h>
typedef uint64_t size_t;
#ifndef NULL
#define NULL ((void*)0)
#endif
typedef void* HANDLE;
typedef void* LPVOID;
typedef unsigned long DWORD;
#define WINAPI __stdcall
typedef DWORD (WINAPI *LPTHREAD_START_ROUTINE)(LPVOID);
__declspec(dllimport) HANDLE WINAPI CreateThread(void*, size_t, LPTHREAD_START_ROUTINE, LPVOID, DWORD, DWORD*);
__declspec(dllimport) int WINAPI CloseHandle(HANDLE);
__declspec(dllimport) void WINAPI Sleep(DWORD);

typedef void (*ParDoneFn)(uint64_t ctx, int32_t status, long long val);
typedef struct {
    ParDoneFn done;
    uint64_t ctx;
    int32_t prod;
} ParJob;

static int32_t g_par_raw_slot = 0;
static ParJob g_par_jobs[16];
static volatile long g_par_next = 0;

static DWORD WINAPI par_worker(LPVOID p) {
    ParJob* j = (ParJob*)p;
    Sleep(15);
    j->done(j->ctx, 0, (long long)j->prod);
    return 0;
}

int32_t p1310_mix_wide(int64_t a, double b, int32_t c) {
    return (int32_t)a + (int32_t)(b + 0.5) + c;
}

int32_t p1310_dot_f32(const float* xs, size_t len, int32_t mul) {
    float s = 0.0f;
    for (size_t i = 0; i < len; ++i) s += xs[i];
    return (int32_t)(s + 0.5f) * mul;
}

int32_t p1310_bump_mut(int32_t* xs, size_t len, int32_t delta) {
    int32_t total = 0;
    for (size_t i = 0; i < len; ++i) {
        xs[i] += delta;
        total += xs[i];
    }
    return total;
}

uint64_t p1310_raw_box(int32_t v) {
    g_par_raw_slot = v;
    return (uint64_t)(uintptr_t)&g_par_raw_slot;
}

int32_t p1310_raw_take(const void* p) {
    return p ? *(const int32_t*)p : -1;
}

int32_t p1310_async_mul(int32_t x, int32_t y, ParDoneFn done, uint64_t ctx, const uint8_t* cancel_flag) {
    (void)cancel_flag;
    long idx = _InterlockedIncrement(&g_par_next) - 1;
    ParJob* j = &g_par_jobs[(size_t)(idx & 15)];
    j->done = done;
    j->ctx = ctx;
    j->prod = x * y;
    HANDLE h = CreateThread(NULL, 0, par_worker, j, 0, NULL);
    if (!h) return -1;
    CloseHandle(h);
    return 0;
}
"#,
    )
    .unwrap();

    let provider = open_c_provider(&root, "p1310_par").expect("open parity C provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit parity");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build parity DLL");
    let obj_path = compile_c_unit(&root, &c_path).expect("compile parity C obj");

    let shared_source = r#"
use.c p1310_par

fn main() int {
    let w = p1310_mix_wide(10.as(i64), 3.0.as(f64), 2)
    var fs = List<f32>.new()
    fs.push(1.5.as(f32))
    fs.push(2.5.as(f32))
    let df = p1310_dot_f32(fs, 3)
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    let bm = p1310_bump_mut(xs.mut, 4)
    let mut_after = xs.get(0) + xs.get(2)
    let rp = p1310_raw_box(17)
    let rv = p1310_raw_take(rp)
    let am = p1310_async_mul(6, 7)
    return w + df + bm + mut_after + rv + am
}
"#;
    // Expected: w = 15, df = 12, bm = (5+6+7)=18, mut_after = (5+7)=12, rv = 17, am = 42 => 15+12+18+12+17+42 = 116
    const EXPECTED: i32 = 116;

    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        UNSAFE_RAW_PTR_CAP.to_string(),
        ASYNC_FFI_CAP.to_string(),
    ];

    // 1) AV
    let (_lib, mut table) = load_c_table(&provider, &admitted, &dll);
    let av_out = run_foreign_av(shared_source, &caps, &admitted, &mut table);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(EXPECTED), .. }),
        "AV expected {EXPECTED}, got {av_out:?}"
    );

    // 2) AC Cranelift Win64 PE
    let ac_exit = run_ac_pe(
        &root,
        "par_ac",
        shared_source,
        &caps,
        &admitted,
        &[("par_prov", &obj_path)],
    );
    assert_eq!(ac_exit, EXPECTED, "AC PE expected {EXPECTED}, got {ac_exit}");

    // Compile HIR product -> SemanticView for A2R & A2C
    let mut query = ace_source_query::SourceQuerySession::new("p1310par", "p1310par");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_auto_foreign_product(
        shared_source,
        "main.at",
        &caps,
        "p1310par",
        "p1310par",
        &mut query,
    )
    .expect("compile_auto_foreign_product for A2R/A2C");
    let view = ace_a2x_core::SemanticView::from_checked(&product.compiled.checked)
        .expect("SemanticView for A2R/A2C");

    // 3) A2R (`ace-a2x-rust` -> `rustc --edition 2021`)
    let a2r_dir = root.join("a2r");
    std::fs::create_dir_all(&a2r_dir).unwrap();
    let rust_prog = ace_a2x_rust::lower_language_program(&view, "main").expect("lower A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("p1310par", 0, None, false, false);
    let a2r_fs = ace_a2x_rust::assemble_language_file_set(
        &view,
        &rust_prog,
        &product.compiled.input_hash,
        "sha",
        &cfg,
        "main",
    );
    for (name, text) in &a2r_fs.files {
        std::fs::write(a2r_dir.join(name), text).unwrap();
    }
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let a2r_exe = a2r_dir.join("par_a2r.exe");
    let link_arg = format!("link-arg={}", obj_path.display());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-C", &link_arg, "-o"])
        .arg(&a2r_exe)
        .arg(a2r_dir.join("main.rs"))
        .current_dir(&a2r_dir);
    let a2r_compile = ace_core::link::run_contained_output(&mut compiler)
        .expect("spawn rustc for A2R");
    assert!(
        a2r_compile.status.success(),
        "A2R rustc failed: {}",
        String::from_utf8_lossy(&a2r_compile.stderr)
    );
    let a2r_run = Command::new(&a2r_exe)
        .current_dir(&a2r_dir)
        .output()
        .expect("run A2R exe");
    assert!(a2r_run.status.success(), "A2R exe failed");
    let a2r_val = parse_a2x_stdout_value(&String::from_utf8_lossy(&a2r_run.stdout));
    assert_eq!(a2r_val, EXPECTED, "A2R expected {EXPECTED}, got {a2r_val}");

    // 4) A2C (`ace-a2x-c` ForeignTargetProvider Family::Collections -> `cl.exe`)
    use ace_a2x_core::target::{Family, FilesetRequest, FragmentText, TargetProvider};
    let a2c_dir = root.join("a2c");
    std::fs::create_dir_all(&a2c_dir).unwrap();
    let fprovider = ace_a2x_c::foreign::ForeignTargetProvider::new(admitted.clone());
    let fns: Vec<_> = view.functions().iter().collect();
    let texts = fprovider
        .produce_fragments(&view, &fns, Family::Collections)
        .expect("A2C produce_fragments");
    let fps: Vec<String> = fns
        .iter()
        .map(|f| ace_a2x_core::prepare::semantic_fingerprint(&view, f).unwrap())
        .collect();
    let frags: Vec<FragmentText<'_>> = fns
        .iter()
        .zip(&texts)
        .zip(&fps)
        .map(|((f, text), sem_fp)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp,
            text,
        })
        .collect();
    let rt_src = fprovider
        .runtime_source(&view, Family::Collections)
        .expect("A2C runtime_source");
    let a2c_fs = fprovider
        .assemble_fileset(FilesetRequest {
            entry: "main",
            input_hash: &product.compiled.input_hash,
            family: Family::Collections,
            fragments: &frags,
            view: Some(&view),
            runtime: &rt_src,
            prelude_seed: None,
            origins: None,
            source_sha256: None,
        })
        .expect("A2C assemble_fileset");
    for (name, text) in &a2c_fs.files {
        std::fs::write(a2c_dir.join(name), text).unwrap();
    }
    let main_c = r#"#include <stdio.h>
#include <stdint.h>
#include "a2x_c_runtime.h"
extern a2x_result fn_main(void);
int main(void) {
    a2x_result r = fn_main();
    if (r.trap != A2X_TRAP_NONE) return 71;
    printf("value:%d\n", r.value);
    return 0;
}
"#;
    std::fs::write(a2c_dir.join("main.c"), main_c).unwrap();

    let a2c_exe = a2c_dir.join("par_a2c.exe");
    let mut linker = find_cl_command();
    linker
        .args([
            "/nologo",
            &format!("/I{}", a2c_dir.display()),
            &format!("/Fe:{}", a2c_exe.display()),
            &format!("/Fo:{}/", a2c_dir.display()),
            &a2c_dir.join("main.c").to_string_lossy(),
            &a2c_dir.join("generated.c").to_string_lossy(),
            &a2c_dir.join("foreign_runtime.c").to_string_lossy(),
            &obj_path.to_string_lossy(),
        ])
        .current_dir(&a2c_dir);
    let cl_out = ace_core::link::run_contained_output(&mut linker)
        .expect("compile/link A2C exe via cl.exe");
    assert!(
        cl_out.status.success(),
        "A2C cl compile/link failed: {}\n{}",
        String::from_utf8_lossy(&cl_out.stdout),
        String::from_utf8_lossy(&cl_out.stderr)
    );
    let a2c_run = Command::new(&a2c_exe)
        .current_dir(&a2c_dir)
        .output()
        .expect("run A2C exe");
    assert!(a2c_run.status.success(), "A2C exe failed");
    let a2c_val = parse_a2x_stdout_value(&String::from_utf8_lossy(&a2c_run.stdout));
    assert_eq!(a2c_val, EXPECTED, "A2C expected {EXPECTED}, got {a2c_val}");
}

// =========================================================================
// V-06: PLAN-1311 P0 Async Safety & Port Reclamation Hardening
// =========================================================================

#[test]
fn v06_p0_async_safety_hardening_1311() {
    use ace_foreign_contract::resource::{
        CFieldType, CStructDef, CallbackMode, CallbackSig, CallbackVal, ResKind, ResOut,
        ResourceForm, ResourceSig, SliceElem, ViewRole,
    };

    let root = scope("v06");

    // 1) AC Cranelift Win64 PE verifies port cap=256, non-eviction of CANCELLED slots,
    //    reclamation only on ace_async_port_complete, abort_submit reclamation, and
    //    bounded Wait timeout (-2147483641).
    let prov_dir = root.join("p1311_prov");
    std::fs::create_dir_all(&prov_dir).unwrap();
    std::fs::write(
        prov_dir.join("p1311_ac.h"),
        "// auto-ffi-c provider p1311_ac/1 target=x86_64-pc-windows-msvc\n\
         // auto-ffi-c fn c1311_check_port_hardening form=pure ret=i32\n\
         int c1311_check_port_hardening(void);\n",
    )
    .unwrap();
    std::fs::write(
        prov_dir.join("p1311_ac.c"),
        "int c1311_check_port_hardening(void) { return 0; }\n",
    )
    .unwrap();
    let provider = open_c_provider(&prov_dir, "p1311_ac").expect("open p1311_ac");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit p1311_ac");

    // 2) Borrowed & callback params must be rejected when async_completion = true
    let borrowed_cases = [
        ("view_bytes", ResKind::ViewBytes),
        ("view_text", ResKind::ViewText),
        ("buf_i64", ResKind::BufViewI64),
        (
            "typed_slice",
            ResKind::TypedSlice {
                elem: SliceElem::I32,
                role: ViewRole::Const,
            },
        ),
        (
            "rec_ptr",
            ResKind::RecPtr {
                def: CStructDef {
                    name: "Pt1311".into(),
                    fields: vec![("x".into(), CFieldType::I32)],
                },
                role: ViewRole::Const,
            },
        ),
        (
            "callback",
            ResKind::GeneralCallback(CallbackSig {
                params: vec![CallbackVal::I32],
                ret: CallbackVal::I32,
                mode: CallbackMode::Sync,
                userdata_pos: None,
            }),
        ),
    ];
    for (tag, kind) in borrowed_cases {
        let sig = ResourceSig {
            format: "ac.foreign.resource/v1".into(),
            params: vec![kind],
            form: ResourceForm::Pure { ret: ResOut::I32 },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: true,
            repr_c: true,
            typed_handles: false,
            structured_error: None,
            general_callbacks: true,
            typed_slices: true,
            async_completion: true,
        };
        assert!(
            sig.validate().is_err(),
            "async_completion=true must reject {tag}"
        );
    }

    let c_path = root.join("p1311_ac_impl.c");
    std::fs::write(
        &c_path,
        "#include <stdint.h>\n\
         extern uint64_t __stdcall ace_async_port_open(void);\n\
         extern void __stdcall ace_async_port_cancel(uint64_t slot_id);\n\
         extern void __stdcall ace_async_port_abort_submit(uint64_t slot_id);\n\
         extern void ace_async_port_complete(uint64_t ctx, int32_t status, long long value);\n\
         extern int32_t __stdcall ace_async_port_wait(uint64_t slot_id, int32_t timeout_ms, int32_t* out_status, long long* out_value);\n\
         extern uint64_t __stdcall ace_async_port_late_dropped_count(void);\n\
         extern uint64_t __stdcall ace_async_port_free_count(void);\n\
         int c1311_check_port_hardening(void) {\n\
             uint64_t free0 = ace_async_port_free_count();\n\
             if (free0 < 256) return -1;\n\
             uint64_t s1 = ace_async_port_open();\n\
             if (!s1) return -2;\n\
             ace_async_port_cancel(s1);\n\
             if (ace_async_port_free_count() != free0 - 1) return -3;\n\
             uint64_t held[256];\n\
             int held_n = 0;\n\
             for (int i = 0; i < 255; ++i) {\n\
                 uint64_t s = ace_async_port_open();\n\
                 if (!s) return -4;\n\
                 held[held_n++] = s;\n\
             }\n\
             if (ace_async_port_open() != 0) return -5;\n\
             uint64_t ld_before = ace_async_port_late_dropped_count();\n\
             ace_async_port_complete(s1, 0, 999);\n\
             if (ace_async_port_late_dropped_count() != ld_before + 1) return -6;\n\
             if (ace_async_port_free_count() != 1) return -7;\n\
             uint64_t s_reused = ace_async_port_open();\n\
             if (!s_reused) return -8;\n\
             ace_async_port_cancel(s_reused);\n\
             ace_async_port_complete(s_reused, 0, 0);\n\
             for (int i = 0; i < held_n; ++i) {\n\
                 ace_async_port_cancel(held[i]);\n\
                 ace_async_port_complete(held[i], 0, 0);\n\
             }\n\
             if (ace_async_port_free_count() != free0) return -9;\n\
             uint64_t s_to = ace_async_port_open();\n\
             if (!s_to) return -10;\n\
             int32_t out_st = 0;\n\
             long long out_val = 0;\n\
             int32_t wrc = ace_async_port_wait(s_to, 15, &out_st, &out_val);\n\
             if (wrc != -2147483641) return -11;\n\
             ace_async_port_complete(s_to, 0, 0);\n\
             if (ace_async_port_free_count() != free0) return -12;\n\
             uint64_t s_abort = ace_async_port_open();\n\
             if (!s_abort) return -13;\n\
             ace_async_port_abort_submit(s_abort);\n\
             if (ace_async_port_free_count() != free0) return -14;\n\
             return 42;\n\
         }\n",
    )
    .unwrap();

    let obj_path = compile_c_unit(&root, &c_path).expect("compile p1311_ac obj");
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        ASYNC_FFI_CAP.to_string(),
    ];
    let ac_app = r#"
use.c p1311_ac

fn main() int {
    return c1311_check_port_hardening()
}
"#;
    let exit_code = run_ac_pe(
        &root,
        "p1311_port_hardening",
        ac_app,
        &caps,
        &admitted,
        &[("p1311_ac", &obj_path)],
    );
    assert_eq!(exit_code, 42, "AC port hardening expected 42, got {exit_code}");
}

fn find_cl_command() -> Command {
    if let Ok(p) = std::env::var("CC") {
        return Command::new(p);
    }
    let vswhere = r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe";
    if let Ok(out) = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-property", "installationPath"])
        .output()
    {
        if out.status.success() {
            let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let tools = Path::new(&root).join("VC").join("Tools").join("MSVC");
            if let Ok(entries) = std::fs::read_dir(&tools) {
                let mut vers: Vec<_> = entries.filter_map(|e| e.ok()).collect();
                vers.sort_by_key(|e| e.file_name());
                if let Some(latest) = vers.pop() {
                    let cl = latest
                        .path()
                        .join("bin")
                        .join("Hostx64")
                        .join("x64")
                        .join("cl.exe");
                    if cl.is_file() {
                        let inc_msvc = latest.path().join("include");
                        let lib_msvc = latest.path().join("lib").join("x64");
                        let mut cmd = Command::new(&cl);
                        let mut inc_dirs = vec![inc_msvc.to_string_lossy().into_owned()];
                        let mut lib_dirs = vec![lib_msvc.to_string_lossy().into_owned()];
                        let kits_inc = Path::new(r"C:\Program Files (x86)\Windows Kits\10\Include");
                        if let Ok(kentries) = std::fs::read_dir(kits_inc) {
                            let mut kvers: Vec<_> = kentries.filter_map(|e| e.ok()).collect();
                            kvers.sort_by_key(|e| e.file_name());
                            if let Some(kl) = kvers.pop() {
                                inc_dirs.push(kl.path().join("ucrt").to_string_lossy().into_owned());
                                inc_dirs.push(kl.path().join("um").to_string_lossy().into_owned());
                                inc_dirs.push(kl.path().join("shared").to_string_lossy().into_owned());
                            }
                        }
                        if let Ok(existing) = std::env::var("INCLUDE") {
                            inc_dirs.push(existing);
                        }
                        let kits_lib = Path::new(r"C:\Program Files (x86)\Windows Kits\10\Lib");
                        if let Ok(kentries) = std::fs::read_dir(kits_lib) {
                            let mut kvers: Vec<_> = kentries.filter_map(|e| e.ok()).collect();
                            kvers.sort_by_key(|e| e.file_name());
                            if let Some(kl) = kvers.pop() {
                                lib_dirs.push(kl.path().join("um").join("x64").to_string_lossy().into_owned());
                                lib_dirs.push(kl.path().join("ucrt").join("x64").to_string_lossy().into_owned());
                            }
                        }
                        if let Ok(existing) = std::env::var("LIB") {
                            lib_dirs.push(existing);
                        }
                        cmd.env("INCLUDE", inc_dirs.join(";"));
                        cmd.env("LIB", lib_dirs.join(";"));
                        return cmd;
                    }
                }
            }
        }
    }
    Command::new("cl.exe")
}
