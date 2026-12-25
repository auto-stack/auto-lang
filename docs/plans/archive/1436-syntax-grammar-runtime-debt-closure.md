---
plan_id: PLAN-1436
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: syntax-grammar-runtime-debt-closure
author: [Antigravity]
created_at: 2026-12-23
updated_at: 2026-12-23

supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-syntax-grammar, ace-syntax-runtime]
current_step: 4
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

- [x] **T-01**：修复 `D-1435-01`（多子步脱糖、`FirstSets` 可空前缀、epsilon 坐标）
- [x] **T-02**：修复 `D-1435-02`（增量嫁接覆盖范围与 `end_list_step` EOF flush）
- [x] **T-03**：补齐定向回归单测并跑通 `cargo t ace-syntax`、`cargo t ace-source-syntax-927` 与 `auto-parser` 全量回归
- [x] **T-04**：独立复审、合入 `master`、关闭 `D-1435-01`/`D-1435-02` 并归档清理

## 4. 验证计划

- `cargo t ace-syntax`
- `cargo t ace-source-syntax-927`
- `auto-parser`: `cargo test -p auto-parser-core` + `plan005`/`plan007`/`plan008`/`plan023`/`plan024`/`plan025`

## 7. 验证记录

- 合并提交：`e0ed4efab2` (`plan-1436-dev`) → `d51298ef65` (`master`)。
- `ace-syntax` 全组（`cargo test -p ace-syntax-grammar -p ace-syntax-runtime -p ace-syntax-core -p ace-syntax-artifacts --lib --tests --offline -j 4`）：**187/187 PASS**（触面 crate 零警告）
  - `ace-syntax-artifacts`: 0 lib + 32 conformance PASS (91.52s)
  - `ace-syntax-core`: 0 lib + 31 conformance PASS (17.34s)
  - `ace-syntax-grammar`: 1 lib (`d1435_01_multi_child_opt_and_many_desugar_and_nest`) + 60 conformance + 5 overlay PASS (1.30s)
  - `ace-syntax-runtime`: 51 lib (含 `d1435_01_empty_production_with_pending_trivia_is_lossless`、`d1435_01_first_sets_penetrates_nullable_repeat_prefix`、`d1435_02_eof_open_many_decl_graft_matches_fresh`) + 7 `autodown_mixed_editing` PASS (0.02s)
- `ace-source-syntax-927`（`cargo test -p ace-core --test conformance --offline -j 4`）：**1263/1263 PASS** (4.17s)
- `auto-parser` 跨仓回归（针对 `.wt/lang-1436/auto-lang`）：`auto-parser-core` **23/23 PASS**；`plan005` 4/4、`plan007` 4/4、`plan008` 2/2、`plan023` 1/1、`plan024` 3/3、`plan025` 3/3 全绿。

## 9. 复审记录

- 逐项核对 4 处根因修复与 4 条新增回归单测全部命中并全绿；无 workaround、无残余调试打印、触面 crate 零新增编译警告。
- 单子步 `opt`/`many` 保留零合成规则快路径，兼容所有既有 APG 产物；`KNOWN-DEBT-AND-RISKS.md` 中 `D-1435-01` 与 `D-1435-02` 已置 `CLOSED`。
