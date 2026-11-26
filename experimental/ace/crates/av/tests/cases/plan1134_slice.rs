//! PLAN-1134（T-02）：长解释器计算的**分片让出**——每执行段用完步数预算即
//! 返回 `Sliced`（帧保留、零提交），调用方在两段之间观察，再 `resume_slice`
//! 继续；最终一次完成提交。`None` 预算保持旧语义（一次跑完）。
use ace_av::component_event_sessions::{
    ComponentEventSessionProgram, DispatchState, EventOutcome,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

/// 一段足够长的纯计算（不涉及 Http），用来量分片边界。
const SRC: &str = "node Probe {\n    model {\n        value int = 0\n        other int = 0\n    }\n    on Work {\n        value = 0\n        for value < 400 {\n            other = other + 1\n            value = value + 1\n        }\n    }\n    view {\n        text \"x\" {}\n    }\n}\n";

fn program() -> ComponentEventSessionProgram {
    ComponentEventSessionProgram::compile(SRC, "plan1134.slice", LegacyWidgetAlias::Accept)
        .expect("compile")
}

fn value(session: &ace_av::component_event_sessions::ComponentEventSession, field: &str) -> String {
    session
        .read_states()
        .unwrap()
        .into_iter()
        .find(|(name, _)| name == field)
        .map(|(_, v)| format!("{v:?}"))
        .unwrap_or_default()
}

#[test]
fn a_step_budget_yields_without_committing_and_resumes_to_completion() {
    let program = program();
    // 基线：不限预算一次跑完（旧语义）。
    let mut unbounded = program.open_session(&[]).expect("open");
    let (outcome, state) = unbounded.dispatch_state("Work", &[]).expect("work");
    assert_eq!(outcome, EventOutcome::Dispatched);
    assert_eq!(state, DispatchState::Settled);
    let expected_value = value(&unbounded, "value");
    let expected_other = value(&unbounded, "other");
    assert_eq!(expected_value, "Int(400)", "the loop ran to completion");
    assert_eq!(expected_other, "Int(400)", "one increment per iteration");

    // 分片：每段 40 步——必须多次让出，且让出期间零提交。
    let mut sliced = program.open_session(&[]).expect("open");
    sliced.set_slice_steps(Some(40));
    let (_, state) = sliced.dispatch_state("Work", &[]).expect("work");
    assert_eq!(
        state,
        DispatchState::Sliced,
        "a small step budget must yield before the handler completes"
    );
    assert_eq!(
        value(&sliced, "value"),
        "Int(0)",
        "a slice boundary commits nothing"
    );
    let mut slices = 1;
    loop {
        match sliced.resume_slice() {
            // 本段又让出：帧仍保留，继续下一段（让出期间始终零提交）。
            None => {
                slices += 1;
                assert!(slices < 1000, "the sliced lane must make progress");
                assert_eq!(
                    value(&sliced, "other"),
                    "Int(0)",
                    "still zero before completion"
                );
            }
            Some(Ok(_)) => break,
            Some(Err(error)) => panic!("resume failed: {error}"),
        }
    }
    assert!(slices > 1, "the loop really yielded {slices} times");
    assert_eq!(
        value(&sliced, "value"),
        expected_value,
        "the resumed run commits the same final value as the unbounded one"
    );
    assert_eq!(value(&sliced, "other"), expected_other);
    assert_eq!(sliced.audit().handler_entries, 1, "exactly one real entry");
}

#[test]
fn an_unbounded_budget_keeps_the_old_single_segment_semantics() {
    let program = program();
    let mut session = program.open_session(&[]).expect("open");
    session.set_slice_steps(None);
    let (_, state) = session.dispatch_state("Work", &[]).expect("work");
    assert_eq!(state, DispatchState::Settled);
    assert_eq!(value(&session, "value"), "Int(400)");
}
