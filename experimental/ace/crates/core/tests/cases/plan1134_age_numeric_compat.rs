//! PLAN-1134（D-1134-2/C）：AGE 包面的 legacy 数值兼容面。
//!
//! 交付面只有两条：① legacy `.as(T)` 拼写与 float/f32 目标（与 `.to(T)` 同一
//! `NumTo` 节点）；② 包内含 legacy `widget` 时，store 体的 int↔float 隐式提升
//! 与 widget 体同享。负控：非 legacy 包仍走严格同型数值面；float→int 无隐式收窄。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

/// legacy `widget` 形消费者（与 025 同形）。
const LEGACY_CONSUMER: &str =
    "use sys_store: SysStore\nwidget App {\n    view {\n        text \"x\" {\n        }\n    }\n}\n";

/// 非 legacy `node` 形消费者（严格数值面负控）。
const NODE_CONSUMER: &str =
    "use sys_store: SysStore\nnode App {\n    view {\n        text \"x\" {\n        }\n    }\n}\n";

fn store(model: &str, on: &str) -> String {
    format!(
        "store SysStore {{\n    model {{\n{model}    }}\n\n    msg {{ Init }}\n\n    on {{\n        .Init -> {{\n{on}        }}\n    }}\n}}\n"
    )
}

fn compile(consumer: &str, model: &str, on: &str) -> Result<(), Vec<String>> {
    let units = [unit("sys_store", &store(model, on)), unit("main", consumer)];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package(&units, "app::main", LegacyWidgetAlias::Accept, &caps)
        .map(|_| ())
        .map_err(|ds| ds.iter().map(|d| d.code.clone()).collect())
}

#[test]
fn p1134_as_and_to_numeric_casts_compile() {
    let m = "        var cpu float = 0.0\n        var n int = 0\n        var g float = 0.0\n";
    for (label, on) in [
        ("as-float", "            .g = .cpu.as(float)\n"),
        ("as-int", "            .n = .cpu.as(int)\n"),
        ("as-float-local", "            var v float = .n.as(float)\n            .g = v\n"),
        ("to-float", "            .g = .cpu.to(float)\n"),
        ("to-int", "            .n = .cpu.to(int)\n"),
    ] {
        assert!(
            compile(LEGACY_CONSUMER, m, on).is_ok(),
            "`{label}` must compile on the AGE package face"
        );
    }
}

#[test]
fn p1134_store_body_numeric_promotion_compiles() {
    let m = "        var cpu float = 0.0\n        var n int = 0\n        var g float = 0.0\n";
    for (label, on) in [
        ("int-to-float-local", "            var f float = .n\n            .g = f\n"),
        ("int-to-float-field", "            .cpu = .n\n"),
        ("mixed-compare", "            var lower int = 3\n            if .cpu >= lower {\n                .n = 1\n            }\n"),
        ("mixed-arith", "            var t float = .n * .cpu\n            .g = t\n"),
    ] {
        assert!(
            compile(LEGACY_CONSUMER, m, on).is_ok(),
            "`{label}` must compile inside a legacy package store body"
        );
    }
}

#[test]
fn p1134_list_float_model_fields_compile() {
    let m = "        var cpu float = 0.0\n        var hist []float = []\n        var hist2 List<float> = []\n";
    assert!(
        compile(LEGACY_CONSUMER, m, "            .cpu = 0.0\n").is_ok(),
        "`[]float` and `List<float>` model fields must compile"
    );
}

#[test]
fn p1134_implicit_float_to_int_is_still_rejected() {
    let m = "        var cpu float = 0.0\n        var n int = 0\n";
    let codes = compile(LEGACY_CONSUMER, m, "            .n = .cpu\n")
        .expect_err("float→int has no implicit narrowing");
    assert!(
        codes.iter().any(|code| code == "source.type-mismatch"),
        "expected a named type mismatch, got {codes:?}"
    );
}

#[test]
fn p1134_non_legacy_package_keeps_strict_numerics() {
    let m = "        var cpu float = 0.0\n        var n int = 0\n";
    let codes = compile(NODE_CONSUMER, m, "            .cpu = .n\n")
        .expect_err("a non-legacy package keeps the strict same-type numeric face");
    assert!(
        codes.iter().any(|code| code == "source.type-mismatch"),
        "expected a named type mismatch, got {codes:?}"
    );
}

#[test]
fn p1217_legacy_widget_to_int_resolves_to_i32_and_auto_fn_keeps_option() {
    // Legacy widget handler calling `"42".to_int()` resolves to `int` (`i32`)
    // even when `graft_package_integer_parse` injects `STDLIB_TEXT_TO_INT_OPT`.
    let widget_src = r#"
widget DockProbe {
    model {
        var width int = 0
    }
    msg { Init }
    on {
        .Init -> {
            .width = "42".to_int()
        }
    }
    view {
        text "x" {}
    }
}
"#;
    let res = compile_age_package(
        &[unit("main", widget_src)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    );
    assert!(res.is_ok(), "legacy widget `.to_int()` must resolve to int: {res:?}");

    // Ordinary `SourceProfile::Auto` fn in a non-legacy `node` package continues
    // returning `?int` (`Option.unwrap_or`).
    let auto_fn_src = r#"
pub fn helper() int {
    return "42".to_int().unwrap_or(0)
}
node X {
    view {
        text "x" {}
    }
}
"#;
    let auto_res = compile_age_package(
        &[unit("main", auto_fn_src)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    );
    assert!(
        auto_res.is_ok(),
        "ordinary Auto fn `.to_int()` must keep returning `?int`: {auto_res:?}"
    );
}

#[test]
fn p1217_event_lane_expands_store_call_markers() {
    let store_src = r#"
store CounterStore {
    model {
        var count int = 0
    }
    msg { Inc }
    on {
        .Inc -> {
            .count = .count + 1
        }
    }
}
"#;
    let app_src = r#"
use counter_store: CounterStore

widget App {
    msg { Hit }
    view {
        col {
            text "ok"
        }
    }
    on {
        .Hit -> {
            store.Inc()
        }
    }
}
"#;
    let units = [unit("counter_store", store_src), unit("main", app_src)];
    let checked = ace_core::source::age_package::compile_age_package_event_program_with_node(
        &units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
        None,
        true,
        Some("App"),
    );
    assert!(
        checked.is_ok(),
        "event lane must expand `__age_store_call_*` markers: {:?}",
        checked.err()
    );
}

#[test]
fn p1217_bare_list_field_with_json_to_value_infers_list_dyn() {
    let store_src = r#"
store TreeStore {
    model {
        var tree_nodes []str = []
    }
    msg { Load }
    on {
        .Load -> {
            .tree_nodes = json.to_value(fs.tree(".", 2))
        }
    }
}
"#;
    let app_src = r#"
use tree_store: TreeStore

widget App {
    msg { Init }
    view {
        col {
            text "ok"
        }
    }
    on {
        .Init -> {
            store.Load()
        }
    }
}
"#;
    let units = [unit("tree_store", store_src), unit("main", app_src)];
    let checked = ace_core::source::age_package::compile_age_package_event_program_with_node(
        &units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into(), "json.value/1".into(), "widget.host/1".into()],
        None,
        true,
        Some("App"),
    )
    .expect("json.to_value into bare list field must compile as List<Dyn>");
    let field = checked
        .fields
        .iter()
        .find(|(name, _)| name == "st_tree_nodes")
        .expect("st_tree_nodes field");
    assert_eq!(field.1, "List");
}
