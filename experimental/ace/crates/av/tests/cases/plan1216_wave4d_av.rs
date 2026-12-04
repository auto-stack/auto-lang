//! PLAN-1216 Wave 4d (`ace-av`): verify `var entry = null` reassigned in a
//! loop and field-read executes cleanly at runtime.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4d_mutable_null_local_executes_in_av() {
    let lib_src = r#"pub fn find_cover(raw Str) Str {
    let parsed = json.parse(raw)
    var books List = [parsed]
    var entry = null
    for e in books {
        if "" + e.id == "b1" {
            entry = e
        }
    }
    var cov Str = ""
    if entry != null {
        cov = "" + entry.cover
    }
    return cov
}
"#;
    let app_src = r#"use libview: find_cover

widget App {
    msg { Run }
    model { var out str = "" }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = find_cover("{\"id\":\"b1\",\"cover\":\"c1.png\"}")
        }
    }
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
    let pkg = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("compile wave4d av");
    let obs = observe_age_package(&pkg, 1).expect("run av");
    assert_eq!(obs.components[0].instance_texts[0][0], "c1.png");
}
