use std::sync::atomic::{AtomicUsize, Ordering};
#[link(name = "cb_c")]
extern "C" {
    fn combine(cb: extern "C" fn(f64, f64) -> f64, a: f64, b: f64) -> f64;
    fn install(cb: extern "C" fn(*const i32, i32) -> i32, ctx: *const i32, n: i32) -> i32;
    fn twice(
        x: i32,
        factor: f64,
        done: extern "C" fn(u64, i32, i64),
        id: u64,
        cancel: *const u8,
    ) -> i32;
}
static FACTOR: i32 = 3;
static CALLS: AtomicUsize = AtomicUsize::new(0);
extern "C" fn mul(ctx: *const i32, n: i32) -> i32 {
    unsafe { *ctx * n }
}
extern "C" fn add(a: f64, b: f64) -> f64 {
    a * 2. + b
}
extern "C" fn done(id: u64, status: i32, value: i64) {
    if (id, status, value) == (0x100000001, 0, 45) {
        CALLS.fetch_add(1, Ordering::SeqCst);
    }
}
fn main() {
    unsafe {
        assert_eq!(combine(add, 1.25, 4.), 6.5);
        assert_eq!(install(mul, &FACTOR, 21), 63);
        assert_eq!(twice(18, 2.5, done, 0x100000001, &0), 0);
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    }
    println!("Rust->C 3");
}
