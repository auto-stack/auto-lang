//! PLAN-1180 T-02: WinSock TCP client transport for the ordinary AC package
//! lane, sharing `mn-platform-shim`'s `.bss` ledger and `mn_pio_xfer` transfer
//! budget. Plain `extern "system"` WinSock imports ensure `ws2_32.dll` is NEVER
//! linked unless `link_only_with_net(..., true)` explicitly passes `ws2_32.lib`
//! for an authorized, net-reachable build.

use crate::pio_1147::{
    combine_deadline_ms, mn_pio_local_alloc_slot, mn_pio_local_find_slot, mn_pio_state_address,
    mn_pio_xfer_state_address, PioRecord,
};
use core::mem::size_of;
use core::ptr::{addr_of_mut, null, null_mut};

const INVALID_BOUNDS: i32 = -4;
const INVALID_VALUE: i32 = -7;
const OS_FAILED: i32 = -8;
const BUDGET: i32 = -9;
const RETRY: i32 = -10;
const TIMEOUT: i32 = -11;

const MAX_SOCKETS: u32 = 16;
const MAX_CALL_BYTES: i32 = 65_536;
const MAX_RUN_BYTES: i32 = 1_048_576;
const CONNECT_MS: i32 = 5000;
const WRITE_MS: i32 = 5000;
const READ_MS: i32 = 500;

const KIND_MEM: i32 = 2;
const KIND_SOCKET: i32 = 6;
const KIND_TLS_SOCKET: i32 = 7;

type Socket = usize;
const INVALID_SOCKET: Socket = !0usize;
const SOCK_STREAM: i32 = 1;
const IPPROTO_TCP: i32 = 6;
const AI_NUMERICSERV: i32 = 0x0008;
const SOL_SOCKET: i32 = 0xFFFF;
const SO_ERROR: i32 = 0x1007;
const FIONBIO: i32 = 0x8004_667Eu32 as i32;
const POLLRDNORM: i16 = 0x0100;
const POLLWRNORM: i16 = 0x0010;
const WSAEWOULDBLOCK: i32 = 10035;
const WSAECONNRESET: i32 = 10054;
const WSAETIMEDOUT: i32 = 10060;
const WSAHOST_NOT_FOUND: i32 = 11001;

#[repr(C)]
struct WsaData {
    w_version: u16,
    w_high_version: u16,
    i_max_sockets: u16,
    i_max_udp_dg: u16,
    lp_vendor_info: *mut u8,
    sz_description: [u8; 257],
    sz_system_status: [u8; 129],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WsaPollFd {
    fd: Socket,
    events: i16,
    revents: i16,
}

#[repr(C)]
struct AddrInfoW {
    ai_flags: i32,
    ai_family: i32,
    ai_socktype: i32,
    ai_protocol: i32,
    ai_addrlen: usize,
    ai_canonname: *mut u16,
    ai_addr: *mut u8,
    ai_next: *mut AddrInfoW,
}

extern "system" {
    fn QueryPerformanceCounter(out: *mut i64) -> i32;
    fn QueryPerformanceFrequency(out: *mut i64) -> i32;
    fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(lpLibFileName: *const u16) -> isize;
    fn GetProcAddress(hModule: isize, lpProcName: *const u8) -> *const core::ffi::c_void;
}

#[link(name = "ws2_32", kind = "raw-dylib")]
extern "system" {
    // Minimal named WinSock client symbol set (13 symbols). Unreferenced
    // `mn_pio_net_*` COMDATs are discarded by `/OPT:REF`, so non-net builds
    // emit zero `ws2_32.dll` imports (enforced by `audit_ordinary_pe_imports`).
    fn WSAStartup(version_requested: u16, wsa_data: *mut WsaData) -> i32;
    fn WSACleanup() -> i32;
    fn WSAGetLastError() -> i32;
    fn WSAPoll(fd_array: *mut WsaPollFd, fds: u32, timeout: i32) -> i32;
    fn GetAddrInfoW(
        node_name: *const u16,
        service_name: *const u16,
        hints: *const AddrInfoW,
        result: *mut *mut AddrInfoW,
    ) -> i32;
    fn FreeAddrInfoW(addr_info: *mut AddrInfoW);
    fn socket(af: i32, kind: i32, protocol: i32) -> Socket;
    fn connect(s: Socket, name: *const u8, namelen: i32) -> i32;
    fn getsockopt(
        s: Socket,
        level: i32,
        optname: i32,
        optval: *mut u8,
        optlen: *mut i32,
    ) -> i32;
    fn ioctlsocket(s: Socket, cmd: i32, argp: *mut u32) -> i32;
    fn send(s: Socket, buf: *const u8, len: i32, flags: i32) -> i32;
    fn recv(s: Socket, buf: *mut u8, len: i32, flags: i32) -> i32;
    fn closesocket(s: Socket) -> i32;
}

static mut WINSOCK_STARTED: bool = false;
static mut STREAMS: u32 = 0;
static mut NET_BYTES: i32 = 0;

unsafe fn mono_ms_now() -> i64 {
    let mut freq: i64 = 0;
    let mut count: i64 = 0;
    if QueryPerformanceFrequency(&mut freq) == 0 || freq <= 0 {
        return 0;
    }
    if QueryPerformanceCounter(&mut count) == 0 {
        return 0;
    }
    ((count as i128 * 1000) / (freq as i128)) as i64
}

unsafe fn os_error(error: i32) -> i32 {
    let header = mn_pio_state_address();
    addr_of_mut!((*header).last_os_error).write(error);
    OS_FAILED
}

unsafe fn last_error() -> i32 {
    os_error(WSAGetLastError())
}

unsafe fn start_winsock() -> Result<(), i32> {
    if !WINSOCK_STARTED {
        let mut data: WsaData = core::mem::zeroed();
        let code = WSAStartup(0x0202, &mut data);
        if code != 0 {
            return Err(os_error(code));
        }
        WINSOCK_STARTED = true;
    }
    Ok(())
}

unsafe fn record(handle: i32, kind: i32) -> Result<*mut PioRecord, i32> {
    let found = mn_pio_local_find_slot(handle, kind);
    if found <= 0 {
        Err(found as i32)
    } else {
        Ok(found as *mut PioRecord)
    }
}

unsafe fn own_socket(sock: Socket) -> i32 {
    let result = mn_pio_local_alloc_slot(KIND_SOCKET, sock, 0, 0, 0);
    if result < 0 {
        closesocket(sock);
    } else {
        STREAMS += 1;
    }
    result
}

unsafe fn make_nonblocking(sock: Socket) -> Result<(), i32> {
    let mut enable: u32 = 1;
    if ioctlsocket(sock, FIONBIO, &mut enable) == 0 {
        Ok(())
    } else {
        Err(last_error())
    }
}

unsafe fn ready(sock: Socket, events: i16, ms: i32) -> Result<(), i32> {
    let mut fd = WsaPollFd {
        fd: sock,
        events,
        revents: 0,
    };
    match WSAPoll(&mut fd, 1, ms) {
        n if n > 0 => Ok(()),
        0 => Err(RETRY),
        _ => Err(last_error()),
    }
}

unsafe fn resolve_address(host: *const u8, len: i32, port: i32) -> Result<*mut AddrInfoW, i32> {
    if host.is_null() || len <= 0 || len > 256 || !(0..=65535).contains(&port) {
        return Err(INVALID_VALUE);
    }
    let host_bytes = core::slice::from_raw_parts(host, len as usize);
    if host_bytes.contains(&0) {
        return Err(INVALID_VALUE);
    }
    let text = core::str::from_utf8(host_bytes).map_err(|_| INVALID_VALUE)?;
    let text = text
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .unwrap_or(text);
    let mut wide = [0u16; 257];
    for (index, unit) in text.encode_utf16().enumerate() {
        wide[index] = unit;
    }
    let mut service = [0u16; 6];
    let mut p = port as u32;
    let mut index = 5;
    loop {
        index -= 1;
        service[index] = b'0' as u16 + (p % 10) as u16;
        p /= 10;
        if p == 0 {
            break;
        }
    }
    let hints = AddrInfoW {
        ai_flags: AI_NUMERICSERV,
        ai_family: 0,
        ai_socktype: SOCK_STREAM,
        ai_protocol: IPPROTO_TCP,
        ai_addrlen: 0,
        ai_canonname: null_mut(),
        ai_addr: null_mut(),
        ai_next: null_mut(),
    };
    let mut resolved = null_mut();
    let error = GetAddrInfoW(
        wide.as_ptr(),
        service.as_ptr().add(index),
        &hints,
        &mut resolved,
    );
    if error != 0 || resolved.is_null() {
        return Err(os_error(if error == 0 {
            WSAHOST_NOT_FOUND
        } else {
            error
        }));
    }
    Ok(resolved)
}

unsafe fn establish(sock: Socket, address: &AddrInfoW) -> Result<(), i32> {
    make_nonblocking(sock)?;
    if connect(sock, address.ai_addr, address.ai_addrlen as i32) == 0 {
        return Ok(());
    }
    let error = WSAGetLastError();
    if error != WSAEWOULDBLOCK {
        return Err(os_error(error));
    }
    ready(sock, POLLWRNORM, CONNECT_MS).map_err(|code| {
        if code == RETRY {
            os_error(WSAETIMEDOUT)
        } else {
            code
        }
    })?;
    let mut pending = 0i32;
    let mut bytes = size_of::<i32>() as i32;
    if getsockopt(
        sock,
        SOL_SOCKET,
        SO_ERROR,
        addr_of_mut!(pending).cast(),
        &mut bytes,
    ) != 0
    {
        Err(last_error())
    } else if pending != 0 {
        Err(os_error(pending))
    } else {
        Ok(())
    }
}

/// Charge network bytes against the active per-transfer budget (if any) or the
/// frozen 1 MiB per-run net budget. Matches AV/A2R/A2PY conservative request-
/// length billing (D-1147-02).
unsafe fn charge_net_budget(len: i32) -> Result<(), i32> {
    if !(0..=MAX_CALL_BYTES).contains(&len) {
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
    if NET_BYTES > MAX_RUN_BYTES - len {
        return Err(BUDGET);
    }
    NET_BYTES += len;
    Ok(())
}

unsafe fn region_buffer(handle: i32, off: i32, len: i32) -> Result<*mut u8, i32> {
    let slot = record(handle, KIND_MEM)?;
    if off < 0 || len < 0 || (off as u64) + (len as u64) > (*slot).logical_len {
        return Err(INVALID_BOUNDS);
    }
    Ok(((*slot).address as *mut u8).add(off as usize))
}

unsafe fn write_bytes(sock: Socket, buf: *const u8, len: i32) -> i32 {
    if len == 0 {
        return 0;
    }
    let deadline = mono_ms_now().saturating_add(WRITE_MS as i64);
    let mut total = 0;
    while total < len {
        let sent = send(sock, buf.add(total as usize), len - total, 0);
        if sent > 0 {
            total += sent;
            continue;
        }
        let code = if sent == 0 {
            WSAECONNRESET
        } else {
            WSAGetLastError()
        };
        if code != WSAEWOULDBLOCK {
            os_error(code);
            break;
        }
        let left = deadline - mono_ms_now();
        if left <= 0 || ready(sock, POLLWRNORM, left.min(i32::MAX as i64) as i32).is_err() {
            os_error(WSAETIMEDOUT);
            break;
        }
    }
    if total == 0 {
        OS_FAILED
    } else {
        total
    }
}

unsafe fn read_bytes(sock: Socket, buf: *mut u8, len: i32) -> i32 {
    if len == 0 {
        return 0;
    }
    if let Err(code) = ready(sock, POLLRDNORM, READ_MS) {
        return code;
    }
    let received = recv(sock, buf, len, 0);
    if received < 0 {
        let code = WSAGetLastError();
        return if code == WSAEWOULDBLOCK {
            RETRY
        } else {
            os_error(code)
        };
    }
    received
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_connect(host: *const u8, len: i32, port: i32) -> i32 {
    if STREAMS >= MAX_SOCKETS {
        return BUDGET;
    }
    if let Err(code) = start_winsock() {
        return code;
    }
    let address = match resolve_address(host, len, port) {
        Ok(address) => address,
        Err(code) => return code,
    };
    let sock = socket((*address).ai_family, SOCK_STREAM, IPPROTO_TCP);
    let result = if sock == INVALID_SOCKET {
        last_error()
    } else {
        match establish(sock, &*address) {
            Ok(()) => own_socket(sock),
            Err(code) => {
                closesocket(sock);
                code
            }
        }
    };
    FreeAddrInfoW(address);
    result
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_write_some(
    handle: i32,
    buf: *const u8,
    len: i32,
) -> i32 {
    let sock = match record(handle, KIND_SOCKET) {
        Ok(slot) => (*slot).address,
        Err(code) => return code,
    };
    if buf.is_null() && len != 0 {
        return INVALID_BOUNDS;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    write_bytes(sock, buf, len)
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
    let sock = match record(handle, KIND_SOCKET) {
        Ok(slot) => (*slot).address,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    read_bytes(sock, buf, len)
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
    let sock = match record(handle, KIND_SOCKET) {
        Ok(slot) => (*slot).address,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    write_bytes(sock, buf, len)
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
    let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let sock = match record(handle, KIND_SOCKET) {
        Ok(slot) => (*slot).address,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if len == 0 {
        return 0;
    }
    if mono_ms_now() >= deadline_ms {
        return TIMEOUT;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    loop {
        let received = recv(sock, buf, len, 0);
        if received >= 0 {
            return received;
        }
        let code = WSAGetLastError();
        if code != WSAEWOULDBLOCK {
            return os_error(code);
        }
        let left = deadline_ms - mono_ms_now();
        if left <= 0 {
            return TIMEOUT;
        }
        let step = left.min(25) as i32;
        match ready(sock, POLLRDNORM, step) {
            Ok(()) | Err(RETRY) => {
                if mono_ms_now() >= deadline_ms {
                    let last = recv(sock, buf, len, 0);
                    if last >= 0 {
                        return last;
                    }
                    let c2 = WSAGetLastError();
                    return if c2 == WSAEWOULDBLOCK {
                        TIMEOUT
                    } else {
                        os_error(c2)
                    };
                }
            }
            Err(err) => return err,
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
    let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let sock = match record(handle, KIND_SOCKET) {
        Ok(slot) => (*slot).address,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if len == 0 {
        return 0;
    }
    if mono_ms_now() >= deadline_ms {
        return TIMEOUT;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    let mut total = 0;
    while total < len {
        let sent = send(sock, buf.add(total as usize), len - total, 0);
        if sent > 0 {
            total += sent;
            continue;
        }
        let code = if sent == 0 {
            WSAECONNRESET
        } else {
            WSAGetLastError()
        };
        if code != WSAEWOULDBLOCK {
            return if total > 0 { total } else { os_error(code) };
        }
        let left = deadline_ms - mono_ms_now();
        if left <= 0 {
            return if total > 0 { total } else { TIMEOUT };
        }
        let step = left.min(25) as i32;
        match ready(sock, POLLWRNORM, step) {
            Ok(()) | Err(RETRY) => {}
            Err(err) => return if total > 0 { total } else { err },
        }
    }
    total
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_close(handle: i32) -> i32 {
    let slot = match record(handle, KIND_SOCKET) {
        Ok(slot) => slot,
        Err(code) => return code,
    };
    if closesocket((*slot).address) != 0 {
        return last_error();
    }
    STREAMS = STREAMS.saturating_sub(1);
    (*slot).released = 1;
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_drain() -> i32 {
    let header = mn_pio_state_address();
    let records = header.add(1).cast::<PioRecord>();
    let mut residue = 0;
    for index in 0..(*header).initialized_slots.max(0) as usize {
        let slot = &mut *records.add(index);
        if slot.released == 0 && slot.kind == KIND_SOCKET {
            let _ = closesocket(slot.address);
            slot.released = 1;
            residue = 1;
        } else if slot.released == 0 && slot.kind == KIND_TLS_SOCKET {
            if let Some(fns) = TLS_FNS {
                let _ = (fns.close)(slot.address as i32);
            }
            slot.released = 1;
            residue = 1;
        }
    }
    if WINSOCK_STARTED {
        if WSACleanup() != 0 {
            residue = 1;
        }
        WINSOCK_STARTED = false;
    }
    let _ = null::<u8>();
    residue
}

#[derive(Clone, Copy)]
struct NativeTlsFns {
    connect: unsafe extern "C" fn(*const u8, usize, u16, *const u8, usize, i32) -> i32,
    write: unsafe extern "C" fn(i32, *const u8, usize, i32) -> i32,
    read: unsafe extern "C" fn(i32, *mut u8, usize, i32) -> i32,
    cancel: extern "C" fn(i32) -> i32,
    close: extern "C" fn(i32) -> i32,
}

static mut TLS_INIT_DONE: bool = false;
static mut TLS_FNS: Option<NativeTlsFns> = None;
static mut TLS_INIT_ERR: i32 = -99;

unsafe fn resolve_tls_provider() -> Result<NativeTlsFns, i32> {
    if TLS_INIT_DONE {
        return match TLS_FNS {
            Some(f) => Ok(f),
            None => Err(TLS_INIT_ERR),
        };
    }
    TLS_INIT_DONE = true;
    // UTF-16 "AUTO_ACE_TLS_PROVIDER\0"
    const VAR_NAME: [u16; 22] = [
        b'A' as u16, b'U' as u16, b'T' as u16, b'O' as u16, b'_' as u16,
        b'A' as u16, b'C' as u16, b'E' as u16, b'_' as u16,
        b'T' as u16, b'L' as u16, b'S' as u16, b'_' as u16,
        b'P' as u16, b'R' as u16, b'O' as u16, b'V' as u16, b'I' as u16, b'D' as u16, b'E' as u16, b'R' as u16,
        0,
    ];
    let mut path_w16 = [0u16; 520];
    let n = GetEnvironmentVariableW(VAR_NAME.as_ptr(), path_w16.as_mut_ptr(), path_w16.len() as u32);
    if n == 0 || n as usize >= path_w16.len() {
        TLS_INIT_ERR = -99;
        return Err(-99);
    }
    let h = LoadLibraryW(path_w16.as_ptr());
    if h == 0 {
        TLS_INIT_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    let p_conn = GetProcAddress(h, b"ace_tls_connect\0".as_ptr());
    let p_write = GetProcAddress(h, b"ace_tls_write\0".as_ptr());
    let p_read = GetProcAddress(h, b"ace_tls_read\0".as_ptr());
    let p_cancel = GetProcAddress(h, b"ace_tls_cancel\0".as_ptr());
    let p_close = GetProcAddress(h, b"ace_tls_close\0".as_ptr());
    if p_conn.is_null()
        || p_write.is_null()
        || p_read.is_null()
        || p_cancel.is_null()
        || p_close.is_null()
    {
        TLS_INIT_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    let fns = NativeTlsFns {
        connect: core::mem::transmute(p_conn),
        write: core::mem::transmute(p_write),
        read: core::mem::transmute(p_read),
        cancel: core::mem::transmute(p_cancel),
        close: core::mem::transmute(p_close),
    };
    TLS_FNS = Some(fns);
    Ok(fns)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_connect(
    host: *const u8,
    host_len: i32,
    port: i32,
    trust: *const u8,
    trust_len: i32,
    dlo: i32,
    dhi: i32,
) -> i32 {
    let deadline_ms = combine_deadline_ms(dlo, dhi);
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if host.is_null() || host_len <= 0 || host_len > 256 || trust.is_null() || trust_len <= 0 || port <= 0 || port > 65535 {
        return -1;
    }
    let fns = match resolve_tls_provider() {
        Ok(f) => f,
        Err(code) => return code,
    };
    let rem = deadline_ms - mono_ms_now();
    if rem <= 0 {
        return TIMEOUT;
    }
    let rem_i32 = if rem > i32::MAX as i64 { i32::MAX } else { rem as i32 };
    let sid = (fns.connect)(
        host,
        host_len as usize,
        port as u16,
        trust,
        trust_len as usize,
        rem_i32,
    );
    if sid <= 0 {
        return sid;
    }
    let handle = mn_pio_local_alloc_slot(KIND_TLS_SOCKET, sid as usize, 0, 0, 0);
    if handle < 0 {
        let _ = (fns.close)(sid);
        return handle;
    }
    handle
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_write_region_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    dlo: i32,
    dhi: i32,
) -> i32 {
    let deadline_ms = combine_deadline_ms(dlo, dhi);
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let sid = match record(handle, KIND_TLS_SOCKET) {
        Ok(slot) => (*slot).address as i32,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if len == 0 {
        return 0;
    }
    let rem = deadline_ms - mono_ms_now();
    if rem <= 0 {
        return TIMEOUT;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    let fns = match resolve_tls_provider() {
        Ok(f) => f,
        Err(code) => return code,
    };
    let rem_i32 = if rem > i32::MAX as i64 { i32::MAX } else { rem as i32 };
    (fns.write)(sid, buf, len as usize, rem_i32)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_read_into_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    dlo: i32,
    dhi: i32,
) -> i32 {
    let deadline_ms = combine_deadline_ms(dlo, dhi);
    if deadline_ms < 0 {
        return INVALID_VALUE;
    }
    if off < 0 || len < 0 {
        return INVALID_BOUNDS;
    }
    let sid = match record(handle, KIND_TLS_SOCKET) {
        Ok(slot) => (*slot).address as i32,
        Err(code) => return code,
    };
    let buf = match region_buffer(region, off, len) {
        Ok(ptr) => ptr,
        Err(code) => return code,
    };
    if len == 0 {
        return 0;
    }
    let rem = deadline_ms - mono_ms_now();
    if rem <= 0 {
        return TIMEOUT;
    }
    if let Err(code) = charge_net_budget(len) {
        return code;
    }
    let fns = match resolve_tls_provider() {
        Ok(f) => f,
        Err(code) => return code,
    };
    let rem_i32 = if rem > i32::MAX as i64 { i32::MAX } else { rem as i32 };
    (fns.read)(sid, buf, len as usize, rem_i32)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_cancel(handle: i32) -> i32 {
    let sid = match record(handle, KIND_TLS_SOCKET) {
        Ok(slot) => (*slot).address as i32,
        Err(code) => return code,
    };
    let fns = match resolve_tls_provider() {
        Ok(f) => f,
        Err(code) => return code,
    };
    (fns.cancel)(sid)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_close(handle: i32) -> i32 {
    let slot = match record(handle, KIND_TLS_SOCKET) {
        Ok(slot) => slot,
        Err(code) => return code,
    };
    let sid = (*slot).address as i32;
    (*slot).released = 1;
    let fns = match resolve_tls_provider() {
        Ok(f) => f,
        Err(code) => return code,
    };
    (fns.close)(sid)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tcp_listener_close(_lid: i32) -> i32 {
    -10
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
    let mslot = match record(region, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let need = (count as u64) * 12;
    if need > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    if count == 0 {
        return 0;
    }
    if let Err(e) = start_winsock() {
        return e;
    }
    let base = (*mslot).address as *mut u8;
    let mut fds = [WsaPollFd { fd: 0, events: 0, revents: 0 }; 64];
    for i in 0..(count as usize) {
        let off = i * 12;
        let h = core::ptr::read_unaligned(base.add(off) as *const i32);
        let ev = core::ptr::read_unaligned(base.add(off + 4) as *const i32);
        let sslot = match record(h, KIND_SOCKET) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let mut wev: i16 = 0;
        if (ev & 1) != 0 {
            wev |= 0x0100;
        }
        if (ev & 2) != 0 {
            wev |= 0x0010;
        }
        fds[i] = WsaPollFd {
            fd: (*sslot).address,
            events: wev,
            revents: 0,
        };
    }
    let rc = WSAPoll(fds.as_mut_ptr(), count as u32, timeout_ms);
    if rc < 0 {
        return last_error();
    }
    let mut ready = 0i32;
    for i in 0..(count as usize) {
        let r = fds[i].revents;
        let mut out = 0i32;
        if (r & 0x0100) != 0 {
            out |= 1;
        }
        if (r & 0x0010) != 0 {
            out |= 2;
        }
        if (r & 0x0001) != 0 {
            out |= 4;
        }
        if (r & (0x0002 | 0x0004)) != 0 {
            out |= 8;
        }
        core::ptr::write_unaligned(base.add(i * 12 + 8) as *mut i32, out);
        if out != 0 {
            ready += 1;
        }
    }
    ready
}
