---
plan_id: PLAN-1405
status: executing
feature_name: AAC 1044 基线身份核准与 Windows 复验
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 0
total_steps: 5
---

# PLAN-1405 · AAC 1044 基线身份核准与 Windows 复验

## 0. 变更摘要

用户要求先另案修复 [D-1399-01](KNOWN-DEBT-AND-RISKS.md)，旧组 43 项全部通过后再修 D-1385-01。允许低并发，超时等空闲复验。

## 1. 目标

按 1044 既有合同恢复真实输入身份，复核六个首败和整组负控，回交 [1399](1399-m35-windows-language-aac-acceptance.md) 与 [1401](1401-m35-windows-milestone-signoff.md)。

## 2. 架构方案

维持现有 11 行、唯一载体和匹配语义。核准源内容与职责迁移后更新过期的五个 SHA-256 前 16 位。保留历史收据和权限边界。

## 3. 技术栈

Windows x64 MSVC，PowerShell、Rust、cargo t、nextest。D:/autostack/.wt/lang-1405/auto-lang，plan-1405-dev，材料仅 D:/autostack/plan-artifacts/plan-1405/auto-lang/r01。

## 4. 需求分析与背景调查

参见[总览](../specs/overview.md)、[1044 合同](../specs/auto-ac/aac-baseline-and-subject.md)、[身份规则](../specs/auto-test-case/ace-m2-stage-verification.md)、[设计 59](../design/59-aac-native-bootstrap-and-compiler-subject.md)、[AAC 路线](../design/strategy/aac-delivery-roadmap.md)、[W1](../design/strategy/v06-m35-delivery-roadmap.md#w1) 和 [1404 验证](archive/1404-aac-windows-grammar-and-contract-parity.md)。基面 7e5412052c。6be234d5c0 和 bcaa0f2661 都有 37/43，v01～06 均先报 design59 失配，实际模块已迁至 auto-test-cases。对 63068839be 的历史基准复核全部 11 个输入。

## 5. 详细设计

核两份文档的 Spark 分工调整、SourceProfile 与 HIR 的导出和基础语法与 overlay 的关系。只修改 crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv 中 design59、roadmap、source-mod、source-hir、grammar 的摘要及来源说明。维持 M2-A 的 6217 字节前缀、其余身份、预算、供给与所有测试原义务。核 crates/auto-test-cases/src/aac_baseline.rs。同步 W1、W4 及路线的状态。

### 规范增量

无合同变化。既有规范要求正式输入核准后同步更新。历史快照不动。

## 6. 测试设计

V-01 核 63068839be、工作基面、修复版身份及历史 43 键。V-02 核 985 收据、其他行和每项原路径，错摘要仍拒绝。V-03 在修复提交 cargo t --list，cargo t auto-test-cases --select-only、--prepare-only --debug-tools、--run-prepared。核发现与终态、子校验、原六项和两个模块各九项。共享 AAC 实际生产源码与 1404 未变时复用其 8 个 profile、Boot、目录、语言组与增量证据。排除 Linux/WSL 与正式性能。V-04 合入后核身份、回交与清理。拟执行，实测记 §9。

## 7. 验收标准

AC-01 work · V-01、02。原合同完整，仅核准五行。AC-02 work · V-03。原 43/43，无漏项。AC-03 review · 独立复审变更、负控、告警和规范。AC-04 merge · V-04。合入同版、归档、清理，交 W1 和 W4。

## 8. 执行步骤

- [ ] T-01 work · 核身份、变更与初始失败。V-01，AC-01。
- [ ] T-02 work · 接 T-01，更新五条身份并保留原约束。V-02，AC-01。
- [ ] T-03 work · 接 T-02，复验 auto-test-cases。V-03，AC-02。
- [ ] T-04 review · 接 T-03，独立核实上述原件。AC-03。
- [ ] T-05 merge · 接 T-04，合入并交验收线，清理。V-04，AC-04。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · next: work。用户已确认另立修复、43 项复验和后续顺序。

## 10. 待澄清事项

无。范围外的失败按责任单列。
