//! PLAN-1305 (`FFI-1C`): Owned `Str` & Raw Binary `Bytes`/`List<u8>` Direct Pass/Return + `avc`/`avrs` Dogfooding
//!
//! - V-01 (AV/C): `OwnedStr` (UTF-8, empty, direct pass `Str` -> `ViewText`), `ViewBytes` + `OwnedBytes`
//!   (`0x00, 0xFF, 0xFE, 0x80` binary + empty `List<u8>`), fallible `OwnedStr`/`OwnedBytes` (success + Trap),
//!   invalid UTF-8 `"foreign.utf8"` rejection + `g_allocs == g_drops` zero-leak guarantee.
//! - V-02 (AV/Rust): `String`, `Vec<u8>`, `&[u8]`, `Option<String>`, `Option<Vec<u8>>` parity + zero-leak.
//! - V-03 (AC Cranelift native PE): Win64 native PE parity with `Str` + `List<u8>` + `g_allocs == g_drops`.
//! - V-04 (avc/avrs Dogfooding): `avc_file_rename2`, `avc_file_read_str`, `avc_file_write_bytes`,
//!   `avc_file_read_bytes` and symmetric `avrs_*` via `open_delivered_avc_session` and `open_assembled_rs_stdlib_session`.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_dll_with, build_source, c_authority, open_assembled_rs_stdlib_session, open_c_provider,
    open_delivered_avc_session, open_session_from_build, sdk_include_dirs, AvcSession, F0Session,
    RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::RESOURCE_CAP;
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
    let root = std::env::temp_dir().join(format!("p1305-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn run_foreign_lang(
    source: &str,
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        &caps,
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

fn run_avrs(source: &str, session: &mut F0Session) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        &caps,
        &session.admitted,
    )
    .expect("avrs app compiles");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, session.session.table())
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

fn run_avc(source: &str, session: &mut AvcSession) -> ExecOutcome {
    run_foreign_lang(source, &session.admitted, &mut session.table)
}

const C_HEADER: &str = r#"// auto-ffi-c provider p1305_c/1 target=x86_64-pc-windows-msvc
typedef unsigned char uint8_t;
typedef int int32_t;
typedef unsigned long long uint64_t;
typedef uint8_t ace_byte_t;
#ifndef ACE_OWNED_BUF_DEFINED
#define ACE_OWNED_BUF_DEFINED
typedef struct AceOwnedBuf {
    uint8_t* ptr;
    uint64_t len;
    uint64_t cap;
    void (*drop)(uint8_t*, uint64_t, uint64_t);
} AceOwnedBuf;
#endif

// auto-ffi-c fn c1305_make_owned_str form=pure ret=Str
void c1305_make_owned_str(const uint8_t* data, uint64_t len, AceOwnedBuf* out);

// auto-ffi-c fn c1305_str_byte_len form=pure ret=i32
int32_t c1305_str_byte_len(const uint8_t* data, uint64_t len);

// auto-ffi-c fn c1305_echo_bytes form=pure ret=Bytes
void c1305_echo_bytes(const ace_byte_t* data, uint64_t len, AceOwnedBuf* out);

// auto-ffi-c fn c1305_sum_bytes form=pure ret=i32
int32_t c1305_sum_bytes(const ace_byte_t* data, uint64_t len);

// auto-ffi-c fn c1305_try_owned_str form=fallible ret=Str errors=bad:-1
int32_t c1305_try_owned_str(int32_t ok, AceOwnedBuf* out);

// auto-ffi-c fn c1305_try_owned_bytes form=fallible ret=Bytes errors=bad:-2
int32_t c1305_try_owned_bytes(int32_t ok, AceOwnedBuf* out);

// auto-ffi-c fn c1305_bad_utf8_str form=pure ret=Str
void c1305_bad_utf8_str(AceOwnedBuf* out);

// auto-ffi-c fn c1305_alloc_count form=pure ret=i32
int32_t c1305_alloc_count(void);

// auto-ffi-c fn c1305_drop_count form=pure ret=i32
int32_t c1305_drop_count(void);
"#;

const C_IMPL: &str = r#"#include "p1305_c.h"

__declspec(dllimport) void* __stdcall GetProcessHeap(void);
__declspec(dllimport) void* __stdcall HeapAlloc(void* heap, unsigned int flags, uint64_t bytes);
__declspec(dllimport) int __stdcall HeapFree(void* heap, unsigned int flags, void* mem);

static int32_t g_allocs = 0;
static int32_t g_drops = 0;

static void c1305_drop_buf(uint8_t* ptr, uint64_t len, uint64_t cap) {
    (void)len;
    (void)cap;
    if (ptr) {
        g_drops += 1;
        HeapFree(GetProcessHeap(), 0, ptr);
    }
}

static uint8_t* c1305_alloc_buf(uint64_t len) {
    uint8_t* p = (uint8_t*)HeapAlloc(GetProcessHeap(), 0, len == 0 ? 1 : len);
    if (p) {
        g_allocs += 1;
    }
    return p;
}

void c1305_make_owned_str(const uint8_t* data, uint64_t len, AceOwnedBuf* out) {
    if (!out) return;
    if (len == 0) {
        out->ptr = 0;
        out->len = 0;
        out->cap = 0;
        out->drop = 0;
        return;
    }
    // "[<data>] \xF0\x9F\x9A\x80" (rocket UTF-8 = F0 9F 9A 80)
    const uint8_t tail[6] = { ']', ' ', 0xF0, 0x9F, 0x9A, 0x80 };
    uint64_t total = 1 + len + 6;
    uint8_t* buf = c1305_alloc_buf(total);
    if (!buf) {
        out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0;
        return;
    }
    buf[0] = '[';
    for (uint64_t i = 0; i < len; ++i) {
        buf[1 + i] = data[i];
    }
    for (uint64_t i = 0; i < 6; ++i) {
        buf[1 + len + i] = tail[i];
    }
    out->ptr = buf;
    out->len = total;
    out->cap = total;
    out->drop = c1305_drop_buf;
}

int32_t c1305_str_byte_len(const uint8_t* data, uint64_t len) {
    (void)data;
    return (int32_t)len;
}

void c1305_echo_bytes(const ace_byte_t* data, uint64_t len, AceOwnedBuf* out) {
    if (!out) return;
    if (len == 0 || !data) {
        out->ptr = 0;
        out->len = 0;
        out->cap = 0;
        out->drop = 0;
        return;
    }
    uint8_t* buf = c1305_alloc_buf(len);
    if (!buf) {
        out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0;
        return;
    }
    for (uint64_t i = 0; i < len; ++i) {
        buf[i] = data[i];
    }
    out->ptr = buf;
    out->len = len;
    out->cap = len;
    out->drop = c1305_drop_buf;
}

int32_t c1305_sum_bytes(const ace_byte_t* data, uint64_t len) {
    int32_t acc = (int32_t)len * 1000;
    for (uint64_t i = 0; i < len; ++i) {
        acc += (int32_t)data[i];
    }
    return acc;
}

int32_t c1305_try_owned_str(int32_t ok, AceOwnedBuf* out) {
    if (!out) return -1;
    if (ok == 0) {
        out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0;
        return -1;
    }
    const char msg[] = "ok-\xF0\x9F\x9A\x80";
    uint64_t n = sizeof(msg) - 1;
    uint8_t* buf = c1305_alloc_buf(n);
    if (!buf) return -1;
    for (uint64_t i = 0; i < n; ++i) buf[i] = (uint8_t)msg[i];
    out->ptr = buf;
    out->len = n;
    out->cap = n;
    out->drop = c1305_drop_buf;
    return 0;
}

int32_t c1305_try_owned_bytes(int32_t ok, AceOwnedBuf* out) {
    if (!out) return -2;
    if (ok == 0) {
        out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0;
        return -2;
    }
    const uint8_t raw[3] = { 0x00, 0xFF, 0x7F };
    uint8_t* buf = c1305_alloc_buf(3);
    if (!buf) return -2;
    for (int i = 0; i < 3; ++i) buf[i] = raw[i];
    out->ptr = buf;
    out->len = 3;
    out->cap = 3;
    out->drop = c1305_drop_buf;
    return 0;
}

void c1305_bad_utf8_str(AceOwnedBuf* out) {
    if (!out) return;
    uint8_t* buf = c1305_alloc_buf(2);
    if (!buf) {
        out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0;
        return;
    }
    buf[0] = 0xFF;
    buf[1] = 0xFE;
    out->ptr = buf;
    out->len = 2;
    out->cap = 2;
    out->drop = c1305_drop_buf;
}

int32_t c1305_alloc_count(void) { return g_allocs; }
int32_t c1305_drop_count(void) { return g_drops; }
"#;

#[test]
fn v01_and_v03_c_owned_str_bytes_av_and_native_pe() {
    let root = scope("c1305");
    std::fs::write(root.join("p1305_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1305_c.c"), C_IMPL).unwrap();

    let provider = open_c_provider(&root, "p1305_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build_c_dll_with");
    let library = RawLibrary::load(&dll).expect("RawLibrary::load");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");
    let mut table = ForeignStubTable::new(1);
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = library.symbol(sym).expect("export");
        let res = decl.resource().expect("resource sig");
        assert!(is_dynamic_admissible(res), "dynamic admissible: {sym}");
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: sym.to_string(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert");
    }

    // V-01 (AV/C): OwnedStr, Str -> ViewText, ViewBytes <-> OwnedBytes, fallible, zero leaks.
    let source_ok = r#"use.c p1305_c
fn main() int {
    let e_str = c1305_make_owned_str("")
    let s1 = c1305_make_owned_str("hi")
    let f_str = c1305_try_owned_str(1)
    let len_e = c1305_str_byte_len(e_str)
    let len_s1 = c1305_str_byte_len(s1)
    let len_fs = c1305_str_byte_len(f_str)

    var xs = List<u8>.new()
    xs.push(0.to(u8))
    xs.push(255.to(u8))
    xs.push(254.to(u8))
    xs.push(128.to(u8))
    xs.push(42.to(u8))
    let echoed = c1305_echo_bytes(xs)
    let empty_in = List<u8>.new()
    let empty_echo = c1305_echo_bytes(empty_in)
    let f_bytes = c1305_try_owned_bytes(1)

    let sum_e = c1305_sum_bytes(echoed)
    let sum_f = c1305_sum_bytes(f_bytes)
    let allocs = c1305_alloc_count()
    let drops = c1305_drop_count()

    if len_e != 0 || len_s1 != 9 || len_fs != 7 {
        return -1
    }
    if echoed.len() != 5 || empty_echo.len() != 0 || f_bytes.len() != 3 {
        return -2
    }
    if echoed.get(0).to(int) != 0 || echoed.get(1).to(int) != 255 || echoed.get(2).to(int) != 254 || echoed.get(3).to(int) != 128 || echoed.get(4).to(int) != 42 {
        return -3
    }
    if f_bytes.get(0).to(int) != 0 || f_bytes.get(1).to(int) != 255 || f_bytes.get(2).to(int) != 127 {
        return -4
    }
    if sum_e != 5679 || sum_f != 3382 {
        return -5
    }
    if allocs != 4 || drops != 4 {
        return -6
    }
    return 1305
}
"#;
    let out = run_foreign_lang(source_ok, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1305), .. }),
        "AV/C expected 1305, got {out:?}"
    );

    // Negative test 1: fallible OwnedStr / OwnedBytes return Trap and leak 0 allocations.
    let src_fail_str = r#"use.c p1305_c
fn main() int {
    let s = c1305_try_owned_str(0)
    return c1305_str_byte_len(s)
}
"#;
    let trap_str = run_foreign_lang(src_fail_str, &admitted, &mut table);
    assert!(matches!(trap_str, ExecOutcome::Trap { .. }), "got {trap_str:?}");

    let src_fail_bytes = r#"use.c p1305_c
fn main() int {
    let bs = c1305_try_owned_bytes(0)
    return bs.len()
}
"#;
    let trap_bytes = run_foreign_lang(src_fail_bytes, &admitted, &mut table);
    assert!(matches!(trap_bytes, ExecOutcome::Trap { .. }), "got {trap_bytes:?}");

    // Negative test 2: invalid UTF-8 returned for OwnedStr rejects with foreign.utf8 AND still drops.
    let src_bad_utf8 = r#"use.c p1305_c
fn main() int {
    let s = c1305_bad_utf8_str()
    return c1305_str_byte_len(s)
}
"#;
    let bad_utf8 = run_foreign_lang(src_bad_utf8, &admitted, &mut table);
    assert!(
        matches!(bad_utf8, ExecOutcome::Infra(ref m) if m.contains("foreign.utf8")),
        "expected foreign.utf8, got {bad_utf8:?}"
    );

    // Provider counters after all 4 AV runs (4 non-empty success allocs + 1 invalid-UTF-8 alloc = 5 total, 5 drops).
    let alloc_fn: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(library.symbol("c1305_alloc_count").unwrap()) };
    let drop_fn: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(library.symbol("c1305_drop_count").unwrap()) };
    let total_allocs = unsafe { alloc_fn() };
    let total_drops = unsafe { drop_fn() };
    assert_eq!(total_allocs, 5);
    assert_eq!(total_drops, 5);

    // V-03: AC Cranelift native PE execution parity with OwnedStr + List<u8> ViewBytes/OwnedBytes.
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1305", "m1305");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        source_ok,
        "p1305_native",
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
    let rt_prep = ace_native::collections_runtime::prepare(None).expect("collections_runtime::prepare");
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
        &[rt_prep.library],
        "plan1305 owned str bytes ac parity",
    )
    .expect("link_and_run");
    assert_eq!(run.exit_code, Some(1305), "AC native PE must exit 1305 (stderr={:?})", String::from_utf8_lossy(&run.stderr));
}

const RS_PROVIDER: &str = r#"//! auto-ffi provider p1305_rs/1 target=x86_64-pc-windows-msvc profile=p1305_rs.v1

// auto-ffi fn rs_make_owned_str symbol=p1305.rs_make_owned_str.v1 form=pure ret=Str
pub fn rs_make_owned_str(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!("[{s}] \u{1F680}")
    }
}

// auto-ffi fn rs_str_byte_len symbol=p1305.rs_str_byte_len.v1 form=pure ret=i32
pub fn rs_str_byte_len(s: &str) -> i32 {
    s.len() as i32
}

// auto-ffi fn rs_echo_bytes symbol=p1305.rs_echo_bytes.v1 form=pure ret=Bytes
pub fn rs_echo_bytes(b: &[u8]) -> Vec<u8> {
    b.to_vec()
}

// auto-ffi fn rs_sum_bytes symbol=p1305.rs_sum_bytes.v1 form=pure ret=i32
pub fn rs_sum_bytes(b: &[u8]) -> i32 {
    let mut acc = (b.len() as i32) * 1000;
    for &x in b {
        acc += x as i32;
    }
    acc
}

// auto-ffi fn rs_try_owned_str symbol=p1305.rs_try_owned_str.v1 form=fallible ret=Str errors=bad:-1
pub fn rs_try_owned_str(ok: i32) -> Option<String> {
    if ok != 0 {
        Some("ok-\u{1F680}".to_string())
    } else {
        None
    }
}

// auto-ffi fn rs_try_owned_bytes symbol=p1305.rs_try_owned_bytes.v1 form=fallible ret=Bytes errors=bad:-2
pub fn rs_try_owned_bytes(ok: i32) -> Option<Vec<u8>> {
    if ok != 0 {
        Some(vec![0x00, 0xFF, 0x7F])
    } else {
        None
    }
}
"#;

#[test]
fn v02_av_rust_owned_str_and_bytes() {
    let root = scope("rs1305");
    let build = build_source(&root, RS_PROVIDER).expect("build Rust provider");
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");

    let source = r#"use.rs p1305_rs
fn main() int {
    let e_str = rs_make_owned_str("")
    let s1 = rs_make_owned_str("hi")
    let f_str = rs_try_owned_str(1)
    let le = rs_str_byte_len(e_str)
    let ls = rs_str_byte_len(s1)
    let lf = rs_str_byte_len(f_str)

    var xs = List<u8>.new()
    xs.push(0.to(u8))
    xs.push(255.to(u8))
    xs.push(254.to(u8))
    xs.push(128.to(u8))
    xs.push(42.to(u8))
    let echoed = rs_echo_bytes(xs)
    let empty_in = List<u8>.new()
    let empty_echo = rs_echo_bytes(empty_in)
    let fb = rs_try_owned_bytes(1)

    let se = rs_sum_bytes(echoed)
    let sf = rs_sum_bytes(fb)

    if le != 0 || ls != 9 || lf != 7 {
        return -1
    }
    if echoed.len() != 5 || empty_echo.len() != 0 || fb.len() != 3 {
        return -2
    }
    if echoed.get(0).to(int) != 0 || echoed.get(1).to(int) != 255 || echoed.get(2).to(int) != 254 || echoed.get(3).to(int) != 128 || echoed.get(4).to(int) != 42 {
        return -3
    }
    if fb.get(0).to(int) != 0 || fb.get(1).to(int) != 255 || fb.get(2).to(int) != 127 {
        return -4
    }
    if se != 5679 || sf != 3382 {
        return -5
    }
    return 1305
}
"#;
    let out = run_avrs(source, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1305), .. }),
        "AV/Rust expected 1305, got {out:?}"
    );

    let fail_str = r#"use.rs p1305_rs
fn main() int {
    let s = rs_try_owned_str(0)
    return rs_str_byte_len(s)
}
"#;
    assert!(matches!(run_avrs(fail_str, &mut session), ExecOutcome::Trap { .. }));

    let fail_bytes = r#"use.rs p1305_rs
fn main() int {
    let b = rs_try_owned_bytes(0)
    return b.len()
}
"#;
    assert!(matches!(run_avrs(fail_bytes, &mut session), ExecOutcome::Trap { .. }));
}

#[test]
fn v04_avc_and_avrs_dogfooding_fs_ops() {
    let root = scope("dogfood1305");
    let p_c1 = root.join("c_a.bin").to_string_lossy().replace('\\', "/");
    let p_c2 = root.join("c_b.txt").to_string_lossy().replace('\\', "/");
    let p_ce = root.join("c_empty.bin").to_string_lossy().replace('\\', "/");

    let mut avc = open_delivered_avc_session(&root, &["fs"], 1).expect("open_delivered_avc_session");
    let avc_src = format!(
        r#"use.c avc
fn main() int {{
    var raw = List<u8>.new()
    raw.push(0.to(u8))
    raw.push(255.to(u8))
    raw.push(254.to(u8))
    raw.push(128.to(u8))
    let w1 = avc_file_write_bytes("{p_c1}", raw)
    let r1 = avc_file_read_bytes("{p_c1}")
    let empty = List<u8>.new()
    let w2 = avc_file_write_bytes("{p_ce}", empty)
    let r2 = avc_file_read_bytes("{p_ce}")

    var txt = List<u8>.new()
    txt.push(104.to(u8))
    txt.push(105.to(u8))
    txt.push(32.to(u8))
    txt.push(240.to(u8))
    txt.push(159.to(u8))
    txt.push(154.to(u8))
    txt.push(128.to(u8))
    let wt = avc_file_write_bytes("{p_c1}", txt)
    let rn = avc_file_rename2("{p_c1}", "{p_c2}")
    let s = avc_file_read_str("{p_c2}")
    if w1 != 0 || w2 != 0 || wt != 0 || rn != 0 {{
        return -1
    }}
    if r1.len() != 4 || r1.get(0).to(int) != 0 || r1.get(1).to(int) != 255 || r1.get(2).to(int) != 254 || r1.get(3).to(int) != 128 {{
        return -2
    }}
    if r2.len() != 0 || s.len() != 4 || avc_file_read_len("{p_c2}") != 7 {{
        return -3
    }}
    if avc_file_exists("{p_c1}") || !avc_file_exists("{p_c2}") {{
        return -4
    }}
    return 1305
}}
"#
    );
    let avc_out = run_avc(&avc_src, &mut avc);
    assert!(
        matches!(avc_out, ExecOutcome::Success { value: Value::I32(1305), .. }),
        "avc dogfooding expected 1305, got {avc_out:?}"
    );
    assert_eq!(std::fs::read(&p_c2).unwrap(), b"hi \xF0\x9F\x9A\x80");

    // AV/Rust stdlib dogfooding via open_assembled_rs_stdlib_session
    let p_r1 = root.join("r_a.bin").to_string_lossy().replace('\\', "/");
    let p_r2 = root.join("r_b.txt").to_string_lossy().replace('\\', "/");
    let p_re = root.join("r_empty.bin").to_string_lossy().replace('\\', "/");

    let app_root = root.join("avrs-app");
    std::fs::create_dir_all(&app_root).unwrap();
    let app_src = format!(
        r#"use.rs avrs
fn main() int {{
    var raw = List<u8>.new()
    raw.push(0.to(u8))
    raw.push(255.to(u8))
    raw.push(254.to(u8))
    raw.push(128.to(u8))
    let w1 = avrs_file_write_bytes("{p_r1}", raw)
    let r1 = avrs_file_read_bytes("{p_r1}")
    let empty = List<u8>.new()
    let w2 = avrs_file_write_bytes("{p_re}", empty)
    let r2 = avrs_file_read_bytes("{p_re}")

    var txt = List<u8>.new()
    txt.push(104.to(u8))
    txt.push(105.to(u8))
    txt.push(32.to(u8))
    txt.push(240.to(u8))
    txt.push(159.to(u8))
    txt.push(154.to(u8))
    txt.push(128.to(u8))
    let wt = avrs_file_write_bytes("{p_r1}", txt)
    let rn = avrs_file_rename2("{p_r1}", "{p_r2}")
    let s = avrs_file_read_str("{p_r2}")
    if w1 != 0 || w2 != 0 || wt != 0 || rn != 0 {{
        return -1
    }}
    if r1.len() != 4 || r1.get(0).to(int) != 0 || r1.get(1).to(int) != 255 || r1.get(2).to(int) != 254 || r1.get(3).to(int) != 128 {{
        return -2
    }}
    if r2.len() != 0 || s.len() != 4 || file_read_len("{p_r2}") != 7 {{
        return -3
    }}
    if file_exists("{p_r1}") || !file_exists("{p_r2}") {{
        return -4
    }}
    return 1305
}}
"#
    );
    std::fs::write(
        app_root.join("main.at"),
        format!("use.rs avrs\nfn main() int {{ return 0 }}\n"),
    )
    .unwrap();
    let avrs_dir = ace_abi::rust_provider::delivered_avrs_dir();
    for suffix in ["at", "rs.at"] {
        let name = format!("file.{suffix}");
        std::fs::copy(avrs_dir.join(&name), app_root.join(&name)).unwrap();
    }

    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    let (mut avrs, _inputs) =
        open_assembled_rs_stdlib_session(&app_root, "app::main", &mut ctx, 1)
            .expect("open_assembled_rs_stdlib_session");
    let avrs_out = run_avrs(&app_src, &mut avrs);
    assert!(
        matches!(avrs_out, ExecOutcome::Success { value: Value::I32(1305), .. }),
        "avrs dogfooding expected 1305, got {avrs_out:?}"
    );
    assert_eq!(std::fs::read(&p_r2).unwrap(), b"hi \xF0\x9F\x9A\x80");
}
