//! PLAN-1216 Wave 5h (`ace-core`):
//! Cross-package `use pkg.mod: WidgetName` imports already loaded in `supplied`
//! resolve in `walk_widget_sites` (including specialized record-list sites)
//! without requiring `use { package: pkg ... }` on the consumer widget.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5h_cross_package_use_widget_resolves() {
    let app_src = r#"use extpkg.panel: SubPanel

widget App {
    msg {
        Hit
    }

    model {
        var title str = "hi"
        var clicks int = 0
    }

    view {
        col {
            SubPanel (label: .title, on_hit: .Hit) {}
        }
    }

    on {
        .Hit -> {
            .clicks = .clicks + 1
        }
    }
}
"#;
    let panel_src = r#"widget SubPanel (label: str, on_hit: msg) {
    msg {
        Tap
    }

    model {
        var dummy int = 0
    }

    view {
        button {
            onclick: .Tap
            text .label {}
        }
    }

    on {
        .Tap -> {}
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
            package: "extpkg".into(),
            version: "0.2.0".into(),
            id: "panel".into(),
            source: panel_src.into(),
            provider: None,
        },
    ];
    let pkg = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("cross-package `use extpkg.panel: SubPanel` should resolve");
    assert!(
        pkg.widget_runtime
            .iter()
            .any(|w| w.handlers.iter().any(|h| h.message == "Hit")),
        "App Hit handler should be emitted"
    );
}

#[test]
fn p1216_w5h_cross_package_use_widget_with_record_list_specializes() {
    let app_src = r#"use extpkg.panel: RowPanel, RowItem

widget App {
    msg {
        Init
    }

    model {
        var rows []RowItem = []
    }

    view {
        col {
            RowPanel (items: .rows) {}
        }
    }

    on {
        .Init -> {}
    }
}
"#;
    let panel_src = r#"pub type RowItem {
    id int
    title str
}

widget RowPanel (items: []RowItem) {
    model {
        var dummy int = 0
    }

    view {
        col {
            for r in .items {
                text r.title {}
            }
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
            package: "extpkg".into(),
            version: "0.2.0".into(),
            id: "panel".into(),
            source: panel_src.into(),
            provider: None,
        },
    ];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("cross-package `use extpkg.panel: RowPanel, RowItem` with []RowItem should specialize and compile");
}

#[test]
fn p1216_w5h_unimported_cross_package_widget_stays_unresolved() {
    let app_src = r#"widget App {
    use { package: official from "./components" }

    model {
        var x int = 0
    }

    view {
        col {
            HiddenPanel {}
        }
    }
}
"#;
    let official_src = r#"widget OtherPanel {
    model {
        var dummy int = 0
    }

    view {
        text "other" {}
    }
}
"#;
    let panel_src = r#"widget HiddenPanel {
    model {
        var dummy int = 0
    }

    view {
        text "hidden" {}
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
            id: "other".into(),
            source: official_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "extpkg".into(),
            version: "0.2.0".into(),
            id: "panel".into(),
            source: panel_src.into(),
            provider: None,
        },
    ];
    let diags = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("unimported cross-package widget must stay unresolved");
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.age.widget-unresolved"),
        "expected source.age.widget-unresolved, got {diags:?}"
    );
}
