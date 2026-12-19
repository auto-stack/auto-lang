//! auto-ffi provider cb_r/1 target=TARGET profile=ace.foreign.source/1

// auto-ffi fn combine symbol=r.combine form=pure ret=f64
pub fn combine(cb: extern "C" fn(f64, f64) -> f64, a: f64, b: f64) -> f64 {
    cb(a,b)
}

type Worker = extern "C" fn(*mut std::ffi::c_void, i32) -> i32;
static SAVED: std::sync::Mutex<Option<(Worker,usize)>> = std::sync::Mutex::new(None);

// auto-ffi fn install symbol=r.install form=pure ret=i32 storable=cb
pub fn install(cb: extern "C" fn(*mut std::ffi::c_void, i32) -> i32, ctx: *mut std::ffi::c_void, n: i32) -> i32 {
    let token = ctx as usize;
    *SAVED.lock().unwrap() = Some((cb,token));
    std::thread::spawn(move || cb(token as *mut _, n)).join().unwrap()
}

// auto-ffi fn cached symbol=r.cached form=pure ret=i32
pub fn cached(n: i32) -> i32 {
    let (cb,token) = SAVED.lock().unwrap().unwrap();
    cb(token as *mut _, n)
}

// auto-ffi fn twice symbol=r.twice form=pure ret=i32 async=true
pub fn twice(x: i32, factor: f64) -> i32 {
    (x as f64 * factor) as i32
}

// auto-ffi fn checked symbol=r.checked form=fallible ret=i32 errors=bad:-7 async=true
pub fn checked(x: i32) -> Result<i32,i32> {
    if x < 0 { Err(-7) } else { Ok(x*2) }
}
