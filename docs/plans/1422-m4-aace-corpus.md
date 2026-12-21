---
plan_id: PLAN-1422
status: drafting
feature_name: "M4 · AACE 语料基线与前端差分入口"
author: [Codex]
created_at: 2026-12-21
updated_at: 2026-12-21
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-test-case]
current_step: 0
total_steps: 6
---

# [PLAN-1422] M4 · AACE 语料基线与前端差分入口

## 0. 变更摘要

[首批路线 L1](../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1423](1423-m4-aace-frontend.md) · [1424](1424-m4-aace-source-map.md) · [1425](1425-m4-aace-domain-semantics.md) · [1426](1426-m4-aace-incremental-parity.md)

先交一份可重放的语料清单和一个能发现错误的比较入口。后续各案复用相同输入、身份和判据。

## 1. 目标

给 1423～1426 和 Parser-021 交夹具、执行身份与比较器入口。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

对接 `crates/auto-lang/test/cases/language/` 和 `tests/aac-syntax/tests/portable_frontend.rs`。新增同目标测试子模块 `tests/aac-syntax/tests/m4/corpus.rs`，保留现有测试。沿用 `ace-aac-frontend` 固定目标。仅本案登记公共测试入口和夹具，后续各案追加独立子模块。公共预期与 RACE 实现只读。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1422-dev`，专树 `~/.codex/worktrees/lang-1422/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1422/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../specs/overview.md)、[现行合同](../specs/auto-test-case/aac-language-parity.md) 和 [M3 矩阵](../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。可与 Parser-021 T-01～03 并行，不等生成接口。沿用 1375 对账方法。现有 `tests/aac-syntax/tests/portable_frontend.rs` 在 Spark 主要覆盖标量 CST 和诊断。历史 821 Case、3104 检查及 Gen1 单代分母不等于当前结果。

## 5. 详细设计

按 Case、检查、来源文件与兄弟文件、语法和预期摘要建立唯一键。记录实际执行入口、构建版本、平台和状态。将普通函数、别名、借用、插值、AGE、配置、增量各自配对，缺支持的入口单列。先接手写 Auto 和 Rust 参考。生成版未到时保留未验，不构造通过结果。历史 67 项 `AC-SCOPE-PYTHON` 按 `crates/auto-test-cases/src/ac_gen1.rs` 归外部服务范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/aac-language-parity.md` | 仅有旧版语料与单路观察 → 记录多前端同源对照、独立预期和未适用项的判定方法 | 让下游能复建 L1 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../scripts/test-groups.toml) 运行 `cargo t ace-aac-frontend ace-aac-incremental`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 清点原始检查和项目依赖，按支持范围生成清单 | 每条检查唯一可追，原先失败、未配对、未选、未执行及批准差异分列。与 1375 的变化逐条有依据 |
| V-02 | 运行普通函数与缺右括号样例，读回手写 Auto 和 Rust 结果 | 合法输入无损重建。非法输入保留错误阶段与原始位置。重复运行身份稳定 |
| V-03 | 在测试副本中分别删一条、复制一条、改一个 span、互换执行者 | 每次均使总判定失败并定位正确键。恢复原输入后通过，生成版缺席仍报未验 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [ ] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「清点原始检查和项目依赖，按支持范围生成清单」。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 补齐「运行普通函数与缺右括号样例，读回手写 Auto 和 Rust 结果」，记录观测值。V-02，AC-01。
- [ ] T-04 · work · 接 T-03，完成「在测试副本中分别删一条、复制一条、改一个 span、互换执行者」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [ ] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [ ] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。给 1423～1426 和 Parser-021 交夹具、执行身份与比较器入口。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1422 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
