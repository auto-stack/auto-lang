//! PLAN-981（SOURCE 批，IF-981-MODULE）：AGE 包面的 **AV 真实值**回归。
//!
//! 这是 979 V-09④ 要的那条腿的 AV 半边：两文件 AGE 工程 → 同一包前门 →
//! 两实例 2:1 定向事件、各 4 次 `Life.Tick` → 经共享 AV 链观察**逐实例状态与
//! 文本**，并与独立算术 oracle 对齐。
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const HELPER: &str = "pub fn seed() int { return 0 }\n\
pub fn label(n int) str {\n    if n == 6 {\n        return \"six\"\n    }\n    return \"other\"\n}\n";

const MAIN: &str = "use helper.seed\n\
use helper.label\n\
node Counter {\n\
    model { count int = seed() }\n\
    on Inc { count = count + 1 }\n\
    on Life.Tick { count = count + 1 }\n\
    view { text label(count) {} }\n\
}\n";

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

#[test]
fn age_package_forwarded_empty_list_remains_writable_widget_state() {
    use ace_av::age_package::{evaluate_widget_view, ExecLimits, WidgetViewItem};

    let parent = r#"
widget Gallery {
    use { package: official from "../official" }
    msg { Load }
    model {
        var photos = []
        var static_rows = ["static"]
    }
    on {
        .Load -> {
            var next List = []
            next.push({ label: "新照片" })
            .photos = next
        }
    }
    view { PhotoList (rows: .photos) {} }
}
"#;
    let child = r#"
fn title(rows List) Str {
    if rows.len() == 0 { return "empty" }
    return rows[0].label ?? "missing"
}
widget PhotoList (rows: List = []) {
    view { text title(.rows) {} }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("app", parent), PackageModuleInput {
            package: "official".into(),
            ..input("photos", child)
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Load".into() }],
        },
    ).expect("bind the writable model list to the child with an empty default");
    let parent = &compiled.description.components[0];
    assert!(parent.fields.iter().any(|(name, _)| name == "photos"));
    assert!(!parent.fields.iter().any(|(name, _)| name == "static_rows"));
    let child = compiled.first_widget_ref().expect("authored PhotoList site");
    for (instance, expected) in ["empty", "新照片"].into_iter().enumerate() {
        let view = evaluate_widget_view(&compiled, child, instance, &ExecLimits::default())
            .expect("execute the child view with the parent's checked state");
        assert_eq!(view, [WidgetViewItem::Text(expected.into())]);
    }
}

#[test]
fn age_package_nested_if_value_evaluates_only_the_selected_branch() {
    let source = r#"
fn invalid_value() Str {
    let decoded = json.parse("{")
    return decoded.label ?? "unreachable"
}
widget Gallery {
    msg { PreferFirst, Read }
    model {
        var first bool = false
        var second bool = true
        var label Str = ""
    }
    computed {
        choice => if .first { "first" } else if .second { "second" } else { invalid_value() }
    }
    on {
        .PreferFirst -> { .first = true }
        .Read -> {
            var rows List = []
            rows.push({label: .choice})
            .label = rows[0].label ?? "missing"
        }
    }
    view { text .label {} }
}
"#;
    let checked = compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![
                ScenarioOp::Send { instance: 0, msg: "PreferFirst".into() },
                ScenarioOp::Send { instance: 0, msg: "Read".into() },
                ScenarioOp::Send { instance: 1, msg: "Read".into() },
            ],
        },
    ).expect("lower the nested if value through checked control flow");
    let observed = ace_av::age_package::observe_age_package(&checked, 2)
        .expect("the unselected JSON call must not execute");
    assert_eq!(observed.components[0].instance_texts, [vec!["first"], vec!["second"]]);
}

#[test]
fn p122_handler_return_commits_state_and_stops_only_the_current_message() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Demo {
    msg { Run(bool), Step(bool) }
    model { var count int = 0 }
    on {
        .Run(stop bool) -> {
            .count = 0
            .Step(stop)
            .count += 100
        }
        .Step(stop bool) -> {
            var n int = 0
            while n < 3 {
                n += 1
                .count += 1
                if stop {
                    if n == 2 { return }
                }
                .count += 10
            }
            .count += 1000
            return
            .count += 10000
        }
    }
    view { text f"${.count}" {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check handler-local early return");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    for (stop, expected) in [(true, "112"), (false, "1133")] {
        session.dispatch("Run", &[ComponentFieldValue::Bool(stop)], &limits).unwrap();
        assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text(expected.into())]);
    }
}

#[test]
fn p122_handler_return_rejects_a_value_at_its_source_span() {
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = "widget Demo {\nmsg { Go }\nmodel { var count int = 0 }\non { .Go -> { return 7 } }\n}";
    let failure = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect_err("handlers have no result value");
    assert!(failure.iter().any(|d| d.code == "source.age.handler-return-value"
        && d.span.slice(source) == "7"), "{failure:?}");
}

#[test]
fn p122_module_helpers_execute_while_and_else_if_without_a_list() {
    let helper = r#"
pub fn classify(limit int) int {
    var n int = 0
    var score int = 0
    while n < limit {
        if n == 0 {
            score = score + 1
        } else if n == 1 {
            score = score + 10
        } else {
            score = score + 100
        }
        n = n + 1
    }
    return score
}
"#;
    let panel = r#"
use helper.classify
node Panel {
    model { score int = classify(3) }
    view { text f"${score}" {} }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("helper", helper), input("panel", panel)],
        "app::panel", LegacyWidgetAlias::Reject, &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("checked scalar helper with a loop and a branch chain");
    let observed = ace_av::age_package::observe_age_package(&package, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["111"]]);
}

#[test]
fn p122_module_helpers_iterate_lists_and_keep_condition_and_range_loops() {
    let helper = r#"
pub fn total(values List<int>) int {
    var sum int = 0
    for value in values {
        if value == 8 { break }
        for i in 0..value {
            sum = sum + 1
        }
        if sum > 4 { return sum }
    }
    for sum < 2 {
        sum = sum + 1
    }
    return sum
}
"#;
    let panel = r#"
use helper.total
widget Panel {
    model {
        var empty List<int> = []
        var stopped List<int> = [1, 8, 99]
        var reached List<int> = [1, 2, 3, 4]
        var empty_total int = 0
        var stopped_total int = 0
        var reached_total int = 0
    }
    msg { Run }
    on {
        .Run -> {
            .empty_total = total(.empty)
            .stopped_total = total(.stopped)
            .reached_total = total(.reached)
        }
    }
    view { text f"${.empty_total}/${.stopped_total}/${.reached_total}" {} }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("helper", helper), input("panel", panel)],
        "app::panel", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Run".into() }],
        },
    ).expect("checked collection, range, and conditional loops in one helper");
    let observed = ace_av::age_package::observe_age_package(&package, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["2/2/6"]]);
}

#[test]
fn live_age_package_catches_errors_in_dynamic_handlers() {
    use ace_av::age_package::{
        live_session::WidgetProgram, ExecLimits, WidgetViewItem,
    };
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
fn invalid_value() int {
    let values = [1]
    return values[9]
}
widget Gallery {
    msg { Read, Reject }
    model { var label Str = "pending" }
    on {
        .Read -> {
            var rows List = []
            rows.push({label: "first"})
            try {
                .label = f"${invalid_value()}"
            } catch {
                .label = rows[0].label ?? "missing"
            }
        }
        .Reject -> {
            .label = "uncommitted"
            .label = f"${invalid_value()}"
        }
    }
    view { text .label {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check a live AGE handler with dynamic rows and error recovery");
    let program = WidgetProgram::prepare(&compiled, "app::app")
        .expect("link checked widget error control flow");
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Read", &[], &limits).unwrap();
    let expected = vec![WidgetViewItem::Text("first".into())];
    assert_eq!(session.view(&limits).unwrap(), expected);
    let failure = session.dispatch("Reject", &[], &limits).unwrap_err();
    assert!(failure.contains("Trap { kind: ListIndex"), "{failure}");
    assert_eq!(session.view(&limits).unwrap(), expected);
}

#[test]
fn live_age_package_renders_replaced_legacy_model_rows() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
use selection: check
fn names() List<Str> {
    let values List<Str> = json.parse("[\"目录\"]")
    return values
}
widget Viewer {
    msg { Sample, Directory, Select(int) }
    model {
        var rows = [{ id: 0, name: "initial", src: "" }]
        var selected int = -1
    }
    on {
        .Sample -> { .rows = [{ id: 4, name: "sample", src: "" }] }
        .Directory -> {
            let labels = names()
            var next = []
            next.push({ id: 7, name: labels[0], src: "" })
            .rows = next
        }
        .Select(id int) -> {
            if .selected < 0 {
                check(id)
                .selected = id
            }
        }
    }
    view {
        col {
            if .selected < 0 {
                for item in .rows {
                    button item.name { onclick: .Select(item.id) }
                }
            }
        }
    }
}
"#;
    let selection = r#"
pub fn check(id int) Str {
    let accepted = [7]
    return f"${accepted[id - 7]}"
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source), input("selection", selection)],
        "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check the model replacement and the row-scoped label and payload");
    let node = compiled.entry_node().unwrap();
    assert!(node.fields.iter().any(|field| field.name == "rows"));
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let check_row = |label, id| {
        let view = session.view(&limits).unwrap();
        let [WidgetViewItem::Element(row)] = view.as_slice() else {
            panic!("expected the visible thumbnail row: {view:?}");
        };
        let [WidgetViewItem::Element(button)] = row.children.as_slice() else {
            panic!("expected one thumbnail button: {row:?}");
        };
        assert_eq!(button.label.as_deref(), Some(label));
        let [event] = button.events.as_slice() else {
            panic!("expected the thumbnail's click event: {button:?}");
        };
        assert_eq!(event.message, "Select");
        assert_eq!(event.args, [ComponentFieldValue::Int(id)]);
        event.args.clone()
    };
    check_row("initial", 0);
    session.dispatch("Sample", &[], &limits).unwrap();
    check_row("sample", 4);
    session.dispatch("Directory", &[], &limits).unwrap();
    let args = check_row("目录", 7);
    let rejected = session.dispatch("Select", &[ComponentFieldValue::Int(8)], &limits).unwrap_err();
    assert!(rejected.contains("ListIndex"), "{rejected}");
    check_row("目录", 7);
    session.dispatch("Select", &args, &limits).unwrap();
    let view = session.view(&limits).unwrap();
    let [WidgetViewItem::Element(container)] = view.as_slice() else {
        panic!("expected the viewer container: {view:?}");
    };
    assert!(container.children.is_empty());
}

#[test]
fn p122_collection_reads_keep_records_and_return_owned_text() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = include_str!("../fixtures/age_collection_values_122.at");
    let compile = |source| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("checked records, field iteration, and owned text results");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Run", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [
        WidgetViewItem::Text("2".into()),
        WidgetViewItem::Text("目录".into()),
        WidgetViewItem::Text("任务".into()),
    ]);
}

#[test]
fn p122_view_loop_keys_follow_the_records_and_event_arguments_on_reorder() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
type Row { id str }
widget Keyed {
    msg { Swap, Select(str, int) }
    model {
        rows List<Row> = [{ id: "目录" }, { id: "任务" }]
        var selection Str = ""
    }
    on {
        .Swap -> { .rows = [{ id: "任务" }, { id: "目录" }] }
        .Select(id, position) -> { .selection = f"${id}:${position}" }
    }
    view {
        text .selection {}
        for position, row in .rows key: row.id {
            if row.id != "" {
                button (key: "button", onclick: .Select(row.id, position)) { text row.id {} }
            }
        }
    }
}
"#;
    let compile = |source| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("check a view loop key in its item scope");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let inspect = |expected: [&str; 2]| {
        let items = session.view(&limits).unwrap();
        let [WidgetViewItem::Text(_), WidgetViewItem::Element(a), WidgetViewItem::Element(b)] =
            items.as_slice() else { panic!("{items:?}") };
        assert_eq!(a.site, b.site);
        for (index, (row, id)) in [a, b].into_iter().zip(expected).enumerate() {
            assert_eq!(row.identity_key(), Some(id));
            assert_eq!(row.properties, [("key".into(), "button".into())]);
            assert_eq!(row.events[0].args, [
                ComponentFieldValue::Str(id.into()), ComponentFieldValue::Int(index as i32),
            ]);
        }
        b.events[0].args.clone()
    };
    inspect(["目录", "任务"]);
    session.dispatch("Swap", &[], &limits).unwrap();
    let args = inspect(["任务", "目录"]);
    session.dispatch("Select", &args, &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap()[0], WidgetViewItem::Text("目录:1".into()));

    let invalid = source.replace("key: row.id", "key: absent.id");
    let diagnostics = compile(&invalid).err().expect("reject an unbound loop key");
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "source.undefined"), "{diagnostics:?}");
}

#[test]
fn p122_checked_widget_can_record_its_track_without_calling_legacy_hosts() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Settings {
    msg { Init, Exit }
    model { var runtime_track str = "" }
    on {
        .Init -> { .runtime_track = Env.track() }
        .Exit -> { if Env.track() == "vm" { Process.exit(0) } }
    }
    view { if Env.track() == "ace" { text .runtime_track {} } }
}
"#;
    let compile = |source| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("compile the unshadowed legacy track read");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Init", &[], &limits).unwrap();
    session.dispatch("Exit", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("ace".into())]);

    let shadowed = source.replace(".Init -> {", ".Init -> { let Env str = \"local\";");
    assert!(compile(&shadowed).is_err(), "a caller's local Env does not expose the track primitive");
    // PLAN-120（T-14/T-05 裁定）：`Process.exit` 已是受检 `widget.host/1` 目录
    // 里的已声明内建（041 的退出臂直接使用），不再属于“未登记的主动 legacy
    // 宿主调用”。反面控制改用未登记调用，它仍须在编译期具名拒绝。
    let foreign = source.replace(
        "if Env.track() == \"vm\" { Process.exit(0) }",
        "legacy_host_call()",
    );
    assert!(compile(&foreign).is_err(), "an unregistered host call is rejected");
}

#[test]
fn p122_multiline_computed_short_circuits_a_trapping_operand() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Computed {
    msg { Enable, MakeSafe }
    model { var enabled bool = false; var divisor int = 0 }
    computed {
        matches => .enabled &&
            42 / .divisor > 0
    }
    on {
        .Enable -> { .enabled = true }
        .MakeSafe -> { .divisor = 2 }
    }
    view {
        if .matches { text "matched" {} }
        else { text "skipped" {} }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).unwrap();
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("skipped".into())]);
    session.dispatch("Enable", &[], &limits).unwrap();
    let error = session.view(&limits).expect_err("the enabled right operand divides by zero");
    assert!(error.contains("DivByZero"), "{error}");
    session.dispatch("MakeSafe", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("matched".into())]);
}

#[test]
fn p122_input_event_checks_captured_and_host_text_arguments() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Editor {
    msg { Edit(str, str) }
    model {
        var mounts List<str> = ["计划"]
        var result Str = ""
    }
    on { .Edit(mount, value) -> { .result = f"${mount}:${value}" } }
    view {
        text .result {}
        for mount in .mounts key: mount {
            input (value: "", oninput: .Edit(mount, $event)) {}
        }
    }
}
"#;
    let compile = |source: &str| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("check the capture alongside the input placeholder");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let view = session.view(&limits).unwrap();
    let [WidgetViewItem::Text(_), WidgetViewItem::Element(input)] = view.as_slice() else { panic!("{view:?}") };
    let [event] = input.events.as_slice() else { panic!("{input:?}") };
    assert_eq!(event.input_text, Some(1));
    assert_eq!(event.args, [ComponentFieldValue::Str("计划".into()), ComponentFieldValue::Str("".into())]);
    for invalid in [source.replace("Edit(str, str)", "Edit(str, int)"), source.replace("oninput:", "onclick:")] {
        let diagnostics = compile(&invalid).err().expect("reject misplaced input payload");
        assert!(diagnostics.iter().any(|d| d.code == "source.age.input-event-payload"), "{diagnostics:?}");
    }
}

#[test]
fn p121_bound_text_updates_model_before_calling_unit_handler() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Editor {
    msg { Changed, Explicit(str) }
    model {
        var title Str = ""
        var body str = ""
        var result str = ""
    }
    on {
        .Changed -> { .result = f"${.title}:${.body}" }
        .Explicit(value) -> { .result = value }
    }
    view {
        input {
            value: .title
            oninput: .Changed
        }
        textarea {
            value: .body
            oninput: .Changed
        }
        textarea {
            value: .body
            oninput: .Explicit($event)
        }
        text .result {}
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).unwrap();
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let view = session.view(&limits).unwrap();
    for (index, text) in ["标题", "正文\n第二行", "explicit"].into_iter().enumerate() {
        let WidgetViewItem::Element(control) = &view[index] else { panic!("{view:?}") };
        let [event] = control.events.as_slice() else { panic!("{control:?}") };
        assert_eq!(event.input_text, Some(0));
        session.dispatch(&event.message, &[ComponentFieldValue::Str(text.into())], &limits).unwrap();
        let expected = ["标题:", "标题:正文\n第二行", "explicit"][index];
        assert_eq!(session.view(&limits).unwrap()[3], WidgetViewItem::Text(expected.into()));
    }
    session.dispatch("Changed", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap()[3], WidgetViewItem::Text("标题:正文\n第二行".into()));
}

#[test]
fn p122_widget_uuid_is_fresh_owned_text_with_the_standard_layout() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = include_str!("../fixtures/age_widget_uuid_122.at");
    let compile = |source: &str| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("check a widget UUID generator");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let token = || {
        let view = session.view(&limits).unwrap();
        let [WidgetViewItem::Text(value)] = view.as_slice() else { panic!("{view:?}") };
        value.clone()
    };
    session.dispatch("Generate", &[], &limits).unwrap();
    let before = token();
    assert_eq!(before.len(), 36);
    assert_eq!(&before[14..15], "4");
    assert!(matches!(before.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    for (index, byte) in before.bytes().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            assert_eq!(byte, b'-');
        } else {
            assert!(byte.is_ascii_hexdigit());
        }
    }
    assert_eq!(token(), before, "reading a live widget does not generate a new identity");
    session.dispatch("Generate", &[], &limits).unwrap();
    assert_ne!(token(), before);

    let wrong = source.replace("uuid()", "uuid(1)");
    let diagnostics = compile(&wrong).err().expect("reject invalid UUID arity");
    assert!(diagnostics.iter().any(|d| d.code == "source.argument"), "{diagnostics:?}");
}

#[test]
fn p122_legacy_widget_object_list_is_checked_at_the_typed_property_boundary() {
    use ace_av::age_package::{evaluate_package_view, ExecLimits, WidgetViewItem};

    let page = r#"
widget App {
    use { package: cards from "./cards" }
    msg { Load }
    model { var source List = [] }
    on {
        .Load -> {
            var batch List = []
            batch.push({ active: true, id: "目录", keywords: [] })
            batch.push({ id: "任务", keywords: ["关键词"], active: true })
            .source = batch
        }
    }
    view { CardList (records: .source) { text "Provided" {} } }
}
"#;
    let child = PackageModuleInput {
        package: "cards".into(),
        ..input("card_list", r#"
type Row {
    id str
    keywords List<str>
    active bool
}
widget CardList (records: List<Row>) {
    view {
        slot { text "Fallback" {} }
        for row in .records key: row.id {
            if row.active { text f"${row.id}:${row.keywords.len()}" {} }
            else { text f"${row.id}:inactive:${row.keywords.len()}" {} }
        }
    }
}
"#)
    };
    let compile = |source: &str| compile_age_package_with_scenario(
        &[input("app", source), child.clone()], "app::app", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Load".into() }],
        },
    );
    let nominal = format!("type Incoming {{\n    active bool\n    keywords List<str>\n    id str\n}}\n{page}")
        .replace("source List =", "source List<Incoming> =")
        .replace("var batch List = []", "var batch List<Incoming> = []\n            let empty List<str> = []")
        .replace("batch.push({", "batch.push(Incoming {")
        .replace("keywords: []", "keywords: empty.move");
    let limits = ExecLimits::default();
    for source in [page, nominal.as_str()] {
        let compiled = compile(source).expect("bind legacy records at the checked widget input");
        let items = evaluate_package_view(&compiled, 0, &limits).unwrap();
        let [WidgetViewItem::Element(child)] = items.as_slice() else { panic!("{items:?}") };
        let [WidgetViewItem::Element(slot), first, second] = child.children.as_slice() else { panic!("{child:?}") };
        assert!(slot.projected_slot);
        assert_eq!(slot.children, [WidgetViewItem::Text("Provided".into())]);
        assert_eq!(first, &WidgetViewItem::Text("目录:0".into()));
        assert_eq!(second, &WidgetViewItem::Text("任务:1".into()));
    }

    let sparse = page.replace(
        r#"id: "任务", keywords: ["关键词"], active: true"#,
        r#"id: "任务""#,
    );
    let compiled = compile(&sparse).expect("bind sparse rows at the same property boundary");
    let items = evaluate_package_view(&compiled, 0, &limits).unwrap();
    let [WidgetViewItem::Element(child_view)] = items.as_slice() else { panic!("{items:?}") };
    assert_eq!(child_view.children.last(), Some(&WidgetViewItem::Text("任务:inactive:0".into())));

    let literal = page.replace("var source List = []", r#"var source List = [
        { id: "目录", keywords: ["关键"], active: true },
        { id: "任务" }
    ]"#);
    let compiled = compile_age_package_with_scenario(
        &[input("app", &literal), child.clone()], "app::app", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("bind a nested sparse literal at the widget property boundary");
    let items = evaluate_package_view(&compiled, 0, &limits).unwrap();
    let [WidgetViewItem::Element(child_view)] = items.as_slice() else { panic!("{items:?}") };
    assert_eq!(child_view.children[1..], [
        WidgetViewItem::Text("目录:1".into()),
        WidgetViewItem::Text("任务:inactive:0".into()),
    ]);

    for value in ["1", "null"] {
        let wrong = page.replace("active: true", &format!("active: {value}"));
        let compiled = compile(&wrong).expect("input values are checked when the widget is evaluated");
        let error = evaluate_package_view(&compiled, 0, &limits).expect_err("reject a present non-boolean field");
        assert!(error.contains("DynTypeMismatch"), "{error}");
    }
}

#[test]
fn p122_widget_list_value_reads_leave_the_state_available() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
type Row { id str }
fn count(rows List<Row>) int { return rows.len() }
fn collect_rows(rows List<Row>) List<Row> {
    var collected List<Row> = []
    for row in rows { collected.push(Row { id: row.id }) }
    return collected
}
widget Sample {
    msg { Add, Read(bool) }
    model {
        var rows List<Row> = []
        var binding str = ""
        var bindings List<str> = []
        var total int = 0
    }
    on {
        .Add -> {
            .rows.push(Row { id: "目录" })
            .binding = "目录"
            .bindings = [.binding]
        }
        .Read(use_copy) -> {
            let before = count(.rows)
            let selected = if use_copy { collect_rows(.rows) } else { .rows }
            .total = before + count(selected) + count(.rows)
        }
    }
    view { text f"${.total}:${.rows.len()}:${.binding}:${.bindings[0]}" {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("compile handler reads from the same list state");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Add", &[], &limits).unwrap();
    for choice in [false, true] {
        session.dispatch("Read", &[ComponentFieldValue::Bool(choice)], &limits).unwrap();
        assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("3:1:目录:目录".into())]);
    }
}

#[test]
fn p121_checked_navigation_uses_payload_and_commits_only_successful_handlers() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::{WidgetNavigationRequest, WidgetProgram}, ExecLimits};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Demo {
    msg { Open(int), Publish(int), Broken(int) }
    model { var count int = 0 }
    on {
        .Open(id int) -> {
            router.push("/post/" + id.to_string())
        }
        .Publish(id int) -> {
            if id > 0 {
                .count = id
                router.push("/")
                router.back()
            }
        }
        .Broken(divisor int) -> {
            router.push("/uncommitted")
            .count = .count / divisor
        }
    }
    view { text f"${.count}" {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check navigation in the live handlers");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let dispatch = |name, value| session.dispatch(name, &[ComponentFieldValue::Int(value)], &limits);

    dispatch("Open", 17).unwrap();
    assert_eq!(session.take_navigation_requests(), [WidgetNavigationRequest::Push("/post/17".into())]);
    dispatch("Publish", 0).unwrap();
    assert!(session.take_navigation_requests().is_empty());
    dispatch("Publish", 7).unwrap();
    assert_eq!(session.take_navigation_requests(), [
        WidgetNavigationRequest::Push("/".into()),
        WidgetNavigationRequest::Back,
    ]);
    assert!(dispatch("Broken", 0).is_err());
    assert!(session.take_navigation_requests().is_empty());
    assert_eq!(session.scalar_states().unwrap(), [("count".into(), ComponentFieldValue::Int(7))]);
}

#[test]
fn p121_released_or_superseded_routed_store_operations_roll_back() {
    use ace_av::age_package::{
        live_session::{WidgetProgram, WidgetStoreOwner}, ExecLimits, WidgetViewItem,
    };
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
use counter: Tally
widget Page {
    msg { Increment }
    model { var count int = 0 }
    on {
        .Increment -> {
            .count += 1
            store.Bump(.count)
        }
    }
    view { text f"${.store.count}:${.count}:${.store.labels.len()}" {} }
}
"#;
    let counter = r#"
store Tally {
    model {
        var count int = 0
        var labels List = []
    }
    msg { Bump(int) }
    on {
        .Bump(step) -> {
            .count += step
            .labels.push("event")
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source), input("counter", counter)],
        "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).unwrap();
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let owner = WidgetStoreOwner::default();
    let open = |generation| {
        let session = program.link_routed(generation, 0, &owner, "i0").unwrap();
        session.start_routed(&limits, || session.view(&limits)).unwrap();
        session
    };
    let a = open(1);
    let b = open(2);
    let conflict = a.routed_transaction(&limits, || {
        a.dispatch("Increment", &[], &limits)?;
        b.routed_transaction(&limits, || b.dispatch("Increment", &[], &limits))
    }).unwrap_err();
    assert!(conflict.contains("Store changed"), "{conflict}");
    assert_eq!(a.view(&limits).unwrap(), [WidgetViewItem::Text("0:0:0".into())]);
    let synchronized = a.routed_transaction(&limits, || a.view(&limits)).unwrap();
    assert_eq!(synchronized, [WidgetViewItem::Text("1:0:1".into())]);

    let lease = a.store_lease().unwrap();
    let retired = a.routed_transaction(&limits, || {
        a.dispatch("Increment", &[], &limits)?;
        // Revocation can occur on the host while the checked operation is on a worker.
        std::thread::spawn(move || lease.close()).join().unwrap();
        Ok(())
    }).unwrap_err();
    assert!(retired.contains("is released"), "{retired}");
    assert_eq!(a.view(&limits).unwrap(), [WidgetViewItem::Text("1:0:1".into())]);
    assert_eq!(open(3).view(&limits).unwrap(), [WidgetViewItem::Text("1:0:1".into())]);
    owner.close();
    assert!(b.routed_transaction(&limits, || Ok(())).unwrap_err().contains("is released"));
}

#[test]
fn p121_navigation_only_widget_needs_no_authored_model() {
    use ace_av::age_package::{live_session::{WidgetNavigationRequest, WidgetProgram}, ExecLimits};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Demo {
    msg { Back }
    on { .Back -> { router.back() } }
    view { button "Back" { onclick: .Back } }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check a navigation-only widget");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Back", &[], &limits).unwrap();
    assert_eq!(session.take_navigation_requests(), [WidgetNavigationRequest::Back]);
    assert!(session.scalar_states().unwrap().is_empty());
}

#[test]
fn p121_optional_record_member_update_preserves_the_live_model() {
    use ace_av::age_component::ComponentFieldValue;
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let compiled = compile_age_package_widget_runtime(
        &[input("app", include_str!("../fixtures/age_option_record_121.at"))],
        "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check the handlers and view");
    let program = WidgetProgram::prepare(&compiled, "app::app").expect("link the checked AV program");
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let expect_view = |text: &str| {
        let view = session.view(&limits).unwrap();
        let [WidgetViewItem::Element(col)] = view.as_slice() else {
            panic!("expected a column in the view, got {view:?}");
        };
        assert_eq!(col.children, [WidgetViewItem::Text(text.into())]);
    };
    let clap = |id| session.dispatch("Clap", &[ComponentFieldValue::Int(id)], &limits).unwrap();
    clap(7);
    expect_view("empty");
    session.dispatch("Load", &[ComponentFieldValue::Int(7)], &limits).unwrap();
    expect_view("7:2:keep");
    clap(8);
    expect_view("7:2:keep");
    clap(7);
    expect_view("7:42:keep");
    assert_eq!(session.scalar_states().unwrap(), [("seen".into(), ComponentFieldValue::Int(42))]);
    session.dispatch("Split", &[], &limits).unwrap();
    expect_view("7:42:keep");
    assert_eq!(session.scalar_states().unwrap(), [("seen".into(), ComponentFieldValue::Int(3))]);
    session.dispatch("Clear", &[], &limits).unwrap();
    expect_view("empty");
    assert_eq!(program.open(2, &limits).unwrap().scalar_states().unwrap(),
        [("seen".into(), ComponentFieldValue::Int(0))]);
}

#[test]
fn p122_json_rebuild_checks_selected_fields_and_preserves_previous_state_on_error() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let compiled = compile_age_package_widget_runtime(
        &[input("app", include_str!("../fixtures/age_json_rebuild_122.at"))],
        "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check JSON reads as named record initializers");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Read", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text(
        r#"{"id":"目录","keywords":["docs","工作"],"disabled":true}"#.into(),
    )]);
    session.dispatch("Fallback", &[], &limits).unwrap();
    let fallback = [WidgetViewItem::Text(r#"{"id":"","keywords":[],"disabled":false}"#.into())];
    assert_eq!(session.view(&limits).unwrap(), fallback);
    let failure = session.dispatch("Reject", &[], &limits).unwrap_err();
    assert!(failure.contains("DynTypeMismatch"), "{failure}");
    assert_eq!(session.view(&limits).unwrap(), fallback);
}

#[test]
fn p122_json_stringify_serializes_record_elements_and_lists() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let compiled = compile_age_package_widget_runtime(
        &[input("app", include_str!("../fixtures/age_json_records_122.at"))],
        "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check record serialization and preserve the input list");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Run", &[], &limits).unwrap();
    let row = r#"{"id":"中","meta":{"active":true},"keywords":["tag","two"]}"#;
    assert_eq!(session.view(&limits).unwrap(), [
        WidgetViewItem::Text(row.into()),
        WidgetViewItem::Text(format!("[{row}]")),
    ]);
}

#[test]
fn p122_json_has_key_distinguishes_null_from_absence() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Sample {
    msg { Run }
    model { var mask int = 0 }
    on {
        .Run -> {
            let data = json.parse("{\"空\":null,\"ordinary\":false}")
            var key Str = "空"
            if json.has_key(data, key) { .mask = .mask + 1 }
            if json.has_key(data, "ordinary") { .mask = .mask + 2 }
            if json.has_key(data, "missing") { .mask = .mask + 4 }
            if json.has_key(json.parse("[null]"), "0") { .mask = .mask + 8 }
            if json.has_key({own: null}, "own") { .mask = .mask + 16 }
        }
    }
    view { text f"${.mask}" {} }
}
"#;
    let compile = |source| compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    );
    let compiled = compile(source).expect("key presence in checked JSON");
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Run", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("19".into())]);

    let bad = source.replace("json.has_key(data, key)", "json.has_key(data, 1)");
    let errors = compile(&bad).expect_err("a JSON object key must be text");
    assert!(errors.iter().any(|error| error.code == "source.json-argument"), "{errors:?}");
}

#[test]
fn live_age_package_checks_view_revisions_and_materializes_json_numbers() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Viewer {
    msg { Accept, Stale, Reject }
    model {
        var revision int = 1
        var status Str = "Waiting"
        var zoom float = 1.0
        var offset float = 2.0
    }
    on {
        .Accept -> {
            let req = json.parse("{\"baseRevision\":1,\"direction\":\"next\",\"other\":null,\"zoom\":1.25,\"offset\":0}")
            if req.baseRevision == .revision && "next" == req.direction && req.other == null {
                let zoom float = req.zoom
                .zoom = zoom
                .offset = req.offset
                .revision = .revision + 1
                .status = "Accepted"
            }
        }
        .Stale -> {
            let req = json.parse("{\"baseRevision\":1}")
            if .revision != req.baseRevision {
                .status = "Stale"
            }
        }
        .Reject -> {
            let req = json.parse("{\"zoom\":1e40}")
            .zoom = req.zoom
        }
    }
    view { text f"${.status}:${.zoom}:${.offset}" {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).unwrap();
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Accept", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("Accepted:1.25:0".into())]);
    session.dispatch("Stale", &[], &limits).unwrap();
    let stale = [WidgetViewItem::Text("Stale:1.25:0".into())];
    assert_eq!(session.view(&limits).unwrap(), stale);
    let failure = session.dispatch("Reject", &[], &limits).unwrap_err();
    assert!(failure.contains("expected a finite f32 JSON number"), "{failure}");
    assert_eq!(session.view(&limits).unwrap(), stale);
}

#[test]
fn live_age_package_displays_dynamic_row_scalars() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
widget Gallery {
    msg { Read }
    model { var label Str = "" }
    on {
        .Read -> {
            var photos List = []
            photos.push({ sort_key: 20261123 })
            photos.push({ sort_key: "未知" })
            .label = photos[0].sort_key.str() + "/" + photos[1].sort_key.str()
        }
    }
    view { text .label {} }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check text display for dynamic photo row members");
    let program = WidgetProgram::prepare(&compiled, "app::app")
        .expect("link live text display");
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Read", &[], &limits).unwrap();
    assert_eq!(session.view(&limits).unwrap(), [WidgetViewItem::Text("20261123/未知".into())]);
}

#[test]
fn age_package_infers_widget_list_from_an_imported_computed_result() {
    use ace_av::age_package::{evaluate_widget_view, WidgetViewItem};

    let app = r#"
use folders: adapt
widget App {
    use { package: official from "../official" }
    model { var name str = "照片" }
    computed { folders => adapt(.name) }
    view { Tree (nodes: .folders) {} }
}
"#;
    let derive = r#"pub fn adapt(label str) List {
        var nodes List = []
        nodes.push({id: "folder", label: label, children: []})
        return nodes
    }"#;
    let child = r#"
fn label(nodes List, disabled List) Str {
    if disabled.len() > 0 { return "disabled" }
    return nodes[0].label ?? "missing"
}
widget Tree (nodes: List = [], disabled: List = []) {
    computed { caption => label(.nodes, .disabled) }
    view { text .caption {} }
}
"#;
    let checked = compile_age_package_with_scenario(
        &[
            input("app", app),
            input("folders", derive),
            PackageModuleInput { package: "official".into(), ..input("tree", child) },
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("the computed calls supply the list types of the Tree input and empty default");
    let tree = checked.first_widget_ref().expect("authored Tree site");
    let view = evaluate_widget_view(&checked, tree, 0, &Default::default())
        .expect("execute Tree with the computed record list");
    assert_eq!(view, [WidgetViewItem::Text("照片".into())]);
}

#[test]
fn age_package_checks_dynamic_row_ids_as_text_event_arguments() {
    use ace_av::age_package::{evaluate_package_view, WidgetViewItem};
    use ace_av::age_component::ComponentFieldValue;

    let app = r#"widget App {
        use { package: official from "../official" }
        view { Tree {} }
    }"#;
    let tree = r#"fn rows() List {
        var result List = []
        result.push({id: "目录"})
        return result
    }
    widget Tree {
        msg { Pick(str) }
        model { var selected str = "" }
        on { .Pick(id str) -> { .selected = id } }
        view {
            button "Select" { onclick: .Pick(rows()[0].id) }
        }
    }"#;
    let compile = |source| compile_age_package_with_scenario(
        &[input("app", app), PackageModuleInput {
            package: "official".into(),
            ..input("tree", source)
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    );
    let checked = compile(tree).expect("the message declaration supplies the row ID type");
    let malformed = tree.replace("id: \"目录\"", "id: 17");
    let view = evaluate_package_view(&checked, 0, &Default::default())
        .expect("materialize the checked text argument");
    let [WidgetViewItem::Element(tree)] = view.as_slice() else {
        panic!("expected Tree in {view:?}");
    };
    let [WidgetViewItem::Element(button)] = tree.children.as_slice() else {
        panic!("expected a matching row in {tree:?}");
    };
    assert_eq!(button.events[0].args, [ComponentFieldValue::Str("目录".into())]);
    let checked = compile(&malformed).expect("the dynamic record binds before evaluation");
    assert!(evaluate_package_view(&checked, 0, &Default::default()).is_err());
}

#[test]
fn age_package_image_surface_keeps_native_event_payloads_deferred() {
    use ace_av::age_package::{evaluate_package_view, WidgetViewItem};
    use ace_core::source::age_package::ImageSurfaceEventPayload;

    let app = r#"widget App {
        use { package: official from "../official" }
        view { Preview {} }
    }"#;
    // The package loader normalizes the original $event and $0/$1/$2 spellings.
    let preview = r#"widget Preview {
        msg { Wheel(float), Pan(float, float, str), Reset }
        model { pan_phase str = "" }
        on {
            .Wheel(d float) -> { .pan_phase = "wheel" }
            .Pan(dx float, dy float, phase str) -> { .pan_phase = phase }
            .Reset -> { .pan_phase = "" }
        }
        view {
            image_surface (
                onwheel: .Wheel(nevent.deltaY),
                onpan: .Pan(n0, n1, n2),
                ondblclick: .Reset
            ) {}
        }
    }"#;
    let compile = |source| compile_age_package_with_scenario(
        &[input("app", app), PackageModuleInput {
            package: "official".into(),
            ..input("preview", source)
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    );
    let checked = compile(preview).expect("check both native payload shapes");
    let view = evaluate_package_view(&checked, 0, &Default::default())
        .expect("the AV view materializes without native input");
    let [WidgetViewItem::Element(preview_site)] = view.as_slice() else {
        panic!("expected the Preview site in {view:?}");
    };
    let [WidgetViewItem::Element(surface)] = preview_site.children.as_slice() else {
        panic!("expected the image surface in {preview_site:?}");
    };
    assert_eq!(
        surface.events.iter().map(|event| (event.message.as_str(), event.image_surface_payload))
            .collect::<Vec<_>>(),
        [
            ("Wheel", Some(ImageSurfaceEventPayload::Wheel)),
            ("Pan", Some(ImageSurfaceEventPayload::Pan)),
            ("Reset", None),
        ],
    );
    assert!(surface.events.iter().all(|event| event.args.is_empty()));

    let mismatched = preview.replace("Wheel(float)", "Wheel(int)").replace(".Wheel(d float)", ".Wheel(d int)");
    let errors = compile(&mismatched).expect_err("image wheel input requires a float");
    assert!(errors.iter().any(|err| err.code == "source.age.image-surface-payload"), "{errors:?}");
}

#[test]
fn age_package_handlers_read_current_computed_members() {
    let source = r#"
widget App {
    msg {
        Enable
        Attempt
    }
    model {
        var error str = "invalid view"
        var count int = 0
        var notice Str = ""
    }
    computed {
        can_move => .error == ""
        message => if .can_move { "ready" } else { "invalid" }
    }
    on {
        .Enable -> { .error = "" }
        .Attempt -> {
            var snapshots List = []
            snapshots.push({allowed: .can_move})
            if .can_move && (snapshots[0].allowed ?? false) { .count = .count + 1 }
            .notice = if .can_move { json.stringify({message: .message}) } else { "" }
        }
    }
    view { text .count {} text .notice {} }
}
"#;
    let checked = compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![
                ScenarioOp::Send { instance: 1, msg: "Attempt".into() },
                ScenarioOp::Send { instance: 1, msg: "Enable".into() },
                ScenarioOp::Send { instance: 0, msg: "Attempt".into() },
                ScenarioOp::Send { instance: 1, msg: "Attempt".into() },
            ],
        },
    ).expect("bind a computed predicate in the authored handler");
    let observed = ace_av::age_package::observe_age_package(&checked, 2)
        .expect("execute both instances with their current state");
    assert_eq!(observed.components[0].instance_texts, [vec!["0", ""], vec!["1", r#"{"message":"ready"}"#]]);
}

#[test]
fn age_package_empty_list_preserves_private_handler_state() {
    let source = r#"
widget Gallery {
    msg {
        Restore
        Count
    }
    model {
        var favorites = []
        var total int = 0
    }
    on {
        .Restore -> {
            var saved List = []
            saved.push({ id: "sunrise" })
            .favorites = saved
        }
        .Count -> {
            var i int = 0
            for i < .favorites.len() {
                i = i + 1
            }
            .total = i
        }
    }
    view { text .total {} }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![
                ScenarioOp::Send { instance: 1, msg: "Restore".into() },
                ScenarioOp::Send { instance: 0, msg: "Count".into() },
                ScenarioOp::Send { instance: 1, msg: "Count".into() },
            ],
        },
    ).expect("bind the private collection in both handlers");
    assert!(
        compiled.description.components[0].fields.iter().any(|(field, _)| field == "favorites"),
        "the replacement and read make the list a live model field"
    );
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("read the restored collection in a later event");
    assert_eq!(observed.components[0].instance_texts, [vec!["0"], vec!["1"]]);
}

#[test]
fn age_package_collection_path_keeps_checked_json_and_http_imports() {
    use ace_av_core::abc::{decode_abc, encode_abc};
    use ace_av_core::contract::SHARED_COLLECTION_ARGS_CAPABILITY;
    use ace_av_core::{http_client, json_value};

    let source = r#"
fn request(url str) Str {
    return Http.get(url)
}
fn saved_label() Str {
    var rows List = []
    rows.push(json.parse("{\"label\":\"album\"}"))
    return rows[0].label ?? "missing"
}
widget App {
    computed { label => saved_label() }
    view { text .label {} }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("the collection path binds both AGE host namespaces");
    let entry = &compiled.description.components[0].texts[0].def_id;
    let mut mir = ace_lowering::lower_checked_age_package(&compiled.checked, entry, 0x981)
        .expect("lower the package with its HTTP and JSON contracts");
    let wire = encode_abc(&mir).expect("encode the checked host imports");
    let decoded = decode_abc(&wire.to_flat()).expect("decode the checked host imports");
    let imports = &decoded.module.host_imports;
    assert_eq!(imports.len(), 2);
    assert!(imports.iter().any(|import| http_client::is_http_symbol(&import.symbol)));
    assert!(imports.iter().any(|import| json_value::is_json_symbol(&import.symbol)));

    mir.capabilities.retain(|cap| cap != SHARED_COLLECTION_ARGS_CAPABILITY);
    let error = encode_abc(&mir)
        .err().expect("ordinary dynamic modules cannot carry these host imports");
    assert!(format!("{error:?}").contains("abc.encode.host-section"), "{error:?}");

    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("JSON executes through the checked package observation entry");
    assert_eq!(observed.components[0].instance_texts, [vec!["album"]]);
}

#[test]
fn live_age_package_resumes_http_on_a_scoped_worker() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
    use ace_av::component_event_sessions::{HttpFailure, HttpProvider};
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};
    use std::time::Duration;

    let source = r#"
widget Gallery {
    msg { Load }
    model {
        var label Str = "waiting"
        var rows List<int> = [7]
    }
    on {
        .Load -> {
            try {
                .label = "uncommitted"
                let row = Http.get_json("/api/photos/scan")
                .label = row.label ?? "missing"
                .rows = [9]
            } catch {
                .label = "scan failed"
                .rows = []
            }
        }
    }
    view {
        text .label {}
        text .rows.len().str() {}
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[input("app", source)], "app::app", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check an HTTP event with a dynamic JSON reply");
    let program = WidgetProgram::prepare(&compiled, "app::app").expect("verify the event");
    assert!(program.uses_http());
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let text = |label: &str, count: &str| {
        [WidgetViewItem::Text(label.into()), WidgetViewItem::Text(count.into())]
    };
    let error = session.dispatch("Load", &[], &limits).unwrap_err();
    assert!(error.contains("no http provider installed"), "{error}");
    assert_eq!(session.view(&limits).unwrap(), text("waiting", "1"));

    #[derive(Default)]
    struct Provider {
        starts: usize,
        polls: usize,
        cancel_on_poll: Option<Arc<AtomicBool>>,
        failure: Option<HttpFailure>,
    }
    impl HttpProvider for Provider {
        fn http_start(&mut self, verb: &str, url: &str, body: Option<&str>) -> u64 {
            assert_eq!((verb, url, body), ("auto.http.get-json.v1", "/api/photos/scan", None));
            self.starts += 1;
            self.polls = 0;
            self.starts as u64
        }
        fn http_poll(&mut self, job: u64) -> Option<Result<String, HttpFailure>> {
            assert_eq!(job, self.starts as u64);
            self.polls += 1;
            if let Some(cancel) = &self.cancel_on_poll {
                cancel.store(true, Ordering::Relaxed);
                return None;
            }
            (self.polls > 2).then(|| match self.failure.take() {
                Some(failure) => Err(failure),
                None => Ok(r#"{"label":"相册"}"#.into()),
            })
        }
    }
    let provider = Arc::new(Mutex::new(Provider::default()));
    provider.lock().unwrap().failure = Some(HttpFailure::Request("HTTP 503".into()));
    let cancel = Arc::new(AtomicBool::new(false));
    session.with_http_worker(
        provider.clone(), cancel, Duration::from_secs(1),
        || session.dispatch("Load", &[], &limits),
    ).unwrap();
    assert_eq!(session.view(&limits).unwrap(), text("scan failed", "0"));
    assert_eq!(provider.lock().unwrap().starts, 1);
    assert_eq!(provider.lock().unwrap().polls, 3);

    let cancel = Arc::new(AtomicBool::new(false));
    session.with_http_worker(
        provider.clone(), cancel, Duration::from_secs(1),
        || session.dispatch("Load", &[], &limits),
    ).unwrap();
    assert_eq!(session.view(&limits).unwrap(), text("相册", "1"));

    provider.lock().unwrap().failure = Some(HttpFailure::Rejected("request rejected".into()));
    let cancel = Arc::new(AtomicBool::new(false));
    let error = session.with_http_worker(
        provider.clone(), cancel, Duration::from_secs(1),
        || session.dispatch("Load", &[], &limits),
    ).unwrap_err();
    assert!(error.contains("http.client: request rejected"), "{error}");
    assert_eq!(session.view(&limits).unwrap(), text("相册", "1"));

    let cancel = Arc::new(AtomicBool::new(false));
    provider.lock().unwrap().cancel_on_poll = Some(cancel.clone());
    let error = session.with_http_worker(
        provider.clone(), cancel, Duration::from_secs(1),
        || session.dispatch("Load", &[], &limits),
    ).unwrap_err();
    assert!(error.contains("Cancelled"), "{error}");
    assert_eq!(provider.lock().unwrap().starts, 4);
    assert_eq!(session.view(&limits).unwrap(), text("相册", "1"));
    assert!(session.dispatch("Load", &[], &limits).unwrap_err().contains("no http provider installed"));
    assert_eq!(provider.lock().unwrap().starts, 4);
}

#[test]
fn age_package_bare_list_preserves_dynamic_records_through_av() {
    let source = r#"
fn build_rows() List {
    var rows List = []
    rows.push({ id: "folder", label: "计划", selected: true })
    return rows
}
fn label_at(rows List) Str {
    let row = rows[0]
    return row.label ?? "missing"
}
widget App {
    computed { label => label_at(build_rows()) }
    view { text .label {} }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).expect("the checked package admits the legacy signatures");
    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("the package's dynamic collection is admitted and evaluated");
    assert_eq!(observed.components[0].instance_texts, [vec!["计划"]]);

    let entry = &compiled.description.components[0].texts[0].def_id;
    let mut mir = ace_lowering::lower_checked_age_package(&compiled.checked, entry, 0x981)
        .expect("lower the checked AGE package");
    mir.capabilities.retain(|cap| cap != ace_av_core::contract::SHARED_COLLECTION_ARGS_CAPABILITY);
    let error = ace_av_core::mir_verify::verify_mir(&mir)
        .err().expect("plain dynamic profile still rejects the added collection surface");
    assert!(format!("{error:?}").contains("mir.type.list-elem"), "{error:?}");
}

#[test]
fn p107_legacy_chart_memo_preserves_view_and_disjoint_list_transfers() {
    use ace_av::age_package::{evaluate_widget_view, WidgetViewItem};

    let page = r#"widget Gallery {
        use { package: official from "../components" }
        view { Plot {} }
    }"#;
    let plot = r#"type PointLabel { c Str }
    widget Plot {
        msg { Init }
        model {
            left List<int> = []
            right List<int> = []
            choice int = 1
        }
        on {
            .Init -> {
                var key int = .choice
                var points List<int> = [13, 21]
                var shade str = "blue"
                var local0 List<PointLabel> = []
                var local1 List<PointLabel> = []
                if key == 0 {
                    .left = points
                    local0.push({ c: shade })
                }
                if key == 1 {
                    .right = points
                    local1.push({ c: shade })
                }
            }
        }
        view {
            memo (deps: [".left", ".right"]) {
                text f"${.left.len()}/${.right.len()}" {}
            }
        }
    }"#;
    let compile = |plot: &str| {
        compile_age_package_with_scenario(
            &[
                input("gallery", page),
                PackageModuleInput { package: "official".into(), ..input("plot", plot) },
            ],
            "app::gallery",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario {
                instances: 1,
                ops: vec![ScenarioOp::ForNode {
                    node: 1,
                    op: Box::new(ScenarioOp::Send { instance: 0, msg: "Init".into() }),
                }],
            },
        )
    };
    let observe = |source: &str| {
        let package = compile(source).expect("checked chart package");
        let binding = &package.widget_refs[&("app::gallery".into(), "Gallery".into())][0];
        evaluate_widget_view(&package, binding, 0, &Default::default())
    };
    assert_eq!(observe(plot).unwrap(), [WidgetViewItem::Text("0/2".into())]);
    assert_eq!(
        observe(&plot.replace("choice int = 1", "choice int = 0")).unwrap(),
        [WidgetViewItem::Text("2/0".into())],
    );
    // Actually execute both branches. Each model write snapshots the list at
    // that point, including when the source changes between publications.
    let overlap = plot
        .replace("choice int = 1", "choice int = 0")
        .replace("if key == 1", "if key == 0");
    assert_eq!(observe(&overlap).unwrap(), [WidgetViewItem::Text("2/2".into())]);
    let mutated = overlap.replace(".left = points", ".left = points\n                    points.push(34)");
    assert_eq!(observe(&mutated).unwrap(), [WidgetViewItem::Text("2/3".into())]);

    // Routing the same values through two ordinary locals must still reject
    // the second transfer. Keep the observable writes to both model fields.
    let moved = overlap
        .replace(".left = points", "var first List<int> = []\n                    first = points\n                    .left = first")
        .replace(".right = points", "var second List<int> = []\n                    second = points\n                    .right = second");
    let error = observe(&moved).expect_err("overlapping local transfers still require distinct ownership");
    assert!(error.contains("mir.use-after-move"), "{error}");

    let bad_hint = plot.replace("memo (deps:", "memo (unknown:");
    let errors = compile(&bad_hint).expect_err("memo accepts only the deps hint");
    assert!(errors.iter().any(|diag| diag.code == "source.age.widget-view-unsupported"), "{errors:?}");
}

#[test]
fn p107_checked_widget_views_carry_active_timers_and_copy_list_inputs() {
    use ace_av::age_package::{evaluate_package_entry_view, evaluate_widget_view, WidgetTimer, WidgetViewItem};

    let page = r#"widget Gallery {
        use { package: official from "../components" }
        msg { Play, Pause }
        model {
            interval int = 400
            running str = "false"
            count int = 0
        }
        on {
            .Play -> { .running = "true" }
            .Pause -> { .running = "false" }
            .Tick -> { .count = .count + 1 }
        }
        view { Plot {} }
    }"#;
    let plot = r#"widget Plot (labels: List<str> = ["Desktop", "Mobile"]) {
        msg { Init, Fade }
        model {
            seen str = ""
            active bool = true
        }
        timer { Fade (every_ms: 33, when: .active) }
        on {
            .Init -> {
                var first = .labels
                first.push("Tablet")
                var second = .labels
                .seen = f"${first.len()}/${second.len()}/${.labels.len()}"
            }
            .Fade -> { .active = false }
        }
        view { text .seen {} }
    }"#;
    let node_event = |node, msg: &str| ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Send { instance: 0, msg: msg.into() }),
    };
    let compile = |ops| compile_age_package_with_scenario(
        &[
            input("gallery", page),
            PackageModuleInput { package: "official".into(), ..input("plot", plot) },
        ],
        "app::gallery",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops },
    ).expect("checked timers and repeated list prop reads");
    let verify = |package: &_, live: bool| {
        let root = evaluate_package_entry_view(package, 0, &Default::default()).unwrap();
        let tick = WidgetViewItem::Timer(WidgetTimer { message: "Tick".into(), every_ms: 400 });
        assert_eq!(root.contains(&tick), live);
        let binding = &package.widget_refs[&("app::gallery".into(), "Gallery".into())][0];
        let child = evaluate_widget_view(package, binding, 0, &Default::default()).unwrap();
        let fade = WidgetViewItem::Timer(WidgetTimer { message: "Fade".into(), every_ms: 33 });
        assert_eq!(child.contains(&fade), live);
        assert_eq!(child[0], WidgetViewItem::Text("3/2/2".into()));
    };
    verify(&compile(vec![node_event(0, "Play"), node_event(1, "Init")]), true);
    verify(&compile(vec![
        node_event(0, "Play"),
        node_event(0, "Pause"),
        node_event(1, "Init"),
        node_event(1, "Fade"),
    ]), false);
}

#[test]
fn p107_widget_calls_keep_their_typed_arguments_and_instance() {
    use ace_core::atom_text::Span;
    use ace_core::source::age_component::InitialValue;

    let source = r#"widget Viewer {
        msg { Next(str), ApplyView(str) }
        model {
            applied str = ""
            requested str = ""
        }
        on {
            .Next(path str) -> {
                if true {
                    .ApplyView(path)
                    .requested = path
                }
            }
            .ApplyView(path str) -> { .applied = f"image:${path}" }
        }
        view { text f"${.applied}/${.requested}" {} }
    }"#;
    let compile = |source: &str| compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::send_args_from_values(
                1, "Next", &[InitialValue::Str("图像".into())], Span { start: 0, end: 0 },
            )],
        },
    );
    let compiled = compile(source).expect("checked nested widget transition");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [
        vec!["/"], vec!["image:图像/图像"],
    ]);
    for (modified, code) in [
        (source.replace(".ApplyView(path)", ".ApplyView(4)"), "source.type-mismatch"),
        (source.replace(".ApplyView(path)", ".Missing(path)"), "source.age.handler-message"),
        (source.replace(".applied = f\"image:${path}\"", ".ApplyView(path)"), "source.age.handler-cycle"),
    ] {
        let errors = compile(&modified).expect_err("invalid nested widget transition");
        assert!(errors.iter().any(|diagnostic| diagnostic.code == code), "{errors:?}");
    }
}

#[test]
fn p107_chart_sites_check_their_own_record_and_replay_independent_state() {
    use ace_av::age_package::{evaluate_package_view, WidgetViewItem};
    let page = r#"widget Gallery {
        use { package: official from "../components" }
        model {
            basic = [{ month: "Jan", value: 2 }]
            multi = [{ month: "Jan", desktop: 7, mobile: 9 }]
        }
        view {
            Plot (data: .basic, key: "value") {}
            Plot (data: .multi, key: "desktop") {}
        }
    }"#;
    let plot = r#"widget Plot (data: List, key: str = "value") {
        msg { Init, Increment }
        model { total int = 0 }
        on {
            .Init -> {
                for row in .data {
                    .total = .total + row[.key]
                }
            }
            .Increment -> { .total = .total + 1 }
        }
        view { text f"${.total}" {} }
    }"#;
    let event = |node, message: &str| ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Send { instance: 0, msg: message.into() }),
    };
    let compile = |page: &str, ops| compile_age_package_with_scenario(
        &[
            input("gallery", page),
            PackageModuleInput { package: "official".into(), ..input("plot", plot) },
        ],
        "app::gallery",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops },
    );
    let package = compile(page, vec![event(1, "Init"), event(2, "Init"), event(2, "Increment")])
        .expect("each Plot receives its authored list type");
    let tree = evaluate_package_view(&package, 0, &Default::default()).unwrap();
    let [WidgetViewItem::Element(first), WidgetViewItem::Element(second)] = tree.as_slice() else {
        panic!("{tree:?}");
    };
    assert_eq!(first.children, [WidgetViewItem::Text("2".into())]);
    assert_eq!(second.children, [WidgetViewItem::Text("8".into())]);
    let invalid = page.replace("key: \"desktop\"", "key: \"value\"");
    let errors = compile(&invalid, vec![]).expect_err("the second list has no value field");
    assert!(errors.iter().any(|diag| diag.code == "source.undefined"), "{errors:?}");
}

#[test]
fn p107_sparse_widget_rows_keep_optional_text_and_missing_numeric_keys() {
    use ace_av::age_package::{evaluate_package_view, WidgetViewItem};
    let page = r#"widget Gallery {
        use { package: official from "../components" }
        model {
            rows = [
                { id: "first", label: "yes" },
                { id: "second" }
            ]
        }
        view {
            Diagram (rows: .rows) {}
        }
    }"#;
    let diagram = r#"widget Diagram (rows: List) {
        msg { Init }
        model {
            title str = ""
            copies List = []
        }
        on {
            .Init -> {
                var marks List = []
                var copies List = []
                for row in .rows {
                    marks.push(row["mark"])
                    copies.push({ id: row["id"] })
                }
                .copies = copies
                var row = .rows[1]
                var saved = .copies[1]
                var mark = marks[1]
                if mark != "none" && mark == 0 {
                    var id = saved.id + 4
                    var label = row["label"]
                    .title = f"${id}:${label}:${mark}"
                }
            }
        }
        view { text .title {} }
    }"#;
    let compile = |page: &str| compile_age_package_with_scenario(
        &[
            input("gallery", page),
            PackageModuleInput { package: "official".into(), ..input("diagram", diagram) },
        ],
        "app::gallery",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::ForNode {
                node: 1,
                op: Box::new(ScenarioOp::Send { instance: 0, msg: "Init".into() }),
            }],
        },
    );
    let package = compile(page).expect("a sparse anonymous widget input");
    let tree = evaluate_package_view(&package, 0, &Default::default()).unwrap();
    let [WidgetViewItem::Element(diagram)] = tree.as_slice() else {
        panic!("{tree:?}");
    };
    assert_eq!(diagram.children, [WidgetViewItem::Text("second4::0".into())]);
    let dense = page.replace("{ id: \"second\" }", "{ id: \"second\", label: \"no\" }");
    let errors = compile(&dense).expect_err("an unknown key on a closed record is rejected");
    assert!(errors.iter().any(|diagnostic| diagnostic.code == "source.undefined"), "{errors:?}");
}

#[test]
fn p107_legacy_chart_coordinates_widen_integer_offsets_to_float() {
    let source = r#"
widget ChartGeometry {
    msg { Extend }
    model { var x float = 0.0 }
    on {
        .Extend -> {
            var ordinal int = 3
            var offset float = ordinal
            .x = offset + ordinal * 1.5
            if 2 < .x { .x = .x - 1 }
        }
    }
    view { text f"x=${.x}" {} }
}
"#;
    let check = |source| compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Extend".into() }],
        },
    );
    let package = check(source).expect("legacy layout coordinates use checked widening");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["x=0"], vec!["x=6.5"]]);

    let strict = source.replace("widget ChartGeometry", "node ChartGeometry");
    let errors = check(&strict).expect_err("ordinary nodes retain exact numeric operand types");
    assert!(errors.iter().any(|error| error.code == "source.type-mismatch"), "{errors:?}");
    let helper = format!("fn outside(n int) float {{ return n * 1.5 }}\n{source}");
    let errors = check(&helper).expect_err("ordinary module functions retain exact numeric operands");
    assert!(errors.iter().any(|error| error.code == "source.type-mismatch"), "{errors:?}");
}

#[test]
fn p107_legacy_chart_pointer_indices_truncate_and_saturate() {
    let source = r#"
widget ChartIndex {
    msg { Update }
    model { var indices str = "" }
    on {
        .Update -> {
            var observed int = (3.75).to_int()
            var lower int = (-3.75).to_int()
            var overflow int = (2147483648.0).to_int()
            var underflow int = (-4294967296.0).to_int()
            var limit int = (2147483520.0).to_int()
            var zero float = 0.0
            var notANumber float = zero % zero
            var fallback int = notANumber.to_int()
            .indices = f"${observed}/${lower}/${overflow}/${underflow}/${limit}/${fallback}"
        }
    }
    view { text .indices {} }
}
"#;
    let check = |source| {
        compile_age_package_with_scenario(
            &[input("main", source)],
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario {
                instances: 1,
                ops: vec![ScenarioOp::Send { instance: 0, msg: "Update".into() }],
            },
        )
    };
    let package = check(source).expect("legacy coordinate conversion uses checked numeric casts");
    let result = ace_av::age_package::observe_age_package(&package, 1).unwrap();
    assert_eq!(
        result.components[0].instance_texts,
        [vec!["3/-3/2147483647/-2147483648/2147483520/0"]]
    );
    let strict = source.replace("widget ChartIndex", "node ChartIndex");
    let errors = check(&strict).expect_err("ordinary nodes do not have the compatibility conversion");
    assert!(errors.iter().any(|error| error.code == "source.undefined"), "{errors:?}");
}

#[test]
fn p107_legacy_chart_label_reads_snapshot_the_list_text() {
    let source = r#"
widget ChartLabels {
    msg { Refresh }
    model {
        var labels List<str> = ["before", "after"]
        var saved List = []
        var shown str = "none"
    }
    on {
        .Refresh -> {
            var selected List = []
            var label = .labels[0]
            var first str = label
            label = .labels[1]
            selected.push(label)
            selected.push(f"x=${label}")
            .saved = selected
            .shown = f"${.saved[0]}/${.saved[1]}/${first}/${.labels[0]}"
        }
    }
    view { text .shown {} }
}
"#;
    let check = |source| {
        compile_age_package_with_scenario(
            &[input("main", source)],
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario {
                instances: 2,
                ops: vec![ScenarioOp::Send {
                    instance: 1,
                    msg: "Refresh".into(),
                }],
            },
        )
    };
    let package = check(source).expect("a legacy chart copies the selected label");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(
        observed.components[0].instance_texts,
        [vec!["none"], vec!["after/x=after/before/before"]]
    );
    let strict = source
        .replace("widget ChartLabels", "node ChartLabels")
        .replace("var saved List = []", "var saved List<str> = []")
        .replace("var selected List = []", "var selected List<str> = []");
    let strict_pkg =
        check(&strict).expect("ordinary nodes snapshot text elements cleanly (PLAN-1182)");
    let strict_observed = ace_av::age_package::observe_age_package(&strict_pkg, 2).unwrap();
    assert_eq!(
        strict_observed.components[0].instance_texts,
        [vec!["none"], vec!["after/x=after/before/before"]]
    );
    let non_text_view = r#"
node Groups {
    msg { Touch }
    model { var groups List<List<int>> = [[1]] }
    on { .Touch -> { var g = .groups[0] } }
    view { text "ok" {} }
}
"#;
    let errors = compile_age_package_with_scenario(
        &[input("main", non_text_view)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send {
                instance: 0,
                msg: "Touch".into(),
            }],
        },
    )
    .expect_err("ordinary nodes do not materialize non-text element views");
    assert!(errors.iter().any(|error| error.code == "source.view-escape"), "{errors:?}");
}

#[test]
fn p107_chart_float_interpolation_keeps_the_f32_decimal() {
    let source = r#"
widget ChartGeometry {
    msg { Reset }
    model { var x float = 1.2 }
    on { .Reset -> { .x = -0.0 } }
    view { text f"x=${.x}" {} }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Reset".into() }],
        },
    )
    .expect("AGE interpolates its checked float coordinates");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["x=1.2"], vec!["x=-0"]]);
}

#[test]
fn p107_graph_stack_pop_discards_the_top_and_accepts_an_empty_stack() {
    let source = r#"
widget GraphWalk {
    msg { Walk }
    model { var result int = 0 }
    on {
        .Walk -> {
            var stack List = []
            stack.pop()
            stack.push(7)
            stack.push(9)
            var take bool = true
            if take { stack.pop() }
            .result = stack[0] + stack.len()
            stack.pop()
            stack.pop()
            .result += stack.len()
        }
    }
    view { text f"${.result}" {} }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Walk".into() }],
        },
    )
    .expect("a layout can discard the last item of a checked list");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["0"], vec!["8"]]);
}

#[test]
fn p107_annotated_media_handlers_use_the_declared_payload_slots() {
    use ace_core::{
        atom_text::Span,
        source::ast::{Expr, ExprKind},
    };

    let source = r#"
widget ImagePanel {
    msg { ApplyView(str, int) }
    model {
        label str = ""
        zoom int = 1
    }
    on {
        .ApplyView(value str, level i32) -> {
            .label = value
            .zoom = level
        }
    }
    view { text f"${.label}/${.zoom}" {} }
}
"#;
    let span = Span { start: 0, end: 0 };
    let check = |source| compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::SendArgs {
                instance: 1,
                msg: "ApplyView".into(),
                args: vec![
                    Expr { span, kind: ExprKind::StrLit("图像".into()) },
                    Expr { span, kind: ExprKind::IntLit(2) },
                ],
            }],
        },
    );
    let package = check(source).expect("the annotations agree with the declared payload");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["/1"], vec!["图像/2"]]);

    let mismatched = source.replace("level i32", "level bool");
    let errors = check(&mismatched).expect_err("an annotation cannot replace the payload type");
    assert_eq!(errors[0].code, "source.age.handler-parameter-type");
    assert_eq!(errors[0].span.slice(&mismatched), "bool");
}

#[test]
fn p107_graph_edges_keep_the_to_field_in_model_rows() {
    let source = r#"
widget Diagram {
    msg { Count }
    model {
        var count int = 0
        edges = [
            { from: "intro", to: "body" },
            { from: "body", to: "end" }
        ]
    }
    on {
        .Count -> {
            for edge in .edges {
                if edge["to"] == "end" { .count += 1 }
            }
        }
    }
    view { text f"${.count}" {} }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Count".into() }],
        },
    )
    .expect("`to` is a named graph edge key");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["0"], vec!["1"]]);
}

#[test]
fn p107_chart_empty_model_list_uses_the_handler_record_shape() {
    let source = r#"
widget Chart {
    msg { Build }
    model { bands List = [] }
    on {
        .Build -> {
            var rows List = []
            let ordinal = 2
            rows.push({ i: ordinal, s: f"point ${ordinal}" })
            .bands = rows
        }
    }
    view {
        text f"${.bands.len()}" {}
        for band in .bands {
            row (key: band["i"], value: band["s"].len()) {}
        }
    }
}
"#;
    let check = |source| compile_age_package_with_scenario(
        &[input("main", source)], "app::main", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Build".into() }],
        },
    );
    let package = check(source).expect("the builder determines the record element type");
    assert!(package.description.components[0].fields[0].1.starts_with("List<__age_p_hidden_record_"));
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["0"], vec!["1"]]);
    let mixed = source.replace(".bands = rows", "rows.push({ i: true, s: \"different\" })\n            .bands = rows");
    if let Ok(mixed_pkg) = check(&mixed) {
        assert!(
            !mixed_pkg.description.components[0].fields[0]
                .1
                .starts_with("List<__age_p_hidden_record_"),
            "inconsistent append shapes must not synthesize a typed hidden record: {:?}",
            mixed_pkg.description.components[0].fields[0]
        );
    }
    let bad_key = source.replace("band[\"i\"]", "band[\"missing\"]");
    let diagnostics = check(&bad_key).expect_err("unknown record keys must fail");
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "source.undefined"
            && diagnostic.span.slice(&bad_key) == "\"missing\""
    }), "{diagnostics:?}");
}

#[test]
fn p107_gallery_legacy_assignment_supplies_the_message_payload_type() {
    use ace_core::{atom_text::Span, source::ast::{Expr, ExprKind}};

    let source = r#"widget Gallery {
    model {
        accent_color str = "indigo"
        dark_mode bool = true
    }
    on { .SetAccent(name) -> { accent_color = name } }
    view { text f"${.accent_color}" {} }
}
"#;
    let compile = |source, ops| compile_age_package_with_scenario(
        &[input("main", source)], "app::main", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario { instances: 2, ops },
    );
    let package = compile(source, vec![ScenarioOp::SendArgs {
        instance: 1,
        msg: "SetAccent".into(),
        args: vec![Expr { span: Span { start: 0, end: 0 }, kind: ExprKind::StrLit("ocean".into()) }],
    }]).expect("the direct assignment determines the string payload");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["indigo"], vec!["ocean"]]);

    let ambiguous = source.replace("accent_color = name }", "accent_color = name\n        dark_mode = name }");
    // PLAN-113（共享写面）：冲突模型字段无法钉载荷类型时，按组件面同律回退
    // 注解/缺省 `str` 合成（026 回调面真语料同款；消息名/槽数与形参一致）。
    // 合成后体本身类型不自洽（str 载荷赋 bool 字段）由共享 verify 具名拒——
    // 与组件面同入口同诊断（不再是旧 R65-3 的 msg-unknown）。
    let errors = compile(&ambiguous, Vec::new()).expect_err("a str payload cannot feed a bool field");
    assert!(
        errors.iter().any(|d| d.code == "source.type-mismatch"),
        "{errors:?}"
    );
}

#[test]
fn p107_chart_numeric_builders_infer_list_types_in_the_handler() {
    let source = r#"widget Chart {
    msg { Build }
    model {
        steps List = []
        var rendered int = 0
    }
    on {
        .Build -> {
            var heights List = []
            heights.push(1.0)
            heights.push(3.0)
            var deltas List = []
            deltas.push(heights[1] - heights[0])
            if deltas[0] == 2.0 { .rendered = 1 }
            .steps = deltas
        }
    }
    view { text f"${.rendered}/${.steps.len()}" {} }
}
"#;
    let compile = |source| compile_age_package_with_scenario(
        &[input("main", source)], "app::main", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "Build".into() }],
        },
    );
    let package = compile(source).expect("numeric append and index sites agree on their type");
    let actual = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(actual.components[0].instance_texts, [vec!["0/0"], vec!["1/1"]]);

    // PLAN-120（T-14/T-05 裁定）：无元素注解的 `List` 是动态列表（元素为
    // `Dyn`），异构 append 不再被源面拒绝；**有**元素注解的列表仍须拒绝
    // 不同元素。反面控制用 `List<float>` 保留这条规则。
    let incompatible = source
        .replace("var heights List = []", "var heights List<float> = []")
        .replace("heights.push(3.0)", "heights.push(true)");
    assert!(compile(&incompatible).is_err(), "a typed list rejects a bool append");
}

#[test]
fn p107_chart_legacy_pointer_exit_only_updates_the_addressed_instance() {
    let source = r#"
widget Chart {
    msg { Reset }
    model { var opacity int = 100 }
    on {
        .Reset -> { .opacity = 100 }
        .HoverOut -> { .opacity = 40 }
    }
    view {
        mouse-area (onmouseleave: .HoverOut) {}
        text f"${.opacity}" {}
    }
}
"#;
    let package = compile_age_package_with_scenario(
        &[input("main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::Send { instance: 1, msg: "HoverOut".into() }],
        },
    )
    .expect("legacy pointer exit has a checked unit message");
    let state = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(state.components[0].instance_states, [vec![100], vec![40]]);
    assert_eq!(state.components[0].instance_texts, [vec!["100"], vec!["40"]]);
}

#[test]
fn p107_chart_tick_updates_checked_mutable_locals() {
    let source = r#"
widget Chart {
    msg { Tick }
    model {
        var tickN int = 0
        var first bool = true
        var value int = 0
    }
    view { text "chart" {} }
    on {
        .Tick -> {
            .tickN = .tickN + 1
            var nd = 150 + (.tickN * 37) % 120
            var first = true
            if first {
                first = false
                var nd = 999
                nd = 997
            }
            if .first && !first {
                .value = nd
            }
        }
    }
}
"#;
    let compiled = |source: &str, ops: Vec<ScenarioOp>| {
        compile_age_package_with_scenario(
            &[input("main", source)], "app::main", LegacyWidgetAlias::Accept, &caps(),
            &ComponentScenario { instances: 2, ops },
        )
    };
    let tick = |instance| ScenarioOp::Send { instance, msg: "Tick".into() };
    let package = compiled(source, vec![tick(0), tick(1), tick(0)])
        .expect("the chart arithmetic and nested local writes verify");
    let assigned: Vec<_> = package.description.components[0].handler_assigns[0].1
        .iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(assigned, ["tickN", "value"]);
    let state = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(state.components[0].instance_states, [vec![2, 224], vec![1, 187]]);

    let immutable = source.replace("var first = true", "let first = true");
    let errors = compiled(&immutable, vec![]).expect_err("writing a let must fail without dispatch");
    assert!(errors.iter().any(|d| d.code.contains("immutable")), "{errors:?}");
}

#[test]
fn p107_handler_for_copies_borrowed_rows_and_preserves_each_seed() {
    let source = r#"
widget Chart {
    msg { Reset }
    model {
        interval int = 400
        seed = [
            { label: "Jan", value: 186 },
            { label: "Feb", value: 305 }
        ]
        monthly = [
            { value: 186, label: "Jan" },
            { value: 305, label: "Feb" }
        ]
    }
    view { text f"${.seed.len()} seed / ${.monthly.len()} current" {} }
    on {
        .Tick -> {
            var out = []
            var first = true
            for row in .monthly {
                if first {
                    first = false
                } else {
                    out.push(row)
                }
            }
            .monthly = out
        }
        .Reset -> {
            var out = []
            for row in .seed {
                out.push(row)
            }
            out.push({ label: "Next", value: 237 })
            .monthly = out
        }
    }
}
"#;
    let compile = |source, ops| {
        compile_age_package_with_scenario(
            &[input("main", source)],
            "app::main",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario { instances: 2, ops },
        )
    };
    let event = |instance, msg: &str| ScenarioOp::Send { instance, msg: msg.into() };
    let package = compile(source, vec![event(0, "Tick"), event(1, "Tick"), event(1, "Reset")])
        .unwrap_or_else(|ds| panic!("checked handler loops: {ds:?}"));
    let description = &package.description.components[0];
    assert_eq!(description.fields[1].1, description.fields[2].1);
    assert!(description.members.iter().any(|row| row.role == "timer"
        && row.name == "Tick" && row.num == Some(400)));
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [
        vec!["2 seed / 1 current"], vec!["2 seed / 3 current"],
    ]);

    let invalid = source.replace("out.push(row)", ".monthly.push(row)");
    let failure = compile(&invalid, Vec::new()).expect_err("cannot extend the list being iterated");
    assert!(failure.iter().any(|d| d.code == "source.iterate-mutate"), "{failure:?}");

    let invalid = source.replace("value: 237", "value: false");
    let failure = compile(&invalid, Vec::new()).expect_err("the append must match the record fields");
    assert!(failure.iter().any(|d| d.code == "source.type-mismatch"
        && d.span.slice(&invalid) == "value: false"), "{failure:?}");

    let invalid = source.replace("interval int = 400", "interval int = 0");
    let failure = compile(&invalid, Vec::new()).expect_err("implicit Tick needs a positive interval");
    assert!(failure.iter().any(|d| d.code == "source.age.msg-unknown"), "{failure:?}");
}

#[test]
fn p107_chart_handler_while_checks_timer_guard_and_indexed_updates() {
    let source = r#"widget Chart {
    msg { Sample }
    model {
        values List<int> = [7, 11, 13]
        active bool = true
        total int = 0
    }
    timer {
        Sample (every_ms: 33, when: .active)
    }
    view { text f"${.total}" {} }
    on {
        .Sample -> {
            var ms List<int> = []
            for d in .values { ms.push(d) }
            var mi = 1
            while mi < ms.len() {
                ms[mi] = ms[mi] + ms[mi - 1]
                mi = mi + 1
            }
            .total = ms[2]
        }
    }
}
"#;
    let compile = |source: &str, ops| compile_age_package_with_scenario(
        &[input("main", source)], "app::main", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario { instances: 2, ops },
    );
    let package = compile(source, vec![ScenarioOp::Send { instance: 1, msg: "Sample".into() }])
        .unwrap_or_else(|ds| panic!("checked chart loop: {ds:?}"));
    let timer = &package.description.components[0].members[0];
    assert_eq!((timer.name.as_str(), timer.num), ("Sample", Some(33)));
    assert_eq!(timer.value.as_ref().unwrap().span.slice(source), ".active");
    let observed = ace_av::age_package::observe_age_package(&package, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["0"], vec!["31"]]);

    for invalid in [source.replace("when: .active", "when: .total"),
        source.replace("ms[mi] + ms[mi - 1]", "true")] {
        let errors = compile(&invalid, Vec::new()).expect_err("invalid guard or indexed assignment");
        assert!(errors.iter().any(|diag| diag.code == "source.type-mismatch"), "{errors:?}");
    }
}

#[test]
fn p107_package_chart_math_uses_the_checked_stdlib() {
    let src = r#"
node Chart {
    view { text geometry() {} }
}
fn geometry() str {
    let s float = math.sin(4.71238898)
    let c float = math.cos(3.14159265)
    let a float = math.atan2(-1.0, -1.0)
    let b float = math.atan2(0.0, -1.0)
    let radius float = math.sqrt(3.0 * 3.0 + 4.0 * 4.0)
    if s > -0.999998 || c > -0.999998 { return "arc" }
    if a < -2.356197 || a > -2.356192 { return "quadrant" }
    if b < 3.141590 || b > 3.141595 { return "axis" }
    if radius < 4.999998 || radius > 5.000002 { return "radius" }
    return "geometry"
}
"#;
    let scenario = ComponentScenario { instances: 1, ops: vec![] };
    let compiled = compile_age_package_with_scenario(
        &[input("main", src)], "app::main", LegacyWidgetAlias::Reject, &caps(), &scenario,
    )
    .expect("the chart math namespace is bound through the AGE package");
    assert!(compiled.description.modules.iter().any(|module| module.key == "std::age_math"));
    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("the AV chart geometry executes");
    assert_eq!(observed.components[0].instance_texts, vec![vec!["geometry"]]);

    let shadowed = r#"
node Chart {
    view { text geometry() {} }
}
fn geometry() str {
    if math.sin(0.0) == 7.0 { return "local math" }
    return "wrong math"
}
"#;
    let local_math = "pub fn sin(x float) float { return 7.0 }";
    let compiled = compile_age_package_with_scenario(
        &[input("main", shadowed), input("math", local_math)],
        "app::main", LegacyWidgetAlias::Reject, &caps(), &scenario,
    ).expect("a local math module takes precedence");
    assert!(!compiled.description.modules.iter().any(|module| module.key == "std::age_math"));
    let observed = ace_av::age_package::observe_age_package(&compiled, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, vec![vec!["local math"]]);
}

#[test]
fn p107_age_package_float_helper_tail_executes_for_each_instance() {
    let main = r#"
use geometry.scale
use geometry.label

node Chart {
    msg { Move(float) }
    model { extent f32 = 0.0 }
    view { text label(.extent) {} }
    on { .Move(x) -> { .extent = scale(x) } }
}
"#;
    let geometry = r#"
pub fn scale(x float) float {
    let factor float = 0.5
    x * factor
}

pub fn label(x f32) str {
    if x > 5.0 {
        return "wide"
    }
    "narrow"
}
"#;
    use ace_core::source::age_component::InitialValue;
    let start = main.find("Move(float)").expect("message declaration");
    let span = ace_core::atom_text::Span { start, end: start + "Move(float)".len() };
    let scenario = ComponentScenario {
        instances: 2,
        ops: [11.0, 9.5]
            .into_iter()
            .enumerate()
            .map(|(instance, extent)| {
                ScenarioOp::send_args_from_values(instance, "Move", &[InitialValue::Float(extent)], span)
            })
            .collect(),
    };
    let compiled = compile_age_package_with_scenario(
        &[input("main", main), input("geometry", geometry)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(),
        &scenario,
    )
    .expect("the package verifies the imported float helper and both tail results");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("the shared AV chain observes both instances");
    assert_eq!(
        observed.components[0].instance_texts,
        vec![vec!["wide"], vec!["narrow"]]
    );
}

/// 两实例 2:1 事件 + 各 4 次 Tick：
///   实例 0：2 次 Inc + 4 次 Tick = 6  → 文本 "six"
///   实例 1：1 次 Inc + 4 次 Tick = 5  → 文本 "other"
fn mixed_scenario() -> ComponentScenario {
    let mut ops = Vec::new();
    // 定向事件按 2:1 交错投递（顺序本身也必须不影响各实例自己的计数）。
    ops.push(ScenarioOp::Send {
        instance: 0,
        msg: "Inc".into(),
    });
    ops.push(ScenarioOp::Send {
        instance: 1,
        msg: "Inc".into(),
    });
    ops.push(ScenarioOp::Send {
        instance: 0,
        msg: "Inc".into(),
    });
    for _ in 0..4 {
        ops.push(ScenarioOp::Tick { instance: 0 });
        ops.push(ScenarioOp::Tick { instance: 1 });
    }
    ComponentScenario { instances: 2, ops }
}

#[test]
fn p114_tree_ids_toggle_with_the_checked_helper_loop() {
    use ace_core::source::age_component::InitialValue;

    let helper = r#"pub fn toggle_id(list List<str>, id str) List<str> {
    var out List<str> = []
    var found bool = false
    var i int = 0
    while i < list.len() {
        if list[i] == id {
            found = true
        } else {
            out.push(list[i])
        }
        i = i + 1
    }
    if !found {
        out.push(id)
    }
    return out
}
"#;
    let page = r#"use ids.toggle_id
widget TreePage {
    msg { Toggle(str) }
    model {
        expanded List = ["docs", "src", "docs"]
        selected str = ""
    }
    on {
        .Toggle(id) -> {
            .expanded = toggle_id(.expanded, id)
            .selected = .expanded.get(.expanded.len() - 1).clone()
        }
    }
    view {
        text f"${.expanded.len()}:${.selected}" {}
    }
}
"#;
    let anchor = ace_core::atom_text::Span { start: 0, end: page.len() };
    let scenario = ComponentScenario {
        instances: 2,
        ops: ["docs", "docs/计划"]
            .into_iter()
            .enumerate()
            .map(|(instance, id)| ScenarioOp::send_args_from_values(
                instance, "Toggle", &[InitialValue::Str(id.into())], anchor,
            ))
            .collect(),
    };
    let compiled = compile_age_package_with_scenario(
        &[input("ids", helper), input("tree", page)],
        "app::tree",
        LegacyWidgetAlias::Accept,
        &caps(),
        &scenario,
    ).expect("check the authored traversal and cross-module helper call");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("execute the checked toggle");
    assert_eq!(observed.components[0].instance_texts, [vec!["1:src"], vec!["4:docs/计划"]]);
    use ace_av::age_component::ComponentFieldValue::Str;
    assert_eq!(observed.components[0].instance_scalar_states, [
        vec![("selected".into(), Str("src".into()))],
        vec![("selected".into(), Str("docs/计划".into()))],
    ]);
}

#[test]
fn p114_directory_listing_payload_updates_only_the_addressed_instance() {
    use ace_core::atom_text::Span;
    use ace_core::source::ast::{Expr, ExprKind, Ident, NamedCtorField, TypeAnn, TypeRef};

    let page = r#"type DirEntry {
    name str
    path str
    is_dir bool
    size int
    mtime int
}
type DirListing {
    ok bool
    path str
    entries List<DirEntry>
}
widget Browser {
    msg { DirectoryListed(DirListing), ApplyListing(DirListing) }
    model {
        var current_path str = "home"
        var first_name str = "old.txt"
        var entry_count int = 1
    }
    on {
        .DirectoryListed(listing DirListing) -> { .ApplyListing(listing.move) }
        .ApplyListing(listing DirListing) -> {
            if listing.ok {
                .current_path = listing.path
                .entry_count = listing.entries.len()
                .first_name = ""
                if .entry_count > 0 {
                    .first_name = listing.entries[0].name
                }
            }
        }
    }
    view { text f"${.current_path}:${.first_name}:${.entry_count}" {} }
}
"#;
    let span = Span { start: 0, end: 0 };
    let value = |kind| Expr { kind, span };
    let string = |text: &str| value(ExprKind::StrLit(text.to_owned()));
    let name = |text: &str| Ident { name: text.into(), span };
    let record = |ty, entries: Vec<(&str, Expr)>| value(ExprKind::CtorNamed {
        ty: name(ty),
        args: Vec::new(),
        fields: entries.into_iter().map(|(field, value)| NamedCtorField {
            name: name(field), value, span,
        }).collect(),
    });
    let entry = record("DirEntry", vec![
        ("name", string("计划.txt")), ("path", string("docs/计划.txt")),
        ("is_dir", value(ExprKind::BoolLit(false))), ("size", value(ExprKind::IntLit(17))),
        ("mtime", value(ExprKind::IntLit(1700000000))),
    ]);
    let listing = |ok, path, entries: Vec<Expr>| {
        let entries = if entries.is_empty() {
            value(ExprKind::MethodCall {
                recv: Box::new(value(ExprKind::GenericType {
                    name: name("List"),
                    args: vec![TypeAnn { kind: TypeRef::Record(name("DirEntry")), span }],
                })),
                name: name("new"),
                args: Vec::new(),
                instance: None,
            })
        } else {
            value(ExprKind::ArrayLit(entries))
        };
        record("DirListing", vec![
            ("ok", value(ExprKind::BoolLit(ok))), ("path", string(path)), ("entries", entries),
        ])
    };
    let result = |instance, payload| ScenarioOp::SendArgs {
        instance, msg: "DirectoryListed".into(), args: vec![payload],
    };
    let modules = [input("app", page)];
    let compile = |ops| compile_age_package_with_scenario(
        &modules, "app::app", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario { instances: 2, ops },
    );
    let compiled = compile(vec![
        result(0, listing(true, "docs", vec![entry])),
        result(0, listing(false, "outside", vec![])),
    ]).expect("check the typed directory reply and run it through the scenario");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["docs:计划.txt:1"], vec!["home:old.txt:1"]]);
    let errors = compile(vec![result(0, string("outside"))]).err().unwrap();
    assert!(errors.iter().any(|error| error.code == "source.type-mismatch"), "{errors:?}");

    let aliasing = page.replace(".ApplyListing(listing.move)", ".ApplyListing(listing)");
    let errors = compile_age_package_with_scenario(
        &[input("app", &aliasing)], "app::app", LegacyWidgetAlias::Accept, &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).err().unwrap();
    assert!(errors.iter().any(|error| error.code == "source.age.handler-record-transfer"), "{errors:?}");
}

#[test]
fn p114_package_model_carries_typed_node_rows_to_the_helper_and_event_scope() {
    use ace_core::source::age_component::InitialValue;

    let helpers = r#"pub type TreeNode {
    id str
    parent int
}
pub fn count_children(nodes List<TreeNode>, parent int) int {
    var i int = 0
    var count int = 0
    while i < nodes.len() {
        if nodes[i].parent == parent { count = count + 1 }
        i = i + 1
    }
    return count
}
"#;
    let page = r#"use nodes: TreeNode, count_children
widget TreePage {
    msg { Select(str) }
    model {
        rows List<TreeNode> = [
            TreeNode { id: "docs", parent: -1 },
            TreeNode { id: "docs/计划", parent: 0 },
            TreeNode { id: "docs/archive", parent: 0 },
        ]
        selected str = ""
    }
    on {
        .Select(id) -> { .selected = id }
    }
    computed {
        visible => .rows
        total => count_children(.visible, 0)
        choice => .selected
    }
    view {
        text f"children: ${.total}; selected: ${.choice}" {}
        for row in .visible {
            button "Select" { onclick: .Select(row.id) }
        }
    }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("nodes", helpers), input("tree", page)],
        "app::tree",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 2,
            ops: vec![ScenarioOp::send_args_from_values(
                1,
                "Select",
                &[InitialValue::Str("docs/计划".into())],
                ace_core::atom_text::Span { start: 0, end: page.len() },
            )],
        },
    ).expect("typed row model, imported helper and projected row payload all check");
    let component = &compiled.description.components[0];
    assert_eq!(component.view_events[0].2.slice(page), "onclick: .Select(row.id)");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("AV reads the typed node rows through the helper");
    assert_eq!(observed.components[0].instance_texts, [
        vec!["children: 2; selected: "],
        vec!["children: 2; selected: docs/计划"],
    ]);
}

#[test]
fn p114_widget_properties_check_and_evaluate_the_parent_and_default_values() {
    use ace_av_core::contract::Value;
    use ace_core::source::age_component::InitialValue;
    use ace_core::source::age_package::AgeWidgetProperty;

    let helper = r#"pub type TreeNode {
    id str
    children List<TreeNode>
}
"#;
    let widget = r#"use nodes: TreeNode
widget FileTree (nodes: List<TreeNode>, expanded: List<str> = ["docs"], on_toggle: msg) {
    msg { Init, Pick(str, int, bool) }
    model { opened List<str> = [] }
    on { .Init -> { .opened = .expanded } }
    computed {
        open => .opened
        summary => f"${.nodes[0].id}:${.open.len()}"
    }
    view {
        for position, node in .nodes {
            if position == 0 {
                text "First" {}
            }
            row (key: node.id, onclick: .Pick(node.id, position, position == 0)) {
                text node.id {}
            }
        }
    }
}
"#;
    let page = r#"use components.nodes: TreeNode
widget Gallery {
    use { package: official from "../components" }
    msg { Toggle(str) }
    model {
        nodes List<TreeNode> = [{ id: "docs/计划", children: [] }, { id: "src/项目", children: [] }]
        expanded List<str> = ["ordinary"]
    }
    on { .Toggle(id) -> { .expanded = [id.clone()] } }
    view {
        FileTree (nodes: .nodes, on_toggle: .Toggle) {}
        FileTree (nodes: .nodes, expanded: ["src", "docs/计划"], on_toggle: .Toggle) {}
        FileTree (nodes: .nodes, expanded: .expanded, on_toggle: .Toggle) {}
        for position, row in .nodes {
            if row.id != "" {
                row (key: row.id) {
                    text row.id {}
                    TreeIcon (name: row.id, position: position) {}
                }
            }
        }
    }
}
"#;
    let compile = |source: &str| {
        let official = |id: &str, src: &str| PackageModuleInput {
            package: "official".into(),
            ..input(id, src)
        };
        compile_age_package_with_scenario(
            &[
                input("gallery", source), official("nodes", helper), official("tree", widget),
                official("icon", r#"widget TreeIcon (name: str, position: int) { view { text f"${.name}:${.position}" {} } }"#),
            ],
            "app::gallery",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario {
                instances: 2,
                ops: vec![
                    ScenarioOp::ForNode {
                        node: 0,
                        op: Box::new(ScenarioOp::send_args_from_values(
                            1, "Toggle", &[InitialValue::Str("changed/计划".into())],
                            ace_core::atom_text::Span { start: 0, end: 3 },
                        )),
                    },
                    ScenarioOp::ForNode {
                        node: 1,
                        op: Box::new(ScenarioOp::Send { instance: 0, msg: "Init".into() }),
                    },
                    ScenarioOp::ForNode {
                        node: 1,
                        op: Box::new(ScenarioOp::Send { instance: 1, msg: "Init".into() }),
                    },
                ],
            },
        )
    };
    let compiled = compile(page).unwrap_or_else(|ds| panic!("typed child arguments: {ds:?}"));
    let bindings = &compiled.widget_refs[&("app::gallery".into(), "Gallery".into())];
    assert_eq!(bindings.len(), 4);
    let run = |binding: &AgeWidgetProperty, instance| {
        let value = ace_av::age_package::evaluate_widget_property(&compiled, binding, instance).unwrap();
        let Value::List(value) = value else {
            panic!("{value:?}");
        };
        let items = value.rc.borrow().elems.clone();
        items
    };
    let text = |item: &Value| {
        let Value::Str(value) = item else { panic!("{item:?}") };
        String::from_utf8(value.bytes().to_vec()).unwrap()
    };
    let nodes = run(&bindings[0].properties[0], 0);
    let [Value::Record(root), Value::Record(second)] = nodes.as_slice() else { panic!("{nodes:?}") };
    assert_eq!(text(&root.fields[0]), "docs/计划");
    assert_eq!(text(&second.fields[0]), "src/项目");
    assert_eq!(run(&bindings[0].properties[1], 1).iter().map(text).collect::<Vec<_>>(), ["docs"]);
    assert_eq!(run(&bindings[1].properties[1], 0).iter().map(text).collect::<Vec<_>>(), ["src", "docs/计划"]);
    assert_eq!(run(&bindings[2].properties[1], 0).iter().map(text).collect::<Vec<_>>(), ["ordinary"]);
    assert_eq!(run(&bindings[2].properties[1], 1).iter().map(text).collect::<Vec<_>>(), ["changed/计划"]);
    let computed = |site: usize, instance: usize, name: &str| {
        ace_av::age_package::evaluate_widget_computed(
            &compiled, &bindings[site], instance, name, &Default::default(),
        ).unwrap()
    };
    assert_eq!(text(&computed(0, 0, "summary")), "docs/计划:1");
    assert_eq!(text(&computed(1, 0, "summary")), "docs/计划:2");
    let Value::List(first) = computed(2, 0, "open") else { panic!("expected a list") };
    let Value::List(second) = computed(2, 1, "open") else { panic!("expected a list") };
    assert_eq!(text(&first.rc.borrow().elems[0]), "ordinary");
    assert_eq!(text(&second.rc.borrow().elems[0]), "changed/计划");
    let view = ace_av::age_package::evaluate_widget_view(&compiled, &bindings[0], 0, &Default::default())
        .unwrap();
    use ace_av::age_package::WidgetViewItem;
    use ace_av::age_component::ComponentFieldValue;
    let [WidgetViewItem::Text(first), WidgetViewItem::Element(row_a), WidgetViewItem::Element(row_b)] =
        view.as_slice() else { panic!("{view:?}") };
    assert_eq!(first, "First");
    assert_eq!(row_a.site, row_b.site);
    for (row, id, index, first) in [(row_a, "docs/计划", 0, true), (row_b, "src/项目", 1, false)] {
        assert_eq!(row.properties, [("key".into(), id.into())]);
        assert_eq!(row.children, [WidgetViewItem::Text(id.into())]);
        assert_eq!(row.events[0].message, "Pick");
        assert_eq!(row.events[0].args, [
            ComponentFieldValue::Str(id.into()),
            ComponentFieldValue::Int(index),
            ComponentFieldValue::Bool(first),
        ]);
    }
    let complete = ace_av::age_package::evaluate_package_view(&compiled, 0, &Default::default()).unwrap();
    let mut icons = Vec::new();
    for row in &complete {
        if let WidgetViewItem::Element(row) = row {
            icons.extend(row.children.iter().filter_map(|item| {
                let WidgetViewItem::Element(icon) = item else { return None };
                (icon.tag == "TreeIcon").then(|| icon.children.as_slice())
            }));
        }
    }
    assert_eq!(icons, [
        [WidgetViewItem::Text("docs/计划:0".into())].as_slice(),
        [WidgetViewItem::Text("src/项目:1".into())].as_slice(),
    ]);
    assert!(matches!(&bindings[0].properties[2],
        AgeWidgetProperty::Message { name, target, payload }
            if name == "on_toggle" && target == "Toggle" && payload == &["str"]));
    assert!(matches!(&bindings[3].properties[0],
        AgeWidgetProperty::ScopedValue { name, span, .. } if name == "name"
            && span.slice(page) == "row.id"));
    assert!(matches!(&bindings[3].properties[1],
        AgeWidgetProperty::ScopedValue { name, span, .. } if name == "position"
            && span.slice(page) == "position"));

    for (wrong, code) in [
        (page.replace("nodes: .nodes", "nodes: [\"docs\"]"), "source.type-mismatch"),
        (page.replace("nodes: .nodes, ", ""), "source.age.widget-prop-required"),
        (page.replace("nodes: .nodes,", "nodes: .nodes, nodes: .nodes,"), "source.age.widget-prop-duplicate"),
        (page.replace("on_toggle: .Toggle", "on_toggle: \"Toggle\""), "source.age.widget-prop-message"),
        (page.replace("position: position", "position: row.id"), "source.type-mismatch"),
        (page.replace("key: row.id", "key: absent.id"), "source.undefined"),
        (page.replace("if row.id != \"\"", "if (position)"), "source.type-mismatch"),
    ] {
        let errors = compile(&wrong).err()
            .unwrap_or_else(|| panic!("invalid widget binding was accepted, expected {code}"));
        assert!(errors.iter().any(|d| d.code == code), "expected {code}: {errors:?}");
    }
}

#[test]
fn p114_package_walks_shared_child_lists_and_uses_checked_text_predicates() {
    let helpers = r#"pub type TreeNode {
    id str
    children List<TreeNode>
}
fn has_name(nodes List<TreeNode>, id str) bool {
    return nodes[0].id == id
}
pub fn label(nodes List<TreeNode>) Str {
    let kids = nodes[0].children
    if has_name(kids, "目录/计划.rs") && has_name(nodes, "目录") && kids.len() == 1 {
        let name = kids[0].id.clone()
        if name.ends_with(".rs") && name.contains("计划") && !name.contains("draft") {
            return name
        }
    }
    return "unexpected"
}
"#;
    let page = r#"use nodes: TreeNode, label
widget TreePage {
    model {
        nodes List<TreeNode> = [{ id: "目录", children: [
            { id: "目录/计划.rs", children: [] },
        ] }]
    }
    view { text label(.nodes) {} }
}
"#;
    let compiled = compile_age_package_with_scenario(
        &[input("nodes", helpers), input("tree", page)],
        "app::tree",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: Vec::new() },
    ).unwrap_or_else(|ds| panic!("shared checked tree: {ds:?}"));
    let observed = ace_av::age_package::observe_age_package(&compiled, 1).unwrap();
    assert_eq!(observed.components[0].instance_texts, [vec!["目录/计划.rs"]]);
}

#[test]
fn p114_package_model_checks_recursive_record_literal_and_observes_children() {
    let helpers = r#"pub type TreeNode {
    id str
    children List<TreeNode>
}
pub fn sample(nodes List<TreeNode>) Str {
    var root = nodes.remove(0)
    var child = root.children.remove(0)
    return child.children.get(0).id.clone()
}
"#;
    let page = r#"use nodes: TreeNode, sample
widget TreePage {
    model {
        rows List<TreeNode> = [
            { id: "docs", children: [
                { id: "guide", children: [
                    { id: "docs/计划", children: [] },
                ] },
            ] },
        ]
    }
    computed { first => sample(.rows) }
    view { text .first {} }
}
"#;
    let compile = |page| {
        compile_age_package_with_scenario(
            &[input("nodes", helpers), input("tree", page)],
            "app::tree",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario { instances: 2, ops: Vec::new() },
        )
    };
    let compiled = compile(page).unwrap_or_else(|ds| panic!("nested checked model: {ds:?}"));
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("AV executes the recursively typed model");
    assert_eq!(observed.components[0].instance_texts, [
        vec!["docs/计划"],
        vec!["docs/计划"],
    ]);

    let invalid = page.replace("id: \"docs/计划\"", "id: 42");
    let errors = compile(&invalid).err().expect("invalid record field is refused");
    assert!(errors.iter().any(|d| d.code == "source.type-mismatch"
        && d.span.slice(&invalid) == "id: 42"), "{errors:?}");
}

#[test]
fn p114_tree_expanded_lists_replace_and_clear_in_separate_av_instances() {
    let source = r#"widget TreePage {
    msg { Expand, Collapse }
    model {
        expanded List = ["docs", "src"]
        selected str = "docs"
    }
    on {
        .Expand -> {
            .expanded = ["docs", "docs/计划", "src"]
            .selected = .expanded.get(1).clone()
        }
        .Collapse -> {
            .expanded = []
            .selected = ""
        }
    }
    view {
        text f"expanded: ${.expanded.len()} · selected: ${.selected}" {}
    }
}
"#;
    let compile = |ops| {
        compile_age_package_with_scenario(
            &[input("tree", source)],
            "app::tree",
            LegacyWidgetAlias::Accept,
            &caps(),
            &ComponentScenario { instances: 2, ops },
        ).expect("check the package list model")
    };
    let initial = compile(Vec::new());
    let initial = ace_av::age_package::observe_age_package(&initial, 2)
        .expect("observe both initial lists");
    assert_eq!(initial.components[0].instance_texts,
        [vec!["expanded: 2 · selected: docs"], vec!["expanded: 2 · selected: docs"]]);
    let changed = compile(vec![
        ScenarioOp::Send { instance: 0, msg: "Collapse".into() },
        ScenarioOp::Send { instance: 1, msg: "Expand".into() },
    ]);
    let changed = ace_av::age_package::observe_age_package(&changed, 2)
        .expect("observe both changed lists");
    assert_eq!(changed.components[0].instance_texts,
        [vec!["expanded: 0 · selected: "], vec!["expanded: 3 · selected: docs/计划"]]);
}

#[test]
fn p981_age_package_two_instances_two_to_one_events_and_four_ticks() {
    let scenario = mixed_scenario();
    let compiled = compile_age_package_with_scenario(
        &[input("helper", HELPER), input("main", MAIN)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(),
        &scenario,
    )
    .expect("two-instance AGE package compiles");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("the shared AV chain runs both instances");

    assert_eq!(observed.components.len(), 1);
    let c = &observed.components[0];
    assert_eq!(c.name, "Counter");

    // 独立算术 oracle：6 / 5（helper 初值 0，实例 0 得 2 Inc、实例 1 得 1 Inc）。
    assert_eq!(
        c.instance_states,
        vec![vec![6], vec![5]],
        "instance 0 = 2 Inc + 4 Tick, instance 1 = 1 Inc + 4 Tick"
    );
    // 同一 node 定义、两个**独立**实例：文本随各自状态取不同分支。
    assert_eq!(
        c.instance_texts,
        vec![vec!["six".to_string()], vec!["other".to_string()]]
    );
    // Tick 恰推进实例自己的计数（不串扰）：各实例 4 次。
    assert_eq!(
        c.handler_msgs,
        vec!["Inc".to_string(), "Life.Tick".to_string()]
    );
}

/// 改被导入 helper 的初值 → 同一场景下两个实例的值都必须变（跨模块真受检）。
#[test]
fn p981_age_package_imported_helper_value_drives_both_instances() {
    let changed = HELPER.replace("return 0 }", "return 10 }");
    let scenario = mixed_scenario();
    let compiled = compile_age_package_with_scenario(
        &[input("helper", &changed), input("main", MAIN)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(),
        &scenario,
    )
    .expect("changed helper compiles");
    let observed =
        ace_av::age_package::observe_age_package(&compiled, 2).expect("AV observes both");
    assert_eq!(
        observed.components[0].instance_states,
        vec![vec![16], vec![15]]
    );
    // 两个实例都越过了 6，故都走 "other" 分支 —— 文本不是常量补的。
    assert_eq!(
        observed.components[0].instance_texts,
        vec![vec!["other".to_string()], vec!["other".to_string()]]
    );
}

/// 场景自检：未声明的消息与越界实例在编译期具名拒绝（不进入运行）。
#[test]
fn p981_age_package_scenario_failures_are_named() {
    let mut bad_msg = mixed_scenario();
    bad_msg.ops.push(ScenarioOp::Send {
        instance: 0,
        msg: "Nope".into(),
    });
    let ds = compile_age_package_with_scenario(
        &[input("helper", HELPER), input("main", MAIN)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &caps(),
        &bad_msg,
    )
    .expect_err("an undeclared message is rejected");
    assert!(
        ds.iter().any(|d| d.code == "source.age.component-event"),
        "{ds:?}"
    );
}

/// R64-4：两个 node 同名字段各自可观察（状态函数命名已按节点消歧）。
#[test]
fn p981_dual_nodes_same_field_are_observed_separately() {
    let src = "node A {\n    model { count int = 0 }\n    on Tick { count = count + 1 }\n    view {\n        text \"a\" {}\n    }\n}\nnode B {\n    model { count int = 0 }\n    on Tick { count = count + 1 }\n    view {\n        text \"b\" {}\n    }\n}\n";
    let compiled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 2,
            ops: vec![
                ScenarioOp::Tick { instance: 0 },
                ScenarioOp::Tick { instance: 0 },
            ],
        },
    )
    .expect("two nodes sharing a field name compile");
    let observed = ace_av::age_package::observe_age_package(&compiled, 2)
        .expect("observation resolves both components");
    assert_eq!(observed.components.len(), 2);
    // 实例级调度：两个组件都声明了 `on Tick`，实例 0 各 Tick 两次。
    assert_eq!(observed.components[0].instance_states[0][0], 2);
    assert_eq!(observed.components[1].instance_states[0][0], 2);
}

/// B-LANGUAGE-V（AV 腿）：真实 980/A Counter 源在 AV 观察下与 A2R oracle 同值。
#[test]
fn p981_ma_counter_av_leg_matches_the_arithmetic_oracle() {
    const SRC: &str = include_str!("../../../core/tests/fixtures_ma/ace_node_counter.at");
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![
            ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Dec".into(),
            },
        ],
    };
    let compiled = compile_age_package_with_scenario(
        &[input("main", SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("the delivered A source compiles");
    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("AV observes the real A source");
    assert_eq!(observed.components.len(), 1);
    assert_eq!(observed.components[0].name, "Counter");
    // 2 Inc + 1 Dec = 1：与 A2R 二进制 oracle 同值（独立算术）。
    assert_eq!(observed.components[0].instance_states, vec![vec![1]]);
    assert_eq!(
        observed.components[0].instance_texts,
        vec![vec!["Counter".to_string()]],
        "the real view text is observed"
    );
}

/// V-EVT-A-UNIT：匿名 unit Counter 的**终值 + 单步 oracle**（0→1 与 2→0）；
/// 以及具名 unit 镜面（`msg Msg { Inc }`）同轨迹。
#[test]
fn p981_evt_a_unit_counter_trace_and_named_mirror() {
    const SRC: &str = include_str!("../../../core/tests/fixtures_ma/ace_node_counter.at");
    let ops = || {
        vec![
            ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Dec".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Reset".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Reset".into(),
            },
        ]
    };
    let compiled = compile_age_package_with_scenario(
        &[input("main", SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: ops(),
        },
    )
    .expect("the anonymous unit counter compiles");
    // 终值 oracle：Inc,Dec,Reset,Reset 后为 0；Reset/Dec 的区分由下面的单步用例承担。
    let observed = ace_av::age_package::observe_age_package(&compiled, 1).expect("observes");
    assert_eq!(observed.components[0].instance_states, vec![vec![0]]);

    // 具名 unit 镜面：同一 business 轨迹，消息集合取名不改变语义。
    let named = "node Counter {\n    msg Msg {\n        Inc,\n        Dec,\n        Reset\n    }\n    model {\n        var count int = 0\n    }\n    on {\n        .Inc -> { .count += 1 }\n        .Dec -> { .count -= 1 }\n        .Reset -> { .count = 0 }\n    }\n    view {\n        text \"Counter\" {}\n    }\n}\n";
    let compiled = compile_age_package_with_scenario(
        &[input("main", named)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: ops(),
        },
    )
    .expect("the named unit mirror compiles");
    assert_eq!(
        compiled.description.components[0]
            .message_set_name
            .as_deref(),
        Some("Msg")
    );
    let observed = ace_av::age_package::observe_age_package(&compiled, 1).expect("observes");
    assert_eq!(observed.components[0].instance_states, vec![vec![0]]);

    // 单步 oracle：Inc 后 1；Inc,Inc,Reset 后 0（Reset 若被当 no-op 会剩 2 → 红）。
    for (ops, want) in [
        (
            vec![ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            }],
            1i64,
        ),
        (
            vec![
                ScenarioOp::Send {
                    instance: 0,
                    msg: "Inc".into(),
                },
                ScenarioOp::Send {
                    instance: 0,
                    msg: "Inc".into(),
                },
                ScenarioOp::Send {
                    instance: 0,
                    msg: "Reset".into(),
                },
            ],
            0i64,
        ),
    ] {
        let compiled = compile_age_package_with_scenario(
            &[input("main", SRC)],
            "app::main",
            LegacyWidgetAlias::Reject,
            &[PACKAGES_CAPABILITY.to_string()],
            &ComponentScenario { instances: 1, ops },
        )
        .expect("compiles");
        let observed = ace_av::age_package::observe_age_package(&compiled, 1).expect("observes");
        assert_eq!(
            observed.components[0].instance_states,
            vec![vec![want as i32]]
        );
    }
}

/// B-PROOF-V[A]（AV 腿）：UI 事件节点的 2:1 定向事件与文本观察。
///
/// 具名边界：2D/3D 场景包的 AV 观察会在 `av.owned/1` 的 F32 类型处具名拒
/// （`lower.type-use`），场景呈现事实由前门用例冻结（`plan981_proof_a`），
/// AV 的 2D/3D 观察格归 B-AV（`D-981-PROOF-AV-SCENE`）。
#[test]
fn p981_proof_a_av_leg_two_instances_two_to_one() {
    const UI: &str = "node Ui {\n    model { count int = 0 }\n    on Inc { count = count + 1 }\n    view {\n        text \"ui\" {}\n    }\n}\n";
    let scenario = ComponentScenario {
        instances: 2,
        ops: vec![
            ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            },
            ScenarioOp::Send {
                instance: 0,
                msg: "Inc".into(),
            },
            ScenarioOp::Send {
                instance: 1,
                msg: "Inc".into(),
            },
        ],
    };
    let compiled = compile_age_package_with_scenario(
        &[input("main", UI)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("the UI event node compiles");
    let observed =
        ace_av::age_package::observe_age_package(&compiled, 2).expect("AV observes both");
    assert_eq!(
        observed.components[0].instance_states,
        vec![vec![2], vec![1]]
    );
    assert_eq!(
        observed.components[0].instance_texts,
        vec![vec!["ui".to_string()], vec!["ui".to_string()]]
    );
}

/// B-PROOF-V[A]（AV 边界，具名）：2D 场景包本身可观察为空状态；而**同包 UI+2D 混合**
/// 会在 `av.owned/1` 的 F32 处具名拒（`lower.type-use`）——不静默给假状态。
/// 场景呈现事实由前门用例冻结（`plan981_proof_a`），该混合观察格归 B-AV
/// （`D-981-PROOF-AV-SCENE`）。
#[test]
fn p981_proof_a_av_scene_package_and_mixed_profile() {
    let g01: &str = include_str!("../../../core/tests/fixtures_g01/main.at");
    let res: &str = include_str!("../../../core/tests/fixtures_g01/resources.at");
    let shapes: &str = include_str!("../../../core/tests/fixtures_g01/shapes.at");
    let compiled = compile_age_package_with_scenario(
        &[
            input("main", g01),
            input("resources", res),
            input("shapes", shapes),
        ],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("the 2D package compiles at the front door");
    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("a scene-only package observes its scene values in AV");
    assert_eq!(observed.components[0].name, "Main");
    assert!(observed.components[0]
        .instance_states
        .iter()
        .all(|s| s.is_empty()));
    // PLAN-981 B-W1（IF-981-PROOF-AV）：纯场景包不再只是空行——场景值函数在
    // AV 下给出真值，对齐 g01 原几何（dbb4b75 基线：红圆(-20,10)d30、蓝
    // quad(0,0)30×30、绿圆(25,-15)d24、黄quad(-45,-25)12×12 hidden）。
    use ace_av::age_package::SceneObserved;
    let val = |row: &str, attr: &str, comp: Option<usize>| {
        observed.components[0]
            .scene_values
            .iter()
            .find(|v| v.row == row && v.attr == attr && v.component == comp)
            .map(|v| v.value.clone())
            .unwrap_or_else(|| panic!("missing scene value {row}.{attr}{comp:?}"))
    };
    assert_eq!(val("red_disc", "x", None), SceneObserved::F32(-20.0));
    assert_eq!(val("red_disc", "y", None), SceneObserved::F32(10.0));
    assert_eq!(val("red_disc", "diameter", None), SceneObserved::F32(30.0));
    assert_eq!(
        val("blue_quad", "position", Some(0)),
        SceneObserved::F32(0.0)
    );
    assert_eq!(
        val("blue_quad", "position", Some(1)),
        SceneObserved::F32(0.0)
    );
    assert_eq!(val("blue_quad", "size", Some(0)), SceneObserved::F32(30.0));
    assert_eq!(val("blue_quad", "size", Some(1)), SceneObserved::F32(30.0));
    assert_eq!(val("green_disc", "x", None), SceneObserved::F32(25.0));
    assert_eq!(val("green_disc", "y", None), SceneObserved::F32(-15.0));
    assert_eq!(
        val("green_disc", "diameter", None),
        SceneObserved::F32(24.0)
    );
    assert_eq!(
        val("yellow_quad", "position", Some(0)),
        SceneObserved::F32(-45.0)
    );
    assert_eq!(
        val("yellow_quad", "position", Some(1)),
        SceneObserved::F32(-25.0)
    );
    assert_eq!(
        val("yellow_quad", "size", Some(0)),
        SceneObserved::F32(12.0)
    );
    assert_eq!(
        val("yellow_quad", "size", Some(1)),
        SceneObserved::F32(12.0)
    );
    assert_eq!(
        val("yellow_quad", "visible", None),
        SceneObserved::Bool(false)
    );

    // 混合 UI+2D 观察（D-981-PROOF-AV-SCENE 关闭）：同一包里 UI 文本/事件
    // 状态与 2D 场景值**同一次观察**都给真值——owned 车道已映射 f32，不再
    // 整模块具名拒。
    const MIX: &str = "node Mix {\n    model {\n        count int = 0\n    }\n    msg Msg { Bump(int) }\n    on {\n        .Bump(delta) -> {\n            .count += delta\n        }\n    }\n    view {\n        text \"ui\" {}\n    }\n    view-2d {\n        shape2d bar {\n            kind: quad\n            position: (3.5, 0.0)\n            size: (10.0, 4.0)\n        }\n    }\n}\n";
    use ace_core::source::age_component::InitialValue;
    let mixed = compile_age_package_with_scenario(
        &[input("main", MIX)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![
                ace_core::source::age_component::ScenarioOp::send_args_from_values(
                    0,
                    "Bump",
                    &[InitialValue::Int(7)],
                    ace_core::atom_text::Span { start: 0, end: 0 },
                ),
            ],
        },
    )
    .expect("the mixed package compiles at the front door");
    let o = ace_av::age_package::observe_age_package(&mixed, 1)
        .expect("mixed UI+2D observes both channels in one pass");
    assert_eq!(o.components[0].instance_states, vec![vec![7]]);
    assert_eq!(o.components[0].instance_texts, vec![vec!["ui".to_string()]]);
    let mval = |attr: &str, comp: Option<usize>| {
        o.components[0]
            .scene_values
            .iter()
            .find(|v| v.attr == attr && v.component == comp)
            .map(|v| v.value.clone())
            .unwrap_or_else(|| panic!("missing mixed scene value {attr}{comp:?}"))
    };
    assert_eq!(mval("position", Some(0)), SceneObserved::F32(3.5));
    assert_eq!(mval("position", Some(1)), SceneObserved::F32(0.0));
    assert_eq!(mval("size", Some(0)), SceneObserved::F32(10.0));
    assert_eq!(mval("size", Some(1)), SceneObserved::F32(4.0));
}

/// R70-1：场景节点带 model 时 AV **具名拒**（不静默给空状态行）。
#[test]
fn p981_proof_a_av_scene_model_is_named_rejected() {
    const SRC: &str = "node Scene {\n    model { count int = 0 }\n    view-2d {\n        shape2d bar {\n            kind: quad\n            position: (0.0, 0.0)\n            size: (10.0, 4.0)\n        }\n    }\n}\n";
    let compiled = compile_age_package_with_scenario(
        &[input("main", SRC)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .expect("the scene node with a model compiles at the front door");
    let err = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect_err("a model field without a text leaf must be named-rejected");
    assert!(
        err.contains("no text leaves") && err.contains("named rejection"),
        "the rejection explains why: {err}"
    );
}
