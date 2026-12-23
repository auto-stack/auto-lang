---
plan_id: PLAN-1436
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: syntax-grammar-runtime-debt-closure
author: [Antigravity]
created_at: 2026-12-23
updated_at: 2026-12-23

supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-syntax-grammar, ace-syntax-runtime]
current_step: 1
total_steps: 4
depends_on: [PLAN-1435]
---

# [PLAN-1436] syntax-grammar-runtime-debt-closure

## 0. 变更摘要

关闭 `KNOWN-DEBT-AND-RISKS.md` 登记的两条 Wave VII-C 上游语法/运行时限制：`D-1435-01`（`ace-syntax-grammar` 多子步 `opt`/`many`/`list`/`list-nl` 静默截断、`FirstSets::compute` 未穿透可空重复前缀、`alloc_node` 空产生式在 pending trivia 之后落位）与 `D-1435-02`（`ace-syntax-runtime` 顶层开放 `many` 声明在 EOF 增量嫁接时与 fresh 全量树分叉）。

## 1. 目标

- 多子步 `opt`/`many`/`list`/`list-nl` 自动脱糖为确定性匿名顺序规则（单子步保持零开销零字节变化，空包装报错，嵌套合法，全可空循环由 `check_grammar` 拦截）。
- `FirstSets::compute` 正确穿透 `Repeat::{Optional,ZeroOrMore,ListPlain,ListNewline}` 可空前缀。
- `alloc_node` 空产生式在 `self.pending` 非空时锚定到 pending trivia 之前，保证 `assert_lossless` 零 gap/overlap。
- 增量编辑嫁接（`edit/mod.rs`）正确计入节点尾随 trivia 覆盖区间；`end_list_step` EOF 尾随 trivia flush 仅在根帧执行，消除 EOF 开放 `many` 声明嫁接分叉。

## 2. 架构方案

- `crates/syntax-grammar/src/lib.rs`：`parse_steps_node` 递归辅助函数；单子步保持原路径，多子步（≥2 启用子节点）生成 `__group_{parent_rule_name}_{idx}` 合成规则，并在 `check_grammar` 前并入 `rules`/`rule_expects`/`rule_origins`。
- `crates/syntax-runtime/src/parse/mod.rs`：`FirstSets::compute` 穿透重复可空步；`alloc_node` 使用 `self.pending.first()` 定位零宽 epsilon；`end_list_step` EOF flush 限 `self.stack.len() == 1`。
- `crates/syntax-runtime/src/edit/mod.rs`：新增迭代辅助 `last_token_leaf_end`，嫁接相交判定与 `token_span_for` 均使用含前导/尾随 trivia 的完整覆盖区间 `[cover_start, cover_end)`。

## 3. 任务清单

- [ ] **T-01**：修复 `D-1435-01`（多子步脱糖、`FirstSets` 可空前缀、epsilon 坐标）
- [ ] **T-02**：修复 `D-1435-02`（增量嫁接覆盖范围与 `end_list_step` EOF flush）
- [ ] **T-03**：补齐定向回归单测并跑通 `cargo t ace-syntax`、`cargo t ace-source-syntax-927` 与 `auto-parser` 全量回归
- [ ] **T-04**：独立复审、合入 `master`、关闭 `D-1435-01`/`D-1435-02` 并归档清理

## 4. 验证计划

- `cargo t ace-syntax`
- `cargo t ace-source-syntax-927`
- `auto-parser`: `cargo test -p auto-parser-core` + `plan005`/`plan007`/`plan008`/`plan023`/`plan024`/`plan025`

## 7. 验证记录

（执行后回填）

## 9. 复审记录

（独立复审后回填）
