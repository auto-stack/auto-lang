//! PLAN-1205 T-02:
//! - V-01: Pure-Auto bounded Thompson NFA `std.regex` core syntax, find,
//!   find_all, replace_first, replace_all, and Python `re` cross-oracle.
//! - V-02: Unicode character classes (`\d`/`\w`/`\s` over `std.unicode`),
//!   `(?i)` case-insensitive matching, ReDoS linear-time proof (`(a+)+b`),
//!   and negative syntax controls.
//! - V-03: Same-source `std.regex` consumer across Windows AV, native AC PE,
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
        .join(format!("../../target/regex1205/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_regex_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "unicode" | "regex"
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

fn regex_grants() -> Vec<String> {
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
    let prod = compile_regex_minimal(AssemblyBackend::Av, src);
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
        &regex_grants(),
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
fn regex_1205_v01_core_syntax_and_python_oracle_av() {
    let t0 = Instant::now();
    let py_check = r##"
import re
assert re.search(r"^(ab)+[0-9]{2,4}$", "abab123") is not None
assert re.search(r"cat|dog", "my doggie").span() == (3, 6)
assert [m.span() for m in re.finditer(r"[a-z]+", "12abc34de5")] == [(2, 5), (7, 9)]
assert re.sub(r"[0-9]+", "#", "a12b345c", count=1) == "a#b345c"
assert re.sub(r"[0-9]+", "#", "a12b345c") == "a#b#c"
assert len(list(re.finditer(r"a*", "b"))) == 2
"##;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python re oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r##"
use std.regex.regex_validate
use std.regex.regex_is_match
use std.regex.regex_find
use std.regex.regex_find_all
use std.regex.regex_replace_first
use std.regex.regex_replace_all

fn main() int {
    if (regex_validate("^(ab)+[0-9]{2,4}$") != 0) { return 10 }
    if (regex_is_match("^(ab)+[0-9]{2,4}$", "abab123") != 1) { return 11 }
    if (regex_is_match("^(ab)+[0-9]{2,4}$", "abab1") != 0) { return 12 }
    if (regex_is_match("^(ab)+[0-9]{2,4}$", "abab12345") != 0) { return 13 }

    var sp = List<int>.new()
    if (regex_find("cat|dog|bird", "my doggie", sp) != 1 || sp.get(0) != 3 || sp.get(1) != 6) { return 14 }
    if (regex_find("a.c", "a\nc", sp) != 0) { return 15 }
    if (regex_find("[^0-9]+", "123abc45", sp) != 1 || sp.get(0) != 3 || sp.get(1) != 6) { return 16 }

    var all = List<int>.new()
    let cnt = regex_find_all("[a-z]+", "12abc34de5", all)
    if (cnt != 2 || all.get(0) != 2 || all.get(1) != 5 || all.get(2) != 7 || all.get(3) != 9) { return 17 }

    // Empty-match termination
    let ecnt = regex_find_all("a*", "b", all)
    if (ecnt != 2) { return 18 }

    if (regex_replace_first("[0-9]+", "a12b345c", "#") != "a#b345c") { return 19 }
    if (regex_replace_all("[0-9]+", "a12b345c", "#") != "a#b#c") { return 20 }
    return 0
}
"##;
    let rc = run_av(src, "v01_core_av");
    assert_eq!(rc, 0, "V-01 regex core AV returned {rc}");
    eprintln!(
        "[regex_1205] V-01 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn regex_1205_v02_unicode_redos_and_negatives_av() {
    let t0 = Instant::now();
    let src = r#"
use std.regex.regex_validate
use std.regex.regex_is_match
use std.regex.regex_find

fn main() int {
    // Unicode \d, \w, \s
    if (regex_is_match("^\\d+$", "12٥") != 1) { return 10 }
    if (regex_is_match("^\\w+$", "a_中한") != 1) { return 11 }
    if (regex_is_match("^\\s+$", " \t\u{00a0}\u{3000}") != 1) { return 12 }

    // (?i) case-insensitive with std.unicode.to_lower_cp
    if (regex_is_match("(?i)^hello$", "HeLLo") != 1) { return 13 }
    if (regex_is_match("(?i)^é+$", "Éé") != 1) { return 14 }

    // ReDoS linear-time proof: (a+)+b on 25 'a's + 'c'
    if (regex_is_match("^(a+)+b$", "aaaaaaaaaaaaaaaaaaaaaaaaac") != 0) { return 15 }

    // Negative syntax controls
    if (regex_validate("(abc") != -1) { return 20 }
    if (regex_validate("[a-z") != -1) { return 21 }
    if (regex_validate("*abc") != -1) { return 22 }
    if (regex_validate("a{5,2}") != -1) { return 23 }
    if (regex_validate("abc\\") != -1) { return 24 }
    if (regex_validate("a{65}") != -1) { return 25 }

    var sp = List<int>.new()
    if (regex_find("(unclosed", "abc", sp) != -1) { return 26 }
    return 0
}
"#;
    let rc = run_av(src, "v02_uni_av");
    assert_eq!(rc, 0, "V-02 regex unicode/ReDoS AV returned {rc}");
    eprintln!(
        "[regex_1205] V-02 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn parity_consumer_source() -> &'static str {
    r##"
use std.regex.regex_is_match
use std.regex.regex_match
use std.regex.regex_replace_all

fn main() int {
    if (regex_is_match("(?i)^(cat|dog)+[0-9]{2}$", "CatDog42") != 1) { return 1 }
    if (regex_is_match("^(a+)+b$", "aaaaaaaaaaaaaaaaac") != 0) { return 2 }
    if (regex_replace_all("\\d+", "x1y22z", "#") != "x#y#z") { return 3 }
    if (regex_match("^hello$", "hello") != 1 || regex_match("[unclosed", "a") != -1) { return 4 }
    return 0
}
"##
}

#[test]
fn regex_1205_v03_consumer_av() {
    let t0 = Instant::now();
    let rc = run_av(parity_consumer_source(), "v03_av");
    assert_eq!(rc, 0, "V-03 AV parity returned {rc}");
    eprintln!(
        "[regex_1205] V-03 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn regex_1205_v03_consumer_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_regex_minimal(AssemblyBackend::Ac, parity_consumer_source());
    let bdir = scratch("v03_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "main",
            &bdir,
            None,
            None,
            1205,
            &regex_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "regex consumer must not import ws2_32.dll ({sym})"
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
        "[regex_1205] V-03 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn regex_1205_v03_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_regex_minimal(AssemblyBackend::A2R, parity_consumer_source());
    let store = scratch("v03_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "regex1205",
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
    let exe = bdir.join("regex1205.exe");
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
        "[regex_1205] V-03 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn regex_1205_v03_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_regex_minimal(AssemblyBackend::A2Py, parity_consumer_source());
    let store = scratch("v03_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "regex1205",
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
        "[regex_1205] V-03 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
