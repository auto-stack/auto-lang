//! PLAN-1180 T-05:
//! - V-01 (segment 3): Same-source HTTP file transactions (`std.http` C-01..C-04,
//!   `std.httpfile` 206 resume with strong `If-Range`, 200 full restart, raw &
//!   multipart upload, bad 206 / 416 / publish-failure controls) on REAL linked
//!   ordinary AC Windows PEs audited by `audit_ordinary_net_pe_imports`.
//! - V-03 (AC): Real ordinary AC PE absolute monotonic deadlines on slow TCP
//!   peer, real Windows named pipe, and stalling HTTP download.
//! - V-04 (AC): Real ordinary AC PE host cancellation before commit (in-flight
//!   write), after commit (late cancel), and controlled staging cleanup failure.
#![cfg(all(windows, target_arch = "x86_64"))]

use super::deadline_cancel_1180::reconcile_stage_journal;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{audit_ordinary_net_pe_imports, ALLOWED_ORDINARY_WS2_32_IMPORTS};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/achttp1180/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn full_ac_net_grants() -> Vec<String> {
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

fn compile_ac_sys(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| panic!("AC compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn compile_ac_raw(src: &str) -> PackageProduct {
    let ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: "main".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| panic!("AC raw compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn build_ac_pe_checked(prod: &PackageProduct, tag: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1180,
            &full_ac_net_grants(),
        )
        .unwrap_or_else(|e| panic!("AC build_checked_with_capabilities ({tag}): {e:?}"));
    let pe_bytes = std::fs::read(&built.exe_path).expect("read linked AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes)
        .unwrap_or_else(|e| panic!("PE audit ({tag}): {e:?}"));
    let ws2_syms: Vec<&str> = report
        .symbols
        .iter()
        .filter(|(dll, _)| dll.eq_ignore_ascii_case("ws2_32.dll"))
        .map(|(_, s)| s.as_str())
        .collect();
    assert!(!ws2_syms.is_empty(), "{tag}: expected real ws2_32.dll imports");
    for sym in &ws2_syms {
        assert!(
            ALLOWED_ORDINARY_WS2_32_IMPORTS.contains(sym),
            "{tag}: unexpected ws2_32 symbol {sym}"
        );
    }
    (dir, built.exe_path)
}

fn payload(seed: u32, n: usize) -> Vec<u8> {
    (0..n).map(|i| ((seed + i as u32 * 11) % 251) as u8).collect()
}

fn read_http_request(conn: &mut std::net::TcpStream) -> Vec<u8> {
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
        let head_str = String::from_utf8_lossy(&req[..pos]).to_ascii_lowercase();
        let cl: usize = head_str
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let target_len = pos + 4 + cl;
        while req.len() < target_len {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
    }
    req
}

/// Multi-route loopback HTTP/1.1 server for V-01 AC HTTP tests. Serves `count`
/// sequential connections and records every request received.
fn spawn_multi_http_server(
    count: usize,
    full_body: Vec<u8>,
) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let mut reqs = Vec::with_capacity(count);
        for _ in 0..count {
            let (mut conn, _) = listener.accept().unwrap();
            let req = read_http_request(&mut conn);
            let first_line = String::from_utf8_lossy(&req)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            let resp: Vec<u8> = if first_line.contains(" /ok ") {
                let mut r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    full_body.len()
                )
                .into_bytes();
                r.extend_from_slice(&full_body);
                r
            } else if first_line.contains(" /notfound ") {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnope"
                    .to_vec()
            } else if first_line.contains(" /resume206 ") {
                let tail = &full_body[100..];
                let mut r = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 100-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    full_body.len() - 1,
                    full_body.len(),
                    tail.len()
                )
                .into_bytes();
                r.extend_from_slice(tail);
                r
            } else if first_line.contains(" /resume200 ") {
                let mut r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    full_body.len()
                )
                .into_bytes();
                r.extend_from_slice(&full_body);
                r
            } else if first_line.contains(" /resume416 ") {
                b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec()
            } else if first_line.contains(" /bad206 ") {
                let tail = &full_body[100..];
                // Wrong start (50 instead of 100)
                let mut r = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 50-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    full_body.len() - 1,
                    full_body.len(),
                    tail.len()
                )
                .into_bytes();
                r.extend_from_slice(tail);
                r
            } else if first_line.contains(" /upload ") {
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK".to_vec()
            } else {
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec()
            };
            let _ = conn.write_all(&resp);
            let _ = conn.flush();
            reqs.push(req);
        }
        reqs
    });
    (addr, handle)
}

/// V-01 (segment 3a): C-01 download + C-04 transfer_download/transfer_wait
/// (success atomic replace + 404 keeps existing target) on a REAL ordinary AC PE.
#[test]
fn ac_1180_v01_http_c01_download_and_c04_transfer_pe() {
    let t0 = Instant::now();
    let data = scratch("v01_http_c01_c04_data");
    let body = payload(5, 300);
    let dst1 = data.join("c01.bin");
    let dst4_ok = data.join("c04_ok.bin");
    let dst4_404 = data.join("c04_404.bin");
    std::fs::write(&dst4_ok, b"OLD-C04").unwrap();
    std::fs::write(&dst4_404, b"KEEP-404").unwrap();

    let (addr, srv) = spawn_multi_http_server(3, body.clone());
    let port = addr.port();
    let src = format!(
        r#"use std.http.download
use std.http.transfer_download
use std.http.transfer_wait

fn rd32(r int, off int) int {{
    let b0 = mem_read_u8(r, off)
    let b1 = mem_read_u8(r, off + 1)
    let b2 = mem_read_u8(r, off + 2)
    let b3 = mem_read_u8(r, off + 3)
    return b0 + b1 * 256 + b2 * 65536 + b3 * 16777216
}}

fn main() int {{
    // C-01: 200 download -> true
    if (!download("http://127.0.0.1:{port}/ok", "{}")) {{ return 10 }}

    // C-04: atomic replace + typed receipt
    let rec = mem_alloc(32)
    let c1 = transfer_download("http://127.0.0.1:{port}/ok", "{}", rec)
    let w1 = transfer_wait(rec)
    if (c1 != 0 || w1 != 0) {{ return 20 + c1 }}
    if (rd32(rec, 0) != 200 || rd32(rec, 4) != 300 || rd32(rec, 8) != 300 || rd32(rec, 16) != 1) {{
        return 25
    }}

    // C-04 failure control: 404 preserves old target
    let rec2 = mem_alloc(32)
    let c2 = transfer_download("http://127.0.0.1:{port}/notfound", "{}", rec2)
    let w2 = transfer_wait(rec2)
    let _f1 = mem_free(rec)
    let _f2 = mem_free(rec2)
    if (c2 != 1 || w2 != 1) {{ return 30 + c2 }}
    return 0
}}
"#,
        fwd(&dst1),
        fwd(&dst4_ok),
        fwd(&dst4_404)
    );

    let prod = compile_ac_sys(&src);
    let (bdir, exe) = build_ac_pe_checked(&prod, "v01_http_c01_c04_pe");
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run AC C-01/C-04 PE");
    let reqs = srv.join().unwrap();

    let d1 = std::fs::read(&dst1).unwrap_or_default();
    let d4_ok = std::fs::read(&dst4_ok).unwrap_or_default();
    let d4_404 = std::fs::read(&dst4_404).unwrap_or_default();
    let part_any = data.join("c01.bin.part").exists()
        || data.join("c04_ok.bin.part").exists()
        || data.join("c04_404.bin.part").exists();
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&data);

    assert_eq!(
        run.status.code(),
        Some(0),
        "AC C-01/C-04 PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(reqs.len(), 3, "server observed 3 HTTP requests");
    assert_eq!(d1, body, "C-01 disk == response body");
    assert_eq!(d4_ok, body, "C-04 replaced target == response body");
    assert_eq!(d4_404, b"KEEP-404", "404 kept old target untouched");
    assert!(!part_any, "no staging file survives");
    eprintln!(
        "[ac_http_1180] V-01 C-01/C-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-01 (segment 3b): C-02 206 resume, 200 full restart, strong `If-Range` 206
/// (`resume_checked`), 416 refusal, and bad-206 start refusal on a REAL
/// ordinary AC PE.
#[test]
fn ac_1180_v01_http_c02_resume_if_range_200_416_and_bad206_pe() {
    let t0 = Instant::now();
    let data = scratch("v01_http_c02_data");
    let full = payload(17, 300);
    let dst_206 = data.join("r206.bin");
    let dst_200 = data.join("r200.bin");
    let dst_ifr = data.join("rifr.bin");
    let stg_ifr = data.join("rifr.bin.part");
    let dst_416 = data.join("r416.bin");
    let dst_bad = data.join("rbad.bin");
    let stg_bad = data.join("rbad.bin.part");
    for p in [&dst_206, &dst_200, &dst_ifr, &dst_416, &dst_bad] {
        std::fs::write(p, &full[..100]).unwrap();
    }

    // 6 requests: (1) /resume206, (2) /resume200 (200->restart), (3) /resume200 (whole GET),
    // (4) /resume206 with If-Range, (5) /resume416, (6) /bad206.
    let (addr, srv) = spawn_multi_http_server(6, full.clone());
    let port = addr.port();
    let ifr_req = b"GET /resume206 HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=100-\r\nIf-Range: \"v1\"\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n";
    let bad_req = b"GET /bad206 HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=100-\r\nIf-Range: \"v1\"\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n";
    let mut ifr_push = String::new();
    for &b in ifr_req {
        ifr_push.push_str(&format!("    req_ifr.push({b})\n"));
    }
    let mut bad_push = String::new();
    for &b in bad_req {
        bad_push.push_str(&format!("    req_bad.push({b})\n"));
    }
    let src = format!(
        r#"use std.http.download_resume
use std.httpfile.copy_prefix
use std.httpfile.resume_checked
use std.sysplat_win.pf_publish
use std.sysplat_win.pf_delete

fn main() int {{
    // (a) C-02 206 resume splices 100 -> 300
    if (!download_resume("http://127.0.0.1:{port}/resume206", "{}", 100)) {{ return 10 }}
    // (b) C-02 200 restarts whole download
    if (!download_resume("http://127.0.0.1:{port}/resume200", "{}", 100)) {{ return 20 }}
    // (c) Strong If-Range 206 via resume_checked
    let pre = copy_prefix("{}", "{}", 100)
    if (pre != 100) {{ return 30 }}
    let req_ifr = List<int>.new()
{ifr_push}    let rc_ifr = resume_checked("127.0.0.1", {port}, req_ifr, "{}", 100, 0)
    if (rc_ifr != 0) {{ return 35 - rc_ifr }}
    let pub_ifr = pf_publish("{}", "{}", 0)
    if (pub_ifr != 0) {{ return 38 }}
    // (d) C-02 416 returns false and keeps old 100-byte target
    if (download_resume("http://127.0.0.1:{port}/resume416", "{}", 100)) {{ return 40 }}
    // (e) Bad 206 start (50 != 100) -> -29, old target untouched, staging deleted
    let pre2 = copy_prefix("{}", "{}", 100)
    if (pre2 != 100) {{ return 50 }}
    let req_bad = List<int>.new()
{bad_push}    let rc_bad = resume_checked("127.0.0.1", {port}, req_bad, "{}", 100, 0)
    let _del = pf_delete("{}")
    if (rc_bad != -29) {{ return 55 - rc_bad }}
    return 0
}}
"#,
        fwd(&dst_206),
        fwd(&dst_200),
        fwd(&dst_ifr),
        fwd(&stg_ifr),
        fwd(&stg_ifr),
        fwd(&stg_ifr),
        fwd(&dst_ifr),
        fwd(&dst_416),
        fwd(&dst_bad),
        fwd(&stg_bad),
        fwd(&stg_bad),
        fwd(&stg_bad)
    );

    let prod = compile_ac_sys(&src);
    let (bdir, exe) = build_ac_pe_checked(&prod, "v01_http_c02_pe");
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run AC C-02 PE");
    let reqs = srv.join().unwrap();

    let d_206 = std::fs::read(&dst_206).unwrap_or_default();
    let d_200 = std::fs::read(&dst_200).unwrap_or_default();
    let d_ifr = std::fs::read(&dst_ifr).unwrap_or_default();
    let d_416 = std::fs::read(&dst_416).unwrap_or_default();
    let d_bad = std::fs::read(&dst_bad).unwrap_or_default();
    let any_part = stg_ifr.exists()
        || stg_bad.exists()
        || data.join("r206.bin.part").exists()
        || data.join("r416.bin.part").exists();
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&data);

    assert_eq!(
        run.status.code(),
        Some(0),
        "AC C-02 PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(reqs.len(), 6, "server observed all 6 resume requests");
    assert!(
        String::from_utf8_lossy(&reqs[3]).contains("If-Range: \"v1\""),
        "server observed strong If-Range header"
    );
    assert_eq!(d_206, full, "206 spliced target exact");
    assert_eq!(d_200, full, "200 full restart target exact");
    assert_eq!(d_ifr, full, "If-Range 206 target exact");
    assert_eq!(d_416, full[..100].to_vec(), "416 kept old prefix");
    assert_eq!(d_bad, full[..100].to_vec(), "bad 206 kept old prefix");
    assert!(!any_part, "no staging survives");
    eprintln!(
        "[ac_http_1180] V-01 C-02/If-Range/200/416/bad206 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-01 (segment 3c): C-03 multipart upload, raw upload, and `mode=1` publish
/// failure (preserves existing target & cleans staging) on a REAL ordinary AC PE.
#[test]
fn ac_1180_v01_http_c03_upload_raw_multipart_and_publish_fail_pe() {
    let t0 = Instant::now();
    let data = scratch("v01_http_c03_data");
    let up_bytes = payload(29, 300);
    let up_file = data.join("payload.bin");
    std::fs::write(&up_file, &up_bytes).unwrap();
    let existing = data.join("locked_dst.bin");
    let stg = data.join("locked_dst.bin.part");
    std::fs::write(&existing, b"EXISTING-KEEP").unwrap();
    std::fs::write(&stg, b"NEW-STAGED").unwrap();

    let (addr, srv) = spawn_multi_http_server(2, Vec::new());
    let port = addr.port();
    let raw_head = b"POST /upload HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n";
    let mut head_push = String::new();
    for &b in raw_head {
        head_push.push_str(&format!("    head.push({b})\n"));
    }
    let src = format!(
        r#"use std.http.upload
use std.httpfile.upload_file
use std.sysplat_win.pf_publish
use std.sysplat_win.pf_delete

fn rd32(r int, off int) int {{
    let b0 = mem_read_u8(r, off)
    let b1 = mem_read_u8(r, off + 1)
    let b2 = mem_read_u8(r, off + 2)
    let b3 = mem_read_u8(r, off + 3)
    return b0 + b1 * 256 + b2 * 65536 + b3 * 16777216
}}

fn main() int {{
    // (a) C-03 multipart upload
    let rec1 = mem_alloc(32)
    let c1 = upload("http://127.0.0.1:{port}/upload", "{}", rec1)
    if (c1 != 0) {{ return 10 + c1 }}
    if (rd32(rec1, 0) != 200 || rd32(rec1, 4) != 300 || rd32(rec1, 8) != 300 || rd32(rec1, 16) != 1) {{
        return 15
    }}
    let _f1 = mem_free(rec1)

    // (b) Raw streaming upload
    let rec2 = mem_alloc(32)
    let head = List<int>.new()
{head_push}    let part = List<int>.new()
    let tail = List<int>.new()
    let rc2 = upload_file("127.0.0.1", {port}, "{}", head, part, tail, rec2)
    let _f2 = mem_free(rec2)
    if (rc2 != 0) {{ return 20 - rc2 }}

    // (c) Publish failure (fail-if-exists onto existing target) -> -8, clean staging
    let pub_rc = pf_publish("{}", "{}", 1)
    let _del = pf_delete("{}")
    if (pub_rc != -8) {{ return 30 - pub_rc }}
    return 0
}}
"#,
        fwd(&up_file),
        fwd(&up_file),
        fwd(&stg),
        fwd(&existing),
        fwd(&stg)
    );

    let prod = compile_ac_sys(&src);
    let (bdir, exe) = build_ac_pe_checked(&prod, "v01_http_c03_pe");
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run AC C-03 PE");
    let reqs = srv.join().unwrap();

    let kept = std::fs::read(&existing).unwrap_or_default();
    let stg_exists = stg.exists();
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&data);

    assert_eq!(
        run.status.code(),
        Some(0),
        "AC C-03 PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(reqs.len(), 2, "server observed multipart + raw uploads");
    // Multipart request contains exact boundary framing, filename="payload.bin",
    // closing boundary, and exact 300-byte payload.
    let mp_str = String::from_utf8_lossy(&reqs[0]);
    assert!(mp_str.contains("--ACE1147BND\r\n"), "multipart open boundary");
    assert!(mp_str.contains("Content-Disposition: form-data; name=\"file\"; filename=\"payload.bin\""));
    assert!(mp_str.contains("--ACE1147BND--"), "multipart close boundary");
    assert!(
        reqs[0].windows(up_bytes.len()).any(|w| w == up_bytes.as_slice()),
        "multipart request body contains exact file bytes"
    );
    // Raw upload ends with exact 300-byte payload.
    assert!(reqs[1].ends_with(&up_bytes), "raw upload body exact");
    assert_eq!(kept, b"EXISTING-KEEP", "publish fail preserved old target");
    assert!(!stg_exists, "staging cleaned after publish fail");
    eprintln!(
        "[ac_http_1180] V-01 C-03/raw/publish-fail AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

// ---- V-03 & V-04 on REAL ordinary AC Windows PE ----------------------------

#[link(name = "kernel32")]
extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        max_instances: u32,
        out_buf: u32,
        in_buf: u32,
        default_timeout: u32,
        sec: *mut u8,
    ) -> isize;
    fn ConnectNamedPipe(h: isize, overlapped: *mut u8) -> i32;
    fn WriteFile(h: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut u8) -> i32;
    fn FlushFileBuffers(h: isize) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

fn emit_w16_writes(region_var: &str, text: &str) -> (String, usize) {
    let mut out = String::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    for (i, &u) in units.iter().enumerate() {
        let lo = (u & 0xFF) as i32;
        let hi = (u >> 8) as i32;
        out.push_str(&format!(
            "    let _u{region_var}_{i}_l = mem_write_u8({region_var}, {}, {lo})\n    let _u{region_var}_{i}_h = mem_write_u8({region_var}, {}, {hi})\n",
            i * 2,
            i * 2 + 1
        ));
    }
    (out, units.len())
}

/// V-03 on REAL ordinary AC PE: slow TCP source (short read 4, -11 timeout,
/// -11 overdue retry, 0 EOF) + slow Windows named pipe (short read 3, -11
/// timeout, -11 overdue retry, 0 EOF) + slow TCP sink write deadline (-11).
#[test]
fn ac_1180_v03_real_pe_deadline_tcp_pipe_and_sink() {
    let t0 = Instant::now();
    // (1) Slow TCP source peer
    let tcp_l = TcpListener::bind("127.0.0.1:0").unwrap();
    let tcp_addr = tcp_l.local_addr().unwrap();
    let tcp_srv = std::thread::spawn(move || {
        let (mut s, _) = tcp_l.accept().unwrap();
        std::thread::sleep(Duration::from_millis(40));
        let _ = s.write_all(b"PING");
        let _ = s.flush();
        std::thread::sleep(Duration::from_millis(320));
    });

    // (2) Real Windows named pipe slow source
    let pipe_name = format!("ace_p1180_v03_ac_{}", std::process::id());
    let pipe_raw = format!(r"\\.\pipe\{pipe_name}");
    let wide: Vec<u16> = pipe_raw.encode_utf16().chain(std::iter::once(0)).collect();
    let pipe = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            0x0000_0002,
            0x0000_0000,
            1,
            4096,
            4096,
            0,
            core::ptr::null_mut(),
        )
    };
    assert!(pipe != -1 && pipe != 0);
    let pipe_srv = std::thread::spawn(move || {
        let _ = unsafe { ConnectNamedPipe(pipe, core::ptr::null_mut()) };
        std::thread::sleep(Duration::from_millis(45));
        let mut w: u32 = 0;
        let _ = unsafe { WriteFile(pipe, b"ABC".as_ptr(), 3, &mut w, core::ptr::null_mut()) };
        let _ = unsafe { FlushFileBuffers(pipe) };
        std::thread::sleep(Duration::from_millis(320));
        let _ = unsafe { CloseHandle(pipe) };
    });

    // (3) Slow TCP sink peer (accepts without reading)
    let sink_l = TcpListener::bind("127.0.0.1:0").unwrap();
    let sink_addr = sink_l.local_addr().unwrap();
    let sink_srv = std::thread::spawn(move || {
        let (_conn, _) = sink_l.accept().unwrap();
        std::thread::sleep(Duration::from_millis(600));
    });

    let (pipe_writes, pipe_units) = emit_w16_writes("preg", &pipe_raw);
    let src = format!(
        r#"fn d_add_lo(lo int, delta int) int {{
    if (lo >= 0) {{
        let room = 2147483647 - lo
        if (delta <= room) {{ return lo + delta }}
        let over = delta - room - 1
        return (-2147483647 - 1) + over
    }}
    return lo + delta
}}

fn d_add_hi(lo int, hi int, delta int) int {{
    if (lo < 0) {{
        if (lo + delta >= 0) {{ return hi + 1 }}
    }}
    return hi
}}

fn main() int {{
    let buf = mem_alloc(64)
    if (buf < 0) {{ return 10 }}

    // (1) Slow TCP source
    let s = net_tcp_connect("127.0.0.1", {})
    if (s <= 0) {{ return 20 - s }}
    if (net_tcp_read_into_deadline(s, buf, 0, 16, -1, -1) != -7) {{ return 21 }}
    let t0 = clock_mono_ms()
    let dlo = d_add_lo(t0, 200)
    let dhi = d_add_hi(t0, clock_hi(), 200)
    if (net_tcp_read_into_deadline(s, buf, 0, 16, dlo, dhi) != 4) {{ return 22 }}
    if (mem_read_u8(buf, 0) != 80 || mem_read_u8(buf, 3) != 71) {{ return 23 }}
    if (net_tcp_read_into_deadline(s, buf, 4, 12, dlo, dhi) != -11) {{ return 24 }}
    if (net_tcp_read_into_deadline(s, buf, 4, 12, dlo, dhi) != -11) {{ return 25 }}
    let t1 = clock_mono_ms()
    if (t1 - t0 < 140) {{ return 26 }}
    let elo = d_add_lo(t1, 1500)
    let ehi = d_add_hi(t1, clock_hi(), 1500)
    if (net_tcp_read_into_deadline(s, buf, 4, 12, elo, ehi) != 0) {{ return 27 }}
    let _sc = net_tcp_close(s)

    // (2) Slow Windows named pipe source
    let preg = mem_alloc(512)
{pipe_writes}    let fh = file_open_w16(preg, 0, {pipe_units}, 1)
    let _fp = mem_free(preg)
    if (fh < 0) {{ return 30 - fh }}
    let f0 = clock_mono_ms()
    let fdlo = d_add_lo(f0, 200)
    let fdhi = d_add_hi(f0, clock_hi(), 200)
    if (file_read_some_deadline(fh, buf, 0, 16, fdlo, fdhi) != 3) {{ return 31 }}
    if (mem_read_u8(buf, 0) != 65 || mem_read_u8(buf, 2) != 67) {{ return 32 }}
    if (file_read_some_deadline(fh, buf, 3, 13, fdlo, fdhi) != -11) {{ return 33 }}
    if (file_read_some_deadline(fh, buf, 3, 13, fdlo, fdhi) != -11) {{ return 34 }}
    let f1 = clock_mono_ms()
    let felo = d_add_lo(f1, 1500)
    let fehi = d_add_hi(f1, clock_hi(), 1500)
    if (file_read_some_deadline(fh, buf, 3, 13, felo, fehi) != 0) {{ return 35 }}
    let _fc = file_close(fh)
    let _fb = mem_free(buf)

    // (3) Slow TCP sink write deadline (uses transfer budget > 1 MiB)
    let ss = net_tcp_connect("127.0.0.1", {})
    if (ss <= 0) {{ return 40 - ss }}
    let _tb = transfer_begin(16777216)
    let big = mem_alloc(65536)
    let w0 = clock_mono_ms()
    let wdlo = d_add_lo(w0, 200)
    let wdhi = d_add_hi(w0, clock_hi(), 200)
    var sent = 0
    var got_to = 0
    var i = 0
    for (i < 200 && got_to == 0) {{
        let w = net_tcp_write_region_deadline(ss, big, 0, 65536, wdlo, wdhi)
        if (w == -11) {{ got_to = 1 }} else {{
            if (w <= 0) {{ return 45 - w }}
            sent = sent + w
        }}
        i = i + 1
    }}
    let _sc2 = net_tcp_close(ss)
    let _te = transfer_end()
    let _fbig = mem_free(big)
    if (got_to != 1 || sent <= 0) {{ return 49 }}
    return 0
}}
"#,
        tcp_addr.port(),
        sink_addr.port()
    );

    let prod = compile_ac_raw(&src);
    let (bdir, exe) = build_ac_pe_checked(&prod, "v03_ac_pe");
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run AC V-03 PE");
    let _ = std::net::TcpStream::connect(tcp_addr);
    let _ = std::net::TcpStream::connect(sink_addr);
    let _ = std::fs::File::open(&pipe_raw);
    let _ = tcp_srv.join();
    let _ = pipe_srv.join();
    let _ = sink_srv.join();
    let _ = std::fs::remove_dir_all(&bdir);

    assert_eq!(
        run.status.code(),
        Some(0),
        "AC V-03 real PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[ac_http_1180] V-03 AC real PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

/// V-04 on REAL ordinary AC PE: pre-commit cancel (in-flight write, old target
/// preserved, staging cleaned), post-commit late cancel (committed target
/// preserved), and controlled cleanup failure (named error + exact path).
#[test]
fn ac_1180_v04_real_pe_cancel_before_after_publish_and_cleanup_failure() {
    let t0 = Instant::now();
    let (m_w, m_u) = emit_w16_writes("kmode", "V04_MODE");
    let (p_w, p_u) = emit_w16_writes("kport", "V04_PORT");
    let (s_w, s_u) = emit_w16_writes("kstg", "V04_STAGE");
    let (d_w, d_u) = emit_w16_writes("kdst", "V04_DST");
    let src = format!(
        r#"fn d_add_lo(lo int, delta int) int {{
    if (lo >= 0) {{
        let room = 2147483647 - lo
        if (delta <= room) {{ return lo + delta }}
        let over = delta - room - 1
        return (-2147483647 - 1) + over
    }}
    return lo + delta
}}

fn d_add_hi(lo int, hi int, delta int) int {{
    if (lo < 0) {{
        if (lo + delta >= 0) {{ return hi + 1 }}
    }}
    return hi
}}

fn parse_w16_int(reg int, units int) int {{
    var acc = 0
    var i = 0
    for (i < units) {{
        let ch = mem_read_u8(reg, i * 2)
        if (ch >= 48 && ch <= 57) {{ acc = acc * 10 + (ch - 48) }}
        i = i + 1
    }}
    return acc
}}

fn main() int {{
    let kmode = mem_alloc(32)
    let kport = mem_alloc(32)
    let kstg = mem_alloc(32)
    let kdst = mem_alloc(32)
{m_w}{p_w}{s_w}{d_w}
    let vmode = mem_alloc(32)
    let vport = mem_alloc(32)
    let vstg = mem_alloc(1024)
    let vdst = mem_alloc(1024)
    let _mn = env_get_w16(kmode, 0, {m_u}, vmode, 16)
    let pn = env_get_w16(kport, 0, {p_u}, vport, 16)
    let sn = env_get_w16(kstg, 0, {s_u}, vstg, 512)
    let dn = env_get_w16(kdst, 0, {d_u}, vdst, 512)
    let port = parse_w16_int(vport, pn)
    let is_post = mem_read_u8(vmode, 2) == 111

    let buf = mem_alloc(32)
    let sig = mem_alloc(16)
    let _reg = file_stage_register_w16(vstg, 0, sn)
    let fh = file_open_w16(vstg, 0, sn, 14)
    if (fh < 0) {{ return 100 - fh }}
    if (is_post) {{
        let _w0 = mem_write_u8(buf, 0, 67)
        let _w1 = mem_write_u8(buf, 1, 79)
        let _w2 = mem_write_u8(buf, 2, 77)
        let _w3 = mem_write_u8(buf, 3, 77)
        let _w4 = mem_write_u8(buf, 4, 73)
        let _w5 = mem_write_u8(buf, 5, 84)
        let _w6 = mem_write_u8(buf, 6, 84)
        let _w7 = mem_write_u8(buf, 7, 69)
        let _w8 = mem_write_u8(buf, 8, 68)
        let _w9 = mem_write_u8(buf, 9, 45)
        let _w10 = mem_write_u8(buf, 10, 78)
        let _w11 = mem_write_u8(buf, 11, 69)
        let _w12 = mem_write_u8(buf, 12, 87)
        let _wr = file_write_some(fh, buf, 0, 13)
        let _fl = file_flush(fh)
        let _cl = file_close(fh)
        let pub_rc = file_publish_w16(vstg, 0, sn, vdst, 0, dn, 0)
        if (pub_rc != 0) {{ return 120 - pub_rc }}
        let _s0 = mem_write_u8(sig, 0, 67)
        let _s1 = mem_write_u8(sig, 1, 79)
        let _s2 = mem_write_u8(sig, 2, 77)
        let _s3 = mem_write_u8(sig, 3, 77)
        let _s4 = mem_write_u8(sig, 4, 73)
        let _s5 = mem_write_u8(sig, 5, 84)
        let sock = net_tcp_connect("127.0.0.1", port)
        let _sw = net_tcp_write_region(sock, sig, 0, 6)
        let t0 = clock_mono_ms()
        let dlo = d_add_lo(t0, 10000)
        let dhi = d_add_hi(t0, clock_hi(), 10000)
        let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
        return 0
    }}
    let _p0 = mem_write_u8(buf, 0, 80)
    let _p1 = mem_write_u8(buf, 1, 65)
    let _p2 = mem_write_u8(buf, 2, 82)
    let _p3 = mem_write_u8(buf, 3, 84)
    let _p4 = mem_write_u8(buf, 4, 73)
    let _p5 = mem_write_u8(buf, 5, 65)
    let _p6 = mem_write_u8(buf, 6, 76)
    let _wr = file_write_some(fh, buf, 0, 7)
    let _fl = file_flush(fh)
    let _s0 = mem_write_u8(sig, 0, 73)
    let _s1 = mem_write_u8(sig, 1, 78)
    let _s2 = mem_write_u8(sig, 2, 70)
    let _s3 = mem_write_u8(sig, 3, 76)
    let _s4 = mem_write_u8(sig, 4, 71)
    let _s5 = mem_write_u8(sig, 5, 84)
    let sock = net_tcp_connect("127.0.0.1", port)
    let _sw = net_tcp_write_region(sock, sig, 0, 6)
    let t0 = clock_mono_ms()
    let dlo = d_add_lo(t0, 10000)
    let dhi = d_add_hi(t0, clock_hi(), 10000)
    let _wait = net_tcp_read_into_deadline(sock, sig, 0, 8, dlo, dhi)
    let _cl = file_close(fh)
    let _pub = file_publish_w16(vstg, 0, sn, vdst, 0, dn, 0)
    return 0
}}
"#
    );

    let prod = compile_ac_raw(&src);
    let (bdir, exe) = build_ac_pe_checked(&prod, "v04_ac_pe");
    let work = scratch("v04_ac_work");

    // (a) Pre-commit cancel
    {
        let dst = work.join("pre_ac.bin");
        let staging = work.join("pre_ac.bin.part");
        let journal = work.join("pre_ac.journal");
        std::fs::write(&dst, b"ORIGINAL-AC").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut child = std::process::Command::new(&exe)
            .current_dir(&bdir)
            .env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "pre")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst))
            .spawn()
            .expect("spawn AC pre PE");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT", "AC pre sync");
        let _ = child.kill();
        let _ = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        assert!(rec.errors.is_empty(), "AC pre cleanup errors: {:?}", rec.errors);
        assert_eq!(rec.cleaned.len(), 1, "AC pre cleaned staging: {rec:?}");
        assert_eq!(std::fs::read(&dst).unwrap(), b"ORIGINAL-AC");
        assert!(!staging.exists());
    }

    // (b) Post-commit late cancel
    {
        let dst = work.join("post_ac.bin");
        let staging = work.join("post_ac.bin.part");
        let journal = work.join("post_ac.journal");
        std::fs::write(&dst, b"OLD-AC-POST").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut child = std::process::Command::new(&exe)
            .current_dir(&bdir)
            .env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "post")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst))
            .spawn()
            .expect("spawn AC post PE");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"COMMIT", "AC post sync");
        let _ = child.kill();
        let _ = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        assert!(rec.errors.is_empty(), "AC post cleanup errors: {:?}", rec.errors);
        assert_eq!(rec.committed.len(), 1, "AC commit journaled");
        assert_eq!(std::fs::read(&dst).unwrap(), b"COMMITTED-NEW");
        assert!(!staging.exists());
    }

    // (c) Controlled cleanup failure
    {
        let dst = work.join("lock_ac.bin");
        let staging = work.join("lock_ac.bin.part");
        let journal = work.join("lock_ac.journal");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut child = std::process::Command::new(&exe)
            .current_dir(&bdir)
            .env("ACE_STAGE_JOURNAL", &journal)
            .env("V04_MODE", "pre")
            .env("V04_PORT", port.to_string())
            .env("V04_STAGE", fwd(&staging))
            .env("V04_DST", fwd(&dst))
            .spawn()
            .expect("spawn AC lock PE");
        let (mut conn, _) = listener.accept().unwrap();
        let mut msg = [0u8; 6];
        conn.read_exact(&mut msg).unwrap();
        assert_eq!(&msg, b"INFLGT", "AC lock sync");
        let locker = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001 | 0x0000_0002)
            .open(&staging)
            .expect("lock staging without delete share");
        let _ = child.kill();
        let _ = child.wait().unwrap();
        let rec = reconcile_stage_journal(&journal);
        drop(locker);
        assert!(!dst.exists(), "AC absent target stays absent");
        assert_eq!(rec.errors.len(), 1, "AC expected 1 cleanup error: {rec:?}");
        assert!(rec.errors[0].path.replace('\\', "/").ends_with("lock_ac.bin.part"));
        assert!(rec.errors[0].detail.contains("staging.cleanup-failed"));
    }

    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&work);
    eprintln!(
        "[ac_http_1180] V-04 AC real PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
