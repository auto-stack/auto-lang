//! PLAN-1169 `ac-a2py/hir-language-run-v1` recipe adapter (probe/run seam):
//! the ordinary language case source runs through the REAL A2PY chain —
//! language front door (the A2R lane's own admission: instances, CT hooks,
//! package modules, prepared foreign providers) → checked HIR → Python
//! target provider → fileset → REAL CPython — produced by the PREBUILT
//! `a2x-worker` tool (one spawn; the interpreter runs INSIDE the worker
//! under its frozen deadline). Judged entirely PARENT-SIDE against the
//! corpus row's own oracle (exit/stdout/stderr; the Python runtime prints
//! exactly one `value:<n>` / `trap:<Name>` line on stdout, the A2R lane's
//! observation protocol).
//!
//! Negative rows (frontend rejections) surface from the worker as the
//! structured `a2x.source-diagnostic/1` envelope; this adapter compares the
//! primary cause's stage/code against the row's expectation.

use std::path::{Path, PathBuf};
use std::time::Instant;

use auto_test_case::compare::Mismatch;
use auto_test_case::contract::{CheckSpec, Completion, MessageMatcher, Syntax};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};

use super::a2x_exchange::A2XExchangePolicy;
use super::ac_a2c_hir::{worker_binary, A2X_WORKER_PROTOCOL, A2X_WORKER_SHA_ENV};
use super::avm::Verdict;
use auto_test_case::report::Status;
use auto_test_case::sha256::{hex, sha256};

/// The ordinary-language PYTHON RUN recipe (distinct identity from the
/// emit lanes and from the python-script stdlib run; narrow-channel
/// doctrine).
pub const A2PY_LANG_RUN_RECIPE: &str = "ac-a2py/hir-language-run-v1";
/// The admission capability the corpus language rows carry.
pub const LANG_CAP: &str = "ac.source.language.av/v1";
/// The worker op that serves this recipe.
const OP: &str = "run-py";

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
/// contract's stage names, so a negative row can assert exactly which
/// pipeline boundary refused the source (the A2R lane's own table).
fn backend_outcome(stage_tag: &str, detail: &str) -> (&'static str, String) {
    match stage_tag {
        "lowering" => (
            "backend",
            first_code(detail).unwrap_or_else(|| "a2x.lowering".to_string()),
        ),
        "run" => ("run", "a2x.program-exit".to_string()),
        "frontend" => (
            "verify",
            first_code(detail).unwrap_or_else(|| "a2x.frontend".to_string()),
        ),
        _ => ("backend", "a2x.tool".to_string()),
    }
}

/// The first `a2x.<dotted-code>` token in a worker detail string.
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

/// Translate the worker's frontend cause stages onto the corpus diagnostic
/// vocabulary (the A2R lane's own mapping): the checked frontend names its
/// boundaries `text` / `bind` / `type` / `verify`; the corpus rows say
/// `parse` / `resolve` / `typecheck` / `verify`.
pub(super) fn corpus_stage(stage: &str) -> &str {
    match stage {
        "text" => "parse",
        "bind" => "resolve",
        "type" => "typecheck",
        other => other,
    }
}

/// Which stage a failed worker run failed at, when the worker did not tag it
/// itself. The detail prefixes are the worker's own stable failure strings.
fn classify_worker_failure(detail: &str) -> &'static str {
    if detail.contains("could not write output") || detail.contains("permission denied") {
        return "tool";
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
    if detail.starts_with("python.")
        || detail.starts_with("spawn")
        || detail.starts_with("deadline")
        || detail.starts_with("containment")
        || detail.starts_with("create out_dir")
        || detail.starts_with("write ")
        || detail.starts_with("a2py.import-fixture")
    {
        return "tool";
    }
    "tool"
}

/// Keep a first failing stage readable in the report without pasting the
/// whole transcript into every row.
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

fn diagnostic_mismatch(expected: String, actual: String, detail: Option<String>) -> Verdict {
    Verdict {
        status: Status::Fail,
        mismatches: vec![Mismatch {
            observation: "diagnostic".into(),
            kind: "text".into(),
            expected,
            actual,
            first_diff: None,
        }],
        detail,
        artifacts: vec![],
        native: None,
    }
}

/// Judge a structured frontend rejection (`Completion::Error` rows) or
/// report the lane gap when the row expected a run.
pub(super) fn judge_frontend_rejection(
    oracle: &ResolvedOracle,
    stage: &str,
    code: &str,
    message: &str,
) -> Verdict {
    let (want_stage, want_code, want_message) = match oracle.completion.clone() {
        Completion::Error {
            stage,
            code,
            message,
        } => (stage, code, message),
        _ => {
            return diagnostic_mismatch(
                "a run (value/trap on stdout)".into(),
                format!("{stage}/{code}: {message}"),
                None,
            );
        }
    };
    let stage_matches = want_stage.as_str() == stage;
    let code_matches = want_code.as_deref().is_none_or(|want| want == code);
    let message_matches = match &want_message {
        None => true,
        Some(MessageMatcher::Exact(m)) => m == message,
        Some(MessageMatcher::Contains(m)) => message.contains(m.as_str()),
    };
    if stage_matches && code_matches && message_matches {
        return Verdict {
            status: Status::Pass,
            mismatches: vec![],
            detail: Some(format!("diagnostic {stage}/{code} as expected")),
            artifacts: vec![],
            native: None,
        };
    }
    diagnostic_mismatch(
        format!(
            "{}/{}",
            want_stage.as_str(),
            want_code.as_deref().unwrap_or("*")
        ),
        format!("{stage}/{code}"),
        None,
    )
}

/// PLAN-1169: run one language case through the prebuilt a2x worker's
/// `run-py` op (language profile) and judge the observation parent-side.
pub fn run_language_check(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    _project_dir: &Path,
    _artifact_dir: &Path,
    run_dir: &Path,
) -> Result<Verdict, String> {
    let started = Instant::now();
    // PLAN-1169 T-03: BOTH ordinary source dialects ride this lane, exactly
    // as on the A2R language lane — the `.at` program form and the `.as`
    // script form (program-mode sources written with the script dialect).
    // The source FILE NAME carries the dialect through the worker's front
    // door; the entry contract (`fn main`) is the worker's own admission, so
    // a script-top source still gets its named rejection, never a
    // harness-side guess. Top-level script programs keep their own Python
    // lane (`hir-stdlib-run-v1`, profile `python-script`).
    if !matches!(
        case.spec.source.syntax,
        Syntax::Auto | Syntax::AutoScript
    ) {
        return Ok(fail(format!(
            "{} does not accept syntax {:?} (use ac-a2py/hir-stdlib-run-v1 with the python-script profile for top-level script programs)",
            A2PY_LANG_RUN_RECIPE,
            case.spec.source.syntax.as_str()
        )));
    }
    let binding = check
        .options
        .probe_a2x_hir
        .as_ref()
        .ok_or("probe check without an a2x_hir binding (contract violation)")?;
    let worker = worker_binary()?;
    std::fs::create_dir_all(run_dir).map_err(|e| format!("run dir: {e}"))?;
    let source_text = case
        .files
        .iter()
        .find(|f| f.virtual_path == case.entry_path)
        .map(|f| String::from_utf8_lossy(&f.bytes).to_string())
        .ok_or_else(|| format!("entry file {:?} missing", case.entry_path))?;
    // The source FILE NAME carries the identity the diagnostics envelope
    // reports back (the A2R lane's own discipline).
    let file_name = case
        .entry_path
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty() && !n.contains('\\'))
        .unwrap_or("main.at");
    let source_path: PathBuf = run_dir.join(file_name);
    std::fs::write(&source_path, &source_text).map_err(|e| format!("materialize source: {e}"))?;

    let caps: Vec<String> = std::iter::once(LANG_CAP.to_string())
        .chain(binding.caps.iter().filter(|c| *c != LANG_CAP).cloned())
        .collect();
    let out_dir = run_dir.join("py-out");
    let _ = std::fs::remove_dir_all(&out_dir);
    let nonce = hex(&sha256(
        format!(
            "{}|{}|a2x-hir-py-lang",
            std::process::id(),
            started.elapsed().as_nanos()
        )
        .as_bytes(),
    ));
    let mut request = serde_json::json!({
        "op": OP,
        "recipe": A2PY_LANG_RUN_RECIPE,
        "source_path": source_path,
        "logical_path": case.entry_path,
        "out_dir": out_dir,
        "profile": "language",
        "entry": binding.entry,
        "caps": caps,
        "nonce": nonce,
    });
    // The SAME package closure and prepared foreign binding the A2R lane
    // forwards (module graphs, module-scope globals, provider roots).
    super::ac_a2r_lang::package_closure(case, &caps, &mut request);
    if let Some(foreign) = binding.foreign.as_ref() {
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
    // A declared import fixture rides the request exactly as on the
    // python-script lane (the admitted bytes + their hash).
    if let Some(module) = &case.import_module {
        let dir = super::ac_av::materialize_import_fixture(module, run_dir)?;
        request["import_module"] = serde_json::json!({
            "path": module.virtual_path,
            "dir": dir.display().to_string(),
            "sha256": module.sha256,
        });
    }
    let worker_bytes = std::fs::read(&worker).map_err(|e| format!("read worker: {e}"))?;
    let worker_sha = hex(&sha256(&worker_bytes));
    if let Ok(pinned) = std::env::var(A2X_WORKER_SHA_ENV) {
        if !pinned.is_empty() && pinned != worker_sha {
            return Ok(fail(format!(
                "worker content credential mismatch: pinned {pinned} != observed {worker_sha}"
            )));
        }
    }
    let request_text = request.to_string();
    let exchange = super::execution_trace::WorkerExchange::start(
        run_dir,
        A2X_WORKER_PROTOCOL,
        A2PY_LANG_RUN_RECIPE,
        &worker_sha,
        request_text.as_bytes(),
    )?;
    let policy = A2XExchangePolicy::run_py();
    let (out, _exchange_ms) =
        match super::a2x_exchange::exchange_observed(&worker, &request_text, policy) {
            Ok(out) => out,
            Err(e) => {
                if let Some(exchange) = exchange {
                    let _ = exchange.finish(&[], &[], None, Some(&e.0));
                }
                return Ok(fail(e.0));
            }
        };
    if let Some(exchange) = exchange {
        exchange.finish(&out.stdout, &out.stderr, Some(0), None)?;
    }
    if out.exit_kind != auto_tool_execution::ExitKind::Success {
        // The worker refused: a structured frontend rejection (the corpus
        // negative rows) or a staged failure (lowering / tooling).
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr_text = String::from_utf8_lossy(&out.stderr).to_string();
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
                return Ok(judge_frontend_rejection(oracle, stage, code, message));
            }
        }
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
            out.exit_kind,
            truncate_detail(&detail)
        );
        // `tool` is an environment fault; the row under test never got to
        // run. Everything else (a lowering refusal, a non-zero program) IS
        // the observable semantic outcome and is judged as such.
        let environment = stage == "tool";
        if environment {
            return Ok(fail(pass_through));
        }
        let (obs_stage, obs_code) = backend_outcome(&stage, &detail);
        return Ok(judge_backend_outcome(
            oracle,
            obs_stage,
            &obs_code,
            &pass_through,
        ));
    }
    let resp: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("worker response not json: {e}"))?;
    if resp["status"] != "ok" {
        return Ok(fail(format!(
            "worker controlled failure: {}",
            resp["detail"]
        )));
    }
    // PLAN-1169: the Python process's own non-zero exit is the lane's
    // `run` / `a2x.program-exit` outcome (the Rust lane's "exit non-zero"
    // row, carried in the response instead of a worker refusal). The
    // captured streams ride the detail so a `message-contains` row can
    // assert the CAUSE (the scheduler's named failure message).
    if let Some(code) = resp["exit_code"].as_i64().filter(|c| *c != 0) {
        let pass_through = format!(
            "stage=run: python exit {code}: stdout={:?} stderr={:?}",
            truncate_detail(resp["stdout"].as_str().unwrap_or("")),
            truncate_detail(resp["stderr"].as_str().unwrap_or(""))
        );
        return Ok(judge_backend_outcome(
            oracle,
            "run",
            "a2x.program-exit",
            &pass_through,
        ));
    }
    if resp["protocol"].as_str() != Some(A2X_WORKER_PROTOCOL)
        || resp["recipe"].as_str() != Some(A2PY_LANG_RUN_RECIPE)
    {
        return Ok(fail(format!(
            "worker identity mismatch: protocol={:?} recipe={:?}",
            resp["protocol"], resp["recipe"]
        )));
    }
    // The execution recipe MUST have run real Python: emit-only, a legacy
    // emitter or a VM fallback never pass.
    if resp["mode"].as_str() != Some(OP)
        || resp["target"].as_str() != Some("python")
        || resp["execution_claimed"].as_bool() != Some(true)
        || resp["spawned_python"].as_i64() != Some(1)
        || resp["spawned_rustc"].as_i64() != Some(0)
    {
        return Ok(fail(
            "execution recipe requires real Python execution (`mode=run-py`, `execution_claimed=true`, `spawned_python=1`); emit-only cannot pass"
                .into(),
        ));
    }
    let py = &resp["python_identity"];
    let has_identity = py["exe"].as_str().is_some_and(|s| !s.is_empty())
        && py["version"].as_str().is_some_and(|s| !s.is_empty())
        && py["version_sha256"].as_str().is_some_and(|s| s.len() == 64)
        && py["os"].as_str().is_some_and(|s| !s.is_empty());
    if !has_identity {
        return Ok(fail(
            "execution response missing complete `python_identity`".into(),
        ));
    }
    if resp["logical_path"].as_str() != Some(case.entry_path.as_str())
        || resp["source_sha256"] != hex(&sha256(source_text.as_bytes()))
    {
        return Err("a2py.language: worker source identity mismatch".into());
    }
    super::ac_a2py_hir::validate_run_py_response_domains(&resp)
        .map_err(|reason| format!("a2py.language: {reason}"))?;
    // The Python worker reports the observed streams verbatim (hex-decoded
    // text); the corpus rows' stdout convention carries the trailing
    // newline, which the runtime's own `value:` line already ends with.
    let got_stdout_raw = resp["stdout"].as_str().unwrap_or("");
    let got_stdout = got_stdout_raw.to_string();
    let got_stderr = resp["stderr"].as_str().unwrap_or("");
    let mut mismatches: Vec<Mismatch> = Vec::new();
    match oracle.completion {
        Completion::Success => {
            if let Some(want) = oracle.exit {
                // the Python runtime wrapper exits 0 on observed outcomes
                if want != 0 {
                    mismatches.push(Mismatch {
                        observation: "exit".into(),
                        kind: "text".into(),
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
                mismatches.push(Mismatch {
                    observation: "stdout".into(),
                    kind: "text".into(),
                    expected: String::new(),
                    actual: got_stdout.to_string(),
                    first_diff: None,
                });
            }
            if let Some(expect) = &oracle.stderr {
                // a trailing newline is framing, not an observable line
                if let Some(bad) = auto_test_case::compare::compare_text_exact(
                    expect.text.trim_end(),
                    got_stderr.trim_end(),
                    "stderr",
                ) {
                    mismatches.push(bad);
                }
            } else if !got_stderr.trim().is_empty() {
                mismatches.push(Mismatch {
                    observation: "stderr".into(),
                    kind: "text".into(),
                    expected: String::new(),
                    actual: got_stderr.to_string(),
                    first_diff: None,
                });
            }
        }
        Completion::Error { .. } => {
            mismatches.push(Mismatch {
                observation: "diagnostic".into(),
                kind: "text".into(),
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
        detail: Some(format!(
            "{A2PY_LANG_RUN_RECIPE} verified via worker {worker_sha} (python {})",
            py["version"].as_str().unwrap_or("?")
        )),
        artifacts: vec![],
        native: None,
    })
}

/// Attribute the backend/run stage as a STRUCTURED completion so corpus
/// negative rows can assert it (`stage: backend` / `code: a2x.…`).
fn judge_backend_outcome(
    oracle: &ResolvedOracle,
    obs_stage: &str,
    obs_code: &str,
    pass_through: &str,
) -> Verdict {
    let (want_stage, want_code, want_message) = match oracle.completion.clone() {
        Completion::Error {
            stage,
            code,
            message,
        } => (stage, code, message),
        _ => {
            return diagnostic_mismatch(
                "run (value/trap on stdout)".into(),
                format!("{obs_stage}/{obs_code}"),
                Some(pass_through.to_string()),
            );
        }
    };
    let stage_matches = want_stage.as_str() == obs_stage;
    let code_matches = want_code.as_deref().is_none_or(|want| want == obs_code);
    let message_matches = match &want_message {
        None => true,
        Some(MessageMatcher::Exact(m)) | Some(MessageMatcher::Contains(m)) => {
            pass_through.contains(m.as_str())
        }
    };
    if stage_matches && code_matches && message_matches {
        return Verdict {
            status: Status::Pass,
            mismatches: vec![],
            detail: Some(format!("{obs_stage}/{obs_code} as expected")),
            artifacts: vec![],
            native: None,
        };
    }
    diagnostic_mismatch(
        format!(
            "{}/{}",
            want_stage.as_str(),
            want_code.as_deref().unwrap_or("*")
        ),
        format!("{obs_stage}/{obs_code}"),
        Some(pass_through.to_string()),
    )
}
