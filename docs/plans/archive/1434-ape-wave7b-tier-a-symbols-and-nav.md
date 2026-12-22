---
plan_id: PLAN-1434
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ape-wave7b-tier-a-symbols-and-nav
author: [Antigravity]
created_at: 2026-12-22
updated_at: 2026-12-22

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: [symbols.sym1, workspace-symbol-index]
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 5
total_steps: 5
depends_on: [PLAN-1433]
paired_with: auto-parser/PLAN-024
---

# [PLAN-1434] ape-wave7b-tier-a-symbols-and-nav

## 0. 变更摘要

落地 **APE Wave VII-B**（配对 `auto-parser` Phase 9B `PLAN-024`）：基于 `editor.parser/v1` 与新增声明式 `symbols.at`（`SYM1` 扩展段），在进程内构建有界 `WorkspaceSymbolIndex`（Tier 1 轻量符号与导航引擎），接入 AutoEdit 既有的 `code_editor_ape_lsp_symbols` / `navigate` / `doc_event` 桥接面作为**默认主轨**，将外部重型 LSP（`language.lsp/v1`）退居显式按需选配。

## 1. 目标

- 无需启动 `pyright` / `clangd` / `rust-analyzer` 即可提供嵌套树状符号、同/跨文件 `Go to Definition`、`Find References`、工作区符号跳转与轻量签名 Hover；
- 全程纯 Layer A CST 规则抽取，不引入 `ace-core` HIR 依赖，不投影冷函数体，工作区索引严格受文件数/体积/内存上限与 `CancelFlag` 约束；
- 与既有 `code_editor_ape_lsp_*`（`9954..=9957`）保持 wire 兼容：显式启用外部 LSP 时仍可切回 Tier 2，外部 LSP 停止/冷启/崩溃/撤权时自动无感退回 Tier 1 / Tier 0。

## 2. 架构方案

- 消费 `auto-parser/PLAN-024` 产出的 `SYM1` 纯 CST 符号表与 `ItemTree` 提取器；
- 在宿主侧维护按 `(workspace_root, plugin_id, generation)` 隔离的 `WorkspaceSymbolIndex`（打开文件优先、工作区惰性扫描、`mtime`/hash 增量失效，联动 `DocumentEventDispatcher` 的 `on_did_change`/`on_did_save`/`on_did_close`）；
- 扩展 `code_editor_ape_lsp_symbols` 返回的 `source` 枚举优先级：**`"lsp"`（仅显式启用且就绪时）→ `"tier_a"` → `"apg_cst"` → `"syntax_fallback"` → `"none"`**；
- `code_editor_ape_lsp_navigate`（`definition` / `references`）默认查询 `WorkspaceSymbolIndex`，仅在显式启用外部 LSP 时转发 JSON-RPC。

## 3. 技术栈

`crates/auto-ape`、`auto-ui-runtime`、`auto-edit`；与 `auto-parser` `PLAN-024` 联调。

## 4. 需求分析与背景调查

- 承接 [Design 70 §13](../design/70-auto-plugin-engine.md#13-wave-vii-parsergen-增量-csttier-a-轻量符号引擎与三层语言智能架构ape--autoedit--可选-lsp) 与 [PLAN-1433](1433-ape-wave7a-editor-parser-cst.md)；配对设计 [auto-parser Design 07 §3](../../../auto-parser/docs/design/07-ape-editor-cst-and-lightweight-language-intelligence.md)。
- 复用 `auto-parser` `PLAN-013` 已实证的 Tier A 浅层骨架复用模型（99.90% 单元复用），但不把 `ace-core` HIR 带入编辑器宿主。
- 复用 `auto-lang` `PLAN-1296` 原生桥接 `9954..=9957` 与 `DocumentEventDispatcher`，避免推翻 `auto-edit` 的 `editor_store.at`。

## 5. 详细设计

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/ape-host.md` | 扩展双轨符号/导航协议：引入 `source: "tier_a" \| "apg_cst"` 作为默认主轨，明确有界 `WorkspaceSymbolIndex` 资源预算与外部 `language.lsp/v1` 显式按需降级规则 | 在 MB 级内存预算下覆盖高频大纲/跳转/引用体验 | V-01..V-04 |

## 6. 测试设计

- **V-01**：无任何外部 LSP 进程时，打开多文件工程即可返回 `source: "tier_a"` 树状符号、完成跨文件 `definition` 与 `references` 跳转，并展示轻量签名 Hover。
- **V-02**：仅修改函数体内部不触发签名变更与跨文件索引重建；修改函数名/参数/导入在 `on_did_change`/`on_did_save` 后增量刷新索引。
- **V-03**：`WorkspaceSymbolIndex` 文件数/单文件/内存上限与 `CancelFlag` 中止负控生效；显式启用外部 LSP 时切至 `source: "lsp"`，崩溃/撤权后自动退回 `source: "tier_a"`。
- **V-04**：全量受影响单测与 E2E 全绿，零新增警告，Layer A 零 HIR 依赖。

## 7. 验收标准

- [x] V-01..V-04 全部实测通过并记录结果摘要
- [x] `SD-01` 已沉淀至 `docs/specs/ace-migration/ape-host.md`
- [x] 配对计划 `auto-parser/PLAN-024` 联调通过

## 8. 执行步骤

- [x] T-01：与 `auto-parser/PLAN-024` 对齐 `SYM1` wire 与符号提取 API
- [x] T-02：实现有界 `WorkspaceSymbolIndex` 及 `DocumentEventDispatcher` 联动
- [x] T-03：接入 `auto-ui-runtime` `code_editor_ape_lsp_symbols`/`navigate` 默认主轨与 Hover
- [x] T-04：完成 `auto-ui-runtime` 无外部 LSP 端到端跳转/引用/降级测试（`auto-edit` 真窗 UI 路径随 Wave VII-C 跟进）
- [x] T-05：独立复审、合入、更新 `ape-host.md`（`SD-01`）与归档清理

## 9. 复审记录

- 2026-12-22 · stage: drafting · PLAN-1434 r1 · 分配编号并立项，依赖 `PLAN-1433` 完成后启动执行。
- 2026-12-22 · stage: review & archive · 提交：`auto-lang` `1e3d1afe64`、`auto-parser` `07ce49c`、`auto-ui` `bf82ca836`。验证：
  - `cargo test --offline -j 4 -p auto-ape`：**41/41 PASS**（含新增 `editor_parser_v1_symbols_asset_tamper_and_gc`，0 新增警告）。
  - `auto-parser` 全 workspace `cargo test --offline -j 4 --workspace`（`RUST_MIN_STACK=16777216`）：**100% PASS**（`auto-parser-core` 23/23、`auto-parser-dialect` 2/2、`plan004` 5/5、`plan015` 4/4、`plan023` 1/1、`plan024` 3/3、`plan020_aace_aot_frontend` 5/5，0 warnings in `auto-parser-*`）；`auto-parser-cli --no-default-features` check PASS。
  - `auto-ui-runtime` `ui::code_editor::core::ape::tests`：**17/17 PASS**（1.02s，`ape_parser.rs` 0 警告，crate 总警告保持 282；`plan1434_tier_a_workspace_symbols_cross_file_nav_hover_and_fallback` 实测无外部 LSP 嵌套符号、跨文件 `definition`/`references`/`hover`、冷函数体不触发 `cross_file_rebuilds`、签名变更触发重建、mock LSP 覆写至 `source == "lsp"` 及撤权自动退回 `source == "tier_a"`、卸载后索引回收归零）。
  - Layer A `cargo tree` 核验：`auto-ape` 默认特征、`auto-parser-core`、`auto-parser-cli --no-default-features` 均零 `ace-core`/`ace-lowering`/`auto-parser-dialect` 依赖；`SD-01` 已沉淀至 `docs/specs/ace-migration/ape-host.md`。
  - 说明：`auto-edit` 仓当前仅含文档/specs，独立真窗 UI 验收随 Wave VII-C 跟进。
