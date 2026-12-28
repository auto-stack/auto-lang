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
use super::corpus::{compare_frontends, ExecutionStatus};
use super::corpus::{
    compare_frontends_with_expected, load_case_source_and_key, load_m4_pair_fixtures,
    normalize_replay_sentinels, promote_verified_rows, run_handwritten_auto_av,
    run_rust_scalar_reference, ExecutionIdentity, ExpectedIdentity, FrontendExecutor,
    FrontendObservation, MismatchKind, ParseStage,
};
use super::domain_rows;
use super::frontend;
use super::incremental::chain_incremental;

#[path = "consumer_replay_generated.rs"]
mod generated_replay;
use generated_replay::GENERATOR_COMMIT;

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
#[allow(dead_code)]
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

/// PLAN-1452 applicable-profile observation for each family. `None` marks a
/// lane or profile that genuinely does not exist at this tree (never an
/// unexecuted placeholder for an applicable lane).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicableObserved {
    /// Profile configuration actually used for the applicable observation.
    pub config: &'static str,
    /// Frontend identity reported by the real generated adapter.
    pub generated_identity: &'static str,
    /// Strict admission result of the generated observation on the sample.
    pub strict: &'static str,
    /// CAP rows emitted by `frontend_observe_semantic_source`.
    pub captures: usize,
    /// Lines still differing between Rust reference and generated Auto after
    /// known sentinel normalization (`None` when the profile has no such
    /// Python-independent reference lane, as for config-document samples).
    pub rust_vs_generated_lines: Option<usize>,
    /// Lines still differing between handwritten Auto and generated Auto
    /// (`None` when the handwritten table does not carry this profile).
    pub handwritten_vs_generated_lines: Option<usize>,
    /// Actual runner behind the semantic/checked result (never inferred from
    /// a historical function name).
    pub pipeline_runner: &'static str,
    /// Observed positive result or stage reached.
    pub pipeline_result: &'static str,
    /// Observed negative / error recovery result.
    pub error_result: &'static str,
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
    /// Primary applicable profile configuration for the generated observation.
    pub config: &'static str,
    /// Original scalar baseline configuration retained as a separate column.
    pub baseline_config: &'static str,
    /// Locked generator commit for the generated bundle.
    pub generator: &'static str,
    /// Actual frontend / compile-entry identities used by this row.
    pub actual_runner: &'static str,
    pub entrypoint: &'static str,
    pub baseline_executor: FrontendExecutor,
    pub candidate_executor: FrontendExecutor,
    pub generated_executor: FrontendExecutor,
    pub deepest: Deepest,
    pub observed: Observed,
    pub applicable: ApplicableObserved,
    /// Stages the lanes do not reach here, each with the owner that owes it.
    pub unexecuted: &'static [(&'static str, &'static str)],
}

fn line_with<'a>(out: &'a str, prefix: &str) -> &'a str {
    out.lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| {
            panic!(
                "missing `{prefix}` line in output:{}",
                &out[..out.len().min(400)]
            )
        })
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    generated_replay::field(line, key)
}

fn handwritten_cst(out: &str) -> String {
    out.split_once("CANON\n")
        .and_then(|(_, rest)| rest.split_once("DIAGS\n"))
        .map(|(cst, _)| cst.trim_end().to_string())
        .unwrap_or_else(|| panic!("handwritten parse has no CANON/DIAGS section: {out}"))
}

fn handwritten_diags(out: &str) -> Vec<String> {
    out.split_once("DIAGS\n")
        .map(|(_, rest)| {
            rest.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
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
        config: "scalar",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av observation + generated pipeline (shared binding/typecheck/core HIR/base ABC); Rust reference and handwritten Auto on the scalar baseline",
        entrypoint: "frontend_observe_semantic_source | shared binding/typecheck/core_hir/base ABC | Rust ace-syntax-runtime scalar reference | handwritten app.syntax_smoke.parse_case",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::ExecutionValue,
        observed: Observed {
            pair: &[],
            checked: "typecheck",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "scalar",
            generated_identity: "generated-auto-av:auto-source/scalar",
            strict: "rc=30 rows=30 diags=0",
            captures: 0,
            rust_vs_generated_lines: Some(0),
            handwritten_vs_generated_lines: Some(0),
            pipeline_runner: "tests/aac-syntax/aace_generated_frontend.at::frontend_observe_semantic_source -> shared binding/typecheck/core_hir/base MIR/ABC",
            pipeline_result: "MIR 280 B ABC executed 14; constant 4->5 changed execution to 17",
            error_result: "unclosed brace: strict rc=-7, 0..24 recovered at malformed fn-item, no ABC",
        },
        unexecuted: &[("Windows/Aunix native execution", "M8.5")],
    },
    ReplaySpec {
        family: "alias",
        sample: ALIAS,
        replayed: SAME,
        negative: "ops.methods.1136.two-definitions-of-one-slot",
        config: "auto",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av observation (auto profile); AAC1053_GEN1_DIR Gen1 compile entry with handwritten aac frontend at this tree",
        entrypoint: "frontend_observe_semantic_source | AAC1053_GEN1_DIR aac1053-compile.exe (AAC1047_HIR=mir) | Rust auto reference | handwritten auto parse_case",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::ExecutionValue,
        observed: Observed {
            pair: &["cst"],
            checked: "resolve",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "auto",
            generated_identity: "generated-auto-av:auto-source/auto+auto-file-mode",
            strict: "rc=136 rows=136 diags=0",
            captures: 0,
            rust_vs_generated_lines: Some(0),
            handwritten_vs_generated_lines: Some(0),
            pipeline_runner: "AAC1053_GEN1_DIR m4-checked compile entry (Gen1 modules include handwritten aac semantic_frontend)",
            pipeline_result: "MIR/ABC valid; ABC executed 42",
            error_result: "two-definitions-of-one-slot: source.operator-ambiguous 0 110..113, no ABC",
        },
        unexecuted: &[
            ("Rust/handwritten scalar tree parity (scalar profile parses the alias as an error)", "PLAN-1423"),
            ("generated full semantic pipeline for generic aliases (Gen1 compile entry still uses handwritten aac frontend)", "PLAN-1454"),
            ("Windows/Aunix native execution", "M8.5"),
        ],
    },
    ReplaySpec {
        family: "borrow",
        sample: BORROW,
        replayed: SAME,
        negative: "av.parity.1086.mut-alias-rejected",
        config: "auto",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av observation (auto profile); AAC1053_GEN1_DIR Gen1 compile entry with handwritten aac frontend at this tree",
        entrypoint: "frontend_observe_semantic_source | AAC1053_GEN1_DIR aac1053-compile.exe (AAC1047_HIR=mir) | Rust auto reference | handwritten auto parse_case",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::ExecutionValue,
        observed: Observed {
            pair: &["cst"],
            checked: "bind",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "auto",
            generated_identity: "generated-auto-av:auto-source/auto+auto-file-mode",
            strict: "rc=113 rows=113 diags=0",
            captures: 0,
            rust_vs_generated_lines: Some(0),
            handwritten_vs_generated_lines: Some(0),
            pipeline_runner: "AAC1053_GEN1_DIR m4-checked compile entry (Gen1 modules include handwritten aac semantic_frontend)",
            pipeline_result: "MIR/ABC valid; ABC executed 42",
            error_result: "mut-alias-rejected: verify.mut-conflict 0 121..126, no ABC",
        },
        unexecuted: &[
            ("Rust/handwritten scalar tree parity (scalar profile parses the borrow sample as an error)", "PLAN-1425"),
            ("generated full semantic pipeline for mutable borrows (Gen1 compile entry still uses handwritten aac frontend)", "PLAN-1454"),
            ("Windows/Aunix native execution", "M8.5"),
        ],
    },
    ReplaySpec {
        family: "interpolation",
        sample: INTERPOLATION,
        replayed: SAME,
        negative: "PLAN-1424 mismatched delimiter sample",
        config: "auto",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av observation with real format captures (auto profile); Rust auto raw parse; handwritten auto parse_case",
        entrypoint: "frontend_observe_semantic_source | Rust auto parse_snapshot | handwritten auto parse_case",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::StructureReadback,
        observed: Observed {
            pair: &["cst"],
            checked: "typecheck",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "auto",
            generated_identity: "generated-auto-av:auto-source/auto+auto-file-mode",
            strict: "rc=813 rows=813 diags=0",
            captures: 1,
            rust_vs_generated_lines: Some(903),
            handwritten_vs_generated_lines: Some(1),
            pipeline_runner: "generated-auto-av frontend_observe_semantic_source (captures/AST); Gen1 compile entry (handwritten aac frontend) for checked result",
            pipeline_result: "capture 5056 363..365 = v=; AST flags 8/16 on format nodes; Gen1 MIR/ABC valid (console-printing sample not executed on AV here)",
            error_result: "malformed delimiter: strict rc=-7 diags=3, source.fstr-syntax 37..38, no captures",
        },
        unexecuted: &[
            ("Rust raw syntax CST normalizes no format text, so raw Rust/generated trees differ", "PLAN-1424 / Parser-021"),
            ("generated full semantic pipeline for f-string samples (Gen1 compile entry still uses handwritten aac frontend)", "PLAN-1454"),
            ("Windows/Aunix native execution", "M8.5"),
        ],
    },
    ReplaySpec {
        family: "age",
        sample: AGE,
        replayed: "PLAN-1430 Counter (checked_events::COUNTER_SRC)",
        negative: "auto-ui s3 bad edit (T-03 host comparison)",
        config: "age-h0",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av observation (age-h0; age-component for Counter); AAC1053_GEN1_DIR Gen1 compile entry with handwritten aac frontend; checked_events::counter_dispatch_trace",
        entrypoint: "frontend_observe_semantic_source | AAC1053_GEN1_DIR aac1053-compile.exe | checked_events::counter_dispatch_trace",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::HandwrittenAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::CheckedEventState,
        observed: Observed {
            pair: &["cst"],
            checked: "bind",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "age-h0",
            generated_identity: "generated-auto-av:auto-source/age-h0+auto-age",
            strict: "rc=63 rows=63 diags=0",
            captures: 0,
            rust_vs_generated_lines: Some(0),
            handwritten_vs_generated_lines: None,
            pipeline_runner: "AAC1053_GEN1_DIR Gen1 compile entry + checked_events::counter_dispatch_trace (1430)",
            pipeline_result: "1095 MIR/ABC valid; Counter (7,7)->(12,5)->reset (0,0); age-component Counter strict rc=147 rows=147 diags=0",
            error_result: "auto-ui s3 bad edit refused in 1432 host comparison; bad payload refusals covered by checked_events V-02 group",
        },
        unexecuted: &[
            ("Rust/handwritten scalar tree parity (scalar profile parses the node as an error)", "PLAN-1425"),
            ("handwritten age-h0 profile table (handwritten aac table carries aac+auto-file-mode)", "PLAN-1425 / Parser-021"),
            ("Windows/Aunix native execution", "M8.5"),
        ],
    },
    ReplaySpec {
        family: "config",
        sample: NO_CASE,
        replayed: "conf-a | conf-b (fixtures/aace-domain-rows, auto-parser@c72274c)",
        negative: "domain_rows::v02_incomplete_byte_bases_refused_before_consumption",
        config: "config-document",
        baseline_config: "config-document",
        generator: GENERATOR_COMMIT,
        actual_runner: "generated-auto-av config-document bundle via domain_rows::config_readback (conf-a/conf-b)",
        entrypoint: "domain_rows::config_readback | generated config-document bundle + auto-config overlay",
        baseline_executor: FrontendExecutor::HandwrittenAutoAv,
        candidate_executor: FrontendExecutor::GeneratedAutoAv,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::StructureReadback,
        observed: Observed {
            pair: &[],
            checked: "not-run: the generated frontend consumes, the Rust lane has no config case",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "config-document",
            generated_identity: "generated-auto-av:auto-source/config-document+auto-config (conf-a/conf-b role maps)",
            strict: "conf-a/conf-b domain_rows role readback rc=0, 15 decls",
            captures: 0,
            rust_vs_generated_lines: None,
            handwritten_vs_generated_lines: None,
            pipeline_runner: "domain_rows::config_readback (generated config-document bundle; conf-a/conf-b independent samples)",
            pipeline_result: "conf-a role=cfg-entry kind=cfg-pair; conf-b role=cfg-setting kind=cfg-pair; projected name: \"fixture-deps\"",
            error_result: "incomplete byte bases refused before consumption",
        },
        unexecuted: &[("public language-suite parity case (no config-document case exists)", "PLAN-1425 / Parser-021")],
    },
    ReplaySpec {
        family: "incremental",
        sample: INCREMENTAL,
        replayed: SAME,
        negative: "syntax error step followed by repair",
        config: "scalar",
        baseline_config: "scalar",
        generator: GENERATOR_COMMIT,
        actual_runner: "ace_syntax_runtime::edit::incremental_reparse (Rust scalar); generated-auto-av scalar cold observation for original/error/repair states",
        entrypoint: "ace_syntax_runtime::edit::incremental_reparse | generated scalar frontend_observe_semantic_source",
        baseline_executor: FrontendExecutor::RustReference,
        candidate_executor: FrontendExecutor::RustReference,
        generated_executor: FrontendExecutor::GeneratedAutoAv,
        deepest: Deepest::EditedResult,
        observed: Observed {
            pair: &[],
            checked: "not-run: one runtime replays its own edits",
            remaining: 0,
        },
        applicable: ApplicableObserved {
            config: "scalar",
            generated_identity: "generated-auto-av:auto-source/scalar",
            strict: "original/repair rc=60 rows=60 diags=0; error rc=-7 rows=0 diags=1",
            captures: 0,
            rust_vs_generated_lines: Some(0),
            handwritten_vs_generated_lines: Some(0),
            pipeline_runner: "ace_syntax_runtime incrementally chained error+repair vs clean parse; generated scalar cold observation on each state",
            pipeline_result: "incremental error and repair equal clean parse; generated cold parse equals Rust cold parse for all three states",
            error_result: "error step 36..69 recovered at malformed fn-item; repair restores original; reused=(0,0) recorded separately (PLAN-1453 owns continuous reuse/reopen)",
        },
        unexecuted: &[("generated continuous incremental reuse and reopen", "PLAN-1453")],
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
                        // `none:` must carry the exact named reason; any other
                        // `none:` spelling is a substituted explanation.
                        None => s.sample != NO_CASE,
                        Some(id) => s.sample != *id,
                    }
            })
        })
        .map(|(family, _)| *family)
        .collect()
}

/// Canonical `replayed` column expected for each frozen family. A tampered
/// `replayed` value (claiming another target/runner) is named by
/// `replayed_mismatches`.
pub fn expected_replayed(family: &str) -> Option<&'static str> {
    match family {
        "ordinary_function" | "alias" | "borrow" | "interpolation" | "incremental" => Some(SAME),
        "age" => Some("PLAN-1430 Counter (checked_events::COUNTER_SRC)"),
        "config" => Some("conf-a | conf-b (fixtures/aace-domain-rows, auto-parser@c72274c)"),
        _ => None,
    }
}

/// Families whose `replayed` column was tampered with or names another
/// family's replay target.
pub fn replayed_mismatches(sheet: &[ReplaySpec]) -> Vec<&'static str> {
    sheet
        .iter()
        .filter(|s| expected_replayed(s.family).map_or(true, |want| s.replayed != want))
        .map(|s| s.family)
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

/// How many lines still differ between the two dumps once the unsigned
/// sentinels are signed, and the first of those lines.
fn remaining_difference(
    rust: &FrontendObservation,
    other: &FrontendObservation,
) -> (usize, String) {
    let cut = |s: &str| s.chars().take(200).collect::<String>();
    let (rust_signed, _) = normalize_replay_sentinels(&rust.canonical_cst);
    let (other_signed, _) = normalize_replay_sentinels(&other.canonical_cst);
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

    // PLAN-1452 V-03: the generated scalar frontend cold-observes the same
    // original, error and repaired sources; each state must equal the
    // independent Rust reference and the handwritten scalar parse, with the
    // error diagnostic kept at its original byte span.
    let error_src = format!("{}{}", &src[..brace], &src[brace + 1..]);
    for (state, text, want_strict) in [
        ("original", src.as_str(), ("60", "60", "0")),
        ("error", error_src.as_str(), ("-7", "0", "1")),
        ("repair", src.as_str(), ("60", "60", "0")),
    ] {
        let out = generated_replay::observe_generated_syntax("scalar", text)
            .unwrap_or_else(|e| panic!("generated {state}: {e}"));
        let identity = line_with(&out, "IDENTITY|");
        assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
        assert_eq!(field(identity, "config"), Some("scalar"));
        let strict = line_with(&out, "STRICT|");
        assert_eq!(field(strict, "rc"), Some(want_strict.0), "{state}");
        assert_eq!(field(strict, "rows"), Some(want_strict.1), "{state}");
        assert_eq!(field(strict, "diags"), Some(want_strict.2), "{state}");
        let (gen_norm, unknown) =
            normalize_replay_sentinels(generated_replay::generated_cst(&out).trim_end());
        assert!(unknown.is_empty(), "{state}: unknown sentinels {unknown:?}");
        let gen_diags = generated_replay::generated_diags(&out);
        let (rust_cst, rust_diags) =
            generated_replay::reference_report("scalar", text).expect("Rust scalar reference");
        let (diff, first) = generated_replay::line_diff(&rust_cst.trim_end(), &gen_norm);
        assert_eq!(diff, 0, "{state}: Rust vs generated CST: {first}");
        assert_eq!(
            rust_diags, gen_diags,
            "{state}: Rust vs generated diagnostics"
        );
        let hw = generated_replay::observe_handwritten("scalar", text)
            .unwrap_or_else(|e| panic!("handwritten {state}: {e}"));
        let hw_cst = handwritten_cst(&hw);
        let (hdiff, hfirst) = generated_replay::line_diff(&hw_cst, &gen_norm);
        assert_eq!(hdiff, 0, "{state}: handwritten vs generated CST: {hfirst}");
        if state == "error" {
            assert_eq!(
                gen_diags,
                vec!["36..69 recovered at malformed `fn-item`".to_string()],
                "error step must keep its original byte span"
            );
        }
    }
    println!(
        "M4_1452_INCREMENTAL generated cold parity original/error/repair=0; reuse recorded separately={error_reused}/{}",
        inc2.reused_decls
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
    assert!(replayed_mismatches(FROZEN_REPLAY).is_empty());
    for row in FROZEN_REPLAY {
        assert_eq!(row.generator, GENERATOR_COMMIT, "{}", row.family);
        assert_eq!(row.generated_executor, FrontendExecutor::GeneratedAutoAv);
        assert!(!row.actual_runner.is_empty(), "{}", row.family);
        assert_eq!(row.config, row.applicable.config, "{}", row.family);
        assert!(
            ace_aac_syntax_conformance::m4_profiles::locked_profile(row.config).is_some(),
            "{}: unknown locked config {}",
            row.family,
            row.config
        );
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
                    "config": s.config,
                    "baseline_config": s.baseline_config,
                    "generator": s.generator,
                    "actual_runner": s.actual_runner,
                    "entrypoint": s.entrypoint,
                    "baseline_executor": s.baseline_executor.as_str(),
                    "candidate_executor": s.candidate_executor.as_str(),
                    "generated_executor": s.generated_executor.as_str(),
                    "deepest_verified_stage": s.deepest.as_str(),
                    "observed": {
                        "frontend_pair_mismatches": s.observed.pair,
                        "rust_checked_stage": s.observed.checked,
                        "lines_differing_after_signed_sentinels": s.observed.remaining,
                    },
                    "applicable": {
                        "config": s.applicable.config,
                        "generated_identity": s.applicable.generated_identity,
                        "strict": s.applicable.strict,
                        "captures": s.applicable.captures,
                        "rust_vs_generated_lines": s.applicable.rust_vs_generated_lines,
                        "handwritten_vs_generated_lines": s.applicable.handwritten_vs_generated_lines,
                        "pipeline_runner": s.applicable.pipeline_runner,
                        "pipeline_result": s.applicable.pipeline_result,
                        "error_result": s.applicable.error_result,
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

    // `none:` must carry the exact named reason, not a rewritten explanation.
    let mut bad_none = FROZEN_REPLAY.to_vec();
    bad_none[5].sample = "none: fabricated reason";
    assert_eq!(substituted_samples(&bad_none, &samples), vec!["config"]);
    bad_none[5].sample = NO_CASE;
    assert!(substituted_samples(&bad_none, &samples).is_empty());

    // Tampering `replayed` with another family's target is named.
    let mut bad_replayed = FROZEN_REPLAY.to_vec();
    bad_replayed[0].replayed = "PLAN-1430 Counter (checked_events::COUNTER_SRC)";
    assert_eq!(
        replayed_mismatches(&bad_replayed),
        vec!["ordinary_function"]
    );
    bad_replayed[0].replayed = SAME;
    assert!(replayed_mismatches(&bad_replayed).is_empty());

    // Restored sheet.
    assert!(missing_families(FROZEN_REPLAY, &families).is_empty());
    assert!(substituted_samples(FROZEN_REPLAY, &samples).is_empty());
    assert!(replayed_mismatches(FROZEN_REPLAY).is_empty());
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

// ---------------------------------------------------------------------------
// PLAN-1452 V-01/V-02: real generated front-end observations and the
// existing Gen1 compile entry on the seven families
// ---------------------------------------------------------------------------

/// `(rule, fixture)`: each corresponding row in `FROZEN_REPLAY`.
fn frozen_row(family: &str) -> &'static ReplaySpec {
    spec(family)
}

#[test]
fn v01_ordinary_generated_pipeline_executes_14_and_detects_constant_change() {
    let (src, _key) = load_case_source_and_key(ORDINARY, "av");
    let row = frozen_row("ordinary_function");
    assert_eq!(row.applicable.config, "scalar");
    assert_eq!(
        row.applicable.generated_identity,
        "generated-auto-av:auto-source/scalar"
    );

    let out = generated_replay::observe_generated_pipeline("scalar", &src, "mir")
        .expect("prepared generated scalar pipeline");
    let identity = line_with(&out, "IDENTITY|");
    assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
    assert_eq!(field(identity, "config"), Some("scalar"));
    assert_eq!(field(identity, "profile"), Some("scalar"));
    assert_eq!(field(identity, "generator"), Some(GENERATOR_COMMIT));
    assert_eq!(field(identity, "grammar_name"), Some("auto-source/scalar"));
    let locked = ace_aac_syntax_conformance::m4_profiles::locked_profile("scalar").unwrap();
    assert_eq!(field(identity, "grammar_id"), Some(locked.grammar_id));
    assert_eq!(field(identity, "source_hash"), Some(locked.source_hash));
    assert_eq!(field(identity, "modules").map(str::len), Some(64));

    let strict = line_with(&out, "STRICT|");
    assert_eq!(field(strict, "rc"), Some("30"));
    assert_eq!(field(strict, "rows"), Some("30"));
    assert_eq!(field(strict, "diags"), Some("0"));
    let observe = line_with(&out, "OBSERVE|");
    assert_eq!(field(observe, "rc"), Some("30"));
    assert_eq!(field(observe, "rows"), Some("30"));
    assert_eq!(field(observe, "diags"), Some("0"));
    assert_eq!(field(observe, "caps"), Some("0"));

    // Independent Rust/reference/handwritten comparison under the same
    // scalar profile: known node sentinels normalized, no content rewritten.
    let (gen_norm, unknown) =
        normalize_replay_sentinels(generated_replay::generated_cst(&out).trim_end());
    assert!(unknown.is_empty(), "unknown sentinels: {unknown:?}");
    let (rust_cst, rust_diags) =
        generated_replay::reference_report("scalar", &src).expect("Rust scalar reference");
    let (rdiff, rfirst) = generated_replay::line_diff(&rust_cst.trim_end(), &gen_norm);
    assert_eq!(rdiff, 0, "Rust vs generated scalar CST: {rfirst}");
    assert_eq!(rust_diags, generated_replay::generated_diags(&out));
    let hw = generated_replay::observe_handwritten("scalar", &src).expect("handwritten scalar");
    let (hdiff, hfirst) = generated_replay::line_diff(&handwritten_cst(&hw), &gen_norm);
    assert_eq!(hdiff, 0, "handwritten vs generated scalar CST: {hfirst}");

    // The generated observation feeds the real shared pipeline to checked
    // MIR and ABC; the case's own `exit:` oracle is 14.
    assert_eq!(
        generated_replay::pipe_line(&out),
        "PIPE|stage=ok|code=ok|rc=0|row=-|span=-|kind=-"
    );
    let hir = generated_replay::hir_document(&out).expect("MIR document");
    assert!(hir.starts_with("MIR aac.base-mir/1 280"), "{hir}");
    let abc14 = generated_replay::abc_hex(&out).expect("ABC for baseline");
    let v14 = generated_replay::execute_abc_hex(&abc14);
    assert_eq!(v14, Ok(ORDINARY_EXPECTED_VALUE));

    // Sensitive to the program body: changing `4` to `5` changes the value
    // and the produced ABC.
    let mutated = src.replace("2 + 3 * 4", "2 + 3 * 5");
    assert_ne!(mutated, src);
    let out_mut = generated_replay::observe_generated_pipeline("scalar", &mutated, "mir")
        .expect("prepared generated scalar pipeline (mutated)");
    assert_eq!(
        generated_replay::pipe_line(&out_mut),
        "PIPE|stage=ok|code=ok|rc=0|row=-|span=-|kind=-"
    );
    let abc17 = generated_replay::abc_hex(&out_mut).expect("ABC for mutated source");
    assert_ne!(abc14, abc17);
    assert_eq!(generated_replay::execute_abc_hex(&abc17), Ok(17));

    // Negative path: original stage, original diagnostic span, no new ABC.
    let (bad, _) = load_case_source_and_key(ORDINARY_NEGATIVE, "av");
    let out_bad = generated_replay::observe_generated_pipeline("scalar", &bad, "mir")
        .expect("prepared generated scalar pipeline (negative)");
    let strict_bad = line_with(&out_bad, "STRICT|");
    assert_eq!(field(strict_bad, "rc"), Some("-7"));
    assert_eq!(field(strict_bad, "rows"), Some("0"));
    assert_eq!(field(strict_bad, "diags"), Some("1"));
    assert_eq!(
        generated_replay::generated_diags(&out_bad),
        vec!["0..24 recovered at malformed `fn-item`".to_string()]
    );
    assert_eq!(
        generated_replay::pipe_line(&out_bad),
        "PIPE|stage=parse|code=source.syntax|rc=-7|row=-|span=0..24|kind=-"
    );
    assert!(
        generated_replay::abc_hex(&out_bad).is_none(),
        "error source must emit no ABC"
    );
    let (ref_bad_cst, ref_bad_diags) = generated_replay::reference_report("scalar", &bad)
        .expect("Rust scalar reference (negative)");
    let (bad_norm, bad_unknown) =
        normalize_replay_sentinels(generated_replay::generated_cst(&out_bad).trim_end());
    assert!(bad_unknown.is_empty());
    let (bdiff, bfirst) = generated_replay::line_diff(&ref_bad_cst.trim_end(), &bad_norm);
    assert_eq!(bdiff, 0, "negative Rust vs generated scalar CST: {bfirst}");
    assert_eq!(ref_bad_diags, generated_replay::generated_diags(&out_bad));
}

// PLAN-1526: independently replay the PLAN-1046 shared corpus on the generated
// frontend. The original native conformance tests still run the frozen parser.
// Keep one case per test so a recovery failure does not hide another family.
mod generated_1046 {
    use super::{
        field, generated_replay, line_with, load_case_source_and_key, GENERATOR_COMMIT, ORDINARY,
    };

    fn check(case: &str, variant: &str, src: &str, valid: bool) {
        let (cst, diags) = generated_replay::reference_report("auto", src)
            .unwrap_or_else(|e| panic!("{case} {variant} reference: {e}"));
        assert_eq!(diags.is_empty(), valid, "{case} {variant}: {diags:?}");
        let out = generated_replay::observe_generated_syntax("auto", src)
            .unwrap_or_else(|e| panic!("{case} {variant} observer: {e}"));
        let locked = ace_aac_syntax_conformance::m4_profiles::locked_profile("auto").unwrap();
        let identity = line_with(&out, "IDENTITY|");
        assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
        assert_eq!(field(identity, "config"), Some("auto"));
        assert_eq!(field(identity, "generator"), Some(GENERATOR_COMMIT));
        assert_eq!(field(identity, "grammar_id"), Some(locked.grammar_id));
        assert_eq!(field(identity, "source_hash"), Some(locked.source_hash));
        assert_eq!(field(line_with(&out, "OBSERVE|"), "caps"), Some("0"));

        // Compare the whole payload, including indentation, spans, edge lists,
        // trailing newlines and diagnostics. Never discard or reparent trivia.
        let (_, body) = out.split_once("\nCST\n").expect("missing CST section");
        let (actual, _) = body.split_once("AST\n").expect("missing AST section");
        let mut expected = cst;
        expected.push_str("DIAGS\n");
        for diag in &diags {
            expected.push_str(diag);
            expected.push('\n');
        }
        assert_eq!(actual, expected, "{case} {variant}: generated vs Rust");
        let strict = line_with(&out, "STRICT|");
        let rc = field(strict, "rc").unwrap().parse::<i32>().unwrap();
        let rows = field(strict, "rows").unwrap().parse::<i32>().unwrap();
        let count = field(strict, "diags").unwrap().parse::<usize>().unwrap();
        assert_eq!(count, diags.len(), "{case} {variant}: {strict}");
        if valid {
            assert!(rc > 0 && rows == rc, "{case} {variant}: {strict}");
        } else {
            assert_eq!((rc, rows), (-7, 0), "{case} {variant}: {strict}");
        }
    }

    fn replay(case: &str, eof: Option<&str>) {
        // Match conformance::corpus_source exactly. The suite loader retains
        // the newline before the closing fence. Only that newline is removed.
        let (payload, _) = load_case_source_and_key(case, "av");
        let src = payload.strip_suffix('\n').expect("closing fence newline");
        let truncated = src.strip_suffix('}').expect("final declaration brace");
        check(case, "full", src, true);
        check(case, "truncated", truncated, false);
        if let Some(trivia) = eof {
            let bare = truncated.strip_suffix(trivia).expect("EOF fixture drift");
            check(case, "trimmed", bare, false);
            check(case, "CRLF", &format!("{bare}\r\n"), false);
            check(case, "valid LF", &payload, true);
        }
    }

    #[test]
    fn basics() {
        replay(ORDINARY, None);
    }

    #[test]
    fn calls() {
        replay("av.parity.1080.pipe-method-and-field", None);
    }

    #[test]
    fn collections() {
        replay("av.parity.1082.bracket-read-write", None);
    }

    #[test]
    fn functions() {
        replay("av.parity.1081.named-function-value", Some(" "));
    }

    #[test]
    fn numbers() {
        replay("av.parity.1079.wide-exact", Some("\n"));
    }

    #[test]
    fn patterns() {
        replay("av.parity.1083.nested-result-option", None);
    }

    #[test]
    fn types() {
        replay("av.parity.1083.named-enum-payload", None);
    }
}

#[test]
fn v01_alias_and_borrow_generated_observation_and_gen1_checked_result() {
    // PLAN-1508: the Gen1 prepared compile entry now uses the generated
    // 5-module frontend (`generated-auto-av`, 0 handwritten syntax files).
    let gen1_lib = include_str!("../../../aac-gen1/src/lib.rs");
    assert!(
        gen1_lib.contains("FRONTEND_MODE_GENERATED")
            && gen1_lib.contains("verify_generated_frontend_closure"),
        "Gen1 compile entry must declare generated-auto-av and verify zero handwritten syntax files"
    );

    for (case, strict_rc, rows, neg_case, neg_code, neg_span) in [
        (
            ALIAS,
            "136",
            "136",
            "ops.methods.1136.two-definitions-of-one-slot",
            "source.operator-ambiguous",
            "110..113",
        ),
        (
            BORROW,
            "113",
            "113",
            "av.parity.1086.mut-alias-rejected",
            "verify.mut-conflict",
            "121..126",
        ),
    ] {
        let (src, _key) = load_case_source_and_key(case, "av");
        let out = generated_replay::observe_generated_syntax("auto", &src)
            .unwrap_or_else(|e| panic!("generated auto observation for {case}: {e}"));
        let identity = line_with(&out, "IDENTITY|");
        assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
        assert_eq!(field(identity, "config"), Some("auto"));
        assert_eq!(field(identity, "profile"), Some("auto"));
        assert_eq!(field(identity, "generator"), Some(GENERATOR_COMMIT));
        assert_eq!(
            field(identity, "grammar_name"),
            Some("auto-source/auto+auto-file-mode")
        );
        let locked = ace_aac_syntax_conformance::m4_profiles::locked_profile("auto").unwrap();
        assert_eq!(field(identity, "grammar_id"), Some(locked.grammar_id));
        assert_eq!(field(identity, "source_hash"), Some(locked.source_hash));
        let observer = line_with(&out, "OBSERVER|");
        assert_eq!(
            field(observer, "grammar_name"),
            Some("auto-source/auto+auto-file-mode")
        );
        assert_eq!(field(observer, "domain_hash"), Some(locked.domain_map_hash));
        let strict = line_with(&out, "STRICT|");
        assert_eq!(field(strict, "rc"), Some(strict_rc), "{case}");
        assert_eq!(field(strict, "rows"), Some(rows), "{case}");
        assert_eq!(field(strict, "diags"), Some("0"), "{case}");
        assert_eq!(field(line_with(&out, "OBSERVE|"), "caps"), Some("0"));

        // Three-way same-source/profile comparison: Rust reference, handwritten
        // Auto and generated Auto agree after known-sentinel normalization.
        let (gen_norm, unknown) =
            normalize_replay_sentinels(generated_replay::generated_cst(&out).trim_end());
        assert!(unknown.is_empty(), "{case}: unknown sentinels {unknown:?}");
        let (rust_cst, rust_diags) =
            generated_replay::reference_report("auto", &src).expect("Rust auto reference");
        let (diff, first) = generated_replay::line_diff(&rust_cst.trim_end(), &gen_norm);
        assert_eq!(diff, 0, "{case}: Rust vs generated auto CST: {first}");
        assert_eq!(
            rust_diags,
            generated_replay::generated_diags(&out),
            "{case}"
        );
        let hw = generated_replay::observe_handwritten("auto", &src)
            .unwrap_or_else(|e| panic!("handwritten auto observation for {case}: {e}"));
        assert_eq!(
            handwritten_diags(&hw),
            rust_diags,
            "{case}: handwritten diagnostics"
        );
        let (hdiff, hfirst) = generated_replay::line_diff(&handwritten_cst(&hw), &gen_norm);
        assert_eq!(
            hdiff, 0,
            "{case}: handwritten vs generated auto CST: {hfirst}"
        );

        // Name/type/checked product and applicable execution through the
        // existing Gen1 compile entry (actual runner recorded above).
        let gen1 = generated_replay::run_gen1_project(&src)
            .unwrap_or_else(|e| panic!("Gen1 compile entry for {case}: {e}"));
        assert!(
            gen1.report.starts_with("MIR aac.base-mir/1 "),
            "{case}: {report}",
            report = gen1.report
        );
        assert_eq!(gen1.manifest_first_line.len(), 64, "{case}");
        assert!(
            !gen1.abc.is_empty(),
            "{case}: valid source must publish ABC"
        );
        let eval = generated_replay::execute_abc_bytes(&gen1.abc);
        assert_eq!(eval, Ok(42), "{case}: checked ABC execution value");

        // Negative sample: refusal point (code and original byte span), no ABC.
        let (neg_src, _) = load_case_source_and_key(neg_case, "av");
        let neg = generated_replay::run_gen1_project(&neg_src)
            .unwrap_or_else(|e| panic!("Gen1 compile entry for {neg_case}: {e}"));
        assert!(
            neg.report
                .contains(&format!("ERROR {neg_code} 0 {neg_span}")),
            "{neg_case}: report={:?}",
            neg.report
        );
        assert!(
            neg.abc.is_empty(),
            "{neg_case}: rejected source must emit no ABC"
        );
    }
}

const COUNTER_SRC: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on Tick { count = count + 1 }\n    on {\n        .Add(delta) -> {\n            .count += delta\n            .last = delta\n        }\n        .Reset -> {\n            .count = 0\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";

#[test]
fn v02_interpolation_generated_captures_ast_and_delimiter_error() {
    let (src, _key) = load_case_source_and_key(INTERPOLATION, "av");
    let out = generated_replay::observe_generated_syntax("auto", &src)
        .expect("prepared generated auto observation for interpolation");
    let identity = line_with(&out, "IDENTITY|");
    assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
    assert_eq!(field(identity, "config"), Some("auto"));
    assert_eq!(field(identity, "generator"), Some(GENERATOR_COMMIT));
    let strict = line_with(&out, "STRICT|");
    assert_eq!(field(strict, "rc"), Some("813"));
    assert_eq!(field(strict, "rows"), Some("813"));
    assert_eq!(field(strict, "diags"), Some("0"));

    // Real captures: node 5056 covers source bytes 363..365 == "v=".
    let captures = generated_replay::parse_capture_lines(&out);
    assert_eq!(captures, vec![(5056, 363, 365)], "captures: {captures:?}");
    assert_eq!(&src[363..365], "v=", "capture must point at authored text");

    // Ten-column AST projection: generated synthetic node (flag 8) and the
    // format-text literal (flag 16) with raw source spans.
    let ast = generated_replay::generated_ast(&out);
    assert!(
        ast.contains(" lit str-lit 363..365 0 0 16"),
        "format text row missing:\n{ast}"
    );
    assert!(
        ast.contains(" _ ident 361..361 0 0 8"),
        "generated format node row missing:\n{ast}"
    );
    let flag_rows: Vec<&str> = ast
        .lines()
        .filter(|l| {
            let cols: Vec<&str> = l.split_whitespace().collect();
            cols.len() == 7 && (cols[6].parse::<u32>().unwrap_or(0) & 8) != 0
        })
        .collect();
    assert_eq!(
        flag_rows.len(),
        3,
        "three f-string generated nodes: {flag_rows:?}"
    );

    // Raw lexical / CST differences are preserved and recorded: the Rust raw
    // profile does not normalize format text, while handwritten and generated
    // Auto both normalize; their remaining one-line span difference is kept.
    let (gen_norm, unknown) =
        normalize_replay_sentinels(generated_replay::generated_cst(&out).trim_end());
    assert!(unknown.is_empty());
    let (rust_cst, rust_diags) =
        generated_replay::reference_report("auto", &src).expect("Rust auto reference");
    let (rdiff, _first) = generated_replay::line_diff(&rust_cst.trim_end(), &gen_norm);
    assert_eq!(
        rdiff, 903,
        "recorded Rust raw vs generated normalized difference"
    );
    assert_eq!(rust_diags.len(), 3);
    assert!(generated_replay::generated_diags(&out).is_empty());
    let hw = generated_replay::observe_handwritten("auto", &src).expect("handwritten auto");
    let (hdiff, hfirst) = generated_replay::line_diff(&handwritten_cst(&hw), &gen_norm);
    assert_eq!(
        hdiff, 1,
        "recorded handwritten auto vs generated auto lexical/virtual span difference: {hfirst}"
    );

    // Malformed delimiter: strict refusal, diagnostics at the unmatched quote
    // in authored bytes, zero captures, and no ABC through the pipeline.
    let bad = "fn main() int { let s = f\"abc ${1 + 2\" }";
    let out_bad = generated_replay::observe_generated_syntax("auto", bad)
        .expect("prepared generated auto observation for delimiter negative");
    let strict_bad = line_with(&out_bad, "STRICT|");
    assert_eq!(field(strict_bad, "rc"), Some("-7"));
    assert_eq!(field(strict_bad, "rows"), Some("0"));
    assert_eq!(field(strict_bad, "diags"), Some("3"));
    let diags = generated_replay::generated_diags(&out_bad);
    assert!(
        diags.contains(&"37..38 source.fstr-syntax malformed format string".to_string()),
        "delimiter diagnostic: {diags:?}"
    );
    let quote_pos = bad.rfind('"').expect("closing quote");
    assert_eq!((quote_pos, quote_pos + 1), (37, 38));
    assert_eq!(&bad[quote_pos..quote_pos + 1], "\"");
    assert!(generated_replay::parse_capture_lines(&out_bad).is_empty());

    let pipe_bad = generated_replay::observe_generated_pipeline("auto", bad, "mir")
        .expect("prepared generated auto pipeline for delimiter negative");
    assert_eq!(
        generated_replay::pipe_line(&pipe_bad),
        "PIPE|stage=parse|code=source.syntax|rc=-7|row=-|span=0..38|kind=-"
    );
    assert!(
        generated_replay::abc_hex(&pipe_bad).is_none(),
        "delimiter error must emit no ABC"
    );

    // The existing compile entry also consumes the valid interpolation sample.
    let gen1 = generated_replay::run_gen1_project(&src).expect("Gen1 compile entry for 1079");
    assert!(
        gen1.report.starts_with("MIR aac.base-mir/1 "),
        "{}",
        gen1.report
    );
    assert!(!gen1.abc.is_empty());
}

#[test]
fn v02_age_generated_h0_counter_scope_and_supplement() {
    let row = frozen_row("age");
    assert_eq!(row.applicable.config, "age-h0");
    assert!(
        row.unexecuted
            .iter()
            .any(|(what, _)| what.contains("handwritten age-h0 profile")),
        "missing handwritten profile must stay named"
    );

    let (src, _key) = load_case_source_and_key(AGE, "av");
    let out = generated_replay::observe_generated_syntax("age-h0", &src)
        .expect("prepared generated age-h0 observation for 1095");
    let identity = line_with(&out, "IDENTITY|");
    assert_eq!(field(identity, "frontend"), Some("generated-auto-av"));
    assert_eq!(field(identity, "config"), Some("age-h0"));
    assert_eq!(field(identity, "generator"), Some(GENERATOR_COMMIT));
    assert_eq!(
        field(identity, "grammar_name"),
        Some("auto-source/age-h0+auto-age")
    );
    let strict = line_with(&out, "STRICT|");
    assert_eq!(field(strict, "rc"), Some("63"));
    assert_eq!(field(strict, "rows"), Some("63"));
    assert_eq!(field(strict, "diags"), Some("0"));
    let (gen_norm, unknown) =
        normalize_replay_sentinels(generated_replay::generated_cst(&out).trim_end());
    assert!(unknown.is_empty());
    let (rust_cst, rust_diags) =
        generated_replay::reference_report("age-h0", &src).expect("Rust age-h0 reference");
    let (diff, first) = generated_replay::line_diff(&rust_cst.trim_end(), &gen_norm);
    assert_eq!(diff, 0, "1095 age-h0 Rust vs generated CST: {first}");
    assert_eq!(rust_diags, generated_replay::generated_diags(&out));

    // Author source 1095 also compiles through the existing Gen1 entry.
    let gen1 = generated_replay::run_gen1_project(&src).expect("Gen1 compile entry for 1095");
    assert!(
        gen1.report.starts_with("MIR aac.base-mir/1 "),
        "{}",
        gen1.report
    );
    assert_eq!(generated_replay::execute_abc_bytes(&gen1.abc), Ok(42));

    // PLAN-1430 Counter supplement under the age-component profile: generated
    // observer agrees with the Rust reference, then real checked dispatch
    // moves model cells (7,7) -> (12,5) and reset (0,0).
    let counter_out = generated_replay::observe_generated_syntax("age-component", COUNTER_SRC)
        .expect("prepared generated age-component observation for Counter");
    let cidentity = line_with(&counter_out, "IDENTITY|");
    assert_eq!(field(cidentity, "config"), Some("age-component"));
    assert_eq!(
        field(cidentity, "grammar_name"),
        Some("auto-source/age-component+auto-ui-component")
    );
    let cstrict = line_with(&counter_out, "STRICT|");
    assert_eq!(field(cstrict, "rc"), Some("147"));
    assert_eq!(field(cstrict, "rows"), Some("147"));
    assert_eq!(field(cstrict, "diags"), Some("0"));
    let (cgen_norm, cunknown) =
        normalize_replay_sentinels(generated_replay::generated_cst(&counter_out).trim_end());
    assert!(cunknown.is_empty());
    let (crust_cst, crust_diags) = generated_replay::reference_report("age-component", COUNTER_SRC)
        .expect("Rust age-component");
    let (cdiff, cfirst) = generated_replay::line_diff(&crust_cst.trim_end(), &cgen_norm);
    assert_eq!(
        cdiff, 0,
        "Counter age-component Rust vs generated CST: {cfirst}"
    );
    assert_eq!(crust_diags, generated_replay::generated_diags(&counter_out));
    let trace = checked_events::counter_dispatch_trace();
    assert_eq!(
        trace,
        vec![
            ("init", vec![], vec![0, 0]),
            ("Add", vec![7], vec![7, 7]),
            ("Add", vec![5], vec![12, 5]),
            ("Reset", vec![], vec![0, 0]),
        ],
        "Counter scope/event source and model cells"
    );
}

// ---------------------------------------------------------------------------
// V-04: all sheet/observation mutations hit their named judgment
// ---------------------------------------------------------------------------

#[test]
fn v04_unknown_sentinel_stage_fake_success_and_unexecuted_promotion_are_refused() {
    // Unknown sentinel is named and never silently normalized.
    let (norm, unknown) =
        normalize_replay_sentinels("n4294967294^ n4294967292 n4294967291 n4000000000 n4294967289");
    assert_eq!(norm, "n-1^ n-3 n-4 n4000000000 n4294967289");
    assert_eq!(unknown, vec!["n4000000000", "n4294967289"]);

    // Raw Rust `n4294967294^` / `n4294967292` against handwritten/generated
    // `n-1^` / `n-3`: equivalent known sentinels normalize to equality.
    let (alias_src, alias_key) = load_case_source_and_key(ALIAS, "av");
    let rust_alias = run_rust_scalar_reference(&alias_src, &alias_key);
    assert!(rust_alias.canonical_cst.contains("n4294967294"));
    let (rust_alias_norm, alias_unknown) = normalize_replay_sentinels(&rust_alias.canonical_cst);
    assert!(alias_unknown.is_empty());
    assert!(rust_alias_norm.contains("n-1^"));
    assert!(!rust_alias_norm.contains("n4294967294"));
    let hw_alias = generated_replay::observe_handwritten("scalar", &alias_src)
        .expect("prepared handwritten scalar observer");
    let (alias_diff, alias_first) =
        generated_replay::line_diff(rust_alias_norm.trim_end(), &handwritten_cst(&hw_alias));
    assert_eq!(
        alias_diff, 0,
        "known sentinel normalized alias CST: {alias_first}"
    );

    let (interp_src, interp_key) = load_case_source_and_key(INTERPOLATION, "av");
    let rust_interp = run_rust_scalar_reference(&interp_src, &interp_key);
    assert!(rust_interp.canonical_cst.contains("n4294967292"));
    let (rust_interp_norm, interp_unknown) = normalize_replay_sentinels(&rust_interp.canonical_cst);
    assert!(interp_unknown.is_empty());
    assert!(rust_interp_norm.contains("n-3"));
    let hw_interp = generated_replay::observe_handwritten("scalar", &interp_src)
        .expect("prepared handwritten scalar observer (interpolation)");
    let (interp_diff, interp_first) =
        generated_replay::line_diff(rust_interp_norm.trim_end(), &handwritten_cst(&hw_interp));
    assert_eq!(
        interp_diff, 0,
        "known sentinel normalized interpolation CST: {interp_first}"
    );

    let (ordinary_src, ordinary_key) = load_case_source_and_key(ORDINARY, "av");
    let rust = run_rust_scalar_reference(&ordinary_src, &ordinary_key);
    let mut handwritten = rust.clone();
    handwritten.identity.frontend = FrontendExecutor::HandwrittenAutoAv;
    handwritten.identity.entrypoint = HANDWRITTEN_ENTRY.to_string();
    assert!(compare_against_rust(&rust, &[handwritten.clone()]).is_empty());

    // Wrong stage with identical tree/diagnostics still names StageMismatch.
    let mut wrong_stage = handwritten.clone();
    wrong_stage.stage = ParseStage::ParseError;
    let kinds = mismatch_kinds(&compare_against_rust(&rust, &[wrong_stage]));
    assert_eq!(kinds, vec!["stage"], "wrong stage must be named");

    // Unknown sentinel injected into content stays a content difference.
    let mut unknown_sentinel = handwritten.clone();
    let (mut_cst, _) = normalize_replay_sentinels(&unknown_sentinel.canonical_cst);
    assert_eq!(mut_cst, unknown_sentinel.canonical_cst);
    unknown_sentinel.canonical_cst.push_str("n4000000000\n");
    let kinds = mismatch_kinds(&compare_against_rust(&rust, &[unknown_sentinel]));
    assert_eq!(
        kinds,
        vec!["cst"],
        "unknown sentinel must remain a CST difference"
    );

    // Fake success: an observation claiming Executed but carrying an empty
    // unverified-shaped result must not pass as a full match.
    let (src, key) = (ordinary_src, ordinary_key);
    let mut fake = super::corpus::unverified_generated_control(&key);
    fake.identity.status = ExecutionStatus::Executed;
    fake.stage = ParseStage::ParseOk;
    fake.lossless = true;
    let fake_report = compare_frontends_with_expected(
        &exact(FrontendExecutor::RustReference, RUST_ENTRY),
        &exact(FrontendExecutor::HandwrittenAutoAv, HANDWRITTEN_ENTRY),
        Some(&exact(
            FrontendExecutor::GeneratedAutoAv,
            "app.semantic_frontend.frontend_observe_semantic_source",
        )),
        std::slice::from_ref(&rust),
        std::slice::from_ref(&handwritten),
        Some(&[fake.clone()]),
        true,
    );
    assert!(!fake_report.is_full_m4_pass(), "fake success must fail");
    assert!(
        fake_report.mismatches.iter().any(|m| matches!(
            m,
            MismatchKind::CstMismatch { .. }
                | MismatchKind::IdentityMismatch { .. }
                | MismatchKind::StageMismatch { .. }
        )),
        "fake success must hit content/identity judgment: {:?}",
        fake_report.mismatches
    );
    assert!(fake_report.verified_keys.is_empty());

    // Unexecuted generated lane: no promotion even if baseline/candidate are
    // clean; only a full-pass report with the exact verified key promotes.
    let unverified_generated = super::corpus::unverified_generated_control(&key);
    let partial = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        std::slice::from_ref(&rust),
        std::slice::from_ref(&handwritten),
        Some(&[unverified_generated]),
        false,
    );
    assert!(partial.is_pair_clean());
    assert!(
        !partial.is_full_m4_pass(),
        "unverified generated must keep full pass false"
    );
    let mut manifest = super::corpus::load_language_corpus_manifest().expect("load manifest");
    assert!(
        promote_verified_rows(&mut manifest, &partial, &[key.clone()]).is_err(),
        "unverified generated report must refuse promotion"
    );
    let good_generated = FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: FrontendExecutor::GeneratedAutoAv,
            entrypoint: "app.semantic_frontend.frontend_observe_semantic_source".to_string(),
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: ExecutionIdentity::current_platform(),
            profile: "scalar".to_string(),
            grammar_sha256: rust.identity.grammar_sha256.clone(),
            status: ExecutionStatus::Executed,
        },
        stage: ParseStage::ParseOk,
        canonical_cst: handwritten.canonical_cst.clone(),
        diagnostics: vec![],
        lossless: true,
    };
    let full = compare_frontends_with_expected(
        &exact(FrontendExecutor::RustReference, RUST_ENTRY),
        &exact(FrontendExecutor::HandwrittenAutoAv, HANDWRITTEN_ENTRY),
        Some(&exact(
            FrontendExecutor::GeneratedAutoAv,
            "app.semantic_frontend.frontend_observe_semantic_source",
        )),
        std::slice::from_ref(&rust),
        std::slice::from_ref(&handwritten),
        Some(&[good_generated]),
        true,
    );
    assert!(full.is_full_m4_pass(), "{:?}", full.mismatches);
    assert_eq!(full.verified_keys, vec![key.compact()]);
    let other = load_case_source_and_key(ORDINARY_NEGATIVE, "av");
    assert!(
        promote_verified_rows(&mut manifest, &full, &[other.1]).is_err(),
        "a key not present in the clean full report must not promote"
    );
    let promoted = promote_verified_rows(&mut manifest, &full, &[key.clone()])
        .expect("exact verified key promotes");
    assert_eq!(promoted, 1);
    let _ = src;
}
