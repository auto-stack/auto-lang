---
plan_id: PLAN-1497
status: archived
feature_name: "M7 A2 · AAC Spark ARM64 原生三代自编译链与 ELF64 独立认证父门"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1495]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1497] M7 A2 · AAC Spark ARM64 原生三代自编译链与 ELF64 独立认证父门

## 0. 变更摘要

将 `tests/aac-gen1` 中原仅支持 Windows PE 的 `gen-next`（`Gen1 → Gen2 → Gen3` 自编译驱动）与 `aac-cert`（独立认证父门）完整迁通到 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）静态 ELF64**，新增 `tests/aac-gen1/src/elf.rs`（ELF64 AArch64 确定性规范化与零动态依赖/导入审计），在 Spark 上跑通真实 **`Gen0 → Gen1 → Gen2 → Gen3`** 原生自编译并实证 `Gen2` 与 `Gen3` 产物的确定性固定点、仓外重定位独立运行及 4 类认证篡改反控。

## 1. 目标

在完整 CL 闭环（`M7-B2`）之前，先把 Spark Linux ARM64 上的 **AAC 原生三代物理自举链与独立认证父门** 跑通并冻结：
1. `Gen0`（`prepare-gen1`）产 `Gen1`；`Gen1` 独立编译整棵 `aac/` 源码树产 `Gen2`（Boot + Compiler ELF64 AArch64）；`Gen2` 独立编译同一源码树产 `Gen3`（Boot + Compiler ELF64 AArch64）；
2. 验证 `Gen2` 与 `Gen3` 的 `s.abc` 逐字节相等（SHA-256 精确一致）且规范化后的 `ELF64 AArch64` 固定点一致（无未声明动态依赖/无 `PT_INTERP`/无隐式 Rust 语义回落），将 `Gen2`/`Gen3` 迁至仓外目录可独立运行且得出一致结果（Boot 退出码与 Compiler 编译 `14/257/43/17`）；
3. `aac-cert evaluate` 支持 `--target linux-arm64`（保留原 Windows PE 逻辑零退化），通过全部 4 类篡改反控，并在 CL 尚未 100% 闭环时诚实 fail-closed 返回 `cert.cl-incomplete`（绝不伪造签发）。

## 2. 架构方案

1. **新增 `tests/aac-gen1/src/elf.rs`**：
   - 解析 ELF64 Header / Program Headers / Section Headers（验证 `EI_CLASS=ELFCLASS64`、`EI_DATA=ELFDATA2LSB`、`e_machine=EM_AARCH64`）；
   - **静态导入与动态依赖审计（`verify_declared_elf_runtime`）**：拒绝任何 `PT_INTERP` / `PT_DYNAMIC`（验证零动态依赖静态 ELF64，或只允许显式声明白名单），拒绝任何隐式 Rust `ace_core`/`ace_semantics` 符号；
   - **有界确定性规范化（`normalize_elf_for_determinism`）**：只对事前具名的非代码元数据字段（如 `.note.gnu.build-id` 若存在）做有界清零，严禁触碰 `.text`/`.rodata`/`.data`/重定位表/符号表，任意 1 字节代码或常量篡改必触发 `cert.determinism-code-diff`。
2. **扩展 `tests/aac-gen1/src/bin/gen-next.rs` 支持 Spark Linux ARM64**：
   - 保留原 Windows 路径不变；新增 Linux ARM64 车道：选择 Linux 平台模块（`sysplat_lnx*` + `ct_domains_lnx.at`，剔除 `sysplat_win*`/`ct_domains_win.at`），消费 `Gen1`/`Gen2` 输出的 `s.abc` 经 `ace-native` ARM64 发射与 `ld.lld` 静态链接生成下一代 `aac1053-compile.exe` 与 `aac1054-gen{2,3}.exe`（ELF64 AArch64），记录完整代际清单（含 `parent_compiler_digest`、源码树哈希、`s.abc` SHA-256、ELF SHA-256 与分段耗时）。
3. **扩展 `tests/aac-gen1/src/certification.rs` 与 `bin/aac-cert.rs`**：
   - 抽象目标二态（`PeX64` | `ElfAarch64`），保留全部 Windows PE 测试与逻辑不变；
   - 为 `ElfAarch64` 接入 `elf.rs` 审计与确定性比对、仓外 Boot/Compiler 实跑校验及 4 类篡改反控（删非 PASS 行伪造全绿、重复行、篡改 `oracle_sha256`、跨代冒用报告）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust、Cranelift ARM64、`ld.lld` 静态链接、`tests/aac-gen1`（`prepare-gen1`、`gen-next`、`aac-cert`）。保持产品默认 RACE，AACE 显式启用，`aace-dev` 只读，绝不改动 `PLAN-1483`～`1492` 相关优化代码。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch1) · [Design 59 §5/§7](../design/59-aac-native-bootstrap-and-compiler-subject.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) · [1143 认证基线](../specs/auto-ac/aac-certification.md)
- 源码现状核查：`tests/aac-gen1/src/bin/gen-next.rs:150` 明确写死 `Domains::windows` 并过滤掉全部 `sysplat_lnx*`；`tests/aac-gen1/src/certification.rs:11` 直接硬连 `crate::pe::*`。与此同时，Spark ARM64 的 `prepare-gen1`、`direct_ac.rs`、`elf_admission.rs` 与 `runtime-release` 已在 M4/M6 完整交付并稳定运行，具备直接迁通 `Gen1 → Gen2 → Gen3` 的全部底座。

## 5. 详细设计

1. **`tests/aac-gen1/src/elf.rs`**：实现 `verify_static_aarch64_elf`、`normalize_elf_for_determinism`、`first_diff_offset` 及单元测试（合法静态 ELF64 通过、篡改 `e_machine` 拒、注入 `PT_INTERP` 拒、修改 `.text` 1 字节检出精确偏移）。
2. **`tests/aac-gen1/src/bin/gen-next.rs`**：按 `cfg!(target_os = "linux")` 或显式 `--target linux-arm64` 走 Spark Linux ARM64 平台模块集与静态 ELF64 链接，生成 `gen2` 与 `gen3` 产物及 `generation.manifest`；复用内容寻址阶段缓存（`$P/gen-next-cache`）以缩短复跑时间，同时提供 `--no-cache` 供独立冷证。
3. **`tests/aac-gen1/src/certification.rs` & `bin/aac-cert.rs`**：接入 `ElfAarch64` 目标校验、`aac-cert emit-cs` Spark 模块清单与 `aac-cert evaluate` 独立父门验证，实测 4 类篡改负控。
4. **规范增量**：

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-certification.md` | Before: 仅定义 Windows x64 MSVC PE32+ 三代固定点与导入审计；After: 新增 §7 Spark Linux ARM64 静态 ELF64 三代自编译链、确定性规范化、零 `PT_INTERP` 导入审计与独立父门收据 | M7 Spark 原生三代自举基础设施正式落地 | AC-01, AC-02, AC-03 |

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1497"
mkdir -p "$P/tmp" "$P/gen1" "$P/gen2" "$P/gen3" "$P/reloc"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
# 1. 单元与负控测试（<= 10s）
cargo test --offline --locked -p ace-aac-gen1-conformance --lib elf::
cargo test --offline --locked -p ace-aac-gen1-conformance --lib certification::
# 2. 真实 Spark ARM64 Gen0 -> Gen1 -> Gen2 -> Gen3 自编译与固定点实证
# （经 prepare-gen1 + gen-next --target linux-arm64 + aac-cert evaluate --target linux-arm64）
```

- V-01 / AC-01：`elf::` 与 `certification::` 单测全绿（每例 `<= 10.000s`），覆盖非法 `e_machine`、`PT_INTERP` 拒绝、`.text` 单字节篡改检出与 4 类父门篡改反控。
- V-02 / AC-02：在 Spark ARM64 上真实跑通 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler + Boot），验证 `Gen2` 与 `Gen3` 的 `s.abc` SHA-256 逐字节相等且规范化后 ELF64 固定点一致。
- V-03 / AC-03：将 `Gen2`/`Gen3` 迁至仓外目录 `$P/reloc` 独立运行，Boot 返回预期退出码、Compiler 编译 `14/257/43/17` 产出字节一致 ABC 与正确 AV 值；`aac-cert evaluate` 校验完整三代并诚实按当前 CL 状态返回预期结果。
- V-04 / AC-04：固定组 `ace-aac-gen1` 与 `ace-aac-bridge` 零回归，独立复审实跑验证。

## 7. 验收标准

- AC-01 · work：新增 `elf.rs` 审计与确定性规范化单测 + `certification` 4 类负控全部通过，每例 `<= 10.000s`，原有 Windows PE 代码零破坏。
- AC-02 · work：Spark Linux ARM64 真实完成 `Gen0 → Gen1 → Gen2 → Gen3` 自编译，记录精确 `s.abc`/ELF 哈希、`Gen2 == Gen3` 固定点与各代耗时。
- AC-03 · work：仓外重定位运行 `Gen2`/`Gen3` 均得到独立预期结果，且 `aac-cert evaluate` 在篡改反控与诚实 fail-closed 上全部正确。
- AC-04 · review / merge：独立复审验证三代证据、固定点、单测与 `ace-aac-gen1` 固定组通过，沉淀 SD-01、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 审计 `gen-next.rs`、`certification.rs`、`direct_ac.rs`、`elf_admission.rs` 与 Spark 运行库链接路径，固化 Linux ARM64 平台模块过滤与链接输入。
- [x] T-02 work · 实现 `tests/aac-gen1/src/elf.rs`（ELF64 AArch64 校验、零 `PT_INTERP` 审计、有界确定性规范化）与完整正反例单测。
- [x] T-03 work · 扩展 `gen-next.rs`、`certification.rs` 与 `aac-cert.rs` 支持 Spark Linux ARM64 三代自编译、CS 清单发射与独立父门评估。
- [x] T-04 work · 在 Spark ARM64 上真实运行 `Gen0 → Gen1 → Gen2 → Gen3`（含仓外运行与 4 类篡改负控），验证固定点并提交专树 `plan-1497-dev`（`.wt/lang-1497`）。
- [x] T-05 review · 同树独立复审全部代码、单测、三代实跑日志与哈希、固定点与负控，提交 `docs/reviews/plan-1497.md`。
- [x] T-06 merge · 变基跑通冻结受影响固定组并集（`ace-aac-gen1`、`ace-aac-bridge`），合回 `master`，沉淀 SD-01，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1497 r1` · `outcome: pass` · `next: work`（与 `PLAN-1496` 写入面完全隔离，可立即并行启动）。
- `stage: final` · `PLAN-1497 r1` · `reviewed_commit: 5c18f4ee3e`（变基合入 `5b8d9a0d9d` / `3ba5357a85`）· `outcome: pass` · [复审记录](../reviews/plan-1497.md) · [交付报告](../reports/plan-1497.md)。

## 10. 待澄清事项

无阻断项；若 Spark `Gen2 → Gen3` 链接产生非代码元数据差异（如 `.note.gnu.build-id`），须先在 `elf.rs` 以明确节名与偏移记录并验证链接参数（如 `--build-id=none`），绝不忽略 `.text`/`.rodata`/`.data`/重定位差异。
