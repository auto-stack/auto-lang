//! PLAN-1216 Wave 4b (`ace-av`): verify `List.sort()` executes in-place on
//! both `List` (`Dyn`) and `List<Str>` in `age_package`.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4b_list_sort_str_and_dyn_executes_in_av() {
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
    let units = [
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "libview".into(),
            source: lib_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app_src.into(),
            provider: None,
        },
    ];
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::Send {
            instance: 0,
            msg: "Run".into(),
        }],
    };
    let checked = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("compile List.sort() package");
    let observed = observe_age_package(&checked, 1).expect("execute List.sort() in ace-av");
    let out = &observed.components[0].instance_texts[0][0];
    assert_eq!(out, "a,b,c|a,m,z");
}
