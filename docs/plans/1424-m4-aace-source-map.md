---
plan_id: PLAN-1424
status: drafting
feature_name: "M4 · 源码范围、格式串与 512 KiB 模块准入"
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

# [PLAN-1424] M4 · 源码范围、格式串与 512 KiB 模块准入

## 0. 变更摘要

[首批路线 L3](../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1422](archive/1422-m4-aace-corpus.md) · [1423](archive/1423-m4-aace-frontend.md) · [1425](1425-m4-aace-domain-semantics.md) · [1426](1426-m4-aace-incremental-parity.md)

让语义入口与目录加载对同一文件给出一致的位置和资源分类，恢复插值的原文范围。

## 1. 目标

交 1426 和 Parser-021 大文件边界、失败样本与原位置映射。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

主写 `aac/source/source_catalog.at`、`aac/source/source_position.at` 与新增 `tests/aac-syntax/tests/m4/source_map.rs`。对照 `aac/syntax/syntax_fstr.at` 和 `aac/hir/core_hir.at`。调用约定变更交 1423，领域规则交 1425。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1424-dev`，专树 `~/.codex/worktrees/lang-1424/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1424/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../specs/overview.md)、[现行合同](../specs/auto-ac/aac-source-frontend.md) 和 [M3 矩阵](../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。接 1422 后先准备边界输入。写入接入代码须等 1423 接口。`aac/source/source_catalog.at` 的 `catalog_file` 在 60000 B 后报告 UTF8，`parse_semantic_source` 已有 524288 B 上限。生成版格式投影和标志须由 Parser-021 同步交付。

## 5. 详细设计

逐页验证 UTF-8，避免把整文件复制进单个受限列表。对同一来源逐列核 AST、捕获、原始范围与展开来源。保留 generated 位 8 和 format-text 位 16 的区分。合法文件大小按原始字节计，超限属于资源拒绝，坏编码单列。失败保留旧结果。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 目录对超过 60000 B 的输入提前报 UTF8 → 统一单模块 512 KiB 准入与插值、诊断坐标约定 | 让下游能复建 L3 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../scripts/test-groups.toml) 运行 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-spark-av ace-spark-a2r`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 让目录与语义入口分别读取 59999、60000、60001 B，200～500 KiB，524288 与 524289 B 的合法填充程序 | 上限内不因长度误报 UTF8。超限拒绝且无截断产物。另在上限内破坏 UTF-8，必须得到编码错误 |
| V-02 | 在分页边缘放中文、表情、CRLF、格式插值和手写同名调用 | 按原文件核字节、UTF-16 列、捕获和两种标志。观测受检 HIR 与文本值，手写节点保留作者身份 |
| V-03 | 错配插值分隔符再修复，并在副本交换标志位 | 错误指向原文。修复后增量与干净结果一致，交换标志位会使对照失败 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [ ] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「让目录与语义入口分别读取 59999、60000、60001 B，200～500 KiB，524288 与 524289 B 的合法填充程序」。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 补齐「在分页边缘放中文、表情、CRLF、格式插值和手写同名调用」，记录观测值。V-02，AC-01。
- [ ] T-04 · work · 接 T-03，完成「错配插值分隔符再修复，并在副本交换标志位」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [ ] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [ ] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。交 1426 和 Parser-021 大文件边界、失败样本与原位置映射。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1424 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
