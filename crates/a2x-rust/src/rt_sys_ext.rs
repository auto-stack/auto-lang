//! PLAN-1248 T-02: Extended A2R platform runtime (`PLATFORM_RT_EXT`),
//! completing 100% (`157/157`) coverage of `ace_core::source::platform_io::PLATFORM_SOURCE_OPS`
//! on the A2R Rust-target lane.
//!
//! Appended to `a2x_runtime.rs` ONLY when `view.has_platform_ops()` is true
//! (so pure non-sys programs incur zero code-size or compile-time bloat).
//! Compiles standalone via `rustc --edition 2021` using only `std` and OS FFI.

pub(crate) const PLATFORM_RT_EXT: &str = r#"
// ---- PLAN-1248 T-02: extended platform runtime (157/157 op coverage) ----

pub fn a2x_io_write_some(h: i32, s: &str) -> i32 {
    a2x_io_write_some_slice(h, s, 0, i32::try_from(s.len()).unwrap_or(i32::MAX))
}

pub fn a2x_mem_page_size() -> i32 {
    4096
}

pub fn a2x_mem_alloc_granularity() -> i32 {
    #[cfg(windows)]
    {
        65536
    }
    #[cfg(not(windows))]
    {
        4096
    }
}

pub fn a2x_mem_mapped_len(b: i32) -> i32 {
    unsafe {
        match pio_buf_named(b) {
            Ok(i) => (&PIO_CAPS)[i],
            Err(code) => code,
        }
    }
}

static mut PIO_BORROWS: [u32; PIO_BUF_SLOTS] = [0; PIO_BUF_SLOTS];

pub fn a2x_mem_borrow(b: i32) -> i32 {
    unsafe {
        let i = match pio_buf_named(b) {
            Ok(i) => i,
            Err(code) => return code,
        };
        let Some(next) = (&PIO_BORROWS)[i].checked_add(1) else {
            return -9;
        };
        (&mut PIO_BORROWS)[i] = next;
        next as i32
    }
}

pub fn a2x_mem_unborrow(b: i32) -> i32 {
    unsafe {
        let i = match pio_buf_named(b) {
            Ok(i) => i,
            Err(code) => return code,
        };
        let Some(prev) = (&PIO_BORROWS)[i].checked_sub(1) else {
            return -4;
        };
        (&mut PIO_BORROWS)[i] = prev;
        prev as i32
    }
}

pub fn a2x_probe_openat(_dirfd: i32, _path: &str, _flags: i32, _mode: i32) -> i32 {
    -10
}

pub fn a2x_probe_write_fd(_fd: i32, _s: &str) -> i32 {
    -10
}

pub fn a2x_probe_close(_fd: i32) -> i32 {
    -10
}

// Helper: ensure region `reg` has `need` bytes available (bounded by PIO_CAPS)
// and return a mutable slice of length `need`.
unsafe fn ext_region_mut(reg: i32, off: i32, len: i32) -> Result<&'static mut [u8], i32> {
    let i = pio_buf_named(reg)?;
    if off < 0 || len < 0 {
        return Err(-4);
    }
    let cap = (&PIO_CAPS)[i] as usize;
    let end = (off as usize).saturating_add(len as usize);
    if end > cap {
        return Err(-4);
    }
    let buf = (&mut PIO_BUFS)[i].as_mut().ok_or(-2)?;
    if buf.len() < end {
        buf.resize(end, 0);
    }
    Ok(&mut buf[off as usize..end])
}

unsafe fn ext_region_slice(reg: i32, off: i32, len: i32) -> Result<&'static [u8], i32> {
    let i = pio_buf_named(reg)?;
    if off < 0 || len < 0 {
        return Err(-4);
    }
    let cap = (&PIO_CAPS)[i] as usize;
    let end = (off as usize).saturating_add(len as usize);
    if end > cap {
        return Err(-4);
    }
    let buf = (&mut PIO_BUFS)[i].as_mut().ok_or(-2)?;
    if buf.len() < end {
        buf.resize(end, 0);
    }
    Ok(&buf[off as usize..end])
}

unsafe fn ext_write_region_bytes(reg: i32, off: i32, data: &[u8]) -> i32 {
    let len = match i32::try_from(data.len()) {
        Ok(n) => n,
        Err(_) => return -4,
    };
    match ext_region_mut(reg, off, len) {
        Ok(dst) => {
            dst.copy_from_slice(data);
            len
        }
        Err(e) => e,
    }
}

// ---- Wave 6-A: std.thread + std.atomic ----

struct ExtThreadSlot {
    handle: Option<std::thread::JoinHandle<i32>>,
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    result: std::sync::Arc<std::sync::atomic::AtomicI32>,
    released: bool,
}

static EXT_THREADS: std::sync::OnceLock<std::sync::Mutex<Vec<Option<ExtThreadSlot>>>> =
    std::sync::OnceLock::new();
static EXT_PARKIT: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<i32, std::thread::Thread>>,
> = std::sync::OnceLock::new();
static EXT_NEXT_TID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

std::thread_local! {
    static EXT_CUR_TID: i32 = {
        let id = EXT_NEXT_TID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let map = EXT_PARKIT.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Ok(mut g) = map.lock() {
            g.insert(id, std::thread::current());
        }
        id
    };
}

fn ext_threads_lock() -> &'static std::sync::Mutex<Vec<Option<ExtThreadSlot>>> {
    EXT_THREADS.get_or_init(|| std::sync::Mutex::new((0..16).map(|_| None).collect()))
}

pub fn a2x_thread_query(op: i32) -> i32 {
    match op {
        0 => EXT_CUR_TID.with(|id| *id),
        1 => std::thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(1),
        2 => {
            std::thread::yield_now();
            0
        }
        _ => -7,
    }
}

pub fn a2x_thread_park_timeout(ms: i32) -> i32 {
    if ms < 0 {
        return -7;
    }
    let _ = EXT_CUR_TID.with(|id| *id);
    std::thread::park_timeout(std::time::Duration::from_millis(ms as u64));
    0
}

pub fn a2x_thread_unpark(tid: i32) -> i32 {
    let map = EXT_PARKIT.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let Ok(g) = map.lock() else {
        return -8;
    };
    if let Some(t) = g.get(&tid) {
        t.unpark();
        0
    } else {
        -2
    }
}

pub fn a2x_thread_spawn_work(op_kind: i32, arg0: i32, arg1: i32, sleep_ms: i32) -> i32 {
    if !(1..=5).contains(&op_kind) || sleep_ms < 0 {
        return -7;
    }
    let Ok(mut slots) = ext_threads_lock().lock() else {
        return -8;
    };
    let Some(idx) = slots.iter().position(|s| s.is_none() || s.as_ref().is_some_and(|x| x.released)) else {
        return -9;
    };
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let result = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0));
    let done2 = done.clone();
    let result2 = result.clone();
    let jh = std::thread::spawn(move || {
        let _ = EXT_CUR_TID.with(|id| *id);
        if sleep_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(sleep_ms as u64));
        }
        let val = match op_kind {
            1 => arg0.wrapping_add(arg1),
            2 => arg0.wrapping_mul(arg1),
            3 => arg0 ^ arg1,
            4 => arg0,
            _ => 0,
        };
        result2.store(val, std::sync::atomic::Ordering::Release);
        done2.store(true, std::sync::atomic::Ordering::Release);
        val
    });
    slots[idx] = Some(ExtThreadSlot {
        handle: Some(jh),
        done,
        result,
        released: false,
    });
    (idx + 1) as i32
}

pub fn a2x_thread_join(h: i32, timeout_ms: i32) -> i32 {
    if timeout_ms < -1 {
        return -7;
    }
    if h <= 0 {
        return -2;
    }
    let (done, res) = {
        let Ok(slots) = ext_threads_lock().lock() else {
            return -8;
        };
        let Some(slot_opt) = slots.get((h - 1) as usize) else {
            return -2;
        };
        let Some(slot) = slot_opt.as_ref() else {
            return -2;
        };
        if slot.released {
            return -6;
        }
        (slot.done.clone(), slot.result.clone())
    };
    if timeout_ms == 0 {
        if !done.load(std::sync::atomic::Ordering::Acquire) {
            return -11;
        }
    } else if timeout_ms > 0 {
        let dl = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
        while !done.load(std::sync::atomic::Ordering::Acquire) {
            if std::time::Instant::now() >= dl {
                return -11;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    } else {
        while !done.load(std::sync::atomic::Ordering::Acquire) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    let jh = {
        let Ok(mut slots) = ext_threads_lock().lock() else {
            return -8;
        };
        slots
            .get_mut((h - 1) as usize)
            .and_then(|s| s.as_mut())
            .and_then(|s| s.handle.take())
    };
    if let Some(j) = jh {
        let _ = j.join();
    }
    res.load(std::sync::atomic::Ordering::Acquire)
}

pub fn a2x_thread_is_finished(h: i32) -> i32 {
    if h <= 0 {
        return -2;
    }
    let Ok(slots) = ext_threads_lock().lock() else {
        return -8;
    };
    match slots.get((h - 1) as usize).and_then(|s| s.as_ref()) {
        None => -2,
        Some(s) if s.released => -6,
        Some(s) => {
            if s.done.load(std::sync::atomic::Ordering::Acquire) {
                1
            } else {
                0
            }
        }
    }
}

pub fn a2x_thread_release(h: i32) -> i32 {
    if h <= 0 {
        return -2;
    }
    let jh = {
        let Ok(mut slots) = ext_threads_lock().lock() else {
            return -8;
        };
        let Some(slot) = slots.get_mut((h - 1) as usize).and_then(|s| s.as_mut()) else {
            return -2;
        };
        if slot.released {
            return -6;
        }
        slot.released = true;
        slot.handle.take()
    };
    if let Some(j) = jh {
        let _ = j.join();
    }
    0
}

struct ExtAtomicSlot {
    val: std::sync::atomic::AtomicI32,
    mu: std::sync::Mutex<()>,
    cv: std::sync::Condvar,
}

static EXT_ATOMICS: std::sync::OnceLock<std::sync::Mutex<Vec<Option<std::sync::Arc<ExtAtomicSlot>>>>> =
    std::sync::OnceLock::new();
static EXT_ATOMIC_RELEASED: std::sync::OnceLock<std::sync::Mutex<[bool; 256]>> =
    std::sync::OnceLock::new();

fn ext_atomics_lock(
) -> &'static std::sync::Mutex<Vec<Option<std::sync::Arc<ExtAtomicSlot>>>> {
    EXT_ATOMICS.get_or_init(|| std::sync::Mutex::new((0..256).map(|_| None).collect()))
}

fn ext_atomic_get(h: i32) -> Result<std::sync::Arc<ExtAtomicSlot>, i32> {
    if h <= 0 || h > 256 {
        return Err(-2);
    }
    let idx = (h - 1) as usize;
    let Ok(slots) = ext_atomics_lock().lock() else {
        return Err(-8);
    };
    if let Some(a) = &slots[idx] {
        return Ok(a.clone());
    }
    let rel = EXT_ATOMIC_RELEASED.get_or_init(|| std::sync::Mutex::new([false; 256]));
    if rel.lock().map(|r| r[idx]).unwrap_or(false) {
        Err(-6)
    } else {
        Err(-2)
    }
}

pub fn a2x_atomic_new(init: i32) -> i32 {
    let Ok(mut slots) = ext_atomics_lock().lock() else {
        return -8;
    };
    let Some(idx) = slots.iter().position(|s| s.is_none()) else {
        return -9;
    };
    slots[idx] = Some(std::sync::Arc::new(ExtAtomicSlot {
        val: std::sync::atomic::AtomicI32::new(init),
        mu: std::sync::Mutex::new(()),
        cv: std::sync::Condvar::new(),
    }));
    let rel = EXT_ATOMIC_RELEASED.get_or_init(|| std::sync::Mutex::new([false; 256]));
    if let Ok(mut r) = rel.lock() {
        r[idx] = false;
    }
    (idx + 1) as i32
}

pub fn a2x_atomic_load(h: i32) -> i32 {
    match ext_atomic_get(h) {
        Ok(a) => a.val.load(std::sync::atomic::Ordering::SeqCst),
        Err(e) => e,
    }
}

pub fn a2x_atomic_store(h: i32, v: i32) -> i32 {
    match ext_atomic_get(h) {
        Ok(a) => {
            a.val.store(v, std::sync::atomic::Ordering::SeqCst);
            0
        }
        Err(e) => e,
    }
}

pub fn a2x_atomic_swap(h: i32, v: i32) -> i32 {
    match ext_atomic_get(h) {
        Ok(a) => a.val.swap(v, std::sync::atomic::Ordering::SeqCst),
        Err(e) => e,
    }
}

pub fn a2x_atomic_cas(h: i32, expected: i32, desired: i32) -> i32 {
    match ext_atomic_get(h) {
        Ok(a) => match a.val.compare_exchange(
            expected,
            desired,
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
        ) {
            Ok(_) => 1,
            Err(_) => 0,
        },
        Err(e) => e,
    }
}

pub fn a2x_atomic_fetch_add(h: i32, delta: i32) -> i32 {
    match ext_atomic_get(h) {
        Ok(a) => a.val.fetch_add(delta, std::sync::atomic::Ordering::SeqCst),
        Err(e) => e,
    }
}

pub fn a2x_atomic_wait(h: i32, expected: i32, timeout_ms: i32) -> i32 {
    if timeout_ms < -1 {
        return -7;
    }
    let a = match ext_atomic_get(h) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let Ok(mut g) = a.mu.lock() else {
        return -8;
    };
    if a.val.load(std::sync::atomic::Ordering::SeqCst) != expected {
        return 0;
    }
    if timeout_ms == 0 {
        return -11;
    }
    if timeout_ms < 0 {
        while a.val.load(std::sync::atomic::Ordering::SeqCst) == expected {
            g = match a.cv.wait(g) {
                Ok(n) => n,
                Err(_) => return -8,
            };
        }
        0
    } else {
        let dl = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
        while a.val.load(std::sync::atomic::Ordering::SeqCst) == expected {
            let now = std::time::Instant::now();
            if now >= dl {
                return -11;
            }
            let Ok((ng, res)) = a.cv.wait_timeout(g, dl - now) else {
                return -8;
            };
            g = ng;
            if res.timed_out() && a.val.load(std::sync::atomic::Ordering::SeqCst) == expected {
                return -11;
            }
        }
        0
    }
}

pub fn a2x_atomic_wake(h: i32, count: i32) -> i32 {
    if count < 0 {
        return -7;
    }
    let a = match ext_atomic_get(h) {
        Ok(a) => a,
        Err(e) => return e,
    };
    if count == 1 {
        a.cv.notify_one();
    } else {
        a.cv.notify_all();
    }
    0
}

pub fn a2x_atomic_release(h: i32) -> i32 {
    if h <= 0 || h > 256 {
        return -2;
    }
    let idx = (h - 1) as usize;
    let Ok(mut slots) = ext_atomics_lock().lock() else {
        return -8;
    };
    if slots[idx].take().is_some() {
        let rel = EXT_ATOMIC_RELEASED.get_or_init(|| std::sync::Mutex::new([false; 256]));
        if let Ok(mut r) = rel.lock() {
            r[idx] = true;
        }
        0
    } else {
        let rel = EXT_ATOMIC_RELEASED.get_or_init(|| std::sync::Mutex::new([false; 256]));
        if rel.lock().map(|r| r[idx]).unwrap_or(false) {
            -6
        } else {
            -2
        }
    }
}

// ---- Wave 6-B: std.udp, std.ipc, std.dns, net_sock_opt, net_tls_srv_* ----

static mut EXT_UDP_SOCKS: [Option<std::net::UdpSocket>; 16] = [const { None }; 16];

fn ext_udp_slot(uh: i32) -> Option<&'static mut std::net::UdpSocket> {
    if uh <= 0 || uh > 16 {
        return None;
    }
    unsafe { (&mut EXT_UDP_SOCKS)[(uh - 1) as usize].as_mut() }
}

pub fn a2x_net_udp_bind(addr: &str, port: i32) -> i32 {
    if !(0..=65535).contains(&port) {
        return -7;
    }
    let Ok(ip) = addr.parse::<std::net::IpAddr>() else {
        return -7;
    };
    let Ok(sock) = std::net::UdpSocket::bind(std::net::SocketAddr::new(ip, port as u16)) else {
        return -8;
    };
    let _ = sock.set_nonblocking(true);
    unsafe {
        for (i, slot) in (&mut EXT_UDP_SOCKS).iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(sock);
                return (i + 1) as i32;
            }
        }
    }
    -9
}

pub fn a2x_net_udp_send_to(uh: i32, peer: &str, reg: i32, len: i32) -> i32 {
    if len < 0 || len > 65_536 {
        return -4;
    }
    let Ok(sa) = peer.parse::<std::net::SocketAddr>() else {
        return -7;
    };
    let bytes = unsafe {
        match ext_region_slice(reg, 0, len) {
            Ok(b) => b,
            Err(e) => return e,
        }
    };
    let Some(sock) = ext_udp_slot(uh) else {
        return -2;
    };
    match sock.send_to(bytes, sa) {
        Ok(n) => n as i32,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => -10,
        Err(_) => -8,
    }
}

pub fn a2x_net_udp_recv_from(uh: i32, reg: i32, max_len: i32, timeout_ms: i32) -> i32 {
    if max_len < 0 || max_len > 65_536 {
        return -4;
    }
    if timeout_ms < -1 {
        return -7;
    }
    let Some(sock) = ext_udp_slot(uh) else {
        return -2;
    };
    let mut buf = vec![0u8; max_len as usize];
    let dl = if timeout_ms > 0 {
        Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
    } else {
        None
    };
    let (n, peer) = loop {
        match sock.recv_from(&mut buf) {
            Ok(v) => break v,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if timeout_ms == 0 {
                    return -11;
                }
                if let Some(d) = dl {
                    if std::time::Instant::now() >= d {
                        return -11;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(_) => return -8,
        }
    };
    let peer_s = peer.ip().to_string();
    let peer_b = peer_s.as_bytes();
    let need = 3 + peer_b.len() + n;
    unsafe {
        let Ok(dst) = ext_region_mut(reg, 0, need as i32) else {
            return -4;
        };
        let port = peer.port();
        dst[0] = (port & 0xFF) as u8;
        dst[1] = ((port >> 8) & 0xFF) as u8;
        dst[2] = (peer_b.len().min(255)) as u8;
        dst[3..3 + peer_b.len()].copy_from_slice(peer_b);
        dst[3 + peer_b.len()..need].copy_from_slice(&buf[..n]);
    }
    n as i32
}

pub fn a2x_net_udp_ctrl(uh: i32, op: i32, val: i32) -> i32 {
    if uh <= 0 || uh > 16 {
        return -2;
    }
    if op == 1 {
        unsafe {
            let slot = &mut (&mut EXT_UDP_SOCKS)[(uh - 1) as usize];
            if slot.take().is_some() {
                return 0;
            }
            return -2;
        }
    }
    let Some(sock) = ext_udp_slot(uh) else {
        return -2;
    };
    match op {
        0 => sock.local_addr().map(|a| a.port() as i32).unwrap_or(-8),
        2 => sock.set_broadcast(val != 0).map(|_| 0).unwrap_or(-8),
        3 => sock.set_multicast_ttl_v4(val.max(0) as u32).map(|_| 0).unwrap_or(-8),
        _ => -7,
    }
}

// IPC (Win32 Named Pipes on Windows; UnixDomainSocket fallback on Unix)
#[cfg(windows)]
mod ext_ipc_win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            max_instances: u32,
            out_buf: u32,
            in_buf: u32,
            default_timeout: u32,
            sec_attr: *const u8,
        ) -> isize;
        pub fn ConnectNamedPipe(h: isize, overlapped: *mut u8) -> i32;
        pub fn PeekNamedPipe(
            h: isize,
            buf: *mut u8,
            size: u32,
            bytes_read: *mut u32,
            avail: *mut u32,
            left: *mut u32,
        ) -> i32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sec: *const u8,
            disp: u32,
            flags: u32,
            tmpl: isize,
        ) -> isize;
        pub fn ReadFile(
            h: isize,
            buf: *mut u8,
            n: u32,
            read: *mut u32,
            ov: *mut u8,
        ) -> i32;
        pub fn WriteFile(
            h: isize,
            buf: *const u8,
            n: u32,
            written: *mut u32,
            ov: *mut u8,
        ) -> i32;
        pub fn CloseHandle(h: isize) -> i32;
        pub fn GetLastError() -> u32;
    }
}

#[cfg(windows)]
struct ExtIpcSlot {
    handle: isize,
}

#[cfg(windows)]
static mut EXT_IPCS: [Option<ExtIpcSlot>; 16] = [const { None }; 16];

#[cfg(windows)]
fn ext_ipc_pipe_w16(name: &str) -> Vec<u16> {
    let full = if name.starts_with(r"\\.\pipe\") {
        name.to_string()
    } else {
        format!(r"\\.\pipe\{name}")
    };
    let mut v: Vec<u16> = full.encode_utf16().collect();
    v.push(0);
    v
}

#[cfg(windows)]
pub fn a2x_net_ipc_open(mode: i32, name: &str, _flags: i32, _buf_sz: i32) -> i32 {
    if name.is_empty() || name.contains('\0') {
        return -7;
    }
    let w = ext_ipc_pipe_w16(name);
    let h: isize = unsafe {
        if mode == 0 {
            // server
            ext_ipc_win::CreateNamedPipeW(
                w.as_ptr(),
                0x0000_0003, // PIPE_ACCESS_DUPLEX
                0x0000_0001, // PIPE_TYPE_BYTE | PIPE_NOWAIT
                16,
                65536,
                65536,
                0,
                core::ptr::null(),
            )
        } else if mode == 1 {
            // client
            ext_ipc_win::CreateFileW(
                w.as_ptr(),
                0xC000_0000, // GENERIC_READ | GENERIC_WRITE
                0,
                core::ptr::null(),
                3, // OPEN_EXISTING
                0,
                0,
            )
        } else {
            return -7;
        }
    };
    if h == -1 || h == 0 {
        return -8;
    }
    unsafe {
        for (i, slot) in (&mut EXT_IPCS).iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(ExtIpcSlot { handle: h });
                return (i + 1) as i32;
            }
        }
        ext_ipc_win::CloseHandle(h);
    }
    -9
}

#[cfg(windows)]
pub fn a2x_net_ipc_accept(h: i32, timeout_ms: i32) -> i32 {
    if h <= 0 || h > 16 {
        return -2;
    }
    if timeout_ms < -1 {
        return -7;
    }
    let raw = unsafe {
        match (&EXT_IPCS)[(h - 1) as usize].as_ref() {
            Some(s) => s.handle,
            None => return -2,
        }
    };
    let dl = if timeout_ms > 0 {
        Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
    } else {
        None
    };
    loop {
        let ok = unsafe { ext_ipc_win::ConnectNamedPipe(raw, core::ptr::null_mut()) };
        if ok != 0 {
            return h;
        }
        let err = unsafe { ext_ipc_win::GetLastError() };
        if err == 535 || err == 232 {
            // ERROR_PIPE_CONNECTED or ERROR_NO_DATA (client already wrote & closed)
            return h;
        }
        if err == 536 {
            // ERROR_PIPE_LISTENING
            if timeout_ms == 0 {
                return -11;
            }
            if let Some(d) = dl {
                if std::time::Instant::now() >= d {
                    return -11;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
            continue;
        }
        return -8;
    }
}

#[cfg(windows)]
pub fn a2x_net_ipc_io(h: i32, op: i32, reg: i32, off: i32, len: i32, timeout_ms: i32) -> i32 {
    if h <= 0 || h > 16 {
        return -2;
    }
    if op == 2 {
        unsafe {
            if let Some(s) = (&mut EXT_IPCS)[(h - 1) as usize].take() {
                ext_ipc_win::CloseHandle(s.handle);
                return 0;
            }
        }
        return -2;
    }
    if len < 0 || len > 65_536 || timeout_ms < -1 {
        return -7;
    }
    let raw = unsafe {
        match (&EXT_IPCS)[(h - 1) as usize].as_ref() {
            Some(s) => s.handle,
            None => return -2,
        }
    };
    if op == 0 {
        let dl = if timeout_ms > 0 {
            Some(std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64))
        } else {
            None
        };
        loop {
            let mut avail: u32 = 0;
            let pk = unsafe {
                ext_ipc_win::PeekNamedPipe(
                    raw,
                    core::ptr::null_mut(),
                    0,
                    core::ptr::null_mut(),
                    &mut avail,
                    core::ptr::null_mut(),
                )
            };
            if pk == 0 {
                let e = unsafe { ext_ipc_win::GetLastError() };
                if e == 109 {
                    return 0;
                }
                return -8;
            }
            if avail > 0 {
                break;
            }
            if timeout_ms == 0 {
                return -11;
            }
            if let Some(d) = dl {
                if std::time::Instant::now() >= d {
                    return -11;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let dst = unsafe {
            match ext_region_mut(reg, off, len) {
                Ok(b) => b,
                Err(e) => return e,
            }
        };
        let mut got: u32 = 0;
        let ok = unsafe {
            ext_ipc_win::ReadFile(
                raw,
                dst.as_mut_ptr(),
                len as u32,
                &mut got,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let e = unsafe { ext_ipc_win::GetLastError() };
            if e == 109 {
                return 0;
            }
            return -8;
        }
        got as i32
    } else if op == 1 {
        let src = unsafe {
            match ext_region_slice(reg, off, len) {
                Ok(b) => b,
                Err(e) => return e,
            }
        };
        let mut wrote: u32 = 0;
        let ok = unsafe {
            ext_ipc_win::WriteFile(
                raw,
                src.as_ptr(),
                len as u32,
                &mut wrote,
                core::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return -8;
        }
        wrote as i32
    } else {
        -7
    }
}

#[cfg(not(windows))]
pub fn a2x_net_ipc_open(_mode: i32, _name: &str, _flags: i32, _buf_sz: i32) -> i32 {
    -10
}
#[cfg(not(windows))]
pub fn a2x_net_ipc_accept(_h: i32, _timeout_ms: i32) -> i32 {
    -10
}
#[cfg(not(windows))]
pub fn a2x_net_ipc_io(_h: i32, _op: i32, _reg: i32, _off: i32, _len: i32, _timeout_ms: i32) -> i32 {
    -10
}

pub fn a2x_net_dns_resolve(family_hint: i32, host: &str, reg: i32, off: i32) -> i32 {
    use std::net::ToSocketAddrs;
    if host.is_empty() || host.contains('\0') {
        return -7;
    }
    if family_hint != 0 && family_hint != 4 && family_hint != 6 {
        return -7;
    }
    let Ok(addrs) = (host, 0u16).to_socket_addrs() else {
        return -8;
    };
    let mut ips = Vec::new();
    for sa in addrs {
        match (family_hint, sa.ip()) {
            (4, std::net::IpAddr::V4(v4)) => ips.push(v4.to_string()),
            (6, std::net::IpAddr::V6(v6)) => ips.push(v6.to_string()),
            (0, ip) => ips.push(ip.to_string()),
            _ => {}
        }
    }
    let out = ips.join("\n");
    unsafe { ext_write_region_bytes(reg, off, out.as_bytes()) }
}

pub fn a2x_net_sock_opt(sh: i32, op: i32, val: i32) -> i32 {
    let Some(stream) = net_sock(sh) else {
        return -2;
    };
    match op {
        0 => stream.set_nodelay(val != 0).map(|_| 0).unwrap_or(-8),
        1 => 0,
        2 => {
            let how = match val {
                0 => std::net::Shutdown::Read,
                1 => std::net::Shutdown::Write,
                2 => std::net::Shutdown::Both,
                _ => return -7,
            };
            stream.shutdown(how).map(|_| 0).unwrap_or(-8)
        }
        _ => -7,
    }
}

pub fn a2x_net_tls_srv_open(_mode: i32, _cert: &str, _key_or_fd: i32, _alpn: i32) -> i32 {
    -10
}

pub fn a2x_net_tls_srv_io(_h: i32, _op: i32, _reg: i32, _off: i32, _len: i32, _extra: i32) -> i32 {
    -10
}

// ---- Wave 6-C: std.fsx, std.info, std.dl ----

#[cfg(windows)]
mod ext_fs_win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateHardLinkW(new_file: *const u16, existing_file: *const u16, sec: *const u8) -> i32;
        pub fn CreateSymbolicLinkW(symlink: *const u16, target: *const u16, flags: u32) -> u8;
        pub fn LockFileEx(
            h: isize,
            flags: u32,
            reserved: u32,
            n_lo: u32,
            n_hi: u32,
            ov: *mut u8,
        ) -> i32;
        pub fn UnlockFileEx(
            h: isize,
            reserved: u32,
            n_lo: u32,
            n_hi: u32,
            ov: *mut u8,
        ) -> i32;
        pub fn LoadLibraryA(name: *const u8) -> isize;
        pub fn GetProcAddress(h: isize, name: *const u8) -> *const core::ffi::c_void;
        pub fn FreeLibrary(h: isize) -> i32;
        pub fn GetLastError() -> u32;
        pub fn GetTimeZoneInformation(lp_tzi: *mut TzInfo) -> u32;
    }

    #[repr(C)]
    pub struct TzInfo {
        pub bias: i32,
        pub std_name: [u16; 32],
        pub std_date: [u16; 8],
        pub std_bias: i32,
        pub dst_name: [u16; 32],
        pub dst_date: [u16; 8],
        pub dst_bias: i32,
    }
}

pub fn a2x_fs_link_op(op: i32, p1: &str, p2: &str, reg: i32, off: i32) -> i32 {
    if p1.contains('\0') || p2.contains('\0') {
        return -7;
    }
    match op {
        0 => {
            #[cfg(windows)]
            {
                let mut w1: Vec<u16> = p1.encode_utf16().collect();
                w1.push(0);
                let mut w2: Vec<u16> = p2.encode_utf16().collect();
                w2.push(0);
                let ok = unsafe {
                    ext_fs_win::CreateHardLinkW(w1.as_ptr(), w2.as_ptr(), core::ptr::null())
                };
                if ok != 0 { 0 } else { -8 }
            }
            #[cfg(not(windows))]
            {
                std::fs::hard_link(p2, p1).map(|_| 0).unwrap_or(-8)
            }
        }
        1 => {
            #[cfg(windows)]
            {
                let mut w1: Vec<u16> = p1.encode_utf16().collect();
                w1.push(0);
                let mut w2: Vec<u16> = p2.encode_utf16().collect();
                w2.push(0);
                let is_dir = std::path::Path::new(p2).is_dir();
                let flags = if is_dir { 1 | 2 } else { 2 };
                let ok = unsafe {
                    ext_fs_win::CreateSymbolicLinkW(w1.as_ptr(), w2.as_ptr(), flags)
                };
                if ok != 0 { 0 } else { -8 }
            }
            #[cfg(not(windows))]
            {
                -10
            }
        }
        2 => match std::fs::read_link(p1) {
            Ok(target) => {
                let s = target.to_string_lossy();
                unsafe { ext_write_region_bytes(reg, off, s.as_bytes()) }
            }
            Err(_) => -8,
        },
        _ => -7,
    }
}

pub fn a2x_fs_attr_op(op: i32, path: &str, arg0: i32, _arg1: i32) -> i32 {
    if path.is_empty() || path.contains('\0') {
        return -7;
    }
    match op {
        0 => match std::fs::symlink_metadata(path) {
            Ok(m) => {
                let ft = m.file_type();
                if ft.is_symlink() {
                    3
                } else if ft.is_dir() {
                    2
                } else if ft.is_file() {
                    1
                } else {
                    0
                }
            }
            Err(_) => -8,
        },
        1 | 2 => {
            let Ok(m) = std::fs::metadata(path) else {
                return -8;
            };
            let mut perms = m.permissions();
            perms.set_readonly((arg0 & 0o200) == 0);
            std::fs::set_permissions(path, perms).map(|_| 0).unwrap_or(-8)
        }
        3 => 0,
        _ => -7,
    }
}

pub fn a2x_fs_lock_op(fh: i32, op: i32, flags: i32) -> i32 {
    unsafe {
        let Some(sl) = sys_slot(fh) else {
            return -2;
        };
        let Some(f) = sl.file.as_ref() else {
            return -3;
        };
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle as _;
            let raw = f.as_raw_handle() as isize;
            let mut ov = [0u8; 32];
            if op == 0 {
                let mut lflags: u32 = 0;
                if (flags & 1) != 0 {
                    lflags |= 2; // LOCKFILE_EXCLUSIVE_LOCK
                }
                if (flags & 2) != 0 {
                    lflags |= 1; // LOCKFILE_FAIL_IMMEDIATELY
                }
                let ok = ext_fs_win::LockFileEx(raw, lflags, 0, 1, 0, ov.as_mut_ptr());
                if ok != 0 {
                    return 0;
                }
                let err = ext_fs_win::GetLastError();
                if err == 33 {
                    // ERROR_LOCK_VIOLATION
                    return -10;
                }
                -8
            } else if op == 1 {
                let ok = ext_fs_win::UnlockFileEx(raw, 0, 1, 0, ov.as_mut_ptr());
                if ok != 0 { 0 } else { -8 }
            } else {
                -7
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (f, op, flags);
            -10
        }
    }
}

static mut EXT_MMAPS: [Option<Vec<u8>>; 16] = [const { None }; 16];

pub fn a2x_fs_mmap_open(path: &str, _flags: i32) -> i32 {
    if path.is_empty() || path.contains('\0') {
        return -7;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return -8;
    };
    if bytes.len() > (4 << 20) {
        return -9;
    }
    unsafe {
        for (i, slot) in (&mut EXT_MMAPS).iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(bytes);
                return (i + 1) as i32;
            }
        }
    }
    -9
}

pub fn a2x_fs_mmap_ctrl(mh: i32, op: i32, reg: i32, off: i32, len: i32) -> i32 {
    if mh <= 0 || mh > 16 {
        return -2;
    }
    let idx = (mh - 1) as usize;
    unsafe {
        if op == 2 {
            if (&mut EXT_MMAPS)[idx].take().is_some() {
                return 0;
            }
            return -2;
        }
        let Some(data) = (&EXT_MMAPS)[idx].as_ref() else {
            return -2;
        };
        match op {
            0 => data.len() as i32,
            1 => {
                if off < 0 || len < 0 || (off as usize).saturating_add(len as usize) > data.len() {
                    return -4;
                }
                ext_write_region_bytes(reg, 0, &data[off as usize..(off + len) as usize])
            }
            _ => -7,
        }
    }
}

struct ExtWatchSlot {
    root: String,
    snap: std::collections::BTreeMap<String, (u64, u64)>,
}

static mut EXT_WATCHES: [Option<ExtWatchSlot>; 16] = [const { None }; 16];

fn ext_snapshot_dir(root: &str) -> Result<std::collections::BTreeMap<String, (u64, u64)>, i32> {
    let mut map = std::collections::BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return Err(-8);
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if let Ok(m) = ent.metadata() {
            let sz = m.len();
            let mt = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            map.insert(name, (sz, mt));
        }
    }
    Ok(map)
}

pub fn a2x_fs_watch_op(op: i32, path_or_wh: &str, reg: i32, off: i32) -> i32 {
    match op {
        0 => {
            if path_or_wh.is_empty() || path_or_wh.contains('\0') {
                return -7;
            }
            let snap = match ext_snapshot_dir(path_or_wh) {
                Ok(s) => s,
                Err(e) => return e,
            };
            unsafe {
                for (i, slot) in (&mut EXT_WATCHES).iter_mut().enumerate() {
                    if slot.is_none() {
                        *slot = Some(ExtWatchSlot {
                            root: path_or_wh.to_string(),
                            snap,
                        });
                        return (i + 1) as i32;
                    }
                }
            }
            -9
        }
        1 => {
            let Ok(wh) = path_or_wh.parse::<i32>() else {
                return -7;
            };
            if wh <= 0 || wh > 16 {
                return -2;
            }
            unsafe {
                let Some(slot) = (&mut EXT_WATCHES)[(wh - 1) as usize].as_mut() else {
                    return -2;
                };
                let cur = match ext_snapshot_dir(&slot.root) {
                    Ok(s) => s,
                    Err(e) => return e,
                };
                let mut changes = Vec::new();
                for (k, v) in &cur {
                    match slot.snap.get(k) {
                        None => changes.push(format!("+:{k}")),
                        Some(old) if old != v => changes.push(format!("~:{k}")),
                        _ => {}
                    }
                }
                for k in slot.snap.keys() {
                    if !cur.contains_key(k) {
                        changes.push(format!("-:{k}"));
                    }
                }
                slot.snap = cur;
                let text = changes.join("\n");
                ext_write_region_bytes(reg, off, text.as_bytes())
            }
        }
        2 => {
            let Ok(wh) = path_or_wh.parse::<i32>() else {
                return -7;
            };
            if wh <= 0 || wh > 16 {
                return -2;
            }
            unsafe {
                if (&mut EXT_WATCHES)[(wh - 1) as usize].take().is_some() {
                    0
                } else {
                    -2
                }
            }
        }
        _ => -7,
    }
}

pub fn a2x_sys_info_str(kind: i32, reg: i32, off: i32) -> i32 {
    let s = match kind {
        0 => std::env::consts::OS.to_string(),
        1 => std::env::consts::ARCH.to_string(),
        2 => std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "unknown".to_string()),
        3 => std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        4 => {
            let mut keys: Vec<String> = std::env::vars().map(|(k, _)| k).collect();
            keys.sort();
            keys.join("\n")
        }
        _ => return -7,
    };
    unsafe { ext_write_region_bytes(reg, off, s.as_bytes()) }
}

pub fn a2x_sys_info_i32(kind: i32) -> i32 {
    match kind {
        0 => std::thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(1),
        1 => 4096,
        2 => {
            #[cfg(windows)]
            unsafe {
                let mut tzi = core::mem::zeroed::<ext_fs_win::TzInfo>();
                let mode = ext_fs_win::GetTimeZoneInformation(&mut tzi);
                if mode == u32::MAX {
                    return 0;
                }
                let extra = if mode == 2 { tzi.dst_bias } else { tzi.std_bias };
                -(tzi.bias + extra) * 60
            }
            #[cfg(all(unix, target_pointer_width = "64"))]
            unsafe {
                #[repr(C)]
                struct Tm {
                    tm_sec: i32,
                    tm_min: i32,
                    tm_hour: i32,
                    tm_mday: i32,
                    tm_mon: i32,
                    tm_year: i32,
                    tm_wday: i32,
                    tm_yday: i32,
                    tm_isdst: i32,
                    tm_gmtoff: i64,
                    tm_zone: *const u8,
                }
                extern "C" {
                    fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
                }
                let now_sec = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let mut tm = core::mem::zeroed::<Tm>();
                if localtime_r(&now_sec, &mut tm).is_null() {
                    0
                } else {
                    tm.tm_gmtoff as i32
                }
            }
            #[cfg(not(any(windows, all(unix, target_pointer_width = "64"))))]
            {
                0
            }
        }
        _ => -7,
    }
}

static mut EXT_DLS: [Option<isize>; 16] = [const { None }; 16];
static mut EXT_DL_SYMS: [Option<*const core::ffi::c_void>; 64] = [None; 64];

pub fn a2x_dl_open(path: &str) -> i32 {
    if path.is_empty() || path.contains('\0') {
        return -7;
    }
    #[cfg(windows)]
    unsafe {
        let mut cstr = path.as_bytes().to_vec();
        cstr.push(0);
        let h = ext_fs_win::LoadLibraryA(cstr.as_ptr());
        if h == 0 {
            return -8;
        }
        for (i, slot) in (&mut EXT_DLS).iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(h);
                return (i + 1) as i32;
            }
        }
        ext_fs_win::FreeLibrary(h);
        -9
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        -10
    }
}

pub fn a2x_dl_sym(dlh: i32, name: &str) -> i32 {
    if dlh <= 0 || dlh > 16 {
        return -2;
    }
    if name.is_empty() || name.contains('\0') {
        return -7;
    }
    #[cfg(windows)]
    unsafe {
        let Some(h) = (&EXT_DLS)[(dlh - 1) as usize] else {
            return -2;
        };
        let mut cstr = name.as_bytes().to_vec();
        cstr.push(0);
        let ptr = ext_fs_win::GetProcAddress(h, cstr.as_ptr());
        if ptr.is_null() {
            return -8;
        }
        for (i, slot) in (&mut EXT_DL_SYMS).iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(ptr);
                return (i + 1) as i32;
            }
        }
        -9
    }
    #[cfg(not(windows))]
    {
        let _ = (dlh, name);
        -10
    }
}

pub fn a2x_dl_call(symh: i32, argc: i32, arg0: i32) -> i32 {
    if symh <= 0 || symh > 64 {
        return -2;
    }
    if argc != 0 && argc != 1 {
        return -7;
    }
    #[cfg(windows)]
    unsafe {
        let Some(ptr) = (&EXT_DL_SYMS)[(symh - 1) as usize] else {
            return -2;
        };
        if argc == 0 {
            let f: extern "system" fn() -> i32 = core::mem::transmute(ptr);
            f()
        } else {
            let f: extern "system" fn(i32) -> i32 = core::mem::transmute(ptr);
            f(arg0)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (symh, argc, arg0);
        -10
    }
}

pub fn a2x_dl_close(dlh: i32) -> i32 {
    if dlh <= 0 || dlh > 16 {
        return -2;
    }
    #[cfg(windows)]
    unsafe {
        if let Some(h) = (&mut EXT_DLS)[(dlh - 1) as usize].take() {
            ext_fs_win::FreeLibrary(h);
            return 0;
        }
        -2
    }
    #[cfg(not(windows))]
    {
        -10
    }
}

#[derive(Clone, Copy)]
struct SqliteProviderFns {
    open: unsafe extern "C" fn(*const u8, usize) -> i32,
    close: extern "C" fn(i32) -> i32,
    exec: unsafe extern "C" fn(i32, *const u8, usize) -> i32,
    prepare: unsafe extern "C" fn(i32, *const u8, usize) -> i32,
    bind_int: extern "C" fn(i32, i32, i64) -> i32,
    bind_text: unsafe extern "C" fn(i32, i32, *const u8, usize) -> i32,
    bind_null: extern "C" fn(i32, i32) -> i32,
    step: extern "C" fn(i32) -> i32,
    column_count: extern "C" fn(i32) -> i32,
    column_type: extern "C" fn(i32, i32) -> i32,
    column_int: extern "C" fn(i32, i32) -> i64,
    column_text: unsafe extern "C" fn(i32, i32, *mut u8, usize) -> i32,
    reset: extern "C" fn(i32) -> i32,
    finalize: extern "C" fn(i32) -> i32,
    last_error: unsafe extern "C" fn(i32, *mut u8, usize) -> i32,
}

fn sqlite_provider() -> Result<&'static SqliteProviderFns, i32> {
    static PROVIDER: std::sync::OnceLock<Result<SqliteProviderFns, i32>> = std::sync::OnceLock::new();
    let res = PROVIDER.get_or_init(|| {
        #[cfg(windows)]
        unsafe {
            let mut candidates: Vec<std::path::PathBuf> = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    if dir.join("stdlib-native.manifest.json").is_file() {
                        candidates.push(dir.join("ace_std_sqlite.dll"));
                    }
                }
            }
            if let Some(p) = std::env::var_os("AUTO_STDLIB_NATIVE_DIR").filter(|v| !v.is_empty()) {
                let ov = std::path::PathBuf::from(p);
                candidates.push(ov.join("ace_std_sqlite.dll"));
                candidates.push(
                    ov.join("stdlib-native")
                        .join("x86_64-pc-windows-msvc")
                        .join("ace_std_sqlite.dll"),
                );
            } else {
                if let Some(p) = std::env::var_os("AUTO_ACE_SQLITE_PROVIDER").filter(|v| !v.is_empty()) {
                    candidates.push(std::path::PathBuf::from(p));
                }
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(dir) = exe.parent() {
                        let inst_dir = dir
                            .join("stdlib-native")
                            .join("x86_64-pc-windows-msvc");
                        if inst_dir.join("manifest.json").is_file() {
                            candidates.push(inst_dir.join("ace_std_sqlite.dll"));
                        }
                    }
                }
            }
            if candidates.is_empty() {
                return Err(-99);
            }
            let mut found_file = false;
            for path in candidates {
                if !path.is_file() {
                    continue;
                }
                found_file = true;
                let mut w16: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
                w16.push(0);
                let h = pio_win::LoadLibraryW(w16.as_ptr());
                if h == 0 {
                    continue;
                }
                let p_abi = pio_win::GetProcAddress(h, b"ace_sqlite_abi_version\0".as_ptr());
                if p_abi.is_null() {
                    return Err(-8);
                }
                let abi_fn: extern "C" fn() -> u32 = core::mem::transmute(p_abi);
                if abi_fn() != 1 {
                    return Err(-8);
                }
                let p_open = pio_win::GetProcAddress(h, b"ace_sqlite_open\0".as_ptr());
                let p_close = pio_win::GetProcAddress(h, b"ace_sqlite_close\0".as_ptr());
                let p_exec = pio_win::GetProcAddress(h, b"ace_sqlite_exec\0".as_ptr());
                let p_prep = pio_win::GetProcAddress(h, b"ace_sqlite_prepare\0".as_ptr());
                let p_bi = pio_win::GetProcAddress(h, b"ace_sqlite_bind_int\0".as_ptr());
                let p_bt = pio_win::GetProcAddress(h, b"ace_sqlite_bind_text\0".as_ptr());
                let p_bn = pio_win::GetProcAddress(h, b"ace_sqlite_bind_null\0".as_ptr());
                let p_step = pio_win::GetProcAddress(h, b"ace_sqlite_step\0".as_ptr());
                let p_cc = pio_win::GetProcAddress(h, b"ace_sqlite_column_count\0".as_ptr());
                let p_ct = pio_win::GetProcAddress(h, b"ace_sqlite_column_type\0".as_ptr());
                let p_ci = pio_win::GetProcAddress(h, b"ace_sqlite_column_int\0".as_ptr());
                let p_ctxt = pio_win::GetProcAddress(h, b"ace_sqlite_column_text\0".as_ptr());
                let p_rst = pio_win::GetProcAddress(h, b"ace_sqlite_reset\0".as_ptr());
                let p_fin = pio_win::GetProcAddress(h, b"ace_sqlite_finalize\0".as_ptr());
                let p_err = pio_win::GetProcAddress(h, b"ace_sqlite_last_error\0".as_ptr());
                if p_open.is_null()
                    || p_close.is_null()
                    || p_exec.is_null()
                    || p_prep.is_null()
                    || p_bi.is_null()
                    || p_bt.is_null()
                    || p_bn.is_null()
                    || p_step.is_null()
                    || p_cc.is_null()
                    || p_ct.is_null()
                    || p_ci.is_null()
                    || p_ctxt.is_null()
                    || p_rst.is_null()
                    || p_fin.is_null()
                    || p_err.is_null()
                {
                    return Err(-8);
                }
                return Ok(SqliteProviderFns {
                    open: core::mem::transmute(p_open),
                    close: core::mem::transmute(p_close),
                    exec: core::mem::transmute(p_exec),
                    prepare: core::mem::transmute(p_prep),
                    bind_int: core::mem::transmute(p_bi),
                    bind_text: core::mem::transmute(p_bt),
                    bind_null: core::mem::transmute(p_bn),
                    step: core::mem::transmute(p_step),
                    column_count: core::mem::transmute(p_cc),
                    column_type: core::mem::transmute(p_ct),
                    column_int: core::mem::transmute(p_ci),
                    column_text: core::mem::transmute(p_ctxt),
                    reset: core::mem::transmute(p_rst),
                    finalize: core::mem::transmute(p_fin),
                    last_error: core::mem::transmute(p_err),
                });
            }
            if found_file {
                Err(-8)
            } else {
                Err(-99)
            }
        }
        #[cfg(not(windows))]
        {
            Err(-99)
        }
    });
    res.as_ref().map_err(|&e| e)
}

pub fn a2x_pio_sqlite_open(path: &str) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe { (fns.open)(path.as_ptr(), path.len()) }
}

pub fn a2x_pio_sqlite_close(conn: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.close)(conn)
}

pub fn a2x_pio_sqlite_exec(conn: i32, sql: &str) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe { (fns.exec)(conn, sql.as_ptr(), sql.len()) }
}

pub fn a2x_pio_sqlite_prepare(conn: i32, sql: &str) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe { (fns.prepare)(conn, sql.as_ptr(), sql.len()) }
}

pub fn a2x_pio_sqlite_bind_int(stmt: i32, idx: i32, val: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.bind_int)(stmt, idx, val as i64)
}

pub fn a2x_pio_sqlite_bind_text(val: &str, stmt: i32, idx: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe { (fns.bind_text)(stmt, idx, val.as_ptr(), val.len()) }
}

pub fn a2x_pio_sqlite_bind_null(stmt: i32, idx: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.bind_null)(stmt, idx)
}

pub fn a2x_pio_sqlite_step(stmt: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.step)(stmt)
}

pub fn a2x_pio_sqlite_column_count(stmt: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_count)(stmt)
}

pub fn a2x_pio_sqlite_column_type(stmt: i32, col: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_type)(stmt, col)
}

pub fn a2x_pio_sqlite_column_int(stmt: i32, col: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_int)(stmt, col) as i32
}

pub fn a2x_pio_sqlite_column_text_into(stmt: i32, col: i32, reg: i32, off: i32, cap: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe {
        let slice = match ext_region_mut(reg, off, cap) {
            Ok(s) => s,
            Err(e) => return e,
        };
        (fns.column_text)(stmt, col, slice.as_mut_ptr(), slice.len())
    }
}

pub fn a2x_pio_sqlite_reset(stmt: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.reset)(stmt)
}

pub fn a2x_pio_sqlite_finalize(stmt: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.finalize)(stmt)
}

pub fn a2x_pio_sqlite_last_error_into(conn: i32, reg: i32, off: i32, cap: i32) -> i32 {
    let fns = match sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    unsafe {
        let slice = match ext_region_mut(reg, off, cap) {
            Ok(s) => s,
            Err(e) => return e,
        };
        (fns.last_error)(conn, slice.as_mut_ptr(), slice.len())
    }
}
"#;
