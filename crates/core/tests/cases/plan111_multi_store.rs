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

/// The shape of 023-realworld: two Stores, each declaring `Init`, one of them
/// reading the other's field by Store name.
const AUTH_STORE: &str = "store AuthStore {\n\
    \x20   model { var me str = \"\"\n        var token str = \"\" }\n\
    \x20   msg { Init, Login(str) }\n\
    \x20   on {\n\
    \x20       .Init -> { .token = .token }\n\
    \x20       .Login(name str) -> { .me = name }\n\
    \x20   }\n\
}\n";

const FEED_STORE: &str = "use auth_store: AuthStore\n\
store FeedStore {\n\
    \x20   model { var items []str = []\n        var owner str = \"\" }\n\
    \x20   msg { Init, Publish(str) }\n\
    \x20   on {\n\
    \x20       .Init -> { .owner = \"seed\" }\n\
    \x20       .Publish(title str) -> {\n\
    \x20           .owner = AuthStore.token\n\
    \x20           .items.push(title)\n\
    \x20       }\n\
    \x20   }\n\
}\n";

fn shell(body: &str) -> String {
    format!(
        "use auth_store: AuthStore\nuse feed_store: FeedStore\n\
widget App {{\n\
    \x20   msg {{ Start }}\n\
    \x20   view {{ text .store.owner {{}} }}\n\
    \x20   on {{ .Start -> {{\n{body}\n    \x20   }} }}\n}}\n"
    )
}

fn compiled(body: &str) -> ace_core::source::age_package::AgePackageCompilation {
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", &shell(body)),
    ];
    compile(&units).unwrap_or_else(|diagnostics| panic!("two Stores in one unit: {}", text(&diagnostics)))
}

#[test]
fn plan111_a_unit_binds_two_stores_and_qualifies_their_same_named_messages() {
    let package = compiled("        AuthStore.Init()\n        FeedStore.Init()\n        AuthStore.Login(\"ada\")");
    let app = &package.description.components[0];
    assert_eq!(
        app.imported_stores
            .iter()
            .map(|store| (store.module.as_str(), store.name.as_str()))
            .collect::<Vec<_>>(),
        [("app::auth_store", "AuthStore"), ("app::feed_store", "FeedStore")]
    );
    // Each Store lists exactly its own mirrored fields.
    assert_eq!(app.imported_stores[0].fields, ["st_me", "st_token"]);
    assert_eq!(app.imported_stores[1].fields, ["st_items", "st_owner"]);
    let messages = app.messages.iter().map(|message| message.name.as_str()).collect::<Vec<_>>();
    for expected in ["Start", "St_AuthStore_Init", "St_AuthStore_Login", "St_FeedStore_Init", "St_FeedStore_Publish"] {
        assert!(messages.contains(&expected), "missing {expected} in {messages:?}");
    }
    let handlers = app.handler_msgs.iter().map(|handler| handler.as_str()).collect::<Vec<_>>();
    for expected in ["St_AuthStore_Init", "St_AuthStore_Login", "St_FeedStore_Init", "St_FeedStore_Publish"] {
        assert!(handlers.contains(&expected), "missing handler {expected} in {handlers:?}");
    }
}

#[test]
fn plan111_a_store_handler_reads_another_store_field_by_store_name() {
    // Positive: the Publish body names `AuthStore.token`, a field of another Store.
    compiled("        FeedStore.Publish(\"hello\")");
    // Control: a field no bound Store declares keeps its named refusal.
    let feed = FEED_STORE.replace("AuthStore.token", "AuthStore.absent");
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", &feed),
        unit("main", &shell("        FeedStore.Publish(\"hello\")")),
    ];
    let refused = compile(&units).expect_err("a Store-name read of an unknown field is refused");
    assert!(
        refused.iter().any(|d| d.message.contains("`AuthStore.absent`")),
        "{}",
        text(&refused)
    );
}

#[test]
fn plan111_an_unqualified_call_to_a_message_both_stores_declare_is_refused() {
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", &shell("        store.Init()")),
    ];
    let refused = compile(&units).expect_err("the callee Store cannot be chosen for the author");
    assert!(
        refused.iter().any(|d| d.code == "source.age.component-unsupported"
            && d.message.contains("store.Init(")
            && d.message.contains("no store handler")),
        "{}",
        text(&refused)
    );
}

#[test]
fn plan111_an_unqualified_call_reaches_the_only_store_declaring_it() {
    // Login belongs to AuthStore alone and Publish to FeedStore alone: the bare
    // `store.` form must expand into each owner's handler.
    compiled("        store.Login(\"ada\")
        store.Publish(\"hello\")");
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", &shell("        store.Nobody()")),
    ];
    let refused = compile(&units).expect_err("a message no Store declares is refused");
    assert!(
        refused.iter().any(|d| d.message.contains("store.Nobody(")),
        "{}",
        text(&refused)
    );
}

fn shared_tokens(app: &str, feed: &str) -> [PackageModuleInput; 3] {
    [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", &feed.replace("owner", "token")),
        unit("main", app),
    ]
}

#[test]
fn plan111_shared_tokens_copy_from_the_named_owner_in_both_import_orders() {
    use ace_core::hir::{ExprKind, Stmt};
    use ace_core::source::age_package::compile_static_age_package_events;

    let app = shell("        FeedStore.Publish(\"abc\")").replace(".store.owner", ".store.me");
    let reversed = app.replace(
        "use auth_store: AuthStore\nuse feed_store: FeedStore",
        "use feed_store: FeedStore\nuse auth_store: AuthStore",
    );
    assert_ne!(app, reversed);
    for source in [app, reversed] {
        let units = shared_tokens(&source, FEED_STORE);
        let (root, _) = compile_static_age_package_events(
            &units, "app::main", LegacyWidgetAlias::Accept, &caps(), Some("App"),
        ).unwrap_or_else(|d| panic!("{}", text(&d)));
        let mut names: Vec<_> = root.fields.iter().map(|(name, _)| name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["st_9_AuthStore_token", "st_9_FeedStore_token", "st_items", "st_me"]);

        // Follow the checked data flow without assuming local indices or cell order.
        let publish = root.handlers.iter().find(|h| h.msg == "St_FeedStore_Publish").unwrap();
        let (module, body) = root.checked.bundle().modules.iter().find_map(|m| {
            m.bodies.iter().find(|b| m.defs[b.owner.0 as usize].id_text == publish.def_id)
                .map(|b| (m, b))
        }).unwrap();
        let local = |owner: &str| {
            let getter = format!("d_module_global_get___age_ev_g_st_9_{owner}_token");
            body.blocks.iter().flat_map(|b| &b.stmts).find_map(|s| {
                let Stmt::Let { local, value } = s else { return None };
                let ExprKind::Call { callee, .. } = body.exprs[value.0 as usize].kind else { return None };
                (module.defs[callee.0 as usize].id_text == getter).then_some(*local)
            }).unwrap_or_else(|| panic!("missing read of {owner}.token"))
        };
        let auth = local("AuthStore");
        let feed = local("FeedStore");
        assert_ne!(auth, feed);
        assert!(body.blocks.iter().flat_map(|b| &b.stmts).any(|s| {
            let Stmt::Assign { place, value } = s else { return false };
            let ExprKind::TextClone { operand } = body.exprs[value.0 as usize].kind else { return false };
            body.places[place.0 as usize].local == feed
                && matches!(body.exprs[operand.0 as usize].kind, ExprKind::ReadLocal { local } if local == auth)
        }), "Publish must copy AuthStore.token into FeedStore.token");
    }
}

#[test]
fn plan111_ambiguous_tokens_wrong_owners_and_actual_cell_collisions_are_refused() {
    let app = shell("        AuthStore.Init()").replace(".store.owner", ".store.me");
    for (source, feed, expected) in [
        (app.replace(".store.me", ".store.token"), FEED_STORE.to_owned(), ".store.token"),
        (app.replace("AuthStore.Init()", ".store.token = \"bad\""), FEED_STORE.to_owned(), "store.token"),
        (app.clone(), FEED_STORE.replace("AuthStore.token", ".store.token"), ".store.token"),
        (app.clone(), FEED_STORE.replace("AuthStore.token", "FeedStore.me"), "FeedStore.me"),
        (app.replace("widget App {", "widget App {\n    model { var st_9_AuthStore_token str = \"\" }"),
            FEED_STORE.to_owned(), "collides with an existing component field"),
    ] {
        let errors = compile(&shared_tokens(&source, &feed)).expect_err("invalid Store projection");
        assert!(errors.iter().any(|d| d.code == "source.age.component-unsupported"
            && d.message.contains(expected)), "expected {expected}, got {}", text(&errors));
    }
}

#[test]
fn plan111_a_field_no_bound_store_declares_is_still_refused() {
    let source = shell("        AuthStore.Init()").replace("text .store.owner", "text .store.missing");
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", &source),
    ];
    let refused = compile(&units).expect_err("an unknown Store field stays a named refusal");
    assert!(
        refused.iter().any(|d| d.message.contains("`.store.missing`")),
        "{}",
        text(&refused)
    );
}

#[test]
fn plan111_binding_one_store_twice_is_refused() {
    let source = shell("        AuthStore.Init()")
        .replace("use feed_store: FeedStore\n", "use auth_store: AuthStore\n");
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", &source),
    ];
    let refused = compile(&units).expect_err("a Store is bound once per unit");
    assert!(
        refused.iter().any(|d| d.code == "source.age.store-import"
            && d.message.contains("at most once")),
        "{}",
        text(&refused)
    );
}

#[test]
fn plan111_a_single_store_keeps_the_bare_st_message_names() {
    let units = [
        unit("auth_store", AUTH_STORE),
        unit(
            "main",
            "use auth_store: AuthStore\nwidget App {\n    msg { Start }\n    view { text .store.me {} }\n    on { .Start -> { AuthStore.Login(\"ada\") } }\n}\n",
        ),
    ];
    let package = compile(&units).unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    let app = &package.description.components[0];
    let messages = app.messages.iter().map(|message| message.name.as_str()).collect::<Vec<_>>();
    assert_eq!(messages, ["Start", "St_Init", "St_Login"]);
    assert_eq!(app.imported_stores.len(), 1);
}

/// 023 的登录页只绑定认证 Store，文章 Store 的单元仍在页面包里。
#[test]
fn plan111_a_page_may_bind_one_of_the_application_stores() {
    let page = "use auth_store: AuthStore\n\
widget login {\n\
    \x20   msg { Start }\n\
    \x20   view { text .store.me {} }\n\
    \x20   on { .Start -> { AuthStore.Login(\"ada\") } }\n\
}\n";
    let units = [
        unit("auth_store", AUTH_STORE),
        unit("feed_store", FEED_STORE),
        unit("main", page),
    ];
    let package = compile(&units).unwrap_or_else(|diagnostics| panic!("{}", text(&diagnostics)));
    assert_eq!(package.description.components[0].imported_stores.len(), 1);

    // A package that binds no Store at all still rejects the unused ones.
    let bare = page.replace("use auth_store: AuthStore\n", "").replace("AuthStore.Login(\"ada\")", "");
    let refused = compile(&[unit("auth_store", AUTH_STORE), unit("main", &bare)])
        .expect_err("an unused Store without any consumer is refused");
    assert!(
        refused.iter().any(|d| d.message.contains("has no checked widget consumer")),
        "{}",
        text(&refused)
    );
}
