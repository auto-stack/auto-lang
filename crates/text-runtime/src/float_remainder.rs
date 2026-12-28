// ---------------------------------------------------------------------------
// PLAN-1167 D-1167-04: the float-remainder libcalls.
//
// The native lane emits `fmod`/`fmodf` as IMPORTS (the exe lane resolves them
// from the CRT). An AC module DLL links only these no_std runtimes — no CRT —
// so the very same import needs a definition here. The algorithm is the
// classic exact one (integer remainder of the normalized significands): IEEE
// `fmod` is exact, so every intermediate here is exact too, and a module's
// `%` matches the interpreter bit for bit.
// ---------------------------------------------------------------------------

/// `fmod` on the raw bits: `(|x| mod |y|)` with x's sign, NaN for a zero
/// divisor / infinite or NaN input.
pub fn fmod_pure(x: f64, y: f64) -> f64 {
    let mut uxi = x.to_bits();
    let uyi = y.to_bits();
    let mut ex = ((uxi >> 52) & 0x7ff) as i32;
    let ey = ((uyi >> 52) & 0x7ff) as i32;
    let sx = uxi >> 63;
    if (uyi << 1) == 0 || y.is_nan() || ex == 0x7ff {
        // y == 0, y NaN or x NaN/Inf: (x*y)/(x*y) is the NaN they all answer.
        return (x * y) / (x * y);
    }
    if (uxi << 1) <= (uyi << 1) {
        if (uxi << 1) == (uyi << 1) {
            return 0.0 * x;
        }
        return x;
    }
    // Normalize x and y: the significand carries its implicit bit, and `ex`
    // / `ey` become the unbiased exponents the loop walks.
    if ex == 0 {
        let mut i = uxi << 12;
        while (i >> 63) == 0 {
            ex -= 1;
            i <<= 1;
        }
        uxi <<= -ex + 1;
    } else {
        uxi &= u64::MAX >> 12;
        uxi |= 1u64 << 52;
    }
    let mut uyi = uyi;
    if ey == 0 {
        let mut ey = ey;
        let mut i = uyi << 12;
        while (i >> 63) == 0 {
            ey -= 1;
            i <<= 1;
        }
        uyi <<= -ey + 1;
        return fmod_scaled(uxi, uyi, ex, ey, sx);
    }
    uyi &= u64::MAX >> 12;
    uyi |= 1u64 << 52;
    fmod_scaled(uxi, uyi, ex, ey, sx)
}

/// The long-division loop over normalized significands (exact).
fn fmod_scaled(mut uxi: u64, uyi: u64, mut ex: i32, ey: i32, sx: u64) -> f64 {
    while ex > ey {
        let i = uxi.wrapping_sub(uyi);
        if (i >> 63) == 0 {
            if i == 0 {
                return 0.0 * f64::from_bits(sx << 63);
            }
            uxi = i;
        }
        uxi <<= 1;
        ex -= 1;
    }
    let i = uxi.wrapping_sub(uyi);
    if (i >> 63) == 0 {
        if i == 0 {
            return 0.0 * f64::from_bits(sx << 63);
        }
        uxi = i;
    }
    while (uxi >> 52) == 0 {
        uxi <<= 1;
        ex -= 1;
    }
    // Scale the result back: re-insert the exponent, or shift a subnormal.
    if ex > 0 {
        uxi -= 1u64 << 52;
        uxi |= (ex as u64) << 52;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx << 63;
    f64::from_bits(uxi)
}

/// `fmodf`, the f32 twin (same algorithm at 23-bit precision).
pub fn fmodf_pure(x: f32, y: f32) -> f32 {
    let mut uxi = x.to_bits();
    let uyi = y.to_bits();
    let mut ex = ((uxi >> 23) & 0xff) as i32;
    let ey = ((uyi >> 23) & 0xff) as i32;
    let sx = uxi >> 31;
    if (uyi << 1) == 0 || y.is_nan() || ex == 0xff {
        return (x * y) / (x * y);
    }
    if (uxi << 1) <= (uyi << 1) {
        if (uxi << 1) == (uyi << 1) {
            return 0.0 * x;
        }
        return x;
    }
    if ex == 0 {
        let mut i = uxi << 9;
        while (i >> 31) == 0 {
            ex -= 1;
            i <<= 1;
        }
        uxi <<= -ex + 1;
    } else {
        uxi &= u32::MAX >> 9;
        uxi |= 1u32 << 23;
    }
    let mut uyi = uyi;
    let mut ey = ey;
    if ey == 0 {
        let mut i = uyi << 9;
        while (i >> 31) == 0 {
            ey -= 1;
            i <<= 1;
        }
        uyi <<= -ey + 1;
    } else {
        uyi &= u32::MAX >> 9;
        uyi |= 1u32 << 23;
    }
    while ex > ey {
        let i = uxi.wrapping_sub(uyi);
        if (i >> 31) == 0 {
            if i == 0 {
                return 0.0 * f32::from_bits(sx << 31);
            }
            uxi = i;
        }
        uxi <<= 1;
        ex -= 1;
    }
    let i = uxi.wrapping_sub(uyi);
    if (i >> 31) == 0 {
        if i == 0 {
            return 0.0 * f32::from_bits(sx << 31);
        }
        uxi = i;
    }
    while (uxi >> 23) == 0 {
        uxi <<= 1;
        ex -= 1;
    }
    if ex > 0 {
        uxi -= 1u32 << 23;
        uxi |= (ex as u32) << 23;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx << 31;
    f32::from_bits(uxi)
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    fmod_pure(x, y)
}

#[cfg_attr(not(feature = "static-host"), no_mangle)]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    fmodf_pure(x, y)
}
