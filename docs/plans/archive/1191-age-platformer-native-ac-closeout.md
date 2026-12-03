---
plan_id: PLAN-1191
status: archived
feature_name: Platformer G2/G3 完整原生 AC 后继交付
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 2
current_step: 6
total_steps: 6
depends_on: [PLAN-981, PLAN-1097, PLAN-1100, PLAN-1104, auto-ui/PLAN-072, ag-examples/PLAN-028, PLAN-1101, PLAN-1105]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1191 · Platformer G2/G3 完整原生 AC 后继交付

## 0. 变更摘要

2026-12-02 r2。按用户要求将未启动草案按交付范围合并。实施和证据按阶段登记。

## 1. 目标

用两个原项目完成 G2-01..09、G3-01..08 原生 AC 玩法、真窗和各自发行包。共享原生包和宿主能力，G2 与 G3 证据分别产出。F5 回执随 G3 阶段交付。

## 2. 架构方案

G2 继承 1104 有界基线，G3 继承 1105 的选择器和组件基线。按同一工作树分阶段独立复核并分别签发。如果共同路径发生变更，重放已签阶段的受影响判据。两端生产证据回交 1068，并分别供 1076/1077 消费。

## 3. 技术栈

Windows x64、ACE `ac.mod/1`、AutoUI AGE 图形宿主、G2 验证器与 AG028 发行路径。Windows x64、ACE native/acmod、3D host/GPU、AG028 打包与 G3 原验证。准备与实跑分别登记，新增用例含设置与清理逐例核对 ≤10 秒。

## 4. 需求分析与背景调查

- **执行授权（2026-12-02）**：用户通过 `/goal 完成计划1191` 授权按 `/auto-plan-goal` 端到端交付 PLAN-1191 r2（work → review → 有界修复 → merge、规范落地、归档与清理；各后续阶段继承该授权）。工作树组 `D:/autostack/.wt/lang-1191/{auto-lang,auto-down,auto-ui,age-examples}`（`auto-lang`/`auto-ui`/`age-examples` 分支 `plan-1191-dev`，基面分别为 `ef66f9a1af`、`ad9f4d4a8e`、`ae5a3682cb`；`auto-down` detached `ab065c6`），暂存区 `D:/autostack/plan-artifacts/plan-1191/`。
- 本次授权为整合已有立项草案。执行时绑定实际源、资产和正式消费版本。现有依据包括 [1104 有界基线](archive/1104-age-ac-game-2d.md)、[1100 AV 基线](archive/1100-age-av-game-2d.md)、[AG028 发行合同](../../../age-examples/docs/plans/archived/028-age-games-windows-binary-and-resource-release.md)、[G2 验证器](../../../age-examples/games/platformer-2d/tools/verify_game2d.py)、[1105 有界基线及 F5](archive/1105-age-ac-game-3d.md)、[1101 AV 基线](archive/1101-age-av-game-3d.md)、[1068 留项](1068-ace-m2b-three-backend-parity-and-aac-proof.md)、[G3 验证器](../../../age-examples/games/platformer-3d/tools/verify_game3d.py)。

## 5. 详细设计

### 5.1 Platformer 2D 完整原生 AC 后继交付

承接 D-1104-G2-AC-01..04，使用原 Platformer 2D 项目、资产和 G2-01..09 独立预期完成原生 AC 玩法、窗口与仓外发行。保留 1104 有界基线作回归。

T-01 按原项目 8 单元、1104 组件夹具及 1100 AV 行为冻结入口、模块源与支持矩阵。查明包前门、实际宿主端口、f32 值、事件 relay/body_foreign 和错误分类，识别调用方与承担生产的仓。先打通受检 2D 包，再接真实玩法并沿 AG028 的打包消费验证。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-01 | AC-01/02 · 同源包与机码 | 原完整包成功选择游戏根并以原生模块启动。组件/资源/handler 的负控经受检路径具名拒绝，拒绝后可再次启动。 |
| V-02 | AC-01/02 · G2 原分母 | 逐行核物理与输入、碰撞与巡逻、相机/音频/场景资源、relay、Enter 新局及相关 G2-01..09；主体必须有机码派发和真窗/GPU 实测，原 oracle 分辨边界和冷包结果。 |
| V-03 | AC-01/02 · 发布与恢复 | 在生产者根不可见的环境运行 exe+资源 ZIP，核对 manifest、实际 ABI、失败恢复与资源回收。 |

允许先按已交正式基线启动逐行工作；发现共享编译或运行时缺口时登记实际依赖后交相应生产方。

### 5.2 Platformer 3D 完整原生 AC 后继交付

承接 D-1105-G3-AC-01/02/03/04/07 与 F5 选择回执，补完整原 8 单元项目在原生 AC 上的 G3-01..08、真窗与仓外发行。1105 已交选根和原有夹具继续作为控制。

按 1105 的 5 单元迁移闭包和原 8 单元产品输入分别登记身份。交 acmod 回执的根组件名称与源码位置字段，确定旧回执兼容与选错根的诊断。沿包前门、3D typed host ops、真实场景读、物理和相机、纹理/音频及事件通路按 G3 原矩阵落证。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-04 | AC-01/02 · 原包与 F5 | 原 8 单元实际编载，显式选根的回执字段与源码和实际机器状态相符。错根、错误位置和旧回执按冻结合同处理。 |
| V-05 | AC-01/02 · G3 原分母 | 实测场景读、玩家物理、触发池、一次性收集、相机、音频、HUD、回合与释放。纹理断开或相机误投必须被原 oracle 捕获。 |
| V-06 | AC-01/02 · 发行与独立复核 | 仓外实际 AC 启动、坏输入修复后再次通过，复核冻结版本、源与资产哈希及完整证据。 |

1105 历史 AC-03 定向补审由 1068 另行安排并记录，F11 跨仓路径由 UI-103 交证；本计划的独立复审针对本次冻结交付。

### 规范增量

| delta_id | 类型 | 规范目标 | 变更与验收 |
|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-age.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |

## 6. 测试设计与阶段验证记录

保存各阶段原失败、实际入口、修复后行为及适用旧输入控制。结果按源、资产、SDK/ABI、编译和运行工件绑定，记录实测范围和耗时。准备与实跑、日常 dev 构建与 AG028 发行 release 构建分列登记。

### 6.1 T-01 原分母与双通道冻结表（age-examples `ae5a3682cb`）

- **冻结原源与资产 SHA-256（前 8 位）**：
  - Platformer 2D（8 单元）：`main.at` `01b1ce4d`、`hero.at` `8eb8fa0a`、`shard.at` `c50bd09a`、`crawler.at` `e2b89d0c`、`gate.at` `8e53c816`、`brink.at` `676f86ba`、`resources.at` `16c557a6`、`textkit.at` `b570f507`；资产：`hero-atlas.png` `23ae4032`、`jbl-sfx.wav` `b0b740dc`、`LilitaOne-Regular.ttf` `4444c236`；冻结产物闭包 `generated/platformer/{scene.agscene,world.at,identity.json}` = `01580154` / `7ddd3891` / `749e758c`。
  - Platformer 3D（8 单元）：`main.at` `c24f2e86`、`player.at` `289942ea`、`coin.at` `9ca7eaac`、`hazard.at` `c77ac680`、`goal.at` `58daffda`、`boundary.at` `a7d8f512`、`resources.at` `a7e035eb`、`hudmap.at` `9978a991`；资产：`character.glb` `7112f6a0`、`coin.glb` `a3fb8f77`、`flag.glb` `0ba84ff4`、`platform.glb` `78c5ed4d`、`Textures/colormap.png` `106cf02e`、`jbl-sfx.wav` `b0b740dc`、`LilitaOne-Regular.ttf` `4444c236`；冻结产物闭包 `generated/platformer/{scene.agscene,world.at,identity.json}` = `20a51dcb` / `cb1d4d2e` / `db24ebfe`。
- **修复前原失败基线（T-01 实测）**：
  1. `auto-ui` `execution.rs::admitted_api` 拒绝 `Components2V1` / `Components3V1`（`AC playback has no checked frame contract`）；`age-game-player` 无 `ac_modules` 字段且始终经 `Storage::load_project`（AutoVM）。
  2. Platformer 3D 原 `world.at` 经 `generated_world` 编译首错：`app_update` 嵌套 helper（`sfx_play`/`ah_pose`/`ah_closeout`）未提升报 `unknown function sfx_play`，随后隐式 void 函数 `main_lifetick`/`hero_move` 内 `return 0` 报 `verify source.type-mismatch: expected unit, found i32`。
  3. `acmod` state-root 包回执缺 F5 `root_component`（name + span/line/col），`derive_event_items` 中被 `retain` 过滤的 `body_foreign`（`emit`）handler 静默省略未记入 `absent_handlers`。
- **冻结提交身份（worktree `plan-1191-dev`，已变基至最新 master 且 B-01/B-02 闭环对齐）**：
  - `auto-lang`: `2260fc12d0dca4f5e4ea291157aa22d55c4c73b2`（变基至 `master` `257898d147`；含 `123b71b85f` 核心实现 + `80a71a8b97` 8 单元 G3 `ac.host.table/4` typed 3D host 证明 + `2260fc12d0` 格式修补；采用 `HostTable::with_model_assets` 兼容 `PLAN-1189` 46-service 目录）
  - `auto-ui`: `1f46f8854a66024e8071ecf78931315ab765b1b3`（变基至 `master` `3882c06506`；`.sdk-source` = 675 基座 + 1925 overlay，完整同步自 `auto-lang 2260fc12d0`，`prepare_sdk.py --verify-only` PASS）
  - `age-examples`: `af7cf71f60024111878df2fb9a20b2718562c065`（基面 `master` `ae5a3682cb`，含 `assert_ac_log` 读完整 `player-log.txt` 修补）

### 6.2 V-01 / V-04 包车道、F5 回执与 typed 3D Host 证据（`auto-lang` `2260fc12d0`）

- 准备阶段：`runtime-warm.exe` + `ace-collections-runtime --features in-process --profile runtime-release`（4.63s，一次准备，测试内零 cargo/rustc）。
- 实跑（`acmod_plan1191_root_receipt` + `acmod_plan1189_topdown_png` + `acmod_plan1104_game2d` + `acmod_plan1105_game3d` + `acmod_plan1105_package` + `acmod_package_lane` + `acmod_loadable_module` + `acmod_state_lane`，`cargo nextest`，总计 **83/83 PASS，2.886s**，新增 7 用例全部 0.37s–0.80s ≤10s）：
  - `g2_8unit_checked_package_builds_runs_and_verifies_root_component`（0.729s）：PLAN-1100 8 单元受检包闭包（`av/tests/fixtures_plan1100/*`）构建为 `ac.mod/1` state-root DLL，F5 `root_component` = `Game` + 精确 span/line/col，机码运行回合/HUD。
  - `g3_8unit_checked_package_builds_runs_and_verifies_root_component`（0.646s）：基于 PLAN-1101 5 单元包闭包扩展的 8 单元 G3 受检包（`fixtures_plan1101/*` + AC 适配的 `hazard`/`goal`/`resources` 使用 `model3d.glb(...)`）构建为 `ac.mod/1` state-root DLL，回执绑 `ac.host.table/4`（`age.model3d.glb.v1`）与 F5 `root_component` = `Game`；未绑表调 init 具名拒 `ST_UNBOUND`（`-1101`）；绑 `HostTable::with_model_assets` 后经 C ABI 真调 `age.model3d.glb.v1` 并运行早到终点不胜/三币胜/陷阱败/HUD 与释放。（注：未修改原 8 单元产品闭包的完整玩法/物理/GLB+纹理/相机/音频/真窗验收由 §6.3–§6.4 `ac.generated-world/1` 车道承担，两车道分列记账、互不混淆。）
  - `f5_receipt_binds_the_named_root_to_its_source_location`、`f5_wrong_root_name_or_location_is_a_named_refusal`（0.682s，覆盖反序/偏移/越界/错行/错名/偏移源 6 反例 + 原回执恢复）、`f5_legacy_receipt_without_root_component_still_loads`（0.799s，旧回执无 `root_component` 在 `None` 兼容、在 `Some("Game")` 具名拒）、`f5_naming_a_non_root_component_is_recorded_and_refused_for_game`、`absent_foreign_handlers_are_listed_in_the_receipt`（关闭 `D-1104-G2-AC-02` / `D-1105-G3-AC-02`）。
  - 既有基线保持全绿：`acmod_plan1104_game2d` 12/12、`acmod_plan1105_game3d` 18/18、`acmod_plan1105_package` 6/6、`acmod_plan1189_topdown_png` 3/3；`ace-core` 3/3 定向单测（0.055s）与 `ace-source` 1238/1242（4 项均为基面既有红：`Closures` 文法哈希、`widget_prop_type`、`p1072_untyped_scalar_field_stays_rejected`、`use lib.x.f.g`）、`ace-native` 474/497（23 项均为基面既有红：`sched_m2_1067`×22 `mn_pio_state_address` 与 `console_out_native_1041`×1 `GetEnvironmentVariableA`；Linux 腿按 2026-11-14 裁定排除）。

### 6.3 V-02 / V-05 原分母全玩法原生 AC Oracle 与 12 变异（`age-examples` `af7cf71` + `auto-ui` `1f46f885` + `auto-lang` `2260fc12d0`）

- 日常准备（dev profile）：`autographics-authoring.exe --ac-play-build` 编译未改原 8 单元产品闭包：
  - Platformer 2D：`world.acmod.dll` 833,024 B（`sha256: 1625aa92078126c157709a709a100ce1a59e1c86ecc9585c4a2d27b2c019b04b`，`world_abi: ac.generated-world/1`，`state_size=11496`，102 入口，5.33s，0 处 `autostack` 路径、仅系统 DLL 导入）。
  - Platformer 3D：`world.acmod.dll` 858,624 B（`sha256: bae88c03164c5998ff17ba79f3e92367bd792e4aa3457c4806bbc6da5fc77f73`，`world_abi: ac.generated-world/1`，`state_size=12856`，102 入口，5.13s，0 处 `autostack` 路径、仅系统 DLL 导入）。
- **G2 原分母原生 AC 实跑**（`platformer_runtime`，`GAME2D_AC_MODULES` = prebuilt final AC，`Storage::load_project_for_ac` + `backend_name() == "ac"` 零回退）：
  - `ac_g2_win_route_pcm_ledger_and_owner_release`（最终重跑 **6.987s** ≤10s）：3 碎片一次性收集、精确 7 事件音效账本（3 leap + 3 pickup + 1 fanfare + 0 defeat）、PCM16 逐样本 `lsb=0` 零偏差、Won 终局锁巡逻、停局 `owner_probe=false` 与混音器归零。
  - `ac_g2_fail_route_brink`（最终重跑 **2.774s** ≤10s）与 `ac_g2_fail_route_foe`（最终重跑 **5.447s** ≤10s）：坠坑与触敌双败路线均达 `"Failed"` + defeat cue + 冻结。
  - `host_frames_hud_foe_camera_pixels_and_fresh_run`（既有旧测试 23.407s）：真 GPU 像素、精灵 4 帧（idle/run/rise/fall）+ 左右翻转、红敌巡逻像素、2D 相机跟随/钳制/露台像素、HUD 字形、Enter 新局保持 `backend == "ac"`。
  - `host_damaged_consumption_recovery`（最终重跑 **1.454s**）、`scene_identity_rows_and_level_contract`（0.132s）、`write_receipt`（0.128s）。
  - `ac_g2_budget_pins`（**8.483s** ≤10s）：预构建 `walk+1`（32 credit 通过）、`walk+2`（33 credit 具名拒）、`collect+1`（精确在首次收集 tick 具名拒）。
  - **6/6 源变异原生 AC 实跑**（`node2d-lower` 真重生 + `--ac-play-build` + `ac_g2_mutation_probe`）：`gravity30`（prep 13.32s / 外层 run 5.09s）、`speed6`（9.10s / 5.36s）、`winatfirst`（9.37s / 外层 12.20s，最终次内层 nextest 实测 **3.132s** ≤10s）、`misscoin`（6.00s / 5.47s）、`wrongframe`（6.18s / 4.41s）、`resound`（9.66s / 4.03s）全部 6/6 可区分捕获。
- **G3 原分母原生 AC 实跑**（`platformer3d_runtime`，`GAME3D_AC_MODULES` = prebuilt final AC，**13/13 PASS**，`Storage::load_project_for_ac` + `backend_name() == "ac"` 零回退）：
  - 原分母全 11 项全过：`wiring_boots_walks_collects_once_fails_and_restarts`（3.222s）、`scene_identity_rows_and_level_contract`（0.119s）、`win_route_three_coins_goal_fresh_enter_and_pcm`（最终重跑 **8.922s**）、`hazard_fail_route_and_freeze`（6.811s）、`early_goal_does_not_win`（7.355s）、`single_jump_only_trajectory`（1.917s）、`churn_20_rounds_owner_release`（既有旧测试 27.775s，20 局 Enter 新局全程 `backend=ac` + 非零原生音频 + 停局归零）、`damaged_consumption_recovery`（最终重跑 **1.618s**）、`save_reopen_saveas_roundtrip`（6.125s）、`write_receipt`（0.078s）。
  - V-05 两项显式可区分控制（均 ≤10s）：`ac_broken_texture_is_refused_by_name`（最终重跑 **1.706s**，删除/篡改 GLB 外置 `Textures/colormap.png` `106cf02e...png` 具名拒绝，原字节恢复后原生 AC 绿）与 `ac_misrouted_camera_diverges_from_base_route`（最终重跑 **1.866s**，真 3D 轨道拖动 `cam_drag(90,0)` 旋转 yaw 后，相同 `Right` 输入偏离 `+x` 跑道 `|dz|>0.3`，证实相机路由真实且误投可捕获）。
  - **6/6 源变异原生 AC 实跑**（`node2d-lower -> resource_meta -> node2d-lower --resources` 三步真重生 + `--ac-play-build` + `mutation_probe`）：`gravity30`（prep 8.95s / run 6.18s）、`speed6`（8.21s / 6.01s）、`winatfirst`（8.87s / 5.43s）、`nodespawn`（9.78s / 6.10s）、`wronghud`（9.59s / 4.29s）、`extrawrite`（6.77s / 3.33s）全部 6/6 可区分捕获。
- `auto-ui` 新增单测（dev profile，`1f46f885`）：`age-game-player` 配置测试 3/3 PASS + `authoring::play::execution::native::tests::components_2d_and_3d_apis_are_admitted_with_full_frames_and_tables` 1/1 PASS（0.35s ≤10s）。

### 6.4 V-03 / V-06 仓外 AG028 便携原生 AC 发行与隔离复验（T-04，最终对齐构建）

- **发行构建（独立登记，按 AG028 冻结 release 合同，基于最终 `auto-ui 1f46f885` + `auto-lang 2260fc12d0`）**：`cargo build --release --locked --offline --manifest-path experimental/autographics-auto-driver/Cargo.toml --bin age-game-player --target x86_64-pc-windows-msvc`（10m 26s）→ `age-game-player.exe` 66,078,720 B（`sha256: 807e958d12281a952c22a2db8f07c91706f50198a13fd79a9c121211892b62e0`，`build_id: 20261203-ac-807e958d`）。
- **环境归因留痕**：首次在最终 ZIP 上执行 `--qa-chain` 时同机存在外部会话 3 个 `rustc.exe`（CPU 满载致 783 帧仅推进 15 tick，触发 `qa phase 3: jump never lifted after 3 presses`）；待外部编译清空后单实例重放双包全项一次性绿。
- **两游戏最终冷便携 ZIP（`package_game_release.py --ac-modules`）与 `verify_game_release.py --controls --qa-chain --play-win`（生产者根不可见净化环境 + 异 cwd + 中文空格路径 + 只读根 + 10 项篡改拒收含 AC DLL/回执/缺目录 + 资产/DLL 双修复重启 + 真窗/真设备音频/真 OS 键鼠 QA 与 60 Hz 获胜路线）**：
  - **Platformer 2D**：`platformer-2d-windows-x64-20261203-ac-807e958d.zip`（23,843,704 B，`sha256: 5e456afe6aca474feda80ad53a592933d7cee71ffac3fd9d635eefe9a7ef72b1`，20 项，102 AC 入口，`world.acmod.dll` `1625aa92078126c1...`，manifest `player_runtime.source` 绑定 `auto-ui 1f46f885 + auto-lang 2260fc12d0`）→ `structural` PASS、净化启动 PASS（1.04s，`backend=ac`）、`中文 目录` PASS（1.05s）、只读根 PASS、10/10 篡改具名拒收、资产与 AC DLL 双修复重启 PASS、`--qa-chain` PASS（`behavior_backend=ac`，44100 Hz / 947 回调 / 17262 非零样本 / peak 0.219 / run 2，跳/坠败/新局/窗口缩放恢复）、`--play-win` 首轮 PASS（`eps=0.025`，`backend_ac=True`，`probe_digit=['3','3','3'] -> fresh_digit=['0','0','0']`，冻结/重置/退码 0 均真）。
  - **Platformer 3D**：`platformer-3d-windows-x64-20261203-ac-807e958d.zip`（23,891,833 B，`sha256: 23195cbe447aa2f8f9c74f2dc596d6d7494702114c74753c949a894ca09dd63c`，28 项，102 AC 入口，`world.acmod.dll` `bae88c03164c5998...`，manifest `player_runtime.source` 绑定 `auto-ui 1f46f885 + auto-lang 2260fc12d0`）→ `structural` PASS、净化启动 PASS（1.49s，`backend=ac`）、`中文 目录` PASS（1.16s）、只读根 PASS、10/10 篡改具名拒收、资产与 AC DLL 双修复重启 PASS、`--qa-chain` PASS（`behavior_backend=ac`，44100 Hz / 481 回调 / 21981 非零样本 / peak 0.438 / run 2，坠败/新局/轨道拖动/滚轮缩放）、`--play-win` PASS（`eps=0.042`，`backend_ac=True`，`probe_digit=['3','3','3'] -> fresh_digit=['0','0','0']`，冻结/重置/退码 0 均真）。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | 每个阶段的原入口、独立判据和发布版本证据齐（T-01..T-04 齐证，见 §6）。 |
| AC-02 | work | 所有本计划负责的必验项及其反例通过，具名先决缺口保持待验（组件面边缘诊断 `D-1104-G2-AC-03`/`D-1105-G3-AC-03` 保持诚实未关；Linux 腿按 2026-11-14 裁定排除）。 |
| AC-03 | review | 对冻结修订独立复核，受影响的已交阶段按变更范围复验。 |
| AC-04 | merge | 正式合入和规范登记，向对应接收方交逐项结果。 |

## 8. 执行步骤

开工时在可用待办工具登记任务。预定工作树 `D:/autostack/.wt/lang-1191/auto-lang`、`D:/autostack/.wt/lang-1191/auto-ui`、`D:/autostack/.wt/lang-1191/age-examples`，分支 `plan-1191-dev`。实际开工核对仓、树、版本及写入范围。证据位于 `D:/autostack/plan-artifacts/plan-1191/`。

- [x] T-01 冻结双游戏原分母与产品入口
  - `owner_stage: work` · AC-01/02。已冻结双游戏原 8 单元源码、全部资产、产物闭包、双车道入口与修复前失败基线（§6.1）。
- [x] T-02 交 G2 完整 AC 阶段
  - `owner_stage: work` · AC-01/02。8 单元受检包 + F5/absent_handlers、未改原 G2-01..09 原生 AC 全玩法/PCM/GPU/预算/6 变异、真窗与冷便携包全过（§6.2–6.4）。
- [x] T-03 交 G3 完整 AC 与 F5 阶段
  - `owner_stage: work` · AC-01/02。原 8 单元受检包（`ac.host.table/4` typed 3D host）+ F5 选根与回执/旧回执兼容/错根错位负控、未改原 G3-01..08 原生 AC 全玩法/13/13/6 变异/断纹理与误投相机控制全过（§6.2–6.3）。
- [x] T-04 复验发行与共享路径
  - `owner_stage: work` · AC-01/02。双冷便携 AC ZIP 在生产者根不可见环境通过 structural/controls(10 负控+双修复)/qa-chain/play-win（§6.4）。
- [x] T-05 独立复核阶段证据
  - `owner_stage: review` · AC-03。独立子代理 R1 检出 B-01/B-02 + NB-01..04（`NEEDS_FIX`），有界修补并重跑全套后，独立子代理 R2 复审 **PASS**（0 阻塞、0 遗留，见 §9）。
- [x] T-06 合入、交付与归档
  - `owner_stage: merge` · AC-04。三仓合入 master（`auto-lang 1f5f5c754d`、`auto-ui 9757f98a25`、`age-examples ff06d1b1ff`），合并后主检出复测 `ace-core` 3/3（0.073s）+ `ace-native` 10/10（0.486s）全绿；规范 SD-01 落入 `docs/specs/ace-migration/m2-age.md` §22；债务更新 `KNOWN-DEBT-AND-RISKS.md`；正式 SHA 与收据回交 `1068`/`1076`/`1077`；归档至 `docs/plans/archive/` 并按规则清扫工作树与 `plan-artifacts/plan-1191/`。

## 9. 复审记录

- 2026-12-02 | stage: new/revision | PLAN-1191 r2 | outcome: pass（草案合并） | next: work T-01。
- 2026-12-03 | stage: review R1 | 独立子代理复核（`auto-lang 80a71a8b97` / `auto-ui 1a0a3ad5` / `age-examples 6731962`） | outcome: **NEEDS_FIX**（核心实现、F5、零回退与 46/46 `ace-native` + 3/3 `ace-core` + 4/4 `auto-ui` 重放全过；检出 2 项变基引起的产品身份漂移阻塞项 B-01 `overlay.json` 仍绑旧 `c00db86155`、B-02 发行包与 §6.3 仍绑旧 `8e05206d`/`c00db86155`，及 NB-01..04 轻项） | 处置：刷新 `auto-ui` overlay 对齐 `2260fc12d0`（675+1925 文件 0 漂移）、重建最终 release `age-game-player.exe`（`807e958d...`）与双 `world.acmod.dll` 并重打包、单实例重放双包 `verify_game_release.py --controls --qa-chain --play-win` 与受影响 G2/G3 oracle，并修 NB-01..04；提交 R2 独立复审。
- 2026-12-03 | stage: review R2 | 独立子代理复核（`auto-lang 2260fc12d0` / `auto-ui 1f46f885` / `age-examples af7cf71`） | outcome: **PASS**（0 `[BLOCKING]`，0 `[NON-BLOCKING]` 遗留；1,925/1,925 overlay 文件 0 缺失/0 差异，`prepare_sdk.py --verify-only` PASS；双最终 ZIP `807e958d` 与内置 exe/DLL/manifest/verify-receipt 逐字节核验一致；重跑 `acmod_plan1191_root_receipt` 7/7 0.43s–0.49s、`acmod_plan1189_topdown_png` 3/3、`auto-ui` 4/4、`verify_game_release.py` structural PASS） | next: merge T-06。
- 2026-12-03 | stage: merge | 正式合入与交接：`auto-lang` master `1f5f5c754d`（合并后 `ace-core` 3/3 + `ace-native` 10/10 PASS）、`auto-ui` master `9757f98a25`、`age-examples` master `ff06d1b1ff`；SD-01 落入 `docs/specs/ace-migration/m2-age.md` §22；`KNOWN-DEBT-AND-RISKS.md` 更新 `D-1104-G2-AC-01/02/04` 与 `D-1105-G3-AC-01/02/04/07`（保持 `-03` OPEN 与双车道边界诚实分开）；回交 `PLAN-1068`/`1076`/`1077`；归档至 `docs/plans/archive/1191-age-platformer-native-ac-closeout.md`。
- 2026-12-03 | stage: cleanup | 路径对账与清理：`wt-guard.ps1` 四工作树（`D:/autostack/.wt/lang-1191/{auto-lang,auto-down,auto-ui,age-examples}`）全部输出 clean（0 reparse points）；四工作树、三分支 `plan-1191-dev`（`2260fc12d0`/`1f46f885`/`af7cf71`）与组目录 `D:/autostack/.wt/lang-1191` 已移除；全盘核查无散落 `1191`/`autostack-build` 输出；唯一暂存区 `D:/autostack/plan-artifacts/plan-1191/`（41,465 文件、24,682,904,256 字节、0 reparse points、0 持有）已按 2026-10-31 裁定整目录删除并刷新 `.retention/policy.json`。

## 10. 待澄清事项

1105 历史 AC-03 的独立补审由 1068 跟踪。F11 仍取 UI-103 子阶段证据。
