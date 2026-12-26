---
plan_id: PLAN-1503
status: archived
feature_name: "M7 B4 · AA2R 完整语言语义、M6 FFI/AGE 发射与 AACE 全闭包自译准备"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1499]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1503] M7 B4 · AA2R 完整语言语义、M6 FFI/AGE 发射与 AACE 全闭包自译准备

## 0. 变更摘要

在 `PLAN-1499`（纯 Auto `aa2r/` 3,162 行核心 Rust 转译器）的基础上，将 **AA2R** 扩展至支持 **完整语言语义、M6 `SVC-11`/`12` FFI（`extern "C"` / 名义 RAII `A2xHandle_*` 1× 析构 / 批量切片）、AGE 组件事件发射、hosted `platform.*`（文件/参数/标准输出/进程）运行库发射**，并实现 **纯 Auto `aa2r/` 自译自身全部源码（`aa2r/` 4+ 模块）与 `aav/` 核心模块为独立离线 Rust 工程并在无外网环境真编译实跑**，为 `M7-C2` 全闭包（`aac/`+`aav/`+`aa2r/`+`auto-parser-auto`）无 Auto 种子 Rust 恢复彻底铺平道路！

## 1. 目标

完成 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) 对 AA2R Batch 2 的全部核心判据：
1. 补齐完整语言代码生成：泛型单态化产物、借用/可变引用与切片视图、闭包、错误传播（`?` / `try-catch-finally`）、宽整数与浮点转换、字节缓冲与字符串 UTF-8 原语、模块全局、`platform.*` hosted I/O；
2. 补齐 M6 FFI 与 AGE 发射：`extern "C"` 静态库绑定与名义非 `Clone`/`Copy` RAII `A2xHandle_<Name>`（1× 析构，`live=0`）、AGE 多实例状态与事件派发代码生成；
3. **首次实现纯 Auto AA2R 自译演练**：用原生 Spark ARM64 `aa2r` 可执行体，把真实多模块 Auto 工程（涵盖 **`aa2r/` 自身核心模块与 `aav/` 模块**所用的全部语言/hosted 特性子集）转译为独立离线 Rust 工程，经 `CARGO_NET_OFFLINE=true cargo build --offline` 编译出原生可执行体并实跑验证，严禁回调手写 Rust `ace-a2x-rust` 或手改生成 `.rs` 源码！

## 2. 架构方案

1. **扩展纯 Auto `aa2r/` 模块树**：
   - `aa2r/core/hir_input.at`：扩展 `aa2r.checked-hir/1`（向后兼容 v1）支持浮点/字符/字节、闭包/高阶调用、引用/切片/可变借用、错误传播与 `try/catch/finally`、模块全局、显式 `extern "C"` FFI 声明与名义句柄类型、AGE 组件模型/消息/处理器及 `platform.*` hosted 操作；同步收口 PLAN-1499 复审观察项（`dfnt` 函数类型校验等）。
   - `aa2r/core/rust_emit.at` + 新增 `aa2r/core/ffi_age_emit.at`：确定性发射借用/切片、闭包、异常、模块全局、名义 RAII `A2xHandle_<Name>`（`Drop` 恰好 1 次）、`extern "C"` 静态链接桥（`build.rs` 显式链接参数）、AGE 组件 `struct` + `dispatch` 与 hosted `aa2r_rt.rs`（`std::fs`/`std::env`/`std::io`）。
   - `aa2r/core/project_emit.at`：支持多模块大型工程、可选 `build.rs`（FFI 显式静态库链接）与确定性文件清单摘要。
2. **Rust 侧仅做制备与离线编译对拍**：
   - 更新 `crates/a2x-rust/examples/prepare_m7_aa2r.rs` 编译完整 `aa2r/` 为静态 ELF64 AArch64（零 `PT_INTERP`/零 `PT_DYNAMIC`/零禁止 Rust 转译符号）；
   - 新增 `crates/a2x-rust/tests/m7_aa2r_full_diff.rs` 覆盖扩展语言、M6 FFI + RAII `6/6/0`、AGE 事件、hosted 文件/argv 读写、以及 **AA2R 自译自身核心模块（`aa2r` → Rust → `cargo build --offline` → 执行自译产出的 `aa2r-rs` 再转译同一输入验证逐字节一致！）**。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto（`aa2r/`）、Direct AC 静态链接、`rustc 1.100.1` / `cargo --offline`、M6 `SVC-11`/`12` 契约。保持默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [PLAN-1499 报告](../reports/plan-1499.md) · [PLAN-1499 复审](../reviews/plan-1499.md) · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch2) · [M6 C2 报告](../reports/plan-1494.md)

## 5. 详细设计

1. 收口 PLAN-1499 复审观察项（`dfnt` 类型校验、消除冗余分支、RAII 临时目录清理守卫）。
2. 扩展 `aa2r/core/hir_input.at`、`rust_emit.at`、`project_emit.at` 并新增 `aa2r/core/ffi_age_emit.at`，覆盖借用/切片、闭包、错误/异常、模块全局、hosted `platform.*`、M6 FFI + RAII `A2xHandle_*` 与 AGE 事件。
3. 在 `crates/a2x-rust/tests/m7_aa2r_full_diff.rs` 中实证：
   - 全新增语言特性 + hosted I/O 对拍；
   - 真实静态 C/Rust 归档 + 名义 RAII `A2xHandle_*`（`created==drops, live==0`）离线链接运行；
   - AGE Counter/Panel 多实例事件发射与状态验证；
   - **AA2R 自译闭环演练（`aa2r-native` 转译 `aa2r/` 全部源码 → 零外网 `cargo build --offline` 产 `aa2r-recovered` → `aa2r-recovered` 重新转译同一测试 HIR，校验产出 `.rs` 文件 SHA-256 与 `aa2r-native` 逐字节一致！）**。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/guides/m7-bootstrap-inventory.md` | Before: AA2R 仅交付核心转译器（4 文件），尚未自译；After: 纯 Auto `aa2r/` 覆盖完整语言/FFI/AGE/hosted 并首次通过自身源码离线 Rust 自译与逐字节自证闭环 | 为 M7-C2 全 AACE 无 Auto 种子恢复奠定实证底座 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：静态 ELF64 AArch64 `aa2r` 零 `PT_INTERP`/零 `PT_DYNAMIC`/零禁用 Rust 转译符号；`aace-module-dependencies.py --check` `0 forbidden`。
- V-02 / AC-02：扩展语言（浮点/借用切片/闭包/异常/全局/hosted I/O）、M6 FFI + RAII `1× Drop` 与 AGE 事件对拍全绿。
- V-03 / AC-03：**AA2R 自译自身** 产出独立离线 Rust 工程并经 `CARGO_NET_OFFLINE=true cargo build --offline` 编译出 `aa2r-recovered`，`aa2r-recovered` 与 `aa2r-native` 对同输入发射逐字节一致（零手改生成源码）。
- V-04 / AC-04：原 `m7_aa2r_core_diff`（14/14）零回归，受影响固定组 `ace-spark-a2r` PASS，日测每项 `<= 10.000s`。

## 7. 验收标准

- AC-01 · work：纯 Auto `aa2r/` 完整发射内核静态 ELF64 字节可复现、零 `ace-a2x-rust` 回调符号。
- AC-02 · work：扩展语言 + M6 FFI RAII + AGE 事件 + hosted I/O 离线编译运行对拍全绿。
- AC-03 · work：AA2R 自身源码经离线 Rust 自译恢复并在同输入上产出逐字节一致的 Rust 源码（零手改）。
- AC-04 · review / merge：独立复审验证重建、符号审计、自译逐字节固定点与固定组通过，合入 `master`、沉淀 SD-01 并归档清理。

## 8. 执行步骤

- [x] T-01 work · 收口 PLAN-1499 复审观察项，冻结扩展 HIR 节点（闭包/借用/异常/全局/hosted/FFI/AGE）与自译所需 `aa2r/` 全闭包特征。
- [x] T-02 work · 扩展 `aa2r/core/{hir_input,rust_emit,project_emit}.at` 并新增 `aa2r/core/ffi_age_emit.at`。
- [x] T-03 work · 扩展 `prepare_m7_aa2r.rs` 并新增 `crates/a2x-rust/tests/m7_aa2r_full_diff.rs`，跑通全特性对拍、FFI RAII、AGE 与 **AA2R 自身离线 Rust 自译逐字节固定点**。
- [x] T-04 work · 跑通 `m7_aa2r_core_diff` + `m7_aa2r_full_diff`（每例 `<= 10s`）、`aace-module-dependencies.py --check` 与 `rustfmt --check`，提交专树 `plan-1503-dev`（`.wt/lang-1503`）。
- [x] T-05 review · 同树独立复审纯 Auto 实现、ELF64 符号审计、全对拍与 AA2R 自译固定点，提交 `docs/reviews/plan-1503.md`。
- [x] T-06 merge · 变基跑通冻结固定组（`ace-spark-a2r`），合回 `master`，沉淀 SD-01，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1503 r1` · `outcome: pass` · `next: work`（`PLAN-1499` 已归档，立即并行启动）。
- `stage: final` · `PLAN-1503 r1` · `outcome: pass` · `reviewed_commit: 2a01a4b417`（变基 `6ac109b3c0` / 复审 `db2823ab25` 变基 `e2b797c5fc`）：独立重建静态 ELF64 `aa2r`（`3,261,312 B`，0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号）与 `aa2r-recovered` 均逐字节一致，16 文件自译 gen1==gen2 逐字节一致，`m7_aa2r_core_diff` 14/14 + `m7_aa2r_full_diff` 10/10 + `ace-spark-a2r` 全绿；已合入 `master`、沉淀 SD-01、发布报告并归档清理。

## 10. 待澄清事项

无阻断项；自译完整 `aac/` + `aav/` + `aa2r/` + `auto-parser-auto` 四合一闭包与无 Auto 种子全恢复归 `M7-C2`。
