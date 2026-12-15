//! PLAN-1276 T-04: Wave 9-A (`std.yaml`, `std.xml`, `std.toml`, `std.mime`)
//! six-backend conformance (AV, AC bare-metal PE <= 512 KiB zero OS DLLs,
//! A2R rustc, A2PY python, A2C cl, A2TS node).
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
const KEEP_IDS: &[&str] = &["bytes", "conv", "yaml", "xml", "toml", "mime"];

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
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/wave9a_1276/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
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
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1276)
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
    eprintln!("[wave9a_formats_1276] {tag} AC PE_BYTES={}", pe_bytes.len());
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
fn wave9a_1276_yaml_xml_toml_mime_six_backends() {
    let yaml_src = r#"
use std.yaml.yaml_parse
use std.yaml.yaml_get
use std.yaml.yaml_get_int
use std.yaml.yaml_get_bool
use std.yaml.YAML_ERR_INDENT

fn main() int {
    var ytbl = List<int>.new()
    let ysrc = "---\napp: \"ace\"\nserver:\n  port: 8080\n  tls: true\n"
    let yrc = yaml_parse(ysrc, ytbl)
    if (yrc != 0 || yaml_get(ytbl, "app") != "ace" || yaml_get_int(ytbl, "server.port", 0) != 8080 || !yaml_get_bool(ytbl, "server.tls", false)) {
        return 1
    }
    var ytbl2 = List<int>.new()
    if (yaml_parse("\tbad: 1", ytbl2) != YAML_ERR_INDENT()) { return 2 }
    return 1276
}
"#;
    verify_all_six_backends("wave9a_yaml", yaml_src, 1276);

    let xml_src = r#"
use std.xml.xml_parse_events
use std.xml.xml_event_count
use std.xml.xml_ns_prefix
use std.xml.xml_local_name
use std.xml.xml_escape
use std.xml.xml_unescape
use std.xml.XML_ERR_MISMATCH

fn main() int {
    var xev = List<int>.new()
    let xrc = xml_parse_events("<?xml version=\"1.0\"?><ns:root id=\"1\">a &amp; b<!--c--></ns:root>", xev)
    if (xrc != 0 || xml_event_count(xev) < 4 || xml_ns_prefix("ns:root") != "ns" || xml_local_name("ns:root") != "root") {
        return 3
    }
    if (xml_unescape(xml_escape("<a&b>")) != "<a&b>") { return 4 }
    var xev2 = List<int>.new()
    if (xml_parse_events("<a></b>", xev2) != XML_ERR_MISMATCH()) { return 5 }
    return 1276
}
"#;
    verify_all_six_backends("wave9a_xml", xml_src, 1276);

    let toml_src = r#"
use std.toml.toml_parse
use std.toml.toml_get
use std.toml.toml_get_int
use std.toml.TOML_ERR_DUPLICATE

fn main() int {
    var ttbl = List<int>.new()
    let tsrc = "name = \"auto\"\n[db]\nport = 5432\n[[nodes]]\nid = 7\n"
    let trc = toml_parse(tsrc, ttbl)
    if (trc != 0 || toml_get(ttbl, "name") != "auto" || toml_get_int(ttbl, "db.port", 0) != 5432 || toml_get_int(ttbl, "nodes.0.id", 0) != 7) {
        return 6
    }
    var ttbl2 = List<int>.new()
    if (toml_parse("a = 1\na = 2\n", ttbl2) != TOML_ERR_DUPLICATE()) { return 7 }
    return 1276
}
"#;
    verify_all_six_backends("wave9a_toml", toml_src, 1276);

    let mime_src = r#"
use std.mime.mime_parse_type
use std.mime.mime_by_ext
use std.mime.mime_is_text
use std.mime.mime_part_add
use std.mime.mime_part_count
use std.mime.mime_part_filename
use std.mime.mime_part_body
use std.mime.mime_multipart_build
use std.mime.mime_multipart_parse
use std.mime.MIME_ERR_BOUNDARY

fn main() int {
    var mp = List<Str>.new()
    if (mime_parse_type("Text/Plain; charset=utf-8", mp) != 0 || mp.remove(0) != "text/plain" || !mime_is_text("application/json")) {
        return 8
    }
    if (mime_by_ext(".yaml") != "application/yaml") { return 9 }
    var parts = List<int>.new()
    mime_part_add(parts, "field", "hello.txt", "text/plain", "world")
    let payload = mime_multipart_build("BND1276", parts)
    var oparts = List<int>.new()
    if (mime_multipart_parse("BND1276", payload, oparts) != 0 || mime_part_count(oparts) != 1 || mime_part_filename(oparts, 0) != "hello.txt" || mime_part_body(oparts, 0) != "world") {
        return 10
    }
    var op2 = List<int>.new()
    if (mime_multipart_parse("BND1276", "--BND1276\r\n", op2) != MIME_ERR_BOUNDARY()) { return 11 }
    return 1276
}
"#;
    verify_all_six_backends("wave9a_mime", mime_src, 1276);
}
