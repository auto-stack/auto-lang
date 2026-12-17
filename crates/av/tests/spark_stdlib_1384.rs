//! PLAN-1384: Spark ARM64 Linux native stdlib parity for file I/O (UTF-8/NUL/atomic replace/reopen),
//! unauthorized denial + recovery, and 9-scenario loopback HTTP on AV and real A2R (ELF64 AArch64).
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::LinuxPlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

static SEQ: AtomicU64 = AtomicU64::new(0);

fn scratch(tag: &str) -> PathBuf {
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!(
        "spark1384_{tag}_{}_{}_{}",
        std::process::id(),
        nanos,
        id
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn assert_elf64_aarch64(path: &Path) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(bytes.len() >= 20, "ELF too short: {}", path.display());
    assert_eq!(
        &bytes[0..7],
        b"\x7fELF\x02\x01\x01",
        "not LE ELF64: {}",
        path.display()
    );
    let machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    assert_eq!(
        machine,
        183,
        "expected AArch64 e_machine=183 for {}",
        path.display()
    );
}

fn full_grants() -> Vec<String> {
    vec![
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.stdin".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
        "platform.file".into(),
        "platform.file.path".into(),
        "platform.env".into(),
        "platform.clock".into(),
        "platform.entropy".into(),
        "platform.process".into(),
        "platform.process.argv".into(),
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]
}

fn compile_sys(backend: AssemblyBackend, main: &str) -> PackageProduct {
    let app_files = vec![("main.at".to_string(), main.to_string())];
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Linux);
    let inputs =
        assemble_stdlib_sys_inputs(&app_files, "app::main", &mut ctx).expect("assemble sys inputs");
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|diags| {
            panic!(
                "compile {backend:?} failed: {:?}",
                diags
                    .iter()
                    .map(|d| format!(
                        "{:?} @{}..{}: {}",
                        d.module,
                        d.diagnostic.span.start,
                        d.diagnostic.span.end,
                        d.diagnostic.message
                    ))
                    .collect::<Vec<_>>()
            )
        })
}

fn run_av(src: &str, tag: &str) -> i32 {
    let prod = compile_sys(AssemblyBackend::Av, src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = LinuxPlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &full_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((
            ExecOutcome::Success {
                value: Value::I32(v),
                ..
            },
            _,
        )) => v,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av run: {e}"),
    }
}

fn run_a2r(src: &str, tag: &str) -> String {
    let prod = compile_sys(AssemblyBackend::A2R, src);
    let store = scratch(&format!("{tag}_store"));
    let r_t = PackageA2xTarget::cold_aggregates(
        &store,
        tag,
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &r_t.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join(format!("{tag}_bin"));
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
        "A2R compile {tag}: {}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    assert_elf64_aarch64(&exe);
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&run.stderr).trim().to_string();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(
        run.status.success(),
        "A2R {tag} exit={:?} stdout={stdout:?} stderr={stderr:?}",
        run.status.code()
    );
    stdout
}

fn read_http_req(conn: &mut std::net::TcpStream) -> Vec<u8> {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut req = Vec::new();
    let mut buf = [0u8; 4096];
    while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
        match conn.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(k) => req.extend_from_slice(&buf[..k]),
        }
    }
    if let Some(pos) = req.windows(4).position(|w| w == [13, 10, 13, 10]) {
        let head = String::from_utf8_lossy(&req[..pos]).to_ascii_lowercase();
        let cl: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let need = pos + 4 + cl;
        while req.len() < need {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
    }
    req
}

#[test]
fn spark_1384_v03_file_path_nul_replace_and_reopen_cross_end() {
    let build_src = |dir_fwd: &str| {
        format!(
            r#"use std.file.exists
use std.file.size
use std.file.write_text
use std.file.read_text
use std.file.read_bytes
use std.file.read_text_range
use std.file.replace_atomic
use std.file.delete
use std.path.canonicalize
use std.path.canonical
use std.path.filename

fn main() int {{
    let d Str = "{dir_fwd}"
    let nul_path Str = d + "/中文 文件.txt"
    let nul_payload Str = "A中\0Z"
    if (write_text(nul_path.clone(), nul_payload) != 0) {{ return 1 }}

    let rb = read_bytes(nul_path.clone())
    is rb {{
        None -> {{ return 2 }}
        Some(bs) -> {{
            if (bs.len() != 6) {{ return 3 }}
            if (bs.get(0) != 65 || bs.get(1) != 228 || bs.get(2) != 184 || bs.get(3) != 173 || bs.get(4) != 0 || bs.get(5) != 90) {{ return 4 }}
        }}
    }}
    let rt = read_text(nul_path.clone())
    if (rt.len() != 4) {{ return 5 }}
    if (rt.char_at(0).to_codepoint() != 65 || rt.char_at(2).to_codepoint() != 0 || rt.char_at(3).to_codepoint() != 90) {{ return 6 }}
    if (read_text_range(nul_path.clone(), 0, 4) != "{{\"text\":\"A中\",\"total\":6,\"next_offset\":4}}") {{ return 7 }}

    let empty_p Str = d + "/empty.txt"
    let missing_p Str = d + "/missing.txt"
    if (write_text(empty_p.clone(), "") != 0) {{ return 8 }}
    if (!exists(empty_p.clone()) || size(empty_p.clone()) != 0i64 || read_text(empty_p.clone()) != "") {{ return 9 }}
    let eb = read_bytes(empty_p.clone())
    is eb {{
        None -> {{ return 10 }}
        Some(xs) -> {{ if (xs.len() != 0) {{ return 11 }} }}
    }}
    if (exists(missing_p.clone()) || size(missing_p.clone()) != -1i64 || read_text(missing_p.clone()) != "") {{ return 12 }}
    let mb = read_bytes(missing_p.clone())
    is mb {{
        Some(_) -> {{ return 13 }}
        None -> {{}}
    }}

    let c1 = canonicalize(d + "/./中文 文件.txt")
    let c2 = canonical(nul_path.clone())
    if (c1.len() == 0 || c1 != c2 || filename(c1) != "中文 文件.txt") {{ return 14 }}
    if (canonicalize(missing_p.clone()) != "" || canonical(missing_p.clone()) != "") {{ return 15 }}
    if (write_text(d + "/no_such_parent/child.txt", "x") != -1) {{ return 16 }}
    if (exists(d + "/no_such_parent/child.txt")) {{ return 17 }}

    let dst_p Str = d + "/dst.txt"
    let src_p Str = d + "/src.txt"
    if (write_text(dst_p.clone(), "OLD") != 0) {{ return 18 }}
    if (replace_atomic(d + "/no_such_src.txt", dst_p.clone()) >= 0) {{ return 19 }}
    if (read_text(dst_p.clone()) != "OLD") {{ return 20 }}
    if (write_text(src_p.clone(), "NEW") != 0) {{ return 21 }}
    if (replace_atomic(src_p.clone(), dst_p.clone()) != 0) {{ return 22 }}
    if (exists(src_p.clone()) || read_text(dst_p.clone()) != "NEW") {{ return 23 }}

    let reopened = read_text(dst_p.clone())
    if (reopened != "NEW") {{ return 24 }}
    let tmp_clean Str = d + "/reopen_tmp.txt"
    if (write_text(tmp_clean.clone(), "ok") != 0 || delete(tmp_clean.clone()) != 0 || exists(tmp_clean)) {{ return 25 }}
    if (delete(empty_p) != 0) {{ return 26 }}
    return 0
}}
"#
        )
    };

    let build_reopen_src = |dir_fwd: &str| {
        format!(
            r#"use std.file.read_text
use std.file.read_bytes

fn main() int {{
    let d Str = "{dir_fwd}"
    if (read_text(d + "/dst.txt") != "NEW") {{ return 1 }}
    let rb = read_bytes(d + "/中文 文件.txt")
    is rb {{
        None -> {{ return 2 }}
        Some(bs) -> {{
            if (bs.len() != 6 || bs.get(0) != 65 || bs.get(4) != 0 || bs.get(5) != 90) {{ return 3 }}
        }}
    }}
    return 0
}}
"#
        )
    };

    let verify_disk = |tag: &str, tmp: &Path| {
        let raw = std::fs::read(tmp.join("中文 文件.txt"))
            .unwrap_or_else(|e| panic!("{tag} read 中文 文件.txt: {e}"));
        assert_eq!(
            raw,
            vec![0x41, 0xE4, 0xB8, 0xAD, 0x00, 0x5A],
            "{tag} exact 6 NUL-containing UTF-8 bytes"
        );
        let dst = std::fs::read(tmp.join("dst.txt"))
            .unwrap_or_else(|e| panic!("{tag} read dst.txt: {e}"));
        assert_eq!(dst, b"NEW", "{tag} dst.txt after replace_atomic");
        assert!(!tmp.join("src.txt").exists(), "{tag} src.txt removed");
        assert!(
            !tmp.join("reopen_tmp.txt").exists(),
            "{tag} reopen_tmp.txt deleted"
        );
        assert!(!tmp.join("empty.txt").exists(), "{tag} empty.txt deleted");
    };

    // 1. AV + fresh-instance reopen
    {
        let tmp = scratch("p1384_file_av");
        let tp = tmp.to_string_lossy();
        assert_eq!(run_av(&build_src(&tp), "p1384_file_av"), 0);
        verify_disk("AV", &tmp);
        assert_eq!(run_av(&build_reopen_src(&tp), "p1384_file_av_reopen"), 0);
        std::fs::remove_dir_all(&tmp).expect("AV tmp cleanup");
    }

    // 2. Real A2R (rustc -> ELF64 AArch64) + fresh-process reopen
    {
        let tmp = scratch("p1384_file_a2r");
        let tp = tmp.to_string_lossy();
        let out = run_a2r(&build_src(&tp), "p1384_file_a2r");
        assert_eq!(out, "value:0");
        verify_disk("A2R", &tmp);
        let out_reopen = run_a2r(&build_reopen_src(&tp), "p1384_file_a2r_reopen");
        assert_eq!(out_reopen, "value:0");
        std::fs::remove_dir_all(&tmp).expect("A2R tmp cleanup");
    }
}

#[test]
fn spark_1384_v03_file_unauthorized_and_recovery_av() {
    let tmp = scratch("p1384_file_unauth");
    let target_file = tmp.join("guarded.txt");
    let tf = target_file.to_string_lossy();
    let src = format!(
        r#"use std.file.write_text
fn main() int {{
    return write_text("{tf}", "ok-1369")
}}
"#
    );
    let prod = compile_sys(AssemblyBackend::Av, &src);
    let store = scratch("p1384_file_unauth_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("cold");
    let mut backend = LinuxPlatformIo::default();

    let denied_grants: Vec<String> = full_grants()
        .into_iter()
        .filter(|g| g != "platform.file")
        .collect();
    let denied = target.run_platform_value(&denied_grants, &mut backend);
    match denied {
        Err(e) => {
            let msg = format!("{e}");
            assert!(
                msg.contains("host.unauthorized") || msg.contains("platform.file"),
                "unexpected deny error: {msg}"
            );
        }
        Ok((outcome, _)) => match outcome {
            ExecOutcome::Trap { kind, .. } => {
                assert!(
                    format!("{kind:?}").contains("Unauthorized")
                        || format!("{kind:?}").contains("unauthorized"),
                    "unexpected trap: {kind:?}"
                );
            }
            other => panic!("expected unauthorized rejection, got {other:?}"),
        },
    }
    assert!(
        !target_file.exists(),
        "denied write_text must not touch disk"
    );

    let (ok_out, _) = target
        .run_platform_value(&full_grants(), &mut backend)
        .expect("authorized recovery");
    assert!(matches!(
        ok_out,
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
    assert_eq!(std::fs::read(&target_file).unwrap(), b"ok-1369");
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn spark_1384_v04_http_loopback_9_scenarios_cross_end() {
    let spawn_server = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_srv = Arc::clone(&seen);
        let handle = std::thread::spawn(move || {
            for _ in 0..9 {
                let (mut conn, _) = listener.accept().unwrap();
                let req = read_http_req(&mut conn);
                let first = String::from_utf8_lossy(&req)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                seen_srv.lock().unwrap().push(first.clone());
                if first.starts_with("GET /fixed ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\n");
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"Content-Length: 5\r\nConnection: close\r\n\r\nhe");
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"llo");
                    let _ = conn.flush();
                } else if first.starts_with("GET /chunked ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nhe\r\n",
                    );
                    let _ = conn.flush();
                    std::thread::sleep(Duration::from_millis(10));
                    let _ = conn.write_all(b"3\r\nllo\r\n0\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("HEAD /head ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 999\r\nConnection: close\r\n\r\n",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /204 ") {
                    let _ = conn.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("GET /conflict ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n");
                    let _ = conn.flush();
                } else if first.starts_with("GET /trunc ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /slow ") {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
                    );
                    let _ = conn.flush();
                } else if first.starts_with("GET /early ") {
                    let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n0123456789");
                    let _ = conn.flush();
                } else if first.starts_with("GET /ok-final ") {
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nrecover",
                    );
                    let _ = conn.flush();
                }
            }
        });
        (port, seen, handle)
    };

    let build_src = |port: u16| {
        format!(
            r#"use std.httpclient.http_request
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_read_into
use std.httpclient.http_body_stats
use std.httpclient.http_body_close
use std.httpclient.HTTP_ERR_FRAMING
use std.httpclient.HTTP_ERR_TRUNCATED
use std.httpclient.HTTP_ERR_TIMEOUT

fn main() int {{
    let r1 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/fixed"), 3000))
    if (!r1.ok || r1.status != 200) {{ return 10 }}
    let b1 = http_body_read_text(r1.body_handle, 4096)
    if (!b1.ok || b1.text != "hello") {{ return 11 }}

    let r2 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/chunked"), 3000))
    if (!r2.ok || r2.status != 200) {{ return 20 }}
    let b2 = http_body_read_text(r2.body_handle, 4096)
    if (!b2.ok || b2.text != b1.text || b2.text != "hello") {{ return 21 }}

    let r3 = http_send(http_req_timeout(http_request("HEAD", "http://127.0.0.1:{port}/head"), 3000))
    if (!r3.ok || r3.status != 200) {{ return 30 }}
    let b3 = http_body_read_text(r3.body_handle, 4096)
    if (!b3.ok || b3.text != "") {{ return 31 }}

    let r4 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/204"), 3000))
    if (!r4.ok || r4.status != 204) {{ return 40 }}
    let _c4 = http_body_close(r4.body_handle)

    let r5 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/conflict"), 3000))
    if (r5.ok || r5.err != HTTP_ERR_FRAMING()) {{ return 50 }}

    let r6 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/trunc"), 3000))
    if (!r6.ok) {{ return 60 }}
    let b6 = http_body_read_text(r6.body_handle, 4096)
    if (b6.ok || b6.err != HTTP_ERR_TRUNCATED()) {{ return 61 }}

    let r7 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/slow"), 80))
    if (r7.ok || r7.err != HTTP_ERR_TIMEOUT()) {{ return 70 }}

    let r8 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/early"), 3000))
    if (!r8.ok) {{ return 80 }}
    let reg = mem_alloc(16)
    let got = http_body_read_into(r8.body_handle, reg, 0, 4)
    let _fr = mem_free(reg)
    if (got != 4) {{ return 81 }}
    let st = http_body_stats(r8.body_handle)
    if (st.requested != 4 || st.received != 4 || st.closed) {{ return 82 }}
    let _c8 = http_body_close(r8.body_handle)

    let r9 = http_send(http_req_timeout(http_request("GET", "http://127.0.0.1:{port}/ok-final"), 3000))
    if (!r9.ok || r9.status != 200) {{ return 90 }}
    let b9 = http_body_read_text(r9.body_handle, 4096)
    if (!b9.ok || b9.text != "recover") {{ return 91 }}
    return 0
}}
"#
        )
    };

    let expected_reqs = vec![
        "GET /fixed HTTP/1.1",
        "GET /chunked HTTP/1.1",
        "HEAD /head HTTP/1.1",
        "GET /204 HTTP/1.1",
        "GET /conflict HTTP/1.1",
        "GET /trunc HTTP/1.1",
        "GET /slow HTTP/1.1",
        "GET /early HTTP/1.1",
        "GET /ok-final HTTP/1.1",
    ];

    // 1. AV
    {
        let (port, seen, srv) = spawn_server();
        let code = run_av(&build_src(port), "p1384_http_av");
        srv.join().unwrap();
        assert_eq!(code, 0, "AV p1384 http exited with {code}");
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }

    // 2. Real A2R (rustc -> ELF64 AArch64)
    {
        let (port, seen, srv) = spawn_server();
        let out = run_a2r(&build_src(port), "p1384_http_a2r");
        srv.join().unwrap();
        assert_eq!(out, "value:0");
        assert_eq!(*seen.lock().unwrap(), expected_reqs);
    }
}

#[test]
fn spark_1384_v04_http_unauthorized_no_request_and_recovery_av() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = Arc::clone(&hits);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_srv = Arc::clone(&stop);

    let srv = std::thread::spawn(move || {
        while !stop_srv.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut conn, _)) => {
                    hits_srv.fetch_add(1, Ordering::SeqCst);
                    let _ = read_http_req(&mut conn);
                    let _ = conn.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    );
                    let _ = conn.flush();
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accept err: {e}"),
            }
        }
    });

    let src = format!(
        r#"use std.httpclient.http_request
use std.httpclient.http_send
use std.httpclient.http_body_read_text

fn main() int {{
    let r = http_send(http_request("GET", "http://127.0.0.1:{port}/check"))
    if (!r.ok || r.status != 200) {{ return 1 }}
    let b = http_body_read_text(r.body_handle, 1024)
    if (!b.ok || b.text != "ok") {{ return 2 }}
    return 0
}}
"#
    );
    let prod = compile_sys(AssemblyBackend::Av, &src);
    let store = scratch("p1384_http_unauth_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = LinuxPlatformIo::default();

    let denied_grants: Vec<String> = full_grants()
        .into_iter()
        .filter(|g| g != "platform.net.connect")
        .collect();
    let denied = target.run_platform_value(&denied_grants, &mut backend);
    match denied {
        Err(e) => {
            let msg = format!("{e}");
            assert!(
                msg.contains("host.unauthorized") || msg.contains("platform.net"),
                "unexpected deny error: {msg}"
            );
        }
        Ok((outcome, _)) => match outcome {
            ExecOutcome::Trap { kind, .. } => {
                assert!(
                    format!("{kind:?}").contains("Unauthorized")
                        || format!("{kind:?}").contains("unauthorized"),
                    "unexpected trap: {kind:?}"
                );
            }
            other => panic!("expected unauthorized trap/err, got {other:?}"),
        },
    }
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "denied request must not connect to loopback server"
    );

    let (ok_val, _) = target
        .run_platform_value(&full_grants(), &mut backend)
        .expect("authorized recovery");
    stop.store(true, Ordering::SeqCst);
    srv.join().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    assert!(matches!(
        ok_val,
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}
