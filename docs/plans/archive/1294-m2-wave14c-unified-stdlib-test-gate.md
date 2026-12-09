---
plan_id: PLAN-1294
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave14c-unified-stdlib-test-gate
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components:
  - stdlib/ace-stdlib-full-gate
touched_goals:
  - ace-m2-stdlib-wave14

affects:
  - scripts/test-groups.toml
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
current_step: 4
total_steps: 4
---

# [PLAN-1294] Wave 14-C：统一 `cargo t ace-stdlib-full` 标准库回归门禁

## 变更摘要

围绕 [Design 75 §1 Wave 14-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)：
1. 在 `scripts/test-groups.toml` 注册统一固定组 `ace-stdlib-full`，串联 `ace-stdlib-conformance`、`ace-av`（`stdlib_autodown_` + `stdlib_matrix_audit_1235`）与 `ace-abi`（`avc_1219` + `wave13` + `stdlib_autodown_ffi_1293`）。
2. 更新 `docs/specs/stdlib/design/ace-six-backend-matrix.md` 记录 Wave 14 全量测试矩阵与 `cargo t ace-stdlib-full` 入口。

## 目标

提供单条命令 `cargo t ace-stdlib-full` 覆盖标准库全部 129 模块跨端 AutoDown、裸机体积审计与 AV/C + AV/Rust 原生动态库回归。

## 验收标准

- `AC-1`: `cargo t --list` 列出 `ace-stdlib-full` 且 `cargo t infra-fixed` 全绿。
- `AC-2`: `cargo t ace-stdlib-full` 全绿，`python scripts/gen_ace_stdlib_api_docs.py --check` 通过。

## 执行步骤

- [x] `T-01`: (`work`) 分配 `PLAN-1294`，创建 `D:/autostack/.wt/lang-1294/auto-lang`（`plan-1294-dev`）及 `D:/autostack/plan-artifacts/plan-1294/`。
- [x] `T-02`: (`work`) 在 `scripts/test-groups.toml` 添加 `ace-stdlib-full` 固定组并更新 `docs/specs/stdlib/design/ace-six-backend-matrix.md`；在 `stdlib_autodown_runner_1286.rs` 用 `ace_core::link::run_contained_output` 约束 `rustc` 防止 `vctip.exe` 残留。
- [x] `T-03`: (`work`+`review`) 跑通 `cargo t --list`、`cargo t ace-stdlib-full`、`cargo t infra-fixed` 与 `gen_ace_stdlib_api_docs.py --check` 并复审。
- [x] `T-04`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1294`、同步 Design 75 与 Roadmap §45（Wave 14 3/3 完成）、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1294`。

## 验证与复审记录

- `cargo t --list`：列出 `ace-stdlib-full: ACE标准库全套门禁(Conformance+AutoDown六后端+Matrix+FFI)`。
- `python scripts/fixed-tests.py infra-fixed --prepare-only; cargo t infra-fixed`：PASS。
- `python scripts/gen_ace_stdlib_api_docs.py --check`：OK（137689 bytes）。
- `python scripts/fixed-tests.py ace-stdlib-full --prepare-only; cargo t ace-stdlib-full`：PASS（15/15 测试全绿，0 残留子进程）。
- `stage: new` | `plan_id: PLAN-1294` | `plan_revision: 1` | `outcome: pass`
- `stage: review+merge` | `plan_id: PLAN-1294` | `outcome: pass` | `code_commit: 0ce5a8f65d`
