---
plan_id: PLAN-1100
status: archived
feature_name: Platformer 2D 完整项目 AV 接管
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-29
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1075, PLAN-980, PLAN-981, PLAN-978, ag-examples/PLAN-024, ag-examples/PLAN-025]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-age.md#13]
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1100] Platformer 2D 完整项目 AV 接管

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

同源运行完整 platformer-2d，交 G2 的 AV 行为、编辑和冷包证据及适用 IF-AGE-GFX-AV/<cap>。

## 2. 架构方案

从 age-examples/games/platformer-2d/ 固定原项目、关卡、资源锁、许可及独立 verifier。消费公共 AV 会话和 2D 服务，生产源、渲染和输入走原路径。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1100/auto-lang、分支 plan-1100-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1100/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](981-ace-m2-age.md) §5–8、[AGE 当前规范](../../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。981 B-CONTENT 的 G2 行和 B-SESSION/LANGUAGE/PROOF/FUSION 的适用 AV 格。保 G2-01..09、V-B-CONTENT、V-B-SESSION、V-AGE-WAVE/TRANSFER 的 2D 行。

**实施入口**。确认1075 基础 AV、各项实际 2D 资源/服务和 978 SDK，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。排在小 demo 和混合样例之后。同源 G2 AV 供 1104、1076 和最终认证。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

复用 age-examples/games/platformer-2d/tools/verify_game2d.py 和原 G2 行为检查。验输入、碰撞、胜败重开、音画、保存/SaveAs/搬迁、坏编辑保旧、关闭回收及仓外 AV 冷包。缺资源、漏原玩法行或用首帧替代运行使验收失败。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-source ace-av，图形验收走上述原入口。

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
  [✅ 已完成 2026-11-29] 身份台账 + 生产链 + 受检前门逐构造普查 + G2-01..09 逐行映射（9 行中 3 行完全不可达（G2-01/05/07）、6 行部分可达），缺口逐项具名到生产方，见 §9（T-01 收据）。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
  [✅ 已完成 2026-11-29（DEC-1100-01 = A 有界；复审 R1-01 修复后复核通过）] AGE 标准方言迁移闭包（8 模块）+ provider 修复（`mesh2d.circle` lowering）+ 语言侧 AV 永久 oracle 11 例；driver 冻结 SDK 身份开不了该闭包（具名缺口），auto-ui 零改动，见 §9（T-02 收据）。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
  [✅ 已完成 2026-11-29（有界；复审 R1 修复后复核通过）] 可达格行为 + 三组具名变异负控 + 两类如实负控（原方言拒、relay 无宿主拒）+ 修复前红实录；固定组 `ace-lowering`/`ace-av` 并集待 review/merge 冻结跑，见 §9（T-03 收据）。
- [x] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
  [✅ 已完成 2026-11-29] 独立子代理两轮：R1 `needs_fix`（R1-01 P2 + 4 P3）→ 修复 `6362f7f80` → 定向复核 `pass`；冻结组并集已跑（见 §9 T-04 收据）。
- [x] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。
  [✅ 已完成 2026-11-29] auto-lang master `8e8d00e12`（ff-only）+ m2-age.md §13 + 债务 `D-1100-G2-AV-01..03` + 归档 + 三树清理 + plan-artifacts 全删，见 §9（merge 收据）。

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: drafting→executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1100/{auto-lang,auto-down,auto-ui}`（lang/ui 各 `plan-1100-dev`，down detached）| commit: 基面 lang `2dc88273d` / ui `9546befe` / down `456c86a` / age-examples 只读 `ea0fc59` | next: work。授权链：用户「完成计划1100」= /auto-plan-goal 全链授权（work→review→merge）。

2026-11-29 stage: work（T-01 冻结输入与验收行）| PLAN-1100 r1 | outcome: pass（AC-01 映射成立；缺口逐项具名到生产方与所需交付）| worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（普查探针已删，tree clean；ui/down 零改动）| code_commit: 无（本步零代码改动）

**① 原工程身份（age-examples 主检出 `ea0fc59`，只读消费，`games/platformer-2d`/`engine-locks`/`previews/platformer-2d` 无未提交改动）**：`src/main.at` `01b1ce4d34e6cf68…`、`hero.at` `8eb8fa0acc78b118…`、`shard.at` `c50bd09a841cf7e2…`、`crawler.at` `e2b89d0c3d02f13b…`、`gate.at` `8e53c816847ed75e…`、`brink.at` `676f86ba5aa73f7c…`、`resources.at` `16c557a630ed6661…`、`textkit.at` `b570f507fe1748b7…`。资产：`hero-atlas.png` `23ae4032f5ddaabb…`、`jbl-sfx.wav` `b0b740dc49e51abe…`、`LilitaOne-Regular.ttf` `4444c23631884f41…`、`LICENSE-LilitaOne.txt` `31d45880a38de46b…`、`LICENSE-sfx.txt` `71c8afaa887b0e28…`、`manifest.json` `ef95699e30d227f1…`、`level.json` `8ddba6b8ab849544…`。入口与预期：`tools/verify_game2d.py` `ad4d74ed9099d99b…`、`checks/platformer_runtime.rs` `105feff9bcf12d34…`、`previews/platformer-2d/acceptance.json` `59066d2299e3c2f9…`、规范 `docs/specs/games/platformer-2d.md`。

**② 引擎/SDK 身份（`engine-locks/auto-ui-032.json` `e298fbe846abc50b…`）**：engine auto-ui `4ebc51cefa2b0e97e24997407bc6a19b45caf630`（SDK 681 文件/17 本地包 @ `7b987ca8b12f2eec…`；auto-lang `30b396d720f5b3e1…`）；generator `node2d-lower` `--profile components-2d-runtime` sha `495d8f8e8f97e3f6…`；runner `autographics-authoring` sha `b237fb8471a0f7a3…`；API `autographics.components2d/1`。原收据：再生字节一致、静态负控、骨架 pin、6 变异探针（gravity30/speed6/winatfirst/misscoin/wrongframe/resound）全部分歧、oracle 电池（rows 14、cues 4、atlas 128×32）。oracle 7 例：`scene_identity_rows_and_level_contract` / `vm_win_route_budget_and_enter` / `vm_fail_routes_and_won_freeze` / `host_pcm_route_bit_exact` / `host_frames_hud_foe_camera_pixels_and_fresh_run` / `host_damaged_consumption_recovery` / `mutation_probe`。

**③ 生产链（实测口径）**：作者源（PLAN-032 `components2d` 方言）→ `node2d-lower --profile components-2d-runtime` → `generated/platformer/world.at` `7ddd3891e656f563…`（358 行**普通标量程序**：模块级 `var` SoA 数组 + `fn` + 宿主 native `ag_actions_snapshot`/`ag_object_despawn_batch`/`sfx_play`/`cmp_*`）+ `scene.agscene` `015801548e0942a5…` + `identity.json` `749e758cf2016024…` → driver `Session::new`。driver `experimental/autographics-auto-driver/src/lib.rs:61-147`：仅**行首 `node <Ident>`** 的源进 `AgeSession::open`（AV 会话）；普通标量源走 `create_vm_from_source`（AutoVM）+ components2d 真实宿主（GPU/PCM/HUD/spatial）。即：**游戏今天由旧 VM 执行 world.at，AV 会话入口不接收该程序**；driver 内无标量 ACE 会话。typed AGE GFX 宿主端口（UI058/981 `age_gfx.rs`）现有 op 仅 `render2d.spawn`、`age.input.space.v1`、`age.query2d.sweep.v1`、`age.query2d.segment.v1`、`age.tick.dt.v1`。

**④ 受检前门普查（`compile_age_package_with_scenario(…, "app::main", Reject, PACKAGES_CAPABILITY)`，lang worktree `2dc88273d`，ace-av dev 增量构建）**：原 8 模块闭包**整拒** `source.syntax: expected fn, found node` @950（首错在 `model { var state = 0 }`）。逐构造：

| 构造 | 结果 |
|---|---|
| `use resources: a, b, …` 多符号；同模块两次 `use`；纯 `let` 资源模块；`mesh2d.quad`/`material2d.color`；行内 `mesh: resources.x` | 通过 |
| `node Hero(bx: float, by: float, tint: Material2D)` 冒号参数 + 实例属性 `Shard shardA { cx: 4.0 }` + 静态行 | 通过 |
| `msg { Got(int) }` / 逗号多载荷变体 | 通过 |
| `on { .Got(ph) -> { … } }` 块形（含点前缀赋值、嵌套 `if`） | 通过 |
| `sfx.play(…)` / `emit .Perished(ph)` / `obj.despawn(.handle)` 作为 handler 末语句 | **编译通过**（AV 运行效果未建立：观察面无音画/对象出口，是否静默丢弃待 T-02 核） |
| `shape2d` 静态 `kind/position/size` | 通过 |
| `model { var x = 0 }` | 拒（需 `x int = 0`） |
| `components2d { audio / cue / hud slot / trigger / patrol / atlas }` | 全部拒（语法） |
| `character2d` / `solid2d` / `camera2d` | 拒 `source.age.scene-element` |
| `shape2d` 的 `visible: .live`；`position: (.cx, .cy)`（参数/状态动态绑定） | 拒 `source.age.scene-value` |
| `on Life.Tick(dt) -> { vy = vy - 20.0 * dt }`（带载荷 Tick、float 字段） | 拒（语法） |
| `input.snapshot()` / `refs.form.move_and_slide((dx, …))` / `refs.form.grounded(q)` | 拒（语法） |
| handler 内 `let p = helper(1, vy, 0)`；node 参数在 handler 内读写 | 拒（语法） |
| 指令形 `on Got(ph) { … }` 带载荷形参 | 拒 `source.age.component-event`（参数个数须与载荷一致） |

**⑤ 原分母 G2-01..09 → AV 格映射（AC-01）**：

| 原义务 | 正式输入 | AV 实现入口 | 原独立预期 | 判定 |
|---|---|---|---|---|
| G2-01 真实输入→位移、释放停止 | `input.snapshot()` + `refs.form.move_and_slide` | 无 | `vm_win_route_budget_and_enter`（walk tick 31/32 池） | **不可达**：输入快照与位移服务均被拒 |
| G2-02 接地单跳、空中拒二跳 | `snap_jump` + `.vy = 8.0` + `move_and_slide` | 位理解码 helper 可编译；跳转需位移服务 | 同上 | **部分**：helper/姿态纯逻辑可达，物理不可达 |
| G2-03 地墙顶阻挡与坑败 | `solid2d`×7 + 碰撞 + `trigger brink_plummet` + Brink `emit` | `emit` 链可编译；固体/碰撞/触发无 | `vm_fail_routes_and_won_freeze` | **部分**： relay 链可达，几何不可达 |
| G2-04 三币各首次 +1 且真销毁 | `trigger shard_*` + `obj.despawn(.handle)` + `emit .Got(1)` | 描述/状态面可达（`present` guard、计数） | 收集 tick 恰 32 | **部分**：状态轨迹可达；触发与真销毁不可达 |
| G2-05 敌人连续巡逻折返、接触失败 | `components2d patrol` + `trigger foe_wound` | 无（patrol 块被拒） | `host_frames_hud_foe_camera_pixels_and_fresh_run` | **不可达** |
| G2-06 集齐到目标胜/未齐不胜/fresh Enter | `.Reached(ph)` 嵌套 if + 根 `state` | `on { .Reached(ph) -> {…} }` 块形 | Won 冻结、Enter 请求 | **部分**：胜负状态机可达；Enter 新 Run（`ag_round_request`）不可达 |
| G2-07 相机跟随夹界 | `camera2d cam` | 无 | 同上像素例 | **不可达** |
| G2-08 帧与朝向对应真实状态 | `atlas` 块 + `pose`/`facing` 字段 + `pose_for` | 字段与 helper 可编译；图集/帧收口无 | `wrongframe` 变异 | **部分** |
| G2-09 每事件恰一次声音 + n/3 终局 HUD | `sfx.play` + `audio`/`cue`/`hud` 块 + `hud_*_glyphs` | glyph helper 可编译；声音/HUD 无 | `host_pcm_route_bit_exact`、`resound` 变异 | **部分** |
| 败线音、终局 cue；音画同池预算 | `cue` 块 + `sfx_play` | 无 | PCM 逐位 | **不可达** |

**结论**：9 行中 **3 行完全不可达**（G2-01/05/07；另有音画预算行不可达）、**6 行部分可达**（G2-02/03/04/06/08/09 的状态机/纯 helper 面）。§6 明文「漏原玩法行…使验收失败」——受检前门现形状**不能**同源承载完整 G2。

**⑥ 缺失依赖 → 生产方与所需交付**：
- **场景元素与动态绑定**（`character2d`/`solid2d`/`camera2d`、`visible: .x`、`position: (.cx, .cy)`）：AGE 受检前门（ace-core `age_component.rs`/`age_package.rs`）与 AV 描述面；owner = 图形能力线（AutoUI 099–102 MAP/ASSET/PBR/CLIP 及后续场景扩展，`D-1075-GALLERY-AV-01` 同源）。
- **`components2d` 块**（audio/cue/hud/trigger/patrol/atlas）：前门无任何规则（`grep` 零命中）；无 owner。
- **2D 服务调用**（`input.snapshot`、`refs.<row>.move_and_slide/grounded`、带载荷 `Life.Tick(dt)`、`sfx.play` 的运行效果、`obj.despawn` 的对象效果）：需要 AV 宿主端口新增 typed op（物理/输入快照/对象销毁/音频），现仅 5 个 op；owner = UI058/981 宿主端口线的后继。
- **标量 AV 会话**（world.at 级接管）：driver `Session` 无 ACE 标量路径；world 的 `ag_*`/`sfx_play` native 在 ACE 需 `extern` + foreign provider（PLAN-1093 DLL 面）；无 owner。
- **SDK 基座**：driver `.sdk-source` 681 基座早于现代 overlay（`D-1099-MIXED-AV-04` 同源）。

**本会话测试时间表（T-01）**：ace-av conformance 冷建 93.3s（含 90 条预存警告，非本批）；原闭包探针运行 0.12s；逐构造普查第一轮 44 构造 0.09s、第二轮 15 构造 0.09s、服务调用观察 3 构造 0.07s（探针均为临时件，已删）。未运行原图形/GPU/窗口用例。占用检查：机器上有 2 个外部 rustc 进程在途，本步仅做定向探针构建，未启动统一组。

**next**：work（T-02 形态取决于 §10 DEC-1100-01）。

## 10. 待澄清事项

T-01 已核实原用例位置、实际依赖接口与生产入口（§9 T-01 收据①–④）。

**DEC-1100-01（用户裁定，T-02 形态）**：原 platformer-2d 是 PLAN-032 `components2d` 方言，受检前门无 `components2d` 块、无 `character2d`/`solid2d`/`camera2d`、无物理/输入/音频/对象服务（§9 ④）；原源不能开为 AV 会话，G2-01..09 中 3 行完全不可达、6 行部分可达。§6 明文「漏原玩法行…使验收失败」，所以 1099 式有界迁移输入**不能**自行套用——任何可选形态都触及验收或范围，须用户裁定：

- **A（有界交付，1099 先例）**：以 AGE 标准方言的同源迁移输入开 AV 会话，只交可达格（根胜负状态机、Shard `present` guard + 计数、relay 链、纯 helper 的位解/姿态/HUD 字形真值、静态场景行、热更新/坏编辑保旧）；物理/巡逻/相机/音画/触发/Enter 具名 pending。**这改变 AC-02 的「漏原玩法行使验收失败」口径**。
- **B（能力先行）**：1100 停在 T-01；另立 AGE 前门 + AV 宿主端口能力计划（`components2d` 块、场景元素与动态绑定、物理/输入/对象/音频 typed op、带载荷 Tick），交付后 1100 按原源验收全部 G2-01..09。
- **C（world 级接管）**：1100 扩面为 driver 新增标量 ACE 会话（world.at 经 ACE 编译、AV 执行、`ag_*`/`sfx_play` 走 foreign provider），驱动原 components2d 宿主；全部 G2 行与原 oracle 保留，但属新增执行链（非 AGE 受检前门），工作量大且与 1076 的 A2R 链有重叠。
- **D（缩面）**：1100 只交 T-01 身份/分母映射与缺口台账并归档，T-02/T-03 移交后继计划。

无裁定前 T-02 不落实现（不写迁移输入、不动前门）。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: waiting | worktree: `D:/autostack/.wt/lang-1100/*`（三树 clean）| commit: 无 | next: user（DEC-1100-01）

**DEC-1100-01（用户裁定 2026-11-29，T-02 形态）= A 有界交付**：以 AGE 标准方言的同源迁移输入开 AV 会话，只交可达格；物理/巡逻/相机/音画/触发/Enter 具名 pending 并登记债务。AC-02 按「适用集」口径验收（§6「漏原玩法行…使验收失败」对受检前门不可达的行不再适用——可达行仍不得省略，不可达行须逐项具名）；§6 SD-01 规范增量须如实登记该支持范围。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: pass（裁定已有：A）| worktree: `D:/autostack/.wt/lang-1100/*` | commit: 无 | next: work（T-02）

2026-11-29 stage: work（T-02 接通正式入口）| PLAN-1100 r1 | outcome: pass（有界：DEC-1100-01 = A）| worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（clean）| code_commit: auto-lang `ca686d533`（基面 `2dc88273d`；+1061/−3，11 文件）| auto-ui / auto-down / age-examples: **零改动**（ui worktree clean）| task_ids: T-02

**① 迁移输入（`experimental/ace/crates/av/tests/fixtures_plan1100/`，AGE 标准方言，逐行映射自 age-examples `ea0fc59` `games/platformer-2d/src/`）**：`main.at` `3808716cfd0c0988…`、`hero.at` `53e8f4e89d718347…`、`shard.at` `24250df6c76d019d…`、`crawler.at` `ccfff5d4c377f85c…`、`gate.at` `5546f6f370c1feda…`、`brink.at` `08929df96f5c20b1…`、`resources.at` `6393b7ec100bc5d0…`（正文逐字等于原源 `16c557a630ed6661…`，仅头部追加注释；实测字节对账 True）、`textkit.at` `725bbf51a9cebf4e…`（仅两个 `fn` → `pub fn`，函数体逐字保留）。

| 迁移面 | 原源 | 迁移输入 | 原因（前门实测） |
|---|---|---|---|
| model | `var state = 0` | `state int = 0` | 类型化 model |
| msg | `Got(int)` 多行 | 逗号分隔 | 同义 |
| `components2d { audio/cue/hud/trigger/patrol/atlas }` | 整块 | 不迁 | 语法拒（pending） |
| `sfx.play(...)` | handler 内 | 不迁 | 音频服务在前门外；迁入会得到不可验证的绿 |
| HUD 槽（`text_fn`/`text_field`） | `components2d.hud` | `view` 绑定文本叶 `text hud_coins_glyphs(coins) {}` / `text hud_phase_glyphs(state) {}` | 观察面承载 |
| 实例行 `geo:`/`tint:`（Mesh2D/Material2D 值形） | 7 实例 | 去掉 | `source.age.scene-value`（值形不可定型）；坐标属性保留 |
| `solid2d`×7 | mesh/material | `shape2d quad`（尺寸取 resources 声明值） | `source.age.scene-element` |
| `camera2d cam` | 相机 | 不迁 | `source.age.scene-element` |
| `character2d form` | 角色 | `shape2d quad`（出生点 (2,1)、半宽 (.4,.5)） | 同上 |
| `shape2d { position: (.cx, .cy), visible: .present }` | 参数化/动态 | 静态行（声明值） | `source.age.scene-value` |
| `on { Life.Tick(dt) -> {…} }` | 带载荷 Tick | 指令形 `on Life.Tick {…}` | 带载荷 Tick 语法拒 |
| `let snap = input.snapshot()` | 输入服务 | 模型字段 `snap int = 0`（用例以字段初值替代输入字） | 输入服务语法拒 |
| `vy = vy - 20.0*dt`、`move_and_slide`、`grounded(q)` | dt/物理 | 不迁 | 服务/dt 在前门外 |
| `position: (bx, by)`（非点前缀的参数引用） | Hero 行 | 仍用静态行 | 前门**接受**，但 AV 观察面只给 `Parametric` 标记、无数值——静态行才有可核的冻结值 |
| `on { .Msg(ph) -> {…} }` 块形 + `emit` + 嵌套 `if` | — | 逐字保留 | 前门支持（当前 master） |
| 各组件追加 `view` 观察叶 | — | `text "0" (text: .pose)` 等 | AV 包观察面对「有 model 字段无文本叶」具名拒（cannot surface its state） |
| 跨模块导入 helper | `fn` | `pub fn`（textkit） | `source.module-private` |

**② provider 修复（必要的共享改动，归实际 provider = ace-lowering）**：原资源模块的 `shard_mesh = mesh2d.circle(0.5)` 在 AV 车道被 `age-port.arity` 恒拒（源级 op 声明 1 个直径，`Mesh2D` 端口 record 是 `(w, h)`；lowering 要求实参与端口字段 1:1）——**修复前实录**：整闭包在 observe 处拒 `lower d_p3_appm4_main___age_p_hidden_0_0: age-port.arity: port constructor age.mesh2d.circle.v1 takes 2 field(s); the call carries 1`。现有 AV 用例从未经 AV 车道构造过 circle（`plan981_age_resources`/`resource_identity` 只核静态身份）。修复：`experimental/ace/crates/lowering/src/hir_adapter.rs` 资源构造器分支——circle 的包围盒在两字段上都取直径（`operands = [d, d]`，arity 期望 1）；形状身份仍由描述面 `op` 承担（981 轮 46「port alone cannot tell the two apart」）。**永久回归**：描述面由 `p1100_closure_exports_and_declaration_facts` 断言 17 个资源在册、`shard_mesh.op == age.mesh2d.circle.v1`/arity 1/args [0.5]；lowering 的**运行**回归由 9 个走观察面的用例承担（修复前它们全部在 observe 处被 `age-port.arity` 拒，9/11）。**受影响既有用例**：ace-core `plan981_` 253/253、av `plan981_gfx*` 19/19、av `plan981_age_package_av` 71/71 全绿。

**③ 语言侧 AV 永久 oracle**：`experimental/ace/crates/av/tests/cases/plan1100_platformer2d_av.rs`（conformance 注册）**11/11 PASS**：
`p1100_closure_exports_and_declaration_facts`（六 Node 定义、Game 双出口 View2d+View、14 场景行声明序、字段/消息面、Hero Life.Tick、17 资源事实）｜`p1100_scene_rows_observe_frozen_level_values`（地面三段 [0,8]/[10,18]/[20,30]×y[-1,0]、ledge/rimL/cap 尺寸、实例属性 cx/cy/bx/gx/zy、Shard 圆 diameter 0.5）｜`p1100_root_round_win_requires_all_shards`（G2-06：三币+抵门 ⇒ (1,3)；两币/零币抵门不获胜）｜`p1100_root_round_fail_and_endstate_freeze`（G2-06：Perished ⇒ (2,0)；Won 后 Perished 不改局 (1,4)；Failed 后集齐抵门 (2,3)；实例 1/2 隔离）｜`p1100_hud_text_follows_round`（G2-09 文本面：`["0","Playing"]`→`["2","Playing"]`→`["3","Won"]`/`["0","Failed"]`）｜`p1100_hero_tick_jump_gate_and_pose`（G2-02/08 纯逻辑：接地按跳 vy=8、空中再按无二跳、rise(2)/fall(3)）｜`p1100_hero_tick_facing_follows_input`（G2-08：右走 facing 1、左走 -1，run(1)）｜`p1100_named_mutations_break_original_oracle`（原 `winatfirst`/`misscoin` 变异 + 姿态阈值反向 ⇒ 原 oracle 必红）｜`p1100_original_dialect_is_named_rejected`（原 `var` model / `character2d` 具名拒）｜`p1100_shard_instances_isolated_and_grab_is_named_rejected`｜`p1100_relay_handlers_are_named_rejected_without_host`。

**④ 如实边界（不是绿）**：
- **含 `emit` 的 handler 不可在 AV 观察面派发**：Shard `Grab`、Gate `Touch`、Brink `Plummet`、Crawler `Wound` 定向派发均被 `source.age.component-unsupported` 拒（场景重放车道无宿主，定向事件不得跑部分体/丢通知——正确 fail-closed）。⇒ 一次性收集的状态轨迹、relay 到根的运行真值在 AV 观察面**未交**；根的状态机以宿主定向事件（`SendArgs`）直接驱动验收。
- **driver 会话面**：在 ui worktree 物化冻结 driver SDK 身份（`prepare_sdk --from-snapshot` + `apply_overlay` @ auto-lang `0a167f611`：`prepare_sdk --verify-only` PASS 681 基座 + 1435 overlay / 17 本地包；`verify_overlay` PASS）。该身份上逐构造实测：`node`/冒号参数/载荷 msg/双出口/纯 `let` 模块/多符号 `use`/`Mesh2D` 类型参数 通过；**块形载荷 handler `on { .Got(ph) -> {…} }`、`emit`、嵌套 `if` handler、括号文本绑定、指令形 `Life.Tick` 内调 helper 全部拒**（overlay 早于 981 B-W1 刀）。⇒ 游戏闭包在 driver 公共 `AgeSession::open_modules` 上**开不了**（`source.syntax: expected fn, found node`）。未做迁就旧 SDK 的第二套夹具；auto-ui 零改动。会话纪律（同 PID 热更新/坏编辑保旧/未名模块拒/Run-Stop 净零）对该闭包**未验证**——通用端口证据按身份复用 1075（driver 8/8 @ `95401c10`）与 1099（3/3 @ `9a9ffbd3`），本批 auto-ui 零改动。
- **原 verifier `verify_game2d.py --controls` 未重跑**：其身份门要求 generator/runner 二进制 SHA 逐字节等于 `auto-ui-032.json` 锁（`4ebc51ce` 树的 source-build 制品，现无留存件），且它验的是旧 VM 链；按 AG014/AG026 收据复用，不改锁/换 SHA 求绿（1099 ③ 同口径）。

**next**：T-03（同会话收口）。

2026-11-29 stage: work（T-03 跑实际行为与负控）| PLAN-1100 r1 | outcome: pass（有界）| code_commit: auto-lang `ca686d533` | task_ids: T-03

**适用集（DEC-1100-01 口径）**：可达行为 = 上列 ③ 的 11 例；**不可达（具名 pending）**：
| # | 原 G2 义务 | 缺失依赖 | 生产方 / 所需交付 |
|---|---|---|---|
| P-01 | G2-01 真实输入→位移、释放停止；G2-02 的物理跳（重力/位移/接地）；G2-03 地墙顶阻挡（碰撞） | `input.snapshot`、`refs.*.move_and_slide/grounded`、带载荷 `Life.Tick(dt)`、`solid2d` | AV 宿主端口新增 typed op（物理/输入快照）+ 前门场景元素（UI058/981 宿主端口线后继 + 图形能力线 AutoUI 099–102 后续） |
| P-02 | G2-05 敌人巡逻折返、触敌失败 | `components2d patrol`、`trigger` | 前门 `components2d` 块（无 owner） |
| P-03 | G2-07 相机跟随夹界 | `camera2d` | 前门场景元素（图形能力线） |
| P-04 | G2-09 音频 cue/PCM、音画同池预算 | `audio`/`cue` 块、`sfx.play` 运行效果 | 音频 typed op + 宿主 |
| P-05 | G2-04 一次性收集的状态轨迹、真销毁；G2-03/05/06 的 relay 运行真值 | `emit` handler 的宿主车道执行、`obj.despawn` | 组件事件/宿主通知车道（1106 component event sessions 线） |
| P-06 | G2-06 终局 fresh Enter 新 Run | `ag_round_request`（生成骨架） | 回合重置宿主面 |
| P-07 | §6 保存/SaveAs/搬迁/坏编辑保旧/关闭回收/仓外 AV 冷包（对游戏闭包） | driver SDK 身份 | 刷新 driver SDK 基座 + overlay（`D-1099-MIXED-AV-04` 同源，owner 978/AG SDK 线）；刷新后须重开 driver 会话格 |
| P-08 | `hud`/`atlas` 槽、帧收口 | `components2d` 块 | 前门 `components2d` 块 |

**负控与判别力**：① 三组具名变异（`winatfirst` ⇒ 两币抵门变 (1,2)；`misscoin` ⇒ coins 停 0；姿态阈值反向 ⇒ rise 判 3）在测试内断言"变异后行为 ≠ 原预期"；② **修复前红实录**：lowering 修复前整闭包被 `age-port.arity` 拒（**9/11 红**：`closure_exports` 只编译不观察、`original_dialect` 是拒收用例，二者不触发 lowering 观察路径——lowering 的运行回归由 9 个走观察面的用例承担）；③ 原方言 `var`/`character2d` 具名拒；④ relay handler 无宿主派发具名拒；⑤ 冻结 SDK 身份上游戏闭包被拒（probe 已删，结果见 T-02 ④）。**Windows 的 Linux/WSL 腿**：裁定排除（2026-11-14 裁定），归专用 Linux 环境，不判红不充 PASS。

**本会话测试时间表（work）**：

| 实际范围 | 结果 | 准备/构建 | 运行 |
|---|---|---|---|
| ace-av conformance（探针，冷建） | — | 93.3s（含 90 条预存警告，非本批） | 0.07–0.12s/次 |
| 普查探针（临时已删，三轮 62+3 构造） | 记录 | 增量 | 0.07–0.09s |
| `p1100_` 11 例（新，逐例单进程 ×5） | 11/11 | 增量 ~10–15s | 见下表 |
| ace-core `plan981_` | 253/253 | 43.3s（冷） | 0.59s |
| av `plan981_gfx*` | 19/19 | 增量 1.1s | 0.13s |
| av `plan981_age_package_av` | 71/71 | 增量 | 0.38s |
| driver SDK 物化（prepare+apply+两验） | PASS | ~40s | — |
| driver 冻结身份普查探针（临时已删，13 构造） | 记录 | 首建 2m50s（冷）+ 增量 ~10s | 0.04s |

**新用例表（debug/test profile；每例 5 次单进程采样的最小–最大，含 setup/断言/清理）**：

| 新用例 | 行为与 oracle | 实测 | ≤10s |
|---|---|---|---|
| p1100_closure_exports_and_declaration_facts | 六 Node/双出口/14 行/字段消息面/17 资源（含 circle 回归） | 0.10–0.11s | ✅ |
| p1100_scene_rows_observe_frozen_level_values | 冻结关卡几何逐值 | 0.48–0.57s | ✅ |
| p1100_root_round_win_requires_all_shards | 胜路线/未齐不胜 | 2.08–2.32s | ✅ |
| p1100_root_round_fail_and_endstate_freeze | 败线/终局冻结/实例隔离 | 1.73–2.05s | ✅ |
| p1100_hud_text_follows_round | HUD 文本随回合 | 2.08–2.44s | ✅ |
| p1100_hero_tick_jump_gate_and_pose | 单跳闸/无二跳/rise/fall | 2.76–3.68s，离群一次 **8.48s** | ✅（离群见下） |
| p1100_hero_tick_facing_follows_input | 朝向 | 1.17–1.45s | ✅ |
| p1100_named_mutations_break_original_oracle | 三变异必红 | 1.83–3.26s | ✅ |
| p1100_original_dialect_is_named_rejected | 原方言具名拒 | 0.09–0.10s | ✅ |
| p1100_shard_instances_isolated_and_grab_is_named_rejected | 实例隔离 + 派发拒 | 0.52–0.60s | ✅ |
| p1100_relay_handlers_are_named_rejected_without_host | 三 relay 派发拒 | 0.63–0.74s | ✅ |

**离群记录**：拆分前 `p1100_hero_tick_*`（7 次整闭包编译）首跑 8.26s；拆分后 `jump_gate` 一次 8.48s；拆分前 `relay` 一次 13.83s（同二进制其余 0.58–0.69s）。归因：机器上同时有 6–8 个外部 rustc/cargo/link 进程（其他 agent 的构建），非用例自身成本；已按行为拆分（断言不减）给 10s 门留余量，离群样本如实保留。占用检查：未启动统一组（`ace-lowering`/`ace-av` 并集待 review/merge 冻结跑，届时先查占用）。

**Work-AC 结果**：AC-01 PASS（T-01）；AC-02 有界 PASS（适用集 11 例 + 负控齐；P-01..P-08 具名 pending）；AC-03/AC-04 归 review/merge。**规范增量（建议稿，merge 落盘）**：add `docs/specs/ace-migration/m2-age.md` §13「Platformer 2D 的 AV 有界接管（PLAN-1100）」——登记迁移闭包、可达格、具名 pending、`mesh2d.circle` lowering 修复与 driver SDK 身份缺口；supersedes 无；GOAL-002。

**next_responsible_role**: review（T-04 独立复审；重点：① 有界适用集是否如实、② circle lowering 的包围盒语义、③ relay/SDK 两处"未交"是否具名充分）。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass（有界，DEC-1100-01 = A）| worktree: `D:/autostack/.wt/lang-1100/{auto-lang,auto-down,auto-ui}` @ plan-1100-dev（lang clean @ `ca686d533`；ui/down 零改动）| commit: auto-lang `ca686d533` | next: review（T-04，review_scope: final）

2026-11-29 stage: review | review_scope: final | reviewer_identity: **独立子代理（独立上下文，非执行者会话）**；结论由磁盘工件 + 自跑复现 + 4 组变异 + 临时探针裁定 | PLAN-1100 r1 | outcome: **needs_fix** | worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（复审前后 clean）| reviewed_commit: `ca686d533` | base: `2dc88273d` | dependency_revisions: auto-ui `9546befe` / down `456c86a` / age-examples `ea0fc59`（均零改动）| spec_inputs: `docs/specs/ace-migration/m2-age.md` §1–§12

**AC 证据映射**：AC-01 **pass**（§9 ⑤ 与 G2-01..09、原 `src/*.at`、`level.json`、`scene.agscene` 逐行比对；3 行完全不可达/6 行部分可达与实测一致；P-01..08 无可达行被静默省略）；AC-02（work）**partial**（11/11 绿、判别力成立；`disc.diameter` 取值存疑 = R1-01）；AC-03 work 侧 pass（待 R1-01 闭合后签）。

**复审自跑**：`p1100_` 11/11（整组 20.5–22.8s）；逐例（2 次，含进程启动）0.12/1.15–1.19/2.63–2.68/1.97/1.61–1.66/0.12–0.13/0.61–0.62/1.59–1.64/2.05–2.08/0.54/0.59s，全部 ≤10s。**变异**（每次 `git checkout --` 后 clean）：A 关闭 circle lowering 分支 ⇒ **9/11 红**（`age-port.arity … takes 2 field(s); the call carries 1`）；B `hero.at` `vy = 8.0`→`9.0` ⇒ `:495 left (9.0,…)`；C `main.at` `coins == 3`→`== 2` ⇒ 3 例红；D `shard.at` `emit .Got(1)`→`(2)` ⇒ 仅锚点失效型失败（不算行为判别力，如实记）。**前门抽查探针（已删）**：`character2d`→`source.age.scene-element`；`var` model / `components2d` 块→`source.syntax`；`input.snapshot()`→`source.undefined`；`(.cx,.cy)`/`visible: .present`→`source.age.scene-value`；含 `emit` handler 派发→`component-unsupported`。**lowering 审计**：改动只在端口构造器分支（5995–6017）；`quad`/`material2d.color`/gfx arity/`mir_verify:872` 未变；`a2x-c/-ts/-rust` 不对 circle 特判；原引擎 `lower_basic2d.rs:257` `Circle(d) => ("circle", d, d)`、`load.rs` `mesh2d.circle(diameter)` ⇒ `(d, d)` 包围盒语义成立。**健康**：新文件零警告、无调试残留。**规范增量**：m2-age.md 现有 §1–§12，`#13` 为正确下一节号；frontmatter 三项与计划一致。

**findings**：

| ID | 级别 | 影响 | 证据 | 纠正 |
|---|---|---|---|---|
| R1-01 | **P2** | AC-02、T-02/T-03 | 夹具 `shard.at` 静态行 `diameter: 1.0`；原引擎 `load.rs` `mesh2d.circle(diameter)` ⇒ `circle(0.5)` 直径 0.5（关卡 `shard_radius: 0.5` 是触发半径） | 改 `diameter: 0.5`，同步断言/注释/计划 |
| R1-02 | P3 | §9 T-03 表述 | 计划称修复前 11 例全红，实测变异 A 为 9/11 | 改 9/11 并注明 |
| R1-03 | P3 | 测试成本 | 离群归因只有进程数，无同时段对照 | 补「逐例之和 vs 整组」对照 |
| R1-04 | P3 | 健康 | `cargo fmt --check` 新测试文件 13 处 diff | 对该文件 rustfmt |
| R1-05 | P3 | §9 T-02 ① 表 | 非点前缀 `position: (bx, by)` 前门接受、观察面只给 `Parametric` | 迁移表补行 |

**pending_closeout_gates（merge 持有）**：冻结提交上的 `cargo t ace-lowering ace-av` 并集；m2-age.md §13 落盘；KNOWN-DEBT 登记 P-01..08。**未检查**：driver 冻结 SDK 身份拒收（少声称类，未重建探针）；原 verifier；固定组并集（按分工未跑）。**next**: work（R1 修复）。

2026-11-29 stage: work（R1 修复）| PLAN-1100 r1 | outcome: pass（findings 全闭）| commit: auto-lang `6362f7f80`（基面 `ca686d533`；2 文件 +56/−29，其中 rustfmt 占大部分）| task_ids: T-02/T-03（重验）

**逐项闭合**：R1-01 `shard.at` `diameter: 1.0`→`0.5` + 断言 0.5 + 行内注释钉「0.5 是直径，`shard_radius` 是触发半径」（原引擎 `load.rs` `Circle(f64)` 注释 `mesh2d.circle(diameter)`；oracle `platformer_runtime.rs:599` 的模板 scale 0.5 = d）；R1-02 计划改 9/11，`closure_exports` 注释改为「lowering 的运行回归由 9 个走观察面的用例承担」；R1-03 见下「对照」；R1-04 `rustfmt --edition 2021` 该文件；R1-05 迁移表补行。**复跑**（冻结修复面 `6362f7f80`）：`p1100_` **11/11**；逐例 3 次（秒）：0.08/0.08/0.08｜1.07/1.05/1.11｜2.56/2.58/2.59｜1.91/1.98/1.93｜1.57/1.56/1.55｜0.05/0.05/0.06｜0.57/0.54/0.54｜1.58/1.53/1.53｜1.99/1.96/1.91｜0.51/0.48/0.49｜0.53/0.52/0.53，**逐例中位数之和 12.3s，整组单进程 11.7s**（此刻机器 0 个构建进程）。**对照（R1-03）**：外部负载下同一二进制整组 20.5–22.8s（复审代理采样时 3 个 rustc/cargo/link）对空闲时 11.7s；逐例中位数之和（12.3–13.0s）与之同向——离群样本随机器负载波动，与用例自身成本（空闲 ≤2.6s）不符，归因于外部构建负载成立。**判别力（R1-01）**：断言现为 0.5，写回 1.0 即红（同一断言此前以 1.0 通过、今以 0.5 通过——断言真实执行且跟随夹具）。**next**：review（定向复核 R1-01..05）。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 4 | from: review | to: work | status: execution_done→executing | outcome: needs_fix（R1-01 P2 + R1-02..05 P3）| commit: `ca686d533` | next: work

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 5 | from: work | to: review | status: executing | outcome: pass（R1 全闭）| worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（clean）| commit: auto-lang `6362f7f80` | next: review（T-04 定向复核）

**R2-01（复审 P3，已改）**：§9 T-02 ② 的「永久回归」句改为与 T-03 ② 相同的 9/11 表述。**R2-02（备注）**：进程数与耗时不严格成比例（3 个进程时整组 20.5–22.8s、10 个进程时 13.78s、0 个时 11.7s）——归因「外部负载、非用例自身成本」成立，进程数只作旁证不作量化指标。

2026-11-29 stage: review | review_scope: final | reviewer_identity: **独立子代理（独立上下文；定向复核，未调用 cargo/rustc，用预构建二进制直跑）** | PLAN-1100 r1 | outcome: **pass** | worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（clean）| reviewed_commit: `6362f7f80` | base: `2dc88273d` | dependency_revisions: auto-ui `9546befe` / auto-down `456c86a` / age-examples `ea0fc59`（三仓零改动）

**finding 闭合**：R1-01 closed（`shard.at` `diameter: 0.5`；判定依据：原引擎 `load.rs:24` `mesh2d.circle(diameter)`、游戏走 `lower_components.rs:2995 → resource_mesh`、已交付 `scene.agscene:141` 晶片 scale `[0.5,0.5]`；`scene.rs:157` 的 `d/2` 是引擎内孤例路径，非本游戏所用）｜R1-02 closed｜R1-03 closed｜R1-04 closed（`rustfmt --check` exit 0 零 diff）｜R1-05 closed。**复核对跑**（预构建二进制，内嵌 `diameter: 0.5` ×2/`1.0` ×0）：整组 11 passed / 13.78s；逐例最慢 3.72s，全部 ≤10s。**新发现**：R2-01（P3，计划旧句，已改）、R2-02（备注）。

**AC 证据映射（终）**：AC-01 **pass**；AC-02 **有界 pass**（DEC-1100-01 口径：适用集 11 例 + 负控；P-01..08 具名 pending）；AC-03 **pass**（独立上下文、两轮、4 组变异 + 临时探针 + 至少一个区分性反例：关闭 circle lowering ⇒ 9/11 红）；AC-04 归 merge。**规范增量定稿**：add `docs/specs/ace-migration/m2-age.md` §13；`new_spec_components: [docs/specs/ace-migration/m2-age.md#13]`；`supersedes_spec_components: []`；`touched_goals: [GOAL-002]`。

**固定组并集（review 在冻结提交 `6362f7f80` 上实跑；启动前占用检查：机器 0 个构建进程；准备阶段 `fixed-tests.py ace-lowering ace-av --prepare-only` exit 0，prepared `b90e6293d1d1ff7e`）**：

| 组 | 结果 | 运行 |
|---|---|---|
| `cargo t ace-lowering` | **PASS** | — |
| `cargo t ace-av` | 1976 run：**1956 passed / 20 failed / 33 skipped** | 60.6s（并集总墙钟 79s） |
| `p1100_` 11 例（组内） | 11/11 | — |

**20 红归属（具名，不充 PASS）**：`c_provider_1125`×8、`import_fixture_1148`×5、`py_lane_probe_1094`×7，逐族取样复跑均为 `foreign.prepared`：`parity1093_c.descriptor.json` / `py.descriptor.json` 在本 worktree target 缺失（"run the prepare lane"）——新建 worktree 未跑 foreign provider 准备车道的准备缺失，测试体在 `crates/av/tests/cases/{c_provider_1125,import_fixture_1148,py_lane_probe_1094}.rs`，均不走 AGE 资源构造器 lowering 路径；本批 diff 仅 lowering 资源构造器分支 + 新测试/夹具。33 skipped 为原条件排除（非本批）。**33 skipped 与 20 红的基线对照未另建基线树重放**（成本考虑），归属依据 = 失败码均为准备缺失且文件不在本批触面。

**本会话测试时间表（review）**：

| 实际范围 | 结果 | 准备 | 运行 |
|---|---|---|---|
| `p1100_`（复审代理 R1，`ca686d533`） | 11/11 | — | 20.5–22.8s |
| 变异 A/B/C/D（各复原后 clean） | 9 红 / 1 红 / 3 红 / 锚点失效 | A 需重编 lowering 13s | 29.7/17.6/23.8s |
| `p1100_`（修复面 `6362f7f80`，逐例 ×3 + 整组） | 11/11 | 增量 | 整组 11.7s；逐例 ≤2.59s |
| `p1100_`（复审代理 R2，预构建二进制） | 11/11 | — | 13.78s |
| 并集 `ace-lowering ace-av` | PASS / 1956-20-33 | prepare exit 0 | 79s |
| 红族取样 ×3（全路径 `--exact`） | 均 `foreign.prepared` | 增量 | <1s/例 |

**pending_closeout_gates（merge 持有）**：m2-age.md §13 落盘并与定稿一致；KNOWN-DEBT 登记 P-01..08（含 20 红的准备缺失备注）；归档；wt-guard + 清树；landing checks；batch regression due 判定。**next**: merge（T-05）。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 6 | from: review | to: merge | status: executing→reviewed | outcome: pass | worktree: `D:/autostack/.wt/lang-1100/auto-lang` @ plan-1100-dev（clean）| commit: auto-lang `6362f7f80` | next: merge（T-05）

**D-1156-03 关联**：本批 `ace-av` 的 20 例 `foreign.prepared` 红与 `D-1156-03`（AV provider 准备车道，记 15 例）同因；本批多出 `import_fixture_1148`×5，已在 D-1156-03 追加备注。

2026-11-29 stage: merge（PLAN-1100:r1）| outcome: 进行中（prepared → landed → canonical_verified）| main: auto-lang master @ `be9013272`（自基面 `2dc88273d` 起仅 5 个 docs 提交，`docs/` 外零改动，`m2-age.md` 未被触碰）

**prepared**：reviewed_commit `6362f7f80`（r1 pass）；规范增量以 docs-only 后继提交落在 worktree：`f9cbf2be8`「docs(specs): the platformer 2D bounded AV takeover support scope (Plan 1100)」（仅 `docs/specs/ace-migration/m2-age.md` +13 行，新增 §13）——与 §9 T-03「规范增量（建议稿）」及复审定稿逐点一致；实现/依赖未变（auto-ui `9546befe` / auto-down `456c86a` / age-examples `ea0fc59` 零改动），故该后继提交可作 delivery commit。源哈希 `m2-age.md` `a8232c6cb9105884d91e0c4587e2e603634fe77c8a819f3ebfcab94fb330cdd9`。

**landed**：worktree 内 `git rebase master`（3 提交，无冲突）；`git range-diff 2dc88273d..f9cbf2be8 master..plan-1100-dev` 三项全等（`=`）。旧→新映射：`ca686d533→f0834ab40`、`6362f7f80→9a54cc46b`、`f9cbf2be8→8e8d00e12`。`wt-guard.ps1` clean 后主检出 `git merge --ff-only plan-1100-dev`：master tip = **delivery commit `8e8d00e12`**，`git log --merges be9013272..master` 为 0（无 merge commit，线性历史）。主检出上他会话的未提交 `docs/design/**`、`docs/plans/1097-*.md` 等改动未被触碰（docs-only WIP，非本计划所有，原样保留）。**主检出冒烟**：冻结组证据在 rebase 前提交上取得，rebase 仅重放等价补丁（range-diff 全等）且 master 增量仅 docs——按「实现/依赖/配置/输入未变」复用 review 的并集结果，不在主检出另起构建。**canonical_verified**：`docs/specs/ace-migration/m2-age.md` §13「Platformer 2D 的 AV 有界接管」在 landed commit（master 第 309 行），文件 sha256 `a8232c6c…cdd9` 与 worktree 版本一致；无 supersedes；`touched_goals: [GOAL-002]`；未写 specs.json/legacy ledger，无索引发布步骤。

**债务登记**（`docs/plans/KNOWN-DEBT-AND-RISKS.md`）：`D-1100-G2-AV-01`（完整 G2 玩法面的前门/服务缺口 = P-01/02/03/04/06/08）、`D-1100-G2-AV-02`（含 `emit` 的 relay handler 在 AV 场景重放车道不可派发 = P-05）、`D-1100-G2-AV-03`（driver SDK 身份早于块形载荷 handler，游戏闭包不能开为 driver AV 会话 = P-07；与 `D-1099-MIXED-AV-04` 同源）。

**archived**：`git mv docs/plans/1100-age-av-game-2d.md docs/plans/archive/`，`status: archived`，T-01..05 5/5、`current_step: 5/5`、`completion_kind: delivered`；相对链接已按归档位置改写并逐一核实存在（`981-ace-m2-age.md`、`../../specs/ace-migration/m2-age.md`、`../../design/strategy/age-m2-three-route-strategy.md`）。计划文件 + 债务台账（`D-1100-G2-AV-01..03` + `D-1156-03` 追记）提交为 auto-lang master **`2026bafcf`**（父 = delivery `8e8d00e12`，线性）。

**cleaned**：`wt-guard.ps1` 三树全 clean（`lang-1100/{auto-lang,auto-ui,auto-down}` 均无 reparse point）、三树 `git status` 零脏、`master..plan-1100-dev` 未落地提交 0（lang/ui；down detached）→ `git worktree remove` ×3 → 分支 `plan-1100-dev` 删除（lang `8e8d00e12` / ui `9546befe`）→ 组目录 `D:/autostack/.wt/lang-1100` 删除（`git worktree list` 无 1100 残留）。**收尾路径对账**：本计划实际使用的输出目录仅两处——三棵 worktree（含 ACE/driver target 与 driver `.sdk-source` 副本，随 worktree 删除，不回收）与 `D:/autostack/plan-artifacts/plan-1100/`（5 个小文件：固定组日志与簿记脚本；摘要已折叠进本 §9），无其他盘符/散落目录、无链接；后者整删，无具名持有。登记表 `.retention/policy.json` 追加 auto-lang/PLAN-1100 `deleted-at-merge (no holds)`（200 条，JSON 校验过，备份 `policy.json.bak-1100`）。

**landing checks**：auto-lang master tip = 归档提交 `2026bafcf`（delivery `8e8d00e12` 为其父）；ff-only 线性历史（`git log --merges be9013272..master` 为 0）；canonical m2-age.md §13 在主分支（sha256 `a8232c6c…cdd9`）。主检出仍有他会话的未提交 docs 改动（`docs/design/**`、`docs/plans/1097-*.md` 等，docs-only，非本计划所有，未触碰未提交）。**部署面观察**：本计划交付为库/测试/规范文档，无 release 二进制或服务重启义务；消费侧 driver 的 `.sdk-source` overlay（auto-ui，@ `0a167f611`）**未刷新**——不含本批 `mesh2d.circle` lowering 修复与块形载荷 handler，见 `D-1100-G2-AV-03`。

**merge 会话测试时间表**：无新增用例、无新增测试执行。复用证据 = review 在 rebase 前提交 `6362f7f80` 上的 `p1100_` 11/11 与并集 `ace-lowering` PASS / `ace-av` 1956-20-33（20 红 = `foreign.prepared` 准备缺失，`D-1156-03` 已登记）；复用理由 = rebase 仅重放等价补丁（`range-diff` 三项全等）且 master 自基面起仅 docs 提交——实现/依赖/配置/输入均未变。**batch regression due 判定：DUE**——`docs/plans/.last-batch-regression.json` 的 `covered_commit 607e8cd19`（覆盖 PLAN-1150），而 PLAN-1100（ID %10==0）在该窗口之后交付；按提交窗口规则乱序交付亦计入。交接 `/auto-plan:regress`（主检出单实例；启动前须等机器上其他 agent 的构建结束）。**next**: regress。

2026-11-29 stage: merge（PLAN-1100:r1）| outcome: **pass**（landed + canonical_verified + archived + cleaned；batch regression due，见追加）| delivery: auto-lang master `8e8d00e12`（ff-only）| archive: `docs/plans/archive/1100-age-av-game-2d.md` status: archived @ `2026bafcf` | canonical: `docs/specs/ace-migration/m2-age.md` §13 | named_debt: `D-1100-G2-AV-01..03` | cleaned: 三树 + 分支 + 组目录 + plan-artifacts 全删，登记表已刷新 | next: regress

**batch regression（`/auto-plan:regress`，主检出单实例）**：等机器空闲 120s（另一 agent 的 lang-1165 release 构建）后启动，启动时 0 个构建进程。准备 `cargo t all --prepare-only` exit 0 / **511s** / 37 invocations；执行 `cargo t all --run-prepared` exit 1 / **205s**（driver 204.4s；峰值 Job 2.48 GiB）。37 组：**PASS 29 / FAIL 5 / NOT_APPLICABLE 3**（aavm、a2r-actor-tests、auto-vm）。红组与失败身份与 PLAN-1150 收据逐一相同：`auto-lang`（`[WinError 2]` 原子执行前）、`auto-lang-core` 11（`aac_baseline v01–v06`、`obligation_ledger p985_*`×5；三个被钉文件在窗口 `607e8cd19..HEAD` 未变）、`auto-generation-core` 5（`plan988_byte_consumers`）、`infra-meter` 1、`infra-fixed` 2——**new_reds 为空，verdict = known-reds-only**（不是全绿）。注：`cargo t all` 的 37 组里 ace 系只有 `ace-aac-bridge`，本计划的改动组 `ace-lowering`/`ace-av` 不在批量内，其证据为 review 的并集（rebase 等价）。收据 `docs/plans/.last-batch-regression.json`（`covered_commit` = 运行时 HEAD，`last_covered_plan_id` 1162，结果 `batch-regression-1100/run/results.json`）。**next**: done。

2026-11-29 stage: goal | plan_id: PLAN-1100 | plan_revision: r1 | round: 7 | from: merge | to: done | status: archived | outcome: pass | delivery: auto-lang `8e8d00e12` | archive: `docs/plans/archive/1100-age-av-game-2d.md` | cleaned: 三树/分支/组目录/plan-artifacts 全删 | batch: known-reds-only | next: done
