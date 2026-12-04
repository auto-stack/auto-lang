---
plan_id: PLAN-1235
status: drafting                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-six-backend-matrix-size-audit-and-api-docs
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/docs/six-backend-matrix
  - stdlib/docs/api-reference
touched_goals:
  - ace-m2-stdlib-wave4
  - ace-m2-matrix-and-docs
affects:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 0
total_steps: 7
---

# [PLAN-1235] M2 六端矩阵对齐、零开销裁剪审计与 API 文档生成（Wave 4-B 收官）

## 0. 变更摘要

围绕 [Design 72 §4 Wave 4](../design/72-ace-modular-stdlib-evolution.md#4-四波演进路线wave-1--wave-4共-11-项计划) 完成全能积木体系收官：(1) 新增可重复校验的 API 手册生成器 `scripts/gen_ace_stdlib_api_docs.py`（支持 `--check` 零漂移门禁），生成 `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`；(2) 建立全标准库六端支持矩阵与裸机体积基线 `docs/specs/stdlib/design/ace-six-backend-matrix.md`；(3) 新增自动化合规套件 `stdlib_matrix_audit_1235.rs`，实测裸机 AC PE 二进制体积与零 OS 导入、验证 L4 四类装配 Profile 严格隔离、并程序化审计矩阵/手册与 `stdlib.rs` 注册表 100% 对齐。

## 1. 目标

1. 交付 `scripts/gen_ace_stdlib_api_docs.py` 与生成的 `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`，覆盖 `stdlib/ace/{asm,sys,avc}/*.at` 全部公开模块与 `pub fn` 签名。
2. 交付 `docs/specs/stdlib/design/ace-six-backend-matrix.md`，登记全部冻结 stdlib 模块在 `AV/native`、`AV/C`、`AV/Rust`、`AC/Win32`、`AC/Linux`、`A2R` 的支持状态与实测裸机 PE 体积。
3. 交付 `experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs`，执行裸机体积与零 `sys.*` 门禁（`<= 512 KiB`）、L4 四场景 Profile 隔离门禁与文档完整性 `--check` 门禁。

## 2. 验收标准

- `AC-1`: 三组典型裸机 AC PE（`memstorage+collections+algo`、`digest+crypto`、`cancel+reactor+taskgroup`）均通过零 `sys.*`、`audit_ordinary_pe_imports` 无 `ws2_32`/`advapi32`/`bcrypt` 且 `size <= 512 KiB`。
- `AC-2`: L4 四类场景 Profile（`bare-metal`、`cli-tool`、`net-service`、`ffi-host`）依赖边界隔离测试全绿。
- `AC-3`: `python scripts/gen_ace_stdlib_api_docs.py --check` 返回 0，且 Rust 测试程序化确认 `stdlib.rs` 全量注册模块 100% 收录于矩阵与 API 手册。
- `AC-4`: `ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x` 零回归、零新增告警。

## 3. 执行步骤

- [ ] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1235/auto-lang`（`plan-1235-dev`）及 `D:/autostack/plan-artifacts/plan-1235/`。
- [ ] `T-02`: (`work`) 编写 `scripts/gen_ace_stdlib_api_docs.py` 并生成 `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`。
- [ ] `T-03`: (`work`) 编写 `docs/specs/stdlib/design/ace-six-backend-matrix.md` 初稿（覆盖全量注册模块）。
- [ ] `T-04`: (`work`) 编写 `experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs` 并接入 `conformance.rs`。
- [ ] `T-05`: (`work`) 跑通 `stdlib_matrix_audit_1235`（记录实测裸机 PE 字节数回填矩阵文档）与 `--check`。
- [ ] `T-06`: (`work`) 跑通 `ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x`。
- [ ] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 PLAN-1235 并同步 Design 72 & Roadmap 全部 11/11 收官状态，清理 worktree。

## 4. 复审记录

- `stage: new` | `plan_id: PLAN-1235` | `plan_revision: 1` | `outcome: pass`
