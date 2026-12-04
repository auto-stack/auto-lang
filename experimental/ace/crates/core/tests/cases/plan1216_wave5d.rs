//! PLAN-1216 Wave 5d:
//! 1. Imported legacy component package keeps explicit `.to(int)` for `f32 -> i32`
//!    while implicit `f32 -> i32` narrowing stays rejected (`PLAN-1134`).
//! 2. Span-insensitive `TypeRef` equality in `infer_empty_lists` (`calendar_util.at:90`
//!    `build_month_grid` with multiple `cells.push({ ... })` in loops).
//! 3. `r-link` as record constructor field label & member access in `AgePackage` (`LinkResult`).
//! 4. Untyped store handler parameter inference from store model assignments (`FpEditDraft(v)`).
//! 5. `r-spawn` as handler `var` local name & expression atom (`var spawn []int = ...`).

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(pkg: &str, id: &str, src: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: pkg.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: src.into(),
        provider: None,
    }
}

#[test]
fn p1216_w5d_explicit_float_to_int_cast_compiles_while_implicit_stays_rejected() {
    let chart_ok = r#"widget ScatterChart {
    model {
        var revF float = 3.0
    }
    msg { Pick }
    on {
        .Pick -> {
            var rev int = .revF.to(int)
            let _ = rev
        }
    }
    view {
        text "chart" {}
    }
}
"#;
    let app_src = r#"widget App {
    use { package: chart_widgets from "vendor/chart-widgets" }
    view {
        scatter-chart {}
    }
}
"#;
    compile_age_package(
        &[
            unit("chart_widgets", "scatter_chart", chart_ok),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("explicit `.to(int)` cast in imported legacy component package should compile");

    let chart_bad = r#"widget ScatterChart {
    model {
        var revF float = 3.0
    }
    msg { Pick }
    on {
        .Pick -> {
            var rev int = .revF
            let _ = rev
        }
    }
    view {
        text "chart" {}
    }
}
"#;
    let err = compile_age_package(
        &[
            unit("chart_widgets", "scatter_chart", chart_bad),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("implicit f32 -> i32 narrowing must stay rejected even in legacy packages");
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "expected source.type-mismatch, got {err:?}"
    );
}

#[test]
fn p1216_w5d_multi_push_object_lit_in_loops_infers_fn_return_type() {
    let util_src = r#"pub fn build_grid(n int) {
    var cells = []
    var i = 0
    for i < n {
        cells.push({ label: i.to_string(), ymd: i * 10 })
        i = i + 1
    }
    var j = 0
    for j < 2 {
        cells.push({ label: "next", ymd: j })
        j = j + 1
    }
    return cells
}
"#;
    let app_src = r#"use util: build_grid

widget App {
    model {
        var n int = 0
    }
    on {
        Life.Start -> {
            let g = build_grid(3)
            .n = g.len()
        }
    }
    view {
        text f"${.n}" {}
    }
}
"#;
    compile_age_package(
        &[unit("app", "util", util_src), unit("app", "app", app_src)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("multiple object-lit pushes in loops should infer fn return type");
}

#[test]
fn p1216_w5d_r_link_field_ctor_and_member_access_compile() {
    let api_src = r#"pub type ItemLink {
    from_id int
    to_id int
}
pub type LinkResult {
    ok bool
    link ItemLink
}
pub fn make_link() LinkResult {
    return LinkResult { ok: true, link: ItemLink { from_id: 1, to_id: 2 } }
}
"#;
    let app_src = r#"use api: LinkResult, make_link

widget App {
    model {
        var to_id int = 0
    }
    on {
        Life.Start -> {
            let res LinkResult = make_link()
            if res.ok {
                .to_id = res.link.to_id
            }
        }
    }
    view {
        text f"${.to_id}" {}
    }
}
"#;
    compile_age_package(
        &[unit("app", "api", api_src), unit("app", "app", app_src)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("`link` field in ctor and member access should compile in AgePackage");
}

#[test]
fn p1216_w5d_store_handler_param_inferred_from_model_assign() {
    let store_src = r#"store NotesStore {
    model {
        var draft_body str = ""
        var count int = 0
    }
    on {
        .EditDraft(v) -> {
            .count = .count + 1
            .draft_body = v
        }
    }
}
"#;
    let app_src = r#"use notes_store: NotesStore

widget App {
    on {
        Life.Start -> {
            NotesStore.EditDraft("hello")
        }
    }
    view {
        text NotesStore.draft_body {}
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "notes_store", store_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("untyped store handler param assigned to typed model field should compile");

    // Unconstrained param (no msg block, no annotation, no model assign) stays rejected.
    let bad_store = r#"store BadStore {
    model {
        var count int = 0
    }
    on {
        .Ping(v) -> {
            .count = .count + 1
        }
    }
}
"#;
    let err = compile_age_package(
        &[
            unit("app", "bad_store", bad_store),
            unit("app", "app", "use bad_store: BadStore\nwidget App { view { text \"ok\" {} } }\n"),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("unconstrained store handler param must stay rejected");
    assert!(
        err.iter().any(|d| d.code == "source.age.component-unsupported"),
        "expected component-unsupported, got {err:?}"
    );
}

#[test]
fn p1216_w5d_r_spawn_handler_var_and_expr_compile() {
    let store_src = r#"store TetrisStore {
    model {
        var out int = 0
    }
    msg { Tick }
    on {
        .Tick -> {
            var spawn []int = [4, 5, 6]
            .out = spawn[1]
        }
    }
}
"#;
    let app_src = r#"use tetris_store: TetrisStore

widget App {
    on {
        Life.Start -> {
            TetrisStore.Tick()
        }
    }
    view {
        text f"${TetrisStore.out}" {}
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "tetris_store", store_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("handler local `var spawn []int = ...` and `spawn[1]` should compile in AgePackage");
}
