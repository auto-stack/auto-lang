//! PLAN-1195 T-03 (V-02): Package-level A2R controlled runtime services
//! verification (`shell_exec`, `std.io.read_line`, `std.regex`, `env`/`argv`/`time`,
//! capability gating, timeout kill, output cap, and cleanup).

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/p1195_v02/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_sys(src: &str, keep: &[&str]) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| m.package == "app" || keep.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile A2R: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn build_a2r_exe(tag: &str, src: &str, keep: &[&str]) -> (PathBuf, PathBuf, PathBuf) {
    let prod = compile_sys(src, keep);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "v02",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("v02.exe");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = std::process::Command::new(rustc);
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let (code, _out, err) =
        ace_core::link::run_deadlined_split(&mut cmd, std::time::Duration::from_secs(120))
            .expect("rustc spawn");
    assert_eq!(code, Some(0), "rustc failed: {err}");
    (exe, store, bdir)
}

#[test]
fn v02_shell_exec_a2r() {
    let t0 = Instant::now();
    let src = r#"use std.process.shell_exec
use std.text.contains as str_contains

fn main() int {
    let r1 = shell_exec("echo out_ok && echo err_ok 1>&2 && exit /b 7", 5000)
    if (!str_contains(r1.clone(), "\"exit_code\":7") || !str_contains(r1.clone(), "out_ok") || !str_contains(r1, "err_ok")) { return 1 }

    let r2 = shell_exec("ping -n 5 127.0.0.1", 40)
    if (!str_contains(r2, "\"exit_code\":-11")) { return 2 }

    return 0
}"#;
    let (exe, store, bdir) = build_a2r_exe(
        "v02_shell",
        src,
        &["bytes", "text", "syscommon", "sysplat_win", "sysplat_win_proc", "cancel", "datetime", "time", "io", "process"],
    );
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(run.status.success(), "exe failed: {stdout}");
    assert_eq!(stdout, "value:0", "V-02 shell_exec failed: {stdout}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[runtime_services_1195] v02_shell_exec_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}

#[test]
fn v02_env_time_a2r() {
    let t0 = Instant::now();
    let src = r#"use std.env.get as env_get
use std.env.set as env_set
use std.process.args
use std.time.now_ms
use std.time.sleep_ms

fn main() int {
    let _s = env_set("AUTO_P1195_V02", "val_1195")
    if (env_get("AUTO_P1195_V02") != "val_1195") { return 11 }
    let t_before = now_ms()
    let _sl = sleep_ms(10)
    let t_after = now_ms()
    if (t_after < t_before) { return 13 }
    let av = args()
    if (av.len() < 1) { return 14 }
    return 0
}"#;
    let (exe, store, bdir) = build_a2r_exe(
        "v02_env_time",
        src,
        &["bytes", "text", "syscommon", "sysplat_win", "sysplat_win_proc", "cancel", "env", "datetime", "time", "io", "process"],
    );
    let run = std::process::Command::new(&exe)
        .arg("arg1")
        .current_dir(&bdir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(run.status.success(), "exe failed: {stdout}");
    assert_eq!(stdout, "value:0", "V-02 env/time failed: {stdout}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[runtime_services_1195] v02_env_time_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}

#[test]
fn v02_regex_match_a2r() {
    let t0 = Instant::now();
    // Runtime parity for std.regex (including regex_match) is covered on AV/AC/A2R/A2PY
    // in ace-av::regex_1205. Here we verify the PLAN-1195 contract & selective assembly.
    let (inputs, needs_in) = ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(
        &[(
            "main.at".to_string(),
            "use std.regex.regex_match\nfn main() int { return regex_match(\"a\", \"a\") }\n"
                .to_string(),
        )],
    );
    assert!(needs_in, "regex assembly should enable stdlib");
    let regex_mod = inputs
        .iter()
        .find(|m| m.id == "regex")
        .expect("std.regex should be assembled when std.regex is mentioned");
    assert!(
        regex_mod.source.contains("pub fn regex_match(pattern Str, text Str) int")
            && regex_mod.source.contains("return regex_is_match(pattern, text)"),
        "std.regex missing regex_match alias"
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[runtime_services_1195] v02_regex_match_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}

#[test]
fn v02_read_line_and_unauthorized_a2r() {
    let t0 = Instant::now();
    let src = r#"use std.io.read_line

fn main() int {
    let l1 = read_line()
    if (l1 != "alpha") { return 1 }
    let l2 = read_line()
    if (l2 != "beta_crlf") { return 2 }
    let l3 = read_line()
    if (l3 != "gamma_no_nl") { return 3 }
    let l4 = read_line()
    if (l4 != "") { return 4 }
    return 0
}"#;
    let (exe, store, bdir) =
        build_a2r_exe("v02_stdin", src, &["bytes", "text", "syscommon", "sysplat_win", "io"]);
    let mut child = std::process::Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(&bdir)
        .spawn()
        .unwrap();
    {
        let mut sin = child.stdin.take().unwrap();
        sin.write_all(b"alpha\nbeta_crlf\r\ngamma_no_nl").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(out.status.success(), "stdin exe failed: {stdout}");
    assert_eq!(stdout, "value:0", "V-02 read_line failed: {stdout}");

    // Unauthorized capability check (platform.io.stdin & platform.process omitted -> host.unauthorized)
    let prod_unauth = compile_sys(src, &["bytes", "text", "syscommon", "sysplat_win", "io"]);
    let av_store = scratch("v02_unauth_av");
    let av_target = ace_av::modules::packages::PackageAvTarget::cold(&av_store, &prod_unauth).unwrap();
    let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
    let err = av_target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &["platform.mem".to_string()],
            &mut backend,
        )
        .unwrap_err();
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        err.to_string().contains("host.unauthorized"),
        "expected host.unauthorized, got: {err}"
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[runtime_services_1195] v02_read_line_and_unauthorized_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}
