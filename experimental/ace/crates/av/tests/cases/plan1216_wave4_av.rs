//! PLAN-1216 Wave 4 (`ace-av`): `A08`/`A09` single-file self-handler call
//! inlining execution with overlapping local names (`var i int = ...`).

use ace_av::age_component::observe_compiled;
use ace_core::source::age_component::{
    compile_component_scenario, ComponentScenario, ScenarioOp,
};
use ace_core::source::age_h0::LegacyWidgetAlias;

#[test]
fn plan1216_w4_self_handler_call_executes_in_av() {
    let src = r#"widget SyslogWidget {
    msg { Init, Helper(int), Rebuild }
    model {
        var total int = 0
        var label str = ""
    }
    view {
        col {
            text .label {}
        }
    }
    on {
        .Init -> {
            var i int = 10
            .Helper(i)
            .Rebuild()
        }
        .Helper(delta) -> {
            var i int = 2
            .total = delta + i
        }
        .Rebuild -> {
            var i int = 1
            .total = .total + i
            .label = f"n=${.total}"
        }
    }
}
"#;
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::Send {
            instance: 0,
            msg: "Init".into(),
        }],
    };
    let compiled = compile_component_scenario(
        src,
        "app.at",
        LegacyWidgetAlias::Accept,
        &[],
        &scenario,
    )
    .expect("compile single-file widget with self-handler calls");
    let observed = observe_compiled(&compiled).expect("execute self-handler scenario in ace-av");
    assert_eq!(observed.instance_texts, vec![vec!["n=13".to_string()]]);
}
