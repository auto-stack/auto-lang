//! PLAN-1301: 4-backend end-to-end `std.sqlite` conformance (`AV`, `AC`, `A2R`, `A2PY`):
//! - V-01: AV multi-connection isolation, parameterized `bind_int`/`bind_text`/`bind_null`
//!   SQL-injection safety, multi-row cursor + `sqlite_column_text`, `BEGIN`/`ROLLBACK`/`COMMIT`,
//!   file persistence + reopen, missing provider `-99`, and missing `CAP_SQLITE` grant.
//! - V-02: AC standalone Windows PE via `AUTO_STDLIB_NATIVE_DIR`, zero-env `AppSibling`
//!   (`stage_for_app_output`), and `-99` negative control without provider.
//! - V-03: A2R (`rustc`) and A2PY (`python` `sqlite3`) execution parity on the same SQLite flow.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/sqlite1301/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn prepared_sqlite_provider_dll() -> PathBuf {
    if let Some(p) = std::env::var_os("ACE_SQLITE_PROVIDER_DLL") {
        let p = PathBuf::from(p);
        assert!(p.is_file(), "ACE_SQLITE_PROVIDER_DLL missing at {}", p.display());
        return p;
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["../../target/debug", "../../target/debug/deps"] {
        let cand = manifest_dir.join(sub).join("ace_std_sqlite.dll");
        if cand.is_file() {
            return cand;
        }
    }
    panic!("prepared ace_std_sqlite.dll missing (run `cargo build -p ace-sqlite-provider`)");
}

fn compile_sys_sqlite_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "sysplat_sqlite" | "sqlite"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn full_sqlite_grants() -> Vec<String> {
    vec![
        "platform.mem".into(),
        "platform.sqlite".into(),
    ]
}

fn sqlite_core_source(db_file: &str) -> String {
    format!(
        r#"use std.sqlite.SQLITE_DONE
use std.sqlite.SQLITE_ROW
use std.sqlite.SQLITE_TYPE_INT
use std.sqlite.SQLITE_TYPE_NULL
use std.sqlite.SQLITE_TYPE_TEXT
use std.sqlite.sqlite_bind_int
use std.sqlite.sqlite_bind_null
use std.sqlite.sqlite_bind_text
use std.sqlite.sqlite_close
use std.sqlite.sqlite_column_count
use std.sqlite.sqlite_column_int
use std.sqlite.sqlite_column_text
use std.sqlite.sqlite_column_type
use std.sqlite.sqlite_exec
use std.sqlite.sqlite_finalize
use std.sqlite.sqlite_last_error
use std.sqlite.sqlite_open
use std.sqlite.sqlite_open_memory
use std.sqlite.sqlite_prepare
use std.sqlite.sqlite_reset
use std.sqlite.sqlite_step

fn main() int {{
    let db1 = sqlite_open_memory()
    let db2 = sqlite_open_memory()
    if (db1 <= 0 || db2 <= 0 || db1 == db2) {{ return 1 }}

    if (sqlite_exec(db1, "CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT, note TEXT);") != 0) {{ return 2 }}
    if (sqlite_exec(db2, "CREATE TABLE t(id INTEGER PRIMARY KEY, val INT); INSERT INTO t VALUES (1, 99);") < 0) {{ return 3 }}

    // Parameterized insert with SQL injection payload
    let ins = sqlite_prepare(db1, "INSERT INTO t VALUES (?1, ?2, ?3);")
    if (ins <= 0) {{ return 4 }}
    let evil = "alice'; DROP TABLE t;--"
    if (sqlite_bind_int(ins, 1, 7) != 0 || sqlite_bind_text(ins, 2, evil.clone()) != 0 || sqlite_bind_null(ins, 3) != 0) {{ return 5 }}
    if (sqlite_step(ins) != SQLITE_DONE()) {{ return 6 }}
    if (sqlite_reset(ins) != 0) {{ return 7 }}
    if (sqlite_bind_int(ins, 1, 8) != 0 || sqlite_bind_text(ins, 2, "bob") != 0 || sqlite_bind_text(ins, 3, "ok") != 0) {{ return 8 }}
    if (sqlite_step(ins) != SQLITE_DONE()) {{ return 9 }}
    if (sqlite_finalize(ins) != 0) {{ return 10 }}

    // Query db1 multi-row + column types + text
    let sel = sqlite_prepare(db1, "SELECT id, name, note FROM t ORDER BY id;")
    if (sel <= 0) {{ return 11 }}
    if (sqlite_step(sel) != SQLITE_ROW()) {{ return 12 }}
    if (sqlite_column_count(sel) != 3) {{ return 13 }}
    if (sqlite_column_type(sel, 0) != SQLITE_TYPE_INT() || sqlite_column_type(sel, 1) != SQLITE_TYPE_TEXT() || sqlite_column_type(sel, 2) != SQLITE_TYPE_NULL()) {{ return 14 }}
    if (sqlite_column_int(sel, 0) != 7 || sqlite_column_text(sel, 1) != evil) {{ return 15 }}
    if (sqlite_step(sel) != SQLITE_ROW()) {{ return 16 }}
    if (sqlite_column_int(sel, 0) != 8 || sqlite_column_text(sel, 1) != "bob" || sqlite_column_text(sel, 2) != "ok") {{ return 17 }}
    if (sqlite_step(sel) != SQLITE_DONE()) {{ return 18 }}
    if (sqlite_finalize(sel) != 0) {{ return 19 }}

    // Transaction rollback & commit on file-backed DB + reopen persistence
    let fdb = sqlite_open("{db_file}")
    if (fdb <= 0) {{ return 20 }}
    if (sqlite_exec(fdb, "CREATE TABLE kv(k INT, v TEXT);") != 0) {{ return 21 }}
    if (sqlite_exec(fdb, "BEGIN; INSERT INTO kv VALUES (1, 'rolled'); ROLLBACK;") < 0) {{ return 22 }}
    if (sqlite_exec(fdb, "BEGIN; INSERT INTO kv VALUES (2, 'kept'); COMMIT;") < 0) {{ return 23 }}
    if (sqlite_close(fdb) != 0) {{ return 24 }}

    let fdb2 = sqlite_open("{db_file}")
    let qf = sqlite_prepare(fdb2, "SELECT k, v FROM kv;")
    if (qf <= 0 || sqlite_step(qf) != SQLITE_ROW()) {{ return 25 }}
    if (sqlite_column_int(qf, 0) != 2 || sqlite_column_text(qf, 1) != "kept") {{ return 26 }}
    if (sqlite_step(qf) != SQLITE_DONE()) {{ return 27 }}
    if (sqlite_finalize(qf) != 0 || sqlite_close(fdb2) != 0) {{ return 28 }}

    // Error handling on invalid SQL
    if (sqlite_exec(db1, "NOT VALID SQL (") >= 0) {{ return 29 }}
    let err_msg = sqlite_last_error(db1)
    if (err_msg == "") {{ return 30 }}

    if (sqlite_close(db1) != 0 || sqlite_close(db2) != 0) {{ return 31 }}
    return 0
}}"#
    )
}

#[test]
fn sqlite_1301_v01_av_multi_conn_param_tx_and_negatives() {
    let t0 = Instant::now();
    let dir = scratch("v01_av");
    let db_file = dir.join("persist.sqlite").to_string_lossy().replace('\\', "/");
    let dll = prepared_sqlite_provider_dll();

    let src = sqlite_core_source(&db_file);
    let prod = compile_sys_sqlite_minimal(AssemblyBackend::Av, &src);
    let store = scratch("v01_av_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    backend.set_sqlite_provider(dll);
    let out = target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &full_sqlite_grants(),
            &mut backend,
        )
        .expect("av run");
    assert!(
        matches!(out.0, ace_av_core::ExecOutcome::Success { value: Value::I32(0), .. }),
        "AV SQLite failed: {:?}",
        out.0
    );

    // Negative A: missing CAP_SQLITE grant rejected with host.unauthorized
    let mut backend_no_grant = Win32PlatformIo::default();
    let unauth_err = target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &["platform.mem".into()],
            &mut backend_no_grant,
        )
        .expect_err("missing CAP_SQLITE must fail closed");
    assert!(
        unauth_err.to_string().contains("host.unauthorized"),
        "expected host.unauthorized, got: {unauth_err}"
    );

    // Negative B: missing provider returns -99
    let neg_src = r#"use std.sqlite.SQLITE_ERR_UNAVAILABLE
use std.sqlite.sqlite_open_memory

fn main() int {
    let rc = sqlite_open_memory()
    if (rc == SQLITE_ERR_UNAVAILABLE()) { return 0 }
    return rc
}"#;
    let neg_prod = compile_sys_sqlite_minimal(AssemblyBackend::Av, neg_src);
    let neg_store = scratch("v01_av_neg_store");
    let neg_target = PackageAvTarget::cold(&neg_store, &neg_prod).expect("av neg cold");
    let mut backend_missing = Win32PlatformIo::default();
    let neg_out = neg_target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &full_sqlite_grants(),
            &mut backend_missing,
        )
        .expect("av neg run");
    assert!(
        matches!(neg_out.0, ace_av_core::ExecOutcome::Success { value: Value::I32(0), .. }),
        "expected -99 without provider, got: {:?}",
        neg_out.0
    );

    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&neg_store);
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("[sqlite_1301] V-01 AV PASS elapsed={:.3}s", t0.elapsed().as_secs_f64());
}

#[test]
fn sqlite_1301_v02_ac_pe_zero_env_sibling_and_override() {
    let t0 = Instant::now();
    let dir = scratch("v02_ac");
    let db_file = dir.join("ac_persist.sqlite").to_string_lossy().replace('\\', "/");
    let dll = prepared_sqlite_provider_dll();

    let target_triple = ace_stdlib_native::host_target_triple();
    let pack_root = dir.join("offline_pack");
    ace_stdlib_native::build_offline_pack_dir(
        &pack_root,
        target_triple,
        ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION,
        &[(ace_stdlib_native::NativeLibId::Sqlite, &dll)],
    )
    .expect("build offline pack");

    let src = sqlite_core_source(&db_file);
    let prod = compile_sys_sqlite_minimal(AssemblyBackend::Ac, &src);
    let mut driver = MnDriver::ephemeral();
    let bdir = dir.join("ac_build");
    std::fs::create_dir_all(&bdir).unwrap();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &bdir,
            None,
            None,
            1301,
            &full_sqlite_grants(),
        )
        .expect("AC build_checked_with_capabilities");

    // 1. AUTO_STDLIB_NATIVE_DIR override
    let run_ov = std::process::Command::new(&built.exe_path)
        .env_remove("AUTO_ACE_SQLITE_PROVIDER")
        .env("AUTO_STDLIB_NATIVE_DIR", &pack_root)
        .current_dir(&dir)
        .output()
        .expect("run AC PE with AUTO_STDLIB_NATIVE_DIR");
    assert_eq!(
        run_ov.status.code(),
        Some(0),
        "AC PE with AUTO_STDLIB_NATIVE_DIR failed: stderr={}",
        String::from_utf8_lossy(&run_ov.stderr)
    );

    // 2. AppSibling staged (ZERO env vars!)
    let _ = std::fs::remove_file(dir.join("ac_persist.sqlite"));
    let dist_dir = dir.join("dist");
    std::fs::create_dir_all(&dist_dir).unwrap();
    let dist_exe = dist_dir.join("sqlite_app.exe");
    std::fs::copy(&built.exe_path, &dist_exe).unwrap();
    let ctx = ace_stdlib_native::ResolveContext {
        app_exe_dir: None,
        override_dir: Some(pack_root.clone()),
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target_triple.to_string(),
    };
    ace_stdlib_native::stage_for_app_output(
        ace_stdlib_native::NativeLibId::Sqlite,
        &ctx,
        &dist_dir,
    )
    .expect("stage_for_app_output");

    let run_sib = std::process::Command::new(&dist_exe)
        .env_remove("AUTO_ACE_SQLITE_PROVIDER")
        .env_remove("AUTO_STDLIB_NATIVE_DIR")
        .current_dir(&dist_dir)
        .output()
        .expect("run AC PE with AppSibling and zero env vars");
    assert_eq!(
        run_sib.status.code(),
        Some(0),
        "AC PE with AppSibling (zero env) failed: stderr={}",
        String::from_utf8_lossy(&run_sib.stderr)
    );

    // 3. Negative: no provider -> -99
    let neg_src = r#"use std.sqlite.SQLITE_ERR_UNAVAILABLE
use std.sqlite.sqlite_open_memory
fn main() int {
    if (sqlite_open_memory() == SQLITE_ERR_UNAVAILABLE()) { return 0 }
    return 1
}"#;
    let neg_prod = compile_sys_sqlite_minimal(AssemblyBackend::Ac, neg_src);
    let neg_built = driver
        .build_checked_with_capabilities(
            &neg_prod.compiled.checked,
            "d_main",
            &dir.join("ac_neg"),
            None,
            None,
            13010,
            &full_sqlite_grants(),
        )
        .expect("AC neg build");
    let run_neg = std::process::Command::new(&neg_built.exe_path)
        .env_remove("AUTO_ACE_SQLITE_PROVIDER")
        .env_remove("AUTO_STDLIB_NATIVE_DIR")
        .output()
        .expect("run AC neg PE");
    assert_eq!(run_neg.status.code(), Some(0));

    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("[sqlite_1301] V-02 AC PE PASS elapsed={:.3}s", t0.elapsed().as_secs_f64());
}

#[test]
fn sqlite_1301_v03_a2r_and_a2py_sqlite_parity() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let dir = scratch("v03_a2x");
    let db_py = dir.join("py_persist.sqlite").to_string_lossy().replace('\\', "/");
    let db_rs = dir.join("rs_persist.sqlite").to_string_lossy().replace('\\', "/");
    let dll = prepared_sqlite_provider_dll();

    // 1. A2PY leg
    let prod_py = compile_sys_sqlite_minimal(AssemblyBackend::A2Py, &sqlite_core_source(&db_py));
    let store_py = scratch("v03_py_store");
    let target_py = PackageA2xTarget::cold_aggregates(
        &store_py,
        "sql1301_py",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod_py,
    )
    .expect("a2py target");
    let py_dir = dir.join("py_out");
    for (p, c) in &target_py.current.files {
        let path = py_dir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter");
    let py_run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).expect("run_py_fileset");
    assert!(
        py_run.exit_code == Some(0)
            && String::from_utf8_lossy(&py_run.stdout).trim().ends_with("value:0"),
        "A2PY SQLite failed: status={:?} stdout={:?} stderr={:?}",
        py_run.exit_code,
        String::from_utf8_lossy(&py_run.stdout),
        String::from_utf8_lossy(&py_run.stderr)
    );

    // 2. A2R leg (rustc + AppSibling ace_std_sqlite.dll)
    let prod_rs = compile_sys_sqlite_minimal(AssemblyBackend::A2R, &sqlite_core_source(&db_rs));
    let store_rs = scratch("v03_rs_store");
    let target_rs = PackageA2xTarget::cold_aggregates(
        &store_rs,
        "sql1301_rs",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod_rs,
    )
    .expect("a2r target");
    let rs_dir = dir.join("rs_out");
    for (p, c) in &target_rs.current.files {
        let path = rs_dir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let rs_exe = rs_dir.join("sql1301_rs.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "-A", "warnings", "main.rs", "-o"])
        .arg(&rs_exe)
        .current_dir(&rs_dir);
    let comp = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .expect("rustc a2r sqlite");
    assert_eq!(
        comp.kind,
        auto_tool_execution::ExitKind::Success,
        "rustc failed: {}",
        String::from_utf8_lossy(comp.stderr.as_deref().unwrap_or(&[]))
    );

    let target_triple = ace_stdlib_native::host_target_triple();
    let pack_root = dir.join("offline_pack");
    ace_stdlib_native::build_offline_pack_dir(
        &pack_root,
        target_triple,
        ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION,
        &[(ace_stdlib_native::NativeLibId::Sqlite, &dll)],
    )
    .expect("build offline pack");
    let a2r_ctx = ace_stdlib_native::ResolveContext {
        app_exe_dir: None,
        override_dir: Some(pack_root),
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target_triple.to_string(),
    };
    ace_stdlib_native::stage_for_app_output(
        ace_stdlib_native::NativeLibId::Sqlite,
        &a2r_ctx,
        &rs_dir,
    )
    .expect("stage for a2r");

    let rs_run = std::process::Command::new(&rs_exe)
        .env_remove("AUTO_ACE_SQLITE_PROVIDER")
        .env_remove("AUTO_STDLIB_NATIVE_DIR")
        .current_dir(&rs_dir)
        .output()
        .expect("run a2r sqlite");
    assert_eq!(
        rs_run.status.code(),
        Some(0),
        "A2R SQLite failed: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&rs_run.stdout),
        String::from_utf8_lossy(&rs_run.stderr)
    );
    assert!(
        String::from_utf8_lossy(&rs_run.stdout).trim().ends_with("value:0"),
        "A2R unexpected stdout: {}",
        String::from_utf8_lossy(&rs_run.stdout)
    );

    let _ = std::fs::remove_dir_all(&store_py);
    let _ = std::fs::remove_dir_all(&store_rs);
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("[sqlite_1301] V-03 A2R+A2PY PASS elapsed={:.3}s", t0.elapsed().as_secs_f64());
}
