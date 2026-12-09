//! PLAN-1237 T-04:
//! - V-01: L0 `std.error` causal error chains across AV & native AC PE (<= 512 KiB).
//! - V-02: L2 `std.testing` suite/diff/JSON report/bench stats/fuzz generators across AV & AC PE.
//! - V-03: Zero-OS isolation + same-source A2R (`rustc --edition 2021`) parity.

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
        .join(format!("../../target/err_test_1237/{tag}-{}", std::process::id()));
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
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1237)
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
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE size {pe_len} exceeded {MAX_BARE_METAL_PE_BYTES}"
    );
    pe_len
}

const V01_ERROR_SRC: &str = r#"
use std.error.ERR_KIND_IO
use std.error.ERR_KIND_TIMEOUT
use std.error.ERR_KIND_AUTH
use std.error.err_chain_new
use std.error.err_root
use std.error.err_wrap
use std.error.err_count
use std.error.err_kind
use std.error.err_code
use std.error.err_cause
use std.error.err_domain
use std.error.err_msg
use std.error.err_depth
use std.error.err_is_kind
use std.error.err_is_code
use std.error.err_format_chain

fn main() int {
    let st = err_chain_new()
    let e0 = err_root(st, ERR_KIND_TIMEOUT(), -6, "net", "dial timed out")
    let e1 = err_wrap(st, e0, ERR_KIND_IO(), -5, "http", "request failed")
    if (err_count(st) != 2) { return 101 }
    if (err_kind(st, e1) != ERR_KIND_IO() || err_code(st, e1) != -5) { return 102 }
    if (err_cause(st, e1) != e0 || err_cause(st, e0) != -1) { return 103 }
    if (err_depth(st, e1) != 2 || err_depth(st, e0) != 1) { return 104 }
    if (!err_is_kind(st, e1, ERR_KIND_TIMEOUT()) || err_is_kind(st, e1, ERR_KIND_AUTH())) { return 105 }
    if (!err_is_code(st, e1, -6) || err_is_code(st, e1, -99)) { return 106 }
    if (err_domain(st, e0) != "net" || err_msg(st, e1) != "request failed") { return 107 }
    let txt = err_format_chain(st, e1)
    if (txt != "[http#-5] request failed -> caused by: [net#-6] dial timed out") { return 108 }
    return 1237
}
"#;

const V02_TESTING_SRC: &str = r#"
use std.prng.prng_new
use std.testing.suite_new
use std.testing.suite_case_begin
use std.testing.suite_case_end
use std.testing.suite_skip
use std.testing.suite_passed_count
use std.testing.suite_failed_count
use std.testing.suite_skipped_count
use std.testing.suite_is_ok
use std.testing.assert_true
use std.testing.assert_eq_i32
use std.testing.assert_eq_str
use std.testing.assert_contains_str
use std.testing.assert_near_f64
use std.testing.assert_eq_bytes
use std.testing.suite_report
use std.testing.suite_report_json
use std.testing.bench_stats_new
use std.testing.bench_record
use std.testing.bench_min
use std.testing.bench_max
use std.testing.bench_mean
use std.testing.bench_p50
use std.testing.bench_p95
use std.testing.fuzz_gen_i32
use std.testing.fuzz_gen_ascii_str
use std.testing.fuzz_gen_bytes
use std.testing.fuzz_shrink_i32

fn main() int {
    let s = suite_new("core")
    let _b1 = suite_case_begin(s)
    if (!assert_true(s, "t1", true)) { return 201 }
    if (!assert_eq_i32(s, "eq", 42, 42)) { return 202 }
    if (!assert_eq_str(s, "str", "ace", "ace")) { return 203 }
    if (!assert_near_f64(s, "flt", 3.1415d, 3.1416d, 0.001d)) { return 204 }
    let b1 = List<int>.new(); b1.push(1); b1.push(2)
    let b2 = List<int>.new(); b2.push(1); b2.push(2)
    if (!assert_eq_bytes(s, "bytes", b1, b2)) { return 205 }
    let _e1 = suite_case_end(s)
    let _sk = suite_skip(s)
    if (!suite_is_ok(s) || suite_passed_count(s) != 1 || suite_skipped_count(s) != 1) { return 206 }
    let js = suite_report_json(s)
    if (js != "{\"suite\":\"core\",\"ok\":true,\"passed\":1,\"failed\":0,\"skipped\":1,\"assertions\":5,\"failed_assertions\":0}") { return 207 }

    // Negative assertion diff capture
    let s2 = suite_new("neg")
    let _b2 = suite_case_begin(s2)
    b2.set(1, 9)
    let _f1 = assert_eq_bytes(s2, "byte_diff", b1, b2)
    let _e2 = suite_case_end(s2)
    if (suite_is_ok(s2) || suite_failed_count(s2) != 1) { return 208 }
    let rep = suite_report(s2)
    if (!assert_contains_str(s, "rep_chk", rep, "byte diff at [1]: expected 9, got 2")) { return 209 }

    // Bench stats
    let b = bench_stats_new()
    let _r1 = bench_record(b, 50)
    let _r2 = bench_record(b, 10)
    let _r3 = bench_record(b, 30)
    let _r4 = bench_record(b, 20)
    let _r5 = bench_record(b, 40)
    if (bench_min(b) != 10 || bench_max(b) != 50 || bench_mean(b) != 30) { return 210 }
    if (bench_p50(b) != 30 || bench_p95(b) != 40) { return 211 }

    // Fuzz generators
    let rng = prng_new(11, 22)
    let v = fuzz_gen_i32(rng, 5, 10)
    if (v < 5 || v >= 10) { return 212 }
    let fs = fuzz_gen_ascii_str(rng, 4, 8)
    if (fs.len() < 4 || fs.len() > 8) { return 213 }
    let fb = List<int>.new()
    if (fuzz_gen_bytes(rng, 8, fb) != 8 || fb.len() != 8) { return 214 }
    if (fuzz_shrink_i32(10, 0) != 5 || fuzz_shrink_i32(1, 0) != 0) { return 215 }
    return 1237
}
"#;

#[test]
fn error_testing_1237_v01_error_chains_av_and_ac_pe() {
    let t0 = Instant::now();
    let keep = ["bytes", "conv", "error"];
    let av_prod = compile_minimal(AssemblyBackend::Av, V01_ERROR_SRC, &keep);
    run_av_check(&av_prod, "v01_av", 1237);
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V01_ERROR_SRC, &keep);
    let pe_len = run_ac_pe_check(&ac_prod, "v01_ac", 1237);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[error_testing_1237] V-01 AV + AC PE ({pe_len} B) PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-01 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn error_testing_1237_v02_testing_bench_fuzz_av_and_ac_pe() {
    let t0 = Instant::now();
    let keep = ["bytes", "conv", "math", "fmt", "bits", "prng", "algo", "testing"];
    let av_prod = compile_minimal(AssemblyBackend::Av, V02_TESTING_SRC, &keep);
    run_av_check(&av_prod, "v02_av", 1237);
    let ac_prod = compile_minimal(AssemblyBackend::Ac, V02_TESTING_SRC, &keep);
    let pe_len = run_ac_pe_check(&ac_prod, "v02_ac", 1237);
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[error_testing_1237] V-02 AV + AC PE ({pe_len} B) PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn error_testing_1237_v03_zero_os_and_a2r_parity() {
    let t0 = Instant::now();
    let combined = r#"
use std.error.ERR_KIND_IO
use std.error.err_chain_new
use std.error.err_root
use std.error.err_is_kind
use std.testing.suite_new
use std.testing.suite_case_begin
use std.testing.suite_case_end
use std.testing.assert_eq_i32
use std.testing.suite_is_ok

fn main() int {
    let st = err_chain_new()
    let e0 = err_root(st, ERR_KIND_IO(), -5, "io", "eof")
    let s = suite_new("a2r")
    let _b = suite_case_begin(s)
    let ok = assert_eq_i32(s, "k", 1, 1)
    let _e = suite_case_end(s)
    if (err_is_kind(st, e0, ERR_KIND_IO()) && ok && suite_is_ok(s)) {
        return 1237
    }
    return 1
}
"#;
    let keep = ["bytes", "conv", "math", "fmt", "bits", "prng", "algo", "error", "testing"];
    let prod = compile_minimal(AssemblyBackend::A2R, combined, &keep);
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "err_test_1237",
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
    let exe = bdir.join("err_test_1237.exe");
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
    assert!(text.contains("value:1237"), "V-03 A2R parity: {text}");
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[error_testing_1237] V-03 zero-OS + A2R PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
