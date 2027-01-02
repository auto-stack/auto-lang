---
plan_id: PLAN-1605
status: archived
feature_name: explorer-preview-native-bridge
author: [antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02

supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 4
total_steps: 4
---

# [PLAN-1605] explorer-preview-native-bridge

## 0. 变更摘要

为 `auto-explorer` 的 APE 文件预览扩展点 `explorer.preview/v1` 注册 3 个无异常标量 JSON 原生桥接能力（`9958..=9960`，归属 `WIDGET_HOST_CAPABILITY = "widget.host/1"`，不强依赖 `code-editor` feature）：`explorer_ape_preview_catalog`、`explorer_ape_preview_render`、`explorer_ape_preview_cancel`。

## 1. 目标

1. 在 `auto-host-runtime`、`core/widget_host_ops`、`av-core/widget_host`（及 `a2x-ts` 存根）注册统一签名与符号的 3 个原生能力。
2. 保持无宿主 provider 时的非抛错降级语义：返回 `{"ok":false,"status":"unavailable",...}` 与 `false`，确保零插件/无宿主环境永不 trap。
3. 暴露 `ExplorerPreviewHostProvider` 安装入口供 `auto-ui-runtime`（Phase 3B）统一注入。

## 2. 架构方案

- 归属 `WIDGET_HOST_CAPABILITY`（`"widget.host/1"`），避免 `auto-explorer` 误依赖 `WIDGET_EDITOR_CAPABILITY` / `code-editor`。
- `seq` 统一为 `i32`（Auto `int`）跨 `widget_host_ops.rs`、`av-core`、`native_std.rs` 与 `auto-ui-tools/store_ir.rs`。
- 3 个原生操作：
  - `9958`: `explorer_ape_preview_catalog() -> str` / `auto.widget.explorer.ape-preview-catalog.v1`
  - `9959`: `explorer_ape_preview_render(path: str, surface: str, max_w: i32, max_h: i32, seq: i32) -> str` / `auto.widget.explorer.ape-preview-render.v1`
  - `9960`: `explorer_ape_preview_cancel(seq: i32) -> bool` / `auto.widget.explorer.ape-preview-cancel.v1`

## 3. 技术栈

Rust 2021、`auto-host-runtime`、`ace-av-core`、`ace-core`、`a2x-ts` JS runtime stub。

## 4. 需求分析与背景调查

- 承接 `PLAN-1587`（`explorer.preview/v1`）与 `PLAN-1604`（`PreviewDispatcher`）。
- 现有 `code_editor_ape_*` 占用至 `9957`（`host_capabilities.rs:689`），`9958..=9960` 为连续空闲号段。

## 5. 详细设计

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/ace-migration/ape-host.md` | 注册原生桥接 `9958..=9960`（`explorer_ape_preview_catalog`、`explorer_ape_preview_render`、`explorer_ape_preview_cancel`），归属 `widget.host/1`，提供 `ExplorerPreviewHostProvider` 安装入口及非抛错 `unavailable` 默认存根。 | 打通 Auto/VM/ACE/A2R 应用层对 `explorer.preview/v1` 宿主的零耦合调用面，供 Phase 3B/3C 接入。 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- `auto-host-runtime` 单测：默认无 provider 返回 `unavailable` JSON / `false`；注册 mock provider 后精确透传 `(path, surface, max_w, max_h, seq)` 并往返返回值。
- `ace-av-core` 单测：默认 `WidgetHost` trait 方法非抛错返回 `Ok(...)`；dispatch 表准确分派 3 个 symbol。
- `ace-core` 查表测试：`widget_host_ops` 含全部 3 个 op 且归属 `WIDGET_HOST_CAPABILITY`。

## 7. 验收标准

- **AC-01（work/review）**：3 个 op 在 `host_capabilities.rs`、`native_intrinsics.rs`、`native_std.rs`、`widget_host_ops.rs`、`av-core/src/widget_host.rs`（及 `a2x-ts/src/runtime/widget_scope.js`）完整登记且签名一致（`seq: i32`）。
- **AC-02（work/review）**：缺省无 provider 时调用永不 panic/Err，返回合法 `unavailable` JSON 或 `false`。
- **AC-03（work/review/merge）**：受影响 crate 单测与 `cargo t auto-ape ace-ape` 全通过且无新增警告。

## 8. 执行步骤

1. 自最新 `origin/master` 在 `D:/autostack/.wt/ape-phase3/auto-lang` 建立分支 `plan-1605-dev`。
2. 登记 `9958..=9960` 与 `ExplorerPreviewHostProvider` 及各派发表。
3. 补齐单测并更新 `docs/specs/ace-migration/ape-host.md`。
4. 独立复审、合并门禁、报告归档并推送 `origin/master`。

## 9. 复审记录

- `stage: review` / `outcome: pass` / `reviewed_commit: 5dc425233b` / Formal review: [docs/reviews/plan-1605.md](../../reviews/plan-1605.md)
- `stage: merge` / `outcome: pass` / `cargo t auto-ape ace-ape` receipt `run-js9xfabl` (`Driver: 193.492s`) / Report: [docs/reports/plan-1605.md](../../reports/plan-1605.md) / Spec: `docs/specs/ace-migration/ape-host.md` (`SD-01`)

## 10. 待澄清事项

无。
