---
plan_id: PLAN-1216
status: drafting
feature_name: ace-os064-package-store-frontdoor-and-future
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 1
total_steps: 5
---

# [PLAN-1216] ACE OS-064 包面 Store 投影、剩余前门语法与 future/await 修复

## 变更摘要

承接 [auto-os PLAN-064](../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md) 在 `auto-lang @ 73e9777fdb` + `auto-ui @ 929bf947` 复筛后暴露的 **15 个多单元包面深度阻塞**，按三组共因集中收口：
1. **Store 与跨单元绑定（7 Apps）**：
   - `A01 (auto-kanban)`：`source.age.component-event: on St_LoadCurrent assigns undeclared model field meta`
   - `A18 (018-book-reader)`：`source.age.component-event: on St_ImportBook assigns undeclared model field last_import`
   - `A05 (037-klondike)`：`source.age.component-unsupported: .store.waste_card is not a field of the store declaration (S1)`
   - `A06 (036-tetris)`：`source.age.store-import: cannot project Store declarations in app::tetris_store: source.syntax: expected fn, found store`
   - `A16 (016-calendar)`：`source.age.store-import: cannot project Store declarations in app::calendar_store: source.age.handler-return-value: a widget handler cannot return a value`
   - `A17 (017-chat)`：`source.age.component-unsupported: model has no field store. Declare the store in the same package unit.`
   - `A25 (026-database)`：`source.age.store-import: Store dependency filter_tree conflicts with an import in this widget`
2. **剩余包面前门语法（5 Apps）**：
   - `A04 (auto-term)`、`A10 (jade-edit` 经 `\u{XXXX}` 探针后)、`A14 (014-weather` `module map_view::map_view`)、`A26 (027-file-manager` 经 `\u{1f}/\u{1e}` 探针后)：均命中 `source.syntax: expected fn, found widget`
   - `A13 (013-todo)`：`source.syntax: module app::types: expected field or method, found link`
3. **`future` / `.await` 类型与投影（3 Apps）**：
   - `A19 (023-realworld)`：`source.age.await: app::app:3:1: a deferred ~T value must be explicitly .awaited; do not discard an unawaited future`
   - `A23 (031-paint)`：`source.type-mismatch: app::app:600:24: both operands of == must have the same type (future vs Str)`
   - `A24 (025-sys-monitor)`：`source.type-mismatch: app::app:1:1: field access requires a record-typed value, found future`

## 目标

在不破坏 `ace-core` / `ace-av` 既有合同的前提下，按根因分三组修复上述包面 Store 投影、剩余前门语法与 `future`/`.await` 阻塞，每项补齐独立正反例回归测试（`<=10s/例`），经独立只读复审后合入 `master`。

## 架构方案

- 仅修改 `experimental/ace/`（`crates/core/`、`crates/av/`、`grammars/auto-source.at`）及其测试，不触碰 `crates/`（Category A）。
- 语法改动同步更新 `plan981_grammar_scope.rs` 受影响 profile 的冻结 grammar hash，邻近 profile 保持字节一致。

## 详细设计

1. **Store 与跨单元绑定**：
   - 核查 `age_component.rs` `inline_stores` / `project_store_decls` 对多模块 store 导入（`A06`、`A17`、`A25` 同名冲突消解）、Store 衍生/只读属性与 model 字段集合合并（`A01`、`A05`、`A18`），以及 Store helper/handler 的合法 `return`（`A16`）。
2. **剩余前门语法**：
   - 逐一缩出 `A04`/`A10`/`A14`/`A26` 触发 `expected fn, found widget` 的具体未覆盖语法节点并在 `auto-source.at`（`profiles: [age-package]`）+ `cst/project.rs` 补齐；在类型声明文法补齐 `link` 成员（`A13`）。
3. **`future` / `.await`**：
   - 对齐包面 HTTP/异步调用与 `~T` 返回值在 `on {}` handler 中的自动/显式 `.await` 语义（`A19`、`A23`、`A24`），确保异步结果在比较与字段访问前完成解包且未消费 `future` 诊断准确。

## 验收标准

- AC-01：上述 3 组修复落地且 `ace-core --test conformance` 与 `ace-av --test conformance` 零新增失败。
- AC-02：每项均有独立正反例编译/执行测试（`<=10s/例`），且用 `auto-ui-tool --internal-vm-exec-ace` 实测覆盖对应产品原入口。
- AC-03：独立只读复审 `PASS`（零 workaround），合入 `master` 并清理工作树。

## 执行步骤

- [ ] T-01 创建独立 worktree 并缩出 3 组最小复现用例
- [ ] T-02 实施包面 Store 与跨单元绑定修复（`A01/A05/A06/A16/A17/A18/A25`）
- [ ] T-03 实施剩余前门语法与 `link` 修复（`A04/A10/A13/A14/A26`）
- [ ] T-04 实施 `future` / `.await` 类型修复（`A19/A23/A24`）并补齐全套回归测试
- [ ] T-05 独立只读复审 `PASS` 后合入 `master` 并归档清理
