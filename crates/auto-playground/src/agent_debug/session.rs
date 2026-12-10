use auto_host_runtime::{
    check_ace_project, start_ace_debug, AceCheckOutcome, AceCheckRequest, AceDebugRequest,
    AceEngineChoice, AceModuleSpec,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::controller::{
    snapshot_to_agent_state, AgentDebugCommand, AgentDebugState, AgentDebugStatus,
};
use crate::ace_runner::default_language_project_capabilities;
use crate::ace_runtime::ensure_ace_host;
use crate::debugger::controller::resolve_ace_breakpoints;

/// A single Agent debug session running an ACE debug session on a dedicated OS thread.
#[derive(Clone)]
pub struct AgentDebugSession {
    #[allow(dead_code)]
    pub id: String,
    pub cmd_tx: std::sync::mpsc::Sender<AgentDebugCommand>,
    pub state_rx: tokio::sync::watch::Receiver<AgentDebugState>,
    pub breakpoints: Arc<Mutex<HashSet<u32>>>,
    pub created_at: Instant,
}

impl AgentDebugSession {
    /// Spawn a new ACE debug session in a dedicated OS thread.
    pub fn spawn(id: String, source: String) -> Result<(Self, Vec<serde_json::Value>), String> {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<AgentDebugCommand>();
        let initial_state = AgentDebugState {
            status: AgentDebugStatus::Running,
            line: 0,
            ip: 0,
            op: String::new(),
            stack: Vec::new(),
            call_stack: Vec::new(),
            locals: Vec::new(),
            args: Vec::new(),
            registers: super::controller::AgentRegisterInfo {
                ip: 0,
                bp: 0,
                sp: 0,
            },
            stdout: String::new(),
            stderr: String::new(),
            result: None,
            error: None,
            source_context: None,
        };
        let (state_tx, state_rx) = tokio::sync::watch::channel(initial_state);
        let (compile_tx, compile_rx) = std::sync::mpsc::channel();
        let breakpoints = Arc::new(Mutex::new(HashSet::<u32>::new()));
        let thread_breakpoints = breakpoints.clone();

        std::thread::spawn(move || {
            ensure_ace_host();
            let specs = [AceModuleSpec {
                package: "app",
                version: "1.0.0",
                id: "main",
                source: &source,
            }];
            let caps = default_language_project_capabilities();
            let check = check_ace_project(
                AceEngineChoice::AceAV,
                &AceCheckRequest {
                    modules: &specs,
                    entry_module: "app::main",
                    capabilities: &caps,
                    cancel: None,
                },
            );
            let declarations = match check.outcome {
                AceCheckOutcome::Clean => check.declarations,
                other => {
                    let _ = compile_tx.send(Err(format!("{other:?}")));
                    return;
                }
            };

            let req = AceDebugRequest::simple(&specs, "app::main", &caps, &[]);
            let mut session = match start_ace_debug(AceEngineChoice::AceAV, &req) {
                Ok(s) => s,
                Err(e) => {
                    let _ = compile_tx.send(Err(format!("{}: {}", e.code, e.message)));
                    return;
                }
            };

            let source_lines: Vec<String> = source.lines().map(|s| s.to_string()).collect();
            let initial = snapshot_to_agent_state(&source, &session.snapshot(), &source_lines);
            let _ = state_tx.send(initial);
            let _ = compile_tx.send(Ok(Vec::<serde_json::Value>::new()));

            while let Ok(cmd) = cmd_rx.recv() {
                let bp_lines = thread_breakpoints.lock().unwrap().clone();
                let resolved = resolve_ace_breakpoints(&source, &bp_lines, &declarations);
                session.set_breakpoints(&resolved);

                let Some(ace_cmd) = cmd.to_ace() else {
                    session.cancel();
                    let snap = session.resume(auto_host_runtime::AceDebugCommand::Continue);
                    let _ = state_tx.send(snapshot_to_agent_state(&source, &snap, &source_lines));
                    break;
                };
                let snap = session.resume(ace_cmd);
                let next = snapshot_to_agent_state(&source, &snap, &source_lines);
                let finished = matches!(
                    next.status,
                    AgentDebugStatus::Finished | AgentDebugStatus::Error
                );
                let _ = state_tx.send(next);
                if finished {
                    break;
                }
            }
            session.close();
        });

        let bytecode_json = compile_rx
            .recv()
            .map_err(|_| "Compile thread panicked".to_string())?
            .map_err(|e| format!("Compile error: {e}"))?;

        let session = Self {
            id,
            cmd_tx,
            state_rx,
            breakpoints,
            created_at: Instant::now(),
        };

        Ok((session, bytecode_json))
    }
}
