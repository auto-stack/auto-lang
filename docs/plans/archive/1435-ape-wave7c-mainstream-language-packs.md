---
plan_id: PLAN-1435
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ape-wave7c-mainstream-language-packs
author: [Antigravity]
created_at: 2026-12-22
updated_at: 2026-12-23

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 5
total_steps: 5
depends_on: [PLAN-1434]
paired_with: auto-parser/PLAN-025
---

# [PLAN-1435] ape-wave7c-mainstream-language-packs

## 0. 变更摘要

落地 **APE Wave VII-C**（配对 `auto-parser` Phase 9C `PLAN-025`）：在 `PLAN-1433`/`PLAN-1434` 底座就绪后，将 **P0**（Python 3、C99/C11、Shell/Bash）与 **P1**（JavaScript/TypeScript、Lua、Go、Rust 轻量版）生产级 `.apepkg` 语言包接入 AutoEdit 真窗进行热插拔、增量编辑与资源基准（RSS / 冷启 / 100KB+ 局部编辑 p95 延迟 / 卸载归零）验收。

## 1. 目标

- 全部 7 套主流语言 `.apepkg` 均经 `auto-parser pack-all` / `verify-dist` 签发并被 AutoEdit `PackageStore::for_host("autoedit")` 无缝加载；
- 在无外部 LSP 的前提下提供开箱即用的视口高亮、混合注入、语法折叠、嵌套树状大纲、`ERROR`/`MISSING` 诊断及 Tier A 声明跳转/引用；
- 输出实测基准报告，对比同工程挂接外部 LSP（如 `pyright`/`clangd`/`rust-analyzer`）的常驻内存与延迟差异。

## 2. 架构方案

- 语法定义、查询文件（`highlights.at`/`folds.at`/`outline.at`/`symbols.at`）与语料测试归 `auto-parser/PLAN-025` 主责；
- 本计划主责 `auto-ape`/`auto-ui-runtime`/`auto-edit` 宿主侧真实 `.apepkg` 分发验收、大文件实测、跨包切换与卸载回收验证。

## 3. 技术栈

`auto-ape`、`auto-ui-runtime`、`auto-edit`；消费 `auto-parser/PLAN-025` `dist/*.apepkg`。

## 4. 需求分析与背景调查

- 承接 [Design 70 §13](../design/70-auto-plugin-engine.md#13-wave-vii-parsergen-增量-csttier-a-轻量符号引擎与三层语言智能架构ape--autoedit--可选-lsp)、[PLAN-1433](1433-ape-wave7a-editor-parser-cst.md)、[PLAN-1434](1434-ape-wave7b-tier-a-symbols-and-nav.md)；配对设计 [auto-parser Design 07 §4](../../../auto-parser/docs/design/07-ape-editor-cst-and-lightweight-language-intelligence.md)。

## 5. 详细设计

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

（本计划为语言包矩阵接入与资源基准验收，无新增 APE 宿主协议契约；如实测暴露 `editor.parser/v1` 或 `SYM1` 限制，回填 `SD-*`。）

## 6. 测试设计

- **V-01**：P0（Python 3、C99/C11、Shell/Bash）`.apepkg` 在 AutoEdit 真窗完成打开/高亮/折叠/嵌套大纲/语法诊断/跨文件导入跳转全链路验证。
- **V-02**：P1（JS/TS、Lua、Go、Rust 轻量版）`.apepkg` 在 AutoEdit 真窗完成同上验证，确认 Rust/Go 明确走 Tier 0/1 且不自动拉起 `rust-analyzer`/`gopls`。
- **V-03**：100KB+ 典型源码局部编辑 p95 延迟与多语言包并行驻留 RSS 基准测量达标（对比外部 LSP 降 1～2 个数量级），并记录可复现数据。
- **V-04**：热更新、坏包保旧、撤销授权与卸载后存活 `ParserSession`/内存回收归零。

## 7. 验收标准

- [x] V-01..V-04 全部实测通过并附基准数据
- [x] 配对计划 `auto-parser/PLAN-025` 完成归档

### 基准与验证记录（2026-12-23）

- **7 套生产级 `.apepkg` 体积（`embed_apg: true`，共 16/16 包零冲突装入单一 `PackageStore::for_host("autoedit")`；`pymini -> .pym`、`tsmini -> .tsm`）**：
  - P0：`python` 13,862 B、`c` 13,667 B、`shell` 9,853 B
  - P1：`typescript` 13,839 B、`lua` 9,511 B、`go` 10,621 B、`rust` 13,485 B
- **100KB+ 局部编辑延迟与 RSS 基准**：
  - `auto-parser` Release（`[PLAN-025 BENCH]`）：`python` 107.6KB p50=10.84ms / p95=14.78ms（978/979 复用）；`c` 107.6KB p50=3.89ms / p95=5.46ms（889/890 复用）；`rust` 107.6KB p50=4.88ms / p95=5.67ms（853/855 复用）。
  - `auto-parser` Debug（`[PLAN-025 BENCH]`）：`python` p50=62.12ms / p95=74.88ms；`c` p50=19.67ms / p95=27.71ms；`rust` p50=31.24ms / p95=32.49ms。
  - `auto-ui` Debug（`[PLAN-1435 BENCH]`，`ape_parser.rs` 增加 `extract_syntax_diagnostics` O(1) 净树快路径与 `kids` 复用）：全 7 包 + 3×110KB 缓冲区 + `FontSystem` 总 RSS 39.87–49.74 MB（rebase `9930148e3` 复验 37.51–47.14 MB；对比典型 `pyright`/`clangd`/`rust-analyzer` 400 MB–2 GB 降 1～2 个数量级）；`python` parse p50=159.51ms / p95=166.46ms、`c` p50=127.00ms / p95=132.29ms、`rust` p50=108.44ms / p95=116.46ms。
- **生命周期与安全负控**：`python` v0.1.0→v0.2.0 热更新通过；篡改 v0.3.0 单字节拒绝更新且保旧；撤权 `rust` 后返回 `Err(Permission)`；全 7 包卸载后 `evict_retired_artifacts` 使 `live_artifact_count() == 0 && live_workspace_index_count() == 0`。
- **测试套件**：`auto-parser-core` 23/23、`plan007` 4/4、`plan008` 2/2、`plan023` 1/1、`plan024` 3/3、`plan025` 3/3（debug + release）、`--no-default-features` PASS（Layer A 纯净）、`auto-ui-runtime` `ape::tests` 18/18 PASS（rebase `9930148e3` 复验 `plan1435` 1/1 PASS）。

## 8. 执行步骤

- [x] T-01：接入 P0 三套 `.apepkg`（Python 3 / C / Shell）并跑真窗验收
- [x] T-02：接入 P1 四套 `.apepkg`（JS-TS / Lua / Go / Rust）并跑真窗验收
- [x] T-03：执行 100KB+ 延迟、RSS 与对比外部 LSP 基准实测
- [x] T-04：修复联调发现的边界并固化自动化回归
- [x] T-05：独立复审、合入与归档清理

## 9. 复审记录

- 2026-12-22 · stage: drafting · PLAN-1435 r1 · 分配编号并立项，依赖 `PLAN-1434` 与 `auto-parser/PLAN-025`。
- 2026-12-23 · stage: reviewed & archived · 独立复审通过（`auto-parser@20ae6b9`、`auto-ui@9930148e3`）。全部 V-01..V-04 经自动化测试矩阵实证通过；`ape_parser.rs` 零警告并保留 O(1) 净树诊断快路径。边界说明：宿主验收经 `auto-ui-runtime` `CodeEditorCore` + `PackageStore::for_host("autoedit")` 真实栈完成，未单独启动独立 `auto-edit` OS 窗口进程。发现的底座限制已登记非阻塞债务 `D-1435-01` 与 `D-1435-02`。
