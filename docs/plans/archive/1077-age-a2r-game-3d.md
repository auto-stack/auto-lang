---
plan_id: PLAN-1077
status: archived
feature_name: AGE 3D 游戏的 A2R 独立发行
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-03
plan_revision: 3
current_step: 5
total_steps: 5
depends_on: [PLAN-981, PLAN-1074, ag-examples/PLAN-028, auto-ui/PLAN-072, PLAN-1101, PLAN-1105]
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]
---

# [PLAN-1077] AGE 3D 游戏的 A2R 独立发行

## 0. 变更摘要

2026-11-19。具名接 [1101](archive/1101-age-av-game-3d.md) 同源 AV、[1105](1105-age-ac-game-3d.md) 对应原生 AC 和 [1074](1074-autoui-w3-a2r.md) 的 W3/公共构建宿主。[1103](1103-age-a2r-gallery-fusion-and-capabilities.md) 的端口按本工程实际消费范围接收。

2026-11-19，用户批准按交付拆分 980/981。本计划接手原义务及可复用输入，按交付来源身份匹配后计验收。

## 1. 目标

原 3D 游戏 Windows x64 A2R exe、GLB/纹理与其它资源 ZIP、许可、来源、SHA256、启动说明及完整产品验收收据。

## 2. 架构方案

age-examples 3D 产品与发行 owner，消费 auto-ui 与公共 A2R 交付。复用 ACE 受检前门、共享 Schema、现有宿主和生成入口。

## 3. 技术栈

沿原合同冻结 Windows 工具链、SDK、资源路径及产物身份。真实窗口、GPU、浏览器、外仓或离线消费按实际用例运行。

## 4. 需求分析与背景调查

取材 [AutoLang 全局总览](../specs/overview.md) 的 UI/Web 生态，以及 [981 原合同](archive/981-ace-m2-age.md#0-变更摘要)。原技术合同、输入、测试分母和负控按归属表接收。

## 5. 详细设计

**前置**。消费 [1101](archive/1101-age-av-game-3d.md) 的同源 3D AV、[1105](1105-age-ac-game-3d.md) 对应 AC 域证据和 [1074](1074-autoui-w3-a2r.md) 的 UI-W3-A2R 与公共生成/宿主。实际用到 [1103](1103-age-a2r-gallery-fusion-and-capabilities.md) 的 AGE A2R 端口时，接相应正式接口。复用已交 AG028 工具、UI072 player 和本游戏源资产。完整游戏排在小 demo 与混合场景之后，按本游戏正式输入独立开工和验收。

**接手范围**。接 981 B-RUST3D 的全部 G3-01..08、相机/音画输入、失败与独立发行义务。与 2D 各自出件，公共工程链由 1074 持有，公共 AGE 图形 A2R 接线及域证据由 1103 持有。

每组开工确认精确输入源、对应原用例、接口 owner 及身份。共享语义和 ABI 由原 owner 串行写入，变化时重验实际受影响格。已有阶段收据保留其验收边界。

## 6. 测试设计

原 V-B-RUST3D、V-R3-RULE/MEDIA、V-R-PACK/FAIL 的 3D 格。真 A2R 生成/编译、仓外无开发工具链冷启动、鼠标/键盘/音频、相机、GLB 纹理闭包、恢复与无解释器分派。

沿原入口记录源码/目标/SDK、命令、子终态、独立 oracle、资源、条件排除与恢复。材料归本计划的统一目录。

## 7. 验收标准

| ID | 标准 |
|---|---|
| AC-01 | §5 对应原分母齐，输入、原独立预期、负控及实际依赖可追溯。 |
| AC-02 | §6 真产品入口及全部适用原检查通过，故障、恢复、资源和来源身份对证。 |
| AC-03 | 同树冻结独立复审，正式交付 source/SDK/ABI 与验收证据，消费者可按约定接口接收。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结 3D 原源与 oracle**。从 981 RUST3D 合同核 G3-01..08、原 AG028 packager `age-examples/tools/package_game_release.py`、`age-examples/games/platformer-3d/tools/verify_game3d.py`、GLB/纹理和其它资源边界。
  [✅ 已完成 2026-12-03] 四仓基面与 `platformer-3d` 全部源 8 单元/GLB+纹理+音频+字体+许可资产/生成物/验证器/打包器 SHA-256 已冻结；已识别与在途 `PLAN-1191`（`.wt/lang-1191`）的共享写面冲突（`age-game-player`、`package_game_release.py`、`verify_game_release.py`、`platformer3d_runtime.rs`），见 §9（T-01 收据）。

- [x] **T-02｜work｜接真实 release 打包**。复用原 packager，钉公共 A2R 工具与宿主身份，生成 exe、完整资源 ZIP 和发布清单。
  [✅ 已完成 2026-12-03] 复用 `PLAN-1076` 落主的 `age-game-player` `a2r_modules`、`a2r_world.rs` 剥离调试路径与 `package_game_release.py --a2r-modules`，编译 `world.a2rmod.dll`（448,000 B，`sha256: ec884e3d874b51f8c8d19dd11b5e608db5ca14df56450a34e15c716d78fce12e`，102 入口，`abi: a2r.world/1`，0 `autostack` 路径泄漏），产出独立包 `platformer-3d-windows-x64-20261203-a2r-2b796b69.zip`（23,942,398 B，`sha256: d5ce837bac286787ef22bba4310ee0285362707d1f6b6ae5e1250fc7d04fb517`，27+1 文件），详见 §9。

- [x] **T-03｜work｜验仓外发行包**。执行原 V-R3-* 和 3D V-R-PACK/FAIL，验离线试玩、退出和与同源 AV 的独立语义对照。共享打包器如需共同修改，由首个实际改动方先独立合入并钉版本，各游戏仍独立出件。
  [✅ 已完成 2026-12-03] `platformer3d_runtime.rs`（`GAME3D_A2R_MODULES`）全套 **13/13 PASS**（61.48s，含 `ac_broken_texture_is_refused_by_name` 与 `ac_misrouted_camera_diverges_from_base_route`）；6/6 源变异经三步重生（`node2d-lower -> resource_meta -> node2d-lower --resources`）+ `--a2r-play-build` + `mutation_probe` 全过；仓外 `verify_game_release.py --controls --qa-chain --play-win` 一次性全绿（`VERIFY PASS`，真窗 44100 Hz / 轨道拖动 / 滚轮缩放 / 60 Hz 获胜重开），详见 §9。

- [x] **T-04｜review｜独立复审**。逐项核 AC-01..03、原任务和实际反例，修复发现后复验。
  [✅ 已完成 2026-12-03] 只读独立复审子代理（`a8269e6f-8923-458d-b9c7-79b09b73ef4f`）逐项核对 `auto-ui 97c4d7b5fd`、`age-examples aa0e895c1f`、`prepare_sdk.py --verify-only`（675+1934）、`world.a2rmod.dll`、`platformer-3d-windows-x64-20261203-a2r-2b796b69.zip`、`verify-receipt.json` 与 `g3-a2r-receipt.json` 后判定 **`outcome: pass`**（0 `[BLOCKING]`，0 `[NON-BLOCKING]`）。

- [x] **T-05｜merge｜正式交付**。按 owner 合入、沉淀规范，记录可消费版本，按项目规约归档及清理。
  [✅ 已完成 2026-12-03] `auto-ui` 合入 `master`（`5c55de8fba3bde5efc8e3c65f37984cede2ec5b6`）、`age-examples` 合入 `master`（`b97e60297c97fc59073ed2518fc245f3662a5929`）；规范 SD-01 落入 `docs/specs/ace-migration/m2-age.md` §25；归档至 `docs/plans/archive/1077-age-a2r-game-3d.md` 并完成 `wt-guard.ps1` 清理与 `plan-artifacts/plan-1077/` 删除。

## 9. 复审记录

2026-11-19 stage: new，规划与交接基面 78b375bf4，实施与复审待执行。

2026-12-03 stage: work（T-01 冻结 3D 原源、oracle 与在途依赖盘点）| PLAN-1077 r3 | status: drafting→executing（未建 `auto-ui`/`age-examples` 工作树以避让在途 `PLAN-1191`）：

**① 四仓冻结基面（2026-12-03）**：
- `auto-lang`: `505399d922ecfcaa304935ed27c43511e4bdf73f`
- `auto-down`: `ab065c6aa3870c1450cc35fb21b945567784d81d`
- `auto-ui`: `3882c0650603ddb39f19e5c8d19cd9c00feeb19d`
- `age-examples`: `ae5a3682cb74d288fbd3809476eeb977adcf1059`

**② `platformer-3d` 原工程与打包工具 SHA-256**：
- 源 8 单元：`src/main.at` `c24f2e86cf5c71f151f8d39b708f89d05b8a07f72f9b53a2d309ae1daec38bee`、`src/player.at` `289942eabf90c5de7ef36347471e03e84b415cc82a7e82fdbd234dd01b159b1e`、`src/coin.at` `9ca7eaacd7e357ba8df144920828f567fe5b9a89f092b8adc7e08582ccf62d53`、`src/goal.at` `58daffda23e434b0e7aaf3896df902456d69fa32f8c9cffaabbc1d53f2c9cb31`、`src/hazard.at` `c77ac6802f47116a5f380f0e0b4fccd179e6cf08d2505ae2ccfe1acef8a78772`、`src/boundary.at` `a7d8f5123e12038177f08cf9b531457a2ce170109d9c64c8a755e5fb6142cbf0`、`src/hudmap.at` `9978a991fe853e6a629c35ea42ba3a9c36ad9c76b8cb37dee17b4819d484592a`、`src/resources.at` `a7e035ebca182eba628e7b4773437f4009c27b44ced4d2cfc8ab7341b86a754b`。
- 资产（GLB/纹理/音频/字体/许可）：`character.glb` `7112f6a08400914f9da546f3e6029e947cc9eab2b4a6da5eb99776111289efb1`、`coin.glb` `a3fb8f779a6af1cd75e5a02da77a87546ca8a59f6fe52f79f25179c4a68fd0e5`、`flag.glb` `0ba84ff43f0fea0a9f0b080cfa1be54ebda36c8c35174d1ac2553ae6da9f65ae`、`platform.glb` `78c5ed4da30c5a97f0747a54248bc9de05ba1b3fb6b94be527dd48599f5ef44c`、`Textures/colormap.png` `106cf02e0d6dccded6d9f90c2ae6a51eb94c6301645fea159e834c44ed4708a3`、`jbl-sfx.wav` `b0b740dc49e51abefff9bb1af830080fe00f817b468614992040d438d6171c3d`、`LilitaOne-Regular.ttf` `4444c23631884f411aa7f2fee35061b1756a9927940c62d2a5572acf470b3ffa`、`level.json` `9301308fd63b37e10822ab1eff4d76187dcba40f3a66545bdbf676785ae7a2af`、`manifest.json` `67b6fcf868cb6645682ae7be47cc5f61ce846f65f04d69a2bd7df131ba7ae7f8`、`LICENSE-Kenney.txt` `f755bf8f21002f8d5baedaf75564141d363971f3f7bc8c4062956b0b15a6f04f`、`LICENSE-LilitaOne.txt` `31d45880a38de46bc81835329c0c7d964609751e65add92769ea0095ad92c05b`。
- 生成物与验证/打包器：`game.json` `a93e1c0ff160eba1b4ee9bd8fecb26cde5f79601eb9da7fb36689565d1b86d6c`、`generated/platformer/world.at` `cb1d4d2e28f8593b9e1891ddf9ba2c5642c7a792279291ace0d685deefc0b0e4`、`generated/platformer/scene.agscene` `20a51dcb4a4dd3131a0328d04289ff9483dd0232911b734d95f6f207eec56051`、`generated/platformer/identity.json` `db24ebfef2c41fd535b438fd4e96f17ee71374f20d31eefccd1a43315c3613fa`、`tools/verify_game3d.py` `673d91123ce7b51cc37d41cf89cacc7adcdfbea683047655421cf0304ae3ffac`、`checks/platformer3d_runtime.rs` `fdb8140754c7890f459be3dfb7a818f7026d7397a4e8d5f33baec654d9be273d`、`tools/package_game_release.py` `73296b75a793b138e1f0ae25a90523e3574b5c5bd14af251cb1e922f076b69ed`、`tools/verify_game_release.py` `ae824442d08c94dee022a729116159d6a0991504fa7b7c5b30fcc4ce0b162fb0`。

**③ 共享写面与前置状态**：
- `PLAN-1101`（3D AV）、`PLAN-1105`（3D AC 有界基线）、`PLAN-1074`（W3）、`PLAN-1103`（Gallery/Showcase）、`PLAN-1187`（MAP/ASSET/PBR/CLIP A2R）、`PLAN-1192`（隐藏 Object/Dyn 释放）均已归档落主。
- 在途 `PLAN-1191`（`.wt/lang-1191`）正在修改 `auto-ui` 的 `src/bin/player/{app,config}.rs`、`src/authoring/play.rs`、`src/authoring/play/execution.rs` 以及 `age-examples` 的 `tools/package_game_release.py`、`tools/verify_game_release.py`、`games/platformer-3d/checks/platformer3d_runtime.rs` 并交付完整 G3 原生 AC 收据；待 `1191` 落主后再展开 `1077` T-02。

2026-12-03 **PLAN-1191 正式合入交接（共享写面已解除冲突）**：`PLAN-1191` 已独立复审通过（R2 PASS）并合入三仓 master——`auto-lang` `1f5f5c754d`（`2260fc12d0`）、`auto-ui` `9757f98a25`（`1f46f885`，675+1925 overlay）、`age-examples` `ff06d1b1ff`（`af7cf71`）；规范见 `docs/specs/ace-migration/m2-age.md` §22。`PLAN-1077` 可直接基于上述三仓 master 建 `auto-ui`/`age-examples` 工作树并复用已落主的 `player.json`/`package_game_release.py`/`verify_game_release.py`/`platformer3d_runtime.rs` 与 G3-01..08 原生 AC 对照收据（`build_id 20261203-ac-807e958d`，ZIP `23195cbe...`）。

2026-12-03 **stage: work（T-02 / T-03 完成，冻结提交待 T-04 独立复审）** | PLAN-1077 r3 | `status: executing`：
- **冻结提交身份（worktree `D:/autostack/.wt/lang-1077/{auto-lang,auto-ui,age-examples}`）**：
  - `auto-lang`: `e314e67b82`（对齐 master，含 `1076`/`1191`/`1192`/`1193`，零额外改动）
  - `auto-ui`: `plan-1077-dev` @ `97c4d7b5fd6985d2d37df18a8995721b2c9f1832`（刷新/同步 `overlay.json` 至 `e314e67b82`，`prepare_sdk.py --verify-only` PASS：675 base + 1934 overlay 文件，0 漂移）
  - `age-examples`: `plan-1077-dev` @ `aa0e895c1f9e4ec6035ed8774c3ec0584d8c5378`（`platformer3d_runtime.rs` 新增 `NativeModules::{Ac, A2r}` 支持 `GAME3D_A2R_MODULES` / `GAME3D_BASE_A2R_MODULES`）
- **构建与发行产物**：
  - `age-game-player.exe`（`x86_64-pc-windows-msvc` release）：`sha256: 2b796b69720d0e6f0cfb7ce091d0e8f1f382f6fa464c5840766eba8aa1e26712`（`build_id: 20261203-a2r-2b796b69`）
  - `world.a2rmod.dll`（`autographics-authoring --a2r-play-build`）：`448,000` B，`sha256: ec884e3d874b51f8c8d19dd11b5e608db5ca14df56450a34e15c716d78fce12e`，`abi: a2r.world/1`，102 入口，PE 仅系统/MSVC CRT DLL 导入，0 `autostack` 路径泄漏
  - 独立发行包：`platformer-3d-windows-x64-20261203-a2r-2b796b69.zip`（`23,942,398` B，`sha256: d5ce837bac286787ef22bba4310ee0285362707d1f6b6ae5e1250fc7d04fb517`，27+1 清单文件，`execution_backend: a2r`）
- **G3-01..08 原生 A2R Oracle 与 6 源变异**：
  - `platformer3d_runtime` 全套（`GAME3D_A2R_MODULES`，`--test-threads=1`）：**13/13 PASS**（61.48s），覆盖 `win_route_three_coins_goal_fresh_enter_and_pcm`（3 币+终点胜与 PCM16 逐样本对账）、`hazard_fail_route_and_freeze`、`early_goal_does_not_win`、`single_jump_only_trajectory`、`churn_20_rounds_owner_release`（20 局 Enter 新局保持 `backend=a2r`）、`damaged_consumption_recovery`、`save_reopen_saveas_roundtrip`、`ac_broken_texture_is_refused_by_name`（GLB 外置 `Textures/colormap.png` 缺/篡改拒收与恢复）、`ac_misrouted_camera_diverges_from_base_route`（3D 轨道拖动偏离验证）等。
  - 6/6 源变异经三步重生（`node2d-lower -> resource_meta -> node2d-lower --resources`）+ `--a2r-play-build` + `mutation_probe` 全过：`gravity30`（`527ef2bf7f524ddb`）、`speed6`（`81305022ec29b2fa`）、`winatfirst`（`f08d9a17b01cbe15`）、`nodespawn`（`e11149ed2d5c412f`）、`wronghud`（`1ea757c54878e6ae`）、`extrawrite`（`bb1958b1bc74112e`）。
- **仓外发行验证（`verify_game_release.py --controls --qa-chain --play-win`）**：
  - 环境归因记录：早先因外部会话 6 个 `rustc.exe` 并行编译致 `qa-chain` 触发 `auto-Pause: display gap >250ms`、以及一次 ToDesk Virtual Audio 虚拟设备瞬断（`audio_fault: The requested device is no longer available`）；重放后单次全项全绿（`VERIFY PASS`）。
  - `structural`：PASS（`execution_backend=a2r`，`a2r_runtime.world_abi=a2r.world/1`，`entry_count=102`，`module_bytes=448000`，0 处 `world.a2rmod.dll` 路径泄漏）
  - `controls`：隔离启动 PASS（0.93s）、`中文 目录` PASS（0.93s）、只读根 PASS、10/10 负控具名拒收（含 `corrupt-a2r-dll`、`corrupt-a2r-receipt`、`missing-a2r-dir`）、双修复重启 PASS
  - `qa_chain`：PASS（`behavior_backend=a2r`，`ac_world_abi=a2r.world/1`，`ac_module_sha256=ec884e3d874b51f8c8d19dd11b5e608db5ca14df56450a34e15c716d78fce12e`，44100 Hz / 473 回调 / 21981 非零样本 / peak 0.4378 / `run 2` / 轨道拖动与滚轮缩放）
  - `play_win`：首轮 PASS（`eps=0.025`，`start_seconds=1.0`，`exit_code=0`，`backend_ac=true`，`probe_digit=["3","3","3"] -> fresh_digit=["0","0","0"]`，`frozen=true`，`hud_won=true`，`fresh_reset=true`）

2026-12-03 **stage: review & merge（T-04 独立复审 PASS，T-05 合入归档）**：
- T-04 独立复审（`research` 子代理 `a8269e6f-8923-458d-b9c7-79b09b73ef4f`）：**`outcome: pass`**（0 `[BLOCKING]`，0 `[NON-BLOCKING]`）。
- T-05 合入：`auto-ui` master `5c55de8fba3bde5efc8e3c65f37984cede2ec5b6`、`age-examples` master `b97e60297c97fc59073ed2518fc245f3662a5929`、`auto-lang` master（仅更新 `docs/specs/ace-migration/m2-age.md` §25 与本计划归档）。

## 10. 待澄清事项

由 T-01 核实原用例位置、实际依赖接口与待冻结的生产入口。
