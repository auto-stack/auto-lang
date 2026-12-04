//! PLAN-975 T-02 — the sqlite `:memory:` leg on the 967 pinned-provider
//! lane (S2 selection, T-01 freeze): the SAME content-pinned SQLite
//! 3.46.0 amalgamation provider, opened with the `:memory:` path — no
//! host file, no 973 dependency. Independent oracle: the SUM is
//! computed by hand (4+5=9) AND cross-checked against a standalone
//! cl-built exe from the same amalgamation running the SAME statements
//! in its own private :memory: database. Negatives: not-open exec
//! refusal, double close.
//!
//! The Auto-side API face (the second case): the tracked
//! `stdlib/ace/std/sqlite.at` module (verbatim, PLAN-1041 inline)
//! driving the REAL pinned-provider DLL through the delivered AV
//! foreign lane (`use.c` admission + the stub table). The console
//! serving lane has no foreign dispatch today — the named seam; it
//! follows 973's io assembly.
#![cfg(windows)]
use std::path::PathBuf;

use ace_abi::rust_provider::{
    build_c_dll_with, build_c_oracle, c_authority, compile_c_unit, locate_pinned_sqlite,
    open_c_provider, p967_sqlite_header, p967_sqlite_source, sdk_include_dirs, stage_pinned_sqlite,
    verify_sqlite_pin, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, TrapKind};
use ace_av_core::foreign_exec::{ForeignCallable, ForeignStub, ForeignStubTable};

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
    let root = std::env::temp_dir().join(format!("p975-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

/// fallible-status raw call helper (the F0 physical frame):
/// (out-ptr path, len) -> Err(raw_status) | Ok(out_value)
fn call_view(lib: &RawLibrary, name: &str, arg: &[u8]) -> Result<i32, i32> {
    let ptr = lib.symbol(name).expect("symbol");
    let f: extern "C" fn(*const u8, u64, *mut i32) -> i32 = unsafe { std::mem::transmute(ptr) };
    let mut out = 0i32;
    let status = f(arg.as_ptr(), arg.len() as u64, &mut out);
    if status != 0 {
        Err(status)
    } else {
        Ok(out)
    }
}

fn call_ack(lib: &RawLibrary, name: &str) -> Result<i32, i32> {
    let ptr = lib.symbol(name).expect("symbol");
    let f: extern "C" fn(*const u8, u64, *mut i32) -> i32 = unsafe { std::mem::transmute(ptr) };
    let mut out = 0i32;
    let ack = b"ack";
    let status = f(ack.as_ptr(), ack.len() as u64, &mut out);
    if status != 0 {
        Err(status)
    } else {
        Ok(out)
    }
}

#[test]
fn db975_sqlite_memory_leg_on_pinned_provider() {
    let root = scope("db-mem");
    let sqlite_346 = locate_pinned_sqlite("3.46.0")
        .expect("pinned SQLite 3.46.0 required in cargo registry (missing pin cannot PASS)");
    verify_sqlite_pin(&sqlite_346, "3.46.0").expect("the staged pin matches by content");

    // the clean provider project (dep + provider only)
    let proj = root.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("p967_sqlite.h"), p967_sqlite_header()).unwrap();
    std::fs::write(proj.join("p967_sqlite.c"), p967_sqlite_source()).unwrap();
    stage_pinned_sqlite(&proj, &sqlite_346).expect("stages the pinned amalgamation");
    let provider = open_c_provider(&proj, "p967_sqlite").expect("imports");
    let sqlite_obj =
        compile_c_unit(&root, &proj.join("sqlite3.c")).expect("the amalgamation compiles once");
    let dll = build_c_dll_with(
        &provider,
        &root,
        &[sqlite_obj.clone(), proj.join("sqlite3.h")],
        &sdk_include_dirs(),
    )
    .expect("the provider+amalgamation DLL builds");
    let lib = RawLibrary::load(&dll).expect("the DLL loads");

    // ---- negatives FIRST: exec before open = named -1 (not-open)
    let exec_before = call_view(&lib, "p967_exec", b"SELECT 1");
    assert_eq!(exec_before, Err(-1), "exec before open -> not-open");

    // ---- the :memory: roundtrip (hand oracle 4+5=9)
    let mem = b":memory:";
    let opened = call_view(&lib, "p967_open", mem);
    assert_eq!(opened, Ok(1), ":memory: open succeeds");
    let created = call_view(
        &lib,
        "p967_exec",
        b"CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);",
    );
    // sqlite3_changes counts the MOST RECENT statement only: the second
    // INSERT changed 1 row (the CREATE before it changed 0)
    assert_eq!(created, Ok(1), "changes = last statement's rows (1)");
    let summed = call_view(&lib, "p967_query_i32", b"SELECT SUM(a) FROM t");
    assert_eq!(summed, Ok(9), "hand oracle: SUM(4,5) = 9");
    let closed = call_ack(&lib, "p967_close");
    // the close fn's `out` view carries its own status word (1 = closed)
    assert_eq!(closed, Ok(1), "close acks with out=1");
    // double close = named -1 (not-open)
    let double = call_ack(&lib, "p967_close");
    assert_eq!(double, Err(-1), "double close -> not-open");

    // ---- INDEPENDENT oracle: a standalone exe from the same pinned
    // amalgamation, its OWN :memory: database, same statements
    let oracle_src = r#"
#include "sqlite3.h"
#include <stdio.h>
int main(void) {
    sqlite3* db = 0;
    if (sqlite3_open(":memory:", &db) != SQLITE_OK) { return 1; }
    sqlite3_exec(db, "CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);", 0, 0, 0);
    sqlite3_stmt* st = 0;
    sqlite3_prepare_v2(db, "SELECT SUM(a) FROM t", -1, &st, 0);
    sqlite3_step(st);
    printf("sum=%d\n", sqlite3_column_int(st, 0));
    sqlite3_finalize(st);
    sqlite3_close(db);
    return 0;
}
"#;
    let oracle_exe = build_c_oracle(
        &root,
        oracle_src,
        &[sqlite_obj, sqlite_346.join("sqlite3.h")],
    )
    .expect("the oracle builds");
    let mut cmd = std::process::Command::new(&oracle_exe);
    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        std::time::Duration::from_secs(60),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .expect("oracle spawn");
    assert_eq!(run.exit_code, Some(0));
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        out.contains("sum=9"),
        "the independent oracle agrees: {out}"
    );
}

// ---- the Auto-side sqlite.* API face: `stdlib/ace/std/sqlite.at`
// (verbatim) over the REAL pinned-provider DLL through the AV foreign
// lane — the delivered `use.c` admission + stub-table dispatch. ----

/// The delivered AV foreign pipeline (the 967 T-15 shape): text-record
/// product with the admitted environment → lower → verify → abc →
/// admit → execute against the stub table.
fn run_p975(
    source: &str,
    table: &mut ForeignStubTable,
    environment: &ace_foreign_contract::manual::AdmittedForeign,
) -> ExecOutcome {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let mut query = ace_source_query::SourceQuerySession::new("p975auto", "m975auto");
    query.set_foreign(Some(environment.clone()));
    let product = ace_source_query::compile_text_record_product(
        source, "p975auto", &caps, "p975auto", "m975auto", &mut query,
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
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("authorized run")
    .0
}

#[test]
fn db975_auto_sqlite_api_face_on_av_foreign_lane() {
    let root = scope("db-auto");
    let sqlite_346 = locate_pinned_sqlite("3.46.0")
        .expect("pinned SQLite 3.46.0 required in cargo registry (missing pin cannot PASS)");
    verify_sqlite_pin(&sqlite_346, "3.46.0").expect("the staged pin matches by content");

    // the clean provider project + the once-compiled amalgamation object
    let proj = root.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("p967_sqlite.h"), p967_sqlite_header()).unwrap();
    std::fs::write(proj.join("p967_sqlite.c"), p967_sqlite_source()).unwrap();
    stage_pinned_sqlite(&proj, &sqlite_346).expect("stages the pinned amalgamation");
    let provider = open_c_provider(&proj, "p967_sqlite").expect("imports");
    let sqlite_obj =
        compile_c_unit(&root, &proj.join("sqlite3.c")).expect("the amalgamation compiles once");
    let dll = build_c_dll_with(
        &provider,
        &root,
        &[sqlite_obj, proj.join("sqlite3.h")],
        &sdk_include_dirs(),
    )
    .expect("the provider+amalgamation DLL builds");
    let lib = RawLibrary::load(&dll).expect("the DLL loads");

    // admit + bind: every frozen p967 frame is a fallible view frame
    let authority = c_authority(&provider, 1);
    let environment = provider.manifest.clone().admit(&authority).expect("admits");
    let mut table = ForeignStubTable::new(1);
    for decl in environment.source_declarations_ref() {
        let symbol = decl.function.symbol.as_str();
        if !symbol.starts_with("p967_") || !decl.is_fallible() {
            continue;
        }
        let callable = unsafe {
            ForeignCallable::FallibleOutI32(std::mem::transmute::<
                _,
                unsafe extern "C" fn(*const u8, u64, *mut i32) -> i32,
            >(lib.symbol(symbol).expect("export")))
        };
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable,
                frame: false,
            })
            .unwrap();
    }
    assert_eq!(table.entries().len(), 4, "the four frozen frames are bound");
    assert_eq!(table.callee_count(), 0, "nothing dispatched yet");

    // the tracked stdlib module, VERBATIM, on the foreign lane
    let stdlib_sqlite = include_str!("../../../../../../stdlib/ace/std/sqlite.at");

    // ---- negative 1 FIRST (g_db == 0 on a fresh DLL): exec before
    // open traps with the lane's named ForeignStatus (not-open)
    let neg1 = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{ return sqlite_exec("SELECT 1") }}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(
            &neg1,
            ExecOutcome::Trap {
                kind: TrapKind::ForeignStatus,
                ..
            }
        ),
        "exec before open -> ForeignStatus trap, got {neg1:?}"
    );

    // ---- the wrapper face roundtrip + V-02 explicit rollback:
    // open/exec/query, then BEGIN; INSERT 100; ROLLBACK -> reads original SUM=9, COUNT=2
    let ok = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    let o = sqlite_open_memory()
    if o != 1 {{ return 100 + o }}
    let c = sqlite_exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);")
    if c != 1 {{ return 200 + c }}
    let s = sqlite_query_int("SELECT SUM(a) FROM t")
    if s != 9 {{ return 300 + s }}
    let n = sqlite_query_int("SELECT COUNT(*) FROM t")
    if n != 2 {{ return 400 + n }}
    let rb = sqlite_exec("BEGIN; INSERT INTO t VALUES (100); ROLLBACK;")
    if rb != 1 {{ return 450 + rb }}
    let s2 = sqlite_query_int("SELECT SUM(a) FROM t")
    if s2 != 9 {{ return 460 + s2 }}
    let n2 = sqlite_query_int("SELECT COUNT(*) FROM t")
    if n2 != 2 {{ return 470 + n2 }}
    let cl = sqlite_close()
    if cl != 1 {{ return 500 + cl }}
    return s2
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(
            &ok,
            ExecOutcome::Success {
                value: ace_av_core::contract::Value::I32(9),
                ..
            }
        ),
        "the sqlite_* wrapper face roundtrip returns the hand oracle 9, got {ok:?}"
    );

    // ---- V-02 failure-rollback: fail inside transaction -> ForeignStatus trap,
    // then ROLLBACK on live handle restores pre-tx SUM=9, COUNT=2
    let tx_fail = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    let o = sqlite_open_memory()
    if o != 1 {{ return 1 }}
    let _seed = sqlite_exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5); BEGIN; INSERT INTO t VALUES (50);")
    return sqlite_exec("INSERT INTO missing_tbl VALUES (1)")
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(
            &tx_fail,
            ExecOutcome::Trap {
                kind: TrapKind::ForeignStatus,
                ..
            }
        ),
        "failing statement inside tx -> ForeignStatus trap, got {tx_fail:?}"
    );
    let tx_rollback = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    let rb = sqlite_exec("ROLLBACK")
    if rb != 1 {{ return 10 + rb }}
    let s = sqlite_query_int("SELECT SUM(a) FROM t")
    if s != 9 {{ return 20 + s }}
    let n = sqlite_query_int("SELECT COUNT(*) FROM t")
    if n != 2 {{ return 30 + n }}
    let cl = sqlite_close()
    if cl != 1 {{ return 40 + cl }}
    return s
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(
            &tx_rollback,
            ExecOutcome::Success {
                value: ace_av_core::contract::Value::I32(9),
                ..
            }
        ),
        "rollback after SQL failure must preserve original SUM=9, got {tx_rollback:?}"
    );

    // ---- negative 2: double close traps (not-open after a real close)
    let neg2 = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    let o = sqlite_open_memory()
    if o != 1 {{ return 1 }}
    let a = sqlite_close()
    if a != 1 {{ return 2 }}
    let b = sqlite_close()
    return b
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(
            &neg2,
            ExecOutcome::Trap {
                kind: TrapKind::ForeignStatus,
                ..
            }
        ),
        "double close -> ForeignStatus trap, got {neg2:?}"
    );
    assert_eq!(
        table.callee_count(),
        19,
        "real dispatches: 1 (neg1 exec) + 8 (ok + rollback) + 3 (tx_fail) + 4 (tx_rollback) + 3 (neg2)"
    );

    // ---- the seam negative: WITHOUT `use.c p967_sqlite` the wrapper's
    // provider calls must be a NAMED compile rejection — the sqlite_*
    // face has no builtin resolution (no silent host fallback)
    let mut query = ace_source_query::SourceQuerySession::new("p975neg", "m975neg");
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let rejected = match ace_source_query::compile_text_record_product(
        &format!(
            r#"{stdlib_sqlite}
fn main() int {{ return sqlite_open_memory() }}"#
        ),
        "p975neg",
        &caps,
        "p975neg",
        "m975neg",
        &mut query,
    ) {
        Ok(_) => panic!("no provider admission -> the wrapper must not compile"),
        Err(ds) => ds,
    };
    assert!(
        !rejected.is_empty() && rejected.iter().all(|d| !d.code.is_empty()),
        "a named diagnostic, got {rejected:?}"
    );
}

// ---------------------------------------------------------------------------
// PLAN-975 T-03 MODULE leg (post IF-1064-MODULE): the canonical pub-fn
// sqlite.at now ALSO serves the packages module face — it parses as a
// package module with exactly the 5 pub exports, and a pub-stripped
// mirror is visibility-RED. Provider EXECUTION (p967_*) stays on the
// foreign lane (db975 above) — foreign declarations on package modules
// are the named 1043 remainder.
// ---------------------------------------------------------------------------
#[test]
fn db975_sqlite_at_packages_module_face() {
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::{
        parse_package_source, PackageModuleInput, PACKAGES_CAPABILITY,
    };
    use ace_source_query::modules::packages::compile_package_product;

    let sqlite_at = include_str!("../../../../../../stdlib/ace/std/sqlite.at");
    let caps = [PACKAGES_CAPABILITY.to_string()];
    let m = parse_package_source(sqlite_at, &caps, FrontBudget::WORK_OWNED_64MIB)
        .expect("the canonical pub-fn sqlite.at parses as a package module");
    let mut exports: Vec<&String> = m.exports.iter().collect();
    exports.sort();
    assert_eq!(
        exports,
        vec![
            &"sqlite_close".to_string(),
            &"sqlite_exec".to_string(),
            &"sqlite_open".to_string(),
            &"sqlite_open_memory".to_string(),
            &"sqlite_query_int".to_string(),
        ],
        "exactly the 5 pub exports"
    );

    // the pub-stripped mirror is visibility-RED (the 删pub tamper)
    let mirror = sqlite_at.replace("pub fn sqlite_", "fn sqlite_");
    let err = match compile_package_product(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "sqlited".into(),
                source: mirror,
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: "use app.sqlited.sqlite_open_memory\npub fn main() int { return 1 }".into(),
                provider: None,
            },
        ],
        "app::main",
        &caps,
        FrontBudget::WORK_OWNED_64MIB,
    ) {
        Ok(_) => panic!("the pub-stripped mirror must be visibility-RED"),
        Err(ds) => ds,
    };
    assert!(
        err.iter()
            .any(|d| d.diagnostic.code == "source.module-private"),
        "named module-private, got {:?}",
        err.iter()
            .map(|d| d.diagnostic.code.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn db975_sqlite_file_persistence_rollback_and_ac_native_pe() {
    let root = scope("db-file-ac");
    let sqlite_346 = locate_pinned_sqlite("3.46.0")
        .expect("pinned SQLite 3.46.0 required in cargo registry (missing pin cannot PASS)");
    verify_sqlite_pin(&sqlite_346, "3.46.0").expect("the staged pin matches by content");

    let proj = root.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("p967_sqlite.h"), p967_sqlite_header()).unwrap();
    std::fs::write(proj.join("p967_sqlite.c"), p967_sqlite_source()).unwrap();
    stage_pinned_sqlite(&proj, &sqlite_346).expect("stages the pinned amalgamation");
    let provider = open_c_provider(&proj, "p967_sqlite").expect("imports");
    let sqlite_obj =
        compile_c_unit(&root, &proj.join("sqlite3.c")).expect("the amalgamation compiles once");
    let dll = build_c_dll_with(
        &provider,
        &root,
        &[sqlite_obj, proj.join("sqlite3.h")],
        &sdk_include_dirs(),
    )
    .expect("the provider+amalgamation DLL builds");
    let import_lib = dll.with_extension("lib");
    assert!(import_lib.is_file(), "p967_sqlite DLL import lib exists");

    let authority = c_authority(&provider, 1);
    let environment = provider.manifest.clone().admit(&authority).expect("admits");
    let stdlib_sqlite = include_str!("../../../../../../stdlib/ace/std/sqlite.at");

    // 1. AV file-backed persistence + reopen + rollback
    let lib = RawLibrary::load(&dll).expect("the DLL loads");
    let mut table = ForeignStubTable::new(1);
    for decl in environment.source_declarations_ref() {
        let symbol = decl.function.symbol.as_str();
        if !symbol.starts_with("p967_") || !decl.is_fallible() {
            continue;
        }
        let callable = unsafe {
            ForeignCallable::FallibleOutI32(std::mem::transmute::<
                _,
                unsafe extern "C" fn(*const u8, u64, *mut i32) -> i32,
            >(lib.symbol(symbol).expect("export")))
        };
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable,
                frame: false,
            })
            .unwrap();
    }
    let av_db = root.join("p1224_av.db");
    let av_db_s = av_db.to_string_lossy().replace('\\', "/");
    let av_seed = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{av_db_s}") != 1 {{ return 10 }}
    if sqlite_exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);") != 1 {{ return 20 }}
    if sqlite_close() != 1 {{ return 30 }}
    return 42
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(av_seed, ExecOutcome::Success { value: ace_av_core::contract::Value::I32(42), .. }),
        "AV file seed failed: {av_seed:?}"
    );
    assert!(av_db.is_file(), "AV created SQLite file on disk");

    let av_reopen = run_p975(
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{av_db_s}") != 1 {{ return 10 }}
    if sqlite_query_int("SELECT SUM(a) FROM t") != 9 {{ return 20 }}
    if sqlite_exec("BEGIN; INSERT INTO t VALUES (100); ROLLBACK;") != 1 {{ return 30 }}
    if sqlite_query_int("SELECT SUM(a) FROM t") != 9 {{ return 40 }}
    if sqlite_close() != 1 {{ return 50 }}
    return 9
}}"#
        ),
        &mut table,
        &environment,
    );
    assert!(
        matches!(av_reopen, ExecOutcome::Success { value: ace_av_core::contract::Value::I32(9), .. }),
        "AV file reopen failed: {av_reopen:?}"
    );

    // 2. Real AC native PE execution with stdlib/ace/std/sqlite.at + pinned p967_sqlite DLL
    let run_ac_sqlite = |tag: &str, src: &str, expect_exit: i32| {
        let mut session = ace_source_query::SourceQuerySession::new("p1224db", "m1224db");
        let caps = [
            ace_foreign_contract::manual::SOURCE_CAP.to_string(),
            ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ];
        let (_prod, units) = ace_native::foreign_lower::compile_source_units(
            src,
            "db975nat",
            &caps,
            &environment,
            &mut session,
        )
        .expect("compile_source_units");
        let run_dir = root.join(tag);
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::copy(&dll, run_dir.join(dll.file_name().unwrap())).unwrap();
        let mut objs = Vec::new();
        let mut entry_sym: Option<String> = None;
        for (i, u) in units.iter().enumerate() {
            let obj = ace_native::emit::emit_foreign_unit_coff(u, &environment)
                .expect("emit_foreign_unit_coff");
            if u.funcs[0].name == "d_main" {
                entry_sym = Some(obj.symbol.clone());
            }
            objs.push((i, obj));
        }
        let entry_sym = entry_sym.expect("d_main unit present");
        let wrapper = ace_native::emit::emit_wrapper_coff(&entry_sym).expect("wrapper");
        let inputs: Vec<ace_native::link_driver::ObjectInput> = objs
            .into_iter()
            .map(|(i, o)| ace_native::link_driver::ObjectInput {
                name: format!("u{i}"),
                bytes: o.bytes,
            })
            .collect();
        let linked = ace_native::link_driver::link_only(
            &inputs,
            &wrapper,
            "ac_start",
            &run_dir,
            &[import_lib.clone()],
            "plan1224 sqlite ac",
        )
        .expect("link");
        let out = std::process::Command::new(&linked.exe_path)
            .current_dir(&run_dir)
            .output()
            .expect("run ac sqlite PE");
        assert_eq!(out.status.code(), Some(expect_exit), "{tag}: exit={:?}", out.status.code());
    };

    // AC :memory: roundtrip + rollback
    run_ac_sqlite(
        "ac_mem",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open_memory() != 1 {{ return 10 }}
    if sqlite_exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);") != 1 {{ return 20 }}
    if sqlite_query_int("SELECT SUM(a) FROM t") != 9 {{ return 30 }}
    if sqlite_exec("BEGIN; INSERT INTO t VALUES (100); ROLLBACK;") != 1 {{ return 40 }}
    let s = sqlite_query_int("SELECT SUM(a) FROM t")
    if sqlite_close() != 1 {{ return 50 }}
    return s
}}"#
        ),
        9,
    );

    // AC file-backed persistence across separate PE processes + rollback + failing-tx trap
    let ac_db = root.join("p1224_ac.db");
    let ac_db_s = ac_db.to_string_lossy().replace('\\', "/");
    run_ac_sqlite(
        "ac_file_seed",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{ac_db_s}") != 1 {{ return 10 }}
    if sqlite_exec("CREATE TABLE t(a INTEGER); INSERT INTO t VALUES (4); INSERT INTO t VALUES (5);") != 1 {{ return 20 }}
    if sqlite_close() != 1 {{ return 30 }}
    return 42
}}"#
        ),
        42,
    );
    assert!(ac_db.is_file(), "AC PE created SQLite file on disk");

    // Process 2: reopen, run tx + ROLLBACK, verify SUM=9 and COUNT=2
    run_ac_sqlite(
        "ac_file_reopen",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{ac_db_s}") != 1 {{ return 10 }}
    if sqlite_query_int("SELECT SUM(a) FROM t") != 9 {{ return 20 }}
    if sqlite_query_int("SELECT COUNT(*) FROM t") != 2 {{ return 30 }}
    if sqlite_exec("BEGIN; INSERT INTO t VALUES (100); ROLLBACK;") != 1 {{ return 40 }}
    if sqlite_query_int("SELECT SUM(a) FROM t") != 9 {{ return 50 }}
    if sqlite_close() != 1 {{ return 60 }}
    return 9
}}"#
        ),
        9,
    );

    // Process 3: failing SQL inside tx traps with exit 70 without committing
    run_ac_sqlite(
        "ac_file_tx_fail",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{ac_db_s}") != 1 {{ return 10 }}
    let _s = sqlite_exec("BEGIN; INSERT INTO t VALUES (50);")
    return sqlite_exec("INSERT INTO missing_tbl VALUES (1)")
}}"#
        ),
        70,
    );

    // Process 4: reopen after tx_fail confirms uncommitted 50 was rolled back on close/recovery
    run_ac_sqlite(
        "ac_file_verify_after_fail",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    if sqlite_open("{ac_db_s}") != 1 {{ return 10 }}
    let s = sqlite_query_int("SELECT SUM(a) FROM t")
    if sqlite_close() != 1 {{ return 20 }}
    return s
}}"#
        ),
        9,
    );

    // Negative controls on AC native PE: missing directory open -> exit 70, no file created
    let bad_dir = root.join("no_such_dir_1224");
    let bad_db = bad_dir.join("bad.db");
    let bad_db_s = bad_db.to_string_lossy().replace('\\', "/");
    run_ac_sqlite(
        "ac_file_bad_path",
        &format!(
            r#"use.c p967_sqlite
{stdlib_sqlite}
fn main() int {{
    return sqlite_open("{bad_db_s}")
}}"#
        ),
        70,
    );
    assert!(!bad_dir.exists(), "failed open must not create missing dir");
}
