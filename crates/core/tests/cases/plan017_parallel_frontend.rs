//! PLAN-017 dual-track parallel frontend conformance tests:
//! verifies Wave 0 (`#[script]`/`#[rust]` overlay, retired `tag`, `extern type`,
//! `use.rs`, `use.c`, `use.py`) across default, `autoparser-frontend`, and
//! `autoparser-shadow-diff` feature modes (zero silent fallback).

use ace_core::source::ast::Item;
use ace_core::source::cst::{
    parse_front, FrontBudget, FrontKind, FrontOutcome, FrontRequest,
};
use ace_core::source::SourceProfile;

fn parse_auto(src: &str) -> FrontOutcome {
    parse_front(FrontRequest {
        src,
        profile: SourceProfile::Auto,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    })
}

fn first_diag_tuple(outcome: &FrontOutcome) -> (String, String, usize, usize, String) {
    match outcome {
        FrontOutcome::Diag(ds) => {
            let d = ds.first().expect("at least one diagnostic");
            (
                d.stage.as_str().to_string(),
                d.code.clone(),
                d.span.start,
                d.span.end,
                d.message.clone(),
            )
        }
        other => panic!("expected diagnostic, got {other:?}"),
    }
}

#[test]
fn p017_wave0_file_mode_overlay_and_duplicate_diag() {
    let src_script = "#[script]\nfn main() int { return 42 }\n";
    match parse_auto(src_script) {
        FrontOutcome::Ok(ok) => {
            assert!(ok.source_metadata.pragmas.script.is_some());
            assert!(ok.source_metadata.pragmas.rust.is_none());
            assert_eq!(ok.program.items.len(), 1);
        }
        other => panic!("expected Ok for #[script], got {other:?}"),
    }

    let src_rust = "#[rust]\nfn main() int { return 1 }\n";
    match parse_auto(src_rust) {
        FrontOutcome::Ok(ok) => {
            assert!(ok.source_metadata.pragmas.rust.is_some());
            assert!(ok.source_metadata.pragmas.script.is_none());
        }
        other => panic!("expected Ok for #[rust], got {other:?}"),
    }

    let src_dup = "#[script]\n#[script]\nfn main() int { return 1 }\n";
    let tup = first_diag_tuple(&parse_auto(src_dup));
    assert_eq!(tup.0, "bind");
    assert_eq!(tup.1, "source.attribute-duplicate");
    assert_eq!((tup.2, tup.3), (12, 18));
    assert_eq!(tup.4, "duplicate file pragma `script`");
}

#[test]
fn p017_wave0_retired_tag_exact_diag() {
    let src = "// 中文\ntag Foo { A }\n";
    let tup = first_diag_tuple(&parse_auto(src));
    assert_eq!(tup.0, "text");
    assert_eq!(tup.1, "source.legacy-tag-declaration");
    let tag_start = src.find("tag").unwrap();
    assert_eq!((tup.2, tup.3), (tag_start, tag_start + 3));
    assert_eq!(tup.4, "the `tag` declaration was retired; use `enum`");
}

#[test]
fn p017_wave0_extern_type_and_foreign_imports() {
    let src = concat!(
        "// 头部注释\n",
        "extern type Handle\n",
        "use.rs math\n",
        "use.c <string.h>\n",
        "use.c custom_lib\n",
        "use.py numpy.linalg: norm, int, float\n",
        "fn main() int { return 0 }\n",
    );
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            assert_eq!(ok.program.items.len(), 6);
            match &ok.program.items[0] {
                Item::ExternType(et) => assert_eq!(et.name.name, "Handle"),
                other => panic!("expected ExternType, got {other:?}"),
            }
            match &ok.program.items[1] {
                Item::UseRs(u) => {
                    assert_eq!(u.lang, "rs");
                    assert_eq!(u.provider.name, "math");
                }
                other => panic!("expected UseRs(rs), got {other:?}"),
            }
            match &ok.program.items[2] {
                Item::UseRs(u) => {
                    assert_eq!(u.lang, "c");
                    assert_eq!(u.provider.name, "string.h");
                }
                other => panic!("expected UseRs(c <string.h>), got {other:?}"),
            }
            match &ok.program.items[3] {
                Item::UseRs(u) => {
                    assert_eq!(u.lang, "c");
                    assert_eq!(u.provider.name, "custom_lib");
                }
                other => panic!("expected UseRs(c custom_lib), got {other:?}"),
            }
            match &ok.program.items[4] {
                Item::UsePy(u) => {
                    let mods: Vec<&str> = u.module.iter().map(|i| i.name.as_str()).collect();
                    let mems: Vec<&str> = u.members.iter().map(|i| i.name.as_str()).collect();
                    assert_eq!(mods, vec!["numpy", "linalg"]);
                    assert_eq!(mems, vec!["norm", "int", "float"]);
                }
                other => panic!("expected UsePy, got {other:?}"),
            }
        }
        other => panic!("expected Ok, got {other:?}"),
    }

    let bad_rs = "use.zig fmt\n";
    let t_rs = first_diag_tuple(&parse_auto(bad_rs));
    assert_eq!(t_rs.0, "text");
    assert_eq!(t_rs.1, "source.use-rs.syntax");
    assert_eq!(
        t_rs.4,
        "`use.zig` is not a supported import; the imports are `use.rs`/`use.c`"
    );

    let bad_py = "use.zig math.core: add\n";
    let t_py = first_diag_tuple(&parse_auto(bad_py));
    assert_eq!(t_py.0, "text");
    assert_eq!(t_py.1, "source.use-py.syntax");
    assert_eq!(
        t_py.4,
        "`use.zig` is not the Python import; the spelling is `use.py <module>: <members>`"
    );
}

#[cfg(any(feature = "autoparser-frontend", feature = "autoparser-shadow-diff"))]
#[test]
fn p017_autoparser_static_dispatch_hits_auto_profile() {
    let g = ace_core::source::cst::profile_grammar(SourceProfile::Auto).expect("auto grammar");
    assert_eq!(
        g.program().identity.grammar_id.0,
        ace_frontend_autoparser::PILOT_GRAMMAR_ID
    );
    let dispatch = ace_frontend_autoparser::PilotDispatch::for_program(g.program());
    assert!(
        dispatch.static_hit,
        "PilotDispatch::for_program must take O(1) static path for SourceProfile::Auto"
    );
}

#[cfg(feature = "autoparser-shadow-diff")]
#[test]
fn p017_shadow_diff_negative_controls_fail_closed() {
    use ace_core::atom_text::{Diagnostic, Span, Stage};
    use ace_core::source::ast::{ExternTypeItem, Ident};
    use ace_frontend_autoparser::shadow_diff::{
        compare_diag_4tuple, compare_wave0_decl_outcome,
    };

    let d = Diagnostic::new(
        Stage::Text,
        "source.legacy-tag-declaration",
        "the `tag` declaration was retired; use `enum`",
        Span { start: 4, end: 7 },
    );
    let mut d_bad = d.clone();
    d_bad.code = "source.tampered".to_string();
    assert_eq!(
        compare_diag_4tuple("tag", &d, &d_bad).unwrap_err().field,
        "diag.code"
    );

    let item = Item::ExternType(ExternTypeItem {
        name: Ident {
            name: "Handle".to_string(),
            span: Span { start: 12, end: 18 },
        },
        span: Span { start: 0, end: 18 },
    });
    let mut item_bad = item.clone();
    if let Item::ExternType(ref mut et) = item_bad {
        et.name.name = "Tampered".to_string();
    }
    assert_eq!(
        compare_wave0_decl_outcome("extern-type", &Ok(item), &Ok(item_bad))
            .unwrap_err()
            .field,
        "extern_type.name"
    );
}
