//! PLAN-1216 Wave 1: 5 zero-grammar-hash fixes in ace-core:
//! 1. A27 (`donut_chart`): `Dyn.replace(from, into)` via `resolve_std_text_method`
//! 2. A10/A26 (`jade-edit`, `auto-explorer`): 4-hex `\uXXXX` escape in `lexer.rs` & `cst/lex.rs`
//! 3. A09 (`auto-syslog`): event lane with `str` message payload selects `SourceProfile::Auto`
//! 4. A05/A18 (`auto-solitaire`, `auto-reader`): untyped store `null`/`{ ... }` model fields
//! 5. A25 (`auto-database`): store + widget importing equivalent module symbol

use ace_core::source::age_component::compile_component_event_program;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::compile_text_source;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn compile_event(src: &str) -> Result<(), String> {
    compile_component_event_program(src, "app.at", LegacyWidgetAlias::Accept, &[], None, true)
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {} @{:?}", d.code, d.message, d.span))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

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
fn p1216_w1_dyn_replace_positive_and_negative() {
    let ok_src = r#"widget App {
    msg { Run }
    model {
        var rows = [{ label: "a\nb" }]
        var out str = ""
    }
    view { col { text .out {} } }
    on {
        .Run -> {
            var d = .rows[0]
            .out = d["label"].replace("\n", " ")
        }
    }
}
"#;
    let res = compile_pkg(vec![unit("app", "app", ok_src)]);
    assert!(res.is_ok(), "expected Dyn.replace to compile: {res:?}");

    let bad_src = r#"widget App {
    msg { Run }
    model {
        var rows = [{ label: "a" }]
        var out str = ""
    }
    view { col { text .out {} } }
    on {
        .Run -> {
            var d = .rows[0]
            .out = d["label"].no_such_method("x")
        }
    }
}
"#;
    let err = compile_pkg(vec![unit("app", "app", bad_src)]).unwrap_err();
    assert!(err.contains("no_such_method"), "unexpected err: {err}");
}

#[test]
fn p1216_w1_hex4_unicode_escape_positive_and_negative() {
    let ok_src = r#"fn sep() str { return "\u001f" }
fn main() int {
    let a str = sep()
    return a.len()
}
"#;
    compile_text_source(ok_src, "t.at", &[])
        .expect("4-hex \\u001f should lex and compile");

    let mod_fstr = r#"pub fn fmt_sep(t str) Str {
    return f"${t}\u0001"
}
"#;
    let pkg_fstr = r#"use util: fmt_sep
widget App {
    msg { Run }
    model {
        var label str = "ok"
        var out str = ""
    }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = fmt_sep(.label)
        }
    }
}
"#;
    let pkg_res = compile_pkg(vec![unit("app", "util", mod_fstr), unit("app", "app", pkg_fstr)]);
    assert!(pkg_res.is_ok(), "4-hex \\u0001 in f-string should compile: {pkg_res:?}");

    let bad_surrogate = r#"fn main() int { let s str = "\uD800" return s.len() }"#;
    let err_sur = compile_text_source(bad_surrogate, "t.at", &[]).unwrap_err();
    assert!(
        err_sur.iter().any(|d| d.code == "text.invalid-scalar"),
        "expected text.invalid-scalar, got {err_sur:?}"
    );

    let bad_escape = r#"fn main() int { let s str = "\uZZ11" return s.len() }"#;
    let err_esc = compile_text_source(bad_escape, "t.at", &[]).unwrap_err();
    assert!(
        err_esc.iter().any(|d| d.code == "text.invalid-escape"),
        "expected text.invalid-escape, got {err_esc:?}"
    );
}

#[test]
fn p1216_w1_syslog_borrowed_str_event_profile() {
    let src = r#"widget App {
    msg { ToggleLevel(str), Rebuild }
    model {
        var __syslog_level = []
        var f_info str = "1"
        var n int = 0
    }
    view { col { text .f_info {} } }
    on {
        .ToggleLevel(lv) -> {
            if lv == "info" {
                .f_info = "0"
            }
            .Rebuild()
        }
        .Rebuild -> {
            var i int = 0
            while i < .__syslog_level.len() {
                var lv str = .__syslog_level[i]
                if lv == "info" {
                    .n = .n + 1
                }
                i = i + 1
            }
        }
    }
}
"#;
    let res = compile_event(src);
    assert!(res.is_ok(), "expected A09-shaped single-file component to compile: {res:?}");
}

#[test]
fn p1216_w1_store_untyped_null_and_object_fields() {
    let store_src = r#"store BookStore {
    msg { SetImport }
    model {
        var last_import = null
        var waste_card = { id: 0, rank: 0, label: "" }
        var status str = ""
    }
    on {
        .SetImport -> {
            .last_import = json.parse("{\"ok\":true}")
            .waste_card = { id: 1, rank: 7, label: "7S" }
            .status = .waste_card.label
        }
    }
}
"#;
    let app_src = r#"use book_store: BookStore

widget App {
    msg { Run }
    model { var title str = "" }
    view {
        col {
            text .store.status {}
        }
    }
    on {
        .Run -> { .store.SetImport() }
    }
}
"#;
    let res = compile_pkg(vec![
        unit("app", "book_store", store_src),
        unit("app", "app", app_src),
    ]);
    assert!(res.is_ok(), "expected untyped store null/object fields to compile: {res:?}");
}

#[test]
fn p1216_w1_store_shared_import_same_target_and_conflict() {
    let util_src = r#"pub fn filter_tree(x int) int { return x + 1 }
"#;
    let store_src = r#"use components.tree_util: filter_tree

store DbStore {
    msg { Run }
    model { var count int = 0 }
    on {
        .Run -> { .count = filter_tree(.count) }
    }
}
"#;
    let app_ok = r#"use db_store: DbStore
use components.tree_util: filter_tree

widget App {
    msg { Run }
    model { var count int = 0 }
    view { col { text .count {} } }
    on {
        .Run -> {
            .store.Run()
            .count = filter_tree(.store.count)
        }
    }
}
"#;
    let res = compile_pkg(vec![
        unit("app", "components.tree_util", util_src),
        unit("app", "db_store", store_src),
        unit("app", "app", app_ok),
    ]);
    assert!(res.is_ok(), "expected identical store+widget import to compile: {res:?}");

    let other_src = r#"pub fn filter_tree(x int) int { return x + 2 }
"#;
    let app_conflict = r#"use db_store: DbStore
use components.other_util: filter_tree

widget App {
    msg { Run }
    model { var count int = 0 }
    view { col { text .count {} } }
    on {
        .Run -> {
            .store.Run()
            .count = filter_tree(.store.count)
        }
    }
}
"#;
    let err = compile_pkg(vec![
        unit("app", "components.tree_util", util_src),
        unit("app", "components.other_util", other_src),
        unit("app", "db_store", store_src),
        unit("app", "app", app_conflict),
    ])
    .unwrap_err();
    assert!(
        err.contains("conflicts with an import in this widget"),
        "expected conflict error, got: {err}"
    );
}
