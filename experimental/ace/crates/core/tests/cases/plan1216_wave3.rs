//! PLAN-1216 Wave 3: 2 ace-core zero-grammar-hash fixes:
//! 1. A18 (`018-book-reader`): `dynamic` builtin type alias (`VT::Dyn`) in package/component profiles
//! 2. A25 (`026-database`): flat record element view clone in `age_package` Store locals (while preserving `source.view-escape` in ordinary Auto)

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
fn plan1216_w3_dynamic_type_param_and_return() {
    let lib_src = r#"pub fn json_text_of(arr dynamic) Str {
    var out str = "["
    var n int = 0
    for g in arr {
        if n > 0 {
            out = out + ","
        }
        out = out + ("" + g.name)
        n = n + 1
    }
    out = out + "]"
    return out
}
"#;
    let app_src = r#"use libview: json_text_of

widget App {
    msg { Run }
    model {
        var rows = [{ name: "a" }]
        var out str = ""
    }
    view {
        col {
            text .out {}
        }
    }
    on {
        .Run -> {
            .out = json_text_of(.rows)
        }
    }
}
"#;
    let ok = compile_pkg(vec![
        unit("app", "libview", lib_src),
        unit("app", "app", app_src),
    ]);
    assert!(ok.is_ok(), "expected `dynamic` param type to compile: {ok:?}");

    let bad_lib = r#"pub fn json_text_of(arr not_a_real_type) str {
    return "[]"
}
"#;
    let bad = compile_pkg(vec![
        unit("app", "libview", bad_lib),
        unit("app", "app", app_src),
    ]);
    let err = bad.expect_err("unknown type must still reject");
    assert!(
        err.contains("source.module-symbol"),
        "expected `source.module-symbol`, got: {err}"
    );
}

#[test]
fn plan1216_w3_age_package_store_flat_record_elem_clone() {
    let store_src = r#"pub type ColInfo {
    name str
    kind str
    pk int
}

store DbStore {
    msg { Load }
    model {
        var cols []ColInfo = []
        var first str = ""
    }
    on {
        .Load -> {
            var list []ColInfo = [ColInfo { name: "id", kind: "INT", pk: 1 }]
            .cols = list
            if .cols.len() > 0 {
                var c = .cols[0]
                .first = c.name
            }
        }
    }
}
"#;
    let app_src = r#"use db_store: DbStore, ColInfo

widget App {
    msg { Load }
    model {
        var ready bool = true
    }
    view {
        col {
            text .store.first {}
        }
    }
    on {
        .Load -> {
            .store.Load()
        }
    }
}
"#;
    let ok = compile_pkg(vec![
        unit("app", "db_store", store_src),
        unit("app", "app", app_src),
    ]);
    assert!(
        ok.is_ok(),
        "expected flat record element clone in age_package Store to compile: {ok:?}"
    );

    let bad_store_src = r#"pub type ColInfo {
    name str
    kind str
    pk int
}

store DbStore {
    msg { Load }
    model {
        var cols []ColInfo = []
        var first str = ""
    }
    on {
        .Load -> {
            var list []ColInfo = [ColInfo { name: "id", kind: "INT", pk: 1 }]
            .cols = list
            if .cols.len() > 0 {
                let c ColInfo = .cols[0]
                .first = c.name
            }
        }
    }
}
"#;
    let bad_err = compile_pkg(vec![
        unit("app", "db_store", bad_store_src),
        unit("app", "app", app_src),
    ])
    .expect_err("explicitly annotated whole-element bind must still reject as view-escape");
    assert!(
        bad_err.contains("source.view-escape"),
        "expected `source.view-escape` for explicit annotation, got: {bad_err}"
    );
}
