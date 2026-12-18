use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_observed, execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, LanguageErrorKind, ResourceKind, Value};
use ace_av_core::host::{ConsoleHost, HostError, Stream, STDOUT};
use ace_av_core::mir::{MirInstr, MirModule, Terminator};

const STACK: &str = r#"
fn leaf(n int) int {
    let text = "leaf".clone()
    if n == 0 { fail(text) }
    return n + text.len()
}
fn middle(n int) int {
    let text = "mid".clone()
    return leaf(n) + text.len()
}
fn outer(n int) int {
    let text = "outer".clone()
    return middle(n) + text.len()
}
fn main() int {
    try { return outer(0) }
    catch e {
        if e == "leaf" { return outer(30) }
        return 0
    }
}
"#;

fn lower(source: &str) -> MirModule {
    let checked = ace_core::source::compile_language_source(source, "errors.at", &[STDOUT.into()])
        .expect("check ordinary Auto source");
    ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0)
        .expect("lower checked source")
}

fn load(mir: &MirModule) -> LoadedModule {
    ace_av_core::verify_mir(mir).expect("verify MIR");
    let abc = encode_abc(mir).expect("encode ABC");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit ABC")
}

fn assert_released(trace: &ExecTrace, minimum_allocations: usize) {
    assert_eq!(trace.frames_remaining, 0);
    let arena = trace.arena.as_ref().expect("owned arena");
    let mut allocations: Vec<_> = arena.alloc_events().iter().map(|event| event.id).collect();
    let mut releases: Vec<_> = arena.free_events().iter().map(|event| event.id).collect();
    assert!(allocations.len() >= minimum_allocations);
    allocations.sort_unstable();
    releases.sort_unstable();
    assert_eq!(allocations, releases);
    assert_eq!(arena.live(), 0);
}

#[test]
fn unwind_releases_three_activations_and_allows_a_second_call() {
    let module = load(&lower(STACK));
    let (outcome, trace) =
        execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "{outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 1);
    assert_eq!(trace.call_frame_commits, 6);
    let error = trace
        .last_language_error
        .expect("handled error observation");
    assert_eq!(error.kind, LanguageErrorKind::Explicit);
    assert!(error.span.is_some());
    assert_released(&trace, 6);
}

#[test]
fn frame_budget_exit_does_not_enter_language_handler() {
    let module = load(&lower(STACK));
    let limits = ExecLimits {
        max_frames: 3,
        ..Default::default()
    };
    let (outcome, trace) = execute_observed(&module, &limits, &CancelFlag::new(false));
    assert!(
        matches!(
            outcome,
            ExecOutcome::Resource {
                kind: ResourceKind::Frames,
                ..
            }
        ),
        "{outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 0);
    assert_eq!(trace.call_frame_commits, 2);
    assert_released(&trace, 2);

    // A non-language terminal state must leave the admitted module reusable.
    let (outcome, trace) =
        execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "the same module must run normally after the frame budget outcome: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 1);
    assert_released(&trace, 6);
}

#[test]
fn rethrow_keeps_original_index_error_span() {
    let source = r#"
fn leaf() int { let xs = [1]; return xs[9] }
fn main() int { try { return leaf() } catch { rethrow() } }
"#;
    let module = load(&lower(source));
    let (outcome, trace) =
        execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    let ExecOutcome::Error {
        message,
        span: Some(span),
    } = outcome
    else {
        panic!("expected rethrow with a source span, got {outcome:?}");
    };
    assert_eq!(message, "IndexError: index 9 out of range");
    assert_eq!(&source[span.start as usize..span.end as usize], "xs[9]");
    let origin = trace.last_language_error.expect("origin preserved");
    assert_eq!(origin.kind, LanguageErrorKind::ListIndex);
    assert_eq!(origin.span, Some(span));
    assert_eq!(trace.handled_language_errors, 2);
    assert_released(&trace, 1);
}

#[test]
fn verifier_rejects_reading_the_failed_call_result() {
    let mut mir = lower(STACK);
    let entry = &mut mir.funcs[mir.entry as usize];
    let (unwind, destination) = entry
        .blocks
        .iter()
        .find_map(|block| {
            if let (Terminator::Invoke { unwind, .. }, Some(MirInstr::Call { dst, .. })) =
                (&block.term, block.instrs.last())
            {
                Some((*unwind, *dst))
            } else {
                None
            }
        })
        .expect("shared lowering emitted a checked call and exceptional edge");
    entry.blocks[unwind as usize].term = Terminator::Return { value: destination };
    assert_eq!(
        ace_av_core::verify_mir(&mir).unwrap_err().code(),
        "mir.uninitialized-read",
    );
}

#[test]
fn console_authority_cancellation_and_io_failure_stay_outside_catch() {
    struct RejectingConsole {
        cancel: bool,
        fail_io: bool,
        writes: Vec<Vec<u8>>,
    }

    impl ConsoleHost for RejectingConsole {
        fn retained_bytes(&self) -> usize {
            0
        }

        fn write(
            &mut self,
            stream: Stream,
            bytes: &[u8],
            flag: &CancelFlag,
        ) -> Result<(), HostError> {
            assert_eq!(stream, Stream::Stdout);
            self.writes.push(bytes.to_vec());
            if self.cancel {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                Err(HostError::Cancelled)
            } else if self.fail_io {
                Err(HostError::Io("deliberate failure".into()))
            } else {
                Ok(())
            }
        }
    }

    let source = r#"
fn leaf() int {
    let text = "entered".clone()
    print(text)
    fail("language error")
}
fn main() int {
    try { return leaf() }
    catch { print("caught"); return 42 }
}
"#;
    let mir = lower(source);
    let module = load(&mir);
    let limits = ExecLimits::default();
    let mut host = RejectingConsole {
        cancel: false,
        fail_io: false,
        writes: Vec::new(),
    };
    let (absent, trace) = execute_observed(&module, &limits, &CancelFlag::new(false));
    assert!(
        matches!(absent, ExecOutcome::Infra(message) if message.starts_with("host.unauthorized:"))
    );
    assert_eq!(trace.handled_language_errors, 0);
    assert!(host.writes.is_empty());

    host.fail_io = true;
    let flag = CancelFlag::new(false);
    let (outcome, trace) = execute_sched(&module, &limits, &flag, &mut host);
    assert!(
        matches!(outcome, ExecOutcome::Infra(ref message) if message == "host.io: deliberate failure")
    );
    assert_eq!(trace.handled_language_errors, 0);
    assert_eq!(trace.frames_remaining, 0);
    assert_eq!(host.writes, [b"entered\n".to_vec()]);

    host.writes.clear();
    host.cancel = true;
    host.fail_io = false;
    let (outcome, trace) = execute_sched(&module, &limits, &flag, &mut host);
    assert!(matches!(outcome, ExecOutcome::Cancelled));
    assert_eq!(trace.handled_language_errors, 0);
    assert_eq!(trace.frames_remaining, 0);
    assert_eq!(host.writes, [b"entered\n".to_vec()]);

    // The host failure/cancellation ends this execution, not the module:
    // a fresh execution with a healthy console can still catch its own error.
    host.writes.clear();
    host.cancel = false;
    let fresh = CancelFlag::new(false);
    let (outcome, trace) = execute_sched(&module, &limits, &fresh, &mut host);
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    assert_eq!(trace.handled_language_errors, 1);
    assert_eq!(trace.frames_remaining, 0);
    assert_eq!(host.writes, [b"entered\n".to_vec(), b"caught\n".to_vec()]);
}

#[test]
fn local_error_origin_survives_cross_activation_rethrow() {
    let source = r#"
fn leaf() int {
    try { fail("original error") } catch { rethrow() }
    return 0
}
fn main() int { try { return leaf() } catch { rethrow() } }
"#;
    let mir = lower(source);
    let module = load(&mir);
    let (outcome, trace) =
        execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    let ExecOutcome::Error {
        message,
        span: Some(span),
    } = outcome
    else {
        panic!("expected the original error and its site, got {outcome:?}");
    };
    assert_eq!(message, "original error");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        r#""original error""#
    );
    let origin = trace
        .last_language_error
        .expect("original error observation");
    assert_eq!(origin.kind, LanguageErrorKind::Explicit);
    assert_eq!(origin.span, Some(span));
    assert_released(&trace, 1);
}

/// The exact source frozen by PLAN-1145's A2R-only cross-call probe. Two
/// `finally` frames write through a `mut` record before the error reaches
/// the outer catch.
const CROSS_CALL_FINALLY: &str = r#"type Trace { n int }
fn inner(mut t Trace) int {
  try { fail("deep-boom") } finally { t.n = t.n * 10 + 1 }
  return 0
}
fn middle(mut t Trace) int {
  try { return inner(t.mut) } finally { t.n = t.n * 10 + 2 }
}
fn main() int {
  var t = Trace(0)
  try { let r = middle(t.mut); if r != 0 { return 0 } }
  catch e { if t.n == 12 { return 42 } }
  return 0
}
"#;

fn run_plan1372(source: &str) -> (ExecOutcome, ExecTrace) {
    let module = load(&lower(source));
    execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false))
}

#[test]
fn cross_call_finally_preserves_mut_writeback_and_origin() {
    let (outcome, trace) = run_plan1372(CROSS_CALL_FINALLY);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "both finally write-backs must reach the outer catch: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 3);
    let origin = trace
        .last_language_error
        .expect("the original error observation survives");
    assert_eq!(origin.kind, LanguageErrorKind::Explicit);
    let span = origin
        .span
        .expect("the original fail keeps its source span");
    assert_eq!(
        &CROSS_CALL_FINALLY[span.start as usize..span.end as usize],
        r#""deep-boom""#
    );
    assert_released(&trace, 0);
}

#[test]
fn cross_call_finally_changed_inner_write_reaches_the_catch() {
    let source = CROSS_CALL_FINALLY
        .replace("t.n * 10 + 1", "t.n * 10 + 3")
        .replace("t.n == 12", "t.n == 32");
    assert_ne!(source, CROSS_CALL_FINALLY);
    let (outcome, trace) = run_plan1372(&source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "the changed inner coefficient must produce 32, not match a literal 12: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 3);
    let origin = trace.last_language_error.expect("origin preserved");
    let span = origin.span.expect("original fail span preserved");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        r#""deep-boom""#
    );
    assert_released(&trace, 0);
}

#[test]
fn cross_call_finally_normal_return_writes_back_once_per_frame() {
    let source = r#"type Trace { n int }
fn inner(mut t Trace) int {
  try { return 19 } finally { t.n = t.n * 10 + 1 }
}
fn middle(mut t Trace) int {
  try { return inner(t.mut) } finally { t.n = t.n * 10 + 2 }
}
fn main() int {
  var t = Trace(0)
  let r = middle(t.mut)
  if r != 19 { return 0 }
  if t.n != 12 { return 0 }
  return r * 2 + 4
}
"#;
    let (outcome, trace) = run_plan1372(source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "normal return must preserve both write-backs exactly once: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 0);
    assert!(trace.last_language_error.is_none());
    assert_released(&trace, 0);
}

#[test]
fn mut_writeback_after_a_caught_error_allows_a_second_call() {
    let source = r#"type Trace { n int }
fn bump(mut t Trace) int {
  t.n = t.n * 10 + 1
  if t.n == 1 { fail("first") }
  return t.n
}
fn main() int {
  var t = Trace(0)
  try {
    let first = bump(t.mut)
    if first != 0 { return 0 }
  }
  catch e { if e != "first" { return 0 } }
  if t.n != 1 { return 0 }
  let second = bump(t.mut)
  if second != 11 { return 0 }
  if t.n != 11 { return 0 }
  return 42
}
"#;
    let (outcome, trace) = run_plan1372(source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "the catch must observe the first write and a second call must update it again: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 1);
    let origin = trace
        .last_language_error
        .expect("original error observation");
    let span = origin.span.expect("original fail span");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        r#""first""#
    );
    assert_released(&trace, 0);
}

#[test]
fn mut_writeback_crosses_an_intermediate_frame_without_a_local_handler() {
    let source = r#"type Trace { n int }
fn inner(mut t Trace) int {
  t.n = t.n * 10 + 1
  fail("inner-only")
}
fn middle(mut t Trace) int {
  return inner(t.mut)
}
fn main() int {
  var t = Trace(0)
  try { return middle(t.mut) }
  catch e { if t.n == 1 { return 42 } }
  return 0
}
"#;
    let (outcome, trace) = run_plan1372(source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "the innermost write must cross both unwound frames: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 1);
    let origin = trace
        .last_language_error
        .expect("original error observation");
    let span = origin.span.expect("original fail span");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        r#""inner-only""#
    );
    assert_released(&trace, 0);
}

#[test]
fn cross_call_finally_releases_unwound_frame_locals_after_writing_back() {
    let source = r#"type Trace { n int }
fn inner(mut t Trace) int {
  let inner_text = "inner-frame".clone()
  if inner_text.len() == 0 { return 0 }
  try { fail("deep-boom") } finally { t.n = t.n * 10 + 1 }
  return 0
}
fn middle(mut t Trace) int {
  let middle_text = "middle-frame".clone()
  if middle_text.len() == 0 { return 0 }
  try { return inner(t.mut) } finally { t.n = t.n * 10 + 2 }
}
fn main() int {
  var t = Trace(0)
  try { let r = middle(t.mut); if r != 0 { return 0 } }
  catch e { if t.n == 12 { return 42 } }
  return 0
}
"#;
    let (outcome, trace) = run_plan1372(source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "the write-backs survive while both unwound frames release their owned locals: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 3);
    assert_released(&trace, 2);
}

const OWNED_MUT_UNWIND: &str = r#"type Holder { text Str; n int }
fn inner(mut h Holder) int {
  let local = "inner-unwind".clone()
  if local.len() == 0 { return 0 }
  h.text = "changed".clone()
  h.n = 1
  fail("owned-boom")
}
fn main() int {
  var h = Holder("initial".clone(), 0)
  try { inner(h.mut) }
  catch e { return 73 }
  return 0
}
"#;

#[test]
fn owned_mut_writeback_commits_before_the_remaining_frame_sweep() {
    use ace_av_core::lifecycle::{Act, DisownVia, OwnVia, OwnerKind};

    let (outcome, trace) = run_plan1372(OWNED_MUT_UNWIND);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(73),
                ..
            }
        ),
        "the owned record's error must reach the catch: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 1);
    let origin = trace
        .last_language_error
        .expect("original error observation");
    let span = origin.span.expect("original fail span");
    assert_eq!(
        &OWNED_MUT_UNWIND[span.start as usize..span.end as usize],
        r#""owned-boom""#
    );
    assert_released(&trace, 2);

    let events = trace.lifecycle.events();
    let root = events
        .iter()
        .find(|event| event.act == Act::FrameEnter)
        .expect("root frame enter")
        .frame;
    let callee = events
        .iter()
        .find(|event| event.act == Act::FrameEnter && event.frame != root)
        .expect("callee frame enter")
        .frame;
    let installed = events
        .iter()
        .position(|event| {
            event.act == Act::Own
                && event.frame == root
                && event.kind == Some(OwnerKind::Record)
                && event.via_owned == Some(OwnVia::Received)
        })
        .expect("the caller slot receives the write-back");
    let swept = events
        .iter()
        .position(|event| {
            event.act == Act::Disown
                && event.frame == callee
                && event.via_disowned == Some(DisownVia::Swept)
        })
        .expect("the remaining callee local is swept");
    let left = events
        .iter()
        .position(|event| event.act == Act::FrameLeave && event.frame == callee)
        .expect("callee frame leave");
    assert!(
        installed < swept && installed < left,
        "write-back must be installed before remaining locals are swept: \
         installed={installed}, swept={swept}, frame-leave={left}"
    );
}

#[test]
fn owned_mut_writeback_commit_fault_finishes_unwound_frame_cleanup() {
    use ace_av_core::lifecycle::{Act, DisownVia, OwnVia, OwnerKind};

    let module = load(&lower(OWNED_MUT_UNWIND));
    let cancel = CancelFlag::new(false);
    let mut discovery = ExecLimits::default();
    discovery.fault_after_allocs = Some(u64::MAX);
    let (ok, discovery_trace) = execute_observed(&module, &discovery, &cancel);
    assert!(matches!(ok, ExecOutcome::Success { .. }), "{ok:?}");
    let attempts = discovery_trace.alloc_events;
    assert!(attempts >= 1, "the fixture must allocate at least once");

    let mut saw_writeback_fault = false;
    for k in 1..=attempts {
        let mut limits = ExecLimits::default();
        limits.fault_after_allocs = Some(k);
        let (outcome, trace) = execute_observed(&module, &limits, &cancel);
        let ExecOutcome::Infra(message) = &outcome else {
            continue;
        };
        assert!(
            message.contains("fault-injected at value allocation"),
            "unexpected Infra at k={k}: {message}"
        );
        let events = trace.lifecycle.events();
        let root = events
            .iter()
            .find(|event| event.act == Act::FrameEnter)
            .expect("root frame enter")
            .frame;
        let moved_parameter = events.iter().any(|event| {
            event.act == Act::Disown
                && event.frame != root
                && event.kind == Some(OwnerKind::Record)
                && event.via_disowned == Some(DisownVia::MovedOut)
        });
        let installed = events.iter().any(|event| {
            event.act == Act::Own
                && event.frame == root
                && event.kind == Some(OwnerKind::Record)
                && event.via_owned == Some(OwnVia::Received)
        });
        if moved_parameter && !installed {
            saw_writeback_fault = true;
            assert_eq!(
                trace.handled_language_errors, 0,
                "a write-back fault is Infra, never a caught language error"
            );
            assert_released(&trace, 2);
        }
    }
    assert!(
        saw_writeback_fault,
        "no fault point reached the write-back commit inside unwind"
    );
}

#[test]
fn uncaught_language_error_keeps_message_and_releases_frames() {
    let source = r#"fn leaf() int {
  let held = "leaf-held".clone()
  fail("final-parity-uncaught")
}
fn main() int { return leaf() }
"#;
    let (outcome, trace) = run_plan1372(source);
    let ExecOutcome::Error {
        message,
        span: Some(span),
    } = outcome
    else {
        panic!("uncaught fail must stay a language error with its span: {outcome:?}");
    };
    assert_eq!(message, "final-parity-uncaught");
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        r#""final-parity-uncaught""#
    );
    assert_eq!(trace.handled_language_errors, 0);
    let origin = trace
        .last_language_error
        .expect("uncaught origin observation");
    assert_eq!(origin.kind, LanguageErrorKind::Explicit);
    assert_eq!(origin.span, Some(span));
    assert_eq!(trace.frames_remaining, 0);
    assert_released(&trace, 1);
}

#[test]
fn plain_return_73_is_success_without_a_language_error() {
    let source = "fn main() int { return 73 }";
    let (outcome, trace) = run_plan1372(source);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(73),
                ..
            }
        ),
        "an ordinary integer return is not a language error: {outcome:?}"
    );
    assert_eq!(trace.handled_language_errors, 0);
    assert!(trace.last_language_error.is_none());
    assert_released(&trace, 0);
}
