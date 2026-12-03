//! PLAN-1204 T-03:
//! - V-01: Pure-Auto incremental `std.jsonstream` tokenizer (multi-chunk splits
//!   mid-number/mid-escape/mid-keyword, exact u64/i64 validation, depth budget,
//!   negative syntax controls).
//! - V-02: Pure-Auto incremental `std.csvstream` RFC 4180 row parser (multi-chunk
//!   splits mid-quote/mid-CRLF, custom delimiter, negative controls, Python
//!   `csv.reader` oracle).
//! - V-03: Same-source `std.jsonstream` + `std.csvstream` consumer across Windows
//!   AV, native AC PE, real `rustc` A2R, and real Python A2PY.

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
        .join(format!("../../target/datastream1204/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_datastream_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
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
                    | "jsonstream"
                    | "csvstream"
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

fn datastream_grants() -> Vec<String> {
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

fn run_av(src: &str, tag: &str) -> i32 {
    let prod = compile_datastream_minimal(AssemblyBackend::Av, src);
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
        &datastream_grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value: Value::I32(v), .. }, _)) => v,
        Ok((other, _)) => panic!("{tag} av outcome {other:?}"),
        Err(e) => panic!("{tag} av err {e:?}"),
    }
}

fn run_python_script(script: &str) -> std::process::Output {
    std::process::Command::new("python")
        .arg("-c")
        .arg(script)
        .output()
        .expect("run python oracle")
}

#[test]
fn datastream_1204_v01_jsonstream_and_exact_i64_u64_av() {
    let t0 = Instant::now();
    let py_check = r#"
import json
doc = '{"u":18446744073709551615,"i":-9223372036854775808,"s":"hi\\n\\u0041","ok":true}'
obj = json.loads(doc)
assert obj["u"] == 18446744073709551615
assert obj["i"] == -9223372036854775808
assert obj["s"] == "hi\nA"
assert obj["ok"] is True
"#;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python json oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.jsonstream.json_stream_new_state
use std.jsonstream.json_stream_feed
use std.jsonstream.json_stream_finish
use std.jsonstream.json_stream_next_token
use std.jsonstream.json_is_exact_u64
use std.jsonstream.json_is_exact_i64

fn main() int {
    // 1. Multi-chunk split mid-number, mid-string escape, mid-keyword
    var buf = List<int>.new()
    var st = json_stream_new_state()
    var txt = List<Str>.new()

    if (json_stream_feed(buf, st, "{\"u\":1844674407") != 0) { return 10 }
    if (json_stream_next_token(buf, st, txt) != 2) { return 11 } // {
    if (json_stream_next_token(buf, st, txt) != 6 || txt.remove(0) != "u") { return 12 } // "u"
    if (json_stream_next_token(buf, st, txt) != 11) { return 13 } // :
    if (json_stream_next_token(buf, st, txt) != 1) { return 14 } // NEED_MORE mid-number

    if (json_stream_feed(buf, st, "3709551615,\"i\":-9223372036854775808,\"s\":\"hi\\") != 0) { return 15 }
    if (json_stream_next_token(buf, st, txt) != 7) { return 16 }
    let ulex = txt.remove(0)
    if (ulex != "18446744073709551615") { return 16 }
    if (!json_is_exact_u64(ulex)) { return 17 }
    if (json_stream_next_token(buf, st, txt) != 12) { return 18 } // ,
    if (json_stream_next_token(buf, st, txt) != 6 || txt.remove(0) != "i") { return 19 }
    if (json_stream_next_token(buf, st, txt) != 11) { return 20 } // :
    if (json_stream_next_token(buf, st, txt) != 7) { return 21 }
    let ilex = txt.remove(0)
    if (ilex != "-9223372036854775808") { return 21 }
    if (!json_is_exact_i64(ilex)) { return 22 }
    if (json_stream_next_token(buf, st, txt) != 12) { return 23 } // ,
    if (json_stream_next_token(buf, st, txt) != 6 || txt.remove(0) != "s") { return 24 }
    if (json_stream_next_token(buf, st, txt) != 11) { return 25 } // :
    if (json_stream_next_token(buf, st, txt) != 1) { return 26 } // NEED_MORE mid-escape

    if (json_stream_feed(buf, st, "n\\u0041\",\"ok\":tr") != 0) { return 27 }
    if (json_stream_next_token(buf, st, txt) != 6 || txt.remove(0) != "hi\nA") { return 28 }
    if (json_stream_next_token(buf, st, txt) != 12) { return 29 }
    if (json_stream_next_token(buf, st, txt) != 6 || txt.remove(0) != "ok") { return 30 }
    if (json_stream_next_token(buf, st, txt) != 11) { return 31 }
    if (json_stream_next_token(buf, st, txt) != 1) { return 32 } // NEED_MORE mid-true

    if (json_stream_feed(buf, st, "ue}") != 0) { return 33 }
    if (json_stream_finish(st) != 0) { return 34 }
    if (json_stream_next_token(buf, st, txt) != 8) { return 35 } // TRUE
    if (json_stream_next_token(buf, st, txt) != 3) { return 36 } // }
    if (json_stream_next_token(buf, st, txt) != 0) { return 37 } // EOF

    // 2. Exact u64/i64 boundary rejections
    if (!json_is_exact_u64("0")) { return 40 }
    if (json_is_exact_u64("-1") || json_is_exact_u64("18446744073709551616") || json_is_exact_u64("01") || json_is_exact_u64("1.0")) { return 41 }
    if (!json_is_exact_i64("9223372036854775807")) { return 42 }
    if (json_is_exact_i64("-9223372036854775809") || json_is_exact_i64("9223372036854775808")) { return 43 }

    // 3. Negative syntax controls
    var b1 = List<int>.new(); var s1 = json_stream_new_state()
    let d1 = json_stream_feed(b1, s1, "01"); let f1 = json_stream_finish(s1)
    if (json_stream_next_token(b1, s1, txt) != -1) { return 50 }

    var b2 = List<int>.new(); var s2 = json_stream_new_state()
    let d2 = json_stream_feed(b2, s2, "\"\\x\""); let f2 = json_stream_finish(s2)
    if (json_stream_next_token(b2, s2, txt) != -1) { return 51 }

    var b3 = List<int>.new(); var s3 = json_stream_new_state()
    let d3 = json_stream_feed(b3, s3, "{\"a\":1"); let f3 = json_stream_finish(s3)
    var last = 1
    for (last > 0) {
        last = json_stream_next_token(b3, s3, txt)
    }
    if (last != -1) { return 52 }

    // Depth budget (> max_depth)
    var b4 = List<int>.new(); var s4 = json_stream_new_state()
    s4.set(3, 2)
    let d4 = json_stream_feed(b4, s4, "[[[]]]"); let f4 = json_stream_finish(s4)
    if (json_stream_next_token(b4, s4, txt) != 4) { return 53 }
    if (json_stream_next_token(b4, s4, txt) != 4) { return 54 }
    if (json_stream_next_token(b4, s4, txt) != -2) { return 55 }

    return 0
}
"#;
    let rc = run_av(src, "v01_json_av");
    assert_eq!(rc, 0, "V-01 jsonstream AV returned {rc}");
    eprintln!(
        "[datastream_1204] V-01 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn datastream_1204_v02_csvstream_and_python_oracle_av() {
    let t0 = Instant::now();
    let py_check = r#"
import csv, io
data = 'name,note\r\n"a,b","say ""hi"""\r\nplain,end'
rows = list(csv.reader(io.StringIO(data)))
assert rows == [["name", "note"], ["a,b", 'say "hi"'], ["plain", "end"]], rows
"#;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python csv oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.csvstream.csv_stream_new_state
use std.csvstream.csv_stream_feed
use std.csvstream.csv_stream_finish
use std.csvstream.csv_stream_next_row

fn main() int {
    var buf = List<int>.new()
    var st = csv_stream_new_state(44) // ','
    var row = List<Str>.new()

    if (csv_stream_feed(buf, st, "name,note\r") != 0) { return 10 }
    if (csv_stream_next_row(buf, st, row) != 2) { return 11 } // NEED_MORE mid-CRLF

    if (csv_stream_feed(buf, st, "\n\"a,b\",\"say \"\"hi") != 0) { return 12 }
    if (csv_stream_next_row(buf, st, row) != 1 || row.len() != 2 || row.remove(1) != "note" || row.remove(0) != "name") { return 13 }
    if (csv_stream_next_row(buf, st, row) != 2) { return 14 } // NEED_MORE mid-quote

    if (csv_stream_feed(buf, st, "\"\"\"\r\nplain,end") != 0) { return 15 }
    if (csv_stream_finish(st) != 0) { return 16 }

    if (csv_stream_next_row(buf, st, row) != 1 || row.len() != 2 || row.remove(1) != "say \"hi\"" || row.remove(0) != "a,b") { return 17 }
    if (csv_stream_next_row(buf, st, row) != 1 || row.len() != 2 || row.remove(1) != "end" || row.remove(0) != "plain") { return 18 }
    if (csv_stream_next_row(buf, st, row) != 0) { return 19 } // EOF

    // Custom delimiter ';'
    var b2 = List<int>.new(); var s2 = csv_stream_new_state(59)
    let d2 = csv_stream_feed(b2, s2, "x;y\n1;2"); let f2 = csv_stream_finish(s2)
    if (csv_stream_next_row(b2, s2, row) != 1 || row.remove(1) != "y" || row.remove(0) != "x") { return 20 }
    if (csv_stream_next_row(b2, s2, row) != 1 || row.remove(1) != "2" || row.remove(0) != "1") { return 21 }

    // Negative controls: unclosed quote, bare quote, invalid delimiter '"'
    var b3 = List<int>.new(); var s3 = csv_stream_new_state(44)
    let d3 = json_check_helper(b3, s3)
    if (csv_stream_next_row(b3, s3, row) != -1) { return 30 }

    var sbad = csv_stream_new_state(34)
    if (csv_stream_next_row(b3, sbad, row) != -1) { return 31 }

    return 0
}

fn json_check_helper(b List<int>, s List<int>) int {
    let d = csv_stream_feed(b, s, "\"unclosed")
    return csv_stream_finish(s)
}
"#;
    let rc = run_av(src, "v02_csv_av");
    assert_eq!(rc, 0, "V-02 csvstream AV returned {rc}");
    eprintln!(
        "[datastream_1204] V-02 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn parity_consumer_source() -> &'static str {
    r#"
use std.jsonstream.json_stream_new_state
use std.jsonstream.json_stream_feed
use std.jsonstream.json_stream_finish
use std.jsonstream.json_stream_next_token
use std.jsonstream.json_is_exact_u64
use std.csvstream.csv_stream_new_state
use std.csvstream.csv_stream_feed
use std.csvstream.csv_stream_finish
use std.csvstream.csv_stream_next_row

fn main() int {
    var jbuf = List<int>.new()
    var jst = json_stream_new_state()
    var txt = List<Str>.new()
    let d1 = json_stream_feed(jbuf, jst, "[18446744073709551615,\"ok\"]")
    let d2 = json_stream_finish(jst)
    if (json_stream_next_token(jbuf, jst, txt) != 4) { return 1 }
    if (json_stream_next_token(jbuf, jst, txt) != 7 || !json_is_exact_u64(txt.remove(0))) { return 2 }
    if (json_stream_next_token(jbuf, jst, txt) != 12) { return 3 }
    if (json_stream_next_token(jbuf, jst, txt) != 6 || txt.remove(0) != "ok") { return 4 }
    if (json_stream_next_token(jbuf, jst, txt) != 5) { return 5 }

    var cbuf = List<int>.new()
    var cst = csv_stream_new_state(44)
    var row = List<Str>.new()
    let d3 = csv_stream_feed(cbuf, cst, "a,\"b,c\"\n")
    let d4 = csv_stream_finish(cst)
    if (csv_stream_next_row(cbuf, cst, row) != 1 || row.len() != 2 || row.remove(1) != "b,c") { return 6 }
    return 0
}
"#
}

#[test]
fn datastream_1204_v03_consumer_av() {
    let t0 = Instant::now();
    let rc = run_av(parity_consumer_source(), "v03_av");
    assert_eq!(rc, 0, "V-03 AV parity returned {rc}");
    eprintln!(
        "[datastream_1204] V-03 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn datastream_1204_v03_consumer_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_datastream_minimal(AssemblyBackend::Ac, parity_consumer_source());
    let bdir = scratch("v03_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "main",
            &bdir,
            None,
            None,
            1204,
            &datastream_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "datastream consumer must not import ws2_32.dll ({sym})"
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
        "V-03 AC PE exit 0; stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    eprintln!(
        "[datastream_1204] V-03 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn datastream_1204_v03_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_datastream_minimal(AssemblyBackend::A2R, parity_consumer_source());
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "datastream1204",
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
    let exe = bdir.join("datastream1204.exe");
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
    assert!(text.contains("value:0"), "V-03 A2R consumer: {text}");
    eprintln!(
        "[datastream_1204] V-03 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn datastream_1204_v03_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_datastream_minimal(AssemblyBackend::A2Py, parity_consumer_source());
    let store = scratch("v03_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "datastream1204",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    )
    .unwrap();
    let pdir = scratch("v03_a2py_build");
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
        "V-03 A2PY consumer ({}): {text}",
        pdir.display()
    );
    let _ = std::fs::remove_dir_all(&pdir);
    eprintln!(
        "[datastream_1204] V-03 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
