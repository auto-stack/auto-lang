use ace_stdlib_native::{
    build_offline_pack_dir, host_target_triple, import_offline_pack_dir, resolve_library,
    sha256_bytes, sha256_hex, stage_for_app_output, NativeLibId, ResolveContext, ResolveTier,
    StdlibNativeError, StdlibNativeManifest, APP_SIBLING_MANIFEST_FILENAME,
    DEFAULT_TOOLCHAIN_VERSION, MANIFEST_FILENAME, STDLIB_NATIVE_ABI_VERSION,
};
use std::path::PathBuf;

fn target_debug_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.join("../../target/debug")
}

#[test]
fn sha256_vectors_match_fips_180_4() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let multi = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        sha256_hex(multi),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(sha256_bytes(b"").len(), 32);
}

#[test]
fn offline_pack_build_four_tier_precedence_and_fail_closed_controls() {
    let tmp = tempfile::tempdir().unwrap();
    let target = host_target_triple();
    let filename = NativeLibId::Sqlite.filename_for_target(target);

    let seed_app = tmp.path().join("seed_app.bin");
    let seed_ov = tmp.path().join("seed_ov.bin");
    let seed_cache = tmp.path().join("seed_cache.bin");
    let seed_inst = tmp.path().join("seed_inst.bin");
    std::fs::write(&seed_app, b"app-sibling-bytes").unwrap();
    std::fs::write(&seed_ov, b"override-bytes").unwrap();
    std::fs::write(&seed_cache, b"user-cache-bytes").unwrap();
    std::fs::write(&seed_inst, b"compiler-install-bytes").unwrap();

    let app_dir = tmp.path().join("app");
    let app_seed_root = tmp.path().join("app_seed_pack");
    let ov_root = tmp.path().join("override");
    let cache_root = tmp.path().join("cache");
    let inst_root = tmp.path().join("install");

    // Bare un-manifested sibling must NOT be trusted (fail-closed)
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::write(app_dir.join(filename), b"app-sibling-bytes").unwrap();
    let ctx_bare_app = ResolveContext {
        app_exe_dir: Some(app_dir.clone()),
        override_dir: None,
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx_bare_app),
        Err(StdlibNativeError::NotFound { .. })
    ));

    // Properly stage AppSibling with stdlib-native.manifest.json
    build_offline_pack_dir(&app_seed_root, target, DEFAULT_TOOLCHAIN_VERSION, &[(NativeLibId::Sqlite, &seed_app)]).unwrap();
    let app_stage_ctx = ResolveContext {
        app_exe_dir: None,
        override_dir: Some(app_seed_root.clone()),
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };
    stage_for_app_output(NativeLibId::Sqlite, &app_stage_ctx, &app_dir).unwrap();

    build_offline_pack_dir(&ov_root, target, DEFAULT_TOOLCHAIN_VERSION, &[(NativeLibId::Sqlite, &seed_ov)]).unwrap();
    let cache_pack = cache_root.join(DEFAULT_TOOLCHAIN_VERSION);
    build_offline_pack_dir(&cache_pack, target, DEFAULT_TOOLCHAIN_VERSION, &[(NativeLibId::Sqlite, &seed_cache)]).unwrap();
    build_offline_pack_dir(&inst_root, target, DEFAULT_TOOLCHAIN_VERSION, &[(NativeLibId::Sqlite, &seed_inst)]).unwrap();

    // 1. AppSibling beats OverrideEnv, UserCache, CompilerInstall
    let ctx = ResolveContext {
        app_exe_dir: Some(app_dir.clone()),
        override_dir: Some(ov_root.clone()),
        user_cache_root: Some(cache_root.clone()),
        compiler_install_dir: Some(inst_root.clone()),
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };
    let r1 = resolve_library(NativeLibId::Sqlite, &ctx).unwrap();
    assert_eq!(r1.tier, ResolveTier::AppSibling);
    assert_eq!(r1.sha256, sha256_hex(b"app-sibling-bytes"));

    // Negative A0: Tampered AppSibling fails closed even when other tiers are present
    std::fs::write(app_dir.join(filename), b"app-sibling-byteX").unwrap();
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx),
        Err(StdlibNativeError::ChecksumMismatch { .. })
    ));

    // 2. OverrideEnv beats UserCache and CompilerInstall
    let ctx2 = ResolveContext {
        app_exe_dir: None,
        ..ctx.clone()
    };
    let r2 = resolve_library(NativeLibId::Sqlite, &ctx2).unwrap();
    assert_eq!(r2.tier, ResolveTier::OverrideEnv);
    assert_eq!(r2.sha256, sha256_hex(b"override-bytes"));

    // 3. UserCache beats CompilerInstall
    let ctx3 = ResolveContext {
        override_dir: None,
        ..ctx2.clone()
    };
    let r3 = resolve_library(NativeLibId::Sqlite, &ctx3).unwrap();
    assert_eq!(r3.tier, ResolveTier::UserCache);
    assert_eq!(r3.sha256, sha256_hex(b"user-cache-bytes"));

    // 4. CompilerInstall fallback
    let ctx4 = ResolveContext {
        user_cache_root: None,
        ..ctx3.clone()
    };
    let r4 = resolve_library(NativeLibId::Sqlite, &ctx4).unwrap();
    assert_eq!(r4.tier, ResolveTier::CompilerInstall);
    assert_eq!(r4.sha256, sha256_hex(b"compiler-install-bytes"));

    // Negative A: Missing override_dir is fail-closed (never falls through to UserCache/CompilerInstall)
    let ctx_bad_ov = ResolveContext {
        app_exe_dir: None,
        override_dir: Some(tmp.path().join("nonexistent-override")),
        user_cache_root: Some(cache_root.clone()),
        compiler_install_dir: Some(inst_root.clone()),
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx_bad_ov),
        Err(StdlibNativeError::OverrideInvalid(_))
    ));

    // Negative B: Tampered library byte -> ChecksumMismatch (or SizeMismatch)
    let ov_pack_dir = ov_root.join("stdlib-native").join(target);
    let ov_lib_path = ov_pack_dir.join(filename);
    std::fs::write(&ov_lib_path, b"override-byteX").unwrap();
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx2),
        Err(StdlibNativeError::ChecksumMismatch { .. })
    ));

    // Negative C: Wrong target_triple in manifest -> TargetMismatch
    let mpath = ov_pack_dir.join(MANIFEST_FILENAME);
    let mut m: StdlibNativeManifest = serde_json::from_slice(&std::fs::read(&mpath).unwrap()).unwrap();
    m.target_triple = "aarch64-unknown-linux-musl".to_string();
    std::fs::write(&mpath, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx2),
        Err(StdlibNativeError::TargetMismatch { .. })
    ));

    // Negative D: Wrong abi_version -> AbiMismatch
    m.target_triple = target.to_string();
    m.abi_version = STDLIB_NATIVE_ABI_VERSION + 99;
    std::fs::write(&mpath, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx2),
        Err(StdlibNativeError::AbiMismatch { .. })
    ));

    // Negative E: Path traversal filename -> UnsafeFilename
    m.abi_version = STDLIB_NATIVE_ABI_VERSION;
    m.libraries[0].filename = "../evil.dll".to_string();
    std::fs::write(&mpath, serde_json::to_vec_pretty(&m).unwrap()).unwrap();
    assert!(matches!(
        resolve_library(NativeLibId::Sqlite, &ctx2),
        Err(StdlibNativeError::UnsafeFilename(_))
    ));
}

#[test]
fn import_offline_pack_and_stage_for_app_output() {
    let tmp = tempfile::tempdir().unwrap();
    let target = host_target_triple();
    let seed = tmp.path().join("seed.bin");
    std::fs::write(&seed, b"real-offline-bytes").unwrap();

    let src_root = tmp.path().join("src_pack");
    let pack_dir = build_offline_pack_dir(&src_root, target, DEFAULT_TOOLCHAIN_VERSION, &[(NativeLibId::Tls, &seed)]).unwrap();

    let user_cache = tmp.path().join("user_cache");
    let imported = import_offline_pack_dir(&pack_dir, &user_cache, target).unwrap();
    assert!(imported.join(MANIFEST_FILENAME).is_file());

    let ctx = ResolveContext {
        app_exe_dir: None,
        override_dir: None,
        user_cache_root: Some(user_cache),
        compiler_install_dir: None,
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };
    let app_out = tmp.path().join("dist_app");
    let staged = stage_for_app_output(NativeLibId::Tls, &ctx, &app_out).unwrap();
    assert_eq!(staged.tier, ResolveTier::AppSibling);
    assert!(app_out.join(APP_SIBLING_MANIFEST_FILENAME).is_file());
    assert!(app_out.join(NativeLibId::Tls.filename_for_target(target)).is_file());

    // Tampered staged DLL fails AppSibling verification
    std::fs::write(&staged.path, b"tampered-app-bytes").unwrap();
    let app_ctx = ResolveContext {
        app_exe_dir: Some(app_out),
        ..ctx
    };
    assert!(matches!(
        resolve_library(NativeLibId::Tls, &app_ctx),
        Err(StdlibNativeError::ChecksumMismatch { .. })
    ));
}

#[test]
fn real_sqlite_and_tls_providers_via_offline_pack() {
    let target = host_target_triple();
    let debug_dir = target_debug_dir();
    let tls_src = debug_dir.join(NativeLibId::Tls.filename_for_target(target));
    let sqlite_src = debug_dir.join(NativeLibId::Sqlite.filename_for_target(target));
    assert!(tls_src.is_file(), "build ace-tls-stream-provider first: {}", tls_src.display());
    assert!(sqlite_src.is_file(), "build ace-sqlite-provider first: {}", sqlite_src.display());

    let tmp = tempfile::tempdir().unwrap();
    let pack_root = tmp.path().join("pack");
    let pack_dir = build_offline_pack_dir(
        &pack_root,
        target,
        DEFAULT_TOOLCHAIN_VERSION,
        &[
            (NativeLibId::Tls, &tls_src),
            (NativeLibId::Sqlite, &sqlite_src),
        ],
    )
    .unwrap();

    let ctx = ResolveContext {
        app_exe_dir: None,
        override_dir: Some(pack_dir),
        user_cache_root: None,
        compiler_install_dir: None,
        toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
        target_triple: target.to_string(),
    };

    let resolved_tls = resolve_library(NativeLibId::Tls, &ctx).unwrap();
    let resolved_sqlite = resolve_library(NativeLibId::Sqlite, &ctx).unwrap();

    unsafe {
        let tls_lib = libloading::Library::new(&resolved_tls.path).unwrap();
        let tls_abi: libloading::Symbol<extern "C" fn() -> u32> = tls_lib.get(b"ace_tls_abi_version").unwrap();
        assert_eq!(tls_abi(), 1);

        let sql_lib = libloading::Library::new(&resolved_sqlite.path).unwrap();
        let sql_abi: libloading::Symbol<extern "C" fn() -> u32> = sql_lib.get(b"ace_sqlite_abi_version").unwrap();
        assert_eq!(sql_abi(), 1);

        let open: libloading::Symbol<unsafe extern "C" fn(*const u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_open").unwrap();
        let close: libloading::Symbol<unsafe extern "C" fn(i32) -> i32> = sql_lib.get(b"ace_sqlite_close").unwrap();
        let exec: libloading::Symbol<unsafe extern "C" fn(i32, *const u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_exec").unwrap();
        let prepare: libloading::Symbol<unsafe extern "C" fn(i32, *const u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_prepare").unwrap();
        let bind_int: libloading::Symbol<unsafe extern "C" fn(i32, i32, i64) -> i32> = sql_lib.get(b"ace_sqlite_bind_int").unwrap();
        let bind_double: libloading::Symbol<unsafe extern "C" fn(i32, i32, f64) -> i32> = sql_lib.get(b"ace_sqlite_bind_double").unwrap();
        let bind_text: libloading::Symbol<unsafe extern "C" fn(i32, i32, *const u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_bind_text").unwrap();
        let bind_null: libloading::Symbol<unsafe extern "C" fn(i32, i32) -> i32> = sql_lib.get(b"ace_sqlite_bind_null").unwrap();
        let step: libloading::Symbol<unsafe extern "C" fn(i32) -> i32> = sql_lib.get(b"ace_sqlite_step").unwrap();
        let col_count: libloading::Symbol<unsafe extern "C" fn(i32) -> i32> = sql_lib.get(b"ace_sqlite_column_count").unwrap();
        let col_type: libloading::Symbol<unsafe extern "C" fn(i32, i32) -> i32> = sql_lib.get(b"ace_sqlite_column_type").unwrap();
        let col_int: libloading::Symbol<unsafe extern "C" fn(i32, i32) -> i64> = sql_lib.get(b"ace_sqlite_column_int").unwrap();
        let col_double: libloading::Symbol<unsafe extern "C" fn(i32, i32) -> f64> = sql_lib.get(b"ace_sqlite_column_double").unwrap();
        let col_text: libloading::Symbol<unsafe extern "C" fn(i32, i32, *mut u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_column_text").unwrap();
        let finalize: libloading::Symbol<unsafe extern "C" fn(i32) -> i32> = sql_lib.get(b"ace_sqlite_finalize").unwrap();
        let last_err: libloading::Symbol<unsafe extern "C" fn(i32, *mut u8, usize) -> i32> = sql_lib.get(b"ace_sqlite_last_error").unwrap();

        // Multi-handle isolation: two simultaneous :memory: connections
        let mem = b":memory:";
        let c1 = open(mem.as_ptr(), mem.len());
        let c2 = open(mem.as_ptr(), mem.len());
        assert!(c1 > 0 && c2 > 0 && c1 != c2);
        let ddl = b"CREATE TABLE t(v INTEGER); INSERT INTO t VALUES (42);";
        assert!(exec(c1, ddl.as_ptr(), ddl.len()) >= 0);
        // c2 does NOT see c1's table
        let bad_q = b"SELECT v FROM t;";
        assert_eq!(prepare(c2, bad_q.as_ptr(), bad_q.len()), -4);
        let mut ebuf = [0u8; 256];
        let elen = last_err(c2, ebuf.as_mut_ptr(), ebuf.len());
        assert!(elen > 0);
        let emsg = std::str::from_utf8(&ebuf[..elen as usize]).unwrap();
        assert!(emsg.contains("no such table"), "got: {emsg}");
        assert_eq!(close(c1), 0);
        assert_eq!(close(c2), 0);

        // Negative: embedded NUL path and closed handle
        assert_eq!(open(b"bad\0.db".as_ptr(), 7), -2);
        assert_eq!(exec(c1, ddl.as_ptr(), ddl.len()), -6);

        // File-backed DB + parameterized injection-safe INSERT + COMMIT + ROLLBACK + reopen
        let db_path = tmp.path().join("test.sqlite");
        let db_str = db_path.to_string_lossy().into_owned();
        let f1 = open(db_str.as_ptr(), db_str.len());
        assert!(f1 > 0);
        let init_sql = b"CREATE TABLE items(id INTEGER, price REAL, name TEXT, note TEXT); BEGIN;";
        assert!(exec(f1, init_sql.as_ptr(), init_sql.len()) >= 0);

        let ins_sql = b"INSERT INTO items(id, price, name, note) VALUES (?1, ?2, ?3, ?4);";
        let st = prepare(f1, ins_sql.as_ptr(), ins_sql.len());
        assert!(st > 0);
        let payload = b"'); DROP TABLE items;--";
        assert_eq!(bind_int(st, 1, 9001), 0);
        assert_eq!(bind_double(st, 2, 12.5), 0);
        assert_eq!(bind_text(st, 3, payload.as_ptr(), payload.len()), 0);
        assert_eq!(bind_null(st, 4), 0);
        assert_eq!(step(st), 0);
        assert_eq!(finalize(st), 0);
        assert!(exec(f1, b"COMMIT;".as_ptr(), 7) >= 0);

        // Rolled-back insert does not persist
        let rb_sql = b"BEGIN; INSERT INTO items(id, price, name, note) VALUES (2, 1.0, 'tmp', 'x'); ROLLBACK;";
        assert!(exec(f1, rb_sql.as_ptr(), rb_sql.len()) >= 0);
        assert_eq!(close(f1), 0);

        // Reopen and verify persisted row
        let f2 = open(db_str.as_ptr(), db_str.len());
        assert!(f2 > 0);
        let sel = b"SELECT id, price, name, note FROM items;";
        let q = prepare(f2, sel.as_ptr(), sel.len());
        assert!(q > 0);
        assert_eq!(col_count(q), 4);
        assert_eq!(step(q), 1);
        assert_eq!(col_type(q, 0), 1); // INTEGER
        assert_eq!(col_type(q, 1), 2); // FLOAT
        assert_eq!(col_type(q, 2), 3); // TEXT
        assert_eq!(col_type(q, 3), 5); // NULL
        assert_eq!(col_int(q, 0), 9001);
        assert!((col_double(q, 1) - 12.5).abs() < 1e-9);
        let tlen = col_text(q, 2, std::ptr::null_mut(), 0);
        assert_eq!(tlen as usize, payload.len());
        let mut tbuf = vec![0u8; tlen as usize];
        assert_eq!(col_text(q, 2, tbuf.as_mut_ptr(), tbuf.len()), tlen);
        assert_eq!(tbuf.as_slice(), payload);
        assert_eq!(step(q), 0);
        assert_eq!(finalize(q), 0);
        assert_eq!(close(f2), 0);
    }
}
