//! FFI-3B completion port ABI. Keep this independent of allocation, TLS
//! and platform I/O so it can be exercised with a typed standalone consumer.
#![allow(unexpected_cfgs)]
use super::INVALID;
#[cfg(windows)]
use super::{
    AcquireSRWLockExclusive, GetTickCount64, InitializeConditionVariable, ReleaseSRWLockExclusive,
    SleepConditionVariableSRW, WakeAllConditionVariable,
};
#[cfg(windows)]
use core::ptr::write;
#[cfg(windows)]
use core::sync::atomic::AtomicU32;
use core::sync::atomic::Ordering;

#[cfg(all(
    target_os = "linux",
    target_arch = "aarch64",
    feature = "arm64-zero-crt-async",
    not(feature = "in-process")
))]
#[path = "async_port/linux_arm64.rs"]
mod linux_backend;

#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64"),
    not(all(
        target_arch = "aarch64",
        feature = "arm64-zero-crt-async",
        not(feature = "in-process")
    ))
))]
#[path = "async_port/posix.rs"]
mod linux_backend;

#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use linux_backend::{async_ports_lock, async_ports_unlock};
#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
static FLAGS: [core::sync::atomic::AtomicU8; ACE_ASYNC_PORT_CAP] =
    [const { core::sync::atomic::AtomicU8::new(0) }; ACE_ASYNC_PORT_CAP];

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
    #[cfg(not(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    cancel_flag: u8,
}

impl AsyncPortSlot {
    const fn empty() -> Self {
        Self {
            generation: 0,
            state: ASYNC_STATE_FREE,
            status: 0,
            value: 0,
            #[cfg(not(all(
                target_os = "linux",
                target_env = "gnu",
                any(target_arch = "x86_64", target_arch = "aarch64")
            )))]
            cancel_flag: 0,
        }
    }
}

static mut ACE_ASYNC_PORTS: [AsyncPortSlot; ACE_ASYNC_PORT_CAP] =
    [AsyncPortSlot::empty(); ACE_ASYNC_PORT_CAP];
#[cfg(windows)]
static mut ACE_ASYNC_SRW: usize = 0;
#[cfg(windows)]
static mut ACE_ASYNC_CV: usize = 0;
#[cfg(windows)]
static ACE_ASYNC_CV_INIT: AtomicU32 = AtomicU32::new(0);
static ACE_ASYNC_LATE_DROPPED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

#[cfg(windows)]
#[inline]
unsafe fn async_ports_lock() {
    AcquireSRWLockExclusive(core::ptr::addr_of_mut!(ACE_ASYNC_SRW));
    if ACE_ASYNC_CV_INIT.load(Ordering::Acquire) == 0 {
        InitializeConditionVariable(core::ptr::addr_of_mut!(ACE_ASYNC_CV));
        ACE_ASYNC_CV_INIT.store(1, Ordering::Release);
    }
}

#[cfg(windows)]
#[inline]
unsafe fn async_ports_unlock() {
    ReleaseSRWLockExclusive(core::ptr::addr_of_mut!(ACE_ASYNC_SRW));
}

#[cfg(not(any(
    windows,
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
#[inline]
unsafe fn async_ports_lock() {}

#[cfg(not(any(
    windows,
    all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
#[inline]
unsafe fn async_ports_unlock() {}

#[inline]
fn encode_async_slot_id(idx: usize, gen: u32) -> u64 {
    ((idx as u64) & 0xFF) | ((gen as u64) << 8)
}

#[inline]
fn decode_async_slot_id(slot_id: u64) -> (usize, u32) {
    ((slot_id & 0xFF) as usize, (slot_id >> 8) as u32)
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_open() -> u64 {
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let idx = slots.iter().position(|s| s.state == ASYNC_STATE_FREE);
    let Some(i) = idx else {
        async_ports_unlock();
        return 0;
    };
    #[cfg(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        if !linux_backend::init() {
            async_ports_unlock();
            return 0;
        }
        FLAGS[i].store(0, Ordering::Release);
    }
    let next_gen = slots[i].generation.wrapping_add(1).max(1);
    slots[i] = AsyncPortSlot {
        generation: next_gen,
        state: ASYNC_STATE_PENDING,
        status: 0,
        value: 0,
        #[cfg(not(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        cancel_flag: 0,
    };
    let sid = encode_async_slot_id(i, next_gen);
    async_ports_unlock();
    sid
}

#[no_mangle]
pub unsafe extern "C" fn ace_async_port_complete(ctx: u64, status: i32, value: i64) {
    let (idx, gen) = decode_async_slot_id(ctx);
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
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        linux_backend::wake();
        #[cfg(windows)]
        WakeAllConditionVariable(core::ptr::addr_of_mut!(ACE_ASYNC_CV));
    } else if slot.state == ASYNC_STATE_CANCELLED {
        slot.state = ASYNC_STATE_FREE;
        ACE_ASYNC_LATE_DROPPED.fetch_add(1, Ordering::SeqCst);
    } else {
        ACE_ASYNC_LATE_DROPPED.fetch_add(1, Ordering::SeqCst);
    }
    async_ports_unlock();
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_done_fn() -> usize {
    ace_async_port_complete as *const () as usize
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_cancel_flag_ptr(slot_id: u64) -> *const u8 {
    #[cfg(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        let (idx, generation) = decode_async_slot_id(slot_id);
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
    #[cfg(not(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    {
        let (idx, _) = decode_async_slot_id(slot_id);
        if idx >= ACE_ASYNC_PORT_CAP {
            return core::ptr::null();
        }
        let slots = &*core::ptr::addr_of!(ACE_ASYNC_PORTS);
        core::ptr::addr_of!(slots[idx].cancel_flag)
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_cancel(slot_id: u64) {
    let (idx, gen) = decode_async_slot_id(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation == gen && slot.state == ASYNC_STATE_PENDING {
        slot.state = ASYNC_STATE_CANCELLED;
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        FLAGS[idx].store(1, Ordering::Release);
        #[cfg(not(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        core::ptr::write_volatile(core::ptr::addr_of_mut!(slot.cancel_flag), 1);
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        linux_backend::wake();
        #[cfg(windows)]
        WakeAllConditionVariable(core::ptr::addr_of_mut!(ACE_ASYNC_CV));
    }
    async_ports_unlock();
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_wait(
    slot_id: u64,
    timeout_ms: i32,
    out_status: *mut i32,
    out_value: *mut i64,
) -> i32 {
    let (idx, gen) = decode_async_slot_id(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 || out_status.is_null() || out_value.is_null() {
        return INVALID;
    }
    async_ports_lock();
    #[cfg(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        let rc = linux_backend::wait(idx, gen, timeout_ms, out_status, out_value);
        async_ports_unlock();
        rc
    }
    #[cfg(not(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    #[cfg(windows)]
    {
        let deadline = if timeout_ms < 0 {
            None
        } else {
            Some(GetTickCount64().wrapping_add(timeout_ms as u64))
        };
        while slots[idx].generation == gen && slots[idx].state == ASYNC_STATE_PENDING {
            let wait_ms = match deadline {
                None => 0xFFFF_FFFFu32,
                Some(dl) => {
                    let now = GetTickCount64();
                    if now >= dl {
                        slots[idx].state = ASYNC_STATE_CANCELLED;
                        core::ptr::write_volatile(
                            core::ptr::addr_of_mut!(slots[idx].cancel_flag),
                            1,
                        );
                        async_ports_unlock();
                        return -2147483641;
                    }
                    let rem = dl.wrapping_sub(now);
                    if rem > u32::MAX as u64 {
                        u32::MAX
                    } else {
                        rem as u32
                    }
                }
            };
            let ok = SleepConditionVariableSRW(
                core::ptr::addr_of_mut!(ACE_ASYNC_CV),
                core::ptr::addr_of_mut!(ACE_ASYNC_SRW),
                wait_ms,
                0,
            );
            if ok == 0 && slots[idx].generation == gen && slots[idx].state == ASYNC_STATE_PENDING {
                slots[idx].state = ASYNC_STATE_CANCELLED;
                core::ptr::write_volatile(core::ptr::addr_of_mut!(slots[idx].cancel_flag), 1);
                async_ports_unlock();
                return -2147483641;
            }
        }
        let slot = &mut slots[idx];
        if slot.generation != gen || slot.state == ASYNC_STATE_CANCELLED {
            async_ports_unlock();
            return -2147483641;
        }
        if slot.state == ASYNC_STATE_COMPLETED {
            write(out_status, slot.status);
            write(out_value, slot.value);
            slot.state = ASYNC_STATE_FREE;
            async_ports_unlock();
            return 0;
        }
        async_ports_unlock();
        INVALID
    }
    #[cfg(not(any(
        windows,
        all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    )))]
    {
        let _ = (idx, gen, timeout_ms, slots);
        async_ports_unlock();
        -2147483646
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_abort_submit(slot_id: u64) {
    let (idx, gen) = decode_async_slot_id(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    async_ports_lock();
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation == gen && slot.state == ASYNC_STATE_PENDING {
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        FLAGS[idx].store(1, Ordering::Release);
        #[cfg(not(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        core::ptr::write_volatile(core::ptr::addr_of_mut!(slot.cancel_flag), 1);
        slot.state = ASYNC_STATE_FREE;
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        linux_backend::wake();
    }
    async_ports_unlock();
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_free_count() -> u64 {
    async_ports_lock();
    let slots = &*core::ptr::addr_of!(ACE_ASYNC_PORTS);
    let free = slots.iter().filter(|s| s.state == ASYNC_STATE_FREE).count() as u64;
    async_ports_unlock();
    free
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_late_dropped_count() -> u64 {
    ACE_ASYNC_LATE_DROPPED.load(Ordering::SeqCst)
}
