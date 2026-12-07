---
plan_id: PLAN-1280
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave10a-mcu-noalloc-micro-pe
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
  - stdlib/asm/mcu
  - stdlib/asm/noalloc
touched_goals:
  - ace-m2-stdlib-wave10
affects:
  - stdlib/ace/asm/mcu.at
  - stdlib/ace/asm/noalloc.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave10a_noalloc_1280.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1280] Wave 10-A：`std.mcu` + `std.noalloc`（MCU 零堆子集与 `< 64 KiB` 微体积门禁）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 10-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，新增 2 个纯 Auto 零 OS 模块（`stdlib_assembled_files` `69 → 71`，全库 `114 → 116`）：
1. `std.mcu`：纯标量零堆 MCU 原语（位图槽分配、有界 `RingIdx` 状态机、字节打包/解包、饱和算术与 CRC-8/SMBUS），零 `List`/零 `Str`/零外部依赖，满足 `< 64 KiB`（`<= 65,536` B）裸机 PE 微体积门禁。
2. `std.noalloc`：零动态扩容固定容量集合（`FixedVec`、`FixedRing`、`FixedStr`、`StaticPool`），底层 slab 初始化后永不扩容，提供容量溢出拦截、双重释放检测与原子字符串追加。

## 1. 目标

1. `std.mcu` 通过 `MnDriver::build_checked` 编译为 `< 64 KiB`（`<= 65,536` B）裸机 PE，零 OS DLL 导入。
2. `std.mcu` 与 `std.noalloc` 通过 **AV / AC 裸机 PE / A2R / A2PY / A2C / A2TS** 六端同 oracle 实跑验证。
3. 同步更新 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1`、`stdlib_a2c_a2ts_1256.rs` 与 `gen_ace_stdlib_api_docs.py --check`。

## 2. 验收标准

- `AC-1`: `wave10a_1280_mcu_micro_pe_under_64kib` 实跑通过且 PE `<= 65,536` B、零 OS DLL。
- `AC-2`: `wave10a_1280_mcu_and_noalloc_six_backends` 六端实跑全绿，AC PE `<= 524,288` B。
- `AC-3`: `stdlib_matrix_audit_1235`（`modules=116`）、`stdlib_1256_all_`（`71/71`）、`gen_ace_stdlib_api_docs.py --check`、`ace-core stdlib::tests` 与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1280/auto-lang`（分支 `plan-1280-dev`）及 `D:/autostack/plan-artifacts/plan-1280/`。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/mcu.at` 与 `stdlib/ace/asm/noalloc.at`。
- [x] `T-03`: (`work`) 接入 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1` 与 `stdlib_a2c_a2ts_1256.rs`，重生成 API 文档并校验 `--check`。
- [x] `T-04`: (`work`) 编写 `wave10a_noalloc_1280.rs` 覆盖 `< 64 KiB` 裸机 PE 门禁与六端实跑。
- [x] `T-05`: (`work`) 跑通 `ace-core stdlib::tests`、`wave10a_noalloc_1280`、`stdlib_matrix_audit_1235`、`stdlib_1256_all_` 与 `cargo t ace-stdlib`。
- [x] `T-06`: (`review`) 独立复审。
- [x] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1280`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1280`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1280` | `plan_revision: 1` | `outcome: pass`
- `stage: verify`（全量在冻结代码 `29fdcb8716` 运行）：
  - `python scripts/gen_ace_stdlib_api_docs.py --check` → `OK`（`123,821` bytes）
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture` → `4 passed; 0 failed`
  - `wave10a_noalloc_1280`（`2 passed; 0 failed`）：
    - `wave10a_1280_mcu_micro_pe_under_64kib`：`mcu_scalar_micro_pe AC PE_BYTES=15360 (<= 65536) PASS`，零 OS DLL 导入
    - `wave10a_1280_mcu_and_noalloc_six_backends`（AV / AC PE / A2R / A2PY / A2C / A2TS 六端全绿）：`wave10a_mcu AC PE_BYTES=76800`、`wave10a_noalloc AC PE_BYTES=203264`
  - `stdlib_matrix_audit_1235` → `3 passed; 0 failed`（`V-03 completeness PASS modules=116`）
  - `stdlib_1256_all_` → `1 passed; 0 failed`（`71/71` 纯 Auto 模块全覆盖）
  - `cargo t ace-stdlib` → `PASS: ace-stdlib`
- `stage: review` | `outcome: approved` | 2/2 模块、`< 64 KiB` MCU 微体积 PE 门禁（实测 `15,360` B）与六端门禁 100% 达标，无 workaround/遗留债务。
