//! PLAN-1206: OS-064 app frontdoor and binding root-cause regressions.

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile_main(units: &[PackageModuleInput]) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package(units, "app::app", LegacyWidgetAlias::Accept, &caps).map(|_| ())
}

fn assert_compiles(units: &[PackageModuleInput]) {
    if let Err(ds) = compile_main(units) {
        let rows: Vec<_> = ds
            .iter()
            .map(|d| (d.code.to_string(), d.message.as_str()))
            .collect();
        panic!("expected compilation to succeed, got: {rows:?}");
    }
}

/// A22 (`029-photo-gallery`): `Dyn.lower()` / `Dyn.upper()` on dynamic row fields,
/// plus negative control rejecting arguments to `.lower(1)`.
#[test]
fn p1206_dyn_text_case_methods_compile_and_reject_bad_arity() {
    let ok = r#"widget App {
    msg { Filter }
    model {
        var photos = []
        var hits int = 0
    }
    view { col { text .hits {} } }
    on {
        .Filter -> {
            var i int = 0
            while i < .photos.len() {
                let p = .photos[i]
                if p.title.lower().contains("sunset") && p.title.upper().contains("SUN") {
                    .hits = .hits + 1
                }
                i = i + 1
            }
        }
    }
}
"#;
    assert_compiles(&[unit("app", "app", ok)]);

    let bad_arity = ok.replace("p.title.lower()", "p.title.lower(1)");
    let err = compile_main(&[unit("app", "app", &bad_arity)])
        .expect_err("Dyn.lower(1) with unexpected argument must fail");
    assert!(err.iter().any(|d| d.code.starts_with("source.")), "{err:?}");
}

/// A21 (`020-music-player`): `view mini` event bindings referencing a bound Store's
/// message (`onclick: .PrevTrack`) rewrite to the prefixed Store message, while
/// unknown event targets remain rejected.
#[test]
fn p1206_named_view_store_event_binding_rewrites_and_rejects_unknown() {
    let store = r#"store PlayerStore {
    model { var cur int = 0 }
    on {
        .PrevTrack -> { .cur = .cur + 1 }
    }
}
"#;
    let app = r#"use player_store: PlayerStore

widget App {
    msg { Init }
    model { var dummy int = 0 }
    view { col { text .dummy {} } }
    view mini {
        row {
            button (onclick: .PrevTrack) { text "prev" {} }
        }
    }
    on { .Init -> {} }
}
"#;
    assert_compiles(&[unit("app", "app", app), unit("app", "player_store", store)]);

    let bad_app = app.replace(".PrevTrack", ".NoSuchMsg");
    let err = compile_main(&[unit("app", "app", &bad_app), unit("app", "player_store", store)])
        .expect_err("unknown message in view mini must be rejected");
    assert!(err.iter().any(|d| d.code.starts_with("source.")), "{err:?}");
}

/// A23 (`031-paint`) + D-1153-03: `while` indexing read-only `view_data` lists,
/// `for`/`while` reading/assigning model fields, and repeated helper calls in one handler.
#[test]
fn p1206_while_view_data_index_and_d1153_03_patterns_compile() {
    let src = r##"fn tag_it(s str) str { return s }

type Row { title str }

widget App {
    msg { Go }
    model {
        var palette = ["#111827", "#ffffff"]
        var rows List<Row> = [ Row { title: "a" } ]
        var cur str = "#111827"
        var shown str = ""
        var hits int = 0
    }
    view { col { text .shown {} } }
    on {
        .Go -> {
            let a str = tag_it(.cur)
            let b str = tag_it(.shown)
            .shown = a + b
            for r in .rows {
                .shown = .shown + r.title
            }
            var k int = 0
            while k < .palette.len() {
                if .palette[k] == .cur {
                    .hits = .hits + 1
                }
                k = k + 1
            }
        }
    }
}
"##;
    assert_compiles(&[unit("app", "app", src)]);

    let bad = src.replace(".palette[k]", ".no_such_list[k]");
    let err = compile_main(&[unit("app", "app", &bad)])
        .expect_err("unknown list field in while loop must be rejected");
    assert!(err.iter().any(|d| d.code.starts_with("source.")), "{err:?}");
}

/// Bucket A (`A04 / A17 / A26 / A27`): `loop`/`break`/`continue`, `store.field = expr`,
/// `[]T` widget params, `ext:` view entry key, and top-level `design { ... }`.
#[test]
fn p1206_bucket_a_frontdoor_constructs_compile_with_negatives() {
    let store = r#"store ChatStore {
    model {
        var show_list bool = false
        var secret str = ""
    }
}
"#;
    let row_types = "pub type Contact { id str }\n";
    let child = r#"use types: Contact

widget Sidebar(contacts: []Contact) {
    msg { Init }
    model { var dummy int = 0 }
    view {
        col {
            FileIcon (is_dir: true, ext: "txt", size: 36) {}
        }
    }
    on { .Init -> {} }
}
"#;
    let app = r#"use chat_store: ChatStore
use sidebar: Sidebar

design {
    theme: "Auto"
    mode: "light"
}

widget App {
    msg { Init }
    model {
        var local_secret str = "s"
        var sum int = 0
    }
    view {
        col {
            Sidebar(contacts: [])
            text .sum {}
        }
    }
    on {
        .Init -> {
            store.show_list = true
            store.secret = .local_secret
            var i int = 0
            loop {
                if i >= 4 {
                    break
                }
                i = i + 1
                if i == 2 {
                    continue
                }
                .sum = .sum + i
            }
        }
    }
}
"#;
    assert_compiles(&[
        unit("app", "app", app),
        unit("app", "chat_store", store),
        unit("app", "sidebar", child),
        unit("app", "types", row_types),
    ]);

    let bad_store_field = app.replace("store.show_list = true", "store.missing_field = true");
    let err = compile_main(&[
        unit("app", "app", &bad_store_field),
        unit("app", "chat_store", store),
        unit("app", "sidebar", child),
        unit("app", "types", row_types),
    ])
    .expect_err("assigning an undeclared store field must be rejected");
    assert!(
        err.iter().any(|d| d.code == "source.age.component-unsupported"),
        "{err:?}"
    );
}
