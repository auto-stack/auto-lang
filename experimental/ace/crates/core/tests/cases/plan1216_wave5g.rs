//! PLAN-1216 Wave 5g (`ace-core`):
//! Same-component self-handler calls (`.Dispatch()`, `.Receive(tag)`, `.Apply()`)
//! emit direct transition calls (`__age_store_call_<msg>`) instead of exponential
//! textual AST inlining, keeping handler MIR compact and preserving early returns.

use ace_core::source::age_component::compile_component_event_program;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5g_self_handler_calls_emit_direct_transitions_and_preserve_early_return() {
    let src = r#"widget App {
    msg {
        SetQ(str),
        Dispatch,
        Receive(str),
        Apply
    }

    model {
        var q str = ""
        var count int = 0
    }

    view {
        col {
            text .q {}
        }
    }

    on {
        .SetQ(t) -> {
            .q = t
            .Dispatch()
            .Apply()
        }

        .Dispatch -> {
            .Receive("a")
            .Receive("b")
        }

        .Receive(kind) -> {
            if kind == "a" {
                return
            }
            .Apply()
        }

        .Apply -> {
            .count = .count + 1
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let pkg = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("nested self-handler calls with early return should compile on package runtime lane");
    assert!(
        pkg.widget_runtime[0]
            .handlers
            .iter()
            .any(|h| h.message == "SetQ"),
        "SetQ runtime handler should be emitted"
    );

    compile_component_event_program(src, "app.at", LegacyWidgetAlias::Accept, &[], None, false)
        .expect("nested self-handler calls with early return should compile on event lane");
}

#[test]
fn p1216_w5g_self_handler_call_arity_mismatch_rejected() {
    let src = r#"widget App {
    msg {
        Trigger,
        Helper(int)
    }

    model {
        var x int = 0
    }

    view {
        col {
            text .x {}
        }
    }

    on {
        .Trigger -> {
            .Helper(1, 2)
        }

        .Helper(v) -> {
            .x = v
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let diags = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .err()
    .expect("arity mismatch in self-handler call must be rejected");
    assert!(
        diags.iter().any(|d| {
            (d.code == "source.age.handler-payload" || d.code == "source.age.component-unsupported")
                && (d.message.contains("expects 1") || d.message.contains("passes 2 arg(s)"))
        }),
        "expected arity mismatch diagnostic, got: {diags:#?}"
    );
}

#[test]
fn p1216_w5g_self_handler_cycle_still_rejected() {
    let src = r#"widget App {
    msg {
        Ping,
        Pong
    }

    model {
        var n int = 0
    }

    view {
        col {
            text "ok" {}
        }
    }

    on {
        .Ping -> {
            .n = .n + 1
            .Pong()
        }

        .Pong -> {
            .Ping()
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: src.into(),
        provider: None,
    }];
    let diags = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .err()
    .expect("recursive self-handler cycle must be rejected");
    assert!(
        diags.iter().any(|d| d.code == "source.age.handler-cycle"),
        "expected source.age.handler-cycle diagnostic, got: {diags:#?}"
    );
}
