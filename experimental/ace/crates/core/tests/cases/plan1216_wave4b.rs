//! PLAN-1216 Wave 4b: ace-core zero-grammar-hash fixes:
//! 1. A19 (`023-realworld` / `auto-blog`): mutable outbound/nav queue local across
//!    `expand_event_store_call_markers` when `store_bodies.len() > 12`.
//! 2. A18 (`018-book-reader` / `auto-reader`): `List.sort()` for `List<Str>` and `List<Dyn>`.
//! 3. A08/A09: `node_needs_package_view_data_lane` helper.

use ace_core::source::age_component::{node_needs_package_view_data_lane, project_component_candidates};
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
fn plan1216_w4b_outbound_queue_mutable_with_store_calls() {
    let mut store_msgs = Vec::new();
    let mut store_handlers = Vec::new();
    for i in 0..14 {
        store_msgs.push(format!("M{i}(int)"));
        store_handlers.push(format!("        .M{i}(v int) -> {{ .val = v }}"));
    }
    let store_src = format!(
        "store BigStore {{\n    msg {{ {} }}\n    model {{\n        var val int = 0\n    }}\n    on {{\n{}\n    }}\n}}\n",
        store_msgs.join(", "),
        store_handlers.join("\n")
    );
    let app_src = r#"use big_store: BigStore

widget App {
    msg { GoProfile(str), RunStore }
    model { var dummy int = 0 }
    view {
        col {
            text .store.val {}
            button "Go" (onclick: .GoProfile("alice")) {}
            button "Run" (onclick: .RunStore) {}
        }
    }
    on {
        .GoProfile(name str) -> { router.push("/profile/" + name) }
        .RunStore -> { BigStore.M0(42) }
    }
}
"#;
    let res = compile_pkg(vec![
        unit("app", "big_store", &store_src),
        unit("app", "app", app_src),
    ]);
    assert!(
        res.is_ok(),
        "expected outbound queue + store_calls (>12) to compile cleanly without immutable-write: {res:?}"
    );
}

#[test]
fn plan1216_w4b_list_sort_compiles_for_dyn_and_typed_str() {
    let lib_src = r#"pub fn sort_both() Str {
    var dyn_items List = ["c", "a", "b"]
    dyn_items.sort()
    var typed List<Str> = ["z", "m", "a"]
    typed.sort()
    return dyn_items.join(",") + "|" + typed.join(",")
}
"#;
    let app_src = r#"use libview: sort_both

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on { .Run -> { .out = sort_both() } }
}
"#;
    let res = compile_pkg(vec![
        unit("app", "libview", lib_src),
        unit("app", "app", app_src),
    ]);
    assert!(res.is_ok(), "expected List.sort() to compile: {res:?}");
}

#[test]
fn plan1216_w4b_node_needs_package_view_data_lane_detects_list_view_data() {
    let list_widget = r#"widget SyslogLike {
    msg { Add }
    model {
        var rows = []
        var count int = 0
    }
    view {
        col {
            text .count {}
            for r in .rows {
                text r {}
            }
        }
    }
    on {
        .Add -> {
            .rows.push("line")
            .count = .rows.len()
        }
    }
}
"#;
    let nodes = project_component_candidates(list_widget).expect("project list_widget");
    assert!(node_needs_package_view_data_lane(&nodes[0]));

    let scalar_widget = r#"widget ScalarOnly {
    msg { Inc }
    model { var count int = 0 }
    view { col { text .count {} } }
    on { .Inc -> { .count = .count + 1 } }
}
"#;
    let scalar_nodes = project_component_candidates(scalar_widget).expect("project scalar_widget");
    assert!(!node_needs_package_view_data_lane(&scalar_nodes[0]));
}
