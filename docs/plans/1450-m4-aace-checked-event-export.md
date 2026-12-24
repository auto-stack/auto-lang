---
plan_id: PLAN-1450
status: drafting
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
current_step: 0
total_steps: 6
---

# [PLAN-1450] M4 · 受检事件导出与外部调用

## 0. 变更摘要

**P0 · 可在 Spark 独立开工。** 把 1430 的事件检查与 1432 的只读对照接到工程外可调用的生产入口，分别交给 UI-290、UI-291。与 [1449](1449-m4-aace-gen1-build-modes.md)、[1451](1451-m4-aace-generator-relock.md) 并行。

## 1. 目标

在没有语言测试夹具的进程中，调用方能从真实源码取得可核验的事件签名、绑定、表达式、来源或诊断。AGE 能在发送前拒绝错代请求。组件能按受检实参发射并保留求值次序。

## 2. 架构方案

新增独立命令与结构化结果，沿用 1440 的一次请求、明确状态和有界输出思路。生产方只从实际工程及检查事实取值。外部调用方保留上次成功结果，只有完整且符合当前请求的结果才可采用。UI 侧的正式会话切换与代码发射分别由两项 UI 计划实施。

## 3. 技术栈

Auto 检查器、Spark 原生 Gen1、Rust 进程适配器与独立调用样例。只改 auto-lang。按现有平台和内存限额运行，保持 RACE 默认与旧探针对照。

## 4. 需求分析与背景调查

[Design 78 §2.3](../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../specs/overview.md) · [aac-semantic-authority](../specs/auto-ac/aac-semantic-authority.md)

基面 `aace-dev@8472c2b47a` 已含 [1430](../reports/plan-1430.md)、[1432](../reports/plan-1432.md) 和 1446。`tests/aac-syntax/src/m4_checked_events.rs::run_events_project` 返回报告与耗时；`tests/aac-syntax/tests/m4/checked_events.rs::counter_dispatch_trace` 仅测试内可见。`semantic_driver.at` 的 `AAC1430_PROBES` 含调用方填写的类型、范围等信息，不能作为受检绑定的生产来源。1432 的 AGE 参考轨迹已验，但调用的是现有 Rust 入口。

以 1432 的 `auto-ui@66004bd5` 为历史对照。只读核对 `auto-ui/master@fc82c0ae` 的 [UI-290 §2、§6](../../../auto-ui/docs/plans/290-m4-aace-age-checked-events.md) 与 [UI-291 §2、§6](../../../auto-ui/docs/plans/291-m4-aace-component-event-arguments.md)。保留各自原文及独立预期，不能依赖 UI 主检出的在途修改。

**并行边界。** 本案独占新事件出口、`aac/hir/checked_event.at` 的受检投影、`tests/aac-syntax/semantic_driver.at` 的事件段与新样例。1449 独占 `tests/aac-gen1/` 的制备、清单、Worker、跨模式准入以及现有 `src/m4_checked_events.rs` 的制备读取。1451 独占配置锁、角色包和 `src/m4_profiles.rs`。本案只调用已交公开入口，不自行解析新模式或改写锁，不碰共用测试注册。共用段确需变化时先定单一写入方，其他工作照常推进。

## 5. 详细设计

1. 在 `tests/aac-syntax/examples/m4-checked-events.rs` 新增独立工具，按需新增同名子目录。T-01 固定可重放的请求、响应与状态码。请求带文件集、入口、组件与实例选择、版本、模块代次和预期包身份。路径限定在请求内。由生产方复算内容身份，绑定实际生成包、编译器和检查版本；错包、遗漏依赖、重复文件和跨代请求均拒绝。
2. 在真实绑定与检查后输出处理器、消息、参数槽及顺序、声明身份、类型、受检表达式与作者文件字节范围。区分同名遮蔽、直接发送、闭包及条件分支。复用 `checked_event_program_gate`、`checked_event_dispatch` 和 `checked_event_diag_record`。现有事实不足时由本案补最小投影与生成前端接线，追到作者输入；不从报告展示文本、探针自报或手填语法树反推。保留原探针行为。
3. 对外区分成功、语义拒绝、传输失败、过期结果。取消、截断、超限与迟到结果不得生效，回收子进程。拒绝时有阶段、原因及可用原文范围，无位置明确标识。新建外部进程样例仅通过命令和输入文件消费，禁止依赖测试模块。记录实际前端，显式要求生成版时不得换用手写版。
4. 新增 `docs/guides/m4-checked-events.md` 和两份可独立重放的交接样本，分别给出版本、准备、调用、输出与失败用法。更新 Design 78 和 M4 §4A 的生产方状态，不代签 UI。若本案先合入，1449 负责人按新增源码重制备并复验 [1449 §6 的事件用例](1449-m4-aace-gen1-build-modes.md)；若 1449 已合入，本案分别用两模式重放。1451 换包后由后合入方核包身份与实际读回，最终交 [1454](1454-m4-aace-joint-signoff.md)。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-semantic-authority.md` | 测试内载荷与派发观测扩展为可独立取得的绑定、受检表达式、来源及拒绝行为 | 让 AGE 和组件复用同一次检查 | AC-01、AC-02、AC-03 |

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。按 [1406 §9](archive/1406-m35-spark-aac-native.md) 在本树预制 `AAC1053_GEN1_DIR`，设置 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`。若 1449 已交，沿用其命令。用本树工具与已锁包，另建空目录从外部进程调用新工具。不得读取其他计划的制备目录。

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

- [ ] T-01 · work · 接 §4 已交基面。沿 `checked_events.rs`、`checked_event.at` 及两份 UI 样本核绑定与来源，固定新入口和独立预期，先证旧探针缺项。V-01、02，AC-01、02。
- [ ] T-02 · work · 接 T-01，在 `checked_event.at` 与 `semantic_driver.at` 事件段补来源、受检实参投影和失败输出，保留旧探针。V-01～03，AC-01、02。
- [ ] T-03 · work · 接 T-02，新增 `m4-checked-events.rs` 与外部消费样例，接代次、包身份、发布与恢复。V-01～04，AC-01～03。
- [ ] T-04 · work · 接 T-03，按 §6 复建对照和错误路径，交两份样本与指南，核 1449、1451 已合入差额。AC-01～03。
- [ ] T-05 · review · 接 T-04，独立按 §6 验来源、错误与真消费，记录复审。AC-04。
- [ ] T-06 · merge · 接 T-05 通过，复核冻结并集及批次，合回 `aace-dev`，沉淀 SD-01、报告、UI 输入和路线，归档并守卫清理。AC-05。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1450 r1 · outcome: pass · next: work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

## 10. 待澄清事项

无待决开工项。由本案负责人在 T-01 核实旧入口缺少的表达式事实，先补真实生产路径。若发现超出事件范围的共享语义缺口，列最小失败样本和责任模块，待修复合入后复验受阻项，不能交付模拟结果。
