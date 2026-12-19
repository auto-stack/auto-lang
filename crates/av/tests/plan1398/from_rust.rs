// Typed consumer of scalar.h. All signatures are fixed, including lane widths.
#[link(name = "scalar_c")]
extern "C" {
    fn mix(a: i64, b: f32, c: u32, d: f64, e: f32, f: u64, g: f64) -> f64;
    fn ninth(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32, i: f32) -> f32;
    fn spill(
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
    ) -> u64;
    fn fps(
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
    ) -> f64;
    fn lane(a: i64, b: f32, c: u32, d: f64, e: f32, f: u64, g: f64, index: u32) -> u64;
}
fn main() {
    // SAFETY: the loader holds the linked test library for this process.
    // These scalar prototypes mirror scalar.h, called only by this main thread.
    unsafe {
        for (e, g, want) in [
            (5.5, 7.25, 146.25),
            (6.5, 7.25, 151.25),
            (5.5, 8.25, 153.25),
        ] {
            assert_eq!(mix(1, 2.5, 3, 4.25, e, 6, g), want);
        }
        assert_eq!(ninth(1., 2., 3., 4., 5., 6., 7., 8., 9.), 285.);
        assert_eq!(
            spill(1, 2, 3, 4, 5, 6, 7, 15., 8, 9, 16., 10, 11, 12, 13, 14),
            1496
        );
        assert_eq!(fps(1., 2., 3., 4., 5., 6., 7., 8., 9., 11, 10.), 506.);
        let bits = [
            0xfffffffe00000001,
            0x40200000,
            3,
            0x4011000000000000,
            0x80000000,
            0x200000001,
            0x401d000000000000,
        ];
        for (i, want) in bits.into_iter().enumerate() {
            assert_eq!(
                lane(-8589934591, 2.5, 3, 4.25, -0., 8589934593, 7.25, i as u32),
                want
            );
        }
    }
    println!("Rust->C 146.25 151.25 153.25 285 1496 506 bits=7");
}
