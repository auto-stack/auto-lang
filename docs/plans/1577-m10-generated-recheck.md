---
plan_id: PLAN-1577
status: drafting
feature_name: m10-generated-recheck
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1576, PLAN-1570]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-complete-semantics, auto-ac/aac-semantic-authority]
current_step: 0
total_steps: 5
---

# [PLAN-1577] M10 · 生成声明的普通回检与后端消费

## 0. 变更摘要

r1 · 接 1576 私有声明及 1570 冻结的 M9 语义，在本轮完整工程内重新绑定、检查和发布。交 1578 可安全重放的路径。

## 1. 目标

相同语义的生成函数与手写函数应产生相同结果，非法引用、借用或效果应在对应的普通检查阶段被拒绝。诊断可追到本次原文。

## 2. 架构方案

把 1576 的候选放回隔离的工程快照。普通 AAC 负责更新受影响的声明和使用者，全部通过后再交给已有 HIR、MIR 与各后端。生成器没有授予语义事实的权限。

## 3. 技术栈

Spark Linux ARM64，AAC 普通语义与受检发布，显式 AACE CLI、AAV、原生与 AA2R。仅规划 auto-lang，显式启用 AACE，保持 RACE 默认、五份手写语法和双轨兼容。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10) · [M10 分案与依赖](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10) · [M9 语义交接](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)。

[语义驱动](../../tests/aac-syntax/semantic_driver.at) 已有 `project_tail`、`run_resource_stage`、`observe_bound` 和 `publish_verified`。[受检发布](../specs/auto-ac/aac-semantic-authority.md) 规定 HIR 与 [实例事实](../../aac/semantics/instances/checked_facts.at) 的共同边界。[显式 CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 的 `run_aace_clean` 连接各产品命令。

[1363](../../crates/auto-lang/test/cases/language/06_functions/references-closures.case.ad#L999) 记录了借用闭包的同步调用和逃逸，后端覆盖不同。T-01 取 1570 实交的受检语义及适用后端为准。回检负例须证明实际到达目标检查阶段，不能把构造失败或后端未支持当作语义拒绝。

## 5. 详细设计

1. 接收未授信的生成声明、来源和读集。沿 `aac/semantics/binding.at::bind_source` 重新解析外部引用，重算候选集合、缺失读取与受影响使用者。保留未改动源码，防止旧绑定或先前的已检查标记让新节点跳过语义阶段。
2. 沿 `typecheck.at`、`resources/` 及实例事实链重新检查类型、泛型约束、所有权、借用、传递效果和目标。未决或冲突均阻止发布。若再次请求生成，沿用同一活动栈和累计预算。首诊定位本次展开原文，相关信息指出生成函数与对应片段。
3. 整体通过后才能生成受检 HIR 和适用的 MIR、ABC 或 Rust 产物。重新核当前代次、授权与目标。检查失败、撤权或发布中断时清理暂存并保留旧良品，旧结果不得冒充当前成功。将手写与生成两套工程交给同版真实工具，分别记录发射、准入与执行。

合入时回填 [M10 进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和 Design 88 的实交边界，单列未验项。

### 规范增量

| delta_id | 操作 | 目标 | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-complete-semantics.md](../specs/auto-ac/aac-complete-semantics.md) | 把现有普通绑定、类型、资源与效果规则覆盖到生成项及其使用者，防止绕检 | AC-01、02 |
| SD-02 | modify | [docs/specs/auto-ac/aac-semantic-authority.md](../specs/auto-ac/aac-semantic-authority.md) | 把生成来源、回检与共同发布关联，仅允许通过检查的当前版本交给后端 | AC-02、03 |

## 6. 测试设计

以下均未执行。T-01 在专树按[共用制备约定](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)核定源版、依赖锁、前端、目标、工具及语料。每轮显式制备同源离线 SDK、CLI 和所需双模式 Gen1，绑定 `M7_C1_DIR`、`AAC1053_GEN1_DIR` 与本案绝对路径。专测拟新增于 `tests/m10/product/1577/`，`OUT` 每轮取 P 下新目录。制备和显式集成分列，新日常单例及包装含子进程与清理各 ≤10 秒。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m10/product/1577/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
export M7_AAV_BIN="$SDK/bin/aav" M7_AA2R_BIN="$SDK/bin/aa2r"
cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-comptime ace-aac-bridge ace-av ace-spark-av ace-spark-a2r ace-facade
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

T-03 的 replay.py 对每组工程分别调用 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE"`，分别追加 `check`、`run`、`build --out "$BIN" --verify-run` 与 `emit-rust --out-dir "$RUST"`，均传 `--project "$PROJECT"`，缓存和输出置于本轮 OUT 下。对 AA2R 产物离线构建并实跑，核子程序结果与包装状态。适用范围按 T-01 记录。

记录输入、实际子进程、返回码、产物摘要、各阶段次数与耗时。零用例、缺观察或回退 RACE 不能通过。首败与重放分记，条件跳过单列。work 与独立 review 均核定向用例、受影响完整组及必要集成。

| 用例 | 输入、实际入口与独立判据 | 验收 |
|---|---|---|
| V-01 | 对手写及生成版 `Doc<int>` 跑真实四入口。初始 42，新增公开 revision=1 变 43，恢复回 42。固定生成函数，仅把调用实参 pages 改为 10，再核结果 12。用带计数的实参确认只在运行期求值一次。另测同名用户函数不触发生成和撤权后无普通调用回退。记录访问字段、受检产物归属、各适用后端的实际运行值。 | AC-01 |
| V-02 | 在合法构造范围内改同名绑定、返回类型、泛型约束和传递效果，另给未决依赖。普通工程与含生成项的工程分别进入绑定、类型或效果检查。核首个失败阶段、原文位置、来源链及后端零派发。另以二次生成形成活动环，核拒绝和修复后再查。 | AC-02 |
| V-03 | 以受限生成函数及其普通调用者组成借用正反例。对照 1363 同步读长度 6 与借用逃逸，再用 1570 合法转交与活动借用冲突。实际记录资源检查所读绑定与拒绝位置。必要的定向变体从 1576 私有边界送入，单列覆盖范围。 | AC-02 |
| V-04 | 同一工程预置可运行的良品，分别在回检、提交前撤权、写入中断处失败。核无新成功页、原件逐字节不变且旧程序可用，重开仍拒错误源。修复后运行新版本并再次重开。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-01 证明普通回检后的产物确实由各适用后端消费。
- AC-02 work · V-02、03 证明手写与生成语义一致，回检拒绝可精确定位。
- AC-03 work · V-04 证明旧产物保全、失败隔离和恢复后实际采用新版本。
- AC-04 review · 停写后独立复核冻结提交、V-01～04、SD-01～02 与 AC-01～03，核对实跑、遗漏、回退和告警，定稿规范影响。
- AC-05 merge · 在最新共同候选复核 §6 适用固定组并集与集成，核周期批验是否到期，更新规范和交接记录，归档并核清理。

## 8. 执行步骤

获准实施且前置合入后，从 Spark 已提交主线建 `~/autostack/.wt/lang-1577/auto-lang` 与 `plan-1577-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1577`、用途与在途状态，组内只读兄弟仓不建链接。主检出只做簿记。

- [ ] T-01 work · 接 1576、1570。核 1570 最终语义与 1576 私有交件。在 `tests/m10/product/1577/` 固定 V-01～04 的成对输入、适用后端、诊断阶段及来源。
- [ ] T-02 work · 接 T-01。在 `tests/aac-syntax/semantic_driver.at` 和 `aac/semantics/` 接入普通回检及错误映射，实测 V-02、03。
- [ ] T-03 work · 接 T-02。在驱动、受检发布及 `m8-aace-cli.rs` 落实交付边界，完成 replay.py，实跑 V-01～04 与 §6，交 1578 结果和保旧对照。
- [ ] T-04 review · 接 T-03。独立重放 §6，按 AC-04 记录结论和复现依据。修复回原树，重核受影响项。
- [ ] T-05 merge · 接 T-04。按 AC-05 复验、合入、沉淀、归档，核材料去向和专树守卫后清理。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1577 r1 · `outcome: pass`（规划）。以 `abb849267f` 的 Design 86 §2.2～3 与 Design 88 §1～2 为起点。用户已确认规划方向，尚未实施或验收。`next: work` 待 r1 获准并核 §8 前置交件。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1577 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1576、1570 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由本案区分可由完整生成路径触达的用例与私有边界变体。必要的合法摘要与非法借用均须实际进入普通检查，若既有支持面不足则列明缺口并回 Design 88。
