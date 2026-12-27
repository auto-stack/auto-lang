---
plan_id: PLAN-1504
status: executing
feature_name: "M7 C1 · 纯 Auto 生成器 + 生成式前端 + AAC 全闭环三代固定点认证"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1497, PLAN-1500, PLAN-1501]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-native]
current_step: 1
total_steps: 6
---

# [PLAN-1504] M7 C1 · 纯 Auto 生成器 + 生成式前端 + AAC 全闭环三代固定点认证

## 0. 变更摘要

承接 `PLAN-1497`（Spark ARM64 零字节差三代 ELF64 骨架）、`PLAN-1500`（`auto-parser@216385f974` 10 模块纯 Auto 完整文法编译器与 40/40 逐字节五模块发射 + `semantic_modules()` 生成式默认切换）与 `PLAN-1501`（Spark Gen1 6 车道清零与 635 PASS CL 清债），在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成 **M7 第一条独立自举证明（原生三代全闭环固定点）**：
1. **逐代重建纯 Auto 生成器并重生成五模块前端**：在 `Gen0 → Gen1 → Gen2 → Gen3` 链的每一代，使用当刚生成的编译器链路重建 `auto-parser-auto`（`auto-parser/bootstrap/auto-parser-auto/` 10 份纯 Auto 源码），重读同一份仓内语法源（`grammars/auto-source.at` + Overlays）重新发射五模块（`aace_frontend_rt.at`、`aace_gen_kinds.at`、`aace_gen_lexer.at`、`aace_gen_parser.at`、`aace_gen_ast.at`），实证 **`Gen1 == Gen2 == Gen3` 生成五模块逐字节 SHA-256 完全一致** 且 **1 字节语法源篡改立即检出**；
2. **全主体三代物理固定点与全量三代 CL/CS/AMP/1338 对账**：在 Spark ARM64 上跑通 `Gen1 → Gen2 → Gen3`（Compiler + Boot 均为静态 `ELF64 AArch64`、0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号，**`Gen2 == Gen3` 0 字节原始差异**），并实跑 **Gen1 vs Gen2 vs Gen3 三代逐行零差异 CL 矩阵（752 required，`reused = 0`，逐行对账与 `PLAN-1501` 冻结基线 `635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error` 精确一致）**、CS、AMP（`ace-source-cte` 57/57 + `evaluation-macros` 26/26）与 1338 内存安全（21/21）；
3. **扩展独立认证父门 `aac-cert`**：在 `tests/aac-gen1/src/{certification.rs,bin/aac-cert.rs}` 新增生成式前端与纯 Auto 生成器三代收据校验（含 `cert.frontend-gen-mismatch` / `cert.generator-tamper` 篡改反控）并通过 `aac-cert evaluate --target linux-arm64` 独立验收与快速日测（每例 `<= 10.000s`，零隐式构建）。

## 1. 目标

完成 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) `M7-C1` 全部判据：
1. 证明 `auto-parser-auto` 纯 Auto 生成器在 `Gen1`/`Gen2`/`Gen3` 三代重建后，直读同份 `grammars/auto-source.at` + Overlays 重生成的五模块前端逐字节一致（`Gen1 == Gen2 == Gen3`），且与锁件逐字节一致；任意 1 字节语法源篡改均导致输出摘要变化并被父门拒收；
2. 证明 Spark ARM64 AAC Compiler 与 Boot 在整合 `PLAN-1500` + `PLAN-1501` 后的最新 `master` 上达成 **`Gen2 == Gen3` 零字节差异静态 ELF64 固定点**，且生成式默认 `semantic_modules()` 消费端（`frontend_id() == "generated-auto-av"`）与三代重生成五模块逐字节匹配；
3. 实跑 **Spark ARM64 三代全量 CL（Gen1 / Gen2 / Gen3 逐行零差异对账）** + CS + AMP + 1338，通过扩展后的 `aac-cert evaluate --target linux-arm64`（含全部正例与新增生成器/前端篡改反控），且所有新增日测 `<= 10.000s`、零可达隐式构建。

## 2. 架构方案

1. **三代生成器 + 前端闭环驱动（`tests/aac-gen1/src/bin/prepare-m7-c1-three-gen.rs` 或扩展 `gen-next.rs`）**：
   - 新增显式制备工具 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs`（绑定源树与 `auto-parser@216385f974` 摘要清单，落盘至 `$AUTO_PLAN_ARTIFACTS/m7-c1/`）：
     - 串联准备 Spark ARM64 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot 静态 ELF64，验证 `Gen2 == Gen3` 0 字节 diff、0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号与仓外重定位运行）；
     - 每一代（`Gen1`/`Gen2`/`Gen3`）均使用该代生成的编译器链路（结合 `auto-parser/bootstrap/auto-parser-auto/` 10 份纯 Auto 源码）产出该代 `auto-parser-auto-gen{1,2,3}` 可执行体，执行直读 `grammars/auto-source.at` + Overlays 生成 `aac` 及多配置五模块，记录 `frontend-gen{1,2,3}.json`（含每文件 SHA-256、聚合 SHA-256、与锁件比对结果、以及 1 字节语法源篡改反控证据）；
     - 依次对 `Gen1`、`Gen2`、`Gen3` 执行全量 752 行 `gen1_cl_matrix_replay`（`reused = 0`）并比对三代 `gen1-cl-rows.jsonl` 逐行 0 差异，产出 `three-gen-cl-parity.json` 与 `m7-c1-receipt.json`。
2. **独立认证父门扩展（`tests/aac-gen1/src/certification.rs` & `src/bin/aac-cert.rs`）**：
   - 在 `certification.rs` 新增可选/显式三代生成式前端收据核验结构体（`FrontendGenReceipt`、`verify_three_gen_frontend_receipts`）：强制核验 `gen1 == gen2 == gen3` 的五模块聚合与逐文件 SHA-256、语法源输入哈希绑定、以及 1 字节篡改反控非空且差异检出；对任意单字节修改或跨代不匹配 fail-closed 返回 `cert.frontend-gen-mismatch` / `cert.generator-tamper`。
   - 保持既有 `aac-cert evaluate` 全部 6 类 ELF64/PE 篡改反控与现有单测零回归。
3. **快速零隐式构建日测（`tests/aac-gen1/tests/m7_c1_three_gen_certification.rs`）**：
   - 读取 `$M7_C1_DIR`（或 `$AUTO_PLAN_ARTIFACTS/m7-c1`），缺失或摘要过期立即 fail-closed（零 `rustc`/`cargo` 调用），每项 `--exact` 用例 `<= 10.000s`，独立复核：
     - `v01_three_gen_compiler_and_boot_elf64_zero_byte_diff_and_relocated_exec`
     - `v02_three_gen_pure_auto_generator_5_module_parity_and_1b_tamper`
     - `v03_three_gen_cl_752_row_by_row_zero_diff_and_amp_1338_receipts`
     - `v04_aac_cert_parent_gate_and_frontend_generator_tamper_refusals`

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust（`tests/aac-gen1`、`ace-aac-gen1-conformance`）、纯 Auto（`aac/`、`auto-parser/bootstrap/auto-parser-auto/` 10 模块）。严格不触碰 `aa2r/` 与 `crates/a2x-rust/`（归并行 `PLAN-1505`），保持默认 RACE、AACE 显式启用、`aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) · [PLAN-1497 报告](../reports/plan-1497.md) · [PLAN-1500 报告](../reports/plan-1500.md) · [PLAN-1501 报告](../reports/plan-1501.md) · [AAC 认证基线](../specs/auto-ac/aac-certification.md)

## 5. 详细设计

1. 在 `tests/aac-gen1/src/certification.rs` 增加 `FrontendGenReceipt` 与 `verify_three_gen_frontend_receipts`，并接线至 `tests/aac-gen1/src/bin/aac-cert.rs`（支持 `--frontend-gen-receipt` 强校验与 `cert.frontend-gen-mismatch`/`cert.generator-tamper` 拒绝码）。
2. 新增 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs` 串联完成：
   - Spark ARM64 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot）构建、0 字节 diff 审计与仓外重定位实跑；
   - 三代纯 Auto 生成器重建 + 重读语法源生成五模块 + `Gen1 == Gen2 == Gen3 == locked` 逐字节核验 + 1 字节文法篡改反控；
   - 三代全量 752 行 CL 重放（Gen1 / Gen2 / Gen3 `reused = 0`）逐行 0 差异比对与 CS/AMP/1338 收据落盘；
   - 写 `m7-c1-receipt.json`（含源树与 `auto-parser` 摘要锚点）。
3. 新增 `tests/aac-gen1/tests/m7_c1_three_gen_certification.rs` 四个快速独立校验单测（零隐式构建，每例 `<= 10.000s`，缺失/过期即 fail-closed）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-certification.md` | Before: Spark ARM64 仅具备骨架三代物理固定点（1497）与单代 Gen1 CL（1501），未纳入纯 Auto 生成器重生成五模块与三代 CL 逐行对账；After: 确立 Spark ARM64 **生成器 + 生成式前端 + AAC 全闭环三代物理固定点**（`Gen1 == Gen2 == Gen3` 五模块逐字节一致 + `Gen2 == Gen3` Compiler/Boot 0 字节差 + 三代 752 行 CL 逐行 0 差异 + `aac-cert` 前端生成器篡改反控） | 完成 M7 两条独立自举证明的第一条（原生三代全闭环） | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：`Gen2 == Gen3` Spark ARM64 Compiler 与 Boot 静态 ELF64 **0 字节差异**，0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号，仓外重定位运行通过。
- V-02 / AC-02：`Gen1`/`Gen2`/`Gen3` 三代重建的纯 Auto `auto-parser-auto` 直读 `grammars/auto-source.at` + Overlays 生成的五模块前端逐字节一致且匹配锁件，1 字节文法篡改 100% 检出。
- V-03 / AC-03：Gen1 / Gen2 / Gen3 三代全量 752 行 CL（`reused = 0`）逐行 **0 差异**（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`），AMP（57/57 + 26/26）与 1338（21/21）全绿，`aac-cert evaluate --target linux-arm64` 通过正例与全部篡改反控（含 `cert.frontend-gen-mismatch`/`cert.generator-tamper`）。
- V-04 / AC-04：全部新增 `--exact` 单测均 `<= 10.000s`、零可达隐式构建、空目录 fail-closed；受影响固定组 `ace-aac-gen1` + `ace-aac-bridge` 零回归。

## 7. 验收标准

- AC-01 · work：Spark ARM64 最新 `master` 达成 `Gen2 == Gen3` 零字节差静态 ELF64 固定点与仓外重定位实跑。
- AC-02 · work：三代纯 Auto 生成器重生成五模块逐字节一致（`Gen1 == Gen2 == Gen3 == locked`）+ 1 字节篡改检出。
- AC-03 · work：三代全量 752 行 CL 逐行 0 差异 + CS/AMP/1338 全绿 + `aac-cert` 父门与篡改反控全绿。
- AC-04 · review / merge：独立复审验证三代收据、篡改反控、零隐式构建日测与固定组通过，合入 `master`、沉淀 SD-01、发布报告并归档清理。

## 8. 执行步骤

- [ ] T-01 work · 扩展 `tests/aac-gen1/src/certification.rs` 与 `src/bin/aac-cert.rs`，新增三代生成式前端/生成器收据校验与篡改拒绝码及单测。
- [ ] T-02 work · 新增显式制备工具 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs`，在 Spark ARM64 实跑全闭环 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot + 三代纯 Auto 生成器五模块重生成 + 1B 篡改 + 三代全量 752 行 CL 对账 + CS/AMP/1338）。
- [ ] T-03 work · 新增快速零隐式构建测试 `tests/aac-gen1/tests/m7_c1_three_gen_certification.rs`（4 项 `--exact <= 10.000s`，空制备目录 fail-closed）。
- [ ] T-04 work · 跑通全部新增测试、`ace-aac-gen1-conformance`、`spark_gen1`、`aace-module-dependencies.py --check` 与 `rustfmt --check`，提交专树 `plan-1504-dev`（`.wt/lang-1504`）。
- [ ] T-05 review · 同树独立复审全闭环三代收据、独立重跑篡改反控/门禁/日测（验证 0 隐式构建），提交 `docs/reviews/plan-1504.md`。
- [ ] T-06 merge · 变基跑通冻结固定组（`ace-aac-gen1` + `ace-aac-bridge`），合回 `master`，沉淀 `SD-01`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1504 r1` · `outcome: pass` · `next: work`（Batch 2 4/4 已归档，立即与 `PLAN-1505` 并行启动）。

## 10. 待澄清事项

无阻断项；从 AACE 闭包物理隔离手写文件后的干净重建、Debug vs Release 性能对照与最终 `v0.6-M7` 签收归 `PLAN-1506`（`M7-C3`）。
