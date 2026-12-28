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

// auto-ffi-c fn p1374_async_op form=pure ret=i32 async=true
int32_t p1374_async_op(int32_t id, int32_t value);

// auto-ffi-c fn p1374_async_fallible form=fallible ret=i32 errors=bad:-7 async=true
int32_t p1374_async_fallible(int32_t id, int32_t value);

// auto-ffi-c fn p1374_async_reject form=pure ret=i32 async=true
int32_t p1374_async_reject(int32_t id, int32_t value);

// auto-ffi-c fn p1374_async_sync_done form=pure ret=i32 async=true
int32_t p1374_async_sync_done(int32_t id, int32_t value);

// auto-ffi-c fn p1374_reset form=pure ret=i32
int32_t p1374_reset(void);

// auto-ffi-c fn p1374_release form=pure ret=i32
int32_t p1374_release(int32_t id, int32_t status, int64_t value);

// auto-ffi-c fn p1374_wait_accepted form=pure ret=i32
int32_t p1374_wait_accepted(int32_t id, int32_t timeout_ms);

// auto-ffi-c fn p1374_wait_worker_done form=pure ret=i32
int32_t p1374_wait_worker_done(int32_t id, int32_t timeout_ms);

// auto-ffi-c fn p1374_wait_idle form=pure ret=i32
int32_t p1374_wait_idle(int32_t timeout_ms);

// auto-ffi-c fn p1374_hold_exit form=pure ret=i32
int32_t p1374_hold_exit(int32_t hold);

// auto-ffi-c fn p1374_shutdown form=pure ret=i32
int32_t p1374_shutdown(int32_t timeout_ms);

// auto-ffi-c fn p1374_wait_sync_done form=pure ret=i32
int32_t p1374_wait_sync_done(int32_t id, int32_t timeout_ms);

// auto-ffi-c fn p1374_continue_sync form=pure ret=i32
int32_t p1374_continue_sync(int32_t id);

// auto-ffi-c fn p1374_cancel_seen form=pure ret=i32
int32_t p1374_cancel_seen(int32_t id);

// auto-ffi-c fn p1374_done_calls form=pure ret=i32
int32_t p1374_done_calls(int32_t id);

// auto-ffi-c fn p1374_set_duplicate form=pure ret=i32
int32_t p1374_set_duplicate(int32_t id, int32_t twice);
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
// The AV host unloads this DLL. Neither a completed callback nor a signalled
// event proves that the worker has returned from its DLL entry point.
static HANDLE g_async_threads[16];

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
    g_async_threads[job - g_async_jobs] = h;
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
    g_async_threads[job - g_async_jobs] = h;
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

// PLAN-1374 deterministic provider controls: Win32 events make acceptance,
// cancellation observation, late delivery, and worker exit order explicit.
__declspec(dllimport) HANDLE WINAPI CreateEventA(void*, int, int, const char*);
__declspec(dllimport) int WINAPI SetEvent(HANDLE);
__declspec(dllimport) int WINAPI ResetEvent(HANDLE);
__declspec(dllimport) DWORD WINAPI WaitForSingleObject(HANDLE, DWORD);
__declspec(dllimport) DWORD WINAPI GetTickCount(void);

typedef struct {
    AsyncDoneFn done;
    uint64_t ctx;
    const volatile uint8_t* cancel_flag;
} P1374Job;

static P1374Job g_p1374_jobs[2];
static HANDLE g_p1374_accepted[2];
static HANDLE g_p1374_release[2];
static HANDLE g_p1374_worker_done[2];
static HANDLE g_p1374_threads[2];
static HANDLE g_p1374_allow_exit;
static HANDLE g_p1374_sync_done[2];
static HANDLE g_p1374_sync_continue[2];
static volatile long g_p1374_workers = 0;
static volatile long g_p1374_done_calls[2];
static volatile long g_p1374_duplicate[2];
static int32_t g_p1374_status[2];
static long long g_p1374_completion[2];
static int g_p1374_initialized = 0;

static int p1374_ensure(void) {
    if (g_p1374_initialized) return 0;
    g_p1374_allow_exit = CreateEventA(NULL, 1, 1, NULL);
    if (!g_p1374_allow_exit) return -94;
    for (int i = 0; i < 2; ++i) {
        g_p1374_accepted[i] = CreateEventA(NULL, 1, 0, NULL);
        g_p1374_release[i] = CreateEventA(NULL, 1, 0, NULL);
        g_p1374_worker_done[i] = CreateEventA(NULL, 1, 0, NULL);
        g_p1374_sync_done[i] = CreateEventA(NULL, 1, 0, NULL);
        g_p1374_sync_continue[i] = CreateEventA(NULL, 1, 0, NULL);
        if (!g_p1374_accepted[i] || !g_p1374_release[i] || !g_p1374_worker_done[i] ||
            !g_p1374_sync_done[i] || !g_p1374_sync_continue[i]) return -94;
    }
    g_p1374_initialized = 1;
    return 0;
}

static DWORD WINAPI p1374_worker(LPVOID raw_id) {
    int id = (int)(uintptr_t)raw_id;
    WaitForSingleObject(g_p1374_release[id], 5000);
    AsyncDoneFn done = g_p1374_jobs[id].done;
    uint64_t ctx = g_p1374_jobs[id].ctx;
    int32_t st = g_p1374_status[id];
    long long value = g_p1374_completion[id];
    long calls = g_p1374_duplicate[id] ? 2 : 1;
    g_p1374_done_calls[id] = calls;
    for (long i = 0; i < calls; ++i) {
        done(ctx, st, value);
    }
    _InterlockedDecrement(&g_p1374_workers);
    SetEvent(g_p1374_worker_done[id]);
    WaitForSingleObject(g_p1374_allow_exit, 5000);
    return 0;
}

static int32_t p1374_submit_job(int32_t id, int32_t value, AsyncDoneFn done,
                                uint64_t ctx, const uint8_t* cancel_flag) {
    if (id < 0 || id > 1 || !done) return -90;
    int init = p1374_ensure();
    if (init != 0) return init;
    if (g_p1374_threads[id]) return -93;
    ResetEvent(g_p1374_accepted[id]);
    ResetEvent(g_p1374_release[id]);
    ResetEvent(g_p1374_worker_done[id]);
    g_p1374_jobs[id].done = done;
    g_p1374_jobs[id].ctx = ctx;
    g_p1374_jobs[id].cancel_flag = (const volatile uint8_t*)cancel_flag;
    g_p1374_status[id] = 0;
    g_p1374_completion[id] = (long long)value * 2;
    g_p1374_done_calls[id] = 0;
    _InterlockedIncrement(&g_p1374_workers);
    DWORD tid = 0;
    HANDLE h = CreateThread(NULL, 0, p1374_worker, (LPVOID)(uintptr_t)id, 0, &tid);
    if (!h) {
        _InterlockedDecrement(&g_p1374_workers);
        return -91;
    }
    g_p1374_threads[id] = h;
    SetEvent(g_p1374_accepted[id]);
    return 0;
}

int32_t p1374_async_op(int32_t id, int32_t value, AsyncDoneFn done,
                       uint64_t ctx, const uint8_t* cancel_flag) {
    return p1374_submit_job(id, value, done, ctx, cancel_flag);
}

int32_t p1374_async_fallible(int32_t id, int32_t value, AsyncDoneFn done,
                             uint64_t ctx, const uint8_t* cancel_flag) {
    return p1374_submit_job(id, value, done, ctx, cancel_flag);
}

int32_t p1374_async_reject(int32_t id, int32_t value, AsyncDoneFn done,
                           uint64_t ctx, const uint8_t* cancel_flag) {
    (void)id; (void)value; (void)done; (void)ctx; (void)cancel_flag;
    return -92;
}

int32_t p1374_async_sync_done(int32_t id, int32_t value, AsyncDoneFn done,
                              uint64_t ctx, const uint8_t* cancel_flag) {
    (void)cancel_flag;
    if (id < 0 || id > 1 || !done) return -90;
    int init = p1374_ensure();
    if (init != 0) return init;
    ResetEvent(g_p1374_sync_done[id]);
    ResetEvent(g_p1374_sync_continue[id]);
    done(ctx, 0, (long long)value);
    SetEvent(g_p1374_sync_done[id]);
    WaitForSingleObject(g_p1374_sync_continue[id], 5000);
    return 0;
}

int32_t p1374_reset(void) {
    if (g_p1374_workers != 0) return -93;
    int init = p1374_ensure();
    if (init != 0) return init;
    for (int i = 0; i < 2; ++i) {
        ResetEvent(g_p1374_accepted[i]);
        ResetEvent(g_p1374_release[i]);
        ResetEvent(g_p1374_worker_done[i]);
        ResetEvent(g_p1374_sync_done[i]);
        ResetEvent(g_p1374_sync_continue[i]);
        g_p1374_done_calls[i] = 0;
        g_p1374_duplicate[i] = 0;
        g_p1374_status[i] = 0;
        g_p1374_completion[i] = 0;
        g_p1374_jobs[i].done = NULL;
        g_p1374_jobs[i].ctx = 0;
        g_p1374_jobs[i].cancel_flag = NULL;
    }
    return 0;
}

int32_t p1374_release(int32_t id, int32_t status, long long value) {
    if (id < 0 || id > 1) return -90;
    g_p1374_status[id] = status;
    g_p1374_completion[id] = value;
    SetEvent(g_p1374_release[id]);
    return 0;
}

int32_t p1374_wait_accepted(int32_t id, int32_t timeout_ms) {
    if (id < 0 || id > 1 || timeout_ms < 0) return 0;
    return WaitForSingleObject(g_p1374_accepted[id], (DWORD)timeout_ms) == 0 ? 1 : 0;
}

int32_t p1374_wait_worker_done(int32_t id, int32_t timeout_ms) {
    if (id < 0 || id > 1 || timeout_ms < 0) return 0;
    return WaitForSingleObject(g_p1374_worker_done[id], (DWORD)timeout_ms) == 0 ? 1 : 0;
}

static int p1374_join(HANDLE* thread, DWORD start, DWORD budget) {
    if (!*thread) return 1;
    DWORD elapsed = GetTickCount() - start;
    DWORD remaining = elapsed < budget ? budget - elapsed : 0;
    if (WaitForSingleObject(*thread, remaining) != 0 || !CloseHandle(*thread)) return 0;
    *thread = NULL;
    return 1;
}

int32_t p1374_wait_idle(int32_t timeout_ms) {
    if (timeout_ms < 0) return 0;
    DWORD start = GetTickCount();
    for (int i = 0; i < 16; ++i) {
        if (!p1374_join(&g_async_threads[i], start, (DWORD)timeout_ms)) return 0;
    }
    for (int i = 0; i < 2; ++i) {
        if (!p1374_join(&g_p1374_threads[i], start, (DWORD)timeout_ms)) return 0;
    }
    return g_p1374_workers == 0 ? 1 : 0;
}

int32_t p1374_hold_exit(int32_t hold) {
    return (hold ? ResetEvent(g_p1374_allow_exit) : SetEvent(g_p1374_allow_exit)) ? 0 : -94;
}

int32_t p1374_shutdown(int32_t timeout_ms) {
    if (g_p1374_initialized) {
        SetEvent(g_p1374_allow_exit);
        for (int i = 0; i < 2; ++i) {
            SetEvent(g_p1374_release[i]);
            SetEvent(g_p1374_sync_continue[i]);
        }
    }
    if (!p1374_wait_idle(timeout_ms)) return 0;
    int ok = 1;
    for (int i = 0; i < 2; ++i) {
        HANDLE events[] = { g_p1374_accepted[i], g_p1374_release[i], g_p1374_worker_done[i],
                            g_p1374_sync_done[i], g_p1374_sync_continue[i] };
        for (int n = 0; n < 5; ++n) {
            if (events[n] && !CloseHandle(events[n])) ok = 0;
        }
    }
    if (g_p1374_allow_exit && !CloseHandle(g_p1374_allow_exit)) ok = 0;
    return ok;
}

int32_t p1374_wait_sync_done(int32_t id, int32_t timeout_ms) {
    if (id < 0 || id > 1 || timeout_ms < 0) return 0;
    return WaitForSingleObject(g_p1374_sync_done[id], (DWORD)timeout_ms) == 0 ? 1 : 0;
}

int32_t p1374_continue_sync(int32_t id) {
    if (id < 0 || id > 1) return -90;
    SetEvent(g_p1374_sync_continue[id]);
    return 0;
}

int32_t p1374_cancel_seen(int32_t id) {
    if (id < 0 || id > 1 || !g_p1374_jobs[id].cancel_flag) return 0;
    return *(volatile const uint8_t*)g_p1374_jobs[id].cancel_flag ? 1 : 0;
}

int32_t p1374_done_calls(int32_t id) {
    if (id < 0 || id > 1) return -90;
    return (int32_t)g_p1374_done_calls[id];
}

int32_t p1374_set_duplicate(int32_t id, int32_t twice) {
    if (id < 0 || id > 1) return -90;
    g_p1374_duplicate[id] = twice ? 1 : 0;
    return 0;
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
    let lib = load_c_into_table(&provider, &admitted, &dll, session.table());
    let ctl = P1374Ctl::from_lib(&lib);
    let _cleanup = P1374Cleanup {
        ctl,
        library: Some(lib),
    };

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
    assert_eq!(ctl.wait_idle(3000), 1, "fast worker must exit");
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
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        cancel_t.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    match run_foreign_session_cancel(app_slow, &caps_ok, &admitted, &mut session, &cancel) {
        Ok(ExecOutcome::Cancelled) => {}
        other => panic!("slow async call must observe Cancelled, got {other:?}"),
    }
    canceller.join().expect("slow call canceller");
    assert_eq!(ctl.wait_idle(3000), 1, "late worker must exit");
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

    // PLAN-1374 V-01/V-02/V-03: deterministic terminal-state controls through
    // the same compiled provider (no additional compiler invocation).
    // Even on unwind all callers of DLL control functions must exit before
    // P1374Cleanup joins the C workers and releases the module.
    std::thread::scope(|workers| {
        check_p1374(workers, provider, admitted, dll, caps_ok, ctl);
    });
}

fn check_p1374<'scope>(
    workers: &'scope std::thread::Scope<'scope, '_>,
    provider: CProvider,
    admitted: AdmittedForeign,
    dll: PathBuf,
    caps_ok: Vec<String>,
    ctl: P1374Ctl,
) {
    use ace_av_core::av::CancelFlag;
    use ace_foreign_contract::PortValue;
    use std::sync::atomic::Ordering;
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    let source_a = "use.c p1310_async\n\nfn main() int {\n    return p1374_async_op(0, 21)\n}\n";
    let source_b = "use.c p1310_async\n\nfn main() int {\n    return p1374_async_op(1, 22)\n}\n";

    // Normal worker completion 21*2 = 42, published once. The provider calls
    // the completion callback twice; AV's monotonic registry token makes the
    // second callback inert (the raw A2R/A2C context is not safe to duplicate).
    assert_eq!(ctl.reset(), 0);
    assert_eq!(ctl.set_duplicate(0, 1), 0);
    assert_eq!(ctl.hold_exit(1), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let worker_ctl = ctl;
        let worker = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_accepted(0, 3000), 1);
            assert_eq!(worker_ctl.release(0, 0, 42), 0);
            assert_eq!(worker_ctl.wait_worker_done(0, 3000), 1);
            assert_eq!(worker_ctl.wait_idle(0), 0, "worker still executing DLL code");
            assert_eq!(worker_ctl.hold_exit(0), 0);
        });
        let cancel = CancelFlag::new(false);
        let out = run_foreign_session_cancel(
            source_a, &caps_ok, &admitted, &mut session, &cancel,
        )
        .expect("normal async run");
        worker.join().expect("normal completion worker");
        assert_eq!(ctl.wait_idle(3000), 1);
        assert!(
            matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
            "normal async expected 42, got {out:?}"
        );
        assert_eq!(ctl.done_calls(0), 2);
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::Published {
                    port: 1,
                    value: PortValue::I32(42),
                },
                PortEvent::Released { port: 1 },
            ],
            "duplicate completion must not publish or release twice"
        );
    }

    // A accepted, host cancel sets the provider-visible cancel flag, B is
    // submitted while A's worker is still blocked, then A returns late 999
    // before B's own 44. A's late message must not complete B.
    assert_eq!(ctl.reset(), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let cancel = Arc::new(CancelFlag::new(false));
        let cancel_thread = cancel.clone();
        let worker_ctl = ctl;
        let (tx, rx) = mpsc::channel::<i32>();
        let orchestrator = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_accepted(0, 3000), 1);
            cancel_thread.store(true, Ordering::SeqCst);
            let mut seen = false;
            for _ in 0..1000 {
                if worker_ctl.cancel_seen(0) == 1 {
                    seen = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(seen, "cancel flag must stay readable after waiter cancellation");
            assert_eq!(worker_ctl.wait_accepted(1, 3000), 1);
            assert_eq!(worker_ctl.release(0, 0, 999), 0);
            assert_eq!(worker_ctl.wait_worker_done(0, 3000), 1);
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                Ok(v) => panic!("B completed before its own release with {v}"),
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("B result channel closed before its own release")
                }
            }
            assert_eq!(worker_ctl.release(1, 0, 44), 0);
            assert_eq!(worker_ctl.wait_worker_done(1, 3000), 1);
            assert_eq!(worker_ctl.wait_idle(3000), 1);
        });
        let out_a = run_foreign_session_cancel(
            source_a, &caps_ok, &admitted, &mut session, &cancel,
        )
        .expect("A cancellation run");
        assert!(
            matches!(out_a, ExecOutcome::Cancelled),
            "A must return Cancelled while provider still holds its callback, got {out_a:?}"
        );
        let cancel_b = CancelFlag::new(false);
        let out_b = run_foreign_session_cancel(
            source_b, &caps_ok, &admitted, &mut session, &cancel_b,
        )
        .expect("B completion run");
        let b_value = match out_b {
            ExecOutcome::Success {
                value: Value::I32(v),
                ..
            } => {
                let _ = tx.send(v);
                v
            }
            other => panic!("B must succeed with 44, got {other:?}"),
        };
        orchestrator.join().expect("A-then-B orchestrator");
        assert_eq!(b_value, 44, "A's late 999 must not complete B");
        assert_eq!(ctl.done_calls(0), 1);
        assert_eq!(ctl.done_calls(1), 1);
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::Cancelled { port: 1 },
                PortEvent::Released { port: 1 },
                PortEvent::Registered {
                    port: 2,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::LateDropped {
                    port: 1,
                    value: PortValue::I32(999),
                },
                PortEvent::Published {
                    port: 2,
                    value: PortValue::I32(44),
                },
                PortEvent::Released { port: 2 },
            ],
            "A cancellation/release must precede B registration; A's late 999 must drop"
        );
    }

    // Same A/B pair with B completing first and A returning late afterwards.
    assert_eq!(ctl.reset(), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let cancel = Arc::new(CancelFlag::new(false));
        let cancel_thread = cancel.clone();
        let worker_ctl = ctl;
        let orchestrator = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_accepted(0, 3000), 1);
            cancel_thread.store(true, Ordering::SeqCst);
            let mut seen = false;
            for _ in 0..1000 {
                if worker_ctl.cancel_seen(0) == 1 {
                    seen = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(seen, "cancel flag must stay readable before B completes");
            assert_eq!(worker_ctl.wait_accepted(1, 3000), 1);
            assert_eq!(worker_ctl.release(1, 0, 44), 0);
            assert_eq!(worker_ctl.wait_worker_done(1, 3000), 1);
            assert_eq!(worker_ctl.release(0, 0, 999), 0);
            assert_eq!(worker_ctl.wait_worker_done(0, 3000), 1);
            assert_eq!(worker_ctl.wait_idle(3000), 1);
        });
        let out_a = run_foreign_session_cancel(
            source_a, &caps_ok, &admitted, &mut session, &cancel,
        )
        .expect("A cancellation run");
        assert!(matches!(out_a, ExecOutcome::Cancelled), "A must be cancelled");
        let cancel_b = CancelFlag::new(false);
        let out_b = run_foreign_session_cancel(
            source_b, &caps_ok, &admitted, &mut session, &cancel_b,
        )
        .expect("B completion run");
        orchestrator.join().expect("B-then-A orchestrator");
        assert!(
            matches!(out_b, ExecOutcome::Success { value: Value::I32(44), .. }),
            "B must complete with 44, got {out_b:?}"
        );
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::Cancelled { port: 1 },
                PortEvent::Released { port: 1 },
                PortEvent::Registered {
                    port: 2,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::Published {
                    port: 2,
                    value: PortValue::I32(44),
                },
                PortEvent::Released { port: 2 },
                PortEvent::LateDropped {
                    port: 1,
                    value: PortValue::I32(999),
                },
            ],
            "B's success must be published before A's late 999 is dropped"
        );
    }

    // Completion publishes 42 before the host cancel flag is set; the provider
    // blocks submit until that flag is set, so the waiter sees Some(42) first.
    assert_eq!(ctl.reset(), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let cancel = Arc::new(CancelFlag::new(false));
        let cancel_thread = cancel.clone();
        let worker_ctl = ctl;
        let orchestrator = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_sync_done(0, 3000), 1);
            cancel_thread.store(true, Ordering::SeqCst);
            assert_eq!(worker_ctl.continue_sync(0), 0);
        });
        let source = "use.c p1310_async\n\nfn main() int {\n    return p1374_async_sync_done(0, 42)\n}\n";
        let out = run_foreign_session_cancel(
            source, &caps_ok, &admitted, &mut session, &cancel,
        )
        .expect("completion-before-cancel run");
        orchestrator.join().expect("completion-before-cancel orchestrator");
        assert!(
            matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
            "completion published before later cancel must remain the success, got {out:?}"
        );
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_sync_done".into(),
                },
                PortEvent::Published {
                    port: 1,
                    value: PortValue::I32(42),
                },
                PortEvent::Released { port: 1 },
            ],
            "later cancellation must not emit Cancelled or replace the published result"
        );
    }

    // Clean submit rejection: no callback, no Published event, port reclaimed,
    // and the same session can immediately accept another request.
    assert_eq!(ctl.reset(), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let reject_source =
            "use.c p1310_async\n\nfn main() int {\n    return p1374_async_reject(0, 21)\n}\n";
        let out = run_foreign_session_cancel(
            reject_source,
            &caps_ok,
            &admitted,
            &mut session,
            &CancelFlag::new(false),
        )
        .expect("submit rejection run");
        assert!(
            matches!(out, ExecOutcome::Infra(ref m) if m.contains("foreign.async-status")),
            "submit rejection must be a host error, got {out:?}"
        );
        assert_eq!(ctl.done_calls(0), 0, "rejected submit must not callback");
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_reject".into(),
                },
                PortEvent::Cancelled { port: 1 },
                PortEvent::Released { port: 1 },
            ],
            "clean submit rejection must reclaim its port without publishing"
        );
        let worker_ctl = ctl;
        let worker = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_accepted(0, 3000), 1);
            assert_eq!(worker_ctl.release(0, 0, 42), 0);
            assert_eq!(worker_ctl.wait_worker_done(0, 3000), 1);
        });
        let out2 = run_foreign_session_cancel(
            source_a,
            &caps_ok,
            &admitted,
            &mut session,
            &CancelFlag::new(false),
        )
        .expect("post-rejection normal run");
        worker.join().expect("post-rejection worker");
        assert_eq!(ctl.wait_idle(3000), 1);
        assert!(
            matches!(out2, ExecOutcome::Success { value: Value::I32(42), .. }),
            "session must remain usable after a rejected submit, got {out2:?}"
        );
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 2,
                    symbol: "p1374_async_op".into(),
                },
                PortEvent::Published {
                    port: 2,
                    value: PortValue::I32(42),
                },
                PortEvent::Released { port: 2 },
            ]
        );
    }

    // Accepted non-zero completion: terminal status is published once, but no
    // success value is returned and the language catch arm must not run.
    assert_eq!(ctl.reset(), 0);
    {
        let mut session = ForeignSession::new();
        let _lib = load_c_into_table(&provider, &admitted, &dll, session.table());
        let ports = session.completion_ports();
        let source = r#"
use.c p1310_async

fn main() int {
    var caught = 0
    try {
        let v = p1374_async_fallible(0, 21)
        caught = v
    } catch e {
        caught = 123
    }
    return caught
}
"#;
        let worker_ctl = ctl;
        let worker = workers.spawn(move || {
            assert_eq!(worker_ctl.wait_accepted(0, 3000), 1);
            assert_eq!(worker_ctl.release(0, -7, 999), 0);
            assert_eq!(worker_ctl.wait_worker_done(0, 3000), 1);
        });
        let out = run_foreign_session_cancel(
            source,
            &caps_ok,
            &admitted,
            &mut session,
            &CancelFlag::new(false),
        )
        .expect("accepted error run");
        worker.join().expect("accepted error worker");
        assert_eq!(ctl.wait_idle(3000), 1);
        assert!(
            matches!(
                out,
                ExecOutcome::Trap {
                    kind: ace_av_core::contract::TrapKind::ForeignStatus,
                    ..
                }
            ),
            "accepted non-zero completion must trap outside language catch, got {out:?}"
        );
        assert_eq!(ctl.done_calls(0), 1);
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port: 1,
                    symbol: "p1374_async_fallible".into(),
                },
                PortEvent::Published {
                    port: 1,
                    value: PortValue::Status(-7),
                },
                PortEvent::Released { port: 1 },
            ],
            "failed completion publishes its terminal status once, never a success value"
        );
    }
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
    let a2r_compile =
        ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc for A2R");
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
    let cl_out =
        ace_core::link::run_contained_output(&mut linker).expect("compile/link A2C exe via cl.exe");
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
         int c1311_check_port_hardening(void);\n\
         // auto-ffi-c fn p1374_ac_ports form=pure ret=i32\n\
         int p1374_ac_ports(void);\n",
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
    let mut c_source = std::fs::read_to_string(&c_path).unwrap();
    c_source.push_str(P1374_AC_IMPL);
    std::fs::write(&c_path, c_source).unwrap();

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
    let a = c1311_check_port_hardening()
    if a != 42 { return a }
    let b = p1374_ac_ports()
    if b != 42 { return b }
    return 42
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

// =========================================================================
// PLAN-1374: Async FFI terminal states, cancellation/late interleavings,
// submit rejection, completion-before-cancel, and safe duplicate completion.
// =========================================================================

#[derive(Clone, Copy)]
struct P1374Ctl {
    reset: unsafe extern "C" fn() -> i32,
    release: unsafe extern "C" fn(i32, i32, i64) -> i32,
    wait_accepted: unsafe extern "C" fn(i32, i32) -> i32,
    wait_worker_done: unsafe extern "C" fn(i32, i32) -> i32,
    wait_idle: unsafe extern "C" fn(i32) -> i32,
    hold_exit: unsafe extern "C" fn(i32) -> i32,
    shutdown: unsafe extern "C" fn(i32) -> i32,
    wait_sync_done: unsafe extern "C" fn(i32, i32) -> i32,
    continue_sync: unsafe extern "C" fn(i32) -> i32,
    cancel_seen: unsafe extern "C" fn(i32) -> i32,
    done_calls: unsafe extern "C" fn(i32) -> i32,
    set_duplicate: unsafe extern "C" fn(i32, i32) -> i32,
}

impl P1374Ctl {
    fn from_lib(lib: &RawLibrary) -> Self {
        unsafe fn sym<T: Copy>(lib: &RawLibrary, name: &str) -> T {
            let ptr = lib
                .symbol(name)
                .unwrap_or_else(|| panic!("missing p1374 control symbol {name}"));
            assert_eq!(
                std::mem::size_of::<T>(),
                std::mem::size_of::<*const core::ffi::c_void>(),
                "function pointer size"
            );
            std::mem::transmute_copy(&ptr)
        }
        Self {
            reset: unsafe { sym(lib, "p1374_reset") },
            release: unsafe { sym(lib, "p1374_release") },
            wait_accepted: unsafe { sym(lib, "p1374_wait_accepted") },
            wait_worker_done: unsafe { sym(lib, "p1374_wait_worker_done") },
            wait_idle: unsafe { sym(lib, "p1374_wait_idle") },
            hold_exit: unsafe { sym(lib, "p1374_hold_exit") },
            shutdown: unsafe { sym(lib, "p1374_shutdown") },
            wait_sync_done: unsafe { sym(lib, "p1374_wait_sync_done") },
            continue_sync: unsafe { sym(lib, "p1374_continue_sync") },
            cancel_seen: unsafe { sym(lib, "p1374_cancel_seen") },
            done_calls: unsafe { sym(lib, "p1374_done_calls") },
            set_duplicate: unsafe { sym(lib, "p1374_set_duplicate") },
        }
    }
    fn reset(&self) -> i32 {
        unsafe { (self.reset)() }
    }
    fn release(&self, id: i32, status: i32, value: i64) -> i32 {
        unsafe { (self.release)(id, status, value) }
    }
    fn wait_accepted(&self, id: i32, timeout_ms: i32) -> i32 {
        unsafe { (self.wait_accepted)(id, timeout_ms) }
    }
    fn wait_worker_done(&self, id: i32, timeout_ms: i32) -> i32 {
        unsafe { (self.wait_worker_done)(id, timeout_ms) }
    }
    fn wait_idle(&self, timeout_ms: i32) -> i32 {
        unsafe { (self.wait_idle)(timeout_ms) }
    }
    fn hold_exit(&self, hold: i32) -> i32 {
        unsafe { (self.hold_exit)(hold) }
    }
    fn wait_sync_done(&self, id: i32, timeout_ms: i32) -> i32 {
        unsafe { (self.wait_sync_done)(id, timeout_ms) }
    }
    fn continue_sync(&self, id: i32) -> i32 {
        unsafe { (self.continue_sync)(id) }
    }
    fn cancel_seen(&self, id: i32) -> i32 {
        unsafe { (self.cancel_seen)(id) }
    }
    fn done_calls(&self, id: i32) -> i32 {
        unsafe { (self.done_calls)(id) }
    }
    fn set_duplicate(&self, id: i32, twice: i32) -> i32 {
        unsafe { (self.set_duplicate)(id, twice) }
    }
}

struct P1374Cleanup {
    ctl: P1374Ctl,
    library: Option<RawLibrary>,
}

impl Drop for P1374Cleanup {
    fn drop(&mut self) {
        if unsafe { (self.ctl.shutdown)(3000) } != 1 {
            // A failed join must fail the test, never unload executable code
            // beneath a live worker. The process owns this last reference.
            std::mem::forget(self.library.take());
            if !std::thread::panicking() {
                panic!("async provider workers or handles did not shut down");
            }
        }
    }
}

const P1374_AC_IMPL: &str = r#"
int32_t p1374_ac_ports(void) {
    uint64_t free0 = ace_async_port_free_count();
    if (free0 < 8) return -101;
    int32_t st = -1;
    long long val = -1;

    /* Distinct A/B: cancel A, deliver A's late 999, then B must still be
       pending and wait(0) must observe only B's 44. */
    uint64_t a = ace_async_port_open();
    uint64_t b = ace_async_port_open();
    if (!a || !b || a == b) return -102;
    ace_async_port_cancel(a);
    uint64_t late0 = ace_async_port_late_dropped_count();
    ace_async_port_complete(a, 0, 999);
    if (ace_async_port_late_dropped_count() != late0 + 1) return -103;
    ace_async_port_complete(b, 0, 44);
    if (ace_async_port_wait(b, 0, &st, &val) != 0 || st != 0 || val != 44) return -104;
    if (ace_async_port_free_count() != free0) return -105;

    /* Reuse the cancelled slot for B, then deliver old A's context again.
       The generation mismatch must drop old 999 without touching B's 44. */
    a = ace_async_port_open();
    if (!a) return -106;
    ace_async_port_cancel(a);
    ace_async_port_complete(a, 0, 999);
    b = ace_async_port_open();
    if (!b) return -107;
    uint64_t late1 = ace_async_port_late_dropped_count();
    ace_async_port_complete(a, 0, 999);
    if (ace_async_port_late_dropped_count() != late1 + 1) return -108;
    ace_async_port_complete(b, 0, 44);
    st = -1; val = -1;
    if (ace_async_port_wait(b, 0, &st, &val) != 0 || st != 0 || val != 44) return -109;
    if (ace_async_port_free_count() != free0) return -110;

    /* Finite wait returns the exact timeout status; the cancelled slot stays
       occupied (cancel flag alive) until the late external completion. */
    uint64_t t = ace_async_port_open();
    if (!t) return -111;
    uint64_t late2 = ace_async_port_late_dropped_count();
    int32_t w = ace_async_port_wait(t, 15, &st, &val);
    if (w != -2147483641) return -112;
    if (ace_async_port_free_count() != free0 - 1) return -113;
    ace_async_port_complete(t, 0, 999);
    if (ace_async_port_late_dropped_count() != late2 + 1) return -114;
    if (ace_async_port_free_count() != free0) return -115;

    /* Clean submit rejection frees immediately; a stray callback with the
       freed generation is counted late and cannot corrupt a new request. */
    uint64_t u = ace_async_port_open();
    if (!u) return -116;
    ace_async_port_abort_submit(u);
    if (ace_async_port_free_count() != free0) return -117;
    uint64_t late3 = ace_async_port_late_dropped_count();
    ace_async_port_complete(u, 0, 999);
    if (ace_async_port_late_dropped_count() != late3 + 1) return -118;
    u = ace_async_port_open();
    if (!u) return -119;
    ace_async_port_complete(u, 0, 44);
    st = -1; val = -1;
    if (ace_async_port_wait(u, 0, &st, &val) != 0 || st != 0 || val != 44) return -120;
    if (ace_async_port_free_count() != free0) return -121;

    /* Duplicate completion after a successful wait is a late drop and does not
       overwrite a new generation's result. */
    uint64_t d = ace_async_port_open();
    if (!d) return -122;
    ace_async_port_complete(d, 0, 44);
    st = -1; val = -1;
    if (ace_async_port_wait(d, 0, &st, &val) != 0 || st != 0 || val != 44) return -123;
    uint64_t late4 = ace_async_port_late_dropped_count();
    ace_async_port_complete(d, 0, 999);
    if (ace_async_port_late_dropped_count() != late4 + 1) return -124;
    if (ace_async_port_free_count() != free0) return -125;

    /* Completion first, then cancel: cancel is a no-op and the published 44
       remains the only terminal value. */
    uint64_t c = ace_async_port_open();
    if (!c) return -126;
    ace_async_port_complete(c, 0, 44);
    ace_async_port_cancel(c);
    st = -1; val = -1;
    if (ace_async_port_wait(c, 0, &st, &val) != 0 || st != 0 || val != 44) return -127;
    if (ace_async_port_free_count() != free0) return -128;
    return 42;
}
"#;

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
