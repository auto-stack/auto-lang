//! Per-application desktop host bindings. A session takes a snapshot of the
//! installed providers. Replacing a provider only changes the data source,
//! whereas replacing a call invalidates the session's binding revision.
use super::host_capabilities::*;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u16)]
pub enum Operation {
    ClipboardText = 2925,
    ClipboardSetText = 2926,
    DialogOpen = 2927,
    DialogSave = 2928,
    DndStart = 2938,
    FrameBegin = 9918,
    FramePresent = 9919,
}

impl Operation {
    pub fn resolve(name: &str) -> Option<Self> {
        Some(match name {
            "auto.frame.begin_ms" => Self::FrameBegin,
            "auto.frame.present_ms" => Self::FramePresent,
            "auto.clipboard.text" => Self::ClipboardText,
            "auto.clipboard.set_text" => Self::ClipboardSetText,
            "auto.dialog.open" => Self::DialogOpen,
            "auto.dialog.save" => Self::DialogSave,
            "auto.dnd.start" => Self::DndStart,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    Number(i32),
    Text(String),
    Flag(bool),
}

impl std::fmt::Display for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(v) => v.fmt(f),
            Self::Text(v) => v.fmt(f),
            Self::Flag(v) => v.fmt(f),
        }
    }
}

pub type Handler = fn(&DesktopSession, &str) -> Result<Output, String>;

#[derive(Clone, Default)]
pub struct DesktopSession {
    pub frame: Option<Arc<dyn FrameProvider>>,
    pub clipboard: Option<Arc<dyn ClipboardTextProvider>>,
    pub dialog: Option<Arc<dyn DialogHostProvider>>,
    pub dnd: Option<Arc<dyn DndHostProvider>>,
    overrides: BTreeMap<Operation, Handler>,
    revision: u64,
}

impl DesktopSession {
    /// Capture outside any provider callback. Calls never hold a registry lock.
    pub fn capture() -> Self {
        Self {
            frame: process_default_frame_provider(),
            clipboard: process_default_clipboard_text_provider(),
            dialog: process_default_dialog_host_provider(),
            dnd: process_default_dnd_host_provider(),
            ..Self::default()
        }
    }

    pub fn binding_revision(&self) -> u64 {
        self.revision
    }

    pub fn register(&mut self, op: Operation, handler: Handler) {
        self.overrides.insert(op, handler);
        self.revision += 1;
    }

    /// Import explicit handlers only. Providers stay local to each client.
    pub fn merge(&mut self, other: &Self) {
        for (&op, &handler) in &other.overrides {
            self.register(op, handler);
        }
    }

    pub fn call(&self, op: Operation, arg: &str) -> Result<Output, String> {
        use Operation::*;
        let value = if let Some(handler) = self.overrides.get(&op) {
            handler(self, arg)?
        } else {
            match op {
                FrameBegin | FramePresent => {
                    let ms = self.frame.as_ref().map_or(0, |frame| {
                        if op == FrameBegin {
                            frame.begin_ms()
                        } else {
                            frame.present_ms()
                        }
                    });
                    Output::Number(crate::native_std::frame::narrow_i32(ms))
                }
                ClipboardText => Output::Text(
                    self.clipboard
                        .as_ref()
                        .ok_or("clipboard_text: the `ui-clipboard` feature is disabled")?
                        .text()
                        .unwrap_or_default(),
                ),
                ClipboardSetText => Output::Flag(
                    self.clipboard
                        .as_ref()
                        .ok_or("clipboard_set_text: the `ui-clipboard` feature is disabled")?
                        .set_text(arg),
                ),
                DialogOpen => Output::Text(
                    self.dialog
                        .as_ref()
                        .ok_or("dialog_open: the `ui-dialog` feature is disabled")?
                        .open(arg),
                ),
                DialogSave => Output::Text(
                    self.dialog
                        .as_ref()
                        .ok_or("dialog_save: the `ui-dialog` feature is disabled")?
                        .save(arg),
                ),
                DndStart => {
                    Output::Flag(self.dnd.as_ref().is_some_and(|p| p.start(arg.to_owned())))
                }
            }
        };
        match (op, &value) {
            (FrameBegin | FramePresent, Output::Number(_))
            | (ClipboardSetText | DndStart, Output::Flag(_))
            | (ClipboardText | DialogOpen | DialogSave, Output::Text(_)) => Ok(value),
            _ => Err(format!("invalid desktop provider result for {op:?}")),
        }
    }
}
