//! Private C ABI for checked A2R widget imports, embedded in the generated module.

use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Arg {
    pub kind: u32,
    pub word: u64,
    pub len: usize,
}

pub const TEXT: u32 = 1;
pub const INT: u32 = 2;
pub const BOOL: u32 = 3;
pub const FLOAT: u32 = 4;

impl Arg {
    pub fn text(value: &str) -> Self {
        Self {
            kind: TEXT,
            word: value.as_ptr() as u64,
            len: value.len(),
        }
    }

    pub fn int(value: i32) -> Self {
        Self {
            kind: INT,
            word: u64::from(value as u32),
            len: 0,
        }
    }

    pub fn boolean(value: bool) -> Self {
        Self {
            kind: BOOL,
            word: u64::from(value),
            len: 0,
        }
    }

    pub fn float(value: f32) -> Self {
        Self {
            kind: FLOAT,
            word: u64::from(value.to_bits()),
            len: 0,
        }
    }
}

pub type TextSink = unsafe extern "C" fn(*mut c_void, *const u8, usize);
pub type Call = unsafe extern "C" fn(
    *const u8,
    usize,
    *const Arg,
    usize,
    *mut i64,
    TextSink,
    *mut c_void,
) -> i32;
