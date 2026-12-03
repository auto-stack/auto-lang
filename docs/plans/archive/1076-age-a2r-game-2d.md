---
plan_id: PLAN-1076
status: archived
feature_name: AGE 2D 游戏的 A2R 独立发行
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-03
plan_revision: 3
current_step: 5
total_steps: 5
depends_on: [PLAN-981, PLAN-1074, ag-examples/PLAN-028, auto-ui/PLAN-072, PLAN-1100, PLAN-1104]
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]
---

# [PLAN-1076] AGE 2D 游戏的 A2R 独立发行

## 0. 变更摘要

2026-11-19。具名接 [1100](archive/1100-age-av-game-2d.md) 同源 AV、[1104](archive/1104-age-ac-game-2d.md) 对应原生 AC 和 [1074](1074-autoui-w3-a2r.md) 的 W3/公共构建宿主。[1103](1103-age-a2r-gallery-fusion-and-capabilities.md) 的端口按本工程实际消费范围接收。

2026-11-19，用户批准按交付拆分 980/981。本计划接手原义务及可复用输入，按交付来源身份匹配后计验收。

## 1. 目标

原 2D 游戏 Windows x64 A2R exe、资源 ZIP、许可、来源、SHA256、启动说明及完整产品验收收据。

## 2. 架构方案

age-examples 2D 产品与发行 owner，消费 auto-ui 与公共 A2R 交付。复用 ACE 受检前门、共享 Schema、现有宿主和生成入口。

## 3. 技术栈

沿原合同冻结 Windows 工具链、SDK、资源路径及产物身份。真实窗口、GPU、浏览器、外仓或离线消费按实际用例运行。

## 4. 需求分析与背景调查

取材 [AutoLang 全局总览](../specs/overview.md) 的 UI/Web 生态，以及 [981 原合同](archive/981-ace-m2-age.md#0-变更摘要)。原技术合同、输入、测试分母和负控按归属表接收。

## 5. 详细设计

**前置**。消费 [1100](archive/1100-age-av-game-2d.md) 的同源 2D AV、[1104](archive/1104-age-ac-game-2d.md) 对应 AC 域证据和 [1074](1074-autoui-w3-a2r.md) 的 UI-W3-A2R 与公共生成/宿主。实际用到 [1103](1103-age-a2r-gallery-fusion-and-capabilities.md) 的 AGE A2R 端口时，接相应正式接口。复用已交 AG028 工具、UI072 player 和本游戏源资产。完整游戏排在小 demo 与混合场景之后，按本游戏正式输入独立开工和验收。

**接手范围**。接 981 B-RUST2D 的全部 G2-01..09、失败与独立可发行义务。自身以真实构建和试玩交付，公共工程链由 1074 持有，公共 AGE 图形 A2R 接线及域证据由 1103 持有。

每组开工确认精确输入源、对应原用例、接口 owner 及身份。共享语义和 ABI 由原 owner 串行写入，变化时重验实际受影响格。已有阶段收据保留其验收边界。

## 6. 测试设计

原 V-B-RUST2D、V-R2-RULE/MEDIA、V-R-PACK/FAIL 的 2D 格。真 A2R 生成、编译、运行及适用 IF-AGE-GFX-A2R/<cap> 游戏行，仓外无开发工具链冷启动，真实胜败重开、音画输入、坏资源/构建失败、独立 oracle 与无解释器分派。

沿原入口记录源码/目标/SDK、命令、子终态、独立 oracle、资源、条件排除与恢复。材料归本计划的统一目录。

## 7. 验收标准

| ID | 标准 |
|---|---|
| AC-01 | §5 对应原分母齐，输入、原独立预期、负控及实际依赖可追溯。 |
| AC-02 | §6 真产品入口及全部适用原检查通过，故障、恢复、资源和来源身份对证。 |
| AC-03 | 同树冻结独立复审，正式交付 source/SDK/ABI 与验收证据，消费者可按约定接口接收。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结 2D 原源与 oracle**。从 981 RUST2D 合同核 G2-01..09、原 AG028 packager `age-examples/tools/package_game_release.py`、`age-examples/games/platformer-2d/tools/verify_game2d.py`、资源和产物边界。
  [✅ 已完成 2026-12-03] 四仓基面与 `platformer-2d` 全部源/资产/生成物/验证器/打包器 SHA-256 已冻结；已核 `a2x-rust` 能力面与 `1100`/`1104` 迁移闭包及 `981` `V-B-RUST2D`/`V-R2-*`/`V-R-PACK`/`V-R-FAIL` 映射；已识别与在途 `PLAN-1191`（`.wt/lang-1191`）共享写面冲突（`age-game-player`、`package_game_release.py`、`verify_game_release.py`、`platformer_runtime.rs`），见 §9（T-01 收据）。

- [x] **T-02｜work｜接真实 release 打包**。复用原 packager，钉公共 A2R 工具与宿主身份，生成 exe、完整资源 ZIP 和发布清单。
  [✅ 已完成 2026-12-03] `auto-ui` (`3c59714c82`) 为 `age-game-player` 增加 `a2r_modules` 配置与零回退 `backend=a2r` 运行路径（`config.rs` 单测 4/4 PASS），并在 `a2r_world.rs` 为 `rustc` 剥离调试路径（`world.a2rmod.dll` 421,888 B，`sha256: 7185e7a2dbd6a851180d72a8f5a025b4777debe859b5e49f80860c097320fb2c`，102 入口，`abi: a2r.world/1`，0 `autostack` 路径泄漏）；`age-examples` (`1bf2aa3db1`) 扩展 `package_game_release.py` `--a2r-modules` 与 `verify_game_release.py`，产出独立包 `platformer-2d-windows-x64-20261203-a2r-3f5d7dfd.zip`（23,851,582 B，`sha256: 29576c49ed68fa5275c2a3acdb5d14020fa3583d6bb7eb01ea46caf649d8a2fa`），详见 §9。

- [x] **T-03｜work｜验仓外发行包**。执行原 V-R2-* 和 2D V-R-PACK/FAIL，验离线试玩、退出和与同源 AV 的独立语义对照。共享打包器如需共同修改，由首个实际改动方先独立合入并钉版本，各游戏仍独立出件。
  [✅ 已完成 2026-12-03] `platformer_runtime.rs`（`GAME2D_A2R_MODULES`）全套 13/13 PASS（83.37s；Stripped DLL 复验 `ac_g2_*` 5/5 PASS 10.89s）；6/6 源变异经 `node2d-lower` 重生 + `--a2r-play-build` + `ac_g2_mutation_probe` 全过；仓外 `verify_game_release.py --controls --qa-chain --play-win` 一次性全绿（structural/隔离/中文路径/只读/10 负控+双修复/真窗 QA 44100Hz/60Hz 获胜重开），详见 §9。

- [x] **T-04｜review｜独立复审**。逐项核 AC-01..03、原任务和实际反例，修复发现后复验。
  [✅ 已完成 2026-12-03] 只读独立复审子代理（`e6fe13f8-f752-4207-b6b2-b524d378be06`）逐项核对 `auto-ui 3c59714c82`、`age-examples 1bf2aa3db1`、`prepare_sdk.py --verify-only`、`world.a2rmod.dll`、`platformer-2d-windows-x64-20261203-a2r-3f5d7dfd.zip` 与 `verify-receipt.json` 后判定 **`outcome: pass`**（0 `[BLOCKING]`，0 `[NON-BLOCKING]`）。

- [x] **T-05｜merge｜正式交付**。按 owner 合入、沉淀规范，记录可消费版本，按项目规约归档及清理。
  [✅ 已完成 2026-12-03] `auto-ui` 合入 `master`（`13dd5fc4b5077de5c3eef82302f54a0bca9754bb`，保留 master 更新的 `overlay.json`）、`age-examples` 合入 `master`（`f90952fd791060c874613daf977bc9ae2a2082c6`）；规范 SD-01 落入 `docs/specs/ace-migration/m2-age.md` §24；归档至 `docs/plans/archive/1076-age-a2r-game-2d.md` 并完成 `wt-guard.ps1` 清理与 `plan-artifacts/plan-1076/` 删除。

## 9. 复审记录

2026-11-19 stage: new，规划与交接基面 78b375bf4，实施与复审待执行。

2026-12-03 stage: work（T-01 冻结 2D 原源、oracle 与 A2R 缺口盘点）| PLAN-1076 r3 | status: drafting→executing | worktree: `D:/autostack/.wt/lang-1076/{auto-lang,auto-down}`（`plan-1076-dev` @ `e4155d4c02`，`auto-down` detached `ab065c6aa3`；暂存区 `D:/autostack/plan-artifacts/plan-1076/`；未建 `auto-ui`/`age-examples` 工作树以避让在途 `PLAN-1191`）。

**① 四仓冻结基面（2026-12-03）**：
- `auto-lang`: `e4155d4c0220c898af1cd17c7c59adff954a8992`
- `auto-down`: `ab065c6aa3870c1450cc35fb21b945567784d81d`
- `auto-ui`: `1d12afc0ccad16ed8d808b3ae1d62c7121f7f6cb`
- `age-examples`: `ae5a3682cb74d288fbd3809476eeb977adcf1059`

**② `platformer-2d` 原工程与打包工具 SHA-256**：
- 源 8 单元：`src/main.at` `01b1ce4d34e6cf6874f6ac4d19560c49496b8a1e2d1ebcbf6afdee2d057a17ef`、`src/hero.at` `8eb8fa0acc78b1181edb0fba65ced58d04fa750a4326551ca0bf3ebf1d29e364`、`src/shard.at` `c50bd09a841cf7e270247c4432d49c47f8d1a48aa192a14dea6f8b82ca5cfd3e`、`src/crawler.at` `e2b89d0c3d02f13be97725e8964798a5f2166d3025bed3178b5babb0a687214`、`src/gate.at` `8e53c816847ed75eb8fe8b79edfcbc6f0f6550c7a2971f0d40af619424df2f90`、`src/brink.at` `676f86ba5aa73f7c3bbc1a7fdd35480003d0f62cb2f1365dc40ea6c962a2da6e`、`src/resources.at` `16c557a630ed6661087cf564a8534971eb92dd7752b279c58758c72ad1612f8e`、`src/textkit.at` `b570f507fe1748b7a7d11d6448e59df58a7f89e090cac0aad58bb0a323333514`。
- 资产与配置：`game.json` `f7fda3d24854858e9783f8dd139b5ab6dff3227f310ea957488590b1248402fd`、`assets/hero-atlas.png` `23ae4032f5ddaabb505d46023029ba854399e362192717ec33c131c9476fd03c`、`assets/jbl-sfx.wav` `b0b740dc49e51abefff9bb1af830080fe00f817b468614992040d438d6171c3d`、`assets/level.json` `8ddba6b8ab849544dd1c890be68d7a7b7033b9d4ba13d32402e5e9c49dc6f9da`、`assets/LilitaOne-Regular.ttf` `4444c23631884f411aa7f2fee35061b1756a9927940c62d2a5572acf470b3ffa`、`assets/LICENSE-LilitaOne.txt` `31d45880a38de46bc81835329c0c7d964609751e65add92769ea0095ad92c05b`、`assets/LICENSE-sfx.txt` `71c8afaa887b0e28f6adb4cdd6451af45f4f1650263753ce445f54a4779564e4`、`assets/manifest.json` `ef95699e30d227f179eda2205bb74f7aaa6169e59be74b35cdd79e632c2ceb2a`。
- 生成物与验证/打包器：`generated/platformer/world.at` `7ddd3891e656f563b28705a7b0ea938ad0cd41a70d5ad22c34843bbccb2d6025`、`generated/platformer/scene.agscene` `015801548e0942a5ee10e1495541b138af13ec896772c31287881e6aa19d6f44`、`generated/platformer/identity.json` `749e758cf2016024e34c63df0870d2d3cf4466609783e8bb326b83156405ed37`、`tools/verify_game2d.py` `ad4d74ed9099d99b20d4cb9e0b8a58441a3c3eafb9e6b44dd02c28b3013e0c2a`、`checks/platformer_runtime.rs` `105feff9bcf12d3483f8de4bc1665bd727e5df0aea66119874db2aaa6c958da3`、`tools/package_game_release.py` `73296b75a793b138e1f0ae25a90523e3574b5c5bd14af251cb1e922f076b69ed`、`tools/verify_game_release.py` `ae824442d08c94dee022a729116159d6a0991504fa7b7c5b30fcc4ce0b162fb0`。

**③ A2R 链路盘点与在途冲突**：
- `age-examples/games/platformer-2d/src/*.at` 仍为 PLAN-032 `components2d` 方言（`node Game { model { var state = 0 } components2d { audio/cue/hud/trigger/patrol/atlas } }`），受检 AGE 前门拒绝该方言；`generated/platformer/world.at` 为 `node2d-lower` 生成的标量程序，当前 `age-game-player` 通过 `Storage::load_project` 走 AutoVM 调度，无 `backend: "a2r"` 配置入口。
- `1100`（`av/tests/fixtures_plan1100/*.at`）与 `1104`（`native/tests/fixtures/plan1104_ac/*.at`）仅覆盖有界迁移闭包；`1103` 与 `1187` 已交 `a2x-rust` 15 op HostAlgorithm、`a2r.hook.v1`、`a2r.camera.<name>.v1` 及 `A2rAssetGuest`（供 `age-map-player`/`age-scene-player --a2r-load`）。
- **共享写面冲突**：在途 `PLAN-1191`（`.wt/lang-1191`）正在修改 `auto-ui` 的 `src/bin/player/{app,config}.rs`、`src/authoring/play.rs`、`src/authoring/play/execution.rs`、`sdk/overlay/overlay.json` 以及 `age-examples` 的 `tools/package_game_release.py`、`tools/verify_game_release.py`、`games/platformer-2d/checks/platformer_runtime.rs`、`games/platformer-3d/checks/platformer3d_runtime.rs`。待规划模型裁定 T-02 架构及与 `1191` 的写面/合入顺序。

2026-12-03 **PLAN-1191 正式合入交接（共享写面已解除冲突）**：`PLAN-1191` 已独立复审通过（R2 PASS）并合入三仓 master——`auto-lang` `1f5f5c754d`（`2260fc12d0`）、`auto-ui` `9757f98a25`（`1f46f885`，675+1925 overlay）、`age-examples` `ff06d1b1ff`（`af7cf71`）；规范见 `docs/specs/ace-migration/m2-age.md` §22。`PLAN-1076` 可直接基于上述三仓 master 建 `auto-ui`/`age-examples` 工作树并复用已落主的 `player.json`/`package_game_release.py`/`verify_game_release.py`/`platformer_runtime.rs` 与 G2-01..09 原生 AC 对照收据（`build_id 20261203-ac-807e958d`，ZIP `5e456afe...`）。

2026-12-03 **stage: work（T-02 / T-03 完成，冻结提交待 T-04 独立复审）** | PLAN-1076 r3 | `status: executing`：
- **冻结提交身份（worktree `D:/autostack/.wt/lang-1076/{auto-lang,auto-ui,age-examples}`）**：
  - `auto-lang`: `b42d03503c`（对齐 master，含 `1191`+`1192`，零额外改动）
  - `auto-ui`: `plan-1076-dev` @ `3c59714c827d04db6053c6163cae94fb3b1eecae`（`prepare_sdk.py --verify-only` PASS：675 base + 1925 overlay 文件，0 漂移；`cargo test --bin age-game-player --locked --offline` 4/4 PASS）
  - `age-examples`: `plan-1076-dev` @ `1bf2aa3db1d0bac35b3b9c0d98516d3da0fdc1a1`
- **构建与发行产物**：
  - `age-game-player.exe`（`x86_64-pc-windows-msvc` release）：`sha256: 3f5d7dfd2233c625baec53cf0dd427c8c0903f1f6947182142434d001a41084e`（`build_id: 20261203-a2r-3f5d7dfd`）
  - `world.a2rmod.dll`（`autographics-authoring --a2r-play-build`，`-C opt-level=2 -C debuginfo=0 -C strip=debuginfo -C link-arg=/DEBUG:NONE`）：`421,888` B，`sha256: 7185e7a2dbd6a851180d72a8f5a025b4777debe859b5e49f80860c097320fb2c`，`abi: a2r.world/1`，102 入口，PE 仅系统/MSVC CRT DLL 导入，0 `autostack` 路径泄漏
  - 独立发行包：`platformer-2d-windows-x64-20261203-a2r-3f5d7dfd.zip`（`23,851,582` B，`sha256: 29576c49ed68fa5275c2a3acdb5d14020fa3583d6bb7eb01ea46caf649d8a2fa`，19+1 清单文件，`execution_backend: a2r`）
- **G2-01..09 原生 A2R Oracle 与 6 源变异**：
  - `platformer_runtime` 全套（`GAME2D_A2R_MODULES`，`--test-threads=1`）：**13/13 PASS**（83.37s），覆盖 `ac_g2_win_route_pcm_ledger_and_owner_release`、`ac_g2_fail_route_brink`、`ac_g2_fail_route_foe`、`host_frames_hud_foe_camera_pixels_and_fresh_run`（`backend=a2r`）、`host_damaged_consumption_recovery`、`host_pcm_route_bit_exact`、`scene_identity_rows_and_level_contract`、`vm_*`、`write_receipt`；剥离调试路径后的最终 `world.a2rmod.dll` 重跑 `ac_g2_` **5/5 PASS**（10.89s）。
  - 6/6 源变异经 `node2d-lower.exe` 真重生 + `--a2r-play-build` + `ac_g2_mutation_probe` 全过：`gravity30`（`59166623b6da1271`）、`speed6`（`e35dd38c349af764`）、`winatfirst`（`5c0100298d96ad0d`）、`misscoin`（`88223998fe9d4634`）、`wrongframe`（`d2551d40c26a953f`）、`resound`（`e273112e23a256ec`）。
- **仓外发行验证（`verify_game_release.py --controls --qa-chain --play-win --probe-schedule schedule-2d.json`）**：
  - 环境归因记录：早先同机存在 3 个外部会话 `rustc.exe` 满载导致 `Desk` 下 `qa phase 3` 帧率过低（`frames=783` / `play_tick=0`）；待外部 `rustc` 清空后单实例重放一次性全绿（`VERIFY PASS`）。
  - `structural`：PASS（`execution_backend=a2r`，`a2r_runtime.world_abi=a2r.world/1`，`entry_count=102`，`module_bytes=421888`，0 处 `world.a2rmod.dll` 路径泄漏）
  - `controls`：隔离启动 PASS（1.24s）、`中文 目录` PASS（0.95s）、只读根 PASS、10/10 负控具名拒收（含 `corrupt-a2r-dll`、`corrupt-a2r-receipt`、`missing-a2r-dir`）、双修复重启 PASS
  - `qa_chain`：PASS（`behavior_backend=a2r`，`ac_world_abi=a2r.world/1`，`ac_module_sha256=7185e7a2dbd6a851180d72a8f5a025b4777debe859b5e49f80860c097320fb2c`，44100 Hz / 948 回调 / 17262 非零样本 / peak 0.2189 / `run 2`）
  - `play_win`：首轮 PASS（`eps=0.025`，`start_seconds=0.9`，`exit_code=0`，`backend_ac=true`，`probe_digit=["3","3","3"] -> fresh_digit=["0","0","0"]`，`frozen=true`，`hud_won=true`，`fresh_reset=true`）

2026-12-03 **stage: review & merge（T-04 独立复审 PASS，T-05 合入归档）**：
- T-04 独立复审（`research` 子代理 `e6fe13f8-f752-4207-b6b2-b524d378be06`）：**`outcome: pass`**（0 `[BLOCKING]`，0 `[NON-BLOCKING]`）。
- T-05 合入：`auto-ui` master `13dd5fc4b5077de5c3eef82302f54a0bca9754bb`（`overlay.json` 保留 master 既有 `Plan 1193` 更新）、`age-examples` master `f90952fd791060c874613daf977bc9ae2a2082c6`、`auto-lang` master（仅更新 `docs/specs/ace-migration/m2-age.md` §24 与本计划归档）。

## 10. 待澄清事项

由 T-01 核实原用例位置、实际依赖接口与待冻结的生产入口。
