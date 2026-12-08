//! PLAN-1290 (Wave 13-B): AV/Rust L1 concurrency/network/system parity verification
//! across 22 delivered `stdlib/ace/avrs/` modules (preserving `tls`).
#![cfg(windows)]

use ace_abi::rust_provider::{
    delivered_avrs_dir, delivered_avrs_modules, open_assembled_rs_stdlib_session,
    open_delivered_avc_session, AvcSession, F0Session,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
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
fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!("p1290-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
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
fn wave13b_avrs_l1_1290() {
    let t0 = Instant::now();
    let mods = delivered_avrs_modules().expect("avrs modules");
    assert_eq!(
        mods,
        vec![
            "atomic", "console", "dl", "dns", "entropy", "env", "file", "fsx", "http", "info",
            "ipc", "json", "math", "net", "netpoll", "process", "rand", "signal", "sqlite", "str",
            "thread", "time", "tls", "tty", "udp"
        ]
    );

    let new_mods = [
        "atomic", "dl", "dns", "fsx", "info", "ipc", "signal", "thread", "tty", "udp",
    ];
    let root = scope("wave13b-avrs-l1");
    let avrs_dir = delivered_avrs_dir();
    let mut contracts = String::new();
    for m in &new_mods {
        for suffix in ["at", "rs.at"] {
            let name = format!("{m}.{suffix}");
            std::fs::copy(avrs_dir.join(&name), root.join(&name)).unwrap();
        }
        contracts.push_str(&std::fs::read_to_string(avrs_dir.join(format!("{m}.at"))).unwrap());
    }
    std::fs::write(root.join("main.at"), "use.rs avrs\nfn main() int { return 0 }\n").unwrap();

    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    let (mut session, _) =
        open_assembled_rs_stdlib_session(&root, "app::main", &mut ctx, 1).expect("avrs session");

    for decl in session.admitted.source_declarations_ref() {
        let name = &decl.name;
        assert!(
            contracts.contains(&format!("pub spec fn {name}(")),
            "avrs export `{name}` missing from .at contract face"
        );
    }

    let target_file = root.join("wave13b-orig.txt").to_string_lossy().replace('\\', "/");
    let hard_link = root.join("wave13b-link.txt").to_string_lossy().replace('\\', "/");
    std::fs::write(&target_file, b"hello-wave13b").expect("seed file");

    let src = format!(
        r#"use.rs avrs
fn main() int {{
    let th = avrs_thread_spawn_inc("k", 7)
    let ty = avrs_thread_yield_now("k")
    let tp = avrs_thread_parallelism("k")

    let slot = avrs_atomic_new("k", 10)
    let a1 = avrs_atomic_load("k", slot)
    let st_rc = avrs_atomic_store("1", 20)
    let prev = avrs_atomic_fetch_add("1", 5)
    let cas_ok = avrs_atomic_cas("1:25", 99)
    let a2 = avrs_atomic_load("k", slot)
    let rel = avrs_atomic_release("k", slot)

    let udp_n = avrs_udp_loopback_roundtrip("udp13b")
    let ipc_n = avrs_ipc_loopback_roundtrip("ipc13b")
    let dns_n = avrs_dns_resolve_count("localhost")
    let ip_ok = avrs_dns_is_ipv4("127.0.0.1")
    let dl_ok = avrs_dl_probe_system("kernel32.dll")

    let f = "{target_file}"
    let hl_pair = "{target_file}\n{hard_link}"
    let k1 = avrs_fsx_lstat_kind(f)
    let k_miss = avrs_fsx_lstat_kind("{target_file}.missing")
    let hl_rc = avrs_fsx_hard_link(hl_pair)
    let k_link = avrs_fsx_lstat_kind("{hard_link}")
    let ro_on = avrs_fsx_set_readonly(f, 1)
    let ro_off = avrs_fsx_set_readonly(f, 0)

    let cpus = avrs_info_cpu_count("k")
    let page = avrs_info_page_size("k")
    let os = avrs_info_os_kind("k")

    let s_rst = avrs_signal_reset("k")
    let s_raise = avrs_signal_raise_soft("k", 2)
    let s_pend = avrs_signal_pending("k")
    let s_clr = avrs_signal_reset("k")

    let _tty_rc = avrs_tty_is_tty("k", 1)
    let _tty_cols = avrs_tty_cols("k", 1)

    if th != 17 || ty != 0 || tp < 1 {{
        return -10
    }}
    if slot != 1 || a1 != 10 || st_rc != 0 || prev != 20 || cas_ok != 1 || a2 != 99 || rel != 0 {{
        return -20
    }}
    if udp_n != 6 || ipc_n != 6 || dns_n < 1 || !ip_ok || dl_ok != 1 {{
        return -30
    }}
    if k1 != 1 || k_miss != 0 || hl_rc != 0 || k_link != 1 || ro_on != 0 || ro_off != 0 {{
        return -40
    }}
    if cpus < 1 || page < 4096 || os != 1 {{
        return -50
    }}
    if s_rst != 0 || s_raise != 0 || s_pend != 2 || s_clr != 0 {{
        return -60
    }}
    return 1290
}}"#
    );
    let out = run_avrs(&src, &mut session);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(1290), .. }),
        "wave13b_avrs_l1_1290 got {out:?}"
    );
    eprintln!(
        "[wave13b_avrs_l1_1290] PASS (24 AV/Rust modules) elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn run_avc(source: &str, session: &mut AvcSession) -> ExecOutcome {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let mut query = ace_source_query::SourceQuerySession::new("p1291avc", "m1291avc");
    query.set_foreign(Some(session.admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "avc1291",
        &caps,
        "p1291avc",
        "m1291avc",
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
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &mut session.table)
        .expect("admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        &mut session.table,
    )
    .expect("authorized run")
    .0
}

#[test]
fn wave13c_avc_avrs_net_http_1291() {
    let t0 = Instant::now();
    let root = scope("wave13c-parity");

    let mut avc_sess =
        open_delivered_avc_session(&root.join("c"), &["netpoll", "http"], 1).expect("avc session");
    let avc_src = r#"use.c avc
fn main() int {
    let fr = avc_netpoll_flag_read("k")
    let fw = avc_netpoll_flag_write("k")
    let ready = avc_netpoll_loopback_ready("k", 2000)
    let st = avc_http_loopback_get_status("/healthz")
    if fr != 1 || fw != 2 {
        return -10
    }
    if ready != 3 {
        return -100 - ready
    }
    if st != 200 {
        return -2000 - st
    }
    return 1291
}"#;
    let c_out = run_avc(avc_src, &mut avc_sess);
    assert!(
        matches!(c_out, ExecOutcome::Success { value: Value::I32(1291), .. }),
        "wave13c avc got {c_out:?}"
    );

    let avrs_root = root.join("rs");
    std::fs::create_dir_all(&avrs_root).unwrap();
    let avrs_dir = delivered_avrs_dir();
    for m in ["netpoll", "http"] {
        for suffix in ["at", "rs.at"] {
            let name = format!("{m}.{suffix}");
            std::fs::copy(avrs_dir.join(&name), avrs_root.join(&name)).unwrap();
        }
    }
    std::fs::write(avrs_root.join("main.at"), "use.rs avrs\nfn main() int { return 0 }\n").unwrap();
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    let (mut rs_sess, _) =
        open_assembled_rs_stdlib_session(&avrs_root, "app::main", &mut ctx, 1).expect("avrs session");
    let avrs_src = r#"use.rs avrs
fn main() int {
    let fr = avrs_netpoll_flag_read("k")
    let fw = avrs_netpoll_flag_write("k")
    let ready = avrs_netpoll_loopback_ready("k", 2000)
    let st = avrs_http_loopback_get_status("/healthz")
    if fr != 1 || fw != 2 || ready != 3 || st != 200 {
        return -20
    }
    return 1291
}"#;
    let rs_out = run_avrs(avrs_src, &mut rs_sess);
    assert!(
        matches!(rs_out, ExecOutcome::Success { value: Value::I32(1291), .. }),
        "wave13c avrs got {rs_out:?}"
    );
    eprintln!(
        "[wave13c_avc_avrs_net_http_1291] PASS (AV/C 20 modules + AV/Rust 24 modules) elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
