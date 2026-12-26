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
    any(feature = "arm64-zero-crt-async", test),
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
        any(feature = "arm64-zero-crt-async", test),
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
        if idx >= ACE_ASYNC_PORT_CAP || generation == 0 {
            return core::ptr::null();
        }
        async_ports_lock();
        let slot = ACE_ASYNC_PORTS[idx];
        let ptr = if slot.generation == generation
            && (slot.state == ASYNC_STATE_PENDING || slot.state == ASYNC_STATE_CANCELLED)
        {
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
    if slot.generation == gen
        && (slot.state == ASYNC_STATE_PENDING || slot.state == ASYNC_STATE_CANCELLED)
    {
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
    if slot.generation == gen
        && (slot.state == ASYNC_STATE_PENDING || slot.state == ASYNC_STATE_CANCELLED)
    {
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

// ---------------------------------------------------------------------------
// PLAN-1480: Checked bounded wait-scope context (opaque generation-tagged
// handles; never exposes mutable Auto List<int> addresses to foreign code).
// ---------------------------------------------------------------------------

const ACE_ASYNC_SCOPE_CAP: usize = 64;
const SCOPE_ACTIVE: u8 = 0;
const SCOPE_CANCELLED: u8 = 1;
const SCOPE_CLOSED: u8 = 2;

const SCOPE_ERR_INVALID: i32 = -3;
const SCOPE_ERR_CLOSED: i32 = -6;
const SCOPE_ERR_DEADLINE: i32 = -11;
const SCOPE_ERR_CANCELLED: i32 = -18;
const PORT_CANCELLED_RC: i32 = -2147483641;

#[derive(Clone, Copy)]
struct AsyncScopeSlot {
    generation: u32,
    in_use: bool,
    state: u8,
    reason: i32,
    parent_handle: i32,
    has_deadline: bool,
    deadline_mono_ms: i64,
    active_slot_id: u64,
}

impl AsyncScopeSlot {
    const fn empty() -> Self {
        Self {
            generation: 0,
            in_use: false,
            state: SCOPE_CLOSED,
            reason: 0,
            parent_handle: 0,
            has_deadline: false,
            deadline_mono_ms: 0,
            active_slot_id: 0,
        }
    }
}

static mut ACE_ASYNC_SCOPES: [AsyncScopeSlot; ACE_ASYNC_SCOPE_CAP] =
    [AsyncScopeSlot::empty(); ACE_ASYNC_SCOPE_CAP];
static mut ACE_ASYNC_SCOPE_STACK: [i32; ACE_ASYNC_SCOPE_CAP] = [0; ACE_ASYNC_SCOPE_CAP];
static mut ACE_ASYNC_SCOPE_STACK_LEN: usize = 0;
static ACE_ASYNC_SCOPE_LAST_STATUS: core::sync::atomic::AtomicI32 =
    core::sync::atomic::AtomicI32::new(0);

#[inline]
fn encode_scope_handle(idx: usize, gen: u32) -> i32 {
    let g = gen & 0x007F_FFFF;
    let g = if g == 0 { 1 } else { g };
    (((g) << 8) | ((idx as u32) + 1)) as i32
}

#[inline]
fn decode_scope_handle(handle: i32) -> Option<(usize, u32)> {
    if handle <= 0 {
        return None;
    }
    let raw = handle as u32;
    let low = (raw & 0xFF) as usize;
    let gen = raw >> 8;
    if low == 0 || low > ACE_ASYNC_SCOPE_CAP || gen == 0 {
        return None;
    }
    Some((low - 1, gen))
}

unsafe fn scope_now_monotonic_ms() -> Option<i64> {
    #[cfg(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        linux_backend::now_monotonic_ms()
    }
    #[cfg(windows)]
    {
        Some(GetTickCount64() as i64)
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
        None
    }
}

unsafe fn cancel_port_slot_locked(slot_id: u64) {
    let (idx, gen) = decode_async_slot_id(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP || gen == 0 {
        return;
    }
    let slots = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_PORTS);
    let slot = &mut slots[idx];
    if slot.generation == gen
        && (slot.state == ASYNC_STATE_PENDING || slot.state == ASYNC_STATE_CANCELLED)
    {
        slot.state = ASYNC_STATE_CANCELLED;
        #[cfg(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            FLAGS[idx].store(1, Ordering::Release);
            linux_backend::wake();
        }
        #[cfg(not(all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(slot.cancel_flag), 1);
            #[cfg(windows)]
            WakeAllConditionVariable(core::ptr::addr_of_mut!(ACE_ASYNC_CV));
        }
    }
}

/// Inspect active scope and its ancestor chain under `async_ports_lock`.
/// Returns `(state, reason, effective_deadline_opt)`.
unsafe fn effective_scope_locked(handle: i32) -> (u8, i32, Option<i64>) {
    let scopes = &*core::ptr::addr_of!(ACE_ASYNC_SCOPES);
    let mut cur = handle;
    let mut depth = 0usize;
    let mut eff_state = SCOPE_ACTIVE;
    let mut eff_reason = 0i32;
    let mut eff_dl: Option<i64> = None;
    while cur > 0 && depth < ACE_ASYNC_SCOPE_CAP {
        depth += 1;
        let Some((idx, gen)) = decode_scope_handle(cur) else {
            return (SCOPE_CLOSED, SCOPE_ERR_CLOSED, eff_dl);
        };
        let sc = &scopes[idx];
        if !sc.in_use || sc.generation != gen {
            return (SCOPE_CLOSED, SCOPE_ERR_CLOSED, eff_dl);
        }
        if sc.has_deadline {
            eff_dl = Some(match eff_dl {
                Some(prev) => prev.min(sc.deadline_mono_ms),
                None => sc.deadline_mono_ms,
            });
        }
        if eff_state == SCOPE_ACTIVE && sc.state != SCOPE_ACTIVE {
            eff_state = sc.state;
            eff_reason = if sc.reason != 0 {
                sc.reason
            } else if sc.state == SCOPE_CLOSED {
                SCOPE_ERR_CLOSED
            } else {
                SCOPE_ERR_CANCELLED
            };
        }
        cur = sc.parent_handle;
    }
    (eff_state, eff_reason, eff_dl)
}

unsafe fn top_scope_handle_locked() -> i32 {
    let len = *core::ptr::addr_of!(ACE_ASYNC_SCOPE_STACK_LEN);
    if len == 0 {
        0
    } else {
        (*core::ptr::addr_of!(ACE_ASYNC_SCOPE_STACK))[len - 1]
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_enter(
    parent_handle: i32,
    pre_state: i32,
    pre_reason: i32,
    remaining_ms: i32,
) -> i32 {
    if parent_handle < 0 {
        return SCOPE_ERR_INVALID;
    }
    async_ports_lock();
    let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
    let stack = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPE_STACK);
    let stack_len = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPE_STACK_LEN);

    let (parent_state, parent_reason, parent_dl) = if parent_handle > 0 {
        let Some((pidx, pgen)) = decode_scope_handle(parent_handle) else {
            async_ports_unlock();
            return SCOPE_ERR_INVALID;
        };
        if !scopes[pidx].in_use || scopes[pidx].generation != pgen {
            async_ports_unlock();
            return SCOPE_ERR_INVALID;
        }
        if scopes[pidx].state == SCOPE_CLOSED {
            async_ports_unlock();
            return SCOPE_ERR_CLOSED;
        }
        effective_scope_locked(parent_handle)
    } else {
        (SCOPE_ACTIVE, 0, None)
    };

    if *stack_len >= ACE_ASYNC_SCOPE_CAP {
        async_ports_unlock();
        return SCOPE_ERR_CLOSED;
    }
    let Some(idx) = scopes.iter().position(|s| !s.in_use) else {
        async_ports_unlock();
        return SCOPE_ERR_CLOSED;
    };

    let mut state = match pre_state {
        0 => SCOPE_ACTIVE,
        2 => SCOPE_CLOSED,
        _ => SCOPE_CANCELLED,
    };
    let mut reason = if state == SCOPE_ACTIVE {
        0
    } else if pre_reason != 0 {
        pre_reason
    } else if state == SCOPE_CLOSED {
        SCOPE_ERR_CLOSED
    } else {
        SCOPE_ERR_CANCELLED
    };

    if parent_state == SCOPE_CANCELLED && state == SCOPE_ACTIVE {
        state = SCOPE_CANCELLED;
        reason = if parent_reason != 0 {
            parent_reason
        } else {
            SCOPE_ERR_CANCELLED
        };
    }

    let own_dl = if remaining_ms < 0 {
        None
    } else {
        match scope_now_monotonic_ms() {
            Some(now) => Some(now.saturating_add(i64::from(remaining_ms))),
            None => {
                if state == SCOPE_ACTIVE {
                    state = SCOPE_CANCELLED;
                    reason = SCOPE_ERR_DEADLINE;
                }
                Some(0)
            }
        }
    };
    let eff_dl = match (parent_dl, own_dl) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let next_gen = (scopes[idx].generation.wrapping_add(1)) & 0x007F_FFFF;
    let next_gen = if next_gen == 0 { 1 } else { next_gen };
    scopes[idx] = AsyncScopeSlot {
        generation: next_gen,
        in_use: true,
        state,
        reason,
        parent_handle,
        has_deadline: eff_dl.is_some(),
        deadline_mono_ms: eff_dl.unwrap_or(0),
        active_slot_id: 0,
    };
    let handle = encode_scope_handle(idx, next_gen);
    stack[*stack_len] = handle;
    *stack_len += 1;
    async_ports_unlock();
    handle
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_exit(handle: i32) -> i32 {
    let Some((idx, gen)) = decode_scope_handle(handle) else {
        return SCOPE_ERR_INVALID;
    };
    async_ports_lock();
    let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
    let stack = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPE_STACK);
    let stack_len = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPE_STACK_LEN);
    if !scopes[idx].in_use || scopes[idx].generation != gen {
        async_ports_unlock();
        return SCOPE_ERR_INVALID;
    }
    if let Some(pos) = (0..*stack_len).rev().find(|&p| stack[p] == handle) {
        for j in pos..(*stack_len - 1) {
            stack[j] = stack[j + 1];
        }
        *stack_len -= 1;
        stack[*stack_len] = 0;
    }
    scopes[idx].in_use = false;
    scopes[idx].state = SCOPE_CLOSED;
    scopes[idx].active_slot_id = 0;
    let next_gen = (scopes[idx].generation.wrapping_add(1)) & 0x007F_FFFF;
    scopes[idx].generation = if next_gen == 0 { 1 } else { next_gen };
    async_ports_unlock();
    0
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_cancel(handle: i32, reason: i32) -> i32 {
    let Some((idx, gen)) = decode_scope_handle(handle) else {
        return SCOPE_ERR_INVALID;
    };
    let r = if reason == 0 {
        SCOPE_ERR_CANCELLED
    } else {
        reason
    };
    async_ports_lock();
    let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
    if !scopes[idx].in_use || scopes[idx].generation != gen {
        async_ports_unlock();
        return SCOPE_ERR_INVALID;
    }
    if scopes[idx].state == SCOPE_CLOSED {
        async_ports_unlock();
        return SCOPE_ERR_CLOSED;
    }
    scopes[idx].state = SCOPE_CANCELLED;
    scopes[idx].reason = r;

    // Cascade cancellation to all active descendant wait scopes.
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..ACE_ASYNC_SCOPE_CAP {
            if !scopes[i].in_use || scopes[i].state != SCOPE_ACTIVE {
                continue;
            }
            let ph = scopes[i].parent_handle;
            if let Some((pidx, pgen)) = decode_scope_handle(ph) {
                if scopes[pidx].in_use
                    && scopes[pidx].generation == pgen
                    && scopes[pidx].state == SCOPE_CANCELLED
                {
                    scopes[i].state = SCOPE_CANCELLED;
                    scopes[i].reason = r;
                    changed = true;
                }
            }
        }
    }

    // Propagate cancellation to every bound in-flight async port slot.
    for i in 0..ACE_ASYNC_SCOPE_CAP {
        if scopes[i].in_use && scopes[i].state == SCOPE_CANCELLED && scopes[i].active_slot_id != 0 {
            let sid = scopes[i].active_slot_id;
            cancel_port_slot_locked(sid);
        }
    }
    async_ports_unlock();
    0
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_active_handle() -> i32 {
    async_ports_lock();
    let h = top_scope_handle_locked();
    async_ports_unlock();
    h
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_precheck() -> i32 {
    async_ports_lock();
    let top = top_scope_handle_locked();
    if top == 0 {
        async_ports_unlock();
        return 0;
    }
    let (state, reason, eff_dl) = effective_scope_locked(top);
    let rc = if state != SCOPE_ACTIVE {
        reason
    } else if let Some(dl) = eff_dl {
        match scope_now_monotonic_ms() {
            Some(now) if now >= dl => SCOPE_ERR_DEADLINE,
            None => SCOPE_ERR_DEADLINE,
            Some(_) => 0,
        }
    } else {
        0
    };
    if rc != 0 {
        ACE_ASYNC_SCOPE_LAST_STATUS.store(rc, Ordering::Release);
    }
    async_ports_unlock();
    rc
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_bind(slot_id: u64) -> i32 {
    async_ports_lock();
    let top = top_scope_handle_locked();
    if top == 0 {
        async_ports_unlock();
        return 0;
    }
    let (state, reason, eff_dl) = effective_scope_locked(top);
    if state != SCOPE_ACTIVE {
        ACE_ASYNC_SCOPE_LAST_STATUS.store(reason, Ordering::Release);
        async_ports_unlock();
        return reason;
    }
    if let Some(dl) = eff_dl {
        if scope_now_monotonic_ms().map_or(true, |now| now >= dl) {
            ACE_ASYNC_SCOPE_LAST_STATUS.store(SCOPE_ERR_DEADLINE, Ordering::Release);
            async_ports_unlock();
            return SCOPE_ERR_DEADLINE;
        }
    }
    if let Some((idx, gen)) = decode_scope_handle(top) {
        let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
        if scopes[idx].in_use && scopes[idx].generation == gen {
            scopes[idx].active_slot_id = slot_id;
        }
    }
    async_ports_unlock();
    0
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_unbind(slot_id: u64, status: i32) {
    async_ports_lock();
    let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
    for sc in scopes.iter_mut() {
        if sc.in_use && sc.active_slot_id == slot_id {
            sc.active_slot_id = 0;
        }
    }
    ACE_ASYNC_SCOPE_LAST_STATUS.store(status, Ordering::Release);
    async_ports_unlock();
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_wait_timeout_ms() -> i32 {
    async_ports_lock();
    let top = top_scope_handle_locked();
    if top == 0 {
        async_ports_unlock();
        return -1;
    }
    let (_state, _reason, eff_dl) = effective_scope_locked(top);
    let timeout = match eff_dl {
        None => -1,
        Some(dl) => match scope_now_monotonic_ms() {
            None => 0,
            Some(now) => {
                let rem = dl.saturating_sub(now);
                if rem <= 0 {
                    0
                } else if rem > i32::MAX as i64 {
                    i32::MAX
                } else {
                    rem as i32
                }
            }
        },
    };
    async_ports_unlock();
    timeout
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_finish(slot_id: u64, wait_rc: i32) -> i32 {
    async_ports_lock();
    let scopes = &mut *core::ptr::addr_of_mut!(ACE_ASYNC_SCOPES);
    for sc in scopes.iter_mut() {
        if sc.in_use && sc.active_slot_id == slot_id {
            sc.active_slot_id = 0;
        }
    }
    let top = top_scope_handle_locked();
    let classified = if wait_rc == 0 {
        0
    } else if wait_rc == PORT_CANCELLED_RC && top != 0 {
        let (state, reason, _eff_dl) = effective_scope_locked(top);
        if state == SCOPE_CANCELLED {
            if reason != 0 {
                reason
            } else {
                SCOPE_ERR_CANCELLED
            }
        } else if state == SCOPE_CLOSED {
            SCOPE_ERR_CLOSED
        } else {
            SCOPE_ERR_DEADLINE
        }
    } else {
        wait_rc
    };
    ACE_ASYNC_SCOPE_LAST_STATUS.store(classified, Ordering::Release);
    async_ports_unlock();
    classified
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_last_status() -> i32 {
    ACE_ASYNC_SCOPE_LAST_STATUS.load(Ordering::Acquire)
}

#[no_mangle]
pub unsafe extern "system" fn ace_async_port_scope_live_count() -> u64 {
    async_ports_lock();
    let scopes = &*core::ptr::addr_of!(ACE_ASYNC_SCOPES);
    let live = scopes.iter().filter(|s| s.in_use).count() as u64;
    async_ports_unlock();
    live
}
