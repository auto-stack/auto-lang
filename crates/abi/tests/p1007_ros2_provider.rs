//! PLAN-1007 T-C05: Real ROS2 Humble (`rclrs`) provider ABI + AV scheduler
//! live verification on Linux/WSL (`#![cfg(all(target_os = "linux", not(target_env = "musl")))]`).
//!
//! Coverage:
//! 1. `AddTwoInts` service roundtrip against `/opt/ros/humble/lib/demo_nodes_cpp/add_two_ints_server`
//!    plus absent-service timeout (`-110`).
//! 2. `sensor_msgs/msg/Image` (`64 KiB` and `1 MiB`) zero-extra-copy pub/sub via
//!    `AceEventHostCtx` + `ForeignView` + `rclpy` checksum cross-check, paired
//!    with both provider-side `_copy` (`copy_mode=1`) and host-side `view_materialize`
//!    negative controls. (External C/RMW/FastDDS allocations are reported as `unknown`.)
//! 3. Negative controls: QoS mismatch, ROS2 message type mismatch, and clean
//!    owner release of queued `ForeignView`s on `ros_shutdown`.
#![cfg(all(target_os = "linux", not(target_env = "musl")))]

use ace_abi::rust_provider::{
    build_cargo_provider, describe_rust_provider, inspect_rust_elf_cdylib, open_session_from_build,
    ros2_humble_provider_source, F0Session, RustProviderBuild,
};
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use std::alloc::{GlobalAlloc, Layout, System};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

static HOST_THRESHOLD: AtomicUsize = AtomicUsize::new(usize::MAX);
static HOST_LARGE_ALLOCS: AtomicUsize = AtomicUsize::new(0);
static HOST_LARGE_BYTES: AtomicUsize = AtomicUsize::new(0);
static HOST_ALL_ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct HostMeterAlloc;

#[global_allocator]
static HOST_ALLOC: HostMeterAlloc = HostMeterAlloc;

#[inline]
fn host_note_alloc(size: usize) {
    HOST_ALL_ALLOCS.fetch_add(1, Ordering::Relaxed);
    if size >= HOST_THRESHOLD.load(Ordering::Relaxed) {
        HOST_LARGE_ALLOCS.fetch_add(1, Ordering::Relaxed);
        HOST_LARGE_BYTES.fetch_add(size, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for HostMeterAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        host_note_alloc(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        host_note_alloc(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        host_note_alloc(new_size);
        System.realloc(ptr, layout, new_size)
    }
}

fn host_meter_begin(threshold: usize) {
    HOST_THRESHOLD.store(threshold, Ordering::SeqCst);
    HOST_LARGE_ALLOCS.store(0, Ordering::SeqCst);
    HOST_LARGE_BYTES.store(0, Ordering::SeqCst);
    HOST_ALL_ALLOCS.store(0, Ordering::SeqCst);
}

fn host_meter_stat() -> (usize, usize, usize) {
    let stats = (
        HOST_LARGE_ALLOCS.load(Ordering::SeqCst),
        HOST_LARGE_BYTES.load(Ordering::SeqCst),
        HOST_ALL_ALLOCS.load(Ordering::SeqCst),
    );
    HOST_THRESHOLD.store(usize::MAX, Ordering::SeqCst);
    stats
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn spawn(mut cmd: Command) -> Self {
        cmd.process_group(0);
        let child = cmd.spawn().expect("spawn ROS2 oracle child process");
        Self(Some(child))
    }

    fn try_wait(&mut self) -> Option<std::process::ExitStatus> {
        self.0.as_mut().and_then(|c| c.try_wait().ok().flatten())
    }
}

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let pgid = child.id();
            if pgid > 1 {
                unsafe {
                    kill(-(pgid as i32), 15);
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            let _ = child.kill();
            if pgid > 1 {
                unsafe {
                    kill(-(pgid as i32), 9);
                }
            }
            let _ = child.wait();
        }
    }
}

struct TempDirScope(PathBuf);

impl Drop for TempDirScope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh_temp_dir(tag: &str) -> TempDirScope {
    let dir = std::env::temp_dir().join(format!(
        "p1007-ros2-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp scope");
    TempDirScope(dir)
}

fn ros2_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("P1007_ROS2_PROVIDER_CACHE") {
        return PathBuf::from(dir);
    }
    PathBuf::from("/var/tmp/p1007-ros2-provider")
}

fn rustc_version_line() -> String {
    let out = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    assert!(out.status.success(), "rustc --version failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn cached_ros2_build() -> &'static RustProviderBuild {
    static BUILD: OnceLock<RustProviderBuild> = OnceLock::new();
    BUILD.get_or_init(|| {
        let src = ros2_humble_provider_source();
        let digest = auto_bindgen::rust_import::provider_digest(src);
        let root = ros2_cache_dir();
        std::fs::create_dir_all(&root).expect("create ros2 cache dir");
        let stamp_path = root.join(".provider_digest");
        let cdylib = root.join("cargo-unit/target/debug/libprovider_unit.so");
        let staticlib = root.join("cargo-unit/target/debug/libprovider_unit.a");
        let stamp_ok = std::fs::read_to_string(&stamp_path)
            .map(|s| s.trim() == digest)
            .unwrap_or(false);

        let build = if stamp_ok && cdylib.is_file() && staticlib.is_file() {
            describe_rust_provider(src, rustc_version_line(), cdylib, staticlib)
                .expect("describe cached ros2 provider")
        } else {
            let built = build_cargo_provider(&root, src).expect("build ros2_humble cargo provider");
            std::fs::write(&stamp_path, &digest).expect("write digest stamp");
            built
        };

        let so_bytes = std::fs::read(&build.cdylib).expect("read ros2 cdylib");
        let elf = inspect_rust_elf_cdylib(&so_bytes).expect("inspect ros2 ELF64 cdylib");
        for f in &build.manifest.functions {
            assert!(
                elf.exports.contains(&f.export),
                "missing ROS2 export `{}` in {:?}",
                f.export,
                elf.exports
            );
        }
        assert!(
            elf.needed.iter().any(|n| n.starts_with("librcl.so")),
            "expected librcl.so in DT_NEEDED: {:?}",
            elf.needed
        );
        assert!(
            elf.needed.iter().any(|n| n.starts_with("libc.so")),
            "expected libc.so in DT_NEEDED: {:?}",
            elf.needed
        );
        build
    })
}

fn open_ros2_session(gen: u64) -> std::mem::ManuallyDrop<F0Session> {
    let build = cached_ros2_build();
    // Keep FastDDS / rcl DSOs loaded for the process lifetime: dlclose() on
    // libfastrtps during test unwind can fault C++ singletons mid-process.
    std::mem::ManuallyDrop::new(
        open_session_from_build(build, gen).expect("dlopen + admit ros2 provider"),
    )
}

fn run_ros2_av(
    session: &mut F0Session,
    source: &str,
    host_threshold: Option<usize>,
) -> (ExecOutcome, String, (usize, usize, usize)) {
    session.session.table().reset_run_bytes();
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_ros2.at",
        &caps,
        &session.admitted,
    )
    .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lower");
    ace_av_core::mir_verify::verify_mir(&mir).expect("verify_mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &mir.owner,
        session.session.table_shared(),
    )
    .expect("verify_abc_foreign");
    let grants: Vec<String> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.capability.clone())
        .chain(caps)
        .collect();
    let mut console = ace_av::console_host::ConsoleCapture::default();
    let cancel = Arc::new(CancelFlag::new(false));
    if let Some(thresh) = host_threshold {
        host_meter_begin(thresh);
    }
    let exec_res = execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        &cancel,
        &grants,
        &mut console,
        session.session.table(),
    );
    let host_stats = if host_threshold.is_some() {
        host_meter_stat()
    } else {
        (0, 0, 0)
    };
    let (outcome, _) = exec_res.expect("execute_console_foreign");
    assert!(
        session.session.table_shared().run_bytes() <= ace_av_core::foreign_exec::MAX_RUN_BYTES,
        "foreign UTF-8 call bytes exceeded MAX_RUN_BYTES: {}",
        session.session.table_shared().run_bytes()
    );
    (
        outcome,
        String::from_utf8_lossy(&console.stdout).to_string(),
        host_stats,
    )
}

fn wait_for_file(path: &Path, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !path.is_file() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for marker file {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
#[ignore = "requires Linux ROS2 Humble environment (/opt/ros/humble) + cached rclrs cargo-home"]
fn ros2_add_two_ints_roundtrip_against_official_cpp_server() {
    let mut session = open_ros2_session(1);

    let srv_bin = "/opt/ros/humble/lib/demo_nodes_cpp/add_two_ints_server";
    assert!(
        Path::new(srv_bin).is_file(),
        "official Humble C++ add_two_ints_server not found at {srv_bin}"
    );
    let mut cmd = Command::new(srv_bin);
    cmd.args([
        "--ros-args",
        "-r",
        "__node:=p1007_c05_add_server",
        "-r",
        "add_two_ints:=/p1007/c05_add_two_ints",
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    let _server = ChildGuard::spawn(cmd);

    let ok_src = r#"
fn main() {
    let init = ros_init("ace_ros2_add", 1)
    let svc = ros_set_topic("/p1007/c05_add_two_ints")
    let s1 = ros_add_two_ints(41, 1, svc, 8000).wait
    let s2 = ros_add_two_ints(-17, 5, svc, 8000).wait
    print(init)
    print(s1)
    print(s2)
    ros_shutdown(0).wait
}
"#;
    let (outcome, stdout, _) = run_ros2_av(&mut session, ok_src, None);
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "unexpected AddTwoInts outcome: {outcome:?} stdout={stdout:?}"
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines, vec!["1", "42", "-12"], "stdout={stdout:?}");

    let absent_src = r#"
fn main() {
    let init = ros_init("ace_ros2_absent", 1)
    let svc = ros_set_topic("/p1007/c05_absent_service")
    print(init)
    let s = ros_add_two_ints(1, 2, svc, 400).wait
    print(s)
}
"#;
    let (absent_outcome, _, _) = run_ros2_av(&mut session, absent_src, None);
    match absent_outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(
                message.contains("-110"),
                "expected timeout status -110, got: {message}"
            );
        }
        other => panic!("expected clean timeout error for absent service, got {other:?}"),
    }
    let _ = run_ros2_av(
        &mut session,
        "fn main() {\n    ros_shutdown(0).wait\n}\n",
        None,
    );
}

#[test]
#[ignore = "requires Linux ROS2 Humble environment (/opt/ros/humble) + cached rclrs cargo-home"]
fn ros2_image_pubsub_zero_extra_copy_and_copy_metering() {
    let mut session = open_ros2_session(2);
    let scope = fresh_temp_dir("img");
    let ready_file = scope.0.join("rclpy_ready");
    let done_file = scope.0.join("rclpy_done");

    let py_script = scope.0.join("rclpy_sub_check.py");
    std::fs::write(
        &py_script,
        format!(
            r#"import pathlib, sys, time
import rclpy
from rclpy.node import Node
from rclpy.qos import QoSProfile, ReliabilityPolicy, HistoryPolicy
from sensor_msgs.msg import Image

ready = pathlib.Path({ready_file:?})
done = pathlib.Path({done_file:?})
expected = {{
    65536: (11, sum((i + 11) % 251 for i in range(65536))),
    1048576: (29, sum((i + 29) % 251 for i in range(1048576))),
}}
seen = {{}}

class SubCheck(Node):
    def __init__(self):
        super().__init__('p1007_c05_py_sub_check')
        qos = QoSProfile(
            reliability=ReliabilityPolicy.RELIABLE,
            history=HistoryPolicy.KEEP_LAST,
            depth=8,
        )
        self.create_subscription(Image, '/p1007/c05_img', self.cb, qos)

    def cb(self, msg):
        n = len(msg.data)
        if n in expected and n not in seen:
            seed, want = expected[n]
            got = sum(msg.data)
            if got != want:
                done.write_text(f"BAD_SUM size={{n}} got={{got}} want={{want}}")
                sys.exit(2)
            seen[n] = got

rclpy.init()
node = SubCheck()
ready.write_text("ready")
deadline = time.monotonic() + 12.0
while time.monotonic() < deadline and len(seen) < 2:
    rclpy.spin_once(node, timeout_sec=0.05)
if len(seen) == 2:
    done.write_text("OK")
else:
    done.write_text(f"MISSING {{sorted(seen.keys())}}")
node.destroy_node()
rclpy.shutdown()
"#
        ),
    )
    .expect("write rclpy script");

    let mut py_cmd = Command::new("python3");
    py_cmd
        .arg(&py_script)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut py_guard = ChildGuard::spawn(py_cmd);
    wait_for_file(&ready_file, Duration::from_secs(10));

    // Zero-extra-copy leg (64 KiB then 1 MiB) measured on BOTH provider Rust heap and host heap.
    let zero_copy_src = r#"
fn main() {
    let init = ros_init("ace_ros2_img", 2)
    let topic = ros_set_topic("/p1007/c05_img")
    let sub = ros_sub_image_start(topic, 1, 8, 0).wait
    let matched = ros_pub_prepare("/p1007/c05_img", 1, 2)

    let m1_set = ros_meter_begin("64k", 32768)
    let p1 = ros_pub_image("/p1007/c05_img", 65536, 11)
    let v1 = ros_sub_recv(sub, 5000).wait
    let n1 = view_len(v1)
    let b1_0 = view_at(v1, 0)
    let b1_last = view_at(v1, 65535)
    let c1 = view_close(v1)
    let prov_large_64k = ros_meter_stat("m", 0)

    let m2_set = ros_meter_begin("1m", 524288)
    let p2 = ros_pub_image("/p1007/c05_img", 1048576, 29)
    let v2 = ros_sub_recv(sub, 5000).wait
    let n2 = view_len(v2)
    let b2_0 = view_at(v2, 0)
    let b2_last = view_at(v2, 1048575)
    let c2 = view_close(v2)
    let prov_large_1m = ros_meter_stat("m", 0)

    ros_sub_stop(sub).wait
    print(init)
    print(matched)
    print(m1_set)
    print(p1)
    print(n1)
    print(b1_0)
    print(b1_last)
    print(c1)
    print(prov_large_64k)
    print(m2_set)
    print(p2)
    print(n2)
    print(b2_0)
    print(b2_last)
    print(c2)
    print(prov_large_1m)
}
"#;
    let (zc_outcome, zc_stdout, (host_large, host_bytes, host_all)) =
        run_ros2_av(&mut session, zero_copy_src, Some(32768));
    assert!(
        matches!(zc_outcome, ExecOutcome::Success { .. }),
        "zero-copy run failed: {zc_outcome:?} stdout={zc_stdout:?}"
    );
    let nums: Vec<i32> = zc_stdout
        .lines()
        .map(|l| l.trim().parse::<i32>().expect("numeric stdout line"))
        .collect();
    assert_eq!(nums.len(), 16, "stdout={zc_stdout:?}");
    assert_eq!(nums[0], 1, "ros_init");
    assert!(nums[1] >= 2, "matched count={}", nums[1]);
    assert_eq!(nums[3], 65536);
    assert_eq!(nums[4], 65536);
    assert_eq!(nums[5], 11);
    assert_eq!(nums[6], ((65535 + 11) % 251) as i32);
    assert_eq!(
        nums[8], 0,
        "provider zero-copy 64KiB large_allocs must be 0"
    );
    assert_eq!(nums[10], 1048576);
    assert_eq!(nums[11], 1048576);
    assert_eq!(nums[12], 29);
    assert_eq!(nums[13], ((1048575 + 29) % 251) as i32);
    assert_eq!(
        nums[15], 0,
        "provider zero-copy 1MiB large_allocs must be 0"
    );
    assert_eq!(
        host_large, 0,
        "host-side zero-copy path must have 0 large allocs (got bytes={host_bytes}, all={host_all})"
    );

    // Wait for external rclpy subscriber checksum verification.
    wait_for_file(&done_file, Duration::from_secs(16));
    let py_status = std::fs::read_to_string(&done_file).expect("read rclpy status");
    assert_eq!(py_status, "OK", "rclpy checksum check failed: {py_status}");
    let _ = py_guard.try_wait();

    // Negative control A: provider-side extra copy (`copy_mode=1`) shows >= 1 large provider alloc.
    let prov_copy_src = r#"
fn main() {
    let topic = ros_set_topic("/p1007/c05_img_copy")
    let sub = ros_sub_image_start(topic, 0, 4, 1).wait
    let matched = ros_pub_prepare("/p1007/c05_img_copy", 0, 1)
    let m = ros_meter_begin("copy", 524288)
    let p = ros_pub_image("/p1007/c05_img_copy", 1048576, 7)
    let v = ros_sub_recv(sub, 5000).wait
    let n = view_len(v)
    let copy_large = ros_meter_stat("m", 0)
    let copy_bytes = ros_meter_stat("m", 1)
    view_close(v)
    ros_sub_stop(sub).wait
    print(matched)
    print(m)
    print(p)
    print(n)
    print(copy_large)
    print(copy_bytes)
}
"#;
    let (pc_outcome, pc_stdout, _) = run_ros2_av(&mut session, prov_copy_src, None);
    assert!(
        matches!(pc_outcome, ExecOutcome::Success { .. }),
        "provider copy control failed: {pc_outcome:?}"
    );
    let pc_nums: Vec<i32> = pc_stdout
        .lines()
        .map(|l| l.trim().parse::<i32>().expect("numeric stdout"))
        .collect();
    assert_eq!(pc_nums[3], 1048576);
    assert!(
        pc_nums[4] >= 1 && pc_nums[5] >= 1048576,
        "provider _copy negative control must record >= 1 large alloc (>= 1 MiB), got {:?}",
        pc_nums
    );

    // Negative control B: host-side `view_materialize` allocates an extra 1 MiB host buffer.
    let host_copy_src = r#"
fn main() {
    let topic = ros_set_topic("/p1007/c05_img_mat")
    let sub = ros_sub_image_start(topic, 0, 4, 0).wait
    let matched = ros_pub_prepare("/p1007/c05_img_mat", 0, 1)
    let pub1 = ros_pub_image("/p1007/c05_img_mat", 1048576, 17)
    let v = ros_sub_recv(sub, 5000).wait
    let buf = view_materialize(v)
    let b0 = view_buf_at(buf, 0)
    view_buf_free(buf)
    view_close(v)
    ros_sub_stop(sub).wait
    ros_shutdown(0).wait
    print(matched)
    print(pub1)
    print(b0)
    print(ros_meter_stat("m", 3))
    print(ros_meter_stat("m", 4))
}
"#;
    let (hc_outcome, hc_stdout, (hc_large, hc_bytes, _)) =
        run_ros2_av(&mut session, host_copy_src, Some(524288));
    assert!(
        matches!(hc_outcome, ExecOutcome::Success { .. }),
        "host copy control failed: {hc_outcome:?}"
    );
    let hc_nums: Vec<i32> = hc_stdout
        .lines()
        .map(|l| l.trim().parse::<i32>().expect("numeric stdout"))
        .collect();
    assert_eq!(hc_nums[2], 17);
    assert_eq!(hc_nums[3], 0, "live owners after ros_shutdown must be 0");
    assert!(
        hc_nums[4] >= 4,
        "released owners after shutdown must count all frames, got {}",
        hc_nums[4]
    );
    assert!(
        hc_large >= 1 && hc_bytes >= 1048576,
        "host view_materialize negative control must allocate >= 1 MiB on host, got large={hc_large} bytes={hc_bytes}"
    );
    eprintln!(
        "T-C05 METERING: zero_copy provider_64k_large=0 provider_1m_large=0 host_large={host_large}; \
         neg_prov_copy large={} bytes={}; neg_host_materialize large={hc_large} bytes={hc_bytes}; \
         external_c_rmw_allocs=unknown",
        pc_nums[4], pc_nums[5]
    );
}

#[test]
#[ignore = "requires Linux ROS2 Humble environment (/opt/ros/humble) + cached rclrs cargo-home"]
fn ros2_negative_controls_qos_type_mismatch_and_shutdown_release() {
    let mut session = open_ros2_session(3);
    let scope = fresh_temp_dir("neg");

    // 1. QoS mismatch: BestEffort publisher vs Reliable subscriber is DDS-incompatible.
    let qos_mismatch_src = r#"
fn main() {
    let init = ros_init("ace_ros2_qos", 3)
    let topic = ros_set_topic("/p1007/c05_qos_mismatch")
    let sub = ros_sub_image_start(topic, 1, 4, 0).wait
    let pub1 = ros_pub_image("/p1007/c05_qos_mismatch", 65536, 3)
    let v = ros_sub_recv(sub, 500).wait
    print(init)
    print(pub1)
    print(view_len(v))
}
"#;
    let (qos_out, _, _) = run_ros2_av(&mut session, qos_mismatch_src, None);
    match qos_out {
        ExecOutcome::Error { message, .. } => {
            assert!(
                message.contains("-110"),
                "QoS mismatch should fail with -110 timeout, got: {message}"
            );
        }
        other => panic!("QoS mismatch unexpectedly succeeded: {other:?}"),
    }
    let _ = run_ros2_av(
        &mut session,
        "fn main() {\n    ros_shutdown(0).wait\n}\n",
        None,
    );

    // 2. Message type mismatch: rclpy publishes std_msgs/String while Auto subscribes rmw::Image.
    let py_ready = scope.0.join("mismatch_ready");
    let py_script = scope.0.join("type_mismatch_pub.py");
    std::fs::write(
        &py_script,
        format!(
            r#"import pathlib, time
import rclpy
from rclpy.node import Node
from rclpy.qos import QoSProfile, ReliabilityPolicy, HistoryPolicy
from std_msgs.msg import String

pathlib.Path({py_ready:?}).write_text("ready")
rclpy.init()
node = rclpy.create_node('p1007_c05_type_mismatch_pub')
qos = QoSProfile(
    reliability=ReliabilityPolicy.BEST_EFFORT,
    history=HistoryPolicy.KEEP_LAST,
    depth=4,
)
pub = node.create_publisher(String, '/p1007/c05_type_mismatch', qos)
msg = String()
msg.data = 'wrong_type_payload'
end = time.monotonic() + 3.0
while time.monotonic() < end:
    pub.publish(msg)
    rclpy.spin_once(node, timeout_sec=0.05)
node.destroy_node()
rclpy.shutdown()
"#
        ),
    )
    .expect("write mismatch publisher");
    let mut py_cmd = Command::new("python3");
    py_cmd
        .arg(&py_script)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _py_guard = ChildGuard::spawn(py_cmd);
    wait_for_file(&py_ready, Duration::from_secs(10));

    let type_mismatch_src = r#"
fn main() {
    let init = ros_init("ace_ros2_type", 3)
    let topic = ros_set_topic("/p1007/c05_type_mismatch")
    let sub = ros_sub_image_start(topic, 0, 4, 0).wait
    let v = ros_sub_recv(sub, 600).wait
    print(init)
    print(view_len(v))
}
"#;
    let (type_out, _, _) = run_ros2_av(&mut session, type_mismatch_src, None);
    match type_out {
        ExecOutcome::Error { message, .. } => {
            assert!(
                message.contains("-110"),
                "Type mismatch should fail with -110 timeout, got: {message}"
            );
        }
        other => panic!("Type mismatch unexpectedly succeeded: {other:?}"),
    }
    let _ = run_ros2_av(
        &mut session,
        "fn main() {\n    ros_shutdown(0).wait\n}\n",
        None,
    );

    // 3. Shutdown releases unread queued ForeignViews cleanly (live_owners == 0).
    let shutdown_release_src = r#"
fn main() {
    let init = ros_init("ace_ros2_rel", 3)
    let before_rel = ros_meter_stat("m", 4)
    let rx0 = ros_meter_stat("m", 5)
    let topic = ros_set_topic("/p1007/c05_shutdown_release")
    let sub = ros_sub_image_start(topic, 0, 4, 0).wait
    let matched = ros_pub_prepare("/p1007/c05_shutdown_release", 0, 1)
    let p1 = ros_pub_image("/p1007/c05_shutdown_release", 65536, 1)
    let p2 = ros_pub_image("/p1007/c05_shutdown_release", 65536, 2)
    let p3 = ros_pub_image("/p1007/c05_shutdown_release", 65536, 3)
    let rx1 = ros_wait_received("rx", rx0 + 3, 3000)
    let v1 = ros_sub_recv(sub, 5000).wait
    let n1 = view_len(v1)
    view_close(v1)
    let live_before = ros_meter_stat("m", 3)
    ros_shutdown(0).wait
    let live_after = ros_meter_stat("m", 3)
    let after_rel = ros_meter_stat("m", 4)
    print(init)
    print(matched)
    print(p1 + p2 + p3)
    print(rx1 - rx0)
    print(before_rel)
    print(n1)
    print(live_before)
    print(live_after)
    print(after_rel)
}
"#;
    let (rel_out, rel_stdout, _) = run_ros2_av(&mut session, shutdown_release_src, None);
    assert!(
        matches!(rel_out, ExecOutcome::Success { .. }),
        "shutdown release run failed: {rel_out:?} stdout={rel_stdout:?}"
    );
    let rnums: Vec<i32> = rel_stdout
        .lines()
        .map(|l| l.trim().parse::<i32>().expect("numeric stdout"))
        .collect();
    assert_eq!(rnums.len(), 9, "stdout={rel_stdout:?}");
    assert!(
        rnums[3] >= 3,
        "expected >= 3 received frames, got {}",
        rnums[3]
    );
    assert_eq!(rnums[5], 65536);
    assert_eq!(
        rnums[6], 2,
        "2 unread frames must still be live before shutdown, live_before={}",
        rnums[6]
    );
    assert_eq!(
        rnums[7], 0,
        "all queued frames must be released on ros_shutdown, live_after={}",
        rnums[7]
    );
    assert!(
        rnums[8] >= rnums[4] + 3,
        "released counter must advance by all 3 frames (before={}, after={})",
        rnums[4],
        rnums[8]
    );
}
