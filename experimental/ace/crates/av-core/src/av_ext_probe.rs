//! PLAN-1007 T-C01a: an ISOLATED probe (cargo feature `c01a-probe`, off by
//! default, never in product builds) answering one question for design 76:
//!
//! > can the deterministic cooperative scheduler SUSPEND while chains await
//! > an externally completed port and be WOKEN correctly?
//!
//! `CompletionPorts` (ace-av-core::foreign_exec) already gives a thread-safe
//! completion registry; it has no blocking wait and nothing in the scheduler
//! consumes it. This probe borrows `ask` as "start an external job" and
//! `await` as "suspend until it completes": the completion arrives from
//! another thread through a registry that classifies every arrival with the
//! frozen `completion_disposition` rule table, and the scheduler loop blocks
//! on a condition variable instead of declaring a deadlock.
//!
//! Nothing here is the proposed product surface. It exists to produce
//! evidence (lost wakeups, duplicate resumes, idle polling, shutdown,
//! event/virtual-clock interleaving, replay) before C01 chooses its design.

use super::*;

use ace_foreign_contract::{completion_disposition, CompletionDisposition, PortValue};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// How a blocked executor re-checks the host cancel flag. The flag has no
/// notification channel, so a fully event-driven cancel needs a notifier —
/// recorded as a C01 design note, not hidden by the probe.
pub const CANCEL_POLL: Duration = Duration::from_millis(250);

struct OpenPort {
    released: bool,
    pinned_generation: u64,
}

struct Inner {
    generation: u64,
    open: BTreeMap<i32, OpenPort>,
    /// Published by the provider thread, not yet pulled by the executor.
    published: BTreeMap<i32, PortValue>,
    events: Vec<String>,
    /// Causal order of published completions — the replay input.
    trace: Vec<(i32, PortValue)>,
    replay: Option<std::collections::VecDeque<(i32, PortValue)>>,
    claim: Option<Box<dyn Fn(&Value) -> bool + Send>>,
    released: BTreeSet<i32>,
    /// When the provider last published — the wake-latency origin.
    last_publish: Option<Instant>,
    /// Publishes inside the claim itself: completion strictly before the park.
    complete_on_register: Option<Box<dyn Fn(i32) -> Option<PortValue> + Send>>,
    stats: Stats,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub registers: u64,
    pub publishes: u64,
    pub dropped_late: u64,
    pub unknown_port: u64,
    pub cancels: u64,
    /// Release calls on an already released port (must stay 0).
    pub double_release_attempts: u32,
    /// Completions handed to a chain (each must resume that chain once).
    pub resumes: u64,
    /// Ports settled: consumed by a chain or torn down — each exactly once.
    pub releases: u64,
    pub blocks: u64,
    pub idle_wakeups: u64,
    pub max_wake_ns: u128,
}

pub struct ExtRegistry {
    inner: Mutex<Inner>,
    cond: Condvar,
}

thread_local! {
    static REGISTRY: RefCell<Option<Arc<ExtRegistry>>> = const { RefCell::new(None) };
}

impl Default for ExtRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtRegistry {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                generation: 1,
                open: BTreeMap::new(),
                published: BTreeMap::new(),
                events: Vec::new(),
                trace: Vec::new(),
                replay: None,
                claim: None,
                released: BTreeSet::new(),
                last_publish: None,
                complete_on_register: None,
                stats: Stats::default(),
            }),
            cond: Condvar::new(),
        }
    }

    /// Which ask messages are external jobs (by message value — the port id
    /// is allocated by the ask, the test cannot name it in advance).
    pub fn set_claim<F>(&self, claim: F)
    where
        F: Fn(&Value) -> bool + Send + 'static,
    {
        self.inner.lock().expect("ext registry").claim = Some(Box::new(claim));
    }

    /// The provider completes the job at registration time.
    pub fn set_complete_on_register(&self, f: Box<dyn Fn(i32) -> Option<PortValue> + Send>) {
        self.inner
            .lock()
            .expect("ext registry")
            .complete_on_register = Some(f);
    }

    pub fn stats(&self) -> Stats {
        self.inner.lock().expect("ext registry").stats.clone()
    }

    pub fn trace(&self) -> Vec<(i32, PortValue)> {
        self.inner.lock().expect("ext registry").trace.clone()
    }

    pub fn events(&self) -> Vec<String> {
        self.inner.lock().expect("ext registry").events.clone()
    }

    /// Replay mode: the executor feeds completions from a recorded trace, in
    /// order, instead of blocking on a provider thread.
    pub fn set_replay(&self, trace: Vec<(i32, PortValue)>) {
        self.inner.lock().expect("ext registry").replay = Some(trace.into_iter().collect());
    }

    /// The provider thread's only entry: publish a completion for a port.
    /// Arrives on any thread; classified by the frozen rule table.
    pub fn complete(&self, port: i32, value: PortValue) -> CompletionDisposition {
        let mut guard = self.inner.lock().expect("ext registry");
        let disposition = complete_locked(&mut guard, port, value);
        drop(guard);
        self.cond.notify_all();
        disposition
    }

    /// Waits until one of `waiting` has a published completion.
    fn block_for(&self, waiting: &[i32], cancel: &CancelFlag) -> BlockOutcome {
        let mut guard = self.inner.lock().expect("ext registry");
        if waiting.iter().any(|p| guard.published.contains_key(p)) {
            return BlockOutcome::Ready;
        }
        if let Some(replay) = guard.replay.as_mut() {
            return match replay.pop_front() {
                Some((port, value)) => {
                    // A replayed event may legitimately classify as a
                    // late drop; the trace is the provider's record, not a
                    // promise that every event was accepted.
                    complete_locked(&mut guard, port, value);
                    BlockOutcome::Ready
                }
                None => BlockOutcome::ReplayExhausted,
            };
        }
        guard.stats.blocks += 1;
        loop {
            let (g, timeout) = self
                .cond
                .wait_timeout(guard, CANCEL_POLL)
                .expect("ext registry");
            guard = g;
            if waiting.iter().any(|p| guard.published.contains_key(p)) {
                // Publish → executor awake, not "how long the provider took".
                let wake = guard.last_publish.map_or(0, |at| at.elapsed().as_nanos());
                if wake > guard.stats.max_wake_ns {
                    guard.stats.max_wake_ns = wake;
                }
                return BlockOutcome::Ready;
            }
            if timeout.timed_out() {
                guard.stats.idle_wakeups += 1;
                if CancelCheck::poll(cancel) {
                    return BlockOutcome::Cancelled;
                }
            }
        }
    }

    /// Session teardown: every registered port dies at its pinned generation;
    /// anything still unpublished is released here, exactly once.
    fn teardown(&self) -> Vec<String> {
        let mut guard = self.inner.lock().expect("ext registry");
        let old = guard.generation;
        guard.generation += 1;
        let new = guard.generation;
        let live: Vec<i32> = guard
            .open
            .iter()
            .filter(|(_, p)| !p.released)
            .map(|(port, _)| *port)
            .collect();
        for port in &live {
            release_locked(&mut guard, *port);
            guard
                .events
                .push(format!("teardown gen {old}->{} released port {port}", new));
        }
        guard.replay = None;
        self.cond.notify_all();
        guard.events.clone()
    }
}

pub(crate) enum BlockOutcome {
    Ready,
    Cancelled,
    ReplayExhausted,
}

fn complete_locked(guard: &mut Inner, port: i32, value: PortValue) -> CompletionDisposition {
    let (registered, cancelled, pinned) = match guard.open.get(&port) {
        Some(p) => (true, p.released, p.pinned_generation),
        None => (false, false, 0),
    };
    let disposition = completion_disposition(registered, cancelled, pinned, guard.generation);
    match disposition {
        CompletionDisposition::Publish => {
            guard.published.insert(port, value);
            guard.last_publish = Some(Instant::now());
            guard.stats.publishes += 1;
            guard.trace.push((port, value));
            guard
                .events
                .push(format!("published port {port} {}", value.spell()));
        }
        CompletionDisposition::DropLate => {
            guard.stats.dropped_late += 1;
            guard
                .events
                .push(format!("late-dropped port {port} {}", value.spell()));
        }
        CompletionDisposition::UnknownPort => {
            guard.stats.unknown_port += 1;
            guard
                .events
                .push(format!("unknown port {port} {}", value.spell()));
        }
    }
    disposition
}

fn release_locked(guard: &mut Inner, port: i32) {
    if !guard.released.insert(port) {
        guard.stats.double_release_attempts += 1;
        return;
    }
    if let Some(p) = guard.open.get_mut(&port) {
        p.released = true;
    }
    guard.stats.releases += 1;
}

fn with_registry<R>(f: impl FnOnce(&Arc<ExtRegistry>) -> R) -> Option<R> {
    REGISTRY.with(|slot| slot.borrow().as_ref().map(f))
}

/// `SCHED_ASK` hook: a claimed message starts an external job instead of
/// queueing for the worker task. The port keeps its ordinary 1-based id.
pub(super) fn ask_claimed(t: &mut SchedTables, port: i32, message: &Value) -> bool {
    let Some(claimed) = with_registry(|r| {
        let guard = r.inner.lock().expect("ext registry");
        guard.claim.as_ref().is_some_and(|c| c(message))
    }) else {
        return false;
    };
    if !claimed {
        return false;
    }
    t.ext_ports.insert(port);
    with_registry(|r| {
        let mut guard = r.inner.lock().expect("ext registry");
        let pinned = guard.generation;
        guard.open.insert(
            port,
            OpenPort {
                released: false,
                pinned_generation: pinned,
            },
        );
        guard.stats.registers += 1;
        guard
            .events
            .push(format!("registered port {port} at gen {pinned}"));
        if let Some(value) = guard.complete_on_register.as_ref().and_then(|f| f(port)) {
            let d = complete_locked(&mut guard, port, value);
            debug_assert_eq!(d, CompletionDisposition::Publish);
        }
    });
    true
}

/// Moves an already published completion into the scheduler's port slot so
/// the ordinary `await` logic observes `Published` (value) or `Failed`
/// (status) — the same states an in-language reply produces.
pub(super) fn pull_completion(t: &mut SchedTables, port: i32) {
    if !t.ext_ports.contains(&port) {
        return;
    }
    with_registry(|r| {
        let mut guard = r.inner.lock().expect("ext registry");
        let Some(value) = guard.published.remove(&port) else {
            return;
        };
        guard.stats.resumes += 1;
        release_locked(&mut guard, port);
        guard.events.push(format!("pulled port {port}"));
        let state = match value {
            PortValue::I32(v) => SchedPortState::Published(Value::I32(v)),
            PortValue::Status(s) => SchedPortState::Failed {
                message: format!("external port reported status {s}"),
                origin: crate::contract::LanguageErrorOrigin {
                    kind: crate::contract::LanguageErrorKind::Explicit,
                    span: None,
                },
            },
        };
        t.ports[port as usize - 1] = state;
        t.ext_awaiting.remove(&port);
    });
}

/// The scheduler-loop hook: when no chain is runnable and at least one
/// chain is suspended on an external port, block instead of advancing the
/// virtual clock or declaring a deadlock.
pub(super) fn block_or_replay(
    tables: &Arc<Mutex<SchedTables>>,
    chains: &[SchedChain],
    cancel: &CancelFlag,
) -> Option<BlockOutcome> {
    let waiting: Vec<i32> = chains
        .iter()
        .filter_map(|c| match c.park {
            Some(SchedPark::AwaitPort(p)) if c.done.is_none() => Some(p),
            _ => None,
        })
        .filter(|p| {
            tables
                .lock()
                .expect("sched tables")
                .ext_awaiting
                .contains(p)
        })
        .collect();
    if waiting.is_empty() {
        return None;
    }
    let vclock_at_block = tables.lock().expect("sched tables").clock_ms;
    with_registry(|r| {
        r.inner.lock().expect("ext registry").events.push(format!(
            "block vclock={vclock_at_block} waiting={waiting:?}"
        ))
    });
    let outcome = with_registry(|r| r.block_for(&waiting, cancel));
    let vclock_at_wake = tables.lock().expect("sched tables").clock_ms;
    with_registry(|r| {
        r.inner
            .lock()
            .expect("ext registry")
            .events
            .push(format!("wake vclock={vclock_at_wake}"))
    });
    outcome
}

/// Run a scheduler-surface module with the probe installed on this thread.
pub fn execute_sched_probe(
    module: &LoadedModule,
    limits: &ExecLimits,
    cancel: &CancelFlag,
    host: &mut dyn crate::host::ConsoleHost,
    registry: Arc<ExtRegistry>,
) -> (ExecOutcome, ExecTrace) {
    REGISTRY.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&registry)));
    let tables = Arc::new(Mutex::new(SchedTables::default()));
    let (outcome, trace) =
        execute_scheduled(module, limits, cancel, Some(host), None, tables.clone());
    // Session teardown: ports nobody consumed are released exactly once.
    {
        let mut t = tables.lock().expect("sched tables");
        let pending: Vec<i32> = t.ext_ports.iter().copied().collect();
        with_registry(|r| {
            let mut guard = r.inner.lock().expect("ext registry");
            for port in pending {
                if guard.published.remove(&port).is_some() {
                    guard
                        .events
                        .push(format!("teardown dropped unpublished-consumer port {port}"));
                }
                if !guard.released.contains(&port) {
                    release_locked(&mut guard, port);
                    guard.events.push(format!("teardown released port {port}"));
                }
            }
        });
        t.ext_ports.clear();
        t.ext_awaiting.clear();
    }
    let _ = with_registry(|r| r.teardown());
    REGISTRY.with(|slot| *slot.borrow_mut() = None);
    (outcome, trace)
}
