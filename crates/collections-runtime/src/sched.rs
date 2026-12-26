//! PLAN-1252 T-04c: Cooperative Win32 Fiber Scheduler for `ace-collections-runtime`.
//!
//! Runs tasks/actors, `~{ ... }` / `fn ... ~T` futures, `go`, `send`, `ask`,
//! `reply`, `stop`, `sleep`, and `await` cooperatively on a single OS thread via
//! `kernel32.dll` fibers (`ConvertThreadToFiber`, `CreateFiber`, `SwitchToFiber`,
//! `DeleteFiber`, `Sleep`), saving and restoring `(STATE.frame, CURRENT_ENV,
//! *mn_lang_error)` on every switch.

use core::ffi::c_void;
use core::ptr::{addr_of, addr_of_mut, null_mut, read, write};

use crate::{
    abort_execution, mn_coll_closure_enter, mn_coll_closure_leave, sched_cell_clone_into,
    sched_cell_drop_slot, sched_current_env_ptr_mut, sched_frame_ptr_mut, sched_write_out, Cell,
    Frame, EMPTY,
};

extern "system" {
    fn ac_rt_own_from_lit(p: *const u8, len: i32, out: *mut i32) -> *mut u8;
    fn ac_rt_own_free(p: *mut u8);
}

#[cfg(windows)]
extern "system" {
    fn ConvertThreadToFiber(lpParameter: *mut c_void) -> *mut c_void;
    fn CreateFiber(
        dwStackSize: usize,
        lpStartAddress: extern "system" fn(*mut c_void),
        lpParameter: *mut c_void,
    ) -> *mut c_void;
    fn SwitchToFiber(lpFiber: *mut c_void);
    fn DeleteFiber(lpFiber: *mut c_void);
    fn Sleep(dwMilliseconds: u32);
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[allow(non_snake_case)]
mod aarch64_fiber {
    use core::arch::global_asm;
    use core::ffi::c_void;
    use core::ptr::{addr_of, addr_of_mut, null_mut};

    const MAX_POOL: usize = 128;
    const STACK_BYTES: usize = 128 * 1024;
    const SYS_MMAP: isize = 222;
    const SYS_MUNMAP: isize = 215;
    const SYS_NANOSLEEP: isize = 101;
    const PROT_RW: usize = 3;
    const MAP_PRIVATE_ANON: usize = 0x22;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FiberCtx {
        // x19..=x30 (12) + sp (1)
        regs: [u64; 13],
        // d8..=d15 (8)
        fregs: [u64; 8],
    }

    impl FiberCtx {
        const fn zero() -> Self {
            Self {
                regs: [0; 13],
                fregs: [0; 8],
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Fiber {
        ctx: FiberCtx,
        stack_base: *mut u8,
        stack_len: usize,
        in_use: bool,
    }

    impl Fiber {
        const fn empty() -> Self {
            Self {
                ctx: FiberCtx::zero(),
                stack_base: null_mut(),
                stack_len: 0,
                in_use: false,
            }
        }
    }

    static mut POOL: [Fiber; MAX_POOL] = [Fiber::empty(); MAX_POOL];
    static mut CUR_CTX: *mut FiberCtx = null_mut();

    extern "C" {
        fn mn_aarch64_fiber_switch(old: *mut FiberCtx, new: *const FiberCtx);
        fn mn_aarch64_fiber_trampoline();
    }

    global_asm!(
        ".global mn_aarch64_fiber_switch",
        ".type mn_aarch64_fiber_switch, %function",
        "mn_aarch64_fiber_switch:",
        "    stp x19, x20, [x0, #0]",
        "    stp x21, x22, [x0, #16]",
        "    stp x23, x24, [x0, #32]",
        "    stp x25, x26, [x0, #48]",
        "    stp x27, x28, [x0, #64]",
        "    stp x29, x30, [x0, #80]",
        "    mov x9, sp",
        "    str x9, [x0, #96]",
        "    stp d8, d9, [x0, #104]",
        "    stp d10, d11, [x0, #120]",
        "    stp d12, d13, [x0, #136]",
        "    stp d14, d15, [x0, #152]",
        "    ldp x19, x20, [x1, #0]",
        "    ldp x21, x22, [x1, #16]",
        "    ldp x23, x24, [x1, #32]",
        "    ldp x25, x26, [x1, #48]",
        "    ldp x27, x28, [x1, #64]",
        "    ldp x29, x30, [x1, #80]",
        "    ldr x9, [x1, #96]",
        "    mov sp, x9",
        "    ldp d8, d9, [x1, #104]",
        "    ldp d10, d11, [x1, #120]",
        "    ldp d12, d13, [x1, #136]",
        "    ldp d14, d15, [x1, #152]",
        "    ret",
        ".global mn_aarch64_fiber_trampoline",
        ".type mn_aarch64_fiber_trampoline, %function",
        "mn_aarch64_fiber_trampoline:",
        "    mov x0, x20",
        "    mov x29, #0",
        "    blr x19",
        "    mov x0, #70",
        "    mov x8, #94",
        "    svc #0",
        "    brk #0",
    );

    pub unsafe fn ConvertThreadToFiber(_lpParameter: *mut c_void) -> *mut c_void {
        let pool = &mut *addr_of_mut!(POOL);
        pool[0].in_use = true;
        pool[0].stack_base = null_mut();
        pool[0].stack_len = 0;
        let ptr = &mut pool[0] as *mut Fiber;
        *addr_of_mut!(CUR_CTX) = &mut (*ptr).ctx as *mut FiberCtx;
        ptr as *mut c_void
    }

    pub unsafe fn CreateFiber(
        _dwStackSize: usize,
        lpStartAddress: extern "system" fn(*mut c_void),
        lpParameter: *mut c_void,
    ) -> *mut c_void {
        let pool = &mut *addr_of_mut!(POOL);
        let mut slot_idx = 0usize;
        let mut i = 1usize;
        while i < MAX_POOL {
            if !pool[i].in_use {
                slot_idx = i;
                break;
            }
            i += 1;
        }
        if slot_idx == 0 {
            return null_mut();
        }
        let mapped = crate::linux_os::sc6(
            SYS_MMAP,
            0,
            STACK_BYTES,
            PROT_RW,
            MAP_PRIVATE_ANON,
            usize::MAX,
            0,
        );
        if crate::linux_os::is_errno(mapped) || mapped == 0 {
            return null_mut();
        }
        let base = mapped as *mut u8;
        let top = ((mapped as usize) + STACK_BYTES) & !15usize;
        let f = &mut pool[slot_idx];
        f.in_use = true;
        f.stack_base = base;
        f.stack_len = STACK_BYTES;
        f.ctx = FiberCtx::zero();
        f.ctx.regs[0] = lpStartAddress as usize as u64; // x19
        f.ctx.regs[1] = lpParameter as usize as u64; // x20
        f.ctx.regs[11] = mn_aarch64_fiber_trampoline as *const () as usize as u64; // x30 (lr)
        f.ctx.regs[12] = top as u64; // sp
        (f as *mut Fiber) as *mut c_void
    }

    pub unsafe fn SwitchToFiber(lpFiber: *mut c_void) {
        if lpFiber.is_null() {
            return;
        }
        let old = *addr_of!(CUR_CTX);
        let new = &mut (*(lpFiber as *mut Fiber)).ctx as *mut FiberCtx;
        if old.is_null() || old == new {
            return;
        }
        *addr_of_mut!(CUR_CTX) = new;
        mn_aarch64_fiber_switch(old, new);
    }

    pub unsafe fn DeleteFiber(lpFiber: *mut c_void) {
        if lpFiber.is_null() {
            return;
        }
        let f = &mut *(lpFiber as *mut Fiber);
        if !f.stack_base.is_null() && f.stack_len > 0 {
            let _ = crate::linux_os::sc2(SYS_MUNMAP, f.stack_base as usize, f.stack_len);
        }
        f.stack_base = null_mut();
        f.stack_len = 0;
        f.in_use = false;
    }

    pub unsafe fn Sleep(dwMilliseconds: u32) {
        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }
        let req = Timespec {
            tv_sec: (dwMilliseconds / 1000) as i64,
            tv_nsec: ((dwMilliseconds % 1000) as i64) * 1_000_000,
        };
        let _ = crate::linux_os::sc2(SYS_NANOSLEEP, &req as *const Timespec as usize, 0);
    }
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
use aarch64_fiber::{ConvertThreadToFiber, CreateFiber, DeleteFiber, Sleep, SwitchToFiber};

const MAX_FIBERS: usize = 128;
const MAX_ACTORS: usize = 64;
const MAILBOX_CAP: usize = 64;
const MAX_PORTS: usize = 256;
const MAX_ARGS: usize = 16;
const MAX_PARKED_SENDERS: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct LangErrRecord {
    flag: i32,
    pad: i32,
    ptr: i64,
    len: i32,
    pad2: i32,
}

impl LangErrRecord {
    const fn zero() -> Self {
        LangErrRecord {
            flag: 0,
            pad: 0,
            ptr: 0,
            len: 0,
            pad2: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FiberState {
    Free,
    Runnable,
    Parked,
    Finished,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FiberKind {
    Main,
    Actor(usize),
    Future(usize),
    Go,
}

#[derive(Clone, Copy)]
struct FiberSlot {
    state: FiberState,
    fiber: *mut c_void,
    kind: FiberKind,
    fn_addr: u64,
    arity: u32,
    args: [Cell; MAX_ARGS],
    saved_frame: *mut Frame,
    saved_env: u64,
    saved_lang_err: LangErrRecord,
}

impl FiberSlot {
    const fn empty() -> Self {
        FiberSlot {
            state: FiberState::Free,
            fiber: null_mut(),
            kind: FiberKind::Main,
            fn_addr: 0,
            arity: 0,
            args: [EMPTY; MAX_ARGS],
            saved_frame: null_mut(),
            saved_env: 0,
            saved_lang_err: LangErrRecord::zero(),
        }
    }
}

#[derive(Clone, Copy)]
struct Mail {
    val: Cell,
    port: i32,
}

impl Mail {
    const fn empty() -> Self {
        Mail {
            val: EMPTY,
            port: -1,
        }
    }
}

#[derive(Clone, Copy)]
struct ActorSlot {
    in_use: bool,
    fn_addr: u64,
    singleton: bool,
    cap: usize,
    head: usize,
    len: usize,
    stopped: bool,
    finished: bool,
    recv_real: bool,
    waiting_recv: bool,
    reply_port: i32,
    fiber_idx: usize,
    queue: [Mail; MAILBOX_CAP],
    parked_senders: [usize; MAX_PARKED_SENDERS],
    parked_len: usize,
}

impl ActorSlot {
    const fn empty() -> Self {
        ActorSlot {
            in_use: false,
            fn_addr: 0,
            singleton: false,
            cap: 0,
            head: 0,
            len: 0,
            stopped: false,
            finished: false,
            recv_real: false,
            waiting_recv: false,
            reply_port: -1,
            fiber_idx: 0,
            queue: [Mail::empty(); MAILBOX_CAP],
            parked_senders: [0; MAX_PARKED_SENDERS],
            parked_len: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PortState {
    Free,
    Deferred,
    Pending,
    Published,
    Failed,
    ClosedNoReply,
    Consumed,
}

#[derive(Clone, Copy)]
struct PortSlot {
    state: PortState,
    detached: bool,
    val: Cell,
    closure: Cell,
    err_ptr: *mut u8,
    err_len: i32,
    waiter_fiber: i32,
}

impl PortSlot {
    const fn empty() -> Self {
        PortSlot {
            state: PortState::Free,
            detached: false,
            val: EMPTY,
            closure: EMPTY,
            err_ptr: null_mut(),
            err_len: 0,
            waiter_fiber: -1,
        }
    }
}

static mut INITIALIZED: bool = false;

#[inline(always)]
pub(crate) unsafe fn is_initialized() -> bool {
    *addr_of!(INITIALIZED)
}
static mut LANG_ERROR_PTR: *mut u8 = null_mut();
static mut CUR_FIBER: usize = 0;
static mut FIBERS: [FiberSlot; MAX_FIBERS] = [FiberSlot::empty(); MAX_FIBERS];
static mut ACTORS: [ActorSlot; MAX_ACTORS] = [ActorSlot::empty(); MAX_ACTORS];
static mut PORTS: [PortSlot; MAX_PORTS] = [PortSlot::empty(); MAX_PORTS];

unsafe fn ensure_init() {
    if !*addr_of!(INITIALIZED) {
        let main_fiber = ConvertThreadToFiber(null_mut());
        *addr_of_mut!(INITIALIZED) = true;
        *addr_of_mut!(CUR_FIBER) = 0;
        let f0 = &mut (*addr_of_mut!(FIBERS))[0];
        f0.state = FiberState::Runnable;
        f0.fiber = main_fiber;
        f0.kind = FiberKind::Main;
    }
}

unsafe fn set_lang_error_bytes(msg: &[u8]) {
    let le = *addr_of!(LANG_ERROR_PTR) as *mut LangErrRecord;
    if le.is_null() {
        sched_write_out(b"sched: ");
        sched_write_out(msg);
        sched_write_out(b"\n");
        abort_execution();
    }
    let mut rec = read(le);
    if rec.flag != 0 && rec.ptr != 0 {
        ac_rt_own_free(rec.ptr as *mut u8);
    }
    let mut out_len: i32 = 0;
    let p = ac_rt_own_from_lit(msg.as_ptr(), msg.len() as i32, &mut out_len);
    rec.flag = 1;
    rec.ptr = p as i64;
    rec.len = out_len;
    write(le, rec);
}

unsafe fn clear_cur_lang_error() {
    let le = *addr_of!(LANG_ERROR_PTR) as *mut LangErrRecord;
    if le.is_null() {
        return;
    }
    let rec = read(le);
    if rec.flag != 0 && rec.ptr != 0 {
        ac_rt_own_free(rec.ptr as *mut u8);
    }
    write(le, LangErrRecord::zero());
}

unsafe fn switch_to(next_idx: usize) {
    let prev_idx = *addr_of!(CUR_FIBER);
    if prev_idx == next_idx {
        return;
    }
    let fibers = &mut *addr_of_mut!(FIBERS);
    fibers[prev_idx].saved_frame = *sched_frame_ptr_mut();
    fibers[prev_idx].saved_env = *sched_current_env_ptr_mut();
    let le = *addr_of!(LANG_ERROR_PTR) as *mut LangErrRecord;
    if !le.is_null() {
        fibers[prev_idx].saved_lang_err = read(le);
    }

    *addr_of_mut!(CUR_FIBER) = next_idx;
    *sched_frame_ptr_mut() = fibers[next_idx].saved_frame;
    *sched_current_env_ptr_mut() = fibers[next_idx].saved_env;
    if !le.is_null() {
        write(le, fibers[next_idx].saved_lang_err);
    }
    SwitchToFiber(fibers[next_idx].fiber);
}

unsafe fn find_next_runnable(start_after: usize) -> Option<usize> {
    let fibers = &*addr_of!(FIBERS);
    for off in 1..=MAX_FIBERS {
        let idx = (start_after + off) % MAX_FIBERS;
        if fibers[idx].state == FiberState::Runnable && !fibers[idx].fiber.is_null() {
            return Some(idx);
        }
    }
    None
}

unsafe fn wake_fiber(idx: usize) {
    let fibers = &mut *addr_of_mut!(FIBERS);
    if fibers[idx].state == FiberState::Parked {
        fibers[idx].state = FiberState::Runnable;
    }
}

unsafe fn close_port_no_reply(port_id: i32) {
    if port_id < 0 || (port_id as usize) >= MAX_PORTS {
        return;
    }
    let p = &mut (*addr_of_mut!(PORTS))[port_id as usize];
    if p.state == PortState::Pending {
        p.state = PortState::ClosedNoReply;
        if p.waiter_fiber >= 0 {
            let wf = p.waiter_fiber as usize;
            p.waiter_fiber = -1;
            wake_fiber(wf);
        }
    }
}

unsafe fn yield_once() {
    let cur = *addr_of!(CUR_FIBER);
    if let Some(next) = find_next_runnable(cur) {
        if next != cur {
            switch_to(next);
            return;
        }
    }
    // If current fiber is Parked and nothing is Runnable, try to break deadlock
    // by stopping waiting actors or closing pending ports.
    let fibers = &*addr_of!(FIBERS);
    if fibers[cur].state == FiberState::Parked {
        let actors = &mut *addr_of_mut!(ACTORS);
        let mut woke_any = false;
        for a in actors.iter_mut() {
            if a.in_use && !a.finished {
                a.stopped = true;
                if a.waiting_recv {
                    a.waiting_recv = false;
                    wake_fiber(a.fiber_idx);
                    woke_any = true;
                }
            }
        }
        if woke_any {
            if let Some(next) = find_next_runnable(cur) {
                switch_to(next);
                return;
            }
        }
        let ports = &mut *addr_of_mut!(PORTS);
        for p in ports.iter_mut() {
            if p.state == PortState::Pending && p.waiter_fiber >= 0 {
                p.state = PortState::ClosedNoReply;
                let wf = p.waiter_fiber as usize;
                p.waiter_fiber = -1;
                wake_fiber(wf);
            }
        }
        if let Some(next) = find_next_runnable(cur) {
            switch_to(next);
        }
    }
}

unsafe fn alloc_fiber_slot() -> Option<usize> {
    let fibers = &mut *addr_of_mut!(FIBERS);
    for idx in 1..MAX_FIBERS {
        if fibers[idx].state == FiberState::Free {
            return Some(idx);
        }
    }
    None
}

unsafe fn alloc_port_slot() -> Option<usize> {
    let ports = &mut *addr_of_mut!(PORTS);
    for idx in 0..MAX_PORTS {
        if ports[idx].state == PortState::Free {
            return Some(idx);
        }
    }
    None
}

unsafe fn invoke_cell_fn(fn_addr: u64, arity: u32, args: &[Cell; MAX_ARGS], dst: *mut Cell) {
    match arity {
        0 => {
            let f: extern "system" fn(*mut Cell) = core::mem::transmute(fn_addr as usize);
            f(dst);
        }
        1 => {
            let f: extern "system" fn(*const Cell, *mut Cell) =
                core::mem::transmute(fn_addr as usize);
            f(&args[0], dst);
        }
        2 => {
            let f: extern "system" fn(*const Cell, *const Cell, *mut Cell) =
                core::mem::transmute(fn_addr as usize);
            f(&args[0], &args[1], dst);
        }
        3 => {
            let f: extern "system" fn(*const Cell, *const Cell, *const Cell, *mut Cell) =
                core::mem::transmute(fn_addr as usize);
            f(&args[0], &args[1], &args[2], dst);
        }
        4 => {
            let f: extern "system" fn(
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *mut Cell,
            ) = core::mem::transmute(fn_addr as usize);
            f(&args[0], &args[1], &args[2], &args[3], dst);
        }
        5 => {
            let f: extern "system" fn(
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *mut Cell,
            ) = core::mem::transmute(fn_addr as usize);
            f(&args[0], &args[1], &args[2], &args[3], &args[4], dst);
        }
        6 => {
            let f: extern "system" fn(
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *mut Cell,
            ) = core::mem::transmute(fn_addr as usize);
            f(
                &args[0],
                &args[1],
                &args[2],
                &args[3],
                &args[4],
                &args[5],
                dst,
            );
        }
        7 => {
            let f: extern "system" fn(
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *mut Cell,
            ) = core::mem::transmute(fn_addr as usize);
            f(
                &args[0],
                &args[1],
                &args[2],
                &args[3],
                &args[4],
                &args[5],
                &args[6],
                dst,
            );
        }
        _ => {
            let f: extern "system" fn(
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *const Cell,
                *mut Cell,
            ) = core::mem::transmute(fn_addr as usize);
            f(
                &args[0],
                &args[1],
                &args[2],
                &args[3],
                &args[4],
                &args[5],
                &args[6],
                &args[7],
                dst,
            );
        }
    }
}

extern "system" fn fiber_trampoline(param: *mut c_void) {
    unsafe {
        let idx = param as usize;
        let (kind, fn_addr, arity) = {
            let f = &(*addr_of!(FIBERS))[idx];
            (f.kind, f.fn_addr, f.arity)
        };
        let mut dst = EMPTY;
        match kind {
            FiberKind::Future(port_idx) => {
                let mut prev_env: u64 = 0;
                let closure_ptr = addr_of!((*addr_of!(FIBERS))[idx].args[0]);
                let code_ptr = mn_coll_closure_enter(closure_ptr, &mut prev_env);
                if code_ptr != 0 {
                    let f: extern "system" fn(*mut Cell) = core::mem::transmute(code_ptr as usize);
                    f(&mut dst);
                }
                mn_coll_closure_leave(closure_ptr, prev_env);

                let le = *addr_of!(LANG_ERROR_PTR) as *mut LangErrRecord;
                let err = if !le.is_null() {
                    read(le)
                } else {
                    LangErrRecord::zero()
                };
                if err.flag != 0 {
                    write(le, LangErrRecord::zero());
                    sched_cell_drop_slot(&mut dst);
                    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
                    if port.detached {
                        if err.ptr != 0 {
                            ac_rt_own_free(err.ptr as *mut u8);
                        }
                        port.state = PortState::Consumed;
                    } else {
                        port.err_ptr = err.ptr as *mut u8;
                        port.err_len = err.len;
                        port.state = PortState::Failed;
                        if port.waiter_fiber >= 0 {
                            let wf = port.waiter_fiber as usize;
                            port.waiter_fiber = -1;
                            wake_fiber(wf);
                        }
                    }
                } else {
                    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
                    if port.detached {
                        sched_cell_drop_slot(&mut dst);
                        port.state = PortState::Consumed;
                    } else {
                        port.val = dst;
                        port.state = PortState::Published;
                        if port.waiter_fiber >= 0 {
                            let wf = port.waiter_fiber as usize;
                            port.waiter_fiber = -1;
                            wake_fiber(wf);
                        }
                    }
                }
            }
            FiberKind::Actor(actor_idx) => {
                let args = &(*addr_of!(FIBERS))[idx].args;
                invoke_cell_fn(fn_addr, arity, args, &mut dst);
                sched_cell_drop_slot(&mut dst);
                clear_cur_lang_error();

                let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
                a.finished = true;
                a.stopped = true;
                if a.reply_port >= 0 {
                    let rp = a.reply_port;
                    a.reply_port = -1;
                    close_port_no_reply(rp);
                }
                while a.len > 0 {
                    let pos = a.head;
                    a.head = (a.head + 1) % MAILBOX_CAP;
                    a.len -= 1;
                    sched_cell_drop_slot(&mut a.queue[pos].val);
                    if a.queue[pos].port >= 0 {
                        close_port_no_reply(a.queue[pos].port);
                        a.queue[pos].port = -1;
                    }
                }
                for p in 0..a.parked_len {
                    wake_fiber(a.parked_senders[p]);
                }
                a.parked_len = 0;
            }
            FiberKind::Go => {
                let args = &(*addr_of!(FIBERS))[idx].args;
                invoke_cell_fn(fn_addr, arity, args, &mut dst);
                sched_cell_drop_slot(&mut dst);
                clear_cur_lang_error();
            }
            FiberKind::Main => {}
        }

        let fibers = &mut *addr_of_mut!(FIBERS);
        for i in 0..(arity as usize).min(MAX_ARGS) {
            sched_cell_drop_slot(&mut fibers[idx].args[i]);
        }
        fibers[idx].state = FiberState::Finished;

        if let Some(next) = find_next_runnable(idx) {
            switch_to(next);
        } else {
            // Fallback to main fiber
            switch_to(0);
        }
    }
}

unsafe fn spawn_fiber(
    kind: FiberKind,
    fn_addr: u64,
    arity: u32,
    args_ptrs: *const *const Cell,
    singleton_cell: Option<*const Cell>,
) -> Option<usize> {
    let idx = alloc_fiber_slot()?;
    let f = &mut (*addr_of_mut!(FIBERS))[idx];
    *f = FiberSlot::empty();
    f.state = FiberState::Runnable;
    f.kind = kind;
    f.fn_addr = fn_addr;
    f.arity = arity;
    if let Some(sc) = singleton_cell {
        f.arity = 1;
        if sched_cell_clone_into(&mut f.args[0], sc) != 0 {
            f.state = FiberState::Free;
            return None;
        }
    } else {
        for i in 0..(arity as usize).min(MAX_ARGS) {
            let src = read(args_ptrs.add(i));
            if sched_cell_clone_into(&mut f.args[i], src) != 0 {
                for j in 0..i {
                    sched_cell_drop_slot(&mut f.args[j]);
                }
                f.state = FiberState::Free;
                return None;
            }
        }
    }
    let fiber = CreateFiber(0, fiber_trampoline, idx as *mut c_void);
    if fiber.is_null() {
        for i in 0..(f.arity as usize).min(MAX_ARGS) {
            sched_cell_drop_slot(&mut f.args[i]);
        }
        f.state = FiberState::Free;
        return None;
    }
    f.fiber = fiber;
    Some(idx)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_init(lang_error_ptr: *mut u8) {
    *addr_of_mut!(LANG_ERROR_PTR) = lang_error_ptr;
    ensure_init();
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_spawn(
    dst: *mut Cell,
    fn_addr: u64,
    arity: u32,
    cap: i32,
    args_ptrs: *const *const Cell,
    singleton: i32,
) -> i32 {
    ensure_init();
    if cap < 1 {
        set_lang_error_bytes(b"task mailbox capacity must be at least 1");
        return -3;
    }
    let actors = &mut *addr_of_mut!(ACTORS);
    if singleton != 0 {
        for (i, a) in actors.iter().enumerate() {
            if a.in_use && a.singleton && a.fn_addr == fn_addr && !a.stopped && !a.finished {
                *dst = Cell {
                    bits: i as u64,
                    owned: 0,
                };
                return 0;
            }
        }
    }
    let mut actor_idx = usize::MAX;
    for (i, a) in actors.iter().enumerate() {
        if !a.in_use {
            actor_idx = i;
            break;
        }
    }
    if actor_idx == usize::MAX {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    }
    let Some(fiber_idx) = spawn_fiber(FiberKind::Actor(actor_idx), fn_addr, arity, args_ptrs, None)
    else {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    };
    let a = &mut actors[actor_idx];
    *a = ActorSlot::empty();
    a.in_use = true;
    a.fn_addr = fn_addr;
    a.singleton = singleton != 0;
    a.cap = (cap as usize).min(MAILBOX_CAP);
    a.fiber_idx = fiber_idx;
    sched_cell_drop_slot(dst);
    *dst = Cell {
        bits: actor_idx as u64,
        owned: 0,
    };
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_go(
    fn_addr: u64,
    arity: u32,
    args_ptrs: *const *const Cell,
) -> i32 {
    ensure_init();
    if spawn_fiber(FiberKind::Go, fn_addr, arity, args_ptrs, None).is_none() {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    }
    0
}

unsafe fn enqueue_msg(handle: i32, msg: *const Cell, port: i32) -> i32 {
    ensure_init();
    if handle < 0 || (handle as usize) >= MAX_ACTORS {
        set_lang_error_bytes(b"unknown task handle");
        return -1;
    }
    let actor_idx = handle as usize;
    loop {
        let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
        if !a.in_use || a.stopped || a.finished {
            set_lang_error_bytes(b"send on a closed task");
            return -2;
        }
        if a.len < a.cap {
            let mut cloned = EMPTY;
            if sched_cell_clone_into(&mut cloned, msg) != 0 {
                set_lang_error_bytes(b"scheduler resource limit exceeded");
                return -4;
            }
            let pos = (a.head + a.len) % MAILBOX_CAP;
            a.queue[pos] = Mail { val: cloned, port };
            a.len += 1;
            if a.waiting_recv {
                a.waiting_recv = false;
                wake_fiber(a.fiber_idx);
            }
            yield_once();
            return 0;
        }
        // Backpressure: park current fiber on actor
        let cur = *addr_of!(CUR_FIBER);
        if a.parked_len < MAX_PARKED_SENDERS {
            a.parked_senders[a.parked_len] = cur;
            a.parked_len += 1;
        }
        (*addr_of_mut!(FIBERS))[cur].state = FiberState::Parked;
        yield_once();
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_send(handle: i32, msg: *const Cell) -> i32 {
    enqueue_msg(handle, msg, -1)
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_ask(
    dst: *mut Cell,
    handle: i32,
    msg: *const Cell,
) -> i32 {
    ensure_init();
    let Some(port_idx) = alloc_port_slot() else {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    };
    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
    *port = PortSlot::empty();
    port.state = PortState::Pending;
    let status = enqueue_msg(handle, msg, port_idx as i32);
    if status != 0 {
        *port = PortSlot::empty();
        return status;
    }
    sched_cell_drop_slot(dst);
    *dst = Cell {
        bits: port_idx as u64,
        owned: 0,
    };
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_reply(val: *const Cell) -> i32 {
    ensure_init();
    let cur = *addr_of!(CUR_FIBER);
    let FiberKind::Actor(actor_idx) = (*addr_of!(FIBERS))[cur].kind else {
        set_lang_error_bytes(b"reply is only legal while handling an ask message");
        return -5;
    };
    let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
    if a.reply_port < 0 {
        set_lang_error_bytes(b"reply is only legal while handling an ask message");
        return -5;
    }
    let port_idx = a.reply_port as usize;
    a.reply_port = -1;
    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
    if port.detached || port.state != PortState::Pending {
        return 0;
    }
    let mut cloned = EMPTY;
    if sched_cell_clone_into(&mut cloned, val) != 0 {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    }
    port.val = cloned;
    port.state = PortState::Published;
    if port.waiter_fiber >= 0 {
        let wf = port.waiter_fiber as usize;
        port.waiter_fiber = -1;
        wake_fiber(wf);
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_stop(handle: i32) -> i32 {
    ensure_init();
    if handle < 0 || (handle as usize) >= MAX_ACTORS {
        set_lang_error_bytes(b"unknown task handle");
        return -1;
    }
    let a = &mut (*addr_of_mut!(ACTORS))[handle as usize];
    if !a.in_use {
        set_lang_error_bytes(b"unknown task handle");
        return -1;
    }
    a.stopped = true;
    if a.waiting_recv {
        a.waiting_recv = false;
        wake_fiber(a.fiber_idx);
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_sleep(ms: i32) -> i32 {
    ensure_init();
    yield_once();
    if ms > 0 {
        let cur = *addr_of!(CUR_FIBER);
        if find_next_runnable(cur).is_none() {
            Sleep((ms as u32).min(100));
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_future(dst: *mut Cell, closure: *const Cell) -> i32 {
    ensure_init();
    let Some(port_idx) = alloc_port_slot() else {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    };
    let mut cloned = EMPTY;
    if sched_cell_clone_into(&mut cloned, closure) != 0 {
        set_lang_error_bytes(b"scheduler resource limit exceeded");
        return -4;
    }
    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
    *port = PortSlot::empty();
    port.state = PortState::Deferred;
    port.closure = cloned;
    sched_cell_drop_slot(dst);
    *dst = Cell {
        bits: port_idx as u64,
        owned: 0,
    };
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_detach(future: i32) -> i32 {
    ensure_init();
    if future < 0 || (future as usize) >= MAX_PORTS {
        return 0;
    }
    let port_idx = future as usize;
    let port = &mut (*addr_of_mut!(PORTS))[port_idx];
    port.detached = true;
    if port.state == PortState::Deferred {
        port.state = PortState::Pending;
        let closure_ptr = addr_of!(port.closure);
        if spawn_fiber(FiberKind::Future(port_idx), 0, 1, null_mut(), Some(closure_ptr)).is_none() {
            set_lang_error_bytes(b"scheduler resource limit exceeded");
            return -4;
        }
        sched_cell_drop_slot(&mut port.closure);
    } else if port.state == PortState::Published {
        sched_cell_drop_slot(&mut port.val);
        port.state = PortState::Consumed;
    }
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_await(dst: *mut Cell, future: i32) -> i32 {
    ensure_init();
    if future < 0 || (future as usize) >= MAX_PORTS {
        set_lang_error_bytes(b"await on an already-consumed future");
        return -6;
    }
    let port_idx = future as usize;
    let cur = *addr_of!(CUR_FIBER);
    {
        let port = &mut (*addr_of_mut!(PORTS))[port_idx];
        if port.detached || port.state == PortState::Consumed || port.state == PortState::Free {
            set_lang_error_bytes(b"await on an already-consumed future");
            return -6;
        }
        if port.state == PortState::Deferred {
            port.state = PortState::Pending;
            let closure_ptr = addr_of!(port.closure);
            if spawn_fiber(
                FiberKind::Future(port_idx),
                0,
                1,
                null_mut(),
                Some(closure_ptr),
            )
            .is_none()
            {
                set_lang_error_bytes(b"scheduler resource limit exceeded");
                return -4;
            }
            sched_cell_drop_slot(&mut port.closure);
        }
    }
    loop {
        let state = (*addr_of!(PORTS))[port_idx].state;
        match state {
            PortState::Pending => {
                (*addr_of_mut!(PORTS))[port_idx].waiter_fiber = cur as i32;
                (*addr_of_mut!(FIBERS))[cur].state = FiberState::Parked;
                yield_once();
            }
            PortState::Published => {
                let port = &mut (*addr_of_mut!(PORTS))[port_idx];
                sched_cell_drop_slot(dst);
                *dst = port.val;
                port.val = EMPTY;
                port.state = PortState::Consumed;
                return 0;
            }
            PortState::Failed => {
                let port = &mut (*addr_of_mut!(PORTS))[port_idx];
                let le = *addr_of!(LANG_ERROR_PTR) as *mut LangErrRecord;
                if !le.is_null() {
                    clear_cur_lang_error();
                    let rec = LangErrRecord {
                        flag: 1,
                        pad: 0,
                        ptr: port.err_ptr as i64,
                        len: port.err_len,
                        pad2: 0,
                    };
                    write(le, rec);
                    port.err_ptr = null_mut();
                    port.err_len = 0;
                    port.state = PortState::Consumed;
                } else {
                    if !port.err_ptr.is_null() {
                        ac_rt_own_free(port.err_ptr);
                        port.err_ptr = null_mut();
                    }
                    port.state = PortState::Consumed;
                    set_lang_error_bytes(b"future failed");
                }
                return -1;
            }
            PortState::ClosedNoReply => {
                (*addr_of_mut!(PORTS))[port_idx].state = PortState::Consumed;
                set_lang_error_bytes(b"task closed without replying");
                return -10;
            }
            _ => {
                set_lang_error_bytes(b"await on an already-consumed future");
                return -6;
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_recv(dst: *mut Cell) -> i32 {
    ensure_init();
    let cur = *addr_of!(CUR_FIBER);
    let FiberKind::Actor(actor_idx) = (*addr_of!(FIBERS))[cur].kind else {
        set_lang_error_bytes(b"scheduler operation outside a task driver");
        return -9;
    };
    {
        let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
        if a.reply_port >= 0 {
            let rp = a.reply_port;
            a.reply_port = -1;
            close_port_no_reply(rp);
        }
    }
    loop {
        let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
        if a.len > 0 {
            let pos = a.head;
            a.head = (a.head + 1) % MAILBOX_CAP;
            a.len -= 1;
            let mail = a.queue[pos];
            a.queue[pos] = Mail::empty();
            sched_cell_drop_slot(dst);
            *dst = mail.val;
            a.reply_port = mail.port;
            a.recv_real = true;
            if a.parked_len > 0 {
                let wf = a.parked_senders[0];
                for i in 1..a.parked_len {
                    a.parked_senders[i - 1] = a.parked_senders[i];
                }
                a.parked_len -= 1;
                wake_fiber(wf);
            }
            return 0;
        }
        if a.stopped {
            a.recv_real = false;
            sched_cell_drop_slot(dst);
            *dst = EMPTY;
            return 0;
        }
        a.waiting_recv = true;
        (*addr_of_mut!(FIBERS))[cur].state = FiberState::Parked;
        yield_once();
    }
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_port(dst: *mut Cell) -> i32 {
    ensure_init();
    let cur = *addr_of!(CUR_FIBER);
    let rp = match (*addr_of!(FIBERS))[cur].kind {
        FiberKind::Actor(actor_idx) => (*addr_of!(ACTORS))[actor_idx].reply_port,
        _ => -1,
    };
    sched_cell_drop_slot(dst);
    *dst = Cell {
        bits: rp as i64 as u64,
        owned: 0,
    };
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_stopping(dst: *mut Cell) -> i32 {
    ensure_init();
    let cur = *addr_of!(CUR_FIBER);
    let val = match (*addr_of!(FIBERS))[cur].kind {
        FiberKind::Actor(actor_idx) => {
            let a = &mut (*addr_of_mut!(ACTORS))[actor_idx];
            if a.recv_real {
                a.recv_real = false;
                0
            } else {
                a.stopped as i32
            }
        }
        _ => 1,
    };
    sched_cell_drop_slot(dst);
    *dst = Cell {
        bits: val as u64,
        owned: 0,
    };
    0
}

#[no_mangle]
pub unsafe extern "system" fn mn_coll_sched_drain() {
    if !*addr_of!(INITIALIZED) {
        return;
    }
    // 1. Run any deferred detached futures or runnable fibers first so `go`
    // tasks and detached futures finish before actors are asked to stop.
    loop {
        let mut progressed = false;
        for idx in 1..MAX_FIBERS {
            if (*addr_of!(FIBERS))[idx].state == FiberState::Runnable {
                switch_to(idx);
                progressed = true;
                break;
            }
        }
        if !progressed {
            break;
        }
    }
    // 2. Stop all remaining active actors so they drain queued messages and run stop().
    loop {
        let mut progressed = false;
        let actors = &mut *addr_of_mut!(ACTORS);
        for a in actors.iter_mut() {
            if a.in_use && !a.finished {
                a.stopped = true;
                if a.waiting_recv {
                    a.waiting_recv = false;
                    wake_fiber(a.fiber_idx);
                }
            }
        }
        for idx in 1..MAX_FIBERS {
            if (*addr_of!(FIBERS))[idx].state == FiberState::Runnable {
                switch_to(idx);
                progressed = true;
                break;
            }
        }
        if !progressed {
            break;
        }
    }

    // 2. Clean up all fibers, actors, and ports so mn_coll_exit_audit sees 0 leaks.
    let fibers = &mut *addr_of_mut!(FIBERS);
    for idx in 1..MAX_FIBERS {
        for i in 0..MAX_ARGS {
            sched_cell_drop_slot(&mut fibers[idx].args[i]);
        }
        if !fibers[idx].fiber.is_null() {
            DeleteFiber(fibers[idx].fiber);
            fibers[idx].fiber = null_mut();
        }
        fibers[idx] = FiberSlot::empty();
    }
    let actors = &mut *addr_of_mut!(ACTORS);
    for a in actors.iter_mut() {
        if a.in_use {
            for m in a.queue.iter_mut() {
                sched_cell_drop_slot(&mut m.val);
            }
            *a = ActorSlot::empty();
        }
    }
    let ports = &mut *addr_of_mut!(PORTS);
    for p in ports.iter_mut() {
        sched_cell_drop_slot(&mut p.val);
        sched_cell_drop_slot(&mut p.closure);
        if !p.err_ptr.is_null() {
            ac_rt_own_free(p.err_ptr);
            p.err_ptr = null_mut();
        }
        *p = PortSlot::empty();
    }
}
