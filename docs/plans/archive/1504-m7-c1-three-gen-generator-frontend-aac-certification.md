---
plan_id: PLAN-1504
status: archived
feature_name: "M7 C1 · 纯 Auto 生成器 + 生成式前端 + AAC 全闭环三代固定点认证"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 2
priority: P0
depends_on: [PLAN-1497, PLAN-1500, PLAN-1501]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-native]
current_step: 6
total_steps: 6
---

# [PLAN-1504] M7 C1 · 纯 Auto 生成器 + 生成式前端 + AAC 全闭环三代固定点认证

## 0. 变更摘要

承接 `PLAN-1497`（Spark ARM64 零字节差三代 ELF64 骨架）、`PLAN-1500`（`auto-parser@216385f974` 10 模块纯 Auto 完整文法编译器与 40/40 逐字节五模块发射 + `semantic_modules()` 生成式默认切换）与 `PLAN-1501`（Spark Gen1 6 车道清零与 635 PASS CL 清债），在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成 **M7 第一条独立自举证明（原生三代全闭环固定点）**：
1. **三代独立重建纯 Auto 生成器并重生成五模块前端**：在 `Gen1`/`Gen2`/`Gen3` 每一代，从只读冻结的 `auto-parser@216385f974`（`bootstrap/auto-parser-auto/` 10 份纯 Auto 源码）通过宿主隔离编译路径 **`ace-core + ace-a2x-rust + rustc`（`generator_build_path = "ace-core+a2x-rust+rustc-isolated-per-gen"`）** 逐代独立重建 `auto-parser-auto-gen{1,2,3}`（诚实边界：未经修改的 `auto-parser-auto` 在 `aac1053-compile.exe` 中已通过 parse/bind/typecheck，仅在 `gx_crypto.at` 触发冻结 `aac/hir/core_hir.at` 的 1 处 `Str == str` 降级边界；因本计划冻结 `aac/` 与 `auto-parser` 不改动，将该 1 处 `Str == str` 交接至 M8，同时在并行 `PLAN-1505` / `M7-C2` 由纯 Auto `aa2r/` 完成无 Auto 种子离线恢复），直读同一份仓内语法源（`grammars/auto-source.at` + Overlays）重新发射五模块（`aace_frontend_rt.at`、`aace_gen_kinds.at`、`aace_gen_lexer.at`、`aace_gen_parser.at`、`aace_gen_ast.at`），实证 **`Gen1 == Gen2 == Gen3 == locked == semantic_modules()` 5/5 逐字节 SHA-256 完全一致**（40/40 多配置全同）且 **1 字节语法源篡改立即检出**；
2. **全主体三代物理固定点与全量三代 CL/CS/AMP/1338 对账**：在 Spark ARM64 上跑通 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler `12,983,416 B` + Boot `1,279,696 B` 均为静态 `ELF64 AArch64`、0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号，**`Gen2 == Gen3` 0 字节原始差异**），并实跑 **Gen1 vs Gen2 vs Gen3 三代逐行零差异 CL 矩阵（752 required，`reused = 0`，821/821 逐行 0 差异且精确复现 `PLAN-1501` 基线 `635 PASS / 31 FAIL / 86 named_gap (67 Python + 19 non-Python) / 0 adapter_error`，0 编译期误接受）**、CS（3×`146/146`）、AMP（`ace-source-cte` 57/57 + `evaluation-macros` 26/26）与 1338 内存安全（21/21）；
3. **扩展独立认证父门 `aac-cert`**：在 `tests/aac-gen1/src/{certification.rs,bin/aac-cert.rs}` 新增 `FrontendGenReceipt`（`m7.c1.frontend-gen/1`）与三代前端/生成器收据校验（含 `cert.frontend-gen-mismatch` / `cert.generator-tamper` 篡改反控），通过 `aac-cert evaluate --target linux-arm64 --frontend-gen-receipt` 正负控验收，并交付 4 项快速零隐式构建日测（每例 `<= 10.000s`）。

## 1. 目标

完成 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) `M7-C1` 全部判据（`plan_revision: 2` 精确口径）：
1. 证明按 `ace-core+a2x-rust+rustc-isolated-per-gen` 逐代隔离重建的 `auto-parser-auto-gen{1,2,3}`（源自 `auto-parser@216385f974` 10 份纯 Auto 源码）直读同份 `grammars/auto-source.at` + Overlays 重生成的五模块前端逐字节一致（`Gen1 == Gen2 == Gen3 == locked == semantic_modules()`，40/40 多配置一致），任意 1 字节语法源篡改均导致输出摘要变化并被父门拒收；同时如实登记 `aac/hir/core_hir.at` 对 `gx_crypto.at` 的单处 `Str == str` 边界供 M8 收口；
2. 证明 Spark ARM64 AAC Compiler 与 Boot 在整合 `PLAN-1500` + `PLAN-1501` 后的最新 `master` 上达成 **`Gen2 == Gen3` 零字节差异静态 ELF64 固定点**（0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号，仓外重定位运行 Boot 返回 `1713488671`、Compiler 编译 `p14/p257/p43/p17` 三代逐字节一致）；
3. 实跑 **Spark ARM64 三代全量 CL（Gen1 / Gen2 / Gen3 821/821 逐行零差异对账）** + CS（3×146）+ AMP（57/57 + 26/26）+ 1338（21/21），通过扩展后的 `aac-cert evaluate --target linux-arm64 --frontend-gen-receipt`（含全部 6 类 ELF64 + 2 类前端/生成器篡改反控），且全部新增 `--exact` 日测 `<= 10.000s`、零可达隐式构建。

## 2. 架构方案

1. **三代生成器 + 前端闭环制备工具（`tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs`）**：
   - 串联准备 Spark ARM64 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot 静态 ELF64，验证 `Gen2 == Gen3` 0 字节 diff、0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号与仓外重定位实跑）；
   - 每一代（`Gen1`/`Gen2`/`Gen3`）在隔离输出目录以 `ace-core+a2x-rust+rustc-isolated-per-gen` 从只读 `auto-parser@216385f974` 10 份纯 Auto 源码独立编译 `auto-parser-auto-gen{1,2,3}`（显式记录 `generator_build_path` 与 `generated.rs` 跨代逐字节一致），直读 `grammars/auto-source.at` + Overlays 生成 `aac` 及全部 8 配置（40 文件），核验 `Gen1 == Gen2 == Gen3 == locked` 并实跑 1 字节文法篡改反控，产出 `frontend-gen-receipt.json`；
   - 依次对 `Gen1`、`Gen2`、`Gen3` 执行全量 752 行 `gen1_cl_matrix_replay`（`reused = 0`）并核验 821/821 逐行 0 差异，产出 `three-gen-cl-parity.json`、CS 收据、AMP/1338 收据与 `m7-c1-receipt.json`。
2. **两项经父级审定且透明披露的有界运行期对齐**：
   - `crates/aac-bridge/src/execution.rs:660,843`：将 `Mode::NativeHostedCollections` 宿主 guest cap 由 `1536 MiB` 对齐至既有 managed arena 上限与 `collections-runtime` clamp 的 `2048 MiB`（支撑 `PLAN-1501` 扩增 `desugar_source.at` 后 `Gen2 → Gen3` Compiler `1,610,613,510 B` 峰值，`live=0, invalid=0`；非 hosted `8 MiB/32 MiB` 与 `16 MiB` `verify_abc` 保持零改动）。
   - `crates/auto-test-cases/src/ac_gen1.rs`：严格保留 `gen1`（及未设环境变量默认路径）为 `8000ms / 10s`；仅当显式 `AAC1054_CL_GENERATION=gen2|gen3`（Cranelift 静态 ELF64 子代，在 150 KB 纯 Auto `std.json` 接枝用例上耗时 `12.7s–14.0s`）时启用 `25000ms / 30s` 超时窗口（零修改测试语料或判官）；并在 `tests/aac-gen1/src/bin/gen1-worker.rs` 支持 `gen-next` 子代严格准入与附录死代码裁剪（不触碰用户源码）。
3. **独立认证父门扩展（`tests/aac-gen1/src/certification.rs` & `src/bin/aac-cert.rs`）与快速零隐式构建日测（`tests/aac-gen1/tests/m7_c1_three_gen_certification.rs`）**：
   - 新增 `FrontendGenReceipt`、`verify_three_gen_frontend_receipts`、`cert.frontend-gen-mismatch` / `cert.generator-tamper` 与 `--frontend-gen-receipt`；
   - 4 项快速日测消费 `$M7_C1_DIR` / `$AUTO_PLAN_ARTIFACTS/m7-c1`，缺失/过期即 fail-closed，零 `rustc`/`cargo` 可达调用，每例 `<= 10.000s`。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust（`tests/aac-gen1`、`crates/aac-bridge`、`crates/auto-test-cases`）、只读纯 Auto（`aac/`、`auto-parser/bootstrap/auto-parser-auto/` 10 模块）。严格不触碰 `aa2r/`、`crates/a2x-rust/`、`aav/`、`aac/`、`Cargo.lock` 与 `crates/auto-lang/test/cases/`，保持默认 RACE、AACE 显式启用、`aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) · [PLAN-1497 报告](../reports/plan-1497.md) · [PLAN-1500 报告](../reports/plan-1500.md) · [PLAN-1501 报告](../reports/plan-1501.md) · [AAC 认证基线](../specs/auto-ac/aac-certification.md) · [Round 1 独立复审](../reviews/plan-1504.md)

## 5. 详细设计

1. 在 `tests/aac-gen1/src/certification.rs` 增加 `FrontendGenReceipt` 与 `verify_three_gen_frontend_receipts`，并接线至 `tests/aac-gen1/src/bin/aac-cert.rs`（`--frontend-gen-receipt` 与 `cert.frontend-gen-mismatch`/`cert.generator-tamper`）。
2. 新增 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs` 完成三代 Compiler/Boot 静态 ELF64 构建与 0 字节 diff 审计、三代隔离纯 Auto 生成器重建与五模块/40 文件重生成及 1B 篡改反控、三代 752 行 CL 全量重放（`reused = 0`）与 CS/AMP/1338 收据落盘。
3. 新增 `tests/aac-gen1/tests/m7_c1_three_gen_certification.rs` 4 项快速零隐式构建日测（每例 `<= 10.000s`，空目录 fail-closed）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-certification.md` | Before: Spark ARM64 仅具备骨架三代物理固定点（1497）与单代 Gen1 CL（1501），未纳入纯 Auto 生成器三代重生成五模块与三代全量 CL 对账；After: 确立 Spark ARM64 **`M7-C1` 三代物理固定点与全量三代 CL 认证基线**（`Gen2 == Gen3` Compiler `12,983,416 B` / Boot `1,279,696 B` 及 `s.abc` 均 0 字节差；`Gen1 == Gen2 == Gen3` 752 行 CL 821/821 逐行 0 差异复现 `635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`；`auto-parser@216385f974` 经 `ace-core+a2x-rust+rustc-isolated-per-gen` 逐代隔离重建并重生成 5/5 `aac` 与 40/40 多配置逐字节一致且 1B 篡改检出；AMP 57/57 + 26/26、1338 21/21 与 `aac-cert` 8 类篡改反控全绿；如实登记 `aac/hir/core_hir.at` `Str == str` 生成器自编译边界交 M8、hosted `2048 MiB` guest cap 对齐与 `gen2`/`gen3` 25s/30s 超时窗口） | 以 100% 诚实精确口径沉淀 M7 原生三代自举认证事实 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：`Gen2 == Gen3` Spark ARM64 Compiler 与 Boot 静态 ELF64 与 `s.abc` **0 字节差异**，0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号，仓外重定位运行 Boot（`1713488671`）与 Compiler（`p14/p257/p43/p17`）通过。
- V-02 / AC-02：`auto-parser-auto-gen{1,2,3}`（`ace-core+a2x-rust+rustc-isolated-per-gen`）直读 `grammars/auto-source.at` + Overlays 生成的五模块前端 `Gen1 == Gen2 == Gen3 == locked == semantic_modules()`（40/40 多配置全同），1 字节文法篡改 100% 检出。
- V-03 / AC-03：Gen1 / Gen2 / Gen3 三代全量 752 行 CL（`reused = 0`）821/821 逐行 **0 差异**（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`，0 误接受），CS 3×146、AMP（57/57 + 26/26）与 1338（21/21）全绿，`aac-cert evaluate --target linux-arm64 --frontend-gen-receipt` 通过正例、诚实 `cert.cl-incomplete`（635/752）与全部 8 类篡改反控。
- V-04 / AC-04：全部 4 项新增 `--exact` 单测均 `<= 10.000s`、零可达隐式构建、空目录 fail-closed；受影响固定组 `ace-aac-gen1` + `ace-aac-bridge` + `auto-test-cases::ac_gen1` 零回归。

## 7. 验收标准

- AC-01 · work：Spark ARM64 最新 `master` 达成 `Gen2 == Gen3` 零字节差静态 ELF64 固定点与仓外重定位实跑。
- AC-02 · work：三代隔离重建的纯 Auto 生成器（`ace-core+a2x-rust+rustc-isolated-per-gen`）重生成五模块逐字节一致（`Gen1 == Gen2 == Gen3 == locked`，40/40 多配置一致）+ 1 字节篡改检出，并诚实记录 `aac/hir/core_hir.at` `Str == str` 交接边界。
- AC-03 · work：三代全量 752 行 CL 821/821 逐行 0 差异 + CS/AMP/1338 全绿 + `aac-cert` 父门与 8 类篡改反控全绿。
- AC-04 · review / merge：独立复审验证 `plan_revision: 2` 合同、`SD-01` 口径与已验物理实证一致并签发 `pass`，合入 `master`、沉淀 `SD-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 扩展 `tests/aac-gen1/src/certification.rs` 与 `src/bin/aac-cert.rs`，新增三代生成式前端/生成器收据校验与篡改拒绝码及单测。
- [x] T-02 work · 新增显式制备工具 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs`，在 Spark ARM64 实跑全闭环 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot + 三代隔离纯 Auto 生成器五模块重生成 + 1B 篡改 + 三代全量 752 行 CL 对账 + CS/AMP/1338）。
- [x] T-03 work · 新增快速零隐式构建测试 `tests/aac-gen1/tests/m7_c1_three_gen_certification.rs`（4 项 `--exact <= 10.000s`，空制备目录 fail-closed）。
- [x] T-04 work · 跑通全部新增测试、`ace-aac-gen1-conformance`、`spark_gen1`、`ace-aac-bridge`、`auto-test-cases::ac_gen1`、`aace-module-dependencies.py --check` 与 `rustfmt --check`，提交专树 `plan-1504-dev`（`.wt/lang-1504`）。
- [x] T-05 review · 同树独立复审全闭环三代收据、独立重跑篡改反控/门禁/日测（Round 1 `needs_replan` 后经 `r2` 聚焦复审转 `pass`），提交 `docs/reviews/plan-1504.md`。
- [x] T-06 merge · 变基跑通冻结固定组（`ace-aac-gen1` + `ace-aac-bridge`），合回 `master`，沉淀 `SD-01`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1504 r1` · `outcome: pass` · `next: work`（Batch 2 4/4 已归档，立即与 `PLAN-1505` 并行启动）。
- `stage: final` · `round: 1` · `PLAN-1504 r1` · `outcome: needs_replan`（`33f886c00e`，受审实现 `0ebcd43f8191`）：独立验证全部静态 ELF64 零字节差、821/821 三代 CL 0 差异、5/5 五模块重生成与 1B 篡改、全部 5 组测试与 4 项快速日测均通过；因 `r1` §0/§2/`SD-01` 表述未如实写明 `ace-core+a2x-rust+rustc-isolated-per-gen` 生成器构建路径与 2 项有界对齐，退回做有界 `plan_revision: 2` 合同对齐（代码无需返工）。
- `stage: new (replan)` · `PLAN-1504 r2` · `outcome: pass` · `next: review (focused round 2)`：按 Round 1 取证完成 §0/§1/§2/`SD-01`/§6/§7/§10 精确口径对齐（零代码漂移），提交 `plan-1504-dev` 进入 Round 2 聚焦终审。
- `stage: final` · `round: 2` · `PLAN-1504 r2` · `outcome: pass`（`e35acb2456` / 变基 `9b487a5b60`，零代码漂移）：确认 `F-1504-01` 彻底闭环、`SD-01` 精确无误，变基后 `ace-aac-bridge` / `ace-aac-gen1-conformance` (77/77) / `spark_gen1` (5/5) / `ac_gen1` (30/30) / `m7_c1_three_gen_certification` (4/4) 全绿；已合入 `master`、沉淀 `SD-01`、发布报告并归档清理。

## 10. 待澄清事项

- `aac/hir/core_hir.at` 对 `auto-parser-auto/gx_crypto.at` 的单处 `Str == str` 降级边界（导致本案三代生成器走 `ace-core+a2x-rust+rustc-isolated-per-gen` 而非 `aac1053-compile.exe` 直编）已明确登记交接至 M8；无 Auto 种子纯 Auto 恢复路径同步由并行 `PLAN-1505`（`M7-C2`）闭环。
- 从 AACE 闭包物理隔离手写文件后的干净重建、Debug vs Release 性能对照与最终 `v0.6-M7` 签收归 `PLAN-1506`（`M7-C3`）。
