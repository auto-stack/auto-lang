//! PLAN-116（U05 030 真语料）：视图条件与包面回调实参的解析回归。
//!
//! 030 `playlist.at` 的分组过滤形是
//! `for g in … { for i, item in … { if item.rel_dir == g { … } } }`。此前
//! `age-view-if` 的条件走裸 `pratt`，`ident` 后面的 `{` 被当成结构字面量吞掉
//! 整个分支体，整项回退成 `expected fn, found widget`；改用与 `age-on-if`
//! 同一条 `if-cond` 条件面后成立。
//!
//! 同一单元里 `onclick: .SelectIndex(i)` 是包面的**作者实参**回调形；包面此前
//! 只有 `$event`/`$0` 占位形，本轮补上通用 `age-event-binding` 臂。
use ace_core::source::packages::{parse_package_source_age, PACKAGES_CAPABILITY};

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn parse(source: &str) -> Result<(), String> {
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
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
fn p116_view_if_condition_takes_a_bare_identifier_operand() {
    // 030/playlist 的分组过滤形：内层循环变量字段与**外层循环变量**比较。
    let source = "widget Playlist {\n\
        \x20   msg { Go }\n\
        \x20   model { var n int = 0 }\n\
        \x20   view {\n\
        \x20       col {\n\
        \x20           for g in .store.groups {\n\
        \x20               for i, item in .store.playlist {\n\
        \x20                   if item.rel_dir == g {\n\
        \x20                       text item.title { }\n\
        \x20                   }\n\
        \x20               }\n\
        \x20           }\n\
        \x20       }\n\
        \x20   }\n\
        \x20   on { .Go -> { .n = 1 } }\n\
        }\n";
    parse(source).unwrap_or_else(|e| panic!("nested `for` + `if <field> == <ident>` failed: {e}"));
}

#[test]
fn p116_package_view_callback_takes_authored_arguments() {
    // 030/playlist 的 `onclick: .SelectIndex(i)`——包面回调的**作者实参**形
    //（与 `$event`/`$0` 占位形并存；占位形在文法上先匹配）。
    let source = "widget Playlist {\n\
        \x20   msg { SelectIndex(int) }\n\
        \x20   model { var n int = 0 }\n\
        \x20   view {\n\
        \x20       col {\n\
        \x20           for i, item in .store.playlist {\n\
        \x20               col {\n\
        \x20                   onclick: .SelectIndex(i)\n\
        \x20                   text item.title { }\n\
        \x20               }\n\
        \x20           }\n\
        \x20       }\n\
        \x20   }\n\
        \x20   on { .SelectIndex(i int) -> { .n = i } }\n\
        }\n";
    parse(source).unwrap_or_else(|e| panic!("package view callback args failed: {e}"));
}

#[test]
fn p116_event_placeholder_still_wins_over_the_argument_arm() {
    // 面纪律：`$0`/`$event` 仍是占位形（先匹配），不会被当作作者实参。
    let source = "widget Deck {\n\
        \x20   msg { SeekFrac(float) }\n\
        \x20   model { var last float = 0.0 }\n\
        \x20   view {\n\
        \x20       progress {\n\
        \x20           value: 0\n\
        \x20           max: 100\n\
        \x20           onseek: .SeekFrac($0)\n\
        \x20       }\n\
        \x20   }\n\
        \x20   on { .SeekFrac(f) -> { .last = f } }\n\
        }\n";
    parse(source).unwrap_or_else(|e| panic!("`$0` placeholder regressed: {e}"));
}
