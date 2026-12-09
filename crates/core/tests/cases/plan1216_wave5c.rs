//! PLAN-1216 Wave 5c (`ace-core`):
//! 1. Imported legacy component packages (`chart_widgets::chart_geom`) share
//!    int-to-float numeric promotion while entry-package helpers stay strict.
//! 2. Empty `[]` local list push inference populates `var cells = []` element
//!    types and re-derives function return types (`build_month_grid`).
//! 3. Trailing comma in named record constructors (`LinkDisplayRow { ..., }`)
//!    compiles in `AgePackage`.
//! 4. `try { ... } catch e {}` and `try { ... } catch {}` (including `map_view.at`
//!    `.PickSpec` shape) compile in `AgePackage`.
//! 5. Store projection errors include `@start..end` byte offsets.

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
fn p1216_w5c_imported_legacy_component_package_promotes_int_to_float() {
    let geom_src = r#"pub fn parse_num(s str) float {
    var dv int = 5
    var dvf float = dv
    return dvf
}
"#;
    let chart_src = r#"use chart_geom: parse_num

widget LineChart (val: str) {
    model {
        var num float = 0.0
    }
    on {
        Life.Start -> {
            .num = parse_num(.val)
        }
    }
    view {
        text f"${.num}" {}
    }
}
"#;
    let app_src = r#"widget App {
    use { package: chart_widgets from "vendor/chart_widgets" }
    view {
        line-chart (val: "5") {}
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "app", app_src),
            unit("chart_widgets", "chart_geom", geom_src),
            unit("chart_widgets", "line_chart", chart_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("imported legacy component package helper should promote int to float");

    let strict_entry = r#"fn outside(n int) float {
    return n * 1.5
}
widget App {
    use { package: chart_widgets from "vendor/chart_widgets" }
    view {
        line-chart (val: "5") {}
    }
}
"#;
    let err = compile_age_package(
        &[
            unit("app", "app", strict_entry),
            unit("chart_widgets", "chart_geom", geom_src),
            unit("chart_widgets", "line_chart", chart_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("entry module helpers must keep strict numeric operand types");
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "expected type-mismatch in entry helper, got: {err:?}"
    );
}

#[test]
fn p1216_w5c_empty_array_push_inference_derives_fn_return_type() {
    let util_src = r#"pub fn build_month_grid(n int) {
    var cells = []
    var i = 0
    for i < n {
        cells.push({ label: "x", ymd: 1 })
        i = i + 1
    }
    return cells
}
"#;
    let app_src = r#"use calendar_util: build_month_grid

widget App {
    model {
        var count int = 0
    }
    on {
        Life.Start -> {
            let grid = build_month_grid(3)
            .count = grid.len()
        }
    }
    view {
        text f"${.count}" {}
    }
}
"#;
    let runtime = compile_age_package_widget_runtime(
        &[unit("app", "calendar_util", util_src), unit("app", "app", app_src)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("empty array push inference should derive build_month_grid return type");
    assert!(!runtime.bound.program.items.is_empty());
}

#[test]
fn p1216_w5c_trailing_comma_in_named_record_ctor_compiles() {
    let types_src = r#"pub type LinkDisplayRow {
    id int
    count int
}
"#;
    let helper_src = r#"use types: LinkDisplayRow

pub fn make_row(n int) LinkDisplayRow {
    var row LinkDisplayRow = LinkDisplayRow {
        id: 1,
        count: n,
    }
    return row
}
"#;
    let app_src = r#"use helper: make_row

widget App {
    model {
        var total int = 0
    }
    on {
        Life.Start -> {
            let r = make_row(7)
            .total = r.count
        }
    }
    view {
        text f"${.total}" {}
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "types", types_src),
            unit("app", "helper", helper_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("named record constructor with trailing comma should compile in AgePackage");
}

#[test]
fn p1216_w5c_try_catch_with_or_without_binder_and_pick_spec_compile() {
    let store_src = r#"store EditorStore {
    model {
        var ok bool = false
    }
    msg { Load }
    on {
        .Load -> {
            try {
                .ok = true
            } catch e {}
        }
    }
}
"#;
    let map_src = r#"widget MapView {
    msg {
        PickSpec(str),
        "selectionRequested"(str),
    }
    model {
        var activeEpoch int = 1
        var staleLock bool = false
        var curSelectedId str = ""
        var seq int = 0
    }
    on {
        .PickSpec(spec) -> {
            try {
                let req = json.parse(spec)
                let ep int = req.ep
                let fid str = req.id
                if ep != .activeEpoch || .staleLock || fid == "" || fid == .curSelectedId {
                    return
                }
                .curSelectedId = fid
                .seq = .seq + 1
                let payload = json.stringify({
                    seq: .seq,
                    featureId: fid,
                    reason: "select"
                })
                ."selectionRequested"(payload)
            } catch {}
        }
    }
    view {
        text .curSelectedId {}
    }
}
"#;
    let app_src = r#"use editor_store: EditorStore

widget App {
    use { package: map_view from "vendor/map-view" }
    on {
        Life.Start -> {
            EditorStore.Load()
        }
    }
    view {
        map-view {}
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "editor_store", store_src),
            unit("map_view", "map_view", map_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("try/catch e {} and PickSpec try/catch {} should compile in AgePackage");
}

#[test]
fn p1216_w5c_store_projection_error_includes_byte_span() {
    let bad_store = r#"store BadStore {
    model {
        var x int = 0
    }
    on {
        .Go -> {
            let
        }
    }
}
"#;
    let app = r#"use bad_store: BadStore
widget App {
    view {
        text BadStore.x {}
    }
}
"#;
    let diags = compile_age_package(
        &[unit("app", "app", app), unit("app", "bad_store", bad_store)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("bad store should fail");
    let msg = &diags[0].message;
    assert!(
        diags[0].span.start > 0 || (msg.contains('@') && msg.contains("..")),
        "expected non-zero span or @start..end in store projection error, got: {msg} {:?}",
        diags[0].span
    );
}
