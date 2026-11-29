---
plan_id: PLAN-1101
status: archived
feature_name: Platformer 3D 完整项目 AV 接管
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-30
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1075, PLAN-980, PLAN-981, PLAN-978, ag-examples/PLAN-024, ag-examples/PLAN-025]
supersedes_spec_components: []
completion_kind: delivered
new_spec_components: [docs/specs/ace-migration/m2-age.md#14]
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1101] Platformer 3D 完整项目 AV 接管

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

同源运行完整 platformer-3d，交 G3 的 AV 行为、编辑和冷包证据及适用 IF-AGE-GFX-AV/<cap>。

## 2. 架构方案

从 age-examples/games/platformer-3d/ 固定原项目、关卡、GLB/纹理、资源锁、许可及独立 verifier。消费公共 AV 会话和 3D 服务。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1101/auto-lang、分支 plan-1101-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1101/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](981-ace-m2-age.md) §5–8、[AGE 当前规范](../../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。981 B-CONTENT 的 G3 行和 B-SESSION/LANGUAGE/PROOF/FUSION 的适用 AV 格。保 G3-01..08、V-B-CONTENT、V-B-SESSION、V-AGE-WAVE/TRANSFER 的 3D 行。

**实施入口**。确认1075 基础 AV、各项实际 3D 资源/服务和 978 SDK，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。排在小 demo 和混合样例之后。同源 G3 AV 供 1105、1077 和最终认证。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

复用 age-examples/games/platformer-3d/tools/verify_game3d.py 和原 G3 行为检查。验相机、鼠标与键盘、音频、GLB/纹理、胜败重开、保存/SaveAs/搬迁、坏编辑保旧、关闭回收及仓外 AV 冷包。断开纹理或误投相机控制必须被捕获。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-source ace-av，图形验收走上述原入口。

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
  [✅ 已完成 2026-11-30] 身份台账 + 生产链 + 受检前门三轮普查（~110 构造）+ G3-01..08 逐行映射（8 行中 G3-06 完全不可达、其余 7 行部分可达，无整行可达），缺口逐项具名到生产方，见 §9（T-01 收据）。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
  [✅ 已完成 2026-11-30（按 A 有界组织；DEC-1101-01 为 agent 默认、待用户确认）] AGE 标准方言迁移闭包（5 模块）+ 语言侧 AV 永久 oracle 24 例（首版 22，review R1-01 补 2）；库源零改动（无需 provider 修复），auto-ui/age-examples 零改动，见 §9（T-02 收据）。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
  [✅ 已完成 2026-11-30（有界）] 可达格行为 + 四个原具名变异负控 + 三类如实负控（原方言拒、Model3D 观察拒、实例调用派发拒）+ 逐例计时（最慢 4.79s）；固定组 `ace-av` 并集由 review 在冻结提交实跑，见 §9（T-03 收据）。
- [ ] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
  [✅ 已完成 2026-11-30] 独立子代理两轮：R1 `needs_fix`（R1-01/02 P2 + 6 P3）→ 修复 `7e90a4a5c` → 定向复核 `pass`（附 R2-01 P3，已修 `e2ac4e4d1` 并经变异复放验证）；冻结组 `ace-av` 已在 `188c9fe8c` 实跑（1978/20，20 红 = `foreign.prepared` 环境缺失），见 §9（review 收据）。
- [ ] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。
  [✅ 已完成 2026-11-30] auto-lang master `fe409cf27`（ff-only）+ m2-age.md §14 + 债务 `D-1101-G3-AV-01..05` + 归档 + 两树清理 + plan-artifacts 全删，见 §9（merge 收据）。

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-11-30 stage: goal | plan_id: PLAN-1101 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: drafting→executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1101/{auto-lang,auto-down}`（lang `plan-1101-dev`，down detached）| commit: 基面 lang `66d610b8d` / down `456c86a`；auto-ui 主检出 `9546befe`、age-examples 主检出 `ea0fc59` 只读消费 | next: work（T-02 形态取决于 §10 DEC-1101-01）。依赖核对：1075/980/981/978 均 archived；排程前置「小 demo 和混合样例」= 1099、1100 均 archived。

2026-11-30 stage: work（T-01 冻结输入与验收行）| PLAN-1101 r1 | outcome: pass（AC-01 映射成立；缺口逐项具名到生产方与所需交付）| worktree: `D:/autostack/.wt/lang-1101/auto-lang` @ plan-1101-dev（普查探针已删，tree clean；down/ui/age-examples 零改动）| code_commit: 无（本步零代码改动）

**① 原工程身份（age-examples 主检出 `ea0fc59`，只读消费，`games/platformer-3d`/`engine-locks`/`previews/platformer-3d` 无未提交改动；sha256 前 16）**：`src/main.at` `c24f2e86cf5c71f1…`（与 981 §5 输入表登记一致）、`player.at` `289942eabf90c5de…`、`coin.at` `9ca7eaacd7e357ba…`、`hazard.at` `c77ac6802f47116a…`、`goal.at` `58daffda23e434b0…`、`boundary.at` `a7d8f5123e120381…`、`hudmap.at` `9978a991fe853e6a…`、`resources.at` `a7e035ebca182eba…`。资产：`character.glb` `7112f6a08400914f…`（87624B，4 clip）、`platform.glb` `78c5ed4da30c5a97…`、`coin.glb` `a3fb8f779a6af1cd…`、`flag.glb` `0ba84ff43f0fea0a…`、`Textures/colormap.png` `106cf02e0d6dccde…`（外部纹理 URI 闭包）、`jbl-sfx.wav` `b0b740dc49e51abe…`、`LilitaOne-Regular.ttf` `4444c23631884f41…`、`LICENSE-Kenney.txt` `f755bf8f21002f8d…`、`LICENSE-LilitaOne.txt` `31d45880a38de46b…`、`manifest.json` `67b6fcf868cb6645…`、`level.json` `9301308fd63b37e1…`。入口与预期：`tools/verify_game3d.py` `673d91123ce7b51c…`、`tools/package_game3d.py` `0ef637df3618c9b8…`、`checks/platformer3d_runtime.rs` `fdb8140754c7890f…`、`game.json` `a93e1c0ff160eba1…`、`previews/platformer-3d/acceptance.json` `47cb1a308adbe8e0…`、规范 age-examples `docs/specs/games/platformer-3d.md`。原分母定义 = 本仓 `docs/design/autographics/m2-game-sample-matrix.md` 第 26–33 行（G3-01..08）及第 74–81 行（原缺口/反例）。

**② 引擎/SDK 身份（`engine-locks/auto-ui-035.json` `c5954f3097e86e25…`）**：engine auto-ui delivery `4ebc51cefa2b0e97e24997407bc6a19b45caf630`（SDK 681 文件/17 本地包 @ `7b987ca8b12f2eec…`；auto-lang `30b396d720f5b3e1…`）；generator `node2d-lower --profile components-3d-audio-hud` sha `495d8f8e8f97e3f6…`、`resource_meta` `fe13c3a5340a2b05…`；runner `autographics-authoring` `b237fb8471a0f7a3…`；API `autographics.components3d/1`。原收据（`acceptance.json`）：三步链再生字节一致（world `cb1d4d2e28f8593b…`）、静态负控、骨架 pin 绿、6 变异探针（gravity30/speed6/winatfirst/nodespawn/wronghud/extrawrite）全部 `diverged-as-named`、oracle rows 13 / cues 3。与 1100 同一锁基座（`4ebc51ce`/`b237fb84`/`495d8f8e`）。

**③ 生产链（实测口径）**：作者源（PLAN-035 `components-3d-audio-hud` 方言）→ `node2d-lower --profile components-3d-audio-hud` → `resource_meta` → `lower --resources` → `generated/platformer/world.at`（540 行**普通标量程序**：模块级 `var` SoA 数组 + 宿主 native `ag_events_snapshot`/`ag_object_despawn_batch`/`ag_char3_bind`/`ag_round_request`）+ `scene.agscene` + `identity.json` → driver `Session::new`。driver `experimental/autographics-auto-driver/src/lib.rs:61-147`（auto-ui 主检出 `9546befe`，与 1100 记录同一提交）：仅行首 `node <Ident>` 的源进 `AgeSession::open`，普通标量源走 `create_vm_from_source`（AutoVM）+ components3d 真实宿主。即游戏今天由旧 VM 执行 world.at，AV 会话入口不接收该程序——与 1100 ③ 同构。

**④ 受检前门普查（`compile_age_package_with_scenario(…, "app::main", Reject, PACKAGES_CAPABILITY)` + `observe_age_package(…, 3)`，lang worktree `66d610b8d`，临时探针已删）**：原 8 模块闭包**整拒** `source.syntax: expected fn, found node` @1809。逐构造：

| 构造 | 结果 |
|---|---|
| `model { var h = 0 }`；`var mx = …` 以外的 `model { var vy = 0.0 }` | 拒（语法；需 `h int = 0` / `vy float = 0.0`） |
| 类型化 model 多字段（int/float 混排，每行一字段） | 通过（编译+观察） |
| `view-3d { cylinder3d x { position/scale/visible/yaw/pitch } }` 静态；`group3d` 平铺 | 通过 |
| `cylinder3d { solid: true }` | 拒 `source.age.scene-attr: solid does not apply to cylinder3d` |
| `position: (.cx, -0.5, .cz)`（点前缀参数/状态动态绑定） | 拒 `source.age.scene-value` |
| `position: (cx, -0.5, cz)`（非点前缀参数引用，叶在参数所属 node 内） | 通过 |
| `model3d { model: resources.x … }` + `model3d.glb("…")` | **编译通过、观察拒** `lower.intrinsic: intrinsics are outside the av.owned/1 first cut`（任何使用 `model3d.glb` 的闭包都不能在 AV 车道观察） |
| `textured3d.glb(…)` / `animated3d.glb(…)` | 拒 `source.module-let-inference`（未知资源服务） |
| `character3d { }` / `object3d { }` / `camera3d { … }` / `objects3d { … }` / `triggers { … }` | 拒（语法） |
| `presentation3d { audio / cue / hud }` | 全拒（语法） |
| `msg { Move(float)\n Frozen }` 多行；逗号分隔 | 通过 |
| `on { .Move(dt) -> {…} }` 块形带载荷；`.Frozen() -> {}`；块内嵌套 `if`、`let _ = dt`、`emit .Got(1)` | 通过（编译） |
| `on { Life.Start -> {…} }` / `on { Life.Tick -> {…} }` 块形 | 拒（语法）；指令形 `on Life.Start {…}` / `on Life.Tick {…}` 通过 |
| 指令形 `on Life.Tick { vy = step(vy, g, j) }`（调 helper，float 实参） | 通过 |
| handler 内 `return 0` | 拒 `source.age.handler-return-value` |
| `input.pressed/held`、`camera3d.forward_x/forward_z/right_x/right_z/yaw`、`refs.body.move3d/grounded/pose`、`sfx.play`、`round.request`、`clips.x.idle`、`events.snapshot/phase/pair/source`、`objects.despawn_batch`、`spawn`、`bind` | **全部拒（语法）** |
| `hero.Frozen()`（根 → 子实例定向调用；有/无实例行均测） | **指令形 handler 内拒（语法）**；块形 handler 内过前门（T-02 实测），但定向派发被 `source.age.component-unsupported` 拒（实例调用使 handler 带出受检脚本域）——前门无父→子实例调用的可执行面 |
| 指令形 handler 内 `.s = 2`（点前缀状态） | 拒（语法）；裸 `s = 2` 通过 |
| 实例行 `Coin ca { px: 4.0, py: 1.0 }`（**逗号**分隔多属性） | 拒，且诊断错位为 `source.age.view-exit: the view exit is declared twice`（误导性诊断，见 ⑥） |
| 实例行多属性**换行**分隔（float/int 均可）；单属性 | 通过 |
| 实例参数元组类型 `pos: (float, float, float)` | 拒（语法） |
| 根同时有 `view`（HUD 文本叶）+ `view-3d`（实例行 + 静态圆柱） | 通过 |
| `text count_text(taken) {}`（文本叶调 helper，helper 体逐字 = 原 `hudmap.at`）；跨模块 helper | 通过（仅 `pub fn`：私有 `fn` 被调用时拒 `source.module-private`——普查里「私有 fn」一格编译通过只因该例未调用它；review R1-03 勘正） |

**⑤ 原分母 G3-01..08 → AV 格映射（AC-01）**：

| 原义务 | 正式输入（原源） | AV 实现入口 | 原独立预期 | 判定 |
|---|---|---|---|---|
| G3-01 相机相对四向/对角归一/朝向 | `input.held`×4 + `camera3d.*`×5 + `refs.body.move3d/pose` | 无（服务全拒）；纯算术面（对角 speed 2.82842712、yaw 合成）可迁为 helper | `camera` 行（orbit 后沿世界轴应失败） | **部分**：仅纯 helper |
| G3-02 落地单跳/空中无二段/重力 | `.Move(dt)`：`vy = 8.0` 闸 + `vy - 20.0*dt` + `move3d`/`grounded` | 跳闸 + 固定 dt 重力步（dt 取 `level.json.tick_dt` 常量；带载荷 Tick 被拒）可迁为 helper；位移/接地不可达 | 单跳 f32 逐 tick 轨迹 oracle、`gravity30` | **部分**：仅纯 helper |
| G3-03 平台墙顶地约束；危险/越界失败 | `cylinder3d solid`×3 + `character3d` + spawn/bind 标记 + `events.snapshot` | 静态隐形平台圆柱行（`solid:` 不迁）；根 `pr==3/5/6 → status=2` 状态机 | hazard/void 失败路线 | **部分**：静态几何 + 败线状态机 |
| G3-04 三币首触各 +1 并销毁；未集齐不胜 | `events.pair/source` + `objects.despawn_batch` + `ca.Hit()` + Coin `.Hit → alive=0` | 根计数 + `taken==3` 胜闸；Coin `on Hit { alive = 0 }`（无 `emit`，可定向派发观察） | `winatfirst`/`nodespawn`、收集恰一次 | **部分**：计数/胜闸/币隐藏标志；真销毁与采集轨迹不可达 |
| G3-05 危险/越界失败、集齐抵终点胜、Enter 新局 | 根 `status` + `round.request()` + `input.pressed(Restart)` | 胜/败/终局冻结（宿主定向事件驱动）；Enter 新 Run 不可达 | fresh Enter 重开、20 轮 churn | **部分**：仅状态机 |
| G3-06 跟随相机环绕/缩放、距离/俯仰夹界 | `camera3d { distance, pitch, projection }` + 鼠标 | 无（引擎相机；作者源无夹界逻辑，不臆造） | 距离 [4,12]/俯仰 [15°,75°] | **不可达** |
| G3-07 低模可识别；idle/walk/jump 对应状态 | `animated3d.glb`/`textured3d.glb` + `clips.*` + `pose` | 无（Model3D 观察拒；动画/纹理构造器未知）；clip 选择逻辑（`moving`/`grounded` → clip）可迁为纯 helper | 模型不可见、运动仍静止 | **部分**：仅 clip 选择 helper |
| G3-08 跳/落/收集音效；HUD 计数与结束态 | `sfx.play`×4 + `presentation3d.audio/cue/hud` + `hudmap.at` | HUD 文本叶 `count_text(taken)` / `status_text(status)`（helper 体逐字）；音频不可达 | `wronghud` 变异、PCM 位精确 ledger | **部分**：仅 HUD 文本面 |

**结论**：8 行中 **0 行整行可达、G3-06 完全不可达、其余 7 行部分可达**。§6 明文「漏原玩法行…使验收失败」——受检前门现形状**不能**同源承载完整 G3（与 1100 同因，3D 另加 Model3D 观察拒）。

**⑥ 缺失依赖 → 生产方与所需交付**：
- **3D 服务调用**（`input.*`、`camera3d.*`、`refs.body.move3d/grounded/pose`、`sfx.play`、`round.request`、`clips.*`、`events.*`、`objects.despawn_batch`、`spawn`/`bind`）：需 AV 宿主端口新增 typed op（3D 物理/相机/输入快照/触发事件/对象生命周期/动画/音频/回合），现仅 5 个 2D op；owner = UI058/981 宿主端口线后继（同 `D-1100-G2-AV-01`）。
- **3D 组件块**（`character3d`/`object3d`/`camera3d`/`objects3d`/`triggers`/`presentation3d`）：前门无任何规则；无 owner。
- **场景元素语义与动态绑定**（`solid:`、`position: (.vx, …)`、`visible: .alive`）：AGE 受检前门（`age_resources.rs` 属性表）与 AV 描述面；owner = 图形能力线（同 `D-1075-GALLERY-AV-01`/`D-1100-G2-AV-01`）。
- **Model3D 在 AV 车道可观察**（`lower.intrinsic` 拒）与 `animated3d`/`textured3d` 资源构造器：owner = ace-lowering AV 车道 + AGE 资源服务表；无 owner。
- **父→子实例定向调用**（`hero.Frozen()`/`hero.Ended()`/`hero.Move(dt)`）：前门无该面（实例间仅 `emit` 向父）；owner = 组件事件/宿主通知车道（`D-1100-G2-AV-02` 同源）。
- **带载荷 `Life.Tick(dt)` 与块形 `Life.*`**：前门文法；冻结/终局 Enter 行依赖之。
- **driver SDK 基座**：`D-1100-G2-AV-03`/`D-1099-MIXED-AV-04` 同源（auto-ui 主检出 `9546befe` 与 1100 记录同一提交，基座未刷新）；3D 闭包在 driver 会话面**本步未实测**，不引 1100 的 2D 结论冒认。
- **前门误导性诊断**（本步新见）：场景实例行的逗号分隔多属性被报成「`view` 出口声明两次」，真实原因（文法只接受换行分隔）不可见；owner = ace-core CST 投影（`cst/project.rs` 场景成员 alt 的错误恢复）。记为债务候选，不在本计划修。

**本会话测试时间表（T-01）**：探针目标冷建 47.5s（首版一处探针自身笔误 E0308，修正后增量 1.4s）；普查三轮：第一轮 57 构造、第二轮 37 构造、第三轮 20 构造，每轮单进程 0.13–0.16s。未运行原图形/GPU/窗口用例。占用检查：启动时机器 0 个外部 cargo/rustc 进程。探针与原源副本均已删除，worktree clean；探针终稿与两轮日志留 `D:/autostack/plan-artifacts/plan-1101/`（merge 时整删）。

## 10. 待澄清事项

T-01 已核实原用例位置、实际依赖接口与生产入口（§9 T-01 收据①–④）。

**DEC-1101-01（待用户裁定，T-02 形态）**：原 platformer-3d 是 PLAN-035 `components-3d-audio-hud` 方言，受检前门无 3D 组件块、无 3D 服务调用、Model3D 在 AV 车道不可观察、无父→子实例调用（§9 ④）；原源不能开为 AV 会话，G3-01..08 中 1 行完全不可达、7 行部分可达、0 行整行可达。§6 明文「漏原玩法行…使验收失败」，任何可选形态都触及验收或范围。与 DEC-1100-01 同一局面，选项同：

- **A（有界交付，1099/1100 先例）**：以 AGE 标准方言的同源迁移输入开 AV 会话，只交可达格（根回合状态机与 `taken==3` 胜闸、Coin `alive` 标志、HUD 文本叶 + 原 `hudmap.at` helper 体逐字、静态平台圆柱/币位/旗帜位场景行、跳闸/重力步/对角速度/clip 选择的纯 helper、具名变异负控）；相机/物理/触发/销毁/GLB 纹理动画/音频/Enter/driver 会话格具名 pending。**AC-02 按适用集口径验收**。
- **B（能力先行）**：1101 停在 T-01；另立 AGE 前门 + AV 宿主端口 3D 能力计划，交付后按原源验收全部 G3。
- **C（world 级接管）**：driver 新增标量 ACE 会话执行 world.at——新增执行链，工作量大且与 1077 重叠。
- **D（缩面）**：只交 T-01 台账并归档，T-02/T-03 移交后继。

无裁定前 T-02 不落实现。（后注：裁定请求未获答复，T-02/T-03 已按 agent 默认的 A 推进，见下条；合入仍待用户确认。）

2026-11-30 stage: goal | plan_id: PLAN-1101 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: proceeding（DEC-1101-01 **未获用户答复**）| worktree: `D:/autostack/.wt/lang-1101/*`（lang clean；down 零改动）| commit: 无 | next: work（T-02）

**DEC-1101-01 当前口径（agent 默认，非用户裁定）**：裁定请求未获答复。T-02/T-03 按 **A 有界交付**推进——依据 = 同一局面下用户对 DEC-1100-01（2026-11-29）与 1099 的既定裁定，且 work 阶段全部落在 `plan-1101-dev` 分支、可逆。AC-02 暂按「适用集」口径组织证据；B/C/D 任一仍可改向（改向成本 = 丢弃分支上的 T-02/T-03）。**合入（T-05，不可逆步）前须取得用户对该裁定的确认**；未确认不 merge、不归档。

2026-11-30 stage: work（T-02 接通正式入口 + T-03 行为与负控）| PLAN-1101 r1 | outcome: pass（有界：按 A 组织，DEC-1101-01 待确认）| worktree: `D:/autostack/.wt/lang-1101/auto-lang` @ plan-1101-dev（clean）| code_commit: auto-lang `188c9fe8c`（基面 `66d610b8d`；**7 文件**：conformance 注册 +3 行、新用例文件、5 个夹具文件；R1 修复提交 `7e90a4a5c`）| auto-ui / auto-down / age-examples: **零改动** | task_ids: T-02、T-03

**T-01 勘误（本步实测）**：§9 T-01 ④ 中「`hero.Frozen()` 拒（语法）」仅对**指令形** handler 成立；**块形** handler 里该调用过受检前门，但在 AV 观察面定向派发被 `source.age.component-unsupported` 具名拒（实测：加回原 `hero.Frozen()`/`hero.Ended()` 后 `Trigger` 派发整体拒）。结论不变——父→子实例调用在 AV 车道不可执行；④ 表已按此改写。

**① 迁移输入（`experimental/ace/crates/av/tests/fixtures_plan1101/`，AGE 标准方言，逐行映射自 age-examples `ea0fc59` `games/platformer-3d/src/`）**：`main.at` `e3bbbf6067641a5a…`、`player.at` `353cd9c877d8cb82…`、`coin.at` `cf12462099d13b36…`、`boundary.at` `1bfd9520d08e6d1c…`、`hudmap.at` `63e38fd5e4583aa9…`。`hazard.at`（仅 spawn/bind）、`goal.at`（仅 GLB 叶 + bind）、`resources.at`（四个 `animated3d`/`textured3d` GLB 构造器）无可迁面，未入闭包。

| 迁移面 | 原源 | 迁移输入 | 原因（前门实测） |
|---|---|---|---|
| model | `var taken = 0` 等 | 类型化 `taken int = 0`（逐字段） | 语法拒 `var` |
| 根 handler | `on { Life.Tick(dt) -> { events.snapshot() … } }` | `on { .Trigger(pr) -> { … } }`（块形；`pr` = 原 `triggers { ca_hit, cb_hit, cc_hit, hazard_hit, goal_hit, void1_hit, void2_hit }` 声明序 0..6） | 块形不接受 `Life.*`；指令形不接受载荷；`events.*` 服务语法拒 |
| `if .status != 0 { return 0 }` | 提前退出 | `if .status == 0 { … }` 包裹 | handler 不可 return 值 |
| 胜闸取值时点 | 原源在同一 tick 的整批事件里先判 `if .taken == 3`、批后才 `.taken += .bn`——末币与终点同 tick 到达时**不**胜（闸看的是批前的 taken） | 每次派发即一个事件且即时 `.taken += .bn`——末币后紧接终点**胜** | 定向事件无「同 tick 整批」概念（原快照服务在前门外）；差异如实记名（review R1-05），归 P-02 |
| `events.source(i)`/`objects.despawn_batch`/`ca.Hit()` | 触发源句柄 + 整批销毁 + 回发 | 命中标志 `b1/b2/b3 = 1`、`bn` 计数保留；销毁与回发不迁 | 对象服务在前门外（**一次性收集因此未交**：同一币重复触发根计数照加，用例如实钉住） |
| `hero.Move(dt)`/`hero.Frozen()`/`hero.Ended()` | 父 → 子实例调用 | 不迁 | 块形过前门、派发拒 `component-unsupported` |
| `camera3d { … }`、`objects3d`、`triggers`、`presentation3d { audio/cue/hud }` | 组件块 | 不迁；HUD 两槽 → `view` 文本叶 `text count_text(taken) {}` / `text status_text(status) {}` | 块语法拒 |
| `use resources: platform_glb` + Platform `model3d skin` | GLB 视觉 | 不迁 | `model3d.glb` 在 AV 车道观察拒 `lower.intrinsic` |
| Platform `cylinder3d deck { position: (.cx, -0.5, .cz), solid: true, … }` | 动态位置 + 碰撞标记 | 静态行：`position: (4.0, -0.5, 4.0)`（首实例 p1 声明值）、`scale: (4.0, 1.0, 4.0)`、`visible: false` | `scene-value`/`scene-attr` 拒 |
| 实例行 `Coin ca { slot: …, pair: …, template: …, target: …, px: 4.0, py: 1.0, pz: 4.0 }`、`Platform pN { cx, cz }` | 多属性 | `px/py/pz`、`cx/cz` 逐值保留（脚本对账与原源逐值相等），**换行分隔**；池/模板引用属性不迁 | 逗号分隔多属性实例行不在文法内（且诊断错位，见 T-01 ⑥） |
| Marker `object3d { }` + 静态圆柱 | 模板 | 圆柱行保留，`object3d` 不迁 | 语法拒 |
| Boundary `view-3d { cylinder3d pit {…} }` + spawn/bind 两枚坑标记 | 坑体积 | `pit` 行保留；标记不迁 | 对象服务在前门外 |
| Coin `model { h, alive, vx, vy, vz }`、`model3d coin { position: (.vx,…) }`、`Life.Start` spawn/bind | 币视觉与触发 | 仅 `alive int = 1` + `on Hit { alive = 0 }` | 动态叶/对象服务在前门外 |
| Player `.Move(dt)` 内联逻辑 | 输入/相机/角色服务 | 保留在指令形 `on Life.Tick`，语句序同原源；`input.*`→字段 `jump/mx/mz`、`camera3d.yaw()`→`cam_yaw`、`grounded(q)`→`support`、`clips.*`→`clip`（序号 idle=0/walk=1/jump=2，迁移定义的观察序号，不是引擎 clip ID）、局部 `var speed` 提为字段 `speed`（可观察）；`move3d`/`pose`/`sfx.play` 不迁；`dt` 取 `level.json.tick_dt = 0.016666668` | 服务语法拒；带载荷 Tick 拒 |
| Player `.Frozen()`/`.Ended()` | 块形 | 逐字保留（块形） | 前门支持 |
| `hudmap.at` 两个 `fn` | HUD helper | 仅提升为 `pub fn`；**函数体逐字等于原源**（脚本对账 True：去注释后除 `pub ` 前缀外全等） | `source.module-private` |
| 各组件追加 `view` 观察叶 | — | `text "<字段名>" (text: .<字段>)` | 观察面对「有 model 字段无文本叶」具名拒；**该绑定字面形在本车道只出字面量、不随状态变**（描述面 `references: []`，实测），仅作准入叶，字段真值经 `instance_scalar_states` 读取 |

**② provider 改动**：无。闭包未触发任何 lowering/前门缺陷修复需求（1100 的 `mesh2d.circle` 类问题在本闭包没有对应物）。

**③ 语言侧 AV 永久 oracle**：`experimental/ace/crates/av/tests/cases/plan1101_platformer3d_av.rs`（conformance 注册）首版 22 例、R1 修复后 **24/24 PASS**：
`p1101_closure_exports_and_declaration_facts`（六 Node 定义、Game 双出口 View3d+View、八场景行声明序、字段/消息面、Coin 三 float 参数、无资源声明）｜`p1101_scene_rows_observe_frozen_level_values`（G3-03 静态几何：三平台 cx/cz、三币 px/py/pz、deck (4,-0.5,4)×(4,1,4)、pit (14,-3.5,4)×(16,1,6)、mark (-30,1,-30)×(0.35,0.08,0.35)，均不可见）｜`p1101_root_trigger_win_requires_all_coins`（G3-04/05：三币+抵终点 ⇒ (1,3)；两币 ⇒ (0,2)）｜`p1101_root_trigger_early_goal_never_wins`（G3-04 反例：零币抵终点、早到后集齐、同币重复触发计数照加）｜`p1101_root_trigger_fail_routes`（G3-05：hazard/void1/void2 ⇒ (2,0)）｜`p1101_root_hit_flags_follow_each_trigger`｜`p1101_root_trigger_endstate_freeze`（终局后不改局；实例隔离）｜`p1101_coin_hit_clears_alive_per_instance`（G3-04：`alive` 清零、实例隔离、幂等）｜`p1101_hud_count_text_follows_coins` / `p1101_hud_status_text_follows_endstate`（G3-08 文本面：`["0/3","Playing"]`→`["2/3","Playing"]`→`["3/3","Won"]`、`["1/3","Failed"]`）｜`p1101_player_tick_jump_gate_and_gravity`（G3-02：`vy = 8 − 20·dt`、空中再按无二段跳）｜`p1101_player_tick_landing_idle_and_airborne_clip`（落地归零、idle、空中行走仍 jump clip）｜`p1101_player_tick_single_axis_speed_and_walk_clip` / `…_diagonal_speed_is_normalized`（G3-01：4 与 2.82842712）｜`p1101_player_tick_facing_follows_camera_yaw` / `…_facing_offsets_and_idle_keeps_yaw` / `…_facing_left_and_back` / `…_facing_back_right_and_front_left`（G3-01：环绕 90° ⇒ 朝向转 90°；八向朝向偏置全覆盖——R1-01 修复补左/后/左后/右后/左前）｜`p1101_player_frozen_ended_and_tick_freezes`（G3-05 Player 侧）｜`p1101_root_and_hud_mutations_break_original_oracle`（原 `winatfirst`/`wronghud`）｜`p1101_player_mutations_break_original_oracle`（原 `gravity30`/`speed6`）｜`p1101_original_dialect_is_named_rejected`｜`p1101_parent_instance_call_is_named_rejected`｜`p1101_model3d_leaf_compiles_but_is_refused_on_the_av_lane`。

**④ 如实边界（不是绿）**：
- **一次性收集未交**：原 `nodespawn` 反例所守的「同币不重计」依赖 `objects.despawn_batch` 真销毁，在受检前门外；迁移闭包对同一币的重复触发照加计数，用例 `early_goal_never_wins` 明文钉住这一差异，不冒充一次性。原 `nodespawn`/`extrawrite` 两个变异因此在本闭包上无可区分面（如实不计入已交负控）。
- **Player 的位移/接地/姿态是字段替身**：`support`、`jump`、`mx/mz`、`cam_yaw` 以字段初值替代服务结果，验证的是原语句的逻辑（闸、重力步、归一、朝向合成、clip 选择），不是物理轨迹。
- **父 → 子实例调用不可派发**（见勘误）：根的终局冻结只交根状态机，`hero.Frozen()`/`hero.Ended()` 由 Player 侧定向派发单独验证，二者在 AV 车道**不连通**。
- **绑定字面文本叶不随状态变**（本步新见）：`text "x" (text: .field)` 在 AV 观察面只产出字面量（描述面 `references: []`）；1100 夹具同样使用该形但未据此断言。字段真值一律走 `instance_scalar_states`。记为债务候选。
- **原 verifier `verify_game3d.py --controls` 未重跑**：其身份门要求 generator/runner/resource_meta 二进制 SHA 逐字节等于 `auto-ui-035.json` 锁，且验的是旧 VM 链；按 AG016/AG026 收据复用，不改锁求绿（1099/1100 同口径）。
- **driver 会话面未实测**：3D 闭包在 driver `AgeSession` 上能否开、热更新/坏编辑保旧/Run-Stop 归零均未验证；auto-ui 主检出 `9546befe` 与 1100 记录同一提交（SDK 基座未刷新，`D-1100-G2-AV-03`/`D-1099-MIXED-AV-04` 同源），本步不引 1100 的 2D 结论冒认 3D。

**T-03 适用集与具名 pending（A 口径）**：可达 = 上列 24 例（R1 修复后）。

| # | 原 G3 义务 | 缺失依赖 | 生产方 / 所需交付 |
|---|---|---|---|
| P-01 | G3-01 相机相对位移、角色朝向的真实运动；G3-02 物理跳/重力落地/平台下穿；G3-03 平台墙顶地碰撞 | `input.*`、`camera3d.*`、`refs.body.move3d/grounded/pose`、`character3d`、`cylinder3d solid`、带载荷 `Life.Tick(dt)` | AV 宿主端口 3D typed op（UI058/981 宿主端口线后继）+ 前门场景元素语义 |
| P-02 | G3-03/05 危险/坑的真实触发；G3-04 触发快照消费、整批销毁、回发 `Hit`、一次性收集 | `spawn`/`bind`、`events.snapshot/phase/pair/source`、`objects.despawn_batch`、`objects3d`/`triggers` 池 | 对象/触发池 typed op + 前门组件块（无 owner） |
| P-03 | G3-05 终局冻结传导到 Player、`hero.Move(dt)` 驱动、Enter 新局 | 父→子实例调用可派发面、`round.request()`、`input.pressed(Restart)` | 组件事件/宿主通知车道（`D-1100-G2-AV-02` 同源）+ 回合重置宿主面 |
| P-04 | G3-06 跟随相机环绕/缩放/夹界 | `camera3d { … }` + 鼠标 | 前门组件块 + 相机 typed op |
| P-05 | G3-07 GLB 模型、外部纹理 URI 闭包、idle/walk/jump 动画播放 | `animated3d.glb`/`textured3d.glb` 构造器、`clips.*`、Model3D 在 AV 车道可观察（现 `lower.intrinsic` 拒） | ACE 资源服务表 + ace-lowering AV 车道（无 owner） |
| P-06 | G3-08 jump/land/coin 音效 cue、PCM、音画同池预算 | `sfx.play`、`presentation3d.audio/cue` | 音频 typed op + 宿主 |
| P-07 | §6 鼠标键盘/音频/GLB 纹理真窗口、保存/SaveAs/搬迁/坏编辑保旧/关闭回收/仓外 AV 冷包（对游戏闭包） | driver SDK 身份 | 刷新 driver SDK 基座 + overlay 后重开 driver 会话格（`D-1100-G2-AV-03` 同源） |
| P-08 | 根与 Player 的 Tick 连锁（根每 tick 先轮询 `hero.Move`） | 带载荷 Tick + 实例调用 | 同 P-01/P-03 |

**§6 明文要求未满足（review R1-04）**：§6「断开纹理或误投相机控制必须被捕获」在本交付**没有任何可达判别面**——GLB/纹理闭包归 P-05、相机归 P-04，两项均未交；本交付不声称满足该句。

**相对 DEC-1101-01 选项 A 文案的偏差（review R1-06）**：选项文案写了「旗帜位场景行」与「纯 helper」。实交无旗帜行（原 `goal.at` 只有 GLB 叶 + bind，静态圆柱行不在原源、不臆造；终点位 (26,1,6) 仅出现在 Model3D 负控探针里）；Player 的纯逻辑按原源的内联形态迁在 `on Life.Tick` 里、未改写成 helper 函数（原 `player.at` 没有 helper）。

**负控与判别力**：① 四个**原具名变异**在迁移闭包上必红——`winatfirst`（首币即胜 ⇒ 一币+抵终点变 (1,1)）、`wronghud`（初局 HUD 变 `1/3`）、`gravity30`（`vy = 8 − 30·dt`）、`speed6`（单轴 speed 6）；② 原方言 `var` model / `character3d` 具名拒；③ Model3D 叶：编译过、观察拒 `lower.intrinsic`；④ 实例调用：块形派发拒 `component-unsupported`、指令形语法拒；⑤ 判别性设计断言：环绕 90° ⇒ 朝向转 90°（沿世界轴的实现必红）、对角 2.828（对角更快必红）、空中行走仍 jump clip（空中行走帧必红）。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14 裁定），归专用 Linux 环境，不判红不充 PASS。

**本会话测试时间表（work，T-02/T-03）**：

| 实际范围 | 结果 | 准备/构建 | 运行 |
|---|---|---|---|
| conformance 目标（含新用例）增量构建 ×~12 | — | 9–30s/次 | — |
| `p1101_` 22 例（nextest，`--test-threads=1`，与提交 `188c9fe8c` 同源的二进制；启动时机器 0 个外部构建进程） | 22/22 | 增量 | **46.0s** 整组；单例见下表 |
| `p1101_` 22 例（裸二进制 `--test-threads=1`，另一时刻，同一二进制） | 22/22 | — | 84.5s 整组（两次墙钟差异未归因；单例上限见下表） |
| `p1101_` 22 例（裸二进制 4 线程） | 22/22 | — | 20.9s |

**新用例表（debug/test profile；nextest 单进程，含 setup/断言/清理）**：

| 新用例 | 行为与 oracle | 实测 | ≤10s |
|---|---|---|---|
| p1101_closure_exports_and_declaration_facts | 六 Node/双出口/八行/字段消息面 | 0.09s | ✅ |
| p1101_scene_rows_observe_frozen_level_values | 冻结关卡几何逐值 | 0.64s | ✅ |
| p1101_root_trigger_win_requires_all_coins | 胜路线/未齐不胜 | 2.86s | ✅ |
| p1101_root_trigger_early_goal_never_wins | 早到终点/重复触发计数面 | 2.91s | ✅ |
| p1101_root_trigger_fail_routes | 三条败线 | 2.29s | ✅ |
| p1101_root_hit_flags_follow_each_trigger | 命中标志随触发重置 | 2.55s | ✅ |
| p1101_root_trigger_endstate_freeze | 终局冻结/实例隔离 | 3.08s | ✅ |
| p1101_coin_hit_clears_alive_per_instance | 币隐藏标志/隔离/幂等 | 1.25s | ✅ |
| p1101_hud_count_text_follows_coins | HUD 计数文本 | 2.72s | ✅ |
| p1101_hud_status_text_follows_endstate | HUD 结束态文本 | 1.69s | ✅ |
| p1101_player_tick_jump_gate_and_gravity | 单跳闸/无二段跳/重力步 | 2.60s | ✅ |
| p1101_player_tick_landing_idle_and_airborne_clip | 落地/idle/空中 clip | 4.63s | ✅ |
| p1101_player_tick_single_axis_speed_and_walk_clip | 单轴速度/行走 clip | 2.60s | ✅ |
| p1101_player_tick_diagonal_speed_is_normalized | 对角归一 | 2.61s | ✅ |
| p1101_player_tick_facing_follows_camera_yaw | 环绕后朝向随相机 | 2.56s | ✅ |
| p1101_player_tick_facing_offsets_and_idle_keeps_yaw | 朝向偏置/静止保持 | 4.60s | ✅ |
| p1101_player_frozen_ended_and_tick_freezes | Player 侧冻结 | 1.92s | ✅ |
| p1101_root_and_hud_mutations_break_original_oracle | `winatfirst`/`wronghud` 必红 | 1.55s | ✅ |
| p1101_player_mutations_break_original_oracle | `gravity30`/`speed6` 必红 | 2.57s | ✅ |
| p1101_original_dialect_is_named_rejected | 原方言具名拒 | 0.05s | ✅ |
| p1101_parent_instance_call_is_named_rejected | 实例调用派发拒/语法拒 | 0.10s | ✅ |
| p1101_model3d_leaf_compiles_but_is_refused_on_the_av_lane | Model3D 观察拒 | 0.10s | ✅ |

**拆分记录**：首版 13 例里 `diagonal_speed_and_facing` 12.73s、`fail_and_endstate_freeze` 9.66s、拆分后首形 `facing_follows_camera_yaw` 10.05s——超/贴 10s 门，按行为拆分（断言不减，另有新增：单轴前行、左后对角、命中标志正例、空中行走 clip）至 22 例，全部 ≤4.63s。每次整闭包观察约 0.8–1.5s（随机器负载），故每例观察次数 ≤3。

**Work-AC 结果**：AC-01 PASS（T-01）；AC-02 有界 PASS（适用集 24 例 + 负控齐；P-01..P-08 具名 pending）；AC-03/AC-04 归 review/merge。**规范增量（建议稿，merge 落盘）**：add `docs/specs/ace-migration/m2-age.md` §14「Platformer 3D 的 AV 有界接管（PLAN-1101）」。**固定组**：本批只增测试（ace-av conformance 目标）与夹具，库源零改动；受影响组 = `ace-av`（新用例所在目标），冻结并集由 review 实跑。

**next_responsible_role**: review（T-04 独立复审；重点：① 有界适用集是否如实，尤其「一次性收集未交」「字段替身」两处表述，② 迁移表逐行对原源，③ 实例调用/Model3D/绑定文本叶三处"未交"是否具名充分，④ DEC-1101-01 未经用户确认这一点是否在计划与规范稿中写明）。


2026-11-30 stage: review | review_scope: final | reviewer_identity: **独立子代理（独立上下文，非执行者会话）**；结论由磁盘工件 + 自跑复现 + 14 组变异 + 临时探针裁定 | PLAN-1101 r1 | outcome: **needs_fix** | worktree: `D:/autostack/.wt/lang-1101/auto-lang` @ plan-1101-dev（复审前后 clean）| reviewed_commit: `188c9fe8c` | base: `66d610b8d` | dependency_revisions: auto-ui `9546befe` / down `456c86a` / age-examples `ea0fc59`（均零改动）| 日志：`D:/autostack/plan-artifacts/plan-1101/review/`

**AC 证据映射**：AC-01 **pass**（G3-01..08 映射对原 `src/*.at` 成立；8 个原 sha256 前 16 复测相等；T-01 ④ 一格错 = R1-03）；AC-02（work）**partial**（22/22 绿且有判别力，但 5 组变异未被发现 = R1-01；「适用集」口径为 agent 默认；按字面 AC-02 的图形行为/「故障后可恢复、资源完整可回收」未满足，无恢复与回收证据）；AC-03 work 侧待 R1 闭合后签。

**复审自跑**：`p1101_` 22/22（墙钟 81.3s 含首建）；`p1101_`+`p1100_` nextest 单进程 33/33（57.1s）；最慢 4.569s。**变异 14 组**（每组 `git checkout --` 复原后 clean）：M1 `.taken == 3`→`== 2` ⇒ `hud_count_text_follows_coins` 红｜M2 危险分支 `.status = 2`→`1` ⇒ `hud_status_text_follows_endstate` 红｜M3 `2.82842712`→`4.0` ⇒ `diagonal_speed_is_normalized` 红｜M4 `vy = 8.0`→`9.0` ⇒ `player_mutations…` 红｜M5 落地 `vy = 0.0`→`vy = vy` ⇒ `landing_idle_and_airborne_clip` 红｜M6 `mz > 0` 偏置 `+3.14159`→`+1.57080` ⇒ `facing_follows_camera_yaw` 红｜M7 `cb.pz` 2.0→3.0 ⇒ `scene_rows…` 红。**未被发现的 5 组（R1-01）**：S1 右后 `+1.57080`→`-1.57080`、S3 左前 `+0.78540`→`-0.78540`、S4 左后 `-`→`+`、S5 朝左 `-`→`+`、S2 `.b2 = 1`→`2`——22/22 仍绿。**边界复测（临时探针，已删）**：(a) 块形 `hero.Frozen()` 编译过、派发拒 `source.age.component-unsupported` ✔；(b) `text "alive" (text: .alive)` 在 `Hit` 前后 `instance_texts` 不变而标量 `Int(1)`→`Int(0)`；`text alive_text(alive) {}` 则 `LIVE`→`DEAD` ✔。`pub fn`→`fn` ⇒ 21/22 红 `source.module-private`。**健康**：新文件零警告、`rustfmt --check` exit 0、无调试残留、无夹带重排。

**固定组并集（review 在 `188c9fe8c` 实跑；启动前机器 0 个构建进程）**：`cargo t ace-av --prepare-only` exit 0 / 13m32s（新 worktree 冷备）；`cargo t ace-av` exit 1：1998 执行，**1978 ok / 20 failed**，运行 68.8s。20 红全部为环境准备缺失、非本批：`c_provider_1125`×8、`py_lane_probe_1094`×7、`import_fixture_1148`×5，均 `foreign.prepared: … closure missing at …\target/debug\parity1093_c.descriptor.json` / `py.descriptor.json`——与 PLAN-1100 review 所见同一 20 例（`D-1156-03` 已登记）。`p1101_` 22/22、`p1100_` 11/11 组内通过；并行 profile 下单例最慢 12.424s（10s 门按单进程计，不构成违例，记 R1-10）。

**findings**：

| ID | 级别 | 影响 | 证据 | 纠正 |
|---|---|---|---|---|
| R1-01 | **P2** | AC-02 | 八向朝向只钉 3 向；`b2` 从未被断言（S1–S5 五组变异全绿） | 补 5 向用例 + 断言 `b2` |
| R1-02 | **P2** | §9 T-02 收据 | 写「8 文件…5 个夹具」；`git show --stat` = 7 文件 | 改 7 文件 |
| R1-03 | P3 | §9 T-01 ④ | 「`pub fn` 与 `fn` 均可导入」为假（`fn` ⇒ 21 红 `module-private`） | 改该格 |
| R1-04 | P3 | §6 | §6「断开纹理或误投相机控制必须被捕获」无可达判别面，计划未写明该 MUST 未满足 | 明写未满足 + owner P-04/P-05 |
| R1-05 | P3 | §9 T-02 表 | 未记名的行为差异：原源胜闸看整批事件前的 `taken`（末币+终点同 tick 不胜），迁移闭包逐事件即时累加（末币后紧接终点即胜） | 迁移表记名，归 P-02 |
| R1-06 | P3 | §10 | DEC 选项 A 文案承诺「旗帜位场景行」「纯 helper」，实交无旗帜行、逻辑未改写为 helper | 记偏差（不臆造原源没有的行/函数） |
| R1-07 | P3 | §10/夹具 | 「无裁定前 T-02 不落实现」未加注；夹具注释「按 A 有界交付」缺 agent 默认标记；规范稿未落 | 加注；夹具与用例头带标记 |
| R1-08 | info | 用例 | 三个 Platform 实例共用一个 deck 叶值，用例名可被读成覆盖 deck2/3 | 加注释 |
| R1-09 | info | 健康 | 用例文件一处 `////` | 改 `///` |
| R1-10 | info | 计时 | 并行 profile 下单例 12.4s（门按单进程计） | 仅记录 |

**规范元数据（review 建议）**：`m2-age.md` 现末节为 §13；本交付为**追加** §14、不取代 §13，故 frontmatter 应为 `supersedes_spec_components: []`、`new_spec_components: [docs/specs/ace-migration/m2-age.md#14]`（现写的 `supersedes: [m2-age.md]` 会把整份规范标成被取代）。**next**: work（R1 修复）。

2026-11-30 stage: goal | plan_id: PLAN-1101 | plan_revision: r1 | round: 3 | from: review | to: work | status: execution_done→executing | outcome: needs_fix（R1-01/02 P2 + R1-03..07 P3）| commit: `188c9fe8c` | next: work

2026-11-30 stage: work（R1 修复）| PLAN-1101 r1 | outcome: pass（R1-01..10 全部处置）| commit: auto-lang `7e90a4a5c`（基面 `188c9fe8c`；5 文件 +42/−7）| task_ids: T-02/T-03（重验）

**逐项闭合**：R1-01 新增 `p1101_player_tick_facing_left_and_back`（左 −90°、后 = 相机 yaw、左后 −90°）与 `p1101_player_tick_facing_back_right_and_front_left`（右后 +90°、左前 π+45°），`p1101_root_hit_flags_follow_each_trigger` 改断言 `[b1,b2,b3,bn]` 并补 `flags(&[1]) == [0,1,0,1]`；**S1–S5 复放（`replay_mutations.sh`，逐组复原）**：S1/S3 ⇒ `facing_back_right_and_front_left` 红；S4/S5 ⇒ `facing_left_and_back` 红；S2 ⇒ `root_hit_flags_follow_each_trigger` 红（日志 `plan-artifacts/plan-1101/r1-mutation-replay.log`）｜R1-02 改 7 文件｜R1-03 改 T-01 ④ 该格｜R1-04 计划明写 §6 该句未满足｜R1-05 迁移表新增「胜闸取值时点」行、归 P-02｜R1-06 记相对选项文案的偏差｜R1-07 §10 加后注；夹具四文件头与用例文件头带「agent 默认、未获用户裁定」与「不得读作完整 G3-01..08」｜R1-08 场景用例加注释｜R1-09 `////`→`///`。**复跑**（`7e90a4a5c`）：nextest 单进程 `p1101_`+`p1100_` **35/35**（67.1s）；`p1101_` 24 例最慢 4.792s（`facing_offsets_and_idle_keeps_yaw`），新例 `facing_left_and_back` 2.605s、`facing_back_right_and_front_left` 2.608s、`root_hit_flags…` 3.679s；`rustfmt --check` exit 0；tree clean。固定组证据按「仅增测试、库源未变」复用 review 在 `188c9fe8c` 的 `ace-av` 1978/20 结果（新例在 conformance 目标内已由上述复跑覆盖）。**next**: review（R1 定向复核）。

2026-11-30 stage: review | review_scope: final（R1 定向复核）| reviewer_identity: **独立子代理（同一复审上下文的定向复核；自跑复现 + 9 组变异）** | PLAN-1101 r1 | outcome: **pass**（附一条 P3 可选项 R2-01）| worktree: `D:/autostack/.wt/lang-1101/auto-lang` @ plan-1101-dev（clean）| reviewed_commit: `7e90a4a5c` | base: `66d610b8d`

**复核**：`git diff --stat 188c9fe8c..7e90a4a5c` 仅用例文件与四个夹具头注释，`src/` 零改动（固定组证据按身份复用）。文件数更正：`188c9fe8c` = **7 文件**（conformance + 用例 + 5 个夹具，复审首轮漏数 `hudmap.at`）。nextest 单进程 `p1101_`+`p1100_` **35/35**（75.5s；复审时机器上有他会话的 2 个 cargo + 1 个 nextest）；整跑里 `facing_left_and_back` 一次 10.298s（外部负载下），隔离三连 4.574/4.608/4.529s——按负载噪声记，不构成用例成本。**变异**：S1/S3 ⇒ `facing_back_right_and_front_left` 红；S4/S5 ⇒ `facing_left_and_back` 红；S2 ⇒ `root_hit_flags_follow_each_trigger` 红；新增 N13（`if mz == 0`→`<= 0`）⇒ 两朝向例红、N19（`was_air = 1`→`2`）⇒ `jump_gate_and_gravity` 红、N20（`count_text` 的 `n == 1` → `"2/3"`）⇒ `hud_status_text_follows_endstate` 红；**N18（根门 `.status == 0` → `!= 1`）未被发现的缺口** = R2-01。**逐项**：R1-01..09 全部 closed（R1-05 的「胜闸取值时点」描述经复审对照原 `src/main.at` 第 155–156/296 行确认正确）；R1-10 仅记录。**frontmatter**：`supersedes_spec_components: []`、`new_spec_components: [docs/specs/ace-migration/m2-age.md#14]`（追加 §14、不取代 §13）正确。**健康**：`rustfmt --check` exit 0、无调试残留、tree clean。

| ID | 级别 | 内容 | 处置 |
|---|---|---|---|
| R2-01 | P3 | 根门弱化为 `!= 1`（「非 Won」而非「Playing」）时 24/24 仍绿——Failed 后的币是否仍计数无人断言 | 已修：`p1101_root_trigger_endstate_freeze` 增 `[3, 0]` ⇒ `(2, 0)` 且 `b1/b2/b3/bn` 全零 |
| R2-02 | info | §14 规范稿正文尚未入计划 | 已把定稿全文折入本节（见下） |

2026-11-30 stage: work（R2-01 修复）| PLAN-1101 r1 | outcome: pass | commit: auto-lang `e2ac4e4d1`（基面 `7e90a4a5c`；1 文件，纯新增断言）| 验证：**N18 复放**（`replay_r2.sh`）基线 35/35 → 变异后 34 通过/1 红 → 复原后 35/35；`endstate_freeze` 单例 4.838s；`rustfmt --check` exit 0；tree clean；`src/` 零改动。

**AC 终态**：AC-01 **pass**；AC-02 **有界 pass**（适用集 24 例 + 负控；P-01..P-08 具名 pending；§6「断开纹理或误投相机控制必须被捕获」明文未满足）；AC-03 **pass**（独立上下文、两轮、23 组变异 + 临时探针 + 至少一个区分性反例）。AC-04 归 merge。**冻结提交 = `e2ac4e4d1`**。

**规范增量定稿（merge 落盘，追加 `docs/specs/ace-migration/m2-age.md` §14）**：

> ## 14. Platformer 3D 的 AV 有界接管（PLAN-1101）
>
> 输入为 AGE 标准方言的**迁移**闭包（`av/tests/fixtures_plan1101/{main,player,coin,boundary,hudmap}.at`，逐行映射 age-examples `ea0fc59` `games/platformer-3d/src/*`；`hudmap` 仅两个 `fn` 提升为 `pub fn`，函数体逐字等于原源）。原源是 PLAN-035 `components-3d-audio-hud` 方言（`model { var … }`、`character3d`/`camera3d`/`objects3d`/`triggers`/`presentation3d` 块、带载荷 `Life.Tick(dt)`、`input.*`/`camera3d.*`/`refs.body.move3d|grounded|pose`、`events.*`、`spawn`/`bind`、`objects.despawn_batch`、`sfx.play`、`round.request`、`animated3d.glb`/`textured3d.glb`），受检前门整体具名拒；按**有界交付**登记。**该形态为 agent 默认、未获用户裁定**（计划 §10 DEC-1101-01；合入前须用户确认）。
>
> 已验（AV 车道）：根回合状态机经块形 handler（`on { .Trigger(pr) -> {…} }`，`pr` 为原 `triggers {…}` 声明序，载荷由 `SendArgs` 定向派发）——三枚 + 抵终点 ⇒ Won、未齐/早到终点不胜、危险与两个坑 ⇒ Failed、终局后任何触发不改局（原 `if .status != 0 { return 0 }` 先于计数；门只认 Playing，不是「非 Won」）、命中标志随每次触发重置、同定义实例隔离；Coin `on Hit` 的 `alive` 标志；HUD 文本随回合变化（`text count_text(taken) {}` / `text status_text(status) {}`：`0/3`→`2/3`→`3/3`，`Playing`/`Won`/`Failed`）；Player 指令形 `on Life.Tick` 的纯逻辑面（跳闸、固定 `dt` 重力步、单轴 4 与对角 2.828、八向相机相对朝向、idle/walk/jump 的 clip 选择；输入/相机/接地服务结果以模型字段 `jump/mx/mz/cam_yaw/support` 的初值替代）；场景行冻结值（三平台 `cx/cz`、三币 `px/py/pz`、隐形 `cylinder3d` 的 deck/pit/mark）。
>
> **具名未支持**：相机相对位移与真实物理、跟随相机环绕缩放、危险/坑的真实触发、触发快照消费与整批销毁、GLB 模型/外部纹理/动画、音效 cue、Enter 新局、根与 Player 的 Tick 连锁——需前门 3D 组件块/场景元素语义/带载荷 Tick 或宿主 3D typed op。**如实边界**：（1）一次性收集未交——同一币重复触发根计数照加；胜闸取值时点亦不同（原源看整批事件前的 `taken`，末币与终点同 tick 不胜；迁移闭包逐事件即时累加则胜）；（2）父→子实例调用在块形 handler 里过前门、定向派发被 `source.age.component-unsupported` 拒，指令形里语法拒——根终局冻结与 Player 侧不连通；（3）`model3d.glb` 闭包编译通过但 AV 观察车道拒 `lower.intrinsic`，`animated3d`/`textured3d` 构造器未知；（4）原验收要求的「断开纹理或误投相机控制必须被捕获」在本交付无可达判别面。另：绑定字面文本叶 `text "x" (text: .field)` 在 AV 观察面只出字面量、不随状态变，仅作准入叶；场景实例行逗号分隔多属性被报成 `view` 出口重复（误导性诊断，换行分隔合法）。原 `verify_game3d.py --controls` 验的是旧 VM 链，按 AG016/AG026 收据复用；driver 会话面对本闭包未实测。
>
> 永久 oracle：`ace-av` `plan1101_platformer3d_av.rs`（24 例）。**本交付不得读作完整 G3-01..08 的 AV 接管。**

**pending_closeout_gates（merge 持有，均以用户确认 DEC-1101-01 为前提）**：m2-age.md §14 按上述定稿落盘；KNOWN-DEBT 登记 `D-1101-G3-AV-01..05`（草稿在 `plan-artifacts/plan-1101/debt-entries-draft.md`）；归档；wt-guard + 清树；landing checks；batch regression 判定（1101 非 10 的倍数、无具名里程碑 ⇒ 不 due）。**next**: user（DEC-1101-01）→ merge。

2026-11-30 **DEC-1101-01（用户裁定）= A 有界交付**：用户经裁定请求确认按 A 合入——以 AGE 标准方言的同源迁移输入开 AV 会话、只交可达格，其余具名 pending 并登记债务；AC-02 按「适用集」口径验收（§6「漏原玩法行…使验收失败」对受检前门不可达的行不再适用——可达行仍不得省略，不可达行逐项具名）；§6「断开纹理或误投相机控制必须被捕获」明文未满足（P-04/P-05）。此前的 agent 默认由此裁定追认。

2026-11-30 stage: merge（PLAN-1101:r1）| outcome: **landed + canonical_verified** | main: auto-lang master @ `8d1cf5f1a`（自基面 `66d610b8d` 起仅 docs 提交，`docs/` 外零改动）

**prepared**：reviewed_commit `e2ac4e4d1`（两轮独立复审 pass）；规范增量以 docs-only 后继提交落在 worktree：`fec38d1d5`「docs(specs): the platformer 3d bounded AV takeover support scope (Plan 1101)」（仅 `docs/specs/ace-migration/m2-age.md` +10 行，新增 §14）——与 §9 review 收据的规范增量定稿逐点一致，仅 DEC 一句由「未获用户裁定」改为「用户裁定确认」；实现/依赖未变（auto-ui `9546befe` / down `456c86a` / age-examples `ea0fc59` 零改动）。源哈希 `m2-age.md` sha256 前 16 `ab8a2005490ee82d`。

**landed**：worktree 内 `git rebase master`（4 提交，无冲突）；`git range-diff` 四项全等（`=`）。旧→新映射：`188c9fe8c→d6292e980`、`7e90a4a5c→b6fb1d08e`、`e2ac4e4d1→aa890bf0a`、`fec38d1d5→fe409cf27`。主检出 `git merge --ff-only plan-1101-dev`：master tip = **delivery commit `fe409cf27`**，`git log --merges 8d1cf5f1a..master` 为 0（线性）。主检出上他会话的未提交 `docs/design/**` 改动未被触碰。**主检出冒烟**：不在主检出另起构建——冻结组与用例证据取自 rebase 前提交，rebase 仅重放等价补丁（range-diff 全等）且 master 增量仅 docs（实现/依赖/配置/输入未变）。**canonical_verified**：`m2-age.md` §14「Platformer 3D 的 AV 有界接管」在 landed commit（第 321 行），文件 sha256 前 16 `ab8a2005490ee82d` 与 worktree 版本一致；`supersedes_spec_components: []`、`new_spec_components: [docs/specs/ace-migration/m2-age.md#14]`、`touched_goals: [GOAL-002]`；未写 specs.json/legacy ledger。

**债务登记**（`docs/plans/KNOWN-DEBT-AND-RISKS.md`）：`D-1101-G3-AV-01`（3D 服务调用/组件块/场景元素语义在受检前门与 AV 宿主端口之外）、`-02`（父→子实例调用不可派发）、`-03`（driver SDK 基座未刷新，3D 闭包会话格未验证）、`-04`（Model3D 在 AV 车道不可观察、动画/纹理 GLB 构造器未知）、`-05`（绑定字面文本叶不随状态变、实例行逗号分隔属性诊断错位——债务候选）。

**cleaned**：`wt-guard.ps1` 两树全 clean（`lang-1101/{auto-lang,auto-down}` 均无 reparse point）、两树 `git status` 零脏、`master..plan-1101-dev` 未落地提交 0 → `git worktree remove` ×2 → 分支 `plan-1101-dev` 删除（`fe409cf27`，已在 master）→ 组目录 `D:/autostack/.wt/lang-1101` 删除（`git worktree list`/`git branch` 无 1101 残留）。**收尾路径对账**：本计划实际使用的输出目录仅三处——两棵 worktree（含 ACE target 与 review 的 `target/test-groups/prepared` 缓存，随 worktree 删除，不回收）、`D:/autostack/plan-artifacts/plan-1101/`（28 个文件/2.9MB：普查探针与日志、复审日志、变异复放脚本、规范与债务草稿；摘要已折叠进本 §9）与系统临时目录下两个拼接中间件（已删）；无其他盘符/散落目录、无链接。plan-artifacts scope 整删，无具名持有。登记表 `.retention/policy.json` 追加 auto-lang/PLAN-1101 `deleted-at-merge (no holds)`（scopes 24，JSON 校验过，备份 `policy.json.bak-1101`）。

**landing checks**：auto-lang master tip = delivery commit `fe409cf27`（其后为本次归档提交）；ff-only 线性历史（`git log --merges 8d1cf5f1a..master` 为 0）；canonical `m2-age.md` §14 在主分支（sha256 前 16 `ab8a2005490ee82d`）。主检出仍有他会话的未提交 docs 改动（`docs/design/**`、`docs/plans/1097-*.md` 等，docs-only，非本计划所有，未触碰未提交）。**部署面观察**：本计划交付为测试/夹具/规范文档，无 release 二进制或服务重启义务；消费侧缺口见 `D-1101-G3-AV-01..05`。

**merge 会话测试时间表**：无新增用例、无新增测试执行。复用证据 = review 在 `188c9fe8c` 的 `p1101_`+`p1100_` 33/33 与固定组 `ace-av` 1978/20（20 红 = `foreign.prepared` 准备缺失，`D-1156-03` 已登记）、R1/R2 修复后的 35/35 与变异复放（S1–S5、N18 均红）；复用理由 = rebase 仅重放等价补丁（`range-diff` 四项全等）且 master 自基面起仅 docs 提交。**batch regression due 判定：不 due**——`docs/plans/.last-batch-regression.json` 的 `covered_commit 2b7d1b474`（覆盖 PLAN-1162）之后，PLAN-1101 的编号不是 10 的倍数、亦无具名里程碑达成；下次批量随编号为 10 的倍数的计划交付触发。

2026-11-30 stage: merge（PLAN-1101:r1）| outcome: **pass**（landed + canonical_verified + archived + cleaned）| delivery: auto-lang master `fe409cf27`（ff-only）| archive: `docs/plans/archive/1101-age-av-game-3d.md` status: archived | canonical: `docs/specs/ace-migration/m2-age.md` §14 | named_debt: `D-1101-G3-AV-01..05` | cleaned: 两树 + 分支 + 组目录 + plan-artifacts 全删，登记表已刷新 | batch_regression: not due | next: done

2026-11-30 stage: goal | plan_id: PLAN-1101 | plan_revision: r1 | round: 4 | from: merge | to: done | status: archived | outcome: pass | delivery: auto-lang `fe409cf27` | archive: `docs/plans/archive/1101-age-av-game-3d.md` | cleaned: 两树/分支/组目录/plan-artifacts 全删 | next: done
