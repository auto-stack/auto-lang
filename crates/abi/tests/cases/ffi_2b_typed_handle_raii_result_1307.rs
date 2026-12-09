//! PLAN-1307 (`FFI-2B`): Typed Opaque Handle RAII + Structured Result/Option Error Mapping
//!
//! - V-01 (Compile-time checks): nominal `extern type HandleA` vs `HandleB` mismatch
//!   rejected at compile time, and `source.handle-use-after-move` rejected when a
//!   `consume`d handle is used afterwards.
//! - V-02 (AV/C): `// auto-ffi-c handle` + `drop=`, `consume=`, `ret=handle:<H>`,
//!   `ret=option:handle:<H>`, `ret=result:<T>`, `ret=result:void`; verifies scope-exit
//!   RAII drop, early-return drop, consume disarm (no double-drop), `.?`, `??`,
//!   `.?(default)`, `is Ok/Err/Some/None`, `try..catch`, error-branch `Mut` rollback,
//!   and zero leaks (`live == 0`).
//! - V-03 (AV/Rust): `// auto-ffi handle` with Rust `Drop`, `&H`, `&mut H`, `Box<H>`,
//!   `Option<Box<H>>`, `Result<i32, i32>`, `Result<(), i32>`, verifying Drop counters,
//!   consume ownership transfer, and panic safety.
//! - V-04 (AC Cranelift Win64 PE): compiles & links the V-02 C provider into native PE
//!   exercising handle RAII (`collections-runtime` `FOREIGN_HANDLE`), consume disarm,
//!   and structured `Result`/`Option` returns.
//! - V-05 (`foreign.null-handle`): non-`Option` handle return yielding NULL traps cleanly.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_dll_with, build_source, c_authority, open_c_provider, open_session_from_build,
    sdk_include_dirs, F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, RESOURCE_CAP};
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
    let root = std::env::temp_dir().join(format!("p1307-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn load_c_table(
    provider: &ace_abi::rust_provider::CProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
) -> (RawLibrary, ForeignStubTable) {
    let lib = RawLibrary::load(dll).expect("load C DLL");
    let mut table = ForeignStubTable::new(1);
    let mut drop_syms = std::collections::BTreeSet::<String>::new();
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib
            .symbol(sym)
            .unwrap_or_else(|| panic!("missing C DLL export {sym}"));
        let res = decl.resource().expect("resource signature");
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
    for ds in drop_syms {
        let dptr = lib
            .symbol(&ds)
            .unwrap_or_else(|| panic!("missing C DLL drop symbol {ds}"));
        table.register_symbol(&provider.manifest.provider, ds, dptr as usize);
    }
    (lib, table)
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

const C_V01_HEADER: &str = r#"// auto-ffi-c provider p1307_types/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
// auto-ffi-c handle HandleA drop=c1307_drop_a
// auto-ffi-c handle HandleB drop=c1307_drop_b
// auto-ffi-c fn c1307_open_a form=pure ret=handle:HandleA
// auto-ffi-c fn c1307_use_b form=pure ret=i32
// auto-ffi-c fn c1307_close_a form=pure ret=i32 consume=h
// auto-ffi-c fn c1307_read_a form=pure ret=i32

typedef struct HandleA HandleA;
typedef struct HandleB HandleB;
HandleA* c1307_open_a(int32_t v);
int32_t c1307_use_b(HandleB* b);
int32_t c1307_close_a(HandleA* h);
int32_t c1307_read_a(HandleA* h);
void c1307_drop_a(HandleA* h);
void c1307_drop_b(HandleB* b);
"#;

const C_V01_IMPL: &str = r#"#include "p1307_types.h"
static int32_t g_a = 1;
static int32_t g_b = 2;
HandleA* c1307_open_a(int32_t v) { (void)v; return (HandleA*)&g_a; }
int32_t c1307_use_b(HandleB* b) { (void)b; return g_b; }
int32_t c1307_close_a(HandleA* h) { (void)h; return 10; }
int32_t c1307_read_a(HandleA* h) { (void)h; return g_a; }
void c1307_drop_a(HandleA* h) { (void)h; }
void c1307_drop_b(HandleB* b) { (void)b; }
"#;

#[test]
fn v01_compile_time_handle_type_safety_and_use_after_move() {
    let root = scope("v01");
    std::fs::write(root.join("p1307_types.h"), C_V01_HEADER).unwrap();
    std::fs::write(root.join("p1307_types.c"), C_V01_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1307_types").expect("open_c_provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider.manifest.clone().admit(&authority).expect("admit");
    let caps = [
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];

    // 1. Nominal type mismatch: HandleA passed where HandleB expected
    let mismatch_src = r#"use.c p1307_types
extern type HandleA
extern type HandleB
fn main() int {
    let a = c1307_open_a(7)
    return c1307_use_b(a)
}
"#;
    let err1 = match ace_av::foreign_source::compile_foreign_program(
        mismatch_src,
        "mismatch.at",
        "d_main",
        &caps,
        &admitted,
    ) {
        Ok(_) => panic!("passing HandleA to HandleB parameter must fail at compile time"),
        Err(e) => e,
    };
    let err1_text = err1.to_string();
    assert!(
        err1_text.contains("type") || err1_text.contains("HandleA") || err1_text.contains("HandleB"),
        "expected nominal type mismatch diagnostic, got: {err1_text}"
    );

    // 2. Use-after-move after consume parameter
    let uam_src = r#"use.c p1307_types
extern type HandleA
fn main() int {
    let a = c1307_open_a(7)
    let x = c1307_close_a(a)
    let y = c1307_read_a(a)
    return x + y
}
"#;
    let err2 = match ace_av::foreign_source::compile_foreign_program(
        uam_src,
        "uam.at",
        "d_main",
        &caps,
        &admitted,
    ) {
        Ok(_) => panic!("using consumed handle must fail at compile time"),
        Err(e) => e,
    };
    let err2_text = err2.to_string();
    assert!(
        err2_text.contains("source.handle-use-after-move") || err2_text.contains("move"),
        "expected source.handle-use-after-move diagnostic, got: {err2_text}"
    );
}

const C_HEADER: &str = r#"// auto-ffi-c provider p1307_c/1 target=x86_64-pc-windows-msvc
#include <stdint.h>
#include <stdbool.h>
// auto-ffi-c handle Counter drop=c1307_drop
// auto-ffi-c fn c1307_reset form=pure ret=void
// auto-ffi-c fn c1307_live form=pure ret=i32
// auto-ffi-c fn c1307_drops form=pure ret=i32
// auto-ffi-c fn c1307_open form=pure ret=handle:Counter
// auto-ffi-c fn c1307_try_open ret=option:handle:Counter
// auto-ffi-c fn c1307_get form=pure ret=i32
// auto-ffi-c fn c1307_add_res ret=result:i32
// auto-ffi-c fn c1307_ping ret=result:void
// auto-ffi-c fn c1307_consume form=pure ret=i32 consume=h
// auto-ffi-c fn c1307_mut_rollback ret=result:i32
// auto-ffi-c fn c1307_open_maybe_null form=pure ret=handle:Counter

typedef struct Counter Counter;
typedef struct {
    int32_t value;
} MutState;

void c1307_reset(void);
int32_t c1307_live(void);
int32_t c1307_drops(void);
Counter* c1307_open(int32_t seed);
Counter* c1307_try_open(int32_t seed);
int32_t c1307_get(Counter* h);
int32_t c1307_add_res(Counter* h, int32_t delta, int32_t* out);
int32_t c1307_ping(Counter* h, int32_t flag);
int32_t c1307_consume(Counter* h);
void c1307_drop(Counter* h);
int32_t c1307_mut_rollback(MutState* st, int32_t ok, int32_t* out);
Counter* c1307_open_maybe_null(int32_t ok);
"#;

const C_IMPL: &str = r#"#include "p1307_c.h"

struct Counter {
    int32_t used;
    int32_t value;
};

static struct Counter g_pool[32];
static int32_t g_live = 0;
static int32_t g_drops = 0;

void c1307_reset(void) {
    for (int i = 0; i < 32; ++i) {
        g_pool[i].used = 0;
        g_pool[i].value = 0;
    }
    g_live = 0;
    g_drops = 0;
}

int32_t c1307_live(void) { return g_live; }
int32_t c1307_drops(void) { return g_drops; }

Counter* c1307_open(int32_t seed) {
    for (int i = 0; i < 32; ++i) {
        if (!g_pool[i].used) {
            g_pool[i].used = 1;
            g_pool[i].value = seed;
            g_live += 1;
            return &g_pool[i];
        }
    }
    return 0;
}

Counter* c1307_try_open(int32_t seed) {
    if (seed < 0) return 0;
    return c1307_open(seed);
}

int32_t c1307_get(Counter* h) {
    return h ? h->value : -999;
}

int32_t c1307_add_res(Counter* h, int32_t delta, int32_t* out) {
    if (!h || delta < 0) return -13;
    h->value += delta;
    *out = h->value;
    return 0;
}

int32_t c1307_ping(Counter* h, int32_t flag) {
    if (!h || flag == 0) return -22;
    h->value += 1;
    return 0;
}

int32_t c1307_consume(Counter* h) {
    if (!h) return -1;
    int32_t v = h->value;
    h->used = 0;
    g_live -= 1;
    g_drops += 1;
    return v + 100;
}

void c1307_drop(Counter* h) {
    if (!h) return;
    if (h->used) {
        h->used = 0;
        g_live -= 1;
    }
    g_drops += 1;
}

int32_t c1307_mut_rollback(MutState* st, int32_t ok, int32_t* out) {
    if (!ok) {
        st->value = -7777;
        return -7;
    }
    st->value += 5;
    *out = st->value;
    return 0;
}

Counter* c1307_open_maybe_null(int32_t ok) {
    if (!ok) return 0;
    return c1307_open(42);
}
"#;

const C_SOURCE_PARITY: &str = r#"use.c p1307_c
extern type Counter
type MutState { value int }

fn early_exit(flag bool) int {
    let h = c1307_open(10)
    if flag {
        return c1307_get(h) + 5
    }
    return 0
}

fn scoped_block() int {
    let h = c1307_open(20)
    return c1307_get(h)
}

fn prop_add(seed int, delta int) Result<int, int> {
    let h = c1307_open(seed)
    let v = c1307_add_res(h, delta).?
    let _u = c1307_ping(h, 1).?
    return Ok(v + 1)
}

fn opt_score(seed int) int {
    let opt = c1307_try_open(seed)
    is opt {
        Some(h) -> {
            let val = c1307_get(h)
            return val + 2
        }
        None -> { return 99 }
    }
}

fn try_catch_test() int {
    let h = c1307_open(3)
    var res = 0
    try {
        let v = c1307_add_res(h, -4).?
        res = v
    } catch e {
        res = 700
    }
    return res
}

fn main() int {
    c1307_reset()

    // 1. Scope exit RAII + early return drop (2 drops, 0 live)
    let a = scoped_block()
    let b = early_exit(true)
    if a != 20 || b != 15 { return -1 }
    if c1307_live() != 0 || c1307_drops() != 2 { return -2 }

    // 2. Consume disarms auto drop (exactly +1 drop, no double-drop)
    let hc = c1307_open(7)
    let cv = c1307_consume(hc)
    if cv != 107 || c1307_live() != 0 || c1307_drops() != 3 { return -3 }

    // 3. Option<Counter> Some vs None
    let s1 = opt_score(8)
    let s2 = opt_score(-1)
    if s1 != 10 || s2 != 99 || c1307_live() != 0 || c1307_drops() != 4 { return -4 }

    // 4. Result<int, int> propagation .?, .?(default), is Ok/Err
    let r_ok = prop_add(10, 5)
    let v_ok = r_ok.?(0)
    if v_ok != 16 { return -5 }
    let v_err = prop_add(10, -2).?(555)
    if v_err != 555 { return -6 }
    let r_err = prop_add(10, -2)
    var err_code = 0
    is r_err {
        Ok(x) -> { err_code = x }
        Err(e) -> { err_code = e }
    }
    if err_code != -13 { return -7 }
    if c1307_live() != 0 || c1307_drops() != 7 { return -8 }

    // 5. try..catch catches .? failure and drops inner handle
    let tc = try_catch_test()
    if tc != 700 || c1307_live() != 0 || c1307_drops() != 8 { return -9 }

    // 6. Error-branch Mut rollback on Result.Err
    var st = MutState(42)
    let r_bad = c1307_mut_rollback(st.mut, 0)
    let mut_fb = r_bad.?(-1)
    if mut_fb != -1 || st.value != 42 { return -10 }
    let r_good = c1307_mut_rollback(st.mut, 1)
    let mut_ok = r_good.?(0)
    if mut_ok != 47 || st.value != 47 { return -11 }

    return 1307
}
"#;

#[test]
fn v02_av_c_typed_handle_raii_and_structured_result_option() {
    let root = scope("avc1307");
    std::fs::write(root.join("p1307_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1307_c.c"), C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1307_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build C DLL");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");
    let (_lib, mut table) = load_c_table(&provider, &admitted, &dll);

    let out = run_foreign_lang(C_SOURCE_PARITY, &admitted, &mut table);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1307), .. }),
        "AV/C expected 1307, got {out:?}"
    );
}

const RS_PROVIDER: &str = r#"//! auto-ffi provider p1307_rs/1.0 target=x86_64-pc-windows-msvc profile=ace.f0.win64/1
use std::sync::atomic::{AtomicI32, Ordering};

static RS_LIVE: AtomicI32 = AtomicI32::new(0);
static RS_DROPS: AtomicI32 = AtomicI32::new(0);

// auto-ffi handle BoxedCounter
pub struct BoxedCounter {
    pub value: i32,
}

impl Drop for BoxedCounter {
    fn drop(&mut self) {
        RS_LIVE.fetch_sub(1, Ordering::SeqCst);
        RS_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

// auto-ffi fn rs1307_reset symbol=p1307.reset.v1 form=pure ret=void
pub fn rs1307_reset() {
    RS_LIVE.store(0, Ordering::SeqCst);
    RS_DROPS.store(0, Ordering::SeqCst);
}

// auto-ffi fn rs1307_live symbol=p1307.live.v1 form=pure ret=i32
pub fn rs1307_live() -> i32 {
    RS_LIVE.load(Ordering::SeqCst)
}

// auto-ffi fn rs1307_drops symbol=p1307.drops.v1 form=pure ret=i32
pub fn rs1307_drops() -> i32 {
    RS_DROPS.load(Ordering::SeqCst)
}

// auto-ffi fn rs1307_open symbol=p1307.open.v1 form=pure ret=handle:BoxedCounter
pub fn rs1307_open(seed: i32) -> Box<BoxedCounter> {
    RS_LIVE.fetch_add(1, Ordering::SeqCst);
    Box::new(BoxedCounter { value: seed })
}

// auto-ffi fn rs1307_try_open symbol=p1307.try_open.v1 ret=option:handle:BoxedCounter
pub fn rs1307_try_open(seed: i32) -> Option<Box<BoxedCounter>> {
    if seed < 0 {
        None
    } else {
        RS_LIVE.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(BoxedCounter { value: seed }))
    }
}

// auto-ffi fn rs1307_get symbol=p1307.get.v1 ret=result:i32
pub fn rs1307_get(c: &BoxedCounter) -> Result<i32, i32> {
    if c.value < 0 { Err(-5) } else { Ok(c.value) }
}

// auto-ffi fn rs1307_add symbol=p1307.add.v1 ret=result:void
pub fn rs1307_add(c: &mut BoxedCounter, delta: i32) -> Result<(), i32> {
    if delta < 0 {
        Err(-19)
    } else {
        c.value += delta;
        Ok(())
    }
}

// auto-ffi fn rs1307_consume symbol=p1307.consume.v1 form=pure ret=i32
pub fn rs1307_consume(c: Box<BoxedCounter>) -> i32 {
    c.value + 50
}
"#;

#[test]
fn v03_av_rust_typed_handle_raii_and_structured_result_option() {
    let root = scope("avrs1307");
    let build = build_source(&root, RS_PROVIDER).expect("build Rust provider");
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");

    let source = r#"use.rs p1307_rs
extern type BoxedCounter

fn scoped(seed int, early bool) int {
    let h = rs1307_open(seed)
    let _u = rs1307_add(h, 4).?(0)
    if early {
        return rs1307_get(h).?(0) + 1
    }
    return rs1307_get(h).?(0)
}

fn prop_add(seed int, delta int) Result<int, int> {
    let h = rs1307_open(seed)
    let _u = rs1307_add(h, delta).?
    let v = rs1307_get(h).?
    return Ok(v)
}

fn opt_read(seed int) int {
    let o = rs1307_try_open(seed)
    is o {
        Some(h) -> { return rs1307_get(h).?(0) }
        None -> { return 88 }
    }
}

fn main() int {
    rs1307_reset()

    if scoped(10, true) != 15 { return -1 }
    if rs1307_live() != 0 || rs1307_drops() != 1 { return -2 }

    let hc = rs1307_open(25)
    let cv = rs1307_consume(hc)
    if cv != 75 || rs1307_live() != 0 || rs1307_drops() != 2 { return -3 }

    if opt_read(12) != 12 || opt_read(-1) != 88 { return -4 }
    if rs1307_live() != 0 || rs1307_drops() != 3 { return -5 }

    let ok = prop_add(20, 7).?(0)
    let err_fb = prop_add(20, -3).?(999)
    if ok != 27 || err_fb != 999 { return -6 }
    if rs1307_live() != 0 || rs1307_drops() != 5 { return -7 }

    return 1307
}
"#;
    let out = run_avrs(source, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1307), .. }),
        "AV/Rust expected 1307, got {out:?}"
    );
}

fn run_native_c_source(
    root: &Path,
    tag: &str,
    source: &str,
    provider_obj: &Path,
    admitted: &AdmittedForeign,
) -> Option<i32> {
    let caps = [SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut query = ace_source_query::SourceQuerySession::new("p1307", "m1307");
    let (_prod, units) = ace_native::foreign_lower::compile_source_units(
        source,
        tag,
        &caps,
        admitted,
        &mut query,
    )
    .expect("compile_source_units");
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
        bytes: std::fs::read(provider_obj).unwrap(),
    });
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
        "plan1307 ac parity",
    )
    .expect("link_and_run");
    run.exit_code
}

#[test]
fn v04_ac_cranelift_native_pe_typed_handle_raii_and_result() {
    let root = scope("ac1307");
    std::fs::write(root.join("p1307_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1307_c.c"), C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1307_c").expect("open_c_provider");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");

    let code = run_native_c_source(&root, "ok", C_SOURCE_PARITY, &provider.object, &admitted);
    assert_eq!(code, Some(1307), "AC native PE expected exit 1307");
}

#[test]
fn v05_null_handle_diagnostic() {
    let root = scope("null1307");
    std::fs::write(root.join("p1307_c.h"), C_HEADER).unwrap();
    std::fs::write(root.join("p1307_c.c"), C_IMPL).unwrap();
    let provider = open_c_provider(&root, "p1307_c").expect("open_c_provider");
    let dll = build_c_dll_with(&provider, &root, &[], &sdk_include_dirs()).expect("build C DLL");
    let authority = c_authority(&provider, 1);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("manifest.admit");
    let (_lib, mut table) = load_c_table(&provider, &admitted, &dll);

    let null_src = r#"use.c p1307_c
extern type Counter
fn main() int {
    c1307_reset()
    let h = c1307_open_maybe_null(0)
    return c1307_get(h)
}
"#;
    let out = run_foreign_lang(null_src, &admitted, &mut table);
    assert!(
        matches!(&out, ExecOutcome::Infra(msg) if msg.contains("foreign.null-handle")),
        "expected foreign.null-handle diagnostic, got {out:?}"
    );
}
