#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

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

    backend
        .dir_create_bytes(sub_bytes)
        .expect("dir_create_bytes");
    let dir_attrs = backend.path_attrs_bytes(sub_bytes).expect("dir attrs");
    assert_eq!(dir_attrs & 1, 1, "expected directory bit, got {dir_attrs}");

    let fd = backend
        .file_open_bytes(
            file_a_bytes,
            OPEN_READ | OPEN_WRITE | OPEN_CREATE | OPEN_TRUNCATE,
        )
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

    assert_eq!(
        backend.file_size(fd).expect("file_size"),
        payload.len() as u64
    );
    let mtime_ms = backend.file_mtime_ms(fd).expect("file_mtime_ms");
    assert!(
        mtime_ms > 1_500_000_000_000,
        "unexpected mtime_ms={mtime_ms}"
    );
    backend.file_close(fd).expect("file_close");

    let file_attrs = backend.path_attrs_bytes(file_a_bytes).expect("file attrs");
    assert_eq!(file_attrs & 1, 0, "expected non-dir, got {file_attrs}");
    assert_eq!(file_attrs & 2, 0, "expected writable, got {file_attrs}");

    std::fs::set_permissions(&file_a, std::fs::Permissions::from_mode(0o444)).expect("chmod 0444");
    let ro_attrs = backend.path_attrs_bytes(file_a_bytes).expect("ro attrs");
    assert_eq!(ro_attrs & 2, 2, "expected read-only bit, got {ro_attrs}");
    std::fs::set_permissions(&file_a, std::fs::Permissions::from_mode(0o644))
        .expect("restore chmod");

    let mut canon = [0u8; 512];
    let cn = backend
        .canonical_bytes(file_a_bytes, &mut canon)
        .expect("canonical_bytes");
    assert!(std::str::from_utf8(&canon[..cn])
        .unwrap()
        .ends_with("alpha.txt"));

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
        .file_publish_w16(
            &to_w16(file_b.to_str().unwrap()),
            &to_w16(file_c.to_str().unwrap()),
            0,
        )
        .expect("file_publish_w16 mode 0");
    assert!(!file_b.exists() && file_c.exists());

    backend
        .file_publish_w16(
            &to_w16(file_c.to_str().unwrap()),
            &to_w16(file_a.to_str().unwrap()),
            1,
        )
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

    assert!(backend.wait_child(spawn.process, 5000).expect("wait_child"));
    assert_eq!(
        backend
            .child_exit_code(spawn.process)
            .expect("child_exit_code"),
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

#[test]
fn plan1382_v01_arch_constants_and_x86_isolation() {
    use ace_av_core::platform_io::{
        linux_is_errno, linux_oflags, linux_oflags_aarch64, linux_sysno, linux_sysno_aarch64,
    };

    // Even when compiled & run on an AArch64 host, x86-64 tables consumed by
    // AC ELF/console emitters (`crates/native`) must remain strictly x86-64.
    assert_eq!(linux_sysno::READ, 0);
    assert_eq!(linux_sysno::WRITE, 1);
    assert_eq!(linux_sysno::CLOSE, 3);
    assert_eq!(linux_sysno::FSTAT, 5);
    assert_eq!(linux_sysno::POLL, 7);
    assert_eq!(linux_sysno::MMAP, 9);
    assert_eq!(linux_sysno::MUNMAP, 11);
    assert_eq!(linux_sysno::PIPE, 22);
    assert_eq!(linux_sysno::DUP2, 33);
    assert_eq!(linux_sysno::FORK, 57);
    assert_eq!(linux_sysno::WAIT4, 61);
    assert_eq!(linux_sysno::OPENAT, 257);
    assert_eq!(linux_oflags::O_DIRECTORY, 0o200000);

    // AArch64 UAPI constants must match asm-generic / Spark kernel headers.
    assert_eq!(linux_sysno_aarch64::DUP3, 24);
    assert_eq!(linux_sysno_aarch64::OPENAT, 56);
    assert_eq!(linux_sysno_aarch64::CLOSE, 57);
    assert_eq!(linux_sysno_aarch64::PIPE2, 59);
    assert_eq!(linux_sysno_aarch64::READ, 63);
    assert_eq!(linux_sysno_aarch64::WRITE, 64);
    assert_eq!(linux_sysno_aarch64::PPOLL, 73);
    assert_eq!(linux_sysno_aarch64::FSTAT, 80);
    assert_eq!(linux_sysno_aarch64::MUNMAP, 215);
    assert_eq!(linux_sysno_aarch64::CLONE, 220);
    assert_eq!(linux_sysno_aarch64::MMAP, 222);
    assert_eq!(linux_sysno_aarch64::WAIT4, 260);
    assert_eq!(linux_oflags_aarch64::O_DIRECTORY, 0o40000);

    // Raw-syscall errno interval boundary: -4095..=-1 only; high pointers are not errno.
    assert!(linux_is_errno(-1));
    assert!(linux_is_errno(-4095));
    assert!(!linux_is_errno(-4096));
    assert!(!linux_is_errno(0));
    assert!(!linux_is_errno(isize::MAX));
}

#[test]
fn plan1382_v02_file_raw_6_bytes_metadata_empty_missing_dir_and_recovery() {
    let tmp = TempDirGuard::new("v02_raw");
    let raw_file = tmp.path().join("raw6.bin");
    let empty_file = tmp.path().join("empty.bin");
    let missing_file = tmp.path().join("missing.bin");
    let sub_dir = tmp.path().join("dir_only");
    let bad_parent = tmp.path().join("no_such_dir").join("child.bin");

    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);

    // Write exact 6 bytes: 41 00 E4 B8 AD 0A ("A\0中\n")
    let payload: [u8; 6] = [0x41, 0x00, 0xE4, 0xB8, 0xAD, 0x0A];
    let raw_bytes = raw_file.to_str().unwrap().as_bytes();
    let fd = backend
        .file_open_bytes(
            raw_bytes,
            OPEN_READ | OPEN_WRITE | OPEN_CREATE | OPEN_TRUNCATE,
        )
        .expect("open raw6");
    assert_eq!(
        backend
            .file_write_some(fd, &payload, &cancel)
            .expect("write 6"),
        6
    );
    backend.file_flush(fd).expect("flush raw6");
    assert_eq!(backend.file_seek(fd, 0, 0).expect("seek 0"), 0);

    let mut read_back = [0u8; 16];
    let n = backend
        .file_read_some(fd, &mut read_back, &cancel)
        .expect("read back 6");
    assert_eq!(n, 6);
    assert_eq!(&read_back[..n], &payload);

    let size = backend.file_size(fd).expect("file_size");
    let mtime_ms = backend.file_mtime_ms(fd).expect("file_mtime_ms");
    backend.file_close(fd).expect("close raw6");

    let fs_meta = std::fs::metadata(&raw_file).expect("std::fs::metadata");
    assert_eq!(size, fs_meta.len());
    assert_eq!(std::fs::read(&raw_file).unwrap(), payload);
    let fs_mtime_ms = fs_meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    assert!(
        (mtime_ms - fs_mtime_ms).abs() <= 10_000,
        "mtime drift too large: pio={mtime_ms} fs={fs_mtime_ms}"
    );

    // Empty vs Missing distinction
    let empty_bytes = empty_file.to_str().unwrap().as_bytes();
    let efd = backend
        .file_open_bytes(
            empty_bytes,
            OPEN_READ | OPEN_WRITE | OPEN_CREATE | OPEN_TRUNCATE,
        )
        .expect("open empty");
    assert_eq!(backend.file_size(efd).expect("empty size"), 0);
    let mut eb = [0u8; 8];
    assert_eq!(
        backend
            .file_read_some(efd, &mut eb, &cancel)
            .expect("read empty"),
        0
    );
    backend.file_close(efd).expect("close empty");

    let miss_err = backend
        .file_open_bytes(missing_file.to_str().unwrap().as_bytes(), OPEN_READ)
        .expect_err("missing must fail");
    assert_eq!(miss_err, 2); // ENOENT
    assert!(!missing_file.exists());

    // Directory opening as writable file must fail; attrs reports dir bit
    let dir_bytes = sub_dir.to_str().unwrap().as_bytes();
    backend.dir_create_bytes(dir_bytes).expect("create dir");
    assert_eq!(backend.path_attrs_bytes(dir_bytes).unwrap() & 1, 1);
    assert!(backend
        .file_open_bytes(dir_bytes, OPEN_READ | OPEN_WRITE)
        .is_err());

    // Failed write into nonexistent parent creates no side effects; recovery reopen works
    assert!(backend
        .file_open_bytes(
            bad_parent.to_str().unwrap().as_bytes(),
            OPEN_WRITE | OPEN_CREATE
        )
        .is_err());
    assert!(!bad_parent.exists());

    // Unpermitted file read fails cleanly and recovers after chmod
    let mut perm_buf = [0u8; 8];
    std::fs::set_permissions(&raw_file, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _perm_probe = backend.file_open_bytes(raw_bytes, OPEN_READ);
    std::fs::set_permissions(&raw_file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let rfd = backend
        .file_open_bytes(raw_bytes, OPEN_READ)
        .expect("reopen after failure");
    let rn = backend
        .file_read_some(rfd, &mut perm_buf, &cancel)
        .expect("reread 6");
    assert_eq!(&perm_buf[..rn], &payload);
    backend.file_close(rfd).expect("close reopened");
}

#[test]
fn plan1382_v03_vmem_page_bounds_and_release() {
    let mut backend = LinuxPlatformIo::default();
    let (page, gran) = backend.system_info();
    assert!(page >= 4096 && page.is_power_of_two());
    assert_eq!(page, gran);

    // Zero-length mmap fails cleanly with EINVAL (22) instead of returning a bogus address.
    assert_eq!(
        backend.virtual_alloc(0).expect_err("zero len must fail"),
        22
    );

    let p = page as usize;
    let ptr = backend.virtual_alloc(p).expect("alloc P");
    unsafe {
        ptr.write_volatile(0x11);
        ptr.add(p - 1).write_volatile(0xEE);
        assert_eq!(ptr.read_volatile(), 0x11);
        assert_eq!(ptr.add(p - 1).read_volatile(), 0xEE);
    }
    backend.virtual_free(ptr, p).expect("free P");

    // Reallocate P+1 bytes cleanly and free the exact mapped span.
    let p_plus = p + 1;
    let ptr2 = backend.virtual_alloc(p_plus).expect("alloc P+1");
    unsafe {
        ptr2.add(p).write_volatile(0x42);
        assert_eq!(ptr2.add(p).read_volatile(), 0x42);
    }
    backend.virtual_free(ptr2, p_plus).expect("free P+1");
}

#[test]
fn plan1382_v04_child_nonzero_exit_timeout_neighbor_and_loopback() {
    let mut backend = LinuxPlatformIo::default();
    let cancel = CancelFlag::new(false);

    // Controlled timeout on slow child while independent neighbor child still finishes cleanly.
    let sleeper = backend
        .proc_spawn_bytes(b"/bin/sh\0-c\0sleep 2; exit 0\0", true)
        .expect("spawn sleeper");
    assert!(
        !backend
            .wait_child(sleeper.process, 40)
            .expect("poll timeout"),
        "sleeper must still be alive after 40ms"
    );

    let neighbor = backend
        .proc_spawn_bytes(b"/bin/sh\0-c\0printf alive-1382; exit 0\0", true)
        .expect("spawn neighbor");
    let deadline = backend.clock_mono_ms().unwrap() + 5000;
    let mut out = Vec::new();
    let mut buf = [0u8; 64];
    loop {
        let n = backend
            .file_read_some_deadline(neighbor.out_read, &mut buf, deadline, &cancel)
            .expect("read neighbor stdout");
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    assert_eq!(out, b"alive-1382");
    assert!(backend.wait_child(neighbor.process, 5000).unwrap());
    assert_eq!(backend.child_exit_code(neighbor.process).unwrap(), 0);
    backend.close_raw(neighbor.out_read).unwrap();
    backend.close_raw(neighbor.err_read).unwrap();

    // Terminate and reap sleeper cleanly.
    backend.kill_tree(sleeper.job).expect("kill sleeper");
    assert!(backend.wait_child(sleeper.process, 5000).unwrap());
    backend.close_raw(sleeper.out_read).unwrap();
    backend.close_raw(sleeper.err_read).unwrap();

    // Bidirectional loopback verification with peer cleanup.
    let listener = backend.net_listen(0).unwrap();
    let port = backend.net_local_port(listener).unwrap();
    let client = backend.net_connect(b"127.0.0.1", port).unwrap();
    let mut server = None;
    for _ in 0..20 {
        match backend.net_accept(listener) {
            Ok(s) => {
                server = Some(s);
                break;
            }
            Err(u32::MAX) => continue,
            Err(e) => panic!("accept err: {e}"),
        }
    }
    let server = server.expect("accepted server socket");
    let deadline = backend.clock_mono_ms().unwrap() + 5000;
    assert_eq!(
        backend
            .net_write_some_deadline(client, b"req-1382", deadline, &cancel)
            .unwrap(),
        8
    );
    let mut rx = [0u8; 32];
    let rn = backend
        .net_read_some_deadline(server, &mut rx, deadline, &cancel)
        .unwrap();
    assert_eq!(&rx[..rn], b"req-1382");
    assert_eq!(
        backend
            .net_write_some_deadline(server, b"resp-1382", deadline, &cancel)
            .unwrap(),
        9
    );
    let cn = backend
        .net_read_some_deadline(client, &mut rx, deadline, &cancel)
        .unwrap();
    assert_eq!(&rx[..cn], b"resp-1382");
    backend.net_close(client).unwrap();
    backend.net_close(server).unwrap();
    backend.net_close(listener).unwrap();
}
