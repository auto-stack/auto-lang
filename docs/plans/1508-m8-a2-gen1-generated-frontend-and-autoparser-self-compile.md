---
plan_id: PLAN-1508
status: drafting
feature_name: "M8 A2 · 全编译器主体生成式前端切入与 auto-parser-auto AAC 原生直编自举"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1506]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-parser]
current_step: 0
total_steps: 6
---

# [PLAN-1508] M8 A2 · 全编译器主体生成式前端切入与 auto-parser-auto AAC 原生直编自举

## 0. 变更摘要

直接承接 M7 签收清单 §7 移交的两项核心编译器自举收口工作（也是 `Parser-022` T-05 V-05 的前端与生成器核心）：
1. 补齐 `aac/hir/core_hir.at` 中 `Str == str`（及关联字符串等价比较）的受检 HIR 降层，使 Spark ARM64 原生 `Gen1/Gen2/Gen3` `aac1053-compile.exe` 能够**直接原生编译**冻结纯 Auto 生成器 `auto-parser@9387ff8745`（`bootstrap/auto-parser-auto/` 全 10 模块，含 `gx_crypto.at`），彻底消除 M7-C1 中三代生成器依赖 `ace-core+a2x-rust+rustc-isolated-per-gen` 的过渡路径；
2. 将 `tests/aac-gen1/src/lib.rs` 中的全编译器主体装配 `gen1_modules()` 与 `gen1_compile_modules()` 从手写 `syntax_{program,lexer,parse,grammar_data,frontend}.at` 切换至生成式五模块（`generated-auto-av`），使整个自编译编译器主体零依赖手写语法机（盘上 5 份旧手写源码零删改保留至 M8.5-E），并在 Spark Linux ARM64 上复证 `Gen2 == Gen3` 0 字节物理固定点与三代纯 AAC 直编生成器 5/5 & 40/40 逐字节一致。本案处于 `drafting`，尚未执行实施或测试。

## 1. 目标

1. **消除 `gx_crypto.at` `Str == str` 边界**：`aac/hir/core_hir.at` 正确降层所有 `Str`/`str` 等价比较，使 `aac1053-compile.exe` + Direct AC / Cranelift + LLD 直接将 `auto-parser-auto`（10 文件 7,033 行）编译为 Spark Linux ARM64 静态 ELF64（0 `PT_INTERP`、0 `PT_DYNAMIC`、0 禁用符号）；
2. **全主体 `gen1_modules()` / `gen1_compile_modules()` 切离手写语法机**：`prepare-gen1`（`debug`/`release`）与 `gen-next` 构建的 `aac1053-compile.exe` 报告 `generated-auto-av`，构建闭包中 `syntax_{program,lexer,parse,grammar_data,frontend}.at` 出现次数严格为 `0`；
3. **纯原生三代全闭环固定点复证**：在 Spark ARM64 上跑通 `Gen0 → Gen1 → Gen2 → Gen3`：
   - `Gen2 == Gen3` Compiler 静态 ELF64 & `s.abc` 0 字节差；
   - `Gen2 == Gen3` Boot 静态 ELF64（退出码 `1713488671`）0 字节差；
   - 每代由当代理编译的原生 `aac1053-compile.exe` **直接原生编译** `auto-parser-auto-gen{1,2,3}` 静态 ELF64（`build_path = "aac-direct-native-elf64"`，零 `ace-core`/零 `a2x-rust`/零 `rustc`），产出 5/5 `aac` 前端与 40/40 多配置逐字节一致，且 1 字节文法篡改 100% 检出。

## 2. 架构方案

1. **`aac/hir/core_hir.at` 精确有界修复**：
   - 定位 `gx_crypto.at` 中 `Str == str` / `Str != str` 的受检 HIR 降层路径（不放松任何类型检查或所有权规则，保持 `Str`/`str` 既有借用语义与 `str_eq_op` 一致），补齐单元与端到端回归测试。
2. **`tests/aac-gen1/src/lib.rs` 全主体生成式装配切换**：
   - `gen1_compile_modules()` 与 `gen1_modules()` 消费 `ace_aac_syntax_conformance::semantic_modules()`（即由 `auto-parser-auto` 产出的生成式 5 模块 + `aace_generated_frontend.at` 绑定为 `semantic_frontend.at`），移除手写 `syntax_program.at`、`syntax_lexer.at`、`syntax_parse.at`、`syntax_grammar_data.at`、`syntax_frontend.at` 进入 `gen1` 闭包；
   - 在 `prepare-gen1` 清单（`compile.manifest` / `receipt.json`）与 `certification.rs` 中显式记录 `frontend_mode = "generated-auto-av"`、`handwritten_syntax_files_in_closure = 0`，若检测到手写语法机混入或前端模式不符则 fail-closed 拒绝；
   - 确认并保持与 `PackagesFace::Auto` / `PackagesFace::AggregatesCt` 的真实装配一致，绝不通过条件跳过或空桩绕过。
3. **三代纯 AAC 直编 `auto-parser-auto` 链路**：
   - 在 `tests/aac-gen1/src/bin/gen-next.rs`（或专用子命令/认证驱动）中，每代使用刚生成的 `Gen{k}` `aac1053-compile.exe` + `ace-aac-bridge` 原生静态编译只读 `auto-parser@9387ff8745/bootstrap/auto-parser-auto/` 为 `auto-parser-auto-gen{k}.elf`；
   - 运行 `auto-parser-auto-gen{k}.elf` 直读 `grammars/auto-source.at` 产出 5/5 `aac` 前端与 40/40 配置，核对三代逐字节相等及 1B 文法篡改被 `aac-cert` 拒控；
   - 验证盘上 5 份旧手写源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）字节 SHA-256 与提交前完全一致（零删改，保留至 M8.5-E）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto `aac/`、`tests/aac-gen1`（Rust 驱动与认证器）、只读 `auto-parser@9387ff8745`（`v0.6-M7`）、`ld.lld`（LLD 23.1.5）。严格写面隔离：仅触碰 `aac/hir/core_hir.at`（单点修复）与 `tests/aac-gen1/`，不与 `PLAN-1507`（`scripts/`）或 `PLAN-1510`（`auto-host-runtime`/`examples`）冲突。

## 4. 需求分析与背景调查

- [M8 专项路线图 §1–2](../design/strategy/v06-m8-delivery-roadmap.md#batch1) · [M7 统一自举签收清单 §7](../guides/m7-bootstrap-signoff-checklist.md) · [PLAN-1504 报告](../reports/plan-1504.md) · [Parser-022 T-05](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)
- 实盘基线观察（`auto-lang@ec0e41fe15`）：
  - `tests/aac-gen1/src/lib.rs:416-461` 的 `gen1_modules()` 显式 `include_str!` 了全部 11 个 `aac/syntax/*.at` 文件（含 5 份手写语法机文件）；`lib.rs:762-764` 的 `gen1_compile_modules()` 显式回落 `handwritten_semantic_modules()`（M7 合流后的暂行过渡）；
  - `PLAN-1504` 实测三代固定点已通（Compiler `12,983,416 B` / Boot `1,279,696 B`），但在将 `auto-parser-auto` 送入 AAC 直接编译时，仅在 `gx_crypto.at` 遇到 `aac/hir/core_hir.at` 单处 `Str == str` 降层边界。

## 5. 详细设计

1. **`aac/hir/core_hir.at`**：支持 `Str == str` / `str == Str` / `Str != str` / `str != Str` 等价比较受检降层，保持 `Str` 所有权语义与无隐式拷贝/泄露；补充定向回归用例。
2. **`tests/aac-gen1/src/lib.rs` & `direct_ac.rs` & `bin/prepare-gen1.rs`**：
   - 将 `gen1_compile_modules()` 切换为消费生成式 5 模块 + `aace_generated_frontend.at`（严格校验 `assert_strict_handwritten_isolation`）；
   - 将 `gen1_modules()` 同步切离 5 份手写语法机文件，使整个编译主体不再包含任何手写语法机源码；
   - 在 `compile.manifest` / `receipt.json` 中固化 `frontend_mode="generated-auto-av"` 与 `handwritten_syntax_files=0`，错配时 `admit_compile_from` / `gen-next` / `aac-cert` 全部 fail-closed。
3. **`tests/aac-gen1/src/certification.rs` & `bin/gen-next.rs`**：
   - 升级三代生成器构建收据，强制记录并校验证明 `build_path == "aac-direct-native-elf64"`（由 `Gen{k}` `aac1053-compile.exe` 直编，零 `ace-core`/零 `a2x-rust`/零 `rustc`）及静态 ELF64 零 `PT_INTERP`/零禁用符号属性；
   - 保留 `aac-cert` 全部 8 类篡改负控（6 ELF64 + 2 前端/生成器）并新增“手写语法机偷渡进 `gen1` 闭包”与“非直编生成器冒充”两类负控。

### 规范增量

- **SD-1508-01**：目标文件 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [Design 59](../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)。
  - **变更前**：`tests/aac-gen1` 的 `gen1_modules()`/`gen1_compile_modules()` 仍含 5 份手写语法机文件，且 `auto-parser-auto` 三代生成器经 `ace-core+a2x-rust+rustc-isolated-per-gen` 重建。
  - **变更后**：`gen1_modules()` 与 `gen1_compile_modules()` 全面切至生成式五模块（`generated-auto-av`，闭包 0 手写语法机，盘上源码零删改保留至 M8.5-E），且 `Gen1/Gen2/Gen3` `aac1053-compile.exe` 直接原生编译 `auto-parser-auto` 全 10 模块为静态 ELF64 并收敛至 0 字节固定点。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1508"
mkdir -p "$P/tmp" "$P/gen1-debug" "$P/gen1-release" "$P/three-gen"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""

# 1. 双模式制备新生成式全主体 Gen1
cargo run --offline --locked -p ace-aac-gen1 --bin prepare-gen1 -- --mode debug --cold "$P/gen1-debug"
cargo run --offline --locked -p ace-aac-gen1 --bin prepare-gen1 -- --mode release --cold "$P/gen1-release"

# 2. 原生三代固定点 + 纯 AAC 直编 auto-parser-auto 三代认证 + 全部负控
# （具体命令由 T-03 固化到 tests/aac-gen1 入口，含 gen-next 与 aac-cert）
cargo test --offline --locked -p ace-aac-gen1 --test spark_gen1 -- --test-threads=1
python3 -B scripts/fixed-tests.py run ace-aac-gen1 ace-aac-bridge ace-aac-frontend
```

- V-01 / AC-01：`aac1053-compile.exe` 原生直编 `gx_crypto.at` 及完整 10 模块 `auto-parser-auto` 成功产出静态 ELF64（0 `PT_INTERP`/0 禁用符号），实跑输出 5/5 `aac` 与 40/40 多配置逐字节一致。
- V-02 / AC-02：`gen1_modules()` 与 `gen1_compile_modules()` 闭包手写语法文件数 = `0`，`aac1053-compile.exe` 声明 `generated-auto-av`，盘上 5 份手写源码 SHA-256 零改动。
- V-03 / AC-03：Spark ARM64 `Gen2 == Gen3` Compiler / Boot / `s.abc` 均 0 字节差，三代纯 AAC 直编生成器 5/5 & 40/40 逐字节一致且 1B 文法篡改与手写偷渡负控 100% 拒控。
- V-04 / AC-04：受影响固定组并集（`ace-aac-gen1`、`ace-aac-bridge`、`ace-aac-frontend`）全绿。
- 状态：全部待执行（`drafting`）。

## 7. 验收标准

- AC-01 · work：关闭 `aac/hir/core_hir.at` `Str == str` 边界，实现 `Gen1/Gen2/Gen3` 原生直编 `auto-parser-auto`（全 10 模块，静态 ELF64 零动态依赖、零 `ace-core`/零 `rustc` 过渡）。
- AC-02 · work：`gen1_modules()` 与 `gen1_compile_modules()` 彻底切离 5 份手写语法机文件并走 `generated-auto-av`，盘上旧手写源码零改动保留。
- AC-03 · work：Spark Linux ARM64 实证 `Gen2 == Gen3` Compiler/Boot/`s.abc` 0 字节差、三代直编生成器 5/5 & 40/40 逐字节一致，及 `aac-cert` 全部篡改与手写偷渡负控全绿。
- AC-04 · review / merge：独立复审在干净环境复跑三代直编与负控，合入 `master`、落 `SD-1508-01`、发布报告并归档清理。

## 8. 执行步骤

- [ ] T-01 · work · 复现 `gx_crypto.at` `Str == str` 编译边界并定位 `aac/hir/core_hir.at` 精确修复点；盘点 `gen1_modules()`/`gen1_compile_modules()` 所有消费者。
- [ ] T-02 · work · 修复 `aac/hir/core_hir.at` `Str == str` 降层并验证 `auto-parser-auto` 全 10 模块 AAC 原生静态编译及 40/40 逐字节发射。
- [ ] T-03 · work · 将 `tests/aac-gen1/src/lib.rs` 的 `gen1_modules()`/`gen1_compile_modules()` 切至生成式五模块（`generated-auto-av`），补齐闭包零手写门禁与清单字段。
- [ ] T-04 · work · 升级 `gen-next` / `certification.rs` / `aac-cert` 接入纯 AAC 直编三代生成器路径与新增负控，在 Spark ARM64 实跑三代 0 字节固定点与受影响固定组，提交至专树 `plan-1508-dev`（worktree `~/.codex/worktrees/plan-1508`）。
- [ ] T-05 · review · 独立复审复跑双模式制备、三代直编固定点、全部负控及盘上源码零删改校验，记录 `docs/reviews/plan-1508.md`。
- [ ] T-06 · merge · 跑冻结受影响固定组并集、合入 `master`、落 `SD-1508-01`、同步路线图、发布报告并归档清理。

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1508 r1 · outcome: pass · next: 等待用户确认 M8 首批四案后进入 work（semantic baseline: `auto-lang@ec0e41fe15` / `v0.6-M7`, [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)）。

## 10. 待澄清事项

- 无阻断性未决设计问题；待用户确认 M8 首批四案（`PLAN-1507`～`1510`）授权进入实施。
