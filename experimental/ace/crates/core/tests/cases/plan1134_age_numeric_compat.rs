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
