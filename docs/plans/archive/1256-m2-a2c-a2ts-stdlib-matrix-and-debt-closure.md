---
plan_id: PLAN-1256
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-a2c-a2ts-stdlib-matrix-and-debt-closure
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - ace-a2x-c/stdlib-matrix-closure
  - ace-a2x-ts/stdlib-matrix-closure
touched_goals:
  - ace-m2-stdlib-wave8
  - ace-a2c-a2ts-matrix-closure
affects:
  - experimental/ace/crates/a2x-c/src/admitted_text.rs
  - experimental/ace/crates/a2x-c/src/runtime.rs
  - experimental/ace/crates/a2x-c/tests/
  - experimental/ace/crates/a2x-ts/src/
  - experimental/ace/crates/a2x-ts/tests/
  - experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/plans/KNOWN-DEBT-AND-RISKS.md
current_step: 7
total_steps: 7
---

# [PLAN-1256] Wave 8-B：`A2C` 与 `A2TS` 纳入标准库矩阵并清债

## 0. 变更摘要

围绕 [Design 75 §1 Wave 8-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-四波演进总览与优先级wave-8--wave-11)，将 **54 个纯 Auto 零 OS 标准库模块**（`stdlib_assembled_files`）的实跑验证扩展到 **A2C**（`CTargetProvider` + MSVC `cl`）与 **A2TS**（`TypeScriptTargetProvider` / `JavaScriptTargetProvider` + `Node.js`），并排查/清理 `ace-a2x-c` 与 `a2ts` 相关既知债务：
1. **A2C 54 模块闭环**：核查 `ace-a2x-c` 对 L0–L3 纯 Auto 模块（含 `collections`、`regex`、`crypto`/`cryptox`、`tar`/`zipwrite`/`db`/`specs` 等）的降落与 C11 编译执行，修复发现的 C runtime/lowering 边界问题，并核验 `admitted_text::tests::runtime_admission_preserves_bytes_and_the_certification_pin`。
2. **A2TS 54 模块闭环**：核查 `ace-a2x-ts` 对 54 个纯 Auto 模块的 TypeScript/ESM JavaScript 降落与真实 `node v25.2.1` 执行；同时在 `KNOWN-DEBT-AND-RISKS.md` 中清晰区分 ACE `ace-a2x-ts` 实跑闭环与旧 `tests/a2ts_tests.rs` 金样漂移（`D-1066-A2TS-GOLDEN`，未经用户授权不静默改写旧金样）。
3. **矩阵与审计门禁**：在 [ace-six-backend-matrix.md §1](../specs/stdlib/design/ace-six-backend-matrix.md#1-l0--l2--l3-纯-auto-装配模块stdlib_assembled_files零-os-依赖) 新增 `A2C` 与 `A2TS` 列并同步 [stdlib_matrix_audit_1235.rs](../../experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs) 完整性断言。

## 1. 目标

1. `A2C`（MSVC `cl` 真实编译执行）与 `A2TS`（`node` 真实执行）覆盖并跑通 54 个纯 Auto 标准库模块代表性用例（与 AV 同 oracle）。
2. `ace-a2x-c`（含 `runtime_admission_preserves_bytes_and_the_certification_pin`）与 `ace-a2x-ts` 单测/集成测试全绿。
3. `ace-six-backend-matrix.md §1` 升级纳入 `A2C`、`A2TS` 列且 `stdlib_matrix_audit_1235` 全绿。

## 2. 架构方案

- **统一多端对拍驱动**：在 `ace-a2x-c` 与 `ace-a2x-ts` 各自集成测试（或 `ace-av` 跨端测试）中，复用 `assemble_stdlib_aggregates_inputs` + `compile_assembled_aggregates_inputs` 产出 `PackageProduct`，分别通过 `PackageA2xTarget::cold_aggregates(..., CTargetProvider, ...)` 与 `TypeScriptTargetProvider` / `JavaScriptTargetProvider` 落地并由 `cl.exe` 与 `node` 实际运行比对 `value:<expected>`。
- **最小修复原则**：若某些纯 Auto 模块触发 `a2x-c` 或 `a2x-ts` 缺口（例如特定 `List`/`Str`/位运算 helper 缺失），在对应 runtime/lowering 补齐最小实现并保持既有用例零回归。

## 3. 详细设计

- **分批验证矩阵**：将 54 个纯 Auto 模块按基础层（`list/math/text/char/conv/hash/bytes/map/bits/mathx/fmt/prng/error/testing`）、数据结构/解析层（`url/digest/gzip/datetime/unicode/jsonstream/csvstream/regex/collections/collections_ext/iter/algo/memstorage/streamio/digest_io/specs`）、网络/安全/归档/DB 层（`crypto/cryptox/kdf/ecc/x509/cancel/sync/cli/log/config/archive/ansi/reactor/taskgroup/netaddr/wsframe/httprouter/tz/tar/zipwrite/binenc/jsonwriter/db/ffi_frame`）分批在 `A2C` 与 `A2TS` 实跑。
- **债务账目同步**：核查并更新 `KNOWN-DEBT-AND-RISKS.md` 中 `CERTIFICATION_C_RUNTIME_SHA256` 与 `D-1066-A2TS-GOLDEN` 的最新实测状态。

## 4. 验收标准

- `AC-1`: 54 个纯 Auto 模块在 `A2C`（`cl`）真实编译运行通过。
- `AC-2`: 54 个纯 Auto 模块在 `A2TS`（`node`）真实运行通过。
- `AC-3`: `ace-six-backend-matrix.md §1` 纳入 `A2C`、`A2TS` 列且 `stdlib_matrix_audit_1235` **3/3 PASS**。
- `AC-4`: `cargo t ace-a2x ace-stdlib` 全绿。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1256/auto-lang`（分支 `plan-1256-dev`）及 `D:/autostack/plan-artifacts/plan-1256/`。
- [x] `T-02`: (`work`) 盘点 `ace-a2x-c` 与 `ace-a2x-ts` 当前测试基线（含 `CERTIFICATION_C_RUNTIME_SHA256`），定位纯 Auto 54 模块降落/编译/运行缺口。
- [x] `T-03`: (`work`) 补齐 `ace-a2x-c` 缺失 helper/lowering（如需要）并完成 54 模块 `A2C`（`cl`）实跑验证。
- [x] `T-04`: (`work`) 补齐 `ace-a2x-ts` 缺失 helper/lowering（如需要）并完成 54 模块 `A2TS`（`node`）实跑验证。
- [x] `T-05`: (`work`) 升级 `ace-six-backend-matrix.md §1`（新增 `A2C`/`A2TS` 列）、更新 `stdlib_matrix_audit_1235.rs` 与 `KNOWN-DEBT-AND-RISKS.md`。
- [x] `T-06`: (`work`) 跑通 `ace-a2x-c`、`ace-a2x-ts`、`stdlib_matrix_audit_1235` 与 `cargo t ace-a2x ace-stdlib`。
- [x] `T-07`: (`review` / `merge`) 独立复审、`--ff-only` 合入 `master`、归档 `PLAN-1256`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1256`。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1256` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1256` | `commit: 1de8bff1e3` | `outcome: pass`（54/54 纯 Auto 模块全部通过 AV/A2C/A2TS 三端同 oracle 实跑；`ace-a2x-c` 11/11 与 `ace-a2x-ts` 50/50 全绿；无 workaround/无旧金样静默改写）

## 7. 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-c -- --nocapture`: **11/11 PASS**（0.05s，含 `admitted_text::tests::runtime_admission_preserves_bytes_and_the_certification_pin`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-ts -- --nocapture`: **50/50 PASS**（20+3+17+7+3，`SeedCollTy::F64` 修复后零回归）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_a2c_a2ts_1256 -- --nocapture --test-threads=1`: **5/5 PASS**（1076.69s；54/54 `stdlib_assembled_files` 模块全覆盖，AV oracle + A2C MSVC `cl` + A2TS `TypeScriptTargetProvider`/`JavaScriptTargetProvider` + `node v25.2.1`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`: **3/3 PASS**（5.28s，`modules=97`，`PE_BYTES=[77824, 121856, 86016]`）
- `cargo t ace-a2x ace-stdlib`: **PASS**（`ace-a2x`: 454 executed PASS；`ace-stdlib`: 2 executed PASS）
- `docs/specs/stdlib/design/ace-six-backend-matrix.md` SHA256: `CEF10EB8298512187FE44A5078ACFD43E8B8BFE17696B408635B4113B5864B8F`
- 债务核查：`CERTIFICATION_C_RUNTIME_SHA256` 已于 `PLAN-1068`（`a40d5c8002`）闭合并在本轮实测 11/11 全绿；`D-1066-A2TS-GOLDEN` 属旧 `tests/a2ts_tests.rs` 金样漂移，按裁定未改写（ACE `ace-a2x-ts` 50/50 + 54 模块实跑已独立闭环）；`docs/plans/KNOWN-DEBT-AND-RISKS.md` 因 `master` 存在预存本地脏改而未在 worktree 修改。
