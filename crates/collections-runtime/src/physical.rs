//! OS observations, separate from requested bytes and arena pages. The OS
//! maintains process peak commit even when a short allocation escapes polling.
#[cfg(windows)]
#[repr(C)]
struct Counters {
    cb: u32,
    faults: u32,
    sizes: [usize; 9],
}
#[cfg(windows)]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, bytes: u32) -> i32;
}
static mut BASE: usize = 0;
static mut PEAK: usize = 0;
static mut STARTED: bool = false;
static mut HEALTHY: bool = true;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn linux_sample_bytes() -> Option<usize> {
    let mut buf = [0u8; 128];
    let n = unsafe { crate::linux_os::read_proc_file(b"/proc/self/statm\0", &mut buf) };
    if n <= 0 {
        return None;
    }
    let slice = &buf[..n as usize];
    let mut i = 0usize;
    let mut first = 0usize;
    while i < slice.len() && slice[i].is_ascii_digit() {
        first = first
            .saturating_mul(10)
            .saturating_add((slice[i] - b'0') as usize);
        i += 1;
    }
    while i < slice.len() && slice[i] == b' ' {
        i += 1;
    }
    let mut rss = 0usize;
    let mut saw_rss = false;
    while i < slice.len() && slice[i].is_ascii_digit() {
        rss = rss
            .saturating_mul(10)
            .saturating_add((slice[i] - b'0') as usize);
        saw_rss = true;
        i += 1;
    }
    let pages = if saw_rss && rss > 0 { rss } else { first };
    Some(pages.saturating_mul(crate::arena::page_size()))
}

#[inline(always)]
pub fn begin() {
    if unsafe { !STARTED } {
        begin_cold();
    }
}

#[cold]
#[inline(never)]
fn begin_cold() {
    unsafe {
        if !STARTED {
            #[cfg(windows)]
            {
                let mut c = Counters {
                    cb: core::mem::size_of::<Counters>() as u32,
                    faults: 0,
                    sizes: [0; 9],
                };
                HEALTHY = K32GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    &mut c,
                    core::mem::size_of::<Counters>() as u32,
                ) != 0;
                BASE = c.sizes[8];
                PEAK = c.sizes[7];
            }
            #[cfg(all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ))]
            {
                if let Some(v) = linux_sample_bytes() {
                    HEALTHY = true;
                    BASE = v;
                    PEAK = v;
                } else {
                    HEALTHY = false;
                    BASE = 0;
                    PEAK = 0;
                }
            }
            STARTED = true;
        }
    }
}
pub struct Observation {
    pub base: u64,
    pub current: u64,
    pub peak_commit: u64,
    pub delta: u64,
    pub ok: bool,
}
pub fn finish() -> Observation {
    begin();
    unsafe {
        #[cfg(windows)]
        {
            let mut c = Counters {
                cb: core::mem::size_of::<Counters>() as u32,
                faults: 0,
                sizes: [0; 9],
            };
            let ok = K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut c,
                core::mem::size_of::<Counters>() as u32,
            ) != 0;
            Observation {
                base: BASE as u64,
                current: c.sizes[8] as u64,
                peak_commit: c.sizes[7] as u64,
                delta: c.sizes[7].saturating_sub(BASE) as u64,
                ok: HEALTHY && ok && BASE > 0 && c.sizes[7] > 0 && c.sizes[8] > 0,
            }
        }
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            let (ok, current) = match linux_sample_bytes() {
                Some(v) => (true, v),
                None => (false, 0),
            };
            let peak = PEAK.max(current);
            PEAK = peak;
            Observation {
                base: BASE as u64,
                current: current as u64,
                peak_commit: peak as u64,
                delta: peak.saturating_sub(BASE) as u64,
                ok: HEALTHY && ok && BASE > 0 && current > 0,
            }
        }
    }
}
