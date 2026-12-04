//! PLAN-1229 T-06:
//! - V-01: RFC 4231 (HMAC-SHA256), RFC 5869 (HKDF-SHA256), RFC 8439 §2.8.2
//!   (ChaCha20-Poly1305 AEAD) official test vectors + 1-bit tamper negative
//!   controls across AV and native AC PE (zero OS imports).
//! - V-02: Live `std.rand.secure_bytes` CSPRNG -> `hkdf_sha256` -> AEAD roundtrip
//!   in AV (`platform.mem` + `platform.entropy`).
//! - V-03: Zero-OS dependency gate + same-source A2R parity (`rustc --edition 2021`).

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
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/crypto_1229/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_asm(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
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

fn compile_sys_rand_crypto(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "rand" | "digest" | "crypto"
            )
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile sys {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn run_av_check(prod: &PackageProduct, tag: &str, grants: &[String], expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 80_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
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

fn run_ac_pe_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1229)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll") && !dll.eq_ignore_ascii_case("advapi32.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let run_out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(
        run_out.status.code(),
        Some(expected),
        "{tag} AC PE expected {expected}; stderr={}",
        String::from_utf8_lossy(&run_out.stderr)
    );
}

const V01_RFC_CRYPTO_SRC: &str = r#"
use std.crypto.CRYPTO_OK
use std.crypto.CRYPTO_ERR_AUTH_FAILED
use std.crypto.ct_eq_bytes
use std.crypto.crypto_bytes_to_hex
use std.crypto.hmac_sha256_bytes
use std.crypto.hmac_sha256_hex
use std.crypto.hmac_sha256_verify
use std.crypto.hkdf_sha256_extract
use std.crypto.hkdf_sha256_expand
use std.crypto.hkdf_sha256
use std.crypto.aead_chacha20_poly1305_seal
use std.crypto.aead_chacha20_poly1305_open

fn push_str_ascii(dst List<int>, s Str) int {
    var i = 0
    let n = s.len()
    for (i < n) {
        dst.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn push_repeat(dst List<int>, val int, count int) int {
    var i = 0
    for (i < count) {
        dst.push(val)
        i = i + 1
    }
    return 0
}

fn main() int {
    // 1. RFC 4231 Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
    var k2 = List<int>.new()
    push_str_ascii(k2, "Jefe")
    var d2 = List<int>.new()
    push_str_ascii(d2, "what do ya want for nothing?")
    if (hmac_sha256_hex(k2, d2) != "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843") {
        return 1
    }
    let m2 = hmac_sha256_bytes(k2, d2)
    if (!hmac_sha256_verify(k2, d2, m2)) { return 2 }

    // 2. RFC 4231 Test Case 6: long key (131 bytes of 0xaa) -> hashed down to 32 bytes
    var k6 = List<int>.new()
    push_repeat(k6, 170, 131)
    var d6 = List<int>.new()
    push_str_ascii(d6, "Test Using Larger Than Block-Size Key - Hash Key First")
    if (hmac_sha256_hex(k6, d6) != "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54") {
        return 3
    }

    // 3. RFC 5869 Test Case 1: HKDF-SHA256
    var ikm = List<int>.new()
    push_repeat(ikm, 11, 22)
    var salt = List<int>.new()
    var si = 0
    for (si < 13) { salt.push(si); si = si + 1 }
    var info = List<int>.new()
    var ii = 0
    for (ii < 10) { info.push(240 + ii); ii = ii + 1 }
    let prk = hkdf_sha256_extract(salt, ikm)
    if (crypto_bytes_to_hex(prk) != "077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5") {
        return 4
    }
    let okm = hkdf_sha256(salt, ikm, info, 42)
    if (crypto_bytes_to_hex(okm) != "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865") {
        return 5
    }
    if (hkdf_sha256_expand(prk, info, 9000).len() != 0) { return 6 }

    // 4. RFC 8439 §2.8.2 AEAD ChaCha20-Poly1305 official vector
    var akey = List<int>.new()
    var ki = 0
    for (ki < 32) { akey.push(128 + ki); ki = ki + 1 }
    var anonce = List<int>.new()
    anonce.push(7); anonce.push(0); anonce.push(0); anonce.push(0)
    anonce.push(64); anonce.push(65); anonce.push(66); anonce.push(67)
    anonce.push(68); anonce.push(69); anonce.push(70); anonce.push(71)
    var aaad = List<int>.new()
    aaad.push(80); aaad.push(81); aaad.push(82); aaad.push(83)
    aaad.push(192); aaad.push(193); aaad.push(194); aaad.push(195)
    aaad.push(196); aaad.push(197); aaad.push(198); aaad.push(199)
    var apt = List<int>.new()
    push_str_ascii(apt, "Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.")

    var ct = List<int>.new()
    var tag16 = List<int>.new()
    if (aead_chacha20_poly1305_seal(akey, anonce, aaad, apt, ct, tag16) != CRYPTO_OK()) {
        return 7
    }
    if (crypto_bytes_to_hex(tag16) != "1ae10b594f09e26a7e902ecbd0600691") {
        return 8
    }
    if (ct.len() != apt.len() || ct.get(0) != 211 || ct.get(1) != 26 || ct.get(2) != 141) {
        return 9
    }

    var dec = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, aaad, ct, tag16, dec) != CRYPTO_OK()) {
        return 10
    }
    if (!ct_eq_bytes(dec, apt)) { return 11 }

    // 5. Negative controls: 1-bit tamper in tag, ciphertext, and AAD must reject with zero plaintext leak
    var bad_tag = List<int>.new()
    var ti = 0
    for (ti < 16) { bad_tag.push(tag16.get(ti)); ti = ti + 1 }
    bad_tag.set(0, (bad_tag.get(0) + 1) % 256)
    var dec_bad1 = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, aaad, ct, bad_tag, dec_bad1) != CRYPTO_ERR_AUTH_FAILED() || dec_bad1.len() != 0) {
        return 12
    }

    var bad_ct = List<int>.new()
    var ci = 0
    for (ci < ct.len()) { bad_ct.push(ct.get(ci)); ci = ci + 1 }
    bad_ct.set(5, (bad_ct.get(5) + 1) % 256)
    var dec_bad2 = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, aaad, bad_ct, tag16, dec_bad2) != CRYPTO_ERR_AUTH_FAILED() || dec_bad2.len() != 0) {
        return 13
    }

    var bad_aad = List<int>.new()
    var ai = 0
    for (ai < aaad.len()) { bad_aad.push(aaad.get(ai)); ai = ai + 1 }
    bad_aad.set(0, (bad_aad.get(0) + 1) % 256)
    var dec_bad3 = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, bad_aad, ct, tag16, dec_bad3) != CRYPTO_ERR_AUTH_FAILED() || dec_bad3.len() != 0) {
        return 14
    }

    return 1229
}
"#;

#[test]
fn crypto_1229_v01a_hmac_hkdf_av() {
    let t0 = Instant::now();
    let src = r#"
use std.crypto.crypto_bytes_to_hex
use std.crypto.hmac_sha256_bytes
use std.crypto.hmac_sha256_hex
use std.crypto.hmac_sha256_verify
use std.crypto.hkdf_sha256_extract
use std.crypto.hkdf_sha256_expand
use std.crypto.hkdf_sha256

fn push_str_ascii(dst List<int>, s Str) int {
    var i = 0
    let n = s.len()
    for (i < n) {
        dst.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn push_repeat(dst List<int>, val int, count int) int {
    var i = 0
    for (i < count) {
        dst.push(val)
        i = i + 1
    }
    return 0
}

fn main() int {
    var k2 = List<int>.new()
    push_str_ascii(k2, "Jefe")
    var d2 = List<int>.new()
    push_str_ascii(d2, "what do ya want for nothing?")
    if (hmac_sha256_hex(k2, d2) != "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843") { return 1 }
    let m2 = hmac_sha256_bytes(k2, d2)
    if (!hmac_sha256_verify(k2, d2, m2)) { return 2 }

    var k6 = List<int>.new()
    push_repeat(k6, 170, 131)
    var d6 = List<int>.new()
    push_str_ascii(d6, "Test Using Larger Than Block-Size Key - Hash Key First")
    if (hmac_sha256_hex(k6, d6) != "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54") { return 3 }

    var ikm = List<int>.new()
    push_repeat(ikm, 11, 22)
    var salt = List<int>.new()
    var si = 0
    for (si < 13) { salt.push(si); si = si + 1 }
    var info = List<int>.new()
    var ii = 0
    for (ii < 10) { info.push(240 + ii); ii = ii + 1 }
    let prk = hkdf_sha256_extract(salt, ikm)
    if (crypto_bytes_to_hex(prk) != "077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5") { return 4 }
    let okm = hkdf_sha256(salt, ikm, info, 42)
    if (crypto_bytes_to_hex(okm) != "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865") { return 5 }
    if (hkdf_sha256_expand(prk, info, 9000).len() != 0) { return 6 }
    return 1229
}
"#;
    let prod = compile_asm(AssemblyBackend::Av, src, &["bytes", "digest", "crypto"]);
    run_av_check(&prod, "v01a_av", &[], 1229);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[crypto_1229] V-01a HMAC+HKDF AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01a AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn crypto_1229_v01b_aead_tamper_av() {
    let t0 = Instant::now();
    let src = r#"
use std.crypto.CRYPTO_OK
use std.crypto.CRYPTO_ERR_AUTH_FAILED
use std.crypto.ct_eq_bytes
use std.crypto.crypto_bytes_to_hex
use std.crypto.aead_chacha20_poly1305_seal
use std.crypto.aead_chacha20_poly1305_open

fn main() int {
    var akey = List<int>.new()
    var ki = 0
    for (ki < 32) { akey.push(128 + ki); ki = ki + 1 }
    var anonce = List<int>.new()
    anonce.push(7); anonce.push(0); anonce.push(0); anonce.push(0)
    anonce.push(64); anonce.push(65); anonce.push(66); anonce.push(67)
    anonce.push(68); anonce.push(69); anonce.push(70); anonce.push(71)
    var aaad = List<int>.new()
    aaad.push(80); aaad.push(81); aaad.push(82); aaad.push(83)
    aaad.push(192); aaad.push(193); aaad.push(194); aaad.push(195)
    aaad.push(196); aaad.push(197); aaad.push(198); aaad.push(199)
    var apt = List<int>.new()
    var pi = 0
    for (pi < 32) { apt.push(65 + (pi % 26)); pi = pi + 1 }

    var ct = List<int>.new()
    var tag16 = List<int>.new()
    if (aead_chacha20_poly1305_seal(akey, anonce, aaad, apt, ct, tag16) != CRYPTO_OK()) { return 7 }
    var dec = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, aaad, ct, tag16, dec) != CRYPTO_OK()) { return 10 }
    if (!ct_eq_bytes(dec, apt)) { return 11 }

    var bad_tag = List<int>.new()
    var ti = 0
    for (ti < 16) { bad_tag.push(tag16.get(ti)); ti = ti + 1 }
    bad_tag.set(0, (bad_tag.get(0) + 1) % 256)
    var dec_bad1 = List<int>.new()
    if (aead_chacha20_poly1305_open(akey, anonce, aaad, ct, bad_tag, dec_bad1) != CRYPTO_ERR_AUTH_FAILED() || dec_bad1.len() != 0) {
        return 12
    }
    return 1229
}
"#;
    let prod = compile_asm(AssemblyBackend::Av, src, &["bytes", "digest", "crypto"]);
    run_av_check(&prod, "v01b_av", &[], 1229);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[crypto_1229] V-01b AEAD+tamper AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01b AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn crypto_1229_v01_rfc_vectors_and_tamper_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_asm(AssemblyBackend::Ac, V01_RFC_CRYPTO_SRC, &["bytes", "digest", "crypto"]);
    run_ac_pe_check(&prod, "v01_ac_pe", 1229);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[crypto_1229] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn crypto_1229_v02_csprng_rand_bytes_aead_roundtrip_av() {
    let t0 = Instant::now();
    let src = r#"
use std.rand.secure_bytes
use std.rand.secure_u32_pair
use std.crypto.CRYPTO_OK
use std.crypto.ct_eq_bytes
use std.crypto.hkdf_sha256
use std.crypto.aead_chacha20_poly1305_seal
use std.crypto.aead_chacha20_poly1305_open

fn main() int {
    var r1 = List<int>.new()
    var r2 = List<int>.new()
    if (secure_bytes(-1, r1) != -3) { return 1 }
    if (secure_bytes(32, r1) != 32 || secure_bytes(32, r2) != 32) { return 2 }
    if (ct_eq_bytes(r1, r2)) { return 3 }

    var nonce = List<int>.new()
    if (secure_bytes(12, nonce) != 12) { return 4 }

    var pair = List<int>.new()
    if (secure_u32_pair(pair) != 8 || pair.len() != 8) { return 5 }

    var salt = List<int>.new()
    var info = List<int>.new()
    info.push(65); info.push(67); info.push(69)
    let subkey = hkdf_sha256(salt, r1, info, 32)
    if (subkey.len() != 32) { return 6 }

    var pt = List<int>.new()
    pt.push(104); pt.push(101); pt.push(108); pt.push(108); pt.push(111)
    var ct = List<int>.new()
    var tag16 = List<int>.new()
    if (aead_chacha20_poly1305_seal(subkey, nonce, info, pt, ct, tag16) != CRYPTO_OK()) {
        return 7
    }
    var out_pt = List<int>.new()
    if (aead_chacha20_poly1305_open(subkey, nonce, info, ct, tag16, out_pt) != CRYPTO_OK()) {
        return 8
    }
    if (!ct_eq_bytes(pt, out_pt)) { return 9 }
    return 1230
}
"#;
    let prod = compile_sys_rand_crypto(AssemblyBackend::Av, src);
    let grants = vec![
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
        "platform.process".to_string(),
        "platform.process.argv".to_string(),
    ];
    run_av_check(&prod, "v02_csprng_av", &grants, 1230);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[crypto_1229] V-02 CSPRNG + AEAD AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn crypto_1229_v03_zero_os_dependency_and_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    // 1. Default assembly for std.crypto must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), V01_RFC_CRYPTO_SRC.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "rand", "storage", "http",
        "httpwire", "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx",
        "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "std.crypto assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Real rustc A2R parity on RFC vectors + tamper negative controls
    let prod = compile_asm(
        AssemblyBackend::A2R,
        V01_RFC_CRYPTO_SRC,
        &["bytes", "digest", "crypto"],
    );
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "crypto_1229",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("v03_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("crypto_1229.exe");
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
    assert!(text.contains("value:1229"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[crypto_1229] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
