//! PLAN-1220 T-05/T-06:
//! - V-01: L0 `std.memstorage` contracts (`FixedStorage`, `ArenaStorage`,
//!   `PoolStorage`, `HeapStorage`, unified `storage_*` dispatch) across AV and
//!   native AC PE.
//! - V-02: L2 `std.streamio` composable byte-stream I/O (`ByteReader`, `Seek`,
//!   `ByteWriter`, `BufReader`, `BufWriter`, `LimitReader`, `TeeReader`,
//!   `copy_all`, `copy_n`, `copy_exact`) + `std.digest_io` (`CRC-32` / `SHA-256`
//!   streaming pipeline) across AV and native AC PE.
//! - V-03: Bare-metal zero-OS dependency gate (zero `sys.*` modules in default
//!   assembly, `audit_ordinary_pe_imports` on AC PE) + A2R same-source parity.

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::runtime_contract::sha256_hex as rust_sha256_hex;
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
        .join(format!("../../target/storage_io_1220/{tag}-{}", std::process::id()));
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
        max_steps: 20_000_000,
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
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1220)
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

const V01_STORAGE_SRC: &str = r#"
use std.memstorage.ALLOC_OK
use std.memstorage.ALLOC_ERR_OUT_OF_CAPACITY
use std.memstorage.ALLOC_ERR_OUT_OF_MEMORY
use std.memstorage.ALLOC_ERR_INVALID_ARG
use std.memstorage.ALLOC_ERR_STALE_OR_FREED
use std.memstorage.ALLOC_ERR_LEAK_DETECTED
use std.memstorage.STORAGE_KIND_FIXED
use std.memstorage.STORAGE_KIND_HEAP
use std.memstorage.fixed_new
use std.memstorage.fixed_cap
use std.memstorage.fixed_len
use std.memstorage.fixed_remaining
use std.memstorage.fixed_push_byte
use std.memstorage.fixed_write_slice
use std.memstorage.fixed_get_byte
use std.memstorage.fixed_read_slice
use std.memstorage.fixed_clear
use std.memstorage.arena_new
use std.memstorage.arena_cap
use std.memstorage.arena_used
use std.memstorage.arena_remaining
use std.memstorage.arena_epoch
use std.memstorage.arena_alloc
use std.memstorage.arena_mark
use std.memstorage.arena_reset_to
use std.memstorage.arena_reset
use std.memstorage.arena_write_at
use std.memstorage.arena_read_at
use std.memstorage.pool_new
use std.memstorage.pool_block_size
use std.memstorage.pool_block_count
use std.memstorage.pool_free_count
use std.memstorage.pool_live_count
use std.memstorage.pool_borrow
use std.memstorage.pool_release
use std.memstorage.pool_write_block
use std.memstorage.pool_read_block
use std.memstorage.heap_new
use std.memstorage.heap_cap
use std.memstorage.heap_len
use std.memstorage.heap_grow_count
use std.memstorage.heap_write_slice
use std.memstorage.heap_get_byte
use std.memstorage.heap_free
use std.memstorage.heap_check_no_leak
use std.memstorage.storage_kind
use std.memstorage.storage_cap
use std.memstorage.storage_len
use std.memstorage.storage_write_slice
use std.memstorage.storage_get_byte

fn main() int {
    // 1. FixedStorage: capacity, atomic slice write rejection, clear
    var fx = fixed_new(4)
    if (fixed_cap(fx) != 4 || fixed_len(fx) != 0 || fixed_remaining(fx) != 4) { return 1 }
    if (fixed_push_byte(fx, 10) != ALLOC_OK()) { return 2 }
    if (fixed_push_byte(fx, 20) != ALLOC_OK()) { return 3 }
    var d3 = List<int>.new()
    d3.push(30); d3.push(40); d3.push(50)
    // Atomic rejection: 3 bytes do not fit in remaining 2 -> len must remain 2
    if (fixed_write_slice(fx, d3, 0, 3) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 4 }
    if (fixed_len(fx) != 2) { return 5 }
    if (fixed_write_slice(fx, d3, 0, 2) != 2) { return 6 }
    if (fixed_remaining(fx) != 0) { return 7 }
    if (fixed_push_byte(fx, 99) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 8 }
    if (fixed_get_byte(fx, 3) != 40) { return 9 }
    var out_fx = List<int>.new()
    if (fixed_read_slice(fx, 1, 3, out_fx) != 3 || out_fx.get(0) != 20 || out_fx.get(2) != 40) { return 10 }
    if (fixed_clear(fx) != ALLOC_OK() || fixed_len(fx) != 0) { return 11 }

    // 2. ArenaStorage: alignment, mark/reset_to, stale-epoch rejection
    var ar = arena_new(32)
    if (arena_cap(ar) != 32 || arena_used(ar) != 0 || arena_remaining(ar) != 32) { return 12 }
    let e1 = arena_epoch(ar)
    let o1 = arena_alloc(ar, 3, 1)
    if (o1 != 0 || arena_used(ar) != 3) { return 13 }
    let mk = arena_mark(ar)
    let o2 = arena_alloc(ar, 5, 8)
    if (o2 != 8 || arena_used(ar) != 13) { return 14 }
    if (arena_alloc(ar, 4, 3) != ALLOC_ERR_INVALID_ARG()) { return 15 }
    if (arena_alloc(ar, 24, 1) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 16 }
    if (arena_write_at(ar, e1, o2, d3, 0, 3) != 3) { return 17 }
    if (arena_reset_to(ar, mk) != ALLOC_OK() || arena_used(ar) != 3) { return 18 }
    let e2 = arena_epoch(ar)
    if (e2 == e1) { return 19 }
    var ar_out = List<int>.new()
    if (arena_read_at(ar, e1, o1, 1, ar_out) != ALLOC_ERR_STALE_OR_FREED()) { return 20 }
    let o3 = arena_alloc(ar, 4, 4)
    if (o3 != 4 || arena_write_at(ar, e2, o3, d3, 0, 3) != 3) { return 21 }
    if (arena_read_at(ar, e2, o3, 3, ar_out) != 3 || ar_out.get(2) != 50) { return 22 }
    if (arena_reset(ar) != ALLOC_OK() || arena_used(ar) != 0) { return 23 }

    // 3. PoolStorage: borrow, write/read, exhaustion, release, double-free, reuse
    var pl = pool_new(4, 2)
    if (pool_block_size(pl) != 4 || pool_block_count(pl) != 2 || pool_free_count(pl) != 2) { return 24 }
    let s0 = pool_borrow(pl)
    let s1 = pool_borrow(pl)
    if (s0 < 0 || s1 < 0 || s0 == s1 || pool_live_count(pl) != 2) { return 25 }
    if (pool_borrow(pl) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 26 }
    if (pool_write_block(pl, s0, 0, d3, 0, 3) != 3) { return 27 }
    var pl_out = List<int>.new()
    if (pool_read_block(pl, s0, 1, 2, pl_out) != 2 || pl_out.get(1) != 50) { return 28 }
    if (pool_release(pl, s0) != ALLOC_OK() || pool_free_count(pl) != 1) { return 29 }
    if (pool_release(pl, s0) != ALLOC_ERR_STALE_OR_FREED()) { return 30 }
    if (pool_read_block(pl, s0, 0, 1, pl_out) != ALLOC_ERR_STALE_OR_FREED()) { return 31 }
    let s_reuse = pool_borrow(pl)
    if (s_reuse != s0) { return 32 }

    // 4. HeapStorage: geometric growth, bounded OOM atomic rejection, free & leak check
    var hp = heap_new(2, 6)
    if (heap_cap(hp) != 2 || heap_len(hp) != 0) { return 33 }
    if (heap_check_no_leak(hp) != ALLOC_ERR_LEAK_DETECTED()) { return 34 }
    if (heap_write_slice(hp, d3, 0, 3) != 3 || heap_cap(hp) < 3 || heap_grow_count(hp) < 1) { return 35 }
    var d4 = List<int>.new()
    d4.push(1); d4.push(2); d4.push(3); d4.push(4)
    if (heap_write_slice(hp, d4, 0, 4) != ALLOC_ERR_OUT_OF_MEMORY()) { return 36 }
    if (heap_len(hp) != 3 || heap_get_byte(hp, 2) != 50) { return 37 }

    // 5. Unified storage_* dispatch over Fixed & Heap
    if (storage_kind(fx) != STORAGE_KIND_FIXED() || storage_kind(hp) != STORAGE_KIND_HEAP()) { return 38 }
    if (storage_write_slice(fx, d4, 0, 4) != 4 || storage_len(fx) != 4 || storage_cap(fx) != 4) { return 39 }
    if (storage_get_byte(fx, 3) != 4 || storage_len(hp) != 3) { return 40 }

    if (heap_free(hp) != ALLOC_OK() || heap_check_no_leak(hp) != ALLOC_OK()) { return 41 }
    if (heap_free(hp) != ALLOC_ERR_STALE_OR_FREED()) { return 42 }

    return 1220
}
"#;

#[test]
fn storage_io_1220_v01_l0_storage_contracts_av() {
    let t0 = Instant::now();
    let keep = &["memstorage"];
    let av_prod = compile_minimal(AssemblyBackend::Av, V01_STORAGE_SRC, keep);
    run_av_check(&av_prod, "v01_av", 1220);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn storage_io_1220_v01_l0_storage_contracts_ac_pe() {
    let t0 = Instant::now();
    let keep = &["memstorage"];
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V01_STORAGE_SRC, keep);
    run_ac_pe_check(&ac_prod, "v01_ac_pe", 1220);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

fn v02_pipeline_source(exp_crc_10: &str, exp_sha_12: &str) -> String {
    format!(
        r#"
use std.memstorage.ALLOC_OK
use std.memstorage.fixed_new
use std.memstorage.fixed_len
use std.memstorage.fixed_write_slice
use std.memstorage.fixed_get_byte
use std.memstorage.heap_new
use std.memstorage.heap_len
use std.memstorage.heap_get_byte
use std.memstorage.heap_free
use std.memstorage.heap_check_no_leak
use std.streamio.IO_OK
use std.streamio.IO_ERR_SEEK_INVALID
use std.streamio.IO_ERR_UNEXPECTED_EOF
use std.streamio.SEEK_START
use std.streamio.SEEK_CURRENT
use std.streamio.SEEK_END
use std.streamio.reader_new
use std.streamio.reader_pos
use std.streamio.reader_seek
use std.streamio.writer_new
use std.streamio.writer_written
use std.streamio.writer_calls
use std.streamio.buf_reader_new
use std.streamio.buf_reader_read
use std.streamio.buf_reader_read_byte
use std.streamio.buf_reader_fill_calls
use std.streamio.buf_writer_new
use std.streamio.buf_writer_write
use std.streamio.buf_writer_flush
use std.streamio.buf_writer_close
use std.streamio.buf_writer_buffered
use std.streamio.buf_writer_total_flushed
use std.streamio.limit_reader_new
use std.streamio.limit_reader_remaining
use std.streamio.limit_reader_total_read
use std.streamio.tee_reader_new
use std.streamio.tee_reader_total_teed
use std.streamio.tee_limit_read
use std.streamio.copy_all
use std.streamio.copy_exact
use std.digest.crc32_new
use std.digest.crc32_finalize_hex
use std.digest.sha256_new
use std.digest.sha256_finalize_hex
use std.digest_io.pipeline_limit_tee_crc32_bufwrite
use std.digest_io.pipeline_limit_tee_sha256_bufwrite

fn main() int {{
    // Payload: "ABCDEFGHIJKL" (12 bytes: 65..76)
    var payload = List<int>.new()
    var i = 0
    for (i < 12) {{
        payload.push(65 + i)
        i = i + 1
    }}

    // 1. Bare-metal FixedStorage pipeline: LimitReader(10) -> TeeReader(CRC-32) -> BufWriter -> ByteWriter(short_write=5)
    var src_fx = fixed_new(16)
    if (fixed_write_slice(src_fx, payload, 0, 12) != 12) {{ return 1 }}
    var r1 = reader_new(3)
    var crc_st = crc32_new()
    var dst_fx = fixed_new(16)
    var w1 = writer_new(5)
    var bw1 = buf_writer_new()
    var bw1_buf = fixed_new(4)

    let copied_crc = pipeline_limit_tee_crc32_bufwrite(r1, src_fx, 10, crc_st, bw1, w1, dst_fx, bw1_buf, 4)
    if (copied_crc != 10) {{ return 2 }}
    if (buf_writer_buffered(bw1_buf) != 0 || buf_writer_total_flushed(bw1) != 10) {{ return 3 }}
    if (writer_written(w1) != 10 || writer_calls(w1) < 2) {{ return 4 }}
    if (fixed_len(dst_fx) != 10 || fixed_get_byte(dst_fx, 0) != 65 || fixed_get_byte(dst_fx, 9) != 74) {{ return 5 }}
    if (crc32_finalize_hex(crc_st) != "{exp_crc_10}") {{ return 6 }}

    // 2. Seek + BufReader over short-reading ByteReader
    if (reader_seek(r1, src_fx, -1, SEEK_START()) != IO_ERR_SEEK_INVALID()) {{ return 7 }}
    if (reader_seek(r1, src_fx, 0, SEEK_END()) != 12) {{ return 8 }}
    if (reader_seek(r1, src_fx, -4, SEEK_CURRENT()) != 8 || reader_pos(r1) != 8) {{ return 9 }}
    var br = buf_reader_new()
    var br_buf = fixed_new(3)
    var br_out = List<int>.new()
    let b0 = buf_reader_read_byte(br, r1, src_fx, br_buf)
    if (b0 != 73) {{ return 10 }}
    let rrem = buf_reader_read(br, r1, src_fx, br_buf, br_out, 10)
    if (rrem < 1 || buf_reader_fill_calls(br) < 1) {{ return 11 }}

    // 3. General TeeReader + LimitReader over short-writing tee_w
    if (reader_seek(r1, src_fx, 0, SEEK_START()) != 0) {{ return 12 }}
    var lr = limit_reader_new(5)
    var tr = tee_reader_new()
    var tee_store = fixed_new(8)
    var tee_w = writer_new(2)
    var tee_out = List<int>.new()
    let tn = tee_limit_read(tr, lr, r1, src_fx, tee_w, tee_store, tee_out, 10)
    if (tn != 3 || tee_reader_total_teed(tr) != 3 || limit_reader_remaining(lr) != 2) {{ return 13 }}
    let tn2 = tee_limit_read(tr, lr, r1, src_fx, tee_w, tee_store, tee_out, 10)
    if (tn2 != 2 || limit_reader_total_read(lr) != 5 || fixed_len(tee_store) != 5) {{ return 14 }}
    if (tee_limit_read(tr, lr, r1, src_fx, tee_w, tee_store, tee_out, 10) != 0) {{ return 15 }}

    // 4. HeapStorage pipeline: LimitReader(12) -> TeeReader(SHA-256) -> BufWriter -> ByteWriter
    var r2 = reader_new(4)
    var sha_st = sha256_new()
    var dst_hp = heap_new(2, 32)
    var w2 = writer_new(3)
    var bw2 = buf_writer_new()
    var bw2_buf = fixed_new(4)
    let copied_sha = pipeline_limit_tee_sha256_bufwrite(r2, src_fx, 12, sha_st, bw2, w2, dst_hp, bw2_buf, 5)
    if (copied_sha != 12 || heap_len(dst_hp) != 12 || heap_get_byte(dst_hp, 11) != 76) {{ return 16 }}
    if (sha256_finalize_hex(sha_st) != "{exp_sha_12}") {{ return 17 }}
    if (buf_writer_close(bw2, w2, dst_hp, bw2_buf) != IO_OK()) {{ return 18 }}

    // 5. copy_all & copy_exact negative EOF test
    if (reader_seek(r2, src_fx, 0, SEEK_START()) != 0) {{ return 19 }}
    var dst_copy = fixed_new(16)
    var wc = writer_new(0)
    var bwc = buf_writer_new()
    var bwc_buf = fixed_new(4)
    if (copy_all(r2, src_fx, bwc, wc, dst_copy, bwc_buf, 5) != 12 || fixed_len(dst_copy) != 12) {{ return 20 }}
    if (reader_seek(r2, src_fx, 10, SEEK_START()) != 10) {{ return 21 }}
    var dst_exact = fixed_new(16)
    var bwe = buf_writer_new()
    var bwe_buf = fixed_new(4)
    if (copy_exact(r2, src_fx, bwe, wc, dst_exact, bwe_buf, 5, 4) != IO_ERR_UNEXPECTED_EOF()) {{ return 22 }}

    if (heap_free(dst_hp) != ALLOC_OK() || heap_check_no_leak(dst_hp) != ALLOC_OK()) {{ return 23 }}
    return 1221
}}
"#
    )
}

#[test]
fn storage_io_1220_v02_composable_io_and_digest_pipeline_av() {
    let t0 = Instant::now();
    let payload10 = b"ABCDEFGHIJ";
    let payload12 = b"ABCDEFGHIJKL";
    let src = v02_pipeline_source(&rust_crc32_hex(payload10), &rust_sha256_hex(payload12));
    let keep = &["bytes", "memstorage", "streamio", "digest", "digest_io"];

    let av_prod = compile_minimal(AssemblyBackend::Av, &src, keep);
    run_av_check(&av_prod, "v02_av", 1221);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-02 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn storage_io_1220_v02_composable_io_and_digest_pipeline_ac_pe() {
    let t0 = Instant::now();
    let payload10 = b"ABCDEFGHIJ";
    let payload12 = b"ABCDEFGHIJKL";
    let src = v02_pipeline_source(&rust_crc32_hex(payload10), &rust_sha256_hex(payload12));
    let keep = &["bytes", "memstorage", "streamio", "digest", "digest_io"];

    let ac_prod = compile_minimal(AssemblyBackend::Ac, &src, keep);
    run_ac_pe_check(&ac_prod, "v02_ac_pe", 1221);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-02 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn storage_io_1220_v03_bare_metal_zero_os_dependency_gate() {
    let t0 = Instant::now();
    let src = r#"
use std.memstorage.fixed_new
use std.memstorage.fixed_write_slice
use std.memstorage.fixed_len
use std.memstorage.fixed_get_byte
use std.streamio.reader_new
use std.streamio.writer_new
use std.streamio.buf_writer_new
use std.streamio.copy_all

fn main() int {
    var data = List<int>.new()
    data.push(1); data.push(2); data.push(3); data.push(4)
    var src_fx = fixed_new(4)
    if (fixed_write_slice(src_fx, data, 0, 4) != 4) { return 1 }
    var dst_fx = fixed_new(4)
    var r = reader_new(2)
    var w = writer_new(2)
    var bw = buf_writer_new()
    var bw_buf = fixed_new(2)
    if (copy_all(r, src_fx, bw, w, dst_fx, bw_buf, 2) != 4) { return 2 }
    if (fixed_len(dst_fx) != 4 || fixed_get_byte(dst_fx, 3) != 4) { return 3 }
    return 1222
}
"#;
    // 1. Default assembly must pull ZERO sys.* modules
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "bare-metal memstorage+streamio assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Minimal AC PE (ONLY memstorage + streamio) + PE import audit
    let ac_prod = compile_minimal(AssemblyBackend::Ac, src, &["memstorage", "streamio"]);
    run_ac_pe_check(&ac_prod, "v03_bare_metal_pe", 1222);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-03 bare-metal gate PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 bare-metal exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn storage_io_1220_v03_three_backend_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let payload10 = b"ABCDEFGHIJ";
    let payload12 = b"ABCDEFGHIJKL";
    let src = v02_pipeline_source(&rust_crc32_hex(payload10), &rust_sha256_hex(payload12));
    let keep = &["bytes", "memstorage", "streamio", "digest", "digest_io"];

    let prod = compile_minimal(AssemblyBackend::A2R, &src, keep);
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "storage_io_1220",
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
    let exe = bdir.join("storage_io_1220.exe");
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
    assert!(text.contains("value:1221"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[storage_io_1220] V-03 A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 A2R exceeded 10s: {elapsed:.3}s");
}
