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
const P_STR_I32: &[VT] = &[VT::Str, VT::I32];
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
];

pub fn dotted(receiver: &str, verb: &str) -> String {
    format!("{receiver}.{verb}")
}

pub fn is_dotted_receiver(name: &str) -> bool {
    matches!(name, "fs" | "File" | "Env" | "Process")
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
