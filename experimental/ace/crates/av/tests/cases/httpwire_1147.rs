//! PLAN-1147 T-09 first slice: the shared HTTP/1.x wire parser. Pure Auto
//! over a buffer region; the same source runs on AV, A2R and A2PY.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};

const PRELUDE: &str = "use std.httpwire.status_of
use std.httpwire.content_length_of
use std.httpwire.chunked_of
use std.httpwire.head_end_of
";

/// Emits `push` statements for one byte list (the Auto face has no string
/// literal→bytes conversion that survives repeated use).
fn list_decl(name: &str, text: &str) -> String {
    let mut out = format!("    let {name} = List<int>.new()
");
    for b in text.bytes() {
        out.push_str(&format!("    {name}.push({b})
"));
    }
    out
}

const BODY_HEAD: &str = r#"
fn put(region int, off int, data List<int>) int {
    var k = 0
    for k < data.len() {
        let w = mem_write_u8(region, off + k, data.get(k))
        k = k + 1
    }
    return off + data.len()
}

fn main() int {
"#;

fn body() -> String {
    let mut s = String::from(BODY_HEAD);
    s.push_str(&list_decl("m1", "HTTP/1.1 206 Partial Content\r\nContent-Length: 300\r\nETag: \"abc\"\r\n\r\n"));
    s.push_str(&list_decl("m2", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nETag: W/\"weak\"\r\n\r\n"));
    s.push_str(&list_decl("m3", "HTP/1.1 200 OK\r\n\r\n"));
    s.push_str(&list_decl("m4", "HTTP/1.1 200 OK\r\n"));
    s.push_str(&list_decl("m5", "HTTP/1.1 200 OK\r\nContent-Length: 3x\r\n\r\n"));
    s.push_str(r#"
    let r = mem_alloc(512)
    if (r < 0) { return 100 - r }
    let o = put(r, 0, m1)
    if (head_end_of(r, o) != o) { return 200 }
    if (status_of(r, o) != 206) { return 201 }
    if (content_length_of(r, o) != 300) { return 202 }
    if (chunked_of(r, o) != 0) { return 203 }

    let r2 = mem_alloc(512)
    if (r2 < 0) { return 300 - r2 }
    let p = put(r2, 0, m2)
    if (status_of(r2, p) != 200) { return 301 }
    if (content_length_of(r2, p) != -1) { return 302 }
    if (chunked_of(r2, p) != 1) { return 303 }

    let r3 = mem_alloc(64)
    if (r3 < 0) { return 400 - r3 }
    let q = put(r3, 0, m3)
    if (status_of(r3, q) != -21) { return 401 }

    let r4 = mem_alloc(64)
    if (r4 < 0) { return 500 - r4 }
    let u = put(r4, 0, m4)
    if (head_end_of(r4, u) != -23) { return 501 }

    let r5 = mem_alloc(64)
    if (r5 < 0) { return 600 - r5 }
    let v = put(r5, 0, m5)
    if (content_length_of(r5, v) != -22) { return 601 }
    return 0
}
"#);
    s
}

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/hw1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile(backend: AssemblyBackend) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), format!("{PRELUDE}{}", body()))],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!("compile {backend:?}: {} {} @{:?}", ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span)
        })
}

fn grants() -> Vec<String> {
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
        "platform.net.connect".into(),
        "platform.net.write".into(),
        "platform.net.read".into(),
        "platform.net.close".into(),
    ]
}

#[test]
fn httpwire_1147_parses_heads_av() {
    let prod = compile(AssemblyBackend::Av);
    let store = scratch("av_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let value = match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    };
    eprintln!("[httpwire_1147] AV {value:?}");
    assert_eq!(value, Value::I32(0), "AV parses every head shape");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpwire_1147_parses_heads_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile(AssemblyBackend::A2R);
    let store = scratch("a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store, "hw1147", "app", 16 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch("a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("hw.exe");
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
    eprintln!("[httpwire_1147] A2R {text}");
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(text.contains("value:0"), "A2R parses every head shape: {text}");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn httpwire_1147_parses_heads_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile(AssemblyBackend::A2Py);
    let store = scratch("a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store, "hw1147", "app", 16 << 20, PythonTargetProvider, &prod,
    )
    .unwrap();
    let pdir = scratch("a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let text = format!(
        "exit={:?} stdout={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim()
    );
    eprintln!("[httpwire_1147] A2PY {text}");
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    assert!(text.contains("value:0"), "A2PY parses every head shape: {text}");
}

#[test]
fn httpwire_1147_parses_content_range_av() {
    let mut head: Vec<u8> = Vec::new();
    head.extend_from_slice(b"HTTP/1.1 206 Partial Content");
    head.extend_from_slice(&[13, 10]);
    head.extend_from_slice(b"Content-Length: 200");
    head.extend_from_slice(&[13, 10]);
    head.extend_from_slice(b"Content-Range: bytes 100-299/300");
    head.extend_from_slice(&[13, 10, 13, 10]);
    let mut pushes = String::new();
    for b in &head {
        pushes.push_str(&format!("    hd.push({b})
"));
    }
    let src = format!(
        "use std.httpwire.content_range_start
use std.httpwire.content_length_of
fn main() int {{
    let hd = List<int>.new()
{pushes}    let r = mem_alloc(256)
    var k = 0
    for k < hd.len() {{
        let w = mem_write_u8(r, k, hd.get(k))
        k = k + 1
    }}
    if (content_range_start(r, hd.len()) != 100) {{ return 701 }}
    if (content_length_of(r, hd.len()) != 200) {{ return 702 }}
    return 0
}}
"
    );
    let prod = compile_src(&src);
    let store = scratch("range_store");
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    let value = match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    };
    eprintln!("[httpwire_1147] range AV {value:?}");
    assert_eq!(value, Value::I32(0), "Content-Range start and length parse");
}

fn compile_src(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}
