---
plan_id: PLAN-1104
status: archived
feature_name: Platformer 2D 完整项目原生 AC
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-30
plan_revision: 2
current_step: 5
total_steps: 5
depends_on: [PLAN-1097, PLAN-1100, PLAN-981, PLAN-978, PLAN-1078, auto-ui/PLAN-072, ag-examples/PLAN-028]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: [docs/specs/ace-migration/m2-age.md#15]
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1104] Platformer 2D 完整项目原生 AC

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

Windows 原生 AC 跑同源 G2 完整游戏，交 G2 的 IF-AGE-GFX-AC/<cap> 和仓外原生证据。

## 2. 架构方案

复用 1097 的 typed AC 宿主及 1100 的 2D 游戏、资源和 AV 行为。实际用到 1102 的公共端口时按具名接口消费。共用语言切片接 1078 同源 Case。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1104/auto-lang、分支 plan-1104-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1104/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](981-ace-m2-age.md) §5–8、[AGE 当前规范](../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。接 1097 原 T-05/T-06 的 G2 全部 AC 行，以及 981 LANGUAGE/FUSION/PROOF/AUDIT 的 G2 原生格。

**实施入口**。确认1097 的 W2/AC 宿主、1100 正式 G2 AV、实际 2D 公共端口及 1078 所用协议，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。交 1076、AG031 和 1068/985/B；用到公共能力时只消费对应正式交付。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

以 age-examples/games/platformer-2d/tools/verify_game2d.py 的独立 G2-01..09 oracle 和原 V-AC-DESKTOP-PRODUCT/V-AGE-CAP 核机器行为、GPU/输入、资源、错 ABI、关闭及仓外 AC 冷包。禁用机器 dispatch、换成 AV 或漏资源必红。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-native ace-abi，图形验收走上述原入口。

复用同源独立预期，记录源码/资源、Schema、SDK、宿主、平台、实际命令及子终态。已有证据按同一身份和支持范围复用。Windows 的 Linux/WSL 腿按项目裁定登记。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | §5 原分母逐条映射到正式输入、实现入口和原独立预期，缺失依赖可定位到生产方及所需交付。 |
| AC-02 | work | §6 的实际后端、受影响原入口、适用图形行为及负控全部通过。故障后可按原合同恢复，资源完整且可回收。 |
| AC-03 | review | 独立复核冻结版本、原义务、真实行为轨迹和至少一个区分性反例。 |
| AC-04 | merge | 交付合入，发布具名收据，记录 Spec 支持范围及下游消费版本。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结输入和验收行（AC-01）**。核 §5 依赖、§6 命名入口和原分母，记录实际消费版本与运行方式。
  [✅ 已完成 2026-11-30] 身份冻结 + AC 前门逐构造普查 + G2-01..09 / 981 原生格逐行映射；闭包 8 文件在 AC 通道全部具名拒，可达集 = 根回合状态机 + HUD 字形 + Hero 的跳闸/朝向 + Shard `present` 闸，其余逐项具名到生产方，见 §9（T-01 收据）。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
  [✅ 已完成 2026-11-30（有界：DEC-1104-01 = A，agent 默认、待用户确认）] 4 个 AC 方言迁移夹具 + 12 个语言侧 AC 机器 oracle（`acmod_plan1104_game2d`）；共享改动为零（宿主/lowering/前门未动），auto-ui / auto-down / age-examples 零改动，见 §9（T-02 收据）。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
  [✅ 已完成 2026-11-30（有界：DEC-1104-01 = A，agent 默认、待用户确认）] 冻结提交 `2ae78e6d0` 上 `cargo t ace-native` 337/23/19——本批 12 例全 ok；23 红全部为已登记既有债（D-1129-06 ×22、console_out_native_1041 基面红 ×1），不充 PASS；冷包/回收/篡改恢复与六变异负控齐，见 §9（T-03 收据）。
- [ ] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
  [✅ 已完成 2026-11-30] 独立子代理两轮：R1 `needs_fix`（R1-01/02 P2 + 3 条 P3）→ 修复 `836f48a21` → 定向复核 `pass`；R2-01/02（P3，计划文字）已订正，见 §9（复审记录）。
- [ ] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。
  [✅ 已完成 2026-11-30] DEC-1104-01 = **A**（用户裁定）；auto-lang master `51871125f`（合并提交，父 `bd71ace37` + `836f48a21`）+ m2-age.md §15 + 债务 `D-1104-G2-AC-01..04` + 归档 + 两树/分支/组目录/plan-artifacts 清理，见 §9（merge 收据）。

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-11-30 stage: goal | plan_id: PLAN-1104 | plan_revision: r2 | round: 1 | from: drafting | to: work | status: drafting→executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1104/{auto-lang,auto-down}`（lang `plan-1104-dev` @ 基面 `a47671c78`，down detached `456c86a`）| next: work（T-01）。依赖核对：1075/980/981/978/1078/1100/1160/1161 均 archived；1097 `executing`（r13 已签 `IF-1068-AC-DESKTOP`，编译器侧 `acmod` 与宿主侧 `BridgeEngine::Ac` 已阶段落主）；1102/1076/ag-examples 028 为同层并行计划，非本步前置。授权链：用户「完成计划1104」= /auto-plan-goal 全链授权（work→review→merge）。主检出预检：未提交改动仅 `docs/design/**`（11 文件），无代码路径 WIP。

2026-11-30 stage: work（T-01 冻结输入和验收行）| PLAN-1104 r2 | outcome: pass（AC-01：映射成立；缺口逐项具名到生产方与所需交付）| worktree: `D:/autostack/.wt/lang-1104/auto-lang` @ plan-1104-dev（本步零代码改动，tree clean）| code_commit: 无 | task_ids: T-01

**① 输入身份**。AC 的正式输入取 [1100](1100-age-av-game-2d.md) 已交付的同源迁移闭包 `experimental/ace/crates/av/tests/fixtures_plan1100/`（AGE 标准方言；§5「复用 1100 的 2D 游戏」）：`main.at` `3808716cfd0c0988…`、`hero.at` `53e8f4e89d718347…`、`shard.at` `39cb255493604fc8…`（1100 R1-01 改 `diameter: 0.5` 后的值）、`crawler.at` `ccfff5d4c377f85c…`、`gate.at` `5546f6f370c1feda…`、`brink.at` `08929df96f5c20b1…`、`resources.at` `6393b7ec100bc5d0…`、`textkit.at` `725bbf51a9cebf4e…`。上溯原工程 age-examples 主检出 `ea0fc594b2c85620c75b570cda370c31e18b10f0`（只读消费；`games/platformer-2d`、`engine-locks`、`previews/platformer-2d` 无未提交改动）：`src/main.at` `01b1ce4d34e6cf68…`、`hero.at` `8eb8fa0acc78b118…`、`shard.at` `c50bd09a841cf7e2…`、`crawler.at` `e2b89d0c3d02f13b…`、`gate.at` `8e53c816847ed75e…`、`brink.at` `676f86ba5aa73f7c…`、`resources.at` `16c557a630ed6661…`、`textkit.at` `b570f507fe1748b7…`；原预期 `tools/verify_game2d.py` `ad4d74ed9099d99b…`、`checks/platformer_runtime.rs` `105feff9bcf12d34…`、`tools/package_game2d.py` `7ebe489d876665dc…`。锁 `engine-locks/auto-ui-032.json`（generator/runner 二进制 SHA 逐字节门）沿 1100 收据②，本步复核未变。

**② AC 入口与版本（实核）**。`ac-native build-module <file.at> --output <dir>`（`experimental/ace/crates/native/src/bin/ac-native.rs:63`；本 worktree dev 构建 sha256 `f9275de10a54854c97129bcb…`）→ `acmod::build`（`crates/native/src/acmod.rs:120`，1097/1160 交付）→ 共享组件前门 `compile_component_event_program_allow_stateless`（**age-component profile**，单文件、单 `node`）→ `ac.mod/1` 回执 + `.acmod.dll`；装载/派发面 `acmod_load`（1161）。真窗口宿主：auto-ui 主检出 `9546befe605270ada2eb2e0c9f72759b7749dcdf`（1097 r13 消费的同一提交）`crates/auto-ui-runtime/examples/ace_node_desktop_window.rs`，`AUTO_UI_ENGINE=ac`。1097 已签边界：Windows x64、`state.mode: module`、状态 cell 仅 `i32` 标量、`Str` 载荷与 `str`/record 状态 cell 拒、handler ≤3 个 `i32` 载荷、窗口输入一律铸 `Str`（**无 `int` 载荷的窗口产者**）。

**③ 原分母 → AC 通道逐行映射（AC-01）**：

| 原义务（G2-01..09 及原 native 格） | AC 实现入口 | 原独立预期 | 判定（实测） |
|---|---|---|---|
| G2-06 集齐到目标胜/未齐不胜/终局冻结（根 `state`/`coins`） | `acmod` 根组件机器码 handler `Got`/`Reached`/`Perished` | 1100 `p1100_root_round_*`（同源独立预期） | **部分**：胜/负/冻结可达，fresh Enter 新 Run 不可达（P-06）。根组件在组件前门过（块形载荷 handler + 嵌套 `if`，11 导出） |
| G2-09 HUD 文本 n/3 与胜败相位 | 文本叶 thunk `acmod.text.<n>.v1` | 原 `textkit.at` 两函数体逐字 | **部分**：HUD 文本可达（须把 `textkit` 两函数并入根模块：`use` 不可用）；音频 cue/PCM 不可达（P-04） |
| G2-08 帧与朝向：`facing` 随输入 | Hero 组件机器码 | 1100 `p1100_hero_tick_facing_follows_input` | **部分**：朝向可达，帧/图集收口不可达（P-08）（触发须由 `Life.Tick` 改为无载荷消息：`Life.*` 只在 age-package 面） |
| G2-02 接地单跳的跳闸（纯逻辑） | Hero 组件机器码 | 1100 `p1100_hero_tick_jump_gate_and_pose` | **部分**：跳闸可达；`vy = 8.0` 与 `pose_for` 的 `vy > 0.0` 不可达原形（float cell 赋值在 verify 被拒 `expected i32, found f32`）——AC 输入以 int 投影承接其可达值域 |
| G2-04 一次性收集的 `present` 闸 | Shard 组件机器码 | 1100 `p1100_shard_instances_isolated_…` | **部分**：逐字 Shard（含 `emit .Got(1)`）的 `Grab` handler 属 `body_foreign`（980 #6o 合同：不铸检查函数），AC 模块**无该入口且构建 exit 0**（静默省略，见 ④-c）；去掉 `emit` 后闸可达，relay 另记不可达 |
| G2-01 真实输入→位移、释放停止；G2-02 物理跳；G2-03 碰撞 | 无 | `vm_win_route_budget_and_enter`、`vm_fail_routes_and_won_freeze` | **不可达**（1100 P-01 同源；AC 另缺 float cell） |
| G2-05 巡逻/触敌；G2-07 相机；G2-09 音频/PCM | 无 | `host_frames_hud_foe_camera_pixels_and_fresh_run`、`host_pcm_route_bit_exact`、`resound` | **不可达**（1100 P-02/03/04 同源） |
| 场景行、实例行、17 资源（`shape2d`/`mesh2d.*`/`material2d.*`） | 无 | `p1100_scene_rows_observe_frozen_level_values` | **不可达**：`view-2d`、资源模块只在 age-package 面，`acmod` 无包车道 |
| IF-AGE-GFX-AC：独立 GPU / 输入 | `BridgeEngine::Ac` 真窗口 | 1097 V-AC-DESKTOP 证据面 | **部分**：根组件文本可由机器码在真窗口出帧；**输入不可达**（根 handler 均 `int` 载荷，窗口无 int 产者）——T-03 实测后定 |
| V-R-PACK / 仓外 AC 冷包、关闭回收、错 ABI | `acmod_load` 回执绑定 + 模块副本 | 1160/1161 `acmod_*` 负控 | **可达**（对根/Hero/Shard 模块） |
| V-R2-MEDIA 像素/PCM、真实键鼠试玩；V-R-FAIL 发行包故障注入；`verify_game2d.py --controls` | 无 | 原 verifier | **不可达/未运行**：原 verifier 验旧 VM 链且钉 `4ebc51ce` 树制品 SHA（1100 ④ 同口径，AG014/AG026 收据复用） |

**④ 逐构造普查（`ac-native build-module`，探针为临时件，留 `plan-artifacts/plan-1104/t01-probe/`）**：
- a. 闭包 8 文件逐一 **rc=1**：`main.at` → ``source.unsupported: `use` is not part of this source profile``；`hero/shard/crawler/gate/brink.at` → ``source.age.structure: unexpected token in a `model` field `name type = init``（**订正，复审 R1-01**：该结构诊断来自各文件的 `view-2d` 块——包面成员；不是 float 所致。`float` 在组件面**可作 model 类型解析**，未赋值的 float cell 甚至能出 rc=0 的回执（`type: float`、载体却是 i32 宽 4，债务候选）；float 只在**被赋值或参与比较时**于 verify 被拒 `source.type-mismatch: expected i32, found f32` / `i32 vs f32`）；`resources/textkit.at` → ``source.age.slot: expected `node` at the declared `node` slot``（非组件模块）。
- b. 组件面**通过**：类型化/`var` int model、块形载荷 handler `on { .Got(ph) -> {…} }` 与无载荷臂、handler 内嵌套 `if` 与 `let`、同模块 `fn` helper（须在 `node` 之后）、`text f(x) {}` 文本叶、`node Name(p: int)` 头（参数在 handler 内不可引用：`no local named`）、`bool` 字段、除乘减与负字面量。
- c. 组件面**拒**：`use`（单段与点分两形）、`Life.Tick`、`view-2d`、被赋值的 float cell（verify）、`float` 字面量比较（`source.type-mismatch: i32 vs f32`）、指令形带载荷 handler `on Got(ph) {}`、含 `emit` 的 handler（**无入口而非具名拒**）。其中 `Life.Tick`/指令形载荷/`fn` 置于 `node` 之前三例只给出 `source.age.structure: expected <X> at the declared <slot> slot` 结构诊断——能定位但**未具名到"该构造不在组件面"**（债务候选，见 KNOWN-DEBT）。

**⑤ 缺失依赖 → 生产方 / 所需交付**：
- **AGE 包车道 → AC**（`use` 多模块、`view-2d` 场景行、资源模块、`Life.Tick`、实例行）：`acmod` 只消费 `compile_component_event_program*`；owner = AC 宿主线（1097 后继 / 1102 公共域 AC），需「`compile_age_package` → 可加载模块」产品通道。
- **float 状态 cell 与 float 运算**：`acmod` 的 cell/帧载体仅 `i32`/`i64`（`AcmodEntry.params` 注释的冻结私有 ABI）；owner = 1160 后继（Design 63）。
- **`emit` 的 host 车道**：`body_foreign` handler 的 AC 入口缺席且构建不告警；owner = 980 #6o 合同持有方（事件会话线，1106 同源），至少应给构建期具名告警/回执标注。
- **物理/输入快照/巡逻/相机/音频/触发/`components2d` 块/Enter 新 Run**：1100 P-01..P-08 同源，生产方不变。
- **窗口 `int` 载荷产者**：1097 r13 具名边界；owner = 1097/宿主线。

**本会话测试时间表（T-01）**：`ac-native` dev 冷建 57.6s（启动时机器上 7 个外部 rustc/cargo 进程，属其他 agent 构建；本步只做定向构建，未启动统一组）；闭包探针 8 次 rc=1 合计 <1s；逐构造普查四轮 43 构造，各 <0.3s。未新增用例。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14），归专用 Linux 环境，不判红不充 PASS。

**结论**：AC 通道上可达 4 格（根状态机、HUD 字形、Hero 跳闸+朝向、Shard `present` 闸）与冷包/回收/错 ABI 一族；G2-01/03/05/07、音频像素、场景资源、真实输入、发行包**不可达**。§6「禁用机器 dispatch、换成 AV 或漏资源必红」对不可达格无从成立——T-02 形态取决于 §10 DEC-1104-01。

**next**：work（T-02，形态见 §10）。

2026-11-30 stage: work（T-02 接通正式入口）| PLAN-1104 r2 | outcome: pass（有界：DEC-1104-01 = A，agent 默认、**待用户确认**）| worktree: `D:/autostack/.wt/lang-1104/auto-lang` @ plan-1104-dev（clean）| code_commit: auto-lang `2ae78e6d0`（基面 `a47671c78`；4 夹具 + 1 测试文件 + `Cargo.toml` 一条 `[[test]]`）| auto-ui `9546befe` / auto-down `456c86a` / age-examples `ea0fc59`：**零改动** | task_ids: T-02

**① 迁移输入（`experimental/ace/crates/native/tests/fixtures/plan1104_ac/`，AC 组件方言，逐行映射 PLAN-1100 迁移闭包，上溯 age-examples `ea0fc59` `games/platformer-2d/src/`）**：`root.at` `a5146625adf5b1e4…`、`hero.at` `8d5b9f5cf85670d2…`、`shard_guard.at` `7250ec406391b25a…`、`shard_emit.at` `04f6d746d5544d41…`。其余四模块（`crawler`/`gate`/`brink` 的 handler 全带 `emit`；`resources` 非组件）无可迁面，不入闭包。

| 迁移面 | 1100 迁移闭包 | AC 输入 | 原因（T-01 实测） |
|---|---|---|---|
| 7 行 `use` | 有 | 不迁；`textkit` 两函数**函数体逐字**并入根模块（仅去 `pub`） | 组件面 `source.unsupported: use…` |
| `view-2d { … }`（7 实例行 + 7 `shape2d`） | 有 | 不迁 | 只在 age-package 面 |
| 根 `node Game` 的 `model`/`msg`/`view`/`on` | — | **逐字不变**（用例按字节对账：1100 根去掉 `view-2d` 块 == AC 根） | — |
| `on Life.Tick { … }`（Hero） | 指令形 | 无载荷消息臂 `on { .Tick -> { … } }` + `msg { Tick }` | `Life.*` 限定名只在 age-package 面 |
| `vy float = 0.0` / `vy = 8.0` / `vy > 0.0` | float | **int 离散投影** `vy int` / `8` / `vy > 0` | AC 状态 cell 仅 i32；可达值域 {0, 8} 上逐值一致（重力步在前门外，值域封闭） |
| `node Hero(bx: float, by: float, tint: Material2D)` / `node Shard(cx, cy, geo, tint)` 参数头 | 有 | 不迁 | 场景侧；组件面 handler 内不可引用 node 参数 |
| `emit .Got(1)`（Shard `Grab`） | 逐字保留 | `shard_guard.at` **不迁**；`shard_emit.at` 逐字保留（边界用例） | `body_foreign` handler 在 AC 模块无入口（980 #6o） |
| `text "0" (text: .pose)` 观察叶、`snap` 字段、纯 helper | 有 | 逐字保留（`pose_for` 仅 float→int） | — |

**② 实现入口（零共享改动）**：`acmod::build`（1097/1160）出 `ac.mod/1` 模块，`acmod_load`（1161）回执绑定装载；派发/读回全部走回执具名的机器导出（handler 帧 `(i32) -> i32`、seed 帧 `(i32×N) -> i32`、文本 thunk `(i64, i32) -> i32`）。`crates/native/Cargo.toml` 仅新增 `[[test]] name = "acmod_plan1104_game2d"`；`ace-native` 固定组（`-p ace-native --lib --tests`）自动纳入。**provider 侧无需修复**：T-01 普查未发现被本闭包触发的 lowering/前门缺陷。

**③ 语言侧 AC 永久 oracle（`experimental/ace/crates/native/tests/acmod_plan1104_game2d.rs`，12 例，调试/测试 profile）**：

| 用例 | 行为与独立预期 | 实测（×5，含进程启动） | ≤10s |
|---|---|---|---|
| `p1104_root_is_the_1100_node_and_the_original_textkit_bodies` | 同源对账：AC 根 == 1100 根去 `view-2d`；两字形函数体 == `textkit.at` | 28–31ms | ✅ |
| `p1104_root_receipt_matches_the_source_oracle` | 回执按源写：2 cell、init/seed(2)/三 handler(各 1 个 int 载荷)/2 文本叶+thunk；装载校验过；初局 (0,0) | 277–318ms | ✅ |
| `p1104_root_round_win_requires_all_shards` | G2-06：三币+抵门 ⇒ (1,3)；两币/零币抵门不获胜 (0,2)/(0,0) | 322–372ms | ✅ |
| `p1104_root_round_fail_and_endstate_freeze` | G2-06：Perished ⇒ (2,0)；Won 后 Perished 不改局 (1,4)；Failed 后集齐抵门 (2,3)；第三实例隔离 | 308–566ms | ✅ |
| `p1104_hud_text_follows_the_round` | G2-09 文本面：thunk 出 `["0","Playing"]`→`["2","Playing"]`→`["3","Won"]`；败局 `["0","Failed"]` | 285–367ms | ✅ |
| `p1104_hero_jump_gate_and_pose` | G2-02/08：静止 idle(0)；接地按跳 vy=8；空中再按无二跳；rise(2)/fall(3) | 280–352ms | ✅ |
| `p1104_hero_facing_follows_the_input_word` | G2-08：右走 run/朝右；左走 run/朝左；无输入保持朝向 | 281–413ms | ✅ |
| `p1104_shard_present_guard_is_one_shot` | G2-04 闸形：首 Grab 清、再 Grab 不变、他实例不受影响；零载荷 Grab 在成帧前具名拒 | 287–403ms | ✅ |
| `p1104_shard_with_emit_has_no_machine_entry` | **如实边界**：含 `emit` 的 Shard 构建成功但无 handler 入口；派发具名拒、状态不动 | 265–364ms | ✅（边界，非通过） |
| `p1104_named_mutations_break_the_original_oracle` | 六变异必红（`winatfirst` 取自原 verifier；其余为语句级变异，`keepcoin` 不是原 `misscoin`——后者删的是 `emit`）：`winatfirst`⇒(1,2)、`ph==2`⇒(0,3)、`keepcoin`⇒present 1、`vy=9`、姿态阈值反向⇒3、朝向⇒1；变异模块 SHA ≠ 原 | 588–747ms | ✅ |
| `p1104_closure_original_shape_is_refused_by_the_ac_door` | 1100 根（`use`）具名拒；Hero（`view-2d` 块）与 `Life.Tick` 结构诊断拒；AC Hero 只把 `vy` 换回 float ⇒ verify 拒 `expected i32, found f32`；载荷个数不符在前门拒 | 66–113ms | ✅ |
| `p1104_off_repo_cold_copy_release_and_tamper` | 仓外冷包（系统临时目录，中文+空格路径）装载并跑胜路线；释放后文件可删（无残留映射）；篡改 1 字节 ⇒ `acmod.module.mismatch`，先于任何调用 | 292–499ms | ✅ |

整组 `--test-threads=1` **12 passed / 1.1–1.2s**。**判别力**：状态变化只能来自回执具名的机器导出（进程内该路径无解释器）；每个变异断言的是分歧的**值**而非锚点。

**④ 未接通的入口（具名 pending，生产方 / 解锁动作）**：
- **G2 根组件真窗口（GPU 帧 + 脚本 typed 派发）**：auto-ui 验收 example `ace_node_desktop_window` 对单文件 `--source` 只走 AV 臂（`NodeDesktopBridge::load`），AC 运行通道（`run_vm.rs` `AUTO_UI_ENGINE=ac` → `run_ace_node_desktop_app_entry_with_access`）吃多单元工程夹具；为 G2 开真窗口须改 auto-ui 宿主产品面（example 加引擎开关或新增多单元夹具），属 1097 在途写面。**本计划 auto-ui 零改动**，该格记 pending。
- **宿主后端（1161 `AcGuestEngine`）对 G2 的派发**：语言侧用例的成帧前 arity 检查是测试侧镜像；产品宿主的同类检查由 1097 `ace_node_desktop_scalar_payloads_cross_and_str_payloads_are_refused` 承担，对 G2 源未单测（同上，需 auto-ui 构建）。
- 其余同 T-01 ⑤。

**本会话测试时间表（T-02）**：`ac-native` dev 增量构建 48s（首次编译测试目标；启动时机器 8–12 个外部 rustc/cargo 进程，属其他 agent 构建）+ 1.8s（其后）；`acmod_plan1104_game2d` 迭代 6 轮，每轮 ≤2.6s；rustfmt `--check` exit 0；新测试文件编译零警告（库与依赖的预存警告非本批）。新增用例 12 个，行为与时长见 ③。未运行图形/GPU/窗口用例。

**Work-AC 结果**：AC-02 的可达格全部有机器 oracle；不可达格逐项具名。**next**：work（T-03，冻结组并集）。

2026-11-30 stage: work（T-03 跑实际行为与负控）| PLAN-1104 r2 | outcome: pass（有界：DEC-1104-01 = A，agent 默认、**待用户确认**）| worktree: `D:/autostack/.wt/lang-1104/auto-lang` @ plan-1104-dev（clean）| code_commit: auto-lang `2ae78e6d0` | task_ids: T-03

**适用集（DEC-1104-01 口径）**：可达行为 = T-02 ③ 的 12 例（机器码读回 + 冷包 + 回收 + 篡改 + 六变异 + 原形拒）。**不可达（具名 pending）**：

| # | 原 G2 / native 义务 | 缺失依赖 | 生产方 / 所需交付 |
|---|---|---|---|
| P-01 | G2-01 输入→位移；G2-02 物理跳（重力/位移/接地服务）；G2-03 碰撞 | `input.snapshot`、`refs.*.move_and_slide/grounded`、带载荷 `Life.Tick(dt)`、`solid2d`；AC 另缺 float cell | 1100 P-01 同源 + AC float 状态载体（1160 后继，Design 63） |
| P-02 | G2-05 巡逻/触敌；`trigger` | `components2d patrol`（前门无 owner） | 1100 P-02 同源 |
| P-03 | G2-07 相机夹界 | `camera2d` | 1100 P-03 同源 |
| P-04 | G2-09 音频 cue/PCM、音画预算 | `audio`/`cue` 块、`sfx.play` | 1100 P-04 同源 |
| P-05 | G2-04 relay 到根的计数真值；真销毁；G2-03/05/06 relay 运行真值 | `emit` handler 的 AC 入口（`body_foreign` 无检查函数）；`obj.despawn` | 事件会话线（1106 同源）/ 980 #6o 合同持有方 |
| P-06 | G2-06 终局 fresh Enter 新 Run | `ag_round_request` | 1100 P-06 同源 |
| P-07 | 场景行、实例行、17 资源 | `acmod` 无 AGE 包车道（`use`/`view-2d`/资源模块） | AC 宿主线：`compile_age_package` → 可加载模块 |
| P-08 | HUD/`atlas` 槽、帧收口；`vy` 的真实浮点语义 | `components2d` 块；float cell | 1100 P-08 同源 + float 状态载体 |
| P-09 | **G2 根组件真窗口**（GPU 帧、脚本 typed 派发、窗口关闭回收）与宿主后端（1161）对 G2 源的派发 | auto-ui 验收 example 对单文件 `--source` 只走 AV 臂；AC 运行通道吃多单元工程夹具 | 1097 宿主线：example 加引擎开关或新增 G2 多单元夹具；交付后重开本格 |
| P-10 | 仓外 **发行包**（release ZIP 冷解压/真实键鼠/音频）；V-R-FAIL 发行包故障注入 | 无 AC 游戏发行包产物（可达集只有组件模块） | 978/AG SDK 线 + P-09 |
| P-11 | 原 `verify_game2d.py --controls` | 验旧 VM 链且钉 `4ebc51ce` 树制品 SHA（无留存件） | AG014/AG026 收据复用（1100 ④ 同口径）；本步复核工具与锁哈希未变 |

**负控与判别力**：① 六具名变异（`winatfirst`/`ph==2`/`keepcoin`/`vy=9`/姿态阈值反向/朝向）在测试内断言「变异后值 ≠ 原预期」，且变异模块字节 ≠ 原模块；② 原 1100 闭包根（`use`）具名拒，Hero 在其 `view-2d` 块结构拒，`Life.Tick` 结构拒，被赋值的 float cell 于 verify 拒，载荷个数不符在前门拒；③ 含 `emit` 的 Shard **构建 exit 0 但无入口**——派发具名拒、状态不动（边界，非通过；构建期不告警 = 债务候选）；④ 篡改模块 `acmod.module.mismatch` 先于任何调用；⑤ 释放后文件可删（无残留映射）。**未做**：修复前红实录（本批无 provider 修复，无可录的红）；真窗口/像素/PCM（P-09/P-10）。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14），归专用 Linux 环境，不判红不充 PASS。

**固定组（冻结提交 `2ae78e6d0`，worktree 单实例）**：

| 组 | 结果 | 准备 / 运行 |
|---|---|---|
| `cargo t ace-native` | 360 run：**337 passed / 23 failed / 19 skipped**；`acmod_plan1104_game2d` 12/12 ok、`acmod_loadable_module` ok、`acmod_publish` ok | 准备 `python scripts/fixed-tests.py ace-native --prepare-only` exit 0 / **577.6s**（新 worktree 冷建，启动时 5 个外部构建进程）；执行 `--run-prepared` exit 1 / **53.5s**（driver 37.5s） |

**23 红归属（具名，不充 PASS；与本批 diff 无关——本批只新增一个测试目标、一组夹具和一条 `[[test]]`）**：`sched_m2_1067` ×22 = **D-1129-06**（默认工具档 ``mn.infra: rust-lld: undefined symbol: mn_pio_state_address``，由 `ac_sched_runtime.lib` 引用；调试工具档下转绿，owner=调度器运行时工具档准备）；`conformance$console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` ×1 = 基面即红（`pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA`，KNOWN-DEBT 已记）。**调试工具档重放**（同一冻结提交 `836f48a21`，`--prepare-only --debug-tools` exit 0 / 59.9s，prepared `73ebd99c322b818d-debug`；`--run-prepared` exit 1 / 51.2s）：360 run，**358 passed / 2 failed / 19 skipped**，本批 12/12 ok。22 条 `sched_m2_1067` 中 21 条转绿（与 D-1129-06 所记一致）；余 2 红同一家庭——`pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA`（`conformance$console_out_native_1041::out01_…` 与 `sched_m2_1067$scheduler_candidate_runs_out_of_repo_kernel32_only`），属基线既有债、非本批触面，不充 PASS。19 skipped = 原条件排除（非本批）。

**组选择理由**：改动触面 = `crates/native` 的测试目标与 manifest → 完整职责组 `ace-native`。`ace-abi`、`ace-av`、`ace-lowering`、根 crate **不选**：库源、共享 AST/语义/IR、前门、lowering 零改动；1100 的 AV oracle（`av/tests/cases/plan1100_platformer2d_av.rs`）与夹具只被本批 `include_str!` 读取、未被改写。

**本会话测试时间表（T-03）**：见上表；逐例（组内 nextest 计时）最慢 `named_mutations` 1.43s，其余 ≤0.59s，全部 ≤10s。新增用例 12 个（T-02 ③ 表）。未运行图形/GPU/窗口用例。

**Work-AC 结果**：AC-01 **pass**（T-01）；AC-02 **有界 pass**（适用集 12 例 + 负控齐；P-01..P-11 具名 pending，其中 P-05/P-09/P-10 与「漏资源/真窗口/发行包必红」的原合同格未闭合）；AC-03/AC-04 归 review/merge。**规范增量（建议稿，merge 落盘）**：add `docs/specs/ace-migration/m2-age.md` §15「Platformer 2D 的 AC 有界接管（PLAN-1104）」——登记 AC 组件方言迁移闭包、可达机器格、`emit` handler 无入口边界、具名 pending；按 §5 SD-01（modify，`supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]`，新增节 `#15`）；`touched_goals: [GOAL-002]`。**债务候选（merge 登记 KNOWN-DEBT）**：P-01..P-11；外加「`acmod` 对 `body_foreign` handler 静默省略、构建期不告警」与「组件面 `Life.Tick`/指令形载荷/前置 `fn` 只给槽位结构诊断、未具名到构造」两条。

**handoff**：stage: work | plan_id: PLAN-1104 | plan_revision: r2 | outcome: pass（有界，DEC-1104-01 = A 待用户确认）| worktree_path: `D:/autostack/.wt/lang-1104/auto-lang` | branch: plan-1104-dev | base_commit: `a47671c78` | code_commit: `2ae78e6d0` | dependency_revisions: auto-ui `9546befe`（只读，零改动）/ auto-down `456c86a` / age-examples `ea0fc59`（只读）| task_ids: T-01, T-02, T-03 | evidence: §9 三份收据；原始日志 `plan-artifacts/plan-1104/t01-probe/`、`t03/` | blockers: 无执行阻塞；**DEC-1104-01 待用户裁定（阻 T-05）** | next_responsible_role: review（T-04，review_scope: final；重点：① AC 方言迁移的忠实度（`vy` int 投影、`Tick` 消息化、`emit` 去留）；② 适用集是否如实、P-01..P-11 有无被静默省略的可达行；③ 测试侧 `dispatch` 的成帧前检查是否掩盖产品宿主缺口）。

2026-11-30 stage: review | review_scope: final | reviewer_identity: **独立子代理（独立上下文，非执行者会话）**；结论由磁盘工件 + 自跑 12 例 + 逐例计时 + 5 组夹具变异（每次 `git checkout --` 复原，末尾 tree clean）+ 原形负控 + 16 条边界探针裁定 | PLAN-1104 r2 | outcome: **needs_fix** | worktree: `D:/autostack/.wt/lang-1104/auto-lang` @ plan-1104-dev（复审前后 clean）| reviewed_commit: `2ae78e6d0` | base: `a47671c78` | dependency_revisions: auto-ui `9546befe` / age-examples `ea0fc59`（零改动）

**复审自跑**：`acmod_plan1104_game2d` 12/12（in-test 1.05s；逐例 ≤0.28s，含进程启动）。**变异**：M1 `coins == 3`→`== 2` ⇒ 5 例红；M2 `facing = -1`→`1` ⇒ 2 例红；M3 `vy > 0`→`< 0` ⇒ 2 例红；M4 删 `present = 0` ⇒ 2 例红；M5 跳闸 `grounded == 1`→`!= 9` ⇒ 1 例红；未变异对照 12/12。**同源保真**（复审自行字节对账）：`root.at` node == 1100 `main.at` node 去 `view-2d`；两字形函数 == 原 `textkit.at`（含注释行，仅去 `pub`）；`snap_axis`/`snap_jump` 逐字；`pose_for` 仅两处 float→int；未发现未登记差异。**遗漏扫描**：无被静默省略的可达义务（Crawler/Gate/Brink 只有 `emit` handler、无机器入口；参数头可过门但 handler 内不可引用）。测试侧 `dispatch` 的成帧前检查**不掩盖**产品宿主缺口（auto-ui `9546befe` `AcGuestEngine::dispatch`/`call_entry` 自有具名拒：缺 handler、载荷个数、非 i32 载体）。**健康**：rustfmt exit 0；diff 无新增打印/`#[ignore]`/TODO；`LIT`/`FREE` 输出来自 `text-runtime/src/lib.rs`（不在 diff）。

**findings**：

| ID | 级别 | 发现 | 证据 | 纠正 |
|---|---|---|---|---|
| R1-01 | **P2** | T-01 ④-a/④-c 把 1100 Hero 的结构诊断归因于 float，错 | 探针 `vy float = 0.0`（未赋值）**rc=0**，回执 `type: float`/`width: 4`/seed `params: ["i32"]`；1100 Hero 去 `view-2d` ⇒ `expected spacer at the declared bare-tag slot`（`Life.Tick`）；1104 Hero 加 `view-2d` ⇒ 同一「model field」诊断；1104 Hero 仅 cell 换 float ⇒ `verify source.type-mismatch: expected i32, found f32` | 订正 T-01 ④-a/④-c 与 ③ 表（G2-02/06 行）；新增债务候选「未赋值的 float cell 出 rc=0 回执、载体却是 i32」 |
| R1-02 | **P2** | 无任何用例证明 float cell 被拒——而这正是 `vy` 投影的依据 | 同上 | `p1104_closure_original_shape_is_refused_by_the_ac_door` 增 float cell 断言（实测 `expected i32, found f32`）；改文档注释 |
| R1-03 | P3 | 台账自相矛盾：§10 称 G2-06「整行可达」而 P-06 记其 fresh Enter pending；T-02 未勾 | 计划文本 | G2-06 两处改「部分」；T-02 勾 |
| R1-04 | P3 | 测试内名 `misscoin` 不是原 verifier 的 `misscoin`（原变异删 `emit`） | `verify_game2d.py` `MUTANTS` | 改名 `keepcoin`，计划表同步 |
| R1-05 | P3 | 冷包用例忽略 `remove_dir_all` 错误、panic 时泄漏临时目录 | `%TEMP%` 残留 `p1104-cold-27104-6`（旧用例所留，已删） | 冷包目录并入测试 `Scratch`，drop 即删 |

**AC 证据映射**：AC-01 partial（映射齐全但 ④-a/c 归因错）；AC-02（work）有界 partial（适用集通过；P-05/09/10/11 未闭）；AC-03 fail（R1-01/R1-02）。**规范增量**：SD-01 与 frontmatter 一致，§15 为下一节号，须带上订正后的 float 边界。**next**：work（R1 修复）。

2026-11-30 stage: work（R1 修复）| PLAN-1104 r2 | outcome: pass（findings 全闭）| code_commit: auto-lang `836f48a21`（基面 `a47671c78`；1 文件，仅测试）| task_ids: T-02/T-03（重验）

**逐项闭合**：R1-01 closed（T-01 ④-a/④-c、③ 表 G2-02/G2-06 行、§10 分母句已订正）｜R1-02 closed（float cell 断言加入并在 `836f48a21` 实测通过）｜R1-03 closed（G2-06 两处改「部分」；T-02 已勾）｜R1-04 closed（`keepcoin`）｜R1-05 closed（冷包目录随 `Scratch` 删除；残留目录已清，运行后 `%TEMP%` 无 `p1104` 残留）。**check → finding/invariant 映射**：R1-02 → `p1104_closure_original_shape_is_refused_by_the_ac_door`（float cell 必拒）；R1-04 → `p1104_named_mutations_break_the_original_oracle`（改名后断言不变仍红）；R1-05 → `p1104_off_repo_cold_copy_release_and_tamper`（通过且无残留）；其余 9 例未受修复触及。**复跑**（`836f48a21`）：12/12；三个被改用例逐例 ×5：拒收用例 71–122ms、变异用例 487–517ms、冷包用例 234–273ms；rustfmt `--check` exit 0。**固定组**（新冻结提交 `836f48a21`）：准备 exit 0 / 14.3s（增量，prepared `73ebd99c322b818d`）；执行 exit 1 / 50.8s（driver 35.5s）：360 run，**337 passed / 23 failed / 19 skipped**——与 `2ae78e6d0` 逐数相同，本批 12/12 ok，红项仍只在 `conformance`（`console_out_native_1041` ×1）与 `sched_m2_1067`（×22，D-1129-06）。**next**：review（定向复核 R1-01..05）。

2026-11-30 stage: review | review_scope: final（定向复核 R1-01..05）| reviewer_identity: **独立子代理（同一独立上下文的复审代理；自跑）** | PLAN-1104 r2 | outcome: **pass** | worktree: `D:/autostack/.wt/lang-1104/auto-lang` @ plan-1104-dev（复核前后 clean）| reviewed_commit: `836f48a21` | base: `a47671c78`

**finding 闭合**：R1-01 closed（订正后的归因与复审探针一致）｜R1-02 closed（新断言在；**区分性反例**：把 `hero.at` 的 `vy` 改回 float ⇒ 8 passed / 4 failed，拒收用例与其余三例均以产品路径的 `verify source.type-mismatch: expected i32, found f32` 失败；夹具复原后 clean、哈希回 `8d5b9f5c…`）｜R1-03 closed｜R1-04 closed（断言实质不变）｜R1-05 closed（冷包目录在 `Scratch` 内，运行与变异运行后 `%TEMP%` 均无 `p1104*`）。**复核对跑**：`acmod_plan1104_game2d` 12/12（in-test ≈1.0s）；三个被改用例逐例 67–72ms / 398–535ms / 234–378ms；rustfmt exit 0；修复 diff 无新增打印/`#[ignore]`/TODO；测试目标零警告（库的预存警告不在本批）。**新发现**（P3，仅计划文字，已随本记录订正）：R2-01 T-03 负控段②仍用旧归因——已改；R2-02 §10 分母句「4 行部分」与所列 5 个 ID 不符、③ 表 G2-08/09 标「可达」实则各自只通一部分——改为「5 行部分」，③ 表 G2-08/G2-09 改「部分」。

**AC 证据映射（review 终）**：AC-01 **pass**（映射齐全、归因订正后与探针一致）；AC-02 **有界 pass**（DEC-1104-01 口径：适用集 12 例 + 六变异 + 原形/float/emit 边界负控 + 冷包回收；P-01..P-11 具名 pending）；AC-03 **pass**（独立上下文两轮：R1 `needs_fix` → 修复 `836f48a21` → 定向复核 `pass`；区分性反例：夹具 `coins == 2`⇒5 红、float cell⇒4 红、五组夹具变异全红）；AC-04 归 merge。**规范增量定稿**：SD-01 modify `docs/specs/ace-migration/m2-age.md`，新增 §15「Platformer 2D 的 AC 有界接管（PLAN-1104）」（须含订正后的 float 边界）；`supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]`；`new_spec_components: [docs/specs/ace-migration/m2-age.md#15]`；`touched_goals: [GOAL-002]`。

**pending_closeout_gates（merge 持有）**：**DEC-1104-01 的用户确认（阻 T-05）**；m2-age.md §15 落盘；KNOWN-DEBT 登记 P-01..P-11 与三条债务候选（`acmod` 对 `body_foreign` handler 静默省略、构建期不告警；组件面 `Life.Tick`/指令形载荷/前置 `fn` 只给槽位结构诊断；未赋值的 float cell 出 rc=0 回执而载体为 i32）；归档；wt-guard + 清两树与组目录；plan-artifacts/plan-1104 全删（含 `review-probe/`）。**固定组**：`836f48a21` 上 `cargo t ace-native` 默认档 337/23/19、调试工具档 358/2/19（work 记录，review 未重跑；红项均为已登记既有债，不充 PASS）。**next**: merge（T-05），待用户裁定。

**DEC-1104-01（用户裁定 2026-11-30）= A 有界交付**。用户回复「choose A」。T-02/T-03 期间按 agent 默认 A 推进的实现自此获得确认；AC-02 按「适用集」口径验收。

2026-11-30 stage: merge | plan_id: PLAN-1104 | plan_revision: r2 | scope: final | outcome: pass | delivery: auto-lang master **`51871125f`** | archive: `docs/plans/archive/1104-age-ac-game-2d.md` | next: done

**合入**：`git merge --no-ff plan-1104-dev`（分支 `2ae78e6d0`、`836f48a21`，基面 `a47671c78`）对 master 自动合并无冲突；唯一同时被两侧改动的文件是 `crates/native/Cargo.toml`（本批只加一条 `[[test]]`）。**如实记录**：我停在不提交的合并暂存态做合并后复验时，另一会话（1097 的 agent）在 master 上提交其计划簿记，该次提交连带带走暂存的合并——`51871125f` 的父提交是 `bd71ace37` + `836f48a21`、内容即本合并，但提交说明是 1097 的（`docs(plans): 1097 V-AC-WAVE2 baseline 70/107…`）。代码落点正确、无历史改写；仅提交说明不指向本计划，以本收据与本计划的归档提交为准。

**合并后复验（master 合并树，`cargo test -p ace-native --test acmod_plan1104_game2d`）**：`ACE_TEXT_RUNTIME_LIB` 取绝对路径时 **12/12**（两次，1.16s / 1.33s；同一二进制另直跑 6 次 12/12，1.04–1.33s）。**首次复验红实录（非代码缺陷）**：我把 `ACE_TEXT_RUNTIME_LIB` 设成了相对路径（`cygpath -w` 不补绝对路径；`cargo test` 的工作目录是 crate 目录），10 例在 `acmod::build` 的 `expect("module build")`（`acmod_plan1104_game2d.rs:89`）失败、2 例（不构建模块者）通过；改为相对路径直跑同一二进制可复现同型结果，改绝对路径后全绿。合并后未重跑整个 `ace-native` 组：合并树相对分支冻结提交 `836f48a21` 的差异只有 1097/1166 的文档与 `Cargo.toml` 的无冲突自动合并，固定组证据沿用 work/review 记录（默认档 337/23/19、调试工具档 358/2/19）。

**收据（IF-AGE-GFX-AC / G2，有界）**：
- **平台**：Windows x64；`ac.mod/1`、`state.mode: module`；后端与 ABI 沿 1097 `IF-1068-AC-DESKTOP`（Windows x64、`i32` 标量 cell、≤3 个 `i32` 载荷）。
- **源**：`fixtures/plan1104_ac/{root,hero,shard_guard,shard_emit}.at`（哈希见 T-02 收据①）；上溯 PLAN-1100 迁移闭包与 age-examples `ea0fc594b2c85620c75b570cda370c31e18b10f0`。
- **宿主/编译器**：auto-lang `51871125f`；auto-ui `9546befe605270ada2eb2e0c9f72759b7749dcdf`（只读，零改动）；auto-down `456c86a`（零改动）。
- **独立预期**：原游戏规则（三枚抵门胜、未齐不胜、危险败、终局冻结）、`textkit.at` 字形、快照位合同；oracle `acmod_plan1104_game2d` 12 例 + 六变异。
- **支持范围**：`m2-age.md` §15。**下游消费版本**：1102（公共域 AC）、1105（G3 AC）、1068/985/B 取 auto-lang ≥ `51871125f`；不可达格见 `D-1104-G2-AC-01..04`。
- **未闭合**：P-01..P-11 全部具名为债务；原合同「完整 G2-01..09 在原生 AC 跑通」**未达成**，本交付是 DEC-1104-01 = A 的有界交付。

**清理**：见下条收据。

**merge 清理收据（2026-11-30）**：`pwsh wt-guard` 对 `D:/autostack/.wt/lang-1104/{auto-lang,auto-down}` 均 **clean** → `git worktree remove` ×2 exit 0 → `git branch -d plan-1104-dev`（was `836f48a21`）→ `rmdir D:/autostack/.wt/lang-1104` → `plan-artifacts/plan-1104/`（3.4M）全删（含 `t01-probe/`、`t03/`、`review-probe/`；无具名持有）；`.retention/policy.json` 无本计划条目，无需刷新；系统临时目录的本计划测试残留已清。路径对账：本计划命令/日志用到的输出目录只有 worktree 内 target、`plan-artifacts/plan-1104/` 与系统临时目录三处，无其它盘符/外部目录。证据已折叠进本文件（§9）与 `m2-age.md` §15、`D-1104-G2-AC-01..04`。

## 10. 待澄清事项

**DEC-1104-01（T-02 形态，与 DEC-1100-01 / DEC-1101-01 同一层面）**：AC 通道（1097 已交的组件可加载模块）是单模块、`int`-only、无场景/资源/`Life.Tick` 的组件前门；1100 迁移闭包 8 文件全部被拒，原完整 G2 在 AC 上 0 行整行可达、5 行部分（G2-02/04/06/08/09 各自的状态机/纯逻辑/文本面）、4 行不可达。可选形态：

- **A（有界交付，1099/1100/1101 先例）**：以 AC 组件方言的同源迁移输入（每组件单模块、`textkit` 函数体逐字并入、去 float）交机器码格——根回合状态机 + HUD 字形 thunk + Hero 跳闸/朝向 + Shard `present` 闸，经引擎级 typed 派发驱动；冷包、回收、错 ABI、具名变异负控齐。物理/巡逻/相机/音画/场景资源/`emit` relay/真实输入/发行包具名 pending。**AC-02 按「适用集」口径验收**。
- **B（能力先行）**：1104 停在 T-01；另立「AGE 包车道 → AC 可加载模块 + float cell」能力计划，交付后 1104 按 1100 闭包验收。
- **C（缩面）**：只交 T-01 台账并归档，T-02/T-03 移交后继计划。

**当前口径（agent 默认，非用户裁定）**：T-02/T-03 按 **A** 推进，work 阶段全部落在 `plan-1104-dev` 分支、可逆；AC-02 暂按「适用集」组织证据。~~**合入（T-05）前须取得用户对该裁定的明确确认**；未确认不 merge、不归档。~~ **2026-11-30：用户裁定 = A，已合入并归档。**
