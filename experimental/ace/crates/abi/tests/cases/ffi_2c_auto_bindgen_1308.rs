//! PLAN-1308 (`FFI-2C`): Annotation-Free `.h` & External Rust Crate Auto-Import
//!
//! - V-01 (`AV/C` real upstream `sqlite3.h` + `sqlite3.c`): Zero-annotation import
//!   of unmodified SQLite 3.46.0 amalgamation (full header parse + safe function import
//!   + `sqlite3_mprintf` `Variadic` / `sqlite3_open` `UnsafeRawPtr` skipping + end-to-end
//!   execution of `sqlite3_libversion`, `sqlite3_libversion_number`, `sqlite3_threadsafe`,
//!   `sqlite3_keyword_count`, `sqlite3_errstr`, `sqlite3_complete`, `sqlite3_stricmp`,
//!   `sqlite3_strnicmp`).
//! - V-02 (`AV/C` & `AC` Cranelift Win64 PE on unmodified `zstd.h`-style C library):
//!   Macro-annotated `ZSTDLIB_API`, `ZSTD_CCtx` RAII with `size_t`-returning `ZSTD_freeCCtx`
//!   drop shim, `ZSTD_cParameter` enum, `ViewBytes` `(const void*, size_t)`, `const char*`
//!   return `ZSTD_getErrorName`, plus `ZSTD_compress` skipped when `allow_unsafe: false` and
//!   explicitly gated under `UNSAFE_RAW_PTR_CAP` when `allow_unsafe: true`.
//! - V-03 (`AV/Rust` unmodified external Rust crate): Standalone crate (`Cargo.toml` +
//!   `src/lib.rs`, zero `auto-ffi` comments) with `#[repr(C)]` struct, `#[repr(i32)]` enum,
//!   auto-discovered `Box<Session>` RAII handle, `Result`/`Option`, `&str`/`&[u8]`/`String`/
//!   `Vec<u8>`, generic & `unsafe fn` skipping + `UNSAFE_RAW_PTR_CAP` fail-closed gate.
//! - V-04: Auto-import safety invariants (no destructor name-guessing, `extern "C"` blocks,
//!   typedef chains) + legacy compatibility verification.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_auto_dll, c_authority, compile_c_unit, locate_pinned_sqlite, open_c_provider_auto,
    open_rust_crate_auto, open_session_from_build, sdk_include_dirs, stage_pinned_sqlite,
    verify_sqlite_pin, CAutoProvider, F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, RESOURCE_CAP, UNSAFE_RAW_PTR_CAP};
use auto_bindgen::c_auto_import::{CAutoImportConfig, CSkipReason, SafetyClass};
use auto_bindgen::c_import::CHandleDecl;
use auto_bindgen::rust_auto_import::{RustAutoImportConfig, RustSkipReason};
use std::collections::BTreeSet;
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
    let root = std::env::temp_dir().join(format!("p1308-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn load_c_auto_table(
    auto: &CAutoProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
) -> (RawLibrary, ForeignStubTable) {
    let lib = RawLibrary::load(dll).expect("RawLibrary::load");
    let mut table = ForeignStubTable::new(1);
    let mut drop_syms = BTreeSet::new();
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib
            .symbol(sym)
            .unwrap_or_else(|| panic!("missing C auto export {sym}"));
        let res = decl.resource().expect("resource sig");
        assert!(is_dynamic_admissible(res), "dynamic admissible: {sym}");
        for p in &res.params {
            if let ResKind::TypedHandle { def, .. } = p {
                if let Some(ds) = &def.drop_symbol {
                    drop_syms.insert(ds.clone());
                }
            }
        }
        match &res.form {
            ResourceForm::Pure {
                ret: ResOut::TypedHandle(def),
            }
            | ResourceForm::Fallible {
                out: Some(ResOut::TypedHandle(def)),
                ..
            } => {
                if let Some(ds) = &def.drop_symbol {
                    drop_syms.insert(ds.clone());
                }
            }
            _ => {}
        }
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
            .expect("insert stub");
    }
    for ds in drop_syms {
        let dptr = lib
            .symbol(&ds)
            .unwrap_or_else(|| panic!("missing C auto drop symbol {ds}"));
        table.register_symbol(&auto.provider.manifest.provider, ds, dptr as usize);
    }
    (lib, table)
}

fn run_foreign_lang(
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let program =
        ace_av::foreign_source::compile_foreign_program(source, "main.at", "d_main", caps, admitted)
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

fn run_native_c_auto(
    root: &Path,
    tag: &str,
    source: &str,
    caps: &[String],
    auto: &CAutoProvider,
    admitted: &AdmittedForeign,
) -> Option<i32> {
    let mut query = ace_source_query::SourceQuerySession::new("p1308", "m1308");
    let (_prod, units) =
        ace_native::foreign_lower::compile_source_units(source, tag, caps, admitted, &mut query)
            .expect("compile_source_units");
    let mut objects = Vec::new();
    let mut entry = None;
    for unit in &units {
        let object =
            ace_native::emit::emit_foreign_unit_coff(unit, admitted).expect("emit_foreign_unit_coff");
        if unit.funcs.first().is_some_and(|f| f.name == "d_main") {
            entry = Some(object.symbol.clone());
        }
        objects.push(object);
    }
    let entry_symbol = entry.expect("d_main entry unit");
    let wrapper = ace_native::emit::emit_wrapper_coff(&entry_symbol).expect("wrapper");
    let rt_prep =
        ace_native::collections_runtime::prepare(None).expect("collections_runtime::prepare");
    let rt_dir = root.join(format!("rt-{tag}"));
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
        bytes: std::fs::read(&auto.provider.object).unwrap(),
    });
    for (idx, extra) in auto.extra_objects.iter().enumerate() {
        inputs.push(ace_native::link_driver::ObjectInput {
            name: format!("extra-{idx}"),
            bytes: std::fs::read(extra).unwrap(),
        });
    }
    inputs.push(ace_native::link_driver::ObjectInput {
        name: "runtime".into(),
        bytes: std::fs::read(&rt_obj).unwrap(),
    });
    let run_dir = root.join(format!("run-{tag}"));
    std::fs::create_dir_all(&run_dir).unwrap();
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &[rt_prep.library],
        "plan1308 ac parity",
    )
    .expect("link_and_run");
    run.exit_code
}

#[test]
fn v01_unmodified_sqlite3_h_av_c() {
    let root = scope("sqlite");
    let sqlite_346 = locate_pinned_sqlite("3.46.0")
        .expect("pinned SQLite 3.46.0 required in cargo registry");
    verify_sqlite_pin(&sqlite_346, "3.46.0").expect("staged pin matches");

    let proj = root.join("sqlite_proj");
    std::fs::create_dir_all(&proj).unwrap();
    stage_pinned_sqlite(&proj, &sqlite_346).expect("stages sqlite3.c and unmodified sqlite3.h");
    let sqlite_obj = compile_c_unit(&root, &proj.join("sqlite3.c")).expect("compiles sqlite3.c");

    // 1. Verify full unmodified upstream sqlite3.h parses & filters cleanly (all safe sqlite3_* symbols)
    let mut full_cfg = CAutoImportConfig::new("sqlite_full");
    full_cfg.include_prefixes = vec!["sqlite3_".into()];
    let full_auto = open_c_provider_auto(
        &root,
        &proj.join("sqlite3.h"),
        std::slice::from_ref(&sqlite_obj),
        &sdk_include_dirs(),
        &full_cfg,
    )
    .expect("full unmodified sqlite3.h auto-import");
    assert!(
        full_auto.report.imported.iter().any(|s| s.source_name == "sqlite3_libversion_number"),
        "expected sqlite3_libversion_number imported from unmodified sqlite3.h"
    );
    assert!(
        full_auto
            .report
            .skipped
            .iter()
            .any(|s| s.name == "sqlite3_mprintf" && s.reason == CSkipReason::Variadic),
        "expected variadic sqlite3_mprintf skipped"
    );
    assert!(
        full_auto
            .report
            .skipped
            .iter()
            .any(|s| s.name == "sqlite3_open" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))),
        "expected sqlite3_open skipped without allow_unsafe"
    );

    // 2. End-to-end AV/C execution over unmodified sqlite3.h functions (safe subset)
    let mut cfg = CAutoImportConfig::new("sqlite_raw");
    cfg.include_symbols = vec![
        "sqlite3_libversion_number",
        "sqlite3_threadsafe",
        "sqlite3_keyword_count",
        "sqlite3_libversion",
        "sqlite3_errstr",
        "sqlite3_complete",
        "sqlite3_stricmp",
        "sqlite3_strnicmp",
        "sqlite3_mprintf",
        "sqlite3_open",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let auto = open_c_provider_auto(
        &root,
        &proj.join("sqlite3.h"),
        &[sqlite_obj],
        &sdk_include_dirs(),
        &cfg,
    )
    .expect("sqlite_raw auto-import");
    let dll = build_c_auto_dll(&auto, &root, &sdk_include_dirs()).expect("build_c_auto_dll");
    let authority = c_authority(&auto.provider, 1);
    let admitted = auto
        .provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit sqlite_raw");
    let (_lib, mut table) = load_c_auto_table(&auto, &admitted, &dll);

    let app = r#"use.c sqlite_raw

fn main() int {
    let ver_num = sqlite3_libversion_number()
    if ver_num != 3046000 { return -1 }
    let kw = sqlite3_keyword_count()
    if kw <= 100 { return -2 }
    let ts = sqlite3_threadsafe()
    if ts < 0 { return -3 }

    let ver_str = sqlite3_libversion()
    if sqlite3_stricmp(ver_str, "3.46.0") != 0 { return -4 }

    let err_ok = sqlite3_errstr(0)
    if sqlite3_strnicmp(err_ok, "not an", 6) != 0 { return -5 }

    if sqlite3_complete("SELECT 1;") != 1 { return -6 }
    if sqlite3_complete("SELECT ") != 0 { return -7 }
    if sqlite3_stricmp("AutoLang", "autolang") != 0 { return -8 }

    return 1308
}
"#;
    let caps = vec![
        "ac.source.language.av/v1".into(),
        SOURCE_CAP.into(),
        RESOURCE_CAP.into(),
    ];
    let out = run_foreign_lang(app, &caps, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1308), .. }),
        "unmodified sqlite3.h AV/C expected 1308, got {out:?}"
    );
}

// Unannotated zstd.h-faithful C header & implementation (CRT-free so AC native PE also links cleanly)
const ZSTD_STYLE_H: &str = r#"#ifndef ZSTD_STYLE_H
#define ZSTD_STYLE_H
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifndef ZSTDLIB_API
#  define ZSTDLIB_API
#endif

typedef struct ZSTD_CCtx_s ZSTD_CCtx;

typedef enum {
    ZSTD_c_compressionLevel = 100,
    ZSTD_c_windowLog = 101
} ZSTD_cParameter;

ZSTDLIB_API unsigned ZSTD_versionNumber(void);
ZSTDLIB_API const char* ZSTD_getErrorName(size_t code);
ZSTDLIB_API unsigned ZSTD_isError(size_t code);
ZSTDLIB_API size_t ZSTD_compressBound(size_t srcSize);

ZSTDLIB_API ZSTD_CCtx* ZSTD_createCCtx(void);
ZSTDLIB_API size_t ZSTD_freeCCtx(ZSTD_CCtx* cctx);
ZSTDLIB_API size_t ZSTD_CCtx_setParameter(ZSTD_CCtx* cctx, ZSTD_cParameter param, int value);
ZSTDLIB_API int ZSTD_cctx_level(const ZSTD_CCtx* cctx);
ZSTDLIB_API int ZSTD_live_ctx_count(void);
ZSTDLIB_API void ZSTD_reset_stats(void);

ZSTDLIB_API uint64_t ZSTD_getFrameContentSize(const void* src, size_t srcSize);
ZSTDLIB_API size_t ZSTD_compress(void* dst, size_t dstCapacity, const void* src, size_t srcSize, int compressionLevel);

#ifdef __cplusplus
}
#endif
#endif
"#;

const ZSTD_STYLE_C: &str = r#"#include "zstd_style.h"

struct ZSTD_CCtx_s {
    int used;
    int level;
    int window_log;
};

static struct ZSTD_CCtx_s g_cctx_pool[8];
static int g_live_ctx = 0;

unsigned ZSTD_versionNumber(void) { return 10506U; }

const char* ZSTD_getErrorName(size_t code) {
    if (code == (size_t)-70) return "Destination buffer is too small";
    if (code == 0) return "No error detected";
    return "Generic error";
}

unsigned ZSTD_isError(size_t code) {
    return (code > (size_t)-120) ? 1U : 0U;
}

size_t ZSTD_compressBound(size_t srcSize) {
    return srcSize + (srcSize >> 8) + 64;
}

void ZSTD_reset_stats(void) {
    for (int i = 0; i < 8; ++i) {
        g_cctx_pool[i].used = 0;
        g_cctx_pool[i].level = 3;
        g_cctx_pool[i].window_log = 20;
    }
    g_live_ctx = 0;
}

int ZSTD_live_ctx_count(void) { return g_live_ctx; }

ZSTD_CCtx* ZSTD_createCCtx(void) {
    for (int i = 0; i < 8; ++i) {
        if (!g_cctx_pool[i].used) {
            g_cctx_pool[i].used = 1;
            g_cctx_pool[i].level = 3;
            g_cctx_pool[i].window_log = 20;
            g_live_ctx += 1;
            return &g_cctx_pool[i];
        }
    }
    return 0;
}

size_t ZSTD_freeCCtx(ZSTD_CCtx* cctx) {
    if (!cctx || !cctx->used) return (size_t)-1;
    cctx->used = 0;
    g_live_ctx -= 1;
    return 0;
}

size_t ZSTD_CCtx_setParameter(ZSTD_CCtx* cctx, ZSTD_cParameter param, int value) {
    if (!cctx) return (size_t)-1;
    if (param == ZSTD_c_compressionLevel) cctx->level = value;
    else if (param == ZSTD_c_windowLog) cctx->window_log = value;
    return (size_t)cctx->level + (size_t)cctx->window_log;
}

int ZSTD_cctx_level(const ZSTD_CCtx* cctx) {
    return cctx ? cctx->level : -1;
}

uint64_t ZSTD_getFrameContentSize(const void* src, size_t srcSize) {
    if (!src || srcSize < 4) return 0;
    const uint8_t* p = (const uint8_t*)src;
    if (p[0] == 0x28 && p[1] == 0xB5 && p[2] == 0x2F && p[3] == 0xFD) {
        return (uint64_t)(srcSize * 10);
    }
    return (uint64_t)srcSize;
}

size_t ZSTD_compress(void* dst, size_t dstCapacity, const void* src, size_t srcSize, int compressionLevel) {
    (void)dst; (void)src;
    if (dstCapacity < srcSize + 4) return (size_t)-70;
    return srcSize + (size_t)(compressionLevel > 0 ? compressionLevel : 1);
}
"#;

const ZSTD_AUTO_SRC: &str = r#"use.c zstd_style
extern type ZSTD_CCtx

fn use_scoped_ctx() int {
    let ctx = ZSTD_createCCtx()
    let sum = ZSTD_CCtx_setParameter(ctx, 100, 9)
    if sum != 29.to(u64) { return -1 }
    if ZSTD_cctx_level(ctx) != 9 { return -2 }
    return 0
}

fn main() int {
    ZSTD_reset_stats()
    if ZSTD_versionNumber() != 10506.to(u32) { return -1 }
    if ZSTD_compressBound(100.to(u64)) <= 100.to(u64) { return -2 }

    let r_ctx = use_scoped_ctx()
    if r_ctx != 0 || ZSTD_live_ctx_count() != 0 { return -3 }

    var frame = List<u8>.new()
    frame.push(0x28.to(u8))
    frame.push(0xB5.to(u8))
    frame.push(0x2F.to(u8))
    frame.push(0xFD.to(u8))
    if ZSTD_getFrameContentSize(frame) != 40.to(u64) { return -4 }

    let err_name = ZSTD_getErrorName(0.to(u64))
    let _is_err = ZSTD_isError(0.to(u64))
    if err_name.len() != 17 { return -5 }

    return 1308
}
"#;

#[test]
fn v02_unmodified_zstd_header_av_c_and_ac_pe_and_unsafe_gate() {
    let root = scope("zstd");
    let proj = root.join("zproj");
    std::fs::create_dir_all(&proj).unwrap();
    let h_path = proj.join("zstd_style.h");
    let c_path = proj.join("zstd_style.c");
    std::fs::write(&h_path, ZSTD_STYLE_H).unwrap();
    std::fs::write(&c_path, ZSTD_STYLE_C).unwrap();

    let mut cfg = CAutoImportConfig::new("zstd_style");
    cfg.handles.push(CHandleDecl {
        name: "ZSTD_CCtx".into(),
        drop_symbol: Some("ZSTD_freeCCtx".into()),
        drop_returns_i32: false,
    });

    // Safe import skips ZSTD_compress
    let safe_auto = open_c_provider_auto(&root, &h_path, &[c_path.clone()], &sdk_include_dirs(), &cfg)
        .expect("safe zstd auto-import");
    assert!(
        safe_auto
            .report
            .skipped
            .iter()
            .any(|s| s.name == "ZSTD_compress" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))),
        "ZSTD_compress must be skipped when allow_unsafe=false"
    );

    // 1. AV/C execution
    let dll = build_c_auto_dll(&safe_auto, &root, &sdk_include_dirs()).expect("build safe zstd dll");
    let authority = c_authority(&safe_auto.provider, 1);
    let admitted = safe_auto
        .provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit zstd");
    let (_lib, mut table) = load_c_auto_table(&safe_auto, &admitted, &dll);

    let safe_caps = vec![
        "ac.source.language.av/v1".into(),
        SOURCE_CAP.into(),
        RESOURCE_CAP.into(),
    ];
    let av_out = run_foreign_lang(ZSTD_AUTO_SRC, &safe_caps, &admitted, &mut table);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(1308), .. }),
        "zstd AV/C expected 1308, got {av_out:?}"
    );

    // 2. AC Cranelift native Win64 PE parity
    let pe_caps = vec![SOURCE_CAP.into(), RESOURCE_CAP.into()];
    let pe_exit = run_native_c_auto(&root, "ac_zstd", ZSTD_AUTO_SRC, &pe_caps, &safe_auto, &admitted);
    assert_eq!(pe_exit, Some(1308), "zstd AC Win64 PE expected exit 1308");

    // 3. allow_unsafe: true admits ZSTD_compress & gates on UNSAFE_RAW_PTR_CAP
    let mut unsafe_cfg = cfg;
    unsafe_cfg.allow_unsafe = true;
    let unsafe_root = scope("zstd_unsafe");
    let unsafe_auto = open_c_provider_auto(&unsafe_root, &h_path, &[c_path], &sdk_include_dirs(), &unsafe_cfg)
        .expect("unsafe zstd auto-import");
    assert!(unsafe_auto
        .report
        .imported
        .iter()
        .any(|s| s.source_name == "ZSTD_compress" && s.safety == SafetyClass::UnsafeRawPtr));
    let u_dll = build_c_auto_dll(&unsafe_auto, &unsafe_root, &sdk_include_dirs()).expect("build unsafe zstd dll");
    let u_auth = c_authority(&unsafe_auto.provider, 1);
    let u_admitted = unsafe_auto
        .provider
        .manifest
        .clone()
        .admit(&u_auth)
        .expect("admit unsafe zstd");
    let (_ulib, mut utable) = load_c_auto_table(&unsafe_auto, &u_admitted, &u_dll);

    let unsafe_app = r#"use.c zstd_style
fn main() int {
    var src = List<u8>.new()
    src.push(1.to(u8))
    src.push(2.to(u8))
    src.push(3.to(u8))
    src.push(4.to(u8))
    let written = ZSTD_compress(1024.to(u64), 200.to(u64), src, 5)
    if written != 9.to(u64) { return -1 }
    return 1308
}
"#;
    // Refused when UNSAFE_RAW_PTR_CAP is NOT granted
    let err_compile = ace_av::foreign_source::compile_foreign_program(
        unsafe_app,
        "main.at",
        "d_main",
        &safe_caps,
        &u_admitted,
    );
    let err_json = serde_json::to_string(&err_compile.err()).unwrap();
    assert!(
        err_json.contains(UNSAFE_RAW_PTR_CAP),
        "must reject missing UNSAFE_RAW_PTR_CAP, got: {err_json}"
    );

    // Succeeds when UNSAFE_RAW_PTR_CAP IS granted
    let mut full_caps = safe_caps;
    full_caps.push(UNSAFE_RAW_PTR_CAP.into());
    let u_out = run_foreign_lang(unsafe_app, &full_caps, &u_admitted, &mut utable);
    assert!(
        matches!(u_out, ExecOutcome::Success { value: Value::I32(1308), .. }),
        "unsafe zstd expected 1308 with UNSAFE_RAW_PTR_CAP, got {u_out:?}"
    );
}

const UNMODIFIED_CRATE_TOML: &str = r#"[package]
name = "unannotated_ext_pkg"
version = "0.2.0"
edition = "2021"
"#;

// Zero //! auto-ffi or // auto-ffi comments anywhere!
const UNMODIFIED_CRATE_LIB_RS: &str = r#"use std::sync::atomic::{AtomicI32, Ordering};

static LIVE_SESSIONS: AtomicI32 = AtomicI32::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SpanRect {
    pub x: i32,
    pub y: i32,
    pub area: i64,
}

#[repr(i32)]
#[derive(Clone, Copy)]
pub enum ScaleMode {
    Normal = 1,
    Double = 2,
}

pub struct Session {
    pub base: i32,
}

impl Drop for Session {
    fn drop(&mut self) {
        LIVE_SESSIONS.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn pkg_reset() {
    LIVE_SESSIONS.store(0, Ordering::SeqCst);
}

pub fn pkg_live() -> i32 {
    LIVE_SESSIONS.load(Ordering::SeqCst)
}

pub fn session_open(base: i32) -> Box<Session> {
    LIVE_SESSIONS.fetch_add(1, Ordering::SeqCst);
    Box::new(Session { base })
}

pub fn session_try_open(base: i32) -> Option<Box<Session>> {
    if base < 0 { None } else { Some(session_open(base)) }
}

pub fn session_eval(s: &Session, r: SpanRect, mode: ScaleMode) -> Result<i64, i32> {
    if r.x < 0 {
        Err(-17)
    } else {
        Ok((s.base as i64 + r.x as i64 + r.y as i64 + r.area) * (mode as i32 as i64))
    }
}

pub fn session_bump(s: &mut Session, delta: i32) -> Result<(), i32> {
    if delta < 0 {
        Err(-9)
    } else {
        s.base += delta;
        Ok(())
    }
}

pub fn pkg_tag_format(tag: &str, payload: &[u8]) -> String {
    format!("{tag}:{}", payload.len())
}

pub fn pkg_generic<T>(x: T) -> T { x }
pub async fn pkg_async(x: i32) -> i32 { x }
pub unsafe fn pkg_raw_ptr_sum(p: *const u8, seed: i32) -> i32 {
    if p.is_null() { seed } else { seed + (*p as i32) }
}
"#;

#[test]
fn v03_unmodified_rust_crate_av_rust_and_unsafe_gate() {
    let root = scope("rust_auto");
    let crate_dir = root.join("ext_pkg");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    std::fs::write(crate_dir.join("Cargo.toml"), UNMODIFIED_CRATE_TOML).unwrap();
    std::fs::write(crate_dir.join("src/lib.rs"), UNMODIFIED_CRATE_LIB_RS).unwrap();

    // 1. Safe import skips generics, async, unsafe
    let safe_cfg = RustAutoImportConfig::new("unannotated_ext_pkg");
    let (build, report) =
        open_rust_crate_auto(&root, &crate_dir, &safe_cfg).expect("open_rust_crate_auto safe");
    assert!(report
        .skipped
        .iter()
        .any(|s| s.name == "pkg_generic" && s.reason == RustSkipReason::Generic));
    assert!(report
        .skipped
        .iter()
        .any(|s| s.name == "pkg_async" && s.reason == RustSkipReason::AsyncFn));
    assert!(report
        .skipped
        .iter()
        .any(|s| s.name == "pkg_raw_ptr_sum" && s.reason == RustSkipReason::UnsafeFn));

    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");
    let safe_caps = vec![
        "ac.source.language.av/v1".into(),
        SOURCE_CAP.into(),
        RESOURCE_CAP.into(),
    ];

    let app = r#"use.rs unannotated_ext_pkg
extern type Session
type SpanRect { x int; y int; area i64 }

fn use_session() int {
    let s = session_open(10)
    let _b = session_bump(s, 5).?(0)
    let val = session_eval(s, SpanRect(2, 3, 100.to(i64)), 2).?(0.to(i64))
    if val != 240.to(i64) { return -1 }
    return 0
}

fn try_opt(seed int) int {
    let o = session_try_open(seed)
    is o {
        Some(h) -> { return 10 }
        None -> { return 20 }
    }
}

fn main() int {
    pkg_reset()
    if use_session() != 0 || pkg_live() != 0 { return -1 }
    if try_opt(1) != 10 || try_opt(-1) != 20 || pkg_live() != 0 { return -2 }

    var bytes = List<u8>.new()
    bytes.push(1.to(u8))
    bytes.push(2.to(u8))
    bytes.push(3.to(u8))
    let msg = pkg_tag_format("ok", bytes)
    if msg.len() != 4 { return -3 }

    return 1308
}
"#;
    let out = run_avrs(app, &safe_caps, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1308), .. }),
        "unmodified Rust crate AV/Rust expected 1308, got {out:?}"
    );

    // 2. allow_unsafe: true admits pkg_raw_ptr_sum & enforces UNSAFE_RAW_PTR_CAP
    let u_root = scope("rust_auto_unsafe");
    let mut u_cfg = safe_cfg;
    u_cfg.allow_unsafe = true;
    let (u_build, u_report) =
        open_rust_crate_auto(&u_root, &crate_dir, &u_cfg).expect("open_rust_crate_auto unsafe");
    assert!(u_report
        .imported
        .iter()
        .any(|s| s.source_name == "pkg_raw_ptr_sum" && s.safety == SafetyClass::UnsafeRawPtr));
    let mut u_session = open_session_from_build(&u_build, 1).expect("open unsafe session");

    let unsafe_app = r#"use.rs unannotated_ext_pkg
fn main() int {
    let v = pkg_raw_ptr_sum(0.to(u64), 1308)
    return v
}
"#;
    let rejected = ace_av::foreign_source::compile_foreign_program(
        unsafe_app,
        "main.at",
        "d_main",
        &safe_caps,
        &u_session.admitted,
    );
    let rej_str = serde_json::to_string(&rejected.err()).unwrap();
    assert!(
        rej_str.contains(UNSAFE_RAW_PTR_CAP),
        "expected missing UNSAFE_RAW_PTR_CAP, got {rej_str}"
    );

    let mut full_caps = safe_caps;
    full_caps.push(UNSAFE_RAW_PTR_CAP.into());
    let u_out = run_avrs(unsafe_app, &full_caps, &mut u_session);
    assert!(
        matches!(u_out, ExecOutcome::Success { value: Value::I32(1308), .. }),
        "unsafe Rust crate expected 1308 with UNSAFE_RAW_PTR_CAP, got {u_out:?}"
    );
}

#[test]
fn v04_auto_import_safety_and_legacy_parity() {
    // 1. Verify legacy annotated Rust provider still works cleanly
    let root = scope("legacy_p");
    let build = ace_abi::rust_provider::build_f0(&root).expect("legacy f0 build still passes");
    assert!(!build.manifest.functions.is_empty());

    // 2. Verify transitive C typedef aliases + extern "C" + no name-guessed drop
    let c_stream = r#"
        extern "C" {
            typedef long long my_i64;
            typedef unsigned long long my_size;
            typedef struct Foo_s Foo;
            int foo_ping(my_i64 x);
            Foo* foo_create(my_size n);
            void foo_destroy(Foo* f);
        }
    "#;
    let cfg = CAutoImportConfig::new("foo_ns");
    let out = auto_bindgen::c_auto_import::import_c_auto(c_stream, "foo.h", &cfg)
        .expect("imports safe scalar fn cleanly");
    assert!(out
        .report
        .imported
        .iter()
        .any(|s| s.source_name == "foo_ping" && !s.shimmed));
    assert!(out
        .report
        .skipped
        .iter()
        .any(|s| s.name == "foo_create" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))));
    assert!(out
        .report
        .skipped
        .iter()
        .any(|s| s.name == "foo_destroy" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))));
}
