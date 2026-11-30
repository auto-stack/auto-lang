//! PLAN-1167 T-01b: a component whose model carries a `List` cell builds as a
//! state-root module.
//!
//! The list cell is the collections runtime's `Cell { bits, owned }` image in
//! the root; the element shapes are the ones the host read-back can describe
//! (scalar, owned `str`, record). Preparation (never inside a case): the text
//! runtime (`ACE_TEXT_RUNTIME_LIB`) and the in-process collections runtime
//! (`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`, the `collections-runtime-inprocess`
//! tool: the in-process variant whose fatal abort traps instead of exiting).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;

fn libs() -> Option<(String, String)> {
    let text = std::env::var("ACE_TEXT_RUNTIME_LIB").ok()?;
    let collections = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").ok()?;
    Some((text, collections))
}

fn build(source: &str, name: &str) -> Result<ace_native::acmod::AcmodProduct, String> {
    let Some((text, collections)) = libs() else {
        return Err("prepared runtimes are not set".to_string());
    };
    let dir = std::env::temp_dir().join(format!(
        "acmod-list-cell-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    ace_native::acmod::build_root(
        source,
        &format!("{name}.at"),
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        &dir,
        &[std::path::PathBuf::from(text), std::path::PathBuf::from(collections)],
    )
    .map_err(|error| format!("{error}"))
}

fn cells(product: &ace_native::acmod::AcmodProduct) -> Vec<(String, String, u32)> {
    product
        .cells
        .iter()
        .map(|cell| (cell.name.clone(), cell.spelling.clone(), cell.width))
        .collect()
}

fn skip_if_unprepared() -> bool {
    if libs().is_none() {
        eprintln!(
            "SKIP: ACE_TEXT_RUNTIME_LIB / ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB are not set"
        );
        return true;
    }
    false
}

/// A scalar-element list (`[]int`) builds and takes the 16-byte Cell image.
#[test]
fn a_scalar_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var rows []int = [1, 2]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_int").expect("scalar list cell builds");
    let cells = cells(&product);
    assert!(
        cells.iter().any(|(name, spelling, width)| name == "rows"
            && spelling == "[]int"
            && *width == 16),
        "{cells:?}"
    );
}

/// An owned `str` element list (`[]str`, the 012 shape) builds: elements filled
/// as TEXT nodes through `mn_coll_literal`.
#[test]
fn a_str_element_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var cities []str = ["Beijing", "London", "Paris"]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_str").expect("str element list cell builds");
    assert!(
        cells(&product)
            .iter()
            .any(|(name, spelling, width)| name == "cities" && spelling == "[]str" && *width == 16),
        "{:?}",
        cells(&product)
    );
}

/// A record element list (`[]Row`, the 024 shape) builds: elements filled as
/// RECORD nodes (`mn_coll_record_new` + `mn_coll_record_put`).
#[test]
fn a_record_element_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
type Row {
    m str
    desktop int
    mobile int
}

node ListCell {
    msg { Tick }
    model {
        var seed []Row = [Row { m: "Jan", desktop: 186, mobile: 80 }]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_record").expect("record element list cell builds");
    assert!(
        cells(&product)
            .iter()
            .any(|(name, spelling, width)| name == "seed" && spelling == "[]Row" && *width == 16),
        "{:?}",
        cells(&product)
    );
}