---
plan_id: PLAN-1410
status: drafting
feature_name: Web 后端有类型的列表与标量生成
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md]
new_spec_components: []
touched_goals: []
current_step: 0
total_steps: 5
---
# PLAN-1410 · Web 后端有类型的列表与标量生成

## 0. 变更摘要

受 TERM-029、UI-280 原样工程编译失败触发。只修语言仓 Rust 生成，独立取号，不代产品或 S5b 签收。

## 1. 目标

使已支持的 List 读写、标量转换及相关参数在后端模块正确生成可运行 Rust，保留非 List 接收者和既有 ABI。

## 2. 架构方案

在现有 ACE 后端模块生成器用类型和调用签名选分支。区分全局锁和局部、值与引用。调用方继续持有包及 UI 责任。

## 3. 技术栈

Rust、ACE AST、ace-a2x-rust、cargo t、aarch64 Linux。

## 4. 需求分析与背景调查

依据 docs/specs/overview.md、多目标条目与 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，核 PLAN-1320 后 crates/a2x-rust/src/web_lib.rs 的 emit_web_module 及 crates/auto-generation-core/src/shared_generation.rs 的 transpile_db_to_rs。基线 4c065e47e，取号前在途 1400～02、1408～09 无重叠。真实 C05 经 UI-280 侧车修复后 447 个编译错误，含 i64 直接 Vec.get、返回 Option、缺 set/str。UI 负责独立的模块接线、终端事件与窗口。

## 5. 详细设计

限定 web_lib.rs 及受影响的同层用例。按已知类型选择生成表达式，避免全局 Mutex 重入、移动后复用和重复求值。沿现有 Index 与标准操作语义，不改变 AV 或 CLI，不按产品名特判。用原样产品发射复核，拒绝手改产物。

### 规范增量

SD-01 修改 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，补明 Web 后端的 List 读写、所有权和受支持标量边界，AC-01、02。不变更里程碑。

## 6. 测试设计

V-01 专树下新建最小正反例，cargo test --locked -p ace-a2x-rust --lib 指定过滤，核实际生成、类型和同锁参数。V-02 由 UI-280 在自有专树解析同一冻结源码，原样发射并编译 AutoTerm，核实际执行和独立消费者缺口。V-03 冻结门 cargo t ace-a2x，涵盖 a2x-rust 与 worker 集成，原配置 performance 排除。无 AST、AV、共享编译器或其他仓测试所有权变化。大编译前查全机占用，记录时间、发现、通过、排除与清理。

## 7. 验收标准

AC-01 work · V-01 列表值读写、标量转换与参数正确，原非列表路径保留。AC-02 work · V-02 语言侧错误消除，以实际产物复核。AC-03 review · 独立复审冻结差异、锁和可执行反例。AC-04 merge · V-03 固定组通过，规范沉淀、归档和守卫清理，单独核批量到期。

## 8. 执行步骤

- [ ] T-01 work · 建独立专树和材料，查调用与复现，V-01。
- [ ] T-02 work · 接 T-01 补生成和正反例，V-01，AC-01。
- [ ] T-03 work · 接 T-02 原样消费 V-02，AC-02。
- [ ] T-04 review · 接 T-03 核冻结差异与 SD-01，AC-03。
- [ ] T-05 merge · 接复审 V-03 固定组与本地收尾，AC-04。

## 9. 复审记录

stage: new · r1 · outcome: pass · 用户针对 C05 生成失败已明确授权按语言仓规独立处理、定向验证及本地合入，已呈示具体范围，无推送或发布。

## 10. 待澄清事项

无。非语言消费问题交还各自责任仓。
