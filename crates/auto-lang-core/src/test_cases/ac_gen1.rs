//! PLAN-1053 `ac-aac-gen1/native-run-v1` recipe adapter (probe/run seam):
//! the Gen1 native AAC compiler as the corpus AC runner.
//!
//! The case's Auto source rides the whole Gen1 chain — the prepared
//! `aac1053-compile` exe (the whole-subject Auto compiler, mir mode) ->
//! ABC -> the 1051 `ace-aac-bridge` machine service -> parent-side link ->
//! the real PE run — inside the bounded `gen1-worker` single-exchange
//! process (`gen1worker/1`). Judgement is entirely parent-side against
//! the corpus row's own exit, byte-stream, and diagnostic oracles. The worker
//! emits the observations independently of the expected outcomes.
//!
//! Tool identity: the worker admits the compile exe and the bridge tool
//! from the `AAC1053_GEN1_DIR` preparation manifests (digest-pinned) on
//! every request; the adapter locates/builds the worker binary the same
//! way the mn recipe locates its worker (`AC_GEN1_WORKER` env override
//! first, then the ace workspace build under containment).

use std::path::{Path, PathBuf};
use std::process::Command;

use auto_test_case::compare::{compare_bytes, match_message, Mismatch};
use auto_test_case::contract::{CheckSpec, Completion, EntryMode, Stage, StreamExpect};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};
use auto_tool_execution::{
    run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
};

use super::avm::Verdict;
use super::materialize;

pub const GEN1_RECIPE: &str = "ac-aac-gen1/native-run-v1";
const PE_STREAM_CAP: usize = 4096;

/// Locate (and on first use build) the gen1-worker binary. Env override
/// first (read on EVERY call — the fault-injection seam stays injectable);
/// otherwise find `experimental/ace/tests/aac-gen1` above this crate's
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
                "gen1 worker not located: no experimental/ace/tests/aac-gen1 above the crate and no AC_GEN1_WORKER override".to_string(),
            );
        };
        if d.join("experimental/ace/tests/aac-gen1/Cargo.toml")
            .is_file()
        {
            break d.join("experimental/ace/tests/aac-gen1");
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

/// Run one `ac-aac-gen1/native-run-v1` check; `Err` means infrastructure
/// failure before the backend ran.
pub fn run_check(
    case: &ResolvedCase,
    check: &CheckSpec,
    oracle: &ResolvedOracle,
    project_dir: &Path,
    artifact_dir: &Path,
    _run_dir: &Path,
) -> Result<Verdict, String> {
    if check.options.probe_recipe.as_deref() != Some(GEN1_RECIPE) {
        return Err("probe check with an unregistered recipe (contract violation)".into());
    }
    if case.spec.entry == EntryMode::Module {
        return Err("ac-aac-gen1/native-run-v1 supports program entry only".to_string());
    }
    if case.spec.source.syntax != auto_test_case::contract::Syntax::Auto {
        return Err(format!(
            "{} consumes .at sources; syntax {:?} is not accepted",
            GEN1_RECIPE,
            case.spec.source.syntax.as_str()
        ));
    }
    if oracle.result.is_some()
        || !oracle.artifacts.is_empty()
        || oracle.perf.is_some()
        || oracle.probe.is_some()
        || oracle.av_channel.is_some()
        || oracle.trace.is_some()
        || oracle.nodes.is_some()
    {
        return Err(format!(
            "{GEN1_RECIPE} requires exit, stdout, stderr, or a compiler diagnostic for its oracle"
        ));
    }
    let prep_dir = std::env::var("AAC1053_GEN1_DIR")
        .map_err(|_| "set AAC1053_GEN1_DIR to the prepared Gen1 tool directory".to_string())?;
    if !Path::new(&prep_dir).is_absolute() {
        return Err("AAC1053_GEN1_DIR must be absolute".to_string());
    }
    materialize::materialize_project(case, project_dir)?;
    let entry = project_dir.join(&case.entry_path);
    // Tool identity (V-03): the spawned worker is the digest-pinned
    // preparation copy, never an arbitrary path — a substituted or
    // tampered worker is a named admission error, not a run.
    let worker = pinned_worker(Path::new(&prep_dir))?;
    let nonce = format!("{}:{}", case.spec.id, check.id);
    let mut request = serde_json::json!({
        "schema": "gen1worker/1",
        "nonce": nonce,
        "prep_dir": prep_dir,
        "source_path": entry,
        "entry": "d_main",
        "budget_ms": 8000,
    });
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
            exec_deadline: std::time::Duration::from_secs(10),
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
        return Ok(Verdict::error(format!(
            "gen1 worker exited {:?}: {}{}",
            output.kind,
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(output.stderr.as_deref().unwrap_or_default())
        )));
    }
    let Ok(resp) = serde_json::from_slice::<serde_json::Value>(stdout.as_slice().trim_ascii())
    else {
        return Ok(Verdict::error(format!(
            "gen1 worker returned a malformed response: {}",
            String::from_utf8_lossy(&stdout)
        )));
    };
    if resp["schema"].as_str() != Some("gen1worker/1")
        || resp["nonce"].as_str() != Some(nonce.as_str())
    {
        return Ok(Verdict::error(
            "gen1 worker response does not match the request",
        ));
    }
    let outcome = &resp["outcome"];
    match outcome.get("kind").and_then(|k| k.as_str()) {
        Some("exit") => Ok(judge_exit(outcome, oracle)),
        Some("refused") => {
            let Some(head) = outcome["report_head"].as_str() else {
                return Ok(Verdict::error("gen1 refusal is missing its diagnostic"));
            };
            if matches!(oracle.completion, Completion::Error { .. })
                && (oracle.exit.is_some() || oracle.stdout.is_some() || oracle.stderr.is_some())
            {
                return Ok(Verdict::error(
                    "gen1 compiler refused before the PE observations",
                ));
            }
            Ok(judge_refusal(head, &oracle.completion))
        }
        Some("failure") => Ok(Verdict::error(format!(
            "gen1 chain failure {}: {}",
            outcome
                .get("code")
                .and_then(|c| c.as_str())
                .unwrap_or("unknown"),
            outcome.get("detail").and_then(|d| d.as_str()).unwrap_or("")
        ))),
        other => Ok(Verdict::error(format!(
            "gen1 worker returned an unknown outcome: {other:?}"
        ))),
    }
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

fn judge_exit(outcome: &serde_json::Value, oracle: &ResolvedOracle) -> Verdict {
    let Some(observed) = outcome["code"].as_i64().and_then(|v| i32::try_from(v).ok()) else {
        return Verdict::error("gen1 worker reported an invalid Windows exit code");
    };
    let mut mismatches = Vec::new();
    let trap = numeric_trap(outcome, observed);
    if let Some((code, message)) = trap {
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
    } else if oracle.exit.is_none() && oracle.stdout.is_none() && oracle.stderr.is_none() {
        return Verdict::error("gen1 check has no exit or stream oracle");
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
            Err(error) => return Verdict::error(error),
        }
    }
    verdict_for(mismatches)
}

fn numeric_trap(outcome: &serde_json::Value, exit: i32) -> Option<(&'static str, &'static str)> {
    if exit != 70 {
        return None;
    }
    let runtime = outcome["evidence"]["runtime"].as_str()?;
    if runtime == "none" {
        // The digest-pinned worker admitted the native observation frame
        // from a separate probe of the same compiled ABC.
        if !outcome["stdout"].as_array()?.is_empty() || !outcome["stderr"].as_array()?.is_empty() {
            return None;
        }
        let reason = outcome["evidence"]["scalar_trap"]["native_reason"].as_str()?;
        return match reason {
            "mn.trap.div-zero" => Some(("av.trap.div-by-zero", "mn.trap.div-zero")),
            "mn.trap.div-overflow" => Some(("av.trap.int-overflow", "mn.trap.div-overflow")),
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
        ("av.trap.int-overflow", "MN-COLL-TRAP code=30"),
        ("av.trap.div-by-zero", "MN-COLL-TRAP code=31"),
    ]
    .into_iter()
    .find(|(_, message)| {
        stderr.len() == message.len() + 1
            && stderr
                .iter()
                .map(serde_json::Value::as_u64)
                .eq(message
                    .bytes()
                    .chain([b'\n'])
                    .map(|byte| Some(u64::from(byte))))
    })
}

fn judge_refusal(head: &str, completion: &Completion) -> Verdict {
    if matches!(completion, Completion::Success) {
        return Verdict::fail(vec![Mismatch {
            observation: "completion".into(),
            kind: "stage",
            expected: "successful PE execution".into(),
            actual: head.into(),
            first_diff: None,
        }]);
    };
    let actual = head
        .strip_prefix("ERROR ")
        .and_then(|rest| rest.split_whitespace().next());
    let Some(actual) = actual else {
        return Verdict::error(format!("gen1 returned no compiler diagnostic: {head}"));
    };
    let actual_stage = if matches!(actual, "source.syntax" | "source.utf8") {
        Stage::Parse
    } else if actual.starts_with("bind.") {
        Stage::Resolve
    } else if actual.starts_with("type.") {
        Stage::Typecheck
    } else if actual.starts_with("hir.") || actual.starts_with("mir.") {
        if actual.ends_with("unsupported") || actual.ends_with("profile") {
            return Verdict::error(format!("gen1 reported a compiler coverage gap: {head}"));
        }
        Stage::Verify
    } else {
        return Verdict::error(format!("gen1 returned an unclassified refusal: {head}"));
    };
    verdict_for(diagnostic_mismatches(actual_stage, actual, head, completion))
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
    use super::{judge_exit, judge_refusal, pinned_worker, stream_mismatch};
    use auto_test_case::contract::{Compare, Completion, Stage, StreamExpect};
    use auto_test_case::ir::ResolvedOracle;
    use auto_test_case::report::Status;
    use serde_json::json;

    #[test]
    #[ignore = "manual canonical CL replay with the pinned Gen1 compiler"]
    fn gen1_cl_matrix_replay() {
        use super::super::ac_av::{AV_LANGUAGE_SOURCE_RECIPE, AV_RECIPE};
        use auto_test_case::admission::Limits;
        use auto_test_case::contract::{EntryMode, Syntax};
        use auto_test_case::ir::{resolve_case, resolve_oracle};
        use auto_test_case::{discovery, suite};
        use std::{collections::BTreeMap, path::PathBuf};

        let started = std::time::Instant::now();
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
        let matrix_dir = tempfile::Builder::new()
            .prefix("matrix-")
            .tempdir_in(output)
            .unwrap();
        let limits = Limits::defaults();
        let suite =
            discovery::load_suite(&suite_path, &limits).expect("load canonical language suite");
        for error in &suite.errors {
            eprintln!("canonical CL discovery error {error}");
        }
        eprintln!(
            "gen1 CL suite file sha256={} files={}",
            suite.suite_sha256,
            suite.cases.len()
        );
        let mut counts = BTreeMap::<&str, usize>::new();
        for file in &suite.cases {
            for spec in &file.specs {
                let checks: Vec<_> = spec
                    .checks
                    .iter()
                    .map(|check| suite::apply_defaults(check, &suite.suite.defaults).0)
                    .filter(|check| {
                        matches!(
                            check.options.probe_recipe.as_deref(),
                            Some(AV_LANGUAGE_SOURCE_RECIPE | AV_RECIPE)
                        )
                    })
                    .collect();
                if checks.is_empty() {
                    *counts.entry("no_paired_av_check").or_default() += 1;
                    let row = json!({
                        "case": spec.id,
                        "case_file_sha256": file.sha256,
                        "status": "no_paired_av_check",
                    });
                    eprintln!("gen1_cl_row {row}");
                    continue;
                }
                let resolved = resolve_case(spec.clone(), &file.doc, &suite.fixture_base, &limits);
                for mut check in checks {
                    let mut row = json!({
                        "case": spec.id,
                        "case_file_sha256": file.sha256,
                        "oracle_check": check.id,
                    });
                    let status = (|| {
                        if let Some(skip) = spec.status_skip.as_ref().or(check.skip.as_ref()) {
                            row["detail"] =
                                json!(format!("{} (issue {})", skip.reason, skip.issue));
                            return "declared_skip";
                        }
                        let case = match &resolved {
                            Ok(case) => case,
                            Err(error) => {
                                row["detail"] = json!(error.to_string());
                                return "source_resolution_error";
                            }
                        };
                        row["source_sha256"] = json!(case.source_sha256);
                        row["source_files"] = json!(case.files.len());
                        let oracle =
                            match resolve_oracle(&spec.id, &check, &suite.fixture_base, &limits) {
                                Ok(oracle) => oracle,
                                Err(error) => {
                                    row["detail"] = json!(error.to_string());
                                    return "oracle_resolution_error";
                                }
                            };
                        row["oracle_sha256"] = json!(oracle.oracle_sha256);
                        if case.spec.entry == EntryMode::Module
                            || case.spec.source.syntax != Syntax::Auto
                            || check
                                .options
                                .probe_av
                                .as_ref()
                                .is_some_and(|av| av.entry != "d_main")
                        {
                            return "unsupported_entry";
                        }
                        if check.product_from.is_some()
                            || check.options.probe_av.as_ref().is_some_and(|av| {
                                av.session.is_some()
                                    || av.foreign.is_some()
                                    || av.error_kind.is_some()
                                    || av.error_span.is_some()
                            })
                        {
                            row["detail"] =
                                json!("Gen1 cannot reproduce the AV invocation or observation");
                            return "unsupported_av_options";
                        }
                        let scratch = tempfile::Builder::new()
                            .prefix("case-")
                            .tempdir_in(matrix_dir.path())
                            .expect("create CL case output directory");
                        let artifacts = scratch.path().join("observations");
                        check.options.probe_recipe = Some(super::GEN1_RECIPE.into());
                        let result = super::run_check(
                            case,
                            &check,
                            &oracle,
                            &scratch.path().join("project"),
                            &artifacts,
                            scratch.path(),
                        );
                        if let Ok(bytes) = std::fs::read(artifacts.join("gen1-response.json")) {
                            if let Ok(response) =
                                serde_json::from_slice::<serde_json::Value>(&bytes)
                            {
                                row["outcome"] = response["outcome"].clone();
                            }
                        }
                        match result {
                            Ok(verdict) => {
                                if let Some(detail) = verdict.detail {
                                    row["detail"] = json!(detail);
                                }
                                if !verdict.mismatches.is_empty() {
                                    row["mismatches"] = json!(verdict
                                        .mismatches
                                        .iter()
                                        .map(ToString::to_string)
                                        .collect::<Vec<_>>());
                                }
                                verdict.status.as_str()
                            }
                            Err(error) => {
                                row["detail"] = json!(error);
                                "adapter_error"
                            }
                        }
                    })();
                    *counts.entry(status).or_default() += 1;
                    row["status"] = json!(status);
                    eprintln!("gen1_cl_row {row}");
                }
            }
        }
        eprintln!(
            "gen1 CL AV-oracle matrix: {counts:?} wall={:?}",
            started.elapsed()
        );
        let matched = counts.get("PASS").copied().unwrap_or(0);
        let failures: usize = counts
            .iter()
            .filter(|(status, _)| {
                !matches!(**status, "PASS" | "declared_skip" | "no_paired_av_check")
            })
            .map(|(_, count)| count)
            .sum();
        assert!(
            suite.errors.is_empty() && matched > 0 && failures == 0,
            "Gen1 must satisfy all selected canonical AV checks: discovery_errors={} {counts:?}",
            suite.errors.len()
        );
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
        assert_eq!(
            judge_refusal("ERROR type.condition 0 40..50", &oracle).status,
            Status::Pass
        );
        let wrong_stage = judge_refusal("ERROR source.syntax 0 40..50", &oracle);
        assert_eq!(wrong_stage.status, Status::Fail);
        assert_eq!(wrong_stage.mismatches[0].observation, "completion.stage");
        let wrong_code = judge_refusal("ERROR type.argument 0 40..50", &oracle);
        assert_eq!(wrong_code.status, Status::Fail);
        assert_eq!(wrong_code.mismatches[0].observation, "completion.code");
        assert_eq!(
            judge_refusal("ERROR hir.unsupported 0 40..50", &oracle).status,
            Status::Error
        );
        assert_eq!(
            judge_refusal("ERROR resource.source", &oracle).status,
            Status::Error
        );
    }

    #[test]
    fn compares_numeric_trap_reason_and_distinguishes_a_normal_exit() {
        let mut oracle = ResolvedOracle {
            completion: Completion::Error {
                stage: Stage::Run,
                code: Some("av.trap.int-overflow".into()),
                message: None,
            },
            result: None,
            stdout: None,
            stderr: Some(StreamExpect {
                text: String::new(),
                compare: Compare::Bytes,
            }),
            artifacts: Vec::new(),
            exit: None,
            perf: None,
            probe: None,
            av_channel: None,
            trace: None,
            nodes: None,
            oracle_sha256: String::new(),
        };
        let overflow = json!({
            "code": 70,
            "stdout": [],
            "stderr": b"MN-COLL-TRAP code=30\n".as_slice(),
            "evidence": {"runtime": "collections"}
        });
        let mut other = overflow.clone();
        other["stderr"] = json!(b"MN-COLL-TRAP code=31\n".as_slice());
        let ordinary_exit = json!({"code": 70, "stdout": [], "stderr": []});
        assert_eq!(judge_exit(&overflow, &oracle).status, Status::Pass);
        let scalar_overflow = json!({
            "code": 70,
            "stdout": [],
            "stderr": [],
            "evidence": {
                "runtime": "none",
                "scalar_trap": {"native_reason": "mn.trap.add-overflow"}
            }
        });
        assert_eq!(judge_exit(&scalar_overflow, &oracle).status, Status::Pass);
        let mut wrong_scalar_reason = scalar_overflow.clone();
        wrong_scalar_reason["evidence"]["scalar_trap"]["native_reason"] = json!("mn.trap.div-zero");
        assert_eq!(
            judge_exit(&wrong_scalar_reason, &oracle).status,
            Status::Fail
        );
        let mut scalar_with_other_output = scalar_overflow.clone();
        scalar_with_other_output["stdout"] = json!([65]);
        assert_eq!(
            judge_exit(&scalar_with_other_output, &oracle).status,
            Status::Fail
        );
        assert_eq!(
            judge_exit(&other, &oracle).mismatches[0].observation,
            "completion.code"
        );
        assert_eq!(judge_exit(&ordinary_exit, &oracle).status, Status::Fail);
        other["stderr"] = overflow["stderr"].clone();
        other["evidence"]["runtime"] = json!("none");
        assert_eq!(judge_exit(&other, &oracle).status, Status::Fail);
        let mut extra_bytes = overflow.clone();
        extra_bytes["stderr"] = json!(b"user stderr\nMN-COLL-TRAP code=30\n".as_slice());
        assert_eq!(judge_exit(&extra_bytes, &oracle).status, Status::Fail);
        assert_eq!(
            judge_exit(&extra_bytes, &oracle).mismatches.last().unwrap().observation,
            "stderr"
        );
        oracle.completion = Completion::Success;
        oracle.exit = Some(70);
        assert_eq!(judge_exit(&overflow, &oracle).status, Status::Fail);
        assert_eq!(judge_exit(&scalar_overflow, &oracle).status, Status::Fail);
        assert_eq!(judge_exit(&ordinary_exit, &oracle).status, Status::Pass);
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
}
