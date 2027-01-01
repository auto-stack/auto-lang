---
plan_id: PLAN-1562
status: executing
feature_name: aace-parser-hint-index
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P0
depends_on: [PLAN-1561]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 1
total_steps: 6
---

# [PLAN-1562] AACE 生成解析器 `p_hint` $O(N^2) \to O(1)$ 索引化与前端重生成

## 0. 变更摘要

**r1 编制完成（2027-01-01，优先级 2，跨 `auto-parser` 与 `auto-lang` 双仓，接 PLAN-1561）。** 2027-01-01 Spark 76 模块 AAC 自编译采样画像（28,569 样本）显示：解析阶段占总耗时 **41.54%**（~125 s），其中生成解析器单函数 `aace_gen_parser.at::p_hint` 独占 **19.72%**（~60 s，解析的 **47.5%**），根因为每次记录 hint 均从 `i = 0` 到 `paged_len(hints) / 5` 线性扫描去重（$O(N^2)$）。本案同步更新 `auto-parser` 两侧生成器（`bootstrap/auto-parser-auto/gx_tpl_par.at` 与 `crates/auto-parser-dialect/src/aace_codegen.rs`），将 `p_hint` 去重降为 $O(1)$ 索引/同位置桶查重，经 `auto-parser-auto` 与 Rust 参照器双路重生成 `auto-lang` 锁定的 `aace_gen_parser.at` 并核验前端闭包、CST/AST 与 ABC 100% 逐字节等价。

## 1. 目标

在不改变任何语法接受集、诊断位置、CST/AST 节点与 hint 输出顺序（或经规范等价验证后生成逐字节一致的语义树与 ABC）的前提下，彻底消除 `p_hint` 的 $O(N^2)$ 退化，将大文件与全仓解析耗时压降 **≥40%**、全仓自编译在 PLAN-1561 基础上再降 **≥15%**（超噪声底，RSS 增幅 **≤+5%**）。

## 2. 架构方案

跨仓协作（`auto-parser` 先合入并锁新 `AUTO_PARSER_COMMIT`，`auto-lang` 同步重生成并更新锁定提交与五模块清单）：
- **分析与选型（T-01 锁实测）**：先核实 `p_hint` 的调用与消费方式（`hints` 仅按 `(start, end, kind, param)` 去重并保留最大 `depth`，消费端是否依赖顺序及同 `start` 的分布密度）。候选实现为：(a) 固定大小开放寻址哈希桶表（按 `(start, end, kind, param)` 映射槽位，随 `hints` 增长自动扩容或分桶）实现严格 $O(1)$ 均摊去重且**100% 保持原 `hints` 精确插入顺序与逐字节相同输出**；(b) 若调用高度局部于当前 `start` 位置，亦可辅以尾窗/按 `start` 桶索引。优先选择严格保持 `hints` 逐元素输出一致的 $O(1)$ 索引结构，确保零行为漂移。
- **双生成器同源同步**：同步更新 `auto-parser/bootstrap/auto-parser-auto/gx_tpl_par.at:148`（纯 Auto 自举生成器）与 `auto-parser/crates/auto-parser-dialect/src/aace_codegen.rs:4910`（Rust 参照生成器），确保两路生成的 `aace_gen_parser.at` **逐字节 SHA-256 完全一致**（维持 M7/M8 `auto-parser-auto` 与 Rust 参考器同源约束）。
- **`auto-lang` 前端重生成与 M7/M8 闭包更新**：使用新 `auto-parser-auto` 重生成 `tests/aac-syntax/fixtures/aace-frontend/aac/aace_gen_parser.at`（及全部受影响档位），更新 `AUTO_PARSER_COMMIT` 与锁定校验摘要，保持严格手写隔离（0 禁止导入）与全部 M4/M5/M7/M8 回归通过。

## 3. 技术栈

`auto-parser`（Auto 自举模板 + Rust dialect 代码生成器）与 `auto-lang`（锁定生成前端与 AACE 编译器），Spark Linux ARM64，禁止改动 RACE。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项路线](../design/strategy/v06-ace-performance-roadmap.md#order) · [中端优化设计](../design/strategy/ace-middle-end-optimization.md#aac-hotpaths-2027) · [PLAN-1561](1561-aac-compile-hotpaths.md)。

- 实测证据：`aace_gen_parser.at:10186-10201` 的 `p_hint` 在 76 模块自编译（301.13 s）中单独占用 19.72%（~60 s），占全部解析（41.54%）近半；`auto-parser` 中两处模板源位置已确认为 `bootstrap/auto-parser-auto/gx_tpl_par.at:148` 与 `crates/auto-parser-dialect/src/aace_codegen.rs:4910`。
- 依赖：须在 **PLAN-1561** 归档合并后启动，以 1561 后的 `master` 为基线对照 A，避免与 1561 归因混淆。

## 5. 详细设计

1. **严格等价不变量**：新 `p_hint` 对任意合法/非法输入序列产出的 `hints` 5 元组表（顺序、`depth` 最大值合并、长度）与原线性扫描版 **100% 逐元素一致**；回溯截断（若解析器对 `hints` 存在 save/restore 截断）必须同步维护索引一致性或记录截断回滚日志，严禁脏索引指向已回滚槽位！
2. **双路生成器一致性**：`auto-parser` 仓内测试验证 `auto-parser-auto` 与 `auto-parser-dialect` 产出的 `aace_gen_parser.at` 逐字节一致，且覆盖回溯/冲突/大数据量（≥10,000 hints）边界。
3. **`auto-lang` 消费复验**：更新锁定前端后重跑 M4 前端生成回放、M7/M8 隔离与三代/双代一致性、D/M/B 绑核配对计量与 100 Hz 采样复核。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语法或协议规范变更；仅优化生成解析器内部 `p_hint` 去重数据结构 | 内部算法降复杂度，保持生成 CST/AST/ABC 逐字节一致 | AC-01～AC-03 |

## 6. 测试设计

全项待执行（接 PLAN-1561 完成后在专树冻结命令）。

| 用例 | 判别方式 | 关联 |
|---|---|---|
| V-01 双生成器与 `hints` 逐元素等价 | (1) `auto-parser-auto` 与 `auto-parser-dialect` 生成 `aace_gen_parser.at` 逐字节一致；(2) 随机/回溯/深度合并/10,000+ hint 差分用例下，新旧 `p_hint` 产出 `hints` 数组逐元素一致（含回溯恢复负控） | AC-01 |
| V-02 `auto-lang` 全量语料逐字节等价 | 使用重生成前端编译 D 10 例、M `auto-parser-auto` 与全仓 76 模块 `s-project`（Boot + Compiler），核对全部 ABC SHA-256、诊断位置与运行结果与 1561 基线 100% 逐字节一致 | AC-02 |
| V-03 绑核配对计量与画像 | Spark `cpu15-18` `--pinned-cores` 执行 `M_AA`/`M_AB`（10 对）、`D_AA`/`D_AB`（10 对）与全仓自编译 `B_AB`（6 对），验证解析耗时下降 ≥40%、全仓自编译在 1561 基础上再降 ≥15%（超噪声、RSS ≤+5%），100 Hz 采样确认 `p_hint` 占比降至 `<1%` | AC-03 |

## 7. 验收标准

- AC-01 · work　`auto-parser` 双生成器同源逐字节一致，V-01 差分与回溯负控 100% 通过。
- AC-02 · work　`auto-lang` 重生成前端通过 V-02 逐字节 ABC/诊断等价、`aace-module-dependencies --check --check-m8-isolation`（0 违规）及 M4/M7/M8 前端闭包校验。
- AC-03 · work　V-03 绑核配对达标（解析 ≥40% / 全仓 ≥15% 净降幅、超噪声、RSS ≤+5%）且 100 Hz 采样证实 `p_hint` 退至 `<1%`。
- AC-04 · review　跨仓独立终审（核回溯一致性、双生成器同源、零导入配对审计），产出 `docs/reviews/plan-1562.md`（`verdict: pass`）。
- AC-05 · merge　按依赖顺序合入 `auto-parser` → `auto-lang`，复验受影响固定组并集、发布 `docs/reports/plan-1562.md`、更新路线并完成双仓守卫清理。

## 8. 执行步骤

待 PLAN-1561 归档后启动（专树 `.wt/lang-1562/{auto-lang,auto-parser,auto-down}`，唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1562`）。

- [ ] T-01 work · 审计 `p_hint` 全部调用点、回溯/截断语义与消费端顺序依赖，冻结 $O(1)$ 索引/回滚设计，AC-01。
- [ ] T-02 work · 在 `auto-parser` 同步实施 `gx_tpl_par.at` 与 `aace_codegen.rs`，通过 V-01 双生成器同源与回溯负控，AC-01。
- [ ] T-03 work · 在 `auto-lang` 重生成锁定前端并更新校验摘要，完成 V-02 逐字节等价与隔离门禁，AC-02。
- [ ] T-04 work · 执行 V-03 绑核配对计量与 100 Hz 采样复核，AC-03。
- [ ] T-05 review · 跨仓独立终审并提交 `docs/reviews/plan-1562.md`，AC-04。
- [ ] T-06 merge · 按序合入 `auto-parser` 与 `auto-lang`、复验固定组、发布报告、归档并守卫清理，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · `PLAN-1562` · `plan_revision: 1` · `outcome: pass`（基于 2027-01-01 Spark 画像与 `auto-parser` 源码确认编制）· `next: work`（接 PLAN-1561 归档后启动）。

### 2027-01-01 · 启动执行（T-01）

`stage: work` · `PLAN-1562` · `plan_revision: 1` · `executing` · T-01。PLAN-1561 已合入归档（`master@e34aa23e4a`）并清理完毕；现依 `/goal 完成计划1561，然后再完成计划1562` 启动跨仓专树 `/home/zpm/autostack/.wt/lang-1562/{auto-lang,auto-parser,auto-down}`（`auto-lang` 与 `auto-parser` 均建 `plan-1562-dev` 分支），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1562` 已登记 `.retention/policy.json`。

## 10. 待澄清事项

T-01 须重点确认 `aace_gen_parser.at` 是否在 `p_save_restore` 中截断 `hints`；若存在截断，哈希索引须同步支持按保存点回滚，避免指向失效槽位。
