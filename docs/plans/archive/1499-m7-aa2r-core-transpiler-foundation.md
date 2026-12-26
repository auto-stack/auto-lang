---
plan_id: PLAN-1499
status: archived
feature_name: "M7 A4 · AA2R 奠基：纯 Auto 受检 HIR 消费、核心 Rust 发射器与离线工程生成"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1496]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1499] M7 A4 · AA2R 奠基：纯 Auto 受检 HIR 消费、核心 Rust 发射器与离线工程生成

## 0. 变更摘要

在新建目录 `aa2r/` 中以纯 Auto 源码建立新版 **AA2R（Auto-implemented A2R）** 核心 Rust 转译器：直接消费 `aac/hir/` 与 `aac/semantics/` 产出的受检 HIR/语义事实，生成可离线编译的独立 Rust 源码与 `Cargo.toml` 工程（覆盖标量、算术溢出语义、函数/递归、控制流、记录、枚举、`Option`/`Result`、模块与基础字符串/列表），在隔离目录中经真实 `rustc --offline` / `cargo build --offline` 编译运行，并与 Rust `ace-a2x-rust` 同源对拍，严禁回调手写 Rust 发射器。

## 1. 目标

按 [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) 与 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) 为无 Auto 种子 Rust 源码恢复（`M7-C2`）打下核心底座：
1. 建立纯 Auto `aa2r/` 模块树（可被 Gen0 与 Spark Gen1 编译为 Spark ARM64 原生可执行体）；
2. 实现受检 HIR 到规范 Rust 源码的确定性发射（同输入两次发射逐字节一致，零手改生成源码）；
3. 实现最小离线 Rust 工程发射器（`Cargo.toml` + `src/main.rs` + 模块文件 + 显式本地运行库依赖），实证 `rustc`/`cargo --offline` 构建运行产出与独立 oracle 及 Rust `ace-a2x-rust` 100% 一致，非法/未受检 HIR 输入在发射前 fail-closed 拒绝。

## 2. 架构方案

1. **目录与分层（`aa2r/`，纯 Auto 源码）**：
   - `aa2r/core/hir_input.at`：消费并校验来自 `aac/hir/` 的受检 HIR 产物（拒绝未受检或版本错配输入）；
   - `aa2r/core/rust_emit.at`：确定性 Rust 代码发射器（类型映射、保留字安全转义、函数/调用、控制流、记录/枚举/模式匹配、溢出检查算术、`Option`/`Result`、基础字符串/列表）；
   - `aa2r/core/project_emit.at`：独立离线 Rust 工程目录与 `Cargo.toml` 生成器（零 crates.io 外网依赖、路径显式化）；
   - `aa2r/driver/aa2r_main.at`：独立 CLI 入口（与 `aac/` 共享前端/语义衔接，零回调 `crates/a2x-rust`）。
2. **端到端验证**：对核心语料由原生编译的 `aa2r` 生成离线 Rust 工程至 `$P`，执行真实离线编译与实跑，逐例比对输出值、退出码、陷阱行为及确定性 SHA-256。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Auto 语言（`aa2r/*.at`）、`aac/hir/` 受检 HIR 产物、`rustc 1.100.1` / `cargo --offline`、`ace-a2x-rust` 参考实现。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) · [M6 C2 离线自举预演报告](../reports/plan-1494.md)
- M6 `PLAN-1494` 已验证换目录离线 Rust 工程无网重建与三类破坏负控的完整脚手架；M7 `PLAN-1499` 用纯 Auto `aa2r/` 真正替代手写 Rust `ace-a2x-rust` 发射器（第一阶段覆盖核心语言与多模块离线工程，完整资源/FFI/AGE 与自译 AACE 全闭包由 `M7-B4` 与 `M7-C2` 承接）。

## 5. 详细设计

1. 冻结 `aa2r/core/hir_input.at` 对 `aac/hir/` 的只读消费边界，验证未受检/损坏/错版本 HIR 在写出任何 `.rs` 文件前即 fail-closed 拒绝（零半成品输出）。
2. 实现 `aa2r/core/{rust_emit,project_emit}.at` 与 `aa2r/driver/aa2r_main.at`，确保同输入双次发射逐字节一致、标识符冲突安全转义、溢出检查与 Auto 语义对齐。
3. 建立独立验证与对拍测试（20+ 核心正反例 + 离线换目录真编译运行 + 双次发射确定性校验 + 坏 HIR 零输出负控），日测 `<= 10.000s`。

### 规范增量

本案建立 AA2R 首版基础内核（完整所有权/FFI/AGE/自译归 `M7-B4` 与 `M7-C2`），暂无对外稳定 Spec 契约变更。

## 6. 测试设计

- V-01 / AC-01：纯 Auto `aa2r/` 源码无任何对 `crates/a2x-rust` 的回调，可原生编译为 Spark ARM64 静态 ELF64。
- V-02 / AC-02：核心正例（标量/递归/记录/枚举/模式匹配/`Option`/`Result`/多模块/基础字符串与列表）生成离线 Rust 工程并真实编译运行，结果与独立 oracle 及 Rust `ace-a2x-rust` 100% 一致。
- V-03 / AC-03：同输入双次发射 SHA-256 逐字节一致；损坏/未受检 HIR 负控 fail-closed 且产出目录零半成品文件。
- V-04 / AC-04：`aace-module-dependencies.py --check`（含 `aa2r/` 守卫）PASS，独立复审复跑全绿。

## 7. 验收标准

- AC-01 · work：`aa2r/` 纯 Auto 模块树可独立编译为 Spark ARM64 原生可执行体，零回调手写 Rust 发射器。
- AC-02 · work：生成的离线 Rust 工程在零外网条件下经真实 `rustc`/`cargo` 编译运行，核心语料对拍 100% 一致。
- AC-03 · work：确定性双发射一致且坏 HIR 负控零半成品，日测 `<= 10.000s`。
- AC-04 · review / merge：独立复审验证代码、离线编译实跑、负控与依赖门禁通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 审计 `aac/hir/` 产物格式与 `crates/a2x-rust` 核心语义对齐点（溢出、保留字、记录/枚举布局），冻结 `aa2r/` 接口。
- [x] T-02 work · 实现 `aa2r/core/hir_input.at`、`aa2r/core/rust_emit.at`、`aa2r/core/project_emit.at` 与 `aa2r/driver/aa2r_main.at`。
- [x] T-03 work · 接入 Spark ARM64 原生编译与换目录离线 `rustc`/`cargo` 编译运行对拍测试（含确定性与坏 HIR 负控）。
- [x] T-04 work · 跑通全部单测（`<= 10s`）与 `aace-module-dependencies.py --check`，提交专树 `plan-1499-dev`（`.wt/lang-1499`）。
- [x] T-05 review · 同树独立复审纯 Auto 实现、零回调 `ace-a2x-rust`、离线编译运行结果与负控，提交 `docs/reviews/plan-1499.md`。
- [x] T-06 merge · 变基跑通受影响固定组并集，合回 `master`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1499 r1` · `outcome: pass` · `next: work`（待 `PLAN-1496` 冻结模块守卫后启动）。
- `stage: final` · `PLAN-1499 r1` · `reviewed_commit: 55d1fae46f`（变基合入 `2bf8229e86` / `69767a8927`）· `outcome: pass` · [复审记录](../reviews/plan-1499.md) · [交付报告](../reports/plan-1499.md)。

## 10. 待澄清事项

无阻断项；复杂借用/生命周期、M6 FFI（`SVC-11`/`12`）、AGE 与自译全 AACE 闭包由 `M7-B4` 与 `M7-C2` 承接。
