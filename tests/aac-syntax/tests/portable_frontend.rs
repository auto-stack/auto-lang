//! PLAN-1395: run the Auto syntax machine in AV with the scalar profile.
//! The reference recompiles the repository grammar independently of the
//! embedded program consumed by app.syntax_smoke.parse_case.
use ace_aac_syntax_conformance::run_case;
use ace_syntax_runtime::{
    lexer::CompiledScanner,
    parse::parse_snapshot,
    program::Budget,
    snapshot::{PageStore, Snapshot},
};
use std::{fmt::Write, rc::Rc};

const SOURCE: &str = "fn main() int { return 1 }";

fn reference(src: &str) -> String {
    let grammar = ace_syntax_grammar::compile_profile(
        include_str!("../../../grammars/auto-source.at"),
        "scalar",
    )
    .unwrap();
    let scanner = CompiledScanner::compile(&grammar).unwrap();
    let snapshot = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let parsed = parse_snapshot(&grammar, &scanner, &snapshot, &Budget::default()).unwrap();
    // As in the native oracle, Auto represents NO_FIELD and KIND_MISSING
    // with signed sentinels. The scalar fixtures use no other meta kinds.
    let tree = parsed
        .tree
        .canonical()
        .replace("4294967295", "-1")
        .replace("n4294967293!", "n-2!");
    let mut report = format!("CANON\n{tree}DIAGS\n");
    for diag in parsed.tree.diags {
        writeln!(report, "{}..{} {}", diag.start, diag.end, diag.message).unwrap();
    }
    report
}

fn parse(samples: &[&str]) -> String {
    // A recovery pair must run in order in the same Auto main.
    let calls = samples
        .iter()
        .map(|src| format!(r#"parse_case("scalar", {src:?})"#))
        .collect::<Vec<_>>()
        .join(" + ");
    let bytes =
        run_case("portable", "app.syntax_smoke.parse_case", &calls).expect("Auto parse on AV");
    String::from_utf8(bytes).unwrap()
}

#[test]
fn scalar_cst() {
    let expected = reference(SOURCE);
    assert!(expected.ends_with("DIAGS\n"));
    assert_eq!(parse(&[SOURCE]), expected);
}

#[test]
fn token_edit_invalidates_old_cst() {
    // CSTs encode token kinds and byte ranges. Change the width as well as the value.
    let edited = SOURCE.replace("return 1", "return 12");
    let actual = parse(&[&edited]);
    assert_ne!(actual, reference(SOURCE));
    assert_eq!(actual, reference(&edited));
}

#[test]
fn missing_close_reports_span_then_recovers() {
    let broken = SOURCE.strip_suffix('}').unwrap();
    let expected = reference(broken);
    assert!(
        expected.ends_with("DIAGS\n0..24 recovered at malformed `fn-item`\n"),
        "{expected}"
    );
    assert_eq!(parse(&[broken, SOURCE]), expected + &reference(SOURCE));
}

#[test]
fn truncated_scalar_program_is_refused() {
    let report = run_case(
        "truncated",
        "app.syntax_smoke.decode_truncated_case",
        r#"decode_truncated_case("scalar")"#,
    )
    .unwrap();
    assert_eq!(report, b"REFUSED 2"); // syntax_program.e_truncated
}

// PLAN-1422: shared M4 AACE corpus/comparator entrypoint under `ace-aac-frontend`.
// Downstream plans (1423-1426) append sibling submodules in `tests/m4/mod.rs`.
mod m4;
