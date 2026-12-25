//! PLAN-120（U06 041）永久回归：受检控件内建（`widget.editor/1`）的执行面。
//!
//! oracle：① 组件的 `on` handler 里 `code_editor_set_text` → `code_editor_text`
//! 读到同一条宿主状态（provider 是唯一状态源，不是编译期常量）；② 未注入
//! provider 时执行 fail-closed（具名拒绝，不静默成功）；③ 撤销走宿主实现。
use std::sync::{Arc, Mutex};

use ace_av::component_event_sessions::{ComponentEventSessionProgram, WidgetHostProvider};
use ace_av_core::host::HostError;
use ace_core::source::age_h0::LegacyWidgetAlias;

const SRC: &str = "widget Editor {
    model {
        text str = \"\"
        folds int = 0
    }
    msg { Load, ReadBack, Undo }
    view {
        col {
            button (text: \"Go\") { onclick: .Load }
        }
    }
    on {
        .Load -> {
            var wrote bool = code_editor_set_text(\"t1\", \"hello\")
            .text = code_editor_text(\"t1\")
        }
        .ReadBack -> {
            .text = code_editor_text(\"t1\")
            var selected bool = code_editor_select_all(\"t1\")
            var toggled bool = code_editor_fold_toggle(\"t1\", 2)
            .folds = code_editor_fold_hidden_count(\"t1\")
        }
        .Undo -> {
            var undone bool = code_editor_undo(\"t1\")
            .text = code_editor_text(\"t1\")
        }
    }
}
";

#[derive(Default)]
struct EditorState {
    text: String,
    history: Vec<String>,
    selected: usize,
    folds: i32,
    /// 只认 `t1`：其余键的读写都具名失败（041 的"失败保旧"靠这个区别）。
    strict: bool,
}

#[derive(Clone, Default)]
struct FakeWidgetHost {
    state: Arc<Mutex<EditorState>>,
    calls: Arc<Mutex<Vec<String>>>,
    m5_unsupported: bool,
}

impl FakeWidgetHost {
    fn text(&self) -> String {
        self.state.lock().unwrap().text.clone()
    }
}

impl WidgetHostProvider for FakeWidgetHost {
    fn editor_text(&mut self, key: &str) -> Result<String, HostError> {
        if self.state.lock().unwrap().strict && key != "t1" {
            return Err(HostError::Io(format!(
                "code_editor_text: no editor registered for key {key:?}"
            )));
        }
        Ok(self.text())
    }
    fn editor_set_text(&mut self, key: &str, text: &str) -> Result<bool, HostError> {
        let mut state = self.state.lock().unwrap();
        if state.strict && key != "t1" {
            return Err(HostError::Io(format!(
                "code_editor_set_text: no editor registered for key {key:?}"
            )));
        }
        let previous = state.text.clone();
        state.history.push(previous);
        state.text = text.to_string();
        Ok(true)
    }
    fn editor_cursor_line(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(1)
    }
    fn editor_cursor_col(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(1)
    }
    fn editor_selection_len(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(self.state.lock().unwrap().selected as i32)
    }
    fn editor_undo(&mut self, _key: &str) -> Result<bool, HostError> {
        let mut state = self.state.lock().unwrap();
        match state.history.pop() {
            Some(previous) => {
                state.text = previous;
                Ok(true)
            }
            None => Ok(false),
        }
    }
    fn editor_redo(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_select_all(&mut self, _key: &str) -> Result<bool, HostError> {
        let mut state = self.state.lock().unwrap();
        state.selected = state.text.len();
        Ok(true)
    }
    fn editor_cut(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_copy(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_paste(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_fold_toggle(&mut self, _key: &str, _line_1based: i32) -> Result<bool, HostError> {
        let mut state = self.state.lock().unwrap();
        state.folds += 3;
        Ok(true)
    }
    fn editor_fold_hidden_count(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(self.state.lock().unwrap().folds)
    }
    fn editor_document_open(&mut self, key: &str, meta: &str) -> Result<bool, HostError> {
        if self.m5_unsupported {
            return Err(HostError::Io("auto.widget.editor.document-open.v1: unsupported by this host provider".into()));
        }
        self.calls.lock().unwrap().push(format!("open:{key}:{meta}"));
        Ok(key == "doc")
    }
    fn editor_document_close(&mut self, key: &str) -> Result<bool, HostError> {
        if self.m5_unsupported {
            return Err(HostError::Io("auto.widget.editor.document-close.v1: unsupported by this host provider".into()));
        }
        self.calls.lock().unwrap().push(format!("close:{key}"));
        Ok(key == "doc")
    }
    fn editor_document_load(&mut self, key: &str, req: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("load:{key}:{req}"));
        Ok(r#"{"status":"ok","bytes":3}"#.into())
    }
    fn editor_document_save(&mut self, key: &str, req: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("save:{key}:{req}"));
        Ok(r#"{"status":"ok"}"#.into())
    }
    fn editor_document_state(&mut self, key: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("state:{key}"));
        Ok(r#"{"state":"ready"}"#.into())
    }
    fn editor_disk_stamp(&mut self, path: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("stamp:{path}"));
        Ok(r#"{"exists":false}"#.into())
    }
    fn editor_apply_edits(&mut self, key: &str, req: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("apply:{key}:{req}"));
        Ok(r#"{"status":"ok"}"#.into())
    }
    fn editor_draft(&mut self, key: &str, req: &str) -> Result<String, HostError> {
        self.calls.lock().unwrap().push(format!("draft:{key}:{req}"));
        Ok(r#"{"status":"ok"}"#.into())
    }
    fn editor_search(&mut self, key: &str, req: &str) -> Result<String, HostError> {
        if self.m5_unsupported {
            return Err(HostError::Io("auto.widget.editor.search.v1: unsupported by this host provider".into()));
        }
        self.calls.lock().unwrap().push(format!("search:{key}:{req}"));
        Ok(r#"{"status":"ok","count":2,"index":1}"#.into())
    }
    fn console_log(&mut self, _line: &str) -> Result<(), HostError> {
        Ok(())
    }
    fn console_lines(&mut self) -> Result<String, HostError> {
        Ok(String::new())
    }
    fn console_clear(&mut self) -> Result<(), HostError> {
        Ok(())
    }
    fn fs_tree(&mut self, _root: &str, _max_depth: i32) -> Result<String, HostError> {
        Ok("[]".into())
    }
    fn fs_join(&mut self, a: &str, b: &str) -> Result<String, HostError> {
        Ok(format!("{a}/{b}"))
    }
    fn file_exists(&mut self, _path: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn file_read_text(&mut self, _path: &str) -> Result<String, HostError> {
        Ok(String::new())
    }
    fn file_write_text(&mut self, _path: &str, _content: &str) -> Result<(), HostError> {
        Ok(())
    }
    fn env_get(&mut self, _name: &str) -> Result<String, HostError> {
        Ok(String::new())
    }
    fn process_exit(&mut self, _code: i32) -> Result<(), HostError> {
        Ok(())
    }

    fn storage_get(&mut self, _key: &str) -> Result<String, HostError> {
        Ok(String::new())
    }

    fn storage_set(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
        Ok(())
    }

    fn time_now_sec(&mut self) -> Result<i32, HostError> {
        Ok(0)
    }
}

fn open() -> ace_av::component_event_sessions::ComponentEventSession {
    let program = ComponentEventSessionProgram::compile(SRC, "plan120.widget.host", LegacyWidgetAlias::Accept)
        .unwrap_or_else(|e| panic!("the checked widget host builtins must compile: {e}"));
    program.open_session(&[]).unwrap_or_else(|e| panic!("open_session: {e}"))
}

fn state(session: &ace_av::component_event_sessions::ComponentEventSession, field: &str) -> String {
    session
        .last_committed_states()
        .iter()
        .find(|(name, _)| name == field)
        .map(|(_, value)| match value {
            ace_av::age_component::ComponentFieldValue::Str(text) => text.clone(),
            ace_av::age_component::ComponentFieldValue::Int(number) => number.to_string(),
            other => format!("{other:?}"),
        })
        .unwrap_or_default()
}

#[test]
fn p120_editor_builtins_execute_against_the_attached_host() {
    let mut session = open();
    let host = FakeWidgetHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Load", &[]).expect("Load dispatches");
    assert_eq!(state(&session, "text"), "hello", "the handler read back the text it wrote");
    assert_eq!(host.text(), "hello", "the host holds the same text the handler saw");
}

#[test]
fn p120_editor_reads_and_context_actions_hit_the_attached_state() {
    let mut session = open();
    let host = FakeWidgetHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Load", &[]).expect("Load dispatches");
    session.dispatch("ReadBack", &[]).expect("ReadBack dispatches");
    assert_eq!(state(&session, "folds"), "3", "fold state comes from the host");
    let selected = host.state.lock().unwrap().selected;
    assert_eq!(selected, "hello".len(), "select_all selected the host text");
}

#[test]
fn p120_undo_is_dispatched_to_the_host_and_restores_its_text() {
    let mut session = open();
    let host = FakeWidgetHost::default();
    host.state.lock().unwrap().text = "before".into();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Load", &[]).expect("Load dispatches");
    assert_eq!(host.text(), "hello");
    session.dispatch("Undo", &[]).expect("Undo dispatches");
    assert_eq!(host.text(), "before", "undo went through the host implementation");
    assert_eq!(state(&session, "text"), "before");
}

#[test]
fn p120_widget_host_builtins_fail_closed_without_a_provider() {
    let mut session = open();
    let error = session
        .dispatch("Load", &[])
        .expect_err("no provider must fail closed");
    assert!(
        error.contains("no host provider attached"),
        "the rejection must name the missing channel, got: {error}"
    );
}
/// 具名拒绝的反面：宿主只认识 `t1`，`missing` 的读写都必须**具名**失败，不能
/// 静默返回空串或 false（041 的 `.WriteActive` 正是靠这个区别来"失败保旧"）。
const UNKNOWN_KEY_SRC: &str = "widget Editor2 {
    model { text str = \"\" }
    msg { Read, Write }
    view {
        col {
            button (text: \"Go\") { onclick: .Read }
        }
    }
    on {
        .Read -> {
            .text = code_editor_text(\"missing\")
        }
        .Write -> {
            var wrote bool = code_editor_set_text(\"missing\", \"x\")
            .text = \"done\"
        }
    }
}
";



#[test]
fn p120_unknown_editor_key_is_a_named_host_failure() {
    let program = ComponentEventSessionProgram::compile(
        UNKNOWN_KEY_SRC,
        "plan120.widget.host.unknown",
        LegacyWidgetAlias::Accept,
    )
    .expect("the fixture compiles");
    let mut session = program.open_session(&[]).expect("open_session");
    let host = FakeWidgetHost::default();
    host.state.lock().unwrap().strict = true;
    session.set_widget_host_provider(Arc::new(Mutex::new(host)));
    for message in ["Read", "Write"] {
        let error = session
            .dispatch(message, &[])
            .expect_err("an unknown editor key must fail");
        assert!(
            error.contains("no editor registered for key") && error.contains("missing"),
            "{message} must name the missing editor, got: {error}"
        );
    }
}
const M5_SRC: &str = r#"widget Docs {
    model {
        out str = ""
        opened int = 0
        closed int = 0
    }
    msg { Run }
    view { text "Docs" {} }
    on {
        .Run -> {
            var ok bool = code_editor_document_open("doc", "meta")
            if ok { .opened = 1 }
            .out = code_editor_document_load("doc", "loadreq")
            .out = code_editor_document_save("doc", "savereq")
            .out = code_editor_document_state("doc")
            .out = code_editor_disk_stamp("doc.at")
            .out = code_editor_apply_edits("doc", "editreq")
            .out = code_editor_draft("doc", "draftreq")
            var closed bool = code_editor_document_close("doc")
            if closed { .closed = 1 }
        }
    }
}
"#;

#[test]
fn p034_checked_document_ops_dispatch_to_the_provider() {
    let program = ComponentEventSessionProgram::compile(
        M5_SRC,
        "plan034.widget.host.docs",
        LegacyWidgetAlias::Accept,
    )
    .expect("M5 fixture compiles");
    let mut session = program.open_session(&[]).expect("open_session");
    let host = FakeWidgetHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Run", &[]).expect("Run dispatches");
    assert_eq!(state(&session, "opened"), "1");
    assert_eq!(state(&session, "closed"), "1");
    assert_eq!(state(&session, "out"), r#"{"status":"ok"}"#);
    let calls = host.calls.lock().unwrap().clone();
    for expected in [
        "open:doc:meta",
        "load:doc:loadreq",
        "save:doc:savereq",
        "state:doc",
        "stamp:doc.at",
        "apply:doc:editreq",
        "draft:doc:draftreq",
        "close:doc",
    ] {
        assert!(calls.iter().any(|c| c == expected),
            "missing provider call {expected}: {calls:?}");
    }
}

#[test]
fn p034_checked_document_unsupported_provider_is_named_failure() {
    let program = ComponentEventSessionProgram::compile(
        M5_SRC,
        "plan034.widget.host.unimpl",
        LegacyWidgetAlias::Accept,
    )
    .expect("M5 fixture compiles");
    let mut session = program.open_session(&[]).expect("open_session");
    let mut host = FakeWidgetHost::default();
    host.m5_unsupported = true;
    session.set_widget_host_provider(Arc::new(Mutex::new(host)));
    let error = session.dispatch("Run", &[]).expect_err("unimplemented checked op must fail");
    assert!(error.contains("unsupported by this host provider"), "got: {error}");
}

const M6_SEARCH_SRC: &str = r#"widget SearchDocs {
    model {
        out str = ""
    }
    msg { Run }
    view { text "M6" {} }
    on {
        .Run -> {
            .out = code_editor_search("doc", "{\"action\":\"query\"}")
        }
    }
}
"#;

#[test]
fn p035_checked_search_dispatches_and_fails_closed() {
    let program = ComponentEventSessionProgram::compile(
        M6_SEARCH_SRC,
        "plan035.widget.host.search",
        LegacyWidgetAlias::Accept,
    )
    .expect("M6 search fixture compiles");
    let mut session = program.open_session(&[]).expect("open_session");

    // Without provider: fail-closed
    let err = session.dispatch("Run", &[]).expect_err("no provider must fail closed");
    assert!(err.contains("no host provider attached"), "got: {err}");

    // With provider: dispatches cleanly
    let host = FakeWidgetHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Run", &[]).expect("Run dispatches");
    assert_eq!(state(&session, "out"), r#"{"status":"ok","count":2,"index":1}"#);
    assert!(host.calls.lock().unwrap().iter().any(|c| c == r#"search:doc:{"action":"query"}"#));

    // Unsupported provider: named failure
    let mut unimpl = FakeWidgetHost::default();
    unimpl.m5_unsupported = true;
    session.set_widget_host_provider(Arc::new(Mutex::new(unimpl)));
    let err2 = session.dispatch("Run", &[]).expect_err("unsupported search must fail");
    assert!(err2.contains("unsupported by this host provider"), "got: {err2}");
}
