---
plan_id: PLAN-1237
status: drafting                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-structured-error-and-test-bench-framework
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-error-and-testing.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/error
  - stdlib/asm/testing
touched_goals:
  - ace-m2-stdlib-wave5
  - ace-m2-error-and-testing
affects:
  - stdlib/ace/asm/error.at
  - stdlib/ace/asm/testing.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 0
total_steps: 7
---

# [PLAN-1237] M2 `std.error` 结构化错误链与 `std.testing` 测试/基准框架（Wave 5-B）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 5](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 交付两项纯 Auto 零 OS 依赖积木：
1. `std.error`：统一错误类别（`INVALID_ARG`/`NOT_FOUND`/`OUT_OF_BOUNDS`/`TIMEOUT`/`CANCELLED`/`IO`/`AUTH`/`OVERFLOW`/`STATE`/`PROTOCOL`/`INTERNAL`）、因果链存储与 `err_is_kind`/`err_is_code`/`err_format_chain`；
2. `std.testing`：测试套件与结构化 diff 断言（`i32`/`Str`/`f64`/`List<int>` 字节序列）、文本/JSON 报告、零 OS 基准统计（min/max/mean/p50/p95）与基于 `std.prng` 的确定性模糊输入生成器。

## 1. 目标

1. 交付 `stdlib/ace/asm/{error,testing}.at` 并接入 `stdlib.rs` 注册表，零 `sys.*` 导入。
2. 编写 `docs/specs/stdlib/design/ace-error-and-testing.md`，同步六端矩阵与 API 参考手册。
3. 交付 `experimental/ace/crates/av/tests/cases/error_testing_1237.rs`，完成 AV、原生 AC PE 与 A2R（`rustc --edition 2021`）三端实跑。

## 2. 验收标准

- `AC-1`: `std.error` 错误链创建、多层包装、类别/错误码匹配与格式化输出在 AV/AC PE/A2R 三端一致。
- `AC-2`: `std.testing` 套件、断言失败 diff 记录、JSON 报告、基准统计（`p50`/`p95`）与模糊生成器在 AV/AC PE/A2R 通过，AC PE `<= 512 KiB` 且零额外系统 DLL。
- `AC-3`: `stdlib_matrix_audit_1235`、`ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x` 全绿，单测均 `<= 10.0s`。

## 3. 执行步骤

- [ ] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1237/auto-lang`（`plan-1237-dev`）及 `D:/autostack/plan-artifacts/plan-1237/`。
- [ ] `T-02`: (`work`) 实现 `stdlib/ace/asm/{error,testing}.at` 并注册至 `stdlib.rs`。
- [ ] `T-03`: (`work`) 编写 `docs/specs/stdlib/design/ace-error-and-testing.md`，更新六端矩阵并重生成 API 手册。
- [ ] `T-04`: (`work`) 编写 `experimental/ace/crates/av/tests/cases/error_testing_1237.rs` 并接入 `conformance.rs`。
- [ ] `T-05`: (`work`) 跑通 `error_testing_1237`（AV/AC PE/A2R 三端）与 `stdlib_matrix_audit_1235`。
- [ ] `T-06`: (`work`) 跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [ ] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 PLAN-1237 并更新 Design 74 & Roadmap §44，清理 worktree。

## 4. 复审记录

- `stage: new` | `plan_id: PLAN-1237` | `plan_revision: 1` | `outcome: pass`
