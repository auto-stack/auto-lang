//! PLAN-1422: M4 AACE corpus baseline manifest, multi-frontend identity,
//! and strict fail-closed differential comparator.
//!
//! Scope:
//! - Reuses `crates/auto-lang/test/cases/language.suite.ad` read-only via
//!   `auto_test_case::discovery::load_suite`.
//! - Leaves existing `portable_frontend` tests and public oracles untouched.
//! - Keeps the generated AACE frontend explicitly `Unverified` until PLAN-1423
//!   and Parser-021 deliver real wired module execution.
//! - Classifies the 67 historical `AC-SCOPE-PYTHON` checks as external service
//!   scope (`ScopeExcluded`), matching `crates/auto-test-cases/src/ac_gen1.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ace_syntax_runtime::{
    lexer::CompiledScanner,
    parse::parse_snapshot,
    program::Budget,
    snapshot::{PageStore, Snapshot},
};
use auto_test_case::admission::Limits;
use auto_test_case::contract::{CheckSpec, Syntax};
use auto_test_case::discovery::load_suite;
use auto_test_case::ir::{resolve_case, resolve_oracle};
use auto_test_case::sha256::{hex as sha256_hex, sha256};
use auto_test_case::suite::apply_defaults;
use serde_json::{json, Value};

pub const MANIFEST_SCHEMA: &str = "m4-aace-corpus-manifest/1";

/// Reference counts frozen by PLAN-1375 (M3 W5 A09a).
const PLAN_1375_FILES: usize = 47;
const PLAN_1375_CASES: usize = 821;
const PLAN_1375_CHECKS: usize = 3104;
const PLAN_1375_AC_SCOPE_PYTHON: usize = 67;
const PLAN_1375_GEN1_PRIOR_FAIL: usize = 50;
const PLAN_1375_GEN1_NAMED_GAP: usize = 149;
const PLAN_1375_GEN1_NO_PAIRED_AV: usize = 69;

/// Exact corpus case IDs used for V-02 (straight from `language.suite.ad`).
const V02_VALID_CASE_ID: &str = "av.parity.1078.baseline-value";
const V02_INVALID_CASE_ID: &str = "lang.02_basics_120_unclosed_brace";

/// Closed-set status for every corpus check row in the M4 baseline manifest.
/// Some variants (`NotSelected`, `PriorFailure`, `ApprovedDiff`) are reserved
/// for downstream PLAN-1423..1426 consumers and kept explicit per SD-01.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckStatus {
    Unpaired,
    DeclaredSkip,
    NotSelected,
    Unexecuted,
    PriorFailure,
    ApprovedDiff,
    ScopeExcluded,
    Verified,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpaired => "unpaired",
            Self::DeclaredSkip => "declared_skip",
            Self::NotSelected => "not_selected",
            Self::Unexecuted => "unexecuted",
            Self::PriorFailure => "prior_failure",
            Self::ApprovedDiff => "approved_diff",
            Self::ScopeExcluded => "scope_excluded",
            Self::Verified => "verified",
        }
    }
}

/// Unique key binding one corpus check to its source, siblings, syntax, and oracles.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckKey {
    pub case_id: String,
    pub check_id: String,
    pub source_file: String,
    pub sibling_files: Vec<String>,
    pub syntax: String,
    pub source_sha256: String,
    pub oracle_sha256: String,
}

impl CheckKey {
    pub fn compact(&self) -> String {
        format!(
            "{}::{} ({}, siblings={}, syntax={})",
            self.case_id,
            self.check_id,
            self.source_file,
            self.sibling_files.len(),
            self.syntax
        )
    }

    pub fn to_json(&self) -> Value {
        json!({
            "case_id": self.case_id,
            "check_id": self.check_id,
            "source_file": self.source_file,
            "sibling_files": self.sibling_files,
            "syntax": self.syntax,
            "source_sha256": self.source_sha256,
            "oracle_sha256": self.oracle_sha256,
        })
    }
}

/// Which frontend produced an observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrontendExecutor {
    RustReference,
    HandwrittenAutoAv,
    GeneratedAutoAv,
}

impl FrontendExecutor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RustReference => "rust-reference",
            Self::HandwrittenAutoAv => "handwritten-auto-av",
            Self::GeneratedAutoAv => "generated-auto-av",
        }
    }
}

/// Execution status of one frontend observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionStatus {
    Executed,
    Unverified { reason: String },
}

impl ExecutionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Executed => "executed",
            Self::Unverified { .. } => "unverified",
        }
    }
}

/// Recorded execution identity attached to every frontend observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionIdentity {
    pub frontend: FrontendExecutor,
    pub entrypoint: String,
    pub build_version: String,
    pub platform: String,
    pub profile: String,
    pub grammar_sha256: String,
    pub status: ExecutionStatus,
}

impl ExecutionIdentity {
    pub fn current_platform() -> String {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }

    pub fn to_json(&self) -> Value {
        let mut obj = json!({
            "frontend": self.frontend.as_str(),
            "entrypoint": self.entrypoint,
            "build_version": self.build_version,
            "platform": self.platform,
            "profile": self.profile,
            "grammar_sha256": self.grammar_sha256,
            "status": self.status.as_str(),
        });
        if let ExecutionStatus::Unverified { reason } = &self.status {
            obj["reason"] = json!(reason);
        }
        obj
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub start: usize,
    pub end: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseStage {
    ParseOk,
    ParseError,
    Unverified,
}

impl ParseStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ParseOk => "parse-ok",
            Self::ParseError => "parse-error",
            Self::Unverified => "unverified",
        }
    }
}

/// Normalized frontend observation compared by `compare_frontends`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendObservation {
    pub key: CheckKey,
    pub identity: ExecutionIdentity,
    pub stage: ParseStage,
    pub canonical_cst: String,
    pub diagnostics: Vec<DiagnosticEntry>,
    pub lossless: bool,
}

/// A single corpus inventory row derived from `language.suite.ad`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestRow {
    pub key: CheckKey,
    pub recipe: String,
    pub status: CheckStatus,
    pub bucket: String,
    pub owner: Option<String>,
    pub reason: String,
}

impl ManifestRow {
    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key.to_json(),
            "recipe": self.recipe,
            "status": self.status.as_str(),
            "bucket": self.bucket,
            "owner": self.owner,
            "reason": self.reason,
        })
    }
}

/// Representative M4 pairing categories required by PLAN-1422 §5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairFixture {
    pub family: &'static str,
    pub case_id: Option<&'static str>,
    pub source_file: &'static str,
    pub overlay_or_harness: Option<&'static str>,
    pub status: &'static str,
    pub owner: &'static str,
    pub note: &'static str,
}

impl PairFixture {
    pub fn to_json(&self) -> Value {
        json!({
            "family": self.family,
            "case_id": self.case_id,
            "source_file": self.source_file,
            "overlay_or_harness": self.overlay_or_harness,
            "status": self.status,
            "owner": self.owner,
            "note": self.note,
        })
    }
}

/// Complete replayable corpus manifest for PLAN-1422 and downstream M4 plans.
#[derive(Debug, Clone)]
pub struct CorpusManifest {
    pub schema: &'static str,
    pub suite_path: String,
    pub suite_sha256: String,
    pub total_files: usize,
    pub total_cases: usize,
    pub total_checks: usize,
    pub no_paired_av_cases: usize,
    pub rows: Vec<ManifestRow>,
    pub bucket_counts: BTreeMap<String, usize>,
    pub status_counts: BTreeMap<String, usize>,
    pub recipe_counts: BTreeMap<String, usize>,
    pub pairings: Vec<PairFixture>,
    pub delta_vs_1375: Value,
    pub manifest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MismatchKind {
    MissingKey {
        key: String,
    },
    DuplicateKey {
        key: String,
    },
    UnexpectedKey {
        key: String,
    },
    ExecutorSwap {
        key: String,
        expected_baseline: String,
        expected_candidate: String,
        actual_baseline: String,
        actual_candidate: String,
    },
    KeyBindingMismatch {
        key: String,
        field: &'static str,
        expected: String,
        actual: String,
    },
    IdentityMismatch {
        key: String,
        field: &'static str,
        expected: String,
        actual: String,
    },
    StageMismatch {
        key: String,
        expected: String,
        actual: String,
    },
    LosslessMismatch {
        key: String,
        expected: bool,
        actual: bool,
    },
    CstMismatch {
        key: String,
    },
    DiagnosticCountMismatch {
        key: String,
        expected: usize,
        actual: usize,
    },
    SpanMismatch {
        key: String,
        diag_index: usize,
        expected: (usize, usize),
        actual: (usize, usize),
    },
    DiagnosticMessageMismatch {
        key: String,
        diag_index: usize,
        expected: String,
        actual: String,
    },
    GeneratedUnverified {
        key: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareReport {
    pub matched_keys: usize,
    pub unverified_frontends: Vec<String>,
    pub mismatches: Vec<MismatchKind>,
    /// Keys that matched in every supplied lane (baseline, candidate and an
    /// executed generated observation when one was supplied). Promotion only
    /// accepts keys listed here, and only on `is_full_m4_pass()`.
    pub verified_keys: Vec<String>,
}

impl CompareReport {
    pub fn is_pair_clean(&self) -> bool {
        self.mismatches.is_empty()
    }

    pub fn is_full_m4_pass(&self) -> bool {
        self.mismatches.is_empty() && self.unverified_frontends.is_empty()
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("resolve auto-lang repo root")
}

fn syntax_name(syntax: Syntax) -> &'static str {
    match syntax {
        Syntax::Auto => "auto",
        Syntax::AutoScript => "auto-script",
        Syntax::HirAtom => "hir-atom",
        Syntax::AtomData => "atom-data",
        Syntax::TypedFixture => "typed-fixture",
    }
}

fn grammar_source_sha256() -> String {
    sha256_hex(&sha256(
        include_str!("../../../../grammars/auto-source.at").as_bytes(),
    ))
}

fn check_recipe(check: &CheckSpec) -> String {
    check
        .options
        .probe_recipe
        .clone()
        .unwrap_or_else(|| format!("{:?}", check.adapter))
}

/// Representative pairing matrix covering all 7 families listed in PLAN-1422 §5.
pub fn load_m4_pair_fixtures() -> Vec<PairFixture> {
    vec![
        PairFixture {
            family: "ordinary_function",
            case_id: Some(V02_VALID_CASE_ID),
            source_file: "crates/auto-lang/test/cases/language/02_basics/expressions.case.ad",
            overlay_or_harness: Some("tests/aac-syntax/tests/m4/corpus.rs"),
            status: "paired_rust_and_handwritten_av",
            owner: "PLAN-1422",
            note: "paired with missing-brace control lang.02_basics_120_unclosed_brace",
        },
        PairFixture {
            family: "alias",
            case_id: Some("av.parity.1088.local-generic-alias-explicit"),
            source_file: "crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad",
            overlay_or_harness: Some(
                "crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad",
            ),
            status: "pending_aace_generated_frontend",
            owner: "PLAN-1423/PLAN-1425",
            note: "type IntBox = Box<int>; negative neighbor ops.methods.1136.two-definitions-of-one-slot",
        },
        PairFixture {
            family: "borrow",
            case_id: Some("av.parity.1086.mut-reborrow"),
            source_file: "crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad",
            overlay_or_harness: None,
            status: "pending_aace_generated_frontend",
            owner: "PLAN-1425",
            note: "mutable reborrow parity across handwritten and generated frontends",
        },
        PairFixture {
            family: "interpolation",
            case_id: Some("av.parity.1079.text-nul-and-format"),
            source_file: "crates/auto-lang/test/cases/language/04_text/interpolation-unicode.case.ad",
            overlay_or_harness: Some("aac/syntax/syntax_fstr.at"),
            status: "pending_fstr_capture_wiring",
            owner: "PLAN-1424/Parser-021",
            note: "Parser-021 r2 handoff notes parse_cst_for_semantics ignores f\"...\" captures",
        },
        PairFixture {
            family: "age",
            case_id: Some("av.parity.1095.node-ordinary-coexist"),
            source_file: "crates/auto-lang/test/cases/language/22_domain/node-values.case.ad",
            overlay_or_harness: Some("grammars/overlays/auto-age.at"),
            status: "pending_domain_role_wiring",
            owner: "PLAN-1425",
            note: "ordinary Auto + node declaration coexist; overlay tested with generated frontend",
        },
        PairFixture {
            family: "config",
            case_id: None,
            source_file: "grammars/overlays/auto-config.at",
            overlay_or_harness: Some("Parser-021 config-document / --domain-map"),
            status: "missing_language_corpus_case",
            owner: "PLAN-1425/Parser-021",
            note: "no config-document case exists in language.suite.ad; explicitly listed as missing support",
        },
        PairFixture {
            family: "incremental",
            case_id: Some("av.parity.1096.source-mutation-sensitive"),
            source_file: "crates/auto-lang/test/cases/language/06_functions/source-change.case.ad",
            overlay_or_harness: Some("tests/incremental/tests/session_restore.rs"),
            status: "pending_generated_incremental_parity",
            owner: "PLAN-1426",
            note: "corpus mutation case paired with ace-aac-incremental session restore suite",
        },
    ]
}

thread_local! {
    static LANGUAGE_SUITE_CACHE: std::cell::RefCell<Option<Rc<auto_test_case::discovery::LoadedSuite>>> =
        std::cell::RefCell::new(None);
}

/// Load the language suite once per test thread; every replay row and
/// manifest control reuses the same immutable snapshot.
fn cached_language_suite() -> Result<Rc<auto_test_case::discovery::LoadedSuite>, String> {
    if let Some(hit) = LANGUAGE_SUITE_CACHE.with(|c| c.borrow().clone()) {
        return Ok(hit);
    }
    let root = repo_root();
    let suite_path = root.join("crates/auto-lang/test/cases/language.suite.ad");
    let limits = Limits::defaults();
    let suite = load_suite(&suite_path, &limits).map_err(|e| format!("load suite: {e}"))?;
    let rc = Rc::new(suite);
    LANGUAGE_SUITE_CACHE.with(|c| {
        *c.borrow_mut() = Some(rc.clone());
    });
    Ok(rc)
}

/// Load the canonical language corpus suite and build a deterministic manifest.
/// Shared entrypoint for downstream PLAN-1423..1426 sibling modules.
#[allow(dead_code)]
pub fn load_language_corpus_manifest() -> Result<CorpusManifest, String> {
    let root = repo_root();
    let limits = Limits::defaults();
    let suite = cached_language_suite()?;
    if !suite.errors.is_empty() {
        return Err(format!("suite load errors: {:?}", suite.errors));
    }
    build_manifest_from_suite(&root, &suite, &limits)
}

fn build_manifest_from_suite(
    root: &Path,
    suite: &auto_test_case::discovery::LoadedSuite,
    limits: &Limits,
) -> Result<CorpusManifest, String> {
    let mut rows = Vec::new();
    let mut bucket_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut status_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut recipe_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_cases = 0usize;
    let mut no_paired_av_cases = 0usize;
    let mut seen_keys = BTreeSet::new();

    for file in &suite.cases {
        let rel_file = file
            .path
            .strip_prefix(root)
            .unwrap_or(&file.path)
            .to_string_lossy()
            .replace('\\', "/");

        for spec in &file.specs {
            total_cases += 1;
            let resolved_case = resolve_case(spec.clone(), &file.doc, &suite.fixture_base, limits);
            let source_sha256 = resolved_case
                .as_ref()
                .map(|c| c.source_sha256.clone())
                .unwrap_or_else(|_| "UNRESOLVED_SOURCE".to_string());
            let mut sibling_files: Vec<String> =
                spec.files.iter().map(|f| f.path.clone()).collect();
            sibling_files.sort();
            let syntax = syntax_name(spec.source.syntax).to_string();

            let has_av_check = spec.checks.iter().any(|c| {
                let (eff, _) = apply_defaults(c, &suite.suite.defaults);
                matches!(
                    eff.options.probe_recipe.as_deref(),
                    Some("ac-av/language-source-run-v1") | Some("ac-av/core-run-v1")
                )
            });
            if !has_av_check {
                no_paired_av_cases += 1;
            }

            for raw_check in &spec.checks {
                let (check, _) = apply_defaults(raw_check, &suite.suite.defaults);
                let oracle_sha256 = resolve_oracle(&spec.id, &check, &suite.fixture_base, limits)
                    .map(|o| o.oracle_sha256)
                    .unwrap_or_else(|_| "UNRESOLVED_ORACLE".to_string());
                let key = CheckKey {
                    case_id: spec.id.clone(),
                    check_id: check.id.clone(),
                    source_file: rel_file.clone(),
                    sibling_files: sibling_files.clone(),
                    syntax: syntax.clone(),
                    source_sha256: source_sha256.clone(),
                    oracle_sha256,
                };
                if !seen_keys.insert((key.case_id.clone(), key.check_id.clone())) {
                    return Err(format!(
                        "duplicate (case_id, check_id) in language suite: {}::{}",
                        key.case_id, key.check_id
                    ));
                }

                let skip = spec.status_skip.as_ref().or(check.skip.as_ref());
                let (status, bucket, owner, reason) = if let Some(skip) = skip {
                    if skip.issue == "AC-SCOPE-PYTHON" {
                        (
                            CheckStatus::ScopeExcluded,
                            "declared_skip_ac_scope_python".to_string(),
                            skip.owner.clone().or_else(|| Some("PLAN-1164".to_string())),
                            format!(
                                "external Python FFI service scope per ac_gen1.rs ({}: {})",
                                skip.issue, skip.reason
                            ),
                        )
                    } else {
                        (
                            CheckStatus::DeclaredSkip,
                            format!(
                                "declared_skip_{}",
                                skip.issue.to_ascii_lowercase().replace('-', "_")
                            ),
                            skip.owner.clone(),
                            format!("{} ({})", skip.reason, skip.issue),
                        )
                    }
                } else if !has_av_check {
                    (
                        CheckStatus::Unpaired,
                        "unpaired_no_av_check".to_string(),
                        Some("PLAN-1422".to_string()),
                        "case declares no ac-av/language-source-run-v1 or core-run-v1 oracle check"
                            .to_string(),
                    )
                } else {
                    (
                        CheckStatus::Unexecuted,
                        "unexecuted_m4_aace".to_string(),
                        Some("PLAN-1423/1424/1425/1426".to_string()),
                        "awaiting generated AACE frontend integration".to_string(),
                    )
                };

                let recipe = check_recipe(&check);
                *recipe_counts.entry(recipe.clone()).or_insert(0) += 1;
                *bucket_counts.entry(bucket.clone()).or_insert(0) += 1;
                *status_counts
                    .entry(status.as_str().to_string())
                    .or_insert(0) += 1;
                rows.push(ManifestRow {
                    key,
                    recipe,
                    status,
                    bucket,
                    owner,
                    reason,
                });
            }
        }
    }

    rows.sort_by(|a, b| a.key.cmp(&b.key));
    let total_files = suite.cases.len();
    let total_checks = rows.len();
    let pairings = load_m4_pair_fixtures();

    let delta_vs_1375 = json!({
        "plan_1375_files": PLAN_1375_FILES,
        "current_files": total_files,
        "delta_files": total_files as isize - PLAN_1375_FILES as isize,
        "plan_1375_cases": PLAN_1375_CASES,
        "current_cases": total_cases,
        "delta_cases": total_cases as isize - PLAN_1375_CASES as isize,
        "plan_1375_checks": PLAN_1375_CHECKS,
        "current_checks": total_checks,
        "delta_checks": total_checks as isize - PLAN_1375_CHECKS as isize,
        "plan_1375_ac_scope_python": PLAN_1375_AC_SCOPE_PYTHON,
        "current_ac_scope_python": bucket_counts.get("declared_skip_ac_scope_python").copied().unwrap_or(0),
        "plan_1375_gen1_prior_failure_ref": PLAN_1375_GEN1_PRIOR_FAIL,
        "plan_1375_gen1_named_gap_ref": PLAN_1375_GEN1_NAMED_GAP,
        "plan_1375_gen1_no_paired_av_ref": PLAN_1375_GEN1_NO_PAIRED_AV,
        "current_no_paired_av_cases": no_paired_av_cases,
        "delta_no_paired_av_cases": no_paired_av_cases as isize - PLAN_1375_GEN1_NO_PAIRED_AV as isize,
        "not_selected_non_language_suites": "excluded by language.suite.ad selection",
        "approved_diff_ref": "PLAN-1262 9 A2R non-scalar globals (tracked in language-feature-matrix.md)",
    });

    let mut manifest = CorpusManifest {
        schema: MANIFEST_SCHEMA,
        suite_path: "crates/auto-lang/test/cases/language.suite.ad".to_string(),
        suite_sha256: suite.suite_sha256.clone(),
        total_files,
        total_cases,
        total_checks,
        no_paired_av_cases,
        rows,
        bucket_counts,
        status_counts,
        recipe_counts,
        pairings,
        delta_vs_1375,
        manifest_sha256: String::new(),
    };
    recompute_manifest_digest(&mut manifest)?;

    if std::env::var_os("M4_CORPUS_DUMP_MANIFEST").as_deref() == Some("1".as_ref()) {
        if let Some(dir) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
            let out = PathBuf::from(dir).join("m4-corpus-manifest.json");
            let mut full = manifest_canonical_json(&manifest);
            full["manifest_sha256"] = json!(manifest.manifest_sha256);
            let bytes = serde_json::to_vec_pretty(&full)
                .map_err(|e| format!("serialize full manifest: {e}"))?;
            std::fs::write(&out, bytes).map_err(|e| format!("write {}: {e}", out.display()))?;
        }
    }

    Ok(manifest)
}

fn manifest_canonical_json(manifest: &CorpusManifest) -> Value {
    json!({
        "schema": manifest.schema,
        "suite_path": manifest.suite_path,
        "suite_sha256": manifest.suite_sha256,
        "total_files": manifest.total_files,
        "total_cases": manifest.total_cases,
        "total_checks": manifest.total_checks,
        "no_paired_av_cases": manifest.no_paired_av_cases,
        "status_counts": manifest.status_counts,
        "bucket_counts": manifest.bucket_counts,
        "recipe_counts": manifest.recipe_counts,
        "delta_vs_1375": manifest.delta_vs_1375,
        "pairings": manifest.pairings.iter().map(PairFixture::to_json).collect::<Vec<_>>(),
        "rows": manifest.rows.iter().map(ManifestRow::to_json).collect::<Vec<_>>(),
    })
}

fn recompute_manifest_digest(manifest: &mut CorpusManifest) -> Result<(), String> {
    let mut status_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut bucket_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut recipe_counts: BTreeMap<String, usize> = BTreeMap::new();
    for row in &manifest.rows {
        *status_counts
            .entry(row.status.as_str().to_string())
            .or_insert(0) += 1;
        *bucket_counts.entry(row.bucket.clone()).or_insert(0) += 1;
        *recipe_counts.entry(row.recipe.clone()).or_insert(0) += 1;
    }
    manifest.status_counts = status_counts;
    manifest.bucket_counts = bucket_counts;
    manifest.recipe_counts = recipe_counts;
    let canonical_bytes = serde_json::to_vec_pretty(&manifest_canonical_json(manifest))
        .map_err(|e| format!("serialize manifest: {e}"))?;
    manifest.manifest_sha256 = sha256_hex(&sha256(&canonical_bytes));
    Ok(())
}

/// Promote manifest rows from `Unexecuted` to `Verified` ONLY after a clean
/// paired observation report. Matches by full `CheckKey` (never `compact()`
/// alone), recomputes counts and `manifest_sha256` deterministically, and
/// fails closed on a non-clean report.
pub fn promote_verified_rows(
    manifest: &mut CorpusManifest,
    report: &CompareReport,
    verified_keys: &[CheckKey],
) -> Result<usize, String> {
    if !report.is_full_m4_pass() {
        return Err(format!(
            "cannot promote rows on a non-full compare report ({} mismatch(es), unverified {:?})",
            report.mismatches.len(),
            report.unverified_frontends
        ));
    }
    if verified_keys.is_empty() {
        return Ok(0);
    }
    for key in verified_keys {
        if !report.verified_keys.iter().any(|k| k == &key.compact()) {
            return Err(format!(
                "cannot promote key without a complete clean match: {}",
                key.compact()
            ));
        }
    }
    let mut promoted = 0usize;
    for row in &mut manifest.rows {
        if row.status == CheckStatus::Unexecuted && verified_keys.iter().any(|k| k == &row.key) {
            row.status = CheckStatus::Verified;
            row.bucket = "verified_observed_pair".to_string();
            row.reason = "promoted from clean full frontend observation report".to_string();
            promoted += 1;
        }
    }
    recompute_manifest_digest(manifest)?;
    Ok(promoted)
}

/// Load multiple cases' primary source texts and canonical `CheckKey`s in one suite pass.
fn load_cases_sources_and_keys(pairs: &[(&str, &str)]) -> Vec<(String, CheckKey)> {
    let root = repo_root();
    let limits = Limits::defaults();
    let suite = cached_language_suite().expect("load language suite");
    let mut found: BTreeMap<(&str, &str), (String, CheckKey)> = BTreeMap::new();
    for file in &suite.cases {
        let rel_file = file
            .path
            .strip_prefix(&root)
            .unwrap_or(&file.path)
            .to_string_lossy()
            .replace('\\', "/");
        for spec in &file.specs {
            for &(case_id, check_id) in pairs {
                if spec.id != case_id || found.contains_key(&(case_id, check_id)) {
                    continue;
                }
                let resolved =
                    resolve_case(spec.clone(), &file.doc, &suite.fixture_base, &limits).unwrap();
                let source_text = String::from_utf8(resolved.files[0].bytes.clone()).unwrap();
                let mut sibling_files: Vec<String> =
                    spec.files.iter().map(|f| f.path.clone()).collect();
                sibling_files.sort();
                let raw_check = spec
                    .checks
                    .iter()
                    .find(|c| c.id == check_id)
                    .expect("find requested check");
                let (check, _) = apply_defaults(raw_check, &suite.suite.defaults);
                let oracle =
                    resolve_oracle(&spec.id, &check, &suite.fixture_base, &limits).unwrap();
                let key = CheckKey {
                    case_id: spec.id.clone(),
                    check_id: check.id.clone(),
                    source_file: rel_file.clone(),
                    sibling_files,
                    syntax: syntax_name(spec.source.syntax).to_string(),
                    source_sha256: resolved.source_sha256,
                    oracle_sha256: oracle.oracle_sha256,
                };
                found.insert((case_id, check_id), (source_text, key));
            }
        }
    }
    pairs
        .iter()
        .map(|&(cid, chid)| {
            found
                .remove(&(cid, chid))
                .unwrap_or_else(|| panic!("case {cid}::{chid} not found in language.suite.ad"))
        })
        .collect()
}

thread_local! {
    static CASE_SOURCE_CACHE: std::cell::RefCell<BTreeMap<(String, String), (String, CheckKey)>> =
        std::cell::RefCell::new(BTreeMap::new());
}

/// Load one corpus case's source and binding key. `pub(crate)` so the
/// PLAN-1432/1452 consumer replay observes the frozen samples through the
/// same loader the corpus tests use. Results are cached per thread so a test
/// with several frozen samples pays the suite read once.
pub(crate) fn load_case_source_and_key(case_id: &str, check_id: &str) -> (String, CheckKey) {
    let cache_key = (case_id.to_string(), check_id.to_string());
    if let Some(hit) = CASE_SOURCE_CACHE.with(|c| c.borrow().get(&cache_key).cloned()) {
        return hit;
    }
    let loaded = load_cases_sources_and_keys(&[(case_id, check_id)])
        .into_iter()
        .next()
        .unwrap();
    CASE_SOURCE_CACHE.with(|c| {
        c.borrow_mut().insert(cache_key, loaded.clone());
    });
    loaded
}

fn parse_canonical_report(raw: &str) -> (String, Vec<DiagnosticEntry>) {
    let (cst_part, diag_part) = raw
        .split_once("\nDIAGS\n")
        .or_else(|| raw.split_once("DIAGS\n").map(|(a, b)| (a, b)))
        .expect("report must contain DIAGS section");
    let cst = cst_part
        .strip_prefix("CANON\n")
        .unwrap_or(cst_part)
        .to_string();
    let mut diags = Vec::new();
    for line in diag_part.lines() {
        if line.is_empty() {
            continue;
        }
        let (span_str, message) = line
            .split_once(' ')
            .expect("diag line must be '<start>..<end> <message>'");
        let (start_s, end_s) = span_str
            .split_once("..")
            .expect("diag span must be '<start>..<end>'");
        diags.push(DiagnosticEntry {
            start: start_s.parse().expect("diag start"),
            end: end_s.parse().expect("diag end"),
            message: message.to_string(),
        });
    }
    (cst, diags)
}

fn compile_scalar_reference() -> (ace_syntax_runtime::program::GrammarProgram, CompiledScanner) {
    let grammar = ace_syntax_grammar::compile_profile(
        include_str!("../../../../grammars/auto-source.at"),
        "scalar",
    )
    .expect("compile scalar grammar");
    let scanner = CompiledScanner::compile(&grammar).expect("compile scanner");
    (grammar, scanner)
}

fn run_rust_scalar_with(
    grammar: &ace_syntax_runtime::program::GrammarProgram,
    scanner: &CompiledScanner,
    src: &str,
    key: &CheckKey,
) -> FrontendObservation {
    let snapshot = Snapshot::from_text(&std::rc::Rc::new(PageStore::new()), src);
    let parsed = parse_snapshot(grammar, scanner, &snapshot, &Budget::default()).unwrap();
    // Match portable_frontend.rs signed sentinel convention.
    let tree = parsed
        .tree
        .canonical()
        .replace("4294967295", "-1")
        .replace("n4294967293!", "n-2!");
    let diagnostics: Vec<DiagnosticEntry> = parsed
        .tree
        .diags
        .iter()
        .map(|d| DiagnosticEntry {
            start: d.start as usize,
            end: d.end as usize,
            message: d.message.clone(),
        })
        .collect();
    let stage = if diagnostics.is_empty() {
        ParseStage::ParseOk
    } else {
        ParseStage::ParseError
    };
    let lossless = parsed.tree.assert_lossless(&snapshot).is_ok();
    FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: FrontendExecutor::RustReference,
            entrypoint: "ace_syntax_runtime::parse::parse_snapshot".to_string(),
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: ExecutionIdentity::current_platform(),
            profile: "scalar".to_string(),
            grammar_sha256: grammar_source_sha256(),
            status: ExecutionStatus::Executed,
        },
        stage,
        canonical_cst: tree,
        diagnostics,
        lossless,
    }
}

/// Independent Rust `ace-syntax-runtime` reference (`scalar` profile).
pub fn run_rust_scalar_reference(src: &str, key: &CheckKey) -> FrontendObservation {
    let (grammar, scanner) = compile_scalar_reference();
    run_rust_scalar_with(&grammar, &scanner, src, key)
}

/// Handwritten Auto syntax machine running on AV (`app.syntax_smoke.parse_case`).
pub fn run_handwritten_auto_av(tag: &str, src: &str, key: &CheckKey) -> FrontendObservation {
    let call = format!(r#"parse_case("scalar", {src:?})"#);
    let mut files = ace_aac_syntax_conformance::syntax_av_modules();
    files.retain(|(name, _)| name != "paged_file.at" && name != "source_catalog.at");
    files.push((
        "main.at".to_string(),
        format!("use app.syntax_smoke.parse_case\nfn main() Str {{ return {call} }}"),
    ));
    let raw = ace_aac_syntax_conformance::m4_native::run_native(tag, &files)
        .unwrap_or_else(|e| panic!("handwritten Auto native: {e}"));
    let (canonical_cst, diagnostics) = parse_canonical_report(&raw);
    let stage = if diagnostics.is_empty() {
        ParseStage::ParseOk
    } else {
        ParseStage::ParseError
    };
    let lossless = raw.trim() != "LOSSLESS_ERR"
        && !raw.starts_with("PARSE_ERR")
        && !raw.starts_with("DECODE_ERR")
        && !raw.starts_with("SOURCE_ERR");
    FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: FrontendExecutor::HandwrittenAutoAv,
            entrypoint: "app.syntax_smoke.parse_case".to_string(),
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: ExecutionIdentity::current_platform(),
            profile: "scalar".to_string(),
            grammar_sha256: grammar_source_sha256(),
            status: ExecutionStatus::Executed,
        },
        stage,
        canonical_cst: format!("{canonical_cst}\n"),
        diagnostics,
        lossless,
    }
}

/// Synthetic absent-generated observation used ONLY by explicit negative
/// controls (missing/fake/unexecuted lane). Applicable seven-family replay
/// rows consume the real prepared generated frontend in
/// `m4::consumer_replay`; this helper is never used as their result.
pub fn unverified_generated_control(key: &CheckKey) -> FrontendObservation {
    FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: FrontendExecutor::GeneratedAutoAv,
            entrypoint: "unwired:aace_gen_parser::parse_semantic_source".to_string(),
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: ExecutionIdentity::current_platform(),
            profile: "scalar".to_string(),
            grammar_sha256: grammar_source_sha256(),
            status: ExecutionStatus::Unverified {
                reason: "generated AACE frontend not yet wired (owned by PLAN-1423 / Parser-021)"
                    .to_string(),
            },
        },
        stage: ParseStage::Unverified,
        canonical_cst: String::new(),
        diagnostics: Vec::new(),
        lossless: false,
    }
}

/// Strict fail-closed multi-frontend comparator.
///
/// Checks:
/// - Missing rows (deleted from candidate)
/// - Duplicate rows (duplicated in candidate)
/// - Unexpected extra rows
/// - Swapped executor identities (`baseline_expected` vs `candidate_expected`)
/// - Stage, losslessness, canonical CST, diagnostic count, byte span, and message parity
/// - Generated frontend absence (always surfaced in `unverified_frontends`, and turns
///   into a hard `GeneratedUnverified` mismatch when `require_generated == true`).
/// Expected execution identity for one side of a frontend comparison.
/// `entrypoint`/`build_version` are optional so legacy callers that pass
/// module tags can use [`ExpectedIdentity::any_wired`] (which still rejects
/// empty, whitespace-only, or `"unwired:*"` entrypoints, empty build versions,
/// wrong platforms, and non-`Executed` statuses), while strict callers pass
/// [`ExpectedIdentity::exact`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedIdentity {
    pub frontend: FrontendExecutor,
    pub entrypoint: Option<String>,
    pub build_version: Option<String>,
    pub platform: String,
}

impl ExpectedIdentity {
    pub fn any_wired(frontend: FrontendExecutor) -> Self {
        Self {
            frontend,
            entrypoint: None,
            build_version: None,
            platform: ExecutionIdentity::current_platform(),
        }
    }

    pub fn exact(
        frontend: FrontendExecutor,
        entrypoint: impl Into<String>,
        build_version: impl Into<String>,
        platform: impl Into<String>,
    ) -> Self {
        Self {
            frontend,
            entrypoint: Some(entrypoint.into()),
            build_version: Some(build_version.into()),
            platform: platform.into(),
        }
    }
}

fn check_execution_identity(
    k: &str,
    expected: &ExpectedIdentity,
    identity: &ExecutionIdentity,
    mismatches: &mut Vec<MismatchKind>,
) {
    let wired =
        !identity.entrypoint.trim().is_empty() && !identity.entrypoint.starts_with("unwired:");
    let exact_entry_ok = expected
        .entrypoint
        .as_deref()
        .map_or(true, |want| identity.entrypoint == want);
    if !wired || !exact_entry_ok {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "entrypoint",
            expected: expected
                .entrypoint
                .clone()
                .unwrap_or_else(|| "non-empty wired entrypoint".to_string()),
            actual: identity.entrypoint.clone(),
        });
    }
    let version_ok = !identity.build_version.trim().is_empty()
        && expected
            .build_version
            .as_deref()
            .map_or(true, |want| identity.build_version == want);
    if !version_ok {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "build_version",
            expected: expected
                .build_version
                .clone()
                .unwrap_or_else(|| "non-empty build version".to_string()),
            actual: identity.build_version.clone(),
        });
    }
    if identity.platform.trim().is_empty() || identity.platform != expected.platform {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "platform",
            expected: expected.platform.clone(),
            actual: identity.platform.clone(),
        });
    }
    if identity.status != ExecutionStatus::Executed {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "status",
            expected: ExecutionStatus::Executed.as_str().to_string(),
            actual: identity.status.as_str().to_string(),
        });
    }
}

/// Normalize only the known unsigned node-sentinel encodings to the Auto
/// representation (`u32::MAX - k -> -k` for k=1..4: `n4294967294` -> `n-1`,
/// `n4294967293` -> `n-2`, `n4294967292` -> `n-3`, `n4294967291` -> `n-4`;
/// standalone `4294967295` -> `-1` for the NO_FIELD/field bit). Any other
/// 10-digit `n4...` sentinel is returned unchanged and reported in the
/// second vector so a difference can never be hidden by a broad rule.
pub(crate) fn normalize_replay_sentinels(dump: &str) -> (String, Vec<String>) {
    let bytes = dump.as_bytes();
    let mut out = String::with_capacity(dump.len());
    let mut unknown = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'n' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let digits = &dump[i + 1..j];
            let mapped = if digits.len() == 10 {
                match digits.parse::<u32>() {
                    Ok(4294967294) => Some("n-1"),
                    Ok(4294967293) => Some("n-2"),
                    Ok(4294967292) => Some("n-3"),
                    Ok(4294967291) => Some("n-4"),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(mapped) = mapped {
                out.push_str(mapped);
            } else {
                if digits.len() == 10 && digits.parse::<u32>().is_ok() {
                    unknown.push(format!("n{digits}"));
                }
                out.push_str(&dump[i..j]);
            }
            i = j;
            continue;
        }
        if b.is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let digits = &dump[i..j];
            if digits == "4294967295" && (i == 0 || !bytes[i - 1].is_ascii_digit()) {
                out.push_str("-1");
            } else {
                out.push_str(digits);
            }
            i = j;
            continue;
        }
        out.push(b as char);
        i += 1;
    }
    (out, unknown)
}

fn compare_observation_pair(
    k: &str,
    expected_baseline: &ExpectedIdentity,
    expected_other: &ExpectedIdentity,
    base_obs: &FrontendObservation,
    other_obs: &FrontendObservation,
    mismatches: &mut Vec<MismatchKind>,
) {
    if base_obs.identity.frontend != expected_baseline.frontend
        || other_obs.identity.frontend != expected_other.frontend
    {
        mismatches.push(MismatchKind::ExecutorSwap {
            key: k.to_string(),
            expected_baseline: expected_baseline.frontend.as_str().to_string(),
            expected_candidate: expected_other.frontend.as_str().to_string(),
            actual_baseline: base_obs.identity.frontend.as_str().to_string(),
            actual_candidate: other_obs.identity.frontend.as_str().to_string(),
        });
        return;
    }

    check_execution_identity(k, expected_baseline, &base_obs.identity, mismatches);
    check_execution_identity(k, expected_other, &other_obs.identity, mismatches);

    // Bind every field of the 7-part CheckKey (F-01: compact() alone omits digests and sibling names).
    if base_obs.key.source_sha256 != other_obs.key.source_sha256 {
        mismatches.push(MismatchKind::KeyBindingMismatch {
            key: k.to_string(),
            field: "source_sha256",
            expected: base_obs.key.source_sha256.clone(),
            actual: other_obs.key.source_sha256.clone(),
        });
    }
    if base_obs.key.oracle_sha256 != other_obs.key.oracle_sha256 {
        mismatches.push(MismatchKind::KeyBindingMismatch {
            key: k.to_string(),
            field: "oracle_sha256",
            expected: base_obs.key.oracle_sha256.clone(),
            actual: other_obs.key.oracle_sha256.clone(),
        });
    }
    if base_obs.key.sibling_files != other_obs.key.sibling_files {
        mismatches.push(MismatchKind::KeyBindingMismatch {
            key: k.to_string(),
            field: "sibling_files",
            expected: format!("{:?}", base_obs.key.sibling_files),
            actual: format!("{:?}", other_obs.key.sibling_files),
        });
    }
    if base_obs.identity.profile != other_obs.identity.profile {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "profile",
            expected: base_obs.identity.profile.clone(),
            actual: other_obs.identity.profile.clone(),
        });
    }
    if base_obs.identity.grammar_sha256 != other_obs.identity.grammar_sha256 {
        mismatches.push(MismatchKind::IdentityMismatch {
            key: k.to_string(),
            field: "grammar_sha256",
            expected: base_obs.identity.grammar_sha256.clone(),
            actual: other_obs.identity.grammar_sha256.clone(),
        });
    }

    if base_obs.stage != other_obs.stage {
        mismatches.push(MismatchKind::StageMismatch {
            key: k.to_string(),
            expected: base_obs.stage.as_str().to_string(),
            actual: other_obs.stage.as_str().to_string(),
        });
    }
    if base_obs.lossless != other_obs.lossless {
        mismatches.push(MismatchKind::LosslessMismatch {
            key: k.to_string(),
            expected: base_obs.lossless,
            actual: other_obs.lossless,
        });
    }
    if base_obs.canonical_cst != other_obs.canonical_cst {
        mismatches.push(MismatchKind::CstMismatch { key: k.to_string() });
    }
    if base_obs.diagnostics.len() != other_obs.diagnostics.len() {
        mismatches.push(MismatchKind::DiagnosticCountMismatch {
            key: k.to_string(),
            expected: base_obs.diagnostics.len(),
            actual: other_obs.diagnostics.len(),
        });
    } else {
        for (i, (bd, cd)) in base_obs
            .diagnostics
            .iter()
            .zip(other_obs.diagnostics.iter())
            .enumerate()
        {
            if (bd.start, bd.end) != (cd.start, cd.end) {
                mismatches.push(MismatchKind::SpanMismatch {
                    key: k.to_string(),
                    diag_index: i,
                    expected: (bd.start, bd.end),
                    actual: (cd.start, cd.end),
                });
            }
            if bd.message != cd.message {
                mismatches.push(MismatchKind::DiagnosticMessageMismatch {
                    key: k.to_string(),
                    diag_index: i,
                    expected: bd.message.clone(),
                    actual: cd.message.clone(),
                });
            }
        }
    }
}

fn mark_unverified_frontend(unverified_frontends: &mut Vec<String>, name: &str) {
    if !unverified_frontends.iter().any(|s| s == name) {
        unverified_frontends.push(name.to_string());
    }
}

pub fn compare_frontends(
    expected_baseline_executor: FrontendExecutor,
    expected_candidate_executor: FrontendExecutor,
    baseline: &[FrontendObservation],
    candidate: &[FrontendObservation],
    generated: Option<&[FrontendObservation]>,
    require_generated: bool,
) -> CompareReport {
    let expected_baseline = ExpectedIdentity::any_wired(expected_baseline_executor);
    let expected_candidate = ExpectedIdentity::any_wired(expected_candidate_executor);
    compare_frontends_with_expected(
        &expected_baseline,
        &expected_candidate,
        None,
        baseline,
        candidate,
        generated,
        require_generated,
    )
}

pub fn compare_frontends_with_expected(
    expected_baseline: &ExpectedIdentity,
    expected_candidate: &ExpectedIdentity,
    expected_generated: Option<&ExpectedIdentity>,
    baseline: &[FrontendObservation],
    candidate: &[FrontendObservation],
    generated: Option<&[FrontendObservation]>,
    require_generated: bool,
) -> CompareReport {
    let mut mismatches = Vec::new();
    let mut unverified_frontends = Vec::new();
    let mut verified_keys: Vec<String> = Vec::new();
    let mut pair_clean = BTreeSet::new();

    let mut base_map: BTreeMap<String, &FrontendObservation> = BTreeMap::new();
    for obs in baseline {
        let k = obs.key.compact();
        if base_map.contains_key(&k) {
            mismatches.push(MismatchKind::DuplicateKey { key: k });
        } else {
            base_map.insert(k, obs);
        }
    }

    let mut cand_map: BTreeMap<String, &FrontendObservation> = BTreeMap::new();
    for obs in candidate {
        let k = obs.key.compact();
        if cand_map.contains_key(&k) {
            mismatches.push(MismatchKind::DuplicateKey { key: k });
        } else {
            cand_map.insert(k, obs);
        }
    }

    for (k, base_obs) in &base_map {
        let Some(cand_obs) = cand_map.get(k) else {
            mismatches.push(MismatchKind::MissingKey { key: k.clone() });
            continue;
        };
        let before = mismatches.len();
        compare_observation_pair(
            k,
            expected_baseline,
            expected_candidate,
            base_obs,
            cand_obs,
            &mut mismatches,
        );
        if mismatches.len() == before {
            pair_clean.insert(k.clone());
        }
    }

    for k in cand_map.keys() {
        if !base_map.contains_key(k) {
            mismatches.push(MismatchKind::UnexpectedKey { key: k.clone() });
        }
    }

    let default_gen_expected = ExpectedIdentity::any_wired(FrontendExecutor::GeneratedAutoAv);
    let gen_expected = expected_generated.unwrap_or(&default_gen_expected);
    let gen_name = FrontendExecutor::GeneratedAutoAv.as_str();
    match generated {
        None => {
            mark_unverified_frontend(&mut unverified_frontends, gen_name);
            if require_generated {
                for k in base_map.keys() {
                    mismatches.push(MismatchKind::GeneratedUnverified {
                        key: k.clone(),
                        reason: "generated frontend observations absent".to_string(),
                    });
                }
            }
        }
        Some(gen_obs) => {
            // F-02: validate coverage, uniqueness, executor identity, and full parity
            // on generated rows; empty slice against non-empty baseline fails closed.
            let mut gen_map: BTreeMap<String, &FrontendObservation> = BTreeMap::new();
            for obs in gen_obs {
                let k = obs.key.compact();
                if gen_map.contains_key(&k) {
                    mismatches.push(MismatchKind::DuplicateKey { key: k });
                } else {
                    gen_map.insert(k, obs);
                }
            }

            for (k, base_obs) in &base_map {
                let Some(g_obs) = gen_map.get(k) else {
                    mark_unverified_frontend(&mut unverified_frontends, gen_name);
                    if require_generated {
                        mismatches.push(MismatchKind::GeneratedUnverified {
                            key: k.clone(),
                            reason: "generated frontend observation missing for key".to_string(),
                        });
                    }
                    continue;
                };
                if g_obs.identity.frontend != FrontendExecutor::GeneratedAutoAv {
                    mismatches.push(MismatchKind::ExecutorSwap {
                        key: k.clone(),
                        expected_baseline: expected_baseline.frontend.as_str().to_string(),
                        expected_candidate: gen_name.to_string(),
                        actual_baseline: base_obs.identity.frontend.as_str().to_string(),
                        actual_candidate: g_obs.identity.frontend.as_str().to_string(),
                    });
                    continue;
                }
                match &g_obs.identity.status {
                    ExecutionStatus::Unverified { reason } => {
                        mark_unverified_frontend(&mut unverified_frontends, gen_name);
                        if require_generated {
                            mismatches.push(MismatchKind::GeneratedUnverified {
                                key: k.clone(),
                                reason: reason.clone(),
                            });
                        }
                    }
                    ExecutionStatus::Executed => {
                        let before = mismatches.len();
                        compare_observation_pair(
                            k,
                            expected_baseline,
                            gen_expected,
                            base_obs,
                            g_obs,
                            &mut mismatches,
                        );
                        if mismatches.len() == before && pair_clean.contains(k) {
                            verified_keys.push(k.clone());
                        }
                    }
                }
            }

            for k in gen_map.keys() {
                if !base_map.contains_key(k) {
                    mismatches.push(MismatchKind::UnexpectedKey { key: k.clone() });
                }
            }
        }
    }

    let matched_keys = base_map
        .keys()
        .filter(|k| cand_map.contains_key(*k))
        .count();
    verified_keys.sort();
    CompareReport {
        matched_keys,
        unverified_frontends,
        mismatches,
        verified_keys,
    }
}

#[test]
fn v01_corpus_manifest_is_complete_unique_and_reconciles_1375() {
    let root = repo_root();
    let suite_path = root.join("crates/auto-lang/test/cases/language.suite.ad");
    let limits = Limits::defaults();
    let suite = load_suite(&suite_path, &limits).expect("load suite");
    assert!(
        suite.errors.is_empty(),
        "suite load errors: {:?}",
        suite.errors
    );

    let m1 = build_manifest_from_suite(&root, &suite, &limits).expect("build manifest #1");
    let m2 = build_manifest_from_suite(&root, &suite, &limits).expect("build manifest #2");

    // Deterministic replay produces identical digest.
    assert_eq!(m1.manifest_sha256, m2.manifest_sha256);
    assert_eq!(m1.schema, MANIFEST_SCHEMA);
    assert_eq!(
        m1.suite_path,
        "crates/auto-lang/test/cases/language.suite.ad"
    );
    assert_eq!(
        m1.suite_sha256, "939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc",
        "language.suite.ad SHA-256 matches PLAN-1375 baseline"
    );
    assert_eq!(m1.delta_vs_1375["delta_checks"], 0);
    assert_eq!(m1.recipe_counts.values().sum::<usize>(), m1.total_checks);
    assert_eq!(m1.total_files, PLAN_1375_FILES, "file count vs PLAN-1375");
    assert_eq!(m1.total_cases, PLAN_1375_CASES, "case count vs PLAN-1375");
    assert_eq!(
        m1.total_checks, PLAN_1375_CHECKS,
        "check count vs PLAN-1375"
    );
    assert_eq!(
        m1.no_paired_av_cases, PLAN_1375_GEN1_NO_PAIRED_AV,
        "no_paired_av_cases vs PLAN-1375"
    );
    assert_eq!(m1.rows.len(), m1.total_checks);

    // Every row has complete identity fields and unique (case_id, check_id).
    let mut seen = BTreeSet::new();
    for row in &m1.rows {
        assert!(!row.key.case_id.is_empty());
        assert!(!row.key.check_id.is_empty());
        assert!(!row.key.source_file.is_empty());
        assert!(!row.key.syntax.is_empty());
        assert_eq!(row.key.source_sha256.len(), 64, "source SHA-256 hex");
        assert_eq!(row.key.oracle_sha256.len(), 64, "oracle SHA-256 hex");
        assert!(seen.insert((&row.key.case_id, &row.key.check_id)));
    }

    // AC-SCOPE-PYTHON stays separated as external service scope.
    assert_eq!(
        m1.bucket_counts
            .get("declared_skip_ac_scope_python")
            .copied()
            .unwrap_or(0),
        PLAN_1375_AC_SCOPE_PYTHON
    );
    assert_eq!(
        m1.bucket_counts
            .get("declared_skip_d_1144_01")
            .copied()
            .unwrap_or(0),
        36
    );
    assert_eq!(
        m1.bucket_counts
            .get("declared_skip_d_1144_c1")
            .copied()
            .unwrap_or(0),
        14
    );
    assert_eq!(
        m1.bucket_counts
            .get("declared_skip_a2x_c_provider_unsupported")
            .copied()
            .unwrap_or(0),
        2
    );

    // All 7 representative pairing categories are explicitly present.
    let families: BTreeSet<&str> = m1.pairings.iter().map(|p| p.family).collect();
    for required in [
        "ordinary_function",
        "alias",
        "borrow",
        "interpolation",
        "age",
        "config",
        "incremental",
    ] {
        assert!(families.contains(required), "missing pairing {required}");
    }
    let config_pair = m1.pairings.iter().find(|p| p.family == "config").unwrap();
    assert_eq!(config_pair.status, "missing_language_corpus_case");

    // Static manifest must never preset checks as verified before observation.
    assert_eq!(
        m1.status_counts.get("verified").copied().unwrap_or(0),
        0,
        "fresh static manifest must not preset CheckStatus::Verified"
    );

    println!(
        "M4_V01 files={} cases={} checks={} manifest_sha256={} status={:?} buckets={:?}",
        m1.total_files,
        m1.total_cases,
        m1.total_checks,
        m1.manifest_sha256,
        m1.status_counts,
        m1.bucket_counts
    );
}

#[test]
fn v02_valid_ordinary_function_parity_and_stable_identity() {
    let (src, key) = load_case_source_and_key(V02_VALID_CASE_ID, "av");
    let (grammar, scanner) = compile_scalar_reference();
    let rust1 = run_rust_scalar_with(&grammar, &scanner, &src, &key);
    let rust2 = run_rust_scalar_with(&grammar, &scanner, &src, &key);
    assert_eq!(rust1.canonical_cst, rust2.canonical_cst);
    assert_eq!(rust1.identity, rust2.identity);
    assert_eq!(rust1.stage, ParseStage::ParseOk);
    assert!(rust1.lossless);
    assert!(rust1.diagnostics.is_empty());

    let auto_obs = run_handwritten_auto_av("m4_v02_valid", &src, &key);
    assert_eq!(rust1.identity.to_json()["status"], "executed");
    // Applicable generated observation is owned by m4::consumer_replay;
    // this legacy comparator test supplies no generated lane.
    let report = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &[rust1.clone()],
        &[auto_obs],
        None,
        false,
    );
    assert!(
        report.is_pair_clean(),
        "mismatches: {:?}",
        report.mismatches
    );
    assert!(!report.is_full_m4_pass(), "generated frontend is absent");
    assert_eq!(report.unverified_frontends, vec!["generated-auto-av"]);

    println!(
        "M4_V02_VALID key={} platform={} src_sha={} oracle_sha={} grammar_sha={}",
        key.compact(),
        rust1.identity.platform,
        key.source_sha256,
        key.oracle_sha256,
        rust1.identity.grammar_sha256
    );
}

#[test]
fn v02_missing_right_brace_preserves_stage_and_span() {
    let (src, key) = load_case_source_and_key(V02_INVALID_CASE_ID, "av");
    let rust_obs = run_rust_scalar_reference(&src, &key);
    assert_eq!(rust_obs.stage, ParseStage::ParseError);
    assert!(
        rust_obs.lossless,
        "error-recovery CST must still be byte-lossless against original snapshot"
    );
    assert_eq!(rust_obs.diagnostics.len(), 1);
    assert_eq!(rust_obs.diagnostics[0].start, 0);
    assert_eq!(rust_obs.diagnostics[0].end, src.len());

    let auto_obs = run_handwritten_auto_av("m4_v02_missing_rbrace", &src, &key);
    assert!(
        auto_obs.lossless,
        "handwritten Auto AV recovery CST must report lossless reconstruction"
    );
    let report = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &[rust_obs.clone()],
        &[auto_obs],
        None,
        false,
    );
    assert!(
        report.is_pair_clean(),
        "mismatches: {:?}",
        report.mismatches
    );
    assert!(!report.is_full_m4_pass());
    assert_eq!(report.unverified_frontends, vec!["generated-auto-av"]);

    println!(
        "M4_V02_MISSING_RBRACE key={} span={}..{} msg={:?}",
        key.compact(),
        rust_obs.diagnostics[0].start,
        rust_obs.diagnostics[0].end,
        rust_obs.diagnostics[0].message
    );
}

#[test]
fn v03_comparator_catches_delete_duplicate_span_and_executor_swap() {
    let loaded =
        load_cases_sources_and_keys(&[(V02_VALID_CASE_ID, "av"), (V02_INVALID_CASE_ID, "av")]);
    let (src_ok, key_ok) = loaded[0].clone();
    let (src_bad, key_bad) = loaded[1].clone();

    let (grammar, scanner) = compile_scalar_reference();
    let base_ok = run_rust_scalar_with(&grammar, &scanner, &src_ok, &key_ok);
    let base_bad = run_rust_scalar_with(&grammar, &scanner, &src_bad, &key_bad);
    let mut cand_ok = base_ok.clone();
    cand_ok.identity.frontend = FrontendExecutor::HandwrittenAutoAv;
    cand_ok.identity.entrypoint = "app.syntax_smoke.parse_case".to_string();
    let mut cand_bad = base_bad.clone();
    cand_bad.identity.frontend = FrontendExecutor::HandwrittenAutoAv;
    cand_bad.identity.entrypoint = "app.syntax_smoke.parse_case".to_string();

    let baseline = vec![base_ok.clone(), base_bad.clone()];
    let candidate = vec![cand_ok.clone(), cand_bad.clone()];
    let gen_unverified = vec![
        unverified_generated_control(&key_ok),
        unverified_generated_control(&key_bad),
    ];

    // Positive control: intact pair passes, while generated remains unverified.
    let ok_report = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&gen_unverified),
        false,
    );
    assert!(ok_report.is_pair_clean());
    assert!(!ok_report.is_full_m4_pass());
    assert_eq!(ok_report.unverified_frontends, vec!["generated-auto-av"]);

    // Mutation 1: delete one entry.
    let deleted = vec![cand_ok.clone()];
    let r_del = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &deleted,
        None,
        false,
    );
    assert!(!r_del.is_pair_clean());
    assert!(matches!(
        r_del.mismatches.as_slice(),
        [MismatchKind::MissingKey { key }] if key == &key_bad.compact()
    ));

    // Mutation 2: duplicate one entry.
    let duped = vec![cand_ok.clone(), cand_ok.clone(), cand_bad.clone()];
    let r_dup = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &duped,
        None,
        false,
    );
    assert!(!r_dup.is_pair_clean());
    assert!(matches!(
        r_dup.mismatches.as_slice(),
        [MismatchKind::DuplicateKey { key }] if key == &key_ok.compact()
    ));

    // Mutation 3: shift one diagnostic byte span by +1.
    let mut shifted_bad = cand_bad.clone();
    shifted_bad.diagnostics[0].end += 1;
    let r_span = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[cand_ok.clone(), shifted_bad],
        None,
        false,
    );
    assert!(!r_span.is_pair_clean());
    assert!(matches!(
        r_span.mismatches.as_slice(),
        [MismatchKind::SpanMismatch { key, diag_index: 0, expected, actual }]
            if key == &key_bad.compact() && actual.1 == expected.1 + 1
    ));

    // Mutation 4: swap executor identities between baseline and candidate.
    let r_swap = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &candidate,
        &baseline,
        None,
        false,
    );
    assert!(!r_swap.is_pair_clean());
    assert_eq!(r_swap.mismatches.len(), 2);
    assert!(r_swap.mismatches.iter().all(|m| matches!(
        m,
        MismatchKind::ExecutorSwap {
            expected_baseline,
            expected_candidate,
            actual_baseline,
            actual_candidate,
            ..
        } if expected_baseline == "rust-reference"
            && expected_candidate == "handwritten-auto-av"
            && actual_baseline == "handwritten-auto-av"
            && actual_candidate == "rust-reference"
    )));

    // Recovery control: restoring original passes pair comparison, but requiring
    // the absent generated frontend still fails closed as Unverified.
    let r_req_gen = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&gen_unverified),
        true,
    );
    assert!(!r_req_gen.is_pair_clean());
    assert!(r_req_gen
        .mismatches
        .iter()
        .all(|m| matches!(m, MismatchKind::GeneratedUnverified { .. })));

    // F-01 controls: mutating source_sha256, oracle_sha256, sibling name (same len),
    // or grammar_sha256 must fail closed even when compact() matches.
    let mut bad_src_sha = cand_ok.clone();
    bad_src_sha.key.source_sha256 = "0".repeat(64);
    let r_src_sha = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[bad_src_sha, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_src_sha.mismatches.as_slice(),
        [MismatchKind::KeyBindingMismatch {
            field: "source_sha256",
            ..
        }]
    ));

    let mut bad_oracle_sha = cand_ok.clone();
    bad_oracle_sha.key.oracle_sha256 = "f".repeat(64);
    let r_oracle_sha = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[bad_oracle_sha, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_oracle_sha.mismatches.as_slice(),
        [MismatchKind::KeyBindingMismatch {
            field: "oracle_sha256",
            ..
        }]
    ));

    let mut base_with_sib = base_ok.clone();
    base_with_sib.key.sibling_files = vec!["a.at".to_string()];
    let mut cand_with_renamed_sib = cand_ok.clone();
    cand_with_renamed_sib.key.sibling_files = vec!["b.at".to_string()];
    let r_sib = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &[base_with_sib],
        &[cand_with_renamed_sib],
        None,
        false,
    );
    assert!(matches!(
        r_sib.mismatches.as_slice(),
        [MismatchKind::KeyBindingMismatch {
            field: "sibling_files",
            ..
        }]
    ));

    let mut bad_grammar = cand_ok.clone();
    bad_grammar.identity.grammar_sha256 = "a".repeat(64);
    let r_grammar = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[bad_grammar, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_grammar.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "grammar_sha256",
            ..
        }]
    ));

    // F-02 controls: Some(&[]) fails closed as unverified; wrong executor or shifted
    // span on executed generated rows fails; complete matching executed rows pass.
    let r_empty_gen = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&[]),
        true,
    );
    assert!(!r_empty_gen.is_pair_clean());
    assert!(!r_empty_gen.is_full_m4_pass());
    assert_eq!(r_empty_gen.unverified_frontends, vec!["generated-auto-av"]);
    assert_eq!(r_empty_gen.mismatches.len(), 2);
    assert!(r_empty_gen
        .mismatches
        .iter()
        .all(|m| matches!(m, MismatchKind::GeneratedUnverified { .. })));

    let mut gen_ok = base_ok.clone();
    gen_ok.identity.frontend = FrontendExecutor::GeneratedAutoAv;
    gen_ok.identity.entrypoint = "aace_gen_parser::parse_semantic_source".to_string();
    let mut gen_bad = base_bad.clone();
    gen_bad.identity.frontend = FrontendExecutor::GeneratedAutoAv;
    gen_bad.identity.entrypoint = "aace_gen_parser::parse_semantic_source".to_string();

    // T-00 / T-02b ① controls: full ExecutionIdentity validation (exact via
    // `compare_frontends_with_expected` and empty/unwired via `compare_frontends`)
    // plus real lossless reconstruction check.
    let exp_base = ExpectedIdentity::exact(
        FrontendExecutor::RustReference,
        "ace_syntax_runtime::parse::parse_snapshot",
        env!("CARGO_PKG_VERSION"),
        ExecutionIdentity::current_platform(),
    );
    let exp_cand = ExpectedIdentity::exact(
        FrontendExecutor::HandwrittenAutoAv,
        "app.syntax_smoke.parse_case",
        env!("CARGO_PKG_VERSION"),
        ExecutionIdentity::current_platform(),
    );
    let exp_gen = ExpectedIdentity::exact(
        FrontendExecutor::GeneratedAutoAv,
        "aace_gen_parser::parse_semantic_source",
        env!("CARGO_PKG_VERSION"),
        ExecutionIdentity::current_platform(),
    );

    let mut bad_entry = cand_ok.clone();
    bad_entry.identity.entrypoint = "app.syntax_smoke.wrong_entry".to_string();
    let r_entry = compare_frontends_with_expected(
        &exp_base,
        &exp_cand,
        Some(&exp_gen),
        &baseline,
        &[bad_entry, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_entry.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "entrypoint",
            ..
        }]
    ));

    let mut base_bad_entry = base_ok.clone();
    base_bad_entry.identity.entrypoint.clear();
    let r_base_entry = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &[base_bad_entry, base_bad.clone()],
        &candidate,
        None,
        false,
    );
    assert!(matches!(
        r_base_entry.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "entrypoint",
            ..
        }]
    ));

    let mut gen_unwired_entry = gen_ok.clone();
    gen_unwired_entry.identity.entrypoint = "unwired:aace_gen_parser::stub".to_string();
    let r_gen_entry = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&[gen_unwired_entry, gen_bad.clone()]),
        true,
    );
    assert!(matches!(
        r_gen_entry.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "entrypoint",
            ..
        }]
    ));

    let mut bad_ver = cand_ok.clone();
    bad_ver.identity.build_version = "0.0.0-stale".to_string();
    let r_ver = compare_frontends_with_expected(
        &exp_base,
        &exp_cand,
        Some(&exp_gen),
        &baseline,
        &[bad_ver, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_ver.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "build_version",
            ..
        }]
    ));

    let mut empty_ver = cand_ok.clone();
    empty_ver.identity.build_version.clear();
    let r_empty_ver = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[empty_ver, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_empty_ver.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "build_version",
            ..
        }]
    ));

    let mut bad_plat = cand_ok.clone();
    bad_plat.identity.platform = "wrong-os-arch".to_string();
    let r_plat = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[bad_plat, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_plat.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "platform",
            ..
        }]
    ));

    let mut base_unverified_status = base_ok.clone();
    base_unverified_status.identity.status = ExecutionStatus::Unverified {
        reason: "not actually executed".to_string(),
    };
    let r_base_status = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &[base_unverified_status, base_bad.clone()],
        &candidate,
        None,
        false,
    );
    assert!(matches!(
        r_base_status.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "status",
            ..
        }]
    ));

    let mut cand_unverified_status = cand_ok.clone();
    cand_unverified_status.identity.status = ExecutionStatus::Unverified {
        reason: "not actually executed".to_string(),
    };
    let r_cand_status = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[cand_unverified_status, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_cand_status.mismatches.as_slice(),
        [MismatchKind::IdentityMismatch {
            field: "status",
            ..
        }]
    ));

    // Real lossless reconstruction failure control: tamper snapshot bytes.
    let store = std::rc::Rc::new(PageStore::new());
    let snap_ok = Snapshot::from_text(&store, &src_ok);
    let parsed_ok = parse_snapshot(&grammar, &scanner, &snap_ok, &Budget::default()).unwrap();
    assert!(parsed_ok.tree.assert_lossless(&snap_ok).is_ok());
    let tampered_src = format!("{} ", src_ok);
    let snap_tampered = Snapshot::from_text(&store, &tampered_src);
    assert!(
        parsed_ok.tree.assert_lossless(&snap_tampered).is_err(),
        "damaged lossless reconstruction must fail assert_lossless"
    );
    let mut bad_lossless = cand_ok.clone();
    bad_lossless.lossless = false;
    let r_lossless = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &[bad_lossless, cand_bad.clone()],
        None,
        false,
    );
    assert!(matches!(
        r_lossless.mismatches.as_slice(),
        [MismatchKind::LosslessMismatch {
            expected: true,
            actual: false,
            ..
        }]
    ));

    // Promotion gate controls: dirty report refuses, clean report promotes exact keys only.
    let mut manifest = load_language_corpus_manifest().expect("load manifest for promotion test");
    assert_eq!(
        manifest.status_counts.get("verified").copied().unwrap_or(0),
        0
    );
    let before_sha = manifest.manifest_sha256.clone();
    assert!(
        promote_verified_rows(&mut manifest, &r_lossless, &[key_ok.clone()]).is_err(),
        "dirty report must refuse promotion"
    );
    assert_eq!(manifest.manifest_sha256, before_sha);
    assert!(
        promote_verified_rows(
            &mut manifest,
            &ok_report,
            &[key_ok.clone(), key_bad.clone()]
        )
        .is_err(),
        "pair-clean report with an unverified generated lane must refuse promotion"
    );
    assert_eq!(manifest.manifest_sha256, before_sha);

    let mut gen_wrong_exec = gen_bad.clone();
    gen_wrong_exec.identity.frontend = FrontendExecutor::HandwrittenAutoAv;
    let r_gen_exec = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&[gen_ok.clone(), gen_wrong_exec]),
        true,
    );
    assert!(matches!(
        r_gen_exec.mismatches.as_slice(),
        [MismatchKind::ExecutorSwap { expected_candidate, .. }] if expected_candidate == "generated-auto-av"
    ));

    let mut gen_bad_span = gen_bad.clone();
    gen_bad_span.diagnostics[0].end += 2;
    let r_gen_span = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&[gen_ok.clone(), gen_bad_span]),
        true,
    );
    assert!(matches!(
        r_gen_span.mismatches.as_slice(),
        [MismatchKind::SpanMismatch { key, .. }] if key == &key_bad.compact()
    ));

    let r_gen_full = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &baseline,
        &candidate,
        Some(&[gen_ok, gen_bad]),
        true,
    );
    assert!(r_gen_full.is_pair_clean());
    assert!(r_gen_full.is_full_m4_pass());
    assert_eq!(
        r_gen_full.verified_keys,
        vec![key_ok.compact(), key_bad.compact()]
    );
    let promoted = promote_verified_rows(
        &mut manifest,
        &r_gen_full,
        &[key_ok.clone(), key_bad.clone()],
    )
    .expect("full clean report with executed generated keys promotes exact observed keys");
    assert_eq!(promoted, 2);
    assert_eq!(
        manifest.status_counts.get("verified").copied().unwrap_or(0),
        2
    );
    assert_ne!(manifest.manifest_sha256, before_sha);
    let mut extra = key_ok.clone();
    extra.check_id = "not-observed".to_string();
    assert!(
        promote_verified_rows(&mut manifest, &r_gen_full, &[extra]).is_err(),
        "a key missing from the full report must refuse promotion"
    );

    println!("M4_V03 all 4 negative controls + F-01/F-02 controls + recovery PASSED");
}
