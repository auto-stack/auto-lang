//! PLAN-1309 (`FFI-3A`): General Callback & Closure `userdata` Bridge + Storable / Cross-Thread Lease Registry
//!
//! - V-01 (`AV/C` via `c_import` + `c_auto_import`): Multi-sig general callbacks (`void(i32)`,
//!   `f64(f64,f64)`, `qsort`, `qsort_s` with `void*` userdata, `ViewText`/`ViewBytes`),
//!   capturing closure accumulator (`Shared` cell), plus cached `Sync` fail-closed guard.
//! - V-02 (`AV/C` Storable + Cross-Thread + Revocation): Missing `STORABLE_CALLBACK_CAP`
//!   rejected; with cap admitted -> Win32 `CreateThread` invokes `Storable` callback from
//!   worker thread -> `revoke_callback_lease` & `advance_generation` reject fail-closed.
//! - V-03 (`AV/Rust`): Multi-sig (`f64`, `ViewText` + `userdata`), `std::thread::spawn`
//!   cross-thread storable callback, and lease revocation.
//! - V-04 (`AC` Cranelift Win64 PE): Real compiled PE binary running capturing closures,
//!   multi-sig C callbacks, `qsort_s`, Win32 `CreateThread` storable callback with TLS
//!   `CURRENT_ENV` + reentrant `RtGuard`, and `ace_cb_lease_revoke` / `advance_gen` fail-closed.
//! - V-05: Legacy `ResKind::Callback` zero regression.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_auto_dll, build_c_dll_with, build_source, c_authority, compile_c_unit, open_c_provider,
    open_c_provider_auto, open_session_from_build, sdk_include_dirs, CAutoProvider, CProvider,
    F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{ResKind, RESOURCE_CAP, STORABLE_CALLBACK_CAP, UNSAFE_RAW_PTR_CAP};
use auto_bindgen::c_auto_import::CAutoImportConfig;
use std::path::{Path, PathBuf};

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
    let root = std::env::temp_dir().join(format!("p1309-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn load_c_table_gen(
    provider: &CProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
    generation: u64,
) -> (RawLibrary, ForeignStubTable) {
    let lib = RawLibrary::load(dll).expect("load C DLL");
    let mut table = ForeignStubTable::new(generation);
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
                generation,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert C stub");
    }
    (lib, table)
}

fn load_c_table(provider: &CProvider, admitted: &AdmittedForeign, dll: &Path) -> (RawLibrary, ForeignStubTable) {
    load_c_table_gen(provider, admitted, dll, 1)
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

fn run_foreign_av(
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        caps,
        admitted,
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

const C_V01_HEADER: &str = r#"// auto-ffi-c provider p1309_c/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef uint64_t size_t;

typedef void (*VoidIdxFn)(int32_t i);
typedef double (*F64BinFn)(double a, double b);
typedef void (*StrVisitFn)(const char* s, size_t len);
typedef int32_t (*BytesSumFn)(const uint8_t* ptr, size_t len);
typedef int32_t (*CmpQsortFn)(const void* a, const void* b);
typedef int32_t (*CmpQsortSFn)(void* ctx, int32_t a, int32_t b);
typedef int32_t (*SyncCachedFn)(int32_t x);

// auto-ffi-c fn c1309_for_each form=pure ret=void
void c1309_for_each(int32_t count, VoidIdxFn cb);

// auto-ffi-c fn c1309_combine_f64 form=pure ret=f64
double c1309_combine_f64(double a, double b, F64BinFn cb);

// auto-ffi-c fn c1309_visit_text_and_bytes form=pure ret=i32
int32_t c1309_visit_text_and_bytes(StrVisitFn on_str, BytesSumFn on_bytes);

// auto-ffi-c fn c1309_run_qsort form=pure ret=i32
int32_t c1309_run_qsort(CmpQsortFn cmp);

// auto-ffi-c fn c1309_run_qsort_s form=pure ret=i32
int32_t c1309_run_qsort_s(CmpQsortSFn cmp, void* ctx);

// auto-ffi-c fn c1309_cache_sync_and_call form=pure ret=i32
int32_t c1309_cache_sync_and_call(SyncCachedFn cb);

// auto-ffi-c fn c1309_call_cached_late form=pure ret=i32
int32_t c1309_call_cached_late(int32_t x);
"#;

const C_V01_IMPL: &str = r#"#include "p1309_c.h"
static SyncCachedFn g_cached_sync = 0;

void c1309_for_each(int32_t count, VoidIdxFn cb) {
    for (int32_t i = 0; i < count; ++i) {
        cb(i);
    }
}

double c1309_combine_f64(double a, double b, F64BinFn cb) {
    return cb(a, b);
}

int32_t c1309_visit_text_and_bytes(StrVisitFn on_str, BytesSumFn on_bytes) {
    static const uint8_t payload[4] = { 0x00, 0x05, 0xFF, 0x10 };
    on_str("hi-cb", 5);
    return on_bytes(payload, 4);
}

int32_t c1309_run_qsort(CmpQsortFn cmp) {
    int32_t arr[2] = { 10, 20 };
    int32_t fwd = cmp(&arr[0], &arr[1]);
    int32_t rev = cmp(&arr[1], &arr[0]);
    return (fwd < 0 && rev > 0) ? 1234 : -1;
}

int32_t c1309_run_qsort_s(CmpQsortSFn cmp, void* ctx) {
    int32_t arr[3] = { 7, 2, 9 };
    for (int i = 0; i < 3; ++i) {
        for (int j = i + 1; j < 3; ++j) {
            if (cmp(ctx, arr[i], arr[j]) > 0) {
                int32_t t = arr[i];
                arr[i] = arr[j];
                arr[j] = t;
            }
        }
    }
    return arr[0] * 100 + arr[1] * 10 + arr[2];
}

int32_t c1309_cache_sync_and_call(SyncCachedFn cb) {
    g_cached_sync = cb;
    return cb(11);
}

int32_t c1309_call_cached_late(int32_t x) {
    if (!g_cached_sync) return -99;
    return g_cached_sync(x);
}
"#;

#[test]
fn v01_av_c_general_callbacks_and_sync_fail_closed() {
    let root = scope("v01");
    std::fs::write(root.join("p1309_c.h"), C_V01_HEADER).unwrap();
    std::fs::write(root.join("p1309_c.c"), C_V01_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1309_c").expect("open_c_provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build C DLL");
    let (_lib, mut table) = load_c_table(&provider, &admitted, &dll);

    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let src = r#"
use.c p1309_c

fn main() int {
    var sum = 0
    c1309_for_each(5, (i int) => {
        sum = sum + i
    })
    let f = c1309_combine_f64(1.5.to(f64), 4.0.to(f64), (x f64, y f64) => x * 2.0.to(f64) + y)
    var seen_len = 0
    let bsum = c1309_visit_text_and_bytes(
        (s str) => {
            if s == "hi-cb" {
                seen_len = s.len()
            }
        },
        (bs List<u8>) => {
            return bs[1].to(int) + bs[3].to(int)
        }
    )
    let sorted = c1309_run_qsort((a i64, b i64) => {
        if a < b { return -1 }
        return 1
    })
    var desc_sign = -1
    let sorted_s = c1309_run_qsort_s((a int, b int) => {
        return (a - b) * desc_sign
    })
    let sync_ok = c1309_cache_sync_and_call((v int) => v + 3)
    let late_blocked = c1309_call_cached_late(99)
    if sum != 10 { return 101 }
    if f < 6.9.to(f64) || f > 7.1.to(f64) { return 102 }
    if seen_len != 5 { return 103 }
    if bsum != 21 { return 104 }
    if sorted != 1234 { return 108 }
    if sorted_s != 972 { return 105 }
    if sync_ok != 14 { return 106 }
    if late_blocked != (-2147483647 - 1) { return 107 }
    return 42
}
"#;
    let out = run_foreign_av(src, &caps, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "AV/C v01 failed: {out:?}"
    );
    assert!(
        table.callback_rejected_calls() >= 1,
        "cached Sync callback must increment rejection count"
    );

    // Also verify unannotated `c_auto_import` executes a general callback with userdata on AV/C
    let auto_h = r#"
typedef int32_t (*auto_fold_t)(void* ctx, int32_t item);
int32_t auto1309_fold(int32_t n, auto_fold_t cb, void* ctx);
"#;
    let auto_c = r#"#include <stdint.h>
typedef int32_t (*auto_fold_t)(void* ctx, int32_t item);
int32_t auto1309_fold(int32_t n, auto_fold_t cb, void* ctx) {
    int32_t acc = 0;
    for (int32_t i = 1; i <= n; ++i) {
        acc += cb(ctx, i);
    }
    return acc;
}
"#;
    std::fs::write(root.join("p1309_auto.h"), auto_h).unwrap();
    std::fs::write(root.join("p1309_auto.c"), auto_c).unwrap();
    let cfg = CAutoImportConfig::new("p1309_auto");
    let auto_prov = open_c_provider_auto(
        &root,
        &root.join("p1309_auto.h"),
        &[root.join("p1309_auto.c")],
        &sdk_include_dirs(),
        &cfg,
    )
    .expect("open_c_provider_auto");
    let auto_auth = c_authority(&auto_prov.provider, 1);
    let auto_admitted = auto_prov
        .provider
        .manifest
        .clone()
        .admit(&auto_auth)
        .expect("admit auto");
    let auto_dll =
        build_c_auto_dll(&auto_prov, &root, &sdk_include_dirs()).expect("auto dll");
    let (_alib, mut atable) = load_c_auto_table(&auto_prov, &auto_admitted, &auto_dll);
    let auto_src = r#"
use.c p1309_auto

fn main() int {
    let base = 10
    return auto1309_fold(4, (x int) => x + base)
}
"#;
    let aout = run_foreign_av(auto_src, &caps, &auto_admitted, &mut atable);
    // (1+10)+(2+10)+(3+10)+(4+10) = 50
    assert!(
        matches!(aout, ExecOutcome::Success { value: Value::I32(50), .. }),
        "AV/C auto callback expected 50, got {aout:?}"
    );
}

const C_V02_HEADER: &str = r#"// auto-ffi-c provider p1309_storable/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef int32_t (*WorkerCbFn)(void* ud, int32_t v);

// auto-ffi-c fn c1309_install_worker form=pure ret=i32 storable=cb
int32_t c1309_install_worker(WorkerCbFn cb, void* ud);

// auto-ffi-c fn c1309_run_on_thread form=pure ret=i32
int32_t c1309_run_on_thread(int32_t v);

// auto-ffi-c fn c1309_invoke_stored_direct form=pure ret=i32
int32_t c1309_invoke_stored_direct(int32_t v);

// auto-ffi-c fn c1309_save_worker form=pure ret=i32
int32_t c1309_save_worker(void);

// auto-ffi-c fn c1309_invoke_saved form=pure ret=i32
int32_t c1309_invoke_saved(int32_t v);
"#;

const C_V02_IMPL: &str = r#"#include "p1309_storable.h"
#ifndef NULL
#define NULL ((void*)0)
#endif
#define INFINITE 0xFFFFFFFFu
typedef void* HANDLE;
typedef void* LPVOID;
typedef unsigned long DWORD;
#define WINAPI __stdcall
typedef DWORD (WINAPI *LPTHREAD_START_ROUTINE)(LPVOID);
__declspec(dllimport) HANDLE WINAPI CreateThread(void*, uint64_t, LPTHREAD_START_ROUTINE, LPVOID, DWORD, DWORD*);
__declspec(dllimport) DWORD WINAPI WaitForSingleObject(HANDLE, DWORD);
__declspec(dllimport) int WINAPI CloseHandle(HANDLE);

static WorkerCbFn g_worker_cb = 0;
static void* g_worker_ud = 0;
static int32_t g_worker_arg = 0;
static int32_t g_worker_out = 0;
static WorkerCbFn g_saved_cb = 0;
static void* g_saved_ud = 0;

static DWORD WINAPI worker_proc(LPVOID param) {
    (void)param;
    if (g_worker_cb) {
        g_worker_out = g_worker_cb(g_worker_ud, g_worker_arg);
    } else {
        g_worker_out = -1;
    }
    return 0;
}

int32_t c1309_install_worker(WorkerCbFn cb, void* ud) {
    g_worker_cb = cb;
    g_worker_ud = ud;
    return 1;
}

int32_t c1309_run_on_thread(int32_t v) {
    g_worker_arg = v;
    g_worker_out = -1;
    HANDLE th = CreateThread(NULL, 0, worker_proc, NULL, 0, NULL);
    if (!th) return -2;
    WaitForSingleObject(th, INFINITE);
    CloseHandle(th);
    return g_worker_out;
}

int32_t c1309_invoke_stored_direct(int32_t v) {
    if (!g_worker_cb) return -3;
    return g_worker_cb(g_worker_ud, v);
}

int32_t c1309_save_worker(void) {
    g_saved_cb = g_worker_cb;
    g_saved_ud = g_worker_ud;
    return g_saved_cb ? 1 : 0;
}

int32_t c1309_invoke_saved(int32_t v) {
    if (!g_saved_cb) return -3;
    return g_saved_cb(g_saved_ud, v);
}
"#;

#[test]
fn v02_av_c_storable_cap_cross_thread_and_revoke() {
    let root = scope("v02");
    std::fs::write(root.join("p1309_storable.h"), C_V02_HEADER).unwrap();
    std::fs::write(root.join("p1309_storable.c"), C_V02_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1309_storable").expect("open storable provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit storable");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs())
        .expect("build storable C DLL");
    let (_lib, mut table) = load_c_table(&provider, &admitted, &dll);
    let denied_callees = table.callee_count();
    let denied_rejections = table.callback_rejected_calls();

    let app_install = r#"
use.c p1309_storable

fn main() int {
    let factor = 3
    let ok = c1309_install_worker((v int) => v * factor)
    if ok != 1 { return -1 }
    return c1309_run_on_thread(21)
}
"#;
    // Without STORABLE_CALLBACK_CAP -> rejected
    let caps_no_storable = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let rej = match ace_av::foreign_source::compile_foreign_program(
        app_install,
        "main.at",
        "d_main",
        &caps_no_storable,
        &admitted,
    ) {
        Ok(_) => panic!("must reject missing foreign.storable-callback"),
        Err(e) => e,
    };
    let rej_text = rej.to_string();
    assert!(
        rej_text.contains(STORABLE_CALLBACK_CAP),
        "unexpected rejection: {rej_text}"
    );
    assert_eq!(
        table.callee_count(),
        denied_callees,
        "denied compile must not touch the provider"
    );
    assert_eq!(
        table.callback_rejected_calls(),
        denied_rejections,
        "denied compile must not enter the lease registry"
    );
    assert!(!table.has_active_callbacks());

    // With STORABLE_CALLBACK_CAP -> cross-thread CreateThread succeeds
    let caps_ok = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        STORABLE_CALLBACK_CAP.to_string(),
    ];
    let out = run_foreign_av(app_install, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(63), .. }),
        "expected 63, got {out:?}"
    );
    assert!(table.has_active_callbacks());
    assert_eq!(table.callback_rejected_calls(), denied_rejections);
    assert_eq!(
        table.callee_count() - denied_callees,
        2,
        "authorized install + worker thread ran exactly the two provider calls"
    );

    let token_a = table.last_callback_lease().expect("active lease token A");
    let app_save = r#"
use.c p1309_storable

fn main() int {
    return c1309_save_worker()
}
"#;
    let saved_out = run_foreign_av(app_save, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(saved_out, ExecOutcome::Success { value: Value::I32(1), .. }),
        "saving A outside the lease registry must copy only the live function/token pair: {saved_out:?}"
    );
    let rejected_before_revoke = table.callback_rejected_calls();
    assert!(table.revoke_callback_lease(token_a));
    assert!(!table.has_active_callbacks());

    let app_late = r#"
use.c p1309_storable

fn main() int {
    return c1309_invoke_stored_direct(99)
}
"#;
    let late_out = run_foreign_av(app_late, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(late_out, ExecOutcome::Success { value: Value::I32(v), .. } if v == i32::MIN),
        "expected i32::MIN after revoke, got {late_out:?}"
    );
    assert_eq!(
        table.callback_rejected_calls(),
        rejected_before_revoke + 1,
        "the revoked A attempt must add exactly one rejection"
    );

    // Re-install and test advance_generation invalidation
    let app_reinstall = r#"
use.c p1309_storable

fn main() int {
    let add = 7
    return c1309_install_worker((v int) => v + add)
}
"#;
    let reinstall_out = run_foreign_av(app_reinstall, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(reinstall_out, ExecOutcome::Success { value: Value::I32(1), .. }),
        "expected 1 on reinstall, got {reinstall_out:?}"
    );
    assert!(table.has_active_callbacks());
    let token_b = table
        .last_callback_lease()
        .expect("replacement lease token B");
    assert_ne!(token_a, token_b, "B must be a distinct lease");
    assert!(
        !table.revoke_callback_lease(token_a),
        "the old A token must not revoke replacement B"
    );
    assert!(table.has_active_callbacks());

    let rejected_before_b = table.callback_rejected_calls();
    let b_out = run_foreign_av(app_late, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(
            b_out,
            ExecOutcome::Success {
                value: Value::I32(106),
                ..
            }
        ),
        "replacement B must still return 106, got {b_out:?}"
    );
    assert_eq!(table.callback_rejected_calls(), rejected_before_b);

    // Keep A's old (static trampoline address, numeric token) pair alive in
    // C and invoke it after B reuses the registry slot. Only the token is
    // passed as data; no freed host context is dereferenced.
    let app_saved_late = r#"
use.c p1309_storable

fn main() int {
    return c1309_invoke_saved(99)
}
"#;
    let rejected_before_saved = table.callback_rejected_calls();
    let saved_late_out = run_foreign_av(app_saved_late, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(saved_late_out, ExecOutcome::Success { value: Value::I32(v), .. } if v == i32::MIN),
        "the old A token must reject while B is live, got {saved_late_out:?}"
    );
    assert_eq!(
        table.callback_rejected_calls(),
        rejected_before_saved + 1,
        "the stale A call must add exactly one rejection"
    );
    assert!(
        table.has_active_callbacks(),
        "rejecting old A must not disturb the live B lease"
    );
    assert_eq!(table.last_callback_lease(), Some(token_b));
    let rejected_after_saved = table.callback_rejected_calls();
    let b_again = run_foreign_av(app_late, &caps_ok, &admitted, &mut table);
    assert!(
        matches!(
            b_again,
            ExecOutcome::Success {
                value: Value::I32(106),
                ..
            }
        ),
        "B must still execute after old A is rejected, got {b_again:?}"
    );
    assert_eq!(table.callback_rejected_calls(), rejected_after_saved);

    let new_gen = table.advance_generation();
    assert!(!table.has_active_callbacks());
    assert!(
        !table.revoke_callback_lease(token_b),
        "advancing the generation must retire B's lease rather than leave it revocable"
    );
    table.rebind_generation(new_gen);
    let auth2 = c_authority(&provider, new_gen);
    let adm2 = provider.manifest.clone().admit(&auth2).expect("admit gen2");
    let rejected_before_gen_late = table.callback_rejected_calls();
    let after_gen = run_foreign_av(app_late, &caps_ok, &adm2, &mut table);
    assert!(
        matches!(after_gen, ExecOutcome::Success { value: Value::I32(v), .. } if v == i32::MIN),
        "expected i32::MIN after generation advance, got {after_gen:?}"
    );
    assert_eq!(
        table.callback_rejected_calls(),
        rejected_before_gen_late + 1,
        "the post-generation attempt must add exactly one rejection"
    );
}

#[test]
fn v03_av_rust_general_callbacks_and_thread_spawn() {
    let root = scope("v03");
    let rust_src = r#"//! auto-ffi provider rust_cb1309/1.0 target=x86_64-pc-windows-msvc profile=ace.f0.win64/1

// auto-ffi fn r1309_apply_f64 symbol=rust1309.cb.apply_f64.v1 form=pure ret=f64
pub fn r1309_apply_f64(cb: extern "C" fn(f64, f64) -> f64, a: f64, b: f64) -> f64 {
    cb(a, b)
}

// auto-ffi fn r1309_visit_text symbol=rust1309.cb.visit_text.v1 form=pure ret=i32
pub fn r1309_visit_text(cb: extern "C" fn(*mut std::ffi::c_void, *const u8, usize) -> i32, ud: *mut std::ffi::c_void) -> i32 {
    let msg = b"rust-cb";
    cb(ud, msg.as_ptr(), msg.len())
}

// auto-ffi fn r1309_spawn_worker symbol=rust1309.cb.spawn_worker.v1 form=pure ret=i32 storable=cb
pub fn r1309_spawn_worker(cb: extern "C" fn(*mut std::ffi::c_void, i32) -> i32, ud: *mut std::ffi::c_void, v: i32) -> i32 {
    let cb_addr = cb as usize;
    let ud_addr = ud as usize;
    std::thread::spawn(move || {
        let f: extern "C" fn(*mut std::ffi::c_void, i32) -> i32 = unsafe { std::mem::transmute(cb_addr) };
        f(ud_addr as *mut std::ffi::c_void, v)
    })
    .join()
    .unwrap_or(-1)
}
"#;
    let build = build_source(&root, rust_src).expect("build Rust provider");
    let mut sess = open_session_from_build(&build, 1).expect("open_session_from_build");
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        STORABLE_CALLBACK_CAP.to_string(),
    ];
    let app = r#"
use.rs rust_cb1309

fn main() int {
    let f = r1309_apply_f64((x f64, y f64) => x * y + 1.0.to(f64), 2.5.to(f64), 4.0.to(f64))
    if f < 10.9.to(f64) || f > 11.1.to(f64) { return 201 }
    var captured = 10
    let t = r1309_visit_text((s str) => s.len() + captured)
    if t != 17 { return 202 }
    let mul = 5
    let w = r1309_spawn_worker((n int) => n * mul, 9)
    if w != 45 { return 203 }
    return 42
}
"#;
    let out = run_avrs(app, &caps, &mut sess);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "AV/Rust expected 42, got {out:?}"
    );
    let tok = sess
        .session
        .table()
        .last_callback_lease()
        .expect("rust storable lease recorded");
    assert!(sess.session.table().revoke_callback_lease(tok));
    assert!(!sess.session.table().has_active_callbacks());
}

const AC_C_HEADER: &str = r#"// auto-ffi-c provider p1309_ac/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef uint64_t size_t;

typedef void (*VoidIdxFn)(int32_t i);
typedef double (*F64BinFn)(double a, double b);
typedef int32_t (*StrLenCb)(const char* s, size_t len);
typedef int32_t (*BytesCheckCb)(const uint8_t* ptr, size_t len);
typedef int32_t (*CmpSFn)(void* ctx, const void* a, const void* b);
typedef int32_t (*SyncCachedFn)(int32_t x);
typedef int32_t (*WorkerFn)(void* ud, int32_t x);

// auto-ffi-c fn ac1309_for_each form=pure ret=void
void ac1309_for_each(int32_t n, VoidIdxFn cb);

// auto-ffi-c fn ac1309_f64 form=pure ret=f64
double ac1309_f64(double a, double b, F64BinFn cb);

// auto-ffi-c fn ac1309_str_bytes form=pure ret=i32
int32_t ac1309_str_bytes(StrLenCb s_cb, BytesCheckCb b_cb);

// auto-ffi-c fn ac1309_read_i32 form=pure ret=i32
int32_t ac1309_read_i32(int64_t ptr);

// auto-ffi-c fn ac1309_qsort_s form=pure ret=i32
int32_t ac1309_qsort_s(CmpSFn cmp, void* ctx);

// auto-ffi-c fn ac1309_sync_cache_test form=pure ret=i32
int32_t ac1309_sync_cache_test(SyncCachedFn cb);

// auto-ffi-c fn ac1309_worker_thread form=pure ret=i32 storable=cb
int32_t ac1309_worker_thread(WorkerFn cb, void* ud);
"#;

const AC_C_IMPL: &str = r#"#include "p1309_ac.h"
#ifndef NULL
#define NULL ((void*)0)
#endif
#define INFINITE 0xFFFFFFFFu
typedef void* HANDLE;
typedef void* LPVOID;
typedef unsigned long DWORD;
#define WINAPI __stdcall
typedef DWORD (WINAPI *LPTHREAD_START_ROUTINE)(LPVOID);
__declspec(dllimport) HANDLE WINAPI CreateThread(void*, size_t, LPTHREAD_START_ROUTINE, LPVOID, DWORD, DWORD*);
__declspec(dllimport) DWORD WINAPI WaitForSingleObject(HANDLE, DWORD);
__declspec(dllimport) int WINAPI CloseHandle(HANDLE);

extern uint64_t __stdcall ace_cb_lease_last_token(void);
extern int32_t __stdcall ace_cb_lease_revoke(uint64_t token);
extern void __stdcall ace_cb_lease_advance_gen(void);
extern uint64_t __stdcall ace_cb_lease_rejected_count(void);

static WorkerFn g_wcb = 0;
static void* g_wud = 0;
static int32_t g_wout = 0;

static DWORD WINAPI ac_worker_proc(LPVOID p) {
    (void)p;
    g_wout = g_wcb ? g_wcb(g_wud, 21) : -1;
    return 0;
}

void ac1309_for_each(int32_t n, VoidIdxFn cb) {
    for (int32_t i = 0; i < n; ++i) cb(i);
}

double ac1309_f64(double a, double b, F64BinFn cb) {
    return cb(a, b);
}

int32_t ac1309_str_bytes(StrLenCb s_cb, BytesCheckCb b_cb) {
    static const uint8_t data[3] = { 0x00, 0x09, 0x0B };
    return s_cb("hello", 5) + b_cb(data, 3);
}

int32_t ac1309_read_i32(int64_t ptr) {
    return ptr ? *(const int32_t*)(uintptr_t)ptr : 0;
}

int32_t ac1309_qsort_s(CmpSFn cmp, void* ctx) {
    int32_t a[3] = { 8, 3, 5 };
    for (int i = 0; i < 3; ++i) {
        for (int j = i + 1; j < 3; ++j) {
            if (cmp(ctx, &a[i], &a[j]) > 0) {
                int32_t t = a[i];
                a[i] = a[j];
                a[j] = t;
            }
        }
    }
    return a[0] * 100 + a[1] * 10 + a[2];
}

static SyncCachedFn g_sync_cached = 0;
int32_t ac1309_sync_cache_test(SyncCachedFn cb) {
    g_sync_cached = cb;
    return cb(7);
}

int32_t ac1309_worker_thread(WorkerFn cb, void* ud) {
    uint64_t before_rej = ace_cb_lease_rejected_count();
    if (g_sync_cached) {
        int32_t late = g_sync_cached(55);
        if (late != 0) return -101;
    }
    if (ace_cb_lease_rejected_count() <= before_rej) return -102;

    g_wcb = cb;
    g_wud = ud;
    g_wout = -1;
    HANDLE th = CreateThread(NULL, 0, ac_worker_proc, NULL, 0, NULL);
    if (!th) return -103;
    WaitForSingleObject(th, INFINITE);
    CloseHandle(th);
    if (g_wout != 63) return -104;

    uint64_t tok = ace_cb_lease_last_token();
    if (!ace_cb_lease_revoke(tok)) return -105;
    int32_t after_revoke = g_wcb(g_wud, 99);
    if (after_revoke != 0) return -106;
    ace_cb_lease_advance_gen();
    if (g_wcb(g_wud, 100) != 0) return -107;
    return 42;
}
"#;

#[test]
fn v04_ac_native_pe_general_callbacks_and_cross_thread() {
    let root = scope("v04ac");
    std::fs::write(root.join("p1309_ac.h"), AC_C_HEADER).unwrap();
    std::fs::write(root.join("p1309_ac.c"), AC_C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1309_ac").expect("open AC C provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit AC");

    let obj_path = compile_c_unit(&root, &root.join("p1309_ac.c")).expect("compile C provider obj");

    let source = r#"
use.c p1309_ac

fn main() int {
    var sum = 0
    ac1309_for_each(5, (i int) => {
        sum = sum + i
    })
    if sum != 10 { return 11 }
    let d = ac1309_f64(2.0.to(f64), 5.5.to(f64), (a f64, b f64) => a + b)
    if d < 7.4.to(f64) || d > 7.6.to(f64) { return 12 }
    let sb = ac1309_str_bytes(
        (s str) => s.len(),
        (bs List<u8>) => bs[1].to(int) + bs[2].to(int)
    )
    if sb != 25 { return 13 }
    var mult = -1
    let qs = ac1309_qsort_s((a i64, b i64) => {
        return (ac1309_read_i32(a) - ac1309_read_i32(b)) * mult
    })
    if qs != 853 { return 14 }
    let sy = ac1309_sync_cache_test((v int) => v * 2)
    if sy != 14 { return 15 }
    let factor = 3
    return ac1309_worker_thread((x int) => x * factor)
}
"#;
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        STORABLE_CALLBACK_CAP.to_string(),
    ];
    let mut query = ace_source_query::SourceQuerySession::new("p1309ac", "m1309ac");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        source,
        "ac1309",
        &caps,
        &admitted,
        &mut query,
    )
    .expect("compile_source_units AC");
    let mut objects = Vec::new();
    let mut entry = None;
    for unit in &units {
        let object = ace_native::emit::emit_foreign_unit_coff(unit, &admitted)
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
    let rt_dir = root.join("rt");
    std::fs::create_dir_all(&rt_dir).unwrap();
    std::fs::write(
        rt_dir.join("runtime.c"),
        "__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\nvoid ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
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
        bytes: std::fs::read(&obj_path).unwrap(),
    });
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "runtime".into(),
        bytes: std::fs::read(&rt_obj).unwrap(),
    });
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &[rt_prep.library],
        "plan1309 ac general callback",
    )
    .expect("link_and_run");
    assert_eq!(run.exit_code, Some(42), "AC PE unexpected exit: {:?}", run.exit_code);
}

#[test]
fn v05_legacy_callback_zero_regression() {
    let root = scope("v05");
    let header = r#"// auto-ffi-c provider p1309_legacy/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
typedef long long (*LegCb)(long long ctx, long long item);
// auto-ffi-c fn leg_apply form=pure ret=i32
int32_t leg_apply(LegCb cb, long long ctx, int32_t item);
"#;
    let c_impl = r#"#include "p1309_legacy.h"
int32_t leg_apply(LegCb cb, long long ctx, int32_t item) {
    return (int32_t)cb(ctx, (long long)item);
}
"#;
    std::fs::write(root.join("p1309_legacy.h"), header).unwrap();
    std::fs::write(root.join("p1309_legacy.c"), c_impl).unwrap();
    let provider = open_c_provider(&root, "p1309_legacy").expect("open legacy C provider");
    let decl = &provider.manifest.facts.functions[0];
    let res = decl.resource.as_ref().unwrap();
    assert!(!res.general_callbacks);
    assert!(matches!(res.params[0], ResKind::Callback { ctx: true }));
    let _ = UNSAFE_RAW_PTR_CAP;
}
