//! PLAN-1216 Wave 5a (`ace-core`):
//! 1. Adding `cut: true` on `lbrace` in `age-node-c-item`, `age-store-item`,
//!    `age-model-member`, `age-msg-member`, and `age-on-widget-member` unmasks
//!    inner syntax errors instead of backtracking to `expected fn, found widget/store`.
//! 2. `age-text-attrs-expr-body` allows `text (attrs) { expr }` in `age-package`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package, compile_age_package_widget_runtime};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5a_widget_syntax_error_reports_inner_location_not_expected_fn() {
    let app_src = r#"widget App {
    msg { Go }
    model {
        var count int = 0
    }
    view {
        text "ok" {}
    }
    on {
        .Go -> {
            @@@
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: app_src.into(),
        provider: None,
    }];
    let diags = compile_age_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("broken handler body should fail");
    let joined = diags
        .iter()
        .map(|d| format!("{}: {} @{}..{}", d.code, d.message, d.span.start, d.span.end))
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        !joined.contains("expected `fn`, found `widget`"),
        "should report inner syntax error instead of `expected fn, found widget`, got: {joined}"
    );
    assert!(
        diags.iter().any(|d| d.span.start > 20),
        "expected inner span inside broken member, got: {joined}"
    );
}

#[test]
fn p1216_w5a_store_syntax_error_reports_inner_location_not_expected_fn() {
    let store_src = r#"store CounterStore {
    model {
        var count int = 0
    }
    msg { Inc }
    on {
        .Inc -> {
            @@@
        }
    }
}
"#;
    let app_src = r#"use counter_store: CounterStore

widget App {
    model {
        var x int = 0
    }
    view {
        text "ok" {}
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "counter_store".into(),
            source: store_src.into(),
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
    let diags = compile_age_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("broken store handler body should fail");
    let joined = diags
        .iter()
        .map(|d| format!("{}: {} @{}..{}", d.code, d.message, d.span.start, d.span.end))
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        !joined.contains("expected `fn`, found `store`"),
        "should report inner syntax error instead of `expected fn, found store`, got: {joined}"
    );
    assert!(
        diags.iter().any(|d| d.span.start > 20),
        "expected inner span inside broken store member, got: {joined}"
    );
}

#[test]
fn p1216_w5a_text_attrs_expr_body_compiles() {
    let app_src = r##"widget App {
    model {
        var yTick4 str = "100"
    }
    view {
        svg (viewBox: "0 0 560 300") {
            text (x: "50", y: "24", fill: "#64748b") { .yTick4 }
        }
    }
}
"##;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: app_src.into(),
        provider: None,
    }];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("text (attrs) { .yTick4 } should compile in age_package");
}
