---
plan_id: PLAN-1292
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave14a-pure-auto-84-deep-autodown
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

supersedes_spec_components: []
new_spec_components:
  - stdlib/autodown-pure-84-deep
touched_goals:
  - ace-m2-stdlib-wave14

affects:
  - crates/auto-lang/test/cases/stdlib/stdlib.suite.ad
  - crates/auto-lang/test/cases/stdlib/pure/
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
current_step: 6
total_steps: 6
---

# [PLAN-1292] Wave 14-A：84/84 纯 Auto 深度 AutoDown 语料（真实 `use` 实跑 + 正反例）

## 变更摘要

围绕 [Design 75 §1 Wave 14-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，升级 `stdlib_autodown_runner_1286.rs` 与 `crates/auto-lang/test/cases/stdlib/pure/` 语料：
1. Runner 新增 `extract_std_uses` 与 `retain_transitive_stdlib`（自动推导精确传递依赖闭包，无需手工维护 `modules:` 清单）。
2. `stdlib_autodown_1287_pure_coverage_exact` 除校验 `covers` 并集 `== 84/84` 外，**额外校验 `pure/*.case.ad` 源码真实 `use std.<mod>.*` 并集 `== 84/84`**。
3. 在 `pure/` 下编写 12 组深度域用例（覆盖全部 84 个纯 Auto 模块，每模块均含真实 API 调用与边界/反例断言），并在 `av`/`ac`/`a2r`/`a2py`/`a2c`/`a2ts` 六端同源实跑通过。

## 目标

1. 84/84 纯 Auto 模块全部进入 `.case.ad` 源码真实 `use` 调用与六端实跑。
2. 裸机 PE 体积 `<= 524,288` B 且零额外 OS DLL。

## 验收标准

- `AC-1`: `stdlib_autodown_`（含真实 `use` 84/84 断言与 13 个纯 Auto 用例 × 6 端）全绿。
- `AC-2`: `stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1292/auto-lang`（分支 `plan-1292-dev`）及 `D:/autostack/plan-artifacts/plan-1292/`。
- [x] `T-02`: (`work`) 升级 `stdlib_autodown_runner_1286.rs`（`extract_std_uses`、`retain_transitive_stdlib`、真实 `use` 84/84 覆盖率断言）。
- [x] `T-03`: (`work`) 编写 12 个深度 `pure/*.case.ad` 用例并更新 `stdlib.suite.ad`。
- [x] `T-04`: (`work`) 跑通 `stdlib_autodown_`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1292`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1292`。

## 复审记录

- `stage: new` | `plan_id: PLAN-1292` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review` | `commit: 3645972886`:
  - `stdlib_autodown_`: PASS (4/4; `1287` `covers` & genuine `use std.<mod>.*` == `84/84`; 19 cases across 6 backends PASS; AC PE bytes `<= 475,136` B, zero OS DLLs)
  - `stdlib_matrix_audit_1235`: PASS (3/3, `modules=129`)
  - `cargo t ace-stdlib`: PASS
