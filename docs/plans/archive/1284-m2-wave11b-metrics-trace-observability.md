---
plan_id: PLAN-1284
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave11b-metrics-trace-observability
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/metrics
  - stdlib/trace
touched_goals:
  - ace-m2-stdlib-wave11
affects:
  - stdlib/ace/asm/metrics.at
  - stdlib/ace/asm/trace.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave11b_observability_1284.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 1
total_steps: 6
---

# [PLAN-1284] Wave 11-B：原生可观测性（`std.metrics` / `std.trace`）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 11-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13) 实现 2 个纯 Auto 零 OS 依赖可观测性模块（`126 → 128`）：
1. `std.metrics`（`stdlib/ace/asm/metrics.at`）：Counter、Gauge、Histogram（分桶/总和/计数）注册表与 Prometheus exposition 文本格式导出（`# TYPE`/`# HELP`/buckets/`+Inf`）。
2. `std.trace`（`stdlib/ace/asm/trace.at`）：W3C `traceparent`（`00-<32hex>-<16hex>-<2hex>`）解析/校验/生成、Span 树（`start`/`end`/父子关系/status/耗时）与结构化日志行关联（兼容 `std.log`）。

## 1. 目标

1. 四位一体接线：`stdlib.rs`、`source-query`、`ace-six-backend-matrix.md`、`stdlib_a2c_a2ts_1256.rs`、`gen_ace_stdlib_api_docs.py`。
2. 六端同源实跑全绿：`AV`、`AC` 裸机 PE（`<= 512 KiB`，零 OS DLL）、`A2R`、`A2PY`、`A2C`、`A2TS`。

## 2. 验收标准

- `AC-1`: `wave11b_observability_1284` 覆盖 `std.metrics` 与 `std.trace` 在 6 端实跑通过，裸机 PE `<= 524,288` B 且零 `ws2_32.dll`/`advapi32.dll`/`bcrypt.dll`。
- `AC-2`: `gen_ace_stdlib_api_docs.py --check`、`ace-core stdlib::tests`、`stdlib_matrix_audit_1235`（`modules=128`）、`stdlib_1256_all_`（`83/83`）、`cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1284/auto-lang`（分支 `plan-1284-dev`）及 `D:/autostack/plan-artifacts/plan-1284/`。
- [x] `T-02`: (`work`) 编写 `stdlib/ace/asm/{metrics,trace}.at`。
- [x] `T-03`: (`work`) 接线 `stdlib.rs`、`source-query`、`ace-six-backend-matrix.md`、`stdlib_a2c_a2ts_1256.rs`，并运行 `gen_ace_stdlib_api_docs.py`。
- [x] `T-04`: (`work`) 编写 `wave11b_observability_1284.rs` 并跑通全量验证门禁。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1284`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1284`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1284` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review/merge` | 代码提交 `9d6da42b21`（`--ff-only` 合入 `master`）：
  - `gen_ace_stdlib_api_docs.py --check`：OK（`132762 bytes`）。
  - `cargo test -p ace-core stdlib::tests`：4/4 PASS。
  - `wave11b_observability_1284`：PASS（`wave11b_obs AC PE_BYTES=228864 <= 524288`、`AV`/`AC`/`A2R`/`A2PY`/`A2C`/`A2TS` 六端全绿，零 OS DLL）。
  - `stdlib_matrix_audit_1235`：3/3 PASS（`modules=128`）。
  - `stdlib_1256_all_`：PASS（`83/83` `stdlib_assembled_files`）。
  - `cargo t ace-stdlib`：PASS。
