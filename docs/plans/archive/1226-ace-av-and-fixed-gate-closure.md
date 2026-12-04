---
plan_id: PLAN-1226
status: archived
feature_name: ACE M2-B AV 语言与固定门禁残差收口
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-968, PLAN-978, PLAN-1096, PLAN-1145, PLAN-1148]
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-av, auto-test-case, ace-toolchain, test-governance]
---

# [PLAN-1226] ACE M2-B AV 语言与固定门禁残差收口

## 0. 变更摘要

2026-12-04，接 [1068 r19](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 的 AV 残差、调度负例无法进入 worker、ABI/工具链固定组及 SDK 外层进程残留，交 T-02/T-03/T-06/T-07 所需收据。

## 1. 目标

恢复原 required AV 行和固定门禁的有效证据；隔离已有环境红和同源语义差异，确保最终候选保持原通过条件。

## 2. 架构方案

按 [Design 73](../design/73-ace-m2b-parity-closure.md) §3，保现有 AutoDown 解析/adapter、nextest 和 Job 计量的职责。确认是产品缺陷则回对应 owner，夹具、oracle 组装、准备或子进程生命周期由本计划处理。1223 交 AC 调度后端，1224 交机器 ABI/库，1222/1169 按后端消费相关行。1068 用 978 SDK 执行原 T-07 仓外整包验收。

## 3. 技术栈

`crates/auto-test-case/src/author.rs`、`crates/auto-lang-core/src/test_cases/ac_av.rs`、`crates/auto-lang/test/cases/ace-m2/scheduler/scheduler.document.case.ad`、`scripts/test-governance/` 和 `scripts/test-groups.toml`。

## 4. 需求分析与背景调查

已读 r19 原 `gate-t03-t07/results.json`，SHA-256 `9cc57991ef9e0e7650a464baa648dac21621b379d33294bff7caa8767611f5ce`。三条 `av-scheduler` ERROR 原文均为 `scheduler error completions assert no console streams`。作者装配给该 recipe 的省略流填空，adapter 对诊断完成分支却拒所有流断言；旧用例确无显式流段。另有 `ace-abi` 7 条、`ace-toolchain` 4 条按 r19 点名，以及 SDK 50 个子例通过但外层失败。`D-1145-06` / `D-1148-01` 指同一 AV timeout 用例。`D-1145-04/05` 涉及 AV/A2R 的 move 和跨帧错误写回，须重放并从语言规范确定期望。用户授权立项。

## 5. 详细设计

逐红冻结实际环境与执行身份，区分语义、Case 构建、provider 准备及外层门禁。调度负例保原阶段/诊断和空流约定；按已批准的 Case 合同核空期望作用于哪个阶段，让三例真正进入检查阶段，且入口仍能辨别非空输出的违规。`vctip.exe` 按 `D-1108-01` 优先移入受控准备或收束真实子进程生命周期，复用 Job 监控。ABI/工具链红在原固定配置单例重放，责任涵盖 `py_binop_1137`、`http_listen_1195`、`tls_sse_1195`、`source_resources`、`bstr_1064`、`v08_surface_972`、`http_1147_c01_download_a2r` 和 `stdlib_asm_972`，逐项接收已有归属的实跑。已有 A2C PIN 闭合结果直接引用 r19。PyTorch 缺设施或冷启动结果按原环境合同单列，保需复跑项。

### 规范增量

本稿沿用已定作者及进程门禁语义，拟交的是一致性修复与复验，没有预设规范变化。若 `D-1145-04/05` 复验发现合同冲突，先提交对应 Spec 决策，再由工作侧更新 SD 与验收依据。

## 6. 测试设计

| 检查 | 条件与观察 | 关联 |
|---|---|---|
| V-01 | `cargo t case-av-language-parity`，定向复跑原 timeout、move、错误写回及正负对照，保存原 oracle 和实际诊断 | AC-02 |
| V-02 | `cargo t case-ace-m2-scheduler-968`，三例从 ERROR 变为以原诊断判定的通过；空与非空输出的成对负控验证字节规则 | AC-02 |
| V-03 | `cargo t ace-abi ace-toolchain ace-foreign-contract` 与 r19 清单逐一对账，报告真实根因、修复、环境或上游收据 | AC-03 |
| V-04 | `cargo t ace-m2-build` 及实际触及的治理组；子例、外层退出和进程清理均通过。受控留活负例仍能被计量发现与回收 | AC-03 |

## 7. 验收标准

- AC-01（work）同一失败在不同历史计划去重，原 required、诊断、平台与供应商身份冻结。
- AC-02（work）有效的 AV 语义与调度检查按冻结 oracle 收到结果，未定期望保留待验。
- AC-03（work）固定组恢复真实收件能力，原执行/权限/资源门生效，外层进程退出与子结果同验。上游必验故障需具名承接并有补验入口。
- AC-04（review）独立核实测试敏感性、原分母、环境边界和无新增失败。
- AC-05（merge）交 1068 T-02/T-03/T-06/T-07，并合入归档。

## 8. 执行步骤

开工时在可用的任务面板登记任务。专树 `D:/autostack/.wt/lang-1226/auto-lang`，分支 `plan-1226-dev`。

- [x] T-01 重放 AV 和固定组原始失败
  - owner_stage `work`。冻结 Case、provider、命令和候选身份，AC-01。
- [x] T-02 修复 AV required 语义差额
  - owner_stage `work`。按 V-01 核准既定语义，处理等待失败和跨端差异。
- [x] T-03 恢复调度负例有效执行
  - owner_stage `work`。核作者装配与 `ac_av.rs` 的合同，V-02。
- [x] T-04 复验 ABI 与工具链红项
  - owner_stage `work`。V-03，已有生产 owner 的可复现红指回唯一修复任务。本计划处理验证基础设施。
- [x] T-05 收束 SDK 门禁子进程
  - owner_stage `work`。V-04，按 `D-1108-01` 同步影响到的既有消费者，回填 978 候选复验输入。
- [x] T-06 独立复审判据敏感性与资源门
  - owner_stage `review`。AC-04。
- [x] T-07 合入、交验收收据并归档
  - owner_stage `merge`。AC-05。

## 9. 复审记录

2026-12-04 `stage: new | plan_id: PLAN-1226 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。已查原始报告/源码，本计划验证待执行。

2026-12-04 `stage: review | plan_id: PLAN-1226 | commit: 0d06765ba0 | outcome: pass | reviewer: 6d0cd544-6ff3-4ebc-b9fa-e6baf63ddb7b`：
- **T-02（`D-1145-06`/`D-1148-01` + `D-1145-04/05`）**：`ResolvedProgram` 暴露 `age_future: bool` 并在 `adapter.rs:6459` 以 `self.program.age_future` 区分 AGE 文档 `~T` 与普通 Auto 调度 `~T`；`ace-core --test conformance ordinary_auto_deferred_fn_without_tasks_verifies_cleanly` 1/1 PASS；`legacy.cookbook.asynchronous.002_timeout:av` PASS；`case-av-language-parity` **621 PASS / 296 SKIP / 0 FAIL / 4 ERROR**（4 ERROR 均为 `py.*` torch `av.resource.execution-wall`）。`D-1145-04` 保持双端 oracle 通过；`D-1145-05` 仍留 AV 语言 owner OPEN。
- **T-03（调度负例）**：`crates/auto-test-case/src/author.rs:1915-1918` 仅对 `Completion::Success` 填零字节默认流；`auto-test-case` 全组及 `case-ace-m2-scheduler-968` **11/11 PASS**（exit 0）。
- **T-04（ABI/TLS）**：`toolchains.json` 与 `test-groups.toml` 接入 `tls-stream-provider`（`ACE_TLS_STREAM_PROVIDER_DLL`）；`ace-foreign-contract` **59/59 PASS**；`ace-abi` 中 `tls_sse_1195` 两用例功能均 PASS（`7.274s`–`9.851s` 与 `7.341s`，并发负载下偶超 10s 门），`py_binop_1137` 为基面已有 `PLAN-1169` 范围（未动）。
- **T-05（`D-1108-01`）**：`ace_core::link::run_contained_output` 为 `ace-m2-build/src/driver.rs` 补 per-invocation `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 收束；`test_native_meter.py` **11/11 OK**（`native_meter.py` 未弱化）；`ace-core --lib link::` **17/17 PASS**（含 `run_contained_output_reaps_surviving_grandchild`）；`ace-m2-build` **50/50 PASS**（exit 0，零残留子进程）。
- **合入归档**：`plan-1226-dev`（`0d06765ba0`）已合入 `master@5634a52539`，收据已交付 `PLAN-1068`。

## 10. 待澄清事项

T-01 核 `D-1145-04/05` 的原 required 与语义合同。若需更改可观察语义/判据，先确认决策并保留原行。`D-982-01` 的发行边角沿其既有 owner，仅接入确属 1068 原 required 的部分。
