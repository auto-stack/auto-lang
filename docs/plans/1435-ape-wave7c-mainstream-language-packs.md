---
plan_id: PLAN-1435
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: ape-wave7c-mainstream-language-packs
author: [Antigravity]
created_at: 2026-12-22
updated_at: 2026-12-22

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 0
total_steps: 5
depends_on: [PLAN-1434]
paired_with: auto-parser/PLAN-025
---

# [PLAN-1435] ape-wave7c-mainstream-language-packs

## 0. 变更摘要

落地 **APE Wave VII-C**（配对 `auto-parser` Phase 9C `PLAN-025`）：在 `PLAN-1433`/`PLAN-1434` 底座就绪后，将 **P0**（Python 3、C99/C11、Shell/Bash）与 **P1**（JavaScript/TypeScript、Lua、Go、Rust 轻量版）生产级 `.apepkg` 语言包接入 AutoEdit 真窗进行热插拔、增量编辑与资源基准（RSS / 冷启 / 100KB+ 局部编辑 p95 延迟 / 卸载归零）验收。

## 1. 目标

- 全部 7 套主流语言 `.apepkg` 均经 `auto-parser pack-all` / `verify-dist` 签发并被 AutoEdit `PackageStore::for_host("autoedit")` 无缝加载；
- 在无外部 LSP 的前提下提供开箱即用的视口高亮、混合注入、语法折叠、嵌套树状大纲、`ERROR`/`MISSING` 诊断及 Tier A 声明跳转/引用；
- 输出实测基准报告，对比同工程挂接外部 LSP（如 `pyright`/`clangd`/`rust-analyzer`）的常驻内存与延迟差异。

## 2. 架构方案

- 语法定义、查询文件（`highlights.at`/`folds.at`/`outline.at`/`symbols.at`）与语料测试归 `auto-parser/PLAN-025` 主责；
- 本计划主责 `auto-ape`/`auto-ui-runtime`/`auto-edit` 宿主侧真实 `.apepkg` 分发验收、大文件实测、跨包切换与卸载回收验证。

## 3. 技术栈

`auto-ape`、`auto-ui-runtime`、`auto-edit`；消费 `auto-parser/PLAN-025` `dist/*.apepkg`。

## 4. 需求分析与背景调查

- 承接 [Design 70 §13](../design/70-auto-plugin-engine.md#13-wave-vii-parsergen-增量-csttier-a-轻量符号引擎与三层语言智能架构ape--autoedit--可选-lsp)、[PLAN-1433](1433-ape-wave7a-editor-parser-cst.md)、[PLAN-1434](1434-ape-wave7b-tier-a-symbols-and-nav.md)；配对设计 [auto-parser Design 07 §4](../../../auto-parser/docs/design/07-ape-editor-cst-and-lightweight-language-intelligence.md)。

## 5. 详细设计

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

（本计划为语言包矩阵接入与资源基准验收，无新增 APE 宿主协议契约；如实测暴露 `editor.parser/v1` 或 `SYM1` 限制，回填 `SD-*`。）

## 6. 测试设计

- **V-01**：P0（Python 3、C99/C11、Shell/Bash）`.apepkg` 在 AutoEdit 真窗完成打开/高亮/折叠/嵌套大纲/语法诊断/跨文件导入跳转全链路验证。
- **V-02**：P1（JS/TS、Lua、Go、Rust 轻量版）`.apepkg` 在 AutoEdit 真窗完成同上验证，确认 Rust/Go 明确走 Tier 0/1 且不自动拉起 `rust-analyzer`/`gopls`。
- **V-03**：100KB+ 典型源码局部编辑 p95 延迟与多语言包并行驻留 RSS 基准测量达标（对比外部 LSP 降 1～2 个数量级），并记录可复现数据。
- **V-04**：热更新、坏包保旧、撤销授权与卸载后存活 `ParserSession`/内存回收归零。

## 7. 验收标准

- [ ] V-01..V-04 全部实测通过并附基准数据
- [ ] 配对计划 `auto-parser/PLAN-025` 完成归档

## 8. 执行步骤

- [ ] T-01：接入 P0 三套 `.apepkg`（Python 3 / C / Shell）并跑真窗验收
- [ ] T-02：接入 P1 四套 `.apepkg`（JS-TS / Lua / Go / Rust）并跑真窗验收
- [ ] T-03：执行 100KB+ 延迟、RSS 与对比外部 LSP 基准实测
- [ ] T-04：修复联调发现的边界并固化自动化回归
- [ ] T-05：独立复审、合入与归档清理

## 9. 复审记录

- 2026-12-22 · stage: drafting · PLAN-1435 r1 · 分配编号并立项，依赖 `PLAN-1434` 与 `auto-parser/PLAN-025`。
