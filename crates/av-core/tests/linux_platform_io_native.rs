#![cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]

use ace_av_core::av::CancelFlag;
use ace_av_core::platform_io::{
    LinuxPlatformIo, PlatformIoBackend, OPEN_CREATE, OPEN_READ, OPEN_TRUNCATE, OPEN_WRITE,
};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ace_av_core_{name}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn to_w16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn auxv_and_virtual_memory() {
    assert!(LinuxPlatformIo::available());
    let mut backend = LinuxPlatformIo::default();
    let (page, gran) = backend.system_info();
    assert!(page >= 4096 && page.is_power_of_two(), "page={page}");
    assert_eq!(page, gran);

    let len = page as usize;
    let ptr = backend.virtual_alloc(len).expect("virtual_alloc");
    assert!(!ptr.is_null());
    unsafe {
        ptr.write_volatile(0x5A);
        ptr.add(len - 1).write_volatile(0xA5);
        assert_eq!(ptr.read_volatile(), 0x5A);
        assert_eq!(ptr.add(len - 1).read_volatile(), 0xA5);
    }
    backend.virtual_free(ptr, len).expect("virtual_free");
}

#[test]
fn file_and_dir_ops_and_stat_layout() {
    let tmp = TempDirGuard::new("fs_stat");
    let sub = tmp.path().join("sub");
    let sub_bytes = sub.to_str().unwrap().as_bytes();
    let file_a = sub.join("alpha.txt");
    let file_a_bytes = file_a.to_str().unwrap().as_bytes();
    let file_b = sub.join("beta.txt");
    let file_b_bytes = file_b.to_str().unwrap().as_bytes();
    let file_c = sub.join("gamma.txt");

    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);

    backend.dir_create_bytes(sub_bytes).expect("dir_create_bytes");
    let dir_attrs = backend.path_attrs_bytes(sub_bytes).expect("dir attrs");
    assert_eq!(dir_attrs & 1, 1, "expected directory bit, got {dir_attrs}");

    let fd = backend
        .file_open_bytes(file_a_bytes, OPEN_READ | OPEN_WRITE | OPEN_CREATE | OPEN_TRUNCATE)
        .expect("file_open_bytes");
    let payload = b"hello arm64";
    let written = backend
        .file_write_some(fd, payload, &cancel)
        .expect("file_write_some");
    assert_eq!(written, payload.len());
    backend.file_flush(fd).expect("file_flush");

    let pos_after_write = backend.file_tell(fd).expect("file_tell");
    assert_eq!(pos_after_write, payload.len() as i64);
    assert_eq!(backend.file_seek(fd, 0, 0).expect("file_seek"), 0);
    assert_eq!(backend.file_tell(fd).expect("file_tell after seek"), 0);

    let mut read_buf = [0u8; 32];
    let n = backend
        .file_read_some(fd, &mut read_buf, &cancel)
        .expect("file_read_some");
    assert_eq!(&read_buf[..n], payload);

    assert_eq!(backend.file_size(fd).expect("file_size"), payload.len() as u64);
    let mtime_ms = backend.file_mtime_ms(fd).expect("file_mtime_ms");
    assert!(mtime_ms > 1_500_000_000_000, "unexpected mtime_ms={mtime_ms}");
    backend.file_close(fd).expect("file_close");

    let file_attrs = backend.path_attrs_bytes(file_a_bytes).expect("file attrs");
    assert_eq!(file_attrs & 1, 0, "expected non-dir, got {file_attrs}");
    assert_eq!(file_attrs & 2, 0, "expected writable, got {file_attrs}");

    std::fs::set_permissions(&file_a, std::fs::Permissions::from_mode(0o444))
        .expect("chmod 0444");
    let ro_attrs = backend.path_attrs_bytes(file_a_bytes).expect("ro attrs");
    assert_eq!(ro_attrs & 2, 2, "expected read-only bit, got {ro_attrs}");
    std::fs::set_permissions(&file_a, std::fs::Permissions::from_mode(0o644))
        .expect("restore chmod");

    let mut canon = [0u8; 512];
    let cn = backend
        .canonical_bytes(file_a_bytes, &mut canon)
        .expect("canonical_bytes");
    assert!(std::str::from_utf8(&canon[..cn]).unwrap().ends_with("alpha.txt"));

    let dir_fd = backend.dir_open_bytes(sub_bytes).expect("dir_open_bytes");
    let mut name_buf = [0u16; 128];
    let mut names = Vec::new();
    loop {
        let count = backend
            .dir_next_w16(dir_fd, &mut name_buf)
            .expect("dir_next_w16");
        if count == 0 {
            break;
        }
        names.push(String::from_utf16(&name_buf[..count]).unwrap());
    }
    backend.dir_close(dir_fd).expect("dir_close");
    assert_eq!(names, vec!["alpha.txt".to_string()]);

    backend
        .file_replace_bytes(file_a_bytes, file_b_bytes)
        .expect("file_replace_bytes");
    assert!(!file_a.exists() && file_b.exists());

    backend
        .file_publish_w16(&to_w16(file_b.to_str().unwrap()), &to_w16(file_c.to_str().unwrap()), 0)
        .expect("file_publish_w16 mode 0");
    assert!(!file_b.exists() && file_c.exists());

    backend
        .file_publish_w16(&to_w16(file_c.to_str().unwrap()), &to_w16(file_a.to_str().unwrap()), 1)
        .expect("file_publish_w16 mode 1");
    assert!(!file_c.exists() && file_a.exists());

    backend
        .file_delete_bytes(file_a_bytes)
        .expect("file_delete_bytes");
    backend
        .dir_delete_bytes(sub_bytes)
        .expect("dir_delete_bytes");
    assert!(!sub.exists());
}

#[test]
fn proc_spawn_pipes_and_ppoll() {
    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);
    let spawn = backend
        .proc_spawn_bytes(b"/bin/sh\0-c\0printf hello-arm64; exit 7\0", true)
        .expect("proc_spawn_bytes");

    let deadline = backend.clock_mono_ms().expect("clock_mono_ms") + 5000;
    let mut captured = Vec::new();
    let mut buf = [0u8; 64];
    loop {
        let n = backend
            .file_read_some_deadline(spawn.out_read, &mut buf, deadline, &cancel)
            .expect("file_read_some_deadline");
        if n == 0 {
            break;
        }
        captured.extend_from_slice(&buf[..n]);
    }
    assert_eq!(captured, b"hello-arm64");

    assert!(backend
        .wait_child(spawn.process, 5000)
        .expect("wait_child"));
    assert_eq!(
        backend.child_exit_code(spawn.process).expect("child_exit_code"),
        7
    );
    backend.close_raw(spawn.out_read).expect("close out_read");
    backend.close_raw(spawn.err_read).expect("close err_read");
}

#[test]
fn clock_sleep_rand_env_cwd() {
    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);

    let unix_ms = backend.clock_unix_ms().expect("clock_unix_ms");
    assert!(unix_ms > 1_500_000_000_000, "unix_ms={unix_ms}");
    let mono0 = backend.clock_mono_ms().expect("clock_mono_ms");
    assert!(mono0 >= 0);
    backend.sleep_ms(10, &cancel).expect("sleep_ms");
    let mono1 = backend.clock_mono_ms().expect("clock_mono_ms after sleep");
    assert!(mono1 >= mono0);

    let mut rand_buf = [0u8; 32];
    backend.rand_fill(&mut rand_buf).expect("rand_fill");
    assert!(rand_buf.iter().any(|&b| b != 0));

    let mut cwd = [0u8; 512];
    let cwd_len = backend.proc_cwd_bytes(&mut cwd).expect("proc_cwd_bytes");
    assert!(cwd_len > 1);

    backend
        .env_set_w16(&to_w16("ACE_LINUX_PIO_TEST"), &to_w16("arm64_ok"))
        .expect("env_set_w16");
    let mut env_buf = vec![0u8; 64 * 1024];
    let env_len = backend.env_get_bytes(&mut env_buf).expect("env_get_bytes");
    assert!(
        env_buf[..env_len]
            .split(|&b| b == 0)
            .any(|entry| entry == b"ACE_LINUX_PIO_TEST=arm64_ok"),
        "expected override in env snapshot"
    );
}

#[test]
fn net_loopback_and_poll_ready() {
    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);

    let listener = backend.net_listen(0).expect("net_listen");
    let port = backend.net_local_port(listener).expect("net_local_port");
    assert!(port > 0);

    let client = backend
        .net_connect(b"127.0.0.1", port)
        .expect("net_connect");
    let mut accepted = None;
    for _ in 0..20 {
        match backend.net_accept(listener) {
            Ok(sock) => {
                accepted = Some(sock);
                break;
            }
            Err(u32::MAX) => continue,
            Err(e) => panic!("net_accept unexpected error: {e}"),
        }
    }
    let server_sock = accepted.expect("accepted connection");

    let deadline = backend.clock_mono_ms().expect("clock_mono_ms") + 5000;
    let sent = backend
        .net_write_some_deadline(client, b"ping-arm64", deadline, &cancel)
        .expect("net_write_some_deadline");
    assert_eq!(sent, 10);

    let mut entries = [(server_sock, false, 1, 0)];
    let ready = backend
        .net_poll_ready(&mut entries, 1000)
        .expect("net_poll_ready");
    assert_eq!(ready, 1);
    assert_ne!(entries[0].3 & 1, 0, "expected readable event");

    let mut recv_buf = [0u8; 32];
    let recvd = backend
        .net_read_some_deadline(server_sock, &mut recv_buf, deadline, &cancel)
        .expect("net_read_some_deadline");
    assert_eq!(&recv_buf[..recvd], b"ping-arm64");

    backend.net_close(client).expect("close client");
    backend.net_close(server_sock).expect("close server_sock");
    backend.net_close(listener).expect("close listener");
}
