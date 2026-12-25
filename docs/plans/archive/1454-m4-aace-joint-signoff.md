---
plan_id: PLAN-1454
status: archived
feature_name: "M4 · Spark 联合冻结、复验与签收"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-25
plan_revision: 3
priority: P1
depends_on: [PLAN-1449, PLAN-1450, PLAN-1451, PLAN-1452, PLAN-1453, auto-ui/PLAN-289, auto-ui/PLAN-290, auto-ui/PLAN-291]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 7
total_steps: 7
---

# [PLAN-1454] M4 · Spark 联合冻结、复验与签收

## 0. 变更摘要

**P1 · archived 7/7 · M4（Spark 研发线）已由 `M4-1454-C4`（`aace-dev@a62544e3e8`）联合签收归档。** 见[报告](../../reports/plan-1454.md)与[独立终审](../../reviews/plan-1454.md)。1455 主线合流已解锁。

**r3 有界修订（2026-12-25，采纳选项 1 裁定）。** r2 的 V-06 假定 1450 `component-selectday` 样本可被 1429/1451 锁定的生成 profile 接受；实测 8 个锁定 profile 均拒绝其手写 `aac` 专属写法（`type Cell {…}`、`child { onclick: … }`、`if` 表达式作实参），而手写通道在 AV 解释执行宿主中不可运行（最简 `fn main() int { return 1 }` 亦在 ~77 s 耗尽 20 亿步）。据此裁定收窄 V-06 至锁定 `age-component`/`age-package` profile 可接受的 AGE 组件写法；1450 `component-selectday` 样本仍由 1450 的 `m4-checked-events`（84/84）与 UI-291（10/10）验收；锁定 profile 为手写 `aac` 文法子集的差距登记为开放债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`。不改 auto-ui、锁定包、文法与 Gen1 生产方。

**r2 有界修订（2026-12-25）。** 复审发现 F-02：1440 的 `m4-project-check` 写死 `aac` profile 且不查事件实参，真实 LSP 的事件坏实参定位不成立（AC-03）。用户裁定选项 3，授权案内修复。§5 增 SD-01，§6 增 V-06，§7 增 AC-07，§8 增 T-04F。T-01～T-03 的结论不受影响；V-04 的「事件定位未达」由 V-06 取代。范围仍限 auto-lang 研发线，不改 auto-ui、锁定包、文法与 Gen1 生产方。

**V-05 交接（2026-12-25）。** [1456](1456-m4-aace-baseline-reconciliation.md) 已归档，C2 在两线复验 AAC 1044 通过。Web 仍为 18/19，历史对象缺失由主线治理方跟进。保留 §9 原始冻结记录、首败与复验结论。[1457～1459](../../design/strategy/v06-m5-delivery-roadmap.md#migrate) 仅在各自专树开发，不计入本案签收或前置。

**后续交接。** 签收通过并归档后，[1455 · M4 主线合流计划](../1455-m4-aace-mainline-integration.md) 取用本案已核的跨仓版本、差额、恢复清单和签收结论。合流另行复审验收，不改变本案前置条件、交付范围或签收标准。

## 1. 目标

交一份能由另一位复审者独立复建的版本清单与签收结论。明确真实采用、适用范围、保留实现、未验项及 M5、M8.5 的交接。

## 2. 架构方案

冻结一种实际组合，按生产方 → 语言检查 → 宿主效果 → 失败恢复验证，各案旧记录用于对照。复核 M3/M3.5 产品输入与研发线差额。任一必要生产方变化时更新组合标识，保留首败并重跑受影响交点。

## 3. 技术栈

Spark Linux ARM64、两种 Gen1 制备模式、手写与生成 Auto、RACE 对照、AGE、原生组件和真实 LSP 进程。使用各仓同级隔离检出和显式工具身份。

## 4. 需求分析与背景调查

[Design 78 §2.3](../../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../../specs/overview.md)

以 [M4 出口](../../design/strategy/v06-m4-delivery-roadmap.md#exit)、[Design 78](../../design/78-v06-aace-and-product-architecture.md#platform-scope)、[M3/M3.5 基线](../../design/strategy/v06-m3-m35-execution.md#joint-tag)、[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) 与 [1432](../../reports/plan-1432.md) 为依据。[1449](1449-m4-aace-gen1-build-modes.md)、[1450](1450-m4-aace-checked-event-export.md)、[1451](1451-m4-aace-generator-relock.md)、[1452](1452-m4-aace-generated-replay.md)、[1453](1453-m4-aace-generated-incremental.md) 均已复审合入。实施前须确认 [UI-289 · LSP](../../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md)、[UI-290](../../../../auto-ui/docs/plans/archive/290-m4-aace-age-checked-events.md)、[UI-291](../../../../auto-ui/docs/plans/archive/291-m4-aace-component-event-arguments.md) 的真实采用提交可得。UI-289 事件补验由本案执行。以 UI 主线中的完整文件名和实际提交核身份，避免误用同号桌面历史文件。Parser-021、027 按采用版本核对，不以 Parser-022、M5 全部完成、Windows 或 Aunix 实测为前置。

截至立案 `aace-dev@8472c2b47a`，七类对照、[UI-289](../../../../auto-ui/docs/reports/plan-289.md) 及两条独立编译路径已有局部证据。早期 UI 与语言主线的 `chrono` 锁边不一致。1436 及 EOF 修复改变参考路径，不能把历史 539 项或抽样一致视为最终组合通过。只读其他仓，真实跨仓失败由对应仓修复交付。

## 5. 详细设计

1. 在计划 §9 和拟交 `docs/reports/plan-1454.md` 记录 auto-lang 两线、auto-parser、auto-ui、必要的 auto-web/auto-down 等提交、Cargo 锁、生成器源码与文法、工具摘要、配置及各模式预制身份。明确采用组合与回退组合，不手改锁避开失败。
2. 按 §6 逐项列出处、预期、结果和差异，拒绝错代、错误后保旧并复验。M4 只签研发线，不能将 Rust 参考或命令内自测记为宿主采用。对真实 IDE 和平台专属项按 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85) 交接。
3. 核 [遗留记录](../KNOWN-DEBT-AND-RISKS.md)。AAC 1044 身份失配已移交 AACE。由基线维护方分支逐项核准 `contract-profile.tsv`、Design 59 和 AAC 路线图，保留 985 收据冻结段与反控。Web 缺历史对象交主线治理维护方。签收案负责验证和归责，不直接改摘要、减测试或纳入跨仓功能修复。
4. 实际触发里程碑时，对账上次批次覆盖与外部仓差异。通过后更新 Design 78、M4、M5、平台及版本路线、报告、复审和验收时间。失败时列出责任方与解除条件，不提前宣告 M4 完成。本案不切换产品、不合并研发线到产品线、不打标签。
5. **F-02 案内修复（r2）。** 用户 2026-12-25 裁定选项 3 授权。`m4-project-check` 按请求 `config` 绑定 1429 锁定 profile，并为组件配置补上事件实参类型检查，见 SD-01。只在专树 `plan-1454-dev` 修改，不改 auto-ui、锁定包、文法和 Gen1 生产方。根因两条：节点级处理器规则 `age-on-widget-handler` 只属于 `age-component`、`age-package`，`aac` 包下组件源只得错位语法诊断（约 24 s）或 30 s `ExecutionWall`；`project_check` 止于绑定与类型推断，1430/1450 的共享实参类型门未接入。auto-lsp 对 `config` 不透明透传，宿主无需改动。

### 规范增量

**SD-01 · `m4-project-check` 配置集与事件实参检查**（修订 1440/1431 契约）· 源码 `tests/aac-syntax/examples/m4-project-check.rs`、`aac/driver/project_check.at`、`aac/source/project_diagnostics.at`、`aac/source/check_response.at`、`aac/hir/checked_event.at`，指南 `docs/guides/m4-project-check.md`。验收 AC-03、AC-07。

| 项 | 修复前 | 修复后 |
|---|---|---|
| 配置绑定 | 生成包写死 `aac` profile，任意 `config` 令牌都被接受并回传 | `prepare --config <标识>` 按 1429 锁定 profile 建包：`rules-v1`→`aac`、`rules-age-component-v1`→`age-component`、`rules-age-package-v1`→`age-package`。`MANIFEST` 增 `config` 行，缺行为 `rules-v1` |
| 不适用配置 | 组件源交 `aac` 包：错位语法诊断约 24 s，或 30 s `ExecutionWall` 且无诊断 | 请求 `config` 与生成包不符，或不是上表标识时，在物化快照前以 `rejected` 具名拒绝（`config-mismatch`、`config-unknown`，退出码 2），不运行检查 |
| 检查深度 | 严格读、绑定、类型推断之后即发布，不查事件实参 | 其后对全部节点运行共享事件程序门与逐条发送的实参类型检查（与 1430/1450 同一入口，不另建类型表）。每条拒绝成为一行，定位到作者实参自身的字节区间；结果行 `CHECK event <n>`，代码 `source.type-mismatch`、`source.age.*` |
| 兼容 | — | `rules-v1` 的帧格式、退出码、接收规则与既有用例不变。源码闭包变化，旧准备目录须重新 `prepare`。**范围边界（r3）**：组件事件检查覆盖 1429/1451 锁定 `age-component` 与 `age-package` profile 可接受的 AGE 组件写法；仅 Gen1 手写 `aac` 文法接受的写法（组件旁的 `type` 记录声明、`child { onclick: … }`、`if` 表达式作发送实参）继续由 1450 `m4-checked-events` 验收，缺口登记为 `D-M4-1454-LOCKED-PROFILE-SUBSET` |

设计取舍：按标识绑定并具名拒绝，而不在一个进程内按源码自动猜 profile，是为了让「用了哪套文法」始终是显式、可复核的事实；定位到实参区间而非整条发送，沿用共享门的作者区间约定。

r1 原记「无契约变更」自 r2 起由本条取代；其余交付面仍按既有规范核验。

## 6. 测试设计

V-01～03 已通过；V-04 的 F-02 由 T-04F 修复后经 V-06 复验，V-05 的 Web 历史项仍未闭合，分组合记录见 §9。只在 Spark Linux ARM64 验收。所有命令按实际冻结提交的准备方法和预算执行，实际选项与输出目录记入 §9。

| 用例 | 同版重放及独立判据 | 验收 |
|---|---|---|
| V-01 | 从无缓存目录重建 1451 五文件包和角色样本。四个 Overlay、八个 Auto 配置与 Parser-021 指定的 SQL、YAML、pymini、tsmini、CSS、HTML、JSON、TOML 分开核。错包拒绝后回退重开。对照 M3 3104 键、67 项 Python 范围排除及未配对项，重放 1436、EOF trivia、`#![script]` 和跨文件来源差异 | AC-01 |
| V-02 | 重放 1452 七类、1453 编辑与持久恢复，核 CST、十列 AST、绑定、受检结果、增量诊断次序与位置，错代、损坏与恢复。不同输入或只核数量不能过关 | AC-01 |
| V-03 | 两模式各自冷建、热读、混件拒绝、显式回退。按 1449 V-03～06 重放 14、257、错误恢复、陷阱、1430 Counter 及 1446 spec；核实际后端、ABC 和执行。保留变慢项和未达目标，不把计时目标替代正确性 | AC-02 |
| V-04 | 真实 LSP 进程验未保存依赖、事件坏实参定位、修复清空、迟到拒收。AGE 经 1450 交件验 (7,7) → (12,5)、坏编辑保旧和旧代拒绝。组件编译并运行两条消息路径，核多载荷、条件顺序和一次求值。禁用生产方或换错身份须失败；另保留独立 RACE 对照 | AC-03 |
| V-05 | 对照两线 AAC 1044 的实际身份、Web 历史来源及上次批次原始归因。核篡改、删行、旧值拒绝和恢复。单列未修、排除、复验；不得由其他组通过覆盖失败 | AC-04 |
| V-06 | 三种配置（`rules-v1`、`rules-age-component-v1`、`rules-age-package-v1`）各自 `prepare`。**定位**：锁定 `age-component` profile 可接受的 `SelectDay(str, int)` 组件样本在未保存编辑下对调 `.SelectDay(.s, .d)` → `.SelectDay(.d, .s)`，期望 `source.type-mismatch` 落在两处类型不符的作者实参自身区间（期望区间由测试/探针独立从文本计算），修复后清空为 `publish`。**同类反例**：未知消息（处理器报 `source.age.msg-unknown`、发送报 `source.age.component-event`）、实参数量不符（`source.age.component-event` 定位在实参）、处理器形参类型不符（`source.age.handler-parameter-type` 定位在注解），均定位且无重复拒绝。**拒绝**：`config-unknown`、`config-mismatch` 均在物化前 `rejected`（退出码 2）且不运行检查；`rules-v1` 包交组件源不得被读成空结果 `ok publish`。**计时**：组件配置单次检查在 LSP 默认 15 s 预算内，每条新增永久用例 `≤ 10.000 s`。**真实进程**：`auto-lsp` 以 `AUTO_LSP_M4_PROJECT_CHECK_CONFIG=rules-age-component-v1` 重放 `P/scripts/lsp_event_probe_r3.py`（未保存坏编辑 → 定位 `source.type-mismatch` → 修复清空 `[]`、磁盘未改、私有快照清理） | AC-03、AC-07 |

语言专树按 1449 §6 各模式独立准备，跑 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`、`cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-native` 和 1450～1453 的独立命令与进程反例。核 `cargo t auto-test-cases case-pilot`、适用的 `cargo t web-delivery-controls`。按 UI 三案 §6 设置真实生产工具及专用 target，运行 `cargo test --offline --locked -p auto-lsp --test m4_aace_diagnostics`（`M4_AACE_LSP=1`）、`cargo test --offline --locked -p age-ace-session --test m4_aace_checked_events`、`cargo test --offline --locked -p auto-ui-tools --features linux-x11 --test m4_aace_component_event_arguments` 及对应负控。以实际交付命令为准，缺用例、未启用或跳过不充通过。merge 对账最新收据，在 Spark 主检出按里程碑单实例执行 `cargo t all`，不得据主检出批次代签研发线。

## 7. 验收标准

- AC-01 · work · V-01、02 前端矩阵及恢复按冻结版本可重复，适用交点均有实测和拒绝反控。
- AC-02 · work · V-03 两种模式实际消费和回退通过，事件、形参及语义差分无未决的必验失败。
- AC-03 · work · V-04 三类宿主均由本轮 AACE 产生可追溯效果或拒绝，真实生产方缺失能被识别；事件坏实参定位与修复清空以 V-06 为准。
- AC-04 · work · V-05 分清两线覆盖与遗留项，必验项失败须修复后重放。未获裁定的失败不得自行豁免。
- AC-05 · review · 独立核版本组合、关键交点、源码与义务差额，重放错包、迟到及一次全新恢复。无遗漏、无降级、无未处理告警。
- AC-06 · merge · 冻结并集和里程碑回归结论可追溯，标明首败、范围、开放问题与责任。满足签收条件后才归档并更新里程碑。
- AC-07 · work · SD-01 成立：配置按标识绑定，不适用配置在物化前具名拒绝，组件配置的事件实参拒绝定位到实参区间，`rules-v1` 既有行为不变。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。满足 §4 后从已核对的 `aace-dev` 显式建立 `plan-1454-dev`，专树 `~/.codex/worktrees/lang-1454/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1454`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [x] T-01 · work · 接 §4 全部输入，在 §9 冻结跨仓版本、工具、清单和历史差额，先核恢复组合。V-01、05，AC-01、04。
- [x] T-02 · work · 接 T-01，分别在 1451～1453 实际入口重放矩阵、七类语义与持久状态。V-01、02，AC-01。
- [x] T-03 · work · 接 T-02，复建 1449 两模式与 1450 事件样本，重做差分、混件和回退。V-03，AC-02。
- [x] T-04 · work · 接 T-03，联验 UI 三案实际入口，核基线、参考差额与未决项，整理签收清单。V-04、05，AC-03、04。
- [x] T-04F · work · 接 T-04，按 SD-01 修复 F-02。专树 `plan-1454-dev`（基线 `aace-dev@aabbd5ee3e`），改 `m4-project-check.rs`、`aac/driver/project_check.at`、`aac/source/project_diagnostics.at`、`aac/source/check_response.at`、`aac/hir/checked_event.at`、`aac/semantics/domains/domains.at`、`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 与指南/规范，新增永久用例；重新 `prepare` 后重放 V-06、UI-289 `m4_aace_diagnostics` 与 V-04 三入口。V-06、04，AC-03、07。
- [x] T-05 · review · 接 T-04、T-04F，独立重放交汇点（含 SD-01 聚焦复审）并记录签收建议。AC-05、07。
- [x] T-06 · merge · 接 T-05 通过，核冻结并集与主线里程碑批次，按分支归属交复审、报告和路线，归档并守卫清理。AC-06。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1454 r1 · outcome: pass · next: 待 §4 的语言和 UI 交件齐备后 work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

2026-12-24 · 排期复核。语言仓五案已归档。`aace-dev@80670887db` 包含 [1451 同版包](../../reports/plan-1451.md) → [1450 受检事件](../../reports/plan-1450.md) → [1449 两种 Gen1 模式](../../reports/plan-1449.md) → [1453 增量恢复](../../reports/plan-1453.md) → [1452 七类回放](../../reports/plan-1452.md)。UI-289 已交工程诊断，UI-290、291 各自从 `auto-ui/master@808a8d9b` 建树，生产工具取自 `80670887db`。UI-291 的 UI 构建另用语言仓 `86254dedd7`，冻结时分别核准工具与构建依赖。两案已分别重放工程外样本，尚缺真实采用提交。当前 `drafting` 0/6，可整理输入，未执行冻结或联合验收。

**留给 V-01～04 复核。** [1452 报告](../../reports/plan-1452.md) 中的 3104 键是语料清单，`verified=0`。区分生成前端和实际使用手写前端的 Gen1，逐项核别名、借用、插值及 `age-h0` 的覆盖差异。按 [1453 报告](../../reports/plan-1453.md) 区分 1096 的冷建、Config 的适用性和可复用样本。最终版重建两种 Gen1，补验真实 LSP 事件诊断与修复清空，核 AGE 会话和组件发射运行。

[1450 批次](../.last-batch-regression.json) 覆盖 Spark `master@b49e2b148c`，32 项通过、2 项失败、1 项不适用。AAC 1044 摘要和 Web 历史对象仍须由各自负责人处理，复验依据见 V-05。此批次未覆盖研发线，也不能代替最终组合的里程碑回归。

2026-12-25 · stage: work · PLAN-1454 r1 · outcome: executing · §4 前置齐备：语言仓 1449～1453 已归档，UI-290 `auto-ui/master@9e8b5db7`、UI-291 `e5e897d2`（修复 `5edaca1e`）已交付真实采用。开工核对机器无其他构建/测试进程。专树 `~/.codex/worktrees/lang-1454/auto-lang`（`plan-1454-dev`，基线 `aace-dev@80670887db`）；UI 消费侧同级只读组 `~/.codex/worktrees/lang-1454-ui/`（`auto-ui@5edaca1e` 脱离、`auto-lang@86254dedd7`、`auto-parser@c72274ca`、`auto-web@f5ea253`、`auto-down@c4c9e89`），与 UI-291 同法分开 UI 构建依赖和生产方；材料 `P=~/autostack/plan-artifacts/plan-1454`。当前 0/6，T-01 冻结中。

2026-12-25 · stage: work · PLAN-1454 r1 · outcome: executing（T-01、T-02 完成；T-03、T-04 已实跑但有未决必验项，`current_step` 2/6）· 组合标识 `M4-1454-C1`。Spark Linux ARM64，`rustc 1.100.1`；开工与各并集前核对全机无他人构建/测试。材料 `P=~/autostack/plan-artifacts/plan-1454`，脚本 `P/scripts/`，日志 `P/logs/`（`_timing.txt` 记每条命令墙钟）。

**冻结清单（C1）。** 生产方 `auto-lang` 专树 `~/.codex/worktrees/lang-1454/auto-lang`（`plan-1454-dev`，基线 `aace-dev@80670887db`，`Cargo.lock` SHA-256 `bf2ed355…3de4`，文法 `auto-source.at` `f5d5b424…a988` 与 1451 锁一致）；UI 消费侧只读组 `~/.codex/worktrees/lang-1454-ui/`：`auto-ui@5edaca1e`（UI-291 实现 `e5e897d2` 加修复；含 UI-290 `9e8b5db7`、UI-289 实现 `a6e04fd2` 加修复 `8955882e`；`auto-ui/master@12ea1bc7` 之后仅文档，`Cargo.lock` `6f07ec9c…3894`）、UI 构建依赖 `auto-lang@86254dedd7`、`auto-parser@c72274ca`、`auto-web@f5ea253`、`auto-down@c4c9e89`；各树零符号链接。主线簿记 `master@76b1f7ab67`。工具：release 制备器、Bridge、Worker、运行库摘要见 `P/freeze/freeze.md`；`auto-parser` CLI 按指南 §3 构建（`--locked` 先因缺 `rustix` 一行退出 101，留档后 `--offline`，锁已还原，树干净）。Gen1：包指纹 `7582693d…6476`，`debug` 编译器 `5ddb60c6…6ac8`（省略 `--mode` 同键命中）、`release` `15593623…acde`（与 1452 一致）、对照 `baseline-a2r` `6d4dbd70…1a2c`（`comparison_only=true`）。回退组合：同版上一良品目录（`debug`/`release` 各自独立缓存键），未手改任何锁。Parser-021、027 按采用版本核对，不以 Parser-022、M5、Windows/Aunix 为前置。

**V-01（AC-01，T-01/T-02）通过。** 从无缓存目录以 `c72274c` 重建八配置与六角色样本各两次（角色输入按 [1429 报告](../../reports/plan-1429.md) §4 复建）：28/28 与锁定夹具逐字节一致，`--check --json` 8/8。`prepare-m4-profile --bundle` 装配 8/8 `source=external`；拒绝并复验：既有目录（摘要不变）、CRLF 追加（`CRLF byte drift`）、换模块（字节漂移）、缺件（`missing required module(s)`）、1451 重锁前的旧锁整包 scalar/auto（`SHA-256 drift`）均退出 1 且无输出目录，恢复原字节后向新目录发布且与首次发布逐字节相同。`m4::generated_profiles`（`M4_EXTERNAL_ASSEMBLED_ROOT`）25/25，`m4::generator_relock` 2/2，`m4::domain_rows` 12/12。语料清单重建 47 文件 / 821 例 / 3104 键 / 69 无配对，`scope_excluded=67`（Python 范围）、`declared_skip=281`、`unexecuted=2752`，与 M3 基数一致。`#![script]` 与 auto 区分例、EOF 空区间、1432 四类归一后行差 0 均在上述组内复现。

**V-02（AC-01，T-02）通过。** 预制备 32 个回放包（八配置 × 生成/手写 × 两类）后 `m4::consumer_replay` 16/16，`m4::incremental` 17/17，`session_restore` 12/12 加 `store` 12/12，`m5-frontend-cache` 23/23（`auto`/`auto-plain`）。七类回放表按实记录：普通函数、Config、增量为三端零差；别名、借用、插值、AGE 的 CST 归一后行差 0，但“生成前端完整语义管线”对别名/借用/插值仍**未验**（Gen1 编译入口仍注册手写 `aac` 前端），手写无 `age-h0` 配置表——沿用 1452 的具名未验，未由其他组覆盖。

**V-03（AC-02，T-03）两模式通过，另见 F-01。** `debug`/`release`：`spark_gen1` 5/5（互换件首拒 `Gen1 manifest backend direct-ac does not match release mode a2r` 与反向均捕获）、`spec_param_hir` 4/4、`m4::checked_events` 12/12、1450 `verify_external.py` 84/84、gen1 单元 27/27。混件：`release` 目录换入 `debug` 清单以 `producer-entry-mismatch` 退出 3；缺目录以 `producer-manifest-missing` 退出 3。**首败**：首轮 `spark_gen1` 两模式各 4 红，`gen1.link / PREPARATION_REQUIRED: ACE_LINUX_ELF_LINKER is unset`，属本次环境缺项，日志保留（`t03-*-spark-gen1-FIRST-RED-no-linker.log`），补 `ACE_LINUX_ELF_LINKER` 后复绿；另两项 `spark_gen1`、`spec_param_hir` 需 `--features spark-integration`，未带时 Cargo 退出 101，非产品失败。计时目标沿用 1449：无变命中达标，`debug` 冷建与单编辑未达目标，不以计时替代正确性。

**F-01（Medium，未决，影响 AC-02、AC-03）。** SD-01（1449）规定 `baseline-a2r` “不被正常消费者接纳”，`m4_checked_events` 须核 v3 与公开模式。库内 `m4_checked_events::admit_at` 实现了该检查，但宿主实际调用的外部命令 `tests/aac-syntax/examples/m4-checked-events.rs`（M4CE/1）的 `load_producer` 只读 `compile.manifest` 前两行与可执行件摘要。实测：`prepare --gen1 <baseline>` 退出 0 并写出身份；`verify_external.py --gen1 <baseline>` 84/84；把清单换成旧两行并删收据、工具清单后同样 84/84；把 baseline 目录连同其身份交给真实宿主，UI-290 `m4_aace_checked_events` 10/10、UI-291 `m4_aace_component_event_arguments` 10/10 全过。即 AGE 与组件宿主无法识别对照包或旧清单冒充的生产方（错身份 `identity/wrong-compiler`、禁用生产方、换模式目录均正确拒绝）。责任：1449/1450 交付面（AACE 研发线，`m4-checked-events` 外部入口）。解除条件：外部入口经共享准入拒绝 `baseline-a2r` 与非 v3 清单并有永久反例；更新组合标识后在受影响交点重放 1450 外部矩阵与 UI-290、291。

**V-04（AC-03，T-04）三入口通过，事件定位未达，另见 F-02。** 本轮生成包身份 `4361eaf3…23e4`。真实 `auto-lsp` 进程 `m4_aace_diagnostics` 10/10（整组 9.00 s；逐例最大 `unsaved_dependency_and_repair` 8.68 s、`same_version_reopen` 8.43 s、`utf16_crlf_emoji` 4.32 s、`injected_failures` 4.29 s，均 ≤10 s）。UI-290 启用 10/10（逐例最大 6.39 s）；UI-291 启用 10/10（逐例最大 5.86 s，`v02` 真实 `rustc` 编译运行）。未启用时三套各自通过并报告跳过；`age-ace-session` 整包、`auto-ui-compiler --lib` 1228、`auto-ui-dialect --lib` 89 通过；`auto-lsp` 整包仅既有两处 Windows 路径断言（lib 23/25）与 Linux 上的 Windows 专用宿主例，与 UI-289 记录一致。负控：错身份、缺工具、禁用生产方均失败且不回退。**F-02（Medium，未决，影响 AC-03）。** 真实 LSP 的事件坏实参定位不成立：`m4-project-check` 的 `rules-v1` 对组件源不适用。节点级箭头处理器形式（1450 组件样本与 UI-291 样本所用）下，5 行文件返回 9 条错位语法诊断并耗时 24.2 s，再加 `view` 即 `M4PC/1 failed check-error`、`av-resource ExecutionWall`（30.6 s），无诊断；AGE Counter 样本（`on {}` 形式）13.1 s，已逼近 LSP 默认 15 s 预算。责任：1440/1431（`m4-project-check` 配置集）会同 1429 的配置适用性。解除条件：诊断后端提供适用于组件源的配置或对不适用的配置快速具名拒绝；之后在真实 LSP 进程重放未保存坏实参定位与修复清空。探针 `P/scripts/lsp_event_probe.py`、最小复现 `P/inputs/f02/`。

**V-05（AC-04，T-01/T-04）首验完成，待 1456 落地后复验。** 主线 `master@76b1f7ab67`：`auto-test-cases case-pilot` 37/44（7 红，首因 `profile.identity.design59` 钉 `1345DE82F8F2A4FF`，实际 `e4ff16ca…`），`web-delivery-controls` 18/19（`git show e45399a63…` 退出 128；`e45399a633a1d…` 在 auto-lang、auto-web、auto-man、auto-down、auto-os、auto-os-config 六仓均无此对象）。研发线 `aace-dev@80670887db`：37/43（6 红，首因 `profile.identity.roadmap` 钉 `788A30D4072F37B0`，实际 `ec482bcc…`；Design 59 在该线一致）。逐文件核对：主线 Design 59 与 AAC 路线图两处失配，研发线路线图一处失配，与 [1456](1456-m4-aace-baseline-reconciliation.md) 的登记一致；该案已交 P1、D1 修复待复审合入，本案不代改摘要。篡改、删行、旧值拒绝与恢复由 `aac_baseline.rs` 既有反控承担，须在 1456 落地后于两线重放。Web 历史对象仍归治理维护方。不得由其他组通过覆盖这些失败。

**固定组并集（T-04）。** 冻结研发线 `aace-dev@80670887db`，`AAC1053_GEN1_DIR=$P/gen1/release`：`ace-aac` 28/0、`ace-aac-frontend` 148/3（既有 ignore）、`ace-aac-incremental` 41/0、`ace-semantics` 307/0、`ace-lowering` 12/0、`ace-spark-av` 4/0、`ace-spark-a2r` 19/0、`auto-ace-config` 1/0、`ace-aac-gen1` 53/13（既有 Windows/手工 ignore）、`ace-aac-host` 15/0、`ace-aac-bridge` 11/0，`gate_passed=true`，`source_state == prepared_source_state == 55115e0874bf…34d`（与 1452 冻结一致），`not_run=[]`；准备 16.6 s，driver 230.1 s。`ace-native` 固定组准备仍因既有工具工件缺口失败，按 1448/1449 口径直跑等价 Spark 子集：lib 57 通过 / 2 ignored、object 5/5、elf 3 通过 / 7 ignored、runtime 12 ignored；`spark_hosted` 2/2。未执行：里程碑 `cargo t all`（归 T-06）、Windows/Aunix。

**1456 落地交接（2026-12-25，由 1456 写入）。** 两线均已快进落地：主线 `master@802916714b`（修复提交 `2a73289e1f`，重绑 Design 59 → `E4FF16CA7A1D0DDE`、AAC 路线 → `31CBADF9B3659172`），研发线 `aace-dev@a6e6c78749`（只重绑 AAC 路线 → `EC482BCCD7D5BA0D`）。两线 `cargo t auto-test-cases case-pilot` 各 45/45，独立复审 `pass`，见[报告](../../reports/plan-1456.md)。请按原冻结点重冻实际组合，重跑 V-05 与受影响交点；F-01、F-02 与 Web 对象不在 1456。

**签收结论（本阶段）。** AC-01 达成；AC-02、AC-03 因 F-01、F-02 未达成；AC-04 待 1456 合入后两线复验。按 §5 第 4 条不宣告 M4 完成，保持 `executing`，不归档、不更新里程碑。

2026-12-25 · stage: review · PLAN-1454 r1 · review_scope: internal · outcome: **needs_fix** · [独立复审](../../reviews/plan-1454.md)。独立上下文复审子代理在冻结组合 `M4-1454-C1`（`plan-1454-dev@80670887db`，`auto-ui@5edaca1e`）上重放：身份全部一致；错包、混件、迟到拒收（84/84）、真实 LSP 10/10（9.01 s）、全新恢复（新缓存目录重建 `release` 得同一编译器摘要）均确认。F-01、F-02 复现成立：baseline 目录与两行清单在 UI-290、UI-291 各 10/10，换身份以 `wrong-compiler` 拒绝；组件源 24.3 s 错位诊断、带 `view` 30.7 s `ExecutionWall`。研发线 `case-pilot` 37/43 首因为路线图摘要。新增观察 R-01：`release --cold` 重建的编译器摘要与冻结件不同（`rustc_args` 不含增量参数），恢复配方应写为新目录非冷建。next: F-01、F-02 由责任案修复，1456 合入后复验 V-05，随后在新组合上重跑受影响交点并交 final 复审；保持 `executing`，不归档。

2026-12-25 · stage: work · PLAN-1454 r1 · V-05 复验（组合更新为 `M4-1454-C2`：主线 `master@aa3e53a7c3`，研发线 `aace-dev@a6e6c78749`，1456 的 P1、D1 已落地；本案专树已快进到 `a6e6c78749`，仅基线表与测试文件变化，Gen1 源码闭包指纹不变）。`cargo t auto-test-cases case-pilot` 主线 PASS（8.1 s）、研发线 PASS（7.9 s），首验的 7 红、6 红均消除；篡改、删行、旧值拒绝与恢复的反控随 1456 新增用例在两线通过。`web-delivery-controls` 仍 18/19，`e45399a63…` 对象缺失未变，归主线治理方，不由本案处理。AC-04 的基线部分达成，Web 历史项单列未闭。

2026-12-25 · stage: work · PLAN-1454 r1 · 有界修复 1 · outcome: executing（3/6）· 组合更新为 `M4-1454-C3`：研发线基线 `aace-dev@a6e6c78749` 加本案修复提交，主线 `master@aa3e53a7c3`，UI 侧不变。

**授权说明（本案负责人的解释，可被否决）。** 两次向用户询问修复处置均未获答复。按 auto-plan-goal 的既定流程（`needs_fix` 后进入 work 有界修复，至多三轮），且 §5 禁止的是改摘要、减测试与纳入跨仓功能修复，F-01 属本仓内让代码回到既有 SD-01 的有界修复，故在案内修复。F-02 不属有界修复，未改，见下。

**F-01 已关闭。** 修复提交 `aabbd5ee3e`（`plan-1454-dev`，未合入）：`m4_checked_events` 新增公开入口 `admit_producer_entry`，外部命令 `m4-checked-events` 的 `load_producer` 在原有检查后调用它，非 v3 或非公开模式以 `producer-manifest-refused` 退出 3；`prepare` 与 `check` 两条路径共用，无旁路。永久反例 `producer_refuses_baseline_and_non_v3_manifests`（旧两行、`baseline-a2r`、路径与模式不符、公开 `release` 准入对照），原篡改/缺失用例保留。实测：`prepare --gen1 <baseline>` 退出 3；UI-290 以 baseline 为生产方 9 例失败于 `producer-manifest-refused`，UI-291 8 例失败；回放 UI-290 10/10、UI-291 10/10（公开 `debug`），1450 外部矩阵 `debug`、`release` 各 84/84，`m4::checked_events` 两模式各 12/12。指南 `docs/guides/m4-checked-events.md` 同步。[聚焦复审](../../reviews/plan-1454.md)由另一独立上下文复审者确认四项全部成立，并自备“`debug` 目录改 `mode=release`”对照触发路径/后端拒绝。AC-02 随之达成。

**F-02 未修，定性收窄。** 进一步实测：即便用诊断后端支持的 `on {}` 形式，错实参数量、未知消息、类型不符的实参也只报参数 `n` 的 `bind.unresolved`（如 `93..94`），类型不符的实参直接撞 30 s 执行墙。即 `m4-project-check` 的检查止于绑定阶段，不做事件实参类型检查，且其锁定的 `aac` 配置不含组件源。补齐需要 1440/1431 的设计变更（配置集与检查深度），不在本案修复。AC-03 的“事件坏实参定位”仍未达成。责任与解除条件见遗留台账 `D-M4-1454-LSP-COMPONENT-CONFIG`。

**当前结论。** AC-01、AC-02、AC-04（基线部分）达成；AC-03 因 F-02 未达成；AC-06 的里程碑批次未触发。保持 `executing`，不归档、不更新里程碑；修复提交随 T-06 一并落地 `aace-dev`。

2026-12-25 · stage: work · PLAN-1454 r1 · 增量落地 · F-01 修复 `aabbd5ee3e` 经绑定提交的聚焦复审与消费者重放后，严格 fast-forward 合入 `aace-dev`（`a6e6c78749` → `aabbd5ee3e`）。计划整体保持 `executing` 3/6：AC-03 因 F-02 未达成，final 复审与里程碑批次未做。F-02 的处置（豁免并签收，或等 1440/1431 责任方修复，或授权案内修复）已四次提请用户裁定，均未获答复；按 §7“未获裁定的失败不得自行豁免”，本案不归档、不宣告 M4 完成。专树与材料在途保留。

2026-12-25 · stage: new · PLAN-1454 r2 · outcome: pass · next: work / T-04F。用户裁定 F-02 选项 3，授权案内修复，计划保持 `executing` 3/7。调查结论（只读，未实施）：`m4-project-check` 以 `fixture_profile_files("aac")` 建包，而文法把 `age-on-widget-handler` 限定于 `age-component`、`age-package`；`aac/driver/project_check.at` 写死 `profile="aac"` 并声明不提供受检事件检查；共享的实参类型门在 `aac/hir/checked_event.at`。auto-lsp 的 `config` 为不透明透传，修复不动 auto-ui。本次未运行 §6；T-04 的 V-04「事件定位未达」记录作废，由 V-06 取代。遗留台账 `D-M4-1454-LSP-COMPONENT-CONFIG` 在修复落地时关闭。本修订叠在 `master@cc0bf62a64`（文档同步）之上。

2026-12-25 · stage: work · PLAN-1454 r2 · T-04F 进行中 · V-06 未达成，提请裁定。SD-01 的一部分已实施（未提交，`plan-1454-dev`）：`m4-project-check` 的配置表与 MANIFEST `config` 行、物化前的 `config-unknown`/`config-mismatch` 拒绝、`AAC1440_PROFILE` 透传、`project_check` 的声明事件门与逐条发送实参类型检查（行定位在出错实参，`CHECK event <n>`，`source.age.*`）。实测：`config-unknown`、`config-mismatch` 0.0 s；三个配置可准备（16–21 s）；锁定 profile 能接受的 AGE 上，未声明消息与实参类型不符得到定位行（1.5–5.6 s），`rules-v1` 行为不变。

**V-06 所依据的前提不成立（实测）。** r2 的 V-06 要求 1450 的 `component-selectday` 样本经项目检查得到事件行。① 该样本对 8 个锁定生成 profile 逐个实测：无一接受——`type Cell {…}` 记录声明、`child { onclick: … }`、`if` 表达式作实参均报语法错误；`age-h0` 13.8 s 返回 4 条语法行，其余 7 个在解析的错误恢复上撞 30 s 执行墙。② 该样本在 1450 中是由 Gen1 的手写 `aac` 文法接受的，与锁定的生成 profile 同名不同物。③ 手写通道无法用于 1440 宿主：同一宿主解释执行下，连 `fn main() int { return 1 }` 也在约 77 s 内耗尽 20 亿步（`InstrSteps`）仍未完成（同一闭包在测试夹具的原生可执行文件中为 17 ms）。期间一次把 `max_frames` 提到 `1<<16`、把墙放宽到 240 s 的探测仅用于定位，均已还原，不在改动内。

**待裁定。** 收窄 V-06（事件门只对锁定组件 profile 能接受的 AGE 写法负责，样本仍由 1450 的工具验收，并记一条“锁定生成 profile 是手写 `aac` 文法的子集”的债务）、扩充锁定文法（1429 级新工作，另立计划）、或放弃 F-02 修复。未获裁定前按现有文本推进与裁定无关的部分，不改摘要、不减测试、不宣告 V-06 达成。

2026-12-25 · stage: new · PLAN-1454 r3 · outcome: pass · next: work / T-04F。裁定采纳**选项 1**：收窄 V-06 至 1429/1451 锁定 `age-component`/`age-package` profile 可接受的 AGE 组件写法；1450 `component-selectday` 样本继续由 1450 `m4-checked-events`（84/84）与 UI-291（10/10）验收；锁定 profile 为手写 `aac` 文法子集的差距登记为开放债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`。依据：锁定 `age-component` 实测已可在干净/对调实参/缺实参/错形参类型四类 AGE 组件上给出精确定位行与清空，不扩充文法与重锁 40+30 包即可闭环 F-02、AC-03 与 M4 签收。本修订叠在 `master@9ce0482e4d` 之上，保持 `executing` 3/7。

2026-12-25 · stage: work · PLAN-1454 r3 · outcome: **execution_done**（5/7，T-04/T-04F 完成）· next: review / T-05（independent final review）。组合更新为 **`M4-1454-C4`**：专树 `~/.codex/worktrees/lang-1454/auto-lang`（`plan-1454-dev@a62544e3e8`，基线 `aace-dev@aabbd5ee3e`，树干净、零符号链接、`git diff --check` 干净，9 文件 +917/−145）；主线簿记 `master@35d0ab8f89`；UI 侧不变（`auto-ui@5edaca1e`）。

**C4 产物身份。**
- `frontend-c4/rules-v1`：`d7aba38612bd0ff7c4a90e70ebbb66281cd5728c0744e01bffa6aca7d61a9e17`（prepare 21.78 s）
- `frontend-c4/rules-age-component-v1`：`1da2f35d68ba6a0fc4635781c6f5276d4ea380203f3aabc769c017ea7ab2f124`（prepare 16.52 s）
- `frontend-c4/rules-age-package-v1`：`a43411696c035b8ba76f1091f9b556031c3ea213719102c44db0170e62956d20`（prepare 18.26 s）
- `gen1-c4/debug`（direct-ac）：package `3f4ca8efcc9ac5a0431a72c3ba3befb652de4c2c200ad49590ea654f8715afa1`、compiler `94c48052c444731ed0d20603937fb1c9086201624e36b1a13683d4ccd9bc1f33`（冷建 25.85 s）
- `gen1-c4/release`（a2r opt-level=3）：package 同上、compiler `28f1aeb38d77668c3ce0f210ccbaa82bf7d97ee1bf870ffc46674df78711ea2c`（冷建 79.66 s）
- `tools-c4/ace-aac-bridge` `2a49c4dede79997c57d83bf81f9b6c323a39694d869750d2f9f25c6644f9153a`；`tools-c4/gen1-worker` `9c84abff373ed2822d83ba4e6ed7d17a2bf388e754c3482e9a8b831853fd9793`

**首败与修复。** ① `checked_event_handler_rows` 对 `age-on-widget-handler` 重复调用 `domain_check_dispatch` 导致未知消息双重诊断；已改为该形式仅补发 `-2`（不支持载荷）与 `-3`（预算耗尽，无位置）。② `tests/aac-syntax/tests/m4/editor_diagnostics.rs` 闭包缺 `domains.at`/`checked_event.at`；已补齐。③ `prepare-gen1 --mode debug` 首败于 `aac/hir/checked_event.at:1108` 的 `} else if (`（direct-ac 语法仅收 `} else { if (`）；已改为嵌套 `if`。④ 首次重跑 `spark_gen1` 时沿用旧 `tools/`（C1）触发 `gen1.preparation stale`；已重建 `tools-c4/` 并刷新 `gen1-c4/{debug,release}`。⑤ 首次 V-06 并行双请求测试中 `v06_swapped_args`（12.76 s）和 `v06_config_rejection`（14.85 s）超 10 s 限额；已精简夹具并拆分用例，终版全部 ≤ 10.000 s。

**C4 实测汇总（dev/debug 档，Gen1 另按 V-03 核 release）。**

| 套件 / 入口 | 结果 | 耗时 |
|---|---|---|
| `m4-project-check`（15 既有 + 7 新增 V-06） | **22/22 PASS** | 20.84 s（总墙 23.70 s） |
| `P/scripts/lsp_event_probe_r3.py`（真实 `auto-lsp` + `rules-age-component-v1`） | **7/7 PASS**（open 7.55 s `[]`、unsaved bad args 7.76 s UTF-16 `(3,42)-(3,44)` & `(3,46)-(3,48)` `source=aace`、repair 7.49 s `[]`、磁盘未改、快照清空） | 38.13 s |
| `m4::editor_diagnostics` | **23/23 PASS**（1 既有 ignored） | 38.98 s（总墙 42.57 s） |
| `m4::domain_rows` | **12/12 PASS** | 14.10 s（总墙 14.31 s） |
| `m4::checked_events`（`debug` / `release`） | **12/12** / **12/12 PASS** | 6.54 s / 0.14 s |
| `spec_param_hir`（`debug` / `release`） | **4/4** / **4/4 PASS** | 5.14 s / 0.49 s |
| `spark_gen1`（`debug` / `release`） | **5/5** / **5/5 PASS** | 11.58 s / 8.35 s |
| 1450 `verify_external.py`（`debug` / `release`） | **84/84** / **84/84 PASS** | 48.32 s / 4.82 s |
| `m4-checked-events prepare --gen1 baseline` | `producer-manifest-refused`（rc=3） | < 1 s |
| UI-289 `m4_aace_diagnostics`（`frontend-c4/rules-v1`） | **10/10 PASS** | 9.31 s（总墙 10.83 s） |
| UI-290 `m4_aace_checked_events`（`gen1-c4/debug`） | **10/10 PASS**；baseline 负控 9/10 拒于 `producer-manifest-refused` | 7.29 s（总墙 7.66 s） |
| UI-291 `m4_aace_component_event_arguments`（`gen1-c4/debug`） | **10/10 PASS**；baseline 负控拒于 `producer-manifest-refused` | 9.88 s（总墙 11.24 s） |

**新增 V-06 永久用例逐例计时（全部 ≤ 10.000 s）。**

| 用例 ID | 行为与断言 | 耗时 | 判定 |
|---|---|---|---|
| `tests::v06_config_rejection_and_rules_v1_non_empty` | `config-unknown`、`config-mismatch`（双向）、未知 `prepare` 拒建、`rules-v1` 收组件源不发布空结果 | 2.643 s | PASS |
| `tests::v06_component_config_publishes_clean_selectday` | 干净 `SelectDay` 发布空结果并清空接收端旧诊断 | 7.637 s | PASS |
| `tests::v06_component_config_locates_swapped_event_args` | 对调 `.SelectDay(.d, .s)` 报 2 条 `ordinary source.type-mismatch` 落在 `.d`/`.s` | 8.029 s | PASS |
| `tests::v06_component_config_locates_unknown_msg_send` | 未声明发送 `.Add(1)` 报 `CHECK event 1` `source.age.component-event` 在 `Add` | 2.906 s | PASS |
| `tests::v06_component_config_locates_wrong_arity` | 错参量 `.SelectDay(.s)` 报 `CHECK event 1` `source.age.component-event` 在 `.s` | 6.075 s | PASS |
| `tests::v06_component_config_locates_unknown_handler_without_duplicate` | 未知处理器 `.Reset` 仅报 1 条 `source.age.msg-unknown`（无重复 `component-event`） | 2.514 s | PASS |
| `tests::v06_component_config_locates_bad_handler_param_type` | 错形参类型 `int` 报 `CHECK event 1` `ordinary source.age.handler-parameter-type` 在 `int` | 3.408 s | PASS |

**当前结论。** AC-01（C1 冻结复验，C4 无改动回归面）、AC-02、AC-03、AC-04（AAC 基线部分，Web 历史项单列 `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`）、AC-07 均已具备提交证据；待 T-05 独立终审与 T-06 冻结并集/里程碑批次。

2026-12-25 · stage: review · PLAN-1454 r3 · review_scope: final · outcome: **pass** · `reviewed_commit: a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`（`plan-1454-dev`，基线 `aace-dev@aabbd5ee3e`）。独立上下文复审子代理重放：`m4-project-check` 22/22（7 条新增 V-06 全部 ≤ 10.000 s，最大 7.890 s）、`m4::editor_diagnostics` 23/23（1 既有 ignored）、`lsp_event_probe_r3.py` 7/7、负控 5/5、UI-289/290/291 各 10/10、全新恢复 `rules-age-component-v1` 复现 `1da2f35d…`（16.54 s）。AC-01～05、07 通过，无阻塞发现；4 条非阻塞观察见[复审 §6](../../reviews/plan-1454.md#6-独立终审2026-12-25r3m4-1454-c4)。next: merge / T-06。

2026-12-25 · stage: merge · PLAN-1454 r3 · outcome: **pass（archived）** · 检查点：
- `prepared`：冻结 11 组并集（`plan-1454-dev@a62544e3e8`，`AAC1053_GEN1_DIR=$P/gen1-c4/release`），prepare 30.51 s，driver 148.80 s，`source_state == prepared_source_state == 7880e86e9c4ac7cd…`；**11/11 PASS，639 执行，`gate_passed=true`**（首轮 10/11，2 例因 C1 旧 `$P/generated-replay` 闭包漂移失败，重建 `generated-scalar`/`generated-auto` 后全绿）。`crates/native` 零改动，复用 C1 Spark 等价子集证据。
- `landed`：`plan-1454-dev` 严格快进合入 `aace-dev`（`aabbd5ee3e` → `a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`）；未合入 `master`、未切默认、未打标签。
- `canonical_verified`：`aace-dev:docs/specs/auto-ac/aac-source-frontend.md`（PLAN-1454 增量）与 `docs/guides/m4-project-check.md`（`rules-age-component-v1`）与终审差额一致。
- `archived`：主线里程碑批次 `cargo t all`（`master@4434860b59`，prepare 117.78 s，driver 42.47 s，32/35 PASS / 2 FAIL / 1 NOT_APPLICABLE，1661 执行，31 排除，16 native 未选）：确认 `auto-test-cases+case-pilot` 45/45 PASS（1456 已修复）；失败为既有 `web-delivery-controls` 18/19（`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`）与 `a2r-std` `plan727_upload_multipart_wire_and_text_fields` 瞬时抖动（`crates/a2r-std` 零改动，隔离重放 0.05 s PASS），无新增回归。已写[报告](../../reports/plan-1454.md)，关闭 `D-M4-1454-LSP-COMPONENT-CONFIG`，保留 `D-M4-1454-LOCKED-PROFILE-SUBSET` 与 Web 历史项开放；Design 78、M4/M5/平台/v0.6 路线已更新并归档本案。next: guarded cleanup。
- `cleaned`：已守卫核对 6 棵专树（`lang-1454/auto-lang` 与 `lang-1454-ui/{auto-lang,auto-ui,auto-parser,auto-web,auto-down}`）全部 `dirty=0`、`symlinks=0`，经各自父仓 `git worktree remove` 移除并删空组目录；验证祖先关系后删除已合入 `aace-dev@a62544e3e8` 的分支 `plan-1454-dev`；删除材料目录 `plan-artifacts/plan-1454` 并更新 `.retention/policy.json`（移入 `deleted`）。归档提交 `1b113a3817`。

## 10. 待澄清事项

F-02 仍开放，见[遗留台账](../KNOWN-DEBT-AND-RISKS.md) `D-M4-1454-LSP-COMPONENT-CONFIG`。由 1440、1431 维护方会同 1429 核对组件配置覆盖与事件实参检查深度。2026-12-25 用户裁定选项 3：授权案内修复，按 r2 的 SD-01、T-04F 执行；修复落地并经 V-06 复验后关闭该台账项。2026-12-25 r3 裁定选项 1：V-06 收窄至锁定 `age-component`/`age-package` profile 可接受的 AGE 组件写法，锁定生成 profile 与手写 `aac` 文法的差距单列 `D-M4-1454-LOCKED-PROFILE-SUBSET`。Web 历史来源及复验结论另列。
