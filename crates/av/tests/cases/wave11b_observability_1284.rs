//! PLAN-1284 (Wave 11-B): Six-backend conformance for `std.metrics` and `std.trace`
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
        .join("../../target/wave11b_1284")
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

fn verify_all_six_backends(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 40_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );

    // 2. AC bare-metal PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let ac_store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1284)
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
    eprintln!("[wave11b_observability_1284] {tag} AC PE_BYTES={}", pe_bytes.len());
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
    let r_comp = ace_core::link::run_contained_output(&mut compiler).unwrap();
    assert!(r_comp.status.success(), "rustc: {}", String::from_utf8_lossy(&r_comp.stderr));
    let r_run = Command::new(&r_exe).output().unwrap();
    assert!(r_run.status.success(), "{tag} A2R exit={:?}", r_run.status.code());
    let r_stdout = String::from_utf8_lossy(&r_run.stdout);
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
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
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
    assert!(
        c_out.status.success(),
        "{tag} A2C exit={:?} stdout={:?} stderr={:?}",
        c_out.status.code(),
        String::from_utf8_lossy(&c_out.stdout),
        String::from_utf8_lossy(&c_out.stderr)
    );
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
    .expect("a2ts");
    let ts_dir = scratch(&format!("{tag}_ts_build"));
    for (p, b) in &ts_tgt.current.files {
        let fp = ts_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let _ = std::fs::remove_dir_all(&ts_store);
    let _ = std::fs::remove_dir_all(&ts_dir);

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
fn wave11b_1284_observability_six_backends() {
    let obs_src = r##"
use std.metrics.metrics_reg_new
use std.metrics.metrics_counter_new
use std.metrics.metrics_counter_inc
use std.metrics.metrics_counter_get
use std.metrics.metrics_gauge_new
use std.metrics.metrics_gauge_set
use std.metrics.metrics_gauge_add
use std.metrics.metrics_gauge_get
use std.metrics.metrics_hist_new
use std.metrics.metrics_hist_observe
use std.metrics.metrics_hist_count
use std.metrics.metrics_hist_sum
use std.metrics.metrics_export_prometheus
use std.trace.SPAN_STATUS_OK
use std.trace.traceparent_format
use std.trace.traceparent_valid
use std.trace.traceparent_trace_id
use std.trace.traceparent_span_id
use std.trace.traceparent_sampled
use std.trace.span_tree_new
use std.trace.span_start
use std.trace.span_end
use std.trace.span_duration
use std.trace.span_parent
use std.trace.span_count
use std.trace.span_format_log_line

fn main() int {
    // 1. std.metrics
    let reg = metrics_reg_new()
    let c = metrics_counter_new(reg, "req_total", "total requests")
    let _c1 = metrics_counter_inc(reg, c, 3)
    if (metrics_counter_get(reg, c) != 3) { return 1 }
    if (metrics_counter_inc(reg, c, -1) != -1) { return 2 }

    let g = metrics_gauge_new(reg, "in_flight", "active conns")
    let _g1 = metrics_gauge_set(reg, g, 5)
    let _g2 = metrics_gauge_add(reg, g, -2)
    if (metrics_gauge_get(reg, g) != 3) { return 3 }

    var bks = List<int>.new()
    bks.push(10)
    bks.push(50)
    let h = metrics_hist_new(reg, "lat_ms", "latency", bks)
    let _h1 = metrics_hist_observe(reg, h, 8)
    let _h2 = metrics_hist_observe(reg, h, 35)
    if (metrics_hist_count(reg, h) != 2 || metrics_hist_sum(reg, h) != 43) { return 4 }

    let prom = metrics_export_prometheus(reg)
    let exp_prom = "# HELP req_total total requests\n# TYPE req_total counter\nreq_total 3\n# HELP in_flight active conns\n# TYPE in_flight gauge\nin_flight 3\n# HELP lat_ms latency\n# TYPE lat_ms histogram\nlat_ms_bucket{le=\"10\"} 1\nlat_ms_bucket{le=\"50\"} 2\nlat_ms_bucket{le=\"+Inf\"} 2\nlat_ms_sum 43\nlat_ms_count 2\n"
    if (prom != exp_prom) { return 5 }

    // 2. std.trace
    let tid = "4bf92f3577b34da6a3ce929d0e0e4736"
    let sid = "00f067aa0ba902b7"
    let tp = traceparent_format(tid + "", sid + "", true)
    if (!traceparent_valid(tp + "")) { return 6 }
    if (traceparent_valid("00-00000000000000000000000000000000-00f067aa0ba902b7-01")) { return 7 }
    if (traceparent_trace_id(tp + "") != tid + "") { return 8 }
    if (traceparent_span_id(tp + "") != sid + "") { return 9 }
    if (!traceparent_sampled(tp + "")) { return 10 }

    let tree = span_tree_new()
    let root = span_start(tree, 0, "http.req", 100)
    let child = span_start(tree, root, "db.query", 110)
    let _e1 = span_end(tree, child, 125, SPAN_STATUS_OK())
    let _e2 = span_end(tree, root, 140, SPAN_STATUS_OK())
    if (span_count(tree) != 2 || span_parent(tree, child) != root) { return 11 }
    if (span_duration(tree, child) != 15 || span_duration(tree, root) != 40) { return 12 }
    let log_line = span_format_log_line(tree, child, tid, sid, "ok")
    if (log_line != "trace_id=4bf92f3577b34da6a3ce929d0e0e4736 span_id=00f067aa0ba902b7 span=db.query dur_ms=15 status=1 msg=ok") {
        return 13
    }
    return 1284
}
"##;
    verify_all_six_backends("wave11b_obs", obs_src, &["bytes", "metrics", "trace"], 1284);
}
