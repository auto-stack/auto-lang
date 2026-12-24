---
plan_id: PLAN-1454
status: executing
feature_name: "M4 · Spark 联合冻结、复验与签收"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-25
plan_revision: 1
priority: P1
depends_on: [PLAN-1449, PLAN-1450, PLAN-1451, PLAN-1452, PLAN-1453, auto-ui/PLAN-289, auto-ui/PLAN-290, auto-ui/PLAN-291]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 6
---

# [PLAN-1454] M4 · Spark 联合冻结、复验与签收

## 0. 变更摘要

**P1 · 执行中。** 语言仓 1449～1453 与 UI-289～291 真实采用提交均已交付。按 §9 开工记录汇合语言仓、auto-ui、auto-parser 与 M3/M3.5 已签收版本，在 Spark 按同一组提交判定 M4。

**V-05 交接（2026-12-25）。** [1456](1456-m4-aace-baseline-reconciliation.md) 与本案并行，承担 AAC 1044 两线修复。原冻结点及首败留档，协调接收两线复审结果后，签收前重冻实际组合，重放 V-05 及受影响项，按 AC-06 核最终批次。Web 由主线治理方单列复验。[1457～1459](../design/strategy/v06-m5-delivery-roadmap.md#migrate) 只在各自专树执行，不计入本案签收或前置。

**后续交接。** 签收通过并归档后，[1455 · M4 主线合流计划](1455-m4-aace-mainline-integration.md) 取用本案已核的跨仓版本、差额、恢复清单和签收结论。合流另行复审验收，不改变本案前置条件、交付范围或签收标准。

## 1. 目标

交一份能由另一位复审者独立复建的版本清单与签收结论。明确真实采用、适用范围、保留实现、未验项及 M5、M8.5 的交接。

## 2. 架构方案

冻结一种实际组合，按生产方 → 语言检查 → 宿主效果 → 失败恢复验证，各案旧记录用于对照。复核 M3/M3.5 产品输入与研发线差额。任一必要生产方变化时更新组合标识，保留首败并重跑受影响交点。

## 3. 技术栈

Spark Linux ARM64、两种 Gen1 制备模式、手写与生成 Auto、RACE 对照、AGE、原生组件和真实 LSP 进程。使用各仓同级隔离检出和显式工具身份。

## 4. 需求分析与背景调查

[Design 78 §2.3](../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../specs/overview.md)

以 [M4 出口](../design/strategy/v06-m4-delivery-roadmap.md#exit)、[Design 78](../design/78-v06-aace-and-product-architecture.md#platform-scope)、[M3/M3.5 基线](../design/strategy/v06-m3-m35-execution.md#joint-tag)、[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) 与 [1432](../reports/plan-1432.md) 为依据。[1449](archive/1449-m4-aace-gen1-build-modes.md)、[1450](archive/1450-m4-aace-checked-event-export.md)、[1451](archive/1451-m4-aace-generator-relock.md)、[1452](archive/1452-m4-aace-generated-replay.md)、[1453](archive/1453-m4-aace-generated-incremental.md) 均已复审合入。实施前须确认 [UI-289 · LSP](../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md)、[UI-290](../../../auto-ui/docs/plans/archive/290-m4-aace-age-checked-events.md)、[UI-291](../../../auto-ui/docs/plans/archive/291-m4-aace-component-event-arguments.md) 的真实采用提交可得。UI-289 事件补验由本案执行。以 UI 主线中的完整文件名和实际提交核身份，避免误用同号桌面历史文件。Parser-021、027 按采用版本核对，不以 Parser-022、M5 全部完成、Windows 或 Aunix 实测为前置。

截至立案 `aace-dev@8472c2b47a`，七类对照、[UI-289](../../../auto-ui/docs/reports/plan-289.md) 及两条独立编译路径已有局部证据。早期 UI 与语言主线的 `chrono` 锁边不一致。1436 及 EOF 修复改变参考路径，不能把历史 539 项或抽样一致视为最终组合通过。只读其他仓，真实跨仓失败由对应仓修复交付。

## 5. 详细设计

1. 在计划 §9 和拟交 `docs/reports/plan-1454.md` 记录 auto-lang 两线、auto-parser、auto-ui、必要的 auto-web/auto-down 等提交、Cargo 锁、生成器源码与文法、工具摘要、配置及各模式预制身份。明确采用组合与回退组合，不手改锁避开失败。
2. 按 §6 逐项列出处、预期、结果和差异，拒绝错代、错误后保旧并复验。M4 只签研发线，不能将 Rust 参考或命令内自测记为宿主采用。对真实 IDE 和平台专属项按 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85) 交接。
3. 核 [遗留记录](KNOWN-DEBT-AND-RISKS.md)。AAC 1044 身份失配已移交 AACE。由基线维护方分支逐项核准 `contract-profile.tsv`、Design 59 和 AAC 路线图，保留 985 收据冻结段与反控。Web 缺历史对象交主线治理维护方。签收案负责验证和归责，不直接改摘要、减测试或纳入跨仓功能修复。
4. 实际触发里程碑时，对账上次批次覆盖与外部仓差异。通过后更新 Design 78、M4、M5、平台及版本路线、报告、复审和验收时间。失败时列出责任方与解除条件，不提前宣告 M4 完成。本案不切换产品、不合并研发线到产品线、不打标签。

### 规范增量

无新增或替换的模块契约。1454 按既有规范核验 1449～1453 与 UI 交付，变更限签收材料和路线状态。若发现契约错误，由相应维护方另案修订并交新版本。

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。所有命令按实际冻结提交的准备方法和预算执行，实际选项与输出目录记入 §9。

| 用例 | 同版重放及独立判据 | 验收 |
|---|---|---|
| V-01 | 从无缓存目录重建 1451 五文件包和角色样本。四个 Overlay、八个 Auto 配置与 Parser-021 指定的 SQL、YAML、pymini、tsmini、CSS、HTML、JSON、TOML 分开核。错包拒绝后回退重开。对照 M3 3104 键、67 项 Python 范围排除及未配对项，重放 1436、EOF trivia、`#![script]` 和跨文件来源差异 | AC-01 |
| V-02 | 重放 1452 七类、1453 编辑与持久恢复，核 CST、十列 AST、绑定、受检结果、增量诊断次序与位置，错代、损坏与恢复。不同输入或只核数量不能过关 | AC-01 |
| V-03 | 两模式各自冷建、热读、混件拒绝、显式回退。按 1449 V-03～06 重放 14、257、错误恢复、陷阱、1430 Counter 及 1446 spec；核实际后端、ABC 和执行。保留变慢项和未达目标，不把计时目标替代正确性 | AC-02 |
| V-04 | 真实 LSP 进程验未保存依赖、事件坏实参定位、修复清空、迟到拒收。AGE 经 1450 交件验 (7,7) → (12,5)、坏编辑保旧和旧代拒绝。组件编译并运行两条消息路径，核多载荷、条件顺序和一次求值。禁用生产方或换错身份须失败；另保留独立 RACE 对照 | AC-03 |
| V-05 | 对照两线 AAC 1044 的实际身份、Web 历史来源及上次批次原始归因。核篡改、删行、旧值拒绝和恢复。单列未修、排除、复验；不得由其他组通过覆盖失败 | AC-04 |

语言专树按 1449 §6 各模式独立准备，跑 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`、`cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-native` 和 1450～1453 的独立命令与进程反例。核 `cargo t auto-test-cases case-pilot`、适用的 `cargo t web-delivery-controls`。按 UI 三案 §6 设置真实生产工具及专用 target，运行 `cargo test --offline --locked -p auto-lsp --test m4_aace_diagnostics`（`M4_AACE_LSP=1`）、`cargo test --offline --locked -p age-ace-session --test m4_aace_checked_events`、`cargo test --offline --locked -p auto-ui-tools --features linux-x11 --test m4_aace_component_event_arguments` 及对应负控。以实际交付命令为准，缺用例、未启用或跳过不充通过。merge 对账最新收据，在 Spark 主检出按里程碑单实例执行 `cargo t all`，不得据主检出批次代签研发线。

## 7. 验收标准

- AC-01 · work · V-01、02 前端矩阵及恢复按冻结版本可重复，适用交点均有实测和拒绝反控。
- AC-02 · work · V-03 两种模式实际消费和回退通过，事件、形参及语义差分无未决的必验失败。
- AC-03 · work · V-04 三类宿主均由本轮 AACE 产生可追溯效果或拒绝，真实生产方缺失能被识别。
- AC-04 · work · V-05 分清两线覆盖与遗留项，必验项失败须修复后重放。未获裁定的失败不得自行豁免。
- AC-05 · review · 独立核版本组合、关键交点、源码与义务差额，重放错包、迟到及一次全新恢复。无遗漏、无降级、无未处理告警。
- AC-06 · merge · 冻结并集和里程碑回归结论可追溯，标明首败、范围、开放问题与责任。满足签收条件后才归档并更新里程碑。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。满足 §4 后从已核对的 `aace-dev` 显式建立 `plan-1454-dev`，专树 `~/.codex/worktrees/lang-1454/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1454`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [ ] T-01 · work · 接 §4 全部输入，在 §9 冻结跨仓版本、工具、清单和历史差额，先核恢复组合。V-01、05，AC-01、04。
- [ ] T-02 · work · 接 T-01，分别在 1451～1453 实际入口重放矩阵、七类语义与持久状态。V-01、02，AC-01。
- [ ] T-03 · work · 接 T-02，复建 1449 两模式与 1450 事件样本，重做差分、混件和回退。V-03，AC-02。
- [ ] T-04 · work · 接 T-03，联验 UI 三案实际入口，核基线、参考差额与未决项，整理签收清单。V-04、05，AC-03、04。
- [ ] T-05 · review · 接 T-04，独立重放交汇点并记录签收建议。AC-05。
- [ ] T-06 · merge · 接 T-05 通过，核冻结并集与主线里程碑批次，按分支归属交复审、报告和路线，归档并守卫清理。AC-06。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1454 r1 · outcome: pass · next: 待 §4 的语言和 UI 交件齐备后 work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

2026-12-24 · 排期复核。语言仓五案已归档。`aace-dev@80670887db` 包含 [1451 同版包](../reports/plan-1451.md) → [1450 受检事件](../reports/plan-1450.md) → [1449 两种 Gen1 模式](../reports/plan-1449.md) → [1453 增量恢复](../reports/plan-1453.md) → [1452 七类回放](../reports/plan-1452.md)。UI-289 已交工程诊断，UI-290、291 各自从 `auto-ui/master@808a8d9b` 建树，生产工具取自 `80670887db`。UI-291 的 UI 构建另用语言仓 `86254dedd7`，冻结时分别核准工具与构建依赖。两案已分别重放工程外样本，尚缺真实采用提交。当前 `drafting` 0/6，可整理输入，未执行冻结或联合验收。

**留给 V-01～04 复核。** [1452 报告](../reports/plan-1452.md) 中的 3104 键是语料清单，`verified=0`。区分生成前端和实际使用手写前端的 Gen1，逐项核别名、借用、插值及 `age-h0` 的覆盖差异。按 [1453 报告](../reports/plan-1453.md) 区分 1096 的冷建、Config 的适用性和可复用样本。最终版重建两种 Gen1，补验真实 LSP 事件诊断与修复清空，核 AGE 会话和组件发射运行。

[1450 批次](.last-batch-regression.json) 覆盖 Spark `master@b49e2b148c`，32 项通过、2 项失败、1 项不适用。AAC 1044 摘要和 Web 历史对象仍须由各自负责人处理，复验依据见 V-05。此批次未覆盖研发线，也不能代替最终组合的里程碑回归。

2026-12-25 · stage: work · PLAN-1454 r1 · outcome: executing · §4 前置齐备：语言仓 1449～1453 已归档，UI-290 `auto-ui/master@9e8b5db7`、UI-291 `e5e897d2`（修复 `5edaca1e`）已交付真实采用。开工核对机器无其他构建/测试进程。专树 `~/.codex/worktrees/lang-1454/auto-lang`（`plan-1454-dev`，基线 `aace-dev@80670887db`）；UI 消费侧同级只读组 `~/.codex/worktrees/lang-1454-ui/`（`auto-ui@5edaca1e` 脱离、`auto-lang@86254dedd7`、`auto-parser@c72274ca`、`auto-web@f5ea253`、`auto-down@c4c9e89`），与 UI-291 同法分开 UI 构建依赖和生产方；材料 `P=~/autostack/plan-artifacts/plan-1454`。当前 0/6，T-01 冻结中。

## 10. 待澄清事项

冻结负责人在 T-01 核所有实际采用提交。历史锁或回归未闭时向对应维护方提交最小差异与范围，记录重放条件；必验失败未关、跨仓范围未裁定时保持待签。
