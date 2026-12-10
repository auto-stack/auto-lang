use std::path::Path;
use std::time::{Duration, Instant};

use auto_host_runtime::{
    run_ace, run_ace_project, run_ace_text, AceEngineChoice, AceModuleSpec, AceOutcome,
    AceProjectOutcome, AceProjectReport, AceProjectRequest, AceRequest, AceRunReport, AceValue,
    PACKAGES_CAPABILITY,
};

use crate::ace_runtime::ensure_ace_host;
use crate::error::AppError;
use crate::project::{project_examples_dir, ProjectFile};

pub struct RunResult {
    pub stdout: String,
    pub result: String,
    pub time_ms: u64,
    pub bytecode: Vec<serde_json::Value>,
    pub meta: Option<serde_json::Value>,
}

fn error_result(message: impl Into<String>, started: Instant) -> RunResult {
    RunResult {
        stdout: format!("Error: {}", message.into()),
        result: String::new(),
        time_ms: started.elapsed().as_millis() as u64,
        bytecode: Vec::new(),
        meta: None,
    }
}

fn format_ace_value(v: AceValue) -> String {
    match v {
        AceValue::Unit => String::new(),
        AceValue::Bool(b) => b.to_string(),
        AceValue::I8(i) => i.to_string(),
        AceValue::U8(u) => u.to_string(),
        AceValue::I32(i) => i.to_string(),
        AceValue::U32(u) => u.to_string(),
        AceValue::I64(i) => i.to_string(),
        AceValue::U64(u) => u.to_string(),
        AceValue::F32(f) => f.to_string(),
        AceValue::F64(f) => f.to_string(),
        AceValue::Char(c) => c.to_string(),
        AceValue::Opaque(kind) => format!("<{kind}>"),
    }
}

fn append_error(stdout: &mut String, err: &str) {
    if !stdout.is_empty() && !stdout.ends_with('\n') {
        stdout.push('\n');
    }
    stdout.push_str("Error: ");
    stdout.push_str(err);
}

fn map_single_report(report: AceRunReport, started: Instant) -> RunResult {
    let mut stdout = report
        .console
        .as_ref()
        .map(|c| String::from_utf8_lossy(&c.stdout).into_owned())
        .unwrap_or_default();
    if let Some(console) = &report.console {
        let stderr = String::from_utf8_lossy(&console.stderr);
        if !stderr.is_empty() {
            if !stdout.is_empty() && !stdout.ends_with('\n') {
                stdout.push('\n');
            }
            stdout.push_str(&stderr);
        }
    }

    let result = match report.outcome {
        AceOutcome::Success { value, .. } => format_ace_value(value),
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            ..
        } => {
            append_error(&mut stdout, &format!("[{stage}:{code}] {message}"));
            String::new()
        }
        AceOutcome::Denied { code, message } | AceOutcome::HostFailure { code, message } => {
            append_error(&mut stdout, &format!("{code}: {message}"));
            String::new()
        }
        AceOutcome::ResourceDenied { kind, message } => {
            append_error(&mut stdout, &format!("resource {kind}: {message}"));
            String::new()
        }
        AceOutcome::Cancelled => {
            append_error(&mut stdout, "execution cancelled or timed out");
            String::new()
        }
    };

    RunResult {
        stdout,
        result,
        time_ms: started.elapsed().as_millis() as u64,
        bytecode: Vec::new(),
        meta: None,
    }
}

fn map_project_report(report: AceProjectReport, started: Instant) -> RunResult {
    let mut stdout = String::new();
    let result = match report.outcome {
        AceProjectOutcome::Success { value, .. } => format_ace_value(value),
        AceProjectOutcome::Diagnostic {
            module,
            stage,
            code,
            message,
            ..
        } => {
            append_error(
                &mut stdout,
                &format!("{module} [{stage}:{code}] {message}"),
            );
            String::new()
        }
        AceProjectOutcome::Denied { code, message }
        | AceProjectOutcome::HostFailure { code, message } => {
            append_error(&mut stdout, &format!("{code}: {message}"));
            String::new()
        }
        AceProjectOutcome::ResourceDenied { kind, message } => {
            append_error(&mut stdout, &format!("resource {kind}: {message}"));
            String::new()
        }
        AceProjectOutcome::Cancelled => {
            append_error(&mut stdout, "execution cancelled or timed out");
            String::new()
        }
    };

    RunResult {
        stdout,
        result,
        time_ms: started.elapsed().as_millis() as u64,
        bytecode: Vec::new(),
        meta: None,
    }
}

fn remaining_wall(deadline: Option<Instant>) -> Option<Duration> {
    deadline.map(|d| d.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)))
}

pub fn module_id_from_rel_path(rel: &str) -> String {
    let normalized = rel.replace('\\', "/");
    let stripped = normalized.strip_suffix(".at").unwrap_or(&normalized);
    stripped.trim_matches('/').replace('/', "::")
}

pub fn default_language_project_capabilities() -> Vec<String> {
    vec![
        PACKAGES_CAPABILITY.to_string(),
        "ac.source.language.av/v1".to_string(),
        "console.stdout".to_string(),
        "console.stderr".to_string(),
    ]
}

pub fn collect_project_example_modules(
    source: &str,
    project_dir: &str,
    overlay: Option<&[ProjectFile]>,
) -> Result<Vec<(String, String)>, AppError> {
    let dir = project_examples_dir().join(project_dir);
    if !dir.is_dir() {
        return Err(AppError::Internal(format!(
            "Project directory not found: {}",
            dir.display()
        )));
    }
    let mut modules: Vec<(String, String)> = Vec::new();
    let mut seen_main = false;
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| AppError::Internal(format!("Failed to read project dir: {e}")))?
    {
        let entry =
            entry.map_err(|e| AppError::Internal(format!("Failed to read dir entry: {e}")))?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "at") {
            let file_name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let id = module_id_from_rel_path(&file_name);
            if id == "main" {
                seen_main = true;
                modules.push((id, source.to_string()));
            } else {
                let text = std::fs::read_to_string(&path).map_err(|e| {
                    AppError::Internal(format!("Failed to read {}: {e}", path.display()))
                })?;
                modules.push((id, text));
            }
        }
    }
    if let Some(files) = overlay {
        for file in files {
            let id = module_id_from_rel_path(&file.path);
            if id == "main" {
                continue;
            }
            if let Some((_, existing)) = modules.iter_mut().find(|(k, _)| k == &id) {
                *existing = file.source.clone();
            } else {
                modules.push((id, file.source.clone()));
            }
        }
    }
    if !seen_main {
        modules.push(("main".to_string(), source.to_string()));
    }
    Ok(modules)
}

pub fn run_source_with_input(
    source: &str,
    deadline: Option<Instant>,
    prepend_lib: bool,
    input: Option<String>,
) -> RunResult {
    let started = Instant::now();
    ensure_ace_host();

    if prepend_lib {
        return error_result(
            "ace.bootstrap/retired: legacy AAVM bootstrap lib is retired",
            started,
        );
    }

    let mut req = AceRequest::simple(source);
    req.console = true;
    req.wall = remaining_wall(deadline);
    req.input = None;

    let report = match input.as_deref() {
        Some(text) if !text.is_empty() => {
            run_ace_text(AceEngineChoice::AceAV, &req, &[text.as_bytes()])
        }
        _ => run_ace(AceEngineChoice::AceAV, &req),
    };
    map_single_report(report, started)
}

pub fn run_files_project_with_input(
    source: &str,
    files: Vec<ProjectFile>,
    entry: Option<&str>,
    deadline: Option<Instant>,
    input: Option<String>,
) -> RunResult {
    let started = Instant::now();
    ensure_ace_host();

    if input.as_deref().is_some_and(|s| !s.is_empty()) {
        return error_result(
            "ace.input/unsupported: project execution under ACE does not accept stdin lines",
            started,
        );
    }

    let entry_rel = entry.unwrap_or("main.at");
    if Path::new(entry_rel).is_absolute() {
        return error_result(format!("Invalid entry path: {entry_rel}"), started);
    }
    let entry_id = module_id_from_rel_path(entry_rel);
    if entry_id.is_empty() {
        return error_result(format!("Invalid entry path: {entry_rel}"), started);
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
    modules.push((entry_id.clone(), source.to_string()));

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
    let request = AceProjectRequest {
        modules: &specs,
        entry_module: &entry_module,
        entry_def_id: "d_main",
        tests: &[],
        capabilities: &caps,
        wall: remaining_wall(deadline),
        cancel: None,
    };
    let report = run_ace_project(AceEngineChoice::AceAV, &request);
    map_project_report(report, started)
}

pub fn run_project_source_with_input(
    source: &str,
    project_dir: &str,
    files: Option<Vec<ProjectFile>>,
    deadline: Option<Instant>,
    input: Option<String>,
) -> RunResult {
    let started = Instant::now();
    ensure_ace_host();

    if input.as_deref().is_some_and(|s| !s.is_empty()) {
        return error_result(
            "ace.input/unsupported: project execution under ACE does not accept stdin lines",
            started,
        );
    }

    let modules = match collect_project_example_modules(source, project_dir, files.as_deref()) {
        Ok(m) => m,
        Err(e) => return error_result(e.to_string(), started),
    };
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
    let request = AceProjectRequest {
        modules: &specs,
        entry_module: "app::main",
        entry_def_id: "d_main",
        tests: &[],
        capabilities: &caps,
        wall: remaining_wall(deadline),
        cancel: None,
    };
    let report = run_ace_project(AceEngineChoice::AceAV, &request);
    map_project_report(report, started)
}
