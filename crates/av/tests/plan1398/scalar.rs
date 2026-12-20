//! auto-ffi provider scalar_r/1 target=TARGET profile=scalar.v1
use std::sync::atomic::{AtomicU64, Ordering};
static CALLS: AtomicU64 = AtomicU64::new(0);

// auto-ffi fn mix symbol=r.mix.v1 form=pure ret=f64
pub fn mix(a: i64, b: f32, c: u32, d: f64, e: f32, f: u64, g: f64) -> f64 {
    CALLS.fetch_add(1, Ordering::Relaxed);
    a as f64 + 2. * b as f64 + 3. * c as f64 + 4. * d + 5. * e as f64 + 6. * f as f64 + 7. * g
}
// auto-ffi fn ninth symbol=r.ninth.v1 form=pure ret=f32
pub fn ninth(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32, i: f32) -> f32 {
    a + 2. * b + 3. * c + 4. * d + 5. * e + 6. * f + 7. * g + 8. * h + 9. * i
}
// auto-ffi fn spill symbol=r.spill.v1 form=pure ret=u64
pub fn spill(
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    g: u64,
    x: f64,
    h: u64,
    i: u64,
    y: f32,
    j: u64,
    k: u64,
    l: u64,
    m: u64,
    n: u64,
) -> u64 {
    a + 2 * b
        + 3 * c
        + 4 * d
        + 5 * e
        + 6 * f
        + 7 * g
        + 8 * h
        + 9 * i
        + 10 * j
        + 11 * k
        + 12 * l
        + 13 * m
        + 14 * n
        + 15 * x as u64
        + 16 * y as u64
}
// auto-ffi fn fps symbol=r.fps.v1 form=pure ret=f64
pub fn fps(
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    g: f64,
    h: f64,
    i: f32,
    x: u64,
    j: f64,
) -> f64 {
    a + 2. * b
        + 3. * c
        + 4. * d
        + 5. * e
        + 6. * f
        + 7. * g
        + 8. * h
        + 9. * i as f64
        + 10. * j
        + 11. * x as f64
}
// auto-ffi fn lane symbol=r.lane.v1 form=pure ret=u64
pub fn lane(a: i64, b: f32, c: u32, d: f64, e: f32, f: u64, g: f64, index: u32) -> u64 {
    [
        a as u64,
        b.to_bits() as u64,
        c as u64,
        d.to_bits(),
        e.to_bits() as u64,
        f,
        g.to_bits(),
    ][index as usize]
}
// auto-ffi fn version symbol=r.version.v1 form=pure ret=i32
pub fn version() -> i32 {
    1398
}
// auto-ffi fn negate symbol=r.negate.v1 form=pure ret=i32
pub fn negate(n: i32) -> i32 {
    -n
}
// auto-ffi fn high symbol=r.high.v1 form=pure ret=i64
pub fn high(n: i64) -> i64 {
    n
}
// auto-ffi fn truth symbol=r.truth.v1 form=pure ret=bool
pub fn truth(flag: bool) -> bool {
    !flag
}
// auto-ffi fn glyph symbol=r.glyph.v1 form=pure ret=char
pub fn glyph(code: char) -> char {
    code
}
// auto-ffi fn single symbol=r.single.v1 form=pure ret=f32
pub fn single(x: f32) -> f32 {
    x
}
// auto-ffi fn dbl symbol=r.dbl.v1 form=pure ret=f64
pub fn dbl(x: f64) -> f64 {
    x
}
// auto-ffi fn touch symbol=r.touch.v1 form=pure ret=void
pub fn touch(n: u64) {
    CALLS.fetch_add(n, Ordering::Relaxed);
}
// auto-ffi fn count symbol=r.count.v1 form=pure ret=u64
pub fn count() -> u64 {
    CALLS.load(Ordering::Relaxed)
}
// auto-ffi fn checked symbol=r.checked.v1 form=fallible errors=neg:-1
pub fn checked(a: f64, b: f64, c: f64, d: f64, e: f64) -> Option<f64> {
    if e < 0. {
        None
    } else {
        Some(a + b + c + d + e)
    }
}
// auto-ffi fn bits symbol=r.bits.v1 form=pure ret=u32
pub fn bits(word: u32) -> u32 {
    word
}
