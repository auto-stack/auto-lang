//! PLAN-1243: Opt-in Win32 `std.fsx`, `std.info`, and `std.dl` primitives (`no_std`,
//! zero stack buffers >= 4096 bytes to avoid MSVC `__chkstk`).

use core::ptr::copy_nonoverlapping;

use crate::pio_1147::{
    find_mem_slot, mn_pio_local_find_slot, KIND_FILE,
};

const INVALID_VALUE: i32 = -1;
const INVALID_BOUNDS: i32 = -2;
const INVALID_HANDLE: i32 = -3;
const OS_FAILED: i32 = -8;
const RETRY: i32 = -10;
const MAX_CALL_BYTES: i32 = 65_536;
const INVALID_HANDLE_VAL: isize = -1;

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
    fn CloseHandle(h: isize) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *mut u8,
        disp: u32,
        flags: u32,
        tmpl: isize,
    ) -> isize;
    fn GetFileSizeEx(h: isize, size: *mut i64) -> i32;
    fn CreateHardLinkW(
        link: *const u16,
        existing: *const u16,
        sa: *mut core::ffi::c_void,
    ) -> i32;
    fn CreateSymbolicLinkW(link: *const u16, target: *const u16, flags: u32) -> u8;
    fn GetFinalPathNameByHandleW(h: isize, out: *mut u16, cap: u32, flags: u32) -> u32;
    fn GetFileAttributesW(path: *const u16) -> u32;
    fn SetFileAttributesW(path: *const u16, attrs: u32) -> i32;
    fn SetFileTime(h: isize, c: *const u64, a: *const u64, w: *const u64) -> i32;
    fn LockFileEx(
        h: isize,
        flags: u32,
        res: u32,
        lo: u32,
        hi: u32,
        ov: *mut Overlapped,
    ) -> i32;
    fn UnlockFileEx(h: isize, res: u32, lo: u32, hi: u32, ov: *mut Overlapped) -> i32;
    fn CreateFileMappingW(
        h: isize,
        sa: *mut core::ffi::c_void,
        prot: u32,
        hi: u32,
        lo: u32,
        name: *const u16,
    ) -> isize;
    fn MapViewOfFile(h: isize, access: u32, hi: u32, lo: u32, bytes: usize) -> *const u8;
    fn UnmapViewOfFile(addr: *const u8) -> i32;
    fn FindFirstChangeNotificationW(path: *const u16, subtree: i32, filter: u32) -> isize;
    fn FindNextChangeNotification(h: isize) -> i32;
    fn FindCloseChangeNotification(h: isize) -> i32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn GetSystemInfo(info: *mut u8);
    fn GetComputerNameExW(kind: i32, buf: *mut u16, size: *mut u32) -> i32;
    fn GetModuleFileNameW(mod_h: isize, buf: *mut u16, size: u32) -> u32;
    fn GetEnvironmentStringsW() -> *const u16;
    fn FreeEnvironmentStringsW(p: *const u16) -> i32;
    fn GetTimeZoneInformation(tzi: *mut TzInfo) -> u32;
    fn LoadLibraryA(name: *const u8) -> isize;
    fn GetProcAddress(h: isize, name: *const u8) -> *const core::ffi::c_void;
    fn FreeLibrary(h: isize) -> i32;
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    h_event: isize,
}

#[repr(C)]
struct SystemInfo {
    arch: u16,
    reserved: u16,
    page_size: u32,
    min_addr: usize,
    max_addr: usize,
    active_mask: usize,
    num_cpus: u32,
    proc_type: u32,
    alloc_gran: u32,
    proc_level: u16,
    proc_rev: u16,
}

#[repr(C)]
struct TzInfo {
    bias: i32,
    std_name: [u16; 32],
    std_date: [u16; 8],
    std_bias: i32,
    dst_name: [u16; 32],
    dst_date: [u16; 8],
    dst_bias: i32,
}

#[derive(Copy, Clone)]
struct MmapSlot {
    active: bool,
    addr: *const u8,
    len: usize,
    map_h: isize,
}

static mut MMAP_SLOTS: [MmapSlot; 16] = [MmapSlot {
    active: false,
    addr: core::ptr::null(),
    len: 0,
    map_h: 0,
}; 16];

static mut WATCH_SLOTS: [isize; 16] = [0; 16];
static mut DL_LIBS: [isize; 16] = [0; 16];
static mut DL_SYMS: [usize; 32] = [0; 32];

unsafe fn utf8_to_w16(src: &[u8], dst: &mut [u16]) -> Option<usize> {
    let mut di = 0usize;
    let mut si = 0usize;
    while si < src.len() {
        let b0 = src[si];
        let cp: u32 = if b0 < 0x80 {
            si += 1;
            b0 as u32
        } else if (b0 & 0xE0) == 0xC0 && si + 1 < src.len() {
            let c = ((b0 as u32 & 0x1F) << 6) | (src[si + 1] as u32 & 0x3F);
            si += 2;
            c
        } else if (b0 & 0xF0) == 0xE0 && si + 2 < src.len() {
            let c = ((b0 as u32 & 0x0F) << 12)
                | ((src[si + 1] as u32 & 0x3F) << 6)
                | (src[si + 2] as u32 & 0x3F);
            si += 3;
            c
        } else if (b0 & 0xF8) == 0xF0 && si + 3 < src.len() {
            let c = ((b0 as u32 & 0x07) << 18)
                | ((src[si + 1] as u32 & 0x3F) << 12)
                | ((src[si + 2] as u32 & 0x3F) << 6)
                | (src[si + 3] as u32 & 0x3F);
            si += 4;
            c
        } else {
            return None;
        };
        if cp < 0x10000 {
            if di + 1 >= dst.len() {
                return None;
            }
            dst[di] = cp as u16;
            di += 1;
        } else {
            if di + 2 >= dst.len() {
                return None;
            }
            let u = cp - 0x10000;
            dst[di] = (0xD800 + (u >> 10)) as u16;
            dst[di + 1] = (0xDC00 + (u & 0x3FF)) as u16;
            di += 2;
        }
    }
    if di >= dst.len() {
        return None;
    }
    dst[di] = 0;
    Some(di)
}

unsafe fn w16_to_utf8(src: &[u16], dst: &mut [u8]) -> usize {
    let mut di = 0usize;
    for &u in src {
        if u == 0 {
            break;
        }
        let cp = u as u32;
        if cp < 0x80 {
            if di + 1 > dst.len() {
                break;
            }
            dst[di] = cp as u8;
            di += 1;
        } else if cp < 0x800 {
            if di + 2 > dst.len() {
                break;
            }
            dst[di] = (0xC0 | (cp >> 6)) as u8;
            dst[di + 1] = (0x80 | (cp & 0x3F)) as u8;
            di += 2;
        } else {
            if di + 3 > dst.len() {
                break;
            }
            dst[di] = (0xE0 | (cp >> 12)) as u8;
            dst[di + 1] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
            dst[di + 2] = (0x80 | (cp & 0x3F)) as u8;
            di += 3;
        }
    }
    di
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_link_op(
    op: i32,
    a_ptr: *const u8,
    a_len: i32,
    b_ptr: *const u8,
    b_len: i32,
    reg: i32,
    max_len: i32,
) -> i32 {
    if a_ptr.is_null() || a_len <= 0 {
        return INVALID_VALUE;
    }
    let a = core::slice::from_raw_parts(a_ptr, a_len as usize);
    let mut wa = [0u16; 320];
    if utf8_to_w16(a, &mut wa).is_none() {
        return INVALID_VALUE;
    }
    if op == 0 || op == 1 {
        if b_ptr.is_null() || b_len <= 0 {
            return INVALID_VALUE;
        }
        let b = core::slice::from_raw_parts(b_ptr, b_len as usize);
        let mut wb = [0u16; 320];
        if utf8_to_w16(b, &mut wb).is_none() {
            return INVALID_VALUE;
        }
        if op == 0 {
            let ok = CreateHardLinkW(wb.as_ptr(), wa.as_ptr(), core::ptr::null_mut());
            if ok == 0 { OS_FAILED } else { 0 }
        } else {
            let flags = if reg != 0 { 0x1 | 0x2 } else { 0x2 };
            let ok = CreateSymbolicLinkW(wb.as_ptr(), wa.as_ptr(), flags);
            if ok == 0 { OS_FAILED } else { 0 }
        }
    } else if op == 2 {
        if max_len < 0 || max_len > MAX_CALL_BYTES {
            return INVALID_BOUNDS;
        }
        let (mslot, _idx) = match find_mem_slot(reg) {
            Ok(s) => s,
            Err(e) => return e,
        };
        if (max_len as u64) > (*mslot).logical_len {
            return INVALID_BOUNDS;
        }
        let h = CreateFileW(wa.as_ptr(), 0, 7, core::ptr::null_mut(), 3, 0x0200_0000, 0);
        if h == 0 || h == INVALID_HANDLE_VAL {
            return OS_FAILED;
        }
        let mut out_w16 = [0u16; 320];
        let wn = GetFinalPathNameByHandleW(h, out_w16.as_mut_ptr(), 320, 0);
        let _ = CloseHandle(h);
        if wn == 0 || wn >= 320 {
            return OS_FAILED;
        }
        let dst = core::slice::from_raw_parts_mut((*mslot).address as *mut u8, max_len as usize);
        w16_to_utf8(&out_w16[..wn as usize], dst) as i32
    } else {
        INVALID_VALUE
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_attr_op(
    op: i32,
    path_ptr: *const u8,
    path_len: i32,
    arg1: i32,
    arg2: i32,
) -> i32 {
    if path_ptr.is_null() || path_len <= 0 {
        return INVALID_VALUE;
    }
    let path = core::slice::from_raw_parts(path_ptr, path_len as usize);
    let mut w16 = [0u16; 320];
    if utf8_to_w16(path, &mut w16).is_none() {
        return INVALID_VALUE;
    }
    match op {
        0 => {
            let a = GetFileAttributesW(w16.as_ptr());
            if a == u32::MAX {
                let e = GetLastError();
                if e == 2 || e == 3 {
                    return 0;
                }
                return OS_FAILED;
            }
            if (a & 0x0400) != 0 {
                3
            } else if (a & 0x0010) != 0 {
                2
            } else {
                1
            }
        }
        1 | 2 => {
            let a = GetFileAttributesW(w16.as_ptr());
            if a == u32::MAX {
                return OS_FAILED;
            }
            let ro = if op == 1 { arg1 != 0 } else { (arg1 & 0o200) == 0 };
            let next = if ro { a | 0x1 } else { a & !0x1 };
            if SetFileAttributesW(w16.as_ptr(), next) == 0 {
                OS_FAILED
            } else {
                0
            }
        }
        3 => {
            let ms = ((arg2 as u32 as u64) << 32) | (arg1 as u32 as u64);
            let ft = ms.saturating_mul(10_000).saturating_add(116_444_736_000_000_000);
            let h = CreateFileW(w16.as_ptr(), 0x0100, 7, core::ptr::null_mut(), 3, 0x0200_0000, 0);
            if h == 0 || h == INVALID_HANDLE_VAL {
                return OS_FAILED;
            }
            let ok = SetFileTime(h, core::ptr::null(), core::ptr::null(), &ft);
            let _ = CloseHandle(h);
            if ok == 0 { OS_FAILED } else { 0 }
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_lock_op(fh: i32, op: i32, flags: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(fh, KIND_FILE);
    if fslot <= 0 {
        return fslot as i32;
    }
    let h = (*(fslot as *mut crate::pio_1147::PioRecord)).address as isize;
    let mut ov = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        h_event: 0,
    };
    match op {
        0 => {
            let mut dw = 0u32;
            if (flags & 1) != 0 {
                dw |= 2;
            }
            if (flags & 2) != 0 {
                dw |= 1;
            }
            let ok = LockFileEx(h, dw, 0, u32::MAX, 0, &mut ov);
            if ok == 0 {
                if GetLastError() == 33 {
                    return RETRY;
                }
                return OS_FAILED;
            }
            0
        }
        1 => {
            let ok = UnlockFileEx(h, 0, u32::MAX, 0, &mut ov);
            if ok == 0 { OS_FAILED } else { 0 }
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_mmap_open(
    path_ptr: *const u8,
    path_len: i32,
    max_len: i32,
) -> i32 {
    if path_ptr.is_null() || path_len <= 0 {
        return INVALID_VALUE;
    }
    let path = core::slice::from_raw_parts(path_ptr, path_len as usize);
    let mut w16 = [0u16; 320];
    if utf8_to_w16(path, &mut w16).is_none() {
        return INVALID_VALUE;
    }
    let fh = CreateFileW(w16.as_ptr(), 0x8000_0000, 1, core::ptr::null_mut(), 3, 0x80, 0);
    if fh == 0 || fh == INVALID_HANDLE_VAL {
        return OS_FAILED;
    }
    let mut fsz: i64 = 0;
    if GetFileSizeEx(fh, &mut fsz) == 0 || fsz < 0 {
        let _ = CloseHandle(fh);
        return OS_FAILED;
    }
    let cap = if max_len <= 0 { 1 << 20 } else { (max_len as usize).min(4 << 20) };
    let map_len = (fsz as usize).min(cap);
    if map_len == 0 {
        let _ = CloseHandle(fh);
        return OS_FAILED;
    }
    let mh = CreateFileMappingW(fh, core::ptr::null_mut(), 0x02, 0, 0, core::ptr::null());
    let _ = CloseHandle(fh);
    if mh == 0 {
        return OS_FAILED;
    }
    let view = MapViewOfFile(mh, 0x04, 0, 0, map_len);
    if view.is_null() {
        let _ = CloseHandle(mh);
        return OS_FAILED;
    }
    for i in 0..16 {
        if !MMAP_SLOTS[i].active {
            MMAP_SLOTS[i] = MmapSlot {
                active: true,
                addr: view,
                len: map_len,
                map_h: mh,
            };
            return (i + 1) as i32;
        }
    }
    let _ = UnmapViewOfFile(view);
    let _ = CloseHandle(mh);
    OS_FAILED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_mmap_ctrl(
    mh: i32,
    op: i32,
    reg: i32,
    off: i32,
    len: i32,
) -> i32 {
    let idx = (mh - 1) as usize;
    if idx >= 16 || !MMAP_SLOTS[idx].active {
        return INVALID_HANDLE;
    }
    let slot = MMAP_SLOTS[idx];
    match op {
        0 => slot.len as i32,
        1 => {
            if off < 0 || len < 0 || len > MAX_CALL_BYTES {
                return INVALID_BOUNDS;
            }
            if (off as usize) > slot.len {
                return INVALID_BOUNDS;
            }
            let (mslot, _idx) = match find_mem_slot(reg) {
                Ok(s) => s,
                Err(e) => return e,
            };
            if (len as u64) > (*mslot).logical_len {
                return INVALID_BOUNDS;
            }
            let avail = slot.len - (off as usize);
            let n = (len as usize).min(avail);
            copy_nonoverlapping(slot.addr.add(off as usize), (*mslot).address as *mut u8, n);
            n as i32
        }
        2 => {
            let _ = UnmapViewOfFile(slot.addr);
            let _ = CloseHandle(slot.map_h);
            MMAP_SLOTS[idx].active = false;
            0
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_fs_watch_op(
    op: i32,
    path_ptr: *const u8,
    path_len: i32,
    wh: i32,
    reg: i32,
) -> i32 {
    match op {
        0 => {
            if path_ptr.is_null() || path_len <= 0 {
                return INVALID_VALUE;
            }
            let path = core::slice::from_raw_parts(path_ptr, path_len as usize);
            let mut w16 = [0u16; 320];
            if utf8_to_w16(path, &mut w16).is_none() {
                return INVALID_VALUE;
            }
            // FILE_NOTIFY_CHANGE_FILE_NAME | DIR_NAME | SIZE | LAST_WRITE = 0x1B
            let h = FindFirstChangeNotificationW(w16.as_ptr(), 0, 0x1B);
            if h == 0 || h == INVALID_HANDLE_VAL {
                return OS_FAILED;
            }
            for i in 0..16 {
                if WATCH_SLOTS[i] == 0 {
                    WATCH_SLOTS[i] = h;
                    return (i + 1) as i32;
                }
            }
            let _ = FindCloseChangeNotification(h);
            OS_FAILED
        }
        1 => {
            let idx = (wh - 1) as usize;
            if idx >= 16 || WATCH_SLOTS[idx] == 0 {
                return INVALID_HANDLE;
            }
            let (mslot, _idx) = match find_mem_slot(reg) {
                Ok(s) => s,
                Err(e) => return e,
            };
            let w = WaitForSingleObject(WATCH_SLOTS[idx], 0);
            if w == 0 {
                let _ = FindNextChangeNotification(WATCH_SLOTS[idx]);
                let msg = b"changed";
                let n = msg.len().min((*mslot).logical_len as usize);
                copy_nonoverlapping(msg.as_ptr(), (*mslot).address as *mut u8, n);
                n as i32
            } else {
                0
            }
        }
        2 => {
            let idx = (wh - 1) as usize;
            if idx >= 16 || WATCH_SLOTS[idx] == 0 {
                return INVALID_HANDLE;
            }
            let _ = FindCloseChangeNotification(WATCH_SLOTS[idx]);
            WATCH_SLOTS[idx] = 0;
            0
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sys_info_str(kind: i32, reg: i32, max_len: i32) -> i32 {
    if max_len < 0 || max_len > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if (max_len as u64) > (*mslot).logical_len {
        return INVALID_BOUNDS;
    }
    let dst = core::slice::from_raw_parts_mut((*mslot).address as *mut u8, max_len as usize);
    match kind {
        0 => {
            let s = b"windows";
            let n = s.len().min(dst.len());
            dst[..n].copy_from_slice(&s[..n]);
            n as i32
        }
        1 => {
            let s = b"x86_64";
            let n = s.len().min(dst.len());
            dst[..n].copy_from_slice(&s[..n]);
            n as i32
        }
        2 => {
            let mut w16 = [0u16; 256];
            let mut sz = 256u32;
            if GetComputerNameExW(0, w16.as_mut_ptr(), &mut sz) == 0 {
                return OS_FAILED;
            }
            w16_to_utf8(&w16[..sz as usize], dst) as i32
        }
        3 => {
            let mut w16 = [0u16; 320];
            let sz = GetModuleFileNameW(0, w16.as_mut_ptr(), 320);
            if sz == 0 {
                return OS_FAILED;
            }
            w16_to_utf8(&w16[..sz as usize], dst) as i32
        }
        4 => {
            let blk = GetEnvironmentStringsW();
            if blk.is_null() {
                return OS_FAILED;
            }
            let mut p = blk;
            let mut pos = 0usize;
            while *p != 0 {
                let mut eq = 0usize;
                let mut len = 0usize;
                while *p.add(len) != 0 {
                    if eq == 0 && *p.add(len) == b'=' as u16 {
                        eq = len;
                    }
                    len += 1;
                }
                if eq > 0 && pos < dst.len() {
                    if pos > 0 && pos < dst.len() {
                        dst[pos] = b'\n';
                        pos += 1;
                    }
                    let kslice = core::slice::from_raw_parts(p, eq);
                    pos += w16_to_utf8(kslice, &mut dst[pos..]);
                }
                p = p.add(len + 1);
            }
            let _ = FreeEnvironmentStringsW(blk);
            pos as i32
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sys_info_i32(kind: i32) -> i32 {
    match kind {
        0 | 1 => {
            let mut si = core::mem::zeroed::<SystemInfo>();
            GetSystemInfo(&mut si as *mut SystemInfo as *mut u8);
            if kind == 0 {
                (si.num_cpus as i32).max(1)
            } else {
                (si.page_size as i32).max(4096)
            }
        }
        2 => {
            let mut tzi = core::mem::zeroed::<TzInfo>();
            let mode = GetTimeZoneInformation(&mut tzi);
            let extra = if mode == 2 { tzi.dst_bias } else { tzi.std_bias };
            -(tzi.bias + extra) * 60
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_open(path_ptr: *const u8, path_len: i32) -> i32 {
    if path_ptr.is_null() || path_len <= 0 || path_len > 250 {
        return INVALID_VALUE;
    }
    let path = core::slice::from_raw_parts(path_ptr, path_len as usize);
    if path.contains(&0) {
        return INVALID_VALUE;
    }
    let mut cstr = [0u8; 256];
    cstr[..path.len()].copy_from_slice(path);
    cstr[path.len()] = 0;
    let h = LoadLibraryA(cstr.as_ptr());
    if h == 0 {
        return OS_FAILED;
    }
    for i in 0..16 {
        if DL_LIBS[i] == 0 {
            DL_LIBS[i] = h;
            return (i + 1) as i32;
        }
    }
    let _ = FreeLibrary(h);
    OS_FAILED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_sym(dh: i32, name_ptr: *const u8, name_len: i32) -> i32 {
    let idx = (dh - 1) as usize;
    if idx >= 16 || DL_LIBS[idx] == 0 {
        return INVALID_HANDLE;
    }
    if name_ptr.is_null() || name_len <= 0 || name_len > 250 {
        return INVALID_VALUE;
    }
    let name = core::slice::from_raw_parts(name_ptr, name_len as usize);
    if name.contains(&0) {
        return INVALID_VALUE;
    }
    let mut cstr = [0u8; 256];
    cstr[..name.len()].copy_from_slice(name);
    cstr[name.len()] = 0;
    let addr = GetProcAddress(DL_LIBS[idx], cstr.as_ptr()) as usize;
    if addr == 0 {
        return OS_FAILED;
    }
    for i in 0..32 {
        if DL_SYMS[i] == 0 {
            DL_SYMS[i] = addr;
            return (i + 1) as i32;
        }
    }
    OS_FAILED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_call(sh: i32, argc: i32, arg0: i32) -> i32 {
    let idx = (sh - 1) as usize;
    if idx >= 32 || DL_SYMS[idx] == 0 {
        return INVALID_HANDLE;
    }
    let p = DL_SYMS[idx];
    match argc {
        0 => {
            let f: unsafe extern "system" fn() -> i32 = core::mem::transmute(p);
            f()
        }
        1 => {
            let f: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(p);
            f(arg0)
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_close(dh: i32) -> i32 {
    let idx = (dh - 1) as usize;
    if idx >= 16 || DL_LIBS[idx] == 0 {
        return INVALID_HANDLE;
    }
    let h = DL_LIBS[idx];
    DL_LIBS[idx] = 0;
    if FreeLibrary(h) == 0 { OS_FAILED } else { 0 }
}
