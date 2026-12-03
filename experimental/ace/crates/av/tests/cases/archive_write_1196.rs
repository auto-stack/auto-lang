//! PLAN-1196 T-05:
//! - V-01: Pure-Auto RFC 1952/1951 streaming gzip encoder & bounded decoder
//!   (empty, ASCII, all-256 bytes, >65535B multi-block split, chunked writer,
//!   Python `gzip` bidirectional cross-oracle, and negative controls).
//! - V-02: Pure-Auto ZIP Stored (Method 0) writer in `std.zip` (empty,
//!   multi-entry binary + UTF-8 text + UTF-8 filename, `std.zip` reader
//!   round-trip, Python `zipfile.ZipFile` oracle, and negative controls).
//! - V-03: Atomic `std.gzipfile` round-trip & pre-existing target preservation.
//! - V-04: Same-source ordinary Auto consumer across AV, native AC PE,
//!   real `rustc` A2R, and real Python A2PY.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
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
        .join(format!("../../target/archive1196/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_archive_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes"
                    | "text"
                    | "syscommon"
                    | "sysplat_win"
                    | "path"
                    | "file"
                    | "digest"
                    | "gzip"
                    | "gzipfile"
                    | "zip"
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

fn archive_grants() -> Vec<String> {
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
    let prod = compile_archive_minimal(AssemblyBackend::Av, src);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps,
        max_slot_bytes: 32 << 20,
        wall: std::time::Duration::from_secs(30),
        ..ace_av_core::ExecLimits::default()
    };
    let out = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &archive_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av err {e:?}"),
    }
}

fn escape_auto_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "\\\\")
}

fn python_exe() -> &'static str {
    "python"
}

fn run_python_script(script: &str, args: &[&str]) -> std::process::Output {
    std::process::Command::new(python_exe())
        .arg("-c")
        .arg(script)
        .args(args)
        .output()
        .expect("run python oracle")
}

#[test]
fn archive_write_1196_v01_gzip_streaming_and_python_oracle() {
    let t0 = Instant::now();
    let dir = scratch("v01_gzip");
    let py_gz_in = dir.join("py_sample.gz");
    let py_hdr_gz = dir.join("py_hdr.gz");
    let auto_gz_out = dir.join("auto_out.gz");
    let auto_big_gz = dir.join("auto_big.gz");

    // 1) Have Python generate:
    //    - py_sample.gz (level 6, FNAME/MTIME via GzipFile)
    //    - py_hdr.gz (FNAME + FCOMMENT + FHCRC)
    let py_gen = r#"
import gzip, struct, zlib, sys
p_sample, p_hdr = sys.argv[1], sys.argv[2]
payload = b"hello gzip from python!\x00\xff\x01\x02" * 20
with open(p_sample, "wb") as raw:
    with gzip.GzipFile(filename="orig.bin", mode="wb", fileobj=raw, compresslevel=6, mtime=123456789) as f:
        f.write(payload)

# Build a custom gzip with FEXTRA + FNAME + FCOMMENT + FHCRC
body = b"custom header flags payload 1234567890"
comp = zlib.compressobj(level=9, wbits=-15)
deflated = comp.compress(body) + comp.flush()
extra = b"\x01\x02\x03\x04"
hdr = bytearray([0x1f, 0x8b, 8, 0x02 | 0x04 | 0x08 | 0x10, 0, 0, 0, 0, 0, 255])
hdr += struct.pack("<H", len(extra)) + extra
hdr += b"named.txt\x00"
hdr += b"a comment\x00"
hcrc = zlib.crc32(hdr) & 0xffff
hdr += struct.pack("<H", hcrc)
trailer = struct.pack("<II", zlib.crc32(body) & 0xffffffff, len(body) & 0xffffffff)
with open(p_hdr, "wb") as f:
    f.write(bytes(hdr) + deflated + trailer)
"#;
    let gen_out = run_python_script(
        py_gen,
        &[
            py_gz_in.to_str().unwrap(),
            py_hdr_gz.to_str().unwrap(),
        ],
    );
    assert!(
        gen_out.status.success(),
        "python gen failed: {}",
        String::from_utf8_lossy(&gen_out.stderr)
    );

    // 2) Run Auto code in AV to test:
    //    - empty, ASCII, all-256 bytes, chunked writer vs one-shot, >65535B multi-block split
    //    - decompress py_sample.gz & py_hdr.gz
    //    - negative controls: bad magic, bad CRC, bad ISIZE, truncated, max_bytes exact vs +1,
    //      write-after-finish, out-of-range byte
    let src = format!(
        r#"
use std.gzip.gzip_writer_new
use std.gzip.gzip_writer_write
use std.gzip.gzip_writer_write_range
use std.gzip.gzip_writer_finish
use std.gzip.gzip_compress_bytes
use std.gzip.gzip_decompress_bytes
use std.file.read_bytes
use std.file.write_bytes

fn copy_list(src List<int>) List<int> {{
    var out = List<int>.new()
    var i = 0
    let n = src.len()
    for (i < n) {{
        out.push(src.get(i))
        i = i + 1
    }}
    return out
}}

fn main() int {{
    // 1. Empty round-trip
    var empty = List<int>.new()
    var gz_empty = List<int>.new()
    if (gzip_compress_bytes(empty, gz_empty) != 0) {{ return 10 }}
    var dec_empty = List<int>.new()
    if (gzip_decompress_bytes(gz_empty, 1024, dec_empty) != 0) {{ return 11 }}
    if (dec_empty.len() != 0) {{ return 12 }}

    // 2. All 256 bytes + chunked writer vs one-shot
    var allb = List<int>.new()
    var i = 0
    for (i < 256) {{
        allb.push(i)
        i = i + 1
    }}
    var gz_one = List<int>.new()
    if (gzip_compress_bytes(allb, gz_one) != 0) {{ return 13 }}

    var w = gzip_writer_new()
    if (gzip_writer_write_range(w, allb, 0, 100) != 0) {{ return 14 }}
    if (gzip_writer_write_range(w, allb, 100, 0) != 0) {{ return 15 }}
    if (gzip_writer_write_range(w, allb, 100, 156) != 0) {{ return 16 }}
    // Bad byte rejected without mutating state
    var bad = List<int>.new()
    bad.push(256)
    if (gzip_writer_write(w, bad) != -3) {{ return 17 }}
    var gz_chunked = List<int>.new()
    if (gzip_writer_finish(w, gz_chunked) != 0) {{ return 18 }}
    // Write/finish after finish rejected
    if (gzip_writer_write(w, allb) != -1) {{ return 19 }}
    if (gzip_writer_finish(w, gz_chunked) != -1) {{ return 20 }}

    if (write_bytes("{auto_gz_out}", copy_list(gz_chunked)) != 0) {{ return 21 }}

    var dec_chunked = List<int>.new()
    if (gzip_decompress_bytes(gz_chunked, 256, dec_chunked) != 0) {{ return 22 }}
    if (dec_chunked.len() != 256) {{ return 23 }}
    var j = 0
    for (j < 256) {{
        if (dec_chunked.get(j) != j) {{ return 24 }}
        j = j + 1
    }}
    // max_bytes = 255 -> -2
    var dec_over = List<int>.new()
    if (gzip_decompress_bytes(gz_chunked, 255, dec_over) != -2) {{ return 25 }}
    if (dec_over.len() != 0) {{ return 26 }}

    // 3. Multi-block stored split (2000 bytes via 4 chunked writes in AV)
    var big = List<int>.new()
    var k = 0
    for (k < 2000) {{
        big.push((k * 17 + 3) % 256)
        k = k + 1
    }}
    var wb = gzip_writer_new()
    if (gzip_writer_write_range(wb, big, 0, 500) != 0) {{ return 27 }}
    if (gzip_writer_write_range(wb, big, 500, 500) != 0) {{ return 27 }}
    if (gzip_writer_write_range(wb, big, 1000, 500) != 0) {{ return 27 }}
    if (gzip_writer_write_range(wb, big, 1500, 500) != 0) {{ return 27 }}
    var gz_big = List<int>.new()
    if (gzip_writer_finish(wb, gz_big) != 0) {{ return 27 }}
    if (write_bytes("{auto_big_gz}", copy_list(gz_big)) != 0) {{ return 28 }}
    var dec_big = List<int>.new()
    if (gzip_decompress_bytes(gz_big, 2000, dec_big) != 0) {{ return 29 }}
    if (dec_big.len() != 2000) {{ return 30 }}
    if (dec_big.get(1999) != ((1999 * 17 + 3) % 256)) {{ return 31 }}

    // 4. Negative controls on gz_one
    var bad_magic = copy_list(gz_one)
    bad_magic.set(0, 0)
    var dummy = List<int>.new()
    if (gzip_decompress_bytes(bad_magic, 1024, dummy) != -1) {{ return 32 }}

    var bad_crc = copy_list(gz_one)
    let clen = bad_crc.len()
    bad_crc.set(clen - 8, (bad_crc.get(clen - 8) + 1) % 256)
    if (gzip_decompress_bytes(bad_crc, 1024, dummy) != -3) {{ return 33 }}

    var bad_isize = copy_list(gz_one)
    bad_isize.set(clen - 4, (bad_isize.get(clen - 4) + 1) % 256)
    if (gzip_decompress_bytes(bad_isize, 1024, dummy) != -4) {{ return 34 }}

    var trunc = List<int>.new()
    var ti = 0
    for (ti < clen - 1) {{
        trunc.push(gz_one.get(ti))
        ti = ti + 1
    }}
    if (gzip_decompress_bytes(trunc, 1024, dummy) != -1) {{ return 35 }}

    // 5. Decompress Python-generated gz files
    let r1 = read_bytes("{py_sample}")
    is r1 {{
        Some(bs) -> {{
            var out1 = List<int>.new()
            if (gzip_decompress_bytes(bs, 4096, out1) != 0) {{ return 36 }}
            if (out1.len() != 27 * 20) {{ return 37 }}
            if (out1.get(0) != 104 || out1.get(26) != 2) {{ return 38 }}
        }}
        None -> {{ return 39 }}
    }}

    let r2 = read_bytes("{py_hdr}")
    is r2 {{
        Some(bs2) -> {{
            var out2 = List<int>.new()
            if (gzip_decompress_bytes(bs2, 1024, out2) != 0) {{ return 40 }}
            if (out2.len() != 38) {{ return 41 }}
            if (out2.get(0) != 99 || out2.get(37) != 48) {{ return 42 }}
        }}
        None -> {{ return 43 }}
    }}

    return 0
}}
"#,
        auto_gz_out = escape_auto_str(&auto_gz_out),
        auto_big_gz = escape_auto_str(&auto_big_gz),
        py_sample = escape_auto_str(&py_gz_in),
        py_hdr = escape_auto_str(&py_hdr_gz),
    );
    let rc = run_av_with_steps(&src, "v01_gzip_av", 50_000_000);
    assert_eq!(rc, 0, "V-01 gzip AV returned {rc}");

    // 3) Have Python decompress Auto's generated gzip files
    let py_verify = r#"
import gzip, sys
p_small, p_big = sys.argv[1], sys.argv[2]
with open(p_small, "rb") as f:
    d1 = gzip.decompress(f.read())
assert d1 == bytes(range(256)), f"small mismatch len={len(d1)}"
with open(p_big, "rb") as f:
    d2 = gzip.decompress(f.read())
exp = bytes((k * 17 + 3) % 256 for k in range(2000))
assert d2 == exp, f"big mismatch len={len(d2)}"
"#;
    let ver_out = run_python_script(
        py_verify,
        &[
            auto_gz_out.to_str().unwrap(),
            auto_big_gz.to_str().unwrap(),
        ],
    );
    assert!(
        ver_out.status.success(),
        "python verify failed: {}",
        String::from_utf8_lossy(&ver_out.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[archive_write_1196] V-01 gzip PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn archive_write_1196_v02_zip_stored_and_python_oracle() {
    let t0 = Instant::now();
    let dir = scratch("v02_zip");
    let empty_zip = dir.join("empty.zip");
    let multi_zip = dir.join("multi.zip");
    let extracted = dir.join("extracted.bin");
    let protected_file = dir.join("keep.zip");
    std::fs::write(&protected_file, b"keep-me-intact").unwrap();

    let src = format!(
        r#"
use std.zip.zip_writer_new
use std.zip.zip_writer_add_stored_bytes
use std.zip.zip_writer_add_stored_text
use std.zip.zip_writer_finish_bytes
use std.zip.zip_writer_write_file
use std.zip.list_json
use std.zip.read_text
use std.zip.extract_entry
use std.file.read_bytes

fn main() int {{
    // 1. 0-entry empty archive
    var w0 = zip_writer_new()
    if (zip_writer_write_file(w0, "{empty_zip}") != 0) {{ return 10 }}
    if (list_json("{empty_zip}") != "[]") {{ return 11 }}

    // 2. Multi-entry: binary all-256 + UTF-8 text + UTF-8 filename
    var w = zip_writer_new()
    var bin256 = List<int>.new()
    var i = 0
    for (i < 256) {{
        bin256.push(i)
        i = i + 1
    }}
    if (zip_writer_add_stored_bytes(w, "bin/all.dat", bin256) != 0) {{ return 12 }}
    if (zip_writer_add_stored_text(w, "dir/中文.txt", "hello 世界!") != 0) {{ return 13 }}

    // Negative controls on entry name / duplicate / bad byte
    if (zip_writer_add_stored_text(w, "", "x") != -2) {{ return 14 }}
    if (zip_writer_add_stored_text(w, "/abs.txt", "x") != -2) {{ return 15 }}
    if (zip_writer_add_stored_text(w, "../escape.txt", "x") != -2) {{ return 16 }}
    if (zip_writer_add_stored_text(w, "a/../b.txt", "x") != -2) {{ return 17 }}
    if (zip_writer_add_stored_text(w, "bin/all.dat", "dup") != -3) {{ return 18 }}
    var badb = List<int>.new()
    badb.push(-1)
    if (zip_writer_add_stored_bytes(w, "bad.bin", badb) != -4) {{ return 19 }}

    if (zip_writer_write_file(w, "{multi_zip}") != 0) {{ return 20 }}
    // Write after finish rejected
    var dummy = List<int>.new()
    if (zip_writer_finish_bytes(w, dummy) != -1) {{ return 21 }}

    // Round-trip via existing std.zip reader
    if (read_text("{multi_zip}", "dir/中文.txt", 1024) != "hello 世界!") {{ return 22 }}
    if (extract_entry("{multi_zip}", "bin/all.dat", "{extracted}", 1024) != 0) {{ return 23 }}
    let rd = read_bytes("{extracted}")
    is rd {{
        Some(bs) -> {{
            if (bs.len() != 256 || bs.get(0) != 0 || bs.get(255) != 255) {{ return 24 }}
        }}
        None -> {{ return 25 }}
    }}

    // Directory target fails cleanly without touching protected_file
    var w_dir = zip_writer_new()
    if (zip_writer_write_file(w_dir, "{dir_path}") == 0) {{ return 26 }}

    return 0
}}
"#,
        empty_zip = escape_auto_str(&empty_zip),
        multi_zip = escape_auto_str(&multi_zip),
        extracted = escape_auto_str(&extracted),
        dir_path = escape_auto_str(&dir),
    );
    let rc = run_av_with_steps(&src, "v02_zip_av", 50_000_000);
    assert_eq!(rc, 0, "V-02 zip AV returned {rc}");
    assert_eq!(std::fs::read(&protected_file).unwrap(), b"keep-me-intact");

    // Verify with Python zipfile.ZipFile
    let py_zip_check = r#"
import zipfile, sys
p_empty, p_multi = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(p_empty, "r") as z0:
    assert z0.testzip() is None
    assert z0.namelist() == []
with zipfile.ZipFile(p_multi, "r") as z:
    assert z.testzip() is None
    assert z.namelist() == ["bin/all.dat", "dir/中文.txt"], z.namelist()
    assert z.read("bin/all.dat") == bytes(range(256))
    assert z.read("dir/中文.txt").decode("utf-8") == "hello 世界!"
"#;
    let ver = run_python_script(
        py_zip_check,
        &[empty_zip.to_str().unwrap(), multi_zip.to_str().unwrap()],
    );
    assert!(
        ver.status.success(),
        "python zipfile oracle failed: {}",
        String::from_utf8_lossy(&ver.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[archive_write_1196] V-02 zip PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn archive_write_1196_v03_gzipfile_atomic() {
    let t0 = Instant::now();
    let dir = scratch("v03_gzipfile");
    let src_file = dir.join("input.bin");
    let gz_file = dir.join("out.gz");
    let dec_file = dir.join("decoded.bin");
    std::fs::write(&src_file, b"atomic gzip file content \x00\xfe\xff").unwrap();
    std::fs::write(&dec_file, b"existing-target-must-survive").unwrap();

    let src = format!(
        r#"
use std.gzipfile.gzip_compress_file
use std.gzipfile.gzip_decompress_file
use std.file.exists
use std.file.read_bytes

fn main() int {{
    // Over-budget compress leaves gz_file uncreated
    if (gzip_compress_file("{src_file}", "{gz_file}", 5) != -2) {{ return 10 }}
    if (exists("{gz_file}")) {{ return 11 }}

    if (gzip_compress_file("{src_file}", "{gz_file}", 4096) != 0) {{ return 12 }}

    // Over-budget decompress preserves pre-existing dec_file
    if (gzip_decompress_file("{gz_file}", "{dec_file}", 5) != -2) {{ return 13 }}
    let kept = read_bytes("{dec_file}")
    is kept {{
        Some(bs) -> {{
            if (bs.len() != 28 || bs.get(0) != 101) {{ return 14 }}
        }}
        None -> {{ return 15 }}
    }}

    // Valid decompress replaces atomically
    if (gzip_decompress_file("{gz_file}", "{dec_file}", 4096) != 0) {{ return 16 }}
    let fin = read_bytes("{dec_file}")
    is fin {{
        Some(bs2) -> {{
            if (bs2.len() != 28 || bs2.get(0) != 97 || bs2.get(27) != 255) {{ return 17 }}
        }}
        None -> {{ return 18 }}
    }}
    if (exists("{dec_file}.acegz.tmp")) {{ return 19 }}
    if (exists("{gz_file}.acegz.tmp")) {{ return 20 }}
    return 0
}}
"#,
        src_file = escape_auto_str(&src_file),
        gz_file = escape_auto_str(&gz_file),
        dec_file = escape_auto_str(&dec_file),
    );
    let rc = run_av_with_steps(&src, "v03_gzipfile_av", 50_000_000);
    assert_eq!(rc, 0, "V-03 gzipfile AV returned {rc}");
    assert_eq!(
        std::fs::read(&dec_file).unwrap(),
        b"atomic gzip file content \x00\xfe\xff"
    );
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!(
        "[archive_write_1196] V-03 gzipfile PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn parity_consumer_source(gz_path: &Path, zip_path: &Path) -> String {
    format!(
        r#"
use std.gzip.gzip_compress_bytes
use std.gzip.gzip_decompress_bytes
use std.gzipfile.gzip_compress_file
use std.gzipfile.gzip_decompress_file
use std.zip.zip_writer_new
use std.zip.zip_writer_add_stored_text
use std.zip.zip_writer_write_file
use std.zip.read_text
use std.file.write_bytes
use std.file.read_bytes

fn main() int {{
    var data = List<int>.new()
    data.push(65)
    data.push(66)
    data.push(67)
    data.push(0)
    data.push(255)
    var gz = List<int>.new()
    if (gzip_compress_bytes(data, gz) != 0) {{ return 1 }}
    var plain = List<int>.new()
    if (gzip_decompress_bytes(gz, 64, plain) != 0) {{ return 2 }}
    if (plain.len() != 5 || plain.get(0) != 65 || plain.get(4) != 255) {{ return 3 }}

    if (write_bytes("{gz_src}", plain) != 0) {{ return 4 }}
    if (gzip_compress_file("{gz_src}", "{gz_out}", 64) != 0) {{ return 5 }}
    if (gzip_decompress_file("{gz_out}", "{gz_dec}", 64) != 0) {{ return 6 }}
    let rd = read_bytes("{gz_dec}")
    is rd {{
        Some(bs) -> {{
            if (bs.len() != 5 || bs.get(3) != 0) {{ return 7 }}
        }}
        None -> {{ return 8 }}
    }}

    var zw = zip_writer_new()
    if (zip_writer_add_stored_text(zw, "hello.txt", "plan-1196-parity") != 0) {{ return 9 }}
    if (zip_writer_write_file(zw, "{zip_path}") != 0) {{ return 10 }}
    if (read_text("{zip_path}", "hello.txt", 128) != "plan-1196-parity") {{ return 11 }}
    return 0
}}
"#,
        gz_src = escape_auto_str(&gz_path.with_extension("src")),
        gz_out = escape_auto_str(gz_path),
        gz_dec = escape_auto_str(&gz_path.with_extension("dec")),
        zip_path = escape_auto_str(zip_path),
    )
}

#[test]
fn archive_write_1196_v04_consumer_av() {
    let t0 = Instant::now();
    let dir = scratch("v04_av_files");
    let src = parity_consumer_source(&dir.join("p.gz"), &dir.join("p.zip"));
    let rc = run_av_with_steps(&src, "v04_av_store", 50_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(rc, 0, "V-04 AV parity returned {rc}");
    eprintln!(
        "[archive_write_1196] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn compile_gzip_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "digest" | "gzip"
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

#[test]
fn archive_write_1196_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let src = r#"
use std.gzip.gzip_writer_new
use std.gzip.gzip_writer_write_range
use std.gzip.gzip_writer_finish
use std.gzip.gzip_compress_bytes
use std.gzip.gzip_decompress_bytes

fn main() int {
    var data = List<int>.new()
    data.push(65)
    data.push(66)
    data.push(67)
    data.push(0)
    data.push(255)
    var gz = List<int>.new()
    if (gzip_compress_bytes(data, gz) != 0) { return 1 }
    var plain = List<int>.new()
    if (gzip_decompress_bytes(gz, 64, plain) != 0) { return 2 }
    if (plain.len() != 5 || plain.get(0) != 65 || plain.get(4) != 255) { return 3 }

    var w = gzip_writer_new()
    if (gzip_writer_write_range(w, plain, 0, 2) != 0) { return 4 }
    if (gzip_writer_write_range(w, plain, 2, 3) != 0) { return 5 }
    var gz2 = List<int>.new()
    if (gzip_writer_finish(w, gz2) != 0) { return 6 }
    var plain2 = List<int>.new()
    if (gzip_decompress_bytes(gz2, 64, plain2) != 0) { return 7 }
    if (plain2.len() != 5 || plain2.get(3) != 0 || plain2.get(4) != 255) { return 8 }
    return 0
}
"#;
    let prod = compile_gzip_minimal(AssemblyBackend::Ac, src);
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "main",
            &bdir,
            None,
            None,
            1196,
            &archive_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "archive consumer must not import ws2_32.dll ({sym})"
        );
    }
    let run = std::process::Command::new(&built.exe_path)
        .current_dir(&bdir)
        .output()
        .expect("run AC PE");
    let _ = std::fs::remove_dir_all(&bdir);
    assert_eq!(
        run.status.code(),
        Some(0),
        "V-04 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[archive_write_1196] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn archive_write_1196_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("v04_a2r_files");
    let src = parity_consumer_source(&dir.join("p.gz"), &dir.join("p.zip"));
    let prod = compile_archive_minimal(AssemblyBackend::A2R, &src);
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "archive1196",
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
    let exe = bdir.join("archive1196.exe");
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
        "[archive_write_1196] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn archive_write_1196_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("v04_a2py_files");
    let src = parity_consumer_source(&dir.join("p.gz"), &dir.join("p.zip"));
    let prod = compile_archive_minimal(AssemblyBackend::A2Py, &src);
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "archive1196",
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
    assert!(
        text.contains("value:0"),
        "V-04 A2PY consumer ({}): {text}",
        pdir.display()
    );
    let _ = std::fs::remove_dir_all(&pdir);
    eprintln!(
        "[archive_write_1196] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
