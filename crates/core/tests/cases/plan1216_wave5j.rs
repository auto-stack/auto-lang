//! PLAN-1216 Wave 5j (`ace-core`):
//! Stateless child widgets whose `on {}` handlers are empty no-ops (no
//! statements, no channel calls, not foreign/unprojected) do not require a
//! `model {}` block in `widget_runtime`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5j_stateless_widget_with_noop_handlers_compiles() {
    let app_src = r#"widget App {
    use { package: official from "./components" }

    model {
        var title str = "hello"
    }

    view {
        col {
            NotesCard (label: .title) {}
        }
    }
}
"#;
    let card_src = r#"widget NotesCard (label: str) {
    msg {
        DraftEdit(str),
        Close
    }

    view {
        col {
            text .label {}
        }
    }

    on {
        .DraftEdit(v) -> {}
        .Close -> {}
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "official".into(),
            version: "1.0.0".into(),
            id: "notes_card".into(),
            source: card_src.into(),
            provider: None,
        },
    ];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("stateless child widget with empty no-op handlers should compile without model");
}

#[test]
fn p1216_w5j_stateless_widget_with_nonempty_handler_still_requires_model() {
    let app_src = r#"widget App {
    use { package: official from "./components" }

    model {
        var title str = "hello"
    }

    view {
        col {
            BadCard (label: .title) {}
        }
    }
}
"#;
    let card_src = r#"widget BadCard (label: str) {
    msg {
        Click
    }

    view {
        col {
            text .label {}
        }
    }

    on {
        .Click -> {
            let x = 1
        }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "official".into(),
            version: "1.0.0".into(),
            id: "bad_card".into(),
            source: card_src.into(),
            provider: None,
        },
    ];
    let diags = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("stateless child widget with non-empty handler must still require a model");
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.age.widget-runtime-handler"),
        "expected source.age.widget-runtime-handler, got {diags:?}"
    );
}
