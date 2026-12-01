//! PLAN-1177: checked whole-element record views and the explicit owned
//! spelling on the AC (AGE state-root) front door.
//!
//! **V-01 (positive)** — an owned record element read out of a `[]Row` list is
//! a borrowed view; `rows[i].clone()` is the explicit owned spelling and
//! lowers to a checked deep copy (`RecordClone`: owned fields cloned, scalars
//! copied). The result binds into an owned local / owned element slot and its
//! fields project as values.
//!
//! **V-02 (negative controls)** — the implicit materializing uses stay named
//! rejections: binding a whole-element view as a value (`source.view-escape`,
//! the PLAN-1146 guard), storing it into a text `List` slot
//! (`source.move-required`), returning it out of the element's lifetime, and
//! binding the copy into a different nominal record type. The explicit-copy
//! arm must not turn a true borrow escape into a silent clone.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        id: "main".into(),
        version: "1.0.0".into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(source: &str) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    compile_age_package_event_program(
        &[unit(source)],
        "app::main",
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

fn codes(source: &str) -> Vec<String> {
    compile(source)
        .expect_err("the shape must be rejected")
        .into_iter()
        .map(|d| d.code)
        .collect()
}

const ROWS: &str = r#"
type Item {
    name str
    count int
}

widget App {
    msg { Fill }
    model {
        var rows []Item = []
        var kept str = ""
        var count int = 0
    }
    view { text "x" {} }
    on {
        .Fill -> {
            .rows.push(Item { name: "alpha", count: 1 })
            .rows.push(Item { name: "beta", count: 2 })
        }
    }
}
"#;

fn page(on_body: &str, extra_model: &str) -> String {
    format!(
        r#"
type Item {{
    name str
    count int
}}

widget App {{
    msg {{ Fill, Run }}
    model {{
        var rows []Item = []
        var kept str = ""
        var count int = 0{extra_model}
    }}
    view {{ text "x" {{}} }}
    on {{
        .Fill -> {{
            .rows.push(Item {{ name: "alpha", count: 1 }})
            .rows.push(Item {{ name: "beta", count: 2 }})
        }}
        .Run -> {{
{on_body}
        }}
    }}
}}
"#
    )
}

/// V-01: the explicit owned copy of a whole-element record view compiles, and
/// the copy's fields project as values.
#[test]
fn an_explicit_clone_of_a_whole_element_view_binds_as_an_owned_copy() {
    let src = page(
        r#"            let one Item = .rows[0].clone()
            .kept = one.name
            .count = one.count
            let second Item = .rows[1].clone()
            .kept = second.name"#,
        "",
    );
    compile(&src).unwrap_or_else(|ds| panic!("`.clone()` must be a checked owned copy: {ds:?}"));
}

/// V-01: the copy also stores into an owned element slot (push / index store).
#[test]
fn an_explicit_clone_stores_into_an_owned_element_slot() {
    let push = page(
        r#"            var out []Item = []
            out.push(.rows[0].clone())
            .kept = out[0].name"#,
        "",
    );
    compile(&push).unwrap_or_else(|ds| panic!("push of a clone is an owned value: {ds:?}"));

    let set = page(
        r#"            var out []Item = [Item { name: "x", count: 0 }]
            out[0] = .rows[0].clone()
            .kept = out[0].name"#,
        "",
    );
    compile(&set).unwrap_or_else(|ds| panic!("element store of a clone is an owned value: {ds:?}"));
}

/// V-02: the implicit bind of a whole-element view as a value stays the
/// PLAN-1146 rejection (no silent clone).
#[test]
fn an_implicit_whole_element_bind_stays_a_view_escape() {
    let src = page(
        r#"            let one Item = .rows[0]
            .kept = one.name"#,
        "",
    );
    let found = codes(&src);
    assert!(
        found.iter().any(|c| c == "source.view-escape"),
        "expected source.view-escape, got {found:?}"
    );
}

/// V-02: the text-list slot keeps both the escape and the move rejection — a
/// record element is not copied into a text list (not even with `.clone()`,
/// which yields the record type, so the element type still differs).
#[test]
fn a_text_list_slot_keeps_the_named_rejection() {
    let implicit = page(
        r#"            .texts.push(.rows[0])"#,
        "\n        var texts List = []",
    );
    let found = codes(&implicit);
    assert!(
        found.iter().any(|c| c == "source.view-escape"),
        "expected source.view-escape, got {found:?}"
    );
    assert!(
        found.iter().any(|c| c == "source.move-required"),
        "expected source.move-required, got {found:?}"
    );

    let cloned = page(
        r#"            .texts.push(.rows[0].clone())"#,
        "\n        var texts List = []",
    );
    let found = codes(&cloned);
    assert!(
        found
            .iter()
            .any(|c| c == "source.type-mismatch" || c == "source.move-required"),
        "a record copy is still not a text element, got {found:?}"
    );
}

/// V-02: a whole-element view returned out of its list's lifetime stays an
/// escape (the callee would hold an alias).
#[test]
fn a_returned_whole_element_view_stays_an_escape() {
    let src = r#"
type Item {
    name str
    count int
}

fn first(items []Item) Item {
    return items[0]
}

widget App {
    msg { Run }
    model {
        var rows []Item = []
        var kept str = ""
    }
    view { text "x" {} }
    on {
        .Run -> {
            .kept = first(.rows).name
        }
    }
}
"#;
    let found = codes(src);
    assert!(
        found.iter().any(|c| c == "source.view-escape"),
        "expected source.view-escape, got {found:?}"
    );
}

/// V-02: the copy keeps its nominal type — binding it into another record
/// type is a named type rejection, not a re-typed clone.
#[test]
fn a_copy_into_another_record_type_is_rejected() {
    let src = r#"
type Item {
    name str
    count int
}

type Other {
    name str
    count int
}

widget App {
    msg { Fill, Run }
    model {
        var rows []Item = []
        var kept str = ""
    }
    view { text "x" {} }
    on {
        .Fill -> { .rows.push(Item { name: "alpha", count: 1 }) }
        .Run -> {
            let other Other = .rows[0].clone()
            .kept = other.name
        }
    }
}
"#;
    let found = codes(src);
    assert!(
        found
            .iter()
            .any(|c| c == "source.type-mismatch" || c == "source.view-escape"),
        "expected a named view/type rejection, got {found:?}"
    );
}

// Keep the shared fixture referenced so a future edit does not orphan it.
#[test]
fn the_fixture_page_compiles() {
    compile(ROWS).expect("the shared rows fixture compiles");
}