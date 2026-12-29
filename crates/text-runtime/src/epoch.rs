//! PLAN-1165 B-2: the call epoch of a state-root dispatch.
//!
//! The host allocates one zero-initialized state root per instance. The
//! module lays the root out (`acmod_state`); this module owns the epoch part:
//!
//! ```text
//! root + 0            epoch header     (HEADER_BYTES)
//! root + cells_off    cells            (cells_size bytes)
//! root + cells_off + cells_size  snapshot (cells_size bytes; begin copies)
//! root + queue_off    deferred-free queue (qcap entries of 16 bytes)
//! root + desc_off     str cell offsets  (desc_len entries of 8 bytes)
//! ```
//!
//! A generated entry (or text thunk) calls `ac_rt_epoch_begin(state)`, runs
//! the body, then `ac_rt_epoch_commit()` on success or
//! `ac_rt_epoch_rollback()` on failure:
//!
//! * every allocation made while an epoch is open carries a ledger id above
//!   the id recorded at `begin`;
//! * pre-existing buffers are deferred so a superseded value survives a
//!   rollback. Buffers created within this call can be reclaimed at once;
//! * `commit` releases exactly the queued pointers;
//! * `rollback` restores the snapshot and releases every epoch allocation
//!   that the restored cells do not reference — the cells' own values
//!   (including values taken out of a cell for the failed call) go away,
//!   exactly once.
//!
//! Queue overflow is a named status, never an immediate release (that would
//! break the rollback guarantee): the epoch is poisoned, `commit` refuses
//! without draining and the caller rolls back, releasing by ledger sweep.

use core::ptr::{addr_of, addr_of_mut, null_mut, read_volatile, write_volatile};

/// Header field offsets (bytes, root-relative). The module writes these in
/// `acmod.state.open.v1`; the runtime reads them.
pub const H_MAGIC: usize = 0;
pub const H_QLEN: usize = 8;
pub const H_QCAP: usize = 16;
pub const H_QOFF: usize = 24;
pub const H_DESC_OFF: usize = 32;
pub const H_DESC_LEN: usize = 40;
pub const H_CELLS_SIZE: usize = 48;
pub const H_CELLS_OFF: usize = 56;
/// The epoch header, in bytes (8-aligned; the module's `size` covers it).
pub const HEADER_BYTES: usize = 64;

/// The header tag a module must write before `begin` accepts the root.
pub const MAGIC: u64 = 0x1165_aced_0001;
/// One queue slot: the pointer (8 bytes) plus 8 reserved bytes.
pub const QUEUE_ENTRY: usize = 16;

/// `begin` on a root that already has an open epoch (single-threaded
/// dispatch means this is a host bug, not a nesting feature).
pub const ERR_NESTED: i32 = -32;
/// The deferred-free queue filled; the call is rolled back.
pub const ERR_QUEUE_FULL: i32 = -31;

static mut EPOCH_ROOT: *mut u8 = null_mut();
static mut EPOCH_START_ID: u32 = 0;
static mut EPOCH_POISON: bool = false;

unsafe fn root() -> *mut u8 {
    addr_of!(EPOCH_ROOT).read()
}

unsafe fn rd(base: *mut u8, off: usize) -> u64 {
    read_volatile(base.add(off) as *const u64)
}

unsafe fn wr(base: *mut u8, off: usize, value: u64) {
    write_volatile(base.add(off) as *mut u64, value);
}

/// The pointers the restored cells still own (the keep set of a rollback).
unsafe fn cell_still_owns(base: *mut u8, ptr: *mut u8) -> bool {
    let desc_off = rd(base, H_DESC_OFF) as usize;
    let desc_len = rd(base, H_DESC_LEN) as usize;
    let mut i = 0;
    while i < desc_len {
        let off = read_volatile(base.add(desc_off + i * 8) as *const u64) as usize;
        let cell = read_volatile(base.add(off) as *const u64) as *mut u8;
        if cell == ptr {
            return true;
        }
        i += 1;
    }
    false
}

/// Enqueue one pointer for the end of the call. A full queue poisons the
/// epoch; the pointer stays live and the rollback sweep releases it.
unsafe fn enqueue(base: *mut u8, ptr: *mut u8) {
    let qlen = rd(base, H_QLEN) as usize;
    let qcap = rd(base, H_QCAP) as usize;
    if qlen >= qcap {
        write_volatile(addr_of_mut!(EPOCH_POISON), true);
        crate::trace_line(|l| {
            l.s("QUEUE-OVERFLOW");
        });
        return;
    }
    let slot = base.add(rd(base, H_QOFF) as usize + qlen * QUEUE_ENTRY);
    write_volatile(slot as *mut u64, ptr as u64);
    wr(base, H_QLEN, (qlen + 1) as u64);
}

/// Poison the open epoch from a runtime that cannot answer a status: the
/// commit then refuses (`ERR_QUEUE_FULL`) and the entry rolls back.
#[no_mangle]
pub extern "system" fn ac_rt_epoch_poison() {
    unsafe {
        if !root().is_null() {
            write_volatile(addr_of_mut!(EPOCH_POISON), true);
        }
    }
}

/// Is an epoch open right now? (`owned_free` routes through the queue.)
pub(crate) unsafe fn active() -> bool {
    !root().is_null()
}

/// The open epoch's root (`owned_free` enqueues into it).
pub(crate) unsafe fn active_root() -> *mut u8 {
    root()
}

/// Return the validated entry iff `ptr` is in the ledger with an allocation id strictly above
/// `EPOCH_START_ID` (allocated inside the current open epoch, so it cannot be
/// referenced by the pre-epoch snapshot). Caller must hold `LedgerGuard::lock()`.
pub(crate) unsafe fn local_entry(ptr: *mut u8) -> Option<(usize, crate::LedgerEntry)> {
    let start = addr_of!(EPOCH_START_ID).read();
    crate::ledger_find(ptr).filter(|(_, e)| e.id > start)
}

/// A free while an epoch is open only enqueues.
pub(crate) unsafe fn defer_free(base: *mut u8, ptr: *mut u8) {
    enqueue(base, ptr);
}

/// Open the call epoch on `state`: snapshot the cells and start recording.
#[no_mangle]
pub extern "system" fn ac_rt_epoch_begin(state: *mut u8) -> i32 {
    #[cfg(all(feature = "static-host", windows))]
    if crate::context::ac_rt_context_state(state as usize, -1) != 0 {
        return crate::context::WRONG_OWNER;
    }
    unsafe {
        if state.is_null() || !root().is_null() {
            return ERR_NESTED;
        }
        if rd(state, H_MAGIC) != MAGIC {
            return crate::ERR_SHIM;
        }
        let cells = rd(state, H_CELLS_SIZE) as usize;
        let cells_off = rd(state, H_CELLS_OFF) as usize;
        let qcap = rd(state, H_QCAP) as usize;
        if cells == 0 || qcap == 0 || cells_off < HEADER_BYTES {
            return crate::ERR_SHIM;
        }
        // Snapshot = the cell table copied right after itself.
        crate::memcpy(
            state.add(cells_off + cells).cast(),
            state.add(cells_off).cast(),
            cells,
        );
        wr(state, H_QLEN, 0);
        let c = &mut *addr_of_mut!(crate::C);
        write_volatile(addr_of_mut!(EPOCH_START_ID), c.next_id);
        write_volatile(addr_of_mut!(EPOCH_POISON), false);
        write_volatile(addr_of_mut!(EPOCH_ROOT), state);
        0
    }
}

/// Commit: release every deferred pointer, then close the epoch. On a
/// poisoned epoch nothing is released and `ERR_QUEUE_FULL` comes back; the
/// caller must roll back instead.
#[no_mangle]
pub extern "system" fn ac_rt_epoch_commit() -> i32 {
    unsafe {
        let base = root();
        if base.is_null() {
            return 0;
        }
        if addr_of!(EPOCH_POISON).read() {
            return ERR_QUEUE_FULL;
        }
        let qlen = rd(base, H_QLEN) as usize;
        let qoff = rd(base, H_QOFF) as usize;
        {
            let mut guard = crate::LedgerGuard::lock();
            let c = guard.counters();
            let mut i = 0;
            while i < qlen {
                let p = read_volatile(base.add(qoff + i * QUEUE_ENTRY) as *const u64) as *mut u8;
                crate::release_locked(p, c);
                i += 1;
            }
            c.epoch_calls += 1;
        }
        wr(base, H_QLEN, 0);
        write_volatile(addr_of_mut!(EPOCH_ROOT), null_mut());
        0
    }
}

/// Roll back: restore the snapshot, release every epoch allocation the
/// restored cells do not reference, and close the epoch. A poisoned epoch
/// still rolls back fully; the caller then returns the named status.
#[no_mangle]
pub extern "system" fn ac_rt_epoch_rollback() -> i32 {
    unsafe {
        let base = root();
        if base.is_null() {
            return 0;
        }
        let cells = rd(base, H_CELLS_SIZE) as usize;
        let cells_off = rd(base, H_CELLS_OFF) as usize;
        // Lists have a separate deep snapshot. The subsequent list rollback
        // replaces the current owners with those clones and drops the retired
        // owners. Restoring their old bytes here would leak the replacements.
        #[cfg(all(feature = "static-host", windows))]
        crate::context::preserve_list_owners(base, cells_off, cells);
        crate::memcpy(
            base.add(cells_off).cast(),
            base.add(cells_off + cells).cast(),
            cells,
        );
        let start = addr_of!(EPOCH_START_ID).read();
        let poisoned = addr_of!(EPOCH_POISON).read();
        {
            let mut guard = crate::LedgerGuard::lock();
            let c = guard.counters();
            // PLAN-1172 (D-1097-20): a buffer the attempt deferred was owned
            // by something the attempt then dropped (a replaced storage
            // value, a removed list element's text). When it predates the
            // epoch and no restored cell owns it, nothing references it
            // after the restore: release it here — the id sweep below only
            // visits this epoch's own allocations.
            let qlen = rd(base, H_QLEN) as usize;
            let qoff = rd(base, H_QOFF) as usize;
            let mut i = 0;
            while i < qlen {
                let ptr = read_volatile(base.add(qoff + i * QUEUE_ENTRY) as *const u64) as *mut u8;
                if !ptr.is_null() && !cell_still_owns(base, ptr) {
                    if crate::ledger_find(ptr).is_some_and(|(_, e)| e.id <= start) {
                        crate::release_locked(ptr, c);
                    }
                }
                i += 1;
            }
            // Release one at a time and rescan: deleting from the open
            // addressing table relocates entries, so a single forward pass
            // could skip or double-visit.
            loop {
                let mut victim: *mut u8 = null_mut();
                let (ledger, cap, _) = crate::led_state();
                if !ledger.is_null() && cap != 0 {
                    let mut i = 0;
                    while i < cap {
                        let e = read_volatile(ledger.add(i));
                        if !e.ptr.is_null() && e.id > start && !cell_still_owns(base, e.ptr) {
                            victim = e.ptr;
                            break;
                        }
                        i += 1;
                    }
                }
                if victim.is_null() {
                    break;
                }
                crate::release_locked(victim, c);
            }
            c.epoch_rollbacks += 1;
        }
        wr(base, H_QLEN, 0);
        write_volatile(addr_of_mut!(EPOCH_ROOT), null_mut());
        write_volatile(addr_of_mut!(EPOCH_POISON), false);
        if poisoned {
            ERR_QUEUE_FULL
        } else {
            0
        }
    }
}

/// Is an epoch open? (probe/evidence surface; the generated code does not use it)
#[no_mangle]
pub extern "system" fn ac_rt_epoch_active() -> i32 {
    unsafe { i32::from(!root().is_null()) }
}

#[cfg(all(test, windows, feature = "static-host"))]
mod ledger_tests {
    use super::*;
    use crate::{context, ledger_find, ledger_insert, ledger_slot_hash, ledger_take, LedgerGuard};

    #[test]
    fn wrapped_cluster_and_epoch_ownership_survive_removal_and_resize() {
        let mut state = [0u64; 20];
        let ptr = state.as_mut_ptr().cast::<u8>();
        let key = ptr as usize;
        assert_eq!(context::enter(key, None), 0);
        let mut cluster = (1..).map(|n| (n * 8) as *mut u8)
            .filter(|p| ledger_slot_hash(*p as usize) & 31 == 31);
        let first = cluster.next().unwrap();
        let mid = cluster.next().unwrap();
        let last = cluster.next().unwrap();
        {
            let mut guard = LedgerGuard::lock();
            for (id, p) in [(1, first), (2, mid), (3, last)] {
                assert!(ledger_insert(p, 9, id, guard.counters()));
            }
            assert!(ledger_find(null_mut()).is_none());
            assert_eq!(ledger_find(last).unwrap().0, 1);
            assert_eq!(ledger_take(mid), Some((9, 2)));
            assert!(ledger_find(mid).is_none());
            assert_eq!(ledger_find(last).unwrap().0, 0);
            assert_eq!(ledger_take(first), Some((9, 1)));
            assert_eq!(ledger_find(last).unwrap().0, 31);
            assert_eq!(ledger_take(last), Some((9, 3)));
        }
        state[H_MAGIC / 8] = MAGIC;
        state[H_QCAP / 8] = 2;
        state[H_QOFF / 8] = 96;
        state[H_CELLS_SIZE / 8] = 16;
        state[H_CELLS_OFF / 8] = 64;
        state[H_DESC_OFF / 8] = 128;
        state[H_DESC_LEN / 8] = 1;
        state[16] = 64;
        let old = crate::try_alloc(8).unwrap().0;
        let prior = crate::try_alloc(8).unwrap().0;
        state[8] = old as u64;
        assert_eq!(ac_rt_epoch_begin(ptr), 0);
        let mut temps = [null_mut(); 96];
        for item in &mut temps {
            *item = crate::try_alloc(8).unwrap().0;
        }
        for p in temps {
            crate::owned_free(p);
        }
        assert_eq!(state[H_QLEN / 8], 0);
        {
            let mut guard = LedgerGuard::lock();
            let c = guard.counters();
            assert_eq!((c.live, c.live_bytes, c.free_attempts, c.frees), (2, 16, 96, 96));
            assert!(temps.iter().all(|p| ledger_find(*p).is_none()));
            assert!(ledger_find(old).is_some());
        }
        state[8] = crate::try_alloc(9).unwrap().0 as u64;
        crate::owned_free(old);
        crate::owned_free(prior);
        assert_eq!(state[H_QLEN / 8], 2);
        assert_eq!(ac_rt_epoch_rollback(), 0);
        assert_eq!(state[8], old as u64);
        {
            let mut guard = LedgerGuard::lock();
            assert!(ledger_find(old).is_some());
            assert!(ledger_find(prior).is_none());
            assert_eq!(guard.counters().live, 1);
            assert_eq!(guard.counters().invalid_frees, 0);
        }
        assert_eq!(ac_rt_epoch_begin(ptr), 0);
        crate::owned_free(old);
        state[8] = 0;
        assert_eq!(ac_rt_epoch_commit(), 0);
        assert_eq!(state[8], 0);
        assert_eq!(context::finish(key, true), 0);
    }
}
