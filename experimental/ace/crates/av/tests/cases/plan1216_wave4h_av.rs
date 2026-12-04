//! PLAN-1216 Wave 4h (`ace-av`): verify `Dyn` JSON object list materializes
//! into `List<Record>` and `Time.now_ms()` dispatches to the widget host.

use std::sync::{Arc, Mutex};

use ace_av::age_package::observe_age_package;
use ace_av::component_event_sessions::{ComponentEventSessionProgram, WidgetHostProvider};
use ace_av_core::host::HostError;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[derive(Clone, Default)]
struct TestClockHost {
    now_ms_calls: Arc<Mutex<usize>>,
}

impl WidgetHostProvider for TestClockHost {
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
    fn console_lines(&mut self) -> Result<String, HostError> { Ok(String::new()) }
    fn console_clear(&mut self) -> Result<(), HostError> { Ok(()) }
    fn fs_tree(&mut self, _root: &str, _max_depth: i32) -> Result<String, HostError> { Ok(String::new()) }
    fn fs_join(&mut self, a: &str, b: &str) -> Result<String, HostError> { Ok(format!("{a}/{b}")) }
    fn file_exists(&mut self, _path: &str) -> Result<bool, HostError> { Ok(false) }
    fn file_read_text(&mut self, _path: &str) -> Result<String, HostError> { Ok(String::new()) }
    fn file_write_text(&mut self, _path: &str, _content: &str) -> Result<(), HostError> { Ok(()) }
    fn env_get(&mut self, _name: &str) -> Result<String, HostError> { Ok(String::new()) }
    fn process_exit(&mut self, _code: i32) -> Result<(), HostError> { Ok(()) }
    fn storage_get(&mut self, _key: &str) -> Result<String, HostError> { Ok(String::new()) }
    fn storage_set(&mut self, _key: &str, _value: &str) -> Result<(), HostError> { Ok(()) }
    fn time_now_sec(&mut self) -> Result<i32, HostError> { Ok(123) }
    fn time_now_ms(&mut self) -> Result<i32, HostError> {
        *self.now_ms_calls.lock().unwrap() += 1;
        Ok(456789)
    }
}

#[test]
fn plan1216_w4h_dyn_object_list_materializes_to_record_list() {
    let app_src = r#"type Book {
    id int
    title str
}

widget App {
    msg { Run }
    model {
        var books List<Book> = []
        var first_id int = 0
        var first_title str = ""
    }
    view {
        col {
            text .first_id {}
            text .first_title {}
        }
    }
    on {
        .Run -> {
            .books = json.parse("[{\"id\":7,\"title\":\"Dune\"}]")
            if .books.len() > 0 {
                .first_id = .books[0].id
                .first_title = .books[0].title
            }
        }
    }
}
"#;
    let units = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: app_src.into(),
        provider: None,
    }];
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
    .expect("compile dyn object->record test");
    let obs = observe_age_package(&pkg, 1).expect("run dyn object->record");
    assert_eq!(obs.components[0].instance_texts[0][0], "7");
    assert_eq!(obs.components[0].instance_texts[0][1], "Dune");
}

#[test]
fn plan1216_w4h_time_now_ms_dispatches_to_widget_host() {
    let src = r#"widget App {
    model { var now int = 0 }
    msg { Tick }
    view { col { text .now {} } }
    on { .Tick -> { .now = Time.now_ms() } }
}
"#;
    let program =
        ComponentEventSessionProgram::compile(src, "plan1216.w4h.time_now_ms", LegacyWidgetAlias::Accept)
            .expect("compile time_now_ms widget");
    let mut session = program.open_session(&[]).expect("open session");
    let host = TestClockHost::default();
    session.set_widget_host_provider(Arc::new(Mutex::new(host.clone())));
    session.dispatch("Tick", &[]).expect("dispatch Tick");
    assert_eq!(*host.now_ms_calls.lock().unwrap(), 1);
    assert_eq!(
        session.read_state("now").expect("read now"),
        Some(ace_av::component_event_sessions::ComponentFieldValue::Int(456789))
    );
}
