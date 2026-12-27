---
plan_id: PLAN-1487
plan_revision: 2
status: drafting
feature_name: ace-demand-lowering
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-28

priority: P2
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 0
---

# [PLAN-1487] ACE · 保留整程序检查并按需构造可达函数单元（拟取消，停止调度）

## 0. 变更摘要

2026-12-28 · 依据用户要求，后续不为 RACE 单独开发优化。**拟取消本案，待用户确认处置清单。** 撤下 r1 执行入口，保留编号与原文件。状态保持 drafting，无实现、无验收、无归档，不计入交付。

## 1. 目标

撤下仅适用于 RACE 的实现任务，保留可复查的问题和对照材料。

## 2. 架构方案

旧案依赖 1484，在 Rust 直接 AC 整模块授权后避免第二次逐函数降级。AAC 已在部分平台路径调用 reachable_definitions，不存在可直接继承的那一轮 Rust 调用。

## 3. 技术栈

只读历史参考见 Git `00e2119348:docs/plans/1487-ace-demand-lowering.md`。不改 Rust 或 Auto 代码。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 85](../design/85-aace-native-optimization.md) · [专项取舍](../design/strategy/v06-ace-performance-roadmap.md#order) · [AAC 实际降级](../../aac/hir/core_hir.at) · [消费端](../../crates/aac-bridge/src/execution.rs)。

## 5. 详细设计

在 AAC 实测时保留孤岛、互递归、初始化根、未调用非法函数与授权反例。后续只有新证据能支持另立 Auto 可达性案。 [1520](1520-aace-native-baseline.md)只做调查，不承接本案旧实现指标。1492 无需等待本案。

### 规范增量

无。取消排期不改变现行合同。

## 6. 测试设计

不执行 r1 的验证集。只检查本案无实施树、无在执行任务、在新路线中无硬依赖。

## 7. 验收标准

无实施 AC。撤项属范围决策，不能当作实测否决或通过。

## 8. 执行步骤

无。不建树，不取新号，不启动 work、review 或 merge。

## 9. 复审记录

- 原记录 `stage: new` · `PLAN-1487 r1` · `outcome: pass` 仅为编制，原稿与验收条款完整保存在 `00e2119348`。当时未实施。
- 2026-12-28 · `stage: new` · `PLAN-1487 r2` · `outcome: blocked` · `next: 用户确认拟取消后保留占号，不转 work`。无可继承的实施证据。

## 10. 待澄清事项

待用户确认[专项清单](../design/strategy/v06-ace-performance-roadmap.md#order)。若以后恢复需求，先复核适用实现与范围。
