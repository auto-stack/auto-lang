use auto_host_runtime::{
    AceBreakpoint, AceDebugCommand, AceDebugSnapshot, AceDebugStop, AceDeclaration,
    AceProjectOutcome, AceSpan,
};
use std::collections::HashSet;

/// Commands sent from the WebSocket session to the controller.
#[derive(Debug, Clone)]
pub enum DebugCommand {
    Continue,
    Step,
    StepOver,
    StepOut,
    Stop,
}

impl DebugCommand {
    pub fn to_ace(&self) -> Option<AceDebugCommand> {
        match self {
            DebugCommand::Continue => Some(AceDebugCommand::Continue),
            DebugCommand::Step => Some(AceDebugCommand::Step),
            DebugCommand::StepOver => Some(AceDebugCommand::StepOver),
            DebugCommand::StepOut => Some(AceDebugCommand::StepOut),
            DebugCommand::Stop => None,
        }
    }
}

/// Serializable debug state sent to the frontend when paused or finished.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DebugState {
    pub status: DebugStatus,
    pub line: u32,
    pub ip: usize,
    pub op: String,
    pub stack: Vec<String>,
    pub call_stack: Vec<CallFrameInfo>,
    pub locals: Vec<LocalInfo>,
    pub args: Vec<ArgInfo>,
    pub registers: RegisterInfo,
    pub stdout: String,
    pub stderr: String,
    pub result: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub enum DebugStatus {
    Paused,
    #[allow(dead_code)]
    Running,
    Finished,
    Error,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CallFrameInfo {
    pub fn_name: Option<String>,
    pub line: u32,
    pub return_ip: usize,
    pub bp: usize,
    pub n_args: usize,
    pub n_locals: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LocalInfo {
    pub index: usize,
    pub value: i32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ArgInfo {
    pub index: usize,
    pub value: i32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RegisterInfo {
    pub ip: usize,
    pub bp: usize,
    pub sp: usize,
}

/// Map a 0-based byte offset in `source` to a 1-based line number.
pub(crate) fn offset_to_line(source: &str, byte_offset: usize) -> u32 {
    let clamped = byte_offset.min(source.len());
    let mut line = 1u32;
    for (idx, b) in source.as_bytes().iter().take(clamped).enumerate() {
        let _ = idx;
        if *b == b'\n' {
            line += 1;
        }
    }
    line
}

/// Compute the `[start, end)` byte span for a 1-based line number in `source`.
pub(crate) fn line_byte_span(source: &str, target_line: u32) -> Option<AceSpan> {
    if target_line == 0 {
        return None;
    }
    let mut cur_line = 1u32;
    let mut line_start = 0usize;
    for (idx, b) in source.as_bytes().iter().enumerate() {
        if cur_line == target_line && *b == b'\n' {
            return Some(AceSpan {
                start: line_start as u64,
                end: (idx + 1) as u64,
            });
        }
        if *b == b'\n' {
            cur_line += 1;
            line_start = idx + 1;
        }
    }
    if cur_line == target_line && line_start <= source.len() {
        Some(AceSpan {
            start: line_start as u64,
            end: (source.len().max(line_start + 1)) as u64,
        })
    } else {
        None
    }
}

/// Map 1-based line numbers into `AceBreakpoint` entries against declarations from `check_ace_project`.
pub(crate) fn resolve_ace_breakpoints(
    source: &str,
    lines: &HashSet<u32>,
    declarations: &[AceDeclaration],
) -> Vec<AceBreakpoint> {
    let mut sorted_lines: Vec<u32> = lines.iter().copied().collect();
    sorted_lines.sort_unstable();
    sorted_lines
        .into_iter()
        .filter_map(|line| {
            let span = line_byte_span(source, line)?;
            let decl = declarations
                .iter()
                .filter(|d| d.module == "app::main")
                .filter_map(|d| {
                    let s = d.span?;
                    if s.start <= span.start {
                        Some((s.start, d))
                    } else {
                        None
                    }
                })
                .max_by_key(|(start, _)| *start)
                .map(|(_, d)| d)
                .or_else(|| {
                    declarations
                        .iter()
                        .find(|d| d.module == "app::main" && d.name == "main")
                })
                .or_else(|| declarations.iter().find(|d| d.module == "app::main"));
            let (module, symbol) = match decl {
                Some(d) => (d.module.clone(), d.symbol.clone()),
                None => ("app::main".to_string(), "d_main".to_string()),
            };
            Some(AceBreakpoint {
                module,
                symbol,
                span: Some(span),
            })
        })
        .collect()
}

pub(crate) fn outcome_summary(outcome: &AceProjectOutcome) -> (DebugStatus, Option<String>, Option<String>) {
    match outcome {
        AceProjectOutcome::Success { value, .. } => (
            DebugStatus::Finished,
            Some(format!("{value:?}")),
            None,
        ),
        AceProjectOutcome::Diagnostic {
            stage,
            code,
            message,
            ..
        } => (
            DebugStatus::Error,
            None,
            Some(format!("[{stage}:{code}] {message}")),
        ),
        AceProjectOutcome::Denied { code, message }
        | AceProjectOutcome::HostFailure { code, message } => (
            DebugStatus::Error,
            None,
            Some(format!("{code}: {message}")),
        ),
        AceProjectOutcome::ResourceDenied { kind, message } => (
            DebugStatus::Error,
            None,
            Some(format!("resource {kind}: {message}")),
        ),
        AceProjectOutcome::Cancelled => (DebugStatus::Finished, None, None),
    }
}

pub(crate) fn snapshot_to_debug_state(source: &str, snap: &AceDebugSnapshot) -> DebugState {
    let stop_label = match snap.stop {
        AceDebugStop::Entry => "entry",
        AceDebugStop::Breakpoint { .. } => "breakpoint",
        AceDebugStop::Step => "step",
        AceDebugStop::StepOver => "step_over",
        AceDebugStop::StepOut => "step_out",
        AceDebugStop::Finished => "finished",
    };

    let (status, result, err_msg) = match (&snap.stop, &snap.outcome) {
        (AceDebugStop::Finished, Some(outcome)) => outcome_summary(outcome),
        (AceDebugStop::Finished, None) => (DebugStatus::Finished, None, None),
        _ => (DebugStatus::Paused, None, None),
    };

    let current_line = snap
        .frames
        .last()
        .and_then(|f| f.span)
        .map(|sp| offset_to_line(source, sp.start as usize))
        .unwrap_or(0);

    let call_stack: Vec<CallFrameInfo> = snap
        .frames
        .iter()
        .map(|f| {
            let line = f
                .span
                .map(|sp| offset_to_line(source, sp.start as usize))
                .unwrap_or(0);
            CallFrameInfo {
                fn_name: Some(f.function.clone()),
                line,
                return_ip: 0,
                bp: 0,
                n_args: 0,
                n_locals: f.locals.len(),
            }
        })
        .collect();

    let mut stack = Vec::new();
    let mut locals = Vec::new();
    if let Some(top) = snap.frames.last() {
        for local in &top.locals {
            stack.push(format!("{} = {}", local.name, local.value));
            locals.push(LocalInfo {
                index: local.slot as usize,
                value: local.value.parse::<i32>().unwrap_or(0),
            });
        }
    }

    let n_locals = locals.len();
    DebugState {
        status,
        line: current_line,
        ip: snap.steps as usize,
        op: stop_label.to_string(),
        stack,
        call_stack,
        locals,
        args: Vec::new(),
        registers: RegisterInfo {
            ip: snap.steps as usize,
            bp: snap.frames.len(),
            sp: n_locals,
        },
        stdout: String::new(),
        stderr: err_msg.unwrap_or_default(),
        result,
    }
}
