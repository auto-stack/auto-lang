//! PLAN-1432 T-02: replay the seven M4 sample families through the entry
//! points their owners already run, and record how far each one actually
//! gets.
//!
//! Nothing here is a second execution path. Every family test calls the
//! module that owns the sample (`corpus`, `frontend`, `checked_events`,
//! `domain_rows`, `incremental`) or the runtime directly, so the replay sheet
//! cannot report a stage the owning lane does not reach. A family whose two
//! frontends disagree is frozen as a disagreement with the first differing
//! line; it is never folded into a summary pass.
//!
//! `FROZEN_REPLAY` is the sheet handed to the next host integrator: one row
//! per family with the corpus fixture's sample, what this file replays, the
//! negative, the real entry points, the executors, and what was observed.
//! `v03_*` mutates the sheet and real observations (delete a result,
//! substitute another sample's result, swap the executors) and requires each
//! mutation to be named.

use std::rc::Rc;

use ace_aac_syntax_conformance::BUDGET;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::resolve::resolve_with;
use ace_core::source::typecheck::typecheck_with;
use ace_core::source::SourceProfile;
use ace_syntax_grammar::compile_profile;
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::edit::incremental_reparse;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::parse_snapshot_with_ctx;
use ace_syntax_runtime::program::Budget as SyntaxBudget;
use ace_syntax_runtime::snapshot::{Edit, EditRequest, PageStore, Snapshot};
use auto_test_case::sha256::{hex as sha256_hex, sha256};
use serde_json::json;

use super::checked_events;
use super::corpus::{
    compare_frontends_with_expected, load_case_source_and_key, load_m4_pair_fixtures,
    run_handwritten_auto_av, run_rust_scalar_reference, ExecutionIdentity, ExpectedIdentity,
    FrontendExecutor, FrontendObservation, MismatchKind, ParseStage,
};
use super::domain_rows;
use super::frontend;
use super::incremental::chain_incremental;

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");

const RUST_ENTRY: &str = "ace_syntax_runtime::parse::parse_snapshot";
const HANDWRITTEN_ENTRY: &str = "app.syntax_smoke.parse_case";

const ORDINARY: &str = "av.parity.1078.baseline-value";
const ORDINARY_NEGATIVE: &str = "lang.02_basics_120_unclosed_brace";
const ALIAS: &str = "av.parity.1088.local-generic-alias-explicit";
const BORROW: &str = "av.parity.1086.mut-reborrow";
const INTERPOLATION: &str = "av.parity.1079.text-nul-and-format";
const AGE: &str = "av.parity.1095.node-ordinary-coexist";
const INCREMENTAL: &str = "av.parity.1096.source-mutation-sensitive";

/// The case file's own `exit:` oracle for `av.parity.1078.baseline-value`
/// (`2 + 3 * 4`), read independently of any AACE lane.
const ORDINARY_EXPECTED_VALUE: i32 = 14;

/// Deepest stage this plan verifies for a family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deepest {
    /// A computed value checked against the case file's own oracle.
    ExecutionValue,
    /// Dispatched events moved model cells to known values.
    CheckedEventState,
    /// The generated frontend's consumer output projects the source back.
    StructureReadback,
    /// An incremental edit equals a clean parse of the edited source.
    EditedResult,
    /// Only the Rust reference's tree, diagnostics and checked lane were run.
    RustLaneOnly,
}

impl Deepest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExecutionValue => "execution-value",
            Self::CheckedEventState => "checked-event-state",
            Self::StructureReadback => "structure-readback",
            Self::EditedResult => "edited-result",
            Self::RustLaneOnly => "rust-lane-only",
        }
    }
}

/// What the two frontends produced for the frozen sample:
/// `pair` names the comparator's mismatches (empty = identical), `checked`
/// is how far the Rust reference's checked lane took the source, and
/// `remaining` is how many dump lines still differ once unsigned node
/// sentinels are signed, so a formatting difference is never taken for a
/// tree difference or the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    pub pair: &'static [&'static str],
    pub checked: &'static str,
    pub remaining: usize,
}

/// One frozen row of the replay sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySpec {
    pub family: &'static str,
    /// The sample the corpus fixture freezes (its `case_id`).
    pub sample: &'static str,
    /// What this file actually runs when it is not `sample`.
    pub replayed: &'static str,
    pub negative: &'static str,
    pub entrypoint: &'static str,
    pub baseline_executor: FrontendExecutor,
    pub candidate_executor: FrontendExecutor,
    pub deepest: Deepest,
    pub observed: Observed,
    /// Stages the lanes do not reach here, each with the owner that owes it.
    pub unexecuted: &'static [(&'static str, &'static str)],
}

const SAME: &str = "";
const NO_CASE: &str = "none: language.suite.ad has no config-document case";

/// The corpus fixture freezes `av.parity.1095.node-ordinary-coexist` for the
/// AGE family; this file replays it and the PLAN-1430 Counter.
pub const FROZEN_REPLAY: &[ReplaySpec] = &[
    ReplaySpec {
        family: "ordinary_function",
        sample: ORDINARY,
        replayed: SAME,
        negative: ORDINARY_NEGATIVE,
        entrypoint: "corpus::run_rust_scalar_reference | corpus::run_handwritten_auto_av | frontend::run_rust_scalar_exec_i32",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        deepest: Deepest::ExecutionValue,
        observed: Observed {
            pair: &[],
            checked: "typecheck",
            remaining: 0,
        },
        unexecuted: &[("generated frontend", "PLAN-1423 / Parser-021")],
    },
    ReplaySpec {
        family: "alias",
        sample: ALIAS,
        replayed: SAME,
        negative: "ops.methods.1136.two-definitions-of-one-slot",
        entrypoint: "corpus::run_rust_scalar_reference | corpus::run_handwritten_auto_av | checked_stage",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        deepest: Deepest::RustLaneOnly,
        observed: Observed {
            pair: &["cst"],
            checked: "resolve",
            remaining: 35,
        },
        unexecuted: &[
            ("Rust/handwritten tree parity (scalar profile parses the alias as an error)", "PLAN-1423"),
            ("Rust checked lane past resolve (uninstantiated type parameter)", "PLAN-1425"),
            ("generated frontend", "PLAN-1423 / Parser-021"),
        ],
    },
    ReplaySpec {
        family: "borrow",
        sample: BORROW,
        replayed: SAME,
        negative: "refusal neighbours in borrows-moves.case.ad",
        entrypoint: "corpus::run_rust_scalar_reference | corpus::run_handwritten_auto_av | checked_stage",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        deepest: Deepest::RustLaneOnly,
        observed: Observed {
            pair: &["cst"],
            checked: "bind",
            remaining: 19,
        },
        unexecuted: &[
            ("Rust/handwritten tree parity (scalar profile parses the sample as an error)", "PLAN-1425"),
            ("Rust checked lane past bind (`.mut` arguments are outside the packages surface)", "PLAN-1425"),
            ("generated frontend", "PLAN-1423 / Parser-021"),
        ],
    },
    ReplaySpec {
        family: "interpolation",
        sample: INTERPOLATION,
        replayed: SAME,
        negative: "PLAN-1424 mismatched delimiter sample",
        entrypoint: "corpus::run_rust_scalar_reference | corpus::run_handwritten_auto_av | checked_stage",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        deepest: Deepest::RustLaneOnly,
        observed: Observed {
            pair: &["cst"],
            checked: "typecheck",
            remaining: 241,
        },
        unexecuted: &[
            ("Rust/handwritten tree parity: the two frontends recover the f-string sample as different trees", "PLAN-1424"),
            ("ten-column AST projection (not observed: the sample is a parse error on both sides under the scalar profile)", "PLAN-1424"),
            ("f-string capture wiring", "Parser-021"),
            ("generated frontend", "PLAN-1423 / Parser-021"),
        ],
    },
    ReplaySpec {
        family: "age",
        sample: AGE,
        replayed: "PLAN-1430 Counter (checked_events::COUNTER_SRC)",
        negative: "auto-ui s3 bad edit (T-03 host comparison)",
        entrypoint: "corpus::run_rust_scalar_reference | corpus::run_handwritten_auto_av | checked_events::counter_dispatch_trace",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        deepest: Deepest::CheckedEventState,
        observed: Observed {
            pair: &["cst"],
            checked: "bind",
            remaining: 14,
        },
        unexecuted: &[
            ("Rust/handwritten tree parity (scalar profile parses the node as an error)", "PLAN-1425"),
            ("Rust checked lane past bind (`view` is outside the scalar source surface)", "PLAN-1425"),
            ("AgeSession::send_args host", "auto-ui (T-03)"),
        ],
    },
    ReplaySpec {
        family: "config",
        sample: NO_CASE,
        replayed: "conf-a | conf-b (fixtures/aace-domain-rows, auto-parser@2f7175c)",
        negative: "domain_rows::v02_incomplete_byte_bases_refused_before_consumption",
        entrypoint: "domain_rows::config_readback",
        baseline_executor: FrontendExecutor::HandwrittenAutoAv,
        candidate_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::StructureReadback,
        observed: Observed {
            pair: &[],
            checked: "not-run: the generated frontend consumes, the Rust lane has no config case",
            remaining: 0,
        },
        unexecuted: &[("public corpus case", "PLAN-1425 / Parser-021")],
    },
    ReplaySpec {
        family: "incremental",
        sample: INCREMENTAL,
        replayed: SAME,
        negative: "syntax error step followed by repair",
        entrypoint: "ace_syntax_runtime::edit::incremental_reparse",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::RustReference,
        deepest: Deepest::EditedResult,
        observed: Observed {
            pair: &[],
            checked: "not-run: one runtime replays its own edits",
            remaining: 0,
        },
        unexecuted: &[("generated incremental entry", "PLAN-1426 / Parser-021")],
    },
];

fn spec(family: &str) -> &'static ReplaySpec {
    FROZEN_REPLAY
        .iter()
        .find(|s| s.family == family)
        .unwrap_or_else(|| panic!("frozen replay has no {family} row"))
}

fn fixture_families() -> Vec<&'static str> {
    load_m4_pair_fixtures().iter().map(|p| p.family).collect()
}

/// `(family, frozen case id)` of the corpus pairings; `None` where the
/// fixture has no case.
fn fixture_samples() -> Vec<(&'static str, Option<&'static str>)> {
    load_m4_pair_fixtures()
        .iter()
        .map(|p| (p.family, p.case_id))
        .collect()
}

/// Families a sheet leaves out, in fixture order.
pub fn missing_families<'a>(sheet: &[ReplaySpec], fixtures: &[&'a str]) -> Vec<&'a str> {
    fixtures
        .iter()
        .filter(|f| !sheet.iter().any(|s| s.family == **f))
        .copied()
        .collect()
}

/// Families whose row does not carry the sample the fixture freezes.
pub fn substituted_samples<'a>(
    sheet: &[ReplaySpec],
    fixtures: &[(&'a str, Option<&'a str>)],
) -> Vec<&'a str> {
    fixtures
        .iter()
        .filter(|(family, case)| {
            sheet.iter().any(|s| {
                &s.family == family
                    && match case {
                        None => !s.sample.starts_with("none:"),
                        Some(id) => s.sample != *id,
                    }
            })
        })
        .map(|(family, _)| *family)
        .collect()
}

fn exact(frontend: FrontendExecutor, entrypoint: &str) -> ExpectedIdentity {
    ExpectedIdentity::exact(
        frontend,
        entrypoint,
        env!("CARGO_PKG_VERSION"),
        ExecutionIdentity::current_platform(),
    )
}

/// Observe one corpus case through both frontends and compare under exact
/// identities. Returns the Rust observation, the handwritten one and the
/// comparator's mismatches.
fn observe_pair(case_id: &str) -> (FrontendObservation, FrontendObservation, Vec<MismatchKind>) {
    let (src, key) = load_case_source_and_key(case_id, "av");
    let rust = run_rust_scalar_reference(&src, &key);
    let handwritten = run_handwritten_auto_av("m4_1432_replay", &src, &key);
    let report = compare_frontends_with_expected(
        &exact(FrontendExecutor::RustReference, RUST_ENTRY),
        &exact(FrontendExecutor::HandwrittenAutoAv, HANDWRITTEN_ENTRY),
        None,
        &[rust.clone()],
        &[handwritten.clone()],
        None,
        false,
    );
    (rust, handwritten, report.mismatches)
}

fn canonical_cst(tree: &CstTree, snap: &Snapshot) -> String {
    let bytes = snap.read_bytes(0, snap.len()).expect("read snapshot bytes");
    format!(
        "SRC_SHA256={}\n{}\nDIAGS={}\n{:?}",
        sha256_hex(&sha256(&bytes)),
        tree.canonical(),
        tree.diags.len(),
        tree.diags
    )
}

/// The first line where two canonical dumps differ, with both sides.
fn first_difference(rust: &FrontendObservation, other: &FrontendObservation) -> String {
    rust.canonical_cst
        .lines()
        .zip(other.canonical_cst.lines())
        .enumerate()
        .find(|(_, (l, r))| l != r)
        .map(|(i, (l, r))| {
            let cut = |s: &str| s.chars().take(200).collect::<String>();
            format!(
                "first CST difference at line {i}: rust={:?} auto={:?}",
                cut(l),
                cut(r)
            )
        })
        .unwrap_or_else(|| "no differing line (one dump is a prefix of the other)".to_string())
}

/// Signed-integer form of a dump's unsigned node sentinels (`n4294967294`
/// is `-2` printed as `u32`). `corpus.rs` signs only `u32::MAX` itself.
fn signed_sentinels(dump: &str) -> String {
    let mut out = String::with_capacity(dump.len());
    let mut rest = dump;
    while let Some(at) = rest.find("n4") {
        let digits = rest[at + 1..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        out.push_str(&rest[..at]);
        if digits == 10 {
            if let Ok(value) = rest[at + 1..at + 1 + digits].parse::<u32>() {
                out.push_str(&format!("n{}", value as i32));
                rest = &rest[at + 1 + digits..];
                continue;
            }
        }
        out.push('n');
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
    out
}

/// How many lines still differ between the two dumps once the unsigned
/// sentinels are signed, and the first of those lines.
fn remaining_difference(
    rust: &FrontendObservation,
    other: &FrontendObservation,
) -> (usize, String) {
    let cut = |s: &str| s.chars().take(200).collect::<String>();
    let rust_signed = signed_sentinels(&rust.canonical_cst);
    let other_signed = signed_sentinels(&other.canonical_cst);
    let differences: Vec<(usize, (&str, &str))> = rust_signed
        .lines()
        .zip(other_signed.lines())
        .enumerate()
        .filter(|(_, (l, r))| l != r)
        .collect();
    let count = differences.len()
        + rust
            .canonical_cst
            .lines()
            .count()
            .abs_diff(other.canonical_cst.lines().count());
    let first = differences
        .first()
        .map(|(i, (l, r))| format!("first at line {i}: rust={:?} auto={:?}", cut(l), cut(r)))
        .unwrap_or_else(|| "none".to_string());
    (count, first)
}

/// How far the Rust reference's checked lane takes `src`: the stages of
/// `frontend::run_rust_scalar_exec_i32` up to type checking. Returns the
/// stage reached (`typecheck` when everything was accepted) and, when a stage
/// refused, its first diagnostic.
fn checked_stage(src: &str) -> (&'static str, Option<String>) {
    let inputs = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: "main".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    let bound = match bind_packages_auto(&inputs, "app::main", &caps, BUDGET) {
        Ok(bound) => bound,
        Err(d) => {
            return (
                "bind",
                Some(format!("{} {}", d.diagnostic.code, d.diagnostic.message)),
            )
        }
    };
    let resolved = match resolve_with(&bound.program, &caps, SourceProfile::Auto) {
        Ok(resolved) => resolved,
        Err(ds) => return ("resolve", Some(format!("{} {}", ds[0].code, ds[0].message))),
    };
    match typecheck_with(&resolved, SourceProfile::Auto) {
        Ok(()) => ("typecheck", None),
        Err(ds) => (
            "typecheck",
            Some(format!("{} {}", ds[0].code, ds[0].message)),
        ),
    }
}

/// Observe one family through both frontends and require the frozen outcome.
fn assert_frozen_pair(
    family: &'static str,
    case: &str,
) -> (FrontendObservation, FrontendObservation) {
    let frozen = spec(family);
    assert_eq!(frozen.sample, case);
    let (rust, handwritten, mismatches) = observe_pair(case);
    let kinds = mismatch_kinds(&mismatches);
    let (reached, refused) = checked_stage(&load_case_source_and_key(case, "av").0);
    println!(
        "M4_1432_FAMILY {family} rust_stage={} handwritten_stage={} pair_mismatches={kinds:?} \
         rust_checked_stage={reached} refused={refused:?} {}",
        rust.stage.as_str(),
        handwritten.stage.as_str(),
        first_difference(&rust, &handwritten)
    );
    let (remaining, remaining_first) = remaining_difference(&rust, &handwritten);
    println!("M4_1432_NORMALIZED {family} lines_still_differing={remaining} {remaining_first}");
    assert_eq!(
        remaining, frozen.observed.remaining,
        "{family}: lines still differing after signed sentinels"
    );
    assert_ne!(rust.stage, ParseStage::Unverified);
    assert_ne!(handwritten.stage, ParseStage::Unverified);
    assert_eq!(
        kinds, frozen.observed.pair,
        "{family}: the two frontends' outcome changed"
    );
    assert_eq!(
        reached, frozen.observed.checked,
        "{family}: the Rust checked lane's stage changed"
    );
    (rust, handwritten)
}

fn mismatch_kinds(mismatches: &[MismatchKind]) -> Vec<&'static str> {
    let name = |m: &MismatchKind| match m {
        MismatchKind::MissingKey { .. } => "missing",
        MismatchKind::DuplicateKey { .. } => "duplicate",
        MismatchKind::UnexpectedKey { .. } => "unexpected",
        MismatchKind::ExecutorSwap { .. } => "executor-swap",
        MismatchKind::KeyBindingMismatch { .. } => "key-binding",
        MismatchKind::IdentityMismatch { .. } => "identity",
        MismatchKind::StageMismatch { .. } => "stage",
        MismatchKind::LosslessMismatch { .. } => "lossless",
        MismatchKind::CstMismatch { .. } => "cst",
        MismatchKind::DiagnosticCountMismatch { .. } => "diag-count",
        MismatchKind::SpanMismatch { .. } => "span",
        MismatchKind::DiagnosticMessageMismatch { .. } => "diag-message",
        MismatchKind::GeneratedUnverified { .. } => "generated-unverified",
    };
    mismatches.iter().map(name).collect()
}

// ---------------------------------------------------------------------------
// V-01: one test per family, each on its owner's real entry
// ---------------------------------------------------------------------------

#[test]
fn v01_ordinary_function_pair_and_checked_stage() {
    let (rust, _) = assert_frozen_pair("ordinary_function", ORDINARY);
    assert_eq!(rust.stage, ParseStage::ParseOk);
    assert!(rust.diagnostics.is_empty() && rust.lossless);
}

#[test]
fn v01_ordinary_function_reaches_execution_value() {
    let (src, _) = load_case_source_and_key(ORDINARY, "av");
    assert_eq!(
        frontend::run_rust_scalar_exec_i32(&src),
        ORDINARY_EXPECTED_VALUE,
        "the case file's own exit oracle"
    );
}

#[test]
fn v01_alias_replays_the_recorded_outcome() {
    assert_frozen_pair("alias", ALIAS);
}

#[test]
fn v01_borrow_replays_the_recorded_outcome() {
    assert_frozen_pair("borrow", BORROW);
}

#[test]
fn v01_interpolation_replays_the_recorded_outcome() {
    assert_frozen_pair("interpolation", INTERPOLATION);
}

#[test]
fn v01_age_checked_events_move_the_model_cells() {
    assert_frozen_pair("age", AGE);
    let trace: Vec<(&str, Vec<i32>, Vec<i32>)> = checked_events::counter_dispatch_trace()
        .into_iter()
        .map(|(m, a, c)| (m, a, c))
        .collect();
    assert_eq!(
        trace,
        vec![
            ("init", vec![], vec![0, 0]),
            ("Add", vec![7], vec![7, 7]),
            ("Add", vec![5], vec![12, 5]),
            ("Reset", vec![], vec![0, 0]),
        ],
        "Counter: 7 then 5 move (count, last) to (12, 5)"
    );
}

#[test]
fn v01_config_structure_readback_on_both_mappings() {
    for label in ["conf-a", "conf-b"] {
        let (out, projected) = domain_rows::config_readback(label);
        assert!(out.contains("DR|rc=0 "), "{label}: {out}");
        let (designated, other) = if label == "conf-a" {
            ("role=cfg-entry kind=cfg-pair", "role=cfg-setting")
        } else {
            ("role=cfg-setting kind=cfg-pair", "role=cfg-entry")
        };
        let decls = out
            .split("DR|")
            .nth(1)
            .unwrap_or("")
            .split("DICT|")
            .next()
            .unwrap_or("");
        assert!(decls.contains(designated), "{label}: {out}");
        assert!(!decls.contains(other), "{label}: {out}");
        assert_eq!(projected, "name: \"fixture-deps\"", "{label}: {out}");
        // Replay must reproduce the same read-back.
        assert_eq!(domain_rows::config_readback(label), (out, projected));
    }
}

#[test]
fn v01_incremental_edit_equals_clean_parse_after_an_error_step() {
    let frozen = spec("incremental");
    assert_eq!(frozen.sample, INCREMENTAL);
    let program =
        compile_profile(AUTO_SOURCE_GRAMMAR, "scalar").expect("compile auto-source scalar profile");
    let scanner = CompiledScanner::compile(&program).expect("compile scanner");
    let store = Rc::new(PageStore::new());
    let (src, _key) = load_case_source_and_key(INCREMENTAL, "av");
    assert!(
        src.ends_with("}\n"),
        "the sample ends with a closing brace and a newline"
    );
    let brace = src.len() - 2;

    let cold = |snap: &Snapshot| {
        parse_snapshot_with_ctx(&program, &scanner, snap, &SyntaxBudget::default(), None)
            .expect("cold parse")
    };
    let edit = |base: &Snapshot, start: usize, end: usize, insert: &[u8]| {
        let edit = Edit {
            start: start as u64,
            end: end as u64,
            insert: insert.to_vec(),
        };
        let next = base
            .edit(&EditRequest {
                base_revision: base.revision(),
                edits: vec![edit.clone()],
            })
            .expect("snapshot edit");
        (next, edit)
    };

    let s0 = Snapshot::from_text(&store, &src);
    let o0 = cold(&s0);
    assert!(o0.tree.diags.is_empty(), "{:?}", o0.tree.diags);
    // Step 1 (error): drop the closing brace.
    let (s1, e1) = edit(&s0, brace, brace + 1, b"");
    let inc1 = incremental_reparse(
        &program,
        &scanner,
        &o0,
        &s0,
        &s1,
        &[e1],
        &SyntaxBudget::default(),
    )
    .expect("error step");
    let cold1 = cold(&s1);
    assert_eq!(
        canonical_cst(&inc1.tree, &s1),
        canonical_cst(&cold1.tree, &s1),
        "error step diverged from the clean parse"
    );
    assert!(
        !cold1.tree.diags.is_empty(),
        "the dropped brace must diagnose"
    );

    let error_reused = inc1.reused_decls;
    // Step 2 (repair), chained from the incremental state of step 1.
    let (s2, e2) = edit(&s1, brace, brace, b"}");
    let inc2 = incremental_reparse(
        &program,
        &scanner,
        &chain_incremental(inc1),
        &s1,
        &s2,
        &[e2],
        &SyntaxBudget::default(),
    )
    .expect("repair step");
    let cold2 = cold(&s2);
    inc2.tree.assert_lossless(&s2).expect("repair lossless");
    assert_eq!(
        canonical_cst(&inc2.tree, &s2),
        canonical_cst(&cold2.tree, &s2)
    );
    assert_eq!(s2.read_bytes(0, s2.len()).unwrap(), src.as_bytes());
    // Back at the original source: the chained result equals the first parse.
    assert_eq!(
        canonical_cst(&cold2.tree, &s2),
        canonical_cst(&o0.tree, &s0)
    );
    assert!(cold2.tree.diags.is_empty());
    // Observed on this runtime: the repair step reports no reused
    // declaration although `fn twice` is untouched (the same holds for the
    // error step). The trees are equal, so this is a reuse-accounting
    // finding for PLAN-1426, frozen here rather than asserted away.
    println!(
        "M4_1432_INCREMENTAL reused error_step={} repair_step={}",
        error_reused, inc2.reused_decls
    );
    assert_eq!(
        (error_reused, inc2.reused_decls),
        (0, 0),
        "update when the runtime reuses `fn twice` across these steps"
    );
}

// ---------------------------------------------------------------------------
// V-01: the sheet is complete and bound to the frozen fixtures
// ---------------------------------------------------------------------------

#[test]
fn v01_replay_sheet_covers_every_family_with_frozen_samples() {
    let families = fixture_families();
    let samples = fixture_samples();
    assert_eq!(families.len(), 7, "{families:?}");
    assert!(missing_families(FROZEN_REPLAY, &families).is_empty());
    assert!(substituted_samples(FROZEN_REPLAY, &samples).is_empty());
    for row in FROZEN_REPLAY {
        // The Rust reference is the baseline wherever two frontends are
        // compared; a row whose two sides are the same runtime replays one
        // runtime only and names it in the entry point.
        if row.observed.checked.starts_with("not-run") {
            continue;
        }
        if row.candidate_executor == FrontendExecutor::RustReference {
            assert!(
                row.entrypoint.starts_with("ace_syntax_runtime::"),
                "{}",
                row.family
            );
        } else {
            assert_eq!(
                row.baseline_executor,
                FrontendExecutor::RustReference,
                "{}",
                row.family
            );
        }
        assert!(!row.entrypoint.is_empty() && !row.negative.is_empty());
        if row.replayed != SAME {
            assert!(
                row.unexecuted
                    .iter()
                    .any(|(what, _)| what.contains("parity")),
                "{}: replaying {:?} instead of the fixture sample must be listed",
                row.family,
                row.replayed
            );
        }
    }
    let ordinary = load_m4_pair_fixtures()
        .into_iter()
        .find(|p| p.case_id == Some(ORDINARY))
        .expect("ordinary function fixture");
    assert_eq!(ordinary.status, "paired_rust_and_handwritten_av");

    if let Some(dir) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        let rows: Vec<_> = FROZEN_REPLAY
            .iter()
            .map(|s| {
                json!({
                    "family": s.family,
                    "fixture_sample": s.sample,
                    "replayed": if s.replayed == SAME { s.sample } else { s.replayed },
                    "negative": s.negative,
                    "entrypoint": s.entrypoint,
                    "baseline_executor": s.baseline_executor.as_str(),
                    "candidate_executor": s.candidate_executor.as_str(),
                    "deepest_verified_stage": s.deepest.as_str(),
                    "observed": {
                        "frontend_pair_mismatches": s.observed.pair,
                        "rust_checked_stage": s.observed.checked,
                        "lines_differing_after_signed_sentinels": s.observed.remaining,
                    },
                    "unexecuted": s.unexecuted.iter()
                        .map(|(what, owner)| json!({"what": what, "owner": owner}))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        let sheet = json!({ "schema": "m4-consumer-replay-sheet/1", "rows": rows });
        let out = std::path::PathBuf::from(dir).join("m4-consumer-replay-sheet.json");
        std::fs::write(&out, serde_json::to_vec_pretty(&sheet).expect("sheet json"))
            .unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
    }
}

// ---------------------------------------------------------------------------
// V-03: delete, substitute and swap are each named; restoring is clean
// ---------------------------------------------------------------------------

#[test]
fn v03_sheet_rejects_a_deleted_row_and_a_substituted_sample() {
    let families = fixture_families();
    let samples = fixture_samples();

    // Delete: each single-row deletion is reported by family.
    for (index, row) in FROZEN_REPLAY.iter().enumerate() {
        let mut deleted = FROZEN_REPLAY.to_vec();
        deleted.remove(index);
        assert_eq!(
            missing_families(&deleted, &families),
            vec![row.family],
            "deleting the {} row",
            row.family
        );
    }

    // Substitute: another family's sample under this family is reported.
    let mut substituted = FROZEN_REPLAY.to_vec();
    substituted[1].sample = BORROW;
    assert_eq!(
        substituted_samples(&substituted, &samples),
        vec!["alias"],
        "the borrow sample is not the frozen alias sample"
    );
    substituted[1].sample = ALIAS;
    assert!(substituted_samples(&substituted, &samples).is_empty());
    // A fabricated Config case id is reported too.
    substituted[5].sample = "av.parity.0000.nonexistent-config";
    assert_eq!(substituted_samples(&substituted, &samples), vec!["config"]);

    // Restored sheet.
    assert!(missing_families(FROZEN_REPLAY, &families).is_empty());
    assert!(substituted_samples(FROZEN_REPLAY, &samples).is_empty());
}

fn compare_against_rust(
    rust: &FrontendObservation,
    candidate: &[FrontendObservation],
) -> Vec<MismatchKind> {
    compare_frontends_with_expected(
        &exact(FrontendExecutor::RustReference, RUST_ENTRY),
        &exact(FrontendExecutor::HandwrittenAutoAv, HANDWRITTEN_ENTRY),
        None,
        std::slice::from_ref(rust),
        candidate,
        None,
        false,
    )
    .mismatches
}

#[test]
fn v03_comparator_names_delete_substitute_and_executor_swap() {
    let (rust, handwritten, mismatches) = observe_pair(ORDINARY);
    assert!(mismatches.is_empty(), "{mismatches:?}");
    assert!(compare_against_rust(&rust, &[handwritten.clone()]).is_empty());
    assert_eq!(rust.stage, ParseStage::ParseOk);

    // Negative sample for the substitution: the missing right brace keeps
    // its stage and span on both frontends.
    let (broken_rust, broken, broken_mismatches) = observe_pair(ORDINARY_NEGATIVE);
    assert!(broken_mismatches.is_empty(), "{broken_mismatches:?}");
    assert_eq!(broken_rust.stage, ParseStage::ParseError);
    assert!(!broken.diagnostics.is_empty());

    // Delete the result.
    let deleted = compare_against_rust(&rust, &[]);
    assert!(matches!(
        deleted.as_slice(),
        [MismatchKind::MissingKey { .. }]
    ));

    // Substitute: the negative sample's tree presented as the valid sample.
    let mut substituted = broken.clone();
    substituted.key = rust.key.clone();
    let kinds = mismatch_kinds(&compare_against_rust(&rust, &[substituted]));
    assert!(
        kinds.contains(&"stage") && kinds.contains(&"cst"),
        "a wrong result under the right key: {kinds:?}"
    );

    // Old package: the Auto side built from another grammar, by identity.
    let mut stale = handwritten.clone();
    stale.identity.grammar_sha256 = sha256_hex(&sha256(b"an older auto-source grammar"));
    let kinds = mismatch_kinds(&compare_against_rust(&rust, &[stale]));
    assert!(matches!(kinds.as_slice(), ["identity"]), "{kinds:?}");

    // Moved diagnostic: the negative's first diagnostic reported one byte
    // later, still as an error with the same count and text.
    let mut moved = broken_rust.clone();
    moved.identity.frontend = FrontendExecutor::HandwrittenAutoAv;
    moved.identity.entrypoint = HANDWRITTEN_ENTRY.to_string();
    let first = &mut moved.diagnostics[0];
    first.start += 1;
    first.end += 1;
    let kinds = mismatch_kinds(&compare_against_rust(&broken_rust, &[moved]));
    assert!(matches!(kinds.as_slice(), ["span"]), "{kinds:?}");

    // Swap the executors: the Rust observation offered as the Auto side.
    let swapped = compare_against_rust(&rust, &[rust.clone()]);
    assert!(matches!(
        swapped.as_slice(),
        [MismatchKind::ExecutorSwap { .. }]
    ));

    // Restore the current pair.
    assert!(compare_against_rust(&rust, &[handwritten]).is_empty());
}
