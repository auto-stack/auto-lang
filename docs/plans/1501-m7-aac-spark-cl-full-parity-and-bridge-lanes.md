---
plan_id: PLAN-1501
status: executing
feature_name: "M7 B2 · AAC Spark ARM64 全 CL 清零与 6 项桥/Worker 车道打通"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1496, PLAN-1497]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-native]
current_step: 1
total_steps: 6
---

# [PLAN-1501] M7 B2 · AAC Spark ARM64 全 CL 清零与 6 项桥/Worker 车道打通

## 0. 变更摘要

依据 `PLAN-1496` 在 Spark Linux ARM64 上实测摸底的精确分桶基线（`169 PASS / 40 FAIL / 136 named_gap / 407 adapter_error = 752 required`），分两阶段彻底打通 AAC 在 Spark ARM64 上的完整语言支持面（CL）：
1. **阶段一（解封 407 项 `adapter_error`）**：补齐全部 6 项 Spark ARM64 桥/Worker 车道（`Domains::spark` `NativeCollections` 163 & `NativeHostedCollections` 139、`linux_lang.rs` 非 `i32/bool` 标量与浮点/`fmod` `D-1375-02` 64、`gen1-worker.rs` Spark 多文件工程 30、Spark `scalar-trap` 证据通道 6、Spark 1093 provider 布局对齐 5）；
2. **阶段二（清零 40 FAIL + 69 非 Python `named_gap`）**：逐桶修复 `aac/` 源语义/类型/绑定/HIR/MIR 缺口（数组与切片、`syntax-bindings`、`objects-null`、溢出与浮点边界、`type.unresolved`/`bind.unresolved`/`hir.reference`/`hir.unsupported`/`json-csv`/1338 内存安全与 AMP 样本），将 `adapter_error` 压至 **0**，并使全部适用原生 ELF CL 行全绿（`67` 项 `AC-SCOPE-PYTHON` 沿 `PLAN-1164` 保持具名边界）。

## 1. 目标

把 Spark ARM64 `gen1_cl_matrix_replay`（752 required = 685 原生适用 + 67 `AC-SCOPE-PYTHON`）从 `169 PASS / 407 adapter_error` 推进至 **685/685 原生适用 CL 全绿（0 `FAIL`、0 `adapter_error`、0 非 Python `named_gap`）**，并在 Spark 三代链（`PLAN-1497`）上复验逐行零差异。

## 2. 架构方案

1. **Spark ARM64 桥/Worker 6 车道打通**：
   - `crates/aac-bridge/src/protocol.rs` & `execution.rs`：在 `Domains::spark` 启用 `Mode::NativeCollections` 与 `Mode::NativeHostedCollections`（复用已在 M4/M6 验证的 ARM64 `libace_collections_runtime.a` / `text` / `data` / `typed_entry` / `sched` 静态运行库）；
   - `crates/native/src/linux_lang.rs`：解除 `mn.unsupported.scalar` 的纯 `i32`/`bool` 限制，开放完整标量与浮点（含 `fmod`/`fmodf` 关闭 `D-1375-02`）；
   - `tests/aac-gen1/src/bin/gen1-worker.rs`：开放 Spark 多文件工程执行与 `scalar_trap` 结构化证据回传；
   - `crates/av/src/foreign_source.rs` / 制备布局对齐 1093 5 项 provider 路径。
2. **AAC 语义与 HIR/MIR 逐桶清零**：在 `aac/{syntax,semantics,hir,mir}/` 逐桶关闭剩余 `40 FAIL` 与 `69` 非 Python `named_gap`（数组/切片语法与降级、`objects-null`、绑定/遮蔽、溢出与浮点、JSON/CSV、资源与 AMP 样本）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust（`ace-aac-bridge`、`ace-native`、`tests/aac-gen1`）与 Auto（`aac/`）。保持默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 基线台账](../guides/m7-bootstrap-inventory.md)（`PLAN-1496` 实测 752 行完整分桶） · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch2) · [1143/1375 认证基线](../specs/auto-ac/aac-certification.md)

## 5. 详细设计

1. 先落地 6 项 Spark 桥/Worker 车道并重跑全量 `gen1_cl_matrix_replay`，验证 `adapter_error` 407 → `0` 并重新分桶暴露真实编译/运行结果。
2. 逐桶修复 `aac/` 中全部剩余 `FAIL` 与非 Python `named_gap`，确保每修复一桶即跑对应 `.case.ad` 与回归。
3. 最终全量实跑 `gen1_cl_matrix_replay`（`reused_rows=0`）并核对 1338 内存安全与 AMP 样本全绿。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-certification.md` | Before: Spark CL 基线 169 PASS / 407 adapter_error；After: Spark ARM64 全量原生 CL 清零（0 FAIL / 0 adapter_error / 67 AC-SCOPE-PYTHON 保留）与 `D-1375-02` 关闭 | 达成 M7 AAC 完整语言 CL 退出判据 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：6 项 Spark 桥/Worker 车道打通，`gen1_cl_matrix_replay` `adapter_error == 0`，`D-1375-02`（`fmod`）关闭。
- V-02 / AC-02：Spark ARM64 全量 `gen1_cl_matrix_replay`（`reused_rows=0`）达到 `685 PASS / 0 FAIL / 0 adapter_error / 67 AC-SCOPE-PYTHON`（或对任何确属平台规范边界的条目提供独立裁定）。
- V-03 / AC-03：受影响固定组并集（`ace-aac-bridge`、`ace-aac-gen1`、`ace-semantics`、`ace-foreign-contract`）全绿。

## 7. 验收标准

- AC-01 · work：Spark ARM64 `adapter_error` 从 407 清零至 0，6 项桥/Worker 车道正反例全绿。
- AC-02 · work：全部可适用原生 ELF CL 桶（FAIL + 非 Python `named_gap`）清零，1338/AMP 样本通过。
- AC-03 · work：受影响固定组零回归，全部新单测 `<= 10.000s`。
- AC-04 · review / merge：独立复审重放全量 CL 回执与固定组通过，合入 `master`、沉淀 SD-01 并归档清理。

## 8. 执行步骤

- [ ] T-01 work · 接 `PLAN-1497` 归档基面，补齐 `Domains::spark` 集合/宿主车道、`linux_lang` 全标量+浮点 `fmod`、`gen1-worker` 多文件与 trap 通道及 1093 provider 路径，将 `adapter_error` 407 清零。
- [ ] T-02 work · 逐桶修复 `aac/` 的数组/切片、`syntax-bindings`、`objects-null` 与溢出/浮点缺口。
- [ ] T-03 work · 逐桶修复 `aac/` 的 `type.unresolved`/`bind.unresolved`/`hir.reference`/`hir.unsupported`/`json-csv`/1338/AMP 缺口。
- [ ] T-04 work · 全量重跑 Spark ARM64 `gen1_cl_matrix_replay`（`reused_rows=0`）与受影响固定组，提交专树 `plan-1501-dev`。
- [ ] T-05 review · 同树独立复审全量回执、分桶清零、负控与固定组，提交 `docs/reviews/plan-1501.md`。
- [ ] T-06 merge · 变基跑通冻结并集，合回 `master`，沉淀 SD-01，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1501 r1` · `outcome: pass` · `next: work`（待 `PLAN-1497` 归档后立即启动）。

## 10. 待澄清事项

无阻断项；`67` 项 `AC-SCOPE-PYTHON` 继续保留具名边界。
