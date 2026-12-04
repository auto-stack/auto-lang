//! PLAN-1216 Wave 5l (`ace-core`):
//! 1. `age-on-try` permits empty `try { }` / `catch { }` bodies (A30 `downloads_store`).
//! 2. `postfix-step` permits `.task` member access in `age-package` (A30/A26 `doc.task.task_id`).
//! 3. `age-event-key` permits `on "<hyphen-ident>":` custom event keys (A10 `on "open-wiki-link":`).

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

#[test]
fn p1216_w5l_empty_catch_and_task_member_access_compile() {
    let src = r#"type TaskInfo {
    task_id str
}

type SubmitDoc {
    task TaskInfo
}

widget App {
    model {
        var tid str = ""
    }

    msg {
        Run
    }

    view {
        col {
            text .tid {}
        }
    }

    on {
        .Run -> {
            let doc = SubmitDoc { task: TaskInfo { task_id: "t-1" } }
            try { .tid = "" + doc.task.task_id } catch { }
        }
    }
}
"#;
    let units = vec![PackageModuleInput {
        package: "app".into(),
        id: "app".into(),
        version: "0.1.0".into(),
        source: src.into(),
        provider: None,
    }];
    compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("empty catch and .task member access should compile");
}

#[test]
fn p1216_w5l_quoted_on_event_key_compiles_and_rejects_bad_name() {
    let ok_src = r#"widget EditorBox {
    view {
        col {
            text "editor" {}
        }
    }
}

widget App {
    model {
        var opened int = 0
    }

    msg {
        OpenWikiLink
    }

    view {
        col {
            EditorBox {
                on "open-wiki-link": .OpenWikiLink
            }
        }
    }

    on {
        .OpenWikiLink -> {
            .opened = .opened + 1
        }
    }
}
"#;
    let ok_units = vec![PackageModuleInput {
        package: "app".into(),
        id: "app".into(),
        version: "0.1.0".into(),
        source: ok_src.into(),
        provider: None,
    }];
    compile_age_package_widget_runtime(
        &ok_units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("on \"open-wiki-link\" should compile");

    let bad_src = ok_src.replace("open-wiki-link", "bad name");
    let bad_units = vec![PackageModuleInput {
        package: "app".into(),
        id: "app".into(),
        version: "0.1.0".into(),
        source: bad_src,
        provider: None,
    }];
    let diags = compile_age_package_widget_runtime(
        &bad_units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect_err("invalid quoted event name with space must be rejected");
    assert!(
        diags.iter().any(|d| d.code == "source.age.view-key"),
        "expected source.age.view-key, got {diags:?}"
    );
}
