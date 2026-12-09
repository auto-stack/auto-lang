//! PLAN-1153（011 真语料）：`math.pow` 是 VM/TS 车道的数值内建，checked AGE 面
//! 此前没有实现（AGE 数学库只有 sin/cos/atan2/sqrt/floor）。011 的表达式引擎在
//! `^` 上调用它。库体是纯 Auto float（`exp(y · ln x)`），与 `std::age_math` 同一份
//! 源在 AV 上执行——这里核的是真实数值，不是“模块已嫁接”。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn observed_text(src: &str) -> String {
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![],
    };
    let compiled = compile_age_package_with_scenario(
        &[input("main", src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("the AGE package with `math.pow` compiles");
    assert!(compiled
        .description
        .modules
        .iter()
        .any(|module| module.key == "std::age_math"));
    let observed = ace_av::age_package::observe_age_package(&compiled, 1)
        .expect("the power text executes on the AV");
    observed.components[0].instance_texts[0][0].clone()
}

const POWERS: &str = r#"
node Chart {
    view { text power() {} }
}
fn power() str {
    let a float = math.pow(2.0, 10.0)
    let b float = math.pow(2.0, 0.5)
    let c float = math.pow(-2.0, 3.0)
    let d float = math.pow(9.0, 0.5)
    let e float = math.pow(7.0, 0.0)
    let f float = math.pow(0.5, -2.0)
    if a < 1023.9 || a > 1024.1 { return "integer exponent" }
    if b < 1.4140 || b > 1.4143 { return "fractional exponent" }
    if c < -8.1 || c > -7.9 { return "negative base" }
    if d < 2.999 || d > 3.001 { return "square root" }
    if e != 1.0 { return "zero exponent" }
    if f < 3.99 || f > 4.01 { return "negative exponent" }
    return "power"
}
"#;

/// 六个值域各返回一个可区分的名字：整数/分数指数、负底数、平方根、零指数、负指数。
#[test]
fn p1153_math_pow_executes_on_the_av() {
    assert_eq!(observed_text(POWERS), "power");
}

/// 对照：未登记的 `math.*` 名字仍是具名拒绝，不因本库扩充放宽。
#[test]
fn p1153_unknown_math_name_is_still_rejected() {
    let src = POWERS.replace("math.pow(2.0, 10.0)", "math.nonsense(2.0, 10.0)");
    let err = compile_age_package_with_scenario(
        &[input("main", &src)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: vec![],
        },
    )
    .expect_err("an unregistered math name is rejected");
    assert!(
        err.iter().any(|d| d.message.contains("nonsense")),
        "{err:?}"
    );
}
