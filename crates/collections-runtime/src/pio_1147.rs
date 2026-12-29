//! PLAN-1180 T-02/T-03/T-05: Ordinary AC implementations of the PLAN-1147/1180
//! platform I/O extensions — checked byte buffers/views (`MemBuf*`/`MemView*`),
//! per-transfer budget (`Transfer*`), and atomic same-directory publish
//! (`FilePublishW16`).
//!
//! Uses only the shared `mn-platform-shim` `.bss` ledger and public `kernel32`
//! entry points (`MoveFileExW`, `GetLastError`). Zero CRT/WinSock imports.

use core::mem::{offset_of, size_of};
use core::ptr::addr_of_mut;

pub(crate) const ERR_INVALID_HANDLE: i32 = -2;
pub(crate) const ERR_INVALID_BOUNDS: i32 = -4;
pub(crate) const ERR_BORROWED: i32 = -5;
pub(crate) const ERR_INVALID_VALUE: i32 = -7;
pub(crate) const ERR_OS_FAILED: i32 = -8;
pub(crate) const ERR_BUDGET: i32 = -9;
pub(crate) const ERR_UNSUPPORTED: i32 = -10;
pub(crate) const ERR_TIMEOUT: i32 = -11;
pub(crate) const ERR_STALE: i32 = -12;

pub(crate) const KIND_MEM: i32 = 2;
pub(crate) const KIND_FILE: i32 = 3;
pub(crate) const KIND_DIR: i32 = 4;
pub(crate) const KIND_PROC: i32 = 5;
pub(crate) const MAX_NATIVE_SLOTS: usize = 1024;
pub(crate) const MAX_PLATFORM_CALL_BYTES: i32 = 65_536;
pub(crate) const MAX_PLATFORM_RUN_BYTES: i64 = 1_048_576;
const DEFAULT_TRANSFER_LIMIT: i32 = 16 * 1024 * 1024;
pub(crate) const MAX_PATH_UNITS: usize = 32_768;

#[cfg(windows)]
const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
#[cfg(windows)]
const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;
#[cfg(windows)]
const FILE_APPEND_DATA: u32 = 0x0000_0004;
#[cfg(windows)]
const FILE_SHARE_READ_WRITE_DEL: u32 = 0x0000_0007;
#[cfg(windows)]
const OPEN_ALWAYS: u32 = 4;
#[cfg(windows)]
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
#[cfg(windows)]
const INVALID_HANDLE_VALUE: isize = -1;

#[repr(C)]
pub(crate) struct PioHeader {
    pub(crate) next_gen: i32,
    pub(crate) last_os_error: i32,
    pub(crate) page_size: i32,
    pub(crate) alloc_granularity: i32,
    pub(crate) written_total: i64,
    pub(crate) live_mapped: i64,
    pub(crate) initialized_slots: i32,
    pub(crate) bytes_written_tmp: i32,
    pub(crate) read_total: i64,
    pub(crate) last_clock_hi: i32,
    pub(crate) _pad_52: i32,
    pub(crate) run_bytes_cap: i64,
}

#[inline]
pub(crate) unsafe fn effective_run_bytes_cap(header: *const PioHeader) -> i64 {
    let cap = (*header).run_bytes_cap;
    if cap > 0 {
        cap
    } else {
        MAX_PLATFORM_RUN_BYTES
    }
}

#[repr(C)]
pub(crate) struct PioRecord {
    pub(crate) kind: i32,
    pub(crate) released: i32,
    pub(crate) generation: i32,
    pub(crate) borrow_count: i32,
    pub(crate) address: usize,
    pub(crate) logical_len: u64,
    pub(crate) mapped_len: u64,
    pub(crate) owner_fields: [u8; 56],
}

#[repr(C)]
pub(crate) struct PioXferState {
    pub(crate) active: i32,
    pub(crate) limit: i32,
    pub(crate) file_bytes: i32,
    pub(crate) net_bytes: i32,
}

const _: () = {
    assert!(size_of::<PioHeader>() == 64);
    assert!(size_of::<PioRecord>() == 96);
    assert!(offset_of!(PioRecord, address) == 16);
    assert!(offset_of!(PioRecord, logical_len) == 24);
    assert!(size_of::<PioXferState>() == 16);
};

pub(crate) type StateAddrFn = unsafe extern "system" fn() -> *mut PioHeader;
pub(crate) type XferAddrFn = unsafe extern "system" fn() -> *mut PioXferState;
pub(crate) type FindSlotFn = unsafe extern "system" fn(i32, i32) -> isize;
pub(crate) type AllocSlotFn = unsafe extern "system" fn(i32, usize, u64, u64, i32) -> i32;

static mut LEDGER_STATE: Option<StateAddrFn> = None;
static mut LEDGER_XFER: Option<XferAddrFn> = None;
static mut LEDGER_FIND: Option<FindSlotFn> = None;
static mut LEDGER_ALLOC: Option<AllocSlotFn> = None;

/// PLAN-1180: bind the 4 `mn-platform-shim` ledger hooks from the startup
/// wrapper when `platform == true`. Keeps `ace_collections_runtime.lib` free
/// of unresolved `mn_pio_*` symbols for non-platform closures/collections PEs.
#[no_mangle]
pub unsafe extern "system" fn mn_pio_bind_ledger(
    state: StateAddrFn,
    xfer: XferAddrFn,
    find: FindSlotFn,
    alloc: AllocSlotFn,
) {
    LEDGER_STATE = Some(state);
    LEDGER_XFER = Some(xfer);
    LEDGER_FIND = Some(find);
    LEDGER_ALLOC = Some(alloc);
}

#[inline]
pub(crate) unsafe fn mn_pio_state_address() -> *mut PioHeader {
    match LEDGER_STATE {
        Some(f) => f(),
        None => core::ptr::null_mut(),
    }
}

#[inline]
pub(crate) unsafe fn mn_pio_xfer_state_address() -> *mut PioXferState {
    match LEDGER_XFER {
        Some(f) => f(),
        None => core::ptr::null_mut(),
    }
}

#[inline]
pub(crate) unsafe fn mn_pio_local_find_slot(handle: i32, kind: i32) -> isize {
    match LEDGER_FIND {
        Some(f) => f(handle, kind),
        None => ERR_INVALID_HANDLE as isize,
    }
}

#[inline]
pub(crate) unsafe fn mn_pio_local_alloc_slot(
    kind: i32,
    address: usize,
    logical: u64,
    mapped: u64,
    extra: i32,
) -> i32 {
    match LEDGER_ALLOC {
        Some(f) => f(kind, address, logical, mapped, extra),
        None => ERR_OS_FAILED,
    }
}

#[cfg(windows)]
extern "system" {
    fn MoveFileExW(existing: *const u16, new_name: *const u16, flags: u32) -> i32;
    fn GetLastError() -> u32;
    fn ReadFile(
        h: isize,
        buf: *mut u8,
        len: u32,
        read: *mut u32,
        overlapped: *mut u8,
    ) -> i32;
    fn WriteFile(
        h: isize,
        buf: *const u8,
        len: u32,
        written: *mut u32,
        overlapped: *mut u8,
    ) -> i32;
    fn PeekNamedPipe(
        h: isize,
        buf: *mut u8,
        buf_len: u32,
        read: *mut u32,
        avail: *mut u32,
        left: *mut u32,
    ) -> i32;
    fn SleepEx(ms: u32, alertable: i32) -> u32;
    fn QueryPerformanceCounter(out: *mut i64) -> i32;
    fn QueryPerformanceFrequency(out: *mut i64) -> i32;
    fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, size: u32) -> u32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sec: *mut u8,
        disp: u32,
        attrs: u32,
        template: isize,
    ) -> isize;
    fn FlushFileBuffers(h: isize) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn CreatePipe(
        read_pipe: *mut isize,
        write_pipe: *mut isize,
        sa: *mut WinSecurityAttributes,
        size: u32,
    ) -> i32;
    fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32;
    fn CreateJobObjectW(sa: *mut u8, name: *const u16) -> isize;
    fn SetInformationJobObject(job: isize, class: i32, info: *mut u8, len: u32) -> i32;
    fn AssignProcessToJobObject(job: isize, proc_h: isize) -> i32;
    fn TerminateJobObject(job: isize, exit_code: u32) -> i32;
    fn CreateProcessW(
        app: *const u16,
        cmd: *mut u16,
        pa: *mut u8,
        ta: *mut u8,
        inherit: i32,
        flags: u32,
        env: *mut u8,
        cwd: *const u16,
        si: *mut WinStartupInfoW,
        pi: *mut WinProcessInformation,
    ) -> i32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn GetExitCodeProcess(h: isize, code: *mut u32) -> i32;
    fn GetStdHandle(id: i32) -> isize;
    fn GetConsoleMode(h: isize, mode: *mut u32) -> i32;
    fn SetConsoleMode(h: isize, mode: u32) -> i32;
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
    fn GetConsoleScreenBufferInfo(h: isize, info: *mut u8) -> i32;
    fn GetCurrentThreadId() -> u32;
    fn SwitchToThread() -> i32;
    fn GetSystemInfo(info: *mut WinSystemInfo);
    fn CreateThread(
        sa: *mut u8,
        stack_size: usize,
        start: unsafe extern "system" fn(*mut u8) -> u32,
        param: *mut u8,
        flags: u32,
        tid: *mut u32,
    ) -> isize;
    fn AcquireSRWLockExclusive(lock: *mut usize);
    fn ReleaseSRWLockExclusive(lock: *mut usize);
    fn SleepConditionVariableSRW(
        cv: *mut usize,
        lock: *mut usize,
        ms: u32,
        flags: u32,
    ) -> i32;
    fn WakeConditionVariable(cv: *mut usize);
    fn WakeAllConditionVariable(cv: *mut usize);
}

#[cfg(windows)]
#[repr(C)]
struct WinSystemInfo {
    dw_oem_id: u32,
    dw_page_size: u32,
    lp_min: usize,
    lp_max: usize,
    dw_active_proc_mask: usize,
    dw_number_of_processors: u32,
    dw_processor_type: u32,
    dw_alloc_granularity: u32,
    w_processor_level: u16,
    w_processor_revision: u16,
}

#[derive(Clone, Copy)]
struct BufMeta {
    generation: i32,
    buf_len: usize,
    cursor: usize,
    epoch: i32,
}

const EMPTY_BUF_META: BufMeta = BufMeta {
    generation: 0,
    buf_len: 0,
    cursor: 0,
    epoch: 0,
};

static mut BUF_META: [BufMeta; MAX_NATIVE_SLOTS] = [EMPTY_BUF_META; MAX_NATIVE_SLOTS];
static mut NEXT_BUF_EPOCH: i32 = 1;

pub(crate) static mut W16_SRC: [u16; MAX_PATH_UNITS + 1] = [0u16; MAX_PATH_UNITS + 1];
pub(crate) static mut W16_DST: [u16; MAX_PATH_UNITS + 1] = [0u16; MAX_PATH_UNITS + 1];

unsafe fn bump_buf_epoch() -> i32 {
    let e = NEXT_BUF_EPOCH;
    NEXT_BUF_EPOCH = if e >= i32::MAX - 1 { 1 } else { e + 1 };
    e
}

pub(crate) unsafe fn find_mem_slot(handle: i32) -> Result<(*mut PioRecord, usize), i32> {
    let found = mn_pio_local_find_slot(handle, KIND_MEM);
    if found <= 0 {
        return Err(found as i32);
    }
    let header = mn_pio_state_address();
    let records = header.add(1).cast::<PioRecord>() as usize;
    let ptr = found as usize;
    if ptr < records {
        return Err(ERR_INVALID_HANDLE);
    }
    let idx = (ptr - records) / size_of::<PioRecord>();
    if idx >= MAX_NATIVE_SLOTS {
        return Err(ERR_INVALID_HANDLE);
    }
    Ok((found as *mut PioRecord, idx))
}

unsafe fn meta_for(slot: *mut PioRecord, idx: usize) -> &'static mut BufMeta {
    let meta = &mut (&mut *addr_of_mut!(BUF_META))[idx];
    let gen = (*slot).generation;
    if meta.generation != gen || meta.epoch <= 0 {
        meta.generation = gen;
        meta.buf_len = 0;
        meta.cursor = 0;
        meta.epoch = bump_buf_epoch();
    }
    meta
}

unsafe fn region_at_epoch(handle: i32, epoch: i32) -> Result<(*mut PioRecord, usize), i32> {
    let (slot, idx) = find_mem_slot(handle)?;
    let meta = meta_for(slot, idx);
    if epoch <= 0 || meta.epoch != epoch {
        return Err(ERR_STALE);
    }
    Ok((slot, idx))
}

// ---- Checked byte buffer / view ops (PLAN-1147 T-03) ------------------------

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_buf_stat(handle: i32, what: i32) -> i32 {
    let (slot, idx) = match find_mem_slot(handle) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let meta = meta_for(slot, idx);
    let val = match what {
        0 => (*slot).logical_len as usize,
        1 => meta.buf_len,
        2 => meta.cursor,
        _ => return ERR_INVALID_VALUE,
    };
    i32::try_from(val).unwrap_or(ERR_INVALID_BOUNDS)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_buf_set_len(handle: i32, len: i32) -> i32 {
    let (slot, idx) = match find_mem_slot(handle) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let cap = (*slot).logical_len as usize;
    if len < 0 || (len as usize) > cap {
        return ERR_INVALID_BOUNDS;
    }
    let meta = meta_for(slot, idx);
    let new_len = len as usize;
    if new_len < meta.buf_len {
        let base = (*slot).address as *mut u8;
        core::ptr::write_bytes(base.add(new_len), 0, meta.buf_len - new_len);
    }
    meta.buf_len = new_len;
    if meta.cursor > new_len {
        meta.cursor = new_len;
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_buf_set_pos(handle: i32, pos: i32) -> i32 {
    let (slot, idx) = match find_mem_slot(handle) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let meta = meta_for(slot, idx);
    if pos < 0 || (pos as usize) > meta.buf_len {
        return ERR_INVALID_BOUNDS;
    }
    meta.cursor = pos as usize;
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_buf_epoch(handle: i32) -> i32 {
    let (slot, idx) = match find_mem_slot(handle) {
        Ok(v) => v,
        Err(e) => return e,
    };
    meta_for(slot, idx).epoch
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_buf_reset(handle: i32) -> i32 {
    let (slot, idx) = match find_mem_slot(handle) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (*slot).borrow_count > 0 {
        return ERR_BORROWED;
    }
    let cap = (*slot).logical_len as usize;
    let base = (*slot).address as *mut u8;
    core::ptr::write_bytes(base, 0, cap);
    let meta = meta_for(slot, idx);
    meta.buf_len = 0;
    meta.cursor = 0;
    meta.epoch = bump_buf_epoch();
    meta.epoch
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_view_check(
    handle: i32,
    epoch: i32,
    off: i32,
    len: i32,
) -> i32 {
    let (slot, _) = match region_at_epoch(handle, epoch) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let cap = (*slot).logical_len;
    if off < 0 || len < 0 || (off as u64) + (len as u64) > cap {
        return ERR_INVALID_BOUNDS;
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_view_read_u8(handle: i32, epoch: i32, off: i32) -> i32 {
    let (slot, _) = match region_at_epoch(handle, epoch) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if off < 0 || (off as u64) >= (*slot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    core::ptr::read(((*slot).address as *const u8).add(off as usize)) as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_mem_view_write_u8(
    handle: i32,
    epoch: i32,
    off: i32,
    byte: i32,
) -> i32 {
    if !(0..=255).contains(&byte) {
        return ERR_INVALID_VALUE;
    }
    let (slot, _) = match region_at_epoch(handle, epoch) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if off < 0 || (off as u64) >= (*slot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    core::ptr::write(((*slot).address as *mut u8).add(off as usize), byte as u8);
    0
}

// ---- Per-transfer budget (PLAN-1147 T-06) -----------------------------------

#[no_mangle]
pub unsafe extern "system" fn mn_pio_transfer_begin(limit: i32) -> i32 {
    let xfer = mn_pio_xfer_state_address();
    if (*xfer).active != 0 || limit < 0 {
        return ERR_INVALID_VALUE;
    }
    (*xfer).limit = if limit == 0 {
        DEFAULT_TRANSFER_LIMIT
    } else {
        limit
    };
    (*xfer).file_bytes = 0;
    (*xfer).net_bytes = 0;
    (*xfer).active = 1;
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_transfer_end() -> i32 {
    let xfer = mn_pio_xfer_state_address();
    if (*xfer).active == 0 {
        return ERR_INVALID_VALUE;
    }
    (*xfer).active = 0;
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_transfer_stat(which: i32) -> i32 {
    let xfer = mn_pio_xfer_state_address();
    if (*xfer).active == 0 {
        return ERR_INVALID_VALUE;
    }
    match which {
        0 => (*xfer).limit,
        1 => (*xfer).file_bytes,
        2 => (*xfer).net_bytes,
        _ => ERR_INVALID_VALUE,
    }
}

// ---- Atomic same-directory file publish (PLAN-1147 T-07) --------------------

pub(crate) unsafe fn read_w16_path(
    region: i32,
    off: i32,
    units: i32,
    out: &mut [u16; MAX_PATH_UNITS + 1],
) -> Result<usize, i32> {
    if off < 0 || units <= 0 || (units as usize) > MAX_PATH_UNITS {
        return Err(ERR_INVALID_BOUNDS);
    }
    let (slot, _) = find_mem_slot(region)?;
    let byte_len = (units as u64) * 2;
    if (off as u64) + byte_len > (*slot).logical_len {
        return Err(ERR_INVALID_BOUNDS);
    }
    let base = ((*slot).address as *const u8).add(off as usize);
    let count = units as usize;
    for i in 0..count {
        let lo = core::ptr::read(base.add(i * 2)) as u16;
        let hi = core::ptr::read(base.add(i * 2 + 1)) as u16;
        let unit = lo | (hi << 8);
        if unit == 0 {
            return Err(ERR_INVALID_VALUE);
        }
        out[i] = unit;
    }
    out[count] = 0;
    Ok(count)
}

fn parent_end(units: &[u16]) -> usize {
    let mut i = units.len();
    while i > 0 {
        i -= 1;
        if units[i] == b'/' as u16 || units[i] == b'\\' as u16 {
            return i;
        }
    }
    0
}

fn ascii_lower_u16(c: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&c) {
        c + 32
    } else if c == b'\\' as u16 {
        b'/' as u16
    } else {
        c
    }
}

pub(crate) fn same_parent_dir(src: &[u16], dst: &[u16]) -> bool {
    let sp = parent_end(src);
    let dp = parent_end(dst);
    if sp != dp {
        return false;
    }
    for i in 0..sp {
        if ascii_lower_u16(src[i]) != ascii_lower_u16(dst[i]) {
            return false;
        }
    }
    true
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_publish_w16(
    src_r: i32,
    src_off: i32,
    src_units: i32,
    dst_r: i32,
    dst_off: i32,
    dst_units: i32,
    mode: i32,
) -> i32 {
    if mode != 0 && mode != 1 {
        return ERR_INVALID_VALUE;
    }
    let src_buf = &mut *addr_of_mut!(W16_SRC);
    let dst_buf = &mut *addr_of_mut!(W16_DST);
    let src_len = match read_w16_path(src_r, src_off, src_units, src_buf) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let dst_len = match read_w16_path(dst_r, dst_off, dst_units, dst_buf) {
        Ok(n) => n,
        Err(e) => return e,
    };
    if !same_parent_dir(&src_buf[..src_len], &dst_buf[..dst_len]) {
        return ERR_INVALID_VALUE;
    }
    let flags = if mode == 0 {
        MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
    } else {
        MOVEFILE_WRITE_THROUGH
    };
    let ok = MoveFileExW(src_buf.as_ptr(), dst_buf.as_ptr(), flags);
    let header = mn_pio_state_address();
    if ok == 0 {
        let code = GetLastError();
        (*header).last_os_error = if code == 0 { 1 } else { code as i32 };
        return ERR_OS_FAILED;
    }
    append_stage_journal(b"COMMIT ", &src_buf[..src_len]);
    (*header).last_os_error = 0;
    0
}

// ---- Staging journal & deadline file I/O (PLAN-1180 T-03) -------------------

#[cfg(windows)]
static mut JOURNAL_PATH: [u16; 1024] = [0u16; 1024];
#[cfg(windows)]
static mut JOURNAL_LINE: [u8; 4096] = [0u8; 4096];

#[cfg(windows)]
pub(crate) unsafe fn mono_ms_now() -> i64 {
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

#[cfg(windows)]
pub(crate) fn combine_deadline_ms(lo: i32, hi: i32) -> i64 {
    (((hi as u32) as u64) << 32 | ((lo as u32) as u64)) as i64
}

/// Append `<tag><utf8_path>\n` to the host-configured `ACE_STAGE_JOURNAL` file
/// (if set) and flush it immediately so post-cancel host teardown can observe
/// exact pre-commit vs post-commit state.
#[cfg(windows)]
unsafe fn append_stage_journal(tag: &[u8], path_w16: &[u16]) {
    // "ACE_STAGE_JOURNAL\0"
    const VAR_NAME: [u16; 18] = [
        b'A' as u16, b'C' as u16, b'E' as u16, b'_' as u16, b'S' as u16, b'T' as u16,
        b'A' as u16, b'G' as u16, b'E' as u16, b'_' as u16, b'J' as u16, b'O' as u16,
        b'U' as u16, b'R' as u16, b'N' as u16, b'A' as u16, b'L' as u16, 0,
    ];
    let jpath = &mut *addr_of_mut!(JOURNAL_PATH);
    let n = GetEnvironmentVariableW(VAR_NAME.as_ptr(), jpath.as_mut_ptr(), jpath.len() as u32);
    if n == 0 || (n as usize) >= jpath.len() {
        return;
    }
    let line = &mut *addr_of_mut!(JOURNAL_LINE);
    let mut pos = 0usize;
    for &b in tag {
        if pos + 4 < line.len() {
            line[pos] = b;
            pos += 1;
        }
    }
    for ch in core::char::decode_utf16(path_w16.iter().copied()) {
        let c = ch.unwrap_or('\u{FFFD}');
        let mut tmp = [0u8; 4];
        let enc = c.encode_utf8(&mut tmp).as_bytes();
        if pos + enc.len() + 1 < line.len() {
            for &b in enc {
                line[pos] = b;
                pos += 1;
            }
        }
    }
    if pos < line.len() {
        line[pos] = b'\n';
        pos += 1;
    }
    let h = CreateFileW(
        jpath.as_ptr(),
        FILE_APPEND_DATA,
        FILE_SHARE_READ_WRITE_DEL,
        core::ptr::null_mut(),
        OPEN_ALWAYS,
        FILE_ATTRIBUTE_NORMAL,
        0,
    );
    if h == 0 || h == INVALID_HANDLE_VALUE {
        return;
    }
    let mut written: u32 = 0;
    let _ = WriteFile(
        h,
        line.as_ptr(),
        pos as u32,
        &mut written,
        core::ptr::null_mut(),
    );
    let _ = FlushFileBuffers(h);
    let _ = CloseHandle(h);
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_stage_register_w16(
    region: i32,
    off: i32,
    units: i32,
) -> i32 {
    let src_buf = &mut *addr_of_mut!(W16_SRC);
    let len = match read_w16_path(region, off, units, src_buf) {
        Ok(n) => n,
        Err(e) => return e,
    };
    append_stage_journal(b"STAGE ", &src_buf[..len]);
    0
}

pub(crate) unsafe fn charge_file_budget(len: i32, is_write: bool) -> Result<bool, i32> {
    if !(0..=MAX_PLATFORM_CALL_BYTES).contains(&len) {
        return Err(ERR_BUDGET);
    }
    let xfer = mn_pio_xfer_state_address();
    if (*xfer).active != 0 {
        if (*xfer).file_bytes > (*xfer).limit - len {
            return Err(ERR_BUDGET);
        }
        (*xfer).file_bytes += len;
        return Ok(true);
    }
    let header = mn_pio_state_address();
    let run_cap = effective_run_bytes_cap(header);
    if is_write {
        if (*header).written_total + (len as i64) > run_cap {
            return Err(ERR_BUDGET);
        }
    } else if (*header).read_total + (len as i64) > run_cap {
        return Err(ERR_BUDGET);
    }
    Ok(false)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_read_some_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
    if deadline_ms < 0 {
        return ERR_INVALID_VALUE;
    }
    if !(0..=MAX_PLATFORM_CALL_BYTES).contains(&len) {
        return ERR_BUDGET;
    }
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let os_h = (*(fslot as *const PioRecord)).address as isize;
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if off < 0 || len < 0 || (off as u64) + (len as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if len == 0 {
        return 0;
    }
    if mono_ms_now() >= deadline_ms {
        return ERR_TIMEOUT;
    }
    let in_xfer = match charge_file_budget(len, false) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let buf = ((*mslot).address as *mut u8).add(off as usize);
    let header = mn_pio_state_address();
    // Pipe-aware bounded wait via PeekNamedPipe (regular files fall through immediately).
    loop {
        let mut avail: u32 = 0;
        let peek_ok = PeekNamedPipe(
            os_h,
            core::ptr::null_mut(),
            0,
            core::ptr::null_mut(),
            &mut avail,
            core::ptr::null_mut(),
        );
        if peek_ok != 0 {
            if avail > 0 {
                let want = (len as u32).min(avail);
                let mut read: u32 = 0;
                let ok = ReadFile(os_h, buf, want, &mut read, core::ptr::null_mut());
                if ok == 0 {
                    let err = GetLastError();
                    if err == 109 || err == 232 {
                        return 0;
                    }
                    (*header).last_os_error = if err == 0 { 6 } else { err as i32 };
                    return ERR_OS_FAILED;
                }
                let n = read.min(want) as i32;
                if !in_xfer {
                    (*header).read_total += n as i64;
                }
                (*header).last_os_error = 0;
                return n;
            }
            let cur = mono_ms_now();
            if cur >= deadline_ms {
                return ERR_TIMEOUT;
            }
            let step = (deadline_ms - cur).min(5).max(1) as u32;
            SleepEx(step, 0);
            continue;
        }
        let err = GetLastError();
        if err == 109 {
            return 0;
        }
        break;
    }
    let mut read: u32 = 0;
    let ok = ReadFile(os_h, buf, len as u32, &mut read, core::ptr::null_mut());
    if ok == 0 {
        let err = GetLastError();
        if err == 109 || err == 232 {
            return 0;
        }
        (*header).last_os_error = if err == 0 { 6 } else { err as i32 };
        return ERR_OS_FAILED;
    }
    let n = read.min(len as u32) as i32;
    if !in_xfer {
        (*header).read_total += n as i64;
    }
    (*header).last_os_error = 0;
    n
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_io_stdin_read_some(_region: i32, _off: i32, _len: i32) -> i32 {
    -10
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_in_dir_w16(
    _region: i32,
    _uoff: i32,
    _ulen: i32,
    _doff: i32,
    _dlen: i32,
    _mode: i32,
) -> i32 {
    -10
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_in_dir_bytes(
    _blob: *const u8,
    _blen: i32,
    _dir: *const u8,
    _dlen: i32,
    _mode: i32,
) -> i32 {
    -10
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_write_some_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = combine_deadline_ms(deadline_lo, deadline_hi);
    if deadline_ms < 0 {
        return ERR_INVALID_VALUE;
    }
    if !(0..=MAX_PLATFORM_CALL_BYTES).contains(&len) {
        return ERR_BUDGET;
    }
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let os_h = (*(fslot as *const PioRecord)).address as isize;
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if off < 0 || len < 0 || (off as u64) + (len as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if len == 0 {
        return 0;
    }
    if mono_ms_now() >= deadline_ms {
        return ERR_TIMEOUT;
    }
    let in_xfer = match charge_file_budget(len, true) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let buf = ((*mslot).address as *const u8).add(off as usize);
    let header = mn_pio_state_address();
    loop {
        let mut written: u32 = 0;
        let ok = WriteFile(os_h, buf, len as u32, &mut written, core::ptr::null_mut());
        if ok != 0 {
            if written > 0 {
                let n = written.min(len as u32) as i32;
                if !in_xfer {
                    (*header).written_total += n as i64;
                }
                (*header).last_os_error = 0;
                return n;
            }
            let cur = mono_ms_now();
            if cur >= deadline_ms {
                return ERR_TIMEOUT;
            }
            let step = (deadline_ms - cur).min(5).max(1) as u32;
            SleepEx(step, 0);
            continue;
        }
        let err = GetLastError();
        if err == 232 || err == 231 {
            let cur = mono_ms_now();
            if cur >= deadline_ms {
                return ERR_TIMEOUT;
            }
            let step = (deadline_ms - cur).min(5).max(1) as u32;
            SleepEx(step, 0);
            continue;
        }
        (*header).last_os_error = if err == 0 { 5 } else { err as i32 };
        return ERR_OS_FAILED;
    }
}

// ---- PLAN-1233: Streaming process pipes, signals & TTY (Windows AC) --------

#[cfg(windows)]
#[repr(C)]
struct WinSecurityAttributes {
    n_length: u32,
    lp_security_descriptor: *mut u8,
    b_inherit_handle: i32,
}

#[cfg(windows)]
#[repr(C)]
struct WinStartupInfoW {
    cb: u32,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: u32,
    dw_y: u32,
    dw_x_size: u32,
    dw_y_size: u32,
    dw_x_count_chars: u32,
    dw_y_count_chars: u32,
    dw_fill_attribute: u32,
    dw_flags: u32,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: isize,
    h_std_output: isize,
    h_std_error: isize,
}

#[cfg(windows)]
#[repr(C)]
struct WinProcessInformation {
    h_process: isize,
    h_thread: isize,
    dw_process_id: u32,
    dw_thread_id: u32,
}

#[cfg(windows)]
#[repr(C)]
struct WinJobExtendedLimit {
    basic_per_process_user: i64,
    basic_per_job_user: i64,
    basic_limit_flags: u32,
    basic_min_ws: usize,
    basic_max_ws: usize,
    basic_active_limit: u32,
    basic_affinity: usize,
    basic_priority: u32,
    basic_sched_class: u32,
    io_read_ops: u64,
    io_write_ops: u64,
    io_other_ops: u64,
    io_read_bytes: u64,
    io_write_bytes: u64,
    io_other_bytes: u64,
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

#[cfg(windows)]
const S_PROC_JOB_OFF: usize = 48;
#[cfg(windows)]
const S_PROC_OUT_OFF: usize = 56;
#[cfg(windows)]
const S_PROC_ERR_OFF: usize = 64;
#[cfg(windows)]
const S_PROC_IN_OFF: usize = 72;

#[cfg(windows)]
static WIN_SIG_LATCH: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);
#[cfg(windows)]
static mut WIN_SIG_MASK: i32 = 0;
#[cfg(windows)]
static mut WIN_SIG_INSTALLED: bool = false;
#[cfg(windows)]
static mut WIN_ORIG_STDIN_MODE: u32 = 0;
#[cfg(windows)]
static mut WIN_HAS_ORIG_STDIN_MODE: bool = false;

#[cfg(windows)]
unsafe extern "system" fn mn_win_ctrl_handler(ctrl_type: u32) -> i32 {
    if ctrl_type == 0 || ctrl_type == 1 {
        WIN_SIG_LATCH.fetch_or(1, core::sync::atomic::Ordering::SeqCst);
        return 1;
    }
    if ctrl_type == 2 || ctrl_type == 5 || ctrl_type == 6 {
        WIN_SIG_LATCH.fetch_or(2, core::sync::atomic::Ordering::SeqCst);
        return 1;
    }
    0
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_piped_w16(
    cmd_region: i32,
    uoff: i32,
    ulen: i32,
) -> i32 {
    if uoff < 0 || ulen <= 0 || ulen > MAX_PATH_UNITS as i32 {
        return ERR_INVALID_BOUNDS;
    }
    let (mslot, _) = match find_mem_slot(cmd_region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let byte_off = (uoff as u64) * 2;
    let byte_len = (ulen as u64) * 2;
    if byte_off + byte_len > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if (ulen as usize) >= MAX_PATH_UNITS {
        return ERR_INVALID_BOUNDS;
    }
    let cmd_ptr = core::ptr::addr_of_mut!(W16_SRC) as *mut u16;
    let src = ((*mslot).address as *const u8).add(byte_off as usize) as *const u16;
    core::ptr::copy_nonoverlapping(src, cmd_ptr, ulen as usize);
    *cmd_ptr.add(ulen as usize) = 0;

    let job = CreateJobObjectW(core::ptr::null_mut(), core::ptr::null());
    if job == 0 {
        return ERR_OS_FAILED;
    }
    let mut jinfo: WinJobExtendedLimit = core::mem::zeroed();
    jinfo.basic_limit_flags = 0x2000;
    if SetInformationJobObject(
        job,
        9,
        &mut jinfo as *mut _ as *mut u8,
        core::mem::size_of::<WinJobExtendedLimit>() as u32,
    ) == 0
    {
        CloseHandle(job);
        return ERR_OS_FAILED;
    }
    let mut sa = WinSecurityAttributes {
        n_length: core::mem::size_of::<WinSecurityAttributes>() as u32,
        lp_security_descriptor: core::ptr::null_mut(),
        b_inherit_handle: 1,
    };
    let (mut in_r, mut in_w) = (0isize, 0isize);
    let (mut out_r, mut out_w) = (0isize, 0isize);
    let (mut err_r, mut err_w) = (0isize, 0isize);
    if CreatePipe(&mut in_r, &mut in_w, &mut sa, 1 << 20) == 0 {
        CloseHandle(job);
        return ERR_OS_FAILED;
    }
    if CreatePipe(&mut out_r, &mut out_w, &mut sa, 1 << 20) == 0 {
        CloseHandle(in_r);
        CloseHandle(in_w);
        CloseHandle(job);
        return ERR_OS_FAILED;
    }
    if CreatePipe(&mut err_r, &mut err_w, &mut sa, 1 << 20) == 0 {
        CloseHandle(in_r);
        CloseHandle(in_w);
        CloseHandle(out_r);
        CloseHandle(out_w);
        CloseHandle(job);
        return ERR_OS_FAILED;
    }
    SetHandleInformation(in_w, 0x1, 0);
    SetHandleInformation(out_r, 0x1, 0);
    SetHandleInformation(err_r, 0x1, 0);

    let mut si: WinStartupInfoW = core::mem::zeroed();
    si.cb = core::mem::size_of::<WinStartupInfoW>() as u32;
    si.dw_flags = 0x100;
    si.h_std_input = in_r;
    si.h_std_output = out_w;
    si.h_std_error = err_w;
    let mut pi: WinProcessInformation = core::mem::zeroed();
    let ok = CreateProcessW(
        core::ptr::null(),
        cmd_ptr,
        core::ptr::null_mut(),
        core::ptr::null_mut(),
        1,
        0x0800_0000,
        core::ptr::null_mut(),
        core::ptr::null(),
        &mut si,
        &mut pi,
    );
    CloseHandle(in_r);
    CloseHandle(out_w);
    CloseHandle(err_w);
    if ok == 0 {
        CloseHandle(in_w);
        CloseHandle(out_r);
        CloseHandle(err_r);
        CloseHandle(job);
        return ERR_OS_FAILED;
    }
    CloseHandle(pi.h_thread);
    AssignProcessToJobObject(job, pi.h_process);
    let h = mn_pio_local_alloc_slot(KIND_PROC, pi.h_process as usize, 0, 0, 0);
    if h <= 0 {
        TerminateJobObject(job, 1);
        CloseHandle(in_w);
        CloseHandle(out_r);
        CloseHandle(err_r);
        CloseHandle(job);
        CloseHandle(pi.h_process);
        return h;
    }
    let pslot = mn_pio_local_find_slot(h, KIND_PROC);
    if pslot > 0 {
        let base = pslot as *mut u8;
        *(base.add(S_PROC_JOB_OFF) as *mut usize) = job as usize;
        *(base.add(S_PROC_OUT_OFF) as *mut usize) = out_r as usize;
        *(base.add(S_PROC_ERR_OFF) as *mut usize) = err_r as usize;
        *(base.add(S_PROC_IN_OFF) as *mut usize) = in_w as usize;
    }
    h
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_piped_bytes(_blob: *const u8, _blen: i32) -> i32 {
    ERR_UNSUPPORTED
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_pipe_write(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    _timeout_ms: i32,
) -> i32 {
    if !(0..=MAX_PLATFORM_CALL_BYTES).contains(&len) {
        return ERR_BUDGET;
    }
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let in_w = *((pslot as *const u8).add(S_PROC_IN_OFF) as *const usize) as isize;
    if in_w == 0 {
        return ERR_INVALID_VALUE;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if off < 0 || len < 0 || (off as u64) + (len as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if len == 0 {
        return 0;
    }
    let header = mn_pio_state_address();
    if (*header).written_total + (len as i64) > effective_run_bytes_cap(header) {
        return ERR_BUDGET;
    }
    let buf = ((*mslot).address as *const u8).add(off as usize);
    let mut written: u32 = 0;
    if WriteFile(in_w, buf, len as u32, &mut written, core::ptr::null_mut()) == 0 {
        return ERR_OS_FAILED;
    }
    (*header).written_total += written as i64;
    written as i32
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_pipe_close(handle: i32, which: i32) -> i32 {
    if which != 0 {
        return ERR_INVALID_VALUE;
    }
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let ptr = (pslot as *mut u8).add(S_PROC_IN_OFF) as *mut usize;
    let in_w = *ptr as isize;
    if in_w == 0 {
        return ERR_INVALID_VALUE;
    }
    *ptr = 0;
    if CloseHandle(in_w) == 0 {
        return ERR_OS_FAILED;
    }
    0
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_try_wait(handle: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let proc_h = (*(pslot as *const PioRecord)).address as isize;
    let wr = WaitForSingleObject(proc_h, 0);
    if wr == 0 {
        let mut code: u32 = 0;
        if GetExitCodeProcess(proc_h, &mut code) == 0 {
            return ERR_OS_FAILED;
        }
        return code as i32;
    }
    if wr == 0x102 {
        return -12;
    }
    ERR_OS_FAILED
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_kill(handle: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_INVALID_HANDLE;
    }
    let base = pslot as *mut u8;
    let in_ptr = base.add(S_PROC_IN_OFF) as *mut usize;
    if *in_ptr != 0 {
        CloseHandle(*in_ptr as isize);
        *in_ptr = 0;
    }
    let job = *(base.add(S_PROC_JOB_OFF) as *const usize) as isize;
    let proc_h = (*(pslot as *const PioRecord)).address as isize;
    if job != 0 {
        TerminateJobObject(job, 1);
    }
    WaitForSingleObject(proc_h, 5000);
    0
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_install(mask: i32) -> i32 {
    if !(0..=3).contains(&mask) {
        return ERR_INVALID_VALUE;
    }
    WIN_SIG_MASK = mask;
    if !WIN_SIG_INSTALLED {
        WIN_SIG_INSTALLED = true;
        SetConsoleCtrlHandler(Some(mn_win_ctrl_handler), 1);
    }
    0
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_poll() -> i32 {
    WIN_SIG_LATCH.swap(0, core::sync::atomic::Ordering::SeqCst) & WIN_SIG_MASK
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_raise_self(sig: i32) -> i32 {
    if sig != 1 && sig != 2 {
        return ERR_INVALID_VALUE;
    }
    WIN_SIG_LATCH.fetch_or(sig, core::sync::atomic::Ordering::SeqCst);
    0
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_is_tty(stream_id: i32) -> i32 {
    let std_id = match stream_id {
        0 => -10,
        1 => -11,
        2 => -12,
        _ => return ERR_INVALID_VALUE,
    };
    let h = GetStdHandle(std_id);
    if h == 0 || h == INVALID_HANDLE_VALUE {
        return 0;
    }
    let mut mode: u32 = 0;
    if GetConsoleMode(h, &mut mode) != 0 { 1 } else { 0 }
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_size(stream_id: i32) -> i32 {
    let std_id = match stream_id {
        0 => -10,
        1 => -11,
        2 => -12,
        _ => return ERR_INVALID_VALUE,
    };
    let h = GetStdHandle(std_id);
    if h == 0 || h == INVALID_HANDLE_VALUE {
        return 0;
    }
    let mut csbi = [0u8; 24];
    if GetConsoleScreenBufferInfo(h, csbi.as_mut_ptr()) == 0 {
        return 0;
    }
    let left = i16::from_le_bytes([csbi[10], csbi[11]]) as i32;
    let top = i16::from_le_bytes([csbi[12], csbi[13]]) as i32;
    let right = i16::from_le_bytes([csbi[14], csbi[15]]) as i32;
    let bottom = i16::from_le_bytes([csbi[16], csbi[17]]) as i32;
    (right - left + 1).max(0) * 65536 + (bottom - top + 1).max(0)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_set_raw(enable: i32) -> i32 {
    let h = GetStdHandle(-10);
    if h == 0 || h == INVALID_HANDLE_VALUE {
        return -14;
    }
    let mut mode: u32 = 0;
    if GetConsoleMode(h, &mut mode) == 0 {
        return -14;
    }
    if enable != 0 {
        if !WIN_HAS_ORIG_STDIN_MODE {
            WIN_ORIG_STDIN_MODE = mode;
            WIN_HAS_ORIG_STDIN_MODE = true;
        }
        let raw = mode & !(0x0001 | 0x0002 | 0x0004);
        if SetConsoleMode(h, raw) == 0 {
            return ERR_OS_FAILED;
        }
        0
    } else {
        let restore = if WIN_HAS_ORIG_STDIN_MODE {
            WIN_HAS_ORIG_STDIN_MODE = false;
            WIN_ORIG_STDIN_MODE
        } else {
            mode | 0x0007
        };
        if SetConsoleMode(h, restore) == 0 {
            return ERR_OS_FAILED;
        }
        0
    }
}

// ---------------------------------------------------------------------------
// PLAN-1241: OS threads, hardware atomics & futex (Win32 kernel32 only)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_thread_atomic {
    use super::*;
    use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

    const MAX_ATOMIC_SLOTS: usize = 256;
    const MAX_THREAD_HANDLES: usize = 16;
    const MAX_PARK_SLOTS: usize = 32;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;

    struct WinAtomicSlot {
        active: AtomicBool,
        generation: AtomicI32,
        val: AtomicI32,
        srw: usize,
        cv: usize,
        wake_seq: AtomicU32,
    }

    impl WinAtomicSlot {
        const fn empty() -> Self {
            Self {
                active: AtomicBool::new(false),
                generation: AtomicI32::new(0),
                val: AtomicI32::new(0),
                srw: 0,
                cv: 0,
                wake_seq: AtomicU32::new(0),
            }
        }
    }

    struct WinParkSlot {
        tid: AtomicU32,
        token: AtomicBool,
        srw: usize,
        cv: usize,
    }

    impl WinParkSlot {
        const fn empty() -> Self {
            Self {
                tid: AtomicU32::new(0),
                token: AtomicBool::new(false),
                srw: 0,
                cv: 0,
            }
        }
    }

    struct WinThreadSlot {
        active: AtomicBool,
        generation: AtomicI32,
        done: AtomicBool,
        result: AtomicI32,
        os_handle: isize,
        op_kind: i32,
        ah: i32,
        arg0: i32,
        arg1: i32,
    }

    impl WinThreadSlot {
        const fn empty() -> Self {
            Self {
                active: AtomicBool::new(false),
                generation: AtomicI32::new(0),
                done: AtomicBool::new(false),
                result: AtomicI32::new(0),
                os_handle: 0,
                op_kind: 0,
                ah: 0,
                arg0: 0,
                arg1: 0,
            }
        }
    }

    static mut ATOMIC_SLOTS: [WinAtomicSlot; MAX_ATOMIC_SLOTS] =
        [const { WinAtomicSlot::empty() }; MAX_ATOMIC_SLOTS];
    static mut PARK_SLOTS: [WinParkSlot; MAX_PARK_SLOTS] =
        [const { WinParkSlot::empty() }; MAX_PARK_SLOTS];
    static mut THREAD_SLOTS: [WinThreadSlot; MAX_THREAD_HANDLES] =
        [const { WinThreadSlot::empty() }; MAX_THREAD_HANDLES];
    static NEXT_GEN: AtomicI32 = AtomicI32::new(1);
    static TABLE_LOCK: AtomicBool = AtomicBool::new(false);

    #[inline]
    fn spin_lock() {
        while TABLE_LOCK
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
    }

    #[inline]
    fn spin_unlock() {
        TABLE_LOCK.store(false, Ordering::Release);
    }

    unsafe fn lookup_atomic(handle: i32) -> Option<*mut WinAtomicSlot> {
        if handle <= 0 {
            return None;
        }
        let idx = ((handle as usize) & 0xFFF).checked_sub(1)?;
        if idx >= MAX_ATOMIC_SLOTS {
            return None;
        }
        let gen = (handle >> 12) & 0x7FFF;
        let slot = &raw mut ATOMIC_SLOTS[idx];
        if (*slot).active.load(Ordering::Acquire)
            && (*slot).generation.load(Ordering::Acquire) == gen
        {
            Some(slot)
        } else {
            None
        }
    }

    unsafe fn find_or_alloc_park(tid: u32) -> Option<*mut WinParkSlot> {
        if tid == 0 {
            return None;
        }
        spin_lock();
        let mut free_idx: Option<usize> = None;
        for i in 0..MAX_PARK_SLOTS {
            let slot = &raw mut PARK_SLOTS[i];
            let t = (*slot).tid.load(Ordering::Relaxed);
            if t == tid {
                spin_unlock();
                return Some(slot);
            }
            if t == 0 && free_idx.is_none() {
                free_idx = Some(i);
            }
        }
        if let Some(i) = free_idx {
            let slot = &raw mut PARK_SLOTS[i];
            (*slot).tid.store(tid, Ordering::Release);
            (*slot).token.store(false, Ordering::Release);
            spin_unlock();
            Some(slot)
        } else {
            spin_unlock();
            None
        }
    }

    unsafe fn atomic_wait_ptr(slot: *mut WinAtomicSlot, expected: i32, timeout_ms: i32) -> i32 {
        AcquireSRWLockExclusive(&raw mut (*slot).srw);
        if (*slot).val.load(Ordering::SeqCst) != expected {
            ReleaseSRWLockExclusive(&raw mut (*slot).srw);
            return 1;
        }
        if timeout_ms == 0 {
            ReleaseSRWLockExclusive(&raw mut (*slot).srw);
            return ERR_TIMEOUT;
        }
        let start_seq = (*slot).wake_seq.load(Ordering::Acquire);
        let wait_ms = if timeout_ms < 0 {
            INFINITE
        } else {
            timeout_ms as u32
        };
        let mut res = 0i32;
        while (*slot).wake_seq.load(Ordering::Acquire) == start_seq
            && (*slot).val.load(Ordering::SeqCst) == expected
        {
            let ok = SleepConditionVariableSRW(
                &raw mut (*slot).cv,
                &raw mut (*slot).srw,
                wait_ms,
                0,
            );
            if ok == 0 {
                res = ERR_TIMEOUT;
                break;
            }
        }
        ReleaseSRWLockExclusive(&raw mut (*slot).srw);
        res
    }

    unsafe fn atomic_wake_ptr(slot: *mut WinAtomicSlot, all: bool) {
        AcquireSRWLockExclusive(&raw mut (*slot).srw);
        (*slot).wake_seq.fetch_add(1, Ordering::Release);
        ReleaseSRWLockExclusive(&raw mut (*slot).srw);
        if all {
            WakeAllConditionVariable(&raw mut (*slot).cv);
        } else {
            WakeConditionVariable(&raw mut (*slot).cv);
        }
    }

    unsafe extern "system" fn worker_entry(param: *mut u8) -> u32 {
        let slot = param as *mut WinThreadSlot;
        let op_kind = (*slot).op_kind;
        let ah = (*slot).ah;
        let arg0 = (*slot).arg0;
        let arg1 = (*slot).arg1;
        let out = match op_kind {
            1 => {
                if let Some(s) = lookup_atomic(ah) {
                    let count = arg0.clamp(1, 1_000_000);
                    for i in 0..count {
                        (*s).val.fetch_add(1, Ordering::SeqCst);
                        if arg1 > 0 && (i + 1) % arg1 == 0 {
                            SwitchToThread();
                        }
                    }
                    count
                } else {
                    ERR_INVALID_HANDLE
                }
            }
            2 | 3 => {
                if let Some(s) = lookup_atomic(ah) {
                    let delay = arg1.clamp(0, 5_000);
                    if delay > 0 {
                        SleepEx(delay as u32, 0);
                    }
                    (*s).val.store(arg0, Ordering::SeqCst);
                    atomic_wake_ptr(s, op_kind == 3);
                    arg0
                } else {
                    ERR_INVALID_HANDLE
                }
            }
            4 => {
                let delay = arg1.clamp(0, 5_000);
                if delay > 0 {
                    SleepEx(delay as u32, 0);
                }
                let _ = unpark_tid(arg0);
                arg0
            }
            5 => {
                if let (Some(mtx), Some(ctr)) = (lookup_atomic(ah), lookup_atomic(arg0)) {
                    let count = arg1.clamp(1, 100_000);
                    for _ in 0..count {
                        if (*mtx)
                            .val
                            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
                            .is_err()
                        {
                            loop {
                                if (*mtx).val.swap(2, Ordering::SeqCst) == 0 {
                                    break;
                                }
                                let _ = atomic_wait_ptr(mtx, 2, -1);
                            }
                        }
                        let cur = (*ctr).val.load(Ordering::SeqCst);
                        (*ctr).val.store(cur + 1, Ordering::SeqCst);
                        if (*mtx).val.swap(0, Ordering::SeqCst) == 2 {
                            atomic_wake_ptr(mtx, false);
                        }
                    }
                    count
                } else {
                    ERR_INVALID_HANDLE
                }
            }
            _ => ERR_INVALID_VALUE,
        };
        (*slot).result.store(out, Ordering::SeqCst);
        (*slot).done.store(true, Ordering::Release);
        0
    }

    pub unsafe fn unpark_tid(tid: i32) -> i32 {
        if tid <= 0 {
            return ERR_INVALID_VALUE;
        }
        let Some(slot) = find_or_alloc_park(tid as u32) else {
            return ERR_BUDGET;
        };
        AcquireSRWLockExclusive(&raw mut (*slot).srw);
        (*slot).token.store(true, Ordering::Release);
        ReleaseSRWLockExclusive(&raw mut (*slot).srw);
        WakeAllConditionVariable(&raw mut (*slot).cv);
        0
    }

    pub unsafe fn park_timeout(timeout_ms: i32) -> i32 {
        let tid = GetCurrentThreadId();
        let Some(slot) = find_or_alloc_park(tid) else {
            return ERR_BUDGET;
        };
        AcquireSRWLockExclusive(&raw mut (*slot).srw);
        if (*slot).token.swap(false, Ordering::AcqRel) {
            ReleaseSRWLockExclusive(&raw mut (*slot).srw);
            return 0;
        }
        if timeout_ms == 0 {
            ReleaseSRWLockExclusive(&raw mut (*slot).srw);
            return ERR_TIMEOUT;
        }
        let wait_ms = if timeout_ms < 0 {
            INFINITE
        } else {
            timeout_ms as u32
        };
        let mut res = 0i32;
        while !(*slot).token.load(Ordering::Acquire) {
            let ok = SleepConditionVariableSRW(
                &raw mut (*slot).cv,
                &raw mut (*slot).srw,
                wait_ms,
                0,
            );
            if ok == 0 {
                res = ERR_TIMEOUT;
                break;
            }
        }
        (*slot).token.store(false, Ordering::Release);
        ReleaseSRWLockExclusive(&raw mut (*slot).srw);
        res
    }

    pub unsafe fn atomic_new(init: i32) -> i32 {
        spin_lock();
        let mut found: Option<usize> = None;
        for i in 0..MAX_ATOMIC_SLOTS {
            if !ATOMIC_SLOTS[i].active.load(Ordering::Acquire) {
                found = Some(i);
                break;
            }
        }
        let Some(idx) = found else {
            spin_unlock();
            return ERR_BUDGET;
        };
        let gen = (NEXT_GEN.fetch_add(1, Ordering::Relaxed) & 0x7FFF).max(1);
        let slot = &raw mut ATOMIC_SLOTS[idx];
        (*slot).generation.store(gen, Ordering::Release);
        (*slot).val.store(init, Ordering::SeqCst);
        (*slot).active.store(true, Ordering::Release);
        spin_unlock();
        (gen << 12) | ((idx + 1) as i32)
    }

    pub unsafe fn atomic_load(ah: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => (*s).val.load(Ordering::SeqCst),
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_store(ah: i32, val: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => {
                (*s).val.store(val, Ordering::SeqCst);
                0
            }
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_swap(ah: i32, val: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => (*s).val.swap(val, Ordering::SeqCst),
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_cas(ah: i32, expected: i32, desired: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => {
                if (*s)
                    .val
                    .compare_exchange(expected, desired, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    1
                } else {
                    0
                }
            }
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_fetch_add(ah: i32, delta: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => (*s).val.fetch_add(delta, Ordering::SeqCst),
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_wait(ah: i32, expected: i32, timeout_ms: i32) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => atomic_wait_ptr(s, expected, timeout_ms),
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_wake(ah: i32, all: bool) -> i32 {
        match lookup_atomic(ah) {
            Some(s) => {
                atomic_wake_ptr(s, all);
                0
            }
            None => ERR_INVALID_HANDLE,
        }
    }

    pub unsafe fn atomic_release(ah: i32) -> i32 {
        let Some(s) = lookup_atomic(ah) else {
            return ERR_INVALID_HANDLE;
        };
        (*s).active.store(false, Ordering::Release);
        0
    }

    pub unsafe fn spawn_work(op_kind: i32, ah: i32, arg0: i32, arg1: i32) -> i32 {
        if !(1..=5).contains(&op_kind) {
            return ERR_INVALID_VALUE;
        }
        if op_kind == 4 {
            if arg0 <= 0 {
                return ERR_INVALID_VALUE;
            }
        } else {
            if lookup_atomic(ah).is_none() {
                return ERR_INVALID_HANDLE;
            }
            if op_kind == 5 && lookup_atomic(arg0).is_none() {
                return ERR_INVALID_HANDLE;
            }
        }
        spin_lock();
        let mut found: Option<usize> = None;
        for i in 0..MAX_THREAD_HANDLES {
            if !THREAD_SLOTS[i].active.load(Ordering::Acquire) {
                found = Some(i);
                break;
            }
        }
        let Some(idx) = found else {
            spin_unlock();
            return ERR_BUDGET;
        };
        let gen = (NEXT_GEN.fetch_add(1, Ordering::Relaxed) & 0x7FFF).max(1);
        let slot = &raw mut THREAD_SLOTS[idx];
        (*slot).generation.store(gen, Ordering::Release);
        (*slot).done.store(false, Ordering::Release);
        (*slot).result.store(0, Ordering::Release);
        (*slot).os_handle = 0;
        (*slot).op_kind = op_kind;
        (*slot).ah = ah;
        (*slot).arg0 = arg0;
        (*slot).arg1 = arg1;
        (*slot).active.store(true, Ordering::Release);
        spin_unlock();

        crate::mark_multi_threaded();
        let mut tid: u32 = 0;
        let h = CreateThread(
            core::ptr::null_mut(),
            0,
            worker_entry,
            slot as *mut u8,
            0,
            &mut tid,
        );
        if h == 0 {
            (*slot).active.store(false, Ordering::Release);
            return ERR_OS_FAILED;
        }
        (*slot).os_handle = h;
        (gen << 8) | ((idx + 1) as i32)
    }

    unsafe fn lookup_thread(handle: i32) -> Option<*mut WinThreadSlot> {
        if handle <= 0 {
            return None;
        }
        let idx = ((handle as usize) & 0xFF).checked_sub(1)?;
        if idx >= MAX_THREAD_HANDLES {
            return None;
        }
        let gen = (handle >> 8) & 0x7FFF;
        let slot = &raw mut THREAD_SLOTS[idx];
        if (*slot).active.load(Ordering::Acquire)
            && (*slot).generation.load(Ordering::Acquire) == gen
        {
            Some(slot)
        } else {
            None
        }
    }

    pub unsafe fn thread_join(th: i32, timeout_ms: i32) -> i32 {
        let Some(slot) = lookup_thread(th) else {
            return ERR_INVALID_HANDLE;
        };
        if !(*slot).done.load(Ordering::Acquire) {
            let h = (*slot).os_handle;
            if h != 0 {
                let wait_ms = if timeout_ms < 0 {
                    INFINITE
                } else {
                    timeout_ms as u32
                };
                let w = WaitForSingleObject(h, wait_ms);
                if w == WAIT_TIMEOUT {
                    return ERR_TIMEOUT;
                }
                if w != WAIT_OBJECT_0 {
                    return ERR_OS_FAILED;
                }
            }
        }
        (*slot).result.load(Ordering::Acquire)
    }

    pub unsafe fn thread_is_finished(th: i32) -> i32 {
        let Some(slot) = lookup_thread(th) else {
            return ERR_INVALID_HANDLE;
        };
        if (*slot).done.load(Ordering::Acquire) {
            1
        } else {
            0
        }
    }

    pub unsafe fn thread_release(th: i32) -> i32 {
        let Some(slot) = lookup_thread(th) else {
            return ERR_INVALID_HANDLE;
        };
        let h = (*slot).os_handle;
        if h != 0 {
            let _ = WaitForSingleObject(h, INFINITE);
            let _ = CloseHandle(h);
            (*slot).os_handle = 0;
        }
        (*slot).active.store(false, Ordering::Release);
        0
    }
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_query(kind: i32) -> i32 {
    match kind {
        0 => (GetCurrentThreadId() & 0x7FFF_FFFF).max(1) as i32,
        1 => {
            let mut info = core::mem::zeroed::<WinSystemInfo>();
            GetSystemInfo(&mut info);
            (info.dw_number_of_processors as i32).max(1)
        }
        2 => {
            SwitchToThread();
            0
        }
        _ => ERR_INVALID_VALUE,
    }
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_park_timeout(ms: i32) -> i32 {
    win_thread_atomic::park_timeout(ms)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_unpark(tid: i32) -> i32 {
    win_thread_atomic::unpark_tid(tid)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_spawn_work(
    op_kind: i32,
    ah: i32,
    arg0: i32,
    arg1: i32,
) -> i32 {
    win_thread_atomic::spawn_work(op_kind, ah, arg0, arg1)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_join(th: i32, timeout_ms: i32) -> i32 {
    win_thread_atomic::thread_join(th, timeout_ms)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_is_finished(th: i32) -> i32 {
    win_thread_atomic::thread_is_finished(th)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_release(th: i32) -> i32 {
    win_thread_atomic::thread_release(th)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_new(init: i32) -> i32 {
    win_thread_atomic::atomic_new(init)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_load(ah: i32) -> i32 {
    win_thread_atomic::atomic_load(ah)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_store(ah: i32, val: i32) -> i32 {
    win_thread_atomic::atomic_store(ah, val)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_swap(ah: i32, val: i32) -> i32 {
    win_thread_atomic::atomic_swap(ah, val)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_cas(ah: i32, expected: i32, desired: i32) -> i32 {
    win_thread_atomic::atomic_cas(ah, expected, desired)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_fetch_add(ah: i32, delta: i32) -> i32 {
    win_thread_atomic::atomic_fetch_add(ah, delta)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_wait(ah: i32, expected: i32, timeout_ms: i32) -> i32 {
    win_thread_atomic::atomic_wait(ah, expected, timeout_ms)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_wake(ah: i32, all: i32) -> i32 {
    win_thread_atomic::atomic_wake(ah, all != 0)
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_release(ah: i32) -> i32 {
    win_thread_atomic::atomic_release(ah)
}
