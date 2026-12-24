---
plan_id: PLAN-1430
status: archived
feature_name: "M4 · 组件事件载荷、共享检查与实际执行"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-24
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-ac/aac-semantic-authority.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1430] M4 · 组件事件载荷、共享检查与实际执行

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md)

用同一个普通调用分别验证函数体和事件处理器。让 `Add(int)` 的载荷从真实声明进入类型检查，并让通过检查的结果实际驱动 Counter 的状态变化。

## 1. 目标

覆盖 `Add(int)`、多槽顺序、同名遮蔽、错误事件与一组借用边界。保留 AGE 领域约束。只验内存中的受检执行，窗口、完整渲染和外部宿主切换不在本案。

## 2. 架构方案

主写 `aac/semantics/{binding,typecheck}.at`、`aac/semantics/domains/domains.at` 及所需 `aac/hir/core_hir.at` 受检衔接。通过 1429 声明、`domain_event_report`、`domain_check_dispatch` 到共享 `bind_source` 和 `infer_source`，再由受检执行入口观察状态。参考 `crates/core/src/source/age_package.rs::compile_age_package_with_scenario`。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1430-dev`，实施树 `~/.codex/worktrees/lang-1430/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1430`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-semantic-authority.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。本案已在原树实施，集成前核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1425](../../reports/plan-1425.md) 已隔离 handler 帧并登记 `parameter_decl()`，但 `age-handler-param-name` 仍可能为 `type_unknown()`（实测 `infer_source` 报 `TRC=-20`）。`domain_check_dispatch` 的 0 仅说明结构准入，且首批代码复审确认四项生产级缺口须在本案一并闭环：① `domains.at` 新增的 `domain_event_report`/`domain_check_dispatch` 在 `aac/` 生产管线零调用者，仅由测试 shim 调用；② `typecheck.at:786,2363-2372,2681,2695` 挂钩针对 `let-stmt`/`var-stmt`/`return-stmt`，与真实 `grammars/auto-source.at` 产出的 `age-on-let`/`age-on-var`/`age-on-return`/`age-on-assign`/`age-view-assign-stmt`/`age-view-assign-viewdata-stmt`/`age-on-member-assign`/`age-on-member` 脱节，导致真实事件处理器内借用/移动/不可变参数赋值检查无法触发，原测试还依赖手造 4 行假 AST；③ `domain_check_dispatch`（L858-911）忽略调用点实参位置 `arg_start`/`arg_end`（错误诊断仅发声明节点跨度），且缺 `node_row` 越界与领域节点种类校验；④ 1425 V-02 仅在 Rust 普通函数测借用/同名异包并使用弱子串断言，未在真实事件处理器上下文验普通-事件对等与真实泛型约束。尤其是 `Add(true)` 不能仅凭实参数量合法就执行。原测试包括 Rust 参考及 shim，需单独证明 Auto 的实际判定。参照 [Design 79](../../design/79-amp-unified-meta-programming.md#amp-m4-m6)。

**依赖与写入边界**　[1429](../../reports/plan-1429.md) 的声明和载荷来源、[1428](../../reports/plan-1428.md) 的工程导入与文件表、[1431](../../reports/plan-1431.md) 的诊断接收入口均已合入研发线。沿用本案专树与独立事件驱动。按[当前顺序](../../design/strategy/v06-m4-delivery-roadmap.md#entry)在原树保全事件改动，再同步 1438、1437。单组件和多模块都按 1428 锁定的版本复验。T-03 的诊断样本用已交的 1431 入口核验，交 1432 在合流版本重放。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。沿用原树核 T-01、T-01b，受检事件必须在本机真实执行。合入后交 1432。Windows 专属事件和来宾输入归 M8.5，连同 12 例受检事件用例的 Windows 重放，已登记在平台路线图 M4 行。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 按节点、消息变体、形参声明及槽位关联载荷类型。显式注解必须一致。无派发的处理器同样检查。共享绑定和类型检查负责普通调用、同名遮蔽、选择与借用，保留 `enclosing_function` 对处理器的限制。未知类型及未决义务阻断受检发布。
2. 对一条最小事件路径，从原始组件 AST 及受检表达式生成可执行操作，记录事件、源行、实际执行者与状态。优先复用既有受检 HIR、降层与 AV 验证。字段更新只在所有必需检查成功后生效。禁止运行时拼文本重解析、Rust 重编源码代替 AACE 或在测试宿主中手算字段。
3. 审查对应表达式沿途有无二次类型规则和文本改写，去掉本案路径内的重复解释。逐处区分结构化 AST 改名、源码字符串再解析和后端发射。外仓具体调用点与同源反例交宿主接入批。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-semantic-authority.md` | 仅 handler 作用域和结构检查 → 载荷槽进入共享类型及受检执行，错误在效果前拒绝 | 防止结构通过绕过普通检查 | AC-01、AC-02 |

## 6. 测试设计

以下验收待核。新增 `tests/aac-syntax/tests/m4/checked_events.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

运行 `cargo test --offline -p ace-core --test conformance plan981_event_b` 作为独立参考，并用 T-02 新增的事件入口实跑。原生回归按 [1406](../../reports/plan-1406.md) 预制，补 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`。1430 属 10 的倍数，交付时按 AGENTS 核上次收据并在主检出单实例执行 `cargo t all`，分清其覆盖的 master 提交与本案研发提交。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 普通 `add(7)` 与 `.Add(delta)` 内的同一调用。另以 [现有 AGE 会话的 Counter 原文](../../../../auto-ui/crates/age-ace-session/tests/legacy_ui_events_and_lifecycle_1297.rs) 为输入，Counter 从零依次接收 7、5 | 核形参为 int 且绑定到本 handler。受检执行读回 count 7→12、last 7→5。改变 handler 算术后状态按对应预期变化，排除硬编码 |
| V-02 | `Add(true)`、缺参、多参、重复变体、声明与注解不合、从未派发的坏 handler | 值类型错在共享检查处拒绝，数量及重复由领域拒绝。按 1425 参考精确断言诊断码 `source.type-mismatch`、`source.age.component-event` 与 `source.age.msg-duplicate`（禁止弱子串匹配），核**调用点作者实参跨度**（非仅声明跨度）及阶段。坏输入不发布可执行结果，已有效的状态和事件计数不变 |
| V-03 | 同名模型与参数、多载荷异型槽、相邻 handler 漏用参数，在**真实解析的普通函数与 `age-on-*` 事件处理器双上下文**重放同名异包、真实泛型约束、不可变 handler 参数赋值、合法借用和非法逃逸 | 裸名与 `.count` 分别指向参数与模型。换槽或越域拒绝，不以无关错误充数。`age-on-let`/`age-on-var`/`age-on-return`/`age-on-assign` 等真实节点触发共享绑定、类型、`enclosing_frame_or_handler` 与借用逃逸判断（禁止手造假 AST），普通和事件路径结果一致 |

## 7. 验收标准

- AC-01 · work · 实际生成 AST 的载荷类型进入共享检查，受检执行能产生预期状态且对处理器修改敏感。见 V-01、V-02。
- AC-02 · work · 类型、领域、越域及借用反例在正确阶段拒绝，原状态保持，拒绝路径无副作用。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，核 Spark 同版实测和后续 M8.5 适用项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-01 · work · 用 1425 与 1429 定位未知类型和效果边界，固定普通与组件两套原文及预期。V-01，AC-01。
- [x] T-01b · work · **修复 Phase（首批 1425 语义管线真实接线与事件语法/诊断修复，前置 T-02）**。接 T-01，逐项闭环：① 将 `domains.at::{domain_event_report,domain_check_dispatch}` 接入真实 AACE 语义/受检事件驱动管线（消除零生产调用者状态）；② 修复 `binding.at` 与 `typecheck.at` 对真实 `age-on-let`/`age-on-var`/`age-on-return`/`age-on-assign`/`age-view-assign-stmt`/`age-view-assign-viewdata-stmt`/`age-on-member-assign`/`age-on-member` 节点的支持，确保 `enclosing_frame_or_handler`、不可变参数赋值拒绝与局部借用逃逸在真实解析 AST 上生效（替代手造 4 行假 AST）；③ 修复 `domains.at::domain_check_dispatch` 在业务拒绝路径使用作者实参跨度 `arg_start..arg_end`（保留声明关联），并补 `node_row` 边界与领域节点种类检查；④ 补齐事件处理器上下文的同名异包、真实泛型约束（非仅 `type Bad as Tag`）及精确诊断码断言。V-02、V-03，AC-01、AC-02。
- [x] T-02 · work · 接 T-01b，实现按声明注入载荷（消除 `age-handler-param-name` `TRC=-20`）和最小受检运行路径，验证实际状态变化。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，补拒绝、作用域与借用检查，逐处移除本路径的重复解释，交付供 1431 诊断入口消费的输入。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，完成 §6 实跑、原生回归与批量到期登记，提交给 1432 的事件状态和来源记录。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1430 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1430 r2 · outcome: pass · next: work（保留 `drafting` 0/7）。基于首批 1425 深度代码复审，新增修复 Phase `T-01b`（总步骤 6→7）与 V-02/V-03 防复发判据，收口 `domains.at` 零生产调用者、`typecheck.at`/`binding.at` 与真实 `age-on-*` 语法节点脱节、`domain_check_dispatch` 忽略实参跨度及事件上下文对等/泛型/精确码断言缺失。

2026-12-23 · PLAN-1430 r2 · 进度核对。原树 `plan-1430-dev@e03ffbb90` 已有 `aac/hir/checked_event.at`、`tests/aac-syntax/tests/m4/checked_events.rs` 以及绑定、类型和驱动改动。状态按实际工作更新为 `executing`。尚无可逐项确认的完成记录，保留 0/7。上次装配探针 `probe-r13.out` 内部为 `ok=false`，`app.desugar_gen` 缺 `app.source_ast`，外层测试通过不能计入验收。原树保全改动后同步含 `94a3e0c2c` 和 `7018b42c7` 的基面，复验 `e0d8cf72d` 已改的依赖，再按 T-01、T-01b 核对现有实现。未改动实施树或替实施方勾选任务。

2026-12-23 晚 · PLAN-1430 r2 · 排期核对，`executing` 0/7。原树已到 `ef7e6bf27`，含 1428、1431、1439。`desugar_gen.at` 已引用 `app.semantic_frontend`。到 `aace-dev@c0db8f28f` 差 1438、1437 两个提交，与现有 11 个暂存和 2 个未跟踪文件路径无重叠。原树 `probe_pipeline_counter` 仍走 `shim_modules_full`，成功和错误分支均打印结果，不能证明实际生成路径通过。未见新的验收提交，不据此勾选任务。

下一步按 T-01、T-01b 核原文、真实节点和实参诊断，再按 T-02～T-04 核 Counter、拒绝与回归。提交前确认 `checked_event.at` 和 `checked_events.rs` 已纳入，保留工程和编辑诊断注册。T-05、T-06 完成后向 1432 交研发线提交与同源事件结果，无需等待 Parser-027。

2026-12-24 · stage: new · PLAN-1430 r3 · outcome: pass · next: work / T-01（沿用在途工作）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

## 10. 待澄清事项

若载荷关联或受检发射仍缺基础表示，T-01 由语义负责人锁定最小未覆盖节点及可验证路径。需要新增公共 HIR 格式或改变语言规则时先单列决策，不以未受检解释器补位。

2026-12-24 · stage: review · PLAN-1430 r3 · outcome: pass · next: merge / T-06。独立复审在 `plan-1430-dev@70ac5f1fb`（基 `aace-dev@c0db8f28f`）：第 1 轮 `needs_fix`（迁移后新增 6 个编译告警、3 处新增 rustfmt 违规），`bcd0a7928`、`70ac5f1fb` 修复后第 3 轮通过。AC-01、AC-02 由复审者自行重跑并以自拟反例和算术变异复核，新用例 0.36–1.86 s。受检事件测试改为驱动预制 Gen1 编译入口，其余 M4 模块改为原生程序。待合入处理：SD-01、路线 `#spark-second` 回填、主检出单实例 `cargo t all`、交 M8.5 的平台专属项、1432 交接记录；spec 类型形参缺口另行决策。见[正式复审](../../reviews/plan-1430.md)。

2026-12-24 · stage: merge · PLAN-1430 r3 · outcome: pass · delivery commit `5747df5bf28fad29c88a268598e0f9e8e5cb926e` fast-forward 到 `aace-dev`（自 `c25b9f451`，15 个提交）。变基后 `typecheck.at` 与 1446 的冲突手工合并，spec 形参用例改为执行已发布程序（`Set(7)` 后 `count == 7`），SD-01 写入 `aac-semantic-authority.md`。同一复审者复核变基差异后结论延续为 `pass`。`t04-r07`：9 组、`ace-aac-gen1`、Spark 2/2 与 3/3、plan981 9/9、`checked_events` 12/12；a2x 208/209，1 项既有失败。交 1432 `aace-dev@5747df5bf`。[报告](../../reports/plan-1430.md) · [复审](../../reviews/plan-1430.md)。

2026-12-24 · stage: cleaned · PLAN-1430 r3 · outcome: pass。专树 `~/.codex/worktrees/lang-1430/auto-lang` 与分支 `plan-1430-dev`、`plan-1430-dev-prerebase-70ac5f1fb` 已删除（落地提交 `5747df5bf` 在 `aace-dev` 上核过为祖先）。产物 `plan-artifacts/plan-1430/` 由 13G 清到 436M：删除全部 Gen1 预制、组准备归档、Spark 暂存与探针，保留各轮链日志、`s6-r05-run`、`s6-r07-run` 结果和 `spec-param-handoff.md`；已登记保留登记表。批量回归 `cargo t all` 在 `master@deb07c2a64` 单实例执行：35 个调用，32 PASS、2 FAIL、1 NOT_APPLICABLE，执行 1660 项，失败集合与上一批逐项相同，无新增失败，`gate_passed=false`；收据 `docs/plans/.last-batch-regression.json`。本批只覆盖 `master`，1446 与 1430 的研发线代码由各自的落地链覆盖。
