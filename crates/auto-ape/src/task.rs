//! `process.task/v1` controlled external task runner (Wave VI Base B, PLAN-1244).
//!
//! Generalizes `language.lsp/v1` with command allowlisting, optional binary SHA-256
//! verification, shell-free `Stdio::piped()` streaming stdout/stderr, bounded output
//! with pipe-drain anti-deadlock, timeout/cancel/revoke hard kill & reap, and built-in
//! `auto`/`rustc`/`gcc` problem matching.

use crate::abi::{require_capability, DiagnosticSeverity, MAX_DIAGNOSTICS, MAX_DIAGNOSTIC_MESSAGE_BYTES};
use crate::lsp::{contains_shell_metachar, verify_binary_sha256};
use crate::store::{valid_key, Catalog};
use crate::ui::contains_unsafe_markup;
use crate::{Error, Payload};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const PROCESS_TASK_POINT: &str = "process.task/v1";
pub const CAP_PROCESS_TASK: &str = "process.task";

pub const MAX_TASK_RESOURCE_BYTES: usize = 16 * 1024;
pub const MAX_TASK_SPECS: usize = 32;
pub const MAX_TASK_ARGS: usize = 32;
pub const MAX_TASK_ARG_BYTES: usize = 512;
pub const MAX_TASK_ENV_ENTRIES: usize = 16;
pub const MAX_TASK_ENV_VALUE_BYTES: usize = 512;
pub const MAX_CONCURRENT_TASKS: usize = 8;
pub const MAX_RETAINED_FINISHED_TASKS: usize = 32;
pub const DEFAULT_TASK_TIMEOUT_MS: u64 = 30_000;
pub const MAX_TASK_TIMEOUT_MS: u64 = 300_000;
pub const DEFAULT_TASK_MAX_OUTPUT_BYTES: usize = 1024 * 1024;
pub const MAX_TASK_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TASK_OUTPUT_CHUNKS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskSpec {
    pub id: String,
    pub title: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd_rel: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem_matcher: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStream {
    Stdout,
    Stderr,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TaskOutputChunk {
    pub seq: u64,
    pub stream: TaskStream,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Running,
    Exited,
    TimedOut,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TaskProblem {
    pub path: String,
    pub line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<usize>,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TaskPollSnapshot {
    pub ok: bool,
    pub run_id: String,
    pub plugin_id: String,
    pub task_id: String,
    pub status: TaskStatus,
    pub exit_code: Option<i32>,
    pub chunks: Vec<TaskOutputChunk>,
    pub next_seq: u64,
    pub output_truncated: bool,
    pub elapsed_ms: u64,
    pub problems: Vec<TaskProblem>,
    pub err: String,
}

pub fn validate_process_task_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != PROCESS_TASK_POINT {
        return Ok(());
    }
    if !permissions.iter().any(|p| p == CAP_PROCESS_TASK) {
        return Err(Error::Permission(format!(
            "{PROCESS_TASK_POINT} requires {CAP_PROCESS_TASK} permission"
        )));
    }
    if payload != Payload::Resource {
        return Err(Error::Compatibility(format!(
            "{PROCESS_TASK_POINT} only supports resource payload"
        )));
    }
    Ok(())
}

fn is_forbidden_env_key(key: &str) -> bool {
    matches!(
        key.to_ascii_uppercase().as_str(),
        "PATH"
            | "PATHEXT"
            | "COMSPEC"
            | "SYSTEMROOT"
            | "WINDIR"
            | "LD_PRELOAD"
            | "LD_LIBRARY_PATH"
            | "DYLD_INSERT_LIBRARIES"
            | "DYLD_LIBRARY_PATH"
            | "RUSTC_WRAPPER"
            | "PYTHONPATH"
            | "NODE_OPTIONS"
            | "BASH_ENV"
            | "ENV"
            | "IFS"
            | "SHELLOPTS"
    )
}

fn validate_rel_cwd_str(rel: &str) -> Result<(), Error> {
    if rel.is_empty()
        || rel.len() > 260
        || rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.contains('\0')
        || rel.contains(':')
    {
        return Err(Error::Permission("task cwd_rel escapes workspace".into()));
    }
    let p = Path::new(rel);
    if p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(Error::Permission("task cwd_rel escapes workspace".into()));
    }
    Ok(())
}

pub fn validate_task_spec(
    spec: &TaskSpec,
    granted: Option<&BTreeSet<String>>,
    allowed_commands: Option<&[&str]>,
) -> Result<(), Error> {
    if let Some(perms) = granted {
        require_capability(perms, CAP_PROCESS_TASK)?;
    }
    if !valid_key(&spec.id) {
        return Err(Error::Manifest(format!("invalid task id `{}`", spec.id)));
    }
    if spec.title.trim().is_empty()
        || spec.title.len() > 128
        || contains_unsafe_markup(&spec.title)
    {
        return Err(Error::Manifest("invalid task title".into()));
    }
    if spec.command.trim().is_empty()
        || spec.command.len() > 260
        || contains_shell_metachar(&spec.command)
        || spec.command.contains("..")
    {
        return Err(Error::Permission("unsafe task command".into()));
    }
    if let Some(allowlist) = allowed_commands {
        if !allowlist.iter().any(|&c| c == spec.command) {
            return Err(Error::Permission(format!(
                "task command `{}` not in host allowlist",
                spec.command
            )));
        }
    }
    if spec.args.len() > MAX_TASK_ARGS {
        return Err(Error::Budget("task args"));
    }
    for arg in &spec.args {
        if arg.len() > MAX_TASK_ARG_BYTES || contains_shell_metachar(arg) {
            return Err(Error::Permission("unsafe task argument".into()));
        }
    }
    if let Some(cwd_rel) = &spec.cwd_rel {
        validate_rel_cwd_str(cwd_rel)?;
    }
    if spec.env.len() > MAX_TASK_ENV_ENTRIES {
        return Err(Error::Budget("task env entries"));
    }
    for (k, v) in &spec.env {
        if k.is_empty()
            || k.len() > 64
            || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || is_forbidden_env_key(k)
        {
            return Err(Error::Permission(format!("forbidden or invalid task env `{k}`")));
        }
        if v.len() > MAX_TASK_ENV_VALUE_BYTES
            || v.bytes().any(|b| matches!(b, b'\0' | b'\r' | b'\n'))
        {
            return Err(Error::Permission("invalid task env value".into()));
        }
    }
    if let Some(hex) = &spec.binary_sha256 {
        if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Error::Manifest("invalid task binary_sha256".into()));
        }
    }
    if let Some(ms) = spec.timeout_ms {
        if ms == 0 || ms > MAX_TASK_TIMEOUT_MS {
            return Err(Error::Budget("task timeout"));
        }
    }
    if let Some(max_out) = spec.max_output_bytes {
        if max_out == 0 || max_out > MAX_TASK_OUTPUT_BYTES {
            return Err(Error::Budget("task output bytes"));
        }
    }
    if let Some(matcher) = &spec.problem_matcher {
        if !matches!(matcher.as_str(), "auto" | "rustc" | "gcc") {
            return Err(Error::Manifest(format!("unsupported problem_matcher `{matcher}`")));
        }
    }
    Ok(())
}

pub fn validate_task_specs(
    specs: &[TaskSpec],
    granted: Option<&BTreeSet<String>>,
    allowed_commands: Option<&[&str]>,
) -> Result<(), Error> {
    if specs.is_empty() {
        return Err(Error::Resource("empty task specs".into()));
    }
    if specs.len() > MAX_TASK_SPECS {
        return Err(Error::Budget("task specs"));
    }
    let mut seen = BTreeSet::new();
    for spec in specs {
        validate_task_spec(spec, granted, allowed_commands)?;
        if !seen.insert(spec.id.as_str()) {
            return Err(Error::Manifest(format!("duplicate task id `{}`", spec.id)));
        }
    }
    Ok(())
}

pub fn parse_task_specs_resource(bytes: &[u8]) -> Result<Vec<TaskSpec>, Error> {
    if bytes.len() > MAX_TASK_RESOURCE_BYTES {
        return Err(Error::Budget("task resource bytes"));
    }
    let specs: Vec<TaskSpec> =
        serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    validate_task_specs(&specs, None, None)?;
    Ok(specs)
}

pub fn validate_extra_task_args(spec: &TaskSpec, extra_args: &[String]) -> Result<(), Error> {
    if spec.args.len().saturating_add(extra_args.len()) > MAX_TASK_ARGS {
        return Err(Error::Budget("task args"));
    }
    for arg in extra_args {
        if arg.len() > MAX_TASK_ARG_BYTES || contains_shell_metachar(arg) {
            return Err(Error::Permission("unsafe task argument".into()));
        }
    }
    Ok(())
}

pub fn resolve_task_cwd(workspace_root: &Path, cwd_rel: Option<&str>) -> Result<PathBuf, Error> {
    let canonical_root = workspace_root.canonicalize()?;
    match cwd_rel {
        None => Ok(canonical_root),
        Some(rel) => {
            validate_rel_cwd_str(rel)?;
            let candidate = canonical_root.join(rel);
            let canonical_cwd = candidate.canonicalize()?;
            if !canonical_cwd.starts_with(&canonical_root) {
                return Err(Error::Permission("task cwd symlink escapes workspace".into()));
            }
            Ok(canonical_cwd)
        }
    }
}

/// Parse compiler/CLI diagnostic lines for built-in matchers (`auto`, `rustc`, `gcc`).
pub fn parse_task_problems(matcher: &str, text: &str) -> Vec<TaskProblem> {
    if !matches!(matcher, "auto" | "rustc" | "gcc") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for raw_line in text.lines() {
        if out.len() >= MAX_DIAGNOSTICS {
            break;
        }
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Scan for severity token `: <sev>: ` to support Windows drive letters like `D:\a\b.at:12:4: error: msg`
        let severities = [
            (": error:", DiagnosticSeverity::Error),
            (": warning:", DiagnosticSeverity::Warning),
            (": info:", DiagnosticSeverity::Info),
            (": note:", DiagnosticSeverity::Hint),
            (": hint:", DiagnosticSeverity::Hint),
        ];
        for (marker, severity) in severities {
            if let Some(pos) = line.find(marker) {
                let loc = &line[..pos];
                let msg = line[pos + marker.len()..].trim();
                if msg.is_empty() {
                    break;
                }
                if let Some((path, line_no, col)) = parse_loc_suffix(loc) {
                    let truncated_msg = if msg.len() > MAX_DIAGNOSTIC_MESSAGE_BYTES {
                        let mut end = MAX_DIAGNOSTIC_MESSAGE_BYTES;
                        while !msg.is_char_boundary(end) {
                            end -= 1;
                        }
                        msg[..end].to_string()
                    } else {
                        msg.to_string()
                    };
                    out.push(TaskProblem {
                        path: path.to_string(),
                        line: line_no,
                        col,
                        severity,
                        message: truncated_msg,
                    });
                }
                break;
            }
        }
    }
    out
}

fn parse_loc_suffix(loc: &str) -> Option<(&str, usize, Option<usize>)> {
    let (head, last) = loc.rsplit_once(':')?;
    let last_num = last.trim().parse::<usize>().ok()?;
    if let Some((path, mid)) = head.rsplit_once(':') {
        if let Ok(line_no) = mid.trim().parse::<usize>() {
            if !path.is_empty() && line_no > 0 {
                return Some((path, line_no, Some(last_num)));
            }
        }
    }
    if !head.is_empty() && last_num > 0 {
        return Some((head, last_num, None));
    }
    None
}

#[derive(Default)]
struct TaskOutputBuffer {
    next_seq: u64,
    total_stored_bytes: usize,
    output_truncated: bool,
    chunks: Vec<TaskOutputChunk>,
}

fn spawn_pipe_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    stream: TaskStream,
    max_bytes: usize,
    buf: Arc<Mutex<TaskOutputBuffer>>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut br = BufReader::new(reader);
        let mut line_buf = Vec::new();
        loop {
            line_buf.clear();
            match br.read_until(b'\n', &mut line_buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line_buf).into_owned();
                    let mut guard = buf.lock().unwrap();
                    if guard.output_truncated {
                        continue;
                    }
                    let next_total = guard.total_stored_bytes.saturating_add(text.len());
                    if next_total > max_bytes || guard.chunks.len() >= MAX_TASK_OUTPUT_CHUNKS {
                        guard.output_truncated = true;
                        continue;
                    }
                    guard.next_seq = guard.next_seq.saturating_add(1);
                    let seq = guard.next_seq;
                    guard.total_stored_bytes = next_total;
                    guard.chunks.push(TaskOutputChunk { seq, stream, text });
                }
            }
        }
    })
}

pub struct ManagedTaskProcess {
    child: Child,
    started_at: Instant,
    timeout: Duration,
    cancel: Arc<AtomicBool>,
    output: Arc<Mutex<TaskOutputBuffer>>,
    stdout_thread: Option<JoinHandle<()>>,
    stderr_thread: Option<JoinHandle<()>>,
    status: TaskStatus,
    exit_code: Option<i32>,
    elapsed_ms: u64,
    problem_matcher: Option<String>,
}

impl ManagedTaskProcess {
    pub fn spawn(
        spec: &TaskSpec,
        extra_args: &[String],
        granted: &BTreeSet<String>,
        allowed_commands: Option<&[&str]>,
        resolved_binary: Option<&Path>,
        workspace_root: &Path,
    ) -> Result<Self, Error> {
        validate_task_spec(spec, Some(granted), allowed_commands)?;
        validate_extra_task_args(spec, extra_args)?;
        let cwd = resolve_task_cwd(workspace_root, spec.cwd_rel.as_deref())?;
        let exe = resolved_binary.unwrap_or_else(|| Path::new(&spec.command));
        if let Some(expected) = &spec.binary_sha256 {
            verify_binary_sha256(exe, expected)?;
        }

        let mut cmd = Command::new(exe);
        cmd.args(&spec.args)
            .args(extra_args)
            .envs(&spec.env)
            .current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Resource("missing task stdout".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| Error::Resource("missing task stderr".into()))?;

        let max_output = spec
            .max_output_bytes
            .unwrap_or(DEFAULT_TASK_MAX_OUTPUT_BYTES)
            .min(MAX_TASK_OUTPUT_BYTES);
        let timeout = Duration::from_millis(
            spec.timeout_ms
                .unwrap_or(DEFAULT_TASK_TIMEOUT_MS)
                .min(MAX_TASK_TIMEOUT_MS),
        );
        let output = Arc::new(Mutex::new(TaskOutputBuffer::default()));
        let stdout_thread = Some(spawn_pipe_reader(
            stdout,
            TaskStream::Stdout,
            max_output,
            Arc::clone(&output),
        ));
        let stderr_thread = Some(spawn_pipe_reader(
            stderr,
            TaskStream::Stderr,
            max_output,
            Arc::clone(&output),
        ));

        Ok(Self {
            child,
            started_at: Instant::now(),
            timeout,
            cancel: Arc::new(AtomicBool::new(false)),
            output,
            stdout_thread,
            stderr_thread,
            status: TaskStatus::Running,
            exit_code: None,
            elapsed_ms: 0,
            problem_matcher: spec.problem_matcher.clone(),
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    fn join_readers(&mut self) {
        if let Some(h) = self.stdout_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.stderr_thread.take() {
            let _ = h.join();
        }
    }

    pub fn poll_status(&mut self) -> (TaskStatus, Option<i32>, u64) {
        if self.status != TaskStatus::Running {
            return (self.status, self.exit_code, self.elapsed_ms);
        }
        self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;

        if self.cancel.load(Ordering::Acquire) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.join_readers();
            self.status = TaskStatus::Cancelled;
            self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
            return (self.status, self.exit_code, self.elapsed_ms);
        }

        if self.started_at.elapsed() >= self.timeout {
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.join_readers();
            self.status = TaskStatus::TimedOut;
            self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
            return (self.status, self.exit_code, self.elapsed_ms);
        }

        match self.child.try_wait() {
            Ok(Some(es)) => {
                self.join_readers();
                self.exit_code = es.code();
                self.status = TaskStatus::Exited;
                self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
            }
            Ok(None) => {}
            Err(_) => {
                let _ = self.child.kill();
                let _ = self.child.wait();
                self.join_readers();
                self.status = TaskStatus::Failed;
                self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
            }
        }
        (self.status, self.exit_code, self.elapsed_ms)
    }

    pub fn read_chunks_since(&self, since_seq: u64) -> (Vec<TaskOutputChunk>, u64, bool) {
        let guard = self.output.lock().unwrap();
        let chunks = guard
            .chunks
            .iter()
            .filter(|c| c.seq > since_seq)
            .cloned()
            .collect();
        (chunks, guard.next_seq, guard.output_truncated)
    }

    pub fn collect_problems(&self) -> Vec<TaskProblem> {
        let Some(matcher) = &self.problem_matcher else {
            return Vec::new();
        };
        let guard = self.output.lock().unwrap();
        let mut combined = String::new();
        for c in &guard.chunks {
            combined.push_str(&c.text);
            if !c.text.ends_with('\n') {
                combined.push('\n');
            }
        }
        parse_task_problems(matcher, &combined)
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if self.status == TaskStatus::Running {
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.join_readers();
            self.status = TaskStatus::Cancelled;
            self.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
        }
    }
}

impl Drop for ManagedTaskProcess {
    fn drop(&mut self) {
        if self.status == TaskStatus::Running {
            self.cancel();
        } else {
            self.join_readers();
        }
    }
}

struct ManagedTaskEntry {
    run_id: String,
    plugin_id: String,
    task_id: String,
    package_generation: u64,
    process: ManagedTaskProcess,
}

impl ManagedTaskEntry {
    fn snapshot(&mut self, since_seq: u64) -> TaskPollSnapshot {
        let (status, exit_code, elapsed_ms) = self.process.poll_status();
        let (chunks, next_seq, output_truncated) = self.process.read_chunks_since(since_seq);
        let problems = if status != TaskStatus::Running {
            self.process.collect_problems()
        } else {
            Vec::new()
        };
        TaskPollSnapshot {
            ok: !matches!(status, TaskStatus::Failed | TaskStatus::TimedOut),
            run_id: self.run_id.clone(),
            plugin_id: self.plugin_id.clone(),
            task_id: self.task_id.clone(),
            status,
            exit_code,
            chunks,
            next_seq,
            output_truncated,
            elapsed_ms,
            problems,
            err: match status {
                TaskStatus::TimedOut => "task timed out".into(),
                TaskStatus::Cancelled => "task cancelled".into(),
                TaskStatus::Failed => "task execution failed".into(),
                _ => String::new(),
            },
        }
    }
}

#[derive(Default)]
pub struct TaskManager {
    next_seq: u64,
    active: BTreeMap<String, ManagedTaskEntry>,
    finished: VecDeque<TaskPollSnapshot>,
}

impl TaskManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    fn push_finished(&mut self, snap: TaskPollSnapshot) {
        self.finished.push_back(snap);
        while self.finished.len() > MAX_RETAINED_FINISHED_TASKS {
            self.finished.pop_front();
        }
    }

    fn sweep_finished(&mut self) {
        let mut done_ids = Vec::new();
        for (id, entry) in &mut self.active {
            let (status, _, _) = entry.process.poll_status();
            if status != TaskStatus::Running {
                done_ids.push(id.clone());
            }
        }
        for id in done_ids {
            if let Some(mut entry) = self.active.remove(&id) {
                let full = entry.snapshot(0);
                self.push_finished(full);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_task(
        &mut self,
        plugin_id: &str,
        package_generation: u64,
        spec: &TaskSpec,
        extra_args: &[String],
        granted: &BTreeSet<String>,
        allowed_commands: Option<&[&str]>,
        resolved_binary: Option<&Path>,
        workspace_root: &Path,
    ) -> Result<TaskPollSnapshot, Error> {
        self.sweep_finished();
        if self.active.len() >= MAX_CONCURRENT_TASKS {
            return Err(Error::Budget("concurrent tasks"));
        }
        let process = ManagedTaskProcess::spawn(
            spec,
            extra_args,
            granted,
            allowed_commands,
            resolved_binary,
            workspace_root,
        )?;
        self.next_seq = self.next_seq.saturating_add(1);
        let run_id = format!("ape-task-{}", self.next_seq);
        let mut entry = ManagedTaskEntry {
            run_id: run_id.clone(),
            plugin_id: plugin_id.to_string(),
            task_id: spec.id.clone(),
            package_generation,
            process,
        };
        let snap = entry.snapshot(0);
        self.active.insert(run_id, entry);
        Ok(snap)
    }

    pub fn poll_task(&mut self, run_id: &str, since_seq: u64) -> Option<TaskPollSnapshot> {
        if let Some(entry) = self.active.get_mut(run_id) {
            let snap = entry.snapshot(since_seq);
            if snap.status != TaskStatus::Running {
                if let Some(mut removed) = self.active.remove(run_id) {
                    let full = removed.snapshot(0);
                    self.push_finished(full);
                }
            }
            return Some(snap);
        }
        self.finished.iter().find(|s| s.run_id == run_id).map(|full| {
            let mut sliced = full.clone();
            sliced.chunks.retain(|c| c.seq > since_seq);
            sliced
        })
    }

    pub fn cancel_task(&mut self, run_id: &str) -> bool {
        if let Some(mut entry) = self.active.remove(run_id) {
            entry.process.cancel();
            let full = entry.snapshot(0);
            self.push_finished(full);
            true
        } else {
            false
        }
    }

    pub fn reconcile_catalog(&mut self, catalog: &Catalog) -> Vec<String> {
        let retired: Vec<String> = self
            .active
            .iter()
            .filter(|(_, entry)| !catalog.is_active(entry.package_generation))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &retired {
            if let Some(mut entry) = self.active.remove(id) {
                entry.process.cancel();
                let mut full = entry.snapshot(0);
                full.err = "plugin generation retired or revoked".into();
                self.push_finished(full);
            }
        }
        retired
    }

    pub fn shutdown_all(&mut self) {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            let _ = self.cancel_task(&id);
        }
    }
}
