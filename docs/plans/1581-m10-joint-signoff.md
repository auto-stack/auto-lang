---
plan_id: PLAN-1581
status: drafting
feature_name: m10-joint-signoff
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1573, PLAN-1578, PLAN-1579, PLAN-1580]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 5
---

# [PLAN-1581] M10 · 三站联合签收和 M11 交接

## 0. 变更摘要

核 [M9 联合签收](1573-m9-joint-signoff.md)，汇合 [Spark 候选](1578-m10-target-cache.md)、[Windows](1579-m10-windows-validation.md)和 [Aunix](1580-m10-aunix-validation.md) 的证据。验证本期退出条件，更新路线和后续交接。没有生产实现、发布、打标或默认切换。

## 1. 目标

回答四个问题。生成物是否通过普通检查并能执行，缓存能否在实际编辑、撤权和目标切换后正确失效，三个目标是否采用同一份已验源码，新编译器能否从约定种子逐代重建和恢复。任一必验项缺失时保留 M10 待验状态。

## 2. 架构方案

以 1578 冻结产品提交为基准，逐项比对依赖、语法、生成器、编译参数、目标 SDK、输入及不同平台的预期。站端脚本可独立演进，源码与行为差异需解释。按证据身份复用通过记录，无法复核时从 Git 和受控输入重做，不读取已归档计划的暂存目录。

## 3. 技术栈

Spark Linux ARM64、Windows x64、VMware Aunix AMD64、Git、Python 3、离线 AACE SDK、AAV、原生、AA2R 与 Rust 消费链。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md)、[实例与编译期执行](../specs/auto-ac/aac-instantiation-and-cte.md)、[增量与持久化](../specs/auto-ac/aac-incremental-driver.md)、[服务合同](../specs/auto-ac/aac-service-boundary.md)及[认证](../specs/auto-ac/aac-certification.md)为复核入口，逐份核 1574～1578 实际落地的规范变化。
- [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10)、[分案进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)、[平台责任](../design/strategy/v06-m4-m13-platforms.md#m10)界定同版与签收范围。[三路恢复](../guides/m8-three-path-recovery.md)及[三代认证](../../tests/aac-gen1/tests/m7_c1_three_gen_certification.rs)只提供验证方法。已有 M8.5、M9 结论和独立优化数字不能直接签收 M10。

## 5. 详细设计

1. 建立三个目标各自的输入和产物记录。按产品提交、源码与测试字节、依赖和工具来源、调用及变体对齐。校验各站提交、主线差异和发布代次。独立探针证明目标差异，不要求三个 ABI 的可执行文件相同。保留首败、修复和复跑，不丢弃排除项。
2. 从 1573 提取已验 M9 事实与限制，回查 1574～1578 的实际读集、许可、错误和恢复。源代码、锁或目标事实发生实质变化时由对应生产方处理，重冻后补验所有受影响站点。必验缺项、错用目标、错误发布或隐式回退均阻止签收。
3. 复核上一代、过渡代与当前代，Boot、Compiler 各自的固定点、隔离 SDK 和受影响恢复。Spark 与 Windows 按各自已验入口核对，Aunix 核目标运行，不虚设来宾自举。
4. 交 M11 一份手写与生成等价程序及一份非法借用反例，包含受检声明、实例、生成来源、跨挂起活值、移动和释放责任、依赖与撤权反例。保留未知项和后端限制。状态机和调度由后期负责。独立性能专项仅取样本与成本，不决定 M10 功能结论。

### 规范增量

无。规范由来源案负责。本案核对实交范围，更新 Design 88、分案路线和版本总表，实测结论写入 §9 及交付报告。

## 6. 测试设计

在专树设置 `M10` 为 1578 冻结提交，`BASE` 为本案起点。按[共用制备](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)和 1578 §6 准备本案绝对路径、双模式 Gen1、三代收据和 SDK。只有同版才复用。以下为计划命令，`check.py` 是 T-01 新建的验收工具。`$P/stations` 从各案 §9 与 Git 重建，保存来源、命令、身份、实际值和排除依据，不另建进度账本。

~~~bash
set -euo pipefail
git merge-base --is-ancestor "$M10" "$BASE"
git diff --name-status "$M10" "$BASE"
python3 -B tests/m10/product/1581/check.py --self-test
python3 -B tests/m10/product/1581/check.py --inputs "$P/stations" --candidate "$M10"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
for id in 1574 1575 1576 1577 1578; do
  python3 -B "tests/m10/product/$id/replay.py" --cli "$CLI" --sdk "$SDK" --out "$P/spark-$id"
done
~~~

按 1578 §6 执行受影响的三路恢复、隔离审计与固定组。缺三代收据时先用 `cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out "$P/m7-c1"`，导出 `M7_C1_DIR` 及对应的 `AAC1053_GEN1_DIR`。Windows、Aunix 缺项回各站按其 §6 实跑。自检单例含包装与清理 ≤10 秒，制备、完整集成和跨站重放另列。

| 项 | 输入与判据 | 验收 |
|---|---|---|
| V-01 | 逐一移除站点、替换目标或源码摘要、混入旧代工具、清空子项、把未运行标为通过。均应指出不一致且拒绝签收。完整输入须再核来源，脚本返回 0 只表示数据检查通过。 | AC-01 |
| V-02 | 旧标量、嵌套值、可见字段、生成与手写均实测。42 → 43 → 42，再改运行实参得 12。核非法借用、超预算、依赖环、同名遮蔽和撤权的拒绝阶段、原文与无新成功产物。 | AC-02 |
| V-03 | 冷建、无编辑、增删、重开、错目标、坏页恢复。核每层实际复用及拒绝，三种 ABI 分别对照布局和实载代码。分列 AAV、原生、AA2R 生成及 Rust 编译执行、程序值与进程退出。 | AC-02 |
| V-04 | 复核两类编译器的 Gen2/Gen3、三路恢复、隔离及恢复后的合法与拒绝用例。默认 RACE 与显式 AACE 分开检查，五份手写源码保持。核交 M11 的来源与持有信息。 | AC-03 |
| V-05 | 依 [仓规](../../AGENTS.md) 核上次批量 `covered_commit`、1580 实际交付与本期事件，到期由主检出单实例 `cargo t all`，对账适用外仓结果。记录首败、条件排除和重放。 | AC-05 |

## 7. 验收标准

- AC-01 work · V-01 核齐 1573、1578、1579、1580 实交和三站来源，错误交接可被检出。
- AC-02 work · V-02/03 每项都有适用范围与独立判据，必要拒绝无越权和错误发布。
- AC-03 work · V-04 逐代与恢复可重建，M11 可据此区分已决与未决事实。
- AC-04 review · 停写独立复核所有交件、诊断、排除项、已落规范和待解问题。缺站或必要用例失败不能通过。
- AC-05 merge · 冻结后核受影响并集与 V-05，按实测更新 M10 结论，交接、归档和守卫清理。

## 8. 执行步骤

确认且四个前置合入后，从 Spark 已验主线建 `~/autostack/.wt/lang-1581/auto-lang` 和 `plan-1581-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1581` 的归属、用途及状态。专树不建链接。

- [ ] T-01 work · 执行 §6 的 Git 核对，新增 `tests/m10/product/1581/check.py`，重建 §10 输入并验证 V-01，AC-01。
- [ ] T-02 work · 按 §6、1578～1580 §6 逐项复核 V-02/03，缺口按站重验，AC-02。
- [ ] T-03 work · 按 1578 §6 和恢复指南核 V-04，将交接与限制写入 §9，AC-03。
- [ ] T-04 review · 冻结提交，独立核验 V-01～04、实交合同、债务与 M11 交件，AC-04。
- [ ] T-05 merge · 复核最新差异、验证并集与 V-05。更新 `docs/design/88-v06-amp-comptime-and-generation.md`、`docs/design/strategy/v06-m9-m13-delivery-roadmap.md` 和 `docs/roadmap-v0.6.md`。折叠 §9，归档并核对全部输出、登记及守卫清理，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1581 r1 · `outcome: pass` 仅草案编制。`next: work` 待确认与四案合入。未执行、未复审、未签收。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1581 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1573、1578、1579、1580 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由联合签收负责人核 1573 的 M9 结论和 1578 冻结后所有产品差异。若无法唯一确定版本或解释缺项，先回来源案补齐或在新候选上重验，保留待验原因。
