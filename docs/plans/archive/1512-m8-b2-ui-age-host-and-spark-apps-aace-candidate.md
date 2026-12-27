---
plan_id: PLAN-1512
status: archived
feature_name: "M8 B2 · UI/AGE 宿主与 Spark 代表应用 AACE 候选复验（Counter/Notes/Explorer/Launcher/AutoTerm/Settings）"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1507, PLAN-1508, PLAN-1509, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r, auto-ui, auto-os]
current_step: 6
total_steps: 6
---

# [PLAN-1512] M8 B2 · UI/AGE 宿主与 Spark 代表应用 AACE 候选复验

## 0. 变更摘要

在 M8 净仓全主体基面（`PLAN-1508` 生成式前端 + `PLAN-1509` 静态清债 + `PLAN-1510` 离线 SDK）上，对 **UI / AGE 宿主** 与 **Spark 代表应用链**（Counter、Notes、Explorer、Launcher、AutoTerm、Settings）开展脱 RACE 净仓实证复验：
1. 重验 `M4CE/1` 受检事件、`InProcessServiceHost` 进程内反向派发（`live_instances=0`、`live_owned_bytes=0`、`external_process_spawns=0`）与纯 Auto `aav`/`aa2r` AGE 多实例执行；
2. 在只读隔离 `auto-ui@7628a783` detached worktree 中重验 `age-ace-session`（UI-295）与 `auto-ui-tools`（UI-296）及默认 RACE 对照（运行后立即销毁，`leftover_worktrees = 0`）；
3. 实盘审计并重放 6 款 Spark 代表应用（Counter、Notes、Explorer、Launcher、AutoTerm、Settings）在 M8 净仓纯 Auto `aac`/`aav`/`aa2r`（`m8-aace-cli --ace-impl=auto`）下的核心逻辑/状态机/事件/配置/文件流转代表模块（对依赖桌面图形/PTY/OS 侧车的外部宿主层诚实分列实测边界，绝不伪造真窗交互，且严格保留 M3.5 非首发 89 行在 M8 完成后另行规划）。

## 1. 目标

1. 在 M8 最新生成式 `gen1` 基面上复验语言仓 `m4-checked-events`、`m6_inprocess_service`、`m7_aav_full_diff`（AGE 多实例事件）与 `m7_aa2r_full_diff`（AGE 多实例 Rust 发射）；
2. 在只读隔离 `auto-ui@7628a783` detached worktree 中对接最新 M8 `gen1` 复跑 `age-ace-session`（UI-295 8/8 + RACE 79/79）与 `auto-ui-tools`/`auto-ui-compiler`（UI-296 8/8 + UI-291 10/10 + RACE 1231/1231），记录精确结果与 `leftover_worktrees=0`；
3. 针对 6 款代表应用（Counter、`auto-notes`、`auto-explorer`、`auto-launcher`、`auto-term`、`auto-os-config` Settings）盘点只读源码提交、抽取/验证其核心纯 Auto 状态与事件模型在 M8 净仓离线 SDK（`check` / `run` via `aav` / `build` via `aac` / `emit-rust` via `aa2r`）上的真实端到端执行结果，并诚实列出真窗 Wayland/X11 与非首发 89 行的 M8.5/M8-后边界。

## 2. 架构方案

1. **`scripts/m8_b2_apps_host_verify.py`**：
   - `--run --out "$P/m8-b2"`：
     * 阶段 1（语言仓 AGE 与进程内宿主）：重跑 `m6_inprocess_service`、`m4_checked_events`（用 M8 最新生成式 `gen1`）、`m7_aav_full_diff`、`m7_aa2r_full_diff`；
     * 阶段 2（只读 `auto-ui@7628a783` AGE 与组件宿主）：隔离 detached worktree 复跑 UI-295 与 UI-296（显式 AACE + 默认 RACE 对照），结束强制清理并核 `leftover_worktrees == 0`；
     * 阶段 3（6 款代表应用 AACE 净仓实跑）：只读核查 `auto-notes`、`auto-explorer`、`auto-launcher`、`auto-term`、`auto-os-config` 提交身份，使用 `PLAN-1510` 净仓 SDK + `m8-aace-cli --ace-impl=auto` 对 Counter 与 5 款首发代表应用的核心状态机/业务规则/配置持久化模型逐一执行 `check`、`run`（`aav`）、`build --verify-run`（`aac` 静态 ELF64）与 `emit-rust --cargo-build-and-run`（`aa2r` 离线 Rust），全部记录 `race_invocations=0`、`project_rs_invocations=0`；
   - 输出结构化收据 `$P/m8-b2/b2-apps-host-report.json`（`schema = "m8.b2-apps-host-verify/1"`）。
2. **`scripts/test_m8_b2_apps_host_verify.py`**（`<= 10.000s`，零隐式构建）：覆盖 Schema 校验、负控（漏缺任一代表应用、存在 `race_invocations>0`、残留 `leftover_worktrees>0`、把非首发 89 行混入必过分子）及 `docs/guides/m8-ui-host-and-apps-candidate.md` 一致性。
3. **`docs/guides/m8-ui-host-and-apps-candidate.md`**：记录 UI/AGE 宿主与 6 款代表应用 AACE 净仓实测矩阵、真实源码提交、诚实真窗/侧车边界与非首发 89 行分表声明。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、M8 净仓离线 SDK（`PLAN-1510`）、`m8-aace-cli`、只读隔离 `auto-ui@7628a783` 及只读 5 个应用仓。严禁修改 `auto-ui` / `auto-os` / 各应用仓任何文件，严禁触碰 `time_shims.rs` 或并行案 `1511`/`1513`/`1514` 写面。

## 4. 需求分析与背景调查

- [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M6 统一服务签收清单 `SVC-09`/`SVC-14`](../guides/m6-service-signoff-checklist.md) · [M3/M3.5 非首发 89 行交接](../design/strategy/v06-m3-m35-execution.md#after-m8)
- 关键红线：真窗 Wayland/Iced 跨端回签归 **M8.5-B/C/D**，M3.5 非首发 24 入口 89 行按 2026-12-22 裁定在 **M8 完成后** 由 `auto-os` 另行分批规划；本案在 Spark Linux ARM64 上完成 AGE/UI 宿主与 6 款代表应用核心业务在净仓 AACE 下的真实编译、执行、转译与事件宿主实证。

## 5. 详细设计

1. **`scripts/m8_b2_apps_host_verify.py`**：
   - 使用现成 `$HOME/autostack/plan-artifacts/plan-1510/sdk-v1`（或指定 `--sdk`）与 `m8-aace-cli`（若未备则给出明确制备提示，绝不在单测内隐式构建）；
   - 对 6 款代表应用（`counter`、`notes`、`explorer`、`launcher`、`autoterm`、`settings`）分别验证纯 Auto 核心业务工作流在 `aac`（静态 ELF64）、`aav`（字节码执行器）、`aa2r`（离线 Rust）三端结果 100% 一致，同时输出只读应用仓实际 HEAD 提交与源码检查摘要；
   - 对只读 `auto-ui@7628a783` 隔离运行 UI-295 (`age-ace-session`) 与 UI-296 (`auto-ui-tools`/`auto-ui-compiler`) 显式 AACE + 默认 RACE 回归，并验证 `leftover_worktrees == 0`。
2. **`scripts/test_m8_b2_apps_host_verify.py`**：快速单元测试与负控（`<= 10.000s`，零隐式构建）。
3. **`docs/guides/m8-ui-host-and-apps-candidate.md`**：权威结果与边界指南。

### 规范增量

- **SD-1512-01**：目标文件 [docs/guides/m8-ui-host-and-apps-candidate.md](../guides/m8-ui-host-and-apps-candidate.md) 与 [docs/guides/m8-candidate-inventory.md](../guides/m8-candidate-inventory.md)。记录 M8 净仓基面下 AGE/UI 宿主（`M4CE/1`、`InProcessServiceHost`、UI-295/296）及 6 款 Spark 代表应用在 `aac`/`aav`/`aa2r` 三端的实证结果与诚实边界。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1512"
mkdir -p "$P/tmp" "$P/m8-b2"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_b2_apps_host_verify.py --run --out "$P/m8-b2"
python3 -B scripts/test_m8_b2_apps_host_verify.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：`m6_inprocess_service`（6/6 PASS，`live_instances=0`、`live_owned_bytes=0`、`external_process_spawns=0`）、`m4_checked_events`（12/12 PASS，对接 M8 `PLAN-1509/gen1-release`）、`m7_aav_full_diff`（9/9 PASS）、`m7_aa2r_full_diff`（10/10 PASS）全绿（共 37/37）。
- V-02 / AC-02：只读隔离 `auto-ui@7628a783`（`$P/ro-ui-b2`）UI-295（`ui295_m6_age_session` 8/8、`ui295_legacy_m4ce` 9/9 + PLAN-1482 严格前移拒控核验、`ui295_default_race` 79/79）与 UI-296（`ui296_m6_component_session` 8/8、`ui296_legacy_ui291` 10/10、`ui296_default_race` 1231/1231）全绿（共 1,345 PASS），结束自动销毁并核验 `leftover_worktrees=0`、`lingering_processes=0`。
- V-03 / AC-03：6 款代表应用（`counter=32`、`notes=47`、`explorer=53`、`launcher=61`、`autoterm=74`、`settings=88`）核心业务在净仓 SDK（`PLAN-1510/sdk-v1`，`sdk_digest=2d33ca91844c…`）`check`/`run`/`build --verify-run`/`emit-rust --cargo-build-and-run` 全 24 次调用三端实跑 100% 等价、`aav_live_allocs=0`、`race_invocations=0`、`project_rs_invocations=0`，且默认省略 `--ace-impl` 保持 RACE（`sdk_probed=false`、`aace_invocations=0`）；收据见 `$P/m8-b2/b2-apps-host-report.json`（`schema=m8.b2-apps-host-verify/1`，`655.801s`）。

## 7. 验收标准

- AC-01 · work：语言仓 AGE / `InProcessServiceHost` / `M4CE/1` 与只读 `auto-ui@7628a783` UI-295/296（显式 AACE + 默认 RACE）全绿，`leftover_worktrees=0`。
- AC-02 · work：6 款 Spark 代表应用（Counter/Notes/Explorer/Launcher/AutoTerm/Settings）在净仓 SDK `aac`/`aav`/`aa2r` 三端实跑等价、零 RACE 回落，且诚实标明真窗/侧车与非首发 89 行边界。
- AC-03 · work：交付 `scripts/m8_b2_apps_host_verify.py`、`scripts/test_m8_b2_apps_host_verify.py`（`<= 10.000s`）与 `docs/guides/m8-ui-host-and-apps-candidate.md`，`--check-m8-isolation` PASS。
- AC-04 · review / merge：独立复审在独立产物目录复跑核验通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 盘点只读 `auto-ui@7628a783` 及 5 个应用仓提交与核心业务场景，锁定 `m8.b2-apps-host-verify/1` Schema。
- [x] T-02 · work · 实现 `scripts/m8_b2_apps_host_verify.py` 与 `scripts/test_m8_b2_apps_host_verify.py`（零隐式构建负控自测 `<= 10.000s`）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_b2_apps_host_verify.py --run --out "$P/m8-b2"`，取证全部宿主与 6 款应用三端实测收据。
- [x] T-04 · work · 编写 `docs/guides/m8-ui-host-and-apps-candidate.md`，复核 `test_m8_b2_apps_host_verify.py` 与 `--check-m8-isolation`，提交至专树 `plan-1512-dev`（worktree `~/.codex/worktrees/plan-1512`）。
- [x] T-05 · review · 独立复审复跑脚本与负控，核查 `leftover_worktrees=0` 与外仓零修改，记录 `docs/reviews/plan-1512.md`。
- [x] T-06 · merge · 合入 `master`、落 `SD-1512-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1512.md](../reports/plan-1512.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1512 r1 · outcome: pass · next: work（semantic baseline: `auto-lang@f9608acf78`, Batch 1 4/4 archived, authorized by user `/goal` + `启动实施`）。
- 2026-12-27 · stage: work · PLAN-1512 r1 · outcome: execution_done · next: review（Spark ARM64 全量三阶段实跑 `b2-apps-host-report.json` `all_passed=true` `655.801s`：Stage 1 37/37 PASS、Stage 2 `auto-ui@7628a783` UI-295/296 1,345 PASS & `leftover_worktrees=0`、`lingering_processes=0`、Stage 3 6/6 代表应用 `aac`/`aav`/`aa2r` 三端等价 & `race_invocations=0`、`project_rs_invocations=0`；`test_m8_b2_apps_host_verify.py` 9/9 PASS `<= 10.000s`、`aace-module-dependencies.py --check --check-m8-isolation` PASS）。
- 2026-12-27 · stage: review · PLAN-1512 r1 · outcome: pass · next: merge（`reviewed_commit: c1623692521e2ef603a071aa8cb0ec83fe69decc`；独立隔离目录 `$HOME/autostack/plan-artifacts/plan-1512/review-r1` 复跑 `b2-apps-host-report.json` `all_passed=true` `355.593s`：Stage 1 37/37、Stage 2 `auto-ui@7628a783` 1,345 PASS & `leftover_worktrees=0`、`lingering_processes=0`、Stage 3 6/6 三端等价且 `hir`/`abc`/`elf` SHA-256 逐位一致 & `race_invocations=0`、`project_rs_invocations=0`；`test_m8_b2_apps_host_verify.py` 9/9 `0.001s`、`--check-m8-isolation` PASS；严格 4 文件写面、外仓零修改；详评见 [docs/reviews/plan-1512.md](../reviews/plan-1512.md)）。

## 10. 待澄清事项

- 无阻断性待澄清事项；Aunix ARM64 KVM 与 Windows/VMware 真窗交互验收留 M8.5-B/C/D，非首发 89 行留 M8 完成后。
