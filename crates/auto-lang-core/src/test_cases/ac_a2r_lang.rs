//! PLAN-1115 `ac-a2r/hir-language-run-v1` recipe adapter (probe/run seam):
//! the ordinary language case source runs through the REAL A2R chain —
//! language front door (instance + CT hooks) → unified language-channel
//! lowering → fileset → REAL rustc → contained execution — produced by the
//! PREBUILT `a2x-worker` tool (one spawn, exactly like the 892 emit
//! adapter's tool discipline; rustc runs INSIDE the worker under its
//! frozen deadlines). Judged entirely PARENT-SIDE against the corpus
//! row's own oracle (exit/stdout/stderr; the A2R observation protocol
//! prints exactly one `value:<n>`/`trap:<Name>` line on stdout).
//!
//! Negative rows (frontend rejections) surface from the worker as the
//! structured `a2x.source-diagnostic/1` envelope; this adapter compares
//! the primary cause's stage/code against the row's expectation.

use std::path::{Path, PathBuf};
use std::time::Instant;

use auto_test_case::contract::{CheckSpec, Completion, MessageMatcher};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};

use super::avm::Verdict;
use auto_test_case::report::Status;

/// The ordinary-language RUN recipe (distinct identity from the emit and
/// certify lanes; narrow-channel doctrine).
pub const A2R_LANG_RUN_RECIPE: &str = "ac-a2r/hir-language-run-v1";
/// The admission capability the corpus language rows carry.
pub const LANG_CAP: &str = "ac.source.language.av/v1";

fn fail(detail: String) -> Verdict {
    Verdict {
        status: Status::Error,
        mismatches: vec![],
        detail: Some(detail),
        artifacts: vec![],
        native: None,
    }
}

/// The corpus vocabulary for a failed worker run: `(stage, code)` in the
/// contract's stage names (`Stage::as_str`), so a negative row can assert
/// exactly which pipeline boundary refused the source.
fn backend_outcome(stage_tag: &str, detail: &str) -> (&'static str, String) {
    match stage_tag {
        "lowering" => (
            "backend",
            first_code(detail).unwrap_or_else(|| "a2x.lowering".to_string()),
        ),
        "compile" => ("backend", "a2x.generated-rust".to_string()),
        "link" => ("link", "a2x.link".to_string()),
        "run" => ("run", "a2x.program-exit".to_string()),
        "frontend" => (
            "verify",
            first_code(detail).unwrap_or_else(|| "a2x.frontend".to_string()),
        ),
        _ => ("backend", "a2x.tool".to_string()),
    }
}

/// The first `a2x.<dotted-code>` token in a worker detail string
/// (`lowering: a2x.unsupported-expr: …` → `a2x.unsupported-expr`).
fn first_code(detail: &str) -> Option<String> {
    let start = detail.find("a2x.")?;
    let rest = &detail[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    let code = rest[..end].trim_end_matches('.');
    if code.len() > "a2x.".len() {
        Some(code.to_string())
    } else {
        None
    }
}

/// PLAN-1168 T-02: translate the worker's frontend cause stages onto the
/// corpus diagnostic vocabulary. The checked frontend names its boundaries
/// `text` / `bind` / `type` / `verify`; the corpus rows (shared with AV) say
/// `parse` / `resolve` / `typecheck` / `verify`. Backend/link/run stages are
/// already in the corpus vocabulary.
fn corpus_stage(stage: &str) -> &str {
    match stage {
        "text" => "parse",
        "bind" => "resolve",
        "type" => "typecheck",
        other => other,
    }
}

/// Which stage a failed worker run failed at, when the worker did not tag it
/// itself (older worker binaries). The detail prefixes are the worker's own
/// stable failure strings.
fn classify_worker_failure(detail: &str) -> &'static str {
    if detail.contains("linking with") || detail.contains("LNK1104") || detail.contains("LINK :") {
        return "link";
    }
    if detail.contains("could not write output") || detail.contains("permission denied") {
        return "tool";
    }
    if detail.starts_with("main.rs compile failed") || detail.contains("compile failed") {
        return "compile";
    }
    if detail.starts_with("lowering:") || detail.starts_with("view admission:") {
        return "lowering";
    }
    if detail.starts_with("frontend diagnostics") {
        return "frontend";
    }
    if detail.contains("exit non-zero") {
        return "run";
    }
    if detail.starts_with("spawn")
        || detail.starts_with("deadline")
        || detail.starts_with("containment")
        || detail.starts_with("create out_dir")
        || detail.starts_with("write ")
    {
        return "tool";
    }
    "tool"
}

/// Keep a first failing stage readable in the report without pasting the
/// whole rustc transcript into every row.
fn truncate_detail(detail: &str) -> String {
    const CAP: usize = 600;
    let flat = detail.replace('\n', " / ");
    if flat.chars().count() <= CAP {
        return flat;
    }
    let mut out: String = flat.chars().take(CAP).collect();
    out.push_str(" …");
    out
}

/// PLAN-1168 T-04: module-scope globals and `use` module graphs need the
/// PACKAGE front door (the binder's global graph + init chain). The case's
/// fixture modules (the `#### <file>.at` sections) ride the request as
/// additional package modules. Each fixture's PACKAGE comes from the
/// sources' own `use` lines: `use <pkg>.<module>.<item>` (or
/// `use <pkg>.<module>: ...`) names a foreign package; `use <module>.<item>`
/// stays in the entry package; a `dir/<module>.at` fixture belongs to the
/// package named by its directory when an import agrees.
///
/// PLAN-1169: shared verbatim by the A2PY language lane — both lanes hand
/// the worker the SAME closure for the same row.
pub(super) fn package_closure(
    case: &ResolvedCase,
    caps: &[String],
    request: &mut serde_json::Value,
) {
    let sources: Vec<(String, String)> = case
        .files
        .iter()
        .map(|f| {
            (
                f.virtual_path.clone(),
                String::from_utf8_lossy(&f.bytes).to_string(),
            )
        })
        .collect();
    let mut uses: Vec<(String, String)> = Vec::new();
    for (_, text) in &sources {
        for line in text.lines() {
            let trimmed = line.trim_start();
            // a re-export is a `pub use` line — the package naming must see it
            let trimmed = trimmed.strip_prefix("pub ").unwrap_or(trimmed);
            let Some(rest) = trimmed.strip_prefix("use ") else {
                continue;
            };
            let (path_part, has_colon) = match rest.split_once(':') {
                Some((path, _)) => (path.trim(), true),
                None => (rest.split_whitespace().next().unwrap_or(""), false),
            };
            let segs: Vec<&str> = path_part.split('.').filter(|s| !s.is_empty()).collect();
            let pkg_module = if segs.len() >= 3 {
                Some((segs[0], segs[1]))
            } else if segs.len() == 2 && has_colon {
                Some((segs[0], segs[1]))
            } else if segs.len() == 2 {
                Some(("", segs[0]))
            } else {
                None
            };
            if let Some((pkg, module)) = pkg_module {
                uses.push((pkg.to_string(), module.to_string()));
            }
        }
    }
    let extra_files: Vec<serde_json::Value> = case
        .files
        .iter()
        .filter(|f| f.virtual_path != case.entry_path)
        .map(|f| {
            let path = std::path::Path::new(&f.virtual_path);
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let dir = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str());
            let mut package: Option<String> = None;
            if let Some(dir) = dir {
                if uses
                    .iter()
                    .any(|(pkg, module)| pkg == dir && module == stem)
                {
                    package = Some(dir.to_string());
                }
            }
            if package.is_none() {
                let candidates: std::collections::BTreeSet<&str> = uses
                    .iter()
                    .filter(|(_, module)| module == stem)
                    .map(|(pkg, _)| pkg.as_str())
                    .collect();
                if candidates.len() == 1 {
                    let only = *candidates.iter().next().unwrap();
                    package = Some(if only.is_empty() {
                        "app".to_string()
                    } else {
                        only.to_string()
                    });
                }
            }
            serde_json::json!({
                "path": f.virtual_path,
                "text": String::from_utf8_lossy(&f.bytes).to_string(),
                "package": package.unwrap_or_else(|| "app".to_string()),
            })
        })
        .collect();
    if !extra_files.is_empty() {
        request["files"] = extra_files.into();
    }
    if caps.iter().any(|c| c == "ac.source.modules.packages/v1") || request.get("files").is_some() {
        request["package"] = "app".into();
    }
}

/// PLAN-1115: run one language case through the prebuilt a2x worker's
/// `run-language` op and judge the observation parent-side.
pub fn run_language_check(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    _project_dir: &Path,
    artifact_dir: &Path,
    run_dir: &Path,
) -> Result<Verdict, String> {
    let started = Instant::now();
    // single-file program sources only on this lane (multi-module rows
    // ride the package seam later). PLAN-1168 T-02: BOTH ordinary source
    // dialects are accepted — the `.at` program form and the `.as` script
    // form (the corpus labels program-mode sources written with the script
    // dialect `auto-script`); the entry contract (`fn main`) is enforced by
    // the worker's own entry lookup, so a script-top source still gets its
    // named rejection instead of a harness-side skip.
    if !matches!(
        case.spec.source.syntax,
        auto_test_case::contract::Syntax::Auto | auto_test_case::contract::Syntax::AutoScript
    ) {
        return Ok(fail(format!(
            "{} does not accept syntax {:?}",
            A2R_LANG_RUN_RECIPE,
            case.spec.source.syntax.as_str()
        )));
    }
    let worker = super::ac_a2r_hir::worker_binary()?;
    std::fs::create_dir_all(run_dir).map_err(|e| format!("run dir: {e}"))?;
    let source_text = case
        .files
        .iter()
        .find(|f| f.virtual_path == case.entry_path)
        .map(|f| String::from_utf8_lossy(&f.bytes).to_string())
        .ok_or_else(|| format!("entry file {:?} missing", case.entry_path))?;
    // PLAN-1168 T-03: the source FILE NAME carries the dialect — `.as`
    // sources compile in script mode (script-error semantics, the AV lane's
    // own contract), `.at` sources in program mode.
    let file_name = case
        .entry_path
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty() && !n.contains('\\'))
        .unwrap_or("main.at");
    let source_path: PathBuf = run_dir.join(file_name);
    std::fs::write(&source_path, &source_text).map_err(|e| format!("materialize source: {e}"))?;

    let caps: Vec<String> = std::iter::once(LANG_CAP.to_string())
        .chain(
            check
                .options
                .probe_a2x_hir
                .as_ref()
                .map(|a| a.caps.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|c| c != LANG_CAP),
        )
        .collect();
    let request = serde_json::json!({
        "op": "run-language",
        "recipe": A2R_LANG_RUN_RECIPE,
        "source_path": source_path,
        "out_dir": run_dir,
        "profile": "language",
        "entry": "main",
        "caps": caps,
        "nonce": "0".repeat(64),
    });
    let mut request = request;
    // PLAN-1168 T-04: module-scope globals and `use` module graphs need the
    // PACKAGE front door (the binder's global graph + init chain). The case's
    // fixture modules (the `#### <file>.at` sections) ride the request as
    // additional package modules. Each fixture's PACKAGE comes from the
    // sources' own `use` lines: `use <pkg>.<module>.<item>` (or
    // `use <pkg>.<module>: ...`) names a foreign package; `use <module>.<item>`
    // stays in the entry package; a `dir/<module>.at` fixture belongs to the
    // package named by its directory when an import agrees.
    // PLAN-1168 T-04/T-05 and PLAN-1169: the package closure rides the
    // request (module graphs, module-scope globals, package CT demands).
    package_closure(case, &caps, &mut request);
    // PLAN-1168 T-05: a row that declares a prepared foreign provider binds
    // the SAME closure the AV language-source recipe binds; the harness
    // forwards its root through `ACE_AV_PROVIDER_ROOT`.
    if let Some(foreign) = check
        .options
        .probe_a2x_hir
        .as_ref()
        .and_then(|a| a.foreign.as_ref())
    {
        let root = std::env::var("ACE_AV_PROVIDER_ROOT").map_err(|_| {
            "the row declares a foreign provider but ACE_AV_PROVIDER_ROOT is not set (run the provider prepare lane)"
                .to_string()
        })?;
        request["foreign"] = serde_json::json!({
            "kind": foreign.kind,
            "provider": foreign.provider,
            "artifact_root": root,
        });
    }
    let request_json = serde_json::to_string(&request).map_err(|e| e.to_string())?;
    let _ = artifact_dir;

    let output = std::process::Command::new(&worker)
        .arg(&request_json)
        .output()
        .map_err(|e| format!("spawn a2x worker: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr_text = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        // The worker failed: either a structured frontend rejection (the
        // corpus negative rows) or a staged failure (lowering / generated
        // Rust compile / link / run / tooling).
        //
        // PLAN-1145 T-02: the envelope is nested under `diagnostics`
        // (`a2x-worker::fail_source_diagnostics`); the original reader
        // looked for `schema`/`causes` at the TOP level, so every
        // expected-rejection row would have been reported as an
        // un-attributable ERROR. Accept the nested shape (and the flat one
        // for older workers).
        let parsed = serde_json::from_str::<serde_json::Value>(stdout.trim()).ok();
        if let Some(v) = parsed.as_ref() {
            let diag = if v["diagnostics"]["schema"] == "a2x.source-diagnostic/1" {
                Some(&v["diagnostics"])
            } else if v["schema"] == "a2x.source-diagnostic/1" {
                Some(v)
            } else {
                None
            };
            if let Some(diag) = diag {
                let cause = &diag["causes"][diag["primary"].as_u64().unwrap_or(0) as usize];
                let stage = corpus_stage(cause["stage"].as_str().unwrap_or(""));
                let code = cause["code"].as_str().unwrap_or("");
                let message = cause["message"].as_str().unwrap_or("");
                if let Completion::Error {
                    stage: want_stage,
                    code: want_code,
                    message: want_message,
                } = oracle.completion.clone()
                {
                    let stage_matches = want_stage.as_str() == stage;
                    let code_matches = match &want_code {
                        Some(want) => want == code,
                        None => true,
                    };
                    let message_matches = match &want_message {
                        None => true,
                        Some(MessageMatcher::Exact(m)) => m == message,
                        Some(MessageMatcher::Contains(m)) => message.contains(m.as_str()),
                    };
                    if stage_matches && code_matches && message_matches {
                        return Ok(Verdict {
                            status: Status::Pass,
                            mismatches: vec![],
                            detail: Some(format!("diagnostic {stage}/{code} as expected")),
                            artifacts: vec![],
                            native: None,
                        });
                    }
                    return Ok(Verdict {
                        status: Status::Fail,
                        mismatches: vec![auto_test_case::compare::Mismatch {
                            observation: "diagnostic".into(),
                            kind: "text",
                            expected: format!(
                                "{}/{}",
                                want_stage.as_str(),
                                want_code.as_deref().unwrap_or("*")
                            ),
                            actual: format!("{stage}/{code}"),
                            first_diff: None,
                        }],
                        detail: None,
                        artifacts: vec![],
                        native: None,
                    });
                }
                // The row expects a run but the frontend refused it: a
                // semantic gap in the lane, never a tool fault.
                return Ok(Verdict {
                    status: Status::Fail,
                    mismatches: vec![auto_test_case::compare::Mismatch {
                        observation: "diagnostic".into(),
                        kind: "text",
                        expected: "a run (value/trap on stdout)".into(),
                        actual: format!("{stage}/{code}: {message}"),
                        first_diff: None,
                    }],
                    detail: None,
                    artifacts: vec![],
                    native: None,
                });
            }
        }
        // PLAN-1145 AC-02: attribute the failing stage instead of collapsing
        // every failure into one string. The worker tags the stage it failed
        // at; older workers are classified from the detail prefix.
        let detail = parsed
            .as_ref()
            .and_then(|v| v["detail"].as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| format!("{}{}", stdout.trim(), stderr_text.trim()));
        let stage = parsed
            .as_ref()
            .and_then(|v| v["stage"].as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| classify_worker_failure(&detail).to_string());
        let pass_through = format!(
            "stage={stage}: a2x worker exit {:?}: {}",
            output.status.code(),
            truncate_detail(&detail)
        );
        // `link` / `tool` are environment faults; the row under test never
        // got to run. Everything else (lowering refusal, invalid generated
        // Rust, a non-zero program) IS the observable semantic outcome and
        // is judged as such.
        let environment = matches!(stage.as_str(), "link" | "tool");
        if environment {
            return Ok(fail(pass_through));
        }
        // PLAN-1145 T-02: attribute the backend/link/run stage as a
        // STRUCTURED completion so corpus negative rows can assert it
        // (`stage: backend` / `code: a2x.unsupported-expr`).
        let (obs_stage, obs_code) = backend_outcome(&stage, &detail);
        if let Completion::Error {
            stage: want_stage,
            code: want_code,
            message: want_message,
        } = oracle.completion.clone()
        {
            let stage_matches = want_stage.as_str() == obs_stage;
            let code_matches = match &want_code {
                Some(want) => want.as_str() == obs_code,
                None => true,
            };
            let message_matches = match &want_message {
                None => true,
                Some(MessageMatcher::Exact(m)) => detail.contains(m.as_str()),
                Some(MessageMatcher::Contains(m)) => detail.contains(m.as_str()),
            };
            if stage_matches && code_matches && message_matches {
                return Ok(Verdict {
                    status: Status::Pass,
                    mismatches: vec![],
                    detail: Some(format!("{obs_stage}/{obs_code} as expected")),
                    artifacts: vec![],
                    native: None,
                });
            }
            return Ok(Verdict {
                status: Status::Fail,
                mismatches: vec![auto_test_case::compare::Mismatch {
                    observation: "stage".into(),
                    kind: "text",
                    expected: format!(
                        "{}/{}",
                        want_stage.as_str(),
                        want_code.as_deref().unwrap_or("*")
                    ),
                    actual: format!("{obs_stage}/{obs_code}"),
                    first_diff: None,
                }],
                detail: Some(pass_through),
                artifacts: vec![],
                native: None,
            });
        }
        return Ok(Verdict {
            status: Status::Fail,
            mismatches: vec![auto_test_case::compare::Mismatch {
                observation: "stage".into(),
                kind: "text",
                expected: "run (value/trap on stdout)".into(),
                actual: format!("{obs_stage}/{obs_code}"),
                first_diff: None,
            }],
            detail: Some(pass_through),
            artifacts: vec![],
            native: None,
        });
    }
    let resp: serde_json::Value =
        serde_json::from_str(stdout.trim()).map_err(|e| format!("worker response json: {e}"))?;
    // the worker trims the observed streams; the corpus rows' stdout
    // convention carries the trailing newline — restore it for judging.
    let got_stdout_raw = resp["stdout"].as_str().unwrap_or("");
    let got_stdout = if got_stdout_raw.is_empty() {
        got_stdout_raw.to_string()
    } else {
        format!(
            "{got_stdout_raw}
"
        )
    };
    let got_stderr = resp["stderr"].as_str().unwrap_or("");
    let mut mismatches: Vec<auto_test_case::compare::Mismatch> = Vec::new();
    match oracle.completion {
        Completion::Success => {
            if resp["status"] != "ok" {
                mismatches.push(auto_test_case::compare::Mismatch {
                    observation: "worker".into(),
                    kind: "text",
                    expected: "ok".into(),
                    actual: resp["status"].to_string(),
                    first_diff: None,
                });
            }
            if let Some(want) = oracle.exit {
                // the language wrapper exits 0 on observed outcomes
                if want != 0 {
                    mismatches.push(auto_test_case::compare::Mismatch {
                        observation: "exit".into(),
                        kind: "text",
                        expected: want.to_string(),
                        actual: "0 (value/trap on stdout)".into(),
                        first_diff: None,
                    });
                }
            }
            if let Some(expect) = &oracle.stdout {
                if let Some(bad) =
                    auto_test_case::compare::compare_text_exact(&expect.text, &got_stdout, "stdout")
                {
                    mismatches.push(bad);
                }
            } else if !got_stdout.trim().is_empty() {
                mismatches.push(auto_test_case::compare::Mismatch {
                    observation: "stdout".into(),
                    kind: "text",
                    expected: String::new(),
                    actual: got_stdout.to_string(),
                    first_diff: None,
                });
            }
            if let Some(expect) = &oracle.stderr {
                // PLAN-1168 T-03: the worker trims the observed stderr (the
                // same discipline as stdout); a trailing newline is framing,
                // not an observable line, so compare the trimmed texts.
                if let Some(bad) = auto_test_case::compare::compare_text_exact(
                    expect.text.trim_end(),
                    got_stderr.trim_end(),
                    "stderr",
                ) {
                    mismatches.push(bad);
                }
            } else if !got_stderr.trim().is_empty() {
                mismatches.push(auto_test_case::compare::Mismatch {
                    observation: "stderr".into(),
                    kind: "text",
                    expected: String::new(),
                    actual: got_stderr.to_string(),
                    first_diff: None,
                });
            }
        }
        Completion::Error { .. } => {
            mismatches.push(auto_test_case::compare::Mismatch {
                observation: "diagnostic".into(),
                kind: "text",
                expected: "a structured rejection".into(),
                actual: got_stdout.to_string(),
                first_diff: None,
            });
        }
    }
    let _ = started.elapsed();
    Ok(Verdict {
        status: if mismatches.is_empty() {
            Status::Pass
        } else {
            Status::Fail
        },
        mismatches,
        detail: None,
        artifacts: vec![],
        native: None,
    })
}
