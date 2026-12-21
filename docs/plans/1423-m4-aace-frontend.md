---
plan_id: PLAN-1423
status: drafting
feature_name: "M4 · 生成式 Auto 前端模块装配与共享语义入口"
author: [Codex]
created_at: 2026-12-21
updated_at: 2026-12-21
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1423] M4 · 生成式 Auto 前端模块装配与共享语义入口

## 0. 变更摘要

[首批路线 L2](../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1422](archive/1422-m4-aace-corpus.md) · [1424](1424-m4-aace-source-map.md) · [1425](1425-m4-aace-domain-semantics.md) · [1426](1426-m4-aace-incremental-parity.md)

让由 AutoParser 生成的五个模块在 AACE 的真实调用路径产生可验证的 Checked HIR。手写路径继续作对照。

## 1. 目标

交 1424、1425 和 1426 固定接口、版本与明确拒绝条件。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

在 `aac/semantics/semantic_tree.at` 的 `parse_semantic_source` 之下适配，连同 `tests/aac-syntax/` 真实模块装配与选路测试实施。核 `tests/aac-gen1/src/lib.rs` 的实际模块清单。只接收指定版本生成结果，生成器修改由 Parser-021 负责。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1423-dev`，专树 `~/.codex/worktrees/lang-1423/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1423/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../specs/overview.md)、[现行合同](../specs/auto-ac/aac-source-frontend.md) 和 [M3 矩阵](../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。接 1422 的语料入口与 Parser-021 T-02 的固定接口和输出，不等全案归档。对照 Parser-020 时 32 个列名函数中 12 个参数数量不同。现有生成验证会拼接文件，尚缺对独立模块的证明。

## 5. 详细设计

核对参数类型和语义、profile、规则与字段 ID、错误码、预算、捕获及原文件。用统一访问接口或边界转换保护 `aac/support/paged.at` 每页 32768 项与生成版每页 256 项的差异。按模块导入四个 `aace_gen_*.at` 与 `aace_frontend_rt.at`。记录实际调用来源，手写与生成显式选择，共享绑定与受检层。禁止根据输入失败换轨。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 手写语法机与内嵌表提供普通入口 → 登记双路的模块身份、调用、跨页、拒绝和对照边界 | 让下游能复建 L2 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../scripts/test-groups.toml) 运行 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 对五文件做真实编译，逐签名核 32 个入口，再在副本移除模块或改参数 | 合法模块组可载入。坏组合在装配或调用前拒绝，未调用手写替身 |
| V-02 | 对两个入口输入 `fn main() int { return 2 + 3 * 4 }`，再删除右括号 | 同源 AST、绑定与受检 HIR 对照，执行结果 14。坏源有原始诊断，不能发布 Checked HIR |
| V-03 | 用跨 256 与 32768 项的输入及失配版本重复装配 | 跨页长度、字节、父子关系及位置一致。版本或存储布局不兼容受控失败。通过 1406 适用 Gen1 路径核下游产物 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [ ] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「对五文件做真实编译，逐签名核 32 个入口，再在副本移除模块或改参数」。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 补齐「对两个入口输入 `fn main() int { return 2 + 3 * 4 }`，再删除右括号」，记录观测值。V-02，AC-01。
- [ ] T-04 · work · 接 T-03，完成「用跨 256 与 32768 项的输入及失配版本重复装配」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [ ] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [ ] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。交 1424、1425 和 1426 固定接口、版本与明确拒绝条件。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1423 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
