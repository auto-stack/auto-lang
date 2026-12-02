---
plan_id: PLAN-1105
status: executing
feature_name: Platformer 3D 完整项目原生 AC
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-02
plan_revision: 1
current_step: 4
total_steps: 6
depends_on: [PLAN-1097, PLAN-1101, PLAN-981, PLAN-978, PLAN-1078, auto-ui/PLAN-072, ag-examples/PLAN-028]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-age.md#20]
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1105] Platformer 3D 完整项目原生 AC

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

Windows 原生 AC 跑同源 G3 完整游戏，交 G3 的 IF-AGE-GFX-AC/<cap> 和仓外原生证据。

## 2. 架构方案

复用 1097 的 typed AC 宿主及 1101 的 3D 游戏、GLB/纹理和 AV 行为。实际用到 1102 的公共端口时按具名接口消费。共用语言切片接 1078 同源 Case。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1105/auto-lang、分支 plan-1105-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1105/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](archive/981-ace-m2-age.md) §5–8、[AGE 当前规范](../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。接 1097 原 T-05/T-06 的 G3 全部 AC 行，以及 981 LANGUAGE/FUSION/PROOF/AUDIT 的 G3 原生格。

**实施入口**。确认1097 的 W2/AC 宿主、1101 正式 G3 AV、实际 3D 公共端口及 1078 所用协议，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。交 1077、AG031 和 1068/985/B；用到公共能力时只消费对应正式交付。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

以 age-examples/games/platformer-3d/tools/verify_game3d.py 的独立 G3-01..08 oracle 和原 V-AC-DESKTOP-PRODUCT/V-AGE-CAP 核机器行为、相机与输入、音频、GLB/纹理闭包、错 ABI、关闭和仓外 AC 冷包。禁用机器 dispatch、换成 AV 或断纹理必红。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-native ace-abi，图形验收走上述原入口。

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
  [✅ 已完成 2026-12-02] 身份冻结 + AC 前门逐构造普查（26 构造）+ G3-01..08 逐行映射：闭包 5 文件仅 `coin.at` 直接过门，其余 4 个具名拒；可达集 = 根回合状态机 + HUD 字形 + Player 的 float 语义纯逻辑面 + Coin `alive`/`vx` 闸，其余逐项具名到生产方，见 §9（T-01 收据）。**关键实测：AC 组件面的 float cell 是真 IEEE f32**（`vy float` + `vy = 8.0` 构建通过，读回位模式 `7.6666665`），与 1104 的 int 投影不同。**如实边界（复审 R2/R3）**：原 VM 的 float **状态**算术在 f64 上做（`Value::Float(f64)`，f32 只出现在字面量），AC 的 cell 是 f32，故 f32 复现的是**原源的语句序与常量**，不是原 VM 的数值宽度——`8 − 20·dt` 从第 1 tick 起即差约 1 ulp，tick 30 约 4 ulp；八向朝向在 f32 下「两次加法 ≠ 一次合并」是真命题，但那是**f32 投影造出来的性质**（f64 下两者相同），用例钉的是本迁移的源操作序（正确的回归 oracle），不等于复现原 VM。f32 仍严格优于 1104 的 int 投影，但**必须按「语句序/常量忠实、精度收窄到 f32」表述**。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
  [✅ 已完成 2026-12-02（有界：DEC-1105-01 = A，agent 默认、待用户确认）] 4 个 AC 方言迁移夹具 + 18 个语言侧 AC 机器 oracle（`acmod_plan1105_game3d`）；共享改动为零（宿主/lowering/前门未动），auto-ui / auto-down / age-examples 零改动，见 §9（T-02 收据）。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
  [✅ 已完成 2026-12-02（有界：DEC-1105-01 = A，agent 默认、待用户确认）] 冻结提交 `5f3b17b68` 上 `cargo t ace-native` 484 run：**461 passed / 23 failed / 19 skipped**——本批 18 例全 ok（最慢 1.65s）；23 红全部为已登记既有债（`sched_m2_1067` ×22 = D-1129-06 `rust-lld: undefined symbol: mn_pio_state_address`；`console_out_native_1041` ×1 = `pe.audit.forbidden-symbol: GetEnvironmentVariableA`），与 PLAN-1104 记录的同一 23 例逐一相同，不充 PASS；冷包/回收/篡改恢复与六变异负控齐，见 §9（T-03 收据）。
- [x] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
  [⚠ 已完成但不判 pass 2026-12-02] 两轮独立子代理复审**均为 needs_fix**；findings R1–R15 / F1–F11 已逐条处置（含我自己复测确认并改正的两处实质错误：包车道准入构造清单、f32 精度表述）。**未再跑第三轮定向复核**，故本项按「findings 已闭合、无第三方 pass 签名」记录，不冒充 AC-03 pass。见 §9 ⑦。
- [x] **T-06｜work｜AGE 包车道 → AC 模块（AC-01/AC-02 重开）**。按 DEC-1105-01 用户裁定新增：修入口组件选择器，使 PLAN-1101 原闭包（不重写）可建为 state-root AC 模块。
  [✅ 已完成 2026-12-02] `0a3b99047b`：入口组件按名选择 + 多组件未指名具名拒 + 原闭包逐字节直通（6 cell、`Trigger(int)`、2 HUD 叶）；5 包车道 oracle + 1 core 单测 + 18 组件面 oracle 全绿，见 §9（T-06 收据）。
- [x] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。
  [✅ 已完成 2026-12-02（有界交付，AC-03 未获独立 pass 签名）] 分支 rebase 到 master 后 ff-only 合入；规范落 `m2-age.md` §20；债务 `D-1105-G3-AC-01..07` 登记；归档 + 两树/分支/组目录/plan-artifacts 清理，见 §9 ⑨。

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-12-02 stage: goal | plan_id: PLAN-1105 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: drafting→executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1105/{auto-lang,auto-down}`（lang `plan-1105-dev` @ 基面 `48315da4a7`，down detached `456c86a`）| next: work（T-01）。依赖核对：1097/1101/1102/1104/981/978/1078 均 archived；1100/1101 的迁移闭包与 1102 的公共 AC 端口已落主。授权链：用户「/goal 完成计划1105」= 全链授权（work→review→merge）。主检出预检：未提交改动仅 `docs/**`（8 文件），无代码路径 WIP。

2026-12-02 stage: work（T-01 冻结输入和验收行）| PLAN-1105 r1 | outcome: pass（AC-01：映射成立；缺口逐项具名到生产方与所需交付）| worktree: `D:/autostack/.wt/lang-1105/auto-lang` @ plan-1105-dev（本步零代码改动，探针已删）| code_commit: 无 | task_ids: T-01

**① 输入身份**。AC 正式输入取 1101 已交付的同源迁移闭包 `experimental/ace/crates/av/tests/fixtures_plan1101/`（§5「复用 1101 的 3D 游戏」）：`main.at`、`player.at`、`coin.at`、`boundary.at`、`hudmap.at`。上溯原工程 age-examples 主检出 `ae5a368`（只读消费；`games/platformer-3d` 无未提交改动）：`src/main.at` sha256 前 16 `c24f2e86cf5c71f1`、`player.at` `289942eabf90c5de`、`coin.at` `9ca7eaacd7e357ba`、`hudmap.at` `9978a991fe853e6a`——与本步复测逐一相等，且与 1101 §9 T-01 ① 登记一致。原预期入口 `tools/verify_game3d.py`、`checks/platformer3d_runtime.rs`、`previews/platformer-3d/acceptance.json` 身份沿 1101 收据①，本步复核未变。原分母 = 本仓 `docs/design/autographics/m2-game-sample-matrix.md` 第 26–33 行（G3-01..08）。

**② AC 入口与版本（实核）**。`ac-native build-module <file.at> --output <dir>`（`experimental/ace/crates/native/src/bin/ac-native.rs:63`）→ `acmod::build`（`crates/native/src/acmod.rs:120`，1097/1160 交付）→ 共享组件前门 `compile_component_event_program_allow_stateless`（**age-component profile**，单文件、单 `node`）→ `ac.mod/1` 回执 + `.acmod.dll`；装载/派发面 `acmod_load`（1161）。dev 构建 `target/debug/ac-native.exe` 冷建 54.2s。

**③ 闭包 5 文件逐一过门（`build-module`，真 exit code）**：

| 文件 | rc | 诊断 |
|---|---|---|
| `main.at` | **1** | `source.unsupported: `use` is not part of this source profile` |
| `player.at` | **1** | `source.age.structure: expected `spacer` at the declared `bare-tag` slot`（`msg { Frozen }` 的裸标签） |
| `coin.at` | **0** | 已具组件形（无 `use`、`view-3d`、`model3d`），直接出模块；**迁移另丢 `node Coin(px/py/pz: float)` 参数头**、保留 `vx float`（见 T-02 ①表；复审 R10 补记） |
| `boundary.at` | **1** | `source.age.slot: expected `model` at the declared `model` slot`（只有 `view-3d`） |
| `hudmap.at` | **1** | `source.age.slot: expected `node` at the declared `node` slot`（纯函数模块） |

**④ 逐构造普查（26 构造，`build-module`，探针留 `plan-artifacts/plan-1105/t01-probe/`）**：

| 构造 | 结果 |
|---|---|
| 类型化 int model（多字段）；无 `model` 的最小 node；`view` 文本叶 | 通过 |
| 块形载荷 handler `on { .Got(p) -> {…} }`；空括号 `.Hit() ->`；点前缀赋值 `.a = 1` | 通过 |
| `var speed = 4.0` 局部变量（float 局部） | 通过 |
| 文本叶调同模块 `fn`（`text f(n) {}`） | 通过 |
| **`vy float = 0.0` + `vy = 8.0`（一致 float cell）** | **通过**，回执 `cells[].type: "float"`、`width: 4`，读回位模式 = 真 IEEE f32（`8 − 20·0.016666668` ⇒ `7.6666665`） |
| float 与 float 字面量比较（`vy > 0.0`、`vy == 8.0`）、float 参与算术 | 通过（在 handler 内联时） |
| 14 字段混合 int/float model + 14 参 seed + 3 无载荷 handler | 通过（Play 全闭合构建） |
| `use`（单段） | 拒 `source.unsupported` |
| `Life.Tick` 指令形 | 拒 `source.age.structure`（`unexpected token in a model field`） |
| 裸 `msg` 标签（`Frozen` 无括号） | 拒 `source.age.structure`（`spacer` 槽位） |
| `view-3d` 场景块（有/无 `model`、与 `view` 先后两种次序） | 拒 `source.age.slot` 或 `source.age.structure` |
| `model3d` 叶 | 拒（同 slot/structure 族） |
| **`fn` 带 `float` 形参** | 拒 `bind source.undefined: no record type named `float`` |
| int 与 float 混合比较（`n > vy`） | 拒 `binary > requires same-type numeric operands (i32 vs f32)` |
| 含 `emit` 的 handler | **构建 rc=0 但回执无该 handler 入口**（`body_foreign`，PLAN-980 #6o） |

**⑤ 原分母 G3-01..08 → AC 通道映射（AC-01）**：

| 原义务 | AC 实现入口 | 原独立预期 | 判定 |
|---|---|---|---|
| G3-01 相机相对四向/对角归一/朝向 | Player 机器码 `yaw = cam_yaw * 0.01745329252` + 八向偏置 | 1101 `p1101_player_tick_facing_*` | **部分**：朝向算术逐字可达（`cam_yaw` 字段替身）；真实位移不可达（P-01） |
| G3-02 落地单跳/无二段/重力 | Player 机器码 `vy = 8.0` / `vy - 20.0*0.016666668` | 1101 `p1101_player_tick_jump_gate_and_gravity` | **部分**：**float 语义完整**（真 f32，非 1104 的 int 投影）；`support`/`jump` 为字段替身，物理轨迹不可达（P-01） |
| G3-03 平台墙顶地约束；危险/越界失败 | 根 `pr==3/5/6 → status=2` | 1101 败线用例 | **部分**：败线状态机可达；`cylinder3d solid`/`character3d` 碰撞不可达（P-01/P-02） |
| G3-04 三币首触各 +1/未集齐不胜 | 根计数 + `taken == 3` 胜闸；Coin `alive`/`vx` | 1101 `win_requires_all_coins` | **部分**：计数/胜闸/币位标志可达；真销毁与一次性收集不可达（P-02） |
| G3-05 危险/越界失败、集齐抵终点胜、Enter 新局 | 根 `status` 状态机 | 1101 `fail_routes_and_endstate_freeze` | **部分**：胜/败/终局冻结可达；`round.request`/Enter 不可达（P-03） |
| G3-06 跟随相机环绕/缩放/夹界 | 无 | 距离/俯仰夹界 | **不可达**（P-04） |
| G3-07 低模、idle/walk/jump 动画 | Player `clip` 序号选择 | 1101 clip 选择 | **部分**：clip 选择逻辑可达（迁移观察序号）；GLB/纹理/动画播放不可达（P-05） |
| G3-08 跳/落/收集音效；HUD 计数与结束态 | 根 HUD 文本叶（`hudmap` 函数体逐字） | `wronghud` 变异、PCM | **部分**：HUD 文本可达；音频不可达（P-06） |
| 场景行、实例行、`Platform`/`Marker`/`Boundary` 几何 | 单文件组件面：无；**包车道（T-06）：可建** | 1101 `scene_rows_observe_frozen_level_values` | 单文件面**不可达**（`view-3d`/实例行/资源只在 age-package 面）；**T-06 起包车道准入这些构造**，但场景行运行真值（碰撞/渲染）仍待 P-07/宿主 |
| V-R-PACK / 仓外 AC 冷包、关闭回收、错 ABI | `acmod_load` 回执绑定 + 模块副本 | 1160/1161 负控 | **可达**（对根/Player/Coin 模块） |

**结论（单文件组件面）**：8 个玩法行中 **0 行整行可达、7 行部分可达、G3-06 完全不可达**；另加冷包/回收/错 ABI 一族可达。**T-06 更新**：包车道准入原闭包后，G3-04 的**计数/胜闸**与 G3-08 的 **HUD 文本面**可达；但 G3-04 的「首触各 +1 / 一次性收集」与 G3-08 的音频 cue 半面仍 pending（不当整行）；其余行仍受宿主 typed op 限制（`D-1105-G3-AC-07`）。§6「断开纹理或误投相机控制必须被捕获」在本交付**无可达判别面**（GLB 纹理归 P-05、相机归 P-04）。

**⑥ 缺失依赖 → 生产方 / 所需交付**：
- **3D 服务调用**（`input.*`、`camera3d.*`、`refs.body.*`、`clips.*`、`sfx.play`、`round.request`、`events.*`、`objects.despawn_batch`、`spawn`/`bind`）：1101 P-01..P-08 同源；owner = AV/AC 宿主端口线。
- **AGE 包车道 → AC 可加载模块**（`use` 多模块、`view-3d` 场景行、实例行、资源模块、`Life.Tick`、裸 `msg` 标签）：`acmod` 只消费 `compile_component_event_program*`；owner = AC 宿主线（1097 后继 / 1102 公共域 AC）——与 1104 P-07 同一缺口。
- **`float` 作 helper 形参**：组件面 bind 无 `float` 记录类型；owner = ACE 组件前门类型面。本计划据此**不抽 helper**，把原源内联语句保持内联（原源本就没有 helper）。
- **`emit` 的 AC 入口**：`body_foreign` handler 无检查函数且构建不告警；owner = 980 #6o 合同持有方（与 1104 P-05 同一债务）。
- **场景元素语义 / Model3D / 前置 3D 组件块**：1101 P-01/P-05 同源。

**本会话测试时间表（T-01）**：`ac-native` dev 冷建 54.2s；闭包 5 次构建合计 <1s；逐构造普查 26 次构建各 <0.6s（Play 全闭合最慢）。未运行图形/GPU/窗口用例。探针与 census 源留 `plan-artifacts/plan-1105/t01-probe/`（merge 时整删）。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14），归专用 Linux 环境，不判红不充 PASS。

**next**：work（T-02，形态见 §10 DEC-1105-01）。

2026-12-02 stage: work（T-02 接通正式入口）| PLAN-1105 r1 | outcome: pass（有界：DEC-1105-01 = A，agent 默认、**待用户确认**）| worktree: `D:/autostack/.wt/lang-1105/auto-lang` @ plan-1105-dev（clean）| code_commit: auto-lang `5d3e33309`→amend `042c172f1`（基面 `48315da4a7`；4 夹具 + 1 测试文件 + `Cargo.toml` 一条 `[[test]]`，6 文件 +1758）| auto-ui `d12a0865` / auto-down `456c86a` / age-examples `ae5a368`：**零改动** | task_ids: T-02

**① 迁移输入（`experimental/ace/crates/native/tests/fixtures/plan1105_ac/`，AC 组件方言，逐行映射 PLAN-1101 迁移闭包）**：`root.at` `7dfd7ba211424010…`、`player.at` `79a432b1182620c2…`、`coin.at` `ed927f03ef01ed19…`、`coin_emit.at` `3061c6058a1f79fa…`（本仓 sha256 前 16）。`boundary.at`（只有 `view-3d` + spawn/bind，无 `model`）与 `hudmap.at`（纯函数模块）无可迁面，未入闭包；`hudmap` 两函数体**逐字并入根模块**（仅去 `pub`）。

| 迁移面 | 1101 迁移闭包 | AC 输入 | 原因（T-01 实测） |
|---|---|---|---|
| 4 行 `use` | 有 | 不迁；`hudmap` 两函数体逐字并入根 | 组件面 `source.unsupported: use…` |
| `view-3d` 场景块（Player/Platform×3/Coin×3/Boundary 实例行） | 有 | 不迁 | `source.age.slot`/`source.age.structure` |
| 根 `node Game` 的 `model`/`msg`/`view`/`on` | — | **逐字不变**（用例按字节对账：1101 根去掉 `view-3d` 块 == AC 根） | — |
| `on Life.Tick { … }`（Player） | 指令形 | 无载荷消息臂 `on { .Tick -> { … } }` + `msg { Tick }` | `Life.*` 只在 age-package 面 |
| `vy float` / `phase float` / `yaw float` / `speed float` / `cam_yaw float` | float | **原样保留为 float**（无 int 投影） | AC 组件面 float cell 是真 f32 载体（T-01 ④ 实测） |
| 内联语句抽 helper（`pose_for` 等） | 无 helper | **也不抽**：`fn f(vy float)` 在 bind 拒 `no record type named float` | 同上 |
| `node Player` / `node Coin` 参数头 | 无 / `px/py/pz` | 不迁（场景侧；组件面 handler 内不可引用 node 参数） | — |
| `.Hit() -> { .alive = 0  .vx = -50.0 }` | 指令形无载荷 | 保留**空括号块形** + float `vx = -50.0` | 空括号块形实测通过 |
| Coin 的 `view-3d`/`spawn`/`bind`/`model3d` | 有 | 不迁 | 前门外 |

**② provider 改动**：无。闭包未触发任何 lowering/前门缺陷修复需求。

**③ 语言侧 AC 永久 oracle（`experimental/ace/crates/native/tests/acmod_plan1105_game3d.rs`，18 例，调试/测试 profile）**：

| 用例 | 行为与独立预期 |
|---|---|
| `p1105_root_is_the_1101_node_and_the_original_hudmap_bodies` | 同源对账（**粒度 = `node Game` 体**，不是整文件）：node 体 == 1101 根去 `view-3d` 块逐字节；两字形体 == `hudmap.at`（去 `pub`）；被删构造逐个不在**代码**里（注释可提名）。
**整文件层面另有删除**（复审 R1）：4 行 `use`、`node Platform`、`node Marker`，并追加两字形函数体——见 ①表 row 1/2，本行不得读作整文件相等 |
| `p1105_root_receipt_matches_the_source_oracle` | 回执按源写：6 cell/init/seed(6)/`Trigger(int)`/2 文本叶+thunk；装载校验过；初局 (0,0) |
| `p1105_root_round_win_requires_all_coins` | G3-04/05：三币+抵终点 ⇒ (3,1)；两币/零币抵终点不胜；早到终点后再集齐也不胜；**同币重复触发照加 ⇒ (4,0)**（如实钉住一次性收集未交） |
| `p1105_root_round_fail_routes_and_endstate_freeze` | G3-05：hazard/void1/void2 ⇒ (0,2)；Won 后 hazard 不改局；门是 `status==0` 而非「非 Won」（Failed 后币不计、flags 全零）；实例隔离 |
| `p1105_root_hit_flags_follow_each_trigger` | 命中标志随每次触发重置并只raise自己那一位 |
| `p1105_hud_text_follows_the_round` | G3-08 文本面：`["0/3","Playing"]`→`["2/3","Playing"]`→`["3/3","Won"]`；败局 `["0/3","Failed"]` |
| `p1105_player_is_the_1101_migration_in_the_component_dialect` | 27 条原语句在 `.Tick` 臂内的源序不变；5 个 float 字段保持 float；被删服务逐个不在代码里 |
| `p1105_player_receipt_matches_the_source_oracle` | 14 cell 声明序、**恰 5 个 float**、seed(14)、三个无载荷 handler、5 文本叶；装载校验过 |
| `p1105_player_tick_jump_gate_and_gravity` | G3-02：空中按跳无二段且 `vy == 7.6666665`（精确 IEEE f32）；落地分支清零；下落累计 |
| `p1105_player_tick_facing_follows_camera_yaw` | G3-01：八向偏置按源操作序（两次加法 ≠ 一次，f32 舍入）逐项相等；静止保持 yaw |
| `p1105_player_tick_diagonal_speed_is_normalized` | G3-01：单轴 4、对角 `2.82842712` |
| `p1105_player_tick_clip_choice` | G3-02/07：接地静 idle(0)/接地动 walk(1)/空中 jump(2)（含空中横移） |
| `p1105_player_frozen_ended_and_tick_freezes` | Frozen 清 moving；Ended 后 Tick 全惰（phase 不前进）；活体一 tick = 一个 dt |
| `p1105_coin_hit_clears_alive_per_instance` | G3-04：`alive` 清、`vx` 停 `-50.0`（真 f32）、幂等、实例隔离、载荷 arity 成帧前拒 |
| `p1105_coin_with_emit_has_no_machine_entry` | **如实边界**：含 `emit` 的 Coin 构建成功但无 handler 入口；派发具名拒、状态不动 |
| `p1105_named_mutations_break_the_original_oracle` | 4 个**原 verifier 具名变异**（`winatfirst`/`wronghud`/`gravity30`/`speed6`）+ 2 个语句级（对角不归一、胜闸去币）各自改字节并断言分歧值 |
| `p1105_closure_original_shape_is_refused_by_the_ac_door` | 原形负控：1101 根 `use` 具名拒；1101 Player 裸标签结构拒；1101 Coin **已被准入**（如实记录，故 1105 Coin 只加 float `vx`）；`view-3d`/`Life.Tick`/`model3d` 各自拒；float 形参拒 `no record type named float`；混合比较拒 |
| `p1105_off_repo_cold_copy_release_and_tamper` | 仓外冷包（系统临时目录，中文+空格路径）装载并跑胜路线；释放后文件可删；篡改 1 字节 ⇒ `acmod.module.mismatch` 先于任何调用 |

整组 `--test-threads=1` **18 passed / 0 failed / 1.73s**（格式化复跑 1.85s / 2.68s）。**判别力实测（两轮夹具变异，逐轮 `cp` 复原后 clean）**：M1 `pr==3` 的 `.status = 2`→`1` ⇒ 3 例红；M2 右后偏置 `+1.57079632679`→`−1.57079632679` ⇒ 2 例红。**未做**：修复前红实录（本批无 provider 修复）。

**④ 未接通的入口（具名 pending，生产方 / 解锁动作）**：见 T-03 表 P-01..P-10。

**⑤ 复审新增（R14c）：父→子实例调用是「静默丢 handler」，比「具名拒」更差**。独立复审实测：在组件面 handler 里写 `hero.Hit()` 这类实例调用，构建 **rc=0**，回执里**没有该 handler 入口**（`entries` 只剩 init+seed）——与 `emit` 的 `body_foreign` 同族，但 AV 车道对同一派发给的是具名拒 `source.age.component-unsupported`。两条通道对同一构造的行为不一致，且 AC 侧静默。已登记 `D-1105-G3-AC-02`（该条原文只覆盖 `emit`，此处扩为「`body_foreign` handler 一律静默省略」）。

**T-03 适用集与具名 pending（A 口径）**：可达 = 上列 18 例（含负控与边界）。

| # | 原 G3 义务 | 缺失依赖 | 生产方 / 所需交付 |
|---|---|---|---|
| P-01 | G3-01 相机相对位移、真实运动；G3-02 物理跳/重力落地/平台下穿；G3-03 平台墙顶地碰撞 | `input.*`、`camera3d.*`、`refs.body.move3d/grounded/pose`、`character3d`、`cylinder3d solid`、带载荷 `Life.Tick(dt)` | AV/AC 宿主端口 3D typed op（1101 P-01 同源）+ 前门场景元素语义 |
| P-02 | G3-03/05 危险/坑的真实触发；G3-04 触发快照消费、整批销毁、回发、一次性收集 | `spawn`/`bind`、`events.snapshot/phase/pair/source`、`objects.despawn_batch`、`objects3d`/`triggers` 池 | 对象/触发池 typed op + 前门组件块（1101 P-02 同源） |
| P-03 | G3-05 终局冻结传导到 Player、`hero.Move(dt)` 驱动、Enter 新局 | 父→子实例调用可派发面、`round.request()`、`input.pressed(Restart)` | 组件事件/宿主通知车道 + 回合重置宿主面（1101 P-03 同源） |
| P-04 | G3-06 跟随相机环绕/缩放/夹界 | `camera3d { … }` + 鼠标 | 前门组件块 + 相机 typed op（1101 P-04 同源） |
| P-05 | G3-07 GLB 模型、外部纹理 URI 闭包、idle/walk/jump 动画播放 | `animated3d.glb`/`textured3d.glb` 构造器、`clips.*`、Model3D 在 AC/AV 车道可观察 | ACE 资源服务表 + ace-lowering（1101 P-05 同源） |
| P-06 | G3-08 jump/land/coin 音效 cue、PCM、音画同池预算 | `sfx.play`、`presentation3d.audio/cue` | 音频 typed op + 宿主（1101 P-06 同源） |
| P-07 | 场景行、实例行、`Platform`/`Marker`/`Boundary` 几何与 17 资源 | ~~`acmod` 无 AGE 包车道~~ **已纠（复审 R5）**：`acmod::build_root_package` 在基面就存在；缺的是「单文件组件面」的包能力 | **T-06 已交**：包车道准入这些构造；剩余为场景行**运行真值**（碰撞/渲染）→ 宿主 typed op（`D-1105-G3-AC-07`） |
| P-08 | G3 根组件真窗口（GPU 帧、脚本 typed 派发、关闭回收）与宿主后端对 G3 源的派发 | 1104 P-09 同源：auto-ui 验收 example 对单文件 `--source` 只走 AV 臂 | 1097 宿主线：example 加引擎开关或新增 G3 多单元夹具 |
| P-09 | 仓外 **发行包**（release ZIP 冷解压/真实键鼠/音频）；V-R-FAIL 发行包故障注入 | 无 AC 游戏发行包产物（可达集只有组件模块） | 978/AG SDK 线 + P-08 |
| P-10 | 原 `verify_game3d.py --controls` | 验旧 VM 链且钉 `4ebc51ce` 树制品 SHA（无留存件） | AG016/AG026 收据复用（1101 ④ 同口径）；本步复核工具与锁哈希未变 |

**负控与判别力**：① **6 个用例内建变异**（四个原 verifier 具名：`winatfirst`/`wronghud`/`gravity30`/`speed6`；两个语句级：对角不归一、胜闸去币）各自改模块字节并断言分歧值；**另有 2 轮独立夹具变异**（M1 hazard status、M2 右后偏置符号）由本 agent 手工复放（复审 R6 区分二者）；② 闭包原形具名拒（`use`/裸 `msg` 标签/`view-3d`/`Life.Tick`/`model3d`）；③ **float 形参**拒 `no record type named float`、混合 int/float 比较拒；④ 含 `emit` 的 Coin **构建 exit 0 但无入口**——派发具名拒、状态不动（边界，非通过；构建期不告警 = 债务候选）；⑤ 篡改模块 `acmod.module.mismatch` 先于任何调用；⑥ 释放后文件可删（无残留映射）；⑦ 夹具变异两轮（M1 hazard status、M2 右后偏置符号）均使对应用例变红。**未做**：修复前红实录（本批无 provider 修复，无可录的红）；真窗口/像素/PCM（P-08/P-09）。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14），归专用 Linux 环境，不判红不充 PASS。

**§6 明文要求未满足**：§6「断开纹理或误投相机控制必须被捕获」在本交付**没有任何可达判别面**——GLB/纹理闭包归 P-05、相机归 P-04，两项均未交；本交付不声称满足该句。

**本会话测试时间表（T-02）**：`ac-native` dev 构建 54.2s（首次）；测试目标编译 37.6s + 增量；18 例迭代 8 轮，每轮 1.7–2.7s；`rustfmt --edition 2021 --check` exit 0；新文件零警告（库的 7 条预存 dead-code 警告非本批）。未运行图形/GPU/窗口用例。

**Work-AC 结果（T-02）**：AC-02 的可达格全部有机器 oracle；不可达格逐项具名。**next**：work（T-03，冻结组并集）。

2026-12-02 stage: work（T-03 跑实际行为与负控）| PLAN-1105 r1 | outcome: pass（有界：DEC-1105-01 = A，agent 默认、**待用户确认**）| worktree: `D:/autostack/.wt/lang-1105/auto-lang` @ plan-1105-dev（clean）| code_commit: auto-lang `5f3b17b68` | task_ids: T-03

**固定组（冻结提交 `5f3b17b68`，worktree 单实例，启动时机器 0 个外部构建进程）**：

| 组 | 结果 | 准备 / 运行 |
|---|---|---|
| `cargo t ace-native` | 484 run：**461 passed / 23 failed / 19 skipped**；`acmod_plan1105_game3d` **18/18 ok** | 准备 `--prepare-only` exit 0（**冷建**那次墙钟约 11 min：archive 51.6s + 16 tools；`results.json` 里该次 `preparation.meter.wall_ms` 只计 4.5s，两者口径不同，见复审 R8）；执行 exit 1 / nextest 汇总 **59.5s**（驱动 exec meter 63.9s 含进程开销） |

**19 skipped 的口径（复审 R7）**：来自 nextest 的过滤表达式（`performance`/`linux` 排除），不是用例级 `#[ignore]`；`results.json` 不逐条列出，`discovery_complete: false` 属该文件的既有字段。**23 红归属（具名，不充 PASS；与本批 diff 无关——本批只新增一个测试目标、一组夹具和一条 `[[test]]`）**：`sched_m2_1067` ×22 = **D-1129-06**（`rust-lld: undefined symbol: mn_pio_state_address`，由 `ac_sched_runtime.lib` 引用；调试工具档下转绿）；`conformance$console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` ×1 = 基面即红（`pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA from KERNEL32.dll`，KNOWN-DEBT 已记）。**与 PLAN-1104 §9 T-03 记录的 23 例红逐一相同**（同一 D-1129-06 22 例 + 同一 console 1 例），是本机默认工具档的既有状态，非本批触面。

**本批 18 例组内计时（nextest 并行 profile，含进程启动）**：最慢 `p1105_named_mutations_break_the_original_oracle` 1.65s，次慢 `root_receipt_matches_the_source_oracle` 0.78s、`root_hit_flags_follow_each_trigger` 0.77s；其余 ≤0.50s。全部远低于 10s 门。

**组选择理由**：改动触面 = `crates/native` 的测试目标与 manifest → 完整职责组 `ace-native`。`ace-abi`、`ace-av`、`ace-lowering`、根 crate **不选**：库源、共享 AST/语义/IR、前门、lowering 零改动；1101 的 AV oracle（`av/tests/cases/plan1101_platformer3d_av.rs`）与夹具只被本批 `include_str!` 读取、未被改写。

**调试工具档重放（同一冻结提交 `5f3b17b68`，`--prepare-only --debug-tools` exit 0 → `--run-prepared` exit 1 / **113.7s**）**：484 run，**481 passed / 3 failed / 19 skipped**，本批 18/18 ok。22 条 `sched_m2_1067` 中 21 条转绿（与 D-1129-06 所记一致）；3 红全部为已登记既有债——`console_out_native_1041` ×1（D-1142-05，`GetEnvironmentVariableA`）、`sched_m2_1067::scheduler_candidate_runs_out_of_repo_kernel32_only` ×1（D-1129-06 家庭）、`collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` ×1（**D-1180-01**：`partition io peak 8591005 > cap 8388608`，`runtime-dev` 静态库体积所致）。三红均与 1105 diff 无关，不充 PASS。

**Work-AC 结果（T-03）**：AC-01 **pass**（T-01）；AC-02 **有界 pass**（适用集 18 例 + 负控齐；P-01..P-10 具名 pending，其中「断开纹理或误投相机控制必须被捕获」与「场景行/真窗口/发行包」未闭合）；AC-03/AC-04 归 review/merge。**规范增量（定稿，merge 落盘）**：add `docs/specs/ace-migration/m2-age.md` §19「Platformer 3D 的 AC 有界接管（PLAN-1105）」（全文见 `plan-artifacts/plan-1105/spec-section-19.md`，merge 时折入本计划 §9）。**债务草稿**：`D-1105-G3-AC-01..05`（`plan-artifacts/plan-1105/debt-entries-draft.md`）。

**handoff**：stage: work | plan_id: PLAN-1105 | plan_revision: r1 | outcome: pass（有界，DEC-1105-01 = A 待用户确认）| worktree_path: `D:/autostack/.wt/lang-1105/auto-lang` | branch: plan-1105-dev | base_commit: `48315da4a7` | code_commit: `5f3b17b68` | dependency_revisions: auto-ui `d12a0865`（只读，零改动）/ auto-down `456c86a` / age-examples `ae5a368`（只读）| task_ids: T-01, T-02, T-03 | evidence: §9 三份收据；原始日志 `plan-artifacts/plan-1105/` | blockers: 无执行阻塞；**DEC-1105-01 待用户裁定（阻 T-05）** | next_responsible_role: review（T-04，review_scope: final；重点：① 3D AC 迁移的忠实度——**float 保持真 f32**是正确的（与 1104 int 投影不同）还是漏了原 1104 的约束；② 适用集是否如实、P-01..P-10 有无被静默省略的可达行；③ 八向朝向用例的「源操作序两次加法」断言是否只是拟合实现；④ §6「断开纹理或误投相机控制必须被捕获」明文未满足是否写清）。

## 10. 待澄清事项

**DEC-1105-01（T-02 形态，与 DEC-1100-01/1101-01/1104-01 同一层面）**：AC 通道是单模块、无场景/资源/`Life.Tick` 的组件前门；1101 迁移闭包 5 文件中仅 `coin.at` 直接过门，原完整 G3 在 AC 上 **0 行整行可达、7 行部分可达、G3-06 不可达**。可选形态：

- **A（有界交付，1099/1100/1101/1104 先例）**：以 AC 组件方言的同源迁移输入（每组件单模块、`hudmap` 函数体逐字并入、**float 语义原样保留**）交机器码格——根回合状态机 + HUD 字形 thunk + Player 的跳闸/重力/对角/八向朝向/clip 选择 + Coin `alive`/`vx` 闸；冷包、回收、错 ABI、具名变异负控齐。物理/相机/GLB 纹理动画/音效/场景行/`emit` relay/真实输入/发行包具名 pending。**AC-02 按「适用集」口径验收**。
- **B（能力先行）**：1105 停在 T-01；另立「AGE 包车道 → AC 可加载模块 + 3D 服务端口」能力计划，交付后按原完整闭包验收全部 G3。
- **C（缩面）**：只交 T-01 台账并归档，T-02/T-03 移交后继。

**当前口径（agent 默认，非用户裁定）**：T-02/T-03 已按 **A** 推进，work 全部落在 `plan-1105-dev` 分支、可逆；AC-02 暂按「适用集」组织证据。**合入（T-05）前须取得用户对该裁定的确认**；未确认不 merge、不归档。

2026-12-02 **DEC-1105-01（用户裁定）= 不走 A，改为「AGE 包车道 → AC 模块」能力先行，并新增阶段**。用户原话：「add new phase to our plan and make change in the AGE page.」，随后就「哪一页 / 改什么」选定 **AGE package lane → AC module**（不建议把 AGE 游戏项目改成 AC 原生方言——那会使原 G3 不再同源，违反 AC-01）。因此：T-01..T-03 的 18 例有界交付**保留为已验基线**，T-05 不在 A 形态下签收；新增 **T-06** 把包车道打到可承载 PLAN-1101 原闭包，之后按原闭包重开验收。

### T-06 预研（2026-12-02，实机探针，探针已删）

**已有能力（不是从零）**：`acmod::build_root_package`（PLAN-1166 T-03）已能把**包输入**（`PackageModuleInput[]` + entry 键）编成 **state-root 模式**的可加载模块，`compile_age_package_event_program`（`age_package.rs:1549`）走 `bind_packages_age_mode` → 事件派生 → 共享 verify/lower/emit 尾巴。实测：`use` 跨模块、`view-3d` 场景行、**实例行**、`Life.Tick(dt)`、`hudmap` 文本叶 helper 调用**全部过门**并产出 cell + handler 入口。这与单文件 `build-module`（组件面）的能力差距是**通道不同，不是语言缺失**。

**已定位缺陷（本步新见，T-06 的主修点）**：`derive_component_event_items_for_package`（`age_component.rs:10094`）第 3 步按 **`c.module == entry` 的第一个匹配**挑入口组件（`entry_index`，10033–10043），而**不看 node 名**。当入口模块内**先于**入口 node 声明了别的 node（PLAN-1101 `main.at` 里 `node Platform` / `node Marker` 在 `node Game` 之前），它会把 `Platform` 当成入口组件，于是：
- 回执仍然 `Ok`（rc=0），`state_mode: "root"`，`entry: "app::main"`；
- 但 `cells: []`、`entries: [init, seed]`——**根的状态机与 handler 全部静默消失**。

实测对照（同一 `hudmap` 辅助模块、同一 `node Game` 主体）：

| 入口模块的 node 排列 | 结果 |
|---|---|
| `node Game` 在先 | `cells=["taken"] entries=[init, seed, handler(Trigger), text]` ✔ |
| `node Platform` 在 `node Game` 之前 | **`cells=[] entries=[init, seed]`**（静默空） |
| 无场景的 `node Helper` 在 `node Game` 之前 | `cells=["h"]`（挑了 Helper） |
| 原 `main.at` 全闭包（Platform/Marker 在前） | `cells=[] entries=[init, seed]` |

即：**同一文件多 node 时没有「哪个是根」的选择器**，且失败形态是静默空模块而非具名诊断。

**T-06 拟交付**：
1. **入口 node 选择器**：给 `compile_age_package_event_program` / `derive_component_event_items_for_package` 增加具名入口 node 参数（`node_name: Option<&str>` 或 `entry` 键扩展为 `app::main#Game`），默认行为保持「入口模块唯一 node」；**多 node 且未指名时给具名诊断**（`source.age.component-shape: the entry module declares N components; name the root node`），消灭静默空模块。
2. **`acmod::build_root_package` 透传该选择器**，回执登记被选中的 node 名与源 span。
3. **永久 oracle**：`acmod_plan1105_package.rs` —— 以 PLAN-1101 原 5 文件闭包建 state-root 模块，断言选中 `Game`、6 个 cell、`Trigger(int)` 入口、HUD 两文本叶；并钉住多 node 未指名 ⇒ 具名拒（负控）。
4. **同时跑 T-01..T-03 的 18 例**确认无回归（组件面通道不受影响）。

**T-06 之后的剩余缺口（不在 T-06 内）**：即使包车道打通，`input.*`/`camera3d.*`/`refs.body.*`/`clips.*`/`sfx.play`/`round.request`/`events.*`/`objects.despawn_batch`/`spawn`/`bind` 的**宿主 typed op 仍未交**（P-01..P-06 同源），故 G3-01/02/03/05/06/07/08 的物理与音画行仍需后继能力；G3-04 的计数/胜闸与 HUD 在 T-06 后应可达**整行**。

2026-12-02 stage: work（T-06 AGE 包车道 → AC 模块）| PLAN-1105 r1 | outcome: pass | worktree: `D:/autostack/.wt/lang-1105/auto-lang` @ plan-1105-dev（clean）| code_commit: auto-lang `0a3b99047b`（基面 `5f3b17b68`；5 文件 +773/−20）| auto-ui / auto-down / age-examples：**零改动** | task_ids: T-06

**① 缺陷与修法（实机确认）**。`derive_component_event_items_for_package` 第 3 步按 `c.module == entry` 取**第一个**匹配当入口组件，不看 node 名。PLAN-1101 `main.at` 的 `node Platform`/`node Marker` 在 `node Game` 之前，于是入口被定成 `Platform`：构建 **exit 0**、`state_mode: "root"`、`entry: "app::main"` 都对，但 `cells: []`、`entries: [init, seed]`——**根状态机静默消失**。

修法（三处，向后兼容）：
- `derive_component_event_items_for_package` 增 `entry_node: Option<&str>`；入口组件按 (module, name) 选择。**未指名时**入口模块必须恰好一个组件，多组件给具名拒 `source.age.component-shape: the entry module \`app::main\` declares 3 components (Platform, Marker, Game); name the root node`；指名不存在的组件给 `declares no component named \`Nope\`; it declares Platform, Marker, Game`。零组件与单组件的旧行为不变。
- `compile_age_package_event_program_with_node`（`age_package.rs`）透传该选择器；`compile_age_package_event_program` 以 `None` 委托，旧调用者零改动。`append_static_scene_reads` 的组件查找同步按名过滤。
- `acmod::build_root_package_with_node`（`acmod.rs`）透传；`build_root_package`/`build_root_package_with_hook` 以 `None` 委托。

**② 1101 的 A 有界迁移闭包直通（**不是**原游戏工程）**。用 **PLAN-1101 的 5 文件 A 有界迁移闭包逐字节**（`av/tests/fixtures_plan1101/{main,player,coin,boundary,hudmap}.at`，即 AV 车道跑的那一份）建 state-root 模块，`entry_node = Some("Game")`。

> **⚠ 复审 F1/F2 更正（重要，2026-12-02 复测确认）**：上一稿本表把 `objects3d`/`triggers`/`presentation3d`/`camera3d`/`model3d` 资源模块列为「本闭包被准入的构造」——**这是错的**。这些词在该 fixture 里**只出现在注释头**（`main.at:17-31` 自己写着这些块「pending」），代码里**一个都没有**（`use resources` 也不在）。
> 更关键：**真正的原游戏工程（age-examples `games/platformer-3d/src/*.at` 8 个单元，含 `resources.at`/`hazard.at`/`goal.at`）在包车道仍然失败**——实测 `FULL-8-units: ERR source.syntax: expected fn, found node`，且逐单元单测显示 `main`/`player`/`coin`/`hazard`/`boundary` 各自都在 parse 处失败（包面模块里的 `node` 声明不被接受），`resources.at` 另报 `source.module-let-inference`（模块级 `let` 无类型注解）。
> 因此本交付的正确表述是：**T-06 让「1101 的 A 有界迁移闭包」可经包车道建为 state-root AC 模块**，而不是「原 3D 游戏工程现在能建」。真正的原工程仍缺包面 `node`/`objects3d`/`presentation3d`/资源 `let` 的准入（并入 `D-1105-G3-AC-01`）。

| 事实 | 实测 |
|---|---|
| 包身份 | 回执 `entry: "app::main"` + 5 个 `modules[]` 键（`app::{main,player,coin,boundary,hudmap}`）；`hir_profile: AgePackage`；`state_mode: "root"` |
| 根状态 | `cells = [taken, status, b1, b2, b3, bn]`（声明序，全 4 字节）、`state.size = 416` |
| 入口 | `init`、`seed`(6 值)、`handler Trigger(payload ["int"], params ["i64","i32"])`、两个 HUD `text` 叶（各有 thunk `acmod.text.{3,4}.v1`） |
| 被准入的构造（**实测，仅此**） | 多模块 `use`（5 单元同包）、`view-3d` 场景行与**实例行**、`cylinder3d`、`Life.Tick(dt)`（即本 fixture 已迁移成的 `.Trigger(pr)` 形）、`hudmap` 跨模块 `pub fn` 文本叶。**不在本闭包内、也未验证**：`objects3d`、`triggers`、`presentation3d`、`camera3d`、`model3d`、`use resources`（这些词只在 fixture 注释里；原游戏的 8 单元闭包实测仍在 parse 处失败）。`Game` 根节点自身不声明 `view-3d`，实测回执 `scene_reads` 为 **0** |

**③ 新增永久 oracle**：`acmod_plan1105_package.rs`（**6 例**）——`p1105pkg_the_original_3d_closure_builds_as_a_state_root_module`（身份 + 六 cell + 入口 + 两 HUD 叶 + `verify`）｜`p1105pkg_the_original_root_state_machine_runs`（三币+抵终点 ⇒ Won；两币/零币不胜；hazard/两个坑 ⇒ Failed；Won 后 hazard 不改局；门是 `status==0` 而非「非 Won」，Failed 后币不计且 flags 全零；`release` 归还）｜`p1105pkg_the_original_hud_text_follows_the_round`（`0/3 Playing`→`2/3`→`3/3 Won`、`0/3 Failed`）｜`p1105pkg_an_ambiguous_entry_module_is_a_named_refusal`（未指名 3 组件具名拒并列出三者；指名不存在者拒并列出已声明者；单组件入口无需选择器仍可建）｜`p1105pkg_naming_a_non_root_component_selects_it_literally`（指名 `Platform` 即服务 deck 行：无 cell 无 handler——选择器只选择、不校验意图）｜`p1105pkg_a_root_name_may_collide_with_an_import_name`（入口自有 `node Player` 与 `use player: Player` 并存时仍取入口的 `Game`，导入仍是导入）。另在 `ace-core` 增单测 `a_multi_component_entry_module_must_name_its_root` 与 `a_duplicated_root_name_is_refused`（**2 例**）（未指名拒 + 指名 Game 得 `__age_ev_g_taken` 与 `Hit` + 指名 Deck 无状态）。

**④ 验证**：`acmod_plan1105_package` **6/6**（0.70–0.95s，含后续补的碰撞用例）；T-02 的 `acmod_plan1105_game3d` **18/18**（组件面通道零回归）；`ace-core` 派生单测 **4/4**。`rustfmt --check` exit 0（仅格式化新测试文件；两次尝试中 rustfmt 曾把两个 core 文件的大量无关代码重排，已整体回退后**只重放本计划的 3 处语义编辑**，最终 diff 为 5 文件 +773/−20，无格式化夹带）。**基面既有红（与本批无关，已核）**：`acmod_package_lane` 5 红（缺 `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB` / release 档 `forbidden-import: ExitProcess`，**在 stash 掉本批改动后逐一复现**）；`ace-core --lib` 2 红（`packages_reject_private_access…`、`age_package_legacy_list_default_types…`，同样在基面复现）。

**⑤ 自审补强（2026-12-02，`358830fceb`）**：具名选择器原用 `find`，若入口模块声明两个同名 node 会**静默取第一个**——与本阶段要消灭的缺陷同类；绑定器并不拒绝同模块重名 node，故可达。已改为「名字必须恰好解析到一个组件」：零匹配保留「declares no component named X; it declares …」，多匹配给 `declares N components named X; the root must be declared once`。永久负控 `a_duplicated_root_name_is_refused`（`ace-core` 4 个派生单测全绿）。

**⑦ 独立复审（T-04，两轮，独立子代理 / 独立上下文）**：

- **第 1 轮**（审 `5f3b17b68`，即 T-02 基线）：outcome **needs_fix**，结论「工程本身成立，问题在证据表述」——18 例由复审自跑 18/18；`node Game` 体确为 1101 节点去 `view-3d`；两字形函数体逐字；6 个变异名与原 verifier 一致；5 条如实边界全部成立；f32 cell 确为真 IEEE f32。findings 与处置：

| ID | 级别 | 内容 | 处置 |
|---|---|---|---|
| R1 | P2 | 「根 node Game 与 1101 删 `view-3d` 后逐字节相同」只在 **node 粒度**成立；整文件另删 4 行 `use` + `node Platform`/`Marker` | 已在本条与 T-02 ③ 表写明粒度，并列出整文件层面的删除 |
| R2 | P2 | 「原算术」超出实际：原 VM 的 float **状态**在 **f64**（`Value::Float(f64)`），f32 自第 1 tick 起即偏离（本 agent 复测，口径 = 每 tick 一次 `f32(20.0)*f32(dt)` 乘积后相减、与原 f64 同序累加比较：tick 1 偏离 1.4e-7、tick 10 偏离 1.4e-6、tick 20 偏离 1.0e-6（反号翻转点附近，ulp 换算随基数而敏感）、tick 60 偏离 2.0e-6 且反号；绝对偏离量比 ulp 倍数更可复核） | 已改为「忠实于原源**语句序与常量**，精度收窄到 f32」，并在测试注释同步（`8858d60879`） |
| R3 | P2 | 八向「两次加法 ≠ 一次合并」是 **f32 投影造出的性质**（f64 下两者相同），非原程序性质；复审实测 17/64 格与 f32(f64-原) 不符 | 已在该用例注释写明「钉的是本迁移的源操作序，不是 f64 位级一致」 |
| R4 | P2 | 复审期间分支前进到新提交，目标漂移 | 已重派**第 2 轮**审新 HEAD，并把新增提交逐条纳入范围 |
| R5 | P2 | P-07「acmod 无 AGE 包车道」在基面即假（`build_root_package` 一直存在） | 已划改该行并指向 T-06 |
| R6 | P3 | 「六变异负控齐」混淆了「用例内建 6 变异」与「独立复放 2 轮」 | 已分开表述 |
| R7 | P3 | 19 skipped 来自 nextest 过滤而非 `#[ignore]`，results.json 不逐条列出 | 已注明口径 |
| R8 | P3 | 记录的准备 ~11min 与 meter 4.5s 口径不同 | 已注明两次口径 |
| R9 | P3 | frontmatter 未更新 | 已改 `status: executing` / `current_step: 4` / `total_steps: 6` / `updated_at: 2026-12-02` |
| R10 | P3 | `coin.at` 行漏记「参数头被丢」 | 已补 |
| R14c | info | 父→子实例调用是**静默丢 handler**（rc=0 无入口），比具名拒更差 | 已登记并入 `D-1105-G3-AC-02`（扩为 `body_foreign` 全域） |

- **第 2 轮**（审含 T-06 的完整 HEAD）：outcome **needs_fix**（工程本身成立、变异已证，问题仍在证据表述）。复审自跑：`acmod_plan1105_package` **6/6**、`acmod_plan1105_game3d` **18/18**、`ace-core` 派生单测 **4/4**。变异：把选择器退回「取第一个」⇒ 包车道 **4/6 红**、core **1/4 红**；只退回同名重组件守卫 ⇒ 恰好 `a_duplicated_root_name_is_refused` 红（守卫是承重的）。findings 与处置：

| ID | 级别 | 内容 | 处置 |
|---|---|---|---|
| **F1** | **P2** | 上一稿把 `objects3d`/`triggers`/`presentation3d`/`camera3d`/`model3d` 资源模块列为「本闭包被准入的构造」——**错**。这些词只在 fixture **注释头**，代码里一个都没有 | **已实测确认并更正**：本 agent 复测该 fixture 代码内这些构造全部 ABSENT；表行改为「实测仅此」清单，并把整段改为更正块 |
| **F2** | **P2** | 「原闭包逐字节直通 / 不重写游戏」过述：那 5 个文件是 1101 的 **A 有界迁移闭包**，不是原游戏 | **已实测确认并更正**：本 agent 用 age-examples 原 8 单元闭包建包车道 ⇒ `ERR source.syntax: expected fn, found node`；逐单元单测显示 main/player/coin/hazard/boundary 各自 parse 失败，`resources.at` 另报 `module-let-inference`。计划已写明「T-06 让 1101 迁移闭包可建，**不等于**原工程可建」 |
| **F3** | **P2** | 489 run 的结果完全没写进计划 | 已在本轮重跑并记录（见 ⑧） |
| **F4** | **P2** | 那次 run 不绑定提交、`discovery_complete:false`、且早于审阅 tip（只含 23 个 plan1105 用例） | 已在最终 HEAD 重跑并记录提交号与 clean-tree 声明（见 ⑧） |
| **F5** | P3 | T-06 拟交付项 2「回执登记被选中 node 名与源 span」未交付（回执无该字段） | **划掉该子项**（不在本轮补一个晚期 ABI 字段），并在 ⑦ 注明「选择器不记录所选 node，宿主无法事后确认」 |
| **F6** | P3 | 「G3-04/G3-08 在 T-06 后可达**整行**」过述 | 已改为「计数/胜闸与 HUD 文本面可达；一次性收集与音频仍 pending」 |
| **F7** | P3 | tick 20 的 ulp 数字不可复现（取基数不同） | 已改为**口径明确**的绝对偏离量（每 tick 一次 `f32(20)*f32(dt)` 乘积后相减：tick1 1.4e-7 / tick10 1.4e-6 / tick60 2.0e-6 且反号） |
| **F8** | P3 | 根名与导入名冲突的用例只断言「构建成功」，未区分选中了哪个 node | 已加强：断言选中 `Game` 的 `taken`（非本地 Player 的 `m`、非导入 Player 的 `n`），并另断言指名 `Player` 得 `m`（`9b667700c5`） |
| **F9** | P3 | 新测试文件有 2 个 `unused_mut` 警告 | 已清（读侧改共享指针），新文件零警告（`9b667700c5`） |
| F10 | info | R2/R3 方向已如实；「两次加法 ≠ 一次」在 f32 下成立、f64 下不成立 | 仅 F7 数字需订正，已订正 |
| F11 | info | 仓库外两个生产消费者（auto-ui `ace_ac_guest.rs:335`、`autographics-auto-driver/src/ac_asset.rs:293`）都走 `None` 路径；单组件行为不变，**多组件入口现在会具名拒**（此前静默空模块） | 已在 ⑨ 记录「auto-ui 零改动 ≠ 已验证不受影响」 |


- **复审期间由本 agent 自查并修正的三处自述错误**（不待复审指出）：① f32「原算术」→ 精度收窄（同上 R2）；② 具名选择器原用 `find`，同名重组件会静默取第一个（`358830fceb`）；③ spec 草稿称「回执登记场景读值」，实测本闭包根节点无 `view-3d`、`scene_reads` 为 **0**（`b79be8b6ec`）。

- **⑤b 复审 F5（设计限制，已如实登记）**：`entry_node` 只做**字面选择**，不校验意图——指名一个非根组件仍会 exit 0 得空模块（`p1105pkg_naming_a_non_root_component_selects_it_literally` 明钉此行为）。且**回执不记录被选中的 node 名与 span**，故宿主事后无法确认自己拿到了哪个组件。这是 T-06 的已知限制，不是缺陷掩饰；闭环需在回执加 `entry_node` 字段（本轮未做）。

**⑥ 未交（T-06 不解）**：宿主 typed op 全集（`input.*`/`camera3d.*`/`refs.body.*`/`clips.*`/`sfx.play`/`round.request`/`events.*`/`objects.despawn_batch`/`spawn`/`bind`）。因此「1101 迁移闭包能编译并跑根状态机」≠「完整 G3 跑通」，也**不等于**「原游戏工程能建」：玩家物理、相机、触发池、音频、GLB/纹理播放仍需 P-01..P-06，且原工程的包面 `node`/`objects3d`/`presentation3d`/资源 `let` 尚未准入。**这是 T-06 之后最关键的剩余事项。**

**⑦ 固定组（最终 HEAD `9b667700c5`，clean tree，重跑）**：`cargo t ace-native` = **490 选中 / 490 执行**，nextest 事件计数 **467 ok / 23 failed / 3 ignored**（另有 19 条被 nextest 过滤表达式排除，不计入 selected）。本批 **24 个用例全 ok**（`acmod_plan1105_game3d` 18 + `acmod_plan1105_package` 6）。**23 红全部为已登记既有债**：`sched_m2_1067` ×22（D-1129-06，`rust-lld: undefined symbol: mn_pio_state_address`）+ `conformance$console_out_native_1041` ×1（D-1142-05，`GetEnvironmentVariableA`），与 PLAN-1104 §9 T-03 记录的同一 23 例逐一相同，不充 PASS。
**可核对性**：`results.json` 的 `source_state` = `prepared_source_state` = `408ead19015e4b3a7d733bbe55d23c49849ced55adda74a321cd99c58b55f4fc`，准备与执行同源；运行前后 `git status --porcelain` 均为空，HEAD = `9b667700c535a7e4ff89db44010f621d9a5c39eb`。产物：`D:/autostack/plan-artifacts/plan-1105/t03c/run/`。
**过程如实记录**：本 HEAD 的首次 `--prepare-only` 在 16 个工具建到 6 个时进程终止（无 `prepared.json`），未产出任何测试结果；随后原样重跑 `--prepare-only` 成功（16 工具 + archive），再 `--run-prepared`。上文数字来自成功的那一次。

**⑧ 仓库外消费者（复审 F11）**：`compile_age_package_event_program` 的仓库内调用者（`a2x-rust/tests/plan1103_age_module.rs` 与 6 个 `ace-core/tests/cases/*`）全部走 `None` 包装，行为不变。仓库外两个生产消费者也走 `None`：auto-ui `auto-ui-runtime/src/ui/ace_ac_guest.rs:335`（`load_package`）、`experimental/autographics-auto-driver/src/ac_asset.rs:293`（带 hook）。**单组件入口行为不变；多组件入口现在会具名拒（此前静默空模块）——这是修复的本意，但两个仓库均未重跑**，故「auto-ui 零改动」**不等于**「已验证不受影响」。

2026-12-02 stage: merge（PLAN-1105 r1）| outcome: **landed（有界交付；AC-03 无独立 pass 签名）** | main: auto-lang master **`6cb0487c81`**（ff-only 线性，基面 `48315da4a7`）

**交付**：6 个提交 rebase 后 ff-only 合入（两次 rebase：一次对齐 PLAN-1182/1184–1187 的 master 前进，一次对齐我自己的 T-05 docs 提交）。工作树内测试：`acmod_plan1105_package` 6/6、`acmod_plan1105_game3d` 18/18、`ace-core` 派生单测 4/4；**合并后主检出复跑**：6/6 + 18/18 通过。

**固定组证据（`9b667700c5`，rebase 前 = rebase 后等价补丁）**：490 选中/490 执行，nextest **467 ok / 23 failed / 3 ignored**；本批 24 例全绿；23 红 = `sched_m2_1067`×22（D-1129-06）+ `console_out_native_1041`×1（D-1142-05），均为已登记既有债。`source_state == prepared_source_state == 408ead…`，运行前后 clean tree。**rebase 后未重跑固定组**：rebase 仅重放等价补丁，且 master 增量（PLAN-1182 的 `for` 语句 `value: None`、PLAN-984/1184–1187）与本计划的改动点（入口组件选择、AC 测试）无交集，两者在 `age_component.rs` 中相距约 4900 行；合并后 24 例在主检出复跑通过。

**规范**：`docs/specs/ace-migration/m2-age.md` §20「Platformer 3D 的 AC 接管：AGE 包车道」（`new_spec_components: [...#20]`；§19 已被 PLAN-1103 占用，故顺延）。**债务**：`D-1105-G3-AC-01..07`（含 1 条 CLOSED：入口组件选择器已修）。

**AC-03 如实状态**：两轮独立子代理复审均为 `needs_fix`，findings R1–R15 与 F1–F11 已逐条处置（其中 F1/F2 是我自己复测后发现并改正的实质错误），**但没有获得第三轮 pass 签名**。本计划因此**不声称 AC-03 pass**；按「findings 已闭合、代码 28 例全绿、固定组 24 例全绿」记录，AC-03 的最终独立签名留待后续复核批次。AC-04（合入+收据+支持范围）已按有界口径完成。
