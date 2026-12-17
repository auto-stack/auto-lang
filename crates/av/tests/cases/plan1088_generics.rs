use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{
    execute_observed, execute_sched, execute_with_arena, CancelFlag, ExecLimits, ExecTrace,
};
use ace_av_core::contract::{
    ExecOutcome, ResourceKind, Value, AV_DYNAMIC_PROFILE, MIR_DYNAMIC_SCHEMA,
    SHARED_COLLECTION_ARGS_CAPABILITY, TEXT_CASE_CAPABILITY,
};
use ace_av_core::host::{ConsoleHost, HostError, Stream};
use ace_av_core::mir::{MirInstr, MirModule};
use ace_av_core::owned_text::StrArena;
use ace_core::source::adapter::compile_language_source_with;

fn lower(source: &str) -> MirModule {
    let caps = ["ac.source.language.av/v1".into(), "console.stdout".into()];
    let path = "generics.at";
    let checked = compile_language_source_with(source, path, &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, path, &caps)
    })
    .expect("compile ordinary source");
    ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0).expect("lower to MIR")
}

#[derive(Default)]
struct GenericOwnerConsole {
    cancel_on_write: bool,
    writes: usize,
}

impl ConsoleHost for GenericOwnerConsole {
    fn retained_bytes(&self) -> usize {
        0
    }

    fn write(
        &mut self,
        stream: Stream,
        bytes: &[u8],
        cancel: &CancelFlag,
    ) -> Result<(), HostError> {
        assert_eq!(stream, Stream::Stdout);
        assert_eq!(bytes, b"live\n");
        self.writes += 1;
        if self.cancel_on_write {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            return Err(HostError::Cancelled);
        }
        Ok(())
    }
}

#[test]
fn cancelled_callback_releases_the_generic_owner_and_replays() {
    let module = load(&lower(
        r#"
fn keep<T>(move value T) T { return value.move }
fn main() int {
    let held = keep("live".clone())
    print(held)
    return 38 + held.len()
}
"#,
    ));
    let mut host = GenericOwnerConsole {
        cancel_on_write: true,
        ..Default::default()
    };
    let limits = ExecLimits::default();
    let (outcome, trace) = execute_sched(&module, &limits, &CancelFlag::new(false), &mut host);
    assert!(matches!(outcome, ExecOutcome::Cancelled));
    assert_eq!(host.writes, 1);
    let cancelled_allocations = assert_released(trace);
    assert!(
        cancelled_allocations >= 1,
        "the provider saw a live generic owner"
    );

    let mut host = GenericOwnerConsole::default();
    let (outcome, trace) = execute_sched(&module, &limits, &CancelFlag::new(false), &mut host);
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    assert_eq!(host.writes, 1);
    assert_eq!(assert_released(trace), cancelled_allocations);
}

fn load(mir: &MirModule) -> LoadedModule {
    ace_av_core::verify_mir(mir).expect("verify MIR");
    let abc = encode_abc(mir).expect("encode ABC");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit ABC")
}

fn assert_released(trace: ExecTrace) -> usize {
    assert_eq!(trace.frames_remaining, 0);
    let arena = trace.arena.expect("text and list arena");
    let mut allocations: Vec<_> = arena
        .alloc_events()
        .into_iter()
        .map(|event| event.id)
        .collect();
    let mut releases: Vec<_> = arena
        .free_events()
        .into_iter()
        .map(|event| event.id)
        .collect();
    allocations.sort_unstable();
    releases.sort_unstable();
    assert_eq!(allocations, releases);
    assert_eq!(arena.live(), 0);
    allocations.len()
}

#[test]
fn lowercase_roundtrips_the_wire_and_preserves_contextual_unicode() {
    let source = r#"
fn main() int {
    let title = "xİSTANBUL ΟΣ ΣΟ Жz".clone()
    let folded = title.slice(1, title.len() - 1).to_lower()
    let other = "ΟΣ".lower()
    if folded == "i̇stanbul ος σο ж" && other == "ος" && title == "xİSTANBUL ΟΣ ΣΟ Жz" {
        return 1
    }
    return 0
}
"#;
    let mut mir = lower(source);
    assert!(mir
        .funcs
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instrs)
        .any(|instr| matches!(instr, MirInstr::StrLower { .. })));
    for shared_widget_profile in [false, true] {
        if shared_widget_profile {
            mir.profile = AV_DYNAMIC_PROFILE.into();
            mir.owner.schema = MIR_DYNAMIC_SCHEMA.into();
            mir.capabilities.push(SHARED_COLLECTION_ARGS_CAPABILITY.into());
            for function in &mut mir.funcs {
                function.owner.schema.clone_from(&mir.owner.schema);
            }
        }
        mir.capabilities.retain(|cap| cap != TEXT_CASE_CAPABILITY);
        let error = ace_av_core::verify_mir(&mir).expect_err("lowercase requires explicit admission");
        assert_eq!(error.code(), "mir.profile-instr");
        mir.capabilities.push(TEXT_CASE_CAPABILITY.into());
        let module = load(&mir);
        let (outcome, trace) =
            execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
        assert!(
            matches!(outcome, ExecOutcome::Success { value: Value::I32(1), .. }),
            "{outcome:?}"
        );
        assert!(assert_released(trace) >= 3);
    }
}

#[test]
fn uppercase_checks_admission_and_fuel_with_owned_generic_live() {
    let mut mir = lower(&format!(
        r#"
fn keep<T>(move value T) T {{ return value.move }}
fn main() int {{
    let held = keep("fresh".clone())
    let converted = "{}".to_upper()
    return held.len() + converted.len()
}}
"#,
        "ß".repeat(1_024)
    ));
    assert!(mir
        .funcs
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.instrs)
        .any(|instr| matches!(instr, MirInstr::StrUpper { .. })));
    mir.capabilities.retain(|cap| cap != TEXT_CASE_CAPABILITY);
    let error = ace_av_core::verify_mir(&mir).expect_err("uppercase requires explicit admission");
    assert_eq!(error.code(), "mir.profile-instr");
    mir.capabilities.push(TEXT_CASE_CAPABILITY.into());
    let module = load(&mir);
    let limited = ExecLimits {
        max_steps: 2_500,
        ..ExecLimits::default()
    };
    let cancel = CancelFlag::new(false);
    let (outcome, trace) = execute_observed(&module, &limited, &cancel);
    assert!(matches!(
        outcome,
        ExecOutcome::Resource {
            kind: ResourceKind::InstrSteps,
            ..
        }
    ));
    assert!(assert_released(trace) >= 1, "a generic owner was live");
    let (outcome, trace) = execute_observed(&module, &ExecLimits::default(), &cancel);
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(2053),
            ..
        }
    ));
    assert!(assert_released(trace) >= 2);
}

#[test]
fn typed_filter_allocation_fault_releases_owners_and_allows_replay() {
    let module = load(&lower(
        r#"
type Note { id int; title str }
fn main() int {
    let notes = List<Note>.new([Note(0,"x"), Note(19,"y"), Note(23,"z")])
    let selected = notes.filter(fn(n Note) bool { return n.id > 0 })
    return selected[0].id + selected[1].id
}
"#,
    ));
    let limits = ExecLimits::default();
    let cancel = CancelFlag::new(false);
    let (outcome, trace) = execute_observed(&module, &limits, &cancel);
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let allocations = assert_released(trace);
    assert!(
        allocations >= 8,
        "source, snapshot, and result owners were allocated"
    );

    let arena = StrArena::new();
    arena.set_fault_at(allocations as u64);
    let (outcome, trace) = execute_with_arena(&module, &limits, &cancel, arena);
    assert!(matches!(outcome, ExecOutcome::Infra(ref reason) if reason.contains("fault-injected")));
    assert_eq!(assert_released(trace), allocations - 1);

    let (outcome, trace) = execute_observed(&module, &limits, &cancel);
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    assert_eq!(assert_released(trace), allocations);
}

/// PLAN-1364 V-03: Alpha and Beta both conform to both specs and have the same
/// field value. The independent bound slots still select two concrete methods
/// on each call: choose<Alpha,Beta> = 42, choose<Beta,Alpha> = 43, then 42 again.
#[test]
fn plan1364_alternating_multi_bound_instances_select_distinct_methods() {
    let module = load(&lower(
        r#"
spec First { fn first() int }
spec Second { fn second() int }
type Alpha as First, Second {
    n int
    fn first() int { return .n }
    fn second() int { return 0 }
}
type Beta as First, Second {
    n int
    fn first() int { return .n + 3 }
    fn second() int { return 2 }
}
fn choose<T has First, U has Second>(a T, b U) int {
    return a.first() + b.second()
}
fn main() int {
    let a = Alpha { n: 40 }
    let b = Beta { n: 40 }
    let x = choose(a, b)
    let y = choose(b, a)
    let z = choose(a, b)
    if x == 42 && y == 43 && z == 42 { return 42 }
    return 0
}
"#,
    ));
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
    assert_eq!(trace.frames_remaining, 0);
}

/// PLAN-1364 V-02: the second independently bounded parameter is checked after
/// the first one passes, and an unclaimed method name cannot satisfy it.
#[test]
fn plan1364_second_bound_missing_is_named_before_lowering() {
    let caps = ["ac.source.language.av/v1".into(), "console.stdout".into()];
    let source = r#"
spec First { fn first() int }
spec Second { fn second() int }
type FirstOnly as First { n int; fn first() int { return .n } }
type Lookalike { n int; fn second() int { return .n } }
fn combine<T has First, U has Second>(a T, b U) int {
    return a.first() + b.second()
}
fn main() int { return combine(FirstOnly(40), Lookalike(2)) }
"#;
    let error = match compile_language_source_with(source, "generics.at", &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, "generics.at", &caps)
    }) {
        Ok(_) => panic!("Lookalike has the method name but no Second conformance"),
        Err(diagnostics) => diagnostics,
    };
    let detail: Vec<_> = error
        .iter()
        .map(|d| format!("{} {} {}", d.stage.as_str(), d.code, d.message))
        .collect();
    assert!(
        error.iter().any(|d| {
            d.code == "source.instances-bound"
                && d.message.contains("does not satisfy `Second`")
                && d.message.contains("bound of `U`")
        }),
        "expected the named second-slot rejection, got {detail:#?}"
    );
}

/// PLAN-1364 V-01/V-02: a bound on a record template must see the full spec
/// closure, including a synthesized generic record instance. Outer<T has Base>
/// receives Num (declares only Derived) and Box<int> (template declares only
/// Derived); their inherited Base member supplies base() while extra() adds 2.
#[test]
fn plan1364_inherited_bound_accepts_concrete_and_synthesized_record_arguments() {
    let module = load(&lower(
        r#"
spec Base { fn base() int { return 40 } }
spec Derived: Base { fn extra() int { return 2 } }
type Num as Derived { n int }
type Box<T> as Derived { inner T }
type Outer<T has Base> { inner T }
fn main() int {
    let n = Num { n: 0 }
    let by_value Outer<Num> = Outer { inner: n }
    let b = Box<int> { inner: 0 }
    let by_instance Outer<Box<int>> = Outer { inner: b }
    return by_value.inner.base() + by_instance.inner.extra()
}
"#,
    ));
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
    assert_eq!(trace.frames_remaining, 0);
}
