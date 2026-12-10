use axum::extract::ws::{Message, WebSocket};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use auto_host_runtime::{
    check_ace_project, start_ace_debug, AceCheckOutcome, AceCheckRequest, AceDebugRequest,
    AceEngineChoice, AceModuleSpec,
};

use super::controller::{resolve_ace_breakpoints, snapshot_to_debug_state, DebugCommand, DebugState, DebugStatus};
use crate::ace_runner::default_language_project_capabilities;
use crate::ace_runtime::ensure_ace_host;

/// Run a debug session over WebSocket backed by `auto_host_runtime::start_ace_debug`.
pub async fn run_debug_session(mut ws: WebSocket) {
    let source = match wait_for_source(&mut ws).await {
        Some(s) => s,
        None => return,
    };

    std::thread::spawn(move || {
        let rt =
            tokio::runtime::Runtime::new().expect("Failed to create tokio runtime for debugger");
        run_debug_thread(&rt, ws, &source);
    });
}

fn run_debug_thread(rt: &tokio::runtime::Runtime, mut ws: WebSocket, source: &str) {
    ensure_ace_host();
    let specs = [AceModuleSpec {
        package: "app",
        version: "1.0.0",
        id: "main",
        source,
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
            rt.block_on(async {
                let _ = send_json(
                    &mut ws,
                    serde_json::json!({ "type": "error", "message": format!("{other:?}") }),
                )
                .await;
            });
            return;
        }
    };

    let req = AceDebugRequest::simple(&specs, "app::main", &caps, &[]);
    let mut session = match start_ace_debug(AceEngineChoice::AceAV, &req) {
        Ok(s) => s,
        Err(e) => {
            rt.block_on(async {
                let _ = send_json(
                    &mut ws,
                    serde_json::json!({ "type": "error", "message": format!("{}: {}", e.code, e.message) }),
                )
                .await;
            });
            return;
        }
    };

    // ACE debug is source-level; emit empty disassembly payload to keep WS handshake intact.
    rt.block_on(async {
        let _ = send_json(
            &mut ws,
            serde_json::json!({ "type": "bytecode", "lines": [], "meta": serde_json::Value::Null }),
        )
        .await;
    });

    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<DebugCommand>();
    let (state_tx, state_rx) = tokio::sync::mpsc::channel::<DebugState>(16);
    let breakpoints = Arc::new(Mutex::new(HashSet::<u32>::new()));

    let initial = snapshot_to_debug_state(source, &session.snapshot());
    let _ = state_tx.blocking_send(initial);

    let relay_handle = rt.spawn(relay_task(ws, cmd_tx, state_rx, breakpoints.clone()));

    while let Ok(cmd) = cmd_rx.recv() {
        let bp_lines = breakpoints.lock().unwrap().clone();
        let resolved = resolve_ace_breakpoints(source, &bp_lines, &declarations);
        session.set_breakpoints(&resolved);

        let Some(ace_cmd) = cmd.to_ace() else {
            session.cancel();
            let final_snap = session.resume(auto_host_runtime::AceDebugCommand::Continue);
            let _ = state_tx.blocking_send(snapshot_to_debug_state(source, &final_snap));
            break;
        };
        let snap = session.resume(ace_cmd);
        let state = snapshot_to_debug_state(source, &snap);
        let finished = matches!(state.status, DebugStatus::Finished | DebugStatus::Error);
        if state_tx.blocking_send(state).is_err() || finished {
            break;
        }
    }
    session.close();

    rt.block_on(async {
        match tokio::time::timeout(std::time::Duration::from_secs(5), relay_handle).await {
            Ok(Ok(())) => tracing::debug!("Debug session: relay task finished gracefully"),
            Ok(Err(e)) => tracing::warn!("Debug session: relay task panicked: {:?}", e),
            Err(_) => tracing::warn!("Debug session: relay task timed out"),
        }
    });
}

async fn wait_for_source(ws: &mut WebSocket) -> Option<String> {
    while let Some(msg) = ws.recv().await {
        match msg {
            Ok(Message::Text(text)) => {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                    if json.get("type").and_then(|v| v.as_str()) == Some("debug.start") {
                        return json
                            .get("source")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                }
            }
            Ok(Message::Close(_)) | Err(_) => return None,
            _ => {}
        }
    }
    None
}

async fn relay_task(
    mut ws: WebSocket,
    cmd_tx: std::sync::mpsc::Sender<DebugCommand>,
    mut state_rx: tokio::sync::mpsc::Receiver<DebugState>,
    breakpoints: Arc<Mutex<HashSet<u32>>>,
) {
    loop {
        tokio::select! {
            state = state_rx.recv() => {
                match state {
                    Some(s) => {
                        let payload = serde_json::json!({
                            "type": "state",
                            "data": {
                                "status": match s.status {
                                    DebugStatus::Paused => "paused",
                                    DebugStatus::Running => "running",
                                    DebugStatus::Finished => "finished",
                                    DebugStatus::Error => "error",
                                },
                                "line": s.line,
                                "ip": s.ip,
                                "op": s.op,
                                "stack": s.stack,
                                "call_stack": s.call_stack,
                                "locals": s.locals,
                                "registers": s.registers,
                                "stdout": s.stdout,
                                "stderr": s.stderr,
                                "result": s.result,
                            }
                        });
                        if send_json(&mut ws, payload).await.is_err() {
                            break;
                        }
                        if matches!(s.status, DebugStatus::Finished | DebugStatus::Error) {
                            break;
                        }
                    }
                    None => break,
                }
            }
            msg = ws.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if handle_client_message(&text, &cmd_tx, &breakpoints).is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                }
            }
        }
    }
    let _ = ws.send(Message::Close(None)).await;
}

fn handle_client_message(
    text: &str,
    cmd_tx: &std::sync::mpsc::Sender<DebugCommand>,
    breakpoints: &Arc<Mutex<HashSet<u32>>>,
) -> Result<(), ()> {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|_| ())?;
    let msg_type = json.get("type").and_then(|v| v.as_str()).ok_or(())?;

    match msg_type {
        "command" => {
            let cmd = json.get("cmd").and_then(|v| v.as_str()).ok_or(())?;
            let debug_cmd = match cmd {
                "continue" => DebugCommand::Continue,
                "step" => DebugCommand::Step,
                "step_over" | "next" => DebugCommand::StepOver,
                "step_out" | "finish" => DebugCommand::StepOut,
                "stop" => DebugCommand::Stop,
                _ => return Err(()),
            };
            let is_stop = matches!(debug_cmd, DebugCommand::Stop);
            cmd_tx.send(debug_cmd).map_err(|_| ())?;
            if is_stop {
                return Err(());
            }
        }
        "breakpoints.set" => {
            let lines: Vec<u32> = json
                .get("lines")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_u64().map(|n| n as u32))
                        .collect()
                })
                .unwrap_or_default();
            let mut bp = breakpoints.lock().unwrap();
            bp.clear();
            bp.extend(lines);
        }
        _ => {}
    }

    Ok(())
}

async fn send_json(ws: &mut WebSocket, value: serde_json::Value) -> Result<(), axum::Error> {
    ws.send(Message::Text(value.to_string().into())).await
}
