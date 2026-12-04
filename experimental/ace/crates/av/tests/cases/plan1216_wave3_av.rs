//! PLAN-1216 Wave 3 (`ace-av`): `A09` (`039-syslog`) single-file Auto-profile
//! component scenario lowering (`HirDomain::Closures`).

use ace_av::age_component::observe_compiled;
use ace_core::atom_text::Span;
use ace_core::source::age_component::{
    compile_component_scenario, ComponentScenario, ScenarioOp,
};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::ast::{Expr, ExprKind};

#[test]
fn plan1216_w3_singlefile_auto_component_scenario_executes() {
    let src = r#"widget SyslogWidget {
    msg {
        SetLevel(str)
    }
    model {
        var level str = "all"
        var entries = ["info: boot", "warn: disk"]
        var count int = 2
    }
    view {
        col {
            text .level {}
            for line in .entries {
                text line {}
            }
        }
    }
    on {
        .SetLevel(lvl) -> {
            .level = lvl
            .count = .entries.len()
        }
    }
}
"#;
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::SendArgs {
            instance: 0,
            msg: "SetLevel".into(),
            args: vec![Expr {
                span: Span { start: 0, end: 0 },
                kind: ExprKind::StrLit("warn".into()),
            }],
        }],
    };
    let compiled = compile_component_scenario(
        src,
        "app.at",
        LegacyWidgetAlias::Accept,
        &[],
        &scenario,
    )
    .expect("compile single-file Auto component scenario");
    let observed = observe_compiled(&compiled).expect("execute Auto component scenario via ace-av");
    assert_eq!(observed.encoded, 2);
    assert_eq!(observed.instance_texts, vec![vec!["warn".to_string()]]);
}
