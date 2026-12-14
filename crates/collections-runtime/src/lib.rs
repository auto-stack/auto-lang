//! PLAN-889 private native container primitives. No MIR/ABC, opcode dispatch,
//! source frontend, or AV executor lives here. Control flow and arithmetic
//! belong to generated machine code. All callers are verified generated code.
//! Text buffers use the delivered text shim; these nodes only retain owners.
#![no_std]
#![no_builtins]

// Embed the delivered text implementation and its single panic handler in
// this static library. Linking two independent no_std panic handlers conflicts.
extern crate ac_text_runtime;
mod arena;
mod json;
mod physical;
#[cfg(windows)]
mod sched;
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
mod pio_1147;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod pio_linux;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod pio_linux_net;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod pio_linux_sysx;
#[cfg(windows)]
mod pio_net;
#[cfg(windows)]
mod pio_sqlite;
#[cfg(windows)]
mod pio_sysx;

use core::ptr::{null_mut, read, write};
use core::sync::atomic::{AtomicU32, Ordering};

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(which: i32) -> isize;
    fn WriteFile(h: isize, p: *const u8, n: u32, done: *mut u32, over: *mut u8) -> i32;
    #[cfg(not(feature = "in-process"))]
    fn ExitProcess(code: u32) -> !;
    fn VirtualAlloc(address: *mut u8, bytes: usize, kind: u32, protect: u32) -> *mut u8;
    fn GetCurrentThreadId() -> u32;
    fn GetProcessHeap() -> isize;
    fn HeapAlloc(heap: isize, flags: u32, bytes: usize) -> *mut u8;
    fn TlsAlloc() -> u32;
    fn TlsGetValue(index: u32) -> *mut u8;
    fn TlsSetValue(index: u32, val: *mut u8) -> i32;
    fn AcquireSRWLockExclusive(lock: *mut usize);
    fn ReleaseSRWLockExclusive(lock: *mut usize);
    fn InitializeConditionVariable(cv: *mut usize);
    fn SleepConditionVariableSRW(cv: *mut usize, srw: *mut usize, dw_ms: u32, flags: u32) -> i32;
    fn WakeAllConditionVariable(cv: *mut usize);
    fn GetTickCount64() -> u64;
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) mod linux_os {
    use core::arch::asm;

    const SYS_READ: isize = 0;
    const SYS_WRITE: isize = 1;
    const SYS_CLOSE: isize = 3;
    const SYS_MMAP: isize = 9;
    const SYS_MPROTECT: isize = 10;
    const SYS_MUNMAP: isize = 11;
    const SYS_MADVISE: isize = 28;
    const SYS_EXIT_GROUP: isize = 231;
    const SYS_OPENAT: isize = 257;
    const AT_FDCWD: usize = (-100isize) as usize;

    #[inline(always)]
    pub(crate) fn is_errno(ret: isize) -> bool {
        (-4095..=-1).contains(&ret)
    }

    #[inline(always)]
    pub(crate) unsafe fn sc0(nr: isize) -> isize {
        let ret: isize;
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
        ret
    }

    #[inline(always)]
    pub(crate) unsafe fn sc1(nr: isize, a1: usize) -> isize {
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

    #[inline(always)]
    pub(crate) unsafe fn sc2(nr: isize, a1: usize, a2: usize) -> isize {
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

    #[inline(always)]
    pub(crate) unsafe fn sc3(nr: isize, a1: usize, a2: usize, a3: usize) -> isize {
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

    #[inline(always)]
    pub(crate) unsafe fn sc4(nr: isize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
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

    #[inline(always)]
    pub(crate) unsafe fn sc6(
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

    pub unsafe fn write_fd(fd: usize, buf: &[u8]) {
        let mut off = 0usize;
        while off < buf.len() {
            let n = sc3(SYS_WRITE, fd, buf.as_ptr().add(off) as usize, buf.len() - off);
            if n == -4 {
                continue;
            }
            if n <= 0 {
                break;
            }
            off += n as usize;
        }
    }

    #[cfg(not(feature = "in-process"))]
    pub unsafe fn exit_group(code: u32) -> ! {
        asm!(
            "syscall",
            in("rax") SYS_EXIT_GROUP,
            in("rdi") code as usize,
            options(noreturn),
        );
    }

    pub unsafe fn mmap(addr: usize, len: usize, prot: usize, flags: usize) -> isize {
        sc6(SYS_MMAP, addr, len, prot, flags, (-1isize) as usize, 0)
    }

    pub unsafe fn mprotect(addr: usize, len: usize, prot: usize) -> isize {
        sc3(SYS_MPROTECT, addr, len, prot)
    }

    pub unsafe fn munmap(addr: usize, len: usize) -> isize {
        sc2(SYS_MUNMAP, addr, len)
    }

    pub unsafe fn madvise(addr: usize, len: usize, advice: usize) -> isize {
        sc3(SYS_MADVISE, addr, len, advice)
    }

    pub unsafe fn read_proc_file(path_nul: &[u8], out: &mut [u8]) -> isize {
        let fd = sc4(SYS_OPENAT, AT_FDCWD, path_nul.as_ptr() as usize, 0, 0);
        if fd < 0 {
            return fd;
        }
        let n = sc3(SYS_READ, fd as usize, out.as_mut_ptr() as usize, out.len());
        let _ = sc1(SYS_CLOSE, fd as usize);
        n
    }
}

extern "system" {
    fn ac_rt_own_from_lit(p: *const u8, len: i32, out: *mut i32) -> *mut u8;
    fn ac_rt_own_clone(p: *const u8, len: i32, out: *mut i32) -> *mut u8;
    fn ac_rt_own_free(p: *mut u8);
    #[link_name = "ac_rt_epoch_poison"]
    fn ac_rt_epoch_poison();
    fn ac_rt_text_scalars(p: *const u8, len: i32) -> i32;
    fn ac_rt_char_at(p: *const u8, len: i32, idx: i32) -> i32;
    fn ac_rt_text_slice(
        p: *const u8,
        len: i32,
        start: i32,
        end: i32,
        out_len: *mut i32,
    ) -> *const u8;
    fn ac_rt_own_concat(
        a: *const u8,
        a_len: i32,
        b: *const u8,
        b_len: i32,
        out_len: *mut i32,
    ) -> *mut u8;
    fn ac_rt_own_from_char(ch: i32, out_len: *mut i32) -> *mut u8;
    fn ac_rt_char_from_codepoint(cp: i32) -> i32;
    fn ac_rt_summary();
}

pub const ABI: &str = "mn.collections.runtime/4";
pub const GUEST_CAP: usize = 8 << 20;
pub const MANAGED_CAP: usize = 32 << 20;
pub const LIST_CAP: usize = 65536;
pub const INDEX: i32 = -21;
pub const RESOURCE: i32 = -22;
pub const INVALID: i32 = -23;
pub const VARIANT: i32 = -24;
pub const INJECTED: i32 = -25;
pub const CANCELLED: i32 = -26;
/// PLAN-923: a place token's list/epoch/element-generation no longer matches
/// (structural change after mint, or the target element was replaced).
pub const STALE: i32 = -27;
/// PLAN-923: a frame slot holding a place token (Cell.bits = token address).
/// Distinct from owned(0/1) so the frame sweep can retire the token.
pub const PLACE_MARK: u64 = 2;
// PLAN-923 seam ids (t02-design.md §2). 0 = legacy global seam (all
// allocations share one counter); S1..S8 count and inject per seam.
pub const SEAM_GLOBAL: u32 = 0;
pub const SEAM_NODE: u32 = 1;
pub const SEAM_DATA: u32 = 2;
pub const SEAM_GROW: u32 = 3;
pub const SEAM_FRAME: u32 = 4;
pub const SEAM_CLONEWORK: u32 = 5;
pub const SEAM_TEXT: u32 = 6;
pub const SEAM_TEXTMETA: u32 = 7;
pub const SEAM_TOKEN: u32 = 8;
/// PLAN-924: the closure-environment node (header + capture-order fields in
/// one block). Field deep clones charge the SAME seams any deep clone
/// charges (S2 data / S5 clone-work / S6-S7 text); S9 is env storage only,
/// so the 923 seam counters are untouched by non-closure allocations.
pub const SEAM_ENVNODE: u32 = 9;
pub const SEAM_COUNT: usize = 10;
static mut INSTALLED: bool = false;
static mut WORK: u64 = 0;
static mut CANCEL_AFTER: u64 = u64::MAX;

unsafe extern "system" fn text_alloc(bytes: usize) -> *mut core::ffi::c_void {
    arena::allocate_uninit(bytes).cast()
}
unsafe extern "system" fn text_free(p: *mut core::ffi::c_void) -> i32 {
    arena::release(p.cast()) as i32
}
unsafe extern "system" fn poll(work: u64) -> i32 {
    WORK = WORK.saturating_add(work);
    if WORK > CANCEL_AFTER {
        CANCELLED
    } else {
        0
    }
}
#[inline(always)]
fn ensure_allocator() -> Result<(), i32> {
    physical::begin();
    if unsafe { INSTALLED } {
        return Ok(());
    }
    ensure_allocator_cold()
}

#[cold]
#[inline(never)]
fn ensure_allocator_cold() -> Result<(), i32> {
    unsafe {
        if !INSTALLED {
            if ac_text_runtime::ac_rt_install_allocator(
                Some(text_alloc),
                Some(text_free),
                Some(poll),
            ) != 0
            {
                return Err(INVALID);
            }
            INSTALLED = true;
        }
    }
    Ok(())
}
/// Deterministic private cancellation seam; cleanup itself never polls.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_cancel_after_work(work: u64) {
    WORK = 0;
    CANCEL_AFTER = work;
}
#[no_mangle]
pub extern "system" fn mn_coll_arena_limit(bytes: u64) -> i32 {
    if arena::tighten_limit(bytes as usize) {
        0
    } else {
        INVALID
    }
}
#[no_mangle]
pub extern "system" fn mn_coll_arena_committed() -> u64 {
    arena::committed() as u64
}

/// Fixed machine cell: native scalar bits or an owning/borrowed node address.
/// `owned` is a destructor right, not a language type tag or an instruction.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cell {
    pub bits: u64,
    pub owned: u64,
}
const EMPTY: Cell = Cell { bits: 0, owned: 0 };

/// The generated stack frame registers its real slot storage. Fatal cleanup
/// follows this chain including resource-bearing callers, without unwinding.
#[repr(C)]
pub struct Frame {
    prev: *mut Frame,
    cells: *mut Cell,
    count: usize,
    charge: usize,
    /// PLAN-919: activation identity (frame nesting events).
    seq: u64,
}

const TEXT: u32 = 1;
const RECORD: u32 = 2;
const LIST: u32 = 3;
const TAGGED: u32 = 4;
/// PLAN-924: a closure environment. `data` = `[Cell; len]` capture-order
/// fields; `type_fp[0]` = callee code pointer (bound into THIS linked image
/// by the CreateClosure emission's relocation — persisted artifacts never
/// store host addresses), `type_fp[1]` = signature hash, `type_fp[2]` =
/// nominal owner hash; `disc` = live call pins, `epoch` = accepted dispatch
/// count, `moved` = parked-for-free (last owner left while pinned).
const CLOSURE: u32 = 5;
const DYNAMIC: u32 = 6;
const DYN_TYPE: i32 = -30;
const OBJECT: u32 = 7;
/// PLAN-1307 (`FFI-2B`): opaque typed foreign handle with optional RAII deleter.
const FOREIGN_HANDLE: u32 = 8;
const OBJECT_MISSING: i32 = -31;
const OBJECT_CYCLE: i32 = -32;
const OBJECT_DUPLICATE: i32 = -33;
/// PLAN-1164: disambiguate runtime traps that share legacy numeric codes (-30/-31)
/// on the `ac/mir-native-language-v1` lane without altering `MN-COLL-TRAP code=N`.
const TRAP_KIND_NONE: u32 = 0;
const TRAP_KIND_DYN_TYPE: u32 = 1;
const TRAP_KIND_OBJECT_MISSING: u32 = 2;
#[repr(C)]
struct Node {
    type_fp: [u64; 4],
    type_bound: bool,
    prev: *mut Node,
    next: *mut Node,
    drop_next: *mut Node,
    refs: usize,
    kind: u32,
    disc: u32,
    moved: bool,
    len: usize,
    cap: usize,
    data: *mut u8,
    payload: Cell,
    bytes: usize,
    guest: usize,
    /// PLAN-919: creation-order owner identity (the LIFO order key).
    id: u64,
    /// PLAN-923: structural epoch — push/insert/remove bump it; every place
    /// minted against an older epoch is stale before any buffer access.
    epoch: u64,
    /// PLAN-923: per-element generation array (cap entries, allocated with
    /// the data buffer). An in-place set/PlaceSet bumps the target element.
    gens: *mut u64,
    /// PLAN-1357: a fixed-length array buffer. Sealed right after its
    /// construction; insert/remove refuse it for the rest of its life.
    fixed: bool,
}

/// PLAN-923: a minted place token lives in the arena registry (S8 seam).
/// It stores the list handle and the mint-time buffer/epoch/index/generation
/// snapshot; the buffer pointer is only dereferenced AFTER the registry
/// re-validation below (never a dangling frame/list/buffer pointer).
#[repr(C)]
struct PlaceToken {
    next: *mut PlaceToken,
    id: u64,
    list: *mut Node,
    data: *mut u8,
    epoch: u64,
    index: usize,
    elem_gen: u64,
}

struct State {
    head: *mut Node,
    frame: *mut Frame,
    managed: usize,
    guest: usize,
    peak: usize,
    nodes: usize,
    graph_cells: usize,
    allocs: u64,
    frees: u64,
    invalid: u64,
    attempts: u64,
    fail_nth: u64,
    budget: usize,
    guest_cap: usize,
    managed_cap: usize,
    /// PLAN-923: per-seam injection. `fail_seam` 0 keeps the legacy global
    /// counter; S1..S8 use their own counters so a fault in one seam never
    /// consumes another seam's attempts (t02-design.md §2).
    fail_seam: u32,
    seam_attempts: [u64; SEAM_COUNT],
    /// PLAN-919: the bounded per-owner observation channel (off by
    /// default — zero behavior change until `mn_coll_observe_enable`).
    observe: bool,
    events: u64,
    ev_capped: bool,
    next_node_id: u64,
    frame_seq: u64,
    /// PLAN-923: the place-token registry (arena-backed, S8 seam).
    place_head: *mut PlaceToken,
    next_place_id: u64,
    /// Open-addressed live-node bitmap indexed by arena offset (16-byte slots).
    node_bitmap: *mut u64,
    node_bitmap_committed: usize,
    node_bitmap_reserved: usize,
    node_count: usize,
    /// Pre-zeroed LIFO slab for hosted-mode frames.
    frame_slab: *mut u8,
    frame_slab_cap: usize,
    frame_slab_top: usize,
    /// LIFO pool of fixed-size `Node` headers in hosted mode.
    node_pool: [*mut Node; NODE_POOL_CAP],
    node_pool_len: usize,
    /// PLAN-1164: per-request language-lane nonce (0 outside language lane).
    lang_nonce: u64,
    /// PLAN-1164: last runtime trap kind for `-30`/`-31` disambiguation.
    last_trap_kind: u32,
}
const NODE_POOL_CAP: usize = 64;
static mut STATE: State = State {
    head: null_mut(),
    frame: null_mut(),
    managed: 0,
    guest: 0,
    peak: 0,
    nodes: 0,
    graph_cells: 0,
    allocs: 0,
    frees: 0,
    invalid: 0,
    attempts: 0,
    fail_nth: 0,
    budget: GUEST_CAP,
    guest_cap: GUEST_CAP,
    managed_cap: MANAGED_CAP,
    fail_seam: 0,
    seam_attempts: [0; SEAM_COUNT],
    observe: false,
    events: 0,
    ev_capped: false,
    next_node_id: 0,
    frame_seq: 0,
    place_head: null_mut(),
    next_place_id: 0,
    node_bitmap: null_mut(),
    node_bitmap_committed: 0,
    node_bitmap_reserved: 0,
    node_count: 0,
    frame_slab: null_mut(),
    frame_slab_cap: 0,
    frame_slab_top: 0,
    node_pool: [null_mut(); NODE_POOL_CAP],
    node_pool_len: 0,
    lang_nonce: 0,
    last_trap_kind: TRAP_KIND_NONE,
};
#[inline(always)]
fn state() -> &'static mut State {
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}

#[inline(always)]
fn precheck(bytes: usize, guest: usize) -> Result<(), i32> {
    let s = state();
    if s.managed
        .checked_add(bytes)
        .filter(|n| *n <= s.managed_cap)
        .is_none()
        || s.guest
            .checked_add(guest)
            .filter(|n| *n <= s.budget.min(s.guest_cap))
            .is_none()
    {
        return Err(RESOURCE);
    }
    Ok(())
}
#[inline(always)]
fn charge(bytes: usize, guest: usize) {
    let s = state();
    s.managed += bytes;
    s.guest += guest;
    s.peak = s.peak.max(s.managed);
}
#[inline(always)]
fn uncharge(bytes: usize, guest: usize) {
    let s = state();
    s.managed -= bytes;
    s.guest -= guest;
}
fn allocate_inner(bytes: usize, seam: u32, zero: bool) -> Result<*mut u8, i32> {
    ensure_allocator()?;
    let s = state();
    s.attempts += 1;
    let injected = if s.fail_seam == SEAM_GLOBAL {
        s.fail_nth != 0 && s.attempts == s.fail_nth
    } else {
        let counter = &mut s.seam_attempts[seam as usize];
        *counter += 1;
        s.fail_seam == seam && *counter == s.fail_nth
    };
    if injected {
        // PLAN-923: the injection is a named fact, not a silent OOM — even
        // where the caller collapses into a generic null path (frame-open),
        // the parent can still distinguish injection from a real budget
        // refusal (t02-design.md §2 error taxonomy).
        line(b"MN-COLL-INJECT seam=", seam as u64);
        line(b"MN-COLL-INJECT nth=", s.fail_nth);
        return Err(INJECTED);
    }
    let p = unsafe {
        if zero {
            arena::allocate(bytes)
        } else {
            arena::allocate_uninit(bytes)
        }
    };
    if p.is_null() {
        Err(RESOURCE)
    } else {
        Ok(p)
    }
}
#[inline(always)]
fn allocate(bytes: usize, seam: u32) -> Result<*mut u8, i32> {
    allocate_inner(bytes, seam, true)
}
#[inline(always)]
fn allocate_uninit(bytes: usize, seam: u32) -> Result<*mut u8, i32> {
    allocate_inner(bytes, seam, false)
}
unsafe fn free(p: *mut u8) -> bool {
    if !p.is_null() {
        if !arena::release(p) {
            state().invalid += 1;
            return false;
        }
    }
    true
}

// ---- PLAN-919: the bounded per-owner observation channel ------------------
//
// Pure data on stderr: one `MN-EVT ...` line per event, a `MN-EVTEND
// total=` marker at the summary, and a HARD cap (`MN-COLL-EVT cap=` +
// abort 22) — a full log is a named refusal, never silent truncation.
// The channel is OFF until `mn_coll_observe_enable`; with it off no line
// is written and the execution is byte-identical.

const EVT_CAP: u64 = 8192;

#[no_mangle]
pub extern "system" fn mn_coll_observe_enable() {
    state().observe = true;
}

enum Seg {
    B(&'static [u8]),
    N(u64),
}

fn buf_put(buf: &mut [u8], n: &mut usize, b: &[u8]) {
    for &x in b {
        if *n < buf.len() {
            unsafe {
                write(buf.as_mut_ptr().add(*n), x);
            }
        }
        *n += 1;
    }
}

fn buf_put_num(buf: &mut [u8], n: &mut usize, v: u64) {
    let mut digits = [0u8; 20];
    let mut k = 0;
    let mut v = v;
    loop {
        unsafe {
            write(digits.as_mut_ptr().add(k), b'0' + (v % 10) as u8);
        }
        k += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while k > 0 {
        k -= 1;
        unsafe {
            write(buf.as_mut_ptr().add(*n), read(digits.as_ptr().add(k)));
        }
        *n += 1;
    }
}

fn write_out(buf: &[u8]) {
    #[cfg(windows)]
    {
        let mut done = 0;
        unsafe {
            WriteFile(
                GetStdHandle(-12),
                buf.as_ptr(),
                buf.len() as u32,
                &mut done,
                null_mut(),
            );
        }
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    unsafe {
        linux_os::write_fd(2, buf);
    }
}

/// PLAN-1163 (T-03): the ordinary-language lane's console/1 print face.
/// The source `print` intrinsic cuts over to `HostCall`, and the
/// collections/closures cell emitters have no guest-side formatter; these
/// helpers do the console lane's formatting (decimal / true-false / UTF-8
/// char / raw text, each with exactly one trailing LF) and one OS write
/// per line. `stream` is 0 for stdout, 1 for stderr (the console/1
/// stream ids the emitter passes). Status 0 = written; negative codes are
/// the runtime's named refusals (never a silent drop).
#[cfg(windows)]
fn console_stream(stream: i32) -> isize {
    let which = if stream == 0 { -11 } else { -12 };
    unsafe { GetStdHandle(which) }
}

fn console_write(stream: i32, buf: &[u8]) {
    #[cfg(windows)]
    {
        let mut done = 0;
        unsafe {
            WriteFile(
                console_stream(stream),
                buf.as_ptr(),
                buf.len() as u32,
                &mut done,
                null_mut(),
            );
        }
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    unsafe {
        let fd = if stream == 0 { 1 } else { 2 };
        linux_os::write_fd(fd, buf);
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_console_text(bits: u64, stream: i32) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => {
            let data = (*p).data;
            let len = (*p).len;
            if !data.is_null() && len > 0 {
                console_write(stream, core::slice::from_raw_parts(data, len));
            }
            console_write(stream, b"\n");
            0
        }
        Err(code) => code,
    }
}

#[no_mangle]
pub extern "system" fn mn_coll_console_i32(stream: i32, value: i32) -> i32 {
    let mut buf = [0u8; 16];
    let mut n = 0usize;
    let mut v = value.unsigned_abs();
    let mut digits = [b'0'; 12];
    let mut k = 0usize;
    loop {
        digits[k] = b'0' + (v % 10) as u8;
        k += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    if value < 0 {
        buf[n] = b'-';
        n += 1;
    }
    while k > 0 {
        k -= 1;
        buf[n] = digits[k];
        n += 1;
    }
    buf[n] = b'\n';
    n += 1;
    console_write(stream, &buf[..n]);
    0
}

#[no_mangle]
pub extern "system" fn mn_coll_console_bool(stream: i32, value: i32) -> i32 {
    if value != 0 {
        console_write(stream, b"true\n");
    } else {
        console_write(stream, b"false\n");
    }
    0
}

#[no_mangle]
pub extern "system" fn mn_coll_console_char(stream: i32, ch: i32) -> i32 {
    let c = ch as u32;
    let mut buf = [0u8; 5];
    let n = if c < 0x80 {
        buf[0] = c as u8;
        1
    } else if c < 0x800 {
        buf[0] = 0xC0 | (c >> 6) as u8;
        buf[1] = 0x80 | (c & 0x3F) as u8;
        2
    } else if c < 0x10000 {
        buf[0] = 0xE0 | (c >> 12) as u8;
        buf[1] = 0x80 | ((c >> 6) & 0x3F) as u8;
        buf[2] = 0x80 | (c & 0x3F) as u8;
        3
    } else {
        buf[0] = 0xF0 | (c >> 18) as u8;
        buf[1] = 0x80 | ((c >> 12) & 0x3F) as u8;
        buf[2] = 0x80 | ((c >> 6) & 0x3F) as u8;
        buf[3] = 0x80 | (c & 0x3F) as u8;
        4
    };
    buf[n] = b'\n';
    console_write(stream, &buf[..n + 1]);
    0
}

#[inline(always)]
fn evt(segs: &[Seg]) -> bool {
    let s = state();
    if !s.observe || s.ev_capped {
        return true;
    }
    evt_slow(segs)
}

#[cold]
#[inline(never)]
fn evt_slow(segs: &[Seg]) -> bool {
    let s = state();
    if !s.observe || s.ev_capped {
        return true;
    }
    if s.events >= EVT_CAP {
        // Bounded observation: refuse, never truncate.
        s.ev_capped = true;
        line(b"MN-COLL-EVT cap=", EVT_CAP);
        return false;
    }
    s.events += 1;
    let seq = s.events;
    let mut buf = [0u8; 256];
    let mut n = 0;
    buf_put(&mut buf, &mut n, b"MN-EVT seq=");
    buf_put_num(&mut buf, &mut n, seq);
    for seg in segs {
        match seg {
            Seg::B(b) => buf_put(&mut buf, &mut n, b),
            Seg::N(v) => buf_put_num(&mut buf, &mut n, *v),
        }
    }
    buf_put(&mut buf, &mut n, b"\n");
    write_out(&buf[..n.min(buf.len())]);
    true
}

const FRAME_HEAP_FLAG: usize = 1usize << (usize::BITS - 1);
const FRAME_SLAB_FLAG: usize = 1usize << (usize::BITS - 2);
const FRAME_COUNT_MASK: usize = !(FRAME_HEAP_FLAG | FRAME_SLAB_FLAG);
const FRAME_SLAB_BYTES: usize = 4 << 20;

/// The frame/slot a cell lives in (NO_SLOT when node-internal).
unsafe fn locate(c: *const Cell) -> (u64, u32) {
    let mut f = state().frame;
    while !f.is_null() {
        let base = (*f).cells;
        let count = (*f).count & FRAME_COUNT_MASK;
        let off = (c as usize).saturating_sub(base as usize) / core::mem::size_of::<Cell>();
        if (c as usize) >= base as usize && off < count {
            return ((*f).seq, off as u32);
        }
        f = (*f).prev;
    }
    (0, u32::MAX)
}

fn kind_word(kind: u32) -> &'static [u8] {
    match kind {
        TEXT => b"text",
        RECORD => b"record",
        LIST => b"list",
        TAGGED => b"tagged",
        CLOSURE => b"closure",
        FOREIGN_HANDLE => b"extern_handle",
        _ => b"?",
    }
}

unsafe fn cell_owner_id(cell: Cell) -> Option<(*mut Node, u64)> {
    if cell.owned != 1 || cell.bits == 0 {
        return None;
    }
    node(cell.bits).ok().map(|p| (p, (*p).id))
}

/// own event for the value now held by cell `c`.
#[inline(always)]
unsafe fn ev_own(c: *const Cell, received: bool) {
    if state().observe {
        ev_own_slow(c, received);
    }
}

#[cold]
#[inline(never)]
unsafe fn ev_own_slow(c: *const Cell, received: bool) {
    let Some((p, id)) = cell_owner_id(read(c as *mut Cell)) else {
        return;
    };
    let (fr, slot) = locate(c);
    let via: &'static [u8] = if received { b"received" } else { b"created" };
    if !evt_slow(&[
        Seg::B(b" act=own kind="),
        Seg::B(kind_word((*p).kind)),
        Seg::B(b" id="),
        Seg::N(id),
        Seg::B(b" key="),
        Seg::N(id),
        Seg::B(b" via="),
        Seg::B(via),
        Seg::B(b" frame="),
        Seg::N(fr),
        Seg::B(b" slot="),
        Seg::N(slot as u64),
    ]) {
        mn_coll_abort(RESOURCE);
    }
}

/// disown event for the value leaving cell `c`.
#[inline(always)]
unsafe fn ev_disown(c: *const Cell, via: &'static [u8]) {
    if state().observe {
        ev_disown_slow(c, via);
    }
}

#[cold]
#[inline(never)]
unsafe fn ev_disown_slow(c: *const Cell, via: &'static [u8]) {
    let Some((p, id)) = cell_owner_id(read(c as *mut Cell)) else {
        return;
    };
    let (fr, slot) = locate(c);
    if !evt_slow(&[
        Seg::B(b" act=disown kind="),
        Seg::B(kind_word((*p).kind)),
        Seg::B(b" id="),
        Seg::N(id),
        Seg::B(b" key="),
        Seg::N(id),
        Seg::B(b" via="),
        Seg::B(via),
        Seg::B(b" frame="),
        Seg::N(fr),
        Seg::B(b" slot="),
        Seg::N(slot as u64),
    ]) {
        mn_coll_abort(RESOURCE);
    }
}

/// free fact for a destroyed node (the destruction order IS the free order).
#[inline(always)]
unsafe fn ev_free(id: u64, bytes: usize) {
    if state().observe {
        ev_free_slow(id, bytes);
    }
}

#[cold]
#[inline(never)]
unsafe fn ev_free_slow(id: u64, bytes: usize) {
    if !evt_slow(&[
        Seg::B(b" act=free id="),
        Seg::N(id),
        Seg::B(b" bytes="),
        Seg::N(bytes as u64),
    ]) {
        mn_coll_abort(RESOURCE);
    }
}

#[cfg(windows)]
unsafe fn bitmap_reserve(bytes: usize) -> *mut u8 {
    VirtualAlloc(null_mut(), bytes, 0x2000, 4)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn bitmap_reserve(bytes: usize) -> *mut u8 {
    let r = linux_os::mmap(0, bytes, 0, 0x22);
    if linux_os::is_errno(r) {
        null_mut()
    } else {
        r as *mut u8
    }
}

#[cfg(windows)]
unsafe fn bitmap_commit(addr: *mut u8, bytes: usize) -> *mut u8 {
    VirtualAlloc(addr, bytes, 0x1000, 4)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn bitmap_commit(addr: *mut u8, bytes: usize) -> *mut u8 {
    if linux_os::mprotect(addr as usize, bytes, 3) == 0 {
        addr
    } else {
        null_mut()
    }
}

unsafe fn node_table_insert(p: *mut Node) {
    let s = state();
    if s.node_bitmap.is_null() {
        let max_bytes = ((arena::reserve_limit() >> 7) + 4095) & !4095;
        let raw = bitmap_reserve(max_bytes);
        if raw.is_null() {
            mn_coll_abort(RESOURCE);
        }
        s.node_bitmap = raw.cast::<u64>();
        s.node_bitmap_reserved = max_bytes;
    }
    let off = (p as usize) - arena::base_addr();
    let word = off >> 10;
    let need_bytes = (((word + 1) << 3) + 4095) & !4095;
    if need_bytes > s.node_bitmap_committed {
        if need_bytes > s.node_bitmap_reserved {
            mn_coll_abort(RESOURCE);
        }
        let fresh = bitmap_commit(
            s.node_bitmap.cast::<u8>().add(s.node_bitmap_committed),
            need_bytes - s.node_bitmap_committed,
        );
        if fresh.is_null() {
            mn_coll_abort(RESOURCE);
        }
        s.node_bitmap_committed = need_bytes;
    }
    *s.node_bitmap.add(word) |= 1u64 << ((off >> 4) & 63);
    s.node_count += 1;
}

#[inline(always)]
unsafe fn node_table_remove(p: *mut Node) {
    let s = state();
    let base = arena::base_addr();
    if s.node_bitmap.is_null() || base == 0 {
        return;
    }
    let off = (p as usize).wrapping_sub(base);
    let word = off >> 10;
    if ((word + 1) << 3) <= s.node_bitmap_committed {
        let mask = 1u64 << ((off >> 4) & 63);
        let entry = s.node_bitmap.add(word);
        if (*entry & mask) != 0 {
            *entry &= !mask;
            s.node_count -= 1;
        }
    }
}

/// Registry lookup precedes any dereference of a claimed node handle.
#[inline(always)]
fn node(bits: u64) -> Result<*mut Node, i32> {
    if bits == 0 || (bits & 15) != 0 {
        return Err(INVALID);
    }
    let base = arena::base_addr();
    let off = (bits as usize).wrapping_sub(base);
    if base == 0 || off < arena::HEADER || off >= arena::used_bytes() {
        return Err(INVALID);
    }
    let s = state();
    let word = off >> 10;
    if ((word + 1) << 3) > s.node_bitmap_committed {
        return Err(INVALID);
    }
    let bit = 1u64 << ((off >> 4) & 63);
    if unsafe { (*s.node_bitmap.add(word) & bit) != 0 } {
        Ok(bits as *mut Node)
    } else {
        Err(INVALID)
    }
}
#[inline(always)]
fn of_kind(bits: u64, kind: u32) -> Result<*mut Node, i32> {
    let p = node(bits)?;
    if unsafe { (*p).kind } != kind {
        Err(INVALID)
    } else {
        Ok(p)
    }
}
#[cold]
#[inline(never)]
fn coll_type_refuse(code: u64) -> i32 {
    line(b"MN-COLL-TYPE refusal=", code);
    INVALID
}
/// Descriptor words are constants emitted only after shared verification and
/// native layout admission. Never interpret a caller-provided descriptor pointer.
/// Mode1 binds a newly constructed node; mode0 requires an existing binding.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_type(
    bits: u64,
    kind: u32,
    arity: u32,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    mode: u32,
) -> i32 {
    let Ok(p) = of_kind(bits, kind) else {
        return coll_type_refuse(1);
    };
    if mode > 1 || !matches!(kind, TEXT | RECORD | LIST | TAGGED | DYNAMIC | OBJECT) {
        return coll_type_refuse(2);
    }
    if (kind == RECORD && (*p).len != arity as usize)
        || (kind == LIST && arity != 1)
        || (kind == TAGGED && (*p).disc >= arity)
        || (matches!(kind, TEXT | DYNAMIC | OBJECT) && arity != 0)
    {
        return coll_type_refuse(3);
    }
    if (*p).type_bound {
        let diff = ((*p).type_fp[0] ^ a)
            | ((*p).type_fp[1] ^ b)
            | ((*p).type_fp[2] ^ c)
            | ((*p).type_fp[3] ^ d);
        if diff == 0 {
            0
        } else {
            coll_type_refuse(4)
        }
    } else if mode == 1 {
        (*p).type_fp[0] = a;
        (*p).type_fp[1] = b;
        (*p).type_fp[2] = c;
        (*p).type_fp[3] = d;
        (*p).type_bound = true;
        0
    } else {
        coll_type_refuse(5)
    }
}
#[inline(always)]
fn retain(c: Cell) -> Result<(), i32> {
    if c.owned > 1 {
        return Err(INVALID);
    }
    if c.owned == 1 && c.bits != 0 {
        let p = node(c.bits)?;
        unsafe {
            (*p).refs = (*p).refs.checked_add(1).ok_or(RESOURCE)?;
        }
    }
    Ok(())
}

#[inline(always)]
fn validate(c: Cell) -> Result<(), i32> {
    match c.owned {
        0 => Ok(()),
        1 => node(c.bits).map(|_| ()),
        _ => Err(INVALID),
    }
}

/// Intrusive work stack: destruction never recurses or allocates. Nodes are
/// detached once when their last reference disappears, before traversing children.
#[inline(always)]
fn release(c: Cell) {
    if c.owned == 0 || c.bits == 0 {
        return;
    }
    release_slow(c);
}

#[inline(never)]
fn release_slow(c: Cell) {
    // PLAN-923: a place-token slot retires its token (never a node).
    if c.owned == PLACE_MARK {
        release_place(c.bits as *mut PlaceToken);
        return;
    }
    if c.owned == 1 {
        let Ok(p) = node(c.bits) else {
            state().invalid += 1;
            return;
        };
        let r = unsafe { (*p).refs };
        if r > 1 {
            unsafe {
                (*p).refs = r - 1;
            }
            return;
        }
    }
    let mut stack = null_mut();
    unsafe {
        enqueue(c, &mut stack);
        drain_drop_stack(&mut stack);
    }
}
/// Unlink a zero-ref node from the live list (it stays arena-valid until
/// freed, so the intrusive drop walk can still reach it).
unsafe fn detach(p: *mut Node) {
    node_table_remove(p);
    if (*p).prev.is_null() {
        state().head = (*p).next;
    } else {
        (*(*p).prev).next = (*p).next;
    }
    if !(*p).next.is_null() {
        (*(*p).next).prev = (*p).prev;
    }
}
unsafe fn enqueue(c: Cell, stack: &mut *mut Node) {
    if c.owned == 0 || c.bits == 0 {
        return;
    }
    let Ok(p) = node(c.bits) else {
        state().invalid += 1;
        return;
    };
    if c.owned != 1 || (*p).refs == 0 {
        state().invalid += 1;
        return;
    }
    (*p).refs -= 1;
    if (*p).refs != 0 {
        return;
    }
    // PLAN-924: an environment whose last closure owner left while a call
    // is pinned parks instead of dying — the in-flight call still reads the
    // env; the final unpin (or the abort sweep) finalizes it.
    if (*p).kind == CLOSURE && (*p).disc > 0 {
        (*p).moved = true;
        return;
    }
    detach(p);
    (*p).drop_next = *stack;
    *stack = p;
}
/// The intrusive destruction walk: never recurses or allocates. Children of
/// one node enqueue onto the SAME stack before the node itself is freed.
unsafe fn drain_drop_stack(stack: &mut *mut Node) {
    while !stack.is_null() {
        let p = *stack;
        *stack = (*p).drop_next;
        match (*p).kind {
            TEXT => ac_rt_own_free((*p).data),
            RECORD | LIST => {
                for i in 0..(*p).len {
                    enqueue(read((*p).data.cast::<Cell>().add(i)), stack);
                }
                free((*p).data);
            }
            // PLAN-924: environment fields follow capture order; the env's
            // own destructor right is the closure value, fields own theirs.
            // The fields ride the SAME arena block as the header (one S9
            // allocation) — no separate data free.
            CLOSURE => {
                for i in 0..(*p).len {
                    enqueue(read((*p).data.cast::<Cell>().add(i)), stack);
                }
            }
            OBJECT => {
                for i in 0..(*p).len {
                    let entry = read((*p).data.cast::<ObjectEntry>().add(i));
                    enqueue(entry.key, stack);
                    enqueue(entry.value, stack);
                }
                free((*p).data);
            }
            DYNAMIC => {
                enqueue((*p).payload, stack);
                free((*p).data);
            }
            TAGGED => {
                if !(*p).moved {
                    enqueue((*p).payload, stack);
                }
            }
            FOREIGN_HANDLE => {
                if (*p).type_fp[1] != 0 && (*p).type_fp[0] != 0 && !(*p).data.is_null() {
                    (*p).type_fp[1] = 0;
                    let raw = (*p).data as usize as i64;
                    (*p).data = null_mut();
                    let drop_fn: extern "C" fn(i64) =
                        core::mem::transmute((*p).type_fp[0] as usize);
                    drop_fn(raw);
                }
            }
            _ => {
                state().invalid += 1;
            }
        }
        let kind = (*p).kind;
        if matches!(kind, DYNAMIC | OBJECT) {
            state().graph_cells -= 1;
        }
        let gone_id = (*p).id;
        let gone_bytes = (*p).bytes;
        uncharge((*p).bytes, (*p).guest);
        if kind != CLOSURE
            && arena::is_hosted_untightened()
            && state().fail_nth == 0
            && state().fail_seam == 0
            && state().node_pool_len < NODE_POOL_CAP
        {
            let s = state();
            s.node_pool[s.node_pool_len] = p;
            s.node_pool_len += 1;
        } else {
            free(p.cast());
        }
        state().nodes -= 1;
        state().frees += 1;
        ev_free(gone_id, gone_bytes);
    }
}
#[inline(always)]
unsafe fn clear(c: *mut Cell) {
    clear_via(c, b"dropped");
}
#[inline(always)]
unsafe fn clear_via(c: *mut Cell, via: &'static [u8]) {
    ev_disown(c, via);
    let old = read(c);
    write(c, EMPTY);
    release(old);
}
#[inline(always)]
unsafe fn commit(dst: *mut Cell, c: Cell) {
    if !state().observe {
        let old = read(dst);
        write(dst, c);
        if old.owned != 0 && old.bits != 0 {
            release_slow(old);
        }
    } else {
        clear_via(dst, b"replaced");
        write(dst, c);
    }
}
#[inline(always)]
unsafe fn take(c: *mut Cell) -> Cell {
    let value = read(c);
    if value.owned != 0 {
        ev_disown(c, b"moved-out");
        write(c, EMPTY);
    }
    value
}

fn new_node(kind: u32, cap: usize, guest: usize) -> Result<*mut Node, i32> {
    let cell_bytes = if kind == LIST || kind == RECORD {
        cap.checked_mul(core::mem::size_of::<Cell>())
            .ok_or(RESOURCE)?
    } else if kind == DYNAMIC {
        core::mem::size_of::<[u64; 4]>()
    } else {
        0
    };
    // PLAN-923: the per-element generation array rides the data buffer
    // (one allocation, same lifecycle; counted in managed bytes).
    let gens_bytes = if kind == LIST || kind == RECORD {
        cap.checked_mul(core::mem::size_of::<u64>())
            .ok_or(RESOURCE)?
    } else {
        0
    };
    let bytes = core::mem::size_of::<Node>()
        .checked_add(cell_bytes)
        .and_then(|n| n.checked_add(gens_bytes))
        .and_then(|n| n.checked_add(if kind == TEXT { guest } else { 0 }))
        .ok_or(RESOURCE)?;
    precheck(bytes, guest)?;
    let p = if arena::is_hosted_untightened()
        && state().fail_nth == 0
        && state().fail_seam == 0
        && state().node_pool_len > 0
    {
        let s = state();
        s.node_pool_len -= 1;
        s.node_pool[s.node_pool_len]
    } else {
        allocate_uninit(core::mem::size_of::<Node>(), SEAM_NODE)?.cast::<Node>()
    };
    let (data, gens) = if cell_bytes + gens_bytes == 0 {
        (null_mut(), null_mut())
    } else {
        match allocate(cell_bytes + gens_bytes, SEAM_DATA) {
            Ok(buf) => {
                let gens = if gens_bytes == 0 {
                    null_mut()
                } else {
                    unsafe { buf.add(cell_bytes).cast() }
                };
                (buf, gens)
            }
            Err(e) => {
                unsafe {
                    free(p.cast());
                }
                return Err(e);
            }
        }
    };
    let id = {
        let s = state();
        s.next_node_id += 1;
        s.next_node_id
    };
    unsafe {
        write(
            p,
            Node {
                type_fp: [0; 4],
                type_bound: false,
                prev: null_mut(),
                next: state().head,
                drop_next: null_mut(),
                refs: 1,
                kind,
                disc: 0,
                moved: false,
                len: 0,
                cap,
                data,
                payload: EMPTY,
                bytes,
                guest,
                id,
                epoch: 0,
                gens,
                fixed: false,
            },
        );
        if !state().head.is_null() {
            (*state().head).prev = p;
        }
    }
    state().head = p;
    unsafe {
        node_table_insert(p);
    }
    state().nodes += 1;
    if matches!(kind, DYNAMIC | OBJECT) {
        state().graph_cells += 1;
    }
    state().allocs += 1;
    charge(bytes, guest);
    Ok(p)
}
#[inline(always)]
fn owner(p: *mut Node) -> Cell {
    Cell {
        bits: p as u64,
        owned: 1,
    }
}
#[inline(always)]
fn status(r: Result<(), i32>) -> i32 {
    match r {
        Ok(()) => {
            state().last_trap_kind = TRAP_KIND_NONE;
            0
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_frame_enter(
    f: *mut Frame,
    cells: *mut Cell,
    count: u64,
) -> i32 {
    physical::begin();
    enter_frame(f, cells, count, false)
}
unsafe fn enter_frame(f: *mut Frame, cells: *mut Cell, count: u64, heap_reserved: bool) -> i32 {
    status((|| {
        let bytes = (count as usize)
            .checked_mul(16)
            .and_then(|n| n.checked_add(core::mem::size_of::<Frame>()))
            .ok_or(RESOURCE)?;
        precheck(bytes, 0)?;
        if !heap_reserved && !arena::hold_external(bytes) {
            return Err(RESOURCE);
        }
        let seq = {
            let s = state();
            s.frame_seq += 1;
            s.frame_seq
        };
        write(
            f,
            Frame {
                prev: state().frame,
                cells,
                count: count as usize
                    | if heap_reserved {
                        FRAME_HEAP_FLAG
                    } else {
                        0
                    },
                charge: bytes,
                seq,
            },
        );
        state().frame = f;
        charge(bytes, 0);
        if !evt(&[Seg::B(b" act=frame-enter frame="), Seg::N(seq)]) {
            return Err(RESOURCE);
        }
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_frame_leave(f: *mut Frame) -> i32 {
    if state().frame != f {
        return INVALID;
    }
    let flags = (*f).count & (FRAME_HEAP_FLAG | FRAME_SLAB_FLAG);
    let count = (*f).count & FRAME_COUNT_MASK;
    // PLAN-919: the sweep releases each owned slot in REVERSE slot order
    // (the emitted disowns carry the actual order); the frame-leave event
    // closes the activation.
    let cells = (*f).cells;
    if !state().observe {
        if (flags & FRAME_SLAB_FLAG) != 0 {
            for i in (0..count).rev() {
                let c = cells.add(i);
                let owned = (*c).owned;
                if owned != 0 {
                    let old = read(c);
                    write(c, EMPTY);
                    if old.bits != 0 {
                        if owned == 1 {
                            if let Ok(p) = node(old.bits) {
                                let r = (*p).refs;
                                if r > 1 {
                                    (*p).refs = r - 1;
                                    continue;
                                }
                            }
                        }
                        release_slow(old);
                    }
                }
            }
            #[cfg(target_arch = "x86_64")]
            if count != 0 {
                let d = cells.cast::<u64>();
                let qwords = count * 2;
                core::arch::asm!(
                    "rep stosq",
                    inout("rdi") d => _,
                    inout("rcx") qwords => _,
                    in("rax") 0u64,
                    options(nostack, preserves_flags),
                );
            }
            #[cfg(not(target_arch = "x86_64"))]
            for i in 0..count {
                write(cells.add(i), EMPTY);
            }
        } else {
            for i in (0..count).rev() {
                let c = cells.add(i);
                let old = read(c);
                if old.owned != 0 {
                    write(c, EMPTY);
                    if old.bits != 0 {
                        if old.owned == 1 {
                            if let Ok(p) = node(old.bits) {
                                let r = (*p).refs;
                                if r > 1 {
                                    (*p).refs = r - 1;
                                    continue;
                                }
                            }
                        }
                        release_slow(old);
                    }
                } else if old.bits != 0 {
                    write(c, EMPTY);
                }
            }
        }
    } else {
        for i in (0..count).rev() {
            clear_via(cells.add(i), b"swept");
        }
    }
    let left_seq = (*f).seq;
    if !evt(&[Seg::B(b" act=frame-leave frame="), Seg::N(left_seq)]) {
        mn_coll_abort(RESOURCE);
    }
    if (flags & FRAME_SLAB_FLAG) != 0 {
        state().frame_slab_top = ((*f).cells as usize) - (state().frame_slab as usize);
        arena::release_external(core::mem::size_of::<Frame>());
    } else if (flags & FRAME_HEAP_FLAG) != 0 {
        free((*f).cells.cast());
        arena::release_external(core::mem::size_of::<Frame>());
    } else {
        arena::release_external((*f).charge);
    }
    state().frame = (*f).prev;
    uncharge((*f).charge, 0);
    if state().frame.is_null() {
        let s = state();
        while s.node_pool_len > 0 {
            s.node_pool_len -= 1;
            free(s.node_pool[s.node_pool_len].cast());
        }
        if !s.frame_slab.is_null() && s.frame_slab_top == 0 {
            let slab = s.frame_slab;
            s.frame_slab = null_mut();
            s.frame_slab_cap = 0;
            free(slab);
        }
        // Refused while a leaked text owner exists; parent observations catch it.
        ac_text_runtime::ac_rt_release_idle_metadata();
    }
    0
}

#[inline(always)]
unsafe fn sched_is_active() -> bool {
    #[cfg(windows)]
    {
        sched::is_initialized()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Generated functions allocate their slot area under the managed budget,
/// rather than overflowing the native stack before a budget check can run.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_frame_open(f: *mut Frame, count: u64) -> *mut Cell {
    let Some(bytes) = (count as usize).checked_mul(16) else {
        return null_mut();
    };
    let Some(total) = bytes.checked_add(core::mem::size_of::<Frame>()) else {
        return null_mut();
    };
    if precheck(total, 0).is_err() {
        return null_mut();
    }
    if arena::is_hosted_untightened()
        && !sched_is_active()
        && state().fail_nth == 0
        && state().fail_seam == 0
        && bytes <= FRAME_SLAB_BYTES
    {
        let s = state();
        if s.frame_slab.is_null() && ensure_allocator().is_ok() {
            let slab = arena::allocate(FRAME_SLAB_BYTES);
            if !slab.is_null() {
                s.frame_slab = slab;
                s.frame_slab_cap = FRAME_SLAB_BYTES;
                s.frame_slab_top = 0;
            }
        }
        let lifo_ok = !s.frame_slab.is_null()
            && s.frame_slab_top + bytes <= s.frame_slab_cap
            && (s.frame.is_null()
                || (((*s.frame).count & FRAME_SLAB_FLAG) != 0
                    && (*s.frame)
                        .cells
                        .cast::<u8>()
                        .add(((*s.frame).count & FRAME_COUNT_MASK) * 16)
                        == s.frame_slab.add(s.frame_slab_top)));
        if lifo_ok {
            let header = core::mem::size_of::<Frame>();
            if !arena::hold_external(header) {
                return null_mut();
            }
            let cells = s.frame_slab.add(s.frame_slab_top);
            s.frame_slab_top += bytes;
            s.frame_seq += 1;
            let seq = s.frame_seq;
            write(
                f,
                Frame {
                    prev: s.frame,
                    cells: cells.cast(),
                    count: (count as usize) | FRAME_SLAB_FLAG,
                    charge: total,
                    seq,
                },
            );
            s.frame = f;
            charge(total, 0);
            if !evt(&[Seg::B(b" act=frame-enter frame="), Seg::N(seq)]) {
                s.frame = (*f).prev;
                uncharge(total, 0);
                s.frame_slab_top -= bytes;
                arena::release_external(header);
                return null_mut();
            }
            return cells.cast();
        }
    }
    let header = core::mem::size_of::<Frame>();
    if !arena::hold_external(header) {
        return null_mut();
    }
    // An injected failure returns null here too — the emitted guard traps
    // RESOURCE — but the INJECT fact line above still distinguishes it from
    // a real budget refusal (PLAN-923 error taxonomy).
    let Ok(cells) = allocate(bytes, SEAM_FRAME) else {
        arena::release_external(header);
        return null_mut();
    };
    if enter_frame(f, cells.cast(), count, true) != 0 {
        free(cells);
        arena::release_external(header);
        return null_mut();
    }
    cells.cast()
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_move(dst: *mut Cell, src: *mut Cell) -> i32 {
    if dst == src {
        return 0;
    }
    if let Err(e) = validate(read(src)) {
        return e;
    }
    commit(dst, take(src));
    ev_own(dst, true);
    0
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_share(dst: *mut Cell, src: *const Cell) -> i32 {
    if dst.cast_const() == src {
        return 0;
    }
    let c = read(src);
    if let Err(e) = retain(c) {
        return e;
    }
    commit(dst, c);
    ev_own(dst, true);
    0
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_drop(c: *mut Cell) {
    let _g = RtGuard::enter();
    if !state().observe {
        let old = read(c);
        if old.owned == 0 {
            if old.bits != 0 {
                write(c, EMPTY);
            }
            return;
        }
        write(c, EMPTY);
        if old.bits != 0 {
            if old.owned == 1 {
                if let Ok(p) = node(old.bits) {
                    let r = (*p).refs;
                    if r > 1 {
                        (*p).refs = r - 1;
                        return;
                    }
                }
            }
            release_slow(old);
        }
    } else {
        clear(c);
    }
}

// PLAN-1172 (AC-HOST B layer): list cells inside the call epoch. A
// suspend-capable entry snapshots every list cell of its root when the
// epoch opens (`mn_coll_epoch_lists_begin`). A `GlobalSet` that replaces a
// root list goes through `mn_coll_drop_deferred`: under an open snapshot
// the old node keeps one reference in the retired table until the commit
// or the restore releases it, so the restore never meets a freed node. An
// in-place change through a borrowed handle reaches the live node only.
const RETIRED_CAP: usize = 4096;
static mut RETIRED: [u64; RETIRED_CAP] = [0; RETIRED_CAP];
static mut RETIRED_LEN: usize = 0;
static mut LISTS_OPEN: bool = false;
/// One snapshot entry: the 16-byte `Cell` image, then the cell's root offset.
const SNAP_ENTRY: usize = 24;

unsafe fn lists_open() -> bool {
    LISTS_OPEN
}

/// `GlobalSet` of a root list cell: drop now, or retire under a snapshot.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_drop_deferred(c: *mut Cell) {
    let old = read(c);
    if !lists_open() || old.owned == 0 || old.bits == 0 {
        clear(c);
        return;
    }
    if RETIRED_LEN >= RETIRED_CAP || retain(old).is_err() {
        // The restore could not keep this node: fail the attempt instead
        // of leaving the root a dangling pointer on a rollback.
        clear(c);
        ac_rt_epoch_poison();
        return;
    }
    RETIRED[RETIRED_LEN] = old.bits;
    RETIRED_LEN += 1;
    write(c, EMPTY);
}

unsafe fn release_retired() {
    for index in 0..RETIRED_LEN {
        release(Cell {
            bits: RETIRED[index],
            owned: 1,
        });
    }
    RETIRED_LEN = 0;
}

/// Snapshot `count` list cells of `state`: entry `i` names its cell by the
/// root offset stored at `snap + i*24 + 16`. A failed clone releases the
/// ones already taken and opens nothing.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_epoch_lists_begin(
    state: *mut u8,
    snap: *mut u8,
    count: i32,
) -> i32 {
    if count < 0 || LISTS_OPEN {
        return INVALID;
    }
    RETIRED_LEN = 0;
    // The snapshot is taken per NODE, not per cell. Two root cells can name
    // one list (`.b = .a` leaves `b` a borrowed handle): they must share one
    // clone, each holding a real reference — a restore that gave the owning
    // cell a fresh clone and the borrowing cell its old handle would leave a
    // dangling alias behind. A borrowed image is cloned through an owned
    // view (the clone only reads it). The first 64 cells remember which node
    // they came from; beyond that a cell is cloned on its own.
    let mut origins = [0u64; 64];
    for index in 0..count as usize {
        let entry = snap.add(index * SNAP_ENTRY);
        let cell = state.add(read_u64(entry.add(16)) as usize) as *const Cell;
        let image = read(cell);
        let tracked = index < origins.len();
        if tracked {
            origins[index] = image.bits;
        }
        let status = if image.bits == 0 {
            write(entry.cast(), EMPTY);
            0
        } else if let Some(first) = tracked
            .then(|| (0..index).find(|taken| origins[*taken] == image.bits))
            .flatten()
        {
            mn_coll_share(entry.cast(), snap.add(first * SNAP_ENTRY).cast::<Cell>())
        } else {
            let owned = Cell {
                bits: image.bits,
                owned: 1,
            };
            mn_coll_clone(entry.cast(), &owned)
        };
        if status < 0 {
            for taken in 0..index {
                release(read(snap.add(taken * SNAP_ENTRY).cast()));
                write(snap.add(taken * SNAP_ENTRY).cast(), EMPTY);
            }
            return status;
        }
    }
    LISTS_OPEN = true;
    0
}

/// The epoch committed: the snapshots and the retired nodes are surplus.
/// The text epoch is closed, so every release is immediate.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_epoch_lists_commit(
    _state: *mut u8,
    snap: *mut u8,
    count: i32,
) -> i32 {
    let open = LISTS_OPEN;
    LISTS_OPEN = false;
    for index in 0..count.max(0) as usize {
        let entry = snap.add(index * SNAP_ENTRY).cast::<Cell>();
        release(read(entry));
        write(entry, EMPTY);
    }
    release_retired();
    i32::from(!open)
}

/// The epoch rolled back (its cell bytes are already restored): each cell
/// drops the node it holds and takes its snapshot back.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_epoch_lists_rollback(
    state: *mut u8,
    snap: *mut u8,
    count: i32,
) -> i32 {
    let open = LISTS_OPEN;
    LISTS_OPEN = false;
    // Without an open snapshot the cells are not restored: a second call
    // after a commit would write emptied slots over live cells.
    if !open {
        return INVALID;
    }
    for index in 0..count.max(0) as usize {
        let entry = snap.add(index * SNAP_ENTRY).cast::<Cell>();
        let cell = state.add(read_u64(entry.cast::<u8>().add(16)) as usize) as *mut Cell;
        release(read(cell));
        write(cell, read(entry));
        write(entry, EMPTY);
    }
    release_retired();
    i32::from(!open)
}

unsafe fn read_u64(at: *mut u8) -> u64 {
    core::ptr::read_volatile(at as *const u64)
}

// The program startup owns these cells as its bottom registered frame.
// Consequently the same trap cleanup sweeps globals and local frames.
// A second Cell per global records the moved bit without changing Cell ABI.
static mut GLOBAL_CELLS: *mut Cell = null_mut();
static mut GLOBAL_COUNT: u64 = 0;

#[no_mangle]
pub unsafe extern "system" fn mn_coll_globals_open(frame: *mut Frame, count: u64) {
    let Some(physical) = count.checked_mul(2) else {
        mn_coll_abort(RESOURCE);
    };
    let cells = mn_coll_frame_open(frame, physical);
    if cells.is_null() {
        mn_coll_abort(RESOURCE);
    }
    GLOBAL_CELLS = cells;
    GLOBAL_COUNT = count;
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_globals_close(frame: *mut Frame) {
    GLOBAL_CELLS = null_mut();
    GLOBAL_COUNT = 0;
    if mn_coll_frame_leave(frame) != 0 {
        mn_coll_abort(RESOURCE);
    }
}

const GLOBAL_MOVED: i32 = -34;

unsafe fn global_slot(index: u64) -> Option<*mut Cell> {
    if index < GLOBAL_COUNT && !GLOBAL_CELLS.is_null() {
        Some(GLOBAL_CELLS.add(index as usize * 2))
    } else {
        None
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_global_get(
    dst: *mut Cell,
    index: u64,
    take_value: i32,
) -> i32 {
    let Some(slot) = global_slot(index) else {
        return GLOBAL_MOVED;
    };
    let moved = slot.add(1);
    if read(moved).bits != 0 {
        return GLOBAL_MOVED;
    }
    if take_value == 0 {
        return mn_coll_share(dst, slot);
    }
    let status = mn_coll_move(dst, slot);
    if status == 0 {
        write(moved, Cell { bits: 1, owned: 0 });
    }
    status
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_global_set(src: *const Cell, index: u64) -> i32 {
    let Some(slot) = global_slot(index) else {
        return GLOBAL_MOVED;
    };
    let status = mn_coll_share(slot, src);
    if status == 0 {
        write(slot.add(1), EMPTY);
    }
    status
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_literal(dst: *mut Cell, bytes: *const u8, len: i32) -> i32 {
    status((|| {
        if len < 0 {
            return Err(INVALID);
        }
        let p = new_node(TEXT, 0, len as usize)?;
        let mut actual = 0;
        let data = ac_rt_own_from_lit(bytes, len, &mut actual);
        if actual < 0 {
            release(owner(p));
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        (*p).data = data;
        (*p).len = actual as usize;
        commit(dst, owner(p));
        ev_own(dst, false);
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_len(bits: u64) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => ac_rt_text_scalars((*p).data, (*p).len as i32),
        Err(e) => e,
    }
}

/// PLAN-972 (T-03): the text/char expression surface over TEXT cells.
/// `.len` is the node's UTF-8 BYTE length; scalar views run through the
/// shared ac_rt scalar-indexed helpers. Errors are negative statuses —
/// the emitter's checked() guards turn them into named traps.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_copy(dst: *mut u8, cap: i32, bits: u64) -> i32 {
    // PLAN-1167 T-02: the state-root read-back copies a text node's bytes out
    // (the node stays the owner). A short buffer answers `-len` with no error.
    match of_kind(bits, TEXT) {
        Ok(p) => {
            if cap < 0 {
                return INVALID;
            }
            let len = (*p).len;
            if (cap as usize) < len {
                return -(len as i32);
            }
            if len > 0 {
                core::ptr::copy_nonoverlapping((*p).data, dst, len);
            }
            len as i32
        }
        Err(e) => e,
    }
}
// PLAN-1167 T-03 (AC-HOST): the in-module widget-host storage service.
// A fixed table of owned key/value buffers; `get` copies the value out, `set`
// replaces or inserts (old buffers are freed through the text runtime).
const STORAGE_CAP: usize = 64;
struct StorageEntry {
    key: *mut u8,
    key_len: usize,
    value: *mut u8,
    value_len: usize,
}
const EMPTY_ENTRY: StorageEntry = StorageEntry {
    key: core::ptr::null_mut(),
    key_len: 0,
    value: core::ptr::null_mut(),
    value_len: 0,
};
static mut STORAGE: [StorageEntry; STORAGE_CAP] = [EMPTY_ENTRY; STORAGE_CAP];
static mut STORAGE_LEN: usize = 0;

unsafe fn storage_find(key: &[u8]) -> Option<usize> {
    for index in 0..STORAGE_LEN {
        let entry = &STORAGE[index];
        if entry.key_len == key.len()
            && (key.is_empty() || core::slice::from_raw_parts(entry.key, entry.key_len) == key)
        {
            return Some(index);
        }
    }
    None
}

/// `ac_rt_storage_get(key, key_len, out, cap) -> i32`: the value's byte length
/// (`0` when absent), `-len` when the buffer is short, a negative runtime
/// status on failure.
#[no_mangle]
pub unsafe extern "system" fn ac_rt_storage_get(
    key: *const u8,
    key_len: i32,
    out: *mut u8,
    cap: i32,
) -> i32 {
    if key_len < 0 || cap < 0 {
        return INVALID;
    }
    if let Err(code) = ensure_allocator() {
        return code;
    }
    let key = core::slice::from_raw_parts(key, key_len as usize);
    // PLAN-1172: a staged write of this epoch reads back first.
    if let Some(index) = staged_find(key) {
        let entry = &STAGED[index];
        let len = entry.value_len;
        if (cap as usize) < len {
            return -(len as i32);
        }
        if len > 0 {
            core::ptr::copy_nonoverlapping(entry.value, out, len);
        }
        return len as i32;
    }
    let Some(index) = storage_find(key) else {
        return 0;
    };
    let entry = &STORAGE[index];
    let len = entry.value_len;
    if (cap as usize) < len {
        return -(len as i32);
    }
    if len > 0 {
        core::ptr::copy_nonoverlapping(entry.value, out, len);
    }
    len as i32
}

/// `ac_rt_storage_set(key, key_len, value, value_len) -> i32`: `0` on success,
/// a negative runtime status on failure (table full / allocation).
#[no_mangle]
pub unsafe extern "system" fn ac_rt_storage_set(
    key: *const u8,
    key_len: i32,
    value: *const u8,
    value_len: i32,
) -> i32 {
    if key_len < 0 || value_len < 0 {
        return INVALID;
    }
    if let Err(code) = ensure_allocator() {
        return code;
    }
    let mut actual_value = 0;
    let new_value = ac_rt_own_from_lit(value, value_len, &mut actual_value);
    if actual_value < 0 {
        return actual_value;
    }
    let key = core::slice::from_raw_parts(key, key_len as usize);
    // PLAN-1172: inside a staged epoch the write waits for the commit.
    if storage_staging_active() {
        return storage_stage(key, new_value, actual_value as usize);
    }
    storage_apply(key, new_value, actual_value as usize)
}

const CONSOLE_KEY: &[u8] = b"\0__ace_console";
const CONSOLE_MAX_LINES: usize = 200;
const CONSOLE_MAX_BYTES: usize = 2048;

/// `ac_rt_console_log(msg, len) -> i32`: prepend `msg` to the newest-first
/// in-module console ring buffer (using the staged storage table under a
/// reserved internal key so epoch commit/rollback applies automatically).
#[no_mangle]
pub unsafe extern "system" fn ac_rt_console_log(msg: *const u8, len: i32) -> i32 {
    if len < 0 || (len > 0 && msg.is_null()) {
        return INVALID;
    }
    if let Err(code) = ensure_allocator() {
        return code;
    }
    let line = if len == 0 {
        &[][..]
    } else {
        core::slice::from_raw_parts(msg, len as usize)
    };
    let mut buf = [0u8; CONSOLE_MAX_BYTES];
    let head = line.len().min(CONSOLE_MAX_BYTES);
    buf[..head].copy_from_slice(&line[..head]);
    let mut total = head;
    let existing = ac_rt_storage_get(
        CONSOLE_KEY.as_ptr(),
        CONSOLE_KEY.len() as i32,
        buf.as_mut_ptr().add(head),
        (CONSOLE_MAX_BYTES.saturating_sub(head)) as i32,
    );
    if existing > 0 && head < CONSOLE_MAX_BYTES {
        let avail = CONSOLE_MAX_BYTES - head;
        let existing_len = (existing as usize).min(avail);
        if avail > 1 {
            // Shift existing down by 1 byte to insert '\n' between newest and older.
            let copy_len = existing_len.min(avail - 1);
            core::ptr::copy(
                buf.as_ptr().add(head),
                buf.as_mut_ptr().add(head + 1),
                copy_len,
            );
            buf[head] = b'\n';
            total = head + 1 + copy_len;
        }
    }
    // Enforce max line count (`CONSOLE_MAX_LINES`, newest-first).
    let mut lines = 1usize;
    for idx in 0..total {
        if buf[idx] == b'\n' {
            if lines >= CONSOLE_MAX_LINES {
                total = idx;
                break;
            }
            lines += 1;
        }
    }
    ac_rt_storage_set(
        CONSOLE_KEY.as_ptr(),
        CONSOLE_KEY.len() as i32,
        buf.as_ptr(),
        total as i32,
    )
}

/// `ac_rt_console_lines(out, cap) -> i32`: read the newest-first console lines.
#[no_mangle]
pub unsafe extern "system" fn ac_rt_console_lines(out: *mut u8, cap: i32) -> i32 {
    ac_rt_storage_get(CONSOLE_KEY.as_ptr(), CONSOLE_KEY.len() as i32, out, cap)
}

/// `ac_rt_console_clear() -> i32`: clear the in-module console lines.
#[no_mangle]
pub unsafe extern "system" fn ac_rt_console_clear() -> i32 {
    ac_rt_storage_set(
        CONSOLE_KEY.as_ptr(),
        CONSOLE_KEY.len() as i32,
        core::ptr::null(),
        0,
    )
}

/// Put one `(key, value)` into the table, replacing an present entry.
/// `value` is adopted on success and freed on failure.
unsafe fn storage_apply(key: &[u8], new_value: *mut u8, value_len: usize) -> i32 {
    if let Some(index) = storage_find(key) {
        let entry = &mut STORAGE[index];
        ac_rt_own_free(entry.value);
        entry.value = new_value;
        entry.value_len = value_len;
        return 0;
    }
    if STORAGE_LEN >= STORAGE_CAP {
        ac_rt_own_free(new_value);
        return RESOURCE;
    }
    let mut actual_key = 0;
    let new_key = ac_rt_own_from_lit(key.as_ptr(), key.len() as i32, &mut actual_key);
    if actual_key < 0 {
        ac_rt_own_free(new_value);
        return actual_key;
    }
    STORAGE[STORAGE_LEN] = StorageEntry {
        key: new_key,
        key_len: actual_key as usize,
        value: new_value,
        value_len: value_len,
    };
    STORAGE_LEN += 1;
    0
}

// PLAN-1172 (AC-HOST B layer): storage writes staged inside an epoch. A
// suspend-capable entry opens the staging with its epoch; a `storage.set`
// then only records the write, and the commit applies the records in
// order. A rolled-back (suspended) attempt leaves the table untouched —
// the sweep frees the staged values, which the table never referenced.
const STAGED_CAP: usize = 64;
const EMPTY_STAGED: StagedEntry = StagedEntry {
    key: core::ptr::null_mut(),
    key_len: 0,
    value: core::ptr::null_mut(),
    value_len: 0,
};
struct StagedEntry {
    key: *mut u8,
    key_len: usize,
    value: *mut u8,
    value_len: usize,
}
static mut STAGED: [StagedEntry; STAGED_CAP] = [EMPTY_STAGED; STAGED_CAP];
static mut STAGED_LEN: usize = 0;
static mut STAGING: bool = false;

unsafe fn storage_staging_active() -> bool {
    STAGING
}

unsafe fn staged_find(key: &[u8]) -> Option<usize> {
    for index in 0..STAGED_LEN {
        let entry = &STAGED[index];
        if entry.key_len == key.len()
            && (key.is_empty() || core::slice::from_raw_parts(entry.key, entry.key_len) == key)
        {
            return Some(index);
        }
    }
    None
}

/// Record one write for the commit. The key is copied; `value` is adopted
/// (a replaced staged value stays for the epoch sweep).
unsafe fn storage_stage(key: &[u8], value: *mut u8, value_len: usize) -> i32 {
    if let Some(index) = staged_find(key) {
        // The replaced value is an allocation of this epoch: the deferred
        // free releases it at the commit, the sweep at a rollback.
        ac_rt_own_free(STAGED[index].value);
        STAGED[index].value = value;
        STAGED[index].value_len = value_len;
        return 0;
    }
    if STAGED_LEN >= STAGED_CAP {
        ac_rt_own_free(value);
        return RESOURCE;
    }
    let mut actual_key = 0;
    let key_copy = ac_rt_own_from_lit(key.as_ptr(), key.len() as i32, &mut actual_key);
    if actual_key < 0 {
        ac_rt_own_free(value);
        return actual_key;
    }
    STAGED[STAGED_LEN] = StagedEntry {
        key: key_copy,
        key_len: actual_key as usize,
        value,
        value_len,
    };
    STAGED_LEN += 1;
    0
}

/// Open the staging for one epoch.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_storage_begin() -> i32 {
    if STAGING {
        return INVALID;
    }
    STAGED_LEN = 0;
    STAGING = true;
    0
}

/// Apply every staged write, in order. The epoch is closed: a replaced
/// value is released at once.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_storage_commit() -> i32 {
    let mut result = 0;
    for index in 0..STAGED_LEN {
        let entry = &STAGED[index];
        let key = core::slice::from_raw_parts(entry.key, entry.key_len);
        // The apply adopts the staged value; on failure it freed it.
        let status = storage_apply(key, entry.value, entry.value_len);
        ac_rt_own_free(entry.key);
        if status < 0 && result == 0 {
            result = status;
        }
    }
    STAGED_LEN = 0;
    STAGING = false;
    result
}

/// Drop the staged writes (the epoch sweep frees their values).
#[no_mangle]
pub unsafe extern "system" fn mn_coll_storage_rollback() -> i32 {
    STAGED_LEN = 0;
    STAGING = false;
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_len_bytes(bits: u64) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => (*p).len as i32,
        Err(e) => e,
    }
}

/// PLAN-1142 T-04: the UTF-8 byte pointer behind a TEXT value, for the
/// text-bearing platform shim arguments (`io_write_some` takes a pointer +
/// byte-length pair). A non-TEXT word yields the null pointer so a
/// mis-typed carrier writes nothing instead of a stray address; the length
/// accessor above reports the same word's status.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_data(bits: u64) -> u64 {
    match of_kind(bits, TEXT) {
        Ok(p) => (*p).data as u64,
        Err(_) => 0,
    }
}

/// `mn_coll_str_view(bits, out) -> i32`: the borrowed view of a TEXT node —
/// `out` receives (data pointer, byte length) and nothing is allocated or
/// retained. The node stays owned by whoever holds it (the element/list), so
/// a view is valid only while that owner is untouched (the same borrowed-read
/// discipline a `StrView` has on every lane).
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_view(bits: u64, out: *mut u64) -> i32 {
    status((|| {
        let p = of_kind(bits, TEXT)?;
        if !out.is_null() {
            core::ptr::write_volatile(out, (*p).data as u64);
            core::ptr::write_volatile(out.add(1), (*p).len as u64);
        }
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_eq(lhs: u64, rhs: u64) -> i32 {
    let result = (|| {
        let a = of_kind(lhs, TEXT)?;
        let b = of_kind(rhs, TEXT)?;
        Ok(ac_text_runtime::ac_rt_text_eq(
            (*a).data,
            (*a).len as i32,
            (*b).data,
            (*b).len as i32,
        ))
    })();
    result.unwrap_or_else(|code| code)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_char_at(bits: u64, index: i32) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => ac_rt_char_at((*p).data, (*p).len as i32, index),
        Err(e) => e,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_char_from_codepoint(cp: i32) -> i32 {
    ac_rt_char_from_codepoint(cp)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_from_char(dst: *mut Cell, ch: i32) -> i32 {
    status((|| {
        let mut out = 0i32;
        let data = ac_rt_own_from_char(ch, &mut out);
        if data.is_null() {
            return Err(if out == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else if out == ac_text_runtime::ERR_INVALID_SCALAR {
                INVALID
            } else {
                RESOURCE
            });
        }
        let n = new_node(TEXT, 0, out as usize)?;
        (*n).data = data;
        (*n).len = out as usize;
        commit(dst, owner(n));
        ev_own(dst, false);
        Ok(())
    })())
}

struct DisplayBuf {
    bytes: [u8; 64],
    len: usize,
}

impl core::fmt::Write for DisplayBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let take = src.len().min(avail);
        self.bytes[self.len..self.len + take].copy_from_slice(&src[..take]);
        self.len += take;
        if take < src.len() {
            Err(core::fmt::Error)
        } else {
            Ok(())
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_display(dst: *mut Cell, bits: u64, signed: i32) -> i32 {
    status((|| {
        let mut out = 0i32;
        let data = match signed {
            0 => ac_text_runtime::ac_rt_own_display_u64(bits, &mut out),
            1 => ac_text_runtime::ac_rt_own_display_i64(bits as i64, &mut out),
            2 => ac_text_runtime::ac_rt_own_display_bool(i32::from(bits != 0), &mut out),
            3 => ac_text_runtime::ac_rt_own_display_f32(bits as u32 as i32, &mut out),
            4 => {
                let f = f64::from_bits(bits);
                if f.is_nan() {
                    ac_text_runtime::ac_rt_own_clone(b"NaN".as_ptr(), 3, &mut out)
                } else if f.is_infinite() {
                    if f > 0.0 {
                        ac_text_runtime::ac_rt_own_clone(b"Infinity".as_ptr(), 8, &mut out)
                    } else {
                        ac_text_runtime::ac_rt_own_clone(b"-Infinity".as_ptr(), 9, &mut out)
                    }
                } else {
                    let abs_f = if f < 0.0 { -f } else { f };
                    let rounded = if abs_f < 1e15 {
                        if f >= 0.0 {
                            ((f + 0.5) as i64) as f64
                        } else {
                            ((f - 0.5) as i64) as f64
                        }
                    } else {
                        f
                    };
                    let diff = if f >= rounded { f - rounded } else { rounded - f };
                    if abs_f < 1e15 && diff < 1e-9 {
                        ac_text_runtime::ac_rt_own_display_i64(rounded as i64, &mut out)
                    } else {
                        use core::fmt::Write;
                        let mut buf = DisplayBuf {
                            bytes: [0u8; 64],
                            len: 0,
                        };
                        let _ = write!(&mut buf, "{f}");
                        ac_text_runtime::ac_rt_own_clone(
                            buf.bytes.as_ptr(),
                            buf.len as i32,
                            &mut out,
                        )
                    }
                }
            }
            _ => ac_text_runtime::ac_rt_own_display_i64(bits as i64, &mut out),
        };
        if data.is_null() {
            return Err(if out == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        let node = match new_node(TEXT, 0, out as usize) {
            Ok(node) => node,
            Err(code) => {
                ac_text_runtime::ac_rt_own_free(data);
                return Err(code);
            }
        };
        (*node).data = data;
        (*node).len = out as usize;
        commit(dst, owner(node));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_slice(
    dst: *mut Cell,
    bits: u64,
    start: i32,
    end: i32,
) -> i32 {
    status((|| {
        let p = of_kind(bits, TEXT)?;
        let mut view_len = 0i32;
        let view = ac_rt_text_slice((*p).data, (*p).len as i32, start, end, &mut view_len);
        if view_len < 0 || (view_len > 0 && view.is_null()) {
            return Err(INVALID);
        }
        let mut actual = 0i32;
        let data = ac_rt_own_clone(view, view_len, &mut actual);
        if data.is_null() {
            if actual == 0 {
                // PLAN-1170 T-05: an EMPTY range answers the allocator's
                // valid-empty pair (null, 0) — a successful empty slice, the
                // same case `mn_coll_str_concat` already lands (PLAN-1045
                // T-02). It used to be reported as a resource refusal.
                let n = new_node(TEXT, 0, 0)?;
                (*n).data = core::ptr::null_mut();
                (*n).len = 0;
                commit(dst, owner(n));
                ev_own(dst, false);
                return Ok(());
            }
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        if actual != view_len {
            ac_rt_own_free(data);
            return Err(RESOURCE);
        }
        let n = new_node(TEXT, 0, actual as usize)?;
        (*n).data = data;
        (*n).len = actual as usize;
        commit(dst, owner(n));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_to_owned(dst: *mut Cell, bits: u64) -> i32 {
    status((|| {
        let source = of_kind(bits, TEXT)?;
        let copied = clone_shallow(source)?;
        commit(dst, owner(copied));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_concat(dst: *mut Cell, a: u64, b: u64) -> i32 {
    status((|| {
        let (pa, pb) = (of_kind(a, TEXT)?, of_kind(b, TEXT)?);
        let mut out = 0i32;
        let data = ac_rt_own_concat(
            (*pa).data,
            (*pa).len as i32,
            (*pb).data,
            (*pb).len as i32,
            &mut out,
        );
        if data.is_null() {
            if out == 0 {
                // PLAN-1045 T-02: `try_alloc(0)`'s valid-empty representation
                // is a null buffer with length 0 — an empty ⊕ empty concat
                // SUCCEEDS with an empty TEXT node (the owned lane's
                // negative_guard/def_pair accepts the same pair); every
                // error path writes a negative ERR_* code, so out == 0 can
                // only be this case.
                let n = new_node(TEXT, 0, 0)?;
                (*n).data = core::ptr::null_mut();
                (*n).len = 0;
                commit(dst, owner(n));
                ev_own(dst, false);
                return Ok(());
            }
            return Err(if out == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        let n = new_node(TEXT, 0, out as usize)?;
        (*n).data = data;
        (*n).len = out as usize;
        commit(dst, owner(n));
        ev_own(dst, false);
        Ok(())
    })())
}

// ---- PLAN-1170 T-05: the text scan / case / console-float surface -------
// Every helper is additive; the TEXT cell stays the only text carrier and the
// byte work rides the delivered text runtime (`ac_rt_*`), so this library's
// kernel32 import set is untouched.

/// PLAN-1170 T-05: `mn_coll_str_find(text, pattern, start) -> i32`: the
/// scalar index of the hit, `-1` for a miss, a negative status at `-2` or
/// below for invalid input (never `-1`, so hit/miss/error split). A non-TEXT
/// cell answers the ordinary negative status.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_find(text: u64, pattern: u64, start: i32) -> i32 {
    let result = (|| {
        let a = of_kind(text, TEXT)?;
        let b = of_kind(pattern, TEXT)?;
        Ok(ac_text_runtime::ac_rt_str_find(
            (*a).data,
            (*a).len as i32,
            (*b).data,
            (*b).len as i32,
            start,
        ))
    })();
    result.unwrap_or_else(|code| code)
}

/// PLAN-1170 T-05: `mn_coll_str_trim_range(bits, out_first) -> i32`: the
/// kept byte length of the space/tab/CR/LF-trimmed view (the answer) and
/// the first kept byte offset in `*out_first`; a negative status otherwise.
/// Nothing is allocated — the caller copies the kept range.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_trim_range(bits: u64, out_first: *mut i32) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => ac_text_runtime::ac_rt_trim_range((*p).data, (*p).len as i32, out_first),
        Err(e) => e,
    }
}

/// PLAN-1170 T-05: the scalar count of the trimmed view (`str.trim()` whose
/// destination is an integer slot).
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_trim_count(bits: u64) -> i32 {
    match of_kind(bits, TEXT) {
        Ok(p) => {
            let mut first = 0i32;
            let kept = ac_text_runtime::ac_rt_trim_range((*p).data, (*p).len as i32, &mut first);
            if kept < 0 {
                return kept;
            }
            ac_text_runtime::ac_rt_text_scalars((*p).data.add(first as usize), kept)
        }
        Err(e) => e,
    }
}

/// PLAN-1170 T-05: land an already owned text buffer `(data, len)` as the
/// caller's TEXT cell (the shape `mn_coll_str_slice` uses inline).
unsafe fn commit_text(dst: *mut Cell, data: *mut u8, len: i32) -> Result<(), i32> {
    if data.is_null() {
        return Err(match len {
            0 => {
                // `try_alloc(0)`: the valid-empty representation.
                let n = new_node(TEXT, 0, 0)?;
                (*n).data = core::ptr::null_mut();
                (*n).len = 0;
                commit(dst, owner(n));
                ev_own(dst, false);
                return Ok(());
            }
            ac_text_runtime::ERR_CANCELLED => CANCELLED,
            ac_text_runtime::ERR_INVALID_UTF8
            | ac_text_runtime::ERR_INVALID_SCALAR
            | ac_text_runtime::ERR_LEN_NEGATIVE => INVALID,
            _ => RESOURCE,
        });
    }
    if len < 0 {
        ac_text_runtime::ac_rt_own_free(data);
        return Err(RESOURCE);
    }
    let n = match new_node(TEXT, 0, len as usize) {
        Ok(n) => n,
        Err(code) => {
            ac_text_runtime::ac_rt_own_free(data);
            return Err(code);
        }
    };
    (*n).data = data;
    (*n).len = len as usize;
    commit(dst, owner(n));
    ev_own(dst, false);
    Ok(())
}

/// PLAN-1170 T-05: `mn_coll_str_trim(dst, bits) -> i32`: `str.trim()` as an
/// owned text (a copy of the kept range; the source keeps its owner).
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_trim(dst: *mut Cell, bits: u64) -> i32 {
    status((|| {
        let p = of_kind(bits, TEXT)?;
        let mut first = 0i32;
        let kept = ac_text_runtime::ac_rt_trim_range((*p).data, (*p).len as i32, &mut first);
        if kept < 0 {
            return Err(INVALID);
        }
        let mut actual = 0i32;
        // An empty node keeps a null buffer: never offset it (not even by 0).
        let start = if first == 0 {
            (*p).data
        } else {
            (*p).data.add(first as usize)
        };
        let data = ac_text_runtime::ac_rt_own_clone(start, kept, &mut actual);
        commit_text(dst, data, actual)
    })())
}

/// PLAN-1170 T-05: `mn_coll_str_upper(dst, bits) -> i32`: `str.to_upper()`
/// as an owned text (the full Unicode uppercase mapping of the text
/// runtime's `av.text.case/1` table).
#[no_mangle]
pub unsafe extern "system" fn mn_coll_str_upper(dst: *mut Cell, bits: u64) -> i32 {
    status((|| {
        let p = of_kind(bits, TEXT)?;
        let mut out = 0i32;
        let data = ac_text_runtime::ac_rt_own_upper((*p).data, (*p).len as i32, &mut out);
        commit_text(dst, data, out)
    })())
}

/// PLAN-1170 T-05: `mn_coll_console_f64(stream, bits) -> i32`: print the
/// f64 whose IEEE bits are `bits` under AV's console rule (NaN/Infinity,
/// whole numbers as integers, otherwise Rust's shortest form) plus one LF.
#[no_mangle]
pub extern "system" fn mn_coll_console_f64(stream: i32, bits: i64) -> i32 {
    let mut buf = [0u8; 400];
    match ac_text_runtime::console_into(false, bits as u64, &mut buf) {
        Some(n) => {
            console_write(stream, &buf[..n]);
            console_write(stream, b"\n");
            0
        }
        None => RESOURCE,
    }
}

/// PLAN-1170 T-05: `mn_coll_console_f32(stream, bits) -> i32`: the f32 twin
/// (the rule's constants are the f32 ones: `1e-9f32`, `1e15f32`).
#[no_mangle]
pub extern "system" fn mn_coll_console_f32(stream: i32, bits: i32) -> i32 {
    let mut buf = [0u8; 400];
    match ac_text_runtime::console_into(true, bits as u32 as u64, &mut buf) {
        Some(n) => {
            console_write(stream, &buf[..n]);
            console_write(stream, b"\n");
            0
        }
        None => RESOURCE,
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_record_new(dst: *mut Cell, count: u64) -> i32 {
    status((|| {
        let p = new_node(
            RECORD,
            count as usize,
            (count as usize).checked_mul(16).ok_or(RESOURCE)?,
        )?;
        (*p).len = count as usize;
        commit(dst, owner(p));
        ev_own(dst, false);
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_record_put(bits: u64, index: u64, src: *mut Cell) -> i32 {
    status((|| {
        let p = of_kind(bits, RECORD)?;
        if index as usize >= (*p).len {
            return Err(INDEX);
        }
        let value = read(src);
        validate(value)?;
        reject_value_cycle(value, p)?;
        commit((*p).data.cast::<Cell>().add(index as usize), take(src));
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_field_get(dst: *mut Cell, bits: u64, index: u64) -> i32 {
    status((|| {
        let p = of_kind(bits, RECORD)?;
        if index as usize >= (*p).len {
            return Err(INDEX);
        }
        let c = read((*p).data.cast::<Cell>().add(index as usize));
        retain(c)?;
        commit(dst, c);
        ev_own(dst, true);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_new(dst: *mut Cell, cap: u64) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        if cap as usize > LIST_CAP {
            return Err(RESOURCE);
        }
        let p = new_node(
            LIST,
            cap as usize,
            (cap as usize).checked_mul(16).ok_or(RESOURCE)?,
        )?;
        commit(dst, owner(p));
        ev_own(dst, false);
        Ok(())
    })())
}
/// PLAN-1357: seal a freshly built list node as a fixed-length array.
/// Called by the native `ARRAY_NEW` lowering after its construction inserts.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_array_seal(bits: u64) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, LIST)?;
        (*p).fixed = true;
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_len(bits: u64) -> i32 {
    match of_kind(bits, LIST) {
        Ok(p) => (*p).len as i32,
        Err(e) => e,
    }
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_insert(bits: u64, index: i32, src: *mut Cell) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, LIST)?;
        if (*p).fixed {
            return Err(INDEX);
        }
        if index < 0 || index as usize > (*p).len {
            return Err(INDEX);
        }
        if (*p).len >= LIST_CAP {
            return Err(RESOURCE);
        }
        let input = read(src);
        if input.owned == 1 {
            node(input.bits)?;
        } else if input.owned != 0 {
            return Err(INVALID);
        }
        reject_value_cycle(input, p)?;
        // Admission of bounded data work precedes mutation, keeping cancellation
        // atomic even when capacity growth and a shift are both required.
        let work = (*p).len - index as usize + 1 + if (*p).len == (*p).cap { (*p).len } else { 0 };
        if poll(work as u64) != 0 {
            return Err(CANCELLED);
        }
        if (*p).len == (*p).cap {
            let cap = (*p)
                .cap
                .max(1)
                .checked_mul(2)
                .ok_or(RESOURCE)?
                .min(LIST_CAP);
            let new_cells = cap.checked_mul(16).ok_or(RESOURCE)?;
            let new_gens = cap.checked_mul(8).ok_or(RESOURCE)?;
            let old_cells = (*p).cap * 16;
            let old_gens = (*p).cap * 8;
            // Charge the real simultaneous old + new allocation, not just its delta.
            precheck(new_cells + new_gens, new_cells + new_gens)?;
            let buffer = allocate(new_cells + new_gens, SEAM_GROW)?;
            charge(new_cells + new_gens, new_cells + new_gens);
            if (*p).len > 0 {
                ac_text_runtime::memcpy(buffer.cast(), (*p).data.cast(), (*p).len * 16);
                ac_text_runtime::memcpy(buffer.add(new_cells).cast(), (*p).gens.cast(), (*p).len * 8);
            }
            free((*p).data);
            uncharge(old_cells + old_gens, old_cells + old_gens);
            (*p).data = buffer;
            (*p).gens = buffer.add(new_cells).cast();
            (*p).cap = cap;
            (*p).bytes += new_cells + new_gens - old_cells - old_gens;
            (*p).guest += new_cells + new_gens - old_cells - old_gens;
        }
        let data = (*p).data.cast::<Cell>();
        for i in (index as usize..(*p).len).rev() {
            write(data.add(i + 1), read(data.add(i)));
            write((*p).gens.add(i + 1), read((*p).gens.add(i)));
        }
        write(data.add(index as usize), take(src));
        write((*p).gens.add(index as usize), 0);
        (*p).len += 1;
        // PLAN-923: a structural change retires every minted place.
        (*p).epoch = (*p).epoch.wrapping_add(1);
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_get(dst: *mut Cell, bits: u64, index: i32) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, LIST)?;
        if index < 0 || index as usize >= (*p).len {
            return Err(INDEX);
        }
        let c = read((*p).data.cast::<Cell>().add(index as usize));
        // The verified caller only requests Copy elements. A pure record is
        // physically an immutable node, so its value copy retains that node.
        retain(c)?;
        commit(dst, c);
        Ok(())
    })())
}

/// Transient projection base, valid only while the verified list root lives.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_peek(dst: *mut Cell, bits: u64, index: i32) -> i32 {
    status((|| {
        let p = of_kind(bits, LIST)?;
        if index < 0 || index as usize >= (*p).len {
            return Err(INDEX);
        }
        let c = read((*p).data.cast::<Cell>().add(index as usize));
        commit(
            dst,
            Cell {
                bits: c.bits,
                owned: 0,
            },
        );
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_remove(dst: *mut Cell, bits: u64, index: i32) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, LIST)?;
        if (*p).fixed {
            return Err(INDEX);
        }
        if index < 0 || index as usize >= (*p).len {
            return Err(INDEX);
        }
        if poll(((*p).len - index as usize) as u64) != 0 {
            return Err(CANCELLED);
        }
        let data = (*p).data.cast::<Cell>();
        let c = read(data.add(index as usize));
        for i in index as usize + 1..(*p).len {
            write(data.add(i - 1), read(data.add(i)));
            write((*p).gens.add(i - 1), read((*p).gens.add(i)));
        }
        (*p).len -= 1;
        write(data.add((*p).len), EMPTY);
        write((*p).gens.add((*p).len), 0);
        commit(dst, c);
        ev_own(dst, true);
        // PLAN-923: a structural change retires every minted place.
        (*p).epoch = (*p).epoch.wrapping_add(1);
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_list_set(bits: u64, index: i32, src: *mut Cell) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, LIST)?;
        if index < 0 || index as usize >= (*p).len {
            return Err(INDEX);
        }
        if (*src).owned == 1 {
            node((*src).bits)?;
        } else if (*src).owned != 0 {
            return Err(INVALID);
        }
        reject_value_cycle(read(src), p)?;
        commit((*p).data.cast::<Cell>().add(index as usize), take(src));
        // PLAN-923: an in-place replacement bumps the element generation —
        // the element's own places (and every sibling minted before the
        // replacement) go stale; other elements stay legal.
        (*p).gens
            .add(index as usize)
            .write(read((*p).gens.add(index as usize)) + 1);
        Ok(())
    })())
}

// ---- PLAN-923: checked List places (V-04/V-05) -----------------------------
//
// A place token is a registered snapshot (list handle + buffer identity +
// structural epoch + element index + element generation). Every access
// re-validates against the live node registry BEFORE touching the buffer:
// a stale token traps `STALE` with zero buffer reads, never a dangling
// dereference.

fn find_place(bits: u64) -> Result<*mut PlaceToken, i32> {
    let mut p = state().place_head;
    while !p.is_null() {
        if p as u64 == bits {
            return Ok(p);
        }
        p = unsafe { (*p).next };
    }
    Err(INVALID)
}

fn release_place(t: *mut PlaceToken) {
    if t.is_null() {
        return;
    }
    let mut p = state().place_head;
    let mut prev: *mut PlaceToken = null_mut();
    while !p.is_null() {
        if p == t {
            if prev.is_null() {
                state().place_head = unsafe { (*p).next };
            } else {
                unsafe {
                    (*prev).next = (*p).next;
                }
            }
            unsafe {
                free(p.cast());
            }
            uncharge(core::mem::size_of::<PlaceToken>(), 0);
            return;
        }
        prev = p;
        p = unsafe { (*p).next };
    }
}

/// Registry re-validation precedes ANY buffer dereference. A dead list, a
/// replaced buffer, a structural epoch change or an element replacement all
/// refuse with STALE before any element read/write.
unsafe fn validate_place(t: *mut PlaceToken) -> Result<(), i32> {
    let list = node((*t).list as u64).map_err(|_| STALE)?;
    if (*list).kind != LIST {
        return Err(INVALID);
    }
    if (*list).data != (*t).data || (*list).epoch != (*t).epoch {
        return Err(STALE);
    }
    if (*t).index >= (*list).len {
        return Err(STALE);
    }
    if read((*list).gens.add((*t).index)) != (*t).elem_gen {
        return Err(STALE);
    }
    Ok(())
}

/// MINT_LIST_PLACE: snapshot `list[index]` into the place slot `dst`.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_place_mint(
    dst: *mut Cell,
    list_bits: u64,
    index: i32,
) -> i32 {
    status((|| {
        let p = of_kind(list_bits, LIST)?;
        if index < 0 || index as usize >= (*p).len {
            return Err(INDEX);
        }
        let size = core::mem::size_of::<PlaceToken>();
        precheck(size, 0)?;
        let t = allocate(size, SEAM_TOKEN)?.cast::<PlaceToken>();
        charge(size, 0);
        let id = {
            let s = state();
            s.next_place_id += 1;
            s.next_place_id
        };
        write(
            t,
            PlaceToken {
                next: state().place_head,
                id,
                list: p,
                data: (*p).data,
                epoch: (*p).epoch,
                index: index as usize,
                elem_gen: read((*p).gens.add(index as usize)),
            },
        );
        state().place_head = t;
        commit(
            dst,
            Cell {
                bits: t as u64,
                owned: PLACE_MARK,
            },
        );
        Ok(())
    })())
}

/// PLACE_GET: read through a checked place. The aggregates profile also
/// admits owned elements into a temporary. That cell needs its own reference.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_place_get(dst: *mut Cell, place_bits: u64) -> i32 {
    status((|| {
        let t = find_place(place_bits)?;
        validate_place(t)?;
        let c = read(
            (*t).list
                .as_ref()
                .unwrap()
                .data
                .cast::<Cell>()
                .add((*t).index),
        );
        retain(c)?;
        commit(dst, c);
        Ok(())
    })())
}

/// PLACE_SET: replace the element a place refers to; the replacement bumps
/// the element generation (retiring this place and every sibling minted
/// before it) and retires this token.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_place_set(place: *mut Cell, value: *mut Cell) -> i32 {
    status((|| {
        let t = find_place((*place).bits)?;
        validate_place(t)?;
        let p = (*t).list;
        let v = read(value);
        if v.owned == 1 {
            node(v.bits)?;
        } else if v.owned != 0 {
            return Err(INVALID);
        }
        reject_value_cycle(v, p)?;
        commit(p.as_ref().unwrap().data.cast::<Cell>().add((*t).index), v);
        let gen = read((*p).gens.add((*t).index)) + 1;
        write((*p).gens.add((*t).index), gen);
        release_place(t);
        write(place, EMPTY);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_variant_pack(
    dst: *mut Cell,
    disc: u64,
    payload: *mut Cell,
) -> i32 {
    status((|| {
        if !payload.is_null() {
            validate(read(payload))?;
        }
        let p = new_node(TAGGED, 0, 16)?;
        (*p).disc = disc as u32;
        if !payload.is_null() {
            (*p).payload = take(payload);
        }
        commit(dst, owner(p));
        ev_own(dst, false);
        Ok(())
    })())
}

/// Box the value with its exact emitted type identity. The source retains
/// its original owner and replacing the destination is a single commit.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_dyn_pack(
    dst: *mut Cell,
    src: *const Cell,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
) -> i32 {
    status((|| {
        let value = read(src);
        validate(value)?;
        let boxed = new_node(DYNAMIC, 0, 16)?;
        if let Err(error) = retain(value) {
            release(owner(boxed));
            return Err(error);
        }
        write((*boxed).data.cast::<[u64; 4]>(), [a, b, c, d]);
        (*boxed).payload = value;
        commit(dst, owner(boxed));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_dyn_is(bits: u64, a: u64, b: u64, c: u64, d: u64) -> i32 {
    let node = match of_kind(bits, DYNAMIC) {
        Ok(node) => node,
        Err(error) => return error,
    };
    i32::from(read((*node).data.cast::<[u64; 4]>()) == [a, b, c, d])
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_dyn_take(
    dst: *mut Cell,
    bits: u64,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
) -> i32 {
    status((|| {
        let mut cur_bits = bits;
        let mut depth = 0usize;
        let node = loop {
            let n = of_kind(cur_bits, DYNAMIC)?;
            if read((*n).data.cast::<[u64; 4]>()) == [a, b, c, d] {
                break n;
            }
            if (*n).payload.owned == 1 && of_kind((*n).payload.bits, DYNAMIC).is_ok() {
                depth += 1;
                if depth >= 256 {
                    return Err(OBJECT_CYCLE);
                }
                cur_bits = (*n).payload.bits;
                continue;
            }
            state().last_trap_kind = TRAP_KIND_DYN_TYPE;
            return Err(DYN_TYPE);
        };
        let value = (*node).payload;
        retain(value)?;
        commit(dst, value);
        ev_own(dst, true);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_retain_handle(dst: *mut Cell, bits: u64) -> i32 {
    status((|| {
        if bits == 0 {
            commit(dst, Cell { bits: 0, owned: 0 });
            return Ok(());
        }
        node(bits)?;
        let cell = Cell { bits, owned: 1 };
        retain(cell)?;
        commit(dst, cell);
        ev_own(dst, true);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_dyn_take_object(dst: *mut Cell, bits: u64) -> i32 {
    status((|| {
        let object = object_node(bits)?;
        let cell = owner(object);
        retain(cell)?;
        commit(dst, cell);
        ev_own(dst, true);
        Ok(())
    })())
}

/// Keys carry a separate fixed tag (text=1, I32=2, Bool=3).
#[repr(C)]
#[derive(Clone, Copy)]
struct ObjectEntry {
    key: Cell,
    value: Cell,
    tag: u64,
    value_type: [u64; 4],
}

fn object_node(bits: u64) -> Result<*mut Node, i32> {
    let mut cur = bits;
    let mut depth = 0usize;
    loop {
        let candidate = node(cur)?;
        unsafe {
            match (*candidate).kind {
                OBJECT => return Ok(candidate),
                DYNAMIC if (*candidate).payload.owned == 1 => {
                    depth += 1;
                    if depth >= 256 {
                        return Err(OBJECT_CYCLE);
                    }
                    cur = (*candidate).payload.bits;
                }
                _ => return Err(INVALID),
            }
        }
    }
}

unsafe fn same_object_key(left: Cell, right: Cell, tag: u64) -> Result<bool, i32> {
    match tag {
        1 => {
            let a = of_kind(left.bits, TEXT)?;
            let b = of_kind(right.bits, TEXT)?;
            if (*a).len != (*b).len {
                return Ok(false);
            }
            if poll((*a).len as u64) != 0 {
                return Err(CANCELLED);
            }
            for i in 0..(*a).len {
                if *(*a).data.add(i) != *(*b).data.add(i) {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        2 if left.owned == 0 && right.owned == 0 => Ok(left.bits as u32 == right.bits as u32),
        3 if left.owned == 0 && right.owned == 0 && left.bits <= 1 && right.bits <= 1 => {
            Ok(left.bits == right.bits)
        }
        _ => Err(INVALID),
    }
}

unsafe fn object_index(object: *mut Node, tag: u64, key: Cell) -> Result<Option<usize>, i32> {
    let entries = (*object).data.cast::<ObjectEntry>();
    // Validate even when the object is empty.
    same_object_key(key, key, tag)?;
    for index in 0..(*object).len {
        if poll(1) != 0 {
            return Err(CANCELLED);
        }
        let entry = read(entries.add(index));
        if tag == entry.tag && same_object_key(entry.key, key, tag)? {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

unsafe fn value_children(node: *mut Node) -> usize {
    match (*node).kind {
        RECORD | LIST | CLOSURE | OBJECT => (*node).len,
        DYNAMIC => 1,
        TAGGED if !(*node).moved => 1,
        _ => 0,
    }
}

unsafe fn value_child(node: *mut Node, index: usize) -> Cell {
    match (*node).kind {
        DYNAMIC | TAGGED => (*node).payload,
        OBJECT => (*(*node).data.cast::<ObjectEntry>().add(index)).value,
        _ => read((*node).data.cast::<Cell>().add(index)),
    }
}

/// Use the idle intrusive link as a bounded traversal queue. No ownership
/// changes, re-entry or allocations occur while the queue is linked. A
/// cleanup walk clears the marks even when a lookup or cancellation fails.
#[inline(always)]
unsafe fn reject_value_cycle(value: Cell, target: *mut Node) -> Result<(), i32> {
    if value.owned == 0 || state().graph_cells == 0 {
        return Ok(());
    }
    reject_value_cycle_slow(value, target)
}

#[inline(never)]
unsafe fn reject_value_cycle_slow(value: Cell, target: *mut Node) -> Result<(), i32> {
    let head = node(value.bits)?;
    let end = core::ptr::dangling_mut::<Node>();
    (*head).drop_next = end;
    let mut tail = head;
    let mut current = head;
    let result = (|| {
        while current != end {
            if current == target {
                return Err(OBJECT_CYCLE);
            }
            if poll(1) != 0 {
                return Err(CANCELLED);
            }
            for index in 0..value_children(current) {
                if poll(1) != 0 {
                    return Err(CANCELLED);
                }
                let child = value_child(current, index);
                if child.owned != 1 {
                    continue;
                }
                let child = node(child.bits)?;
                if (*child).drop_next.is_null() {
                    (*child).drop_next = end;
                    (*tail).drop_next = child;
                    tail = child;
                }
            }
            current = (*current).drop_next;
        }
        Ok(())
    })();
    let mut current = head;
    while current != end {
        let next = (*current).drop_next;
        (*current).drop_next = null_mut();
        current = next;
    }
    result
}

unsafe fn grow_object(object: *mut Node) -> Result<(), i32> {
    let old_cap = (*object).cap;
    let new_cap = old_cap.max(1).checked_mul(2).ok_or(RESOURCE)?;
    let word = core::mem::size_of::<ObjectEntry>();
    let old_size = old_cap * word;
    let new_size = new_cap.checked_mul(word).ok_or(RESOURCE)?;
    if poll((*object).len as u64) != 0 {
        return Err(CANCELLED);
    }
    precheck(new_size, new_size)?;
    let buffer = allocate(new_size, SEAM_GROW)?;
    charge(new_size, new_size);
    for index in 0..(*object).len {
        write(
            buffer.cast::<ObjectEntry>().add(index),
            read((*object).data.cast::<ObjectEntry>().add(index)),
        );
    }
    free((*object).data);
    uncharge(old_size, old_size);
    (*object).data = buffer;
    (*object).cap = new_cap;
    (*object).bytes += new_size - old_size;
    (*object).guest += new_size - old_size;
    Ok(())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_object_new(dst: *mut Cell) -> i32 {
    status((|| {
        let object = new_node(OBJECT, 0, 0)?;
        commit(dst, owner(object));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_object_get(
    dst: *mut Cell,
    bits: u64,
    key: *const Cell,
    tag: u64,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    // PLAN-1190 (041 dock-layout): an OPAQUE `Dyn` destination accepts any
    // boxed entry (the top of the dynamic lattice), exactly like the
    // interpreter's `Value::Dyn` read; a typed destination keeps the exact
    // descriptor check below.
    allow_dyn: u64,
) -> i32 {
    status((|| {
        // PLAN-1190 (041 dock-layout): the AGE face models `dynList[i]` as an
        // object read with an i32 key (`check_object_key`); a LIST node with
        // an integer key is the list index it means. Bounds and the element
        // descriptor check keep the same discipline as `mn_coll_list_get`.
        let object = match object_node(bits) {
            Ok(object) => object,
            Err(error) => {
                let key_cell = read(key);
                let list = match of_kind(bits, LIST) {
                    Ok(list) => Some(list),
                    // A boxed list (a parsed JSON array) names the LIST node
                    // through its DYNAMIC payload, exactly like `object_node`.
                    Err(_) => of_kind(bits, DYNAMIC)
                        .ok()
                        .and_then(|dyn_node| of_kind((*dyn_node).payload.bits, LIST).ok()),
                };
                let Some(list) = list else {
                    return Err(error);
                };
                // Only an OPAQUE `Dyn` destination takes a list element this
                // way; a typed destination keeps the descriptor check (its
                // producer crosses through DYN_TAKE, which materializes).
                if tag != 2 || key_cell.owned != 0 || allow_dyn == 0 {
                    return Err(error);
                }
                let index = key_cell.bits as u32 as i32;
                if index < 0 || index as usize >= (*list).len {
                    state().last_trap_kind = TRAP_KIND_OBJECT_MISSING;
                    return Err(OBJECT_MISSING);
                }
                let element = read((*list).data.cast::<Cell>().add(index as usize));
                if element.owned == 1 {
                    retain(element)?;
                }
                commit(dst, element);
                ev_own(dst, true);
                return Ok(());
            }
        };
        let index = match object_index(object, tag, read(key))? {
            Some(i) => i,
            None => {
                state().last_trap_kind = TRAP_KIND_OBJECT_MISSING;
                return Err(OBJECT_MISSING);
            }
        };
        let entry = read((*object).data.cast::<ObjectEntry>().add(index));
        if entry.value_type != [a, b, c, d] {
            if allow_dyn == 0 {
                state().last_trap_kind = TRAP_KIND_DYN_TYPE;
                return Err(DYN_TYPE);
            }
            let already_dyn =
                entry.value.owned == 1 && of_kind(entry.value.bits, DYNAMIC).is_ok();
            if !already_dyn {
                let boxed = new_node(DYNAMIC, 0, 16)?;
                if let Err(error) = retain(entry.value) {
                    release(owner(boxed));
                    return Err(error);
                }
                write((*boxed).data.cast::<[u64; 4]>(), entry.value_type);
                (*boxed).payload = entry.value;
                commit(dst, owner(boxed));
                ev_own(dst, false);
                return Ok(());
            }
        }
        let value = entry.value;
        retain(value)?;
        commit(dst, value);
        ev_own(dst, true);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_object_set(
    bits: u64,
    key: *const Cell,
    tag: u64,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    value: *const Cell,
    initializing: u64,
) -> i32 {
    status((|| {
        let object = object_node(bits)?;
        let key = read(key);
        let key = if tag == 1 {
            owner(of_kind(key.bits, TEXT)?)
        } else {
            key
        };
        let value = read(value);
        validate(value)?;
        reject_value_cycle(value, object)?;
        if let Some(index) = object_index(object, tag, key)? {
            if initializing != 0 {
                return Err(OBJECT_DUPLICATE);
            }
            retain(value)?;
            let entry = (*object).data.cast::<ObjectEntry>().add(index);
            let old = (*entry).value;
            (*entry).value = value;
            (*entry).value_type = [a, b, c, d];
            release(old);
            return Ok(());
        }

        retain(key)?;
        if let Err(error) = retain(value) {
            release(key);
            return Err(error);
        }
        if (*object).len == (*object).cap {
            if let Err(error) = grow_object(object) {
                release(value);
                release(key);
                return Err(error);
            }
        }
        write(
            (*object).data.cast::<ObjectEntry>().add((*object).len),
            ObjectEntry {
                key,
                value,
                tag,
                value_type: [a, b, c, d],
            },
        );
        (*object).len += 1;
        Ok(())
    })())
}

/// Clone only one node's storage. Child owning cells start empty until the
/// explicit work stack attaches their clones; every partial tree is droppable.
unsafe fn clone_shallow(source: *mut Node) -> Result<*mut Node, i32> {
    if poll(1) != 0 {
        return Err(CANCELLED);
    }
    let dest = new_node((*source).kind, (*source).cap, (*source).guest)?;
    (*dest).type_fp = (*source).type_fp;
    (*dest).type_bound = (*source).type_bound;
    (*dest).len = (*source).len;
    (*dest).disc = (*source).disc;
    (*dest).moved = (*source).moved;
    if (*source).kind == TEXT {
        let mut length = 0;
        let data = ac_rt_own_clone((*source).data, (*source).len as i32, &mut length);
        if length < 0 {
            release(owner(dest));
            return Err(if length == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        (*dest).data = data;
    }
    Ok(dest)
}

// ---- PLAN-924: closure environments --------------------------------------
//
// CreateClosure is a two-phase transaction over an UNPUBLISHED staging
// node: prepare (S9 block), stage every fallible capture (retained share
// for moves — the source keeps its destructor right until the emitted
// post-commit drop; deep clone for clones), then an infallible commit that
// links the env into the registry and publishes the closure value. Any
// staging failure discards in reverse order with zero allocation; sources,
// old closures and generations stay valid.

unsafe fn env_fields(p: *mut Node) -> *mut Cell {
    (*p).data.cast::<Cell>()
}
unsafe fn env_prepare_inner(
    len: usize,
    code_ptr: u64,
    sig_id: u64,
    owner_id: u64,
) -> Result<*mut Node, i32> {
    if len > 4096 {
        return Err(INVALID);
    }
    let cell_bytes = len
        .checked_mul(core::mem::size_of::<Cell>())
        .ok_or(RESOURCE)?;
    let bytes = core::mem::size_of::<Node>()
        .checked_add(cell_bytes)
        .ok_or(RESOURCE)?;
    precheck(bytes, 0)?;
    let p = allocate(bytes, SEAM_ENVNODE)?.cast::<Node>();
    write(
        p,
        Node {
            type_fp: [code_ptr, sig_id, owner_id, 0],
            type_bound: false,
            prev: null_mut(),
            next: null_mut(),
            drop_next: null_mut(),
            refs: 0,
            kind: CLOSURE,
            disc: 0,
            moved: false,
            len,
            cap: len,
            data: p.add(1).cast(),
            payload: EMPTY,
            bytes,
            guest: 0,
            id: 0,
            epoch: 0,
            gens: null_mut(),
            fixed: false,
        },
    );
    for i in 0..len {
        write(env_fields(p).add(i), EMPTY);
    }
    charge(bytes, 0);
    Ok(p)
}
/// Staged move capture: the field takes a RETAINED share; the source's
/// destructor right survives until the emitted post-commit `mn_coll_drop`
/// kills it, so a failed transaction leaves the source fully intact.
unsafe fn env_stage_move(prep: *mut Node, index: usize, src: *const Cell) -> Result<(), i32> {
    if index >= (*prep).len {
        return Err(INVALID);
    }
    let c = read(src);
    validate(c)?;
    if c.owned == 1 {
        retain(c)?;
    }
    write(env_fields(prep).add(index), c);
    Ok(())
}
/// Staged clone capture: a fresh independent owner lands in the field; every
/// fallible allocation happens here, before any commit.
unsafe fn env_stage_clone(prep: *mut Node, index: usize, src: *const Cell) -> Result<(), i32> {
    if index >= (*prep).len {
        return Err(INVALID);
    }
    let c = read(src);
    validate(c)?;
    let fresh = clone_value(c)?;
    write(env_fields(prep).add(index), fresh);
    Ok(())
}
/// Reverse-order, allocation-free rollback of a failed staging.
unsafe fn env_discard_inner(prep: *mut Node) {
    for i in (0..(*prep).len).rev() {
        release(read(env_fields(prep).add(i)));
    }
    uncharge((*prep).bytes, 0);
    free(prep.cast());
}
/// Publish a fully staged env as the closure value: link into the registry,
/// own with refs=1. Infallible by construction.
unsafe fn env_publish(prep: *mut Node) -> Result<Cell, i32> {
    let s = state();
    (*prep).next = s.head;
    if !s.head.is_null() {
        (*s.head).prev = prep;
    }
    s.head = prep;
    node_table_insert(prep);
    (*prep).refs = 1;
    s.next_node_id += 1;
    (*prep).id = s.next_node_id;
    s.nodes += 1;
    s.allocs += 1;
    Ok(owner(prep))
}
/// Deep-copy one environment (explicit `Closure.clone`): fresh node, every
/// owned field deep-cloned two-phase; never a second handle over one env.
unsafe fn clone_env(root: *mut Node) -> Result<Cell, i32> {
    let prep = env_prepare_inner(
        (*root).len,
        (*root).type_fp[0],
        (*root).type_fp[1],
        (*root).type_fp[2],
    )?;
    for i in 0..(*root).len {
        if let Err(e) = env_stage_clone(prep, i, env_fields(root).add(i)) {
            env_discard_inner(prep);
            return Err(e);
        }
    }
    env_publish(prep)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_prepare(
    out_prep: *mut u64,
    len: u64,
    code_ptr: u64,
    sig_id: u64,
    owner_id: u64,
) -> i32 {
    let _g = RtGuard::enter();
    match env_prepare_inner(len as usize, code_ptr, sig_id, owner_id) {
        Ok(p) => {
            write(out_prep, p as u64);
            0
        }
        // The named error code flows to the caller's guard — an injected
        // S9 failure traps INJECTED(25), a real budget refusal 22; neither
        // collapses into the generic null path.
        Err(e) => e,
    }
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_stage_move(
    prep: u64,
    index: u64,
    src: *const Cell,
) -> i32 {
    let _g = RtGuard::enter();
    status(env_stage_move(prep as *mut Node, index as usize, src))
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_stage_share(
    prep: u64,
    index: u64,
    src: *const Cell,
) -> i32 {
    let _g = RtGuard::enter();
    status(env_stage_move(prep as *mut Node, index as usize, src))
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_stage_clone(
    prep: u64,
    index: u64,
    src: *const Cell,
) -> i32 {
    let _g = RtGuard::enter();
    status(env_stage_clone(prep as *mut Node, index as usize, src))
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_discard(prep: u64) {
    let _g = RtGuard::enter();
    env_discard_inner(prep as *mut Node)
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_commit(dst: *mut Cell, prep: u64) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let value = env_publish(prep as *mut Node)?;
        commit(dst, value);
        ev_own(dst, false);
        Ok(())
    })())
}
/// ENV_GET: one capture-order field as a handle share — the env retains
/// ownership; Copy fields (owned=0) copy their bits.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_get(dst: *mut Cell, bits: u64, field: u64) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let p = of_kind(bits, CLOSURE)?;
        let i = field as usize;
        if i >= (*p).len {
            return Err(INVALID);
        }
        let c = read(env_fields(p).add(i));
        if c.owned == 1 {
            retain(c)?;
        }
        commit(dst, c);
        ev_own(dst, true);
        Ok(())
    })())
}
/// Pre-dispatch admission for CALL_CLOSURE: registry lookup precedes any
/// dereference (foreign/stale handles refuse), then the static signature
/// identity must match the call site's expectation. A refused target never
/// reaches the machine call, so the accepted-dispatch count stays 0. The
/// returned pointer is the callee bound into THIS linked image.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_closure_target(bits: u64, sig_id: u64) -> u64 {
    let _g = RtGuard::enter();
    let Ok(p) = of_kind(bits, CLOSURE) else {
        line(b"MN-COLL-CLOSURE refusal=", 1);
        return 0;
    };
    if (*p).type_fp[1] != sig_id {
        line(b"MN-COLL-CLOSURE refusal=", 2);
        return 0;
    }
    (*p).epoch += 1;
    (*p).type_fp[0]
}
unsafe fn env_pin_inner(bits: u64) -> i32 {
    status((|| {
        let p = of_kind(bits, CLOSURE)?;
        (*p).disc = (*p).disc.checked_add(1).ok_or(RESOURCE)? as u32;
        Ok(())
    })())
}
unsafe fn env_unpin_inner(bits: u64) -> i32 {
    status((|| {
        let p = of_kind(bits, CLOSURE)?;
        if (*p).disc == 0 {
            return Err(INVALID);
        }
        (*p).disc -= 1;
        if (*p).disc == 0 && (*p).moved && (*p).refs == 0 {
            detach(p);
            let mut stack = p;
            (*p).drop_next = null_mut();
            drain_drop_stack(&mut stack);
        }
        Ok(())
    })())
}
/// Body-prologue pin: the environment outlives its last closure owner for
/// the duration of an in-flight call; the matching unpin finalizes a parked
/// env.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_pin(bits: u64) -> i32 {
    let _g = RtGuard::enter();
    env_pin_inner(bits)
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_env_unpin(bits: u64) -> i32 {
    let _g = RtGuard::enter();
    env_unpin_inner(bits)
}

#[repr(C)]
struct CloneWork {
    next: *mut CloneWork,
    source: *mut Node,
    dest: *mut Node,
    index: usize,
}

unsafe fn clone_child(p: *mut Node, index: usize) -> *mut Cell {
    if (*p).kind == TAGGED {
        core::ptr::addr_of_mut!((*p).payload)
    } else {
        (*p).data.cast::<Cell>().add(index)
    }
}
unsafe fn child_count(p: *mut Node) -> usize {
    match (*p).kind {
        LIST | RECORD => (*p).len,
        TAGGED if !(*p).moved => 1,
        _ => 0,
    }
}
unsafe fn push_clone_work(
    stack: &mut *mut CloneWork,
    source: *mut Node,
    dest: *mut Node,
) -> Result<(), i32> {
    if child_count(source) == 0 {
        return Ok(());
    }
    let size = core::mem::size_of::<CloneWork>();
    precheck(size, 0)?;
    let work = allocate(size, SEAM_CLONEWORK)?.cast::<CloneWork>();
    charge(size, 0);
    write(
        work,
        CloneWork {
            next: *stack,
            source,
            dest,
            index: 0,
        },
    );
    *stack = work;
    Ok(())
}
unsafe fn pop_clone_work(stack: &mut *mut CloneWork) {
    let old = *stack;
    *stack = (*old).next;
    free(old.cast());
    uncharge(core::mem::size_of::<CloneWork>(), 0);
}

/// PLAN-924: the deep-clone core shared by `mn_coll_clone` (record/list/
/// variant/text owners), staged clone captures and environment clones:
/// shallow copy + explicit work stack, cancellation polled, partial trees
/// released on failure.
unsafe fn clone_value(input: Cell) -> Result<Cell, i32> {
    if input.owned == 0 {
        return Ok(input);
    }
    let root = node(input.bits)?;
    if (*root).kind == FOREIGN_HANDLE {
        return Err(INVALID);
    }
    if matches!((*root).kind, DYNAMIC | OBJECT) {
        retain(input)?;
        return Ok(input);
    }
    let output = clone_shallow(root)?;
    let mut stack = null_mut();
    let result = (|| {
        push_clone_work(&mut stack, root, output)?;
        while !stack.is_null() {
            if poll(1) != 0 {
                return Err(CANCELLED);
            }
            let w = stack;
            if (*w).index == child_count((*w).source) {
                pop_clone_work(&mut stack);
                continue;
            }
            let index = (*w).index;
            (*w).index += 1;
            let child = read(clone_child((*w).source, index));
            validate(child)?;
            if child.owned == 0 {
                write(clone_child((*w).dest, index), child);
            } else {
                let source = node(child.bits)?;
                if (*source).kind == FOREIGN_HANDLE {
                    return Err(INVALID);
                }
                if matches!((*source).kind, DYNAMIC | OBJECT) {
                    retain(child)?;
                    write(clone_child((*w).dest, index), child);
                    continue;
                }
                let dest = clone_shallow(source)?;
                write(clone_child((*w).dest, index), owner(dest));
                push_clone_work(&mut stack, source, dest)?;
            }
        }
        Ok(())
    })();
    while !stack.is_null() {
        pop_clone_work(&mut stack);
    }
    if let Err(e) = result {
        release(owner(output));
        return Err(e);
    }
    Ok(owner(output))
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_clone(dst: *mut Cell, src: *const Cell) -> i32 {
    let _g = RtGuard::enter();
    status((|| {
        let input = read(src);
        validate(input)?;
        if input.owned == 0 {
            commit(dst, input);
            return Ok(());
        }
        // PLAN-924: cloning a Closure value deep-copies the environment
        // (fresh node + independent field owners) — never a second handle
        // over one env masquerading as a deep clone.
        let root = node(input.bits)?;
        let output = if (*root).kind == CLOSURE {
            clone_env(root)?
        } else {
            clone_value(input)?
        };
        commit(dst, output);
        ev_own(dst, false);
        Ok(())
    })())
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_variant_disc(bits: u64) -> i32 {
    match of_kind(bits, TAGGED) {
        Ok(p) => (*p).disc as i32,
        Err(e) => e,
    }
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_variant_project(
    dst: *mut Cell,
    bits: u64,
    disc: u64,
    moving: u64,
) -> i32 {
    status((|| {
        let p = of_kind(bits, TAGGED)?;
        if (*p).disc != disc as u32 || (*p).moved {
            return Err(VARIANT);
        }
        let c = (*p).payload;
        if moving != 0 && (*p).refs == 1 {
            (*p).payload = EMPTY;
            (*p).moved = true;
        } else {
            retain(c)?;
        }
        commit(dst, c);
        ev_own(dst, true);
        Ok(())
    })())
}

#[no_mangle]
pub extern "system" fn mn_coll_fail_nth(n: u64) {
    let s = state();
    s.attempts = 0;
    s.fail_seam = SEAM_GLOBAL;
    s.fail_nth = n;
    s.seam_attempts = [0; SEAM_COUNT];
}
/// PLAN-923: inject on exactly one seam's own attempt counter. S1..S8 are
/// independent, so a fault on one seam never consumes another's attempts.
#[no_mangle]
pub extern "system" fn mn_coll_fail_nth_seam(seam: u32, n: u64) {
    let s = state();
    s.attempts = 0;
    s.fail_seam = seam;
    s.fail_nth = n;
    s.seam_attempts = [0; SEAM_COUNT];
}
#[no_mangle]
pub extern "system" fn mn_coll_set_budget(bytes: u64) {
    let cap = state().guest_cap;
    state().budget = (bytes as usize).min(cap);
}
/// PLAN-1167: one-shot hosted initialization for the AC state-root lane: the
/// text allocator is installed and the budgets opened, so list/place/storage
/// operations have caps and an allocator before their first call.
#[no_mangle]
pub extern "system" fn mn_coll_init_hosted(guest: u64, managed: u64) -> i32 {
    if let Err(code) = ensure_allocator() {
        return code;
    }
    mn_coll_set_hosted_caps(guest, managed);
    0
}
#[no_mangle]
pub extern "system" fn mn_coll_set_hosted_caps(guest: u64, managed: u64) {
    let g = (guest as usize).clamp(GUEST_CAP, 2048 << 20);
    let m = (managed as usize).clamp(MANAGED_CAP.max(g), 2048 << 20);
    if arena::enable_hosted_limit(m) {
        let s = state();
        s.guest_cap = g;
        s.managed_cap = m;
        s.budget = g;
    }
}
#[no_mangle]
pub extern "system" fn mn_coll_live_nodes() -> u64 {
    state().nodes as u64
}
#[no_mangle]
pub extern "system" fn mn_coll_live_bytes() -> u64 {
    state().managed as u64
}

fn line(prefix: &[u8], value: u64) {
    // All prefixes are private constants. Keep output bounded without the
    // general Rust formatting/panic machinery (the PE links kernel32 only).
    if prefix.len() > 100 {
        return;
    }
    let mut buf = [0u8; 128];
    let mut n = 0;
    for &b in prefix {
        unsafe {
            write(buf.as_mut_ptr().add(n), b);
        }
        n += 1;
    }
    let mut digits = [0u8; 20];
    let mut k = 0;
    let mut v = value;
    loop {
        unsafe {
            write(digits.as_mut_ptr().add(k), b'0' + (v % 10) as u8);
        }
        k += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while k > 0 {
        k -= 1;
        unsafe {
            write(buf.as_mut_ptr().add(n), read(digits.as_ptr().add(k)));
        }
        n += 1;
    }
    unsafe {
        write(buf.as_mut_ptr().add(n), b'\n');
    }
    n += 1;
    write_out(&buf[..n]);
}
#[no_mangle]
pub extern "system" fn mn_coll_summary() {
    // PLAN-1164 (T-03): when all collection/text nodes are already freed
    // (including an entry out-cell dropped right before summary), release
    // idle text-runtime metadata so arena_live reaches the clean 0 baseline.
    if state().nodes == 0 {
        ac_text_runtime::ac_rt_release_idle_metadata();
    }
    let process = physical::finish();
    if !ac_text_runtime::resource_diagnostics_enabled() {
        return;
    }
    line(b"MN-COLL process_private_base=", process.base);
    line(b"MN-COLL process_private_end=", process.current);
    line(b"MN-COLL process_commit_peak=", process.peak_commit);
    line(b"MN-COLL process_commit_delta=", process.delta);
    line(b"MN-COLL process_sample_ok=", process.ok as u64);
    line(b"MN-COLL live=", state().nodes as u64);
    line(b"MN-COLL bytes=", state().managed as u64);
    line(b"MN-COLL guest=", state().guest as u64);
    line(b"MN-COLL peak=", state().peak as u64);
    line(b"MN-COLL allocs=", state().allocs);
    line(b"MN-COLL frees=", state().frees);
    line(b"MN-COLL invalid=", state().invalid);
    line(b"MN-COLL arena_live=", arena::live() as u64);
    line(b"MN-COLL arena_commit=", arena::committed() as u64);
    line(b"MN-COLL arena_peak=", arena::peak() as u64);
    line(b"MN-COLL arena_invalid=", arena::invalid());
    line(b"MN-COLL registered_bytes=", arena::registered() as u64);
    line(b"MN-COLL managed_commit_peak=", arena::domain_peak() as u64);
    line(
        b"MN-COLL text_metadata=",
        ac_text_runtime::ac_rt_metadata_bytes() as u64,
    );
    if state().observe {
        line(b"MN-EVTEND total=", state().events);
    }
    unsafe {
        ac_rt_summary();
    }
}
#[no_mangle]
pub unsafe extern "system" fn mn_coll_abort(code: i32) -> ! {
    while !state().frame.is_null() {
        mn_coll_frame_leave(state().frame);
    }
    // PLAN-924: a trap inside a pinned call leaves parked environments
    // behind the swept frames; the post-trap cleanup invariant (zero live
    // nodes/bytes) must still hold, so finalize them before the summary.
    let mut p = state().head;
    while !p.is_null() {
        let next = (*p).next;
        if (*p).kind == CLOSURE && (*p).refs == 0 {
            detach(p);
            let mut stack = p;
            (*p).drop_next = null_mut();
            drain_drop_stack(&mut stack);
        }
        p = next;
    }
    // PLAN-924 (V-12): the frame chain is empty and every parked env is
    // finalized — the NORMAL path's last frame_leave releases the text
    // runtime's idle scalar metadata here; the trap path must reach the
    // SAME text/arena baseline or a program whose body already ran StrLen
    // leaks its metadata (observed: arena_live=288 after the sweep).
    ac_text_runtime::ac_rt_release_idle_metadata();
    line(b"MN-COLL-TRAP code=", code.unsigned_abs() as u64);
    emit_lang_trap_line(code);
    mn_coll_summary();
    abort_execution()
}

unsafe fn abort_execution() -> ! {
    #[cfg(all(not(feature = "in-process"), windows))]
    {
        ExitProcess(70)
    }
    #[cfg(all(not(feature = "in-process"), target_os = "linux", target_arch = "x86_64"))]
    {
        linux_os::exit_group(70)
    }
    // In-process: a fatal collections abort is a guest trap. The AC wrapper
    // maps it to a negative status; the host process keeps running.
    #[cfg(feature = "in-process")]
    {
        core::arch::asm!("ud2", options(noreturn));
    }
}

// ---- PLAN-1170 T-03 (D-1170-04): the language-error record bridge ------
// Every helper is additive; the kernel32 import set is untouched. The
// 24-byte record `{flag:i32, pad:i32, ptr:i64, len:i32, pad:i32}` is owned by
// the link's language-error cell (the emitted shim's static record on the
// cell lanes): `ptr/len` name ONE text-runtime-owned buffer holding the
// message bytes — the same allocator `mn_coll_literal` uses, so a taken
// message becomes an ordinary owned TEXT node and dies in a frame sweep.

/// The link's language-error record (the generated code and the emitted
/// report shim agree on this layout).
#[repr(C)]
struct LangErrRecord {
    flag: i32,
    _pad: i32,
    ptr: *mut u8,
    len: i32,
    _pad2: i32,
}

/// `mn_coll_lang_put(cells, index, record)`: the frame slot `index` must own
/// a TEXT node (a `fail` message). Its bytes are copied into a fresh owned
/// buffer written to the record with `flag = 1`; the slot's node is released
/// (the slot empties — the frame sweep no longer touches it). Status 0 /
/// negative.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_lang_put(
    cells: *mut Cell,
    index: u64,
    record: *mut u8,
) -> i32 {
    status((|| {
        if record.is_null() || index > i32::MAX as u64 {
            return Err(INVALID);
        }
        let c = cells.add(index as usize);
        let value = read(c);
        if value.owned != 1 {
            return Err(INVALID);
        }
        let p = of_kind(value.bits, TEXT)?;
        let len = (*p).len as i32;
        let (data, actual) = if len == 0 {
            (core::ptr::null_mut(), 0)
        } else {
            let mut actual = 0i32;
            let data = ac_rt_own_from_lit((*p).data, len, &mut actual);
            if actual < 0 {
                return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                    CANCELLED
                } else {
                    RESOURCE
                });
            }
            (data, actual)
        };
        write(
            record.cast::<LangErrRecord>(),
            LangErrRecord {
                flag: 1,
                _pad: 0,
                ptr: data,
                len: actual,
                _pad2: 0,
            },
        );
        // The record owns the COPY: the slot's node dies here (a leaked
        // owner would fail the lane's live audit).
        clear(c);
        Ok(())
    })())
}

/// `mn_coll_lang_take(record, cells, index)`: a set record lands in the frame
/// slot `index` as a fresh owned TEXT node holding the message bytes (the
/// node is NOT type-bound — the caller binds its Str descriptor as for any
/// fresh text), the record is cleared. A clear record is `INVALID` and
/// changes nothing.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_lang_take(
    record: *mut u8,
    cells: *mut Cell,
    index: u64,
) -> i32 {
    status((|| {
        if record.is_null() || index > i32::MAX as u64 {
            return Err(INVALID);
        }
        let r = record.cast::<LangErrRecord>();
        let pending = read(r);
        if pending.flag != 1 || pending.len < 0 || (pending.len == 0) != pending.ptr.is_null() {
            return Err(INVALID);
        }
        let n = new_node(TEXT, 0, pending.len as usize)?;
        (*n).data = pending.ptr;
        (*n).len = pending.len as usize;
        let dst = cells.add(index as usize);
        commit(dst, owner(n));
        ev_own(dst, false);
        write(
            r,
            LangErrRecord {
                flag: 0,
                _pad: 0,
                ptr: core::ptr::null_mut(),
                len: 0,
                _pad2: 0,
            },
        );
        Ok(())
    })())
}

// ---- PLAN-1164: language-lane nonce, trap disambiguation & result channel ---

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

fn format_nonce_hex(nonce: u64, dst: &mut [u8; 16]) {
    let mut i = 0usize;
    while i < 16 {
        let shift = (15 - i) * 4;
        let nib = ((nonce >> shift) & 0xf) as usize;
        unsafe {
            write(dst.as_mut_ptr().add(i), read(HEX_DIGITS.as_ptr().add(nib)));
        }
        i += 1;
    }
}

/// Install the per-request language-lane nonce (0 outside the language lane).
#[no_mangle]
pub extern "system" fn mn_coll_set_lang_nonce(nonce: u64) {
    state().lang_nonce = nonce;
}

fn emit_lang_trap_line(code: i32) {
    let nonce = state().lang_nonce;
    if nonce == 0 {
        return;
    }
    let kind: &[u8] = match code {
        INDEX => b"mn.trap.list-index",
        VARIANT => b"mn.trap.variant-arm",
        DYN_TYPE if state().last_trap_kind == TRAP_KIND_DYN_TYPE => b"mn.trap.dyn-type",
        -30 => b"mn.trap.int-overflow",
        OBJECT_MISSING if state().last_trap_kind == TRAP_KIND_OBJECT_MISSING => {
            b"mn.trap.object-missing"
        }
        -31 => b"mn.trap.div-by-zero",
        OBJECT_CYCLE => b"mn.trap.object-cycle",
        OBJECT_DUPLICATE => b"mn.trap.object-duplicate",
        GLOBAL_MOVED => b"mn.trap.global-moved",
        _ => b"mn.trap.resource",
    };
    let mut nonce_hex = [0u8; 16];
    format_nonce_hex(nonce, &mut nonce_hex);
    write_out(b"MN-LANG-TRAP ");
    write_out(&nonce_hex);
    write_out(b" ");
    write_out(kind);
    write_out(b"\n");
}

struct HexSink {
    buf: [u8; 256],
    len: usize,
    total_raw: usize,
    overflowed: bool,
}

impl HexSink {
    const MAX_RAW: usize = 1 << 20;

    fn new() -> Self {
        Self {
            buf: [0u8; 256],
            len: 0,
            total_raw: 0,
            overflowed: false,
        }
    }

    fn flush(&mut self) {
        if self.len > 0 {
            write_out(&self.buf[..self.len]);
            self.len = 0;
        }
    }

    fn push_byte(&mut self, b: u8) {
        if self.overflowed {
            return;
        }
        if self.total_raw >= Self::MAX_RAW {
            self.overflowed = true;
            return;
        }
        self.total_raw += 1;
        if self.len + 2 > self.buf.len() {
            self.flush();
        }
        let hi = ((b >> 4) & 0xf) as usize;
        let lo = (b & 0xf) as usize;
        unsafe {
            write(
                self.buf.as_mut_ptr().add(self.len),
                read(HEX_DIGITS.as_ptr().add(hi)),
            );
            write(
                self.buf.as_mut_ptr().add(self.len + 1),
                read(HEX_DIGITS.as_ptr().add(lo)),
            );
        }
        self.len += 2;
    }

    fn push_bytes(&mut self, bytes: &[u8]) {
        let mut i = 0usize;
        while i < bytes.len() && !self.overflowed {
            let b = unsafe { read(bytes.as_ptr().add(i)) };
            self.push_byte(b);
            i += 1;
        }
    }

    fn push_i32(&mut self, value: i32) {
        if value < 0 {
            self.push_byte(b'-');
        }
        let mut v = value.unsigned_abs();
        let mut digits = [0u8; 12];
        let mut k = 0usize;
        loop {
            unsafe {
                write(digits.as_mut_ptr().add(k), b'0' + (v % 10) as u8);
            }
            k += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while k > 0 {
            k -= 1;
            let b = unsafe { read(digits.as_ptr().add(k)) };
            self.push_byte(b);
        }
    }

    fn push_json_str(&mut self, bytes: &[u8]) {
        self.push_byte(b'"');
        let mut i = 0usize;
        while i < bytes.len() && !self.overflowed {
            let b = unsafe { read(bytes.as_ptr().add(i)) };
            match b {
                b'"' => self.push_bytes(b"\\\""),
                b'\\' => self.push_bytes(b"\\\\"),
                0x08 => self.push_bytes(b"\\b"),
                0x0c => self.push_bytes(b"\\f"),
                b'\n' => self.push_bytes(b"\\n"),
                b'\r' => self.push_bytes(b"\\r"),
                b'\t' => self.push_bytes(b"\\t"),
                0x00..=0x1f => {
                    self.push_bytes(b"\\u00");
                    let hi = ((b >> 4) & 0xf) as usize;
                    let lo = (b & 0xf) as usize;
                    unsafe {
                        self.push_byte(read(HEX_DIGITS.as_ptr().add(hi)));
                        self.push_byte(read(HEX_DIGITS.as_ptr().add(lo)));
                    }
                }
                _ => self.push_byte(b),
            }
            i += 1;
        }
        self.push_byte(b'"');
    }
}

/// Canonical type-table indices passed from the language wrapper:
/// `[0]=i32`, `[1]=bool`, `[2]=nil`, `[3]=utf8`, `[4]=list<bool>`, `[5]=list<utf8>`.
const RT_I32: usize = 0;
const RT_BOOL: usize = 1;
const RT_NIL: usize = 2;
const RT_STR: usize = 3;
const RT_LIST_BOOL: usize = 4;
const RT_LIST_STR: usize = 5;

unsafe fn fmt_text_node(p: *mut Node, quote: bool, sink: &mut HexSink) {
    let data = (*p).data;
    let len = (*p).len;
    let slice = if !data.is_null() && len > 0 {
        core::slice::from_raw_parts(data, len)
    } else {
        b""
    };
    if quote {
        sink.push_json_str(slice);
    } else {
        sink.push_bytes(slice);
    }
}

unsafe fn fmt_result_cell(
    cell: Cell,
    fp: Option<[u64; 4]>,
    in_list: bool,
    depth: u32,
    table: *const [u64; 4],
    sink: &mut HexSink,
) -> Result<(), i32> {
    if depth > 64 {
        return Err(RESOURCE);
    }
    let bool_fp = read(table.add(RT_BOOL));
    let nil_fp = read(table.add(RT_NIL));
    let str_fp = read(table.add(RT_STR));
    let list_bool_fp = read(table.add(RT_LIST_BOOL));
    let list_str_fp = read(table.add(RT_LIST_STR));

    if cell.owned == 1 {
        let p = node(cell.bits)?;
        match (*p).kind {
            DYNAMIC => {
                let inner_fp = read((*p).data.cast::<[u64; 4]>());
                let payload = (*p).payload;
                fmt_result_cell(payload, Some(inner_fp), in_list, depth + 1, table, sink)
            }
            TEXT => {
                fmt_text_node(p, in_list, sink);
                Ok(())
            }
            LIST => {
                let elem_fp = match fp {
                    Some(f) if f == list_bool_fp => Some(bool_fp),
                    Some(f) if f == list_str_fp => Some(str_fp),
                    _ => None,
                };
                sink.push_byte(b'[');
                let elems = (*p).data.cast::<Cell>();
                let mut i = 0usize;
                while i < (*p).len {
                    if i > 0 {
                        sink.push_bytes(b", ");
                    }
                    let elem = read(elems.add(i));
                    fmt_result_cell(elem, elem_fp, true, depth + 1, table, sink)?;
                    i += 1;
                }
                sink.push_byte(b']');
                Ok(())
            }
            OBJECT => {
                sink.push_byte(b'{');
                let entries = (*p).data.cast::<ObjectEntry>();
                let mut i = 0usize;
                while i < (*p).len {
                    if i > 0 {
                        sink.push_bytes(b", ");
                    }
                    let entry = read(entries.add(i));
                    match entry.tag {
                        1 => {
                            let kp = of_kind(entry.key.bits, TEXT)?;
                            fmt_text_node(kp, false, sink);
                        }
                        2 => sink.push_i32(entry.key.bits as u32 as i32),
                        3 => sink.push_bytes(if entry.key.bits != 0 { b"true" } else { b"false" }),
                        _ => return Err(INVALID),
                    }
                    sink.push_bytes(b": ");
                    fmt_result_cell(
                        entry.value,
                        Some(entry.value_type),
                        false,
                        depth + 1,
                        table,
                        sink,
                    )?;
                    i += 1;
                }
                sink.push_byte(b'}');
                Ok(())
            }
            _ => {
                state().last_trap_kind = TRAP_KIND_DYN_TYPE;
                Err(DYN_TYPE)
            }
        }
    } else if cell.owned == 0 {
        match fp {
            Some(f) if f == bool_fp => {
                sink.push_bytes(if cell.bits != 0 { b"true" } else { b"false" });
                Ok(())
            }
            Some(f) if f == nil_fp => {
                sink.push_bytes(b"None");
                Ok(())
            }
            Some(f) if f == str_fp => {
                let p = of_kind(cell.bits, TEXT)?;
                fmt_text_node(p, in_list, sink);
                Ok(())
            }
            _ => {
                // Borrowed TEXT views in unannotated list cells may carry a live TEXT handle.
                if cell.bits != 0 {
                    if let Ok(p) = node(cell.bits) {
                        if (*p).kind == TEXT {
                            fmt_text_node(p, in_list, sink);
                            return Ok(());
                        }
                    }
                }
                sink.push_i32(cell.bits as u32 as i32);
                Ok(())
            }
        }
    } else {
        Err(INVALID)
    }
}

/// PLAN-1164 (T-03): dispatch a language-lane `Dyn` (or direct Text/List/Object)
/// entry result. Scalar `i32`/`bool` values return directly as the process exit
/// code without emitting any result frame; `Str`/`List`/`Object`/`Nil` values
/// emit a nonce-authenticated `MN-LANG-RESULT <nonce> <text|object> <hex>` frame
/// on stderr (completely separate from guest `stdout`) and return exit code `0`.
#[no_mangle]
pub unsafe extern "system" fn mn_coll_dyn_result(
    out: *mut Cell,
    table: *const [u64; 4],
) -> i32 {
    if out.is_null() || table.is_null() {
        mn_coll_abort(INVALID);
    }
    let cell = read(out);
    if cell.owned == 0 {
        return cell.bits as u32 as i32;
    }
    let i32_fp = read(table.add(RT_I32));
    let bool_fp = read(table.add(RT_BOOL));
    let nil_fp = read(table.add(RT_NIL));

    let n = match node(cell.bits) {
        Ok(p) => p,
        Err(code) => {
            mn_coll_drop(out);
            mn_coll_abort(code);
        }
    };
    let (val_cell, val_fp) = if (*n).kind == DYNAMIC {
        let fp = read((*n).data.cast::<[u64; 4]>());
        let payload = (*n).payload;
        if fp == i32_fp {
            return payload.bits as u32 as i32;
        }
        if fp == bool_fp {
            return i32::from(payload.bits != 0);
        }
        (payload, Some(fp))
    } else {
        (cell, None)
    };

    let nonce = state().lang_nonce;
    if nonce == 0 {
        state().last_trap_kind = TRAP_KIND_DYN_TYPE;
        mn_coll_drop(out);
        mn_coll_abort(DYN_TYPE);
    }

    let channel: &[u8] = if val_cell.owned == 1 {
        match node(val_cell.bits) {
            Ok(inner) if (*inner).kind == OBJECT => b"object",
            Ok(inner) if (*inner).kind == DYNAMIC => {
                let inner_payload = (*inner).payload;
                if inner_payload.owned == 1
                    && node(inner_payload.bits)
                        .map(|p| (*p).kind == OBJECT)
                        .unwrap_or(false)
                {
                    b"object"
                } else {
                    b"text"
                }
            }
            _ => b"text",
        }
    } else if val_fp == Some(nil_fp) {
        b"text"
    } else {
        b"text"
    };

    let mut nonce_hex = [0u8; 16];
    format_nonce_hex(nonce, &mut nonce_hex);
    write_out(b"MN-LANG-RESULT ");
    write_out(&nonce_hex);
    write_out(b" ");
    write_out(channel);
    write_out(b" ");
    let mut sink = HexSink::new();
    if let Err(code) = fmt_result_cell(val_cell, val_fp, false, 0, table, &mut sink) {
        sink.flush();
        write_out(b"\n");
        mn_coll_drop(out);
        mn_coll_abort(code);
    }
    sink.flush();
    write_out(b"\n");
    if sink.overflowed {
        mn_coll_drop(out);
        mn_coll_abort(RESOURCE);
    }
    0
}

// ---------------------------------------------------------------------------
// PLAN-1252: Capturing closure enter/leave + cooperative scheduler helpers
// ---------------------------------------------------------------------------

static mut CURRENT_ENV: u64 = 0;

// PLAN-1309: reentrant per-thread lock guarding shared runtime state (`STATE`,
// closure envs, lists, and callback leases) across foreign worker threads
// without holding any lock across user closure calls.
static RT_LOCK_OWNER: AtomicU32 = AtomicU32::new(0);
static mut RT_LOCK_DEPTH: u32 = 0;
static mut RT_LOCK_SRW: usize = 0;

#[cfg(windows)]
const TLS_OUT_OF_INDEXES: u32 = 0xFFFF_FFFF;
#[cfg(windows)]
static CURRENT_ENV_TLS: AtomicU32 = AtomicU32::new(TLS_OUT_OF_INDEXES);
#[cfg(windows)]
static mut TLS_INIT_SRW: usize = 0;

struct RtGuard(bool);

impl RtGuard {
    #[inline]
    unsafe fn enter() -> Self {
        #[cfg(windows)]
        {
            let tid = GetCurrentThreadId();
            if RT_LOCK_OWNER.load(Ordering::Acquire) == tid {
                let d = core::ptr::addr_of_mut!(RT_LOCK_DEPTH);
                *d += 1;
                return Self(false);
            }
            AcquireSRWLockExclusive(core::ptr::addr_of_mut!(RT_LOCK_SRW));
            RT_LOCK_OWNER.store(tid, Ordering::Release);
            *core::ptr::addr_of_mut!(RT_LOCK_DEPTH) = 1;
            Self(true)
        }
        #[cfg(not(windows))]
        {
            Self(false)
        }
    }
}

impl Drop for RtGuard {
    #[inline]
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            let tid = GetCurrentThreadId();
            if RT_LOCK_OWNER.load(Ordering::Relaxed) != tid {
                return;
            }
            let d = core::ptr::addr_of_mut!(RT_LOCK_DEPTH);
            *d -= 1;
            if *d == 0 {
                RT_LOCK_OWNER.store(0, Ordering::Release);
                ReleaseSRWLockExclusive(core::ptr::addr_of_mut!(RT_LOCK_SRW));
            }
        }
        let _ = self.0;
    }
}

#[cfg(windows)]
unsafe fn tls_slot_alloc(slot: &AtomicU32) -> u32 {
    let cur = slot.load(Ordering::Acquire);
    if cur != TLS_OUT_OF_INDEXES {
        return cur;
    }
    AcquireSRWLockExclusive(core::ptr::addr_of_mut!(TLS_INIT_SRW));
    let again = slot.load(Ordering::Acquire);
    let idx = if again != TLS_OUT_OF_INDEXES {
        again
    } else {
        let allocated = TlsAlloc();
        slot.store(allocated, Ordering::Release);
        allocated
    };
    ReleaseSRWLockExclusive(core::ptr::addr_of_mut!(TLS_INIT_SRW));
    idx
}

#[cfg(windows)]
unsafe fn tls_thread_buf(slot: &AtomicU32, bytes: usize) -> *mut u8 {
    let idx = tls_slot_alloc(slot);
    if idx == TLS_OUT_OF_INDEXES {
        return null_mut();
    }
    let existing = TlsGetValue(idx);
    if !existing.is_null() {
        return existing;
    }
    let heap = GetProcessHeap();
    let mem = HeapAlloc(heap, 8 /* HEAP_ZERO_MEMORY */, bytes);
    if !mem.is_null() {
        let _ = TlsSetValue(idx, mem);
    }
    mem
}

pub(crate) unsafe fn current_env_ptr_mut() -> *mut u64 {
    #[cfg(windows)]
    {
        let p = tls_thread_buf(&CURRENT_ENV_TLS, core::mem::size_of::<u64>());
        if !p.is_null() {
            return p.cast::<u64>();
        }
    }
    core::ptr::addr_of_mut!(CURRENT_ENV)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_closure_enter(
    closure: *const Cell,
    prev_env_out: *mut u64,
) -> u64 {
    let _g = RtGuard::enter();
    let cur_ptr = current_env_ptr_mut();
    let cur = *cur_ptr;
    write(prev_env_out, cur);
    let c = read(closure);
    if let Ok(p) = of_kind(c.bits, CLOSURE) {
        if env_pin_inner(c.bits) != 0 {
            return 0;
        }
        *cur_ptr = c.bits;
        (*p).type_fp[0]
    } else if c.owned == 0 {
        c.bits
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_closure_leave(closure: *const Cell, prev_env: u64) {
    let _g = RtGuard::enter();
    *current_env_ptr_mut() = prev_env;
    let c = read(closure);
    if of_kind(c.bits, CLOSURE).is_ok() {
        let _ = env_unpin_inner(c.bits);
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_cur_env_get(dst: *mut Cell, field: u64) -> i32 {
    let _g = RtGuard::enter();
    let cur = *current_env_ptr_mut();
    mn_coll_env_get(dst, cur, field)
}

#[cfg(windows)]
pub(crate) unsafe fn sched_frame_ptr_mut() -> *mut *mut Frame {
    core::ptr::addr_of_mut!(STATE.frame)
}

#[cfg(windows)]
pub(crate) unsafe fn sched_current_env_ptr_mut() -> *mut u64 {
    current_env_ptr_mut()
}

#[cfg(windows)]
pub(crate) unsafe fn sched_cell_clone_into(dst: *mut Cell, src: *const Cell) -> i32 {
    mn_coll_clone(dst, src)
}

#[cfg(windows)]
pub(crate) unsafe fn sched_cell_drop_slot(slot: *mut Cell) {
    mn_coll_drop(slot);
}

#[cfg(windows)]
pub(crate) unsafe fn sched_write_out(buf: &[u8]) {
    write_out(buf);
}

// ---------------------------------------------------------------------------
// PLAN-1305 (`FFI-1C`): native foreign raw-bytes (`List<u8>`) helpers.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct AceOwnedBuf {
    pub ptr: *mut u8,
    pub len: u64,
    pub cap: u64,
    pub drop_fn: Option<unsafe extern "system" fn(*mut u8, u64, u64)>,
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_bytes_from_list(
    list_bits: u64,
    out_ptr: *mut *mut u8,
    out_len: *mut u64,
) -> i32 {
    status((|| {
        let p = of_kind(list_bits, LIST)?;
        let n = (*p).len;
        if n == 0 {
            write(out_ptr, null_mut());
            write(out_len, 0);
            return Ok(());
        }
        let buf = allocate(n, SEAM_GLOBAL)?;
        let cells = (*p).data.cast::<Cell>();
        for i in 0..n {
            let c = read(cells.add(i));
            write(buf.add(i), (c.bits & 0xFF) as u8);
        }
        write(out_ptr, buf);
        write(out_len, n as u64);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_bytes_release(ptr: *mut u8, _len: u64) {
    let _g = RtGuard::enter();
    if !ptr.is_null() {
        let _ = free(ptr);
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_utf8_check(ptr: *const u8, len: u64) -> i32 {
    if len == 0 {
        return 0;
    }
    if ptr.is_null() {
        return INVALID;
    }
    let slice = core::slice::from_raw_parts(ptr, len as usize);
    if core::str::from_utf8(slice).is_ok() {
        0
    } else {
        INVALID
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_bytes_to_list(
    ptr: *const u8,
    len: u64,
    out_cell: *mut Cell,
) -> i32 {
    let _g = RtGuard::enter();
    if out_cell.is_null() {
        return INVALID;
    }
    if len > LIST_CAP as u64 {
        return RESOURCE;
    }
    if len > 0 && ptr.is_null() {
        return INVALID;
    }
    let r = mn_coll_list_new(out_cell, len);
    if r != 0 {
        return r;
    }
    let list_bits = (*out_cell).bits;
    for i in 0..len as usize {
        let mut elem = Cell {
            bits: u64::from(read(ptr.add(i))),
            owned: 0,
        };
        let ri = mn_coll_list_insert(list_bits, i as i32, &mut elem);
        if ri != 0 {
            mn_coll_drop(out_cell);
            return ri;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// PLAN-1309 (FFI-3A): Callback lease registry & per-thread sync stack
// ---------------------------------------------------------------------------

const ACE_CB_LEASE_CAP: usize = 256;
const ACE_CB_SYNC_CAP: usize = 64;
const ACE_CB_POOL_CAP: usize = 8;

#[derive(Clone, Copy)]
struct CbLeaseSlot {
    active: bool,
    revoked: bool,
    storable: bool,
    in_flight: u32,
    generation: u32,
    closure: Cell,
}

const EMPTY_CB_SLOT: CbLeaseSlot = CbLeaseSlot {
    active: false,
    revoked: false,
    storable: false,
    in_flight: 0,
    generation: 1,
    closure: EMPTY,
};

static mut CB_SLOTS: [CbLeaseSlot; ACE_CB_LEASE_CAP] = [EMPTY_CB_SLOT; ACE_CB_LEASE_CAP];
static mut CB_POOL_TOKENS: [u64; ACE_CB_POOL_CAP] = [0; ACE_CB_POOL_CAP];
static mut CB_REJECTED: u64 = 0;
static mut CB_LAST_TOKEN: u64 = 0;

#[repr(C)]
struct CbSyncStack {
    len: usize,
    tokens: [u64; ACE_CB_SYNC_CAP],
}

#[cfg(windows)]
static CB_SYNC_TLS: AtomicU32 = AtomicU32::new(TLS_OUT_OF_INDEXES);
static mut CB_SYNC_FALLBACK: CbSyncStack = CbSyncStack {
    len: 0,
    tokens: [0; ACE_CB_SYNC_CAP],
};

unsafe fn sync_stack_ptr() -> *mut CbSyncStack {
    #[cfg(windows)]
    {
        let p = tls_thread_buf(&CB_SYNC_TLS, core::mem::size_of::<CbSyncStack>());
        if !p.is_null() {
            return p.cast::<CbSyncStack>();
        }
    }
    core::ptr::addr_of_mut!(CB_SYNC_FALLBACK)
}

#[inline]
fn encode_cb_token(idx: usize, gen: u32) -> u64 {
    ((gen as u64) << 32) | ((idx as u64) + 1)
}

#[inline]
fn decode_cb_token(token: u64) -> Option<(usize, u32)> {
    let slot_1based = (token & 0xFFFF_FFFF) as u32;
    let gen = (token >> 32) as u32;
    if slot_1based == 0 || gen == 0 {
        return None;
    }
    let idx = (slot_1based - 1) as usize;
    if idx >= ACE_CB_LEASE_CAP {
        return None;
    }
    Some((idx, gen))
}

unsafe fn cb_clear_pool_token(token: u64) {
    let pool = core::ptr::addr_of_mut!(CB_POOL_TOKENS);
    for slot in (*pool).iter_mut() {
        if *slot == token {
            *slot = 0;
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_register(closure: *const Cell, storable: i32) -> u64 {
    let _g = RtGuard::enter();
    if closure.is_null() {
        return 0;
    }
    let c = read(closure);
    let mut stored = c;
    if of_kind(c.bits, CLOSURE).is_ok() {
        stored.owned = 1;
        if retain(stored).is_err() {
            return 0;
        }
    } else if c.owned == 1 {
        if validate(c).is_err() || retain(c).is_err() {
            return 0;
        }
    } else if validate(c).is_err() {
        return 0;
    }
    let slots = &mut *core::ptr::addr_of_mut!(CB_SLOTS);
    for (idx, slot) in slots.iter_mut().enumerate() {
        if !slot.active && slot.in_flight == 0 {
            if slot.closure.bits != 0 {
                let old = slot.closure;
                slot.closure = EMPTY;
                release(old);
            }
            slot.active = true;
            slot.revoked = false;
            slot.storable = storable != 0;
            if slot.generation == 0 {
                slot.generation = 1;
            }
            slot.closure = stored;
            let token = encode_cb_token(idx, slot.generation);
            *core::ptr::addr_of_mut!(CB_LAST_TOKEN) = token;
            return token;
        }
    }
    if stored.owned == 1 {
        release(stored);
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_enter(
    token: u64,
    prev_env_out: *mut u64,
    closure_out: *mut Cell,
) -> u64 {
    let _g = RtGuard::enter();
    let Some((idx, gen)) = decode_cb_token(token) else {
        *core::ptr::addr_of_mut!(CB_REJECTED) += 1;
        return 0;
    };
    let slots = &mut *core::ptr::addr_of_mut!(CB_SLOTS);
    let slot = &mut slots[idx];
    if !slot.active || slot.revoked || slot.generation != gen {
        *core::ptr::addr_of_mut!(CB_REJECTED) += 1;
        return 0;
    }
    let c = slot.closure;
    let cur_ptr = current_env_ptr_mut();
    let prev = *cur_ptr;
    if !prev_env_out.is_null() {
        write(prev_env_out, prev);
    }
    if !closure_out.is_null() {
        write(closure_out, c);
    }
    let is_closure_node;
    let code_ptr = if let Ok(p) = of_kind(c.bits, CLOSURE) {
        is_closure_node = true;
        if env_pin_inner(c.bits) != 0 {
            *core::ptr::addr_of_mut!(CB_REJECTED) += 1;
            return 0;
        }
        *cur_ptr = c.bits;
        (*p).type_fp[0]
    } else if c.owned == 0 {
        is_closure_node = false;
        c.bits
    } else {
        *core::ptr::addr_of_mut!(CB_REJECTED) += 1;
        return 0;
    };
    if code_ptr == 0 {
        *cur_ptr = prev;
        if is_closure_node {
            let _ = env_unpin_inner(c.bits);
        }
        *core::ptr::addr_of_mut!(CB_REJECTED) += 1;
        return 0;
    }
    slot.in_flight += 1;
    code_ptr
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_leave(
    token: u64,
    prev_env: u64,
    closure: *const Cell,
) {
    let _g = RtGuard::enter();
    *current_env_ptr_mut() = prev_env;
    if !closure.is_null() {
        let c = read(closure);
        if of_kind(c.bits, CLOSURE).is_ok() {
            let _ = env_unpin_inner(c.bits);
        }
    }
    if let Some((idx, _)) = decode_cb_token(token) {
        let slots = &mut *core::ptr::addr_of_mut!(CB_SLOTS);
        let slot = &mut slots[idx];
        if slot.in_flight > 0 {
            slot.in_flight -= 1;
        }
        if slot.revoked && slot.in_flight == 0 && slot.closure.bits != 0 {
            let dead = slot.closure;
            slot.closure = EMPTY;
            release(dead);
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_revoke(token: u64) -> i32 {
    let _g = RtGuard::enter();
    let Some((idx, gen)) = decode_cb_token(token) else {
        return 0;
    };
    let slots = &mut *core::ptr::addr_of_mut!(CB_SLOTS);
    let slot = &mut slots[idx];
    if !slot.active || slot.generation != gen {
        return 0;
    }
    slot.active = false;
    slot.revoked = true;
    slot.generation = slot.generation.wrapping_add(1).max(1);
    cb_clear_pool_token(token);
    if slot.in_flight == 0 && slot.closure.bits != 0 {
        let dead = slot.closure;
        slot.closure = EMPTY;
        release(dead);
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_revoke_all() {
    let _g = RtGuard::enter();
    let slots = &mut *core::ptr::addr_of_mut!(CB_SLOTS);
    for (idx, slot) in slots.iter_mut().enumerate() {
        if slot.active {
            let token = encode_cb_token(idx, slot.generation);
            slot.active = false;
            slot.revoked = true;
            slot.generation = slot.generation.wrapping_add(1).max(1);
            cb_clear_pool_token(token);
            if slot.in_flight == 0 && slot.closure.bits != 0 {
                let dead = slot.closure;
                slot.closure = EMPTY;
                release(dead);
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_advance_gen() {
    ace_cb_lease_revoke_all();
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_rejected_count() -> u64 {
    let _g = RtGuard::enter();
    *core::ptr::addr_of!(CB_REJECTED)
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_lease_last_token() -> u64 {
    let _g = RtGuard::enter();
    *core::ptr::addr_of!(CB_LAST_TOKEN)
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_has_active() -> i32 {
    let _g = RtGuard::enter();
    let slots = &*core::ptr::addr_of!(CB_SLOTS);
    i32::from(slots.iter().any(|s| s.active))
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_sync_push(token: u64) -> i32 {
    let stk = sync_stack_ptr();
    if (*stk).len >= ACE_CB_SYNC_CAP {
        return RESOURCE;
    }
    let idx = (*stk).len;
    (*stk).tokens[idx] = token;
    (*stk).len = idx + 1;
    0
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_sync_current() -> u64 {
    let stk = sync_stack_ptr();
    if (*stk).len == 0 {
        0
    } else {
        (*stk).tokens[(*stk).len - 1]
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_sync_pop(token: u64) {
    let stk = sync_stack_ptr();
    if (*stk).len > 0 {
        let top = (*stk).len - 1;
        if (*stk).tokens[top] == token {
            (*stk).tokens[top] = 0;
            (*stk).len = top;
            return;
        }
        for i in (0..(*stk).len).rev() {
            if (*stk).tokens[i] == token {
                (*stk).tokens[i] = 0;
                (*stk).len = i;
                return;
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_pool_alloc(token: u64) -> i64 {
    let _g = RtGuard::enter();
    let pool = &mut *core::ptr::addr_of_mut!(CB_POOL_TOKENS);
    for (i, slot) in pool.iter_mut().enumerate() {
        if *slot == 0 {
            *slot = token;
            return i as i64;
        }
    }
    -1
}

#[no_mangle]
pub unsafe extern "system" fn ace_cb_pool_token(pool_idx: u64) -> u64 {
    let _g = RtGuard::enter();
    let pool = &*core::ptr::addr_of!(CB_POOL_TOKENS);
    let idx = pool_idx as usize;
    if idx < ACE_CB_POOL_CAP {
        pool[idx]
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_owned_bytes_adopt(
    buf: *mut AceOwnedBuf,
    out_cell: *mut Cell,
) -> i32 {
    struct Guard(*mut AceOwnedBuf);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                if !self.0.is_null() {
                    if let Some(df) = (*self.0).drop_fn.take() {
                        df((*self.0).ptr, (*self.0).len, (*self.0).cap);
                    }
                    (*self.0).ptr = null_mut();
                    (*self.0).len = 0;
                    (*self.0).cap = 0;
                }
            }
        }
    }
    if buf.is_null() || out_cell.is_null() {
        return INVALID;
    }
    let _guard = Guard(buf);
    let ptr = (*buf).ptr;
    let len = (*buf).len;
    if len > LIST_CAP as u64 {
        return RESOURCE;
    }
    if len > 0 && ptr.is_null() {
        return INVALID;
    }
    let r = mn_coll_list_new(out_cell, len);
    if r != 0 {
        return r;
    }
    let list_bits = (*out_cell).bits;
    for i in 0..len as usize {
        let mut elem = Cell {
            bits: u64::from(read(ptr.add(i))),
            owned: 0,
        };
        let ri = mn_coll_list_insert(list_bits, i as i32, &mut elem);
        if ri != 0 {
            mn_coll_drop(out_cell);
            return ri;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_handle_new(
    dst: *mut Cell,
    raw: i64,
    drop_fn: usize,
) -> i32 {
    status((|| {
        if dst.is_null() || raw == 0 {
            return Err(INVALID);
        }
        let p = new_node(FOREIGN_HANDLE, 0, 0)?;
        (*p).data = raw as usize as *mut u8;
        (*p).type_fp[0] = drop_fn as u64;
        (*p).type_fp[1] = 1;
        commit(dst, owner(p));
        ev_own(dst, false);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_handle_raw(src: *const Cell, out: *mut i64) -> i32 {
    status((|| {
        if src.is_null() || out.is_null() {
            return Err(INVALID);
        }
        let input = read(src);
        validate(input)?;
        if input.owned == 0 {
            return Err(INVALID);
        }
        let p = of_kind(input.bits, FOREIGN_HANDLE)?;
        if (*p).type_fp[1] == 0 || (*p).data.is_null() {
            return Err(INVALID);
        }
        write(out, (*p).data as usize as i64);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_handle_take(src: *const Cell, out: *mut i64) -> i32 {
    status((|| {
        if src.is_null() || out.is_null() {
            return Err(INVALID);
        }
        let input = read(src);
        validate(input)?;
        if input.owned == 0 {
            return Err(INVALID);
        }
        let p = of_kind(input.bits, FOREIGN_HANDLE)?;
        if (*p).type_fp[1] == 0 || (*p).data.is_null() {
            return Err(INVALID);
        }
        let raw = (*p).data as usize as i64;
        (*p).type_fp[1] = 0;
        (*p).data = null_mut();
        write(out, raw);
        Ok(())
    })())
}

// ---------------------------------------------------------------------------
// PLAN-1310 (FFI-3B): Typed slice raw buffers & async completion port table
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_raw_alloc(bytes: u64) -> *mut u8 {
    let _g = RtGuard::enter();
    let alloc_bytes = (bytes as usize).max(8);
    match allocate(alloc_bytes, SEAM_GLOBAL) {
        Ok(ptr) => {
            core::ptr::write_bytes(ptr, 0, alloc_bytes);
            ptr
        }
        Err(_) => null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_raw_free(ptr: *mut u8) {
    let _g = RtGuard::enter();
    if !ptr.is_null() {
        let _ = free(ptr);
    }
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_cstr_from_bytes(
    ptr: *const u8,
    len: i32,
    out_ptr: *mut u64,
) -> i32 {
    status((|| {
        if out_ptr.is_null() || len < 0 {
            return Err(INVALID);
        }
        let ulen = len as usize;
        if ulen > 0 {
            if ptr.is_null() {
                return Err(INVALID);
            }
            let slice = core::slice::from_raw_parts(ptr, ulen);
            if slice.iter().any(|&b| b == 0) {
                return Err(INVALID);
            }
        }
        let alloc_sz = ulen.checked_add(1).ok_or(RESOURCE)?.max(8);
        let buf = allocate(alloc_sz, SEAM_GLOBAL)?;
        core::ptr::write_bytes(buf, 0, alloc_sz);
        if ulen > 0 {
            core::ptr::copy_nonoverlapping(ptr, buf, ulen);
        }
        core::ptr::write(buf.add(ulen), 0u8);
        write(out_ptr, buf as usize as u64);
        Ok(())
    })())
}

#[no_mangle]
pub unsafe extern "system" fn ace_foreign_cstr_len(cptr: u64) -> i32 {
    if cptr == 0 {
        return 0;
    }
    let ptr = cptr as usize as *const u8;
    const MAX_CSTR_SCAN: usize = 16 * 1024 * 1024;
    let mut len = 0usize;
    while len < MAX_CSTR_SCAN {
        if *ptr.add(len) == 0 {
            break;
        }
        len += 1;
    }
    if len == MAX_CSTR_SCAN {
        return RESOURCE;
    }
    let bytes = core::slice::from_raw_parts(ptr, len);
    if core::str::from_utf8(bytes).is_err() {
        return INVALID;
    }
    if len > i32::MAX as usize {
        return RESOURCE;
    }
    len as i32
}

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
    cancel_flag: u8,
}

impl AsyncPortSlot {
    const fn empty() -> Self {
        Self {
            generation: 0,
            state: ASYNC_STATE_FREE,
            status: 0,
            value: 0,
            cancel_flag: 0,
        }
    }
}

static mut ACE_ASYNC_PORTS: [AsyncPortSlot; ACE_ASYNC_PORT_CAP] =
    [AsyncPortSlot::empty(); ACE_ASYNC_PORT_CAP];
static mut ACE_ASYNC_SRW: usize = 0;
static mut ACE_ASYNC_CV: usize = 0;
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

#[cfg(not(windows))]
#[inline]
unsafe fn async_ports_lock() {}

#[cfg(not(windows))]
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
    let idx = slots
        .iter()
        .position(|s| s.state == ASYNC_STATE_FREE);
    let Some(i) = idx else {
        async_ports_unlock();
        return 0;
    };
    let next_gen = slots[i].generation.wrapping_add(1).max(1);
    slots[i] = AsyncPortSlot {
        generation: next_gen,
        state: ASYNC_STATE_PENDING,
        status: 0,
        value: 0,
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
    let (idx, _) = decode_async_slot_id(slot_id);
    if idx >= ACE_ASYNC_PORT_CAP {
        return core::ptr::null();
    }
    let slots = &*core::ptr::addr_of!(ACE_ASYNC_PORTS);
    core::ptr::addr_of!(slots[idx].cancel_flag)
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
        core::ptr::write_volatile(core::ptr::addr_of_mut!(slot.cancel_flag), 1);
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
                        core::ptr::write_volatile(core::ptr::addr_of_mut!(slots[idx].cancel_flag), 1);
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
    #[cfg(not(windows))]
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
        core::ptr::write_volatile(core::ptr::addr_of_mut!(slot.cancel_flag), 1);
        slot.state = ASYNC_STATE_FREE;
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
