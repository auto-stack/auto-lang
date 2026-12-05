//! PLAN-1245 T-05:
//! - V-01a: `std.cryptox` (SHA-512, SHA-384, HMAC-SHA512, BLAKE3) across AV, AC PE, A2R.
//! - V-01b: `std.cryptox` (AES-128-GCM + tampered tag rejection) across AV, AC PE, A2R.
//! - V-02a: `std.kdf` (BLAKE2b-512, PBKDF2-SHA256/512, Argon2id) across AV, AC PE, A2R.
//! - V-02b: `std.ecc` (X25519 RFC 7748) across AV, AC PE, A2R.
//! - V-03:  `std.ecc` (Ed25519 RFC 8032) across AV, AC PE, A2R.
//! - V-04:  `std.x509` (PEM, ASN.1 DER, X.509 v3 + Ed25519 self-signed verification) across AV, AC PE, A2R.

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
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/crypto_x509_1245/{tag}-{}", std::process::id()));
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

fn verify_av_ac_a2r(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let t0 = Instant::now();
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 300_000_000,
        max_slot_bytes: 32 << 20,
        wall: std::time::Duration::from_secs(60),
        ..ace_av_core::ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &ace_av_core::CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(
            av_out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(n),
                ..
            } if n == expected
        ),
        "{tag} AV: {av_out:?}"
    );

    // 2. AC PE (<= 512 KiB, zero OS DLLs)
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &store, tag, 1245)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(out.status.code(), Some(expected), "{tag} AC PE exit");
    assert!(
        pe_bytes.len() <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE {} > {}",
        pe_bytes.len(),
        MAX_BARE_METAL_PE_BYTES
    );

    // 3. A2R (rustc --edition 2021)
    let a2r_prod = compile_pure(AssemblyBackend::A2R, src, keep_ids);
    let a2r_store = scratch(&format!("{tag}_a2r_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &a2r_store,
        tag,
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .expect("a2r cold");
    let bdir = scratch(&format!("{tag}_a2r_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join(format!("{tag}_a2r.exe"));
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
        .expect("run a2r");
    let r_text = String::from_utf8_lossy(&r_out.stdout).trim().to_string();
    assert!(
        r_text.contains(&format!("value:{expected}")),
        "{tag} A2R exit={:?} stdout={r_text} dir={}",
        r_out.status.code(),
        bdir.display()
    );
    let _ = std::fs::remove_dir_all(&a2r_store);
    let _ = std::fs::remove_dir_all(&bdir);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[crypto_x509_1245] {tag}: AV+AC(pe_bytes={})+A2R PASS elapsed={elapsed:.3}s",
        pe_bytes.len()
    );
}

#[test]
fn crypto_x509_1245_v01a_cryptox_sha512_blake3() {
    let src = r#"
use std.cryptox.sha512_hex
use std.cryptox.sha384_hex
use std.cryptox.hmac_sha512_hex
use std.cryptox.blake3_hash
use std.cryptox.blake3_hex
use std.cryptox.blake3_keyed_hash
use std.cryptox.blake3_derive_key

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var abc = List<int>.new()
    push_ascii(abc, "abc")
    if (sha512_hex(abc) != "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f") {
        return 1
    }
    if (sha384_hex(abc) != "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7") {
        return 2
    }

    var hk = List<int>.new(); push_ascii(hk, "key")
    var hm = List<int>.new(); push_ascii(hm, "The quick brown fox jumps over the lazy dog")
    if (hmac_sha512_hex(hk, hm) != "b42af09057bac1e2d41708e48a902e09b5ff7f12ab428a4fe86653c73dd248fb82f948a549f7b791a5b41915ee4d1ec3935357e4e2317250d0372afa2ebeeb3a") {
        return 3
    }

    var empty = List<int>.new()
    if (blake3_hex(empty) != "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262") {
        return 4
    }
    if (blake3_hex(abc) != "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85") {
        return 5
    }
    var big = List<int>.new()
    var bi = 0
    for (bi < 1025) { big.push(bi % 251); bi = bi + 1 }
    var bh = List<int>.new()
    if (blake3_hash(big, bh) != 0 || bh.len() != 32) { return 6 }
    var kh = List<int>.new()
    if (blake3_keyed_hash(bh, abc, kh) != 0 || kh.len() != 32) { return 7 }
    var dk = List<int>.new()
    if (blake3_derive_key(abc, bh, dk) != 0 || dk.len() != 32) { return 8 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v01a_sha512_blake3",
        src,
        &["bytes", "digest", "crypto", "cryptox"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v01b_cryptox_aes_gcm() {
    let src = r#"
use std.cryptox.aes_gcm_seal
use std.cryptox.aes_gcm_open
use std.cryptox.cryptox_bytes_to_hex
use std.cryptox.CRYPTOX_ERR_AUTH_FAILED

fn main() int {
    var empty = List<int>.new()
    var key16 = List<int>.new()
    var i = 0; for (i < 16) { key16.push(0); i = i + 1 }
    var nonce12 = List<int>.new()
    i = 0; for (i < 12) { nonce12.push(0); i = i + 1 }
    var pt16 = List<int>.new()
    i = 0; for (i < 16) { pt16.push(0); i = i + 1 }
    var ct = List<int>.new()
    var gcm_tag = List<int>.new()
    if (aes_gcm_seal(key16, nonce12, empty, pt16, ct, gcm_tag) != 0) { return 9 }
    if (cryptox_bytes_to_hex(ct) != "0388dace60b6a392f328c2b971b2fe78") { return 10 }
    if (cryptox_bytes_to_hex(gcm_tag) != "ab6e47d42cec13bdf53a67b21257bddf") { return 11 }

    var dec = List<int>.new()
    if (aes_gcm_open(key16, nonce12, empty, ct, gcm_tag, dec) != 0 || dec.len() != 16) { return 12 }
    gcm_tag.set(0, (gcm_tag.get(0) + 1) % 256)
    if (aes_gcm_open(key16, nonce12, empty, ct, gcm_tag, dec) != CRYPTOX_ERR_AUTH_FAILED()) { return 13 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v01b_aes_gcm",
        src,
        &["bytes", "digest", "crypto", "cryptox"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v02a1_kdf_blake2b_argon2id() {
    let src = r#"
use std.kdf.blake2b_512_hex
use std.kdf.argon2id_hash
use std.kdf.KDF_ERR_INVALID_ARG

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var abc = List<int>.new(); push_ascii(abc, "abc")
    if (blake2b_512_hex(abc) != "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923") {
        return 1
    }
    var pwd = List<int>.new(); push_ascii(pwd, "password")
    var salt = List<int>.new(); push_ascii(salt, "salt")
    var a2_tag1 = List<int>.new()
    var a2_tag2 = List<int>.new()
    if (argon2id_hash(pwd, salt, 1, 8, 32, a2_tag1) != 0 || a2_tag1.len() != 32) { return 4 }
    if (argon2id_hash(pwd, salt, 1, 4, 32, a2_tag2) != KDF_ERR_INVALID_ARG()) { return 7 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v02a1_argon2id",
        src,
        &["bytes", "digest", "crypto", "cryptox", "kdf"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v02a3_kdf_pbkdf2_sha256() {
    let src = r#"
use std.kdf.pbkdf2_sha256_hex

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var pwd = List<int>.new(); push_ascii(pwd, "password")
    var salt = List<int>.new(); push_ascii(salt, "salt")
    if (pbkdf2_sha256_hex(pwd, salt, 2, 32) != "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43") {
        return 2
    }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v02a3_pbkdf2_256",
        src,
        &["bytes", "digest", "crypto", "cryptox", "kdf"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v02a2_kdf_pbkdf2_sha512() {
    let src = r#"
use std.kdf.pbkdf2_sha512_hex

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var pwd = List<int>.new(); push_ascii(pwd, "password")
    var salt = List<int>.new(); push_ascii(salt, "salt")
    if (pbkdf2_sha512_hex(pwd, salt, 2, 32) != "e1d9c16aa681708a45f5c7c4e215ceb66e011a2e9f0040713f18aefdb866d53c") {
        return 3
    }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v02a2_pbkdf2_512",
        src,
        &["bytes", "digest", "crypto", "cryptox", "kdf"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v02b_ecc_x25519() {
    let src = r#"
use std.ecc.x25519_public_key
use std.ecc.x25519_scalarmult
use std.cryptox.cryptox_bytes_to_hex

fn hex_nibble(c int) int {
    if (c >= 48 && c <= 57) { return c - 48 }
    if (c >= 97 && c <= 102) { return c - 97 + 10 }
    return 0
}

fn hex_to_bytes(h Str, out List<int>) int {
    out.clear()
    var i = 0
    for (i + 1 < h.len()) {
        let hi = hex_nibble(h.char_at(i).to_codepoint())
        let lo = hex_nibble(h.char_at(i + 1).to_codepoint())
        out.push(hi * 16 + lo)
        i = i + 2
    }
    return 0
}

fn main() int {
    var alice_sk = List<int>.new()
    hex_to_bytes("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a", alice_sk)
    var bob_pk = List<int>.new()
    hex_to_bytes("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f", bob_pk)
    var alice_pk = List<int>.new()
    if (x25519_public_key(alice_sk, alice_pk) != 0) { return 8 }
    if (cryptox_bytes_to_hex(alice_pk) != "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a") {
        return 9
    }
    var sh1 = List<int>.new()
    if (x25519_scalarmult(alice_sk, bob_pk, sh1) != 0) { return 10 }
    if (cryptox_bytes_to_hex(sh1) != "4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742") {
        return 11
    }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v02b_x25519",
        src,
        &["bytes", "digest", "crypto", "cryptox", "ecc"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v03a_ecc_ed25519_keygen_sign() {
    let src = r#"
use std.ecc.ed25519_public_key
use std.ecc.ed25519_sign_with_pk
use std.cryptox.cryptox_bytes_to_hex

fn hex_nibble(c int) int {
    if (c >= 48 && c <= 57) { return c - 48 }
    if (c >= 97 && c <= 102) { return c - 97 + 10 }
    return 0
}

fn hex_to_bytes(h Str, out List<int>) int {
    out.clear()
    var i = 0
    for (i + 1 < h.len()) {
        let hi = hex_nibble(h.char_at(i).to_codepoint())
        let lo = hex_nibble(h.char_at(i + 1).to_codepoint())
        out.push(hi * 16 + lo)
        i = i + 2
    }
    return 0
}

fn main() int {
    var seed = List<int>.new()
    hex_to_bytes("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", seed)
    var ed_pk = List<int>.new()
    if (ed25519_public_key(seed, ed_pk) != 0) { return 14 }
    if (cryptox_bytes_to_hex(ed_pk) != "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a") {
        return 15
    }
    var empty = List<int>.new()
    var sig = List<int>.new()
    if (ed25519_sign_with_pk(seed, ed_pk, empty, sig) != 0) { return 16 }
    if (cryptox_bytes_to_hex(sig) != "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b") {
        return 17
    }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v03a_ed25519_sign",
        src,
        &["bytes", "digest", "crypto", "cryptox", "ecc"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v03b_ecc_ed25519_verify() {
    let src = r#"
use std.ecc.ed25519_verify
use std.ecc.ECC_ERR_VERIFY_FAILED

fn hex_nibble(c int) int {
    if (c >= 48 && c <= 57) { return c - 48 }
    if (c >= 97 && c <= 102) { return c - 97 + 10 }
    return 0
}

fn hex_to_bytes(h Str, out List<int>) int {
    out.clear()
    var i = 0
    for (i + 1 < h.len()) {
        let hi = hex_nibble(h.char_at(i).to_codepoint())
        let lo = hex_nibble(h.char_at(i + 1).to_codepoint())
        out.push(hi * 16 + lo)
        i = i + 2
    }
    return 0
}

fn main() int {
    var ed_pk = List<int>.new()
    hex_to_bytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", ed_pk)
    var sig = List<int>.new()
    hex_to_bytes("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b", sig)
    var empty = List<int>.new()
    if (ed25519_verify(ed_pk, empty, sig) != 0) { return 18 }
    var bad_msg = List<int>.new(); bad_msg.push(1)
    if (ed25519_verify(ed_pk, bad_msg, sig) != ECC_ERR_VERIFY_FAILED()) { return 19 }
    sig.set(63, 255)
    if (ed25519_verify(ed_pk, empty, sig) != ECC_ERR_VERIFY_FAILED()) { return 20 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v03b_ed25519_verify",
        src,
        &["bytes", "digest", "crypto", "cryptox", "ecc"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v04a_x509_pem_der_parse() {
    let src = r#"
use std.x509.pem_encode
use std.x509.x509_parse_pem
use std.x509.X509_ERR_INVALID_PEM
use std.x509.X509_ERR_INVALID_DER

fn hex_nibble(c int) int {
    if (c >= 48 && c <= 57) { return c - 48 }
    if (c >= 97 && c <= 102) { return c - 97 + 10 }
    return 0
}

fn hex_to_bytes(h Str, out List<int>) int {
    out.clear()
    var i = 0
    for (i + 1 < h.len()) {
        let hi = hex_nibble(h.char_at(i).to_codepoint())
        let lo = hex_nibble(h.char_at(i + 1).to_codepoint())
        out.push(hi * 16 + lo)
        i = i + 2
    }
    return 0
}

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn wrap_tlv(der_tag int, body List<int>, out List<int>) int {
    out.clear()
    out.push(der_tag)
    let n = body.len()
    if (n < 128) {
        out.push(n)
    } else {
        out.push(0x81)
        out.push(n)
    }
    var i = 0
    for (i < n) { out.push(body.get(i)); i = i + 1 }
    return 0
}

fn append_list(dst List<int>, src List<int>) int {
    var i = 0
    for (i < src.len()) { dst.push(src.get(i)); i = i + 1 }
    return 0
}

fn main() int {
    var pk = List<int>.new()
    hex_to_bytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", pk)
    var sig = List<int>.new()
    hex_to_bytes("94c3510998dc6cc4d3a327497c09426cfbd7924b8a60ce3b5ced1246eb7c4880eda4b7baed160b3841234f774716fbe4a8e0d1a6af626be75462ce187db5c800", sig)

    var alg_body = List<int>.new()
    alg_body.push(0x06); alg_body.push(3); alg_body.push(0x2b); alg_body.push(0x65); alg_body.push(0x70)
    var alg_seq = List<int>.new()
    wrap_tlv(0x30, alg_body, alg_seq)

    var cn_val = List<int>.new(); push_ascii(cn_val, "ACE Root")
    var cn_tlv = List<int>.new(); wrap_tlv(0x0c, cn_val, cn_tlv)
    var atv_body = List<int>.new()
    atv_body.push(0x06); atv_body.push(3); atv_body.push(0x55); atv_body.push(0x04); atv_body.push(0x03)
    append_list(atv_body, cn_tlv)
    var atv_seq = List<int>.new(); wrap_tlv(0x30, atv_body, atv_seq)
    var rdn_set = List<int>.new(); wrap_tlv(0x31, atv_seq, rdn_set)
    var name_seq = List<int>.new(); wrap_tlv(0x30, rdn_set, name_seq)

    var nb_b = List<int>.new(); push_ascii(nb_b, "250101000000Z")
    var na_b = List<int>.new(); push_ascii(na_b, "350101000000Z")
    var nb_t = List<int>.new(); wrap_tlv(0x17, nb_b, nb_t)
    var na_t = List<int>.new(); wrap_tlv(0x17, na_b, na_t)
    var val_body = List<int>.new(); append_list(val_body, nb_t); append_list(val_body, na_t)
    var val_seq = List<int>.new(); wrap_tlv(0x30, val_body, val_seq)

    var pk_bs_body = List<int>.new(); pk_bs_body.push(0); append_list(pk_bs_body, pk)
    var pk_bs = List<int>.new(); wrap_tlv(0x03, pk_bs_body, pk_bs)
    var spki_body = List<int>.new(); append_list(spki_body, alg_seq); append_list(spki_body, pk_bs)
    var spki_seq = List<int>.new(); wrap_tlv(0x30, spki_body, spki_seq)

    var tbs_body = List<int>.new()
    tbs_body.push(0xa0); tbs_body.push(3); tbs_body.push(0x02); tbs_body.push(1); tbs_body.push(2)
    tbs_body.push(0x02); tbs_body.push(1); tbs_body.push(7)
    append_list(tbs_body, alg_seq)
    append_list(tbs_body, name_seq)
    append_list(tbs_body, val_seq)
    append_list(tbs_body, name_seq)
    append_list(tbs_body, spki_seq)

    var tbs_seq = List<int>.new()
    wrap_tlv(0x30, tbs_body, tbs_seq)

    var sig_bs_body = List<int>.new(); sig_bs_body.push(0); append_list(sig_bs_body, sig)
    var sig_bs = List<int>.new(); wrap_tlv(0x03, sig_bs_body, sig_bs)
    var cert_body = List<int>.new()
    append_list(cert_body, tbs_seq)
    append_list(cert_body, alg_seq)
    append_list(cert_body, sig_bs)
    var cert_der = List<int>.new()
    wrap_tlv(0x30, cert_body, cert_der)

    let pem = pem_encode("CERTIFICATE", cert_der)
    var fields = List<Str>.new()
    var bounds = List<int>.new()
    var out_pk = List<int>.new()
    var out_sig = List<int>.new()
    var sans = List<Str>.new()
    if (x509_parse_pem(pem, fields, bounds, out_pk, out_sig, sans) != 0) { return 3 }
    let f_ver = fields.remove(0)
    let f_ser = fields.remove(0)
    let f_salg = fields.remove(0)
    let f_iss = fields.remove(0)
    let f_sub = fields.remove(0)
    let f_nb = fields.remove(0)
    let f_na = fields.remove(0)
    if (f_ver != "3" || f_ser != "07" || f_salg != "1.3.101.112") { return 4 }
    if (f_iss != "ACE Root" || f_sub != "ACE Root") { return 5 }
    if (f_nb != "250101000000Z" || f_na != "350101000000Z") { return 6 }
    if (out_pk.len() != 32 || out_sig.len() != 64) { return 7 }
    if (x509_parse_pem("not a pem", fields, bounds, out_pk, out_sig, sans) != X509_ERR_INVALID_PEM()) { return 8 }
    let bad_pem = pem_encode("CERTIFICATE", pk)
    if (x509_parse_pem(bad_pem, fields, bounds, out_pk, out_sig, sans) != X509_ERR_INVALID_DER()) { return 9 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v04a_x509_parse",
        src,
        &["bytes", "conv", "digest", "crypto", "cryptox", "ecc", "x509"],
        100,
    );
}

#[test]
fn crypto_x509_1245_v04b_x509_ed25519_verify() {
    let src = r#"
use std.x509.x509_verify_ed25519_self_signed
use std.x509.X509_ERR_VERIFY_FAILED

fn hex_nibble(c int) int {
    if (c >= 48 && c <= 57) { return c - 48 }
    if (c >= 97 && c <= 102) { return c - 97 + 10 }
    return 0
}

fn hex_to_bytes(h Str, out List<int>) int {
    out.clear()
    var i = 0
    for (i + 1 < h.len()) {
        let hi = hex_nibble(h.char_at(i).to_codepoint())
        let lo = hex_nibble(h.char_at(i + 1).to_codepoint())
        out.push(hi * 16 + lo)
        i = i + 2
    }
    return 0
}

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn wrap_tlv(der_tag int, body List<int>, out List<int>) int {
    out.clear()
    out.push(der_tag)
    let n = body.len()
    if (n < 128) {
        out.push(n)
    } else {
        out.push(0x81)
        out.push(n)
    }
    var i = 0
    for (i < n) { out.push(body.get(i)); i = i + 1 }
    return 0
}

fn append_list(dst List<int>, src List<int>) int {
    var i = 0
    for (i < src.len()) { dst.push(src.get(i)); i = i + 1 }
    return 0
}

fn main() int {
    var pk = List<int>.new()
    hex_to_bytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", pk)
    var sig = List<int>.new()
    hex_to_bytes("94c3510998dc6cc4d3a327497c09426cfbd7924b8a60ce3b5ced1246eb7c4880eda4b7baed160b3841234f774716fbe4a8e0d1a6af626be75462ce187db5c800", sig)

    var alg_body = List<int>.new()
    alg_body.push(0x06); alg_body.push(3); alg_body.push(0x2b); alg_body.push(0x65); alg_body.push(0x70)
    var alg_seq = List<int>.new()
    wrap_tlv(0x30, alg_body, alg_seq)

    var cn_val = List<int>.new(); push_ascii(cn_val, "ACE Root")
    var cn_tlv = List<int>.new(); wrap_tlv(0x0c, cn_val, cn_tlv)
    var atv_body = List<int>.new()
    atv_body.push(0x06); atv_body.push(3); atv_body.push(0x55); atv_body.push(0x04); atv_body.push(0x03)
    append_list(atv_body, cn_tlv)
    var atv_seq = List<int>.new(); wrap_tlv(0x30, atv_body, atv_seq)
    var rdn_set = List<int>.new(); wrap_tlv(0x31, atv_seq, rdn_set)
    var name_seq = List<int>.new(); wrap_tlv(0x30, rdn_set, name_seq)

    var nb_b = List<int>.new(); push_ascii(nb_b, "250101000000Z")
    var na_b = List<int>.new(); push_ascii(na_b, "350101000000Z")
    var nb_t = List<int>.new(); wrap_tlv(0x17, nb_b, nb_t)
    var na_t = List<int>.new(); wrap_tlv(0x17, na_b, na_t)
    var val_body = List<int>.new(); append_list(val_body, nb_t); append_list(val_body, na_t)
    var val_seq = List<int>.new(); wrap_tlv(0x30, val_body, val_seq)

    var pk_bs_body = List<int>.new(); pk_bs_body.push(0); append_list(pk_bs_body, pk)
    var pk_bs = List<int>.new(); wrap_tlv(0x03, pk_bs_body, pk_bs)
    var spki_body = List<int>.new(); append_list(spki_body, alg_seq); append_list(spki_body, pk_bs)
    var spki_seq = List<int>.new(); wrap_tlv(0x30, spki_body, spki_seq)

    var tbs_body = List<int>.new()
    tbs_body.push(0xa0); tbs_body.push(3); tbs_body.push(0x02); tbs_body.push(1); tbs_body.push(2)
    tbs_body.push(0x02); tbs_body.push(1); tbs_body.push(7)
    append_list(tbs_body, alg_seq)
    append_list(tbs_body, name_seq)
    append_list(tbs_body, val_seq)
    append_list(tbs_body, name_seq)
    append_list(tbs_body, spki_seq)

    var tbs_seq = List<int>.new()
    wrap_tlv(0x30, tbs_body, tbs_seq)

    var sig_bs_body = List<int>.new(); sig_bs_body.push(0); append_list(sig_bs_body, sig)
    var sig_bs = List<int>.new(); wrap_tlv(0x03, sig_bs_body, sig_bs)
    var cert_body = List<int>.new()
    append_list(cert_body, tbs_seq)
    append_list(cert_body, alg_seq)
    append_list(cert_body, sig_bs)
    var cert_der = List<int>.new()
    wrap_tlv(0x30, cert_body, cert_der)

    if (x509_verify_ed25519_self_signed(cert_der) != 0) { return 7 }
    cert_der.set(cert_der.len() - 1, 255)
    if (x509_verify_ed25519_self_signed(cert_der) != X509_ERR_VERIFY_FAILED()) { return 8 }
    cert_der.set(cert_der.len() - 1, 0)
    cert_der.set(10, 99)
    if (x509_verify_ed25519_self_signed(cert_der) != X509_ERR_VERIFY_FAILED()) { return 9 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v04b_x509_verify",
        src,
        &["bytes", "conv", "digest", "crypto", "cryptox", "ecc", "x509"],
        100,
    );
}
