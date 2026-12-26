---
plan_id: PLAN-1484
plan_revision: 1
status: drafting
feature_name: ace-unit-lowering-reuse
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26

priority: P1
depends_on: [PLAN-1483]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/closures-function-production, auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1484] ACE · 在同一批函数上减少重复扫描与 MIR 复制

## 0. 变更摘要

Spark Linux ARM64，限直接 AC 制备 Gen1 的 `debug` 路径。逐个测量定义查找、闭包事实推导、可达裁剪和深复制的代价。先保持逐函数降级与最终发射的集合各自不变，再决定是否采用索引或移动所有权。

## 1. 目标

用同源新旧路径证明每项候选节省了多少扫描、复制和整轮等待。交付按函数对账的工作量与失败顺序，供 1487 判断能否再减少需要降级的函数。保持原始诊断、借用、授权、ABI、预算和产物身份语义。

## 2. 架构方案

在单次受检模块的生命周期内建立只读索引。沿原定义次序降级，沿既有规则选取单元并校验接口。整模块授权、逐函数 MIR 生产与发射分别计数。索引与单元均由本次构建持有，失败、取消或完成即释放。不开跨请求缓存。

## 3. 技术栈

Rust，`ace-lowering` 的 HIR 适配器与 `ClosureFacts`，`ace-native` 的 closures 驱动，`ace-aac-gen1-conformance` 的同源测量入口。沿用锁定依赖与现有 AArch64 ELF 工具。

## 4. 需求分析与背景调查

- 依据[规范概览](../specs/overview.md)、[单函数生产](../specs/auto-ac/closures-function-production.md)、[Gen1 服务边界](../specs/auto-ac/aac-service-boundary.md)、[Cranelift 专题 §4](../design/strategy/ace-cranelift-optimization.md)与[分案顺序](../design/strategy/v06-ace-performance-roadmap.md#order)。[1448](../reports/plan-1448.md)曾发射 2,318 个单元，[1449](../reports/plan-1449.md)的优化制备器计时将四阶段合列，均不能代替本案实测。
- `595d7013f1` 上 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 先整模块 `lower_checked_closures` 并授权，随后 `closures_driver.rs::units_from_checked_with_platform` 列举全部函数。`crates/lowering/src/hir_adapter.rs::lower_function_closures_unit_with` 逐次遍历定义种类并按名查找，`ModuleScanFacts::env_of` 搜索所有函数体中的创建点。
- 平台路径先在单元驱动内、再在 Linux 调用方执行 `prune_units`。它按名或后缀线性定位，克隆入选单元并排序。第二次的输入顺序已改变，存在名称碰撞时必须验证两次选择是否相同。
- 硬依赖 PLAN-1483 交付配置对照结论与 1481 计量基线。与 1485 无先后依赖，按实测排序，串行修改共用驱动。只改 auto-lang，M6 同文件变动先在最新主线复核。RACE 默认、显式 AACE、两种公开模式与认证条件不动。

## 5. 详细设计

1. **先量实际工作。** 在上述查找、`env_of`、单元入口、裁剪和复制位置计数。记录定义数、函数数、遍历的定义和表达式数、命中位置、克隆次数及按 `heap_estimate` 估计的复制量。估算和实际进程树峰值分列。
2. **候选一，模块索引。** 仅从本次完整 `CheckedModule` 派生定义位置及种类核验结果，保留首次失败次序。单独试创建点索引，保持无捕获与无创建点的差异、捕获顺序及 Shared、Move、可变对象的 cell 判据。既有 `CheckedFunction` 凭证、稀疏文档与 AV 会话路径继续独立验证。
3. **候选二，裁剪与所有权。** 先用索引遍历，保留精确匹配优先、后缀回查次序、入口、初始化、全局、导入和闭包边。按稳定符号次序移动入选单元。另测消除第二遍裁剪，仅限可证明结果有序且幂等的输入，歧义保留原路径并计数。非平台分支保持原行为。
4. **隔离实验。** 一次仅开一个改动，固定 1483 的原生配置，关闭中端、对象复用及并行，强制生成。相同版本另验制备命中与撤销。无收益移除对应候选，合并时在路线标明采用或否决，向 1487 交实际函数集合、差额和反例。

### 规范增量

无。仅改变单次构建的内部查找与所有权传递，不改变 MIR、ABC、单函数凭证、缓存格式、能力与外部行为。

## 6. 测试设计

以下均待执行。work 执行 V-01～04，review 独立重放反例和受影响组，merge 核冻结并集。用[统一测量](../design/strategy/v06-ace-performance-roadmap.md#measure)与[验证分工](../design/strategy/v06-ace-performance-roadmap.md#workflow)。实测上界已足以否决时，记录原路径复跑和量化理由，未实现项的专属检查标不适用，不计通过。

| 用例 | 入口与输入 | 区分性断言 |
|---|---|---|
| V-01 / AC-01 | 1481 拟增 `tests/aac-gen1/examples/gen1-cycle.rs`，同一语义闭包冷建与真实函数编辑 | 对账整模块、全部单元和发射三张清单。单独启用各候选，确认计数来自实际遍历及克隆点，关闭后恢复旧计数 |
| V-02 / AC-02 | `hir_adapter.rs` 新增同源差分，普通函数、空捕获、嵌套闭包、按值与可变捕获、错误种类或错 owner 凭证 | 比较每个单元含位置的 MIR、签名、环境与清理序列。注入错误 cell 位应被比较器捕获，非法凭证保留 `lower.closure-facts` |
| V-03 / AC-02 | `closures_driver.rs` 新增乱序、相同后缀、互递归、孤立函数、初始化根和闭包导入，构造缺失被调者及错误环境 | 比较旧两轮与候选的符号顺序，错件在接口检查前后对应阶段拒绝，零发射。原授权不足仍报 `mn.unsupported.host.unauthorized`，重试良品成功 |
| V-04 / AC-03 | 按 1481 真实编辑、预期拒绝、撤销和固定批量复跑，含 `missing_name` 与 Worker | 五例值 14/257/43/17/42、报告及 ABC 对照，拒绝为 `bind.unresolved 0 23..35`，无新 ABC。分列检查、降级、准入、发射、链接、运行、缓存与峰值 |

运行 `cargo t ace-lowering ace-native ace-aac-gen1` 和 `cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1`。共享适配器另跑 `cargo test -p ace-av --test conformance --features ace-av/test-case-batch av_closures_source`，如影响 AV 契约则补 `ace-av`。原生组若仍受 Windows 工具限制，按路线记未跑并直跑 [1449 Spark 子集](../reports/plan-1449.md)及新增用例，核非零选择。

## 7. 验收标准

- **AC-01 · work** 冻结各项基准。采用定义或创建点索引时对应全量建表每模块至多 1 次，受益查找零整表重扫。采用移动时该裁剪路径完整单元深拷贝为 0。按候选列次数、字节与回退分母。
- **AC-02 · work** 全量降级与最终发射的单元集合、次序和对应内容各与原路径一致。所有正反例零误判、零无授权发射、零失败残留，错误位置和顺序无漂移。
- **AC-03 · work** 依[选型标准](../design/strategy/v06-ace-performance-roadmap.md#gates)用对照波动在试验前冻结。D 参考编辑 P90 或峰值降 ≥15%，另一项与冷建各退 ≤5%。B 参考批量中位降 ≥10%，峰值退 ≤5%。未达或仅局部改善可据实否决，提交可复核的收益上界、反例和原路径复验。
- **AC-04 · review / merge** 独立核 AC-01～03、重复测量及差异归因。冻结提交复核适用组、未跑项、归档与清理。拒绝方案无代码残留，缺必需证据保持待验。

## 8. 执行步骤

确认后从 Spark `master` 建 `~/autostack/.wt/lang-1484/auto-lang`，分支 `plan-1484-dev`。登记 `~/autostack/plan-artifacts/plan-1484/` 与任务，簿记留主检出。

- [ ] T-01 work · 接 1483，在 `linux_lang.rs` 和 `hir_adapter.rs` 对 V-01 取样，冻结候选、计数及选型门，AC-01/03。
- [ ] T-02 work · 接 T-01，按实测在 `hir_adapter.rs` 分测定义与创建点索引或记录否决依据，V-01/02，AC-01/02。
- [ ] T-03 work · 接 T-01，在 `closures_driver.rs` 与 `linux_lang.rs` 单测并单独计量裁剪候选，V-01/03，AC-01/02。
- [ ] T-04 work · 接 T-02/03，按 §6 跑影响组及 V-01～04，分别复验单项与保留组合，记录否决与恢复，AC-01～03。
- [ ] T-05 review · 接 T-04，同树独立核对快照、重放歧义和捕获反例，检查遗漏、债务、格式和告警，AC-01～04。
- [ ] T-06 merge · 接独立通过，核冻结并集与批次到期，合回 `master`、更新路线和报告、归档，守卫 clean 后清理专树及材料并对账，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1484 r1` · `outcome: pass`（草案）· `next: work`（待用户确认及 1483 结论）。未实施、未实测、未复审。确认时记录批准快照，后续填命令、身份、首败、排除、重放、用例数、分段耗时及独立结论。

## 10. 待澄清事项

T-01 由 lowering 负责人对照实际闭包查找与裁剪成本。若无法证明名称歧义、凭证来源或错误顺序等价，保留原实现并交最小反例。整模块与单元表示合并不在本案范围。
