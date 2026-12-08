//! PLAN-1219 T-03/T-04/T-05: AV/C stdlib (`stdlib/ace/avc/`) Windows C DLL
//! session + AV/RS NUL/overlong path hardening verification.
#![cfg(windows)]

use ace_abi::rust_provider::{
    delivered_avc_dir, delivered_avc_modules, open_assembled_rs_stdlib_session,
    open_delivered_avc_session, AvcSession, F0Session,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
use ace_foreign_contract::manual::AdmittedForeign;
use ace_av_core::foreign_exec::ForeignStubTable;
use std::path::PathBuf;
use std::time::Instant;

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
struct EnvGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}
impl EnvGuard {
    fn set(key: &'static str, val: &std::path::Path) -> Self {
        let prev = std::env::var_os(key);
        std::env::set_var(key, val);
        Self { key, prev }
    }
}
impl Drop for EnvGuard {
    fn drop(&mut self) {
        if let Some(v) = &self.prev {
            std::env::set_var(self.key, v);
        } else {
            std::env::remove_var(self.key);
        }
    }
}

fn find_built_dll(name: &str) -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["../../target/debug", "../../target/debug/deps"] {
        let p = manifest_dir.join(sub).join(name);
        if p.is_file() {
            return p;
        }
    }
    panic!("missing built provider dll {name} (run `cargo build -p ace-sqlite-provider -p ace-tls-stream-provider`)");
}

fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!("p1219-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn run_foreign_source(
    source: &str,
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let mut query = ace_source_query::SourceQuerySession::new("p1219avc", "m1219avc");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "avc1219",
        &caps,
        "p1219avc",
        "m1219avc",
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
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("authorized run")
    .0
}

fn run_avc(source: &str, session: &mut AvcSession) -> ExecOutcome {
    run_foreign_source(source, &session.admitted, &mut session.table)
}

fn run_avrs(source: &str, session: &mut F0Session) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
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
        session.session.table_shared(),
    )
    .expect("admits");
    session
        .session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits::default(),
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("authorized run")
        .0
}

#[test]
fn avc_1219_v01_avc_contract_faces_and_fs_process_time_dll() {
    let t0 = Instant::now();
    let mods = delivered_avc_modules().expect("avc modules");
    assert_eq!(
        mods,
        vec![
            "atomic", "dl", "dns", "env", "fs", "fsx", "http", "info", "io", "ipc", "net",
            "netpoll", "process", "rand", "signal", "sqlite_c", "thread", "time", "tls", "tty",
            "udp"
        ]
    );

    let root = scope("avc-v01");
    let pack_root = root.join("offline_pack");
    let sqlite_dll = find_built_dll("ace_std_sqlite.dll");
    let tls_dll = find_built_dll("ace_tls_stream_provider.dll");
    ace_stdlib_native::build_offline_pack_dir(
        &pack_root,
        ace_stdlib_native::host_target_triple(),
        ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION,
        &[
            (ace_stdlib_native::NativeLibId::Sqlite, &sqlite_dll),
            (ace_stdlib_native::NativeLibId::Tls, &tls_dll),
        ],
    )
    .expect("build offline pack");
    let _env_guard = EnvGuard::set("AUTO_STDLIB_NATIVE_DIR", &pack_root);

    let mut session = open_delivered_avc_session(
        &root,
        &[
            "atomic", "dl", "dns", "env", "fs", "fsx", "http", "info", "io", "ipc", "net",
            "netpoll", "process", "rand", "signal", "sqlite_c", "thread", "time", "tls", "tty",
            "udp",
        ],
        1,
    )
    .expect("open_delivered_avc_session");

    // Contract face parity: every exported symbol in avc manifest has a
    // matching `pub spec fn <name>(` in `stdlib/ace/avc/*.at`.
    let mut contracts = String::new();
    for m in &mods {
        contracts.push_str(
            &std::fs::read_to_string(delivered_avc_dir().join(format!("{m}.at"))).unwrap(),
        );
    }
    for decl in session.admitted.source_declarations_ref() {
        let name = &decl.name;
        assert!(
            contracts.contains(&format!("pub spec fn {name}(")),
            "avc export `{name}` missing from .at contract face"
        );
    }

    let path = root.join("avc-test.bin").to_string_lossy().replace('\\', "/");
    let overlong = "x".repeat(4100);
    let fs_src = format!(
        r#"use.c avc
fn main() int {{
    let p = "{path}"
    var acc = avc_file_write_byte(p, 65)
    acc = acc + avc_file_append_byte(p, 228)
    acc = acc + avc_file_append_byte(p, 0)
    let len = avc_file_read_len(p)
    var ok = 0
    if avc_file_exists(p) {{ ok = 1 }}
    let b0 = avc_file_read_byte(p, 0)
    let b2 = avc_file_read_byte(p, 2)
    let eof = avc_file_read_byte(p, 3)
    let miss = avc_file_read_len("{path}.missing")
    let nul_err = avc_file_read_len("{path}\0bad")
    let empty_err = avc_file_read_len("")
    let long_err = avc_file_read_len("{overlong}")
    let rm = avc_file_remove(p)
    var gone = 0
    if avc_file_exists(p) {{ gone = 1 }}
    if acc != 0 || len != 3 || ok != 1 || b0 != 65 || b2 != 0 || eof != -1 || miss != -8 || nul_err != -7 || empty_err != -2 || long_err != -9 || rm != 0 || gone != 0 {{
        return -100
    }}
    return 1219
}}"#
    );
    let fs_out = run_avc(&fs_src, &mut session);
    assert!(
        matches!(
            fs_out,
            ExecOutcome::Success {
                value: Value::I32(1219),
                ..
            }
        ),
        "avc fs got {fs_out:?}"
    );

    let proc_time_src = r#"use.c avc
fn main() int {
    let pid = avc_proc_pid("t")
    let cwd_len = avc_proc_cwd_len("t")
    let has_path = avc_proc_env_has("PATH")
    let path_len = avc_proc_env_len("PATH")
    let unset_len = avc_proc_env_len("AUTO_AVC_DEFINITELY_UNSET_1219")
    let bad_env = avc_proc_env_len("BAD=NAME")
    let bad_nul = avc_proc_env_len("BAD\0NAME")
    let norm = avc_proc_exit_normalize("t", 1219)
    let m1 = avc_time_mono_ms_lo("t")
    let m2 = avc_time_mono_ms_lo("t")
    let u_hi = avc_time_unix_ms_hi("t")
    if pid <= 0 || cwd_len <= 0 || !has_path || path_len <= 0 || unset_len != -203 || bad_env != -7 || bad_nul != -7 || norm != 195 || m1 == -8 || m2 == -8 || u_hi <= 0 {
        return -200
    }
    return 1219
}"#;
    let pt_out = run_avc(proc_time_src, &mut session);
    assert!(
        matches!(
            pt_out,
            ExecOutcome::Success {
                value: Value::I32(1219),
                ..
            }
        ),
        "avc proc/time got {pt_out:?}"
    );

    let l1_1257_src = r#"use.c avc
fn main() int {
    let cpus = avc_thread_cpu_count("t")
    let y = avc_thread_yield_now("t")
    let sl = avc_thread_sleep_ms("t", 1)
    let sl_bad = avc_thread_sleep_ms("t", -1)
    let udp_ok = avc_udp_loopback_probe("t", 0)
    let udp_bad = avc_udp_loopback_probe("t", -1)
    let ipc_ok = avc_ipc_pipe_roundtrip("t", 1257)
    let dns_ip = avc_dns_localhost_ok("127.0.0.1")
    let dns_host = avc_dns_localhost_ok("localhost")
    let dns_empty = avc_dns_localhost_ok("")
    let dns_nul = avc_dns_localhost_ok("a\0b")
    let dl_ok = avc_dl_self_open_ok("t")
    if cpus < 1 || y != 0 || sl != 0 || sl_bad != -22 || udp_ok != 4 || udp_bad != -2 || ipc_ok != 1257 || dns_ip != 1 || dns_host != 1 || dns_empty != -2 || dns_nul != -7 || dl_ok != 1 {
        return -400
    }
    return 1257
}"#;
    let l1_1257_out = run_avc(l1_1257_src, &mut session);
    assert!(
        matches!(
            l1_1257_out,
            ExecOutcome::Success {
                value: Value::I32(1257),
                ..
            }
        ),
        "avc 1257 l1 expansion got {l1_1257_out:?}"
    );

    let sql_src = r#"use.c avc
fn main() int {
    let o = avc_sqlite_open(":memory:")
    let c1 = avc_sqlite_exec("CREATE TABLE items (id INT, val INT)")
    let i1 = avc_sqlite_exec("INSERT INTO items VALUES (1, 40)")
    let i2 = avc_sqlite_exec("INSERT INTO items VALUES (2, 2)")
    let q_sum = avc_sqlite_query_i32("SELECT SUM(val) FROM items")
    let q_cnt = avc_sqlite_query_i32("SELECT COUNT(*) FROM items")
    let q_one = avc_sqlite_query_i32("SELECT val FROM items WHERE id=1")
    let cl = avc_sqlite_close("ok")
    if o != 1 || c1 != 0 || i1 != 1 || i2 != 1 || q_sum != 42 || q_cnt != 2 || q_one != 40 || cl != 1 {
        return -500
    }
    if avc_sqlite_abi_version("k") != 1 || avc_tls_abi_version("k") != 1 {
        return -501
    }
    let db2 = avc_sqlite_open_handle(":memory:")
    if db2 <= 0 { return -502 }
    if avc_sqlite_exec_on("CREATE TABLE users(id INT, name TEXT)", db2) != 0 { return -503 }
    let ins = avc_sqlite_prepare("INSERT INTO users VALUES (?1, ?2)", db2)
    if ins <= 0 { return -504 }
    if avc_sqlite_bind_int("1:7", ins) != 0 { return -505 }
    if avc_sqlite_bind_text("2:alice'; DROP TABLE users;--", ins) != 0 { return -506 }
    if avc_sqlite_step("k", ins) != 0 { return -507 }
    if avc_sqlite_finalize("k", ins) != 0 { return -508 }
    let sel = avc_sqlite_prepare("SELECT id, name FROM users WHERE id=?1", db2)
    if sel <= 0 || avc_sqlite_bind_int("1:7", sel) != 0 || avc_sqlite_step("k", sel) != 1 { return -509 }
    if avc_sqlite_column_int("0", sel) != 7 { return -510 }
    if avc_sqlite_column_text_len("1", sel) != 27 || avc_sqlite_column_text_byte("k", 0) != 97 { return -511 }
    if avc_sqlite_finalize("k", sel) != 0 || avc_sqlite_close_handle("k", db2) != 0 { return -512 }
    return 1285
}"#;
    let sql_out = run_avc(sql_src, &mut session);
    assert!(
        matches!(
            sql_out,
            ExecOutcome::Success {
                value: Value::I32(1285),
                ..
            }
        ),
        "avc sqlite_c got {sql_out:?}"
    );
    assert!(session.table.callee_count() >= 27);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[avc_1219] V-01 AV/C DLL PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 25.0, "avc_1219_v01 exceeded 25s: {elapsed:.3}s");
}

#[test]
fn avc_1219_v02_avrs_nul_and_overlong_hardening() {
    let t0 = Instant::now();
    let root = scope("avrs-v02");
    let avrs_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../stdlib/ace/avrs");
    for m in ["str", "math", "file", "env", "time"] {
        for suffix in ["at", "rs.at"] {
            let name = format!("{m}.{suffix}");
            std::fs::copy(avrs_dir.join(&name), root.join(&name)).unwrap();
        }
    }
    std::fs::write(root.join("main.at"), "use.rs avrs\nfn main() int { return 0 }\n").unwrap();

    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    let (mut session, _) =
        open_assembled_rs_stdlib_session(&root, "app::main", &mut ctx, 1).expect("avrs session");

    let path = root.join("avrs-1219.txt").to_string_lossy().replace('\\', "/");
    let overlong = "y".repeat(4100);
    let src = format!(
        r#"use.rs avrs
fn main() int {{
    let p = "{path}"
    let e_nul = file_read_len("{path}\0bad")
    let e_empty = file_read_len("")
    let e_long = file_read_len("{overlong}")
    let e_miss = file_read_len("{path}.missing")
    let w = file_write_byte(p, 77)
    let r = file_read_byte(p, 0)
    let rm = file_remove(p)
    let env_bad = env_get_len("BAD=NAME")
    let env_nul = env_remove("BAD\0NAME")
    let env_unset = env_get_len("AUTO_AVRS_UNSET_1219")
    if e_nul != -7 || e_empty != -2 || e_long != -9 || e_miss != -8 || w != 0 || r != 77 || rm != 0 || env_bad != -7 || env_nul != -7 || env_unset != -203 {{
        return -300
    }}
    return 1219
}}"#
    );
    let rs_out = run_avrs(&src, &mut session);
    assert!(
        matches!(
            rs_out,
            ExecOutcome::Success {
                value: Value::I32(1219),
                ..
            }
        ),
        "avrs hardening got {rs_out:?}"
    );
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[avc_1219] V-02 AV/RS hardening PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "avc_1219_v02 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn wave13a_avc_l1_1289() {
    let t0 = Instant::now();
    let root = scope("wave13a-avc-l1");
    let mut session = open_delivered_avc_session(
        &root,
        &["atomic", "fsx", "info", "process", "signal", "tty"],
        1,
    )
    .expect("open_delivered_avc_session wave13a");

    let target_file = root.join("wave13a-orig.txt").to_string_lossy().replace('\\', "/");
    let hard_link = root.join("wave13a-link.txt").to_string_lossy().replace('\\', "/");
    std::fs::write(&target_file, b"hello-wave13a").expect("seed file");

    let src = format!(
        r#"use.c avc
fn main() int {{
    let f = "{target_file}"
    let hl_pair = "{target_file}\n{hard_link}"
    let k1 = avc_fsx_lstat_kind(f)
    let k_miss = avc_fsx_lstat_kind("{target_file}.missing")
    let hl_rc = avc_fsx_hard_link(hl_pair)
    let k_link = avc_fsx_lstat_kind("{hard_link}")
    let ro_on = avc_fsx_set_readonly(f, 1)
    let ro_off = avc_fsx_set_readonly(f, 0)

    let cpus = avc_info_cpu_count("k")
    let page = avc_info_page_size("k")
    let os = avc_info_os_kind("k")

    let _tty_rc = avc_tty_is_tty("k", 1)
    let _tty_cols = avc_tty_cols("k", 1)

    let sig_inst = avc_signal_install_sigint("k")
    let sig_pend = avc_signal_pending_sigint("k")
    let sig_rst = avc_signal_reset_sigint("k")

    let slot = avc_atomic_new("k", 10)
    let a1 = avc_atomic_load("k", slot)
    let st_rc = avc_atomic_store("1", 20)
    let prev = avc_atomic_fetch_add("1", 5)
    let cas_ok = avc_atomic_cas("1:25", 99)
    let a2 = avc_atomic_load("k", slot)
    let rel = avc_atomic_release("k", slot)

    let plen = avc_proc_pipe_capture_len("cmd /c echo wave13a")

    if k1 != 1 || k_miss != 0 || hl_rc != 0 || k_link != 1 || ro_on != 0 || ro_off != 0 {{
        return -10
    }}
    if cpus < 1 || page < 4096 || os != 1 {{
        return -20
    }}
    if sig_inst != 0 || sig_pend != 0 || sig_rst != 0 {{
        return -30
    }}
    if slot != 1 || a1 != 10 || st_rc != 0 || prev != 20 || cas_ok != 1 || a2 != 99 || rel != 0 {{
        return -40
    }}
    if plen <= 0 {{
        return -50
    }}
    return 1289
}}"#
    );
    let out = run_avc(&src, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1289), .. }),
        "wave13a_avc_l1_1289 got {out:?}"
    );
    eprintln!(
        "[wave13a_avc_l1_1289] PASS (18 AV/C modules) elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
