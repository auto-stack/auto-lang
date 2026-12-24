---
plan_id: PLAN-1459
status: drafting
feature_name: "M5 · 离线 SDK 升级与缓存回退"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1442, PLAN-1444, PLAN-1451, PLAN-1453]
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1459] M5 · 离线 SDK 升级与缓存回退

## 0. 变更摘要

**P0 · 可立即建树。** 可在 Spark 并行开发，合流前只做 T-01～03。在空白离线消费工程联测真实包的升级、跨进程缓存与可恢复安装。插件另交 1461。

## 1. 目标

A 可用时，验证合法的不同版本 B、拒绝无效 B，并用实际解析结果和缓存读取证明断电式中断、回退与重启后只使用完整且匹配的一代。

## 2. 架构方案

SDK 的受信交付清单决定可安装内容，解析缓存按 1444 的身份独立核验。每次先在隔离目录复建、预检与真实消费，再切换活动版本。保留上一个完整版本，恢复时重新验证。

## 3. 技术栈

Spark Linux ARM64，Rust SDK 交付工具、标准库消费模板、Auto 解析缓存和离线 shell 复建。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-source-frontend.md)

[1442](../reports/plan-1442.md) 的 20 例已含候选预检和回退。[1444](../reports/plan-1444.md) 已能跨进程重开。两者尚需用同一组有真实内容差异的包验证更新、恢复和缓存是否指向同一代。

以 [1451](../reports/plan-1451.md) 同版锁和 [1453](../reports/plan-1453.md) 恢复交件为输入。`auto-parser@c72274ca` 为当前来源，`8125b5c` 只作有记录的历史对照。区分 SDK 版本、生成器提交和配置身份。

## 5. 详细设计

1. 只改 `tests/aac-syntax/examples/m5-frontend-sdk.rs`、`tests/aac-syntax/fixtures/m5-sdk-consumer/` 的 `src/main.rs`、`verify.sh` 与使用说明。只读 `m5-frontend-cache.rs`、`aac/store/frontend_cache.at` 和装配模块，调用真实缓存入口。
2. 独立生成两份可验证的发布清单及对应包，分别固定外层可信摘要、配置、目标、来源和可观察差异。使用获准的测试配置构造 B，在专属目录对照直接解析。不改 1451 锁，禁止只改版本字符串。
3. 空工程仅可访问交付件与约定工具，禁止回读仓库或开发缓存。逐次记录活动指针、包与缓存身份、真实解析结果和命中来源。预检成功仍需跑有效和非法输入。
4. 模拟切换前中断、清单与内容失配、错误目标、残缺缓存及回退。重启可找到最后完整可信代。坏条目拒用或隔离重建，修复后另起进程观察真实命中，不能混读 A/B。

**并行与迁移。** 与 [1454](1454-m4-aace-joint-signoff.md)、[1455](1455-m4-aace-mainline-integration.md)、[1457](1457-m5-aace-module-extraction.md)、[1458](1458-m5-aace-project-session.md) 互不借用未合入成果。冻结前后均不得将本案并入 `aace-dev`、1454 签收组合或 1455 候选。T-03 后保持 `executing`，已完成部分仅作本树证据。1455 快进、落地复核和基面交接全部完成后才进入 T-04。若失败或回退则暂停迁移，保留专树，按[交接规程](../design/strategy/v06-m5-delivery-roadmap.md#migrate)重核新基面。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` · PLAN-1442 离线 SDK | 独立安装与独立缓存 → 版本更新、恢复和跨进程缓存联合准入 | 消费者要知道实际使用的是哪一代 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk` 后运行 `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`。从干净模板执行 `bash verify.sh --delivery <交付根> --work <独立目录> --case <名称> --forbid <仓根>`，按原顺序跑齐 20 例，再跑新增 A→B 正反样本。 | AC-01 |
| V-02 | 依次换宿主、目标、配置、内容和外层清单，含同路径错包。每次进新进程，拒绝候选后 A 的合法与非法结果及活动身份保持。 | AC-02 |
| V-03 | 在发布前中断并重启，注入错代与损坏缓存，恢复 B 后回退 A。检查旧代误命中为零、恢复后再开真命中，非法输入诊断与独立预期相符。 | AC-02 |
| V-04 | 清空开发环境的可见路径，从第二个空工程按说明离线完成 A→B→A，复核交付清单、可用缓存和独立结果。 | AC-03 |

冻结组 `cargo t ace-aac-frontend ace-aac-incremental`，另跑交付件自测与隔离消费脚本。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 原 20 例保持，A、B 均有可核准来源和实质差异，升级后真实消费 B。
- AC-02 · work · 拒用无效候选，中断不损害已验版本，无跨版本误命中，回退后独立进程可命中正确代。
- AC-03 · work · 从干净目录不借源码即可复建和恢复，交 1461 版本清单与重放入口。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放一次离线升级和一次切换前中断后缓存错代。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

在 1455 生效前显式从 `80670887db` 建树，已生效则从已验 `master` 建树。记录真实起点。专树 `~/.codex/worktrees/lang-1459/auto-lang`，分支 `plan-1459-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1459`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [ ] T-01 · work · 接 §4，核两代清单与直接预期，在空工程复现原脚本。 V-01，AC-01。
- [ ] T-02 · work · 接 T-01，扩展交付与消费模板，记录实际解析和缓存来源，接拒绝路径。 V-01、02，AC-01、02。
- [ ] T-03 · work · 接 T-02，补中断、重启、损坏、回退与隔离重建，交复建说明。 V-03、04，AC-02、03。
- [ ] T-04 · work · 接 T-03 和 1455 生效记录，在原树保留工作提交 W，合入含真实合流点 M 的最新 `master`，登记迁移前后提交及差额。对照最终锁、装配内容、SDK 和缓存实现。重新生成两代交付件及空工程。重新执行 V-01～04，提交复审。 AC-01～03。
- [ ] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1459.md`（新增）。AC-04。
- [ ] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1459.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1459 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

## 10. 待澄清事项

若现有交付件不足以生成两份真实可区分的可信包，由 SDK 负责人登记缺少的来源，核准后再验升级，不以手改清单代替。
