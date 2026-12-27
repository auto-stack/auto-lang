---
plan_id: PLAN-1500
status: archived
feature_name: "M7 B1 · 生成式前端设为 AACE 默认与手写语法机隔离（对接 Parser-022）"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1496]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-parser]
current_step: 6
total_steps: 6
---

# [PLAN-1500] M7 B1 · 生成式前端设为 AACE 默认与手写语法机隔离（对接 Parser-022）

## 0. 变更摘要

对接 `auto-parser` [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)（纯 Auto `bootstrap/auto-parser-auto/` 完整语法源直读与五模块发射），在 `auto-lang` AACE 闭包中将生成式前端切换为默认前端，关闭历史保留债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF` 与 `age-h0` 诊断差额，并将 4 份手写语法文件（`syntax_program.at`、`syntax_lexer.at`、`syntax_parse.at`、`syntax_grammar_data.at`，8,465 行）从 AACE 默认装配闭包中严格隔离（保留盘上源码供 RACE 参考对照，物理清理留 M8.5-E）。

## 1. 目标

1. 在 `auto-parser` 专树补齐 `auto-parser-auto` 纯 Auto 直读 `grammars/` 语法源与 Overlay 并确定性发射五模块（零 Rust `auto-parser` 解析器代读）；
2. 在 `auto-lang` AACE 装配入口默认采用生成式前端（规则与字段按同版本整型标识查询，缺文件或版本错配 fail-closed，绝不静默回退手写语法机）；
3. 关闭 `D-M4-1454-LOCKED-PROFILE-SUBSET`（含 UI-291 完整 7 发送 `Calendar`）、`D-M4-1455-AUTOPARSER-1436-EOF` 与 `age-h0` 诊断差额，并通过 `ace-aac-frontend`、`ace-aac-incremental` 与隔离闭包装载负控。

## 2. 架构方案

1. **跨仓 `auto-parser` 协同**：按 `Parser-022` T-01～T-02 在独立专树完善 `bootstrap/auto-parser-auto/`，使原生编译的 `auto-parser-auto` 能直接读取文法/Schema/Profile/Overlay 并发射与 Rust 参考逐字节等价的五模块。
2. **语言仓 AACE 默认切换与隔离**：在 `tests/aac-syntax` 与 `aac/syntax/syntax_frontend.at` 默认路由到生成式五模块；新增严格隔离模式校验（即便 4 份手写 `.at` 文件保留在磁盘，AACE 装配清单与编译单元闭包中严格 `0` 引用）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Auto 语言、`auto-parser/bootstrap/auto-parser-auto/`、`aac/syntax/`、`tests/aac-syntax`。保留默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch2) · [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) · [M7 基线台账](../guides/m7-bootstrap-inventory.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap)

## 5. 详细设计

1. 在 `auto-parser` 交付冻结版本的 `auto-parser-auto` 纯 Auto 生成器，验证 8 配置 + 4 Overlay 生成输出。
2. 更新 `auto-lang` 冻结生成五模块锁（重锁同步 `Calendar` 7-send 语法与 EOF 边界），关闭 `D-M4-1454`、`D-M4-1455`、`age-h0` 差额。
3. 将生成式前端设为 AACE 默认并添加隔离负控（移走生成文件或篡改版本必须 fail-closed，禁止静默回落 `syntax_{program,lexer,parse,grammar_data}.at`）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/guides/m7-bootstrap-inventory.md` | Before: AACE 仍含 4 份手写语法文件；After: 生成式前端为 AACE 默认，4 份手写文件从 AACE 闭包严格隔离 | 达成 M7 共享前端默认化与隔离退出判据 | AC-01, AC-02 |

## 6. 测试设计

- V-01 / AC-01：纯 Auto `auto-parser-auto` 直读语法源发射五模块，双次发射逐字节一致，不调用 Rust parser。
- V-02 / AC-02：AACE 默认闭包 0 引用 `syntax_{program,lexer,parse,grammar_data}.at`；缺失/错版本生成件 fail-closed 拒绝。
- V-03 / AC-03：关闭 `D-M4-1454`（含 7-send `Calendar`）、`D-M4-1455`、`age-h0` 诊断差额，固定组 `ace-aac-frontend` + `ace-aac-incremental` 全绿。

## 7. 验收标准

- AC-01 · work：纯 Auto 生成器直读语法源完成五模块发射并经 Spark 原生编译实跑验证。
- AC-02 · work：AACE 默认走生成式前端，4 份手写文件严格隔离，错版本/缺失负控 fail-closed。
- AC-03 · work：三大历史前端债务关闭，`ace-aac-frontend` + `ace-aac-incremental` 全绿。
- AC-04 · review / merge：独立复审通过，合入 `master`、沉淀 SD-01、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 审计 `auto-parser/bootstrap/auto-parser-auto/` 与 `aac/syntax/` 装配入口，锁定跨仓版本与隔离边界。
- [x] T-02 work · 补齐纯 Auto 完整语法源直读与五模块发射并实测 8 配置 + 4 Overlay。
- [x] T-03 work · 在 `auto-lang` 切换生成式前端为 AACE 默认、严格隔离 4 份手写文件并关闭 `D-M4-1454`/`1455`/`age-h0`。
- [x] T-04 work · 跑通隔离负控、`ace-aac-frontend`、`ace-aac-incremental` 与 `aace-module-dependencies.py --check`，提交专树。
- [x] T-05 review · 独立复审纯 Auto 直读生成、隔离负控与固定组结果，提交 `docs/reviews/plan-1500.md`。
- [x] T-06 merge · 变基跑通冻结固定组并集，合回 `master`，沉淀 SD-01，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1500 r1` · `outcome: pass` · `next: work`。
- `stage: final` · `round: 1` · `PLAN-1500 r1` · `outcome: needs_fix`（`5b14c9a96f`）：指出纯 Auto 仅发桩模块（F-01）、真实默认入口未切换（F-02）与日常测试冷缓存隐式构建（F-03），退回定向修复。
- `stage: final` · `round: 2` · `PLAN-1500 r1` · `outcome: pass` · `reviewed_commit: c626bcc0c3`（变基 `4cdff0a4d1`，协同 `auto-parser@216385f974`，复审 `168ca8cf68` 变基 `72abdcaee8`）：10 模块纯 Auto 生成器 40/40 文件（4.27 MB）与 Rust 逐字节一致并实跑关闭 `D-M4-1455`/`age-h0`/`D-M4-1454`，`semantic_modules()` 已切生成式默认并强制零手写隔离，零隐式构建，全部单测与固定组通过；已合入 `master`、沉淀 SD-01、发布报告并归档清理。

## 10. 待澄清事项

无阻断项；物理删除磁盘手写语法文件保留至 M8.5-E。
