#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use ace_av::console_host::{compile, ConsoleCapture};
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::{linux_oflags, linux_sysno, LinuxPlatformIo, Win32PlatformIo};
use std::path::{Path, PathBuf};
use std::process::Command;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ace_av_1382_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn locate_runner() -> PathBuf {
    if let Some(p) = std::env::var_os("MN_LINUX_AV_RUNNER") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_file(),
            "MN_LINUX_AV_RUNNER does not exist: {}",
            pb.display()
        );
        return pb;
    }
    let exe = std::env::current_exe().expect("current_exe");
    for ancestor in exe.ancestors() {
        if ancestor.file_name().and_then(|n| n.to_str()) == Some("target") {
            let cand = ancestor.join("debug").join("mn-linux-av-runner");
            if cand.is_file() {
                return cand;
            }
        }
    }
    let fallback = repo_root().join("target/debug/mn-linux-av-runner");
    assert!(
        fallback.is_file(),
        "mn-linux-av-runner binary not found (checked MN_LINUX_AV_RUNNER and {})",
        fallback.display()
    );
    fallback
}

fn assert_elf64_aarch64(path: &Path) {
    let bytes = std::fs::read(path).expect("read binary");
    assert!(bytes.len() >= 20, "binary too short: {}", path.display());
    assert_eq!(&bytes[0..4], b"\x7fELF", "not ELF: {}", path.display());
    assert_eq!(bytes[4], 2, "not ELF64: {}", path.display());
    assert_eq!(bytes[5], 1, "not little-endian: {}", path.display());
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    assert_eq!(
        e_machine,
        183,
        "expected EM_AARCH64 (183), got {e_machine} for {}",
        path.display()
    );
}

#[test]
fn plan1382_v01_runner_hello_abc_std_streams_and_entry_mismatch() {
    let runner = locate_runner();
    assert_elf64_aarch64(&runner);

    let root = repo_root();
    let hello_src = std::fs::read_to_string(root.join("crates/native/tests/cases/linux_hello.at"))
        .expect("read linux_hello.at");
    let prog = compile(&hello_src, "d_main").expect("compile linux_hello.at");

    let tmp = TempDirGuard::new("runner");
    let abc_path = tmp.path().join("hello.abc");
    std::fs::write(&abc_path, prog.wire()).expect("write hello.abc");
    let owner = prog.reference.owner.clone();

    let summary_ok = tmp.path().join("summary-ok.json");
    let out_ok = Command::new(&runner)
        .arg(&abc_path)
        .arg(&owner)
        .arg("d_main")
        .arg("console.stdout")
        .arg(&summary_ok)
        .output()
        .expect("run mn-linux-av-runner");
    assert_eq!(out_ok.status.code(), Some(0), "stderr={:?}", out_ok.stderr);
    assert_eq!(out_ok.stdout, b"Hello, world!\n");
    assert!(out_ok.stderr.is_empty());
    let sum_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&summary_ok).unwrap()).unwrap();
    assert_eq!(sum_json["outcome"], "success");
    assert_eq!(sum_json["entry_value"], 0);
    assert_eq!(sum_json["console_dispatches"], 1);
    assert_eq!(sum_json["console_run_bytes"], 14);
    assert_eq!(sum_json["platform_leaked_cleaned"], 0);
    assert_eq!(sum_json["platform_live_mapped_at_exit"], 0);

    // Negative control: wrong entry name in separate output directory must be rejected.
    let summary_bad = tmp.path().join("summary-bad.json");
    let out_bad = Command::new(&runner)
        .arg(&abc_path)
        .arg(&owner)
        .arg("d_missing_1382")
        .arg("console.stdout")
        .arg(&summary_bad)
        .output()
        .expect("run runner bad entry");
    assert_ne!(out_bad.status.code(), Some(0));
    let bad_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&summary_bad).unwrap()).unwrap();
    assert_eq!(bad_json["outcome"], "runner-infra");

    // Restore control: re-run valid entry d_main cleanly.
    let summary_replay = tmp.path().join("summary-replay.json");
    let out_replay = Command::new(&runner)
        .arg(&abc_path)
        .arg(&owner)
        .arg("d_main")
        .arg("console.stdout")
        .arg(&summary_replay)
        .output()
        .expect("replay mn-linux-av-runner");
    assert_eq!(out_replay.status.code(), Some(0));
    assert_eq!(out_replay.stdout, b"Hello, world!\n");

    // Verify std stream writes (UTF-8 + NUL + stderr) directly via mn-linux-av-runner OS fds.
    let streams_src = r#"
fn write_all(h int, s str) int {
    var off = 0
    var rem = s.len_bytes()
    for rem > 0 {
        let w = io_write_some_slice(h, s, off, rem)
        if w <= 0 {
            return w
        }
        off = off + w
        rem = rem - w
    }
    return off
}

fn main() int {
    let out = io_stdout()
    let err = io_stderr()
    let a = write_all(out, "你好\n")
    let b = write_all(out, "a\0b")
    let c = io_write_some(err, "err!")
    let m = mem_alloc(8)
    let bad_h = io_write_some(999, "no")
    let bad_o = io_write_some(m, "no")
    let bad_b = io_write_some_slice(out, "abc", 2, 5)
    let _f = mem_free(m)
    if bad_h != -2 { return -101 }
    if bad_o != -3 { return -102 }
    if bad_b != -4 { return -103 }
    return a + b + c
}
"#;
    let streams_prog = compile(streams_src, "d_main").expect("compile streams_src");
    let streams_abc = tmp.path().join("streams.abc");
    let streams_sum = tmp.path().join("streams-summary.json");
    std::fs::write(&streams_abc, streams_prog.wire()).unwrap();
    let streams_out = Command::new(&runner)
        .arg(&streams_abc)
        .arg(&streams_prog.reference.owner)
        .arg("d_main")
        .arg("platform.io.stdout,platform.io.stderr,platform.io.write,platform.mem")
        .arg(&streams_sum)
        .output()
        .expect("run streams_abc");
    assert_eq!(streams_out.status.code(), Some(0));
    assert_eq!(streams_out.stdout, "你好\na\0b".as_bytes());
    assert_eq!(streams_out.stderr, b"err!");
    let streams_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&streams_sum).unwrap()).unwrap();
    assert_eq!(streams_json["outcome"], "success");
    assert_eq!(streams_json["entry_value"], 14);
    assert_eq!(streams_json["platform_leaked_cleaned"], 0);
    assert_eq!(streams_json["platform_live_mapped_at_exit"], 0);
}

#[test]
fn plan1382_v03_av_linux_platform_io_vmem_and_bounds() {
    let grants: Vec<String> = vec![
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
    ];

    let bounds_src = r#"
fn main() int {
    let ps = mem_page_size()
    let ag = mem_alloc_granularity()
    if ps < 4096 { return -1 }
    if ag < ps { return -1 }

    let m = mem_alloc(5000)
    if m <= 0 { return -2 }
    if mem_logical_len(m) != 5000 { return -3 }
    let mapped = mem_mapped_len(m)
    if mapped < 5000 { return -4 }
    if (mapped % ps) != 0 { return -4 }

    if mem_write_u8(m, 0, 65) != 0 { return -5 }
    if mem_write_u8(m, 4999, 90) != 0 { return -6 }
    if mem_read_u8(m, 0) != 65 { return -7 }
    if mem_read_u8(m, 4999) != 90 { return -8 }

    if mem_write_u8(m, 5000, 1) != -4 { return -9 }
    if mem_read_u8(m, 5000) != -4 { return -10 }

    if mem_alloc(0) != -4 { return -11 }
    if mem_alloc(-5) != -4 { return -12 }

    let out = io_stdout()
    if mem_free(out) != -3 { return -13 }
    if mem_read_u8(out, 0) != -3 { return -14 }

    if mem_borrow(m) != 1 { return -15 }
    if mem_free(m) != -5 { return -16 }
    if mem_unborrow(m) != 0 { return -17 }
    if mem_unborrow(m) != -4 { return -18 }

    if mem_free(m) != 0 { return -19 }
    if mem_free(m) != -6 { return -20 }
    if mem_read_u8(m, 0) != -6 { return -21 }

    return 100
}
"#;
    let program = compile(bounds_src, "d_main").expect("compile bounds_src");
    let mut console = ConsoleCapture::default();
    let mut linux = LinuxPlatformIo::default();
    let (out, _, summary) = program
        .run_platform(
            &grants,
            &ExecLimits::default(),
            &CancelFlag::new(false),
            Some(&mut console),
            &mut linux,
        )
        .expect("run bounds_src");
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(100),
                ..
            }
        ),
        "got {out:?}"
    );
    assert_eq!(linux.dispatches.virtual_alloc, 1);
    assert_eq!(linux.dispatches.virtual_free, 1);
    assert_eq!(summary.leaked_regions_cleaned, 0);
    assert_eq!(summary.live_mapped_at_exit, 0);

    // Negative grant control: missing platform.mem fails pre-OS with zero OS dispatches.
    let mut linux_denied = LinuxPlatformIo::default();
    let mut console_denied = ConsoleCapture::default();
    let err = program
        .run_platform(
            &["platform.io.stdout".into()],
            &ExecLimits::default(),
            &CancelFlag::new(false),
            Some(&mut console_denied),
            &mut linux_denied,
        )
        .expect_err("missing platform.mem must fail admission");
    assert_eq!(err.stage, "admission");
    assert_eq!(err.code, "host.unauthorized");
    assert_eq!(linux_denied.dispatches.virtual_alloc, 0);

    // Real page-size boundary write/read + cleanup on LinuxPlatformIo.
    let ps_src = r#"
fn main() int {
    let ps = mem_page_size()
    let m = mem_alloc(ps)
    if m <= 0 { return -1 }
    let _w = mem_write_u8(m, ps - 1, 123)
    let v = mem_read_u8(m, ps - 1)
    let f = mem_free(m)
    if f != 0 { return -2 }
    return v
}
"#;
    let ps_prog = compile(ps_src, "d_main").expect("compile ps_src");
    let mut ps_console = ConsoleCapture::default();
    let mut ps_linux = LinuxPlatformIo::default();
    let (ps_out, _, ps_summary) = ps_prog
        .run_platform(
            &grants,
            &ExecLimits::default(),
            &CancelFlag::new(false),
            Some(&mut ps_console),
            &mut ps_linux,
        )
        .expect("run ps_src");
    assert!(
        matches!(
            ps_out,
            ExecOutcome::Success {
                value: Value::I32(123),
                ..
            }
        ),
        "got {ps_out:?}"
    );
    assert_eq!(ps_summary.leaked_regions_cleaned, 0);
    assert_eq!(ps_summary.live_mapped_at_exit, 0);

    // Verify Win32PlatformIo fails closed cleanly on Linux rather than impersonating success.
    let mut win32 = Win32PlatformIo::default();
    let mut w_console = ConsoleCapture::default();
    let (w_out, _, _) = ps_prog
        .run_platform(
            &grants,
            &ExecLimits::default(),
            &CancelFlag::new(false),
            Some(&mut w_console),
            &mut win32,
        )
        .expect("win32 fail-closed");
    assert!(matches!(
        w_out,
        ExecOutcome::Success {
            value: Value::I32(-1),
            ..
        }
    ));
}

#[test]
fn plan1382_v05_native_x86_constants_unchanged_on_aarch64_host() {
    // Shared x86-64 tables consumed by crates/native/src/{console.rs,platform_io_linux.rs}
    // must stay x86-64 even on an ARM64 Spark host.
    assert_eq!(linux_sysno::WRITE, 1);
    assert_eq!(linux_sysno::MMAP, 9);
    assert_eq!(linux_sysno::MUNMAP, 11);
    assert_eq!(linux_sysno::OPENAT, 257);
    assert_eq!(linux_sysno::CLOSE, 3);
    assert_eq!(linux_oflags::O_DIRECTORY, 0o200000);

    let root = repo_root();
    let hello_src =
        std::fs::read_to_string(root.join("crates/native/tests/cases/linux_hello.at")).unwrap();
    let mir = ace_native::console::console_compile(&hello_src, "d_main")
        .expect("console_compile linux_hello");
    ace_native::console::console_authorize(&mir, &["console.stdout".to_owned()])
        .expect("authorize console.stdout");
}
