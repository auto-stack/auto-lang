---
plan_id: PLAN-1573
status: drafting
feature_name: m9-joint-signoff
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1570, PLAN-1571, PLAN-1572]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 4
---

# [PLAN-1573] M9 · 三站联合签收与后续交接

## 0. 变更摘要

联合核对 1570 Spark 候选和 1571、1572 两站实跑，逐项裁定 M9 是否达到结束条件。只有本案通过并合入后才更新整期状态。

## 1. 目标

在同一版产品源码上证明合法组合、约束冲突、借用逃逸、效果以及挂起和线程交接符合预期。M10 只接收来源可查、已决且当前获准使用的事实。

## 2. 架构方案

逐案回溯 1533～1539、1569～1572 的实际采用提交和验收记录。按源码版本、实例、目标和实际执行路径比对三站结果，分别核首败、修复、恢复与最终状态。保留默认 RACE、显式 AACE、五份手写语法和既有恢复种子。

## 3. 技术栈

Spark Linux ARM64、Windows 与 Aunix AMD64，Git、Cargo 固定组、AAC/AAV、原生和 AA2R 适用后端、三代自举及三路恢复。

## 4. 需求分析与背景调查

依据 [Design 86 §2.2](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-final)、[最终批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)和[模块总览](../specs/overview.md)。

- [版本总表 M9](../roadmap-v0.6.md#joint-m4-m13)、[平台责任](../design/strategy/v06-m4-m13-platforms.md#m9)和[类型语义](../specs/auto-ac/aac-complete-semantics.md)要求实跑并区分目标。1539 交首批，1570 冻结增量，两个 x64 站各自交付。历史 M8.5 验收及预研不能补缺站。
- [三路恢复](../guides/m8-three-path-recovery.md)说明上代、AA2R 离线种子、冻结 RACE 各自复建的路径。旧数值只作参照。M10 可并行实施，1577 接 1570 的最终检查边界，1581 接本案结论。

## 5. 详细设计

1. 先核三案 §9、报告与 Git 来源。对每个适用项分列输入摘要、目标工具与依赖、命令和实测、未覆盖项及依据。通用行为按同一调用比，平台分支按各自独立预期比，不要求跨 ABI 的文件逐字节相等。
2. 以 1570 已验产品提交为锚，核到本案主线的变动。后续 M10、优化或验收脚本的独立差异须可解释。若改变 M9 输入或结果，生产方修复并重冻，三站按影响重验。不能混拼变更前后结果或把当前主线批量结果代作冻结候选证明。
3. 交 M10 可读签名、求值条件、依赖及撤权反例，交 M11/M12 跨挂起活值、交接所有者和释放责任。M12 调度实现、库及实应用齐平、默认切换、发布和打标签均不在本案内。合入时同步 Design 86、最终批路线和版本总表。

### 规范增量

无。产品合同由来源案沉淀，本案更新验收结论和交接范围。

## 6. 测试设计

均未执行。专树内用完整提交设置 `M9` 和 `BASE`（本案起点）。核真实合入关系与全部差异。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)及来源案 §6 在本案材料目录复建所需输入。

```bash
git merge-base --is-ancestor "$M9" "$BASE"
git diff --name-status "$M9" "$BASE"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B tests/m9/product/1569/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/combinations"
python3 -B tests/m9/product/1570/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/transfers"
```

| 项 | 判据与反控 | 验收 |
|---|---|---|
| V-01 | 核 1570 V-05/06 及 1571、1572 全部适用行。对照错版 SDK、缺站、仅制备和未执行负控，任一不得判通过。缺证回原站复建，旧暂存目录已清理时按固化命令重跑。 | AC-01 |
| V-02 | 重核 1364 三处值 42/43/42、只改方法体与撤权、440 合法和 450 第二槽、460 真实等待得 42、470 原位拒绝、动态文本一次转交与提交失败后原保持者可用。核真实服务、FFI、线程和清理。平台选择例 Linux 41、Windows 42，须解释全部差异。保留既有 460 原生和 A2R 边界。 | AC-01 |
| V-03 | 按 1539 §6、1570 冻结记录复核 compiler、Boot 的 Gen2/Gen3 各自一致、五模块来源和三路独立恢复。恢复后核真实 SDK 的合法与拒绝调用，默认不探 AACE，显式路径不回退。核五份手写源码及种子未被覆盖。 | AC-02 |
| V-04 | 按 [AGENTS](../../AGENTS.md) 和 `docs/plans/.last-batch-regression.json` 的 `covered_commit` 核整十交付与实际里程碑事件。到期由 Spark 主检出单实例 `cargo t all`，并列外仓负责人结果。逐项核实际执行、已知红、新红、排除及耗时。覆盖不全不前移收据。 | AC-04 |

work 与 review 依身份复用未变实测。需补跑时，先核专树产品输入与冻结版一致，按 1539、1569、1570 §6 复验受影响定向项、固定组及实际消费者。目标缺项回各站执行。merge 复核冻结并集，单独处理主线批量。

## 7. 验收标准

- AC-01 work · V-01/02 三站同源、必验均有实际结果，未决、错版或必验失败均阻止签收。
- AC-02 work · V-03 可从受控输入重建，默认与恢复路径保持，后续可用范围明确。
- AC-03 review · 独立核三站原始调用和来源案、差异、重验及排除依据，逐条核对交接。
- AC-04 merge · V-04 按实际交付窗口处理，区分已知失败与全绿。处置影响 M9 的问题后标记结论、交接并归档清理。

## 8. 执行步骤

确认且 1570、1571、1572 已合入后，从 Spark `master` 建 `~/autostack/.wt/lang-1573/auto-lang`、`plan-1573-dev`，登记 `P=$HOME/autostack/plan-artifacts/plan-1573`。不等待 M10 结束。

- [ ] T-01 work · 接三案。核 §10，执行 §6 Git 核对，在本案 §9 逐项汇合 V-01，AC-01。
- [ ] T-02 work · 接 T-01。按 §6 复核 V-02/03，列明差额、重验和交件，AC-01/02。
- [ ] T-03 review · 接 T-02。停写独审，缺项回对应生产或平台负责人补验，AC-03。
- [ ] T-04 merge · 接 T-03 通过。核 V-04、合入差异及三份状态文档，交 1581 与后续各期，按守卫清理，AC-04。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1573 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `3e3be5d59e`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1573 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1570、1571、1572 合入并核实交件。当前未开工。

## 10. 待澄清事项

联合签收负责人在 T-01 核 1570 后的主线差异和验收时各站实际采用版本。若提交关系不足以证明输入一致，按内容及依赖核对并由受影响站复验。未闭合前只更新待验原因。
