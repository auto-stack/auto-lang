//! PLAN-1348 (Phase D) + PLAN-1359 (T-03b): fixed-length `[N]T` as an AGE
//! store model field. Component init, event writes and whole-assignment are
//! length-checked; growth and shrink (`push`/`insert`/`remove`/`clear`) are
//! rejected uniformly as `source.array-size` (never silently degrade to a
//! dynamic List). Unrelated invalid handlers still fail with
//! `source.age.widget-runtime-handler`.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

const APP: &str = r#"use grid: Grid

widget App {
    view {
        text "hi" {}
    }
    on {
        Life.Start -> {
            CALL
        }
    }
}
"#;

const STORE: &str = r#"store Grid {
    model {
        MODEL
    }
    msg { MSGS }
    on {
        HANDLER
    }
}
"#;

fn check_age_fixed_model_field(
    name: &str,
    ty: &str,
    init: &str,
    msgs: &str,
    handler: &str,
    call: &str,
    expect: &str,
) {
    let store_src = STORE
        .replace("MODEL", &format!("var cells {ty} = {init}"))
        .replace("MSGS", msgs)
        .replace("HANDLER", handler);
    let app_src = APP.replace("CALL", call);
    let got = match compile_age_package_widget_runtime(
        &[
            unit("app", "grid", &store_src),
            unit("app", "app", &app_src),
        ],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    ) {
        Ok(_) => "OK".to_string(),
        Err(ds) => ds[0].code.clone(),
    };
    if got != expect {
        FAILED.with(|f| {
            f.borrow_mut()
                .push(format!("{name}: got {got}, want {expect}"))
        });
    }
}

thread_local! {
    static FAILED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn age_fixed_model_field_init_and_event_writes() {
    check_age_fixed_model_field(
        "field-init-3",
        "[3]int",
        "[1, 2, 3]",
        "Set(int, int)",
        "        .Set(i, v) -> {
            .cells[i] = v
        }",
        "Grid.Set(1, 9)",
        "OK",
    );
    check_age_fixed_model_field(
        "field-init-2-for-3",
        "[3]int",
        "[1, 2]",
        "Set(int, int)",
        "        .Set(i, v) -> {
            .cells[i] = v
        }",
        "Grid.Set(1, 9)",
        "source.array-length",
    );
    check_age_fixed_model_field(
        "field-init-empty-for-3",
        "[3]int",
        "[]",
        "Set(int, int)",
        "        .Set(i, v) -> {
            .cells[i] = v
        }",
        "Grid.Set(1, 9)",
        "source.array-length",
    );
    check_age_fixed_model_field(
        "field-init-0",
        "[0]int",
        "[]",
        "N",
        "        .N -> {
            var n = .cells.len()
        }",
        "Grid.N()",
        "OK",
    );
    check_age_fixed_model_field(
        "event-whole-write-same-length",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells = [7, 8, 9]
        }",
        "Grid.Reset()",
        "OK",
    );
    check_age_fixed_model_field(
        "event-whole-write-short",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells = [7, 8]
        }",
        "Grid.Reset()",
        "source.array-length",
    );
    check_age_fixed_model_field(
        "event-grow-push",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells.push(4)
        }",
        "Grid.Reset()",
        "source.array-size",
    );
    check_age_fixed_model_field(
        "event-grow-insert",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells.insert(0, 4)
        }",
        "Grid.Reset()",
        "source.array-size",
    );
    check_age_fixed_model_field(
        "event-shrink-remove",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells.remove(0)
        }",
        "Grid.Reset()",
        "source.array-size",
    );
    check_age_fixed_model_field(
        "unrelated-foreign-handler-still-widget-runtime-handler",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells.mystery()
        }",
        "Grid.Reset()",
        "source.age.widget-runtime-handler",
    );
    check_age_fixed_model_field(
        "event-clear",
        "[3]int",
        "[1, 2, 3]",
        "Reset",
        "        .Reset -> {
            .cells.clear()
        }",
        "Grid.Reset()",
        "source.array-size",
    );
    check_age_fixed_model_field(
        "event-element-write",
        "[3]int",
        "[1, 2, 3]",
        "Set(int, int)",
        "        .Set(i, v) -> {
            .cells[i] = v
        }",
        "Grid.Set(1, 9)",
        "OK",
    );
    check_age_fixed_model_field(
        "len-stays-3",
        "[3]int",
        "[1, 2, 3]",
        "N",
        "        .N -> {
            var n = 0
            if .cells.len() == 3 {
                n = 1
            }
        }",
        "Grid.N()",
        "OK",
    );
    check_age_fixed_model_field(
        "dynamic-list-control",
        "[]int",
        "[]",
        "Reset",
        "        .Reset -> {
            .cells.push(4)
            .cells = [7, 8]
        }",
        "Grid.Reset()",
        "OK",
    );
    let failed = FAILED.with(|f| f.borrow().clone());
    assert!(failed.is_empty(), "{failed:#?}");
}
