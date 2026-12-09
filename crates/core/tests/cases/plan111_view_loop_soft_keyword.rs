//! PLAN-111（023 真语料）：AGE view 循环值名的软关键字 `tag` 拼写。
//!
//! `tag` 是软关键字 token；023 首页用 `for tag in .tags` 绑定循环值，并以
//! `button tag { onclick: .SetTag(tag) }` 渲染标签按钮。文法开口后投影必须
//! 原样带出值名与标签表达式（不吞、不改名）；语句关键字仍不许当值名。
use ace_core::source::age_component::{
    project_component_candidates, ComponentNode, ComponentViewItem,
};
use ace_core::source::ast::ExprKind;

const HOME: &str = "widget Home {
    msg { SetTag(str) }
    model { var tags []str = [\"React\"] }
    view {
        for tag in .tags {
            button tag {
                onclick: .SetTag(tag)
            }
        }
    }
}
";

fn project(source: &str) -> ComponentNode {
    let nodes = project_component_candidates(source).expect("project ok");
    nodes.into_iter().next().expect("one node")
}

#[test]
fn plan111_a_view_loop_value_may_be_spelled_tag() {
    let node = project(HOME);
    let [ComponentViewItem::For(loop_)] = node.view.tree.as_slice() else {
        panic!("expected one view loop, got {:?}", node.view.tree);
    };
    assert_eq!(loop_.value, "tag", "the loop keeps the authored value name");
    let [ComponentViewItem::Element(button)] = loop_.items.as_slice() else {
        panic!("expected one button inside the loop, got {:?}", loop_.items);
    };
    assert_eq!(button.tag, "button");
    let label = button.label.as_ref().expect("the button carries a label");
    assert!(
        matches!(&label.kind, ExprKind::Var(name) if name.name == "tag"),
        "the label stays the loop binding, got {:?}",
        label.kind
    );
}

/// 反例：放行只到软关键字 `tag`——语句关键字仍然不能当循环值名。
#[test]
fn plan111_a_hard_keyword_still_cannot_name_a_view_loop_value() {
    let source = HOME.replace("for tag in", "for return in");
    let error = project_component_candidates(&source).expect_err("a hard keyword is refused");
    assert!(!error.is_empty(), "the refusal carries a diagnostic");
}
