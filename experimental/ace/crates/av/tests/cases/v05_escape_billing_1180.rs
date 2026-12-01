//! PLAN-1180 T-04 (V-05):
//! 1. V-03 Windows path escaping positive + missing-one-escape negative
//!    controls generated from the SAME Windows path input across ordinary,
//!    Unicode, and `r/n/t`-prefixed path segments (`run\notes\transfer`).
//! 2. D-1147-02 billing contract regression: short reads and retried `-10`
//!    reads accumulate request-length charges in `transfer_stat(2)` while the
//!    protocol receipt records exact head/body/payload bytes, and a tight
//!    transfer budget refuses further dispatches without committing the target.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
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
use std::time::{Duration, Instant};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/v05_1180/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn grants() -> Vec<String> {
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
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]
}

fn try_compile_av(src: &str) -> Result<PackageProduct, String> {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .map_err(|e| format!("assemble: {e:?}"))?;
    compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .map_err(|ds| format!("{}: {}", ds[0].module, ds[0].diagnostic.message))
}

fn run_av(prod: &PackageProduct, tag: &str) -> Value {
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 64_000_000,
            wall: Duration::from_secs(30),
            ..ace_av_core::ExecLimits::default()
        },
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("unexpected AV outcome: {other:?}"),
        Err(e) => panic!("AV run error: {e}"),
    }
}

/// Proper Auto string-literal escaper for a raw Windows path (`\` -> `\\`).
fn escape_auto_str_literal(win_path: &str) -> String {
    win_path.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Deliberately drops one layer of backslash escaping (emits raw `\` directly
/// into the Auto string literal, reproducing the PLAN-954 / V-03 `\r`/`\n`/`\t`
/// mangling bug).
fn missing_escape_auto_str_literal(win_path: &str) -> String {
    win_path.replace('"', "\\\"")
}

fn raw_windows_path(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}

fn sample_body(n: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 13 + 7) % 251) as u8).collect()
}

fn http_200_peer(payload: Vec<u8>) -> (std::net::SocketAddr, std::thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        );
        let _ = conn.write_all(head.as_bytes());
        let _ = conn.write_all(&payload);
        let _ = conn.flush();
        req
    });
    (addr, handle)
}

fn compat_download_with_literal(port: u16, path_literal_body: &str) -> String {
    format!(
        r#"use std.http.download

fn main() int {{
    let ok = download("http://127.0.0.1:{port}/v05.bin", "{path_literal_body}")
    if (ok) {{
        return 0
    }}
    return 1
}}
"#
    )
}

/// Shared V-03 escaping oracle: given ONE raw Windows path, generates both
/// properly-escaped and missing-one-escape Auto sources; verifies the escaped
/// source commits exact bytes + exact loopback request, and the missing-escape
/// source is rejected (compile or runtime) without committing `dst`.
fn run_path_escape_pair(label: &str, rel_segments: &[&str]) {
    let t0 = Instant::now();
    let root = scratch(&format!("esc_{label}"));
    let mut dst = root.clone();
    for seg in rel_segments {
        dst = dst.join(seg);
    }
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    let body = sample_body(240);
    let raw_win = raw_windows_path(&dst);
    assert!(
        raw_win.contains('\\'),
        "{label}: raw Windows path must use backslashes: {raw_win}"
    );

    // (a) Correctly escaped Auto source -> download commits exact bytes.
    let escaped = escape_auto_str_literal(&raw_win);
    let (addr_ok, peer_ok) = http_200_peer(body.clone());
    let src_ok = compat_download_with_literal(addr_ok.port(), &escaped);
    let prod_ok = try_compile_av(&src_ok)
        .unwrap_or_else(|e| panic!("{label} escaped compile failed: {e}"));
    let v_ok = run_av(&prod_ok, &format!("esc_ok_{label}"));
    let req_ok = peer_ok.join().unwrap();
    let disk_ok = std::fs::read(&dst).unwrap_or_default();
    assert_eq!(v_ok, Value::I32(0), "{label}: escaped download must succeed");
    assert_eq!(disk_ok, body, "{label}: independent disk read == response body");
    assert!(
        req_ok.starts_with(b"GET /v05.bin HTTP/1.1\r\n"),
        "{label}: loopback peer observed GET request"
    );
    assert!(
        !PathBuf::from(format!("{}.part", dst.display())).exists(),
        "{label}: staging file consumed on commit"
    );

    // Remove committed target before testing the missing-escape variant on the
    // exact same raw Windows path.
    std::fs::remove_file(&dst).unwrap();
    assert!(!dst.exists());

    // (b) Missing-one-escape Auto source -> must NOT commit `dst`.
    let unescaped = missing_escape_auto_str_literal(&raw_win);
    assert_ne!(
        unescaped, escaped,
        "{label}: missing-escape control must actually mutate the literal"
    );
    let (addr_bad, peer_bad) = http_200_peer(body.clone());
    let src_bad = compat_download_with_literal(addr_bad.port(), &unescaped);
    let outcome = match try_compile_av(&src_bad) {
        Err(diag) => {
            let _ = std::net::TcpStream::connect(addr_bad);
            let _ = peer_bad.join().unwrap();
            format!("compile_rejected:{diag}")
        }
        Ok(prod_bad) => {
            let v_bad = run_av(&prod_bad, &format!("esc_bad_{label}"));
            let _ = std::net::TcpStream::connect(addr_bad);
            let _ = peer_bad.join().unwrap();
            assert_ne!(
                v_bad,
                Value::I32(0),
                "{label}: unescaped Windows path literal must not report success"
            );
            format!("runtime_refused:{v_bad:?}")
        }
    };
    assert!(
        !dst.exists(),
        "{label}: missing-escape control MUST NOT commit target ({outcome})"
    );
    let _ = std::fs::remove_dir_all(&root);
    eprintln!(
        "[v05_1180] escape case={label} PASS elapsed={:.3}s bad={outcome}",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn v05_1180_path_escape_ordinary_av() {
    run_path_escape_pair("ordinary", &["plain", "v05_plain.bin"]);
}

#[test]
fn v05_1180_path_escape_unicode_av() {
    run_path_escape_pair("unicode", &["中文目录", "数据-1180.bin"]);
}

#[test]
fn v05_1180_path_escape_rnt_segments_av() {
    run_path_escape_pair("rnt_segments", &["run", "notes", "transfer", "payload.bin"]);
}

/// V-05 / 1147 V-03 silent-escape control: the prefix directory IS properly
/// escaped, and ONLY the `\run\notes\transfer` tail is missing one escape
/// layer — so `\r`, `\n`, `\t` pass Auto's escape whitelist as CR/LF/TAB and
/// compile cleanly! Verifies the mangled path fails at runtime and the true
/// target path `root\run\notes\transfer\payload.bin` is NEVER committed.
#[test]
fn v05_1180_path_escape_rnt_silent_mangle_av() {
    let t0 = Instant::now();
    let root = scratch("esc_rnt_silent");
    let dst = root
        .join("run")
        .join("notes")
        .join("transfer")
        .join("payload.bin");
    std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
    let body = sample_body(180);
    let prefix_escaped = escape_auto_str_literal(&raw_windows_path(&root));
    // Prefix is valid `\\`; ONLY `\run\notes\transfer` drops one escape layer
    // (`\r`, `\n`, `\t` are valid Auto escapes -> CR, LF, TAB!).
    let mangled_literal = format!("{prefix_escaped}\\run\\notes\\transfer\\\\payload.bin");
    let (addr, peer) = http_200_peer(body);
    let src = compat_download_with_literal(addr.port(), &mangled_literal);
    let prod = try_compile_av(&src)
        .expect("prefix-escaped + raw \\r/\\n/\\t tail must compile (proving silent mis-concatenation)");
    let v = run_av(&prod, "esc_rnt_silent_run");
    let _ = std::net::TcpStream::connect(addr);
    let _ = peer.join().unwrap();
    assert_ne!(
        v,
        Value::I32(0),
        "mangled CR/LF/TAB path must fail at runtime (never report download=true): {v:?}"
    );
    assert!(
        !dst.exists(),
        "real target must NOT be committed by mangled path"
    );
    assert!(
        !PathBuf::from(format!("{}.part", dst.display())).exists(),
        "no staging file under real target dir"
    );
    let _ = std::fs::remove_dir_all(&root);
    eprintln!(
        "[v05_1180] silent \\r/\\n/\\t mangle control PASS elapsed={:.3}s v={v:?}",
        t0.elapsed().as_secs_f64()
    );
}

/// Slow fragmented HTTP peer: sends the response header in two pieces with a
/// 600ms pause (longer than AV's 500ms silent window, guaranteeing at least
/// one retried `-10` read) and then splits the 300-byte body into three short
/// reads (100 bytes each).
fn fragmented_slow_http_peer(
    payload: Vec<u8>,
) -> (std::net::SocketAddr, std::thread::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
        let mut req = Vec::new();
        let mut buf = [0u8; 1024];
        while !req.windows(4).any(|w| w == [13, 10, 13, 10]) {
            match conn.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => req.extend_from_slice(&buf[..k]),
            }
        }
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        );
        let split = 17.min(head.len());
        let _ = conn.write_all(&head.as_bytes()[..split]);
        let _ = conn.flush();
        std::thread::sleep(Duration::from_millis(620));
        if conn.write_all(&head.as_bytes()[split..]).is_err() {
            return head.len();
        }
        let _ = conn.flush();
        for chunk in payload.chunks(100) {
            std::thread::sleep(Duration::from_millis(25));
            if conn.write_all(chunk).is_err() {
                break;
            }
            let _ = conn.flush();
        }
        head.len()
    });
    (addr, handle)
}

fn billing_probe_src(port: u16, staging: &str, dst: &str, budget_limit: i32) -> String {
    let req_bytes = b"GET /billing HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    let req_len = req_bytes.len();
    let mut pushes = String::new();
    for &b in req_bytes {
        pushes.push_str(&format!("    req.push({b})\n"));
    }
    format!(
        r#"use std.httpfile.download_to_staging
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
    let rec = mem_alloc(32)
    if (rec < 0) {{ return 100 - rec }}
    let req = List<int>.new()
{pushes}    let b = transfer_begin({budget_limit})
    if (b != 0) {{ return 200 - b }}
    let rc = download_to_staging("127.0.0.1", {port}, req, "{staging}", rec)
    let file_billed = transfer_stat(1)
    let net_billed = transfer_stat(2)
    let e = transfer_end()
    if (e != 0) {{ return 300 - e }}
    if (rc != 0) {{
        let _d = pf_delete("{staging}")
        return 90000 + rc
    }}
    let pub_rc = pf_publish("{staging}", "{dst}", 0)
    if (pub_rc != 0) {{ return 400 - pub_rc }}
    let status = rd32(rec, 0)
    let payload = rd32(rec, 4)
    let total = rd32(rec, 8)
    let req_head = rd32(rec, 20)
    let resp_head = rd32(rec, 24)
    let _f = mem_free(rec)
    if (status != 200) {{ return 500 + status }}
    if (payload != 300 || total != 300) {{ return 600 + payload }}
    if (req_head != {req_len}) {{ return 700 + req_head }}
    if (resp_head <= 0) {{ return 800 }}
    // D-1147-02 contract: short reads + retried -10 reads charge by REQUESTED
    // length, so `net_billed` strictly exceeds delivered wire bytes
    // (`req_head + resp_head + payload`) while protocol receipt keeps exact
    // head/body/payload counts.
    let delivered = req_head + resp_head + payload
    if (net_billed <= delivered) {{ return 900 }}
    if (file_billed < 300) {{ return 950 }}
    return net_billed - delivered
}}
"#
    )
}

/// V-05 / D-1147-02 positive control: short reads + retried `-10` read
/// accumulate request-size billing in `transfer_stat(2)` strictly above
/// delivered wire bytes while the protocol receipt preserves exact head/body/
/// payload bytes and disk matches 300 bytes.
#[test]
fn v05_1180_d1147_02_short_read_and_retry_billing_av() {
    let t0 = Instant::now();
    let dir = scratch("d1147_02_ok");
    let body = sample_body(300);
    let stage_ok = dir.join("ok.bin.part");
    let dst_ok = dir.join("ok.bin");
    let (addr_ok, peer_ok) = fragmented_slow_http_peer(body.clone());
    let src_ok = billing_probe_src(
        addr_ok.port(),
        &stage_ok.to_string_lossy().replace('\\', "/"),
        &dst_ok.to_string_lossy().replace('\\', "/"),
        16_777_216,
    );
    let prod_ok = try_compile_av(&src_ok).expect("compile billing ok");
    let v_ok = run_av(&prod_ok, "billing_ok");
    let head_len = peer_ok.join().unwrap();
    let disk_ok = std::fs::read(&dst_ok).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(disk_ok, body, "target file byte-exact");
    let slack = match v_ok {
        Value::I32(n) => n,
        other => panic!("unexpected value: {other:?}"),
    };
    assert!(
        slack > 4096,
        "short reads + retried -10 must accumulate >1 read window of request-length slack (head={head_len}, slack={slack})"
    );
    eprintln!(
        "[v05_1180] D-1147-02 positive PASS elapsed={:.3}s head={head_len} slack={slack}",
        t0.elapsed().as_secs_f64()
    );
}

/// V-05 / D-1147-02 negative control: tight transfer budget (`4096` bytes)
/// refuses further net dispatch with `-9` (`1409` from download_to_staging =>
/// `91409`), and the target is never committed.
#[test]
fn v05_1180_d1147_02_tight_budget_refuses_dispatch_av() {
    let t0 = Instant::now();
    let dir = scratch("d1147_02_cap");
    let body = sample_body(300);
    let stage_cap = dir.join("cap.bin.part");
    let dst_cap = dir.join("cap.bin");
    let (addr_cap, peer_cap) = fragmented_slow_http_peer(body.clone());
    let src_cap = billing_probe_src(
        addr_cap.port(),
        &stage_cap.to_string_lossy().replace('\\', "/"),
        &dst_cap.to_string_lossy().replace('\\', "/"),
        4096,
    );
    let prod_cap = try_compile_av(&src_cap).expect("compile billing cap");
    let v_cap = run_av(&prod_cap, "billing_cap");
    let _ = peer_cap.join().unwrap();
    assert_eq!(
        v_cap,
        Value::I32(91409),
        "tight 4096 budget must refuse further net read with ERR_BUDGET (-9 => 1409 => 91409): {v_cap:?}"
    );
    assert!(!dst_cap.exists(), "budget-refused transfer must not commit target");
    assert!(!stage_cap.exists(), "budget-refused transfer leaves no staging");
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[v05_1180] D-1147-02 negative cap PASS elapsed={:.3}s rc={v_cap:?}",
        t0.elapsed().as_secs_f64()
    );
}
