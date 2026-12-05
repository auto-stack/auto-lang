//! PLAN-1042 `ac-a2py/*` recipe adapter (`probe/run` seam):
//! bridges the checked HIR -> `ace-a2x-python` (`daily-emit-py` / `run-py` ops on
//! the prebuilt `a2x-worker`) into `auto-lang-core::test_cases` and `auto-test-case`.
//!
//! Admission & trust rules enforced parent-side:
//! * Emit recipes (`ac-a2py/hir-{scalar,record-text,collections}-emit-v1`) invoke
//!   `daily-emit-py` (`spawned_python == 0`, `execution_claimed == false`) and
//!   byte-compare the emitted files against the golden oracle sidecars.
//! * The execution recipe (`ac-a2py/hir-stdlib-run-v1`) invokes `run-py`,
//!   which MUST spawn real OS Python (`spawned_python == 1`, `execution_claimed == true`,
//!   non-empty `python_identity`), emit via `ace-a2x-python/modules/1`, and return
//!   observed `stdout_hex` / `stderr_hex` / `exit_code` for parent-side comparison.
//! * Missing Python, emit-only impersonation, legacy `PythonTrans`, or AutoVM
//!   fallback NEVER pass: they produce controlled errors/rejections.

use std::path::Path;
use std::time::Instant;

use auto_test_case::compare::{compare_bytes, Mismatch};
use auto_test_case::contract::{CheckSpec, Completion, ProbeStep, Syntax};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};
use auto_test_case::report::{ArtifactRef, Status};
use auto_test_case::sha256::{hex, sha256};

pub use super::ac_a2c_hir::{
    path_domain_problems, worker_binary, A2X_WORKER_PROTOCOL, A2X_WORKER_SHA_ENV,
};
use super::avm::Verdict;

pub const A2PY_HIR_RECIPE: &str = "ac-a2py/hir-scalar-emit-v1";
pub const A2PY_RT_HIR_RECIPE: &str = "ac-a2py/hir-record-text-emit-v1";
pub const A2PY_COLL_HIR_RECIPE: &str = "ac-a2py/hir-collections-emit-v1";
pub const A2PY_STDLIB_RUN_RECIPE: &str = "ac-a2py/hir-stdlib-run-v1";
pub const PY_PRODUCER: &str = "ace-a2x-python/modules/1";

pub fn is_a2py_recipe(recipe: &str) -> bool {
    matches!(
        recipe,
        A2PY_HIR_RECIPE | A2PY_RT_HIR_RECIPE | A2PY_COLL_HIR_RECIPE | A2PY_STDLIB_RUN_RECIPE
    )
}

pub fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err(format!("odd hex length: {}", s.len()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = (bytes[i] as char)
            .to_digit(16)
            .ok_or_else(|| format!("invalid hex char at byte {i}"))?;
        let lo = (bytes[i + 1] as char)
            .to_digit(16)
            .ok_or_else(|| format!("invalid hex char at byte {}", i + 1))?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

/// Parent-side admission verification for Python worker responses.
pub fn validate_worker_response(
    resp: &serde_json::Value,
    recipe: &str,
    disk_manifest_sha: &str,
) -> Result<(), String> {
    if resp["status"] != "ok" {
        return Err(format!("worker controlled failure: {}", resp["detail"]));
    }
    if resp["protocol"].as_str() != Some(A2X_WORKER_PROTOCOL)
        || resp["recipe"].as_str() != Some(recipe)
    {
        return Err(format!(
            "worker identity mismatch: protocol={:?} recipe={:?}",
            resp["protocol"], resp["recipe"]
        ));
    }
    if resp["target"].as_str() != Some("python") || resp["producer"].as_str() != Some(PY_PRODUCER) {
        return Err(format!(
            "python producer mismatch: target={:?} producer={:?}",
            resp["target"], resp["producer"]
        ));
    }
    if resp["manifest_sha256"].as_str() != Some(disk_manifest_sha) {
        return Err("worker manifest hash disagrees with the emitted file".into());
    }
    let is_run = recipe == A2PY_STDLIB_RUN_RECIPE;
    if is_run {
        if resp["mode"].as_str() != Some("run-py")
            || resp["execution_claimed"].as_bool() != Some(true)
            || resp["spawned_python"].as_i64() != Some(1)
        {
            return Err(format!(
                "execution recipe `{recipe}` requires real Python execution (`mode=run-py`, `execution_claimed=true`, `spawned_python=1`); emit-only cannot pass"
            ));
        }
        let py = resp.get("python_identity").and_then(|v| v.as_object());
        let has_identity = py
            .map(|o| {
                o.get("exe")
                    .and_then(|x| x.as_str())
                    .is_some_and(|s| !s.is_empty())
                    && o.get("version")
                        .and_then(|x| x.as_str())
                        .is_some_and(|s| !s.is_empty())
                    && o.get("version_sha256")
                        .and_then(|x| x.as_str())
                        .is_some_and(|s| s.len() == 64)
                    && o.get("os")
                        .and_then(|x| x.as_str())
                        .is_some_and(|s| !s.is_empty())
            })
            .unwrap_or(false);
        if !has_identity {
            return Err("execution response missing complete `python_identity`".into());
        }
    } else if resp["mode"].as_str() != Some("daily-emit-py")
        || resp["execution_claimed"].as_bool() != Some(false)
        || resp["spawned_python"].as_i64() != Some(0)
        || resp["spawned_rustc"].as_i64() != Some(0)
        || resp["spawned_cl"].as_i64() != Some(0)
    {
        return Err(format!(
            "daily Python emit `{recipe}` must stay spawn-zero with execution_claimed=false"
        ));
    }
    Ok(())
}

/// PLAN-1034 r4：run-py 响应分域准入（在 oracle 比较之前）：
/// * 每流 `stdout_hex`/`stderr_hex` 文本 ≤2MiB（每 raw byte 最坏 2 hex
///   字符），解码后每流原始 bytes ≤1MiB——超量在解码前拒绝；
/// * 去除 `stdout`/`stderr`/`stdout_hex`/`stderr_hex` 四个流值后的同一
///   JSON 编码 ≤4MiB（identity/manifest/credential 等非流元数据）。
/// 程序 NUL/坏 UTF-8 的 lossy 显示文本不作 byte oracle——hex 字段才是。
pub fn validate_run_py_response_domains(resp: &serde_json::Value) -> Result<(), String> {
    const STREAM_HEX_CAP: usize = 2 << 20;
    const STREAM_DECODED_CAP: usize = 1 << 20;
    const METADATA_CAP: usize = 4 << 20;
    for field in ["stdout_hex", "stderr_hex"] {
        let text = resp[field].as_str().unwrap_or("");
        if text.len() > STREAM_HEX_CAP {
            return Err(format!(
                "a2x.run-py-limit: {field} is {} chars; exceeds the {}-char hex cap \
                 (decode refused before admission)",
                text.len(),
                STREAM_HEX_CAP
            ));
        }
        let decoded_len = text.len() / 2;
        if decoded_len > STREAM_DECODED_CAP {
            return Err(format!(
                "a2x.run-py-limit: {field} decodes to {} bytes; exceeds the {}-byte stream cap",
                decoded_len, STREAM_DECODED_CAP
            ));
        }
    }
    let mut metadata = resp.clone();
    for field in ["stdout", "stderr", "stdout_hex", "stderr_hex"] {
        if metadata.get(field).is_some() {
            metadata[field] = serde_json::Value::Null;
        }
    }
    let encoded = serde_json::to_vec(&metadata)
        .map_err(|e| format!("a2x.run-py-metadata: re-encode: {e}"))?;
    if encoded.len() > METADATA_CAP {
        return Err(format!(
            "a2x.run-py-limit: non-stream metadata is {} bytes; exceeds the {}-byte cap",
            encoded.len(),
            METADATA_CAP
        ));
    }
    Ok(())
}

pub fn run_check(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    _project_dir: &Path,
    artifact_dir: &Path,
    _run_dir: &Path,
) -> Result<Verdict, String> {
    let started = Instant::now();
    let recipe = check
        .options
        .probe_recipe
        .as_deref()
        .ok_or("probe check without a recipe (contract violation)")?;
    if !is_a2py_recipe(recipe) {
        return Err("probe check with an unregistered a2py recipe (contract violation)".into());
    }
    let binding = check
        .options
        .probe_a2x_hir
        .as_ref()
        .ok_or("probe check without an a2x_hir binding (contract violation)")?;
    let python_script = recipe == A2PY_STDLIB_RUN_RECIPE && binding.profile == "python-script";
    let required_syntax = if python_script {
        Syntax::AutoScript
    } else {
        Syntax::Auto
    };
    if case.spec.source.syntax != required_syntax {
        return Err(format!(
            "{recipe}/{} requires {:?} source, got {:?}",
            binding.profile,
            required_syntax.as_str(),
            case.spec.source.syntax.as_str()
        ));
    }
    let profile_ok = match recipe {
        A2PY_RT_HIR_RECIPE => {
            matches!(binding.profile.as_str(), "record" | "text" | "text-record")
        }
        A2PY_COLL_HIR_RECIPE => binding.profile == "collections",
        A2PY_STDLIB_RUN_RECIPE => matches!(
            binding.profile.as_str(),
            "core" | "scalar" | "record" | "text" | "text-record" | "collections" | "python-script"
        ),
        _ => matches!(binding.profile.as_str(), "core" | "scalar"),
    };
    if !profile_ok {
        return Err(format!(
            "{recipe} does not accept profile {:?}",
            binding.profile
        ));
    }
    let steps = check
        .options
        .probe_steps
        .as_ref()
        .ok_or("probe check without steps (contract violation)")?;
    if steps.len() != 1 || !matches!(steps[0], ProbeStep::Run) {
        return Err(format!("{recipe} takes exactly one `run` step"));
    }
    let source_file = if python_script {
        case.files
            .iter()
            .find(|file| file.virtual_path == case.entry_path)
    } else {
        case.files.first()
    };
    let source_bytes = source_file
        .map(|f| f.bytes.clone())
        .ok_or_else(|| "a2x_hir adapter needs the resolved entry input".to_string())?;

    let worker = worker_binary()?;
    let worker_bytes = std::fs::read(&worker).map_err(|e| format!("read worker: {e}"))?;
    let worker_sha = hex(&sha256(&worker_bytes));
    if let Ok(pinned) = std::env::var(A2X_WORKER_SHA_ENV) {
        if !pinned.is_empty() && pinned != worker_sha {
            return Ok(Verdict {
                status: Status::Error,
                detail: Some(format!(
                    "worker content credential mismatch: pinned {pinned} != observed {worker_sha}"
                )),
                ..Verdict::pass()
            });
        }
    }

    std::fs::create_dir_all(artifact_dir).map_err(|e| format!("artifact dir: {e}"))?;
    let source_path = artifact_dir.join("source.at");
    std::fs::write(&source_path, &source_bytes).map_err(|e| format!("stage source: {e}"))?;
    let actual_dir = artifact_dir.join("actual");
    let nonce = hex(&sha256(
        format!(
            "{}|{}|a2x-hir-py",
            std::process::id(),
            started.elapsed().as_nanos()
        )
        .as_bytes(),
    ));
    let op = if recipe == A2PY_STDLIB_RUN_RECIPE {
        "run-py"
    } else {
        "daily-emit-py"
    };
    let mut request = serde_json::json!({
        "op": op,
        "recipe": recipe,
        "source_path": source_path,
        "logical_path": case.entry_path,
        "profile": binding.profile,
        "entry": binding.entry,
        "caps": binding.caps,
        "out_dir": actual_dir,
        "nonce": nonce,
    });
    // PLAN-1169 T-02: a script case that declares an import fixture hands the
    // worker the SAME admitted bytes `resolve_case` read, hashed and
    // escape-checked — materialized into this check's own artifact dir (the
    // lane-neutral twin of the AV recipe's PLAN-1148 seam). The worker copies
    // exactly that module beside the generated entry; the declared hash rides
    // the request so a missing or altered fixture is a named refusal, never a
    // different module's behaviour. An import fixture is a Python-script
    // property: any other profile is a contract violation.
    if let Some(module) = &case.import_module {
        if !(recipe == A2PY_STDLIB_RUN_RECIPE && python_script) {
            return Err(format!(
                "case declares the import fixture {:?} but the a2py check is not a python-script run",
                module.virtual_path
            ));
        }
        let dir = super::ac_av::materialize_import_fixture(module, artifact_dir)?;
        request["import_module"] = serde_json::json!({
            "path": module.virtual_path,
            "dir": dir.display().to_string(),
            "sha256": module.sha256,
        });
    }
    let request_text = request.to_string();
    let exchange = super::execution_trace::WorkerExchange::start(
        artifact_dir,
        A2X_WORKER_PROTOCOL,
        recipe,
        &worker_sha,
        request_text.as_bytes(),
    )?;
    // PLAN-1034: 有界交换——run-py 整响应 20MiB 档（双流 text+hex 最坏
    // 16MiB + 非流元数据 ≤4MiB）；emit 仍 4MiB 元数据档；stderr 1MiB；
    // 70s/单一3s；cap/期限命中即 Infra，绝无截断成功。
    let policy = if op == "run-py" {
        super::a2x_exchange::A2XExchangePolicy::run_py()
    } else {
        super::a2x_exchange::A2XExchangePolicy::daily_emit()
    };
    // PLAN-1169: the observed form — a non-success worker exit still
    // hands back its stdout, so a structured frontend rejection is judged
    // against the row instead of being reported as an infra fault.
    let (out, _exchange_ms) =
        match super::a2x_exchange::exchange_observed(&worker, &request_text, policy) {
            Ok(observed) => observed,
            Err(e) => {
                if let Some(exchange) = exchange {
                    let _ = exchange.finish(&[], &[], None, Some(&e.0));
                }
                return Ok(Verdict {
                    status: Status::Error,
                    detail: Some(e.0),
                    ..Verdict::pass()
                });
            }
        };
    if let Some(exchange) = exchange {
        exchange.finish(&out.stdout, &out.stderr, Some(0), None)?;
    }
    if out.exit_kind != auto_tool_execution::ExitKind::Success {
        // PLAN-1169: a structured frontend rejection (the script lane's
        // negative rows) is the observable outcome, not an infra fault —
        // judged against the row like the language lane's own.
        if let Ok(v) =
            serde_json::from_str::<serde_json::Value>(&String::from_utf8_lossy(&out.stdout))
        {
            let diag = if v["diagnostics"]["schema"] == "a2x.source-diagnostic/1" {
                Some(&v["diagnostics"])
            } else if v["schema"] == "a2x.source-diagnostic/1" {
                Some(&v)
            } else {
                None
            };
            if let Some(diag) = diag {
                let cause = &diag["causes"][diag["primary"].as_u64().unwrap_or(0) as usize];
                return Ok(super::ac_a2py_lang::judge_frontend_rejection(
                    oracle,
                    super::ac_a2py_lang::corpus_stage(cause["stage"].as_str().unwrap_or("")),
                    cause["code"].as_str().unwrap_or(""),
                    cause["message"].as_str().unwrap_or(""),
                ));
            }
        }
        return Ok(Verdict {
            status: Status::Error,
            detail: Some(format!(
                "a2x worker failed ({:?}): {}",
                out.exit_kind,
                String::from_utf8_lossy(&out.stdout).trim()
            )),
            ..Verdict::pass()
        });
    }
    let resp: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("worker response not json: {e}"))?;
    // PLAN-1034 r4 Py 决定：run-py 响应分域准入——每流 hex ≤2MiB 且解码
    // 后每流 ≤1MiB（解码前拒超量，以原始 bytes 判 oracle）；非流元数据
    // ≤4MiB（去除四个流值后按同一 JSON 编码计量）。
    if recipe == A2PY_STDLIB_RUN_RECIPE {
        if let Err(reason) = validate_run_py_response_domains(&resp) {
            return Ok(Verdict {
                status: Status::Error,
                detail: Some(reason),
                ..Verdict::pass()
            });
        }
    }
    let mut artifacts = super::a2x_exchange::ArtifactBudget::new();
    let manifest_bytes = artifacts.read_manifest(&actual_dir.join("manifest.json"))?;
    let manifest_sha = hex(&sha256(&manifest_bytes));
    if let Err(reason) = validate_worker_response(&resp, recipe, &manifest_sha) {
        return Ok(Verdict {
            status: Status::Error,
            detail: Some(reason),
            ..Verdict::pass()
        });
    }
    if python_script
        && (resp["logical_path"].as_str() != Some(case.entry_path.as_str())
            || resp["source_syntax"] != "auto-script"
            || resp["source_sha256"] != hex(&sha256(&source_bytes)))
    {
        return Err("a2py.python-script: worker source identity mismatch".into());
    }

    match &oracle.completion {
        Completion::Success => {
            // PLAN-977 AC-COVERAGE negative control (V-COVERAGE): the A2PY
            // EMISSION recipes (scalar/record-text/collections) declare
            // artifact expectations only — run-observation expectations are
            // a named refusal (emit cannot masquerade as run). The run
            // recipe (`hir-stdlib-run-v1`) legitimately observes exit/stdout/
            // stderr/trace below.
            if recipe != A2PY_STDLIB_RUN_RECIPE {
                if let Some(field) = super::a2x_exchange::emit_only_violation(oracle) {
                    return Ok(Verdict {
                        status: Status::Error,
                        detail: Some(format!(
                            "{recipe} emit checks declare artifact expectations only \
                             (got a `{field}` run observation; emit cannot masquerade as run)"
                        )),
                        ..Verdict::pass()
                    });
                }
            }
            let mut mismatches = Vec::new();
            let mut refs = Vec::new();
            if recipe == A2PY_STDLIB_RUN_RECIPE {
                let actual_exit = resp["exit_code"].as_i64().map(|x| x as i32);
                if let Some(expected) = &binding.python_error {
                    let observed = &resp["language_error"];
                    let caught = oracle.exit.unwrap_or(0) == 0;
                    let same_type =
                        observed["name"] == expected.name && observed["kind"] == expected.kind;
                    let same_range = observed["start"] == expected.span.0
                        && observed["end"] == expected.span.1
                        && expected.span.1 as usize <= source_bytes.len();
                    let same_outcome =
                        observed["escaped"] == !caught && observed["handled"] == u64::from(caught);
                    if !(same_type && same_range && same_outcome) {
                        mismatches.push(Mismatch {
                            observation: "python-error".into(),
                            kind: "execution-observation".into(),
                            expected: format!(
                                "{} {} {}..{} caught={caught}",
                                expected.name, expected.kind, expected.span.0, expected.span.1
                            ),
                            actual: observed.to_string(),
                            first_diff: None,
                        });
                    }
                } else if python_script && !resp["language_error"].is_null() {
                    mismatches.push(Mismatch {
                        observation: "python-error".into(),
                        kind: "unexpected-exception".into(),
                        expected: "no Python exception".into(),
                        actual: resp["language_error"].to_string(),
                        first_diff: None,
                    });
                }
                if let Some(want_exit) = oracle.exit {
                    if actual_exit != Some(want_exit) {
                        mismatches.push(Mismatch {
                            observation: "exit".into(),
                            kind: "value",
                            expected: want_exit.to_string(),
                            actual: format!("{actual_exit:?}"),
                            first_diff: None,
                        });
                    }
                } else if actual_exit != Some(0) {
                    mismatches.push(Mismatch {
                        observation: "exit".into(),
                        kind: "nonzero",
                        expected: "0".into(),
                        actual: format!("{actual_exit:?}"),
                        first_diff: None,
                    });
                }
                if let Some(want_out) = &oracle.stdout {
                    let got_hex = resp["stdout_hex"].as_str().unwrap_or("");
                    let got_bytes = decode_hex(got_hex).map_err(|e| format!("stdout_hex: {e}"))?;
                    if let Some(m) = compare_bytes(
                        want_out.text.as_bytes(),
                        &got_bytes,
                        want_out.compare,
                        "stdout",
                    ) {
                        mismatches.push(m);
                    }
                }
                if let Some(want_err) = &oracle.stderr {
                    let got_hex = resp["stderr_hex"].as_str().unwrap_or("");
                    let got_bytes = decode_hex(got_hex).map_err(|e| format!("stderr_hex: {e}"))?;
                    if let Some(m) = compare_bytes(
                        want_err.text.as_bytes(),
                        &got_bytes,
                        want_err.compare,
                        "stderr",
                    ) {
                        mismatches.push(m);
                    }
                }
            } else {
                let mut expected_paths: Vec<String> = Vec::new();
                for problem in path_domain_problems(
                    &oracle
                        .artifacts
                        .iter()
                        .map(|w| w.path.clone())
                        .collect::<Vec<_>>(),
                ) {
                    mismatches.push(Mismatch {
                        observation: "artifact paths".into(),
                        kind: "path-domain",
                        expected: "relative normalized unique paths within the output domain"
                            .into(),
                        actual: problem,
                        first_diff: None,
                    });
                }
                for want in &oracle.artifacts {
                    expected_paths.push(want.path.clone());
                    let path = actual_dir.join(&want.path);
                    match artifacts.read_file(&path, false) {
                        Err(limit) => {
                            return Ok(Verdict {
                                status: Status::Error,
                                detail: Some(limit),
                                ..Verdict::pass()
                            })
                        }
                        Ok(None) => mismatches.push(Mismatch {
                            observation: format!("artifact {}", want.path),
                            kind: "missing",
                            expected: format!("{} bytes", want.bytes.len()),
                            actual: "absent".to_string(),
                            first_diff: None,
                        }),
                        Ok(Some(actual)) => {
                            if let Some(m) = compare_bytes(
                                &want.bytes,
                                &actual,
                                want.compare,
                                &format!("artifact {}", want.path),
                            ) {
                                mismatches.push(m);
                            }
                            refs.push(ArtifactRef {
                                logical_path: want.path.clone(),
                                stored_path: path.display().to_string(),
                                sha256: hex(&sha256(&actual)),
                                bytes: Some(actual.len()),
                            });
                        }
                    }
                }
                let extras: Vec<String> = std::fs::read_dir(&actual_dir)
                    .map(|rd| {
                        rd.filter_map(|e| e.ok())
                            .filter(|e| e.path().is_file())
                            .filter(|e| {
                                let name = e.file_name().to_string_lossy().to_string();
                                !expected_paths.contains(&name) && name != "source.at"
                            })
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                if !extras.is_empty() {
                    mismatches.push(Mismatch {
                        observation: "artifacts".into(),
                        kind: "extra",
                        expected: format!("exactly {:?}", expected_paths),
                        actual: format!("extra files: {:?}", extras),
                        first_diff: None,
                    });
                }
            }
            let status = if mismatches.is_empty() {
                Status::Pass
            } else {
                Status::Fail
            };
            Ok(Verdict {
                status,
                mismatches,
                detail: Some(format!(
                    "{recipe} verified via worker {worker_sha} (manifest {manifest_sha})"
                )),
                artifacts: refs,
                native: None,
            })
        }
        other => Err(format!(
            "{recipe} currently expects success completions (got {:?})",
            other
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auto_test_case::admission::Limits;
    use auto_test_case::atom::parse_contract;
    use auto_test_case::contract::decode_case;
    use auto_test_case::document::CaseDocument;
    use auto_test_case::ir::{resolve_case, resolve_oracle};
    use std::process::Command;

    #[test]
    fn reject_emit_only_impersonation_for_run_recipe() {
        let fake_emit_resp = serde_json::json!({
            "status": "ok",
            "protocol": A2X_WORKER_PROTOCOL,
            "recipe": A2PY_STDLIB_RUN_RECIPE,
            "target": "python",
            "producer": PY_PRODUCER,
            "mode": "daily-emit-py",
            "execution_claimed": false,
            "spawned_python": 0,
            "manifest_sha256": "abc"
        });
        let err = validate_worker_response(&fake_emit_resp, A2PY_STDLIB_RUN_RECIPE, "abc")
            .expect_err("emit-only must NEVER pass execution recipe");
        assert!(err.contains("emit-only cannot pass"), "got {err}");

        let fake_no_identity = serde_json::json!({
            "status": "ok",
            "protocol": A2X_WORKER_PROTOCOL,
            "recipe": A2PY_STDLIB_RUN_RECIPE,
            "target": "python",
            "producer": PY_PRODUCER,
            "mode": "run-py",
            "execution_claimed": true,
            "spawned_python": 1,
            "manifest_sha256": "abc"
        });
        let err = validate_worker_response(&fake_no_identity, A2PY_STDLIB_RUN_RECIPE, "abc")
            .expect_err("missing python_identity must fail");
        assert!(err.contains("python_identity"), "got {err}");
    }

    #[test]
    fn reject_wrong_producer_or_tampered_manifest() {
        let wrong_prod = serde_json::json!({
            "status": "ok",
            "protocol": A2X_WORKER_PROTOCOL,
            "recipe": A2PY_HIR_RECIPE,
            "target": "python",
            "producer": "legacy-python-trans",
            "mode": "daily-emit-py",
            "execution_claimed": false,
            "spawned_python": 0,
            "spawned_rustc": 0,
            "spawned_cl": 0,
            "manifest_sha256": "abc"
        });
        assert!(validate_worker_response(&wrong_prod, A2PY_HIR_RECIPE, "abc").is_err());

        let valid_emit = serde_json::json!({
            "status": "ok",
            "protocol": A2X_WORKER_PROTOCOL,
            "recipe": A2PY_HIR_RECIPE,
            "target": "python",
            "producer": PY_PRODUCER,
            "mode": "daily-emit-py",
            "execution_claimed": false,
            "spawned_python": 0,
            "spawned_rustc": 0,
            "spawned_cl": 0,
            "manifest_sha256": "abc"
        });
        assert!(validate_worker_response(&valid_emit, A2PY_HIR_RECIPE, "def").is_err());
        assert!(validate_worker_response(&valid_emit, A2PY_HIR_RECIPE, "abc").is_ok());
    }

    #[test]
    fn contract_admits_a2py_recipes_and_rejects_missing_binding() {
        let valid_case = r#"
case {
    schema: "autolang.case/2"
    id: "py1"
    tags: ["a2py"]
    links: ["PLAN-1042"]
    source: { text: "fn main() int { return 7 }", syntax: "auto", path: "main.at" }
    entry: { mode: "program" }
    checks: [
        {
            id: "py1"
            adapter: "probe"
            action: "run"
            options: {
                recipe: "ac-a2py/hir-stdlib-run-v1"
                a2x_hir: { profile: "core", entry: "main", caps: [] }
                steps: [{ op: "run" }]
            }
            expect: { completion: "success", exit: 0, stdout: { text: "value:7\n", compare: "lf" } }
        }
    ]
}
"#;
        let doc = parse_contract(valid_case).expect("parse case contract");
        decode_case(&doc, &Limits::defaults()).expect("expected valid ac-a2py case");

        let bad_profile = r#"
case {
    schema: "autolang.case/2"
    id: "py3"
    tags: ["a2py"]
    links: ["PLAN-1042"]
    source: { text: "fn main() int { return 7 }", syntax: "auto", path: "main.at" }
    entry: { mode: "program" }
    checks: [
        {
            id: "py3"
            adapter: "probe"
            action: "run"
            options: {
                recipe: "ac-a2py/hir-collections-emit-v1"
                a2x_hir: { profile: "scalar", entry: "main", caps: [] }
                steps: [{ op: "run" }]
            }
            expect: { completion: "success" }
        }
    ]
}
"#;
        let bad_v = parse_contract(bad_profile).expect("parse case contract");
        assert!(decode_case(&bad_v, &Limits::defaults()).is_err());

        let bad_no_binding = r#"
case {
    schema: "autolang.case/2"
    id: "py2"
    tags: ["a2py"]
    links: ["PLAN-1042"]
    source: { text: "fn main() int { return 7 }", syntax: "auto", path: "main.at" }
    entry: { mode: "program" }
    checks: [
        {
            id: "py2"
            adapter: "probe"
            action: "run"
            options: {
                recipe: "ac-a2py/hir-stdlib-run-v1"
                steps: [{ op: "run" }]
            }
            expect: { completion: "success", exit: 0 }
        }
    ]
}
"#;
        let bad_v2 = parse_contract(bad_no_binding).expect("parse case contract");
        assert!(decode_case(&bad_v2, &Limits::defaults()).is_err());
    }

    #[test]
    fn worker_run_py_executes_real_python_and_rejects_negative_controls() {
        let worker = worker_binary().expect("prebuilt a2x-worker must exist for ace-adapters");
        let tmp = std::env::temp_dir().join(format!("plan1042_adapter_e2e_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let src_file = tmp.join("source.at");
        std::fs::write(&src_file, b"fn main() int { return 7 }\n").unwrap();

        let out_dir = tmp.join("run_out");
        let req = serde_json::json!({
            "op": "run-py",
            "recipe": A2PY_STDLIB_RUN_RECIPE,
            "source_path": src_file,
            "profile": "core",
            "entry": "main",
            "caps": [],
            "out_dir": out_dir,
            "nonce": "n1",
        });
        let out = Command::new(&worker)
            .arg(req.to_string())
            .output()
            .expect("spawn worker");
        assert!(
            out.status.success(),
            "run-py failed: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let resp: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let disk_manifest = std::fs::read(out_dir.join("manifest.json")).unwrap();
        let disk_sha = hex(&sha256(&disk_manifest));
        validate_worker_response(&resp, A2PY_STDLIB_RUN_RECIPE, &disk_sha).unwrap();
        let stdout_bytes = decode_hex(resp["stdout_hex"].as_str().unwrap()).unwrap();
        assert_eq!(stdout_bytes, b"value:7\n");

        // Negative controls: legacy trans, use_vm, emit_only, expected on worker.
        for extra_key in [
            ("use_legacy_python_trans", serde_json::json!(true)),
            ("use_vm", serde_json::json!(true)),
            ("emit_only", serde_json::json!(true)),
            ("expected", serde_json::json!("value:7\n")),
        ] {
            let mut neg = req.clone();
            neg[extra_key.0] = extra_key.1;
            let neg_out = Command::new(&worker)
                .arg(neg.to_string())
                .output()
                .expect("spawn neg worker");
            assert!(
                !neg_out.status.success(),
                "worker must reject `{}`",
                extra_key.0
            );
        }

        let case_md = r#"
```test-case
case {
    schema: "autolang.case/2"
    id: "py_run_e2e"
    tags: ["a2py"]
    links: ["PLAN-1042"]
    source: { text: "fn main() int { return 7 }\n", syntax: "auto", path: "main.at" }
    entry: { mode: "program" }
    checks: [
        {
            id: "c1"
            adapter: "probe"
            action: "run"
            options: {
                recipe: "ac-a2py/hir-stdlib-run-v1"
                a2x_hir: { profile: "core", entry: "main", caps: [] }
                steps: [{ op: "run" }]
            }
            expect: {
                completion: "success"
                exit: 0
                stdout: { text: "value:7\n", compare: "lf" }
            }
        }
    ]
}
```
"#;
        let limits = Limits::defaults();
        let doc = CaseDocument::parse_with(case_md.as_bytes(), &limits).unwrap();
        let tc = doc.fences().first().unwrap();
        let cval = parse_contract(std::str::from_utf8(doc.payload_bytes(tc)).unwrap()).unwrap();
        let spec = decode_case(&cval, &limits).unwrap();
        let check = spec.checks[0].clone();
        let oracle = resolve_oracle(&spec.id, &check, &tmp, &limits).unwrap();
        let resolved = resolve_case(spec, &doc, &tmp, &limits).unwrap();
        let v = run_check(&resolved, &check, &oracle, &tmp, &tmp.join("art"), &tmp)
            .expect("run_check ok");
        assert_eq!(v.status, Status::Pass, "verdict mismatch: {:?}", v.detail);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// PLAN-1169 T-02 (V-02): the declared import fixture reaches the
    /// generated entry as EXACTLY the admitted module — a missing, altered,
    /// ambiguous or pre-occupied fixture is a named refusal, an environment
    /// module of the same name never substitutes for it, and a run without
    /// the declaration never sees the module.
    #[test]
    fn import_fixture_controls_plan1169() {
        let worker = worker_binary().expect("prebuilt a2x-worker must exist for ace-adapters");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let module_bytes = std::fs::read(
            repo.join("crates/auto-lang/test/cases/ace-m2/python-1137/pyops_1137.py"),
        )
        .expect("corpus fixture pyops_1137.py");
        let module_sha = hex(&sha256(&module_bytes));
        let source = "use.py pyops_1137: Left, Right

fn main() int {
    var a = Left(5)
    var b = Right(7)
    var r = a + b
    print(r.to(float))
    return 0
}
";
        let tmp = std::env::temp_dir().join(format!("plan1169_fixture_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("root");
        std::fs::create_dir_all(root.join("fixture")).unwrap();
        let src = root.join("main.as");
        std::fs::write(&src, source).unwrap();
        // the admitted fixture directory
        std::fs::write(root.join("fixture/pyops_1137.py"), &module_bytes).unwrap();

        let run = |name: &str,
                   fixture_dir: Option<&Path>,
                   sha: &str,
                   pre: Option<&dyn Fn(&Path)>|
         -> (bool, serde_json::Value) {
            let out_dir = tmp.join(name);
            let _ = std::fs::remove_dir_all(&out_dir);
            std::fs::create_dir_all(&out_dir).unwrap();
            if let Some(pre) = pre {
                pre(&out_dir);
            }
            let mut request = serde_json::json!({
                "op": "run-py",
                "recipe": A2PY_STDLIB_RUN_RECIPE,
                "source_path": src,
                "logical_path": "main.as",
                "profile": "python-script",
                "entry": "main",
                "caps": ["ac.source.language.av/v1", "foreign.scalar", "foreign.resource"],
                "out_dir": out_dir,
                "nonce": "n1",
            });
            if let Some(dir) = fixture_dir {
                request["import_module"] = serde_json::json!({
                    "path": "ace-m2/python-1137/pyops_1137.py",
                    "dir": dir,
                    "sha256": sha,
                });
            }
            let out = Command::new(&worker)
                .arg(request.to_string())
                .env("PYTHONPATH", tmp.join("fx-decoy"))
                .current_dir(&tmp)
                .output()
                .expect("spawn worker");
            let resp: serde_json::Value = serde_json::from_slice(if out.stdout.is_empty() {
                &out.stderr
            } else {
                &out.stdout
            })
            .unwrap_or(serde_json::Value::Null);
            (out.status.success(), resp)
        };
        let detail = |resp: &serde_json::Value| resp["detail"].as_str().unwrap_or("").to_string();

        // (a) the admitted module reaches the entry and answers
        let (ok, resp) = run("ok", Some(&root.join("fixture")), &module_sha, None);
        assert!(ok, "admitted fixture must run: {}", detail(&resp));
        // the script lane prints in text mode (CRLF on Windows) and the
        // entry wrapper appends its `value:` line
        let text = String::from_utf8(decode_hex(resp["stdout_hex"].as_str().unwrap()).unwrap())
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(
            text,
            "105
value:0
"
        );
        assert_eq!(resp["exit_code"], 0);
        assert_eq!(
            hex(&sha256(
                &std::fs::read(tmp.join("ok/pyops_1137.py")).unwrap()
            )),
            module_sha,
            "the staged module is the admitted bytes"
        );

        // (b) missing: an empty fixture directory
        let empty = tmp.join("fx-empty");
        std::fs::create_dir_all(&empty).unwrap();
        let (ok, resp) = run("missing", Some(&empty), &module_sha, None);
        assert!(
            !ok && detail(&resp).contains("a2py.import-fixture"),
            "{resp}"
        );

        // (c) altered: the declared hash no longer describes the bytes
        let altered = tmp.join("fx-altered");
        std::fs::create_dir_all(&altered).unwrap();
        std::fs::write(
            altered.join("pyops_1137.py"),
            [
                &module_bytes[..],
                b"
# altered
",
            ]
            .concat(),
        )
        .unwrap();
        let (ok, resp) = run("altered", Some(&altered), &module_sha, None);
        assert!(!ok && detail(&resp).contains("content hash"), "{resp}");

        // (d) ambiguous: a second file rides the fixture directory
        let twin = tmp.join("fx-twin");
        std::fs::create_dir_all(&twin).unwrap();
        std::fs::write(twin.join("pyops_1137.py"), &module_bytes).unwrap();
        std::fs::write(
            twin.join("other.py"),
            b"x = 1
",
        )
        .unwrap();
        let (ok, resp) = run("twin", Some(&twin), &module_sha, None);
        assert!(!ok && detail(&resp).contains("exactly"), "{resp}");

        // (e) occupied: something already sits at the module's destination
        let occupy = |out_dir: &Path| {
            std::fs::write(
                out_dir.join("pyops_1137.py"),
                b"raise RuntimeError('decoy')
",
            )
            .unwrap();
        };
        let (ok, resp) = run(
            "occupied",
            Some(&root.join("fixture")),
            &module_sha,
            Some(&occupy),
        );
        assert!(
            !ok && detail(&resp).contains("destination occupied"),
            "{resp}"
        );

        // (f) an environment module of the same name never substitutes:
        //     PYTHONPATH names a decoy, the admitted module still answers
        let decoy = tmp.join("fx-decoy");
        std::fs::create_dir_all(&decoy).unwrap();
        std::fs::write(
            decoy.join("pyops_1137.py"),
            b"class Left:
    def __init__(self, v): self.v = v
class Right(Left):
    pass
",
        )
        .unwrap();
        std::fs::write(
            tmp.join("pyops_1137.py"),
            b"raise RuntimeError('cwd decoy')
",
        )
        .unwrap();
        let (ok, resp) = run("decoy", Some(&root.join("fixture")), &module_sha, None);
        assert!(
            ok,
            "admitted fixture wins over PYTHONPATH/cwd decoys: {}",
            detail(&resp)
        );
        // the script lane prints in text mode (CRLF on Windows) and the
        // entry wrapper appends its `value:` line
        let text = String::from_utf8(decode_hex(resp["stdout_hex"].as_str().unwrap()).unwrap())
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(
            text,
            "105
value:0
"
        );

        // (g) no declaration, no module: the same source without the
        //     fixture never imports it, and nothing is staged
        let (ok, resp) = run("undeclared", None, "", None);
        assert!(ok, "the worker answers: {}", detail(&resp));
        assert_ne!(
            resp["exit_code"], 0,
            "an undeclared import must not pass: {resp}"
        );
        assert_eq!(resp["language_error"]["name"], "ModuleNotFoundError");
        assert!(!tmp.join("undeclared/pyops_1137.py").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// PLAN-1034：run-py 响应分域准入（纯函数，解码前拒超量）。
    #[test]
    fn run_py_response_domains_reject_oversize_before_decode() {
        let base = serde_json::json!({
            "status": "ok", "mode": "run-py", "exit_code": 0,
            "stdout_hex": "", "stderr_hex": "", "stdout": "", "stderr": "",
            "python_identity": {"exe": "py", "version": "3", "version_sha256": "0".repeat(64), "os": "win"},
        });
        // 合法小响应通过。
        validate_run_py_response_domains(&base).unwrap();
        // 每流 hex 超 2MiB（解码前拒绝）。
        let mut oversize_hex = base.clone();
        oversize_hex["stdout_hex"] = serde_json::json!("ab".repeat((2 << 20) + 1));
        let err = validate_run_py_response_domains(&oversize_hex).unwrap_err();
        assert!(err.contains("hex cap"), "{err}");
        // 1MiB 流边界（decoded=hex/2）：hex 2MiB+2 → 解码 1MiB+1，先落
        // hex 门（算术上 hex≤2MiB 蕴含 decoded≤1MiB；解码门是对解码器
        // 实现的防御性独立断言）。
        let mut stream_edge = base.clone();
        stream_edge["stderr_hex"] = serde_json::json!("ab".repeat((2 << 20) + 2));
        let err = validate_run_py_response_domains(&stream_edge).unwrap_err();
        assert!(
            err.contains("hex cap"),
            "1MiB stream edge binds at the hex gate: {err}"
        );
        // 非流元数据超 4MiB（去四流字段后计量）。
        let mut meta_over = base.clone();
        meta_over["filler"] = serde_json::json!("m".repeat((4 << 20) + 2));
        let err = validate_run_py_response_domains(&meta_over).unwrap_err();
        assert!(err.contains("metadata"), "{err}");
    }
}
