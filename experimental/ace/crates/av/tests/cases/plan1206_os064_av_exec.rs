//! PLAN-1206: AV runtime verification for `Dyn.lower()`, `while` indexing `view_data`,
//! `for`/`while` `self` binding, and repeated helper calls (`D-1153-03`).

use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::live_session::WidgetProgram;
use ace_av::age_package::ExecLimits;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn run_widget_src(src: &str) -> ace_av::age_package::live_session::WidgetSession {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::app")
        .unwrap_or_else(|e| panic!("widget runtime prepares: {e}"));
    let limits = ExecLimits::default();
    program.open(1, &limits).expect("session opens")
}

#[test]
fn p1206_av_while_view_data_index_and_d1153_03_execute() {
    let src = r##"fn tag_it(s str) str { return s }

type Row { title str }

widget App {
    msg { Go }
    model {
        var palette = ["#111827", "#ffffff"]
        var rows List<Row> = [ Row { title: "a" }, Row { title: "b" } ]
        var cur str = "#ffffff"
        var shown str = ""
        var hits int = 0
    }
    view { col { text .hits {} } }
    on {
        .Go -> {
            let a str = tag_it(.cur)
            let b str = tag_it(.cur)
            var acc str = a + b
            for r in .rows {
                acc = acc + r.title
                .hits = .hits + 1
            }
            .shown = acc
            var k int = 0
            while k < .palette.len() {
                if .palette[k] == .cur {
                    .hits = .hits + 10
                }
                k = k + 1
            }
        }
    }
}
"##;
    let session = run_widget_src(src);
    let limits = ExecLimits::default();
    session.dispatch("Go", &[], &limits).expect("Go dispatches");

    let states = session.scalar_states().expect("states read");
    let hits = states
        .iter()
        .find(|(k, _)| k == "hits")
        .map(|(_, v)| v.clone());
    assert_eq!(hits, Some(ComponentFieldValue::Int(12)));

    let shown = states
        .iter()
        .find(|(k, _)| k == "shown")
        .map(|(_, v)| v.clone());
    assert_eq!(shown, Some(ComponentFieldValue::Str("#ffffff#ffffffab".into())));
}

#[test]
fn p1206_av_dyn_lower_executes_and_non_text_traps() {
    let src = r#"widget App {
    msg { Check }
    model {
        var rows = [ { title: "SunSet" } ]
        var matched int = 0
    }
    view { col { text .matched {} } }
    on {
        .Check -> {
            let p = .rows[0]
            if p.title.lower().contains("sunset") {
                .matched = 42
            } else {
                .matched = 1
            }
        }
    }
}
"#;
    let session = run_widget_src(src);
    let limits = ExecLimits::default();
    session.dispatch("Check", &[], &limits).expect("Check dispatches");
    let states = session.scalar_states().expect("states read");
    let matched = states
        .iter()
        .find(|(k, _)| k == "matched")
        .map(|(_, v)| v.clone());
    assert_eq!(matched, Some(ComponentFieldValue::Int(42)));

    // Negative control: calling .lower() on a non-string Dyn value must trap cleanly.
    let bad_src = src.replace("\"SunSet\"", "123");
    let bad_session = run_widget_src(&bad_src);
    let err = bad_session
        .dispatch("Check", &[], &limits)
        .expect_err("non-string Dyn.lower() must trap");
    assert!(!err.is_empty());
}
