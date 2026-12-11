//! PLAN-1216 Wave 4g (`ace-av`): verify `.to_int()` in `age_package` helper
//! modules executes cleanly at runtime for `i32` contexts and `.unwrap_or`.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4g_age_package_helper_to_int_executes() {
    let lib_src = r#"type ParseState { seq int }

pub fn parse_opened(raw Str) int {
    let x int = raw.to_int()
    var opened int = 0
    opened = raw.to_int()
    let empty_n int = "".to_int()
    let kept int = raw.to_int().unwrap_or(0)
    let named = ParseState { seq: raw.to_int() }
    let positional = ParseState(raw.to_int())
    if x == 42 && empty_n == 0 && kept == 42 && named.seq == 42 && positional.seq == 42 {
        return opened
    }
    return -1
}
"#;
    let app_src = r#"use libview: parse_opened

widget App {
    msg { Run }
    model { var out int = 0 }
    view { col { text .out {} } }
    on {
        .Run -> {
            .out = parse_opened("42")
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
    .expect("compile wave4g av");
    let obs = observe_age_package(&pkg, 1).expect("run av");
    assert_eq!(obs.components[0].instance_texts[0][0], "42");
}
