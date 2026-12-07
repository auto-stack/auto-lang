//! PLAN-1255 T-04: End-to-end CPython verification of the 48 new A2PY
//! platform runtime functions (completing 157/157 `PLATFORM_SOURCE_OPS`),
//! plus non-bloat negative control on pure non-sys programs.

use ace_a2x_core::{Family, SemanticView, TargetProvider};
use ace_a2x_python::rt_sys_ext::PY_PLATFORM_RT_EXT;
use ace_a2x_python::{python_runtime_source, PythonTargetProvider};
use ace_core::source::compile_language_source;
use std::path::PathBuf;
use std::process::Command;

fn find_python() -> String {
    if let Ok(p) = std::env::var("A2PY_PYTHON") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["python3", "python"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: Python interpreter not found on PATH and A2PY_PYTHON not set");
}

fn scratch_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/a2py_l1_1255")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a2py_platform_rt_157_ops_execute_via_cpython() {
    let dir = scratch_dir("rt_157_ops");
    let mut rt = python_runtime_source(&[]);
    rt.push_str(PY_PLATFORM_RT_EXT);
    std::fs::write(dir.join("a2x_py_runtime.py"), &rt).unwrap();

    let watch_dir = dir.join("watch_dir");
    std::fs::create_dir_all(&watch_dir).unwrap();
    let mmap_file = dir.join("mmap_sample.txt");
    std::fs::write(&mmap_file, b"hello-mmap-1255").unwrap();
    let lock_file = dir.join("lock_sample.txt");
    std::fs::write(&lock_file, b"lock-1255").unwrap();

    let watch_lit = watch_dir.to_string_lossy().replace('\\', "\\\\");
    let mmap_lit = mmap_file.to_string_lossy().replace('\\', "\\\\");
    let lock_lit = lock_file.to_string_lossy().replace('\\', "\\\\");
    let pipe_name = format!(r"\\.\pipe\plan1255_py_{}", std::process::id());
    let pipe_lit = pipe_name.replace('\\', "\\\\");

    let script = format!(
        r#"import os, sys, threading
from a2x_py_runtime import (
    A2X_PY_RUNTIME_VERSION,
    A2X_PY_RUNTIME_BODY_SHA256,
    a2x_port_call,
    _RT,
)

dep = f"{{A2X_PY_RUNTIME_VERSION}}@{{A2X_PY_RUNTIME_BODY_SHA256}}"
def p0(op): return a2x_port_call(op, 1, (), dep)
def p1(op, a): return a2x_port_call(op, 1, ("View",), dep, a)
def p2(op, a, b): return a2x_port_call(op, 1, ("View", "View"), dep, a, b)
def p3(op, a, b, c): return a2x_port_call(op, 1, ("View", "View", "View"), dep, a, b, c)
def p4(op, a, b, c, d): return a2x_port_call(op, 1, ("View", "View", "View", "View"), dep, a, b, c, d)
def p5(op, a, b, c, d, e): return a2x_port_call(op, 1, ("View", "View", "View", "View", "View"), dep, a, b, c, d, e)
def p6(op, a, b, c, d, e, f): return a2x_port_call(op, 1, ("View", "View", "View", "View", "View", "View"), dep, a, b, c, d, e, f)

# 1) io_write_some + mem_* + probe_*
assert p2("io.write_some", 1, b"probe-ok\n") > 0
assert p0("mem.page_size") == 4096
assert p0("mem.alloc_granularity") >= 4096
reg = p1("mem.alloc", 256)
assert reg > 0
assert p1("mem.mapped_len", reg) == 256
assert p1("mem.borrow", reg) == 1
assert p1("mem.unborrow", reg) == 0
assert p1("mem.unborrow", reg) == -4
assert p4("probe.openat", 0, b"x", 0, 0) == -10
assert p2("probe.write_fd", 0, b"x") == -10
assert p1("probe.close", 0) == -10

# 2) Wave 6-A: thread + atomic
assert p1("thread.query", 0) > 0
assert p1("thread.query", 1) >= 1
assert p1("thread.query", 2) == 0
th = p4("thread.spawn_work", 1, 20, 22, 0)
assert th > 0
assert p2("thread.join", th, 5000) == 42
assert p1("thread.is_finished", th) == 1
assert p1("thread.release", th) == 0

ah = p1("atomic.new", 10)
assert ah > 0
assert p1("atomic.load", ah) == 10
assert p2("atomic.fetch_add", ah, 5) == 10
assert p3("atomic.cas", ah, 15, 30) == 1
assert p2("atomic.swap", ah, 99) == 30
assert p1("atomic.load", ah) == 99
assert p3("atomic.wait", ah, 0, 0) == 0
assert p2("atomic.wake", ah, 1) == 0
assert p1("atomic.release", ah) == 0

# 3) Wave 6-B: udp + dns + ipc + tls_srv sentinel
s1 = p2("net.udp_bind", b"127.0.0.1", 0)
s2 = p2("net.udp_bind", b"127.0.0.1", 0)
assert s1 > 0 and s2 > 0
port2 = p3("net.udp_ctrl", s2, 0, 0)
assert port2 > 0
assert p3("mem.write_u8", reg, 0, 65) == 0
assert p3("mem.write_u8", reg, 1, 66) == 0
peer = f"127.0.0.1:{{port2}}".encode("utf-8")
assert p4("net.udp_send_to", s1, peer, reg, 2) == 2
recv_reg = p1("mem.alloc", 256)
assert p4("net.udp_recv_from", s2, recv_reg, 64, 2000) == 2
assert p3("net.udp_ctrl", s1, 1, 0) == 0
assert p3("net.udp_ctrl", s2, 1, 0) == 0

assert p4("net.dns_resolve", 4, b"localhost", reg, 0) > 0
assert p4("net.tls_srv_open", 0, b"c", 0, 0) == -10
assert p6("net.tls_srv_io", 0, 0, 0, 0, 0, 0) == -10

if sys.platform == "win32":
    srv = p4("net.ipc_open", 0, b"{pipe_lit}", 0, 0)
    assert srv > 0
    creg = p1("mem.alloc", 64)
    sreg = p1("mem.alloc", 64)
    assert p3("mem.write_u8", creg, 0, 77) == 0
    cli_box = []
    def _cli():
        c = p4("net.ipc_open", 1, b"{pipe_lit}", 0, 0)
        assert c > 0
        assert p6("net.ipc_io", c, 1, creg, 0, 1, 1000) == 1
        cli_box.append(c)
    t = threading.Thread(target=_cli)
    t.start()
    assert p2("net.ipc_accept", srv, 2000) == srv
    assert p6("net.ipc_io", srv, 0, sreg, 0, 1, 2000) == 1
    assert p2("mem.read_u8", sreg, 0) == 77
    t.join()
    assert p6("net.ipc_io", cli_box[0], 2, 0, 0, 0, 0) == 0
    assert p6("net.ipc_io", srv, 2, 0, 0, 0, 0) == 0

# 4) Wave 6-C: fsx + sys_info + dl
assert p4("file.attr_op", 0, b"{mmap_lit}", 0, 0) == 1
mh = p2("file.mmap_open", b"{mmap_lit}", 0)
assert mh > 0
assert p5("file.mmap_ctrl", mh, 0, 0, 0, 0) == 15
assert p5("file.mmap_ctrl", mh, 1, reg, 0, 5) == 5
assert p2("mem.read_u8", reg, 0) == ord("h")
assert p5("file.mmap_ctrl", mh, 2, 0, 0, 0) == 0

wh = p4("file.watch_op", 0, b"{watch_lit}", reg, 0)
assert wh > 0
with open(os.path.join("{watch_lit}", "new.txt"), "wb") as f:
    f.write(b"1")
wlen = p4("file.watch_op", 1, str(wh).encode("utf-8"), reg, 0)
assert wlen > 0
assert p4("file.watch_op", 2, str(wh).encode("utf-8"), reg, 0) == 0

if sys.platform == "win32":
    fh = p2("file.open_bytes", b"{lock_lit}", 1)
    assert fh > 0
    assert p3("file.lock_op", fh, 0, 3) == 0
    assert p3("file.lock_op", fh, 1, 0) == 0
    assert p1("file.close", fh) == 0

assert p3("sys.info_str", 0, reg, 0) > 0
assert p1("sys.info_i32", 0) >= 1
assert p1("sys.info_i32", 1) == 4096

if sys.platform == "win32":
    dlh = p1("dl.open", b"kernel32.dll")
    assert dlh > 0
    symh = p2("dl.sym", dlh, b"GetCurrentProcessId")
    assert symh > 0
    assert p3("dl.call", symh, 0, 0) > 0
    assert p1("dl.close", dlh) == 0

print("A2PY_157_E2E_OK")
"#
    );
    std::fs::write(dir.join("driver.py"), &script).unwrap();
    let out = Command::new(find_python())
        .arg("driver.py")
        .current_dir(&dir)
        .output()
        .expect("run python");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "A2PY 157 E2E failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("A2PY_157_E2E_OK"));
}

#[test]
fn a2py_pure_program_has_zero_sys_ext_bloat() {
    let src = "fn main() int { return 42 }";
    let compiled = compile_language_source(src, "pure.at", &[]).expect("compile");
    let view = SemanticView::from_checked(&compiled.checked).expect("view");
    assert!(!view.has_platform_ops());
    let rt = PythonTargetProvider
        .runtime_source(&view, Family::Scalar)
        .expect("runtime_source");
    assert!(
        !rt.contains("_A2X_EXT_PORT_SPECS"),
        "pure program runtime must not contain rt_sys_ext"
    );
}
