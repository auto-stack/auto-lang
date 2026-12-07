---
plan_id: PLAN-1291
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave13c-avc-avrs-netpoll-http-parity
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

supersedes_spec_components: []
new_spec_components:
  - stdlib/avc-avrs-l1-full-parity
touched_goals:
  - ace-m2-stdlib-wave13

affects:
  - stdlib/ace/avc/netpoll.at
  - stdlib/ace/avc/netpoll.c.at
  - stdlib/ace/avc/http.at
  - stdlib/ace/avc/http.c.at
  - stdlib/ace/avrs/netpoll.at
  - stdlib/ace/avrs/netpoll.rs.at
  - stdlib/ace/avrs/http.at
  - stdlib/ace/avrs/http.rs.at
  - experimental/ace/crates/abi/tests/cases/avc_1219.rs
  - experimental/ace/crates/abi/tests/cases/avrs_l1_1290.rs
  - crates/auto-lang/test/cases/stdlib/ffi/avc_avrs_l1_parity.case.ad
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 1
total_steps: 6
---

# [PLAN-1291] Wave 13-C：`AV/C` & `AV/Rust` 网络/HTTP 闭环与矩阵齐平

## 变更摘要

围绕 [Design 75 §1 Wave 13-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `stdlib/ace/avc/`（18 → 20 模块）与 `stdlib/ace/avrs/`（22 → 24 模块）同步补齐 `netpoll` 与 `http`（离线确定性 loopback TCP readiness + HTTP/1.1 Server/Client 200 关键路径），新增 `wave13c_avc_avrs_net_http_1291`、`ffi/avc_avrs_l1_parity.case.ad` 与 `stdlib_autodown_1291_ffi_parity_coverage`，升级 `ace-six-backend-matrix.md §2`/`§3` 与 `ace-stdlib-api-reference.md`，实现 `ACE/Native`、`AV/C`、`AV/Rust` 三套标准库 L1 能力面真正齐平（Wave 13 3/3 收官）。

## 目标

1. `stdlib/ace/avc/`（20 模块）与 `stdlib/ace/avrs/`（24 模块）均补齐 `netpoll` 与 `http`。
2. `avc_1219`、`wave13`（`wave13b_avrs_l1_1290` + `wave13c_avc_avrs_net_http_1291`）、`stdlib_autodown_`（含 `stdlib_autodown_1291_ffi_parity_coverage`）、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 验收标准

- `AC-1`: `ace-abi` `avc_1219`（20 `avc` 模块）与 `wave13`（24 `avrs` 模块 + `netpoll`/`http` 实跑）全绿。
- `AC-2`: `stdlib_autodown_`、`stdlib_matrix_audit_1235`（`modules=129`）与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1291/auto-lang`（分支 `plan-1291-dev`）及 `D:/autostack/plan-artifacts/plan-1291/`。
- [ ] `T-02`: (`work`) 在 `stdlib/ace/avc/` 与 `stdlib/ace/avrs/` 新增 `netpoll` 与 `http`（`.at` + `.c.at`/`.rs.at`）。
- [ ] `T-03`: (`work`) 更新 `avc_1219.rs`、`avrs_l1_1290.rs`、`ffi/avc_avrs_l1_parity.case.ad`、`stdlib_autodown_runner_1286.rs`、`ace-six-backend-matrix.md` 并重新生成 `ace-stdlib-api-reference.md`。
- [ ] `T-04`: (`work`) 跑通 `ace-abi`（`avc_1219`、`wave13`）、`ace-av`（`stdlib_autodown_`、`stdlib_matrix_audit_1235`）与 `cargo t ace-stdlib`。
- [ ] `T-05`: (`review`) 独立复审。
- [ ] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1291`、同步 Design 75 与 Roadmap §45（Wave 13 3/3 收官）、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1291`。

## 复审记录

- `stage: new` | `plan_id: PLAN-1291` | `plan_revision: 1` | `outcome: pass`
