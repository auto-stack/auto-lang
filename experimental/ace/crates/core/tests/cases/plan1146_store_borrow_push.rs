//! PLAN-1146（015 真语料）：store handler 里**把借来的列表元素存进未定型列表**。
//!
//! 015 的 `SeedVocab`：`for n in .notes { for t in n.tags { … .all_tags.push(t) } }`。
//! 循环变量是整元素视图（借用）；目标列表的元素类型是 `Dyn` 时，push 处此前不做
//! 拷贝，直接按 view-escape 拒。包面对同型列表本就拷贝，`Dyn` 列表应收下每种
//! 元素类型，行为一致。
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

fn diagnostics(units: &[PackageModuleInput]) -> Vec<String> {
    match compile_age_package(units, "app::main", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.to_string()]) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(|e| format!("{}: {}", e.code, e.message)).collect(),
    }
}

const TYPES: &str = "pub type Note {\n    title str\n    tags []str\n}\n";

const STORE: &str = "use types: Note\n\
store NotesStore {\n\
    model {\n\
        var notes []Note = []\n\
        var all_tags []str = []\n\
        var picked List = []\n\
    }\n\
    msg { Seed }\n\
    on {\n\
        .Seed -> {\n\
            for n in .notes {\n\
                for t in n.tags {\n\
                    .all_tags.push(t)\n\
                    .picked.push(t)\n\
                    .picked.push(n.title)\n\
                }\n\
            }\n\
        }\n\
    }\n\
}\n";

const APP: &str = "use notes_store: NotesStore\n\
widget App {\n\
    msg { Init }\n\
    model { var local int = 0 }\n\
    view {\n\
        text .store.all_tags.len().to_string {\n\
        }\n\
    }\n\
    on {\n\
        .Init -> {\n\
            .store.Seed()\n\
            .local = 1\n\
        }\n\
    }\n\
}\n";

fn units() -> Vec<PackageModuleInput> {
    vec![unit("main", APP), unit("notes_store", STORE), unit("types", TYPES)]
}

/// 正例：借来的文本元素（元素视图的列表字段、元素视图的字段）可以存进列表。
#[test]
fn plan1146_borrowed_text_elements_may_be_pushed_into_an_untyped_list() {
    let errors = diagnostics(&units());
    assert!(
        !errors.iter().any(|e| e.contains("source.view-escape")),
        "a borrowed element must be copied into a list at the store: {errors:?}"
    );
}

/// 反例：拷贝只发生在容器写入处；把整元素视图当作**值**绑定仍是 view-escape。
#[test]
fn plan1146_a_whole_record_view_bound_as_a_value_is_still_rejected() {
    let store = STORE.replace(".picked.push(t)", "let whole Note = n");
    let mut inputs = units();
    inputs[1] = unit("notes_store", &store);
    let errors = diagnostics(&inputs);
    assert!(
        errors.iter().any(|e| e.contains("source.view-escape")),
        "binding a whole element view as a value stays a view escape: {errors:?}"
    );
}
