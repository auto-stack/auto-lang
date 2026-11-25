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

#[test]
fn p121_route_projection_and_package_bind_the_same_store() {
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::project_age_package_unit;

    let legacy = CONSUMER_UNIT.replace("use player_store:", "use store:");
    let units = [unit("player_store", STORE_UNIT), unit("main", &legacy)];
    let compiled = compile(&units).expect("the legacy import binds within the package");
    let store = compiled.description.components[0].imported_store.as_ref().unwrap();
    assert_eq!(store.module, "app::player_store");

    let mut routes = units.to_vec();
    routes.push(unit("broken_page", "widget Broken {\n// store syntax error"));
    let project = |units: &[PackageModuleInput]| {
        project_age_package_unit(&legacy, "app", units, &caps(), FrontBudget::WORK_OWNED_64MIB)
    };
    let syntax = project(&routes).expect("a broken sibling page does not block projection");
    assert_eq!(syntax.imports[0].path, ["player_store", "PlayerStore"]);
    assert!(syntax.age_components[0].0.fields.iter().any(|field| field.name == "st_count"));

    routes.push(unit("other_store", STORE_UNIT));
    let ambiguous = project(&routes).expect_err("an ambiguous legacy Store is refused");
    assert_eq!(ambiguous[0].code, "source.age.store-import");
    assert!(ambiguous[0].message.contains("ambiguous"));

    routes.push(unit("store", STORE_UNIT));
    let explicit = project(&routes).expect("an actual module takes precedence over the legacy alias");
    assert_eq!(explicit.imports[0].path, ["store", "PlayerStore"]);

    let missing = project(&[]).expect_err("a missing legacy Store is refused");
    assert_eq!(missing[0].code, "source.age.store-import");
    assert!(missing[0].message.contains("missing"));

    let invalid = project(&[unit("player_store", "store PlayerStore {")])
        .expect_err("invalid Store syntax must remain diagnosable");
    assert_eq!(invalid[0].code, "source.age.store-import");
    assert!(invalid[0].message.contains("app::player_store"));
    assert!(invalid[0].message.contains("source.syntax"));
}

#[test]
fn p121_store_model_accepts_optional_record_types() {
    let store = format!(
        "use article_types: Article\n{}",
        STORE_UNIT.replace("var count int = 0", "var count int = 0\n        var current ?Article = None")
            .replace("\"n=\" + .count.to_string()", "if .count == 0 { \"\" } else { .label }")
    );
    let units = [
        unit("article_types", "pub type Article { id int }"),
        unit("player_store", &store),
        unit("main", CONSUMER_UNIT),
    ];
    let package = compile(&units).unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
    let imported = package.description.components[0].imported_store.as_ref().unwrap();
    assert!(imported.fields.iter().any(|field| field == "st_current"));

    let live = ace_core::source::age_package::compile_age_package_widget_runtime(
        &units, "app::main", LegacyWidgetAlias::Accept, &caps(),
    ).unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
    assert_eq!(live.description.components[0].imported_store.as_ref().unwrap().fields, imported.fields);
}

#[test]
fn p121_store_call_binds_arguments_in_conditional_values() {
    let store = STORE_UNIT
        .replace("var count int = 0", "var count int = 0\n        var entries []str = []")
        .replace(".Bump -> {", r#"
        .Choose(category str) -> {
            let selected = if category == "All" { "" } else { category }
            .label = selected
        }
        .Bump -> {"#);
    let consumer = CONSUMER_UNIT.replace(".store.Bump()", ".store.Choose(\"Rust\")");
    let units = [unit("player_store", &store), unit("main", &consumer)];
    compile(&units).expect("bind the conditional in the forwarded Store handler");
    ace_core::source::age_package::compile_age_package_widget_runtime(
        &units, "app::main", LegacyWidgetAlias::Accept, &caps(),
    ).expect("check the forwarded handler for the live package");
}

#[test]
fn p121_views_compare_optional_model_fields_with_none() {
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = r#"
type Entry { id int }
widget App {
    model { var current ?Entry = None }
    view {
        col {
            if .current == None {
                text "empty" {}
            } else {
                text "present" {}
            }
        }
    }
}
"#;
    for source in [source.to_owned(), source.replace("id int", "id int\n    title Str")] {
        let units = [unit("main", &source)];
        compile(&units).expect("check the tag of a model field returned by a state function");
        compile_age_package_widget_runtime(&units, "app::main", LegacyWidgetAlias::Accept, &caps())
            .expect("check the tag of a field of the live model");
    }
}

#[test]
fn p121_optional_record_members_follow_the_checked_branch() {
    use ace_core::source::age_package::compile_age_package_widget_runtime;

    let source = include_str!("../../../av/tests/fixtures/age_option_record_121.at");
    let live = |src: &str| compile_age_package_widget_runtime(
        &[unit("main", src)], "app::main", LegacyWidgetAlias::Accept, &caps(),
    );
    compile(&[unit("main", source)]).expect("check member access in the package scene");
    live(source).expect("check both the handler and the live view");
    let copy_payload = source.replace("    title Str\n", "")
        .replace(", \"keep\"", "").replace(":${.current.title}", "")
        .replace(".current.title.split(\"e\")", "\"keep\".split(\"e\")");
    live(&copy_payload).expect("an optional record with Copy members uses the same guard");
    let value_if = source.replace("let new_claps = 42",
        "let new_claps = if .current == None { 0 } else { .current.claps + 40 }");
    live(&value_if).expect("an if value can read from its present branch");
    let guarded_view = "                h1 .current.title {}\n".repeat(36);
    let wide_view = source.replace("                text f", &format!("{guarded_view}                text f"));
    live(&wide_view).expect("splitting a wide checked view retains its presence guard");
    let loop_view = source.replace("var seen int = 0", "var seen int = 0\n        var ids []int = [1]")
        .replace("                text f", "                for id in .ids { h1 .current.title {} }\n                text f");
    live(&loop_view).expect("a view loop does not invalidate its readonly model");

    let no_guard = source.replace("if .current != None", "if id != 0");
    let loses_guard = source.replace(
        "if .current.id == id",
        "if id == 0 { .current = None }\n                if .current.id == id",
    );
    let stale_write = source.replace(".current.claps = new_claps",
        ".current = None\n                    .current.claps = new_claps");
    let wrong_receiver = source.replace("var seen int = 0", "var seen int = 0\n        var other ?Entry = None")
        .replace("if .current != None", "if .other != None");
    for case in [&no_guard, &loses_guard, &stale_write, &wrong_receiver] {
        let diagnostics = live(case).expect_err("a stale or missing check is refused");
        assert!(diagnostics.iter().any(|d| d.code == "source.age.option-presence" && d.span.start < d.span.end),
            "{diagnostics:?}");
    }
    let unknown_field = source.replace(".current.claps = new_claps", ".current.missing = new_claps");
    let wrong_type = source.replace(".current.claps = new_claps", ".current.claps = \"bad\"");
    for (case, expected) in [(unknown_field, "source.undefined"), (wrong_type, "source.type-mismatch")] {
        let diagnostics = live(&case).expect_err("the projected payload remains a typed record");
        assert!(diagnostics.iter().any(|d| d.code == expected && d.span.start < d.span.end),
            "{diagnostics:?}");
    }
}

#[test]
fn p121_store_record_member_writes_keep_the_projected_path() {
    use ace_core::source::age_component::ComponentStmt;
    use ace_core::source::cst::FrontBudget;
    use ace_core::source::packages::project_age_package_unit;

    let store = format!(
        "use entry_types: Entry\n{}",
        STORE_UNIT
            .replace("var count int = 0", "var count int = 0\n        var entry ?Entry = None")
            .replace(".count = .count + 1", "if .count == 0 {\n            .entry.stats.count = 4\n        }"),
    );
    let units = [
        unit("entry_types", "pub type Stats { count int }\npub type Entry { stats Stats }"),
        unit("player_store", &store),
        unit("main", CONSUMER_UNIT),
    ];
    let projection = project_age_package_unit(
        CONSUMER_UNIT, "app", &units, &caps(), FrontBudget::WORK_OWNED_64MIB,
    ).expect("project the imported Store and preserve its assignment path");
    let component = &projection.age_components[0].0;
    let handler = component.handlers.iter().find(|handler| handler.msg.contains("Bump")).unwrap();
    let ComponentStmt::If { then, .. } = &handler.stmts[0] else {
        panic!("expected a branch, got {:?}", handler.stmts);
    };
    let ComponentStmt::Assign(assign) = &then[0] else {
        panic!("expected a member assignment, got {then:?}");
    };
    assert_eq!(assign.field, "st_entry");
    assert_eq!(assign.path.iter().map(|member| member.name.as_str()).collect::<Vec<_>>(), ["stats", "count"]);
    assert!(handler.assigns.iter().all(|assign| assign.field != "st_entry"));

    let diagnostics = compile(&units).expect_err("the entry lacks a matching presence guard");
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "source.age.option-presence"),
        "{diagnostics:?}");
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
