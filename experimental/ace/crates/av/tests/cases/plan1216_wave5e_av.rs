//! PLAN-1216 Wave 5e (`ace-av`):
//! (a) assigning a non-empty `List<Record>` into an untyped widget model list
//!     (`var items = []` or `var items = [{ ... }]`) materializes records into
//!     dynamic `Object` elements so `for row in .items { row.field }` works
//!     in both handlers and views without `DynTypeMismatch`,
//! (b) mismatched scalar extraction on a materialized dynamic field still
//!     traps `DynTypeMismatch`.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w5e_list_of_records_into_untyped_model_list_renders_and_iterates() {
    let app_src = r#"type Row {
    label str
    count int
    active bool
}

fn make_rows() []Row {
    var out []Row = []
    out.push(Row { label: "alpha", count: 7, active: true })
    out.push(Row { label: "beta", count: 12, active: false })
    return out
}

widget App {
    msg { Load }
    model {
        var items = []
        var summary str = ""
    }
    view {
        col {
            text .summary {}
            for row in .items {
                text row.label {}
            }
        }
    }
    on {
        .Load -> {
            let rows = make_rows()
            .items = rows
            var acc str = ""
            for item in .items {
                acc = acc + item.label + ":" + item.count.to_string() + ":" + item.active.to_string() + ";"
            }
            .summary = acc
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
            msg: "Load".into(),
        }],
    };
    let pkg = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("compile Wave 5e positive test");
    let obs = observe_age_package(&pkg, 1).expect("run Wave 5e positive test");
    assert_eq!(obs.components[0].instance_texts[0][0], "alpha:7:true;beta:12:false;");
}

#[test]
fn plan1216_w5e_materialized_record_field_type_mismatch_still_traps() {
    let app_src = r#"type Row {
    label str
}

fn make_rows() []Row {
    var out []Row = []
    out.push(Row { label: "not-an-int" })
    return out
}

widget App {
    msg { Load }
    model {
        var items = []
        var total int = 0
    }
    view {
        text f"${.total}" {}
    }
    on {
        .Load -> {
            .items = make_rows()
            for item in .items {
                let n int = item.label
                .total = .total + n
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
            msg: "Load".into(),
        }],
    };
    let pkg = compile_age_package_with_scenario(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
        &scenario,
    )
    .expect("compile Wave 5e negative test");
    let err = observe_age_package(&pkg, 1).expect_err("expected DynTypeMismatch trap");
    assert!(
        err.contains("DynTypeMismatch"),
        "expected DynTypeMismatch, got: {err}"
    );
}
