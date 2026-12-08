//! PLAN-1302 T-04:
//! - V-01: AV/C practical handle-based & bulk I/O APIs (`fs`, `io`, `net`, `process`, `env`).
//! - V-02: AV/Rust practical handle-based & bulk I/O APIs (`file`, `net`, `process`, `env`), zero external deps.
#![cfg(windows)]

use ace_abi::rust_provider::{
    open_assembled_rs_stdlib_session, open_delivered_avc_session, AvcSession, F0Session,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::ForeignStubTable;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
use ace_foreign_contract::manual::AdmittedForeign;
use std::path::PathBuf;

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
    let root = std::env::temp_dir().join(format!("p1302-{tag}-{}", std::process::id()));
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
    let mut query = ace_source_query::SourceQuerySession::new("p1302", "m1302");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "p1302",
        &caps,
        "p1302",
        "m1302",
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
        &ace_av_core::av::ExecLimits {
            wall: std::time::Duration::from_secs(10),
            ..Default::default()
        },
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("authorized run")
    .0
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

fn open_avrs_session_in(dir: &std::path::Path) -> F0Session {
    std::fs::create_dir_all(dir).unwrap();
    let avrs_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../stdlib/ace/avrs");
    for m in ["file", "net", "process", "env"] {
        for suffix in ["at", "rs.at"] {
            let name = format!("{m}.{suffix}");
            std::fs::copy(avrs_dir.join(&name), dir.join(&name)).unwrap();
        }
    }
    std::fs::write(dir.join("main.at"), "use.rs avrs\nfn main() int { return 0 }\n").unwrap();
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    open_assembled_rs_stdlib_session(dir, "app::main", &mut ctx, 1)
        .expect("open avrs session")
        .0
}

#[test]
fn p2_1302_v01_avc_practical_file_tcp_proc_env() {
    let root = scope("avc-1302");
    let mut session: AvcSession =
        open_delivered_avc_session(&root, &["fs", "io", "net", "process", "env"], 1)
            .expect("open_delivered_avc_session");

    let dir_a = root.join("dir_a").to_string_lossy().replace('\\', "/");
    let f1 = root.join("dir_a/alpha.txt").to_string_lossy().replace('\\', "/");
    let f2 = root.join("dir_a/beta.txt").to_string_lossy().replace('\\', "/");

    let src = format!(
        r#"use.c avc
fn main() int {{
    // 1. Directory + handle-based bulk file I/O + seek + flush + rename
    if avc_io_mkdir("{dir_a}") != 0 || !avc_io_is_dir("{dir_a}") {{ return -1 }}
    let hw = avc_file_open("{f1}", 1)
    if hw <= 0 {{ return -2 }}
    if avc_file_write("Hello, Auto!", hw) != 12 {{ return -3 }}
    if avc_file_flush("t", hw) != 0 || avc_file_close("t", hw) != 0 {{ return -4 }}
    if avc_io_dir_count("{dir_a}") != 1 {{ return -5 }}

    if avc_file_rename("{f1}\n{f2}") != 0 {{ return -6 }}
    if avc_file_exists("{f1}") || !avc_file_exists("{f2}") {{ return -7 }}

    let hr = avc_file_open("{f2}", 0)
    if hr <= 0 {{ return -8 }}
    if avc_file_seek("7", hr) != 0 {{ return -9 }}
    if avc_file_read_chunk("5", hr) != 5 {{ return -10 }}
    // "Auto!" -> 'A'=65, '!'=33
    if avc_file_read_buf_byte("t", 0) != 65 || avc_file_read_buf_byte("t", 4) != 33 || avc_file_read_buf_byte("t", 5) != -1 {{ return -11 }}
    if avc_file_close("t", hr) != 0 || avc_file_remove("{f2}") != 0 || avc_io_rmdir("{dir_a}") != 0 {{ return -12 }}

    // 2. TCP listen / local_port / connect / accept / bulk write+read / close
    let ln = avc_net_tcp_listen("127.0.0.1:0")
    if ln <= 0 {{ return -20 }}
    let port = avc_net_tcp_local_port("t", ln)
    if port <= 0 {{ return -21 }}
    let cli = avc_net_tcp_connect("127.0.0.1", port)
    if cli <= 0 {{ return -22 }}
    let srv = avc_net_tcp_accept("t", ln)
    if srv <= 0 {{ return -23 }}
    if avc_net_tcp_write("ping-1302", cli) != 9 {{ return -24 }}
    if avc_net_tcp_read_chunk("64", srv) != 9 {{ return -25 }}
    if avc_net_tcp_read_byte("t", 0) != 112 || avc_net_tcp_read_byte("t", 8) != 50 || avc_net_tcp_read_byte("t", 9) != -1 {{ return -26 }}
    if avc_net_tcp_close("t", cli) != 0 || avc_net_tcp_close("t", srv) != 0 || avc_net_tcp_listener_close("t", ln) != 0 {{ return -27 }}

    // 3. Process cwd_byte + run_capture + capture buffer
    if avc_proc_cwd_byte("t", 0) <= 0 || avc_proc_cwd_byte("t", 99999) != -1 {{ return -30 }}
    if avc_proc_run_capture("echo ace1302") != 0 {{ return -31 }}
    if avc_proc_capture_len("t") < 7 {{ return -32 }}
    // 'a'=97, 'c'=99, 'e'=101
    if avc_proc_capture_byte("t", 0) != 97 || avc_proc_capture_byte("t", 1) != 99 || avc_proc_capture_byte("t", 2) != 101 {{ return -33 }}

    // 4. Env set + get + remove
    if avc_env_set("ACE_P2_1302=ok1302") != 0 {{ return -40 }}
    if !avc_env_has("ACE_P2_1302") || avc_env_get_len("ACE_P2_1302") != 6 || avc_env_get_byte("ACE_P2_1302", 0) != 111 {{ return -41 }}
    if avc_env_remove("ACE_P2_1302") != 0 || avc_env_has("ACE_P2_1302") {{ return -42 }}

    return 1302
}}
"#
    );

    let out = run_foreign_source(&src, &session.admitted, &mut session.table);
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(1302),
                ..
            }
        ),
        "avc 1302 got {out:?}"
    );
}

#[test]
fn p2_1302_v02_avrs_practical_file_tcp_proc_env() {
    let root = scope("avrs-1302");
    let mut session = open_avrs_session_in(&root);

    let dir_a = root.join("dir_r").to_string_lossy().replace('\\', "/");
    let f1 = root.join("dir_r/alpha.txt").to_string_lossy().replace('\\', "/");
    let f2 = root.join("dir_r/beta.txt").to_string_lossy().replace('\\', "/");

    let src = format!(
        r#"use.rs avrs
fn main() int {{
    // 1. Directory + handle-based bulk file I/O + seek + flush + rename
    if avrs_dir_mkdir("{dir_a}") != 0 || !avrs_dir_is_dir("{dir_a}") {{ return -1 }}
    let hw = avrs_file_open("{f1}", 1)
    if hw <= 0 {{ return -2 }}
    if avrs_file_write("Hello, Auto!", hw) != 12 {{ return -3 }}
    if avrs_file_flush("t", hw) != 0 || avrs_file_close("t", hw) != 0 {{ return -4 }}
    if avrs_dir_count("{dir_a}") != 1 {{ return -5 }}

    if avrs_file_rename("{f1}\n{f2}") != 0 {{ return -6 }}
    if file_exists("{f1}") || !file_exists("{f2}") {{ return -7 }}

    let hr = avrs_file_open("{f2}", 0)
    if hr <= 0 {{ return -8 }}
    if avrs_file_seek("7", hr) != 0 {{ return -9 }}
    if avrs_file_read_chunk("5", hr) != 5 {{ return -10 }}
    if avrs_file_read_buf_byte("t", 0) != 65 || avrs_file_read_buf_byte("t", 4) != 33 || avrs_file_read_buf_byte("t", 5) != -1 {{ return -11 }}
    if avrs_file_close("t", hr) != 0 || file_remove("{f2}") != 0 || avrs_dir_rmdir("{dir_a}") != 0 {{ return -12 }}

    // 2. TCP listen / local_port / connect / accept / bulk write+read / close
    let ln = avrs_net_tcp_listen("127.0.0.1:0")
    if ln <= 0 {{ return -20 }}
    let port = avrs_net_tcp_local_port("t", ln)
    if port <= 0 {{ return -21 }}
    let cli = avrs_net_tcp_connect("127.0.0.1", port)
    if cli <= 0 {{ return -22 }}
    let srv = avrs_net_tcp_accept("t", ln)
    if srv <= 0 {{ return -23 }}
    if avrs_net_tcp_write("ping-1302", cli) != 9 {{ return -24 }}
    if avrs_net_tcp_read_chunk("64", srv) != 9 {{ return -25 }}
    if avrs_net_tcp_read_byte("t", 0) != 112 || avrs_net_tcp_read_byte("t", 8) != 50 || avrs_net_tcp_read_byte("t", 9) != -1 {{ return -26 }}
    if avrs_net_tcp_close("t", cli) != 0 || avrs_net_tcp_close("t", srv) != 0 || avrs_net_tcp_listener_close("t", ln) != 0 {{ return -27 }}

    // 3. Process run_capture + capture buffer
    if avrs_proc_run_capture("echo ace1302") != 0 {{ return -31 }}
    if avrs_proc_capture_len("t") < 7 {{ return -32 }}
    if avrs_proc_capture_byte("t", 0) != 97 || avrs_proc_capture_byte("t", 1) != 99 || avrs_proc_capture_byte("t", 2) != 101 {{ return -33 }}

    // 4. Env set + get_byte + remove
    if env_set("ACE_RS_1302=ok1302") != 0 {{ return -40 }}
    if !env_has("ACE_RS_1302") || env_get_len("ACE_RS_1302") != 6 || env_get_byte("ACE_RS_1302", 0) != 111 || env_get_byte("ACE_RS_1302", 99) != -1 {{ return -41 }}
    if env_remove("ACE_RS_1302") != 0 || env_has("ACE_RS_1302") {{ return -42 }}

    return 1302
}}
"#
    );

    let out = run_avrs(&src, &mut session);
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(1302),
                ..
            }
        ),
        "avrs 1302 got {out:?}"
    );
}
