---
plan_id: PLAN-1144
status: drafting
feature_name: ACE/AC 同源语言用例对账与修复
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 1
current_step: 0
total_steps: 7
depends_on: [PLAN-1067, PLAN-1096, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-ac/project.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-ac, auto-test-case, ace-migration]
---

# [PLAN-1144] ACE/AC 同源语言用例对账与修复

## 0. 变更摘要

r1 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 拆出直接 AC 的语言用例对账、测试接线与实现修复。完成后按条交证据给 1068 的 M2-B 总体验收。

## 1. 目标

对照 M2 的 L-01～L-49、当前 AC 后延账和共享 `language.suite.ad`，落实适用于本阶段 Windows x64 直接 AC 的语言义务。现有专项结果按输入、行为、目标与产物身份引用。缺检查的行为在共享 Case 补 AC 检查，缺生产能力的行为修到真实原生构建及运行通过，负例验证约定阶段和诊断。交付逐行结果、专项证据引用及可复跑入口。

## 2. 架构方案

共享 AutoDown 源 → ACE 受检前端与 Typed MIR → `ace-native` / Cranelift → COFF 和 Windows PE → TestCase 父端判定。T-02 先用 `crates/auto-lang-core/src/test_cases/ac_mn.rs` 及其子模块、`case-ac-native`/`case-ac-mn` 的现有 recipe 查证普通源码、工程、输出和资源观测入口，再选共享套件的 AC 入口。需要扩接时补既有 adapter 与固定组选择，沿用公共 TestCase 判定。

## 3. 技术栈

Windows x64 MSVC、ACE Rust 前端、共享 lowering、Cranelift、TestCase AutoDown。实施专树 `D:/autostack/.wt/lang-1144/auto-lang`，分支 `plan-1144-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1144/`。按现行规则记录 Linux/WSL 运行适用条件。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[AC 规范](../specs/auto-ac/project.md)、[M2 分母](../specs/ace-migration/m2-denominator.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md) 和 [1140](archive/1140-language-corpus-control-flow-numbering.md)。起草基面 `ddcd34da2`，执行时重验代码、配置和输入身份。
- 当前共享 `language.suite.ad` 有 617 个 Case 和 1,031 条检查。直接 AC 只有 `av.parity.1080.pipe-method-and-field` 与 `av.parity.1092.with-unconstrained-type-parameter` 的两条 `ac-native` 检查，均带阶段 `#ignore`。另有 42 个 Case 的 `ac-native.suite.ad` 和独立的 `ace-native`、`case-ac-mn`，需要逐项核其可复用证据。1141 的 AAC Gen1 重放有独立编译器身份。
- 先复核 [1067](archive/1067-ace-ac-native-async-and-task-parity.md) 的原生异步、`D-1129-06` 链接失败和 `D-1136-BASELINE-REDS` 的原生问题。用例是否属于环境、适配器或生产缺口由 T-01 实测判定。
- 2026-11-26 用户同意在 AutoLang 仓建立 AC 和 A2R 两份实施草案，供 1068 总验收消费。本轮范围为计划文档和交接登记。实际开工按仓库计划流程。

## 5. 详细设计

- 台账按 `义务 ID / Case ID / check / 源及工程闭包指纹 / profile、平台 / 独立预期 / 首个失败阶段 / 实际结果 / 证据或责任计划` 记录。按 `language.suite.ad` 的最新发现集和 M2 必需义务逐项核对。旧义务通过 `language/migration/legacy-map.tsv` 追溯。
- T-02 从有明确普通源码语义的用例打通入口。逐项复核已有两条禁用声明和其 recipe 是否能表达实际行为，选入相同 Case 的有效直接 AC 检查。正例运行真实 PE，诊断例比较阶段、诊断码和已有位置或消息义务。保留原预期和平台、资源条件。使用现有的原生执行、stdout/stderr 和资源报告器。
- 本计划负责直接 AC 入口的语言及相关运行时接缝。可复用公共前端修复按根因与 1145、1142 对账并单独交接。1068 T-11～T-17 继续交其已认领的 AAC 切片，[1142](1142-aac-cl-compiler-implementation-and-hir-verification.md) 处理 AAC 主体，[1143](1143-aac-cl-three-generation-certification.md) 做独立代际认证。领域宿主和专项库由 1068 已列的负责人交付，本计划吸收适用证据。各端可按现有入口开展基线，合入前核共享写入范围。

### 规范增量

| ID | 操作与目标 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 `docs/specs/auto-ac/project.md`，记录已验直接 AC 的源码、原生执行入口及适用范围。 | AC-02、AC-03 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md`，登记共享 AC 选择、独立预期及对 1068 的证据。 | AC-01、AC-04 |

## 6. 测试设计

以下为计划检查，执行时使用 worktree 的产物。优先复用已有用例，缺断言时在原共享类别补有稳定 ID 的检查。

| ID | 输入、入口和判据 |
| --- | --- |
| V-01 | T-01 用 `auto-case lint`、`inventory --suite crates/auto-lang/test/cases/language.suite.ad` 和专项清单核当前义务。验证两条阶段忽略、专项测试归属、零匹配或缺必要行时门禁失败。 |
| V-02 | T-02 用 `av.parity.1080.pipe-method-and-field` 和 `av.parity.1092.with-unconstrained-type-parameter` 核直接 AC 真 PE，两案原预期均为 42。语义反例用同族 `av.parity.1092.with-rejects-a-duplicate-parameter` 保留可比较的 `resolve/source.attribute-duplicate` 义务。缺运行入口时先补接线。错误期望及错产物身份两项反控必须失败。 |
| V-03 | T-03/04 从共享语料取泛型模块、全局初始化、owned 值与闭包、跨调用清理、生成器/异步和适用 FFI 组合，正例核真实 PE 结果和已声明的调用/生命周期，负例核移动后读、异常清理、取消和已有拒绝条件。应用已有 profile 和能力合同，复用 1067 的适用运行证据。 |
| V-04 | 按实际修改跑 `cargo t ace-native case-ac-native case-ac-mn` 及 T-02 接通的共享 AC 选组。改共享 source/lowering 时加 `ace-source ace-lowering` 和受影响 AV/A2R 消费组，改 ABI/调度时加实际职责组。检查源码、工具、PE/worker、运行结果与平台身份。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
| --- | --- | --- |
| AC-01 | work | 每个现行 AC 语言义务有共享检查或可核的专项绑定，原义务、条件、预期和未观察项可追溯。V-01。 |
| AC-02 | work | 共享入口用同一份 Auto 源得到直接 AC 的真实编译和执行结果，或得到协议规定的具名拒绝。错预期、错身份和缺 required 行均能使相应门失败。V-01/02。 |
| AC-03 | work | 本计划承接的必需行为已修正和复验。外部生产事项保行、证据与唯一 owner，交由 1068 跟踪至关闭。V-03/04。 |
| AC-04 | review | 逐项核原契约、阶段、真实运行和剩余责任，复核 SD-01/02。 |
| AC-05 | merge | 发布对应规范和版本绑定的结果，1068 可按表消费；完成归档、材料与专树收尾。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [ ] T-01 冻结直接 AC 基线和现存专项
  - owner_stage: work。核 1140、1067、1068、`scripts/test-groups.toml` 和旧义务映射，按 V-01 对账。隔离确认首个失败阶段。AC-01。
- [ ] T-02 接通共享 AC 检查
  - owner_stage: work。依赖 T-01。通过现有 adapter 和固定组定向完成 V-02，记录真实原生产物和独立预期。AC-02。
- [ ] T-03 补语言值、控制流和工程源检查
  - owner_stage: work。依赖 T-02。先补值/调用、容器/所有权、模块/泛型/编译期组合。按根因改 `experimental/ace/crates/{core,lowering,native}` 的实际责任实现。AC-03，V-03。
- [ ] T-04 补错误、资源、调度和外部调用组合
  - owner_stage: work。依赖 T-02，组合依赖按 T-03 交付。按真实入口复用 1067 及正式专项，修确认属于直接 AC 的缺口。AC-03，V-03。
- [ ] T-05 汇总并复验 AC 交接
  - owner_stage: work。依赖 T-03/04。冻结逐项测试结果、命令和适用条件，运行 V-04，准备规范差异。AC-01～03。
- [ ] T-06 独立复审
  - owner_stage: review。依赖 T-05。复核断言、实际 PE、缺项与邻接后端。AC-04。
- [ ] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。按审定触面执行冻结门，登记正式结果、规范及关闭责任，归档并按仓规清理。AC-05。

## 9. 复审记录

- 2026-11-26，`stage: new | plan_id: PLAN-1144 | plan_revision: 1 | outcome: pass | next: work/T-01`。已核共享清单、直接 AC 专项入口及 1068/1142 责任边界。T-01～T-07、AC-01～AC-05 待实施和复验。

## 10. 待澄清事项

T-01 核旧预期与现行 AC profile 的差异。遇到需要改变已批准语言义务、平台范围或资源限额的情况，保留原行和实际结果，单列需裁定的具体差异。
