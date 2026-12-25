---
plan_id: PLAN-1437
status: archived
feature_name: "M4 · AACE 持久会话缺失前端身份时的严格恢复"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 5
total_steps: 5
---

# [PLAN-1437] M4 · AACE 持久会话缺失前端身份时的严格恢复

## 0. 变更摘要

接 [1431 的 F-08](../reports/plan-1431.md)。为 AACE 消费方增加显式的严格恢复入口，阻止没有前端身份的旧单元在这个入口被热用。保留原 AV 兼容入口。

## 1. 目标

同一份源码、项目、能力和编码下，缺前端记录时有可观测的冷建原因和零旧单元。冷建成功后下一进程可用新记录和当前单元热重开。

## 2. 架构方案

在 `crates/av/src/session.rs` 复用 `restore_with_codec` 的实际判定与冷建路径。增加显式选择严格策略的会话入口，供 `tests/incremental/tests/session_restore.rs` 的 AACE 消费场景使用。策略只在前端记录缺失时分流。两个入口共享已有记录校验、清单及逐单元检查。

## 3. 技术栈

Rust AV 持久会话、Auto 增量策略对照。Spark Linux ARM64。按[执行指南](../guides/m35-spark-execution.md)核专树，显式从 `aace-dev` 分出 `plan-1437-dev` 到 `~/.codex/worktrees/lang-1437/auto-lang`。同组依赖用真实只读检出，不建链接。登记 `P=~/autostack/plan-artifacts/plan-1437`，计划进度记在 Spark `master`。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-parallel) · [第三批排期](../design/strategy/v06-m4-delivery-roadmap.md#spark-third) · [aac-incremental-driver](../specs/auto-ac/aac-incremental-driver.md)

按 `master@4cfe1e5ff` 的文档和 `aace-dev@7018b42c7` 的实现调查。 依赖 1431 已交的持久会话。 本轮仅立案，确认后才实施。

- `FrontendIdentity::current` 来自实际 scalar 语法、wire schema 和能力集。`admit_frontend_record_at` 区分 Rejected、Absent、Admitted。现有 Absent 进入 `restore_admitted` 后才计数，`real_restore_gate_refuses_checksum_other_frontend_and_switches` 对旧库只查身份计数。仅看返回值无法区分冷热。
- `crates/av/tests/cases/function_reclamation.rs::f11_manifest_matched_absent_and_rejected_paths` 在缺会话清单时要求部分库仍能热读。前端记录和清单是两个独立条件。保留 PLAN-828 和 1431 的兼容行为。
- 仅写上述会话实现和受影响的恢复测试。无需事件、1432 结果或 Parser 新包。这里验证 AV 的真实持久化，生成模块六轴和 AGE 持久会话仍须各自取证。

## 5. 详细设计

1. 先在同一持久库的副本中分别移除前端记录、清单根、两者。保留原件，记录原入口的计数、实际执行值与重开结果。
2. 严格入口先核前端记录。缺失则单列原因，拒绝读取旧清单与单元，调用现有持久冷建。损坏和错身份保留原有具名原因，不能降级成缺失。记录相同才进入原清单和单元策略。旧签名、旧调用者与磁盘格式不变。
3. 核查 `warmup_persisted_with_codec` 的写回顺序。禁止只补写身份文件就承认旧单元。冷建失败须返回失败，保持现有会话可执行，残留不能被下一次严格恢复误认。用真实重开验证修复和后续编辑。交付后回填第三批中适用的调用者和兼容边界。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 缺身份仅有兼容恢复 → AACE 可选严格冷建、可区分拒因和重开命中 | 旧格式无法证明前端一致 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。work 先跑具名反例和受影响完整组，review 独立沿真实路径复核，merge 在冻结提交核验受影响组并集，按实际依赖增补。记录输入、首败、重放、发现数、执行数、跳过及耗时。空集和平台排除不计通过。

`cargo test --offline -p ace-aac-incremental-conformance --test session_restore`，`cargo test --offline -p ace-av --test conformance f11_manifest_matched_absent_and_rejected_paths`，`cargo t ace-aac ace-aac-incremental ace-av ace-spark-av`。若完整组含 Windows 依赖，列阻断、补跑可用入口并交 M4-W。

| ID | 实际入口与变异 | 观察值 |
|---|---|---|
| V-01 | 用现有 SOURCE，main → a → b 返回 3。持久化后删除副本的 `frontend-identity.env`，分别从旧入口和新入口恢复 | 匹配原库热收 3 个单元。旧入口保持 absent 行为。严格入口 absent=1、前端命中=0、旧单元=0、未走热清单，执行为 3。以冷建产物重开后前端和清单均命中且热收 3 个单元 |
| V-02 | 只去清单、同时去两者、改校验、合法异身份、能力与 codec 切换 | 只缺清单且前端匹配时保持逐单元路径，原 F-11 仍返回 28。双缺严格先拒缺身份。错件均按对应原因拒热，不能被兼容入口偷偷接手 |
| V-03 | 无身份副本用非法源码触发冷建失败，核原会话。恢复合法输入后编辑 b 为 4，再重开 | 未把失败状态发布为有效记录，原会话仍返回 3。恢复、编辑、重开与独立冷建均返回 4。去掉严格分支须使 V-01 变红 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明真实路径区分两类缺件与兼容策略。
- AC-02 · work · V-03 和 V-01 的下一次读取证明拒绝、修复、复用和执行一致。
- AC-03 · review · 复核上述路径、负控可辨性、格式与告警、SD-01，标明尚未采用的调用者。
- AC-04 · merge · 冻结复验，记录研发提交、批量到期情况及两端影响，按仓规归档清理。

## 8. 执行步骤

- [x] T-01 · work · 在 `tests/incremental/tests/session_restore.rs` 复制真实库，建立两类缺件的原入口证据和严格预期。V-01、V-02，AC-01。
- [x] T-02 · work · 接 T-01，在 `crates/av/src/session.rs` 增加严格选择与共用恢复分支，用实际消费测试接入，复核 F-11。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，补冷建失败、下一进程重开、编辑与原库隔离用例，运行 §6。V-01～03，AC-02。
- [x] T-04 · review · 独立复核所有恢复分支、旧调用者、计数与实值。AC-03。
- [x] T-05 · merge · 通过后仅合回 `aace-dev`，记录 SD-01 适用分支、报告及清理结果。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1437 r1 · outcome: pass · next: work（确认后从 T-01 开始）。以 §4 提交和本案 r1 作为提案基线。尚未实施或运行验收。

2026-12-23 · stage: work · PLAN-1437 r1 · outcome: execution_done · worktree: `~/.codex/worktrees/lang-1437/auto-lang` · branch: `plan-1437-dev` · base: `aace-dev@ef7e6bf27` · commit: `2a52349cf` · next: review（T-04）。
- 改动：`crates/av/src/session.rs`（新增 `FrontendRestorePolicy::{Compat, Strict}`、`restore_strict`、`restore_strict_with_codec`、`restore_with_policy`，严格冷建启用 `reject_conflicting_units` 防止同键旧单元冲突被静默采用并阻止写清单/身份）、`tests/incremental/tests/session_restore.rs`（新增 V-01/V-02/V-03 三例）、`docs/specs/auto-ac/aac-incremental-driver.md`（SD-01，列全未切换至严格策略的调用方）。
- 验证（Spark Linux `aarch64`，debug/test 档）：
  - 定向：`session_restore` 9/9 PASS（`3.066s`），`f11_manifest_matched_absent_and_rejected_paths` 1/1 PASS（`0.233s`）。所改文件零新增告警。
  - 冻结并集 `verify-final`（`source_state == prepared_source_state == 0398046738850935e063e2e46c8c5edbdaf7e9c28c19c2545fd385570585ba1a`，`gate_passed: true`，prep `3.877s` / driver `59.905s` / wall `60.675s`，并发等待 `lang-1438` 约 4.5 min）：`ace-aac` 28/28（`4.865s`）、`ace-aac-incremental` 29/29（`3.144s`）、`ace-spark-av` 4/4（`46.720s`）。
  - 新用例耗时（均 `<= 10.000s`）：`strict_restore_refuses_absent_frontend_record_and_heals_on_reopen` `0.127s`、`strict_restore_cold_failure_preserves_session_and_rejects_residue_then_edits_to_4` `0.194s`、`strict_restore_distinguishes_manifest_absent_both_absent_and_corrupt_or_switched_records` `0.229s`。
  - `ace-av` 消费端直跑：`cargo nextest run --offline -p ace-av --test conformance --config-file .config/nextest-full.toml -E 'test(/^(av_wire_incremental|function_incremental|function_incremental_b1|function_incremental_mig|function_incremental_r1|function_reclamation)::/) and not test(/(^|::)performance::/)'` → 136/136 PASS（`1.685s` / 总 `10.947s`）。
  - **Windows 工具阻断（交 `M4-W`）**：`cargo t ace-av --prepare-only` 在 Spark 失败于 `scripts/test-governance/toolchains.json` 硬编码 `ace_trace_runtime.lib`（Spark 产 `target/runtime-dev/libace_trace_runtime.a`，同 PLAN-1425 已知阻断）。未改工具治理脚本，按 §6 补跑可用入口并交 `M4-W`。

2026-12-23 · stage: review · PLAN-1437 r1 · outcome: pass · reviewed_commit: `2a52349cf` · reviewer: independent research subagent (`b7be5110-d1f2-4e21-902d-f935fec54ca5`) · report: [`docs/reviews/plan-1437.md`](../../reviews/plan-1437.md) · next: merge（T-05）。

2026-12-23 · stage: merge · PLAN-1437 r1 · outcome: pass · landed: `aace-dev@c0db8f28f`（自 `e279d405a` 快进，`git range-diff` 与 `2a52349cf` 等价）· report: [`docs/reports/plan-1437.md`](../../reports/plan-1437.md) · 变基后复跑 `verify-rebased`（`source_state == aa68840cd3c9f6d0817704d4ba3c0c3979b8d500fc759a7ff64add5c2bdf7c6a`，prep `20.296s` / driver `60.154s` / wall `60.923s`）：`ace-aac` 28/28（`4.886s`）、`ace-aac-incremental` 29/29（`3.136s`、V-01 `0.136s` / V-03 `0.144s` / V-02 `0.215s`）、`ace-spark-av` 4/4（`46.708s`），`gate_passed: true`。批量回归：1437 非 10 倍数且未收口 M4，不触发 `cargo t all`。

2026-12-23 · stage: cleanup · PLAN-1437 r1 · outcome: cleaned · archived_commit: `ded59cd2e` · 守卫检查零软链、工作树干净、`plan-1437-dev` 为 `aace-dev` 祖先；已移除 `/home/zpm/.codex/worktrees/lang-1437`、分支 `plan-1437-dev` 及暂存 `/home/zpm/autostack/plan-artifacts/plan-1437`（230 文件 / 1878937904 字节），并刷新 `.retention/policy.json`（无 hold）。

## 10. 待澄清事项

若同键旧单元使冷建后仍读回旧值，AV 负责人先定位写入冲突并以真实下一次恢复证明已解决。磁盘格式迁移、修改既有默认策略须另行决策，本案保留失败记录。
