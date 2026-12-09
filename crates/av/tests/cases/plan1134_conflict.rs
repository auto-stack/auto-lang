//! PLAN-1134（T-02）：续跑时的**字段级冲突**——挂起期同字段被并发提交时，
//! 并发者胜出、本事件对该字段零提交，冲突字段名交给调用方（桥记 `conflict`）。
use ace_av::component_event_sessions::{
    ComponentEventSessionProgram, DispatchState, EventOutcome, HttpFailure,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

const SRC: &str = "node Probe {\n    msg Msg { Load, Bump, BumpShared }\n    model {\n        value int = 0\n        other int = 0\n    }\n    on {\n        .Load -> {\n            var resp = Http.post_json(\"http://127.0.0.1:7072/slow\", \"q=1\")\n            .value = 1\n        }\n        .Bump -> {\n            .other = .other + 1\n        }\n        .BumpShared -> {\n            .value = .value + 5\n        }\n    }\n    view {\n        text \"x\" {}\n    }\n}\n";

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
        self.results.lock().unwrap().get(&job)?.clone()
            .map(|result| result.map_err(HttpFailure::Request))
    }
}

fn open() -> (
    ace_av::component_event_sessions::ComponentEventSession,
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, Option<Result<String, String>>>>>,
) {
    let program = ComponentEventSessionProgram::compile(SRC, "plan1134.conflict", LegacyWidgetAlias::Accept)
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
fn unrelated_concurrent_write_survives_the_resume() {
    let (mut session, results) = open();
    let (outcome, state) = session.dispatch_state("Load", &[]).expect("load");
    assert_eq!(outcome, EventOutcome::Dispatched);
    assert_eq!(state, DispatchState::SuspendedHttp);
    session.dispatch("Bump", &[]).expect("bump during suspension");
    results.lock().unwrap().insert(1, Some(Ok("{}".into())));
    session.resume_http().expect("resume result").expect("resume ok");
    assert_eq!(value(&session, "value"), "Int(1)", "the event's own write commits");
    assert_eq!(value(&session, "other"), "Int(1)", "the concurrent write is preserved");
    assert_eq!(session.audit().conflicts, 0);
    assert!(session.take_conflict().is_none());
}

#[test]
fn same_field_concurrent_write_wins_and_is_reported_as_conflict() {
    let (mut session, results) = open();
    let (_, state) = session.dispatch_state("Load", &[]).expect("load");
    assert_eq!(state, DispatchState::SuspendedHttp);
    session.dispatch("BumpShared", &[]).expect("concurrent same-field write");
    assert_eq!(value(&session, "value"), "Int(5)");
    results.lock().unwrap().insert(1, Some(Ok("{}".into())));
    session.resume_http().expect("resume result").expect("resume ok");
    assert_eq!(
        value(&session, "value"),
        "Int(5)",
        "the concurrent writer keeps the field (the suspended event commits zero)"
    );
    assert_eq!(value(&session, "other"), "Int(0)");
    assert_eq!(session.audit().conflicts, 1);
    assert_eq!(session.take_conflict(), Some(vec!["value".to_string()]));
    assert!(session.take_conflict().is_none(), "conflict is taken once");
}
