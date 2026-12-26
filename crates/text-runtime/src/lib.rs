//! PLAN-770 text runtime — the CALLEE side of the text-profile internal
//! ABI (774 decisions.md §3 D-05/D-06 as amended by §3.8..3.12, consumed
//! verbatim; docs/reports/770-text/design.md §5).
//!
//! This is the runtime static library the ac-core text lowering links into
//! every text-profile PE via `--support-lib`. It is an isomorphic rename of
//! the PLAN-774 probe shim (same counters, ledger, budget and trace line
//! formats), pruned to the 770 consumption face: no record family (771's
//! surface), no R2 handle family (rejected candidate), no probe-only
//! scalar/register controls. 770 additions: `ac_rt_text_eq/ne` (byte-exact
//! UTF-8 value equality) and the `RT-FAIL code=<n>` stderr trace emitted on
//! EVERY negative status return, so the generated code's explicit
//! ExitProcess(70) path is observable per failure class.
//!
//! no_std on purpose (the PE links against kernel32 only, no CRT); no
//! unwinding may ever cross the ABI (panic=abort at the workspace root).

#![no_std]
#![no_builtins]

use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering as AtomicOrdering};

/// PLAN-1067: the probe trace channel (CLONE/CONCAT/DISPLAY/FREE/RT-FAIL
/// lines) is an OBSERVATION aid, not language output. It stays on (this
/// runtime's own lanes depend on it) and the scheduler lane's startup
/// wrapper switches it off so that lane's stderr is byte-identical to AV's.
static TRACE_ON: AtomicBool = AtomicBool::new(true);
static RESOURCE_DIAGNOSTICS: AtomicU8 = AtomicU8::new(0);
// PLAN-1170 T-03: the per-operation trace switch (`ac_rt_trace_ops`).
// ARM64 direct AC uses clean console streams. Explicit probes may opt in.
static TRACE_OPS: AtomicBool =
    AtomicBool::new(!cfg!(all(target_os = "linux", target_arch = "aarch64")));

// ---------------------------------------------------------------------------
// OS surface: kernel32 on Windows; raw Linux syscalls on Linux (zero libc)
// ---------------------------------------------------------------------------

#[cfg(windows)]
const STD_ERROR_HANDLE: i32 = -12;

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(n_std_handle: i32) -> isize;
    fn GetEnvironmentVariableA(name: *const u8, buffer: *mut u8, size: u32) -> u32;
    fn WriteFile(
        h_file: isize,
        lp_buffer: *const u8,
        n_number_of_bytes_to_write: u32,
        lp_number_of_bytes_written: *mut u32,
        lp_overlapped: *mut core::ffi::c_void,
    ) -> i32;
    fn GetProcessHeap() -> isize;
    fn HeapAlloc(h_heap: isize, dw_flags: u32, dw_bytes: usize) -> *mut core::ffi::c_void;
    fn HeapFree(h_heap: isize, dw_flags: u32, lp_mem: *mut core::ffi::c_void) -> i32;
    // PLAN-1167 T-03: the widget-host clock service (`Time.now_sec`).
    fn GetSystemTimeAsFileTime(out: *mut u64);
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub mod linux_os {
    use core::arch::asm;

    #[cfg(target_arch = "x86_64")]
    const SYS_WRITE: isize = 1;
    #[cfg(target_arch = "x86_64")]
    const SYS_MMAP: isize = 9;
    #[cfg(target_arch = "x86_64")]
    const SYS_MUNMAP: isize = 11;
    #[cfg(target_arch = "x86_64")]
    const SYS_CLOCK_GETTIME: isize = 228;

    #[cfg(target_arch = "aarch64")]
    const SYS_WRITE: isize = 64;
    #[cfg(target_arch = "aarch64")]
    const SYS_MMAP: isize = 222;
    #[cfg(target_arch = "aarch64")]
    const SYS_MUNMAP: isize = 215;
    #[cfg(target_arch = "aarch64")]
    const SYS_CLOCK_GETTIME: isize = 113;
    #[cfg(target_arch = "aarch64")]
    const SYS_OPENAT: isize = 56;
    #[cfg(target_arch = "aarch64")]
    const SYS_READ: isize = 63;
    #[cfg(target_arch = "aarch64")]
    const SYS_CLOSE: isize = 57;
    #[cfg(target_arch = "x86_64")]
    const SYS_OPENAT: isize = 257;
    #[cfg(target_arch = "x86_64")]
    const SYS_READ: isize = 0;
    #[cfg(target_arch = "x86_64")]
    const SYS_CLOSE: isize = 3;
    const AT_FDCWD: usize = (-100isize) as usize;

    const PROT_READ_WRITE: usize = 3;
    const MAP_PRIVATE_ANON: usize = 0x22;
    /// Kernel entry initializes this slot before the first Rust call.
    #[inline]
    pub fn page_size() -> usize {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            extern "C" {
                static mn_pagesz: usize;
            }
            mn_pagesz
        }
        #[cfg(target_arch = "x86_64")]
        {
            4096
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub unsafe fn sc2(nr: isize, a1: usize, a2: usize) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc2(nr: isize, a1: usize, a2: usize) -> isize {
        let ret: isize;
        asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub unsafe fn sc3(nr: isize, a1: usize, a2: usize, a3: usize) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            in("rdx") a3,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc3(nr: isize, a1: usize, a2: usize, a3: usize) -> isize {
        let ret: isize;
        asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2,
            in("x2") a3,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    pub unsafe fn sc6(
        nr: isize,
        a1: usize,
        a2: usize,
        a3: usize,
        a4: usize,
        a5: usize,
        a6: usize,
    ) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            in("rdx") a3,
            in("r10") a4,
            in("r8") a5,
            in("r9") a6,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc6(
        nr: isize,
        a1: usize,
        a2: usize,
        a3: usize,
        a4: usize,
        a5: usize,
        a6: usize,
    ) -> isize {
        let ret: isize;
        asm!(
            "svc #0",
            in("x8") nr,
            inlateout("x0") a1 => ret,
            in("x1") a2,
            in("x2") a3,
            in("x3") a4,
            in("x4") a5,
            in("x5") a6,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc0(nr: isize) -> isize {
        sc2(nr, 0, 0)
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc1(nr: isize, arg: usize) -> isize {
        sc2(nr, arg, 0)
    }

    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn sc4(nr: isize, a: usize, b: usize, c: usize, d: usize) -> isize {
        sc6(nr, a, b, c, d, 0, 0)
    }

    /// Linux arm64 clone(flags, sp, ptid, tls, ctid). The child must never
    /// return through the Rust frame on the parent's stack. The aligned
    /// child stack holds [argument, diverging C trampoline].
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn clone_thread(flags: usize, child_sp: usize, tid: usize) -> isize {
        let ret: isize;
        asm!(
            "svc #0",
            "cbnz x0, 2f",
            "ldp x0, x9, [sp], #16",
            "mov x29, xzr",
            "blr x9",
            "brk #0",
            "2:",
            in("x8") 220usize,
            inlateout("x0") flags => ret,
            in("x1") child_sp, in("x2") tid, in("x3") 0usize, in("x4") tid,
        );
        ret
    }

    pub unsafe fn write_stderr(ptr: *const u8, len: usize) {
        let mut off = 0usize;
        while off < len {
            let n = sc3(SYS_WRITE, 2, ptr.add(off) as usize, len - off);
            if n == -4 {
                continue;
            }
            if n <= 0 {
                break;
            }
            off += n as usize;
        }
    }

    /// Read `/proc/self/environ` via raw syscalls to check whether
    /// `ACE_NATIVE_RESOURCE_DIAGNOSTICS=0` was set in the process environment.
    pub unsafe fn resource_diagnostics_disabled_by_env() -> bool {
        const TARGET: &[u8] = b"ACE_NATIVE_RESOURCE_DIAGNOSTICS=0";
        const PATH: &[u8] = b"/proc/self/environ\0";
        let fd = sc6(SYS_OPENAT, AT_FDCWD, PATH.as_ptr() as usize, 0, 0, 0, 0);
        if fd < 0 {
            return false;
        }
        let mut buf = [0u8; 512];
        let mut matched: usize = 0;
        let mut alive = true;
        let mut found = false;
        let mut total: usize = 0;
        while total < 256 * 1024 {
            let n = sc3(SYS_READ, fd as usize, buf.as_mut_ptr() as usize, buf.len());
            if n == -4 {
                continue;
            }
            if n <= 0 {
                if alive && matched == TARGET.len() {
                    found = true;
                }
                break;
            }
            let count = n as usize;
            total += count;
            let mut i = 0;
            while i < count {
                let b = buf[i];
                if b == 0 {
                    if alive && matched == TARGET.len() {
                        found = true;
                        break;
                    }
                    matched = 0;
                    alive = true;
                } else if alive {
                    if matched < TARGET.len() && b == TARGET[matched] {
                        matched += 1;
                    } else {
                        alive = false;
                    }
                }
                i += 1;
            }
            if found {
                break;
            }
        }
        let _ = sc2(SYS_CLOSE, fd as usize, 0);
        found
    }

    pub unsafe fn alloc(bytes: usize) -> *mut core::ffi::c_void {
        let page = page_size();
        let Some(total) = bytes
            .checked_add(16)
            .and_then(|n| n.checked_add(page - 1))
            .map(|n| n & !(page - 1))
        else {
            return core::ptr::null_mut();
        };
        let r = sc6(
            SYS_MMAP,
            0,
            total,
            PROT_READ_WRITE,
            MAP_PRIVATE_ANON,
            (-1isize) as usize,
            0,
        );
        if (-4095..=-1).contains(&r) {
            return core::ptr::null_mut();
        }
        let base = r as *mut u8;
        core::ptr::write(base.cast::<usize>(), total);
        base.add(16).cast()
    }

    pub unsafe fn free(ptr: *mut core::ffi::c_void) -> i32 {
        if ptr.is_null() {
            return 1;
        }
        let base = ptr.cast::<u8>().sub(16);
        let total = core::ptr::read(base.cast::<usize>());
        let r = sc2(SYS_MUNMAP, base as usize, total);
        if r == 0 {
            1
        } else {
            0
        }
    }

    pub unsafe fn clock_realtime_sec() -> i32 {
        let mut ts = [0i64; 2];
        let _ = sc2(SYS_CLOCK_GETTIME, 0, ts.as_mut_ptr() as usize);
        ts[0] as i32
    }
}

// ---------------------------------------------------------------------------
// frozen status codes (probe-cases.md §0; keep in sync with the probe crate)
// ---------------------------------------------------------------------------

pub const ERR_LEN_OVERFLOW: i32 = -1;
pub const ERR_LEN_NEGATIVE: i32 = -2;
pub const ERR_LEN_TOO_LARGE: i32 = -3;
pub const ERR_BUDGET: i32 = -4;
pub const ERR_ENV_OOM: i32 = -5;
pub const ERR_SHIM: i32 = -6;
pub const ERR_INVALID_UTF8: i32 = -7;
pub const ERR_INVALID_SCALAR: i32 = -8;
pub const ERR_RANGE_REVERSED: i32 = -9;
pub const ERR_RANGE_OOB: i32 = -10;
pub const ERR_INDEX_OOB: i32 = -11;
pub const ERR_CANCELLED: i32 = -12;

pub type AllocHook = unsafe extern "system" fn(usize) -> *mut core::ffi::c_void;
pub type FreeHook = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;
pub type PollHook = unsafe extern "system" fn(u64) -> i32;
static mut ALLOC_HOOK: Option<AllocHook> = None;
static mut FREE_HOOK: Option<FreeHook> = None;
static mut POLL_HOOK: Option<PollHook> = None;
static POLL_HOOK_RAW: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// Private host seam: install only before any buffer or retained ledger exists.
/// Existing callers retain the original process-heap implementation by default.
#[no_mangle]
pub extern "system" fn ac_rt_install_allocator(
    alloc: Option<AllocHook>,
    free: Option<FreeHook>,
    poll: Option<PollHook>,
) -> i32 {
    let mut ledger = LedgerGuard::lock();
    if alloc.is_none() != free.is_none() || ledger.counters().live != 0 || led_state().1 != 0 {
        return ERR_SHIM;
    }
    unsafe {
        ALLOC_HOOK = alloc;
        FREE_HOOK = free;
        POLL_HOOK = poll;
    }
    POLL_HOOK_RAW.store(poll.map_or(0, |f| f as usize), AtomicOrdering::Release);
    0
}
unsafe fn memory_alloc(bytes: usize) -> *mut core::ffi::c_void {
    match ALLOC_HOOK {
        Some(f) => f(bytes),
        None => {
            #[cfg(windows)]
            {
                HeapAlloc(GetProcessHeap(), 0, bytes)
            }
            #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
            {
                linux_os::alloc(bytes)
            }
            #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
            {
                let _ = bytes;
                core::ptr::null_mut()
            }
        }
    }
}
unsafe fn memory_free(ptr: *mut core::ffi::c_void) -> i32 {
    match FREE_HOOK {
        Some(f) => f(ptr),
        None => {
            #[cfg(windows)]
            {
                HeapFree(GetProcessHeap(), 0, ptr)
            }
            #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
            {
                linux_os::free(ptr)
            }
            #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
            {
                let _ = ptr;
                0
            }
        }
    }
}
#[no_mangle]
pub extern "system" fn ac_rt_metadata_bytes() -> usize {
    let _ledger = LedgerGuard::lock();
    led_state().1 * core::mem::size_of::<LedgerEntry>()
}
#[no_mangle]
pub extern "system" fn ac_rt_release_idle_metadata() -> i32 {
    let mut ledger = LedgerGuard::lock();
    let (base, _, len) = led_state();
    if len != 0 || ledger.counters().live != 0 {
        return ERR_SHIM;
    }
    unsafe {
        if !base.is_null() && memory_free(base.cast()) == 0 {
            ledger.counters().invalid_frees += 1;
            return ERR_SHIM;
        }
        LEDGER = core::ptr::null_mut();
        LED_CAP = 0;
    }
    0
}
/// Poll per bounded byte chunk; cancellation owns and rolls back the new buffer.
unsafe fn copy_poll(dst: *mut u8, src: *const u8, len: usize) -> bool {
    let poll_raw = POLL_HOOK_RAW.load(AtomicOrdering::Acquire);
    if poll_raw == 0 {
        freestanding_memory::memcpy(dst.cast(), src.cast(), len);
        return true;
    }
    let poll: PollHook = core::mem::transmute(poll_raw);
    let mut start = 0;
    while start < len {
        let end = (start + 4096).min(len);
        if poll((end - start) as u64) != 0 {
            owned_free(dst);
            return false;
        }
        freestanding_memory::memcpy(dst.add(start).cast(), src.add(start).cast(), end - start);
        start = end;
    }
    true
}

// ---------------------------------------------------------------------------
// Shared counters and fault injection state
//
// Review r1 (P774-R1-01/05) counting contract: `frees` counts SUCCESSFUL
// releases only (ledger-validated, HeapFree returned nonzero); free calls on
// non-null pointers are counted in `free_attempts`; pointers absent from the
// ledger (double free / foreign) are counted in `invalid_frees` WITHOUT
// reading any freed memory. `live_bytes` is backed by the complete ledger
// below, so a release always restores the budget allowance.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Counters {
    attempts: u32,   // HeapAlloc invocations (after len/budget checks)
    allocs: u32,     // successful allocations
    frees: u32,      // successful releases (ledger-validated)
    live: u32,       // allocs - frees
    live_bytes: u64, // declared user bytes currently live (ledger-backed,
    // r4: full precision — never saturates)
    peak: u64,            // max live_bytes at alloc/free boundaries (u64)
    budget: Option<u64>, // None = unlimited; Some(0) = a real ZERO-byte budget (r3: full i64 range, no truncation)
    fail_nth: u32,       // 0 = off; nth allocator invocation fails (injected)
    seq: u32,            // allocator invocation ordinal
    free_attempts: u32,  // free calls on non-null pointers
    invalid_frees: u32,  // double frees / foreign pointers (ledger misses)
    next_id: u32,        // monotonic resource id for the FREE trace channel
    fail_ledger_nth: u32, // 0 = off; nth LEDGER allocation attempt fails (r2)
    ledger_seq: u32,     // ledger allocation invocation ordinal (metadata)
    epoch_calls: u32,    // PLAN-1165: dispatch epochs committed
    epoch_rollbacks: u32, // PLAN-1165: dispatch epochs rolled back
}

static mut C: Counters = Counters {
    attempts: 0,
    allocs: 0,
    frees: 0,
    live: 0,
    live_bytes: 0,
    peak: 0,
    budget: None,
    fail_nth: 0,
    seq: 0,
    free_attempts: 0,
    invalid_frees: 0,
    next_id: 0,
    fail_ledger_nth: 0,
    ledger_seq: 0,
    epoch_calls: 0,
    epoch_rollbacks: 0,
};

// The producer and receiver may allocate or release text concurrently.
// One lock covers the ledger, the accounting transaction and allocator hooks.
static LEDGER_LOCK: AtomicBool = AtomicBool::new(false);

struct LedgerGuard;

impl LedgerGuard {
    fn lock() -> Self {
        while LEDGER_LOCK
            .compare_exchange_weak(
                false,
                true,
                AtomicOrdering::Acquire,
                AtomicOrdering::Relaxed,
            )
            .is_err()
        {
            while LEDGER_LOCK.load(AtomicOrdering::Relaxed) {
                core::hint::spin_loop();
            }
        }
        Self
    }

    fn counters(&mut self) -> &mut Counters {
        // Every access holds LEDGER_LOCK for the lifetime of the reference.
        unsafe { &mut *addr_of_mut!(C) }
    }
}

impl Drop for LedgerGuard {
    fn drop(&mut self) {
        LEDGER_LOCK.store(false, AtomicOrdering::Release);
    }
}

// ---------------------------------------------------------------------------
// complete live-resource ledger (review r1: no silent capacity loss)
//
// Heap-backed growable array keyed by user pointer; every successful
// allocation inserts (ptr, len, id), every release removes exactly that
// entry. Growth doubles the capacity via the same process heap, so the
// ledger is always complete for ALL live allocations — the budget allowance
// and live_bytes can never diverge from reality. Raw-pointer access
// throughout: no indexing, so no panic paths can drag core::fmt (and the
// CRT) into the no-CRT link.
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
struct LedgerEntry {
    ptr: *mut u8,
    len: u32,
    id: u32,
}

static mut LEDGER: *mut LedgerEntry = core::ptr::null_mut();
static mut LED_CAP: usize = 0;
static mut LED_LEN: usize = 0;

fn led_state() -> (*mut LedgerEntry, usize, usize) {
    unsafe {
        (
            core::ptr::addr_of_mut!(LEDGER).read(),
            core::ptr::addr_of_mut!(LED_CAP).read(),
            core::ptr::addr_of_mut!(LED_LEN).read(),
        )
    }
}

#[inline(always)]
fn ledger_slot_hash(ptr: usize) -> usize {
    let mut x = (ptr >> 3) as u64;
    x = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (x ^ (x >> 32)) as usize
}

// Counting boundary (r2 P774-R2-03): ledger metadata allocations are
// INTERNAL bookkeeping — they are NOT counted in attempts/allocs/frees,
// which count USER resource requests only. Their failures have a dedicated
// injection knob (`ac_rt_fail_ledger_nth`) and surface as env-oom for the
// user request after a full rollback.
fn ledger_insert(ptr: *mut u8, len: u32, id: u32, counters: &mut Counters) -> bool {
    unsafe {
        let (base, cap, len_n) = led_state();
        if cap == 0 || (len_n + 1) * 2 > cap {
            let new_cap = if cap == 0 { 32 } else { cap * 2 };
            let nbytes = new_cap * core::mem::size_of::<LedgerEntry>();
            counters.ledger_seq += 1;
            if counters.fail_ledger_nth != 0 && counters.ledger_seq == counters.fail_ledger_nth {
                return false; // injected metadata failure (first or growth)
            }
            let fresh = memory_alloc(nbytes) as *mut LedgerEntry;
            if fresh.is_null() {
                return false; // real metadata allocation failure
            }
            freestanding_memory::memset(fresh.cast(), 0, nbytes);
            let mask = new_cap - 1;
            if !base.is_null() {
                for i in 0..cap {
                    let e = core::ptr::read(base.add(i));
                    if !e.ptr.is_null() {
                        let mut idx = ledger_slot_hash(e.ptr as usize) & mask;
                        while !core::ptr::read(fresh.add(idx)).ptr.is_null() {
                            idx = (idx + 1) & mask;
                        }
                        core::ptr::write(fresh.add(idx), e);
                    }
                }
                let freed = memory_free(base as *mut core::ffi::c_void);
                if freed == 0 {
                    // the old table release failed: surface through the
                    // invalid-release counter (wired; not injectable)
                    counters.invalid_frees += 1;
                    trace_line(|l| {
                        l.s("FREE-INVALID");
                    });
                }
            }
            core::ptr::addr_of_mut!(LEDGER).write(fresh);
            core::ptr::addr_of_mut!(LED_CAP).write(new_cap);
        }
        let base = core::ptr::addr_of_mut!(LEDGER).read();
        let cur_cap = core::ptr::addr_of_mut!(LED_CAP).read();
        let mask = cur_cap - 1;
        let mut idx = ledger_slot_hash(ptr as usize) & mask;
        while !core::ptr::read(base.add(idx)).ptr.is_null() {
            idx = (idx + 1) & mask;
        }
        core::ptr::write(base.add(idx), LedgerEntry { ptr, len, id });
        let at = core::ptr::addr_of_mut!(LED_LEN).read();
        core::ptr::addr_of_mut!(LED_LEN).write(at + 1);
        true
    }
}

/// Remove the entry for `ptr`; returns (len, id) when found.
fn ledger_take(ptr: *mut u8) -> Option<(u32, u32)> {
    unsafe {
        let (base, cap, len_n) = led_state();
        if base.is_null() || cap == 0 || len_n == 0 {
            return None;
        }
        let mask = cap - 1;
        let mut idx = ledger_slot_hash(ptr as usize) & mask;
        loop {
            let e = core::ptr::read(base.add(idx));
            if e.ptr.is_null() {
                return None;
            }
            if e.ptr == ptr {
                let mut empty = idx;
                let mut cur = (idx + 1) & mask;
                loop {
                    let item = core::ptr::read(base.add(cur));
                    if item.ptr.is_null() {
                        break;
                    }
                    let home = ledger_slot_hash(item.ptr as usize) & mask;
                    let dist_empty = cur.wrapping_sub(empty) & mask;
                    let dist_home = cur.wrapping_sub(home) & mask;
                    if dist_home >= dist_empty {
                        core::ptr::write(base.add(empty), item);
                        empty = cur;
                    }
                    cur = (cur + 1) & mask;
                }
                core::ptr::write(
                    base.add(empty),
                    LedgerEntry {
                        ptr: core::ptr::null_mut(),
                        len: 0,
                        id: 0,
                    },
                );
                core::ptr::addr_of_mut!(LED_LEN).write(len_n - 1);
                return Some((e.len, e.id));
            }
            idx = (idx + 1) & mask;
        }
    }
}

/// The single allocation entry behind every declared request point
/// (AP-1..AP-4). Counting: len 0 is valid and makes NO allocator call;
/// budget rejection makes NO allocator call; the injected nth failure and
/// real HeapAlloc null both count as attempts and return ERR_ENV_OOM.
fn try_alloc(len: u32) -> Result<(*mut u8, u32), i32> {
    if len == 0 {
        return Ok((core::ptr::null_mut(), 0));
    }
    let mut ledger = LedgerGuard::lock();
    let c = ledger.counters();
    if let Some(budget) = c.budget {
        // u64 arithmetic on both sides: the budget keeps its full i64 value
        // and the live-byte sum cannot wrap before the comparison (r3).
        if c.live_bytes + (len as u64) > budget {
            return Err(ERR_BUDGET);
        }
    }
    c.seq += 1;
    c.attempts += 1;
    if c.fail_nth != 0 && c.seq == c.fail_nth {
        return Err(ERR_ENV_OOM);
    }
    let p = unsafe { memory_alloc(len as usize) } as *mut u8;
    if p.is_null() {
        return Err(ERR_ENV_OOM);
    }
    c.next_id += 1;
    let id = c.next_id;
    if !ledger_insert(p, len, id, c) {
        // ledger failure: roll the user buffer back so accounting stays
        // complete; a refused rollback surfaces through invalid_frees
        let freed = unsafe { memory_free(p as *mut core::ffi::c_void) };
        if freed == 0 {
            c.invalid_frees += 1;
            trace_line(|l| {
                l.s("FREE-INVALID");
            });
        }
        return Err(ERR_ENV_OOM);
    }
    c.allocs += 1;
    c.live += 1;
    // full-precision accumulate (r4): u64 cannot saturate at any budget the
    // i64 setter accepts, so no high bits are ever dropped
    c.live_bytes += len as u64;
    if c.live_bytes > c.peak {
        c.peak = c.live_bytes;
    }
    Ok((p, id))
}

/// free of an owned buffer: null is a no-op (uncounted). The pointer is
/// validated against the EXTERNAL ledger first — a ledger miss is a double
/// free / foreign pointer (counted in invalid_frees, no freed memory is
/// read); a hit is released via HeapFree and only counted as a successful
/// free when the OS call returns nonzero.
fn owned_free(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    // PLAN-1165 / PLAN-1225 (D-1097-17): under an open dispatch epoch,
    // pre-epoch allocations (`e.id <= EPOCH_START_ID`) are deferred to the
    // call boundary so snapshot rollback still sees them; intra-epoch
    // temporaries (`e.id > EPOCH_START_ID`) cannot be in any pre-epoch
    // snapshot and are released immediately without consuming queue slots.
    unsafe {
        if crate::epoch::active() {
            let base = crate::epoch::active_root();
            let mut ledger = LedgerGuard::lock();
            if crate::epoch::is_epoch_local(ptr) {
                release_locked(ptr, ledger.counters());
            } else {
                crate::epoch::defer_free(base, ptr);
            }
            return;
        }
    }
    let mut ledger = LedgerGuard::lock();
    let c = ledger.counters();
    release_locked(ptr, c);
}

/// The release body with the ledger lock already held (`owned_free`'s
/// unlocked wrapper and the epoch boundary both use it).
fn release_locked(ptr: *mut u8, c: &mut Counters) {
    if ptr.is_null() {
        return;
    }
    c.free_attempts += 1;
    let Some((len, id)) = ledger_take(ptr) else {
        c.invalid_frees += 1;
        trace_line(|l| {
            l.s("FREE-INVALID");
        });
        return;
    };
    let ok = unsafe { memory_free(ptr as *mut core::ffi::c_void) };
    if ok == 0 {
        // OS refused the release: the entry was already removed; the
        // accounting treats this as an invalid release attempt.
        c.invalid_frees += 1;
        trace_line(|l| {
            l.s("FREE-INVALID");
        });
        return;
    }
    c.frees += 1;
    if c.live > 0 {
        c.live -= 1;
    }
    // exact release: the ledger-backed length is always <= live_bytes;
    // subtract plainly so no discrepancy can hide behind a floor
    c.live_bytes -= len as u64;
    trace_line(|l| {
        l.s("FREE id=");
        l.u(id);
    });
}

// ---------------------------------------------------------------------------
// trace (stderr, exact frozen line formats)
// ---------------------------------------------------------------------------

struct Line([u8; 160], usize);

impl Line {
    fn new() -> Line {
        Line([0; 160], 0)
    }
    fn b(&mut self, ch: u8) {
        if self.1 < self.0.len() {
            unsafe { write_volatile(self.0.as_mut_ptr().add(self.1), ch) };
            self.1 += 1;
        }
    }
    fn s(&mut self, s: &str) {
        for &ch in s.as_bytes() {
            self.b(ch);
        }
    }
    fn u(&mut self, v: u32) {
        if v == 0 {
            self.b(b'0');
            return;
        }
        let mut buf = [0u8; 10];
        let mut n = 0;
        let mut v = v;
        while v > 0 {
            let digit = b'0' + (v % 10) as u8;
            unsafe { write_volatile(buf.as_mut_ptr().add(n), digit) };
            v /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            let digit = unsafe { read_volatile(buf.as_ptr().add(n)) };
            self.b(digit);
        }
    }
    fn uu(&mut self, v: u64) {
        if v == 0 {
            self.b(b'0');
            return;
        }
        let mut buf = [0u8; 20];
        let mut n = 0;
        let mut v = v;
        while v > 0 {
            let digit = b'0' + (v % 10) as u8;
            unsafe { write_volatile(buf.as_mut_ptr().add(n), digit) };
            v /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            let digit = unsafe { read_volatile(buf.as_ptr().add(n)) };
            self.b(digit);
        }
    }
    fn i(&mut self, v: i32) {
        if v < 0 {
            self.b(b'-');
            self.u(v.unsigned_abs());
        } else {
            self.u(v as u32);
        }
    }
    fn emit(&self) {
        if !TRACE_ON.load(AtomicOrdering::SeqCst) {
            return;
        }
        let Line(buf, len) = self;
        unsafe {
            #[cfg(windows)]
            {
                let handle = GetStdHandle(STD_ERROR_HANDLE);
                let mut written: u32 = 0;
                WriteFile(
                    handle,
                    buf.as_ptr(),
                    *len as u32,
                    &mut written as *mut u32,
                    core::ptr::null_mut(),
                );
            }
            #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
            {
                linux_os::write_stderr(buf.as_ptr(), *len);
            }
        }
    }
}

mod epoch;
mod freestanding_memory;
// PLAN-1170 T-05: console float text (AV rule + no_std shortest printer)
// and the av.text.case/1 uppercase helper.
mod float_digits;
mod float_text;
pub use float_digits::{console_into, rust_display_into};
pub use float_text::{ac_rt_own_console_f32, ac_rt_own_console_f64};
mod case_table;
mod text_case;
pub use case_table::{lower_into, lower_len, next_scalar, upper_into, upper_len};
pub use freestanding_memory::{bcmp, memcmp, memcpy, memmove, memset};
pub use text_case::{ac_rt_own_lower, ac_rt_own_upper};

/// Runtime probes default to resource diagnostics. A PE run can turn those
/// diagnostics off in its startup environment before the first operation.
#[inline(always)]
pub fn resource_diagnostics_enabled() -> bool {
    match RESOURCE_DIAGNOSTICS.load(AtomicOrdering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            #[cfg(windows)]
            let enabled = {
                let mut value = [0u8; 2];
                let written = unsafe {
                    GetEnvironmentVariableA(
                        b"ACE_NATIVE_RESOURCE_DIAGNOSTICS\0".as_ptr(),
                        value.as_mut_ptr(),
                        value.len() as u32,
                    )
                };
                written != 1 || value[0] != b'0'
            };
            #[cfg(all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ))]
            let enabled = unsafe { !linux_os::resource_diagnostics_disabled_by_env() };
            #[cfg(not(any(
                windows,
                all(
                    target_os = "linux",
                    any(target_arch = "x86_64", target_arch = "aarch64")
                )
            )))]
            let enabled = true;
            RESOURCE_DIAGNOSTICS.store(if enabled { 1 } else { 2 }, AtomicOrdering::Relaxed);
            enabled
        }
    }
}

#[inline(always)]
fn emit_line(f: impl FnOnce(&mut Line)) {
    if !TRACE_ON.load(AtomicOrdering::Acquire) {
        return;
    }
    let mut line = Line::new();
    f(&mut line);
    line.b(b'\n');
    line.emit();
}

#[inline(always)]
fn trace_line(f: impl FnOnce(&mut Line)) {
    if !TRACE_ON.load(AtomicOrdering::Acquire) || !TRACE_OPS.load(AtomicOrdering::Acquire) {
        return;
    }
    if resource_diagnostics_enabled() {
        emit_line(f);
    }
}

// The exit summary lines: resource diagnostics that no per-operation switch
// silences (the native lanes' exit audit reads them).
fn summary_line(f: impl FnOnce(&mut Line)) {
    if resource_diagnostics_enabled() {
        emit_line(f);
    }
}

/// PLAN-1170 T-03: switch the PER-OPERATION trace lines (every
/// `trace_line`) on or off; the exit summary lines (`emit_line`) are not part
/// of this switch. A native language program that carries error edges turns
/// the per-operation trace off, so its uncaught-error marker line is the
/// run's FIRST stderr line (the worker's `lang.error` transport reads no
/// further) while the exit audit's summary stays. Additive; default on.
#[no_mangle]
pub extern "system" fn ac_rt_trace_ops(on: i32) {
    TRACE_OPS.store(on != 0, AtomicOrdering::SeqCst);
}

/// PLAN-770: every negative status return writes one `RT-FAIL code=<n>`
/// stderr line BEFORE the value crosses back, so the generated code's
/// explicit ExitProcess(70) path is attributable per failure class (the
/// range trap vs the allocation failure distinction the plan freezes).
fn rt_fail(code: i32) {
    emit_line(|l| {
        l.s("RT-FAIL code=");
        l.i(code);
    });
} // ---------------------------------------------------------------------------
  // ABI-A: scalars by value
  // ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// ABI-B: borrowed buffer (ptr, len) — read-only, never freed by the callee
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// ABI-C: owned buffer out (ptr return + *mut i32 length/status channel)
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn ac_rt_own_make(seed: i32, len: i32, out_len: *mut i32) -> *mut u8 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null_mut();
    }
    trace_line(|l| {
        l.s("OWN-MAKE seed=");
        l.i(seed);
        l.s(" len=");
        l.i(len);
    });
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            // zero length: valid, no allocation
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            for i in 0..len as usize {
                unsafe { write_volatile(p.add(i), (seed.wrapping_add(i as i32)) as u8) };
            }
            trace_line(|l| {
                l.s("OWN-MAKE id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, len) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

/// PLAN-1167 T-03: `auto.widget.time.now-sec.v1` — seconds since the Unix
/// epoch (the 1601-based FILETIME shifted by the documented offset).
#[no_mangle]
pub unsafe extern "system" fn ac_rt_time_now_sec() -> i32 {
    #[cfg(windows)]
    {
        let mut filetime: u64 = 0;
        GetSystemTimeAsFileTime(&mut filetime);
        let secs = (filetime / 10_000_000).saturating_sub(11_644_473_600);
        secs as i32
    }
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        linux_os::clock_realtime_sec()
    }
    #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
    {
        0
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_own_free(ptr: *mut u8) {
    owned_free(ptr);
}

/// PLAN-1067: `ac_rt_own_clone` WITHOUT the probe trace channel. The native
/// scheduler handoff materializes text into this same owned allocator, but a
/// scheduler PE's stderr must stay byte-identical to the AV lane's (no
/// CLONE/RT-FAIL lines), so this entry omits the trace and only reports the
/// status through the frozen out channel. Allocation, ownership and status
/// codes are otherwise exactly `ac_rt_own_clone`'s: the receiver frees the
/// buffer with `ac_rt_own_free`.
#[no_mangle]
pub extern "system" fn ac_rt_own_clone_quiet(
    src: *const u8,
    len: i32,
    out_len: *mut i32,
) -> *mut u8 {
    if len < 0 {
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null_mut();
    }
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, _id)) => {
            if !unsafe { copy_poll(p, src, len as usize) } {
                unsafe { write_volatile(out_len, ERR_CANCELLED) };
                return core::ptr::null_mut();
            }
            unsafe { write_volatile(out_len, len) };
            p
        }
        Err(code) => {
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_own_clone(src: *const u8, len: i32, out_len: *mut i32) -> *mut u8 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null_mut();
    }
    trace_line(|l| {
        l.s("CLONE len=");
        l.i(len);
    });
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            if !unsafe { copy_poll(p, src, len as usize) } {
                rt_fail(ERR_CANCELLED);
                unsafe { write_volatile(out_len, ERR_CANCELLED) };
                return core::ptr::null_mut();
            }
            trace_line(|l| {
                l.s("CLONE id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, len) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_own_concat(
    a_ptr: *const u8,
    a_len: i32,
    b_ptr: *const u8,
    b_len: i32,
    out_len: *mut i32,
) -> *mut u8 {
    trace_line(|l| {
        l.s("CONCAT a=");
        l.i(a_len);
        l.s(" b=");
        l.i(b_len);
    });
    if a_len < 0 || b_len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null_mut();
    }
    // Length arithmetic and the overflow rejection run BEFORE any buffer is
    // read or any allocation is attempted (probe-cases V05-6).
    let total = a_len as u64 + b_len as u64;
    if total > i32::MAX as u64 {
        rt_fail(ERR_LEN_OVERFLOW);
        unsafe { write_volatile(out_len, ERR_LEN_OVERFLOW) };
        return core::ptr::null_mut();
    }
    match try_alloc(total as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            unsafe {
                freestanding_memory::memcpy(p.cast(), a_ptr.cast(), a_len as usize);
                freestanding_memory::memcpy(p.add(a_len as usize).cast(), b_ptr.cast(), b_len as usize);
            }
            trace_line(|l| {
                l.s("CONCAT id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, total as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

/// PLAN-964 (L-22/FStr): render an i32 as a decimal owned Str.
#[no_mangle]
pub extern "system" fn ac_rt_own_display_i32(value: i32, out_len: *mut i32) -> *mut u8 {
    display_integer(u64::from(value.unsigned_abs()), value < 0, out_len)
}

#[no_mangle]
pub extern "system" fn ac_rt_own_display_i64(value: i64, out_len: *mut i32) -> *mut u8 {
    display_integer(value.unsigned_abs(), value < 0, out_len)
}

#[no_mangle]
pub extern "system" fn ac_rt_own_display_u64(value: u64, out_len: *mut i32) -> *mut u8 {
    display_integer(value, false, out_len)
}

fn display_integer(mut magnitude: u64, negative: bool, out_len: *mut i32) -> *mut u8 {
    // Twenty-one bytes fit u64::MAX plus a sign; raw pointer writes avoid pulling
    // core::panicking::panic_bounds_check into no-CRT links.
    let mut buf = [0u8; 24];
    let mut start = buf.len();
    loop {
        if start == 0 {
            break;
        }
        start -= 1;
        unsafe { write_volatile(buf.as_mut_ptr().add(start), b'0' + (magnitude % 10) as u8) };
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    if negative && start > 0 {
        start -= 1;
        unsafe { write_volatile(buf.as_mut_ptr().add(start), b'-') };
    }
    let len = buf.len() - start;
    trace_line(|l| {
        l.s("DISPLAY len=");
        l.i(len as i32);
    });
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            let mut w = 0usize;
            while w < len {
                let byte = unsafe { read_volatile(buf.as_ptr().add(start + w)) };
                unsafe { write_volatile(p.add(w), byte) };
                w += 1;
            }
            trace_line(|l| {
                l.s("DISPLAY id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, len as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

/// PLAN-1167: `bool` display — the interpreter renders a `bool` as
/// `true`/`false` in text (av.rs `TextDisplay`), so a display leaf of a bool
/// field answers the same owned bytes.
#[no_mangle]
pub extern "system" fn ac_rt_own_display_bool(value: i32, out_len: *mut i32) -> *mut u8 {
    let word: &[u8] = if value != 0 { b"true" } else { b"false" };
    let len = word.len();
    trace_line(|l| {
        l.s("DISPLAY len=");
        l.i(len as i32);
    });
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            let mut w = 0usize;
            while w < len {
                unsafe { write_volatile(p.add(w), word[w]) };
                w += 1;
            }
            trace_line(|l| {
                l.s("DISPLAY id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, len as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

/// PLAN-1097（011/025 真语料）：`f32` display leaf. `core::fmt`'s float
/// `Display` is the shortest round-tripping decimal in fixed notation — the
/// same text the checked interpreter and the a2x-ts runtime write
/// (`_displayF32`), and it keeps `NaN`/`inf`/`-inf` identical. `bits` is the
/// f32 carrier word.
#[no_mangle]
pub extern "system" fn ac_rt_own_display_f32(bits: i32, out_len: *mut i32) -> *mut u8 {
    struct FixedBuf {
        bytes: [u8; 80],
        len: usize,
    }
    impl core::fmt::Write for FixedBuf {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let b = s.as_bytes();
            if self.len + b.len() > self.bytes.len() {
                return Err(core::fmt::Error);
            }
            let mut i = 0usize;
            while i < b.len() {
                self.bytes[self.len + i] = b[i];
                i += 1;
            }
            self.len += b.len();
            Ok(())
        }
    }
    let mut buf = FixedBuf {
        bytes: [0u8; 80],
        len: 0,
    };
    let value = f32::from_bits(bits as u32);
    let _ = core::fmt::write(&mut buf, format_args!("{}", value));
    let len = buf.len;
    trace_line(|l| {
        l.s("DISPLAY len=");
        l.i(len as i32);
    });
    match try_alloc(len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            let mut w = 0usize;
            while w < len {
                let byte = unsafe { read_volatile(buf.bytes.as_ptr().add(w)) };
                unsafe { write_volatile(p.add(w), byte) };
                w += 1;
            }
            trace_line(|l| {
                l.s("DISPLAY id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, len as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_own_from_lit(
    lit_ptr: *const u8,
    lit_len: i32,
    out_len: *mut i32,
) -> *mut u8 {
    if lit_len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null_mut();
    }
    trace_line(|l| {
        l.s("LIT len=");
        l.i(lit_len);
    });
    match try_alloc(lit_len as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            if !unsafe { copy_poll(p, lit_ptr, lit_len as usize) } {
                rt_fail(ERR_CANCELLED);
                unsafe { write_volatile(out_len, ERR_CANCELLED) };
                return core::ptr::null_mut();
            }
            trace_line(|l| {
                l.s("LIT id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, lit_len) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

/// PLAN-1305 (`FFI-1C`): C-ABI transfer buffer for foreign owned `Str` and
/// raw `Bytes` returns.
#[repr(C)]
pub struct AceOwnedBuf {
    pub ptr: *mut u8,
    pub len: u64,
    pub cap: u64,
    pub drop_fn: Option<unsafe extern "system" fn(*mut u8, u64, u64)>,
}

struct OwnedBufDropGuard(*mut AceOwnedBuf);
impl Drop for OwnedBufDropGuard {
    fn drop(&mut self) {
        ace_foreign_owned_buf_drop(self.0);
    }
}

#[no_mangle]
pub extern "system" fn ace_foreign_owned_buf_drop(buf: *mut AceOwnedBuf) {
    if buf.is_null() {
        return;
    }
    unsafe {
        if let Some(df) = (*buf).drop_fn.take() {
            df((*buf).ptr, (*buf).len, (*buf).cap);
        }
        (*buf).ptr = core::ptr::null_mut();
        (*buf).len = 0;
        (*buf).cap = 0;
    }
}

#[no_mangle]
pub extern "system" fn ace_foreign_owned_str_adopt(
    buf: *mut AceOwnedBuf,
    out_len: *mut i32,
) -> *mut u8 {
    if buf.is_null() {
        rt_fail(ERR_INVALID_UTF8);
        unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
        return core::ptr::null_mut();
    }
    let _guard = OwnedBufDropGuard(buf);
    let (ptr, len) = unsafe { ((*buf).ptr, (*buf).len) };
    if len > i32::MAX as u64 {
        rt_fail(ERR_LEN_TOO_LARGE);
        unsafe { write_volatile(out_len, ERR_LEN_TOO_LARGE) };
        return core::ptr::null_mut();
    }
    if len > 0 && ptr.is_null() {
        rt_fail(ERR_INVALID_UTF8);
        unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
        return core::ptr::null_mut();
    }
    if len > 0 && utf8_check(ptr, len as u32).is_err() {
        rt_fail(ERR_INVALID_UTF8);
        unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
        return core::ptr::null_mut();
    }
    ac_rt_own_from_lit(ptr, len as i32, out_len)
}

// ---------------------------------------------------------------------------
// ABI-D / ABI-E: record view / record mut / record out-return
// Rec1 layout (frozen): flag: bool @0, count: i32 @4, tag: char(u32) @8,
// size 12, align 4, offsets 4*i (probe-cases §V-02).
// ---------------------------------------------------------------------------

// Nested record layout (review r1 P774-R1-04; decisions.md §D-05):
// Inner { x: i32 @0, y: i32 @4 } — size 8, align 4.
// Outer { inner: Inner @0 (inline, value semantics), flag: bool @8 } —
// size 12, align 4. Offsets are computed recursively per field alignment in
// declaration order; no pointers, assignment copies values.
// ---------------------------------------------------------------------------
// text ops (borrowed UTF-8 buffers; D-02 rules)
// ---------------------------------------------------------------------------

/// Scan `len` bytes: on success return (scalar_count, per-scalar end offsets
/// not materialized); validation is the strict UTF-8 level (rejects
/// overlongs, surrogates, > U+10FFFF, stray continuation bytes).
fn utf8_check(ptr: *const u8, len: u32) -> Result<u32, ()> {
    let mut pos: u32 = 0;
    let mut scalars: u32 = 0;
    while pos + 8 <= len {
        let chunk = unsafe { ptr.add(pos as usize).cast::<u64>().read_unaligned() };
        if (chunk & 0x8080_8080_8080_8080) != 0 {
            break;
        }
        pos += 8;
        scalars += 8;
    }
    while pos < len {
        let b0 = unsafe { *ptr.add(pos as usize) };
        if b0 <= 0x7F {
            pos += 1;
            scalars += 1;
            continue;
        }
        let (seq, ok): (u32, bool) = match b0 {
            0xC2..=0xDF => (2, true),
            0xE0..=0xEF => (3, true),
            0xF0..=0xF4 => (4, true),
            _ => (0, false),
        };
        if !ok || pos + seq > len {
            return Err(());
        }
        // Validate continuation bytes and the tight ranges that reject
        // overlong encodings, surrogates and > U+10FFFF.
        let cont = |i: u32| -> bool {
            let b = unsafe { *ptr.add((pos + i) as usize) };
            (0x80..=0xBF).contains(&b)
        };
        let b1_in = |lo: u8, hi: u8| -> bool {
            let b = unsafe { *ptr.add((pos + 1) as usize) };
            (lo..=hi).contains(&b)
        };
        let strict = match b0 {
            0xC2..=0xDF => cont(1),
            0xE0 => b1_in(0xA0, 0xBF) && cont(2),
            0xE1..=0xEC => cont(1) && cont(2),
            0xED => b1_in(0x80, 0x9F) && cont(2),
            0xEE..=0xEF => cont(1) && cont(2),
            0xF0 => b1_in(0x90, 0xBF) && cont(2) && cont(3),
            0xF1..=0xF3 => cont(1) && cont(2) && cont(3),
            0xF4 => b1_in(0x80, 0x8F) && cont(2) && cont(3),
            _ => false,
        };
        if !strict {
            return Err(());
        }
        pos += seq;
        scalars += 1;
    }
    Ok(scalars)
}

/// Byte offset and decoded value of scalar index `idx` (0-based).
fn utf8_scalar_at(ptr: *const u8, len: u32, idx: u32) -> Result<(u32, u32), i32> {
    let scalars = utf8_check(ptr, len).map_err(|_| ERR_INVALID_UTF8)?;
    if idx >= scalars {
        return Err(ERR_RANGE_OOB);
    }
    if scalars == len {
        return Ok((idx, unsafe { *ptr.add(idx as usize) } as u32));
    }
    let mut pos: u32 = 0;
    let mut sc: u32 = 0;
    while pos < len {
        let b0 = unsafe { *ptr.add(pos as usize) };
        let seq: u32 = match b0 {
            0x00..=0x7F => 1,
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        if sc == idx {
            let value: u32 = match seq {
                1 => b0 as u32,
                2 => {
                    let b1 = unsafe { *ptr.add((pos + 1) as usize) } as u32;
                    ((b0 as u32 & 0x1F) << 6) | (b1 & 0x3F)
                }
                3 => {
                    let b1 = unsafe { *ptr.add((pos + 1) as usize) } as u32;
                    let b2 = unsafe { *ptr.add((pos + 2) as usize) } as u32;
                    ((b0 as u32 & 0x0F) << 12) | ((b1 & 0x3F) << 6) | (b2 & 0x3F)
                }
                _ => {
                    let b1 = unsafe { *ptr.add((pos + 1) as usize) } as u32;
                    let b2 = unsafe { *ptr.add((pos + 2) as usize) } as u32;
                    let b3 = unsafe { *ptr.add((pos + 3) as usize) } as u32;
                    ((b0 as u32 & 0x07) << 18)
                        | ((b1 & 0x3F) << 12)
                        | ((b2 & 0x3F) << 6)
                        | (b3 & 0x3F)
                }
            };
            return Ok((pos, value));
        }
        pos += seq;
        sc += 1;
    }
    Err(ERR_RANGE_OOB)
}

/// PLAN-975 B1: char (Unicode scalar on the I32 channel) materialized
/// as a fresh OWNED 1-scalar UTF-8 buffer (`c.to(Str)`). Invalid scalars
/// fail ERR_INVALID_SCALAR (same rule as char_from_codepoint).
#[no_mangle]
pub extern "system" fn ac_rt_own_from_char(ch: i32, out_len: *mut i32) -> *mut u8 {
    if !(0..=0x10FFFF).contains(&ch) || (0xD800..=0xDFFF).contains(&ch) {
        rt_fail(ERR_INVALID_SCALAR);
        unsafe { write_volatile(out_len, ERR_INVALID_SCALAR) };
        return core::ptr::null_mut();
    }
    let cp = ch as u32;
    let mut buf = [0u8; 4];
    let byte_len: usize = unsafe {
        let p = buf.as_mut_ptr();
        if cp < 0x80 {
            write_volatile(p, cp as u8);
            1
        } else if cp < 0x800 {
            write_volatile(p, 0xC0 | ((cp >> 6) as u8));
            write_volatile(p.add(1), 0x80 | ((cp & 0x3F) as u8));
            2
        } else if cp < 0x10000 {
            write_volatile(p, 0xE0 | ((cp >> 12) as u8));
            write_volatile(p.add(1), 0x80 | (((cp >> 6) & 0x3F) as u8));
            write_volatile(p.add(2), 0x80 | ((cp & 0x3F) as u8));
            3
        } else {
            write_volatile(p, 0xF0 | ((cp >> 18) as u8));
            write_volatile(p.add(1), 0x80 | (((cp >> 12) & 0x3F) as u8));
            write_volatile(p.add(2), 0x80 | (((cp >> 6) & 0x3F) as u8));
            write_volatile(p.add(3), 0x80 | ((cp & 0x3F) as u8));
            4
        }
    };
    let bytes = unsafe { core::slice::from_raw_parts(buf.as_ptr(), byte_len) };
    trace_line(|l| {
        l.s("FROMCHAR len=");
        l.i(bytes.len() as i32);
    });
    match try_alloc(bytes.len() as u32) {
        Ok((p, _id)) if p.is_null() => {
            unsafe { write_volatile(out_len, 0) };
            core::ptr::null_mut()
        }
        Ok((p, id)) => {
            if !unsafe { copy_poll(p, bytes.as_ptr(), bytes.len()) } {
                rt_fail(ERR_CANCELLED);
                unsafe { write_volatile(out_len, ERR_CANCELLED) };
                return core::ptr::null_mut();
            }
            trace_line(|l| {
                l.s("FROMCHAR id=");
                l.u(id);
            });
            unsafe { write_volatile(out_len, bytes.len() as i32) };
            p
        }
        Err(code) => {
            rt_fail(code);
            unsafe { write_volatile(out_len, code) };
            core::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_text_scalars(ptr: *const u8, len: i32) -> i32 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    match utf8_check(ptr, len as u32) {
        Ok(n) => {
            trace_line(|l| {
                l.s("TEXT-SCALARS n=");
                l.i(n as i32);
            });
            n as i32
        }
        Err(()) => {
            rt_fail(ERR_INVALID_UTF8);
            ERR_INVALID_UTF8
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_text_bytes(_ptr: *const u8, len: i32) -> i32 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    trace_line(|l| {
        l.s("TEXT-BYTES n=");
        l.i(len);
    });
    len
}

#[no_mangle]
pub extern "system" fn ac_rt_char_at(ptr: *const u8, len: i32, idx: i32) -> i32 {
    if idx < 0 {
        rt_fail(ERR_RANGE_OOB);
        return ERR_RANGE_OOB;
    }
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    match utf8_scalar_at(ptr, len as u32, idx as u32) {
        Ok((_, value)) => {
            trace_line(|l| {
                l.s("CHAR-AT i=");
                l.i(idx);
                l.s(" v=");
                l.u(value);
            });
            value as i32
        }
        Err(code) => {
            rt_fail(code);
            code
        }
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_text_slice(
    ptr: *const u8,
    len: i32,
    start: i32,
    end: i32,
    out_len: *mut i32,
) -> *const u8 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        unsafe { write_volatile(out_len, ERR_LEN_NEGATIVE) };
        return core::ptr::null();
    }
    if start < 0 || end < 0 {
        rt_fail(ERR_RANGE_OOB);
        unsafe { write_volatile(out_len, ERR_RANGE_OOB) };
        return core::ptr::null();
    }
    if start > end {
        rt_fail(ERR_RANGE_REVERSED);
        unsafe { write_volatile(out_len, ERR_RANGE_REVERSED) };
        return core::ptr::null();
    }
    let scalars = match utf8_check(ptr, len as u32) {
        Ok(n) => n,
        Err(()) => {
            rt_fail(ERR_INVALID_UTF8);
            unsafe { write_volatile(out_len, ERR_INVALID_UTF8) };
            return core::ptr::null();
        }
    };
    if (end as u32) > scalars {
        rt_fail(ERR_RANGE_OOB);
        unsafe { write_volatile(out_len, ERR_RANGE_OOB) };
        return core::ptr::null();
    }
    let (start_off, byte_len) = if scalars == len as u32 {
        (start as u32, (end - start) as u32)
    } else {
        let mut pos: u32 = 0;
        let mut sc: u32 = 0;
        let mut s_off = len as u32;
        let mut e_off = len as u32;
        while sc <= end as u32 && pos < len as u32 {
            if sc == start as u32 {
                s_off = pos;
            }
            if sc == end as u32 {
                e_off = pos;
                break;
            }
            let b0 = unsafe { *ptr.add(pos as usize) };
            let seq: u32 = match b0 {
                0x00..=0x7F => 1,
                0xC2..=0xDF => 2,
                0xE0..=0xEF => 3,
                _ => 4,
            };
            pos += seq;
            sc += 1;
        }
        if start == end {
            (s_off, 0)
        } else {
            (s_off, e_off - s_off)
        }
    };
    trace_line(|l| {
        l.s("SLICE s=");
        l.i(start);
        l.s(" e=");
        l.i(end);
        l.s(" len=");
        l.i(byte_len as i32);
    });
    unsafe { write_volatile(out_len, byte_len as i32) };
    unsafe { ptr.add(start_off as usize) }
}

#[no_mangle]
pub extern "system" fn ac_rt_char_from_codepoint(cp: i32) -> i32 {
    trace_line(|l| {
        l.s("FROM-CP cp=");
        l.i(cp);
    });
    if cp < 0 || cp > 0x10FFFF || (0xD800..=0xDFFF).contains(&cp) {
        rt_fail(ERR_INVALID_SCALAR);
        ERR_INVALID_SCALAR
    } else {
        cp
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_char_to_codepoint(ch: i32) -> i32 {
    if ch < 0 || ch > 0x10FFFF || (0xD800..=0xDFFF).contains(&ch) {
        rt_fail(ERR_INVALID_SCALAR);
        ERR_INVALID_SCALAR
    } else {
        ch
    }
}

// ---------------------------------------------------------------------------
// length boundary conversions (D-01)
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn ac_rt_len_from_i32(v: i32) -> i32 {
    if v < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        ERR_LEN_NEGATIVE
    } else {
        v
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_len_to_i32(v: i64) -> i32 {
    if v < 0 || v > i32::MAX as i64 {
        rt_fail(ERR_LEN_TOO_LARGE);
        ERR_LEN_TOO_LARGE
    } else {
        v as i32
    }
}

// ---------------------------------------------------------------------------
// control / fault injection / summary / trap / hang
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn ac_rt_set_budget(bytes: i64) {
    // Frozen ruling (r1 P774-R1-01, amended r3 P774-R3-01): v >= 0 sets a
    // byte budget where 0 is a real ZERO-byte budget; a negative value
    // clears the ceiling (unlimited). The i64 channel is stored as u64 —
    // NEVER silently truncated to u32 (4 GiB budgets must stay 4 GiB).
    LedgerGuard::lock().counters().budget = if bytes < 0 { None } else { Some(bytes as u64) };
}

#[no_mangle]
pub extern "system" fn ac_rt_fail_nth_alloc(n: i32) {
    LedgerGuard::lock().counters().fail_nth = if n < 0 { 0 } else { n as u32 };
}

#[no_mangle]
pub extern "system" fn ac_rt_fail_ledger_nth(n: i32) {
    // r2 P774-R2-03: dedicated injection for the LEDGER's own metadata
    // allocations (first table + growth), independent of user AP-1..4.
    LedgerGuard::lock().counters().fail_ledger_nth = if n < 0 { 0 } else { n as u32 };
}

#[no_mangle]
pub extern "system" fn ac_rt_shim_error() -> i32 {
    ERR_SHIM
}

fn emit_summary(c: Counters) {
    summary_line(|l| {
        l.s("SUMMARY attempts=");
        l.u(c.attempts);
        l.s(" allocs=");
        l.u(c.allocs);
        l.s(" frees=");
        l.u(c.frees);
        l.s(" live=");
        l.u(c.live);
        l.s(" live_bytes=");
        l.uu(c.live_bytes);
        l.s(" peak=");
        l.uu(c.peak);
    });
    summary_line(|l| {
        l.s("FREESTAT free_attempts=");
        l.u(c.free_attempts);
        l.s(" frees_ok=");
        l.u(c.frees);
        l.s(" invalid=");
        l.u(c.invalid_frees);
    });
    summary_line(|l| {
        l.s("EPOCH calls=");
        l.u(c.epoch_calls);
        l.s(" rollbacks=");
        l.u(c.epoch_rollbacks);
    });
}

#[no_mangle]
pub extern "system" fn ac_rt_summary() {
    let counters = *LedgerGuard::lock().counters();
    emit_summary(counters);
}

#[no_mangle]
pub extern "system" fn ac_rt_check_invariant() -> i32 {
    let counters = *LedgerGuard::lock().counters();
    emit_summary(counters);
    audit(counters)
}

/// PLAN-1067: switch the probe trace channel on/off. Default on; the native
/// scheduler lane's startup wrapper calls it with 0 before the entry runs, so
/// CONCAT/DISPLAY/FREE/CLONE/RT-FAIL observation lines never reach a
/// scheduler PE's stderr (AV emits none). Language-visible status codes and
/// ownership semantics are unchanged.
#[no_mangle]
pub extern "system" fn ac_rt_trace_switch(on: i32) {
    TRACE_ON.store(on != 0, AtomicOrdering::SeqCst);
}

/// PLAN-1067: the QUIET form of [`ac_rt_check_invariant`] — the same
/// accounting predicate (every allocation freed exactly once, no live bytes,
/// no invalid frees) without the stderr summary. The native scheduler drain
/// folds it into its zero-residue audit, so an owned-text leak fails the
/// scheduler PE's exit instead of hiding behind a successful run.
#[no_mangle]
pub extern "system" fn ac_rt_owned_audit() -> i32 {
    audit(*LedgerGuard::lock().counters())
}

fn audit(c: Counters) -> i32 {
    if c.allocs == c.frees && c.live == 0 && c.live_bytes == 0 && c.invalid_frees == 0 {
        0
    } else {
        1
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_trap_after_alloc(len: i32) -> ! {
    let (p, _id) = match try_alloc(len.max(0) as u32) {
        Ok(pair) => pair,
        Err(_) => (core::ptr::null_mut(), 0),
    };
    let _ = p; // the allocation stays live on purpose: OS reclaim boundary
    trace_line(|l| {
        l.s("TRAP-PRE live=");
        l.u(LedgerGuard::lock().counters().live);
    });
    // Deliberate access violation: a volatile write to null is emitted as a
    // real store, so the process dies with 0xC0000005 (not a ud2 trap).
    unsafe { write_volatile(core::ptr::null_mut::<u8>(), 1) };
    loop {
        core::hint::spin_loop();
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_hang_after_alloc(len: i32) -> ! {
    let (p, _id) = match try_alloc(len.max(0) as u32) {
        Ok(pair) => pair,
        Err(_) => (core::ptr::null_mut(), 0),
    };
    let _ = p;
    trace_line(|l| {
        l.s("HANG-PRE live=");
        l.u(LedgerGuard::lock().counters().live);
    });
    loop {
        core::hint::spin_loop();
    }
}

// ---------------------------------------------------------------------------
// R2 control family: restricted refcount handles (candidate comparison only;
// rejected for the first batch — decisions.md §D-06)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// PLAN-770 additions: byte-exact text value equality (D-02: full UTF-8
// value equality; NUL is not a terminator; no normalization). Result is
// 1/0 on the i32 channel — never a negative status for valid buffers (a
// negative length is still a length-domain failure).
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "system" fn ac_rt_text_eq(
    a_ptr: *const u8,
    a_len: i32,
    b_ptr: *const u8,
    b_len: i32,
) -> i32 {
    if a_len < 0 || b_len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    if a_len != b_len {
        return 0;
    }
    if a_len == 0 || a_ptr == b_ptr {
        return 1;
    }
    i32::from(unsafe { freestanding_memory::memcmp(a_ptr.cast(), b_ptr.cast(), a_len as usize) } == 0)
}

#[no_mangle]
pub extern "system" fn ac_rt_text_ne(
    a_ptr: *const u8,
    a_len: i32,
    b_ptr: *const u8,
    b_len: i32,
) -> i32 {
    let eq = ac_rt_text_eq(a_ptr, a_len, b_ptr, b_len);
    if eq < 0 {
        eq
    } else {
        1 - eq
    }
}

// ---------------------------------------------------------------------------
// PLAN-1167 D-1167-04: the float-remainder libcalls.
//
// The native lane emits `fmod`/`fmodf` as IMPORTS (the exe lane resolves them
// from the CRT). An AC module DLL links only these no_std runtimes — no CRT —
// so the very same import needs a definition here. The algorithm is the
// classic exact one (integer remainder of the normalized significands): IEEE
// `fmod` is exact, so every intermediate here is exact too, and a module's
// `%` matches the interpreter bit for bit.
// ---------------------------------------------------------------------------

/// `fmod` on the raw bits: `(|x| mod |y|)` with x's sign, NaN for a zero
/// divisor / infinite or NaN input.
pub fn fmod_pure(x: f64, y: f64) -> f64 {
    let mut uxi = x.to_bits();
    let uyi = y.to_bits();
    let mut ex = ((uxi >> 52) & 0x7ff) as i32;
    let ey = ((uyi >> 52) & 0x7ff) as i32;
    let sx = uxi >> 63;
    if (uyi << 1) == 0 || y.is_nan() || ex == 0x7ff {
        // y == 0, y NaN or x NaN/Inf: (x*y)/(x*y) is the NaN they all answer.
        return (x * y) / (x * y);
    }
    if (uxi << 1) <= (uyi << 1) {
        if (uxi << 1) == (uyi << 1) {
            return 0.0 * x;
        }
        return x;
    }
    // Normalize x and y: the significand carries its implicit bit, and `ex`
    // / `ey` become the unbiased exponents the loop walks.
    if ex == 0 {
        let mut i = uxi << 12;
        while (i >> 63) == 0 {
            ex -= 1;
            i <<= 1;
        }
        uxi <<= -ex + 1;
    } else {
        uxi &= u64::MAX >> 12;
        uxi |= 1u64 << 52;
    }
    let mut uyi = uyi;
    if ey == 0 {
        let mut ey = ey;
        let mut i = uyi << 12;
        while (i >> 63) == 0 {
            ey -= 1;
            i <<= 1;
        }
        uyi <<= -ey + 1;
        return fmod_scaled(uxi, uyi, ex, ey, sx);
    }
    uyi &= u64::MAX >> 12;
    uyi |= 1u64 << 52;
    fmod_scaled(uxi, uyi, ex, ey, sx)
}

/// The long-division loop over normalized significands (exact).
fn fmod_scaled(mut uxi: u64, uyi: u64, mut ex: i32, ey: i32, sx: u64) -> f64 {
    while ex > ey {
        let i = uxi.wrapping_sub(uyi);
        if (i >> 63) == 0 {
            if i == 0 {
                return 0.0 * f64::from_bits(sx << 63);
            }
            uxi = i;
        }
        uxi <<= 1;
        ex -= 1;
    }
    let i = uxi.wrapping_sub(uyi);
    if (i >> 63) == 0 {
        if i == 0 {
            return 0.0 * f64::from_bits(sx << 63);
        }
        uxi = i;
    }
    while (uxi >> 52) == 0 {
        uxi <<= 1;
        ex -= 1;
    }
    // Scale the result back: re-insert the exponent, or shift a subnormal.
    if ex > 0 {
        uxi -= 1u64 << 52;
        uxi |= (ex as u64) << 52;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx << 63;
    f64::from_bits(uxi)
}

/// `fmodf`, the f32 twin (same algorithm at 23-bit precision).
pub fn fmodf_pure(x: f32, y: f32) -> f32 {
    let mut uxi = x.to_bits();
    let uyi = y.to_bits();
    let mut ex = ((uxi >> 23) & 0xff) as i32;
    let ey = ((uyi >> 23) & 0xff) as i32;
    let sx = uxi >> 31;
    if (uyi << 1) == 0 || y.is_nan() || ex == 0xff {
        return (x * y) / (x * y);
    }
    if (uxi << 1) <= (uyi << 1) {
        if (uxi << 1) == (uyi << 1) {
            return 0.0 * x;
        }
        return x;
    }
    if ex == 0 {
        let mut i = uxi << 9;
        while (i >> 31) == 0 {
            ex -= 1;
            i <<= 1;
        }
        uxi <<= -ex + 1;
    } else {
        uxi &= u32::MAX >> 9;
        uxi |= 1u32 << 23;
    }
    let mut uyi = uyi;
    let mut ey = ey;
    if ey == 0 {
        let mut i = uyi << 9;
        while (i >> 31) == 0 {
            ey -= 1;
            i <<= 1;
        }
        uyi <<= -ey + 1;
    } else {
        uyi &= u32::MAX >> 9;
        uyi |= 1u32 << 23;
    }
    while ex > ey {
        let i = uxi.wrapping_sub(uyi);
        if (i >> 31) == 0 {
            if i == 0 {
                return 0.0 * f32::from_bits(sx << 31);
            }
            uxi = i;
        }
        uxi <<= 1;
        ex -= 1;
    }
    let i = uxi.wrapping_sub(uyi);
    if (i >> 31) == 0 {
        if i == 0 {
            return 0.0 * f32::from_bits(sx << 31);
        }
        uxi = i;
    }
    while (uxi >> 23) == 0 {
        uxi <<= 1;
        ex -= 1;
    }
    if ex > 0 {
        uxi -= 1u32 << 23;
        uxi |= (ex as u32) << 23;
    } else {
        uxi >>= -ex + 1;
    }
    uxi |= sx << 31;
    f32::from_bits(uxi)
}

#[no_mangle]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    fmod_pure(x, y)
}

#[no_mangle]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    fmodf_pure(x, y)
}

// ---------------------------------------------------------------------------
// PLAN-1167 D-1167-06 (012): the text scan family.
//
// `StrFind` answers the SCALAR index of `pattern` in `text` starting at the
// scalar index `start` (-1 = miss; the AV interpreter's rule exactly), and
// `StrTrim` trims space / tab / LF / CR at both ends. Both are exported for
// the stateful lane; the pure halves below hold the semantics so the AV and
// native lanes agree on every boundary (mid-scalar starts, empty pattern,
// all-whitespace text).
// ---------------------------------------------------------------------------

/// The byte offset of scalar `index` in `text`, or None when the index is
/// out of range or lands inside a scalar (the AV `scalar_boundary` rule).
pub fn scalar_offset(text: &[u8], index: i32) -> Option<usize> {
    if index < 0 {
        return None;
    }
    let mut seen: i32 = 0;
    let mut at = 0usize;
    while at < text.len() {
        if seen == index {
            return Some(at);
        }
        at += 1;
        while at < text.len() && (text[at] & 0xC0) == 0x80 {
            at += 1;
        }
        seen += 1;
    }
    if seen == index {
        Some(at)
    } else {
        None
    }
}

/// The first byte position of `needle` in `haystack` (empty needle = 0).
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    let mut at = 0usize;
    while at + needle.len() <= haystack.len() {
        if &haystack[at..at + needle.len()] == needle {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// The scalar count of a UTF-8 slice (continuation bytes excluded).
fn scalar_count(text: &[u8]) -> i32 {
    let mut count = 0i32;
    for byte in text {
        if (byte & 0xC0) != 0x80 {
            count += 1;
        }
    }
    count
}

/// `find` in scalar-index domain: -1 on a miss, the start's scalar index plus
/// the scalars before the hit otherwise.
pub fn str_find_pure(text: &[u8], pattern: &[u8], start: i32) -> i32 {
    let Some(offset) = scalar_offset(text, start) else {
        return -1;
    };
    let tail = &text[offset..];
    match find_bytes(tail, pattern) {
        Some(byte) => start + scalar_count(&tail[..byte]),
        None => -1,
    }
}

/// The kept byte range after trimming space / tab / LF / CR at both ends:
/// `(first byte offset, kept byte length)`.
pub fn trim_range(text: &[u8]) -> (usize, usize) {
    let is_space = |b: u8| matches!(b, b' ' | 0x09 | 0x0A | 0x0D);
    let mut first = 0usize;
    while first < text.len() && is_space(text[first]) {
        first += 1;
    }
    let mut end = text.len();
    while end > first && is_space(text[end - 1]) {
        end -= 1;
    }
    (first, end - first)
}

/// `ac_rt_str_find(text, text_len, pattern, pattern_len, start) -> i32`:
/// the scalar index of the hit, `-1` for a miss, and a runtime status at
/// `-2` or below for invalid input (never `-1`, so hit/miss/error split).
#[no_mangle]
pub extern "system" fn ac_rt_str_find(
    text: *const u8,
    text_len: i32,
    pattern: *const u8,
    pattern_len: i32,
    start: i32,
) -> i32 {
    if text_len < 0 || pattern_len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    if utf8_check(text, text_len as u32).is_err()
        || utf8_check(pattern, pattern_len as u32).is_err()
    {
        rt_fail(ERR_INVALID_UTF8);
        return ERR_INVALID_UTF8;
    }
    let text_bytes = if text_len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(text, text_len as usize) }
    };
    let pattern_bytes = if pattern_len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(pattern, pattern_len as usize) }
    };
    let found = str_find_pure(text_bytes, pattern_bytes, start);
    trace_line(|l| {
        l.s("STR-FIND at=");
        l.i(found);
    });
    found
}

/// `ac_rt_trim_range(ptr, len, out_first) -> i32`: the kept byte length
/// written as the answer and the first kept byte offset into `out_first`;
/// a negative status for invalid input.
#[no_mangle]
pub extern "system" fn ac_rt_trim_range(ptr: *const u8, len: i32, out_first: *mut i32) -> i32 {
    if len < 0 {
        rt_fail(ERR_LEN_NEGATIVE);
        return ERR_LEN_NEGATIVE;
    }
    if utf8_check(ptr, len as u32).is_err() {
        rt_fail(ERR_INVALID_UTF8);
        return ERR_INVALID_UTF8;
    }
    let bytes = if len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(ptr, len as usize) }
    };
    let (first, kept) = trim_range(bytes);
    if !out_first.is_null() {
        unsafe { write_volatile(out_first, first as i32) };
    }
    trace_line(|l| {
        l.s("STR-TRIM first=");
        l.i(first as i32);
        l.s(" kept=");
        l.i(kept as i32);
    });
    kept as i32
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // The shim never panics by construction; if it ever does, die loudly
    // without unwinding across the ABI.
    loop {
        core::hint::spin_loop();
    }
}
