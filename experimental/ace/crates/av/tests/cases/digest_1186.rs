//! PLAN-1186 T-05:
//! - V-01: Shared pure-Auto SHA-256 (FIPS 180-4) and IEEE CRC-32 vectors,
//!   raw 32-byte + 64-char hex, arbitrary chunking, zero-len no-op,
//!   pre-validation on bad ranges/bytes without advancing state, and
//!   rejection after finalize.
//! - V-02: Streaming file SHA-256 & CRC-32 with bounded 4 KiB buffer,
//!   missing/budget-exceeded failure cleanup, and >1 MiB explicit budget.
//! - V-03: Shared source verification for AAC (`digest.at`) and ZIP (`zip.at`),
//!   plus legacy `file_sha256` compatibility.
//! - V-04: Same-source ordinary Auto consumer across AV, native AC PE,
//!   real `rustc` A2R, and real Python A2PY.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::runtime_contract::sha256_hex as rust_sha256_hex;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_net_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/digest1186/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rust_crc32_hex(data: &[u8]) -> String {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    format!("{:08x}", !crc)
}

fn compile_sys(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn compile_sys_digest_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "digest" | "filedigest"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn digest_grants() -> Vec<String> {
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

fn run_av_with_steps(src: &str, tag: &str, max_steps: u64) -> i32 {
    let prod = compile_sys_digest_minimal(AssemblyBackend::Av, src);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps,
        ..ace_av_core::ExecLimits::default()
    };
    let out = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &digest_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av run: {e}"),
    }
}

fn escape_auto_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[test]
fn digest_1186_v01_sha256_core_and_incremental_av() {
    let t0 = Instant::now();
    let sha_empty = rust_sha256_hex(b"");
    let sha_abc = rust_sha256_hex(b"abc");
    let sha_nul = rust_sha256_hex(b"a\0b");

    let src = format!(
        r#"
use std.digest.sha256_new
use std.digest.sha256_update
use std.digest.sha256_update_range
use std.digest.sha256_update_str
use std.digest.sha256_finalize_bytes
use std.digest.sha256_finalize_hex
use std.digest.sha256_hex
use std.digest.sha256_bytes_str

fn main() int {{
    if (sha256_hex("") != "{sha_empty}") {{ return 1 }}
    if (sha256_hex("abc") != "{sha_abc}") {{ return 2 }}
    if (sha256_hex("a\0b") != "{sha_nul}") {{ return 3 }}

    let raw_abc = sha256_bytes_str("abc")
    if (raw_abc.len() != 32 || raw_abc.get(0) != 186 || raw_abc.get(31) != 173) {{ return 4 }}

    var sample = List<int>.new()
    sample.push(1); sample.push(2); sample.push(3)
    var bad_b = List<int>.new()
    bad_b.push(10); bad_b.push(256)

    var st = sha256_new()
    if (sha256_update_str(st, "a") != 0) {{ return 5 }}
    if (sha256_update_range(st, sample, 0, 0) != 0) {{ return 6 }}
    if (sha256_update_range(st, sample, -1, 2) != -2) {{ return 7 }}
    if (sha256_update_range(st, sample, 2, 2) != -2) {{ return 8 }}
    if (sha256_update(st, bad_b) != -3) {{ return 9 }}
    if (sha256_update_str(st, "bc") != 0) {{ return 10 }}
    if (sha256_finalize_hex(st) != "{sha_abc}") {{ return 11 }}
    if (sha256_update_str(st, "x") != -1) {{ return 12 }}
    if (sha256_finalize_hex(st) != "") {{ return 13 }}
    if (sha256_finalize_bytes(st).len() != 0) {{ return 14 }}

    return 0
}}
"#
    );

    let code = run_av_with_steps(&src, "v01_sha_core_av", 64_000_000);
    assert_eq!(code, 0, "V-01 SHA-256 core exited with {code}");
    eprintln!(
        "[digest_1186] V-01 SHA-256 core PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v01_sha256_boundaries_av() {
    let t0 = Instant::now();
    let sha_55 = rust_sha256_hex(&vec![b'a'; 55]);
    let sha_56 = rust_sha256_hex(&vec![b'a'; 56]);
    let sha_64 = rust_sha256_hex(&vec![b'a'; 64]);

    let src = format!(
        r#"
use std.digest.sha256_hex_bytes

fn rep_a(n int) List<int> {{
    var xs = List<int>.new()
    var i = 0
    for (i < n) {{
        xs.push(97)
        i = i + 1
    }}
    return xs
}}

fn main() int {{
    if (sha256_hex_bytes(rep_a(55)) != "{sha_55}") {{ return 1 }}
    if (sha256_hex_bytes(rep_a(56)) != "{sha_56}") {{ return 2 }}
    if (sha256_hex_bytes(rep_a(64)) != "{sha_64}") {{ return 3 }}
    return 0
}}
"#
    );

    let code = run_av_with_steps(&src, "v01_sha_bnd_av", 64_000_000);
    assert_eq!(code, 0, "V-01 SHA-256 boundaries exited with {code}");
    eprintln!(
        "[digest_1186] V-01 SHA-256 boundaries PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v01_sha256_all_bytes_av() {
    let t0 = Instant::now();
    let all_256: Vec<u8> = (0..=255u8).collect();
    let sha_256 = rust_sha256_hex(&all_256);

    let src = format!(
        r#"
use std.digest.sha256_hex_bytes

fn main() int {{
    var all_b = List<int>.new()
    var b = 0
    for (b < 256) {{
        all_b.push(b)
        b = b + 1
    }}
    if (sha256_hex_bytes(all_b) != "{sha_256}") {{ return 1 }}
    return 0
}}
"#
    );

    let code = run_av_with_steps(&src, "v01_sha_256_av", 64_000_000);
    assert_eq!(code, 0, "V-01 SHA-256 all-bytes exited with {code}");
    eprintln!(
        "[digest_1186] V-01 SHA-256 all-bytes PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v01_crc32_vectors_av() {
    let t0 = Instant::now();
    let all_256: Vec<u8> = (0..=255u8).collect();
    let crc_empty = rust_crc32_hex(b"");
    let crc_123 = rust_crc32_hex(b"123456789");
    let crc_256 = rust_crc32_hex(&all_256);
    assert_eq!(crc_123, "cbf43926");

    let src = format!(
        r#"
use std.digest.crc32_new
use std.digest.crc32_update_range
use std.digest.crc32_update_str
use std.digest.crc32_finalize_hex
use std.digest.crc32_hex
use std.digest.crc32_hex_bytes

fn main() int {{
    var all_b = List<int>.new()
    var b = 0
    for (b < 256) {{
        all_b.push(b)
        b = b + 1
    }}
    var bad_b = List<int>.new()
    bad_b.push(10)
    bad_b.push(256)

    if (crc32_hex("") != "{crc_empty}") {{ return 1 }}
    if (crc32_hex("123456789") != "{crc_123}") {{ return 2 }}
    if (crc32_hex_bytes(all_b) != "{crc_256}") {{ return 3 }}

    var cst = crc32_new()
    if (crc32_update_str(cst, "1234") != 0) {{ return 4 }}
    if (crc32_update_range(cst, bad_b, 0, 2) != -3) {{ return 5 }}
    if (crc32_update_range(cst, all_b, 0, 0) != 0) {{ return 6 }}
    if (crc32_update_str(cst, "56789") != 0) {{ return 7 }}
    if (crc32_finalize_hex(cst) != "{crc_123}") {{ return 8 }}
    if (crc32_update_str(cst, "0") != -1) {{ return 9 }}
    if (crc32_finalize_hex(cst) != "") {{ return 10 }}

    return 0
}}
"#
    );

    let code = run_av_with_steps(&src, "v01_crc_av", 64_000_000);
    assert_eq!(code, 0, "V-01 CRC-32 exited with {code}");
    eprintln!(
        "[digest_1186] V-01 CRC-32 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v02_streaming_file_sha256_av() {
    let t0 = Instant::now();
    let dir = scratch("v02_sha_fixture");
    let sha_f = dir.join("sha_multi.bin");
    let sha_data: Vec<u8> = (0..150usize).map(|i| (i % 251) as u8).collect();
    std::fs::write(&sha_f, &sha_data).unwrap();
    let exp_sha = rust_sha256_hex(&sha_data);

    let src = format!(
        r#"
use std.filedigest.file_sha256_stream

fn main() int {{
    let rs = file_sha256_stream("{sha_f}", 1048576)
    if (!rs.ok || rs.bytes_read != 150 || rs.hex != "{exp_sha}") {{ return 1 }}

    // Missing file fails cleanly with empty hex
    let rmiss = file_sha256_stream("{dir}/missing_1186.bin", 1048576)
    if (rmiss.ok || rmiss.hex != "" || rmiss.err != "not_found") {{ return 2 }}

    // Tight budget rejects without emitting digest
    let rbud = file_sha256_stream("{sha_f}", 128)
    if (rbud.ok || rbud.hex != "" || rbud.err != "budget_exceeded") {{ return 3 }}

    return 0
}}
"#,
        sha_f = escape_auto_str(&sha_f),
        dir = escape_auto_str(&dir),
    );

    let code = run_av_with_steps(&src, "v02_sha_av", 64_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "V-02 SHA-256 exited with {code}");
    eprintln!(
        "[digest_1186] V-02 SHA-256 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v02_streaming_file_crc32_av() {
    let t0 = Instant::now();
    let dir = scratch("v02_crc_fixture");
    let crc_f = dir.join("crc_multi_chunk.bin");
    let crc_data: Vec<u8> = (0..1_000usize).map(|i| (i % 251) as u8).collect();
    std::fs::write(&crc_f, &crc_data).unwrap();
    let exp_crc = rust_crc32_hex(&crc_data);

    let src = format!(
        r#"
use std.filedigest.file_crc32_stream

fn main() int {{
    let rc = file_crc32_stream("{crc_f}", 1048576)
    if (!rc.ok || rc.bytes_read != 1000 || rc.hex != "{exp_crc}") {{ return 1 }}
    return 0
}}
"#,
        crc_f = escape_auto_str(&crc_f),
    );

    let code = run_av_with_steps(&src, "v02_crc_av", 64_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "V-02 CRC-32 exited with {code}");
    eprintln!(
        "[digest_1186] V-02 CRC-32 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v03_aac_and_zip_shared_source_av() {
    let t0 = Instant::now();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let aac_digest =
        std::fs::read_to_string(root.join("experimental/ace/aac/support/digest.at")).unwrap();
    let zip_src = std::fs::read_to_string(root.join("stdlib/ace/sys/zip.at")).unwrap();
    assert!(
        aac_digest.contains("use std.digest."),
        "AAC digest.at must delegate SHA-256 to std.digest"
    );
    assert!(
        !aac_digest.contains("fn sha_k("),
        "AAC digest.at must not keep duplicate sha_k"
    );
    assert!(
        zip_src.contains("use std.digest.crc32_verify"),
        "zip.at must delegate CRC-32 to std.digest"
    );
    assert!(
        !zip_src.contains("fn build_crc_tables16("),
        "zip.at must not keep duplicate build_crc_tables16"
    );

    let dir = scratch("v03_fixture");
    let empty_f = dir.join("empty.bin");
    std::fs::write(&empty_f, b"").unwrap();
    let bin_f = dir.join("bin.bin");
    let bin_data = b"\x00\x01\xffabc\x00";
    std::fs::write(&bin_f, bin_data).unwrap();
    let exp_empty = rust_sha256_hex(b"");
    let exp_bin = rust_sha256_hex(bin_data);

    let src = format!(
        r#"
use std.filedigest.file_sha256

fn main() int {{
    if (file_sha256("{empty_f}") != "{exp_empty}") {{ return 1 }}
    if (file_sha256("{bin_f}") != "{exp_bin}") {{ return 2 }}
    if (file_sha256("{dir}/no_such_file.bin") != "") {{ return 3 }}
    return 0
}}
"#,
        empty_f = escape_auto_str(&empty_f),
        bin_f = escape_auto_str(&bin_f),
        dir = escape_auto_str(&dir),
    );

    let code = run_av_with_steps(&src, "v03_av", 64_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "V-03 exited with {code}");
    eprintln!(
        "[digest_1186] V-03 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn consumer_source(f_path: &Path, exp_sha: &str, exp_crc: &str) -> String {
    format!(
        r#"
use std.digest.sha256_hex
use std.digest.crc32_hex
use std.filedigest.file_sha256_stream
use std.filedigest.file_crc32_stream

fn main() int {{
    if (sha256_hex("abc") != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") {{ return 1 }}
    if (crc32_hex("123456789") != "cbf43926") {{ return 2 }}
    let rs = file_sha256_stream("{f}", 2097152)
    if (!rs.ok || rs.hex != "{exp_sha}") {{ return 3 }}
    let rc = file_crc32_stream("{f}", 2097152)
    if (!rc.ok || rc.hex != "{exp_crc}") {{ return 4 }}
    return 0
}}
"#,
        f = escape_auto_str(f_path),
    )
}

#[test]
fn digest_1186_v04_consumer_av() {
    let t0 = Instant::now();
    let dir = scratch("v04_av_tree");
    let f = dir.join("payload.bin");
    let data = b"plan-1186-shared-digest-payload-0123456789";
    std::fs::write(&f, data).unwrap();
    let src = consumer_source(&f, &rust_sha256_hex(data), &rust_crc32_hex(data));
    let code = run_av_with_steps(&src, "v04_av", 64_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "V-04 AV exited with {code}");
    eprintln!(
        "[digest_1186] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn digest_1186_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let dir = scratch("v04_ac_tree");
    let f_small = dir.join("payload.bin");
    let data_small = b"plan-1186-shared-digest-payload-0123456789";
    std::fs::write(&f_small, data_small).unwrap();
    let f_big = dir.join("over_1mib_pe.bin");
    let data_big = vec![0x42u8; 1_048_577];
    std::fs::write(&f_big, &data_big).unwrap();
    let exp_sha = rust_sha256_hex(data_small);
    let exp_crc_big = rust_crc32_hex(&data_big);
    let src = format!(
        r#"
use std.digest.sha256_hex
use std.digest.crc32_hex
use std.filedigest.file_sha256_stream
use std.filedigest.file_crc32_stream

fn main() int {{
    if (sha256_hex("abc") != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") {{ return 1 }}
    if (crc32_hex("123456789") != "cbf43926") {{ return 2 }}
    let rs = file_sha256_stream("{f_small}", 1048576)
    if (!rs.ok || rs.hex != "{exp_sha}") {{ return 3 }}
    let rc = file_crc32_stream("{f_big}", 2097152)
    if (!rc.ok || rc.bytes_read != 1048577 || rc.hex != "{exp_crc_big}") {{ return 4 }}
    return 0
}}
"#,
        f_small = escape_auto_str(&f_small),
        f_big = escape_auto_str(&f_big),
    );
    let prod = compile_sys_digest_minimal(AssemblyBackend::Ac, &src);
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "d_main",
            &bdir,
            None,
            None,
            1186,
            &digest_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "digest consumer must not import ws2_32.dll ({sym})"
        );
    }
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&bdir)
        .output()
        .expect("run AC PE");
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-04 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[digest_1186] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn digest_1186_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("v04_a2r_tree");
    let f = dir.join("payload.bin");
    let data = b"plan-1186-shared-digest-payload-0123456789";
    std::fs::write(&f, data).unwrap();
    let src = consumer_source(&f, &rust_sha256_hex(data), &rust_crc32_hex(data));
    let prod = compile_sys_digest_minimal(AssemblyBackend::A2R, &src);
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "digest1186",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v04_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("digest1186.exe");
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-l", "advapi32", "-o"])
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
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "V-04 A2R consumer: {text}");
    eprintln!(
        "[digest_1186] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn digest_1186_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("v04_a2py_tree");
    let f = dir.join("payload.bin");
    let data = b"plan-1186-shared-digest-payload-0123456789";
    std::fs::write(&f, data).unwrap();
    let src = consumer_source(&f, &rust_sha256_hex(data), &rust_crc32_hex(data));
    let prod = compile_sys_digest_minimal(AssemblyBackend::A2Py, &src);
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "digest1186",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    )
    .unwrap();
    let pdir = scratch("v04_a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let text = format!(
        "exit={:?} stdout={:?} stderr={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim(),
        String::from_utf8_lossy(&run.stderr).trim()
    );
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(text.contains("value:0"), "V-04 A2PY consumer ({}): {text}", pdir.display());
    let _ = std::fs::remove_dir_all(&pdir);
    eprintln!(
        "[digest_1186] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
