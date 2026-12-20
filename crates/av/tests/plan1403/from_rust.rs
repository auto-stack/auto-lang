#[repr(C)]
struct Small3(u8, u8, u8);
#[repr(C)]
struct Trio(f32, f32, f32);
#[repr(C)]
struct Pair(f64, f64);
#[repr(C)]
struct Quad(Pair, Pair);
#[repr(C)]
struct Mix(f64, i64);
#[repr(C)]
struct Large(u64, u64, u64);

#[link(name = "agg_c")]
extern "C" {
    fn bump(v: Small3) -> Small3;
    fn rotate(v: Trio, f: f32) -> Trio;
    fn swapq(n: i32, v: Quad, d: f64) -> Quad;
    fn mixed(v: Mix, n: i64, d: f64) -> Mix;
    fn big(k: u64, v: Large, j: u64) -> Large;
    fn pressure(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, g: f64, v: Trio, h: f64) -> Pair;
}
fn main() {
    unsafe {
        let Small3(a, b, c) = bump(Small3(10, 20, 30));
        assert_eq!((a, b, c), (11, 22, 33));
        let Trio(x, y, z) = rotate(Trio(1., 2., 4.), 1.5);
        assert_eq!((x, y, z), (5.5, -0.5, 3.));
        let Quad(Pair(a, b), Pair(c, d)) = swapq(3, Quad(Pair(1., 2.), Pair(4., 8.)), 2.5);
        assert_eq!((a, b, c, d), (10.5, 1., 5., 4.));
        let Mix(x, n) = mixed(Mix(1.25, -7), 5, 3.25);
        assert_eq!((x, n), (4.5, -12));
        let Large(a, b, c) = big(2, Large(11, 22, 33), 5);
        assert_eq!((a, b, c), (35, 110, 18));
        let Pair(a, b) = pressure(1., 2., 3., 4., 5., 6., 7., Trio(1., 2., 4.), 8.);
        assert_eq!((a, b), (29., 34.));
    }
    println!("Rust->C 6");
}
