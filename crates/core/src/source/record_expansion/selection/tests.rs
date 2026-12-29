use super::super::Component;
use super::*;
use crate::source::ast::Item;
use crate::source::parser::parse_auto_program_for_instances;

fn records() -> Vec<TypeItem> {
    let text = r#"
type Beta {
    n int
    mut fn adjust(k int) void { self.n = self.n * k }
    fn measure() int { return self.n * 3 }
}
type Alpha {
    n int
    mut fn adjust(delta int) { self.n = self.n + delta }
    fn measure() int { return self.n + 2 }
}
type Shared {}
type LeftBase {}
type RightBase {}
"#;
    let (program, _, _) = parse_auto_program_for_instances(text).unwrap();
    program
        .items
        .into_iter()
        .map(|item| {
            let Item::Type(t) = item else {
                panic!("expected type")
            };
            t
        })
        .collect()
}

fn request(method: &str) -> MergeRule {
    let components = ["First", "Second", "Common", "L", "R"]
        .into_iter()
        .enumerate()
        .map(|(i, alias)| Component {
            input: alias.into(),
            priority: 0.0,
            replace: false,
            support: i >= 2,
            deps: vec![],
        })
        .collect();
    MergeRule {
        output: "result".into(),
        method: method.into(),
        components,
        span: Span {
            start: 117,
            end: 125,
        },
    }
}

fn inputs(types: &[TypeItem]) -> Vec<(&str, &TypeItem)> {
    types.iter().map(|t| (t.name.name.as_str(), t)).collect()
}

fn rejects(rule: &MergeRule, data: &[(&str, &TypeItem)], code: &str) {
    let err = select(rule, data).unwrap_err();
    assert_eq!(err.code, code);
    assert_eq!(err.span, rule.span);
}

#[test]
fn ordinary_writes_use_original_names_after_priority_and_reject_indistinguishable_order() {
    let types = records();
    let mut data = inputs(&types);
    let mut rule = request("adjust");
    // Alias order and input order are both the opposite of source-name order.
    let both = select(&rule, &data).unwrap();
    assert_eq!(both.len(), 2);
    assert!(std::ptr::eq(both[0].0, &types[1]));
    assert!(std::ptr::eq(both[1].0, &types[0]));
    rule.components[0].priority = -0.5;
    assert!(std::ptr::eq(select(&rule, &data).unwrap()[0].0, &types[0]));
    data[1].0 = "Beta";
    assert_eq!(select(&rule, &data).unwrap().len(), 2);
    rule.components[0].priority = 0.0;
    rejects(&rule, &data, "source.cte.ambiguous");
}

#[test]
fn higher_priority_can_defeat_replacement_but_replacement_defeats_dependency_count() {
    let types = records();
    let data = inputs(&types);
    let mut rule = request("adjust");
    rule.components[0].replace = true;
    rule.components[1].deps = vec!["Common".into()];
    let selected = select(&rule, &data).unwrap();
    assert_eq!(selected.len(), 1);
    assert!(std::ptr::eq(selected[0].0, &types[0]));
    rule.components[1].priority = 0.25;
    let selected = select(&rule, &data).unwrap();
    assert_eq!(selected.len(), 1);
    assert!(std::ptr::eq(selected[0].0, &types[1]));
}

#[test]
fn return_winner_uses_transitive_unique_dependencies_and_rejects_equal_maxima() {
    let types = records();
    let data = inputs(&types);
    let mut rule = request("measure");
    rule.components[3].deps = vec!["Common".into()];
    rule.components[4].deps = vec!["Common".into()];
    rule.components[0].deps = vec!["L".into(), "R".into()];
    rule.components[1].deps = vec!["L".into(), "Common".into()];
    // Both have two direct dependencies, but only First reaches three vertices.
    let selected = select(&rule, &data).unwrap();
    assert_eq!(selected.len(), 1);
    assert!(std::ptr::eq(selected[0].0, &types[0]));
    rule.components[1].deps.push("R".into());
    rejects(&rule, &data, "source.cte.ambiguous");
}

#[test]
fn graph_checks_cover_disconnected_support_components() {
    let types = records();
    let data = inputs(&types);
    let mut rule = request("adjust");
    rule.components[2].deps = vec!["Missing".into()];
    rejects(&rule, &data, "source.cte.component");
    rule.components[2].deps = vec!["L".into()];
    rule.components[3].deps = vec!["Common".into()];
    rejects(&rule, &data, "source.cte.cycle");
    rule.components[3].deps.clear();
    for c in &mut rule.components {
        c.support = true;
    }
    rejects(&rule, &data, "source.cte.component");
}

#[test]
fn losing_implementations_are_signature_checked_before_selection() {
    let mut types = records();
    let mut rule = request("adjust");
    rule.components[0].replace = true;
    rule.components[0].priority = 10.0;
    let duplicate = types[1].methods[0].clone();
    types[1].methods.push(duplicate);
    rejects(&rule, &inputs(&types), "source.cte.method");
    types[1].methods.pop();
    types[1].methods[0].params.clear();
    rejects(&rule, &inputs(&types), "source.cte.method");
}
