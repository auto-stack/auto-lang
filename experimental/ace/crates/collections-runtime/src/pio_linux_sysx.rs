//! PLAN-1243: Opt-in Linux x86_64 `std.fsx`, `std.info`, and `std.dl` primitives (`no_std`).

use core::ptr::copy_nonoverlapping;

use crate::linux_os::{is_errno, sc1, sc2, sc3, sc4, sc6};
use crate::pio_1147::{find_mem_slot, mn_pio_local_find_slot, KIND_FILE};

const INVALID_VALUE: i32 = -1;
const INVALID_BOUNDS: i32 = -2;
const INVALID_HANDLE: i32 = -3;
const OS_FAILED: i32 = -8;
const RETRY: i32 = -10;
const UNSUPPORTED: i32 = -99;
const MAX_CALL_BYTES: i32 = 65_536;

const AT_FDCWD: usize = (-100isize) as usize;
const AT_SYMLINK_NOFOLLOW: usize = 0x100;

const SYS_READ: isize = 0;
const SYS_CLOSE: isize = 3;
const SYS_FSTAT: isize = 5;
const SYS_POLL: isize = 7;
const SYS_MMAP: isize = 9;
const SYS_MUNMAP: isize = 11;
const SYS_UNAME: isize = 63;
const SYS_FLOCK: isize = 73;
const SYS_SCHED_GETAFFINITY: isize = 204;
const SYS_INOTIFY_ADD_WATCH: isize = 254;
const SYS_OPENAT: isize = 257;
const SYS_NEWFSTATAT: isize = 262;
const SYS_LINKAT: isize = 265;
const SYS_SYMLINKAT: isize = 266;
const SYS_READLINKAT: isize = 267;
const SYS_FCHMODAT: isize = 268;
const SYS_UTIMENSAT: isize = 280;
const SYS_INOTIFY_INIT1: isize = 294;

const PROT_READ: usize = 1;
const MAP_PRIVATE: usize = 2;
const IN_NONBLOCK: usize = 0x800;
const IN_CLOEXEC: usize = 0x80000;
const IN_CREATE: usize = 0x100;
const IN_MODIFY: usize = 0x2;
const IN_DELETE: usize = 0x200;

#[repr(C)]
struct LinuxStat {
    raw: [u8; 144],
}

impl LinuxStat {
    fn mode(&self) -> u32 {
        u32::from_le_bytes([self.raw[24], self.raw[25], self.raw[26], self.raw[27]])
    }
    fn size(&self) -> i64 {
        i64::from_le_bytes([
            self.raw[48],
            self.raw[49],
            self.raw[50],
            self.raw[51],
            self.raw[52],
            self.raw[53],
            self.raw[54],
            self.raw[55],
        ])
    }
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[derive(Copy, Clone)]
struct LnxMmapSlot {
    active: bool,
    addr: usize,
    len: usize,
}

static mut LNX_MMAP: [LnxMmapSlot; 16] = [LnxMmapSlot {
    active: false,
    addr: 0,
    len: 0,
}; 16];

static mut LNX_WATCH: [i32; 16] = [-1; 16];

unsafe fn to_cstr(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    if src.is_empty() || src.len() >= dst.len() || src.contains(&0) {
        return None;
    }
    dst[..src.len()].copy_from_slice(src);
    dst[src.len()] = 0;
    Some(src.len())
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
    let mut ca = [0u8; 512];
    if to_cstr(a, &mut ca).is_none() {
        return INVALID_VALUE;
    }
    if op == 0 || op == 1 {
        if b_ptr.is_null() || b_len <= 0 {
            return INVALID_VALUE;
        }
        let b = core::slice::from_raw_parts(b_ptr, b_len as usize);
        let mut cb = [0u8; 512];
        if to_cstr(b, &mut cb).is_none() {
            return INVALID_VALUE;
        }
        if op == 0 {
            let r = crate::linux_os::sc6(
                SYS_LINKAT,
                AT_FDCWD,
                ca.as_ptr() as usize,
                AT_FDCWD,
                cb.as_ptr() as usize,
                0,
                0,
            );
            if is_errno(r) { OS_FAILED } else { 0 }
        } else {
            let r = sc3(
                SYS_SYMLINKAT,
                ca.as_ptr() as usize,
                AT_FDCWD,
                cb.as_ptr() as usize,
            );
            if is_errno(r) { OS_FAILED } else { 0 }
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
        let r = sc4(
            SYS_READLINKAT,
            AT_FDCWD,
            ca.as_ptr() as usize,
            (*mslot).address,
            max_len as usize,
        );
        if is_errno(r) { OS_FAILED } else { r as i32 }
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
    let mut cp = [0u8; 512];
    if to_cstr(path, &mut cp).is_none() {
        return INVALID_VALUE;
    }
    match op {
        0 => {
            let mut st = LinuxStat { raw: [0; 144] };
            let r = sc4(
                SYS_NEWFSTATAT,
                AT_FDCWD,
                cp.as_ptr() as usize,
                &mut st as *mut LinuxStat as usize,
                AT_SYMLINK_NOFOLLOW,
            );
            if is_errno(r) {
                let e = -r;
                if e == 2 || e == 20 {
                    return 0;
                }
                return OS_FAILED;
            }
            let fmt = st.mode() & 0o170000;
            if fmt == 0o120000 {
                3
            } else if fmt == 0o040000 {
                2
            } else {
                1
            }
        }
        1 | 2 => {
            let mode = if op == 1 {
                if arg1 != 0 { 0o444 } else { 0o644 }
            } else {
                arg1 as usize
            };
            let r = sc4(SYS_FCHMODAT, AT_FDCWD, cp.as_ptr() as usize, mode, 0);
            if is_errno(r) { OS_FAILED } else { 0 }
        }
        3 => {
            let ms = ((arg2 as u32 as u64) << 32) | (arg1 as u32 as u64);
            let sec = (ms / 1000) as i64;
            let nsec = ((ms % 1000) * 1_000_000) as i64;
            let ts: [i64; 4] = [sec, nsec, sec, nsec];
            let r = sc4(SYS_UTIMENSAT, AT_FDCWD, cp.as_ptr() as usize, ts.as_ptr() as usize, 0);
            if is_errno(r) { OS_FAILED } else { 0 }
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
    let fd = (*(fslot as *mut crate::pio_1147::PioRecord)).address;
    let how: usize = if op == 1 {
        8 // LOCK_UN
    } else if op == 0 {
        let mut h = if (flags & 1) != 0 { 2usize } else { 1usize };
        if (flags & 2) != 0 {
            h |= 4; // LOCK_NB
        }
        h
    } else {
        return INVALID_VALUE;
    };
    let r = sc2(SYS_FLOCK, fd, how);
    if is_errno(r) {
        let e = -r;
        if e == 11 {
            return RETRY;
        }
        return OS_FAILED;
    }
    0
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
    let mut cp = [0u8; 512];
    if to_cstr(path, &mut cp).is_none() {
        return INVALID_VALUE;
    }
    let fd = sc4(SYS_OPENAT, AT_FDCWD, cp.as_ptr() as usize, 0x80000, 0);
    if is_errno(fd) {
        return OS_FAILED;
    }
    let mut st = LinuxStat { raw: [0; 144] };
    let sr = sc2(SYS_FSTAT, fd as usize, &mut st as *mut LinuxStat as usize);
    if is_errno(sr) || st.size() <= 0 {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return OS_FAILED;
    }
    let cap = if max_len <= 0 { 1 << 20 } else { (max_len as usize).min(4 << 20) };
    let map_len = (st.size() as usize).min(cap);
    let addr = sc6(SYS_MMAP, 0, map_len, PROT_READ, MAP_PRIVATE, fd as usize, 0);
    let _ = sc1(SYS_CLOSE, fd as usize);
    if is_errno(addr) {
        return OS_FAILED;
    }
    for i in 0..16 {
        if !LNX_MMAP[i].active {
            LNX_MMAP[i] = LnxMmapSlot {
                active: true,
                addr: addr as usize,
                len: map_len,
            };
            return (i + 1) as i32;
        }
    }
    let _ = sc2(SYS_MUNMAP, addr as usize, map_len);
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
    if idx >= 16 || !LNX_MMAP[idx].active {
        return INVALID_HANDLE;
    }
    let slot = LNX_MMAP[idx];
    match op {
        0 => slot.len as i32,
        1 => {
            if off < 0 || len < 0 || len > MAX_CALL_BYTES || (off as usize) > slot.len {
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
            copy_nonoverlapping((slot.addr as *const u8).add(off as usize), (*mslot).address as *mut u8, n);
            n as i32
        }
        2 => {
            let _ = sc2(SYS_MUNMAP, slot.addr, slot.len);
            LNX_MMAP[idx].active = false;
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
            let mut cp = [0u8; 512];
            if to_cstr(path, &mut cp).is_none() {
                return INVALID_VALUE;
            }
            let fd = sc1(SYS_INOTIFY_INIT1, IN_NONBLOCK | IN_CLOEXEC);
            if is_errno(fd) {
                return OS_FAILED;
            }
            let wd = sc3(
                SYS_INOTIFY_ADD_WATCH,
                fd as usize,
                cp.as_ptr() as usize,
                IN_CREATE | IN_MODIFY | IN_DELETE,
            );
            if is_errno(wd) {
                let _ = sc1(SYS_CLOSE, fd as usize);
                return OS_FAILED;
            }
            for i in 0..16 {
                if LNX_WATCH[i] < 0 {
                    LNX_WATCH[i] = fd as i32;
                    return (i + 1) as i32;
                }
            }
            let _ = sc1(SYS_CLOSE, fd as usize);
            OS_FAILED
        }
        1 => {
            let idx = (wh - 1) as usize;
            if idx >= 16 || LNX_WATCH[idx] < 0 {
                return INVALID_HANDLE;
            }
            let (mslot, _idx) = match find_mem_slot(reg) {
                Ok(s) => s,
                Err(e) => return e,
            };
            let fd = LNX_WATCH[idx];
            let mut pfd = PollFd {
                fd,
                events: 1,
                revents: 0,
            };
            let pr = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, 0);
            if pr <= 0 {
                return 0;
            }
            let mut ev = [0u8; 512];
            let r = sc3(SYS_READ, fd as usize, ev.as_mut_ptr() as usize, ev.len());
            if is_errno(r) || r <= 0 {
                return 0;
            }
            let msg = b"changed";
            let n = msg.len().min((*mslot).logical_len as usize);
            copy_nonoverlapping(msg.as_ptr(), (*mslot).address as *mut u8, n);
            n as i32
        }
        2 => {
            let idx = (wh - 1) as usize;
            if idx >= 16 || LNX_WATCH[idx] < 0 {
                return INVALID_HANDLE;
            }
            let _ = sc1(SYS_CLOSE, LNX_WATCH[idx] as usize);
            LNX_WATCH[idx] = -1;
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
            let s = b"linux";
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
            let mut uts = [0u8; 390];
            if is_errno(sc1(SYS_UNAME, uts.as_mut_ptr() as usize)) {
                return OS_FAILED;
            }
            let mut len = 0usize;
            while len < 65 && uts[65 + len] != 0 {
                len += 1;
            }
            let n = len.min(dst.len());
            dst[..n].copy_from_slice(&uts[65..65 + n]);
            n as i32
        }
        3 => {
            let p = b"/proc/self/exe\0";
            let r = sc4(SYS_READLINKAT, AT_FDCWD, p.as_ptr() as usize, dst.as_ptr() as usize, dst.len());
            if is_errno(r) { OS_FAILED } else { r as i32 }
        }
        4 => {
            let p = b"/proc/self/environ\0";
            let fd = sc4(SYS_OPENAT, AT_FDCWD, p.as_ptr() as usize, 0x80000, 0);
            if is_errno(fd) {
                return OS_FAILED;
            }
            let mut buf = [0u8; 2048];
            let r = sc3(SYS_READ, fd as usize, buf.as_mut_ptr() as usize, buf.len());
            let _ = sc1(SYS_CLOSE, fd as usize);
            if is_errno(r) || r <= 0 {
                return 0;
            }
            let raw = &buf[..r as usize];
            let mut pos = 0usize;
            let mut i = 0usize;
            while i < raw.len() {
                let start = i;
                let mut eq = None;
                while i < raw.len() && raw[i] != 0 {
                    if eq.is_none() && raw[i] == b'=' {
                        eq = Some(i);
                    }
                    i += 1;
                }
                if let Some(e) = eq {
                    if pos > 0 && pos < dst.len() {
                        dst[pos] = b'\n';
                        pos += 1;
                    }
                    let klen = (e - start).min(dst.len().saturating_sub(pos));
                    dst[pos..pos + klen].copy_from_slice(&raw[start..start + klen]);
                    pos += klen;
                }
                i += 1;
            }
            pos as i32
        }
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sys_info_i32(kind: i32) -> i32 {
    match kind {
        0 => {
            let mut mask = [0u8; 128];
            let r = sc3(SYS_SCHED_GETAFFINITY, 0, mask.len(), mask.as_mut_ptr() as usize);
            if is_errno(r) {
                return 1;
            }
            let mut cnt = 0i32;
            for &b in &mask[..r as usize] {
                cnt += b.count_ones() as i32;
            }
            cnt.max(1)
        }
        1 => 4096,
        2 => 0,
        _ => INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_open(_path_ptr: *const u8, _path_len: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_sym(_dh: i32, _name_ptr: *const u8, _name_len: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_call(_sh: i32, _argc: i32, _arg0: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dl_close(_dh: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_open(_path_ptr: *const u8, _path_len: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_close(_conn: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_exec(_conn: i32, _sql_ptr: *const u8, _sql_len: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_prepare(_conn: i32, _sql_ptr: *const u8, _sql_len: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_int(_stmt: i32, _idx: i32, _val: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_text(
    _val_ptr: *const u8,
    _val_len: i32,
    _stmt: i32,
    _idx: i32,
) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_null(_stmt: i32, _idx: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_step(_stmt: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_count(_stmt: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_type(_stmt: i32, _col: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_int(_stmt: i32, _col: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_text_into(
    _stmt: i32,
    _col: i32,
    _reg: i32,
    _off: i32,
    _cap: i32,
) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_reset(_stmt: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_finalize(_stmt: i32) -> i32 {
    UNSUPPORTED
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_last_error_into(
    _conn: i32,
    _reg: i32,
    _off: i32,
    _cap: i32,
) -> i32 {
    UNSUPPORTED
}
