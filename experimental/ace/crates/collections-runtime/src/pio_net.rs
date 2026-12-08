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
    fn GetModuleFileNameW(hmodule: isize, lp_filename: *mut u16, n_size: u32) -> u32;
    fn LoadLibraryW(lpLibFileName: *const u16) -> isize;
    fn GetProcAddress(hModule: isize, lpProcName: *const u8) -> *const core::ffi::c_void;
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        max_instances: u32,
        out_buf: u32,
        in_buf: u32,
        default_timeout: u32,
        sa: *mut u8,
    ) -> isize;
    fn ConnectNamedPipe(h: isize, overlapped: *mut u8) -> i32;
    fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
    fn SetNamedPipeHandleState(
        h: isize,
        mode: *const u32,
        max_coll: *const u32,
        timeout: *const u32,
    ) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sec: *mut u8,
        disp: u32,
        attrs: u32,
        template: isize,
    ) -> isize;
    fn ReadFile(h: isize, buf: *mut u8, len: u32, read: *mut u32, over: *mut u8) -> i32;
    fn WriteFile(h: isize, buf: *const u8, len: u32, written: *mut u32, over: *mut u8) -> i32;
    fn PeekNamedPipe(
        h: isize,
        buf: *mut u8,
        buf_len: u32,
        read: *mut u32,
        avail: *mut u32,
        left: *mut u32,
    ) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn GetLastError() -> u32;
    fn SleepEx(ms: u32, alertable: i32) -> u32;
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
    fn bind(s: Socket, name: *const u8, namelen: i32) -> i32;
    fn sendto(
        s: Socket,
        buf: *const u8,
        len: i32,
        flags: i32,
        to: *const u8,
        tolen: i32,
    ) -> i32;
    fn recvfrom(
        s: Socket,
        buf: *mut u8,
        len: i32,
        flags: i32,
        from: *mut u8,
        fromlen: *mut i32,
    ) -> i32;
    fn getsockname(s: Socket, name: *mut u8, namelen: *mut i32) -> i32;
    fn setsockopt(s: Socket, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
    fn shutdown(s: Socket, how: i32) -> i32;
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

static mut TLS_MOD_DONE: bool = false;
static mut TLS_MOD_HANDLE: isize = 0;
static mut TLS_MOD_ERR: i32 = -99;

static mut TLS_INIT_DONE: bool = false;
static mut TLS_FNS: Option<NativeTlsFns> = None;
static mut TLS_INIT_ERR: i32 = -99;

unsafe fn join_w16(dir: &[u16], suffix: &[u16], out: &mut [u16]) -> bool {
    if dir.len() + 1 + suffix.len() + 1 > out.len() {
        return false;
    }
    let mut pos = 0usize;
    for &u in dir {
        out[pos] = u;
        pos += 1;
    }
    if pos > 0 && out[pos - 1] != b'\\' as u16 && out[pos - 1] != b'/' as u16 {
        out[pos] = b'\\' as u16;
        pos += 1;
    }
    for &u in suffix {
        out[pos] = u;
        pos += 1;
    }
    out[pos] = 0;
    true
}

unsafe fn resolve_tls_dll_handle() -> Result<isize, i32> {
    if TLS_MOD_DONE {
        return if TLS_MOD_HANDLE != 0 {
            Ok(TLS_MOD_HANDLE)
        } else {
            Err(TLS_MOD_ERR)
        };
    }
    TLS_MOD_DONE = true;

    const DLL_W16: [u16; 27] = [
        b'a' as u16, b'c' as u16, b'e' as u16, b'_' as u16,
        b't' as u16, b'l' as u16, b's' as u16, b'_' as u16,
        b's' as u16, b't' as u16, b'r' as u16, b'e' as u16, b'a' as u16, b'm' as u16, b'_' as u16,
        b'p' as u16, b'r' as u16, b'o' as u16, b'v' as u16, b'i' as u16, b'd' as u16, b'e' as u16, b'r' as u16,
        b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16,
    ];

    // Reuse the path buffers across search tiers to keep the Debug stack
    // frame below the Windows stack-probe threshold in this CRT-free runtime.
    let mut path = [0u16; 520];
    let mut candidate = [0u16; 640];

    // Tier 1: App sibling (<exe_dir>\ace_tls_stream_provider.dll)
    let exe_len = GetModuleFileNameW(0, path.as_mut_ptr(), path.len() as u32) as usize;
    if exe_len > 0 && exe_len < path.len() {
        let mut sep = None;
        for i in (0..exe_len).rev() {
            if path[i] == b'\\' as u16 || path[i] == b'/' as u16 {
                sep = Some(i);
                break;
            }
        }
        if let Some(idx) = sep {
            if join_w16(&path[..idx], &DLL_W16, &mut candidate[..600]) {
                let h = LoadLibraryW(candidate.as_ptr());
                if h != 0 {
                    TLS_MOD_HANDLE = h;
                    return Ok(h);
                }
            }
        }
    }

    // Tier 2: AUTO_STDLIB_NATIVE_DIR (fail-closed when set)
    const OVERRIDE_VAR: [u16; 23] = [
        b'A' as u16, b'U' as u16, b'T' as u16, b'O' as u16, b'_' as u16,
        b'S' as u16, b'T' as u16, b'D' as u16, b'L' as u16, b'I' as u16, b'B' as u16, b'_' as u16,
        b'N' as u16, b'A' as u16, b'T' as u16, b'I' as u16, b'V' as u16, b'E' as u16, b'_' as u16,
        b'D' as u16, b'I' as u16, b'R' as u16, 0,
    ];
    let ov_n =
        GetEnvironmentVariableW(OVERRIDE_VAR.as_ptr(), path.as_mut_ptr(), path.len() as u32) as usize;
    if ov_n > 0 && ov_n < path.len() {
        if join_w16(&path[..ov_n], &DLL_W16, &mut candidate) {
            let h = LoadLibraryW(candidate.as_ptr());
            if h != 0 {
                TLS_MOD_HANDLE = h;
                return Ok(h);
            }
        }
        const NESTED_PREFIX: [u16; 37] = [
            b's' as u16, b't' as u16, b'd' as u16, b'l' as u16, b'i' as u16, b'b' as u16, b'-' as u16,
            b'n' as u16, b'a' as u16, b't' as u16, b'i' as u16, b'v' as u16, b'e' as u16, b'\\' as u16,
            b'x' as u16, b'8' as u16, b'6' as u16, b'_' as u16, b'6' as u16, b'4' as u16, b'-' as u16,
            b'p' as u16, b'c' as u16, b'-' as u16, b'w' as u16, b'i' as u16, b'n' as u16, b'd' as u16,
            b'o' as u16, b'w' as u16, b's' as u16, b'-' as u16, b'm' as u16, b's' as u16, b'v' as u16,
            b'c' as u16, b'\\' as u16,
        ];
        let mut nested_suffix = [0u16; 64];
        nested_suffix[..37].copy_from_slice(&NESTED_PREFIX);
        nested_suffix[37..64].copy_from_slice(&DLL_W16);
        if join_w16(&path[..ov_n], &nested_suffix, &mut candidate) {
            let h = LoadLibraryW(candidate.as_ptr());
            if h != 0 {
                TLS_MOD_HANDLE = h;
                return Ok(h);
            }
        }
        TLS_MOD_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }

    // Tier 3: Legacy AUTO_ACE_TLS_PROVIDER
    const VAR_NAME: [u16; 22] = [
        b'A' as u16, b'U' as u16, b'T' as u16, b'O' as u16, b'_' as u16,
        b'A' as u16, b'C' as u16, b'E' as u16, b'_' as u16,
        b'T' as u16, b'L' as u16, b'S' as u16, b'_' as u16,
        b'P' as u16, b'R' as u16, b'O' as u16, b'V' as u16, b'I' as u16, b'D' as u16, b'E' as u16, b'R' as u16,
        0,
    ];
    let n = GetEnvironmentVariableW(VAR_NAME.as_ptr(), path.as_mut_ptr(), path.len() as u32);
    if n == 0 || n as usize >= path.len() {
        TLS_MOD_ERR = -99;
        return Err(-99);
    }
    let h = LoadLibraryW(path.as_ptr());
    if h == 0 {
        TLS_MOD_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    TLS_MOD_HANDLE = h;
    Ok(h)
}

unsafe fn resolve_tls_provider() -> Result<NativeTlsFns, i32> {
    if TLS_INIT_DONE {
        return match TLS_FNS {
            Some(f) => Ok(f),
            None => Err(TLS_INIT_ERR),
        };
    }
    TLS_INIT_DONE = true;
    let h = match resolve_tls_dll_handle() {
        Ok(h) => h,
        Err(e) => {
            TLS_INIT_ERR = e;
            return Err(e);
        }
    };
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

// ---------------------------------------------------------------------------
// PLAN-1242: UDP, Named Pipe IPC, DNS, socket options & TLS server (Win32)
// ---------------------------------------------------------------------------

const KIND_UDP: i32 = 8;
const KIND_IPC: i32 = 9;
const SOCK_DGRAM: i32 = 2;
const IPPROTO_UDP: i32 = 17;

unsafe fn parse_ipv4_bytes(s: &[u8]) -> Option<[u8; 4]> {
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

unsafe fn parse_ipv6_bytes(s: &[u8]) -> Option<[u8; 16]> {
    let mut out = [0u8; 16];
    if s == b"::1" {
        out[15] = 1;
        return Some(out);
    }
    if s == b"::" {
        return Some(out);
    }
    let mut dc: Option<usize> = None;
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i] == b':' && s[i + 1] == b':' {
            if dc.is_some() {
                return None;
            }
            dc = Some(i);
            i += 2;
            continue;
        }
        i += 1;
    }
    let parse_side = |part: &[u8], buf: &mut [u16; 8]| -> Option<usize> {
        if part.is_empty() {
            return Some(0);
        }
        let mut cnt = 0usize;
        let mut start = 0usize;
        for idx in 0..=part.len() {
            if idx == part.len() || part[idx] == b':' {
                let seg = &part[start..idx];
                if seg.is_empty() || seg.len() > 4 || cnt >= 8 {
                    return None;
                }
                let mut v = 0u16;
                for &c in seg {
                    let d = match c {
                        b'0'..=b'9' => (c - b'0') as u16,
                        b'a'..=b'f' => (c - b'a' + 10) as u16,
                        b'A'..=b'F' => (c - b'A' + 10) as u16,
                        _ => return None,
                    };
                    v = v * 16 + d;
                }
                buf[cnt] = v;
                cnt += 1;
                start = idx + 1;
            }
        }
        Some(cnt)
    };
    let mut groups = [0u16; 8];
    if let Some(p) = dc {
        let mut left = [0u16; 8];
        let mut right = [0u16; 8];
        let lc = parse_side(&s[..p], &mut left)?;
        let rc = parse_side(&s[p + 2..], &mut right)?;
        if lc + rc >= 8 {
            return None;
        }
        for k in 0..lc {
            groups[k] = left[k];
        }
        for k in 0..rc {
            groups[8 - rc + k] = right[k];
        }
    } else {
        let c = parse_side(s, &mut groups)?;
        if c != 8 {
            return None;
        }
    }
    for k in 0..8 {
        out[k * 2] = (groups[k] >> 8) as u8;
        out[k * 2 + 1] = (groups[k] & 0xFF) as u8;
    }
    Some(out)
}

unsafe fn encode_sockaddr(addr: &[u8], port: u16, out: &mut [u8; 28]) -> Option<i32> {
    out.fill(0);
    if let Some(v4) = parse_ipv4_bytes(addr) {
        out[0..2].copy_from_slice(&(2u16).to_le_bytes()); // AF_INET
        out[2..4].copy_from_slice(&port.to_be_bytes());
        out[4..8].copy_from_slice(&v4);
        return Some(16);
    }
    if let Some(v6) = parse_ipv6_bytes(addr) {
        out[0..2].copy_from_slice(&(23u16).to_le_bytes()); // AF_INET6 on Windows
        out[2..4].copy_from_slice(&port.to_be_bytes());
        out[8..24].copy_from_slice(&v6);
        return Some(28);
    }
    None
}

unsafe fn parse_peer_addr(peer: &[u8], out: &mut [u8; 28]) -> Option<i32> {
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
    encode_sockaddr(host, port as u16, out)
}

unsafe fn fmt_u16_dec(mut v: u16, buf: &mut [u8], pos: &mut usize) {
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

unsafe fn fmt_hex_u16(v: u16, buf: &mut [u8], pos: &mut usize) {
    let hex = b"0123456789abcdef";
    let mut started = false;
    for shift in [12, 8, 4, 0] {
        let nib = ((v >> shift) & 0xF) as usize;
        if nib != 0 || started || shift == 0 {
            started = true;
            buf[*pos] = hex[nib];
            *pos += 1;
        }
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
    if let Err(e) = start_winsock() {
        return e;
    }
    let addr = core::slice::from_raw_parts(addr_ptr, addr_len as usize);
    let mut sa = [0u8; 28];
    let Some(sa_len) = encode_sockaddr(addr, port as u16, &mut sa) else {
        return INVALID_VALUE;
    };
    let af = if sa_len == 28 { 23 } else { 2 };
    let sock = socket(af, SOCK_DGRAM, IPPROTO_UDP);
    if sock == INVALID_SOCKET {
        return last_error();
    }
    if bind(sock, sa.as_ptr(), sa_len) != 0 {
        let err = last_error();
        closesocket(sock);
        return err;
    }
    let _ = make_nonblocking(sock);
    let h = mn_pio_local_alloc_slot(KIND_UDP, sock, 0, 0, af);
    if h < 0 {
        closesocket(sock);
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
    let uslot = match record(uh, KIND_UDP) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let mslot = match record(reg, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let peer = core::slice::from_raw_parts(peer_ptr, peer_len as usize);
    let mut sa = [0u8; 28];
    let Some(sa_len) = parse_peer_addr(peer, &mut sa) else {
        return INVALID_VALUE;
    };
    let n = sendto(
        (*uslot).address,
        (*mslot).address as *const u8,
        len,
        0,
        sa.as_ptr(),
        sa_len,
    );
    if n < 0 {
        let e = WSAGetLastError();
        if e == WSAEWOULDBLOCK {
            return RETRY;
        }
        return os_error(e);
    }
    n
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
    let uslot = match record(uh, KIND_UDP) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let mslot = match record(reg, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (3 + 48 + max_len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let sock = (*uslot).address;
    let mut pfd = WsaPollFd {
        fd: sock,
        events: POLLRDNORM,
        revents: 0,
    };
    let wait = if timeout_ms < 0 { -1 } else { timeout_ms };
    let pr = WSAPoll(&mut pfd, 1, wait);
    if pr == 0 {
        return TIMEOUT;
    }
    if pr < 0 {
        return last_error();
    }
    let base = (*mslot).address as *mut u8;
    let mut sa = [0u8; 28];
    let mut sa_len = 28i32;
    let n = recvfrom(
        sock,
        base.add(3 + 48),
        max_len,
        0,
        sa.as_mut_ptr(),
        &mut sa_len,
    );
    if n < 0 {
        let e = WSAGetLastError();
        if e == WSAEWOULDBLOCK {
            return TIMEOUT;
        }
        return os_error(e);
    }
    let af = u16::from_le_bytes([sa[0], sa[1]]);
    let port = u16::from_be_bytes([sa[2], sa[3]]);
    let mut peer_buf = [0u8; 48];
    let mut plen = 0usize;
    if af == 2 {
        for i in 0..4 {
            if i > 0 {
                peer_buf[plen] = b'.';
                plen += 1;
            }
            fmt_u16_dec(sa[4 + i] as u16, &mut peer_buf, &mut plen);
        }
    } else if af == 23 {
        let is_lo = sa[8..23].iter().all(|&b| b == 0) && sa[23] == 1;
        if is_lo {
            peer_buf[0..3].copy_from_slice(b"::1");
            plen = 3;
        } else {
            for g in 0..8 {
                if g > 0 {
                    peer_buf[plen] = b':';
                    plen += 1;
                }
                let w = u16::from_be_bytes([sa[8 + g * 2], sa[9 + g * 2]]);
                fmt_hex_u16(w, &mut peer_buf, &mut plen);
            }
        }
    }
    if 3 + plen + (n as usize) > (*mslot).logical_len as usize {
        return INVALID_BOUNDS;
    }
    *base = (port & 0xFF) as u8;
    *base.add(1) = (port >> 8) as u8;
    *base.add(2) = plen as u8;
    core::ptr::copy_nonoverlapping(peer_buf.as_ptr(), base.add(3), plen);
    core::ptr::copy(base.add(3 + 48), base.add(3 + plen), n as usize);
    n
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_udp_ctrl(uh: i32, op: i32, val: i32) -> i32 {
    let uslot = match record(uh, KIND_UDP) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let sock = (*uslot).address;
    match op {
        0 => {
            let mut sa = [0u8; 28];
            let mut sl = 28i32;
            if getsockname(sock, sa.as_mut_ptr(), &mut sl) != 0 {
                return last_error();
            }
            u16::from_be_bytes([sa[2], sa[3]]) as i32
        }
        1 => {
            (*uslot).released = 1;
            closesocket(sock);
            0
        }
        2 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            if setsockopt(sock, SOL_SOCKET, 0x0004, &v as *const i32 as *const u8, 4) != 0 {
                return last_error();
            }
            0
        }
        3 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            if setsockopt(sock, SOL_SOCKET, 0x0020, &v as *const i32 as *const u8, 4) != 0 {
                return last_error();
            }
            0
        }
        _ => INVALID_VALUE,
    }
}

unsafe fn build_pipe_w16(name: &[u8], out: &mut [u16; 260]) -> usize {
    let prefix = b"\\\\.\\pipe\\";
    let mut n = 0usize;
    if !name.starts_with(prefix) {
        for &b in prefix {
            out[n] = b as u16;
            n += 1;
        }
    }
    for &b in name {
        if n + 1 >= out.len() {
            break;
        }
        out[n] = b as u16;
        n += 1;
    }
    out[n] = 0;
    n
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_ipc_open(
    mode: i32,
    name_ptr: *const u8,
    name_len: i32,
    timeout_ms: i32,
    _flags: i32,
) -> i32 {
    if name_ptr.is_null() || name_len <= 0 {
        return INVALID_VALUE;
    }
    let name = core::slice::from_raw_parts(name_ptr, name_len as usize);
    let mut w16 = [0u16; 260];
    let _ = build_pipe_w16(name, &mut w16);
    if mode == 0 {
        let h = CreateNamedPipeW(
            w16.as_ptr(),
            0x0000_0003,
            0x0000_0001,
            4,
            4096,
            4096,
            1000,
            null_mut(),
        );
        if h == -1 || h == 0 {
            return os_error(GetLastError() as i32);
        }
        let ih = mn_pio_local_alloc_slot(KIND_IPC, h as usize, 0, 0, 1);
        if ih < 0 {
            CloseHandle(h);
        }
        ih
    } else if mode == 1 {
        let wait = if timeout_ms <= 0 { 1000 } else { timeout_ms as u32 };
        let _ = WaitNamedPipeW(w16.as_ptr(), wait);
        let h = CreateFileW(w16.as_ptr(), 0xC000_0000, 0, null_mut(), 3, 0x0000_0080, 0);
        if h == -1 || h == 0 {
            return os_error(GetLastError() as i32);
        }
        let ih = mn_pio_local_alloc_slot(KIND_IPC, h as usize, 0, 0, 0);
        if ih < 0 {
            CloseHandle(h);
        }
        ih
    } else {
        INVALID_VALUE
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_ipc_accept(lh: i32, timeout_ms: i32) -> i32 {
    let islot = match record(lh, KIND_IPC) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let h = (*islot).address as isize;
    let start = mono_ms_now();
    loop {
        let ok = ConnectNamedPipe(h, null_mut());
        let err = GetLastError();
        if ok != 0 || err == 535 {
            let wait_mode: u32 = 0;
            SetNamedPipeHandleState(h, &wait_mode, null(), null());
            return lh;
        }
        if err == 536 {
            if timeout_ms == 0 || (timeout_ms > 0 && mono_ms_now() - start >= timeout_ms as i64) {
                return TIMEOUT;
            }
            SleepEx(2, 0);
            continue;
        }
        return os_error(err as i32);
    }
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
    let islot = match record(ih, KIND_IPC) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let h = (*islot).address as isize;
    if op == 2 {
        (*islot).released = 1;
        CloseHandle(h);
        return 0;
    }
    if off < 0 || len < 0 || len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let mslot = match record(reg, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (off as u64).saturating_add(len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    if op == 0 {
        let start = mono_ms_now();
        loop {
            let mut avail: u32 = 0;
            if PeekNamedPipe(h, null_mut(), 0, null_mut(), &mut avail, null_mut()) == 0 {
                let e = GetLastError();
                if e == 109 {
                    return 0;
                }
                return os_error(e as i32);
            }
            if avail > 0 {
                break;
            }
            if timeout_ms == 0 || (timeout_ms > 0 && mono_ms_now() - start >= timeout_ms as i64) {
                return TIMEOUT;
            }
            SleepEx(2, 0);
        }
        let mut got: u32 = 0;
        if ReadFile(h, ptr, len as u32, &mut got, null_mut()) == 0 {
            let e = GetLastError();
            if e == 109 {
                return 0;
            }
            return os_error(e as i32);
        }
        got as i32
    } else if op == 1 {
        let mut wrote: u32 = 0;
        if WriteFile(h, ptr, len as u32, &mut wrote, null_mut()) == 0 {
            return os_error(GetLastError() as i32);
        }
        wrote as i32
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
    if let Err(e) = start_winsock() {
        return e;
    }
    let mslot = match record(reg, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (max_len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let host = core::slice::from_raw_parts(host_ptr, host_len as usize);
    if host.len() >= 256 {
        return INVALID_VALUE;
    }
    let mut w16 = [0u16; 256];
    for (i, &b) in host.iter().enumerate() {
        w16[i] = b as u16;
    }
    let hints = AddrInfoW {
        ai_flags: 0,
        ai_family: match family_hint {
            4 => 2,
            6 => 23,
            _ => 0,
        },
        ai_socktype: 0,
        ai_protocol: 0,
        ai_addrlen: 0,
        ai_canonname: null_mut(),
        ai_addr: null_mut(),
        ai_next: null_mut(),
    };
    let mut res: *mut AddrInfoW = null_mut();
    let rc = GetAddrInfoW(w16.as_ptr(), null(), &hints, &mut res);
    if rc != 0 || res.is_null() {
        return os_error(rc);
    }
    let dst = core::slice::from_raw_parts_mut((*mslot).address as *mut u8, max_len as usize);
    let mut pos = 0usize;
    let mut cur = res;
    while !cur.is_null() {
        let af = (*cur).ai_family;
        let sa = (*cur).ai_addr;
        if !sa.is_null() && (af == 2 || af == 23) {
            let mut line = [0u8; 48];
            let mut llen = 0usize;
            if af == 2 {
                for i in 0..4 {
                    if i > 0 {
                        line[llen] = b'.';
                        llen += 1;
                    }
                    fmt_u16_dec(*sa.add(4 + i) as u16, &mut line, &mut llen);
                }
            } else {
                let s6 = core::slice::from_raw_parts(sa.add(8), 16);
                if s6[..15].iter().all(|&b| b == 0) && s6[15] == 1 {
                    line[0..3].copy_from_slice(b"::1");
                    llen = 3;
                } else {
                    for g in 0..8 {
                        if g > 0 {
                            line[llen] = b':';
                            llen += 1;
                        }
                        let w = u16::from_be_bytes([s6[g * 2], s6[g * 2 + 1]]);
                        fmt_hex_u16(w, &mut line, &mut llen);
                    }
                }
            }
            let need = if pos > 0 { llen + 1 } else { llen };
            if pos + need <= dst.len() {
                if pos > 0 {
                    dst[pos] = b'\n';
                    pos += 1;
                }
                dst[pos..pos + llen].copy_from_slice(&line[..llen]);
                pos += llen;
            }
        }
        cur = (*cur).ai_next;
    }
    FreeAddrInfoW(res);
    pos as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_sock_opt(sh: i32, op: i32, val: i32) -> i32 {
    let sslot = match record(sh, KIND_SOCKET) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let sock = (*sslot).address;
    match op {
        0 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            if setsockopt(sock, IPPROTO_TCP, 1, &v as *const i32 as *const u8, 4) != 0 {
                return last_error();
            }
            0
        }
        1 => {
            let v: i32 = if val != 0 { 1 } else { 0 };
            if setsockopt(sock, SOL_SOCKET, 0x0004, &v as *const i32 as *const u8, 4) != 0 {
                return last_error();
            }
            0
        }
        2 => {
            let how = match val {
                0 => 0,
                1 => 1,
                _ => 2,
            };
            if shutdown(sock, how) != 0 {
                return last_error();
            }
            0
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_srv_open(
    port: i32,
    spec_ptr: *const u8,
    spec_len: i32,
    _flags: i32,
    _timeout_ms: i32,
) -> i32 {
    if spec_ptr.is_null() || spec_len <= 0 || !(0..=65535).contains(&port) {
        return INVALID_VALUE;
    }
    let h = match resolve_tls_dll_handle() {
        Ok(h) => h,
        Err(e) => return e,
    };
    let p = GetProcAddress(h, b"ace_tls_server_open\0".as_ptr());
    if p.is_null() {
        return -99;
    }
    let f: unsafe extern "C" fn(u16, *const u8, usize) -> i32 = core::mem::transmute(p);
    f(port as u16, spec_ptr, spec_len as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_net_tls_srv_io(
    h: i32,
    op: i32,
    reg: i32,
    off: i32,
    len: i32,
    timeout_ms: i32,
) -> i32 {
    let mod_h = match resolve_tls_dll_handle() {
        Ok(h) => h,
        Err(e) => return e,
    };
    let p = GetProcAddress(mod_h, b"ace_tls_server_io\0".as_ptr());
    if p.is_null() {
        return -99;
    }
    let f: unsafe extern "C" fn(i32, i32, *mut u8, usize, i32) -> i32 = core::mem::transmute(p);
    if op == 0 || op == 1 || op == 5 {
        return f(h, op, null_mut(), 0, timeout_ms);
    }
    if off < 0 || len < 0 || len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let mslot = match record(reg, KIND_MEM) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (off as u64).saturating_add(len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    f(h, op, ptr, len as usize, timeout_ms)
}
