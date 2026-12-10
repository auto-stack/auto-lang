// MCP Server — JSON-RPC router + tool dispatch
//
// Legacy session execution paths return `ace.mcp/vm-retired`; syntax/outline
// inspection parses via `ace_core::source::parser::parse_program` (PLAN-1319).

use auto_host_runtime::mcp::protocol::*;
use auto_host_runtime::mcp::session_manager::SessionManager;
use serde_json::json;

pub struct McpServer {
    sessions: SessionManager,
    initialized: bool,
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            sessions: SessionManager::new(),
            initialized: false,
        }
    }

    /// Run the MCP server loop. Reads from stdin, writes to stdout.
    pub fn run(&mut self) {
        eprintln!("MCP: AutoVM MCP server starting (stdio transport)");
        while let Some(req) = read_message() {
            let response = self.handle_request(req);
            write_response(&response);
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
        eprintln!("MCP: server shutting down (stdin closed)");
    }

    fn handle_request(&mut self, req: JsonRpcRequest) -> JsonRpcResponse {
        match req.method.as_str() {
            "initialize" => {
                self.initialized = true;
                JsonRpcResponse::success(
                    req.id,
                    serde_json::to_value(InitializeResult {
                        protocol_version: "2024-11-05".into(),
                        capabilities: ServerCapabilities {
                            tools: ToolCapabilities {},
                        },
                        server_info: ServerInfo {
                            name: "autovm".into(),
                            version: "0.1.0".into(),
                        },
                    })
                    .unwrap(),
                )
            }
            "notifications/initialized" => JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id: None,
                result: Some(json!({})),
                error: None,
            },
            "ping" => JsonRpcResponse::success(req.id, json!({})),
            "tools/list" => JsonRpcResponse::success(
                req.id,
                json!({
                    "tools": self.tool_definitions()
                }),
            ),
            "tools/call" => {
                let params: ToolCallParams =
                    match serde_json::from_value(req.params.unwrap_or(json!({}))) {
                        Ok(p) => p,
                        Err(e) => {
                            return JsonRpcResponse::success(
                                req.id,
                                serde_json::to_value(ToolResult::error(format!(
                                    "Invalid tool call params: {}",
                                    e
                                )))
                                .unwrap(),
                            );
                        }
                    };
                let result = self.dispatch_tool(&params.name, params.arguments);
                JsonRpcResponse::success(req.id, serde_json::to_value(result).unwrap())
            }
            _ => {
                JsonRpcResponse::error(req.id, -32601, format!("Method not found: {}", req.method))
            }
        }
    }

    pub fn tool_definitions(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "auto_session_create".into(),
                description: "Create a new AutoVM session with isolated execution state. Returns session_id for use in subsequent calls.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "sandbox": { "type": "boolean", "default": false, "description": "Enable sandbox mode (no file I/O, no network)" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_evaluate".into(),
                description: "Execute Auto code in the session. Can define functions/types, evaluate expressions, or run statements. Returns the result value, type, and any diagnostics.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["session_id", "code"],
                    "properties": {
                        "session_id": { "type": "string" },
                        "code": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_reset".into(),
                description: "Reset session state cleanly without creating a new session ID.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["session_id"],
                    "properties": {
                        "session_id": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_inspect".into(),
                description: "Inspect defined symbols (variables, functions, types) and state in the session.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["session_id"],
                    "properties": {
                        "session_id": { "type": "string" },
                        "kind": { "type": "string", "enum": ["vars", "fns", "types", "all"], "default": "all" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_typecheck".into(),
                description: "Typecheck and parse code without executing it. Useful for pre-flight validation.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["code"],
                    "properties": {
                        "code": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_patch".into(),
                description: "Patch/replace an existing definition in the session without resetting everything.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["session_id", "old_name", "new_code"],
                    "properties": {
                        "session_id": { "type": "string" },
                        "old_name": { "type": "string" },
                        "new_code": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "auto_snapshot".into(),
                description: "Export clean, compilable Auto source file from all definitions in the session.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["session_id"],
                    "properties": {
                        "session_id": { "type": "string" }
                    }
                }),
            },
        ]
    }

    fn dispatch_tool(&mut self, name: &str, args: serde_json::Value) -> ToolResult {
        match name {
            "auto_session_create" => self.tool_session_create(args),
            "auto_evaluate" => self.tool_evaluate(args),
            "auto_reset" => self.tool_reset(args),
            "auto_inspect" => self.tool_inspect(args),
            "auto_typecheck" => self.tool_typecheck(args),
            "auto_patch" => self.tool_patch(args),
            "auto_snapshot" => self.tool_snapshot(args),
            _ => ToolResult::error(format!("Unknown tool: {}", name)),
        }
    }

    fn tool_session_create(&mut self, args: serde_json::Value) -> ToolResult {
        let sandbox = args
            .get("sandbox")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let session_id = self.sessions.create(sandbox);
        ToolResult::text(
            serde_json::to_string(&json!({
                "session_id": session_id,
                "sandbox": sandbox,
                "status": "ready"
            }))
            .unwrap(),
        )
    }

    fn tool_evaluate(&mut self, args: serde_json::Value) -> ToolResult {
        let session_id = match args.get("session_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return ToolResult::error("Missing required parameter: session_id"),
        };
        let _code = match args.get("code").and_then(|v| v.as_str()) {
            Some(c) => c.to_string(),
            None => return ToolResult::error("Missing required parameter: code"),
        };
        if !self.sessions.exists(&session_id) {
            return ToolResult::error(format!("Session not found: {}", session_id));
        }
        ToolResult::error("ace.mcp/vm-retired: legacy AutoVM MCP execution retired by PLAN-1317")
    }

    fn tool_reset(&mut self, args: serde_json::Value) -> ToolResult {
        let session_id = match args.get("session_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return ToolResult::error("Missing required parameter: session_id"),
        };
        if self.sessions.reset(&session_id) {
            ToolResult::text(
                serde_json::to_string(&json!({
                    "session_id": session_id,
                    "status": "reset"
                }))
                .unwrap(),
            )
        } else {
            ToolResult::error(format!("Session not found: {}", session_id))
        }
    }

    fn tool_inspect(&self, args: serde_json::Value) -> ToolResult {
        let session_id = match args.get("session_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return ToolResult::error("Missing required parameter: session_id"),
        };
        if !self.sessions.exists(&session_id) {
            return ToolResult::error(format!("Session not found: {}", session_id));
        }
        ToolResult::error("ace.mcp/vm-retired: legacy AutoVM MCP inspection retired by PLAN-1317")
    }

    fn tool_typecheck(&self, args: serde_json::Value) -> ToolResult {
        let code = match args.get("code").and_then(|v| v.as_str()) {
            Some(c) => c.to_string(),
            None => return ToolResult::error("Missing required parameter: code"),
        };

        match ace_core::source::parser::parse_program(&code) {
            Ok(program) => {
                let mut symbols = Vec::new();
                for item in &program.items {
                    match item {
                        ace_core::source::ast::Item::Fn(f) if !f.script => {
                            symbols.push(json!({
                                "kind": "function",
                                "name": f.name.name,
                                "params": f.params.len(),
                                "return_type": format!("{:?}", f.ret)
                            }));
                        }
                        ace_core::source::ast::Item::Type(t) => {
                            symbols.push(json!({
                                "kind": "type",
                                "name": t.name.name,
                                "fields": t.fields.len()
                            }));
                        }
                        ace_core::source::ast::Item::Enum(e) => {
                            symbols.push(json!({
                                "kind": "enum",
                                "name": e.name.name,
                                "variants": e.arms.len()
                            }));
                        }
                        _ => {}
                    }
                }
                let imports: Vec<String> = code
                    .lines()
                    .filter_map(|line| {
                        let t = line.trim();
                        t.strip_prefix("use ")
                            .map(|rest| rest.trim().to_string())
                    })
                    .collect();

                ToolResult::text(
                    serde_json::to_string(&json!({
                        "status": "ok",
                        "valid": true,
                        "symbols": symbols,
                        "imports": imports,
                        "diagnostics": []
                    }))
                    .unwrap(),
                )
            }
            Err(diag) => ToolResult::text(
                serde_json::to_string(&json!({
                    "status": "error",
                    "valid": false,
                    "symbols": [],
                    "imports": [],
                    "diagnostics": [{
                        "severity": "error",
                        "message": format!("{}: {} ({})", diag.stage.as_str(), diag.message, diag.code)
                    }]
                }))
                .unwrap(),
            ),
        }
    }

    fn tool_patch(&mut self, args: serde_json::Value) -> ToolResult {
        let session_id = match args.get("session_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return ToolResult::error("Missing required parameter: session_id"),
        };
        let old_name = match args.get("old_name").and_then(|v| v.as_str()) {
            Some(n) => n.to_string(),
            None => return ToolResult::error("Missing required parameter: old_name"),
        };
        let new_code = match args.get("new_code").and_then(|v| v.as_str()) {
            Some(c) => c.to_string(),
            None => return ToolResult::error("Missing required parameter: new_code"),
        };

        if !self.sessions.exists(&session_id) {
            return ToolResult::error(format!("Session not found: {}", session_id));
        }

        let source = match self.sessions.get_source(&session_id) {
            Some(s) => s,
            None => return ToolResult::error("No source history for session"),
        };

        let patched = patch_replace_definition(&source, &old_name, &new_code);

        if let Err(diag) = ace_core::source::parser::parse_program(&patched) {
            return ToolResult::text(
                serde_json::to_string(&json!({
                    "status": "error",
                    "message": "Patched code has syntax errors",
                    "diagnostics": [{
                        "severity": "error",
                        "message": format!("{}: {} ({})", diag.stage.as_str(), diag.message, diag.code)
                    }]
                }))
                .unwrap(),
            );
        }

        self.sessions.rebuild_with_source(&session_id, &patched);

        ToolResult::error(
            "ace.mcp/vm-retired: legacy AutoVM MCP execution retired by PLAN-1317",
        )
    }

    fn tool_snapshot(&self, args: serde_json::Value) -> ToolResult {
        let session_id = match args.get("session_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return ToolResult::error("Missing required parameter: session_id"),
        };

        match self.sessions.get_source(&session_id) {
            Some(source) => {
                if source.is_empty() {
                    return ToolResult::text(
                        serde_json::to_string(&json!({
                            "status": "ok",
                            "source": "",
                            "lines": 0,
                            "message": "Session is empty (no code executed yet)"
                        }))
                        .unwrap(),
                    );
                }

                let lines = source.lines().count();
                ToolResult::text(
                    serde_json::to_string(&json!({
                        "status": "ok",
                        "source": source,
                        "lines": lines
                    }))
                    .unwrap(),
                )
            }
            None => ToolResult::error(format!("Session not found: {}", session_id)),
        }
    }
}

fn patch_replace_definition(source: &str, old_name: &str, new_code: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let keywords = ["fn", "type", "enum", "spec", "ext"];

    let mut start_line = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        for kw in &keywords {
            let prefix = format!("{} {}", kw, old_name);
            if trimmed.starts_with(&prefix) {
                let after = &trimmed[prefix.len()..];
                if after.is_empty()
                    || after.starts_with('(')
                    || after.starts_with(' ')
                    || after.starts_with('{')
                    || after.starts_with('<')
                {
                    start_line = Some(i);
                    break;
                }
            }
        }
        if start_line.is_some() {
            break;
        }
    }

    let start = match start_line {
        Some(i) => i,
        None => {
            return format!("{}\n\n{}", source, new_code);
        }
    };

    let mut depth = 0i32;
    let mut end_line = start;
    let mut found_open = false;
    for i in start..lines.len() {
        for ch in lines[i].chars() {
            match ch {
                '{' => {
                    depth += 1;
                    found_open = true;
                }
                '}' => {
                    depth -= 1;
                }
                _ => {}
            }
        }
        if found_open && depth <= 0 {
            end_line = i;
            break;
        }
        if !found_open && i > start {
            break;
        }
    }

    let mut result = String::new();
    for line in &lines[..start] {
        result.push_str(line);
        result.push('\n');
    }
    result.push_str(new_code);
    result.push('\n');
    for line in &lines[end_line + 1..] {
        result.push_str(line);
        result.push('\n');
    }
    result.trim_end().to_string()
}
