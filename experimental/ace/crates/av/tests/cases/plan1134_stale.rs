//! PLAN-1134（T-02）：读依赖过期（`stale`）——挂起 handler 读到的模型字段在
//! 挂起期被并发改写时，本事件续跑零提交并以 `stale` 结算；不读的字段变了
//! 不触发（与同字段写冲突互为对照）。
use ace_av::component_event_sessions::{
    ComponentEventSessionProgram, DispatchState, EventOutcome, HttpFailure,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

const SRC: &str = "node Probe {\n    msg Msg { Load, BumpRead, BumpOther }\n    model {\n        seed int = 7\n        other int = 0\n        value int = 0\n    }\n    on {\n        .Load -> {\n            var resp = Http.post_json(\"http://127.0.0.1:7073/slow\", \"q=1\")\n            .value = .seed\n        }\n        .BumpRead -> {\n            .seed = .seed + 100\n        }\n        .BumpOther -> {\n            .other = .other + 1\n        }\n    }\n    view {\n        text \"x\" {}\n    }\n}\n";

struct FakeHttp {
    results:
        std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, Option<Result<String, String>>>>>,
    next_job: std::sync::Mutex<u64>,
}

impl ace_av::component_event_sessions::HttpProvider for FakeHttp {
    fn http_start(&mut self, _verb: &str, _url: &str, _body: Option<&str>) -> u64 {
        let mut next = self.next_job.lock().unwrap();
        let job = *next;
        *next += 1;
        self.results.lock().unwrap().insert(job, None);
        job
    }

    fn http_poll(&mut self, job: u64) -> Option<Result<String, HttpFailure>> {
        self.results
            .lock()
            .unwrap()
            .get(&job)?
            .clone()
            .map(|result| result.map_err(HttpFailure::Request))
    }
}

fn open() -> (
    ace_av::component_event_sessions::ComponentEventSession,
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, Option<Result<String, String>>>>>,
) {
    let program = ComponentEventSessionProgram::compile(
        SRC,
        "plan1134.stale",
        LegacyWidgetAlias::Accept,
    )
    .expect("compile");
    let mut session = program.open_session(&[]).expect("open");
    let results = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let provider = std::sync::Arc::new(std::sync::Mutex::new(FakeHttp {
        results: results.clone(),
        next_job: std::sync::Mutex::new(1),
    }));
    session.set_http_provider(provider);
    (session, results)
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
fn read_dependency_change_settles_the_resume_as_stale() {
    let (mut session, results) = open();
    let (outcome, state) = session.dispatch_state("Load", &[]).expect("load");
    assert_eq!(outcome, EventOutcome::Dispatched);
    assert_eq!(state, DispatchState::SuspendedHttp);
    // 挂起期改写本 handler **读到**的字段。
    session.dispatch("BumpRead", &[]).expect("bump the read dependency");
    assert_eq!(value(&session, "seed"), "Int(107)");
    results.lock().unwrap().insert(1, Some(Ok("{}".into())));
    let states = session.resume_http().expect("resume result").expect("resume ok");
    assert!(
        states.iter().any(|(n, _)| n == "seed"),
        "the stale resume returns the live (concurrent) states"
    );
    assert_eq!(
        value(&session, "value"),
        "Int(0)",
        "a stale event commits zero fields"
    );
    assert_eq!(session.audit().stale, 1);
    assert_eq!(session.take_stale(), Some(vec!["seed".to_string()]));
    assert!(session.take_stale().is_none(), "stale is taken once");
    assert_eq!(session.audit().conflicts, 0, "a stale read is not a write conflict");
}

#[test]
fn unrelated_field_change_keeps_the_resume_committing() {
    let (mut session, results) = open();
    let (_, state) = session.dispatch_state("Load", &[]).expect("load");
    assert_eq!(state, DispatchState::SuspendedHttp);
    session.dispatch("BumpOther", &[]).expect("bump an unread field");
    results.lock().unwrap().insert(1, Some(Ok("{}".into())));
    session.resume_http().expect("resume result").expect("resume ok");
    assert_eq!(value(&session, "value"), "Int(7)", "the event's own write commits");
    assert_eq!(value(&session, "other"), "Int(1)", "the concurrent write survives");
    assert_eq!(session.audit().stale, 0);
    assert!(session.take_stale().is_none());
}
