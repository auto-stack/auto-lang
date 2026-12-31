//! PLAN-1053 `ac-aac-gen1/native-run-v1` recipe adapter (probe/run seam):
//! the Gen1 native AAC compiler as the corpus AC runner.
//!
//! The case's Auto source rides the whole Gen1 chain — the prepared
//! `aac1053-compile` exe (the whole-subject Auto compiler, mir mode) ->
//! ABC -> the 1051 `ace-aac-bridge` machine service -> parent-side link ->
//! the real PE run — inside the bounded `gen1-worker` single-exchange
//! process (`gen1worker/1`). Judgement is entirely parent-side against
//! the corpus row's own exit, byte-stream, diagnostic AND staged
//! observation oracles. The worker emits the observations independently of
//! the expected outcomes.
//!
//! Tool identity: the worker admits the compile exe and the bridge tool
//! from the `AAC1053_GEN1_DIR` preparation manifests (digest-pinned) on
//! every request; the adapter locates/builds the worker binary the same
//! way the mn recipe locates its worker (`AC_GEN1_WORKER` env override
//! first, then the ace workspace build under containment).
//!
//! PLAN-1141 staged observation contract: the declared `av_channel` (PLAN-862
//! value/unit, including a unit channel beside non-empty stdout), `result`
//! (legacy-display text), `artifacts`, `trace` and `nodes` faces are judged
//! from REAL observations of the same chain. A face the lane cannot produce
//! is a NAMED production gap (family + code + owner), never a silent skip and
//! never an unowned adapter error; the worker reports `observable: false`
//! with the producer boundary instead of inventing a value.

use std::path::{Path, PathBuf};
use std::process::Command;

use auto_test_case::compare::{compare_bytes, match_message, Mismatch};
use auto_test_case::contract::{
    CheckSpec, Completion, EntryMode, MessageMatcher, Stage, StreamExpect, Syntax,
};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};
use auto_tool_execution::{
    run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
};

use super::avm::Verdict;
use super::materialize;

pub const GEN1_RECIPE: &str = "ac-aac-gen1/native-run-v1";
const PE_STREAM_CAP: usize = 4096;

// ------------------------------------------------------------------
// PLAN-1143 T-01: the frozen corpus manifest (`aac-cl-manifest/1`).
// ------------------------------------------------------------------

/// Freeze the required CL list from the corpus suite alone: the same row
/// enumeration `gen1_cl_matrix_replay` judges, with no compiler run and no
/// result in existence. Each row carries the corpus's own case/check
/// identity, the resolved source and oracle digests, and the corpus's own
/// applicability exclusions. The certification parent gate reconciles every
/// generation's receipt against this list, so the denominator is fixed
/// before any generation can report.
pub fn freeze_corpus_manifest(
    suite_path: &Path,
    limits: &auto_test_case::admission::Limits,
) -> Result<super::ac_gen1_receipt::CorpusManifest, String> {
    use auto_test_case::ir::{resolve_case, resolve_oracle};
    use auto_test_case::{discovery, suite};

    use super::ac_av::{AV_LANGUAGE_SOURCE_RECIPE, AV_RECIPE};
    use super::ac_gen1_receipt::{CorpusManifest, ManifestRow, CL_MANIFEST_SCHEMA};

    let suite = discovery::load_suite(suite_path, limits)
        .map_err(|error| format!("load the CL suite: {error}"))?;
    if !suite.errors.is_empty() {
        return Err(format!(
            "canonical CL discovery is not clean: {:?}",
            suite.errors
        ));
    }
    let mut rows = Vec::new();
    for file in &suite.cases {
        for spec in &file.specs {
            let checks: Vec<CheckSpec> = spec
                .checks
                .iter()
                .map(|check| suite::apply_defaults(check, &suite.suite.defaults).0)
                .filter(|check| {
                    matches!(
                        check.options.probe_recipe.as_deref(),
                        Some(AV_LANGUAGE_SOURCE_RECIPE) | Some(AV_RECIPE)
                    )
                })
                .collect();
            let source_sha256 = resolve_case(spec.clone(), &file.doc, &suite.fixture_base, limits)
                .map(|case| case.source_sha256)
                .unwrap_or_default();
            if checks.is_empty() {
                rows.push(ManifestRow {
                    case: spec.id.clone(),
                    check: "none".into(),
                    required: false,
                    source_sha256,
                    oracle_sha256: String::new(),
                    reason: "case declares no AV language-source probe check".into(),
                });
                continue;
            }
            for check in checks {
                let skip = spec.status_skip.as_ref().or(check.skip.as_ref());
                let oracle_sha256 = resolve_oracle(&spec.id, &check, &suite.fixture_base, limits)
                    .map(|oracle| oracle.oracle_sha256)
                    .unwrap_or_default();
                rows.push(ManifestRow {
                    case: spec.id.clone(),
                    check: check.id.clone(),
                    required: skip.is_none(),
                    source_sha256: source_sha256.clone(),
                    oracle_sha256,
                    reason: skip
                        .map(|skip| format!("{} (issue {})", skip.reason, skip.issue))
                        .unwrap_or_default(),
                });
            }
        }
    }
    let mut manifest = CorpusManifest {
        schema: CL_MANIFEST_SCHEMA.into(),
        suite_path: suite_path.display().to_string(),
        suite_sha256: suite.suite_sha256.clone(),
        rows_total: 0,
        denominator: 0,
        rows,
    };
    manifest.recompute();
    manifest
        .validate()
        .map_err(|errors| format!("frozen corpus manifest is not trustworthy: {errors:#?}"))?;
    Ok(manifest)
}

/// Locate (and on first use build) the gen1-worker binary. Env override
/// first (read on EVERY call — the fault-injection seam stays injectable);
/// otherwise find `tests/aac-gen1` above this crate's
/// source root and build its worker under the contained, bounded build
/// discipline (debug profile — the daily lane; same shape as the av
/// worker build).
pub fn worker_binary() -> Result<PathBuf, String> {
    if std::env::var("AUTO_TEST_DOMAIN").as_deref() == Ok("legacy") {
        return Err(
            "ACE worker requested by a legacy test group; explicitly select the ACE group".into(),
        );
    }
    if let Ok(env_path) = std::env::var("AC_GEN1_WORKER") {
        let p = PathBuf::from(&env_path);
        if p.is_file() {
            return Ok(p);
        }
        return Err(format!(
            "AC_GEN1_WORKER points at a missing file: {env_path}"
        ));
    }
    static CACHE: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    CACHE.get_or_init(locate_worker).clone()
}

fn locate_worker() -> Result<PathBuf, String> {
    let mut dir: Option<&Path> = Some(Path::new(env!("CARGO_MANIFEST_DIR")));
    let crate_dir = loop {
        let Some(d) = dir else {
            return Err(
                "gen1 worker not located: no tests/aac-gen1 above the crate and no AC_GEN1_WORKER override".to_string(),
            );
        };
        if d.join("tests/aac-gen1/Cargo.toml")
            .is_file()
        {
            break d.join("tests/aac-gen1");
        }
        dir = d.parent();
    };
    let exe = crate_dir.join("../../target/debug/gen1-worker.exe");
    let cargo = std::env::var("AC_GEN1_BUILD_CARGO").unwrap_or_else(|_| env!("CARGO").to_string());
    let mut cmd = Command::new(&cargo);
    cmd.args([
        "build",
        "--offline",
        "-p",
        "ace-aac-gen1-conformance",
        "--bin",
        "gen1-worker",
    ])
    .current_dir(&crate_dir)
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(super::sema::containment::CREATE_SUSPENDED);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("spawn cargo for the gen1 worker: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "gen1 worker build failed: {} {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if !exe.is_file() {
        return Err(format!("gen1 worker build produced no binary at {exe:?}"));
    }
    Ok(exe)
}

/// One declared observation face of the worker protocol (PLAN-1141). A face
/// is requested only when the check's oracle declares it; a response that
/// volunteers an unrequested face is inadmissible (tamper/staleness control).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Channel,
    Result,
    Artifacts,
    Trace,
    Nodes,
}

impl Face {
    fn as_str(self) -> &'static str {
        match self {
            Face::Channel => "channel",
            Face::Result => "result",
            Face::Artifacts => "artifacts",
            Face::Trace => "trace",
            Face::Nodes => "nodes",
        }
    }
}

/// The named production gap a required row hit: the smallest boundary the
/// AAC Gen1 lane still lacks, with the owner that must close it. A gap is a
/// real observation limit recorded per row — never a silent PASS, never an
/// unowned adapter error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapNote {
    pub family: &'static str,
    pub code: String,
    pub owner: &'static str,
    pub detail: String,
}

/// The adapter's judgement plus the row-ledger facts of one run (PLAN-1141):
/// which phase produced the first failure/limit, the diagnostic code, the
/// observed entry channel, and the worker-reported evidence identities.
pub struct Gen1Run {
    pub verdict: Verdict,
    pub phase: Option<&'static str>,
    pub code: Option<String>,
    pub gap: Option<GapNote>,
    pub channel: Option<String>,
    pub evidence: Option<serde_json::Value>,
}

impl std::fmt::Debug for Gen1Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gen1Run")
            .field("status", &self.verdict.status.as_str())
            .field("phase", &self.phase)
            .field("code", &self.code)
            .field("gap", &self.gap)
            .field("channel", &self.channel)
            .finish()
    }
}

/// Run one `ac-aac-gen1/native-run-v1` check; `Err` means infrastructure
/// failure before the backend ran.
pub fn run_check(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    project_dir: &Path,
    artifact_dir: &Path,
    run_dir: &Path,
) -> Result<Verdict, String> {
    run_check_observed(case, check, oracle, project_dir, artifact_dir, run_dir)
        .map(|run| run.verdict)
}

/// Run one check and keep the row-ledger facts (phase/code/gap/channel/
/// evidence). The standard runner consumes `run_check`; the CL receipt
/// consumes this richer form.
pub fn run_check_observed(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    project_dir: &Path,
    artifact_dir: &Path,
    _run_dir: &Path,
) -> Result<Gen1Run, String> {
    if check.options.probe_recipe.as_deref() != Some(GEN1_RECIPE) {
        return Err("probe check with an unregistered recipe (contract violation)".into());
    }
    if case.spec.entry == EntryMode::Module {
        return Err("ac-aac-gen1/native-run-v1 supports program entry only".to_string());
    }
    // PLAN-1141 T-03: the shared corpus carries AutoScript (`.as`) sources;
    // the language-source AV lane already admits them (same Auto dialect,
    // script-mode signal), and the AAC front end really parses them (it
    // reaches binding/HIR). Do not pre-reject the dialect: let the compiler
    // judge the source bytes and record the genuine first failure.
    let script_source =
        case.spec.source.syntax == Syntax::AutoScript && case.entry_path.ends_with(".as");
    if case.spec.source.syntax != Syntax::Auto && !script_source {
        return Err(format!(
            "{} consumes Auto/AutoScript sources; syntax {:?} is not accepted",
            GEN1_RECIPE,
            case.spec.source.syntax.as_str()
        ));
    }
    if oracle.perf.is_some() || oracle.probe.is_some() {
        return Err(format!(
            "{GEN1_RECIPE} has no perf/probe face; declare exit, streams, a diagnostic, or a staged observation"
        ));
    }
    let prep_dir = std::env::var("AAC1053_GEN1_DIR")
        .map_err(|_| "set AAC1053_GEN1_DIR to the prepared Gen1 tool directory".to_string())?;
    if !Path::new(&prep_dir).is_absolute() {
        return Err("AAC1053_GEN1_DIR must be absolute".to_string());
    }
    // PLAN-1141 T-03: an AV invocation/observation OPTION the Gen1 lane has no
    // equivalent for can never be silently ignored — the row's best result is
    // a named gap (the compiler's earlier refusal, when there is one, is the
    // more actionable gap and wins below).
    let option_gap = option_gap(check);
    materialize::materialize_project(case, project_dir)?;
    let entry = project_dir.join(&case.entry_path);
    // Tool identity (V-03): the spawned worker is the digest-pinned
    // preparation copy, never an arbitrary path — a substituted or
    // tampered worker is a named admission error, not a run.
    let worker = pinned_worker(Path::new(&prep_dir))?;
    let faces = requested_faces(oracle);
    let nonce = format!("{}:{}", case.spec.id, check.id);
    // PLAN-1504 (M7 C1): Gen1 (rustc -O3) keeps the frozen 8000ms / 10s worker
    // budget unchanged. Self-hosted Cranelift static ELF64 children (`gen2` /
    // `gen3`) run ~4x slower on the 150 KB pure-Auto `std.json` graft cases
    // (~12.7s-14.0s vs ~3s on Gen1), so only explicit `gen2`/`gen3` runs use
    // a 25000ms / 30s worker window without altering any oracle or assertion.
    let is_self_hosted_child_gen = matches!(
        std::env::var("AAC1054_CL_GENERATION").as_deref(),
        Ok("gen2" | "gen3")
    );
    let worker_budget_ms: u64 = if is_self_hosted_child_gen {
        25_000
    } else {
        8_000
    };
    let worker_exec_deadline =
        std::time::Duration::from_secs(if is_self_hosted_child_gen { 30 } else { 10 });
    let mut request = serde_json::json!({
        "schema": "gen1worker/1",
        "nonce": nonce,
        "prep_dir": prep_dir,
        "source_path": entry,
        "entry": "d_main",
        "budget_ms": worker_budget_ms,
        "observe": faces.iter().map(|face| face.as_str()).collect::<Vec<_>>(),
    });
    // PLAN-1142 T-07: the check's declared capabilities are an INPUT of the
    // compile — the AV oracle compiles under the same list, so the compile
    // driver sees them too (the compile-time capability gates the `#`
    // constructs; without the list a capability verdict cannot be made).
    if let Some(av) = check.options.probe_av.as_ref() {
        request["caps"] = serde_json::json!(av.caps);
        if let Some(foreign) = &av.foreign {
            if let Ok(root) = std::env::var("ACE_AV_PROVIDER_ROOT") {
                let root_path = Path::new(&root);
                let nested = root_path.join(&foreign.provider);
                let artifact_root = if !root_path
                    .join(format!("{}.descriptor.json", foreign.provider))
                    .is_file()
                    && nested
                        .join(format!("{}.descriptor.json", foreign.provider))
                        .is_file()
                {
                    nested.to_string_lossy().into_owned()
                } else {
                    root
                };
                request["foreign"] = serde_json::json!({
                    "kind": foreign.kind,
                    "provider": foreign.provider,
                    "artifact_root": artifact_root,
                });
            }
        }
    }
    if case.files.len() > 1 {
        request["project"] = serde_json::json!({
            "root": project_dir,
            "files": case.files.iter().map(|file| &file.virtual_path).collect::<Vec<_>>(),
        });
    }
    let mut spec = ExecutionSpec::new([worker.as_os_str()]);
    spec.tree_scope = TreeScope::ProcessTree;
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(format!("{request}\n").into_bytes());
    let output = run_bounded(
        &spec,
        &BoundedPolicy {
            exec_deadline: worker_exec_deadline,
            cleanup_deadline: std::time::Duration::from_secs(1),
            stdout_cap: Some(65536),
            stderr_cap: Some(4096),
        },
    )
    .map_err(|e| format!("run gen1 worker: {e}"))?;
    let stdout = output.stdout.ok_or("gen1 worker stdout was not captured")?;
    std::fs::create_dir_all(artifact_dir).ok();
    std::fs::write(artifact_dir.join("gen1-response.json"), &stdout).ok();
    if output.kind != ExitKind::Success {
        return Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 worker exited {:?}: {}{}",
                output.kind,
                String::from_utf8_lossy(&stdout),
                String::from_utf8_lossy(output.stderr.as_deref().unwrap_or_default())
            )),
            phase: Some("worker"),
            code: Some("gen1.worker-exit".into()),
            gap: None,
            channel: None,
            evidence: None,
        });
    }
    let Ok(resp) = serde_json::from_slice::<serde_json::Value>(stdout.as_slice().trim_ascii())
    else {
        return Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 worker returned a malformed response: {}",
                String::from_utf8_lossy(&stdout)
            )),
            phase: Some("worker"),
            code: Some("gen1.malformed".into()),
            gap: None,
            channel: None,
            evidence: None,
        });
    };
    if resp["schema"].as_str() != Some("gen1worker/1")
        || resp["nonce"].as_str() != Some(nonce.as_str())
    {
        return Ok(Gen1Run {
            verdict: Verdict::error("gen1 worker response does not match the request"),
            phase: Some("worker"),
            code: Some("gen1.response-identity".into()),
            gap: None,
            channel: None,
            evidence: None,
        });
    }
    let outcome = &resp["outcome"];
    match outcome.get("kind").and_then(|k| k.as_str()) {
        Some("exit") => judge_ran(outcome, oracle, &faces, option_gap.as_ref()),
        Some("refused") => {
            let Some(head) = outcome["report_head"].as_str() else {
                return Ok(Gen1Run {
                    verdict: Verdict::error("gen1 refusal is missing its diagnostic"),
                    phase: Some("worker"),
                    code: Some("gen1.refusal-head".into()),
                    gap: None,
                    channel: None,
                    evidence: None,
                });
            };
            judge_refusal_row_for_case(
                Some(case.spec.id.as_str()),
                head,
                &oracle.completion,
                option_gap.as_ref(),
            )
        }
        Some("failure") => {
            let code = outcome
                .get("code")
                .and_then(|c| c.as_str())
                .unwrap_or("gen1.unknown")
                .to_string();
            let detail = outcome
                .get("detail")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            // A resource-limit refusal is a named production boundary (the
            // compiler could not finish inside the frozen budget), not an
            // infrastructure error; every other `gen1.*` failure is an
            // unowned chain failure and must stay visible as such.
            let resource = code == "gen1.resource" || detail.contains("trap:Budget");
            // PLAN-1142 T-05: the native lane's startup wrapper takes a
            // zero-argument i32-family entry and admits no owned text at the
            // entry boundary, so a program whose value is text stops there.
            // That is a named production boundary of the lane, not an
            // infrastructure fault: the row stays a gap, never a PASS.
            let entry_result =
                detail.contains("mir.entry-sig") || detail.contains("bridge.native-entry");
            // PLAN-1142 T-05: the machine backend's own verifier rejects some
            // admitted MIR (a printed float conversion, for now) without a
            // diagnostic this lane can read. Named as a boundary of the native
            // backend: a gap, never a PASS.
            let native_backend = code == "gen1.bridge" && detail.contains("mn.backend.lowering");
            // PLAN-1142 T-06: a capturing closure reaches the native lane,
            // whose closure environment unit (PLAN-972) is not built yet —
            // the named production boundary of that lane, never a PASS and
            // never an unowned adapter error.
            let closure_env = code == "gen1.bridge"
                && (detail.contains("closure-env unit") || detail.contains("EnvGet"));
            let foreign_python = code == "gen1.scope.foreign-python";
            // Gen1's scalar `NativeRuntime::None` link does not pull a
            // support library, while native lowering emits CRT `fmod`/
            // `fmodf` imports for float remainder. The text runtime defines
            // those symbols, but is only selected for text-capability
            // programs. Record the link boundary as an owned gap, never as a
            // PASS and never as an unowned adapter error.
            let float_runtime_link = unlinkable_float_runtime_gap(&code, &detail);
            let (phase, gap) = if resource {
                (
                    Some("compile"),
                    Some(GapNote {
                        family: "resource",
                        code: "gen1.resource".into(),
                        owner: "PLAN-1142",
                        detail: format!("{code}: {detail}"),
                    }),
                )
            } else if entry_result {
                (
                    Some("bridge"),
                    Some(GapNote {
                        family: "entry",
                        code: "gen1.entry-result".into(),
                        owner: "PLAN-1142",
                        detail: format!("{code}: {detail}"),
                    }),
                )
            } else if native_backend {
                (
                    Some("bridge"),
                    Some(GapNote {
                        family: "native",
                        code: "gen1.native-backend".into(),
                        owner: "PLAN-1142",
                        detail: format!("{code}: {detail}"),
                    }),
                )
            } else if closure_env {
                (
                    Some("bridge"),
                    Some(GapNote {
                        family: "native",
                        code: "gen1.native-closure-env".into(),
                        owner: "PLAN-972",
                        detail: format!("{code}: {detail}"),
                    }),
                )
            } else if foreign_python {
                (
                    Some("foreign"),
                    Some(GapNote {
                        family: "ffi",
                        code: "AC-SCOPE-PYTHON".into(),
                        owner: "PLAN-1164",
                        detail: format!("{code}: {detail}"),
                    }),
                )
            } else if let Some(gap) = float_runtime_link {
                (Some("link"), Some(gap))
            } else {
                (Some(failure_phase(&code)), None)
            };
            let verdict = if gap.is_some() {
                Verdict::error(format!(
                    "gen1 named gap {} ({code}): {detail}",
                    gap.as_ref().map(|gap| gap.family).unwrap_or("resource")
                ))
            } else {
                Verdict::error(format!("gen1 chain failure {code}: {detail}"))
            };
            Ok(Gen1Run {
                verdict,
                phase,
                code: Some(code),
                gap,
                channel: None,
                evidence: None,
            })
        }
        other => Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 worker returned an unknown outcome: {other:?}"
            )),
            phase: Some("worker"),
            code: Some("gen1.outcome".into()),
            gap: None,
            channel: None,
            evidence: None,
        }),
    }
}

/// PLAN-1141 T-03: an AV invocation/observation option with no Gen1
/// equivalent. Each face names the smallest production boundary the owning
/// plan must close; the row can never be a PASS while it is declared.
fn option_gap(check: &CheckSpec) -> Option<GapNote> {
    option_gap_from(
        check.product_from.as_deref(),
        check.options.probe_av.as_ref(),
    )
}

fn option_gap_from(
    product_from: Option<&str>,
    av: Option<&auto_test_case::contract::ProbeAvSpec>,
) -> Option<GapNote> {
    if let Some(source) = product_from {
        return Some(GapNote {
            family: "options",
            code: "gen1.option.product-from".into(),
            owner: "PLAN-1142",
            detail: format!(
                "the check consumes the product of check {source:?}; the Gen1 lane has no cross-check product wiring"
            ),
        });
    }
    let av = av?;
    if av.entry != "d_main" {
        return Some(GapNote {
            family: "entry",
            code: format!("gen1.entry.{}", av.entry),
            owner: "PLAN-1142",
            detail: format!(
                "the AV check declares entry {:?}; the Gen1 program lane invokes d_main only",
                av.entry
            ),
        });
    }
    if let Some(profile) = av.profile.as_deref() {
        if profile == "entry-unit" {
            return Some(GapNote {
                family: "entry",
                code: "gen1.entry-unit-profile".into(),
                owner: "PLAN-1142",
                detail: "the AV entry-unit profile (av.entry-unit/1, PLAN-862) is not carried by the AAC Gen1 auto profile"
                    .into(),
            });
        }
    }
    if let Some(session) = &av.session {
        return Some(GapNote {
            family: "options",
            code: "gen1.option.session".into(),
            owner: "PLAN-1142",
            detail: format!("the AV cross-call session {session:?} has no Gen1 equivalent"),
        });
    }
    if let Some(foreign) = &av.foreign {
        if foreign.kind == "python" || foreign.provider == "py" {
            return Some(GapNote {
                family: "ffi",
                code: "AC-SCOPE-PYTHON".into(),
                owner: "PLAN-1164",
                detail: "ruling (PLAN-1164): Python foreign provider (use.py) is outside direct native AC PE scope; owned by AV and A2PY lanes (docs/specs/auto-ac/project.md)".into(),
            });
        }
        if matches!(
            (foreign.kind.as_str(), foreign.provider.as_str()),
            ("rust", "f0_text") | ("c", "parity1093_c")
        ) && std::env::var_os("ACE_AV_PROVIDER_ROOT").is_some()
        {
            return None;
        }
        return Some(GapNote {
            family: "ffi",
            code: "gen1.option.foreign".into(),
            owner: "PLAN-1142",
            detail: format!(
                "the AV check binds the prepared {} provider {:?}; the Gen1 bridge admits no external provider (the smallest boundary is the AAC FFI provider lane, PLAN-1142 T-09)",
                foreign.kind, foreign.provider
            ),
        });
    }
    if av.error_kind.is_some() || av.error_span.is_some() {
        return Some(GapNote {
            family: "ffi",
            code: "gen1.option.error-classification".into(),
            owner: "PLAN-1142",
            detail:
                "the AV check declares a language-error kind/source-span observation (PLAN-1094); the Gen1 program lane reports no such classification face"
                    .into(),
        });
    }
    None
}

/// The observation faces the oracle actually declares. The worker is asked
/// for exactly these; everything else stays out of the request.
fn requested_faces(oracle: &ResolvedOracle) -> Vec<Face> {
    let mut faces = Vec::new();
    // The entry channel is a real observation of every run: it comes from the
    // decoded ABC entry signature and the PE exit code, so it is always
    // requested (a run row always records `value`/`unit`/... in its receipt).
    faces.push(Face::Channel);
    if oracle.result.is_some() {
        faces.push(Face::Result);
    }
    if !oracle.artifacts.is_empty() {
        faces.push(Face::Artifacts);
    }
    if oracle.trace.is_some() {
        faces.push(Face::Trace);
    }
    if oracle.nodes.is_some() {
        faces.push(Face::Nodes);
    }
    faces
}

fn failure_phase(code: &str) -> &'static str {
    match code {
        "gen1.request" => "request",
        "gen1.preparation" => "prepare",
        "gen1.compile" => "compile",
        "gen1.abc" => "lower",
        "gen1.bridge" => "bridge",
        "gen1.link" => "link",
        "gen1.run" => "run",
        "gen1.scalar-trap" => "observe",
        "gen1.identity" => "identity",
        "gen1.io" => "io",
        _ => "worker",
    }
}

fn unlinkable_float_runtime_gap(code: &str, detail: &str) -> Option<GapNote> {
    if code != "gen1.link" {
        return None;
    }
    // The bridge may carry stderr inside Rust's Debug rendering of Infra.
    // Accept only complete lld diagnostics, never a note mentioning a symbol.
    let stderr = detail
        .strip_prefix("gen1.link: Infra(\"")
        .and_then(|s| s.strip_suffix("\")"))
        .unwrap_or(detail);
    let stderr = stderr.strip_prefix("rust-lld exit Some(1): ").unwrap_or(stderr);
    let normalized = stderr.replace("\\r\\n", "\n").replace("\\n", "\n");
    let mut known = false;
    for line in normalized.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(">>> ") {
            continue;
        }
        let diagnostic = ["rust-lld: error: ", "lld-link: error: ", "ld.lld: error: ", "error: "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
            .unwrap_or(line);
        match diagnostic.strip_prefix("undefined symbol: ") {
            Some("fmod" | "fmodf") => known = true,
            _ => return None,
        }
    }
    if known {
        return Some(GapNote {
            family: "runtime",
            code: "gen1.link.fmod".into(),
            owner: "PLAN-1142",
            detail: format!("{code}: {detail}"),
        });
    }
    None
}

/// One parsed `channel` observation (PLAN-1141): the entry signature's result
/// family plus the real PE exit payload. `observable: false` is a declared
/// production limit (e.g. a text result), never a fabricated value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ChannelObs {
    kind: String,
    observable: bool,
    payload: Option<i64>,
    detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResultObs {
    observable: bool,
    text: Option<String>,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArtifactObs {
    path: String,
    bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArtifactsObs {
    observable: bool,
    entries: Vec<ArtifactObs>,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TraceObs {
    observable: bool,
    events: Vec<String>,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NodeObs {
    name: String,
    texts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NodesObs {
    observable: bool,
    entries: Vec<NodeObs>,
    reason: String,
}

/// The parsed observation faces of one worker response. Parsing enforces the
/// request/response contract: every REQUESTED face must be present, and a
/// face the parent did not request is inadmissible (a stale or substituted
/// worker cannot volunteer observations the oracle never declared).
#[derive(Debug, Clone, Default)]
struct Observations {
    channel: Option<ChannelObs>,
    result: Option<ResultObs>,
    artifacts: Option<ArtifactsObs>,
    trace: Option<TraceObs>,
    nodes: Option<NodesObs>,
}

impl Observations {
    fn parse(outcome: &serde_json::Value, faces: &[Face]) -> Result<Self, String> {
        let wants = |face: Face| faces.contains(&face);
        let present = |name: &str| outcome.get(name).is_some_and(|v| !v.is_null());
        let mut observations = Observations::default();
        for face in [
            Face::Channel,
            Face::Result,
            Face::Artifacts,
            Face::Trace,
            Face::Nodes,
        ] {
            if wants(face) && !present(face.as_str()) {
                return Err(format!(
                    "gen1 worker omitted the requested {} observation",
                    face.as_str()
                ));
            }
            if !wants(face) && present(face.as_str()) {
                return Err(format!(
                    "gen1 worker volunteered an undeclared {} observation",
                    face.as_str()
                ));
            }
        }
        if wants(Face::Channel) {
            observations.channel = Some(parse_channel(&outcome["channel"])?);
        }
        if wants(Face::Result) {
            observations.result = Some(parse_result(&outcome["result"])?);
        }
        if wants(Face::Artifacts) {
            observations.artifacts = Some(parse_artifacts(&outcome["artifacts"])?);
        }
        if wants(Face::Trace) {
            observations.trace = Some(parse_trace(&outcome["trace"])?);
        }
        if wants(Face::Nodes) {
            observations.nodes = Some(parse_nodes(&outcome["nodes"])?);
        }
        Ok(observations)
    }
}

fn as_bool(value: &serde_json::Value, path: &str) -> Result<bool, String> {
    value
        .get("observable")
        .and_then(|observable| observable.as_bool())
        .ok_or_else(|| format!("gen1 {path} observation is missing a boolean `observable`"))
}

fn reason_of(value: &serde_json::Value) -> String {
    value
        .get("reason")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string()
}

fn parse_channel(value: &serde_json::Value) -> Result<ChannelObs, String> {
    let kind = value
        .get("kind")
        .and_then(|k| k.as_str())
        .filter(|kind| matches!(*kind, "unit" | "value" | "text" | "object" | "other"))
        .ok_or_else(|| "gen1 channel observation has an unknown kind".to_string())?;
    Ok(ChannelObs {
        kind: kind.to_string(),
        observable: as_bool(value, "channel")?,
        payload: match value.get("payload") {
            None | Some(serde_json::Value::Null) => None,
            Some(payload) => Some(
                payload
                    .as_i64()
                    .ok_or_else(|| "gen1 channel payload is not an integer".to_string())?,
            ),
        },
        detail: value
            .get("detail")
            .and_then(|d| d.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

fn parse_result(value: &serde_json::Value) -> Result<ResultObs, String> {
    Ok(ResultObs {
        observable: as_bool(value, "result")?,
        text: value
            .get("text")
            .and_then(|t| t.as_str())
            .map(ToString::to_string),
        reason: reason_of(value),
    })
}

fn parse_artifacts(value: &serde_json::Value) -> Result<ArtifactsObs, String> {
    let observable = as_bool(value, "artifacts")?;
    let entries = value
        .get("entries")
        .and_then(|e| e.as_array())
        .ok_or_else(|| "gen1 artifacts observation has no entries array".to_string())?;
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let path = entry
            .get("path")
            .and_then(|p| p.as_str())
            .filter(|path| !path.is_empty())
            .ok_or_else(|| "gen1 artifact entry has no path".to_string())?;
        let bytes = serde_json::from_value::<Vec<u8>>(
            entry
                .get("bytes")
                .cloned()
                .ok_or_else(|| format!("gen1 artifact {path} has no bytes"))?,
        )
        .map_err(|_| format!("gen1 artifact {path} has invalid bytes"))?;
        parsed.push(ArtifactObs {
            path: path.to_string(),
            bytes,
        });
    }
    Ok(ArtifactsObs {
        observable,
        entries: parsed,
        reason: reason_of(value),
    })
}

fn parse_trace(value: &serde_json::Value) -> Result<TraceObs, String> {
    let observable = as_bool(value, "trace")?;
    let events = value
        .get("events")
        .and_then(|e| e.as_array())
        .ok_or_else(|| "gen1 trace observation has no events array".to_string())?;
    let mut parsed = Vec::with_capacity(events.len());
    for event in events {
        parsed.push(
            event
                .as_str()
                .ok_or_else(|| "gen1 trace event is not a string".to_string())?
                .to_string(),
        );
    }
    Ok(TraceObs {
        observable,
        events: parsed,
        reason: reason_of(value),
    })
}

fn parse_nodes(value: &serde_json::Value) -> Result<NodesObs, String> {
    let observable = as_bool(value, "nodes")?;
    let entries = value
        .get("entries")
        .and_then(|e| e.as_array())
        .ok_or_else(|| "gen1 nodes observation has no entries array".to_string())?;
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = entry
            .get("name")
            .and_then(|n| n.as_str())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| "gen1 node entry has no name".to_string())?;
        let texts: Vec<String> = serde_json::from_value(
            entry
                .get("texts")
                .cloned()
                .ok_or_else(|| format!("gen1 node {name} has no texts"))?,
        )
        .map_err(|_| format!("gen1 node {name} has invalid texts"))?;
        parsed.push(NodeObs {
            name: name.to_string(),
            texts,
        });
    }
    Ok(NodesObs {
        observable,
        entries: parsed,
        reason: reason_of(value),
    })
}

fn stream_mismatch(
    outcome: &serde_json::Value,
    name: &str,
    expected: Option<&StreamExpect>,
) -> Result<Option<Mismatch>, String> {
    let Some(raw) = outcome.get(name) else {
        return if expected.is_none() {
            Ok(None)
        } else {
            Err(format!("gen1 worker omitted the PE {name} observation"))
        };
    };
    let values = raw
        .as_array()
        .ok_or_else(|| format!("invalid PE {name} bytes"))?;
    if values.len() > PE_STREAM_CAP {
        return Err(format!("PE {name} exceeds the {PE_STREAM_CAP}-byte cap"));
    }
    let observed: Vec<u8> =
        serde_json::from_value(raw.clone()).map_err(|_| format!("invalid PE {name} bytes"))?;
    Ok(
        expected
            .and_then(|want| compare_bytes(want.text.as_bytes(), &observed, want.compare, name)),
    )
}

fn numeric_trap(outcome: &serde_json::Value, exit: i32) -> Option<(&'static str, &'static str)> {
    if exit != 70 {
        return None;
    }
    let runtime = outcome["evidence"]["runtime"].as_str()?;
    if runtime == "none" || runtime == "text" {
        // The digest-pinned worker admitted the native observation frame
        // from a separate probe of the same compiled ABC.
        if !outcome["stdout"].as_array()?.is_empty() || !outcome["stderr"].as_array()?.is_empty() {
            return None;
        }
        let reason = outcome["evidence"]["scalar_trap"]["native_reason"].as_str()?;
        return match reason {
            "mn.trap.div-zero" => Some(("av.trap.div-by-zero", "mn.trap.div-zero")),
            "mn.trap.div-overflow" => Some(("av.trap.div-overflow", "mn.trap.div-overflow")),
            "mn.trap.rem-overflow" => Some(("av.trap.rem-overflow", "mn.trap.rem-overflow")),
            "mn.trap.float-to-int" => Some(("av.trap.float-to-int", "mn.trap.float-to-int")),
            "mn.trap.float-overflow" => Some(("av.trap.float-overflow", "mn.trap.float-overflow")),
            "mn.trap.add-overflow" => Some(("av.trap.int-overflow", "mn.trap.add-overflow")),
            "mn.trap.sub-overflow" => Some(("av.trap.int-overflow", "mn.trap.sub-overflow")),
            "mn.trap.mul-overflow" => Some(("av.trap.int-overflow", "mn.trap.mul-overflow")),
            "mn.trap.neg-overflow" => Some(("av.trap.int-overflow", "mn.trap.neg-overflow")),
            _ => None,
        };
    }
    // The admitted collections route has no source-controlled host output.
    // Its runtime emits this fixed stderr record when it terminates a trap.
    if runtime != "collections" {
        return None;
    }
    let stderr = outcome["stderr"].as_array()?;
    [
        // PLAN-1141: the collections runtime's list-index reason (21) is the
        // AV `av.trap.list-index` trap (PLAN-822/1082). Other numeric reasons
        // are resource/admit/cancel infrastructure and stay unclassified — a
        // trap we cannot name must never be silently accepted.
        ("av.trap.list-index", "MN-COLL-TRAP code=21"),
        ("av.trap.int-overflow", "MN-COLL-TRAP code=30"),
        ("av.trap.div-by-zero", "MN-COLL-TRAP code=31"),
    ]
    .into_iter()
    .find(|(_, message)| {
        stderr.len() == message.len() + 1
            && stderr.iter().map(serde_json::Value::as_u64).eq(message
                .bytes()
                .chain([b'\n'])
                .map(|byte| Some(u64::from(byte))))
    })
}

fn diagnostic_mismatches(
    actual_stage: Stage,
    actual_code: &str,
    actual_message: &str,
    completion: &Completion,
) -> Vec<Mismatch> {
    let Completion::Error {
        stage,
        code,
        message,
    } = completion
    else {
        return vec![Mismatch {
            observation: "completion".into(),
            kind: "stage",
            expected: "successful PE execution".into(),
            actual: actual_code.into(),
            first_diff: None,
        }];
    };
    let mut mismatches = Vec::new();
    if *stage != actual_stage {
        mismatches.push(Mismatch {
            observation: "completion.stage".into(),
            kind: "stage",
            expected: stage.as_str().into(),
            actual: actual_stage.as_str().into(),
            first_diff: None,
        });
    }
    if let Some(want) = code {
        if want != actual_code {
            mismatches.push(Mismatch {
                observation: "completion.code".into(),
                kind: "code",
                expected: want.clone(),
                actual: actual_code.into(),
                first_diff: None,
            });
        }
    }
    if let Some(want) = message {
        mismatches.extend(match_message(want, actual_message).err());
    }
    mismatches
}

fn verdict_for(mismatches: Vec<Mismatch>) -> Verdict {
    if mismatches.is_empty() {
        Verdict::pass()
    } else {
        Verdict::fail(mismatches)
    }
}

/// Judge a successful chain run: the exit/stream/diagnostic faces plus every
/// declared staged observation. A declared but unproduced observation is a
/// `GapNote`; a produced observation that contradicts the oracle is a real
/// `Mismatch` (a contradiction always wins over a gap).
fn judge_ran(
    outcome: &serde_json::Value,
    oracle: &ResolvedOracle,
    faces: &[Face],
    option_gap: Option<&GapNote>,
) -> Result<Gen1Run, String> {
    let Some(observed) = outcome["code"].as_i64().and_then(|v| i32::try_from(v).ok()) else {
        return Ok(Gen1Run {
            verdict: Verdict::error("gen1 worker reported an invalid Windows exit code"),
            phase: Some("run"),
            code: Some("gen1.exit-code".into()),
            gap: None,
            channel: None,
            evidence: None,
        });
    };
    let observations = Observations::parse(outcome, faces)?;
    let mut mismatches = Vec::new();
    let mut gap: Option<GapNote> = None;
    let lang_diag = outcome["evidence"]
        .get("lang_diagnostic")
        .and_then(|d| Some((d.get("code")?.as_str()?, d.get("message")?.as_str()?)));
    let trap = if lang_diag.is_none() {
        numeric_trap(outcome, observed)
    } else {
        None
    };
    if let Some((code, message)) = lang_diag.or(trap) {
        mismatches.extend(diagnostic_mismatches(
            Stage::Run,
            code,
            message,
            &oracle.completion,
        ));
    } else if let Completion::Error { stage, .. } = &oracle.completion {
        mismatches.push(Mismatch {
            observation: "completion".into(),
            kind: "stage",
            expected: format!("{} error", stage.as_str()),
            actual: format!("PE exited {observed}"),
            first_diff: None,
        });
    }
    let has_oracle = oracle.exit.is_some()
        || oracle.stdout.is_some()
        || oracle.stderr.is_some()
        || oracle.av_channel.is_some()
        || oracle.result.is_some()
        || !oracle.artifacts.is_empty()
        || oracle.trace.is_some()
        || oracle.nodes.is_some()
        || matches!(oracle.completion, Completion::Error { .. });
    if !has_oracle {
        return Err("gen1 check has no oracle face".to_string());
    }
    if let Some(want) = oracle.exit {
        if observed != want {
            mismatches.push(Mismatch {
                observation: "exit".into(),
                kind: "text",
                expected: want.to_string(),
                actual: observed.to_string(),
                first_diff: None,
            });
        }
    }
    for (name, want) in [("stdout", &oracle.stdout), ("stderr", &oracle.stderr)] {
        // When the entire PE stderr is the authenticated trap record, the
        // guest stderr observation is empty. Keep the record in the raw
        // worker artifact, and compare it via the completion oracle above.
        if name == "stderr" && trap.is_some() {
            if let Some(want) = want {
                mismatches.extend(compare_bytes(want.text.as_bytes(), &[], want.compare, name));
            }
            continue;
        }
        match stream_mismatch(outcome, name, want.as_ref()) {
            Ok(mismatch) => mismatches.extend(mismatch),
            Err(error) => return Err(error),
        }
    }
    if let Some(channel) = &observations.channel {
        if let Some(note) = judge_channel(channel, oracle, observed, &mut mismatches) {
            gap = Some(note);
        }
    }
    if observations.result.is_some() {
        if let Some(note) = judge_result(
            observations.result.as_ref().unwrap(),
            oracle,
            &mut mismatches,
        ) {
            gap = Some(note);
        }
    }
    if let Some(artifacts) = &observations.artifacts {
        if let Some(note) = judge_artifacts(artifacts, oracle, &mut mismatches) {
            gap = Some(note);
        }
    }
    if let Some(trace) = &observations.trace {
        if let Some(note) = judge_trace(trace, oracle, &mut mismatches) {
            gap = Some(note);
        }
    }
    if let Some(nodes) = &observations.nodes {
        if let Some(note) = judge_nodes(nodes, oracle, &mut mismatches) {
            gap = Some(note);
        }
    }
    if gap.is_none() && mismatches.is_empty() {
        // A declared AV-only option face stays unproduced even on a clean
        // chain run: the row cannot be reported as PASS.
        gap = option_gap.cloned();
    }
    let verdict = if !mismatches.is_empty() {
        Verdict::fail(mismatches)
    } else if let Some(note) = &gap {
        Verdict::error(format!(
            "gen1 named gap {} ({}): {}",
            note.family, note.code, note.detail
        ))
    } else {
        Verdict::pass()
    };
    Ok(Gen1Run {
        verdict,
        phase: Some("run"),
        code: None,
        gap,
        channel: observations.channel.map(|channel| channel.kind),
        evidence: Some(outcome["evidence"].clone()),
    })
}

/// PLAN-862 + PLAN-1141: the result-channel oracle. The entry channel is a
/// real signature observation; a unit success has no i32 payload, and the
/// native program lane's consumer mapping carries unit as exit 0. A text or
/// object channel has no native program-lane form (declared gap).
fn judge_channel(
    observed: &ChannelObs,
    oracle: &ResolvedOracle,
    exit: i32,
    mismatches: &mut Vec<Mismatch>,
) -> Option<GapNote> {
    let want = oracle.av_channel.as_deref()?;
    if observed.kind != want {
        mismatches.push(Mismatch {
            observation: "av_channel".into(),
            kind: "channel".into(),
            expected: want.to_string(),
            actual: observed.kind.clone(),
            first_diff: None,
        });
        return None;
    }
    if !observed.observable {
        return Some(GapNote {
            family: "channel",
            code: format!("gen1.channel.{}", observed.kind),
            owner: "PLAN-1142",
            detail: observed.detail.clone(),
        });
    }
    match want {
        "unit" => {
            if observed.payload.is_some() {
                mismatches.push(Mismatch {
                    observation: "av_channel".into(),
                    kind: "payload".into(),
                    expected: "no i32 payload on the unit channel".into(),
                    actual: format!("{:?}", observed.payload),
                    first_diff: None,
                });
            }
            // The native program lane's consumer mapping: a unit program's PE
            // exit is 0 (the value cannot be mistaken for an int result
            // because the channel name is judged above).
            if exit != 0 {
                mismatches.push(Mismatch {
                    observation: "exit".into(),
                    kind: "unit-mapping".into(),
                    expected: "0 (unit channel consumer mapping)".into(),
                    actual: exit.to_string(),
                    first_diff: None,
                });
            }
        }
        "value" => {
            if observed.payload.is_none() {
                mismatches.push(Mismatch {
                    observation: "av_channel".into(),
                    kind: "payload".into(),
                    expected: "an i32 payload on the value channel".into(),
                    actual: "none".into(),
                    first_diff: None,
                });
            } else if observed.payload != Some(i64::from(exit)) {
                mismatches.push(Mismatch {
                    observation: "av_channel".into(),
                    kind: "payload".into(),
                    expected: format!("the real PE exit {exit}"),
                    actual: format!("{:?}", observed.payload),
                    first_diff: None,
                });
            }
        }
        _ => {}
    }
    None
}

fn judge_result(
    observed: &ResultObs,
    oracle: &ResolvedOracle,
    mismatches: &mut Vec<Mismatch>,
) -> Option<GapNote> {
    let want = oracle.result.as_ref()?;
    if !observed.observable {
        return Some(GapNote {
            family: "result",
            code: "gen1.result".into(),
            owner: "PLAN-1142",
            detail: observed.reason.clone(),
        });
    }
    let actual = observed.text.as_deref();
    if actual != Some(want.text.as_str()) {
        mismatches.push(Mismatch {
            observation: "result".into(),
            kind: "text".into(),
            expected: want.text.clone(),
            actual: actual.unwrap_or("<missing>").to_string(),
            first_diff: None,
        });
    }
    None
}

fn judge_artifacts(
    observed: &ArtifactsObs,
    oracle: &ResolvedOracle,
    mismatches: &mut Vec<Mismatch>,
) -> Option<GapNote> {
    if oracle.artifacts.is_empty() {
        return None;
    }
    if !observed.observable {
        return Some(GapNote {
            family: "artifacts",
            code: "gen1.artifacts".into(),
            owner: "PLAN-1142",
            detail: observed.reason.clone(),
        });
    }
    for want in &oracle.artifacts {
        match observed
            .entries
            .iter()
            .find(|entry| entry.path == want.path)
        {
            None => mismatches.push(Mismatch {
                observation: format!("artifact {}", want.path),
                kind: "missing".into(),
                expected: format!("{} bytes", want.bytes.len()),
                actual: "<not produced>".into(),
                first_diff: None,
            }),
            Some(entry) => {
                if let Some(mismatch) =
                    compare_bytes(&want.bytes, &entry.bytes, want.compare, &want.path)
                {
                    mismatches.push(mismatch);
                }
            }
        }
    }
    None
}

fn judge_trace(
    observed: &TraceObs,
    oracle: &ResolvedOracle,
    mismatches: &mut Vec<Mismatch>,
) -> Option<GapNote> {
    let want = oracle.trace.as_ref()?;
    if !observed.observable {
        return Some(GapNote {
            family: "trace",
            code: "gen1.trace".into(),
            owner: "PLAN-1142",
            detail: observed.reason.clone(),
        });
    }
    let actual = observed.events.concat();
    if let Some(mismatch) = compare_bytes(
        want.text.as_bytes(),
        actual.as_bytes(),
        want.compare,
        "trace",
    ) {
        mismatches.push(mismatch);
    }
    None
}

fn judge_nodes(
    observed: &NodesObs,
    oracle: &ResolvedOracle,
    mismatches: &mut Vec<Mismatch>,
) -> Option<GapNote> {
    let want_nodes = oracle.nodes.as_ref()?;
    if !observed.observable {
        return Some(GapNote {
            family: "nodes",
            code: "gen1.nodes".into(),
            owner: "PLAN-1142",
            detail: observed.reason.clone(),
        });
    }
    for (want_name, want_texts) in want_nodes {
        let actual = observed
            .entries
            .iter()
            .find(|entry| &entry.name == want_name)
            .map(|entry| entry.texts.clone());
        match actual {
            Some(actual) if &actual == want_texts => {}
            other => mismatches.push(Mismatch {
                observation: "nodes".into(),
                kind: "texts".into(),
                expected: format!("{want_name}: {want_texts:?}"),
                actual: format!(
                    "{want_name}: {:?}",
                    other.unwrap_or_else(|| vec!["<missing>".to_string()])
                ),
                first_diff: None,
            }),
        }
    }
    None
}

/// PLAN-1509 (M8 A3) machine-verifiable compile-time diagnostic taxonomy
/// boundary ruling: each entry pins a corpus case that expects a compile-time
/// refusal where AAC genuinely refuses (0 false-accepts) with a stable AACE
/// diagnostic stage/code that differs from the legacy AV taxonomy. An entry
/// NEVER reclassifies a row as `PASS`: it records an owned `named_gap`
/// (`M8-DIAG-TAXONOMY`, owner `PLAN-1509`) ONLY when the compiler genuinely
/// refuses with the exact pinned `(actual_stage, actual_code)` against the
/// exact pinned `(expected_stage, expected_code)`. Any false-accept (`exit`)
/// or diagnostic drift still fails immediately (`Status::Fail`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiagTaxonomyRuling {
    case_id: &'static str,
    expected_stage: Stage,
    expected_code: &'static str,
    actual_stage: Stage,
    actual_code: &'static str,
    rationale: &'static str,
}

const M8_DIAG_TAXONOMY_RULINGS: &[DiagTaxonomyRuling] = &[
    DiagTaxonomyRuling {
        case_id: "av.parity.1358.radix-fraction-rejected",
        expected_stage: Stage::Parse,
        expected_code: "source.literal-range",
        actual_stage: Stage::Typecheck,
        actual_code: "type.literal-syntax",
        rationale: "AACE rejects malformed radix fractions during literal typing",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1358.literal-range-rejected",
        expected_stage: Stage::Parse,
        expected_code: "source.literal-range",
        actual_stage: Stage::Typecheck,
        actual_code: "type.literal-range",
        rationale: "AACE rejects out-of-range numeric literals during literal typing",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_130_unclosed_scalar_for",
        expected_stage: Stage::Parse,
        expected_code: "source.unsupported",
        actual_stage: Stage::Parse,
        actual_code: "source.syntax",
        rationale: "AACE generated parser reports unclosed scalar for as source.syntax",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_140_undefined_local",
        expected_stage: Stage::Resolve,
        expected_code: "source.undefined",
        actual_stage: Stage::Resolve,
        actual_code: "bind.unresolved",
        rationale: "AACE name binding uses bind.unresolved for undefined locals",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_150_undefined_fn",
        expected_stage: Stage::Resolve,
        expected_code: "source.undefined",
        actual_stage: Stage::Resolve,
        actual_code: "bind.unresolved",
        rationale: "AACE name binding uses bind.unresolved for undefined functions",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_210_trace_without_capability",
        expected_stage: Stage::Resolve,
        expected_code: "source.undefined",
        actual_stage: Stage::Resolve,
        actual_code: "bind.unresolved",
        rationale: "AACE name binding uses bind.unresolved when trace capability is absent",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1363.default-parameter-reference-rejects",
        expected_stage: Stage::Resolve,
        expected_code: "source.undefined",
        actual_stage: Stage::Resolve,
        actual_code: "bind.unresolved",
        rationale: "AACE name binding uses bind.unresolved for out-of-scope default parameter reference",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1362.scope-undefined-after-block",
        expected_stage: Stage::Resolve,
        expected_code: "source.undefined",
        actual_stage: Stage::Resolve,
        actual_code: "bind.unresolved",
        rationale: "AACE name binding uses bind.unresolved for bindings out of block scope",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_160_type_not_on_int",
        expected_stage: Stage::Verify,
        expected_code: "source.type-mismatch",
        actual_stage: Stage::Typecheck,
        actual_code: "type.operator",
        rationale: "AACE typechecker rejects boolean not on int with type.operator",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_170_type_neg_on_bool",
        expected_stage: Stage::Verify,
        expected_code: "source.type-mismatch",
        actual_stage: Stage::Typecheck,
        actual_code: "type.operator",
        rationale: "AACE typechecker rejects numeric negation on bool with type.operator",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_190_newline_call",
        expected_stage: Stage::Verify,
        expected_code: "source.type-mismatch",
        actual_stage: Stage::Typecheck,
        actual_code: "type.return",
        rationale: "AACE typechecker rejects mismatched return type with type.return",
    },
    DiagTaxonomyRuling {
        case_id: "lang.02_basics_200_entry_missing",
        expected_stage: Stage::Verify,
        expected_code: "lower",
        actual_stage: Stage::Verify,
        actual_code: "mir.base-profile",
        rationale: "AACE MIR verifier rejects missing entry function with mir.base-profile",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1363.closure-borrow-escape-rejects",
        expected_stage: Stage::Resolve,
        expected_code: "source.closure-borrow-escape",
        actual_stage: Stage::Resolve,
        actual_code: "source.closure-capture-unsupported",
        rationale: "AACE closure capture gate rejects escaping borrowed captures",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1348.fixed-array-short-literal-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.array-length",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects mismatched fixed-array literal length during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1348.fixed-array-size-change-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.array-size",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects fixed-array size mutation during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1359.fixed-array-push-literal-without-move-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.move-required",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects unmoved fixed-array literal push during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1359.fixed-array-push-short-literal-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.array-length",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects short fixed-array push literal during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1359.fixed-array-push-long-literal-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.array-length",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects long fixed-array push literal during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1359.fixed-array-push-dynamic-list-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.array-convert",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects implicit dynamic-list to fixed-array conversion during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1347.slice-write-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-escape",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects write through readonly slice during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1347.slice-is-not-a-value",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-escape",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects escaping slice as a value during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1347.slice-is-not-a-return-type",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-position",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects slice in return type position during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1347.owner-list-is-not-a-slice-argument",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-argument",
        actual_stage: Stage::Resolve,
        actual_code: "source.undefined",
        rationale: "AACE rejects raw owner list passed as slice argument during resolution",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1347.owner-stays-unchanged",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-owner-frozen",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects mutating owner while slice borrow is active during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1359.slice-for-in-rejected",
        expected_stage: Stage::Resolve,
        expected_code: "source.slice-escape",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects escaping slice in for-in loop during typechecking",
    },
    DiagTaxonomyRuling {
        case_id: "av.parity.1084.nil-arithmetic-static",
        expected_stage: Stage::Resolve,
        expected_code: "source.nil-op",
        actual_stage: Stage::Typecheck,
        actual_code: "type.unresolved",
        rationale: "AACE rejects static nil arithmetic during typechecking",
    },
];

fn match_m8_diag_taxonomy_ruling(
    case_id: Option<&str>,
    completion: &Completion,
    actual_stage: Stage,
    actual_code: &str,
) -> Option<&'static DiagTaxonomyRuling> {
    let case_id = case_id?;
    let Completion::Error {
        stage: expected_stage,
        code: Some(expected_code),
        ..
    } = completion
    else {
        return None;
    };
    M8_DIAG_TAXONOMY_RULINGS.iter().find(|r| {
        r.case_id == case_id
            && r.expected_stage == *expected_stage
            && r.expected_code == expected_code.as_str()
            && r.actual_stage == actual_stage
            && r.actual_code == actual_code
    })
}

fn match_m8_competing_entries_ruling(
    case_id: Option<&str>,
    completion: &Completion,
    actual_code: &str,
    head: &str,
) -> Option<GapNote> {
    if case_id == Some("av.parity.1362.entry-script-coexists-main")
        && matches!(completion, Completion::Success)
        && actual_code == "source.module-duplicate-declaration"
    {
        return Some(GapNote {
            family: "entry-ruling",
            code: "M8-COMPETING-ENTRIES".into(),
            owner: "PLAN-1509",
            detail: format!(
                "ruling (PLAN-1509 / competing_entries_error): AAC intentionally refuses a module containing both fn main and top-level executable statements; observed: {}",
                head.trim_end()
            ),
        });
    }
    None
}

/// Judge a compiler refusal. For an ERROR oracle the declared stage/code/
/// message is compared exactly (a known refusal is a legitimate expectation).
/// For a SUCCESS oracle a refusal is the row's first production limit: it is
/// recorded as a named gap, never as a generic adapter error.
#[cfg_attr(not(test), allow(dead_code))]
fn judge_refusal_row(
    head: &str,
    completion: &Completion,
    option_gap: Option<&GapNote>,
) -> Result<Gen1Run, String> {
    judge_refusal_row_for_case(None, head, completion, option_gap)
}

fn judge_refusal_row_for_case(
    case_id: Option<&str>,
    head: &str,
    completion: &Completion,
    option_gap: Option<&GapNote>,
) -> Result<Gen1Run, String> {
    let Some(code) = refusal_code(head) else {
        return Ok(Gen1Run {
            verdict: Verdict::error(format!("gen1 returned no compiler diagnostic: {head}")),
            phase: Some("compile"),
            code: Some("gen1.refusal".into()),
            gap: None,
            channel: None,
            evidence: None,
        });
    };
    let pending = pending_family(head);
    if matches!(completion, Completion::Success) {
        if let Some(gap) = match_m8_competing_entries_ruling(case_id, completion, code, head) {
            return Ok(Gen1Run {
                verdict: Verdict::error(format!(
                    "gen1 named gap {} ({}): {}",
                    gap.family, gap.code, gap.detail
                )),
                phase: Some("resolve"),
                code: Some(code.to_string()),
                gap: Some(gap),
                channel: None,
                evidence: None,
            });
        }
        // The compiler's refusal is the earlier, more specific production
        // limit; that gap is the row's result. The declared AV option face is
        // not separately recorded: this row cannot PASS either way, and the
        // compiler's code/phase is the actionable owner input.
        let gap = gap_note(code, head, pending);
        return Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 named gap {} ({}): {}",
                gap.family, gap.code, gap.detail
            )),
            phase: Some(gap.family),
            code: Some(code.to_string()),
            gap: Some(gap),
            channel: None,
            evidence: None,
        });
    }
    // A refusal that states its own stage and message is compared on those
    // (the same code can belong to more than one stage, so it is never looked
    // up by code here); every other refusal keeps the code-led identification.
    let stated = stated_diagnostic(code, head.trim_end());
    let Some(stage) = stated
        .as_ref()
        .map(|(stage, _)| *stage)
        .or_else(|| stage_for_code(code))
    else {
        // The adapter does not mirror every diagnostic family's Stage (the
        // source checker, the AAC instance solver and the pending-work gate
        // report their own families). A matching CODE alone is not a PASS: the
        // oracle's declared STAGE would go unverified, so the row stays a
        // NAMED coverage gap owned by the compiler implementation (never an
        // unowned adapter error and never an unverified PASS). Extending the
        // stage mapping is the production owner's task.
        let gap = gap_note(code, head, pending);
        return Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 named gap {} ({}): {}",
                gap.family, gap.code, gap.detail
            )),
            phase: Some(gap.family),
            code: Some(code.to_string()),
            gap: Some(gap),
            channel: None,
            evidence: None,
        });
    };
    let actual_message = stated
        .as_ref()
        .map(|(_, message)| message.clone())
        .unwrap_or_else(|| head.trim_end().to_string());
    let mismatches = diagnostic_mismatches(stage, code, &actual_message, completion);
    if mismatches.is_empty() {
        if let Some(option) = option_gap {
            // The compiler produced the expected diagnostic, but the check
            // also declares an AV invocation/observation face this lane never
            // observed. A matching diagnostic alone cannot complete such a
            // row: it stays a NAMED gap (never a PASS on the strength of the
            // other faces).
            let gap = GapNote {
                family: option.family,
                code: option.code.clone(),
                owner: option.owner,
                detail: format!(
                    "{}; the expected diagnostic {} was observed ({})",
                    option.detail,
                    code,
                    head.trim_end()
                ),
            };
            return Ok(Gen1Run {
                verdict: Verdict::error(format!(
                    "gen1 named gap {} ({}): {}",
                    gap.family, gap.code, gap.detail
                )),
                phase: Some(gap.family),
                code: Some(gap.code.clone()),
                gap: Some(gap),
                channel: None,
                evidence: None,
            });
        }
    } else if let Some(ruling) =
        match_m8_diag_taxonomy_ruling(case_id, completion, stage, code)
    {
        let gap = GapNote {
            family: "diag-taxonomy",
            code: "M8-DIAG-TAXONOMY".into(),
            owner: "PLAN-1509",
            detail: format!(
                "ruling (PLAN-1509): {} (expected {}:{}, observed {}:{}; {})",
                ruling.rationale,
                ruling.expected_stage.as_str(),
                ruling.expected_code,
                ruling.actual_stage.as_str(),
                ruling.actual_code,
                head.trim_end()
            ),
        };
        return Ok(Gen1Run {
            verdict: Verdict::error(format!(
                "gen1 named gap {} ({}): {}",
                gap.family, gap.code, gap.detail
            )),
            phase: Some(stated.map_or_else(|| code_phase(code), |(s, _)| s.as_str())),
            code: Some(code.to_string()),
            gap: Some(gap),
            channel: None,
            evidence: None,
        });
    }
    Ok(Gen1Run {
        verdict: verdict_for(mismatches),
        phase: Some(stated.map_or_else(|| code_phase(code), |(stage, _)| stage.as_str())),
        code: Some(code.to_string()),
        gap: None,
        channel: None,
        evidence: None,
    })
}

/// The diagnostic code a refusal reports: the token after `ERROR `, or the
/// first token of the report (the whole-subject compiler reports
/// `aac.pending-work/1` without an `ERROR ` prefix).
fn refusal_code(head: &str) -> Option<&str> {
    let rest = head.strip_prefix("ERROR ").unwrap_or(head);
    rest.split_whitespace()
        .next()
        .filter(|code| !code.is_empty())
}

/// The pending-work kind (`PENDING <n> ...`) of an `aac.pending-work/1`
/// refusal, named after the four frozen families in the AAC semantics.
fn pending_family(head: &str) -> Option<&'static str> {
    let kind = head
        .lines()
        .find_map(|line| line.strip_prefix("PENDING "))?
        .split_whitespace()
        .next()?;
    match kind {
        "1" => Some("pending-work/templates"),
        "2" => Some("pending-work/compile-time"),
        "3" => Some("pending-work/effects"),
        "4" => Some("pending-work/foreign"),
        _ => Some("pending-work/unknown"),
    }
}

/// The build phase a diagnostic code belongs to (row-ledger `phase`).
fn code_phase(code: &str) -> &'static str {
    if code.starts_with("source.") {
        "parse"
    } else if code.starts_with("bind.") {
        "resolve"
    } else if code.starts_with("type.") {
        "typecheck"
    } else if code.starts_with("hir.") {
        "hir"
    } else if code.starts_with("mir.") {
        "mir"
    } else if code.starts_with("aac.pending-work") {
        "pending-work"
    } else if code.starts_with("resource.") {
        "resource"
    } else {
        "compile"
    }
}

/// The stage and message a refusal report states itself:
/// `ERROR <code> <source> <span> <stage> <message>`. The argument rejections
/// are reported this way (PLAN-1142 r6); a report of any other shape states
/// nothing and is identified by its code as before.
fn stated_diagnostic(code: &str, head: &str) -> Option<(Stage, String)> {
    // PLAN-1142 T-06: every source-family rejection (and the prefix-less
    // codes the checker states itself — the inference conflict and the
    // ambiguous spec-member candidates) may carry its own stage and message;
    // the judge compares those against the oracle and never looks the stage
    // up by code.
    // PLAN-1142 T-07: the compile-time service's own verdicts (`cte.*`)
    // state their stage the same way.
    if !code.starts_with("source.")
        && !code.starts_with("cte.")
        && !code.starts_with("verify.")
        && !code.starts_with("mir.")
        && code != "type-mismatch"
        && code != "type-arity-mismatch"
        && code != "ambiguous-candidates"
        && code != "unsolved-variable"
        && code != "host.unauthorized"
    {
        return None;
    }
    let mut parts = head.splitn(6, char::is_whitespace);
    let _ = parts.next()?;
    let _ = parts.next()?;
    let _ = parts.next()?;
    let _ = parts.next()?;
    let stage = match parts.next()? {
        "parse" => Stage::Parse,
        "resolve" => Stage::Resolve,
        "typecheck" => Stage::Typecheck,
        "verify" => Stage::Verify,
        _ => return None,
    };
    let message = parts.next()?.trim_end().to_string();
    Some((stage, message))
}

/// The declared diagnostic Stage a code maps to for an ERROR-oracle
/// comparison (the same mapping as the original judge_refusal).
fn stage_for_code(code: &str) -> Option<Stage> {
    match code {
        "source.syntax" | "source.utf8" => Some(Stage::Parse),
        code if code.starts_with("bind.") => Some(Stage::Resolve),
        code if code.starts_with("type.") => Some(Stage::Typecheck),
        code if code.starts_with("hir.")
            || code.starts_with("mir.")
            || code.starts_with("verify.") =>
        {
            Some(Stage::Verify)
        }
        _ => None,
    }
}

/// The named production gap of a refusal on a SUCCESS oracle. Owner is the
/// plan that must close the capability (1142 for compiler/observation gaps;
/// 1068 keeps its own provider and M2 lanes).
fn gap_note(code: &str, head: &str, pending: Option<&'static str>) -> GapNote {
    let family = pending.unwrap_or_else(|| match code {
        "hir.unsupported" => "hir",
        code if code.starts_with("mir.") => "mir",
        code if code.starts_with("instance.") => "instances",
        // The source-family codes name the stage they were raised at: the
        // syntax family is the parse stage, the module/attribute/mismatch
        // families are resolution verdicts (their stage rides the report).
        "source.syntax" | "source.utf8" => "parse",
        code if code.starts_with("source.") => "resolve",
        code if code.starts_with("bind.") => "resolve",
        code if code.starts_with("type.") => "typecheck",
        code if code.starts_with("resource.") => "resource",
        "aac.pending-work/1" => "pending-work",
        _ => "compile",
    });
    GapNote {
        family,
        code: code.to_string(),
        owner: "PLAN-1142",
        detail: head.trim_end().to_string(),
    }
}

/// Resolve the digest-pinned worker from the preparation directory and
/// verify it against `tools.manifest` (the parent-side fake-worker
/// control). `AC_GEN1_WORKER` remains the prepare/locate-time aid only.
fn pinned_worker(prep: &Path) -> Result<PathBuf, String> {
    let manifest = std::fs::read_to_string(prep.join("tools.manifest"))
        .map_err(|e| format!("read the Gen1 tools manifest: {e}"))?;
    let mut fields = manifest.lines();
    if fields.next() != Some("ace-aac-bridge") {
        return Err("the Gen1 tools manifest does not declare ace-aac-bridge".into());
    }
    let _ = fields.next();
    let _ = fields.next();
    if fields.next() != Some("gen1-worker") {
        return Err("the Gen1 tools manifest does not declare gen1-worker".into());
    }
    let worker = prep.join("gen1-worker.exe");
    let bytes = std::fs::read(&worker).map_err(|e| format!("read the pinned gen1 worker: {e}"))?;
    if fields.next() != Some(blake3::hash(&bytes).to_hex().as_str()) {
        return Err(
            "the gen1 worker digest differs from the preparation (refusing a substituted worker)"
                .into(),
        );
    }
    Ok(worker)
}

#[cfg(test)]
mod tests {
    use super::super::ac_av::AV_LANGUAGE_SOURCE_RECIPE;
    use super::*;
    use auto_test_case::contract::{Compare, Completion, Stage, StreamExpect};
    use auto_test_case::ir::{ResolvedArtifact, ResolvedOracle};
    use auto_test_case::report::Status;
    use serde_json::json;

    fn oracle() -> ResolvedOracle {
        ResolvedOracle {
            completion: Completion::Success,
            result: None,
            stdout: None,
            stderr: None,
            artifacts: Vec::new(),
            exit: None,
            perf: None,
            probe: None,
            av_channel: None,
            trace: None,
            nodes: None,
            oracle_sha256: String::new(),
        }
    }

    #[test]
    fn compares_pe_streams_as_bytes() {
        let observed = json!({"stdout": [65, 0, 13, 10], "stderr": []});
        let mut oracle = StreamExpect {
            text: "A\0\n".into(),
            compare: Compare::Bytes,
        };
        assert_eq!(
            stream_mismatch(&observed, "stdout", Some(&oracle))
                .unwrap()
                .unwrap()
                .first_diff,
            Some(2)
        );
        oracle.compare = Compare::Lf;
        assert!(stream_mismatch(&observed, "stdout", Some(&oracle))
            .unwrap()
            .is_none());
        assert!(stream_mismatch(&json!({}), "stdout", Some(&oracle)).is_err());
        assert!(stream_mismatch(&json!({"stdout": [256]}), "stdout", None).is_err());
    }

    #[test]
    fn rejects_a_wrong_or_unavailable_compiler_diagnostic() {
        let oracle = Completion::Error {
            stage: Stage::Typecheck,
            code: Some("type.condition".into()),
            message: None,
        };
        let run = judge_refusal_row("ERROR type.condition 0 40..50", &oracle, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass);
        assert!(run.gap.is_none());
        let wrong_stage = judge_refusal_row("ERROR source.syntax 0 40..50", &oracle, None).unwrap();
        assert_eq!(wrong_stage.verdict.status, Status::Fail);
        assert_eq!(
            wrong_stage.verdict.mismatches[0].observation,
            "completion.stage"
        );
        let wrong_code = judge_refusal_row("ERROR type.argument 0 40..50", &oracle, None).unwrap();
        assert_eq!(wrong_code.verdict.status, Status::Fail);
        assert_eq!(
            wrong_code.verdict.mismatches[0].observation,
            "completion.code"
        );
        // A code without a declared Stage is a NAMED resource/coverage gap,
        // not an unowned adapter error.
        let resource = judge_refusal_row("ERROR resource.source", &oracle, None).unwrap();
        assert_eq!(resource.verdict.status, Status::Error);
        assert_eq!(resource.gap.as_ref().unwrap().family, "resource");
    }

    #[test]
    fn a_success_oracle_turns_a_refusal_into_a_named_gap() {
        let run =
            judge_refusal_row("ERROR bind.unresolved 0 1..5", &Completion::Success, None).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        let gap = run.gap.expect("a named gap");
        assert_eq!(gap.family, "resolve");
        assert_eq!(gap.code, "bind.unresolved");
        assert_eq!(gap.owner, "PLAN-1142");
        assert_eq!(run.phase, Some("resolve"));

        let pending = judge_refusal_row(
            "aac.pending-work/1\nPENDING 3 26 0 149..154",
            &Completion::Success,
            None,
        )
        .unwrap();
        let gap = pending.gap.expect("a named pending-work gap");
        assert_eq!(gap.family, "pending-work/effects");
        assert_eq!(gap.code, "aac.pending-work/1");
    }

    #[test]
    fn missing_float_runtime_link_is_a_named_gap_not_an_adapter_error() {
        let detail = "gen1.link: Infra(\"rust-lld exit Some(1): rust-lld: error: undefined symbol: fmod\")";
        let gap = unlinkable_float_runtime_gap("gen1.link", detail).expect("named runtime gap");
        assert_eq!(gap.family, "runtime");
        assert_eq!(gap.code, "gen1.link.fmod");
        assert_eq!(gap.owner, "PLAN-1142");
        assert!(gap.detail.contains("undefined symbol: fmod"));

        // A different link failure remains an unowned adapter error; the
        // classifier must not hide general linker failures.
        assert!(unlinkable_float_runtime_gap("gen1.link", "undefined symbol: printf").is_none());
        assert!(unlinkable_float_runtime_gap("gen1.compile", detail).is_none());
        for text in [
            "undefined symbol: fmodf",
            "rust-lld: error: undefined symbol: fmod\n>>> referenced by obj\nld.lld: error: undefined symbol: fmodf",
            r#"gen1.link: Infra("rust-lld exit Some(1): rust-lld: error: undefined symbol: fmodf\r\n>>> referenced by a.obj\n")"#,
        ] {
            assert!(unlinkable_float_runtime_gap("gen1.link", text).is_some(), "{text}");
        }
        for text in [
            "undefined symbol: fmod_extra",
            "undefined symbol: fmodff",
            "undefined symbol: fmod\nundefined symbol: printf",
            r"undefined symbol: fmodf\nrust-lld: error: undefined symbol: printf",
            "rust-lld: error: duplicate symbol: other\nundefined symbol: fmod",
            "note: undefined symbol: fmod",
            ">>> referenced by undefined symbol: fmod",
        ] {
            assert!(unlinkable_float_runtime_gap("gen1.link", text).is_none(), "{text}");
        }
    }

    #[test]
    fn diagnostic_judgement_requires_the_full_declared_identity() {
        // F-1141-R1-01 + F-1141-R2-01/02 control table. A diagnostic PASS
        // requires the full declared identity (stage + code + optional
        // message); a declared AV-only option face still blocks a PASS; an
        // unmapped diagnostic family is a named gap even when the code text
        // matches, because its STAGE was never compared.
        let mapped = Completion::Error {
            stage: Stage::Typecheck,
            code: Some("type.argument".into()),
            message: None,
        };
        let mapped_head = "ERROR type.argument 0 1..5";
        // mapped + match + no option face → PASS.
        let plain = judge_refusal_row(mapped_head, &mapped, None).unwrap();
        assert_eq!(plain.verdict.status, Status::Pass);
        assert_eq!(plain.phase.as_deref(), Some("typecheck"));
        let option = option_gap_from(
            None,
            Some(&{
                let mut av = av_spec("d_main");
                av.foreign = Some(auto_test_case::contract::ProbeAvForeignSpec {
                    kind: "c".into(),
                    provider: "c".into(),
                });
                av
            }),
        );
        // mapped + match + declared option face → named gap, never PASS.
        let run = judge_refusal_row(mapped_head, &mapped, option.as_ref()).unwrap();
        assert_eq!(
            run.verdict.status,
            Status::Error,
            "never PASS on a partial row"
        );
        let gap = run
            .gap
            .as_ref()
            .expect("the unobserved option face is a gap");
        assert_eq!(gap.code, "gen1.option.foreign");
        assert!(gap.detail.contains("type.argument"), "{:?}", gap.detail);
        // mapped + contradicting diagnostic + option face → FAIL wins.
        let run =
            judge_refusal_row("ERROR bind.unresolved 0 1..5", &mapped, option.as_ref()).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert!(run.gap.is_none());
        // Unmapped family + same code text → named gap: the declared stage was
        // never compared, so this can never be a PASS.
        let unmapped = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.argument".into()),
            message: None,
        };
        let run = judge_refusal_row("ERROR source.argument 0 1..5", &unmapped, None).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        assert_eq!(run.gap.as_ref().unwrap().code, "source.argument");
        // The source family (except the syntax/utf8 pair) reports under the
        // resolve stage family.
        assert_eq!(run.phase.as_deref(), Some("resolve"));
        assert!(
            run.gap.as_ref().unwrap().detail.contains("source.argument"),
            "{:?}",
            run.gap.as_ref().unwrap().detail
        );
        // PLAN-1142 r6: an argument rejection states its stage and message in
        // the report; the judge compares those against the oracle and never
        // looks the stage up by code (`source.argument` is also raised by the
        // verify stage).
        let stated = "ERROR source.argument 0 1..5 resolve `f` expects 2 argument(s), found 1";
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.argument".into()),
            message: None,
        };
        let run = judge_refusal_row(stated, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert!(run.gap.is_none());
        assert_eq!(run.phase.as_deref(), Some("resolve"));
        // A stated stage that contradicts the oracle is a FAIL, not a gap.
        let verify = Completion::Error {
            stage: Stage::Verify,
            code: Some("source.argument".into()),
            message: None,
        };
        let run = judge_refusal_row(stated, &verify, None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert!(run.gap.is_none());
        // A required message is compared against the stated one, both ways.
        let matching = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.argument".into()),
            message: Some(MessageMatcher::Contains("expects 2 argument(s)".into())),
        };
        let run = judge_refusal_row(stated, &matching, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        let wrong = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.argument".into()),
            message: Some(MessageMatcher::Contains("expects 3 argument(s)".into())),
        };
        let run = judge_refusal_row(stated, &wrong, None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        // PLAN-1142 T-06: the same self-stated comparison covers the
        // type-mismatch family in both stages.
        let mismatch =
            "ERROR source.type-mismatch 0 1..5 verify explicit `bool` disagrees with the argument";
        let want = Completion::Error {
            stage: Stage::Verify,
            code: Some("source.type-mismatch".into()),
            message: None,
        };
        let run = judge_refusal_row(mismatch, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert_eq!(run.phase.as_deref(), Some("verify"));
        let wrong_stage = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.type-mismatch".into()),
            message: None,
        };
        let run = judge_refusal_row(mismatch, &wrong_stage, None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        let inference =
            "ERROR type-mismatch 0 1..5 resolve arguments disagree on the inferred type";
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("type-mismatch".into()),
            message: None,
        };
        let run = judge_refusal_row(inference, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert!(run.gap.is_none());
        // The prefix-less ambiguous-candidates verdict states its own stage
        // too (several claimed specs provide the member).
        let ambiguous =
            "ERROR ambiguous-candidates 0 1..5 resolve several claimed specs provide this member";
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("ambiguous-candidates".into()),
            message: None,
        };
        let run = judge_refusal_row(ambiguous, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert!(run.gap.is_none());
        // PLAN-1142 T-07: the compile-time service's verdicts state their
        // stage too (value domain, denied capability).
        let value_domain = "ERROR cte.type/value-domain 0 1..5 resolve the compile-time expression is outside the scalar value domain";
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("cte.type/value-domain".into()),
            message: None,
        };
        let run = judge_refusal_row(value_domain, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert!(run.gap.is_none());
        let arity = "ERROR type-arity-mismatch 0 0..0 resolve explicit type argument count disagrees with template parameters";
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("type-arity-mismatch".into()),
            message: None,
        };
        let run = judge_refusal_row(arity, &want, None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert!(run.gap.is_none());
        // A success-oracle refusal keeps the earlier, more specific compiler
        // gap; the option face is not separately recorded because the row
        // cannot PASS either way.
        let run = judge_refusal_row(
            "ERROR bind.unresolved 0 1..5",
            &Completion::Success,
            option.as_ref(),
        )
        .unwrap();
        assert_eq!(run.gap.as_ref().unwrap().code, "bind.unresolved");
    }

    #[test]
    fn m8_diag_taxonomy_and_competing_entries_rulings_are_strict_and_never_false_accept() {
        // Exact match for a pinned compile-time diagnostic taxonomy ruling ->
        // owned named_gap (NEVER PASS).
        let want = Completion::Error {
            stage: Stage::Resolve,
            code: Some("source.undefined".into()),
            message: None,
        };
        let ruled = judge_refusal_row_for_case(
            Some("lang.02_basics_140_undefined_local"),
            "ERROR bind.unresolved 0 1..5",
            &want,
            None,
        )
        .unwrap();
        assert_eq!(ruled.verdict.status, Status::Error);
        let gap = ruled.gap.as_ref().expect("expected M8-DIAG-TAXONOMY gap");
        assert_eq!(gap.family, "diag-taxonomy");
        assert_eq!(gap.code, "M8-DIAG-TAXONOMY");
        assert_eq!(gap.owner, "PLAN-1509");

        // Any drift in actual code or stage fails immediately (Status::Fail).
        let wrong_code = judge_refusal_row_for_case(
            Some("lang.02_basics_140_undefined_local"),
            "ERROR type.unresolved 0 1..5",
            &want,
            None,
        )
        .unwrap();
        assert_eq!(wrong_code.verdict.status, Status::Fail);
        assert!(wrong_code.gap.is_none());

        // An unruled D-1144-01 DynValue error row stays Status::Fail.
        let dyn_want = Completion::Error {
            stage: Stage::Run,
            code: Some("av.trap.dyn-type".into()),
            message: None,
        };
        let dyn_row = judge_refusal_row_for_case(
            Some("av.parity.1084.wrong-object-value-type"),
            "ERROR type.return 0 1..5",
            &dyn_want,
            None,
        )
        .unwrap();
        assert_eq!(dyn_row.verdict.status, Status::Fail);
        assert!(dyn_row.gap.is_none());

        // A false-accept (exit instead of refusal) on a ruled error case MUST
        // stay Status::Fail (0 false-accepts).
        let mut error_oracle = oracle();
        error_oracle.completion = want;
        let false_accept = json!({
            "kind": "exit", "code": 0,
            "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "unit", "observable": true, "payload": null, "detail": "unit"},
        });
        let ran = judge_ran(&false_accept, &error_oracle, &[Face::Channel], None).unwrap();
        assert_eq!(ran.verdict.status, Status::Fail);
        assert!(ran.gap.is_none());

        // Exact match for the architectural competing_entries_error ruling ->
        // owned named_gap M8-COMPETING-ENTRIES (NEVER PASS).
        let competing = judge_refusal_row_for_case(
            Some("av.parity.1362.entry-script-coexists-main"),
            "ERROR source.module-duplicate-declaration 0 53..68 resolve a module with fn main cannot also contain executable script statements",
            &Completion::Success,
            None,
        )
        .unwrap();
        assert_eq!(competing.verdict.status, Status::Error);
        let cgap = competing.gap.as_ref().expect("expected M8-COMPETING-ENTRIES gap");
        assert_eq!(cgap.family, "entry-ruling");
        assert_eq!(cgap.code, "M8-COMPETING-ENTRIES");
        assert_eq!(cgap.owner, "PLAN-1509");

        // PLAN-1536: 470 (`av.parity.1370.async-borrow-capture-rejects`) was
        // removed from M8_DIAG_TAXONOMY_RULINGS (27 -> 26). The historical
        // resolve/source.closure-capture-unsupported refusal must now FAIL,
        // while the real verify/verify.closure-borrow-escape refusal passes
        // directly without any taxonomy exception.
        let async_borrow_want = Completion::Error {
            stage: Stage::Verify,
            code: Some("verify.closure-borrow-escape".into()),
            message: Some(MessageMatcher::Contains(
                "cannot be captured by another closure".into(),
            )),
        };
        let old_async_resolve = judge_refusal_row_for_case(
            Some("av.parity.1370.async-borrow-capture-rejects"),
            "ERROR source.closure-capture-unsupported 0 0..0 resolve borrowed parameter cannot cross async suspension",
            &async_borrow_want,
            None,
        )
        .unwrap();
        assert_eq!(old_async_resolve.verdict.status, Status::Fail);
        assert!(old_async_resolve.gap.is_none());

        let new_async_verify = judge_refusal_row_for_case(
            Some("av.parity.1370.async-borrow-capture-rejects"),
            "ERROR verify.closure-borrow-escape 0 130..136 verify closure borrowing local value cannot be captured by another closure",
            &async_borrow_want,
            None,
        )
        .unwrap();
        assert_eq!(new_async_verify.verdict.status, Status::Pass);
        assert!(new_async_verify.gap.is_none());

        // All 26 remaining taxonomy entries are distinct case ids (the original
        // 27 M8 rulings minus `av.parity.1370.async-borrow-capture-rejects`;
        // `av.parity.1363.closure-borrow-escape-rejects` stays intact).
        let mut ids = std::collections::BTreeSet::new();
        for entry in M8_DIAG_TAXONOMY_RULINGS {
            assert!(ids.insert(entry.case_id), "duplicate ruling for {}", entry.case_id);
        }
        assert!(ids.contains("av.parity.1363.closure-borrow-escape-rejects"));
        assert!(!ids.contains("av.parity.1370.async-borrow-capture-rejects"));
        assert_eq!(M8_DIAG_TAXONOMY_RULINGS.len(), 26);
    }

    #[test]
    fn judges_a_unit_channel_beside_a_nonempty_stdout() {
        let mut oracle = oracle();
        oracle.av_channel = Some("unit".into());
        oracle.stdout = Some(StreamExpect {
            text: "hi\n".into(),
            compare: Compare::Bytes,
        });
        let observed = json!({
            "kind": "exit", "code": 0,
            "stdout": [104, 105, 10], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "unit", "observable": true, "payload": null, "detail": "unit"},
        });
        let run = judge_ran(&observed, &oracle, &[Face::Channel], None).unwrap();
        assert_eq!(run.verdict.status, Status::Pass, "{:?}", run.verdict.detail);
        assert_eq!(run.channel.as_deref(), Some("unit"));
        // The unit consumer mapping is exit 0: a non-zero exit contradicts it.
        let mut wrong = observed.clone();
        wrong["code"] = json!(3);
        let run = judge_ran(&wrong, &oracle, &[Face::Channel], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert!(run
            .verdict
            .mismatches
            .iter()
            .any(|m| m.kind == "unit-mapping"));
        // A unit channel carrying an int payload contradicts the channel.
        let mut payload = observed;
        payload["channel"]["payload"] = json!(0);
        let run = judge_ran(&payload, &oracle, &[Face::Channel], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
    }

    #[test]
    fn separates_a_unit_channel_from_an_int_zero() {
        let mut oracle = oracle();
        oracle.av_channel = Some("unit".into());
        let value = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "value", "observable": true, "payload": 0, "detail": "value"},
        });
        let run = judge_ran(&value, &oracle, &[Face::Channel], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert_eq!(run.verdict.mismatches[0].observation, "av_channel");

        let mut value_oracle = oracle.clone();
        value_oracle.av_channel = Some("value".into());
        value_oracle.exit = Some(0);
        assert_eq!(
            judge_ran(&value, &value_oracle, &[Face::Channel], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
    }

    #[test]
    fn names_an_unproduced_text_result_as_a_gap_and_fails_a_wrong_one() {
        let mut oracle = oracle();
        oracle.av_channel = Some("text".into());
        oracle.result = Some(auto_test_case::contract::ResultExpect {
            format: "legacy-display".into(),
            text: "hello".into(),
        });
        let unobservable = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "text", "observable": false, "payload": null, "detail": "no text channel"},
            "result": {"observable": false, "text": null, "reason": "no text channel"},
        });
        let run = judge_ran(&unobservable, &oracle, &[Face::Channel, Face::Result], None).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        assert_eq!(run.gap.as_ref().unwrap().family, "result");
        assert_eq!(run.gap.as_ref().unwrap().owner, "PLAN-1142");

        // A substituted worker that reports observable text must be judged on
        // its content: a wrong value is a real FAIL, not a gap.
        let mut wrong = unobservable;
        wrong["channel"] =
            json!({"kind": "text", "observable": true, "payload": null, "detail": "text"});
        wrong["result"] = json!({"observable": true, "text": "bye", "reason": ""});
        let run = judge_ran(&wrong, &oracle, &[Face::Channel, Face::Result], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert_eq!(run.verdict.mismatches[0].observation, "result");

        let mut right = wrong;
        right["result"] = json!({"observable": true, "text": "hello", "reason": ""});
        assert_eq!(
            judge_ran(&right, &oracle, &[Face::Channel, Face::Result], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
    }

    #[test]
    fn requires_every_declared_artifact_and_rejects_wrong_bytes() {
        let mut oracle = oracle();
        oracle.artifacts = vec![ResolvedArtifact {
            path: "main.rs".into(),
            file: None,
            origin: None,
            compare: Compare::Bytes,
            bytes: b"fn main() {}\n".to_vec(),
            sha256: String::new(),
        }];
        let good = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "artifacts": {"observable": true, "entries": [{"path": "main.rs", "bytes": b"fn main() {}\n"}], "reason": ""},
        });
        assert_eq!(
            judge_ran(&good, &oracle, &[Face::Artifacts], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
        let missing = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "artifacts": {"observable": true, "entries": [], "reason": ""},
        });
        let run = judge_ran(&missing, &oracle, &[Face::Artifacts], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert_eq!(run.verdict.mismatches[0].kind, "missing");
        let mut wrong = good;
        wrong["artifacts"]["entries"][0]["bytes"] = json!(b"fn other() {}\n");
        assert_eq!(
            judge_ran(&wrong, &oracle, &[Face::Artifacts], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        // A lane that declares the face unobservable is a named gap.
        let unobservable = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "artifacts": {"observable": false, "entries": [], "reason": "no artifact channel"},
        });
        let run = judge_ran(&unobservable, &oracle, &[Face::Artifacts], None).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        assert_eq!(run.gap.as_ref().unwrap().family, "artifacts");
    }

    #[test]
    fn judges_trace_and_node_faces_and_rejects_mismatches() {
        let mut oracle = oracle();
        oracle.trace = Some(StreamExpect {
            text: "ab".into(),
            compare: Compare::Bytes,
        });
        oracle.nodes = Some(vec![("Hello".into(), vec!["你好".into()])]);
        let good = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "trace": {"observable": true, "events": ["a", "b"], "reason": ""},
            "nodes": {"observable": true, "entries": [{"name": "Hello", "texts": ["你好"]}], "reason": ""},
        });
        assert_eq!(
            judge_ran(&good, &oracle, &[Face::Trace, Face::Nodes], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
        let mut wrong = good.clone();
        wrong["trace"]["events"] = json!(["a", "c"]);
        wrong["nodes"]["entries"][0]["texts"] = json!(["hi"]);
        let run = judge_ran(&wrong, &oracle, &[Face::Trace, Face::Nodes], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert!(run
            .verdict
            .mismatches
            .iter()
            .any(|m| m.observation == "trace"));
        assert!(run
            .verdict
            .mismatches
            .iter()
            .any(|m| m.observation == "nodes"));

        let unobservable = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "trace": {"observable": false, "events": [], "reason": "no trace producer"},
            "nodes": {"observable": false, "entries": [], "reason": "no node domain"},
        });
        let run = judge_ran(&unobservable, &oracle, &[Face::Trace, Face::Nodes], None).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        assert_eq!(run.gap.as_ref().unwrap().family, "nodes");
    }

    #[test]
    fn refuses_missing_or_undeclared_observations() {
        let mut oracle = oracle();
        oracle.av_channel = Some("unit".into());
        let missing = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
        });
        let error = judge_ran(&missing, &oracle, &[Face::Channel], None)
            .expect_err("a requested-but-absent observation is inadmissible");
        assert!(error.contains("omitted"), "{error}");
        // A volunteered observation the oracle never declared is inadmissible
        // (stale/substituted worker control).
        let mut volunteered = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "unit", "observable": true, "payload": null, "detail": "unit"},
        });
        volunteered["nodes"] = json!({"observable": true, "entries": [], "reason": ""});
        let error = judge_ran(&volunteered, &oracle, &[Face::Channel], None)
            .expect_err("an undeclared observation is inadmissible");
        assert!(error.contains("volunteered"), "{error}");
    }

    #[test]
    fn compares_numeric_trap_reason_and_distinguishes_a_normal_exit() {
        let mut oracle = oracle();
        oracle.completion = Completion::Error {
            stage: Stage::Run,
            code: Some("av.trap.int-overflow".into()),
            message: None,
        };
        oracle.stderr = Some(StreamExpect {
            text: String::new(),
            compare: Compare::Bytes,
        });
        let overflow = json!({
            "code": 70,
            "stdout": [],
            "stderr": b"MN-COLL-TRAP code=30\n".as_slice(),
            "evidence": {"runtime": "collections"}
        });
        let mut other = overflow.clone();
        other["stderr"] = json!(b"MN-COLL-TRAP code=31\n".as_slice());
        let ordinary_exit =
            json!({"code": 70, "stdout": [], "stderr": [], "evidence": {"runtime": "none"}});
        assert_eq!(
            judge_ran(&overflow, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
        let scalar_overflow = json!({
            "code": 70,
            "stdout": [],
            "stderr": [],
            "evidence": {
                "runtime": "none",
                "scalar_trap": {"native_reason": "mn.trap.add-overflow"}
            }
        });
        assert_eq!(
            judge_ran(&scalar_overflow, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
        let mut wrong_scalar_reason = scalar_overflow.clone();
        wrong_scalar_reason["evidence"]["scalar_trap"]["native_reason"] = json!("mn.trap.div-zero");
        assert_eq!(
            judge_ran(&wrong_scalar_reason, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        let mut scalar_with_other_output = scalar_overflow.clone();
        scalar_with_other_output["stdout"] = json!([65]);
        assert_eq!(
            judge_ran(&scalar_with_other_output, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        assert_eq!(
            judge_ran(&other, &oracle, &[], None)
                .unwrap()
                .verdict
                .mismatches[0]
                .observation,
            "completion.code"
        );
        assert_eq!(
            judge_ran(&ordinary_exit, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        let list_index = json!({
            "code": 70,
            "stdout": [],
            "stderr": b"MN-COLL-TRAP code=21\n".as_slice(),
            "evidence": {"runtime": "collections"}
        });
        let mut list_oracle = oracle.clone();
        list_oracle.completion = Completion::Error {
            stage: Stage::Run,
            code: Some("av.trap.list-index".into()),
            message: None,
        };
        assert_eq!(
            judge_ran(&list_index, &list_oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
        assert_eq!(
            judge_ran(&list_index, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        other["stderr"] = overflow["stderr"].clone();
        other["evidence"]["runtime"] = json!("none");
        assert_eq!(
            judge_ran(&other, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        let mut extra_bytes = overflow.clone();
        extra_bytes["stderr"] = json!(b"user stderr\nMN-COLL-TRAP code=30\n".as_slice());
        let run = judge_ran(&extra_bytes, &oracle, &[], None).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
        assert_eq!(run.verdict.mismatches.last().unwrap().observation, "stderr");
        oracle.completion = Completion::Success;
        oracle.exit = Some(70);
        assert_eq!(
            judge_ran(&overflow, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        assert_eq!(
            judge_ran(&scalar_overflow, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Fail
        );
        assert_eq!(
            judge_ran(&ordinary_exit, &oracle, &[], None)
                .unwrap()
                .verdict
                .status,
            Status::Pass
        );
    }

    fn fake_prep(worker_bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aac1053-pin-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("gen1-worker.exe"), worker_bytes).unwrap();
        let manifest = format!(
            "ace-aac-bridge\n{0}\nignored\ngen1-worker\n{0}\nignored",
            blake3::hash(worker_bytes).to_hex()
        );
        std::fs::write(dir.join("tools.manifest"), manifest).unwrap();
        dir
    }

    fn av_spec(entry: &str) -> auto_test_case::contract::ProbeAvSpec {
        auto_test_case::contract::ProbeAvSpec {
            entry: entry.into(),
            caps: Vec::new(),
            session: None,
            profile: None,
            invalidation: None,
            resource: None,
            foreign: None,
            error_kind: None,
            error_span: None,
        }
    }

    #[test]
    fn names_every_av_option_face_the_gen1_lane_cannot_reproduce() {
        assert!(option_gap_from(None, Some(&av_spec("d_main"))).is_none());
        let mut foreign = av_spec("d_main");
        foreign.foreign = Some(auto_test_case::contract::ProbeAvForeignSpec {
            kind: "c".into(),
            provider: "c".into(),
        });
        let gap = option_gap_from(None, Some(&foreign)).expect("a foreign binding gap");
        assert_eq!(gap.code, "gen1.option.foreign");
        assert_eq!(gap.owner, "PLAN-1142");
        let mut classified = av_spec("d_main");
        classified.error_kind = Some("python.5".into());
        assert_eq!(
            option_gap_from(None, Some(&classified)).unwrap().code,
            "gen1.option.error-classification"
        );
        let mut session = av_spec("d_main");
        session.session = Some("s1".into());
        assert_eq!(
            option_gap_from(None, Some(&session)).unwrap().code,
            "gen1.option.session"
        );
        assert_eq!(
            option_gap_from(Some("producer"), Some(&av_spec("d_main")))
                .unwrap()
                .code,
            "gen1.option.product-from"
        );
        assert_eq!(
            option_gap_from(None, Some(&av_spec("other"))).unwrap().code,
            "gen1.entry.other"
        );
    }

    #[test]
    fn an_option_gap_never_lets_a_clean_run_pass_but_a_contradiction_still_fails() {
        let mut oracle = oracle();
        oracle.av_channel = Some("unit".into());
        let gap = option_gap_from(
            None,
            Some({
                let mut av = av_spec("d_main");
                av.foreign = Some(auto_test_case::contract::ProbeAvForeignSpec {
                    kind: "c".into(),
                    provider: "c".into(),
                });
                av
            })
            .as_ref(),
        );
        let clean = json!({
            "kind": "exit", "code": 0, "stdout": [], "stderr": [],
            "evidence": {"runtime": "none"},
            "channel": {"kind": "unit", "observable": true, "payload": null, "detail": "unit"},
        });
        let run = judge_ran(&clean, &oracle, &[Face::Channel], gap.as_ref()).unwrap();
        assert_eq!(run.verdict.status, Status::Error);
        assert_eq!(run.gap.as_ref().unwrap().family, "ffi");
        let mut wrong = clean;
        wrong["code"] = json!(7);
        let run = judge_ran(&wrong, &oracle, &[Face::Channel], gap.as_ref()).unwrap();
        assert_eq!(run.verdict.status, Status::Fail);
    }

    #[test]
    fn pinned_worker_accepts_the_prepared_copy() {
        let dir = fake_prep(b"the real worker bytes");
        let worker = pinned_worker(&dir).expect("the prepared worker is admitted");
        assert!(worker.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinned_worker_refuses_a_substituted_copy() {
        let dir = fake_prep(b"the real worker bytes");
        // A fake worker that an attacker (or a stale checkout) dropped in.
        std::fs::write(dir.join("gen1-worker.exe"), b"a fake always-pass worker").unwrap();
        let err = pinned_worker(&dir).expect_err("a substituted worker must be refused");
        assert!(
            err.contains("digest differs"),
            "the refusal must name the digest mismatch: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------------------------
    // PLAN-1141 T-01/T-04: the canonical CL matrix replay.
    // ------------------------------------------------------------------

    fn expectation_text(completion: &Completion) -> String {
        match completion {
            Completion::Success => "success".into(),
            Completion::Error { stage, code, .. } => {
                format!("error:{}:{}", stage.as_str(), code.as_deref().unwrap_or(""))
            }
        }
    }

    fn manifest_blake3(prep: &Path, name: &str) -> String {
        std::fs::read(prep.join(name))
            .map(|bytes| blake3::hash(&bytes).to_hex().to_string())
            .unwrap_or_default()
    }

    fn evidence_identity(
        outcome: &serde_json::Value,
    ) -> std::collections::BTreeMap<String, String> {
        let mut evidence = std::collections::BTreeMap::new();
        for key in [
            "source_blake3",
            "compiler_source_blake3",
            "compiler_blake3",
            "bridge_blake3",
            "abc_blake3",
            "object_bundle_blake3",
            "executable_blake3",
            "link_receipt_blake3",
            "runtime",
        ] {
            if let Some(value) = outcome["evidence"][key].as_str() {
                evidence.insert(key.to_string(), value.to_string());
            }
        }
        if let Some(value) = outcome["evidence"]["scalar_trap"]["native_reason"].as_str() {
            evidence.insert("scalar_trap_native_reason".to_string(), value.to_string());
        }
        evidence
    }

    /// PLAN-1143: which generation's compiler the replay judges. The
    /// preparation directory names the generation; the receipt and its row
    /// ledger are filed under it so three replays cannot overwrite each
    /// other or pass one generation's report off as another's.
    fn cl_generation() -> &'static str {
        match std::env::var("AAC1054_CL_GENERATION").as_deref() {
            Ok("gen1") | Err(_) => "gen1",
            Ok("gen2") => "gen2",
            Ok("gen3") => "gen3",
            Ok(other) => panic!("AAC1054_CL_GENERATION must be gen1, gen2 or gen3, got {other:?}"),
        }
    }

    #[test]
    #[ignore = "manual canonical CL corpus freeze; no compiler runs"]
    fn gen1_cl_corpus_freeze() {
        use auto_test_case::admission::Limits;
        use std::path::PathBuf;

        let suite_path = std::env::var_os("AAC1054_CL_SUITE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../auto-lang/test/cases/language.suite.ad")
            });
        assert!(
            suite_path.is_absolute(),
            "AAC1054_CL_SUITE must be absolute"
        );
        let output = PathBuf::from(std::env::var_os("AAC1054_CL_OUT").expect("set AAC1054_CL_OUT"));
        assert!(output.is_absolute(), "AAC1054_CL_OUT must be absolute");
        let manifest = super::freeze_corpus_manifest(&suite_path, &Limits::defaults())
            .expect("freeze the canonical CL corpus");
        std::fs::write(
            output.join("cl-corpus-manifest.json"),
            manifest.to_json_pretty(),
        )
        .expect("write the frozen corpus manifest");
        eprintln!(
            "canonical CL corpus suite sha256={} rows={} required={}",
            manifest.suite_sha256, manifest.rows_total, manifest.denominator
        );
    }

    #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct ClCheckpointEntry {
        suite_sha256: String,
        row: crate::ac_gen1_receipt::ClRow,
    }

    fn env_flag_enabled(name: &str) -> bool {
        matches!(
            std::env::var(name).ok().as_deref().map(str::trim),
            Some("1" | "true" | "TRUE" | "yes" | "YES")
        )
    }

    fn cl_checkpoint_path(output: &std::path::Path, generation: &str) -> std::path::PathBuf {
        std::env::var_os("AAC1054_CL_CHECKPOINT_FILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| output.join(format!("{generation}-cl-checkpoint.jsonl")))
    }

    fn load_cl_checkpoint(
        path: &std::path::Path,
        suite_sha256: &str,
    ) -> std::collections::BTreeMap<(String, String), crate::ac_gen1_receipt::ClRow> {
        let mut map = std::collections::BTreeMap::new();
        let Ok(text) = std::fs::read_to_string(path) else {
            return map;
        };
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(entry) = serde_json::from_str::<ClCheckpointEntry>(trimmed) else {
                continue;
            };
            if entry.suite_sha256 == suite_sha256 {
                map.insert(
                    (entry.row.case.clone(), entry.row.check.clone()),
                    entry.row,
                );
            }
        }
        map
    }

    fn append_cl_checkpoint(
        path: &std::path::Path,
        suite_sha256: &str,
        row: &crate::ac_gen1_receipt::ClRow,
    ) -> std::io::Result<()> {
        use std::io::Write;
        let entry = ClCheckpointEntry {
            suite_sha256: suite_sha256.to_string(),
            row: row.clone(),
        };
        let line = serde_json::to_string(&entry)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        writeln!(file, "{line}")?;
        file.flush()
    }

    fn can_reuse_checkpoint_row(
        prior: &crate::ac_gen1_receipt::ClRow,
        past_start_case: bool,
        source_sha256: &str,
        oracle_sha256: &str,
    ) -> bool {
        if past_start_case {
            return false;
        }
        match prior.status.as_str() {
            "PASS" => {
                !source_sha256.is_empty()
                    && !oracle_sha256.is_empty()
                    && prior.source_sha256 == source_sha256
                    && prior.oracle_sha256 == oracle_sha256
            }
            "declared_skip" | "no_paired_av_check" => true,
            _ => false,
        }
    }

    fn cl_receipt_output_names(generation: &str, reused_rows: usize) -> (String, String) {
        if reused_rows > 0 {
            (
                format!("{generation}-cl-rows-resumed.jsonl"),
                format!("{generation}-cl-receipt-resumed.json"),
            )
        } else {
            (
                format!("{generation}-cl-rows.jsonl"),
                format!("{generation}-cl-receipt.json"),
            )
        }
    }

    #[test]
    #[ignore = "manual canonical CL replay with the pinned compiler of one generation"]
    fn gen1_cl_matrix_replay() {
        use auto_test_case::admission::Limits;
        use auto_test_case::ir::{resolve_case, resolve_oracle};
        use auto_test_case::report::Status;
        use auto_test_case::{discovery, suite};
        use std::path::PathBuf;

        use crate::ac_gen1_receipt::{
            ClReceipt, ClRow, ToolIdentity, CL_RECEIPT_SCHEMA,
        };

        let started = std::time::Instant::now();
        let generation = cl_generation();
        let suite_path = std::env::var_os("AAC1054_CL_SUITE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../auto-lang/test/cases/language.suite.ad")
            });
        assert!(
            suite_path.is_absolute(),
            "AAC1054_CL_SUITE must be absolute"
        );
        let output = PathBuf::from(std::env::var_os("AAC1054_CL_OUT").expect("set AAC1054_CL_OUT"));
        assert!(output.is_absolute(), "AAC1054_CL_OUT must be absolute");
        let prep = PathBuf::from(
            std::env::var_os("AAC1053_GEN1_DIR").expect("set the prepared compiler directory"),
        );
        assert!(prep.is_absolute(), "AAC1053_GEN1_DIR must be absolute");
        let matrix_dir = tempfile::Builder::new()
            .prefix("matrix-")
            .tempdir_in(&output)
            .unwrap();
        let limits = Limits::defaults();
        let suite =
            discovery::load_suite(&suite_path, &limits).expect("load canonical language suite");
        for error in &suite.errors {
            eprintln!("canonical CL discovery error {error}");
        }
        eprintln!(
            "gen1 CL suite file sha256={} files={} cases={}",
            suite.suite_sha256,
            suite.cases.len(),
            suite
                .cases
                .iter()
                .map(|file| file.specs.len())
                .sum::<usize>()
        );
        let resume_enabled = env_flag_enabled("AAC1054_CL_RESUME");
        let stop_on_fail = env_flag_enabled("AAC1054_CL_STOP_ON_FAIL");
        let start_case = std::env::var("AAC1054_CL_START_CASE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let checkpoint_path = cl_checkpoint_path(&output, generation);
        let checkpoint_map = if resume_enabled {
            load_cl_checkpoint(&checkpoint_path, &suite.suite_sha256)
        } else {
            if start_case.is_none() {
                let _ = std::fs::remove_file(&checkpoint_path);
            }
            std::collections::BTreeMap::new()
        };
        let mut past_start_case = false;
        let mut reused_rows: usize = 0;
        let mut executed_rows: usize = 0;
        if resume_enabled {
            eprintln!(
                "{generation} CL serial checkpoint resume enabled: file={} loaded={} start_case={:?} stop_on_fail={}",
                checkpoint_path.display(),
                checkpoint_map.len(),
                start_case,
                stop_on_fail
            );
        }
        let mut rows: Vec<ClRow> = Vec::new();
        for file in &suite.cases {
            let file_name = file
                .path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            for spec in &file.specs {
                if let Some(target) = start_case.as_deref() {
                    if spec.id == target {
                        past_start_case = true;
                    }
                }
                let checks: Vec<_> = spec
                    .checks
                    .iter()
                    .map(|check| suite::apply_defaults(check, &suite.suite.defaults).0)
                    .filter(|check| {
                        matches!(
                            check.options.probe_recipe.as_deref(),
                            Some(AV_LANGUAGE_SOURCE_RECIPE) | Some(super::super::ac_av::AV_RECIPE)
                        )
                    })
                    .collect();
                let resolved = resolve_case(spec.clone(), &file.doc, &suite.fixture_base, &limits);
                let source_sha256 = resolved
                    .as_ref()
                    .map(|case| case.source_sha256.clone())
                    .unwrap_or_default();
                if checks.is_empty() {
                    rows.push(ClRow {
                        case: spec.id.clone(),
                        case_file: file_name.clone(),
                        case_file_sha256: file.sha256.clone(),
                        check: "none".into(),
                        expect: "no_paired_av_check".into(),
                        status: "no_paired_av_check".into(),
                        owner: String::new(),
                        phase: "skip".into(),
                        code: String::new(),
                        gap_family: String::new(),
                        gap_code: String::new(),
                        channel: String::new(),
                        source_sha256,
                        oracle_sha256: String::new(),
                        evidence: Default::default(),
                        detail: "case declares no AV language-source probe check".into(),
                    });
                    continue;
                }
                for mut check in checks {
                    let mut row = ClRow {
                        case: spec.id.clone(),
                        case_file: file_name.clone(),
                        case_file_sha256: file.sha256.clone(),
                        check: check.id.clone(),
                        expect: String::new(),
                        status: String::new(),
                        owner: String::new(),
                        phase: String::new(),
                        code: String::new(),
                        gap_family: String::new(),
                        gap_code: String::new(),
                        channel: String::new(),
                        source_sha256: source_sha256.clone(),
                        oracle_sha256: String::new(),
                        evidence: Default::default(),
                        detail: String::new(),
                    };
                    if let Some(skip) = spec.status_skip.as_ref().or(check.skip.as_ref()) {
                        row.expect = "declared_skip".into();
                        row.status = "declared_skip".into();
                        row.phase = "skip".into();
                        row.detail = format!("{} (issue {})", skip.reason, skip.issue);
                        rows.push(row);
                        continue;
                    }
                    let case = match &resolved {
                        Ok(case) => case,
                        Err(error) => {
                            row.status = "adapter_error".into();
                            row.phase = "resolve".into();
                            row.detail = format!("source resolution: {error}");
                            rows.push(row);
                            continue;
                        }
                    };
                    let oracle =
                        match resolve_oracle(&spec.id, &check, &suite.fixture_base, &limits) {
                            Ok(oracle) => oracle,
                            Err(error) => {
                                row.status = "adapter_error".into();
                                row.phase = "resolve".into();
                                row.detail = format!("oracle resolution: {error}");
                                rows.push(row);
                                continue;
                            }
                        };
                    row.oracle_sha256 = oracle.oracle_sha256.clone();
                    row.expect = expectation_text(&oracle.completion);
                    if resume_enabled {
                        if let Some(prior) =
                            checkpoint_map.get(&(spec.id.clone(), check.id.clone()))
                        {
                            if can_reuse_checkpoint_row(
                                prior,
                                past_start_case,
                                &source_sha256,
                                &oracle.oracle_sha256,
                            ) {
                                reused_rows += 1;
                                rows.push(prior.clone());
                                continue;
                            }
                        }
                    }
                    executed_rows += 1;
                    let scratch = tempfile::Builder::new()
                        .prefix("case-")
                        .tempdir_in(matrix_dir.path())
                        .expect("create CL case output directory");
                    let artifacts = scratch.path().join("observations");
                    check.options.probe_recipe = Some(super::GEN1_RECIPE.into());
                    let run = super::run_check_observed(
                        case,
                        &check,
                        &oracle,
                        &scratch.path().join("project"),
                        &artifacts,
                        scratch.path(),
                    );
                    if let Ok(bytes) = std::fs::read(artifacts.join("gen1-response.json")) {
                        if let Ok(response) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                            row.evidence = evidence_identity(&response["outcome"]);
                        }
                    }
                    match run {
                        Ok(run) => {
                            row.status = match run.verdict.status {
                                Status::Pass => "PASS".into(),
                                Status::Fail => "FAIL".into(),
                                // A named gap is a first-class result; an
                                // ERROR without a gap is an UNOWNED adapter
                                // failure the receipt must reject.
                                Status::Error if run.gap.is_some() => "named_gap".into(),
                                Status::Error => "adapter_error".into(),
                                other => format!("{:?}", other),
                            };
                            row.phase = run.phase.unwrap_or_default().to_string();
                            row.code = run.code.clone().unwrap_or_default();
                            row.channel = run.channel.clone().unwrap_or_default();
                            if let Some(gap) = &run.gap {
                                row.gap_family = gap.family.to_string();
                                row.gap_code = gap.code.clone();
                                row.owner = gap.owner.to_string();
                            } else if matches!(run.verdict.status, Status::Fail) {
                                // A contradiction is feedback to the compiler
                                // implementation (the same owner as a gap).
                                row.owner = "PLAN-1142".into();
                            }
                            row.detail = run.verdict.detail.clone().unwrap_or_else(|| {
                                run.verdict
                                    .mismatches
                                    .iter()
                                    .map(ToString::to_string)
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            });
                        }
                        Err(error) => {
                            row.status = "adapter_error".into();
                            row.phase = "adapter".into();
                            row.detail = error;
                        }
                    }
                    let _ = append_cl_checkpoint(&checkpoint_path, &suite.suite_sha256, &row);
                    let is_failure =
                        matches!(row.status.as_str(), "FAIL" | "named_gap" | "adapter_error");
                    rows.push(row.clone());
                    if stop_on_fail && is_failure {
                        let progress = serde_json::json!({
                            "generation": generation,
                            "suite_sha256": suite.suite_sha256,
                            "reused_rows": reused_rows,
                            "executed_rows": executed_rows,
                            "stopped_at_case": row.case,
                            "stopped_at_check": row.check,
                            "stopped_status": row.status,
                            "detail": row.detail,
                            "checkpoint_file": checkpoint_path.display().to_string(),
                        });
                        let _ = std::fs::write(
                            output.join(format!("{generation}-cl-progress.json")),
                            serde_json::to_string_pretty(&progress).unwrap_or_default(),
                        );
                        panic!(
                            "CL serial stop-on-fail at {} :: {} ({}): {}\n\
                             Checkpoint saved at {}.\n\
                             After fixing, resume from this case with:\n  \
                             AAC1054_CL_RESUME=1 AAC1054_CL_START_CASE={} AAC1054_CL_STOP_ON_FAIL=1",
                            row.case,
                            row.check,
                            row.status,
                            row.detail,
                            checkpoint_path.display(),
                            row.case
                        );
                    }
                }
            }
        }
        let driver_manifest_blake3 = if generation != "gen1" {
            if let Some(boot_dir) = std::env::var_os("AAC1054_CL_BOOT_DIR").map(PathBuf::from) {
                assert!(
                    boot_dir.is_absolute(),
                    "AAC1054_CL_BOOT_DIR must be absolute"
                );
                manifest_blake3(&boot_dir, &format!("{generation}.manifest"))
            } else {
                manifest_blake3(&prep, "driver.manifest")
            }
        } else {
            manifest_blake3(&prep, "driver.manifest")
        };
        let mut receipt = ClReceipt {
            schema: CL_RECEIPT_SCHEMA.into(),
            generation: generation.into(),
            suite_path: suite_path.display().to_string(),
            suite_sha256: suite.suite_sha256.clone(),
            tool_identity: ToolIdentity {
                gen1_dir: prep.display().to_string(),
                tools_manifest_blake3: manifest_blake3(&prep, "tools.manifest"),
                compile_manifest_blake3: manifest_blake3(&prep, "compile.manifest"),
                driver_manifest_blake3,
            },
            rows_total: 0,
            denominator: 0,
            status_counts: Default::default(),
            rows,
        };
        receipt.recompute();
        let rows_jsonl = receipt
            .rows
            .iter()
            .map(|row| serde_json::to_string(row).expect("row serialization"))
            .collect::<Vec<_>>()
            .join("\n");
        let (rows_filename, receipt_filename) = cl_receipt_output_names(generation, reused_rows);
        std::fs::write(
            output.join(&rows_filename),
            format!("{rows_jsonl}\n"),
        )
        .expect("write the CL row ledger");
        std::fs::write(
            output.join(&receipt_filename),
            receipt.to_json_pretty(),
        )
        .expect("write the CL receipt");
        let adapter_errors = receipt.count_status("adapter_error");
        eprintln!(
            "{generation} CL receipt denominator={} rows={} reused={} executed={} counts={:?} wall={:?} out={}",
            receipt.denominator,
            receipt.rows_total,
            reused_rows,
            executed_rows,
            receipt.status_counts,
            started.elapsed(),
            receipt_filename
        );
        if reused_rows > 0 {
            eprintln!(
                "NOTE: {reused_rows} row(s) reused from serial checkpoint; final certification requires a clean run with AAC1054_CL_RESUME unset so {generation}-cl-receipt.json is minted."
            );
        }
        // PLAN-1143 T-01: the replay judged exactly the frozen corpus — the
        // same rows, and every PASS on the corpus's own source and oracle.
        let frozen = super::freeze_corpus_manifest(&suite_path, &limits)
            .expect("freeze the canonical CL corpus");
        assert_eq!(
            frozen.suite_sha256, receipt.suite_sha256,
            "the frozen corpus and the replay read different suites"
        );
        let frozen_rows: std::collections::BTreeMap<(&str, &str), &_> = frozen
            .rows
            .iter()
            .map(|row| ((row.case.as_str(), row.check.as_str()), row))
            .collect();
        for row in &receipt.rows {
            let Some(frozen_row) = frozen_rows.get(&(row.case.as_str(), row.check.as_str())) else {
                panic!(
                    "replay row {} :: {} is not in the frozen corpus",
                    row.case, row.check
                );
            };
            let excluded = crate::ac_gen1_receipt::EXCLUDED_STATUSES
                .contains(&row.status.as_str());
            assert_eq!(
                frozen_row.required, !excluded,
                "replay row {} :: {} ({}) disagrees with the frozen corpus applicability",
                row.case, row.check, row.status
            );
            if row.status == "PASS" {
                assert_eq!(
                    row.source_sha256, frozen_row.source_sha256,
                    "PASS {} :: {} source",
                    row.case, row.check
                );
                assert_eq!(
                    row.oracle_sha256, frozen_row.oracle_sha256,
                    "PASS {} :: {} oracle",
                    row.case, row.check
                );
            }
        }
        assert_eq!(
            receipt.rows.len(),
            frozen.rows.len(),
            "the replay did not judge every frozen corpus row"
        );
        assert!(
            suite.errors.is_empty(),
            "canonical CL discovery must be clean: {:?}",
            suite.errors
        );
        assert!(
            adapter_errors == 0,
            "no unowned adapter error is admissible: {adapter_errors} row(s); see {}",
            output.display()
        );
        assert!(
            receipt.denominator > 0 && receipt.count_status("PASS") > 0,
            "the replay must really execute required rows"
        );
        if let Err(errors) = receipt.validate() {
            panic!("CL receipt is not trustworthy: {errors:#?}");
        }
    }

    fn sample_cl_row(case: &str, check: &str, status: &str, src: &str, orc: &str) -> crate::ac_gen1_receipt::ClRow {
        crate::ac_gen1_receipt::ClRow {
            case: case.into(),
            case_file: "00_smoke.at".into(),
            case_file_sha256: "f".repeat(64),
            check: check.into(),
            expect: "success".into(),
            status: status.into(),
            owner: String::new(),
            phase: "run".into(),
            code: String::new(),
            gap_family: String::new(),
            gap_code: String::new(),
            channel: "unit".into(),
            source_sha256: src.into(),
            oracle_sha256: orc.into(),
            evidence: Default::default(),
            detail: String::new(),
        }
    }

    #[test]
    fn cl_checkpoint_roundtrip_and_latest_wins() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gen3-cl-checkpoint.jsonl");
        let suite_hash = "a".repeat(64);
        let src = "b".repeat(64);
        let orc = "c".repeat(64);

        let fail_row = sample_cl_row("case_1", "run", "FAIL", &src, &orc);
        let pass_row = sample_cl_row("case_1", "run", "PASS", &src, &orc);
        let other_suite_row = sample_cl_row("case_2", "run", "PASS", &src, &orc);

        append_cl_checkpoint(&path, &suite_hash, &fail_row).unwrap();
        append_cl_checkpoint(&path, &suite_hash, &pass_row).unwrap();
        append_cl_checkpoint(&path, &"d".repeat(64), &other_suite_row).unwrap();
        // Simulate a truncated trailing line from an interrupted run.
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(f, "{{\"truncated\": ").unwrap();

        let loaded = load_cl_checkpoint(&path, &suite_hash);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[&("case_1".into(), "run".into())].status, "PASS");
    }

    #[test]
    fn cl_checkpoint_reuse_checks_status_hashes_and_start_case() {
        let src = "b".repeat(64);
        let orc = "c".repeat(64);
        let pass = sample_cl_row("case_1", "run", "PASS", &src, &orc);
        let fail = sample_cl_row("case_2", "run", "FAIL", &src, &orc);
        let gap = sample_cl_row("case_3", "run", "named_gap", &src, &orc);
        let skip = sample_cl_row("case_4", "run", "declared_skip", "", "");

        assert!(can_reuse_checkpoint_row(&pass, false, &src, &orc));
        assert!(!can_reuse_checkpoint_row(&pass, true, &src, &orc));
        assert!(!can_reuse_checkpoint_row(&pass, false, &"e".repeat(64), &orc));
        assert!(!can_reuse_checkpoint_row(&pass, false, &src, &"f".repeat(64)));
        assert!(!can_reuse_checkpoint_row(&fail, false, &src, &orc));
        assert!(!can_reuse_checkpoint_row(&gap, false, &src, &orc));
        assert!(can_reuse_checkpoint_row(&skip, false, "", ""));
    }

    #[test]
    fn cl_resumed_runs_never_overwrite_clean_receipt_names() {
        assert_eq!(
            cl_receipt_output_names("gen3", 0),
            ("gen3-cl-rows.jsonl".into(), "gen3-cl-receipt.json".into())
        );
        assert_eq!(
            cl_receipt_output_names("gen3", 5),
            (
                "gen3-cl-rows-resumed.jsonl".into(),
                "gen3-cl-receipt-resumed.json".into()
            )
        );
    }
}
