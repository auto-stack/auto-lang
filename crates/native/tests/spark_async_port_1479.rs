//! PLAN-1479 T-03: Direct lifecycle & concurrency verification of the zero-CRT
//! Linux AArch64 `async_port/linux_arm64.rs` futex + CLOCK_MONOTONIC backend.
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use core::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::{
    sync::{atomic::AtomicBool, Arc},
    thread,
    time::{Duration, Instant},
};

const INVALID: i32 = -23;
const ACE_ASYNC_PORT_CAP: usize = 256;
const ASYNC_STATE_FREE: u8 = 0;
const ASYNC_STATE_PENDING: u8 = 1;
const ASYNC_STATE_COMPLETED: u8 = 2;
const ASYNC_STATE_CANCELLED: u8 = 3;

#[derive(Clone, Copy)]
struct AsyncPortSlot {
    generation: u32,
    state: u8,
    status: i32,
    value: i64,
}

impl AsyncPortSlot {
    const fn empty() -> Self {
        Self {
            generation: 0,
            state: ASYNC_STATE_FREE,
            status: 0,
            value: 0,
        }
    }
}

static mut ACE_ASYNC_PORTS: [AsyncPortSlot; ACE_ASYNC_PORT_CAP] =
    [AsyncPortSlot::empty(); ACE_ASYNC_PORT_CAP];
static FLAGS: [AtomicU8; ACE_ASYNC_PORT_CAP] = [const { AtomicU8::new(0) }; ACE_ASYNC_PORT_CAP];
static ACE_ASYNC_LATE_DROPPED: AtomicU64 = AtomicU64::new(0);

#[path = "../../collections-runtime/src/async_port/linux_arm64.rs"]
mod linux_arm64;

use linux_arm64::{async_ports_lock, async_ports_unlock};

#[inline]
fn encode(idx: usize, gen: u32) -> u64 {
    ((idx as u64) & 0xFF) | ((gen as u64) << 8)
}

#[inline]
fn decode(slot_id: u64) -> (usize, u32) {
    ((slot_id & 0xFF) as usize, (slot_id >> 8) as u32)
}

unsafe fn open() -> u64 {
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let Some(i) = slots.iter().position(|s| s.state == ASYNC_STATE_FREE) else {
        async_ports_unlock();
        return 0;
    };
    if !linux_arm64::init() {
        async_ports_unlock();
        return 0;
    }
    FLAGS[i].store(0, Ordering::Release);
    let next_gen = slots[i].generation.wrapping_add(1).max(1);
    slots[i] = AsyncPortSlot {
        generation: next_gen,
        state: ASYNC_STATE_PENDING,
        status: 0,
        value: 0,
    };
    let sid = encode(i, next_gen);
    async_ports_unlock();
    sid
}

unsafe fn complete(ctx: u64, status: i32, value: i64) {
    let (idx, gen) = decode(ctx);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation != gen {
        ACE_ASYNC_LATE_DROPPED.fetch_add(1, Ordering::SeqCst);
        async_ports_unlock();
        return;
    }
    if slot.state == ASYNC_STATE_PENDING {
        slot.state = ASYNC_STATE_COMPLETED;
        slot.status = status;
        slot.value = value;
        linux_arm64::wake();
    } else if slot.state == ASYNC_STATE_CANCELLED {
        slot.state = ASYNC_STATE_FREE;
        ACE_ASYNC_LATE_DROPPED.fetch_add(1, Ordering::SeqCst);
    } else {
        ACE_ASYNC_LATE_DROPPED.fetch_add(1, Ordering::SeqCst);
    }
    async_ports_unlock();
}

unsafe fn cancel_flag_ptr(slot_id: u64) -> *const u8 {
    let (idx, generation) = decode(slot_id);
    async_ports_lock();
    let slot = ACE_ASYNC_PORTS[idx];
    let ptr = if slot.generation == generation && slot.state == ASYNC_STATE_PENDING {
        FLAGS[idx].as_ptr().cast_const()
    } else {
        core::ptr::null()
    };
    async_ports_unlock();
    ptr
}

unsafe fn cancel(slot_id: u64) {
    let (idx, gen) = decode(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation == gen && slot.state == ASYNC_STATE_PENDING {
        slot.state = ASYNC_STATE_CANCELLED;
        FLAGS[idx].store(1, Ordering::Release);
        linux_arm64::wake();
    }
    async_ports_unlock();
}

unsafe fn wait(slot_id: u64, timeout_ms: i32, out_status: *mut i32, out_value: *mut i64) -> i32 {
    let (idx, gen) = decode(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 || out_status.is_null() || out_value.is_null() {
        return INVALID;
    }
    async_ports_lock();
    let rc = linux_arm64::wait(idx, gen, timeout_ms, out_status, out_value);
    async_ports_unlock();
    rc
}

unsafe fn abort_submit(slot_id: u64) {
    let (idx, gen) = decode(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation == gen && slot.state == ASYNC_STATE_PENDING {
        FLAGS[idx].store(1, Ordering::Release);
        slot.state = ASYNC_STATE_FREE;
        linux_arm64::wake();
    }
    async_ports_unlock();
}

unsafe fn free_count() -> u64 {
    async_ports_lock();
    let slots = &*core::ptr::addr_of!(ACE_ASYNC_PORTS);
    let free = slots.iter().filter(|s| s.state == ASYNC_STATE_FREE).count() as u64;
    async_ports_unlock();
    free
}

unsafe fn late_dropped_count() -> u64 {
    ACE_ASYNC_LATE_DROPPED.load(Ordering::SeqCst)
}

#[test]
fn arm64_zero_crt_futex_port_lifecycle_and_races() {
    unsafe {
        const CANCELLED: i32 = -2147483641;
        let (mut status, mut value) = (1, 2);
        let free0 = free_count();
        assert_eq!(free0, 256);
        let late0 = late_dropped_count();

        // 1. Complete-before-wait with zero timeout; completed wins over cancel.
        let pre = open();
        assert_eq!(free_count(), 255);
        complete(pre, 0, 1234);
        cancel(pre);
        assert_eq!(wait(pre, 0, &mut status, &mut value), 0);
        assert_eq!((status, value), (0, 1234));
        assert_eq!(free_count(), 256);

        // 2. Zero-timeout immediate poll while pending -> CANCELLED, slot held until late complete.
        let z = open();
        let zflag = cancel_flag_ptr(z).cast::<AtomicU8>();
        assert_eq!((*zflag).load(Ordering::Acquire), 0);
        assert_eq!(wait(z, 0, &mut status, &mut value), CANCELLED);
        assert_eq!((*zflag).load(Ordering::Acquire), 1);
        assert_eq!(free_count(), 255);
        complete(z, 0, 777);
        assert_eq!(free_count(), 256);
        assert_eq!(late_dropped_count(), late0 + 1);

        // 3. Finite monotonic timeout (15ms) -> CANCELLED, elapsed >= 15ms, single deadline.
        let a = open();
        let aflag = cancel_flag_ptr(a).cast::<AtomicU8>();
        let t0 = Instant::now();
        assert_eq!(wait(a, 15, &mut status, &mut value), CANCELLED);
        assert!(t0.elapsed() >= Duration::from_millis(15));
        assert_eq!((*aflag).load(Ordering::Acquire), 1);
        assert_eq!(free_count(), 255);

        // Open slot B while A is cancelled-awaiting-late-complete; verify distinct slot index.
        let b = open();
        assert_ne!(a & 0xFF, b & 0xFF);
        assert_eq!(free_count(), 254);

        // First late completion retires A; next open reuses A's index with bumped generation.
        complete(a, 0, 999);
        assert_eq!(free_count(), 255);
        let c = open();
        assert_eq!(a & 0xFF, c & 0xFF);
        assert_ne!(a, c);
        assert!(cancel_flag_ptr(a).is_null());

        // Stale completion/cancel on old generation A must NOT overwrite C or B.
        complete(a, 0, 999);
        cancel(a);

        // 4. Deferred cross-thread completion while waiter blocks in futex_wait (-1).
        let waiter_armed = Arc::new(AtomicBool::new(false));
        let armed_clone = Arc::clone(&waiter_armed);
        let worker = thread::spawn(move || {
            while !armed_clone.load(Ordering::Acquire) {
                thread::yield_now();
            }
            thread::sleep(Duration::from_millis(10));
            assert_eq!(free_count(), 254);
            complete(b, -7, 44);
            complete(b, 0, 999); // duplicate completion dropped
            cancel(b);
            complete(c, 0, 33);
        });
        waiter_armed.store(true, Ordering::Release);
        assert_eq!(wait(b, -1, &mut status, &mut value), 0);
        assert_eq!((status, value), (-7, 44));
        worker.join().unwrap();
        assert_eq!(wait(c, 0, &mut status, &mut value), 0);
        assert_eq!((status, value), (0, 33));
        assert_eq!(late_dropped_count(), late0 + 4);
        assert_eq!(free_count(), 256);

        // 5. Explicit cancel wakes blocked waiter well before 3000ms timeout.
        let d = open();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(8));
            cancel(d);
        });
        let t1 = Instant::now();
        assert_eq!(wait(d, 3000, &mut status, &mut value), CANCELLED);
        assert!(t1.elapsed() < Duration::from_secs(2));
        worker.join().unwrap();
        assert_eq!(free_count(), 255);
        complete(d, 0, 999);
        assert_eq!(free_count(), 256);
        assert_eq!(late_dropped_count(), late0 + 5);

        // 6. Full 256-slot table exhaustion + immediate abort_submit reclamation + reuse.
        let ids: Vec<u64> = (0..256).map(|_| open()).collect();
        assert!(!ids.contains(&0));
        assert_eq!(free_count(), 0);
        assert_eq!(open(), 0);
        for id in ids {
            abort_submit(id);
        }
        assert_eq!(free_count(), 256);

        // 7. Contended multi-thread stress (8 threads x 16 wait/complete cycles): zero lost wakeups.
        let completed_ok = Arc::new(AtomicU64::new(0));
        let mut handles = Vec::new();
        for tid in 0..8u64 {
            let ok = Arc::clone(&completed_ok);
            handles.push(thread::spawn(move || {
                for iter in 0..16u64 {
                    let sid = open();
                    assert_ne!(sid, 0);
                    let expected = ((tid << 8) | iter) as i64;
                    let completer = thread::spawn(move || {
                        if iter % 2 == 0 {
                            thread::yield_now();
                        }
                        complete(sid, 0, expected);
                    });
                    let (mut st, mut val) = (-1, -1);
                    assert_eq!(wait(sid, 2000, &mut st, &mut val), 0);
                    assert_eq!((st, val), (0, expected));
                    completer.join().unwrap();
                    ok.fetch_add(1, Ordering::Relaxed);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(completed_ok.load(Ordering::Relaxed), 128);
        assert_eq!(free_count(), 256);
    }
}

#[allow(dead_code, unused_imports)]
#[path = "../../collections-runtime/src/async_port.rs"]
mod real_async_port;

/// PLAN-1480 F-01 regression: concurrent `scope_cancel` between `scope_bind`
/// and `cancel_flag_ptr`/`submit` must still hand foreign `submit` a non-null
/// cancel pointer reading `1`, and a refused `submit` (`abort_submit`) must
/// still reclaim the slot back to `256` even after `ASYNC_STATE_CANCELLED`.
#[test]
fn arm64_zero_crt_pre_submit_scope_cancel_pointer_and_abort_reclaim() {
    use real_async_port::{
        ace_async_port_abort_submit, ace_async_port_cancel_flag_ptr, ace_async_port_free_count,
        ace_async_port_open, ace_async_port_scope_bind, ace_async_port_scope_cancel,
        ace_async_port_scope_enter, ace_async_port_scope_exit, ace_async_port_scope_last_status,
        ace_async_port_scope_live_count, ace_async_port_scope_unbind,
    };

    unsafe {
        assert_eq!(ace_async_port_free_count(), 256);
        assert_eq!(ace_async_port_scope_live_count(), 0);
        // Out-of-bounds / zero-generation slot ids must return NULL without OOB.
        assert!(ace_async_port_cancel_flag_ptr(0).is_null());

        let h = ace_async_port_scope_enter(0, 0, 0, 5000);
        assert!(h > 0, "expected valid scope handle, got {h}");

        let sid = ace_async_port_open();
        assert_ne!(sid, 0);
        assert_eq!(ace_async_port_free_count(), 255);

        // Bind slot to active scope, then cancel the scope BEFORE cancel_flag_ptr / submit.
        assert_eq!(ace_async_port_scope_bind(sid), 0);
        assert_eq!(ace_async_port_scope_cancel(h, -18), 0);

        // Foreign submit must receive a valid non-null cancel flag pointer already set to 1.
        let ptr = ace_async_port_cancel_flag_ptr(sid);
        assert!(
            !ptr.is_null(),
            "cancel_flag_ptr must remain non-null for CANCELLED slot before submit"
        );
        assert_eq!((*(ptr as *const AtomicU8)).load(Ordering::Acquire), 1);

        // Provider refuses submit (-7) and will never invoke complete():
        // unbind + abort_submit must immediately reclaim the slot to 256.
        ace_async_port_scope_unbind(sid, -7);
        ace_async_port_abort_submit(sid);
        assert_eq!(ace_async_port_free_count(), 256);
        assert_eq!(ace_async_port_scope_last_status(), -7);
        // Once freed by abort_submit, stale slot_id must return NULL.
        assert!(ace_async_port_cancel_flag_ptr(sid).is_null());

        assert_eq!(ace_async_port_scope_exit(h), 0);
        assert_eq!(ace_async_port_scope_live_count(), 0);
    }
}
