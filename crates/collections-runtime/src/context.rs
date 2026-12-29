//! Per-root collection arena, allocation budget and committed storage. The
//! text runtime owns the exclusive lease. Epoch scratch (retired lists and
//! staged storage) never crosses a successful leave.
use super::*;
extern crate std;
use self::std::boxed::Box;
use ac_text_runtime::context::{self, Extension};

struct Domain {
    arena: arena::Arena,
    state: State,
    installed: bool,
    work: u64,
    cancel_after: u64,
    storage: [StorageEntry; STORAGE_CAP],
    storage_len: usize,
    version: i64,
    globals: *mut Cell,
    global_count: u64,
}

// Only a quiescent, disconnected domain can move between host threads.
unsafe impl Send for Domain {}

fn create() -> Box<dyn Extension> {
    Box::new(Domain {
        arena: arena::EMPTY_ARENA,
        state: EMPTY_STATE,
        installed: false,
        work: 0,
        cancel_after: u64::MAX,
        storage: [EMPTY_ENTRY; STORAGE_CAP],
        storage_len: 0,
        version: 0,
        globals: null_mut(),
        global_count: 0,
    })
}

unsafe impl Extension for Domain {
    unsafe fn exchange(&mut self) {
        use core::ptr::{addr_of_mut, swap};
        swap(addr_of_mut!(arena::ARENA), &mut self.arena);
        swap(addr_of_mut!(STATE), &mut self.state);
        swap(addr_of_mut!(INSTALLED), &mut self.installed);
        swap(addr_of_mut!(WORK), &mut self.work);
        swap(addr_of_mut!(CANCEL_AFTER), &mut self.cancel_after);
        swap(addr_of_mut!(STORAGE), &mut self.storage);
        swap(addr_of_mut!(STORAGE_LEN), &mut self.storage_len);
        swap(addr_of_mut!(STORAGE_VERSION), &mut self.version);
        swap(addr_of_mut!(GLOBAL_CELLS), &mut self.globals);
        swap(addr_of_mut!(GLOBAL_COUNT), &mut self.global_count);
    }
    unsafe fn busy(&self) -> bool {
        !state().frame.is_null() || STAGING || STAGED_LEN != 0 || LISTS_OPEN || RETIRED_LEN != 0
    }
    unsafe fn retire(&mut self) -> bool {
        // Only state.release may destroy guest handles. The arena contains
        // all remaining text, ledger, storage, frame slab and node pool pages.
        let live = state();
        if live.nodes != 0 || live.frame_slab_top != 0 || !live.place_head.is_null() {
            return false;
        }
        arena::release_domain(&mut live.node_bitmap)
    }
}

#[no_mangle]
pub extern "system" fn ac_rt_context_enter(root: usize) -> i32 {
    let result = context::enter(root, Some(create));
    if result != 0 {
        return result;
    }
    // A desktop host may seed persistent storage before init. Install
    // allocator hooks and the hosted arena limit before the first seed.
    if unsafe { !INSTALLED } {
        let ready = mn_coll_init_hosted(1 << 20, 1 << 30);
        if ready != 0 {
            context::finish(root, true);
            return ready;
        }
    }
    0
}
#[no_mangle]
pub extern "system" fn ac_rt_context_leave(root: usize) -> i32 {
    context::finish(root, false)
}
#[no_mangle]
pub extern "system" fn ac_rt_context_drop(root: usize) -> i32 {
    context::finish(root, true)
}

#[cfg(test)]
mod tests {
    use super::std::thread;
    use super::*;

    #[test]
    fn byte_and_list_rollback_keep_exactly_one_live_owner_per_root() {
        extern "system" {
            fn ac_rt_epoch_begin(state: *mut u8) -> i32;
            fn ac_rt_epoch_rollback() -> i32;
            fn ac_rt_epoch_commit() -> i32;
        }
        // Same byte layout as the wrapper: one list followed by a scalar,
        // a 24-byte snapshot of the cells, then two deferred free slots.
        let mut states = [[0u64; 18]; 2];
        let roots = states.each_mut().map(|row| {
            row[0] = 0x1165_aced_0001;
            row[2] = 2;
            row[3] = 112;
            row[6] = 24;
            row[7] = 64;
            row.as_mut_ptr().cast::<u8>()
        });
        for root in roots {
            assert_eq!(ac_rt_context_enter(root as usize), 0);
            unsafe { assert_eq!(mn_coll_list_new(root.add(64).cast(), 0), 0) };
            assert_eq!(ac_rt_context_leave(root as usize), 0);
        }
        for rollback in [true, false, true] {
            for (i, root) in roots.into_iter().enumerate() {
                let key = root as usize;
                let other = roots[1 - i];
                let mut snapshot = [0u64, 0, 64];
                let snap = snapshot.as_mut_ptr().cast::<u8>();
                assert_eq!(ac_rt_context_enter(key), 0);
                assert_eq!(ac_rt_context_enter(other as usize), context::REENTRANT);
                unsafe {
                    let slot = root.add(64).cast::<Cell>();
                    let scalar = root.add(80).cast::<u64>();
                    let before = scalar.read();
                    assert_eq!(mn_coll_live_nodes(), 1);
                    assert_eq!(mn_coll_epoch_lists_begin(other, snap, 1), context::WRONG_OWNER);
                    assert_eq!(mn_coll_epoch_lists_begin(root, snap, 1), 0);
                    assert_eq!(ac_rt_epoch_begin(root), 0);
                    assert_eq!(ac_rt_context_leave(key), context::BUSY);
                    assert_ne!(mn_coll_epoch_lists_commit(other, snap, 1), 0);
                    assert_ne!(mn_coll_epoch_lists_rollback(root, snap, 0), 0);
                    for _ in 0..3 {
                        mn_coll_drop_deferred(slot);
                        assert_eq!(mn_coll_list_new(slot, 0), 0);
                    }
                    scalar.write(before + 1);
                    if rollback {
                        assert_eq!(ac_rt_epoch_rollback(), 0);
                        assert_eq!(mn_coll_epoch_lists_rollback(root, snap, 1), 0);
                        assert_eq!(scalar.read(), before);
                    } else {
                        assert_eq!(ac_rt_epoch_commit(), 0);
                        assert_eq!(mn_coll_epoch_lists_commit(root, snap, 1), 0);
                        assert_eq!(scalar.read(), before + 1);
                    }
                    assert_eq!(mn_coll_live_nodes(), 1);
                    assert_eq!(mn_coll_list_len((*slot).bits), 0);
                }
                assert_eq!(ac_rt_context_leave(key), 0);
            }
        }
        for root in roots {
            assert_eq!(ac_rt_context_enter(root as usize), 0);
            unsafe {
                mn_coll_drop(root.add(64).cast());
                assert_eq!(mn_coll_live_nodes(), 0);
            }
            assert_eq!(ac_rt_context_drop(root as usize), 0);
        }
    }

    #[test]
    fn replaced_lists_release_one_owner_on_commit_and_rollback() {
        for rollback in [false, true] {
            let mut current = EMPTY;
            let root = core::ptr::addr_of_mut!(current);
            let key = root as usize;
            let mut snapshot = [0u64; 3]; // One Cell and its offset (0).
            let snap = snapshot.as_mut_ptr().cast::<u8>();
            assert_eq!(ac_rt_context_enter(key), 0);
            unsafe {
                assert_eq!(mn_coll_list_new(root, 0), 0);
                assert_eq!(mn_coll_epoch_lists_begin(root.cast(), snap, 1), 0);
                for _ in 0..3 {
                    mn_coll_drop_deferred(root);
                    assert_eq!(mn_coll_list_new(root, 0), 0);
                }
                let status = if rollback {
                    mn_coll_epoch_lists_rollback(root.cast(), snap, 1)
                } else {
                    mn_coll_epoch_lists_commit(root.cast(), snap, 1)
                };
                assert_eq!(status, 0);
                assert_eq!(mn_coll_live_nodes(), 1);
                assert_eq!(mn_coll_list_len(current.bits), 0);
                mn_coll_drop(root);
                assert_eq!(mn_coll_live_nodes(), 0);
            }
            assert_eq!(ac_rt_context_drop(key), 0);
        }
    }

    #[test]
    fn interleaved_storage_and_wrong_owner() {
        let keys = [0u8; 2];
        let a = keys.as_ptr() as usize;
        let b = a + 1;
        for (key, n) in [(a, 1u8), (b, 2)] {
            assert_eq!(ac_rt_context_enter(key), 0);
            assert_eq!(ac_rt_context_enter(key), context::REENTRANT);
            unsafe {
                assert_eq!(ac_rt_storage_version(), 0);
                assert_eq!(ac_rt_storage_set(b"k".as_ptr(), 1, &n, 1), 0);
                assert_eq!(ac_rt_storage_version(), 1);
            }
            assert_eq!(context::ac_rt_context_state(key, 1), 0);
            assert_eq!(ac_rt_context_drop(key), context::BUSY);
            assert_eq!(ac_rt_context_leave(key), 0);
        }
        for (key, n) in [(a, 1u8), (b, 2)] {
            assert_eq!(ac_rt_context_enter(key), 0);
            assert_eq!(
                ac_rt_context_leave(if key == a { b } else { a }),
                context::WRONG_OWNER
            );
            let mut out = 0;
            assert_eq!(
                unsafe { ac_rt_storage_get(b"k".as_ptr(), 1, &mut out, 1) },
                1
            );
            assert_eq!(out, n);
            assert_eq!(context::ac_rt_context_state(key, 0), 0);
            assert_eq!(ac_rt_context_drop(key), 0);
        }
        assert_eq!(ac_rt_context_enter(a), 0);
        assert_eq!(unsafe { ac_rt_storage_version() }, 0);
        assert_eq!(ac_text_runtime::ac_rt_metadata_bytes(), 0);
        assert_eq!(ac_rt_context_drop(a), 0);
    }

    #[test]
    fn cross_thread_handoff_preserves_key_and_ledger() {
        let root = 0u8;
        let key = &root as *const u8 as usize;
        assert_eq!(ac_rt_context_enter(key), 0);
        assert_eq!(
            unsafe { ac_rt_storage_set(b"x".as_ptr(), 1, b"yes".as_ptr(), 3) },
            0
        );
        assert_eq!(ac_rt_context_leave(key), 0);
        thread::spawn(move || {
            assert_eq!(ac_rt_context_enter(key), 0);
            assert!(ac_text_runtime::ac_rt_metadata_bytes() > 0);
            let mut out = [0; 3];
            assert_eq!(
                unsafe { ac_rt_storage_get(b"x".as_ptr(), 1, out.as_mut_ptr(), 3) },
                3
            );
            assert_eq!(&out, b"yes");
            assert_eq!(ac_rt_context_drop(key), 0);
        })
        .join()
        .unwrap();
    }
}
