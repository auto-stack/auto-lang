//! PLAN-1216 Wave 4f (`ace-av`): verify direct `str.find(sub)` in `i32`
//! comparisons and `i32` assignments executes cleanly at runtime.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4f_direct_text_find_executes_index() {
    let lib_src = r#"pub fn probe_find(s Str, sub Str) int {
    var idx int = -1
    idx = s.find(sub)
    if s.find(sub) >= 0 && s.find("missing") < 0 {
        return idx
    }
    return -1
}
"#;
    let app_src = r#"use libview: probe_find

widget App {
    msg { Run }
    model {
        var hit int = -1
        var miss int = 0
    }
    view {
        col {
            text .hit {}
            text .miss {}
        }
    }
    on {
        .Run -> {
            .hit = probe_find("hello world", "world")
            .miss = probe_find("hello world", "xyz")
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
    .expect("compile wave4f av");
    let obs = observe_age_package(&pkg, 1).expect("run av");
    assert_eq!(obs.components[0].instance_texts[0][0], "6");
    assert_eq!(obs.components[0].instance_texts[0][1], "-1");
}
