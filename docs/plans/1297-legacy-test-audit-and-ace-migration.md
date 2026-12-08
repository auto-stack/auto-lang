---
plan_id: PLAN-1297
status: executing
feature_name: 旧测试全量扫描分流与高价值回归迁入 ACE/AGE
author: [Antigravity]
created_at: 2026-12-08
updated_at: 2026-12-08
depends_on: [PLAN-1274, PLAN-1275]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/legacy-test-triage.md]
touched_goals: [GOAL-002, GOAL-008]
affects: [ace-migration, auto-lang, auto-ui]
current_step: 1
total_steps: 4
---

# [PLAN-1297] 旧测试全量扫描分流与高价值回归迁入 ACE/AGE

## 变更摘要

2026-12-08 r1。作为 [PLAN-1277](1277-ace-age-experimental-promotion.md) 的前置安全门：在物理删除旧 AutoVM / A2R / A2C / A2TS / AAVM / legacy-UI 测试用例之前，对 `auto-lang` 与 `auto-ui` 全量旧测试进行逐文件只读扫描与四分类分流（`DROP-LEGACY` / `ALREADY-COVERED` / `MIGRATE-NOW` / `DEFER-WITH-DEBT`，外加非旧引擎的 `KEEP-NON-LEGACY` 核对），将所有有价值且 ACE/AGE 尚未覆盖的回归用例迁移至 ACE/AGE 并验证全绿，最终沉淀分流台账 `docs/specs/ace-migration/legacy-test-triage.md` 供 `PLAN-1277` 消费。

## 目标

1. 100% 覆盖盘点 `auto-lang`（`crates/auto-lang/src/tests/`、`crates/auto-lang/tests/`、`crates/a2r-actor-tests/`、`crates/auto-playground/`、`crates/auto-lang-core/src/` 非 `test_cases/` 单元测试）与 `auto-ui`（依赖旧 VM/Trans/interpreter 的测试文件），零遗漏文件。
2. 逐文件对照 ACE/AGE 现有覆盖（`language.suite.ad`、`stdlib/`、`ace-m1`/`ace-m2`、`experimental/ace/`、`auto-ui/experimental/`），给出可审计的分流分类与依据。
3. 将所有 `MIGRATE-NOW` 高价值行为/契约回归迁入 ACE/AGE（AutoDown `.ad` 用例或 `experimental/ace/` Rust 集成测试，零旧 VM/Trans 导入）并在 `plan-1297-dev` 验证通过。
4. 对因底层能力尚未迁入 ACE/AGE 而暂不能迁的测试，具名登记为 `DEFER-WITH-DEBT` 并绑定所属路线/债务条目，杜绝静默丢失。

## 架构方案

- **只读盘点 → 独立核查 → 迁移落地 → 门禁沉淀**：先在专用 worktree 与 `D:/autostack/plan-artifacts/plan-1297/` 产出完整分流台账 `triage-ledger.md`；经规划复核确认 `MIGRATE-NOW` 清单后，统一迁入 ACE/AGE 对应测试目录；最终在 `docs/specs/ace-migration/legacy-test-triage.md` 固化正式门禁清单，供 `PLAN-1277` 在物理删除前逐项核销。
- **不提前删除旧文件**：物理删除旧 VM/Trans 代码与旧测试仍由 `PLAN-1277` 在前置全部落主后统一执行；本计划不改动或破坏现有 `PLAN-1143`、`PLAN-1296` 在途工作。

## 需求分析与背景调查

- `auto-lang` 主工作区仍残留 `crates/auto-lang/src/tests/`（122 个测试文件、2,644 个 `#[test]`）、`crates/auto-lang/tests/`（9 个集成测试、33 个 `#[test]`）、`crates/a2r-actor-tests/`（17 个 `#[test]`）、`crates/auto-playground/`（21 个 `#[test]`）以及 `crates/auto-lang-core/src/` 下的旧 `vm`/`trans`/`interpreter` 等单元测试。
- `auto-ui` 各 crate 下也存在依赖旧 `auto_lang_core::{vm,trans,interpreter}` 或 `auto_lang::run` 的测试。
- `PLAN-1274` 与 `PLAN-1275` 已将默认 CLI / UI 入口切换为 ACE/AGE，但上述旧测试中混杂着大量 HTTP 客户端/流/取消/预算、系统/进程/跨进程存储、内存安全、UI 焦点与宿主输入等高价值边界回归，若直接随旧引擎删除会造成不可逆的覆盖退化。

## 详细设计

1. **T-01 · 全量扫描与四分类台账**：
   - 遍历 `auto-lang` 上述全部旧测试目录及 `auto-ui/crates/` 中引用旧引擎的测试文件，按文件内容与 ACE/AGE 现存语料逐项比对，分类为：
     - `KEEP-NON-LEGACY`：不依赖旧 VM/Trans 的纯契约/配置/词法/宏/API 单元测试（`PLAN-1277` 保留）。
     - `DROP-LEGACY`：纯旧 VM/A2R/A2C/A2TS/AAVM 内部格式与实现测试（`PLAN-1277` 直接随旧引擎删除）。
     - `ALREADY-COVERED`：ACE/AGE 已有等价或更强覆盖（必须引用具体 `.ad` 用例或 `experimental/ace/` 测试路径）。
     - `MIGRATE-NOW`：有业务/契约价值且 ACE/AGE 尚缺等价回归，且 ACE/AGE 已具备对应底层能力（本计划 `T-02` 迁移）。
     - `DEFER-WITH-DEBT`：底层能力明确尚未迁入 ACE/AGE（具名登记原因与所属路线，供后续计划跟进）。
2. **T-02 · 迁移高价值用例至 ACE/AGE**：
   - 在 `D:/autostack/.wt/lang-1297/auto-lang`（`plan-1297-dev`）中将全部 `MIGRATE-NOW` 用例改写为 ACE AutoDown（`.ad`）或 `experimental/ace/` Rust 集成测试（禁止导入 `auto_lang_core::{vm,trans,interpreter}`），逐项跑通验证。
3. **T-03 · 固定测试组与独立复审**：
   - 运行受影响的 ACE 固定测试组（`cargo t ...`，按 Windows 裁定排除 Linux/WSL 与 `::performance::`），并由独立只读 `research` 子代理复核 100% 文件覆盖、`ALREADY-COVERED` 引文真实性、`MIGRATE-NOW` 迁移等价性与零旧引擎残留依赖。
4. **T-04 · 规范沉淀与收尾**：
   - 沉淀 `docs/specs/ace-migration/legacy-test-triage.md`，更新 `PLAN-1277` 前置引用，合入 `master`、归档 `1297`、`wt-guard.ps1 clean` 清理 worktree 与 `D:/autostack/plan-artifacts/plan-1297/`。

## 测试设计

- 所有新迁入的 ACE/AGE 用例在 `cargo test --offline` 及对应 `cargo t <group>` 下 100% PASS（无跳过、无放松断言）。
- 对新迁入测试做零旧依赖检查（`rg` 确认无 `auto_lang_core::vm|trans|interpreter`）。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-AUDIT | work | `auto-lang` 与 `auto-ui` 旧测试 100% 扫描归类完毕，零未分类文件。 |
| AC-MIGRATE | work | 全部 `MIGRATE-NOW` 用例已迁入 ACE/AGE 且实跑全绿，`DEFER-WITH-DEBT` 全部具名挂账。 |
| AC-REVIEW | review | 独立只读复审通过，固定组受影响范围无新增红。 |
| AC-MERGE | merge | 台账规范落地、`PLAN-1297` 合入归档、`wt-guard.ps1 clean` 与暂存清理完成。 |

## 执行步骤

- [ ] T-01 · work · 全量只读扫描 `auto-lang` 与 `auto-ui` 旧测试并产出五分类台账（`D:/autostack/plan-artifacts/plan-1297/triage-ledger.md`）（AC-AUDIT）。
- [ ] T-02 · work · 将全部 `MIGRATE-NOW` 高价值回归用例迁入 ACE/AGE（零旧 VM/Trans 依赖）并实跑验证通过（AC-MIGRATE）。
- [ ] T-03 · review · 运行受影响 ACE 固定测试组并完成独立只读复审（AC-REVIEW）。
- [ ] T-04 · merge · 沉淀 `docs/specs/ace-migration/legacy-test-triage.md`，合入 `master`、归档并执行 `wt-guard.ps1` 与 `plan-artifacts/plan-1297` 清理（AC-MERGE）。

## 复审记录

- 2026-12-08：创建 PLAN-1297（前置安全门，先于 PLAN-1277 执行）。

## 待澄清事项

- `T-01` 完成后将 `MIGRATE-NOW` 与 `DEFER-WITH-DEBT` 清单交复核确认后再开展 `T-02` 迁移。
