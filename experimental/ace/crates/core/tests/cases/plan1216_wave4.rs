//! PLAN-1216 Wave 4: 2 ace-core zero-grammar-hash fixes:
//! 1. A08/A09: single-file self-handler call inlining (`.Rebuild()`, `.Helper(x)`)
//!    with scoped local isolation and preserved `body_foreign` when genuinely foreign calls remain.
//! 2. A18 (`018-book-reader`): `Map<K, V>` container type in `age_package` (with user-declared
//!    `Map` shadowing preserved).

use ace_core::source::age_component::project_component_candidates;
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
fn plan1216_w4_self_handler_inlining_preserves_foreign_and_rejects_recursion() {
    let ok_src = r#"widget SyslogLike {
    msg { Init, Rebuild, Helper(int), CopyForeign }
    model {
        var total int = 0
        var count str = ""
    }
    view {
        col {
            text .count {}
        }
    }
    on {
        .Init -> {
            var i int = 10
            .Helper(i)
            .Rebuild()
        }
        .Helper(delta) -> {
            var i int = 2
            .total = delta + i
        }
        .Rebuild -> {
            var i int = 1
            .total = .total + i
            .count = f"${.total}"
        }
        .CopyForeign -> {
            .Rebuild()
            unknown_foreign_call(.count)
        }
    }
}
"#;
    let nodes = project_component_candidates(ok_src).expect("self-handler calls inline cleanly");
    let init = nodes[0]
        .handlers
        .iter()
        .find(|h| h.msg == "Init")
        .expect("Init handler");
    assert!(!init.body_foreign, "Init should not be body_foreign after inlining");
    let copy = nodes[0]
        .handlers
        .iter()
        .find(|h| h.msg == "CopyForeign")
        .expect("CopyForeign handler");
    assert!(
        copy.body_foreign,
        "CopyForeign must keep body_foreign because unknown_foreign_call remains"
    );

    let rec_src = r#"widget RecursiveWidget {
    msg { Ping, Pong }
    model { var n int = 0 }
    view { col { text "ok" {} } }
    on {
        .Ping -> {
            .n = .n + 1
            .Pong()
        }
        .Pong -> {
            .Ping()
        }
    }
}
"#;
    let err = project_component_candidates(rec_src).expect_err("recursive self calls must reject");
    assert!(
        err.iter().any(|d| d.code == "source.age.component-unsupported"),
        "expected component-unsupported for recursive self call, got: {err:?}"
    );
}

#[test]
fn plan1216_w4_age_package_map_type_and_shadowing() {
    let lib_src = r#"pub fn lookup_entry(raw str, key str) Str {
    var table Map<str, str> = { init: "seed" }
    table[key] = raw
    let out str = "" + table[key]
    return out
}

pub fn read_map_param(table Map<str, str>, key str) Str {
    return "" + table[key]
}
"#;
    let app_src = r#"use libview: lookup_entry

widget App {
    msg { Run }
    model {
        var out str = ""
    }
    view {
        col {
            text .out {}
        }
    }
    on {
        .Run -> {
            .out = lookup_entry("val", "k1")
        }
    }
}
"#;
    let ok = compile_pkg(vec![
        unit("app", "libview", lib_src),
        unit("app", "app", app_src),
    ]);
    assert!(ok.is_ok(), "expected `Map<str, str>` in age_package to compile: {ok:?}");

    let shadow_lib = r#"pub type Map {
    label Str
}

pub fn make_label() Str {
    var m = Map { label: "custom" }
    return m.label
}
"#;
    let shadow_app = r#"use libview: Map, make_label

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on {
        .Run -> {
            var local_m = Map { label: make_label() }
            .out = local_m.label
        }
    }
}
"#;
    let shadow_ok = compile_pkg(vec![
        unit("app", "libview", shadow_lib),
        unit("app", "app", shadow_app),
    ]);
    assert!(
        shadow_ok.is_ok(),
        "expected user-declared `type Map` to shadow builtin `Map`: {shadow_ok:?}"
    );
}
