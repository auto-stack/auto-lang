//! PLAN-1216 Wave 5m/5n/5o/5p/5s (`ace-av`) negative controls.
//! The positive cases live next to the implementation
//! (`age_package::live_session`, `component_event_sessions`); these controls
//! pin the contracts each wave had to keep:
//! - 5m: a `catch` body cannot read a binder the author did not declare;
//! - 5n: `break` / `continue` outside a handler loop stay rejected at bind time
//!   (`source.break-outside-loop` / `source.continue-outside-loop`);
//! - 5o: soft keywords (`ext`/`has`/`tag`) are admitted as names on
//!   `age-package` only — a hard keyword stays a syntax error, and a
//!   soft-named binding is a real typed local (type mismatches are rejected);
//! - 5p: `live_children` is enabled by a child widget only — a leaf view keeps it off
//!   (the positive case is the in-source
//!   `age_package::live_session` test
//!   `p1216_w5p_live_children_enabled_for_parameterized_child_widget`);
//! - 5s: `Str.contains` on the component event lane still requires text.

use ace_av::age_package::live_session::WidgetProgram;
use ace_av::component_event_sessions::ComponentEventSessionProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn compile(src: &str) -> Result<(), String> {
    let input = PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: src.into(),
        provider: None,
    };
    compile_age_package_widget_runtime(
        std::slice::from_ref(&input),
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .map(|_| ())
    .map_err(|errors| format!("{errors:?}"))
}

#[test]
fn plan1216_w5m_neg_catch_body_cannot_read_an_undeclared_binder() {
    let src = r#"
widget App {
    msg { Run }
    model {
        var out str = ""
    }
    on {
        .Run -> {
            try {
                let parsed = json.parse("{\"k\":\"ok\"}")
                .out = parsed.k
            } catch {
                .out = e
            }
        }
    }
    view { text .out {} }
}
"#;
    let errors = compile(src).expect_err("catch without a binder must not bind `e`");
    assert!(
        errors.contains("source.undefined") || errors.contains("source.syntax"),
        "expected an undefined-name or syntax rejection, got: {errors}"
    );
}

#[test]
fn plan1216_w5n_neg_break_and_continue_stay_rejected_outside_a_loop() {
    let src = r#"
widget App {
    msg { Run }
    model {
        var out int = 0
    }
    on {
        .Run -> {
            .out = 1
            break
        }
    }
    view { text .out.str() {} }
}
"#;
    let errors = compile(src).expect_err("break outside a loop must stay rejected");
    assert!(
        errors.contains("source.break-outside-loop"),
        "expected a break-outside-loop rejection, got: {errors}"
    );

    let src = src.replace("break", "continue");
    let errors = compile(&src).expect_err("continue outside a loop must stay rejected");
    assert!(
        errors.contains("source.continue-outside-loop"),
        "expected a continue-outside-loop rejection, got: {errors}"
    );
}

#[test]
fn plan1216_w5o_neg_hard_keyword_is_still_rejected_and_soft_names_are_typed() {
    let src = r#"
widget App {
    msg { Run(str) }
    model {
        var out str = ""
    }
    on {
        .Run(tag) -> {
            let ext str = "md"
            .out = tag + ext
        }
    }
    view { text .out {} }
}
"#;
    compile(src).expect("control: soft keywords are admitted as names on age-package");

    let errors = compile(&src.replace("let ext str", "let if str"))
        .expect_err("a hard keyword is not a name");
    assert!(
        errors.contains("source.syntax"),
        "expected a syntax rejection for `let if str`, got: {errors}"
    );

    let errors = compile(&src.replace(".out = tag + ext", "ext = 7"))
        .expect_err("a soft-named `str` local keeps its type");
    assert!(
        errors.contains("source.type-mismatch"),
        "expected a type-mismatch rejection for `ext = 7`, got: {errors}"
    );
}

#[test]
fn plan1216_w5p_neg_live_children_stay_off_without_a_child_widget() {
    let src = r#"
widget App {
    msg { Bump }
    model {
        var title str = "alpha"
    }
    on {
        .Bump -> {
            .title = "beta"
        }
    }
    view {
        text .title {}
    }
}
"#;
    let input = PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: src.into(),
        provider: None,
    };
    let compiled = compile_age_package_widget_runtime(
        std::slice::from_ref(&input),
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect("a leaf widget compiles");
    let program = WidgetProgram::prepare(&compiled, "app::main").expect("prepare");
    assert!(
        !program.has_live_children(),
        "a view without a child widget must not enable live_children"
    );
}

#[test]
fn plan1216_w5s_neg_component_event_contains_requires_text() {
    let src = r#"
node DesktopShell {
    model {
        var running str = ",notes,clock,"
        var item int = 0
        var hit bool = false
    }
    msg Msg { Check }
    on {
        .Check -> {
            if .running.contains(.item) {
                .hit = true
            }
        }
    }
}
"#;
    let errors = match ComponentEventSessionProgram::compile(src, "desktop", LegacyWidgetAlias::Reject)
    {
        Ok(_) => panic!("Str.contains on an int argument must be rejected"),
        Err(errors) => errors,
    };
    assert!(
        errors.contains("source.type-mismatch"),
        "expected a type-mismatch rejection, got: {errors}"
    );
}
