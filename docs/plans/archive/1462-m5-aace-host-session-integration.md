---
plan_id: PLAN-1462
status: archived
feature_name: "M5 · LSP、AGE 与组件宿主会话联合接入"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P1
depends_on: [PLAN-1450, PLAN-1454, PLAN-1455, PLAN-1458, auto-ui/PLAN-289, auto-ui/PLAN-290, auto-ui/PLAN-291]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1462] M5 · LSP、AGE 与组件宿主会话联合接入

## 0. 变更摘要

**P1 · 已归档 6/6（受审实现 `bff0cd5f73` → 变基落主线 `49fec20d82`，独立终审 `PASS`）。** 已新增 `m5-host-session.rs` 与 9 份同源夹具，在真实 `M5PS/1`、`M4CE/1` 与 `ace_av_core` 上验通 LSP/AGE/组件联合消费（8/8 ≤6.840s、CLI `verify-joint` 7.073s），在只读 `auto-ui@1940ef37` 上复验 UI-289/290/291/292 四组宿主及默认 RACE 全绿，沉淀 SD-01 与 M6 契约缺口清单并完成归档与守卫清理。

**[第三批交接](../design/strategy/v06-m5-delivery-roadmap.md#third)（2026-12-25）。** 1455 已生效且 1458 已合回，可先做会话与其它宿主接入。[UI-292](../../../auto-ui/docs/plans/292-m5-aace-lsp-component-diagnostics.md) 交付后，在真实 LSP 项中按采用主线重建工具、复跑单次工程检查对照，分别登记 C4 与当前 UI、工具、前端身份和两处 UTF-16 诊断、修复及失败保旧。未交前保留待验。单次入口不能代签持有会话、AGE 入队与编译后组件执行。

## 1. 目标

在同一工程的连续版本中，追踪编辑器诊断、AGE 会话和组件生成的真实结果。坏编辑、取消或错代不能把旧事件绑定到新源码，也不能覆盖最后成功版本。

## 2. 架构方案

1458 管检查代次与持有，1450 管受检事件，UI 各自负责诊断发布、事件派发与代码生成。用同源快照、作者区间、生产者身份和实际效果建立对应关系，保留各协议独立职责。

## 3. 技术栈

Spark Linux ARM64，Auto 工程检查会话、M4PC/1、M4CE/1、Rust 宿主及同级 auto-ui 的三组集成测试。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md)

以 [1454](archive/1454-m4-aace-joint-signoff.md) 最终接收的组合为准，追溯 [UI-289](../../../auto-ui/docs/reports/plan-289.md)、[UI-290](../../../auto-ui/docs/reports/plan-290.md)、[UI-291](../../../auto-ui/docs/reports/plan-291.md)。三个独立入口已交 M4，需新增实际消费同一会话连续结果的证据。

[1458](archive/1458-m5-aace-project-session.md) 已归档 6/6，合回 `master@8267d6e1f1`（[接入说明](../guides/m5-project-session.md)）。按 1454 记录分别锁定 UI 构建依赖与 AACE 工具来源。1460 若已交付须复核显式选择，否则沿用已验显式入口并登记后续差额。

## 5. 详细设计

1. 语言仓新增 `tests/aac-syntax/examples/m5-host-session.rs` 及同源编辑夹具。关联请求、工程文件集、版本、检查代、受检事件、持有与释放，向三端提供实际可调用的适配入口，拒绝仅用回放文本充当生产者。
2. LSP 观察未保存双文件诊断与清空。AGE 核入队前类型拒绝、多实例隔离及实际状态变化。组件核作者位置、绑定和编译后行为。各端复用同一会话的对应快照，展示消费者确实调用新入口的见证。
3. 跨请求交错迟到、取消、错生产者、过期结果、工具失败和坏编辑。核保旧、无错误派发、修复后新代生效、旧句柄失效及末次释放。不得把检查结果当成执行授权。
4. 只读同级 `auto-ui` 已验提交。若需改宿主，由 UI 仓单独立案接收，未采用前不得签收。列出仍依赖 Rust 私有布局的所有权、错误、资源和 ABI 问题交 M6。产品默认保持不变。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` · 宿主会话与受检结果 | 单入口结果 → 同源快照跨宿主消费及失效约定 | 宿主需要识别错代并安全保旧 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | `M4_AACE_LSP=1 cargo test --offline --locked -p auto-lsp --test m4_aace_diagnostics`。另由新适配器送坏→好双文件，核实际发布、清空与会话代。 | AC-01 |
| V-02 | `AUTO_UI_M4_AACE=1 cargo test --offline --locked -p age-ace-session --test m4_aace_checked_events`。补连续会话的状态变化、错代、错类型及无副作用反例。 | AC-02 |
| V-03 | `M4_AACE_EVENTS=1 cargo test --offline --locked -p auto-ui-tools --features linux-x11 --test m4_aace_component_event_arguments`。核实参、作者区间与实际执行，失败不替换可用版本。 | AC-02 |
| V-04 | `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-host-session`。贯通同一编辑序列，重启并错误复用旧句柄，核三端同源、保旧和资源释放，另验默认产品。 | AC-03 |

V-01～03 在 UI 专树依各案配置真实工具、`M4CE_TOOL`、`M4CE_GEN1`、`M4CE_IDENTITY`、`M4_EVENTS_HARNESS` 等，原测试另加新会话实际调用。语言仓冻结组 `cargo t ace-aac-frontend ace-aac-incremental ace-host`，补 1458 双入口。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 连续请求确实经 1458 到达 LSP，发布和清空与作者输入一致。
- AC-02 · work · AGE 和组件实际使用同代受检结果，成功行为可观察，错代拒绝无副作用。
- AC-03 · work · 三方联合重放覆盖释放、恢复、默认路径，交清 M6 未解契约及归属。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放一次真实状态变化和一次迟到结果拒绝。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

1455 已生效且 1458 已合回，从含已验交件的最新 `master` 建树。专树 `~/.codex/worktrees/lang-1462/auto-lang`，分支 `plan-1462-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1462`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，冻结 1454、1455、1458 和 UI 组合，复现三端原入口和 LSP 发布基线。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，接会话适配与同源夹具，核 LSP、AGE 实际消费。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，联验组件、错代、末次释放和工具失败，完成 M6 清单。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03，复核两仓实际采用点和实现选择差额，重跑 V-01～04，核三端新入口均有调用。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1462.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1462.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1462 r1 · outcome: pass · next: 待 1454、1455、1458 完成后 work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

**2026-12-25 · 排期复核。** 下一步为 T-01。按 1458 的 `M5PS/1` 持有规则和 `CHECK event` 诊断复建。UI-292 仍为 drafting 0/6，交付后补 `M4PC/1` 单次 LSP 对照，先行的会话验证需单独记录。

2026-12-25 · stage: work · PLAN-1462 r1 · outcome: execution_done（T-01～T-04 完成）· next: T-05 独立复审。
- **专树与提交**：`~/.codex/worktrees/lang-1462/auto-lang`（`plan-1462-dev`，base `master@7f98e9c2a6`，提交 `bff0cd5f73ab4504b97b85b3c7633491932812f5`）；只读同级 `auto-ui@1940ef37`（含 UI-292 `a7d27487`）、`auto-parser@c72274c`、`auto-web@f5ea253`、`auto-down@ec81459` 均 0 diff。仅新增 10 文件（`m5-host-session.rs` + 9 夹具，`+3367/-0`），0 告警、`rustfmt --edition 2021 --check` 通过、0 符号链接。
- **验证摘要（dev/debug）**：`m5-host-session` 8/8（逐例 `0.000s–6.914s ≤ 10.000s`），CLI `verify-joint` `7.089s`，1458 `m5-project-session` 9/9（`11.095s`）；只读 `auto-ui@1940ef37` 上 UI-289 10/10（`9.100s`）、UI-292 7/7（`8.879s`）、UI-290 10/10（`8.784s`）、UI-291 10/10（`10.133s`）、默认 RACE LSP 8/8（`5.399s`）。透明记录首败与修复及 5 类 M6 契约缺口与未采用宿主边界。

2026-12-25 · stage: review · PLAN-1462 r1 · review_scope: final · outcome: pass（reviewed 5/6）· next: T-06 merge。
- **复审文档**：[docs/reviews/plan-1462.md](../../reviews/plan-1462.md)（原 doc-only commit `5c269dfbb4`，变基等价 `ad6020592f`），冻结 `reviewed_commit: bff0cd5f73`（变基 `range-diff` 精确 `=` → `49fec20d82`）。
- **独立重放**：8/8 单测逐例 `--exact` 全绿（`0.004s–6.840s ≤ 10.000s`），CLI `verify-joint` `7.073s`，`unset M5PS_TOOL` 即报 `PREPARATION MISSING`（`0.007s`），UI-292 抽检 7/7（`8.711s`）；确认 AC-04 真实状态变化（`[7,0,7]→[6,0,5]` / `[8,0,7]`）与迟到结果拒收（`rc=13` / exit 4），零阻塞发现。

2026-12-25 · stage: merge · PLAN-1462 r1 · outcome: pass（archived 6/6）· next: 合入 1461 后执行主检出批量回归。
- **变基与合并门禁（含 1457+1460 `master@da56e1b784`）**：`git range-diff` 两提交精确 `=`；`m5-host-session` 8/8 与 1458 `m5-project-session` 9/9（`7.23s`）全绿；冻结固定组 `ace-aac-frontend` 156/0/3（`227.601s`）+ `ace-aac-incremental` 41/0/0（`10.280s`）`gate_passed=true`（`source_state == prepared_source_state == 563ad715…`）。
- **沉淀、归档与守卫清理**：SD-01 写入 `docs/specs/auto-ac/aac-service-boundary.md#plan-1462-host-session`，发布 [docs/reports/plan-1462.md](../../reports/plan-1462.md)，更新 Design 78 与 M5 路线，`git mv` 至 `docs/plans/archive/1462-m5-aace-host-session-integration.md` 并 `--ff-only` 合回 `master`；守卫清理 `lang-1462` 全部 5 棵工作树、`plan-1462-dev` 分支与 `plan-artifacts/plan-1462`，刷新 `.retention/policy.json`。

## 10. 待澄清事项

由宿主集成负责人按消费者登记所需的外仓接口变更及实际采用提交，缺任何一方真实会话调用均保持未通过。
