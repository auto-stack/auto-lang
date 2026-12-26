---
plan_id: PLAN-1498
status: archived
feature_name: "M7 A3 · AAV 奠基：纯 Auto ABC 装载器、核心字节码执行器与 Rust AV 差分框架"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1496]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-av]
current_step: 6
total_steps: 6
---

# [PLAN-1498] M7 A3 · AAV 奠基：纯 Auto ABC 装载器、核心字节码执行器与 Rust AV 差分框架

## 0. 变更摘要

在新建目录 `aav/` 中以纯 Auto 源码建立新版 **AAV（Auto-implemented AV）** 核心字节码执行器（ABC 二进制解码与头校验、帧/值栈、整数/浮点/布尔算术与溢出陷阱、控制流/函数调用/局部变量、基础 owned 堆与字符串/数组/记录），配套独立差分验证驱动，将 AAV（经 Gen1 原生编译为 Spark ARM64 ELF 实跑）与 Rust `ace-av` 在同源受检 ABC 上逐例对拍，严格禁止 Rust 侧承接整段字节码解释。

## 1. 目标

按 [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) 与 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) 确立 AAV 与 AAC/AA2R 同等优先的工程实体，完成第一阶段可用闭环：
1. 建立纯 Auto `aav/` 模块树（可被 Gen0 与 Spark Gen1 正常编译为原生可执行体）；
2. 实现现行冻结 `ABC` 线格式（`crates/av-core/src/abc.rs`）核心子集的装载、结构校验与解码（坏魔数/错版本/截断/越界跳转在执行前 fail-closed 拒绝）；
3. 实现核心指令执行循环与确定性资源/燃料（fuel）预算限制，在核心标量、控制流、递归、记录、基础字符串/列表与溢出/除零陷阱样本上与 Rust `ace-av` 100% 一致。

## 2. 架构方案

1. **目录与分层（`aav/`，纯 Auto 源码）**：
   - `aav/core/abc_decode.at`：对齐 `crates/av-core/src/abc.rs` 线格式解码器（头、常量池、函数表、指令流与边界检查）；
   - `aav/core/value.at`：AAV 运行期值表示、帧栈与受限对象堆（复用 `aac/support/paged.at` 或等价确定性索引存储）；
   - `aav/core/exec.at`：纯 Auto 字节码分派循环（算术、比较、分支、函数调用/返回、局部槽位、记录/列表基础操作、fuel 计数与精确陷阱码）；
   - `aav/driver/aav_main.at`：独立 CLI 入口（读取 ABC 文件路径与入口函数名，输出确定性结果/诊断与资源终态，零 Rust 解释器回落）。
2. **Rust 侧仅做测试差分驱动与显式宿主原语**：在独立测试入口中，同一 Auto 源码先产出受检 ABC，再分别交由 Rust `ace-av` 与原生编译后的 `aav` 可执行体运行，逐例比对返回值、陷阱码与资源清零。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Auto 语言（`aav/*.at`）、现行 `ABC` 线格式（`crates/av-core/src/abc.rs`）、Spark `prepare-gen1` / Direct AC 原生编译与 `ace-av` 参考实现。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) · [M6 统一服务签收清单](../guides/m6-service-signoff-checklist.md)（`SVC-07`/`09`/`10`）
- 历史 `docs/specs/aavm` 仅作差分方法参考，新版 AAV 必须直接消费当前冻结的 `av-core::abc` 格式与语义，不复用已退役的旧 VM 字节码。

## 5. 详细设计

1. 对齐 `crates/av-core/src/abc.rs` 冻结的魔数、版本、段布局与基础操作码，写出单源解码表与负控用例（坏魔数、错版本、越界函数索引、截断字节流、非法操作码）。
2. 实现 `aav/core/{abc_decode,value,exec}.at` 与 `aav/driver/aav_main.at`，保证整棵 `aav/` 可由 `ace-native`（Direct AC）与 `prepare-gen1` 编译为静态 ELF64 AArch64。
3. 编写差分验证套件（覆盖 20+ 核心正反例：算术、位运算、溢出/除零陷阱、条件/循环、递归、多函数调用、记录字段读写、基础字符串与数组、fuel 超限拒绝及 4 类坏 ABC 负控），所有单测 `<= 10.000s`。

### 规范增量

本案建立 AAV 首版基础内核（完整语言/FFI/AGE/CTE 接管归 `M7-B3`），暂无对外稳定 Spec 契约变更。

## 6. 测试设计

- V-01 / AC-01：纯 Auto `aav/` 源码无任何 Rust 解释器回调，经 Direct AC 编译为静态 ELF64 AArch64（零 `PT_INTERP`）。
- V-02 / AC-02：核心正例（标量/递归/控制流/记录/基础文本与集合）上 `aav` 原生可执行体与 Rust `ace-av` 输出逐值一致。
- V-03 / AC-03：负控（坏魔数/错版本/截断/越界跳转/溢出/除零/fuel 超限）全部 fail-closed 具名拒绝且退出前资源归零。
- V-04 / AC-04：`aace-module-dependencies.py --check`（含 `aav/` 守卫）PASS，独立复审复跑全绿。

## 7. 验收标准

- AC-01 · work：`aav/` 纯 Auto 模块树可独立编译为 Spark ARM64 原生可执行体，零 Rust 解释器代跑。
- AC-02 · work：核心指令子集与 Rust `ace-av` 差分 100% 一致，含精确溢出/除零/fuel 陷阱。
- AC-03 · work：坏 ABC 负控全部执行前拒绝且终态清零，全部日测 `<= 10.000s`。
- AC-04 · review / merge：独立复审验证代码、差分与依赖门禁通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 审计 `crates/av-core/src/abc.rs` 现行 ABC 线格式与基础操作码，冻结 `aav/` 模块边界与差分样本集。
- [x] T-02 work · 实现 `aav/core/abc_decode.at`、`aav/core/value.at`、`aav/core/exec.at` 与 `aav/driver/aav_main.at`。
- [x] T-03 work · 接入 Spark ARM64 编译制备与 Rust `ace-av` 差分测试套件（正例 + 坏 ABC + 陷阱/fuel 负控）。
- [x] T-04 work · 跑通全部单测（`<= 10s`）与 `aace-module-dependencies.py --check`，提交专树 `plan-1498-dev`（`.wt/lang-1498`）。
- [x] T-05 review · 同树独立复审纯 Auto 实现、零 Rust 解释代跑、差分结果与负控，提交 `docs/reviews/plan-1498.md`。
- [x] T-06 merge · 变基跑通受影响固定组并集，合回 `master`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1498 r1` · `outcome: pass` · `next: work`（待 `PLAN-1496` 冻结模块守卫后启动）。
- `stage: final` · `PLAN-1498 r1` · `reviewed_commit: f342b9a8b6`（复审提交 `0ff237cc31`）· `outcome: pass` · [复审记录](../reviews/plan-1498.md) · [交付报告](../reports/plan-1498.md)。

## 10. 待澄清事项

无阻断项；闭包、异常、任务、AGE `M4CE/1` 与替代 Rust AV 承担 AAC CTE 留 `M7-B3` 承接。
