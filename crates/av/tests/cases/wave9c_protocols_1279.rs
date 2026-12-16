//! PLAN-1279 (Wave 9-C): Six-backend conformance for `std.protobuf`, `std.hpack`,
//! `std.http2`, `std.lz4`, `std.zstd`, `std.jwt`, and `std.totp`
//! (AV / AC bare-metal PE <= 512 KiB zero OS DLLs / A2R / A2PY / A2C / A2TS).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_a2x_ts::{JavaScriptTargetProvider, TypeScriptTargetProvider};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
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
use std::process::Command;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn find_node() -> String {
    if let Ok(p) = std::env::var("A2TS_NODE") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["node", "node.exe"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: node not found");
}

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wave9c_1279")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

#[test]
fn parity_reuses_only_admitted_semantics_and_preserves_target_bytes() {
    let product = compile_pure(AssemblyBackend::Av, "fn main() int { return 42 }", &[]);
    let shared = scratch("shared_semantics");
    let fresh = scratch("fresh_semantics");
    let rust = PackageA2xTarget::cold_parity(
        &shared,
        "checks",
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &product,
    )
    .unwrap();
    assert_eq!(rust.stats().store_hit_semantic, 0);
    drop(rust);
    let build = |path: &std::path::Path| {
        PackageA2xTarget::cold_parity(
            path,
            "checks",
            "app",
            32 << 20,
            CTargetProvider::v1(),
            &product,
        )
    };
    let actual = build(&shared).unwrap();
    let expected = PackageA2xTarget::cold_aggregates(
        &fresh,
        "checks",
        "app",
        32 << 20,
        CTargetProvider::v1(),
        &product,
    )
    .unwrap();
    assert!(actual.stats().store_hit_semantic > 0);
    assert_eq!(actual.stats().store_hit_fragment, 0);
    assert_eq!(
        actual.stats().fragments_produced,
        expected.stats().fragments_produced
    );
    assert_eq!(actual.current.files, expected.current.files);
    assert_eq!(actual.current.manifest, expected.current.manifest);
    drop((actual, expected));
    assert!(matches!(build(&shared), Err(message) if message.contains("reused target fragments")));
    std::fs::remove_dir_all(shared).unwrap();
    std::fs::remove_dir_all(fresh).unwrap();
}

fn verify_all_six_backends(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let mut timing = crate::CaseTiming::new(tag, "av.1279");
    let stores = crate::ParityStores::new(tag, scratch);
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    timing.mark("front.av");
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    timing.mark("av.cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(120),
        ..ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    drop(av_tgt);
    timing.mark("av.run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );

    // 2. AC bare-metal PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    timing.mark("front.ac");
    let ac_store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1279)
        .expect("ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    timing.mark("ac.build");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let ac_run = Command::new(&linked.exe_path).output().unwrap();
    assert_eq!(ac_run.status.code(), Some(expected), "{tag} AC PE exit");
    assert!(
        pe_bytes.len() <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE {} > {}",
        pe_bytes.len(),
        MAX_BARE_METAL_PE_BYTES
    );
    eprintln!("[wave9c_protocols_1279] {tag} AC PE_BYTES={}", pe_bytes.len());
    let _ = std::fs::remove_dir_all(&ac_store);
    timing.mark("ac.audit-run");

    // 3. A2R
    let r_store = stores.path(&format!("{tag}_a2r_store"));
    let r_tgt = PackageA2xTarget::cold_parity(
        &r_store,
        tag,
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2r");
    let r_dir = scratch(&format!("{tag}_a2r_build"));
    for (p, b) in &r_tgt.current.files {
        let fp = r_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let r_exe = r_dir.join("app.exe");
    timing.mark("emit.rust");
    let mut compiler = Command::new("rustc");
    compiler
        .args(["--edition", "2021", "main.rs", "-o"])
        .arg(&r_exe)
        .current_dir(&r_dir);
    let rc = ace_core::link::run_contained_output(&mut compiler).unwrap();
    timing.mark("rustc");
    assert!(rc.status.success(), "rustc: {}", String::from_utf8_lossy(&rc.stderr));
    let r_out = Command::new(&r_exe).current_dir(&r_dir).output().unwrap();
    assert!(r_out.status.success());
    let r_stdout = String::from_utf8_lossy(&r_out.stdout);
    assert!(r_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2R: {r_stdout:?}");
    drop(r_tgt);
    stores.release(&r_store);
    let _ = std::fs::remove_dir_all(&r_dir);
    timing.mark("run.rust");

    // 4. A2PY
    let py_store = stores.path(&format!("{tag}_a2py_store"));
    let py_tgt = PackageA2xTarget::cold_parity(
        &py_store,
        tag,
        "app",
        32 << 20,
        PythonTargetProvider,
        &av_prod,
    )
    .expect("a2py");
    let py_dir = scratch(&format!("{tag}_a2py_build"));
    for (p, b) in &py_tgt.current.files {
        let fp = py_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    timing.mark("emit.py");
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool =
        ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
    let py_run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).unwrap();
    assert_eq!(py_run.exit_code, Some(0), "python: {}", String::from_utf8_lossy(&py_run.stderr));
    let py_stdout = String::from_utf8_lossy(&py_run.stdout);
    assert!(py_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2PY: {py_stdout:?}");
    drop(py_tgt);
    stores.release(&py_store);
    let _ = std::fs::remove_dir_all(&py_dir);
    timing.mark("run.py");

    // 5. A2C
    let c_store = stores.path(&format!("{tag}_a2c_store"));
    let c_tgt = PackageA2xTarget::cold_parity(
        &c_store,
        tag,
        "app",
        32 << 20,
        CTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2c");
    let c_dir = scratch(&format!("{tag}_a2c_build"));
    for (p, b) in &c_tgt.current.files {
        std::fs::write(c_dir.join(p), b).unwrap();
    }
    std::fs::write(c_dir.join("manifest.json"), &c_tgt.current.manifest).unwrap();
    let c_exe = c_dir.join("app_c.exe");
    timing.mark("emit.c");
    ace_a2x_worker::crun::stdlib_probe::compile(&c_dir, &c_exe).expect("a2c cl");
    timing.mark("cl");
    let c_out = Command::new(&c_exe).current_dir(&c_dir).output().unwrap();
    assert!(
        c_out.status.success(),
        "{tag} A2C exit={:?} stdout={:?} stderr={:?}",
        c_out.status.code(),
        String::from_utf8_lossy(&c_out.stdout),
        String::from_utf8_lossy(&c_out.stderr)
    );
    let c_stdout = String::from_utf8_lossy(&c_out.stdout);
    assert!(c_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2C: {c_stdout:?}");
    drop(c_tgt);
    stores.release(&c_store);
    let _ = std::fs::remove_dir_all(&c_dir);
    timing.mark("run.c");

    // 6. A2TS
    let ts_store = stores.path(&format!("{tag}_ts_store"));
    let ts_tgt = PackageA2xTarget::cold_parity(
        &ts_store,
        tag,
        "app",
        32 << 20,
        TypeScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts ts");
    assert!(ts_tgt.current.files.iter().any(|(p, _)| p == "a2x_main.ts"));
    drop(ts_tgt);
    stores.release(&ts_store);
    timing.mark("emit.ts");

    let js_store = stores.path(&format!("{tag}_js_store"));
    let js_tgt = PackageA2xTarget::cold_parity(
        &js_store,
        tag,
        "app",
        32 << 20,
        JavaScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts js");
    let js_dir = scratch(&format!("{tag}_js_build"));
    timing.mark("emit.js");
    for (p, b) in &js_tgt.current.files {
        std::fs::write(js_dir.join(p), b).unwrap();
    }
    let js_out = Command::new(find_node())
        .arg("a2x_main.mjs")
        .current_dir(&js_dir)
        .output()
        .unwrap();
    assert!(js_out.status.success(), "node: {}", String::from_utf8_lossy(&js_out.stderr));
    let js_stdout = String::from_utf8_lossy(&js_out.stdout);
    assert!(js_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2TS: {js_stdout:?}");
    drop(js_tgt);
    stores.release(&js_store);
    let _ = std::fs::remove_dir_all(&js_dir);
    timing.mark("run.js");
}

#[test]
fn wave9c_1279_protobuf_six_backends() {
    let pb_src = r#"
use std.protobuf.pb_enc_varint_field
use std.protobuf.pb_enc_sint_field
use std.protobuf.pb_enc_str_field
use std.protobuf.pb_parse_fields
use std.protobuf.pb_dec_varint
use std.protobuf.pb_zigzag_dec
use std.protobuf.pb_decode_str
use std.protobuf.PB_WIRE_VARINT
use std.protobuf.PB_WIRE_LEN

fn main() int {
    var buf = List<int>.new()
    pb_enc_varint_field(buf, 1, 150i64)
    pb_enc_sint_field(buf, 2, -42)
    pb_enc_str_field(buf, 3, "ace")
    var fnums = List<int>.new()
    var wts = List<int>.new()
    var offs = List<int>.new()
    var lens = List<int>.new()
    if (pb_parse_fields(buf, fnums, wts, offs, lens) != 0 || fnums.len() != 3) { return 1 }
    if (fnums.get(0) != 1 || wts.get(0) != PB_WIRE_VARINT()) { return 2 }
    var dv = List<i64>.new()
    var dn = List<int>.new()
    pb_dec_varint(buf, offs.get(0), dv, dn)
    if (dv.get(0) != 150i64) { return 3 }
    pb_dec_varint(buf, offs.get(1), dv, dn)
    if (pb_zigzag_dec(dv.get(0).to(i32)) != -42) { return 4 }
    if (wts.get(2) != PB_WIRE_LEN() || pb_decode_str(buf, offs.get(2), lens.get(2)) != "ace") { return 5 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_protobuf",
        pb_src,
        &["option", "bytes", "bits", "protobuf"],
        1279,
    );
}

#[test]
fn wave9c_1279_http2_hpack_six_backends() {
    let h2_src = r#"
use std.hpack.hpack_tbl_add
use std.hpack.hpack_tbl_count
use std.hpack.hpack_tbl_name
use std.hpack.hpack_tbl_val
use std.hpack.hpack_encode_headers
use std.hpack.hpack_decode_headers
use std.http2.H2_CLIENT_PREFACE
use std.http2.h2_build_settings
use std.http2.h2_build_ping
use std.http2.h2_decode_frame
use std.http2.h2_stream_next_state
use std.http2.H2_FRAME_SETTINGS
use std.http2.H2_FRAME_PING
use std.http2.H2_STATE_IDLE
use std.http2.H2_STATE_OPEN
use std.http2.H2_STATE_HALF_CLOSED_LOCAL
use std.http2.H2_STATE_CLOSED
use std.http2.H2_EV_SEND_HEADERS
use std.http2.H2_EV_SEND_END_STREAM
use std.http2.H2_EV_RECV_END_STREAM

fn main() int {
    if (H2_CLIENT_PREFACE().len() != 24) { return 1 }
    var hdrs = List<int>.new()
    hpack_tbl_add(hdrs, ":method", "GET")
    hpack_tbl_add(hdrs, "x-ace", "wave9c")
    var encoded = List<int>.new()
    if (hpack_encode_headers(hdrs, encoded) != 0) { return 2 }
    var dyn = List<int>.new()
    var out_hdrs = List<int>.new()
    if (hpack_decode_headers(encoded, dyn, out_hdrs) != 0 || hpack_tbl_count(out_hdrs) != 2) { return 3 }
    if (hpack_tbl_name(out_hdrs, 0) != ":method" || hpack_tbl_val(out_hdrs, 0) != "GET") { return 4 }
    if (hpack_tbl_name(out_hdrs, 1) != "x-ace" || hpack_tbl_val(out_hdrs, 1) != "wave9c") { return 5 }

    var ids = List<int>.new()
    var vals = List<int>.new()
    ids.push(3)
    vals.push(100)
    var fbuf = List<int>.new()
    if (h2_build_settings(ids, vals, false, fbuf) != 0) { return 6 }
    var hdr = List<int>.new()
    var pay = List<int>.new()
    if (h2_decode_frame(fbuf, 0, hdr, pay) != 0 || hdr.get(0) != H2_FRAME_SETTINGS() || hdr.get(3) != 6) {
        return 7
    }
    var opq = List<int>.new()
    var pi = 0
    for (pi < 8) {
        opq.push(pi + 1)
        pi = pi + 1
    }
    var pbuf = List<int>.new()
    if (h2_build_ping(opq, true, pbuf) != 0 || h2_decode_frame(pbuf, 0, hdr, pay) != 0 || hdr.get(0) != H2_FRAME_PING()) {
        return 8
    }
    let st1 = h2_stream_next_state(H2_STATE_IDLE(), H2_EV_SEND_HEADERS())
    let st2 = h2_stream_next_state(st1, H2_EV_SEND_END_STREAM())
    let st3 = h2_stream_next_state(st2, H2_EV_RECV_END_STREAM())
    if (st1 != H2_STATE_OPEN() || st2 != H2_STATE_HALF_CLOSED_LOCAL() || st3 != H2_STATE_CLOSED()) { return 9 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_http2_hpack",
        h2_src,
        &["option", "bytes", "bits", "hpack", "http2"],
        1279,
    );
}

#[test]
fn wave9c_1279_lz4_zstd_six_backends() {
    let comp_src = r#"
use std.lz4.lz4_compress_frame
use std.lz4.lz4_decompress_frame
use std.zstd.zstd_compress_frame
use std.zstd.zstd_decompress_frame
use std.zstd.zstd_is_valid_frame
use std.zstd.ZSTD_ERR_CORRUPT

fn main() int {
    var raw = List<int>.new()
    var i = 0
    for (i < 48) {
        raw.push(65 + (i % 4))
        i = i + 1
    }
    var lz_c = List<int>.new()
    var lz_d = List<int>.new()
    if (lz4_compress_frame(raw, lz_c) != 0 || lz4_decompress_frame(lz_c, 256, lz_d) != 0 || lz_d.len() != 48) {
        return 1
    }
    i = 0
    for (i < 48) {
        if (lz_d.get(i) != raw.get(i)) { return 2 }
        i = i + 1
    }

    var zs_c = List<int>.new()
    var zs_d = List<int>.new()
    if (zstd_compress_frame(raw, zs_c) != 0 || !zstd_is_valid_frame(zs_c)) { return 3 }
    if (zstd_decompress_frame(zs_c, 256, zs_d) != 0 || zs_d.len() != 48) { return 4 }

    var rle = List<int>.new()
    i = 0
    for (i < 32) {
        rle.push(90)
        i = i + 1
    }
    var rle_c = List<int>.new()
    var rle_d = List<int>.new()
    if (zstd_compress_frame(rle, rle_c) != 0 || rle_c.len() >= 20) { return 5 }
    if (zstd_decompress_frame(rle_c, 128, rle_d) != 0 || rle_d.len() != 32 || rle_d.get(15) != 90) { return 6 }

    var bad = List<int>.new()
    bad.push(1)
    bad.push(2)
    bad.push(3)
    bad.push(4)
    if (zstd_decompress_frame(bad, 64, rle_d) != ZSTD_ERR_CORRUPT()) { return 7 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_lz4_zstd",
        comp_src,
        &["bits", "lz4", "zstd"],
        1279,
    );
}

#[test]
fn wave9c_1279_jwt_hs256_six_backends() {
    let jwt_hs256_src = r#"
use std.jwt.jwt_sign_hs256
use std.jwt.jwt_verify_hs256
use std.jwt.jwt_decode_unverified
use std.jwt.jwt_check_exp
use std.jwt.JWT_ERR_SIG
use std.jwt.JWT_ERR_EXPIRED

fn main() int {
    var sec = List<int>.new()
    sec.push(115)
    sec.push(101)
    sec.push(99)
    sec.push(114)
    sec.push(101)
    sec.push(116)
    let tok = jwt_sign_hs256("{\"sub\":\"ace\",\"exp\":2000000000}", sec)
    var outp = List<Str>.new()
    if (jwt_verify_hs256(tok + "", sec, outp) != 0) { return 1 }
    let pay = outp.remove(0)
    if (jwt_check_exp(pay + "", 1700000000i64) != 0) { return 2 }
    if (jwt_check_exp(pay, 2000000001i64) != JWT_ERR_EXPIRED()) { return 3 }

    var parts = List<Str>.new()
    if (jwt_decode_unverified(tok + "", parts) != 0 || parts.len() != 3) { return 4 }

    var bad_sec = List<int>.new()
    bad_sec.push(99)
    if (jwt_verify_hs256(tok, bad_sec, outp) != JWT_ERR_SIG()) { return 5 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_jwt_hs256",
        jwt_hs256_src,
        &["bytes", "digest", "crypto", "cryptox", "ecc", "jwt"],
        1279,
    );
}

#[test]
fn wave9c_1279_jwt_eddsa_sign_six_backends() {
    let jwt_eddsa_sign_src = r#"
use std.jwt.jwt_sign_eddsa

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
    let etok = jwt_sign_eddsa("{\"role\":\"admin\"}", seed)
    if (etok != "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCJ9.eyJyb2xlIjoiYWRtaW4ifQ.q4fDFw3rG3aalc77fZooGZ72HVWlAA0ZiLW9zJUvM5Knn-Jm4M1ORrrQ_mOA_a9byPIQo9CxROzeNRkr95rLDg") {
        return 1
    }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_jwt_eddsa_sign",
        jwt_eddsa_sign_src,
        &["bytes", "digest", "crypto", "cryptox", "ecc", "jwt"],
        1279,
    );
}

#[test]
fn wave9c_1279_jwt_eddsa_verify_six_backends() {
    let jwt_eddsa_verify_src = r#"
use std.jwt.jwt_verify_eddsa
use std.jwt.JWT_ERR_SIG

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
    var pk = List<int>.new()
    hex_to_bytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", pk)
    var outp = List<Str>.new()
    let oracle = "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCJ9.eyJyb2xlIjoiYWRtaW4ifQ.q4fDFw3rG3aalc77fZooGZ72HVWlAA0ZiLW9zJUvM5Knn-Jm4M1ORrrQ_mOA_a9byPIQo9CxROzeNRkr95rLDg"
    if (jwt_verify_eddsa(oracle, pk, outp) != 0) { return 1 }
    if (outp.remove(0) != "{\"role\":\"admin\"}") { return 2 }
    let tampered = "eyJhbGciOiJFZERTQSIsInR5cCI6IkpXVCJ9.eyJyb2xlIjoiYWRtaW4ifQ.q4fDFw3rG3aalc77fZooGZ72HVWlAA0ZiLW9zJUvM5Knn-Jm4M1ORrrQ_mOA_a9byPIQo9CxROzeNRkr95rLDA"
    if (jwt_verify_eddsa(tampered, pk, outp) != JWT_ERR_SIG()) { return 3 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_jwt_eddsa_verify",
        jwt_eddsa_verify_src,
        &["bytes", "digest", "crypto", "cryptox", "ecc", "jwt"],
        1279,
    );
}

#[test]
fn wave9c_1279_totp_six_backends() {
    let totp_src = r#"
use std.totp.hotp_code
use std.totp.totp_code_sha1
use std.totp.totp_verify_window

fn main() int {
    // Official RFC 4226 / RFC 6238 test vectors for "12345678901234567890"
    var rfc_sec = List<int>.new()
    var ri = 0
    for (ri < 20) {
        rfc_sec.push(49 + (ri % 10))
        if (ri == 9) { rfc_sec.set(9, 48) }
        if (ri == 19) { rfc_sec.set(19, 48) }
        ri = ri + 1
    }
    if (hotp_code(rfc_sec, 0i64, 6) != "755224") { return 6 }
    if (hotp_code(rfc_sec, 1i64, 6) != "287082") { return 7 }
    if (totp_code_sha1(rfc_sec, 59i64, 30, 8) != "94287082") { return 8 }
    if (!totp_verify_window(rfc_sec, "94287082", 65i64, 30, 8, 1)) { return 9 }
    return 1279
}
"#;
    verify_all_six_backends(
        "wave9c_totp",
        totp_src,
        &["option", "bytes", "conv", "bits", "digest", "crypto", "totp"],
        1279,
    );
}
