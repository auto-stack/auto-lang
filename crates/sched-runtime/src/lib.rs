//! PLAN-1067 — the native task-scheduler runtime (callee side of the
//! `mn.sched.runtime/1` ABI).
//!
//! The M2-B native lane executes the SAME scheduler surface PLAN-968 froze
//! for AV / A2R: `task` actor drivers, `Task.spawn`, `send`/`ask`/`reply`,
//! `await`, `go`, `sleep` and `stop`. This crate is the real machine side of
//! that surface for the MIR-native backend: one OS thread per task chain,
//! bounded FIFO mailboxes with sender backpressure (a full mailbox parks the
//! sender), single-consumer ask/reply ports, and an orderly exit drain
//! (stop flags → buffered messages still deliver → stop hooks run → every
//! thread joins → every allocation is released).
//!
//! Identity/constraints:
//! * `no_std` and kernel32-only, exactly like the other mn support libraries
//!   (`ace-text-runtime`, `ace-collections-runtime`): the produced PE keeps
//!   its CRT-free import set. The panic handler exits the process, so no
//!   unwinding can cross the ABI.
//! * Synchronization is `SRWLOCK` + `CONDITION_VARIABLE`, both valid when
//!   zero-initialized, so the whole registry is const-static and needs no
//!   runtime initialization.
//! * Every heap block is charged to `LIVE_ALLOCS`; `mn_sched_drain` releases
//!   the whole registry and returns the residue. A non-zero residue is the
//!   named `sched.leak` exit the lane wrapper reports — it is never silently
//!   swallowed.
//! * Language errors are NOT success sentinels: `mn_sched_fail(code)` writes
//!   the frozen message to stderr and exits with the native trap code (70),
//!   the same classification `fail(...)`/`.?` use on this lane. The
//!   ordinary-language scheduler route (PLAN-1170) reports its uncaught
//!   language errors and named failures through `mn_sched_lang_report` /
//!   `mn_sched_lang_fail(_span)` instead: same stderr, exit 73.

#![no_std]
#![allow(non_snake_case)]

#[cfg(windows)]
mod net;

use core::ffi::c_void;
use core::ptr::{addr_of_mut, null_mut};
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

// The lane links exactly ONE Rust support staticlib, so this archive must
// also carry the freestanding mem* intrinsics core lowers to (memcpy /
// memmove / memset / memcmp). They are owned by the embedded owned-text
// runtime; referencing them here keeps their objects in the archive — a
// second Rust staticlib in the same link would collide on the panic/unwind
// runtime symbols.
type CopyFn = unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> *mut c_void;
type SetFn = unsafe extern "C" fn(*mut c_void, i32, usize) -> *mut c_void;
type CmpFn = unsafe extern "C" fn(*const c_void, *const c_void, usize) -> i32;

#[used]
static KEEP_MEMCPY: [CopyFn; 1] = [ac_text_runtime::memcpy];
#[used]
static KEEP_MEMMOVE: [CopyFn; 1] = [ac_text_runtime::memmove];
#[used]
static KEEP_MEMSET: [SetFn; 1] = [ac_text_runtime::memset];
#[used]
static KEEP_MEMCMP: [CmpFn; 1] = [ac_text_runtime::memcmp];

// No local #[panic_handler]: this runtime IS the lane's single Rust staticlib
// and the embedded owned-text runtime owns the one panic_impl. Its handler
// spins (documented upstream: the shims never panic by construction); a
// runaway panic is therefore contained by the executor's run budget instead
// of unwinding across the ABI — never a silent success code.

// ---------------------------------------------------------------------------
// kernel32 surface (the only OS dependency; same set the other runtimes use)
// ---------------------------------------------------------------------------

const HEAP_ZERO_MEMORY: u32 = 0x0000_0008;
const INFINITE: u32 = 0xFFFF_FFFF;
const STD_ERROR_HANDLE: i32 = -12;
const EXIT_TRAP: u32 = 70;
/// PLAN-1170 (T-03 review): the language-error exit of an uncaught language
/// error / a named scheduler failure on the ordinary-language scheduler
/// route (the only transport that produces it — never a guest trap).
const EXIT_LANG_ERROR: u32 = 73;
/// PLAN-1170 (round-2 review): the prefix of the LAST stderr line of every
/// language-error exit here, written immediately before
/// `ExitProcess(EXIT_LANG_ERROR)`: `MN-LANG-EXIT <nonce>` with the
/// per-request nonce (`LANG_NONCE`) as 16 lowercase hex digits. Twin of
/// `ace_native::config::LANG_ERROR_TRAILER_PREFIX` (the worker compares
/// against exactly these bytes for ITS nonce; keep both in step).
const LANG_ERROR_TRAILER_PREFIX: &[u8] = b"MN-LANG-EXIT ";
/// The per-request language-error nonce of the ordinary-language scheduler
/// route (the worker generates it; the route's startup wrapper hands it over
/// through `mn_sched_lang_nonce_set` before the entry runs). The PLAN-1067
/// lane never sets it and never prints a trailer.
static LANG_NONCE: AtomicU64 = AtomicU64::new(0);

/// PLAN-1170 (round-2 review): the language route's startup wrapper calls
/// this with the worker's per-request nonce BEFORE the entry runs, so every
/// language-error report of this process (`mn_sched_lang_report`,
/// `mn_sched_lang_fail(_span)`, from any task thread) ends with the trailer
/// line naming it. Additive: the PLAN-1067 lane never calls it.
#[no_mangle]
pub extern "system" fn mn_sched_lang_nonce_set(nonce: u64) {
    LANG_NONCE.store(nonce, Ordering::SeqCst);
}

/// The trailer line: `MN-LANG-EXIT <16 lowercase hex digits of the nonce>`.
unsafe fn write_lang_error_trailer(handle: isize) {
    let nonce = LANG_NONCE.load(Ordering::SeqCst);
    write_diagnostic(handle, LANG_ERROR_TRAILER_PREFIX);
    let mut digits = [0u8; 16];
    for (i, d) in digits.iter_mut().enumerate() {
        let nibble = ((nonce >> (4 * (15 - i))) & 0xF) as u8;
        *d = if nibble < 10 {
            b'0' + nibble
        } else {
            b'a' + (nibble - 10)
        };
    }
    write_diagnostic(handle, &digits);
    write_diagnostic(handle, b"\n");
}

// Separate from the scheduler registry. A guest may do platform I/O while
// another task is parked in the scheduler, without holding a mailbox lock.
static mut PLATFORM_LOCK: SrwLock = SrwLock { ptr: 0 };

#[no_mangle]
pub extern "system" fn mn_sched_platform_acquire() {
    unsafe { AcquireSRWLockExclusive(addr_of_mut!(PLATFORM_LOCK)) };
}

#[no_mangle]
pub extern "system" fn mn_sched_platform_release() {
    unsafe { ReleaseSRWLockExclusive(addr_of_mut!(PLATFORM_LOCK)) };
}

#[cfg(not(windows))]
#[no_mangle]
pub extern "system" fn mn_sched_net_drain() -> i32 {
    0
}

#[cfg(windows)]
#[repr(C)]
pub struct SrwLock {
    ptr: usize,
}

#[cfg(windows)]
#[repr(C)]
pub struct CondVar {
    ptr: usize,
}

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(id: i32) -> isize;
    fn WriteFile(
        file: isize,
        buffer: *const u8,
        bytes: u32,
        written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn GetProcessHeap() -> isize;
    fn HeapAlloc(heap: isize, flags: u32, bytes: usize) -> *mut c_void;
    fn HeapFree(heap: isize, flags: u32, ptr: *mut c_void) -> i32;
    fn CreateThread(
        attributes: *mut c_void,
        stack_size: usize,
        start: extern "system" fn(*mut c_void) -> u32,
        parameter: *mut c_void,
        flags: u32,
        thread_id: *mut u32,
    ) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn Sleep(ms: u32);
    fn TlsAlloc() -> u32;
    fn TlsSetValue(index: u32, value: *mut c_void) -> i32;
    fn TlsGetValue(index: u32) -> *mut c_void;
    fn AcquireSRWLockExclusive(lock: *mut SrwLock);
    fn ReleaseSRWLockExclusive(lock: *mut SrwLock);
    fn SleepConditionVariableSRW(cv: *mut CondVar, lock: *mut SrwLock, ms: u32, flags: u32) -> i32;
    fn WakeConditionVariable(cv: *mut CondVar);
    fn WakeAllConditionVariable(cv: *mut CondVar);
    fn ExitProcess(code: u32) -> !;
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux_os {
    #[cfg(target_arch = "aarch64")]
    use ac_text_runtime::linux_os::{sc1, sc2, sc3, sc4, sc6};
    #[cfg(target_arch = "x86_64")]
    use core::arch::asm;
    use core::ffi::c_void;
    use core::ptr::{addr_of_mut, null, null_mut};
    use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};

    #[cfg(target_arch = "x86_64")]
    const SYS_WRITE: isize = 1;
    #[cfg(target_arch = "aarch64")]
    const SYS_WRITE: isize = 64;
    #[cfg(target_arch = "x86_64")]
    const SYS_MMAP: isize = 9;
    #[cfg(target_arch = "aarch64")]
    const SYS_MMAP: isize = 222;
    #[cfg(target_arch = "x86_64")]
    const SYS_MUNMAP: isize = 11;
    #[cfg(target_arch = "aarch64")]
    const SYS_MUNMAP: isize = 215;
    #[cfg(target_arch = "x86_64")]
    const SYS_NANOSLEEP: isize = 35;
    #[cfg(target_arch = "aarch64")]
    const SYS_NANOSLEEP: isize = 101;
    #[cfg(target_arch = "x86_64")]
    const SYS_CLONE: isize = 56;
    #[cfg(target_arch = "x86_64")]
    const SYS_EXIT: isize = 60;
    #[cfg(target_arch = "aarch64")]
    const SYS_EXIT: isize = 93;
    #[cfg(target_arch = "x86_64")]
    const SYS_GETTID: isize = 186;
    #[cfg(target_arch = "aarch64")]
    const SYS_GETTID: isize = 178;
    #[cfg(target_arch = "x86_64")]
    const SYS_FUTEX: isize = 202;
    #[cfg(target_arch = "aarch64")]
    const SYS_FUTEX: isize = 98;
    #[cfg(target_arch = "x86_64")]
    const SYS_EXIT_GROUP: isize = 231;
    #[cfg(target_arch = "aarch64")]
    const SYS_EXIT_GROUP: isize = 94;

    const PROT_READ_WRITE: usize = 3;
    const MAP_PRIVATE_ANON: usize = 0x22;
    const THREAD_STACK_LEN: usize = 1024 * 1024;

    const FUTEX_WAIT: u32 = 0;
    const FUTEX_WAIT_PRIVATE: u32 = 128;
    const FUTEX_WAKE_PRIVATE: u32 = 129;

    // CLONE_VM | CLONE_FS | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD
    // | CLONE_PARENT_SETTID | CLONE_CHILD_CLEARTID
    const CLONE_FLAGS: usize = 0x0031_0f00;

    #[repr(C)]
    pub struct SrwLock {
        pub ptr: usize,
    }

    #[repr(C)]
    pub struct CondVar {
        pub ptr: usize,
    }

    #[derive(Clone, Copy)]
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }

    #[repr(C)]
    struct LinuxThread {
        stack_base: *mut u8,
        stack_len: usize,
        start: extern "system" fn(*mut c_void) -> u32,
        param: *mut c_void,
        tid: AtomicI32,
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn sc1(nr: isize, a1: usize) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn sc2(nr: isize, a1: usize, a2: usize) -> isize {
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

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn sc3(nr: isize, a1: usize, a2: usize, a3: usize) -> isize {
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

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn sc4(nr: isize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            in("rdx") a3,
            in("r10") a4,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn sc6(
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

    unsafe fn mmap_anon(len: usize) -> *mut u8 {
        let r = sc6(
            SYS_MMAP,
            0,
            len,
            PROT_READ_WRITE,
            MAP_PRIVATE_ANON,
            (-1isize) as usize,
            0,
        );
        if (-4095..=-1).contains(&r) {
            null_mut()
        } else {
            r as *mut u8
        }
    }

    unsafe fn os_alloc_zeroed(bytes: usize) -> *mut u8 {
        let page = ac_text_runtime::linux_os::page_size();
        let Some(total) = bytes
            .checked_add(16)
            .and_then(|n| n.checked_add(page - 1))
            .map(|n| n & !(page - 1))
        else {
            return null_mut();
        };
        let base = mmap_anon(total);
        if base.is_null() {
            return null_mut();
        }
        *(base as *mut usize) = total;
        base.add(16)
    }

    unsafe fn os_free(ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        let base = ptr.sub(16);
        let total = *(base as *const usize);
        let _ = sc2(SYS_MUNMAP, base as usize, total);
    }

    pub unsafe fn GetStdHandle(id: i32) -> isize {
        if id == super::STD_ERROR_HANDLE {
            2
        } else {
            -1
        }
    }

    pub unsafe fn WriteFile(
        file: isize,
        buffer: *const u8,
        bytes: u32,
        written: *mut u32,
        _overlapped: *mut c_void,
    ) -> i32 {
        let mut off = 0usize;
        let len = bytes as usize;
        while off < len {
            let n = sc3(SYS_WRITE, file as usize, buffer.add(off) as usize, len - off);
            if n == -4 {
                continue;
            }
            if n <= 0 {
                break;
            }
            off += n as usize;
        }
        if !written.is_null() {
            *written = off as u32;
        }
        1
    }

    pub unsafe fn GetProcessHeap() -> isize {
        1
    }

    pub unsafe fn HeapAlloc(_heap: isize, _flags: u32, bytes: usize) -> *mut c_void {
        os_alloc_zeroed(bytes) as *mut c_void
    }

    pub unsafe fn HeapFree(_heap: isize, _flags: u32, ptr: *mut c_void) -> i32 {
        os_free(ptr as *mut u8);
        1
    }

    #[inline(always)]
    unsafe fn futex_wait(addr: *const u32, op: u32, expected: u32, timeout: *const Timespec) {
        let _ = sc4(
            SYS_FUTEX,
            addr as usize,
            op as usize,
            expected as usize,
            timeout as usize,
        );
    }

    #[inline(always)]
    unsafe fn futex_wake(addr: *const u32, count: i32) {
        let _ = sc3(
            SYS_FUTEX,
            addr as usize,
            FUTEX_WAKE_PRIVATE as usize,
            count as usize,
        );
    }

    pub unsafe fn AcquireSRWLockExclusive(lock: *mut SrwLock) {
        let state = &*((&(*lock).ptr as *const usize) as *const AtomicU32);
        if state
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            while state.swap(2, Ordering::Acquire) != 0 {
                futex_wait(state.as_ptr(), FUTEX_WAIT_PRIVATE, 2, null());
            }
        }
    }

    pub unsafe fn ReleaseSRWLockExclusive(lock: *mut SrwLock) {
        let state = &*((&(*lock).ptr as *const usize) as *const AtomicU32);
        if state.swap(0, Ordering::Release) == 2 {
            futex_wake(state.as_ptr(), 1);
        }
    }

    pub unsafe fn SleepConditionVariableSRW(
        cv: *mut CondVar,
        lock: *mut SrwLock,
        ms: u32,
        _flags: u32,
    ) -> i32 {
        let seq_atom = &*((&(*cv).ptr as *const usize) as *const AtomicU32);
        let seq = seq_atom.load(Ordering::Relaxed);
        ReleaseSRWLockExclusive(lock);
        if ms == super::INFINITE {
            futex_wait(seq_atom.as_ptr(), FUTEX_WAIT_PRIVATE, seq, null());
        } else {
            let ts = Timespec {
                tv_sec: (ms / 1000) as i64,
                tv_nsec: ((ms % 1000) as i64) * 1_000_000,
            };
            futex_wait(seq_atom.as_ptr(), FUTEX_WAIT_PRIVATE, seq, &ts);
        }
        AcquireSRWLockExclusive(lock);
        1
    }

    pub unsafe fn WakeConditionVariable(cv: *mut CondVar) {
        let seq_atom = &*((&(*cv).ptr as *const usize) as *const AtomicU32);
        seq_atom.fetch_add(1, Ordering::Release);
        futex_wake(seq_atom.as_ptr(), 1);
    }

    pub unsafe fn WakeAllConditionVariable(cv: *mut CondVar) {
        let seq_atom = &*((&(*cv).ptr as *const usize) as *const AtomicU32);
        seq_atom.fetch_add(1, Ordering::Release);
        futex_wake(seq_atom.as_ptr(), i32::MAX);
    }

    const TLS_KEYS: usize = 4;
    const TLS_THREADS: usize = 512;

    #[derive(Clone, Copy)]
    struct TlsEntry {
        tid: i32,
        vals: [isize; TLS_KEYS],
    }

    static TLS_NEXT_KEY: AtomicU32 = AtomicU32::new(0);
    static mut TLS_LOCK: SrwLock = SrwLock { ptr: 0 };
    static mut TLS_TABLE: [TlsEntry; TLS_THREADS] = [TlsEntry {
        tid: 0,
        vals: [0; TLS_KEYS],
    }; TLS_THREADS];

    unsafe fn current_tid() -> i32 {
        let r = sc1(SYS_GETTID, 0);
        if r > 0 {
            r as i32
        } else {
            1
        }
    }

    unsafe fn tls_cleanup_current_thread() {
        let tid = current_tid();
        AcquireSRWLockExclusive(addr_of_mut!(TLS_LOCK));
        let table = &mut *addr_of_mut!(TLS_TABLE);
        for entry in table.iter_mut() {
            if entry.tid == tid {
                entry.tid = 0;
                entry.vals = [0; TLS_KEYS];
            }
        }
        ReleaseSRWLockExclusive(addr_of_mut!(TLS_LOCK));
    }

    pub unsafe fn TlsAlloc() -> u32 {
        let prev = TLS_NEXT_KEY.load(Ordering::SeqCst);
        if prev as usize >= TLS_KEYS {
            return u32::MAX;
        }
        let key = TLS_NEXT_KEY.fetch_add(1, Ordering::SeqCst);
        if (key as usize) < TLS_KEYS {
            key
        } else {
            u32::MAX
        }
    }

    pub unsafe fn TlsSetValue(index: u32, value: *mut c_void) -> i32 {
        if (index as usize) >= TLS_KEYS {
            return 0;
        }
        let tid = current_tid();
        AcquireSRWLockExclusive(addr_of_mut!(TLS_LOCK));
        let table = &mut *addr_of_mut!(TLS_TABLE);
        let mut free_slot = None;
        let mut found = None;
        for (i, entry) in table.iter().enumerate() {
            if entry.tid == tid {
                found = Some(i);
                break;
            }
            if entry.tid == 0 && free_slot.is_none() {
                free_slot = Some(i);
            }
        }
        let ok = if let Some(i) = found {
            table[i].vals[index as usize] = value as isize;
            1
        } else if let Some(i) = free_slot {
            table[i].tid = tid;
            table[i].vals = [0; TLS_KEYS];
            table[i].vals[index as usize] = value as isize;
            1
        } else {
            0
        };
        ReleaseSRWLockExclusive(addr_of_mut!(TLS_LOCK));
        ok
    }

    pub unsafe fn TlsGetValue(index: u32) -> *mut c_void {
        if (index as usize) >= TLS_KEYS {
            return null_mut();
        }
        let tid = current_tid();
        AcquireSRWLockExclusive(addr_of_mut!(TLS_LOCK));
        let table = &*addr_of_mut!(TLS_TABLE);
        let mut out = null_mut();
        for entry in table.iter() {
            if entry.tid == tid {
                out = entry.vals[index as usize] as *mut c_void;
                break;
            }
        }
        ReleaseSRWLockExclusive(addr_of_mut!(TLS_LOCK));
        out
    }

    extern "C" fn linux_thread_trampoline(state: *mut LinuxThread) -> ! {
        unsafe {
            let start = (*state).start;
            let param = (*state).param;
            let _ = start(param);
            tls_cleanup_current_thread();
            loop {
                let _ = sc1(SYS_EXIT, 0);
            }
        }
    }

    pub unsafe fn CreateThread(
        _attributes: *mut c_void,
        _stack_size: usize,
        start: extern "system" fn(*mut c_void) -> u32,
        parameter: *mut c_void,
        _flags: u32,
        thread_id: *mut u32,
    ) -> *mut c_void {
        let stack_base = mmap_anon(THREAD_STACK_LEN);
        if stack_base.is_null() {
            return null_mut();
        }
        let state = os_alloc_zeroed(core::mem::size_of::<LinuxThread>()) as *mut LinuxThread;
        if state.is_null() {
            let _ = sc2(SYS_MUNMAP, stack_base as usize, THREAD_STACK_LEN);
            return null_mut();
        }
        (*state).stack_base = stack_base;
        (*state).stack_len = THREAD_STACK_LEN;
        (*state).start = start;
        (*state).param = parameter;
        (*state).tid = AtomicI32::new(-1);

        let stack_top = (stack_base as usize + THREAD_STACK_LEN) & !15usize;
        let child_sp = stack_top - 16;
        *(child_sp as *mut usize) = state as usize;
        *((child_sp + 8) as *mut usize) = linux_thread_trampoline as *const () as usize;

        let tid_ptr = (*state).tid.as_ptr() as usize;
        #[cfg(target_arch = "aarch64")]
        let ret = ac_text_runtime::linux_os::clone_thread(CLONE_FLAGS, child_sp, tid_ptr);
        #[cfg(target_arch = "x86_64")]
        let ret: isize;
        #[cfg(target_arch = "x86_64")]
        asm!(
            "syscall",
            "test rax, rax",
            "jnz 2f",
            "pop rdi",
            "pop rax",
            "xor rbp, rbp",
            "call rax",
            "2:",
            inlateout("rax") SYS_CLONE => ret,
            in("rdi") CLONE_FLAGS,
            in("rsi") child_sp,
            in("rdx") tid_ptr,
            in("r10") tid_ptr,
            in("r8") 0usize,
            lateout("rcx") _,
            lateout("r11") _,
        );
        if ret < 0 {
            let _ = sc2(SYS_MUNMAP, stack_base as usize, THREAD_STACK_LEN);
            os_free(state as *mut u8);
            return null_mut();
        }
        if !thread_id.is_null() {
            *thread_id = ret as u32;
        }
        state as *mut c_void
    }

    pub unsafe fn WaitForSingleObject(handle: *mut c_void, _ms: u32) -> u32 {
        if handle.is_null() {
            return 0;
        }
        let state = handle as *mut LinuxThread;
        loop {
            let t = (*state).tid.load(Ordering::Acquire);
            if t == 0 {
                break;
            }
            futex_wait((*state).tid.as_ptr() as *const u32, FUTEX_WAIT, t as u32, null());
        }
        0
    }

    pub unsafe fn CloseHandle(handle: *mut c_void) -> i32 {
        if !handle.is_null() {
            let state = handle as *mut LinuxThread;
            let _ = sc2(
                SYS_MUNMAP,
                (*state).stack_base as usize,
                (*state).stack_len,
            );
            os_free(state as *mut u8);
        }
        1
    }

    pub unsafe fn Sleep(ms: u32) {
        let mut req = Timespec {
            tv_sec: (ms / 1000) as i64,
            tv_nsec: ((ms % 1000) as i64) * 1_000_000,
        };
        let mut rem = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        loop {
            let r = sc2(
                SYS_NANOSLEEP,
                (&req as *const Timespec) as usize,
                (&mut rem as *mut Timespec) as usize,
            );
            if r == -4 {
                req = rem;
                continue;
            }
            break;
        }
    }

    pub unsafe fn ExitProcess(code: u32) -> ! {
        loop {
            let _ = sc1(SYS_EXIT_GROUP, code as usize);
        }
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use linux_os::{
    AcquireSRWLockExclusive, CloseHandle, CondVar, CreateThread, ExitProcess, GetProcessHeap,
    GetStdHandle, HeapAlloc, HeapFree, ReleaseSRWLockExclusive, Sleep, SleepConditionVariableSRW,
    SrwLock, TlsAlloc, TlsGetValue, TlsSetValue, WaitForSingleObject, WakeAllConditionVariable,
    WakeConditionVariable, WriteFile,
};

// ---------------------------------------------------------------------------
// frozen value/status surface (mn.sched.runtime/1)
// ---------------------------------------------------------------------------

/// One scheduler value. `tag`: 0 = i32, 1 = bool, 2 = owned text (ptr/len in
/// `a`/`b`; the native lane materializes the bytes into an owned-text-runtime
/// buffer at the handoff, so the RECEIVER frees it with `ac_rt_own_free`).
/// The three-word shape keeps the ABI open for the typed/payload surface
/// without a second entry set. Tag 3 (PLAN-1170, additive) is a wide
/// integer word in `a` — only the ordinary-language scheduler route emits it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SchedVal {
    pub tag: i64,
    pub a: i64,
    pub b: i64,
}

impl SchedVal {
    const fn zero() -> Self {
        SchedVal { tag: 0, a: 0, b: 0 }
    }
}

// ---------------------------------------------------------------------------
// value materialization (PLAN-1067 T-03)
// ---------------------------------------------------------------------------

/// The scheduler handoff follows the frozen AV/A2R rule: text crossing a
/// task boundary materializes into an OWNED buffer (copy semantics — the
/// sender keeps its own value). Materializing goes through the embedded
/// owned-text runtime's allocator, which is exactly the allocator the guest
/// frees with (`ac_rt_own_free`); scalars pass through untouched.
unsafe fn materialize(val: *const SchedVal) -> Option<SchedVal> {
    let value = core::ptr::read_volatile(val);
    match value.tag {
        // PLAN-1170 (T-02): tag 3 is the wide-integer word (no owned bytes).
        0 | 1 | 3 => Some(value),
        2 => {
            if value.b < 0 || (value.b > 0 && value.a == 0) {
                return None;
            }
            let mut out_len: i32 = 0;
            let ptr = ac_text_runtime::ac_rt_own_clone_quiet(
                value.a as *const u8,
                value.b as i32,
                &mut out_len,
            );
            if ptr.is_null() && out_len != 0 {
                // Allocation/cancel failure: the negative status is already
                // in `out_len`; the lane reports the named resource error.
                return None;
            }
            Some(SchedVal {
                tag: 2,
                a: ptr as i64,
                b: out_len as i64,
            })
        }
        _ => None,
    }
}

/// Release every materialized initializer plus its array block (failure
/// paths only — on success the driver owns the values and frees them).
unsafe fn release_args(argc: i32, copied: *mut SchedVal) {
    if copied.is_null() {
        return;
    }
    for i in 0..argc.max(0) as usize {
        release_value(core::ptr::read_volatile(copied.add(i)));
    }
    free(copied as *mut u8);
}
/// Release one materialized value that never reached a consumer (failed
/// enqueue, dropped late reply, undelivered drain residue).
unsafe fn release_value(value: SchedVal) {
    if value.tag == 2 && value.a != 0 {
        ac_text_runtime::ac_rt_own_free(value.a as *mut u8);
    }
}

/// Frozen status codes (negative = named failure the lane turns into a
/// language error / trap; never a silent success).
pub const E_HANDLE: i32 = -1;
/// A task that is stopped/closed refuses new deliveries (the AV/A2R text).
pub const E_CLOSED: i32 = -2;
pub const E_CAPACITY: i32 = -3;
pub const E_RESOURCE: i32 = -4;
pub const E_REPLY: i32 = -5;
pub const E_AWAIT_CONSUMED: i32 = -6;
pub const E_DRAIN: i32 = -7;
pub const E_VALUE: i32 = -8;
pub const E_TASK_ONLY: i32 = -9;
/// PLAN-1067 T-05: the driver closed without publishing the reply its
/// ask future is waiting for — a named terminal outcome, never a hang.
pub const E_REPLY_CLOSED: i32 = -10;

/// The named message of one failure code (byte-identical in the test
/// corpus assertions; `E_CLOSED` keeps the AV wording).
fn fail_message(code: i32) -> &'static [u8] {
    match code {
        E_HANDLE => b"sched: unknown task handle\n",
        E_CLOSED => b"sched: send on a closed task\n",
        E_CAPACITY => b"sched: task mailbox capacity must be at least 1\n",
        E_RESOURCE => b"sched: scheduler resource limit exceeded\n",
        E_REPLY => b"sched: reply is only legal while handling an ask message\n",
        E_AWAIT_CONSUMED => b"sched: await on an already-consumed future\n",
        E_DRAIN => b"sched: await cannot complete during the orderly drain\n",
        E_VALUE => b"sched: unsupported scheduler message value\n",
        E_TASK_ONLY => b"sched: scheduler operation outside a task driver\n",
        E_REPLY_CLOSED => b"sched: task closed without replying\n",
        _ => b"sched: scheduler runtime failure\n",
    }
}

// ---------------------------------------------------------------------------
// registry
// ---------------------------------------------------------------------------

const MAX_TASKS: usize = 256;
const MAX_PORTS: usize = 1024;
const MAX_GO: usize = 256;

#[repr(C)]
struct Mail {
    val: SchedVal,
    port: i32,
}

#[repr(C)]
struct Task {
    cap: u32,
    head: u32,
    len: u32,
    /// 1 while the driver thread is alive.
    running: i32,
    stopped: i32,
    closed: i32,
    /// Set by recv on a REAL delivery; masks `stopping()` for exactly one
    /// check (the a2r handoff order: the message dispatches first).
    recv_real: i32,
    /// The reply port of the message most recently received by this driver.
    reply_port: i32,
    /// PLAN-1067 review R-1067-1: the drain joined this chain (one join per
    /// chain; the drain loop re-snapshots until every chain carries it).
    joined: i32,
    /// PLAN-1067 review2 N-1067-1: the drain already delivered this chain its
    /// stop signal. Set in the SAME cycle that joins it, so a chain created
    /// while the drain is running is never joined while still parked (the old
    /// `thread.is_null()` guard was never true for a live task).
    stopped_marked: i32,
    queue: *mut Mail,
    thread: *mut c_void,
    lock: SrwLock,
    cv_not_empty: CondVar,
    cv_not_full: CondVar,
}

#[repr(C)]
struct Port {
    /// 0 pending, 1 published, 2 consumed, 3 closed-without-reply.
    state: u32,
    /// The drain already retired this never-published future (keeps the
    /// re-snapshot loop monotone).
    closed_marked: i32,
    val: SchedVal,
    lock: SrwLock,
    cv: CondVar,
}

#[repr(C)]
struct ThreadArg {
    task: *mut Task,
    thunk: i64,
    args: *mut SchedVal,
    argc: i32,
}

static mut REG_LOCK: SrwLock = SrwLock { ptr: 0 };
static mut TASKS: [*mut Task; MAX_TASKS] = [null_mut(); MAX_TASKS];
static mut TASK_COUNT: u32 = 0;
static mut PORTS: [*mut Port; MAX_PORTS] = [null_mut(); MAX_PORTS];
static mut PORT_COUNT: u32 = 0;
static mut GO_HANDLES: [*mut c_void; MAX_GO] = [null_mut(); MAX_GO];
/// PLAN-1067 review R-1067-1: which `go` slots the drain already joined.
static mut GO_JOINED: [bool; MAX_GO] = [false; MAX_GO];
static mut GO_COUNT: u32 = 0;
/// Heap blocks currently owned by the runtime (tasks, queues, ports, thread
/// args, arg copies). Zero after an orderly drain; anything else is a leak.
static LIVE_ALLOCS: AtomicI32 = AtomicI32::new(0);
static DRAINING: AtomicI32 = AtomicI32::new(0);
static TLS_INDEX: AtomicU32 = AtomicU32::new(u32::MAX);

unsafe fn alloc(bytes: usize) -> *mut u8 {
    if bytes == 0 {
        return null_mut();
    }
    let p = HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, bytes) as *mut u8;
    if !p.is_null() {
        LIVE_ALLOCS.fetch_add(1, Ordering::SeqCst);
    }
    p
}

unsafe fn free(ptr: *mut u8) {
    if !ptr.is_null() {
        HeapFree(GetProcessHeap(), 0, ptr as *mut c_void);
        LIVE_ALLOCS.fetch_sub(1, Ordering::SeqCst);
    }
}

unsafe fn reg_lock() {
    AcquireSRWLockExclusive(addr_of_mut!(REG_LOCK));
}

unsafe fn reg_unlock() {
    ReleaseSRWLockExclusive(addr_of_mut!(REG_LOCK));
}

unsafe fn tls_index() -> u32 {
    let current = TLS_INDEX.load(Ordering::SeqCst);
    if current != u32::MAX {
        return current;
    }
    let allocated = TlsAlloc();
    match TLS_INDEX.compare_exchange(u32::MAX, allocated, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => allocated,
        Err(winner) => winner,
    }
}

unsafe fn set_current_task(id: i32) {
    let index = tls_index();
    if index != u32::MAX {
        TlsSetValue(index, (id as isize) as *mut c_void);
    }
}

unsafe fn current_task() -> *mut Task {
    let index = TLS_INDEX.load(Ordering::SeqCst);
    if index == u32::MAX {
        return null_mut();
    }
    let raw = TlsGetValue(index) as isize;
    if raw <= 0 {
        return null_mut();
    }
    let slot = (raw - 1) as usize;
    let tasks = &*addr_of_mut!(TASKS);
    if slot < MAX_TASKS {
        tasks[slot]
    } else {
        null_mut()
    }
}

unsafe fn task_of(handle: i32) -> *mut Task {
    if handle <= 0 {
        return null_mut();
    }
    let slot = (handle - 1) as usize;
    if slot >= MAX_TASKS {
        return null_mut();
    }
    let tasks = &*addr_of_mut!(TASKS);
    tasks[slot]
}

unsafe fn port_of(id: i32) -> *mut Port {
    if id <= 0 {
        return null_mut();
    }
    let slot = (id - 1) as usize;
    if slot >= MAX_PORTS {
        return null_mut();
    }
    let ports = &*addr_of_mut!(PORTS);
    ports[slot]
}

unsafe fn wake_all(cv: *mut CondVar) {
    WakeAllConditionVariable(cv);
}

unsafe fn wake_one(cv: *mut CondVar) {
    WakeConditionVariable(cv);
}

/// Copy + materialize one initializer list into a runtime-owned `SchedVal`
/// array (owned text is copied into the owned-text allocator). `None` is the
/// named value/resource rejection; every partially materialized value is
/// released before returning.
unsafe fn materialize_args(argc: i32, args: *const SchedVal) -> Option<*mut SchedVal> {
    if argc < 0 || (argc > 0 && args.is_null()) {
        return None;
    }
    let bytes = (argc as usize) * core::mem::size_of::<SchedVal>();
    if bytes == 0 {
        return Some(null_mut());
    }
    let copied = alloc(bytes) as *mut SchedVal;
    if copied.is_null() {
        return None;
    }
    for i in 0..argc as usize {
        match materialize(args.add(i)) {
            Some(value) => core::ptr::write_volatile(copied.add(i), value),
            None => {
                for j in 0..i {
                    release_value(core::ptr::read_volatile(copied.add(j)));
                }
                free(copied as *mut u8);
                return None;
            }
        }
    }
    Some(copied)
}
/// Start one task chain: register the mailbox + handle, then run the driver
/// on a real OS thread. `handle` is 1-based (0 is the "no handle" sentinel).
unsafe fn start_task(capacity: i32, thunk: i64, argc: i32, args: *const SchedVal) -> i32 {
    // PLAN-1067 review R-1067-3: capacity 0 used to park every sender
    // forever (the `0 < 0` comparison can never free space). One mailbox slot
    // is the minimum the frozen "bounded mailbox" contract can offer.
    if capacity < 1 {
        return E_CAPACITY;
    }
    if argc < 0 || (argc > 0 && args.is_null()) {
        return E_VALUE;
    }
    if thunk == 0 {
        return E_RESOURCE;
    }
    let copied = match materialize_args(argc, args) {
        Some(copied) => copied,
        None => return E_VALUE,
    };
    let mail_bytes = (capacity as usize) * core::mem::size_of::<Mail>();
    let queue = alloc(mail_bytes) as *mut Mail;
    if capacity > 0 && queue.is_null() {
        free(copied as *mut u8);
        return E_RESOURCE;
    }
    let task = alloc(core::mem::size_of::<Task>()) as *mut Task;
    if task.is_null() {
        free(copied as *mut u8);
        free(queue as *mut u8);
        return E_RESOURCE;
    }
    (*task).cap = capacity as u32;
    (*task).queue = queue;
    (*task).running = 1;
    let ctx = alloc(core::mem::size_of::<ThreadArg>()) as *mut ThreadArg;
    if ctx.is_null() {
        free(task as *mut u8);
        free(queue as *mut u8);
        free(copied as *mut u8);
        return E_RESOURCE;
    }
    (*ctx).task = task;
    (*ctx).thunk = thunk;
    (*ctx).args = copied;
    (*ctx).argc = argc;

    reg_lock();
    let tasks = &mut *addr_of_mut!(TASKS);
    let mut slot = usize::MAX;
    for i in 0..MAX_TASKS {
        if tasks[i].is_null() {
            slot = i;
            break;
        }
    }
    if slot == usize::MAX {
        reg_unlock();
        free(ctx as *mut u8);
        free(task as *mut u8);
        free(queue as *mut u8);
        release_args(argc, copied);
        return E_RESOURCE;
    }
    // PLAN-1067 review R-1067-1: the task record AND its thread handle are
    // published while the registry lock is still held. `mn_sched_drain`
    // snapshots the same table under that lock, so a chain can never be
    // registered-but-unjoined (which used to leak the handle and report a
    // spurious drain residue / exit 72).
    tasks[slot] = task;
    let mut thread_id: u32 = 0;
    let handle = CreateThread(
        null_mut(),
        0,
        thread_main,
        ctx as *mut c_void,
        0,
        &mut thread_id,
    );
    if handle.is_null() {
        tasks[slot] = null_mut();
        reg_unlock();
        free(ctx as *mut u8);
        free(task as *mut u8);
        free(queue as *mut u8);
        release_args(argc, copied);
        return E_RESOURCE;
    }
    (*task).thread = handle;
    TASK_COUNT += 1;
    reg_unlock();
    (slot as i32) + 1
}

/// Start a fire-and-forget chain (`go`): no mailbox, no handle; joined by
/// the exit drain like every other chain.
unsafe fn start_go(thunk: i64, argc: i32, args: *const SchedVal) -> i32 {
    if argc < 0 || (argc > 0 && args.is_null()) || thunk == 0 {
        return E_VALUE;
    }
    let copied = match materialize_args(argc, args) {
        Some(copied) => copied,
        None => return E_VALUE,
    };
    let ctx = alloc(core::mem::size_of::<ThreadArg>()) as *mut ThreadArg;
    if ctx.is_null() {
        free(copied as *mut u8);
        return E_RESOURCE;
    }
    (*ctx).task = null_mut();
    (*ctx).thunk = thunk;
    (*ctx).args = copied;
    (*ctx).argc = argc;
    // PLAN-1067 review R-1067-1: same single-lock publication as `start_task`.
    // A late `go` (issued by a task handler just as the program exits) is
    // either registered before the drain snapshots the table — and therefore
    // joined — or refused with the named draining error. It can never be
    // created outside the drain's view.
    reg_lock();
    let gos = &mut *addr_of_mut!(GO_HANDLES);
    let mut slot = usize::MAX;
    for i in 0..MAX_GO {
        if gos[i].is_null() {
            slot = i;
            break;
        }
    }
    if slot == usize::MAX {
        reg_unlock();
        free(ctx as *mut u8);
        release_args(argc, copied);
        return E_RESOURCE;
    }
    let mut thread_id: u32 = 0;
    let handle = CreateThread(
        null_mut(),
        0,
        thread_main,
        ctx as *mut c_void,
        0,
        &mut thread_id,
    );
    if handle.is_null() {
        reg_unlock();
        free(ctx as *mut u8);
        release_args(argc, copied);
        return E_RESOURCE;
    }
    gos[slot] = handle;
    GO_COUNT += 1;
    reg_unlock();
    0
}

extern "system" fn thread_main(ctx: *mut c_void) -> u32 {
    unsafe {
        let arg = &*(ctx as *mut ThreadArg);
        if arg.task.is_null() {
            set_current_task(0);
        } else {
            let tasks = &*addr_of_mut!(TASKS);
            let mut id = 0i32;
            for i in 0..MAX_TASKS {
                if tasks[i] == arg.task {
                    id = (i as i32) + 1;
                    break;
                }
            }
            set_current_task(id);
        }
        let thunk: extern "system" fn(*mut SchedVal) -> i32 = core::mem::transmute(arg.thunk);
        let _ = thunk(arg.args);
        if !arg.task.is_null() {
            let task = arg.task;
            close_latched_reply(task);
            // Ask messages this driver never received can never be answered
            // either: their futures close now (otherwise the waiter parks
            // forever), and the materialized values are released here.
            AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
            while (*task).len > 0 {
                let mail = pop_mail(task);
                release_value(mail.val);
                if mail.port > 0 {
                    close_port_without_reply(mail.port);
                }
            }
            (*task).closed = 1;
            (*task).stopped = 1;
            (*task).running = 0;
            ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
            wake_all(addr_of_mut!((*task).cv_not_empty));
            wake_all(addr_of_mut!((*task).cv_not_full));
        }
        free(arg.args as *mut u8);
        free(ctx as *mut u8);
        set_current_task(0);
        0
    }
}

/// Allocate one reply port (registry lock held by the caller).
unsafe fn alloc_port() -> i32 {
    reg_lock();
    let ports = &mut *addr_of_mut!(PORTS);
    let mut slot = usize::MAX;
    for i in 0..MAX_PORTS {
        if ports[i].is_null() {
            slot = i;
            break;
        }
    }
    if slot == usize::MAX {
        reg_unlock();
        return E_RESOURCE;
    }
    let port = alloc(core::mem::size_of::<Port>()) as *mut Port;
    if port.is_null() {
        reg_unlock();
        return E_RESOURCE;
    }
    ports[slot] = port;
    PORT_COUNT += 1;
    reg_unlock();
    (slot as i32) + 1
}

/// PLAN-1067 T-05: a driver finishing without answering the ask it latched
/// closes that future (terminal state 3). The waiter then reports the named
/// `E_REPLY_CLOSED` error instead of parking until the process drains.
/// Close one future that can no longer be published (the producing driver is
/// gone). Terminal state 3 makes the waiter report the named error.
unsafe fn close_port_without_reply(port_id: i32) {
    let port = port_of(port_id);
    if port.is_null() {
        return;
    }
    AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
    if (*port).state == 0 {
        (*port).state = 3;
    }
    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
    wake_all(addr_of_mut!((*port).cv));
}
unsafe fn close_latched_reply(task: *mut Task) {
    let port_id = (*task).reply_port;
    if port_id <= 0 {
        return;
    }
    let port = port_of(port_id);
    if port.is_null() {
        return;
    }
    AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
    if (*port).state == 0 {
        (*port).state = 3;
    }
    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
    wake_all(addr_of_mut!((*port).cv));
}
unsafe fn release_port(id: i32) {
    let port = port_of(id);
    if port.is_null() {
        return;
    }
    AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
    // A port that never published stays consumed so a pending await fails
    // with the named "closed" class instead of hanging.
    (*port).state = 2;
    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
    wake_all(addr_of_mut!((*port).cv));
}

unsafe fn push_mail(task: *mut Task, mail: Mail) {
    let head = (*task).head as usize;
    let len = (*task).len as usize;
    let cap = (*task).cap as usize;
    let slot = (head + len) % cap;
    core::ptr::write_volatile((*task).queue.add(slot), mail);
    (*task).len += 1;
}

unsafe fn pop_mail(task: *mut Task) -> Mail {
    let head = (*task).head as usize;
    let cap = (*task).cap as usize;
    let mail = core::ptr::read_volatile((*task).queue.add(head));
    (*task).head = ((head + 1) % cap) as u32;
    (*task).len -= 1;
    mail
}

// ---------------------------------------------------------------------------
// exported ABI
// ---------------------------------------------------------------------------

/// Spawn one task chain: `cap` mailbox slots, driver `thunk`, `argc`
/// initializer values. Returns the 1-based handle or a negative status.
#[no_mangle]
pub extern "system" fn mn_sched_spawn(
    cap: i32,
    thunk: i64,
    argc: i32,
    args: *const SchedVal,
) -> i32 {
    unsafe { start_task(cap, thunk, argc, args) }
}

/// Fire-and-forget spawn of a plain function chain.
#[no_mangle]
pub extern "system" fn mn_sched_go(thunk: i64, argc: i32, args: *const SchedVal) -> i32 {
    unsafe { start_go(thunk, argc, args) }
}

/// Deliver one message (parks the sender while the mailbox is full).
#[no_mangle]
pub extern "system" fn mn_sched_send(handle: i32, val: *const SchedVal) -> i32 {
    unsafe {
        if val.is_null() {
            return E_VALUE;
        }
        let task = task_of(handle);
        if task.is_null() {
            return E_HANDLE;
        }
        let materialized = match materialize(val) {
            Some(value) => value,
            None => return E_VALUE,
        };
        let mail = Mail {
            val: materialized,
            port: 0,
        };
        AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
        loop {
            if (*task).closed != 0 || (*task).stopped != 0 {
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                release_value(materialized);
                return E_CLOSED;
            }
            if (*task).len < (*task).cap {
                push_mail(task, mail);
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                wake_one(addr_of_mut!((*task).cv_not_empty));
                return 0;
            }
            // Bounded backpressure: the sender parks until space frees.
            SleepConditionVariableSRW(
                addr_of_mut!((*task).cv_not_full),
                addr_of_mut!((*task).lock),
                INFINITE,
                0,
            );
        }
    }
}

/// Deliver one message and open its 1-based reply port (the future id).
#[no_mangle]
pub extern "system" fn mn_sched_ask(handle: i32, val: *const SchedVal) -> i32 {
    unsafe {
        if val.is_null() {
            return E_VALUE;
        }
        let task = task_of(handle);
        if task.is_null() {
            return E_HANDLE;
        }
        let materialized = match materialize(val) {
            Some(value) => value,
            None => return E_VALUE,
        };
        let port = alloc_port();
        if port < 0 {
            release_value(materialized);
            return port;
        }
        let mail = Mail {
            val: materialized,
            port,
        };
        AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
        loop {
            if (*task).closed != 0 || (*task).stopped != 0 {
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                release_port(port);
                release_value(materialized);
                return E_CLOSED;
            }
            if (*task).len < (*task).cap {
                push_mail(task, mail);
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                wake_one(addr_of_mut!((*task).cv_not_empty));
                return port;
            }
            SleepConditionVariableSRW(
                addr_of_mut!((*task).cv_not_full),
                addr_of_mut!((*task).lock),
                INFINITE,
                0,
            );
        }
    }
}

/// Publish the reply for the current message's ask port. A second reply (or
/// a reply after the consumer took the value) is dropped: the terminal state
/// commits exactly once.
#[no_mangle]
pub extern "system" fn mn_sched_reply(val: *const SchedVal) -> i32 {
    unsafe {
        if val.is_null() {
            return E_VALUE;
        }
        let task = current_task();
        if task.is_null() {
            return E_REPLY;
        }
        let port_id = (*task).reply_port;
        if port_id <= 0 {
            return E_REPLY;
        }
        let port = port_of(port_id);
        if port.is_null() {
            return E_REPLY;
        }
        let materialized = match materialize(val) {
            Some(value) => value,
            None => return E_VALUE,
        };
        let mut published = false;
        AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
        if (*port).state == 0 {
            (*port).val = materialized;
            (*port).state = 1;
            published = true;
        }
        ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
        if !published {
            // Single terminal commit: a late/duplicate reply is dropped (and
            // its materialized buffer released), never resurrecting the port.
            release_value(materialized);
        }
        wake_all(addr_of_mut!((*port).cv));
        0
    }
}

/// Park until the ask future is published; the value moves to `out`.
#[no_mangle]
pub extern "system" fn mn_sched_await(port_id: i32, out: *mut SchedVal) -> i32 {
    unsafe {
        if out.is_null() {
            return E_VALUE;
        }
        let port = port_of(port_id);
        if port.is_null() {
            return E_HANDLE;
        }
        AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
        loop {
            match (*port).state {
                1 => {
                    let value = (*port).val;
                    (*port).state = 2;
                    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
                    core::ptr::write_volatile(out, value);
                    return 0;
                }
                2 => {
                    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
                    return E_AWAIT_CONSUMED;
                }
                // The producer closed without publishing: terminate the
                // wait with a named error instead of parking forever.
                3 => {
                    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
                    return E_REPLY_CLOSED;
                }
                _ => {
                    if DRAINING.load(Ordering::SeqCst) != 0 {
                        ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
                        return E_DRAIN;
                    }
                    SleepConditionVariableSRW(
                        addr_of_mut!((*port).cv),
                        addr_of_mut!((*port).lock),
                        INFINITE,
                        0,
                    );
                }
            }
        }
    }
}

/// Close an ask reply port whose handler exited an arm or stopped without
/// publishing a reply, so any awaiting caller unblocks with `E_REPLY_CLOSED`.
unsafe fn close_unreplied_port(port_id: i32) {
    if port_id <= 0 {
        return;
    }
    let port = port_of(port_id);
    if port.is_null() {
        return;
    }
    AcquireSRWLockExclusive(addr_of_mut!((*port).lock));
    if (*port).state == 0 {
        (*port).state = 3;
    }
    ReleaseSRWLockExclusive(addr_of_mut!((*port).lock));
    wake_all(addr_of_mut!((*port).cv));
}

/// Receive the next message of the current task. Status 0 = real delivery
/// (the reply port is latched), 1 = closed/stop handoff (the destination
/// gets the zero value and the driver's stopping() check leaves the loop).
#[no_mangle]
pub extern "system" fn mn_sched_recv(out: *mut SchedVal) -> i32 {
    unsafe {
        if out.is_null() {
            return E_VALUE;
        }
        let task = current_task();
        if task.is_null() {
            return E_TASK_ONLY;
        }
        let prev_port = (*task).reply_port;
        if prev_port > 0 {
            (*task).reply_port = 0;
            close_unreplied_port(prev_port);
        }
        AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
        loop {
            if (*task).len > 0 {
                let mail = pop_mail(task);
                (*task).reply_port = mail.port;
                (*task).recv_real = 1;
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                core::ptr::write_volatile(out, mail.val);
                wake_one(addr_of_mut!((*task).cv_not_full));
                return 0;
            }
            if (*task).stopped != 0 || (*task).closed != 0 {
                (*task).reply_port = 0;
                (*task).recv_real = 0;
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                core::ptr::write_volatile(out, SchedVal::zero());
                return 1;
            }
            SleepConditionVariableSRW(
                addr_of_mut!((*task).cv_not_empty),
                addr_of_mut!((*task).lock),
                INFINITE,
                0,
            );
        }
    }
}

/// The reply port of the most recently received message (0 = send mode).
#[no_mangle]
pub extern "system" fn mn_sched_port() -> i32 {
    unsafe {
        let task = current_task();
        if task.is_null() {
            0
        } else {
            (*task).reply_port
        }
    }
}

/// Whether the current task is stopping (stopped AND no message was just
/// delivered — a real delivery masks this for exactly one check).
#[no_mangle]
pub extern "system" fn mn_sched_stopping() -> i32 {
    unsafe {
        let task = current_task();
        if task.is_null() {
            return 0;
        }
        if (*task).recv_real != 0 {
            (*task).recv_real = 0;
            return 0;
        }
        let prev_port = (*task).reply_port;
        if prev_port > 0 {
            (*task).reply_port = 0;
            close_unreplied_port(prev_port);
        }
        if (*task).stopped == 0 && (*task).closed == 0 {
            return 0;
        }
        // The closing handoff reports stopping only on an EMPTY mailbox:
        // buffered messages deliver first (a stop request never discards
        // queued deliveries). No send can enqueue after the stop is set, so
        // an empty mailbox here is final.
        AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
        let pending = (*task).len > 0;
        ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
        if pending {
            0
        } else {
            1
        }
    }
}

/// Request an orderly stop of one task (buffered messages still deliver).
#[no_mangle]
pub extern "system" fn mn_sched_stop(handle: i32) -> i32 {
    unsafe {
        let task = task_of(handle);
        if task.is_null() {
            return E_HANDLE;
        }
        AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
        (*task).stopped = 1;
        ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
        wake_all(addr_of_mut!((*task).cv_not_empty));
        wake_all(addr_of_mut!((*task).cv_not_full));
        0
    }
}

/// Sleep `ms` in cooperative slices: the orderly drain completes sleeps
/// immediately (the AV drain rule), so an exiting program never waits for a
/// timer that can no longer be observed.
#[no_mangle]
pub extern "system" fn mn_sched_sleep(ms: i32) -> i32 {
    unsafe {
        let mut remaining = if ms < 0 { 0 } else { ms };
        let task = current_task();
        loop {
            if DRAINING.load(Ordering::SeqCst) != 0 {
                return 0;
            }
            if !task.is_null() && ((*task).stopped != 0 || (*task).closed != 0) {
                return 0;
            }
            if remaining <= 0 {
                return 0;
            }
            let chunk = if remaining > 10 { 10 } else { remaining };
            Sleep(chunk as u32);
            remaining -= chunk;
        }
    }
}

/// The orderly exit drain: stop every task chain (buffered messages still
/// deliver), run the stop hooks, join every thread, release every block and
/// report the residue (0 = no leak; the lane wrapper turns a non-zero
/// residue into the named `sched.leak` exit, never a silent success).
#[no_mangle]
pub extern "system" fn mn_sched_drain() -> i32 {
    unsafe {
        // PLAN-1067 review R-1067-1: the drain must not SNAPSHOT the chain
        // tables and hope nothing appears later. A stop hook, or a handler
        // whose buffered message is still being delivered, may legally start
        // another `go`/task chain while the drain is running (the frozen
        // semantics: buffered messages deliver first, the stop hooks then
        // run). The drain therefore stops and joins in a loop, re-snapshotting
        // under the registry lock each cycle until no unjoined chain remains.
        // Registration and thread creation happen under that same lock, so a
        // chain can never be created outside this loop's view.
        DRAINING.store(1, Ordering::SeqCst);

        let mut go_slot = 0usize;
        let task_slot = 0usize;
        let mut cycles: u32 = 0;
        let mut unjoined_residue: i32 = 0;
        loop {
            cycles += 1;
            if cycles > 100_000 {
                // A program that keeps starting chains forever cannot be
                // closed; report it instead of spinning (the wrapper turns a
                // non-zero residue into the named leak exit).
                unjoined_residue = 1;
                break;
            }
            let mut handle: *mut c_void = null_mut();
            let mut task_record: *mut Task = null_mut();
            let mut port_to_close: *mut Port = null_mut();
            reg_lock();
            let tasks = &*addr_of_mut!(TASKS);
            // PLAN-1067 review2 N-1067-1: EVERY task record present in this
            // cycle is stopped BEFORE it can be joined — including a task that
            // a chain started while the drain was already running. The mark is
            // per record, so each chain is stopped exactly once and no chain is
            // ever joined while still parked in recv (that omission hung the PE
            // until the host run budget killed it).
            let mut sweep = 0usize;
            while sweep < MAX_TASKS {
                let task = tasks[sweep];
                sweep += 1;
                if task.is_null() || (*task).stopped_marked != 0 {
                    continue;
                }
                (*task).stopped_marked = 1;
                AcquireSRWLockExclusive(addr_of_mut!((*task).lock));
                (*task).stopped = 1;
                ReleaseSRWLockExclusive(addr_of_mut!((*task).lock));
                wake_all(addr_of_mut!((*task).cv_not_empty));
                wake_all(addr_of_mut!((*task).cv_not_full));
            }
            let _ = task_slot;
            // Take ONE handle to join this cycle (task chains first).
            let mut i = 0usize;
            while i < MAX_TASKS {
                let task = tasks[i];
                if !task.is_null() && (*task).joined == 0 {
                    (*task).joined = 1;
                    handle = (*task).thread;
                    task_record = task;
                    break;
                }
                i += 1;
            }
            if handle.is_null() {
                let gos = &mut *addr_of_mut!(GO_HANDLES);
                while go_slot < MAX_GO {
                    let slot = go_slot;
                    go_slot += 1;
                    let g = gos[slot];
                    if !g.is_null() && !((&*addr_of_mut!(GO_JOINED))[slot]) {
                        (&mut *addr_of_mut!(GO_JOINED))[slot] = true;
                        handle = g;
                        break;
                    }
                }
            }
            if handle.is_null() {
                // Also retire any still-pending future so a waiter cannot park.
                let ports = &*addr_of_mut!(PORTS);
                let mut p = 0usize;
                while p < MAX_PORTS {
                    let port = ports[p];
                    if !port.is_null() && (*port).state == 0 && (*port).closed_marked == 0 {
                        (*port).closed_marked = 1;
                        port_to_close = port;
                        break;
                    }
                    p += 1;
                }
            }
            reg_unlock();

            if !port_to_close.is_null() {
                AcquireSRWLockExclusive(addr_of_mut!((*port_to_close).lock));
                if (*port_to_close).state == 0 {
                    (*port_to_close).state = 3;
                }
                ReleaseSRWLockExclusive(addr_of_mut!((*port_to_close).lock));
                wake_all(addr_of_mut!((*port_to_close).cv));
                continue;
            }
            if handle.is_null() {
                let _ = task_record;
                break;
            }
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
            if !task_record.is_null() {
                (*task_record).thread = null_mut();
            }
        }

        // Release whatever the orderly stop left undelivered (messages whose
        // driver already left, published-but-never-awaited replies) and the
        // registry records themselves.
        reg_lock();
        let tasks = &*addr_of_mut!(TASKS);
        let ports = &*addr_of_mut!(PORTS);
        for i in 0..MAX_TASKS {
            let task = tasks[i];
            if task.is_null() {
                continue;
            }
            while (*task).len > 0 {
                let mail = pop_mail(task);
                release_value(mail.val);
            }
            free((*task).queue as *mut u8);
            free(task as *mut u8);
            (&mut *addr_of_mut!(TASKS))[i] = null_mut();
        }
        for i in 0..MAX_PORTS {
            let port = ports[i];
            if port.is_null() {
                continue;
            }
            if (*port).state == 1 {
                release_value((*port).val);
            }
            free(port as *mut u8);
            (&mut *addr_of_mut!(PORTS))[i] = null_mut();
        }
        for i in 0..MAX_GO {
            (&mut *addr_of_mut!(GO_HANDLES))[i] = null_mut();
            (&mut *addr_of_mut!(GO_JOINED))[i] = false;
        }
        TASK_COUNT = 0;
        PORT_COUNT = 0;
        GO_COUNT = 0;
        reg_unlock();

        // Audit: every block this runtime owned is released, and the embedded
        // owned-text allocator balances too. A residue is reported (never
        // swallowed) by the lane wrapper as the named leak exit.
        let mut residue = LIVE_ALLOCS.load(Ordering::SeqCst);
        if ac_text_runtime::ac_rt_owned_audit() != 0 {
            residue += 1;
        }
        residue + unjoined_residue
    }
}
unsafe fn write_diagnostic(handle: isize, message: &[u8]) {
    let mut written = 0;
    WriteFile(
        handle,
        message.as_ptr(),
        message.len() as u32,
        &mut written,
        null_mut(),
    );
}

/// The scheduler's trap transport (the frozen PLAN-1067 lane: exit 70, NO
/// language-error trailer). Its legacy stderr stays
/// byte-identical when the caller has no source position.
#[no_mangle]
pub extern "system" fn mn_sched_fail(code: i32) -> ! {
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle != 0 && handle != -1 {
            write_diagnostic(handle, fail_message(code));
        }
        ExitProcess(EXIT_TRAP);
    }
}

#[no_mangle]
pub extern "system" fn mn_sched_fail_span(code: i32, function: u32, start: u32, end: u32) -> ! {
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle != 0 && handle != -1 {
            write_diagnostic(handle, fail_message(code));
            write_diagnostic(handle, b"sched: source function ");
            write_number(handle, function);
            write_diagnostic(handle, b" bytes ");
            write_number(handle, start);
            write_diagnostic(handle, b"..");
            write_number(handle, end);
            write_diagnostic(handle, b"\n");
        }
        ExitProcess(EXIT_TRAP);
    }
}

/// PLAN-1170 (T-03 review): `mn_sched_fail`'s transport on the
/// ordinary-language scheduler route — the same stderr, then the trailer
/// line, the language-error exit (73). Additive: the PLAN-1067 lane keeps
/// `mn_sched_fail` / 70 WITHOUT the trailer.
#[no_mangle]
pub extern "system" fn mn_sched_lang_fail(code: i32) -> ! {
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle != 0 && handle != -1 {
            write_diagnostic(handle, fail_message(code));
            write_lang_error_trailer(handle);
        }
        ExitProcess(EXIT_LANG_ERROR);
    }
}

/// PLAN-1170 (T-03 review): `mn_sched_fail_span`'s transport on the
/// ordinary-language scheduler route (same stderr, then the trailer line,
/// exit 73). Additive.
#[no_mangle]
pub extern "system" fn mn_sched_lang_fail_span(
    code: i32,
    function: u32,
    start: u32,
    end: u32,
) -> ! {
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle != 0 && handle != -1 {
            write_diagnostic(handle, fail_message(code));
            write_diagnostic(handle, b"sched: source function ");
            write_number(handle, function);
            write_diagnostic(handle, b" bytes ");
            write_number(handle, start);
            write_diagnostic(handle, b"..");
            write_number(handle, end);
            write_diagnostic(handle, b"\n");
            write_lang_error_trailer(handle);
        }
        ExitProcess(EXIT_LANG_ERROR);
    }
}

unsafe fn write_number(handle: isize, mut value: u32) {
    let mut digits = [0u8; 10];
    let mut begin = digits.len();
    loop {
        begin -= 1;
        digits
            .as_mut_ptr()
            .add(begin)
            .write(b'0' + (value % 10) as u8);
        value /= 10;
        if value == 0 {
            break;
        }
    }
    write_diagnostic(
        handle,
        core::slice::from_raw_parts(digits.as_ptr().add(begin), digits.len() - begin),
    );
}

// ---------------------------------------------------------------------------
// PLAN-1170 T-03 (D-1170-04): the thread-local language-error record
// ---------------------------------------------------------------------------
// A language-error program on the scheduler route propagates a failure through
// the same 24-byte record `{flag, pad, ptr, len, pad}` as the static lanes,
// but tasks run on OS threads: a static record would cross talks between the
// main thread and task drivers. Every thread takes one record from a fixed
// pool on first use (bound to the thread through the runtime's second TLS
// index); a thread beyond the pool shares record 0. Both helpers are additive
// and import nothing new.

/// The record layout the generated code and the emitted shim agree on.
#[repr(C)]
#[derive(Clone, Copy)]
struct LangErrRecord {
    flag: i32,
    _pad: i32,
    ptr: *mut u8,
    len: i32,
    _pad2: i32,
}
const LANG_ERR_EMPTY: LangErrRecord = LangErrRecord {
    flag: 0,
    _pad: 0,
    ptr: null_mut(),
    len: 0,
    _pad2: 0,
};
/// One record per thread of the longest-lived scheduler run (every task and
/// `go` chain owns at most one thread at a time; 4x the task table).
const LANG_ERR_SLOTS: usize = 1024;
static mut LANG_ERR: [LangErrRecord; LANG_ERR_SLOTS] = [LANG_ERR_EMPTY; LANG_ERR_SLOTS];
static LANG_ERR_TLS: AtomicU32 = AtomicU32::new(u32::MAX);
static LANG_ERR_TAKEN: AtomicU32 = AtomicU32::new(0);

/// `i64 mn_sched_lang_error()`: the calling thread's language-error record.
#[no_mangle]
pub extern "system" fn mn_sched_lang_error() -> *mut u8 {
    unsafe {
        let mut index = LANG_ERR_TLS.load(Ordering::SeqCst);
        if index == u32::MAX {
            let allocated = TlsAlloc();
            index = match LANG_ERR_TLS.compare_exchange(
                u32::MAX,
                allocated,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => allocated,
                Err(winner) => winner,
            };
        }
        if index == u32::MAX {
            // No TLS slot: the shared fallback record.
            return addr_of_mut!(LANG_ERR[0]) as *mut u8;
        }
        let mut raw = TlsGetValue(index) as isize;
        if raw == 0 {
            let taken = LANG_ERR_TAKEN.fetch_add(1, Ordering::SeqCst);
            // Slot 0 is the shared overflow record; 1.. are per thread.
            raw = if (taken as usize) < LANG_ERR_SLOTS - 1 {
                (taken + 1) as isize
            } else {
                -1
            };
            TlsSetValue(index, raw as *mut c_void);
        }
        let slot = if raw > 0 { raw as usize } else { 0 };
        addr_of_mut!(LANG_ERR[slot]) as *mut u8
    }
}

/// `void mn_sched_lang_report()`: an uncaught language error of the calling
/// thread's frame ends the process here with the scheduler's diagnostic
/// transport (`sched: <message>`, then the trailer line naming the nonce,
/// the language-error exit 73); a clear record returns.
#[no_mangle]
pub extern "system" fn mn_sched_lang_report() {
    unsafe {
        let record = mn_sched_lang_error() as *const LangErrRecord;
        if (*record).flag != 1 {
            return;
        }
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle != 0 && handle != -1 {
            write_diagnostic(handle, b"sched: ");
            if (*record).len > 0 {
                write_diagnostic(
                    handle,
                    core::slice::from_raw_parts((*record).ptr, (*record).len as usize),
                );
            }
            write_diagnostic(handle, b"\n");
            write_lang_error_trailer(handle);
        }
        ExitProcess(EXIT_LANG_ERROR);
    }
}
