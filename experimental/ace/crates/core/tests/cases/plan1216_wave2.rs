//! PLAN-1216 Wave 2: 3 zero-grammar-hash fixes in ace-core:
//! 1. A24 (`025-sys-monitor`): link `__std_text_compare` in Auto-profile packages using `<`/`>` without text predicates
//! 2. A09 (`039-syslog`): `compile_component_scenario_with_initials` selects `SourceProfile::Auto` for borrowed `str` payloads
//! 3. A25 (`026-database`): Store inherited import equivalence across package directory aliases (`official.*` vs `components.*`)

use ace_core::source::age_component::{compile_component_scenario, ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn compile_pkg(units: Vec<PackageModuleInput>) -> Result<(), String> {
    compile_age_package(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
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

#[test]
fn plan1216_w2_package_text_compare_links_without_text_predicates() {
    let store_src = r#"store SortStore {
    msg { Sort }
    model {
        var order str = "asc"
        var left str = "b"
        var right str = "a"
    }
    on {
        .Sort -> {
            if .left > .right {
                .order = "gt"
            } else {
                .order = "le"
            }
        }
    }
}
"#;
    let app_src = r#"use sort_store: SortStore

widget App {
    msg { Sort }
    model {
    }
    view {
        col {
            text .store.order {}
        }
    }
    on {
        .Sort -> {
            .store.Sort()
        }
    }
}
"#;
    let res = compile_pkg(vec![
        unit("app", "sort_store", store_src),
        unit("app", "app", app_src),
    ]);
    assert!(
        res.is_ok(),
        "expected package text `<`/`>` comparison to link `__std_text_compare`: {res:?}"
    );
}

#[test]
fn plan1216_w2_component_scenario_borrowed_str_payload() {
    let src = r#"widget SyslogWidget {
    msg {
        SetLevel(str)
    }
    model {
        var level str = "all"
        var entries = ["info: boot", "warn: disk"]
        var count int = 2
    }
    view {
        col {
            text .level {}
            for line in .entries {
                text line {}
            }
        }
    }
    on {
        .SetLevel(lvl) -> {
            .level = lvl
            .count = .entries.len()
        }
    }
}
"#;
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::SendArgs {
            instance: 0,
            msg: "SetLevel".into(),
            args: vec![ace_core::source::ast::Expr {
                span: ace_core::atom_text::Span { start: 0, end: 0 },
                kind: ace_core::source::ast::ExprKind::StrLit("warn".into()),
            }],
        }],
    };
    let res = compile_component_scenario(
        src,
        "app.at",
        LegacyWidgetAlias::Accept,
        &[],
        &scenario,
    );
    assert!(
        res.is_ok(),
        "expected component scenario with `str` payload + List to compile via Auto profile: {:?}",
        res.err()
    );
}

#[test]
fn plan1216_w2_store_import_alias_equivalence_and_conflict() {
    let helper_src = r#"pub fn filter_tree(q str) str {
    return q
}
"#;
    let other_helper_src = r#"pub fn filter_tree(q str) str {
    return q + "!"
}
"#;
    let store_src = r#"use components.tree_util: filter_tree

store DbStore {
    msg { Run(str) }
    model {
        var out str = ""
    }
    on {
        .Run(q) -> {
            .out = filter_tree(q)
        }
    }
}
"#;
    let app_src = r#"use db_store: DbStore
use official.tree_util: filter_tree

widget App {
    use { package: official from "./components" }
    msg { Run(str) }
    model {
        var direct str = ""
    }
    view {
        col {
            text .store.out {}
            text .direct {}
        }
    }
    on {
        .Run(q) -> {
            .direct = filter_tree(q)
            .store.Run(q)
        }
    }
}
"#;
    let ok_res = compile_pkg(vec![
        unit("official", "tree_util", helper_src),
        unit("app", "db_store", store_src),
        unit("app", "app", app_src),
    ]);
    assert!(
        ok_res.is_ok(),
        "expected alias `official.tree_util` and `components.tree_util` to resolve equivalently: {ok_res:?}"
    );

    let conflict_app_src = r#"use db_store: DbStore
use official.other_util: filter_tree

widget App {
    use { package: official from "./components" }
    msg { Run(str) }
    model {
        var direct str = ""
    }
    view {
        col {
            text .store.out {}
            text .direct {}
        }
    }
    on {
        .Run(q) -> {
            .direct = filter_tree(q)
            .store.Run(q)
        }
    }
}
"#;
    let err_res = compile_pkg(vec![
        unit("official", "tree_util", helper_src),
        unit("official", "other_util", other_helper_src),
        unit("app", "db_store", store_src),
        unit("app", "app", conflict_app_src),
    ]);
    let err = err_res.expect_err("distinct modules exporting same symbol must still conflict");
    assert!(
        err.contains("source.age.store-import"),
        "expected `source.age.store-import` diagnostic, got: {err}"
    );
}
