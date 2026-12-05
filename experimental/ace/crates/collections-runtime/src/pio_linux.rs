//! PLAN-1063: Ordinary AC Linux (`x86_64-unknown-linux-musl`, `#![no_std]`)
//! implementations of the ACE platform file, directory, env, clock, entropy,
//! and process operations using raw x86_64 Linux syscalls + `mn-platform-shim`
//! ledger hooks (`mn_pio_state_address`, `mn_pio_local_find_slot`,
//! `mn_pio_local_alloc_slot`). Zero libc/CRT.

use core::ptr::{addr_of_mut, copy_nonoverlapping, read_unaligned, write, write_bytes};

use crate::linux_os::{is_errno, sc0, sc1, sc2, sc3, sc4, sc6};
use crate::pio_1147::{
    charge_file_budget, find_mem_slot, mn_pio_local_alloc_slot, mn_pio_local_find_slot,
    mn_pio_state_address, read_w16_path, same_parent_dir, PioRecord, ERR_BUDGET,
    ERR_INVALID_BOUNDS, ERR_INVALID_HANDLE, ERR_INVALID_VALUE, ERR_OS_FAILED, ERR_TIMEOUT,
    ERR_UNSUPPORTED, KIND_DIR, KIND_FILE, KIND_PROC, MAX_PLATFORM_CALL_BYTES,
    MAX_PLATFORM_RUN_BYTES, W16_DST, W16_SRC,
};

const ERR_WRONG_ORIGIN: i32 = -3;

const SYS_READ: isize = 0;
const SYS_WRITE: isize = 1;
const SYS_CLOSE: isize = 3;
const SYS_FSTAT: isize = 5;
const SYS_POLL: isize = 7;
const SYS_LSEEK: isize = 8;
const SYS_MMAP: isize = 9;
const SYS_MUNMAP: isize = 11;
const SYS_RT_SIGACTION: isize = 13;
const SYS_IOCTL: isize = 16;
const SYS_NANOSLEEP: isize = 35;
const SYS_GETPID: isize = 39;
const SYS_FORK: isize = 57;
const SYS_EXECVE: isize = 59;
const SYS_WAIT4: isize = 61;
const SYS_KILL: isize = 62;
const SYS_GETCWD: isize = 79;
const SYS_CHDIR: isize = 80;
const SYS_FSYNC: isize = 74;
const SYS_SETPGID: isize = 109;
const SYS_GETDENTS64: isize = 217;
const SYS_CLOCK_GETTIME: isize = 228;
const SYS_EXIT_GROUP: isize = 231;
const SYS_OPENAT: isize = 257;
const SYS_MKDIRAT: isize = 258;
const SYS_UNLINKAT: isize = 263;
const SYS_RENAMEAT: isize = 264;
const SYS_LINKAT: isize = 265;
const SYS_READLINKAT: isize = 267;
const SYS_DUP2: isize = 33;
const SYS_PIPE2: isize = 293;
const SYS_GETRANDOM: isize = 318;

const AT_FDCWD: usize = (-100isize) as usize;
const AT_REMOVEDIR: usize = 0x200;

const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_RDWR: i32 = 2;
const O_CREAT: i32 = 0o100;
const O_EXCL: i32 = 0o200;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_DIRECTORY: i32 = 0o200000;
const O_CLOEXEC: i32 = 0o2000000;
const O_PATH: i32 = 0o10000000;

const POLLIN: i16 = 0x1;
const POLLOUT: i16 = 0x4;
const FIONREAD: usize = 0x541B;
const PROT_RW: usize = 0x3;
const MAP_PRIVATE_ANON: usize = 0x22;

const MAX_PATH_BYTES: usize = 4096;

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

static mut PATH_BUF_A: [u8; MAX_PATH_BYTES + 1] = [0u8; MAX_PATH_BYTES + 1];
static mut PATH_BUF_B: [u8; MAX_PATH_BYTES + 1] = [0u8; MAX_PATH_BYTES + 1];
static mut ENV_RAW_BUF: [u8; 65536] = [0u8; 65536];

const MAX_ENV_OVERRIDES: usize = 64;
#[derive(Clone, Copy)]
struct EnvOverride {
    active: u8,
    removed: u8,
    klen: u16,
    vlen: u16,
    key: [u8; 256],
    val: [u8; 1024],
}
const EMPTY_ENV_OVR: EnvOverride = EnvOverride {
    active: 0,
    removed: 0,
    klen: 0,
    vlen: 0,
    key: [0u8; 256],
    val: [0u8; 1024],
};
static mut ENV_OVERRIDES: [EnvOverride; MAX_ENV_OVERRIDES] = [EMPTY_ENV_OVR; MAX_ENV_OVERRIDES];

#[inline]
unsafe fn set_last_err(errno: u32) -> i32 {
    let header = mn_pio_state_address();
    (*header).last_os_error = if errno == 0 { 5 } else { errno as i32 };
    ERR_OS_FAILED
}

#[inline]
unsafe fn clear_last_err() {
    let header = mn_pio_state_address();
    (*header).last_os_error = 0;
}

#[inline]
unsafe fn rec_last_hi_ptr(rec: *mut PioRecord) -> *mut i32 {
    (rec as *mut u8).add(44) as *mut i32
}

#[inline]
unsafe fn rec_proc_job_ptr(rec: *mut PioRecord) -> *mut i64 {
    (rec as *mut u8).add(48) as *mut i64
}

#[inline]
unsafe fn rec_proc_out_ptr(rec: *mut PioRecord) -> *mut i64 {
    (rec as *mut u8).add(56) as *mut i64
}

#[inline]
unsafe fn rec_proc_err_ptr(rec: *mut PioRecord) -> *mut i64 {
    (rec as *mut u8).add(64) as *mut i64
}

#[inline]
unsafe fn rec_proc_in_ptr(rec: *mut PioRecord) -> *mut i64 {
    (rec as *mut u8).add(72) as *mut i64
}

#[inline]
unsafe fn rec_dir_pos_ptr(rec: *mut PioRecord) -> *mut i32 {
    (rec as *mut u8).add(72) as *mut i32
}

#[inline]
unsafe fn rec_dir_len_ptr(rec: *mut PioRecord) -> *mut i32 {
    (rec as *mut u8).add(76) as *mut i32
}

#[inline]
unsafe fn rec_stream_id_ptr(rec: *mut PioRecord) -> *mut i32 {
    (rec as *mut u8).add(40) as *mut i32
}

unsafe fn copy_c_path(ptr: *const u8, len: i32, dst: &mut [u8; MAX_PATH_BYTES + 1]) -> Result<usize, i32> {
    if ptr.is_null() || len <= 0 || (len as usize) > MAX_PATH_BYTES {
        return Err(ERR_INVALID_BOUNDS);
    }
    let n = len as usize;
    let slice = core::slice::from_raw_parts(ptr, n);
    if slice.contains(&0) {
        return Err(ERR_INVALID_VALUE);
    }
    copy_nonoverlapping(ptr, dst.as_mut_ptr(), n);
    dst[n] = 0;
    Ok(n)
}

unsafe fn utf16_to_utf8_buf(units: &[u16], out: &mut [u8]) -> Result<usize, i32> {
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < units.len() {
        let u = units[i] as u32;
        if u == 0 {
            return Err(ERR_INVALID_VALUE);
        }
        let cp = if (0xD800..=0xDBFF).contains(&u) {
            if i + 1 >= units.len() {
                return Err(ERR_INVALID_VALUE);
            }
            let lo = units[i + 1] as u32;
            if !(0xDC00..=0xDFFF).contains(&lo) {
                return Err(ERR_INVALID_VALUE);
            }
            i += 2;
            0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00)
        } else if (0xDC00..=0xDFFF).contains(&u) {
            return Err(ERR_INVALID_VALUE);
        } else {
            i += 1;
            u
        };
        if cp < 0x80 {
            if pos + 1 >= out.len() {
                return Err(ERR_INVALID_BOUNDS);
            }
            out[pos] = cp as u8;
            pos += 1;
        } else if cp < 0x800 {
            if pos + 2 >= out.len() {
                return Err(ERR_INVALID_BOUNDS);
            }
            out[pos] = (0xC0 | (cp >> 6)) as u8;
            out[pos + 1] = (0x80 | (cp & 0x3F)) as u8;
            pos += 2;
        } else if cp < 0x10000 {
            if pos + 3 >= out.len() {
                return Err(ERR_INVALID_BOUNDS);
            }
            out[pos] = (0xE0 | (cp >> 12)) as u8;
            out[pos + 1] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
            out[pos + 2] = (0x80 | (cp & 0x3F)) as u8;
            pos += 3;
        } else {
            if pos + 4 >= out.len() {
                return Err(ERR_INVALID_BOUNDS);
            }
            out[pos] = (0xF0 | (cp >> 18)) as u8;
            out[pos + 1] = (0x80 | ((cp >> 12) & 0x3F)) as u8;
            out[pos + 2] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
            out[pos + 3] = (0x80 | (cp & 0x3F)) as u8;
            pos += 4;
        }
    }
    out[pos] = 0;
    Ok(pos)
}

unsafe fn clock_ms(clk_id: isize) -> Result<i64, u32> {
    let mut ts = [0i64; 2];
    let ret = sc2(SYS_CLOCK_GETTIME, clk_id as usize, ts.as_mut_ptr() as usize);
    if is_errno(ret) {
        return Err((-ret) as u32);
    }
    Ok(ts[0].saturating_mul(1000) + ts[1] / 1_000_000)
}

fn map_open_flags(flags: i32) -> i32 {
    let mut native = if flags & 2 != 0 || flags & 32 != 0 {
        if flags & 1 != 0 {
            O_RDWR
        } else {
            O_WRONLY
        }
    } else {
        O_RDONLY
    };
    if flags & 4 != 0 {
        native |= O_CREAT;
    }
    if flags & 8 != 0 {
        native |= O_TRUNC;
    }
    if flags & 16 != 0 {
        native |= O_EXCL;
    }
    if flags & 32 != 0 {
        native |= O_APPEND;
    }
    native | O_CLOEXEC
}

// ---- Basic stdin / file / dir / path ops ------------------------------------

#[no_mangle]
pub unsafe extern "system" fn mn_pio_stdin() -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_io_stdin_read_some(region: i32, off: i32, len: i32) -> i32 {
    if !(0..=MAX_PLATFORM_CALL_BYTES).contains(&len) {
        return ERR_BUDGET;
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
    if (*header).read_total + (len as i64) > MAX_PLATFORM_RUN_BYTES {
        return ERR_BUDGET;
    }
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    loop {
        let n = sc3(SYS_READ, 0, ptr as usize, len as usize);
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        (*header).read_total += n as i64;
        clear_last_err();
        return n as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_open_bytes(path: *const u8, len: i32, flags: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let native_flags = map_open_flags(flags);
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        pb.as_ptr() as usize,
        native_flags as usize,
        0o666,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    clear_last_err();
    mn_pio_local_alloc_slot(KIND_FILE, fd as usize, 0, 0, 0)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_read_some(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(fslot as *const PioRecord)).address;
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
    let in_xfer = match charge_file_budget(len, false) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    let header = mn_pio_state_address();
    loop {
        let n = sc3(SYS_READ, fd, ptr as usize, len as usize);
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        if !in_xfer {
            (*header).read_total += n as i64;
        }
        clear_last_err();
        return n as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_write_some(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(fslot as *const PioRecord)).address;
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
    let in_xfer = match charge_file_budget(len, true) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let ptr = ((*mslot).address as *const u8).add(off as usize);
    let header = mn_pio_state_address();
    loop {
        let n = sc3(SYS_WRITE, fd, ptr as usize, len as usize);
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        if !in_xfer {
            (*header).written_total += n as i64;
        }
        clear_last_err();
        return n as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_read_some_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = (((deadline_hi as u32) as u64) << 32 | ((deadline_lo as u32) as u64)) as i64;
    if deadline_ms < 0 {
        return ERR_INVALID_VALUE;
    }
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(fslot as *const PioRecord)).address;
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
    let in_xfer = match charge_file_budget(len, false) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    let header = mn_pio_state_address();
    loop {
        let now = match clock_ms(1) {
            Ok(t) => t,
            Err(e) => return set_last_err(e),
        };
        if now >= deadline_ms {
            return ERR_TIMEOUT;
        }
        let slice_ms = (deadline_ms - now).min(50) as i32;
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLIN,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, slice_ms as usize);
        if is_errno(pret) {
            let e = (-pret) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        if pret == 0 {
            continue;
        }
        let n = sc3(SYS_READ, fd, ptr as usize, len as usize);
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 || e == 11 {
                continue;
            }
            return set_last_err(e);
        }
        if !in_xfer {
            (*header).read_total += n as i64;
        }
        clear_last_err();
        return n as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_write_some_deadline(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    deadline_lo: i32,
    deadline_hi: i32,
) -> i32 {
    let deadline_ms = (((deadline_hi as u32) as u64) << 32 | ((deadline_lo as u32) as u64)) as i64;
    if deadline_ms < 0 {
        return ERR_INVALID_VALUE;
    }
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(fslot as *const PioRecord)).address;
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
    let in_xfer = match charge_file_budget(len, true) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let ptr = ((*mslot).address as *const u8).add(off as usize);
    let header = mn_pio_state_address();
    loop {
        let now = match clock_ms(1) {
            Ok(t) => t,
            Err(e) => return set_last_err(e),
        };
        if now >= deadline_ms {
            return ERR_TIMEOUT;
        }
        let slice_ms = (deadline_ms - now).min(50) as i32;
        let mut pfd = PollFd {
            fd: fd as i32,
            events: POLLOUT,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, slice_ms as usize);
        if is_errno(pret) {
            let e = (-pret) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        if pret == 0 {
            continue;
        }
        let n = sc3(SYS_WRITE, fd, ptr as usize, len as usize);
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 || e == 11 {
                continue;
            }
            return set_last_err(e);
        }
        if !in_xfer {
            (*header).written_total += n as i64;
        }
        clear_last_err();
        return n as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_seek(
    handle: i32,
    origin: i32,
    lo: i32,
    hi: i32,
) -> i32 {
    if !(0..=2).contains(&origin) {
        return ERR_INVALID_VALUE;
    }
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(fslot as *const PioRecord)).address;
    let pos = (((hi as u32) as u64) << 32 | ((lo as u32) as u64)) as i64;
    let ret = sc3(SYS_LSEEK, fd, pos as usize, origin as usize);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_tell(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = fslot as *mut PioRecord;
    let ret = sc3(SYS_LSEEK, (*rec).address, 0, 1);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    let v = ret as u64;
    *rec_last_hi_ptr(rec) = (v >> 32) as i32;
    clear_last_err();
    v as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_hi(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    *rec_last_hi_ptr(fslot as *mut PioRecord)
}

unsafe fn fstat_raw(fd: usize, st: &mut [u8; 144]) -> Result<(), u32> {
    let ret = sc2(SYS_FSTAT, fd, st.as_mut_ptr() as usize);
    if is_errno(ret) {
        return Err((-ret) as u32);
    }
    Ok(())
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_size(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = fslot as *mut PioRecord;
    let mut st = [0u8; 144];
    if let Err(e) = fstat_raw((*rec).address, &mut st) {
        return set_last_err(e);
    }
    let size = read_unaligned(st.as_ptr().add(48) as *const u64);
    *rec_last_hi_ptr(rec) = (size >> 32) as i32;
    clear_last_err();
    size as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_mtime_ms(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = fslot as *mut PioRecord;
    let mut st = [0u8; 144];
    if let Err(e) = fstat_raw((*rec).address, &mut st) {
        return set_last_err(e);
    }
    let sec = read_unaligned(st.as_ptr().add(96) as *const i64);
    let nsec = read_unaligned(st.as_ptr().add(104) as *const i64);
    let ms = (sec.saturating_mul(1000) + nsec / 1_000_000) as u64;
    *rec_last_hi_ptr(rec) = (ms >> 32) as i32;
    clear_last_err();
    ms as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_flush(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let ret = sc1(SYS_FSYNC, (*(fslot as *const PioRecord)).address);
    if is_errno(ret) {
        let e = (-ret) as u32;
        if e != 22 && e != 29 {
            return set_last_err(e);
        }
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_close(handle: i32) -> i32 {
    let fslot = mn_pio_local_find_slot(handle, KIND_FILE);
    if fslot <= 0 {
        return if fslot < 0 { fslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = fslot as *mut PioRecord;
    let ret = sc1(SYS_CLOSE, (*rec).address);
    (*rec).released = 1;
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_path_attrs_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        pb.as_ptr() as usize,
        (O_PATH | O_CLOEXEC) as usize,
        0,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let mut st = [0u8; 144];
    let res = fstat_raw(fd as usize, &mut st);
    let _ = sc1(SYS_CLOSE, fd as usize);
    if let Err(e) = res {
        return set_last_err(e);
    }
    let mode = read_unaligned(st.as_ptr().add(24) as *const u32);
    let mut bits = 0i32;
    if mode & 0o170000 == 0o040000 {
        bits |= 1;
    }
    if mode & 0o222 == 0 {
        bits |= 2;
    }
    if mode & 0o170000 == 0o120000 {
        bits |= 4;
    }
    clear_last_err();
    bits
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_delete_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let ret = sc3(SYS_UNLINKAT, AT_FDCWD, pb.as_ptr() as usize, 0);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_create_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let ret = sc3(SYS_MKDIRAT, AT_FDCWD, pb.as_ptr() as usize, 0o755);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_delete_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let ret = sc3(SYS_UNLINKAT, AT_FDCWD, pb.as_ptr() as usize, AT_REMOVEDIR);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_replace_bytes(
    src: *const u8,
    slen: i32,
    dst: *const u8,
    dlen: i32,
) -> i32 {
    let sbuf = &mut *addr_of_mut!(PATH_BUF_A);
    let dbuf = &mut *addr_of_mut!(PATH_BUF_B);
    if let Err(e) = copy_c_path(src, slen, sbuf) {
        return e;
    }
    if let Err(e) = copy_c_path(dst, dlen, dbuf) {
        return e;
    }
    let ret = sc4(
        SYS_RENAMEAT,
        AT_FDCWD,
        sbuf.as_ptr() as usize,
        AT_FDCWD,
        dbuf.as_ptr() as usize,
    );
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_stage_register_w16(
    region: i32,
    off: i32,
    units: i32,
) -> i32 {
    let src_buf = &mut *addr_of_mut!(W16_SRC);
    if let Err(e) = read_w16_path(region, off, units, src_buf) {
        return e;
    }
    0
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
    let s8 = &mut *addr_of_mut!(PATH_BUF_A);
    let d8 = &mut *addr_of_mut!(PATH_BUF_B);
    if let Err(e) = utf16_to_utf8_buf(&src_buf[..src_len], s8) {
        return e;
    }
    if let Err(e) = utf16_to_utf8_buf(&dst_buf[..dst_len], d8) {
        return e;
    }
    if mode == 0 {
        let ret = sc4(
            SYS_RENAMEAT,
            AT_FDCWD,
            s8.as_ptr() as usize,
            AT_FDCWD,
            d8.as_ptr() as usize,
        );
        if is_errno(ret) {
            return set_last_err((-ret) as u32);
        }
    } else {
        let ret = sc5_linkat(s8.as_ptr(), d8.as_ptr());
        if is_errno(ret) {
            return set_last_err((-ret) as u32);
        }
        let uret = sc3(SYS_UNLINKAT, AT_FDCWD, s8.as_ptr() as usize, 0);
        if is_errno(uret) {
            return set_last_err((-uret) as u32);
        }
    }
    clear_last_err();
    0
}

#[inline]
unsafe fn sc5_linkat(src: *const u8, dst: *const u8) -> isize {
    sc6(
        SYS_LINKAT,
        AT_FDCWD,
        src as usize,
        AT_FDCWD,
        dst as usize,
        0,
        0,
    )
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_canonical_bytes(
    path: *const u8,
    len: i32,
    out_region: i32,
    cap: i32,
) -> i32 {
    if cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let (mslot, _) = match find_mem_slot(out_region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        pb.as_ptr() as usize,
        (O_PATH | O_CLOEXEC) as usize,
        0,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let mut pfd = [0u8; 32];
    let prefix = b"/proc/self/fd/";
    copy_nonoverlapping(prefix.as_ptr(), pfd.as_mut_ptr(), prefix.len());
    let mut pos = prefix.len();
    let mut n = fd as usize;
    let mut digits = [0u8; 20];
    let mut dc = 0usize;
    if n == 0 {
        digits[0] = b'0';
        dc = 1;
    } else {
        while n > 0 {
            digits[dc] = b'0' + (n % 10) as u8;
            dc += 1;
            n /= 10;
        }
    }
    while dc > 0 {
        dc -= 1;
        pfd[pos] = digits[dc];
        pos += 1;
    }
    pfd[pos] = 0;
    let ret = sc4(
        SYS_READLINKAT,
        AT_FDCWD,
        pfd.as_ptr() as usize,
        (*mslot).address,
        cap as usize,
    );
    let _ = sc1(SYS_CLOSE, fd as usize);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    ret as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_open_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        pb.as_ptr() as usize,
        (O_RDONLY | O_DIRECTORY | O_CLOEXEC) as usize,
        0,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    clear_last_err();
    mn_pio_local_alloc_slot(KIND_DIR, fd as usize, 0, 0, 0)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_fill_bytes(
    handle: i32,
    region: i32,
    cap: i32,
) -> i32 {
    if cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let dslot = mn_pio_local_find_slot(handle, KIND_DIR);
    if dslot <= 0 {
        return if dslot < 0 { dslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let fd = (*(dslot as *const PioRecord)).address;
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    loop {
        let ret = sc3(SYS_GETDENTS64, fd, (*mslot).address, cap as usize);
        if is_errno(ret) {
            let e = (-ret) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        clear_last_err();
        return ret as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_next_w16(
    handle: i32,
    region: i32,
    cap_units: i32,
) -> i32 {
    if cap_units <= 0 || cap_units > 4096 {
        return ERR_INVALID_BOUNDS;
    }
    let dslot = mn_pio_local_find_slot(handle, KIND_DIR);
    if dslot <= 0 {
        return if dslot < 0 { dslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = dslot as *mut PioRecord;
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (cap_units as u64) * 2 > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let mut dbuf = *rec_proc_out_ptr(rec) as usize;
    if dbuf == 0 {
        let p = sc6(SYS_MMAP, 0, 4096, PROT_RW, MAP_PRIVATE_ANON, (-1isize) as usize, 0);
        if is_errno(p) {
            return set_last_err((-p) as u32);
        }
        dbuf = p as usize;
        *rec_proc_out_ptr(rec) = dbuf as i64;
        *rec_dir_pos_ptr(rec) = 0;
        *rec_dir_len_ptr(rec) = 0;
        *rec_last_hi_ptr(rec) = 0;
    }
    loop {
        let mut pos = *rec_dir_pos_ptr(rec) as usize;
        let mut len = *rec_dir_len_ptr(rec) as usize;
        if pos + 19 > len {
            if *rec_last_hi_ptr(rec) != 0 {
                clear_last_err();
                return 0;
            }
            let ret = loop {
                let r = sc3(SYS_GETDENTS64, (*rec).address, dbuf, 4096);
                if is_errno(r) {
                    let e = (-r) as u32;
                    if e == 4 {
                        continue;
                    }
                    return set_last_err(e);
                }
                break r;
            };
            if ret == 0 {
                *rec_last_hi_ptr(rec) = 1;
                clear_last_err();
                return 0;
            }
            pos = 0;
            len = ret as usize;
            *rec_dir_pos_ptr(rec) = 0;
            *rec_dir_len_ptr(rec) = len as i32;
        }
        let bptr = dbuf as *const u8;
        let b0 = *bptr.add(pos + 16) as usize;
        let b1 = *bptr.add(pos + 17) as usize;
        let reclen = b0 | (b1 << 8);
        if reclen < 19 || pos + reclen > len {
            *rec_dir_pos_ptr(rec) = len as i32;
            continue;
        }
        let start = pos + 19;
        let stop = pos + reclen;
        let mut end = start;
        while end < stop && *bptr.add(end) != 0 {
            end += 1;
        }
        *rec_dir_pos_ptr(rec) = stop as i32;
        let name = core::slice::from_raw_parts(bptr.add(start), end - start);
        if name.is_empty() || name == b"." || name == b".." {
            continue;
        }
        let Ok(s) = core::str::from_utf8(name) else {
            return set_last_err(84);
        };
        let out_ptr = (*mslot).address as *mut u8;
        let mut written = 0usize;
        for u in s.encode_utf16() {
            if written >= cap_units as usize {
                return ERR_INVALID_BOUNDS;
            }
            write(out_ptr.add(written * 2), (u & 0xFF) as u8);
            write(out_ptr.add(written * 2 + 1), (u >> 8) as u8);
            written += 1;
        }
        clear_last_err();
        return written as i32;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_close(handle: i32) -> i32 {
    let dslot = mn_pio_local_find_slot(handle, KIND_DIR);
    if dslot <= 0 {
        return if dslot < 0 { dslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = dslot as *mut PioRecord;
    let dbuf = *rec_proc_out_ptr(rec) as usize;
    if dbuf != 0 {
        let _ = sc2(SYS_MUNMAP, dbuf, 4096);
        *rec_proc_out_ptr(rec) = 0;
    }
    let ret = sc1(SYS_CLOSE, (*rec).address);
    (*rec).released = 1;
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

// ---- Env --------------------------------------------------------------------

unsafe fn read_proc_environ_into(buf: &mut [u8]) -> Result<usize, u32> {
    let path = b"/proc/self/environ\0";
    let fd = sc4(SYS_OPENAT, AT_FDCWD, path.as_ptr() as usize, O_RDONLY as usize, 0);
    if is_errno(fd) {
        return Err((-fd) as u32);
    }
    let mut filled = 0usize;
    while filled < buf.len() {
        let n = sc3(
            SYS_READ,
            fd as usize,
            buf.as_mut_ptr().add(filled) as usize,
            buf.len() - filled,
        );
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            let _ = sc1(SYS_CLOSE, fd as usize);
            return Err(e);
        }
        if n == 0 {
            break;
        }
        filled += n as usize;
    }
    let _ = sc1(SYS_CLOSE, fd as usize);
    Ok(filled)
}

unsafe fn find_env_override(key: &[u8]) -> Option<usize> {
    let ovrs = &*addr_of_mut!(ENV_OVERRIDES);
    for (i, e) in ovrs.iter().enumerate() {
        if e.active != 0 && (e.klen as usize) == key.len() && &e.key[..key.len()] == key {
            return Some(i);
        }
    }
    None
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_env_set_w16(
    kreg: i32,
    koff: i32,
    kunits: i32,
    vreg: i32,
    voff: i32,
    vunits: i32,
) -> i32 {
    let kbuf = &mut *addr_of_mut!(W16_SRC);
    let klen_u = match read_w16_path(kreg, koff, kunits, kbuf) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let mut k8 = [0u8; 256];
    let Ok(kn) = utf16_to_utf8_buf(&kbuf[..klen_u], &mut k8) else {
        return ERR_INVALID_BOUNDS;
    };
    if kn == 0 || k8[..kn].contains(&b'=') {
        return ERR_INVALID_VALUE;
    }
    let mut v8 = [0u8; 1024];
    let vn = if vunits == 0 {
        0
    } else {
        let vbuf = &mut *addr_of_mut!(W16_DST);
        let vlen_u = match read_w16_path(vreg, voff, vunits, vbuf) {
            Ok(n) => n,
            Err(e) => return e,
        };
        match utf16_to_utf8_buf(&vbuf[..vlen_u], &mut v8) {
            Ok(n) => n,
            Err(e) => return e,
        }
    };
    let ovrs = &mut *addr_of_mut!(ENV_OVERRIDES);
    let idx = if let Some(i) = find_env_override(&k8[..kn]) {
        i
    } else if let Some(i) = ovrs.iter().position(|e| e.active == 0) {
        i
    } else {
        return ERR_BUDGET;
    };
    ovrs[idx].active = 1;
    ovrs[idx].removed = 0;
    ovrs[idx].klen = kn as u16;
    ovrs[idx].vlen = vn as u16;
    ovrs[idx].key[..kn].copy_from_slice(&k8[..kn]);
    ovrs[idx].val[..vn].copy_from_slice(&v8[..vn]);
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_env_remove_w16(kreg: i32, koff: i32, kunits: i32) -> i32 {
    let kbuf = &mut *addr_of_mut!(W16_SRC);
    let klen_u = match read_w16_path(kreg, koff, kunits, kbuf) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let mut k8 = [0u8; 256];
    let Ok(kn) = utf16_to_utf8_buf(&kbuf[..klen_u], &mut k8) else {
        return ERR_INVALID_BOUNDS;
    };
    if kn == 0 || k8[..kn].contains(&b'=') {
        return ERR_INVALID_VALUE;
    }
    let ovrs = &mut *addr_of_mut!(ENV_OVERRIDES);
    let idx = if let Some(i) = find_env_override(&k8[..kn]) {
        i
    } else if let Some(i) = ovrs.iter().position(|e| e.active == 0) {
        i
    } else {
        return ERR_BUDGET;
    };
    ovrs[idx].active = 1;
    ovrs[idx].removed = 1;
    ovrs[idx].klen = kn as u16;
    ovrs[idx].vlen = 0;
    ovrs[idx].key[..kn].copy_from_slice(&k8[..kn]);
    clear_last_err();
    0
}

unsafe fn build_merged_environ(out: *mut u8, cap: usize) -> Result<usize, u32> {
    let raw = &mut *addr_of_mut!(ENV_RAW_BUF);
    let rlen = read_proc_environ_into(raw)?;
    let ovrs = &*addr_of_mut!(ENV_OVERRIDES);
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < rlen {
        let mut end = i;
        while end < rlen && raw[end] != 0 {
            end += 1;
        }
        let entry = &raw[i..end];
        i = end + 1;
        if entry.is_empty() {
            continue;
        }
        if let Some(eq) = entry.iter().position(|b| *b == b'=') {
            if find_env_override(&entry[..eq]).is_some() {
                continue;
            }
        }
        let need = entry.len() + 1;
        if pos + need > cap {
            break;
        }
        copy_nonoverlapping(entry.as_ptr(), out.add(pos), entry.len());
        pos += entry.len();
        write(out.add(pos), 0);
        pos += 1;
    }
    for e in ovrs.iter() {
        if e.active != 0 && e.removed == 0 {
            let kl = e.klen as usize;
            let vl = e.vlen as usize;
            let need = kl + 1 + vl + 1;
            if pos + need > cap {
                break;
            }
            copy_nonoverlapping(e.key.as_ptr(), out.add(pos), kl);
            pos += kl;
            write(out.add(pos), b'=');
            pos += 1;
            copy_nonoverlapping(e.val.as_ptr(), out.add(pos), vl);
            pos += vl;
            write(out.add(pos), 0);
            pos += 1;
        }
    }
    Ok(pos)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_env_get_bytes(
    region: i32,
    off: i32,
    cap: i32,
) -> i32 {
    if off < 0 || cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let out = ((*mslot).address as *mut u8).add(off as usize);
    match build_merged_environ(out, cap as usize) {
        Ok(n) => {
            clear_last_err();
            n as i32
        }
        Err(e) => set_last_err(e),
    }
}

// ---- Clock / sleep / rand ---------------------------------------------------

#[no_mangle]
pub unsafe extern "system" fn mn_pio_clock_unix_ms() -> i32 {
    let header = mn_pio_state_address();
    match clock_ms(0) {
        Ok(ms) => {
            let v = ms as u64;
            (*header).last_clock_hi = (v >> 32) as i32;
            clear_last_err();
            v as i32
        }
        Err(e) => set_last_err(e),
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_clock_mono_ms() -> i32 {
    let header = mn_pio_state_address();
    match clock_ms(1) {
        Ok(ms) => {
            let v = ms as u64;
            (*header).last_clock_hi = (v >> 32) as i32;
            clear_last_err();
            v as i32
        }
        Err(e) => set_last_err(e),
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_clock_hi() -> i32 {
    (*mn_pio_state_address()).last_clock_hi
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sleep_ms(ms: i32) -> i32 {
    if ms < 0 {
        return ERR_INVALID_VALUE;
    }
    if ms == 0 {
        return 0;
    }
    let mut ts = [(ms as i64) / 1000, ((ms as i64) % 1000) * 1_000_000];
    let mut rem = [0i64; 2];
    loop {
        let ret = sc2(
            SYS_NANOSLEEP,
            ts.as_ptr() as usize,
            rem.as_mut_ptr() as usize,
        );
        if ret == 0 {
            clear_last_err();
            return 0;
        }
        if is_errno(ret) && (-ret) == 4 {
            ts = rem;
            continue;
        }
        return set_last_err((-ret) as u32);
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_rand_fill(region: i32, off: i32, len: i32) -> i32 {
    if off < 0 || len < 0 || len > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if len == 0 {
        return 0;
    }
    let header = mn_pio_state_address();
    if (*header).read_total + (len as i64) > MAX_PLATFORM_RUN_BYTES {
        return ERR_BUDGET;
    }
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    let mut filled = 0usize;
    while filled < len as usize {
        let n = sc3(
            SYS_GETRANDOM,
            ptr.add(filled) as usize,
            (len as usize) - filled,
            0,
        );
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            return set_last_err(e);
        }
        filled += n as usize;
    }
    (*header).read_total += len as i64;
    clear_last_err();
    0
}

// ---- Process / cwd / cmdline ------------------------------------------------

unsafe fn is_exec_file_z(cand_z: *const u8) -> bool {
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        cand_z as usize,
        (O_PATH | O_CLOEXEC) as usize,
        0,
    );
    if is_errno(fd) {
        return false;
    }
    let mut st = [0u8; 144];
    let ok = fstat_raw(fd as usize, &mut st).is_ok();
    let _ = sc1(SYS_CLOSE, fd as usize);
    if !ok {
        return false;
    }
    let mode = read_unaligned(st.as_ptr().add(24) as *const u32);
    (mode & 0o170000) == 0o100000 && (mode & 0o111) != 0
}

unsafe fn proc_spawn_inner(
    blob: *const u8,
    blen: i32,
    dir: *const u8,
    dlen: i32,
    mode: i32,
) -> i32 {
    if blob.is_null() || blen <= 0 || blen > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let mut dir_z = [0u8; MAX_PATH_BYTES + 1];
    let has_dir = if !dir.is_null() {
        if let Err(e) = copy_c_path(dir, dlen, &mut dir_z) {
            return e;
        }
        true
    } else {
        false
    };
    let mut blob_z = [0u8; MAX_PATH_BYTES + 1];
    if (blen as usize) > MAX_PATH_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    copy_nonoverlapping(blob, blob_z.as_mut_ptr(), blen as usize);
    blob_z[blen as usize] = 0;

    let mut argv_ptrs: [*const u8; 128] = [core::ptr::null(); 128];
    let mut argc = 0usize;
    let mut p = 0usize;
    while p < blen as usize && argc + 1 < argv_ptrs.len() {
        if blob_z[p] == 0 {
            p += 1;
            continue;
        }
        argv_ptrs[argc] = blob_z.as_ptr().add(p);
        argc += 1;
        while p < blen as usize && blob_z[p] != 0 {
            p += 1;
        }
        p += 1;
    }
    if argc == 0 {
        return ERR_INVALID_VALUE;
    }
    argv_ptrs[argc] = core::ptr::null();

    let mut env_buf = [0u8; 65536];
    let env_len = match build_merged_environ(env_buf.as_mut_ptr(), env_buf.len()) {
        Ok(n) => n,
        Err(e) => return set_last_err(e),
    };
    let mut envp_ptrs: [*const u8; 512] = [core::ptr::null(); 512];
    let mut envc = 0usize;
    let mut ep = 0usize;
    let mut path_val: &[u8] = b"/bin:/usr/bin";
    while ep < env_len && envc + 1 < envp_ptrs.len() {
        let start = ep;
        while ep < env_len && env_buf[ep] != 0 {
            ep += 1;
        }
        let entry = &env_buf[start..ep];
        if !entry.is_empty() {
            envp_ptrs[envc] = env_buf.as_ptr().add(start);
            envc += 1;
            if entry.len() > 5 && &entry[..5] == b"PATH=" {
                path_val = &entry[5..];
            }
        }
        ep += 1;
    }
    envp_ptrs[envc] = core::ptr::null();

    let mut prog_z = [0u8; MAX_PATH_BYTES + 1];
    let arg0_ptr = argv_ptrs[0];
    let mut arg0_len = 0usize;
    let mut has_slash = false;
    while *arg0_ptr.add(arg0_len) != 0 {
        if *arg0_ptr.add(arg0_len) == b'/' {
            has_slash = true;
        }
        arg0_len += 1;
    }
    if has_slash {
        copy_nonoverlapping(arg0_ptr, prog_z.as_mut_ptr(), arg0_len + 1);
    } else {
        let mut found = false;
        let mut pi = 0usize;
        while pi <= path_val.len() {
            let mut pe = pi;
            while pe < path_val.len() && path_val[pe] != b':' {
                pe += 1;
            }
            let d = &path_val[pi..pe];
            let mut cpos = 0usize;
            if d.is_empty() {
                prog_z[0] = b'.';
                cpos = 1;
            } else if d.len() + 2 + arg0_len < prog_z.len() {
                copy_nonoverlapping(d.as_ptr(), prog_z.as_mut_ptr(), d.len());
                cpos = d.len();
            }
            if cpos > 0 && prog_z[cpos - 1] != b'/' {
                prog_z[cpos] = b'/';
                cpos += 1;
            }
            if cpos + arg0_len + 1 < prog_z.len() {
                copy_nonoverlapping(arg0_ptr, prog_z.as_mut_ptr().add(cpos), arg0_len);
                cpos += arg0_len;
                prog_z[cpos] = 0;
                if is_exec_file_z(prog_z.as_ptr()) {
                    found = true;
                    break;
                }
            }
            pi = pe + 1;
        }
        if !found {
            return set_last_err(2);
        }
    }

    let capture = (mode & 1) != 0;
    let piped_in = (mode & 2) != 0;
    let mut out_pipe = [-1i32; 2];
    let mut err_pipe = [-1i32; 2];
    let mut in_pipe = [-1i32; 2];
    if capture {
        let r1 = sc2(SYS_PIPE2, out_pipe.as_mut_ptr() as usize, O_CLOEXEC as usize);
        if is_errno(r1) {
            return set_last_err((-r1) as u32);
        }
        let r2 = sc2(SYS_PIPE2, err_pipe.as_mut_ptr() as usize, O_CLOEXEC as usize);
        if is_errno(r2) {
            let _ = sc1(SYS_CLOSE, out_pipe[0] as usize);
            let _ = sc1(SYS_CLOSE, out_pipe[1] as usize);
            return set_last_err((-r2) as u32);
        }
    }
    if piped_in {
        let r3 = sc2(SYS_PIPE2, in_pipe.as_mut_ptr() as usize, O_CLOEXEC as usize);
        if is_errno(r3) {
            if capture {
                let _ = sc1(SYS_CLOSE, out_pipe[0] as usize);
                let _ = sc1(SYS_CLOSE, out_pipe[1] as usize);
                let _ = sc1(SYS_CLOSE, err_pipe[0] as usize);
                let _ = sc1(SYS_CLOSE, err_pipe[1] as usize);
            }
            return set_last_err((-r3) as u32);
        }
    }
    let pid = sc0(SYS_FORK);
    if is_errno(pid) {
        if capture {
            let _ = sc1(SYS_CLOSE, out_pipe[0] as usize);
            let _ = sc1(SYS_CLOSE, out_pipe[1] as usize);
            let _ = sc1(SYS_CLOSE, err_pipe[0] as usize);
            let _ = sc1(SYS_CLOSE, err_pipe[1] as usize);
        }
        if piped_in {
            let _ = sc1(SYS_CLOSE, in_pipe[0] as usize);
            let _ = sc1(SYS_CLOSE, in_pipe[1] as usize);
        }
        return set_last_err((-pid) as u32);
    }
    if pid == 0 {
        let _ = sc2(SYS_SETPGID, 0, 0);
        if piped_in {
            let _ = sc1(SYS_CLOSE, in_pipe[1] as usize);
            let _ = sc2(SYS_DUP2, in_pipe[0] as usize, 0);
            if in_pipe[0] > 2 {
                let _ = sc1(SYS_CLOSE, in_pipe[0] as usize);
            }
        }
        if capture {
            let _ = sc1(SYS_CLOSE, out_pipe[0] as usize);
            let _ = sc1(SYS_CLOSE, err_pipe[0] as usize);
            let _ = sc2(SYS_DUP2, out_pipe[1] as usize, 1);
            let _ = sc2(SYS_DUP2, err_pipe[1] as usize, 2);
            if out_pipe[1] > 2 {
                let _ = sc1(SYS_CLOSE, out_pipe[1] as usize);
            }
            if err_pipe[1] > 2 {
                let _ = sc1(SYS_CLOSE, err_pipe[1] as usize);
            }
        } else {
            let dn = sc4(
                SYS_OPENAT,
                AT_FDCWD,
                b"/dev/null\0".as_ptr() as usize,
                O_RDWR as usize,
                0,
            );
            if dn >= 0 {
                let _ = sc2(SYS_DUP2, dn as usize, 1);
                let _ = sc2(SYS_DUP2, dn as usize, 2);
                if dn > 2 {
                    let _ = sc1(SYS_CLOSE, dn as usize);
                }
            }
        }
        if has_dir {
            let cr = sc1(SYS_CHDIR, dir_z.as_ptr() as usize);
            if is_errno(cr) {
                let _ = sc1(SYS_EXIT_GROUP, 126);
            }
        }
        let _ = sc3(
            SYS_EXECVE,
            prog_z.as_ptr() as usize,
            argv_ptrs.as_ptr() as usize,
            envp_ptrs.as_ptr() as usize,
        );
        let _ = sc1(SYS_EXIT_GROUP, 127);
        loop {}
    }

    let (out_r, err_r) = if capture {
        let _ = sc1(SYS_CLOSE, out_pipe[1] as usize);
        let _ = sc1(SYS_CLOSE, err_pipe[1] as usize);
        (out_pipe[0] as i64, err_pipe[0] as i64)
    } else {
        (0, 0)
    };
    let in_w = if piped_in {
        let _ = sc1(SYS_CLOSE, in_pipe[0] as usize);
        in_pipe[1] as i64
    } else {
        0
    };
    let h = mn_pio_local_alloc_slot(KIND_PROC, pid as usize, 0, 0, 0);
    if h <= 0 {
        return h;
    }
    let pslot = mn_pio_local_find_slot(h, KIND_PROC);
    if pslot > 0 {
        let rec = pslot as *mut PioRecord;
        *rec_proc_job_ptr(rec) = pid as i64;
        *rec_proc_out_ptr(rec) = out_r;
        *rec_proc_err_ptr(rec) = err_r;
        *rec_proc_in_ptr(rec) = in_w;
        *rec_stream_id_ptr(rec) = 0;
        *rec_last_hi_ptr(rec) = 0; // reaped flag
    }
    clear_last_err();
    h
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_bytes(blob: *const u8, blen: i32, mode: i32) -> i32 {
    proc_spawn_inner(blob, blen, core::ptr::null(), 0, mode)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_in_dir_bytes(
    blob: *const u8,
    blen: i32,
    dir: *const u8,
    dlen: i32,
    mode: i32,
) -> i32 {
    proc_spawn_inner(blob, blen, dir, dlen, mode)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_pipe_read(
    handle: i32,
    which: i32,
    region: i32,
    off: i32,
    cap: i32,
    timeout_ms: i32,
) -> i32 {
    if !(1..=2).contains(&which) || off < 0 || cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_VALUE;
    }
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_WRONG_ORIGIN;
    }
    let rec = pslot as *const PioRecord;
    let pipe_fd = if which == 1 {
        *rec_proc_out_ptr(rec as *mut PioRecord)
    } else {
        *rec_proc_err_ptr(rec as *mut PioRecord)
    };
    if pipe_fd <= 0 {
        return ERR_INVALID_VALUE;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let header = mn_pio_state_address();
    if (*header).read_total + (cap as i64) > MAX_PLATFORM_RUN_BYTES {
        return ERR_BUDGET;
    }
    let ptr = ((*mslot).address as *mut u8).add(off as usize);
    let mut waited = 0i32;
    loop {
        let mut avail: i32 = 0;
        let ret = sc3(SYS_IOCTL, pipe_fd as usize, FIONREAD, &mut avail as *mut i32 as usize);
        if !is_errno(ret) && avail > 0 {
            let want = cap.min(avail) as usize;
            let n = sc3(SYS_READ, pipe_fd as usize, ptr as usize, want);
            if is_errno(n) {
                return set_last_err((-n) as u32);
            }
            (*header).read_total += n as i64;
            clear_last_err();
            return n as i32;
        }
        let mut pfd = PollFd {
            fd: pipe_fd as i32,
            events: POLLIN,
            revents: 0,
        };
        let pret = sc3(SYS_POLL, &mut pfd as *mut PollFd as usize, 1, 0);
        if pret > 0 && (pfd.revents & 0x10 != 0) {
            clear_last_err();
            return 0;
        }
        if timeout_ms >= 0 && waited >= timeout_ms {
            return ERR_TIMEOUT;
        }
        let _ = mn_pio_sleep_ms(10);
        waited += 10;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_wait(handle: i32, timeout_ms: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return ERR_WRONG_ORIGIN;
    }
    let rec = pslot as *mut PioRecord;
    let pid = (*rec).address;
    if *rec_last_hi_ptr(rec) != 0 {
        let st = *rec_stream_id_ptr(rec);
        return if st & 0x7F == 0 {
            (st >> 8) & 0xFF
        } else {
            -(st & 0x7F)
        };
    }
    let mut status: i32 = 0;
    let mut waited = 0i32;
    loop {
        let ret = sc4(SYS_WAIT4, pid, &mut status as *mut i32 as usize, 1, 0);
        if is_errno(ret) {
            return set_last_err((-ret) as u32);
        }
        if ret == pid as isize {
            *rec_stream_id_ptr(rec) = status;
            *rec_last_hi_ptr(rec) = 1;
            clear_last_err();
            return if status & 0x7F == 0 {
                (status >> 8) & 0xFF
            } else {
                -(status & 0x7F)
            };
        }
        if timeout_ms >= 0 && waited >= timeout_ms {
            let pgid = *rec_proc_job_ptr(rec);
            let _ = sc2(SYS_KILL, (-(pgid as isize)) as usize, 9);
            let _ = sc4(SYS_WAIT4, pid, &mut status as *mut i32 as usize, 0, 0);
            *rec_stream_id_ptr(rec) = status;
            *rec_last_hi_ptr(rec) = 1;
            return ERR_TIMEOUT;
        }
        let _ = mn_pio_sleep_ms(20);
        waited += 20;
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_release(handle: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return if pslot < 0 { pslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = pslot as *mut PioRecord;
    let out_fd = *rec_proc_out_ptr(rec);
    let err_fd = *rec_proc_err_ptr(rec);
    let in_fd = *rec_proc_in_ptr(rec);
    if out_fd > 2 {
        let _ = sc1(SYS_CLOSE, out_fd as usize);
    }
    if err_fd > 2 {
        let _ = sc1(SYS_CLOSE, err_fd as usize);
    }
    if in_fd > 2 {
        let _ = sc1(SYS_CLOSE, in_fd as usize);
        *rec_proc_in_ptr(rec) = 0;
    }
    if *rec_last_hi_ptr(rec) == 0 {
        let pgid = *rec_proc_job_ptr(rec);
        let _ = sc2(SYS_KILL, (-(pgid as isize)) as usize, 9);
        let mut status: i32 = 0;
        let _ = sc4(SYS_WAIT4, (*rec).address, &mut status as *mut i32 as usize, 0, 0);
    }
    (*rec).released = 1;
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_exit(code: i32) -> ! {
    let _ = sc1(SYS_EXIT_GROUP, code as usize);
    loop {}
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_cmdline_fill_bytes(
    region: i32,
    cap: i32,
    _mode: i32,
) -> i32 {
    if cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let fd = sc4(
        SYS_OPENAT,
        AT_FDCWD,
        b"/proc/self/cmdline\0".as_ptr() as usize,
        O_RDONLY as usize,
        0,
    );
    if is_errno(fd) {
        return set_last_err((-fd) as u32);
    }
    let mut filled = 0usize;
    let out = (*mslot).address as *mut u8;
    while filled < cap as usize {
        let n = sc3(
            SYS_READ,
            fd as usize,
            out.add(filled) as usize,
            (cap as usize) - filled,
        );
        if is_errno(n) {
            let e = (-n) as u32;
            if e == 4 {
                continue;
            }
            let _ = sc1(SYS_CLOSE, fd as usize);
            return set_last_err(e);
        }
        if n == 0 {
            break;
        }
        filled += n as usize;
    }
    let _ = sc1(SYS_CLOSE, fd as usize);
    clear_last_err();
    filled as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_cwd_bytes(region: i32, cap: i32) -> i32 {
    if cap <= 0 || cap > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (cap as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    let ret = sc2(SYS_GETCWD, (*mslot).address, cap as usize);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    ret as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_chdir_bytes(path: *const u8, len: i32) -> i32 {
    let pb = &mut *addr_of_mut!(PATH_BUF_A);
    if let Err(e) = copy_c_path(path, len, pb) {
        return e;
    }
    let ret = sc1(SYS_CHDIR, pb.as_ptr() as usize);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    clear_last_err();
    0
}

// ---- Windows-only *_w16 stubs on Linux (honest named -10) ------------------

#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_open_w16(_r: i32, _o: i32, _n: i32, _f: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_path_attrs_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_delete_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_create_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_delete_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_file_replace_w16(
    _sr: i32,
    _so: i32,
    _sn: i32,
    _dr: i32,
    _do: i32,
    _dn: i32,
) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_canonical_w16(
    _ir: i32,
    _io: i32,
    _in: i32,
    _or: i32,
    _oc: i32,
) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_dir_open_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_env_get_w16(
    _nr: i32,
    _no: i32,
    _nn: i32,
    _vr: i32,
    _vc: i32,
) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_w16(_r: i32, _o: i32, _n: i32, _m: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_piped_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}

// ---- PLAN-1233: Streaming process pipes, signals & TTY (Linux AC) ----------

static LNX_SIG_LATCH: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);
static mut LNX_SIG_MASK: i32 = 0;
static mut LNX_ORIG_TERMIOS: [u8; 64] = [0u8; 64];
static mut LNX_HAS_ORIG_TERMIOS: bool = false;

#[repr(C)]
struct LnxSigAction {
    sa_handler: usize,
    sa_flags: usize,
    sa_restorer: usize,
    sa_mask: u64,
}

#[repr(C)]
struct LnxWinsize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

unsafe extern "C" fn lnx_sig_handler(sig: i32) {
    if sig == 2 {
        LNX_SIG_LATCH.fetch_or(1, core::sync::atomic::Ordering::SeqCst);
    } else if sig == 15 {
        LNX_SIG_LATCH.fetch_or(2, core::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".globl mn_lnx_sig_restorer",
    "mn_lnx_sig_restorer:",
    "mov rax, 15",
    "syscall",
);

#[cfg(target_arch = "x86_64")]
extern "C" {
    fn mn_lnx_sig_restorer();
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_spawn_piped_bytes(blob: *const u8, blen: i32) -> i32 {
    proc_spawn_inner(blob, blen, core::ptr::null(), 0, 3)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_pipe_write(
    handle: i32,
    region: i32,
    off: i32,
    len: i32,
    _timeout_ms: i32,
) -> i32 {
    if off < 0 || len < 0 || len > MAX_PLATFORM_CALL_BYTES {
        return ERR_INVALID_BOUNDS;
    }
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return if pslot < 0 { pslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = pslot as *mut PioRecord;
    let in_fd = *rec_proc_in_ptr(rec);
    if in_fd <= 2 {
        return ERR_INVALID_VALUE;
    }
    let (mslot, _) = match find_mem_slot(region) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if (off as u64) + (len as u64) > (*mslot).logical_len {
        return ERR_INVALID_BOUNDS;
    }
    if len == 0 {
        return 0;
    }
    let ptr = ((*mslot).address as *const u8).add(off as usize);
    let n = sc3(SYS_WRITE, in_fd as usize, ptr as usize, len as usize);
    if is_errno(n) {
        return set_last_err((-n) as u32);
    }
    clear_last_err();
    n as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_pipe_close(handle: i32, which: i32) -> i32 {
    if which != 0 {
        return ERR_INVALID_VALUE;
    }
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return if pslot < 0 { pslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = pslot as *mut PioRecord;
    let in_fd = *rec_proc_in_ptr(rec);
    if in_fd <= 2 {
        return ERR_INVALID_VALUE;
    }
    *rec_proc_in_ptr(rec) = 0;
    let r = sc1(SYS_CLOSE, in_fd as usize);
    if is_errno(r) {
        return set_last_err((-r) as u32);
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_try_wait(handle: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return if pslot < 0 { pslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = pslot as *mut PioRecord;
    if *rec_last_hi_ptr(rec) != 0 {
        let st = *rec_stream_id_ptr(rec);
        return if st & 0x7F == 0 {
            (st >> 8) & 0xFF
        } else {
            -(st & 0x7F)
        };
    }
    let pid = (*rec).address;
    let mut status: i32 = 0;
    let ret = sc4(SYS_WAIT4, pid, &mut status as *mut i32 as usize, 1, 0);
    if is_errno(ret) {
        return set_last_err((-ret) as u32);
    }
    if ret == pid as isize {
        *rec_stream_id_ptr(rec) = status;
        *rec_last_hi_ptr(rec) = 1;
        clear_last_err();
        return if status & 0x7F == 0 {
            (status >> 8) & 0xFF
        } else {
            -(status & 0x7F)
        };
    }
    -12
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_kill(handle: i32) -> i32 {
    let pslot = mn_pio_local_find_slot(handle, KIND_PROC);
    if pslot <= 0 {
        return if pslot < 0 { pslot as i32 } else { ERR_INVALID_HANDLE };
    }
    let rec = pslot as *mut PioRecord;
    let in_fd = *rec_proc_in_ptr(rec);
    if in_fd > 2 {
        let _ = sc1(SYS_CLOSE, in_fd as usize);
        *rec_proc_in_ptr(rec) = 0;
    }
    if *rec_last_hi_ptr(rec) == 0 {
        let pgid = *rec_proc_job_ptr(rec);
        let _ = sc2(SYS_KILL, (-(pgid as isize)) as usize, 9);
        let mut status: i32 = 0;
        let _ = sc4(SYS_WAIT4, (*rec).address, &mut status as *mut i32 as usize, 0, 0);
        *rec_stream_id_ptr(rec) = status;
        *rec_last_hi_ptr(rec) = 1;
    }
    clear_last_err();
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_install(mask: i32) -> i32 {
    if !(0..=3).contains(&mask) {
        return ERR_INVALID_VALUE;
    }
    LNX_SIG_MASK = mask;
    #[cfg(target_arch = "x86_64")]
    {
        let sa = LnxSigAction {
            sa_handler: lnx_sig_handler as *const () as usize,
            sa_flags: 0x1400_0000, // SA_RESTART | SA_RESTORER
            sa_restorer: mn_lnx_sig_restorer as *const () as usize,
            sa_mask: 0,
        };
        if (mask & 1) != 0 {
            let _ = sc4(SYS_RT_SIGACTION, 2, &sa as *const LnxSigAction as usize, 0, 8);
        }
        if (mask & 2) != 0 {
            let _ = sc4(SYS_RT_SIGACTION, 15, &sa as *const LnxSigAction as usize, 0, 8);
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_poll() -> i32 {
    LNX_SIG_LATCH.swap(0, core::sync::atomic::Ordering::SeqCst) & LNX_SIG_MASK
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_signal_raise_self(sig: i32) -> i32 {
    let os_sig = match sig {
        1 => 2,
        2 => 15,
        _ => return ERR_INVALID_VALUE,
    };
    let pid = sc0(SYS_GETPID);
    let r = sc2(SYS_KILL, pid as usize, os_sig);
    if is_errno(r) {
        return set_last_err((-r) as u32);
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_is_tty(stream_id: i32) -> i32 {
    if !(0..=2).contains(&stream_id) {
        return ERR_INVALID_VALUE;
    }
    let mut termios = [0u8; 64];
    let r = sc3(SYS_IOCTL, stream_id as usize, 0x5401, termios.as_mut_ptr() as usize);
    if is_errno(r) { 0 } else { 1 }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_size(stream_id: i32) -> i32 {
    if !(0..=2).contains(&stream_id) {
        return ERR_INVALID_VALUE;
    }
    let mut ws = LnxWinsize { ws_row: 0, ws_col: 0, ws_xpixel: 0, ws_ypixel: 0 };
    let r = sc3(SYS_IOCTL, stream_id as usize, 0x5413, &mut ws as *mut LnxWinsize as usize);
    if is_errno(r) {
        return 0;
    }
    (ws.ws_col as i32) * 65536 + (ws.ws_row as i32)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_tty_set_raw(enable: i32) -> i32 {
    let mut termios = [0u8; 64];
    let r = sc3(SYS_IOCTL, 0, 0x5401, termios.as_mut_ptr() as usize);
    if is_errno(r) {
        return -14;
    }
    if enable != 0 {
        if !LNX_HAS_ORIG_TERMIOS {
            LNX_ORIG_TERMIOS = termios;
            LNX_HAS_ORIG_TERMIOS = true;
        }
        // c_iflag (offset 0, u32): clear BRKINT|ICRNL|INPCK|ISTRIP|IXON (0x532)
        // c_lflag (offset 12, u32): clear ECHO|ICANON|IEXTEN|ISIG (0x800B)
        let iflag_ptr = termios.as_mut_ptr() as *mut u32;
        let lflag_ptr = termios.as_mut_ptr().add(12) as *mut u32;
        *iflag_ptr &= !(0x0002 | 0x0100 | 0x0010 | 0x0020 | 0x0400);
        *lflag_ptr &= !(0x0008 | 0x0002 | 0x8000 | 0x0001);
        termios[17 + 6] = 1; // VMIN = 1
        termios[17 + 5] = 0; // VTIME = 0
        let sr = sc3(SYS_IOCTL, 0, 0x5402, termios.as_mut_ptr() as usize);
        if is_errno(sr) {
            return ERR_OS_FAILED;
        }
        0
    } else {
        if !LNX_HAS_ORIG_TERMIOS {
            return 0;
        }
        let sr = sc3(
            SYS_IOCTL,
            0,
            0x5402,
            core::ptr::addr_of!(LNX_ORIG_TERMIOS) as usize,
        );
        LNX_HAS_ORIG_TERMIOS = false;
        if is_errno(sr) {
            return ERR_OS_FAILED;
        }
        0
    }
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_cmdline_w16(_r: i32, _c: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_run_argv_w16(_r: i32, _c: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_cwd_w16(_r: i32, _c: i32) -> i32 {
    ERR_UNSUPPORTED
}
#[no_mangle]
pub unsafe extern "system" fn mn_pio_proc_chdir_w16(_r: i32, _o: i32, _n: i32) -> i32 {
    ERR_UNSUPPORTED
}

// ---------------------------------------------------------------------------
// PLAN-1241: OS threads, hardware atomics & futex (Linux x86_64 raw syscalls)
// ---------------------------------------------------------------------------

mod lnx_thread_atomic {
    use super::*;
    use core::arch::asm;
    use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

    const SYS_SCHED_YIELD: isize = 24;
    const SYS_CLONE: isize = 56;
    const SYS_EXIT: isize = 60;
    const SYS_GETTID: isize = 186;
    const SYS_FUTEX: isize = 202;
    const SYS_SCHED_GETAFFINITY: isize = 204;

    const FUTEX_WAIT: usize = 0;
    const FUTEX_WAIT_PRIVATE: usize = 128;
    const FUTEX_WAKE_PRIVATE: usize = 129;

    const EAGAIN: isize = -11;
    const EINTR: isize = -4;
    const ETIMEDOUT: isize = -110;

    const CLONE_FLAGS: usize = 0x0035_0F00;
    const CHILD_STACK_SIZE: usize = 64 * 1024;

    const MAX_ATOMIC_SLOTS: usize = 256;
    const MAX_THREAD_HANDLES: usize = 16;
    const MAX_PARK_SLOTS: usize = 32;

    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }

    #[repr(C)]
    struct LnxAtomicSlot {
        active: AtomicBool,
        generation: AtomicI32,
        val: AtomicI32,
        futex_seq: AtomicU32,
    }

    impl LnxAtomicSlot {
        const fn empty() -> Self {
            Self {
                active: AtomicBool::new(false),
                generation: AtomicI32::new(0),
                val: AtomicI32::new(0),
                futex_seq: AtomicU32::new(0),
            }
        }
    }

    #[repr(C)]
    struct LnxParkSlot {
        tid: AtomicI32,
        token: AtomicI32,
    }

    impl LnxParkSlot {
        const fn empty() -> Self {
            Self {
                tid: AtomicI32::new(0),
                token: AtomicI32::new(0),
            }
        }
    }

    #[repr(C)]
    struct LnxThreadSlot {
        active: AtomicBool,
        generation: AtomicI32,
        done: AtomicBool,
        result: AtomicI32,
        child_tid: AtomicI32,
        stack_base: usize,
        op_kind: i32,
        ah: i32,
        arg0: i32,
        arg1: i32,
    }

    impl LnxThreadSlot {
        const fn empty() -> Self {
            Self {
                active: AtomicBool::new(false),
                generation: AtomicI32::new(0),
                done: AtomicBool::new(false),
                result: AtomicI32::new(0),
                child_tid: AtomicI32::new(0),
                stack_base: 0,
                op_kind: 0,
                ah: 0,
                arg0: 0,
                arg1: 0,
            }
        }
    }

    static mut ATOMIC_SLOTS: [LnxAtomicSlot; MAX_ATOMIC_SLOTS] =
        [const { LnxAtomicSlot::empty() }; MAX_ATOMIC_SLOTS];
    static mut PARK_SLOTS: [LnxParkSlot; MAX_PARK_SLOTS] =
        [const { LnxParkSlot::empty() }; MAX_PARK_SLOTS];
    static mut THREAD_SLOTS: [LnxThreadSlot; MAX_THREAD_HANDLES] =
        [const { LnxThreadSlot::empty() }; MAX_THREAD_HANDLES];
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

    unsafe fn sleep_ms_raw(ms: i32) {
        if ms <= 0 {
            return;
        }
        let ts = Timespec {
            tv_sec: (ms / 1000) as i64,
            tv_nsec: ((ms % 1000) as i64) * 1_000_000,
        };
        let _ = sc2(SYS_NANOSLEEP, &ts as *const Timespec as usize, 0);
    }

    unsafe fn futex_wait_op(addr: *const i32, op: usize, expected: i32, timeout_ms: i32) -> isize {
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let ts_ptr = if timeout_ms < 0 {
            0usize
        } else {
            ts.tv_sec = (timeout_ms / 1000) as i64;
            ts.tv_nsec = ((timeout_ms % 1000) as i64) * 1_000_000;
            &ts as *const Timespec as usize
        };
        sc6(
            SYS_FUTEX,
            addr as usize,
            op,
            expected as u32 as usize,
            ts_ptr,
            0,
            0,
        )
    }

    unsafe fn futex_wait(addr: *const i32, expected: i32, timeout_ms: i32) -> isize {
        futex_wait_op(addr, FUTEX_WAIT_PRIVATE, expected, timeout_ms)
    }

    unsafe fn futex_wake(addr: *const i32, count: i32) {
        let _ = sc6(
            SYS_FUTEX,
            addr as usize,
            FUTEX_WAKE_PRIVATE,
            count as usize,
            0,
            0,
            0,
        );
    }

    unsafe fn lookup_atomic(handle: i32) -> Option<*mut LnxAtomicSlot> {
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

    unsafe fn find_or_alloc_park(tid: i32) -> Option<*mut LnxParkSlot> {
        if tid <= 0 {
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
            (*slot).token.store(0, Ordering::Release);
            spin_unlock();
            Some(slot)
        } else {
            spin_unlock();
            None
        }
    }

    unsafe fn atomic_wait_ptr(slot: *mut LnxAtomicSlot, expected: i32, timeout_ms: i32) -> i32 {
        if (*slot).val.load(Ordering::SeqCst) != expected {
            return 1;
        }
        if timeout_ms == 0 {
            return ERR_TIMEOUT;
        }
        loop {
            let cur = (*slot).val.load(Ordering::SeqCst);
            if cur != expected {
                return 1;
            }
            let r = futex_wait(
                &(*slot).val as *const AtomicI32 as *const i32,
                expected,
                timeout_ms,
            );
            if r == 0 {
                return 0;
            }
            if r == EAGAIN {
                return 1;
            }
            if r == ETIMEDOUT {
                return ERR_TIMEOUT;
            }
            if r == EINTR {
                if timeout_ms >= 0 {
                    return ERR_TIMEOUT;
                }
                continue;
            }
            return ERR_OS_FAILED;
        }
    }

    unsafe fn atomic_wake_ptr(slot: *mut LnxAtomicSlot, all: bool) {
        (*slot).futex_seq.fetch_add(1, Ordering::Release);
        let count = if all { i32::MAX } else { 1 };
        futex_wake(&(*slot).val as *const AtomicI32 as *const i32, count);
    }

    unsafe extern "C" fn worker_entry(slot: *mut LnxThreadSlot) -> ! {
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
                            let _ = sc0(SYS_SCHED_YIELD);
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
                    sleep_ms_raw(delay);
                    (*s).val.store(arg0, Ordering::SeqCst);
                    atomic_wake_ptr(s, op_kind == 3);
                    arg0
                } else {
                    ERR_INVALID_HANDLE
                }
            }
            4 => {
                let delay = arg1.clamp(0, 5_000);
                sleep_ms_raw(delay);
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
        sc1(SYS_EXIT, 0);
        unreachable!();
    }

    pub unsafe fn current_id() -> i32 {
        (sc0(SYS_GETTID) as i32).max(1)
    }

    pub unsafe fn available_parallelism() -> i32 {
        let mut mask = [0u8; 128];
        let r = sc3(SYS_SCHED_GETAFFINITY, 0, mask.len(), mask.as_mut_ptr() as usize);
        if r <= 0 {
            return 1;
        }
        let nbytes = (r as usize).min(mask.len());
        let mut count = 0i32;
        for b in &mask[..nbytes] {
            count += b.count_ones() as i32;
        }
        count.max(1)
    }

    pub unsafe fn yield_now() -> i32 {
        let _ = sc0(SYS_SCHED_YIELD);
        0
    }

    pub unsafe fn unpark_tid(tid: i32) -> i32 {
        if tid <= 0 {
            return ERR_INVALID_VALUE;
        }
        let Some(slot) = find_or_alloc_park(tid) else {
            return ERR_BUDGET;
        };
        (*slot).token.store(1, Ordering::Release);
        futex_wake(&(*slot).token as *const AtomicI32 as *const i32, 1);
        0
    }

    pub unsafe fn park_timeout(timeout_ms: i32) -> i32 {
        let tid = current_id();
        let Some(slot) = find_or_alloc_park(tid) else {
            return ERR_BUDGET;
        };
        if (*slot).token.swap(0, Ordering::AcqRel) == 1 {
            return 0;
        }
        if timeout_ms == 0 {
            return ERR_TIMEOUT;
        }
        loop {
            if (*slot).token.swap(0, Ordering::AcqRel) == 1 {
                return 0;
            }
            let r = futex_wait(
                &(*slot).token as *const AtomicI32 as *const i32,
                0,
                timeout_ms,
            );
            if (*slot).token.swap(0, Ordering::AcqRel) == 1 {
                return 0;
            }
            if r == ETIMEDOUT {
                return ERR_TIMEOUT;
            }
            if r == EINTR && timeout_ms >= 0 {
                return ERR_TIMEOUT;
            }
            if r < 0 && r != EAGAIN && r != EINTR {
                return ERR_OS_FAILED;
            }
        }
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
        let stack = sc6(SYS_MMAP, 0, CHILD_STACK_SIZE, PROT_RW, MAP_PRIVATE_ANON, usize::MAX, 0);
        if stack <= 0 || is_errno(stack) {
            return ERR_OS_FAILED;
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
            let _ = sc2(SYS_MUNMAP, stack as usize, CHILD_STACK_SIZE);
            return ERR_BUDGET;
        };
        let gen = (NEXT_GEN.fetch_add(1, Ordering::Relaxed) & 0x7FFF).max(1);
        let slot = &raw mut THREAD_SLOTS[idx];
        (*slot).generation.store(gen, Ordering::Release);
        (*slot).done.store(false, Ordering::Release);
        (*slot).result.store(0, Ordering::Release);
        (*slot).child_tid.store(1, Ordering::Release);
        (*slot).stack_base = stack as usize;
        (*slot).op_kind = op_kind;
        (*slot).ah = ah;
        (*slot).arg0 = arg0;
        (*slot).arg1 = arg1;
        (*slot).active.store(true, Ordering::Release);
        spin_unlock();

        let stack_top = (stack as usize + CHILD_STACK_SIZE) & !15usize;
        let child_sp = stack_top - 16;
        let sp_words = child_sp as *mut usize;
        *sp_words = worker_entry as *const () as usize;
        *sp_words.add(1) = slot as usize;

        let tid_ptr = &(*slot).child_tid as *const AtomicI32 as usize;
        let ret: isize;
        asm!(
            "syscall",
            "test rax, rax",
            "jnz 2f",
            "pop rax",
            "pop rdi",
            "and rsp, -16",
            "call rax",
            "2:",
            inlateout("rax") SYS_CLONE => ret,
            in("rdi") CLONE_FLAGS,
            in("rsi") child_sp,
            in("rdx") tid_ptr,
            in("r10") tid_ptr,
            in("r8") 0usize,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        if ret < 0 {
            (*slot).active.store(false, Ordering::Release);
            let _ = sc2(SYS_MUNMAP, stack as usize, CHILD_STACK_SIZE);
            return ERR_OS_FAILED;
        }
        (gen << 8) | ((idx + 1) as i32)
    }

    unsafe fn lookup_thread(handle: i32) -> Option<*mut LnxThreadSlot> {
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
        loop {
            let tid = (*slot).child_tid.load(Ordering::Acquire);
            if tid == 0 {
                break;
            }
            if timeout_ms == 0 {
                return ERR_TIMEOUT;
            }
            let r = futex_wait_op(
                &(*slot).child_tid as *const AtomicI32 as *const i32,
                FUTEX_WAIT,
                tid,
                timeout_ms,
            );
            if r == ETIMEDOUT {
                return ERR_TIMEOUT;
            }
            if r == EINTR && timeout_ms >= 0 {
                return ERR_TIMEOUT;
            }
        }
        (*slot).result.load(Ordering::Acquire)
    }

    pub unsafe fn thread_is_finished(th: i32) -> i32 {
        let Some(slot) = lookup_thread(th) else {
            return ERR_INVALID_HANDLE;
        };
        if (*slot).done.load(Ordering::Acquire) && (*slot).child_tid.load(Ordering::Acquire) == 0 {
            1
        } else {
            0
        }
    }

    pub unsafe fn thread_release(th: i32) -> i32 {
        let Some(slot) = lookup_thread(th) else {
            return ERR_INVALID_HANDLE;
        };
        while (*slot).child_tid.load(Ordering::Acquire) != 0 {
            let tid = (*slot).child_tid.load(Ordering::Acquire);
            if tid != 0 {
                let _ = futex_wait_op(
                    &(*slot).child_tid as *const AtomicI32 as *const i32,
                    FUTEX_WAIT,
                    tid,
                    -1,
                );
            }
        }
        if (*slot).stack_base != 0 {
            let _ = sc2(SYS_MUNMAP, (*slot).stack_base, CHILD_STACK_SIZE);
            (*slot).stack_base = 0;
        }
        (*slot).active.store(false, Ordering::Release);
        0
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_query(kind: i32) -> i32 {
    match kind {
        0 => lnx_thread_atomic::current_id(),
        1 => lnx_thread_atomic::available_parallelism(),
        2 => lnx_thread_atomic::yield_now(),
        _ => ERR_INVALID_VALUE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_park_timeout(ms: i32) -> i32 {
    lnx_thread_atomic::park_timeout(ms)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_unpark(tid: i32) -> i32 {
    lnx_thread_atomic::unpark_tid(tid)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_spawn_work(
    op_kind: i32,
    ah: i32,
    arg0: i32,
    arg1: i32,
) -> i32 {
    lnx_thread_atomic::spawn_work(op_kind, ah, arg0, arg1)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_join(th: i32, timeout_ms: i32) -> i32 {
    lnx_thread_atomic::thread_join(th, timeout_ms)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_is_finished(th: i32) -> i32 {
    lnx_thread_atomic::thread_is_finished(th)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_thread_release(th: i32) -> i32 {
    lnx_thread_atomic::thread_release(th)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_new(init: i32) -> i32 {
    lnx_thread_atomic::atomic_new(init)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_load(ah: i32) -> i32 {
    lnx_thread_atomic::atomic_load(ah)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_store(ah: i32, val: i32) -> i32 {
    lnx_thread_atomic::atomic_store(ah, val)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_swap(ah: i32, val: i32) -> i32 {
    lnx_thread_atomic::atomic_swap(ah, val)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_cas(ah: i32, expected: i32, desired: i32) -> i32 {
    lnx_thread_atomic::atomic_cas(ah, expected, desired)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_fetch_add(ah: i32, delta: i32) -> i32 {
    lnx_thread_atomic::atomic_fetch_add(ah, delta)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_wait(ah: i32, expected: i32, timeout_ms: i32) -> i32 {
    lnx_thread_atomic::atomic_wait(ah, expected, timeout_ms)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_wake(ah: i32, all: i32) -> i32 {
    lnx_thread_atomic::atomic_wake(ah, all != 0)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_atomic_release(ah: i32) -> i32 {
    lnx_thread_atomic::atomic_release(ah)
}

// Keep unused-import lint quiet if write_bytes isn't needed directly
#[allow(dead_code)]
unsafe fn _zero(p: *mut u8, n: usize) {
    write_bytes(p, 0, n);
}
