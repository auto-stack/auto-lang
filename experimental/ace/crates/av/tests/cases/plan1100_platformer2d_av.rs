//! PLAN-1100（T-02/T-03）platformer-2d 的 **AV 观察格**（语言侧 ACE AV 车道）。
//!
//! 输入 = `tests/fixtures_plan1100/{main,hero,shard,crawler,gate,brink,resources,textkit}.at`：
//! age-examples `ea0fc59` `games/platformer-2d/src/*.at` 的 AGE 标准方言迁移
//! 闭包（逐行映射与原 SHA256 见计划 §9 T-01/T-02；`resources` 正文逐字等于
//! 原源、`textkit` 仅两个 `fn` 提升为 `pub fn`）。
//!
//! DEC-1100-01（用户裁定）= A 有界交付：本文件钉住 AV 车道上**实际可交**的
//! G2 行——根回合状态机（G2-06）、HUD 文本随回合变化（G2-09 的文本面）、Hero
//! Tick 的跳闸/朝向/姿态（G2-02/08 的纯逻辑面）、场景行冻结值，以及"改实现
//! 必红"的判别力负控。含 `emit` 的 relay handler（Shard/Gate/Brink/Crawler）
//! 在场景重放车道无宿主 ⇒ 定向派发具名拒（如实负控，不造绿）。位移/巡逻/
//! 相机/音频/触发/Enter 新 Run 在受检前门外，具名 pending 于计划 §9。
use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::{observe_age_package, ObservedAgeComponent, ObservedAgePackage};
use ace_core::atom_text::Span;
use ace_core::source::age_component::{ComponentScenario, InitialValue, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const MAIN: &str = include_str!("../fixtures_plan1100/main.at");
const HERO: &str = include_str!("../fixtures_plan1100/hero.at");
const SHARD: &str = include_str!("../fixtures_plan1100/shard.at");
const CRAWLER: &str = include_str!("../fixtures_plan1100/crawler.at");
const GATE: &str = include_str!("../fixtures_plan1100/gate.at");
const BRINK: &str = include_str!("../fixtures_plan1100/brink.at");
const RESOURCES: &str = include_str!("../fixtures_plan1100/resources.at");
const TEXTKIT: &str = include_str!("../fixtures_plan1100/textkit.at");

/// 场景实例数：原关卡恰三个同定义 Shard 实例（包面的实例数对所有组件一致）。
const INSTANCES: usize = 3;

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

/// 闭包；`main`/`hero` 可替换为变异源（其余模块逐字不变）。
fn modules(main: &str, hero: &str) -> Vec<PackageModuleInput> {
    vec![
        input("main", main),
        input("hero", hero),
        input("shard", SHARD),
        input("crawler", CRAWLER),
        input("gate", GATE),
        input("brink", BRINK),
        input("resources", RESOURCES),
        input("textkit", TEXTKIT),
    ]
}

fn diags(ds: &[ace_core::atom_text::Diagnostic]) -> String {
    ds.iter()
        .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
        .collect::<Vec<_>>()
        .join("; ")
}

fn try_compile(
    main: &str,
    hero: &str,
    ops: Vec<ScenarioOp>,
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_with_scenario(
        &modules(main, hero),
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: INSTANCES,
            ops,
        },
    )
}

fn compile(main: &str, hero: &str, ops: Vec<ScenarioOp>) -> AgePackageCompilation {
    try_compile(main, hero, ops).unwrap_or_else(|ds| panic!("closure rejected: {}", diags(&ds)))
}

fn observe(main: &str, hero: &str, ops: Vec<ScenarioOp>) -> ObservedAgePackage {
    let c = compile(main, hero, ops);
    observe_age_package(&c, INSTANCES).expect("platformer-2d package observes")
}

fn node_index(c: &AgePackageCompilation, name: &str) -> usize {
    c.description
        .components
        .iter()
        .position(|x| x.name == name)
        .unwrap_or_else(|| panic!("component {name} missing"))
}

fn anchor(src: &str, needle: &str) -> Span {
    let start = src.find(needle).expect("anchor present");
    Span {
        start,
        end: start + needle.len(),
    }
}

/// 向 `node` 的 `instance` 定向派发带载荷消息。
fn send(
    node: usize,
    instance: usize,
    msg: &str,
    payload: i64,
    src: &str,
    needle: &str,
) -> ScenarioOp {
    ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::send_args_from_values(
            instance,
            msg,
            &[InitialValue::Int(payload)],
            anchor(src, needle),
        )),
    }
}

fn tick(node: usize, instance: usize) -> ScenarioOp {
    ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Tick { instance }),
    }
}

fn comp<'a>(o: &'a ObservedAgePackage, name: &str) -> &'a ObservedAgeComponent {
    o.components
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("{name} observed"))
}

fn decl<'a>(
    c: &'a AgePackageCompilation,
    name: &str,
) -> &'a ace_core::source::age_package::AgePackageComponent {
    c.description
        .components
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("{name} declared"))
}

/// 实例字段真值（按字段名，int/float 统一取 f32 比较）。
fn num(o: &ObservedAgePackage, name: &str, instance: usize, field: &str) -> f32 {
    let v = comp(o, name).instance_scalar_states[instance]
        .iter()
        .find(|(n, _)| n == field)
        .unwrap_or_else(|| panic!("{name}.{field} observed"))
        .1
        .clone();
    match v {
        ComponentFieldValue::Int(i) => i as f32,
        ComponentFieldValue::F32(f) => f,
        other => panic!("{name}.{field} is not numeric: {other:?}"),
    }
}

/// 回合根的 `(state, coins)`——G2-06 的原独立预期：0=Playing/1=Won/2=Failed。
fn round(o: &ObservedAgePackage, instance: usize) -> (i32, i32) {
    (
        num(o, "Game", instance, "state") as i32,
        num(o, "Game", instance, "coins") as i32,
    )
}

fn game_ops(src: &str, msgs: &[(&str, i64)]) -> Vec<ScenarioOp> {
    let c = compile(MAIN, HERO, Vec::new());
    let g = node_index(&c, "Game");
    msgs.iter()
        .map(|(m, p)| send(g, 0, m, *p, src, "Got(int)"))
        .collect()
}

/// 闭包声明事实：六个状态 Node、Game 的双出口、14 场景行声明序、字段/消息面。
#[test]
fn p1100_closure_exports_and_declaration_facts() {
    let c = compile(MAIN, HERO, Vec::new());
    let mut names: Vec<&str> = c
        .description
        .components
        .iter()
        .map(|x| x.name.as_str())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Brink", "Crawler", "Game", "Gate", "Hero", "Shard"],
        "原关卡的六个状态 Node 定义（八实例：Shard 同定义 ×3）"
    );
    let game = decl(&c, "Game");
    let exits: Vec<String> = game.exits.iter().map(|e| format!("{e:?}")).collect();
    assert_eq!(
        exits,
        ["View2d", "View"],
        "Game：2D 场景出口 + HUD 文本出口"
    );
    let rows: Vec<&str> = game.scene.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        rows,
        [
            "shardA", "shardB", "shardC", "hero", "foe", "gate", "brink", "deck1", "deck2",
            "deck3", "ledge", "rimL", "rimR", "cap",
        ],
        "场景 14 行声明序（角色 + 三个晶片 + 敌/门/坑 relay + 七固体）"
    );
    let fields: Vec<&str> = game.fields.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(fields, ["state", "coins"]);
    let msgs: Vec<&str> = game.handler_msgs.iter().map(|s| s.as_str()).collect();
    assert_eq!(msgs, ["Got", "Reached", "Perished"], "根 on 面（块形）");
    assert_eq!(
        game.messages
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Got", "Reached", "Perished"]
    );

    for (name, field, msg) in [
        ("Shard", "present", "Grab"),
        ("Crawler", "live", "Wound"),
        ("Gate", "live", "Touch"),
        ("Brink", "live", "Plummet"),
    ] {
        let d = decl(&c, name);
        assert_eq!(
            d.fields.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            [field],
            "{name} model"
        );
        assert_eq!(
            d.messages
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            [msg],
            "{name} msg"
        );
    }
    let hero = decl(&c, "Hero");
    assert_eq!(
        hero.handler_msgs,
        ["Life.Tick"],
        "Hero 的 Tick handler（指令形）"
    );
    // 资源模块逐字等于原源：17 个具名资源，构造器身份/实参在描述面可读。
    // `mesh2d.circle(0.5)` 此前在 AV 车道被 `age-port.arity` 恒拒（1 个直径对
    // Mesh2D 的 (w,h) 两字段）。本例只核描述面；lowering 修复的**运行**回归由
    // 本文件 9 个走观察面的用例承担（修复前它们全部在 observe 处被拒）。
    assert_eq!(
        c.description.resources.len(),
        17,
        "resources 模块 17 个资源"
    );
    let res = |name: &str| {
        c.description
            .resources
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("resource {name} declared"))
    };
    let circle = res("shard_mesh");
    assert_eq!(circle.port, "Mesh2D");
    assert_eq!(circle.op, "age.mesh2d.circle.v1");
    assert_eq!(circle.arity, 1);
    assert_eq!(
        circle.args,
        [ace_core::source::age_package::AgeResourceArg::Float(0.5)]
    );
    let quad = res("deck_mesh");
    assert_eq!(quad.op, "age.mesh2d.quad.v1");
    assert_eq!(
        quad.args,
        [
            ace_core::source::age_package::AgeResourceArg::Float(8.0),
            ace_core::source::age_package::AgeResourceArg::Float(1.0),
        ]
    );
}

/// 场景行冻结值：固体尺寸/位置、晶片圆、角色/敌/门/坑行——取原声明处数值
/// （resources 模块 mesh 声明与实例属性）。
#[test]
fn p1100_scene_rows_observe_frozen_level_values() {
    let o = observe(MAIN, HERO, Vec::new());
    let game = comp(&o, "Game");
    let val = |row: &str, attr: &str, component: Option<usize>| -> f32 {
        game.scene_values
            .iter()
            .find(|v| v.row == row && v.attr == attr && v.component == component)
            .map(|v| match v.value {
                ace_av::age_package::SceneObserved::F32(f) => f,
                ref other => panic!("{row}.{attr}{component:?}: {other:?}"),
            })
            .unwrap_or_else(|| panic!("scene value {row}.{attr}{component:?} missing"))
    };
    // 地面三段 [0,8]/[10,18]/[20,30] × y[-1,0]
    for (row, cx, w) in [
        ("deck1", 4.0, 8.0),
        ("deck2", 14.0, 8.0),
        ("deck3", 25.0, 10.0),
    ] {
        assert_eq!(val(row, "position", Some(0)), cx, "{row}.x");
        assert_eq!(val(row, "position", Some(1)), -0.5, "{row}.y");
        assert_eq!(val(row, "size", Some(0)), w, "{row}.w");
        assert_eq!(val(row, "size", Some(1)), 1.0, "{row}.h");
    }
    assert_eq!(val("ledge", "position", Some(0)), 13.5);
    assert_eq!(val("ledge", "size", Some(1)), 0.25, "ledge_mesh 高 0.25");
    assert_eq!(val("rimL", "size", Some(1)), 14.0, "rim_mesh 0.4×14");
    assert_eq!(val("cap", "size", Some(0)), 30.8, "cap_mesh 30.8×0.4");
    assert_eq!(val("shardA", "cx", None), 4.0, "实例属性 cx");
    assert_eq!(val("shardB", "cy", None), 2.25, "实例属性 cy");
    assert_eq!(val("shardC", "cx", None), 24.0);
    assert_eq!(val("hero", "bx", None), 2.0, "出生点 (2,1)");
    assert_eq!(val("gate", "gx", None), 28.0);
    assert_eq!(val("brink", "zy", None), -3.25);
    let shard = comp(&o, "Shard");
    let disc = |attr: &str, component: Option<usize>| -> f32 {
        shard
            .scene_values
            .iter()
            .find(|v| v.row == "disc" && v.attr == attr && v.component == component)
            .map(|v| match v.value {
                ace_av::age_package::SceneObserved::F32(f) => f,
                ref other => panic!("disc.{attr}: {other:?}"),
            })
            .unwrap_or_else(|| panic!("disc.{attr} missing"))
    };
    // 原引擎 `mesh2d.circle(diameter)`（node2d-pilot `load.rs`）：0.5 是直径，
    // 不是关卡 `shard_radius`（那是触发半径）。
    assert_eq!(disc("diameter", None), 0.5, "mesh2d.circle(0.5) 的直径");
    assert_eq!(disc("position", Some(0)), 4.0);
}

/// 根回合状态机·胜路线（G2-06）：集齐三枚抵门 ⇒ Won；未齐（两枚/零枚）先
/// 到门不获胜——原 unmet-goal 规则。
#[test]
fn p1100_root_round_win_requires_all_shards() {
    // 初局
    assert_eq!(round(&observe(MAIN, HERO, Vec::new()), 0), (0, 0));
    // 集齐三枚 + 抵门 ⇒ Won
    let o = observe(
        MAIN,
        HERO,
        game_ops(MAIN, &[("Got", 1), ("Got", 1), ("Got", 1), ("Reached", 1)]),
    );
    assert_eq!(round(&o, 0), (1, 3), "三币 + 抵门 ⇒ Won");
    // 未齐先到门：不胜
    let o = observe(
        MAIN,
        HERO,
        game_ops(MAIN, &[("Got", 1), ("Got", 1), ("Reached", 1)]),
    );
    assert_eq!(round(&o, 0), (0, 2), "两币抵门不获胜（原 unmet-goal 规则）");
    // 零币抵门：不胜
    let o = observe(MAIN, HERO, game_ops(MAIN, &[("Reached", 1)]));
    assert_eq!(round(&o, 0), (0, 0));
}

/// 根回合状态机·败线与终局冻结（G2-06）：危险 ⇒ Failed；Won 后 Perished
/// 不改局（计数仍随事件走）；Failed 后集齐抵门也不获胜；同定义其它实例隔离。
#[test]
fn p1100_root_round_fail_and_endstate_freeze() {
    // 危险 ⇒ Failed
    let o = observe(MAIN, HERO, game_ops(MAIN, &[("Perished", 1)]));
    assert_eq!(round(&o, 0), (2, 0), "敌触/坠落 ⇒ Failed");
    // Won 冻结：终局后 Perished 不改局，计数仍随事件走
    let o = observe(
        MAIN,
        HERO,
        game_ops(
            MAIN,
            &[
                ("Got", 1),
                ("Got", 1),
                ("Got", 1),
                ("Reached", 1),
                ("Perished", 1),
                ("Got", 1),
            ],
        ),
    );
    assert_eq!(round(&o, 0), (1, 4), "Won 后 Perished 不改局");
    // Failed 冻结 + 实例隔离（同定义 Game 的其它实例不随实例 0 的轨迹走）
    let o = observe(
        MAIN,
        HERO,
        game_ops(
            MAIN,
            &[
                ("Perished", 1),
                ("Got", 1),
                ("Got", 1),
                ("Got", 1),
                ("Reached", 1),
            ],
        ),
    );
    assert_eq!(round(&o, 0), (2, 3), "Failed 后集齐抵门也不获胜");
    assert_eq!(round(&o, 1), (0, 0), "实例 1 未被定向派发");
    assert_eq!(round(&o, 2), (0, 0));
}

/// Shard 的一次性收集状态在 AV 观察面**不可派发**（如实负控）：`Grab` handler
/// 带 `emit .Got(1)`（宿主通道通知），场景重放车道无宿主 ⇒ 定向派发具名拒
/// `component-unsupported`（零效果，不跑部分体、不丢通知）。未派发时三个同
/// 定义实例各自独立持有 `present = 1`。
#[test]
fn p1100_shard_instances_isolated_and_grab_is_named_rejected() {
    let c = compile(MAIN, HERO, Vec::new());
    let shard = node_index(&c, "Shard");
    let grab = |i: usize| send(shard, i, "Grab", 1, SHARD, "Grab(int)");
    match try_compile(MAIN, HERO, vec![grab(0)]) {
        Ok(_) => panic!("dispatching a handler that emits must not run on the replay lane"),
        Err(ds) => assert!(
            ds.iter()
                .any(|d| d.code == "source.age.component-unsupported"),
            "具名诊断: {}",
            diags(&ds)
        ),
    }
    let o = observe(MAIN, HERO, Vec::new());
    for i in 0..INSTANCES {
        assert_eq!(num(&o, "Shard", i, "present"), 1.0, "shard 实例 {i} 未收集");
        assert_eq!(comp(&o, "Shard").instance_texts[i], ["1"]);
    }
}

/// relay 链在 AV 观察面**不可派发**（如实负控）：Gate `Touch`、Brink `Plummet`、
/// Crawler `Wound` 的 handler 都以 `emit` 向根通知——场景重放车道无宿主，
/// 定向派发必须具名拒（不静默吞掉通知），根状态不推进。relay 的运行真值归
/// 宿主车道（具名 pending，见计划 §9）。
#[test]
fn p1100_relay_handlers_are_named_rejected_without_host() {
    let c = compile(MAIN, HERO, Vec::new());
    for (name, msg, src, needle) in [
        ("Gate", "Touch", GATE, "Touch(int)"),
        ("Brink", "Plummet", BRINK, "Plummet(int)"),
        ("Crawler", "Wound", CRAWLER, "Wound(int)"),
    ] {
        let node = node_index(&c, name);
        match try_compile(MAIN, HERO, vec![send(node, 0, msg, 1, src, needle)]) {
            Ok(_) => panic!("{name} `{msg}` emits and must not run on the replay lane"),
            Err(ds) => {
                assert!(
                    ds.iter()
                        .any(|d| d.code == "source.age.component-unsupported"),
                    "{name}: 具名诊断: {}",
                    diags(&ds)
                );
            }
        }
    }
    // 未派发：根停在初局
    assert_eq!(round(&observe(MAIN, HERO, Vec::new()), 0), (0, 0));
}

/// HUD 文本随回合变化（G2-09 的文本面）：`n/3` 金币字形与终局相位字形。
#[test]
fn p1100_hud_text_follows_round() {
    let texts = |o: &ObservedAgePackage| comp(o, "Game").instance_texts[0].clone();
    assert_eq!(
        texts(&observe(MAIN, HERO, Vec::new())),
        ["0", "Playing"],
        "初局 HUD"
    );
    assert_eq!(
        texts(&observe(
            MAIN,
            HERO,
            game_ops(MAIN, &[("Got", 1), ("Got", 1)])
        )),
        ["2", "Playing"]
    );
    assert_eq!(
        texts(&observe(
            MAIN,
            HERO,
            game_ops(MAIN, &[("Got", 1), ("Got", 1), ("Got", 1), ("Reached", 1)])
        )),
        ["3", "Won"]
    );
    assert_eq!(
        texts(&observe(MAIN, HERO, game_ops(MAIN, &[("Perished", 1)]))),
        ["0", "Failed"]
    );
}

/// Hero Tick 的跳闸与姿态（G2-02 单跳闸、G2-08 帧的纯逻辑面）。输入字经
/// `snap` 字段初值替代（输入快照服务在受检前门外）：held L=bit0、held R=bit1、
/// pressed Jump=bit8。
#[test]
fn p1100_hero_tick_jump_gate_and_pose() {
    let c0 = compile(MAIN, HERO, Vec::new());
    let hero = node_index(&c0, "Hero");
    let run = |snap: i32, grounded: i32, vy: &str| -> (f32, f32, f32, f32) {
        let src = HERO
            .replacen("snap int = 0", &format!("snap int = {snap}"), 1)
            .replacen("grounded int = 0", &format!("grounded int = {grounded}"), 1)
            .replacen("vy float = 0.0", &format!("vy float = {vy}"), 1);
        assert_ne!(src, HERO, "variant must change the source");
        let o = observe(&MAIN, &src, vec![tick(hero, 0)]);
        (
            num(&o, "Hero", 0, "vy"),
            num(&o, "Hero", 0, "grounded"),
            num(&o, "Hero", 0, "pose"),
            num(&o, "Hero", 0, "snap"),
        )
    };
    // 静止站立：idle(0)
    assert_eq!(run(0, 1, "0.0"), (0.0, 1.0, 0.0, 0.0));
    // 接地 + 按跳（bit8）：vy = 8.0（单跳）
    assert_eq!(run(256, 1, "0.0"), (8.0, 1.0, 0.0, 256.0));
    // 空中再按跳：无二跳（vy 保持）
    assert_eq!(run(256, 0, "0.0"), (0.0, 0.0, 3.0, 256.0));
    // 空中上升：rise(2)；下落：fall(3)
    assert_eq!(run(0, 0, "3.0"), (3.0, 0.0, 2.0, 0.0));
    assert_eq!(run(0, 0, "-3.0"), (-3.0, 0.0, 3.0, 0.0));
}

/// Hero Tick 的朝向（G2-08 朝向的纯逻辑面）：右走 ⇒ facing 1，左走 ⇒ -1；
/// 接地行走 ⇒ run(1)。
#[test]
fn p1100_hero_tick_facing_follows_input() {
    let c0 = compile(MAIN, HERO, Vec::new());
    let hero = node_index(&c0, "Hero");
    let run = |snap: i32| -> (f32, f32) {
        let src = HERO
            .replacen("snap int = 0", &format!("snap int = {snap}"), 1)
            .replacen("grounded int = 0", "grounded int = 1", 1);
        assert_ne!(src, HERO, "variant must change the source");
        let o = observe(&MAIN, &src, vec![tick(hero, 0)]);
        (num(&o, "Hero", 0, "pose"), num(&o, "Hero", 0, "facing"))
    };
    assert_eq!(run(2), (1.0, 1.0), "右走（bit1）：run，朝右");
    assert_eq!(run(1), (1.0, -1.0), "左走（bit0）：run，朝左");
}

/// 判别力负控：原 oracle 能区分错实现——
/// * `winatfirst`（原 verify_game2d 变异）：拾取即置 Won ⇒ 未齐抵门的
///   "不胜" 预期必红；
/// * `misscoin`（原变异）：Shard 不再 relay ⇒ coins 停 0；
/// * 姿态阈值反向 ⇒ rise/fall 对调。
#[test]
fn p1100_named_mutations_break_original_oracle() {
    // winatfirst
    let mutated = MAIN.replace(
        "            coins = coins + 1\n        }\n        .Reached(ph) -> {",
        "            coins = coins + 1\n            state = 1\n        }\n        .Reached(ph) -> {",
    );
    assert_ne!(mutated, MAIN, "winatfirst must change the source");
    let o = observe(
        &mutated,
        HERO,
        game_ops(&mutated, &[("Got", 1), ("Got", 1), ("Reached", 1)]),
    );
    assert_eq!(round(&o, 0), (1, 2), "原 '两币抵门不获胜' oracle 必红");

    // misscoin
    let mutated_shard = SHARD.replace("                emit .Got(1)\n", "");
    assert_ne!(mutated_shard, SHARD, "misscoin must change the source");
    let mods = vec![
        input("main", MAIN),
        input("hero", HERO),
        input("shard", &mutated_shard),
        input("crawler", CRAWLER),
        input("gate", GATE),
        input("brink", BRINK),
        input("resources", RESOURCES),
        input("textkit", TEXTKIT),
    ];
    let c0 = compile_age_package_with_scenario(
        &mods,
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: INSTANCES,
            ops: Vec::new(),
        },
    )
    .unwrap_or_else(|ds| panic!("misscoin compiles: {}", diags(&ds)));
    let shard = node_index(&c0, "Shard");
    let c = compile_age_package_with_scenario(
        &mods,
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: INSTANCES,
            ops: vec![
                send(shard, 0, "Grab", 1, &mutated_shard, "Grab(int)"),
                send(shard, 1, "Grab", 1, &mutated_shard, "Grab(int)"),
            ],
        },
    )
    .unwrap_or_else(|ds| panic!("misscoin dispatches: {}", diags(&ds)));
    let o = observe_age_package(&c, INSTANCES).expect("observe");
    assert_eq!(round(&o, 0), (0, 0), "原 '收集 ⇒ coins=2' oracle 必红");

    // 姿态阈值反向：空中上升（vy=3）被判成 fall
    let mutated_hero = HERO.replace("    if vy > 0.0 {", "    if vy < 0.0 {");
    assert_ne!(mutated_hero, HERO);
    let c0 = compile(MAIN, &mutated_hero, Vec::new());
    let hero = node_index(&c0, "Hero");
    let src = mutated_hero.replacen("vy float = 0.0", "vy float = 3.0", 1);
    let o = observe(&MAIN, &src, vec![tick(hero, 0)]);
    assert_eq!(num(&o, "Hero", 0, "pose"), 3.0, "原 rise(2) oracle 必红");
}

/// 原方言具名拒（负控）：未迁移的原构造不被受检前门静默接纳——迁移不是
/// "任意源都能开"。
#[test]
fn p1100_original_dialect_is_named_rejected() {
    // 原 `model { var state = 0 }`
    let legacy = MAIN.replace(
        "        state int = 0\n        coins int = 0",
        "        var state = 0\n        var coins = 0",
    );
    assert_ne!(legacy, MAIN);
    match try_compile(&legacy, HERO, Vec::new()) {
        Ok(_) => panic!("legacy `var` model must be rejected"),
        Err(ds) => assert!(
            ds.iter()
                .any(|d| d.code == "source.undefined" && (d.message.contains("state") || d.message.contains("coins"))),
            "具名绑定拒绝: {}",
            diags(&ds)
        ),
    }
    // 原 `character2d form { … }`
    let legacy_hero = HERO.replace("        shape2d form {", "        character2d form {");
    assert_ne!(legacy_hero, HERO);
    match try_compile(MAIN, &legacy_hero, Vec::new()) {
        Ok(_) => panic!("`character2d` must be rejected"),
        Err(ds) => assert!(
            ds.iter().any(|d| d.code == "source.age.scene-element"),
            "具名场景元素诊断: {}",
            diags(&ds)
        ),
    }
}
