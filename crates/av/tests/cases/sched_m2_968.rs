//! PLAN-968 (M2-A): the task actor & event scheduler — `task`/`on`
//! declarations, `Task.spawn`, handle `send`/`ask`/`stop`, `reply`,
//! `await`, `go`, `sleep`, bounded mailboxes (backpressure), virtual
//! timers, orderly stop-hook drain and named rejections. Independent
//! oracles: exact stdout bytes + exit values (the canonical
//! `message_handler`/`spawn_with_state` obligations and the plan's
//! V-DETAIL-01..03, V-08 observables).

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::verify_mir;
use ace_core::source::compile_scheduler_source;

/// Full producer→consumer chain: scheduler source → compile → lower →
/// verify → ABC admit → the deterministic cooperative scheduler.
fn run_sched(src: &str) -> Result<(ExecOutcome, String), String> {
    run_reply_profile(src, false)
}

fn run_reply_profile(src: &str, ordinary: bool) -> Result<(ExecOutcome, String), String> {
    let compile = if ordinary {
        ace_core::source::compile_language_source
    } else {
        compile_scheduler_source
    };
    let compiled = compile(src, "probe.at", &[]).map_err(|ds| {
        ds.iter()
            .map(|d| d.render("probe.at", src))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mir = ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0)
        .map_err(|e| format!("lower: {e:?}"))?;
    verify_mir(&mir).map_err(|e| format!("verify_mir: {e:?}"))?;
    let abc = encode_abc(&mir).map_err(|e| format!("encode: {e:?}"))?;
    let flat = abc.to_flat();
    let loaded =
        ace_av_core::abc_verify::verify_abc_bytes(&flat, &mir.owner).map_err(|e| e.to_string())?;
    let mut host = ConsoleCapture::default();
    let (out, _trace) = execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut host,
    );
    let stdout = String::from_utf8_lossy(&host.stdout).to_string();
    Ok((out, stdout))
}

fn ok(src: &str, want_stdout: &str, want_exit: Option<i32>) {
    // PLAN-1098 F-02: one run judges BOTH the exit and the stdout. The old
    // helper ran every program twice (first for exit, then for stdout), which
    // doubled the cost of every scheduler case without a determinism oracle.
    // The determinism role is kept as one explicit case below.
    let (out, stdout) = run_sched(src)
        .unwrap_or_else(|e| panic!("compile failed: {e} for source:\n{src}"));
    match out {
        ExecOutcome::Success { value, .. } => {
            let got = match value {
                ace_av_core::contract::Value::I32(v) => v,
                other => panic!("non-i32 exit {other:?}"),
            };
            if let Some(w) = want_exit {
                assert_eq!(got, w, "exit mismatch for source:\n{src}");
            }
        }
        other => {
            panic!("expected success, got {other:?} (stdout {stdout:?}) for source:\n{src}")
        }
    }
    assert_eq!(stdout, want_stdout, "stdout mismatch for source:\n{src}");
}

/// PLAN-1098 F-02: the double-run determinism obligation of the old `ok`
/// helper, kept as ONE named case instead of paying it on every scheduler
/// example (replay must reproduce the exact outcome and stdout).
#[test]
fn sched_968_replay_is_deterministic() {
    let src = "task B {\n    on {\n        n int -> {\n            print(n)\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"B\", 2)\n    h.send(1)\n    h.send(2)\n    print(\"done\")\n}\n";
    let first = run_sched(src).expect("first scheduler run");
    let second = run_sched(src).expect("second scheduler run");
    assert_eq!(first.0, second.0, "replayed outcome differs");
    assert_eq!(first.1, second.1, "replayed stdout differs");
    assert_eq!(first.1, "done\n1\n2\n", "replay keeps the expected program");
}

fn rejected(src: &str, want_code: &str) {
    match run_sched(src) {
        Err(e) => {
            assert!(
                e.contains(want_code),
                "expected diagnostic {want_code}, got: {e} for source:\n{src}"
            );
        }
        Ok((out, stdout)) => panic!(
            "expected rejection {want_code}, got {out:?} (stdout {stdout:?}) for source:\n{src}"
        ),
    }
}

fn outcome_is(src: &str, msg_part: &str) {
    match run_sched(src) {
        Ok((out, _)) => {
            let text = format!("{out:?}");
            assert!(
                text.contains(msg_part),
                "expected outcome containing {msg_part:?}, got {text} for source:\n{src}"
            );
        }
        Err(e) => panic!("compile failed: {e} for source:\n{src}"),
    }
}

/// The canonical `message_handler.at` obligation (V-DETAIL-01): send(1)
/// prints exactly "got one"; unit-main observes through stdout only.
#[test]
fn sched_968_message_handler_canonical() {
    ok(
        "task Echo {\n    fn start() ! {\n    }\n    on {\n        1 -> {\n            print(\"got one\")\n        }\n        2 -> {\n            print(\"got two\")\n        }\n    }\n}\n\nfn main() {\n    let h = Task.spawn(\"Echo\", 16)\n    h.send(1)\n}\n",
        "got one\n",
        Some(0),
    );
}

/// The canonical `spawn_with_state.at` obligation (V-DETAIL-01): state
/// fields with defaults, positional spawn initializers and the legacy
/// bare-brace f-string interpolation print "mycounter: 15".
#[test]
fn sched_968_spawn_with_state_canonical() {
    ok(
        "task Counter {\n    count = 0\n    label = \"default\"\n    on { n int -> {\n        count = count + n\n        print(f\"{label}: {count}\")\n    } }\n}\n\nfn main() {\n    let h = Task.spawn(\"Counter\", 16, 10, \"mycounter\")\n    h.send(5)\n}\n",
        "mycounter: 15\n",
        Some(0),
    );
}

/// V-DETAIL-01: FIFO mailbox ordering — two sends dispatch in order.
#[test]
fn sched_968_mailbox_fifo_order() {
    ok(
        "task E {\n    on {\n        1 -> {\n            print(\"got one\")\n        }\n        2 -> {\n            print(\"got two\")\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"E\", 16)\n    h.send(2)\n    h.send(1)\n}\n",
        "got two\ngot one\n",
        Some(0),
    );
}

/// V-02/V-08: ask/await/reply correlation — the reply carries 41+1.
#[test]
fn sched_968_ask_await_reply() {
    ok(
        "task Q {\n    on {\n        n int -> {\n            reply(n + 1)\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"Q\", 16)\n    let v = h.ask(41).wait\n    print(\"reply:\")\n    print(v)\n}\n",
        "reply:\n42\n",
        Some(0),
    );
}

/// V-08: fire-and-forget `go` runs the call concurrently; the program
/// joins it before exiting.
#[test]
fn sched_968_go_fire_and_forget() {
    ok(
        "fn worker(n int) {\n    print(\"go:\")\n    print(n)\n}\nfn main() {\n    go worker(7)\n}\n",
        "go:\n7\n",
        Some(0),
    );
}

/// V-08/T-08: bounded mailbox backpressure — capacity 1, the sender
/// parks until the handler drains; all three messages still deliver.
#[test]
fn sched_968_backpressure_bounded_mailbox() {
    ok(
        "task B {\n    on {\n        n int -> {\n            sleep(50)\n            print(n)\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"B\", 1)\n    h.send(1)\n    h.send(2)\n    h.send(3)\n}\n",
        "1\n2\n3\n",
        Some(0),
    );
}

/// T-08/V-DETAIL-03: the stop hook runs at the orderly drain.
#[test]
fn sched_968_stop_hook_drain() {
    ok(
        "task S {\n    fn stop() ! {\n        print(\"stopped\")\n    }\n    on {\n        1 -> {\n            print(\"one\")\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"S\", 16)\n    h.send(1)\n}\n",
        "one\nstopped\n",
        Some(0),
    );
}

/// V-01: a virtual-timer sleep orders events across chains without wall
/// time (the sleeper prints after main).
#[test]
fn sched_968_virtual_timer_order() {
    ok(
        "fn main() {\n    go sleeper()\n    print(\"main\")\n}\nfn sleeper() {\n    sleep(100)\n    print(\"later\")\n}\n",
        "main\nlater\n",
        Some(0),
    );
}

/// V-DETAIL-02: unknown task name — named bind rejection.
#[test]
fn sched_968_neg_unknown_task() {
    rejected(
        "fn main() {\n    let h = Task.spawn(\"Nope\", 16)\n}\n",
        "source.sched-task",
    );
}

/// V-DETAIL-02: a malformed task declaration — named rejection, never a
/// panic (the recovery surface maps to the profile rejection).
#[test]
fn sched_968_neg_malformed_task() {
    rejected(
        "task T {\n    on {\n        1 ->\n    }\n}\nfn main() {\n}\n",
        "source.",
    );
}

/// V-DETAIL-01/02: no late commits — a send after stop is a named
/// terminal rejection.
#[test]
fn sched_968_neg_send_on_stopped_task() {
    outcome_is(
        "task C {\n    fn stop() ! {\n    }\n    on {\n        1 -> {\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"C\", 16)\n    h.stop()\n    h.send(1)\n}\n",
        "send on a closed task",
    );
}

/// V-DETAIL-02: `reply` outside an ask context — named terminal
/// rejection (the send-mode arm).
#[test]
fn sched_968_neg_reply_in_send_mode() {
    outcome_is(
        "task R {\n    on {\n        1 -> {\n            reply(9)\n        }\n    }\n}\nfn main() {\n    let h = Task.spawn(\"R\", 16)\n    h.send(1)\n}\n",
        "reply is only legal",
    );
}

/// PLAN-1067 (T-03): the reply domain is not hard-wired to i32. The CST
/// front end projects `reply(v)` straight to `__sched_reply`, so the
/// desugar's reply-type inference must recognize that spelling — without it
/// every task declared an i32 reply and non-int replies were unreachable.
/// A `bool` reply must now carry through the ask port and await as a bool on
/// the AV lane too (the fix is shared front-end, not native-only).
#[test]
fn typed_reply_domain_is_not_int_bound() {
    let src = r#"
task Q {
    on {
        n int -> {
            reply(true)
        }
    }
}
fn main() {
    let h = Task.spawn("Q", 4)
    let v = h.ask(1).wait
    print(v)
}
"#;
    ok(src, "true\n", Some(0));
}

#[test]
fn reply_local_and_literal_agree_in_both_profiles() {
    let template = r#"task Q {
    on {
        n int -> {
            reply(true)
        }
    }
}
fn main() {
    let h = Task.spawn("Q", 4)
    let v = h.ask(1).wait
    print(v)
}
"#;
    for ordinary in [false, true] {
        for (body, stdout) in [
            ("reply(true)", "true\n"),
            ("let b = true\n            reply(b)", "true\n"),
            (
                "let b = false\n            let c = b\n            reply(c)",
                "false\n",
            ),
        ] {
            let src = template.replace("reply(true)", body);
            let (out, text) = run_reply_profile(&src, ordinary).expect("typed reply");
            assert!(matches!(out, ExecOutcome::Success { .. }), "{out:?}");
            assert_eq!(text, stdout, "{ordinary}: {body}");
        }
        let bad = template.replace(
            "reply(true)",
            "let b = true\n            reply(b)\n            reply(1)",
        );
        let error = run_reply_profile(&bad, ordinary).unwrap_err();
        assert!(
            error.contains("source.sched-argument") && error.contains("takes bool"),
            "{error}"
        );
    }
}

/// PLAN-1067 T-05 (parity): an ask future whose actor stops WITHOUT replying
/// is a CLOSED future. The waiter terminates with the named language error —
/// never a fuel-guard exhaustion (the pre-T-05 behaviour) and never a hang.
/// The native lane reports the same message on its error channel.
#[test]
fn await_on_unreplied_ask_is_a_named_language_error() {
    let src = r#"
task Mute {
    fn stop() ! {
    }
    on {
        n int -> {
        }
    }
}
fn main() {
    let h = Task.spawn("Mute", 4)
    let p = h.ask(1)
    h.stop()
    let v = p.wait
    print(v)
}
"#;
    match run_sched(src) {
        Ok((ExecOutcome::Error { message, .. }, stdout)) => {
            assert_eq!(message, "task closed without replying");
            assert_eq!(stdout, "", "no value must be printed");
        }
        Ok((other, stdout)) => panic!(
            "expected the named language error, got {other:?} (stdout {stdout:?}) for source:\n{src}"
        ),
        Err(e) => panic!("compile failed: {e} for source:\n{src}"),
    }
}
/// PLAN-1067 review R-1067-2 (parity repair): a DUPLICATE reply must not
/// resurrect a consumed future. The first reply wins, the second is dropped,
/// and the second `await` reports the named already-consumed error — the same
/// outcome the native and a2r lanes report for this input.
#[test]
fn late_reply_does_not_resurrect_the_future() {
    let src = r#"
task L {
    on {
        n int -> {
            reply(1)
            reply(2)
        }
    }
}
fn main() {
    let h = Task.spawn("L", 4)
    let p = h.ask(9)
    let a = p.wait
    print(a)
    sleep(60)
    let b = p.wait
    print(b)
}
"#;
    match run_sched(src) {
        Ok((ExecOutcome::Error { message, .. }, stdout)) => {
            assert_eq!(message, "await on an already-consumed future");
            assert_eq!(stdout, "1\n", "the second reply must not be delivered");
        }
        Ok((other, stdout)) => panic!(
            "expected the named already-consumed error, got {other:?} (stdout {stdout:?}) for source:\n{src}"
        ),
        Err(e) => panic!("compile failed: {e} for source:\n{src}"),
    }
}

/// PLAN-1067 review R-1067-3 (parity repair): mailbox capacity 0 is refused by
/// name (it used to deadlock the deterministic scheduler on a resource guard).
#[test]
fn zero_capacity_is_a_named_language_error() {
    let src = r#"
task Z {
    on { n int -> {
        print(n)
    } }
}
fn main() {
    let h = Task.spawn("Z", 0)
    h.send(1)
    print(99)
}
"#;
    match run_sched(src) {
        Ok((ExecOutcome::Error { message, .. }, stdout)) => {
            assert_eq!(message, "task mailbox capacity must be at least 1");
            assert_eq!(stdout, "", "no value may be produced");
        }
        Ok((other, stdout)) => panic!(
            "expected the named capacity error, got {other:?} (stdout {stdout:?}) for source:\n{src}"
        ),
        Err(e) => panic!("compile failed: {e} for source:\n{src}"),
    }
}

/// PLAN-1067 review2 N-1067-3 (parity repair): an explicit `stop()` never
/// discards buffered deliveries. The queued ask must still be received and
/// answered before the stop hook runs — the same outcome the native lane gives
/// for this input (`one\ntwo\n2\n`).
#[test]
fn stop_keeps_buffered_deliveries() {
    let src = r#"
task Q {
    on {
        1 -> {
            print("one")
        }
        2 -> {
            print("two")
            reply(2)
        }
    }
}
fn main() {
    let q = Task.spawn("Q", 2)
    q.send(1)
    let p = q.ask(2)
    q.stop()
    let v = p.wait
    print(v)
}
"#;
    match run_sched(src) {
        Ok((ExecOutcome::Success { .. }, stdout)) => {
            assert_eq!(stdout, "one\ntwo\n2\n", "buffered deliveries dropped");
        }
        Ok((other, stdout)) => panic!(
            "expected success with both deliveries, got {other:?} (stdout {stdout:?}) for source:\n{src}"
        ),
        Err(e) => panic!("compile failed: {e} for source:\n{src}"),
    }
}
