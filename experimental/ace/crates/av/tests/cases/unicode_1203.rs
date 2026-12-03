//! PLAN-1203 T-03:
//! - V-01: Unicode 16.0.0 classification & scalar/UTF-8 boundary checks
//!   cross-checked against Python `unicodedata` 16.0.0.
//! - V-02: 1:1 case mapping & full multi-scalar case folding (`ß`/`ẞ`/`ﬁ`/`ﬂ`/`ς`/`İ`)
//!   cross-checked against Python `str.casefold()`.
//! - V-03: UAX #15 NFD & NFC normalization (Latin precomposed/decomposed,
//!   combining mark CCC reordering, algorithmic Hangul syllables, idempotence)
//!   cross-checked against Python `unicodedata.normalize`.
//! - V-04: Same-source `std.unicode` consumer across Windows AV, native AC PE,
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
        .join(format!("../../target/unicode1203/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_unicode_minimal(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "path" | "unicode"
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

fn unicode_grants() -> Vec<String> {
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
    let prod = compile_unicode_minimal(AssemblyBackend::Av, src);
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
        &unicode_grants(),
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
fn unicode_1203_v01_classification_and_boundaries_av() {
    let t0 = Instant::now();
    let py_check = r#"
import unicodedata as ud
assert ud.unidata_version == "16.0.0"
assert chr(0x00A0).isspace() and chr(0x3000).isspace() and not chr(0x0041).isspace()
assert ud.category(chr(0x0665)) == "Nd" and ud.category(chr(0x0968)) == "Nd"
assert ud.category("中").startswith("L") and ud.category("한").startswith("L")
assert ud.combining(chr(0x0301)) == 230 and ud.combining(chr(0x0323)) == 220
assert len("A中😀") == 3 and len("A中😀".encode("utf-8")) == 8
"#;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.unicode.unicode_version
use std.unicode.is_valid_scalar
use std.unicode.scalar_count
use std.unicode.utf8_byte_len
use std.unicode.codepoints_to_utf8_bytes
use std.unicode.is_unicode_whitespace
use std.unicode.is_unicode_digit
use std.unicode.is_unicode_letter
use std.unicode.is_unicode_alnum
use std.unicode.is_unicode_mark
use std.unicode.combining_class

fn main() int {
    if (unicode_version() != "16.0.0") { return 10 }
    if (!is_valid_scalar(0) || !is_valid_scalar(1114111)) { return 11 }
    if (is_valid_scalar(-1) || is_valid_scalar(55296) || is_valid_scalar(57343) || is_valid_scalar(1114112)) { return 12 }

    if (scalar_count("A中😀") != 3) { return 13 }
    if (utf8_byte_len("A中😀") != 8) { return 14 }

    var bad = List<int>.new()
    bad.push(65)
    bad.push(55296)
    var outb = List<int>.new()
    if (codepoints_to_utf8_bytes(bad, outb) != -1 || outb.len() != 0) { return 15 }

    if (!is_unicode_whitespace(160) || !is_unicode_whitespace(12288) || is_unicode_whitespace(65)) { return 16 }
    if (!is_unicode_digit(1637) || !is_unicode_digit(2408) || is_unicode_digit(65)) { return 17 }
    if (!is_unicode_letter(20013) || !is_unicode_letter(54620) || is_unicode_letter(128512)) { return 18 }
    if (!is_unicode_alnum(1637) || !is_unicode_alnum(20013) || is_unicode_alnum(160)) { return 19 }
    if (!is_unicode_mark(769) || combining_class(769) != 230 || combining_class(803) != 220) { return 20 }
    return 0
}
"#;
    let rc = run_av(src, "v01_cls_av");
    assert_eq!(rc, 0, "V-01 classification AV returned {rc}");
    eprintln!(
        "[unicode_1203] V-01 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn unicode_1203_v02_case_folding_av() {
    let t0 = Instant::now();
    let py_check = r#"
assert "Straße".casefold() == "strasse"
assert "ẞ".casefold() == "ss"
assert "ﬁle".casefold() == "file"
assert "ﬂow".casefold() == "flow"
assert "ΣΟΦΟΣ".casefold() == "σοφοσ"
assert "σοφός".casefold() == "σοφόσ"
assert "Д".lower() == "д" and "д".upper() == "Д"
"#;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python casefold oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.unicode.to_lower_cp
use std.unicode.to_upper_cp
use std.unicode.case_fold_str
use std.unicode.case_eq_unicode

fn main() int {
    if (to_lower_cp(201) != 233 || to_upper_cp(233) != 201) { return 10 }
    if (to_lower_cp(1044) != 1076 || to_upper_cp(1076) != 1044) { return 11 }
    if (to_lower_cp(937) != 969 || to_upper_cp(969) != 937) { return 12 }

    if (case_fold_str("Straße") != "strasse") { return 13 }
    if (case_fold_str("ẞ") != "ss") { return 14 }
    if (case_fold_str("ﬁle") != "file") { return 15 }
    if (case_fold_str("ﬂow") != "flow") { return 16 }
    if (!case_eq_unicode("Straße", "STRASSE")) { return 17 }
    if (!case_eq_unicode("ΣΟΦΟΣ", "σοφος")) { return 18 }
    if (case_eq_unicode("abc", "abd")) { return 19 }
    return 0
}
"#;
    let rc = run_av(src, "v02_case_av");
    assert_eq!(rc, 0, "V-02 case folding AV returned {rc}");
    eprintln!(
        "[unicode_1203] V-02 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn unicode_1203_v03_normalization_nfc_nfd_av() {
    let t0 = Instant::now();
    let py_check = r#"
import unicodedata as ud
assert ud.normalize("NFD", "é") == "e\u0301"
assert ud.normalize("NFC", "e\u0301") == "é"
assert ud.normalize("NFD", "a\u0301\u0323") == "a\u0323\u0301"
assert ud.normalize("NFC", "a\u0301\u0323") == "\u1ea1\u0301"
assert ud.normalize("NFD", "한글") == "\u1112\u1161\u11ab\u1100\u1173\u11af"
assert ud.normalize("NFC", "\u1112\u1161\u11ab\u1100\u1173\u11af") == "한글"
"#;
    let py_out = run_python_script(py_check);
    assert!(
        py_out.status.success(),
        "python normalize oracle failed: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );

    let src = r#"
use std.unicode.normalize_nfd
use std.unicode.normalize_nfc
use std.unicode.normalize_nfd_cps
use std.unicode.normalize_nfc_cps
use std.unicode.is_nfd
use std.unicode.is_nfc

fn main() int {
    let nfd_e = normalize_nfd("é")
    if (nfd_e.len() != 2 || nfd_e.char_at(0).to_codepoint() != 101 || nfd_e.char_at(1).to_codepoint() != 769) { return 10 }
    if (normalize_nfc(nfd_e.clone()) != "é") { return 11 }
    if (!is_nfc("é") || is_nfd("é")) { return 12 }
    if (!is_nfd(nfd_e.clone()) || is_nfc(nfd_e)) { return 13 }

    // Canonical reordering: a + U+0301 (ccc=230) + U+0323 (ccc=220) -> a + U+0323 + U+0301 -> NFC U+1EA1 + U+0301
    var inp = List<int>.new()
    inp.push(97)
    inp.push(769)
    inp.push(803)
    var nfd_reord = List<int>.new()
    if (normalize_nfd_cps(inp, nfd_reord) != 0) { return 14 }
    if (nfd_reord.len() != 3 || nfd_reord.get(1) != 803 || nfd_reord.get(2) != 769) { return 15 }
    var nfc_reord = List<int>.new()
    if (normalize_nfc_cps(inp, nfc_reord) != 0) { return 16 }
    if (nfc_reord.len() != 2 || nfc_reord.get(0) != 7841 || nfc_reord.get(1) != 769) { return 17 }

    // Algorithmic Hangul syllables
    let nfd_hg = normalize_nfd("한글")
    if (nfd_hg.len() != 6) { return 18 }
    if (nfd_hg.char_at(0).to_codepoint() != 4370 || nfd_hg.char_at(1).to_codepoint() != 4449 || nfd_hg.char_at(2).to_codepoint() != 4523) { return 19 }
    if (normalize_nfc(nfd_hg.clone()) != "한글") { return 20 }
    if (normalize_nfd(nfd_hg.clone()) != nfd_hg) { return 21 }

    return 0
}
"#;
    let rc = run_av(src, "v03_norm_av");
    assert_eq!(rc, 0, "V-03 normalization AV returned {rc}");
    eprintln!(
        "[unicode_1203] V-03 PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

fn parity_consumer_source() -> &'static str {
    r#"
use std.unicode.unicode_version
use std.unicode.is_unicode_letter
use std.unicode.case_eq_unicode
use std.unicode.normalize_nfd
use std.unicode.normalize_nfc

fn main() int {
    if (unicode_version() != "16.0.0") { return 1 }
    if (!is_unicode_letter(20013)) { return 2 }
    if (!case_eq_unicode("Straße", "STRASSE")) { return 3 }
    let d = normalize_nfd("한글é")
    if (d.len() != 8) { return 4 }
    if (normalize_nfc(d) != "한글é") { return 5 }
    return 0
}
"#
}

#[test]
fn unicode_1203_v04_consumer_av() {
    let t0 = Instant::now();
    let rc = run_av(parity_consumer_source(), "v04_av");
    assert_eq!(rc, 0, "V-04 AV parity returned {rc}");
    eprintln!(
        "[unicode_1203] V-04 AV PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[test]
fn unicode_1203_v04_consumer_ac_pe() {
    let t0 = Instant::now();
    let prod = compile_unicode_minimal(AssemblyBackend::Ac, parity_consumer_source());
    let bdir = scratch("v04_ac_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &prod.compiled.checked,
            "main",
            &bdir,
            None,
            None,
            1203,
            &unicode_grants(),
        )
        .expect("AC build_checked_with_capabilities");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read AC PE");
    let report = audit_ordinary_net_pe_imports(&pe_bytes).expect("PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "unicode consumer must not import ws2_32.dll ({sym})"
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
        "[unicode_1203] V-04 AC PE PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn unicode_1203_v04_consumer_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_unicode_minimal(AssemblyBackend::A2R, parity_consumer_source());
    let store = scratch("v04_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "unicode1203",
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
    let exe = bdir.join("unicode1203.exe");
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
        "[unicode_1203] V-04 A2R PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(feature = "test-toolchain")]
#[test]
fn unicode_1203_v04_consumer_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let t0 = Instant::now();
    let prod = compile_unicode_minimal(AssemblyBackend::A2Py, parity_consumer_source());
    let store = scratch("v04_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "unicode1203",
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
        "[unicode_1203] V-04 A2PY PASS elapsed={:.3}s",
        t0.elapsed().as_secs_f64()
    );
}
