//! PLAN-120（U06 041）永久回归：浮点上下文的整数初值 + 宿主填充的动态行列表。
//!
//! 041 的 store 声明 `var ctx_x float = 0`（整数初值落 f32 槽位）并在
//! `.Init` 里把 `json.to_value(fs.tree(…))`（`Dyn`）写进 `[]str`/`List<str>`
//! 字段。两处在受检面分别报 `expected f32, found i32` 与
//! `expected list, found Dyn`；本机构把整数按期望的浮点类型物化，并让
//! 动态列表边界（`List<Dyn>` ↔ `List<T>`、`Dyn` → `List<T>`）按 VM 的
//! 动态容器语义放行。两个包入口（widget runtime / scenario）都必须过。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_package_widget_runtime, compile_age_package_with_scenario, AgePackageCompilation,
};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

const APP: &str = "use st: S\n\n\
widget App {\n\
    model { var local int = 0 }\n\
    msg { Go }\n\
    view { col { text .store.label { } } }\n\
    on {\n\
        .Go -> {\n\
            .store.Go()\n\
            .local = 1\n\
        }\n\
    }\n\
}\n";

fn widget_compile(
    units: &[PackageModuleInput],
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_widget_runtime(
        units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

fn scenario_compile(
    units: &[PackageModuleInput],
) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_with_scenario(
        units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
}

fn codes(diagnostics: &[ace_core::atom_text::Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

fn both_entries(store: &str, what: &str) {
    let units = vec![unit("app", "st", store), unit("app", "app", APP)];
    widget_compile(&units)
        .unwrap_or_else(|ds| panic!("{what} must compile on the widget runtime entry: {:?}", codes(&ds)));
    scenario_compile(&units)
        .unwrap_or_else(|ds| panic!("{what} must compile on the scenario entry: {:?}", codes(&ds)));
}

#[test]
fn p120_integer_literals_take_the_float_context() {
    // `var ctx_x float = 0` 与 `.fx = 1`：初值/赋值位的整数字面量按 f32 物化。
    both_entries(
        "store S {\n\
             model {\n\
                 var label str = \"\"\n\
                 var fx float = 0\n\
             }\n\
             msg { Go }\n\
             on {\n\
                 .Go -> {\n\
                     .fx = 1\n\
                     .label = \"x\"\n\
                 }\n\
             }\n\
         }\n",
        "an int literal in a float field slot",
    );
}

#[test]
fn p120_host_filled_rows_reach_list_fields() {
    // `.nodes = json.to_value(fs.tree(…))`：宿主填充值是 `Dyn`，字段是列表。
    both_entries(
        "store S {\n\
             model {\n\
                 var label str = \"\"\n\
                 var nodes []str = []\n\
                 var rows List<str> = []\n\
             }\n\
             msg { Go }\n\
             on {\n\
                 .Go -> {\n\
                     .nodes = json.to_value(fs.tree(\".\", 1))\n\
                     .rows = json.to_value(fs.tree(\".\", 1))\n\
                 }\n\
             }\n\
         }\n",
        "a host-filled dynamic row list",
    );
}
