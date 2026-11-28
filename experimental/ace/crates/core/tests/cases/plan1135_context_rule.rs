//! PLAN-1135: `widget:context` on a widget that keeps guards for the old VM lanes.
//!
//! Such a widget is specialized for those lanes and its text fields are then
//! spelled `Str`, the old name of `str`: the binding's shape check must still
//! see the token stored.
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        id: id.into(),
        version: "1.0.0".into(),
        source: source.into(),
        provider: None,
    }
}

const ROOT: &str = "widget App {\n    use { package: official from \"components\" }\n    msg {}\n    view {\n        ctx-panel {}\n    }\n}\n";

fn compile(widget: &str) -> Result<ace_core::source::age_package::AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_widget_runtime(
        &[unit("app", "main", ROOT), unit("official", "ctx_panel", widget)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

fn text(diagnostics: &[ace_core::atom_text::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn widget(init: &str, handler: &str) -> String {
    format!(
        "widget CtxPanel {{\n    msg {{ WidgetContext(str, int), Init }}\n    bind {{ \"widget:context\" -> .WidgetContext }}\n    model {{\n        var token str = \"\"\n        var width int = 0\n    }}\n    view {{ col {{ text \"x\" {{ }} }} }}\n    on {{\n        .Init -> {{\n{init}        }}\n        .WidgetContext(token str, width int) -> {{\n{handler}        }}\n    }}\n}}\n"
    )
}

const STORES: &str = "            .token = token\n            .width = width\n";
const NO_GUARD: &str = "            .width = 0\n";
/// The guard a widget keeps for the old VM lanes (as CollectionView does).
const LEGACY_GUARD: &str = "            if Env.track() == \"vm\" || Env.track() == \"vue\" {\n                if .token == \"\" {\n                    .token = \"\" + Time.now_ms() + \"/\" + math.random()\n                }\n            }\n";

#[test]
fn plan1135_context_binding_passes_with_and_without_old_lane_guards() {
    for (name, init) in [("no guard", NO_GUARD), ("old lane guard", LEGACY_GUARD)] {
        let compiled = compile(&widget(init, STORES))
            .unwrap_or_else(|diagnostics| panic!("{name}: {}", text(&diagnostics)));
        assert_eq!(compiled.description.components.len(), 2, "{name}");
    }
}

#[test]
fn plan1135_context_binding_still_refuses_a_handler_that_stores_nothing() {
    let refused = compile(&widget(NO_GUARD, "            .width = 0\n            .width = 1\n"))
        .err()
        .unwrap_or_else(|| panic!("a context handler that stores neither value is refused"));
    assert!(
        refused.iter().any(|error| error.code == "source.age.widget-context"),
        "{}",
        text(&refused)
    );
}
