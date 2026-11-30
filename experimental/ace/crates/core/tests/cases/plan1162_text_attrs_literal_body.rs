//! PLAN-1162：`text (属性) { "<label>" }`——属性括号在前、标签字面量写在花括号
//! 体内的文本叶。
//!
//! 画廊首页 `index` 的两处文案（`auto-os/widgets-gallery/src/front/pages/index.at:27`、
//! `:30`）写的是
//!
//! ```text
//! text (style: "text-base md:text-lg …") {
//!     "A collection of beautifully designed, fully responsive components."
//! }
//! ```
//!
//! AGE view 的文本叶此前有六种形态（`text <inline>`、`text "<lit>" (属性)`、
//! `text { "<lit>" }`、`text (…) {}`、`text <expr> { props }`、裸 `text <expr>`），
//! 缺的正是「属性括号在前、恰好一个字面量在花括号体内」这一形：`--source` 的
//! 诊断落在 `expected \`spacer\` at the declared \`bare-tag\` slot`（花括号里的字面量
//! 不是 view item），包面路由则退化成 `expected \`fn\`, found \`widget\``。
//!
//! 新增 `age-text-attrs-literal-body` 臂（两 AGE 面），与 `text "<label>" (属性)`
//! 同义：标签投影为文本叶，括号内的属性行成为该叶的条目。
//!
//! 边界（负控）：花括号里只有那**一个**字面量时才成立；`text (a: "x") { "y" style: "…" }`
//! （字面量 + 属性行混写）不在本臂，仍具名拒。标签写在括号之前、或标签在花括号里
//! 而括号在前的既有形态不受影响。
use ace_core::source::age_component::{compile_age_component, ComponentScenario};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{
    parse_package_source_age, PackageModuleInput, PACKAGES_CAPABILITY,
};

fn widget(body: &str) -> String {
    format!(
        "widget Greeting {{\n\
        \x20   view {{\n\
        \x20       col (style: \"gap\") {{\n\
        {body}\
        \x20       }}\n\
        \x20   }}\n\
        }}\n"
    )
}

/// 本次新增的形状：属性括号在前、字面量在花括号体内。
const ATTRS_THEN_LITERAL: &str = "\x20           text (style: \"abc\") { \"hello\" }\n";
/// 既有的同义臂（对照）：字面量在前、属性括号在后。
const LITERAL_THEN_ATTRS: &str = "\x20           text \"hello\" (style: \"abc\")\n";
/// 既有的同义臂（对照）：只有花括号里的字面量。
const LITERAL_BODY_ONLY: &str = "\x20           text { \"hello\" }\n";
/// 负控：字面量与属性行混写在花括号里。
const LITERAL_PLUS_PROPS: &str =
    "\x20           text (style: \"abc\") { \"hello\" style: \"xyz\" }\n";

fn component(src: &str) -> Result<ace_core::source::age_component::ComponentCompilation, String> {
    compile_age_component(src, "component.at", LegacyWidgetAlias::Accept, &[]).map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

fn package(src: &str) -> Result<ace_core::source::age_package::AgePackageCompilation, String> {
    compile_age_package_with_scenario(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: src.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &vec![PACKAGES_CAPABILITY.to_string()],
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

fn package_parse(src: &str) -> Result<(), String> {
    parse_package_source_age(
        src,
        &vec![PACKAGES_CAPABILITY.to_string()],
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

#[test]
fn p1162_attrs_then_literal_body_compiles_on_both_age_faces() {
    let src = widget(ATTRS_THEN_LITERAL);
    component(&src).unwrap_or_else(|e| panic!("the component face must accept the leaf: {e}"));
    package(&src).unwrap_or_else(|e| panic!("the package face must accept the leaf: {e}"));
}

/// 同义性：新臂的发射与既有的 `text "<label>" (属性)` 臂**逐字节相同**——
/// 这比"能编译"更强，直接把「标签 + 属性项」两件事都锁在既有已接受语义上。
#[test]
fn p1162_attrs_then_literal_body_emits_the_sibling_arm() {
    let new_src = widget(ATTRS_THEN_LITERAL);
    let old_src = widget(LITERAL_THEN_ATTRS);

    let new_component = component(&new_src).expect("the new arm must compile");
    let old_component = component(&old_src).expect("the sibling arm must compile");
    assert_eq!(
        new_component.atom_text, old_component.atom_text,
        "the new arm must emit exactly what `text \"<label>\" (props)` emits (component face)"
    );

    let new_package = package(&new_src).expect("the new arm must compile on the package face");
    let old_package = package(&old_src).expect("the sibling arm must compile on the package face");
    assert_eq!(
        new_package.atom_text, old_package.atom_text,
        "the new arm must emit exactly what `text \"<label>\" (props)` emits (package face)"
    );
}

/// 显式锁一次标签与属性值本身，免得上面那条在两条臂**一起**退化时仍绿。
#[test]
fn p1162_attrs_then_literal_body_carries_the_label_and_its_props() {
    let compiled = package(&widget(ATTRS_THEN_LITERAL)).expect("the new arm must compile");
    assert!(
        compiled.atom_text.contains("text: \"hello\""),
        "the label must reach the emitted view:\n{}",
        &compiled.atom_text[compiled.atom_text.len().saturating_sub(1200)..]
    );
    assert!(
        compiled.atom_text.contains("text: \"abc\""),
        "the `style` value must reach the emitted view:\n{}",
        &compiled.atom_text[compiled.atom_text.len().saturating_sub(1200)..]
    );
}

#[test]
fn p1162_literal_plus_props_inside_the_braces_stays_refused() {
    let refused = component(&widget(LITERAL_PLUS_PROPS))
        .err()
        .expect("a literal plus property lines inside the braces must stay refused");
    assert!(
        refused.contains("source.syntax") || refused.contains("source.age"),
        "expected a named parse refusal, got {refused}"
    );
    let refused_pkg = package_parse(&widget(LITERAL_PLUS_PROPS))
        .err()
        .expect("the package face must refuse the mixed body as well");
    assert!(
        refused_pkg.contains("source.syntax") || refused_pkg.contains("source.age"),
        "expected a named parse refusal on the package face, got {refused_pkg}"
    );
}

#[test]
fn p1162_a_non_text_head_keeps_its_own_shape() {
    // 头名收窄（复审 F-1）：本臂只认 `age-text-head`（`text`）。同一个花括号体
    // 挂在别的标签上仍是既有行为——985 r41 实测 `span (…) { "hello" }` 两面皆红。
    // 若将来把 `name(of: "age-text-head")` 放宽成任意标签，本用例会红。
    let body = "\x20           span (style: \"abc\") { \"hello\" }\n";
    let refused = component(&widget(body))
        .err()
        .expect("a non-text head must stay unsupported on the component face");
    assert!(
        refused.contains("source."),
        "expected a named refusal, got {refused}"
    );
    let refused_pkg = package_parse(&widget(body))
        .err()
        .expect("a non-text head must stay unsupported on the package face");
    assert!(
        refused_pkg.contains("source."),
        "expected a named refusal on the package face, got {refused_pkg}"
    );
}

#[test]
fn p1162_the_two_sibling_text_arms_are_unchanged() {
    for (name, body) in [
        ("label-before-parens", LITERAL_THEN_ATTRS),
        ("literal-body-only", LITERAL_BODY_ONLY),
    ] {
        let src = widget(body);
        component(&src).unwrap_or_else(|e| panic!("{name}: component face must compile: {e}"));
        package(&src).unwrap_or_else(|e| panic!("{name}: package face must compile: {e}"));
    }
}
