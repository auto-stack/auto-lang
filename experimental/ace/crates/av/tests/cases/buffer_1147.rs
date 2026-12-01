//! PLAN-1147 T-03 — byte buffers, checked ranges and bulk byte writes
//! (`std.buffer`, `stdlib/ace/sys/buffer.at`): the AC-01 / V-01 cases.
//!
//! ONE Auto source (the `PROGRAM` text below) runs on every end. `main`
//! runs the 22 checks in order and appends a `name=code` line per check to
//! a results file (the only output channel the sys-platform lane has on
//! every end); each leg reads the file back and compares every line with a
//! hand-set oracle:
//!   * AV — fast group (`ace-av`): the checks without a bulk payload in
//!     one leg, the two bulk checks in a second (the 64 KiB payload costs
//!     AV interpreter steps);
//!   * A2R (real `rustc`) and A2PY (real Python) — explicit
//!     `ace-toolchain` whitelist.
//!
//! A check packs up to three small facts into one `int`
//! (`((a + 100) * 1000 + (b + 100)) * 1000 + (c + 100)`), so every expected
//! value below is derived by hand from the contract, not from the program.
//!
//! What a wrong implementation must fail:
//!   * bounds checked AFTER the store  -> `oob`, `bulk_short`, `range_bad`
//!     read the bytes back after every rejected call;
//!   * generation ignored              -> `stale_reset`, `stale_realloc`,
//!     `cross_buffer` (a range of buffer A handed to buffer B is refused
//!     because the epoch is a session-wide number);
//!   * byte domain checked lazily      -> `badval`, `bulk_short`;
//!   * varint classes merged           -> `varint_trunc` / `_overflow` /
//!     `_overlong` assert three distinct codes and an unmoved cursor.
//!
//! Scope notes (recorded, not hidden): the AC native lane gets the
//! named-unsupported stub for the eight ledger ops (see
//! `native/src/platform_io.rs::BUF_1147_KINDS`); the legacy A2R runtime
//! keeps regions and file handles in separate tables whose numbers overlap,
//! so the `foreign` check runs FIRST in the whole-run order (no region is
//! live yet, so a file handle cannot alias a buffer number there).

#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn grants() -> Vec<String> {
    // The assembled sys set declares the whole sys973 family (std.syscommon
    // / std.sysplat_win pull io, mem, file, path, env, clock, entropy and
    // process imports), so the run grants the same set the T-01 probes did.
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
    ]
}

/// A pid-less scratch directory (recreated at every test entry). The data
/// directory is part of the Auto source text, so a stable path keeps the
/// source — and with it the A2X store identity — identical between runs.
fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/buf1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Removes a scratch directory; `BUF1147_KEEP` keeps it (and prints it)
/// so a failing leg's generated program can be inspected.
fn cleanup(p: &std::path::Path) {
    if std::env::var_os("BUF1147_KEEP").is_some() {
        eprintln!("[buffer_1147] KEEP {}", p.display());
        return;
    }
    let _ = std::fs::remove_dir_all(p);
}

fn fwd(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

const USE: &str = "use std.buffer.create\nuse std.buffer.capacity\nuse std.buffer.length\nuse std.buffer.cursor\nuse std.buffer.epoch\nuse std.buffer.set_cursor\nuse std.buffer.set_length\nuse std.buffer.reset\nuse std.buffer.free\nuse std.buffer.read_u8\nuse std.buffer.write_u8\nuse std.buffer.read_bytes\nuse std.buffer.write_bytes\nuse std.buffer.get_u8\nuse std.buffer.put_u8\nuse std.buffer.get_u16le\nuse std.buffer.get_u16be\nuse std.buffer.put_u16le\nuse std.buffer.put_u16be\nuse std.buffer.get_u32le\nuse std.buffer.get_u32be\nuse std.buffer.put_u32le\nuse std.buffer.put_u32be\nuse std.buffer.get_u64le\nuse std.buffer.get_u64be\nuse std.buffer.put_u64le\nuse std.buffer.put_u64be\nuse std.buffer.get_varint\nuse std.buffer.put_varint\nuse std.buffer.range_open\nuse std.buffer.range_read_u8\nuse std.buffer.range_write_u8\nuse std.buffer.range_read_bytes\nuse std.buffer.range_write_bytes\nuse std.sysplat_win.pf_open\nuse std.sysplat_win.pf_close\nuse std.sysplat_win.pf_write_some\nuse std.sysplat_win.buf_alloc\nuse std.sysplat_win.buf_free\nuse std.sysplat_win.OPEN_WRITE\nuse std.sysplat_win.OPEN_CREATE\nuse std.sysplat_win.OPEN_TRUNCATE\nuse std.syscommon.from_i64\nuse std.syscommon.encode_into\n";

/// `{DIR}` = the test's scratch directory, `{SEL}` = the check subset.
const PROGRAM: &str = r#"// ---- test helpers -----------------------------------------------------------
fn pack3(a int, b int, c int) int {
    return ((a + 100) * 1000 + (b + 100)) * 1000 + (c + 100)
}

fn bytes2(a int, b int) List<int> {
    var xs = List<int>.new()
    xs.push(a)
    xs.push(b)
    return xs.move
}

fn bytes4(a int, b int, c int, d int) List<int> {
    var xs = List<int>.new()
    xs.push(a)
    xs.push(b)
    xs.push(c)
    xs.push(d)
    return xs.move
}

// Fold one packed triple into a check's result. Every check returns
// fd(fd(0, triple_1), triple_2).. (i64 arithmetic reduced mod 2^31-1, so
// the result is always a non-negative int); the Rust oracle folds the same
// hand-set triples.
fn fd(acc int, code int) int {
    let a i64 = acc.to(i64)
    let c i64 = code.to(i64)
    return ((a * 1000003i64 + c) % 2147483647i64).to(i32)
}

// First index where the storage [off, off + data.len()) differs from data, or -1.
fn expect(h int, off int, data List<int>) int {
    let back = List<int>.new()
    let r = read_bytes(h, off, data.len(), back)
    if (r != data.len()) {
        return -2
    }
    var i = 0
    var bad = -1
    for (i < data.len()) {
        if (back.get(i) != data.get(i)) {
            bad = i
        }
        i = i + 1
    }
    return bad
}

fn ok64(v i64, want i64) int {
    if (v == want) {
        return 1
    }
    return 0
}

// The 64 KiB payload byte: NUL, 0xFF and broken UTF-8 lead/continuation
// bytes (0xC0, 0x80) sprinkled over an i % 251 walk.
fn rule(i int) int {
    var b = i % 251
    if (i % 97 == 0) {
        b = 0
    }
    if (i % 89 == 0) {
        b = 255
    }
    if (i % 83 == 0) {
        b = 192
    }
    if (i % 79 == 0) {
        b = 128
    }
    return b
}

fn fill_payload(out List<int>, n int) int {
    var i = 0
    for (i < n) {
        out.push(rule(i))
        i = i + 1
    }
    return n
}

// First index in [off, off + n) whose storage byte differs from rule(index).
fn expect_rule(h int, off int, n int) int {
    let back = List<int>.new()
    let r = read_bytes(h, off, n, back)
    if (r != n) {
        return -2
    }
    var i = 0
    var bad = -1
    for (i < n) {
        if (back.get(i) != rule(off + i)) {
            bad = i
        }
        i = i + 1
    }
    return bad
}

// Nine 0xFF groups followed by one more byte `cap`.
fn big(cap int, bytes List<int>) List<int> {
    var xs = List<int>.new()
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(255)
    xs.push(cap)
    return xs.move
}

// ---- checks ---------------------------------------------------------------------

// A file handle is a foreign instance: every buffer entry point refuses it
// by name (-3), `free` does NOT release it (the later close succeeds).
fn chk_foreign(path Str) int {
    let fh = pf_open(path, OPEN_WRITE() + OPEN_CREATE())
    if (fh < 0) {
        return 9000 - fh
    }
    let a = capacity(fh)
    let b = read_u8(fh, 0)
    let c = range_open(fh, 0, 1)
    let d = free(fh)
    let e = pf_close(fh)
    return fd(fd(0, pack3(1, a, b)), pack3(c, d, e))
}

// An empty buffer: capacity fixed, length 0, cursor 0, every byte reads 0.
fn chk_empty() int {
    let h = create(16)
    if (h < 0) {
        return 9100 - h
    }
    let r = fd(fd(0, pack3(capacity(h), length(h), cursor(h))), pack3(read_u8(h, 0), read_u8(h, 15), read_u8(h, 7)))
    let x = free(h)
    return fd(r, x)
}

// NUL and 0xFF are ordinary bytes; length is explicit.
fn chk_nul_ff() int {
    let h = create(16)
    if (h < 0) {
        return 9200 - h
    }
    let w1 = write_u8(h, 3, 0)
    let w2 = write_u8(h, 4, 255)
    let sl = set_length(h, 5)
    let r = fd(fd(0, pack3(w1, w2, read_u8(h, 4))), pack3(sl, length(h), cursor(h)))
    let x = free(h)
    return fd(r, x)
}

// Out-of-bounds writes and reads are refused; the bytes are unchanged.
fn chk_oob() int {
    let h = create(16)
    if (h < 0) {
        return 9300 - h
    }
    let a = write_u8(h, 16, 1)
    let b = read_u8(h, 16)
    let c = write_u8(h, -1, 1)
    let e = expect(h, 0, bytes4(0, 0, 0, 0))
    let r = fd(fd(0, pack3(a, b, c)), pack3(e, read_u8(h, 0), read_u8(h, 5)))
    let x = free(h)
    return fd(r, x)
}

// A value outside 0..255 is refused before anything is stored.
fn chk_badval() int {
    let h = create(16)
    if (h < 0) {
        return 9400 - h
    }
    let a = write_u8(h, 0, 256)
    let b = write_u8(h, 0, -1)
    let e = expect(h, 0, bytes4(0, 0, 0, 0))
    let r = fd(fd(0, pack3(a, b, read_u8(h, 0))), pack3(e, write_u8(h, 2, 255), read_u8(h, 2)))
    let x = free(h)
    return fd(r, x)
}

// Bad arguments: non-positive capacity, length past the capacity, a cursor
// past the length, and numbers that are no handle at all (-2).
fn chk_badarg() int {
    let h = create(16)
    if (h < 0) {
        return 9500 - h
    }
    let r = fd(0, pack3(create(0), create(-5), set_length(h, 17)))
    let r1 = fd(r, pack3(set_cursor(h, 6), cursor(h), set_cursor(h, 5)))
    let r2 = fd(r1, pack3(capacity(99999), read_u8(99999, 0), free(99999)))
    let x = free(h)
    return fd(r2, x)
}

// A shrinking set_length zeroes exactly the vacated tail [4, 5): after the
// re-growth byte 4 is 0 again, while byte 5 (written beyond the old length)
// keeps its value.
fn chk_shrink() int {
    let h = create(16)
    if (h < 0) {
        return 9600 - h
    }
    let w = write_bytes(h, 0, bytes4(1, 2, 3, 4))
    let w5 = write_u8(h, 5, 7)
    let a = set_length(h, 5)
    let b = set_length(h, 4)
    let c = set_length(h, 6)
    let e = expect(h, 4, bytes4(0, 7, 0, 0))
    let r = fd(fd(0, pack3(w, w5, a)), pack3(b, c, e))
    let x = free(h)
    return fd(r, x)
}

// Byte patterns of u16/u32/u64 in both orders, written at the cursor.
fn chk_endian_bytes() int {
    let h = create(40)
    if (h < 0) {
        return 9700 - h
    }
    let a = put_u16le(h, 4660)
    let b = put_u16be(h, 4660)
    let c = put_u32le(h, 2309737967i64)
    let d = put_u32be(h, 2309737967i64)
    let e = put_u64le(h, 81985529216486895i64)
    let g = put_u64be(h, 81985529216486895i64)
    if (a + b + c + d + e + g != 0) {
        return 9750 + a
    }
    var want = List<int>.new()
    want.push(52)
    want.push(18)
    want.push(18)
    want.push(52)
    want.push(239)
    want.push(205)
    want.push(171)
    want.push(137)
    want.push(137)
    want.push(171)
    want.push(205)
    want.push(239)
    want.push(239)
    want.push(205)
    want.push(171)
    want.push(137)
    want.push(103)
    want.push(69)
    want.push(35)
    want.push(1)
    want.push(1)
    want.push(35)
    want.push(69)
    want.push(103)
    want.push(137)
    want.push(171)
    want.push(205)
    want.push(239)
    let r = fd(0, pack3(cursor(h), length(h), expect(h, 0, want)))
    let x = free(h)
    return fd(r, x)
}

// The same values read back in both orders advance the cursor by the width.
fn chk_endian_get() int {
    let h = create(40)
    if (h < 0) {
        return 9800 - h
    }
    let a = put_u16le(h, 4660)
    let b = put_u16be(h, 4660)
    let c = put_u32le(h, 2309737967i64)
    let d = put_u32be(h, 2309737967i64)
    let e = put_u64le(h, 81985529216486895i64)
    let g = put_u64be(h, 81985529216486895i64)
    if (a + b + c + d + e + g != 0) {
        return 9850 + a
    }
    let sc = set_cursor(h, 0)
    let r = fd(0, pack3(sc, get_u16le(h) - 4660, get_u16be(h) - 4660))
    let r2 = fd(r, pack3(ok64(get_u32le(h), 2309737967i64), ok64(get_u32be(h), 2309737967i64), cursor(h)))
    let r3 = fd(r2, pack3(ok64(get_u64le(h), 81985529216486895i64), ok64(get_u64be(h), 81985529216486895i64), cursor(h)))
    let x = free(h)
    return fd(r3, x)
}

// Reader/writer edges at the end of the length, values that do not fit
// their width, and the largest u64.
fn chk_cursor_edge() int {
    let h = create(40)
    if (h < 0) {
        return 9900 - h
    }
    let a = put_u64le(h, 1i64)
    let b = put_u64be(h, 2i64)
    let c = put_u32le(h, 3i64)
    if (a + b + c != 0) {
        return 9950 + a
    }
    // cursor = length = 20: no value fits.
    let r = fd(fd(0, pack3(get_u8(h), get_u16le(h), cursor(h))), pack3(get_u32le(h).to(i32), get_u64be(h).to(i32), cursor(h)))
    // values that do not fit their width leave the cursor alone.
    let r3 = fd(r, pack3(put_u32le(h, 4294967296i64), put_u16le(h, 65536), put_u8(h, 256)))
    let r4 = fd(r3, pack3(put_u64le(h, 9223372036854775807i64), put_u32be(h, 4294967295i64), cursor(h) - 28))
    // a reader at 24 has 4 bytes inside the length: the u32 fits, the u64
    // (28 + 8 > 32) does not.
    let sc = set_cursor(h, 24)
    let r5 = fd(r4, pack3(sc, ok64(get_u32be(h), 4294967167i64), get_u64le(h).to(i32)))
    let r6 = fd(r5, pack3(cursor(h), get_u16le(h) - 65535, get_u8(h)))
    let x = free(h)
    return fd(r6, x)
}

// Minimal LEB128 byte patterns for 0, 127, 128, 300, 16383, 16384, 2^32 and
// 2^63-1 = FF x8 7F (25 bytes).
fn chk_varint_put() int {
    let h = create(64)
    if (h < 0) {
        return 11000 - h
    }
    let a = put_varint(h, 0i64)
    let b = put_varint(h, 127i64)
    let c = put_varint(h, 128i64)
    let d = put_varint(h, 300i64)
    let e = put_varint(h, 16383i64)
    let g = put_varint(h, 16384i64)
    let k = put_varint(h, 4294967296i64)
    let m = put_varint(h, 9223372036854775807i64)
    if (a + b + c + d + e + g + k + m != 0) {
        return 11050 + a
    }
    var want = List<int>.new()
    want.push(0)
    want.push(127)
    want.push(128)
    want.push(1)
    want.push(172)
    want.push(2)
    want.push(255)
    want.push(127)
    want.push(128)
    want.push(128)
    want.push(1)
    want.push(128)
    want.push(128)
    want.push(128)
    want.push(128)
    want.push(16)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(255)
    want.push(127)
    let r = fd(0, pack3(cursor(h), length(h), expect(h, 0, want)))
    let x = free(h)
    return fd(r, x)
}

// The same eight values read back; the cursor lands on the length.
fn chk_varint_get() int {
    let h = create(64)
    if (h < 0) {
        return 12000 - h
    }
    let a = put_varint(h, 0i64)
    let b = put_varint(h, 127i64)
    let c = put_varint(h, 128i64)
    let d = put_varint(h, 300i64)
    let e = put_varint(h, 16383i64)
    let g = put_varint(h, 16384i64)
    let k = put_varint(h, 4294967296i64)
    let m = put_varint(h, 9223372036854775807i64)
    if (a + b + c + d + e + g + k + m != 0) {
        return 12050 + a
    }
    let sc = set_cursor(h, 0)
    let g1 = get_varint(h)
    let g2 = get_varint(h)
    let g3 = get_varint(h)
    let g4 = get_varint(h)
    let g5 = get_varint(h)
    let g6 = get_varint(h)
    let g7 = get_varint(h)
    let g8 = get_varint(h)
    let ok = ok64(g1, 0i64) + ok64(g2, 127i64) + ok64(g3, 128i64) + ok64(g4, 300i64) + ok64(g5, 16383i64) + ok64(g6, 16384i64) + ok64(g7, 4294967296i64) + ok64(g8, 9223372036854775807i64)
    let r = fd(0, pack3(sc + ok, cursor(h), length(h)))
    let x = free(h)
    return fd(r, x)
}

// A continuation that runs past the LENGTH is truncation (-21); the cursor
// does not move.
fn chk_varint_trunc() int {
    let h = create(16)
    if (h < 0) {
        return 13000 - h
    }
    let a = put_varint(h, 300i64)
    let b = set_length(h, 1)
    let c = set_cursor(h, 0)
    let g1 = get_varint(h)
    let r = fd(0, pack3(g1.to(i32), cursor(h), length(h)))
    let w = write_bytes(h, 0, bytes4(255, 255, 255, 255))
    let b2 = set_length(h, 3)
    let c2 = set_cursor(h, 0)
    let g2 = get_varint(h)
    let r2 = fd(r, pack3(g2.to(i32), cursor(h), a + b + c + w + b2 + c2 - 4))
    let x = free(h)
    return fd(r2, x)
}

// FF x9 is 2^63-1, the largest representable value (accepted); any 10th
// byte is overflow (-22), cursor unchanged.
fn chk_varint_overflow() int {
    let h = create(16)
    if (h < 0) {
        return 14000 - h
    }
    let p = put_varint(h, 9223372036854775807i64)
    let c0 = set_cursor(h, 0)
    let g0 = get_varint(h)
    let r = fd(0, pack3(ok64(g0, 9223372036854775807i64), cursor(h), p + c0 + length(h) - 9))
    let w1 = write_bytes(h, 0, big(1, List<int>.new()))
    let l1 = set_length(h, 10)
    let c1 = set_cursor(h, 0)
    let g1 = get_varint(h)
    let r1 = fd(r, pack3(g1.to(i32), cursor(h), w1 + l1 + c1 - 10))
    let w2 = write_bytes(h, 0, big(130, List<int>.new()))
    let l2 = set_length(h, 10)
    let c2 = set_cursor(h, 0)
    let g2 = get_varint(h)
    let r2 = fd(r1, pack3(g2.to(i32), cursor(h), w2 + l2 + c2 - 10))
    let x = free(h)
    return fd(r2, x)
}

// A 10-byte form ending in an empty group is overlong (-23), not
// overflow; a single
// 0x00 stays the minimal encoding of zero.
fn chk_varint_overlong() int {
    let h = create(16)
    if (h < 0) {
        return 15000 - h
    }
    let w1 = write_bytes(h, 0, bytes4(128, 0, 128, 128))
    let l1 = set_length(h, 2)
    let c1 = set_cursor(h, 0)
    let g1 = get_varint(h)
    let l2 = set_length(h, 4)
    let w2 = write_bytes(h, 1, bytes4(128, 0, 0, 0))
    let c2 = set_cursor(h, 0)
    let g2 = get_varint(h)
    let r = fd(0, pack3(g1.to(i32), g2.to(i32), cursor(h)))
    let w3 = write_bytes(h, 0, big(0, List<int>.new()))
    let l3 = set_length(h, 10)
    let c3 = set_cursor(h, 0)
    let g3 = get_varint(h)
    // a single 0x00 IS the minimal encoding of zero.
    let c4 = set_cursor(h, 9)
    let g4 = get_varint(h)
    let r2 = fd(r, pack3(g3.to(i32), g4.to(i32), cursor(h)))
    let x = free(h)
    return fd(r2, x)
}

// 64 KiB of NUL / 0xFF / broken UTF-8 bytes written with the bulk entry and
// read back byte-exact.
fn chk_bulk64k() int {
    var payload = List<int>.new()
    let built = fill_payload(payload, 65536)
    let h = create(65536)
    if (h < 0) {
        return 16000 - h
    }
    let w = write_bytes(h, 0, payload)
    let sl = set_length(h, 65536)
    let back = List<int>.new()
    let r = read_bytes(h, 0, 65536, back)
    var mism = 0
    var i = 0
    for (i < 65536) {
        if (back.get(i) != payload.get(i)) {
            mism = mism + 1
        }
        i = i + 1
    }
    let rr = fd(0, pack3(built - 65535, w - 65535, r - 65535))
    let r2 = fd(rr, pack3(mism, back.len() / 65536, sl))
    let x = free(h)
    return fd(r2, x)
}

// The bulk entry never writes partially: a window past the capacity, or
// one bad byte anywhere in the list, refuses the whole call; a full write
// returns exactly its count (a 4 KiB rule payload in a 4096-byte buffer).
fn chk_bulk_short() int {
    var payload = List<int>.new()
    let built = fill_payload(payload, 4096)
    let h = create(4096)
    if (h < 0) {
        return 17000 - h
    }
    let w = write_bytes(h, 0, payload)
    let sl = set_length(h, 4096)
    let r = fd(0, pack3(w - 4095, built - 4095, sl))
    // a window past the capacity: refused whole.
    let a = write_bytes(h, 4095, bytes2(1, 2))
    let e1 = expect_rule(h, 4090, 6)
    // a byte out of the domain in the MIDDLE of the list: refused whole.
    let b = write_bytes(h, 10, bytes4(rule(10), 300, rule(12), 0))
    let r2 = fd(r, pack3(a, e1, b))
    let e2 = expect_rule(h, 10, 3)
    // a full write returns the count; the tail bytes are visible.
    let c = write_bytes(h, 4094, bytes2(7, 8))
    let r3 = fd(r2, pack3(e2, c, read_u8(h, 4095)))
    let d = write_bytes(h, 4096, List<int>.new())
    let e = write_bytes(h, 4097, List<int>.new())
    let g = write_bytes(h, -1, List<int>.new())
    let r4 = fd(r3, pack3(d, e, g))
    let k = write_bytes(h, 4095, bytes2(1, 2))
    // [4080, 4094) still holds the payload; the last two bytes are 7, 8.
    let m = expect_rule(h, 4080, 14)
    let r5 = fd(r4, pack3(k, m, read_u8(h, 4095) - 7))
    let x = free(h)
    return fd(r5, x)
}

// A 16-byte buffer holding [10, 11, 12, 13, 14] with length 5.
fn fresh5() int {
    let h = create(16)
    if (h < 0) {
        return -900
    }
    let w = write_bytes(h, 0, bytes4(10, 11, 12, 13))
    let w5 = write_u8(h, 4, 14)
    let sl = set_length(h, 5)
    if (w + w5 + sl != 4) {
        return -901
    }
    return h
}

// Ranges read and write inside their window; a whole-range byte write and
// a single-byte write at the window's end land where expected.
fn chk_range_ok() int {
    let h = fresh5()
    if (h < 0) {
        return 18000 + h
    }
    let e = range_open(h, 0, 5)
    let r = fd(0, pack3(range_read_u8(h, e, 0, 5, 4), range_read_u8(h, e, 1, 3, 0) - 11, range_read_u8(h, e, 5, 0, 0)))
    let b = range_write_u8(h, e, 1, 3, 1, 77)
    let r2 = fd(r, pack3(b, range_write_u8(h, e, 1, 3, 0, 300), read_u8(h, 2)))
    let out = List<int>.new()
    let d = range_read_bytes(h, e, 1, 4, out)
    let g = range_write_bytes(h, e, 0, 4, bytes4(20, 21, 22, 23))
    let r3 = fd(r2, pack3(d, g, range_write_u8(h, e, 4, 1, 0, 24)))
    let r4 = fd(r3, pack3(expect(h, 0, bytes4(20, 21, 22, 23)), read_u8(h, 3), length(h)))
    let x = free(h)
    return fd(r4, x)
}

// Boundary and index violations of a range are refused with the bytes
// unchanged: windows past the length, a negative offset, an index equal to
// the window, a byte list of the wrong size or with a bad byte.
fn chk_range_bad() int {
    let h = fresh5()
    if (h < 0) {
        return 19000 + h
    }
    let e = range_open(h, 0, 5)
    let r = fd(0, pack3(range_open(h, 0, 6), range_open(h, 6, 0), range_open(h, -1, 1)))
    let r2 = fd(r, pack3(range_open(h, 2, 3) - e, range_read_u8(h, e, 0, 5, 5), range_read_u8(h, e, 0, 5, -1)))
    let a = range_write_u8(h, e, 1, 3, 3, 5)
    let b = range_write_u8(h, e, 0, 5, 5, 5)
    let c = range_write_bytes(h, e, 0, 5, bytes4(1, 2, 3, 0))
    let r3 = fd(r2, pack3(a, b, c))
    let g = range_write_bytes(h, e, 0, 2, bytes2(1, 300))
    let e1 = expect(h, 0, bytes4(10, 11, 12, 13))
    let r4 = fd(r3, pack3(g, e1, read_u8(h, 4) - 14))
    let out = List<int>.new()
    let r5 = fd(r4, pack3(range_write_bytes(h, e, 0, 2, bytes4(1, 2, 3, 4)), range_read_bytes(h, e, 0, 6, out), out.len()))
    let x = free(h)
    return fd(r5, x)
}

// After `reset` the handle is reusable under a new generation; every range
// of the old generation is refused by name (-12) and changes nothing.
// After `reset` the handle is reusable under a new generation; every range
// of the old generation is refused by name (-12) and changes nothing: the
// bytes are zero, the length is 0, and a range of the NEW generation works.
fn chk_stale_reset() int {
    let h = fresh5()
    if (h < 0) {
        return 20000 + h
    }
    let e1 = range_open(h, 0, 5)
    let rs = reset(h)
    let e2 = epoch(h)
    var bumped = 0
    if (e2 != e1) {
        bumped = 1
    }
    let a = range_read_u8(h, e1, 0, 5, 0)
    let r = fd(0, pack3(rs, bumped, a))
    let b = range_write_u8(h, e1, 0, 5, 0, 9)
    let c = range_write_bytes(h, e1, 0, 5, bytes4(1, 2, 3, 4))
    let r2 = fd(r, pack3(b, c, length(h)))
    let r3 = fd(r2, pack3(read_u8(h, 0), read_u8(h, 2), read_u8(h, 4)))
    let w = write_bytes(h, 0, bytes4(1, 2, 3, 0))
    let sl = set_length(h, 3)
    let e3 = range_open(h, 0, 3)
    let d = range_read_u8(h, e1, 0, 3, 2)
    let g = range_read_u8(h, e3, 0, 3, 2)
    let r4 = fd(r3, pack3(w + sl - 4, d, g))
    let x = free(h)
    return fd(r4, x)
}

// After `free` the handle and its ranges are "already released" (-6), a
// second free too; a buffer allocated afterwards — possibly the SAME
// number — is another generation: the old range is stale (-12) and the new
// buffer's bytes are intact.
fn chk_stale_realloc() int {
    let h = create(8)
    if (h < 0) {
        return 21000 - h
    }
    let w = write_bytes(h, 0, bytes4(5, 6, 7, 8))
    let sl = set_length(h, 4)
    let e = range_open(h, 0, 4)
    let fr = free(h)
    let a = range_read_u8(h, e, 0, 4, 0)
    let b = read_u8(h, 0)
    let r = fd(0, pack3(w + sl + fr - 4, a, b))
    let r2 = fd(r, pack3(capacity(h), free(h), range_open(h, 0, 0)))
    let h8 = create(8)
    if (h8 < 0) {
        return 21500 - h8
    }
    let w8 = write_bytes(h8, 0, bytes4(9, 10, 11, 12))
    let sl8 = set_length(h8, 4)
    let c = range_read_u8(h8, e, 0, 4, 0)
    let d = range_write_u8(h8, e, 0, 4, 0, 1)
    let e8 = expect(h8, 0, bytes4(9, 10, 11, 12))
    let r3 = fd(r2, pack3(c, d, e8))
    let r4 = fd(r3, pack3(w8 + sl8 - 4, read_u8(h8, 0), range_read_u8(h8, range_open(h8, 0, 4), 0, 4, 3)))
    let x = free(h8)
    return fd(r4, x)
}

// A range of buffer A handed to buffer B (or with a forged epoch) is a
// wrong instance: refused (-12), B's bytes unchanged.
fn chk_cross_buffer() int {
    let a = create(8)
    let b = create(8)
    if (a < 0) {
        return 22000 - a
    }
    if (b < 0) {
        return 22100 - b
    }
    let wa = write_bytes(a, 0, bytes4(1, 2, 3, 4))
    let wb = write_bytes(b, 0, bytes4(1, 2, 3, 4))
    let la = set_length(a, 4)
    let lb = set_length(b, 4)
    let ea = range_open(a, 0, 4)
    let eb = range_open(b, 0, 4)
    let x = range_read_u8(b, ea, 0, 4, 0)
    let y = range_write_u8(b, ea, 0, 4, 0, 9)
    let e = expect(b, 0, bytes4(1, 2, 3, 4))
    let r = fd(0, pack3(wa + wb + la + lb - 8, x, y))
    let r2 = fd(r, pack3(e, range_read_u8(b, eb, 0, 4, 1), range_read_u8(a, ea, 0, 4, 3)))
    let r3 = fd(r2, pack3(range_read_u8(a, ea + 1, 0, 4, 0), range_read_u8(a, 0, 0, 4, 0), range_read_u8(a, -5, 0, 4, 0)))
    return r3
}

// ---- driver -----------------------------------------------------------------

// One results line `name=code` appended to the results file (every leg
// reads the file back).
fn report(out int, name Str, code int) int {
    let region = buf_alloc(96)
    if (region < 0) {
        return region
    }
    // `encode_into` returns 0 (not a byte count): the length is the UTF-8
    // size of the line, and the text expression is passed exactly once.
    let n = name.len_bytes() + from_i64(code.to(i64)).len_bytes() + 2
    let e = encode_into(name + "=" + from_i64(code.to(i64)) + "\n", region, 0)
    if (e < 0) {
        let x0 = buf_free(region)
        return e + x0
    }
    let w = pf_write_some(out, region, 0, n)
    let x = buf_free(region)
    return w - x - n
}

fn PATH() Str {
    return "{DIR}/foreign.bin"
}

fn OUT_PATH() Str {
    return "{DIR}/results.txt"
}

// 0 = every check (A2R / A2PY); 1 = the value / byte-domain / cursor and
// the range checks; 2 = the two bulk checks plus the range checks (the
// AV legs split the 64 KiB payload off into its own run).
fn SEL() int {
    return {SEL}
}

fn main() int {
    let out = pf_open(OUT_PATH(), OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (out < 0) {
        return 900 - out
    }
    var acc = 0
    if (SEL() != 2) {
        acc = acc + report(out, "foreign", chk_foreign(PATH()))
        acc = acc + report(out, "empty", chk_empty())
        acc = acc + report(out, "nul_ff", chk_nul_ff())
        acc = acc + report(out, "oob", chk_oob())
        acc = acc + report(out, "badval", chk_badval())
        acc = acc + report(out, "badarg", chk_badarg())
        acc = acc + report(out, "shrink", chk_shrink())
        acc = acc + report(out, "endian_bytes", chk_endian_bytes())
        acc = acc + report(out, "endian_get", chk_endian_get())
        acc = acc + report(out, "cursor_edge", chk_cursor_edge())
        acc = acc + report(out, "varint_put", chk_varint_put())
        acc = acc + report(out, "varint_get", chk_varint_get())
        acc = acc + report(out, "varint_trunc", chk_varint_trunc())
        acc = acc + report(out, "varint_overflow", chk_varint_overflow())
        acc = acc + report(out, "varint_overlong", chk_varint_overlong())
    }
    if (SEL() != 1) {
        acc = acc + report(out, "bulk64k", chk_bulk64k())
        acc = acc + report(out, "bulk_short", chk_bulk_short())
    }
    acc = acc + report(out, "range_ok", chk_range_ok())
    acc = acc + report(out, "range_bad", chk_range_bad())
    acc = acc + report(out, "stale_reset", chk_stale_reset())
    acc = acc + report(out, "stale_realloc", chk_stale_realloc())
    acc = acc + report(out, "cross_buffer", chk_cross_buffer())
    let c = pf_close(out)
    return acc + c
}
"#;

/// The check names in driver order.
const CHECKS: [&str; 22] = [
    "foreign",
    "empty",
    "nul_ff",
    "oob",
    "badval",
    "badarg",
    "shrink",
    "endian_bytes",
    "endian_get",
    "cursor_edge",
    "varint_put",
    "varint_get",
    "varint_trunc",
    "varint_overflow",
    "varint_overlong",
    "bulk64k",
    "bulk_short",
    "range_ok",
    "range_bad",
    "stale_reset",
    "stale_realloc",
    "cross_buffer",
];

/// The program's pack rule.
fn p3(a: i64, b: i64, c: i64) -> i64 {
    ((a + 100) * 1000 + (b + 100)) * 1000 + (c + 100)
}

/// The program's fold rule (`fd` in the Auto source).
fn fd(acc: i64, code: i64) -> i64 {
    (acc * 1_000_003 + code) % 2_147_483_647
}

/// Hand-set oracles: the packed triples of each check in evaluation order
/// (a bare `0` is a trailing `free` that must succeed), folded like the
/// program does. See the matching `chk_*` in `PROGRAM` for the facts.
fn oracle(name: &str) -> i64 {
    let triples: &[i64] = match name {
        // capacity(file) = -3, read_u8(file) = -3; range_open = -3,
        // free = -3 (not released), close = 0.
        "foreign" => &[p3(1, -3, -3), p3(-3, -3, 0)],
        "empty" => &[p3(16, 0, 0), p3(0, 0, 0), 0],
        "nul_ff" => &[p3(0, 0, 255), p3(0, 5, 0), 0],
        "oob" => &[p3(-4, -4, -4), p3(-1, 0, 0), 0],
        "badval" => &[p3(-7, -7, 0), p3(-1, 0, 255), 0],
        "badarg" => &[p3(-4, -4, -4), p3(-4, 0, -4), p3(-2, -2, -2), 0],
        // the vacated byte 4 is zero again (mismatch scan starts clean at
        // [4, 5) = 0, 7): expect reports -1.
        "shrink" => &[p3(4, 0, 0), p3(0, 0, -1), 0],
        "endian_bytes" => &[p3(28, 28, -1), 0],
        "endian_get" => &[p3(0, 0, 0), p3(1, 1, 12), p3(1, 1, 28), 0],
        "cursor_edge" => &[
            p3(-4, -4, 20),
            p3(-4, -4, 20),
            p3(-4, -4, -7),
            p3(0, 0, 4),
            p3(0, 1, -4),
            p3(28, 0, 255),
            0,
        ],
        "varint_put" => &[p3(25, 25, -1), 0],
        "varint_get" => &[p3(8, 25, 25), 0],
        "varint_trunc" => &[p3(-21, 0, 1), p3(-21, 0, 0), 0],
        "varint_overflow" => &[p3(1, 9, 0), p3(-22, 0, 0), p3(-22, 0, 0), 0],
        "varint_overlong" => &[p3(-23, -23, 0), p3(-23, 0, 10), 0],
        "bulk64k" => &[p3(1, 1, 1), p3(0, 1, 0), 0],
        "bulk_short" => &[
            p3(1, 1, 0),
            p3(-4, -1, -7),
            p3(-1, 2, 8),
            p3(0, -4, -4),
            p3(-4, -1, 1),
            0,
        ],
        "range_ok" => &[p3(14, 0, -4), p3(0, -7, 77), p3(4, 4, 0), p3(-1, 23, 5), 0],
        "range_bad" => &[
            p3(-4, -4, -4),
            p3(0, -4, -4),
            p3(-4, -4, -4),
            p3(-7, -1, 0),
            p3(-4, -4, 0),
            0,
        ],
        "stale_reset" => &[
            p3(0, 1, -12),
            p3(-12, -12, 0),
            p3(0, 0, 0),
            p3(0, -12, 3),
            0,
        ],
        "stale_realloc" => &[
            p3(0, -6, -6),
            p3(-6, -6, -6),
            p3(-12, -12, -1),
            p3(0, 9, 12),
            0,
        ],
        "cross_buffer" => &[p3(0, -12, -12), p3(-1, 2, 4), p3(-12, -12, -12)],
        _ => panic!("no oracle for {name}"),
    };
    triples.iter().fold(0, |acc, code| fd(acc, *code))
}

fn source(dir: &str, sel: i32) -> String {
    format!(
        "{USE}{}",
        PROGRAM
            .replace("{SEL}", &sel.to_string())
            .replace("{DIR}", dir)
    )
}

/// The check names a selector writes, in driver order.
/// The range checks run under EVERY selector: the bulk leg needs them to stay
/// cheap while still proving the generation and foreignness rejections.
const RANGE_CHECKS: [&str; 5] = [
    "range_ok",
    "range_bad",
    "stale_reset",
    "stale_realloc",
    "cross_buffer",
];

fn expected_names(sel: i32) -> Vec<&'static str> {
    CHECKS
        .iter()
        .copied()
        .filter(|n| match sel {
            1 => !n.starts_with("bulk"),
            2 => n.starts_with("bulk") || RANGE_CHECKS.contains(n),
            _ => true,
        })
        .collect()
}

/// Reads the results file; on a miss reports what the directory holds.
fn read_results(dir: &std::path::Path) -> String {
    match std::fs::read_to_string(dir.join("results.txt")) {
        Ok(text) if !text.trim().is_empty() => text,
        Ok(_) => {
            let held = std::fs::read_dir(dir)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| {
                            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                            format!("{}({len})", e.file_name().to_string_lossy())
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            format!("<<empty results.txt; dir {:?} holds {held:?}>>", dir)
        }
        Err(e) => {
            let mut held: Vec<String> = std::fs::read_dir(dir)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            held.sort();
            format!("<<no results.txt: {e}; dir holds {held:?}>>")
        }
    }
}

/// Formal entry: assemble + compile the std sys set (with `std.buffer`) for
/// one backend.
fn compile_buf(main: &str, backend: AssemblyBackend) -> Result<PackageProduct, String> {
    let files = vec![("main.at".to_string(), main.to_string())];
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .map_err(|e| format!("ASSEMBLE {backend:?}: {e}"))?;
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .map_err(|ds| {
            let text = ds
                .iter()
                .map(|d| {
                    format!(
                        "{} [{}] {}",
                        d.module, d.diagnostic.code, d.diagnostic.message
                    )
                })
                .collect::<Vec<_>>()
                .join(" | ");
            format!("COMPILE {backend:?}: {text}")
        })
}

/// Parses `name=code` lines into the driver order.
fn parse_lines(results: &str) -> Vec<(&'static str, Result<i64, String>)> {
    results
        .lines()
        .filter_map(|l| {
            let (name, code) = l.split_once('=')?;
            let known = CHECKS.iter().find(|n| **n == name)?;
            Some((
                *known,
                code.trim()
                    .parse::<i64>()
                    .map_err(|e| format!("{name}: {e}")),
            ))
        })
        .collect()
}

/// The whole-run verdict: exit 0, and the results file holds every check
/// line exactly once, in driver order, equal to its oracle.
fn assert_whole_run(backend: &str, sel: i32, exit_ok: bool, results: &str) {
    assert!(
        exit_ok,
        "{backend} whole run did not exit cleanly: results={results:?}"
    );
    let lines = parse_lines(results);
    let names: Vec<&str> = lines.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        expected_names(sel),
        "{backend} whole-run lines: {results:?}"
    );
    for (name, code) in lines {
        assert_eq!(
            code.as_ref().ok(),
            Some(&oracle(name)),
            "{backend} {name}: {results:?}"
        );
    }
}

// ===========================================================================
// AV — fast group (`ace-av`): one assembly + one run of the whole program.
// ===========================================================================

/// The 64 KiB payload (built, bulk-written, read back and compared in Auto)
/// needs far more than the default 1M interpreter steps; the wall budget is
/// kept generous so a slowdown shows up as time, not as a different verdict.
fn av_limits() -> ace_av_core::ExecLimits {
    ace_av_core::ExecLimits {
        max_steps: 64_000_000,
        wall: std::time::Duration::from_secs(120),
        ..ace_av_core::ExecLimits::default()
    }
}

/// One AV leg for a check subset: assemble + compile, cold AV target, run.
fn av_whole_run(sel: i32) {
    let t0 = Instant::now();
    let dir = scratch(&format!("av{sel}"));
    let src = source(&fwd(&dir), sel);
    let prod = match compile_buf(&src, AssemblyBackend::Av) {
        Ok(p) => p,
        Err(e) => {
            cleanup(&dir);
            panic!("AV compile: {e}");
        }
    };
    let compile_s = t0.elapsed().as_secs_f64();
    let t_cold = Instant::now();
    let store = scratch(&format!("av{sel}_store"));
    let target = match PackageAvTarget::cold(&store, &prod) {
        Ok(t) => t,
        Err(e) => {
            cleanup(&dir);
            panic!("av cold: {e}");
        }
    };
    let cold_s = t_cold.elapsed().as_secs_f64();
    let mut backend = Win32PlatformIo::default();
    let t_run = Instant::now();
    let out = target.run_platform_value_with(
        &av_limits(),
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let run_s = t_run.elapsed().as_secs_f64();
    let results = read_results(&dir);
    cleanup(&store);
    cleanup(&dir);
    eprintln!(
        "[buffer_1147] AV sel={sel} compile={compile_s:.3}s cold={cold_s:.3}s run={run_s:.3}s total={:.3}s results={results:?}",
        t0.elapsed().as_secs_f64()
    );
    match out {
        Err(e) => panic!("av run: {e} results={results:?}"),
        Ok((ExecOutcome::Success { value, .. }, _)) => {
            assert_whole_run("AV", sel, matches!(value, Value::I32(0)), &results)
        }
        Ok((other, _)) => panic!("av outcome: {other:?} results={results:?}"),
    }
}

#[test]
fn buffer_1147_whole_run_av() {
    av_whole_run(1);
}

#[test]
fn buffer_1147_bulk_64k_av() {
    av_whole_run(2);
}

// ===========================================================================
// A2R (real rustc) / A2PY (real Python) — explicit toolchain legs.
// ===========================================================================

#[cfg(feature = "test-toolchain")]
fn rustc_exe() -> std::ffi::OsString {
    std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into())
}

#[cfg(feature = "test-toolchain")]
fn rustc_available() -> bool {
    std::process::Command::new(rustc_exe())
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// The A2X store root for one (backend, program) pair. The store is the
/// target layer's content-addressed fragment cache: a lowered function is
/// keyed by its semantic fingerprint together with the runtime hash, so a
/// root that survives between runs only ever turns a cold lowering into a
/// store HIT of the identical fragment (never an unbound reuse). The root
/// is bound to the exact program text, so two different programs never
/// share it. `BUF1147_COLD=1` forces a throw-away root (cold evidence).
#[cfg(feature = "test-toolchain")]
fn a2x_store(backend: &str, main: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/buf1147");
    if std::env::var_os("BUF1147_COLD").is_some() {
        return base.join(format!("cold-{backend}-{}", std::process::id()));
    }
    let sha = ace_core::runtime_contract::sha256_hex(main.as_bytes());
    base.join(format!("store-{backend}-{}", &sha[..16]))
}

#[cfg(feature = "test-toolchain")]
#[test]
fn buffer_1147_whole_run_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("a2r");
    let src = source(&fwd(&dir), 0);
    let prod = match compile_buf(&src, AssemblyBackend::A2R) {
        Ok(p) => p,
        Err(e) => {
            cleanup(&dir);
            panic!("A2R compile: {e}");
        }
    };
    if !rustc_available() {
        eprintln!("[buffer_1147] SKIP: rustc not available");
        cleanup(&dir);
        return;
    }
    let t_lower = Instant::now();
    let store = a2x_store("a2r", &src);
    let cold = !store.exists();
    let r_t = match PackageA2xTarget::cold_aggregates(
        &store,
        "buf1147",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    ) {
        Ok(t) => t,
        Err(e) => {
            cleanup(&dir);
            panic!("a2r lower: {e}");
        }
    };
    let lower_s = t_lower.elapsed().as_secs_f64();
    let bdir = scratch("a2r_build");
    for (p, c) in &r_t.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("buf_a2r.exe");
    let mut cmd = std::process::Command::new(rustc_exe());
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let t_rustc = Instant::now();
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    let rustc_s = t_rustc.elapsed().as_secs_f64();
    if compile.kind != auto_tool_execution::ExitKind::Success {
        let stderr = String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]));
        let errors: Vec<String> = stderr
            .lines()
            .filter(|l| l.starts_with("error[") || l.starts_with("error:"))
            .map(|l| l.trim().to_string())
            .take(6)
            .collect();
        cleanup(&dir);
        cleanup(&bdir);
        panic!("A2R rustc failed: {}", errors.join(" / "));
    }
    let t_run = Instant::now();
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let run_s = t_run.elapsed().as_secs_f64();
    let compile_s = t_lower.duration_since(t0).as_secs_f64();
    let results = read_results(&dir);
    eprintln!(
        "[buffer_1147] A2R whole run store={} compile={compile_s:.3}s lower={lower_s:.3}s rustc={rustc_s:.3}s \
         run={run_s:.3}s total={:.3}s exit={:?} stdout={:?} results={results:?}",
        if cold { "cold" } else { "warm" },
        t0.elapsed().as_secs_f64(),
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
    );
    cleanup(&dir);
    cleanup(&bdir);
    assert_whole_run("A2R", 0, run.status.code() == Some(0), &results);
}

#[cfg(feature = "test-toolchain")]
#[test]
fn buffer_1147_whole_run_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let dir = scratch("a2py");
    let src = source(&fwd(&dir), 0);
    let prod = match compile_buf(&src, AssemblyBackend::A2Py) {
        Ok(p) => p,
        Err(e) => {
            cleanup(&dir);
            panic!("A2PY compile: {e}");
        }
    };
    let t_lower = Instant::now();
    let store = a2x_store("a2py", &src);
    let cold = !store.exists();
    let py_t = match PackageA2xTarget::cold_aggregates(
        &store,
        "buf1147",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    ) {
        Ok(t) => t,
        Err(e) => {
            cleanup(&dir);
            panic!("a2py lower: {e}");
        }
    };
    let lower_s = t_lower.elapsed().as_secs_f64();
    let pdir = scratch("a2py_build");
    for (p, c) in &py_t.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = match ace_a2x_worker::pyrun::resolve_python(&rt_hash) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("[buffer_1147] SKIP: PYTHON_MISSING: {e}");
            cleanup(&dir);
            return;
        }
    };
    let t_run = Instant::now();
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let run_s = t_run.elapsed().as_secs_f64();
    let compile_s = t_lower.duration_since(t0).as_secs_f64();
    let results = read_results(&dir);
    eprintln!(
        "[buffer_1147] A2PY whole run store={} compile={compile_s:.3}s lower={lower_s:.3}s run={run_s:.3}s \
         total={:.3}s exit={:?} stdout={:?} results={results:?}",
        if cold { "cold" } else { "warm" },
        t0.elapsed().as_secs_f64(),
        run.exit_code,
        String::from_utf8_lossy(&run.stdout),
    );
    cleanup(&dir);
    cleanup(&pdir);
    assert_whole_run("A2PY", 0, run.exit_code == Some(0), &results);
}
