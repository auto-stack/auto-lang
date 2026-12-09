//! PLAN-1232 T-05:
//! - V-01: `std.gzip` raw RFC 1951 `deflate_decompress_bytes` + chunked
//!   `GzipReader` (1B / 7B / 64B splits across FEXTRA/FNAME/FHCRC header,
//!   payload, and trailer + bomb/CRC/ISIZE/truncated/bad-magic negative controls)
//!   across AV and native AC PE.
//! - V-02: `std.archive` `gzip_stream_copy` (`BufReader`/`BufWriter`/`TeeReader`/
//!   `std.digest_io`) + pure-Auto ZIP reader (Method 0 Stored + Method 8 Deflated
//!   + `../evil` path traversal / encrypted / bomb / CRC negative controls) across
//!   AV and native AC PE.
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
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/decompress_1232/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_minimal(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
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

fn run_av_check(prod: &PackageProduct, tag: &str, expected: i32) {
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, prod).expect("av cold");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 60_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _) = target
        .run_platform_value_with(
            &limits,
            &ace_av_core::CancelFlag::default(),
            None,
            &[],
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
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1232)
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

const V01_GZIP_DEFLATE_SRC: &str = r#"
use std.bytes.decode_hex
use std.gzip.deflate_decompress_bytes
use std.gzip.gzip_reader_new
use std.gzip.gzip_reader_feed
use std.gzip.gzip_reader_finish
use std.gzip.gzip_reader_read
use std.gzip.gzip_reader_eof
use std.gzip.gzip_reader_total_out

fn hex_bytes(h Str) List<int> {
    let r = decode_hex(h)
    var out = List<int>.new()
    is r {
        Some(bs) -> { out = bs.move }
        None -> {}
    }
    return out
}

fn make_raw_deflate() List<int> {
    return hex_bytes("737476d5f5f57709f5710cd20d0e71f1f174d20d770c7335d60d0e097275f4f5f473d7757175f6f70d08720d0ed60d710d0ed1751cac5a141495945554d5d43534b5b47574f5f40d0c8d8c4d4ccdcc2d2cadac6d6cedec01")
}

fn make_gz_with_hdr() List<int> {
    return hex_bytes("1f8b080e0000000000ff0600415802004f4b746573742e62696e005e8d737476d5f5f57709f5710cd20d0e71f1f174d20d770c7335d60d0e097275f4f5f473d7757175f6f70d08720d0ed60d710d0ed1751cac5a141495945554d5d43534b5b47574f5f40d0c8d8c4d4ccdcc2d2cadac6d6cedec01eeac383aec000000")
}

fn main() int {
    // 1. Raw DEFLATE decompress (exact max_bytes=236 succeeds, 235 returns -2)
    let raw_def = make_raw_deflate()
    var plain1 = List<int>.new()
    if (deflate_decompress_bytes(raw_def, 236, plain1) != 0 || plain1.len() != 236) { return 1 }
    if (plain1.get(0) != 65 || plain1.get(235) != 63) { return 2 }
    var plain_bomb = List<int>.new()
    if (deflate_decompress_bytes(raw_def, 235, plain_bomb) != -2 || plain_bomb.len() != 0) { return 3 }

    // 2. Chunked GzipReader across 1B, 7B, and 64B splits with FEXTRA+FNAME+FHCRC
    let gz = make_gz_with_hdr()
    var gr = gzip_reader_new(512)
    var pos = 0
    var step = 1
    for (pos < gz.len()) {
        var n_take = step
        if (pos + n_take > gz.len()) { n_take = gz.len() - pos }
        if (gzip_reader_feed(gr, gz, pos, n_take) != n_take) { return 10 }
        pos = pos + n_take
        if (step == 1) { step = 7 }
        else {
            if (step == 7) { step = 64 }
            else { step = 1 }
        }
    }
    if (gzip_reader_finish(gr) != 0) { return 11 }
    if (gzip_reader_total_out(gr) != 236) { return 12 }

    var streamed = List<int>.new()
    for (!gzip_reader_eof(gr)) {
        let nr = gzip_reader_read(gr, streamed, 19)
        if (nr <= 0) { return 13 }
    }
    if (streamed.len() != 236) { return 14 }
    var i = 0
    for (i < 236) {
        if (streamed.get(i) != plain1.get(i)) { return 15 }
        i = i + 1
    }

    // 3. Negative controls: bad magic fail-fast, truncated, CRC tamper (-3), ISIZE tamper (-4)
    var bad_magic = List<int>.new()
    bad_magic.push(0)
    bad_magic.push(1)
    bad_magic.push(2)
    bad_magic.push(3)
    var gr_bad = gzip_reader_new(256)
    if (gzip_reader_feed(gr_bad, bad_magic, 0, 4) != -1) { return 20 }

    var gr_trunc = gzip_reader_new(256)
    if (gzip_reader_feed(gr_trunc, gz, 0, gz.len() - 5) != gz.len() - 5) { return 21 }
    if (gzip_reader_finish(gr_trunc) != -1) { return 22 }

    var gz_crc = make_gz_with_hdr()
    gz_crc.set(gz_crc.len() - 8, (gz_crc.get(gz_crc.len() - 8) + 1) % 256)
    var gr_crc = gzip_reader_new(512)
    let _f1 = gzip_reader_feed(gr_crc, gz_crc, 0, gz_crc.len())
    if (gzip_reader_finish(gr_crc) != -3) { return 23 }

    var gz_isize = make_gz_with_hdr()
    gz_isize.set(gz_isize.len() - 1, 1)
    var gr_isize = gzip_reader_new(512)
    let _f2 = gzip_reader_feed(gr_isize, gz_isize, 0, gz_isize.len())
    if (gzip_reader_finish(gr_isize) != -4) { return 24 }

    return 1232
}
"#;

const V02_STREAMIO_ZIP_SRC: &str = r#"
use std.bytes.decode_hex
use std.memstorage.fixed_new
use std.memstorage.fixed_write_slice
use std.memstorage.fixed_len
use std.memstorage.fixed_get_byte
use std.streamio.reader_new
use std.streamio.writer_new
use std.streamio.buf_reader_new
use std.streamio.buf_writer_new
use std.streamio.buf_writer_total_flushed
use std.archive.ZIP_ERR_OVER_LIMIT
use std.archive.ZIP_ERR_CRC_MISMATCH
use std.archive.ZIP_ERR_UNSUPPORTED
use std.archive.ZIP_ERR_UNSAFE_PATH
use std.archive.ZIP_METHOD_STORED
use std.archive.ZIP_METHOD_DEFLATED
use std.archive.gzip_stream_copy
use std.archive.zip_reader_open_bytes
use std.archive.zip_reader_open_storage
use std.archive.zip_reader_ok
use std.archive.zip_reader_err
use std.archive.zip_reader_entry_count
use std.archive.zip_reader_entry_name
use std.archive.zip_reader_entry_method
use std.archive.zip_reader_entry_uncomp_size
use std.archive.zip_reader_find_entry
use std.archive.zip_reader_extract_to_writer

fn hex_bytes(h Str) List<int> {
    let r = decode_hex(h)
    var out = List<int>.new()
    is r {
        Some(bs) -> { out = bs.move }
        None -> {}
    }
    return out
}

fn make_gz() List<int> {
    return hex_bytes("1f8b080e0000000000ff0600415802004f4b746573742e62696e005e8d737476d5f5f57709f5710cd20d0e71f1f174d20d770c7335d60d0e097275f4f5f473d7757175f6f70d08720d0ed60d710d0ed1751cac5a141495945554d5d43534b5b47574f5f40d0c8d8c4d4ccdcc2d2cadac6d6cedec01eeac383aec000000")
}

fn make_zip() List<int> {
    return hex_bytes("504b0304140000000000a6a0845d4ec2a4450c0000000c0000000900000068656c6c6f2e74787468656c6c6f2d73746f726564504b0304140000000800a6a0845deeac383a58000000ec0000000c0000007375622f646174612e747874737476d5f5f57709f5710cd20d0e71f1f174d20d770c7335d60d0e097275f4f5f473d7757175f6f70d08720d0ed60d710d0ed1751cac5a141495945554d5d43534b5b47574f5f40d0c8d8c4d4ccdcc2d2cadac6d6cedec01504b01021400140000000000a6a0845d4ec2a4450c0000000c00000009000000000000000000000080010000000068656c6c6f2e747874504b01021400140000000800a6a0845deeac383a58000000ec0000000c00000000000000000000008001330000007375622f646174612e747874504b0506000000000200020071000000b50000000000")
}

fn main() int {
    // 1. std.streamio BufReader + gzip_stream_copy + BufWriter
    let gz = make_gz()
    var gz_src = fixed_new(256)
    if (fixed_write_slice(gz_src, gz, 0, gz.len()) != gz.len()) { return 1 }
    var gz_dst = fixed_new(512)
    var r = reader_new(0)
    var br = buf_reader_new()
    var rbuf = fixed_new(32)
    var w = writer_new(0)
    var bw = buf_writer_new()
    var wbuf = fixed_new(32)
    let copied = gzip_stream_copy(br, r, gz_src, rbuf, bw, w, gz_dst, wbuf, 512)
    if (copied != 236 || fixed_len(gz_dst) != 236 || buf_writer_total_flushed(bw) != 236) { return 2 }

    // 2. Pure-Auto ZIP reader over Storage (Stored + Deflated)
    let z = make_zip()
    var zstore = fixed_new(512)
    if (fixed_write_slice(zstore, z, 0, z.len()) != z.len()) { return 10 }
    let zr = zip_reader_open_storage(zstore)
    if (!zip_reader_ok(zr) || zip_reader_entry_count(zr) != 2) { return 11 }
    if (zip_reader_entry_name(zr, 0) != "hello.txt" || zip_reader_entry_method(zr, 0) != ZIP_METHOD_STORED()) { return 12 }
    if (zip_reader_entry_name(zr, 1) != "sub/data.txt" || zip_reader_entry_method(zr, 1) != ZIP_METHOD_DEFLATED()) { return 13 }
    if (zip_reader_find_entry(zr, "sub/data.txt") != 1 || zip_reader_entry_uncomp_size(zr, 1) != 236) { return 14 }

    var out_store = fixed_new(512)
    var zw = writer_new(0)
    var zbw = buf_writer_new()
    var zwbuf = fixed_new(64)
    let ext0 = zip_reader_extract_to_writer(zr, zstore, 0, zbw, zw, out_store, zwbuf, 64)
    if (ext0 != 12 || fixed_get_byte(out_store, 0) != 104) { return 15 }

    var out_store2 = fixed_new(512)
    var zw2 = writer_new(0)
    var zbw2 = buf_writer_new()
    var zwbuf2 = fixed_new(64)
    let ext1 = zip_reader_extract_to_writer(zr, zstore, 1, zbw2, zw2, out_store2, zwbuf2, 236)
    if (ext1 != 236 || fixed_get_byte(out_store2, 0) != 65) { return 16 }

    // Bomb cap negative control on Deflated entry
    var out_bomb = fixed_new(512)
    var zwb = writer_new(0)
    var zbwb = buf_writer_new()
    var zwbufb = fixed_new(64)
    if (zip_reader_extract_to_writer(zr, zstore, 1, zbwb, zwb, out_bomb, zwbufb, 235) != ZIP_ERR_OVER_LIMIT()) { return 17 }

    // 3. Negative controls: path traversal (../), encrypted bit, unsupported method, CRC mismatch
    // CD[0] offset = 181; filename at 181+46 = 227 ("hello.txt" -> "../lo.txt")
    var z_trav = make_zip()
    z_trav.set(227, 46)
    z_trav.set(228, 46)
    z_trav.set(229, 47)
    let zr_trav = zip_reader_open_bytes(z_trav)
    if (zip_reader_ok(zr_trav) || zip_reader_err(zr_trav) != ZIP_ERR_UNSAFE_PATH()) { return 20 }

    var z_enc = make_zip()
    z_enc.set(181 + 8, 1)
    let zr_enc = zip_reader_open_bytes(z_enc)
    if (zip_reader_ok(zr_enc) || zip_reader_err(zr_enc) != ZIP_ERR_UNSUPPORTED()) { return 21 }

    var z_meth = make_zip()
    z_meth.set(181 + 10, 99)
    let zr_meth = zip_reader_open_bytes(z_meth)
    if (zip_reader_ok(zr_meth) || zip_reader_err(zr_meth) != ZIP_ERR_UNSUPPORTED()) { return 22 }

    var z_crc = make_zip()
    z_crc.set(181 + 16, (z_crc.get(181 + 16) + 1) % 256)
    let zr_crc = zip_reader_open_bytes(z_crc)
    var z_crc_st = fixed_new(512)
    let _ws = fixed_write_slice(z_crc_st, z_crc, 0, z_crc.len())
    var out_crc = fixed_new(64)
    var zwc = writer_new(0)
    var zbwc = buf_writer_new()
    var zwbufc = fixed_new(32)
    if (zip_reader_extract_to_writer(zr_crc, z_crc_st, 0, zbwc, zwc, out_crc, zwbufc, 64) != ZIP_ERR_CRC_MISMATCH()) { return 23 }

    return 1233
}
"#;

#[test]
fn decompress_archive_1232_v01_gzip_deflate_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Av, V01_GZIP_DEFLATE_SRC, &["bytes", "digest", "gzip"]);
    run_av_check(&prod, "v01_av", 1232);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[decompress_archive_1232] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn decompress_archive_1232_v01_gzip_deflate_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(AssemblyBackend::Ac, V01_GZIP_DEFLATE_SRC, &["bytes", "digest", "gzip"]);
    run_ac_pe_check(&prod, "v01_ac", 1232);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[decompress_archive_1232] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn decompress_archive_1232_v02_streamio_zip_av() {
    let t0 = Instant::now();
    let prod = compile_minimal(
        AssemblyBackend::Av,
        V02_STREAMIO_ZIP_SRC,
        &["bytes", "digest", "gzip", "memstorage", "streamio", "archive"],
    );
    run_av_check(&prod, "v02_av", 1233);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[decompress_archive_1232] V-02 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn decompress_archive_1232_v02_streamio_zip_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_minimal(
        AssemblyBackend::Ac,
        V02_STREAMIO_ZIP_SRC,
        &["bytes", "digest", "gzip", "memstorage", "streamio", "archive"],
    );
    run_ac_pe_check(&prod, "v02_ac", 1233);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[decompress_archive_1232] V-02 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn decompress_archive_1232_v03_zero_os_and_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let combined_src = r#"
use std.memstorage.fixed_new
use std.memstorage.fixed_write_slice
use std.memstorage.fixed_len
use std.gzip.gzip_compress_bytes
use std.archive.gzip_decompress_storage

fn main() int {
    var raw = List<int>.new()
    raw.push(65)
    raw.push(66)
    raw.push(67)
    var gz = List<int>.new()
    if (gzip_compress_bytes(raw, gz) != 0) { return 1 }
    var src = fixed_new(64)
    if (fixed_write_slice(src, gz, 0, gz.len()) != gz.len()) { return 2 }
    var dst = fixed_new(64)
    if (gzip_decompress_storage(src, dst, 64) != 3) { return 3 }
    if (fixed_len(dst) != 3) { return 4 }
    return 1232
}
"#;
    // 1. Default assembly must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), combined_src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "zip", "gzipfile",
        "http", "httpwire", "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx",
        "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "archive assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Real rustc A2R parity
    let prod = compile_minimal(
        AssemblyBackend::A2R,
        combined_src,
        &["bytes", "digest", "gzip", "memstorage", "streamio", "archive"],
    );
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "decompress_1232",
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
    let exe = bdir.join("decompress_1232.exe");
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
    assert!(text.contains("value:1232"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[decompress_archive_1232] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
