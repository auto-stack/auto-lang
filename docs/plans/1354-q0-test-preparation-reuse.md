---
plan_id: PLAN-1354
status: drafting
plan_revision: 1
feature_name: q0-test-preparation-reuse
author: [codex]
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 0
total_steps: 6
---

# [PLAN-1354] Q0-03 · 测试工具准备与构建复用

## 0. 变更摘要

r1。根据 Q0-01 实测，在同一专树减少重复构建、归档或预热。先定位可复现的一类冗余，再作有边界的修改。

## 1. 目标

让准备成本可解释，证明准备时间减少且实际消费者仍使用正确的工具、库和配置。区分真正首次构建和可避免的重复工作。

## 2. 架构方案

保留 现有准备清单 的身份校验和执行租约，检查同树同配置的命中、失效、每轮预热与目录型 provider 依赖。限定在测试准备层。

## 3. 技术栈

Python、scripts/fixed-tests.py、scripts/test-governance/prepare_tools.py、toolchains.json、Cargo/nextest 与真实 ACE 消费组。

## 4. 需求分析与背景调查

承接 [Design 81](../design/81-q0-test-cost-and-daily.md) 与 [Q0 路线](../design/strategy/q0-test-optimization-roadmap.md) 的 Q0-03。[仓库总览](../specs/overview.md)用于定位职责，现行行为按 [模块选测](../specs/auto-test-case/module-selection.md)、[ACE 预算](../specs/auto-test-case/ace-regular-test-budget.md)和主线 `d9230278ae` 的源码复核。

本轮仅批准设计与立项。1351、1346～1348 全部完成落主前，禁止 Q0 的发现、准备、计时及测试。按路线核对 M2 候选、债务、数组交付和 1338 初析，取得实施确认后再开工。依赖 [1352](1352-q0-test-cost-baseline.md) 的准备热点。独立调研可与 [1353](1353-q0-timing-and-budget-report.md) 并行，公共驱动改动及最终测量接其落主版本。 Windows 排除 Linux/WSL，不改外仓，不附加正式压力套件。

[1350](archive/1350-checked-vue-web-function-bindings.md) 记录准备超时风险和外部 provider 缺件。以 1351 的实际修复为新起点，禁止重复修复已关闭问题。[prepare_tools.py](../../scripts/test-governance/prepare_tools.py) 的 prepare 已检查工具收据和产物哈希，warm 与目录环境另有行为。[固定组驱动](../../scripts/fixed-tests.py) 的 prepare_plan 先归档再准备，verify_prepared 核对执行输入。单看编译时长无法判断是否冗余。

## 5. 详细设计

从 1352 的实际大户中选择最有收益的一类。以 ace-av 为首查组，另选一个与其共享目标工具的真实组。列出配置、源、工具链、特征、目标、profile、输入、构建命令、命中依据、产物、环境与实际消费者。借助配置和日志定位重复调用，排除工具首次冷编译、输入变动和必要预热。

只改经实证冗余的准备步骤。保留 archive 先行、最终字节校验、运行期禁构建、有效资源限制与失败传播。目录环境继续指向实际输出，包含预热生成文件的步骤须证明闭包完整再复用。无法证明时沿原路径重建或具名拒绝。缺件、失败或半写入不得污染已验证收据。不得跨树共享可写 target、引入链接、替换 release 配方、放宽 source_state 或跳过实际外部调用。

在相同输入与同等缓存起点以旧版和候选对照，记录整命令、编译、归档、预热、验证、执行与磁盘代价，列减少的构建次数及净节省。不能用空跑、只省日志或仅移动成本通过验收。回填路线及实测边界。

### 规范增量

| delta_id | 操作 | 目标 | 变化及原因 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-test-case/module-selection.md | 在既有 prepared 校验基础上记录实证可复用的步骤、身份、失效处理与消费者等价，避免重复工作和错误命中 | AC-01～03 |

## 6. 测试设计

以下均待执行，$P 下每次使用新目录。先记录旧版，再对照候选。真实构建在专树内完成。

| 用例 | 输入或命令 | 观察 |
|---|---|---|
| V-01 | `cargo t ace-av --prepare-only --out <prep1>`，同树同配置用新输出目录重复，再对共享工具组运行 | 区分首建、有效复用和必要预热。记录选组、命令、profile、相同输入重复次数与墙钟，确定唯一首要改动 |
| V-02 | `python -m unittest discover -s scripts/tests -p test_prepare_tools.py`，扩展已有测试 | 同身份命中。分别改变配置、工具链、源、特征、profile、产物字节或删除目录型依赖；每次仅一因素。须重建或明确拒绝，不能沿用旧件 |
| V-03 | 在 scripts/tests/test_fixed_groups.py 的隔离夹具中模拟预热失败、归档后文件改变、收据写入失败，执行 `cargo t infra-fixed --out <new>` | 不发布残缺清单。过期 --run-prepared 失败，未执行项不计通过，运行阶段不构建 |
| V-04 | `cargo t ace-av --run-prepared <prep1>/prepared.json --out <run1>`，分别用匹配的旧版与候选清单在对应版本运行，另一共享组同法 | 逐 ID 对照配置、子项、外调产物、预期与退出。核适用 C、SQLite、Python provider 的真实使用。缺件与超时单列 |
| V-05 | `cargo t infra-fixed infra-ace-cost-report --out <new>`，结合 1353 的报告核 V-01、V-04 热态与修改后增量 | 同条件可复现地减少冗余和整命令耗时，明列其余代价与未解决的执行热点 |

## 7. 验收标准

- AC-01（work）能以真实消费者和命令复现同输入重复工作，证明修改范围和收益来源。
- AC-02（work）同树复用不跨身份，变异、失败和半写入的反例均有效，旧清单不被误采信。
- AC-03（work）受影响真实组完整对照，未削弱断言或减少执行，净收益有可核验绝对值，保留首败。
- AC-04（review）独立复核选择、收据、产物、消费者和优化对照，检查资源约束、警告、遗漏及 SD-01。
- AC-05（merge）冻结受影响组通过，规范与已交付行为一致，实测摘要、归档及清理完成。

## 8. 执行步骤

拟用 codex/plan-1354-dev 和 C:/Users/zhaop/.codex/worktrees/lang-1354/auto-lang。开工登记 $P = D:/autostack/plan-artifacts/plan-1354/ 的 owner、用途与在途状态，全部输出用独立新路径。主检出只做簿记和按期批量，专树禁链接，跟踪器可用时沿用任务 ID。归档前将命令、退出码、首败、关键数字和哈希折入 §9，对账清理并更新留存登记。移除专树前运行 pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际路径> 并确认 clean。

- [ ] T-01 · work · §4 满足后核 scripts/test-governance/toolchains.json、prepare_tools.py::prepare 和 scripts/fixed-tests.py::prepare_plan，复现并选择一个热点。V-01 → AC-01。
- [ ] T-02 · work · 依赖 T-01，在 scripts/tests/test_prepare_tools.py、scripts/tests/test_fixed_groups.py 增加身份与故障对照，记录旧行为。V-02、V-03 → AC-02。
- [ ] T-03 · work · 依赖 T-02，在 prepare_tools.py 和必要的 prepare_plan 路径减少已证实的重复步骤，复查 verify_prepared。V-01～03 → AC-01、AC-02。
- [ ] T-04 · work · 依赖 T-03，实跑选定消费者与治理组并交付前后比较。V-04、V-05 → AC-03。
- [ ] T-05 · review · 依赖 T-04，独立复核 V-01～05、AC-01～03 及增量。AC-04。
- [ ] T-06 · merge · 依赖 T-05，冻结核 V-02～05 受影响并集，落 SD-01，交接 Q0-04 和 Q0-06，按 §8 收尾。AC-05。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1354 | plan_revision: 1 | outcome: pass | next: work（待 §4 前置与实施确认）。仅核对设计、脚本、规范、编号、链接与任务追踪关系。§6 全部未执行，无本计划通过数据。后续按实际冻结版本独立复审并核定规范影响字段。

## 10. 待澄清事项

若 1352 或 T-01 显示主要成本来自必要冷编译、缺失输入或测试执行，且无可复现冗余，测试维护者提交证据和替代范围，按 needs_replan 修订后再实施。涉及生产编译器、跨树缓存或资源契约须另行决策。
