//! PLAN-1273（D-1254-01）：handler 调用**本单元声明的 `fn`**、而该函数体内发 `Http`
//! 宿主调用时，事件车道不再把 handler 整段置为缺席——函数调用在位挂起，结果
//! 回来后从原处继续。未声明的裸名、宿主通道调用、被局部量遮蔽的名字保持施工前行为。
//!
//! 判据（可区分错误实现）：
//! ① 语句位调用（丢弃返回值）与其 `.await` 拼写都在场，恢复后**后续语句**才执行；
//! ② 同一 handler 里先后两次后端调用按序各挂起一次，后者读到前者的结果；
//! ③ 赋值右值位调用 + 循环体内调用；
//! ④ 挂起不跨会话残留；
//! ⑤ 负例：provider 缺席具名拒且状态回滚；未声明裸名仍是墙③原句；宿主通道调用
//!    仍缺席；局部量/形参遮蔽函数名时不放行。

use ace_av::component_event_sessions::{
    ComponentEventSession, ComponentEventSessionProgram, ComponentFieldValue, DispatchState,
    EventOutcome, HttpFailure, HttpProvider,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

const WALL3: &str = "handler calls require a declared widget message, same-unit store method, or checked list operation";

fn compile(src: &str) -> Result<ComponentEventSessionProgram, String> {
    // 每次编译用唯一路径：同名并发编译会互相串程序。
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let r = ComponentEventSessionProgram::compile(src, &format!("plan1273.called-fn.{n}"), LegacyWidgetAlias::Accept);
    r
}

struct FakeHttp {
    seen: std::sync::Arc<std::sync::Mutex<Vec<(String, String, Option<String>)>>>,
    /// job → 完成值（None=在途；测试注入）。
    results: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, Option<Result<String, String>>>>>,
    next_job: std::sync::Mutex<u64>,
}

impl HttpProvider for FakeHttp {
    fn http_start(&mut self, verb: &str, url: &str, body: Option<&str>) -> u64 {
        self.seen.lock().unwrap().push((verb.to_string(), url.to_string(), body.map(str::to_string)));
        let mut next = self.next_job.lock().unwrap();
        let job = *next;
        *next += 1;
        self.results.lock().unwrap().insert(job, None);
        job
    }
    fn http_poll(&mut self, job: u64) -> Option<Result<String, HttpFailure>> {
        self.results.lock().unwrap().get(&job)?.clone().map(|r| r.map_err(HttpFailure::Request))
    }
}

struct Rig {
    seen: std::sync::Arc<std::sync::Mutex<Vec<(String, String, Option<String>)>>>,
    results: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, Option<Result<String, String>>>>>,
}

impl Rig {
    fn new() -> Self {
        Self {
            seen: Default::default(),
            results: Default::default(),
        }
    }
    fn attach(&self, session: &mut ComponentEventSession) {
        session.set_http_provider(std::sync::Arc::new(std::sync::Mutex::new(FakeHttp {
            seen: self.seen.clone(),
            results: self.results.clone(),
            next_job: std::sync::Mutex::new(1),
        })));
    }
    fn finish(&self, job: u64, body: &str) {
        self.results.lock().unwrap().insert(job, Some(Ok(body.to_string())));
    }
    fn calls(&self) -> Vec<(String, String, Option<String>)> {
        self.seen.lock().unwrap().clone()
    }
}

const FNS: &str = r#"
fn fetch_id() int {
    let d = Http.get_json("auto:back:/api/notes")
    return d.id ?? 0
}
fn persist(n int) int {
    let r = json.parse(Http.post_json("auto:back:/api/notes", "{}"))
    return (r.id ?? 0) + n
}
"#;

fn app(body: &str) -> String {
    format!(
        "{FNS}widget App {{\n    msg {{ Load }}\n    model {{\n        var a int = 0\n        var b int = 0\n        var items []int = [1, 2]\n    }}\n    on {{\n        .Load -> {{\n{body}        }}\n    }}\n    view {{ text .a {{}} }}\n}}\n"
    )
}

fn state(session: &mut ComponentEventSession) -> (i32, i32) {
    let read = |name: &str| match session.read_state(name).unwrap().expect("field") {
        ComponentFieldValue::Int(v) => v,
        other => panic!("`{name}` must read back as Int, got {other:?}"),
    };
    (read("a"), read("b"))
}

fn suspended(r: &Result<(EventOutcome, DispatchState), String>) -> bool {
    matches!(r, Ok((_, DispatchState::SuspendedHttp)))
}

/// 恢复一次。`resume_http` 在 handler **再次挂起**（下一次 `Http` 调用在途）时
/// 返回 `None`，跑完才返回状态行；状态在 handler 跑完时整体落账。
fn resume(session: &mut ComponentEventSession) -> Option<Vec<(String, ComponentFieldValue)>> {
    match session.resume_http() {
        Some(Ok(states)) => Some(states),
        Some(Err(e)) => panic!("resume failed: {e}"),
        None => None,
    }
}

/// 注入第 `job` 个调用的结果并恢复；`done=false` 表示期望再次挂起。
fn finish_and_resume(
    rig: &Rig,
    session: &mut ComponentEventSession,
    job: u64,
    body: &str,
    done: bool,
) {
    rig.finish(job, body);
    let out = resume(session);
    assert_eq!(out.is_some(), done, "job {job}: done={done}, got {out:?}");
}

/// ①：语句位调用（丢弃返回值）在场；后续语句在恢复之后才执行。
/// （`.await` 拼写在普通函数上被 `source.age.await` 拒——合同方言由 prep 剥掉。）
#[test]
fn plan1273_statement_calls_stay_present_and_continue_after_resume() {
    let src = app("            persist(1)\n            .b = 7\n");
    let program = compile(&src).unwrap_or_else(|e| panic!("compile: {e}"));
    let rig = Rig::new();
    let mut session = program.open_session(&[]).unwrap();
    rig.attach(&mut session);
    assert_eq!(program.handlers().iter().map(|h| h.msg.as_str()).collect::<Vec<_>>(), ["Load"]);
    assert!(suspended(&session.dispatch_state("Load", &[])));
    assert_eq!(state(&mut session), (0, 0), "nothing after the call runs before the result");
    assert_eq!(
        rig.calls(),
        [("auto.http.post-json.v1".to_string(), "auto:back:/api/notes".to_string(), Some("{}".to_string()))]
    );
    finish_and_resume(&rig, &mut session, 1, r#"{"id":9}"#, true);
    assert_eq!(state(&mut session), (0, 7), "the statement after the call runs once, after the result");
}

/// ①b：普通函数上写 `.await` 被具名拒（prep 必须剥掉调用点的 `.await`）。
#[test]
fn plan1273_await_on_a_plain_function_is_refused_by_name() {
    let err = match compile(&app("            persist(1).await\n")) {
        Ok(_) => panic!("`.await` on a non-deferred function must be refused"),
        Err(e) => e,
    };
    assert!(err.contains("source.age.await") && err.contains("needs a `~T`"), "{err}");
}

/// ②：同一 handler 里先后两次后端调用按序各挂起一次；全部完成后状态整体落账。
#[test]
fn plan1273_two_backend_calls_in_one_handler_run_in_order() {
    let src = app("            .a = fetch_id()\n            persist(1)\n            .b = .a + 1\n");
    let program = compile(&src).unwrap_or_else(|e| panic!("compile: {e}"));
    let rig = Rig::new();
    let mut session = program.open_session(&[]).unwrap();
    rig.attach(&mut session);
    assert!(suspended(&session.dispatch_state("Load", &[])));
    assert_eq!(rig.calls().len(), 1, "the first call is in flight alone");
    finish_and_resume(&rig, &mut session, 1, r#"{"id":5}"#, false);
    assert_eq!(state(&mut session), (0, 0), "state lands when the handler completes");
    let calls = rig.calls();
    assert_eq!(calls.len(), 2, "the second call is issued only after the first result");
    assert_eq!(calls[1].0, "auto.http.post-json.v1");
    finish_and_resume(&rig, &mut session, 2, r#"{"id":9}"#, true);
    assert_eq!(state(&mut session), (5, 6), "the tail sees the first call's result");
}

/// ③：赋值右值位调用 + 循环体内逐个调用（每轮一次挂起）。
///
/// `Http.get_json` 已返回 JSON 值：外面再包一层 `json.parse` 会在恢复时报类型不匹配
/// （parse 要 str）——合同方言里读端点直接用 `Http.get_json`，写端点才 `json.parse`。
#[test]
fn plan1273_rhs_and_loop_calls_suspend_per_call() {
    let src = app(concat!(
        "            .a = fetch_id()\n",
        "            for t in .items {\n",
        "                persist(t)\n",
        "                .b = .b + 1\n",
        "            }\n",
    ));
    let program = compile(&src).unwrap_or_else(|e| panic!("compile: {e}"));
    let rig = Rig::new();
    let mut session = program.open_session(&[]).unwrap();
    rig.attach(&mut session);
    assert!(suspended(&session.dispatch_state("Load", &[])));
    for job in 1..=2 {
        finish_and_resume(&rig, &mut session, job, r#"{"id":4}"#, false);
    }
    finish_and_resume(&rig, &mut session, 3, r#"{"id":4}"#, true);
    assert_eq!(
        rig.calls().iter().map(|(verb, _, body)| (verb.clone(), body.clone())).collect::<Vec<_>>(),
        [
            ("auto.http.get-json.v1".to_string(), None),
            ("auto.http.post-json.v1".to_string(), Some("{}".to_string())),
            ("auto.http.post-json.v1".to_string(), Some("{}".to_string())),
        ]
    );
    assert_eq!(state(&mut session), (4, 2));
}
/// ④：挂起不跨会话残留——新会话重新从头发起调用。
#[test]
fn plan1273_suspension_does_not_leak_across_sessions() {
    let program = compile(&app("            .a = fetch_id()\n")).unwrap();
    let rig = Rig::new();
    let mut first = program.open_session(&[]).unwrap();
    rig.attach(&mut first);
    assert!(suspended(&first.dispatch_state("Load", &[])));
    rig.finish(1, r#"{"id":5}"#);
    resume(&mut first).expect("the handler completes");
    assert_eq!(state(&mut first), (5, 0));

    let mut second = program.open_session(&[]).unwrap();
    rig.attach(&mut second);
    assert_eq!(state(&mut second), (0, 0), "a fresh session starts clean");
    assert!(suspended(&second.dispatch_state("Load", &[])), "and suspends on its own call");
}

/// ⑤a：provider 缺席——具名拒，状态回滚（零效果）。
#[test]
fn plan1273_without_a_provider_the_handler_is_refused_and_rolls_back() {
    let program = compile(&app("            .a = 1\n            persist(1)\n")).unwrap();
    let mut session = program.open_session(&[]).unwrap();
    let err = session.dispatch("Load", &[]).expect_err("no provider attached");
    assert!(format!("{err:?}").contains("no http provider"), "{err}");
    assert_eq!(state(&mut session), (0, 0), "rolled back");
}

/// ⑤b：未声明的裸名到不了任何函数——widget 体里的施工前行为是 handler 缺席
/// （域外效果）：编译过、派发被拒、零效果；若将来改为具名拒，文案是墙③原句。
#[test]
fn plan1273_undeclared_bare_calls_keep_the_wall3_refusal() {
    match compile(&app("            nope(1)\n")) {
        Ok(program) => {
            assert!(program.handlers().is_empty(), "an undeclared callee leaves the handler absent");
            let mut session = program.open_session(&[]).unwrap();
            assert!(session.dispatch("Load", &[]).is_err());
            assert_eq!(state(&mut session), (0, 0));
        }
        Err(e) => assert!(e.contains("source.age.component-unsupported") && e.contains(WALL3), "{e}"),
    }
}

/// ⑤c：宿主通道调用仍缺席，派发被拒，零效果。
#[test]
fn plan1273_host_channel_calls_stay_absent() {
    let src = format!(
        "{FNS}widget App(on_done: msg) {{\n    msg {{ Load }}\n    model {{ var a int = 0 }}\n    on {{\n        .Load -> {{\n            fetch_id()\n            on_done()\n            .a = 1\n        }}\n    }}\n    view {{ text .a {{}} }}\n}}\n"
    );
    let program = compile(&src).unwrap_or_else(|e| panic!("compile: {e}"));
    assert!(program.handlers().is_empty(), "a handler that also calls a host channel stays absent");
    let mut session = program.open_session(&[]).unwrap();
    assert!(session.dispatch("Load", &[]).is_err());
    assert!(matches!(
        session.read_state("a").unwrap(),
        Some(ComponentFieldValue::Int(0))
    ));
}

/// ⑤d：绑定遮蔽函数名（`let` 局部量、循环变量、model 字段、形参）时，对这个名字的
/// 调用不是对已声明函数的调用——按施工前处理：handler 缺席、派发被拒、零效果、
/// 不发请求；**不**变成编译失败（原本能装载的程序仍能装载）。调用嵌在赋值右值里
/// 也算。
#[test]
fn plan1273_shadowed_function_names_stay_absent_as_before() {
    let bodies = [
        // 局部量遮蔽：`fetch_id` 是 int。
        "            let fetch_id int = 3\n            fetch_id()\n",
        // 循环变量遮蔽。
        "            for fetch_id in [1] {\n                fetch_id()\n            }\n",
        // 形参遮蔽，调用嵌在赋值右值里。
        "            .b = fetch_id()\n",
    ];
    for body in bodies {
        let src = app(body).replace("msg { Load }", "msg { Load(int) }").replace(".Load -> {", ".Load(fetch_id) -> {");
        // 前两例没有用到形参拼写以外的名字：两例都给 handler 一个叫 `fetch_id` 的形参
        // 无碍——局部量/循环变量遮蔽的判定与形参遮蔽同一条规则。
        let program = compile(&src)
            .unwrap_or_else(|e| panic!("a shadowed call must not turn into a compile failure: {e}"));
        assert!(program.handlers().is_empty(), "handler stays absent (body {body:?})");
        let rig = Rig::new();
        let mut session = program.open_session(&[]).unwrap();
        rig.attach(&mut session);
        assert!(session.dispatch("Load", &[ComponentFieldValue::Int(7)]).is_err());
        assert_eq!(state(&mut session), (0, 0), "zero effect");
        assert!(rig.calls().is_empty(), "the declared function is never reached");
    }

    // model 字段遮蔽。
    let src = app("            fetch_id()\n").replace(
        "        var items []int = [1, 2]\n",
        "        var items []int = [1, 2]\n        var fetch_id int = 0\n",
    );
    let program = compile(&src).unwrap_or_else(|e| panic!("field shadowing must not fail to compile: {e}"));
    assert!(program.handlers().is_empty(), "a field shadowing the function name keeps the handler absent");
    let rig = Rig::new();
    let mut session = program.open_session(&[]).unwrap();
    rig.attach(&mut session);
    assert!(session.dispatch("Load", &[]).is_err());
    assert!(rig.calls().is_empty());
}

/// ⑤f：已声明函数的体内若是别的域外效果（`print` 这类未定义名），编译期具名拒
/// （fail-closed）；通道调用需要 `msg` 形参，顶层函数没有这种参数类型，写不出来。
#[test]
fn plan1273_a_foreign_effect_inside_the_function_is_refused_by_name() {
    let src = format!(
        "{FNS}fn emit() int {{\n    print(\"x\")\n    return 1\n}}\nwidget App {{\n    msg {{ Load }}\n    model {{ var a int = 0 }}\n    on {{ .Load -> {{ .a = emit() }} }}\n    view {{ text .a {{}} }}\n}}\n"
    );
    let err = match compile(&src) {
        Ok(_) => panic!("an undefined effect inside a called function must be refused"),
        Err(e) => e,
    };
    assert!(err.contains("source.undefined") && err.contains("no function named `print`"), "{err}");
}



/// ⑤e：store handler 体内未声明的裸名——store 调用展开前后判定口径一致，
/// 仍是墙③原句的具名拒（PLAN-1254 ④a 的边界不因本次放行而变）。
#[test]
fn plan1273_undeclared_store_calls_are_still_refused_after_expansion() {
    let src = "store S {
    msg { Load, Helper }
    model { var count int = 0 }
    on {
        .Load -> { .Nope() }
        .Helper -> { .count = 5 }
    }
}
widget App {
    msg { Go }
    on { .Go -> { store.Load() } }
    view { text .store.count {} }
}
";
    match ComponentEventSessionProgram::compile(src, "plan1273.store-nope", LegacyWidgetAlias::Accept) {
        Ok(program) => {
            assert!(program.handlers().is_empty(), "an undeclared callee in a store body leaves every caller absent");
            assert!(program.open_session(&[]).unwrap().dispatch("Go", &[]).is_err());
        }
        Err(e) => assert!(e.contains("source.age.component-unsupported") && e.contains(WALL3), "{e}"),
    }
}

const NOTE: &str = "type Note {\n    id int\n    title Str\n}\n";

/// ⑥ 合同方言（auto-ui prep 在调用点内联后端调用）的三种形态在带类型化记录列表
/// 字段的 store 上都走得通：读端点的 JSON 数组直接赋给 `[]Note`、循环读记录、
/// 写端点丢弃结果。015 的 `list_notes` / `update_note` / 遍历笔记即是这三种。
#[test]
fn plan1273_call_site_dialect_shapes_run_on_a_record_list_store() {
    type Step = (&'static str, &'static str, &'static str, &'static str);
    let cases: &[Step] = &[
        (
            "read into []Note",
            "store S {\n    model {\n        var notes []Note = []\n        var n int = 0\n    }\n    on {\n        .Init -> {\n            .notes = Http.get_json(\"auto:back:/api/notes\")\n            .n = .notes.len()\n        }\n    }\n}",
            "[{\"id\":1,\"title\":\"a\"},{\"id\":2,\"title\":\"b\"}]",
            "auto.http.get-json.v1",
        ),
        (
            "write, discard",
            "store S {\n    model {\n        var title str = \"\"\n        var ok int = 0\n    }\n    on {\n        .Init -> {\n            let _ = json.parse(Http.put_json(\"auto:back:/api/notes/1\", json.stringify({ title: .title })))\n            .ok = 1\n        }\n    }\n}",
            "{\"ok\":true}",
            "auto.http.put-json.v1",
        ),
        (
            "loop over []Note",
            "store S {\n    model {\n        var notes []Note = []\n        var total int = 0\n    }\n    on {\n        .Init -> {\n            .notes = Http.get_json(\"auto:back:/api/notes\")\n            for n in .notes {\n                .total = .total + n.id\n            }\n        }\n    }\n}",
            "[{\"id\":1,\"title\":\"a\"},{\"id\":2,\"title\":\"b\"}]",
            "auto.http.get-json.v1",
        ),
    ];
    let expected = [("st_n", 2i32), ("st_ok", 1), ("st_total", 3)];
    for (i, (name, store, body, verb)) in cases.iter().enumerate() {
        let leaf = &expected[i].0.trim_start_matches("st_");
        let src = format!("{NOTE}{store}\nwidget App {{\n    msg {{ Go }}\n    on {{ .Go -> {{ store.Init() }} }}\n    view {{ text .store.{leaf} {{}} }}\n}}\n");
        let program = ComponentEventSessionProgram::compile(&src, &format!("plan1273.dialect.{i}"), LegacyWidgetAlias::Accept)
            .unwrap_or_else(|e| panic!("{name}: compile: {e}"));
        let rig = Rig::new();
        let mut session = program.open_session(&[]).unwrap();
        rig.attach(&mut session);
        assert!(suspended(&session.dispatch_state("Go", &[])), "{name}");
        rig.finish(1, body);
        let states = resume(&mut session).unwrap_or_else(|| panic!("{name}: the handler did not complete"));
        assert_eq!(rig.calls().len(), 1, "{name}");
        assert_eq!(rig.calls()[0].0, *verb, "{name}");
        assert!(rig.calls()[0].1.starts_with("auto:back:/api/notes"), "{name}: {}", rig.calls()[0].1);
        let (field, value) = expected[i];
        assert!(
            states.iter().any(|(n, v)| n == field && matches!(v, ComponentFieldValue::Int(x) if *x == value)),
            "{name}: expected {field} == {value}, got {states:?}"
        );
    }
}

