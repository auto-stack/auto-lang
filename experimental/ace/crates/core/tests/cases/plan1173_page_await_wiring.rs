//! PLAN-1173: checked page-derivation `.await` wiring and `031-image`
//! `future.clone` attribution on the AC (AGE package event) front door.
//!
//! **V-01 (positive)** — deferred (`~T`) `back::api` clients awaited explicitly
//! in both value position (`.cards = all_cards().await`, `let s = open_file(...).await`)
//! and bare statement position (`create_card("hi").await`) cross package
//! derivation (`compile_age_package_event_program`) without marking the handler
//! `body_foreign`.
//!
//! **V-02 (negative controls)** — missing `.await` in an assignment fails as
//! `source.type-mismatch` (`found future`); missing `.await` on a bare
//! statement fails as `source.age.await` instead of silently discarding the
//! future; `.await` on a non-deferred value fails as `source.age.await`.
//!
//! **V-03 (`031-image` attribution)** — `let session = open_file("a.png")`
//! without `.await` followed by `.session_id = session` reproduces the exact
//! pre-fix diagnostic `no builtin method `clone` on receiver type future`,
//! while adding `.await` compiles cleanly.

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
) -> Result<ace_core::source::age_package::PackageEventChecked, Vec<ace_core::atom_text::Diagnostic>>
{
    compile_age_package_event_program(
        units,
        entry,
        LegacyWidgetAlias::Accept,
        &[
            PACKAGES_CAPABILITY.to_string(),
            "ac.runtime.text.v1".to_string(),
            "json.value/1".to_string(),
            "http.client/1".to_string(),
        ],
        None,
        true,
    )
}

fn compile_err(
    units: &[PackageModuleInput],
    entry: &str,
    why: &str,
) -> Vec<ace_core::atom_text::Diagnostic> {
    compile_units(units, entry).map(|_| ()).expect_err(why)
}

const BACK_API: &str = r#"
pub type Card {
    id int
    title Str
}

pub fn all_cards() ~List<Card> {
    let wire = Http.get_json("auto:back:/api/cards")
    var out List<Card> = []
    if wire != nil {
        out.push(Card { id: 1, title: "seed" })
    }
    return out
}

pub fn create_card(title str) ~Card {
    let _wire = Http.post_json("auto:back:/api/cards", title)
    return Card { id: 2, title: "created" }
}

pub fn open_file(path str) ~Str {
    return Http.post_json("auto:back:/api/open", path)
}

pub fn current_uri(session str) ~Str {
    return Http.get("auto:back:/api/uri?s=" + session)
}

pub fn request_view(session str) ~bool {
    let _wire = Http.post_json("auto:back:/api/view", session)
    return true
}

pub fn sync_count() int {
    return 7
}
"#;

/// V-01: explicit `.await` in both assignment and bare-statement positions
/// crosses store inlining and package event derivation cleanly.
#[test]
fn explicit_await_in_assign_and_bare_stmt_derives_through_package() {
    let store = r#"
use back.api: all_cards, create_card, Card

store BoardStore {
    model {
        var cards List<Card> = []
        var loading bool = false
    }
    msg { Init, AddCard(str) }
    on {
        .Init -> {
            .loading = false
            .cards = all_cards().await
        }
        .AddCard(title str) -> {
            create_card(title.clone()).await
            .cards = all_cards().await
        }
    }
}
"#;
    let app = r#"
use board_store: BoardStore
use back.api: all_cards, create_card, Card

widget App {
    msg { Init, Add(str) }
    model {
        var ok bool = true
    }
    view { text "board" {} }
    on {
        .Init -> { store.Init() }
        .Add(title str) -> { store.AddCard(title) }
    }
}
"#;
    let units = vec![
        unit("app", "app", app),
        unit("app", "board_store", store),
        unit("back", "api", BACK_API),
    ];
    let checked = compile_units(&units, "app::app")
        .expect("explicit `.await` in assignment and bare statement must compile");
    assert!(
        checked.handlers.iter().any(|h| h.msg == "Add"),
        "Add handler must be derived (not dropped as body_foreign): {:?}",
        checked.handlers.iter().map(|h| &h.msg).collect::<Vec<_>>()
    );
    assert!(
        checked.absent_handlers.is_empty(),
        "no handler should be marked absent: {:?}",
        checked.absent_handlers
    );
}

/// V-02 negative control: omitting `.await` in an assignment is rejected at
/// the checked boundary with `source.type-mismatch` (`found future`).
#[test]
fn missing_await_in_assignment_is_rejected_as_future_mismatch() {
    let app = r#"
use back.api: all_cards, Card

widget App {
    msg { Load }
    model {
        var cards List<Card> = []
    }
    view { text "board" {} }
    on {
        .Load -> {
            .cards = all_cards()
        }
    }
}
"#;
    let units = vec![unit("app", "app", app), unit("back", "api", BACK_API)];
    let diags = compile_err(&units, "app::app", "missing .await must fail");
    assert!(
        diags
            .iter()
            .any(|d| d.code == "source.type-mismatch" && d.message.contains("found future")),
        "expected future type-mismatch, got: {diags:?}"
    );
}

/// V-02 negative control: omitting `.await` on a bare deferred call statement
/// is rejected as `source.age.await` rather than silently discarded.
#[test]
fn missing_await_on_bare_statement_is_rejected_by_name() {
    let app = r#"
use back.api: create_card

widget App {
    msg { Add }
    model {
        var n int = 0
    }
    view { text "board" {} }
    on {
        .Add -> {
            create_card("hello")
            .n = .n + 1
        }
    }
}
"#;
    let units = vec![unit("app", "app", app), unit("back", "api", BACK_API)];
    let diags = compile_err(&units, "app::app", "unawaited bare statement must fail");
    assert!(
        diags.iter().any(|d| d.code == "source.age.await"),
        "expected source.age.await, got: {diags:?}"
    );
}

/// V-02 negative control: `.await` on a plain non-deferred value fails by name.
#[test]
fn await_on_non_deferred_value_is_rejected_by_name() {
    let app = r#"
use back.api: sync_count

widget App {
    msg { Go }
    model {
        var n int = 0
    }
    view { text "x" {} }
    on {
        .Go -> {
            .n = sync_count().await
        }
    }
}
"#;
    let units = vec![unit("app", "app", app), unit("back", "api", BACK_API)];
    let diags = compile_err(&units, "app::app", "await on plain int must fail");
    assert!(
        diags.iter().any(|d| d.code == "source.age.await"),
        "expected source.age.await, got: {diags:?}"
    );
}

/// V-03 (`031-image` attribution — negative vs positive control):
/// Without `.await`, `let session = open_file(...)` has type `future` and
/// `.session_id = session` triggers `wrap_owned_transfer` -> `session.clone()`,
/// reproducing `no builtin method `clone` on receiver type future`.
/// With explicit `.await`, the same shape compiles cleanly.
#[test]
fn image_viewer_future_clone_is_distinguished_by_explicit_await() {
    let broken = r#"
use back.api: open_file, current_uri, request_view

widget App {
    msg { Open }
    model {
        var session_id str = ""
        var media_src str = ""
    }
    view { text .status_or_empty {} }
    on {
        .Open -> {
            let session = open_file("pic.png")
            .session_id = session
            .media_src = current_uri(session)
        }
    }
}
"#
    .replace(".status_or_empty", "\"ok\"");

    let fixed = r#"
use back.api: open_file, current_uri, request_view

widget App {
    msg { Open }
    model {
        var session_id str = ""
        var media_src str = ""
    }
    view { text "ok" {} }
    on {
        .Open -> {
            let session = open_file("pic.png").await
            .session_id = session
            .media_src = current_uri(session).await
            request_view(.session_id).await
        }
    }
}
"#;

    let broken_diags = compile_err(
        &[unit("app", "app", &broken), unit("back", "api", BACK_API)],
        "app::app",
        "missing .await must reproduce the 031-image future.clone diagnostic",
    );
    assert!(
        broken_diags.iter().any(|d| d.code == "source.undefined"
            && d.message.contains("clone")
            && d.message.contains("future")),
        "expected 031-image future.clone rejection, got: {broken_diags:?}"
    );

    compile_units(
        &[unit("app", "app", fixed), unit("back", "api", BACK_API)],
        "app::app",
    )
    .expect("with explicit `.await`, the 031-image shape compiles cleanly");
}
