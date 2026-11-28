---
plan_id: PLAN-1145
status: drafting
feature_name: ACE/A2R 同源语言用例对账与修复
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 1
current_step: 0
total_steps: 7
depends_on: [PLAN-1096, PLAN-1115, PLAN-1116, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-a2r, auto-test-case, ace-migration]
---

# [PLAN-1145] ACE/A2R 同源语言用例对账与修复

## 0. 变更摘要

r1 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 拆出 A2R 的语言用例对账、测试修复与实现补齐。恢复固定组基线后，按同一份 Auto 源扩充可真编真跑的检查，向 1068 交证据。

## 1. 目标

重建 `case-a2r-language-parity` 的可归因基线，修复可复现的适配器及 A2R 语义问题。按 M2 L-01～L-49 逐项核适用义务、已有专项证据和共享套件缺口，补齐本计划所辖的 Windows x64 普通语言运行检查及生产能力。

## 2. 架构方案

共享 AutoDown 源 → 受检 HIR → `SemanticView` → `lower_language_program` → Rust fileset → 真实 `rustc`/链接 → 运行 → TestCase 父端判定。复用 `crates/auto-lang-core/src/test_cases/ac_a2r_lang.rs`、`experimental/ace/crates/a2x-worker/src/bin/a2x-worker.rs` 及 `experimental/ace/crates/a2x-rust` 的既有链。多模块工程和调度先对接 1116 的入口，T-03/04 按应验义务复用其正式结果或补接现有适配器。

## 3. 技术栈

Windows x64 MSVC、真实 `rustc`、ACE A2R、TestCase AutoDown。实施专树 `D:/autostack/.wt/lang-1145/auto-lang`，分支 `plan-1145-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1145/`。按现行规则记录 Linux/WSL 运行适用条件。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[A2R 语言与库规范](../specs/auto-a2r/ordinary-language-and-stdlib.md)、[M2 分母](../specs/ace-migration/m2-denominator.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md) 和 [1140](archive/1140-language-corpus-control-flow-numbering.md)。起草基面 `ddcd34da2`，执行时重验代码、配置和输入身份。
- 共享套件发现 617 个 Case，A2R `ac-a2r/hir-language-run-v1` 启用 186 条。[1115](archive/1115-ace-a2r-language-and-stdlib.md) 归档基线为 172/185，已列嵌套动态索引、变体守卫、多层捕获、异常清理和调度等缺口。后续 [1136](archive/1136-ace-arithmetic-operator-overloads.md) 记录 `LNK1104`、临时目录写失败和实际输出不符，见 [债务表](KNOWN-DEBT-AND-RISKS.md) 的 `D-1136-BASELINE-REDS` 和 `D-1136-04`。两次收据仅供定位，当前终态由 T-01 重跑确认。
- 多模块、生成器、异步及 FFI 等类别的共享 A2R 检查尚缺。专项是否已覆盖相同行为，由 T-01 查 [1116](archive/1116-ace-a2r-foreign-and-project-delivery.md)、[1117](archive/1117-ace-a2r-v05-replacement-readiness.md) 和领域计划的真实证据。
- 2026-11-26 用户同意在 AutoLang 仓建立 AC 和 A2R 两份实施草案，供 1068 总验收消费。本轮范围为计划文档和交接登记。实际开工按仓库计划流程。

## 5. 详细设计

- 台账记录 `义务 ID / Case ID / check / 源及工程闭包指纹 / profile、平台 / 独立预期 / 首个失败阶段 / 实际结果 / 证据或责任计划`。复用 `language/migration/legacy-map.tsv`，保留现行必需条件。分列缺检查、工具/制备异常、语义失败、约定拒绝及已验。
- 基线运行先绑定 worker、`rustc`、链接器、输入与实际输出位置。记录首次失败，隔离重放受影响用例。若编链工具或临时文件导致异常，修复实际入口的可复现问题，并重新确认先前被遮住的语义结果。跨组批量门的问题交 [1108](1108-batch-regression-gate-repair-after-1098.md) 的现有职责链。
- T-03/04 在相同 Case 下复用源码和独立语义预期，按目标判定实际值、输出、诊断与必要的资源轨迹。可复用 [1116](archive/1116-ace-a2r-foreign-and-project-delivery.md) 和领域专项的同版结果。完整 UI/AGE A2R 交既有领域计划，1144 并行负责直接 AC。共享前端修复定一个生产责任人，其他目标收同一落地身份并复验受影响行。

### 规范增量

| ID | 操作与目标 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` 的实跑范围、诊断及工件身份。 | AC-02、AC-03 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md` 的 A2R 选择、独立预期及对 1068 的证据。 | AC-01、AC-04 |

## 6. 测试设计

以下为计划检查，实际执行时绑定 worktree 产物。已有正反例可直接复用，缺观测在原共享类别补有稳定 ID 的检查。

| ID | 输入、入口和判据 |
| --- | --- |
| V-01 | T-01 通过 `auto-case lint`、`inventory --suite crates/auto-lang/test/cases/language.suite.ad`、`cargo t case-a2r-language-parity` 冻结 186 条起始集及其变化。保留首次结果与隔离重放记录，从报告区分编译、链接、运行和 oracle 比较。 |
| V-02 | T-02 重放 `ops.methods.1136.int-tensor-native:a2r` 及一条干净标量对照。张量样本真编真跑后比较 `6\n7\n2\nvalue:0`。使链接失败或故意修改同一运行检查的 oracle，父端必须报告对应阶段的非通过结果。 |
| V-03 | T-03 用实际 A2R 普通或工程入口复现跨模块初始化次序、异常穿过调用后的清理及变体守卫，再跑合法值与具名拒绝对照。对已承诺的借用/资源语义核副作用次数、读取合法性与清理结果，保留无需等异步实现的基础检查。 |
| V-04 | T-04 用原样语料核生成器早停/关闭、异步取消/恢复和适用 FFI。真实运行时观察生成或完成次序、终态、释放与原拒绝。对实际机构建/装配和原 profile 条件分别记录。 |
| V-05 | `cargo t case-a2r-language-parity ace-a2x` 加实际触面的 `ace-m2-build`、`a2r-std` 或 FFI 组。共享前端有改动时加 `ace-source`、`ace-lowering` 及必要 AV/AC 消费组。缺 required 行、仅发射和旧产物身份的反控均阻交接。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
| --- | --- | --- |
| AC-01 | work | 必需义务、A2R 检查、专项证据及缺项逐条可追溯，基线结果可按原条件重放。V-01。 |
| AC-02 | work | 验证入口稳定区分工具故障与语义失败，实际输出按独立预期判定，基线对应已确认的本计划缺口有永久回归。V-02/05。 |
| AC-03 | work | 本计划承接的必需检查具真实 A2R 生成、编译、运行或规范拒绝的证据。外部事项有明确责任和闭合判据，交 1068 跟踪。V-03～05。 |
| AC-04 | review | 独立核适用义务、实际工件和诊断、专项复用与规范增量，检查缺项、静默回退、弱化预期。 |
| AC-05 | merge | 落地已审规范与版本绑定的结果，1068 可按表消费。完成归档、材料与专树收尾。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [ ] T-01 冻结 A2R 基线和适用义务
  - owner_stage: work。核共享清单、1115/1116、1136 首次与重放证据。跑 V-01，形成逐项基线和归因。AC-01。
- [ ] T-02 修复 A2R 入口和现有失败
  - owner_stage: work。依赖 T-01。按实际根因修 adapter、worker、生成或运行支持，含既有 1115 的具名行。跑 V-02，保留正确的首个失败阶段。AC-02。
- [ ] T-03 补多模块、错误及所有权用例
  - owner_stage: work。依赖 T-02 的可重放入口。定位共享源、工程物化、全局初始化与所有权缺口，给跨调用清理和组合验证补同源检查。V-03，AC-03。
- [ ] T-04 补生成器、异步及适用 FFI 用例
  - owner_stage: work。依赖 T-02，组合用例消费 T-03 的相应交付。引用已验 1116 和领域结果，修本计划所辖缺口。V-04，AC-03。
- [ ] T-05 汇总并复验 A2R 交接
  - owner_stage: work。依赖 T-03/04。跑 V-05，冻结清单、结果与身份，准备规范差异及 1068 的接收表。AC-01～03。
- [ ] T-06 独立复审
  - owner_stage: review。依赖 T-05。按用例走查阶段、工件、结果和原义务。AC-04。
- [ ] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。按审定触面执行冻结门，登记正式结果、规范和关闭责任，归档并按仓规清理。AC-05。

## 9. 复审记录

- 2026-11-26，`stage: new | plan_id: PLAN-1145 | plan_revision: 1 | outcome: pass | next: work/T-01`。已核现有 186 条发现结果、1115/1136 的实跑记录、真实编译入口和 1068 交接边界。T-01～T-07、AC-01～AC-05 待实施和复验。

## 10. 待澄清事项

T-01 复核超出原普通入口的工程、生成器及异步形态，按 M2 已承诺范围分派。确需改变已批准支持范围或独立预期时，提供原最小输入、实际结果和需裁定的差异。
