//! PLAN-1170 T-05: the ABI-C exports of the console float text. The rule
//! and the printer are documented (and host-tested) in `float_digits.rs`.

use super::float_digits::console_into;
use super::{rt_fail, try_alloc, ERR_SHIM};

/// Capacity of the render scratch: the longest text is the f64 `{}` branch
/// of a least-subnormal neighbourhood (`0.` + up to 323 zeros + 17 digits,
/// 342 bytes with the sign) or of the top binade (309 + 17 digits).
const TEXT_CAP: usize = 400;

/// Owned-buffer copy of `render`'s text (ABI-C: trailing `*mut i32` length,
/// or a negative runtime status with a null answer) — the shape of
/// `ac_rt_own_display_i64`.
fn owned_text(render: impl FnOnce(&mut [u8]) -> Option<usize>, out_len: *mut i32) -> *mut u8 {
    use core::ptr::{null_mut, write_volatile};
    let mut buf = [0u8; TEXT_CAP];
    let len = match render(&mut buf) {
        Some(len) => len,
        None => {
            rt_fail(ERR_SHIM);
            unsafe { write_volatile(out_len, ERR_SHIM) };
            return null_mut();
        }
    };
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            // `try_alloc(0)`: the valid-empty pair. Unreachable in practice
            // (every text has at least one byte) but kept for the contract.
            unsafe { write_volatile(out_len, 0) };
            null_mut()
        }
        Ok((p, _id)) => {
            let mut w = 0usize;
            while w < len {
                unsafe { write_volatile(p.add(w), buf[w]) };
                w += 1;
            }
            unsafe { write_volatile(out_len, len as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            null_mut()
        }
    }
}

/// `ac_rt_own_console_f64(bits, out_len) -> *mut u8`: AV's console text of
/// the `f64` whose IEEE bits are the I64 carrier `bits`.
#[no_mangle]
pub extern "system" fn ac_rt_own_console_f64(bits: i64, out_len: *mut i32) -> *mut u8 {
    owned_text(|out| console_into(false, bits as u64, out), out_len)
}

/// `ac_rt_own_console_f32(bits, out_len) -> *mut u8`: the same for the `f32`
/// whose bits are the I32 carrier `bits`.
#[no_mangle]
pub extern "system" fn ac_rt_own_console_f32(bits: i32, out_len: *mut i32) -> *mut u8 {
    owned_text(|out| console_into(true, bits as u32 as u64, out), out_len)
}
