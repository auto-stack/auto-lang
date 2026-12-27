---
plan_id: PLAN-1484
plan_revision: 2
status: drafting
feature_name: ace-unit-lowering-reuse
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-28

priority: P1
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 0
---

# [PLAN-1484] ACE · 在同一批函数上减少重复扫描与 MIR 复制（拟取消，停止调度）

## 0. 变更摘要

2026-12-28 · 依据用户要求，后续不为 RACE 单独开发优化。**拟取消本案，待用户确认处置清单。** 撤下 r1 执行入口，保留编号与原文件。状态保持 drafting，无实现、无验收、无归档，不计入交付。

## 1. 目标

撤下仅适用于 RACE 的实现任务，保留可复查的问题和对照材料。

## 2. 架构方案

旧案专测 Rust 直接 AC 制备 debug Gen1 时 hir_adapter、closures_driver 的捕获表全扫、索引与深拷贝。AAC 用自己的 Auto 表与 lower_base，Bridge 消费的是已编码的 ABC。把这里的耗时直接移作 Auto 收益会选错优化对象。

## 3. 技术栈

只读历史参考见 Git `00e2119348:docs/plans/1484-ace-unit-lowering-reuse.md`。不改 Rust 或 Auto 代码。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 85](../design/85-aace-native-optimization.md) · [专项取舍](../design/strategy/v06-ace-performance-roadmap.md#order) · [AAC 实际降级](../../aac/hir/core_hir.at) · [消费端](../../crates/aac-bridge/src/execution.rs)。

## 5. 详细设计

在 AAC 实际工程和自举中分别测 lower_base、编码、Bridge 拆分与发射。若发现 Auto 热点，依该处的输入、成本和反例另行立项。 [1520](1520-aace-native-baseline.md)只做调查，不承接本案旧实现指标。1492 无需等待本案。

### 规范增量

无。取消排期不改变现行合同。

## 6. 测试设计

不执行 r1 的验证集。只检查本案无实施树、无在执行任务、在新路线中无硬依赖。

## 7. 验收标准

无实施 AC。撤项属范围决策，不能当作实测否决或通过。

## 8. 执行步骤

无。不建树，不取新号，不启动 work、review 或 merge。

## 9. 复审记录

- 原记录 `stage: new` · `PLAN-1484 r1` · `outcome: pass` 仅为编制，原稿与验收条款完整保存在 `00e2119348`。当时未实施。
- 2026-12-28 · `stage: new` · `PLAN-1484 r2` · `outcome: blocked` · `next: 用户确认拟取消后保留占号，不转 work`。无可继承的实施证据。

## 10. 待澄清事项

待用户确认[专项清单](../design/strategy/v06-ace-performance-roadmap.md#order)。若以后恢复需求，先复核适用实现与范围。
