//! PLAN-1228 T-05:
//! - V-01: L2 `std.collections` (`RingBuf`, `ByteVec`, `IntVec`, `HashMap`,
//!   `HashSet`) bound to `std.memstorage` across AV and native AC PE.
//! - V-02: L2 `std.algo` (bottom-up stable merge sort, `sort_pairs_by_key_stable`,
//!   `binary_search_i32`, `lower_bound_i32`, `upper_bound_i32`, `dedup_sorted_i32`,
//!   `reverse_i32`, `iter_*`) across AV and native AC PE.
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
        .join(format!("../../target/collections_1228/{tag}-{}", std::process::id()));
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
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1228)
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

const V01_CONTAINERS_SRC: &str = r#"
use std.memstorage.ALLOC_OK
use std.memstorage.ALLOC_ERR_OUT_OF_CAPACITY
use std.collections.COLL_ERR_EMPTY
use std.collections.COLL_ERR_NOT_FOUND
use std.collections.ring_new
use std.collections.ring_cap
use std.collections.ring_len
use std.collections.ring_is_full
use std.collections.ring_push_back
use std.collections.ring_push_front
use std.collections.ring_pop_front
use std.collections.ring_pop_back
use std.collections.ring_peek_front
use std.collections.bvec_new_fixed
use std.collections.bvec_new_heap
use std.collections.bvec_push
use std.collections.bvec_get
use std.collections.bvec_len
use std.collections.ivec_new
use std.collections.ivec_push
use std.collections.ivec_pop
use std.collections.ivec_get
use std.collections.ivec_set
use std.collections.ivec_truncate
use std.collections.ivec_len
use std.collections.hmap_new
use std.collections.hmap_put
use std.collections.hmap_get
use std.collections.hmap_has
use std.collections.hmap_remove
use std.collections.hmap_len
use std.collections.hmap_cap
use std.collections.hset_new
use std.collections.hset_insert
use std.collections.hset_contains
use std.collections.hset_remove
use std.collections.hset_len

fn main() int {
    // 1. RingBuf Fixed wrap-around + full rejection without overwrite
    var rb = ring_new(3, false, 3)
    if (ring_cap(rb) != 3 || ring_len(rb) != 0) { return 1 }
    if (ring_push_back(rb, 10) != ALLOC_OK() || ring_push_back(rb, 20) != ALLOC_OK()) { return 2 }
    var out = List<int>.new()
    if (ring_pop_front(rb, out) != ALLOC_OK() || out.get(0) != 10) { return 3 }
    if (ring_push_back(rb, 30) != ALLOC_OK() || ring_push_front(rb, 5) != ALLOC_OK()) { return 4 }
    if (!ring_is_full(rb) || ring_push_back(rb, 99) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 5 }
    if (ring_peek_front(rb, out) != ALLOC_OK() || out.get(1) != 5) { return 6 }
    if (ring_pop_back(rb, out) != ALLOC_OK() || out.get(2) != 30) { return 7 }
    if (ring_pop_front(rb, out) != ALLOC_OK() || out.get(3) != 5) { return 8 }
    if (ring_pop_front(rb, out) != ALLOC_OK() || out.get(4) != 20) { return 9 }
    if (ring_pop_front(rb, out) != COLL_ERR_EMPTY()) { return 10 }

    // 2. RingBuf Heap linearize + growth
    var rbh = ring_new(2, true, 8)
    if (ring_push_back(rbh, 1) != ALLOC_OK() || ring_push_back(rbh, 2) != ALLOC_OK()) { return 11 }
    if (ring_pop_front(rbh, out) != ALLOC_OK()) { return 12 }
    if (ring_push_back(rbh, 3) != ALLOC_OK() || ring_push_back(rbh, 4) != ALLOC_OK()) { return 13 }
    if (ring_cap(rbh) != 4 || ring_len(rbh) != 3) { return 14 }

    // 3. ByteVec Fixed & Heap + IntVec
    var bv_fx = bvec_new_fixed(2)
    if (bvec_push(bv_fx, 65) != ALLOC_OK() || bvec_push(bv_fx, 66) != ALLOC_OK()) { return 15 }
    if (bvec_push(bv_fx, 67) != ALLOC_ERR_OUT_OF_CAPACITY() || bvec_len(bv_fx) != 2) { return 16 }
    if (bvec_get(bv_fx, 1) != 66) { return 17 }
    var bv_hp = bvec_new_heap(1, 8)
    if (bvec_push(bv_hp, 1) != ALLOC_OK() || bvec_push(bv_hp, 2) != ALLOC_OK() || bvec_len(bv_hp) != 2) { return 18 }

    var iv = ivec_new(2, true, 8)
    if (ivec_push(iv, -100) != ALLOC_OK() || ivec_push(iv, 200) != ALLOC_OK() || ivec_push(iv, 300) != ALLOC_OK()) { return 19 }
    if (ivec_set(iv, 1, 250) != ALLOC_OK() || ivec_get(iv, 1, out) != ALLOC_OK() || out.get(out.len() - 1) != 250) { return 20 }
    if (ivec_truncate(iv, 2) != ALLOC_OK() || ivec_len(iv) != 2) { return 21 }
    if (ivec_pop(iv, out) != ALLOC_OK() || out.get(out.len() - 1) != 250) { return 22 }

    // 4. HashMap: collisions, overwrite, tombstone delete + probe across tombstone, Heap rehash
    var hm = hmap_new(4, 16, true)
    // Keys 1, 5, 9 collide mod 4 -> probe chain; delete 5 (tombstone), lookup 9 must still succeed
    if (hmap_put(hm, 1, 100) != 1 || hmap_put(hm, 5, 500) != 1 || hmap_put(hm, 9, 900) != 1) { return 23 }
    if (hmap_cap(hm) < 8) { return 24 }
    if (!hmap_remove(hm, 5) || hmap_has(hm, 5)) { return 25 }
    if (hmap_get(hm, 9, out) != ALLOC_OK() || out.get(out.len() - 1) != 900) { return 26 }
    if (hmap_put(hm, 9, 901) != 0 || hmap_get(hm, 9, out) != ALLOC_OK() || out.get(out.len() - 1) != 901) { return 27 }
    if (hmap_get(hm, 999, out) != COLL_ERR_NOT_FOUND() || hmap_len(hm) != 2) { return 28 }

    // Fixed HashMap capacity rejection
    var hm_fx = hmap_new(4, 4, false)
    if (hmap_put(hm_fx, 1, 10) != 1 || hmap_put(hm_fx, 2, 20) != 1 || hmap_put(hm_fx, 3, 30) != 1 || hmap_put(hm_fx, 4, 40) != 1) { return 29 }
    if (hmap_put(hm_fx, 5, 50) != ALLOC_ERR_OUT_OF_CAPACITY()) { return 30 }

    // 5. HashSet
    var hs = hset_new(4, 16, true)
    if (hset_insert(hs, 42) != 1 || hset_insert(hs, 42) != 0 || hset_insert(hs, -7) != 1) { return 31 }
    if (hset_len(hs) != 2 || !hset_contains(hs, -7) || !hset_remove(hs, 42) || hset_contains(hs, 42)) { return 32 }

    return 1228
}
"#;

const V02_ALGO_SRC: &str = r#"
use std.algo.ALGO_OK
use std.algo.is_sorted_i32
use std.algo.sort_i32_stable
use std.algo.sort_pairs_by_key_stable
use std.algo.binary_search_i32
use std.algo.lower_bound_i32
use std.algo.upper_bound_i32
use std.algo.reverse_i32
use std.algo.dedup_sorted_i32
use std.algo.iter_new
use std.algo.iter_has_next
use std.algo.iter_next
use std.algo.iter_reset

fn main() int {
    // 1. Empty & single element
    var empty = List<int>.new()
    if (!is_sorted_i32(empty) || sort_i32_stable(empty) != ALGO_OK()) { return 1 }

    // 2. General reverse + negative + duplicates sort
    var xs = List<int>.new()
    xs.push(5); xs.push(-2); xs.push(3); xs.push(3); xs.push(1); xs.push(-10); xs.push(5)
    if (is_sorted_i32(xs)) { return 2 }
    if (sort_i32_stable(xs) != ALGO_OK() || !is_sorted_i32(xs)) { return 3 }
    if (xs.get(0) != -10 || xs.get(1) != -2 || xs.get(2) != 1 || xs.get(6) != 5) { return 4 }

    // 3. Stability proof with parallel key/val pairs
    var keys = List<int>.new()
    var vals = List<int>.new()
    keys.push(2); vals.push(100)
    keys.push(1); vals.push(200)
    keys.push(2); vals.push(101)
    keys.push(1); vals.push(201)
    keys.push(2); vals.push(102)
    if (sort_pairs_by_key_stable(keys, vals) != ALGO_OK()) { return 5 }
    if (vals.get(0) != 200 || vals.get(1) != 201 || vals.get(2) != 100 || vals.get(3) != 101 || vals.get(4) != 102) { return 6 }

    // 4. Binary search, lower_bound, upper_bound
    if (lower_bound_i32(xs, 3) != 3 || upper_bound_i32(xs, 3) != 5) { return 7 }
    if (binary_search_i32(xs, -2) != 1 || binary_search_i32(xs, 99) != -1) { return 8 }
    if (lower_bound_i32(xs, -100) != 0 || upper_bound_i32(xs, 100) != 7) { return 9 }

    // 5. dedup_sorted_i32 & reverse_i32
    let ulen = dedup_sorted_i32(xs)
    if (ulen != 5 || xs.len() != 5 || xs.get(4) != 5) { return 10 }
    if (reverse_i32(xs, 0, 5) != ALGO_OK() || xs.get(0) != 5 || xs.get(4) != -10) { return 11 }

    // 6. Cursor iterator
    var it = iter_new(3)
    var sum = 0
    for (iter_has_next(it)) {
        sum = sum + iter_next(it)
    }
    if (sum != 3 || iter_next(it) != -1) { return 12 }
    if (iter_reset(it) != ALGO_OK() || !iter_has_next(it) || iter_next(it) != 0) { return 13 }

    return 1229
}
"#;

#[test]
fn collections_1228_v01_storage_containers_av() {
    let t0 = Instant::now();
    let av_prod = compile_minimal(AssemblyBackend::Av, V01_CONTAINERS_SRC, &["memstorage", "collections"]);
    run_av_check(&av_prod, "v01_av", 1228);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_1228] V-01 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn collections_1228_v01_storage_containers_ac_pe() {
    let t0 = Instant::now();
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V01_CONTAINERS_SRC, &["memstorage", "collections"]);
    run_ac_pe_check(&ac_prod, "v01_ac_pe", 1228);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_1228] V-01 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 AC PE exceeded 10s: {elapsed:.3}s");
}

#[test]
fn collections_1228_v02_algo_sort_search_iter_av() {
    let t0 = Instant::now();
    let av_prod = compile_minimal(AssemblyBackend::Av, V02_ALGO_SRC, &["algo"]);
    run_av_check(&av_prod, "v02_av", 1229);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_1228] V-02 AV PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AV exceeded 10s: {elapsed:.3}s");
}

#[test]
fn collections_1228_v02_algo_sort_search_iter_ac_pe() {
    let t0 = Instant::now();
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V02_ALGO_SRC, &["algo"]);
    run_ac_pe_check(&ac_prod, "v02_ac_pe", 1229);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_1228] V-02 AC PE PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 AC PE exceeded 10s: {elapsed:.3}s");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn collections_1228_v03_zero_os_dependency_and_a2r_parity() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;

    let t0 = Instant::now();
    let combined_src = r#"
use std.collections.ring_new
use std.collections.ring_push_back
use std.collections.ring_pop_front
use std.collections.hmap_new
use std.collections.hmap_put
use std.collections.hmap_get
use std.algo.sort_i32_stable
use std.algo.binary_search_i32

fn main() int {
    var rb = ring_new(3, false, 3)
    if (ring_push_back(rb, 30) != 0 || ring_push_back(rb, 10) != 0 || ring_push_back(rb, 20) != 0) { return 1 }
    var xs = List<int>.new()
    if (ring_pop_front(rb, xs) != 0 || ring_pop_front(rb, xs) != 0 || ring_pop_front(rb, xs) != 0) { return 2 }
    if (sort_i32_stable(xs) != 0 || binary_search_i32(xs, 20) != 1) { return 3 }
    var hm = hmap_new(4, 8, true)
    if (hmap_put(hm, 7, 1230) != 1) { return 4 }
    var out = List<int>.new()
    if (hmap_get(hm, 7, out) != 0) { return 5 }
    return out.get(0)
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
        "file", "fs", "path", "env", "process", "time", "io", "storage", "http", "httpwire",
        "httpfile", "httpclient", "httpserver", "sysplat_win", "sysplat_lnx", "syscommon",
    ];
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !forbidden_sys.contains(&m.id.as_str()),
                "collections+algo assembly must not include std.{}",
                m.id
            );
        }
    }

    // 2. Real rustc A2R parity
    let prod = compile_minimal(
        AssemblyBackend::A2R,
        combined_src,
        &["memstorage", "collections", "algo"],
    );
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "collections_1228",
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
    let exe = bdir.join("collections_1228.exe");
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
    assert!(text.contains("value:1230"), "V-03 A2R parity: {text}");

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[collections_1228] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
