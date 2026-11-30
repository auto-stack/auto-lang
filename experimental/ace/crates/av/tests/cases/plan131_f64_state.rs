//! PLAN-131 T-18（用户裁定）：AGE **`double`/`f64`** 模型字段的 AV 执行证据。
//!
//! 与 PLAN-981 的 f32 面同形：真实 AGE 源 + 共享 lower→MIR verify→AV 执行链，
//! 逐字段状态 def 经窄枚举读回。`f64` 不做隐式降级——窄枚举按位比较
//!（`-0.0 ≠ 0.0`、NaN payload 可判别），种子走 `InitialValue::Double`，
//! 与 `f32` 互不隐式转换。
//!
//! 判据（可区分错误实现）：
//! ① `0.1` 这类 f32 无法精确表示的种子，读回**逐位**等于 f64 的 `0.1`
//!   （若实现把 f64 塞进 f32 中转，位模式会不同）；
//! ② 两实例各自持有自己的值，只对实例 0 派发事件后实例 1 不变；
//! ③ 事件里的 f64 加法按 f64 精度算（`0.1 + 0.2 ≠ 0.3` 的经典形状）。

use ace_av::age_component::{
    compile_component_scenario_states, observe_component_scenario_states, ComponentFieldValue,
    ComponentInitials, ComponentScenario, InitialValue, LegacyWidgetAlias, ScenarioOp,
};

const CONV: &str = "node Conv {\n    model {\n        c double = 0.0d\n        f double = 32.0d\n    }\n    on Bump {\n        c = c + 0.2d\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";

fn observe(
    instances: usize,
    ops: Vec<ScenarioOp>,
    initials: Vec<Vec<(String, InitialValue)>>,
) -> ace_av::age_component::ObservedStates {
    observe_component_scenario_states(
        CONV,
        "conv.at",
        LegacyWidgetAlias::Reject,
        &ComponentScenario { instances, ops },
        &ComponentInitials { per_instance: initials },
    )
    .unwrap_or_else(|diags| panic!("{diags}"))
}

fn field(instance: usize, name: &str, states: &ace_av::age_component::ObservedStates) -> f64 {
    states.per_instance[instance]
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, value)| match value {
            ComponentFieldValue::F64(v) => *v,
            other => panic!("`{name}` must read back as F64, got {other:?}"),
        })
        .expect("field present")
}

#[test]
fn plan131_double_seeds_read_back_bit_exact_and_instances_are_isolated() {
    // `0.1` 与 `98.6` 都不是 f32 能精确表示的值——f32 中转会改位模式。
    assert_ne!((0.1f64 as f32 as f64).to_bits(), 0.1f64.to_bits());
    assert_ne!((98.6f64 as f32 as f64).to_bits(), 98.6f64.to_bits());
    let states = observe(
        2,
        vec![ScenarioOp::Send { instance: 0, msg: "Bump".to_string() }],
        vec![
            vec![("c".to_string(), InitialValue::Double(0.1))],
            vec![("c".to_string(), InitialValue::Double(98.6))],
        ],
    );
    // 实例 0：种子 0.1 加 0.2，按 f64 精度（不是 f32 的 0.30000001192…）。
    assert_eq!(field(0, "c", &states).to_bits(), (0.1f64 + 0.2f64).to_bits());
    assert_ne!(field(0, "c", &states), 0.3);
    // 实例 1：没有收到事件，种子原样（f64 位模式）。
    assert_eq!(field(1, "c", &states).to_bits(), 98.6f64.to_bits());
    // 未指定的字段保留源内初值。
    assert_eq!(field(0, "f", &states).to_bits(), 32.0f64.to_bits());
}

#[test]
fn plan131_double_mixes_widths_only_namedly() {
    // 混宽：把 f32 种子喂给 double 字段必须具名拒绝（不隐式提升）。
    let refused = compile_component_scenario_states(
        CONV,
        "conv.at",
        LegacyWidgetAlias::Reject,
        &["ac.runtime.text.v1".to_string()],
        &ComponentScenario { instances: 1, ops: Vec::new() },
        &ComponentInitials {
            per_instance: vec![vec![("c".to_string(), InitialValue::Float(0.1))]],
        },
    )
    .expect_err("an f32 seed must not enter a double field");
    assert!(
        refused
            .iter()
            .any(|d| d.code == "source.age.component-unsupported"),
        "expected the named width refusal, got {:?}",
        refused.iter().map(|d| d.code.clone()).collect::<Vec<_>>()
    );
}