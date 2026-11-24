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
/// R-04b（2026-11-24 闭合）：store 投影把无类型的**列表字面量**字段投影为可变
/// 集合字段（`ty = "List"`，元素型沿用 117 round-20 的 `List(Dyn)` 缺省），
/// 因此 store 自己 `.items = []` 的写不再落到 `undeclared model field`。
/// 无类型的**非列表**字段仍按原语义跳过（未放宽）。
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
fn p116_store_untyped_list_field_is_a_real_field() {
    let units = [
        unit("player_store", STORE_UNIT_UNTYPED_LIST),
        unit("main", CONSUMER_BARE_STORE_CALL),
    ];
    match compile(&units) {
        Ok(compiled) => assert_eq!(compiled.description.components.len(), 1),
        Err(ds) => panic!(
            "untyped list store field failed (R-04b): {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}

#[test]
fn p116_store_untyped_non_empty_list_field_stays_read_only() {
    // 负控（不放宽）：R-04b 只合成**空列表**字面量。无类型的非空字面量字段
    // 仍是"只读 view-data"（投影跳过），写它以 `undeclared model field` 拒绝。
    let store = "store PlayerStore {\n\
        \x20   model {\n\
        \x20       var items = [{ name: \"a\" }]\n\
        \x20   }\n\
        \x20   on {\n\
        \x20       .Load -> {\n\
        \x20           .items = []\n\
        \x20       }\n\
        \x20   }\n\
        }\n";
    let units = [unit("player_store", store), unit("main", CONSUMER_BARE_STORE_CALL)];
    match compile(&units) {
        Ok(_) => panic!("a non-empty untyped store field must stay read-only"),
        Err(refused) => assert!(
            refused
                .iter()
                .any(|d| d.message.contains("undeclared model field `items`")),
            "expected the pinned `undeclared model field` rejection, got {:?}",
            refused
                .iter()
                .map(|d| (d.code.clone(), d.message.clone()))
                .collect::<Vec<_>>()
        ),
    }
}

/// R-04b 探路：把无类型字段**显式**写成 `List` 时，包面能否把它当可变状态用？
/// 若成立，则投影层只需为 `var x = []` 合成同一 `List` 拼写即可（元素型沿用
/// 117 round-20 的 `List(Dyn)` 缺省）。
const STORE_UNIT_BARE_LIST_TYPE: &str = "store PlayerStore {\n\
    \x20   model {\n\
    \x20       var count int = 0\n\
    \x20       var items List = []\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .Load -> {\n\
    \x20           .items = []\n\
    \x20           .count = 0\n\
    \x20       }\n\
    \x20   }\n\
}\n";

#[test]
fn p116_store_bare_list_typed_field_compiles() {
    let units = [
        unit("player_store", STORE_UNIT_BARE_LIST_TYPE),
        unit("main", CONSUMER_BARE_STORE_CALL),
    ];
    match compile(&units) {
        Ok(compiled) => assert_eq!(compiled.description.components.len(), 1),
        Err(ds) => panic!(
            "`var items List = []` store field failed: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}
