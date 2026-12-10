---
plan_id: PLAN-1326
status: executing
plan_revision: 1
feature_name: a2r-desktop-dyn-display
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 3
---

# [PLAN-1326] A2R 桌面动态值显示

## 0. 变更摘要

修正 Launcher、Video Player、Photo Gallery 共用的动态值显示类型错配并复跑 AutoOS 审计。

## 1. 目标

A2R 对动态成员的插值选择接受动态值的现有显示助手。用相同的应用 pin 和桌面启动环境先跑三例，再跑完整 28 例。按通过应用 ID 与 PLAN-095 对照。

## 2. 架构方案

诊断位于 `crates/a2x-rust/src/lower_coll.rs` 的 `TextDisplay` 与动态表达式降阶交界。以生成 Rust 的值表示选择现有助手，保留静态数值和借用纪律。

## 3. 技术栈

ACE HIR、A2R、Rust dev、AutoOS Windows 冷缓存 A2R 审计。

## 4. 需求分析与背景调查

参考 [AutoOS PLAN-095](../../../auto-os/docs/plans/archive/095-ace-candidate-a2r-audit.md) 和 [审计报告](../../../auto-os/docs/reports/plan-095-a2r-audit.md)。报告中的生成代码将 `ObjectGet` 发射为 `A2xDyn`，随后的 `TextDisplay` 调度为 `a2x_str_display_i32`，导致三例 E0308。用户已授权实现与复验。原审计 AutoLang 是 `d6aa2f1bdf4c461416aaa6fddf1ed130608dbad0`。该版本至当前 master 的 `crates/a2x-rust` 及 `crates/core` 无已有内容变化。

## 5. 详细设计

在冻结基线上仅变更显示降阶及回归。使用预存的 PLAN-095 源码快照与应用 gitlink，更换 A2R 修复后重建候选。三例复跑和全量均为独立冷缓存。每例记录首帧和第一个剩余阻塞。

### 规范增量

- SD-01 修复现有 A2R 动态显示合同的实现，使实际动态 Rust 值使用动态显示助手。普通整数仍采用整数显示。复验见 AC-01。既有源码合同和 ABI 保持兼容。

## 6. 测试设计

在实际 checked AGE 包入口放入动态成员插值与静态整数对照，断言发射的调用与参数。先复现原失败，再运行定向回归及受影响的 `ace-a2x` 固定组。用 AutoOS PLAN-095 的审计脚本按批次分别执行 3 应用和 28 应用。

## 7. 验收标准

- AC-01 三个原 E0308 输入均通过共享显示降阶，受影响表示存在定向回归，记录剩余诊断。
- AC-02 使用与 PLAN-095 相同的 app pin 和候选依赖，仅以语言修复作为输入差异。目标应用 3/3 均有结果后才启动全量。
- AC-03 全量 28/28 完整读回，逐应用计算新增 PASS、原 PASS 回归及剩余分组。

## 8. 执行步骤

- [ ] T-01（work）实现并验证 `TextDisplay` 运行时类型选择，覆盖 AC-01。
- [ ] T-02（work）构建同 pin 候选并复跑 Launcher、Video Player、Photo Gallery，覆盖 AC-01 和 AC-02。
- [ ] T-03（work）运行同口径 28 应用审计，提交前后比较，覆盖 AC-03。

## 9. 复审记录

stage: new · revision: 1 · outcome: pass · next: work。候选验证冻结在 PLAN-095 依赖上。实现位于 `C:/Users/zhaop/.codex/worktrees/lang-1326/auto-lang`，分支 `codex/plan-1326-dev`。

## 10. 待澄清事项

无。
