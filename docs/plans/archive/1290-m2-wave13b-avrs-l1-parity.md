---
plan_id: PLAN-1290
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave13b-avrs-l1-parity
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

supersedes_spec_components: []
new_spec_components:
  - stdlib/avrs-l1-parity
touched_goals:
  - ace-m2-stdlib-wave13

affects:
  - stdlib/ace/avrs/thread.at
  - stdlib/ace/avrs/thread.rs.at
  - stdlib/ace/avrs/atomic.at
  - stdlib/ace/avrs/atomic.rs.at
  - stdlib/ace/avrs/udp.at
  - stdlib/ace/avrs/udp.rs.at
  - stdlib/ace/avrs/ipc.at
  - stdlib/ace/avrs/ipc.rs.at
  - stdlib/ace/avrs/dns.at
  - stdlib/ace/avrs/dns.rs.at
  - stdlib/ace/avrs/dl.at
  - stdlib/ace/avrs/dl.rs.at
  - stdlib/ace/avrs/fsx.at
  - stdlib/ace/avrs/fsx.rs.at
  - stdlib/ace/avrs/info.at
  - stdlib/ace/avrs/info.rs.at
  - stdlib/ace/avrs/signal.at
  - stdlib/ace/avrs/signal.rs.at
  - stdlib/ace/avrs/tty.at
  - stdlib/ace/avrs/tty.rs.at
  - experimental/ace/crates/abi/tests/cases/avrs_l1_1290.rs
  - experimental/ace/crates/abi/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 6
total_steps: 6
---

# [PLAN-1290] Wave 13-B：`AV/Rust` L1 并发/网络/系统齐平

## 变更摘要

围绕 [Design 75 §1 Wave 13-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `stdlib/ace/avrs/` 补齐 `thread`、`atomic`、`udp`、`ipc`、`dns`、`dl`、`fsx`、`info`、`signal`、`tty` 共 10 个 L1 模块对（12 → 22 模块，保留独有 `tls`），全部采用纯 `std` Rust + checked-frame ABI 签名，并在 `ace-abi` 新增 `wave13b_avrs_l1_1290` 真实 cdylib 编译执行测试。

## 目标

1. 新增 10 个 `AV/Rust` L1 模块（`.at` + `.rs.at`）。
2. `wave13b_avrs_l1_1290`（22 模块清单 + `.at` 契约对齐 + 真实 Rust cdylib 执行）与 `avrs_stdlib_1114` 全绿。
3. 同步更新 `ace-six-backend-matrix.md §2`/`§3` 与 `ace-stdlib-api-reference.md`，`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 验收标准

- `AC-1`: `ace-abi` `wave13b_avrs_l1_1290`（22/22 `avrs` 模块）与 `avrs_stdlib_1114` 全绿。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=129`）与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1290/auto-lang`（分支 `plan-1290-dev`）及 `D:/autostack/plan-artifacts/plan-1290/`。
- [x] `T-02`: (`work`) 在 `stdlib/ace/avrs/` 新增 `thread`/`atomic`/`udp`/`ipc`/`dns`/`dl`/`fsx`/`info`/`signal`/`tty`（`.at` + `.rs.at`）。
- [x] `T-03`: (`work`) 新增 `avrs_l1_1290.rs`（注册至 `conformance.rs`）、更新 `ace-six-backend-matrix.md` 并重新生成 `ace-stdlib-api-reference.md`。
- [x] `T-04`: (`work`) 跑通 `ace-abi`（`wave13b_avrs_l1_1290`、`avrs_stdlib_1114`）、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1290`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1290`。

## 复审记录

- `stage: new` | `plan_id: PLAN-1290` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review` | `commit: a04f8c1c6c`:
  - `wave13b_avrs_l1_1290`: PASS (22/22 `avrs` modules including `tls`, `.at` parity + real Rust cdylib execution)
  - `avrs_stdlib_1114`: PASS (12/12)
  - `stdlib_matrix_audit_1235`: PASS (3/3, `modules=129`)
  - `cargo t ace-stdlib`: PASS
