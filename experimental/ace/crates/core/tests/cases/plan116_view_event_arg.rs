//! PLAN-116（U05 030 真语料）：视图回调实参占位 `$0` 的最小闭合集回归。
//!
//! 030 的视图把宿主事件载荷显式写出来：`onseek: .SeekFraction($0)`、
//! `ontimeupdate: .OnTime($0)`、`onmediaerror: .OnMediaError($0)`。AGE 两面
//! 的视图回调实参本来就是**宿主通道**（投影层丢弃实参、载荷由宿主供给），
//! 所以 `$0` 只是个占位拼写：本面只把 `$` + 数字收进 token 表并接进两处
//! 实参位，**不新增求值语义**。
//!
//! 面纪律：`$0` 只在视图回调的实参位成立；出现在 handler 体/普通表达式里
//! 仍是 `source.syntax` 拒绝（fail-closed，不放宽成通用事件变量）。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{parse_package_source_age, PackageModuleInput, PACKAGES_CAPABILITY};

fn input(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn compile(
    source: &str,
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package(&[input(source)], "app::main", LegacyWidgetAlias::Accept, &caps())
}

/// age-component 面：`video`/`progress` 的视图回调带 `$0` 实参。
const COMPONENT_WITH_EVENT_ARG: &str = "widget Deck {\n\
    \x20   msg {\n\
    \x20       OnTime(float),\n\
    \x20       SeekFrac(float),\n\
    \x20       OnEnded\n\
    \x20   }\n\
    \x20   model {\n\
    \x20       var last_time float = 0.0\n\
    \x20       var last_seek float = 0.0\n\
    \x20       var ended int = 0\n\
    \x20   }\n\
    \x20   view {\n\
    \x20       col {\n\
    \x20           video {\n\
    \x20               src: \"sample.mp4\"\n\
    \x20               ontimeupdate: .OnTime($0)\n\
    \x20               onended: .OnEnded\n\
    \x20           }\n\
    \x20           progress {\n\
    \x20               value: 0\n\
    \x20               max: 100\n\
    \x20               onseek: .SeekFrac($0)\n\
    \x20           }\n\
    \x20       }\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .OnTime(t) -> {\n\
    \x20           .last_time = t\n\
    \x20       }\n\
    \x20       .SeekFrac(f) -> {\n\
    \x20           .last_seek = f\n\
    \x20       }\n\
    \x20       .OnEnded -> {\n\
    \x20           .ended = .ended + 1\n\
    \x20       }\n\
    \x20   }\n\
    }\n";

#[test]
fn p116_component_view_event_arg_placeholder_parses() {
    // R-03（词法/文法半）：两面都收 `$0` 占位。语义半（受控宿主元素上的
    // `.Msg($0)` 归类）见 `p116_host_element_event_arg_is_a_named_gap`。
    parse_package_source_age(
        COMPONENT_WITH_EVENT_ARG,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
    .expect("a unit whose view callbacks pass `$0` parses");
}

#[test]
fn p116_host_element_event_arg_is_a_named_gap() {
    // R-03b（未闭合）：`video`/`progress` 是**受控宿主元素**，不是声明的子 widget；
    // 包面把 `.Msg($0)` 投影成 ChildEvent，语义层按"子 widget 事件"拒绝
    //（`source.age.child-event-site`）。宿主元素上的 `$0` 应等价于裸 `.Msg`
    //（载荷由宿主供给），归 R-03b。本用例钉住当前具名拒绝，闭合后翻转。
    let refused = compile(COMPONENT_WITH_EVENT_ARG)
        .err()
        .unwrap_or_else(|| panic!("a host element `$0` callback is still a named gap (R-03b)"));
    assert!(
        refused.iter().any(|d| d.code == "source.age.child-event-site"),
        "expected the pinned `child-event-site` rejection, got {:?}",
        refused
            .iter()
            .map(|d| (d.code.clone(), d.message.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn p116_package_view_event_arg_placeholder_parses() {
    // age-package 面（`age-child-event-binding`）同样接受 `$0`；包面整项解析。
    let source = "widget Deck {\n\
        \x20   msg {\n\
        \x20       SeekFrac(float)\n\
        \x20   }\n\
        \x20   model {\n\
        \x20       var last_seek float = 0.0\n\
        \x20   }\n\
        \x20   view {\n\
        \x20       progress {\n\
        \x20           value: 0\n\
        \x20           max: 100\n\
        \x20           onseek: .SeekFrac($0)\n\
        \x20       }\n\
        \x20   }\n\
        \x20   on {\n\
        \x20       .SeekFrac(f) -> {\n\
        \x20           .last_seek = f\n\
        \x20       }\n\
        \x20   }\n\
        }\n";
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
    .expect("a package unit whose view callback passes `$0` parses");
}

#[test]
fn p116_event_arg_placeholder_outside_a_view_callback_stays_refused() {    // 负控：`$0` 不是通用事件变量——handler 体里用它仍是语法拒绝。
    let source = COMPONENT_WITH_EVENT_ARG.replace(
        "        .OnEnded -> {\n            .ended = .ended + 1\n        }",
        "        .OnEnded -> {\n            .ended = $0\n        }",
    );
    let refused = compile(&source).expect_err("`$0` inside a handler body must stay refused");
    assert!(
        refused.iter().any(|d| d.code == "source.syntax"),
        "expected a syntax refusal, got {:?}",
        refused
            .iter()
            .map(|d| (d.code.clone(), d.message.clone()))
            .collect::<Vec<_>>()
    );
}

/// R-06：020 `controls.at` 的写法是**显式空参数表** `onseek: .SeekFraction()`，
/// 与 030 的 `($0)` 同义——不写作者实参=宿主供载荷。此形此前整项回退
///（`expected expression, found ')'`）。
const COMPONENT_WITH_EMPTY_CALLBACK: &str = "widget Deck {\n\
    \x20   msg {\n\
    \x20       SeekFraction(float),\n\
    \x20       TogglePlay\n\
    \x20   }\n\
    \x20   model {\n\
    \x20       var last_seek float = 0.0\n\
    \x20       var playing bool = false\n\
    \x20   }\n\
    \x20   view {\n\
    \x20       progress {\n\
    \x20           value: 0\n\
    \x20           max: 100\n\
    \x20           onseek: .SeekFraction()\n\
    \x20       }\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .SeekFraction(f) -> {\n\
    \x20           .last_seek = f\n\
    \x20       }\n\
    \x20       .TogglePlay -> {\n\
    \x20           .playing = !.playing\n\
    \x20       }\n\
    \x20   }\n\
    }\n";

#[test]
fn p116_empty_parentheses_callback_is_a_host_channel() {
    let compiled = compile(COMPONENT_WITH_EMPTY_CALLBACK).unwrap_or_else(|ds| {
        panic!(
            "`onseek: .SeekFraction()` failed: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    });
    assert_eq!(compiled.description.components.len(), 1);
}
