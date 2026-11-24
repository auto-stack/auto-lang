//! PLAN-116（U05 020 真语料）：AGE handler 体**裸** `return` 早退的最小闭合集回归。
//!
//! 正例来自真实组件准入墙的最小复现：`020-music-player` 的
//! `.SelectIndex(idx int) -> { if .item_count == 0 { return } … }` 守卫臂——
//! 条件成立时"本回调不再往下走"。
//!
//! Values remain invalid in a handler. Loop and try exits use the checked
//! handler exit semantics shared with PLAN-122.
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn compile(
    source: &str,
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package(
        &[input(source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
}

fn widget_with_handler(handler: &str) -> String {
    format!(
        "widget W {{\n\
         \x20   msg {{ Go }}\n\
         \x20   model {{ var n int = 0 }}\n\
         \x20   view {{ text \"x\" {{}} }}\n\
         \x20   on {{\n\
         \x20       .Go -> {{\n\
         {handler}\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n"
    )
}

#[test]
fn p116_bare_return_in_guard_branch_compiles() {
    // 020 `.SelectIndex` 真语料形：守卫臂 `if <cond> { return }`，其后仍有语句。
    let source = widget_with_handler(
        "            if .n == 0 {\n\
         \x20               return\n\
         \x20           }\n\
         \x20           .n = 1",
    );
    let compiled = compile(&source).expect("bare `return` in a guard branch compiles");
    assert_eq!(compiled.description.components.len(), 1);
}

#[test]
fn p116_bare_return_at_handler_top_level_compiles() {
    // 顶层早退：其后的同层语句是死代码，不得因此拒载。
    let source = widget_with_handler(
        "            return\n\
         \x20           .n = 1",
    );
    let compiled = compile(&source).expect("top-level bare `return` compiles");
    assert_eq!(compiled.description.components.len(), 1);
}

#[test]
fn p116_return_with_value_stays_refused() {
    // Handlers have no result value.
    let source = widget_with_handler(
        "            if .n == 0 {\n\
         \x20               return 1\n\
         \x20           }",
    );
    let refused = compile(&source).expect_err("`return <expr>` must stay refused");
    assert!(
        refused.iter().any(|d| d.code == "source.age.handler-return-value"),
        "expected a handler return value diagnostic, got {:?}",
        refused.iter().map(|d| d.code.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn p116_return_inside_loop_body_compiles() {
    let source = widget_with_handler(
        "            while .n == 0 {
                return
            }",
    );
    compile(&source).expect("bare return in a loop exits the current handler");
}

#[test]
fn p116_return_inside_try_body_compiles() {
    let source = widget_with_handler(
        "            try {
                return
            } catch {
                .n = 2
            }",
    );
    compile(&source).expect("bare return in a try body exits the current handler");
}

#[test]
fn p116_store_handler_bare_return_parses_as_a_unit() {
    // 020 `player_store.at` 的真语料形：store 单元的 handler 里也是 `if { return }`。
    // 语法面必须整项通过（此前整项在 `store` 关键字处回退为 `expected fn`）。
    let source = "store S {\n\
        \x20   model {\n\
        \x20       var item_count int = 0\n\
        \x20   }\n\
        \x20   on {\n\
        \x20       .SelectIndex(idx int) -> {\n\
        \x20           if .item_count == 0 {\n\
        \x20               return\n\
        \x20           }\n\
        \x20           .item_count = idx\n\
        \x20       }\n\
        \x20   }\n\
        }\n";
    let parsed = ace_core::source::packages::parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    );
    parsed.expect("a store unit carrying a bare `return` parses");
}
