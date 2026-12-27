---
plan_id: PLAN-1505
status: archived
feature_name: "M7 C2 · AA2R 全闭包自译与无 Auto 种子离线 Rust 源码恢复"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1500, PLAN-1502, PLAN-1503]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1505] M7 C2 · AA2R 全闭包自译与无 Auto 种子离线 Rust 源码恢复

## 0. 变更摘要

承接 `PLAN-1500`（纯 Auto 10 模块 `auto-parser-auto` 与生成式五模块前端）、`PLAN-1502`（纯 Auto 7 模块 `aav/` 7,662 行）与 `PLAN-1503`（纯 Auto 5 模块 `aa2r/` 6,090 行及首次 16 文件离线自译固定点），在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成 **M7 第二条独立自举与恢复证明（无 Auto 种子离线 Rust 源码恢复）**：
1. 收口 `PLAN-1503` 独立复审 §7 的全部 3 条容量与工程观察项（`hir_input.at` 放宽大函数体表达式索引包络并补齐 `op_ffi_call` 上界拒绝、`ffi_age_emit.at` 按需补齐 `std::process::Command` 桥接、清理 `m7_aa2r_full_diff.rs` 未使用变量），使纯 Auto `aa2r/` 具备无损承载 **全 AACE 四合一闭包（`aa2r/` + `aav/` + `auto-parser-auto` + 共享生成式前端/`aac/` 编译器核）** 的容量与健壮性；
2. 用原生 Spark ARM64 静态 ELF64 `aa2r`（0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用 Rust 转译符号），将 **AACE 全四组件闭包** 转译为一份独立、零外部依赖（`Cargo.toml` `[dependencies]` 为空）、**零手改生成 `.rs` 源码** 的离线 Rust 快照工作区（`aa2r-recovery-snapshot/`）；
3. 在**仓外隔离重定位目录**（**零 Auto 二进制、零手写 RACE 源码、零外网 `CARGO_NET_OFFLINE=true`**）仅用 `cargo build --offline --locked --release` 重建出恢复后的 AACE 工具集（`aa2r-recovered`、`aav-recovered`、`auto-parser-auto-recovered`、`aac-recovered`），并完成四向闭环实证：
   - **`auto-parser-auto-recovered`** 直读 `grammars/auto-source.at` + Overlays 重生成五模块前端，与锁件 **逐字节一致**；
   - **`aa2r-recovered`** 重自译全闭包 HIR，所有生成 `.rs` 文件与原生 `aa2r` 产出 **逐字节一致**（`gen1 == gen2` 固定点）；
   - **`aav-recovered`** 实跑受检 ABC + AGE 多实例 + AAC CTE 样本，与原生 `aav` **100% 行为等价**；
   - **`aac-recovered`** 实跑核心编译/语义/HIR/MIR 样本（含生成式前端 `frontend_id() == "generated-auto-av"`），与原生 `aac` **100% 行为等价**！

## 1. 目标

完成 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) `M7-C2` 全部判据：
1. 升级纯 Auto `aa2r/` 以无损承载大型多组件 AACE 闭包（收口 `PLAN-1503` 复审 §7 3 条观察项，保持 `m7_aa2r_core_diff` 14/14 与 `m7_aa2r_full_diff` 10/10 零回归）；
2. 用静态 ELF64 `aa2r` 产出零外部依赖、零手写 RACE、零手改 `.rs` 的 **四组件离线 Rust 恢复快照工程**，在零 Auto 二进制、零外网隔离目录经 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release` 一次编译成功；
3. 用恢复出的四件套独立复验「重生成五模块前端逐字节一致 + AA2R 重自译全闭包逐字节一致 + AAV 字节码/AGE/CTE 行为一致 + AAC 编译器语义/HIR/MIR 行为一致」并产出 `aa2r-recovery-snapshot.manifest.json`（供 `M7-C3` 更新 `m7.host-manifest/1` 的 `aa2r_recovery_snapshot.state = "verified"`）；
4. 全部新增日测遵守零隐式构建纪律（独立制备 + 清单校验 + 缺失/过期 fail-closed，每项 `--exact <= 10.000s`）。

## 2. 架构方案

1. **纯 Auto `aa2r/` 大闭包容量升级（`aa2r/core/{hir_input,ffi_age_emit,rust_emit,project_emit}.at`）**：
   - 解除 `expr_a12` (`32768`) 与 `expr_a3s` (`4096`) 的位域上限限制（改用独立列或显式大界校验），支持超大型多模块闭包（如 `aac/`、`aav/`、`auto-parser-auto`）并确保越界时 fail-closed；
   - 补齐 `op_ffi_call` 的 `a1 < ffi_fn_count` 越界拒绝校验；
   - 在 `aa2r/core/ffi_age_emit.at` 为 `pf_process_spawn_*` 补齐确定性 `std::process::Command` 宿主桥接（保持零外部 crate 依赖）。
2. **全 AACE 四组件离线快照制备与恢复验证（`crates/a2x-rust/examples/prepare_m7_aa2r_closure.rs`）**：
   - 先制备原生静态 ELF64 `aa2r`（审计 0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用 Rust 转译符号）；
   - 将 AACE 四大纯 Auto 主体闭包序列化为受检 HIR 输入（`aa2r-self.hir`、`aav-closure.hir`、`autoparser-closure.hir`、`aac-closure.hir`），全部交由原生静态 ELF64 `aa2r` 发射为独立离线 Rust Cargo workspace（`snapshot-workspace/`，内含 4 个零外部依赖 crate 成员 + 确定性生成的 `Cargo.lock` + `aa2r-recovery-snapshot.manifest.json`，严禁手改任何生成 `.rs`！）；
   - 将 `snapshot-workspace/` 复制到完全隔离的重定位目录（环境变量清除一切 Auto 路径，且 `CARGO_NET_OFFLINE=true`），执行 `cargo build --offline --locked --release`，产出 4 个恢复二进制；
   - 运行四向自证：
     1. `auto-parser-auto-recovered` 重读 `grammars/auto-source.at` 发射 5 模块并与锁件逐字节比对；
     2. `aa2r-recovered` 重新转译全部 4 份 HIR，逐文件校验 gen1 == gen2 SHA-256 100% 逐字节一致；
     3. `aav-recovered` 实跑 ABC + AGE + CTE 矩阵；
     4. `aac-recovered` 实跑生成式前端 + 核心编译管线样本。
3. **快速零隐式构建日测（`crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`）**：
   - 消费 `$M7_AA2R_CLOSURE_DIR`（或 `$AUTO_PLAN_ARTIFACTS/m7-c2-closure`），缺失或摘要过期立即 fail-closed（零 `rustc`/`cargo` 调用），逐项 `<= 10.000s`：
     - `v01_aa2r_static_elf64_and_large_closure_bounds_negatives`
     - `v02_zero_seed_offline_workspace_has_no_race_and_zero_external_deps`
     - `v03_recovered_autoparser_regenerates_5_modules_byte_exact`
     - `v04_recovered_aa2r_retranspiles_all_4_closures_byte_exact_gen2`
     - `v05_recovered_aav_and_aac_execute_with_full_behavior_parity`

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto（`aa2r/`、`aav/`、`aac/`、`auto-parser-auto`）、Direct AC 静态链接、`rustc 1.100.1` / `cargo --offline --locked`。严格不触碰 `tests/aac-gen1/`（归并行 `PLAN-1504`），保持默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch3) · [PLAN-1503 报告](../reports/plan-1503.md) · [PLAN-1503 复审 §7](../reviews/plan-1503.md) · [M7 基线台账](../guides/m7-bootstrap-inventory.md) · [M6 C2 报告](../reports/plan-1494.md)

## 5. 详细设计

1. 升级 `aa2r/core/{hir_input,ffi_age_emit,rust_emit,project_emit}.at` 并清理 `m7_aa2r_full_diff.rs` 未使用变量；确保 `m7_aa2r_core_diff`（14/14）与 `m7_aa2r_full_diff`（10/10）全绿。
2. 新增 `crates/a2x-rust/examples/prepare_m7_aa2r_closure.rs` 完成原生 `aa2r` 构建、四组件闭包转译、仓外零 Auto 种子 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release` 恢复编译、四向实跑自证与 `aa2r-recovery-snapshot.manifest.json` 落盘。
3. 新增 `crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`（5 项 `--exact <= 10.000s`，零隐式构建，空制备目录 fail-closed）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/guides/m7-bootstrap-inventory.md` | Before: `aa2r_recovery_snapshot.state = "not_yet_generated"`（`owner = "M7-C2"`），仅验证 AA2R 自身 16 文件自译；After: 纯 Auto `aa2r/` 已完成 AACE 四组件全闭包离线 Rust 快照生成，并在零 Auto 二进制/零手写 RACE/零外网目录经 `cargo build --offline --locked --release` 成功恢复与四向逐字节/行为自证（`state = "verified"`） | 完成 M7 两条独立自举证明的第二条（无 Auto 种子 Rust 源码恢复） | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：静态 ELF64 `aa2r` 0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用 Rust 转译符号；`aace-module-dependencies.py --check` `0 forbidden`；大闭包索引与 `op_ffi_call` 越界负控 fail-closed。
- V-02 / AC-02：离线 Rust 快照工作区含 0 外部 crate 依赖、0 手写 RACE 代码、0 手改 `.rs` 文件，在仓外零 Auto 二进制目录以 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release` 编译通过。
- V-03 / AC-03：恢复出的 4 个原生二进制完整通过四向自证（五模块前端重生成逐字节一致、全闭包 AA2R 二代重自译逐字节一致、AAV ABC/AGE/CTE 行为等价、AAC 编译管线行为等价）。
- V-04 / AC-04：原 `m7_aa2r_core_diff`（14/14）与 `m7_aa2r_full_diff`（10/10）零回归；新增 5 项 `--exact` 单测均 `<= 10.000s`、零可达隐式构建；受影响固定组 `ace-spark-a2r` 全绿。

## 7. 验收标准

- AC-01 · work：纯 Auto `aa2r/` 完成容量升级与 3 项 1503 观察项收口，静态 ELF64 字节可复现且零禁用符号。
- AC-02 · work：产出零外部依赖、零 RACE、零手改 `.rs` 的 AACE 四组件离线 Rust 快照，在仓外零 Auto 种子目录离线编译成功。
- AC-03 · work：恢复出的四组件二进制通过前端重生成逐字节一致、AA2R 二代重自译逐字节一致与 AAV/AAC 行为等价验证。
- AC-04 · review / merge：独立复审验证静态 ELF64 符号、离线无种子重建、四向自证与固定组通过，合入 `master`、沉淀 SD-01、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 收口 `PLAN-1503` §7 3 条观察项，升级 `aa2r/core/` 支持大型多组件闭包发射与 `std::process::Command` 宿主桥接。
- [x] T-02 work · 新增显式制备工具 `crates/a2x-rust/examples/prepare_m7_aa2r_closure.rs`，实跑全 AACE 四组件转译、仓外零 Auto 种子 `cargo build --offline --locked --release` 恢复与四向自证。
- [x] T-03 work · 新增快速零隐式构建测试 `crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`（5 项 `--exact <= 10.000s`，空制备目录 fail-closed）。
- [x] T-04 work · 跑通 `m7_aa2r_core_diff`（14/14）、`m7_aa2r_full_diff`（10/10）、`m7_aa2r_full_closure_recovery`（5/5）、`ace-spark-a2r`、`aace-module-dependencies.py --check` 与 `rustfmt --check`，提交专树 `plan-1505-dev`（`.wt/lang-1505`）。
- [x] T-05 review · 同树独立复审纯 Auto 源码、离线快照零外依/零 RACE 审计、独立无种子重建与四向自证，提交 `docs/reviews/plan-1505.md`。
- [x] T-06 merge · 变基跑通冻结固定组（`ace-spark-a2r`），合回 `master`，沉淀 `SD-01`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1505 r1` · `outcome: pass` · `next: work`（Batch 2 4/4 已归档，立即与 `PLAN-1504` 并行启动）。
- `stage: final` · `round: 1` · `PLAN-1505 r1` · `outcome: pass` · `reviewed_commit: 80bc122270`（复审 `a5f1b4ea85`）：独立审定静态 ELF64 `aa2r`（`3,391,640 B`，0 禁用符号）与四组件 120 文件零外依/零 RACE 快照，在最小 `PATH` 零 Auto 二进制离线目录 `cargo build --offline --locked --release`（`53.72s`）100% 复现 4 二进制并完成四向逐字节/行为自证，全部 29 项日测与 `ace-spark-a2r` 全绿；已合入 `master`、沉淀 `SD-01`、发布报告并归档清理。

## 10. 待澄清事项

无阻断项；最终双清单发布、无手写语法机干净重建、Debug vs Release 性能对照与 `v0.6-M7` 打标归 `PLAN-1506`（`M7-C3`）。
