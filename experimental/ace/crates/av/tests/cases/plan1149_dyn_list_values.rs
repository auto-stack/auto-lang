//! PLAN-1149（用户裁定 Q1=A、Q2=A）：受检 AGE 包面里，具体标量进入元素类型为
//! `Dyn` 的列表时**入槽前装箱**；插值 `${x}` 按装箱内的实际类型格式化。
//!
//! 判据（可区分错误实现）：
//! ① 局部列表构造后赋到 model、直接 `push` 到 model 两条入口结果相同；
//! ② f32/f64/int/bool/文本逐个装箱，浮点按位保留（f64 的 `16777217.0` 不经 f32）；
//! ③ 插值无副作用：同一值可重复读取，读前读后一致；
//! ④ 强制类型提取仍按原规则校验（`Dyn` 持 int 取 float 沿用既有的数值取值，Q3=A）；
//! ⑤ 混合类型记录按变量名取字段的既有守卫不变（编译期 `is arm type mismatch`）；
//! ⑥ 不支持显示的动态载荷（列表）进入插值得到具名结果，不是 Infra。

use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_widget_runtime, compile_age_package_with_scenario};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn input(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

const ROOT: &str = "widget Root {
    use { package: app from \"../app\" }
    view { App {} }
}
";

fn app(body: &str, view: &str) -> String {
    format!(
        "widget App {{\n    msg {{ Load }}\n    model {{ var coordinates List = [] }}\n    on {{\n        .Load -> {{\n{body}\n        }}\n    }}\n    view {{\n{view}\n    }}\n}}\n"
    )
}

fn compile(source: &str) -> Result<ace_core::source::age_package::AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &[
            input("root", "root", ROOT),
            input("app", "app", source.trim_start()),
        ],
        "root::root",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 1,
            ops: vec![ScenarioOp::Send { instance: 0, msg: "Load".into() }],
        },
    )
    .map_err(|diagnostics| format!("{diagnostics:?}"))
}

fn texts(source: &str) -> Vec<String> {
    use ace_av::age_package::{evaluate_widget_view, ExecLimits, WidgetViewItem};
    let compiled = compile(source).unwrap_or_else(|e| panic!("compile: {e}"));
    let site = compiled.first_widget_ref().expect("authored App site");
    let view = evaluate_widget_view(&compiled, site, 0, &ExecLimits::default())
        .unwrap_or_else(|e| panic!("execute the authored App view: {e}"));
    view.into_iter()
        .map(|item| match item {
            WidgetViewItem::Text(text) => text,
            other => panic!("expected text leaves, got {other:?}"),
        })
        .collect()
}

/// AutoUI `p107_chart_builder` 的形：根页把记录列表经 widget 形参交给子 widget，
/// 子 widget 按名字挑字段值入列表，再插值。场景车道的定向序号不支持这条路径上
/// 的 `for row in .data`，所以语言侧在这里只做**受检编译**（与宿主同一入口，
/// 含子 widget handler 的 MIR 校验）。它**不判别插值输出**：把 resolve 的插值
/// 改动回退后它仍然通过。执行结果 `13/7.5` 由 auto-ui 的原用例判定。
const CHART_PAGE: &str = r#"widget ChartPage {
    use { package: official from "components" }
    model { monthly = [{ m: "Jan", desktop: 7.5, mobile: 13.0 }] }
    view { chart-series (data: .monthly, fields: ["mobile", "desktop"]) {} }
}
"#;
const CHART_SERIES: &str = r#"widget ChartSeries (data: List, fields: List = []) {
    msg { Init }
    model { var coordinates List = [] }
    on {
        .Init -> {
            var selected List = []
            for row in .data {
                for field in .fields { selected.push(row[field]) }
            }
            .coordinates = selected
        }
    }
    view { text f"${.coordinates[0]}/${.coordinates[1]}" {} }
}
"#;

fn chart_units(child: &str) -> Vec<PackageModuleInput> {
    vec![input("app", "main", CHART_PAGE), input("official", "chart_series", child)]
}

/// 图图形过受检 widget 运行时编译（宿主的装载入口）。
#[test]
fn plan1149_chart_shape_compiles_through_the_checked_widget_runtime() {
    compile_age_package_widget_runtime(
        &chart_units(CHART_SERIES),
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .expect("the chart shape compiles and verifies");
}

/// ④ 的另一半：混合类型字段按变量名取——既有守卫不变。
#[test]
fn plan1149_mixed_record_fields_still_refuse_at_compile_time() {
    let mixed = CHART_SERIES.replace("desktop: 7.5, mobile: 13.0", "desktop: 7.5");
    let page = CHART_PAGE.replace("desktop: 7.5, mobile: 13.0", "desktop: 7.5, note: \"x\"")
        .replace("mobile", "note");
    let units = vec![input("app", "main", &page), input("official", "chart_series", &mixed)];
    let error = compile_age_package_widget_runtime(
        &units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .map(|_| String::new())
    .unwrap_or_else(|diagnostics| format!("{diagnostics:?}"));
    assert!(error.contains("arm type mismatch"), "{error}");
}

/// 执行结果：`Ok(文本叶)`，或 `Err(编译诊断 / 运行陷阱)`。
fn run(body: &str, view: &str) -> Result<Vec<String>, String> {
    use ace_av::age_package::{evaluate_widget_view, ExecLimits, WidgetViewItem};
    let compiled = compile(&app(body, view))?;
    let site = compiled.first_widget_ref().ok_or("no authored App site")?;
    let view = evaluate_widget_view(&compiled, site, 0, &ExecLimits::default())
        .map_err(|outcome| format!("{outcome:?}"))?;
    Ok(view
        .into_iter()
        .map(|item| match item {
            WidgetViewItem::Text(text) => text,
            other => panic!("expected text leaves, got {other:?}"),
        })
        .collect())
}

/// ②③：逐类型装箱、按位保留；同一元素可重复读取。
#[test]
fn plan1149_scalars_keep_their_type_and_bits_in_a_dynamic_list() {
    let body = r#"            var xs List = []
            xs.push(7.5)
            xs.push(13.0d)
            xs.push(16777217.0d)
            xs.push(42)
            xs.push(true)
            xs.push(false)
            xs.push("note")
            .coordinates = xs"#;
    let view = r#"        text f"${.coordinates[0]}" {}
        text f"${.coordinates[1]}" {}
        text f"${.coordinates[2]}" {}
        text f"${.coordinates[3]}" {}
        text f"${.coordinates[4]}" {}
        text f"${.coordinates[5]}" {}
        text f"${.coordinates[6]}" {}
        text f"${.coordinates[2]} ${.coordinates[0]}""#;
    // f32 的 16777217.0 与 0.1：前者在 f32 里取到 16777216（与同值的 f64 可区分，
    // 说明 f32 没有被存成 f64），后者是 f32 最短十进制（不是 0.10000000149011612）。
    let f32_edges = r#"            var xs List = []
            xs.push(16777217.0)
            xs.push(0.1)
            .coordinates = xs"#;
    assert_eq!(
        run(f32_edges, r#"        text f"${.coordinates[0]} ${.coordinates[1]}""#).unwrap(),
        ["16777216 0.1"]
    );
    assert_eq!(
        run(body, view).unwrap_or_else(|e| panic!("boxed scalars interpolate: {e}")),
        ["7.5", "13", "16777217", "42", "true", "false", "note", "16777217 7.5"]
    );
}

/// ①：直接 `push` 到 model 列表与「局部列表再赋值」同一结果。
#[test]
fn plan1149_model_list_push_matches_a_local_list_assignment() {
    let local = r#"            var xs List = []
            xs.push(7.5)
            xs.push(13.0)
            xs.push(0.1)
            .coordinates = xs"#;
    let direct = r#"            .coordinates.push(7.5)
            .coordinates.push(13.0)
            .coordinates.push(0.1)"#;
    let view = r#"        text f"${.coordinates[0]}/${.coordinates[1]} ${.coordinates[2]}""#;
    assert_eq!(run(local, view).unwrap(), ["7.5/13 0.1"], "local list, then assigned");
    assert_eq!(run(direct, view).unwrap(), ["7.5/13 0.1"], "pushed straight into the model list");
}

/// V-05 对照：具体 f32 直接插值不经动态列表，显示不变。
#[test]
fn plan1149_concrete_scalar_interpolation_is_unchanged() {
    let body = "            .coordinates.push(1.5)";
    assert_eq!(run(body, r#"        text f"${1.5} ${.coordinates[0]}""#).unwrap(), ["1.5 1.5"]);
}

/// ④（Q3=A，用户 2026-11-28）：`Dyn` 持 int，落到 float 注解位——**沿用现行取值**。
/// 包面对「`Dyn` 落到 float 注解」走既有的 JSON 数值取值
/// （`coerce_expected_dynamic` → `auto.json.number-f32.v1`）：int 42 取成 f32 42。
/// 本计划不改这条规则，这里钉住它。
#[test]
fn plan1149_an_int_in_a_dynamic_list_takes_the_existing_float_rule() {
    let body = r#"            var xs List = []
            xs.push(42)
            var f float = xs[0]
            .coordinates.push(f)"#;
    assert_eq!(
        // `f` 是 handler 局部，视图读不到；取值结果经 model 列表带出来。
        run(body, r#"        text f"${.coordinates[0]}""#).unwrap(),
        ["42"]
    );
}

/// ⑥：`Dyn` 持列表进入插值——具名陷阱或具名诊断，不是 Infra。
#[test]
fn plan1149_a_list_inside_a_dynamic_list_is_refused_by_name_at_interpolation() {
    let body = r#"            var inner List = []
            inner.push(1)
            var xs List = []
            xs.push(inner)
            .coordinates = xs"#;
    let error = run(body, r#"        text f"${.coordinates[0]}""#)
        .expect_err("a list is not displayed");
    assert!(
        error.contains("DynTypeMismatch") || error.contains("source."),
        "a named refusal, got: {error}"
    );
    assert!(!error.contains("Infra") && !error.contains("admission violation"), "{error}");
}
