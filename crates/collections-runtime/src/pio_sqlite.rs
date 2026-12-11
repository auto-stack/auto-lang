//! PLAN-1301: Opt-in Win32 `std.sqlite` runtime (`no_std`, dynamically loads
//! `ace_std_sqlite.dll` via `stdlib-native` lookup order; zero stack buffers >= 4096 bytes).

use crate::pio_1147::find_mem_slot;

const INVALID_BOUNDS: i32 = -2;
const OS_FAILED: i32 = -8;
const UNAVAILABLE: i32 = -99;
const MAX_CALL_BYTES: i32 = 65_536;
const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;

extern "system" {
    fn GetEnvironmentVariableW(name: *const u16, buf: *mut u16, size: u32) -> u32;
    fn GetModuleFileNameW(hmodule: isize, lp_filename: *mut u16, n_size: u32) -> u32;
    fn GetFileAttributesW(lp_file_name: *const u16) -> u32;
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> isize;
    fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const core::ffi::c_void;
}

#[derive(Clone, Copy)]
struct NativeSqliteFns {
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

static mut SQLITE_MOD_DONE: bool = false;
static mut SQLITE_MOD_HANDLE: isize = 0;
static mut SQLITE_MOD_ERR: i32 = UNAVAILABLE;
static mut SQLITE_INIT_DONE: bool = false;
static mut SQLITE_FNS: Option<NativeSqliteFns> = None;
static mut SQLITE_INIT_ERR: i32 = UNAVAILABLE;

unsafe fn join_w16(dir: &[u16], suffix: &[u16], out: &mut [u16]) -> bool {
    let need_sep = !dir.is_empty() && dir[dir.len() - 1] != b'\\' as u16 && dir[dir.len() - 1] != b'/' as u16;
    let total = dir.len() + (if need_sep { 1 } else { 0 }) + suffix.len() + 1;
    if total > out.len() {
        return false;
    }
    let mut pos = 0;
    for &c in dir {
        out[pos] = c;
        pos += 1;
    }
    if need_sep {
        out[pos] = b'\\' as u16;
        pos += 1;
    }
    for &c in suffix {
        out[pos] = c;
        pos += 1;
    }
    out[pos] = 0;
    true
}

unsafe fn w16_file_exists(path_w16: *const u16) -> bool {
    GetFileAttributesW(path_w16) != INVALID_FILE_ATTRIBUTES
}

unsafe fn resolve_sqlite_dll_handle() -> Result<isize, i32> {
    if SQLITE_MOD_DONE {
        return if SQLITE_MOD_HANDLE != 0 {
            Ok(SQLITE_MOD_HANDLE)
        } else {
            Err(SQLITE_MOD_ERR)
        };
    }
    SQLITE_MOD_DONE = true;

    const DLL_W16: [u16; 18] = [
        b'a' as u16, b'c' as u16, b'e' as u16, b'_' as u16,
        b's' as u16, b't' as u16, b'd' as u16, b'_' as u16,
        b's' as u16, b'q' as u16, b'l' as u16, b'i' as u16, b't' as u16, b'e' as u16,
        b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16,
    ];
    const SIBLING_MANIFEST_W16: [u16; 27] = [
        b's' as u16, b't' as u16, b'd' as u16, b'l' as u16, b'i' as u16, b'b' as u16, b'-' as u16,
        b'n' as u16, b'a' as u16, b't' as u16, b'i' as u16, b'v' as u16, b'e' as u16, b'.' as u16,
        b'm' as u16, b'a' as u16, b'n' as u16, b'i' as u16, b'f' as u16, b'e' as u16, b's' as u16, b't' as u16,
        b'.' as u16, b'j' as u16, b's' as u16, b'o' as u16, b'n' as u16,
    ];

    // Reuse the UTF-16 buffers across tiers to keep the Debug frame below
    // the Windows stack-probe threshold in the CRT-free runtime.
    let mut path = [0u16; 520];
    let mut candidate = [0u16; 640];

    // Tier 1: App sibling (<exe_dir>\ace_std_sqlite.dll) ONLY when stdlib-native.manifest.json exists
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
            if join_w16(&path[..idx], &SIBLING_MANIFEST_W16, &mut candidate[..600])
                && w16_file_exists(candidate.as_ptr())
            {
                if join_w16(&path[..idx], &DLL_W16, &mut candidate[..600]) {
                    let h = LoadLibraryW(candidate.as_ptr());
                    if h != 0 {
                        SQLITE_MOD_HANDLE = h;
                        return Ok(h);
                    }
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
    let ov_n = GetEnvironmentVariableW(OVERRIDE_VAR.as_ptr(), path.as_mut_ptr(), path.len() as u32) as usize;
    if ov_n > 0 && ov_n < path.len() {
        if join_w16(&path[..ov_n], &DLL_W16, &mut candidate) {
            let h = LoadLibraryW(candidate.as_ptr());
            if h != 0 {
                SQLITE_MOD_HANDLE = h;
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
        let mut nested_suffix = [0u16; 55];
        nested_suffix[..37].copy_from_slice(&NESTED_PREFIX);
        nested_suffix[37..55].copy_from_slice(&DLL_W16);
        if join_w16(&path[..ov_n], &nested_suffix, &mut candidate) {
            let h = LoadLibraryW(candidate.as_ptr());
            if h != 0 {
                SQLITE_MOD_HANDLE = h;
                return Ok(h);
            }
        }
        SQLITE_MOD_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }

    // Tier 3: Legacy AUTO_ACE_SQLITE_PROVIDER
    const VAR_NAME: [u16; 25] = [
        b'A' as u16, b'U' as u16, b'T' as u16, b'O' as u16, b'_' as u16,
        b'A' as u16, b'C' as u16, b'E' as u16, b'_' as u16,
        b'S' as u16, b'Q' as u16, b'L' as u16, b'I' as u16, b'T' as u16, b'E' as u16, b'_' as u16,
        b'P' as u16, b'R' as u16, b'O' as u16, b'V' as u16, b'I' as u16, b'D' as u16, b'E' as u16, b'R' as u16,
        0,
    ];
    let n = GetEnvironmentVariableW(VAR_NAME.as_ptr(), path.as_mut_ptr(), path.len() as u32);
    if n == 0 || n as usize >= path.len() {
        SQLITE_MOD_ERR = UNAVAILABLE;
        return Err(UNAVAILABLE);
    }
    let h = LoadLibraryW(path.as_ptr());
    if h == 0 {
        SQLITE_MOD_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    SQLITE_MOD_HANDLE = h;
    Ok(h)
}

unsafe fn resolve_sqlite_provider() -> Result<NativeSqliteFns, i32> {
    if SQLITE_INIT_DONE {
        return match SQLITE_FNS {
            Some(f) => Ok(f),
            None => Err(SQLITE_INIT_ERR),
        };
    }
    SQLITE_INIT_DONE = true;
    let h = match resolve_sqlite_dll_handle() {
        Ok(h) => h,
        Err(e) => {
            SQLITE_INIT_ERR = e;
            return Err(e);
        }
    };
    let p_abi = GetProcAddress(h, b"ace_sqlite_abi_version\0".as_ptr());
    if p_abi.is_null() {
        SQLITE_INIT_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    let abi_fn: extern "C" fn() -> u32 = core::mem::transmute(p_abi);
    if abi_fn() != 1 {
        SQLITE_INIT_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    let p_open = GetProcAddress(h, b"ace_sqlite_open\0".as_ptr());
    let p_close = GetProcAddress(h, b"ace_sqlite_close\0".as_ptr());
    let p_exec = GetProcAddress(h, b"ace_sqlite_exec\0".as_ptr());
    let p_prep = GetProcAddress(h, b"ace_sqlite_prepare\0".as_ptr());
    let p_bi = GetProcAddress(h, b"ace_sqlite_bind_int\0".as_ptr());
    let p_bt = GetProcAddress(h, b"ace_sqlite_bind_text\0".as_ptr());
    let p_bn = GetProcAddress(h, b"ace_sqlite_bind_null\0".as_ptr());
    let p_step = GetProcAddress(h, b"ace_sqlite_step\0".as_ptr());
    let p_cc = GetProcAddress(h, b"ace_sqlite_column_count\0".as_ptr());
    let p_ct = GetProcAddress(h, b"ace_sqlite_column_type\0".as_ptr());
    let p_ci = GetProcAddress(h, b"ace_sqlite_column_int\0".as_ptr());
    let p_ctxt = GetProcAddress(h, b"ace_sqlite_column_text\0".as_ptr());
    let p_rst = GetProcAddress(h, b"ace_sqlite_reset\0".as_ptr());
    let p_fin = GetProcAddress(h, b"ace_sqlite_finalize\0".as_ptr());
    let p_err = GetProcAddress(h, b"ace_sqlite_last_error\0".as_ptr());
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
        SQLITE_INIT_ERR = OS_FAILED;
        return Err(OS_FAILED);
    }
    let fns = NativeSqliteFns {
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
    };
    SQLITE_FNS = Some(fns);
    Ok(fns)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_open(path_ptr: *const u8, path_len: i32) -> i32 {
    if path_len < 0 {
        return INVALID_BOUNDS;
    }
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.open)(path_ptr, path_len as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_close(conn: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.close)(conn)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_exec(conn: i32, sql_ptr: *const u8, sql_len: i32) -> i32 {
    if sql_len < 0 {
        return INVALID_BOUNDS;
    }
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.exec)(conn, sql_ptr, sql_len as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_prepare(conn: i32, sql_ptr: *const u8, sql_len: i32) -> i32 {
    if sql_len < 0 {
        return INVALID_BOUNDS;
    }
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.prepare)(conn, sql_ptr, sql_len as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_int(stmt: i32, idx: i32, val: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.bind_int)(stmt, idx, val as i64)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_text(
    val_ptr: *const u8,
    val_len: i32,
    stmt: i32,
    idx: i32,
) -> i32 {
    if val_len < 0 {
        return INVALID_BOUNDS;
    }
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.bind_text)(stmt, idx, val_ptr, val_len as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_bind_null(stmt: i32, idx: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.bind_null)(stmt, idx)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_step(stmt: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.step)(stmt)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_count(stmt: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_count)(stmt)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_type(stmt: i32, col: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_type)(stmt, col)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_int(stmt: i32, col: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.column_int)(stmt, col) as i32
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_column_text_into(
    stmt: i32,
    col: i32,
    reg: i32,
    off: i32,
    cap: i32,
) -> i32 {
    if off < 0 || cap < 0 || cap > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let end = match (off as u64).checked_add(cap as u64) {
        Some(v) if v <= (*mslot).logical_len => v,
        _ => return INVALID_BOUNDS,
    };
    let _ = end;
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    let dst = ((*mslot).address as *mut u8).add(off as usize);
    (fns.column_text)(stmt, col, dst, cap as usize)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_reset(stmt: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.reset)(stmt)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_finalize(stmt: i32) -> i32 {
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    (fns.finalize)(stmt)
}

#[no_mangle]
pub unsafe extern "system" fn mn_pio_sqlite_last_error_into(
    conn: i32,
    reg: i32,
    off: i32,
    cap: i32,
) -> i32 {
    if off < 0 || cap < 0 || cap > MAX_CALL_BYTES {
        return INVALID_BOUNDS;
    }
    let (mslot, _idx) = match find_mem_slot(reg) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let end = match (off as u64).checked_add(cap as u64) {
        Some(v) if v <= (*mslot).logical_len => v,
        _ => return INVALID_BOUNDS,
    };
    let _ = end;
    let fns = match resolve_sqlite_provider() {
        Ok(f) => f,
        Err(e) => return e,
    };
    let dst = ((*mslot).address as *mut u8).add(off as usize);
    (fns.last_error)(conn, dst, cap as usize)
}
