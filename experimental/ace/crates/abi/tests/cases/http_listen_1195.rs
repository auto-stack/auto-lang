//! PLAN-1195 T-05 (V-03 independent leg): Package-level A2R `std.httpserver`
//! listener, malformed request 400, clean close & restart on same port,
//! `platform.net.listen` unauthorized gating, and `shell_capture` /
//! `shell_capture_in_dir` parity.

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/p1195_v03/{tag}"));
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
        "v03",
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
    let exe = bdir.join("v03.exe");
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

fn send_raw_http(port: u16, req: &[u8]) -> String {
    let mut last_err = None;
    for _ in 0..40 {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(mut s) => {
                let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                s.write_all(req).unwrap();
                let mut buf = Vec::new();
                let _ = s.read_to_end(&mut buf);
                return String::from_utf8_lossy(&buf).into_owned();
            }
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    panic!("connect 127.0.0.1:{port} failed: {last_err:?}");
}

#[test]
fn v03_http_listen_and_restart_a2r() {
    let t0 = Instant::now();
    let src = r#"use std.httpserver.http_listen_open
use std.httpserver.http_listen_port
use std.httpserver.http_listen_close
use std.httpserver.http_accept_request
use std.httpserver.http_send_response
use std.syscommon.from_i64

fn main() int {
    let lid = http_listen_open(0)
    if (lid <= 0) { return 1 }
    let port = http_listen_port(lid)
    if (port <= 0) { return 2 }
    let out_h = io_stdout()
    let p_line = "PORT:" + from_i64(port.to(i64)) + "\n"
    let _wp = io_write_some_slice(out_h, p_line.clone(), 0, p_line.len())

    // 1. Malformed request (handled internally with 400)
    let bad = http_accept_request(lid, 3000)
    if (bad.ok) { return 3 }

    // 2. POST /api/echo
    let r1 = http_accept_request(lid, 3000)
    if (!r1.ok || r1.method != "POST" || r1.path != "/api/echo") { return 4 }
    let _s1 = http_send_response(r1.client_sock, 201, "text/plain", r1.method + ":" + r1.path + ":" + r1.body)

    // 3. GET /health
    let r2 = http_accept_request(lid, 3000)
    if (!r2.ok || r2.method != "GET" || r2.path != "/health") { return 5 }
    let _s2 = http_send_response(r2.client_sock, 200, "text/plain", "ok")

    // Close and restart on same port
    let _cl = http_listen_close(lid)
    let lid2 = http_listen_open(port)
    if (lid2 <= 0) { return 6 }
    let _wr = io_write_some_slice(out_h, "RESTARTED\n", 0, 10)
    let r3 = http_accept_request(lid2, 3000)
    if (!r3.ok || r3.path != "/restarted") { return 7 }
    let _s3 = http_send_response(r3.client_sock, 200, "text/plain", "restarted")
    let _cl2 = http_listen_close(lid2)
    return 0
}"#;
    let keep = &["bytes", "text", "syscommon", "sysplat_win", "datetime", "time", "httpserver"];
    let (exe, store, bdir) = build_a2r_exe("v03_listen", src, keep);

    // Unauthorized platform.net.listen check
    let prod_unauth = compile_sys(src, keep);
    let av_store = scratch("v03_unauth_av");
    let av_target = ace_av::modules::packages::PackageAvTarget::cold(&av_store, &prod_unauth).unwrap();
    let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
    let err = av_target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &[
                "platform.io.stdout".to_string(),
                "platform.io.write".to_string(),
                "platform.mem".to_string(),
                "platform.clock".to_string(),
                "platform.net.connect".to_string(),
            ],
            &mut backend,
        )
        .unwrap_err();
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        err.to_string().contains("host.unauthorized"),
        "expected host.unauthorized, got: {err}"
    );

    let mut child = std::process::Command::new(&exe)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(&bdir)
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let port: u16 = line
        .trim()
        .strip_prefix("PORT:")
        .unwrap_or_else(|| panic!("expected PORT:<p>, got: {line:?}"))
        .parse()
        .unwrap();

    let resp_bad = send_raw_http(port, b"BAD_REQUEST_LINE\r\n\r\n");
    assert!(resp_bad.starts_with("HTTP/1.1 400 Bad Request"), "got: {resp_bad}");

    let resp_post = send_raw_http(
        port,
        b"POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 12\r\n\r\nhello-server",
    );
    assert!(resp_post.starts_with("HTTP/1.1 201 Created"), "got: {resp_post}");
    assert!(resp_post.ends_with("POST:/api/echo:hello-server"), "got: {resp_post}");

    let resp_get = send_raw_http(port, b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(resp_get.starts_with("HTTP/1.1 200 OK"), "got: {resp_get}");
    assert!(resp_get.ends_with("ok"), "got: {resp_get}");

    let mut line2 = String::new();
    reader.read_line(&mut line2).unwrap();
    assert_eq!(line2.trim(), "RESTARTED");

    let resp_re = send_raw_http(port, b"GET /restarted HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(resp_re.starts_with("HTTP/1.1 200 OK"), "got: {resp_re}");
    assert!(resp_re.ends_with("restarted"), "got: {resp_re}");

    let mut tail = String::new();
    reader.read_line(&mut tail).unwrap();
    let status = child.wait().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(status.success());
    assert_eq!(tail.trim(), "value:0");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[http_listen_1195] v03_http_listen_and_restart_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}

#[test]
fn v03_shell_capture_and_in_dir_a2r() {
    let t0 = Instant::now();
    let sub = scratch("sub_cwd");
    let sub_str = sub.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"use std.process.shell_capture
use std.process.shell_capture_in_dir
use std.process.current_dir
use std.text.contains as str_contains

fn main() int {{
    let before = current_dir()
    let c1 = shell_capture("echo cap_ok && echo cap_err 1>&2")
    if (!str_contains(c1.clone(), "cap_ok") || !str_contains(c1, "[stderr]") || !str_contains(c1.clone(), "cap_err")) {{ return 1 }}

    let c2 = shell_capture_in_dir("{sub_str}", "cd")
    if (!str_contains(c2, "sub_cwd")) {{ return 2 }}

    let after = current_dir()
    if (before != after) {{ return 3 }}
    return 0
}}"#
    );
    let keep = &["bytes", "text", "syscommon", "sysplat_win", "sysplat_win_proc", "cancel", "datetime", "time", "io", "process"];
    let (exe, store, bdir) = build_a2r_exe("v03_cap", &src, keep);
    let out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&sub);
    assert!(out.status.success(), "exe failed: {stdout}");
    assert_eq!(stdout, "value:0", "V-03 capture failed: {stdout}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[http_listen_1195] v03_shell_capture_and_in_dir_a2r PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "exceeded 10s gate: {elapsed:.3}s");
}
