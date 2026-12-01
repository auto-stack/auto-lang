//! PLAN-1180 T-02/T-03/T-05: Ordinary AC implementations of the PLAN-1147/1180
//! platform I/O extensions — checked byte buffers/views (`MemBuf*`/`MemView*`),
//! per-transfer budget (`Transfer*`), and atomic same-directory publish
//! (`FilePublishW16`).
//!
//! Uses only the shared `mn-platform-shim` `.bss` ledger and public `kernel32`
//! entry points (`MoveFileExW`, `GetLastError`). Zero CRT/WinSock imports.

use core::mem::{offset_of, size_of};
use core::ptr::addr_of_mut;

const ERR_INVALID_HANDLE: i32 = -2;
const ERR_INVALID_BOUNDS: i32 = -4;
const ERR_BORROWED: i32 = -5;
const ERR_INVALID_VALUE: i32 = -7;
const ERR_OS_FAILED: i32 = -8;
const ERR_STALE: i32 = -12;

const KIND_MEM: i32 = 2;
const MAX_NATIVE_SLOTS: usize = 1024;
const DEFAULT_TRANSFER_LIMIT: i32 = 16 * 1024 * 1024;
const MAX_PATH_UNITS: usize = 32_768;

const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;

#[repr(C)]
pub(crate) struct PioHeader {
    pub(crate) next_gen: i32,
    pub(crate) last_os_error: i32,
    pub(crate) accounting: [u8; 24],
    pub(crate) initialized_slots: i32,
    pub(crate) padding: [u8; 28],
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

extern "system" {
    pub(crate) fn mn_pio_state_address() -> *mut PioHeader;
    pub(crate) fn mn_pio_xfer_state_address() -> *mut PioXferState;
    pub(crate) fn mn_pio_local_find_slot(handle: i32, kind: i32) -> isize;
    fn MoveFileExW(existing: *const u16, new_name: *const u16, flags: u32) -> i32;
    fn GetLastError() -> u32;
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

static mut W16_SRC: [u16; MAX_PATH_UNITS + 1] = [0u16; MAX_PATH_UNITS + 1];
static mut W16_DST: [u16; MAX_PATH_UNITS + 1] = [0u16; MAX_PATH_UNITS + 1];

unsafe fn bump_buf_epoch() -> i32 {
    let e = NEXT_BUF_EPOCH;
    NEXT_BUF_EPOCH = if e >= i32::MAX - 1 { 1 } else { e + 1 };
    e
}

unsafe fn find_mem_slot(handle: i32) -> Result<(*mut PioRecord, usize), i32> {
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

unsafe fn read_w16_path(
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

fn same_parent_dir(src: &[u16], dst: &[u16]) -> bool {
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
    (*header).last_os_error = 0;
    0
}
