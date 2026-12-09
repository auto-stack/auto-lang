---
plan_id: 1296
title: APE Wave VI 底座 D（LSP 深度符号/导航/格式化桥接、文档事件钩子与原生桥接 9954-9957）
status: archived
created: 2026-12-08
completed: 2026-12-08
depends_on: [1211, 1244, 1295]
touched_specs:
  - docs/specs/ace-migration/ape-host.md
  - docs/design/strategy/ape-delivery-roadmap.md
---

# PLAN-1296：APE Wave VI 底座 D（LSP 深度桥接、文档生命周期钩子与原生桥接 `9954..=9957`）

> **路线图锚点**：`docs/design/strategy/ape-delivery-roadmap.md`（第三阶段 Wave VI 底座 D）
> **下游消费蓝图**：`D:/autostack/auto-edit/docs/designs/003-ape-lightweight-ide-extensions.md`（LSP + 语法回退双轨 Outline、面包屑、跳转定义/引用、保存自动格式化与增量诊断）

---

## 1. 目标与严格边界

### 本轮范围（Wave VI 底座 D）
1. **`crates/auto-ape/src/lsp.rs`**：
   - 新增类型化 LSP 协议结构与有界解析：`LspPosition` / `LspRange`、UTF-16 ↔ UTF-8 字节偏移转换（含 `\r\n` / 多字节 / 代理对校验）、`path_to_file_uri`、`LspDocumentSymbol`（兼容树状 `DocumentSymbol[]` 与扁平 `SymbolInformation[]`，限深 `16`、限总数 `1024`）、`project_lsp_symbols_to_outline`（双轨 Outline 投影）、`LspLocation`（兼容 `Location` / `Location[]` / `LocationLink[]`，限 `512`）、`lsp_text_edits_to_action_batch`（排序并经 `validate_action_edits` 校验不重叠与 `base_revision`）。
   - 增强 `ManagedLspProcess::request`（跳过服务端推送通知直到匹配 `id`）、新增 `initialize` / `did_open` / `did_change` / `did_save` / `did_close` / `document_symbols` / `definition` / `references` / `formatting` 方法。
   - 新增 `LspSessionManager`：按 `plugin_id::language::workspace_root` 托管会话（上限 `8`）、增量同步文档版本、`reconcile_catalog` 在热更/撤权时强杀回收进程。
2. **`crates/auto-ape/src/{pkg.rs, store.rs, abi.rs}` 文档生命周期钩子**：
   - `validate_activation_event` 与 `Catalog::matching_document_event` 支持 `on_did_open:` / `on_did_change:` / `on_did_save:` / `on_did_close:`（支持语言名、后缀 `.ext` 与 `*`）；
   - `abi.rs` 新增 `DocumentEventKind`、`DocumentEvent`、`DocumentHookOutcome` 与 `DocumentEventDispatcher`（`did_change` 修订号防重入栅栏 + 可配防抖窗口，`did_save`/`did_open`/`did_close` 直通并在 `did_close` 清理按 URI 状态）。
3. **`crates/auto-lang-core` 原生桥接 `9954..=9957`**：
   - `9954`: `auto.code_editor.ape_lsp_symbols` (`code_editor_ape_lsp_symbols(key, file_path) -> str`)
   - `9955`: `auto.code_editor.ape_lsp_navigate` (`code_editor_ape_lsp_navigate(key, file_path, mode, line, col) -> str`)
   - `9956`: `auto.code_editor.ape_lsp_format` (`code_editor_ape_lsp_format(key, file_path, tab_size, insert_spaces) -> str`)
   - `9957`: `auto.code_editor.ape_doc_event` (`code_editor_ape_doc_event(key, kind, file_path) -> str`)
4. **`auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）联动**：
   - `Host` 接入 `LspSessionManager` 与 `DocumentEventDispatcher`，并在 `publish_catalog_update` 同步对账回收；
   - 实现双轨 Outline（LSP 活跃走 `documentSymbol`，不可用/撤权自动回退 `editor.outline/v1`）、导航/格式化桥接、文档事件同步，以及 `code_editor_provider.rs` 与 `ui_gen/rust.rs` 代码生成。

### 明确不在本轮范围内
- 不编写 `auto-lang-dev.apepkg` 业务包或修改下游 `auto-edit` 前端面板；
- 不动冻结的 `9915` / `9921` / `9924..=9928` / `9943..=9953`。

---

## 7. 验证记录（实测结果）

- `cargo test -p auto-ape --features av`：**48 passed, 0 failed**（含 `lsp_utf16_coords_symbols_locations_and_formatting_validation`、`lsp_session_manager_deep_bridge_and_revoke_reap`、`document_event_dispatcher_hooks_debounce_and_stale_fence`）。
- `cargo t auto-ape ace-ape auto-text-core`：**PASS**（3 固定组全绿）。
- `cargo test -p auto-lang-core --lib a2r_std`：**9 passed, 0 failed**（含 `plan1296_ape_lsp_and_doc_event_defaults`）。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests`：**18 passed, 0 failed**（含 `ape_lsp_dual_track_outline_navigation_format_and_doc_hooks_e2e`）。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-runtime --lib ui::code_editor_provider::tests`：**1 passed, 0 failed**。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-compiler --lib ui_gen::rust::tests`：**73 passed, 0 failed**（2 ignored，含 `plan1296_ape_lsp_and_doc_event_builtins_emit_runtime_calls`）。

---

## 9. 独立复审结论

- 全部验收条目逐项核验通过；`ManagedLspProcess::request` 跳过服务端异步通知、`select_editor_view_package` 兼容 `.ext` 后缀直选以保障双轨 Outline 回退、UTF-16 代理对切分拒批与 `DocumentEventDispatcher` 防抖/防重入均已实测；`auto-lang@cf03604250159e17005a8b272a16a7a0bcc16228` 与 `auto-ui@d594edba5df999adb90af4bcc318167c6d80a42d` 已合入 `master`。

---

## 2. 任务清单

- [x] Step 0: 分配 PLAN-1296，创建 `D:/autostack/.wt/lang-1296/{auto-lang,auto-ui,auto-down,auto-web}` 兄弟 worktree 组与 `D:/autostack/plan-artifacts/plan-1296/`
- [x] Step 1: `crates/auto-ape` 实现 `lsp.rs` 深度桥接、`LspSessionManager`、`pkg.rs`/`store.rs`/`abi.rs` 文档事件钩子与全套正反单测
- [x] Step 2: `crates/auto-lang-core` 注册原生 `9954..=9957`（`code_editor_ape_lsp_{symbols,navigate,format}`、`code_editor_ape_doc_event`）与 `a2r_std` 单测
- [x] Step 3: `auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）接入双轨 Outline/导航/格式化/文档事件与 mock LSP E2E 单测
- [x] Step 4: 全量门禁验证（`auto-ape`、`ace-ape`、`auto-text-core`、`auto-lang-core`、`auto-ui-runtime`、`auto-ui-compiler`）
- [x] Step 5: 独立复审、双仓合入 `master`、沉淀 `SD-01`、更新路线图、归档并清理 worktree 与暂存目录
