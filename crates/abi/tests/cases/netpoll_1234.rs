//! PLAN-1068 / PLAN-1234: A2R and A2PY loopback verification for `std.netpoll`
//! (`net_poll_ready` / `auto.platform.net.poll_ready.v1`).

use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/p1234_netpoll/{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn make_netpoll_src(port: u16) -> String {
    format!(
        r#"
use std.netpoll.POLL_READ
use std.netpoll.POLL_WRITE
use std.netpoll.netpoll_wait_one

fn main() int {{
    let bad = netpoll_wait_one(-1, POLL_READ(), 10)
    if (bad != -2) {{ return 301 }}
    let sock = net_tcp_connect("127.0.0.1", {port})
    if (sock <= 0) {{ return 302 }}
    let w = netpoll_wait_one(sock, POLL_WRITE(), 1000)
    if (w < 0) {{ return 303 }}
    let r = netpoll_wait_one(sock, POLL_READ(), 2000)
    if (r <= 0) {{ return 304 }}
    let _c = net_tcp_close(sock)
    return 1234
}}"#
    )
}

fn compile_sys(backend: AssemblyBackend, src: &str) -> PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs =
        assemble_stdlib_sys_inputs(&[("main.at".to_string(), src.to_string())], "app::main", &mut ctx)
            .unwrap();
    inputs.retain(|m| {
        m.package == "app"
            || matches!(
                m.id.as_str(),
                "bytes" | "text" | "syscommon" | "sysplat_win" | "sysplat_netpoll" | "netpoll"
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

fn find_python() -> String {
    for cand in [
        std::env::var("A2PY_PYTHON").unwrap_or_default(),
        std::env::var("AUTO_PYTHON_HOME")
            .map(|h| format!("{h}\\python.exe"))
            .unwrap_or_default(),
        r"D:\autostack\.tools\a2py-py314-numpy\python.exe".to_string(),
        r"C:\Python314\python.exe".to_string(),
        "python".to_string(),
    ] {
        if cand.is_empty() {
            continue;
        }
        if let Ok(out) = std::process::Command::new(&cand).arg("--version").output() {
            if out.status.success() {
                return cand;
            }
        }
    }
    panic!("no usable Python interpreter found");
}

#[test]
fn netpoll_1234_loopback_a2r() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"pong");
            let _ = stream.flush();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    });

    let prod = compile_sys(AssemblyBackend::A2R, &make_netpoll_src(port));
    let store = scratch("a2r_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "np1234",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &prod,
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
    let exe = bdir.join("np1234.exe");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = std::process::Command::new(rustc);
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let (code, _out, err) =
        ace_core::link::run_deadlined_split(&mut cmd, std::time::Duration::from_secs(120))
            .expect("rustc spawn");
    assert_eq!(code, Some(0), "rustc failed: {err}");
    let run = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(
        run.status.success(),
        "exe failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "value:1234");
    let _ = srv.join();
}

#[test]
fn netpoll_1234_loopback_a2py() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"pong");
            let _ = stream.flush();
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    });

    let prod = compile_sys(AssemblyBackend::A2Py, &make_netpoll_src(port));
    let store = scratch("a2py_store");
    let target = PackageA2xTarget::cold_aggregates(
        &store,
        "np1234",
        "app",
        16 << 20,
        PythonTargetProvider::default(),
        &prod,
    )
    .unwrap();
    let bdir = scratch("a2py_build");
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let py_entry = target
        .current
        .files
        .iter()
        .find(|(p, c)| p.ends_with(".py") && c.contains("__main__"))
        .map(|(p, _)| p.as_str())
        .unwrap_or("main.py");
    let py = find_python();
    let run = std::process::Command::new(py)
        .args(["-I", "-B", py_entry])
        .current_dir(&bdir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_dir_all(&bdir);
    assert!(
        run.status.success(),
        "python failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "value:1234");
    let _ = srv.join();
}
