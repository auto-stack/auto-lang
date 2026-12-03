//! PLAN-1215: AV runtime & MIR verification for `A12` (`str` payload on single-file Auto
//! profile), `A22` (`var source = .photos` state-list clone), and `A27` (`json.parse(Dyn)`).

use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::live_session::WidgetProgram;
use ace_av::age_package::ExecLimits;
use ace_av::component_event_sessions::ComponentEventSessionProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn run_widget_src(src: &str) -> ace_av::age_package::live_session::WidgetSession {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::app")
        .unwrap_or_else(|e| panic!("widget runtime prepares: {e}"));
    let limits = ExecLimits::default();
    program.open(1, &limits).expect("session opens")
}

/// A12 (`012-clock`): single-file component with list fields (`SourceProfile::Auto`)
/// dispatches `str` payload events (`SelectTab("stopwatch")`) without entry admission violation,
/// while rejecting mismatched payload kinds.
#[test]
fn p1215_singlefile_auto_profile_admits_str_event_and_rejects_mismatch() {
    let src = r#"widget App {
    msg { SelectTab(str) }
    model {
        var tab str = "clock"
        var cities []str = ["Beijing", "London"]
    }
    view { col { text .tab {} } }
    on {
        .SelectTab(t) -> { .tab = t }
    }
}
"#;
    let program = ComponentEventSessionProgram::compile(src, "app.at", LegacyWidgetAlias::Accept)
        .unwrap_or_else(|e| panic!("single-file Auto component compiles: {e}"));
    let mut session = program.open_session(&[]).expect("session opens");
    session
        .dispatch("SelectTab", &[ComponentFieldValue::Str("stopwatch".into())])
        .expect("str payload dispatches cleanly");
    assert_eq!(
        session.read_state("tab").expect("read tab"),
        Some(ComponentFieldValue::Str("stopwatch".into()))
    );

    let err = session
        .dispatch("SelectTab", &[ComponentFieldValue::Int(1)])
        .expect_err("int payload for str message must reject");
    assert!(
        err.contains("source.type-mismatch"),
        "unexpected mismatch error: {err}"
    );
}

/// A22 (`029-photo-gallery`): `var source = .photos` in a handler copies from the synthesized
/// mutable state slot so later `.photos.len()` passes `verify_mir`, while moving a plain local
/// list still fails `mir.use-after-move`.
#[test]
fn p1215_handler_local_bound_from_mutable_state_list_keeps_state_readable() {
    let ok = r#"type Photo { title str }

widget App {
    msg { Filter }
    model {
        var photos List<Photo> = [ Photo { title: "Sun" } ]
        var favs List<Photo> = []
        var use_fav bool = false
        var count int = 0
    }
    view { col { text .count {} } }
    on {
        .Filter -> {
            var source = .photos
            if .use_fav { source = .favs }
            .count = source.len() + .photos.len()
        }
    }
}
"#;
    let session = run_widget_src(ok);
    let limits = ExecLimits::default();
    session.dispatch("Filter", &[], &limits).expect("Filter dispatches");
    let states = session.scalar_states().expect("states read");
    let count = states
        .iter()
        .find(|(k, _)| k == "count")
        .map(|(_, v)| v.clone());
    assert_eq!(count, Some(ComponentFieldValue::Int(2)));

    let local_move = r#"widget App {
    msg { Bad }
    model { var count int = 0 }
    view { col { text .count {} } }
    on {
        .Bad -> {
            var a = ["x"]
            var b = a
            .count = a.len() + b.len()
        }
    }
}
"#;
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: local_move.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect("HIR compiles");
    let err = WidgetProgram::prepare(&compiled, "app::app")
        .err()
        .expect("local list move followed by read must still fail MIR verification");
    assert!(
        err.contains("mir.use-after-move"),
        "expected mir.use-after-move, got: {err}"
    );
}

/// A27 (`024-charts`): `json.parse(obj.frag)` coerces a `Dyn` value holding JSON text at runtime,
/// traps if the `Dyn` holds a non-string, and statically rejects non-Dyn non-str arguments.
#[test]
fn p1215_json_parse_accepts_dyn_text_and_rejects_bad_types() {
    let ok = r#"widget App {
    msg { Load(str) }
    model {
        var val str = ""
    }
    view { col { text .val {} } }
    on {
        .Load(raw) -> {
            let obj = json.parse(raw)
            let parsed = json.parse(obj.frag)
            .val = parsed.k
        }
    }
}
"#;
    let session = run_widget_src(ok);
    let limits = ExecLimits::default();
    session
        .dispatch(
            "Load",
            &[ComponentFieldValue::Str(r#"{"frag":"{\"k\":\"ok\"}"}"#.into())],
            &limits,
        )
        .expect("json.parse(Dyn) holding string succeeds");
    let states = session.scalar_states().expect("states read");
    let val = states
        .iter()
        .find(|(k, _)| k == "val")
        .map(|(_, v)| v.clone());
    assert_eq!(val, Some(ComponentFieldValue::Str("ok".into())));

    let trap_err = session
        .dispatch(
            "Load",
            &[ComponentFieldValue::Str(r#"{"frag":42}"#.into())],
            &limits,
        )
        .expect_err("json.parse(Dyn) holding integer must trap at runtime");
    assert!(
        trap_err.contains("did not succeed") || trap_err.contains("Error"),
        "unexpected trap error: {trap_err}"
    );

    let static_bad = ok.replace("json.parse(obj.frag)", "json.parse(123)");
    let err = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: static_bad,
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .err()
    .expect("json.parse(123) must reject statically");
    assert!(
        err.iter().any(|d| d.code == "source.json-argument"),
        "expected source.json-argument, got: {err:?}"
    );
}
