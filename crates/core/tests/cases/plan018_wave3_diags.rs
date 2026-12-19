//! PLAN-018 Wave 3 conformance & negative-control tests:
//! structural first-diagnostic 4-tuple parity across profile rejections,
//! retired `await`, fn/type header errors, `Walker` stmt/block/EOF errors,
//! and declarative `wave3_diags::HOST_DIAG_RULES`.

use ace_core::atom_text::{Diagnostic, Span, Stage};
use ace_core::source::cst::{parse_front, FrontBudget, FrontKind, FrontOutcome, FrontRequest};
use ace_core::source::SourceProfile;

fn parse_profile(profile: SourceProfile, src: &str) -> FrontOutcome {
    parse_front(FrontRequest {
        src,
        profile,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    })
}

fn first_diag(profile: SourceProfile, src: &str) -> Diagnostic {
    match parse_profile(profile, src) {
        FrontOutcome::Diag(ds) => ds.into_iter().next().expect("at least one diagnostic"),
        other => panic!("expected diagnostic for profile {profile:?} on `{src}`, got {other:?}"),
    }
}

#[test]
fn p018_w3_profile_rejections_and_retired_await() {
    // Retired `await` in Auto profile must emit exact migration hint.
    let d_await = first_diag(SourceProfile::Auto, "fn main() int {\n    await x\n}\n");
    assert_eq!(d_await.stage, Stage::Text);
    assert_eq!(d_await.code, "source.syntax");
    assert_eq!(d_await.message, "use `future.wait` to wait for a Future");

    // `while` on non-auto scalar profile must emit exact conditional-loop guidance.
    let d_while = first_diag(SourceProfile::Scalar, "fn main() int {\n    while true { return 1 }\n}\n");
    assert_eq!(d_while.stage, Stage::Text);
    assert_eq!(d_while.code, "source.unsupported");
    assert_eq!(
        d_while.message,
        "`while` is not part of this source profile; conditional loops use `for <condition> { ... }`"
    );

    // `static` at root must reject with exact record-profile guidance.
    let d_static = first_diag(SourceProfile::Record, "static fn foo() int { return 0 }\n");
    assert_eq!(d_static.stage, Stage::Text);
    assert_eq!(d_static.code, "source.unsupported");
    assert_eq!(
        d_static.message,
        "`static` is only legal before `fn` inside a `type` block of the record profile"
    );

    // Top-level unsupported ident word (`struct`) on core profile.
    let d_struct = first_diag(SourceProfile::Core, "struct Foo {}\n");
    assert_eq!(d_struct.stage, Stage::Text);
    assert_eq!(d_struct.code, "source.unsupported");
    assert!(d_struct.message.contains("`struct`"), "got {}", d_struct.message);

    // `for` on core profile.
    let d_for = first_diag(SourceProfile::Core, "fn main() int {\n    for x { return 0 }\n}\n");
    assert_eq!(d_for.stage, Stage::Text);
    assert_eq!(d_for.code, "source.unsupported");
    assert_eq!(d_for.message, "`for` is not part of this source profile");
}

#[test]
fn p018_w3_fn_type_header_and_walker_stmt_diags() {
    // Missing function name at EOF.
    let d_eof = first_diag(SourceProfile::Auto, "fn ");
    assert_eq!(d_eof.stage, Stage::Text);
    assert_eq!(d_eof.code, "source.syntax");
    assert!(
        d_eof.message.contains("function name") || d_eof.message.contains("end of file"),
        "got {}",
        d_eof.message
    );

    // Missing `(` after function name.
    let d_lparen = first_diag(SourceProfile::Auto, "fn foo int { return 0 }\n");
    assert_eq!(d_lparen.stage, Stage::Text);
    assert_eq!(d_lparen.code, "source.syntax");
    assert!(d_lparen.message.contains("`(`"), "got {}", d_lparen.message);

    // Invalid statement inside block triggers Walker/structural diagnostic.
    let d_stmt = first_diag(SourceProfile::Auto, "fn main() int {\n    return\n    )\n}\n");
    assert_eq!(d_stmt.stage, Stage::Text);
    assert_eq!(d_stmt.code, "source.syntax");
    assert!(d_stmt.span.end >= d_stmt.span.start);

    // Record `type` item header error.
    let d_type = first_diag(SourceProfile::Record, "type 123 {}\n");
    assert_eq!(d_type.stage, Stage::Text);
    assert_eq!(d_type.code, "source.syntax");
    assert!(d_type.span.start < d_type.span.end);
}

#[cfg(any(feature = "autoparser-frontend", feature = "autoparser-shadow-diff"))]
#[test]
fn p018_w3_declarative_diag_rules_and_quadruple_negative_controls() {
    let rules = ace_frontend_autoparser::WAVE3_HOST_DIAG_RULES;
    assert_eq!(rules.len(), 8);
    assert!(rules.iter().any(|r| r.code == "wave3.await.retired"));
    assert!(rules.iter().any(|r| r.code == "wave3.fn.syntax"));
    assert!(rules.iter().any(|r| r.code == "wave3.stmt.syntax"));
    assert_eq!(ace_frontend_autoparser::WAVE3_GRAMMAR_ID.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE3_SOURCE_HASH.len(), 64);

    let d1 = Diagnostic::new(
        Stage::Text,
        "source.syntax",
        "expected `(`",
        Span { start: 6, end: 9 },
    );
    assert!(
        ace_frontend_autoparser::shadow_diff::compare_first_diag_quadruple(
            "ctl",
            Some(&d1),
            Some(&d1)
        )
        .is_ok()
    );
    let mut d_msg = d1.clone();
    d_msg.message = "expected `)`".to_string();
    assert_eq!(
        ace_frontend_autoparser::shadow_diff::compare_first_diag_quadruple(
            "ctl",
            Some(&d1),
            Some(&d_msg)
        )
        .unwrap_err()
        .field,
        "diag.message"
    );
    assert_eq!(
        ace_frontend_autoparser::shadow_diff::compare_first_diag_quadruple(
            "ctl",
            Some(&d1),
            None
        )
        .unwrap_err()
        .field,
        "diag.presence"
    );
}
