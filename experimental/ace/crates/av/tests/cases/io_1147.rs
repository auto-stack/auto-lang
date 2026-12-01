//! PLAN-1147 T-04: the `std.io` streaming contract on real files — one copy
//! loop over the platform ports, verified by the host on the bytes it reads
//! back. AV fast group; the A2R leg is an explicit toolchain leg.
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

const PRELUDE: &str = "use std.bytestream.copy_stream\nuse std.sysplat_win.pf_open\nuse std.sysplat_win.pf_read_some\nuse std.sysplat_win.pf_write_some\nuse std.sysplat_win.pf_close\nuse std.sysplat_win.OPEN_READ\nuse std.sysplat_win.OPEN_WRITE\nuse std.sysplat_win.OPEN_CREATE\nuse std.sysplat_win.OPEN_TRUNCATE\n";

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/io1147t/{tag}"));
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

fn compile(src: &str, backend: AssemblyBackend) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(
        &[("main.at".to_string(), format!("{PRELUDE}{src}"))],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| panic!("compile: {} {} @{:?}", ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span))
}

fn run_av(src: &str, tag: &str) -> Value {
    let prod = compile(src, AssemblyBackend::Av);
    let store = scratch(&format!("{tag}_store"));
    let target = PackageAvTarget::cold(&store, &prod).expect("av cold");
    let mut backend = Win32PlatformIo::default();
    let out = target.run_platform_value_with(
        &ace_av_core::ExecLimits {
            max_steps: 64_000_000,
            wall: std::time::Duration::from_secs(60),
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

/// Writes `n` bytes `i % 251` to path via a buffer-free 8-way fill, copies
/// read→write through std.io, and returns the copied count.
fn copy_src(src: &str, dst: &str, chunk: i32, limit: i32) -> String {
    format!(
        r#"
fn fill(region int, n int, k int) int {{
    if (k + 8 <= n) {{
        let a = mem_write_u8(region, k, k % 251)
        let b = mem_write_u8(region, k + 1, (k + 1) % 251)
        let c = mem_write_u8(region, k + 2, (k + 2) % 251)
        let d = mem_write_u8(region, k + 3, (k + 3) % 251)
        let e = mem_write_u8(region, k + 4, (k + 4) % 251)
        let f = mem_write_u8(region, k + 5, (k + 5) % 251)
        let g = mem_write_u8(region, k + 6, (k + 6) % 251)
        let h = mem_write_u8(region, k + 7, (k + 7) % 251)
        return fill(region, n, k + 8)
    }}
    if (k >= n) {{
        return 0
    }}
    let one = mem_write_u8(region, k, k % 251)
    return fill(region, n, k + 1)
}}

fn main() int {{
    let total = 4096
    let inr = mem_alloc(total)
    if (inr < 0) {{ return 1000 - inr }}
    let f = fill(inr, total, 0)
    if (f != 0) {{ return 1100 - f }}
    let h = pf_open("{src}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (h < 0) {{ return 1200 - h }}
    var off = 0
    for (off < total) {{
        let w = pf_write_some(h, inr, off, total - off)
        if (w <= 0) {{ return 1300 - w }}
        off = off + w
    }}
    let c0 = pf_close(h)
    if (c0 != 0) {{ return 1400 - c0 }}

    let r = mem_alloc({chunk})
    if (r < 0) {{ return 1500 - r }}
    let rd = pf_open("{src}", OPEN_READ())
    if (rd < 0) {{ return 1600 - rd }}
    let wr = pf_open("{dst}", OPEN_CREATE() + OPEN_TRUNCATE() + OPEN_WRITE())
    if (wr < 0) {{ return 1700 - wr }}
    let n = copy_stream(rd, wr, r, {chunk}, {limit})
    let c1 = pf_close(rd)
    let c2 = pf_close(wr)
    let f1 = mem_free(inr)
    let f2 = mem_free(r)
    if (n < 0) {{ return 2000 - n }}
    if (c1 != 0) {{ return 2100 - c1 }}
    if (c2 != 0) {{ return 2200 - c2 }}
    return n
}}
"#
    )
}

#[test]
fn io_1147_copy_300_bytes_av() {
    let dir = scratch("copy300");
    let src = fwd(&dir.join("in.bin"));
    let dst = fwd(&dir.join("out.bin"));
    let v = run_av(&copy_src(&src, &dst, 64, 0), "copy300_av");
    let copied = match v {
        Value::I32(n) => n,
        other => panic!("value {other:?}"),
    };
    let out = std::fs::read(dir.join("out.bin")).expect("host reads the copy");
    eprintln!("[io_1147] copy300 copied={copied} out_len={} ", out.len());
    assert_eq!(copied, 4096, "the whole input is copied");
    assert_eq!(out.len(), 4096, "host sees every byte");
    for (i, b) in out.iter().enumerate() {
        assert_eq!(*b, (i % 251) as u8, "byte {i}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn io_1147_copy_honours_limit_av() {
    let dir = scratch("copylimit");
    let src = fwd(&dir.join("in.bin"));
    let dst = fwd(&dir.join("out.bin"));
    let v = run_av(&copy_src(&src, &dst, 1024, 300), "copylimit_av");
    let copied = match v {
        Value::I32(n) => n,
        other => panic!("value {other:?}"),
    };
    let out = std::fs::read(dir.join("out.bin")).expect("host reads the copy");
    eprintln!("[io_1147] copylimit copied={copied} out_len={}", out.len());
    assert_eq!(copied, 300, "the limit caps the transfer");
    assert_eq!(out.len(), 300, "host sees exactly the limited bytes");
    for (i, b) in out.iter().enumerate() {
        assert_eq!(*b, (i % 251) as u8, "byte {i}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn io_1147_bad_chunk_is_named_av() {
    let dir = scratch("copybad");
    let src = fwd(&dir.join("in.bin"));
    let dst = fwd(&dir.join("out.bin"));
    let v = run_av(&copy_src(&src, &dst, 70000, 0), "copybad_av");
    let code = match v {
        Value::I32(n) => n,
        other => panic!("value {other:?}"),
    };
    eprintln!("[io_1147] bad chunk -> {code}");
    assert_eq!(code, 2004, "copy_stream returns BAD_ARG (-4), the probe encodes 2000 - n: {code}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_1147_copy_300_bytes_a2r() {
    use ace_a2x_rust::RustTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let dir = scratch("copy300_a2r");
    let src = fwd(&dir.join("in.bin"));
    let dst = fwd(&dir.join("out.bin"));
    let prod = compile(&copy_src(&src, &dst, 64, 0), AssemblyBackend::A2R);
    let store = scratch("copy300_a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "io1147",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("copy300_a2r_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join("io.exe");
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
    let host = std::fs::read(dir.join("out.bin")).unwrap_or_default();
    eprintln!(
        "[io_1147] copy300 A2R exit={:?} stdout={:?} out_len={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim(),
        host.len()
    );
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0), "A2R copy exit");
    assert_eq!(host.len(), 4096, "A2R host sees every byte");
    for (i, b) in host.iter().enumerate() {
        assert_eq!(*b, (i % 251) as u8, "A2R byte {i}");
    }
}

#[cfg(feature = "test-toolchain")]
#[test]
fn io_1147_copy_a2py() {
    use ace_a2x_python::PythonTargetProvider;
    use ace_a2x_store::modules::packages::PackageA2xTarget;
    let dir = scratch("copy_a2py");
    let src = fwd(&dir.join("in.bin"));
    let dst = fwd(&dir.join("out.bin"));
    let prod = compile(&copy_src(&src, &dst, 64, 0), AssemblyBackend::A2Py);
    let store = scratch("copy_a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "io1147",
        "app",
        16 << 20,
        PythonTargetProvider,
        &prod,
    )
    .unwrap();
    let pdir = scratch("copy_a2py_build");
    for (p, c) in &target.current.files {
        std::fs::write(pdir.join(p), c).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("python");
    let run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &pdir, &[]).unwrap();
    let host = std::fs::read(dir.join("out.bin")).unwrap_or_default();
    eprintln!(
        "[io_1147] copy A2PY exit={:?} stdout={:?} out_len={}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout).trim(),
        host.len()
    );
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&pdir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(run.exit_code, Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(host.len(), 4096, "A2PY host sees every byte");
    for (i, b) in host.iter().enumerate() {
        assert_eq!(*b, (i % 251) as u8, "A2PY byte {i}");
    }
}
