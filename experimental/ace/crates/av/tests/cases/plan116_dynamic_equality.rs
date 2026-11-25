use ace_av::age_package::{live_session::WidgetProgram, ExecLimits, WidgetViewItem};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::sync::Arc;

fn prepare(source: &str) -> Arc<WidgetProgram> {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: source.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .unwrap();
    WidgetProgram::prepare(&compiled, "app::main").unwrap()
}

#[test]
fn compares_dynamic_strings_in_handlers_and_views_and_preserves_integer_equality() {
    let source = r#"
widget Groups {
    msg { Load, Mixed }
    model {
        var groups []str = []
        var rows = []
        var count int = 0
    }
    on {
        .Load -> {
            let data = json.parse("{\"rows\":[{\"same\":\"图😀\",\"different\":\"😀图\",\"a\":7,\"b\":8}]}")
            .rows = data.rows ?? []
            .groups = []
            for item in .rows {
                .groups.push(item.same)
                for g in .groups {
                    if g == item.same && g != item.different && item.a == item.a && item.a != item.b {
                        .count = .count + 1
                    }
                }
            }
        }
        .Mixed -> {
            let item = json.parse("{\"text\":\"7\",\"number\":7}")
            if item.text != item.number { .count = 99 }
        }
    }
    view {
        text f"${.count}" {}
        for g in .groups {
            for row in .rows {
                if row.same == g { text "match" {} }
                if row.same != g { text "unexpected difference" {} }
                if row.different == g { text "unexpected match" {} }
            }
        }
    }
}
"#;
    let program = prepare(source);
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Load", &[], &limits).unwrap();
    let expected = [
        WidgetViewItem::Text("1".into()),
        WidgetViewItem::Text("match".into()),
    ];
    assert_eq!(session.view(&limits).unwrap(), expected);
    let error = session.dispatch("Mixed", &[], &limits).unwrap_err();
    assert!(error.contains("DynTypeMismatch"), "{error}");
    assert_eq!(session.view(&limits).unwrap(), expected);
}

#[test]
fn dynamic_equality_evaluates_operands_once_in_source_order() {
    use ace_av::component_event_sessions::{HttpFailure, HttpProvider};
    use std::sync::{atomic::AtomicBool, Mutex};
    use std::time::Duration;

    #[derive(Default)]
    struct Provider(Vec<String>);

    impl HttpProvider for Provider {
        fn http_start(&mut self, _: &str, url: &str, _: Option<&str>) -> u64 {
            self.0.push(url.to_owned());
            self.0.len() as u64
        }

        fn http_poll(&mut self, _: u64) -> Option<Result<String, HttpFailure>> {
            Some(Ok(r#"{"label":"same"}"#.into()))
        }
    }

    let source = r#"
widget Compare {
    msg { Load, LoadConditional }
    model { var status Str = "waiting" }
    on {
        .Load -> {
            try {
                if Http.get_json("/left").label == Http.get_json("/right").label {
                    .status = "match"
                }
            } catch {
                .status = "failed"
            }
        }
        .LoadConditional -> {
            try {
                if Http.get_json("/left").label == (if true {
                    Http.get_json("/right").label
                } else {
                    Http.get_json("/unselected").label
                }) {
                    .status = "conditional match"
                }
            } catch {
                .status = "failed"
            }
        }
    }
    view { text .status {} }
}
"#;
    let program = prepare(source);
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let provider = Arc::new(Mutex::new(Provider::default()));
    for (message, expected) in [("Load", "match"), ("LoadConditional", "conditional match")] {
        provider.lock().unwrap().0.clear();
        session
            .with_http_worker(
                provider.clone(),
                Arc::new(AtomicBool::new(false)),
                Duration::from_secs(1),
                || session.dispatch(message, &[], &limits),
            )
            .unwrap();
        assert_eq!(provider.lock().unwrap().0, ["/left", "/right"], "{message}");
        assert_eq!(
            session.view(&limits).unwrap(),
            [WidgetViewItem::Text(expected.into())]
        );
    }
}
