---
plan_id: PLAN-1282
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave10c-cap-driven-stdlib-assembly
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
  - docs/design/46-context-profile-capability-cross-ecosystem.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/cap-profile-solver
touched_goals:
  - ace-m2-stdlib-wave10
affects:
  - experimental/ace/crates/core/src/source/packages/cap_profile.rs
  - experimental/ace/crates/core/src/source/packages.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave10c_cap_assembly_1282.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
current_step: 1
total_steps: 7
---

# [PLAN-1282] Wave 10-C：CAP 驱动的弹性装配（对接 Design 46）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 10-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13) 与 [Design 46](../design/46-context-profile-capability-cross-ecosystem.md)，将手工标准库模块/集合选择升级为声明式 `Context/Profile/Capability` 求解器与装配入口：
1. 在 `ace-core::source::packages::cap_profile` 实现 `CapProfile`（`Mcu` / `BareMetal` / `Wasm` / `Cli` / `Server`）、`CapProfileSpec`、`compose_profiles`（约束求交）、`module_required_cap` 与 `solve_stdlib_for_profile`（fail-closed `cap.profile-forbidden`）。
2. 在 `ace-source-query::modules::packages` 提供 `assemble_stdlib_for_cap_profile`，按求解结果自动裁剪/选择 `asm`/`sys`/`http`/`signal`/`netpoll`/`thread`/`netx`/`sysx`/`dl` 集合。
3. 在 `wave10c_cap_assembly_1282.rs` 覆盖 5 大 Profile 的正例实跑（含 `Mcu` `< 64 KiB` 与 `BareMetal` `<= 512 KiB` PE 门禁）及跨域禁止项的 fail-closed 拦截。

## 1. 目标

1. 实现五大声明式 Profile（`mcu-static@1`、`bare-metal@1`、`wasm-sandbox@1`、`cli-tool@1`、`server@1`）与 `compose_profiles` 约束求交。
2. 全部正反例、`ace-core` 单元测试与 `stdlib_matrix_audit_1235` / `cargo t ace-stdlib` 全绿。

## 2. 验收标准

- `AC-1`: `cargo test -p ace-core cap_profile` 与 `stdlib::tests` 全绿。
- `AC-2`: `wave10c_cap_assembly_1282` 全绿（5 大 Profile 正例实跑 + fail-closed 拦截 + 组合约束）。
- `AC-3`: `stdlib_matrix_audit_1235`（`modules=122`）、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1282/auto-lang`（分支 `plan-1282-dev`）及 `D:/autostack/plan-artifacts/plan-1282/`。
- [x] `T-02`: (`work`) 实现 `experimental/ace/crates/core/src/source/packages/cap_profile.rs` 并在 `packages.rs` 导出。
- [x] `T-03`: (`work`) 在 `source-query/src/modules/packages.rs` 接入 `assemble_stdlib_for_cap_profile`，并更新 `ace-six-backend-matrix.md §4`。
- [x] `T-04`: (`work`) 编写 `wave10c_cap_assembly_1282.rs` 覆盖 5 Profile 正反例与组合约束。
- [x] `T-05`: (`work`) 跑通 `cap_profile`、`stdlib::tests`、`wave10c_cap_assembly_1282`、`stdlib_matrix_audit_1235` 与 `cargo t ace-stdlib`。
- [x] `T-06`: (`review`) 独立复审。
- [x] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1282`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1282`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1282` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review/merge` | 代码提交 `1567395b48` (`--ff-only` 合入 `master`)：
  - `cargo test -p ace-core cap_profile` & `stdlib::tests`：PASS。
  - `wave10c_cap_assembly_1282`：PASS（`mcu-static@1 AC PE_BYTES=52736 <= 65536`、`bare-metal@1 AC PE_BYTES=46080 <= 524288`、`wasm-sandbox@1`、`cli-tool@1`、`server@1` 正例全绿，9 项跨域 fail-closed `cap.profile-forbidden` 拦截全绿，`compose_profiles` 约束求交全绿）。
  - `stdlib_matrix_audit_1235`：3/3 PASS（`modules=122`、`bm_collections_algo=77824`、`bm_digest_crypto=121856`、`bm_reactor_taskgroup=86016`）。
  - `gen_ace_stdlib_api_docs.py --check`：OK (`129393 bytes`)。
  - `cargo t ace-stdlib`：PASS。
