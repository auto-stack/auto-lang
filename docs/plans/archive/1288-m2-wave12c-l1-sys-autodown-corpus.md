---
plan_id: PLAN-1288
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-wave12c-l1-sys-autodown-corpus
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components:
  - stdlib/autodown-sys-corpus
touched_goals:
  - ace-m2-stdlib-wave12

affects:
  - crates/auto-lang/test/cases/stdlib/stdlib.suite.ad
  - crates/auto-lang/test/cases/stdlib/sys/fs_file_path.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/env_time_rand_info.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/process_signal_tty.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/concurrency_thread_atomic.case.ad
  - crates/auto-lang/test/cases/stdlib/sys/net_http_dns_udp_ipc_dl.case.ad
  - experimental/ace/crates/av/tests/cases/stdlib_autodown_runner_1286.rs
current_step: 6
total_steps: 6
---

# [PLAN-1288] Wave 12-C：L1 系统与宿主模块 AutoDown 语料迁移

## 变更摘要

围绕 [Design 75 §1 Wave 12-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，在 `crates/auto-lang/test/cases/stdlib/sys/` 下按 5 大系统能力域沉淀共享 `.case.ad` 语料（接入 `stdlib.suite.ad`）：
1. `fs_file_path.case.ad`（`std.file`、`std.fs`、`std.fsx`、`std.path`）
2. `env_time_rand_info.case.ad`（`std.env`、`std.time`、`std.rand`、`std.info`）
3. `process_signal_tty.case.ad`（`std.process`、`std.signal`、`std.tty`）
4. `concurrency_thread_atomic.case.ad`（`std.thread`、`std.atomic`）
5. `net_http_dns_udp_ipc_dl.case.ad`（`std.http`、`std.netpoll`、`std.udp`、`std.ipc`、`std.dns`、`std.dl`）

并在 `stdlib_autodown_runner_1286.rs` 扩展 `"cli"` / `"server"` / `"sys"` profile 对 `case.modules` 的裁剪支持，新增 `stdlib_autodown_1288_sys_coverage_exact` 断言 L1 19 个系统模块全覆盖且在 `av`（含 `grants:`）、`a2r`、`a2py` 等目标端同源实跑通过。

## 目标

1. 5 个 `sys/*.case.ad` 覆盖 `file`/`fs`/`fsx`/`path`/`env`/`time`/`rand`/`info`/`process`/`signal`/`tty`/`thread`/`atomic`/`http`/`netpoll`/`udp`/`ipc`/`dns`/`dl` 共 19 个 L1 系统模块。
2. `stdlib_autodown_runner_1286`（pure + sys）、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib` 全绿。

## 验收标准

- `AC-1`: `stdlib_autodown_1288_sys_coverage_exact`（19/19 L1 模块）与 `stdlib_autodown_1286_run_universal_corpus` 全绿。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=129`）与 `cargo t ace-stdlib` 全绿。

## 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1288/auto-lang`（分支 `plan-1288-dev`）及 `D:/autostack/plan-artifacts/plan-1288/`。
- [x] `T-02`: (`work`) 编写 `crates/auto-lang/test/cases/stdlib/sys/` 5 个域 `.case.ad` 文件并注册至 `stdlib.suite.ad`。
- [x] `T-03`: (`work`) 更新 `stdlib_autodown_runner_1286.rs` 支持 `cli`/`server`/`sys` `case.modules` 裁剪并新增 `stdlib_autodown_1288_sys_coverage_exact`。
- [x] `T-04`: (`work`) 跑通 `stdlib_autodown_runner_1286`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1288`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1288`。

## 复审记录

- `stage: new` | `plan_id: PLAN-1288` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review` | `commit: 2c3b213ca7`:
  - `stdlib_autodown_1288_sys_coverage_exact`: PASS (19/19 L1 modules covered across 6 `sys/*.case.ad` cases including `core_a2x` on `av`/`a2r`/`a2py`)
  - `stdlib_autodown_1286_run_universal_corpus`: PASS (13 cases total: 7 pure + 6 sys)
  - `stdlib_matrix_audit_1235`: PASS (3/3, `modules=129`, bare-metal PE `[77824, 121856, 86016]`)
  - `cargo t ace-stdlib`: PASS
