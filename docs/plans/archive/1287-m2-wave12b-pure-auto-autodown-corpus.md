---
plan_id: PLAN-1287
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave12b-pure-auto-autodown-corpus
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/autodown-pure-corpus
touched_goals:
  - ace-m2-stdlib-wave12
affects:
  - crates/auto-lang/test/cases/stdlib/stdlib.suite.ad
  - crates/auto-lang/test/cases/stdlib/pure/core_math_text.case.ad
  - crates/auto-lang/test/cases/stdlib/pure/collections_algo.case.ad
  - crates/auto-lang/test/cases/stdlib/pure/encoding_formats.case.ad
  - crates/auto-lang/test/cases/stdlib/pure/crypto_net_wire.case.ad
  - crates/auto-lang/test/cases/stdlib/pure/mcu_embedded.case.ad
  - crates/auto-lang/test/cases/stdlib/pure/devtools_observability.case.ad
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
current_step: 6
total_steps: 6
---

# [PLAN-1287] Wave 12-B：纯 Auto 模块（L0/L2/L3）AutoDown 语料迁移（100% 覆盖 84 模块）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 12-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `crates/auto-lang/test/cases/stdlib/pure/` 下按 6 大能力域沉淀共享 `.case.ad` 语料（并接入 `stdlib.suite.ad`）：
1. `core_math_text.case.ad`
2. `collections_algo.case.ad`
3. `encoding_formats.case.ad`
4. `crypto_net_wire.case.ad`
5. `mcu_embedded.case.ad`
6. `devtools_observability.case.ad`

并在 `stdlib_autodown_runner_1286.rs` 增加程序化覆盖率断言：`pure/*.case.ad` 的 `covers` 并集 100% 覆盖 `stdlib_assembled_files()` 全部 `84` 个纯 Auto 模块，且全部用例在 `av`/`ac`（裸机 PE `<= 524,288` B，零 OS DLL）/`a2r`/`a2py`/`a2c`/`a2ts` 六端同源实跑通过。

## 1. 目标

1. 6 域共享 `.case.ad` 语料 100% 覆盖 `stdlib_assembled_files()` 全部 84 模块。
2. 六端实跑全绿 + 裸机 PE `<= 512 KiB` & 零 OS DLL + `stdlib_matrix_audit_1235` + `cargo t ace-stdlib` 全绿。

## 2. 验收标准

- `AC-1`: `stdlib_autodown_1286_run_universal_corpus` 与 `stdlib_autodown_1287_pure_coverage_exact`（`84/84`）全绿。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=129`）与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1287/auto-lang`（分支 `plan-1287-dev`）及 `D:/autostack/plan-artifacts/plan-1287/`。
- [x] `T-02`: (`work`) 编写 `crates/auto-lang/test/cases/stdlib/pure/` 6 个域 `.case.ad` 文件并注册至 `stdlib.suite.ad`。
- [x] `T-03`: (`work`) 在 `stdlib_autodown_runner_1286.rs` 新增 `84/84` `stdlib_assembled_files()` 覆盖率断言。
- [x] `T-04`: (`work`) 跑通 `stdlib_autodown_runner_1286`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1287`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1287`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1287` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review` | `commit: c9fcc295fc`:
  - `stdlib_autodown_1287_pure_coverage_exact`: PASS (`84/84` `stdlib_assembled_files` covered)
  - `stdlib_autodown_1286_run_universal_corpus`: PASS (7 cases × 6 backends; AC PE bytes: smoke `108032`, core_math_text `100352`, collections_algo `109568`, encoding_formats `84992`, crypto_net_wire `46592`, mcu_embedded `57856`, devtools_observability `100352`, all `<= 524288` B)
  - `stdlib_matrix_audit_1235`: PASS (3/3, `modules=129`)
  - `cargo t ace-stdlib`: PASS
