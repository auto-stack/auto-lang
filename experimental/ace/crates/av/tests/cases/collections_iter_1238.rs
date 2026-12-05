//! PLAN-1238 T-04:
//! - V-01: Pure-Auto zero-OS `std.collections_ext` (`BinaryHeap`, `BitSet`,
//!   `BTreeMap`, `LruCache`, `StrMap`) across AV, AC PE (`<= 512 KiB`, zero
//!   extra DLLs), and A2R (`rustc --edition 2021`).
//! - V-02: Pure-Auto zero-OS `std.iter` (sequence pipeline, `seq_top_k`,
//!   sorted set ops, `sort_str_stable`, `binary_search_str`, KMP) across AV,
//!   AC PE, and A2R.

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
        .join(format!("../../target/collections_iter_1238/{tag}-{}", std::process::id()));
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
    let forbidden_sys = [
        "file", "fs", "path", "env", "process", "time", "io", "storage", "zip", "gzipfile",
        "tty", "signal", "sysplat_sig", "netpoll", "sysplat_netpoll", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "PLAN-1238 bare-metal module must not pull std.{}",
                m.id
            );
        }
    }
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
        wall: std::time::Duration::from_secs(10),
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

fn run_ac_pe_check(prod: &PackageProduct, tag: &str, expected: i32) -> usize {
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1238)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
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
    assert_eq!(out.status.code(), Some(expected), "{tag} AC PE exit code");
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE size {pe_len} exceeded {MAX_BARE_METAL_PE_BYTES} bytes"
    );
    pe_len
}

const V01_COLLECTIONS_EXT_SRC: &str = r#"
use std.text.equal
use std.conv.from_int
use std.collections_ext.CEXT_OK
use std.collections_ext.CEXT_ERR_OUT_OF_BOUNDS
use std.collections_ext.CEXT_ERR_EMPTY
use std.collections_ext.CEXT_ERR_NOT_FOUND
use std.collections_ext.heap_new_min
use std.collections_ext.heap_new_max
use std.collections_ext.heap_len
use std.collections_ext.heap_is_empty
use std.collections_ext.heap_clear
use std.collections_ext.heap_push
use std.collections_ext.heap_push_kv
use std.collections_ext.heap_peek
use std.collections_ext.heap_peek_kv
use std.collections_ext.heap_pop
use std.collections_ext.heap_pop_kv
use std.collections_ext.bitset_new
use std.collections_ext.bitset_nbits
use std.collections_ext.bitset_set
use std.collections_ext.bitset_clear
use std.collections_ext.bitset_toggle
use std.collections_ext.bitset_test
use std.collections_ext.bitset_count
use std.collections_ext.bitset_first_set
use std.collections_ext.bitset_next_set
use std.collections_ext.bitset_union
use std.collections_ext.bitset_intersect
use std.collections_ext.bitset_diff
use std.collections_ext.bitset_xor
use std.collections_ext.bitset_clear_all
use std.collections_ext.btree_new
use std.collections_ext.btree_len
use std.collections_ext.btree_is_empty
use std.collections_ext.btree_put
use std.collections_ext.btree_get
use std.collections_ext.btree_has
use std.collections_ext.btree_remove
use std.collections_ext.btree_min_key
use std.collections_ext.btree_max_key
use std.collections_ext.btree_floor
use std.collections_ext.btree_ceil
use std.collections_ext.btree_range
use std.collections_ext.btree_clear
use std.collections_ext.lru_new
use std.collections_ext.lru_cap
use std.collections_ext.lru_len
use std.collections_ext.lru_put
use std.collections_ext.lru_get
use std.collections_ext.lru_peek
use std.collections_ext.lru_has
use std.collections_ext.lru_remove
use std.collections_ext.lru_mru_key
use std.collections_ext.lru_lru_key
use std.collections_ext.lru_clear
use std.collections_ext.fnv1a_hash_str
use std.collections_ext.strmap_new
use std.collections_ext.strmap_len
use std.collections_ext.strmap_cap
use std.collections_ext.strmap_put_int
use std.collections_ext.strmap_get_int
use std.collections_ext.strmap_put_str
use std.collections_ext.strmap_get_str
use std.collections_ext.strmap_has
use std.collections_ext.strmap_remove
use std.collections_ext.strmap_keys
use std.collections_ext.strmap_clear

fn main() int {
    // 1. BinaryHeap (min + max + kv + empty)
    let hmin = heap_new_min()
    if (!heap_is_empty(hmin) || heap_len(hmin) != 0) { return 101 }
    var dummy = List<int>.new()
    if (heap_pop(hmin, dummy) != CEXT_ERR_EMPTY()) { return 102 }
    let _p1 = heap_push(hmin, 30)
    let _p2 = heap_push(hmin, 10)
    let _p3 = heap_push(hmin, 20)
    let _p4 = heap_push(hmin, 5)
    var pk = List<int>.new()
    if (heap_peek(hmin, pk) != CEXT_OK() || pk.get(0) != 5) { return 103 }
    var popped = List<int>.new()
    let _pp1 = heap_pop(hmin, popped)
    let _pp2 = heap_pop(hmin, popped)
    let _pp3 = heap_pop(hmin, popped)
    let _pp4 = heap_pop(hmin, popped)
    if (popped.get(0) != 5 || popped.get(1) != 10 || popped.get(2) != 20 || popped.get(3) != 30) { return 104 }

    let hmax = heap_new_max()
    let _m1 = heap_push_kv(hmax, 10, 100)
    let _m2 = heap_push_kv(hmax, 50, 500)
    let _m3 = heap_push_kv(hmax, 25, 250)
    var kv = List<int>.new()
    if (heap_peek_kv(hmax, kv) != CEXT_OK() || kv.get(0) != 50 || kv.get(1) != 500) { return 105 }
    var kvpop = List<int>.new()
    let _mp1 = heap_pop_kv(hmax, kvpop)
    let _mp2 = heap_pop_kv(hmax, kvpop)
    if (kvpop.get(0) != 50 || kvpop.get(2) != 25 || kvpop.get(3) != 250) { return 106 }
    if (heap_clear(hmax) != CEXT_OK() || !heap_is_empty(hmax)) { return 107 }

    // 2. BitSet
    let b1 = bitset_new(40)
    if (bitset_nbits(b1) != 40) { return 201 }
    if (bitset_set(b1, 40) != CEXT_ERR_OUT_OF_BOUNDS()) { return 202 }
    let _bs1 = bitset_set(b1, 0)
    let _bs2 = bitset_set(b1, 17)
    let _bs3 = bitset_set(b1, 39)
    let _bt1 = bitset_toggle(b1, 17)
    let _bt2 = bitset_toggle(b1, 18)
    let _bc1 = bitset_clear(b1, 0)
    let _bs4 = bitset_set(b1, 2)
    if (!bitset_test(b1, 2) || bitset_test(b1, 17) || !bitset_test(b1, 18) || !bitset_test(b1, 39)) { return 203 }
    if (bitset_count(b1) != 3) { return 204 }
    let f0 = bitset_first_set(b1)
    let f1 = bitset_next_set(b1, f0)
    let f2 = bitset_next_set(b1, f1)
    let f3 = bitset_next_set(b1, f2)
    if (f0 != 2 || f1 != 18 || f2 != 39 || f3 != -1) { return 205 }

    let b2 = bitset_new(40)
    let _b2s1 = bitset_set(b2, 18)
    let _b2s2 = bitset_set(b2, 20)
    let bu = bitset_union(b1, b2)
    let bi = bitset_intersect(b1, b2)
    let bd = bitset_diff(b1, b2)
    let bx = bitset_xor(b1, b2)
    if (bitset_count(bu) != 4 || bitset_count(bi) != 1 || bitset_count(bd) != 2 || bitset_count(bx) != 3) { return 206 }
    if (bitset_clear_all(b1) != CEXT_OK() || bitset_count(b1) != 0) { return 207 }

    // 3. BTreeMap
    let bt = btree_new()
    if (!btree_is_empty(bt) || btree_len(bt) != 0) { return 301 }
    if (btree_put(bt, 30, 300) != 1) { return 302 }
    if (btree_put(bt, 10, 100) != 1) { return 303 }
    if (btree_put(bt, 20, 200) != 1) { return 304 }
    if (btree_put(bt, 20, 222) != 0) { return 305 }
    if (btree_put(bt, 40, 400) != 1) { return 306 }
    var bget = List<int>.new()
    if (btree_get(bt, 20, bget) != CEXT_OK() || bget.get(0) != 222) { return 307 }
    var bmin = List<int>.new()
    var bmax = List<int>.new()
    if (btree_min_key(bt, bmin) != CEXT_OK() || bmin.get(0) != 10) { return 308 }
    if (btree_max_key(bt, bmax) != CEXT_OK() || bmax.get(0) != 40) { return 309 }
    var bfl = List<int>.new()
    var bce = List<int>.new()
    if (btree_floor(bt, 25, bfl) != CEXT_OK() || bfl.get(0) != 20) { return 310 }
    if (btree_ceil(bt, 25, bce) != CEXT_OK() || bce.get(0) != 30) { return 311 }
    if (btree_floor(bt, 5, bfl) != CEXT_ERR_NOT_FOUND()) { return 312 }
    if (btree_ceil(bt, 45, bce) != CEXT_ERR_NOT_FOUND()) { return 313 }
    var rks = List<int>.new()
    var rvs = List<int>.new()
    if (btree_range(bt, 15, 35, rks, rvs) != 2 || rks.get(0) != 20 || rks.get(1) != 30) { return 314 }
    if (!btree_remove(bt, 20) || btree_has(bt, 20) || btree_len(bt) != 3) { return 315 }
    if (btree_clear(bt) != CEXT_OK() || !btree_is_empty(bt)) { return 316 }

    // 4. LruCache
    let lru = lru_new(3)
    if (lru_cap(lru) != 3 || lru_len(lru) != 0) { return 401 }
    if (lru_put(lru, 1, 10) != 1 || lru_put(lru, 2, 20) != 1 || lru_put(lru, 3, 30) != 1) { return 402 }
    var lv = List<int>.new()
    // Peek 1 does NOT change recency (LRU remains 1)
    if (lru_peek(lru, 1, lv) != CEXT_OK() || lv.get(0) != 10) { return 403 }
    var lk = List<int>.new()
    if (lru_lru_key(lru, lk) != CEXT_OK() || lk.get(0) != 1) { return 404 }
    // Get 1 promotes 1 to MRU (LRU becomes 2)
    if (lru_get(lru, 1, lv) != CEXT_OK() || lv.get(1) != 10) { return 405 }
    var mk = List<int>.new()
    if (lru_mru_key(lru, mk) != CEXT_OK() || mk.get(0) != 1) { return 406 }
    // Put 4 evicts 2
    if (lru_put(lru, 4, 40) != 2) { return 407 }
    if (lru_has(lru, 2) || !lru_has(lru, 1) || !lru_has(lru, 3) || !lru_has(lru, 4)) { return 408 }
    if (lru_put(lru, 3, 33) != 0 || lru_len(lru) != 3) { return 409 }
    if (!lru_remove(lru, 1) || lru_len(lru) != 2) { return 410 }
    if (lru_put(lru, 100000, 100) != 1 || lru_put(lru, -99999, 99) != 2) { return 412 }
    if (lru_get(lru, 100000, lv) != CEXT_OK() || lru_get(lru, -99999, lv) != CEXT_OK()) { return 413 }
    if (lru_clear(lru) != CEXT_OK() || lru_len(lru) != 0) { return 411 }

    // 5. StrMap (FNV-1a + rehash + Str->int + Str->Str + Unicode + tombstone)
    let h1 = fnv1a_hash_str("alpha")
    let h2 = fnv1a_hash_str("alpha")
    let h3 = fnv1a_hash_str("beta")
    if (h1 <= 0 || h1 != h2 || h1 == h3) { return 501 }

    let sm = strmap_new(8)
    if (strmap_cap(sm) != 8 || strmap_len(sm) != 0) { return 502 }
    if (strmap_put_int(sm, "one", 1) != 1 || strmap_put_int(sm, "one", 11) != 0) { return 503 }
    if (strmap_put_str(sm, "msg", "你好ACE") != 1) { return 504 }
    // Insert > 20 keys to trigger multiple rehashes
    var idx = 0
    for (idx < 22) {
        let _pi = strmap_put_int(sm, "k_" + from_int(idx), idx * 10)
        idx = idx + 1
    }
    if (strmap_len(sm) != 24 || strmap_cap(sm) <= 8) { return 505 }
    var iv = List<int>.new()
    if (strmap_get_int(sm, "one", iv) != CEXT_OK() || iv.get(0) != 11) { return 506 }
    if (strmap_get_int(sm, "k_19", iv) != CEXT_OK() || iv.get(1) != 190) { return 507 }
    var sv = List<Str>.new()
    if (strmap_get_str(sm, "msg", sv) != CEXT_OK() || !equal(sv.remove(0), "你好ACE")) { return 508 }
    if (!strmap_remove(sm, "k_5") || strmap_has(sm, "k_5") || strmap_len(sm) != 23) { return 509 }
    if (strmap_put_int(sm, "k_5", 555) != 1 || strmap_len(sm) != 24) { return 510 }
    var ks = List<Str>.new()
    if (strmap_keys(sm, ks) != 24 || ks.len() != 24) { return 511 }
    if (strmap_get_int(sm, "missing", iv) != CEXT_ERR_NOT_FOUND()) { return 512 }
    if (strmap_clear(sm) != CEXT_OK() || strmap_len(sm) != 0) { return 513 }

    return 1238
}
"#;

const V02_ITER_SRC: &str = r#"
use std.text.equal
use std.iter.ITER_OK
use std.iter.ITER_ERR_EMPTY
use std.iter.seq_range
use std.iter.seq_take
use std.iter.seq_skip
use std.iter.seq_slice
use std.iter.seq_concat
use std.iter.seq_zip_pairs
use std.iter.seq_sum
use std.iter.seq_min
use std.iter.seq_max
use std.iter.seq_filter_range
use std.iter.seq_top_k
use std.iter.set_union_sorted
use std.iter.set_intersect_sorted
use std.iter.set_diff_sorted
use std.iter.is_sorted_str
use std.iter.sort_str_stable
use std.iter.binary_search_str
use std.iter.kmp_find_all
use std.iter.kmp_find_first
use std.iter.kmp_count

fn main() int {
    // 1. Sequence pipeline
    let r1 = seq_range(0, 10, 2)
    if (r1.len() != 5 || r1.get(0) != 0 || r1.get(4) != 8) { return 101 }
    let r2 = seq_range(5, 0, -2)
    if (r2.len() != 3 || r2.get(0) != 5 || r2.get(2) != 1) { return 102 }
    if (seq_range(0, 5, 0).len() != 0) { return 103 }

    let tk = seq_take(r1, 3)
    let sk = seq_skip(r1, 3)
    let sl = seq_slice(r1, 1, 4)
    let cc = seq_concat(tk, sk)
    if (tk.len() != 3 || sk.len() != 2 || sl.len() != 3 || cc.len() != 5) { return 104 }
    if (seq_sum(cc) != 20) { return 105 }

    let zp = seq_zip_pairs(tk, sk)
    if (zp.len() != 4 || zp.get(0) != 0 || zp.get(1) != 6 || zp.get(2) != 2 || zp.get(3) != 8) { return 106 }

    var empty_list = List<int>.new()
    var mv = List<int>.new()
    if (seq_min(empty_list, mv) != ITER_ERR_EMPTY()) { return 107 }
    if (seq_min(r1, mv) != ITER_OK() || mv.get(0) != 0) { return 108 }
    if (seq_max(r1, mv) != ITER_OK() || mv.get(1) != 8) { return 109 }

    let fr = seq_filter_range(r1, 2, 6)
    if (fr.len() != 3 || fr.get(0) != 2 || fr.get(2) != 6) { return 110 }

    var nums = List<int>.new()
    nums.push(7); nums.push(1); nums.push(9); nums.push(3); nums.push(9); nums.push(5)
    let top3 = seq_top_k(nums, 3)
    if (top3.len() != 3 || top3.get(0) != 9 || top3.get(1) != 9 || top3.get(2) != 7) { return 111 }

    // 2. Sorted set operations
    var sa = List<int>.new()
    sa.push(1); sa.push(2); sa.push(2); sa.push(4); sa.push(6)
    var sb = List<int>.new()
    sb.push(2); sb.push(3); sb.push(4); sb.push(4); sb.push(7)
    let su = set_union_sorted(sa, sb)
    let si = set_intersect_sorted(sa, sb)
    let sd = set_diff_sorted(sa, sb)
    if (su.len() != 6 || su.get(0) != 1 || su.get(5) != 7) { return 201 }
    if (si.len() != 2 || si.get(0) != 2 || si.get(1) != 4) { return 202 }
    if (sd.len() != 2 || sd.get(0) != 1 || sd.get(1) != 6) { return 203 }

    // 3. Stable Str sort & binary search
    var words = List<Str>.new()
    words.push("pear"); words.push("apple"); words.push("中"); words.push("banana"); words.push("apricot")
    if (is_sorted_str(words)) { return 301 }
    if (sort_str_stable(words) != ITER_OK()) { return 302 }
    if (!is_sorted_str(words)) { return 303 }
    if (binary_search_str(words, "banana") != 2) { return 305 }
    if (binary_search_str(words, "中") != 4) { return 306 }
    if (binary_search_str(words, "missing") != -1) { return 307 }
    if (!equal(words.remove(4), "中") || !equal(words.remove(0), "apple")) { return 304 }

    // 4. KMP substring search
    let ka = kmp_find_all("ababa", "aba")
    if (ka.len() != 2 || ka.get(0) != 0 || ka.get(1) != 2) { return 401 }
    if (kmp_find_first("hello ACE world", "ACE") != 6) { return 402 }
    if (kmp_find_first("hello", "xyz") != -1) { return 403 }
    if (kmp_count("aaaa", "aa") != 3) { return 404 }
    if (kmp_find_all("abc", "").len() != 0) { return 405 }

    return 1238
}
"#;

#[test]
fn collections_iter_1238_v01_collections_ext_av_ac() {
    let t0 = Instant::now();
    let keep = ["bytes", "conv", "text", "collections_ext"];
    let av_prod = compile_asm(AssemblyBackend::Av, V01_COLLECTIONS_EXT_SRC, &keep);
    run_av_check(&av_prod, "v01_av", 1238);

    let ac_prod = compile_asm(AssemblyBackend::Ac, V01_COLLECTIONS_EXT_SRC, &keep);
    let pe_len = run_ac_pe_check(&ac_prod, "v01_ac_pe", 1238);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[collections_iter_1238] V-01 collections_ext AV/AC PASS PE_BYTES={pe_len} elapsed={elapsed:.3}s"
    );
    assert!(elapsed <= 10.0, "V-01 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn collections_iter_1238_v02_iter_av_ac() {
    let t0 = Instant::now();
    let keep = ["bytes", "text", "collections_ext", "iter"];
    let av_prod = compile_asm(AssemblyBackend::Av, V02_ITER_SRC, &keep);
    run_av_check(&av_prod, "v02_av", 1238);

    let ac_prod = compile_asm(AssemblyBackend::Ac, V02_ITER_SRC, &keep);
    let pe_len = run_ac_pe_check(&ac_prod, "v02_ac_pe", 1238);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[collections_iter_1238] V-02 iter AV/AC PASS PE_BYTES={pe_len} elapsed={elapsed:.3}s"
    );
    assert!(elapsed <= 10.0, "V-02 exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn collections_iter_1238_v03_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let cases = [
        (
            "v01_a2r",
            V01_COLLECTIONS_EXT_SRC,
            &["bytes", "conv", "text", "collections_ext"][..],
        ),
        (
            "v02_a2r",
            V02_ITER_SRC,
            &["bytes", "text", "collections_ext", "iter"][..],
        ),
    ];

    for (tag, src, keep) in cases {
        let a2r_prod = compile_asm(AssemblyBackend::A2R, src, keep);
        let store = scratch(&format!("{tag}_store"));
        let target = PackageA2xTarget::cold_aggregates(
            &store,
            tag,
            "app",
            16 << 20,
            RustTargetProvider::v1(),
            &a2r_prod,
        )
        .unwrap();
        let bdir = scratch(&format!("{tag}_build"));
        for (p, c) in &target.current.files {
            let path = bdir.join(p);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, c).unwrap();
        }
        let exe = bdir.join(format!("{tag}.exe"));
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
            "{tag} rustc stderr: {}",
            String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
        );
        let out = std::process::Command::new(&exe)
            .current_dir(&bdir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let _ = std::fs::remove_dir_all(&store);
        let _ = std::fs::remove_dir_all(&bdir);
        assert!(text.contains("value:1238"), "{tag} A2R parity: {text}");
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_iter_1238] V-03 A2R parity PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
