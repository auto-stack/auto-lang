//! PLAN-1233 T-05:
//! - V-01: `std.process` streaming `stdin`/`stdout`/`stderr` pipes,
//!   `child_try_wait`, `child_wait`, `child_kill`, `child_wait_cancel`
//!   (`CancelScope` linkage), and negative controls (write after close,
//!   invalid handle, missing `platform.process`) across AV and AC PE.
//! - V-02: `std.signal` (`CAP_SIGNAL = "platform.signal"` gate, `signal_install`,
//!   `signal_raise_self`, `signal_bind_cancel`), `std.tty` (`is_tty`, `tty_cols`,
//!   `tty_rows`, `tty_enter_raw`, `NO_COLOR` `tty_supports_color`), and pure-Auto
//!   zero-OS `std.ansi` across AV, AC PE (`audit_ordinary_pe_imports`), and A2R.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/process_signal_tty_1233/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_sys(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_asm_only(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn base_sys_grants(include_proc: bool, include_signal: bool) -> Vec<String> {
    let mut g = vec![
        "platform.io.stdout".to_string(),
        "platform.io.stderr".to_string(),
        "platform.io.stdin".to_string(),
        "platform.io.write".to_string(),
        "platform.mem".to_string(),
        "platform.file".to_string(),
        "platform.file.path".to_string(),
        "platform.env".to_string(),
        "platform.clock".to_string(),
        "platform.entropy".to_string(),
    ];
    if include_proc {
        g.push("platform.process".to_string());
        g.push("platform.process.argv".to_string());
    }
    if include_signal {
        g.push("platform.signal".to_string());
    }
    g
}

fn run_av_check(prod: &PackageProduct, tag: &str, grants: &[String], expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(10),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            grants,
            &mut pio,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&store);
    assert!(
        matches!(
            out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(v),
                ..
            } if v == expected
        ),
        "{tag} AV expected {expected}, got {out:?}"
    );
}

fn run_av_expect_denied(prod: &PackageProduct, tag: &str, grants: &[String], needle: &str) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 10_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(5),
        ..ace_av_core::ExecLimits::default()
    };
    let res = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut pio,
    );
    let _ = std::fs::remove_dir_all(&store);
    match res {
        Err(e) => {
            let msg = format!("{e:?}");
            assert!(msg.contains(needle), "{tag} expected `{needle}`, got {msg}");
        }
        Ok((out, _)) => panic!("{tag} expected capability denial `{needle}`, got {out:?}"),
    }
}

fn run_ac_pe_check(
    prod: &PackageProduct,
    tag: &str,
    expected: i32,
    piped: bool,
    envs: &[(&str, &str)],
) {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1233)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let mut cmd = std::process::Command::new(&linked.exe_path);
    if piped {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let run_out = cmd.output().expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(expected),
        "{tag} AC PE expected {expected}; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
}

fn run_sys_ac_pe_check(
    prod: &PackageProduct,
    tag: &str,
    grants: &[String],
    expected: i32,
    piped: bool,
    envs: &[(&str, &str)],
) {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &store,
            None,
            None,
            1233,
            grants,
        )
        .expect("ac build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let mut cmd = std::process::Command::new(&linked.exe_path);
    if piped {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let run_out = cmd.output().expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(expected),
        "{tag} AC PE expected {expected}; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
}

const V01_PIPES_AND_CANCEL_SRC: &str = r#"
use std.bytes.decode_utf8
use std.cancel.CANCEL_ERR_CANCELLED
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_cancel
use std.process.child_spawn_piped
use std.process.child_write_stdin
use std.process.child_close_stdin
use std.process.child_read_stdout
use std.process.child_try_wait
use std.process.child_wait
use std.process.child_release
use std.process.child_wait_cancel
use std.syscommon.ticks64
use std.text.contains

fn ascii_bytes(s Str) List<int> {
    let bs = List<int>.new()
    var i = 0
    let t64 = ticks64()
    for _t in t64 {
        if (i >= s.len()) { break }
        bs.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return bs
}

fn drain_all(ph int, out List<int>) int {
    let n = child_read_stdout(ph, out, 4096, 2000)
    if (n <= 0) {
        return 0
    }
    return drain_all(ph, out)
}

fn main() int {
    // 1. Streaming stdin write in 2 chunks -> EOF -> stdout read -> try_wait/wait
    let ph = child_spawn_piped("findstr.exe", ".*", "", "", "")
    if (ph <= 0) { return 101 }

    let c1 = ascii_bytes("alpha\n")
    let c2 = ascii_bytes("beta\n")
    if (child_write_stdin(ph, c1) != 6) { return 102 }
    if (child_write_stdin(ph, c2) != 5) { return 103 }
    if (child_close_stdin(ph) != 0) { return 104 }

    // Write after close must fail (< 0)
    if (child_write_stdin(ph, c1) >= 0) { return 105 }
    // Invalid handle must fail (< 0)
    if (child_write_stdin(999999, c1) >= 0) { return 106 }

    let out = List<int>.new()
    let _d = drain_all(ph, out)
    let ec = child_wait(ph, 5000)
    if (ec != 0) { return 107 }
    let tw = child_try_wait(ph)
    if (tw != 0) { return 108 }
    let _rel = child_release(ph)

    let dec = decode_utf8(out)
    var s = ""
    is dec {
        Some(v) -> { s = v }
        None -> { return 109 }
    }
    if (!contains(s.clone(), "alpha") || !contains(s, "beta")) { return 110 }

    // 2. CancelScope tree kill on long-running child
    let ph2 = child_spawn_piped("ping.exe", "-n", "10", "127.0.0.1", "")
    if (ph2 <= 0) { return 111 }
    let tree = scope_tree_new()
    let sid = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    let _c = scope_cancel(tree, sid, CANCEL_ERR_CANCELLED())
    let wc = child_wait_cancel(ph2, tree, sid, 10, 5000)
    let _rel2 = child_release(ph2)
    if (wc != CANCEL_ERR_CANCELLED()) { return 112 }

    return 1233
}
"#;

const V02_SIGNAL_SRC: &str = r#"
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.cancel.scope_is_cancelled
use std.signal.SIG_INT
use std.signal.SIG_TERM
use std.signal.signal_install
use std.signal.signal_has
use std.signal.signal_raise_self
use std.signal.signal_bind_cancel

fn main() int {
    if (signal_install(SIG_INT() + SIG_TERM()) != 0) { return 201 }
    if (signal_raise_self(SIG_TERM()) != 0) { return 202 }
    let tree = scope_tree_new()
    let sid = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    let m = signal_bind_cancel(tree, sid)
    if (m != SIG_TERM()) { return 203 }
    if (!signal_has(m, SIG_TERM())) { return 204 }
    if (signal_has(m, SIG_INT())) { return 205 }
    if (!scope_is_cancelled(tree, sid)) { return 206 }
    return 1233
}
"#;

const V02_TTY_PIPED_SRC: &str = r#"
use std.tty.STREAM_STDIN
use std.tty.STREAM_STDOUT
use std.tty.TTY_ERR_NOT_A_TTY
use std.tty.is_tty
use std.tty.tty_cols
use std.tty.tty_rows
use std.tty.tty_enter_raw
use std.tty.tty_supports_color

fn main() int {
    if (is_tty(STREAM_STDIN())) { return 301 }
    if (is_tty(STREAM_STDOUT())) { return 302 }
    if (tty_cols(STREAM_STDOUT()) != 0) { return 303 }
    if (tty_rows(STREAM_STDOUT()) != 0) { return 304 }
    if (tty_enter_raw() != TTY_ERR_NOT_A_TTY()) { return 305 }
    if (tty_supports_color(STREAM_STDOUT())) { return 306 }
    return 1233
}
"#;

const V02_ANSI_SRC: &str = r#"
use std.ansi.ANSI_RED
use std.ansi.ansi_fg
use std.ansi.ansi_bold
use std.ansi.ansi_dim
use std.ansi.ansi_strip
use std.ansi.ansi_visible_len

fn main() int {
    let s = ansi_fg(ANSI_RED(), "ok") + ansi_bold("b") + ansi_dim("d")
    if (ansi_strip(s.clone()) != "okbd") { return 401 }
    if (ansi_visible_len(s) != 4) { return 402 }
    if (ansi_strip("plain") != "plain") { return 403 }
    return 1233
}
"#;

#[test]
fn process_signal_tty_1233_v01_pipes_and_cancel_av() {
    let t0 = Instant::now();
    let keep = [
        "bytes",
        "text",
        "datetime",
        "cancel",
        "syscommon",
        "sysplat_win",
        "sysplat_win_proc",
        "time",
        "io",
        "process",
    ];
    let prod = compile_sys(AssemblyBackend::Av, V01_PIPES_AND_CANCEL_SRC, &keep);
    let grants = base_sys_grants(true, false);
    let store = scratch("v01_pipes_av");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(10),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &grants,
            &mut pio,
        )
        .expect("av run");
    assert!(
        matches!(
            out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(1233),
                ..
            }
        ),
        "v01_pipes_av AV expected 1233, got {out:?}"
    );

    // Negative control: missing platform.process must be denied
    let no_proc = base_sys_grants(false, false);
    let denied = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &no_proc,
        &mut pio,
    );
    let _ = std::fs::remove_dir_all(&store);
    match denied {
        Err(e) => {
            let msg = format!("{e:?}");
            assert!(
                msg.contains("platform.process"),
                "v01_no_proc_av expected `platform.process`, got {msg}"
            );
        }
        Ok((out, _)) => panic!("v01_no_proc_av expected capability denial, got {out:?}"),
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[process_signal_tty_1233] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn process_signal_tty_1233_v01_pipes_and_cancel_ac_pe() {
    let t0 = Instant::now();
    let keep = [
        "bytes",
        "text",
        "datetime",
        "cancel",
        "syscommon",
        "sysplat_win",
        "sysplat_win_proc",
        "time",
        "io",
        "process",
    ];
    let prod = compile_sys(AssemblyBackend::Ac, V01_PIPES_AND_CANCEL_SRC, &keep);
    let grants = base_sys_grants(true, false);
    run_sys_ac_pe_check(&prod, "v01_pipes_ac_pe", &grants, 1233, true, &[]);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[process_signal_tty_1233] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn process_signal_tty_1233_v02_signal_and_tty() {
    let t0 = Instant::now();
    let sig_prod = compile_sys(
        AssemblyBackend::Av,
        V02_SIGNAL_SRC,
        &["cancel", "sysplat_sig", "signal"],
    );
    let full = base_sys_grants(true, true);
    run_av_check(&sig_prod, "v02_signal_av", &full, 1233);

    // Negative control: missing platform.signal must be denied
    let no_sig = base_sys_grants(true, false);
    run_av_expect_denied(&sig_prod, "v02_no_sig_av", &no_sig, "platform.signal");

    // TTY under deterministic piped stdio + NO_COLOR=1 via AC PE
    let tty_prod = compile_sys(
        AssemblyBackend::Ac,
        V02_TTY_PIPED_SRC,
        &["bytes", "text", "syscommon", "sysplat_win", "env", "tty"],
    );
    let tty_grants = base_sys_grants(false, false);
    run_sys_ac_pe_check(
        &tty_prod,
        "v02_tty_ac_pe",
        &tty_grants,
        1233,
        true,
        &[("NO_COLOR", "1")],
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[process_signal_tty_1233] V-02 Signal + TTY PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 Signal+TTY exceeded 10s: {elapsed:.3}s");
}

#[test]
fn process_signal_tty_1233_v02_ansi_zero_os_av_ac() {
    let t0 = Instant::now();
    // 1. std.ansi must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), V02_ANSI_SRC.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "zip", "gzipfile",
        "tty", "signal", "sysplat_sig", "http", "httpwire", "httpfile", "httpclient",
        "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "std.ansi assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. AV + AC PE
    let av_prod = compile_asm_only(AssemblyBackend::Av, V02_ANSI_SRC, &["conv", "bytes", "ansi"]);
    run_av_check(&av_prod, "v02_ansi_av", &[], 1233);
    let ac_prod = compile_asm_only(AssemblyBackend::Ac, V02_ANSI_SRC, &["conv", "bytes", "ansi"]);
    run_ac_pe_check(&ac_prod, "v02_ansi_ac_pe", 1233, false, &[]);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[process_signal_tty_1233] V-02 ANSI zero-OS + AV/AC PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 ANSI AV/AC exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn process_signal_tty_1233_v02_ansi_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let a2r_prod = compile_asm_only(AssemblyBackend::A2R, V02_ANSI_SRC, &["conv", "bytes", "ansi"]);
    let store = scratch("v02_ansi_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "ansi_1233",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .unwrap();
    let bdir = scratch("v02_ansi_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("ansi_1233.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(
        compile.kind,
        auto_tool_execution::ExitKind::Success,
        "{}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:1233"), "V-02 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[process_signal_tty_1233] V-02 ANSI zero-OS + AV/AC/A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 ANSI exceeded 10s: {elapsed:.3}s");
}
