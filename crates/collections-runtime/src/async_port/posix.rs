//! All table operations hold MUTEX. A condition wait temporarily releases it,
//! so no reference into the table may survive across a pthread wait.
use super::*;
use core::mem::MaybeUninit;
use core::ptr::{addr_of_mut, write};
use libc::*;

static mut MUTEX: pthread_mutex_t = PTHREAD_MUTEX_INITIALIZER;
static mut COND: MaybeUninit<pthread_cond_t> = MaybeUninit::uninit();
static mut READY: bool = false;
const CANCELLED: i32 = -2147483641;

pub(super) unsafe fn async_ports_lock() {
    assert_eq!(pthread_mutex_lock(addr_of_mut!(MUTEX)), 0);
}

pub(super) unsafe fn async_ports_unlock() {
    assert_eq!(pthread_mutex_unlock(addr_of_mut!(MUTEX)), 0);
}

// Called only under MUTEX. Fail open() before publishing a slot if the
// platform cannot provide a monotonic clock for this condition variable.
pub(super) unsafe fn init() -> bool {
    if !READY {
        let mut attr = MaybeUninit::uninit();
        if pthread_condattr_init(attr.as_mut_ptr()) != 0 {
            return false;
        }
        READY = pthread_condattr_setclock(attr.as_mut_ptr(), CLOCK_MONOTONIC) == 0
            && pthread_cond_init(addr_of_mut!(COND).cast(), attr.as_ptr()) == 0;
        pthread_condattr_destroy(attr.as_mut_ptr());
    }
    READY
}

pub(super) unsafe fn wake() {
    // A single condition is shared by unrelated slots.
    pthread_cond_broadcast(addr_of_mut!(COND).cast());
}

/// PLAN-1480: Monotonic millisecond clock via POSIX `CLOCK_MONOTONIC`.
#[allow(dead_code)]
pub(super) unsafe fn now_monotonic_ms() -> Option<i64> {
    let mut ts = MaybeUninit::uninit();
    if clock_gettime(CLOCK_MONOTONIC, ts.as_mut_ptr()) != 0 {
        return None;
    }
    let ts = ts.assume_init();
    Some(
        (ts.tv_sec as i64)
            .saturating_mul(1000)
            .saturating_add((ts.tv_nsec as i64) / 1_000_000),
    )
}

unsafe fn deadline(ms: i32) -> Result<Option<timespec>, ()> {
    if ms < 0 {
        return Ok(None);
    }
    let mut ts = MaybeUninit::uninit();
    if clock_gettime(CLOCK_MONOTONIC, ts.as_mut_ptr()) != 0 {
        return Err(());
    }
    let mut ts = ts.assume_init();
    ts.tv_nsec += i64::from(ms % 1000) * 1_000_000;
    ts.tv_sec += i64::from(ms / 1000) + ts.tv_nsec / 1_000_000_000;
    ts.tv_nsec %= 1_000_000_000;
    Ok(Some(ts))
}

pub(super) unsafe fn wait(
    idx: usize,
    generation: u32,
    timeout_ms: i32,
    out_status: *mut i32,
    out_value: *mut i64,
) -> i32 {
    let slot = addr_of_mut!(ACE_ASYNC_PORTS[idx]);
    let until = deadline(timeout_ms);
    let mut rc = 0;
    let mut waited = false;
    loop {
        if (*slot).generation != generation {
            return CANCELLED;
        }
        match (*slot).state {
            ASYNC_STATE_COMPLETED => {
                write(out_status, (*slot).status);
                write(out_value, (*slot).value);
                (*slot).state = ASYNC_STATE_FREE;
                return 0;
            }
            ASYNC_STATE_CANCELLED => return CANCELLED,
            // A late completion may have retired a cancelled slot while
            // this waiter was re-acquiring the mutex.
            ASYNC_STATE_FREE if waited => return CANCELLED,
            ASYNC_STATE_PENDING => {}
            _ => return INVALID,
        }
        // Re-check the predicate before acting on timeout. A racing
        // completion that already owns the slot wins.
        if rc != 0 || until.is_err() || timeout_ms == 0 {
            (*slot).state = ASYNC_STATE_CANCELLED;
            FLAGS[idx].store(1, Ordering::Release);
            wake();
            return CANCELLED;
        }
        waited = true;
        let cv = addr_of_mut!(COND).cast();
        let mutex = addr_of_mut!(MUTEX);
        rc = match &until {
            Ok(Some(ts)) => pthread_cond_timedwait(cv, mutex, ts),
            Ok(None) => pthread_cond_wait(cv, mutex),
            Err(()) => unreachable!(),
        };
    }
}
