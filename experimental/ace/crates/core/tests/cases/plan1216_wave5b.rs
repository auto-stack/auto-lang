//! PLAN-1216 Wave 5b (`ace-core`):
//! 1. `prefer_age_syntax_hint` unmasks `source.age.structure` / `source.age.slot`
//!    for malformed `widget` and `store` declarations in `AgePackage`.
//! 2. Cross-package `use { package: ... }` precedence resolves colliding tags
//!    by reverse declaration order while keeping same-package collisions `widget-ambiguous`.
//! 3. Pure value-returning store helpers (`.DaysInMonth(yy, mm)`, `.FmtDate(yy, mm, dd)`)
//!    compile and execute in `AgePackage`, while widget handlers still refuse `return <expr>`.
//! 4. `type LinkResult { link ItemLink }` parses and resolves cleanly in `AgePackage`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package, compile_age_package_widget_runtime};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

#[test]
fn p1216_w5b_age_package_syntax_hint_unmasks_widget_and_store_errors() {
    let bad_widget = r#"widget App {
    model {
        var count int = 0
    }
    view {
        text "ok" {}
    }
    on {
        .Go -> {
            let
        }
    }
}
"#;
    let diags = compile_age_package(
        &[unit("app", "app", bad_widget)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("broken widget handler should fail");
    let joined = diags
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        !joined.contains("expected `fn`, found `widget`"),
        "should not fall back to expected fn, got: {joined}"
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.syntax" && d.message.contains("unexpected token in ") && d.span.start > 20),
        "expected refined source.syntax with inner span, got: {joined}"
    );

    let bad_store = r#"store CounterStore {
    model {
        var count int = 0
    }
    on {
        .Inc -> {
            let
        }
    }
}
"#;
    let app = r#"use store_mod: CounterStore
widget App {
    view {
        text CounterStore.count {}
    }
}
"#;
    let store_diags = compile_age_package(
        &[unit("app", "store_mod", bad_store), unit("app", "app", app)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("broken store handler should fail");
    let store_joined = store_diags
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join("; ");
    assert!(
        !store_joined.contains("expected `fn`, found `store`"),
        "should not fall back to expected fn, got: {store_joined}"
    );
    assert!(
        store_diags
            .iter()
            .any(|d| d.code == "source.syntax" && d.message.contains("unexpected token in ") && d.span.start > 20),
        "expected refined source.syntax with inner span for store, got: {store_joined}"
    );
}

#[test]
fn p1216_w5b_cross_package_precedence_last_use_wins_and_same_package_stays_ambiguous() {
    let app_src = r#"widget App {
    use { package: official from "components" }
    use { package: chart_widgets from "vendor/chart_widgets" }
    view {
        line-chart (fields: ["desktop"]) {}
    }
}
"#;
    let chart_src = r#"widget LineChart (fields: List<str>) {
    view {
        text "chart" {}
    }
}
"#;
    let bound = compile_age_package(
        &[
            unit("app", "app", app_src),
            unit("official", "line_chart", chart_src),
            unit("chart_widgets", "line_chart", chart_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("later package import should take precedence over earlier package");
    let reference = bound.first_widget_ref().expect("resolved chart site");
    assert_eq!(reference.module, "chart_widgets::line_chart");
    assert_eq!(reference.node, "LineChart");

    let ambiguous = compile_age_package(
        &[
            unit("app", "app", app_src),
            unit("official", "line_chart", chart_src),
            unit("chart_widgets", "line_chart", chart_src),
            unit("chart_widgets", "line_chart_dup", chart_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("same-package collision in winning tier should stay ambiguous");
    assert_eq!(ambiguous[0].code, "source.age.widget-ambiguous");
}

#[test]
fn p1216_w5b_pure_store_helpers_compile_while_widget_return_stays_refused() {
    let store_src = r#"store CalendarStore {
    model {
        var year int = 2024
        var month int = 2
        var summary str = ""
    }
    msg {
        Init,
        DaysInMonth(int, int),
        FmtDate(int, int, int),
    }
    on {
        .DaysInMonth(yy, mm) -> {
            let dim [12]int = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
            var leap bool = (yy % 4 == 0 && yy % 100 != 0) || yy % 400 == 0
            if mm == 2 && leap {
                return 29
            }
            return dim[mm - 1]
        }
        .FmtDate(yy, mm, dd) -> {
            var ms = mm.to_string()
            if mm < 10 {
                ms = "0" + ms
            }
            var ds = dd.to_string()
            if dd < 10 {
                ds = "0" + ds
            }
            return yy.to_string() + "-" + ms + "-" + ds
        }
        .Init -> {
            var first = .FmtDate(.year, .month, 1)
            var last = .FmtDate(.year, .month, .DaysInMonth(.year, .month))
            .summary = first + ".." + last
        }
    }
}
"#;
    let app_src = r#"use cal_store: CalendarStore

widget App {
    view {
        text CalendarStore.summary {}
    }
    on {
        Life.Start -> {
            CalendarStore.Init()
        }
    }
}
"#;
    let runtime = compile_age_package_widget_runtime(
        &[unit("app", "cal_store", store_src), unit("app", "app", app_src)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("pure store helpers should compile and bind cleanly");
    assert!(!runtime.bound.program.items.is_empty());

    let bad_widget = r#"widget App {
    msg { Go }
    view {
        text "hi" {}
    }
    on {
        .Go -> {
            return 1
        }
    }
}
"#;
    let err = compile_age_package(
        &[unit("app", "app", bad_widget)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("widget handler returning a value must still be refused");
    assert_eq!(err[0].code, "source.age.handler-return-value");
}

#[test]
fn p1216_w5b_type_field_named_link_compiles_in_age_package() {
    let types_src = r#"type ItemLink {
    id int
}

type LinkResult {
    ok bool
    link ItemLink
}
"#;
    let app_src = r#"use types: ItemLink, LinkResult

widget App {
    model {
        var count int = 0
    }
    view {
        text "ok" {}
    }
}
"#;
    let bound = compile_age_package(
        &[unit("app", "types", types_src), unit("app", "app", app_src)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("type field named `link` should compile in AgePackage");
    assert!(!bound.description.components.is_empty());
}
