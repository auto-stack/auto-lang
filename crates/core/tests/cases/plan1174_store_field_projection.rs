//! PLAN-1174: checked Store bare-list (`[]`) projection and optional record
//! (`?Record` / `Option<Record>`) admission on the AC state-root front door.
//!
//! **V-01 (bare list)** — a bare `var xs = []` in a store/widget model projects
//! to `List<E>` ONLY when all handler push/assign sites prove one unique,
//! verifiable element type (record or scalar). An untyped bare list with no
//! inference info, or conflicting element types, stays refused by name.
//!
//! **V-02 (optional record)** — `var current ?Article = None` is admitted on
//! the state-root lane with `None`, `Some(Article { ... })`, and clearing back
//! to `None`. Passing a record of another nominal type into `?Article` stays a
//! named front-door `source.type-mismatch` rejection.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        id: id.into(),
        version: "1.0.0".into(),
        source: source.into(),
        provider: None,
    }
}

fn compile_units(
    units: &[PackageModuleInput],
    entry: &str,
) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_event_program(
        units,
        entry,
        LegacyWidgetAlias::Accept,
        &[
            PACKAGES_CAPABILITY.to_string(),
            "ac.runtime.text.v1".to_string(),
            "json.value/1".to_string(),
        ],
        None,
        true,
    )
    .map(|_| ())
}

/// V-01 positive: bare store `var items = []` with a unique declared record
/// pushed in handlers projects cleanly to `[]Contact` / `List<Contact>`.
#[test]
fn bare_store_list_with_unique_record_element_projects_cleanly() {
    let store = r#"
type Contact {
    id str
    name str
}

store ChatStore {
    model {
        var contacts = []
    }
    msg { Add }
    on {
        .Add -> {
            .contacts.push(Contact { id: "1", name: "Alice" })
        }
    }
}
"#;
    let app = r#"
use chat_store: ChatStore

type Contact {
    id str
    name str
}

widget App {
    msg { Add }
    model {
        var ready bool = true
    }
    view { text "chat" {} }
    on {
        .Add -> { store.Add() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "chat_store", store)],
        "app::app",
    )
    .expect("bare list with unique Contact pushes must project cleanly");
}

/// V-01 negative control: bare `var contacts = []` with NO inference info stays
/// refused by name at the checked front door.
#[test]
fn bare_store_list_without_inference_info_stays_rejected() {
    let store = r#"
store ChatStore {
    model {
        var contacts = []
    }
    msg { Ping }
    on {
        .Ping -> { }
    }
}
"#;
    let app = r#"
use chat_store: ChatStore

widget App {
    msg { Ping }
    model { var n int = 0 }
    view { text "chat" {} }
    on {
        .Ping -> { store.Ping() }
    }
}
"#;
    let diags = compile_units(
        &[unit("app", "app", app), unit("app", "chat_store", store)],
        "app::app",
    )
    .expect_err("bare list with no inference info must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.age.component-unsupported" && d.message.contains("[]")),
        "expected named [] rejection, got: {diags:?}"
    );
}

/// V-01 negative control: bare `var items = []` with conflicting element types
/// stays refused by name rather than widening to `Dyn`.
#[test]
fn bare_store_list_with_conflicting_element_types_stays_rejected() {
    let store = r#"
type Contact { id str }
type Book { title str }

store MixedStore {
    model {
        var items = []
    }
    msg { AddA, AddB }
    on {
        .AddA -> { .items.push(Contact { id: "1" }) }
        .AddB -> { .items.push(Book { title: "Rust" }) }
    }
}
"#;
    let app = r#"
use mixed_store: MixedStore

type Contact { id str }
type Book { title str }

widget App {
    msg { AddA, AddB }
    model { var n int = 0 }
    view { text "x" {} }
    on {
        .AddA -> { store.AddA() }
        .AddB -> { store.AddB() }
    }
}
"#;
    let diags = compile_units(
        &[unit("app", "app", app), unit("app", "mixed_store", store)],
        "app::app",
    )
    .expect_err("conflicting bare list element types must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.age.component-unsupported" && d.message.contains("[]")),
        "expected named [] rejection on conflict, got: {diags:?}"
    );
}

/// V-02 positive: store `var current ?Article = None` supports `None`,
/// `Some(Article { ... })`, and clearing back to `None`.
#[test]
fn optional_record_store_field_compiles_with_none_some_and_clear() {
    let store = r#"
type Article {
    id int
    title str
}

store BlogStore {
    model {
        var current ?Article = None
        var loaded bool = false
    }
    msg { Select, Clear }
    on {
        .Select -> {
            .current = Some(Article { id: 7, title: "Hello" })
            .loaded = true
        }
        .Clear -> {
            .current = None
            .loaded = false
        }
    }
}
"#;
    let app = r#"
use blog_store: BlogStore

type Article {
    id int
    title str
}

widget App {
    msg { Select, Clear }
    model { var ok bool = true }
    view { text "blog" {} }
    on {
        .Select -> { store.Select() }
        .Clear -> { store.Clear() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "blog_store", store)],
        "app::app",
    )
    .expect("optional record store field must compile cleanly");
}

/// V-02 negative control: assigning a record of a different nominal type into
/// `?Article` is rejected by name at the checked front door.
#[test]
fn optional_record_store_field_rejects_wrong_record_type() {
    let store = r#"
type Article { id int }
type Other { id int }

store BlogStore {
    model {
        var current ?Article = None
    }
    msg { Bad }
    on {
        .Bad -> {
            .current = Some(Other { id: 1 })
        }
    }
}
"#;
    let app = r#"
use blog_store: BlogStore

type Article { id int }
type Other { id int }

widget App {
    msg { Bad }
    model { var ok bool = true }
    view { text "blog" {} }
    on {
        .Bad -> { store.Bad() }
    }
}
"#;
    let diags = compile_units(
        &[unit("app", "app", app), unit("app", "blog_store", store)],
        "app::app",
    )
    .expect_err("wrong record type in ?Article must fail");
    assert!(
        diags.iter().any(|d| d.code == "source.type-mismatch"),
        "expected source.type-mismatch, got: {diags:?}"
    );
}

#[test]
fn bare_store_list_with_object_lit_pushes_projects_to_dyn_list() {
    let store = r#"
store GridStore {
    model {
        var cells = []
    }
    msg { Reset }
    on {
        .Reset -> {
            .cells = []
            .cells.push({ x: 1, kind: "empty" })
        }
    }
}
"#;
    let app = r#"
use grid_store: GridStore

widget App {
    msg { Reset }
    model { var ok bool = true }
    view { text "grid" {} }
    on {
        .Reset -> { store.Reset() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "grid_store", store)],
        "app::app",
    )
    .expect("bare list with anonymous ObjectLit pushes must project cleanly");
}

#[test]
fn bare_store_list_with_dynamic_assign_and_dynamic_push_projects_to_dyn_list() {
    let store = r#"
store ChatStore {
    model {
        var messages = []
    }
    msg { Load }
    on {
        .Load -> {
            let sr = json.parse("{\"items\":[],\"message\":{\"id\":1}}")
            .messages = sr.items
            .messages.push(sr.message)
        }
    }
}
"#;
    let app = r#"
use chat_store: ChatStore

widget App {
    msg { Load }
    model { var ok bool = true }
    view { text "chat" {} }
    on {
        .Load -> { store.Load() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "chat_store", store)],
        "app::app",
    )
    .expect("bare list with dynamic assignment + dynamic push must project cleanly");
}

#[test]
fn bare_store_list_with_helper_call_assign_projects_to_dyn_list() {
    let helper = r#"
pub fn make_rows() List {
    var out List = []
    return out
}
"#;
    let store = r#"
use helper: make_rows

store EditorStore {
    model {
        var rows = []
    }
    msg { Refresh }
    on {
        .Refresh -> {
            .rows = make_rows()
        }
    }
}
"#;
    let app = r#"
use editor_store: EditorStore

widget App {
    msg { Refresh }
    model { var ok bool = true }
    view { text "editor" {} }
    on {
        .Refresh -> { store.Refresh() }
    }
}
"#;
    compile_units(
        &[
            unit("app", "app", app),
            unit("app", "editor_store", store),
            unit("app", "helper", helper),
        ],
        "app::app",
    )
    .expect("bare list assigned from helper Call must project cleanly");
}

#[test]
fn bare_store_list_with_dyn_local_push_projects_to_dyn_list() {
    let store = r#"
store PendingStore {
    model {
        var pending = []
    }
    msg { Send }
    on {
        .Send -> {
            var p = json.parse("{\"id\":1,\"state\":\"sending\"}")
            .pending.push(p)
        }
    }
}
"#;
    let app = r#"
use pending_store: PendingStore

widget App {
    msg { Send }
    model { var ok bool = true }
    view { text "pending" {} }
    on {
        .Send -> { store.Send() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "pending_store", store)],
        "app::app",
    )
    .expect("bare list pushed with json.parse local must project cleanly");
}

#[test]
fn bare_store_list_with_mixed_dyn_and_scalar_int_push_projects_to_dyn_list() {
    let store = r#"
store DeckStore {
    model {
        var stock_cards = []
    }
    msg { Deal }
    on {
        .Deal -> {
            let snap = json.parse("{\"stock\":[1,2]}")
            .stock_cards = snap.stock
            var card_back int = 99
            .stock_cards.push(card_back)
        }
    }
}
"#;
    let app = r#"
use deck_store: DeckStore

widget App {
    msg { Deal }
    model { var ok bool = true }
    view { text "deck" {} }
    on {
        .Deal -> { store.Deal() }
    }
}
"#;
    compile_units(
        &[unit("app", "app", app), unit("app", "deck_store", store)],
        "app::app",
    )
    .expect("bare list mixing dynamic source and scalar int push must project cleanly");
}
