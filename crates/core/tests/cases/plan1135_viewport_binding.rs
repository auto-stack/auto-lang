//! PLAN-1135（T-03 / AC-02）：`"widget:viewport"` 宿主绑定。
//!
//! 受检组件用它声明「把可见条目区间交给哪个 handler」。合同：
//! - 恰好一个绑定行、指向已声明的 handler、载荷是单个 `str`；
//! - handler 体由作者书写（与 `widget:context` 的固定两句不同）；
//! - 不满足时具名拒绝 `source.age.widget-viewport`，不静默忽略。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        id: id.into(),
        version: "1.0.0".into(),
        source: source.into(),
        provider: None,
    }
}

const ROOT: &str = r#"widget App {
    use { package: official from "components" }
    msg {}
    view {
        photo-grid {}
    }
}
"#;

fn compile(
    widget: &str,
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    let caps = [PACKAGES_CAPABILITY.to_string()];
    // The desktop bridge compiles the widget closure with runtime state.
    compile_age_package_widget_runtime(
        &[
            unit("app", "main", ROOT),
            unit("official", "photo_grid", widget),
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps,
    )
}

fn viewport_handlers(
    compiled: &ace_core::source::age_package::AgePackageCompilation,
) -> Vec<Option<String>> {
    compiled
        .widget_runtime
        .iter()
        .map(|runtime| runtime.viewport_handler.clone())
        .collect()
}

#[test]
fn plan1135_viewport_binding_names_a_str_handler() {
    let compiled = compile(
        r#"widget PhotoGrid {
    msg { Viewport(str) }
    model { var vp str = "" }
    bind {
        "widget:viewport" -> .Viewport
    }
    view {
        col (style: "overflow-auto") { text .vp {} }
    }
    on {
        .Viewport(payload str) -> { .vp = payload }
    }
}
"#,
    )
    .expect("a viewport binding to a str handler is accepted");
    // The root declares none; the child names its handler.
    let handlers = viewport_handlers(&compiled);
    assert_eq!(
        handlers.iter().filter(|handler| handler.is_none()).count(),
        handlers.len() - 1
    );
    assert!(
        handlers
            .iter()
            .any(|handler| handler.as_deref() == Some("Viewport")),
        "the child's viewport handler is exposed to the host: {handlers:?}"
    );
}

#[test]
fn plan1135_viewport_binding_keeps_its_named_refusals() {
    for (label, widget) in [
        (
            "a non-str payload",
            r#"widget PhotoGrid {
    msg { Viewport(int) }
    model { var n int = 0 }
    bind {
        "widget:viewport" -> .Viewport
    }
    view {
        col (style: "overflow-auto") { text "x" {} }
    }
    on {
        .Viewport(payload int) -> { .n = payload }
    }
}
"#,
        ),
        (
            "a handler that is not declared",
            r#"widget PhotoGrid {
    msg {}
    model { var vp str = "" }
    bind {
        "widget:viewport" -> .Viewport
    }
    view {
        col (style: "overflow-auto") { text .vp {} }
    }
}
"#,
        ),
        (
            "two binding rows",
            r#"widget PhotoGrid {
    msg { Viewport(str), Other(str) }
    model { var vp str = "" }
    bind {
        "widget:viewport" -> .Viewport
        "widget:viewport" -> .Other
    }
    view {
        col (style: "overflow-auto") { text .vp {} }
    }
    on {
        .Viewport(payload str) -> { .vp = payload }
        .Other(payload str) -> { .vp = payload }
    }
}
"#,
        ),
    ] {
        let errors = compile(widget)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert!(
            errors
                .iter()
                .any(|error| error.code == "source.age.widget-viewport"),
            "{label}: {errors:?}"
        );
    }
}

/// A widget without the binding is unaffected.
#[test]
fn plan1135_widgets_without_the_binding_expose_no_viewport_handler() {
    let compiled = compile(
        r#"widget PhotoGrid {
    msg {}
    model { var vp str = "" }
    view {
        col (style: "overflow-auto") { text .vp {} }
    }
}
"#,
    )
    .expect("an ordinary widget compiles");
    assert!(viewport_handlers(&compiled)
        .iter()
        .all(|handler| handler.is_none()));
}
