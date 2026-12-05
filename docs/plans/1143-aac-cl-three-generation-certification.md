---
plan_id: PLAN-1143
status: drafting
feature_name: AAC 三代完整语言回放与独立认证
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 2
current_step: 0
total_steps: 6
depends_on: [PLAN-1054, PLAN-1141, PLAN-1142]
supersedes_spec_components: [docs/specs/auto-ac/aac-certification.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-ac, auto-test-case]
---

# [PLAN-1143] AAC 三代完整语言回放与独立认证

## 0. 变更摘要

承接 1054/T-14 的最终收口。1054 已交 Windows x64 全树 Boot/Compiler 的同源 Gen1→Gen2→Gen3 固定点。此包在语义修复后的最终冻结版本上重建代际，补实测完整 CL、CS 和正式验收。

## 1. 目标

由三代真实 AAC 各自编译同一套冻结语料，独立验证每代 CL/CS、仓外包烟测、来源身份与确定性，通过认证父门、独立复审和正式落地。

## 2. 架构方案

`experimental/ace/tests/aac-gen1/src/certification.rs` 的 `evaluate_bundle`、同目录 `pe.rs`、1054 的 `gen-next` 与 `g2-audit --cert`，以及 `PLAN-1141` 交付的逐项语料重放入口。按 1054 及认证规范使用 Windows x64 MSVC。三代全编和全量矩阵安排单独串行窗口。

## 3. 技术栈

Windows x64 MSVC，AAC Auto 主体和仓内 Rust 测试/机器后端。实施使用专树 `D:/autostack/.wt/lang-1143/auto-lang` 与 `plan-1143-dev`，材料登记在 `D:/autostack/plan-artifacts/plan-1143/`。保留原有工具制备、样本、资源和平台条件。

## 4. 需求分析与背景调查

用户于 2026-11-26 要求核查 1054 归档债务并起草后继计划，本次交付范围为仓内计划和追踪文档。与已落地的 CL 生产成果一起验证全部正式支持义务。

1054 的 `UnsignedCandidate` 用于验证独立判定器路径，所用完整 CL 是合成收据，真实 31/551 的结果为 `cert.cl-incomplete`。消费 [1141](archive/1141-aac-cl-corpus-oracles-and-replay.md) 的语料和适配合同、[1142](archive/1142-aac-cl-compiler-implementation-and-hir-verification.md) 的语言与 HIR 验收，以及 1068 对同一源码修订有效的逐项证据，1068 的 M2 三端签收与本计划的 AAC 签章各走相应门。 1054 复审也记录两种继承红。`aac_baseline` 摘要钉漂移沿 D-BATCH-01-PINS-STALE 的维护方处理，本包以实际 pin 检查和 owner 收据核对发布候选。空记录 oracle 的修复已见 1139/T-05，验证时核正式版本。

依据 [1054 归档](archive/1054-aac-generations-and-independent-certification.md)、[债务清单](KNOWN-DEBT-AND-RISKS.md)、[1068 现行任务](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与 [aac-certification.md](../specs/auto-ac/aac-certification.md).

## 5. 详细设计

- 冻结 S、CS/CL、语法、stdlib、profile、bridge、ABI 和包/工具身份，由 Gen0 制备 Gen1，Gen1/Gen2 分别产 Gen2/Gen3。Gen2 与 Gen3 实际执行 Boot、编译入口、语料和仓外包行为；按认证合同独立采集对应代际父工具摘要。
- 重放现行完整语言套件与冻结 required 分母。逐行绑定当代生产工具/输入/工件身份。现行目录变动需有 `PLAN-1141` 清单及来源映射；required 行缺失、失败、错代报告、逃逸到 Gen0/Rust source semantics 均拒绝。
- 按既定限度归一化、审计 PE 各节和导入边界，保持禁止回落合同。用真实报告先求无签候选，独立复审，正式版本命中受审身份及授权签署条件才签章。依据实际收据关闭 `D-1054-CL-INCOMPLETE`。
- 独立复审逐行核原始执行证据和预先固定的 required 清单。若父门当前只收汇总计数，补受检的清单及逐行来源绑定入口，并查少报分母、重复行和伪造全绿的负控。

### 规范增量

| delta_id | 操作 | 目标 | 合同变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实测修订 | `docs/specs/auto-ac/aac-certification.md` | 随落主身份与独立通过的正式收据更新认证状态、已验平台、范围及签发证据。 | AC-01/02/03 |

## 6. 测试设计

以下验证待实施。按实际触面使用固定组，重用冻结身份一致的收据。

| ID | 计划验证 |
|---|---|
| V-01 | 核 1054 T-03/04/05/06/09 对应入口与前置，新旧分母和受审源码/工具 identity。 |
| V-02 | 实际运行三代各自编译器及 native 工件，核重定位、仓外包和 manifest 错 helper 的反例。 |
| V-03 | 三代分别提供真实 CL/CS 逐行收据，所有 required 项通过原契约。保留未经 lift 的原条件、输出和耗时。 |
| V-04 | 独立运行 `evaluate_bundle` 和 1054 的 PE 审计，证明证据身份错误、漏项和实际代码差异均 fail-closed。跑受影响的 `cargo t ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity`，正式收尾按里程碑规则记录批量回归。 额外注入少报分母、重复行和错 oracle 摘要反控。 |

## 7. 验收标准

| ID | owner_stage | 结果 |
|---|---|---|
| AC-01 | work | 真实三代同源固定点及按合同的 PE 确定性和导入审计全部通过。V-01/02/04。 |
| AC-02 | work | 三代完整 CL 与 CS 的 required 检查均通过，真实收据越过 `cert.cl-incomplete`，反控预期拒绝。V-03/04。 |
| AC-03 | review | 逐项复核验收、原样证据及边界，核未闭项、格式和规范增量。 |
| AC-04 | merge | 正式身份、证书与证据归档后销项。 |

## 8. 执行步骤

实施开始时在可用任务面板登记下列任务 ID。

- [ ] T-01 冻结正式候选来源
  - owner_stage: work。核 1141 的分母/适配、1142 的语言与 HIR 原样验收及适用的 M2 合同，冻结 S、CS/CL、工具和产物清单。 对 `aac_baseline` 的因由与摘要钉做具名回归，仍红时向原 owner 取得实证修订后接入。 对应 V-01。
- [ ] T-02 重建完整三代
  - owner_stage: work。前置 T-01。用冻结源和父工具生成三代实际 PE，从独立目录运行编译器和仓外集成，用产物摘要追溯。 对应 V-02。
- [ ] T-03 三代原样复跑 CL 和 CS
  - owner_stage: work。前置 T-02。每代完整跑原样语言套件和 CS，核总数、逐项状态、实际执行和适用条件，复用独立 oracle。 对应 V-03。
- [ ] T-04 核证书父门与反控
  - owner_stage: work。前置 T-03。向 `evaluate_bundle` 交真实收据，验证 candidate 及缺项、错代、错源码、隐式回落、代码段差异或未过复审的拒绝。 对应 V-04。
- [ ] T-05 独立复审
  - owner_stage: review。前置 T-04。独立核对冻结变更、逐项证据、现行适用条件及漏项。复用身份不变的验证记录，按实际触面补必要回归并核规范增量。 对应 AC-03。
- [ ] T-06 落地与交接
  - owner_stage: merge。前置 T-05。核独立复审与正式版本的身份，按认证发布合同签发证书，更新规范和债务，归档并按守卫清理。 对应 AC-04。

## 9. 复审记录

2026-11-26 r2 同步三计划依赖，当前 0/6。三代、真 CL/CS、独立负控和正式验收仍逐项取证。

## 10. 待澄清事项

发布签署所需身份与介质按现行认证规范在 T-01 核对，未签候选和正式收据分别记录。
