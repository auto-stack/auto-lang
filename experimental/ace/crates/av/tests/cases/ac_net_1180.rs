//! PLAN-1180 T-02 (D-1147-04 ruling (a)): the ordinary AC package lane's
//! Windows network body — reachable AND explicitly authorized WinSock calls
//! link a minimal `ws2_32.dll` import set, audited on the REAL linked PE.
//!
//! V-01 (segments 1 & 2): the same ordinary project runs file round-trip and
//! TCP loopback on a real PE with import audit reports;
//! V-02: three negative controls (no net grant, file-only grant, forbidden
//! extra WinSock symbol on a real linked PE) plus unused-declaration,
//! extra-DLL, ordinal-import, and default/file-only/scheduler policy controls.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{
    audit_ordinary_net_pe_imports, audit_ordinary_pe_imports, audit_pe_imports,
    ALLOWED_ORDINARY_WS2_32_IMPORTS,
};
use ace_native::sched::audit_sched_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/acnet1180/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn file_grants() -> Vec<String> {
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
    ]
}

fn file_and_net_grants() -> Vec<String> {
    let mut g = file_grants();
    g.extend([
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]);
    g
}

fn compile_ordinary_project(files: &[(&str, &str)]) -> PackageProduct {
    let files: Vec<(String, String)> = files
        .iter()
        .map(|(name, src)| (name.to_string(), src.to_string()))
        .collect();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx).unwrap();
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

struct AcRun {
    build_err: Option<String>,
    exit_code: Option<i32>,
    pe_bytes: Option<Vec<u8>>,
    stderr: String,
}

fn build_and_run_ac(prod: &PackageProduct, grants: &[String], tag: &str) -> AcRun {
    let dir = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let built = if grants.is_empty() {
        driver.build_checked(&prod.compiled.checked, "d_main", &dir, None, None, 1180)
    } else {
        driver.build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1180,
            grants,
        )
    };
    let out = match built {
        Err(e) => AcRun {
            build_err: Some(format!("{e:?}")),
            exit_code: None,
            pe_bytes: None,
            stderr: String::new(),
        },
        Ok(b) => {
            let pe_bytes = std::fs::read(&b.exe_path).ok();
            let run = std::process::Command::new(&b.exe_path)
                .current_dir(&dir)
                .output()
                .expect("run ordinary AC PE");
            AcRun {
                build_err: None,
                exit_code: run.status.code(),
                pe_bytes,
                stderr: String::from_utf8_lossy(&run.stderr).into_owned(),
            }
        }
    };
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// Helper module shared by the V-01/V-02 ordinary multi-file project: both the
/// file-only entry and the TCP entry live in the SAME project structure.
const HELPER_MOD: &str = r#"use std.sysplat_win.pf_open
use std.sysplat_win.pf_read_some
use std.sysplat_win.pf_write_some
use std.sysplat_win.pf_flush
use std.sysplat_win.pf_close
use std.sysplat_win.OPEN_READ
use std.sysplat_win.OPEN_WRITE
use std.sysplat_win.OPEN_CREATE
use std.sysplat_win.OPEN_TRUNCATE

pub fn fill_seq(region int, n int, k int) int {
    if (k >= n) {
        return 0
    }
    let _w = mem_write_u8(region, k, (k * 7 + 3) % 251)
    return fill_seq(region, n, k + 1)
}

pub fn check_seq(region int, n int, k int) int {
    if (k >= n) {
        return 0
    }
    let got = mem_read_u8(region, k)
    let want = (k * 7 + 3) % 251
    if (got != want) {
        return k + 1
    }
    return check_seq(region, n, k + 1)
}

pub fn file_roundtrip(path Str, n int) int {
    let out = mem_alloc(n)
    if (out < 0) {
        return 100 - out
    }
    let _f = fill_seq(out, n, 0)
    let h = pf_open(path.clone(), OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {
        let _u = mem_free(out)
        return 200 - h
    }
    let w = pf_write_some(h, out, 0, n)
    let fl = pf_flush(h)
    let c1 = pf_close(h)
    if (w != n || fl != 0 || c1 != 0) {
        let _u = mem_free(out)
        return 300
    }
    let h2 = pf_open(path, OPEN_READ())
    if (h2 < 0) {
        let _u = mem_free(out)
        return 400 - h2
    }
    let inr = mem_alloc(n)
    let r = pf_read_some(h2, inr, 0, n)
    let c2 = pf_close(h2)
    let bad = check_seq(inr, n, 0)
    let _u1 = mem_free(out)
    let _u2 = mem_free(inr)
    if (r != n || c2 != 0 || bad != 0) {
        return 500 + bad
    }
    return 0
}

pub fn tcp_echo_check(port int, n int) int {
    let s = net_tcp_connect("127.0.0.1", port)
    if (s <= 0) {
        return 1000 - s
    }
    let out = mem_alloc(n)
    let inr = mem_alloc(n)
    if (out < 0 || inr < 0) {
        let _c = net_tcp_close(s)
        return 1100
    }
    let _f = fill_seq(out, n, 0)
    let w = net_tcp_write_region(s, out, 0, n)
    if (w != n) {
        let _c = net_tcp_close(s)
        let _u1 = mem_free(out)
        let _u2 = mem_free(inr)
        return 1200 - w
    }
    var got = 0
    var round = 0
    for (got < n && round < 80) {
        let k = net_tcp_read_into(s, inr, got, n - got)
        if (k == -10) {
            let _sl = sleep_ms(5)
        } else {
            if (k <= 0) {
                round = 80
            } else {
                got = got + k
            }
        }
        round = round + 1
    }
    let c = net_tcp_close(s)
    let again = net_tcp_close(s)
    let bad = check_seq(inr, n, 0)
    let _u1 = mem_free(out)
    let _u2 = mem_free(inr)
    if (got != n) {
        return 1300 + got
    }
    if (bad != 0) {
        return 1400 + bad
    }
    // close -> 0, double-close -> -6 => 0*100 - (-6) = 6
    return c * 100 - again
}
"#;

fn expected_seq(n: usize) -> Vec<u8> {
    (0..n).map(|k| ((k * 7 + 3) % 251) as u8).collect()
}

/// Independent loopback echo server that records every byte received and the
/// exact connection count.
fn spawn_echo_server(
    expected_len: usize,
) -> (
    std::net::SocketAddr,
    Arc<AtomicUsize>,
    std::thread::JoinHandle<Vec<u8>>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let accepts = Arc::new(AtomicUsize::new(0));
    let accepts_bg = accepts.clone();
    let handle = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.set_read_timeout(Some(std::time::Duration::from_secs(5)));
        let mut received = Vec::with_capacity(expected_len);
        let mut buf = [0u8; 512];
        while received.len() < expected_len {
            match sock.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => {
                    accepts_bg.fetch_add(1, Ordering::SeqCst);
                    received.extend_from_slice(&buf[..k]);
                    let _ = sock.write_all(&buf[..k]);
                }
                Err(_) => break,
            }
        }
        let _ = sock.flush();
        received
    });
    (addr, accepts, handle)
}

/// V-01 (segments 1 & 2): the SAME multi-file ordinary AC project builds and
/// runs real Windows PEs for (1) authorized file round-trip with baseline
/// import audit (zero ws2_32.dll) and (2) authorized TCP loopback round-trip
/// with minimal named ws2_32.dll import audit.
#[test]
fn ac_1180_v01_same_project_file_and_tcp_roundtrip_and_pe_audit() {
    let t0 = Instant::now();
    let data = scratch("v01_data");
    let file_path = data.join("v01_file.bin");
    let n = 256usize;

    // Segment 1: file-only main in the SAME ordinary project (helper.at also
    // declares `tcp_echo_check`, which is UNREACHABLE from this entry).
    let main_file = format!(
        "use helper.file_roundtrip\nfn main() int {{\n    return file_roundtrip(\"{}\", {n})\n}}\n",
        fwd(&file_path)
    );
    let prod_file = compile_ordinary_project(&[
        ("main.at", &main_file),
        ("helper.at", HELPER_MOD),
    ]);
    let run_file = build_and_run_ac(&prod_file, &file_grants(), "v01_file_pe");
    assert_eq!(
        run_file.build_err, None,
        "file-only build must succeed even with unreachable tcp_echo_check"
    );
    assert_eq!(run_file.exit_code, Some(0), "file roundtrip exit 0; stderr={}", run_file.stderr);
    assert_eq!(
        std::fs::read(&file_path).unwrap(),
        expected_seq(n),
        "independent host read matches exact sequence"
    );
    let file_pe = run_file.pe_bytes.expect("file PE bytes");
    let file_report = audit_ordinary_pe_imports(&file_pe).expect("file PE audit");
    assert!(
        !file_report
            .dlls
            .iter()
            .any(|d| d.eq_ignore_ascii_case("ws2_32.dll")),
        "file-only PE must not import ws2_32.dll: {:?}",
        file_report.dlls
    );

    // Segment 2: TCP loopback + file round-trip in the SAME ordinary project.
    let file_path2 = data.join("v01_tcp_file.bin");
    let (addr, _accepts, server) = spawn_echo_server(n);
    let main_tcp = format!(
        "use helper.file_roundtrip\nuse helper.tcp_echo_check\nfn main() int {{\n    let f = file_roundtrip(\"{}\", {n})\n    if (f != 0) {{ return 9000 + f }}\n    return tcp_echo_check({}, {n})\n}}\n",
        fwd(&file_path2),
        addr.port()
    );
    let prod_tcp = compile_ordinary_project(&[
        ("main.at", &main_tcp),
        ("helper.at", HELPER_MOD),
    ]);
    let run_tcp = build_and_run_ac(&prod_tcp, &file_and_net_grants(), "v01_tcp_pe");
    // Always wake the listener so a build/connect failure surfaces immediately.
    if run_tcp.build_err.is_some() || run_tcp.exit_code != Some(6) {
        let _ = std::net::TcpStream::connect(addr);
    }
    let echoed = server.join().unwrap();
    let disk2 = std::fs::read(&file_path2).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&data);

    assert_eq!(run_tcp.build_err, None, "authorized TCP build must succeed");
    assert_eq!(
        run_tcp.exit_code,
        Some(6),
        "TCP roundtrip close=0 + double-close=-6 => exit 6; stderr={}",
        run_tcp.stderr
    );
    assert_eq!(disk2, expected_seq(n), "segment 2 file bytes exact");
    assert_eq!(echoed, expected_seq(n), "independent loopback server observed exact bytes");

    let tcp_pe = run_tcp.pe_bytes.expect("TCP PE bytes");
    let net_report = audit_ordinary_net_pe_imports(&tcp_pe).expect("ordinary net PE audit");
    let ws2_syms: Vec<&str> = net_report
        .symbols
        .iter()
        .filter(|(dll, _)| dll.eq_ignore_ascii_case("ws2_32.dll"))
        .map(|(_, s)| s.as_str())
        .collect();
    assert!(
        !ws2_syms.is_empty(),
        "real TCP PE must import ws2_32.dll symbols"
    );
    for sym in &ws2_syms {
        assert!(
            ALLOWED_ORDINARY_WS2_32_IMPORTS.contains(sym),
            "unexpected ws2_32 symbol: {sym}"
        );
    }
    // File-only ordinary audit MUST reject this net PE specifically for ws2_32.dll;
    // frozen default and scheduler audits also reject it.
    assert!(
        matches!(
            audit_ordinary_pe_imports(&tcp_pe),
            Err(ace_native::MnError::Unsupported("pe.audit.forbidden-dll", ref msg))
                if msg.to_ascii_lowercase().contains("ws2_32.dll")
        ),
        "audit_ordinary_pe_imports must reject ws2_32.dll"
    );
    for (name, res) in [
        ("audit_pe_imports", audit_pe_imports(&tcp_pe)),
        ("audit_sched_pe_imports", audit_sched_pe_imports(&tcp_pe)),
    ] {
        assert!(
            matches!(
                res,
                Err(ace_native::MnError::Unsupported(
                    "pe.audit.forbidden-dll" | "pe.audit.forbidden-symbol",
                    _
                ))
            ),
            "{name} must reject the ordinary net PE: {res:?}"
        );
    }
    eprintln!(
        "[ac_net_1180] V-01 PASS elapsed={:.3}s file_dlls={:?} tcp_dlls={:?} ws2_syms={:?}",
        t0.elapsed().as_secs_f64(),
        file_report.dlls,
        net_report.dlls,
        ws2_syms
    );
}

/// V-02 negative controls:
/// (1) No grants -> refused before execution, zero PE, zero net dispatch.
/// (2) File-only grants -> refused before execution, zero PE, zero net dispatch.
/// (3) Unused net declaration even with net grants -> zero ws2_32.dll import.
#[test]
fn ac_1180_v02_unauthorized_and_unused_net_controls() {
    let t0 = Instant::now();
    let n = 64usize;

    // (1) No grants at all
    let (addr1, accepts1, server1) = spawn_echo_server(n);
    let main1 = format!(
        "use helper.tcp_echo_check\nfn main() int {{ return tcp_echo_check({}, {n}) }}\n",
        addr1.port()
    );
    let prod1 = compile_ordinary_project(&[("main.at", &main1), ("helper.at", HELPER_MOD)]);
    let run1 = build_and_run_ac(&prod1, &[], "v02_no_grant");
    drop(std::net::TcpStream::connect(addr1));
    let _ = server1.join().unwrap();
    assert!(
        run1.build_err
            .as_deref()
            .is_some_and(|e| e.contains("host.unauthorized")),
        "no-grant TCP must fail with host.unauthorized: {:?}",
        run1.build_err
    );
    assert!(run1.pe_bytes.is_none(), "no PE emitted on no-grant refusal");
    assert_eq!(accepts1.load(Ordering::SeqCst), 0, "zero net bytes dispatched");

    // (2) File-only grants (no platform.net.*)
    let (addr2, accepts2, server2) = spawn_echo_server(n);
    let main2 = format!(
        "use helper.tcp_echo_check\nfn main() int {{ return tcp_echo_check({}, {n}) }}\n",
        addr2.port()
    );
    let prod2 = compile_ordinary_project(&[("main.at", &main2), ("helper.at", HELPER_MOD)]);
    let run2 = build_and_run_ac(&prod2, &file_grants(), "v02_file_only_grant");
    drop(std::net::TcpStream::connect(addr2));
    let _ = server2.join().unwrap();
    assert!(
        run2.build_err
            .as_deref()
            .is_some_and(|e| e.contains("host.unauthorized") && e.contains("platform.net.")),
        "file-only grant TCP must fail with host.unauthorized naming platform.net.*: {:?}",
        run2.build_err
    );
    assert!(run2.pe_bytes.is_none(), "no PE emitted on file-only refusal");
    assert_eq!(accepts2.load(Ordering::SeqCst), 0, "zero net bytes dispatched");

    // (3) Unused net declaration + net grants supplied: reachable graph has NO
    // net calls, so PE must STILL carry zero ws2_32.dll imports.
    let data = scratch("v02_unused_data");
    let fp = data.join("unused_net.bin");
    let main3 = format!(
        "use helper.file_roundtrip\nfn main() int {{ return file_roundtrip(\"{}\", {n}) }}\n",
        fwd(&fp)
    );
    let prod3 = compile_ordinary_project(&[("main.at", &main3), ("helper.at", HELPER_MOD)]);
    let run3 = build_and_run_ac(&prod3, &file_and_net_grants(), "v02_unused_pe");
    let _ = std::fs::remove_dir_all(&data);
    assert_eq!(run3.build_err, None, "unused net decl must build cleanly");
    assert_eq!(run3.exit_code, Some(0));
    let pe3 = run3.pe_bytes.expect("PE bytes");
    let report3 = audit_ordinary_pe_imports(&pe3).expect("strict non-net audit passes");
    assert!(
        !report3
            .dlls
            .iter()
            .any(|d| d.eq_ignore_ascii_case("ws2_32.dll")),
        "unused net decl must not pull ws2_32.dll even when net grants are passed"
    );
    eprintln!(
        "[ac_net_1180] V-02 auth+unused PASS elapsed={:.3}s dlls={:?}",
        t0.elapsed().as_secs_f64(),
        report3.dlls
    );
}

