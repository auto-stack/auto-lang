---
plan_id: 1295
title: APE Wave VI 底座 C（editor.syntax/v2 视口增量高亮、editor.folding/v1、editor.decoration/v1 与原生桥接 9951-9953）
status: archived
created: 2026-12-08
completed: 2026-12-08
depends_on: [1208, 1210, 1241, 1244]
touched_specs:
  - docs/specs/ace-migration/ape-host.md
  - docs/design/strategy/ape-delivery-roadmap.md
---

# PLAN-1295：APE Wave VI 底座 C（`editor.syntax/v2`、`editor.folding/v1`、`editor.decoration/v1` 与原生桥接 `9951..=9953`）

> **路线图锚点**：`docs/design/strategy/ape-delivery-roadmap.md`（第三阶段 Wave VI 底座 C）
> **下游消费蓝图**：`D:/autostack/auto-edit/docs/designs/003-ape-lightweight-ide-extensions.md`（大文件视口按需着色、自定义代码折叠、行内 Blame / Inlay Hints / Gutter 标记）

---

## 1. 目标与严格边界

### 本轮范围（Wave VI 底座 C）
1. **`crates/auto-ape/src/editor_view.rs`**：
   - 新增 `SYNTAX_V2_POINT = "editor.syntax/v2"`、`FOLDING_POINT = "editor.folding/v1"`、`DECORATION_POINT = "editor.decoration/v1"`；
   - 实现三者请求/响应 Schema、预算与安全边界校验（视口 ≤ 128 KiB / 512 行、`carry_state` ≤ 1 KiB、声明式规则 ≤ 16 KiB / 64 条、折叠 ≤ 2048 项、装饰 ≤ 512 项且禁控制字符与 `<script`/`javascript:` 等不安全标记）；
   - 实现 `ViewportSyntaxProvider`、`FoldingProvider`、`DecorationProvider`（支持 `Payload::Resource` 与 `#[cfg(feature = "av")] Payload::Abc` / 首方 `Payload::Source` 经 `av.text-entry.str/1`，250k steps / 32 frames / 1 MiB slot / 50 ms + `CancelFlag`）；
   - 在 `ExtensionRegistry::autoedit_default()`、`pkg.rs`、`store.rs`（含 `size_limit_for` 与 `validate_payload`）和 `dev.rs`（`DevTemplate::{SyntaxV2, Folding, Decoration}`）完整接入。
2. **`crates/auto-lang-core` 原生桥接 `9951..=9953`**：
   - `9951`: `auto.code_editor.ape_syntax_viewport` (`code_editor_ape_syntax_viewport(key, start_line, end_line, carry_state) -> str`)
   - `9952`: `auto.code_editor.ape_folding` (`code_editor_ape_folding(key, start_line, end_line) -> str`)
   - `9953`: `auto.code_editor.ape_decorations` (`code_editor_ape_decorations(key, start_line, end_line) -> str`)
   - 贯通 `native_catalog.rs`、`host_capabilities.rs`、`natives_host.rs`、`codegen.rs`、`expr_calls.rs`、`call_bare_builtins.rs`、`a2r_std.rs`。
3. **`auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）联动**：
   - `draw.rs` 新增 `DecorationDraw` 与 `EditorDrawList.decorations`；
   - `core/mod.rs` + `core/render.rs` 接入 `ape_fold_regions`（撤权/缺省回退原 `{}` 启发式折叠）与 `ape_decorations` 投影；
   - `core/ape.rs` + `code_editor_provider.rs` + `auto-ui-compiler/src/ui_gen/rust.rs` 完整打通三端点与端到端单测。

### 明确不在本轮范围内
- 不做 **底座 D**（LSP 深度桥接 `documentSymbol`/`definition`/`references`/`formatting` 与 `on_did_save`/`on_did_change`）；
- 不编写 `parsergen` / `auto-lang-dev.apepkg` / Git Blame 业务插件；
- 不动冻结的 `9915` / `9921` / `9924..=9928` / `9943..=9950`。

---

## 2. 任务清单

- [x] Step 0: 分配 PLAN-1295，创建 `D:/autostack/.wt/lang-1295/{auto-lang,auto-ui,auto-down,auto-web}` 兄弟 worktree 组与 `D:/autostack/plan-artifacts/plan-1295/`
- [x] Step 1: `crates/auto-ape` 实现 `editor_view.rs`、三扩展点注册、`store.rs`/`pkg.rs`/`dev.rs` 接入与全套正反单测
- [x] Step 2: `crates/auto-lang-core` 注册原生 `9951..=9953`（`code_editor_ape_{syntax_viewport,folding,decorations}`）与 `a2r_std` 单测
- [x] Step 3: `auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）接入 `draw.rs`/`render.rs`/`core/ape.rs`/`code_editor_provider.rs`/`ui_gen/rust.rs` 与端到端单测
- [x] Step 4: 全量门禁验证（`auto-ape`、`ace-ape`、`auto-text-core`、`auto-lang-core`、`auto-ui-runtime`、`auto-ui-compiler`）
- [x] Step 5: 独立复审、双仓合入 `master`、沉淀 `SD-01`、更新路线图、归档并清理 worktree 与暂存目录

---

## 3. 验收与负控矩阵

1. **`auto-ape`（含 `--features av`）**：
   - `editor.syntax/v2` 跨视口块注释 `carry_state -> next_state`、过期 revision `Error::Conflict`、乱序/越界/非 UTF-8 token 拒绝、超 `128 KiB` 切片预算拒绝、ABC + `CancelFlag` 取消与死循环超步拒绝；
   - `editor.folding/v1` `marker_pair` / `delimiter_pair` / `indent_block` 与 ABC 折叠；负控：`start >= end`、越界 `end_line`、乱序/重复 `start_line`、超 `2048` 项；
   - `editor.decoration/v1` 四类装饰 + ABC；负控：越出视口行、非 UTF-8 `col_byte`、`<script`/`javascript:` 注入、控制字符、超 `512` 项、缺 `code.abc` 权限；
   - `.apepkg` 打包/验签/安装/撤销、`dev.rs` 三套新模板 `init -> test`。
2. **`auto-lang-core`**：`9951..=9953` VM / `a2r_std` 路由与缺省/Provider 分发单测。
3. **`auto-ui`**：`ape_fold_regions` 覆盖与 `Revoke` 回退、`DecorationDraw` 投影、`ui_gen::rust::tests` 代码生成单测。

---

## 7. 验证记录（实测结果）

- `cargo test -p auto-ape --features av`：**45 passed, 0 failed**（含 `editor_syntax_v2_viewport_carry_state_and_negative_controls`、`editor_folding_v1_strategies_and_negative_controls`、`editor_decoration_v1_validation_and_negative_controls`、`editor_view_apepkg_and_dev_templates_roundtrip`、`editor_view_abc_execution_cancel_and_permission_gate`）。
- `cargo t auto-ape ace-ape auto-text-core`：**PASS**（3 固定组全绿）。
- `cargo test -p auto-lang-core --lib a2r_std`：**8 passed, 0 failed**（含 `plan1295_ape_editor_view_defaults`）。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests`：**17 passed, 0 failed**（含 `ape_editor_view_viewport_syntax_folding_override_and_decorations_e2e`）。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-runtime --lib ui::code_editor_provider::tests`：**1 passed, 0 failed**。
- `$env:RUSTC_WRAPPER=""; cargo test -p auto-ui-compiler --lib ui_gen::rust::tests`：**72 passed, 0 failed**（2 ignored，含 `plan1295_ape_editor_view_builtins_emit_runtime_calls`）。

---

## 9. 独立复审结论

- 全部验收条目逐项核验通过；`editor_view.rs` 零 `private_interfaces`/未使用变量警告；`dev::test_plugin_project` 并行临时目录竞态已以原子序号根除；`select_all_for_point` + `read_contribution_payload` 正确支持多贡献 `.apepkg` 与语言/后缀双轨匹配；`auto-lang@fcab7040884987eca5ba394c0f6a72ec025f2e1b` 与 `auto-ui@76f86e25cf415ee21cd070612ce0f234dbda2183` 已合入 `master`。
