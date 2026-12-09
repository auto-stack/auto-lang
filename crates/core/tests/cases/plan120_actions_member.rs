//! PLAN-120（U06 041）永久回归：widget 的动作注册表 `actions { … }` 成员槽。
//!
//! 判据：两个 AGE 包编译入口都接受原样条目，并把条目体按原文交给宿主；
//! `handler` 指向不存在的 on 事件、重复 `id` 在源位置具名拒绝。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_widget_runtime, AgePackageCompilation};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const ACTIONS: &str = r#"    actions {
        action (id: "file.new", handler: .ActNew, title: "新建", shortcut: "Ctrl+N")
        action (id: "file.save", handler: .ActSave,
                enabled_if: ".store.tab_count > 0")
        toolbar {
            item (action: "file.save")
            sep
        }
    }
"#;
const BODY: &str = r#"    model { var tab_count int = 0 }
    msg { ActNew, ActSave }
    view { col { button (text: "Go") { onclick: .ActNew } } }
    on {
        .ActNew -> { .tab_count = .tab_count + 1 }
        .ActSave -> { .tab_count = 0 }
    }
}
"#;
fn app(actions: &str) -> String {
    format!("widget App {{
{actions}{BODY}")
}


fn compile(src: &str) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
    )
}

fn scenario_compile(src: &str) -> Result<AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>> {
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    ace_core::source::age_package::compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: src.into(),
            provider: None,
        }],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        &ComponentScenario { instances: 1, ops: Vec::new() },
    )
}

#[test]
fn p120_actions_member_is_admitted_with_its_authored_text() {
    let compiled = compile(&app(ACTIONS)).unwrap_or_else(|ds| panic!("actions must compile: {ds:?}"));
    let node = compiled.entry_node().expect("entry node");
    let actions: Vec<_> = node.members.iter().filter(|member| member.role == "actions").collect();
    assert_eq!(actions.len(), 1, "one actions member");
    let text = actions[0].text.as_deref().unwrap_or_default();
    assert!(text.contains("action (id: \"file.new\", handler: .ActNew"), "{text}");
    assert!(text.contains("toolbar {"), "{text}");
    assert!(text.contains("enabled_if: \".store.tab_count > 0\""), "{text}");
    let scoped = scenario_compile(&app(ACTIONS)).expect("scenario entry admits the same member");
    assert!(scoped.entry_node().unwrap().members.iter().any(|member| member.role == "actions"));
    // 条目不参与受检执行：注册表存在与否不改变节点。
    let without = compile(&app("")).unwrap();
    assert_eq!(node.name.name, without.entry_node().unwrap().name.name);
}

#[test]
fn p120_actions_reject_an_unknown_handler_at_its_source_position() {
    let src = app(ACTIONS).replace("handler: .ActSave", "handler: .ActMissing");
    let diagnostics = compile(&src).expect_err("unknown handler must be rejected");
    let diagnostic = diagnostics
        .iter()
        .find(|d| d.code == "source.age.action-handler")
        .unwrap_or_else(|| panic!("named rejection, got {diagnostics:?}"));
    assert!(diagnostic.message.contains(".ActMissing"), "{:?}", diagnostic.message);
    let snippet = &src[diagnostic.span.start..(diagnostic.span.end + 12).min(src.len())];
    assert!(snippet.starts_with("ActMissing") || snippet.contains("ActMissing"), "{snippet}");
}

#[test]
fn p120_actions_reject_a_duplicate_id() {
    let src = app(ACTIONS).replace("id: \"file.save\"", "id: \"file.new\"");
    let diagnostics = compile(&src).expect_err("duplicate id must be rejected");
    assert!(
        diagnostics.iter().any(|d| d.code == "source.age.action-duplicate"),
        "{diagnostics:?}"
    );
}

/// 空注册表与缺省等价：不影响消息与 handler。
#[test]
fn p120_empty_actions_member_changes_nothing() {
    let compiled = compile(&app("    actions {}
")).expect("empty actions block compiles");
    let node = compiled.entry_node().unwrap();
    assert!(node.members.iter().any(|member| member.role == "actions"));
    assert_eq!(node.handlers.len(), 2);
}


/// PLAN-120：带连字符的裸标签元素（`menubar-separator`）是元素，不是 `a - b`
/// 减法表达式；它没有标签、没有子项。
#[test]
fn p120_bare_hyphenated_tags_project_as_elements() {
    let src = app("").replace(
        "button (text: \"Go\") { onclick: .ActNew }",
        "menubar-separator
            menubar-item (title: \"Go\") { onclick: .ActNew }
            menubar-separator",
    );
    let compiled = compile(&src).unwrap_or_else(|ds| panic!("bare dashed tag must compile: {ds:?}"));
    let node = compiled.entry_node().unwrap();
    fn tags(items: &[ace_core::source::age_component::ComponentViewItem], out: &mut Vec<String>) {
        for item in items {
            if let ace_core::source::age_component::ComponentViewItem::Element(element) = item {
                out.push(element.tag.clone());
                tags(&element.items, out);
            }
        }
    }
    let mut found = Vec::new();
    tags(&node.view.tree, &mut found);
    assert_eq!(found, ["col", "menubar-separator", "menubar-item", "menubar-separator"]);
}
/// PLAN-120（V-06 第三反例）：`toolbar` 引用未声明过的 action id 必须在**源位置**
/// 具名拒绝——此前只在渲染面上屏 `ace.actions: unknown action …`。
#[test]
fn p120_actions_reject_an_unknown_toolbar_action_at_its_source_position() {
    let src = app(ACTIONS).replace("item (action: \"file.save\")", "item (action: \"file.nope\")");
    let diagnostics = compile(&src).expect_err("unknown toolbar action must be rejected");
    let diagnostic = diagnostics
        .iter()
        .find(|d| d.code == "source.age.action-toolbar")
        .unwrap_or_else(|| panic!("named rejection, got {diagnostics:?}"));
    assert!(diagnostic.message.contains("file.nope"), "{:?}", diagnostic.message);
    let at = diagnostic.span.start;
    assert_eq!(&src[at..at + "file.nope".len()], "file.nope", "the span points at the id");
}