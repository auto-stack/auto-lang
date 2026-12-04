---
plan_id: PLAN-1223
status: archived
feature_name: AC 原生值、调度与平台接缝收口
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1067, PLAN-1170, PLAN-1164, PLAN-1180]
supersedes_spec_components: [docs/specs/auto-ac/native-scheduler-and-unwind.md, docs/specs/auto-ac/language-native-lane.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-native, ace-runtime, auto-test-case]
---

# [PLAN-1223] AC 原生值、调度与平台接缝收口

## 0. 变更摘要

2026-12-04，承接 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) T-02/T-03 的原生后端具名差额、[1067](archive/1067-ace-ac-native-async-and-task-parity.md) 的 `native.sched-platform`，并核 `D-1180-01` 的标准配置可达性。实施接缝见 [Design 73](../design/73-ace-m2b-parity-closure.md) §2。

## 1. 目标

把共享前端已接受、确属 M2 必验的值与所有权、调度和平台组合落到实际 AC 机器路径。

## 2. 架构方案

在现有 `Language` 路由及 `sched`、`closures`、`collections` 发射臂内修复。跨臂需要共享表示或所有权时，在实施前补 Design 68/73；`source.sched-argument` 先以结构化诊断找唯一 owner。OS 平台端口复用已受检的原生 shim、导入审计及权限边界。1171 管前门，1224 管具体库 API、包与 FFI，1225 管 `acmod` 的页面发布与卸载。

## 3. 技术栈

`experimental/ace/crates/native/src/{driver.rs,emit.rs,sched.rs,sched_runtime.rs,closures_lower.rs,collections_lower.rs}`，`native/tests/sched_m2_1067.rs`，现有 collections 资源观测。

## 4. 需求分析与背景调查

1068 r19 在普通配置录得 `ace-native` 522 PASS、19 SKIP，仍保留语料中的 `future/deferred`、`unreplied ask`、`singleton`、`RecordView`、owned-element place、`Dyn(List)`、`D-1163-02` 与 `D-1144-03` 等候选项。`emit.rs` 有 `native.sched-platform` 具名门；1180 已交普通平台网络。`D-1180-01` 是 `runtime-dev` 下 `Partition::Io` 预算问题，需按原配置重放确认，普通组结果不代替该档。用户授权立项。

## 5. 详细设计

先复验原行，明确编译路由、产物与运行时证据，标签级去重。对调度、平台和 `future/deferred`，先固定终态、错误传输、实际 OS 服务以及无能力负控；数据与所有权行以脱离错误路径的同型正例证实真实值布局。范围外的原批准边界逐行引用，并将仍需裁定的 required 标为待验。`runtime-dev` 优先核算载入物和原预算归属，容量变更单列设计决策。普通 profile 与开发配置分别取证。

### 规范增量

| delta_id | 操作 | 目标 | 规则变化及理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/native-scheduler-and-unwind.md` | 记录已验调度/平台组合与负控 | AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/language-native-lane.md` | 确认原生值和所有权覆盖及仍需明确的支持边界 | AC-02/03 |

## 6. 测试设计

| 检查 | 区分性验证 | 关联 |
|---|---|---|
| V-01 | `case-ac-language-parity` 重放，逐条标明前端通过与真正失败环节 | AC-01 |
| V-02 | 真实 PE 调度调用已授权平台端口，结果按原 oracle；未授权端口和按规范可观测的不回复/错误终态分别拒绝 | AC-02 |
| V-03 | 复验原公开值及变体行，正确 payload、借用作用域、原 trap/错误分类；失败后保持所有权、释放证据按现有观测 | AC-02 |
| V-04 | `cargo t ace-native case-ac-native case-ac-language-parity`，实际触及 runtime/ABI 再加 `ace-runtime ace-abi`；`collections_paged_coff_hit` 补原 `runtime-dev` 定向重放，保留 8 MiB 现行限额 | AC-03 |

## 7. 验收标准

- AC-01（work）已定位全部输入行及其实际归属，重用 1170/1164 正式收据。
- AC-02（work）本计划负责的 required 调度、值、平台组合通过真实机器产物的正反验收。
- AC-03（review）确认预算、导入、权限、生命周期和受影响组的证据相符。
- AC-04（merge）按 `T-02/T-03` 向 1068 交逐行与定向收据并归档。

## 8. 执行步骤

开工时在可用的任务面板登记任务。专树 `D:/autostack/.wt/lang-1223/auto-lang`，分支 `plan-1223-dev`。

- [x] T-01 重冻后端 required 和运行时边界
  - owner_stage `work`。V-01，和 1171、1224/1225 去重并交付写入面。
- [x] T-02 补调度、平台端口与真实终态
  - owner_stage `work`。在 `emit.rs`/`sched*.rs` 上实证缺口，补 V-02。
- [x] T-03 补 native 值、所有权和混合路由
  - owner_stage `work`。以 V-03 证明设计和只到首错的旧结论分别如何关闭。
- [x] T-04 复验 runtime-dev 容量差额
  - owner_stage `work`。查 `D-1180-01`，在冻结边界内修复可达回归，或提交具名范围及设计决策。
- [x] T-05 复跑固定组、汇总候选收据
  - owner_stage `work`。V-04。
- [x] T-06 独立复核原生证明与资源合同
  - owner_stage `review`。AC-03。
- [x] T-07 合入、沉淀规范并归档
  - owner_stage `merge`。AC-04。

## 9. 复审记录

2026-12-04 `stage: new | plan_id: PLAN-1223 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。

2026-12-04 `stage: review | plan_id: PLAN-1223 | plan_revision: 1 | verdict: pass | commit: plan-1223-dev@3300c6cb6a`：
- **代码与边界**：18 个文件（+457 / -131），未触及 `a2x-python/`、`experimental/ace/aac/` 或 `resources.rs`（8 MiB `Partition::Io` 上限未改）；无 workaround、无调试打印、无弱化 oracle；6 个 `.case.ad` 均 `CRLF=0`。
- **V-04 实测证据**（已折叠入本计划，暂存目录 `plan-artifacts/plan-1223/` 按规定随合入删除）：
  - `case-ac-language-parity`（`t05-ac-lang-run5/results.json`）：**PASS**（`gate_passed=True`, 106.39s），`ac-direct` **528 PASS / 115 SKIP / 0 FAIL / 0 ERROR**（较 T-01 基线 508/135 净增 +20）。
  - `case-ac-native`（`t05-ac-native-run3/results.json`）：**PASS**（`gate_passed=True`, 23.09s, `executed=44`）。
  - `ace-native`（`--lib --test conformance --test sched_m2_1067`）：**324/324 PASS**（101.61s，`sched_m2_1067` 30/30、`put_blob_from_file_matches_put_blob_and_bounds_io_partition` PASS）。
  - `D-1180-01`（`ACE_NATIVE_RUNTIME_MODE=run-debug`）：`collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` **PASS**（1.95s）。
  - `auto-lang-core::test_cases::ac_mn`：**34/34 PASS**（3.46s）。
- **规范沉淀与归档**：SD-01（`docs/specs/auto-ac/native-scheduler-and-unwind.md`）与 SD-02（`docs/specs/auto-ac/language-native-lane.md`）已落盘；代码合并提交 `9bc3f5d4bc`，收据已回填 `PLAN-1068` §8。

## 10. 待澄清事项

T-01 定具体 required 与限额触发点；已有批准的原生边界沿其支持合同，扩大冻结 ABI 或资源上限须先形成决策。
