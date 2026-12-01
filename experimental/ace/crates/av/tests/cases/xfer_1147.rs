//! PLAN-1147 T-06: the explicitly authorized per-transfer budget path.
//! AV fast group: a 12 MiB file transfer through one open transfer, a low
//! limit that refuses at that limit, and the frozen 1 MiB run budget still
//! refusing the same program without a transfer open.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};

const PRELUDE: &str = "use std.sysplat_win.pf_open\nuse std.sysplat_win.pf_write_some\nuse std.sysplat_win.pf_close\nuse std.sysplat_win.OPEN_WRITE\nuse std.sysplat_win.OPEN_CREATE\nuse std.sysplat_win.OPEN_TRUNCATE\n";

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/xfer1147/{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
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
    ]
}

fn compile(src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), format!("{PRELUDE}{src}"))],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

fn run_av(src: &str, tag: &str) -> Value {
    let prod = compile(src);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 512_000_000,
            wall: std::time::Duration::from_secs(120),
            ..ace_av_core::ExecLimits::default()
        },
        &ace_av_core::CancelFlag::default(),
        None,
        &grants(),
        &mut backend,
    );
    let _ = std::fs::remove_dir_all(&store);
    match out {
        Ok((ace_av_core::ExecOutcome::Success { value, .. }, _)) => value,
        Ok((other, _)) => panic!("av outcome {other:?}"),
        Err(e) => panic!("av run: {e}"),
    }
}

/// Writes `chunks` x 4096 bytes; returns 0 on success or the negative status
/// encoded as 1000 - status. Open/close always run.
fn write_src(path: &str, chunks: i32, begin: i32) -> String {
    format!(
        r#"
fn main() int {{
    let region = mem_alloc(4096)
    if (region < 0) {{ return 100 - region }}
    var k = 0
    for (k < 4096) {{
        let w = mem_write_u8(region, k, k % 251)
        k = k + 1
    }}
    let h = pf_open("{path}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{ return 200 - h }}
    if ({begin} == 1) {{
        let b = transfer_begin(0)
        if (b != 0) {{ return 300 - b }}
    }}
    if ({begin} == 2) {{
        let b = transfer_begin(1048576)
        if (b != 0) {{ return 310 - b }}
    }}
    var written = 0
    var i = 0
    var rc = 0
    for (rc == 0 && i < {chunks}) {{
        let w = pf_write_some(h, region, 0, 4096)
        if (w < 0) {{ rc = w }}
        if (w > 0) {{ written = written + w }}
        i = i + 1
    }}
    let stat = transfer_stat(1)
    let c = pf_close(h)
    if ({begin} != 0) {{
        let e = transfer_end()
        if (e != 0) {{ return 400 - e }}
    }}
    if (c != 0) {{ return 500 - c }}
    if (rc != 0) {{ return 1000 - rc }}
    if ({begin} != 0 && stat != written) {{ return 600 + (stat - written) }}
    return written
}}
"#
    )
}

#[test]
fn xfer_1147_twelve_mib_through_one_transfer_av() {
    let dir = scratch("twelve");
    let path = fwd(&dir.join("big.bin"));
    // 3072 x 4096 = 12,582,912 bytes = 12 MiB, well above the frozen 1 MiB.
    let v = run_av(&write_src(&path, 3072, 1), "twelve_av");
    let size = std::fs::metadata(dir.join("big.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] 12 MiB through a transfer: value={v:?} file={size:?}");
    assert_eq!(v, Value::I32(12_582_912), "the transfer path carries 12 MiB");
    assert_eq!(size, Some(12_582_912), "host sees the 12 MiB file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn xfer_1147_low_limit_refuses_at_its_limit_av() {
    let dir = scratch("low");
    let path = fwd(&dir.join("low.bin"));
    // 300 x 4096 = 1,228,800 bytes; the 1 MiB transfer limit must stop it.
    let v = run_av(&write_src(&path, 300, 2), "low_av");
    let code = match v {
        Value::I32(n) => n,
        other => panic!("value {other:?}"),
    };
    let size = std::fs::metadata(dir.join("low.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] 1 MiB limit: probe={code} file={size:?}");
    assert_eq!(code, 1009, "BUDGET (-9) surfaced from the low-limit transfer");
    assert_eq!(size, Some(1_048_576), "exactly the limit reached the disk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn xfer_1147_old_path_still_at_one_mib_av() {
    let dir = scratch("old");
    let path = fwd(&dir.join("old.bin"));
    let v = run_av(&write_src(&path, 300, 0), "old_av");
    let code = match v {
        Value::I32(n) => n,
        other => panic!("value {other:?}"),
    };
    let size = std::fs::metadata(dir.join("old.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] no transfer: probe={code} file={size:?}");
    assert_eq!(code, 1009, "the frozen run budget still refuses at 1 MiB");
    assert_eq!(size, Some(1_048_576), "exactly 1 MiB reached the disk");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- explicit toolchain legs: the same source on real rustc / real Python --

#[cfg(feature = "test-toolchain")]
fn compile_end(src: &str, backend: AssemblyBackend) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), format!("{PRELUDE}{src}"))],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {}", ds[0].module, ds[0].diagnostic.message))
}

#[cfg(feature = "test-toolchain")]
fn run_a2r(src: &str, tag: &str) -> String {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile_end(src, AssemblyBackend::A2R);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "xfer1147", "app", 32 << 20, RustTargetProvider::v1(), &prod,
    )
    .unwrap();
    let bdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("xfer.exe");
    let mut cmd = std::process::Command::new(
        std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()),
    );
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
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    format!(
        "exit={:?} stdout={:?}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim()
    )
}

#[cfg(feature = "test-toolchain")]
fn run_a2py(src: &str, tag: &str) -> String {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let prod = compile_end(src, AssemblyBackend::A2Py);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &store, "xfer1147", "app", 32 << 20, PythonTargetProvider, &prod,
    )
    .unwrap();
    let pdir = scratch(&format!("{tag}_build"));
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    format!(
        "exit={:?} stdout={:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim()
    )
}

#[cfg(feature = "test-toolchain")]
#[test]
fn xfer_1147_twelve_mib_a2r() {
    let dir = scratch("twelve_a2r");
    let path = fwd(&dir.join("big.bin"));
    let out = run_a2r(&write_src(&path, 3072, 1), "twelve_a2r");
    let size = std::fs::metadata(dir.join("big.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] A2R 12 MiB: {out} file={size:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.contains("value:12582912"), "A2R transfer carries 12 MiB: {out}");
    assert_eq!(size, Some(12_582_912), "A2R host sees the 12 MiB file");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn xfer_1147_low_limit_a2r() {
    let dir = scratch("low_a2r");
    let path = fwd(&dir.join("low.bin"));
    let out = run_a2r(&write_src(&path, 300, 2), "low_a2r");
    let size = std::fs::metadata(dir.join("low.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] A2R 1 MiB limit: {out} file={size:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.contains("value:1009"), "A2R refuses at its transfer limit: {out}");
    assert_eq!(size, Some(1_048_576), "A2R stops at exactly the limit");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn xfer_1147_twelve_mib_a2py() {
    let dir = scratch("twelve_a2py");
    let path = fwd(&dir.join("big.bin"));
    let out = run_a2py(&write_src(&path, 3072, 1), "twelve_a2py");
    let size = std::fs::metadata(dir.join("big.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] A2PY 12 MiB: {out} file={size:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.contains("value:12582912"), "A2PY transfer carries 12 MiB: {out}");
    assert_eq!(size, Some(12_582_912), "A2PY host sees the 12 MiB file");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn xfer_1147_low_limit_a2py() {
    let dir = scratch("low_a2py");
    let path = fwd(&dir.join("low.bin"));
    let out = run_a2py(&write_src(&path, 300, 2), "low_a2py");
    let size = std::fs::metadata(dir.join("low.bin")).map(|m| m.len()).ok();
    eprintln!("[xfer_1147] A2PY 1 MiB limit: {out} file={size:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.contains("value:1009"), "A2PY refuses at its transfer limit: {out}");
    assert_eq!(size, Some(1_048_576), "A2PY stops at exactly the limit");
}
