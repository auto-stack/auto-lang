//! PLAN-1153（W1 AV 源码解析与包绑定）：011/018/026 真语料的最小复现与永久回归。
//!
//! 三条规则，每条一个正例加可区分的对照：
//! - 条件条目值的**嵌套条件**（011：`style: if a { … } else { if b { … } else { … } }`）
//!   在组件面投影为 `ExprKind::If` 操作数；
//! - legacy 中缀数值转换 `x as T`（018：`let whole int = x as int`）在包面解析，
//!   非数值目标词仍拒；
//! - computed 表达式**内部**对惰性 view-data 字段的读按原字面量内联（026：
//!   `computed { dbNodes => filter_tree(.dbNodesFull, .treeFilter) }`）。
//! `math.pow` 的执行证据在 ace-av 的 `plan1153_age_math_pow`。

use ace_core::source::age_component::{
    project_component_candidates, ComponentEntryValue, ComponentViewItem,
};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::ast::ExprKind;
use ace_core::source::packages::{
    parse_package_source_age, PackageModuleInput, PACKAGES_CAPABILITY,
};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

/// 视图里第一个 `style` 条目的值（深度优先）。
fn first_style(items: &[ComponentViewItem]) -> Option<ComponentEntryValue> {
    for item in items {
        match item {
            ComponentViewItem::Entry(entry) if entry.key == "style" => {
                return Some(entry.value.clone())
            }
            ComponentViewItem::Element(element) => {
                if let Some(value) = first_style(&element.items) {
                    return Some(value);
                }
            }
            ComponentViewItem::Cond(cond) => {
                if let Some(value) = first_style(&cond.then_items) {
                    return Some(value);
                }
                if let Some(value) = first_style(&cond.else_items) {
                    return Some(value);
                }
            }
            ComponentViewItem::Text(_)
            | ComponentViewItem::For(_)
            | ComponentViewItem::Entry(_) => {}
        }
    }
    None
}

const NESTED: &str = r#"widget App {
    model {
        var mode str = "basic"
        var dark bool = true
    }
    view {
        col {
            button "Basic" {
                onclick: .SetMode("basic")
                style: if .mode == "basic" {
                    "bold"
                } else {
                    if .dark {
                        "dark"
                    } else {
                        "light"
                    }
                }
            }
        }
    }
    msg { SetMode(str) }
    on { .SetMode(m str) -> { .mode = m } }
}
"#;

fn style_of(source: &str) -> ComponentEntryValue {
    let nodes = project_component_candidates(source).expect("the component source projects");
    first_style(&nodes[0].view.tree).expect("a style entry")
}

/// ①嵌套条件值：else 臂是 `ExprKind::If`，条件与末 else 保留源序。
#[test]
fn p1153_nested_conditional_value_projects_as_an_if_operand() {
    let ComponentEntryValue::If {
        else_value: els, ..
    } = style_of(NESTED)
    else {
        panic!("expected a conditional style value with an else arm");
    };
    let ExprKind::If {
        cond, then, els, ..
    } = &els.kind
    else {
        panic!("the else arm is a nested conditional, got {els:?}");
    };
    assert!(matches!(&cond.kind, ExprKind::Field { name, .. } if name.name == "dark"));
    assert!(matches!(&then.kind, ExprKind::StrLit(s) if s == "dark"));
    assert!(matches!(els.as_deref().map(|e| &e.kind), Some(ExprKind::StrLit(s)) if s == "light"));
}

/// ①对照：单层条件值不受影响——else 臂仍是普通字面量。
#[test]
fn p1153_single_conditional_value_keeps_its_literal_arm() {
    let source = NESTED.replace(
        "if .dark {\n                        \"dark\"\n                    } else {\n                        \"light\"\n                    }",
        "\"light\"",
    );
    let ComponentEntryValue::If {
        else_value: els, ..
    } = style_of(&source)
    else {
        panic!("expected a conditional style value with an else arm");
    };
    assert!(
        matches!(els.kind, ExprKind::StrLit(ref s) if s == "light"),
        "{els:?}"
    );
}

/// ①对照：then 臂同样接受嵌套条件。
#[test]
fn p1153_then_arm_accepts_a_nested_conditional() {
    let source = r#"widget App {
    model { var a bool = true }
    view {
        col {
            spacer {
                style: if .a { if .a { "x" } else { "y" } } else { "z" }
            }
        }
    }
}
"#;
    let ComponentEntryValue::If { then_value, .. } = style_of(source) else {
        panic!("expected a conditional style value");
    };
    assert!(
        matches!(&then_value.kind, ExprKind::If { .. }),
        "{then_value:?}"
    );
}

/// ③中缀数值转换：`x as int` 与括号操作数在包面解析。
#[test]
fn p1153_infix_numeric_cast_parses_in_the_package_face() {
    let source =
        "fn pct(x float) int {\n    let whole int = x as int\n    return (whole + 1) as int\n}\n";
    let scenario = ace_core::source::age_component::ComponentScenario {
        instances: 0,
        ops: Vec::new(),
    };
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &scenario,
        0,
    )
    .expect("the legacy infix cast parses like `.as(T)`");
}

/// ③对照：目标词不在数值组里仍是语法错误，且错误落在该词上。
#[test]
fn p1153_infix_cast_to_a_non_numeric_word_is_a_syntax_error() {
    let source = "fn pct(x float) str {\n    let whole int = x as labels\n    return \"\"\n}\n";
    let scenario = ace_core::source::age_component::ComponentScenario {
        instances: 0,
        ops: Vec::new(),
    };
    let err = parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &scenario,
        0,
    )
    .expect_err("only numeric type words follow the infix `as`");
    assert!(err[0].code == "source.syntax", "{err:?}");
}

fn compile_main(units: &[PackageModuleInput]) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package(units, "app::app", LegacyWidgetAlias::Accept, &caps()).map(|_| ())
}

/// 失败时把（码, 消息）列表放进 panic 文本。
fn or_report(result: Result<(), Vec<ace_core::atom_text::Diagnostic>>) {
    if let Err(ds) = result {
        let rows: Vec<_> = ds
            .iter()
            .map(|d| (d.code.to_string(), d.message.as_str()))
            .collect();
        panic!("{rows:?}");
    }
}

/// ④computed 实参里的 view-data 读：按原字面量内联，不再留下未绑定的 `self`。
#[test]
fn p1153_computed_argument_reads_of_view_data_are_inlined() {
    let app = r#"use util: pick

widget App {
    model {
        var rows List = [ { id: "a" }, { id: "b" } ]
        var kw str = ""
    }
    computed { picked => pick(.rows, .kw) }
    view { col { spacer {} } }
    on { .Init -> { .kw = "x" } }
}
"#;
    let util = "pub fn pick(a List, kw str) List {\n    return a\n}\n";
    or_report(compile_main(&[
        unit("app", "app", app),
        unit("app", "util", util),
    ]));
}

/// ⑤view-data 字面量循环体：循环体按惰性游走、不带循环作用域；体内引用循环下标/值的
/// 属性（026 的 `for i, r in … { table-row (key: "ar-" + i) { … } }`）不能再当普通检查
/// 压入——此前整包以 `no local named i` 拒。对照：循环外的同形 `key` 仍被检查。
#[test]
fn p1153_view_data_loop_body_referencing_loop_names_compiles() {
    let app = r#"widget App {
    model {
        var rows List = [ { id: "a" }, { id: "b" } ]
    }
    view {
        col {
            for i, r in .rows {
                row (key: "k-" + i) {
                    text "x" {}
                }
            }
        }
    }
    msg { Init }
    on { .Init -> {} }
}
"#;
    or_report(compile_main(&[unit("app", "app", app)]));
}

/// ⑥惰性循环体里元素的 label、以及嵌在调用里的 view-data 读（026 的
/// `f"${.schemaColumns.len()} Columns"`）：此前都以 `no local named` 拒。
#[test]
fn p1153_inert_labels_and_nested_view_data_reads_compile() {
    let app = r#"widget App {
    model {
        var rows List = [ { id: "a" }, { id: "b" } ]
        var count int = 0
    }
    view {
        col {
            for i, r in .rows {
                text r.id { style: "s" }
            }
            badge (text: .count) {}
        }
    }
    msg { Init }
    on { .Init -> {} }
}
"#;
    or_report(compile_main(&[unit("app", "app", app)]));
}

/// ⑦handler 读一个 computed，而该 computed 自己读 view-data。行为由 ⑨ 的包面 view-data 读
/// 改写承担：单独去掉那次内联 computed 的改动后本例仍通过，所以这里不再有针对它的实现。
#[test]
fn p1153_handler_reading_a_view_data_computed_binds() {
    let app = r#"use util: pick

widget App {
    model {
        var rows List = [ { id: "a" }, { id: "b" } ]
        var kw str = ""
    }
    computed { active => pick(.rows, .kw) }
    view { col { spacer {} } }
    msg { Init, Reorder }
    on {
        .Init -> {}
        .Reorder -> {
            var n int = .active.len()
        }
    }
}
"#;
    let util = "pub fn pick(a List, kw str) List {\n    return a\n}\n";
    or_report(compile_main(&[
        unit("app", "app", app),
        unit("app", "util", util),
    ]));
}

/// ⑨包面 handler 里**非待定面**的 view-data 读（026 的 `filter_tree(.dbNodesFull, kw)`、
/// `.rows.len()`）解析到按需物化的局部。PLAN-105 冻结的两条待定面保持具名拒绝：
/// 迭代 `for r in .rows` 与下标 `.rows[0]`。
#[test]
fn p1153_package_handlers_bind_view_data_reads_outside_the_pending_surfaces() {
    let head = r#"use util: pick

widget App {
    model {
        var rows = [1, 2]
        var n int = 0
    }
    view { col { spacer {} } }
    msg { Init, Go }
    on {
        .Init -> {}
        .Go -> {
"#;
    let tail = "        }
    }
}
";
    let util = "pub fn pick(a List, kw int) List {
    return a
}
";
    let compile = |body: &str| {
        compile_main(&[
            unit(
                "app",
                "app",
                &format!(
                    "{head}            {body}
{tail}"
                ),
            ),
            unit("app", "util", util),
        ])
    };
    for body in [
        "var m int = .rows.len()
            .n = m",
        ".n = pick(.rows, .n).len()",
    ] {
        or_report(compile(body));
    }
    for body in [
        "for r in .rows {
                .n = 1
            }",
        ".n = .rows[0]",
    ] {
        let err = compile(body)
            .expect_err("iteration and indexing of a view-data list stay named pending surfaces");
        assert!(err.iter().any(|d| d.code.starts_with("source.")), "{err:?}");
    }
}

/// PLAN-1190 (026): untyped object-row list fields that are mutated or iterated
/// in package handlers promote from inert `view_data` into mutable `List` model fields.
#[test]
fn p1190_mutable_view_data_object_lists_materialize_and_iterate() {
    let app = r#"use util: copy_rows

widget App {
    model {
        var n int = 0
        initial List = []
        customers = [
            { id: 1, col1: "Alfreds", col2: "México D.F." },
            { id: 2, col1: "Bon app'", col2: "Marseille" }
        ]
        products = [
            { id: 10, col1: "Chai" }
        ]
        rows = []
    }
    view { col { spacer {} } }
    msg { Init, Add, Reset }
    on {
        .Init -> {
            .initial = copy_rows(.customers)
            for r in .customers {
                if r.id >= .n { .n = r.id + 1 }
            }
            for p in .products {
                .rows.push({ id: p.id, name: p.col1 })
            }
        }
        .Add -> {
            .customers.push({ id: .n, col1: "New", col2: "Berlin" })
            .n = .n + 1
        }
        .Reset -> {
            .customers = copy_rows(.initial)
        }
    }
}
"#;
    let util = r#"pub fn copy_rows(src List) List {
    var out List = []
    for r in src {
        out.push(r)
    }
    return out
}
"#;
    or_report(compile_main(&[
        unit("app", "app", app),
        unit("app", "util", util),
    ]));
}
