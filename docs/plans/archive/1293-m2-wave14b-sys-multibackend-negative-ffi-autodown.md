---
plan_id: PLAN-1293
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave14b-sys-multibackend-negative-ffi-autodown
author: []
created_at: 2026-12-08
updated_at: 2026-12-08

supersedes_spec_components: []
new_spec_components:
  - stdlib/autodown-sys-neg-ffi
touched_goals:
  - ace-m2-stdlib-wave14

affects:
  - crates/auto-lang/test/cases/stdlib/stdlib.suite.ad
  - crates/auto-lang/test/cases/stdlib/sys/core_a2x.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/file_fs_a2x.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/negative_grants.case.ad
  - crates/auto-lang/test/cases/stdlib/ffi/ffi.suite.ad
  - crates/auto-lang/test/cases/stdlib/ffi/avc_l1_full.case.ad
  - crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
  - experimental/ace/crates/abi/tests/cases/stdlib_autodown_ffi_1293.rs
  - experimental/ace/crates/abi/tests/conformance.rs
current_step: 6
total_steps: 6
---

# [PLAN-1293] Wave 14-B：L1 多端实跑、权限负控与可执行 FFI AutoDown 语料

## 变更摘要

围绕 [Design 75 §1 Wave 14-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)：
1. `stdlib_autodown_runner_1286.rs` 新增 `expect_error` 负控断言与 `ac` 系统能力集编译执行（`build_checked_with_capabilities`）。
2. `sys/` 扩展 `core_a2x`（`av`/`ac`/`a2r`/`a2py`）、新增 `file_fs_a2x.case.ad`（四端实跑含文件缺失反例）与 `negative_grants.case.ad`（3 条 `host.unauthorized` fail-closed 负控）。
3. `ffi/` 新增 `ffi.suite.ad`、`avc_l1_full.case.ad`（`AV/C` 20 模块正反例）与 `avrs_l1_full.case.ad`（`AV/Rust` 22 纯 std 模块正反例，Runner 同步校验 `delivered_avrs_modules == 24` 含 `json`/`tls`），并在 `ace-abi` 新增 `stdlib_autodown_ffi_1293.rs` 直接编译执行真实 Windows C DLL 与 Rust cdylib。

## 目标

1. L1 `sys` 语料实现 `av` + `ac` + `a2r` + `a2py` 多端实跑与 `host.unauthorized` 负控闭环。
2. FFI `ffi.suite.ad` 实现从 `.case.ad` 直接驱动 `AV/C`（20）与 `AV/Rust`（24）原生动态库实跑。

## 验收标准

- `AC-1`: `ace-abi` `stdlib_autodown_ffi_1293` 全绿。
- `AC-2`: `ace-av` `stdlib_autodown_`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1293/auto-lang`（分支 `plan-1293-dev`）及 `D:/autostack/plan-artifacts/plan-1293/`。
- [x] `T-02`: (`work`) 扩展 `stdlib_autodown_runner_1286.rs` 支持 `expect_error` 与 `ac` `build_checked_with_capabilities`。
- [x] `T-03`: (`work`) 更新/新增 `sys/{core_a2x,file_fs_a2x,negative_grants}.case.ad` 并注册至 `stdlib.suite.ad`。
- [x] `T-04`: (`work`) 新增 `ffi/{ffi.suite.ad,avc_l1_full.case.ad,avrs_l1_full.case.ad}` 与 `ace-abi` `stdlib_autodown_ffi_1293.rs`。
- [x] `T-05`: (`work`+`review`) 跑通 `stdlib_autodown_ffi_1293`、`stdlib_autodown_`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 并复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1293`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1293`。

## 验证与复审记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293 -- --nocapture`：1/1 PASS（1.93s；`avc`=20 模块、`avrs`=24 模块，22 纯 std 实跑 + `json`/`tls` 校验）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_autodown_ -- --nocapture`：4/4 PASS（462.20s；23 条 AutoDown 用例覆盖 103 模块，`84/84` 纯 Auto 六端 + `19/19` L1 系统模块 + `sys/core_a2x` & `sys/file_fs_a2x` 四端实跑 + 3 条 `host.unauthorized` fail-closed 负控）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture`：3/3 PASS（2.37s；`modules=129`，`sizes=[77824, 121856, 86016]`）。
- `python scripts/fixed-tests.py ace-stdlib --prepare-only; cargo t ace-stdlib`：PASS。
- `stage: new` | `plan_id: PLAN-1293` | `plan_revision: 1` | `outcome: pass`
- `stage: review+merge` | `plan_id: PLAN-1293` | `outcome: pass` | `code_commit: 7a77581e30`
