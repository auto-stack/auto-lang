//! PLAN-1242 T-06:
//! - V-01: Pure-Auto `std.netaddr` + `std.wsframe` + `std.httprouter` across AV, AC PE (`<= 512 KiB`,
//!   zero `sys.*`, zero `ws2_32/advapi32/bcrypt`), and A2R (`rustc --edition 2021`).
//! - V-02: Opt-in `std.udp` (IPv4 + IPv6 loopback), `std.ipc` (Named Pipe), `std.dns`, and
//!   capability denials across AV and AC PE (`audit_ordinary_netx_pe_imports`).
//! - V-03: `std.httpserver` SSE/keep-alive/WS upgrade + `std.httprouter` + `std.wsframe` wire
//!   loopback, plus `tls_server_open` / `tls_server_port` / `tls_server_close` via
//!   `ace_tls_stream_provider.dll` in AV.

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::{audit_ordinary_netx_pe_imports, audit_ordinary_pe_imports};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/net_extended_1242/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_pure(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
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
                "compile pure {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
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
                "compile sys {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn netx_grants(include_udp: bool, include_ipc: bool, include_dns: bool, include_tls: bool) -> Vec<String> {
    let mut g = vec![
        "platform.io.stdout".to_string(),
        "platform.io.stderr".to_string(),
        "platform.io.stdin".to_string(),
        "platform.io.write".to_string(),
        "platform.mem".to_string(),
        "platform.clock".to_string(),
        "platform.net.listen".to_string(),
        "platform.net.accept".to_string(),
        "platform.net.read".to_string(),
        "platform.net.write".to_string(),
        "platform.net.close".to_string(),
        "platform.net.connect".to_string(),
    ];
    if include_udp {
        g.push("platform.net.udp".to_string());
    }
    if include_ipc {
        g.push("platform.net.ipc".to_string());
    }
    if include_dns {
        g.push("platform.net.dns".to_string());
    }
    if include_tls {
        g.push("platform.net.tls_server".to_string());
    }
    g
}

fn run_av_sys(
    tag: &str,
    src: &str,
    keep_ids: &[&str],
    grants: &[String],
    tls_provider_path: Option<PathBuf>,
) -> Result<i32, String> {
    let prod = compile_sys(AssemblyBackend::Av, src, keep_ids);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod)?;
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let mut backend = Win32PlatformIo::default();
    backend.tls_provider_path = tls_provider_path;
    let res = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        grants,
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let (out, _) = res.map_err(|e| format!("{e:?}"))?;
    match out {
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(n),
            ..
        } => Ok(n),
        other => Err(format!("unexpected outcome: {other:?}")),
    }
}

#[test]
fn net_extended_1242_v01_pure_auto_netaddr_wsframe_httprouter_av_ac_a2r() {
    let t0 = Instant::now();
    let src = r#"
use std.netaddr.ipv4_parse
use std.netaddr.ipv4_format
use std.netaddr.ipv4_is_loopback
use std.netaddr.ipv6_parse
use std.netaddr.ipv6_format
use std.netaddr.ipv6_is_loopback
use std.netaddr.sockaddr_parse
use std.netaddr.cidr_contains_v4
use std.netaddr.cidr_contains_v6
use std.wsframe.WS_OP_TEXT
use std.wsframe.ws_accept_key
use std.wsframe.ws_encode_frame
use std.wsframe.ws_decode_frame
use std.wsframe.ws_encode_close
use std.wsframe.ws_close_code
use std.httprouter.router_new
use std.httprouter.router_add
use std.httprouter.router_match
use std.httprouter.query_get
use std.httprouter.sse_format_event
use std.httprouter.sse_parse_data_line

fn main() int {
    var v4 = List<int>.new()
    if (ipv4_parse("127.0.0.1", v4) != 0) { return 1 }
    if (ipv4_format(v4, 0) != "127.0.0.1") { return 2 }
    if (!ipv4_is_loopback(v4, 0)) { return 3 }
    if (!cidr_contains_v4("10.0.0.0/8", "10.1.2.3")) { return 4 }
    if (cidr_contains_v4("10.0.0.0/8", "192.168.1.1")) { return 5 }

    var v6 = List<int>.new()
    if (ipv6_parse("::1", v6) != 0) { return 6 }
    if (!ipv6_is_loopback(v6, 0)) { return 7 }
    if (ipv6_format(v6, 0) != "::1") { return 8 }
    var v6b = List<int>.new()
    if (ipv6_parse("2001:db8::1", v6b) != 0) { return 9 }
    if (ipv6_format(v6b, 0) != "2001:db8::1") { return 10 }
    if (!cidr_contains_v6("fe80::/10", "fe80::1")) { return 11 }
    var sa = List<int>.new()
    if (sockaddr_parse("[::1]:8443", sa) != 8443) { return 12 }

    let acc = ws_accept_key("dGhlIHNhbXBsZSBub25jZQ==")
    if (acc != "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=") { return 13 }

    var mask = List<int>.new()
    mask.push(55)
    mask.push(250)
    mask.push(33)
    mask.push(61)
    var payload = List<int>.new()
    payload.push(72)
    payload.push(105)
    var wire = List<int>.new()
    if (ws_encode_frame(true, WS_OP_TEXT(), true, mask, payload, wire) < 0) { return 14 }
    var meta = List<int>.new()
    var out_p = List<int>.new()
    let used = ws_decode_frame(wire, 0, meta, out_p)
    if (used != wire.len()) { return 15 }
    if (meta.get(1) != WS_OP_TEXT() || out_p.get(0) != 72 || out_p.get(1) != 105) { return 16 }

    var cbuf = List<int>.new()
    if (ws_encode_close(1000, "ok", cbuf) < 0) { return 17 }
    var cmeta = List<int>.new()
    var cp = List<int>.new()
    if (ws_decode_frame(cbuf, 0, cmeta, cp) <= 0) { return 18 }
    if (ws_close_code(cp) != 1000) { return 19 }

    var r = router_new()
    let _a1 = router_add(r, "GET", "/users/:id", "user_show")
    let _a2 = router_add(r, "GET", "/files/*rest", "file_get")
    var params = List<Str>.new()
    if (router_match(r, "GET", "/users/42", params) != "user_show") { return 20 }
    if (params.len() != 2) { return 21 }
    let p_id = params.remove(1)
    if (p_id != "42") { return 21 }
    var p2 = List<Str>.new()
    if (router_match(r, "GET", "/files/a/b.txt", p2) != "file_get") { return 22 }
    let p_rest = p2.remove(1)
    if (p_rest != "a/b.txt") { return 23 }
    if (query_get("a=hello%20world&b=2", "a") != "hello world") { return 24 }
    let ev = sse_format_event("tick", "1", "hi", 0)
    if (sse_parse_data_line("data: hi") != "hi") { return 25 }
    if (ev.len() < 10) { return 26 }
    return 0
}
"#;
    let keep = &["bytes", "conv", "text", "netaddr", "wsframe", "httprouter"];

    // 1) AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep);
    let av_store = scratch("v01_av");
    let av_target = PackageAvTarget::cold(&av_store, &av_prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let (out, _) = av_target
        .run_platform_value_with(
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
            &mut pio,
        )
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(matches!(
        out,
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));

    // 2) AC PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep);
    let ac_store = scratch("v01_ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, "v01", 1242)
        .expect("ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "pure net PE {pe_len} > {MAX_BARE_METAL_PE_BYTES}"
    );
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll")
                && !dll.to_ascii_lowercase().starts_with("api-ms-win-"),
            "pure net PE must not import {dll}!{sym}"
        );
    }
    let run = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&ac_store);
    assert_eq!(run.status.code(), Some(0), "AC PE failed: {:?}", run.status);

    // 3) A2R (rustc --edition 2021)
    let a2r_prod = compile_pure(AssemblyBackend::A2R, src, keep);
    let a2r_store = scratch("v01_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &a2r_store,
        "v01_a2r",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .expect("a2r cold");
    let bdir = scratch("v01_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("v01_a2r.exe");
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
    let r_out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("a2r run");
    let text = String::from_utf8_lossy(&r_out.stdout).trim().to_string();
    let _ = std::fs::remove_dir_all(&a2r_store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:0"), "V-01 A2R parity: {text}");

    eprintln!(
        "[net_extended_1242] V-01 AV+AC+A2R PASS pe_bytes={pe_len} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn net_extended_1242_v02_udp_ipc_dns_sockopt_av_ac_pe() {
    let t0 = Instant::now();
    let src = r#"
use std.udp.udp_bind
use std.udp.udp_local_port
use std.udp.udp_set_reuseaddr
use std.udp.udp_send_bytes
use std.udp.udp_recv_bytes
use std.udp.udp_close
use std.ipc.ipc_listen
use std.ipc.ipc_accept
use std.ipc.ipc_connect
use std.ipc.ipc_write_bytes
use std.ipc.ipc_read_bytes
use std.ipc.ipc_close
use std.dns.DNS_IPV4
use std.dns.dns_resolve
use std.bytes.decode_utf8

fn port_to_str(p int) Str {
    if (p == 0) { return "0" }
    var x = p
    var rev = List<int>.new()
    for (x > 0) {
        rev.push(48 + (x % 10))
        x = x / 10
    }
    var bs = List<int>.new()
    var i = rev.len() - 1
    for (i >= 0) {
        bs.push(rev.get(i))
        i = i - 1
    }
    let dec = decode_utf8(bs)
    is dec {
        Some(s) -> { return s }
        None -> {}
    }
    return "0"
}

fn main() int {
    // 1) IPv4 UDP loopback
    let s1 = udp_bind("127.0.0.1", 0)
    if (s1 < 0) { return 1 }
    let _ru = udp_set_reuseaddr(s1, true)
    let p1 = udp_local_port(s1)
    if (p1 <= 0) { return 2 }
    let s2 = udp_bind("127.0.0.1", 0)
    if (s2 < 0) { return 3 }
    var msg = List<int>.new()
    msg.push(65)
    msg.push(66)
    msg.push(67)
    let peer = "127.0.0.1:" + port_to_str(p1)
    if (udp_send_bytes(s2, peer, msg) != 3) { return 4 }
    var rx = List<int>.new()
    var rport = List<int>.new()
    let from_ip = udp_recv_bytes(s1, 64, 2000, rx, rport)
    if (from_ip != "127.0.0.1" || rx.len() != 3 || rx.get(0) != 65 || rx.get(2) != 67) { return 5 }
    let _c1 = udp_close(s1)
    let _c2 = udp_close(s2)

    // 2) IPv6 UDP loopback
    let u6a = udp_bind("::1", 0)
    if (u6a < 0) { return 6 }
    let p6 = udp_local_port(u6a)
    if (p6 <= 0) { return 7 }
    let u6b = udp_bind("::1", 0)
    if (u6b < 0) { return 8 }
    let peer6 = "[::1]:" + port_to_str(p6)
    if (udp_send_bytes(u6b, peer6, msg) != 3) { return 9 }
    var rx6 = List<int>.new()
    var rp6 = List<int>.new()
    let from6 = udp_recv_bytes(u6a, 64, 2000, rx6, rp6)
    if (from6 != "::1" || rx6.len() != 3 || rx6.get(1) != 66) { return 10 }
    let _c6a = udp_close(u6a)
    let _c6b = udp_close(u6b)

    // 3) Local IPC (Win32 Named Pipe / Linux AF_UNIX)
    let lh = ipc_listen("ace_1242_pipe_v02")
    if (lh < 0) { return 11 }
    let ch = ipc_connect("ace_1242_pipe_v02", 2000)
    if (ch < 0) { return 12 }
    let sh = ipc_accept(lh, 2000)
    if (sh < 0) { return 13 }
    if (ipc_write_bytes(ch, msg) != 3) { return 14 }
    var irx = List<int>.new()
    if (ipc_read_bytes(sh, 64, 2000, irx) != 3) { return 15 }
    if (irx.get(0) != 65 || irx.get(2) != 67) { return 16 }
    let _ic1 = ipc_close(ch)
    let _ic2 = ipc_close(sh)
    let _ic3 = ipc_close(lh)

    // 4) DNS resolve
    let d4 = dns_resolve("localhost", DNS_IPV4())
    if (d4.len() == 0) { return 17 }
    return 0
}
"#;
    let keep = &[
        "syscommon",
        "bytes",
        "text",
        "sysplat_netx",
        "udp",
        "ipc",
        "dns",
    ];
    let full = netx_grants(true, true, true, true);
    let av_rc = run_av_sys("v02_av", src, keep, &full, None).expect("v02 AV");
    assert_eq!(av_rc, 0, "v02 AV returned {av_rc}");

    // Capability denial checks
    let no_udp = netx_grants(false, true, true, true);
    assert!(
        run_av_sys("v02_no_udp", src, keep, &no_udp, None).is_err(),
        "missing platform.net.udp must deny"
    );

    // AC PE
    let ac_prod = compile_sys(AssemblyBackend::Ac, src, keep);
    let ac_store = scratch("v02_ac");
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_checked_with_capabilities(
            &ac_prod.compiled.checked,
            "main",
            &ac_store,
            None,
            None,
            1242,
            &full,
        )
        .expect("v02 ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read v02 pe");
    let pe_len = pe_bytes.len();
    let _ = audit_ordinary_netx_pe_imports(&pe_bytes).expect("netx PE audit");
    let run = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run v02 ac pe");
    let _ = std::fs::remove_dir_all(&ac_store);
    assert_eq!(run.status.code(), Some(0), "v02 AC PE failed: {:?}", run.status);

    eprintln!(
        "[net_extended_1242] V-02 AV+denial+AC PE PASS pe_bytes={pe_len} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn net_extended_1242_v03_httpserver_sse_ws_and_tls_server_av() {
    let t0 = Instant::now();
    // Part A: TLS server open / port / close in AV + capability denial
    let pem_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../abi/tests/fixtures/tls1123/leaf-ok.server.pem");
    let pem_escaped = pem_path.to_string_lossy().replace('\\', "/");
    let tls_src = format!(
        r#"
use std.dns.tls_server_open
use std.dns.tls_server_port
use std.dns.tls_server_close

fn main() int {{
    let lh = tls_server_open(0, "{pem_escaped}||http/1.1,h2")
    if (lh < 0) {{ return 1 }}
    let port = tls_server_port(lh)
    if (port <= 0) {{ return 2 }}
    let _c = tls_server_close(lh)
    return 0
}}
"#
    );
    let dll_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/ace_tls_stream_provider.dll");
    assert!(
        dll_path.exists(),
        "missing ace_tls_stream_provider.dll at {}",
        dll_path.display()
    );
    let tls_keep = &["syscommon", "bytes", "conv", "text", "sysplat_netx", "dns"];
    let full = netx_grants(true, true, true, true);
    let tls_rc = run_av_sys("v03_tls_av", &tls_src, tls_keep, &full, Some(dll_path.clone()))
        .expect("v03 TLS AV");
    assert_eq!(tls_rc, 0, "TLS server AV returned {tls_rc}");

    let no_tls = netx_grants(true, true, true, false);
    assert!(
        run_av_sys("v03_no_tls", &tls_src, tls_keep, &no_tls, Some(dll_path)).is_err(),
        "missing platform.net.tls must deny"
    );

    // Part B: httpserver SSE + keep-alive + WS upgrade wire loopback via std::net::TcpStream
    let port_file = scratch("v03_http").join("port.txt");
    let port_file_escaped = port_file.to_string_lossy().replace('\\', "/");
    let srv_src = format!(
        r#"
use std.file.write_text
use std.conv.from_int
use std.httpserver.http_listen_open
use std.httpserver.http_listen_port
use std.httpserver.http_listen_close
use std.httpserver.http_accept_request
use std.httpserver.http_send_sse_chunk
use std.httpserver.http_ws_upgrade_response
use std.wsframe.ws_accept_key
use std.httprouter.router_new
use std.httprouter.router_add
use std.httprouter.router_match

fn main() int {{
    let lh = http_listen_open(0)
    if (lh < 0) {{ return 1 }}
    let port = http_listen_port(lh)
    let _w = write_text("{port_file_escaped}", from_int(port))

    var r = router_new()
    let _a = router_add(r, "GET", "/events/:topic", "sse")
    let _b = router_add(r, "GET", "/ws", "ws")

    let req1 = http_accept_request(lh, 5000)
    if (!req1.ok) {{ return 2 }}
    var p1 = List<Str>.new()
    if (router_match(r, req1.method, req1.path, p1) != "sse") {{ return 3 }}
    let _k1 = http_send_sse_chunk(req1.client_sock, "msg", "hello")
    let _cl1 = net_tcp_close(req1.client_sock)

    let req2 = http_accept_request(lh, 5000)
    if (!req2.ok) {{ return 4 }}
    var p2 = List<Str>.new()
    if (router_match(r, req2.method, req2.path, p2) != "ws") {{ return 5 }}
    let acc = ws_accept_key("dGhlIHNhbXBsZSBub25jZQ==")
    let _k2 = http_ws_upgrade_response(req2.client_sock, acc)
    let _cl2 = net_tcp_close(req2.client_sock)

    let _cl = http_listen_close(lh)
    return 0
}}
"#
    );
    let srv_keep = &[
        "syscommon",
        "sysplat_win",
        "bytes",
        "conv",
        "text",
        "datetime",
        "time",
        "file",
        "httpwire",
        "httpserver",
        "wsframe",
        "httprouter",
    ];
    let prod = compile_sys(AssemblyBackend::Av, &srv_src, srv_keep);
    let store = scratch("v03_av_srv");
    let target = PackageAvTarget::cold(&store, &prod).expect("v03 srv cold");
    let mut grants = netx_grants(false, false, false, false);
    grants.push("platform.file".to_string());
    grants.push("platform.file.path".to_string());
    grants.push("platform.env".to_string());
    grants.push("platform.entropy".to_string());
    grants.push("platform.process".to_string());
    grants.push("platform.process.argv".to_string());

    let port_file_client = port_file.clone();
    let client_handle = std::thread::spawn(move || {
        let mut port = 0u16;
        for _ in 0..100 {
            if let Ok(s) = std::fs::read_to_string(&port_file_client) {
                if let Ok(p) = s.trim().parse::<u16>() {
                    if p > 0 {
                        port = p;
                        break;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(port > 0, "server never wrote port");

        let mut c1 = TcpStream::connect(("127.0.0.1", port)).expect("c1");
        c1.write_all(b"GET /events/news HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut b1 = String::new();
        c1.read_to_string(&mut b1).unwrap();
        assert!(b1.contains("event: msg\ndata: hello\n\n"), "got {b1:?}");

        let mut c2 = TcpStream::connect(("127.0.0.1", port)).expect("c2");
        c2.write_all(b"GET /ws HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut b2 = String::new();
        c2.read_to_string(&mut b2).unwrap();
        assert!(
            b2.contains("101 Switching Protocols")
                && b2.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
            "got {b2:?}"
        );
    });

    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let mut backend = Win32PlatformIo::default();
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &grants,
            &mut backend,
        )
        .expect("v03 srv av");
    client_handle.join().expect("client thread");
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(port_file.parent().unwrap());
    assert!(matches!(
        out,
        ace_av_core::ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));

    eprintln!(
        "[net_extended_1242] V-03 TLS server + SSE/WS loopback PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
