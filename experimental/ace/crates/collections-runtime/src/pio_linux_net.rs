//! PLAN-1063: Ordinary AC Linux (`x86_64-unknown-linux-musl`, `#![no_std]`)
//! TCP socket and listener operations using raw x86_64 Linux syscalls +
//! `mn-platform-shim` ledger hooks. Zero libc/CRT.

use core::ptr::{copy_nonoverlapping, null};

use crate::linux_os::{is_errno, sc1, sc2, sc3, sc4, sc6};
use crate::pio_1147::{
    find_mem_slot, mn_pio_local_alloc_slot, mn_pio_local_find_slot, mn_pio_state_address,
    mn_pio_xfer_state_address, PioRecord,
};

const SYS_CLOSE: isize = 3;
const SYS_POLL: isize = 7;
const SYS_SOCKET: isize = 41;
const SYS_CONNECT: isize = 42;
const SYS_SENDTO: isize = 44;
const SYS_RECVFROM: isize = 45;
const SYS_BIND: isize = 49;
const SYS_LISTEN: isize = 50;
const SYS_GETSOCKNAME: isize = 51;
const SYS_SETSOCKOPT: isize = 54;
const SYS_GETSOCKOPT: isize = 55;
const SYS_CLOCK_GETTIME: isize = 228;
const SYS_ACCEPT4: isize = 288;

const AF_INET: usize = 2;
const AF_INET6: usize = 10;
const SOCK_STREAM: usize = 1;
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
