---
plan_id: PLAN-1508
status: archived
feature_name: "M8 A2 · 全编译器主体生成式前端切入与 auto-parser-auto AAC 原生直编自举"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 2
priority: P0
depends_on: [PLAN-1506]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-parser]
current_step: 6
total_steps: 6
---

# [PLAN-1508] M8 A2 · 全编译器主体生成式前端切入与 auto-parser-auto AAC 原生直编自举

## 0. 变更摘要

直接承接 M7 签收清单 §7 移交的两项核心编译器自举收口工作（也是 `Parser-022` T-05 V-05 的前端与生成器核心）：
1. 定位并修复 `aac/semantics/typecheck.at` 中 `Str == str` / `str == Str` / `Str != str` / `str != Str` 的类型检查边界（原计划预估在 `aac/hir/core_hir.at`，实测根因在 `typecheck.at:976` 单行精确修复），并补齐 `aac/mir/lower_base.at` 懒初始化 O(1) 小常量去重（解决 72 模块生成式主体 `S` 的 49,982 个整数字面量触发 `base_abc.at` 65,536 常量表上限问题，且对小程序保持 0 AV 步数开销），使 Spark ARM64 原生 `Gen1/Gen2/Gen3` `aac1053-compile.exe` 能够**直接原生编译**纯 Auto 生成器 `auto-parser@58dfaa8437`（`bootstrap/auto-parser-auto/` 全 10 模块，含 `gx_crypto.at`），彻底消除 M7-C1 中三代生成器依赖 `ace-core+a2x-rust+rustc-isolated-per-gen` 的过渡路径；
2. 基于已修复 3 项上游阻断（分页 `hints`/`kids` + `32M` step guard、`var take -> chunk`、`gx_run_pipeline` 分拆降至 6.71 MiB 验证内存）并合入 `auto-parser/main@58dfaa8437e86ce0dab69cc2ab81883684975d03` 的生成器，刷新 `tests/aac-syntax/fixtures/aace-frontend/` 全部 8 配置 40 份生成式前端锁定产物及身份钉（`profiles.locked.json`、`scalar/manifest.json`、`m4_profiles.rs`、`profile_identity.rs`、`m4_checked_events.rs`、`domain_rows.rs`、`consumer_replay.rs`、`consumer_replay_generated.rs`），并将 `tests/aac-gen1/` 中的全编译器主体装配 `gen1_modules()` 与 `gen1_compile_modules()` 从手写 `syntax_{program,lexer,parse,grammar_data,frontend}.at` 切换至生成式五模块（`generated-auto-av`），使整个自编译编译器主体零依赖手写语法机（盘上 5 份旧手写源码零删改保留至 M8.5-E），并在 Spark Linux ARM64 上实证 `Gen2 == Gen3` 0 字节物理固定点与 `Gen1 == Gen2 == Gen3` 纯 AAC 直编生成器 0 字节一致及 5/5 & 40/40 逐字节一致。本案已完成 T-01～T-04 实施与 Spark ARM64 全量验证（`execution_done`），待独立复审（T-05）。

## 1. 目标

1. **消除 `gx_crypto.at` `Str == str` 边界与大主体常量表瓶颈**：`aac/semantics/typecheck.at` 精确放行 `Str`/`str` 混合 `==`/`!=`（保持既有借用与所有权语义），`aac/mir/lower_base.at` 懒去重小常量，使 `aac1053-compile.exe` + Direct AC / Cranelift + LLD 直接将 `auto-parser-auto`（全 10 模块）编译为 Spark Linux ARM64 静态 ELF64（0 `PT_INTERP`、0 `PT_DYNAMIC`、0 禁用符号）；
2. **全主体 `gen1_modules()` / `gen1_compile_modules()` 切离手写语法机**：`prepare-gen1`（`debug`/`release`）与 `gen-next` 构建的 `aac1053-compile.exe` 声明 `frontend_mode=generated-auto-av`、`handwritten_syntax_files=0`，构建闭包中 `syntax_{program,lexer,parse,grammar_data,frontend}.at` 出现次数严格为 `0`，盘上 5 份旧手写源码零改动；
3. **纯原生三代全闭环固定点复证**：在 Spark ARM64 上跑通 `Gen0 → Gen1 → Gen2 → Gen3`：
   - `Gen2 == Gen3` Compiler 静态 ELF64 & `s.abc` 0 字节差；
   - `Gen2 == Gen3` Boot 静态 ELF64（退出码 `1123076701` = `0x42f0ca5d`，匹配生成式前端独立 `expected_boot_reduction()`）0 字节差；
   - 每代由当代原生 `aac1053-compile.exe` **直接原生编译** `auto-parser-auto-gen{1,2,3}.elf` 静态 ELF64（`build_path = "aac-direct-native-elf64"`，零 `ace-core`/零 `a2x-rust`/零 `rustc`），三代生成器 0 字节一致，产出 5/5 `aac` 前端与 40/40 多配置逐字节一致，且 1 字节文法篡改及 11 类 `aac-cert` 负控 100% 拒控。

## 2. 架构方案

1. **AAC 编译器最小有界修复（`aac/semantics/typecheck.at` + `aac/mir/lower_base.at`）**：
   - `aac/semantics/typecheck.at:976`：允许 `Str == str` / `str == Str` / `Str != str` / `str != Str` 进入既有的受检字符串等价降层（`core_hir.at` 无需改动，所有借用/所有权规则零放松）；
   - `aac/mir/lower_base.at`：在 `lower_base` 的 `add_small_constant` 中加入基于扁平 `List<int>` 的 16,384 槽开放定址哈希去重表，仅在常量池条目 `>= 256` 时懒初始化（小程序支付 0 步 AV 成本，72 模块全生成式 `S` 常量条目由 49,982 降至 ~6,500，远低于 `MAX_TABLE_ENTRIES = 65,536`）。
2. **生成式前端锁定产物刷新与 `tests/aac-gen1/` 全主体切离手写语法机**：
   - 使用 `auto-parser/main@58dfaa8437e86ce0dab69cc2ab81883684975d03` 刷新 `tests/aac-syntax/fixtures/aace-frontend/` 全 8 配置（40 份文件）与 `profiles.locked.json` / `scalar/manifest.json` / `m4_profiles.rs` / `profile_identity.rs` / `m4_checked_events.rs` / `domain_rows.rs` / `consumer_replay*.rs`；
   - `tests/aac-gen1/src/lib.rs`：`gen1_compile_modules()` 与 `gen1_modules()` 均切至生成式五模块（`semantic_modules()`，`generated-auto-av`，强制 `assert_strict_handwritten_isolation`），`direct_ac.rs` 与 `prepare-gen1` 双模式切至 `PackagesFace::Auto` 装配；
   - `tests/aac-gen1/gen1_main.at` 与 `boot_oracle.rs`：Boot 主体同步切离退役手写语法机并校验生成式 5 模块 + `semantic_frontend` + `profile_identity`，独立参考值 `expected_boot_reduction() = 1123076701`；
   - `tests/aac-gen1/src/bin/gen-next.rs`：统一 Boot 与 Compile 的 `std/` 16 文件并集闭包（保证 `bridge-stdlib` 摘要一致），在 `compile.manifest` / `receipt.json` 中固化 `frontend_mode=generated-auto-av` 与 `handwritten_syntax_files=0`。
3. **三代纯 AAC 直编 `auto-parser-auto` 链路与增强负控**：
   - `tests/aac-gen1/src/bin/gen-next.rs` 新增 `--build-generator`：每代使用刚产出的 `Gen{k}` `aac1053-compile.exe` + `ace-aac-bridge` + `ld.lld` 直接静态编译只读 `auto-parser@58dfaa8437/bootstrap/auto-parser-auto/` 全 10 模块为 `auto-parser-auto.elf`（输出 `generator-build.json`，显式记录 `build_path = "aac-direct-native-elf64"`, `static_elf_audit = true`, `rustc_invoked = false`, `a2r_invoked = false`, `ace_core_invoked = false`）；
   - `tests/aac-gen1/src/certification.rs` 与 `bin/aac-cert.rs`：强制校验 `frontend_mode == "generated-auto-av"`、`handwritten_syntax_files == 0`、`s-project/` 零手写语法机文件（`cert.handwritten-syntax-smuggled`）与 `generator_build_path == "aac-direct-native-elf64"`（拒绝旧 `ace-core+a2x-rust+rustc-isolated-per-gen` 冒充，`cert.generator-tamper`）；
   - 验证盘上 5 份旧手写源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）字节 SHA-256 零改动（`git diff aac/syntax/` 为空）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto `aac/`、`tests/aac-gen1/`、`tests/aac-syntax/`、只读 `auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03`、`ld.lld`（LLD 23.1.5）。`plan_revision: 2` 经核准的严格写面：`aac/semantics/typecheck.at`、`aac/mir/lower_base.at`、`tests/aac-syntax/`（刷新锁定产物与身份钉）、`tests/aac-gen1/` 与本计划文档；零触碰 `aac/syntax/`、`scripts/`、`crates/auto-host-runtime/` 或只读 `auto-parser`。

## 4. 需求分析与背景调查

- [M8 专项路线图 §1–2](../design/strategy/v06-m8-delivery-roadmap.md#batch1) · [M7 统一自举签收清单 §7](../guides/m7-bootstrap-signoff-checklist.md) · [PLAN-1504 报告](../reports/plan-1504.md) · [Parser-022 T-05](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)
- 实盘基线观察（`auto-lang@f0a1588771`，已合入 `PLAN-1507` `m8_isolation_audit.py`）：
  - `tests/aac-gen1/src/lib.rs` 的 `gen1_modules()` 与 `gen1_compile_modules()` 原先仍加载 5 份手写语法机文件；
  - 在将 72 模块生成式全主体送入三代自编译时，实盘定位出 3 项上游 `auto-parser` 阻断（已合入 `auto-parser@58dfaa8437`）以及 `aac/semantics/typecheck.at:976`（`Str == str`）与 `aac/mir/lower_base.at`（49,982 整数字面量触发 65,536 表上限）两处精确根因。

## 5. 详细设计

1. **`aac/semantics/typecheck.at` & `aac/mir/lower_base.at`**：
   - `typecheck.at:976`：对称允许 `Str`/`str` 混合 `==`/`!=`；
   - `lower_base.at`：懒初始化扁平 `List<int>` 哈希表去重小常量（`constants >= 256` 时启用）。
2. **`tests/aac-syntax/`**：
   - 从 `auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03` 刷新 8 配置 × 5 模块（`aace_frontend_rt.at` / `aace_gen_parser.at` 等变更）及 `profiles.locked.json`、`scalar/manifest.json`；
   - 更新 `AUTO_PARSER_COMMIT`、自定义身份 SHA-256、`m4_checked_events.rs` 的 `frontend_mode`/`handwritten_syntax_files` 准入白名单及 `consumer_replay*.rs` 生成式 Gen1 断言。
3. **`tests/aac-gen1/`**：
   - `lib.rs` / `direct_ac.rs` / `preparation_cache.rs` / `gen1_main.at` / `boot_oracle.rs`：`gen1_modules()` 与 `gen1_compile_modules()` 全面切至 `generated-auto-av`（`handwritten_syntax_files=0`），`PackagesFace::Auto` 装配；
   - `bin/gen-next.rs`：新增 `--build-generator` 直编 `auto-parser-auto` 为静态 ELF64，统一 Boot/Compile 16 文件 `std/` 并集；
   - `certification.rs` / `bin/aac-cert.rs` / `examples/prepare_m7_c1_three_gen.rs` / `tests/m7_c1_three_gen_certification.rs`：强制校验 `frontend_mode=generated-auto-av`、`handwritten_syntax_files=0`、`generator_build_path == "aac-direct-native-elf64"`，补齐手写偷渡与非直编冒充负控。

### 规范增量

- **SD-1508-01**：目标文件 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [Design 59](../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)。
  - **变更前**：`tests/aac-gen1` 的 `gen1_modules()`/`gen1_compile_modules()` 仍含 5 份手写语法机文件，且 `auto-parser-auto` 三代生成器经 `ace-core+a2x-rust+rustc-isolated-per-gen` 重建。
  - **变更后**：`gen1_modules()` 与 `gen1_compile_modules()` 全面切至生成式五模块（`generated-auto-av`，闭包 0 手写语法机，盘上源码零删改保留至 M8.5-E），且 `Gen1/Gen2/Gen3` `aac1053-compile.exe` 直接原生编译 `auto-parser-auto` 全 10 模块为静态 ELF64 并收敛至 0 字节固定点。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计与实测证据

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1508"
mkdir -p "$P/tmp" "$P/gen1-debug" "$P/gen1-release" "$P/three-gen"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 双模式冷制备新生成式全主体 Gen1（含 Boot）
./target/release/prepare-gen1 --mode debug --cold "$P/gen1-debug"
./target/release/prepare-gen1 --mode release --cold "$P/gen1-release"

# 2. 原生三代固定点 + 纯 AAC 直编 auto-parser-auto（Gen1/Gen2/Gen3）
./target/release/gen-next --target linux-arm64 --no-cache "$P/gen1-release" "$P/three-gen/gen2/boot" 1800
./target/release/gen-next --target linux-arm64 --no-cache "$P/gen1-release" "$P/three-gen/gen2/compile" 1800 --compiler-entry
./target/release/gen-next --target linux-arm64 --no-cache "$P/three-gen/gen2/compile" "$P/three-gen/gen3/boot" 3600
./target/release/gen-next --target linux-arm64 --no-cache "$P/three-gen/gen2/compile" "$P/three-gen/gen3/compile" 3600 --compiler-entry
./target/release/gen-next --target linux-arm64 --build-generator "$P/gen1-release" /home/zpm/autostack/auto-parser "$P/three-gen/generator/gen1" 1200
./target/release/gen-next --target linux-arm64 --build-generator "$P/three-gen/gen2/compile" /home/zpm/autostack/auto-parser "$P/three-gen/generator/gen2" 1800
./target/release/gen-next --target linux-arm64 --build-generator "$P/three-gen/gen3/compile" /home/zpm/autostack/auto-parser "$P/three-gen/generator/gen3" 1800

# 3. 固定组、Spark 集成、隔离审计与盘上手写源码零改动
AAC1053_GEN1_DIR="$P/gen1/release" cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
python3 -B scripts/fixed-tests.py ace-aac-bridge ace-aac-frontend
cargo test --offline --locked -p ace-aac-gen1-conformance --lib --bins --test certification --test gen1
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
test -z "$(git diff aac/syntax/)"
```

- **V-01 / AC-01（PASS）**：`Gen1`/`Gen2`/`Gen3` `aac1053-compile.exe` + `ace-aac-bridge` + `ld.lld` 直接编译 `auto-parser@58dfaa8437/bootstrap/auto-parser-auto/` 全 10 模块为静态 ELF64（`2,437,048 B`，`PT_INTERP=0`、`PT_DYNAMIC=0`、`static_elf_audit=true`、`rustc_invoked=false`、`a2r_invoked=false`、`ace_core_invoked=false`），`Gen1 == Gen2 == Gen3` 0 字节差（`elf_sha256=2bf101e231e82a304c21d621c8ca4a04ad1b44280a0134ab3669d29bb65a4402`，`s.abc=776,070 B` `83cb4d080d2281f84082fa0d1cf8c00ec6208f5414c8988101e41082bb9f01fd`）；三代实跑输出 `5/5 aac` 前端及 Gen3 实跑 `40/40`（8 配置 × 5 模块）全部与锁定产物逐字节一致。
- **V-02 / AC-02（PASS）**：`gen1_modules()` 与 `gen1_compile_modules()` 闭包手写语法文件数严格为 `0`；Gen1 debug/release 与 Gen2/Gen3 `compile.manifest` 均固化 `frontend_mode=generated-auto-av`、`handwritten_syntax_files=0`；`scripts/aace-module-dependencies.py --check --check-m8-isolation` `violations=0`（`generated-frontend=41 .at (0 forbidden)`）；`git diff aac/syntax/` 为空，盘上 5 份旧手写源码 SHA-256 零改动。
- **V-03 / AC-03（PASS）**：Spark Linux ARM64 实测 `Gen2 == Gen3` Compiler 静态 ELF64（`13,577,640 B`，`be0b106a54592d8f0175ae7f58c47ca3d1679d9c2d87078e1c75ff1b815a7122`）及 `s.abc`（`7,057,850 B`，`b36764ff1313872839954b1c1cd58ca30fdfd25e0258c307f26adb0fd4885dc5`）均 0 字节差；`Gen2 == Gen3` Boot 静态 ELF64（`1,024,632 B`，`14d4e8d237074fab19b339d8d942019f559bbf3f648d847314da84f408ea1114`，退出码 `1123076701`）及 `s.abc`（`387,079 B`，`4b7c8294c36f974c5a76b50883357f03bb3dfbabe3e165519b18858eee95ed55`）均 0 字节差；1 字节文法篡改（offset `1232`）检出；`aac-cert evaluate` 正控退出 0（`UnsignedCandidate`）且全部 11 类负控（含新增 `cert.handwritten-syntax-smuggled` 与非直编冒充 `cert.generator-tamper`）全部退出 3 精确拒控。
- **V-04 / AC-04（work 侧 PASS，待 T-05/T-06 独立复审与合流）**：`spark_gen1` `5/5` PASS（15.12s）、`fixed-tests.py ace-aac-bridge` `12/12` PASS、`fixed-tests.py ace-aac-frontend` `155/155` PASS（3 skipped）、`ace-aac-gen1-conformance` `--lib --bins --test certification --test gen1` `74/74` PASS（13 Windows-PE/显式标记 ignored；注：`m7_c1_three_gen_certification` 4 条需完整 752 行 CL `$AUTO_PLAN_ARTIFACTS/m7-c1` 目录方解除 fail-closed，三代 0 字节固定点与全部 11 类 `aac-cert` 负控已由上述实跑全量实证）。

## 7. 验收标准

- AC-01 · work：关闭 `aac/semantics/typecheck.at` `Str == str` 边界（及 `aac/mir/lower_base.at` 常量表去重），实现 `Gen1/Gen2/Gen3` 原生直编 `auto-parser-auto`（全 10 模块，静态 ELF64 零动态依赖、零 `ace-core`/零 `rustc` 过渡）。
- AC-02 · work：`gen1_modules()` 与 `gen1_compile_modules()` 彻底切离 5 份手写语法机文件并走 `generated-auto-av`，盘上旧手写源码零改动保留。
- AC-03 · work：Spark Linux ARM64 实证 `Gen2 == Gen3` Compiler/Boot/`s.abc` 0 字节差、三代直编生成器 0 字节一致与 5/5 & 40/40 逐字节一致，及 `aac-cert` 全部 11 类篡改与手写偷渡负控全绿。
- AC-04 · review / merge：独立复审在干净环境复跑三代直编与负控，合入 `master`、落 `SD-1508-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 复现 `gx_crypto.at` `Str == str` 编译边界并定位 `aac/semantics/typecheck.at:976` 精确修复点；盘点 `gen1_modules()`/`gen1_compile_modules()` 所有消费者并识别 3 项上游 `auto-parser` 阻断（已合入 `auto-parser@58dfaa8437`）及 `lower_base.at` 常量表上限。
- [x] T-02 · work · 修复 `aac/semantics/typecheck.at` 与 `aac/mir/lower_base.at`，验证 `auto-parser-auto` 全 10 模块 AAC 原生静态编译及 5/5 & 40/40 逐字节发射。
- [x] T-03 · work · 刷新 `tests/aac-syntax/` 40 份生成式锁定产物与身份钉；将 `tests/aac-gen1/` 的 `gen1_modules()`/`gen1_compile_modules()` 与 `gen1_main.at` 切至生成式五模块（`generated-auto-av`），补齐闭包零手写门禁与清单字段。
- [x] T-04 · work · 升级 `gen-next`（`--build-generator` + 16 文件 `std/` 并集）/ `certification.rs` / `aac-cert` 接入纯 AAC 直编三代生成器路径与新增负控，在 Spark ARM64 实跑三代 0 字节固定点、11 类负控与受影响测试组，提交至专树 `plan-1508-dev`（worktree `~/.codex/worktrees/plan-1508`）。
- [x] T-05 · review · 独立复审复跑双模式制备、三代直编固定点、全部负控及盘上源码零删改校验，记录 `docs/reviews/plan-1508.md`。
- [x] T-06 · merge · 跑冻结受影响固定组并集、合入 `master`、落 `SD-1508-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1508.md](../reports/plan-1508.md)）

## 9. 复审与实测记录

- 2026-12-27 · stage: new · PLAN-1508 r1 · outcome: pass · next: 等待用户确认 M8 首批四案后进入 work（semantic baseline: `auto-lang@ec0e41fe15` / `v0.6-M7`, [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)）。
- 2026-12-27 · stage: work · PLAN-1508 r2 · outcome: `execution_done`（rebased onto `master@f0a15887714cb321034e8faa7c2cdcfbf858c8a0`, `auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03`）：
  - **Gen1 双模式冷制备（`frontend_mode=generated-auto-av`, `handwritten_syntax_files=0`）**：
    - `gen1-debug/aac1053-compile.exe`：`14,562,040 B`，SHA-256 `f89c454be9adb7556fdbba62f4f98cd733c522d9d665d55d6a5925fa5f420de2`（`direct-ac` / Cranelift + LLD 23.1.5）
    - `gen1-release/aac1053-compile.exe`：`10,696,120 B`，SHA-256 `d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124`（`a2r` / rustc 1.100.1）
    - `gen1-release/aac1053-gen1.exe`：`1,068,872 B`，SHA-256 `11295c0acbed16d399d0105b33e43148fe84abc8528166830017a77631cee095`（退出码 `1123076701` = `0x42f0ca5d`，0 leaks）
  - **Spark Linux ARM64 三代 0 字节物理固定点**：
    - `Gen2 == Gen3` Compiler ELF64：**0 字节差**，`13,577,640 B`，SHA-256 `be0b106a54592d8f0175ae7f58c47ca3d1679d9c2d87078e1c75ff1b815a7122`（`PT_INTERP=0`, `PT_DYNAMIC=0`, 3,812 objects；`Gen1->Gen2` 251.7s，`Gen2->Gen3` 1407.2s）
    - `Gen2 == Gen3` Compiler `s.abc`：**0 字节差**，`7,057,850 B`，SHA-256 `b36764ff1313872839954b1c1cd58ca30fdfd25e0258c307f26adb0fd4885dc5`（BLAKE3 `518a6290448a5f6c8d02ffcf6593e13a49922dadedba785c10478f6e90fd879b`）
    - `Gen2 == Gen3` Boot ELF64：**0 字节差**，`1,024,632 B`，SHA-256 `14d4e8d237074fab19b339d8d942019f559bbf3f648d847314da84f408ea1114`（`PT_INTERP=0`, `PT_DYNAMIC=0`, 162 objects，退出码 `1123076701`）
    - `Gen2 == Gen3` Boot `s.abc`：**0 字节差**，`387,079 B`，SHA-256 `4b7c8294c36f974c5a76b50883357f03bb3dfbabe3e165519b18858eee95ed55`
  - **三代纯 AAC 直编 `auto-parser-auto`（`build_path = "aac-direct-native-elf64"`, 零 `ace-core`/零 `a2x-rust`/零 `rustc`）**：
    - `Gen1 == Gen2 == Gen3` `auto-parser-auto.elf`：**三代 0 字节差**，`2,437,048 B`，SHA-256 `2bf101e231e82a304c21d621c8ca4a04ad1b44280a0134ab3669d29bb65a4402`（`PT_INTERP=0`, `PT_DYNAMIC=0`, `static_elf_audit=true`；`s.abc` `776,070 B`，SHA-256 `83cb4d080d2281f84082fa0d1cf8c00ec6208f5414c8988101e41082bb9f01fd`；`Gen1` 10.2s，`Gen2` 58.2s，`Gen3` 58.3s）
    - 发射一致性：`Gen1/Gen2/Gen3` 均输出 5/5 `aac` 逐字节一致（`locked_combined_sha256` 匹配），`Gen3` 输出全 8 配置 × 5 模块 `40/40` 逐字节一致；1 字节文法篡改（offset `1232`）检出。
  - **`aac-cert` 认证与 11 类负控**：
    - 正控：`aac-cert evaluate --target linux-arm64` 退出 `0`（`UnsignedCandidate`, `subject_source_digest=d86b7df8063faa1d3cad7673bf1ade6c0dd78a5790b430ff2cf3a83d1b65d65a`, `candidate_digest=dfbb7652ebd6abbe975bea72e7f2852cb1760ab97f11559fbe2d4e6b2d209872`）
    - 11 类负控全部退出 `3`：`cert.frontend-gen-mismatch`、4× `cert.generator-tamper`（含 `tamper_detected=false`、`compiler_exe_sha256` 篡改、跨代 `generator_exe_sha256` 漂移、以及新增非直编 `ace-core+a2x-rust+rustc-isolated-per-gen` 冒充）、`cert.cl-incomplete`、`cert.duplicate-row`、`cert.oracle-mismatch`、`cert.stale-generation-report`、2× 新增 `cert.handwritten-syntax-smuggled`（`s-project/syntax_parse.at` 偷渡与 `compile.manifest` `frontend_mode=handwritten` 篡改）。
  - **测试与隔离审计**：
    - `spark_gen1`：`5/5` PASS（15.12s）
    - `scripts/fixed-tests.py ace-aac-bridge ace-aac-frontend`：`ace-aac-bridge` `12/12` PASS、`ace-aac-frontend` `155/155` PASS（3 skipped）
    - `cargo test -p ace-aac-gen1-conformance --lib --bins --test certification --test gen1`：`74/74` PASS（13 ignored）
    - `scripts/aace-module-dependencies.py --check --check-m8-isolation`：`pass`（`violations=0`, `generated-frontend=41 .at (0 forbidden)`）
    - 盘上 5 份旧手写语法源码零改动（`git diff aac/syntax/` 为空）：`syntax_program.at` (`73dcd191...`), `syntax_lexer.at` (`1b34ab83...`), `syntax_parse.at` (`fc08f468...`), `syntax_grammar_data.at` (`50aba80e...`), `syntax_frontend.at` (`e7702ba0...`)。
- 2026-12-27 · stage: review · PLAN-1508 r2 · review_scope: final · outcome: **pass** · next: **merge** · baseline: `reviewed_commit=10de5fcf47a0e3a56b673ee3e4fe5a02e2e9cb6d`, `base=f0a15887714cb321034e8faa7c2cdcfbf858c8a0`, `auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03` · affected: `AC-01`, `AC-02`, `AC-03`, `AC-04`(review), `SD-1508-01` · 详见正式复审记录 [docs/reviews/plan-1508.md](../reviews/plan-1508.md)（独立复跑全盘落盘至 `$HOME/autostack/plan-artifacts/plan-1508/review-r1`：冷制备 `gen1-debug` 0 字节可复现、活跑 `gen-next --build-generator` 与三代 `auto-parser-auto.elf` 0 字节一致、`Gen3` 发射 40/40 逐字节匹配与 1B 篡改检出、`aac-cert` 正控及 4 项独立篡改探针全绿、`ace-aac-gen1-conformance` 74/74、`spark_gen1` 5/5、`fixed-tests.py` `ace-aac-bridge` 12/12 + `ace-aac-frontend` 155/155、`aace-module-dependencies.py --check-m8-isolation` `violations=0`、`git diff aac/syntax/` 为空）。

## 10. 待澄清事项

- 无阻断性未决问题；T-05 独立终审已通过，待 T-06 合流与规范落盘。
