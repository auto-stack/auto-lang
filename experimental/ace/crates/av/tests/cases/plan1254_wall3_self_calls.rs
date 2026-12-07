//! PLAN-1254（PLAN-1146 墙③，V-03）：store handler 体内**不带限定**的自调用
//! `.Msg(…)` 按 store 内联展开。
//!
//! 判据（可区分错误实现）：
//! ① 展开后的状态与逐个直接派发被调 handler 等价（无参 + 带参）；
//! ② 自调用嵌套在 `if` / `for` 内同样展开，循环变量可作实参；
//! ③ `.Helper()` 与作者手写的限定拼写 `S.Helper()` 结果一致；同源两个 store 各有
//!    同名消息时各归各（多 Store 的方法名带 Store 名）；
//! ④ 边界不放宽：未声明的调用名仍是墙③原句拒绝；自递归/互递归、实参数不符具名拒；
//!    widget 体里不限定地调 store 消息、widget 通道调用、宿主通知调用——调用者
//!    handler 缺席，派发被拒且状态零效果；形参遮蔽消息名时不改写。

use ace_av::component_event_sessions::{
    ComponentEventSession, ComponentEventSessionProgram, ComponentFieldValue,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

const WALL3: &str = "handler calls require a declared widget message, same-unit store method, or checked list operation";

fn compile(src: &str) -> Result<ComponentEventSessionProgram, String> {
    ComponentEventSessionProgram::compile(src, "plan1254.wall3", LegacyWidgetAlias::Accept)
}

fn texts(session: &mut ComponentEventSession) -> Vec<String> {
    session.read_texts().unwrap()
}

fn int(session: &mut ComponentEventSession, name: &str) -> i32 {
    match session.read_state(name).unwrap().expect("observable field") {
        ComponentFieldValue::Int(v) => v,
        other => panic!("`{name}` must read back as Int, got {other:?}"),
    }
}

fn handler_names(program: &ComponentEventSessionProgram) -> Vec<&str> {
    program.handlers().iter().map(|h| h.msg.as_str()).collect()
}

/// 单 store 模板：`Load` 体可换；`Helper` 置 5，`Bump(v)` 累加。
fn single_store(load_body: &str, extra: &str) -> String {
    format!(
        concat!(
            "store S {{\n",
            "    msg {{ Load, Helper, Bump(int), Ping, Pong }}\n",
            "    model {{\n",
            "        var count int = 0\n",
            "        var items []int = [1, 2, 4]\n",
            "    }}\n",
            "    on {{\n",
            "{load_body}\n",
            "        .Helper -> {{ .count = 5 }}\n",
            "        .Bump(v) -> {{ .count = .count + v }}\n",
            "{extra}",
            "    }}\n",
            "}}\n",
            "widget App {{\n",
            "    msg {{ Go }}\n",
            "    on {{ .Go -> {{ store.Load() }} }}\n",
            "    view {{ text .store.count {{}} }}\n",
            "}}\n"
        ),
        load_body = load_body,
        extra = extra,
    )
}

const LOAD_SELF_CALLS: &str =
    "        .Load -> {\n            .Helper()\n            .Bump(2)\n        }\n";

/// ①：无参 + 带参自调用展开后，与直接派发 `St_Helper`、`St_Bump(2)` 等价。
#[test]
fn plan1254_store_self_calls_expand_to_the_dispatched_state() {
    let program =
        compile(&single_store(LOAD_SELF_CALLS, "")).unwrap_or_else(|e| panic!("compile: {e}"));
    assert_eq!(
        handler_names(&program),
        ["Go", "St_Load", "St_Helper", "St_Bump"]
    );
    let mut session = program.open_session(&[]).unwrap();
    session.dispatch("Go", &[]).unwrap();
    assert_eq!(texts(&mut session), ["7"], ".Helper() then .Bump(2) must run in order");

    let mut direct = program.open_session(&[]).unwrap();
    direct.dispatch("St_Helper", &[]).unwrap();
    direct
        .dispatch("St_Bump", &[ComponentFieldValue::Int(2)])
        .unwrap();
    assert_eq!(texts(&mut direct), ["7"], "same state as dispatching the callees one by one");

    // 另开会话：自调用在每次派发里重新执行，不跨会话残留。
    let mut again = program.open_session(&[]).unwrap();
    again.dispatch("Go", &[]).unwrap();
    assert_eq!(texts(&mut again), ["7"]);
}

/// ②：自调用嵌套在 `if` 与 `for` 内；循环变量作实参。
#[test]
fn plan1254_store_self_calls_expand_inside_branches_and_loops() {
    let load = concat!(
        "        .Load -> {\n",
        "            if .items.len() > 0 {\n",
        "                .Helper()\n",
        "            }\n",
        "            for x in .items {\n",
        "                .Bump(x)\n",
        "            }\n",
        "        }\n",
    );
    let program = compile(&single_store(load, "")).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    session.dispatch("Go", &[]).unwrap();
    assert_eq!(texts(&mut session), ["12"], "5 + (1 + 2 + 4)");
}

/// ③：`.Helper()` 与限定拼写 `S.Helper()` 等价；两个 store 各自自调用互不串。
#[test]
fn plan1254_unqualified_and_qualified_self_calls_agree_across_stores() {
    let unqualified = single_store(LOAD_SELF_CALLS, "");
    let qualified = single_store(
        &LOAD_SELF_CALLS
            .replace(".Helper()", "S.Helper()")
            .replace(".Bump(2)", "S.Bump(2)"),
        "",
    );
    let unqualified_program = compile(&unqualified).unwrap();
    let expected = handler_names(&unqualified_program);
    let run = |src: &str| {
        let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
        assert_eq!(handler_names(&program), expected, "both spellings lower to the same handler set");
        let mut session = program.open_session(&[]).unwrap();
        session.dispatch("Go", &[]).unwrap();
        texts(&mut session)
    };
    assert_eq!(run(&unqualified), ["7"]);
    assert_eq!(run(&qualified), ["7"]);

    let two_stores = r#"
store A {
    msg { Load, Helper }
    model { var count int = 0 }
    on {
        .Load -> { .Helper() }
        .Helper -> { .count = 5 }
    }
}
store B {
    msg { Load, Helper }
    model { var other int = 0 }
    on {
        .Load -> { .Helper() }
        .Helper -> { .other = 7 }
    }
}
widget App {
    msg { GoA, GoB }
    on {
        .GoA -> { A.Load() }
        .GoB -> { B.Load() }
    }
    view {
        text .a_store.count {}
        text .b_store.other {}
    }
}
"#;
    let program = compile(two_stores).unwrap_or_else(|e| panic!("compile: {e}"));
    assert_eq!(
        handler_names(&program),
        ["GoA", "GoB", "St_A_Load", "St_A_Helper", "St_B_Load", "St_B_Helper"]
    );
    let mut session = program.open_session(&[]).unwrap();
    let states = |session: &mut ComponentEventSession| -> Vec<(String, i32)> {
        let mut rows: Vec<(String, i32)> = session
            .read_states()
            .unwrap()
            .into_iter()
            .filter_map(|(name, value)| match value {
                ComponentFieldValue::Int(v) => Some((name, v)),
                _ => None,
            })
            .collect();
        rows.sort();
        rows
    };
    session.dispatch("GoA", &[]).unwrap();
    assert_eq!(
        states(&mut session),
        [("st_count".to_string(), 5), ("st_other".to_string(), 0)],
        "A's self-call must not run B's same-named handler"
    );
    session.dispatch("GoB", &[]).unwrap();
    assert_eq!(states(&mut session), [("st_count".to_string(), 5), ("st_other".to_string(), 7)]);
}

/// ④a：未声明的调用名仍是墙③原句——归一只认本 store 声明的消息。
#[test]
fn plan1254_undeclared_calls_keep_the_wall3_refusal() {
    let err = match compile(&single_store("        .Load -> { .Nope() }\n", "")) {
        Ok(_) => panic!("an undeclared callee must be refused"),
        Err(e) => e,
    };
    assert!(err.contains("source.age.component-unsupported") && err.contains(WALL3), "{err}");
}

/// ④b：自递归、互递归按 store 展开的深度限具名拒（不会无限展开）。
#[test]
fn plan1254_recursive_self_calls_are_refused_by_name() {
    for (load, extra) in [
        ("        .Load -> { .Load() }\n", ""),
        (
            "        .Load -> { .Ping() }\n",
            "        .Ping -> { .Pong() }\n        .Pong -> { .Ping() }\n",
        ),
    ] {
        let err = match compile(&single_store(load, extra)) {
            Ok(_) => panic!("a recursive self-call must be refused"),
            Err(e) => e,
        };
        assert!(
            err.contains("source.age.component-unsupported") && err.contains("recursive store calls"),
            "{err}"
        );
    }
}

/// ④c：实参数不符具名拒。
#[test]
fn plan1254_self_call_arity_mismatch_is_refused_by_name() {
    let err = match compile(&single_store("        .Load -> { .Bump() }\n", "")) {
        Ok(_) => panic!("an arity mismatch must be refused"),
        Err(e) => e,
    };
    assert!(
        err.contains("source.age.component-unsupported")
            && err.contains("`store.Bump(…)` passes 0 arg(s)"),
        "{err}"
    );
}

/// ④d：widget 体里不限定地调 store 消息——调用者 handler 缺席，派发被拒，零效果。
#[test]
fn plan1254_widget_level_unqualified_store_call_leaves_the_handler_absent() {
    let src = r#"
store S {
    msg { Load, Helper }
    model { var count int = 0 }
    on {
        .Load -> { .count = 1 }
        .Helper -> { .count = 5 }
    }
}
widget App {
    msg { Go }
    on { .Go -> { .Helper() } }
    view { text .store.count {} }
}
"#;
    let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    assert_eq!(handler_names(&program), ["St_Load", "St_Helper"]);
    let mut session = program.open_session(&[]).unwrap();
    assert!(session.dispatch("Go", &[]).is_err(), "the absent caller refuses");
    assert_eq!(int(&mut session, "st_count"), 0, "zero effect");
}

/// ④e：widget 通道调用、宿主通知调用——handler 缺席，派发被拒，零效果。
#[test]
fn plan1254_host_channel_calls_stay_absent_with_zero_effect() {
    for src in [
        concat!(
            "widget App(on_done: msg) {\n",
            "    msg { Go }\n",
            "    model { var n int = 0 }\n",
            "    on {\n",
            "        .Go -> {\n",
            "            on_done()\n",
            "            .n = 1\n",
            "        }\n",
            "    }\n",
            "    view { text .n {} }\n",
            "}\n",
        ),
        concat!(
            "widget App {\n",
            "    msg { Go }\n",
            "    model { var n int = 0 }\n",
            "    on {\n",
            "        .Go -> {\n",
            "            notify_host()\n",
            "            .n = 1\n",
            "        }\n",
            "    }\n",
            "    view { text .n {} }\n",
            "}\n",
        ),
    ] {
        let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
        assert!(program.handlers().is_empty(), "a handler that calls a host channel stays absent");
        let mut session = program.open_session(&[]).unwrap();
        assert!(session.dispatch("Go", &[]).is_err());
        assert_eq!(int(&mut session, "n"), 0, "zero effect");
    }
}

/// ④f：形参、`let` 局部量、循环变量遮蔽消息名时不改写——`Bump` 是绑定，不是对消息
/// `Bump` 的调用。
#[test]
fn plan1254_bindings_shadowing_a_message_name_are_not_rewritten() {
    // 形参：`Bump` 是 `Run` 的形参，`.count = Bump` 读形参，不调用消息 `Bump`。
    let param = concat!(
        "        .Load -> { .Run(3) }\n",
        "        .Run(Bump) -> { .count = Bump }\n",
    );
    // 局部量：`Bump` 先 let 绑定再读；绑定只在块内有效，块之后的 `.Bump(2)` 仍展开。
    let local = concat!(
        "        .Load -> {\n",
        "            if .items.len() > 0 {\n",
        "                var Bump int = 40\n",
        "                .count = Bump\n",
        "            }\n",
        "            .Bump(2)\n",
        "        }\n",
    );
    // 循环变量：`Bump` 是循环变量，`.count = Bump` 读的是元素（最后一个为 4）。
    let loop_var = concat!(
        "        .Load -> {\n",
        "            for Bump in .items { .count = Bump }\n",
        "        }\n",
    );
    for (body, expected) in [(param, "3"), (local, "42"), (loop_var, "4")] {
        let program = compile(&single_store(body, "")).unwrap_or_else(|e| panic!("compile: {e}"));
        let mut session = program.open_session(&[]).unwrap();
        session.dispatch("Go", &[]).unwrap();
        assert_eq!(texts(&mut session), [expected], "a shadowing binding is not a self-call");
    }
}

/// ④g：`try` 的 catch 块里同样展开；宿主裸调用与 store handler 同名时宿主优先。
#[test]
fn plan1254_self_calls_expand_in_catch_and_host_bare_calls_win() {
    let catch = concat!(
        "        .Load -> {\n",
        "            try { .Helper() } catch { .Bump(2) }\n",
        "        }\n",
    );
    let program = compile(&single_store(catch, "")).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    session.dispatch("Go", &[]).unwrap();
    assert_eq!(texts(&mut session), ["5"], "self-calls inside try and catch both expand");

    // 宿主优先：`console_log` 仍按宿主调用求值（无窗口会话没有宿主 provider，
    // 具名拒并回滚），没有被当成自调用展开——展开的话会成功且置 99。
    let host_src = r#"
store S {
    msg { Load, console_log }
    model { var count int = 0 }
    on {
        .Load -> {
            console_log("x")
            .count = 1
        }
        .console_log -> { .count = 99 }
    }
}
widget App {
    msg { Go }
    on { .Go -> { store.Load() } }
    view { text .store.count {} }
}
"#;
    let program = compile(host_src).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    let err = session.dispatch("Go", &[]).expect_err("the host call is evaluated as a host call");
    assert!(format!("{err:?}").contains("no host provider attached for `auto.widget.console.log.v1`"), "{err}");
    assert_eq!(int(&mut session, "st_count"), 0, "rolled back; the same-named handler was not inlined");
}
