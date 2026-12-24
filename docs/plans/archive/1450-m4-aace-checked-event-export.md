---
plan_id: PLAN-1450
status: archived
completion_kind: delivered
feature_name: "M4 · 受检事件导出与外部调用"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 1
priority: P0
depends_on: [PLAN-1430, PLAN-1432]
supersedes_spec_components: [docs/specs/auto-ac/aac-semantic-authority.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1450] M4 · 受检事件导出与外部调用

## 0. 变更摘要

**P0 · 可在 Spark 独立开工。** 把 1430 的事件检查与 1432 的只读对照接到工程外可调用的生产入口，分别交给 UI-290、UI-291。与 [1449](../1449-m4-aace-gen1-build-modes.md)、[1451](1451-m4-aace-generator-relock.md) 并行。

## 1. 目标

在没有语言测试夹具的进程中，调用方能从真实源码取得可核验的事件签名、绑定、表达式、来源或诊断。AGE 能在发送前拒绝错代请求。组件能按受检实参发射并保留求值次序。

## 2. 架构方案

新增独立命令与结构化结果，沿用 1440 的一次请求、明确状态和有界输出思路。生产方只从实际工程及检查事实取值。外部调用方保留上次成功结果，只有完整且符合当前请求的结果才可采用。UI 侧的正式会话切换与代码发射分别由两项 UI 计划实施。

## 3. 技术栈

Auto 检查器、Spark 原生 Gen1、Rust 进程适配器与独立调用样例。只改 auto-lang。按现有平台和内存限额运行，保持 RACE 默认与旧探针对照。

## 4. 需求分析与背景调查

[Design 78 §2.3](../../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../../specs/overview.md) · [aac-semantic-authority](../../specs/auto-ac/aac-semantic-authority.md)

基面 `aace-dev@8472c2b47a` 已含 [1430](../../reports/plan-1430.md)、[1432](../../reports/plan-1432.md) 和 1446。`tests/aac-syntax/src/m4_checked_events.rs::run_events_project` 返回报告与耗时；`tests/aac-syntax/tests/m4/checked_events.rs::counter_dispatch_trace` 仅测试内可见。`semantic_driver.at` 的 `AAC1430_PROBES` 含调用方填写的类型、范围等信息，不能作为受检绑定的生产来源。1432 的 AGE 参考轨迹已验，但调用的是现有 Rust 入口。

以 1432 的 `auto-ui@66004bd5` 为历史对照。只读核对 `auto-ui/master@fc82c0ae` 的 [UI-290 §2、§6](../../../../auto-ui/docs/plans/290-m4-aace-age-checked-events.md) 与 [UI-291 §2、§6](../../../../auto-ui/docs/plans/291-m4-aace-component-event-arguments.md)。保留各自原文及独立预期，不能依赖 UI 主检出的在途修改。

**并行边界。** 本案独占新事件出口、`aac/hir/checked_event.at` 的受检投影、`tests/aac-syntax/semantic_driver.at` 的事件段与新样例。1449 独占 `tests/aac-gen1/` 的制备、清单、Worker、跨模式准入以及现有 `src/m4_checked_events.rs` 的制备读取。1451 独占配置锁、角色包和 `src/m4_profiles.rs`。本案只调用已交公开入口，不自行解析新模式或改写锁，不碰共用测试注册。共用段确需变化时先定单一写入方，其他工作照常推进。

## 5. 详细设计

1. 在 `tests/aac-syntax/examples/m4-checked-events.rs` 新增独立工具，按需新增同名子目录。T-01 固定可重放的请求、响应与状态码。请求带文件集、入口、组件与实例选择、版本、模块代次和预期包身份。路径限定在请求内。由生产方复算内容身份，绑定实际生成包、编译器和检查版本；错包、遗漏依赖、重复文件和跨代请求均拒绝。
2. 在真实绑定与检查后输出处理器、消息、参数槽及顺序、声明身份、类型、受检表达式与作者文件字节范围。区分同名遮蔽、直接发送、闭包及条件分支。复用 `checked_event_program_gate`、`checked_event_dispatch` 和 `checked_event_diag_record`。现有事实不足时由本案补最小投影与生成前端接线，追到作者输入；不从报告展示文本、探针自报或手填语法树反推。保留原探针行为。
3. 对外区分成功、语义拒绝、传输失败、过期结果。取消、截断、超限与迟到结果不得生效，回收子进程。拒绝时有阶段、原因及可用原文范围，无位置明确标识。新建外部进程样例仅通过命令和输入文件消费，禁止依赖测试模块。记录实际前端，显式要求生成版时不得换用手写版。
4. 新增 `docs/guides/m4-checked-events.md` 和两份可独立重放的交接样本，分别给出版本、准备、调用、输出与失败用法。更新 Design 78 和 M4 §4A 的生产方状态，不代签 UI。若本案先合入，1449 负责人按新增源码重制备并复验 [1449 §6 的事件用例](../1449-m4-aace-gen1-build-modes.md)；若 1449 已合入，本案分别用两模式重放。1451 换包后由后合入方核包身份与实际读回，最终交 [1454](../1454-m4-aace-joint-signoff.md)。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-semantic-authority.md` | 测试内载荷与派发观测扩展为可独立取得的绑定、受检表达式、来源及拒绝行为 | 让 AGE 和组件复用同一次检查 | AC-01、AC-02、AC-03 |

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。按 [1406 §9](1406-m35-spark-aac-native.md) 在本树预制 `AAC1053_GEN1_DIR`，设置 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`。若 1449 已交，沿用其命令。用本树工具与已锁包，另建空目录从外部进程调用新工具。不得读取其他计划的制备目录。

| 用例 | 实际输入、入口与判据 | 验收 |
|---|---|---|
| V-01 | 干净进程传 1430 的 `COUNTER_SRC`。核对 Add 参数、实例与绑定。新消费方按受检结果经真实派发先送 7 再送 5，状态为 (7,7)、(12,5)。改处理器使效果变化，换同名异签名组件必须拒绝旧件 | AC-01 |
| V-02 | 取 UI-291 的 `SelectDay(cell.date, cell.ymd)`，核 String、i32、顺序、遮蔽、字段与索引、闭包、直接消息、`$event` 和条件两支。用有可观测副作用的输入核求值一次，交换实参、缺绑定、注入伪造类型必须失败。核受检表达式可由工具外调用方读取，组件最终编译运行交 UI-291 | AC-02 |
| V-03 | 同一输入改错类型、少参数、坏编辑、未定义名。逐字节切原文，含中文、多字节字符与 CRLF，核阶段与范围，无新效果。修复后新结果生效，旧代迟到拒收 | AC-01、AC-02 |
| V-04 | 独立替换源码、生成包、编译器身份或返回代次，截断响应、禁用生产方、取消再恢复。真实消费方不得用旧件冒充成功，良品可重开。保留 1430 既有事件、1446 spec 和 1440 诊断回归 | AC-03 |

新增示例后执行 `cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events`、`cargo test --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events`。另按指南以独立进程执行 V-01～04，单测不能替代它。work 和 review 运行对应反例及 `cargo t ace-aac ace-aac-frontend ace-semantics ace-lowering`，动到 Gen1 源码闭包则补 `cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge` 和适用 Spark 集成。merge 在冻结提交核受影响并集；1450 为十倍号，按上次批量收据和实际交付窗口在主检出单实例检查到期的 `cargo t all`，区分主线和研发证据。

## 7. 验收标准

- AC-01 · work · V-01、03 验工程外真实事件结果能识别实例、代次、可用载荷和错误，交 UI-290 可复建入口。
- AC-02 · work · V-02、03 验真实多实参绑定、表达式、原文、求值顺序与拒绝，交 UI-291 可消费结果。
- AC-03 · work · V-04 混用与故障拒绝有效，恢复后可重放。两份交接各列采用版本与适用边界。
- AC-04 · review · 独立从新进程复验两份交接，变异一项输入与一处绑定并确认被拒，核 SD-01、格式、告警与遗漏。
- AC-05 · merge · 冻结并集、并行差额、批量回归和交接状态可追溯，两个消费者各获真实输入。缺一不得整案交付。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。满足 §4 后从已核对的 `aace-dev` 显式建立 `plan-1450-dev`，专树 `~/.codex/worktrees/lang-1450/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1450`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [x] T-01 · work · 接 §4 已交基面。沿 `checked_events.rs`、`checked_event.at` 及两份 UI 样本核绑定与来源，固定新入口和独立预期，先证旧探针缺项。V-01、02，AC-01、02。
- [x] T-02 · work · 接 T-01，在 `checked_event.at` 与 `semantic_driver.at` 事件段补来源、受检实参投影和失败输出，保留旧探针。V-01～03，AC-01、02。
- [x] T-03 · work · 接 T-02，新增 `m4-checked-events.rs` 与外部消费样例，接代次、包身份、发布与恢复。V-01～04，AC-01～03。
- [x] T-04 · work · 接 T-03，按 §6 复建对照和错误路径，交两份样本与指南，核 1449、1451 已合入差额。AC-01～03。
- [x] T-05 · review · 接 T-04，独立按 §6 验来源、错误与真消费，记录复审。AC-04。
- [x] T-06 · merge · 接 T-05 通过，复核冻结并集及批次，合回 `aace-dev`，沉淀 SD-01、报告、UI 输入和路线，归档并守卫清理。AC-05。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1450 r1 · outcome: pass · next: work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。


2026-12-24 · stage: work · PLAN-1450 r1 · outcome: execution_done · next: review / T-05。worktree `~/.codex/worktrees/lang-1450/auto-lang`（`plan-1450-dev`），自 `aace-dev@8472c2b47a` 建树，`1451` 合入后 rebase 到 `aace-dev@9ed84a22fc`；提交 `34208dd031`（实现与文档）及 `3282820921`（外部校验脚本状态根拒绝非空目录）。材料 `~/autostack/plan-artifacts/plan-1450/`。T-01～T-04 完成，AC-01～03 工作验收已证；待 T-05 独立复审与 T-06 合入。

- **T-01/T-02 生产投影与前端接线**　`aac/hir/checked_event.at` 新增 `checked_event_export`：在真实声明/绑定/类型/全局事实之后从生产 AST 与事实表投影节点、消息/槽位、处理器/形参、发送点、实参及类型、条件分支、字段/索引、绑定目标与同名遮蔽、闭包与 `$event` 占位；发送点经共享 `checked_event_dispatch` 复核，拒绝保留阶段、码和作者范围。`semantic_driver.at` 仅在 `AAC1450_COMPONENT` 设置且程序门通过时追加导出，保留 `AAC1430_PROBES`。最小接线：`typecheck.at` 识别组件视图/闭包中的多实参 `.Msg(...)` 事件发送为受检事件调用，`binding.at`/`typecheck.at` 为处理器 `for` 引入迭代绑定（不新增语法、不改普通表达式规则）。V-02 覆盖 `SelectDay(cell.date,cell.ymd)`、字段/索引、条件两支、闭包直接发送、`$event`、模型字段与循环变量遮蔽。
- **T-03/T-04 独立命令、调用样本与矩阵**　新增 `tests/aac-syntax/examples/m4-checked-events.rs`（`prepare`/`check`、M4CE/1、身份重算、请求文件/路径/跨代校验、状态原子保旧、截断/取消/超时与子进程回收、诊断定位）、`m4-checked-events-consumer.rs`（仅子进程和文件，AGE 样本发布 ABC 真实处理器执行，组件样本读取受检发送列表）、`examples/m4-checked-events/samples/{age-counter,component-selectday}.json` 与独立 `verify_external.py`。指南 `docs/guides/m4-checked-events.md`；SD-01 写入 `docs/specs/auto-ac/aac-semantic-authority.md` 的「受检事件导出与外部调用（PLAN-1450）」。
  - 构建/单测：`cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events --example m4-checked-events-consumer` 成功（新文件无告警，`rustfmt --check` clean）；`cargo test --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events` 7/7，0.00s。
  - 外部进程：`verify_external.py --gen1 gen1-r9 --state-root external-r5-rebased` 84/84 PASS；AGE 消费者经发布 ABC 执行得到 `(7,7),(12,5)`；组件样本 `publication.status=failed`（`HIR|...` 直接消息降层交 UI-291，事件检查仍 `ok`）；变异（交换实参、改坏绑定、坏编辑、缺失依赖、错包/编译器/检查版本、跨代、重复/越界路径）均拒绝且 `result.json`/`accepted.json` 保持；截断/取消/超时/禁用生产方退出 3 并清理快照；非空 `--state-root` 拒绝且不改写。r9 由 rebase 后树重建，`compile.manifest` package 指纹 `fa77aaec…`、compiler 摘要 `428796…`、checker `m4ce-event/1` 与 rebase 前一致。
  - 固定组（rebase 后 `3282820921`，`AAC1053_GEN1_DIR=gen1-r9`，prepare 11.804s，driver 164.822s，`gate_passed=true`）：`ace-aac 28/28`、`ace-aac-frontend 133/3 既有排除`、`ace-aac-incremental 37/37`、`ace-semantics 307/307`、`ace-lowering 12/12`；Gen1 组合 `ace-aac-gen1 41/13 既有 Windows/手工忽略`、`ace-aac-host 15/15`、`ace-aac-bridge 11/11`（driver 9.060s）；`spark_hosted 2/2`（2.71s）、`spark_gen1 3/3`（11.30s）。
- **并行差额**　1451 已合入基面 `9ed84a22fc`（本分支 rebase 后其 fixtures/`m4_profiles` 未被本轮修改、路径无交集；按合入后树重建 Gen1 并复用同一包/编译器身份）；1449 为 execution_done（`3040d2f5cd`）未合入 `aace-dev`，与本轮 14 文件无交集；本案先合入时由 1449 负责人按新源码重制备并复验 V-05，1454 最终组合再核。UI-290/291 的真实会话与组件发射未在本案代签，仅交身份化样本/命令/边界。

2026-12-24 · stage: review · PLAN-1450 r1 · scope: final · outcome: **pass** · reviewed_commit: `3282820921a83e7acdeebe531cd0da93b156a331`（前置审查 `90a8ce3cdc`；rebase 后仅新增 `3282820921` 的脚本保护）· worktree `plan-1450-dev`，基面 `aace-dev@9ed84a22fc` · reviewer: 独立只读复审子代理（独立上下文、未参与实现）· [formal review](../../reviews/plan-1450.md)。

- **独立复现**　复审者从新进程独立重放两份样本与 84 项外部矩阵（`review-r8-external-a`、`review-r8-independent-b`；rebase 后 `review-r9-external-a` 84/84）、7 项工具单测、自拟变异（交换实参、改坏处理器/循环绑定、错 V-02 类型）均得到定位拒绝且旧良品不变；新进程准备身份与 `gen1-r9` 匹配；检查新脚本 `--state-root` 非空拒绝（哨兵 `keep` 保留、exit 2），确认与 1451 零文件交集、rebase 内容逐字节保留。无阻塞发现；非阻塞注记：`publish_state` 两个原子文件之间存在崩溃窗口、`prepare --out` 失败不清理旧身份文件、组样本发布失败边界与固定组证据在复审中未重跑（实现者已跑）。见正式复审。

2026-12-24 · stage: merge · PLAN-1450 r1 · outcome: **pass** · delivery `aace-dev@3282820921`（严格 fast-forward 自 `9ed84a22fc`；实现/文档 `34208dd031`、守卫 `3282820921`）· 14 文件 +4526/−5，`Cargo.lock`/`Cargo.toml` 零改动 · master 归档/报告/复审/Design/路线 `b49e2b148c`。

- **landed/canonical_verified**　`aace-dev` 实测 HEAD `3282820921a83e7acdeebe531cd0da93b156a331`；入库 SD-01 `docs/specs/auto-ac/aac-semantic-authority.md` SHA-256 `7021cd67882c…`、指南 `docs/guides/m4-checked-events.md` `b35584cb2bad…`；工具 `m4-checked-events.rs` `24959b46544a…`、消费样例 `m4-checked-events-consumer.rs` `11e9e84b4be7…`。沿用冻结/rebase 后提交 `3282820921` 的固定组并集（`gate_passed=true`，`source_state==prepared_source_state==cd08735a5355e40a…`，`ace-aac 28/28`、`ace-aac-frontend 133/3 排除`、`ace-aac-incremental 37/37`、`ace-semantics 307/307`、`ace-lowering 12/12`，driver `164.822s`；Gen1 组 `ace-aac-gen1 41/13 排除`、`ace-aac-host 15/15`、`ace-aac-bridge 11/11`，`spark_hosted 2/2`、`spark_gen1 3/3`）与示例单测 7/7、外部矩阵 84/84；1451 已合入基面后重建 Gen1 `gen1-r9`，package `fa77aaec…`/compiler `428796…`/checker `m4ce-event/1` 不变，且 `ace-aac-frontend` 133 计入 1451 新测试后全绿。
- **归档与状态**　[报告](../../reports/plan-1450.md)、[独立复审](../../reviews/plan-1450.md) 发布；本计划移至 `docs/plans/archive/1450-m4-aace-checked-event-export.md` 并设 `status: archived`/`completion_kind: delivered`；master [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-integration) 与 [M4 路线](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) 登记 1450 交付（AGE 实派发 `(7,7)→(12,5)`、组件样本与 `publication` 边界）、UI-290/291 输入齐备、1451 已入基面与 1449 未合入差额。
- **并行差额与交接**　1451 已在 `aace-dev@9ed84a22fc`，本案 rebase 后其 fixtures/m4_profiles 未被改写、路径零交集；1449 仍 execution_done（`3040d2f5cd`）未合入，与本案 14 文件零交集；本案先合入，1449 负责人合入前按新增事件语义/驱动源码重制备并复验 §6 事件用例（V-05），1454 在最终组合复核两模式与 UI 真实采用；UI-290/291 的实际会话/组件发射运行未代签。
- **批量到期（十倍号）**　在 master `cargo t all` 单实例（covered `b49e2b148c`，prep `124.904s`，driver `55.957s`）：35 邀请/36 选中组，**32 PASS / 2 FAIL / 1 NOT_APPLICABLE**，执行 1660 项，31 排除、16 native unselected，`gate_passed=false`；失败为既有 `D-BATCH-1440-AACE-DESIGN59-PIN` 7 项（auto-test-cases+case-pilot 37/44）与 `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`（web-delivery-controls 18/19），无新增失败；`infra-meter` 不适用。主检出后续 `454230e382`（PLAN-044）不在此批覆盖；研发线代码证据以本计划固定组/集成组为准。收据更新于 `docs/plans/.last-batch-regression.json`。
- **cleaned / cleanup verified**　worktree `~/.codex/worktrees/lang-1450/auto-lang`（41,642 文件 / 19,238,333,757 B / 0 符号链接，HEAD `3282820921`、tracked clean、与 `aace-dev` 同提交）经移除耗时 2.804s；分支 `plan-1450-dev`（`git merge-base --is-ancestor plan-1450-dev aace-dev` 通过后删除，0.004s）与空组目录已移除；材料 `~/autostack/plan-artifacts/plan-1450/`（119,518 文件 / 1,228,325,851 B / 7 个仅指向本目录 `gen1-*` 的测试软链，0 指向目录外）删除耗时 1.072s；摘要已折叠于本计划 §9、[复审](../../reviews/plan-1450.md) 与 [报告](../../reports/plan-1450.md)；`/home/zpm/autostack/plan-artifacts/.retention/policy.json` 登记 `status: deleted`、落地/归档提交与 plan/review/report SHA-256；无具名 hold。

## 10. 待澄清事项

无待决开工项。由本案负责人在 T-01 核实旧入口缺少的表达式事实，先补真实生产路径。若发现超出事件范围的共享语义缺口，列最小失败样本和责任模块，待修复合入后复验受阻项，不能交付模拟结果。
