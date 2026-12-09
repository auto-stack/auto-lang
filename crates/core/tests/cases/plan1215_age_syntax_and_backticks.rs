//! PLAN-1215: Single-file AGE syntax (`A08`/`A09`) and `age-package` backtick FStr (`A30`).

use ace_core::source::age_component::compile_age_component;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{
    parse_package_source, PackageModuleInput, PACKAGES_CAPABILITY,
};
use ace_core::source::cst::FrontBudget;

fn compile_single(src: &str) -> Result<(), String> {
    compile_age_component(src, "app.at", LegacyWidgetAlias::Accept, &[])
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

/// A08 (`028-launcher`) & A09 (`039-syslog`): single-file `age-component` accepts `;`
/// after view entries and `for ... key:` loops, while still rejecting unknown bare tags
/// and malformed `key:` clauses.
#[test]
fn p1215_singlefile_view_entry_semi_and_for_key_compile_and_reject_bad_forms() {
    let ok_semi = r#"widget App {
    view {
        row {
            style: "w-full"; text "Launch" { style: "text-sm" }
        }
    }
}
"#;
    compile_single(ok_semi).expect("semicolon after view entry compiles on single-file lane");

    let bad_bare = ok_semi.replace(r#"text "Launch" { style: "text-sm" }"#, "bogustag");
    let err_bare = compile_single(&bad_bare).expect_err("unknown bare tag must still reject");
    assert!(
        err_bare.contains("bare-tag") || err_bare.contains("source.age"),
        "unexpected error: {err_bare}"
    );

    let ok_for_key = r#"widget App {
    view {
        col {
            for r in .rows key: r.i {
                text r.msg { style: "text-xs" }
            }
        }
    }
}
"#;
    compile_single(ok_for_key).expect("`for ... key:` compiles on single-file lane");

    let bad_for_key = ok_for_key.replace("key: r.i", "key:");
    compile_single(&bad_for_key).expect_err("empty `key:` clause must reject");
}

/// A30 (`auto-get`): `age-package` desugars backtick template strings `` `...` `` across
/// functions, handlers, view text, and `style_obj`, while preserving native `f"..."`
/// interpolation and rejecting unterminated backticks with original byte spans;
/// frozen `PackagesFace::Modules` still rejects backticks at `source.lex`.
#[test]
fn p1215_age_package_backticks_compile_and_preserve_fstr_and_modules_boundary() {
    let ok = r#"fn fmt_count(n int) str {
    return `${n} items`
}

widget App {
    msg { Ping }
    model {
        var count int = 2
        var pct int = 50
        var note str = ""
    }
    view {
        col {
            text `${.count} items` { style: "text-xs" }
            col (style_obj: { width: `${.pct}%` }) {
                button f"ok ${.count}" (title: "x") { onclick: .Ping }
            }
        }
    }
    on {
        .Ping -> {
            .note = `total=${fmt_count(.count)}`
        }
    }
}
"#;
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package(
        &[unit("app", "app", ok)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
    )
    .unwrap_or_else(|ds| panic!("age-package with backticks should compile: {ds:?}"));

    let unterminated = "fn bad() str {\n    return `unclosed ${x}\n}\n";
    let err = compile_age_package(
        &[unit("app", "app", unterminated)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
    )
    .expect_err("unterminated backtick must fail");
    assert_eq!(err[0].code, "source.fstr-syntax");
    assert_eq!(err[0].span.start, unterminated.find('`').unwrap());

    let frozen_err = parse_package_source(
        "fn bad() str {\n    return `hi`\n}\n",
        &caps,
        FrontBudget::WORK_OWNED_64MIB,
    )
    .expect_err("frozen PackagesModules backtick must fail");
    assert!(
        frozen_err.iter().any(|d| d.code == "source.lex"),
        "frozen PackagesModules must still reject backticks at source.lex, got: {frozen_err:?}"
    );
}
