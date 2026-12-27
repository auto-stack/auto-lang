---
id: 1518
title: M8.5-A2：Spark ARM64 同源同预算双轨矩阵重放（AV vs AAV / Direct AC vs AAC / A2R vs AA2R）
status: ready
base: master
milestone: v0.6-M8.5
owner: aace-platform-lead
created: 2026-12-28
depends_on: [1517]
worktree: /home/zpm/autostack/.wt/lang-1518
branch: plan-1518-dev
artifacts_dir: /home/zpm/autostack/plan-artifacts/plan-1518
---

# PLAN-1518 · M8.5-A2：Spark ARM64 同源同预算双轨矩阵重放（AV vs AAV / Direct AC vs AAC / A2R vs AA2R）

[M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [PLAN-1517 合同](../guides/m85-dual-track-contract.md) · [M8 联合签收清单 (`v0.6-M8`)](../guides/m8-candidate-signoff-checklist.md)

## 0. 任务定位与核心目标

本案是 **M8.5 Station A** 的第二案，严格遵循 `v06-m4-m13-platforms.md#m85`：
> 在**相同源码、配置和资源预算**下显式选择 RACE 与 AACE，分别重放 **AV、AC Native、A2R** 的适用矩阵，核语义、诊断、真实产物、性能、缓存隔离。独立预期与双轨差异分列，切换后旧缓存、句柄和失败结果不得越轨。

## 1. 写入范围（严格划界）

- `scripts/m85_a2_matrix_replay.py`（新增：同源同预算双轨矩阵重放驱动，产出符合 `m85.dual-track-parity/1` 的 `$P/m85-a2/a2-matrix-parity.json`）
- `scripts/test_m85_a2_matrix_replay.py`（新增：快速单元测试与负控校验，耗时 `<= 10.000s`，零隐式构建）
- `docs/guides/m85-a2-matrix-parity-ledger.md`（新增：Spark ARM64 三后端双轨矩阵实测与差异分列台账）

## 2. 交付与验收项（Tasks & Verification）

- [ ] **T-01（同源同预算代表性双轨矩阵全量重放）**：对同一组多领域 Auto 源程序（覆盖基础算术/控制流/while/递归/结构体与方法/枚举与模式匹配/数组切片/多模块导入/1338 所有权移动重初始化与 try-finally 清理/1338 负控 use-after-move & immutable-write/未定义符号诊断负控/AMP 静态展开与 `cte.foreign-forbidden` 负控/FFI 布局与 ForeignView），在相同源码与相同资源预算下实跑两条独立实现轨道：
  1. **AV vs AAV**：RACE `ace-av`（实跑语言仓测试或 RACE CLI）vs AACE 离线 SDK `m8-aace-cli --ace-impl=auto run`（纯 Auto `aac` + `aav`，`aav_live_allocs == 0`、`race_invocations == 0`）；
  2. **Direct AC vs AAC**：RACE `ace-native`（Direct AC）vs AACE 离线 SDK `m8-aace-cli --ace-impl=auto build --verify-run`（纯 Auto `aac` + `ace-aac-bridge` + `ld.lld` 静态 ARM64 ELF64，`e_machine == EM_AARCH64`）；
  3. **A2R vs AA2R**：RACE `ace-a2x-rust` vs AACE 离线 SDK `m8-aace-cli --ace-impl=auto emit-rust --cargo-build-and-run`（纯 Auto `aac` + `aa2r` 离线 Rust 构建执行）。
- [ ] **T-02（全量 CL / 1338 / AMP / 性能对照实盘对账）**：汇总并核实同版 `v0.6-M8` 基线上 RACE 与 AACE 的全量核心回归套件实跑结果（含 `1338` 内存安全、`AMP` 57/57+26/26、`m7_aav_full_diff` 9/9、`m7_aa2r_full_diff` 10/10、`p1007_foreign_views` 7/7、M8 全量 752 行 CL 实测对照与每项双轨延迟/产物大小对照），逐条分类为 `EXACT_MATCH` / `APPROVED_BOUNDARY` / `AACE_IMPROVEMENT` / `UNRESOLVED_DIFF`，严禁隐藏任何差异。
- [ ] **T-03（通过 `m85_dual_track_gate.validate_dual_track_report` 强校验 + 负控）**：实跑 `$P/m85-a2/a2-matrix-parity.json` 通过 `PLAN-1517` 门禁 0 违例，确认跨轨缓存零污染、0 静默回落、0 未解语义回归（`unresolved_diff_count == 0`）、盘上 5 份手写源码零改动。
- [ ] **T-04（台账与单测）**：编写 `docs/guides/m85-a2-matrix-parity-ledger.md` 与 `scripts/test_m85_a2_matrix_replay.py`（`<= 10.000s` 全绿）。

## 3. 规范增量（Spec Delta）

- **`SD-1518-01`**：沉淀 Spark Linux ARM64 同源同预算三后端（AV/AAV、Direct AC/AAC、A2R/AA2R）双轨矩阵实测与差异台账，确立零未解语义差额与可追溯性能对照基线。
