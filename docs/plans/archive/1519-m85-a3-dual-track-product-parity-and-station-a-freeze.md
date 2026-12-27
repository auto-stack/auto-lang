---
id: 1519
title: M8.5-A3：Spark ARM64 全产品消费面双轨对等（CLI/SDK/IDE/宿主/6 应用）、ARM64 应用包冻结与 Station A 联合签收
status: ready
base: master
milestone: v0.6-M8.5
owner: aace-platform-lead
created: 2026-12-28
depends_on: [1517, 1518]
worktree: /home/zpm/autostack/.wt/lang-1519
branch: plan-1519-dev
artifacts_dir: /home/zpm/autostack/plan-artifacts/plan-1519
---

# PLAN-1519 · M8.5-A3：Spark ARM64 全产品消费面双轨对等（CLI/SDK/IDE/宿主/6 应用）、ARM64 应用包冻结与 Station A 联合签收

[M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [OS 仓 M8.5 路线](../../../auto-os/docs/design/strategy/aace-m85-delivery.md) · [PLAN-1517 合同](../guides/m85-dual-track-contract.md) · [PLAN-1518 台账](../guides/m85-a2-matrix-parity-ledger.md)

## 0. 任务定位与核心目标

本案是 **M8.5 Station A（Spark Linux ARM64 · 语言仓）** 的终章签收案，负责：
1. 在 **CLI、离线 SDK、IDE/LSP、UI/AGE 宿主、RQHost 协议与 6 款 Spark 首发代表应用**（`counter`、`notes`、`explorer`、`launcher`、`autoterm`、`settings`）全产品面上执行 RACE vs AACE 同源双轨对等实测与资源回收核验；
2. 产出面向 **Station B（Spark 上的 Aunix ARM64 KVM/QEMU）** 的**冻结 ARM64 应用包与候选清单**（`m85.station-a-freeze/1`）：包含 6 款代表应用的静态 `EM_AARCH64` ELF64 与 `AA2R` ARM64 可执行体、对应 `.abc` 字节码、完整 SHA-256、离线 AACE SDK 摘要、跨轨隔离收据以及 A1–A3 全部收据摘要；
3. 严守默认实现保持 **RACE**、盘上 5 份手写语法源码零改动、只读外仓零修改（`leftover_worktrees == 0`）、零符号链接（`symlinks == 0`），正式放行 **Station B**。

## 1. 写入范围（严格划界）

- `scripts/m85_a3_product_parity.py`（新增：全产品面双轨实测、ARM64 应用包冻结与 `m85.station-a-freeze/1` 生成校验器）
- `scripts/test_m85_a3_product_parity.py`（新增：快速单元测试与负控校验，耗时 `<= 10.000s`，零隐式构建）
- `docs/guides/m85-station-a-signoff-and-handoff.md`（新增：Station A 联合签收清单与面向 Station B 的 ARM64 应用包交接手册）
- `docs/design/strategy/v06-m85-delivery-roadmap.md`（回填 Station A 签收状态）

## 2. 交付与验收项（Tasks & Verification）

- [ ] **T-01（CLI / 离线 SDK / 安装升级回退双轨对照）**：在相同工程输入下双轨对比 RACE 入口与 AACE 离线 SDK 五命令（`check`/`run`/`build`/`emit-rust`/`gen-frontend`），核验默认省略 `--ace-impl` 保持 RACE、损坏 SDK 1B 篡改拒控、跨轨缓存零污染与独立无源码树安装/升级保数据/回退。
- [ ] **T-02（IDE/LSP 与 UI/AGE/RQHost 宿主双轨对照）**：在只读隔离 `auto-ui@7628a783` detached worktree（`leftover_worktrees == 0`）与语言仓套件上双轨复验 `auto-lsp`（UTF-16 诊断、增量编辑、定义/悬停/符号、错代取消）、`age-ace-session`（UI-295）与 `auto-ui-tools`（UI-296），精确对照 RACE 默认与显式 AACE 路径，诚实保留 `ui290_v01` PLAN-1482 前移拒控断言差额登记。
- [ ] **T-03（6 款 Spark 首发代表应用双轨对等与 ARM64 应用包冻结）**：对 `counter`、`notes`、`explorer`、`launcher`、`autoterm`、`settings` 6 款代表应用，分别执行 RACE 参照与 AACE 净仓 `check` / `run` (AAV) / `build` (AAC 静态 ARM64 ELF64) / `emit-rust` (AA2R 原生 ARM64 二进制)，确认独立预期 = RACE = AACE 三端一致，并将 6 款真实 ARM64 ELF64 产物与离线验证包冻结至 `$P/m85-a3/arm64-app-bundle/`（0 符号链接、全 `EM_AARCH64` ELF 校验、逐文件 SHA-256 清单），产出 `station-a-freeze-manifest.json`（Schema `m85.station-a-freeze/1`）。
- [ ] **T-04（Station A 联合签收文档、快速单测与总门禁）**：编写 `docs/guides/m85-station-a-signoff-and-handoff.md` 与 `scripts/test_m85_a3_product_parity.py`（`<= 10.000s` 全绿）；全套 M8 & M8.5-A 快速门禁全绿、`git diff aac/syntax/` 为空。

## 3. 规范增量（Spec Delta）

- **`SD-1519-01`**：冻结 `m85.station-a-freeze/1` Schema 与 Spark Linux ARM64 Station A 联合签收清单及 6 款首发代表应用 ARM64 交接包，正式放行 Station B（Spark Aunix ARM64 KVM/QEMU）。
