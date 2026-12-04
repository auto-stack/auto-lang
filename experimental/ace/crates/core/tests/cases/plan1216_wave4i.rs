//! PLAN-1216 Wave 4i (`ace-core`):
//! (a) text + `VT::Dyn` lowers via `TextDisplay` in `age_package`,
//! (b) unannotated mutable `var x = []` with `x.<field>` widens to `VT::Dyn`
//!     while list locals like `var keep = []` stay `VT::List`,
//! (c) `Http.post`/`put`/`patch` with an object literal body lowers the body
//!     via `auto.json.stringify.v1`.

use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w4i_text_plus_dyn_var_empty_list_and_http_object_body_compile() {
    let app_src = r#"widget App {
    msg { Run }
    model {
        var out str = ""
        var items = []
    }
    view {
        col {
            text .out {}
        }
    }
    on {
        .Run -> {
            let g = json.parse("{\"name\":\"G1\",\"created_at\":1793859517}")
            .out = ("" + g.created_at) + (g.name + "")

            var m = []
            m = json.to_value(Http.post("/api/login", { name: "alice" }))
            if m.ok {
                .out = "" + m.id
            }

            var keep = []
            keep.push("ok")
            .items = keep
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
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
    let compiled = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("Wave 4i patterns should compile in age_package");
    assert!(
        compiled
            .checked
            .bundle()
            .modules
            .iter()
            .any(|m| m.defs.iter().any(|d| format!("{:?}", d.kind).contains("auto.json.stringify.v1"))),
        "expected Http.post object body to lower via auto.json.stringify.v1"
    );
}
