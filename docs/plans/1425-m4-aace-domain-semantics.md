---
plan_id: PLAN-1425
status: drafting
feature_name: "M4 · 普通调用与 AGE、Config 领域语义边界"
author: [Codex]
created_at: 2026-12-21
updated_at: 2026-12-21
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-semantic-authority.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1425] M4 · 普通调用与 AGE、Config 领域语义边界

## 0. 变更摘要

[首批路线 L4](../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1422](archive/1422-m4-aace-corpus.md) · [1423](archive/1423-m4-aace-frontend.md) · [1424](archive/1424-m4-aace-source-map.md) · [1426](1426-m4-aace-incremental-parity.md)

相同普通表达式在模块和组件事件中使用同一套绑定、类型和借用规则。领域约束与普通错误各自可定位。

## 1. 目标

交 1426 和 M4 真实 AGE、UI、LSP 消费者一组正反例与错误归属。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

主写 `aac/semantics/domains/domains.at`、`aac/semantics/binding.at`、`aac/semantics/typecheck.at` 和新增 `tests/aac-syntax/tests/m4/domain.rs`。普通调用追到 `aac/hir/core_hir.at`，使用模拟事件输入，无需窗口。位置问题由 1424 负责，真实宿主另验。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1425-dev`，专树 `~/.codex/worktrees/lang-1425/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1425/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../specs/overview.md)、[现行合同](../specs/auto-ac/aac-semantic-authority.md) 和 [M3 矩阵](../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。接 1422、1423 和 Parser-021 T-03 的角色样本，可与 1424 并行。`aac/semantics/domains/domains.at` 现有节点分类不能证明实际事件调用已受检。原 Rust 样本为 `crates/core/tests/cases/plan981_event_b.rs`。

## 5. 详细设计

核对节点、声明、事件形参和作用域的身份。领域层验证结构和参数数量，普通类型、借用和泛型交共享检查。配置变化须改变指定侧表项且不改变无关普通语句。不得用规则名前缀或错误字符串代替绑定。拒绝时记录效果次数。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-semantic-authority.md` | 已有声明、调用映射和有限领域分类 → 登记领域输入与共享调用的职责、受检结果和诊断来源 | 让下游能复建 L4 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../scripts/test-groups.toml) 运行 `cargo t ace-aac-frontend ace-source ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 普通函数与 `Add(int)` 事件分别传整数 7、布尔值、少一个或多一个载荷 | 合法结果可读。事件参数数量错报 `source.age.component-event`，布尔错报 `source.type-mismatch`，原实参位置正确且拒绝前没有业务效果 |
| V-02 | 重放同名异包、泛型约束、同步借用及非法逃逸 | 声明指向预期模块。普通与事件上下文的共同规则一致。对非法使用拒绝发布，不能靠复制掩盖错误 |
| V-03 | 切换合法的 Config 角色映射并输入缺角色或冲突配置 | 逐行核 `cfg-`、AGE、UI 及无前缀自定义角色的来源，改动仅影响目标节点，非法配置受控拒绝 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [ ] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「普通函数与 `Add(int)` 事件分别传整数 7、布尔值、少一个或多一个载荷」。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 补齐「重放同名异包、泛型约束、同步借用及非法逃逸」，记录观测值。V-02，AC-01。
- [ ] T-04 · work · 接 T-03，完成「切换合法的 Config 角色映射并输入缺角色或冲突配置」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [ ] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [ ] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。交 1426 和 M4 真实 AGE、UI、LSP 消费者一组正反例与错误归属。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1425 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
