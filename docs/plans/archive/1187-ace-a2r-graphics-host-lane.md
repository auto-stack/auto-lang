---
plan_id: PLAN-1187
status: archived
feature_name: ace-a2r-graphics-host-lane
author: []
created_at: 2026-12-02
updated_at: 2026-12-02
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-age.md]
touched_goals: []
affects: [ace-a2r, age-graphics]
current_step: 6
total_steps: 6
plan_revision: r1
---

# [PLAN-1187] ACE A2R Graphics Host Lane (MAP/ASSET/PBR/CLIP)

## 变更摘要

Split D-1103-03 out of PLAN-1103: deliver the A2R AGE graphics host/guest lane
and the four capability player arms/oracles. See design 71.

## 目标

- HostAlgorithm 16 op 全部可发射（含端口 record 与必要字符串参数）。
- A2R 组件事件模块导出 graphics hook 与 camera 入口。
- A2R tilemap/scene guest 提供 camera/map_files/tick/update_module 等价语义。
- `age-map-player`/`age-scene-player --a2r-load` 跑 Plan 099–102 原 oracle 与负控。

## 架构方案

见 `docs/design/71-a2r-graphics-host-lane.md`：A2R world/asset 模块静态状态 +
host-table 服务调用；guest 复用 `AgeSession` 业务，图形 hook 走 A2R 导出。

## 需求分析与背景调查

- 授权记录：用户通过 `/goal 完成计划1187` 授权端到端交付（worktree 建组、实现、独立复审、受限修复、merge、Spec 落盘、归档与清理）。
- 工作树与基面：`D:/autostack/.wt/lang-1187/{auto-lang, auto-down, auto-ui}`；`auto-lang` 分支 `plan-1187-dev`（base `6fafd595ab`）、`auto-down` detached@`ab065c6`、`auto-ui` 分支 `plan-1187-dev`（base `bead68c4`）；暂存区 `D:/autostack/plan-artifacts/plan-1187/`。
- 基础面已随 PLAN-1103 落地（auto-lang `da89db4ad4`/`d81d0aacd2`/`10fe3bea0b`、
  auto-ui `206a9b5d`/`449b635b`）：HostAlgorithm lowering、`a2x_age_host_call`、端口
  record、CPU `query2d.sweep` 对拍、`a2r.hook.v1` 导出与 `A2rAssetGuest::call_hook`。
  本计划的 T-01/T-02 部分消费这些基础，不重复实现。
- 仍缺：camera 导出/求值、map_files admission、tick/update_module、玩家臂。
- AC 参考：`AcAssetGuest` 的 camera/map_files/tick/candidate；A2C `acmod` hook。

## 详细设计

1. `RExpr::AgeHost` 覆盖 16 op；str 参数编码与结果字段。
2. `assemble_event_program_module_with_exports` 发 hook/camera 包装。
3. `A2rAssetModule::build_with_exports` + `A2rAssetGuest` guest 方法。
4. tilemap/scene A2R prepare/mount/tick/stop 分支。
5. players `--a2r-load` 与报告 backend=a2r。
6. Plan 099–102 oracle + 负控 A2R 实跑。

## 测试设计

- a2x-rust host-lane 单测/CPU 对拍（已有 sweep 基线，扩 segment/input/render2d）。
- `age-map-player --a2r-load` MAP oracle；`age-scene-player --a2r-load` ASSET/PBR/CLIP。
- 负控：错模块、坏资源、stale generation、tick budget。

## 验收标准

- 四能力原 oracle 在 A2R 真窗口/GPU 全绿，报告 backend=a2r。
- 无 AC 结果冒充；未支持 op 具名拒。
- 更新 m2-age §A2R graphics host lane 与 IF-AGE-GFX-A2R/{MAP,ASSET,PBR,CLIP}。

## 执行步骤

- [x] T-01 16 op lowering + record/str 通道 — `auto-lang@a3601409d2`：`rt.rs`/`print.rs`/`lower.rs`/`lower_coll.rs` 支持全部 15 HostAlgorithm op（含 `str` 参数与 `Cast2D`/`Sweep2D` record）+ `map2d.load`/`scene3d.load` HostIdentity 桥；未支持 `image2d.png` 具名拒；`plan1187_a2r_gfx_host` 4 日常 + 15-op CPU 对拍（`value=42 calls=15 hero=true atlas=true`，0.459s）通过。
- [x] T-02 hook/camera exports + build_with_exports — `auto-lang@a3601409d2` + `auto-ui@8e982c99`：`assemble_event_program_module_with_exports` 导出 `a2r.hook.v1` + `a2r.camera.<name>.v1` + `TypeWord::Int|I32` scene read + `float` seed + `gfx_symbols()` host-identity 桥；`A2rAssetModule::build_with_exports` 接通。
- [x] T-03 A2rAssetGuest camera/map_files/tick/update_module — `auto-ui@8e982c99`：`A2rHostFrame` 对齐 `args[8]/results[32]/result_count` 且 `a2r_call` 分流 `GraphicsFrame`；唯一 DLL 副本隔离 per-DLL static；`camera`/`map_files`/`scene_files`/`run_graphics_hook`/`dispatch_message`/`tick_with`/`reopen`/`replace_module` 落地。
- [x] T-04 tilemap/scene A2R prepare/mount/tick/stop — `auto-ui@8e982c99`：`PreparedTileMap::prepare_a2r`、`TileMapScene` A2R tick/update_module/stop 与 `PreparedSceneAsset::{prepare_a2r*,load_a2r}`、`SceneAssetSession` A2R prepare_reload/publish_reload/send/update_module/close 落地。
- [x] T-05 players --a2r-load + 报告 — `auto-ui@8e982c99`：`age-map-player` 与 `age-scene-player` 增加 `--a2r-modules`/`--a2r-load` 并输出 `backend=a2r module_sha256=<sha>`。
- [x] T-06 Plan 099–102 oracle/负控实跑与证据 — `auto-ui@8e982c99` + `auto-lang@d239970bf6`：`tests/plan1187_a2r_capabilities.rs` 6 日常 + 1 显式 `update_module` 集成全绿（每用例 1.36s–6.51s ≤10s）；原有 `plan099..102` + `plan1103_a2r_asset` 19/19 回归全绿；`m2-age.md` §21 与 `IF-AGE-GFX-A2R/{MAP,ASSET,PBR,CLIP}` 已更新。

## 验证记录与耗时表（Work 阶段）

资源占用核查：执行编译/测试前经 PowerShell `Win32_Process` 检查，首次见 `ui-143` 与 `plan058_t04` 活跃，先完成了 `auto-ui` 代码编辑；复查 0 竞争进程后单实例顺序执行测试，零资源等待死锁。

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `auto-lang` `ace-a2x-rust` 全部日常测试（含 `plan1187_a2r_gfx_host`、`plan1103_age_module`） | PASS: 30 passed, 0 failed, 4 ignored（显式 rustc lane） | 含增量编译 | — | 0.30s（测试体） | <0.05s | 34.255s |
| `auto-lang` `ace-a2x-rust --test plan1187_a2r_gfx_host p1187_gfx_host_lane_cpu_all_15_ops --ignored` | PASS: 1 passed, 0 failed（显式 CPU 对拍） | 复用已编译 | — | 0.459s | 含临时目录清理 | 0.459s |
| `auto-lang` `ace-a2x-worker --test conformance p981_gfx` | PASS: 5 passed, 0 failed | 含增量编译 | — | <0.10s | — | 含于首跑 |
| `auto-ui` pre-test build stage `p1187_prepare_prebuilt_modules --ignored` | PASS: 1 passed（产出 6 个 A2R cdylib 模块至 `plan-artifacts/plan-1187/modules`） | 3.417s（测试二进制） | — | 2.29s | — | 5.707s |
| `auto-ui` `plan1187_a2r_capabilities` 6 条日常用例（零 rustc，消费预构建模块） | PASS: 6 passed, 0 failed, 2 ignored（pre-build / live rebuild） | 3.417s（已预编） | — | 17.342s（6 条顺序合计） | 每例自动清理 | 20.759s |
| `auto-ui` `p1187_a2r_update_module_rebuild_and_rollback --ignored` | PASS: 1 passed, 0 failed（显式热更新集成） | 复用 | — | 3.473s | 自动清理 | 3.473s |
| `auto-ui` 既有回归 `plan099_map`+`plan100_asset`+`plan101_pbr`+`plan102_clip`+`plan1103_a2r_asset` | PASS: 19 passed (4+6+3+4+2), 0 failed | 含增量编译 | — | 13.04s | 自动清理 | 18.943s |

新增用例行为与 ≤10s 门禁表（均使用 dev/debug 剖面）：

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-a2x-rust::plan1187_a2r_gfx_host::p1187_all_15_host_algorithm_ops_lower_with_typed_args_and_str_channel` | 全部 15 个 HostAlgorithm op lowering、`a2x_age_arg_str` 字符串实参编码与 `Cast2D`/`Sweep2D` 端口 record 构造 | dev/test | 0.215s | PASS (<=10s) |
| `ace-a2x-rust::plan1187_a2r_gfx_host::p1187_unsupported_image2d_png_is_named_rejected` | 未支持 op `age.image2d.png.v1` 具名拒绝负控 | dev/test | 0.211s | PASS (<=10s) |
| `ace-a2x-rust::plan1187_a2r_gfx_host::p1187_tilemap_with_list_hook_and_camera_exports_assembles` | 含 `List<int>` 集合车道 + `map2d.load` 桥 + `a2r.hook.v1` + `a2r.camera.x.v1` 导出与缺失 hook/camera 具名拒 | dev/test | 0.218s | PASS (<=10s) |
| `ace-a2x-rust::plan1187_a2r_gfx_host::p1187_clip_module_assembles_float_seed_int_scene_and_scene3d_bridge` | `scene3d.load` 桥、`seek_serial` `TypeWord::I32` 场景读、`clip` str 场景读与 `float` 种子导出 | dev/test | 0.224s | PASS (<=10s) |
| `ace-a2x-rust::plan1187_a2r_gfx_host::p1187_gfx_host_lane_cpu_all_15_ops` (ignored CPU lane) | 真实 `rustc` 编译并运行全部 15 op 对拍 mock host table（`value=42 calls=15 hero=true atlas=true`） | dev/rustc | 0.459s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_map_a2r_precompiled_camera_tick_hook_and_negatives` | Plan 099 MAP A2R 相机、tick、GPU 像素、hook 28-credit 墙体查询、33-credit 超预算/错 hook/坏资源/预构建编辑负控 | dev/test | 1.644s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_asset_a2r_precompiled_gpu_pixels_stale_and_bad_resource` | Plan 100 ASSET A2R 5 点 GPU 像素、4 实例/2 网格/1 贴图、缺 `green.png` 负控、stale candidate 拒与 pin 释放 | dev/test | 1.360s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_pbr_a2r_precompiled_srgb_oracle_reject_rollback_and_stale` | Plan 101 PBR A2R sRGB 闭式物理 oracle、`Boost`/`Glow`、`Reject` 拒且原子回滚、stale candidate 与跨 device 拒 | dev/test | 1.790s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_clip_a2r_precompiled_pose_clock_reject_and_bad_asset` | Plan 102 CLIP A2R 全动画轨迹与红三角栅格 oracle、`Reject`/NaN/缺 `actor.bin`/篡改被冻结清单拒/stale/closed 负控 | dev/test | 1.434s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_map_player_a2r_load_native_window_and_negative` | `age-map-player --a2r-load` 真 wgpu 窗口 20 轮 60 presentations（plain + hooked，`backend=a2r module_sha256=...`）+ 错模块拒 | dev/test | 4.608s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_scene_player_a2r_load_asset_pbr_clip_and_negative` | `age-scene-player --a2r-load` ASSET/PBR/CLIP PNG 逐字节 SHA-256 对拍 AV（`backend=a2r module_sha256=...`）+ PBR Reject 负控 | dev/test | 6.506s | PASS (<=10s) |
| `autographics-auto-driver::plan1187_a2r_capabilities::p1187_a2r_update_module_rebuild_and_rollback` (ignored integration) | MAP/PBR/CLIP `update_module` 坏编辑保旧帧 + 好编辑模块重建并重放历史生效 | dev/test | 3.473s | PASS (<=10s) |

## 复审记录

- `stage: work | plan_id: PLAN-1187 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1187/{auto-lang,auto-ui} | branch: plan-1187-dev | base_commit: auto-lang@6fafd595ab, auto-ui@bead68c4 | code_commit: auto-lang@d239970bf6 (code a3601409d2), auto-ui@8e982c99 | dependency_revisions: auto-down@ab065c6 | task_ids: T-01..T-06 | evidence: ace-a2x-rust 30/30 + 15-op CPU 0.459s + ace-a2x-worker p981_gfx 5/5 + plan1187_a2r_capabilities 6 daily + 1 live-rebuild integration (all <=6.51s) + existing plan099..102/1103_a2r 19/19 | blockers: none | next_responsible_role: review`
- `stage: goal | plan_id: PLAN-1187 | plan_revision: r1 | round: 1 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1187/{auto-lang,auto-ui} | commit: auto-lang@d239970bf6, auto-ui@8e982c99 | next: review`
- `stage: review | review_scope: final | reviewer_identity/limitations: independent fresh-context subagent (read-only) | plan_id: PLAN-1187 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1187/{auto-lang,auto-ui} | branch: plan-1187-dev | reviewed_commit: auto-lang@d239970bf6, auto-ui@8e982c99 | base_commit: auto-lang@6fafd595ab, auto-ui@bead68c4 | dependency_revisions: auto-down@ab065c6 | spec_inputs: docs/specs/ace-migration/m2-age.md (§18 pointer + §21 IF-AGE-GFX-A2R/{MAP,ASSET,PBR,CLIP}) | acceptance_results: AC-1=pass, AC-2=pass, AC-3=pass, T-01..T-06=pass, test-discipline=pass (max 6.504s <=10s, zero daily rustc, dev profile) | pending_closeout_gates: merge-owned frozen affected group check, fast-forward/merge to master in auto-lang & auto-ui, wt-guard + worktree/branch/group cleanup, plan-artifacts/plan-1187 deletion & archive | findings: 0 blocking; 4 nonblocking (F-01 lower.rs scalar str-view temp free accounting, F-02 module.rs hook suffix preference, F-03 a2r_asset.rs pre-Self DLL copy cleanup on load failure, F-04 plan text '16 op' vs actual 15 HostAlgorithm ops & post-merge prebuild note) | evidence: independent replay ace-a2x-rust plan1187 4/4 (0.287s; per-case 0.202-0.231s) + CPU 15-op 1/1 (0.468s) + ace-a2x-worker p981_gfx 11/11 (50.692s incl. compile, 2.84s test) + auto-ui plan1187_a2r_capabilities 6/6 (13.686s; per-case 1.386-6.504s) + live-rebuild 1/1 (5.013s) + overlay 1836/1836 SHA-256 exact match + wt-guard clean | next: merge`
- `stage: goal | plan_id: PLAN-1187 | plan_revision: r1 | round: 2 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1187/{auto-lang,auto-ui} | commit: auto-lang@d239970bf6, auto-ui@8e982c99 | next: merge`
- `stage: merge | plan_id: PLAN-1187 | plan_revision: r1 | outcome: pass | completion_kind: delivered`
  - `prepared`: reviewed baseline auto-lang@d239970bf6 / auto-ui@aeff90f6（aeff90f6 仅把 `overlay.json` source stamp 对齐 rebase 后的 auto-lang，`files` 哈希零变化，实现/依赖未变）；master 前移仅为簿记（auto-lang `4519c99ff5` PLAN-984 计划文件；auto-ui `823202e2` PLAN-143，与 driver 零交集）。
  - `landed`: rebase 后 `git range-diff` 全等（auto-lang `a3601409d2→5f8fc54e89`、`d239970bf6→8653d3f711`；auto-ui `8e982c99→62823bf1`、`aeff90f6→ad9f4d4a`）；`git merge --ff-only` 无 merge commit。delivery commit：**auto-lang `8653d3f711`**、**auto-ui `ad9f4d4a`**。
  - merge 后置固定组门（auto-lang，worktree 内 rebase 后基线）：`python scripts/fixed-tests.py ace-a2x --prepare-only` + `cargo t ace-a2x` → PASS，executed 430 / excluded 8（全为 `#[ignore]` 显式 rustc/probe 车道，含本计划 `p1187_gfx_host_lane_cpu_all_15_ops`，已单独实跑通过）；准备 3.77s、执行 73.78s（wall），峰值 job 10.66GB，exit 0。
  - `canonical_verified`: `docs/specs/ace-migration/m2-age.md` 落主于 `8653d3f711`，SHA-256 `96994e48a1ddaa1c820e68a2bd4ace153dcc5bde46be8622717d8a6d3d0c58e8`；auto-ui `prepare_sdk.py --verify-only` PASS（675 base + 1912 overlay @ auto-lang `8653d3f711`）。未写 `.autoos/specs.json`，无 `docs/plans/attachments/`。
  - `archived`: `docs/plans/archive/1187-ace-a2r-graphics-host-lane.md`，`status: archived`，6/6 任务。
  - `cleaned`: 三仓 `wt-guard.ps1` clean → 移除 `.wt/lang-1187/{auto-lang,auto-down,auto-ui}`、分支 `plan-1187-dev`×2、组目录；`plan-artifacts/plan-1187/` 删除（42 文件 / 8,594,653 字节，含 6 个预构建 A2R 模块——merge 即全删，无具名持有）；`.retention/policy.json` 已登记 closeout。本计划输出目录对账：仅上述 plan-artifacts scope、worktree `target`（随树删除）与系统临时目录 `%TEMP%/plan1187-*`（测试 Drop 自清，审查确认无残留 DLL 副本）；无其他盘符/散落目录。
  - 部署观察（landing ≠ deployment）：本计划不涉发布产物，未触发 release 构建/重启。
  - 批量回归：1187 非 10 的倍数且未达成具名里程碑，不触发 `cargo t all`。
  - 复跑须知：日常用例 `plan1187_a2r_capabilities` 依赖预构建模块目录（`PLAN1187_A2R_MODULES`，默认 `plan-artifacts/plan-1187/modules`，已随本收尾删除）；重跑前须先执行显式准备 `cargo test --test plan1187_a2r_capabilities p1187_prepare_prebuilt_modules -- --ignored`。
  - 非阻塞跟进（独立复审 F-01..F-04，未修，非本计划验收项）：F-01 `lower.rs` 标量车道 str 实参临时量未走 `lower_view_value`（缺 `a2x_str_free` 记账；record str 字段直传可能 move）；F-02 `module.rs` hook 名后缀匹配可能误中（如 `tick` ↔ `d_0_graphics_tick`）；F-03 `a2r_asset.rs::open` 在构造 `Self` 前失败时 DLL 副本不清理；F-04 计划正文沿用「16 op」而受检表实为 15 个 HostAlgorithm op。
- `stage: goal | plan_id: PLAN-1187 | plan_revision: r1 | round: 3 | from: merge | to: done | status: archived | outcome: pass | worktree: removed | commit: auto-lang@8653d3f711, auto-ui@ad9f4d4a | next: done`

## 待澄清事项

- [已裁定] A2R 无 candidate/root：`update_module` 恢复语义采用**临时 revision 目录模块重建 + 重放已接受历史**（失败保留原 live DLL 实例与 GPU 帧）；预构建 `--a2r-load` 模块对热编辑具名拒 `prebuilt A2R module cannot compile source edits`；`send`/`tick` 拒绝通过独立 DLL 副本或 `reopen`+重放实现原子回滚（已记入 `docs/specs/ace-migration/m2-age.md` §21）。
