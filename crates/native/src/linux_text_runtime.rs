#![no_std]
#![allow(non_snake_case)]
use core::panic::PanicInfo;
#[panic_handler]
fn ph(_: &PanicInfo) -> ! {
    loop {}
}

const ERR_LEN_NEGATIVE: i32 = -2;
const ERR_INVALID_UTF8: i32 = -7;
const ERR_RANGE_OOB: i32 = -10;

unsafe fn utf8_scalar_at(ptr: *const u8, len: u32, idx: u32) -> Result<u32, i32> {
    // Validate + count scalars first (the mirror of utf8_check).
    let mut pos: u32 = 0;
    let mut scalars: u32 = 0;
    while pos < len {
        let b0 = core::ptr::read_volatile(ptr.add(pos as usize));
        let seq: u32 = match b0 {
            0x00..=0x7F => 1,
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => return Err(ERR_INVALID_UTF8),
        };
        if pos + seq > len {
            return Err(ERR_INVALID_UTF8);
        }
        let mut i: u32 = 1;
        while i < seq {
            let bc = core::ptr::read_volatile(ptr.add((pos + i) as usize));
            if bc & 0xC0 != 0x80 {
                return Err(ERR_INVALID_UTF8);
            }
            i += 1;
        }
        pos += seq;
        scalars += 1;
    }
    if idx >= scalars {
        return Err(ERR_RANGE_OOB);
    }
    let mut pos: u32 = 0;
    let mut sc: u32 = 0;
    while pos < len {
        let b0 = core::ptr::read_volatile(ptr.add(pos as usize));
        let seq: u32 = match b0 {
            0x00..=0x7F => 1,
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        if sc == idx {
            let value: u32 = match seq {
                1 => b0 as u32,
                2 => {
                    let b1 = core::ptr::read_volatile(ptr.add((pos + 1) as usize)) as u32;
                    ((b0 as u32 & 0x1F) << 6) | (b1 & 0x3F)
                }
                3 => {
                    let b1 = core::ptr::read_volatile(ptr.add((pos + 1) as usize)) as u32;
                    let b2 = core::ptr::read_volatile(ptr.add((pos + 2) as usize)) as u32;
                    ((b0 as u32 & 0x0F) << 12) | ((b1 & 0x3F) << 6) | (b2 & 0x3F)
                }
                _ => {
                    let b1 = core::ptr::read_volatile(ptr.add((pos + 1) as usize)) as u32;
                    let b2 = core::ptr::read_volatile(ptr.add((pos + 2) as usize)) as u32;
                    let b3 = core::ptr::read_volatile(ptr.add((pos + 3) as usize)) as u32;
                    ((b0 as u32 & 0x07) << 18)
                        | ((b1 & 0x3F) << 12)
                        | ((b2 & 0x3F) << 6)
                        | (b3 & 0x3F)
                }
            };
            return Ok(value);
        }
        pos += seq;
        sc += 1;
    }
    Err(ERR_RANGE_OOB)
}

#[no_mangle]
pub extern "system" fn ac_rt_char_at(ptr: *const u8, len: i32, idx: i32) -> i32 {
    if idx < 0 {
        return ERR_RANGE_OOB;
    }
    if len < 0 {
        return ERR_LEN_NEGATIVE;
    }
    match unsafe { utf8_scalar_at(ptr, len as u32, idx as u32) } {
        Ok(value) => value as i32,
        Err(code) => code,
    }
}
