---
plan_id: PLAN-1278
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave9b-bigint-decimal-stats-linalg
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/bigint
  - stdlib/asm/decimal
  - stdlib/asm/stats
  - stdlib/asm/linalg
touched_goals:
  - ace-m2-stdlib-wave9
affects:
  - stdlib/ace/asm/bigint.at
  - stdlib/ace/asm/decimal.at
  - stdlib/ace/asm/stats.at
  - stdlib/ace/asm/linalg.at
  - experimental/ace/crates/a2x-c/src/lower_coll.rs
  - experimental/ace/crates/a2x-rust/src/coll.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave9b_numerics_1278.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1278] Wave 9-B：`std.bigint` + `std.decimal` + `std.stats` + `std.linalg`

## 0. 变更摘要

围绕 [Design 75 §1 Wave 9-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-四波演进总览与优先级wave-8--wave-11)，新增 4 个纯 Auto 零 OS 标准库模块（`stdlib_assembled_files` `58 → 62`，全库 `103 → 107`）：
1. `std.bigint`（任意精度整数 + 模幂与 GCD）
2. `std.decimal`（精确十进制小数与银行家舍入）
3. `std.stats`（基础统计、分位数、协方差、皮尔逊相关与线性回归）
4. `std.linalg`（复数运算、向量/矩阵乘法/转置/行列式/高斯消元求解与基-2 FFT/IFFT）

## 1. 目标

1. 全部 4 个模块零 OS/平台依赖、仅依赖纯 Auto 基础模块。
2. 全部 4 个模块在 **AV / AC 裸机 PE（`<= 512 KiB`，零额外 OS DLL）/ A2R / A2PY / A2C / A2TS** 六端同 oracle 实跑通过。
3. 同步更新 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1`、`stdlib_a2c_a2ts_1256.rs` 与 `gen_ace_stdlib_api_docs.py --check`。

## 2. 验收标准

- `AC-1`: `wave9b_numerics_1278` 六端实跑全绿，AC 裸机 PE `<= 512 KiB` 且零 OS DLL。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=107`）与 `gen_ace_stdlib_api_docs.py --check` 全绿。
- `AC-3`: `ace-core stdlib::tests` 与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1278/auto-lang`（分支 `plan-1278-dev`）及 `D:/autostack/plan-artifacts/plan-1278/`。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/{bigint,decimal,stats,linalg}.at`。
- [x] `T-03`: (`work`) 接入 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1` 与 `stdlib_a2c_a2ts_1256.rs`，重生成 API 文档并校验 `--check`。
- [x] `T-04`: (`work`) 编写 `wave9b_numerics_1278.rs` 覆盖六端实跑与裸机 PE 门禁。
- [x] `T-05`: (`work`) 跑通 `ace-core stdlib::tests`、`wave9b_numerics_1278`、`stdlib_matrix_audit_1235`、`stdlib_1256_all_` 与 `cargo t ace-stdlib`。
- [x] `T-06`: (`review`) 独立复审。
- [x] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1278`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1278`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1278` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `outcome: pass`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-c` -> `11 passed; 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib` -> pass
  - `python scripts/gen_ace_stdlib_api_docs.py --check` -> OK (`114535` bytes)
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture` -> `4 passed; 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance wave9b_numerics_1278 -- --nocapture --test-threads=1` -> `1 passed; 0 failed` (`wave9b_bigint` PE=`192000` B, `wave9b_decimal` PE=`248320` B, `wave9b_stats` PE=`86016` B, `wave9b_linalg` PE=`114176` B; all `<= 524288` B, zero OS DLLs; AV/AC/A2R/A2PY/A2C/A2TS all pass)
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1` -> `3 passed; 0 failed` (`modules=107`)
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_1256_all_ -- --nocapture --test-threads=1` -> `1 passed; 0 failed`
  - `cargo t ace-stdlib` -> `PASS: ace-stdlib`
