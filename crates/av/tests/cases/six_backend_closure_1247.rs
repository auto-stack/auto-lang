//! PLAN-1247 T-04 & T-05: Six-Backend Closure (`AV`, `AC PE`, `A2R`, `A2PY`)
//! - V-01: `std.specs` across AV, AC bare-metal PE (<= 512 KiB, zero OS DLLs), A2R, and A2PY,
//!         plus all 7 generic `spec` contracts on `CompileLane::Instances` + negative controls.
//! - V-02: Wave 5 pure-Auto modules on AV, A2R, and A2PY.
//! - V-03: Wave 6 pure-Auto modules on AV, A2R, and A2PY.
//! - V-04: Wave 7 pure-Auto modules on AV, A2R, and A2PY.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{execute, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value, AV_DATA_PROFILE};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::{abc_verify, decode_abc, encode_abc};
use ace_core::source::cst::{FrontBudget, INSTANCES_CAPABILITY};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use ace_source_query::{compile_record_product, CompileLane, SourceQuerySession};
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/six_backend_closure_1247/{tag}-{}", std::process::id()));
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

fn verify_av(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 200_000_000,
        max_slot_bytes: 32 << 20,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV: {av_out:?}"
    );
}

fn verify_ac_pe(tag: &str, src: &str, keep_ids: &[&str], expected: i32) -> usize {
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &store, tag, 1247)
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
    pe_bytes.len()
}

fn verify_a2r(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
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
        if let Some(par) = path.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(&path, c).unwrap();
    }
    let exe = bdir.join(format!("{tag}.exe"));
    let mut compiler = std::process::Command::new("rustc");
    compiler
        .arg("--edition")
        .arg("2021")
        .arg(bdir.join("main.rs"))
        .arg("-o")
        .arg(&exe);
    let comp = ace_core::link::run_contained_output(&mut compiler).expect("rustc");
    assert!(
        comp.status.success(),
        "{tag} rustc failed: {}",
        String::from_utf8_lossy(&comp.stderr)
    );
    let run = std::process::Command::new(&exe).output().expect("run a2r");
    let _ = std::fs::remove_dir_all(&a2r_store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(run.status.success(), "{tag} a2r exec failed");
    let stdout = String::from_utf8_lossy(&run.stdout);
    let needle = format!("value:{expected}");
    assert!(
        stdout.contains(&needle),
        "{tag} a2r expected {needle}, got {stdout:?}"
    );
}

fn verify_a2py(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let a2py_prod = compile_pure(AssemblyBackend::A2Py, src, keep_ids);
    let store = scratch(&format!("{tag}_a2py_store"));
    let py = PackageA2xTarget::cold_aggregates(
        &store,
        tag,
        "app",
        32 << 20,
        PythonTargetProvider,
        &a2py_prod,
    )
    .expect("A2Py cold");
    let py_dir = scratch(&format!("{tag}_a2py_build"));
    for (path, content) in &py.current.files {
        let p = py_dir.join(path);
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, content).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool =
        ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&py_dir);
    assert_eq!(
        run.exit_code,
        Some(0),
        "{tag} python stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let suffix = stdout
        .rsplit("value:")
        .next()
        .unwrap_or_else(|| panic!("{tag} missing value: in python stdout {stdout:?}"));
    let got = suffix
        .trim()
        .parse::<i32>()
        .unwrap_or_else(|e| panic!("{tag} bad value {suffix:?} in stdout {stdout:?}: {e}"));
    assert_eq!(got, expected, "{tag} a2py value mismatch");
}

fn verify_av_a2r_a2py(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let t0 = Instant::now();
    verify_av(tag, src, keep_ids, expected);
    verify_a2r(tag, src, keep_ids, expected);
    verify_a2py(tag, src, keep_ids, expected);
    eprintln!(
        "[six_backend_closure_1247] {tag} AV+A2R+A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn compile_instances(src: &str) -> Result<ace_source_query::ProductCompile, Vec<String>> {
    let mut session = SourceQuerySession::new("p1247", "specs_instances.at");
    compile_record_product(
        src,
        "specs_instances.at",
        &[INSTANCES_CAPABILITY.to_string()],
        "p1247",
        "specs_instances.at",
        &mut session,
    )
    .map_err(|ds| {
        ds.into_iter()
            .map(|d| format!("{} @{}-{}: {}", d.code, d.span.start, d.span.end, d.message))
            .collect()
    })
}

#[test]
fn closure_1247_v01_std_specs_four_ends_and_generic_instances() {
    let t0 = Instant::now();
    // Part A: std.specs package module across AV, AC PE, A2R, A2PY
    let pkg_src = r#"use std.specs.SPEC_CONTRACT_VERSION
use std.specs.SPEC_SEEK_SET
use std.specs.SPEC_SEEK_CUR
use std.specs.SPEC_SEEK_END
use std.specs.mem_reader_new
use std.specs.mem_reader_len
use std.specs.mem_reader_pos
use std.specs.mem_reader_remaining
use std.specs.mem_reader_peek
use std.specs.mem_reader_read_byte
use std.specs.mem_reader_seek
use std.specs.mem_reader_read_n
use std.specs.mem_writer_new
use std.specs.mem_writer_write_byte
use std.specs.mem_writer_write_bytes
use std.specs.mem_writer_len
use std.specs.mem_writer_byte_at
use std.specs.mem_writer_clear
use std.specs.stream_copy_mem
use std.specs.int_seq_new
use std.specs.int_seq_len
use std.specs.int_seq_is_empty
use std.specs.int_seq_push
use std.specs.int_seq_get
use std.specs.int_seq_clear
use std.specs.kv_box_new
use std.specs.kv_box_len
use std.specs.kv_box_has
use std.specs.kv_box_get
use std.specs.kv_box_set
use std.specs.kv_box_remove

fn main() int {
    if SPEC_CONTRACT_VERSION() != 1 { return -1 }
    var data = List<int>.new()
    data.push(10); data.push(20); data.push(30); data.push(40)
    var r = mem_reader_new(data)
    if mem_reader_len(r) != 4 || mem_reader_remaining(r) != 4 { return -2 }
    if mem_reader_peek(r) != 10 { return -3 }
    if mem_reader_read_byte(r) != 10 || mem_reader_pos(r) != 1 { return -4 }
    if mem_reader_seek(r, -2, SPEC_SEEK_END()) != 2 { return -5 }
    if mem_reader_seek(r, 1, SPEC_SEEK_CUR()) != 3 { return -6 }
    if mem_reader_seek(r, 1, SPEC_SEEK_SET()) != 1 { return -7 }

    var w = mem_writer_new()
    if stream_copy_mem(r, w, 2) != 2 { return -8 }
    if mem_writer_len(w) != 2 || mem_writer_byte_at(w, 0) != 20 || mem_writer_byte_at(w, 1) != 30 { return -9 }
    mem_writer_write_byte(w, 99)
    var extra = List<int>.new()
    extra.push(77)
    mem_writer_write_bytes(w, extra)
    if mem_writer_len(w) != 4 || mem_writer_byte_at(w, 3) != 77 { return -10 }
    mem_writer_clear(w)
    if mem_writer_len(w) != 0 { return -11 }

    var tmp = List<int>.new()
    if mem_reader_read_n(r, 5, tmp) != 1 || tmp.get(0) != 40 { return -12 }

    var seq = int_seq_new()
    if !int_seq_is_empty(seq) { return -13 }
    int_seq_push(seq, 12)
    int_seq_push(seq, 47)
    if int_seq_len(seq) != 2 || int_seq_get(seq, 1) != 47 { return -14 }
    int_seq_clear(seq)
    if !int_seq_is_empty(seq) { return -15 }

    var kv = kv_box_new()
    kv_box_set(kv, "alpha", 100)
    kv_box_set(kv, "beta", 200)
    kv_box_set(kv, "alpha", 1200)
    if kv_box_len(kv) != 2 || !kv_box_has(kv, "beta") { return -16 }
    if kv_box_get(kv, "alpha", -1) != 1200 || kv_box_get(kv, "missing", -9) != -9 { return -17 }
    if !kv_box_remove(kv, "beta") || kv_box_has(kv, "beta") || kv_box_len(kv) != 1 { return -18 }

    return kv_box_get(kv, "alpha", 0) + 47
}
"#;
    let keep = &["specs", "bytes", "conv"];
    verify_av("v01_std_specs", pkg_src, keep, 1247);
    let pe_bytes = verify_ac_pe("v01_std_specs", pkg_src, keep, 1247);
    verify_a2r("v01_std_specs", pkg_src, keep, 1247);
    verify_a2py("v01_std_specs", pkg_src, keep, 1247);

    // Part B: 7 generic `spec` contracts on CompileLane::Instances + negative controls
    let inst_src = r#"spec ByteReader { fn read_byte() int }
spec ByteWriter { fn write_byte(b int) int }
spec ByteSeek { fn seek(pos int) int }
spec ByteStream { fn stream_step(n int) int }
spec Container { fn count() int }
spec KeyValue { fn get_val(k int) int }
spec StorageBackend { fn put_entry(slot int) int }

type MemAdapter as ByteReader, ByteWriter, ByteSeek, ByteStream, Container, KeyValue, StorageBackend {
    base int
    fn read_byte() int { return .base + 1 }
    fn write_byte(b int) int { return .base + b }
    fn seek(pos int) int { return pos + 2 }
    fn stream_step(n int) int { return .base + n }
    fn count() int { return .base }
    fn get_val(k int) int { return .base + k }
    fn put_entry(slot int) int { return .base + slot }
}

fn use_reader<T has ByteReader>(r T) int { return r.read_byte() }
fn use_writer<T has ByteWriter>(w T, b int) int { return w.write_byte(b) }
fn use_seek<T has ByteSeek>(s T, pos int) int { return s.seek(pos) }
fn use_stream<T has ByteStream>(st T, n int) int { return st.stream_step(n) }
fn use_container<T has Container>(c T) int { return c.count() }
fn use_kv<T has KeyValue>(kv T, k int) int { return kv.get_val(k) }
fn use_storage<T has StorageBackend>(sb T, slot int) int { return sb.put_entry(slot) }

fn main() int {
    let a MemAdapter = MemAdapter { base: 10 }
    return use_reader(a) + use_writer(a, 5) + use_seek(a, 3) + use_stream(a, 4) + use_container(a) + use_kv(a, 6) + use_storage(a, 7)
}"#;
    let p = compile_instances(inst_src).unwrap_or_else(|ds| panic!("instances compile: {ds:#?}"));
    assert_eq!(p.lane, CompileLane::Instances);
    let mir = ace_lowering::lower_checked_data(&p.compiled.checked, "d_main", 1247)
        .expect("lower instances");
    assert_eq!(mir.profile, AV_DATA_PROFILE);
    ace_av_core::verify_mir(&mir).expect("verify instances mir");
    let wire = encode_abc(&mir).expect("encode abc").to_flat();
    let loaded = abc_verify::verify_abc(decode_abc(&wire).unwrap(), &mir.owner).expect("admit abc");
    let (out, _) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
    // 11 + 15 + 5 + 14 + 10 + 16 + 17 = 88
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(88), .. }),
        "7 generic specs expected 88, got {out:?}"
    );

    // Negative control 1: unbound type
    let neg1 = compile_instances(
        r#"spec ByteReader { fn read_byte() int }
type Plain { x int }
fn use_reader<T has ByteReader>(r T) int { return r.read_byte() }
fn main() int { let p Plain = Plain { x: 1 }; return use_reader(p) }"#,
    )
    .err()
    .expect("unbound type must be rejected");
    assert!(
        neg1.iter().any(|d| d.contains("source.instances-bound") && d.contains("ByteReader")),
        "expected source.instances-bound, got {neg1:#?}"
    );

    // Negative control 2: missing required method
    let neg2 = compile_instances(
        r#"spec ByteReader { fn read_byte() int }
type Incomplete as ByteReader { x int }
fn use_reader<T has ByteReader>(r T) int { return r.read_byte() }
fn main() int { let i Incomplete = Incomplete { x: 1 }; return use_reader(i) }"#,
    )
    .err()
    .expect("missing method must be rejected");
    assert!(
        neg2.iter().any(|d| d.contains("read_byte")),
        "expected diagnostic naming read_byte, got {neg2:#?}"
    );

    eprintln!(
        "[six_backend_closure_1247] V-01 std.specs + 7 generic specs PASS pe_bytes={pe_bytes} elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn closure_1247_v02_wave5_a2r_and_a2py() {
    let src = r#"use std.collections_ext.heap_new_min
use std.collections_ext.heap_push
use std.collections_ext.heap_peek
use std.iter.seq_range
use std.iter.seq_take
use std.bits.bit_or16
use std.bits.popcount16
use std.mathx.round_f
use std.fmt.format_hex_u16
use std.prng.prng_new
use std.prng.prng_next_range
use std.error.err_chain_new
use std.error.err_root
use std.error.err_count
use std.error.ERR_KIND_IO
use std.testing.suite_new
use std.testing.assert_eq_i32
use std.testing.suite_is_ok

fn main() int {
    var h = heap_new_min()
    heap_push(h, 30); heap_push(h, 10); heap_push(h, 20)
    var out = List<int>.new()
    if heap_peek(h, out) != 0 || out.get(0) != 10 { return -1 }

    let seq = seq_take(seq_range(1, 10, 2), 3)
    if seq.len() != 3 || seq.get(2) != 5 { return -2 }

    if bit_or16(12, 3) != 15 || popcount16(15) != 4 { return -3 }
    if round_f(2.6d) != 3.0d { return -4 }
    if format_hex_u16(255, true) != "FF" { return -5 }

    var rng = prng_new(1, 2)
    let rv = prng_next_range(rng, 0, 100)
    if rv < 0 || rv >= 100 { return -6 }

    var ec = err_chain_new()
    err_root(ec, ERR_KIND_IO(), 8, "io", "boom")
    if err_count(ec) != 1 { return -7 }

    var st = suite_new("w5")
    if !assert_eq_i32(st, "ok", 42, 42) || !suite_is_ok(st) { return -8 }
    return 1247
}
"#;
    let keep = &[
        "collections_ext",
        "iter",
        "algo",
        "bits",
        "math",
        "mathx",
        "fmt",
        "prng",
        "error",
        "testing",
        "text",
        "bytes",
        "conv",
        "char",
        "list",
        "hash",
    ];
    verify_av_a2r_a2py("v02_wave5", src, keep, 1247);
}

#[test]
fn closure_1247_v03_wave6_a2r_and_a2py() {
    let src = r#"use std.netaddr.ipv4_parse
use std.netaddr.ipv4_is_loopback
use std.wsframe.ws_encode_frame
use std.wsframe.ws_decode_frame
use std.wsframe.WS_OP_TEXT
use std.httprouter.router_new
use std.httprouter.router_add
use std.httprouter.router_match
use std.tz.tz_fixed
use std.tz.tz_offset_at_utc

fn main() int {
    var ip = List<int>.new()
    if ipv4_parse("127.0.0.1", ip) != 0 || !ipv4_is_loopback(ip, 0) { return -1 }

    var payload = List<int>.new()
    payload.push(65); payload.push(66)
    var mask = List<int>.new()
    mask.push(0); mask.push(0); mask.push(0); mask.push(0)
    var frame = List<int>.new()
    if ws_encode_frame(true, WS_OP_TEXT(), false, mask, payload, frame) < 0 { return -2 }
    var meta = List<int>.new()
    var decoded = List<int>.new()
    if ws_decode_frame(frame, 0, meta, decoded) < 0 || decoded.len() != 2 || decoded.get(0) != 65 { return -3 }

    var rt = router_new()
    router_add(rt, "GET", "/users/:id", "get_user")
    var params = List<Str>.new()
    let h = router_match(rt, "GET", "/users/42", params)
    if h != "get_user" { return -4 }

    var rule = List<int>.new()
    tz_fixed(28800, rule)
    if tz_offset_at_utc(rule, 2026, 6, 1, 0, 0, 0) != 28800 { return -5 }
    return 1247
}
"#;
    let keep = &[
        "netaddr",
        "wsframe",
        "httprouter",
        "tz",
        "digest",
        "datetime",
        "text",
        "bytes",
        "conv",
        "char",
        "list",
    ];
    verify_av_a2r_a2py("v03_wave6", src, keep, 1247);
}

#[test]
fn closure_1247_v04_wave7_a2r_and_a2py() {
    let src = r#"use std.cryptox.blake3_hash
use std.kdf.pbkdf2_sha256_bytes
use std.ecc.x25519_public_key
use std.x509.der_read_tlv
use std.tar.tar_writer_new
use std.tar.tar_writer_add_file
use std.tar.tar_writer_finish
use std.tar.tar_open
use std.tar.tar_entry_count
use std.zipwrite.zipw_new
use std.zipwrite.zipw_add_stored
use std.zipwrite.zipw_finish
use std.binenc.base64url_encode
use std.binenc.base64url_decode
use std.jsonwriter.jw_new
use std.jsonwriter.jw_begin_obj
use std.jsonwriter.jw_key
use std.jsonwriter.jw_int
use std.jsonwriter.jw_end_obj
use std.jsonwriter.jw_finish
use std.db.db_open_mem
use std.db.db_exec
use std.db.db_params_new

fn main() int {
    var msg = List<int>.new()
    msg.push(97); msg.push(98); msg.push(99)
    var b3 = List<int>.new()
    if blake3_hash(msg, b3) != 0 || b3.len() != 32 { return -1 }

    var salt = List<int>.new()
    salt.push(115)
    var dk = List<int>.new()
    if pbkdf2_sha256_bytes(msg, salt, 1, 16, dk) != 0 || dk.len() != 16 { return -2 }

    var sk = List<int>.new()
    var i = 0
    for (i < 32) { sk.push(i + 1); i = i + 1 }
    var pk = List<int>.new()
    if x25519_public_key(sk, pk) != 0 || pk.len() != 32 { return -3 }

    var der = List<int>.new()
    der.push(4); der.push(2); der.push(10); der.push(20)
    var hdr = List<int>.new()
    if der_read_tlv(der, 0, hdr) != 0 || hdr.get(0) != 4 || hdr.get(2) != 2 { return -4 }

    var tw = tar_writer_new()
    tar_writer_add_file(tw, "a.txt", msg, 420)
    var tar_bytes = List<int>.new()
    tar_writer_finish(tw, tar_bytes)
    var tr = tar_open(tar_bytes)
    if tar_entry_count(tr) != 1 { return -5 }

    var zw = zipw_new()
    zipw_add_stored(zw, "a.txt", msg)
    var zip_bytes = List<int>.new()
    zipw_finish(zw, zip_bytes)
    if zip_bytes.len() < 30 { return -6 }

    let b64 = base64url_encode(msg, false)
    var dec = List<int>.new()
    if base64url_decode(b64, dec) != 0 || dec.len() != 3 { return -7 }

    var jw = jw_new()
    jw_begin_obj(jw); jw_key(jw, "v"); jw_int(jw, 1); jw_end_obj(jw)
    if jw_finish(jw) != "{\"v\":1}" { return -8 }

    var db = db_open_mem()
    var p = db_params_new()
    if db_exec(db, "CREATE TABLE t (id INT PRIMARY KEY)", p) < 0 { return -9 }
    if db_exec(db, "INSERT INTO t VALUES (1247)", p) != 1 { return -10 }
    return 1247
}
"#;
    let keep = &[
        "cryptox",
        "kdf",
        "ecc",
        "x509",
        "tar",
        "zipwrite",
        "binenc",
        "jsonwriter",
        "db",
        "crypto",
        "digest",
        "gzip",
        "archive",
        "memstorage",
        "streamio",
        "digest_io",
        "collections",
        "algo",
        "math",
        "hash",
        "text",
        "bytes",
        "conv",
        "char",
        "list",
    ];
    verify_av_a2r_a2py("v04_wave7", src, keep, 1247);
}
