//! PLAN-116（U05 030 真语料）：store 的**括号列表**字段在包面视图里的可观察性。
//!
//! 030 `PlayerStore` 声明 `var groups []str = []`，`playlist.at` 用
//! `for g in .store.groups { … }` 分组渲染。包面视图目前对该拼写具名拒绝：
//! `package view cannot observe bracket list model field`。
//!
//! 已定位的事实（2026-11-24，最小复现）：
//! * 与 store 内联**无关**——widget 自己的 `[]str` 字段同样被拒（见
//!   `p116_bracket_list_field_is_a_named_gap`）。
//! * 与**拼写**有关——同一视图循环换成裸 `List` 拼写即通过
//!   （见 `p116_bare_list_field_is_observable_in_a_view` 对照）。
//! * `field_ann` 已把 `[]T` 规范成 `List<T>`；拒绝点在
//!   `FieldBinding::package_field` 的 `[` 前缀守卫（`age_component.rs`）。
//! 因此 R-12 的闭合是把"列表形观察"接到 `[]T` 拼写上（而不是放开标量观察），
//! 需要先确认视图循环的列表观测通道为何只认裸 `List`——本轮把它钉住并留证。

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

fn compile(units: &[PackageModuleInput]) -> Result<(), String> {
    compile_age_package(units, "app::main", LegacyWidgetAlias::Accept, &caps())
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

fn widget_with(list_ty: &str) -> String {
    format!(
        "widget W {{\n\
         \x20   msg {{ Go }}\n\
         \x20   model {{ var groups {list_ty} = [] }}\n\
         \x20   view {{\n\
         \x20       col {{\n\
         \x20           for g in .groups {{\n\
         \x20               text g {{ }}\n\
         \x20           }}\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   on {{ .Go -> {{ .groups = [] }} }}\n\
         }}\n"
    )
}

#[test]
fn p116_bracket_list_field_is_observable_in_a_view() {
    // R-12（2026-11-24 闭合）：`[]T` 字段有具名状态访问器，视图循环可直接观察。
    let units = [unit("main", &widget_with("[]str"))];
    compile(&units)
        .unwrap_or_else(|e| panic!("`[]str` view loop must be observable now: {e}"));
}

#[test]
fn p116_bare_list_field_is_observable_in_a_view() {
    // 对照基线：同一视图循环在裸 `List` 拼写下已可观察。
    // 两条用例一起把 R-12 钉在"拼写"而非"store 内联"或"列表观察"上。
    let units = [unit("main", &widget_with("List"))];
    compile(&units)
        .unwrap_or_else(|e| panic!("bare `List` view loop must stay observable: {e}"));
}

#[test]
fn p116_fixed_length_list_with_trivia_stays_unobservable() {
    let units = [unit("main", &widget_with("[ /* length */ 2 ] str"))];
    let diagnostic = compile(&units).expect_err("a fixed-length field became observable");
    assert!(
        diagnostic.contains("package view cannot observe bracket list model field `groups`"),
        "{diagnostic}"
    );
}
