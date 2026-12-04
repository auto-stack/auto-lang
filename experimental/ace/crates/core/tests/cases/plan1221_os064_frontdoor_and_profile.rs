//! PLAN-1221: OS-064 frontdoor & profile quick-wins:
//! - A30 (`auto-get` `downloads_store`): backticks in `parse_age_store_declarations`
//! - A27 (`auto-charts` `donut_chart`): package `.find(".")` linked & `int` binding
//! - A09 (`auto-syslog`): event lane with untyped list + `str` payload selects `SourceProfile::Auto`
//! - A08 (`auto-launcher`): semicolon-separated handler statements on `age-component`

use ace_core::source::age_component::compile_age_component;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn compile_single(src: &str) -> Result<(), String> {
    compile_age_component(src, "app.at", LegacyWidgetAlias::Accept, &[])
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

/// A30 (`downloads_store`): `parse_age_store_declarations` desugars backtick template strings
/// and restores original byte spans on syntax errors.
#[test]
fn p1221_store_backtick_strings_compile_and_reject_unterminated() {
    let store_src = r#"store DlStore {
    msg { Update(str) }
    model {
        var name str = "file.zip"
        var summary str = ""
    }
    on {
        .Update(n) -> {
            .summary = `dl:${n}`
        }
    }
}
"#;
    let app_src = r#"use dl_store: DlStore

widget App {
    msg { Rename(str) }
    model { var title str = "dl" }
    view { col { text .store.summary {} } }
    on {
        .Rename(v) -> { .store.Update(v) }
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "dl_store", store_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("store backticks should compile: {ds:?}"));

    let bad_store = store_src.replace("`dl:${n}`", "`unterminated");
    let err = compile_age_package(
        &[
            unit("app", "dl_store", &bad_store),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect_err("unterminated backtick in store must reject");
    assert!(
        err.iter().any(|d| d.code == "source.fstr-syntax"),
        "expected fstr-syntax error, got: {err:?}"
    );
}

/// A27 (`donut_chart`): package `.find(".")` links `__std_text_find` and supports both
/// `var dot0 int = s.find(".")` and unannotated Option binding `let m = s.find(".")`.
#[test]
fn p1221_package_text_find_links_and_supports_int_and_option_bindings() {
    let app_src = r#"use chart: DonutChart

widget App {
    model { var x int = 0 }
    view { col { DonutChart {} } }
}
"#;
    let chart_src = r#"widget DonutChart {
    msg { Calc(str) }
    model {
        var dot int = -1
        var opt_hit bool = false
    }
    view { col { text .dot {} } }
    on {
        .Calc(s) -> {
            var dot0 int = s.find(".")
            .dot = dot0
            let opt0 = s.find(".")
            .opt_hit = opt0 >= 0
        }
    }
}
"#;
    compile_age_package(
        &[
            unit("app", "chart", chart_src),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("package text.find should compile: {ds:?}"));

    let bad_chart = chart_src.replace(r#"s.find(".")"#, "s.find(123)");
    let err = compile_age_package(
        &[
            unit("app", "chart", &bad_chart),
            unit("app", "app", app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect_err("text.find with int argument must reject");
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "expected type-mismatch, got: {err:?}"
    );
}

/// A08 (`028-launcher`): semicolon-separated handler statements on `age-component`.
#[test]
fn p1221_singlefile_handler_semicolon_statements() {
    let base = r#"widget App {
    msg { SetAppsVer(str), RecomputeAdmit, ApplyFilter }
    model {
        var apps_ver str = "1"
        var admit str = "1"
    }
    view { col { text .apps_ver {} } }
    on {
        __BODY__
    }
}
"#;
    let ok = base.replace(
        "__BODY__",
        ".SetAppsVer(v) -> { .apps_ver = v; .RecomputeAdmit(); .ApplyFilter() }",
    );
    // Single-file static lane only rejects `on` handlers at `source.age.component-unsupported`
    // (never `source.syntax: expected expression, found ;`).
    let err = compile_single(&ok).expect_err("static component lane rejects `on` handlers by name");
    assert!(
        err.contains("source.age.component-unsupported"),
        "expected component-unsupported (clean parse), got: {err}"
    );

    let bad = base.replace(
        "__BODY__",
        ".SetAppsVer(v) -> { .apps_ver = ; .ApplyFilter() }",
    );
    let syn_err = compile_single(&bad).expect_err("missing RHS before `;` must reject");
    assert!(
        syn_err.contains("source.syntax") || syn_err.contains("source.age.structure"),
        "expected syntax/structure error, got: {syn_err}"
    );
}
