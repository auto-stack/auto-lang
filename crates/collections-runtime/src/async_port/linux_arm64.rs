//! PLAN-1479: Zero-CRT Linux AArch64 async completion port backend.
//!
//! Uses only Linux AArch64 raw syscalls (`SYS_FUTEX = 98`,
//! `SYS_CLOCK_GETTIME = 113`) — zero libc, zero pthread imports.
//! All table operations hold `LOCK`. `wait()` releases `LOCK` only while
//! parked in `futex`, and computes a single `CLOCK_MONOTONIC` deadline before
//! entering the loop so `EINTR` or spurious wakeups never extend the timeout
//! and concurrent completions are never lost.

use super::*;
use core::arch::asm;
use core::ptr::{addr_of_mut, write};
use core::sync::atomic::{AtomicU32, Ordering};

const SYS_FUTEX: isize = 98;
const SYS_CLOCK_GETTIME: isize = 113;

const CLOCK_MONOTONIC: usize = 1;

const FUTEX_WAIT_PRIVATE: u32 = 128;
const FUTEX_WAKE_PRIVATE: u32 = 129;
const FUTEX_WAIT_BITSET_PRIVATE: u32 = 9 | 128;
const FUTEX_BITSET_MATCH_ANY: u32 = 0xFFFF_FFFF;

const EINTR: isize = -4;
const EAGAIN: isize = -11;
const ETIMEDOUT: isize = -110;

const CANCELLED: i32 = -2147483641;

/// 3-state futex mutex: 0 = unlocked, 1 = locked uncontended, 2 = locked contended.
static LOCK: AtomicU32 = AtomicU32::new(0);
/// Monotonic wakeup sequence counter bumped under `LOCK` before every wake.
static COND_SEQ: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[inline(always)]
unsafe fn sc2(nr: isize, a0: usize, a1: usize) -> isize {
    let ret: isize;
    asm!(
        "svc #0",
        in("x8") nr,
        inlateout("x0") a0 => ret,
        in("x1") a1,
        options(nostack),
    );
    ret
}

#[inline(always)]
unsafe fn sc6(
    nr: isize,
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
) -> isize {
    let ret: isize;
    asm!(
        "svc #0",
        in("x8") nr,
        inlateout("x0") a0 => ret,
        in("x1") a1,
        in("x2") a2,
        in("x3") a3,
        in("x4") a4,
        in("x5") a5,
        options(nostack),
    );
    ret
}

#[inline(always)]
unsafe fn futex_wait_private(addr: *const u32, expected: u32, timeout: *const Timespec) -> isize {
    sc6(
        SYS_FUTEX,
        addr as usize,
        FUTEX_WAIT_PRIVATE as usize,
        expected as usize,
        timeout as usize,
        0,
        0,
    )
}

#[inline(always)]
unsafe fn futex_wait_bitset_private(
    addr: *const u32,
    expected: u32,
    abs_monotonic_deadline: *const Timespec,
) -> isize {
    sc6(
        SYS_FUTEX,
        addr as usize,
        FUTEX_WAIT_BITSET_PRIVATE as usize,
        expected as usize,
        abs_monotonic_deadline as usize,
        0,
        FUTEX_BITSET_MATCH_ANY as usize,
    )
}

#[inline(always)]
unsafe fn futex_wake_private(addr: *const u32, count: i32) {
    let _ = sc6(
        SYS_FUTEX,
        addr as usize,
        FUTEX_WAKE_PRIVATE as usize,
        count as usize,
        0,
        0,
        0,
    );
}

pub(super) unsafe fn async_ports_lock() {
    if LOCK
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        while LOCK.swap(2, Ordering::Acquire) != 0 {
            let _ = futex_wait_private(LOCK.as_ptr(), 2, core::ptr::null());
        }
    }
}

pub(super) unsafe fn async_ports_unlock() {
    if LOCK.swap(0, Ordering::Release) == 2 {
        futex_wake_private(LOCK.as_ptr(), 1);
    }
}

// Called under `LOCK`. Raw `CLOCK_MONOTONIC` + `futex` need no runtime init,
// but verify the kernel monotonic clock is readable before publishing a slot.
pub(super) unsafe fn init() -> bool {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    sc2(
        SYS_CLOCK_GETTIME,
        CLOCK_MONOTONIC,
        addr_of_mut!(ts) as usize,
    ) == 0
}

// Always called under `LOCK` after mutating slot state.
pub(super) unsafe fn wake() {
    COND_SEQ.fetch_add(1, Ordering::Release);
    futex_wake_private(COND_SEQ.as_ptr(), i32::MAX);
}

/// PLAN-1480: Monotonic millisecond clock via raw `SYS_CLOCK_GETTIME` (zero libc).
#[allow(dead_code)]
pub(super) unsafe fn now_monotonic_ms() -> Option<i64> {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if sc2(
        SYS_CLOCK_GETTIME,
        CLOCK_MONOTONIC,
        addr_of_mut!(ts) as usize,
    ) != 0
    {
        return None;
    }
    Some(
        ts.tv_sec
            .saturating_mul(1000)
            .saturating_add(ts.tv_nsec / 1_000_000),
    )
}

unsafe fn deadline(ms: i32) -> Result<Option<Timespec>, ()> {
    if ms <= 0 {
        return Ok(None);
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if sc2(
        SYS_CLOCK_GETTIME,
        CLOCK_MONOTONIC,
        addr_of_mut!(ts) as usize,
    ) != 0
    {
        return Err(());
    }
    let ms64 = i64::from(ms);
    let total_nsec = ts.tv_nsec + (ms64 % 1000) * 1_000_000;
    ts.tv_sec = ts
        .tv_sec
        .saturating_add(ms64 / 1000 + total_nsec / 1_000_000_000);
    ts.tv_nsec = total_nsec % 1_000_000_000;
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
    let mut timed_out = false;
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
            // this waiter was re-acquiring the lock.
            ASYNC_STATE_FREE if waited => return CANCELLED,
            ASYNC_STATE_PENDING => {}
            _ => return INVALID,
        }
        // Re-check completion BEFORE acting on timeout so a racing
        // completion that already owns the slot always wins.
        if timed_out || until.is_err() || timeout_ms == 0 {
            (*slot).state = ASYNC_STATE_CANCELLED;
            FLAGS[idx].store(1, Ordering::Release);
            wake();
            return CANCELLED;
        }
        waited = true;
        // Snapshot sequence while still holding `LOCK` so any `wake()` after
        // unlock bumps `COND_SEQ` and turns a racing futex wait into EAGAIN.
        let seq = COND_SEQ.load(Ordering::Acquire);
        async_ports_unlock();
        let rc = match &until {
            Ok(Some(abs_dl)) => futex_wait_bitset_private(COND_SEQ.as_ptr(), seq, abs_dl),
            Ok(None) => futex_wait_private(COND_SEQ.as_ptr(), seq, core::ptr::null()),
            Err(()) => unreachable!(),
        };
        async_ports_lock();
        if rc == ETIMEDOUT {
            timed_out = true;
        } else if rc < 0 && rc != EAGAIN && rc != EINTR {
            // Unexpected kernel refusal: fail closed by cancelling slot.
            timed_out = true;
        }
    }
}
