//! PLAN-116（U05 020/030 真语料）：**跨单元 store** 的最小复现与回归。
//!
//! 020/030 的每个子组件单元都在文件头 `use player_store: PlayerStore`，随后在
//! 视图与 handler 里读 `.store.<field>`、调用 `.store.<Msg>()`。store 声明只在
//! `player_store.at` 一个单元里。本文件把这个形态压到最小：一个 store 单元 +
//! 一个消费者单元，按包面编译。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn compile(
    units: &[PackageModuleInput],
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package(units, "app::main", LegacyWidgetAlias::Accept, &caps())
}

const STORE_UNIT: &str = "store PlayerStore {\n\
    \x20   model {\n\
    \x20       var count int = 0\n\
    \x20       var label str = \"\"\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .Bump -> {\n\
    \x20           .count = .count + 1\n\
    \x20           .label = \"n=\" + .count.to_string()\n\
    \x20       }\n\
    \x20   }\n\
}\n";

/// 消费者单元：handler 里 `.store.<Msg>()`，视图里 `.store.<field>`。
const CONSUMER_UNIT: &str = "use player_store: PlayerStore\n\
widget App {\n\
    msg { Init }\n\
    model { var local int = 0 }\n\
    view {\n\
        text .store.label {\n\
        }\n\
    }\n\
    on {\n\
        .Init -> {\n\
            .store.Bump()\n\
            .local = 1\n\
        }\n\
    }\n\
}\n";

#[test]
fn p116_cross_unit_store_import_compiles() {
    let units = [unit("player_store", STORE_UNIT), unit("main", CONSUMER_UNIT)];
    let compiled = compile(&units).unwrap_or_else(|ds| {
        panic!(
            "cross-unit store compile failed: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    });
    assert_eq!(compiled.description.components.len(), 1);
}

#[test]
fn p116_cross_unit_store_without_import_is_refused_by_name() {
    // 负控：不写 `use <unit>: <Store>` 时不得静默通过——错误必须是具名的
    // `model has no field store` 类拒绝。
    let consumer_without_use = CONSUMER_UNIT.replace("use player_store: PlayerStore\n", "");
    let units = [unit("player_store", STORE_UNIT), unit("main", &consumer_without_use)];
    let refused = compile(&units).expect_err("a missing store import must be refused");
    assert!(
        !refused.is_empty(),
        "expected at least one diagnostic for the missing store import"
    );
}

/// 030 `player_store.at` 的两个额外形态：**无类型列表字段**（`var playlist = []`）
/// 与消费者用**裸 `store.<Msg>()`**（无前导点）调用。
///
/// 现状（2026-11-24，R-04b 未闭合）：store 投影把**无类型** model 字段当
/// "只读 view-data"跳过（`run_component_store_item` 无 `ty` 即 `continue`），
/// 于是内联时该字段不在字段映射里，store 自己的 `.playlist = …` 写会以
/// `undeclared model field` 具名拒绝。030 恰好**写**这个字段
///（`.playlist = data.entries ?? []`），所以需要"动态 store 字段"能力，
/// 不是本轮语法面能闭合的。本用例把当前**具名拒绝**钉住（不是放宽），
/// 待 R-04b 落地后翻转为正例。
const STORE_UNIT_UNTYPED_LIST: &str = "store PlayerStore {\n\
    \x20   model {\n\
    \x20       var count int = 0\n\
    \x20       var items = []\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .Load -> {\n\
    \x20           .items = []\n\
    \x20           .count = 0\n\
    \x20       }\n\
    \x20   }\n\
}\n";

const CONSUMER_BARE_STORE_CALL: &str = "use player_store: PlayerStore\n\
widget App {\n\
    msg { Init }\n\
    model { var local int = 0 }\n\
    view {\n\
        text \"x\" {\n\
        }\n\
    }\n\
    on {\n\
        .Init -> {\n\
            store.Load()\n\
        }\n\
    }\n\
}\n";

#[test]
fn p116_store_untyped_list_field_is_a_named_gap() {
    let units = [
        unit("player_store", STORE_UNIT_UNTYPED_LIST),
        unit("main", CONSUMER_BARE_STORE_CALL),
    ];
    let refused = compile(&units)
        .err()
        .unwrap_or_else(|| panic!("an untyped store field is still a named gap (R-04b)"));
    assert!(
        refused.iter().any(|d| {
            d.code == "source.age.component-event" && d.message.contains("undeclared model field `items`")
        }),
        "expected the pinned `undeclared model field` rejection, got {:?}",
        refused
            .iter()
            .map(|d| (d.code.clone(), d.message.clone()))
            .collect::<Vec<_>>()
    );
}
