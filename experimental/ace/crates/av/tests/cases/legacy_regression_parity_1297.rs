//! PLAN-1297 T-02: High-value behavioral regressions migrated from legacy
//! AutoVM / A2R test suites into ACE (`std.storage`, `std.httpclient`,
//! `std.text`/`std.unicode`/`std.conv`/`std.mathx`, and `std.process`) with
//! zero legacy `auto_lang_core::{vm,trans,interpreter}` dependencies.
//!
//! Migrated sources:
//! 1. `crates/auto-lang/tests/storage_cross_process.rs`
//! 2. `crates/auto-lang/src/tests/plan712_http_error_semantics_tests.rs`
//! 3. `crates/auto-lang/src/tests/plan446_batch2_tests.rs`
//! 4. `crates/auto-lang/src/tests/plan341_tests.rs` + `plan707_spike_tests.rs`
//! 5. `crates/auto-lang/src/tests/plan872_builtin_semantics_tests.rs`
//! 6. `crates/auto-lang/tests/plan112_vm_sys_kill_gate.rs`

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/p1297/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn compile_sys(src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile_sys: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_asm(src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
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
                "compile_asm: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn full_grants(include_proc: bool) -> Vec<String> {
    let mut g = vec![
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
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ];
    if include_proc {
        g.push("platform.process".into());
        g.push("platform.process.argv".into());
    }
    g
}

fn run_av_i32(prod: &PackageProduct, store: &Path, grants: &[String], tag: &str) -> i32 {
    let target = PackageAvTarget::cold(store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let out = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut pio,
    );
    match out {
        Ok((
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(v),
                ..
            },
            _,
        )) => v,
        Ok((other, _)) => panic!("{tag} unexpected outcome: {other:?}"),
        Err(e) => panic!("{tag} host/run error: {e}"),
    }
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
    req
}

/// 1. Migrated from `crates/auto-lang/tests/storage_cross_process.rs`:
///    Atomic KV replace survives leftover `.acekv.tmp` from a killed writer,
///    and independent ACE instances sharing one KV file preserve both keys
///    without corruption.
#[test]
fn p1297_storage_cross_process_atomic_replace_and_tmp_isolation() {
    let dir = scratch("storage_kv");
    let kv_path = dir.join("shared.acekv");
    let tmp_path = dir.join("shared.acekv.acekv.tmp");
    let kv_fwd = fwd(&kv_path);
    let keep = [
        "bytes",
        "text",
        "file",
        "syscommon",
        "sysplat_win",
        "storage",
    ];
    let grants = full_grants(true);

    let write_src = |key: &str, val: &str| {
        format!(
            r#"use std.storage.kv_set
fn main() int {{
    return kv_set("{kv_fwd}", "{key}", "{val}")
}}
"#
        )
    };
    let read_src = format!(
        r#"use std.storage.kv_get
fn main() int {{
    let a = kv_get("{kv_fwd}", "alpha")
    if (a.status != 0 || !a.found || a.value != "v1") {{ return 10 }}
    let b = kv_get("{kv_fwd}", "beta")
    if (b.status != 0 || !b.found || b.value != "v2") {{ return 11 }}
    return 1297
}}
"#
    );

    // Instance A writes key `alpha`.
    let prod_a = compile_sys(&write_src("alpha", "v1"), &keep);
    assert_eq!(run_av_i32(&prod_a, &dir.join("st_a"), &grants, "write_a"), 0);

    // Simulate a killed writer leaving a truncated `.acekv.tmp` behind.
    std::fs::write(&tmp_path, b"ACE-KV/1\n999 truncated_garbage").unwrap();

    // Instance B writes key `beta` over the same store despite stale `.acekv.tmp`.
    let prod_b = compile_sys(&write_src("beta", "v2"), &keep);
    assert_eq!(run_av_i32(&prod_b, &dir.join("st_b"), &grants, "write_b"), 0);

    // Instance C verifies both keys survived intact (`status == 0`).
    let prod_c = compile_sys(&read_src, &keep);
    assert_eq!(run_av_i32(&prod_c, &dir.join("st_c"), &grants, "read_both"), 1297);

    let _ = std::fs::remove_dir_all(&dir);
}

/// 2. Migrated from `plan712_http_error_semantics_tests.rs` & `plan446_batch2_tests.rs`:
///    Transport errors (connection refused) return `HTTP_ERR_TRANSPORT` instead
///    of faking status 200; HTTP 404 returns `HTTP_OK` with `http_status == 404`;
///    and consecutive HTTP GET calls both succeed cleanly.
#[test]
fn p1297_http_error_layering_and_consecutive_requests() {
    let closed_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed_listener.local_addr().unwrap().port();
    drop(closed_listener);

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let live_port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let responses = [
            "HTTP/1.1 404 Not Found\r\nContent-Length: 7\r\nConnection: close\r\n\r\nmissing",
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nfirst",
            "HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsecond",
        ];
        for resp in responses {
            let (mut conn, _) = listener.accept().unwrap();
            let _req = read_http_req(&mut conn);
            conn.write_all(resp.as_bytes()).unwrap();
            let _ = conn.flush();
        }
    });

    let src = format!(
        r#"use std.httpclient.http_get
use std.httpclient.http_body_read_text
use std.httpclient.http_body_close
use std.httpclient.HTTP_OK
use std.httpclient.HTTP_ERR_TRANSPORT

fn main() int {{
    // 1. Transport error must NOT return ok/200.
    let r_dead = http_get("http://127.0.0.1:{closed_port}/dead")
    if (r_dead.ok || r_dead.err != HTTP_ERR_TRANSPORT()) {{ return 10 }}

    // 2. HTTP 404 is a valid HTTP response value, not a transport error.
    let r_404 = http_get("http://127.0.0.1:{live_port}/missing")
    if (!r_404.ok || r_404.err != HTTP_OK() || r_404.status != 404) {{ return 20 }}
    let b_404 = http_body_read_text(r_404.body_handle, 4096)
    let _c404 = http_body_close(r_404.body_handle)
    if (!b_404.ok || b_404.text != "missing") {{ return 21 }}

    // 3. Two consecutive 200 OK GET calls must both succeed cleanly.
    let r1 = http_get("http://127.0.0.1:{live_port}/one")
    if (!r1.ok || r1.status != 200) {{ return 30 }}
    let b1 = http_body_read_text(r1.body_handle, 4096)
    let _c1 = http_body_close(r1.body_handle)
    if (!b1.ok || b1.text != "first") {{ return 31 }}

    let r2 = http_get("http://127.0.0.1:{live_port}/two")
    if (!r2.ok || r2.status != 200) {{ return 40 }}
    let b2 = http_body_read_text(r2.body_handle, 4096)
    let _c2 = http_body_close(r2.body_handle)
    if (!b2.ok || b2.text != "second") {{ return 41 }}

    return 1297
}}
"#
    );

    let keep = [
        "bytes",
        "text",
        "url",
        "datetime",
        "syscommon",
        "sysplat_win",
        "time",
        "httpwire",
        "httpclient",
    ];
    let dir = scratch("http_err_consec");
    let prod = compile_sys(&src, &keep);
    let rc = run_av_i32(&prod, &dir.join("st"), &full_grants(true), "http_err_consec");
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rc, 1297);
}

/// 3. Migrated from `plan341_tests.rs` & `plan707_spike_tests.rs`:
///    `http_sse_next` reassembles a 3-byte UTF-8 character (`中`) split across
///    two separate TCP chunks without corruption.
#[test]
fn p1297_http_sse_utf8_split_across_tcp_chunks() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let _req = read_http_req(&mut conn);
        conn.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
        conn.write_all(b"data: hi-\xe4\xb8").unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(25));
        conn.write_all(b"\xad-ok\n\n").unwrap();
        conn.flush().unwrap();
    });

    let src = format!(
        r#"use std.httpclient.http_get
use std.httpclient.http_sse_next
use std.httpclient.http_body_close

fn main() int {{
    let resp = http_get("http://127.0.0.1:{port}/sse")
    if (!resp.ok || resp.status != 200) {{ return 10 }}
    let ev = http_sse_next(resp.body_handle)
    if (!ev.ok || ev.done || ev.data != "hi-中-ok") {{ return 20 }}
    let eof = http_sse_next(resp.body_handle)
    let _c = http_body_close(resp.body_handle)
    if (!eof.ok || !eof.done) {{ return 30 }}
    return 1297
}}
"#
    );

    let keep = [
        "bytes",
        "text",
        "url",
        "datetime",
        "syscommon",
        "sysplat_win",
        "time",
        "httpwire",
        "httpclient",
    ];
    let dir = scratch("http_sse_utf8");
    let prod = compile_sys(&src, &keep);
    let rc = run_av_i32(&prod, &dir.join("st"), &full_grants(true), "http_sse_utf8");
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rc, 1297);
}

/// 4. Migrated from `plan872_builtin_semantics_tests.rs`:
///    UTF-8 byte length (`.len()` / `byte_len`) vs Unicode scalar count
///    (`scalar_len` / `scalar_count`), `std.conv.to_int` edges, and
///    `std.mathx.{round_f, ln_f}`.
#[test]
fn p1297_str_utf8_bytes_vs_unicode_scalars_and_conv_math_edges() {
    let src = r#"use std.text.byte_len
use std.text.scalar_len
use std.unicode.scalar_count
use std.conv.to_int
use std.mathx.round_f
use std.mathx.ln_f

fn main() int {
    // 1. UTF-8 byte lengths vs Unicode scalar counts
    let empty_s = ""
    let zh = "中文"
    let mix = "a中b"
    if (empty_s.len() != 0 || empty_s.len_bytes() != 0 || byte_len(empty_s.clone()) != 0 || scalar_len(empty_s.clone()) != 0 || scalar_count(empty_s) != 0) {
        return 10
    }
    if (zh.len() != 2 || zh.len_bytes() != 6 || byte_len(zh.clone()) != 6 || scalar_len(zh.clone()) != 2 || scalar_count(zh) != 2) {
        return 11
    }
    if (mix.len() != 3 || mix.len_bytes() != 5 || byte_len(mix.clone()) != 5 || scalar_len(mix.clone()) != 3 || scalar_count(mix) != 3) {
        return 12
    }

    // 2. std.conv.to_int valid / negative / invalid fallback
    let p1 = to_int("42")
    is p1 {
        Some(v) -> { if (v != 42) { return 20 } }
        None -> { return 21 }
    }
    let p2 = to_int("-7")
    is p2 {
        Some(v) -> { if (v != -7) { return 22 } }
        None -> { return 23 }
    }
    let p3 = to_int("not-a-num")
    is p3 {
        Some(_) -> { return 24 }
        None -> {}
    }

    // 3. std.mathx round_f and ln_f
    if (round_f(2.5d) != 3.0d) { return 30 }
    if (round_f(-2.5d) != -3.0d) { return 31 }
    if (ln_f(1.0d) != 0.0d) { return 32 }

    return 1297
}
"#;

    let keep = ["bytes", "text", "unicode", "conv", "math", "mathx"];
    let dir = scratch("str_conv_math");
    let prod = compile_asm(src, &keep);
    let rc = run_av_i32(&prod, &dir.join("st"), &[], "str_conv_math");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rc, 1297);
}

/// 5. Migrated from `crates/auto-lang/tests/plan112_vm_sys_kill_gate.rs`:
///    Without `platform.process`, `std.process.child_spawn_piped` / `child_kill`
///    fails closed with `host.unauthorized`; with `platform.process` granted,
///    `child_kill` terminates the spawned child promptly.
#[test]
fn p1297_process_kill_grant_denial_and_authorized_kill() {
    let t0 = Instant::now();
    let src = r#"use std.process.child_spawn_piped
use std.process.child_kill
use std.process.child_wait
use std.process.child_release

fn main() int {
    let ph = child_spawn_piped("ping.exe", "-n", "10", "127.0.0.1", "")
    if (ph <= 0) { return 10 }
    let kr = child_kill(ph)
    let wr = child_wait(ph, 2000)
    let _rel = child_release(ph)
    if (kr != 0) { return 20 }
    if (wr < 0) { return 30 }
    return 1297
}
"#;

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
    let dir = scratch("proc_kill");
    let prod = compile_sys(src, &keep);

    // 1. Positive authorized kill
    let rc = run_av_i32(&prod, &dir.join("st_ok"), &full_grants(true), "proc_kill_ok");
    assert_eq!(rc, 1297);

    // 2. Negative control: missing `platform.process` must fail closed before spawning
    let target = PackageAvTarget::cold(&dir.join("st_deny"), &prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits::default();
    let denied = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &full_grants(false),
        &mut pio,
    );
    let _ = std::fs::remove_dir_all(&dir);
    match denied {
        Err(e) => {
            let msg = format!("{e:?}");
            assert!(
                msg.contains("platform.process"),
                "expected platform.process denial, got {msg}"
            );
        }
        Ok((out, _)) => panic!("expected capability denial, got {out:?}"),
    }
    assert!(
        t0.elapsed().as_secs_f64() < 10.0,
        "process kill test took too long: {:?}",
        t0.elapsed()
    );
}
