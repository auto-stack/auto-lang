//! auto-ffi provider agg_r/1 target=TARGET profile=ace.foreign.source/1
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Small3 {
    pub a: u8,
    pub b: u8,
    pub c: u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Trio {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair {
    pub a: f64,
    pub b: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Quad {
    pub lo: Pair,
    pub hi: Pair,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mix {
    pub x: f64,
    pub n: i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Large {
    pub a: u64,
    pub b: u64,
    pub c: u64,
}

// auto-ffi fn bump symbol=r.bump form=pure ret=struct:Small3
pub fn bump(v: Small3) -> Small3 {
    Small3 {
        a: v.a + 1,
        b: v.b + 2,
        c: v.c + 3,
    }
}
// auto-ffi fn rotate symbol=r.rotate form=pure ret=struct:Trio
pub fn rotate(v: Trio, f: f32) -> Trio {
    Trio {
        x: v.z + f,
        y: v.x - f,
        z: v.y * f,
    }
}
// auto-ffi fn swapq symbol=r.swapq form=pure ret=struct:Quad
pub fn swapq(n: i32, v: Quad, d: f64) -> Quad {
    Quad {
        lo: Pair {
            a: v.hi.b + d,
            b: v.hi.a - n as f64,
        },
        hi: Pair {
            a: v.lo.b * d,
            b: v.lo.a + n as f64,
        },
    }
}
// auto-ffi fn mixed symbol=r.mixed form=pure ret=struct:Mix
pub fn mixed(v: Mix, n: i64, d: f64) -> Mix {
    Mix {
        x: v.x + d,
        n: v.n - n,
    }
}
// auto-ffi fn big symbol=r.big form=pure ret=struct:Large
pub fn big(k: u64, v: Large, j: u64) -> Large {
    Large {
        a: v.c + k,
        b: v.b * j,
        c: v.a + k + j,
    }
}
// auto-ffi fn pressure symbol=r.pressure form=pure ret=struct:Pair
pub fn pressure(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, g: f64, v: Trio, h: f64) -> Pair {
    Pair {
        a: a + b + c + d + e + f + g + v.x as f64,
        b: v.y as f64 + 2. * v.z as f64 + 3. * h,
    }
}
