//! PLAN-116（U05 020 真语料）：`text { "<label>" }`——标签字面量写在花括号里的
//! 文本叶简写。
//!
//! 020 `app.at` 的 mini 视图里四个按钮的图标文案写的是
//!
//! ```text
//! button (onclick: .PrevTrack) {
//!     text { "⏮" }
//!     style: "h-8 w-10 px-0 text-muted-foreground text-sm"
//! }
//! ```
//!
//! 视图文法此前有五种 `text` 形态（`text: x` 行、`text "x" (…)`、`text [expr] { }`、
//! `text <expr> { props }`、裸 `text <expr>`），没有这一种：`age-text-item` 要求花括号
//! 体为空，其余各臂都要求标签在花括号之前，于是整个 `widget` 项在 `widget` 处回退。
//! 新增 `age-text-literal-body` 臂（两 AGE 面），与 `text "<label>" { }` 同义：标签
//! 投影为文本叶，属性体为空。
//!
//! 边界（负控）：花括号里只有字面量、别无其它时才成立；`text { "x" style: "…" }`
//! （字面量 + 属性行）不在本臂，仍具名拒。标签写在花括号之前的既有形态不受影响。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{parse_package_source_age, PackageModuleInput, PACKAGES_CAPABILITY};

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

fn parse(source: &str) -> Result<(), String> {
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
    .map(|_| ())
    .map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

/// 入口 live 根、1 实例——视图发射只在该场景下运行。
fn compile_live(
    source: &str,
) -> Result<ace_core::source::age_package::AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &[input(source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
    .map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

fn widget(body_item: &str) -> String {
    format!(
        "widget Deck {{\n\
        \x20   msg {{ Prev }}\n\
        \x20   model {{ var n int = 0 }}\n\
        \x20   view {{\n\
        \x20       col {{\n\
        \x20           button (onclick: .Prev) {{\n\
        {body_item}\
        \x20               style: \"h-8 w-10\"\n\
        \x20           }}\n\
        \x20       }}\n\
        \x20   }}\n\
        \x20   on {{ .Prev -> {{ .n = 1 }} }}\n\
        }}\n"
    )
}

const LITERAL_BODY: &str = "\x20               text { \"⏮\" }\n";

#[test]
fn p116_text_literal_body_parses() {
    parse(&widget(LITERAL_BODY)).unwrap_or_else(|e| panic!("the shorthand text leaf must parse: {e}"));
}

#[test]
fn p116_text_literal_body_emits_the_label() {
    let compiled = compile_live(&widget(LITERAL_BODY))
        .unwrap_or_else(|e| panic!("the shorthand text leaf must compile: {e}"));
    // 与 `text "⏮" { }` 同义：发射的视图带一个文本格，内容是该字面量。
    assert!(
        compiled.atom_text.contains("text: \"⏮\""),
        "the shorthand label must reach the emitted view:\n{}",
        &compiled.atom_text[compiled.atom_text.len().saturating_sub(1500)..]
    );
}

#[test]
fn p116_text_literal_body_with_props_stays_refused() {
    // 负控：花括号里除字面量外还有属性行时不在本臂（语料无此形）。
    let refused = parse(&widget("\x20               text { \"⏮\" style: \"x\" }\n"))
        .err()
        .expect("a literal plus props inside the braces must stay refused");
    assert!(
        refused.contains("source.syntax"),
        "expected the parser refusal, got {refused}"
    );
}

#[test]
fn p116_text_label_before_the_brace_is_unchanged() {
    // 对照：标签写在花括号之前的既有形态照常解析并发射同一文本格。
    let compiled = compile_live(&widget("\x20               text \"⏮\" { }\n"))
        .unwrap_or_else(|e| panic!("the label-before-brace text leaf must keep compiling: {e}"));
    assert!(compiled.atom_text.contains("text: \"⏮\""), "{}", compiled.atom_text);
}
