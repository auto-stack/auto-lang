//! PLAN-120 (T-14): Checked widget editor & host readback/effect channel
//! (`widget.editor/1`, `widget.host/1`).
//!
//! Mirrors `ace-core/src/source/widget_host_ops.rs` at the AV MIR admission
//! and execution layers. All state reads/writes route through the attached
//! `WidgetHostProvider`; execution fails closed when no provider is attached.

use std::borrow::Cow;
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::contract::{StrHandle, StrViewSrc, Value};
use crate::host::{AdmissionError, HostError};
use crate::mir::{MirHostImport, MirModule, MirType};

pub const CATEGORY_EDITOR: &str = "widget.editor/1";
pub const CATEGORY_HOST: &str = "widget.host/1";
pub const MAX_CALL_BYTES: usize = 1 << 20;

#[derive(Clone, Copy, Debug)]
enum ParamKind {
    Text,
    I32,
    F32,
    Bool,
}

#[derive(Clone, Copy, Debug)]
enum ResultKind {
    Str,
    Dyn,
    Bool,
    I32,
    I64,
    /// Unit-returning host ops map to `MirType::I32` at MIR level (returning 0)
    /// so `av.collections/1` and `av.dynamic/1` never intern `MirType::Unit`.
    UnitAsI32,
}

#[derive(Clone, Copy, Debug)]
struct WidgetHostSpec {
    symbol: &'static str,
    category: &'static str,
    params: &'static [ParamKind],
    result: ResultKind,
}

const P_EMPTY: &[ParamKind] = &[];
const P_TEXT: &[ParamKind] = &[ParamKind::Text];
const P_2TEXT: &[ParamKind] = &[ParamKind::Text, ParamKind::Text];
const P_2TEXT_I32: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::I32];
const P_TEXT_I32: &[ParamKind] = &[ParamKind::Text, ParamKind::I32];
const P_TEXT_2I32: &[ParamKind] = &[ParamKind::Text, ParamKind::I32, ParamKind::I32];
const P_TEXT_2I32_TEXT: &[ParamKind] = &[ParamKind::Text, ParamKind::I32, ParamKind::I32, ParamKind::Text];
const P_2TEXT_F32: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::F32];
const P_2TEXT_I32_2TEXT_BOOL: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::Text, ParamKind::Text, ParamKind::Bool];
const P_3TEXT: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::Text];
const P_4TEXT: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::Text, ParamKind::Text];
const P_3TEXT_2I32: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::I32];
const P_2TEXT_3I32: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::I32, ParamKind::I32];
const P_2TEXT_I32_BOOL: &[ParamKind] = &[ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::Bool];
const P_I32: &[ParamKind] = &[ParamKind::I32];

const SPECS: &[WidgetHostSpec] = &[
    // Editor
    WidgetHostSpec { symbol: "auto.widget.editor.text.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.set-text.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.cursor-line.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.editor.cursor-col.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.editor.selection-len.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.editor.undo.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.redo.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.select-all.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.cut.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.copy.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.paste.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.fold-toggle.v1", category: CATEGORY_EDITOR, params: P_TEXT_I32, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.fold-hidden-count.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.editor.edit.v1", category: CATEGORY_EDITOR, params: P_TEXT_2I32_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.delta.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.load-file.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.editor.save.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.set-cursor.v1", category: CATEGORY_EDITOR, params: P_TEXT_2I32, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.find.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.diff.snapshots.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-outline.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-state.v1", category: CATEGORY_EDITOR, params: P_EMPTY, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-action.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-diff-catalog.v1", category: CATEGORY_EDITOR, params: P_EMPTY, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-diff.v1", category: CATEGORY_EDITOR, params: P_2TEXT_I32_2TEXT_BOOL, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-tab-open.v1", category: CATEGORY_EDITOR, params: P_3TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-tab-event.v1", category: CATEGORY_EDITOR, params: P_3TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-tab-close.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-tab-view.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-task-catalog.v1", category: CATEGORY_EDITOR, params: P_EMPTY, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-task-run.v1", category: CATEGORY_EDITOR, params: P_4TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-task-poll.v1", category: CATEGORY_EDITOR, params: P_TEXT_I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-task-cancel.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-syntax-viewport.v1", category: CATEGORY_EDITOR, params: P_TEXT_2I32_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-folding.v1", category: CATEGORY_EDITOR, params: P_TEXT_2I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-decorations.v1", category: CATEGORY_EDITOR, params: P_TEXT_2I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-lsp-symbols.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-lsp-navigate.v1", category: CATEGORY_EDITOR, params: P_3TEXT_2I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-lsp-format.v1", category: CATEGORY_EDITOR, params: P_2TEXT_I32_BOOL, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.ape-doc-event.v1", category: CATEGORY_EDITOR, params: P_3TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.scroll.to.v1", category: CATEGORY_HOST, params: P_2TEXT_F32, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.shell.add-recent.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.clipboard.set-text.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Bool },
    // Explorer APE preview builtins (PLAN-1605, widget.host/1)
    WidgetHostSpec { symbol: "auto.widget.explorer.ape-preview-catalog.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.explorer.ape-preview-render.v1", category: CATEGORY_HOST, params: P_2TEXT_3I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.explorer.ape-preview-cancel.v1", category: CATEGORY_HOST, params: P_I32, result: ResultKind::Bool },
    // Console
    WidgetHostSpec { symbol: "auto.widget.console.log.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::UnitAsI32 },
    WidgetHostSpec { symbol: "auto.widget.console.lines.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.console.clear.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::UnitAsI32 },
    // Host FS / File / Env / Process
    WidgetHostSpec { symbol: "auto.widget.fs.tree.v1", category: CATEGORY_HOST, params: P_TEXT_I32, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.fs.join.v1", category: CATEGORY_HOST, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.file.exists.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.file.read-text.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.file.write-text.v1", category: CATEGORY_HOST, params: P_2TEXT, result: ResultKind::UnitAsI32 },
    WidgetHostSpec { symbol: "auto.widget.env.get.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.process.exit.v1", category: CATEGORY_HOST, params: P_I32, result: ResultKind::UnitAsI32 },
    // PLAN-1155（W1 包面存储宿主）：拥有存储的宿主的读写面。
    WidgetHostSpec { symbol: "auto.widget.storage.get.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.storage.set.v1", category: CATEGORY_HOST, params: P_2TEXT, result: ResultKind::UnitAsI32 },
    WidgetHostSpec { symbol: "auto.widget.time.now-sec.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.time.now-ms.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::I32 },
    WidgetHostSpec { symbol: "auto.widget.scroll.state.v1", category: CATEGORY_HOST, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.frame.begin-ms.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::I64 },
    WidgetHostSpec { symbol: "auto.widget.frame.present-ms.v1", category: CATEGORY_HOST, params: P_EMPTY, result: ResultKind::I64 },
    // PLAN-034 (M5) checked document operations
    WidgetHostSpec { symbol: "auto.widget.editor.document-open.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.document-close.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Bool },
    WidgetHostSpec { symbol: "auto.widget.editor.document-load.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.document-save.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.document-state.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.disk-stamp.v1", category: CATEGORY_EDITOR, params: P_TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.apply-edits.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    WidgetHostSpec { symbol: "auto.widget.editor.draft.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    // PLAN-035 (M6) checked single-file search / goto / replace
    WidgetHostSpec { symbol: "auto.widget.editor.search.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    // PLAN-058 read-only range reveal + viewport visibility readback
    WidgetHostSpec { symbol: "auto.widget.editor.reveal-range.v1", category: CATEGORY_EDITOR, params: P_2TEXT, result: ResultKind::Str },
    // Typed MIR imports for the desktop host tables 8 and 9. The native
    // state-root host handles them. Other providers still reject unknown calls.
    WidgetHostSpec {
        symbol: "auto.widget.editor.view-snapshot.v1",
        category: CATEGORY_EDITOR,
        params: P_TEXT,
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.view-restore.v1",
        category: CATEGORY_EDITOR,
        params: P_2TEXT_I32,
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.focus.v1",
        category: CATEGORY_EDITOR,
        params: P_TEXT,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.read-mode-copy.v1",
        category: CATEGORY_EDITOR,
        params: P_EMPTY,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.read-mode-select-all.v1",
        category: CATEGORY_EDITOR,
        params: P_EMPTY,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.get-selection.v1",
        category: CATEGORY_EDITOR,
        params: P_TEXT,
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.set-find-highlights.v1",
        category: CATEGORY_EDITOR,
        params: P_2TEXT_I32,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.replace-range.v1",
        category: CATEGORY_EDITOR,
        params: P_TEXT_2I32_TEXT,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.replace-batch.v1",
        category: CATEGORY_EDITOR,
        params: P_2TEXT,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.extract-outline.v1",
        category: CATEGORY_EDITOR,
        params: P_2TEXT_I32,
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.resolve-anchor.v1",
        category: CATEGORY_EDITOR,
        params: &[ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::Text],
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.schedule-anchor-reveal.v1",
        category: CATEGORY_EDITOR,
        params: &[
            ParamKind::I32, ParamKind::Text, ParamKind::Text, ParamKind::I32,
            ParamKind::Text, ParamKind::Text, ParamKind::I32, ParamKind::I32,
            ParamKind::I32, ParamKind::I32, ParamKind::Text,
        ],
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.cancel-anchor-reveal.v1",
        category: CATEGORY_EDITOR,
        params: P_EMPTY,
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.reveal-range.v2",
        category: CATEGORY_EDITOR,
        params: &[ParamKind::Text, ParamKind::I32, ParamKind::I32, ParamKind::Bool],
        result: ResultKind::Bool,
    },
    WidgetHostSpec {
        symbol: "auto.widget.editor.parse-json.v1",
        category: CATEGORY_EDITOR,
        params: P_TEXT,
        result: ResultKind::Dyn,
    },
    WidgetHostSpec {
        symbol: "auto.widget.dialog.open.v1",
        category: CATEGORY_HOST,
        params: P_TEXT,
        result: ResultKind::Str,
    },
    WidgetHostSpec {
        symbol: "auto.widget.dialog.save.v1",
        category: CATEGORY_HOST,
        params: P_TEXT,
        result: ResultKind::Str,
    },
];

fn lookup_spec(symbol: &str) -> Option<&'static WidgetHostSpec> {
    SPECS.iter().find(|s| s.symbol == symbol)
}

pub fn is_widget_host_symbol(symbol: &str) -> bool {
    lookup_spec(symbol).is_some()
}

pub fn is_widget_host_capability(cap: &str) -> bool {
    matches!(cap, CATEGORY_EDITOR | CATEGORY_HOST)
}

pub fn declaration(symbol: &str, sig: u32) -> Result<MirHostImport, AdmissionError> {
    let spec = lookup_spec(symbol).ok_or_else(|| AdmissionError {
        code: "widget.host.unknown-symbol",
        message: format!("unknown widget host symbol `{symbol}`"),
    })?;
    Ok(MirHostImport {
        category: spec.category.into(),
        symbol: spec.symbol.into(),
        sig,
        capability: spec.category.into(),
        max_call_bytes: MAX_CALL_BYTES as u32,
    })
}

pub fn validate_import(module: &MirModule, h: &MirHostImport) -> Result<(), AdmissionError> {
    let Some(spec) = lookup_spec(&h.symbol) else {
        return Err(AdmissionError {
            code: "widget.host.unknown-symbol",
            message: format!("unknown widget host symbol `{}`", h.symbol),
        });
    };
    let sig_ok = module.sig_of(h.sig).is_some_and(|sig| {
        if sig.params.len() != spec.params.len() {
            return false;
        }
        let params_ok = sig.params.iter().zip(spec.params).all(|(&ti, kind)| {
            let ty = module.types.get(ti as usize);
            match kind {
                ParamKind::Text => matches!(ty, Some(MirType::Str | MirType::StrView)),
                ParamKind::I32 => ty == Some(&MirType::I32),
                ParamKind::F32 => ty == Some(&MirType::F32),
                ParamKind::Bool => ty == Some(&MirType::Bool),
            }
        });
        let result_ty = module.types.get(sig.result as usize);
        let result_ok = match spec.result {
            ResultKind::Str => result_ty == Some(&MirType::Str),
            ResultKind::Dyn => result_ty == Some(&MirType::Dyn),
            ResultKind::Bool => result_ty == Some(&MirType::Bool),
            ResultKind::I32 | ResultKind::UnitAsI32 => result_ty == Some(&MirType::I32),
            ResultKind::I64 => result_ty == Some(&MirType::I64),
        };
        params_ok && result_ok
    });
    if h.category != spec.category
        || h.capability != spec.category
        || h.max_call_bytes != MAX_CALL_BYTES as u32
        || !sig_ok
    {
        return Err(AdmissionError {
            code: "widget.host.signature",
            message: format!("widget host signature/capability mismatch for `{}`", h.symbol),
        });
    }
    if !module.capabilities.iter().any(|c| c == spec.category) {
        return Err(AdmissionError {
            code: "widget.host.unauthorized",
            message: format!("widget host capability `{}` is missing", spec.category),
        });
    }
    Ok(())
}

/// Host readback/effect channel for checked widget execution.
pub trait WidgetHostProvider: Send {
    fn editor_text(&mut self, key: &str) -> Result<String, HostError>;
    fn editor_set_text(&mut self, key: &str, text: &str) -> Result<bool, HostError>;
    fn editor_cursor_line(&mut self, key: &str) -> Result<i32, HostError>;
    fn editor_cursor_col(&mut self, key: &str) -> Result<i32, HostError>;
    fn editor_selection_len(&mut self, key: &str) -> Result<i32, HostError>;
    fn editor_undo(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_redo(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_select_all(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_cut(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_copy(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_paste(&mut self, key: &str) -> Result<bool, HostError>;
    fn editor_fold_toggle(&mut self, key: &str, line_1based: i32) -> Result<bool, HostError>;
    fn editor_fold_hidden_count(&mut self, key: &str) -> Result<i32, HostError>;
    fn editor_edit(&mut self, _key: &str, _start: i32, _end: i32, _text: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.edit.v1: unsupported by this host provider".into()))
    }
    fn editor_delta(&mut self, _key: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.delta.v1: unsupported by this host provider".into()))
    }
    fn editor_load_file(&mut self, _key: &str, _path: &str) -> Result<i32, HostError> {
        Err(HostError::Io("auto.widget.editor.load-file.v1: unsupported by this host provider".into()))
    }
    fn editor_save(&mut self, _key: &str, _path: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.save.v1: unsupported by this host provider".into()))
    }
    fn editor_document_open(&mut self, _key: &str, _meta_json: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.document-open.v1: unsupported by this host provider".into()))
    }
    fn editor_document_close(&mut self, _key: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.document-close.v1: unsupported by this host provider".into()))
    }
    fn editor_document_load(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.document-load.v1: unsupported by this host provider".into()))
    }
    fn editor_document_save(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.document-save.v1: unsupported by this host provider".into()))
    }
    fn editor_document_state(&mut self, _key: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.document-state.v1: unsupported by this host provider".into()))
    }
    fn editor_disk_stamp(&mut self, _path: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.disk-stamp.v1: unsupported by this host provider".into()))
    }
    fn editor_apply_edits(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.apply-edits.v1: unsupported by this host provider".into()))
    }
    fn editor_draft(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.draft.v1: unsupported by this host provider".into()))
    }
    fn editor_search(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.search.v1: unsupported by this host provider".into()))
    }
    fn editor_reveal_range(&mut self, _key: &str, _request_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.reveal-range.v1: unsupported by this host provider".into()))
    }
    fn editor_set_cursor(&mut self, _key: &str, _line: i32, _col: i32) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.set-cursor.v1: unsupported by this host provider".into()))
    }
    fn editor_find(&mut self, _key: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.editor.find.v1: unsupported by this host provider".into()))
    }
    fn diff_snapshots(&mut self, _key_a: &str, _key_b: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.diff.snapshots.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_outline(&mut self, _key: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-outline.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_state(&mut self) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-state.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_action(&mut self, _action_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-action.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_diff_catalog(&mut self) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-diff-catalog.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_diff(&mut self, _path_a: &str, _path_b: &str, _ctx: i32, _provider_id: &str, _filter_id: &str, _hide_unimportant: bool) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-diff.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_tab_open(&mut self, _plugin_id: &str, _tab_type: &str, _init_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-tab-open.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_tab_event(&mut self, _tab_id: &str, _action: &str, _payload_json: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-tab-event.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_tab_close(&mut self, _tab_id: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-tab-close.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_tab_view(&mut self, _tab_id: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-tab-view.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_task_catalog(&mut self) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-task-catalog.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_task_run(&mut self, _plugin_id: &str, _task_id: &str, _args_json: &str, _workspace_root: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-task-run.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_task_poll(&mut self, _run_id: &str, _since_seq: i32) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-task-poll.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_task_cancel(&mut self, _run_id: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-task-cancel.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_syntax_viewport(&mut self, _key: &str, _start_line: i32, _end_line: i32, _carry_state: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-syntax-viewport.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_folding(&mut self, _key: &str, _start_line: i32, _end_line: i32) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-folding.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_decorations(&mut self, _key: &str, _start_line: i32, _end_line: i32) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-decorations.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_lsp_symbols(&mut self, _key: &str, _file_path: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-lsp-symbols.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_lsp_navigate(&mut self, _key: &str, _file_path: &str, _mode: &str, _line: i32, _col: i32) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-lsp-navigate.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_lsp_format(&mut self, _key: &str, _file_path: &str, _tab_size: i32, _insert_spaces: bool) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-lsp-format.v1: unsupported by this host provider".into()))
    }
    fn editor_ape_doc_event(&mut self, _key: &str, _kind: &str, _file_path: &str) -> Result<String, HostError> {
        Err(HostError::Io("auto.widget.editor.ape-doc-event.v1: unsupported by this host provider".into()))
    }
    fn scroll_to(&mut self, _handle: &str, _axis: &str, _offset: f32) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.scroll.to.v1: unsupported by this host provider".into()))
    }
    fn shell_add_recent(&mut self, _path: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.shell.add-recent.v1: unsupported by this host provider".into()))
    }
    fn clipboard_set_text(&mut self, _text: &str) -> Result<bool, HostError> {
        Err(HostError::Io("auto.widget.clipboard.set-text.v1: unsupported by this host provider".into()))
    }
    /// PLAN-1605 (9958): non-raising default returns `unavailable` JSON.
    fn explorer_ape_preview_catalog(&mut self) -> Result<String, HostError> {
        Ok(r#"{"ok":false,"status":"unavailable","plugins":[]}"#.to_string())
    }
    /// PLAN-1605 (9959): non-raising default returns `unavailable` JSON.
    fn explorer_ape_preview_render(
        &mut self,
        _path: &str,
        _surface: &str,
        _max_w: i32,
        _max_h: i32,
        _seq: i32,
    ) -> Result<String, HostError> {
        Ok(r#"{"ok":false,"status":"unavailable","err":"preview host unavailable"}"#.to_string())
    }
    /// PLAN-1605 (9960): non-raising default returns `false`.
    fn explorer_ape_preview_cancel(&mut self, _seq: i32) -> Result<bool, HostError> {
        Ok(false)
    }

    fn console_log(&mut self, line: &str) -> Result<(), HostError>;
    fn console_lines(&mut self) -> Result<String, HostError>;
    fn console_clear(&mut self) -> Result<(), HostError>;

    fn fs_tree(&mut self, root: &str, max_depth: i32) -> Result<String, HostError>;
    fn fs_join(&mut self, a: &str, b: &str) -> Result<String, HostError>;
    fn file_exists(&mut self, path: &str) -> Result<bool, HostError>;
    fn file_read_text(&mut self, path: &str) -> Result<String, HostError>;
    fn file_write_text(&mut self, path: &str, content: &str) -> Result<(), HostError>;
    fn env_get(&mut self, name: &str) -> Result<String, HostError>;
    fn process_exit(&mut self, code: i32) -> Result<(), HostError>;

    /// PLAN-1155: session storage owned by the host. Reads of unwritten keys
    /// return empty text (legacy localStorage parity); malformed keys are a
    /// named error, never a silent empty.
    fn storage_get(&mut self, key: &str) -> Result<String, HostError>;
    fn storage_set(&mut self, key: &str, value: &str) -> Result<(), HostError>;

    /// PLAN-1155: wall-clock seconds (`Time.now_sec()` parity).
    fn time_now_sec(&mut self) -> Result<i32, HostError>;

    /// PLAN-1216 Wave 4h: monotonic/wall-clock milliseconds (`Time.now_ms()`).
    fn time_now_ms(&mut self) -> Result<i32, HostError> {
        self.time_now_sec().map(|s| s.saturating_mul(1000))
    }

    /// PLAN-1190 (W2 041 dock-layout): scroll viewport geometry JSON snapshot.
    fn scroll_state(&mut self, _handle: &str) -> Result<String, HostError> {
        Ok("{\"offset_x\":0,\"offset_y\":0,\"viewport_w\":0,\"viewport_h\":0,\"content_w\":0,\"content_h\":0}".to_string())
    }

    fn frame_begin_ms(&mut self) -> Result<i64, HostError> {
        Err(HostError::Io("auto.widget.frame.begin-ms.v1: unsupported by this host provider".into()))
    }
    fn frame_present_ms(&mut self) -> Result<i64, HostError> {
        Err(HostError::Io("auto.widget.frame.present-ms.v1: unsupported by this host provider".into()))
    }
}

fn text_str<'a>(val: &'a Value, op: &str) -> Result<Cow<'a, str>, HostError> {
    let bytes = match val {
        Value::Str(h) => Cow::Borrowed(h.bytes()),
        Value::StrView(view) => {
            let range = |buf: &[u8]| {
                crate::owned_text::scalar_range_to_bytes(buf, view.start as i32, view.end as i32)
                    .map(|(s, e)| s..e)
                    .map_err(|_| HostError::Io(format!("{op}: invalid text range")))
            };
            match &view.src {
                StrViewSrc::Static { buf } => Cow::Borrowed(&buf[range(buf)?]),
                StrViewSrc::Share(_) => {
                    let resolved = crate::place::resolve_share_view(view)
                        .ok_or_else(|| HostError::Io(format!("{op}: stale text view")))?;
                    let b = resolved.handle.bytes();
                    Cow::Owned(b[range(b)?].to_vec())
                }
            }
        }
        other => {
            return Err(HostError::Io(format!(
                "{op}: expected text argument, got {}",
                other.type_name()
            )));
        }
    };
    match bytes {
        Cow::Borrowed(b) => std::str::from_utf8(b)
            .map(Cow::Borrowed)
            .map_err(|_| HostError::Io(format!("{op}: invalid UTF-8 text"))),
        Cow::Owned(v) => String::from_utf8(v)
            .map(Cow::Owned)
            .map_err(|_| HostError::Io(format!("{op}: invalid UTF-8 text"))),
    }
}

fn int_arg(val: &Value, op: &str) -> Result<i32, HostError> {
    match val {
        Value::I32(n) => Ok(*n),
        other => Err(HostError::Io(format!(
            "{op}: expected int argument, got {}",
            other.type_name()
        ))),
    }
}

fn float_arg(val: &Value, op: &str) -> Result<f32, HostError> {
    match val {
        Value::F32(n) => Ok(*n),
        other => Err(HostError::Io(format!(
            "{op}: expected float argument, got {}",
            other.type_name()
        ))),
    }
}

fn bool_arg(val: &Value, op: &str) -> Result<bool, HostError> {
    match val {
        Value::Bool(b) => Ok(*b),
        other => Err(HostError::Io(format!(
            "{op}: expected bool argument, got {}",
            other.type_name()
        ))),
    }
}

fn owned_str(s: String) -> Value {
    Value::Str(StrHandle::detached(s.into_bytes().into_boxed_slice()))
}

/// Dispatch one checked widget host call through the attached host provider.
pub fn dispatch(
    symbol: &str,
    args: &[Value],
    provider: Option<&Arc<Mutex<dyn WidgetHostProvider>>>,
) -> Result<Value, HostError> {
    let Some(provider) = provider else {
        return Err(HostError::Io(format!(
            "widget.host: no host provider attached for `{symbol}`"
        )));
    };
    let mut guard = provider
        .lock()
        .map_err(|_| HostError::Io("widget.host: provider lock poisoned".into()))?;
    match symbol {
        "auto.widget.editor.text.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_text(&key).map(owned_str)
        }
        "auto.widget.editor.set-text.v1" => {
            let [k, t] = args else { return Err(HostError::Io("expected (key, text)".into())); };
            let key = text_str(k, symbol)?;
            let text = text_str(t, symbol)?;
            guard.editor_set_text(&key, &text).map(Value::Bool)
        }
        "auto.widget.editor.cursor-line.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_cursor_line(&key).map(Value::I32)
        }
        "auto.widget.editor.cursor-col.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_cursor_col(&key).map(Value::I32)
        }
        "auto.widget.editor.selection-len.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_selection_len(&key).map(Value::I32)
        }
        "auto.widget.editor.undo.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_undo(&key).map(Value::Bool)
        }
        "auto.widget.editor.redo.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_redo(&key).map(Value::Bool)
        }
        "auto.widget.editor.select-all.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_select_all(&key).map(Value::Bool)
        }
        "auto.widget.editor.cut.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_cut(&key).map(Value::Bool)
        }
        "auto.widget.editor.copy.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_copy(&key).map(Value::Bool)
        }
        "auto.widget.editor.paste.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_paste(&key).map(Value::Bool)
        }
        "auto.widget.editor.fold-toggle.v1" => {
            let [k, l] = args else { return Err(HostError::Io("expected (key, line)".into())); };
            let key = text_str(k, symbol)?;
            let line = int_arg(l, symbol)?;
            guard.editor_fold_toggle(&key, line).map(Value::Bool)
        }
        "auto.widget.editor.fold-hidden-count.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_fold_hidden_count(&key).map(Value::I32)
        }
        "auto.widget.editor.edit.v1" => {
            let [k, s, e, t] = args else { return Err(HostError::Io("expected (key, start, end, text)".into())); };
            let key = text_str(k, symbol)?;
            let start = int_arg(s, symbol)?;
            let end = int_arg(e, symbol)?;
            let text = text_str(t, symbol)?;
            guard.editor_edit(&key, start, end, &text).map(Value::Bool)
        }
        "auto.widget.editor.delta.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_delta(&key).map(owned_str)
        }
        "auto.widget.editor.load-file.v1" => {
            let [k, p] = args else { return Err(HostError::Io("expected (key, path)".into())); };
            let key = text_str(k, symbol)?;
            let path = text_str(p, symbol)?;
            guard.editor_load_file(&key, &path).map(Value::I32)
        }
        "auto.widget.editor.save.v1" => {
            let [k, p] = args else { return Err(HostError::Io("expected (key, path)".into())); };
            let key = text_str(k, symbol)?;
            let path = text_str(p, symbol)?;
            guard.editor_save(&key, &path).map(Value::Bool)
        }
        "auto.widget.editor.document-open.v1" => {
            let [k, m] = args else { return Err(HostError::Io("expected (key, meta_json)".into())); };
            let key = text_str(k, symbol)?;
            let meta = text_str(m, symbol)?;
            guard.editor_document_open(&key, &meta).map(Value::Bool)
        }
        "auto.widget.editor.document-close.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_document_close(&key).map(Value::Bool)
        }
        "auto.widget.editor.document-load.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_document_load(&key, &req).map(owned_str)
        }
        "auto.widget.editor.document-save.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_document_save(&key, &req).map(owned_str)
        }
        "auto.widget.editor.document-state.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_document_state(&key).map(owned_str)
        }
        "auto.widget.editor.disk-stamp.v1" => {
            let path = text_str(args.first().ok_or_else(|| HostError::Io("missing path".into()))?, symbol)?;
            guard.editor_disk_stamp(&path).map(owned_str)
        }
        "auto.widget.editor.apply-edits.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_apply_edits(&key, &req).map(owned_str)
        }
        "auto.widget.editor.draft.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_draft(&key, &req).map(owned_str)
        }
        "auto.widget.editor.search.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_search(&key, &req).map(owned_str)
        }
        "auto.widget.editor.reveal-range.v1" => {
            let [k, r] = args else { return Err(HostError::Io("expected (key, request_json)".into())); };
            let key = text_str(k, symbol)?;
            let req = text_str(r, symbol)?;
            guard.editor_reveal_range(&key, &req).map(owned_str)
        }
        "auto.widget.editor.set-cursor.v1" => {
            let [k, l, c] = args else { return Err(HostError::Io("expected (key, line, col)".into())); };
            let key = text_str(k, symbol)?;
            let line = int_arg(l, symbol)?;
            let col = int_arg(c, symbol)?;
            guard.editor_set_cursor(&key, line, col).map(Value::Bool)
        }
        "auto.widget.editor.find.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_find(&key).map(Value::Bool)
        }
        "auto.widget.diff.snapshots.v1" => {
            let [a, b] = args else { return Err(HostError::Io("expected (key_a, key_b)".into())); };
            let ka = text_str(a, symbol)?;
            let kb = text_str(b, symbol)?;
            guard.diff_snapshots(&ka, &kb).map(owned_str)
        }
        "auto.widget.editor.ape-outline.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.editor_ape_outline(&key).map(owned_str)
        }
        "auto.widget.editor.ape-state.v1" => guard.editor_ape_state().map(owned_str),
        "auto.widget.editor.ape-action.v1" => {
            let act = text_str(args.first().ok_or_else(|| HostError::Io("missing action_json".into()))?, symbol)?;
            guard.editor_ape_action(&act).map(owned_str)
        }
        "auto.widget.editor.ape-diff-catalog.v1" => guard.editor_ape_diff_catalog().map(owned_str),
        "auto.widget.editor.ape-diff.v1" => {
            let [pa, pb, ctx, pid, fid, hide] = args else { return Err(HostError::Io("expected (path_a, path_b, ctx, provider_id, filter_id, hide_unimportant)".into())); };
            let path_a = text_str(pa, symbol)?;
            let path_b = text_str(pb, symbol)?;
            let c = int_arg(ctx, symbol)?;
            let provider_id = text_str(pid, symbol)?;
            let filter_id = text_str(fid, symbol)?;
            let hide_unimportant = bool_arg(hide, symbol)?;
            guard.editor_ape_diff(&path_a, &path_b, c, &provider_id, &filter_id, hide_unimportant).map(owned_str)
        }
        "auto.widget.editor.ape-tab-open.v1" => {
            let [pid, tt, ij] = args else { return Err(HostError::Io("expected (plugin_id, tab_type, init_json)".into())); };
            let plugin_id = text_str(pid, symbol)?;
            let tab_type = text_str(tt, symbol)?;
            let init_json = text_str(ij, symbol)?;
            guard.editor_ape_tab_open(&plugin_id, &tab_type, &init_json).map(owned_str)
        }
        "auto.widget.editor.ape-tab-event.v1" => {
            let [tid, act, pj] = args else { return Err(HostError::Io("expected (tab_id, action, payload_json)".into())); };
            let tab_id = text_str(tid, symbol)?;
            let action = text_str(act, symbol)?;
            let payload_json = text_str(pj, symbol)?;
            guard.editor_ape_tab_event(&tab_id, &action, &payload_json).map(owned_str)
        }
        "auto.widget.editor.ape-tab-close.v1" => {
            let tid = text_str(args.first().ok_or_else(|| HostError::Io("missing tab_id".into()))?, symbol)?;
            guard.editor_ape_tab_close(&tid).map(owned_str)
        }
        "auto.widget.editor.ape-tab-view.v1" => {
            let tid = text_str(args.first().ok_or_else(|| HostError::Io("missing tab_id".into()))?, symbol)?;
            guard.editor_ape_tab_view(&tid).map(owned_str)
        }
        "auto.widget.editor.ape-task-catalog.v1" => guard.editor_ape_task_catalog().map(owned_str),
        "auto.widget.editor.ape-task-run.v1" => {
            let [pid, tid, aj, ws] = args else { return Err(HostError::Io("expected (plugin_id, task_id, args_json, workspace_root)".into())); };
            let plugin_id = text_str(pid, symbol)?;
            let task_id = text_str(tid, symbol)?;
            let args_json = text_str(aj, symbol)?;
            let workspace_root = text_str(ws, symbol)?;
            guard.editor_ape_task_run(&plugin_id, &task_id, &args_json, &workspace_root).map(owned_str)
        }
        "auto.widget.editor.ape-task-poll.v1" => {
            let [rid, seq] = args else { return Err(HostError::Io("expected (run_id, since_seq)".into())); };
            let run_id = text_str(rid, symbol)?;
            let since_seq = int_arg(seq, symbol)?;
            guard.editor_ape_task_poll(&run_id, since_seq).map(owned_str)
        }
        "auto.widget.editor.ape-task-cancel.v1" => {
            let rid = text_str(args.first().ok_or_else(|| HostError::Io("missing run_id".into()))?, symbol)?;
            guard.editor_ape_task_cancel(&rid).map(owned_str)
        }
        "auto.widget.editor.ape-syntax-viewport.v1" => {
            let [k, s, e, cs] = args else { return Err(HostError::Io("expected (key, start_line, end_line, carry_state)".into())); };
            let key = text_str(k, symbol)?;
            let start_line = int_arg(s, symbol)?;
            let end_line = int_arg(e, symbol)?;
            let carry_state = text_str(cs, symbol)?;
            guard.editor_ape_syntax_viewport(&key, start_line, end_line, &carry_state).map(owned_str)
        }
        "auto.widget.editor.ape-folding.v1" => {
            let [k, s, e] = args else { return Err(HostError::Io("expected (key, start_line, end_line)".into())); };
            let key = text_str(k, symbol)?;
            let start_line = int_arg(s, symbol)?;
            let end_line = int_arg(e, symbol)?;
            guard.editor_ape_folding(&key, start_line, end_line).map(owned_str)
        }
        "auto.widget.editor.ape-decorations.v1" => {
            let [k, s, e] = args else { return Err(HostError::Io("expected (key, start_line, end_line)".into())); };
            let key = text_str(k, symbol)?;
            let start_line = int_arg(s, symbol)?;
            let end_line = int_arg(e, symbol)?;
            guard.editor_ape_decorations(&key, start_line, end_line).map(owned_str)
        }
        "auto.widget.editor.ape-lsp-symbols.v1" => {
            let [k, fp] = args else { return Err(HostError::Io("expected (key, file_path)".into())); };
            let key = text_str(k, symbol)?;
            let file_path = text_str(fp, symbol)?;
            guard.editor_ape_lsp_symbols(&key, &file_path).map(owned_str)
        }
        "auto.widget.editor.ape-lsp-navigate.v1" => {
            let [k, fp, m, l, c] = args else { return Err(HostError::Io("expected (key, file_path, mode, line, col)".into())); };
            let key = text_str(k, symbol)?;
            let file_path = text_str(fp, symbol)?;
            let mode = text_str(m, symbol)?;
            let line = int_arg(l, symbol)?;
            let col = int_arg(c, symbol)?;
            guard.editor_ape_lsp_navigate(&key, &file_path, &mode, line, col).map(owned_str)
        }
        "auto.widget.editor.ape-lsp-format.v1" => {
            let [k, fp, ts, ins] = args else { return Err(HostError::Io("expected (key, file_path, tab_size, insert_spaces)".into())); };
            let key = text_str(k, symbol)?;
            let file_path = text_str(fp, symbol)?;
            let tab_size = int_arg(ts, symbol)?;
            let insert_spaces = bool_arg(ins, symbol)?;
            guard.editor_ape_lsp_format(&key, &file_path, tab_size, insert_spaces).map(owned_str)
        }
        "auto.widget.editor.ape-doc-event.v1" => {
            let [k, kd, fp] = args else { return Err(HostError::Io("expected (key, kind, file_path)".into())); };
            let key = text_str(k, symbol)?;
            let kind = text_str(kd, symbol)?;
            let file_path = text_str(fp, symbol)?;
            guard.editor_ape_doc_event(&key, &kind, &file_path).map(owned_str)
        }
        "auto.widget.scroll.to.v1" => {
            let [h, a, o] = args else { return Err(HostError::Io("expected (handle, axis, offset)".into())); };
            let handle = text_str(h, symbol)?;
            let axis = text_str(a, symbol)?;
            let offset = float_arg(o, symbol)?;
            guard.scroll_to(&handle, &axis, offset).map(Value::Bool)
        }
        "auto.widget.shell.add-recent.v1" => {
            let path = text_str(args.first().ok_or_else(|| HostError::Io("missing path".into()))?, symbol)?;
            guard.shell_add_recent(&path).map(Value::Bool)
        }
        "auto.widget.clipboard.set-text.v1" => {
            let text = text_str(args.first().ok_or_else(|| HostError::Io("missing text".into()))?, symbol)?;
            guard.clipboard_set_text(&text).map(Value::Bool)
        }
        "auto.widget.explorer.ape-preview-catalog.v1" => {
            guard.explorer_ape_preview_catalog().map(owned_str)
        }
        "auto.widget.explorer.ape-preview-render.v1" => {
            let [p, s, mw, mh, seq] = args else {
                return Err(HostError::Io("expected (path, surface, max_w, max_h, seq)".into()));
            };
            let path = text_str(p, symbol)?;
            let surface = text_str(s, symbol)?;
            let max_w = int_arg(mw, symbol)?;
            let max_h = int_arg(mh, symbol)?;
            let seq = int_arg(seq, symbol)?;
            guard
                .explorer_ape_preview_render(&path, &surface, max_w, max_h, seq)
                .map(owned_str)
        }
        "auto.widget.explorer.ape-preview-cancel.v1" => {
            let seq = int_arg(args.first().ok_or_else(|| HostError::Io("missing seq".into()))?, symbol)?;
            guard.explorer_ape_preview_cancel(seq).map(Value::Bool)
        }
        "auto.widget.console.log.v1" => {
            let line = text_str(args.first().ok_or_else(|| HostError::Io("missing line".into()))?, symbol)?;
            guard.console_log(&line)?;
            Ok(Value::I32(0))
        }
        "auto.widget.console.lines.v1" => guard.console_lines().map(owned_str),
        "auto.widget.console.clear.v1" => {
            guard.console_clear()?;
            Ok(Value::I32(0))
        }
        "auto.widget.fs.tree.v1" => {
            let [r, d] = args else { return Err(HostError::Io("expected (root, depth)".into())); };
            let root = text_str(r, symbol)?;
            let depth = int_arg(d, symbol)?;
            guard.fs_tree(&root, depth).map(owned_str)
        }
        "auto.widget.fs.join.v1" => {
            let [a, b] = args else { return Err(HostError::Io("expected (a, b)".into())); };
            let pa = text_str(a, symbol)?;
            let pb = text_str(b, symbol)?;
            guard.fs_join(&pa, &pb).map(owned_str)
        }
        "auto.widget.file.exists.v1" => {
            let path = text_str(args.first().ok_or_else(|| HostError::Io("missing path".into()))?, symbol)?;
            guard.file_exists(&path).map(Value::Bool)
        }
        "auto.widget.file.read-text.v1" => {
            let path = text_str(args.first().ok_or_else(|| HostError::Io("missing path".into()))?, symbol)?;
            guard.file_read_text(&path).map(owned_str)
        }
        "auto.widget.file.write-text.v1" => {
            let [p, c] = args else { return Err(HostError::Io("expected (path, content)".into())); };
            let path = text_str(p, symbol)?;
            let content = text_str(c, symbol)?;
            guard.file_write_text(&path, &content)?;
            Ok(Value::I32(0))
        }
        "auto.widget.env.get.v1" => {
            let name = text_str(args.first().ok_or_else(|| HostError::Io("missing name".into()))?, symbol)?;
            guard.env_get(&name).map(owned_str)
        }
        "auto.widget.process.exit.v1" => {
            let code = int_arg(args.first().ok_or_else(|| HostError::Io("missing code".into()))?, symbol)?;
            guard.process_exit(code)?;
            Ok(Value::I32(0))
        }
        "auto.widget.storage.get.v1" => {
            let key = text_str(args.first().ok_or_else(|| HostError::Io("missing key".into()))?, symbol)?;
            guard.storage_get(&key).map(owned_str)
        }
        "auto.widget.storage.set.v1" => {
            let [k, v] = args else { return Err(HostError::Io("expected (key, value)".into())); };
            let key = text_str(k, symbol)?;
            let value = text_str(v, symbol)?;
            guard.storage_set(&key, &value)?;
            Ok(Value::I32(0))
        }
        "auto.widget.time.now-sec.v1" => {
            guard.time_now_sec().map(Value::I32)
        }
        "auto.widget.time.now-ms.v1" => {
            guard.time_now_ms().map(Value::I32)
        }
        "auto.widget.scroll.state.v1" => {
            let handle = text_str(args.first().ok_or_else(|| HostError::Io("missing handle".into()))?, symbol)?;
            guard.scroll_state(&handle).map(owned_str)
        }
        "auto.widget.frame.begin-ms.v1" => {
            guard.frame_begin_ms().map(Value::I64)
        }
        "auto.widget.frame.present-ms.v1" => {
            guard.frame_present_ms().map(Value::I64)
        }
        _ => Err(HostError::Io(format!("widget.host.unknown-symbol: {symbol}"))),
    }
}

fn fs_tree_skipped(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | "build" | "node_modules" | "gen" | "dist" | "__pycache__"
    ) || name.starts_with('.')
}

fn fs_tree_walk(dir: &Path, root: &Path, depth: usize, out: &mut String) {
    let mut entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
        Err(_) => return,
    };
    entries.sort_by_key(|e| {
        let is_dir = e.path().is_dir();
        (!is_dir, e.file_name().to_string_lossy().to_lowercase())
    });
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if fs_tree_skipped(&name) {
            continue;
        }
        let path = entry.path();
        let is_dir = path.is_dir();
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| name.clone());
        let id = serde_json::to_string(&rel).unwrap_or_else(|_| "\"\"".into());
        let label = serde_json::to_string(&name).unwrap_or_else(|_| "\"\"".into());
        if !out.is_empty() {
            out.push(',');
        }
        if is_dir && depth > 1 {
            let mut children = String::new();
            fs_tree_walk(&path, root, depth - 1, &mut children);
            out.push_str(&format!(
                "{{\"id\":{},\"label\":{},\"children\":[{}],\"kind\":\"dir\",\"icon\":\"folder\",\"is_leaf\":false,\"badge\":\"\"}}",
                id, label, children
            ));
        } else if is_dir {
            out.push_str(&format!(
                "{{\"id\":{},\"label\":{},\"children\":[],\"kind\":\"dir\",\"icon\":\"folder\",\"is_leaf\":false,\"badge\":\"\"}}",
                id, label
            ));
        } else {
            out.push_str(&format!(
                "{{\"id\":{},\"label\":{},\"children\":[],\"kind\":\"file\",\"icon\":\"file-text\",\"is_leaf\":true,\"badge\":\"\"}}",
                id, label
            ));
        }
    }
}

/// Produce the TreeView JSON tree string matching the VM `fs.tree` schema.
pub fn fs_tree_json(root: &Path, max_depth: i32) -> String {
    let depth = max_depth.clamp(1, 8) as usize;
    let mut buf = String::new();
    if root.is_dir() {
        fs_tree_walk(root, root, depth, &mut buf);
    }
    if buf.is_empty() {
        "[]".to_string()
    } else {
        format!("[{buf}]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubHost;
    impl WidgetHostProvider for StubHost {
        fn editor_text(&mut self, _key: &str) -> Result<String, HostError> { Ok(String::new()) }
        fn editor_set_text(&mut self, _key: &str, _text: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_cursor_line(&mut self, _key: &str) -> Result<i32, HostError> { Ok(0) }
        fn editor_cursor_col(&mut self, _key: &str) -> Result<i32, HostError> { Ok(0) }
        fn editor_selection_len(&mut self, _key: &str) -> Result<i32, HostError> { Ok(0) }
        fn editor_undo(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_redo(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_select_all(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_cut(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_copy(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_paste(&mut self, _key: &str) -> Result<bool, HostError> { Ok(false) }
        fn editor_fold_toggle(&mut self, _key: &str, _line_1based: i32) -> Result<bool, HostError> { Ok(false) }
        fn editor_fold_hidden_count(&mut self, _key: &str) -> Result<i32, HostError> { Ok(0) }
        fn console_log(&mut self, _line: &str) -> Result<(), HostError> { Ok(()) }
        fn console_lines(&mut self) -> Result<String, HostError> { Ok("[]".into()) }
        fn console_clear(&mut self) -> Result<(), HostError> { Ok(()) }
        fn fs_tree(&mut self, _root: &str, _max_depth: i32) -> Result<String, HostError> { Ok("[]".into()) }
        fn fs_join(&mut self, a: &str, b: &str) -> Result<String, HostError> { Ok(format!("{a}/{b}")) }
        fn file_exists(&mut self, _path: &str) -> Result<bool, HostError> { Ok(false) }
        fn file_read_text(&mut self, _path: &str) -> Result<String, HostError> { Ok(String::new()) }
        fn file_write_text(&mut self, _path: &str, _content: &str) -> Result<(), HostError> { Ok(()) }
        fn env_get(&mut self, _name: &str) -> Result<String, HostError> { Ok(String::new()) }
        fn process_exit(&mut self, _code: i32) -> Result<(), HostError> { Ok(()) }
        fn storage_get(&mut self, _key: &str) -> Result<String, HostError> { Ok(String::new()) }
        fn storage_set(&mut self, _key: &str, _value: &str) -> Result<(), HostError> { Ok(()) }
        fn time_now_sec(&mut self) -> Result<i32, HostError> { Ok(0) }
    }

    #[test]
    fn plan1605_default_widget_host_preview_methods_are_non_raising() {
        let mut h = StubHost;
        let cat: serde_json::Value =
            serde_json::from_str(&h.explorer_ape_preview_catalog().unwrap()).unwrap();
        assert_eq!(cat["ok"], false);
        assert_eq!(cat["status"], "unavailable");
        let ren: serde_json::Value =
            serde_json::from_str(&h.explorer_ape_preview_render("a.png", "panel", 640, 480, 1).unwrap()).unwrap();
        assert_eq!(ren["ok"], false);
        assert_eq!(ren["status"], "unavailable");
        assert!(!h.explorer_ape_preview_cancel(1).unwrap());

        assert!(lookup_spec("auto.widget.explorer.ape-preview-catalog.v1").is_some());
        assert!(lookup_spec("auto.widget.explorer.ape-preview-render.v1").is_some());
        assert!(lookup_spec("auto.widget.explorer.ape-preview-cancel.v1").is_some());
    }
}
