---
plan_id: PLAN-1352
status: drafting
plan_revision: 1
feature_name: q0-test-cost-baseline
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

# [PLAN-1352] Q0-01 · 固定组成本基线与日常覆盖审计

## 0. 变更摘要

r1。调查从输入命令到获得可信结果的完整成本。交出可复核的模块清单、热点、成本缺口及 daily 选例草案。本计划只测量和记录。

## 1. 目标

逐个说明各固定组耗时、慢在何处、能覆盖哪些回归。为工具准备、执行优化和日常选例提供排序依据。

## 2. 架构方案

冻结一个数组合入后的候选。先按注册表分类，再用现有入口测量，最后按命令、模块、工具、原生测试和子检查关联。正式批量沿原主检出规则，单组不自动展开其他消费者。

## 3. 技术栈

PowerShell 外部单调计时、Cargo、nextest、scripts/fixed-tests.py、scripts/test-governance/ace_cost_report.py。临时采集脚本只在 $P。

## 4. 需求分析与背景调查

承接 [Design 81](../design/81-q0-test-cost-and-daily.md) 与 [Q0 路线](../design/strategy/q0-test-optimization-roadmap.md) 的 Q0-01。[仓库总览](../specs/overview.md)用于定位职责，现行行为按 [模块选测](../specs/auto-test-case/module-selection.md)、[ACE 预算](../specs/auto-test-case/ace-regular-test-budget.md)和主线 `d9230278ae` 的源码复核。

本轮仅批准设计与立项。1351、1346～1348 全部完成落主前，禁止 Q0 的发现、准备、计时及测试。按路线核对 M2 候选、债务、数组交付和 1338 初析，取得实施确认后再开工。 Windows 排除 Linux/WSL，不改外仓，不附加正式压力套件。

[固定组表](../../scripts/test-groups.toml) 中 daily 只选 auto-lang --lib，ace 为四组集合，all 由独立标记决定。核对 [1350](archive/1350-checked-vue-web-function-bindings.md) 的 ace-av 准备失败和超时、[1336](archive/1336-m2-retirement-tail-and-joint-acceptance.md#parity-receipts) 的线程争用线索和 1351 最终结果。1108 的 28 组为历史口径，按实际注册表重建当前分母。

## 5. 详细设计

以 configuration、select、invocations 建立组 → 工作区/参数/特征 → 目标/表达式 → 工具清单。逐项标出普通职责、聚合、专项、平台排除、忽略、零匹配和重叠；Rust、Python、TestCase 分列。每个适用常规职责组独立计量，组合结果不能拆作单组成绩。显式工具链、原始宿主重放、实验及正式压力按原条件分类。

按设计 §3 记录冷启动、热启动、增量。全体常规组测热，首个冷树及修改后增量集中在 daily、ace-source 和实测最大热点。只在专树施加并撤回本计划的可识别小改，核对差异归零。记录实测开始状态，已有依赖的首次启动标部分复用。按墙钟占时与调用次数列出前 20，累计并发时间不折算节省。缺失数据标明原因、补测责任和阻塞项。

交付表放 §9，包含逐组分母、成本、状态、原始哈希、首败、优化优先级及 Q0-06 日常候选的责任域、真实 ID、预期、负控与完整组。回填路线，向 1353/1354 交可再生输入说明，后续不依赖已清理的日志。

### 规范增量

无 SD 项。只记录基线与差异，不调整预算、入口、代码或过滤条件。

## 6. 测试设计

以下均待执行，$P 见 §8，所有运行加外部计时。

| 用例 | 命令与检查 | 预期 |
|---|---|---|
| V-01 | `cargo t --list` 与各入口 `cargo t <组> --select-only` 对照 TOML、配置和 1351 清单 | 同名组唯一，集合差异有解释，未执行不计通过 |
| V-02 | 同一专树 `cargo t --out "$P/default"`、`cargo t daily --out "$P/daily"`，两入口各取有效热记录，冷启动单列 | 比较目标、过滤、ID 与子项，给出 60 秒差额和缺失责任域 |
| V-03 | 非 ACE 用 `cargo t <组> --out <新目录>`。ACE 用 `cargo t <组> --prepare-only --out <prep>` 后 `cargo t <组> --run-prepared <prep>/prepared.json --out <run>` | 按 §5 逐组对账。先查 ace-av、ace-a2x、ace-source，再查 a2r-std、auto-media-core、auto-tool-execution 和基础设施组。记录归档、预热、失败、清理 |
| V-04 | `python scripts/test-governance/ace_cost_report.py --mode regular --run <run> --out <新报告>` 核适用单组，核原始终态与计量。对副本模拟缺结果、输入漂移 | 不完整或失效证据不得计绿。对照一次分阶段时间与外部墙钟并解释残差 |
| V-05 | 按 §5 复核冷/增量。ace 聚合沿 V-03，all 核同版批量收据，缺证按批量规则安排主检出窗口 | 聚合时间独立列出。确认配置及资源限额生效，超时、无结果与失败分别归责 |

## 7. 验收标准

- AC-01（work）全注册表逐行有归属，日常、单组、聚合和显式范围可复算。
- AC-02（work）普通组各有终态及时间或具名未完成记录。必测缺证需补齐，失败不得作为性能基线。
- AC-03（work）可复核热点和至少一个阶段拆解，交出 daily 覆盖差距和按证据排序的后续任务。未达目标与功能失败分别登记。
- AC-04（review）独立核分母、环境、负控、原始首败、数字、遗漏和零产品差异。
- AC-05（merge）冻结提交身份与输入无漂移，摘要可独立读取，交接、归档与清理完成。

## 8. 执行步骤

拟用 codex/plan-1352-dev 和 C:/Users/zhaop/.codex/worktrees/lang-1352/auto-lang。开工登记 $P = D:/autostack/plan-artifacts/plan-1352/ 的 owner、用途与在途状态，全部输出用独立新路径。主检出只做簿记和按期批量，专树禁链接，跟踪器可用时沿用任务 ID。归档前将命令、退出码、首败、关键数字和哈希折入 §9，对账清理并更新留存登记。移除专树前运行 pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际路径> 并确认 clean。

- [ ] T-01 · work · §4 成立后核 scripts/test-groups.toml 与 scripts/fixed-tests.py::select，冻结分母及环境。V-01 → AC-01。
- [ ] T-02 · work · 依赖 T-01，核 crates/auto-lang/src/lib.rs 及日常实际 ID，标注缺口。V-02 → AC-02。
- [ ] T-03 · work · 依赖 T-02，按 §5 运行单组和必要聚合，逐项核选择、执行和清理。V-03、V-05 → AC-02。
- [ ] T-04 · work · 依赖 T-03，核成本报告及负控，填 §9 并交付候选表。V-04、V-05 → AC-03。
- [ ] T-05 · review · 依赖 T-04，独立复核 V-01～05 和 AC-01～03，扫描未授权延期、警告与残留。AC-04。
- [ ] T-06 · merge · 依赖 T-05，通过后核冻结身份，漂移只补受影响测量，回填路线并按 §8 收尾。AC-05。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1352 | plan_revision: 1 | outcome: pass | next: work（待 §4 前置与实施确认）。仅核对设计、脚本、规范、编号、链接与任务追踪关系。§6 全部未执行，无本计划通过数据。后续按实际冻结版本独立复审并核定规范影响字段。

## 10. 待澄清事项

若遇到历史组已经失效、无法归属或缺少原始判据，测试维护者对照 1351 和对应模块交付，给出适用性证据。无法裁定的必测项保持未完成，不直接从分母删除。
