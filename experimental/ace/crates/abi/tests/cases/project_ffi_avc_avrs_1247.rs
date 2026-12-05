//! PLAN-1247 T-02 & T-03:
//! - V-01: AV/C new modules (`env`, `io`, `net`, `rand`) on Windows AV.
//! - V-02: AV/Rust new modules (`process`, `entropy`) on Windows AV.
//! - V-03: Multi-module ACE package combining `std.*` + opt-in `use.rs` / `use.c`,
//!         plus negative control preserving default `source.use-rs.surface`.
#![cfg(windows)]

use ace_abi::rust_provider::{
    open_assembled_rs_stdlib_session, open_delivered_avc_session, AvcSession, F0Session,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::ForeignStubTable;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
use ace_foreign_contract::manual::AdmittedForeign;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs,
    compile_assembled_aggregates_inputs_with_foreign,
};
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
    let root = std::env::temp_dir().join(format!("p1247-{tag}-{}", std::process::id()));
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
    let mut query = ace_source_query::SourceQuerySession::new("p1247", "m1247");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "p1247",
        &caps,
        "p1247",
        "m1247",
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

#[test]
fn project_ffi_1247_v01_avc_env_io_net_rand() {
    let root = scope("avc-1247");
    let mut session: AvcSession = open_delivered_avc_session(
        &root,
        &["env", "fs", "io", "net", "process", "rand", "time"],
        1,
    )
    .expect("open_delivered_avc_session");

    let closed_listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let closed_port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);

    let sub_dir = root.join("sub").to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"use.c avc
fn main() int {{
    if !avc_env_has("PATH") {{ return -1 }}
    let plen = avc_env_get_len("PATH")
    if plen <= 0 {{ return -2 }}
    let b0 = avc_env_get_byte("PATH", 0)
    if b0 <= 0 {{ return -3 }}
    if avc_env_get_len("ACE_UNSET_ENV_1247") != -203 {{ return -4 }}
    if avc_env_get_len("BAD=NAME") != -7 {{ return -5 }}

    let d = "{sub_dir}"
    if avc_io_is_dir(d) {{ return -6 }}
    if avc_io_mkdir(d) != 0 {{ return -7 }}
    if !avc_io_is_dir(d) {{ return -8 }}
    if avc_io_rmdir(d) != 0 {{ return -9 }}
    if avc_io_is_dir(d) {{ return -10 }}

    if !avc_net_parse_ipv4_ok("127.0.0.1") {{ return -11 }}
    if avc_net_parse_ipv4_ok("999.1.2.3") {{ return -12 }}
    if avc_net_ipv4_octet("192.168.1.42", 3) != 42 {{ return -13 }}
    let probe = avc_net_tcp_probe_closed("127.0.0.1", {closed_port})
    if probe != -8 && probe != 0 {{ return -14 }}

    let r1 = avc_rand_u31("seed1")
    let r2 = avc_rand_range("seed2", 100)
    if r1 < 0 || r2 < 0 || r2 >= 100 {{ return -15 }}
    if avc_rand_range("seed2", 0) != -2 {{ return -16 }}
    return 1247
}}"#
    );
    let out = run_foreign_source(&src, &session.admitted, &mut session.table);
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(1247),
                ..
            }
        ),
        "avc 1247 got {out:?}"
    );
}

fn open_avrs_session_in(dir: &std::path::Path) -> F0Session {
    std::fs::create_dir_all(dir).unwrap();
    let avrs_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../stdlib/ace/avrs");
    for m in ["str", "math", "file", "env", "time", "process", "entropy"] {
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
fn project_ffi_1247_v02_avrs_process_and_entropy() {
    let root = scope("avrs-1247");
    let mut session = open_avrs_session_in(&root);
    let src = r#"use.rs avrs
fn main() int {
    let pid = process_pid("")
    let clen = process_cwd_len("")
    let cb0 = process_cwd_byte("", 0)
    let coob = process_cwd_byte("", 99999)
    if pid <= 0 || clen <= 0 || cb0 <= 0 || coob != -1 {
        return -10
    }
    let e1 = entropy_u31("k1")
    let e2 = entropy_byte("k2", 1)
    if e1 < 0 || e2 < 0 || e2 > 255 {
        return -20
    }
    return 1247
}"#;
    let out = run_avrs(src, &mut session);
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(1247),
                ..
            }
        ),
        "avrs 1247 got {out:?}"
    );
}

#[test]
fn project_ffi_1247_v03_multimodule_use_rs_and_use_c_with_stdlib() {
    let root = scope("proj-ffi");
    // 1. Multi-module package with std.text + use.rs avrs
    let mut rs_session = open_avrs_session_in(&root.join("rs"));

    let rs_app_files = vec![
        (
            "helper.at".to_string(),
            r#"use.rs avrs
use std.text.trim

pub fn check_helper() int {
    let t = trim("  ace  ")
    if t.len() != 3 { return -1 }
    if process_pid("") <= 0 { return -2 }
    return 47
}
"#
            .to_string(),
        ),
        (
            "main.at".to_string(),
            r#"use.rs avrs
use app.helper.check_helper

fn main() int {
    let h = check_helper()
    let e = entropy_byte("proj", 0)
    if h != 47 || e < 0 || e > 255 { return -1 }
    return 1200 + h
}
"#
            .to_string(),
        ),
    ];
    let mut rs_compile_ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let mut rs_inputs =
        assemble_stdlib_aggregates_inputs(&rs_app_files, "app::main", &mut rs_compile_ctx)
            .expect("assemble rs inputs");
    rs_inputs.retain(|m| m.package == "app" || m.id == "text" || m.id == "bytes" || m.id == "conv");

    // Negative control: default compile_assembled_aggregates_inputs MUST reject use.rs
    let neg_err = compile_assembled_aggregates_inputs(
        &rs_inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &rs_compile_ctx,
    )
    .err()
    .expect("default package compile must reject use.rs");
    assert!(
        neg_err
            .iter()
            .any(|d| d.diagnostic.code == "source.use-rs.surface"
                || d.diagnostic.code == "source.unsupported"),
        "expected source.use-rs.surface or source.unsupported, got {neg_err:#?}"
    );

    // Positive control: opt-in compile_assembled_aggregates_inputs_with_foreign succeeds and executes on AV
    let rs_prod = compile_assembled_aggregates_inputs_with_foreign(
        &rs_inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &rs_compile_ctx,
        &rs_session.admitted,
    )
    .unwrap_or_else(|e| panic!("rs pkg with foreign: {e:#?}"));
    let rs_mir = ace_lowering::hir_adapter::lower_checked_closures_with_init(
        &rs_prod.compiled.checked,
        "main",
        12471,
        &rs_prod.bound.init_order,
    )
    .expect("lower rs pkg");
    ace_av_core::mir_verify::verify_mir(&rs_mir).expect("verify rs mir");
    let rs_abc = ace_av_core::abc::encode_abc(&rs_mir).unwrap().to_flat();
    let rs_loaded = ace_av_core::abc_verify::verify_abc_foreign(
        ace_av_core::abc::decode_abc(&rs_abc).unwrap(),
        &rs_mir.owner,
        rs_session.session.table_shared(),
    )
    .expect("admit rs abc");
    let (rs_out, _) = rs_session
        .session
        .execute(
            &rs_loaded,
            &ace_av_core::av::ExecLimits::default(),
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("exec rs pkg");
    assert!(
        matches!(
            rs_out,
            ExecOutcome::Success {
                value: Value::I32(1247),
                ..
            }
        ),
        "multimodule use.rs got {rs_out:?}"
    );

    // 2. Multi-module package with std.ffi_frame + use.c avc
    let mut c_session = open_delivered_avc_session(
        &root.join("c"),
        &["env", "fs", "io", "net", "process", "rand", "time"],
        1,
    )
    .expect("avc session");
    let c_app_files = vec![
        (
            "helper.at".to_string(),
            r#"use.c avc
use std.ffi_frame.ffi_check_cstr_path

pub fn check_c_helper() int {
    if ffi_check_cstr_path("ok/path", 64) != 7 { return -1 }
    if !avc_net_parse_ipv4_ok("10.0.0.1") { return -2 }
    return 47
}
"#
            .to_string(),
        ),
        (
            "main.at".to_string(),
            r#"use.c avc
use app.helper.check_c_helper

fn main() int {
    let h = check_c_helper()
    let r = avc_rand_range("proj", 10)
    if h != 47 || r < 0 || r >= 10 { return -1 }
    return 1200 + h
}
"#
            .to_string(),
        ),
    ];
    let mut c_compile_ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let mut c_inputs =
        assemble_stdlib_aggregates_inputs(&c_app_files, "app::main", &mut c_compile_ctx)
            .expect("assemble c inputs");
    c_inputs.retain(|m| m.package == "app" || m.id == "ffi_frame" || m.id == "bytes");

    let c_prod = compile_assembled_aggregates_inputs_with_foreign(
        &c_inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &c_compile_ctx,
        &c_session.admitted,
    )
    .unwrap_or_else(|e| panic!("c pkg with foreign: {e:#?}"));
    let c_mir = ace_lowering::hir_adapter::lower_checked_closures_with_init(
        &c_prod.compiled.checked,
        "main",
        12472,
        &c_prod.bound.init_order,
    )
    .expect("lower c pkg");
    ace_av_core::mir_verify::verify_mir(&c_mir).expect("verify c mir");
    let c_abc = ace_av_core::abc::encode_abc(&c_mir).unwrap().to_flat();
    let c_loaded = ace_av_core::abc_verify::verify_abc_foreign(
        ace_av_core::abc::decode_abc(&c_abc).unwrap(),
        &c_mir.owner,
        &c_session.table,
    )
    .expect("admit c abc");
    let (c_out, _) = ace_av_core::av::execute_foreign(
        &c_loaded,
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        &mut c_session.table,
    )
    .expect("exec c pkg");
    assert!(
        matches!(
            c_out,
            ExecOutcome::Success {
                value: Value::I32(1247),
                ..
            }
        ),
        "multimodule use.c got {c_out:?}"
    );
}
