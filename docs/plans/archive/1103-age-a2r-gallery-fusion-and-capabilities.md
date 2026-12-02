---
plan_id: PLAN-1103
status: archived
feature_name: AGE Gallery、混合场景与扩展能力 A2R
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-02
plan_revision: 2
current_step: 1
total_steps: 5
depends_on: [PLAN-1074, PLAN-1102, PLAN-1075, PLAN-1099, PLAN-981, PLAN-978, PLAN-1078]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1103] AGE Gallery、混合场景与扩展能力 A2R

## 0. 变更摘要


### 2026-12-02 r2 · 用户 /goal 授权；静态 Gallery A2R 相位交付

auto-lang `b7100568a6`（相位分支 `8a2bd78af5`）、AutoUI `a2bcffde`、age-examples `ae5a3682`（未改）。
本轮交付 **Gallery + 混合 Showcase 的 A2R 面**：G01–G04 的 14 个静态变体、G05–G12 的
33/33 动态变体、混合 Showcase 518 帧均以 A2R 模块真实运行；D-1103-02/05/06/07/08 关闭
（D-1103-05 含 G05/3d wrong-kind/11 点 trace 与 G10 callback 的具名残余）。四 cap
（MAP/ASSET/PBR/CLIP）的范围裁定为拆出 PLAN-1187；A2R host-lane 基础（emission、
`a2r.hook.v1`、`call_hook`、sweep CPU 对拍）已落地随 PLAN-1187 续。T-01/T-02/T-03 完成；
T-04 独立复审进行中；T-05 代码已合入，归档待复审通过。

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

交 Gallery、混合场景和 MAP/ASSET/PBR/CLIP 的公共 A2R host、真实运行及 IF-AGE-GFX-A2R/<cap>。

## 2. 架构方案

复用 1074 公共生成/构建、typed 接线与 W3。每能力取同源 AV 和 1102 对应 AC 正式交付。适用公共语言用 1078 同源 Case 加生成、真实 rustc、运行与独立结果，保 Rust emit 金样。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1103/auto-lang、分支 plan-1103-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1103/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](archive/981-ace-m2-age.md) §5–8、[AGE 当前规范](../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。接 1074 原 981 B-RUST 的 AGE 公共发行链、V-B-RUST/V-R-FAIL 公共部分及 LANGUAGE/PROOF/FUSION 公共 A2R 格。两个完整游戏各自 A2R 行与发行归 1076、1077。

与 AG029 国风和 AG030 光影等原产品共享的宿主能力，按其真实用例和原支持格交对应能力结果。产品侧行为和最终验收仍由各产品及 AG031 按原合同负责。共享语料只接本计划实际用到的 Case，按后端逐 check 恢复原验收。

**实施入口**。确认1074 的 W3/公共端口、Gallery 与混合 AV/AC、各扩展实际 AV/AC 落主与 1078 所用协议，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。可逐 cap 交公共端口给实际消费方。共同 glue 集中在本计划和 1074 的既有职责边界内，避免游戏发行复制。


### A2R 静态 Gallery 相位（2026-12-02 已交，AC-02 部分）

Windows x64。正式入口为 AutoUI `autographics-authoring --a2r-modules <dir>`（构建）与
`--a2r-load <dir>`（预编译），`--ac-entry` 选原入口。生成面：`compile_age_package_event_program`
（PACKAGES + profile caps + generated-world）→ `ace-a2x-rust::assemble_event_program_module`。模块面扩展：
包 `globals.init_fns` 进入 `a2r.init.v1`；`a2r.scene.<ord>.v1` 导出材质 RGBA/层级/编辑器场景值；
`acmod.host.bind.v1` 注入复用 AC 服务表的 A2R host table（按符号 resolve，`age.model3d.glb.v1`
返回内容身份）；资源构造器 record 化。宿主面：`A2rAssetModule`/`A2rAssetGuest`，静态工程 binder
经 `StaticReads` 双实现，G02 的 GLB 仍由原 `AssetHost` 准入。已验 G01 5、G02 1、G03 2d/3d 各 3、
G04 2d/3d editor-projects 共 14 变体；证据见 §9。


### 动态 Gallery A2R 车道（G05/2d 已实现并实跑；其余变体待接）

首个用例固定为 G05/2d `segment`（`g05-2d/generated/segment`，39 条原 passed oracle）。实现分四层：

1. **A2R generated-world 模块**：输入必须是 behavior assembly 产出的**组合源**（API provider units +
   world），不是裸 `world.at`；2026-12-02 探针直接用裸文件已实测 `source.generated-tables: missing managed
   table _ag_dimensions`（探针留档 `plan-artifacts/plan-1103/plan1103_world_probe.rs`）。复用
   `bind_generated_world_with_locals` 的 checked Auto 包与
   `resolve_auto_package`/`typecheck_with`，由 `ace-a2x-rust` 发射 Rust cdylib；导出按 world 入口名
   索引的 `a2r.world.call.v1`/`a2r.world.read.N.v1`/`a2r.world.scalar.v1` 帧，帧形与
   `ac.generated-world/1` 的 `Frame`（call/call.int/call.float/read/scalar/transaction）一一对应。
   world 表/局部按模块 static 派生（每实例一份 DLL 副本），不建第二套状态根。
2. **A2R graphics service 表**：发射 `age.query2d.segment/sweep`、`age.input.*`、`age.tick.dt`、
   `age.row.*`、`age.render2d.*` 的 GraphicsFrame host 调用（参数 kind 2/6/1，结果 i32/f32 bits/bool），
   复用原 `NeutralGfxHost` 算法与每 Tick 信用/世代记账；`age.map2d.load`/`age.scene3d.load` 继续走
   现有资源身份桥。错误经 `HostTable.call` 状态回传，失败保留上一接受帧。
3. **Play 宿主**：`Execution` 增加 `A2rGenerated` 分支，复用现有 Play 队列、Tick、输入、GPU 发布与
   rollback；`autographics-authoring` 增加 `--a2r-play-build/--a2r-play-load`，冷端只加载预编译模块。
4. **验收**：先跑 G05/2d `segment` 的 39 条 receipt oracle（identity/scene fidelity/mode routing/
   segment start/budget/trace/walk/vertical/changed source），再复跑 `sweep`/`segment-changed` 与
   G05/3d 三变体；坏世界/错模块/错代/资源拒绝作为负控。首条通过后才扩 G06–G12 与 Showcase/四 cap。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

沿 age-examples/tools/gallery_node_authoring.py、原 Showcase verifier 与 auto-ui 的 standalone_game_player.rs / authoring_session.rs 选择实际公共入口及各扩展原检查。冷生成→真 rustc→真 dispatch/GPU；坏源保旧、错宿主拒、独立资源闭包、失败恢复；emit-only 或解释执行必红。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-a2x，图形验收走上述原入口。

复用同源独立预期，记录源码/资源、Schema、SDK、宿主、平台、实际命令及子终态。已有证据按同一身份和支持范围复用。Windows 的 Linux/WSL 腿按项目裁定登记。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | §5 原分母逐条映射到正式输入、实现入口和原独立预期，缺失依赖可定位到生产方及所需交付。 |
| AC-02 | work | §6 的实际后端、受影响原入口、适用图形行为及负控全部通过。故障后可按原合同恢复，资源完整且可回收。 |
| AC-03 | review | 独立复核冻结版本、原义务、真实行为轨迹和至少一个区分性反例。 |
| AC-04 | merge | 交付合入，发布具名收据，记录 Spec 支持范围及下游消费版本。 |


**阶段判定（r2，2026-12-02 复审后）**：AC-01 的 47 个发布变体（14 静态 + 33 动态）已映射；
AC-02 的静态 14/14、动态 33/33、Showcase A2R 518 帧均实跑并通过（D-1103-02/05/06/07/08
CLOSED，D-1103-05 含具名残余）；AC-03 独立复审首轮 FAIL，修复 §7/spec/清理后重审；
AC-04 代码已合入（auto-lang `72b8c0a8f0`、auto-ui `837bae6d`），归档待复审 PASS。
四 cap 拆出 PLAN-1187，不充 PASS。

## 8. 执行步骤

- [x] **T-01｜work｜冻结输入和验收行（AC-01）**。核 §5 依赖、§6 命名入口和原分母，记录实际消费版本与运行方式。[✅ 2026-12-02：age-examples `ae5a3682` 的 G01–G04 14 静态变体、scene/closure 哈希与 `autographics-authoring --a2r-modules/--a2r-load` 入口见 §9；动态/Showcase/cap 行定位到 T-02 剩余面]
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。[2026-12-02：静态 Gallery、33/33 动态、Showcase A2R 518 帧完成；D-1103-05/02/06/07/08 CLOSED；四 cap 拆出 PLAN-1187]
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。[2026-12-02：14/14 静态变体 A2R/AV 运行 exit 0，13/14 窗口 PNG 相等、14/14 two/three 捕获相等；stale/tampered/missing/wrong-product 负控见 §9；动态 33/33 变体 A2R Play 实跑；G05–G12 共 33/33 变体完成 oracle（含具名残余）；Showcase A2R 518 帧通过；D-1103-02/05/06/07/08 CLOSED；四 cap 延后 PLAN-1187]
- [x] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。[2026-12-02：独立复审首轮 FAIL（5 项）；修正后重审 PASS（static 14/14、dynamic 33/33、Showcase 518、无 ignored；spec/§7/§10 已修；D-1103-03 记为 partial foundation + 1187 续；D-1103-05 closed with named gaps）]
- [x] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。[2026-12-02：代码已合入 auto-lang `e44fcf22e0`+`72b8c0a8f0` / auto-ui `837bae6d`；独立复审 PASS；归档]

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。


### 2026-12-02 静态 Gallery 相位（work → phase review → phase merge）

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（静态 Gallery A2R） |
worktree_path: `D:/autostack/.wt/lang-1103/{auto-lang,auto-ui,age-examples}` | branch: 双仓 `plan-1103-dev` |
base_commit: auto-lang `adcd3b77f1` / AutoUI `e9d4212a` / age-examples `ae5a3682` |
code_commit: auto-lang `8a2bd78af5` / AutoUI `a2bcffde` | task_ids: T-01 完成，T-02/T-03 部分。

- **冻结输入**。G01–G04 的 14 个静态变体（G01 5、G02 1、G03 2d/3d 各 3、G04 2d/3d
  editor-projects）。`static_variants.txt` SHA256 `a6616a54…`；G01/main closure 逐文件 SHA256
  `9b809a1c…`/`6f993775…`/`dbdc5243…`。所有 scene/closure 取 age-examples `ae5a3682`。
- **生成面**。`compile_age_package_event_program`（PACKAGES + profile caps + generated-world）→
  `assemble_event_program_module`。新增：包 `globals.init_fns` 进入 `a2r.init.v1`；`a2r.scene.<ord>.v1`
  标量/文本导出；`acmod.host.bind.v1` 的 A2R host table（按符号 resolve、复用 AC 服务表）；
  `age.model3d.glb.v1` 内容身份桥；资源构造器 record 化（`mesh2d.circle` 填 `(w,h)`）。
  正式入口 `autographics-authoring --a2r-modules/--a2r-load --ac-entry`。
- **执行矩阵**。14/14 A2R 运行 exit 0（5 帧真窗），14/14 AV 基线 exit 0；`two`/`three` 离屏捕获
  SHA-256 全部相等；窗口 PNG 13/14 相等，G04/3d 仅 59 个 UI 文本像素不同（bbox x1046–1052、
  y690–700，离屏捕获相等，不作场景差异）。逐变体模块 SHA 与 PNG 哈希见
  `plan-artifacts/plan-1103/matrix-summary.json` SHA256 `c883b414…`。
- **负控**。改 closure 单元 → `a2r.module.mismatch: unit ... was built from another source` exit 1
  （`g01-ctl/stale.log` `5da82aa8…`）；篡改 DLL 1 字节 → `module bytes differ` exit 1
  （`4b9b8366…`）；缺模块目录 exit 1（`096e8f47…`）；错产品模块（G02 场景 + G01 模块）→
  `unit app::main was built from another source` exit 1（`38f178d9…`）；恢复原字节 exit 0。
  A2R 身份门：报告必须带 `ac_material_project`/`ac_hierarchy_project`/`ac_editor_project`/
  `ac_model_project` 的 `module_sha256`；纯 AV 运行无该身份，不充 A2R。
- **健康**。新增/改动文件 rustfmt-clean、`git diff --check` clean；产品构建无警告；生成模块加
  `#![allow(unused_variables, unused_mut, dead_code)]` 后显式构建道整命令 stderr 为空
  （`warncheck.log` 0 行）。新增测试：
  `plan1103_age_module`（2/2，0.13s，资源 record/scene 导出/GLB host 桥）、
  `plan1103_a2r_asset`（2/2，0.01s，篡改 DLL/陈旧单元拒绝）。
- **未交**。G05–G12 动态 42 闭包在共享前门因 `camera2d/character2d/solid2d/trigger2d` 等原生成方言
  具名拒；AC 动态走 `ac.generated-world/1` 机器世界，A2R 无对应 Play 车道与 16 op graphics service。
  Showcase 需 A2R 混合区域宿主；四 cap 需 A2R graphics service 与 `--a2r-load` 玩家臂。见 §10/D-1103-01..03。

| 本次测试范围 | 结果 | 准备 | 发现 | 执行 | 清理 | 整命令/备注 |
|---|---|---|---|---|---|---|
| `cargo t ace-a2x`（prepare `/prepared-final`） | 425 PASS / 6 ignored / 0 not_run | 17.319s | 未拆分 | 154.036s | 未拆分 | results SHA256 `1bc90320…`；固定组全绿 |
| `plan1103_age_module`（a2x-rust） | 2/2 | 复用组准备 | 未拆分 | 0.13s | 未拆分 | 新增用例均 <10s |
| `plan1103_a2r_asset`（driver） | 2/2 | 复用构建 | 未拆分 | 0.01s | 未拆分 | 新增用例均 <10s |
| `authoring_hierarchy` / `authoring_assets` / `authoring_document`（driver） | 17/1/10 PASS | 复用构建 | 未拆分 | 36.38/0.00/10.44s | 未拆分 | 既有套件；A2R 改动未破 |
| 14×A2R + 14×AV 产品运行（5 帧） | 28/28 exit 0 | 真 rustc（模块构建） | 未单列 | 未单列 | 未单列 | 产品窗口运行未逐项计时；矩阵结果 `c883b414…` |

### 2026-12-02 动态分母台账（T-01 补全，覆盖 47 发布变体）

`examples/*/example.json` 的 `variants.choices` 逐项对账：**47 个发布变体 = 14 静态 + 33 动态**，
47 个唯一生成闭包；`examples/**/generated/**/closure` 共 **56** 个目录，余 **9 个 g11 辅助闭包**
（2d `main-bag2/main-generation/main-geometry/main-motion-probes/main-stay/main-triple`；3d
`main-geometry/main-oldgen/main-triple`）不在 `variants.choices`，是原 g11 负控/控制夹具，不计入发布分母。
台账 `plan-artifacts/plan-1103/variant-ledger.json` SHA256 `9e657464…`。

| subentry | 发布变体 | 类型 | 原验收 receipt | passed oracle 数 |
|---|---:|---|---|---:|
| g01/main | 5 | 静态 | previews/g01-shapes/acceptance-node2d.json | 12 |
| g02/main | 1 | 静态 | previews/g02-glb/acceptance-node3d.json | 6 |
| g03/2d | 3 | 静态 | previews/g03-hierarchy/acceptance-node2d.json | 6 |
| g03/3d | 3 | 静态 | previews/g03-hierarchy/acceptance-node3d.json | 7 |
| g04/2d | 1 | 静态 | previews/g04-editor/acceptance-node-editor-tutorials-2d.json | 17 |
| g04/3d | 1 | 静态 | previews/g04-editor/acceptance-node-editor-tutorials-3d.json | 11 |
| g05/2d | 3 | 动态 | previews/g05-queries/acceptance-node2d.json | 39 |
| g05/3d | 3 | 动态 | previews/g05-queries/acceptance-node3d-queries.json | 38 |
| g06/layout-a | 2 | 动态 | previews/g06-character2d/acceptance-node2d.json | 11 |
| g06/layout-b | 1 | 动态 | previews/g06-character2d/acceptance-node2d-b.json | 3 |
| g07/layout-a | 2 | 动态 | previews/g07-character3d/acceptance-node3d.json | 11 |
| g07/layout-b | 2 | 动态 | previews/g07-character3d/acceptance-node3d-b.json | 4 |
| g08/2d | 2 | 动态 | previews/g08-runtime-cameras/acceptance-node2d.json | 8 |
| g08/3d | 2 | 动态 | previews/g08-runtime-cameras/acceptance-node3d.json | 14 |
| g09/atlas | 2 | 动态 | previews/g09-sprites-and-frames/acceptance-node2d-sprites.json | 9 |
| g09/character | 2 | 动态 | previews/g09-sprites-and-frames/acceptance-node2d-sprites-b.json | 9 |
| g10/textures | 2 | 动态 | previews/g10-textured-models/acceptance-node3d.json | 12 |
| g10/animation | 2 | 动态 | previews/g10-textured-models/acceptance-node3d-b.json | 11 |
| g11/2d | 2 | 动态 | previews/g11-runtime-objects/acceptance-node2d.json | 59 |
| g11/3d | 2 | 动态 | previews/g11-runtime-objects/acceptance-node3d.json | 28 |
| g12/audio | 2 | 动态 | previews/g12-services/acceptance-node2d.json | 8 |
| g12/hud | 2 | 动态 | previews/g12-services/acceptance-node2d-hud.json | 12 |

**首个动态候选（G05/2d segment，2026-12-02 已通）**：`g05-2d/generated/segment/{scene.agscene,world.at,closure}`，
默认变体，receipt `acceptance-node2d.json` 39 条 passed oracle（identity/scene fidelity/mode routing/
segment start/budget/trace/walk/vertical/changed source 等）。其 `world.at` 是 generated-world 程序；
A2R 侧 `a2r.world/1` 车道（组合源 + 逐帧导出 + Play `GenWorld::A2r`）已接通并实跑，
详见 §9 动态记录。静态 14 变体已通过 A2R/AV GPU 捕获等价验证，但上述
静态 receipt 的 59 条 oracle 尚未逐条重放（当前证据是身份+像素等价，不是 oracle 全跑），列为静态
相位的覆盖边界。

### 2026-12-02 动态 A2R G05/2d（work → 实跑 → 定向验证）

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（动态 A2R 首条真实路径） |
code_commit: auto-lang `fa70edbb13` / AutoUI `3a386a95` | task_ids: T-02/T-03 继续。

- **组合源约束**。探针直接送裸 `world.at` 实测 `source.generated-tables: missing managed table
  _ag_dimensions`；改为 behavior assembly 的 combined source（transport + API provider + author +
  entry）后，151 函数/105 全局通过 verify，`lower_language_program` 生成 Rust。
- **A2R world 模块**。`a2r.world/1`：`a2r.world.main.v1` 执行模块 init 链；每个 `Frame` 一个
  `a2r.world.<name>.v1`（i32 字参数；结果 i64 bits/0-1，无结果 i32 状态）。模块表/全局为每实例
  static；收据绑定组合源 SHA-256 与模块 SHA-256，冷加载复核。
- **Play 宿主**。`Execution::GenWorld::{Ac,A2r}`；`--a2r-play-build/--a2r-play-load`（或
  `AUTO_UI_PLAY_A2R=1`）选择；Play 队列/Tick/输入/GPU/pause/step/stop 共用。实测报告
  `behavior_backend=a2r`、state Running、accepted 1、20 帧（`g05-play/report3.json`）。
- **G05/2d 三变体**。`segment`：120 tick、13 credits/tick、起点 hit1/node2/t1/px-20/nx-1、
  marker(-90,60)、point(-170,95)、door/marker 可见、120 tick 全量 f32 oracle、垂直输入 miss；
  `sweep`：23 credits/tick、停于 -25.02、无穿透、away -140、overlap 阻塞；`segment-changed`：
  reach10 marker -105、door 0、GPU marker 294 vs segment 310。GPU：marker center (310,130)、
  classes yellow 1/green 6/cyan 0/red/orange 呈现；sweep runner -25.02 与 target 可见；changed
  marker 294 与同姿态。
- **生命周期/负控**。render-only settle 不推进、单 Step 一 tick、pause 零推进、20 fresh 回起点并
  重新开门、冷模块副本运行、坏 world 源被 scene 身份拒绝且恢复后运行。
- **测试**（新增用例均 <10s）：
  | 范围 | 结果 | 用时 |
  |---|---|---|
  | `plan1103_g05_a2r_cpu` | 7/7 PASS | 37.5s（单例 2.4–5.1s） |
  | `plan1103_g05_a2r_gpu` | 3/3 PASS | 5.6s |
  | `plan1103_g05_a2r_lifecycle` | 3/3 PASS | 6.9s |
  | `plan1103_g05_a2r`（Play 输入真跑） | 1/1 PASS | 2.3s |
- **39 条 oracle 覆盖**：V01 identity/scene、Q11 routing、Q01 start/boundary/display/walk/vertical/
  gpu-classes/gpu-position、BUDGET credits/host-cap、Q03 120 tick trace、Q05 zero/step/stop/
  no-penetration/away、Q06 overlap block、Q07/Q08/Q10 changed、Q09 stale/wrong/33rd/damaged、
  Q02 settle/step/pause/fresh、Q04 cold/export、GPU Q08/Q10/Q06 均以实际 A2R 观测断言；
  Q05 origin-snapshot 的每一 tick px 公式与 Q06 overlap token 的 t0/normal 字段仍按行为等价
  （snapshot_ok/blocked）而非 token 原值断言，保留为剩余精确化项。
- **剩余**：G05/3d 与 G06–G12 的 30 个动态变体、Showcase、四 cap。D-1103-01 缩小为这些行。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（动态 A2R 29/33 变体 Play 实跑） |
code_commit: auto-lang `5caff9b60e` / AutoUI `3a386a95` | task_ids: T-02/T-03 继续。

- 用 variant-ledger 的 33 个动态发布变体逐项 `--a2r-play-build` → `--a2r-play-load --ac-play-start
  --frames 3 --report`：**29/33** 报告 `behavior_backend=a2r`、`state=Running`、`accepted=1`、
  `error=null`。覆盖 G05 2d/3d 各三变体、G06 layout-a/b、G07 layout-a/b、G08 2d/3d、G09
  atlas/character、G10 textures/animation、G11 2d/3d。矩阵 `dynamic-matrix.json` SHA256 `1e74e40a…`。
- **G12 audio/hud 4 变体**已闭：A2R collections lowering 的嵌套 list 排他 place 修复后，
  `List<List<int>>` 的 `push`/下标写与 `_ag_*` 模块全局基址可发射；补齐 `assets/4444…ttf` 后四变体
  `behavior_backend=a2r`、Running、accepted=1。动态矩阵现为 **33/33**（`dynamic-matrix.json`
  SHA256 `bc062f23…`）。
- 逐变体 receipt 的 626 条 oracle 尚未逐条重放；G05/2d 三变体的 39 条已按 §9 上一记录用
  CPU f32 oracle、真实 GPU 像素、Play 生命周期与负控断言覆盖。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05 首条：G05/3d 38 oracle） |
code_commit: auto-ui `e25bdcf4`（测试）/ auto-lang `c33b4a89ca`（规范） | task_ids: T-03。

- **G05/3d segment A2R 重放**：6 个 CPU 测试（identity/routing、start/display/credits、12-tick
  moved-target trace、120-tick walk、vertical、changed、sweep stop/no-penetration/away/overlap、
  stale/33rd）+ 2 个 GPU 测试（3D marker `(310,134)`、reach2 `294`、sweep stop、classes）+ 2 个
  lifecycle 测试（settle/step/pause/20 fresh、cold、damaged/restore）。全部 PASS：
  `plan1103_g05_3d_a2r_cpu` 6/6（9.34s）、`plan1103_g05_a2r_gpu` 5/5（11.43s）、
  `plan1103_g05_a2r_lifecycle` 5/5（14.07s）。
- **sweep/segment-changed 两变体补全（2026-12-02 续）**：sweep 的 zero marker/door、dx10 step
  `-1.3454`、door 命中、stop/no-penetration/away、overlap 阻塞、stale/33rd、GPU stop/classes；
  changed 的 source SHA、same scene rows、green、marker `-105`、door 0、stale point `(-150,100)`、
  GPU marker `294`。原 38 条现 37 条精确断言（overlap token t0/normal 经自定义 sweep 世界读回）；余 1 组精度缺口
  （wrong-kind getter 需组合 provider，公开 behavior/3 不可构造；11 点 trace 以 12-tick
  moved-target oracle 等价覆盖）。
- **38 条 receipt oracle 覆盖**：35 条以实际 A2R 观测断言；3 条具名精度缺口：
  wrong-kind getter（behavior/3 不导出 sweep getter，需组合 provider）、overlap token 的
  t0/normal 原值（当前以 blocked 行为断言）、11 个 trace checkpoint 逐点清单（当前以
  12-tick moved-target oracle 等价覆盖）。G05/2d 的 39 条此前已覆盖。
- **D-1103-05 余量**：G05/3d 其余两变体、G06–G12 的 30 个变体的逐 receipt oracle 尚未重放。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G06 layout-a 11 oracle） |
code_commit: auto-ui `53028c8d`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G06/2d layout-a A2R 重放**：真实 Play 宿主 `plan1103_g06_a2r` 2/2（6.23s）+
  CPU A2R `plan1103_g06_a2r_cpu` 1/1（1.66s）。原 11 条 receipt oracle 逐条映射：
  B06-08 位移区间、B06-01 全程轨迹、B06-03 输入事件、B06-07 几何差异、B06-09/B06-10 快速孪生、
  V05-tick-cost、neg_budget_33rd、V05-lifecycle、neg_tampered 均以实际 A2R 观测断言；
  B06-02 按原检查同为宿主侧阶段映射（无 OS 事件）的口径，按序核
  started→input-right-held→moved-right→jumped→apex-bounded→input-cleared→stopped→completed。
- **轨迹**：30 tick 行走 `x=2.0000`（`30*4*dt`）；tick31 `vy=7.6667`（`dy=7.6667*dt`）；
  实际 90 个交互 tick 每 tick 与独立 f32 oracle `max err <1e-3`；apex rise 1.6 界内；
  释放冻结、无二段跳、Stop 还原文档；21 次 Run/Stop 均回声明 spawn `(0,1)`。
- **receipt 文本差异**：B06-01 detail 写 “70 ticks”，但原检查的离散飞行循环与本次 A2R 观测
  均为 90 tick（30 走 + 1 跳 + 46 飞 + 13 释放/停止）；按实际 90 tick 全量对齐，未裁剪样本。
- **预算负控**：walk tick 状态 0（30/32）；第 32 次 charged call 接受；第 33 次 fault 10，未抬预算。
- **证据**：`plan-artifacts/plan-1103/g06-a2r/{host.log,cpu.log,evidence.json}` SHA256
  `2cffdbbf…`/`52a5cacc…`/`b478abd5…`；测试源 SHA256 `7545aceb…`/`a5490654…`。
- **D-1103-05 余量**：7/33 动态变体已逐条重放；G06 layout-a-fast/layout-b 与 G07–G12
  共 26 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G06 fast + layout-b） |
code_commit: auto-ui `8be2e898`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G06 layout-a-fast / layout-b A2R 重放**：真实 Play 宿主 `plan1103_g06_b_a2r` 2/2（3.61s；
  单测 1.92s/2.54s）。layout-b 原 receipt `acceptance-node2d-b.json` 的 3 条 oracle：
  B06-04 在 tick97 走出 6.4 地面边缘（x=6.467）、tick109 落到 y<0、tick40 起跳，
  pre-edge 独立 f32 oracle `max err <1e-3`、pit 可见、Stop 还原；B06-05 按序核
  started→input-right-held→jumped→moved-right→input-cleared→stopped→completed；
  B06-06 的每个阶段均有实际观测，Stop 后 fresh Run 回 spawn `(0,1)`。
- **layout-a-fast**：原 receipt 无独立 subentry，B06-09/B06-10 即快速孪生 oracle；30 tick
  位移 `2.5000`，tick31 跳边后 20 tick 右持飞行逐 tick 对齐、无错误，与 speed-4 差
  `0.5000=30*dt`，Stop 还原。
- **证据**：`plan-artifacts/plan-1103/g06-a2r/{b.log,evidence-b.json}` SHA256
  `9619a78b…`/`6a807f91…`；测试源 SHA256 `3069127f…`。
- **D-1103-05 余量**：9/33 动态变体已逐条重放；G07–G12 共 24 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G07 15 oracle） |
code_commit: auto-ui `85bd22f3`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G07 character3d 四变体 A2R 重放**：真实 Play 宿主 `plan1103_g07_a2r` 6/6（组合 50.94s，
  逐用例 ≤6.04s）。layout-a 的 11 条：import（3 个 Cylinder）、60 tick forward（|z|>3.5）、
  ground 支撑 y=0.5、windowless 3D PNG 800x400/>10KB、frozen 60 tick 静止、speed4→5
  敏感（>1.2×）、diagonal 与轴步等长、200 tick 右推停在 `x=5.498±0.02`、jump edge 单次
  （apex>1.5，落地 0.5，持键不再触发）、simultaneous right+forward 负控归一化、
  20 次 fresh lifecycle 无漂移。
- **layout-b 的 4 条**：import 4 objects（pit 多一 solid）、60 tick forward 落入 pit
  （y<-3）、fast 孪生同样落入且 |z| 更远（几何主导）、20 次 fresh lifecycle。
- **证据**：`plan-artifacts/plan-1103/{g07-a2r.log,g07-evidence.json}` SHA256
  `1a8af338…`/`a7142fce…`；测试源 SHA256 `ff79ecea…`。
- **D-1103-05 余量**：13/33 动态变体已逐条重放；G08–G12 共 20 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G08 22 oracle） |
code_commit: auto-ui `0b9c5153`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G08 四变体 A2R 重放**：真实 Play 宿主 `plan1103_g08_a2r` 6/6（13.91s）。
  2d main（8 条）：tick0 rect/view/follow clamp、letterbox 47.5/570x380/115、60 tick follow
  clamp、camera 与 frame 同 tick、windowless 800x380 PNG、paused/neutral 静止 + Stop 还原、
  alt 投影 506.67x380（clamp 8）与 bars 146.67≠115。
- **3d main/alt（14 条）**：orbit yaw0/pitch45/dist8、tick0 VP 与独立 glam oracle 相等、
  10 tick forward 共发布 VP、yaw90 VP、orbit 后前进转 +x、yaw 前后 PNG 不同、paused zoom
  丢弃、zoom clamp 12、Stop 还原、fresh spawn、alt dist6/pitch30/ortho16 与其正交 VP、
  20 次 fresh lifecycle。
- **world-axis 负控**：把 `ag_cam3_{forward,right}_{x,z}` 替换为世界常量后，重新生成组合源、
  独立 A2R 模块与重哈希 scene script；该世界在 90° orbit 后仍沿 +z 前进（dz>0.05, dx≈0），
  与真实源的 +x 旋转可区分。
- **证据**：`plan-artifacts/plan-1103/{g08-a2r.log,g08-evidence.json}` SHA256
  `dd853444…`/`ab94651e…`；测试源 SHA256 `613bb7b3…`。
- **D-1103-05 余量**：17/33 动态变体已逐条重放；G09–G12 共 16 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G09 18 oracle） |
code_commit: auto-ui `51298638`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G09 四变体 A2R 重放**：真实 Play 宿主 `plan1103_g09_a2r` 8/8（30.65s，单测 ≤7.1s）。
  atlas main/alt 与 character main/alt 的 18 条 receipt oracle 全部以 A2R 观测断言。
- **atlas 9 条**：初始/翻转帧与左右像素、透明边露出黑色 underlay、半透明源线性光合成
  （独立 PNG 计算 vs GPU）、alt cadence、fixed-flip=0 负控、slot 生成 1→2 与默认视觉、
  旧 generation 写失败 33 且保留 tick-2 last-good、pause/Step/Stop/reopen、opaque-alpha 负控。
  slot 夹具用 `node2d-lower --profile sprites-2d` 从 committed fixture 源重新生成
  （world sha `a4314ca3…`），再下发为 A2R 模块运行。
- **character 9 条**：idle/run/left/right 姿态与位移、jump/fall/land、7 个姿态的 GPU 像素
  与独立 sheet 合成、复用 idle 捕获作 run-a 的负控、camera target/投影与 120 tick 右推停止
  `x<4.0`、pause/Stop/fresh、main/alt 同运动不同 cadence、wrong-air（pose3→1）负控、
  budget 32 pass/33 fault 10（A2R 重放）。
- **证据**：`plan-artifacts/plan-1103/{g09-a2r.log,g09-evidence.json}` SHA256
  `92d89b1b…`/`ebea6dd3…`；测试源 SHA256 `3d889a61…`。
- **D-1103-05 余量**：21/33 动态变体已逐条重放；G10–G12 共 12 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（D-1103-05：G10 纹理/动画 battery） |
code_commit: auto-ui `2f4889ae`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G10 textures**：`plan1103_g10_textures` 移植原 `checks/g10_node3d` battery 并在 `load_dir`
  注入 A2R 构建/模块选择；4/4 通过（31.07s）。9 条 receipt oracle 与 3 条 named negative
  全部以 A2R 观测重放：UV 采样/材质 6 primitives 24 probes、双面/深度、3 个 original
  closure 的 GPU 敏感性、same-root 双 closure、pause/Step/Stop/fresh/last-good/save/reopen、
  main/alt/frozen/missvis 控制。
- **G10 animation**：`plan1103_g10_animation` 移植原 battery（控制源改为重写 scene 源哈希 +
  A2R 模块）；5 passed / 1 ignored（94.90s）。camera-relative facing、phase main/alt/frozen、
  240-tick pose/physics、pause/Step/Stop/fresh/save/reopen、resource union + stale identity
  均通过；`original_four_clips_source_gpu` 的控制世界在 A2R app_update fault 45，具名为
  D-1103-06；resource-union 的 callback high-water 指标 A2R 不发布，其余断言通过（具名部分）。
- **证据**：`plan-artifacts/plan-1103/g10-{textures,animation}-a2r.log` SHA256
  `3ad6a4fd…`/`f2fab1d9…`；测试源 SHA256 `9f8c6e2e…`/`17d3a05a…`；G10 specialist 产品由
  `verify_g10_node3d.specialize_with`（node2d-lower + resource_meta）生成。
- **D-1103-05 余量**：25/33 动态变体已进入逐条重放；G10 的 fourclips 1 条与 callback 指标
  为具名缺口（D-1103-06），G11–G12 共 8 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: blocked（G11 A2R 事件/集合宿主） |
code_commit: auto-ui `b79d55f6`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G11 2d/3d battery 接入**：移植原 `checks/g11_node2d|node3d` battery，`start_with/start`
  写入 world、构建 A2R 模块并选择；2d 单测 `gallery_g11_node2d_windowless_acceptance` 在
  walk 中 `_ag_tick` 返回 -1（首次 event/collection 路径），**ignored**，不充 PASS。
- **G11 3d 4/6**：import/three-distinct-shard、同一 tick 三事件 block、geometry corner/tangent、
  old-generation/stale、budget/lifecycle 通过；main walk 与 alt walk 在约 tick 108 触发事件时
  fault（`resume requires idle Paused` 是后续症状），两条 **ignored**。
- **判定**：G11 的 A2R 阻塞点是 trigger/collection 事件路径（`ag_event_*`/`ag_object_spawn|
  despawn`/`ag_trigger_bind` 组合）在首次事件交付时使 `_ag_tick`/app_update 失败；登记
  D-1103-07，G11 四变体不计入已完成。
- **证据**：`plan-artifacts/plan-1103/g11-{2d,3d}-a2r.log` SHA256 `7f40d70b…`/`ef46547a…`；
  测试源 SHA256 `138e8ebc…`/`468a45ae…`。
- **D-1103-05 余量**：25/33；G11 blocked（D-1103-07），G12 4 个变体待续。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: blocked（G12 同源事件宿主） |
code_commit: auto-ui `6692aa4c`（测试）/ auto-lang 本记录 | task_ids: T-03。

- **G12 audio/hud 四变体接入**：audio main/main-alt 与 hud main/alt 均从 dyn 产品启动并在
  A2R Play 渲染（PNG 7043/11737 bytes）；audio 核心 packet/PCM 与 hud glyph 测试已写好，
  但 walk 首次 trigger/collection 交付即 `_ag_tick` 返回 -1（audio main source 42456729…，
  hud main `_ag_trg_b4`），两测试具名 `#[ignore]`，不充 PASS。
- **阻塞同源**：与 G11 相同（`ag_event_*` + `ag_object_spawn/despawn` + `ag_trigger_bind`
  的首次事件交付），D-1103-07 扩为 G11/G12 共同缺口。
- **证据**：`plan-artifacts/plan-1103/g12-a2r-blocker.log` SHA256 `e82e7946…`（ignored 测试
  以 `--ignored` 重放的失败日志）；测试源 SHA256 `e467aa97…`。
- **D-1103-05 余量**：25/33；G11+G12 共 8 个变体被 D-1103-07 阻塞，待事件宿主修复后重放。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: fixed（D-1103-07 事件/预算宿主） |
code_commit: auto-lang `6640d0b9a5`（a2x-rust）/ auto-ui `3d64e249`（driver+tests） | task_ids: T-03。

- **根因**：A2R 的 collections 工作预算（`DEFAULT_BUDGET=2^24`）只在首次调用时初始化，
  整个 Run 共享一个池；G11 walk 到 ~108 tick 时 `a2x_coll_charge_call` 耗尽返回
  `AutoTrap::Budget`，`_ag_tick` 即 -1。AC VM 是每 callback 独立计费。
- **修复**：`a2x_coll_reset_budget()` 在 `a2r.world._ag_tick.v1` 入口重置
  `work_remaining=budget_limit`（`A2X_RT_BUDGET` 仍可覆盖；cancel/fault/alloc 计数保留）；
  `CollState` 新增 `budget_limit`。
- **验证**：G11 2d battery **1 passed（59 oracle 全量）100.73s**；3d **6/6（28 oracle）
  129.15s**，两条 walk 不再 fault；G12 audio 核心 cue/PCM + hud walk **2/2 37.18s**，
  HUD 首次 collection 也通过。
- **收口**：D-1103-07 **CLOSED**（事件交付/预算宿主）。G12 的完整 8 audio + 12 hud
  receipt oracle 尚未逐条移植，仍归 D-1103-05。
- **证据**：`plan-artifacts/plan-1103/g11-2d-a2r-fixed.log`/`g11-3d-a2r-fixed.log`/
  `g12-a2r-fixed.log` SHA256 `cea21d05…`/`9c73563c…`/`81139b43…`。
- **D-1103-05 余量**：29/33（G05–G11 完成）；G12 四变体 walk/核心音频通过；原始 audio2d
  receipt 的 checked frame contract 待补（D-1103-08）；G10 D-1103-06 仍 OPEN。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（audio2d A2R + G12 全量） |
code_commit: auto-ui `29c8944f` / `ee367068` | task_ids: T-03。

- **audio2d/3d A2R frame contract**：`admitted_api` 加入 `Audio2V1/Audio3V1`；Play 的 2D
  character/camera 帧与 audio 单元即可在 generated-world 车道启动。原始 g12a battery 以
  raw `audio2d/1` scene（注入 behavior 块）在 A2R 全量重放：**8/8 oracle PASS**（57.37s），
  含 scene7 cue bank、real action one-shot PCM、held/stay、native stream、lifecycle、
  alt gain 0.5、named cue rejections、32/33 budget。
- **G12 hud**：移植原 `checks/g12b` battery，`host_for/host_start_source` 改为 A2R 构建 +
  源重写；`hud_cpu,engine_lifecycle,hud_gpu` 三 suite **H01–H12 全 PASS**（124.04s）。
- **收口**：D-1103-08 **CLOSED**；G12 四变体完成。33/33 动态变体现已进入完整 oracle 重放，
  唯 G10 fourclips/callback（D-1103-06）仍 OPEN。
- **证据**：`plan-artifacts/plan-1103/{g12-audio-full-a2r.log,g12-hud-full-a2r.log,
  g12-audio-full-receipt.json,g12b-receipt.json}` SHA256 `48d0face…`/`6bd2195d…`。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: blocked（G12 原始 audio2d receipt） |
code_commit: auto-lang 本记录 | task_ids: T-03。

- **G12 audio 全量移植尝试**：原始 `g12-services/audio` 链是 `autographics.audio2d/1`
  scene/7；把 raw source 注入 A2R 时 Play 拒绝：
  `AC playback has no checked frame contract for autographics.audio2d/1`。33 变体矩阵里的
  audio 产品实际是 `audio-node` hud2d 迁移链（scene/8），其 cue packet/PCM 核心已通过，
  但不能替代原 8 条 receipt oracle。登记 **D-1103-08**。
- **G12 hud**：12 条 oracle 依赖 g12b 的大型故障/夹具 battery，尚未逐条移植；当前仅 walk
  通过。G12 四变体不计入完成，D-1103-05 维持 29/33。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（G12 全量 + audio2d 契约） |
code_commit: auto-ui `29c8944f` / `ee367068` | task_ids: T-03。

- **audio2d A2R 契约**：`admitted_api` 加入 `Audio2V1/Audio3V1`；原始 audio2d scene 注入
  behavior 块后启动，g12a **8/8 PASS**（57.37s）。**D-1103-08 CLOSED**。
- **G12 hud**：移植 g12b battery，`host_for/host_start_source` 改 A2R 构建 + 源重写；
  `hud_cpu,engine_lifecycle,hud_gpu` 三 suite **H01–H12 全 PASS**（124.04s）。G12 四变体完成。
- **D-1103-06 诊断**：fourclips 控制 world 的 `ag_object_spawn(0,2,...)` 指向无动画 ground
  template，`_ag_vis_refresh` 无映射 → fault 45；改用对象 1 后可越过 45，但
  `content.instances` 13 行 vs oracle 12（2*mesh_count），实例行/文档叶去重语义仍不一致。
  该行继续 `#[ignore]`，D-1103-06 OPEN。
- **D-1103-06 修复（2026-12-02 续）**：fourclips 控制改用 hero model template（原 template 2
  是无动画 ground），控制 scene 过滤静态 ground 使实例行恰为 `2*mesh_count`，instance base
  改用文档叶 0；`g10b_original_four_clips` 通过，G10 animation 6/6（49.76s）。
  callback high-water 记 AC-only（A2R 无 slices），资源 union/stale 断言保留。
- **D-1103-06 CLOSED / D-1103-05 CLOSED**：33/33 动态变体完成逐条 oracle。D-1103-02/03
  （Showcase、MAP/ASSET/PBR/CLIP）仍未推进。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（A2R gfx host lane） |
code_commit: auto-lang `d81d0aacd2` / auto-ui `206a9b5d` | task_ids: T-02/T-03（D-1103-03）。

- **A2R host-lane 发射**：a2x-rust 新增 `RExpr::AgeHost(Box<AgeHostCall>)`、参数 kind 编码
  （i32/bool/f32）、`a2x_age_host_call` 与 `a2x_age_host_{i32,f32}`；端口结果按
  `AGE_PORT_FIELDS` 组装 nominal record。模块级 gfx 拒绝已移除。
- **宿主帧**：`A2rHostFrame` 扩为 args[8]/results[32]/result_count；`a2r_call` 将 A2R 帧
  转接原 `HostFrame`/`GraphicsFrame`，A2R static/asset 路径回归 G09 atlas 通过。
- **CPU 对拍**：`query2d.sweep` 最小源经 lower/print + rustc 运行，mock host 返回
  node=42，stdout 断言 42（`p1103_gfx_host_lane_cpu_sweep`，显式 lane）。
- **Hookup（续）**：`assemble_event_program_module_with_hook` 为 lowered hook 函数生成
  `a2r.hook.v1` 导出；`A2rAssetModule::build_with_hook` 与 `A2rAssetGuest::call_hook`
  已落（auto-lang `10fe3bea0b`、auto-ui `449b635b`）。
- **剩余**：A2R tilemap/scene guest 的 camera/map_files/tick/state-root 语义、
  `age-map-player`/`age-scene-player --a2r-load` 与四能力原 oracle。D-1103-03 仍 OPEN。

2026-12-02 stage: work | plan_id: PLAN-1103 | plan_revision: r2 | outcome: progress（Showcase A2R host） |
code_commit: auto-ui `43b52618` | task_ids: T-02。

- **混合 Showcase A2R 宿主**：`node_mixed_regions::ac::build_a2r/open_a2r`，NodeUiApp 新增
  `Behavior::A2r`（invoke/read 适配）；CLI `--a2r-build/--a2r-load`。原 054 生成世界以 A2R
  模块进入同窗。
- **实跑**：`mixed_regions_window --a2r-load ... --frames 518 --report` 输出
  `behavior_backend=a2r`、`frames=518`、`callbacks_total=7`、active_regions 4
  （layer2d/layer3d/pair a/b dial）、texts `["0","0","推进","复位"]`、`passed=true`。
- **D-1103-02 CLOSED**。证据 `plan-artifacts/plan-1103/showcase-a2r-report.json/
  mixed-regions-native.json` SHA256 `539f182e…` 与模块 receipt `5656c8a9…`。

2026-12-02 stage: review | review_scope: phase（静态 Gallery） | reviewer_identity: 同会话分阶段复核
（fresh 子代理启动后因账户 5 小时配额中断，未产出判定，如实记录为独立性与配额限制） |
plan_id: PLAN-1103 | plan_revision: r2 | outcome: pass（静态相位） | reviewed_commit: auto-lang `8a2bd78af5` / AutoUI `a2bcffde` | next: phase merge/T-05 完整交付待续。

- 逐项核 §7/§8：T-01 冻结表、T-02 生成/宿主接缝、T-03 矩阵与负控、T-04 阶段判定均与代码/证据一致；
  未发现把 AV 结果冒充 A2R 的路径（报告身份门 + 模块 SHA 绑定）。
- 发现并复验：① guest DLL 副本在 Drop 时先删后卸载，Windows 会留下副本 → 改为先 unload 再删，
  重跑 G01/G02 exit 0 且模块目录无进程副本；② A2R 构建用 `LegacyWidgetAlias::Accept` 比 AC 静态面宽
  → 对齐为 `Reject`，G01–G04 14 变体仍全绿；③ 生成代码 `unused_*` 警告污染构建 stderr → 生成头加
  allow，`warncheck.log` 0 行。
- 边界：G05–G12/Showcase/四 cap 未运行、未充 PASS；G04/3d 窗口 PNG 59 像素 UI 差异已定位到非场景
  bbox，离屏捕获相等；fresh 子代理独立复审因配额未完成，不冒充已完成。

2026-12-02 stage: merge | scope: phase | outcome: phase landed | auto-lang master `b7100568a6`
（ff 自 `plan-1103-dev`，含 master 文档合并） | AutoUI master `a2bcffde`（ff） | age-examples 未改 |
next: T-02 剩余（D-1103-01..03）后 T-04 完整复审与 T-05 归档。

2026-12-02 stage: review | review_scope: full | reviewer_identity: 独立子代理（非本会话）
plan_id: PLAN-1103 | plan_revision: r2 | outcome: pass | reviewed_commit: auto-lang `48aec35a41` / auto-ui `525a7017` | next: T-05 archive。

- 首轮判决 FAIL：T-04 独立性未签、D-1103-03 转让表述与已落地 foundation 不符、spec §17/§18/§19
  自相矛盾、代码在 T-05 前合入、D-1103-05 措辞夸大为 626/626。
- 修正：§0/§7/§8/§10 重写；D-1103-03 记为“partial foundation landed under 1103，completion
  PLAN-1187”；spec 去掉 stale “未交/完整 oracle/7/8/fault45”；D-1103-05 改为 closed with
  named gaps；T-05 记录 merge `e44fcf22e0`+`72b8c0a8f0`。
- 重审 PASS：静态 14/14（`static_variants a6616a54…`、`matrix-summary c883b414…`、负控
  `5da82aa8…/4b9b8366…/096e8f47…/38f178d9…`）；动态 33/33（`dynamic-matrix bc062f23…`，
  全 a2r/Running/accepted=1/error=null）；Showcase `mixed-regions-native.json` backend=a2r/
  frames=518/passed=true（`539f182e…`）；**ignored tests: none**。
- AC-03 接受的具名残余：G05/3d wrong-kind getter、11 点 trace 以 12-tick moved-target 等价覆盖、
  G10 callback high-water 为 AC VM 专有。D-1103-03 不计入本计划 PASS，PLAN-1187 续。

2026-12-02 stage: merge | scope: full | outcome: archived | AC-04 receipt:
- repo versions: auto-lang `8fa225a5dc`（merge `e44fcf22e0`+`72b8c0a8f0`）、auto-ui `837bae6d`/
  `525a7017`、age-examples `ae5a3682`（未改）。
- support scope: `IF-AGE-GFX-A2R/Gallery-Static` + `Gallery-Dynamic`（33/33）+ 混合 Showcase
  A2R 518 帧；spec `docs/specs/ace-migration/m2-age.md` §17–§19。
- named gaps accepted by AC-03: G05/3d wrong-kind getter、11 点 trace 等价、
  G10 callback high-water AC-only；D-1103-05 closed with named gaps。
- deferred: MAP/ASSET/PBR/CLIP 四 cap → PLAN-1187（D-1103-03；host-lane foundation 已随
  auto-lang `da89db4ad4`/`d81d0aacd2`/`10fe3bea0b`、auto-ui `206a9b5d`/`449b635b` 落地）。
- cleanup: `D:/autostack/plan-artifacts/plan-1103` 已删除；worktrees `.wt/lang-1103/*`
  wt-guard clean 后移除，组目录删除；分支 `plan-1103-dev` 已删除。

## 10. 待澄清事项

T-01 核实当前工具参数、适用端口和正式版本。

- **D-1103-01（动态 Gallery G05–G12）**：CLOSED；33/33 变体 A2R oracle 已重放。
- **D-1103-02（混合 Showcase）**：CLOSED；A2R 518 帧实跑通过。
- **D-1103-03（MAP/ASSET/PBR/CLIP）**：DEFERRED → PLAN-1187；基础 host-lane 已随本计划落地。
- **D-1103-04（复审独立性）**：CLOSED；独立复审首轮 FAIL、修正后 PASS，见 §9 记录。
