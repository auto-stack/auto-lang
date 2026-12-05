//! PLAN-1063: Ordinary AC Linux (`x86_64-unknown-linux-musl`, `#![no_std]`)
//! TCP socket and listener operations using raw x86_64 Linux syscalls +
//! `mn-platform-shim` ledger hooks. Zero libc/CRT.

use core::ptr::{copy_nonoverlapping, null};

use crate::linux_os::{is_errno, sc1, sc2, sc3, sc4, sc6};
use crate::pio_1147::{
    find_mem_slot, mn_pio_local_alloc_slot, mn_pio_local_find_slot, mn_pio_state_address,
    mn_pio_xfer_state_address, PioRecord,
};

const SYS_READ: isize = 0;
const SYS_WRITE: isize = 1;
const SYS_CLOSE: isize = 3;
const SYS_POLL: isize = 7;
const SYS_SOCKET: isize = 41;
const SYS_CONNECT: isize = 42;
const SYS_SENDTO: isize = 44;
const SYS_RECVFROM: isize = 45;
const SYS_SHUTDOWN: isize = 48;
const SYS_BIND: isize = 49;
const SYS_LISTEN: isize = 50;
const SYS_GETSOCKNAME: isize = 51;
const SYS_SETSOCKOPT: isize = 54;
const SYS_GETSOCKOPT: isize = 55;
const SYS_CLOCK_GETTIME: isize = 228;
const SYS_UNLINKAT: isize = 263;
const SYS_ACCEPT4: isize = 288;

const AF_UNIX: usize = 1;
const AF_INET: usize = 2;
const AF_INET6: usize = 10;
const SOCK_STREAM: usize = 1;
const SOCK_DGRAM: usize = 2;
const SOCK_NONBLOCK: usize = 0o4000;
const SOCK_CLOEXEC: usize = 0o2000000;
const IPPROTO_TCP: usize = 6;
const SOL_SOCKET: usize = 1;
const SO_REUSEADDR: usize = 2;
const SO_ERROR: usize = 4;
const POLLIN: i16 = 0x1;
const POLLOUT: i16 = 0x4;
const MSG_NOSIGNAL: usize = 0x4000;

const INVALID_HANDLE: i32 = -2;
const INVALID_BOUNDS: i32 = -4;
const INVALID_VALUE: i32 = -7;
const OS_FAILED: i32 = -8;
const BUDGET: i32 = -9;
const RETRY: i32 = -10;
const TIMEOUT: i32 = -11;

const KIND_SOCKET: i32 = 6;
const KIND_LISTENER: i32 = 7;
const MAX_SOCKETS: u32 = 16;
const MAX_CALL_BYTES: i32 = 65_536;
const MAX_RUN_BYTES: i32 = 1_048_576;

static mut STREAMS: u32 = 0;
static mut NET_BYTES: i32 = 0;

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[inline]
unsafe fn set_last_err(errno: u32) -> i32 {
    let header = mn_pio_state_address();
    (*header).last_os_error = if errno == 0 { 5 } else { errno as i32 };
    OS_FAILED
}

#[inline]
unsafe fn clear_last_err() {
    let header = mn_pio_state_address();
    (*header).last_os_error = 0;
}

unsafe fn clock_mono_ms() -> i64 {
    let mut ts = [0i64; 2];
    let ret = sc2(SYS_CLOCK_GETTIME, 1, ts.as_mut_ptr() as usize);
    if is_errno(ret) {
        return 0;
    }
    ts[0].saturating_mul(1000) + ts[1] / 1_000_000
}

unsafe fn charge_net_budget(len: i32) -> Result<(), i32> {
    if len < 0 || len > MAX_CALL_BYTES {
        return Err(BUDGET);
    }
    let xfer = mn_pio_xfer_state_address();
    if (*xfer).active != 0 {
        if (*xfer).net_bytes > (*xfer).limit - len {
            return Err(BUDGET);
        }
        (*xfer).net_bytes += len;
        return Ok(());
    }
    if NET_BYTES + len > MAX_RUN_BYTES {
        return Err(BUDGET);
    }
    NET_BYTES += len;
    Ok(())
}

fn parse_ipv4(host: &[u8]) -> Option<[u8; 4]> {
    if host.eq_ignore_ascii_case(b"localhost") {
        return Some([127, 0, 0, 1]);
    }
    let mut out = [0u8; 4];
    let mut octet = 0usize;
    let mut val = 0u32;
    let mut has_digit = false;
    for &b in host {
        if b == b'.' {
            if !has_digit || octet >= 3 || val > 255 {
                return None;
            }
            out[octet] = val as u8;
            octet += 1;
            val = 0;
            has_digit = false;
        } else if (b'0'..=b'9').contains(&b) {
            val = val * 10 + (b - b'0') as u32;
            if val > 255 {
                return None;
            }
            has_digit = true;
        } else {
            return None;
        }
    }
    if !has_digit || octet != 3 || val > 255 {
        return None;
    }
    out[3] = val as u8;
    Some(out)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_connect(host: *const u8, len: i32, port: i32) -> i32 {
    if STREAMS >= MAX_SOCKETS {
        return BUDGET;
    }
    if host.is_null() || len <= 0 || len > 256 || !(1..=65535).contains(&port) {
        return INVALID_VALUE;
    }
    let hslice = core::slice::from_raw_parts(host, len as usize);
    let port_be = (port as u16).to_be_bytes();
    let (fd, sa, sa_len): (isize, [u8; 28], usize) = if let Some(ip4) = parse_ipv4(hslice) {
        let mut sa = [0u8; 28];
        sa[0..2].copy_from_slice(&2u16.to_ne_bytes());
        sa[2..4].copy_from_slice(&port_be);
        sa[4..8].copy_from_slice(&ip4);
        let fd = sc3(
            SYS_SOCKET,
            AF_INET,
            SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC,
            IPPROTO_TCP,
        );
        (fd, sa, 16)
    } else if hslice == b"::1" {
        let mut sa = [0u8; 28];
        sa[0..2].copy_from_slice(&10u16.to_ne_bytes());
        sa[2..4].copy_from_slice(&port_be);
        sa[23] = 1;
        let fd = sc3(
            SYS_SOCKET,
            AF_INET6,
            SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC,
            IPPROTO_TCP,
        );
        (fd, sa, 28)
    } else {
        return set_last_err(22);
    };
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let cret = sc3(SYS_CONNECT, fd as usize, sa.as_ptr() as usize, sa_len);
    if is_errno(cret) {
        let e = (-cret) as u32;
        if e != 115 {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err(e);
        }
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLOUT,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, 5000);
        if is_errno(pret) || pret <= 0 {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return if pret == 0 {
                TIMEOUT
            } else {
                set_last_err((-pret) as u32)
            };
        }
        let mut so_err: i32 = 0;
        let mut optlen: u32 = 4;
        let gret = sc6(
            SYS_GETSOCKOPT,
            fd as usize,
            SOL_SOCKET,
            SO_ERROR,
            &mut so_err as *mut i32 as usize,
            &mut optlen as *mut u32 as usize,
            0,
        );
        if is_errno(gret) || so_err != 0 {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err(if so_err != 0 {
                so_err as u32
            } else {
                (-gret) as u32
            });
        }
    }
    let h = mn_pio_local_alloc_slot(KIND_SOCKET, fd as usize, 0, 0, 0);
    if h <= 0 {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return h;
    }
    STREAMS += 1;
    clear_last_err();
    h
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_write_some(
    handle: i32,
    buf: *const u8,
    len: i32,
) -> i32 {
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    if buf.is_null() && len != 0 {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    if len == 0 {
        return 0;
    }
    let fd = (*(slot as *const PioRecord)).address;
    let n = sc6(SYS_SENDTO, fd, buf as usize, len as usize, MSG_NOSIGNAL, 0, 0);
    if is_errno(n) {
        let e = (-n) as u32;
        if e == 11 {
            return RETRY;
        }
        return set_last_err(e);
    }
    clear_last_err();
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_write_region(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
) -> i32 {
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    if len == 0 {
        return 0;
    }
    let fd = (*(slot as *const PioRecord)).address;
    let ptr = ((*mslot).address as *const u8).add(off as usize);
    let n = sc6(SYS_SENDTO, fd, ptr as usize, len as usize, MSG_NOSIGNAL, 0, 0);
    if is_errno(n) {
        let e = (-n) as u32;
        if e == 11 {
            return RETRY;
        }
        return set_last_err(e);
    }
    clear_last_err();
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_read_into(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
) -> i32 {
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    if len == 0 {
        return 0;
    }
    let fd = (*(slot as *const PioRecord)).address;
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    let n = sc6(SYS_RECVFROM, fd, ptr as usize, len as usize, 0, 0, 0);
    if is_errno(n) {
        let e = (-n) as u32;
        if e == 11 {
            return RETRY;
        }
        return set_last_err(e);
    }
    clear_last_err();
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_read_into_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = (((deadline_hi as u32) as u64) << 32 | ((deadline_lo as u32) as u64)) as i64;
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    if len == 0 {
        return 0;
    }
    let fd = (*(slot as *const PioRecord)).address;
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    loop {
        let now = clock_mono_ms();
        if now >= deadline_ms {
            return TIMEOUT;
        }
        let n = sc6(SYS_RECVFROM, fd, ptr as usize, len as usize, 0, 0, 0);
        if !is_errno(n) {
            clear_last_err();
            return n as i32;
        }
        let e = (-n) as u32;
        if e == 4 {
            continue;
        }
        if e != 11 {
            return set_last_err(e);
        }
        let slice_ms = (deadline_ms - now).min(50) as usize;
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLIN,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, slice_ms);
        if is_errno(pret) && (-pret) != 4 {
            return set_last_err((-pret) as u32);
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_write_region_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = (((deadline_hi as u32) as u64) << 32 | ((deadline_lo as u32) as u64)) as i64;
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    if len == 0 {
        return 0;
    }
    let fd = (*(slot as *const PioRecord)).address;
    let ptr = ((*mslot).address as *const u8).add(off as usize);
    loop {
        let now = clock_mono_ms();
        if now >= deadline_ms {
            return TIMEOUT;
        }
        let n = sc6(SYS_SENDTO, fd, ptr as usize, len as usize, MSG_NOSIGNAL, 0, 0);
        if !is_errno(n) {
            clear_last_err();
            return n as i32;
        }
        let e = (-n) as u32;
        if e == 4 {
            continue;
        }
        if e != 11 {
            return set_last_err(e);
        }
        let slice_ms = (deadline_ms - now).min(50) as usize;
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLOUT,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, slice_ms);
        if is_errno(pret) && (-pret) != 4 {
            return set_last_err((-pret) as u32);
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_close(handle: i32) -> i32 {
    let slot = mn_pio_local_find_slot(handle, KIND_SOCKET);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let rec = slot as *mut PioRecord;
    let ret = sc1(SYS_CLOSE, (*rec).address);
    (*rec).released = 1;
    STREAMS = STREAMS.saturating_sub(1);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_listen(port: i32) -> i32 {
    if !(0..=65535).contains(&port) {
        return INVALID_VALUE;
    }
    let fd = sc3(
        SYS_SOCKET,
        AF_INET,
        SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC,
        IPPROTO_TCP,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let one: i32 = 1;
    let _ = sc6(
        SYS_SETSOCKOPT,
        fd as usize,
        SOL_SOCKET,
        SO_REUSEADDR,
        &one as *const i32 as usize,
        4,
        0,
    );
    let mut sa = [0u8; 16];
    sa[0..2].copy_from_slice(&2u16.to_ne_bytes());
    sa[2..4].copy_from_slice(&(port as u16).to_be_bytes());
    sa[4..8].copy_from_slice(&[127, 0, 0, 1]);
    let bret = sc3(SYS_BIND, fd as usize, sa.as_ptr() as usize, 16);
    if is_errno(bret) {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return set_last_err((-bret) as u32);
    }
    let lret = sc2(SYS_LISTEN, fd as usize, 64);
    if is_errno(lret) {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return set_last_err((-lret) as u32);
    }
    let h = mn_pio_local_alloc_slot(KIND_LISTENER, fd as usize, 0, 0, 0);
    if h <= 0 {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return h;
    }
    clear_last_err();
    h
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_local_port(handle: i32) -> i32 {
    let slot = mn_pio_local_find_slot(handle, KIND_LISTENER);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let fd = (*(slot as *const PioRecord)).address;
    let mut sa = [0u8; 28];
    let mut slen: u32 = 28;
    let ret = sc3(
        SYS_GETSOCKNAME,
        fd,
        sa.as_mut_ptr() as usize,
        &mut slen as *mut u32 as usize,
    );
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    u16::from_be_bytes([sa[2], sa[3]]) as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_accept(handle: i32) -> i32 {
    if STREAMS >= MAX_SOCKETS {
        return BUDGET;
    }
    let slot = mn_pio_local_find_slot(handle, KIND_LISTENER);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let fd = (*(slot as *const PioRecord)).address;
    let mut pfd = PollFd {
        fd: fd as i32,
        events: POLLIN,
        revents: 0,
    };
    let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, 50);
    if is_errno(pret) {
        return set_last_err((-pret) as u32);
    }
    if pret == 0 {
        return RETRY;
    }
    let mut sa = [0u8; 28];
    let mut slen: u32 = 28;
    let cfd = sc4(
        SYS_ACCEPT4,
        fd,
        sa.as_mut_ptr() as usize,
        &mut slen as *mut u32 as usize,
        SOCK_NONBLOCK | SOCK_CLOEXEC,
    );
    if is_errno(cfd) {
        let e = (-cfd) as u32;
        if e == 11 {
            return RETRY;
        }
        return set_last_err(e);
    }
    let h = mn_pio_local_alloc_slot(KIND_SOCKET, cfd as usize, 0, 0, 0);
    if h <= 0 {
        let _ = sc1(SYS_CLOSE, cfd as usize);
        return h;
    }
    STREAMS += 1;
    clear_last_err();
    h
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tcp_listener_close(handle: i32) -> i32 {
    let slot = mn_pio_local_find_slot(handle, KIND_LISTENER);
    if slot <= 0 {
        return if slot < 0 { slot as i32 } else { INVALID_HANDLE };
    }
    let rec = slot as *mut PioRecord;
    let ret = sc1(SYS_CLOSE, (*rec).address);
    (*rec).released = 1;
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_poll_ready(
    region: i32,
    count: i32,
    timeout_ms: i32,
) -> i32 {
    if !(0..=64).contains(&count) {
        return INVALID_BOUNDS;
    }
    let mslot = match find_mem_slot(region) {
        Ok(v) => v.0,
        Err(e) => return e,
    };
    let need = (count as u64) * 12;
    if need > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if count == 0 {
        return 0;
    }
    let base = (*mslot).address as *mut u8;
    let mut fds = [PollFd { fd: -1, events: 0, revents: 0 }; 64];
    for i in 0..(count as usize) {
        let off = i * 12;
        let h = core::ptr::read_unaligned(base.add(off) as *const i32);
        let ev = core::ptr::read_unaligned(base.add(off + 4) as *const i32);
        let sslot = mn_pio_local_find_slot(h, 0);
        if sslot <= 0 {
            return if sslot < 0 { sslot as i32 } else { INVALID_HANDLE };
        }
        let rec = sslot as *const PioRecord;
        if (*rec).kind != KIND_SOCKET && (*rec).kind != KIND_LISTENER {
            return -3;
        }
        let mut pev: i16 = 0;
        if (ev & 1) != 0 {
            pev |= POLLIN;
        }
        if (ev & 2) != 0 {
            pev |= POLLOUT;
        }
        fds[i] = PollFd {
            fd: (*rec).address as i32,
            events: pev,
            revents: 0,
        };
    }
    let pret = sc3(
        SYS_POLL,
        fds.as_mut_ptr() as usize,
        count as usize,
        timeout_ms as usize,
    );
    if is_errno(pret) {
        return set_last_err((-pret) as u32);
    }
    let mut ready = 0i32;
    for i in 0..(count as usize) {
        let r = fds[i].revents;
        let mut out = 0i32;
        if (r & POLLIN) != 0 {
            out |= 1;
        }
        if (r & POLLOUT) != 0 {
            out |= 2;
        }
        if (r & 0x8) != 0 {
            out |= 4;
        }
        if (r & 0x30) != 0 {
            out |= 8;
        }
        core::ptr::write_unaligned(base.add(i * 12 + 8) as *mut i32, out);
        if out != 0 {
            ready += 1;
        }
    }
    clear_last_err();
    ready
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_drain() -> i32 {
    let header = mn_pio_state_address();
    let records = header.add(1).cast::<PioRecord>();
    let mut residue = 0;
    for index in 0..(*header).initialized_slots.max(0) as usize {
        let slot = &mut *records.add(index);
        if slot.released == 0 && (slot.kind == KIND_SOCKET || slot.kind == KIND_LISTENER) {
            let _ = sc1(SYS_CLOSE, slot.address);
            slot.released = 1;
            residue = 1;
        }
    }
    let _ = null::<u8>();
    residue
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_connect(
    _host: *const u8,
    _host_len: i32,
    _port: i32,
    _trust: *const u8,
    _trust_len: i32,
    _dlo: i32,
    _dhi: i32,
) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_write_region_deadline(
    _sock: i32,
    _region: i32,
    _off: i32,
    _len: i32,
    _dlo: i32,
    _dhi: i32,
) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_read_into_deadline(
    _sock: i32,
    _region: i32,
    _off: i32,
    _len: i32,
    _dlo: i32,
    _dhi: i32,
) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_cancel(_sock: i32) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_close(_sock: i32) -> i32 {
    -10
}

#[allow(dead_code)]
unsafe fn _keep_copy(src: *const u8, dst: *mut u8, n: usize) {
    copy_nonoverlapping(src, dst, n);
}

// ---------------------------------------------------------------------------
// PLAN-1242: UDP, AF_UNIX IPC, DNS, socket options & TLS server (Linux x86_64)
// ---------------------------------------------------------------------------

const KIND_UDP: i32 = 8;
const KIND_IPC: i32 = 9;

unsafe fn lnx_parse_ipv4(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut oct = 0usize;
    let mut val = 0u32;
    let mut has = false;
    for &b in s {
        if b == b'.' {
            if !has || oct >= 3 || val > 255 {
                return None;
            }
            out[oct] = val as u8;
            oct += 1;
            val = 0;
            has = false;
        } else if b.is_ascii_digit() {
            val = val * 10 + (b - b'0') as u32;
            if val > 255 {
                return None;
            }
            has = true;
        } else {
            return None;
        }
    }
    if !has || oct != 3 || val > 255 {
        return None;
    }
    out[3] = val as u8;
    Some(out)
}

unsafe fn lnx_encode_sockaddr(addr: &[u8], port: u16, out: &mut [u8; 28]) -> Option<usize> {
    out.fill(0);
    if let Some(v4) = lnx_parse_ipv4(addr) {
        out[0..2].copy_from_slice(&(AF_INET as u16).to_le_bytes());
        out[2..4].copy_from_slice(&port.to_be_bytes());
        out[4..8].copy_from_slice(&v4);
        return Some(16);
    }
    if addr == b"::1" || addr == b"::" {
        out[0..2].copy_from_slice(&(AF_INET6 as u16).to_le_bytes());
        out[2..4].copy_from_slice(&port.to_be_bytes());
        if addr == b"::1" {
            out[23] = 1;
        }
        return Some(28);
    }
    None
}

unsafe fn lnx_parse_peer(peer: &[u8], out: &mut [u8; 28]) -> Option<usize> {
    let (host, port_s) = if peer.starts_with(b"[") {
        let rb = peer.iter().position(|&b| b == b']')?;
        if rb + 2 >= peer.len() || peer[rb + 1] != b':' {
            return None;
        }
        (&peer[1..rb], &peer[rb + 2..])
    } else {
        let c = peer.iter().rposition(|&b| b == b':')?;
        (&peer[..c], &peer[c + 1..])
    };
    let mut port = 0u32;
    if port_s.is_empty() {
        return None;
    }
    for &b in port_s {
        if !b.is_ascii_digit() {
            return None;
        }
        port = port * 10 + (b - b'0') as u32;
        if port > 65535 {
            return None;
        }
    }
    lnx_encode_sockaddr(host, port as u16, out)
}

unsafe fn lnx_fmt_u16(mut v: u16, buf: &mut [u8], pos: &mut usize) {
    let mut tmp = [0u8; 5];
    let mut n = 0usize;
    if v == 0 {
        buf[*pos] = b'0';
        *pos += 1;
        return;
    }
    while v > 0 {
        tmp[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    while n > 0 {
        n -= 1;
        buf[*pos] = tmp[n];
        *pos += 1;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_udp_bind(
    addr_ptr: *const u8,
    addr_len: i32,
    port: i32,
) -> i32 {
    if addr_ptr.is_null() || addr_len <= 0 || !(0..=65535).contains(&port) {
        return INVALID_VALUE;
    }
    let addr = core::slice::from_raw_parts(addr_ptr, addr_len as usize);
    let mut sa = [0u8; 28];
    let Some(sa_len) = lnx_encode_sockaddr(addr, port as u16, &mut sa) else {
        return INVALID_VALUE;
    };
    let af = if sa_len == 28 { AF_INET6 } else { AF_INET };
    let fd = sc3(SYS_SOCKET, af, SOCK_DGRAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let br = sc3(SYS_BIND, fd as usize, sa.as_ptr() as usize, sa_len);
    if is_errno(br) {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return set_last_err((-br) as u32);
    }
    let h = mn_pio_local_alloc_slot(KIND_UDP, fd as usize, 0, 0, af as i32);
    if h < 0 {
        let _ = sc1(SYS_CLOSE, fd as usize);
    }
    h
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_udp_send_to(
    uh: i32,
    peer_ptr: *const u8,
    peer_len: i32,
    reg: i32,
    len: i32,
) -> i32 {
    if peer_ptr.is_null() || peer_len <= 0 || len < 0 || len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let uslot = mn_pio_local_find_slot(uh, KIND_UDP);
    if uslot <= 0 {
        return uslot as i32;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let peer = core::slice::from_raw_parts(peer_ptr, peer_len as usize);
    let mut sa = [0u8; 28];
    let Some(sa_len) = lnx_parse_peer(peer, &mut sa) else {
        return INVALID_VALUE;
    };
    let fd = (*(uslot as *mut PioRecord)).address;
    let r = sc6(
        SYS_SENDTO,
        fd,
        (*mslot).address,
        len as usize,
        MSG_NOSIGNAL,
        sa.as_ptr() as usize,
        sa_len,
    );
    if is_errno(r) {
        let e = -r;
        if e == 11 {
            return RETRY;
        }
        return set_last_err(e as u32);
    }
    r as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_udp_recv_from(
    uh: i32,
    reg: i32,
    max_len: i32,
    timeout_ms: i32,
) -> i32 {
    if max_len < 0 || max_len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let uslot = mn_pio_local_find_slot(uh, KIND_UDP);
    if uslot <= 0 {
        return uslot as i32;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (3 + 48 + max_len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let fd = (*(uslot as *mut PioRecord)).address as i32;
    let mut pfd = PollFd {
        fd,
        events: POLLIN,
        revents: 0,
    };
    let wait = if timeout_ms < 0 { usize::MAX } else { timeout_ms as usize };
    let pr = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, wait);
    if pr == 0 {
        return TIMEOUT;
    }
    if is_errno(pr) {
        return set_last_err((-pr) as u32);
    }
    let mut sa = [0u8; 28];
    let mut sa_len = 28u32;
    let mut tmp = [0u8; 4096];
    let cap = (max_len as usize).min(tmp.len());
    let n = sc6(
        SYS_RECVFROM,
        fd as usize,
        tmp.as_mut_ptr() as usize,
        cap,
        0,
        sa.as_mut_ptr() as usize,
        &mut sa_len as *mut u32 as usize,
    );
    if is_errno(n) {
        let e = -n;
        if e == 11 {
            return TIMEOUT;
        }
        return set_last_err(e as u32);
    }
    let af = u16::from_le_bytes([sa[0], sa[1]]) as usize;
    let port = u16::from_be_bytes([sa[2], sa[3]]);
    let mut peer_buf = [0u8; 48];
    let mut plen = 0usize;
    if af == AF_INET {
        for i in 0..4 {
            if i > 0 {
                peer_buf[plen] = b'.';
                plen += 1;
            }
            lnx_fmt_u16(sa[4 + i] as u16, &mut peer_buf, &mut plen);
        }
    } else if af == AF_INET6 {
        peer_buf[0..3].copy_from_slice(b"::1");
        plen = 3;
    }
    let base = (*mslot).address as *mut u8;
    *base = (port & 0xFF) as u8;
    *base.add(1) = (port >> 8) as u8;
    *base.add(2) = plen as u8;
    copy_nonoverlapping(peer_buf.as_ptr(), base.add(3), plen);
    copy_nonoverlapping(tmp.as_ptr(), base.add(3 + plen), n as usize);
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_udp_ctrl(uh: i32, op: i32, val: i32) -> i32 {
    let uslot = mn_pio_local_find_slot(uh, KIND_UDP);
    if uslot <= 0 {
        return uslot as i32;
    }
    let rec = uslot as *mut PioRecord;
    let fd = (*rec).address;
    match op {
        0 => {
            let mut sa = [0u8; 28];
            let mut sl = 28u32;
            let r = sc3(
                SYS_GETSOCKNAME,
                fd,
                sa.as_mut_ptr() as usize,
                &mut sl as *mut u32 as usize,
            );
            if is_errno(r) {
                return set_last_err((-r) as u32);
            }
            u16::from_be_bytes([sa[2], sa[3]]) as i32
        }
        1 => {
            (*rec).released = 1;
            let _ = sc1(SYS_CLOSE, fd);
            0
        }
        2 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            let sr = sc6(SYS_SETSOCKOPT, fd, SOL_SOCKET, SO_REUSEADDR, &v as *const i32 as usize, 4, 0);
            if is_errno(sr) { set_last_err((-sr) as u32) } else { 0 }
        }
        3 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            let sr = sc6(SYS_SETSOCKOPT, fd, SOL_SOCKET, 6, &v as *const i32 as usize, 4, 0);
            if is_errno(sr) { set_last_err((-sr) as u32) } else { 0 }
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_ipc_open(
    mode: i32,
    name_ptr: *const u8,
    name_len: i32,
    _timeout_ms: i32,
    _flags: i32,
) -> i32 {
    if name_ptr.is_null() || name_len <= 0 || name_len > 90 {
        return INVALID_VALUE;
    }
    let name = core::slice::from_raw_parts(name_ptr, name_len as usize);
    let mut sa = [0u8; 110];
    sa[0..2].copy_from_slice(&(AF_UNIX as u16).to_le_bytes());
    let mut p = 2usize;
    if name[0] != b'/' {
        sa[p..p + 5].copy_from_slice(b"/tmp/");
        p += 5;
    }
    sa[p..p + name.len()].copy_from_slice(name);
    let path_end = p + name.len();
    sa[path_end] = 0;
    let sa_len = path_end + 1;

    let fd = sc3(SYS_SOCKET, AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    if mode == 0 {
        let _ = sc3(SYS_UNLINKAT, (-100isize) as usize, sa.as_ptr().add(2) as usize, 0);
        let br = sc3(SYS_BIND, fd as usize, sa.as_ptr() as usize, sa_len);
        if is_errno(br) {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err((-br) as u32);
        }
        let lr = sc2(SYS_LISTEN, fd as usize, 8);
        if is_errno(lr) {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err((-lr) as u32);
        }
        let h = mn_pio_local_alloc_slot(KIND_IPC, fd as usize, 0, 0, 1);
        if h < 0 {
            let _ = sc1(SYS_CLOSE, fd as usize);
        }
        h
    } else if mode == 1 {
        let cr = sc3(SYS_CONNECT, fd as usize, sa.as_ptr() as usize, sa_len);
        if is_errno(cr) && (-cr) != 115 {
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err((-cr) as u32);
        }
        let h = mn_pio_local_alloc_slot(KIND_IPC, fd as usize, 0, 0, 0);
        if h < 0 {
            let _ = sc1(SYS_CLOSE, fd as usize);
        }
        h
    } else {
        let _ = sc1(SYS_CLOSE, fd as usize);
        INVALID_VALUE
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_ipc_accept(lh: i32, timeout_ms: i32) -> i32 {
    let lslot = mn_pio_local_find_slot(lh, KIND_IPC);
    if lslot <= 0 {
        return lslot as i32;
    }
    let lfd = (*(lslot as *mut PioRecord)).address as i32;
    let mut pfd = PollFd {
        fd: lfd,
        events: POLLIN,
        revents: 0,
    };
    let wait = if timeout_ms < 0 { usize::MAX } else { timeout_ms as usize };
    let pr = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, wait);
    if pr == 0 {
        return TIMEOUT;
    }
    if is_errno(pr) {
        return set_last_err((-pr) as u32);
    }
    let cfd = sc4(SYS_ACCEPT4, lfd as usize, 0, 0, SOCK_NONBLOCK | SOCK_CLOEXEC);
    if is_errno(cfd) {
        let e = -cfd;
        if e == 11 {
            return TIMEOUT;
        }
        return set_last_err(e as u32);
    }
    let ch = mn_pio_local_alloc_slot(KIND_IPC, cfd as usize, 0, 0, 0);
    if ch < 0 {
        let _ = sc1(SYS_CLOSE, cfd as usize);
    }
    ch
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_ipc_io(
    ih: i32,
    op: i32,
    reg: i32,
    off: i32,
    len: i32,
    timeout_ms: i32,
) -> i32 {
    let islot = mn_pio_local_find_slot(ih, KIND_IPC);
    if islot <= 0 {
        return islot as i32;
    }
    let rec = islot as *mut PioRecord;
    let fd = (*rec).address;
    if op == 2 {
        (*rec).released = 1;
        let _ = sc1(SYS_CLOSE, fd);
        return 0;
    }
    if off < 0 || len < 0 || len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (off as u64).saturating_add(len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let ptr = (*mslot).address + (off as usize);
    if op == 0 {
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLIN,
            revents: 0,
        };
        let wait = if timeout_ms < 0 { usize::MAX } else { timeout_ms as usize };
        let pr = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, wait);
        if pr == 0 {
            return TIMEOUT;
        }
        if is_errno(pr) {
            return set_last_err((-pr) as u32);
        }
        let r = sc3(SYS_READ, fd, ptr, len as usize);
        if is_errno(r) {
            let e = -r;
            if e == 11 {
                return TIMEOUT;
            }
            return set_last_err(e as u32);
        }
        r as i32
    } else if op == 1 {
        let w = sc3(SYS_WRITE, fd, ptr, len as usize);
        if is_errno(w) {
            return set_last_err((-w) as u32);
        }
        w as i32
    } else {
        INVALID_VALUE
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_dns_resolve(
    family_hint: i32,
    host_ptr: *const u8,
    host_len: i32,
    reg: i32,
    max_len: i32,
) -> i32 {
    if host_ptr.is_null() || host_len <= 0 || max_len < 0 || max_len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (max_len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let host = core::slice::from_raw_parts(host_ptr, host_len as usize);
    let dst = core::slice::from_raw_parts_mut((*mslot).address as *mut u8, max_len as usize);
    let out_bytes: &[u8] = if host.eq_ignore_ascii_case(b"localhost") {
        if family_hint == 6 {
            b"::1"
        } else if family_hint == 4 {
            b"127.0.0.1"
        } else {
            b"127.0.0.1\n::1"
        }
    } else if lnx_parse_ipv4(host).is_some() || host == b"::1" || host == b"::" {
        host
    } else {
        return OS_FAILED;
    };
    let n = out_bytes.len().min(dst.len());
    copy_nonoverlapping(out_bytes.as_ptr(), dst.as_mut_ptr(), n);
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_sock_opt(sh: i32, op: i32, val: i32) -> i32 {
    let sslot = mn_pio_local_find_slot(sh, KIND_SOCKET);
    if sslot <= 0 {
        return sslot as i32;
    }
    let fd = (*(sslot as *mut PioRecord)).address;
    match op {
        0 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            let r = sc6(SYS_SETSOCKOPT, fd, IPPROTO_TCP, 1, &v as *const i32 as usize, 4, 0);
            if is_errno(r) { set_last_err((-r) as u32) } else { 0 }
        }
        1 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            let r = sc6(SYS_SETSOCKOPT, fd, SOL_SOCKET, SO_REUSEADDR, &v as *const i32 as usize, 4, 0);
            if is_errno(r) { set_last_err((-r) as u32) } else { 0 }
        }
        2 => {
            let how = match val {
                0 => 0usize,
                1 => 1usize,
                _ => 2usize,
            };
            let r = sc2(SYS_SHUTDOWN, fd, how);
            if is_errno(r) { set_last_err((-r) as u32) } else { 0 }
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_srv_open(
    _port: i32,
    _spec_ptr: *const u8,
    _spec_len: i32,
    _flags: i32,
    _timeout_ms: i32,
) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_srv_io(
    _h: i32,
    _op: i32,
    _reg: i32,
    _off: i32,
    _len: i32,
    _timeout_ms: i32,
) -> i32 {
    -10
}
