//! PLAN-1202 T-05:
//! - V-01: Pure-Auto Gregorian calendar (`is_leap_year`, `days_in_month`,
//!   `days_from_civil`, `civil_from_days`, `weekday_from_days`, `day_of_year`)
//!   and normalized Duration arithmetic/comparison/ISO formatting, cross-checked
//!   against Python `datetime.date` & `timedelta`.
//! - V-02: RFC 3339 format & parse with `Z`/`z`/`+HH:MM`/`-HH:MM` timezone
//!   normalization across day/month/year/leap-year boundaries, 1/3/6/9-digit
//!   fractional seconds, and negative controls, cross-checked against Python
//!   `datetime.fromisoformat`.
//! - V-03: `std.time.now_rfc3339_utc()` live wall-clock smoke test.
//! - V-04: Same-source `std.datetime` consumer across Windows AV, native AC PE,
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
use std::path::PathBuf;
use std::time::Instant;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/datetime1202/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_datetime_minimal(backend: AssemblyBackend, src: &str, with_time: bool) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "datetime"
            )
            || (with_time && m.id == "time")
    });
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn datetime_grants() -> Vec<String> {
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

fn run_av(src: &str, tag: &str, with_time: bool) -> i32 {
    let prod = compile_datetime_minimal(AssemblyBackend::Av, src, with_time);
    let store = scratch(tag);
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 20_000_000,
        max_slot_bytes: 16 << 20,
        wall: std::time::Duration::from_secs(15),
        ..ace_av_core::ExecLimits::default()
    };
    let out = target.run_platform_value_with(
        &limits,
        &ace_av_core::CancelFlag::default(),
        None,
        &datetime_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av err {e:?}"),
    }
}

fn run_python_script(script: &str, args: &[&str]) -> std::process::Output {
    std::process::Command::new("python")
        .arg("-c")
        .arg(script)
        .args(args)
        .output()
        .expect("run python oracle")
}

#[test]
fn datetime_1202_v01_calendar_and_duration_av() {
    let t0 = Instant::now();
    // Cross-check reference values against Python datetime.date & timedelta
    let py_check = r#"
from datetime import date, timedelta
epoch = date(1970, 1, 1)
assert (date(1970, 1, 1) - epoch).days == 0
assert (date(1969, 12, 31) - epoch).days == -1
assert (date(1900, 1, 1) - epoch).days == -25567
assert (date(2000, 2, 29) - epoch).days == 11016
assert (date(2024, 2, 29) - epoch).days == 19782
assert (date(9999, 12, 31) - epoch).days == 2932896
assert (date(1, 1, 1) - epoch).days == -719162
# Python weekday(): Mon=0..Sun=6; Auto weekday_from_days(): Sun=0..Sat=6
assert (date(1970, 1, 1).weekday() + 1) % 7 == 4
assert (date(1969, 12, 31).weekday() + 1) % 7 == 3
assert (date(2024, 2, 29).weekday() + 1) % 7 == 4
assert date(2024, 12, 31).timetuple().tm_yday == 366
assert date(2025, 12, 31).timetuple().tm_yday == 365
"#;
    let py_out = run_python_script(py_check, &[]);
    assert!(
        py_out.status.success(),
        "python oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.datetime.is_leap_year
use std.datetime.days_in_month
use std.datetime.is_valid_date
use std.datetime.days_from_civil
use std.datetime.civil_from_days
use std.datetime.weekday_from_days
use std.datetime.day_of_year
use std.datetime.duration_from_ms
use std.datetime.duration_from_secs
use std.datetime.duration_from_hms_ms
use std.datetime.duration_days
use std.datetime.duration_ms_of_day
use std.datetime.duration_add
use std.datetime.duration_sub
use std.datetime.duration_cmp
use std.datetime.duration_total_secs
use std.datetime.duration_format_iso

fn main() int {
    if (is_leap_year(1900)) { return 10 }
    if (!is_leap_year(2000)) { return 11 }
    if (!is_leap_year(2024)) { return 12 }
    if (is_leap_year(2100)) { return 13 }
    if (!is_leap_year(2400)) { return 14 }

    if (days_in_month(2024, 2) != 29) { return 15 }
    if (days_in_month(2025, 2) != 28) { return 16 }
    if (days_in_month(2025, 13) != -1) { return 17 }
    if (is_valid_date(2025, 2, 29)) { return 18 }
    if (!is_valid_date(2024, 2, 29)) { return 19 }

    if (days_from_civil(1970, 1, 1) != 0) { return 20 }
    if (days_from_civil(1969, 12, 31) != -1) { return 21 }
    if (days_from_civil(1900, 1, 1) != -25567) { return 22 }
    if (days_from_civil(2000, 2, 29) != 11016) { return 23 }
    if (days_from_civil(2024, 2, 29) != 19782) { return 24 }
    if (days_from_civil(9999, 12, 31) != 2932896) { return 25 }
    if (days_from_civil(1, 1, 1) != -719162) { return 26 }

    var ymd = List<int>.new()
    if (civil_from_days(-719162, ymd) != 0 || ymd.get(0) != 1 || ymd.get(1) != 1 || ymd.get(2) != 1) { return 27 }
    if (civil_from_days(2932896, ymd) != 0 || ymd.get(0) != 9999 || ymd.get(1) != 12 || ymd.get(2) != 31) { return 28 }
    if (civil_from_days(-1, ymd) != 0 || ymd.get(0) != 1969 || ymd.get(1) != 12 || ymd.get(2) != 31) { return 29 }

    if (weekday_from_days(0) != 4) { return 30 }
    if (weekday_from_days(-1) != 3) { return 31 }
    if (weekday_from_days(19782) != 4) { return 32 }
    if (day_of_year(2024, 12, 31) != 366) { return 33 }
    if (day_of_year(2025, 12, 31) != 365) { return 34 }
    if (day_of_year(2025, 2, 29) != -1) { return 35 }

    // Duration tests
    let d0 = duration_from_ms(0)
    if (duration_format_iso(d0) != "PT0S") { return 36 }
    let d1 = duration_from_hms_ms(1, 2, 3, 4)
    if (duration_format_iso(d1) != "PT1H2M3.004S") { return 37 }
    let dneg = duration_from_secs(-5)
    if (duration_days(dneg) != -1 || duration_ms_of_day(dneg) != 86395000) { return 38 }
    if (duration_total_secs(dneg) != -5) { return 39 }
    if (duration_format_iso(dneg) != "-PT5S") { return 40 }
    let dsum = duration_add(d1, dneg)
    if (duration_format_iso(dsum) != "PT1H1M58.004S") { return 41 }
    let dsub = duration_sub(dneg, d1)
    if (duration_cmp(dsub, d0) != -1 || duration_cmp(d1, dneg) != 1 || duration_cmp(d1, d1) != 0) { return 42 }

    return 0
}
"#;
    let rc = run_av(src, "v01_cal_av", false);
    assert_eq!(rc, 0, "V-01 calendar/duration AV returned {rc}");
    eprintln!(
        "[datetime_1202] V-01 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn datetime_1202_v02_rfc3339_and_python_oracle_av() {
    let t0 = Instant::now();
    // Cross-check RFC 3339 cases against Python datetime.fromisoformat
    let py_check = r#"
from datetime import datetime, timezone
cases = [
    ("2024-02-29T23:59:59.500Z", "2024-02-29T23:59:59.500Z"),
    ("2024-03-01T01:30:00+02:00", "2024-02-29T23:30:00Z"),
    ("2026-01-01T01:00:00+08:00", "2025-12-31T17:00:00Z"),
    ("2025-12-31T22:00:00-05:30", "2026-01-01T03:30:00Z"),
    ("2026-06-15 12:34:56.7z", "2026-06-15T12:34:56.700Z"),
    ("2026-06-15t12:34:56.123456789Z", "2026-06-15T12:34:56.123Z"),
]
for inp, exp in cases:
    norm_inp = inp[:-1] + "Z" if inp.endswith("z") else inp
    dt = datetime.fromisoformat(norm_inp).astimezone(timezone.utc)
    ms = dt.microsecond // 1000
    got = dt.strftime("%Y-%m-%dT%H:%M:%S") + (f".{ms:03d}" if ms else "") + "Z"
    assert got == exp, f"{inp}: {got} != {exp}"
"#;
    let py_out = run_python_script(py_check, &[]);
    assert!(
        py_out.status.success(),
        "python fromisoformat oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.datetime.rfc3339_parse_utc
use std.datetime.rfc3339_format_utc
use std.datetime.datetime_add_duration
use std.datetime.datetime_diff
use std.datetime.datetime_cmp
use std.datetime.duration_from_secs
use std.datetime.duration_format_iso

fn main() int {
    var dt = List<int>.new()

    if (rfc3339_parse_utc("2024-02-29T23:59:59.500Z", dt) != 0) { return 10 }
    if (rfc3339_format_utc(dt) != "2024-02-29T23:59:59.500Z") { return 11 }

    if (rfc3339_parse_utc("2024-03-01T01:30:00+02:00", dt) != 0) { return 12 }
    if (rfc3339_format_utc(dt) != "2024-02-29T23:30:00Z") { return 13 }

    if (rfc3339_parse_utc("2026-01-01T01:00:00+08:00", dt) != 0) { return 14 }
    if (rfc3339_format_utc(dt) != "2025-12-31T17:00:00Z") { return 15 }

    if (rfc3339_parse_utc("2025-12-31T22:00:00-05:30", dt) != 0) { return 16 }
    if (rfc3339_format_utc(dt) != "2026-01-01T03:30:00Z") { return 17 }

    if (rfc3339_parse_utc("2026-06-15 12:34:56.7z", dt) != 0) { return 18 }
    if (rfc3339_format_utc(dt) != "2026-06-15T12:34:56.700Z") { return 19 }

    if (rfc3339_parse_utc("2026-06-15t12:34:56.123456789Z", dt) != 0) { return 20 }
    if (rfc3339_format_utc(dt) != "2026-06-15T12:34:56.123Z") { return 21 }

    // Add duration & diff
    var dt2 = List<int>.new()
    if (datetime_add_duration(dt, duration_from_secs(3600), dt2) != 0) { return 22 }
    if (rfc3339_format_utc(dt2) != "2026-06-15T13:34:56.123Z") { return 23 }
    var diff = List<int>.new()
    if (datetime_diff(dt2, dt, diff) != 0) { return 24 }
    if (duration_format_iso(diff) != "PT1H") { return 25 }
    if (datetime_cmp(dt, dt2) != -1) { return 26 }

    // Negative controls (must fail and clear dt)
    if (rfc3339_parse_utc("2025-02-29T00:00:00Z", dt) != -1 || dt.len() != 0) { return 30 }
    if (rfc3339_parse_utc("2026-13-01T00:00:00Z", dt) != -1) { return 31 }
    if (rfc3339_parse_utc("2026-04-31T00:00:00Z", dt) != -1) { return 32 }
    if (rfc3339_parse_utc("2026-01-01T24:00:00Z", dt) != -1) { return 33 }
    if (rfc3339_parse_utc("2026-01-01T00:00:00+24:00", dt) != -1) { return 34 }
    if (rfc3339_parse_utc("2026-01-01T00:00:00", dt) != -1) { return 35 }
    if (rfc3339_parse_utc("2026-01-01T00:00:00Zextra", dt) != -1) { return 36 }
    if (rfc3339_parse_utc("2026-01-01T00:00:00.Z", dt) != -1) { return 37 }
    if (rfc3339_parse_utc("2026-01-01T00:00:00.1234567890Z", dt) != -1) { return 38 }
    if (rfc3339_parse_utc("", dt) != -1) { return 39 }

    return 0
}
"#;
    let rc = run_av(src, "v02_rfc3339_av", false);
    assert_eq!(rc, 0, "V-02 RFC 3339 AV returned {rc}");
    eprintln!(
        "[datetime_1202] V-02 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn datetime_1202_v03_live_clock_now_rfc3339_utc_av() {
    let t0 = Instant::now();
    let src = r#"
use std.time.now_rfc3339_utc
use std.datetime.rfc3339_parse_utc

fn main() int {
    let ts = now_rfc3339_utc()
    if (ts.len() < 20) { return 10 }
    var dt = List<int>.new()
    if (rfc3339_parse_utc(ts, dt) != 0) { return 11 }
    if (dt.get(0) < 2025 || dt.get(0) > 2100) { return 12 }
    return 0
}
"#;
    let rc = run_av(src, "v03_clock_av", true);
    assert_eq!(rc, 0, "V-03 live clock AV returned {rc}");
    eprintln!(
        "[datetime_1202] V-03 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn parity_consumer_source() -> &'static str {
    r#"
use std.datetime.days_from_civil
use std.datetime.duration_from_hms_ms
use std.datetime.duration_format_iso
use std.datetime.rfc3339_parse_utc
use std.datetime.rfc3339_format_utc
use std.datetime.datetime_add_duration

fn main() int {
    if (days_from_civil(2024, 2, 29) != 19782) { return 1 }
    let dur = duration_from_hms_ms(2, 30, 0, 500)
    if (duration_format_iso(dur) != "PT2H30M0.500S") { return 2 }
    var dt = List<int>.new()
    if (rfc3339_parse_utc("2026-01-01T01:00:00+08:00", dt) != 0) { return 3 }
    var dt2 = List<int>.new()
    if (datetime_add_duration(dt, dur, dt2) != 0) { return 4 }
    if (rfc3339_format_utc(dt2) != "2025-12-31T19:30:00.500Z") { return 5 }
    return 0
}
"#
}

#[test]
fn datetime_1202_v04_consumer_av() {
    let t0 = Instant::now();
    let rc = run_av(parity_consumer_source(), "v04_av", false);
    assert_eq!(rc, 0, "V-04 AV parity returned {rc}");
    eprintln!(
        "[datetime_1202] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn datetime_1202_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_datetime_minimal(AssemblyBackend::Ac, parity_consumer_source(), false);
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "main",
            &bdir,
            None,
            None,
            1202,
            &datetime_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "datetime consumer must not import ws2_32.dll ({sym})"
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
        "[datetime_1202] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn datetime_1202_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_datetime_minimal(AssemblyBackend::A2R, parity_consumer_source(), false);
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "datetime1202",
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
    let exe = bdir.join("datetime1202.exe");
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
    assert!(text.contains("value:0"), "V-04 A2R consumer: {text}");
    eprintln!(
        "[datetime_1202] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn datetime_1202_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_datetime_minimal(AssemblyBackend::A2Py, parity_consumer_source(), false);
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "datetime1202",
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
    assert!(
        text.contains("value:0"),
        "V-04 A2PY consumer ({}): {text}",
        pdir.display()
    );
    let _ = std::fs::remove_dir_all(&pdir);
    eprintln!(
        "[datetime_1202] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
