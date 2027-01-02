//! PLAN-120 (T-14): Checked widget editor & host builtin catalog
//! (`widget.editor/1`, `widget.host/1`).
//!
//! Single source of truth for source resolution, HIR intrinsic declarations,
//! AV MIR lowering/admission, and A2X TS emission.

use super::resolve::VT;

/// Capability key for checked code-editor builtins (`code_editor_*`).
pub const WIDGET_EDITOR_CAPABILITY: &str = "widget.editor/1";
/// Capability key for checked widget host builtins (`console_*`, `fs.*`, `File.*`, `Env.get`, `Process.exit`).
pub const WIDGET_HOST_CAPABILITY: &str = "widget.host/1";

/// One checked widget host builtin operation.
#[derive(Clone, Copy, Debug)]
pub struct WidgetHostOp {
    /// Source-level callee (`code_editor_text`, `console_log`, `fs.tree`, `File.read_text`, etc.).
    pub callee: &'static str,
    /// Fixed host symbol (`auto.widget.<domain>.<verb>.v1`).
    pub symbol: &'static str,
    pub params: &'static [VT],
    pub result: VT,
    pub capability: &'static str,
}

const P_EMPTY: &[VT] = &[];
const P_STR: &[VT] = &[VT::Str];
const P_2STR: &[VT] = &[VT::Str, VT::Str];
const P_2STR_I32: &[VT] = &[VT::Str, VT::Str, VT::I32];
const P_STR_I32: &[VT] = &[VT::Str, VT::I32];
const P_STR_2I32: &[VT] = &[VT::Str, VT::I32, VT::I32];
const P_STR_2I32_STR: &[VT] = &[VT::Str, VT::I32, VT::I32, VT::Str];
const P_2STR_FLOAT: &[VT] = &[VT::Str, VT::Str, VT::F32];
const P_2STR_I32_2STR_BOOL: &[VT] = &[VT::Str, VT::Str, VT::I32, VT::Str, VT::Str, VT::Bool];
const P_3STR: &[VT] = &[VT::Str, VT::Str, VT::Str];
const P_4STR: &[VT] = &[VT::Str, VT::Str, VT::Str, VT::Str];
const P_STR_2I32_STR_OUT: &[VT] = &[VT::Str, VT::I32, VT::I32, VT::Str];
const P_3STR_2I32: &[VT] = &[VT::Str, VT::Str, VT::Str, VT::I32, VT::I32];
const P_2STR_3I32: &[VT] = &[VT::Str, VT::Str, VT::I32, VT::I32, VT::I32];
const P_2STR_I32_BOOL: &[VT] = &[VT::Str, VT::Str, VT::I32, VT::Bool];
const P_I32: &[VT] = &[VT::I32];

/// Closed catalog of widget editor and host builtins.
pub const WIDGET_HOST_OPS: &[WidgetHostOp] = &[
    // ---- Editor builtins (widget.editor/1) --------------------------------
    WidgetHostOp {
        callee: "code_editor_text",
        symbol: "auto.widget.editor.text.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_set_text",
        symbol: "auto.widget.editor.set-text.v1",
        params: P_2STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_cursor_line",
        symbol: "auto.widget.editor.cursor-line.v1",
        params: P_STR,
        result: VT::I32,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_cursor_col",
        symbol: "auto.widget.editor.cursor-col.v1",
        params: P_STR,
        result: VT::I32,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_selection_len",
        symbol: "auto.widget.editor.selection-len.v1",
        params: P_STR,
        result: VT::I32,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_undo",
        symbol: "auto.widget.editor.undo.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_redo",
        symbol: "auto.widget.editor.redo.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_select_all",
        symbol: "auto.widget.editor.select-all.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_cut",
        symbol: "auto.widget.editor.cut.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_copy",
        symbol: "auto.widget.editor.copy.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_paste",
        symbol: "auto.widget.editor.paste.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_fold_toggle",
        symbol: "auto.widget.editor.fold-toggle.v1",
        params: P_STR_I32,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_fold_hidden_count",
        symbol: "auto.widget.editor.fold-hidden-count.v1",
        params: P_STR,
        result: VT::I32,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_edit",
        symbol: "auto.widget.editor.edit.v1",
        params: P_STR_2I32_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_delta",
        symbol: "auto.widget.editor.delta.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_load_file",
        symbol: "auto.widget.editor.load-file.v1",
        params: P_2STR,
        result: VT::I32,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_save",
        symbol: "auto.widget.editor.save.v1",
        params: P_2STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_set_cursor",
        symbol: "auto.widget.editor.set-cursor.v1",
        params: P_STR_2I32,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_find",
        symbol: "auto.widget.editor.find.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "diff_snapshots",
        symbol: "auto.widget.diff.snapshots.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_outline",
        symbol: "auto.widget.editor.ape-outline.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_state",
        symbol: "auto.widget.editor.ape-state.v1",
        params: P_EMPTY,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_action",
        symbol: "auto.widget.editor.ape-action.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_diff_catalog",
        symbol: "auto.widget.editor.ape-diff-catalog.v1",
        params: P_EMPTY,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_diff",
        symbol: "auto.widget.editor.ape-diff.v1",
        params: P_2STR_I32_2STR_BOOL,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_tab_open",
        symbol: "auto.widget.editor.ape-tab-open.v1",
        params: P_3STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_tab_event",
        symbol: "auto.widget.editor.ape-tab-event.v1",
        params: P_3STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_tab_close",
        symbol: "auto.widget.editor.ape-tab-close.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_tab_view",
        symbol: "auto.widget.editor.ape-tab-view.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_task_catalog",
        symbol: "auto.widget.editor.ape-task-catalog.v1",
        params: P_EMPTY,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_task_run",
        symbol: "auto.widget.editor.ape-task-run.v1",
        params: P_4STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_task_poll",
        symbol: "auto.widget.editor.ape-task-poll.v1",
        params: P_STR_I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_task_cancel",
        symbol: "auto.widget.editor.ape-task-cancel.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_syntax_viewport",
        symbol: "auto.widget.editor.ape-syntax-viewport.v1",
        params: P_STR_2I32_STR_OUT,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_folding",
        symbol: "auto.widget.editor.ape-folding.v1",
        params: P_STR_2I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_decorations",
        symbol: "auto.widget.editor.ape-decorations.v1",
        params: P_STR_2I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_lsp_symbols",
        symbol: "auto.widget.editor.ape-lsp-symbols.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_lsp_navigate",
        symbol: "auto.widget.editor.ape-lsp-navigate.v1",
        params: P_3STR_2I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_lsp_format",
        symbol: "auto.widget.editor.ape-lsp-format.v1",
        params: P_2STR_I32_BOOL,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_ape_doc_event",
        symbol: "auto.widget.editor.ape-doc-event.v1",
        params: P_3STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "scroll_to",
        symbol: "auto.widget.scroll.to.v1",
        params: P_2STR_FLOAT,
        result: VT::Bool,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "shell_add_recent",
        symbol: "auto.widget.shell.add-recent.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "clipboard_set_text",
        symbol: "auto.widget.clipboard.set-text.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // ---- Explorer APE preview builtins (widget.host/1, PLAN-1605) ----------
    WidgetHostOp {
        callee: "explorer_ape_preview_catalog",
        symbol: "auto.widget.explorer.ape-preview-catalog.v1",
        params: P_EMPTY,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "explorer_ape_preview_render",
        symbol: "auto.widget.explorer.ape-preview-render.v1",
        params: P_2STR_3I32,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "explorer_ape_preview_cancel",
        symbol: "auto.widget.explorer.ape-preview-cancel.v1",
        params: P_I32,
        result: VT::Bool,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // ---- Console builtins (widget.host/1) ---------------------------------
    WidgetHostOp {
        callee: "console_log",
        symbol: "auto.widget.console.log.v1",
        params: P_STR,
        result: VT::Unit,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "console_lines",
        symbol: "auto.widget.console.lines.v1",
        params: P_EMPTY,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "console_clear",
        symbol: "auto.widget.console.clear.v1",
        params: P_EMPTY,
        result: VT::Unit,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // ---- Filesystem, File, Env, Process builtins (widget.host/1) ----------
    WidgetHostOp {
        callee: "fs.tree",
        symbol: "auto.widget.fs.tree.v1",
        params: P_STR_I32,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "fs.join",
        symbol: "auto.widget.fs.join.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "File.exists",
        symbol: "auto.widget.file.exists.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "File.read_text",
        symbol: "auto.widget.file.read-text.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "File.write_text",
        symbol: "auto.widget.file.write-text.v1",
        params: P_2STR,
        result: VT::Unit,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "Env.get",
        symbol: "auto.widget.env.get.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "Process.exit",
        symbol: "auto.widget.process.exit.v1",
        params: P_I32,
        result: VT::Unit,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // ---- Session storage builtins (widget.host/1) -------------------------
    // PLAN-1155（W1 包面存储宿主）：`storage.get/set` 抵达拥有存储的宿主。
    // 键/值为文本；宿主侧具名拒绝畸形键，未写的键读回空串（legacy
    // localStorage 口径）。组件面仍走 105 的模型字段仿真（事件道无宿主
    // 执行腿）；包面经本目录解析为 AV host import。
    WidgetHostOp {
        callee: "storage.get",
        symbol: "auto.widget.storage.get.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "storage.set",
        symbol: "auto.widget.storage.set.v1",
        params: P_2STR,
        result: VT::Unit,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // PLAN-1155（W1 包面存储宿主）：`Time.now_sec()` 的受检宿主对应物
    // （组件面仍走 105 的种子字段仿真；包面经本目录直达宿主时钟）。
    WidgetHostOp {
        callee: "Time.now_sec",
        symbol: "auto.widget.time.now-sec.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "Time.now_ms",
        symbol: "auto.widget.time.now-ms.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // PLAN-1190 (W2 041 dock-layout): scroll viewport geometry read-back.
    // Returns JSON text `{ offset_x, offset_y, viewport_w, viewport_h,
    // content_w, content_h }`; resolver wraps it with `auto.json.parse.v1`.
    WidgetHostOp {
        callee: "scroll_state",
        symbol: "auto.widget.scroll.state.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "frame.begin_ms",
        symbol: "auto.widget.frame.begin-ms.v1",
        params: P_EMPTY,
        result: VT::I64,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "frame.present_ms",
        symbol: "auto.widget.frame.present-ms.v1",
        params: P_EMPTY,
        result: VT::I64,
        capability: WIDGET_HOST_CAPABILITY,
    },
    // ---- PLAN-034 (M5 document safety) checked operations ----------------
    WidgetHostOp {
        callee: "code_editor_document_open",
        symbol: "auto.widget.editor.document-open.v1",
        params: P_2STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_document_close",
        symbol: "auto.widget.editor.document-close.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_document_load",
        symbol: "auto.widget.editor.document-load.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_document_save",
        symbol: "auto.widget.editor.document-save.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_document_state",
        symbol: "auto.widget.editor.document-state.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_disk_stamp",
        symbol: "auto.widget.editor.disk-stamp.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_apply_edits",
        symbol: "auto.widget.editor.apply-edits.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_draft",
        symbol: "auto.widget.editor.draft.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    // PLAN-035 (M6) checked single-file search / goto / replace
    WidgetHostOp {
        callee: "code_editor_search",
        symbol: "auto.widget.editor.search.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    // PLAN-058 read-only range reveal + viewport visibility readback
    WidgetHostOp {
        callee: "code_editor_reveal_range",
        symbol: "auto.widget.editor.reveal-range.v1",
        params: P_2STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    // Desktop editor services. Keep the two-argument reveal API above:
    // the scalar-range variant has a different signature and host symbol.
    WidgetHostOp {
        callee: "code_editor_view_snapshot",
        symbol: "auto.widget.editor.view-snapshot.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_view_restore",
        symbol: "auto.widget.editor.view-restore.v1",
        params: P_2STR_I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_focus",
        symbol: "auto.widget.editor.focus.v1",
        params: P_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_read_mode_copy",
        symbol: "auto.widget.editor.read-mode-copy.v1",
        params: P_EMPTY,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_read_mode_select_all",
        symbol: "auto.widget.editor.read-mode-select-all.v1",
        params: P_EMPTY,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_get_selection",
        symbol: "auto.widget.editor.get-selection.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_set_find_highlights",
        symbol: "auto.widget.editor.set-find-highlights.v1",
        params: P_2STR_I32,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_replace_range",
        symbol: "auto.widget.editor.replace-range.v1",
        params: P_STR_2I32_STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_replace_batch",
        symbol: "auto.widget.editor.replace-batch.v1",
        params: P_2STR,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_extract_outline",
        symbol: "auto.widget.editor.extract-outline.v1",
        params: P_2STR_I32,
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_resolve_anchor",
        symbol: "auto.widget.editor.resolve-anchor.v1",
        params: &[VT::Str, VT::Str, VT::I32, VT::Str],
        result: VT::StrOwned,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_schedule_anchor_reveal",
        symbol: "auto.widget.editor.schedule-anchor-reveal.v1",
        params: &[
            VT::I32, VT::Str, VT::Str, VT::I32, VT::Str, VT::Str,
            VT::I32, VT::I32, VT::I32, VT::I32, VT::Str,
        ],
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_cancel_anchor_reveal",
        symbol: "auto.widget.editor.cancel-anchor-reveal.v1",
        params: P_EMPTY,
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_reveal_range",
        symbol: "auto.widget.editor.reveal-range.v2",
        params: &[VT::Str, VT::I32, VT::I32, VT::Bool],
        result: VT::Bool,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    WidgetHostOp {
        callee: "code_editor_parse_json",
        symbol: "auto.widget.editor.parse-json.v1",
        params: P_STR,
        result: VT::Dyn,
        capability: WIDGET_EDITOR_CAPABILITY,
    },
    // File selection is an explicit host capability. These requests only
    // return the selected path, never file contents or write permission.
    WidgetHostOp {
        callee: "dialog_open",
        symbol: "auto.widget.dialog.open.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
    WidgetHostOp {
        callee: "dialog_save",
        symbol: "auto.widget.dialog.save.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: WIDGET_HOST_CAPABILITY,
    },
];

pub fn dotted(receiver: &str, verb: &str) -> String {
    format!("{receiver}.{verb}")
}

pub fn is_dotted_receiver(name: &str) -> bool {
    matches!(name, "fs" | "File" | "Env" | "Process" | "storage" | "Time" | "frame")
}

pub fn is_callee(name: &str) -> bool {
    WIDGET_HOST_OPS.iter().any(|op| op.callee == name)
}

pub fn is_bare_callee(name: &str) -> bool {
    !name.contains('.') && is_callee(name)
}

fn vt_admits(expected: VT, actual: VT) -> bool {
    match expected {
        VT::Str => matches!(actual, VT::Str | VT::StrOwned),
        other => other == actual,
    }
}

pub fn lookup_callee(name: &str, args: &[VT]) -> Option<&'static WidgetHostOp> {
    WIDGET_HOST_OPS.iter().find(|op| {
        op.callee == name
            && op.params.len() == args.len()
            && op
                .params
                .iter()
                .zip(args.iter())
                .all(|(p, a)| vt_admits(*p, *a))
    })
}

pub fn by_symbol(sym: &str) -> Option<&'static WidgetHostOp> {
    WIDGET_HOST_OPS.iter().find(|op| op.symbol == sym)
}

pub fn capability_of(sym: &str) -> Option<&'static str> {
    by_symbol(sym).map(|op| op.capability)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan1605_explorer_preview_ops_registered_under_widget_host() {
        let cat = lookup_callee("explorer_ape_preview_catalog", &[]).expect("catalog op");
        assert_eq!(cat.symbol, "auto.widget.explorer.ape-preview-catalog.v1");
        assert_eq!(cat.capability, WIDGET_HOST_CAPABILITY);
        assert_eq!(cat.result, VT::StrOwned);

        let ren = lookup_callee(
            "explorer_ape_preview_render",
            &[VT::Str, VT::Str, VT::I32, VT::I32, VT::I32],
        )
        .expect("render op");
        assert_eq!(ren.symbol, "auto.widget.explorer.ape-preview-render.v1");
        assert_eq!(ren.capability, WIDGET_HOST_CAPABILITY);
        assert_eq!(ren.result, VT::StrOwned);

        let can = lookup_callee("explorer_ape_preview_cancel", &[VT::I32]).expect("cancel op");
        assert_eq!(can.symbol, "auto.widget.explorer.ape-preview-cancel.v1");
        assert_eq!(can.capability, WIDGET_HOST_CAPABILITY);
        assert_eq!(can.result, VT::Bool);
    }
}
