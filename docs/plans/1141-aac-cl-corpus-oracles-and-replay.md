---
plan_id: PLAN-1141
status: drafting
feature_name: AAC CL 语料入口、Oracle 与逐项复跑
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 2
current_step: 0
total_steps: 6
depends_on: [PLAN-1054, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-test-case, auto-ac]
---

# [PLAN-1141] AAC CL 语料入口、Oracle 与逐项复跑

## 0. 变更摘要

承接 1054/T-14 的测试接入与观测债务。历史 551 项中有 128 项 `adapter_error`、32 项 `unsupported_entry`、5 项 `unsupported_av_options`、1 项 `no_paired_av_check`。先建立当前版本的逐项清单，再补齐真实观测，供 1142 编译实现与 1143 三代认证使用。

## 1. 目标

固定现行 `language.suite.ad` 的用例、检查项和适用条件。让每个 required 项可以按检查契约执行并产生可信的结果、拒绝或具名编译缺口。语言实现依赖由对应计划负责。

## 2. 架构方案

`crates/auto-lang/test/cases/language.suite.ad`、`crates/auto-lang-core/src/test_cases/ac_gen1.rs`、`experimental/ace/tests/aac-gen1/src/bin/gen1-worker.rs` 和共享 `auto-test-case` 契约。以 `gen1_cl_matrix_replay` 的手工入口和 `ac-aac-gen1/native-run-v1` 为起点，复用原样 AutoDown 用例和退出码、流、诊断比较器。

## 3. 技术栈

Windows x64 MSVC，AAC Auto 主体和仓内 Rust 测试/机器后端。实施使用专树 `D:/autostack/.wt/lang-1141/auto-lang` 与 `plan-1141-dev`，材料登记在 `D:/autostack/plan-artifacts/plan-1141/`。保留原有工具制备、样本、资源和平台条件。

## 4. 需求分析与背景调查

用户于 2026-11-26 要求核查 1054 归档债务并起草后继计划，本次交付范围为仓内计划和追踪文档。按现行清单及原样检查冻结范围。

1054 归档首轮是历史快照。1140 已整理语料编号，按文件内容、fixture、检查 ID 与 oracle 摘要比对，单列改名与真实分母变化。1068 的已交和在途义务以实际 check 行核对。

依据 [1054 归档](archive/1054-aac-generations-and-independent-certification.md)、[债务清单](KNOWN-DEBT-AND-RISKS.md)、[1068 现行任务](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与 [aac-language-parity.md](../specs/auto-test-case/aac-language-parity.md).

## 5. 详细设计

- 先保存源身份、清单版本、适用 profile/target、用例及 oracle 指纹、现有 551 项的可追溯对应关系和缺口 owner。同一 check 的 adapter、源语义和后端缺口可以依次暴露，主结果按真实阶段记账。
- 按原契约支持 `av_channel`（含 `unit`＋非空 stdout）、`result`、`artifacts`、`trace`、`nodes`。以真实进程流、经声明入口的返回值、实际产物及对应阶段的观测为来源。缺生产观测时列明需要的最小边界，由适配层和该生产 owner 对齐。特别区分程序 `exit` 与函数 `result`，诊断与流独立比较。
- 逐条处理不支持的 entry/options 和缺 paired oracle。对真实不同阶段采用相符入口和等价的选项语义，检查视图、包、模块、环境及边界。缺对照用已有真 AV/规范证据补接。维持既有适用条件，required 项以外的理由可审计。
- 输出可供 `PLAN-1143` 读取的逐行真实记录，带阶段、输入/工具/产物身份和独立期望来源。AV 只能为独立对照，AAC 行从所声明的 AAC 路径产生。

### 规范增量

| delta_id | 操作 | 目标 | 合同变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实测修订 | `docs/specs/auto-test-case/aac-language-parity.md` | 从 program/exit/streams 限定入口扩展至已交付的分阶段观测，规定 required 行与证据身份。 | AC-01/02/03 |

## 6. 测试设计

以下验证待实施。按实际触面使用固定组，重用冻结身份一致的收据。

| ID | 计划验证 |
|---|---|
| V-01 | 在 `ac_gen1.rs` 命名 `gen1_cl_matrix_replay` 入口使用绝对路径 `AAC1054_CL_SUITE`、`AAC1054_CL_OUT` 与已钉扎准备目录。保留 discovery 错误、真实执行数、旧新 ID、原适用条件和分桶。 |
| V-02 | 真实 PE 和各阶段产物对照。用错 stdout、结果类型、缺/错 artifact、trace/nodes、替换 worker 与未声明通道反控。跑 `cargo t case-aac-gen1-language-parity ace-aac-gen1`。 |
| V-03 | 逐项复验原 entry/options/no pair 的现行对应行。用原样 AV 入口或规范提供的独立 oracle 检查适用条件和真实语义。 |
| V-04 | 重跑当前完整 Gen1 CL，逐项核对接入账，所有 required 行可追溯。待生产侧实现的观测和语义逐项交接 1142 或 1068 的实际 owner。 |

## 7. 验收标准

| ID | owner_stage | 结果 |
|---|---|---|
| AC-01 | work | 现行清单覆盖全部历史对应项，调整可审计，所有 required 行都有独立预期、执行入口和责任记录。V-01/03。 |
| AC-02 | work | 适配器覆盖约定观测，未出现无归属的接入错误。缺生产能力的行有真实证据与对应任务。V-02/04。 |
| AC-03 | review | 逐项复核验收、原样证据及边界，核未闭项、格式和规范增量。 |
| AC-04 | merge | 核落地身份，交可复用的证据和剩余具名交接。 |

## 8. 执行步骤

实施开始时在可用任务面板登记下列任务 ID。

- [ ] T-01 冻结当前清单与行归属
  - owner_stage: work。运行当前 Gen1 清单重放，保留历史 551 项对账和现行逐行快照。对照 1068 T-11–T-17 分派实际首个失败环节，交 [1142](1142-aac-cl-compiler-implementation-and-hir-verification.md) 按批实现，保留 1068 已认领的条目。 对应 V-01。
- [ ] T-02 接入观测契约
  - owner_stage: work。前置 T-01。覆盖 channel/result/artifacts/trace/nodes 及原有诊断/流。验证真实进程、工件和阶段观测，补缺失通道及内容篡改负控。 对应 V-02。
- [ ] T-03 补入口与选项映射
  - owner_stage: work。前置 T-02。逐项处理 32/5/1 个历史接入问题在现行清单中的对应情况。按 contract 校验生成工具包和运行上下文，核缺 fixture、错调用方式、错选项的拒绝。 对应 V-03。
- [ ] T-04 交付重放报告
  - owner_stage: work。前置 T-03。串行复跑现行 Gen1 矩阵，逐行记录适配进展、首个缺口与 owner，交 `PLAN-1143` 收据格式及划界。 对应 V-04。
- [ ] T-05 独立复审
  - owner_stage: review。前置 T-04。独立核对冻结变更、逐项证据、现行适用条件及漏项。复用身份不变的验证记录，按实际触面补必要回归并核规范增量。 对应 AC-03。
- [ ] T-06 落地与交接
  - owner_stage: merge。前置 T-05。核正式版本与受审身份，沉淀实测规范增量、记录债务进展、交接证据、归档并按守卫清理。 对应 AC-04。

## 9. 复审记录

2026-11-26 r2 同步三计划交接，当前 0/6。1141 的逐项分母、适用条件、证据和测试适配验收沿用 r1。

## 10. 待澄清事项

现行清单中 AV 专属观测的可比较阶段、缺 paired oracle 的具体行，以及历史样本与现目录的内容映射由 T-01/T-03 实测确定。
