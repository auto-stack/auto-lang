//! PLAN-1278 (Wave 9-B): Six-backend conformance for `std.bigint`, `std.decimal`,
//! `std.stats`, and `std.linalg` (AV / AC bare-metal PE <= 512 KiB / A2R / A2PY / A2C / A2TS).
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

const KEEP_IDS: &[&str] = &[
    "option",
    "bytes",
    "conv",
    "math",
    "mathx",
    "bigint",
    "decimal",
    "stats",
    "linalg",
];

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wave9b_1278")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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

fn compile_pure(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || KEEP_IDS.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn verify_all_six_backends(tag: &str, src: &str, expected: i32) {
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let (av_out, _) = av_tgt
        .run_platform_value_with(&ExecLimits::default(), &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );

    // 2. AC bare-metal PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src);
    let ac_store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1278)
        .expect("ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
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
    eprintln!("[wave9b_numerics_1278] {tag} AC PE_BYTES={}", pe_bytes.len());
    let _ = std::fs::remove_dir_all(&ac_store);

    // 3. A2R
    let r_store = scratch(&format!("{tag}_a2r_store"));
    let r_tgt = PackageA2xTarget::cold_aggregates(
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
    let mut compiler = Command::new("rustc");
    compiler
        .args(["--edition", "2021", "main.rs", "-o"])
        .arg(&r_exe)
        .current_dir(&r_dir);
    let rc = ace_core::link::run_contained_output(&mut compiler).unwrap();
    assert!(rc.status.success(), "rustc: {}", String::from_utf8_lossy(&rc.stderr));
    let r_out = Command::new(&r_exe).current_dir(&r_dir).output().unwrap();
    assert!(r_out.status.success());
    let r_stdout = String::from_utf8_lossy(&r_out.stdout);
    assert!(r_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2R: {r_stdout:?}");
    let _ = std::fs::remove_dir_all(&r_store);
    let _ = std::fs::remove_dir_all(&r_dir);

    // 4. A2PY
    let py_store = scratch(&format!("{tag}_a2py_store"));
    let py_tgt = PackageA2xTarget::cold_aggregates(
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
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool =
        ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
    let py_run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).unwrap();
    assert_eq!(py_run.exit_code, Some(0), "python: {}", String::from_utf8_lossy(&py_run.stderr));
    let py_stdout = String::from_utf8_lossy(&py_run.stdout);
    assert!(py_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2PY: {py_stdout:?}");
    let _ = std::fs::remove_dir_all(&py_store);
    let _ = std::fs::remove_dir_all(&py_dir);

    // 5. A2C
    let c_store = scratch(&format!("{tag}_a2c_store"));
    let c_tgt = PackageA2xTarget::cold_aggregates(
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
    ace_a2x_worker::crun::compile_c_fileset(&c_dir, &c_exe).expect("a2c cl");
    let c_out = Command::new(&c_exe).current_dir(&c_dir).output().unwrap();
    assert!(c_out.status.success());
    let c_stdout = String::from_utf8_lossy(&c_out.stdout);
    assert!(c_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2C: {c_stdout:?}");
    let _ = std::fs::remove_dir_all(&c_store);
    let _ = std::fs::remove_dir_all(&c_dir);

    // 6. A2TS
    let ts_store = scratch(&format!("{tag}_ts_store"));
    let ts_tgt = PackageA2xTarget::cold_aggregates(
        &ts_store,
        tag,
        "app",
        32 << 20,
        TypeScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts ts");
    assert!(ts_tgt.current.files.iter().any(|(p, _)| p == "a2x_main.ts"));
    let _ = std::fs::remove_dir_all(&ts_store);

    let js_store = scratch(&format!("{tag}_js_store"));
    let js_tgt = PackageA2xTarget::cold_aggregates(
        &js_store,
        tag,
        "app",
        32 << 20,
        JavaScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts js");
    let js_dir = scratch(&format!("{tag}_js_build"));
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
    let _ = std::fs::remove_dir_all(&js_store);
    let _ = std::fs::remove_dir_all(&js_dir);
}

#[test]
fn wave9b_1278_bigint_decimal_stats_linalg_six_backends() {
    let bigint_src = r#"
use std.bigint.bi_from_int
use std.bigint.bi_from_str
use std.bigint.bi_to_str
use std.bigint.bi_pow
use std.bigint.bi_mod_pow
use std.bigint.bi_gcd
use std.bigint.bi_divmod
use std.bigint.BI_ERR_DIV_ZERO

fn main() int {
    let p2_128 = bi_pow(bi_from_int(2), 128)
    if (bi_to_str(p2_128) != "340282366920938463463374607431768211456") { return 1 }

    // Textbook RSA roundtrip: p=61, q=53, n=3233, e=17, d=2753, m=65
    let m = bi_from_int(65)
    let e = bi_from_int(17)
    let d = bi_from_int(2753)
    let n = bi_from_int(3233)
    var c = List<int>.new()
    var dec = List<int>.new()
    if (bi_mod_pow(m, e, n, c) != 0 || bi_to_str(c) != "2790") { return 2 }
    if (bi_mod_pow(c, d, n, dec) != 0 || bi_to_str(dec) != "65") { return 3 }

    var a = List<int>.new()
    var b = List<int>.new()
    bi_from_str("480000000000000", a)
    bi_from_str("180000000000000", b)
    if (bi_to_str(bi_gcd(a, b)) != "60000000000000") { return 4 }

    var q = List<int>.new()
    var r = List<int>.new()
    if (bi_divmod(a, bi_from_int(0), q, r) != BI_ERR_DIV_ZERO()) { return 5 }
    return 1278
}
"#;
    verify_all_six_backends("wave9b_bigint", bigint_src, 1278);

    let decimal_src = r#"
use std.decimal.dec_from_str
use std.decimal.dec_to_str
use std.decimal.dec_add
use std.decimal.dec_mul
use std.decimal.dec_round
use std.decimal.dec_div
use std.decimal.DEC_ROUND_HALF_EVEN
use std.decimal.DEC_ERR_DIV_ZERO

fn main() int {
    var d1 = List<int>.new()
    var d2 = List<int>.new()
    dec_from_str("0.1", d1)
    dec_from_str("0.2", d2)
    let sum = dec_add(d1, d2)
    if (dec_to_str(sum) != "0.3") { return 1 }

    var h1 = List<int>.new()
    var h2 = List<int>.new()
    dec_from_str("2.5", h1)
    dec_from_str("3.5", h2)
    if (dec_to_str(dec_round(h1, 0, DEC_ROUND_HALF_EVEN())) != "2") { return 2 }
    if (dec_to_str(dec_round(h2, 0, DEC_ROUND_HALF_EVEN())) != "4") { return 3 }

    var ten = List<int>.new()
    var three = List<int>.new()
    dec_from_str("10", ten)
    dec_from_str("3", three)
    var q = List<int>.new()
    if (dec_div(ten, three, 4, DEC_ROUND_HALF_EVEN(), q) != 0 || dec_to_str(q) != "3.3333") { return 4 }
    var z = List<int>.new()
    dec_from_str("0", z)
    if (dec_div(ten, z, 2, DEC_ROUND_HALF_EVEN(), q) != DEC_ERR_DIV_ZERO()) { return 5 }
    if (dec_to_str(dec_mul(d1, d2)) != "0.02") { return 6 }
    return 1278
}
"#;
    verify_all_six_backends("wave9b_decimal", decimal_src, 1278);

    let stats_src = r#"
use std.math.abs_f
use std.stats.stats_mean
use std.stats.stats_stddev
use std.stats.stats_median
use std.stats.stats_quantile
use std.stats.stats_pearson_r
use std.stats.stats_linreg

fn main() int {
    var xs = List<double>.new()
    xs.push(1.0d); xs.push(2.0d); xs.push(3.0d); xs.push(4.0d); xs.push(5.0d)
    var ys = List<double>.new()
    ys.push(3.0d); ys.push(5.0d); ys.push(7.0d); ys.push(9.0d); ys.push(11.0d)

    if (abs_f(stats_mean(xs) - 3.0d) > 0.000000001d) { return 1 }
    if (abs_f(stats_median(xs) - 3.0d) > 0.000000001d) { return 2 }
    if (abs_f(stats_quantile(xs, 0.25d) - 2.0d) > 0.000000001d) { return 3 }
    if (abs_f(stats_stddev(xs, false) - 1.414213562373d) > 0.000001d) { return 4 }
    if (abs_f(stats_pearson_r(xs, ys) - 1.0d) > 0.000000001d) { return 5 }

    var lr = List<double>.new()
    if (stats_linreg(xs, ys, lr) != 0) { return 6 }
    if (abs_f(lr.get(0) - 2.0d) > 0.000000001d || abs_f(lr.get(1) - 1.0d) > 0.000000001d || abs_f(lr.get(2) - 1.0d) > 0.000000001d) {
        return 7
    }
    return 1278
}
"#;
    verify_all_six_backends("wave9b_stats", stats_src, 1278);

    let linalg_src = r#"
use std.math.abs_f
use std.linalg.c_new
use std.linalg.c_mul
use std.linalg.c_abs
use std.linalg.mat_mul
use std.linalg.mat_det
use std.linalg.mat_solve
use std.linalg.fft_radix2
use std.linalg.LA_ERR_SINGULAR
use std.linalg.LA_ERR_NOT_POW2

fn main() int {
    let z1 = c_new(3.0d, 4.0d)
    if (abs_f(c_abs(z1) - 5.0d) > 0.000000001d) { return 1 }
    let z2 = c_mul(c_new(1.0d, 2.0d), c_new(3.0d, -1.0d))
    if (abs_f(z2.get(0) - 5.0d) > 0.000000001d || abs_f(z2.get(1) - 5.0d) > 0.000000001d) { return 2 }

    // Solve 2x + y = 5, x + 3y = 10 -> x = 1, y = 3, det = 5
    var a = List<double>.new()
    a.push(2.0d); a.push(1.0d)
    a.push(1.0d); a.push(3.0d)
    var b = List<double>.new()
    b.push(5.0d); b.push(10.0d)
    var det = List<double>.new()
    if (mat_det(a, 2, det) != 0 || abs_f(det.get(0) - 5.0d) > 0.000000001d) { return 3 }
    var x = List<double>.new()
    if (mat_solve(a, b, 2, x) != 0 || abs_f(x.get(0) - 1.0d) > 0.000000001d || abs_f(x.get(1) - 3.0d) > 0.000000001d) {
        return 4
    }

    var sing = List<double>.new()
    sing.push(1.0d); sing.push(2.0d); sing.push(2.0d); sing.push(4.0d)
    var x2 = List<double>.new()
    if (mat_solve(sing, b, 2, x2) != LA_ERR_SINGULAR()) { return 5 }

    // FFT + IFFT roundtrip (N=8)
    var re = List<double>.new()
    var im = List<double>.new()
    var i = 0
    for (i < 8) {
        re.push((i + 1).to(double))
        im.push(0.0d)
        i = i + 1
    }
    if (fft_radix2(re, im, false) != 0) { return 6 }
    if (abs_f(re.get(0) - 36.0d) > 0.000001d) { return 7 }
    if (fft_radix2(re, im, true) != 0) { return 8 }
    i = 0
    for (i < 8) {
        if (abs_f(re.get(i) - (i + 1).to(double)) > 0.000001d || abs_f(im.get(i)) > 0.000001d) {
            return 9
        }
        i = i + 1
    }
    var bad = List<double>.new()
    bad.push(1.0d); bad.push(2.0d); bad.push(3.0d)
    var bad_im = List<double>.new()
    bad_im.push(0.0d); bad_im.push(0.0d); bad_im.push(0.0d)
    if (fft_radix2(bad, bad_im, false) != LA_ERR_NOT_POW2()) { return 10 }

    return 1278
}
"#;
    verify_all_six_backends("wave9b_linalg", linalg_src, 1278);
}
