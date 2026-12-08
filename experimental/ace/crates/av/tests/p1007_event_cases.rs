//! The C01-AV executor cases (see `p1007_event_ports.rs` for the model).
use super::*;

fn acted() -> Option<Instant> {
    Some(Instant::now())
}

/// The provider completes 150ms after the start; the chain parks meanwhile
/// and is woken by the registry's signal (a 250ms poll would be late).
#[test]
fn park_then_complete_wakes_on_the_executor_thread() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, ONE, |ports| {
        wait_started(1);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            ports.complete(first_port(), PortValue::I32(9)),
            CompletionDisposition::Publish
        );
        acted()
    });
    delivered(&r, "9\n");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    assert_eq!(count(&r, |e| matches!(e, PortEvent::Cancelled { .. })), 0);
    // Resumed on the signal: well inside one poll interval.
    assert!(
        since_triggered(&r) < Duration::from_millis(150),
        "{:?}",
        r.elapsed
    );
}

/// The completion may land before the chain reaches `await`: it is kept.
#[test]
fn completion_racing_the_park_is_kept() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, ONE, |ports| {
        wait_started(1);
        ports.complete(first_port(), PortValue::I32(4));
        acted()
    });
    delivered(&r, "4\n");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// A negative start status is a named refusal: nothing will complete the
/// port, so `await` fails with that status and the port releases once.
#[test]
fn refused_job_fails_the_await_and_releases_once() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, &ONE.replace("1001", "2001"), |_ports| {
        wait_started(1);
        None
    });
    match &r.outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -7"), "{message}")
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    assert_eq!(r.stdout, "");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    assert_eq!(count(&r, |e| matches!(e, PortEvent::Cancelled { .. })), 1);
}

/// A completion carrying a status is a failed await.
#[test]
fn status_completion_fails_the_await() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, ONE, |ports| {
        wait_started(1);
        ports.complete(first_port(), PortValue::Status(-5));
        acted()
    });
    match &r.outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("status -5"), "{message}")
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// A host cancel that wakes the registry is observed at once (no poll).
#[test]
fn cancel_through_wake_exits_at_once() {
    let (mut table, decl) = fresh_table();
    let cancel = Arc::new(CancelFlag::new(false));
    let arm_cancel = Arc::clone(&cancel);
    let r = run_with(&mut table, &decl, ONE, &cancel, move |ports| {
        wait_started(1);
        std::thread::sleep(Duration::from_millis(50));
        arm_cancel.store(true, Ordering::Relaxed);
        ports.wake();
        acted()
    });
    assert!(
        matches!(r.outcome, ExecOutcome::Cancelled),
        "{:?}",
        r.outcome
    );
    assert!(
        since_triggered(&r) < Duration::from_millis(150),
        "{:?}",
        r.elapsed
    );
    // Nobody completed: the open event port is released exactly once.
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    assert_eq!(count(&r, |e| matches!(e, PortEvent::Published { .. })), 0);
}

/// A host cancel that does NOT wake the registry is still observed, within
/// the fallback interval.
#[test]
fn cancel_without_wake_is_observed_within_the_fallback() {
    let (mut table, decl) = fresh_table();
    let cancel = Arc::new(CancelFlag::new(false));
    let arm_cancel = Arc::clone(&cancel);
    let r = run_with(&mut table, &decl, ONE, &cancel, move |_ports| {
        wait_started(1);
        std::thread::sleep(Duration::from_millis(50));
        arm_cancel.store(true, Ordering::Relaxed);
        acted()
    });
    assert!(
        matches!(r.outcome, ExecOutcome::Cancelled),
        "{:?}",
        r.outcome
    );
    assert!(
        since_triggered(&r) < Duration::from_millis(600),
        "{:?}",
        r.elapsed
    );
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// After the run the session's ports are settled: a late arrival is
/// dropped, an unknown id is named.
#[test]
fn late_completion_after_the_run_drops() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, ONE, |ports| {
        wait_started(1);
        ports.complete(first_port(), PortValue::I32(1));
        acted()
    });
    delivered(&r, "1\n");
    let ports = table.completion_ports();
    assert_eq!(
        ports.complete(first_port(), PortValue::I32(2)),
        CompletionDisposition::DropLate
    );
    assert_eq!(
        ports.complete(99, PortValue::I32(2)),
        CompletionDisposition::UnknownPort
    );
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// Replay: the recorded order feeds the parked executor; no provider
/// completion takes part and the result is identical.
#[test]
fn replay_of_a_recorded_order_is_identical_and_never_blocks() {
    let (mut table, decl) = fresh_table();
    let live = run(&mut table, &decl, ONE, |ports| {
        wait_started(1);
        ports.complete(first_port(), PortValue::I32(9));
        acted()
    });
    delivered(&live, "9\n");
    let record: Vec<(u64, PortValue)> = live
        .events
        .iter()
        .filter_map(|e| match e {
            PortEvent::Published { port, value } => Some((*port, *value)),
            _ => None,
        })
        .collect();
    assert_eq!(record, vec![(1, PortValue::I32(9))]);
    let (mut table, decl) = fresh_table();
    table.completion_ports().set_event_replay(record);
    let r = run(&mut table, &decl, ONE, |_ports| {
        wait_started(1);
        // The replay supplies the completion; nothing is published here.
        None
    });
    delivered(&r, "9\n");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// A record that cannot satisfy a parked chain is a named error, never a
/// wait for a thread that does not exist.
#[test]
fn exhausted_replay_is_a_named_error() {
    let (mut table, decl) = fresh_table();
    table.completion_ports().set_event_replay(Vec::new());
    let r = run(&mut table, &decl, ONE, |_ports| {
        wait_started(1);
        None
    });
    match &r.outcome {
        ExecOutcome::Infra(message) => {
            assert!(message.contains("event replay exhausted"), "{message}")
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    assert!(r.elapsed < Duration::from_secs(2), "{:?}", r.elapsed);
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// SOURCE level: a user calls the event function and awaits its result.
/// No instruction is rewritten — this is the combined compile entry.
#[test]
fn source_level_event_call_compiles_and_awaits() {
    let (mut table, _decl) = fresh_table();
    let module = compile_event(SOURCE_ONE, &table).expect("the source compiles");
    let r = execute(
        &mut table,
        module,
        &Arc::new(CancelFlag::new(false)),
        |ports| {
            wait_started(1);
            std::thread::sleep(Duration::from_millis(100));
            ports.complete(first_port(), PortValue::I32(9));
            acted()
        },
    );
    delivered(&r, "9\n");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// SOURCE level negative controls: an event result is only a future.
#[test]
fn source_level_negative_controls() {
    let (table, _decl) = fresh_table();
    // An event result used as its value without `await`.
    let unawaited = SOURCE_ONE.replace("let v = f.wait\n print(v)", "print(f)");
    assert!(
        compile_event(&unawaited, &table).is_err(),
        "an unawaited event result must not type as its value"
    );
    // An ordinary i32 result cannot be awaited.
    let plain_awaited = SOURCE_ONE.replace("p1007_fetch(1001)", "p1007_plain(1001)");
    assert!(
        compile_event(&plain_awaited, &table).is_err(),
        "on.wait a non-event foreign result must stay rejected"
    );
}

/// A POSITIVE start status (the generated shim's panic report) must fail
/// the too.wait: nobody is going to complete the port.
#[test]
fn failed_start_fails_the_await_and_releases_once() {
    let (mut table, decl) = fresh_table();
    let r = run(&mut table, &decl, &ONE.replace("1001", "3001"), |_ports| {
        wait_started(1);
        None
    });
    match &r.outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("failed to start"), "{message}")
        }
        other => panic!(
            "{other:?}
{:?}",
            r.events
        ),
    }
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// An event call in a module WITHOUT the scheduler surface: there is no
/// chain to park, so the call is a named Infra failure (never a silent
/// block or a wrong value).
#[test]
fn event_call_outside_the_scheduler_surface_is_a_named_infra() {
    let (mut table, _decl) = fresh_table();
    let m = manifest();
    let admitted = m.clone().admit(&authority(&m)).expect("admits");
    // The plain language: an annotated main, the provider named by `use.rs`.
    let source = "use.rs p1007_event\nfn main() int {\n p1007_fetch(1001)\n return 0\n}\n";
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_language_source_with_foreign(
        source, "plain.at", &caps, &admitted,
    )
    .expect("the plain source compiles");
    let mir = ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("lowers");
    verify_mir(&mir).expect("mir");
    let flat = encode_abc(&mir).expect("encode").to_flat();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        ace_av_core::decode_abc(&flat).expect("decode"),
        &mir.owner,
        &table,
    )
    .expect("admits");
    let r = execute(
        &mut table,
        loaded,
        &Arc::new(CancelFlag::new(false)),
        |_ports| None,
    );
    match &r.outcome {
        ExecOutcome::Infra(message) => {
            assert!(
                message.contains("needs the scheduler execution lane"),
                "{message}"
            )
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    assert_eq!(started_count(), 0, "the job never starts");
}

/// The drain ruling: an event job that outlives main is closed exactly
/// like an unanswered ask, and its registry port is released at once.
#[test]
fn event_job_outliving_main_is_closed_by_the_drain() {
    let (mut table, _decl) = fresh_table();
    let source = format!(
        "{TASK}fn waiter() {{\n let f = p1007_fetch(1001)\n let v = f.wait\n}}\nfn main() {{\n go waiter()\n}}\n"
    );
    let module = compile_event(&source, &table).expect("the source compiles");
    let ports = table.completion_ports();
    let r = execute(
        &mut table,
        module,
        &Arc::new(CancelFlag::new(false)),
        |_ports| {
            wait_started(1);
            // Nothing completes the job: main returns while it is pending.
            None
        },
    );
    match &r.outcome {
        ExecOutcome::Error { message, .. } => {
            assert!(message.contains("closed without replying"), "{message}")
        }
        other => panic!("{other:?}\n{:?}", r.events),
    }
    // A completion arriving after the drain is a late drop, and the port
    // was released exactly once.
    assert_eq!(
        ports.complete(first_port(), PortValue::I32(1)),
        CompletionDisposition::DropLate
    );
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
}

/// A unit job (`ret=unit`) at SOURCE level: `f.wait` as a statement yields
/// no value, the chain resumes exactly once when the job completes.
#[test]
fn source_level_unit_job_waits_as_a_statement() {
    let (mut table, _decl) = fresh_table();
    let module = compile_event(SOURCE_UNIT, &table).expect("the source compiles");
    let r = execute(
        &mut table,
        module,
        &Arc::new(CancelFlag::new(false)),
        |ports| {
            wait_started(1);
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(
                ports.complete(first_port(), PortValue::Unit),
                CompletionDisposition::Publish
            );
            acted()
        },
    );
    // Resumed exactly once: the print ran one time, after the completion.
    delivered(&r, "done\n");
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    assert!(
        since_triggered(&r) < Duration::from_millis(150),
        "{:?}",
        r.elapsed
    );
    // A second completion of the same job is a late drop.
    assert_eq!(
        table
            .completion_ports()
            .complete(first_port(), PortValue::Unit),
        CompletionDisposition::DropLate
    );
}

/// A unit job that refuses to start: the start status is still named, and
/// `f.wait` is where the caller learns it.
#[test]
fn source_level_unit_job_refusal_fails_the_wait() {
    for (message, needle) in [(2001, "status -7"), (3001, "failed to start")] {
        let (mut table, _decl) = fresh_table();
        let module = compile_event(
            &SOURCE_UNIT.replace("p1007_start(1001)", &format!("p1007_start({message})")),
            &table,
        )
        .expect("the source compiles");
        let r = execute(
            &mut table,
            module,
            &Arc::new(CancelFlag::new(false)),
            |_ports| {
                wait_started(1);
                None
            },
        );
        match &r.outcome {
            ExecOutcome::Error { message, .. } => {
                assert!(message.contains(needle), "{message}")
            }
            other => panic!("{other:?}\n{:?}", r.events),
        }
        assert_eq!(r.stdout, "", "the code after the wait never ran");
        assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    }
}

/// SOURCE level negative controls for the unit job: its wait yields nothing,
/// so the result cannot be bound or used.
#[test]
fn source_level_unit_job_negative_controls() {
    let (table, _decl) = fresh_table();
    let bound = SOURCE_UNIT.replace(" f.wait\n", " let v = f.wait\n print(v)\n");
    assert!(
        compile_event(&bound, &table).is_err(),
        "a unit wait must not bind a value"
    );
    // Its value cannot be printed either: the wait yields nothing.
    let printed = SOURCE_UNIT.replace(" print(\"done\")", " print(f.wait)");
    assert!(
        compile_event(&printed, &table).is_err(),
        "a unit wait must not be used as a value"
    );
}

/// Generation safety: a port id belongs to ONE run's registry. A provider
/// still holding the previous run's ports cannot complete the next run's
/// chain, even where the numeric ids collide.
#[test]
fn a_previous_generation_cannot_complete_the_next_run() {
    // Run 1 completes; the provider keeps its ports and the port id.
    let (mut table, _decl) = fresh_table();
    let module = compile_event(SOURCE_ONE, &table).expect("the source compiles");
    let r = execute(
        &mut table,
        module,
        &Arc::new(CancelFlag::new(false)),
        |ports| {
            wait_started(1);
            ports.complete(first_port(), PortValue::I32(3));
            acted()
        },
    );
    delivered(&r, "3\n");
    let old_ports = table.completion_ports();
    let old_port = first_port();

    // Run 2: the next registry, with the SAME numeric port id.
    let (mut table, _decl) = fresh_table();
    let module = compile_event(SOURCE_ONE, &table).expect("the source compiles");
    let cancel = Arc::new(CancelFlag::new(false));
    let arm_cancel = Arc::clone(&cancel);
    let r = execute(&mut table, module, &cancel, move |ports| {
        wait_started(1);
        assert_eq!(first_port(), old_port, "the ids collide on purpose");
        assert_eq!(
            old_ports.complete(old_port, PortValue::I32(9)),
            CompletionDisposition::DropLate
        );
        // Nothing resumes the chain: only the host's cancel ends the wait.
        std::thread::sleep(Duration::from_millis(150));
        arm_cancel.store(true, Ordering::Relaxed);
        ports.wake();
        acted()
    });
    assert!(
        matches!(r.outcome, ExecOutcome::Cancelled),
        "{:?}",
        r.outcome
    );
    assert_eq!(
        r.stdout, "",
        "the old generation's value never reached the chain"
    );
    assert_eq!(count(&r, is_released), 1, "{:?}", r.events);
    assert_eq!(
        count(&r, |e| matches!(e, PortEvent::Published { .. })),
        0,
        "{:?}",
        r.events
    );
}
