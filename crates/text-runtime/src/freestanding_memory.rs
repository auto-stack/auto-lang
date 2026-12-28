use core::ffi::c_void;
use core::ptr::{read_volatile, write_volatile};

// Freestanding mem* for the no-CRT PE link: struct initialization and
// by-value moves in this crate lower to memcpy/memset libcalls. Keep volatile
// or asm loops so the compiler cannot pattern-match them back into a call to
// themselves.
#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    #[cfg(target_arch = "x86_64")]
    {
        if n != 0 {
            let d = dst.cast::<u8>();
            let s = src.cast::<u8>();
            let count = n;
            core::arch::asm!(
                "rep movsb",
                inout("rdi") d => _,
                inout("rsi") s => _,
                inout("rcx") count => _,
                options(nostack, preserves_flags),
            );
        }
        return dst;
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let dst = dst.cast::<u8>();
        let src = src.cast::<u8>();
        for i in 0..n {
            write_volatile(dst.add(i), read_volatile(src.add(i)));
        }
        dst.cast()
    }
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    if n == 0 || dst.cast_const() == src {
        return dst;
    }
    let dst_u8 = dst.cast::<u8>();
    let src_u8 = src.cast::<u8>();
    if (src_u8 as usize) < (dst_u8 as usize) && (src_u8 as usize).wrapping_add(n) > (dst_u8 as usize) {
        let mut i = n;
        while i >= 8 {
            i -= 8;
            let v = src_u8.add(i).cast::<u64>().read_unaligned();
            dst_u8.add(i).cast::<u64>().write_unaligned(v);
        }
        while i > 0 {
            i -= 1;
            write_volatile(dst_u8.add(i), read_volatile(src_u8.add(i)));
        }
        dst
    } else {
        memcpy(dst, src, n)
    }
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn memset(dst: *mut c_void, val: i32, n: usize) -> *mut c_void {
    #[cfg(target_arch = "x86_64")]
    {
        if n != 0 {
            let d = dst.cast::<u8>();
            let count = n;
            core::arch::asm!(
                "rep stosb",
                inout("rdi") d => _,
                inout("rcx") count => _,
                in("al") val as u8,
                options(nostack, preserves_flags),
            );
        }
        return dst;
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let dst = dst.cast::<u8>();
        let byte = val as u8;
        for i in 0..n {
            write_volatile(dst.add(i), byte);
        }
        dst.cast()
    }
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    let a = a.cast::<u8>();
    let b = b.cast::<u8>();
    let mut i = 0usize;
    while i + 8 <= n {
        let va = a.add(i).cast::<u64>().read_unaligned();
        let vb = b.add(i).cast::<u64>().read_unaligned();
        if va != vb {
            break;
        }
        i += 8;
    }
    while i < n {
        let (x, y) = (read_volatile(a.add(i)), read_volatile(b.add(i)));
        if x != y {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    memcmp(a, b, n)
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub unsafe extern "C" fn strlen(s: *const u8) -> usize {
    let mut n = 0usize;
    while *s.add(n) != 0 {
        n += 1;
    }
    n
}

// Prebuilt `core` rlib references `rust_eh_personality` from `.eh_frame`
// metadata on Linux targets; under `panic=abort` it is never invoked.
#[cfg(target_os = "linux")]
#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub extern "C" fn rust_eh_personality() {}
