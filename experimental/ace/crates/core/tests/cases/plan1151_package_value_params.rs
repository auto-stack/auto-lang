//! PLAN-1151：两处包面修复的回归。
//!
//! 判据（可区分错误实现）：
//! ① 包面 handler 里的 `math.cos`/`math.sin` 由绑定器层的 `std::age_math` 嫁接解析
//!    （PLAN-116 的既有行为）；PLAN-131 T-21 的 `__age_math_<f>` 改名只属于组件面
//!    事件车道，漏到包面时这里报 `unknown function __age_math_cos`；
//! ② 包面对未登记的 `math.*` 名字仍是具名拒绝，且不被改名；
//! ③ 没有默认值的 `List` 值参数与空默认 `= []` 同为裸 `List`（元素 `Dyn`）：
//!    handler 可以遍历它、取长度，不再留下 `self`。用例的形状取自画廊
//!    `components/area_chart.at` 的 `.Init`（`for f in .fields { for d in .data { … } }`），
//!    根节点只导入、不实例化图表：根节点挂了调用点时，未修复的代码也能通过；
//! ④ 带默认值的 `List` 值参数的元素类型不变（`["a"]` → `List<str>`）。
//!
//! 只做包面编译（共享 verify）；执行面由既有 `plan131_math_round`、`plan1149_*` 覆盖。

use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(units: &[(&str, &str, &str)], entry: &str) -> Result<(), String> {
    let units: Vec<PackageModuleInput> =
        units.iter().map(|(package, id, source)| input(package, id, source)).collect();
    compile_age_package_with_scenario(
        &units,
        entry,
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 1, ops: Vec::new() },
    )
    .map(|_| ())
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

const ROOT: &str = "widget Root {
    use { package: app from \"../app\" }
    view { App {} }
}
";

fn app(body: &str) -> String {
    format!(
        "widget App {{\n    msg {{ Load }}\n    model {{ var c float = 0.0 }}\n    on {{\n        .Load -> {{\n{body}\n        }}\n    }}\n    view {{\n        text \"${{.c}}\" {{}}\n    }}\n}}\n"
    )
}

fn compile_app(body: &str) -> Result<(), String> {
    compile(&[("root", "root", ROOT), ("app", "app", &app(body))], "root::root")
}

#[test]
fn plan1151_the_package_face_still_resolves_math_cos_and_sin_through_the_binder_graft() {
    let ok = compile_app(
        "            var a float = math.cos(0.5)\n            var b float = math.sin(0.5)\n            .c = a * b",
    );
    assert!(ok.is_ok(), "package-face math.cos/sin must compile: {ok:?}");
}

#[test]
fn plan1151_an_unregistered_math_name_stays_a_named_refusal_on_the_package_face() {
    let err = compile_app("            .c = math.bogus(1.0)").expect_err("math.bogus must not resolve");
    assert!(!err.contains("no local named math"), "{err}");
    assert!(!err.contains("__age_math_bogus"), "the rename must not run on the package face: {err}");
}

/// 图表组件的形状：值参数没有默认值，`Init` 在另一个循环体内遍历它并取长度。
/// 画廊外壳只导入图表组件、不在包内实例化它（实例化发生在页面里）；根节点挂了
/// 调用点时未修复的代码也能通过，所以这里不挂。
const CHART_ROOT: &str = "widget Root {
    use { package: official from \"../official\" }
    model { var shown bool = false }
    view {
        text \"${{.shown}}\" {}
    }
}
";

fn chart(params: &str) -> String {
    format!(
        "widget AreaChart ({params}) {{\n    msg {{ Init }}\n    model {{ var n int = 0 }}\n    on {{\n        .Init -> {{\n            var total int = 0\n            for f in .fields {{\n                for d in .data {{\n                    total = total + 1\n                }}\n            }}\n            .n = total + .data.len()\n        }}\n    }}\n    view {{\n        text \"${{.n}}\" {{}}\n    }}\n}}\n"
    )
}

fn compile_chart(params: &str) -> Result<(), String> {
    compile(
        &[("root", "root", CHART_ROOT), ("official", "area_chart", &chart(params))],
        "root::root",
    )
}

#[test]
fn plan1151_a_defaultless_list_value_parameter_is_a_bare_list_for_its_handlers() {
    let ok = compile_chart("data: List, fields: List<str> = [\"v\"]");
    assert!(ok.is_ok(), "a defaultless `List` value parameter must type as a bare List: {ok:?}");
}

#[test]
fn plan1151_an_empty_default_list_value_parameter_keeps_its_bare_list_shape() {
    let ok = compile_chart("data: List = [], fields: List<str> = [\"v\"]");
    assert!(ok.is_ok(), "`List = []` must keep compiling: {ok:?}");
}

#[test]
fn plan1151_a_list_value_parameter_with_a_scalar_default_keeps_its_element_type() {
    // 元素类型来自默认值：`["a"]` → `List<str>`，文本元素可以取长度。
    let source = "widget Tagger (tags: List<str> = [\"a\"]) {
    msg { Init }
    model { var n int = 0 }
    on {
        .Init -> {
            for t in .tags {
                .n = .n + t.len()
            }
        }
    }
    view {
        text \"${.n}\" {}
    }
}
";
    let root = "widget Root {
    use { package: app from \"../app\" }
    view { Tagger (tags: [\"a\", \"bb\"]) {} }
}
";
    let ok = compile(&[("root", "root", root), ("app", "tagger", source)], "root::root");
    assert!(ok.is_ok(), "{ok:?}");
}
