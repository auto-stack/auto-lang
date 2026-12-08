//! PLAN-1007 T-C01a: can the deterministic scheduler suspend on an
//! externally completed port and be woken correctly? Isolated probe — the
//! feature is off by default and nothing here is a product surface.
//!
//! Scenarios (user ruling 2026-12-08): completion before the park, after
//! the park, cancel racing completion, late arrival after session close,
//! several jobs waiting at once. Acceptance: no lost wakeup, no duplicate
//! resume, no busy polling while idle, shutdown exits; plus the
//! external-event / virtual-clock interleaving rule and trace replay.
#![cfg(feature = "c01a-probe")]

use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::ext_probe::{execute_sched_probe, ExtRegistry, Stats};
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::verify_mir;
use ace_core::source::compile_scheduler_source;
use ace_foreign_contract::{CompletionDisposition, PortValue};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn load(src: &str) -> ace_av_core::LoadedModule {
    let compiled = compile_scheduler_source(src, "probe.at", &[]).unwrap_or_else(|ds| {
        panic!(
            "compile failed: {}",
            ds.iter()
                .map(|d| d.render("probe.at", src))
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let mir = ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("lower");
    verify_mir(&mir).expect("verify_mir");
    let abc = ace_av_core::encode_abc(&mir).expect("encode");
    ace_av_core::abc_verify::verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit")
}

const TASK: &str = "task Q {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\n";

/// One external job: the ask with message >= 1000 is claimed by the probe
/// (port 1); the worker task never sees it.
const ONE: &str = "
fn main() {
 let h = Task.spawn(\"Q\", 16)
 let f = h.ask(1001)
 let v = await f
 print(v)
 v
}
";

/// Three external jobs (ports 1, 2, 3 by ask order), awaited in order.
const THREE: &str = "
fn main() {
 let a = Task.spawn(\"Q\", 16)
 let b = Task.spawn(\"Q\", 16)
 let c = Task.spawn(\"Q\", 16)
 let f1 = a.ask(1001)
 let f2 = b.ask(1002)
 let f3 = c.ask(1003)
 let x = await f1
 let y = await f2
 let z = await f3
 print(x + y + z)
 x + y + z
}
";

/// Virtual sleeps before and after the external wait.
const TIMERS_AROUND_WAIT: &str = "
fn main() {
 let h = Task.spawn(\"Q\", 16)
 let f = h.ask(1001)
 sleep(50)
 let v = await f
 sleep(50)
 print(v)
 v
}
";

struct Run {
    outcome: ExecOutcome,
    stdout: String,
    stats: Stats,
    events: Vec<String>,
    trace: Vec<(i32, PortValue)>,
    elapsed: Duration,
}

type Provider = Box<dyn FnOnce(&ExtRegistry, &CancelFlag) + Send + 'static>;

fn claim(registry: &ExtRegistry) {
    registry.set_claim(|m| matches!(m, Value::I32(n) if *n >= 1000));
}

/// Runs the executor under a watchdog: "shutdown exits" is judged by the
/// watchdog, not by a hanging test.
fn run(registry: &Arc<ExtRegistry>, cancel: Arc<CancelFlag>, src: &str, provider: Provider) -> Run {
    let module = load(&format!("{TASK}{src}"));
    claim(registry);
    let provider_registry = Arc::clone(registry);
    let provider_cancel = Arc::clone(&cancel);
    std::thread::spawn(move || provider(&provider_registry, &provider_cancel));
    // `ExecOutcome` owns Rc values and is not Send: the executor stays on
    // the caller's thread — Auto code never runs on the provider's thread.
    // A watchdog aborts the process if the executor does not shut down.
    let disarmed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watchdog_disarm = Arc::clone(&disarmed);
    std::thread::spawn(move || {
        for _ in 0..120 {
            std::thread::sleep(Duration::from_millis(250));
            if watchdog_disarm.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
        }
        eprintln!("C01A_WATCHDOG: executor did not shut down within 30s");
        std::process::abort();
    });
    let started = Instant::now();
    let mut host = ConsoleCapture::default();
    let (outcome, _) = execute_sched_probe(
        &module,
        &ExecLimits::default(),
        &cancel,
        &mut host,
        Arc::clone(registry),
    );
    let elapsed = started.elapsed();
    disarmed.store(true, std::sync::atomic::Ordering::Relaxed);
    Run {
        outcome,
        stdout: String::from_utf8_lossy(&host.stdout).to_string(),
        elapsed,
        stats: registry.stats(),
        events: registry.events(),
        trace: registry.trace(),
    }
}

/// The same executor call with NO provider thread: completions are fed
/// from a recorded trace, in order, and the executor never blocks.
fn replay(registry: &Arc<ExtRegistry>, src: &str, trace: Vec<(i32, PortValue)>) -> Run {
    let module = load(&format!("{TASK}{src}"));
    claim(registry);
    registry.set_replay(trace);
    let started = Instant::now();
    let mut host = ConsoleCapture::default();
    let (outcome, _) = execute_sched_probe(
        &module,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut host,
        Arc::clone(registry),
    );
    Run {
        outcome,
        stdout: String::from_utf8_lossy(&host.stdout).to_string(),
        elapsed: started.elapsed(),
        stats: registry.stats(),
        events: registry.events(),
        trace: registry.trace(),
    }
}

fn fresh() -> (Arc<ExtRegistry>, Arc<CancelFlag>) {
    (
        Arc::new(ExtRegistry::new()),
        Arc::new(CancelFlag::new(false)),
    )
}

/// `main` on the scheduler surface exits 0; the value is delivered on
/// stdout, so stdout is the oracle (as in the 968 scheduler cases).
fn delivered(r: &Run, stdout: &str) {
    assert!(
        matches!(r.outcome, ExecOutcome::Success { .. }),
        "{:?} {:?}",
        r.outcome,
        r.events
    );
    assert_eq!(r.stdout, stdout, "{:?}", r.events);
}

/// Waits until `cond` holds, bounded.
fn wait_until(cond: impl Fn() -> bool) {
    let started = Instant::now();
    while !cond() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "provider condition not reached in 10s"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Every registered port is released exactly once; a completion is handed
/// to a chain at most once.
fn assert_settled(stats: &Stats, registered: u64) {
    assert_eq!(stats.registers, registered);
    assert_eq!(
        stats.releases, registered,
        "every port released exactly once"
    );
    assert!(
        stats.resumes <= stats.publishes,
        "resume without a publish: {stats:?}"
    );
    assert!(stats.resumes <= registered, "duplicate resume: {stats:?}");
}

/// Each `block` event is followed by a `wake` event carrying the SAME
/// virtual clock: external waiting never moves virtual time. Returns the
/// number of blocks.
fn assert_vclock_frozen(events: &[String]) -> usize {
    let mut expected: Option<u64> = None;
    let mut blocks = 0;
    for e in events {
        let Some(vclock) = e.strip_prefix("block vclock=") else {
            if let Some(v) = e.strip_prefix("wake vclock=") {
                assert_eq!(
                    expected.take(),
                    v.parse::<u64>().ok(),
                    "virtual clock moved across an external wait: {events:?}"
                );
            }
            continue;
        };
        assert!(expected.is_none(), "two blocks without a wake: {events:?}");
        let v = vclock.split(' ').next().unwrap().parse::<u64>().unwrap();
        expected = Some(v);
        blocks += 1;
    }
    assert!(expected.is_none(), "block without a wake: {events:?}");
    blocks
}

#[test]
fn completion_before_park_is_not_lost() {
    // The provider completes the job at registration time, i.e. strictly
    // before the chain reaches `await`: the await must observe it at once.
    let (registry, cancel) = fresh();
    registry.set_complete_on_register(Box::new(|_| Some(PortValue::I32(7))));
    let r = run(&registry, cancel, ONE, Box::new(|_, _| {}));
    delivered(&r, "7\n");
    assert_eq!(r.stdout, "7\n");
    assert_settled(&r.stats, 1);
    assert_eq!(r.stats.resumes, 1);
    assert_eq!(r.stats.blocks, 0, "the executor never had to block");
}

#[test]
fn completion_after_park_wakes_exactly_once() {
    let (registry, cancel) = fresh();
    // What the provider's two deliveries were classified as.
    let dispositions = Arc::new(std::sync::Mutex::new(Vec::new()));
    let provider_seen = Arc::clone(&dispositions);
    let r = run(
        &registry,
        cancel,
        ONE,
        Box::new(move |r, _| {
            wait_until(|| r.stats().blocks >= 1);
            std::thread::sleep(Duration::from_millis(150));
            let first = r.complete(1, PortValue::I32(9));
            // A duplicate delivery of the same one-shot port must not
            // publish again (the pull released the port).
            wait_until(|| r.stats().resumes == 1);
            let second = r.complete(1, PortValue::I32(10));
            *provider_seen.lock().expect("dispositions") = vec![first, second];
        }),
    );
    wait_until(|| !dispositions.lock().expect("dispositions").is_empty());
    assert_eq!(
        *dispositions.lock().expect("dispositions"),
        vec![
            CompletionDisposition::Publish,
            CompletionDisposition::DropLate
        ]
    );
    delivered(&r, "9\n");
    let s = registry.stats();
    assert_settled(&s, 1);
    assert_eq!((s.publishes, s.resumes, s.blocks), (1, 1, 1));
    assert_eq!(s.dropped_late, 1, "{s:?} {:?}", registry.events());
    // Woken by the provider's signal, not by the cancel-poll timeout.
    assert_eq!(s.idle_wakeups, 0, "{s:?}");
    assert!(
        s.max_wake_ns < 60_000_000,
        "wake latency {:?}",
        s.max_wake_ns
    );
    let pulls = r
        .events
        .iter()
        .filter(|e| e.as_str() == "pulled port 1")
        .count();
    assert_eq!(pulls, 1, "{:?} {:?}", r.outcome, r.events);
    assert_eq!(assert_vclock_frozen(&r.events), 1);
}

#[test]
fn idle_executor_does_not_busy_poll() {
    // The provider holds the job for 700ms with no completion and no
    // cancel. With a 250ms cancel poll that is ~2 timeout wakeups.
    let (registry, cancel) = fresh();
    let r = run(
        &registry,
        cancel,
        ONE,
        Box::new(|r, _| {
            wait_until(|| r.stats().blocks >= 1);
            std::thread::sleep(Duration::from_millis(700));
            r.complete(1, PortValue::I32(2));
        }),
    );
    delivered(&r, "2\n");
    assert_settled(&r.stats, 1);
    // 700ms suspended, 250ms cancel poll: 2-3 timeout wakeups in total
    // (a spinning loop would be thousands), none of them a resume.
    assert!((2..=3).contains(&r.stats.idle_wakeups), "{:?}", r.stats);
    assert!(r.elapsed >= Duration::from_millis(700));
    assert!(r.stats.max_wake_ns < 60_000_000, "{:?}", r.stats);
}

#[test]
fn provider_that_never_completes_exits_by_cancel() {
    let (registry, cancel) = fresh();
    let r = run(
        &registry,
        Arc::clone(&cancel),
        ONE,
        Box::new(move |r, cancel| {
            wait_until(|| r.stats().blocks >= 1);
            std::thread::sleep(Duration::from_millis(100));
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }),
    );
    assert!(
        matches!(r.outcome, ExecOutcome::Cancelled),
        "{:?}",
        r.outcome
    );
    assert_eq!(r.stats.publishes, 0);
    assert_eq!(r.stats.resumes, 0);
    assert_eq!(
        r.stats.releases, 1,
        "the open port is released once at teardown"
    );
    assert_eq!(assert_vclock_frozen(&r.events), 1);
}

#[test]
fn cancel_racing_completion_settles_exactly_once() {
    // 40 rounds; the completion and the host cancel are released together
    // and which one the executor observes first is allowed to vary.
    let mut cancelled = 0;
    let mut succeeded = 0;
    for round in 0..40 {
        let (registry, cancel) = fresh();
        let r = run(
            &registry,
            Arc::clone(&cancel),
            ONE,
            Box::new(move |r, cancel| {
                wait_until(|| r.stats().blocks >= 1);
                std::thread::sleep(Duration::from_millis(20));
                let flag = std::sync::atomic::Ordering::Relaxed;
                if round % 2 == 0 {
                    cancel.store(true, flag);
                    r.complete(1, PortValue::I32(5));
                } else {
                    r.complete(1, PortValue::I32(5));
                    cancel.store(true, flag);
                }
            }),
        );
        assert_settled(&r.stats, 1);
        assert_eq!(r.stats.idle_wakeups, 0, "round {round}");
        match r.outcome {
            ExecOutcome::Cancelled => cancelled += 1,
            ExecOutcome::Success { .. } => {
                delivered(&r, "5\n");
                assert_eq!(r.stats.resumes, 1, "round {round}");
                succeeded += 1;
            }
            other => panic!("round {round}: {other:?}\n{:?}", r.events),
        }
    }
    eprintln!("cancel race: cancelled={cancelled} succeeded={succeeded}");
}

#[test]
fn late_after_session_close_is_dropped_or_named() {
    let (registry, cancel) = fresh();
    let r = run(
        &registry,
        cancel,
        ONE,
        Box::new(|r, _| {
            wait_until(|| r.stats().registers == 1);
            r.complete(1, PortValue::I32(3));
        }),
    );
    delivered(&r, "3\n");
    let resumes = r.stats.resumes;
    assert_settled(&r.stats, 1);
    // The session is over (teardown advanced the generation): whatever
    // the provider still holds arrives late.
    assert_eq!(
        registry.complete(1, PortValue::I32(4)),
        CompletionDisposition::DropLate
    );
    assert_eq!(
        registry.complete(99, PortValue::I32(4)),
        CompletionDisposition::UnknownPort
    );
    let s = registry.stats();
    assert_eq!((s.dropped_late, s.unknown_port), (1, 1));
    assert_eq!(
        s.resumes, resumes,
        "a late arrival must not resume anything"
    );
    assert_eq!(s.releases, 1, "a late arrival must not release twice");
}

#[test]
fn three_jobs_reverse_completion_all_resume() {
    // Ports 2 and 3 complete while main is still parked on port 1, i.e.
    // before their own parks: three completions, three distinct wakes.
    let (registry, cancel) = fresh();
    let r = run(
        &registry,
        cancel,
        THREE,
        Box::new(|r, _| {
            wait_until(|| r.stats().registers == 3 && r.stats().blocks >= 1);
            for port in [3, 2, 1] {
                assert_eq!(
                    r.complete(port, PortValue::I32(port * 10)),
                    CompletionDisposition::Publish
                );
            }
        }),
    );
    delivered(&r, "60\n");
    assert_eq!(r.stdout, "60\n");
    assert_settled(&r.stats, 3);
    assert_eq!((r.stats.publishes, r.stats.resumes), (3, 3));
    let pulled: Vec<&str> = r
        .events
        .iter()
        .filter(|e| e.starts_with("pulled"))
        .map(String::as_str)
        .collect();
    assert_eq!(pulled, ["pulled port 1", "pulled port 2", "pulled port 3"]);
    assert_vclock_frozen(&r.events);
    // The record of what the provider delivered, in causal order.
    assert_eq!(
        r.trace,
        vec![
            (3, PortValue::I32(30)),
            (2, PortValue::I32(20)),
            (1, PortValue::I32(10))
        ]
    );
}

#[test]
fn recorded_trace_replays_identically_without_blocking() {
    let (live, cancel) = fresh();
    let recorded = run(
        &live,
        cancel,
        THREE,
        Box::new(|r, _| {
            wait_until(|| r.stats().registers == 3 && r.stats().blocks >= 1);
            for port in [3, 2, 1] {
                r.complete(port, PortValue::I32(port * 10));
            }
        }),
    );
    // Same trace, replayed three times with no provider thread: identical
    // stdout, exit value and pull order, and the executor never blocks.
    for _ in 0..3 {
        let (registry, _) = fresh();
        let r = replay(&registry, THREE, recorded.trace.clone());
        delivered(&r, "60\n");
        assert_eq!(r.stdout, recorded.stdout);
        assert_eq!(r.trace, recorded.trace);
        let pulled = |events: &[String]| -> Vec<String> {
            events
                .iter()
                .filter(|e| e.starts_with("pulled"))
                .cloned()
                .collect()
        };
        assert_eq!(pulled(&r.events), pulled(&recorded.events));
        assert_eq!((r.stats.blocks, r.stats.idle_wakeups), (0, 0));
        assert_settled(&r.stats, 3);
    }
}

#[test]
fn replay_with_a_missing_completion_is_a_named_error() {
    // Dropping one event from the trace leaves a chain waiting forever:
    // replay reports it instead of blocking or spinning.
    let (registry, _) = fresh();
    let r = replay(
        &registry,
        THREE,
        vec![(3, PortValue::I32(30)), (1, PortValue::I32(10))],
    );
    match &r.outcome {
        ExecOutcome::Infra(message) => {
            assert!(message.contains("c01a replay exhausted"), "{message}");
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    // Port 3's completion was published while main was still parked on
    // port 1: it is kept for the await that never came (released at
    // teardown), so only port 1 was ever handed to the chain.
    assert_eq!(
        (r.stats.publishes, r.stats.resumes),
        (2, 1),
        "{:?} {:?}",
        r.stats,
        r.events
    );
    assert_eq!(r.stats.blocks, 0);
    assert_eq!(r.stats.idle_wakeups, 0);
    assert_settled(&r.stats, 3);
}

#[test]
fn virtual_clock_freezes_across_external_wait() {
    // sleep(50) fires first, then main parks on the external port. The
    // virtual clock must read 50 at the block and still 50 at the wake,
    // however long the provider takes, and the timer after the resume
    // must still fire.
    let (registry, cancel) = fresh();
    let r = run(
        &registry,
        cancel,
        TIMERS_AROUND_WAIT,
        Box::new(|r, _| {
            wait_until(|| r.events().iter().any(|e| e.starts_with("block vclock=50")));
            std::thread::sleep(Duration::from_millis(150));
            r.complete(1, PortValue::I32(11));
        }),
    );
    delivered(&r, "11\n");
    assert_eq!(
        assert_vclock_frozen(&r.events),
        1,
        "{:?} {:?}",
        r.outcome,
        r.events
    );
    assert!(r.events.iter().any(|e| e == "block vclock=50 waiting=[1]"));
    assert!(r.events.iter().any(|e| e == "wake vclock=50"));
    assert_settled(&r.stats, 1);
}
