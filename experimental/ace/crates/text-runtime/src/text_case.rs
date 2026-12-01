//! PLAN-1170 T-05: the ABI-C export of the uppercase helper (the mapping
//! itself is `case_table.rs`).

use core::ptr::{null_mut, write_volatile};

use super::case_table::{lower_into, lower_len, upper_into, upper_len};
use super::{rt_fail, try_alloc, utf8_check, ERR_INVALID_UTF8, ERR_LEN_NEGATIVE};

/// `ac_rt_own_upper(ptr, len, out_len) -> *mut u8`: the owned uppercase
/// copy of a strict-UTF-8 text (ABI-C: the trailing `*mut i32` carries the
/// length, or a negative runtime status with a null answer). An empty input
/// answers the ledger's valid-empty pair (null, 0), like `ac_rt_own_from_lit`.
#[no_mangle]
pub extern "system" fn ac_rt_own_upper(ptr: *const u8, len: i32, out_len: *mut i32) -> *mut u8 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return null_mut();
    }
    if utf8_check(ptr, len as u32).is_err() {
        rt_fail(ERR_INVALID_UTF8);
        unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
        return null_mut();
    }
    let text: &[u8] = if len == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(ptr, len as usize) }
    };
    // Two passes over the same validated bytes: size, then fill. The size
    // pass fails only if the result leaves the i32 length domain.
    let total = match upper_len(text) {
        Some(total) => total,
        None => {
            rt_fail(ERR_INVALID_UTF8);
            unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
            return null_mut();
        }
    };
    match try_alloc(total as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            null_mut()
        }
        Ok((p, _id)) => {
            let out = unsafe { core::slice::from_raw_parts_mut(p, total) };
            match upper_into(text, out) {
                Some(written) if written == total => {
                    unsafe { write_volatile(out_len, written as i32) };
                    p
                }
                _ => {
                    // Unreachable: the fill pass runs the same mapping over
                    // the same strictly validated bytes as the size pass.
                    rt_fail(ERR_INVALID_UTF8);
                    unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
                    null_mut()
                }
            }
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            null_mut()
        }
    }
}

/// `ac_rt_own_lower(ptr, len, out_len) -> *mut u8`: the owned lowercase
/// copy of a strict-UTF-8 text — `ac_rt_own_upper`'s exact shape with the
/// Final_Sigma rule applied (`av-core/src/av.rs:6910` is the reference).
#[no_mangle]
pub extern "system" fn ac_rt_own_lower(ptr: *const u8, len: i32, out_len: *mut i32) -> *mut u8 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return null_mut();
    }
    if utf8_check(ptr, len as u32).is_err() {
        rt_fail(ERR_INVALID_UTF8);
        unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
        return null_mut();
    }
    let text: &[u8] = if len == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(ptr, len as usize) }
    };
    let total = match lower_len(text) {
        Some(total) => total,
        None => {
            rt_fail(ERR_INVALID_UTF8);
            unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
            return null_mut();
        }
    };
    match try_alloc(total as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            null_mut()
        }
        Ok((p, _id)) => {
            let out = unsafe { core::slice::from_raw_parts_mut(p, total) };
            match lower_into(text, out) {
                Some(written) if written == total => {
                    unsafe { write_volatile(out_len, written as i32) };
                    p
                }
                _ => {
                    rt_fail(ERR_INVALID_UTF8);
                    unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
                    null_mut()
                }
            }
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            null_mut()
        }
    }
}
