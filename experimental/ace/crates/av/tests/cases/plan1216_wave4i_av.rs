//! PLAN-1216 Wave 4i (`ace-av`): runtime execution of
//! (a) `"" + dyn_val` (`I32`, `Bool`, `Str`) from `json.parse` without `DynTypeMismatch`,
//! (b) `var m = []` reassigned from `json.parse(...)` and read via `m.ok` / `m.id`.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4i_text_plus_dyn_scalars_and_var_empty_list_as_dyn_object() {
    let app_src = r#"widget App {
    msg { Run }
    model {
        var out_num str = ""
        var out_bool str = ""
        var out_str str = ""
        var out_id str = ""
    }
    view {
        col {
            text .out_num {}
            text .out_bool {}
            text .out_str {}
            text .out_id {}
        }
    }
    on {
        .Run -> {
            let g = json.parse("{\"created_at\":1793859517,\"flag\":true,\"name\":\"G1\"}")
            .out_num = "" + g.created_at
            .out_bool = "" + g.flag
            .out_str = "" + g.name

            var m = []
            m = json.parse("{\"ok\":true,\"id\":\"u1\"}")
            if m.ok {
                .out_id = m.id
            }
        }
    }
}
"#;
    let units = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: app_src.into(),
        provider: None,
    }];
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
    .expect("compile Wave 4i av test");
    let obs = observe_age_package(&pkg, 1).expect("run Wave 4i av test");
    assert_eq!(obs.components[0].instance_texts[0][0], "1793859517");
    assert_eq!(obs.components[0].instance_texts[0][1], "true");
    assert_eq!(obs.components[0].instance_texts[0][2], "G1");
    assert_eq!(obs.components[0].instance_texts[0][3], "u1");
}
