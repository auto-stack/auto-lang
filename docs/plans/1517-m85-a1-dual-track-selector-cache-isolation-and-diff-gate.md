---
id: 1517
title: M8.5-A1：Spark ARM64 双轨显式选择器、跨轨缓存/句柄/失败隔离门禁与差异台账 Schema
status: ready
base: master
milestone: v0.6-M8.5
owner: aace-platform-lead
created: 2026-12-28
depends_on: [1516]
worktree: /home/zpm/autostack/.wt/lang-1517
branch: plan-1517-dev
artifacts_dir: /home/zpm/autostack/plan-artifacts/plan-1517
---

# PLAN-1517 · M8.5-A1：Spark ARM64 双轨显式选择器、跨轨缓存/句柄/失败隔离门禁与差异台账 Schema

[M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [M8 联合签收清单 (`v0.6-M8`)](../guides/m8-candidate-signoff-checklist.md) · [M8 净仓 CLI 与离线 SDK 指南](../guides/m8-aace-cli-and-sdk.md)

## 0. 任务定位与不可逾越边界

本案是 **M8.5 Station A（Spark Linux ARM64 · 语言仓）** 的第一案，负责建立贯穿 Station A 全部双轨实测的统一隔离门禁与结构化差异合同：
1. **双轨独立预期与差异分列 Schema（`m85.dual-track-parity/1`）**：每个用例必须显式记录 `independent_expected`、`race_observed`、`aace_observed`、`parity_class`（`EXACT_MATCH` / `APPROVED_BOUNDARY` / `AACE_IMPROVEMENT` / `UNRESOLVED_DIFF` / `FAIL`），严禁将独立预期与双轨比对混为一栏，严禁漏跑或删例。
2. **显式双轨选择器与反复切轨零串扰实证**：在同一份源码目录与同一个基础缓存根下，按严格交替序列执行 `RACE (default) → RACE (--ace-impl=rust) → AACE (--ace-impl=auto) → 注入失败/损坏 → RACE (--ace-impl=rust) → AACE (--ace-impl=auto)`：
   - 验证 `RACE` 默认及显式路径恒满足 `sdk_probed == false`、`aace_invocations == 0`、`race_invocations >= 1`；
   - 验证 `AACE` 显式路径恒满足 `race_invocations == 0`、`project_rs_invocations == 0`、`aace_invocations >= 1`、`shared_with_race == false`；
   - 验证同一 `--cache-root` 下 `cache/race/...` 与 `cache/aace/...` 物理完全不重叠、不互相污染；在 RACE 缓存中注入毒化/哨兵文件后 AACE 不读取亦不受影响；在 AACE 失败/缺件/篡改 SDK 后，显式 AACE 必须 fail-closed（零静默回落 RACE），且切回 RACE 后原 RACE 正常执行不受 AACE 失败残骸污染；反之亦然；
   - 验证会话句柄与资源释放（`M5PS/1` / `M4CE/1` / `aav_live_allocs == 0`）跨轨注销与关闭后旧句柄零越轨。
3. **盘上守恒与只读边界**：
   - 产品默认实现必须保持 **RACE**（严禁在本案切换默认或删除任何 RACE/手写代码）；
   - 盘上 5 份手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）保持 0 字节改动；
   - 严禁触碰无关 WIP（`crates/auto-host-runtime/src/host_runtime/time_shims.rs`、`auto-ui`/`auto-os` `spark-desktop-parity` 等）。

## 1. 写入范围（严格划界）

- `scripts/m85_dual_track_gate.py`（新增：双轨隔离验证与 `m85.dual-track-parity/1` / `m85.a1-isolation-receipt/1` 校验引擎）
- `scripts/test_m85_dual_track_gate.py`（新增：快速单元测试与 6 类负控，耗时 `<= 10.000s`，零隐式 Cargo 构建）
- `docs/guides/m85-dual-track-contract.md`（新增：M8.5 Station A 双轨隔离与差异分列权威合同文档）

## 2. 交付与验收项（Tasks & Verification）

- [ ] **T-01（`m85.dual-track-parity/1` 合同与 `m85_dual_track_gate.py` 校验器）**：实现 `validate_dual_track_report()` 与 `validate_isolation_receipt()`，强制校验：① 消费 `PLAN-1516` 冻结基线（`m8.m85-migration-freeze/1`）与离线 M8 SDK（`m8.aace-sdk/1`）；② 每条用例独立预期与 RACE/AACE 观测分列且 0 漏跑；③ 6 类负控全部 fail-closed 具名拒控（`M85_ISO_CACHE_COLLISION`、`M85_ISO_SILENT_FALLBACK`、`M85_ISO_DROPPED_CASE`、`M85_ISO_MERGED_EXPECTATION`、`M85_ISO_HANDWRITTEN_TAMPERED`、`M85_ISO_DEFAULT_NOT_RACE`）。
- [ ] **T-02（Spark ARM64 实跑反复切轨零串扰演练）**：使用 `m8-aace-cli`（离线编译或复用产物）与 M8 离线 SDK（`$HOME/autostack/plan-artifacts/plan-1510/sdk-v1` 或本案 `$P` 副本）以及 `auto_host_runtime` 的 `ace_impl` / `m5_ace_impl` 单元与集成测试，在共享源码目录 + 共享 `--cache-root` 下实跑 8 步往返切轨（含缓存投毒、非法 `--ace-impl` 参数、损坏 SDK 篡改 1 字节、失败后立即切对轨重跑、句柄与 `aav_live_allocs==0` 核验），落盘 `$P/m85-a1/a1-isolation-receipt.json`。
- [ ] **T-03（快速单测 + 6 类负控 + M8 既有门禁复核）**：`python3 -B scripts/test_m85_dual_track_gate.py` 全绿（`<= 10.000s`），`cargo test -p auto-host-runtime --offline --lib ace_impl` + `cargo test -p auto-host-runtime --offline --lib aace_cli` 全绿，`python3 -B scripts/test_m8_isolation_audit.py` & `python3 -B scripts/test_m8_c2_joint_signoff.py` 全绿，`git diff aac/syntax/` 为空。
- [ ] **T-04（合同文档与交付证据）**：编写 `docs/guides/m85-dual-track-contract.md` 并以 `test_m85_dual_track_gate.py` 交叉校验关键 Token 与 5 份盘上手写 SHA-256。

## 3. 规范增量（Spec Delta）

- **`SD-1517-01`**：冻结 `m85.dual-track-parity/1` 与 `m85.a1-isolation-receipt/1` 双轨对比及隔离契约，确立 Station A 独立预期与双轨差异分列规则及 6 类 fail-closed 拒控错误码。

## 4. 风险与回退

- 若 `m8-aace-cli` 在本案 worktree 重新编译，必须复用 `CARGO_TARGET_DIR` 或使用 `CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""` 离线构建，并在产物目录 `$P` 内隔离所有临时文件，绝不污染工作区或符号链接（`symlinks == 0`）。
