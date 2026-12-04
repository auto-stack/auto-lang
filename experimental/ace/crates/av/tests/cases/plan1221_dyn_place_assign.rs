//! PLAN-1221: AV runtime verification for `A22` (`029-photo-gallery` `.photos[i].fav = !.photos[i].fav`).

use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::live_session::WidgetProgram;
use ace_av::age_package::ExecLimits;
use ace_av::component_event_sessions::ComponentEventSessionProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

/// A09 (`039-syslog`): single-file component with untyped `[]` list and `str` msg payload
/// uses `SourceProfile::Auto` rather than `Collections` (which rejects `str` params).
#[test]
fn p1221_singlefile_untyped_list_with_str_msg_compiles_and_dispatches() {
    let src = r#"widget App {
    msg { SetQ(str), Rebuild }
    model {
        var q str = ""
        var rows = []
    }
    view { col { text .q {} } }
    on {
        .SetQ(s) -> {
            .q = s
            .rows = []
        }
    }
}
"#;
    let program = ComponentEventSessionProgram::compile(src, "app.at", LegacyWidgetAlias::Accept)
        .unwrap_or_else(|e| panic!("untyped list + str msg compiles: {e}"));
    let mut session = program.open_session(&[]).expect("session opens");
    session
        .dispatch("SetQ", &[ComponentFieldValue::Str("err".into())])
        .expect("SetQ dispatches");
    assert_eq!(
        session.read_state("q").expect("read q"),
        Some(ComponentFieldValue::Str("err".into()))
    );
}

#[test]
fn p1221_dyn_place_assign_toggles_bool_without_dyn_type_mismatch() {
    let src = r#"widget App {
    msg { Seed, ToggleFav(str), BadToggle(str) }
    model {
        var photos List = []
        var status str = "init"
    }
    view { col { text .status {} } }
    on {
        .Seed -> {
            .photos = json.parse("[{\"id\":\"p1\",\"fav\":false},{\"id\":\"p2\",\"fav\":\"bad\"}]")
        }
        .ToggleFav(pid) -> {
            var i int = 0
            var flipped bool = false
            while i < .photos.len() {
                if .photos[i].id == pid {
                    .photos[i].fav = !.photos[i].fav
                    flipped = .photos[i].fav
                }
                i = i + 1
            }
            if flipped { .status = "fav" } else { .status = "unfav" }
        }
        .BadToggle(pid) -> {
            var i int = 0
            while i < .photos.len() {
                if .photos[i].id == pid {
                    var b bool = .photos[i].fav
                    if b { .status = "ok" }
                }
                i = i + 1
            }
        }
    }
}
"#;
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
    let session = program.open(1, &limits).expect("session opens");
    session.dispatch("Seed", &[], &limits).expect("seed succeeds");

    let read_status = || {
        session
            .scalar_states()
            .expect("states read")
            .into_iter()
            .find(|(k, _)| k == "status")
            .map(|(_, v)| v)
    };

    // false -> true
    session
        .dispatch("ToggleFav", &[ComponentFieldValue::Str("p1".into())], &limits)
        .expect("first ToggleFav succeeds");
    assert_eq!(read_status(), Some(ComponentFieldValue::Str("fav".into())));

    // true -> false
    session
        .dispatch("ToggleFav", &[ComponentFieldValue::Str("p1".into())], &limits)
        .expect("second ToggleFav succeeds");
    assert_eq!(read_status(), Some(ComponentFieldValue::Str("unfav".into())));

    // Negative: reading a string field into a bool slot still traps with DynTypeMismatch.
    let err = session
        .dispatch("BadToggle", &[ComponentFieldValue::Str("p2".into())], &limits)
        .expect_err("non-bool dyn value into bool slot must trap");
    assert!(
        format!("{err:?}").contains("DynTypeMismatch"),
        "expected DynTypeMismatch trap, got: {err:?}"
    );
}
