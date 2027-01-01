//! PLAN-1489: Bounded parallel function-unit emission scheduler for Spark AACE Bridge.
//!
//! Guarantees:
//! - Strict unit quota `K` (in-flight dispatched + executing + buffered completed units)
//!   and byte quota `W` (buffered completed object bytes awaiting ordered commit).
//! - Reserved progress path for `next_commit` (strict ascending dispatch + FIFO pop +
//!   non-blocking commit deposit for `next_commit`), preventing deadlock under any
//!   out-of-order completion schedule.
//! - Exclusive drain-and-run for legal units whose output bytes exceed `W`.
//! - Coordinator-exclusive ordered commit (`0..total`), preserving exact object
//!   sequence, cache publishing order, and ISA readback order.
//! - Exact serial first-error semantics: a later failure suppresses new dispatches at or
//!   after `first_error_idx` while allowing earlier indices (`< first_error_idx`) to
//!   complete so the smallest failing index always wins.
//! - Guaranteed scoped thread join (`std::thread::scope`) and quota release on every
//!   success or error exit.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Condvar, Mutex};

pub const DEFAULT_MAX_IN_FLIGHT_UNITS: usize = 16;
pub const DEFAULT_MAX_IN_FLIGHT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelConfig {
    pub threads: usize,
    pub max_in_flight_units: usize,
    pub max_in_flight_bytes: usize,
}

impl ParallelConfig {
    pub fn new(threads: usize) -> Self {
        Self {
            threads,
            max_in_flight_units: DEFAULT_MAX_IN_FLIGHT_UNITS,
            max_in_flight_bytes: DEFAULT_MAX_IN_FLIGHT_BYTES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParallelWitness {
    pub threads: usize,
    pub max_in_flight_units: usize,
    pub max_in_flight_bytes: usize,
    pub observed_max_concurrency: usize,
    pub peak_in_flight_units: usize,
    pub peak_in_flight_bytes: usize,
    pub exclusive_oversize_units: usize,
    pub dispatched_units: usize,
    pub skipped_cache_hits: usize,
}

pub enum ParallelTask<Item, Out> {
    Cached(Out),
    Emit(Item),
}

struct SharedState<Item, Out, E> {
    pending: VecDeque<(usize, Item)>,
    completed: BTreeMap<usize, (Result<Out, E>, usize)>,
    in_flight_units: usize,
    in_flight_bytes: usize,
    next_commit: usize,
    first_error_idx: Option<usize>,
    abort: bool,
    dispatch_closed: bool,
    active_workers: usize,
    observed_max_concurrency: usize,
    peak_in_flight_units: usize,
    peak_in_flight_bytes: usize,
    exclusive_oversize_units: usize,
}

pub fn run_bounded_parallel<Item, Out, E, SizeFn, EmitFn, CommitFn>(
    tasks: Vec<ParallelTask<Item, Out>>,
    config: ParallelConfig,
    size_fn: SizeFn,
    emit_fn: EmitFn,
    mut commit_fn: CommitFn,
) -> Result<ParallelWitness, E>
where
    Item: Send,
    Out: Send,
    E: Send,
    SizeFn: Fn(&Out) -> usize + Sync,
    EmitFn: Fn(usize, Item) -> Result<Out, E> + Sync,
    CommitFn: FnMut(usize, Out, bool) -> Result<(), E>,
{
    assert!(config.threads >= 1, "parallel threads must be >= 1");
    assert!(
        config.max_in_flight_units >= 1,
        "max_in_flight_units K must be >= 1"
    );
    assert!(
        config.max_in_flight_bytes >= 1,
        "max_in_flight_bytes W must be >= 1"
    );

    let total = tasks.len();
    if total == 0 {
        return Ok(ParallelWitness {
            threads: config.threads,
            max_in_flight_units: config.max_in_flight_units,
            max_in_flight_bytes: config.max_in_flight_bytes,
            observed_max_concurrency: 0,
            peak_in_flight_units: 0,
            peak_in_flight_bytes: 0,
            exclusive_oversize_units: 0,
            dispatched_units: 0,
            skipped_cache_hits: 0,
        });
    }

    let state = Mutex::new(SharedState::<Item, Out, E> {
        pending: VecDeque::with_capacity(config.max_in_flight_units),
        completed: BTreeMap::new(),
        in_flight_units: 0,
        in_flight_bytes: 0,
        next_commit: 0,
        first_error_idx: None,
        abort: false,
        dispatch_closed: false,
        active_workers: 0,
        observed_max_concurrency: 0,
        peak_in_flight_units: 0,
        peak_in_flight_bytes: 0,
        exclusive_oversize_units: 0,
    });
    let cvar = Condvar::new();

    let mut dispatched_units = 0usize;
    let mut skipped_cache_hits = 0usize;
    let mut task_iter = tasks.into_iter().enumerate().peekable();
    let mut cached_flags = vec![false; total];
    let mut outcome: Result<(), E> = Ok(());

    std::thread::scope(|scope| {
        for _ in 0..config.threads {
            scope.spawn(|| loop {
                let (idx, item) = {
                    let mut st = state.lock().expect("parallel state lock");
                    loop {
                        if st.abort {
                            return;
                        }
                        if let Some((idx, item)) = st.pending.pop_front() {
                            if st.first_error_idx.is_some_and(|fe| idx >= fe) {
                                st.in_flight_units = st.in_flight_units.saturating_sub(1);
                                cvar.notify_all();
                                continue;
                            }
                            st.active_workers += 1;
                            if st.active_workers > st.observed_max_concurrency {
                                st.observed_max_concurrency = st.active_workers;
                            }
                            break (idx, item);
                        }
                        if st.dispatch_closed {
                            return;
                        }
                        st = cvar.wait(st).expect("parallel cvar wait");
                    }
                };

                let res = emit_fn(idx, item);

                let mut st = state.lock().expect("parallel state lock");
                st.active_workers = st.active_workers.saturating_sub(1);

                if st.abort || st.first_error_idx.is_some_and(|fe| idx >= fe) {
                    st.in_flight_units = st.in_flight_units.saturating_sub(1);
                    cvar.notify_all();
                    continue;
                }

                match res {
                    Ok(out) => {
                        let bytes = size_fn(&out);
                        if bytes > config.max_in_flight_bytes {
                            // Oversize legal unit: wait until all earlier units (`< idx`)
                            // have been committed (`idx == next_commit`), then deposit
                            // immediately so the coordinator drains it without circular wait
                            // on later items already buffered in `completed`.
                            while !st.abort
                                && st.first_error_idx.is_none_or(|fe| idx < fe)
                                && idx != st.next_commit
                            {
                                st = cvar.wait(st).expect("parallel oversize wait");
                            }
                            if st.abort || st.first_error_idx.is_some_and(|fe| idx >= fe) {
                                st.in_flight_units = st.in_flight_units.saturating_sub(1);
                                cvar.notify_all();
                                continue;
                            }
                            st.exclusive_oversize_units += 1;
                            st.in_flight_bytes = st.in_flight_bytes.saturating_add(bytes);
                            if st.in_flight_bytes > st.peak_in_flight_bytes {
                                st.peak_in_flight_bytes = st.in_flight_bytes;
                            }
                            st.completed.insert(idx, (Ok(out), bytes));
                            cvar.notify_all();
                        } else {
                            // Normal unit: respect W unless this is `next_commit` (reserved progress slot).
                            while !st.abort
                                && st.first_error_idx.is_none_or(|fe| idx < fe)
                                && idx != st.next_commit
                                && st.in_flight_bytes.saturating_add(bytes)
                                    > config.max_in_flight_bytes
                            {
                                st = cvar.wait(st).expect("parallel byte-window wait");
                            }
                            if st.abort || st.first_error_idx.is_some_and(|fe| idx >= fe) {
                                st.in_flight_units = st.in_flight_units.saturating_sub(1);
                                cvar.notify_all();
                                continue;
                            }
                            st.in_flight_bytes = st.in_flight_bytes.saturating_add(bytes);
                            if st.in_flight_bytes > st.peak_in_flight_bytes {
                                st.peak_in_flight_bytes = st.in_flight_bytes;
                            }
                            st.completed.insert(idx, (Ok(out), bytes));
                            cvar.notify_all();
                        }
                    }
                    Err(err) => {
                        let prev = st.first_error_idx;
                        st.first_error_idx = Some(prev.map_or(idx, |p| p.min(idx)));
                        let cut = st.first_error_idx.expect("just set");
                        // Prune any queued pending items strictly after the earliest known error.
                        let mut kept = VecDeque::with_capacity(st.pending.len());
                        while let Some((q_idx, q_item)) = st.pending.pop_front() {
                            if q_idx < cut {
                                kept.push_back((q_idx, q_item));
                            } else {
                                st.in_flight_units = st.in_flight_units.saturating_sub(1);
                            }
                        }
                        st.pending = kept;
                        // Drop any already-completed results strictly after the earliest known error.
                        let to_drop: Vec<usize> =
                            st.completed.keys().copied().filter(|&k| k > cut).collect();
                        for k in to_drop {
                            if let Some((_, b)) = st.completed.remove(&k) {
                                st.in_flight_units = st.in_flight_units.saturating_sub(1);
                                st.in_flight_bytes = st.in_flight_bytes.saturating_sub(b);
                            }
                        }
                        st.completed.insert(idx, (Err(err), 0));
                        cvar.notify_all();
                    }
                }
            });
        }

        // Coordinator loop: strict ascending dispatch + strict ascending commit.
        loop {
            let mut committed_any = false;
            loop {
                let next_entry = {
                    let mut st = state.lock().expect("parallel state lock");
                    let nc = st.next_commit;
                    if let Some((res, bytes)) = st.completed.remove(&nc) {
                        st.in_flight_units = st.in_flight_units.saturating_sub(1);
                        st.in_flight_bytes = st.in_flight_bytes.saturating_sub(bytes);
                        st.next_commit += 1;
                        cvar.notify_all();
                        Some((nc, res))
                    } else {
                        None
                    }
                };
                let Some((idx, res)) = next_entry else {
                    break;
                };
                committed_any = true;
                match res {
                    Ok(out) => {
                        if let Err(err) = commit_fn(idx, out, cached_flags[idx]) {
                            let mut st = state.lock().expect("parallel state lock");
                            st.abort = true;
                            st.dispatch_closed = true;
                            st.pending.clear();
                            st.completed.clear();
                            st.in_flight_units = 0;
                            st.in_flight_bytes = 0;
                            cvar.notify_all();
                            outcome = Err(err);
                            return;
                        }
                    }
                    Err(err) => {
                        let mut st = state.lock().expect("parallel state lock");
                        st.abort = true;
                        st.dispatch_closed = true;
                        st.pending.clear();
                        st.completed.clear();
                        st.in_flight_units = 0;
                        st.in_flight_bytes = 0;
                        cvar.notify_all();
                        outcome = Err(err);
                        return;
                    }
                }
            }

            let mut st = state.lock().expect("parallel state lock");
            if st.next_commit == total {
                st.dispatch_closed = true;
                cvar.notify_all();
                break;
            }

            let mut dispatched_any = false;
            while let Some(&(idx, _)) = task_iter.peek() {
                if st.first_error_idx.is_some_and(|fe| idx >= fe) {
                    st.dispatch_closed = true;
                    cvar.notify_all();
                    break;
                }
                let is_next = idx == st.next_commit;
                let can_admit = st.in_flight_units < config.max_in_flight_units
                    && (is_next || st.in_flight_bytes < config.max_in_flight_bytes);
                if !can_admit {
                    break;
                }
                let (idx, task) = task_iter.next().expect("peeked");
                match task {
                    ParallelTask::Cached(out) => {
                        skipped_cache_hits += 1;
                        cached_flags[idx] = true;
                        let bytes = size_fn(&out);
                        st.in_flight_units += 1;
                        st.in_flight_bytes = st.in_flight_bytes.saturating_add(bytes);
                        if st.in_flight_units > st.peak_in_flight_units {
                            st.peak_in_flight_units = st.in_flight_units;
                        }
                        if st.in_flight_bytes > st.peak_in_flight_bytes {
                            st.peak_in_flight_bytes = st.in_flight_bytes;
                        }
                        st.completed.insert(idx, (Ok(out), bytes));
                        dispatched_any = true;
                        if is_next {
                            break;
                        }
                    }
                    ParallelTask::Emit(item) => {
                        dispatched_units += 1;
                        st.in_flight_units += 1;
                        if st.in_flight_units > st.peak_in_flight_units {
                            st.peak_in_flight_units = st.in_flight_units;
                        }
                        st.pending.push_back((idx, item));
                        cvar.notify_one();
                        dispatched_any = true;
                    }
                }
            }
            if task_iter.peek().is_none() && !st.dispatch_closed {
                st.dispatch_closed = true;
                cvar.notify_all();
            }

            if !committed_any && !dispatched_any && !st.completed.contains_key(&st.next_commit) {
                let _st = cvar.wait(st).expect("parallel coordinator wait");
            }
        }
    });

    let mut st = state.lock().expect("parallel final state lock");
    st.pending.clear();
    st.completed.clear();
    st.in_flight_units = 0;
    st.in_flight_bytes = 0;
    debug_assert_eq!(st.active_workers, 0);

    outcome?;
    Ok(ParallelWitness {
        threads: config.threads,
        max_in_flight_units: config.max_in_flight_units,
        max_in_flight_bytes: config.max_in_flight_bytes,
        observed_max_concurrency: st.observed_max_concurrency,
        peak_in_flight_units: st.peak_in_flight_units,
        peak_in_flight_bytes: st.peak_in_flight_bytes,
        exclusive_oversize_units: st.exclusive_oversize_units,
        dispatched_units,
        skipped_cache_hits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::time::{Duration, Instant};

    #[test]
    fn v01_forced_out_of_order_preserves_exact_order_and_real_concurrency() {
        let started = Instant::now();
        let barrier = Arc::new(Barrier::new(4));
        let tasks: Vec<ParallelTask<usize, Vec<u8>>> = (0..12).map(ParallelTask::Emit).collect();
        let mut committed = Vec::new();
        let wit = run_bounded_parallel(
            tasks,
            ParallelConfig {
                threads: 4,
                max_in_flight_units: 8,
                max_in_flight_bytes: 1024,
            },
            |v| v.len(),
            |idx, item| -> Result<Vec<u8>, String> {
                if idx < 4 {
                    barrier.wait();
                    // Force reverse completion order among first 4 items.
                    std::thread::sleep(Duration::from_millis(((3 - idx) * 15) as u64));
                }
                Ok(vec![item as u8; 16 + idx])
            },
            |idx, out, cached| {
                assert!(!cached);
                assert_eq!(out, vec![idx as u8; 16 + idx]);
                committed.push(idx);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(committed, (0..12).collect::<Vec<_>>());
        assert!(
            wit.observed_max_concurrency >= 2,
            "expected >=2 concurrent emissions, got {}",
            wit.observed_max_concurrency
        );
        assert!(wit.peak_in_flight_units <= 8);
        assert_eq!(wit.dispatched_units, 12);
        assert_eq!(wit.skipped_cache_hits, 0);
        eprintln!(
            "v01_forced_out_of_order_preserves_exact_order_and_real_concurrency {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v01_mixed_cache_hits_skip_worker_dispatch_and_keep_order() {
        let started = Instant::now();
        let tasks: Vec<ParallelTask<usize, Vec<u8>>> = (0..10)
            .map(|i| {
                if i % 2 == 0 {
                    ParallelTask::Cached(vec![0xAA; i + 1])
                } else {
                    ParallelTask::Emit(i)
                }
            })
            .collect();
        let emitted_indices = Arc::new(Mutex::new(Vec::new()));
        let emitted_ref = Arc::clone(&emitted_indices);
        let mut committed = Vec::new();
        let wit = run_bounded_parallel(
            tasks,
            ParallelConfig::new(2),
            |v| v.len(),
            move |idx, _| -> Result<Vec<u8>, String> {
                emitted_ref.lock().unwrap().push(idx);
                Ok(vec![0xBB; idx + 1])
            },
            |idx, out, cached| {
                assert_eq!(cached, idx % 2 == 0);
                let expected = if cached {
                    vec![0xAA; idx + 1]
                } else {
                    vec![0xBB; idx + 1]
                };
                assert_eq!(out, expected);
                committed.push(idx);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(committed, (0..10).collect::<Vec<_>>());
        assert_eq!(wit.dispatched_units, 5);
        assert_eq!(wit.skipped_cache_hits, 5);
        let mut got = emitted_indices.lock().unwrap().clone();
        got.sort();
        assert_eq!(got, vec![1, 3, 5, 7, 9]);
        eprintln!(
            "v01_mixed_cache_hits_skip_worker_dispatch_and_keep_order {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v02_backpressure_k_w_limits_and_exclusive_oversize_unit() {
        let started = Instant::now();
        let release_zero = Arc::new(AtomicBool::new(false));
        let finished_others = Arc::new(AtomicUsize::new(0));
        // K=4, W=100 bytes; unit 0 blocks until units 1..3 finish, filling W; unit 5 is 150 B (> W)!
        let tasks: Vec<ParallelTask<usize, Vec<u8>>> = (0..8).map(ParallelTask::Emit).collect();
        let rel = Arc::clone(&release_zero);
        let fin = Arc::clone(&finished_others);
        let mut committed = Vec::new();
        let wit = run_bounded_parallel(
            tasks,
            ParallelConfig {
                threads: 4,
                max_in_flight_units: 4,
                max_in_flight_bytes: 100,
            },
            |v| v.len(),
            move |idx, _| -> Result<Vec<u8>, String> {
                if idx == 0 {
                    while !rel.load(Ordering::SeqCst) {
                        if fin.load(Ordering::SeqCst) >= 3 {
                            std::thread::sleep(Duration::from_millis(15));
                            rel.store(true, Ordering::SeqCst);
                        } else {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                    }
                    Ok(vec![0; 40])
                } else if idx == 5 {
                    // Exceeds W=100 -> must run exclusive drain path!
                    Ok(vec![5; 150])
                } else {
                    if idx <= 3 {
                        fin.fetch_add(1, Ordering::SeqCst);
                    }
                    Ok(vec![idx as u8; 40])
                }
            },
            |idx, out, _| {
                committed.push((idx, out.len()));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(committed.len(), 8);
        assert_eq!(committed[5], (5, 150));
        assert!(wit.peak_in_flight_units <= 4);
        assert_eq!(wit.exclusive_oversize_units, 1);
        eprintln!(
            "v02_backpressure_k_w_limits_and_exclusive_oversize_unit {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v02_oversize_unit_never_deadlocks_when_later_unit_completes_first() {
        let started = Instant::now();
        // Deterministic F-01 regression: force unit 2 (<= W) to finish and sit in `completed`
        // BEFORE oversize unit 1 (> W) finishes, proving unit 1 never deadlocks waiting on
        // `completed.is_empty()`.
        let unit2_done = Arc::new(AtomicBool::new(false));
        let u2_flag = Arc::clone(&unit2_done);
        let tasks: Vec<ParallelTask<usize, Vec<u8>>> = (0..4).map(ParallelTask::Emit).collect();
        let mut committed = Vec::new();
        let wit = run_bounded_parallel(
            tasks,
            ParallelConfig {
                threads: 4,
                max_in_flight_units: 4,
                max_in_flight_bytes: 100,
            },
            |v| v.len(),
            move |idx, _| -> Result<Vec<u8>, String> {
                if idx == 1 {
                    while !u2_flag.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    // Give unit 2 a moment to deposit into `st.completed` before returning oversize unit 1.
                    std::thread::sleep(Duration::from_millis(15));
                    Ok(vec![1; 150])
                } else if idx == 2 {
                    u2_flag.store(true, Ordering::SeqCst);
                    Ok(vec![2; 40])
                } else {
                    Ok(vec![idx as u8; 40])
                }
            },
            |idx, out, _| {
                committed.push((idx, out.len()));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(committed, vec![(0, 40), (1, 150), (2, 40), (3, 40)]);
        assert_eq!(wit.exclusive_oversize_units, 1);
        eprintln!(
            "v02_oversize_unit_never_deadlocks_when_later_unit_completes_first {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v03_dual_error_later_before_earlier_reports_min_index_and_commit_abort_joins() {
        let started = Instant::now();
        // Item 5 fails immediately while item 2 fails after 40 ms -> MUST report item 2!
        let tasks: Vec<ParallelTask<usize, Vec<u8>>> = (0..8).map(ParallelTask::Emit).collect();
        let mut committed = Vec::new();
        let err = run_bounded_parallel(
            tasks,
            ParallelConfig {
                threads: 4,
                max_in_flight_units: 8,
                max_in_flight_bytes: 1024,
            },
            |v| v.len(),
            |idx, _| -> Result<Vec<u8>, String> {
                if idx == 5 {
                    return Err("err-at-5".into());
                }
                if idx == 2 {
                    std::thread::sleep(Duration::from_millis(40));
                    return Err("err-at-2".into());
                }
                Ok(vec![idx as u8; 16])
            },
            |idx, _, _| {
                committed.push(idx);
                Ok(())
            },
        )
        .unwrap_err();
        assert_eq!(err, "err-at-2");
        assert_eq!(committed, vec![0, 1]);

        // Commit-stage failure (e.g. RESPONSE_CAP overflow) aborts blocked/active workers cleanly.
        let tasks2: Vec<ParallelTask<usize, Vec<u8>>> = (0..8).map(ParallelTask::Emit).collect();
        let err2 = run_bounded_parallel(
            tasks2,
            ParallelConfig {
                threads: 4,
                max_in_flight_units: 4,
                max_in_flight_bytes: 64,
            },
            |v| v.len(),
            |idx, _| -> Result<Vec<u8>, String> {
                std::thread::sleep(Duration::from_millis(10));
                Ok(vec![idx as u8; 40])
            },
            |idx, _, _| {
                if idx == 1 {
                    Err("bridge.object-bytes".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(err2, "bridge.object-bytes");
        eprintln!(
            "v03_dual_error_later_before_earlier_reports_min_index_and_commit_abort_joins {:?}",
            started.elapsed()
        );
    }
}
