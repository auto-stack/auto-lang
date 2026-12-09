//! PLAN-1216 Wave 4j (`ace-core`):
//! Pure identity-passthrough callbacks on child widgets (`.RetryTap(cid) -> { on_retry(cid) }`)
//! compile through `compile_age_package_widget_runtime` without requiring a child `model {}`,
//! skip redundant handler emission on stateful children, and validate channel arity.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w4j_stateless_child_passthrough_callback_compiles_live_runtime() {
    let thread_src = r#"widget MessageThread(on_retry: msg) {
    msg {
        RetryTap(str)
    }

    view {
        col {
            button "Retry" { onclick: .RetryTap("m1") }
        }
    }

    on {
        .RetryTap(cid) -> {
            on_retry(cid)
        }
    }
}
"#;
    let app_src = r#"use message_thread: MessageThread

widget App {
    msg {
        RetrySend(str)
    }

    model {
        var last_id str = ""
    }

    view {
        col {
            MessageThread(on_retry: .RetrySend)
        }
    }

    on {
        .RetrySend(cid) -> {
            .last_id = cid
        }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "message_thread".into(),
            source: thread_src.into(),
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
    let compiled = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("stateless child with passthrough callback should compile live runtime");

    let child_rt = compiled
        .widget_runtime
        .iter()
        .find(|c| compiled.description.components[c.node].name == "MessageThread")
        .expect("MessageThread runtime component");
    assert!(
        child_rt.initialize.is_none(),
        "stateless passthrough child should have initialize == None"
    );

    let child_desc = compiled
        .description
        .components
        .iter()
        .find(|c| c.name == "MessageThread")
        .expect("MessageThread descriptor");
    assert_eq!(
        child_desc.handler_forwards.get("RetryTap"),
        Some(&("on_retry".to_string(), Vec::new())),
        "expected RetryTap -> (on_retry, []) in handler_forwards"
    );
}

#[test]
fn p1216_w4j_passthrough_callback_arity_mismatch_rejected() {
    let thread_src = r#"widget MessageThread(on_retry: msg) {
    msg {
        RetryTap(str)
    }

    view {
        col {
            button "Retry" { onclick: .RetryTap("m1") }
        }
    }

    on {
        .RetryTap(cid) -> {
            on_retry(cid)
        }
    }
}
"#;
    let app_src = r#"use message_thread: MessageThread

widget App {
    msg {
        Done
    }

    model {
        var count int = 0
    }

    view {
        col {
            MessageThread(on_retry: .Done)
        }
    }

    on {
        .Done -> {
            .count = .count + 1
        }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "message_thread".into(),
            source: thread_src.into(),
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
    let diags = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("arity mismatch on passthrough callback should be rejected");
    assert!(
        diags.iter().any(|d| d.code == "source.age.widget-prop-message"),
        "expected source.age.widget-prop-message, got {diags:?}"
    );
}

#[test]
fn p1216_w4j_stateful_child_passthrough_skips_redundant_handler() {
    let composer_src = r#"widget Composer(on_send: msg) {
    msg {
        DoSend,
        SendQuick(str)
    }

    model {
        var draft str = ""
    }

    view {
        col {
            button "Quick" { onclick: .SendQuick("hi") }
            button "Send" { onclick: .DoSend }
        }
    }

    on {
        .DoSend -> {
            .draft = ""
        }
        .SendQuick(text) -> {
            on_send(text)
        }
    }
}
"#;
    let app_src = r#"use composer: Composer

widget App {
    msg {
        SendMessage(str)
    }

    model {
        var sent str = ""
    }

    view {
        col {
            Composer(on_send: .SendMessage)
        }
    }

    on {
        .SendMessage(text) -> {
            .sent = text
        }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "composer".into(),
            source: composer_src.into(),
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
    let compiled = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("stateful child with passthrough callback should compile live runtime");

    let composer_rt = compiled
        .widget_runtime
        .iter()
        .find(|c| compiled.description.components[c.node].name == "Composer")
        .expect("Composer runtime component");
    assert!(
        composer_rt.handlers.iter().any(|h| h.message == "DoSend"),
        "expected DoSend handler on Composer"
    );
    assert!(
        !composer_rt.handlers.iter().any(|h| h.message == "SendQuick"),
        "SendQuick passthrough should not emit a redundant runtime handler"
    );

    let composer_desc = compiled
        .description
        .components
        .iter()
        .find(|c| c.name == "Composer")
        .expect("Composer descriptor");
    assert_eq!(
        composer_desc.handler_forwards.get("SendQuick"),
        Some(&("on_send".to_string(), Vec::new())),
        "expected SendQuick -> (on_send, []) in handler_forwards"
    );
}
