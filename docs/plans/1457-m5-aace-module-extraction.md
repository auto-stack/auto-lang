---
plan_id: PLAN-1457
status: drafting
feature_name: "M5 · AACE 装配模块独立拆分"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1438, PLAN-1441, PLAN-1451, PLAN-1452]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1457] M5 · AACE 装配模块独立拆分

## 0. 变更摘要

**P0 · 可立即建树。** 可在 Spark 并行开发，合流前只做 T-01～03。拆出装配身份模块，保留既有五模块生成包、装配清单和下游入口的兼容性。

## 1. 目标

让配置身份的生产、装配和读取可独立验证。以真实 Auto 驱动证明拆分后仍取到正确版本，依赖不得逆向指回语义层或宿主。

## 2. 架构方案

先把 `profile_identity` 的生产从装配器拆入独立单元，提供最小输入与显式输出。保留 Rust 调用门面及生成模块名。用入口实际读取证明结果，不能只搬文件或换名字。

## 3. 技术栈

Spark Linux ARM64，Auto、Rust、AV 装配、Cargo 依赖和 1441 的 Python 检查器。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md)

[1441](../reports/plan-1441.md) 的九模块分析显示 `profile_identity` 在闭包内无调用者，驱动仍用 `app.profile_identity.*`。`tests/aac-syntax/src/m4_profiles.rs` 同时有 `profile_identity_source`、`custom_identity_source` 与装配、重开逻辑。[1452](../reports/plan-1452.md) 的 `src/m4_generated_replay.rs` 是真实消费者。基于 [1451](../reports/plan-1451.md) 的新锁，不能按首批旧包推断。

核 `80670887db` 上的真实目录和 `docs/guides/aace-module-dependencies.md`。仅写入下列装配身份和依赖验证面。1458、1459 使用原公开接口，不读取本案未交版本。

## 5. 详细设计

1. 独占 `tests/aac-syntax/src/m4_profiles.rs` 的身份构造段、新增 `src/m4_profiles/profile_identity.rs`（相对该包）、`examples/m5-module-inputs.rs` 和 `scripts/test_aace_module_dependencies.py` 的对应检查。`scripts/aace-module-dependencies.py` 只改本案必需的依赖规则。不得重写 SDK、会话或共享测试注册。
2. 拆出配置、GrammarId、来源和映射摘要、编解码版本、模块顺序等必要事实，清楚标出读取方及错误归属。独立编译或装配该单元，真实调用不能依赖整套查询、宿主和语义服务。原门面委托新单元，禁止并存两份判据。
3. 对固定档和定制档分别保存输入、输出及物理依赖图。保持现有文件数、路径、生成字节、公开符号、校验与拒绝顺序。未核身份不可发布。若发现必须改锁或 ABI，暂停该部分并交单独设计。`semantic_tree → semantic_frontend` 仅交下一步候选边界。
4. 用独立源文件扫描与 AV 绑定结果交叉验依赖。新增反向边需给路径，漏文件、错来源和未知调用者按缺口处理。记录遗留 Rust 调用的必要性和替代条件。

**并行与迁移。** 与 [1454](1454-m4-aace-joint-signoff.md)、[1455](1455-m4-aace-mainline-integration.md)、[1458](1458-m5-aace-project-session.md)、[1459](1459-m5-aace-offline-sdk-upgrade.md) 互不借用未合入成果。冻结前后均不得将本案并入 `aace-dev`、1454 签收组合或 1455 候选。T-03 后保持 `executing`，已完成部分仅作本树证据。1455 快进、落地复核和基面交接全部完成后才进入 T-04。若失败或回退则暂停迁移，保留专树，按[交接规程](../design/strategy/v06-m5-delivery-roadmap.md#migrate)重核新基面。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` · 装配身份生产与依赖方向 | 身份生产与装配混合 → 最小身份单元可独立装配，原接口和输出保持 | 可验证真实入口依赖 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 按 1441 指南运行 `cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs`。拆前后分别用 `target/debug/prepare-m4-profile aac "$P/aac"` 及 `target/debug/prepare-m4-profile auto-plain "$P/auto-plain"` 装配到各自空目录。核八配置身份和定制角色，逐文件比较。 | AC-01 |
| V-02 | 以最小驱动只导入身份模块，运行 AV 并与外部清单逐字段核对。再让 1452 的真实驱动消费，核普通函数、错配置和旧包拒绝。移除生产单元须失败，防止仍走旧内嵌路径。 | AC-02 |
| V-03 | 执行 `python3 scripts/test_aace_module_dependencies.py`，向隔离夹具注入普通、构建、开发和间接反向边，报告起止点和路径。改身份、缺模块、换序均不得进入发布目录。 | AC-02 |
| V-04 | 在两个新根重复 `python3 scripts/aace-module-dependencies.py --assembled "$P/aac" --assembled "$P/auto-plain" --check`，依赖图一致、无未知边。回到旧入口可读取原闭包，错误尝试后仍可重开良品。 | AC-03 |

按 1449 独立制备并设置 `AAC1053_GEN1_DIR`。运行 `cargo t ace-aac-frontend ace-aac-incremental`，加 1441 依赖验证、1451 重开和 1452 真实驱动。触及共享执行器才增补对应完整组。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 拆出单元可独立构建并由真实入口调用，固定和定制模式均能定位来源。
- AC-02 · work · 拆前后身份等价，反向边与篡改均被独立检查拒绝，不改变既有包。
- AC-03 · work · 在合流后主线复现依赖、兼容与失败保旧，交依赖图差额。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放最小驱动、一个真实消费者和反向边。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

在 1455 生效前显式从 `80670887db` 建树，已生效则从已验 `master` 建树。记录真实起点。专树 `~/.codex/worktrees/lang-1457/auto-lang`，分支 `plan-1457-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1457`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [ ] T-01 · work · 接 §4，按 1441 指南记录闭包、调用方与原始产物。 V-01，AC-01。
- [ ] T-02 · work · 接 T-01，在 `m4_profiles.rs` 及新子模块拆出并接通身份生产。 V-01、02，AC-01、02。
- [ ] T-03 · work · 接 T-02，在 `m5-module-inputs.rs` 和依赖测试补反例与重开。 V-03、04，AC-02、03。
- [ ] T-04 · work · 接 T-03 和 1455 生效记录，在原树保留工作提交 W，合入含真实合流点 M 的最新 `master`，登记迁移前后提交及差额。核主线装配器、锁和驱动。对比 1451 原包与主线，另验已落地的会话或 SDK 消费者。重新执行 V-01～04，提交复审。 AC-01～03。
- [ ] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1457.md`（新增）。AC-04。
- [ ] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1457.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1457 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

## 10. 待澄清事项

装配负责人在 T-01 复核定制档与默认档的入口。若发现额外依赖，先给出可独立装配的最小输入及等价证明。
