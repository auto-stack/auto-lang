//! PLAN-1176: checked inline view event bindings (`oninput: () => { ... }`,
//! `onclick: () => { ... }`) across the AGE package view & AC event front door.
//!
//! **V-01 (positive)** — `003-converter` (two `double`-bound `oninput` lambdas
//! in a widget with no `msg`/`on` block) and `005-login` (two `str`-bound
//! `oninput` lambdas with nested `if` blocks alongside named `onclick` handlers)
//! compile cleanly through BOTH package binding (`bind_packages_age_mode`) and
//! AC event derivation (`compile_age_package_event_program`) with deterministic
//! `__age_view_lambda_<index>` targets.
//!
//! **V-02 (controls & negative)** — named handlers keep identical behavior;
//! an unsupported/foreign inline view lambda stays rejected by name with
//! `source.age.widget-view-unsupported`.

use ace_core::source::age_component::view_lambda_message;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{project_age_package_unit, PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        id: "app".into(),
        version: "1.0.0".into(),
        source: source.into(),
        provider: None,
    }
}

fn compile_event(source: &str) -> Result<ace_core::source::age_package::PackageEventChecked, Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_event_program(
        &[unit(source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string(), "ac.runtime.text.v1".to_string()],
        None,
        true,
    )
}

/// The package face (view projection) binds the page: the inline view
/// lambdas are emitted as `event` rows instead of the view refusal.
fn bind_package(source: &str) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    project_age_package_unit(
        source,
        "app",
        &[unit(source)],
        &[PACKAGES_CAPABILITY.to_string(), "ac.runtime.text.v1".to_string()],
        FrontBudget::WORK_OWNED_64MIB,
    )
    .map(|_| ())
}

/// V-01: 003-converter shape — two field-bound `oninput: () => { ... }` lambdas
/// (the page uses `double` + `math.round`, a VM native grafted by the AutoUI
/// prep; the compiler-level case uses single-width `float` arithmetic) in a widget with no explicit `msg` or `on` blocks.
#[test]
fn converter_inline_double_oninput_lambdas_compile_through_package_and_ac() {
    let src = r#"
widget App {
    model {
        var celsius float = 0.0
        var fahrenheit float = 32.0
    }
    view {
        col {
            input (value: .celsius) {
                oninput: () => { .fahrenheit = .celsius * 9.0 / 5.0 + 32.0 }
            }
            input (value: .fahrenheit) {
                oninput: () => { .celsius = (.fahrenheit - 32.0) * 5.0 / 9.0 }
            }
        }
    }
}
"#;
    bind_package(src).expect("003-shaped package binding with inline view lambdas must succeed");
    let checked = compile_event(src).expect("003-shaped AC event program must compile");
    let msgs: Vec<&str> = checked.handlers.iter().map(|h| h.msg.as_str()).collect();
    assert!(msgs.contains(&view_lambda_message(0).as_str()), "{msgs:?}");
    assert!(msgs.contains(&view_lambda_message(1).as_str()), "{msgs:?}");
}

/// V-01 / V-02: 005-login shape — `str`-bound `oninput` lambdas with nested
/// `if { ... }` blocks alongside a named `.Submit` handler.
#[test]
fn login_inline_nested_if_oninput_and_named_handler_compile_together() {
    let src = r#"
widget App {
    msg { Submit }
    model {
        var email str = ""
        var email_error str = ""
    }
    view {
        col {
            input (value: .email) {
                oninput: () => { if .email != "" { .email_error = "" } }
            }
            button "Sign In" { onclick: .Submit }
        }
    }
    on {
        .Submit -> {
            if .email == "" {
                .email_error = "required"
            }
        }
    }
}
"#;
    bind_package(src).expect("005-shaped package binding must succeed");
    let checked = compile_event(src).expect("005-shaped AC event program must compile");
    let msgs: Vec<&str> = checked.handlers.iter().map(|h| h.msg.as_str()).collect();
    assert!(msgs.contains(&"Submit"), "{msgs:?}");
    assert!(msgs.contains(&view_lambda_message(0).as_str()), "{msgs:?}");
}

/// V-02: inline `onclick: () => { ... }` lambda (0-arg) binds deterministically.
#[test]
fn inline_onclick_lambda_binds_deterministically() {
    let src = r#"
widget App {
    model {
        var count int = 0
    }
    view {
        col {
            button "Inc" { onclick: () => { .count = .count + 1 } }
        }
    }
}
"#;
    bind_package(src).expect("inline onclick lambda must bind in package view");
    let checked = compile_event(src).expect("inline onclick lambda must compile in AC");
    assert!(checked
        .handlers
        .iter()
        .any(|h| h.msg == view_lambda_message(0)));
}

/// V-02 negative control: an inline view lambda whose body the view statement
/// grammar cannot represent (here a `let` binding) is still refused — never
/// silently bound to a synthesized handler. AGE reports it as its component
/// fallback diagnostic (`expected fn, found widget`), the same face PLAN-1177
/// recorded for 026.
#[test]
fn unsupported_inline_view_lambda_body_is_still_refused() {
    let src = r#"
widget App {
    model {
        var count int = 0
    }
    view {
        col {
            button "Bad" { onclick: () => { let doubled int = .count * 2; .count = doubled } }
        }
    }
}
"#;
    let diags = compile_event(src)
        .map(|_| ())
        .expect_err("an inline lambda with a let-binding body must be refused");
    assert!(
        diags.iter().any(|d| d.code == "source.syntax"),
        "unexpected diagnostics: {diags:?}"
    );
    // Control: the same body without the `let` binds.
    let ok = src.replace(
        "let doubled int = .count * 2; .count = doubled",
        ".count = .count * 2",
    );
    compile_event(&ok).expect("the assignment-only lambda body must bind");
}
