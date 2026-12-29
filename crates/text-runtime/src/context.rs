//! Short, exclusive leases over the existing freestanding runtime. A host
//! can interleave roots (including across threads) without sharing an owner
//! ledger. Each root's address is stable from first enter to context_drop.
//! A raw, unguarded legacy caller must never run concurrently with this API.
use super::*;
use std::{
    boxed::Box,
    cell::RefCell,
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard},
};

pub const WRONG_OWNER: i32 = -51;
pub const REENTRANT: i32 = -52;
pub const BUSY: i32 = -53;
pub const UNAVAILABLE: i32 = -54;

// The collections runtime snapshots list cells before entering the text
// epoch. Its rollback needs the *current* owners, even though the text
// rollback restores the surrounding byte image first. The descriptor
// lives only between list begin and commit/rollback, under the same
// exclusive root lease as the two runtimes' other dispatch scratch.
#[derive(Clone, Copy)]
struct ListSnapshot {
    root: *mut u8,
    entries: *const u8,
    count: usize,
}
static mut LIST_SNAPSHOT: Option<ListSnapshot> = None;

/// # Safety
/// Caller owns the active root. Keep the snapshot of 24-byte entries
/// (16-byte list cell followed by its u64 root offset) valid until clearing
/// the registration, including across a failed or suspended dispatch.
pub unsafe fn set_list_snapshot(root: *mut u8, entries: *const u8, count: usize) {
    LIST_SNAPSHOT = Some(ListSnapshot { root, entries, count });
}

/// # Safety
/// Called under the same exclusive lease as set_list_snapshot.
pub unsafe fn close_list_snapshot(root: *mut u8, entries: *const u8, count: usize) -> bool {
    if !matches!(LIST_SNAPSHOT, Some(s) if s.root == root && s.entries == entries && s.count == count) {
        return false;
    }
    LIST_SNAPSHOT = None;
    true
}

pub(crate) unsafe fn preserve_list_owners(root: *mut u8, start: usize, size: usize) {
    let Some(snapshot) = LIST_SNAPSHOT else { return };
    if snapshot.root != root {
        return;
    }
    for index in 0..snapshot.count {
        let off = snapshot.entries.add(index * 24 + 16).cast::<u64>().read_unaligned() as usize;
        // Limit this exception to a whole list cell in the copied image.
        if off >= start && size >= 16 && off - start <= size - 16 {
            core::ptr::copy_nonoverlapping(root.add(off), root.add(off + size), 16);
        }
    }
}

/// # Safety
/// Implementors own any raw allocations they park, may move only quiescent
/// state across threads, and must restore the installed implementation on
/// the second exchange. Methods run under the registry's exclusive lease.
pub unsafe trait Extension: Send {
    unsafe fn exchange(&mut self);
    unsafe fn busy(&self) -> bool;
    unsafe fn retire(&mut self) -> bool;
}

struct Context {
    counters: Counters,
    ledger: *mut LedgerEntry,
    capacity: usize,
    len: usize,
    alloc: Option<AllocHook>,
    free: Option<FreeHook>,
    poll: Option<PollHook>,
    extension: Option<Box<dyn Extension>>,
    opened: bool,
}

// Pointers refer to the parked allocation domain. No pointer may be used
// except by the sole owner of the registry guard, and no frame may be live.
unsafe impl Send for Context {}

impl Context {
    fn new(extension: Option<Box<dyn Extension>>) -> Self {
        Self {
            counters: INITIAL_COUNTERS,
            ledger: core::ptr::null_mut(),
            capacity: 0,
            len: 0,
            alloc: None,
            free: None,
            poll: None,
            extension,
            opened: false,
        }
    }
    unsafe fn exchange(&mut self) {
        let _guard = LedgerGuard::lock();
        use core::ptr::{addr_of_mut, swap};
        swap(addr_of_mut!(C), &mut self.counters);
        swap(addr_of_mut!(LEDGER), &mut self.ledger);
        swap(addr_of_mut!(LED_CAP), &mut self.capacity);
        swap(addr_of_mut!(LED_LEN), &mut self.len);
        swap(addr_of_mut!(ALLOC_HOOK), &mut self.alloc);
        swap(addr_of_mut!(FREE_HOOK), &mut self.free);
        swap(addr_of_mut!(POLL_HOOK), &mut self.poll);
        POLL_HOOK_RAW.store(POLL_HOOK.map_or(0, |f| f as usize), AtomicOrdering::Release);
        if let Some(ext) = &mut self.extension {
            ext.exchange();
        }
    }
}

type Registry = HashMap<usize, Context>;
static ROOTS: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(HashMap::new()));
struct Lease {
    key: usize,
    roots: MutexGuard<'static, Registry>,
    retire: bool,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(ctx) = self.roots.get_mut(&self.key) {
            unsafe { ctx.exchange() };
        }
        if self.retire {
            self.roots.remove(&self.key);
        }
    }
}
std::thread_local! {
    static LEASE: RefCell<Option<Lease>> = const { RefCell::new(None) };
}

/// The guard stays on the entering thread until leave or drop. Do not call
/// arbitrary blocking host callbacks while holding it.
pub fn enter(key: usize, create: Option<fn() -> Box<dyn Extension>>) -> i32 {
    if key == 0 {
        return WRONG_OWNER;
    }
    LEASE
        .try_with(|cell| {
            let Ok(mut active) = cell.try_borrow_mut() else {
                return REENTRANT;
            };
            if active.is_some() {
                return REENTRANT;
            }
            let Ok(mut roots) = ROOTS.lock() else {
                return UNAVAILABLE;
            };
            if epoch::ac_rt_epoch_active() != 0 {
                return BUSY;
            }
            if !roots.contains_key(&key) && roots.try_reserve(1).is_err() {
                return UNAVAILABLE;
            }
            let ctx = roots
                .entry(key)
                .or_insert_with(|| Context::new(create.map(|f| f())));
            if ctx.extension.is_some() != create.is_some() {
                return WRONG_OWNER;
            }
            unsafe { ctx.exchange() };
            *active = Some(Lease {
                key,
                roots,
                retire: false,
            });
            0
        })
        .unwrap_or(UNAVAILABLE)
}

pub fn finish(key: usize, retire: bool) -> i32 {
    LEASE
        .try_with(|cell| {
            let Ok(mut active) = cell.try_borrow_mut() else {
                return REENTRANT;
            };
            let Some(guard) = active.as_mut() else {
                return WRONG_OWNER;
            };
            if guard.key != key {
                return WRONG_OWNER;
            }
            let Some(ctx) = guard.roots.get_mut(&key) else {
                return WRONG_OWNER;
            };
            if epoch::ac_rt_epoch_active() != 0
                || ctx
                    .extension
                    .as_ref()
                    .is_some_and(|ext| unsafe { ext.busy() })
                || (retire && ctx.opened)
            {
                return BUSY;
            }
            if retire {
                // Collections own a bounded arena (including all strings and
                // ledger pages); text-only contexts allocate via the process heap.
                let ok = match &mut ctx.extension {
                    Some(ext) => unsafe { ext.retire() },
                    None => ac_rt_release_idle_metadata() == 0,
                };
                if !ok {
                    return UNAVAILABLE;
                }
            }
            guard.retire = retire;
            drop(active.take());
            0
        })
        .unwrap_or(UNAVAILABLE)
}

/// Emitted state entry points report transition 1=open, 0=release and
/// -1=validate. Legacy single-root calls without a lease remain supported.
#[no_mangle]
pub extern "system" fn ac_rt_context_state(key: usize, transition: i32) -> i32 {
    LEASE
        .try_with(|cell| {
            let Ok(mut active) = cell.try_borrow_mut() else {
                return REENTRANT;
            };
            let Some(guard) = active.as_mut() else {
                return 0;
            };
            if guard.key != key {
                return WRONG_OWNER;
            }
            let Some(ctx) = guard.roots.get_mut(&key) else {
                return WRONG_OWNER;
            };
            match transition {
                1 if ctx.opened => BUSY,
                1 => {
                    ctx.opened = true;
                    0
                }
                0 => {
                    ctx.opened = false;
                    0
                }
                _ => 0,
            }
        })
        .unwrap_or(UNAVAILABLE)
}

#[no_mangle]
pub extern "system" fn ac_rt_text_context_enter(root: usize) -> i32 {
    enter(root, None)
}
#[no_mangle]
pub extern "system" fn ac_rt_text_context_leave(root: usize) -> i32 {
    finish(root, false)
}
#[no_mangle]
pub extern "system" fn ac_rt_text_context_drop(root: usize) -> i32 {
    finish(root, true)
}
