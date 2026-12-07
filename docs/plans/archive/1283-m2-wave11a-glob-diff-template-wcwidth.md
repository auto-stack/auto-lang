---
plan_id: PLAN-1283
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave11a-glob-diff-template-wcwidth
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/glob
  - stdlib/diff
  - stdlib/template
  - stdlib/wcwidth
touched_goals:
  - ace-m2-stdlib-wave11
affects:
  - stdlib/ace/asm/glob.at
  - stdlib/ace/asm/diff.at
  - stdlib/ace/asm/template.at
  - stdlib/ace/asm/wcwidth.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/core/src/source/packages/cap_profile.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave11a_devtools_1283.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 1
total_steps: 7
---

# [PLAN-1283] Wave 11-A：开发者与文本工具箱（`std.glob` / `std.diff` / `std.template` / `std.wcwidth`）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 11-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13) 实现 4 个纯 Auto 零 OS 依赖开发者与文本工具模块（`122 → 126`）：
1. `std.glob`（`stdlib/ace/asm/glob.at`）：`*`、`?`、`**` 跨目录通配、`[abc]`/`[!a-z]` 字符类与路径列表过滤。
2. `std.diff`（`stdlib/ace/asm/diff.at`）：行切分、LCS 行级 diff 操作序列（`EQ`/`DEL`/`INS`）、统计与 unified `@@` hunk patch 生成。
3. `std.template`（`stdlib/ace/asm/template.at`）：HTML 转义、`{{var}}`/`{{{raw}}}` 插值与 `{{#if}}`/`{{#unless}}`/`{{#each}}` 控制块渲染。
4. `std.wcwidth`（`stdlib/ace/asm/wcwidth.at`）：Unicode 码点终端显示宽度（ASCII=1、控制/组合音标=0、CJK/全角/Emoji=2）、字符串宽度计算、按列截断与右填充对齐。

## 1. 目标

1. 四位一体接线：`stdlib.rs`、`source-query`、`cap_profile.rs`、`ace-six-backend-matrix.md`、`gen_ace_stdlib_api_docs.py`。
2. 六端同源实跑全绿：`AV`、`AC` 裸机 PE（`<= 512 KiB`，零额外 OS DLL）、`A2R`、`A2PY`、`A2C`、`A2TS`。

## 2. 验收标准

- `AC-1`: `wave11a_devtools_1283` 覆盖 `std.glob`、`std.diff`、`std.template`、`std.wcwidth` 全部在 6 端实跑通过，裸机 PE `<= 524,288` B 且零 `ws2_32.dll`/`advapi32.dll`/`bcrypt.dll`。
- `AC-2`: `gen_ace_stdlib_api_docs.py --check`、`ace-core stdlib::tests`、`stdlib_matrix_audit_1235`（`modules=126`）、`stdlib_1256_all_`、`cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1283/auto-lang`（分支 `plan-1283-dev`）及 `D:/autostack/plan-artifacts/plan-1283/`。
- [x] `T-02`: (`work`) 编写 `stdlib/ace/asm/{glob,diff,template,wcwidth}.at`。
- [x] `T-03`: (`work`) 接线 `stdlib.rs`、`source-query`、`cap_profile.rs`、`ace-six-backend-matrix.md`、`stdlib_a2c_a2ts_1256.rs`，并运行 `gen_ace_stdlib_api_docs.py`。
- [x] `T-04`: (`work`) 编写 `wave11a_devtools_1283.rs` 并跑通全量验证门禁。
- [x] `T-05`: (`review`) 独立复审。
- [x] `T-06`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1283`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1283`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1283` | `plan_revision: 1` | `outcome: pass`
- `stage: work/review/merge` | 代码提交 `f0bcb912a8`（`--ff-only` 合入 `master`）：
  - `gen_ace_stdlib_api_docs.py --check`：OK（`130784 bytes`）。
  - `cargo test -p ace-core stdlib::tests`：4/4 PASS。
  - `wave11a_devtools_1283`：PASS（`wave11a_glob_diff` `AC PE_BYTES=219648 <= 524288`、`wave11a_tpl_wc` 均通过 `AV`/`AC`/`A2R`/`A2PY`/`A2C`/`A2TS` 六端实跑，零 OS DLL）。
  - `stdlib_matrix_audit_1235`：3/3 PASS（`modules=126`）。
  - `stdlib_1256_all_`：PASS（`81/81` `stdlib_assembled_files`）。
  - `cargo t ace-stdlib`：PASS。
