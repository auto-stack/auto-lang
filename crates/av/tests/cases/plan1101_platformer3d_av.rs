//! PLAN-1101（T-02/T-03）platformer-3d 的 **AV 观察格**（语言侧 ACE AV 车道）。
//!
//! 输入 = `tests/fixtures_plan1101/{main,player,coin,boundary,hudmap}.at`：
//! age-examples `ea0fc59` `games/platformer-3d/src/*.at` 的 AGE 标准方言迁移
//! 闭包（逐行映射与原 SHA256 见计划 §9 T-01/T-02 收据）。
//!
//! 本文件钉住 AV 车道上**实际可交**的 G3 行：根回合状态机（`taken==3` 胜闸、
//! 危险/坑败线、终局冻结；G3-04/05）、HUD 文本随回合变化（G3-08 的文本面，
//! helper 体逐字取原 `hudmap.at`）、Player Tick 的跳闸/重力步/对角归一/朝向/
//! clip 选择（G3-01/02/07 的纯逻辑面）、Coin 的 `alive` 标志（G3-04）、场景行
//! 冻结值（G3-03 的静态几何），以及"改实现必红"的判别力负控。相机环绕/缩放、
//! 位移与接地服务、触发快照、对象销毁、GLB 纹理与动画、音频、Enter 新局、
//! 父 → 子实例调用在受检前门外，具名 pending 于计划 §9。
//!
//! 有界形态（计划 §10 DEC-1101-01 的选项 A）为 agent 默认、未获用户裁定；
//! 本文件不得读作完整 G3-01..08 的 AV 接管。
use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::SceneObserved;
use ace_av::age_package::{observe_age_package, ObservedAgeComponent, ObservedAgePackage};
use ace_core::atom_text::Span;
use ace_core::source::age_component::{ComponentScenario, InitialValue, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_with_scenario, AgePackageCompilation};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const MAIN: &str = include_str!("../fixtures_plan1101/main.at");
const PLAYER: &str = include_str!("../fixtures_plan1101/player.at");
const COIN: &str = include_str!("../fixtures_plan1101/coin.at");
const BOUNDARY: &str = include_str!("../fixtures_plan1101/boundary.at");
const HUDMAP: &str = include_str!("../fixtures_plan1101/hudmap.at");

/// 场景实例数：原关卡恰三个同定义 Coin（包面的实例数对所有组件一致）。
const INSTANCES: usize = 3;

/// 冻结关卡常量（age-examples `games/platformer-3d/src/assets/level.json`）。
const DT: f32 = 0.016_666_668;
const SPEED: f32 = 4.0;
const SPEED_DIAG: f32 = 2.828_427_12;
const JUMP: f32 = 8.0;
const GRAVITY: f32 = 20.0;
const DEG: f32 = 0.017_453_292_52;

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

/// 闭包；任一模块可替换为变异源（其余模块逐字不变）。
fn modules(main: &str, player: &str, coin: &str, hudmap: &str) -> Vec<PackageModuleInput> {
    vec![
        input("main", main),
        input("player", player),
        input("coin", coin),
        input("boundary", BOUNDARY),
        input("hudmap", hudmap),
    ]
}

fn diags(ds: &[ace_core::atom_text::Diagnostic]) -> String {
    ds.iter()
        .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
        .collect::<Vec<_>>()
        .join("; ")
}

#[allow(clippy::too_many_arguments)]
fn try_compile(
    main: &str,
    player: &str,
    coin: &str,
    hudmap: &str,
    ops: Vec<ScenarioOp>,
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_with_scenario(
        &modules(main, player, coin, hudmap),
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: INSTANCES,
            ops,
        },
    )
}

fn compile(
    main: &str,
    player: &str,
    coin: &str,
    hudmap: &str,
    ops: Vec<ScenarioOp>,
) -> AgePackageCompilation {
    try_compile(main, player, coin, hudmap, ops)
        .unwrap_or_else(|ds| panic!("closure rejected: {}", diags(&ds)))
}

fn observe(
    main: &str,
    player: &str,
    coin: &str,
    hudmap: &str,
    ops: Vec<ScenarioOp>,
) -> ObservedAgePackage {
    let c = compile(main, player, coin, hudmap, ops);
    observe_age_package(&c, INSTANCES).expect("platformer-3d package observes")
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

/// 向 `node` 的 `instance` 定向派发带 int 载荷消息。
fn send_args(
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

/// 向 `node` 的 `instance` 定向派发无载荷消息。
fn send_unit(node: usize, instance: usize, msg: &str) -> ScenarioOp {
    ScenarioOp::ForNode {
        node,
        op: Box::new(ScenarioOp::Send {
            instance,
            msg: msg.into(),
        }),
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

/// 实例字段真值（按字段名，int/float 统一取 f32）。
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

/// 回合根的 `(status, taken)`——G3-04/05 的原独立预期：0=Playing/1=Won/2=Failed。
fn round(o: &ObservedAgePackage, instance: usize) -> (i32, i32) {
    (
        num(o, "Game", instance, "status") as i32,
        num(o, "Game", instance, "taken") as i32,
    )
}

/// 原触发序（`triggers { ca_hit, cb_hit, cc_hit, hazard_hit, goal_hit,
/// void1_hit, void2_hit }`）上的定向事件序列。
fn game_ops(main: &str, pairs: &[i64]) -> Vec<ScenarioOp> {
    let c = compile(main, PLAYER, COIN, HUDMAP, Vec::new());
    let g = node_index(&c, "Game");
    pairs
        .iter()
        .map(|p| send_args(g, 0, "Trigger", *p, main, "Trigger(int)"))
        .collect()
}

/// 场景属性真值（F32 分量）。
fn scene_f32(c: &ObservedAgeComponent, row: &str, attr: &str, component: Option<usize>) -> f32 {
    c.scene_values
        .iter()
        .find(|v| v.row == row && v.attr == attr && v.component == component)
        .map(|v| match v.value {
            SceneObserved::F32(f) => f,
            ref other => panic!("{row}.{attr}{component:?}: {other:?}"),
        })
        .unwrap_or_else(|| panic!("scene value {row}.{attr}{component:?} missing"))
}

fn scene_bool(c: &ObservedAgeComponent, row: &str, component: Option<usize>) -> bool {
    c.scene_values
        .iter()
        .find(|v| v.row == row && v.attr == "visible" && v.component == component)
        .map(|v| match v.value {
            SceneObserved::Bool(b) => b,
            ref other => panic!("{row}.visible{component:?}: {other:?}"),
        })
        .unwrap_or_else(|| panic!("scene value {row}.visible{component:?} missing"))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4 * b.abs().max(1.0)
}

/// Player Tick 一次后的字段快照；输入/服务字以 model 字段初值替代（同 1100
/// `snap` 先例）；全默认输入的变体与夹具源相同。
#[allow(clippy::too_many_arguments)]
fn player_tick(
    jump: i32,
    grounded: i32,
    vy: &str,
    mx: i32,
    mz: i32,
    cam_yaw: &str,
    support: i32,
    was_air: i32,
    yaw: &str,
    player: &str,
) -> [f32; 9] {
    let src = player
        .replacen("jump int = 0", &format!("jump int = {jump}"), 1)
        .replacen("grounded int = 1", &format!("grounded int = {grounded}"), 1)
        .replacen("vy float = 0.0", &format!("vy float = {vy}"), 1)
        .replacen("mx int = 0", &format!("mx int = {mx}"), 1)
        .replacen("mz int = 0", &format!("mz int = {mz}"), 1)
        .replacen(
            "cam_yaw float = 0.0",
            &format!("cam_yaw float = {cam_yaw}"),
            1,
        )
        .replacen("support int = 1", &format!("support int = {support}"), 1)
        .replacen("was_air int = 0", &format!("was_air int = {was_air}"), 1)
        .replacen("yaw float = 0.0", &format!("yaw float = {yaw}"), 1);
    let c0 = compile(MAIN, &src, COIN, HUDMAP, Vec::new());
    let hero = node_index(&c0, "Player");
    let o = observe(MAIN, &src, COIN, HUDMAP, vec![tick(hero, 0)]);
    [
        num(&o, "Player", 0, "vy"),
        num(&o, "Player", 0, "grounded"),
        num(&o, "Player", 0, "was_air"),
        num(&o, "Player", 0, "moving"),
        num(&o, "Player", 0, "speed"),
        num(&o, "Player", 0, "yaw"),
        num(&o, "Player", 0, "clip"),
        num(&o, "Player", 0, "phase"),
        num(&o, "Player", 0, "ended"),
    ]
}

/// 闭包声明事实：六个 Node 定义、Game 的双出口、八条场景行声明序、字段/消息面。
#[test]
fn p1101_closure_exports_and_declaration_facts() {
    let c = compile(MAIN, PLAYER, COIN, HUDMAP, Vec::new());
    let mut names: Vec<&str> = c
        .description
        .components
        .iter()
        .map(|x| x.name.as_str())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Boundary", "Coin", "Game", "Marker", "Platform", "Player"],
        "原工程的 Node 定义（八个状态实例里的 Game + Player + 3×Coin + Boundary；Hazard/Goal 仅含服务调用或 GLB，未迁）"
    );
    let game = decl(&c, "Game");
    let exits: Vec<String> = game.exits.iter().map(|e| format!("{e:?}")).collect();
    assert_eq!(
        exits,
        ["View3d", "View"],
        "Game：3D 场景出口 + HUD 文本出口"
    );
    let rows: Vec<&str> = game.scene.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        rows,
        ["hero", "p1", "p2", "p3", "ca", "cb", "cc", "voidz"],
        "场景八行声明序（角色 + 三平台 + 三币 + 坑体积）"
    );
    let fields: Vec<&str> = game.fields.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(fields, ["taken", "status", "b1", "b2", "b3", "bn"]);
    let msgs: Vec<&str> = game.handler_msgs.iter().map(|s| s.as_str()).collect();
    assert_eq!(msgs, ["Trigger"], "根 on 面（块形，载荷 = 原触发序）");
    assert_eq!(
        game.messages
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Trigger"]
    );

    let player = decl(&c, "Player");
    assert_eq!(
        player
            .messages
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Move", "Frozen", "Ended"],
        "Player msg 面（逐字原源）"
    );
    assert_eq!(
        player.handler_msgs,
        ["Frozen", "Ended", "Life.Tick"],
        "Player 的 Frozen/Ended 与 Tick handler（指令形）"
    );
    assert_eq!(
        player
            .params
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        Vec::<&str>::new(),
        "Player 无参数"
    );

    let coin = decl(&c, "Coin");
    assert_eq!(
        coin.fields
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["alive"],
        "Coin model"
    );
    assert_eq!(
        coin.messages
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Hit"],
        "Coin msg"
    );
    for (name, ty) in [("px", "float"), ("py", "float"), ("pz", "float")] {
        assert!(
            coin.params.iter().any(|(n, t)| n == name && t == ty),
            "Coin 参数 {name}: {ty}（实际 {:?}）",
            coin.params
        );
    }
    // 资源模块未迁：四个 GLB 构造器（animated3d/textured3d）在受检前门外。
    assert!(
        c.description.resources.is_empty(),
        "迁移闭包不携带资源声明（GLB pending）：{:?}",
        c.description.resources
    );
}

/// 场景行冻结值（G3-03 的静态几何面）：三块平台的中心、三币的位置、坑体积、
/// Marker——逐值取原 `level.json` / 原 `main.at` 声明。
#[test]
fn p1101_scene_rows_observe_frozen_level_values() {
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, Vec::new());
    let game = comp(&o, "Game");
    // 平台 [0,8]/[10,18]/[20,28] × y[-1,0] × z[0,8]：中心 (4,-0.5,4)/(14,-0.5,4)/(24,-0.5,4)
    for (row, cx) in [("p1", 4.0), ("p2", 14.0), ("p3", 24.0)] {
        assert_eq!(scene_f32(game, row, "cx", None), cx, "{row}.cx");
        assert_eq!(scene_f32(game, row, "cz", None), 4.0, "{row}.cz");
    }
    // 三币 (4,1,4)/(12,1,2)/(24,1,4)
    for (row, x, z) in [("ca", 4.0, 4.0), ("cb", 12.0, 2.0), ("cc", 24.0, 4.0)] {
        assert_eq!(scene_f32(game, row, "px", None), x, "{row}.px");
        assert_eq!(scene_f32(game, row, "py", None), 1.0, "{row}.py");
        assert_eq!(scene_f32(game, row, "pz", None), z, "{row}.pz");
    }
    // 叶的冻结值：平台碰撞体积（原 8×1×8 AABB 的半尺度 (4,1,4)，位置取首实例
    // p1 的声明值——点前缀动态绑定在受检前门外）、坑体积占位、Marker，均不可见。
    let leaf = |name: &str, row: &str, position: [f32; 3], scale: [f32; 3]| {
        let c = comp(&o, name);
        for (axis, want) in position.into_iter().enumerate() {
            assert_eq!(
                scene_f32(c, row, "position", Some(axis)),
                want,
                "{name}.{row}.position[{axis}]"
            );
        }
        for (axis, want) in scale.into_iter().enumerate() {
            assert_eq!(
                scene_f32(c, row, "scale", Some(axis)),
                want,
                "{name}.{row}.scale[{axis}]"
            );
        }
        assert!(!scene_bool(c, row, None), "{name}.{row} 不可见");
    };
    // 三个 Platform 实例共用同一个 deck 叶值 (4,-0.5,4)（首实例 p1 的声明值）；
    // p2/p3 的位置只经上面的实例属性 cx/cz 可见——叶的点前缀动态绑定在受检前门外。
    leaf("Platform", "deck", [4.0, -0.5, 4.0], [4.0, 1.0, 4.0]);
    leaf("Boundary", "pit", [14.0, -3.5, 4.0], [16.0, 1.0, 6.0]);
    leaf("Marker", "mark", [-30.0, 1.0, -30.0], [0.35, 0.08, 0.35]);
}

/// 根回合状态机·胜路线（G3-04/05）：集齐三币抵终点 ⇒ Won；未齐（两币/零币/
/// 先到终点再集齐）不获胜——原 unmet-goal 规则。
#[test]
fn p1101_root_trigger_win_requires_all_coins() {
    // 初局
    assert_eq!(
        round(&observe(MAIN, PLAYER, COIN, HUDMAP, Vec::new()), 0),
        (0, 0)
    );
    // 集齐三币 + 抵终点 ⇒ Won
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[0, 1, 2, 4]));
    assert_eq!(round(&o, 0), (1, 3), "三币 + 抵终点 ⇒ Won");
    // 未齐先到终点：不胜
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[0, 1, 4]));
    assert_eq!(
        round(&o, 0),
        (0, 2),
        "两币抵终点不获胜（原 unmet-goal 规则）"
    );
}

/// 根回合状态机·早到终点（G3-04 的反例行）：零币抵终点不胜；先到终点（未齐）
/// 后集齐也不胜——终点只在触发当刻按 `taken` 门控，须再抵一次。
#[test]
fn p1101_root_trigger_early_goal_never_wins() {
    // 零币抵终点：不胜
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[4]));
    assert_eq!(round(&o, 0), (0, 0));
    // 先到终点（未齐）、后集齐：不获胜
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[4, 0, 1, 2]));
    assert_eq!(round(&o, 0), (0, 3), "早到终点后集齐仍须再抵终点");
    // 同币重复触发按原 `nodespawn` 反例的计数面：根每次触发都 +1（真销毁在
    // 对象服务里，受检前门外）——迁移闭包不冒充"一次性"。
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[0, 0]));
    assert_eq!(
        round(&o, 0),
        (0, 2),
        "重复触发同一币：根计数照加（销毁 pending）"
    );
}

/// 根回合状态机·败线（G3-05）：危险区、两个坑 ⇒ Failed。
#[test]
fn p1101_root_trigger_fail_routes() {
    let fail = |pair: i64| {
        round(
            &observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[pair])),
            0,
        )
    };
    assert_eq!(fail(3), (2, 0), "危险区 ⇒ Failed");
    assert_eq!(fail(5), (2, 0), "坑 1 ⇒ Failed");
    assert_eq!(fail(6), (2, 0), "坑 2 ⇒ Failed");
}

/// 根的命中标志随每次触发重置（原快照消费的 `b1/b2/b3/bn` 面）：命中币 ⇒
/// 对应标志与计数置位；末次为坑 ⇒ 标志归零、bn 不累计。
#[test]
fn p1101_root_hit_flags_follow_each_trigger() {
    let flags = |pairs: &[i64]| {
        let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, pairs));
        [
            num(&o, "Game", 0, "b1"),
            num(&o, "Game", 0, "b2"),
            num(&o, "Game", 0, "b3"),
            num(&o, "Game", 0, "bn"),
        ]
    };
    assert_eq!(flags(&[1]), [0.0, 1.0, 0.0, 1.0], "命中币 2 ⇒ b2、bn");
    assert_eq!(flags(&[2]), [0.0, 0.0, 1.0, 1.0], "命中币 3 ⇒ b3、bn");
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[0, 5]));
    assert_eq!(flags(&[0, 5]), [0.0; 4], "末次为坑 ⇒ 标志归零");
    assert_eq!(round(&o, 0), (2, 1), "坑之前的币仍计入");
}

/// 根回合状态机·终局冻结（G3-05）：终局后任何触发都不改局（原
/// `if .status != 0 { return 0 }` 先于计数）；同定义其它实例隔离。
#[test]
fn p1101_root_trigger_endstate_freeze() {
    // Won 冻结：终局后危险触发不改局、计数不增
    let o = observe(
        MAIN,
        PLAYER,
        COIN,
        HUDMAP,
        game_ops(MAIN, &[0, 1, 2, 4, 3, 0]),
    );
    assert_eq!(round(&o, 0), (1, 3), "Won 后触发不改局");
    // Failed 冻结：终局后集齐抵终点也不获胜
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[3, 0, 1, 2, 4]));
    assert_eq!(round(&o, 0), (2, 0), "Failed 后集齐抵终点也不获胜");
    // Failed 后的币：不计数、命中标志不置位（门只认 status == 0，不是「非 Won」）
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[3, 0]));
    assert_eq!(round(&o, 0), (2, 0), "Failed 后的币不计数");
    for flag in ["b1", "b2", "b3", "bn"] {
        assert_eq!(num(&o, "Game", 0, flag), 0.0, "Failed 后 {flag} 不置位");
    }
    // 实例隔离（同定义 Game 的其它实例不随实例 0 的轨迹走）
    assert_eq!(round(&o, 1), (0, 0));
    assert_eq!(round(&o, 2), (0, 0));
}

/// Coin 的 `Hit`（G3-04 的币隐藏标志面）：定向派发后 `alive` 清零、同定义
/// 其它实例不受影响；重复 `Hit` 幂等。
#[test]
fn p1101_coin_hit_clears_alive_per_instance() {
    let c0 = compile(MAIN, PLAYER, COIN, HUDMAP, Vec::new());
    let coin = node_index(&c0, "Coin");
    let o = observe(MAIN, PLAYER, COIN, HUDMAP, vec![send_unit(coin, 0, "Hit")]);
    assert_eq!(num(&o, "Coin", 0, "alive"), 0.0, "命中币隐藏");
    for i in 1..INSTANCES {
        assert_eq!(num(&o, "Coin", i, "alive"), 1.0, "Coin 实例 {i} 未命中");
    }
    let o = observe(
        MAIN,
        PLAYER,
        COIN,
        HUDMAP,
        vec![send_unit(coin, 0, "Hit"), send_unit(coin, 0, "Hit")],
    );
    assert_eq!(num(&o, "Coin", 0, "alive"), 0.0, "重复 Hit 幂等");
}

/// HUD 计数文本随收集变化（G3-08 的文本面）：`n/3`——`count_text` 体逐字取
/// 原 `hudmap.at`。
#[test]
fn p1101_hud_count_text_follows_coins() {
    let texts = |o: &ObservedAgePackage| comp(o, "Game").instance_texts[0].clone();
    assert_eq!(
        texts(&observe(MAIN, PLAYER, COIN, HUDMAP, Vec::new())),
        ["0/3", "Playing"],
        "初局 HUD"
    );
    assert_eq!(
        texts(&observe(
            MAIN,
            PLAYER,
            COIN,
            HUDMAP,
            game_ops(MAIN, &[0, 2])
        )),
        ["2/3", "Playing"]
    );
    assert_eq!(
        texts(&observe(
            MAIN,
            PLAYER,
            COIN,
            HUDMAP,
            game_ops(MAIN, &[0, 1, 2, 4])
        )),
        ["3/3", "Won"]
    );
}

/// HUD 结束态文本随回合变化（G3-08 的文本面）：Playing / Failed——
/// `status_text` 体逐字取原 `hudmap.at`。
#[test]
fn p1101_hud_status_text_follows_endstate() {
    let texts = |o: &ObservedAgePackage| comp(o, "Game").instance_texts[0].clone();
    assert_eq!(
        texts(&observe(MAIN, PLAYER, COIN, HUDMAP, game_ops(MAIN, &[3]))),
        ["0/3", "Failed"]
    );
    assert_eq!(
        texts(&observe(
            MAIN,
            PLAYER,
            COIN,
            HUDMAP,
            game_ops(MAIN, &[0, 5])
        )),
        ["1/3", "Failed"]
    );
}

/// Player Tick 的跳闸与重力步（G3-02 的纯逻辑面）。带载荷 Tick 的 `dt` 取
/// 冻结关卡常量；`support` 替代 `refs.body.grounded(q)`。
#[test]
fn p1101_player_tick_jump_gate_and_gravity() {
    // 接地 + 按跳、本 tick 离地（support=0）：vy = 8 - 20·dt，标记 was_air、clip=jump
    let s = player_tick(1, 1, "0.0", 0, 0, "0.0", 0, 0, "0.0", PLAYER);
    assert!(close(s[0], JUMP - GRAVITY * DT), "vy = {}", s[0]);
    assert_eq!((s[1], s[2], s[6]), (0.0, 1.0, 2.0), "grounded/was_air/clip");
    // 空中再按跳：无二段跳（vy 只走重力）
    let s = player_tick(1, 0, "3.0", 0, 0, "0.0", 0, 1, "0.0", PLAYER);
    assert!(close(s[0], 3.0 - GRAVITY * DT), "vy = {}", s[0]);
}

/// Player Tick 的落地、静止与空中 clip（G3-02/07 的纯逻辑面）：落地 vy 归零、
/// was_air 清；站立 idle 且 phase 前进一个 dt；空中行走仍是 jump clip。
#[test]
fn p1101_player_tick_landing_idle_and_airborne_clip() {
    // 落地（support=1，was_air=1）：vy 归零、was_air 清、clip=idle
    let s = player_tick(0, 0, "-2.0", 0, 0, "0.0", 1, 1, "0.0", PLAYER);
    assert_eq!((s[0], s[1], s[2], s[6]), (0.0, 1.0, 0.0, 0.0));
    // 站立不动（support=1）：vy 保持 0、clip=idle、phase 前进一个 dt
    let s = player_tick(0, 1, "0.0", 0, 0, "0.0", 1, 0, "0.0", PLAYER);
    assert_eq!((s[0], s[1], s[3], s[4], s[6]), (0.0, 1.0, 0.0, SPEED, 0.0));
    assert!(close(s[7], DT), "phase = {}", s[7]);
    // 空中行走（moving=1、grounded=0）：clip 仍是 jump，不是 walk
    let s = player_tick(0, 0, "0.0", 1, 0, "0.0", 0, 1, "0.0", PLAYER);
    assert_eq!((s[3], s[1], s[6]), (1.0, 0.0, 2.0), "moving/grounded/clip");
}

/// Player Tick 的单轴速度与行走 clip（G3-01/07 的纯逻辑面）：右/前单轴
/// speed 4、clip=walk。
#[test]
fn p1101_player_tick_single_axis_speed_and_walk_clip() {
    // 右（mz == 0、mx > 0）
    let s = player_tick(0, 1, "0.0", 1, 0, "0.0", 1, 0, "0.0", PLAYER);
    assert_eq!((s[3], s[4], s[6]), (1.0, SPEED, 1.0), "moving/speed/clip");
    // 前（mx == 0、mz > 0）
    let s = player_tick(0, 1, "0.0", 0, 1, "0.0", 1, 0, "0.0", PLAYER);
    assert_eq!(
        (s[3], s[4], s[6]),
        (1.0, SPEED, 1.0),
        "前：moving/speed/clip"
    );
}

/// Player Tick 的对角归一（G3-01 的纯逻辑面，原反例"对角更快"）：对角
/// speed 2.828——两个方向都归一。
#[test]
fn p1101_player_tick_diagonal_speed_is_normalized() {
    let s = player_tick(0, 1, "0.0", 1, 1, "0.0", 1, 0, "0.0", PLAYER);
    assert_eq!((s[3], s[4], s[6]), (1.0, SPEED_DIAG, 1.0), "右前对角");
    let s = player_tick(0, 1, "0.0", -1, -1, "0.0", 1, 0, "0.0", PLAYER);
    assert_eq!(s[4], SPEED_DIAG, "左后对角归一");
}

/// Player Tick 的相机相对朝向（G3-01 的纯逻辑面，原反例"环绕后仍沿世界轴"）：
/// 同一前向输入在相机 yaw=0° 与 90° 下朝向相差 90°。
#[test]
fn p1101_player_tick_facing_follows_camera_yaw() {
    let a = player_tick(0, 1, "0.0", 0, 1, "0.0", 1, 0, "0.0", PLAYER);
    let b = player_tick(0, 1, "0.0", 0, 1, "90.0", 1, 0, "0.0", PLAYER);
    assert!(close(a[5], 3.14159265359), "yaw = {}", a[5]);
    assert!(close(b[5], 90.0 * DEG + 3.14159265359), "yaw = {}", b[5]);
    assert!(close(b[5] - a[5], 1.57079632668), "环绕 90° ⇒ 朝向转 90°");
}

/// Player Tick 的朝向偏置（G3-01）：右 ⇒ +90°；对角（前 + 右）⇒ 前偏右 45°；
/// 静止保持上一朝向（idle keeps last yaw）。
#[test]
fn p1101_player_tick_facing_offsets_and_idle_keeps_yaw() {
    // 右（mz == 0、mx > 0）
    let s = player_tick(0, 1, "0.0", 1, 0, "0.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], 1.57079632679), "yaw = {}", s[5]);
    // 对角（前 + 右），相机 yaw=90°
    let s = player_tick(0, 1, "0.0", 1, 1, "90.0", 1, 0, "0.0", PLAYER);
    assert!(
        close(s[5], 90.0 * DEG + 3.14159265359 - 0.78539816339),
        "yaw = {}",
        s[5]
    );
    // 静止
    let s = player_tick(0, 1, "0.0", 0, 0, "90.0", 1, 0, "2.0", PLAYER);
    assert_eq!((s[3], s[5], s[6]), (0.0, 2.0, 0.0));
}

/// Player Tick 的朝向偏置·左与后（G3-01「角色朝向运动方向」，八向里的另外
/// 三向）：左 ⇒ −90°；后 ⇒ 相机 yaw；左后 ⇒ −90°。
#[test]
fn p1101_player_tick_facing_left_and_back() {
    // 左（mz == 0、mx < 0）
    let s = player_tick(0, 1, "0.0", -1, 0, "0.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], -1.57079632679), "yaw = {}", s[5]);
    // 后（mx == 0、mz < 0）：yaw = 相机 yaw
    let s = player_tick(0, 1, "0.0", 0, -1, "90.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], 90.0 * DEG), "yaw = {}", s[5]);
    // 左后
    let s = player_tick(0, 1, "0.0", -1, -1, "0.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], -1.57079632679), "yaw = {}", s[5]);
}

/// Player Tick 的朝向偏置·右后与左前（G3-01）：右后 ⇒ +90°；左前 ⇒ 前偏左 45°。
#[test]
fn p1101_player_tick_facing_back_right_and_front_left() {
    let s = player_tick(0, 1, "0.0", 1, -1, "0.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], 1.57079632679), "yaw = {}", s[5]);
    let s = player_tick(0, 1, "0.0", -1, 1, "0.0", 1, 0, "0.0", PLAYER);
    assert!(close(s[5], 3.14159265359 + 0.78539816339), "yaw = {}", s[5]);
}

/// Player 的 `Frozen`/`Ended`（G3-05 终局冻结的 Player 侧）：派发后 `moving`
/// 清零 / `ended` 置位；`ended` 后 Tick 不再推进任何字段。
#[test]
fn p1101_player_frozen_ended_and_tick_freezes() {
    let c0 = compile(MAIN, PLAYER, COIN, HUDMAP, Vec::new());
    let hero = node_index(&c0, "Player");
    // 走动中被冻结：moving 清零
    let src = PLAYER.replacen("moving int = 0", "moving int = 1", 1);
    assert_ne!(src, PLAYER);
    let o = observe(MAIN, &src, COIN, HUDMAP, vec![send_unit(hero, 0, "Frozen")]);
    assert_eq!(num(&o, "Player", 0, "moving"), 0.0, "Frozen 清 moving");
    // Ended：ended=1；之后 Tick 不推进 phase/vy
    let o = observe(
        MAIN,
        PLAYER,
        COIN,
        HUDMAP,
        vec![send_unit(hero, 0, "Ended"), tick(hero, 0)],
    );
    assert_eq!(num(&o, "Player", 0, "ended"), 1.0);
    assert_eq!(num(&o, "Player", 0, "phase"), 0.0, "ended 后 Tick 不推进");
    assert_eq!(num(&o, "Player", 0, "vy"), 0.0);
}

/// 判别力负控（根与 HUD）：原 oracle 能区分错实现——
/// * `winatfirst`（原 verify_game3d 变异）：首币即置 Won ⇒ "未集齐不胜"必红；
/// * `wronghud`（原变异）：`"0/3"` → `"1/3"` ⇒ 初局 HUD 必红。
#[test]
fn p1101_root_and_hud_mutations_break_original_oracle() {
    // winatfirst：原变异在 `.taken = .taken + .bn` 之后追加 `if .taken > 0 { 胜 }`
    let mutated = MAIN.replace(
        "                .taken = .taken + .bn\n",
        "                .taken = .taken + .bn\n                if .taken > 0 {\n                    .status = 1\n                }\n",
    );
    assert_ne!(mutated, MAIN, "winatfirst must change the source");
    let o = observe(&mutated, PLAYER, COIN, HUDMAP, game_ops(&mutated, &[0, 4]));
    assert_eq!(round(&o, 0), (1, 1), "原 '未集齐不胜' oracle 必红");

    // wronghud
    let mutated_hud = HUDMAP.replace("return \"0/3\"", "return \"1/3\"");
    assert_ne!(mutated_hud, HUDMAP, "wronghud must change the source");
    let o = observe(MAIN, PLAYER, COIN, &mutated_hud, Vec::new());
    assert_eq!(
        comp(&o, "Game").instance_texts[0],
        ["1/3", "Playing"],
        "原 '初局 HUD = 0/3' oracle 必红"
    );
}

/// 判别力负控（Player）：原 oracle 能区分错实现——
/// * `gravity30`（原变异）：重力 20 → 30 ⇒ 单跳首 tick 的 vy 必红；
/// * `speed6`（原变异）：speed 4 → 6 ⇒ 单轴 speed 必红。
#[test]
fn p1101_player_mutations_break_original_oracle() {
    // gravity30
    let mutated_player = PLAYER.replace(
        "vy = vy - 20.0 * 0.016666668",
        "vy = vy - 30.0 * 0.016666668",
    );
    assert_ne!(mutated_player, PLAYER, "gravity30 must change the source");
    let s = player_tick(1, 1, "0.0", 0, 0, "0.0", 0, 0, "0.0", &mutated_player);
    assert!(
        !close(s[0], JUMP - GRAVITY * DT) && close(s[0], JUMP - 30.0 * DT),
        "原单跳轨迹 oracle 必红：vy = {}",
        s[0]
    );

    // speed6
    let mutated_player = PLAYER.replace("speed = 4.0", "speed = 6.0");
    assert_ne!(mutated_player, PLAYER, "speed6 must change the source");
    let s = player_tick(0, 1, "0.0", 1, 0, "0.0", 1, 0, "0.0", &mutated_player);
    assert!(
        !close(s[4], SPEED) && close(s[4], 6.0),
        "原单轴 speed oracle 必红：speed = {}",
        s[4]
    );
}

// 原方言具名拒（负控）：未迁移的原构造不被受检前门静默接纳——迁移不是
/// "任意源都能开"。
#[test]
fn p1101_original_dialect_is_named_rejected() {
    // 原 `model { var taken = 0 }`
    let legacy = MAIN.replace(
        "        taken int = 0\n        status int = 0",
        "        var taken = 0\n        var status = 0",
    );
    assert_ne!(legacy, MAIN);
    match try_compile(&legacy, PLAYER, COIN, HUDMAP, Vec::new()) {
        Ok(_) => panic!("legacy `var` model must be rejected"),
        Err(ds) => assert!(
            ds.iter()
                .any(|d| d.code == "source.undefined" && (d.message.contains("taken") || d.message.contains("status"))),
            "具名绑定拒绝: {}",
            diags(&ds)
        ),
    }
    // 原 `character3d { }`
    let legacy_player = PLAYER.replace(
        "    msg {\n        Move(float),",
        "    character3d { }\n    msg {\n        Move(float),",
    );
    assert_ne!(legacy_player, PLAYER);
    match try_compile(MAIN, &legacy_player, COIN, HUDMAP, Vec::new()) {
        Ok(_) => panic!("`character3d` must be rejected"),
        Err(ds) => assert!(
            ds.iter().any(|d| d.code.contains("syntax")),
            "具名语法诊断: {}",
            diags(&ds)
        ),
    }
}

/// 父 → 子实例定向调用在 AV 观察面**不可派发**（如实负控，G3-05 的冻结路径）：
/// 块形和指令形 handler 都能通过语法检查。实例调用把 handler 带出受检脚本域，
/// 定向派发具名拒 `component-unsupported`（零效果，不跑部分体）。
#[test]
fn p1101_parent_instance_call_is_named_rejected() {
    let calling = MAIN.replace(
        "                if pr == 3 {\n                    .status = 2\n                }",
        "                if pr == 3 {\n                    .status = 2\n                    hero.Frozen()\n                    hero.Ended()\n                }",
    );
    assert_ne!(calling, MAIN);
    // 过前门（块形）
    let c = compile(&calling, PLAYER, COIN, HUDMAP, Vec::new());
    let g = node_index(&c, "Game");
    match try_compile(
        &calling,
        PLAYER,
        COIN,
        HUDMAP,
        vec![send_args(g, 0, "Trigger", 3, &calling, "Trigger(int)")],
    ) {
        Ok(_) => panic!("a handler that calls a child instance must not run on the replay lane"),
        Err(ds) => assert!(
            ds.iter()
                .any(|d| d.code == "source.age.component-unsupported"),
            "具名诊断: {}",
            diags(&ds)
        ),
    }
    let directive = "use player: Player\nnode Game {\n    msg { Hazard }\n    model { s int = 0 }\n    view { text \"s\" {} }\n    view-3d {\n        Player hero {\n        }\n    }\n    on Hazard {\n        hero.Frozen()\n        s = 2\n    }\n}\n";
    let compiled = compile(directive, PLAYER, COIN, HUDMAP, Vec::new());
    let send_hazard = ScenarioOp::ForNode {
        node: node_index(&compiled, "Game"),
        op: Box::new(ScenarioOp::Send {
            instance: 0,
            msg: "Hazard".into(),
        }),
    };
    match try_compile(directive, PLAYER, COIN, HUDMAP, vec![send_hazard]) {
        Ok(_) => panic!("a directive that calls a child instance must not run on the replay lane"),
        Err(ds) => assert!(
            ds.iter()
                .any(|d| d.code == "source.age.component-unsupported"),
            "具名诊断: {}",
            diags(&ds)
        ),
    }
}

/// Model3D 在 AV 观察车道不可观察（如实负控，G3-07 边界）：静态 `model3d` 叶
/// 的闭包**编译通过**，但在观察处被 `lower.intrinsic` 具名拒——GLB 视觉不冒绿。
#[test]
fn p1101_model3d_leaf_compiles_but_is_refused_on_the_av_lane() {
    // 资源构造器放在 `use` 之后、声明之前（导入必须先于声明；同模块资源按名
    // 直接引用）。
    let with_glb = MAIN.replacen(
        "use hudmap: count_text, status_text\n",
        "use hudmap: count_text, status_text\nlet trophy = model3d.glb(\"assets/flag.glb\")\n",
        1,
    );
    assert_ne!(with_glb, MAIN);
    // 该 GLB 资源要被场景行引用（未引用的资源声明不进观察路径）。
    let with_glb = with_glb.replacen(
        "node Marker {\n    view-3d {\n",
        "node Marker {\n    view-3d {\n        model3d trophy_case {\n            model: trophy\n            position: (26.0, 1.0, 6.0)\n        }\n",
        1,
    );
    let c = compile(&with_glb, PLAYER, COIN, HUDMAP, Vec::new());
    match observe_age_package(&c, INSTANCES) {
        Ok(_) => panic!("a Model3D leaf must not observe on the AV lane"),
        Err(e) => assert!(
            e.to_string().contains("lower.intrinsic"),
            "具名 `lower.intrinsic` 诊断: {e}"
        ),
    }
}
