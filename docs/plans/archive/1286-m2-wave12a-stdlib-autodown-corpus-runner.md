---
plan_id: PLAN-1286
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave12a-stdlib-autodown-corpus-runner
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/autodown-corpus-runner
touched_goals:
  - ace-m2-stdlib-wave12
affects:
  - crates/auto-lang/test/cases/stdlib/stdlib.suite.ad
  - crates/auto-lang/test/cases/stdlib/pure/smoke.case.ad
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
  - experimental/ace/crates/av/tests/conformance.rs
current_step: 1
total_steps: 6
---

# [PLAN-1286] Wave 12-A：标准库 AutoDown 语料规范与多端 Runner

## 0. 变更摘要

围绕 [Design 75 §1 Wave 12-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `crates/auto-lang/test/cases/stdlib/` 建立统一的标准库跨端 AutoDown 语料库与同源多端 Runner：
1. `crates/auto-lang/test/cases/stdlib/stdlib.suite.ad`：采用 `autolang.suite/2` schema（对齐 `scheduler.suite.ad`），声明标准库同源多端测试集。
2. `crates/auto-lang/test/cases/stdlib/pure/smoke.case.ad`：种子语料（包含 `id`/`tags`/`### Auto` 源码块/`### Probe stdlib-multi` 断言元数据：`backends`、`modules`、`profile`、`exit`、`max_pe_bytes`、`zero_os_dlls`、`grants`）。
3. `experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs`：解析 `stdlib.suite.ad` 与 `include` 的 `.case.ad` 文件，按用例声明的 `backends`（`av`/`ac`/`a2r`/`a2py`/`a2c`/`a2ts` + `avc`/`avrs` 钩子）统一编译与实跑验证。

## 1. 目标

1. 建立 `stdlib.suite.ad` 与 `.case.ad` 统一作者格式，作为后续 Wave 12-B/C 与 Wave 13 的唯一语料源。
2. `stdlib_autodown_runner_1286` 在 6 端实跑通过种子语料，并完成裸机 PE 体积与零 OS DLL 审计。

## 2. 验收标准

- `AC-1`: `stdlib.suite.ad` 解析无误，`pure/smoke.case.ad` 在 `av`/`ac`/`a2r`/`a2py`/`a2c`/`a2ts` 全绿。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=129`）、`gen_ace_stdlib_api_docs.py --check`、`cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1286/auto-lang`（分支 `plan-1286-dev`）及 `D:/autostack/plan-artifacts/plan-1286/`。
- [x] `T-02`: (`work`) 编写 `crates/auto-lang/test/cases/stdlib/stdlib.suite.ad` 与 `pure/smoke.case.ad`。
- [x] `T-03`: (`work`) 实现 `experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs` 并注册至 `conformance.rs`。
- [x] `T-04`: (`work`) 跑通 `stdlib_autodown_runner_1286`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1286`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1286`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1286` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review/merge` | 代码提交 `b55f0f2876`（rebase 后 `--ff-only` 合入 `master`）：
  - `stdlib_autodown_runner_1286`：PASS（`ace.stdlib.pure.smoke` 在 `AV`/`AC PE_BYTES=108032 <= 524288`/`A2R`/`A2PY`/`A2C`/`A2TS` 六端全绿，零 OS DLL）。
  - `stdlib_matrix_audit_1235`：3/3 PASS（`modules=129`）。
  - `cargo t ace-stdlib`：PASS。
