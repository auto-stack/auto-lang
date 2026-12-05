---
plan_id: 1241
title: APE Wave VI-A2（ui.editor_tab/v1 主区插件页签底座、UiNode::Table 与 Step 2 四桥接端点）
status: archived
created: 2026-12-05
completed: 2026-12-05
depends_on: [1239]
touched_specs:
  - docs/specs/ace-migration/ape-host.md
  - docs/design/strategy/ape-delivery-roadmap.md
---

# PLAN-1241：APE Wave VI-A2（`ui.editor_tab/v1` 主区插件页签底座、`UiNode::Table` 与 Step 2 四桥接端点）

> **上游供料包**：`D:/autostack/auto-edit/docs/upstream/2026-12-ape-diff-supply.md`（供④ + 供⑤ Step 2）
> **兄弟宿主协同**：`D:/autostack/auto-scape/docs/design/autoscape/extensions-and-devtools.md`（Package / Session / ViewInstance 三层模型）
> **前置基线**：`docs/plans/archive/1239-ape-diff-extensions.md`（Wave VI-A1：`diff.filter/v1` + `diff.provider/v1` + `9927`/`9928`）

---

## 1. 目标与严格边界

### 本轮范围（Wave VI-A2，收口底座 A）
1. **供④-1 `UiNode::Table` 受检表格原语**（`crates/auto-ape/src/ui.rs`）与 `DiffProviderOutput::StructuredTable` 类型化校验 + 视口切片投影辅助（`crates/auto-ape/src/diff.rs`）；
2. **供④-2 `ui.editor_tab/v1` 扩展点与三层对象模型**（新模块 `crates/auto-ape/src/editor_tab.rs` + `lib.rs` / `pkg.rs` / `store.rs`，注册到 `ExtensionRegistry::autoedit_default()` 与 `ExtensionRegistry::autoscape_default()`）；
3. **供⑤ Step 2 四原生桥接端点 `9943..=9946`**（`auto-lang-core` VM / codegen / `a2r_std::ape` + 联动 `auto-ui-runtime` / `auto-ui-compiler`）；
4. **供⑤ §3 开发者脚手架模板**（`crates/auto-ape/src/dev.rs` 新增 `diff-filter` / `diff-provider` / `editor-tab` 三套模板）。

### 明确不在本轮范围内
- 不改 `auto-edit` 前端 `tabs[]` / `editor_store.at` 或编写 CSV Diff 业务 `.apepkg`（归下游 `auto-edit` `PLAN-031`）；
- 不改 `auto-scape` 浏览器外壳（归下游 `auto-scape` `PLAN-021+`）；
- 不动冻结的 `9915` / `9921` / `9927` / `9928` 契约与现有 10 类 `UiNode` 语义。

---

## 2. 核心契约与原生 ID 分配

- **原生 ID**：`9943` (`auto.code_editor.ape_tab_open`)、`9944` (`auto.code_editor.ape_tab_event`)、`9945` (`auto.code_editor.ape_tab_close`)、`9946` (`auto.code_editor.ape_tab_view`)。
- **`UiNode::Table`**：`MAX_TABLE_COLUMNS = 32`、`MAX_TABLE_ROWS = 200`、`MAX_TABLE_CELL_BYTES = 512`、`MAX_EDITOR_TAB_VIEW_BYTES = 512 * 1024`，`offset + rows.len() <= total_rows`，复用 `contains_unsafe_markup` 拒绝 `<script`/`javascript:`。
- **`ui.editor_tab/v1` 三层模型**：`TabDescriptor`（Package 声明，强制 `ui.render`） → `EditorTabCodeRunner`（复用 `TextStrCodeProvider` `av.text-entry.str/1`，500k steps / 32 frames / 2 MiB slot / 150 ms + `CancelFlag`） → `EditorTabManager` / `EditorTabInstance`（多实例隔离、单调 `request_gen` 过期结果丢弃、单页故障隔离保留 `last_good_view`、`reconcile_catalog` 热更/撤权取消）。

---

## 3. 任务清单

- [x] Step 0: 分配 PLAN-1241，创建 `D:/autostack/.wt/lang-1241/{auto-lang,auto-ui,auto-down,auto-web}` 兄弟 worktree 组（零 junction/symlink）与 `D:/autostack/plan-artifacts/plan-1241/`
- [x] Step 1: `crates/auto-ape` 实现 `UiNode::Table`、`ui.editor_tab/v1` 三层模型、`StructuredTable` 类型化校验与视口投影、`autoscape_default()`、3 套 `DevTemplate` 及全套单测/负控
- [x] Step 2: `crates/auto-lang-core` 注册原生 `9943..=9946`（VM shim、codegen、a2r_std::ape、bare builtins）与 `plan1241_ape_tab_tests`
- [x] Step 3: `auto-ui` (`auto-ui-runtime` + `auto-ui-compiler`) 接入 `ui.editor_tab/v1` 准入、`Host.tabs` 托管、`reconcile_catalog` 与 4 桥接端点及端到端单测
- [x] Step 4: 全量门禁验证（`auto-ape`、`ace-ape`、`auto-text-core`、`auto-lang-core`、`auto-ui-runtime`、`auto-ui-compiler`）
- [x] Step 5: 独立复审、双仓合入 `master`、沉淀 `SD-01` 至 `docs/specs/ace-migration/ape-host.md`、更新路线图、归档并清理 worktree 与暂存目录

---

## 4. 验收与负控矩阵（实测收口）

- **交付提交**：`auto-lang@cb2a641719`、`auto-ui@4f78367d`（`master` fast-forward）。
- **`cargo nextest run -p auto-ape --features av`**：37/37 passed，0 skipped，0 warnings in `auto-ape`。
- **`cargo nextest run -p auto-lang-core --lib -E 'test(plan1241_ape_tab_tests) | test(plan1239_ape_diff_tests) | test(trans::rust::)'`**：14/14 passed（1805 skipped by filter）。
- **`cargo t auto-ape ace-ape auto-text-core`**：PASS（3 groups 全部通过）。
- **`cargo test -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests`**：15 passed, 0 failed。
- **`cargo test -p auto-ui-runtime --lib ui::code_editor_provider::tests`**：1 passed, 0 failed。
- **`cargo test -p auto-ui-compiler --lib ui_gen::rust::tests`**：70 passed, 0 failed, 2 ignored（既有的冷编译 ignore 用例）。
- **独立复审**：15 个计划内 `auto-lang` 文件与 5 个计划内 `auto-ui` 文件 diff 核对无绕过/临时 hack，冻结的 `9915`/`9921`/`9927`/`9928` 契约零变更，worktree 经 `wt-guard.ps1` 全部 `clean` 清理。
