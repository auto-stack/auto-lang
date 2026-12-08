//! PLAN-1300: Self-contained C-ABI SQLite 3 provider (`ace_std_sqlite`).
//!
//! Wraps the bundled SQLite 3 amalgamation (`rusqlite::ffi`) behind a
//! multi-connection, multi-statement, parameterized C-ABI (`abi_version = 1`).
//! No CRT/libc types cross the ABI boundary.

use rusqlite::ffi;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::{Mutex, OnceLock};

pub const SQLITE_PROVIDER_ABI_VERSION: u32 = 1;

const MAX_CONNS: usize = 64;
const MAX_STMTS: usize = 256;

const ERR_BAD_ARG: i32 = -1;
const ERR_NUL: i32 = -2;
const ERR_OPEN: i32 = -3;
const ERR_SQL: i32 = -4;
const ERR_BUSY: i32 = -5;
const ERR_HANDLE: i32 = -6;
const ERR_BOUNDS: i32 = -7;
const ERR_SLOTS_FULL: i32 = -16;

struct ConnSlot {
    db: *mut ffi::sqlite3,
    last_error: String,
}

unsafe impl Send for ConnSlot {}

struct StmtSlot {
    conn_id: i32,
    stmt: *mut ffi::sqlite3_stmt,
}

unsafe impl Send for StmtSlot {}

fn conns() -> &'static Mutex<Vec<Option<ConnSlot>>> {
    static CONNS: OnceLock<Mutex<Vec<Option<ConnSlot>>>> = OnceLock::new();
    CONNS.get_or_init(|| Mutex::new((0..MAX_CONNS).map(|_| None).collect()))
}

fn stmts() -> &'static Mutex<Vec<Option<StmtSlot>>> {
    static STMTS: OnceLock<Mutex<Vec<Option<StmtSlot>>>> = OnceLock::new();
    STMTS.get_or_init(|| Mutex::new((0..MAX_STMTS).map(|_| None).collect()))
}

unsafe fn bytes_to_cstring(ptr: *const u8, len: usize) -> Result<CString, i32> {
    if ptr.is_null() {
        return Err(ERR_BAD_ARG);
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    if slice.contains(&0) {
        return Err(ERR_NUL);
    }
    CString::new(slice).map_err(|_| ERR_NUL)
}

unsafe fn db_error_string(db: *mut ffi::sqlite3) -> String {
    if db.is_null() {
        return "null sqlite3 handle".to_string();
    }
    let msg = ffi::sqlite3_errmsg(db);
    if msg.is_null() {
        "sqlite3 error".to_string()
    } else {
        CStr::from_ptr(msg).to_string_lossy().into_owned()
    }
}

fn set_conn_error(conn_id: i32, msg: String) {
    if conn_id <= 0 || conn_id as usize > MAX_CONNS {
        return;
    }
    if let Ok(mut guard) = conns().lock() {
        if let Some(slot) = guard[(conn_id - 1) as usize].as_mut() {
            slot.last_error = msg;
        }
    }
}

#[no_mangle]
pub extern "C" fn ace_sqlite_abi_version() -> u32 {
    SQLITE_PROVIDER_ABI_VERSION
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_open(path_ptr: *const u8, path_len: usize) -> i32 {
    if path_len == 0 {
        return ERR_BAD_ARG;
    }
    let c_path = match bytes_to_cstring(path_ptr, path_len) {
        Ok(c) => c,
        Err(e) => return e,
    };
    let mut db: *mut ffi::sqlite3 = ptr::null_mut();
    let flags = ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_FULLMUTEX;
    let rc = ffi::sqlite3_open_v2(c_path.as_ptr(), &mut db, flags, ptr::null());
    if rc != ffi::SQLITE_OK {
        if !db.is_null() {
            ffi::sqlite3_close_v2(db);
        }
        return ERR_OPEN;
    }
    let Ok(mut guard) = conns().lock() else {
        ffi::sqlite3_close_v2(db);
        return ERR_SLOTS_FULL;
    };
    for (i, slot) in guard.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(ConnSlot {
                db,
                last_error: String::new(),
            });
            return (i + 1) as i32;
        }
    }
    ffi::sqlite3_close_v2(db);
    ERR_SLOTS_FULL
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_close(conn_id: i32) -> i32 {
    if conn_id <= 0 || conn_id as usize > MAX_CONNS {
        return ERR_HANDLE;
    }
    // Finalize any open statements bound to this connection first.
    if let Ok(mut st_guard) = stmts().lock() {
        for slot in st_guard.iter_mut() {
            if let Some(st) = slot {
                if st.conn_id == conn_id {
                    ffi::sqlite3_finalize(st.stmt);
                    *slot = None;
                }
            }
        }
    }
    let Ok(mut guard) = conns().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(conn_id - 1) as usize].take() else {
        return ERR_HANDLE;
    };
    let rc = ffi::sqlite3_close_v2(slot.db);
    if rc == ffi::SQLITE_OK {
        0
    } else {
        ERR_OPEN
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_exec(
    conn_id: i32,
    sql_ptr: *const u8,
    sql_len: usize,
) -> i32 {
    if conn_id <= 0 || conn_id as usize > MAX_CONNS {
        return ERR_HANDLE;
    }
    let c_sql = match bytes_to_cstring(sql_ptr, sql_len) {
        Ok(c) => c,
        Err(e) => return e,
    };
    let Ok(mut guard) = conns().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(conn_id - 1) as usize].as_mut() else {
        return ERR_HANDLE;
    };
    let mut err_ptr: *mut c_char = ptr::null_mut();
    let rc = ffi::sqlite3_exec(slot.db, c_sql.as_ptr(), None, ptr::null_mut(), &mut err_ptr);
    if !err_ptr.is_null() {
        let msg = CStr::from_ptr(err_ptr).to_string_lossy().into_owned();
        ffi::sqlite3_free(err_ptr as *mut _);
        slot.last_error = msg;
    }
    if rc == ffi::SQLITE_OK {
        slot.last_error.clear();
        ffi::sqlite3_changes(slot.db)
    } else if rc == ffi::SQLITE_BUSY {
        ERR_BUSY
    } else {
        if slot.last_error.is_empty() {
            slot.last_error = db_error_string(slot.db);
        }
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_prepare(
    conn_id: i32,
    sql_ptr: *const u8,
    sql_len: usize,
) -> i32 {
    if conn_id <= 0 || conn_id as usize > MAX_CONNS {
        return ERR_HANDLE;
    }
    if sql_ptr.is_null() || sql_len == 0 {
        return ERR_BAD_ARG;
    }
    let sql_bytes = std::slice::from_raw_parts(sql_ptr, sql_len);
    if sql_bytes.contains(&0) {
        return ERR_NUL;
    }
    let Ok(n_byte) = c_int::try_from(sql_len) else {
        return ERR_BAD_ARG;
    };
    let mut stmt: *mut ffi::sqlite3_stmt = ptr::null_mut();
    let rc = {
        let Ok(mut guard) = conns().lock() else {
            return ERR_HANDLE;
        };
        let Some(slot) = guard[(conn_id - 1) as usize].as_mut() else {
            return ERR_HANDLE;
        };
        let r = ffi::sqlite3_prepare_v2(
            slot.db,
            sql_bytes.as_ptr() as *const c_char,
            n_byte,
            &mut stmt,
            ptr::null_mut(),
        );
        if r != ffi::SQLITE_OK || stmt.is_null() {
            slot.last_error = db_error_string(slot.db);
            if !stmt.is_null() {
                ffi::sqlite3_finalize(stmt);
            }
            return ERR_SQL;
        }
        slot.last_error.clear();
        r
    };
    let _ = rc;

    let Ok(mut st_guard) = stmts().lock() else {
        ffi::sqlite3_finalize(stmt);
        return ERR_SLOTS_FULL;
    };
    for (i, slot) in st_guard.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(StmtSlot { conn_id, stmt });
            return (i + 1) as i32;
        }
    }
    ffi::sqlite3_finalize(stmt);
    ERR_SLOTS_FULL
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_bind_int(stmt_id: i32, param_idx: i32, val: i64) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || param_idx <= 0 {
        return if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
            ERR_HANDLE
        } else {
            ERR_BOUNDS
        };
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let rc = ffi::sqlite3_bind_int64(slot.stmt, param_idx, val);
    if rc == ffi::SQLITE_OK {
        0
    } else if rc == ffi::SQLITE_RANGE {
        ERR_BOUNDS
    } else {
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_bind_double(stmt_id: i32, param_idx: i32, val: f64) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || param_idx <= 0 {
        return if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
            ERR_HANDLE
        } else {
            ERR_BOUNDS
        };
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let rc = ffi::sqlite3_bind_double(slot.stmt, param_idx, val);
    if rc == ffi::SQLITE_OK {
        0
    } else if rc == ffi::SQLITE_RANGE {
        ERR_BOUNDS
    } else {
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_bind_text(
    stmt_id: i32,
    param_idx: i32,
    ptr: *const u8,
    len: usize,
) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || param_idx <= 0 {
        return if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
            ERR_HANDLE
        } else {
            ERR_BOUNDS
        };
    }
    if len > 0 && ptr.is_null() {
        return ERR_BAD_ARG;
    }
    let Ok(n_byte) = c_int::try_from(len) else {
        return ERR_BAD_ARG;
    };
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let raw_ptr = if len == 0 {
        b"\0".as_ptr() as *const c_char
    } else {
        ptr as *const c_char
    };
    let rc = ffi::sqlite3_bind_text(slot.stmt, param_idx, raw_ptr, n_byte, ffi::SQLITE_TRANSIENT());
    if rc == ffi::SQLITE_OK {
        0
    } else if rc == ffi::SQLITE_RANGE {
        ERR_BOUNDS
    } else {
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_bind_null(stmt_id: i32, param_idx: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || param_idx <= 0 {
        return if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
            ERR_HANDLE
        } else {
            ERR_BOUNDS
        };
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let rc = ffi::sqlite3_bind_null(slot.stmt, param_idx);
    if rc == ffi::SQLITE_OK {
        0
    } else if rc == ffi::SQLITE_RANGE {
        ERR_BOUNDS
    } else {
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_step(stmt_id: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let (stmt, conn_id) = {
        let Ok(guard) = stmts().lock() else {
            return ERR_HANDLE;
        };
        let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
            return ERR_HANDLE;
        };
        (slot.stmt, slot.conn_id)
    };
    let rc = ffi::sqlite3_step(stmt);
    match rc {
        ffi::SQLITE_ROW => 1,
        ffi::SQLITE_DONE => 0,
        ffi::SQLITE_BUSY => ERR_BUSY,
        _ => {
            let db = ffi::sqlite3_db_handle(stmt);
            set_conn_error(conn_id, db_error_string(db));
            ERR_SQL
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_column_count(stmt_id: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    ffi::sqlite3_column_count(slot.stmt)
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_column_type(stmt_id: i32, col: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let count = ffi::sqlite3_column_count(slot.stmt);
    if col < 0 || col >= count {
        return ERR_BOUNDS;
    }
    ffi::sqlite3_column_type(slot.stmt, col)
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_column_int(stmt_id: i32, col: i32) -> i64 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || col < 0 {
        return 0;
    }
    let Ok(guard) = stmts().lock() else {
        return 0;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return 0;
    };
    if col >= ffi::sqlite3_column_count(slot.stmt) {
        return 0;
    }
    ffi::sqlite3_column_int64(slot.stmt, col)
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_column_double(stmt_id: i32, col: i32) -> f64 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS || col < 0 {
        return 0.0;
    }
    let Ok(guard) = stmts().lock() else {
        return 0.0;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return 0.0;
    };
    if col >= ffi::sqlite3_column_count(slot.stmt) {
        return 0.0;
    }
    ffi::sqlite3_column_double(slot.stmt, col)
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_column_text(
    stmt_id: i32,
    col: i32,
    out_ptr: *mut u8,
    out_cap: usize,
) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let count = ffi::sqlite3_column_count(slot.stmt);
    if col < 0 || col >= count {
        return ERR_BOUNDS;
    }
    let text_ptr = ffi::sqlite3_column_text(slot.stmt, col);
    let len = ffi::sqlite3_column_bytes(slot.stmt, col).max(0) as usize;
    if out_ptr.is_null() && out_cap == 0 {
        return i32::try_from(len).unwrap_or(ERR_BOUNDS);
    }
    if out_ptr.is_null() || out_cap < len {
        return ERR_BOUNDS;
    }
    if len > 0 && !text_ptr.is_null() {
        ptr::copy_nonoverlapping(text_ptr, out_ptr, len);
    }
    i32::try_from(len).unwrap_or(ERR_BOUNDS)
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_reset(stmt_id: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let Ok(guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let rc = ffi::sqlite3_reset(slot.stmt);
    let _ = ffi::sqlite3_clear_bindings(slot.stmt);
    if rc == ffi::SQLITE_OK {
        0
    } else {
        ERR_SQL
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_finalize(stmt_id: i32) -> i32 {
    if stmt_id <= 0 || stmt_id as usize > MAX_STMTS {
        return ERR_HANDLE;
    }
    let Ok(mut guard) = stmts().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(stmt_id - 1) as usize].take() else {
        return ERR_HANDLE;
    };
    let _ = ffi::sqlite3_finalize(slot.stmt);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ace_sqlite_last_error(
    conn_id: i32,
    out_ptr: *mut u8,
    out_cap: usize,
) -> i32 {
    if conn_id <= 0 || conn_id as usize > MAX_CONNS {
        return ERR_HANDLE;
    }
    let Ok(guard) = conns().lock() else {
        return ERR_HANDLE;
    };
    let Some(slot) = guard[(conn_id - 1) as usize].as_ref() else {
        return ERR_HANDLE;
    };
    let bytes = slot.last_error.as_bytes();
    if out_ptr.is_null() && out_cap == 0 {
        return i32::try_from(bytes.len()).unwrap_or(ERR_BOUNDS);
    }
    if out_ptr.is_null() {
        return ERR_BAD_ARG;
    }
    let copy_len = bytes.len().min(out_cap);
    if copy_len > 0 {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out_ptr, copy_len);
    }
    i32::try_from(copy_len).unwrap_or(ERR_BOUNDS)
}
