use auto_host_runtime::AceDebugSnapshot;

use crate::debugger::controller::{snapshot_to_debug_state, DebugStatus};

/// Commands sent from the HTTP API to the ACE debug session.
#[derive(Debug, Clone)]
pub enum AgentDebugCommand {
    Continue,
    Step,
    StepOver,
    StepOut,
    Stop,
}

impl AgentDebugCommand {
    pub fn to_ace(&self) -> Option<auto_host_runtime::AceDebugCommand> {
        match self {
            AgentDebugCommand::Continue => Some(auto_host_runtime::AceDebugCommand::Continue),
            AgentDebugCommand::Step => Some(auto_host_runtime::AceDebugCommand::Step),
            AgentDebugCommand::StepOver => Some(auto_host_runtime::AceDebugCommand::StepOver),
            AgentDebugCommand::StepOut => Some(auto_host_runtime::AceDebugCommand::StepOut),
            AgentDebugCommand::Stop => None,
        }
    }
}

/// Serializable state for AI Agent consumption.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentDebugState {
    pub status: AgentDebugStatus,
    pub line: u32,
    pub ip: usize,
    pub op: String,
    pub stack: Vec<String>,
    pub call_stack: Vec<AgentCallFrameInfo>,
    pub locals: Vec<AgentLocalInfo>,
    pub args: Vec<AgentArgInfo>,
    pub registers: AgentRegisterInfo,
    pub stdout: String,
    pub stderr: String,
    pub result: Option<String>,
    /// Runtime error message if status is Error
    pub error: Option<String>,
    /// Source code lines around the current pause point for context
    pub source_context: Option<AgentSourceContext>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentSourceContext {
    pub current_line: u32,
    pub lines: Vec<AgentSourceLine>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentSourceLine {
    pub line_number: u32,
    pub text: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[allow(dead_code)]
pub enum AgentDebugStatus {
    Paused,
    Running,
    Finished,
    Error,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentCallFrameInfo {
    pub fn_name: Option<String>,
    pub line: u32,
    pub return_ip: usize,
    pub bp: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentLocalInfo {
    pub index: usize,
    pub value: i32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentArgInfo {
    pub index: usize,
    pub value: i32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AgentRegisterInfo {
    pub ip: usize,
    pub bp: usize,
    pub sp: usize,
}

pub(crate) fn snapshot_to_agent_state(
    source: &str,
    snap: &AceDebugSnapshot,
    source_lines: &[String],
) -> AgentDebugState {
    let base = snapshot_to_debug_state(source, snap);
    let status = match base.status {
        DebugStatus::Paused => AgentDebugStatus::Paused,
        DebugStatus::Running => AgentDebugStatus::Running,
        DebugStatus::Finished => AgentDebugStatus::Finished,
        DebugStatus::Error => AgentDebugStatus::Error,
    };
    let error = if matches!(status, AgentDebugStatus::Error) && !base.stderr.is_empty() {
        Some(base.stderr.clone())
    } else {
        None
    };

    AgentDebugState {
        status,
        line: base.line,
        ip: base.ip,
        op: base.op,
        stack: base.stack,
        call_stack: base
            .call_stack
            .into_iter()
            .map(|f| AgentCallFrameInfo {
                fn_name: f.fn_name,
                line: f.line,
                return_ip: f.return_ip,
                bp: f.bp,
            })
            .collect(),
        locals: base
            .locals
            .into_iter()
            .map(|l| AgentLocalInfo {
                index: l.index,
                value: l.value,
            })
            .collect(),
        args: Vec::new(),
        registers: AgentRegisterInfo {
            ip: base.registers.ip,
            bp: base.registers.bp,
            sp: base.registers.sp,
        },
        stdout: base.stdout,
        stderr: base.stderr,
        result: base.result,
        error,
        source_context: build_source_context(base.line, source_lines),
    }
}

fn build_source_context(line: u32, source_lines: &[String]) -> Option<AgentSourceContext> {
    if line == 0 || source_lines.is_empty() {
        return None;
    }
    let center = line as usize;
    let start = center.saturating_sub(3).max(1);
    let end = (center + 3).min(source_lines.len());
    let lines: Vec<AgentSourceLine> = (start..=end)
        .map(|ln| AgentSourceLine {
            line_number: ln as u32,
            text: source_lines.get(ln - 1).cloned().unwrap_or_default(),
            is_current: ln == center,
        })
        .collect();
    Some(AgentSourceContext {
        current_line: line,
        lines,
    })
}
