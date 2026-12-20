---
plan_id: PLAN-1404
status: executing
feature_name: Windows AAC 语法资料、声明分派与准入回归
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-abi]
current_step: 0
total_steps: 6
---

# PLAN-1404 · Windows AAC 语法资料、声明分派与准入回归

## 0. 变更摘要

用户明确要求修复 [D-1400-04～07](KNOWN-DEBT-AND-RISKS.md)，原 23 项复验通过后继续 [W2](1400-m35-windows-native-abi-acceptance.md)。允许低并发并行，超时等空闲后复验。

## 1. 目标

恢复 1046 八种 profile、Gen1 启动、条件目录和已交付的语义准入回归。保留生产语义、既有输入和原负控。

## 2. 架构方案

沿用 017/018 的实际语法与 overlay 选择，生成器和消费者采用同版输入。组合 profile 对共享前缀先识别更具体的声明。复验时分清类型事实、受检 HIR、Bridge 授权和运行结果。

## 3. 技术栈

Windows x64 MSVC、原生 PowerShell、Rust、AAC、固定组与 nextest。材料 D:/autostack/plan-artifacts/plan-1404/auto-lang/r01；实施树 D:/autostack/.wt/lang-1404/auto-lang、plan-1404-dev，真实 auto-down 同组。

## 4. 需求分析与背景调查

依据[仓库总览](../specs/overview.md)、[AAC 语义](../specs/auto-ac/aac-complete-semantics.md)、[服务合同](../specs/auto-ac/aac-service-boundary.md)、[路线](../design/strategy/v06-m35-delivery-roadmap.md#w2) 和 1400 r03。基面 a7798215a1。首红包括 16 项 Syntax、1 项 Boot、4 项外部声明和 2 项文本。曾经的 Host 与 Gen1 计时重放已有记录，仍须覆盖。1402 及 1403 已落地。

## 5. 详细设计

- 核 crates/core/src/source/cst/frontdoor.rs、grammars/auto-source.at，沿用 file-mode 等现行组合规则。在 public-body 避免 spec-item 的错误恢复遮挡 fn-require-p，保持既有 profile 边界与命名声明。
- 对齐 tests/aac-syntax 的 generate-grammar、CST/编解码验证和 tests/aac-gen1/src/boot_oracle.rs。由真实生成器重新生成 aac/syntax/syntax_grammar_data.at，核编译字节与独立对照，避免自比和写死退出值。
- 核 tests/aac-syntax/src/native.rs 及 semantic_foreign.rs 的真实调用阶段。分别验证合法 provider 的事实和受检 HIR，错参、句柄、回调、布局和权限反例必须真实到达，禁止以宽泛成功替代。
- 核 aac1050_bridge.rs 与 aac1050_mir.rs。显式授予文本能力并验证未授予时被拒；新文本与借用文本分别核实运行 42 和当前诊断。不得绕过准入。
- 规范增量为空。恢复原合同，不更改公开 ABI、特性、门槛和平台条件。

## 6. 测试设计

V-01 按 r03 原始 nextest 终态和语义明细还原 23 个精确名称并对账。V-02 独立编译各 profile、生成两次比字节，核 file-mode、pub spec fn 与命名 spec、条件 guard、目录顺序、缺件和环路、Boot。V-03 全部外部声明与 MIR/Bridge 的合法、错能力、错类型和生命周期对照。V-04 在本树先 cargo t --list 与 --select-only，预制 runtime-dev、1046、1047、CT、Gen1 及 provider，按固定组 --prepare-only --debug-tools、--run-prepared 运行 ace-aac-syntax、ace-aac-host、ace-aac-bridge、ace-aac-gen1、ace-aac-frontend，单列 case-aac-gen1-language-parity、原 193 项与 CT/hosted。共享语法按实际 profile 核 ace-syntax/ace-source 及关联消费者，记录具体范围。Windows 排除 Linux/WSL、正式性能。核真实子项、阶段、首败、耗时。原超时项空闲复验。V-05 交 W2 后核增量并继续 Windows 验收。

## 7. 验收标准

AC-01 work · V-01、02 生产与生成语法一致，原目录及启动对照恢复。AC-02 work · V-03 原语义用例保持准入和反控。AC-03 work · V-01～04 精确 23/23、相关组验收且无遗漏。AC-04 review · 独立复核原件、代码、规范影响、警告与新增用例 ≤10s。AC-05 merge · V-04～05 冻结门、合入归档、台账、守卫及在途交接。

## 8. 执行步骤

- [ ] T-01 work · 还原首败与生产合同，V-01，AC-01。
- [ ] T-02 work · 接 T-01，修复语法资料与分派，V-02，AC-01。
- [ ] T-03 work · 接 T-01，校准声明及文本核验，V-03，AC-02。
- [ ] T-04 work · 接 T-02、03，逐名及组验证，V-01～04，AC-03。
- [ ] T-05 review · 接 T-04，冻结独立复审，AC-04。
- [ ] T-06 merge · 接 T-05，合入、交 W2 验收与守卫清理，AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1404 r1 · outcome: pass · next: work。用户直接授权上述四项修复及验收，依据 a7798215a1 的 1400 §9 和 D-1400-04～07。未授权扩展合同。

## 10. 待澄清事项

无。超出上述范围的问题按 W2 归属登记。
