//! PLAN-1216 Wave 5i (`ace-core`):
//! Widget `int`/`i32` parameters rendered as `text .param {}` lower through
//! `ExprKind::TextDisplay` instead of `.clone()`, matching `model` `int` fields.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5i_widget_int_param_text_leaf_compiles_via_text_display() {
    let app_src = r#"widget App {
    use { package: official from "./components" }

    model {
        var count int = 7
    }

    view {
        col {
            Badge (rev: .count) {}
        }
    }
}
"#;
    let badge_src = r#"widget Badge (rev: int) {
    model {
        var dummy int = 0
    }

    view {
        row {
            text .rev {}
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
            id: "badge".into(),
            source: badge_src.into(),
            provider: None,
        },
    ];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("widget `int` param rendered via `text .rev {}` should compile via TextDisplay");
}

#[test]
fn p1216_w5i_widget_str_param_text_leaf_still_compiles() {
    let app_src = r#"widget App {
    use { package: official from "./components" }

    model {
        var title str = "hello"
        var count int = 3
    }

    view {
        col {
            Label (title: .title, rev: .count) {}
        }
    }
}
"#;
    let label_src = r#"widget Label (title: str, rev: int) {
    model {
        var dummy int = 0
    }

    view {
        row {
            text .title {}
            text .rev {}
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
            id: "label".into(),
            source: label_src.into(),
            provider: None,
        },
    ];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("widget `str` + `int` params rendered as text leaves should compile");
}
