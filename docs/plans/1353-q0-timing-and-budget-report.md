---
plan_id: PLAN-1353
status: drafting
plan_revision: 1
feature_name: q0-timing-and-budget-report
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

# [PLAN-1353] Q0-02 · 固定组耗时报告与预算比较

## 0. 变更摘要

r1。让一次普通测试同时提供功能结果和可追溯的耗时明细，避免另跑一遍才能定位退化。

## 1. 目标

在保持原入口选择、资源配置、证据校验与退出语义的前提下，定位慢模块、慢例、准备失效和相对基线的变化。

## 2. 架构方案

复用固定组结果、已有计量和原生事件，增加可选明细与只读比较。以已验证的输入为准，无法计量的阶段明确标缺。

## 3. 技术栈

Python、Cargo 固定组驱动、nextest libtest-json-plus、原生计量、现有 Markdown/JSON 报告。

## 4. 需求分析与背景调查

承接 [Design 81](../design/81-q0-test-cost-and-daily.md) 与 [Q0 路线](../design/strategy/q0-test-optimization-roadmap.md) 的 Q0-02。[仓库总览](../specs/overview.md)用于定位职责，现行行为按 [模块选测](../specs/auto-test-case/module-selection.md)、[ACE 预算](../specs/auto-test-case/ace-regular-test-budget.md)和主线 `d9230278ae` 的源码复核。

本轮仅批准设计与立项。1351、1346～1348 全部完成落主前，禁止 Q0 的发现、准备、计时及测试。按路线核对 M2 候选、债务、数组交付和 1338 初析，取得实施确认后再开工。依赖 [1352](1352-q0-test-cost-baseline.md) 的已复核清单与计量盲区。与 1354 协调 scripts/fixed-tests.py，先交本项接口。 Windows 排除 Linux/WSL，不改外仓，不附加正式压力套件。

[驱动](../../scripts/fixed-tests.py)的 prepare_plan、execute_plan、run_rust、run_python、run_case 与 terminal_results 提供不同层次的证据。[报告器](../../scripts/test-governance/ace_cost_report.py)已有 regular_module、session_report、regular_exit_code 和基线 ID 比较。详见 [ACE 归因](../specs/auto-test-case/ace-cost-attribution.md)。旧记录并不都含启动、清理和逐项墙钟。

## 5. 详细设计

每次正常运行复用已有数据输出简报。新增 `--timings` 显示详细阶段、覆盖变化、慢项前 20、工具构建和命中原因、并发与等待。输出放已有 --out 目录，保留原 results.json 的必填字段和读取方式。含失败和提前退回的运行也要尽可能指出最后完成阶段，禁止发布部分成功。普通入口不自动触发额外发现、测试或全仓扫描。

以单调时钟区间计算独占与重叠，父子累计时间和总墙钟分列。驱动无法观测的 Cargo 外层时间只接受同次外部计时并注明来源。没有外部时间时 daily 的整命令预算标未核实。按组、目标、特征、平台及原生 ID 归属，合并调度显示共同耗时，不能复制到各组后求和。

在报告器新增拟议的 --mode timings，读现有 --run、--out、--json-out、--baseline 和 --baseline-out 参数，沿用原模式。基线按版本化最小字段记录环境、选组、原生身份及值，不自动覆盖；跨提交列新增、移除、同项变化与总时间差。短期文件只在 $P，长期比较从经复审的计划摘要重建，聚合摘要不得冒充逐项基线。阈值按 Design 81 §6 提示，缺基线只给当次绝对值。功能失败、无有效证据、预算超标分开；原 regular/session 的失败条件、退出码和计时边界不变。回填路线及 Design 81 已交范围。

### 规范增量

| delta_id | 操作 | 目标 | 变化及原因 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-test-case/ace-cost-attribution.md | 从既有单次和身份对比扩展到可复核的阶段、同项耗时变化及不可比较条件 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/auto-test-case/module-selection.md | 增加普通简报和 --timings 明细，保留旧入口、资源和退出规则 | AC-03 |

## 6. 测试设计

以下均待执行，所有运行使用 $P 下独立目录。拟新增选项在实现后验证。

| 用例 | 输入或命令 | 观察 |
|---|---|---|
| V-01 | scripts/tests/test_ace_cost_report.py 新增定值夹具，父区间 10 秒，两项各 7 秒、重叠 4 秒 | 累计 14 秒，总墙钟 10 秒。缺清理或外部时钟标缺，空组不判绿 |
| V-02 | `python scripts/test-governance/ace_cost_report.py --mode timings --run <run> --baseline <base> --out <report> --json-out <json>` | 对照新增、移除、同名异目标、配置或负载变化，核提醒边界与区间。基线损坏不静默重建 |
| V-03 | 构造 60、60.001、120、120.001 秒及新增 10、10.001 秒，重放 regular/session。另测子项失败、缺失、重复、首败后重试 | 核原预算档、原退出码与首败。缺证、功能失败不能被快速完成掩盖 |
| V-04 | 对照 `cargo t daily --out <a>` 与 `cargo t daily --timings --out <b>`。另跑 infra-fixed 的 Python 路径、1352 选定的真实 ACE 单组及 TestCase 入口，分步 --prepare-only 和 --run-prepared <prep>/prepared.json | 逐 ID、排除、原预期、配置、子项和退出对等，记录报告附加耗时与输出大小，复核外部时间差额 |
| V-05 | `cargo t infra-fixed infra-ace-cost-report infra-meter --out <new>`，再核受影响消费入口。模拟不可写明细目录和原始运行失败 | 各子项真实终态齐全，不改写原结果，不吞失败或覆盖已提交报告 |

## 7. 验收标准

- AC-01（work）各阶段可追溯，嵌套和并行不重复计入总时间，盲区不填零。
- AC-02（work）基线身份与环境差异可解释，原预算和证据判定保持，越界和缺证均有负控。
- AC-03（work）普通、详细、准备与执行入口可用，选组、终态、资源限额不变，无额外测试执行。
- AC-04（review）独立验算夹具与实测，核明细开销、失败路径、旧调用兼容、警告、格式及 SD-01～02。
- AC-05（merge）冻结受影响组通过，规范、设计、路线与实际行为一致，完成归档清理。

## 8. 执行步骤

拟用 codex/plan-1353-dev 和 C:/Users/zhaop/.codex/worktrees/lang-1353/auto-lang。开工登记 $P = D:/autostack/plan-artifacts/plan-1353/ 的 owner、用途与在途状态，全部输出用独立新路径。主检出只做簿记和按期批量，专树禁链接，跟踪器可用时沿用任务 ID。归档前将命令、退出码、首败、关键数字和哈希折入 §9，对账清理并更新留存登记。移除专树前运行 pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际路径> 并确认 clean。

- [ ] T-01 · work · §4 满足后从 1352 摘要重建输入，在 scripts/tests/test_ace_cost_report.py 固定 V-01～03 正反例，记录旧行为。AC-01、AC-02。
- [ ] T-02 · work · 依赖 T-01，补 scripts/fixed-tests.py 的阶段观测、简报与参数，扩 scripts/tests/test_fixed_groups.py。V-01、V-04 → AC-01、AC-03。
- [ ] T-03 · work · 依赖 T-02，扩 scripts/test-governance/ace_cost_report.py 与测试，完成差异、负控和边界验证。V-01～03 → AC-01、AC-02。
- [ ] T-04 · work · 依赖 T-03，核真实三类 runner 和准备路径，执行 V-04、V-05，记录新旧开销及选择一致性。AC-03。
- [ ] T-05 · review · 依赖 T-04，独立复核 V-01～05、AC-01～03、缺证与规范影响。AC-04。
- [ ] T-06 · merge · 依赖 T-05，冻结提交核 V-04、V-05 的受影响并集，落 SD-01～02，按 §8 收尾。AC-05。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1353 | plan_revision: 1 | outcome: pass | next: work（待 §4 前置与实施确认）。仅核对设计、脚本、规范、编号、链接与任务追踪关系。§6 全部未执行，无本计划通过数据。后续按实际冻结版本独立复审并核定规范影响字段。

## 10. 待澄清事项

如需扩展 Rust 启动器或改变已有机器接口，由测试驱动维护者拿出不可观测边界及兼容性样例，先修订范围。外部计时可独立完成时保持原入口。
