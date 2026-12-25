---
plan_id: PLAN-1433
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ape-wave7a-editor-parser-cst
author: [Antigravity]
created_at: 2026-12-22
updated_at: 2026-12-22

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: [editor.parser/v1]
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 6
total_steps: 6
depends_on: [PLAN-1295, PLAN-1296]
paired_with: auto-parser/PLAN-023
---

# [PLAN-1433] ape-wave7a-editor-parser-cst

## 0. 变更摘要

落地 **APE Wave VII-A**（配对 `auto-parser` Phase 9A `PLAN-023`）：在 `auto-ape` 新增只读零权限扩展点 `editor.parser/v1`（`parser_manifest.json` 绑定 `.apepkg` 内嵌 `grammar.apg` `APG1`/`APG2`），并在 `auto-ui-runtime` CodeEditor 挂载每缓冲区增量 `ace-syntax-runtime::ParserSession`，以进程内纯 Rust CST 直驱视口高亮（`HLQ1`）、混合注入（`INJ1`）、代码折叠（`FLD1`）、嵌套树状大纲（`OUT1`）与 `ERROR`/`MISSING` 实时语法错误诊断；旧版静态 JSON（`syntax_v2.json` / `folding.json` / `outline.json`）保留为向后兼容回退。

## 1. 目标

- 零外部进程、零 C ABI 即可在 AutoEdit 中直接运行 `.apepkg` 内嵌的 `grammar.apg` 增量解析会话；
- `auto-ape` 默认 feature 与 `auto-ui-runtime` 保持 Layer A 纯净边界，零 `ace-core` HIR / `ace-lowering` / `auto-parser-dialect` 新增依赖；
- 支持大文件阈值退化、热更新切代丢弃在途旧结果、撤销/卸载后回收 `ParserSession` 与缓存 `GrammarProgram`（存活引用归零）。

## 2. 架构方案

- **`crates/auto-ape`**：新增 `editor.parser/v1` 契约模块（`parser_point.rs` 或并入 `editor_view.rs`），导出 `EDITOR_PARSER_POINT = "editor.parser/v1"`、`EDITOR_PARSER_SCHEMA = "editor.parser.manifest/v1"` 与 `EditorParserManifest`（绑定 `grammar_entry` / `sha256` / `blake3` / `schema_version` / `scanner_abi` / `parser_abi` / `runtime_version` / 可选 `symbols_entry` 预留位），在 `pkg.rs`、`store.rs` 与 `ExtensionRegistry::autoedit_default()` 白名单注册；`CURRENT_HOST_API` 维持 `(1, 0, 0)`；
- **`auto-ui-runtime`（`ui::code_editor`）**：按打开的文档缓冲区 key 维护惰性 `ParserSession`（绑定 `(plugin_id, generation, language, doc_revision)`），编辑变更通过增量 `TextEdit` 局部重解析，输出高亮/折叠/注入/树状大纲与 `ERROR`/`MISSING` 诊断；未安装 `editor.parser/v1` 或超阈值时自动退回既有 JSON 投影。
- **`auto-edit`**：对接 `editor.parser/v1` 诊断与大纲来源标识，验证真实编辑器窗口按需加载、热更新与卸载回收。

## 3. 技术栈

`crates/auto-ape`、`ace-syntax-runtime`（只读复用）、`auto-ui-runtime`（`code-editor`）、`auto-edit`；与 `auto-parser` `PLAN-023` 联调。

## 4. 需求分析与背景调查

- 承接 [Design 70 §13](../design/70-auto-plugin-engine.md#13-wave-vii-parsergen-增量-csttier-a-轻量符号引擎与三层语言智能架构ape--autoedit--可选-lsp) 与 [APE 交付路线 Wave VII](../design/strategy/ape-delivery-roadmap.md)；配对设计 [auto-parser Design 07](../../../auto-parser/docs/design/07-ape-editor-cst-and-lightweight-language-intelligence.md)。
- 既有契约 [ape-host.md](../specs/ace-migration/ape-host.md)：已交付 `editor.syntax/v2`、`editor.folding/v1`、`editor.outline/v1` 与 `compiler.dialect/v1`（`dialect.rs` 中的 `sha256_hex` 与清单校验模式可直接复用）。
- 现状缺口：`auto-parser pack` 已把 `grammar.apg` 嵌入 `.apepkg`，但 `auto-ui-runtime` 当前仅读取静态 `syntax_v2.json`/`folding.json`/`outline.json`，无法利用增量 CST 表达嵌套大纲、混合注入或实时语法报错。

## 5. 详细设计

| 模块 | 操作 | 关键约束 |
|---|---|---|
| `crates/auto-ape/src/parser_point.rs`（或 `editor_view.rs`） | 新增 `EDITOR_PARSER_POINT`、`EditorParserManifest`、`parse_editor_parser_manifest`、`EditorParserBundleBytes` | 零宿主权限（拒绝 `fs.*`/`net.*`/`process.*`）；受限清单 ≤ 64 KiB、`grammar.apg` 大小上限显式校验；`#[serde(deny_unknown_fields)]` |
| `crates/auto-ape/src/{pkg.rs, store.rs, lib.rs}` | 白名单注册 `editor.parser/v1`（仅允许 `Payload::Resource`）及 bundle 读取辅助 | `CURRENT_HOST_API` 维持 `(1, 0, 0)`；拒绝越界路径、坏 SHA-256、未授权权限 |
| `auto-ui-runtime` `ui::code_editor::core::ape` | 每缓冲区增量 `ParserSession` 缓存、增量 `TextEdit` 重解析、`ERROR`/`MISSING` 诊断导出、热更/撤权回收 | 未命中后缀零加载；大文件阈值保护；无 `editor.parser/v1` 时无感回退 JSON |
| `auto-edit` | 接入 `editor.parser/v1` 真窗验收路径 | 零破坏既有 `9924..=9957` 契约 |

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/ace-migration/ape-host.md` | 新增零权限扩展点 `editor.parser/v1`（`parser_manifest.json` + 内嵌 `grammar.apg` `APG1`/`APG2`）及 `auto-ui-runtime` 每缓冲区增量 `ParserSession` 生命周期与旧版 JSON 回退契约 | 打通 ParserGen 增量 CST 在编辑器宿主的零外部进程运行主轨 | V-01..V-05 |

## 6. 测试设计

- **V-01**：`editor.parser/v1` 清单校验（合法 `APG1`/`APG2` 通过；申请任何宿主权限、路径逃逸、坏 SHA-256/BLAKE3、未知字段、超限体积均拒绝）。
- **V-02**：`auto-ape` 默认 feature 与 `auto-ui-runtime` 依赖图零新增 `ace-core` HIR / `ace-lowering` / `auto-parser-dialect` 依赖。
- **V-03**：`auto-ui-runtime` 加载 `auto-parser PLAN-023` 产出的 `.apepkg`，验证 `ParserSession` 增量编辑与全量重解析 CST 一致，驱动视口高亮、混合注入、语法折叠、嵌套树状大纲与 `ERROR`/`MISSING` 语法错误标红。
- **V-04**：热更新切代丢弃旧代在途结果；撤销/卸载后释放 `ParserSession` 与 `GrammarProgram`（存活计数归零），旧版无 `editor.parser/v1` 的 `.apepkg` 仍无感回退到 JSON 投影。
- **V-05**：`cargo test -p auto-ape --offline` 与 `auto-ui-runtime` 目标单测全绿，零新增本 crate 警告。

## 7. 验收标准

- [x] V-01..V-05 全部实测通过并记录命令与结果摘要
- [x] `SD-01` 已沉淀至 `docs/specs/ace-migration/ape-host.md`
- [x] 配对计划 `auto-parser/PLAN-023` 联合 E2E 通过

## 8. 执行步骤

- [x] T-01：与 `auto-parser/PLAN-023` 冻结 `parser_manifest.json` 字段与尺寸上限
- [x] T-02：实现 `crates/auto-ape` `editor.parser/v1` 契约、白名单与单测
- [x] T-03：在 `auto-ui-runtime` 接入每缓冲区增量 `ParserSession` 与 `ERROR`/`MISSING` 诊断
- [x] T-04：完成 `auto-ui-runtime` 跨仓联调与回退/热更新/撤权回收/`INJ1` 验证（`auto-edit` 真窗 UI 路径留待后续波次）
- [x] T-05：独立复审并合入各仓主分支，更新 `ape-host.md`（`SD-01`）
- [x] T-06：归档计划并清理 worktree 组

## 9. 复审记录

- 2026-12-22 · stage: drafting · PLAN-1433 r1 · 在 `auto-lang` `master` 分配编号并立项，待确认后与 `auto-parser/PLAN-023` 同步开 worktree 执行。
- 2026-12-22 · stage: review & archive · 提交：`auto-lang` `82c84e35b1`（`crates/auto-ape/src/parser_point.rs` 等）、`auto-parser` `1236a83`、`auto-ui` `e7b1f140f`（`ape_parser.rs` 零 `unsafe` `thread_local!` 会话 + `Send+Sync` `ParserMeta` + `ActiveSession::{Plain,Injected}`）。验证：
  - `cargo test --offline -j 4 -p auto-ape`：**40/40 PASS**（0 新增警告；`editor_parser_v1_manifest_permissions_lifecycle_and_gc` 覆盖 V-01）。
  - `cargo test --offline -j 4 -p auto-parser-core`（**23/23 PASS**）、`plan023_editor_parser_pack`（PASS）、`plan015_dialect_package`（**4/4 PASS**）、`plan014_codegen`（**4/4 PASS**，`RUST_MIN_STACK=16777216`）、`plan001..plan013`（PASS）、`auto-parser-cli --no-default-features` check（PASS）。
  - `cargo test --offline -j 4 -p auto-ui-runtime --lib --features code-editor ui::code_editor::core::ape::tests`：**16/16 PASS**（0.72s，`ape_parser.rs` **0 警告**；`plan1433_editor_parser_v1_incremental_cst_diagnostics_and_gc` 实测 `tsmini` 增量 `apply_edits` + `verify_eq_fresh`、嵌套 `class -> method` 大纲、`ERROR`/`MISSING` 诊断、`pymini` 旧包回退、`autodown`+`json` `INJ1` 混合注入高亮及卸载回收归零）。
  - Layer A 依赖树检查：`auto-ape` 默认特征、`auto-parser-core`、`auto-parser-cli --no-default-features` 均零 `ace-core` / `ace-lowering` / `auto-parser-dialect` 依赖；`SD-01` 已沉淀至 `docs/specs/ace-migration/ape-host.md`。
  - 注：`auto-edit` 主仓目前仅含文档/specs，独立真窗 UI 验收留待后续波次跟进。
