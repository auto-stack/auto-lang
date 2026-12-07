---
plan_id: PLAN-1289
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave13a-avc-l1-system-primitives
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

supersedes_spec_components: []
new_spec_components:
  - stdlib/avc-l1-system-primitives
touched_goals:
  - ace-m2-stdlib-wave13

affects:
  - stdlib/ace/avc/fsx.at
  - stdlib/ace/avc/fsx.c.at
  - stdlib/ace/avc/info.at
  - stdlib/ace/avc/info.c.at
  - stdlib/ace/avc/tty.at
  - stdlib/ace/avc/tty.c.at
  - stdlib/ace/avc/signal.at
  - stdlib/ace/avc/signal.c.at
  - stdlib/ace/avc/atomic.at
  - stdlib/ace/avc/atomic.c.at
  - stdlib/ace/avc/process.at
  - stdlib/ace/avc/process.c.at
  - experimental/ace/crates/abi/tests/cases/avc_1219.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
current_step: 6
total_steps: 6
---

# [PLAN-1289] Wave 13-A：`AV/C` L1 高级系统原语补齐

## 变更摘要

围绕 [Design 75 §1 Wave 13-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `stdlib/ace/avc/` 补齐 5 个 L1 系统模块对（`fsx`、`info`、`tty`、`signal`、`atomic`）并扩展 `process`（新增 `avc_proc_pipe_capture_len`），使 `AV/C` 从 13 模块提升至 18 模块；所有新增 C FFI 函数严格遵守 checked-frame 签名规范，并通过真实 Windows C DLL 编译执行验证。

## 目标

1. 新增 `fsx`、`info`、`tty`、`signal`、`atomic`（`.at` + `.c.at`）及 `process.c.at` `avc_proc_pipe_capture_len`。
2. `avc_1219`（18 模块清单 + 契约对齐）与 `wave13a_avc_l1_1289` 真实 C DLL 执行全绿。
3. 同步更新 `ace-six-backend-matrix.md §2` `AV/C` 列，`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 验收标准

- `AC-1`: `ace-abi` `avc_1219` 与 `wave13a_avc_l1_1289` 全绿（18/18 `avc` 模块）。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=129`）与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1289/auto-lang`（分支 `plan-1289-dev`）及 `D:/autostack/plan-artifacts/plan-1289/`。
- [x] `T-02`: (`work`) 在 `stdlib/ace/avc/` 新增 `fsx`/`info`/`tty`/`signal`/`atomic`（`.at` + `.c.at`）并扩展 `process.{at,c.at}`。
- [x] `T-03`: (`work`) 更新 `experimental/ace/crates/abi/tests/cases/avc_1219.rs`（18 模块清单 + `wave13a_avc_l1_1289`）与 `ace-six-backend-matrix.md §2`。
- [x] `T-04`: (`work`) 跑通 `ace-abi`（`avc_1219`、`wave13a_avc_l1_1289`）、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1289`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1289`。

## 复审记录

- `stage: new` | `plan_id: PLAN-1289` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review` | `commit: dc7d790b03`:
  - `avc_1219` (3/3: `avc_1219_v01` 18 modules, `avc_1219_v02`, `wave13a_avc_l1_1289`): PASS (`1.29s`)
  - `stdlib_matrix_audit_1235`: PASS (3/3, `modules=129`, `gen_ace_stdlib_api_docs.py --check` `136859 bytes`)
  - `cargo t ace-stdlib`: PASS
