---
plan_id: PLAN-1222
status: archived
feature_name: A2R 同源语言残差收口
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1168, PLAN-1116, PLAN-968]
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-a2r/project-runtime-and-distribution.md, docs/specs/ace-migration/m2-scheduler.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-a2x-rust, ace-core, auto-test-case]
---

# [PLAN-1222] A2R 同源语言残差收口

## 0. 变更摘要

2026-12-04 接 [1168 归档](archive/1168-ace-a2r-av-autodown-parity.md) 的 `D-1168-01…05`，向 1068 T-02/T-06 交细化的 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 收据。

## 1. 目标

恢复仍属 A2R 必验的生成器跨挂起别名、任务与包静态分支语义，保持 AV 原用例及独立预期。原账为 12 条，按候选重放确认。

## 2. 架构方案

遵循 [Design 73 §3](../design/73-ace-m2b-parity-closure.md) 与现有 A2R Checked HIR → Rust fileset → 真实构建运行。生成器局部借用表示优先复用已有关联值，生产方先证明跨挂起和最后持有者释放；涉及 904 冻结表示再完成相应设计。调度错误通过既有任务结果路径归入语言错误，按规范区分进程故障。工程缺口与 1171 对照，共享 resolver 差额只由一个计划修复。

## 3. 技术栈

`experimental/ace/crates/a2x-rust/src/{lower.rs,lower_coll.rs,rt.rs,sched_rt.txt}`、现有包前门、`case-a2r-language-parity`。

## 4. 需求分析与背景调查

[债务清单](KNOWN-DEBT-AND-RISKS.md) 和 1168 复审记录确认 6 条生成器、5 条调度、1 条包绑定。67 条 Python provider 由 1169 对账。已有标量 list-global 等范围仍按原合同。用户授权制定后继方案。

## 5. 详细设计

把 `D-1168-01` 的 6 行挂到生成器暂停、恢复、正常/嵌套关闭下的调用方可见修改；`02`/`03`/`04` 涵盖跨线程 catch、两条变体消息、无回复收敛和跨任务顺序。若 `typed-handle-return` 断言超出现有并发合同，提交独立规范/判据裁定，保留现有证据，不以重放偶然顺序关闭。`05` 保留两臂原包和单臂对照，确认死臂所需的语义并修确认为 A2R 的问题。

### 规范增量

| delta_id | 操作 | 目标 | 规则变化及理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` | 记录生成器跨挂起借用的生命周期和可观察修改 | AC-02 |
| SD-02 | modify | `docs/specs/ace-migration/m2-scheduler.md` | 写明已验 A2R 错误与消息传递、顺序和终态 | AC-02 |
| SD-03 | modify | `docs/specs/auto-a2r/project-runtime-and-distribution.md` | 补正式包静态分支入口与诊断范围 | AC-02 |

## 6. 测试设计

| 检查 | 真实 Rust 产物验证 | 关联 |
|---|---|---|
| V-01 | 六条原生成器行，关闭后原列表可见且 finally 只执行一次；新增表示以无别名、释放/嵌套关闭作对照 | AC-02 |
| V-02 | `recovery-after-error` 返回 42；两条消息分别验 tag/载荷；`unreplied` 具名终止；按批准并发合同判断顺序 | AC-02 |
| V-03 | `assembly-namespace-package` 返回 42（若确认适用）；选中分支的真缺模块仍拒绝；单臂原对照通过 | AC-02 |
| V-04 | `cargo t case-a2r-language-parity case-av-language-parity ace-a2x`，包变更加 `ace-m2-build`，共享前端改动加受影响组与 AC 定向回放 | AC-03 |

## 7. 验收标准

- AC-01（work）逐行定位 `D-1168-01…05` 的原检查、首错、适用性和 owner。
- AC-02（work）全部适用行真实生成、构建和运行通过；范围裁定逐行有来源。
- AC-03（review）核 V-01…04、运行时表示、负例及原 AV 检查无新增回归。
- AC-04（merge）按正式候选身份向 1068 交付，沉淀规范并归档。

## 8. 执行步骤

开工时在可用的任务面板登记任务。专树 `D:/autostack/.wt/lang-1222/auto-lang`，分支 `plan-1222-dev`。

- [x] T-01 重放十二条原差额并冻结环节
  - owner_stage `work`。用 1168 原 replay 和 `case-a2r-language-parity` 保 Case/Check、oracle 及 Rust 编译身份。AC-01。
- [x] T-02 补齐生成器跨挂起列表别名
  - owner_stage `work`。验证生成器状态表示与所有权，必要时先更新设计。V-01。
- [x] T-03 补齐调度错误、载荷和终态
  - owner_stage `work`。在现有 `sched_rt.txt`/lowering 对接，顺序争议按 §5 处理。V-02。
- [x] T-04 补齐 A2R 静态分支包行
  - owner_stage `work`。消费共享绑定结果，补 A2R 所属接缝。V-03。
- [x] T-05 复验语言固定组并交逐行结果
  - owner_stage `work`。V-04。
- [x] T-06 独立复审生成器、消息及包语义
  - owner_stage `review`。AC-03。
- [x] T-07 合入、沉淀规范并归档
  - owner_stage `merge`。AC-04。

## 9. 复审记录

2026-12-04 `stage: new | plan_id: PLAN-1222 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。

### 2026-12-04 验证与收尾摘要（`plan-1222-dev@cb17ab6c5c` → `master@fd5a9f0521`）

- **V-04 冻结验证并集**：
  - `case-a2r-language-parity`（`python scripts/fixed-tests.py --run-prepared .../v04-a2r-prep/prepared.json`）：**544 PASS / 296 SKIP / 0 FAIL / 0 ERROR**（`1200 NOT_RUN`，exit 0；较基线 533 净增 +11）。
  - `ace-a2x`（`python scripts/fixed-tests.py --run-prepared .../v04-a2x-prep/prepared.json`）：**443/443 PASS**（exit 0；含 `coll::tests::collections_and_language_runtime_sources_both_compile_with_rustc` 与 `coll::tests::lang_list_alias_shares_mutations_and_frees_cleanly`）。
  - `case-av-language-parity`（`python scripts/fixed-tests.py --run-prepared .../v04-av-prep/prepared.json`）：**623 PASS / 296 SKIP / 0 FAIL / 2 ERROR**（`1119 NOT_RUN`，exit 2；仅 2 条既有 `py.*` torch infra 超时 `py.slicing.1127.numpy-torch` 与 `py.float-args.1129.torch-lr-computed`，零新 AV 回归）。
- **12 条历史差额逐行处置（`D-1168-01..05`）**：
  - `D-1168-01`（6 条生成器 `14_generators/yield-close.case.ad`：`090`/`120`/`190`/`200`/`260`/`270`）：**全部晋升 PASS**（language 通道引用计数 `A2xListBox<E>` + `a2x_coll_list_alias` + `Drop`、`.clone()` 保持深拷贝、904 非 language 通道字节不变；`RStmt::LabeledLoop`/`LabeledBreak` + `WrapInterceptData.label` 修复嵌套 `close` 错误传播）。
  - `D-1168-02`（`av.parity.1090.recovery-after-error`）：**晋升 PASS**（`SchedValue::LangErr` + `a2x_sched_await_lang`/`a2x_sched_await_any_lang`）。
  - `D-1168-03`（`legacy.23_actor.007_named_variants`、`legacy.23_actor.012_external_enum_msg`）：**全部晋升 PASS**（`SchedValue::Any(SendAny)` + `a2x_v_any`/`a2x_un_any` + `a2x_dyn_deep`）。
  - `D-1168-04`（`av.parity.1090.unreplied`）：**晋升 PASS**（`TASK_REPLY` 在 `a2x_sched_recv()`/`a2x_sched_stopping()` 清空，立即释放回复端）；同组 `av.parity.1090.typed-handle-return` 记为**并发合同边界**（A2R 用 OS 线程 `std::thread::spawn`，跨任务 `one\ntwo` 打印序不纳入，未以偶发重放序启用）。
  - `D-1168-05`（`av.parity.1091.assembly-namespace-package`）：**晋升 PASS**（`ac_a2r_lang.rs` `BTreeSet` 去重包推导；单臂与缺模块负控继续通过）。
- **T-06 独立复审**：`Independent Plan Reviewer`（`e9a59435-d96f-45ad-ae3b-187cd46c768a`）返回 **`verdict: pass`**——核实 9 文件 diff、`!language` 904 通道隔离、3 个 `.case.ad` LF 换行与无弱化 oracle、`typed-handle-return` 边界、V-04 三份 `results.json` 与 `wt-guard.ps1` `clean`。
- **规范沉淀与清理**：已沉淀 SD-01..03 至 `ordinary-language-and-stdlib.md`、`m2-scheduler.md`、`project-runtime-and-distribution.md`；合入 `master@fd5a9f0521`；移除 `.wt/lang-1222/{auto-lang,auto-down}`（`wt-guard.ps1` 均 `clean`）、分支 `plan-1222-dev` 与 `D:/autostack/plan-artifacts/plan-1222/`。

## 10. 待澄清事项

跨任务打印序是否为本条 required，以及生成器是否必须拓宽共享 904 表示，均由定向回放后形成可审查的决定。决策仅影响相关行。
