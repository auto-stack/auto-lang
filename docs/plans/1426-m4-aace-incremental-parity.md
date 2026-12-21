---
plan_id: PLAN-1426
status: drafting
feature_name: "M4 · 生成式前端增量一致性与首批集成复验"
author: [Codex]
created_at: 2026-12-21
updated_at: 2026-12-21
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1426] M4 · 生成式前端增量一致性与首批集成复验

## 0. 变更摘要

[首批路线 L5](../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1422](archive/1422-m4-aace-corpus.md) · [1423](archive/1423-m4-aace-frontend.md) · [1424](archive/1424-m4-aace-source-map.md) · [1425](archive/1425-m4-aace-domain-semantics.md)

证明改动语法配置、源码或生成器后，热编辑和持久重开与干净构建一致，交出可复验的两仓组合。

## 1. 目标

交 Parser-021 T-04、M4-W、M4-A 和后续消费者。首批结果不代签联合 M4。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

主写 `aac/driver/query.at`、`aac/store/store.at`、`aac/syntax/syntax_incremental.at` 和 `tests/incremental/tests/session_restore.rs`，核真实调用者 `tests/incremental/tests/real_flow.rs`。复用 1422 入口，不改写上游判据。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1426-dev`，专树 `~/.codex/worktrees/lang-1426/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1426/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../specs/overview.md)、[现行合同](../specs/auto-ac/aac-incremental-driver.md) 和 [M3 矩阵](../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。1422、1423 后可准备编辑序列，待 1424、1425 与 Parser-021 的生成器提交稳定后冻结合流。`tests/incremental/tests/session_restore.rs` 已验部分恢复场景，现须绑定配置和生成器版本。

## 5. 详细设计

在原有语法与构建身份中纳入 Schema、profile、Overlay 顺序、方言映射、生成器与产物摘要。仅对等价身份复用。损坏、取消、旧版本及恢复失败不得覆盖最后有效发布。按同机同输入分别测冷编译、增量、峰值内存与复用数，保留首次失败。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 现有查询与恢复按原语法身份验证 → 扩展生成前端依赖身份、失效、恢复和差分验证约定 | 让下游能复建 L5 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../scripts/test-groups.toml) 运行 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 按 Parser-020 的 scalar 与 JSON 各 100 步编辑，另重放 1424、1425 样本 | 每步核增量、全新和重开后 CST、AST、诊断及适用的受检结果。合法未改声明有实际复用，错误不污染旧结果 |
| V-02 | 同源依次改 Schema、Overlay、角色映射和生成器，再切回，分别破坏缓存或取消发布 | 旧键不得误命中，失败可恢复，切回后的内容与对应干净构建一致 |
| V-03 | 重放冻结的四个 Overlay、八门示范语法与首批下游消费者，注入一次错误来源 | 对照能识别错误来源。按平台与实际入口记录结果和性能，缺失项保留未验并给重验入口 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [ ] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「按 Parser-020 的 scalar 与 JSON 各 100 步编辑，另重放 1424、1425 样本」。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 补齐「同源依次改 Schema、Overlay、角色映射和生成器，再切回，分别破坏缓存或取消发布」，记录观测值。V-02，AC-01。
- [ ] T-04 · work · 接 T-03，完成「重放冻结的四个 Overlay、八门示范语法与首批下游消费者，注入一次错误来源」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [ ] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [ ] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。交 Parser-021 T-04、M4-W、M4-A 和后续消费者。首批结果不代签联合 M4。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1426 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
