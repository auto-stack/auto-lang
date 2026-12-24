---
plan_id: PLAN-1443
status: drafting
feature_name: "M5 · AACE 工程检查会话与结果持有期"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1443] M5 · AACE 工程检查会话与结果持有期

## 0. 变更摘要

在 Auto 层提供工程检查会话，接真实生成版工程结果，验证取消、换代、跨会话隔离和最后一次释放。为后续 AGE、LSP 服务化确定结果所有权。

## 1. 目标

打开两个会话，交错检查同一路径。旧持有者仍可读取自己取得的完整旧结果，但旧请求不能覆盖新文档。最后一次释放后，过期句柄不能读到复用槽的新数据。

## 2. 架构方案

以 [Design 79](../design/79-amp-unified-meta-programming.md#amp-m4-m6) 为依据。分开检查请求是否可发布和已交付结果是否还存活。复用 1431 的生成版与快照判断，在 Auto 内新增不暴露底层容器的会话和结果操作。

## 3. 技术栈

Auto 源码、AV 装配、Rust 真实工程驱动与独立状态转换用例。Spark 同进程可控交错，不要求原生并发 ABI。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../design/strategy/v06-m5-delivery-roadmap.md#spark)

[1431](../reports/plan-1431.md) 的 `aac/source/project_diagnostics.at` 已有 `documents_key`、`snapshot_key`、`admit_result`、`receive_publication` 及真实 `project_check` 行。它们没有规定检查结果由哪个会话持有多久。`crates/auto-ace-session/src/lib.rs` 的交互操作与 `crates/aac-bridge/src/protocol.rs` 的执行协议各有既定职责，均不扩展为本案的结果句柄。

**并行边界。** 独占 `aac/driver/check_session.at` 和 `tests/aac-syntax/tests/m4/editor_diagnostics.rs` 的新增会话用例。只读 1431，独立于 1440 的进程协议、1430 的事件及 1432 的对照，不改 `mod.rs`、宿主库、UI 或 AV。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。可与其余三案并行。核本机检查会话的实现归属，接口设计防止跨实现沿用结果。1440 已交，组合与真实双轨仍在后续验收。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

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

- [ ] T-01 · work · 在 `tests/aac-syntax/tests/m4/editor_diagnostics.rs` 增加同工程两版真实检查和独立交错预期。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，新增 `aac/driver/check_session.at`，接工程快照、请求、结果及取消，跑跨会话反例。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，在以上两处补持有、关闭和最后释放路径，写明可读性表并反复复用槽。V-01～V-03、§6 固定组，AC-01、AC-02。
- [ ] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [ ] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1443 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1443 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

## 10. 待澄清事项

若现有 Auto 容器无法安全表达持有期，语言仓会话负责人先用显式所有权或不可变副本验证边界并记录成本。需要新增宿主 ABI 或改变语言生命周期语义时先另行评估。
