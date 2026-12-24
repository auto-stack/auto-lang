---
plan_id: PLAN-1443
status: archived
completion_kind: delivered
feature_name: "M5 · AACE 工程检查会话与结果持有期"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 3
total_steps: 5
---

# [PLAN-1443] M5 · AACE 工程检查会话与结果持有期

## 0. 变更摘要

在 Auto 层提供工程检查会话，接真实生成版工程结果，验证取消、换代、跨会话隔离和最后一次释放。为后续 AGE、LSP 服务化确定结果所有权。

## 1. 目标

打开两个会话，交错检查同一路径。旧持有者仍可读取自己取得的完整旧结果，但旧请求不能覆盖新文档。最后一次释放后，过期句柄不能读到复用槽的新数据。

## 2. 架构方案

以 [Design 79](../../design/79-amp-unified-meta-programming.md#amp-m4-m6) 为依据。分开检查请求是否可发布和已交付结果是否还存活。复用 1431 的生成版与快照判断，在 Auto 内新增不暴露底层容器的会话和结果操作。

## 3. 技术栈

Auto 源码、AV 装配、Rust 真实工程驱动与独立状态转换用例。Spark 同进程可控交错，不要求原生并发 ABI。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-service-boundary.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../../design/strategy/v06-m5-delivery-roadmap.md#spark)

[1431](../../reports/plan-1431.md) 的 `aac/source/project_diagnostics.at` 已有 `documents_key`、`snapshot_key`、`admit_result`、`receive_publication` 及真实 `project_check` 行。它们没有规定检查结果由哪个会话持有多久。`crates/auto-ace-session/src/lib.rs` 的交互操作与 `crates/aac-bridge/src/protocol.rs` 的执行协议各有既定职责，均不扩展为本案的结果句柄。

**并行边界。** 独占 `aac/driver/check_session.at` 和 `tests/aac-syntax/tests/m4/editor_diagnostics.rs` 的新增会话用例。只读 1431，独立于 1440 的进程协议、1430 的事件及 1432 的对照，不改 `mod.rs`、宿主库、UI 或 AV。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。可与其余三案并行。核本机检查会话的实现归属，接口设计防止跨实现沿用结果。1440 已交，组合与真实双轨仍在后续验收。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 定义打开、提交、完成、取消、取结果、保留、释放、重置和关闭的状态表。每个请求绑定会话代、请求序号、入口及所有文档版本和打开代、配置、真实前端身份。用不同的有效会话标识隔离同路径同版本，禁止旧代回绕复用。
2. 接 `project_check` 生成的完整文件表、源码及诊断行。完成时先核请求归属和当前代，再按原准入条件判断。未发布结果不得改写上一版，成功无诊断才清空。重新检查和关闭阻止新持有及发布，已显式持有的只读结果在最后释放前仍可读。陈旧、跨会话及重复释放分别拒绝，不能影响其他持有者。
3. 按独立持有凭据跟踪引用，最后释放时解除对结果缓冲的引用并使旧凭据永久失效。保留实际行和原始字节切片的读回用例，检查槽复用和异常路径。交付状态表、限制和后续跨进程映射要求，暂不承诺线程安全或对外指针布局。

交付时在上述路线回填提交、已验证的调用者、剩余接入和 M8.5 适用项，单独标明研发线与产品线的适用范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | 单次快照准入 → Auto 工程会话的请求代、持有和释放规则 | 防止迟到覆盖或旧句柄误读新结果 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::editor_diagnostics`，`cargo t ace-aac-frontend ace-aac-incremental`。用 `project_diagnostics_closure` 加载新增模块，经真实 AV 装配调用，以独立文件字节和预定交错顺序核对。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 同一 `ws` 工程 A 的 util 返回 `nosuch`，取两份持有凭据。B 改为返回 1 并先完成，再让 A 的旧请求到达 | B 发布零诊断，晚到请求拒发。旧持有者仍定位 `util.at` 的 `[28,34)` 并读到 `nosuch`。V-02 同快照反序例去掉请求代检查后须失败 |
| V-02 | 同快照连发两次并反序完成。另测仅依赖文件改版、入口重开、配置或前端变化、完成前取消、工具失败及两个同路径会话 | 逐项核拒因与正在展示的结果。旧请求不能清空新结果，跨会话令牌无效，错误实现标识不得接管已有会话。恢复有效输入后仅新结果可发布 |
| V-03 | 释放第一份两次，再关闭会话，读第二份，最后释放并强制复用槽。交错重置和重复开关，检查实际结果存储 | 第二份保持可读至最后释放，关闭后不能新增持有。末次后旧凭据不能读或释放新对象，活跃结果和缓冲引用回到基线。只看计数不足 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明只有当前会话和当前请求可发布或清空，错误不破坏旧版。
- AC-02 · work · V-03 证明实际数据留存和最后释放生效，跨会话和槽复用均隔离。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · Spark 冻结复验通过，回填研发提交、规范和 M8.5 适用项，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1443-dev` 专树 `~/.codex/worktrees/lang-1443/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1443`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [x] T-01 · work · 在 `tests/aac-syntax/tests/m4/editor_diagnostics.rs` 增加同工程两版真实检查和独立交错预期。V-01，AC-01。
- [x] T-02 · work · 接 T-01，新增 `aac/driver/check_session.at`，接工程快照、请求、结果及取消，跑跨会话反例。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，在以上两处补持有、关闭和最后释放路径，写明可读性表并反复复用槽。V-01～V-03、§6 固定组，AC-01、AC-02。
- [x] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [x] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1443 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1443 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

2026-12-24 · stage: review · PLAN-1443 r2 · outcome: needs_fix · next: work repair F-01（请求入口名完成核对），并随 F-02/F-03 修订 SD-01 与补边界用例后重审。独立复审 `docs/reviews/plan-1443.md`（`c43fac9107`，`reviewed_commit` `cc97c8f34c`）：主路径 V-01/V-02/V-03、负控与固定组通过；F-01 复现两文档同 `1:1` 时入口切换未拒。已重开 T-02/T-03。

2026-12-24 · stage: review · PLAN-1443 r2 · outcome: pass · next: merge / T-05。独立复审 Round 2（`docs/reviews/plan-1443.md`，`411ffc8be6`）在 repaired `reviewed_commit` `6c9b671b01` 上判 `pass`：F-01 入口名绑定已核对并复现变异反控（V-02b `ENTRYNAME` `0,1`，移除检查后 `0,0` 失败），F-02/F-03 SD-01 拒绝码与新增边界用例关闭；目标 23/23（1 既有忽略）、固定组 `ace-aac-frontend` 105/105（3 既有忽略排除）+ `ace-aac-incremental` 29/29、`gate_passed=true`、`source_state=cc4ff1ee...`，新增/修改 7 例组内最高 9.778s。AC-01/AC-02/AC-03 pass；AC-04 待 merge。

2026-12-24 · stage: work · PLAN-1443 r2 · outcome: done · next: review / T-04。Spark Linux ARM64（`aarch64-unknown-linux-gnu`，rustc 1.100.1，cargo 1.100.1）。

- **起点与专树**：从 `aace-dev@68a8f25d8d` 显式建 `plan-1443-dev` 专树 `~/.codex/worktrees/lang-1443/auto-lang`（差额 0，`Cargo.lock` 零改动；`auto-parser@8125b5c` / 1428 锁定配置不变）。提交：`2bfa019b8c`（`aac/driver/check_session.at` 新增 825 行、`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 新增会话用例）、`cc97c8f34c`（SD-01 写入 `aac-service-boundary.md`）。材料目录 `~/autostack/plan-artifacts/plan-1443`。
- **实现**：`check_session.at` 新增打开/提交/完成/取消/取结果/持有/释放/重置/关闭/世界重置；请求绑定会话令牌、请求序号、入口与全部文档版本/纪元、配置及前端身份；完成先核请求归属与当前代，再走 1431 准入，拒绝/取消/工具失败不改上一版，仅干净零诊断 `PUBLISH` 清空；独立持有凭据引用计数、关闭/重检阻止新持有、最后释放清槽并使旧凭据失效；结果保存实际 9 列诊断行、文件身份表与原始字节，`render_result` 回读原文切片；会话/持有令牌与结果代次单调不复用。限制（4 会话、4 结果、8 持有、32 行、8 文件、4096 字节）及跨进程映射要求已写入 SD-01，含可读性状态表；仅研发线 `aace-dev` 生效。
- **定向用例与耗时（Spark Linux ARM64，组内并发 4 实测；单跑实测在括号内）**：

| 用例 | 组内 exec_time | 单跑实耗 | 结果 |
|---|---:|---:|---|
| `v01_same_project_two_versions_interleaved_sessions_keep_old_holder` | 9.545s | 8.93s | PASS |
| `v02_same_snapshot_reverse_and_old_clean_cannot_clear` | 9.588s | 8.94s | PASS |
| `v02_dependency_reopen_config_frontend_and_cancel_refusals` | 8.472s | 8.58s | PASS |
| `v02_tool_failure_and_cross_session_impl_isolation` | 8.329s | 8.74s | PASS |
| `v02_recovery_publishes_only_new_and_clean_clear` | 9.647s | 9.61s | PASS |
| `v03_holds_close_final_release_and_slot_reuse` | 9.052s | 9.38s | PASS |
| `v03_reset_repeated_open_close_and_world_reset_tokens` | 8.438s | 8.27s | PASS |

- **§6 目标与固定组**：`cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::editor_diagnostics`：23 通过 / 0 失败 / 1 除外（既有 ignored `v03_handwritten_delimiter_records_native`），24.13s。`python3 scripts/fixed-tests.py ace-aac-frontend ace-aac-incremental --prepare-only`：prep 2.604s，manifest `ee011330f0bff96d`；`cargo t ace-aac-frontend ace-aac-incremental`：`ace-aac-frontend` 105/105 执行、3 原则外忽略排除（上述原生核查、`generated_project::v01_handwritten_control_native_parity_two_file`、`generated_project::v03_generated_project_native_prepared_driver`），组内最高 9.837s（既有 `v02_incremental_lex_bound_real_reuse_and_refusal`）；`ace-aac-incremental` 29/29、0 排除；`gate_passed=true`，`source_state == prepared_source_state == ee011330f0bff96d9cf6b736ed6c77a675ffa90c2c222f4da93cae1d8b8361a4`，driver 114.453s，max parallel 4，errors 0。`case-ace-source-query-934`、`case-ace-source-cte-936` 未运行：未触及查询/执行实现。
- **负控**：临时删除 `session_complete` 的请求序号归属检查后，`v02_same_snapshot_reverse_and_old_clean_cannot_clear` 失败（`left: "0,0"`，`right: "0,13"`），随后还原（`mutant-reqgen-final.log`）。
- **范围与遗留**：仅验证 Spark Linux ARM64 的同进程 Auto 会话层；未接跨进程服务/编辑器/AGE/LSP，未验 Windows/Aunix。AC-03（独立复审）与 AC-04（merge：冻结复验、发布 SD-01、回填路线与 M8.5 适用项、归档清理、批量回归到期核对）待后续。`master` 计划簿状态已更新为本条。

2026-12-24 · stage: merge · PLAN-1443 r2 · outcome: pass · next: none（archived）。

- **合入**：变基到当时 `aace-dev@5747df5bf2`（差额为 1446、1430 已合入提交）后 fast-forward `aace-dev` → `80f790677b`（`80f790677b7cdd4901fbd1880adafda3cdd47425`）。`git range-diff 68a8f25d8d..411ffc8be6 5747df5bf2..80f790677b` 全部 `=`；旧→新映射：实施 `2bfa019b8c→d391e9b8d6`、SD-01 `cc97c8f34c→a403b07703`、Round 1 复审 `c43fac9107→ee017c9a69`、修复 `6c9b671b01→efae5ba68f`、Round 2 复审 `411ffc8be6→80f790677b`。`Cargo.lock` 零改动；专树无符号链接。
- **发布与回填**：SD-01 在研发线 `docs/specs/auto-ac/aac-service-boundary.md`（`80f790677b`，sha256 `44b378b26ac9…`）；[报告](../../reports/plan-1443.md)、[复审](../../reviews/plan-1443.md)与 [M5 路线](../../design/strategy/v06-m5-delivery-roadmap.md#spark)已更新；研发线/产品线适用范围、已验证调用者、剩余接入与 M8.5 适用项见报告 §3。
- **合入冻结复验（变基基线）**：`AAC1053_GEN1_DIR` 指向本计划显式 `prepare-gen1` 产物（`ACE_PREPARE_GEN1_COMPILE_ONLY=1` 与明确桥/worker/runtime/增量路径）；`fixed-tests.py --prepare-only` 6.666s / manifest `cd85583b433482d2`；`AAC1053_GEN1_DIR=... cargo t ace-aac-frontend ace-aac-incremental` → 双组 PASS，`ace-aac-frontend` **118/118**、excluded 3（既有 ignored）、errors 0、max parallel 4；`ace-aac-incremental` **29/29**、excluded 0；`gate_passed=true`；`source_state == prepared_source_state == cd85583b433482d28339812cb576cc6081b590eabda276150d320fd12da47da1`；driver 22.904s。定向 `m4::editor_diagnostics`：23 passed / 0 failed / 1 ignored，9.76s。`case-ace-source-query-934`、`case-ace-source-cte-936` 未选（未触及查询/执行实现）。
- **批量回归**：`1443 % 10 != 0` 且 M5 尚未签收，不触发 `cargo t all`；最近收据 `last_covered_plan_id=1446`，覆盖高于本案。
- **清理**：`~/.codex/worktrees/lang-1443/auto-lang` 与空组目录已移除（移除前 clean、无链接、与 `aace-dev` 同提交），`plan-1443-dev` 已删除；`plan-artifacts/plan-1443` 已删（17020 文件 / 471,494,024 字节）；保留登记已刷新；无具名持有。

## 10. 待澄清事项

若现有 Auto 容器无法安全表达持有期，语言仓会话负责人先用显式所有权或不可变副本验证边界并记录成本。需要新增宿主 ABI 或改变语言生命周期语义时先另行评估。
