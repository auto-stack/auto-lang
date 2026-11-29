//! PLAN-1156（029 整页受检装载）：包面上依次挡住原 `029-photo-gallery` 的四道源码/
//! 验证门，各带一例正控与具名反控。
//!
//! 1. 顶层普通 `fn` 体内的 `try { … } catch { … }`（029 的
//!    `photo_gallery_saved_favorites`）——`age-package` 裁剪此前不含 `try-stmt`，
//!    报被掩盖的 `source.syntax: expected statement, found `try``。
//! 2. 记录字面量里的非 ASCII 文案（`tabs.push({id: "all", label: "全部", children: []})`）
//!    在包面本就通过——D-1135-12 的真因是宿主把 `: []` 当作参数表信号后错位改写
//!    （auto-ui `rewrite_package_list_params`），不是语言面。
//! 3. 包控件属性的条件值（`records: if .win_view { .store.records } else { .gal_records }`）
//!    ——此前只收普通表达式，报 `source.age.widget-prop-value`。
//! 4. 布尔模型字段直接传给控件的 `disabled`（`disabled: .locked`，D-1135-14）——
//!    只读槽的按值标量读此前一律包成 `OwnedClone`，verify 以
//!    `owned clone requires the same owned source and result type` 拒绝。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_widget_runtime, AgePackageCompilation};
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

type Compiled = Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>>;

/// The desktop bridge compiles the widget closure with runtime state.
fn compile(widget: &str) -> Compiled {
    compile_age_package_widget_runtime(
        &[
            unit("app", "main", include_str!("plan1156_root.at")),
            unit("official", "child", widget),
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

fn one_page(source: &str) -> Compiled {
    compile_age_package_widget_runtime(
        &[unit("app", "main", source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

fn first(err: Vec<ace_core::atom_text::Diagnostic>) -> ace_core::atom_text::Diagnostic {
    err.into_iter().next().expect("at least one diagnostic")
}

const CHILD: &str = r#"widget Child (count: int = 0, title: str = "") {
    model { var seen bool = false }
    view { text .title {} }
    on { .Ping -> { .seen = true } }
}
"#;

/// ① 包面顶层普通函数的 try/catch 通过；缺 `catch` 的残缺形仍按实际位置具名拒绝。
#[test]
fn p1156_package_plain_fn_try_catch_compiles_and_a_dangling_try_is_named() {
    let good = "\nfn guard(value str) bool {\n    var ok bool = false\n    try {\n        json.parse(value)\n        ok = true\n    } catch {\n        ok = false\n    }\n    return ok\n}\n\nwidget App {\n    model { var title str = \"sunny\" }\n    view { text .title {} }\n}\n";
    one_page(good).expect("a plain function may catch on the package face");

    let dangling = "\nfn guard(value str) bool {\n    var ok bool = false\n    try {\n        json.parse(value)\n    }\n    return ok\n}\n\nwidget App {\n    model { var title str = \"sunny\" }\n    view { text .title {} }\n}\n";
    let err = first(one_page(dangling).expect_err("try without catch is not a statement"));
    assert_eq!(err.code, "source.syntax", "{err:?}");
    assert_eq!(err.span.start, 56, "{err:?}");
}

/// ② 记录字面量里的中文 / emoji 文案原样通过；同形的 ASCII 版结果相同。
#[test]
fn p1156_record_literal_keeps_its_unicode_text() {
    let page = |labels: &str| {
        format!(
            "\nwidget App {{\n    msg {{ T }}\n    model {{\n        var gal_folders List = []\n    }}\n    view {{ col {{}} }}\n    on {{\n        .T -> {{\n            var tabs List = []\n            tabs.push({{id: \"all\", label: \"{labels}\", children: []}})\n            .gal_folders = tabs\n        }}\n    }}\n}}\n"
        )
    };
    for labels in ["全部", "❤ 收藏", "All"] {
        one_page(&page(labels)).unwrap_or_else(|ds| panic!("{labels:?} must compile: {ds:?}"));
    }
    // A record with a broken field list is still refused.
    let broken = page("全部").replace("children: []})", "children: [)");
    let line_start = broken.rfind("children").expect("the broken list");
    let err = first(one_page(&broken).expect_err("unterminated list literal"));
    // It is refused, but not at its own place: a broken value inside a widget
    // block still surfaces as the package face's generic error (span 1..7),
    // the same mask D-1135-12 sat behind. Known limit (PLAN-1156 review).
    assert_eq!(err.code, "source.syntax", "{err:?}");
    assert_eq!((err.span.start, err.span.end), (1, 7), "{err:?}");
    assert!(line_start > 7);
}

/// ③ 包控件属性的条件值（int 与 str 两臂）走运行态装载；`for` 内的条件值具名拒绝。
#[test]
fn p1156_conditional_widget_property_compiles() {
    compile(CHILD).expect("conditional widget properties compile on the package face");

    let looped = "\nwidget App {\n    use { package: official from \"components\" }\n    msg { Ping }\n    model {\n        var flag bool = false\n        var rows List = []\n    }\n    view {\n        for r in .rows {\n            Child (count: if .flag { 1 } else { 2 }, title: \"t\") { onclick: .Ping }\n        }\n    }\n}\n";
    let err = first(
        compile_age_package_widget_runtime(
            &[
                unit("app", "main", looped),
                unit("official", "child", CHILD),
            ],
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.to_string()],
        )
        .expect_err("a conditional value has no loop-scoped tail"),
    );
    assert_eq!(err.code, "source.age.widget-prop-value", "{err:?}");
    assert!(
        err.message.contains("inside a `for` loop"),
        "{}",
        err.message
    );
}

/// ④ 布尔模型字段直接传给 `disabled`：通过，且不再是 `owned clone` 拒绝。
#[test]
fn p1156_bool_field_feeds_a_disabled_control_directly() {
    let child = r#"widget Child (locked: bool = false) {
    model { var draft str = "" }
    view {
        input {
            value: .draft
            disabled: .locked
        }
    }
}
"#;
    compile(child).expect("a bool field is a by-value read, not an owned clone");
}

/// ⑤ A conditional property whose arm is itself conditional (029's `itemCount`:
/// `if .win_view { if .store.page_len > 0 { … } else { -1 } } else { -1 }`):
/// every arm is a return of its own; the expression form of `if` is not lowered.
#[test]
fn p1156_conditional_widget_property_with_a_conditional_arm() {
    let root = "\nwidget App {\n    use { package: official from \"components\" }\n    msg {}\n    model {\n        var flag bool = false\n        var inner bool = false\n        var left str = \"a\"\n        var right str = \"b\"\n    }\n    view {\n        Child (\n            count: if .flag { if .inner { .left.len() } else { -1 } } else { 0 },\n            title: if .flag { if .inner { .left } else { \"none\" } } else { .right }\n        ) {}\n    }\n}\n";
    let compiled = compile_age_package_widget_runtime(
        &[unit("app", "main", root), unit("official", "child", CHILD)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
    .expect("a conditional arm inside a conditional property compiles");
    // Both conditional properties produced an evaluator, and no evaluator
    // returns the expression form of `if`: every arm is a return of its own.
    fn returns_conditional(stmts: &[ace_core::source::ast::Stmt]) -> bool {
        use ace_core::source::ast::{ExprKind, Stmt};
        stmts.iter().any(|stmt| match stmt {
            Stmt::Return { value, .. } => matches!(value.kind, ExprKind::If { .. }),
            Stmt::If { then, els, .. } => {
                returns_conditional(&then.stmts)
                    || els.as_ref().is_some_and(|b| returns_conditional(&b.stmts))
            }
            _ => false,
        })
    }
    let mut evaluators = Vec::new();
    for unit in compiled.bound.units.values() {
        for item in &unit.program.items {
            if let ace_core::source::ast::Item::Fn(function) = item {
                if function.name.name.contains("prop_value") {
                    assert!(
                        !returns_conditional(&function.body.stmts),
                        "{} returns an `if` expression: {:?}",
                        function.name.name,
                        function.body.stmts
                    );
                    evaluators.push(function.name.name.clone());
                }
            }
        }
    }
    // A static and a live evaluator for each of the two conditional properties.
    assert_eq!(evaluators.len(), 4, "{evaluators:?}");
}
