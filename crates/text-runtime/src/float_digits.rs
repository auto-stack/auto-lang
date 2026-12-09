//! PLAN-1170 T-05: the console float text — the PURE half (no `super`
//! dependency, so a host test can include this file verbatim and compare
//! against Rust's own formatting. The ABI wrapper lives in `float_text.rs`.
//!
//! PLAN-1170 T-05: the console text of an `f64`/`f32` — AV's rule exactly,
//! with a shortest-round-trip decimal printer written for `no_std`.
//!
//! THE RULE (transcribed from `av-core/src/av.rs`: `fmt_console_f64` for the
//! f64 lanes and the inline F32 arm of the console print):
//!
//! * NaN → `NaN`; ±∞ → `Infinity` / `-Infinity`;
//! otherwise, with `r = round(v)` (half away from zero): when
//!   `|v - r| < 1e-9` AND `|r| < 1e15`, print `r` as an integer;
//! * otherwise Rust's `format!("{v}")`.
//!
//! Both constants keep the float type's own value (`1e-9f32`, `1e15f32` are
//! not `1e-9`, `1e15`), and every comparison above is evaluated EXACTLY in
//! integer arithmetic — no float instruction, no libm call (the runtime
//! links against kernel32 only).
//!
//! THE PRINTER: Steele & White / Dragon4 "free-format" digit generation over
//! a fixed-limb integer. The value is `m·2^e`; its rounding interval is
//! `(v - gap/2, v + gap/2)`, closed only when `m` is even (round-to-even
//! ties). Starting at the decimal scale that puts the value in `[0.1, 1)`,
//! each step takes `d = floor(10·r / s)` and stops as soon as rounding the
//! current digit down lands on or below the lower boundary, or rounding it
//! up lands on or above the upper boundary. When both hold in the same step
//! the closer candidate wins, and an exact tie rounds up (Rust's own rule:
//! 39756.8125f32 prints 39756.813). That is
//! the shortest decimal in the interval — the digit string of Rust's
//! `Display`. `Display` never switches to an exponent, so the digits are
//! laid out in plain positional notation (`0.0000001`; `1e20` is a `1`
//! followed by twenty zeros).
//!
//! Integer rule and printer are total on every finite bit pattern by
//! construction. Any internal inconsistency (limb overflow, a non-exact
//! rescale) answers `None` instead of wrong text; the caller turns that into
//! a runtime status.

/// Limb count. The widest intermediates: `m·10^325` for the least subnormal
/// (53 + 1081 bits) and `2^1074·10` on the other side; each digit step
/// multiplies the numerator side by 10 at most 40 times (+134 bits). Twenty
/// limbs = 1280 bits.
const LIMBS: usize = 20;

/// Fixed-width unsigned integer: little-endian limbs, always trimmed (the
/// top limb is nonzero unless the value is zero), no panicking paths.
struct Big {
    limbs: [u64; LIMBS],
    /// Significant limbs; always `1..=LIMBS` (zero is `len == 1`).
    len: usize,
}

impl Big {
    fn zero() -> Big {
        Big {
            limbs: [0; LIMBS],
            len: 1,
        }
    }

    fn from_u64(v: u64) -> Big {
        let mut b = Big::zero();
        b.limbs[0] = v;
        b
    }

    #[inline]
    fn limb(&self, i: usize) -> u64 {
        // SAFETY: every caller passes `i < self.len <= LIMBS`.
        unsafe { *self.limbs.get_unchecked(i) }
    }

    #[inline]
    fn set_limb(&mut self, i: usize, v: u64) {
        // SAFETY: same invariant as `limb`.
        unsafe { *self.limbs.get_unchecked_mut(i) = v }
    }

    fn is_zero(&self) -> bool {
        (0..self.len).all(|i| self.limb(i) == 0)
    }

    fn trim(&mut self) {
        while self.len > 1 && self.limb(self.len - 1) == 0 {
            self.len -= 1;
        }
    }

    fn cmp_to(&self, other: &Big) -> core::cmp::Ordering {
        use core::cmp::Ordering;
        if self.len != other.len {
            return self.len.cmp(&other.len);
        }
        let mut i = self.len;
        while i > 0 {
            i -= 1;
            let ord = self.limb(i).cmp(&other.limb(i));
            if ord != Ordering::Equal {
                return ord;
            }
        }
        Ordering::Equal
    }

    fn clone_big(&self) -> Big {
        Big {
            limbs: self.limbs,
            len: self.len,
        }
    }

    /// `self <<= bits`; `false` when the result leaves `LIMBS`.
    fn shl(&mut self, bits: usize) -> bool {
        if self.is_zero() {
            return true;
        }
        let whole = bits / 64;
        let part = bits % 64;
        let top = 64 - self.limb(self.len - 1).leading_zeros() as usize;
        let need = (self.len - 1) * 64 + top + bits;
        if need > LIMBS * 64 {
            return false;
        }
        let new_len = (need + 63) / 64;
        // High → low so the sources are still intact when they are read.
        for dst in (whole..new_len).rev() {
            let src = dst - whole;
            let lo = if src < self.len { self.limb(src) } else { 0 };
            let hi = if part == 0 || src == 0 || src - 1 >= self.len {
                0
            } else {
                self.limb(src - 1) >> (64 - part)
            };
            self.set_limb(dst, if part == 0 { lo } else { (lo << part) | hi });
        }
        for dst in 0..whole {
            self.set_limb(dst, 0);
        }
        self.len = new_len;
        true
    }

    /// `self *= m`; `false` when the result leaves `LIMBS`.
    fn mul_small(&mut self, m: u64) -> bool {
        if m == 0 {
            self.limbs = [0; LIMBS];
            self.len = 1;
            return true;
        }
        let mut carry: u64 = 0;
        for i in 0..self.len {
            let product = (self.limb(i) as u128) * (m as u128) + u128::from(carry);
            self.set_limb(i, product as u64);
            carry = (product >> 64) as u64;
        }
        if carry != 0 {
            if self.len == LIMBS {
                return false;
            }
            self.set_limb(self.len, carry);
            self.len += 1;
        }
        true
    }

    /// `self *= 10^k`; `false` when the result leaves `LIMBS`.
    fn mul_pow10(&mut self, k: u32) -> bool {
        const CHUNK: u64 = 1_000_000_000_000_000_000; // 10^18, fits u64
        let mut left = k;
        while left >= 18 {
            if !self.mul_small(CHUNK) {
                return false;
            }
            left -= 18;
        }
        let mut rest = 1u64;
        for _ in 0..left {
            rest *= 10;
        }
        self.mul_small(rest)
    }

    /// `self -= other`; `false` when `other > self`.
    fn sub(&mut self, other: &Big) -> bool {
        if self.cmp_to(other) == core::cmp::Ordering::Less {
            return false;
        }
        let mut borrow = false;
        for i in 0..self.len {
            let take = if i < other.len { other.limb(i) } else { 0 };
            let (d1, b1) = self.limb(i).overflowing_sub(take);
            let (d2, b2) = d1.overflowing_sub(u64::from(borrow));
            self.set_limb(i, d2);
            borrow = b1 || b2;
        }
        self.trim();
        true
    }

    /// `self += other`; `false` when the result leaves `LIMBS`.
    fn add(&mut self, other: &Big) -> bool {
        let wide = self.len.max(other.len);
        let mut carry = 0u64;
        for i in 0..wide {
            if i == self.len {
                self.set_limb(i, 0);
                self.len += 1;
            }
            let take = if i < other.len { other.limb(i) } else { 0 };
            let (s1, c1) = self.limb(i).overflowing_add(take);
            // `s1` having overflowed implies `s1 < limb`, so the second add
            // cannot overflow too: the carry out is at most 1.
            let (s2, c2) = s1.overflowing_add(carry);
            self.set_limb(i, s2);
            carry = (c1 as u64) + (c2 as u64);
        }
        if carry != 0 {
            if self.len == LIMBS {
                return false;
            }
            self.set_limb(self.len, carry);
            self.len += 1;
        }
        self.trim();
        true
    }

    /// `self /= d` (2 <= d <= 2^63) by shift-subtract long division; the
    /// remainder. Written out because a `u128 / u64` would call the
    /// compiler-builtins `__udivti3`, which a kernel32-only PE cannot link.
    fn div_small(&mut self, d: u64) -> u64 {
        let mut rem: u64 = 0;
        let mut i = self.len * 64;
        while i > 0 {
            i -= 1;
            let slot = i / 64;
            let bit = (self.limb(slot) >> (i % 64)) & 1;
            // `rem < d <= 2^63`: the doubled remainder cannot overflow.
            rem = (rem << 1) | bit;
            if rem >= d {
                rem -= d;
                self.set_limb(slot, self.limb(slot) | (1 << (i % 64)));
            } else {
                self.set_limb(slot, self.limb(slot) & !(1 << (i % 64)));
            }
        }
        self.trim();
        rem
    }
}

const PREC_F32: u32 = 24;
const PREC_F64: u32 = 53;

/// Exponent-field width: 8 for `f32`, 11 for `f64`.
fn field_width(prec: u32) -> u32 {
    if prec == PREC_F32 {
        8
    } else {
        11
    }
}

enum Value {
    Nan,
    Infinite(bool),
    Finite { sign: bool, m: u64, e: i32 },
}

/// Classify the raw bits of a float with significand width `prec`. A finite
/// value is `m·2^e` with `m` an integer (hidden bit folded in, subnormals
/// included; `m == 0` is zero).
fn classify(bits: u64, prec: u32) -> Value {
    let fw = field_width(prec);
    let frac_bits = prec - 1;
    let sign = (bits >> (fw + frac_bits)) & 1 == 1;
    let field = (bits >> frac_bits) & ((1 << fw) - 1);
    let frac = bits & ((1u64 << frac_bits) - 1);
    let bias = (1 << (fw - 1)) - 1;
    if field == (1 << fw) - 1 {
        if frac == 0 {
            Value::Infinite(sign)
        } else {
            Value::Nan
        }
    } else if field == 0 {
        Value::Finite {
            sign,
            m: frac,
            e: 1 - bias - frac_bits as i32,
        }
    } else {
        Value::Finite {
            sign,
            m: frac | (1u64 << frac_bits),
            e: field as i32 - bias - frac_bits as i32,
        }
    }
}

/// The rule's two constants, each kept at ITS float type's exact value.
/// `T_*` are the bits of `1e-9` (`f64` / `f32`); `LIMIT_*` is the `1e15` of
/// the type as an integer (`1e15f32` is 999999986991104, not 10^15). Pinned
/// against the float expressions by the native test `plan1170_t05_text.rs`.
pub const T_F64: u64 = 0x3E11_2E0B_E826_D695;
pub const T_F32: u64 = 0x3089_705F;
pub const LIMIT_F64: u64 = 1_000_000_000_000_000;
pub const LIMIT_F32: u64 = 999_999_986_991_104;

/// AV's integer branch for the finite `(sign, m, e)`, `v = m·2^e`:
/// `r = round(v)` half away from zero; applies when `|v - r| < 1e-9` and
/// `|r| < 1e15` (both constants of the value's own type), text `r` as an
/// integer. Answers `Ok(Some(len))` (text written), `Ok(None)` (the rule
/// does not apply: the `{}` branch is required) or `None` (internal
/// inconsistency).
fn rule_integer(sign: bool, m: u64, e: i32, prec: u32, out: &mut [u8]) -> Option<Option<usize>> {
    let (rounded, diff_num) = if e >= 0 {
        // An integer already. `m << e` must stay a u64: `checked_shl` only
        // guards the shift AMOUNT, so the width is checked here (a wider
        // value is >= 2^63, far above either limit: the `{}` branch).
        let width = 64 - m.leading_zeros();
        if width + e as u32 > 63 {
            return Some(None);
        }
        (m << e, 0)
    } else {
        let shift = (-e) as usize;
        if shift >= 64 {
            // `m < 2^53 <= 2^(shift-1)`: strictly below the rounding half of 0.
            (0u64, m)
        } else {
            let q = m >> shift;
            let rem = m & ((1u64 << shift) - 1);
            let half = 1u64 << (shift - 1);
            if rem >= half {
                (q + 1, (1u64 << shift) - rem)
            } else {
                (q, rem)
            }
        }
    };
    let limit = if prec == PREC_F32 {
        LIMIT_F32
    } else {
        LIMIT_F64
    };
    if rounded >= limit {
        return Some(None);
    }
    // `|v - r|` is `diff_num·2^e`; the type's `1e-9` is `tm·2^te`. Compare
    // the two exactly after bringing them to a common power of two.
    if diff_num != 0 {
        let t_bits = if prec == PREC_F32 { T_F32 } else { T_F64 };
        let Value::Finite { m: tm, e: te, .. } = classify(t_bits, prec) else {
            return None;
        };
        let mut lhs = Big::from_u64(diff_num);
        let mut rhs = Big::from_u64(tm);
        if e >= te {
            if !lhs.shl((e - te) as usize) {
                return None;
            }
        } else if !rhs.shl((te - e) as usize) {
            return None;
        }
        if lhs.cmp_to(&rhs) != core::cmp::Ordering::Less {
            return Some(None);
        }
    }
    // Decimal of the magnitude (at most 16 digits); a sign only for nonzero.
    let mut buf = [0u8; 20];
    let mut at = buf.len();
    let mut v = rounded;
    loop {
        at -= 1;
        buf[at] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut w = 0usize;
    if sign && rounded != 0 {
        w = put(out, w, b"-")?;
    }
    let len = put(out, w, &buf[at..])?;
    Some(Some(len))
}

/// Rust-`Display` text of the finite magnitude `m·2^e` (`prec` = 24 for
/// `f32`, 53 for `f64`): the shortest round-trip digits in positional
/// notation. The byte length, or `None` on an internal inconsistency.
fn display_into(m: u64, e: i32, prec: u32, out: &mut [u8]) -> Option<usize> {
    if m == 0 {
        return put(out, 0, b"0");
    }
    let min_m = 1u64 << (prec - 1);
    // Rounding interval in integer units of `s`, with r/s = v exactly. The
    // high gap is half an ulp, the low gap half an ulp below a power of two
    // (the least significand of a binade) and a whole ulp otherwise.
    let low_units = if m == min_m { 1u64 } else { 2 };
    let mut r = Big::from_u64(m);
    let mut s = Big::from_u64(1);
    let mut mp;
    let mut mm;
    if e >= 2 {
        // Unit 1: quarter-ulps are 2^(e-2) units.
        if !r.shl(e as usize) {
            return None;
        }
        mp = Big::from_u64(2);
        if !mp.shl((e - 2) as usize) {
            return None;
        }
        mm = Big::from_u64(low_units);
        if !mm.shl((e - 2) as usize) {
            return None;
        }
    } else {
        // Unit 2^(e-2) = one quarter-ulp: s = 2^(2-e), r = 4m.
        if !r.shl(2) || !s.shl((2 - e) as usize) {
            return None;
        }
        mp = Big::from_u64(2);
        mm = Big::from_u64(low_units);
    }
    let inclusive = m % 2 == 0;
    // Decimal scale: `k` digits stand before the point. `1233/4096` is a
    // lower approximation of log10(2); the loop below repairs the estimate.
    let top = (64 - m.leading_zeros() as i32 - 1) + e;
    let mut k = (top * 1233).div_euclid(4096) + 1;
    if k >= 0 {
        if !s.mul_pow10(k as u32) {
            return None;
        }
    } else if !scale_three(&mut r, &mut mp, &mut mm, (-k) as u32) {
        return None;
    }
    // Repair so that v·10^(1-k) is in [1, 10): the first digit is 1..=9.
    for _ in 0..4 {
        let mut ten_r = r.clone_big();
        if !ten_r.mul_small(10) {
            return None;
        }
        if ten_r.cmp_to(&s) == core::cmp::Ordering::Less {
            // scale too large: v·10^(1-k) < 1
            if k >= 1 {
                if s.div_small(10) != 0 {
                    return None;
                }
            } else if !scale_three(&mut r, &mut mp, &mut mm, 1) {
                return None;
            }
            k -= 1;
            continue;
        }
        let mut ten_s = s.clone_big();
        if !ten_s.mul_small(10) {
            return None;
        }
        if ten_r.cmp_to(&ten_s) != core::cmp::Ordering::Less {
            // scale too small: v·10^(1-k) >= 10
            if k >= 0 {
                if !s.mul_small(10) {
                    return None;
                }
            } else if !div_three(&mut r, &mut mp, &mut mm) {
                return None;
            }
            k += 1;
            continue;
        }
        break;
    }
    let mut digits = [0u8; 40];
    let mut n = 0usize;
    loop {
        if n >= digits.len() {
            return None;
        }
        if !r.mul_small(10) || !mp.mul_small(10) || !mm.mul_small(10) {
            return None;
        }
        // d = floor(10·r / s), by repeated subtraction (d is at most 9).
        let mut d = 0u64;
        while r.cmp_to(&s) != core::cmp::Ordering::Less {
            if !r.sub(&s) {
                return None;
            }
            d += 1;
            if d > 9 {
                return None;
            }
        }
        // Rounding this digit up leaves the interval when r + mp >= s, down
        // when r - mm <= 0. A boundary itself counts only when inclusive.
        let mut high = r.clone_big();
        if !high.add(&mp) {
            return None;
        }
        let high_ord = high.cmp_to(&s);
        let up = high_ord == core::cmp::Ordering::Greater
            || (high_ord == core::cmp::Ordering::Equal && inclusive);
        let low_ord = mm.cmp_to(&r); // r - mm <=> 0  exactly as  mm <=> r
        let down = low_ord == core::cmp::Ordering::Greater
            || (low_ord == core::cmp::Ordering::Equal && inclusive);
        let last = match (up, down) {
            (false, false) => {
                digits[n] = d as u8;
                n += 1;
                continue;
            }
            (true, false) => d + 1,
            (false, true) => d,
            (true, true) => {
                // Both candidates lie in the interval: the closer one wins;
                // an exact tie (the value ends in a half) rounds UP — the
                // rule Rust's own shortest printer applies (pinned by the
                // host test against `format!("{v}")`: 39756.8125f32 is
                // `39756.813`, not `39756.812`).
                let mut twice = r.clone_big();
                if !twice.mul_small(2) {
                    return None;
                }
                match twice.cmp_to(&s) {
                    core::cmp::Ordering::Less => d,
                    core::cmp::Ordering::Greater | core::cmp::Ordering::Equal => d + 1,
                }
            }
        };
        digits[n] = last as u8;
        n += 1;
        break;
    }
    // Carry a rounded-up 10 (…9 → …0 with a carry, possibly out of the
    // first digit), then drop trailing zeros.
    let mut i = n;
    while i > 0 && digits[i - 1] == 10 {
        i -= 1;
        digits[i] = 0;
        if i == 0 {
            digits[0] = 1;
            k += 1;
            break;
        }
        digits[i - 1] += 1;
    }
    while n > 1 && digits[n - 1] == 0 {
        n -= 1;
    }
    let digit = |i: usize| b'0' + digits[i];
    if k <= 0 {
        // 0.[zeros]digits
        let mut w = put(out, 0, b"0.")?;
        w = fill(out, w, b'0', (-k) as usize)?;
        return append_digits(out, w, n, digit);
    }
    if k as usize >= n {
        // digits[zeros]
        let w = append_digits(out, 0, n, digit)?;
        return fill(out, w, b'0', k as usize - n);
    }
    let point = k as usize;
    let w = append_digits(out, 0, point, digit)?;
    let w = put(out, w, b".")?;
    append_digits(out, w, n - point, |i| digit(point + i))
}

fn scale_three(r: &mut Big, mp: &mut Big, mm: &mut Big, k: u32) -> bool {
    r.mul_pow10(k) && mp.mul_pow10(k) && mm.mul_pow10(k)
}

/// Divide the three numerator-side values by 10. Exact by construction: each
/// carries the factor 10^-k with k <= -1; a nonzero remainder is refused.
fn div_three(r: &mut Big, mp: &mut Big, mm: &mut Big) -> bool {
    r.div_small(10) == 0 && mp.div_small(10) == 0 && mm.div_small(10) == 0
}

fn put(out: &mut [u8], at: usize, s: &[u8]) -> Option<usize> {
    let room = out.get_mut(at..)?;
    if room.len() < s.len() {
        return None;
    }
    room[..s.len()].copy_from_slice(s);
    Some(at + s.len())
}

fn fill(out: &mut [u8], at: usize, byte: u8, count: usize) -> Option<usize> {
    let room = out.get_mut(at..)?;
    if room.len() < count {
        return None;
    }
    room[..count].fill(byte);
    Some(at + count)
}

fn append_digits(
    out: &mut [u8],
    at: usize,
    count: usize,
    digit: impl Fn(usize) -> u8,
) -> Option<usize> {
    let room = out.get_mut(at..)?;
    if room.len() < count {
        return None;
    }
    room[..count]
        .iter_mut()
        .enumerate()
        .for_each(|(i, slot)| *slot = digit(i));
    Some(at + count)
}

/// Rust `format!("{v}")` of the float `bits` (`f32` when `is_f32`): `NaN`,
/// `inf`/`-inf`, `-0` for negative zero, else the shortest digits.
pub fn rust_display_into(is_f32: bool, bits: u64, out: &mut [u8]) -> Option<usize> {
    let prec = if is_f32 { PREC_F32 } else { PREC_F64 };
    match classify(bits, prec) {
        Value::Nan => put(out, 0, b"NaN"),
        Value::Infinite(sign) => put(out, 0, if sign { b"-inf" } else { b"inf" }),
        Value::Finite { sign, m, e } => {
            let w = if sign { put(out, 0, b"-")? } else { 0 };
            let len = display_into(m, e, prec, out.get_mut(w..)?)?;
            Some(w + len)
        }
    }
}

/// AV's console text of the float `bits` (`f32` when `is_f32`): the rule in
/// the module comment. The byte length, or `None` on an internal
/// inconsistency (never wrong text).
pub fn console_into(is_f32: bool, bits: u64, out: &mut [u8]) -> Option<usize> {
    let prec = if is_f32 { PREC_F32 } else { PREC_F64 };
    match classify(bits, prec) {
        Value::Nan => put(out, 0, b"NaN"),
        Value::Infinite(sign) => put(out, 0, if sign { b"-Infinity" } else { b"Infinity" }),
        Value::Finite { sign, m, e } => match rule_integer(sign, m, e, prec, out)? {
            Some(len) => Some(len),
            None => rust_display_into(is_f32, bits, out),
        },
    }
}
