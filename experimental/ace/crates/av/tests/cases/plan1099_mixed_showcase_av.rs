//! PLAN-1099（T-02/T-03）混合 Showcase 的 **AV 观察格**（语言侧 ACE AV 车道）。
//!
//! 输入 = `tests/fixtures_plan1099/{main,pair,dial}.at`：迁移自 age-examples
//! `ea0fc59` `showcases/ui-2d-3d/src/*.at` 的 AGE 标准方言闭包（逐行映射与原
//! SHA256 见计划 §9 T-01/T-02）。同一组字节也冻结在 auto-ui driver
//! `tests/fixtures_plan1099/showcase/`（plan1099_mixed_showcase_av_session 会话面
//! 用例），两边逐字相同、SHA256 对账见计划。
//!
//! 本文件钉住 AV 车道上**实际可交**的混合格：三出口同 node（UI+2D+3D）、原
//! Showcase 业务状态轨迹、2D/3D 场景值、同定义两实例 2:1 隔离，以及"改实现
//! 必红"的判别力负控。区域/Life 块形/054 场景词表/动态场景绑定的具名 pending
//! 在计划 §9（不受检前门现面支持，非本文件可补）。
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_av::age_package::SceneObserved;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_av::age_package::observe_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const MAIN: &str = include_str!("../fixtures_plan1099/main.at");
const PAIR: &str = include_str!("../fixtures_plan1099/pair.at");
const DIAL: &str = include_str!("../fixtures_plan1099/dial.at");

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn modules() -> Vec<PackageModuleInput> {
    vec![input("main", MAIN), input("pair", PAIR), input("dial", DIAL)]
}

fn compile(ops: Vec<ScenarioOp>) -> ace_core::source::age_package::AgePackageCompilation {
    compile_age_package_with_scenario(
        &modules(),
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops },
    )
    .unwrap_or_else(|ds| {
        panic!(
            "mixed closure rejected: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("; ")
        )
    })
}

/// 组件声明序（模块字母序：dial/main/pair）——用例按名字定位，不靠下标猜。
fn node_index(
    c: &ace_core::source::age_package::AgePackageCompilation,
    name: &str,
) -> usize {
    c.description
        .components
        .iter()
        .position(|x| x.name == name)
        .unwrap_or_else(|| panic!("component {name} missing"))
}

fn send(node: usize, instance: usize, msg: &str) -> ScenarioOp {
    ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Send {
            instance,
            msg: msg.to_string(),
        }),
    }
}

fn tick(node: usize, instance: usize) -> ScenarioOp {
    ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Tick { instance }),
    }
}

fn root_states(
    c: &ace_core::source::age_package::AgePackageCompilation,
) -> Vec<Vec<i32>> {
    observe_age_package(c, 2)
        .expect("mixed package observes")
        .components
        .iter()
        .find(|x| x.name == "Showcase")
        .unwrap_or_else(|| panic!("Showcase missing"))
        .instance_states
        .clone()
}

/// 混合组合：三出口同 node（UI / 2D / 3D），声明事实按迁移源逐项在册。
#[test]
fn p1099_mixed_three_exports_and_declaration_facts() {
    let c = compile(Vec::new());
    let names: Vec<&str> = c
        .description
        .components
        .iter()
        .map(|x| x.name.as_str())
        .collect();
    assert_eq!(names, ["Showcase", "Pair", "Dial"], "入口模块先、依赖模块后");

    let showcase = &c.description.components[node_index(&c, "Showcase")];
    let exits: Vec<String> = showcase.exits.iter().map(|e| format!("{e:?}")).collect();
    assert!(
        showcase.exits.len() >= 2,
        "入口 node 同时声明 UI 与场景出口: {exits:?}"
    );
    let rows: Vec<&str> = showcase.scene.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(rows, ["mover", "orbit", "spin", "anchor"], "2D+3D 行声明序");
    let fields: Vec<&str> = showcase.fields.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(fields, ["count", "clicks", "off2", "off3", "ticks"]);
    let msgs: Vec<&str> = showcase.handler_msgs.iter().map(|s| s.as_str()).collect();
    assert_eq!(
        msgs,
        ["Life.Start", "Life.Tick", "Inc", "Reset", "Pick2", "Pick3"],
        "原 Showcase 的 on 面（含 Life）"
    );
    // Dial 面：msg 变体与自身 2D 行（区域化/实例作用域 pending）。
    let dial = &c.description.components[node_index(&c, "Dial")];
    assert_eq!(
        dial.messages.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["Bump", "Pick"]
    );
    assert_eq!(
        dial.scene.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["needle", "hub"]
    );
}

/// 2D/3D 场景行冻结值：迁移时取原声明处的静态基线（mover x=0、orbit y/diameter、
/// spin/anchor translation；Dial needle/hub 同面）。
#[test]
fn p1099_scene_rows_observe_frozen_values() {
    let c = compile(Vec::new());
    let o = observe_age_package(&c, 2).expect("observe");
    let showcase = o
        .components
        .iter()
        .find(|x| x.name == "Showcase")
        .expect("Showcase observed");
    let val = |row: &str, attr: &str, component: Option<usize>| {
        showcase
            .scene_values
            .iter()
            .find(|v| v.row == row && v.attr == attr && v.component == component)
            .map(|v| v.value.clone())
            .unwrap_or_else(|| panic!("scene value {row}.{attr}{component:?} missing"))
    };
    assert_eq!(val("mover", "position", Some(0)), SceneObserved::F32(0.0));
    assert_eq!(val("mover", "position", Some(1)), SceneObserved::F32(20.0));
    assert_eq!(val("mover", "size", Some(0)), SceneObserved::F32(24.0));
    assert_eq!(val("mover", "size", Some(1)), SceneObserved::F32(24.0));
    assert_eq!(val("orbit", "x", None), SceneObserved::F32(0.0));
    assert_eq!(val("orbit", "y", None), SceneObserved::F32(60.0));
    assert_eq!(val("orbit", "diameter", None), SceneObserved::F32(16.0));
    assert_eq!(val("anchor", "position", Some(0)), SceneObserved::F32(2.0));
    assert_eq!(val("anchor", "position", Some(1)), SceneObserved::F32(0.0));
    assert_eq!(val("anchor", "position", Some(2)), SceneObserved::F32(0.0));
}

/// 原 Showcase 业务轨迹（作者 Auto 执行）：Inc×2 → Pick2 → Pick3 → Tick×3
/// ⇒ count=2/clicks=2/off2=20(16+4)/off3=5(4+1)/ticks=3；Reset 归零。
#[test]
fn p1099_root_business_trajectory() {
    let c0 = compile(Vec::new());
    let showcase = node_index(&c0, "Showcase");
    let c = compile(vec![
        send(showcase, 0, "Inc"),
        send(showcase, 0, "Inc"),
        send(showcase, 0, "Pick2"),
        send(showcase, 0, "Pick3"),
        tick(showcase, 0),
        tick(showcase, 0),
        tick(showcase, 0),
    ]);
    assert_eq!(
        root_states(&c)[0],
        vec![2, 2, 20, 5, 3],
        "count/clicks/off2/off3/ticks"
    );

    let c = compile(vec![
        send(showcase, 0, "Inc"),
        send(showcase, 0, "Pick2"),
        send(showcase, 0, "Reset"),
    ]);
    assert_eq!(root_states(&c)[0], vec![0, 0, 0, 0, 0], "Reset 归零");
}

/// 同定义两实例 2:1 隔离：Dial a 两次 Bump、Dial b 一次 ⇒ 2:1（原
/// `same_def_component_instances_are_isolated` 的 AV 对应格）。
#[test]
fn p1099_same_definition_instances_isolated() {
    let c0 = compile(Vec::new());
    let dial = node_index(&c0, "Dial");
    let c = compile(vec![
        send(dial, 0, "Bump"),
        send(dial, 0, "Bump"),
        send(dial, 1, "Bump"),
    ]);
    let o = observe_age_package(&c, 2).expect("observe");
    let states = &o
        .components
        .iter()
        .find(|x| x.name == "Dial")
        .expect("Dial observed")
        .instance_states;
    assert_eq!(states.len(), 2, "{states:?}");
    assert_eq!(states[0][0], 2, "a: 2 次 Bump");
    assert_eq!(states[1][0], 1, "b: 1 次 Bump（隔离）");
}

/// 判别力负控：`off2 + 8` → `+ 16` 的实现必须让原轨迹断言红（独立预期能区分
/// 错实现，不是"绿 banner"）。
#[test]
fn p1099_mutated_increment_breaks_original_oracle() {
    let mutated_main = MAIN.replace("off2 = off2 + 8", "off2 = off2 + 16");
    let mods = vec![
        input("main", &mutated_main),
        input("pair", PAIR),
        input("dial", DIAL),
    ];
    let c = compile_age_package_with_scenario(
        &mods,
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops: Vec::new() },
    )
    .expect("mutated source still compiles");
    let showcase = node_index(&c, "Showcase");
    let c = compile_age_package_with_scenario(
        &[
            input("main", &mutated_main),
            input("pair", PAIR),
            input("dial", DIAL),
        ],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 2,
            ops: vec![send(showcase, 0, "Inc")],
        },
    )
    .expect("mutated source compiles with dispatch");
    let states = root_states(&c)[0].clone();
    assert_ne!(states[2], 8, "原 +8 oracle 必须红（实现被改动）");
    assert_eq!(states[2], 16, "改动后的真实轨迹");
}

/// F-1099-R1-03：原 Showcase 的「UI 文字随状态变化」通道——迁移输入用
/// `text label(count) {}`（作者 helper 返回 str）在 AV 下观察文本真值随事件变化。
/// 动态文本绑定在语言侧前门是开着的（driver 冻结身份不支持，已在 §9 具名）。
#[test]
fn p1099_bound_text_channel_follows_state() {
    let bound = MAIN.replace(
        "            text \"count\" {}",
        "            text label(count) {}",
    ) + "\npub fn label(n int) str {\n    if n == 0 {\n        return \"zero\"\n    }\n    return \"many\"\n}\n";
    let c0 = compile_age_package_with_scenario(
        &[input("main", &bound), input("pair", PAIR), input("dial", DIAL)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops: Vec::new() },
    )
    .expect("bound text source compiles");
    let texts0 = observe_age_package(&c0, 2)
        .expect("observe")
        .components
        .iter()
        .find(|x| x.name == "Showcase")
        .expect("Showcase")
        .instance_texts[0]
        .clone();
    assert!(texts0.contains(&"zero".to_string()), "初值文本: {texts0:?}");

    let showcase = node_index(&c0, "Showcase");
    let c1 = compile_age_package_with_scenario(
        &[input("main", &bound), input("pair", PAIR), input("dial", DIAL)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops: vec![send(showcase, 0, "Inc")] },
    )
    .expect("bound source compiles with dispatch");
    let texts1 = observe_age_package(&c1, 2)
        .expect("observe")
        .components
        .iter()
        .find(|x| x.name == "Showcase")
        .expect("Showcase")
        .instance_texts[0]
        .clone();
    assert!(texts1.contains(&"many".to_string()), "事件后文本必须变化: {texts1:?}");
}

/// F-1099-R1-04（§6 指定负控）：切断定向事件（删 `on Inc`）必须让原轨迹检查
/// 失败——派发被具名拒（未声明 handler），且不产生原 2/2/20/5/3 轨迹。
#[test]
fn p1099_cut_directed_event_breaks_original_oracle() {
    let cut = MAIN.replace(
        "    on Inc {\n        count = count + 1\n        off2 = off2 + 8\n        off3 = off3 + 2\n    }\n",
        "",
    );
    assert_ne!(cut, MAIN, "event cut must change the source");
    let mods = [input("main", &cut), input("pair", PAIR), input("dial", DIAL)];
    let c0 = compile_age_package_with_scenario(
        &mods,
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops: Vec::new() },
    )
    .expect("cut source still compiles");
    let showcase = node_index(&c0, "Showcase");
    // 未声明 handler 的定向派发必须具名拒（不是静默无效果）。
    match compile_age_package_with_scenario(
        &[input("main", &cut), input("pair", PAIR), input("dial", DIAL)],
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances: 2, ops: vec![send(showcase, 0, "Inc")] },
    ) {
        Ok(_) => panic!("dispatched event without `on Inc` must be rejected"),
        Err(ds) => assert!(
            ds.iter().any(|d| d.code.contains("component-event")),
            "具名诊断: {ds:?}"
        ),
    }
    // 未派发时状态停在初值 ⇒ 原轨迹断言（2,2,20,5,3）必红。
    assert_eq!(root_states(&c0)[0], vec![0, 0, 0, 0, 0]);
}
