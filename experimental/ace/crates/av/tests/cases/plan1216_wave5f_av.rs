//! PLAN-1216 Wave 5f (`ace-av`):
//! (a) `ObjectGet` (`d[k]`) on a boxed `Value::Dyn(Value::Record)` (such as
//!     object-literal rows copied into `var out = []` and read dynamically in
//!     chart components) returns the matching field packed as `Value::Dyn`,
//! (b) indexing a boxed record with a missing key traps `ObjectMissing`,
//! (c) indexing a non-record/non-object/non-list `Dyn(I32)` still traps
//!     `DynTypeMismatch`.

use ace_av::age_package::observe_age_package;
use ace_core::source::age_component::{ComponentScenario, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn plan1216_w5f_object_get_on_boxed_record_reads_fields() {
    let app_src = r#"widget App {
    msg { Load }
    model {
        seed = [{ m: "Jan", desktop: 186 }]
        recs = []
        var out str = ""
    }
    view {
        text .out {}
    }
    on {
        .Load -> {
            var tmp = []
            for d in .seed {
                tmp.push(d)
            }
            .recs = tmp
            let ks str = "m"
            let ki str = "desktop"
            var acc str = ""
            for r in .recs {
                let mv = r[ks]
                let dv int = r[ki]
                acc = acc + mv + ":" + dv.to_string()
            }
            .out = acc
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
    .expect("compile Wave 5f positive test");
    let obs = observe_age_package(&pkg, 1).expect("run Wave 5f positive test");
    assert_eq!(obs.components[0].instance_texts[0][0], "Jan:186");
}

#[test]
fn plan1216_w5f_object_get_on_boxed_record_missing_key_traps_object_missing() {
    let app_src = r#"widget App {
    msg { Load }
    model {
        seed = [{ m: "Jan", desktop: 186 }]
        recs = []
        var out str = ""
    }
    view {
        text .out {}
    }
    on {
        .Load -> {
            var tmp = []
            for d in .seed {
                tmp.push(d)
            }
            .recs = tmp
            let k str = "nope"
            for r in .recs {
                .out = r[k]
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
    .expect("compile Wave 5f missing key test");
    let err = observe_age_package(&pkg, 1).expect_err("expected ObjectMissing trap");
    assert!(
        err.contains("ObjectMissing"),
        "expected ObjectMissing, got: {err}"
    );
}

#[test]
fn plan1216_w5f_object_get_on_boxed_scalar_still_traps_dyn_type_mismatch() {
    let app_src = r#"widget App {
    msg { Load }
    model {
        var items = []
        var out str = ""
    }
    view {
        text .out {}
    }
    on {
        .Load -> {
            var tmp = []
            tmp.push(42)
            .items = tmp
            let k str = "m"
            for r in .items {
                .out = r[k]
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
    .expect("compile Wave 5f scalar trap test");
    let err = observe_age_package(&pkg, 1).expect_err("expected DynTypeMismatch trap");
    assert!(
        err.contains("DynTypeMismatch"),
        "expected DynTypeMismatch, got: {err}"
    );
}

#[test]
fn dyn_coalesce_guards_missing_and_null_nested_fields() {
    let app_src = r#"widget App {
    msg { Load }
    model {
        var out str = ""
    }
    view {
        text .out {}
    }
    on {
        .Load -> {
            let v1 = json.to_value("{\"adds\":3,\"ape_notice\":null,\"hunks\":[{\"a1\":1}]}")
            let err1 str = v1.err ?? "ok"
            let imp1 int = v1.important_adds ?? (v1.adds ?? 0)
            let deg1 bool = v1.ape_notice.degraded ?? false
            let deg2 bool = v1.missing_obj.degraded ?? false
            let hunks = v1.hunks ?? []
            var himp bool = false
            for h in hunks {
                himp = h.important ?? true
            }
            let v2 = json.to_value("{\"ape_notice\":{\"degraded\":true}}")
            let deg3 bool = v2.ape_notice.degraded ?? false
            .out = f"${err1}:${imp1}:${deg1}:${deg2}:${himp}:${deg3}"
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
        &[PACKAGES_CAPABILITY.to_string(), "json.value/1".to_string()],
        &scenario,
    )
    .expect("compile dyn coalesce test");
    let obs = observe_age_package(&pkg, 1).expect("run dyn coalesce test");
    assert_eq!(obs.components[0].instance_texts[0][0], "ok:3:false:false:true:true");
}

#[test]
fn dyn_direct_missing_field_without_coalesce_still_traps_object_missing() {
    let app_src = r#"widget App {
    msg { Load }
    model {
        var out str = ""
    }
    view {
        text .out {}
    }
    on {
        .Load -> {
            let v = json.to_value("{\"adds\":1}")
            .out = v.missing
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
        &[PACKAGES_CAPABILITY.to_string(), "json.value/1".to_string()],
        &scenario,
    )
    .expect("compile direct missing field test");
    let err = observe_age_package(&pkg, 1).expect_err("expected ObjectMissing trap");
    assert!(
        err.contains("ObjectMissing"),
        "expected ObjectMissing, got: {err}"
    );
}


#[test]
fn slot_bytes_reclaimed_when_overwriting_large_slot_in_loop() {
    use ace_av::age_package::live_session::WidgetProgram;
    use ace_av_core::ExecLimits;
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let app_src = r#"widget App {
    msg { Run }
    model {
        var total int = 0
    }
    view {
        text .total {}
    }
    on {
        .Run -> {
            var i int = 0
            while i < 400 {
                var s str = "abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789"
                s = ""
                i = i + 1
            }
            .total = i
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
    let compiled = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("compile slot_bytes loop test");
    let program = WidgetProgram::prepare(&compiled, "app::app").expect("prepare");
    let limits = ExecLimits {
        max_slot_bytes: 16 * 1024,
        ..Default::default()
    };
    let session = program
        .open(1, &limits)
        .expect("open session");
    session
        .dispatch("Run", &[], &limits)
        .expect("loop shrinking slot should not exhaust 16 KiB slot_bytes budget");
    let view = format!(
        "{:?}",
        session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap()
    );
    assert!(view.contains("\"400\""), "unexpected view: {view}");
}


#[test]
fn compact_live_view_framing_handles_600_row_multi_element_view() {
    use ace_av::age_package::live_session::WidgetProgram;
    use ace_av_core::ExecLimits;
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let app_src = r#"widget App {
    msg { Load }
    model {
        var rows []str = []
    }
    view {
        col (style: "gap-0") {
            for r in .rows {
                row (style: "h-6") {
                    container (style: "w-12") { text .rows[0] { style: "text-xs" } }
                    row (style: "flex-1") {
                        text "a" { style: "text-xs" }
                        text "b" { style: "text-xs" }
                        text "c" { style: "text-xs" }
                    }
                    container (style: "w-12") { text "2" { style: "text-xs" } }
                    row (style: "flex-1") {
                        text "x" { style: "text-xs" }
                        text "y" { style: "text-xs" }
                        text "z" { style: "text-xs" }
                    }
                }
            }
        }
    }
    on {
        .Load -> {
            var i int = 0
            while i < 600 {
                .rows.push("row")
                i = i + 1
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
    let compiled = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("compile 600-row view test");
    let program = WidgetProgram::prepare(&compiled, "app::app").expect("prepare");
    let limits = ExecLimits {
        max_steps: 60_000_000,
        ..Default::default()
    };
    let session = program.open(1, &limits).expect("open session");
    session.dispatch("Load", &[], &limits).expect("load 600 rows");
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .expect("600-row view must not exceed MAX_LIST_ELEMS");
    assert!(!view.is_empty());
}
