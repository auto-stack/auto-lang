//! PLAN-1216 Wave 4c (`ace-av`): verify `json.stringify(s, nil, 0)` and
//! `clipboard_set_text` host dispatch in AV execution.

use std::sync::{Arc, Mutex};

use ace_av::age_package::observe_age_package;
use ace_av::component_event_sessions::{ComponentEventSessionProgram, WidgetHostProvider};
use ace_av_core::host::HostError;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[derive(Clone, Default)]
struct MockClipboardHost {
    copied: Arc<Mutex<Vec<String>>>,
}

impl WidgetHostProvider for MockClipboardHost {
    fn editor_text(&mut self, _key: &str) -> Result<String, HostError> {
        Ok(String::new())
    }
    fn editor_set_text(&mut self, _key: &str, _text: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_cursor_line(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(0)
    }
    fn editor_cursor_col(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(0)
    }
    fn editor_selection_len(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(0)
    }
    fn editor_undo(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_redo(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn editor_select_all(&mut self, _key: &str) -> Result<bool, HostError> {
        Ok(false)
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
        Ok(false)
    }
    fn editor_fold_hidden_count(&mut self, _key: &str) -> Result<i32, HostError> {
        Ok(0)
    }
    fn clipboard_set_text(&mut self, text: &str) -> Result<bool, HostError> {
        self.copied.lock().unwrap().push(text.to_string());
        Ok(true)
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
        Ok(String::new())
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

#[test]
fn plan1216_w4c_json_stringify_three_args_executes_in_av() {
    let lib_src = r#"pub fn encode_three(s Str) Str {
    return json.stringify(s, nil, 0)
}
"#;
    let app_src = r#"use libview: encode_three

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on { .Run -> { .out = encode_three("hello") } }
}
"#;
    let units = [
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "libview".into(),
            source: lib_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app_src.into(),
            provider: None,
        },
    ];
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::Send {
            instance: 0,
            msg: "Run".into(),
        }],
    };
    let pkg = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("compile wave4c av");
    let obs = observe_age_package(&pkg, 1).expect("run av");
    assert_eq!(obs.components[0].instance_texts[0][0], "\"hello\"");
}

#[test]
fn plan1216_w4c_clipboard_set_text_dispatches_to_host_in_av() {
    let src = r#"widget App {
    model { var ok bool = false }
    msg { Copy }
    view { col { text "hi" {} } }
    on { .Copy -> { .ok = clipboard_set_text("hello") } }
}
"#;
    let program =
        ComponentEventSessionProgram::compile(src, "plan1216.w4c.clipboard", LegacyWidgetAlias::Accept)
            .expect("compile clipboard widget");
    let mut session = program.open_session(&[]).expect("open session");
    let host = MockClipboardHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Copy", &[]).expect("dispatch Copy");
    assert_eq!(*host.copied.lock().unwrap(), vec!["hello".to_string()]);
}
