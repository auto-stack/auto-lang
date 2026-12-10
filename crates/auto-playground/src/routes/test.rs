use axum::Json;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use auto_host_runtime::{
    run_ace_project_tests, AceEngineChoice, AceModuleSpec, AceTestRunOutcome, AceTestRunRequest,
};

use crate::ace_runner::{default_language_project_capabilities, module_id_from_rel_path};
use crate::ace_runtime::ensure_ace_host;
use crate::error::AppError;
use crate::project::ProjectFile;

#[derive(Deserialize)]
pub struct TestRequest {
    pub source: String,
    pub files: Option<Vec<ProjectFile>>,
    pub entry: Option<String>,
    /// Finite UTF-8 stdin (unsupported under ACE; non-empty input is rejected).
    pub input: Option<String>,
    /// Time limit in seconds (1..=60, default 10), shared by the suite.
    pub timeout_secs: Option<u64>,
}

#[derive(Serialize)]
pub struct TestReport {
    pub name: String,
    pub qualified_name: String,
    pub passed: bool,
    pub error: Option<String>,
    pub duration_ms: u128,
    pub stdout: String,
}

#[derive(Serialize)]
pub struct TestResponse {
    pub executed: usize,
    pub passed: usize,
    pub failed: usize,
    pub reports: Vec<TestReport>,
}

pub async fn test_handler(Json(req): Json<TestRequest>) -> Result<Json<TestResponse>, AppError> {
    if req.input.as_deref().is_some_and(|s| !s.is_empty()) {
        return Err(AppError::CompileError(
            "ace.input/unsupported: test runner under ACE does not accept stdin".to_string(),
        ));
    }

    let timeout_secs = req.timeout_secs.unwrap_or(10).clamp(1, 60);
    let wall = Some(Duration::from_secs(timeout_secs));
    let source = req.source;
    let files = req.files.unwrap_or_default();
    let entry_rel = req.entry.unwrap_or_else(|| "main.at".to_string());

    let result = tokio::task::spawn_blocking(move || {
        ensure_ace_host();
        let started = Instant::now();
        let entry_id = module_id_from_rel_path(&entry_rel);
        if entry_id.is_empty() {
            return Err(AppError::CompileError(format!(
                "Invalid entry path: {entry_rel}"
            )));
        }

        let mut modules: Vec<(String, String)> = Vec::new();
        for file in files {
            let id = module_id_from_rel_path(&file.path);
            if id != entry_id && !id.is_empty() {
                if let Some((_, existing)) = modules.iter_mut().find(|(k, _)| k == &id) {
                    *existing = file.source;
                } else {
                    modules.push((id, file.source));
                }
            }
        }
        modules.push((entry_id.clone(), source));

        let specs: Vec<AceModuleSpec<'_>> = modules
            .iter()
            .map(|(id, src)| AceModuleSpec {
                package: "app",
                version: "1.0.0",
                id: id.as_str(),
                source: src.as_str(),
            })
            .collect();
        let caps = default_language_project_capabilities();
        let entry_module = format!("app::{entry_id}");
        let report = run_ace_project_tests(
            AceEngineChoice::AceAV,
            &AceTestRunRequest {
                modules: &specs,
                entry_module: &entry_module,
                entry_def_id: "",
                capabilities: &caps,
                filter: None,
                wall,
                cancel: None,
            },
        );
        let elapsed_ms = started.elapsed().as_millis();
        map_ace_test_report(report, elapsed_ms)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))??;

    Ok(Json(result))
}

fn map_ace_test_report(
    report: auto_host_runtime::AceTestRunReport,
    elapsed_ms: u128,
) -> Result<TestResponse, AppError> {
    match &report.outcome {
        AceTestRunOutcome::Diagnostic(d) => Err(AppError::CompileError(format!(
            "{} [{}:{}] {}",
            d.module, d.stage, d.code, d.message
        ))),
        AceTestRunOutcome::Denied { code, message }
        | AceTestRunOutcome::HostFailure { code, message } => {
            Err(AppError::CompileError(format!("{code}: {message}")))
        }
        AceTestRunOutcome::NoTestsDiscovered { .. } if report.tests.is_empty() => Ok(TestResponse {
            executed: 0,
            passed: 0,
            failed: 0,
            reports: Vec::new(),
        }),
        AceTestRunOutcome::ResourceDenied { kind, message } if report.tests.is_empty() => {
            let reports = vec![TestReport {
                name: "wall_budget".to_string(),
                qualified_name: "app::wall_budget".to_string(),
                passed: false,
                error: Some(format!("resource denied: {kind}: {message}")),
                duration_ms: elapsed_ms,
                stdout: String::new(),
            }];
            Ok(TestResponse {
                executed: 1,
                passed: 0,
                failed: 1,
                reports,
            })
        }
        _ => {
            let per_test_ms = if report.tests.is_empty() {
                0
            } else {
                (report.wall_ms.max(0.0) as u128) / (report.tests.len() as u128)
            };
            let reports: Vec<TestReport> = report
                .tests
                .into_iter()
                .map(|t| TestReport {
                    qualified_name: format!("{}::{}", t.module, t.name),
                    name: t.name,
                    passed: t.passed,
                    error: if t.passed { None } else { Some(t.message) },
                    duration_ms: per_test_ms,
                    stdout: String::new(),
                })
                .collect();
            let passed = reports.iter().filter(|r| r.passed).count();
            let failed = reports.len() - passed;
            Ok(TestResponse {
                executed: reports.len(),
                passed,
                failed,
                reports,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{test_handler, TestRequest, TestResponse};
    use axum::Json;
    use std::time::{Duration, Instant};

    async fn run_test_request(
        source: &str,
        input: Option<&str>,
        timeout_secs: Option<u64>,
    ) -> TestResponse {
        let result = test_handler(Json(TestRequest {
            source: source.to_string(),
            files: None,
            entry: None,
            input: input.map(str::to_string),
            timeout_secs,
        }))
        .await;
        match result {
            Ok(Json(response)) => response,
            Err(e) => panic!("test handler should return a test report, got: {e}"),
        }
    }

    #[tokio::test]
    async fn handler_reports_passing_and_failing_assertions() {
        let response = run_test_request(
            r#"
#[test]
fn correct_assertion() {
    assert_eq(2 + 2, 4)
}

#[test]
fn incorrect_assertion() {
    assert_eq(2 + 2, 5)
}
"#,
            None,
            Some(3),
        )
        .await;

        assert_eq!(response.executed, 2);
        assert_eq!(response.passed, 1);
        assert_eq!(response.failed, 1);
        let failure = response
            .reports
            .iter()
            .find(|report| !report.passed)
            .expect("the incorrect assertion should fail");
        assert!(
            failure
                .error
                .as_deref()
                .is_some_and(|error| !error.is_empty()),
            "failure should expose an assertion diagnostic: {:?}",
            failure.error
        );
    }

    #[tokio::test]
    async fn timed_out_handler_request_returns_and_the_next_request_runs() {
        let started = Instant::now();
        let timed_out = run_test_request(
            r#"
#[test]
fn never_finishes() {
    while true {}
}
"#,
            None,
            Some(1),
        )
        .await;

        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(timed_out.executed, 1);
        assert_eq!(timed_out.failed, 1);
        assert!(timed_out.reports[0]
            .error
            .as_deref()
            .is_some_and(|error| error.contains("resource denied") || error.contains("Wall")));

        let next = run_test_request(
            "#[test]\nfn next_request_works() { assert_eq(2 + 2, 4) }",
            None,
            Some(3),
        )
        .await;
        assert_eq!(next.executed, 1);
        assert_eq!(next.passed, 1);
        assert_eq!(next.failed, 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_handler_requests_stay_isolated() {
        let source = |expected: i32| {
            format!(
                "#[test]\nfn isolated_check() {{\n    let x = {expected}\n    assert_eq(x, {expected})\n}}"
            )
        };
        let left_source = source(11);
        let right_source = source(29);
        let (left, right) = tokio::join!(
            run_test_request(&left_source, None, Some(3)),
            run_test_request(&right_source, None, Some(3)),
        );

        for response in [left, right] {
            assert_eq!(response.executed, 1);
            assert_eq!(response.passed, 1);
            assert_eq!(response.failed, 0);
        }

        let rejected = test_handler(Json(TestRequest {
            source: "#[test]\nfn ok() { assert_eq(1, 1) }".to_string(),
            files: None,
            entry: None,
            input: Some("stdin line\n".to_string()),
            timeout_secs: Some(3),
        }))
        .await;
        assert!(rejected.is_err(), "non-empty stdin must be refused on ACE test lane");
    }
}
