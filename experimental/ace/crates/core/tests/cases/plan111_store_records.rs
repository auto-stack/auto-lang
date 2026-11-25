//! PLAN-111（U04 023 真语料）：Store 的**记录型字段**最小复现与回归。
//!
//! 023 的两个 Store 以必填记录持有业务状态：`var me User = User { … }`（认证态）、
//! `var current_article Article = Article { … }` 与 `var articles []Article = []`
//! （文章态）。记录类型声明在 `back/api.at`。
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

fn text(diagnostics: &[ace_core::atom_text::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

const TYPES: &str = "pub type User {\n    id int\n    username str\n}\n\
pub type Article {\n    slug str\n    title str\n}\n";

const AUTH_STORE: &str = "use types: User\n\
store AuthStore {\n\
    \x20   model {\n\
    \x20       var me User = User { id: 0, username: \"\" }\n\
    \x20       var name str = \"\"\n\
    \x20   }\n\
    \x20   msg { Rename(str) }\n\
    \x20   on {\n\
    \x20       .Rename(name str) -> { .name = name }\n\
    \x20   }\n\
}\n";

const FEED_STORE: &str = "use types: Article\n\
store FeedStore {\n\
    \x20   model {\n\
    \x20       var current Article = Article { slug: \"\", title: \"\" }\n\
    \x20       var items []Article = []\n\
    \x20       var slug str = \"\"\n\
    \x20   }\n\
    \x20   msg { Open(str) }\n\
    \x20   on {\n\
    \x20       .Open(slug str) -> {\n\
    \x20           .current = Article { slug: \"open\", title: \"t\" }\n\
    \x20           .items.push(Article { slug: \"open\", title: \"t\" })\n\
    \x20           .slug = slug\n\
    \x20       }\n\
    \x20   }\n\
}\n";

const SHELL: &str = "use auth_store: AuthStore\nuse feed_store: FeedStore\n\
widget App {\n\
    \x20   msg { Start }\n\
    \x20   view { text .store.me.username {} text .store.current.title {} }\n\
    \x20   on { .Start -> { store.Rename(\"ada\") FeedStore.Open(\"s\") } }\n\
}\n";

#[test]
fn plan111_store_holds_required_records_and_record_lists() {
    let package = compile(&[
        unit("types", TYPES),
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", SHELL),
    ])
    .unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    let app = &package.description.components[0];
    assert_eq!(
        app.fields.iter().map(|(name, ty)| (name.as_str(), ty.as_str())).collect::<Vec<_>>(),
        [
            ("st_me", "User"),
            ("st_name", "str"),
            ("st_current", "Article"),
            ("st_items", "[]Article"),
            ("st_slug", "str"),
        ]
    );
    // Both checked targets consume the live runtime description.
    let live = ace_core::source::age_package::compile_age_package_widget_runtime(
        &[
            unit("types", TYPES),
            unit("auth_store", AUTH_STORE),
            unit("feed_store", FEED_STORE),
            unit("main", SHELL),
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .unwrap_or_else(|diagnostics| panic!("live runtime: {}", text(&diagnostics)));
    assert_eq!(live.description.components[0].imported_stores.len(), 2);
}

/// 023 的 Store 只导入后端函数，记录类型 `User` 没有 `use`。同包唯一的公开
/// 声明即为该类型；重名时不猜。
#[test]
fn plan111_a_store_record_name_without_an_import_binds_the_unique_public_declaration() {
    let bare = AUTH_STORE.replace("use types: User\n", "");
    let units = [
        unit("types", TYPES),
        unit("auth_store", &bare),
        unit("feed_store", FEED_STORE),
        unit("main", SHELL),
    ];
    let package = compile(&units).unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    assert!(package.description.components[0].fields.iter().any(|(name, ty)| name == "st_me" && ty == "User"));

    let two = [
        unit("types", TYPES),
        unit("other_types", "pub type User {\n    id int\n}\n"),
        unit("auth_store", &bare),
        unit("feed_store", FEED_STORE),
        unit("main", SHELL),
    ];
    let refused = compile(&two).expect_err("two public `User` declarations leave the name unresolved");
    assert!(
        refused.iter().any(|d| d.code == "source.module-symbol" && d.message.contains("unknown type `User`")),
        "{}",
        text(&refused)
    );
}

/// 023 的文章 Store 同时导入认证 Store，并在 handler 里读它的记录字段。
#[test]
fn plan111_a_store_handler_reads_a_record_field_of_another_store() {
    let feed = FEED_STORE
        .replace("use types: Article
", "use types: Article
use auth_store: AuthStore
")
        .replace(".slug = slug", ".slug = AuthStore.me.username");
    let units = [
        unit("types", TYPES),
        unit("auth_store", AUTH_STORE),
        unit("feed_store", &feed),
        unit("main", SHELL),
    ];
    let package = compile(&units).unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    assert_eq!(package.description.components[0].imported_stores.len(), 2);
}

/// 023 把接口的可选结果整体赋给必填记录字段（`.current_article = get_article(slug)`）。
#[test]
fn plan111_an_optional_record_result_replaces_a_required_record_field() {
    let backend = format!(
        "use types: Article\npub fn get_article(slug str) ?Article {{\n    if slug == \"none\" {{\n        return None\n    }}\n    return Some(Article {{ slug: \"s\", title: \"t\" }})\n}}\n"
    );
    let feed = FEED_STORE.replace("use types: Article\n", "use types: Article\nuse backend: get_article\n")
        .replace(".current = Article { slug: \"open\", title: \"t\" }", ".current = get_article(slug)");
    let units = [
        unit("types", TYPES),
        unit("auth_store", AUTH_STORE),
        unit("backend", &backend),
        unit("feed_store", &feed),
        unit("main", SHELL),
    ];
    compile(&units).unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    ace_core::source::age_package::compile_age_package_widget_runtime(
        &units, "app::main", LegacyWidgetAlias::Accept, &caps(),
    )
    .unwrap_or_else(|diagnostics| panic!("live runtime: {}", text(&diagnostics)));
}
