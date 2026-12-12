//! Shared external ACE consumer. Frame and copy use checked widget builtins.
//! Clipboard reads, dialog results and drops arrive as typed host events.
//! Every captured line must be emitted by AV, including the old value retained
//! across a clipboard update. Other host capabilities are explicitly denied.
use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::{
    live_session::{WidgetHostProvider, WidgetProgram},
    ExecLimits,
};
use ace_av_core::host::HostError;
use ace_core::source::{
    age_h0::LegacyWidgetAlias,
    age_package::compile_age_package_widget_runtime,
    packages::{PackageModuleInput, PACKAGES_CAPABILITY},
};
use auto_host_runtime::host_runtime::desktop::{DesktopSession, Operation, Output};
use std::sync::{Arc, Mutex};

struct Host {
    session: DesktopSession,
    lines: String,
}
impl Host {
    fn frame(&self, op: Operation) -> Result<i64, HostError> {
        match self.session.call(op, "").map_err(HostError::Io)? {
            Output::Number(n) => Ok(i64::from(n)),
            _ => Err(HostError::Io("invalid frame value".into())),
        }
    }
}

macro_rules! unsupported {
 ($($name:ident ($($arg:ident : $ty:ty),*) -> $result:ty;)*) => {
    $(fn $name(&mut self, $($arg:$ty),*) ->Result<$result,HostError>{
      Err(HostError::Io(concat!("unexpected ",stringify!($name)).into()))
    })*
 }
}
impl WidgetHostProvider for Host {
    unsupported! {
     editor_text(_key: &str)->String;
    editor_set_text(_key: &str, _text: &str)->bool;
    editor_cursor_line(_key: &str)->i32;
    editor_cursor_col(_key: &str)->i32;
    editor_selection_len(_key: &str)->i32;
    editor_undo(_key: &str)->bool;
    editor_redo(_key: &str)->bool;
    editor_select_all(_key: &str)->bool;
    editor_cut(_key: &str)->bool;
    editor_copy(_key: &str)->bool;
    editor_paste(_key: &str)->bool;
    editor_fold_toggle(_key: &str, _line_1based: i32)->bool;
    editor_fold_hidden_count(_key: &str)->i32;
    console_lines()->String;
    console_clear()->();
    fs_tree(_root: &str, _max_depth: i32)->String;
    fs_join(_a: &str, _b: &str)->String;
    file_exists(_path: &str)->bool;
    file_read_text(_path: &str)->String;
    file_write_text(_path: &str, _content: &str)->();
    env_get(_name: &str)->String;
    process_exit(_code: i32)->();
    storage_get(_key: &str)->String;
    storage_set(_key: &str, _value: &str)->();
    time_now_sec()->i32;
     }
    fn frame_begin_ms(&mut self) -> Result<i64, HostError> {
        self.frame(Operation::FrameBegin)
    }
    fn frame_present_ms(&mut self) -> Result<i64, HostError> {
        self.frame(Operation::FramePresent)
    }
    fn clipboard_set_text(&mut self, text: &str) -> Result<bool, HostError> {
        match self
            .session
            .call(Operation::ClipboardSetText, text)
            .map_err(HostError::Io)?
        {
            Output::Flag(ok) => Ok(ok),
            _ => Err(HostError::Io("invalid copy result".into())),
        }
    }
    fn console_log(&mut self, line: &str) -> Result<(), HostError> {
        self.lines.push_str(line);
        self.lines.push('\n');
        Ok(())
    }
}

pub fn run(client: &DesktopSession, events: &[(&str, Vec<Output>)]) -> Result<String, String> {
    let input = PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        provider: None,
        source: r#"widget App {
    model { var first str = "" }
    msg { Frame, Copy, Read(str), SaveFirst(str), Finish(str), Flag(bool) }
    on {
        .Frame -> {
            let begin = frame.begin_ms() as int
            let present = frame.present_ms() as int
            console_log(f"${begin}")
            console_log(f"${present}")
        }
        .Copy -> {
            let copied = clipboard_set_text("hello-β🎉")
            if copied { console_log("true") } else { console_log("false") }
        }
        .Read(value) -> { console_log(value) }
        .SaveFirst(value) -> {
            .first = value
            console_log(.first)
            let saved = clipboard_set_text("甲乙-1")
            if saved { console_log("true") } else { console_log("false") }
        }
        .Finish(value) -> {
            console_log(value)
            console_log(.first)
        }
        .Flag(result) -> { if result { console_log("true") } else { console_log("false") } }
    }
    view { text .first {} }
}"#
        .into(),
    };
    let compiled = compile_age_package_widget_runtime(
        &[input],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .map_err(|e| format!("{e:?}"))?;
    let program = WidgetProgram::prepare(&compiled, "app::main")?;
    let limits = ExecLimits::default();
    let host = Arc::new(Mutex::new(Host {
        session: client.clone(),
        lines: String::new(),
    }));
    let session = program.open_with_viewport_host(1, 0, &limits, host.clone())?;
    for (name, args) in events {
        let mut values = Vec::with_capacity(args.len());
        for v in args {
            values.push(match v {
                Output::Text(s) => ComponentFieldValue::Str(s.clone()),
                Output::Flag(b) => ComponentFieldValue::Bool(*b),
                Output::Number(i) => ComponentFieldValue::Int(*i),
            });
        }
        session.dispatch(name, &values, &limits)?;
        if *name == "SaveFirst" {
            let Output::Text(second) = client.call(Operation::ClipboardText, "")? else {
                return Err("invalid clipboard value".into());
            };
            session.dispatch("Finish", &[ComponentFieldValue::Str(second)], &limits)?;
        }
    }
    let lines = host.lock().unwrap().lines.clone();
    Ok(lines)
}
