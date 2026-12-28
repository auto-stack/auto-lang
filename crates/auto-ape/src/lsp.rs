use crate::abi::{require_capability, validate_action_edits, ActionEditBatch, TextEdit};
use crate::{Error, OutlineItem, MAX_OUTLINE_ITEMS, MAX_OUTLINE_TITLE_BYTES};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub const LANG_INTELLIGENCE_POINT: &str = "language.intelligence/v1";
pub const LANG_LSP_POINT: &str = "language.lsp/v1";
pub const CAP_PROCESS_LSP: &str = "process.lsp";

pub const MAX_COMPLETIONS: usize = 256;
pub const MAX_LSP_FRAME_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_LSP_SYMBOLS: usize = 1024;
pub const MAX_LSP_SYMBOL_DEPTH: usize = 16;
pub const MAX_LSP_LOCATIONS: usize = 512;
pub const MAX_LSP_TEXT_EDITS: usize = 256;
pub const MAX_MANAGED_LSP_SESSIONS: usize = 8;
pub const MAX_LSP_SKIPPED_NOTIFICATIONS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompletionItem {
    pub label: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub insert_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HoverInfo {
    pub contents: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IntelligenceResponse {
    pub base_revision: u64,
    #[serde(default)]
    pub completions: Vec<CompletionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<HoverInfo>,
    #[serde(default)]
    pub edits: Vec<TextEdit>,
}

pub fn validate_intelligence_response(
    text: &str,
    current_revision: u64,
    resp: &IntelligenceResponse,
) -> Result<(), Error> {
    if resp.base_revision != current_revision {
        return Err(Error::Conflict(format!(
            "stale intelligence base_revision {} != current {}",
            resp.base_revision, current_revision
        )));
    }
    if resp.completions.len() > MAX_COMPLETIONS {
        return Err(Error::Budget("completions"));
    }
    for item in &resp.completions {
        if item.label.trim().is_empty()
            || item.label.len() > 256
            || item.insert_text.len() > 4096
        {
            return Err(Error::Result);
        }
    }
    if let Some(hover) = &resp.hover {
        if hover.contents.len() > 8192 {
            return Err(Error::Budget("hover contents"));
        }
        if let (Some(s), Some(e)) = (hover.start, hover.end) {
            if s > e || e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
                return Err(Error::Result);
            }
        }
    }
    if !resp.edits.is_empty() {
        let batch = ActionEditBatch {
            base_revision: resp.base_revision,
            edits: resp.edits.clone(),
        };
        validate_action_edits(text, current_revision, &batch)?;
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LspServerSpec {
    pub id: String,
    pub language: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initialization_options: Option<serde_json::Value>,
}

pub(crate) fn contains_shell_metachar(s: &str) -> bool {
    s.bytes()
        .any(|b| matches!(b, b'|' | b'&' | b';' | b'>' | b'<' | b'$' | b'`' | b'\n' | b'\r' | b'\0'))
}

pub fn validate_lsp_server_spec(
    spec: &LspServerSpec,
    granted: Option<&BTreeSet<String>>,
    allowed_commands: Option<&[&str]>,
) -> Result<(), Error> {
    if let Some(perms) = granted {
        require_capability(perms, CAP_PROCESS_LSP)?;
    }
    if spec.id.is_empty()
        || spec.id.len() > 64
        || spec.language.is_empty()
        || spec.language.len() > 48
    {
        return Err(Error::Manifest("invalid lsp spec id or language".into()));
    }
    if spec.command.trim().is_empty()
        || spec.command.len() > 260
        || contains_shell_metachar(&spec.command)
        || spec.command.contains("..")
    {
        return Err(Error::Permission("unsafe lsp command".into()));
    }
    if let Some(allowlist) = allowed_commands {
        if !allowlist.iter().any(|&c| c == spec.command) {
            return Err(Error::Permission(format!(
                "lsp command `{}` not in host allowlist",
                spec.command
            )));
        }
    }
    if spec.args.len() > 32 {
        return Err(Error::Budget("lsp args"));
    }
    for arg in &spec.args {
        if arg.len() > 512 || contains_shell_metachar(arg) {
            return Err(Error::Permission("unsafe lsp argument".into()));
        }
    }
    if let Some(hex) = &spec.binary_sha256 {
        if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Error::Manifest("invalid lsp binary_sha256".into()));
        }
    }
    Ok(())
}

pub fn verify_binary_sha256(path: &Path, expected_hex: &str) -> Result<(), Error> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(&bytes);
    let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected_hex {
        return Err(Error::Integrity);
    }
    Ok(())
}

pub fn encode_lsp_frame(payload: &[u8]) -> Result<Vec<u8>, Error> {
    if payload.len() > MAX_LSP_FRAME_BYTES {
        return Err(Error::Budget("lsp frame"));
    }
    let header = format!("Content-Length: {}\r\n\r\n", payload.len());
    let mut out = Vec::with_capacity(header.len() + payload.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn read_lsp_frame_bounded<R: BufRead>(reader: &mut R) -> Result<Vec<u8>, Error> {
    let mut content_length: Option<usize> = None;
    // Bound the entire header too, including a peer that never terminates a line.
    let mut headers = reader.by_ref().take(8 * 1024);
    loop {
        let mut line = String::new();
        let n = headers.read_line(&mut line)?;
        if headers.limit() == 0 {
            return Err(Error::Budget("lsp headers"));
        }
        if n == 0 {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "lsp stream closed",
            )));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, val)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                let len = val
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| Error::Resource("invalid Content-Length".into()))?;
                if len > MAX_LSP_FRAME_BYTES {
                    return Err(Error::Budget("lsp frame"));
                }
                content_length = Some(len);
            }
        }
    }
    let len = content_length.ok_or_else(|| Error::Resource("missing Content-Length".into()))?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

/// Separate ownership of the OS process from pipe I/O. A host may interrupt a
/// worker blocked in initialize, a request, or a notification without waiting
/// for the worker's I/O lock. The owning process still reaps the child.
#[derive(Clone)]
pub struct LspInterrupt(Arc<Mutex<Child>>);

impl LspInterrupt {
    pub fn interrupt(&self) {
        let _ = self.0.lock().unwrap().kill();
    }

    pub fn is_alive(&self) -> bool {
        matches!(self.0.lock().unwrap().try_wait(), Ok(None))
    }
}

pub struct ManagedLspProcess {
    child: LspInterrupt,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    workspace_root: PathBuf,
}

impl ManagedLspProcess {
    pub fn spawn(
        spec: &LspServerSpec,
        granted: &BTreeSet<String>,
        allowed_commands: Option<&[&str]>,
        resolved_binary: Option<&Path>,
        workspace_root: &Path,
    ) -> Result<Self, Error> {
        validate_lsp_server_spec(spec, Some(granted), allowed_commands)?;
        let exe = resolved_binary.unwrap_or_else(|| Path::new(&spec.command));
        if let Some(expected) = &spec.binary_sha256 {
            verify_binary_sha256(exe, expected)?;
        }
        let canonical_ws = workspace_root.canonicalize()?;
        let mut cmd = Command::new(exe);
        cmd.args(&spec.args)
            .current_dir(&canonical_ws)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::Resource("missing lsp stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Resource("missing lsp stdout".into()))?;
        Ok(Self {
            child: LspInterrupt(Arc::new(Mutex::new(child))),
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            workspace_root: canonical_ws,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.0.lock().unwrap().id()
    }

    pub fn interrupt_handle(&self) -> LspInterrupt {
        self.child.clone()
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    pub fn is_alive(&mut self) -> bool {
        self.child.is_alive()
    }

    pub fn request(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let raw = serde_json::to_vec(&msg).map_err(|err| Error::Resource(err.to_string()))?;
        let frame = encode_lsp_frame(&raw)?;
        self.stdin.write_all(&frame)?;
        self.stdin.flush()?;

        for _ in 0..=MAX_LSP_SKIPPED_NOTIFICATIONS {
            let reply_bytes = read_lsp_frame_bounded(&mut self.stdout)?;
            let val: serde_json::Value =
                serde_json::from_slice(&reply_bytes).map_err(|err| Error::Resource(err.to_string()))?;
            let Some(resp_id) = val.get("id").and_then(|v| v.as_u64()) else {
                // Skip interleaved server notification (no "id").
                continue;
            };
            if resp_id != id {
                continue;
            }
            if let Some(err_obj) = val.get("error").filter(|v| !v.is_null()) {
                return Err(Error::Resource(format!("lsp error: {err_obj}")));
            }
            return Ok(val);
        }
        Err(Error::Budget("lsp skipped notifications"))
    }

    pub fn notify(&mut self, method: &str, params: serde_json::Value) -> Result<(), Error> {
        let msg = serde_json::json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let raw = serde_json::to_vec(&msg).map_err(|err| Error::Resource(err.to_string()))?;
        let frame = encode_lsp_frame(&raw)?;
        self.stdin.write_all(&frame)?;
        self.stdin.flush()?;
        Ok(())
    }

    pub fn initialize(
        &mut self,
        init_options: Option<serde_json::Value>,
    ) -> Result<serde_json::Value, Error> {
        let root_uri = encoded_file_uri(&self.workspace_root);
        let mut params = serde_json::json!({
            "processId": std::process::id(),
            "rootUri": root_uri,
            "capabilities": {
                "textDocument": {
                    "documentSymbol": { "hierarchicalDocumentSymbolSupport": true },
                    "definition": { "linkSupport": true },
                    "references": {},
                    "formatting": {}
                }
            }
        });
        if let Some(opts) = init_options {
            params["initializationOptions"] = opts;
        }
        let resp = self.request("initialize", params)?;
        self.notify("initialized", serde_json::json!({}))?;
        Ok(resp)
    }

    pub fn did_open(
        &mut self,
        uri: &str,
        language_id: &str,
        version: i64,
        text: &str,
    ) -> Result<(), Error> {
        self.notify(
            "textDocument/didOpen",
            serde_json::json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": language_id,
                    "version": version,
                    "text": text,
                }
            }),
        )
    }

    pub fn did_change(&mut self, uri: &str, version: i64, text: &str) -> Result<(), Error> {
        self.notify(
            "textDocument/didChange",
            serde_json::json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }]
            }),
        )
    }

    pub fn did_save(&mut self, uri: &str, text: Option<&str>) -> Result<(), Error> {
        let mut params = serde_json::json!({
            "textDocument": { "uri": uri }
        });
        if let Some(t) = text {
            params["text"] = serde_json::Value::String(t.to_string());
        }
        self.notify("textDocument/didSave", params)
    }

    pub fn did_close(&mut self, uri: &str) -> Result<(), Error> {
        self.notify(
            "textDocument/didClose",
            serde_json::json!({
                "textDocument": { "uri": uri }
            }),
        )
    }

    pub fn document_symbols(&mut self, uri: &str) -> Result<Vec<LspDocumentSymbol>, Error> {
        let resp = self.request(
            "textDocument/documentSymbol",
            serde_json::json!({ "textDocument": { "uri": uri } }),
        )?;
        let result = resp.get("result").unwrap_or(&serde_json::Value::Null);
        parse_lsp_document_symbols(result)
    }

    pub fn definition(&mut self, uri: &str, pos: LspPosition) -> Result<Vec<LspLocation>, Error> {
        let resp = self.request(
            "textDocument/definition",
            serde_json::json!({
                "textDocument": { "uri": uri },
                "position": { "line": pos.line, "character": pos.character }
            }),
        )?;
        let result = resp.get("result").unwrap_or(&serde_json::Value::Null);
        parse_lsp_locations(result)
    }

    pub fn references(
        &mut self,
        uri: &str,
        pos: LspPosition,
        include_declaration: bool,
    ) -> Result<Vec<LspLocation>, Error> {
        let resp = self.request(
            "textDocument/references",
            serde_json::json!({
                "textDocument": { "uri": uri },
                "position": { "line": pos.line, "character": pos.character },
                "context": { "includeDeclaration": include_declaration }
            }),
        )?;
        let result = resp.get("result").unwrap_or(&serde_json::Value::Null);
        parse_lsp_locations(result)
    }

    pub fn formatting(
        &mut self,
        uri: &str,
        tab_size: u32,
        insert_spaces: bool,
        text: &str,
        current_revision: u64,
    ) -> Result<ActionEditBatch, Error> {
        let resp = self.request(
            "textDocument/formatting",
            serde_json::json!({
                "textDocument": { "uri": uri },
                "options": { "tabSize": tab_size, "insertSpaces": insert_spaces }
            }),
        )?;
        let result = resp.get("result").unwrap_or(&serde_json::Value::Null);
        lsp_text_edits_to_action_batch(text, current_revision, result)
    }

    pub fn stop(&mut self) {
        let mut child = self.child.0.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for ManagedLspProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

// ── Typed LSP Coordinates, Symbols, Navigation, Formatting & Session Manager ──

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LspPosition {
    pub line: u32,
    pub character: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LspRange {
    pub start: LspPosition,
    pub end: LspPosition,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct LspDocumentSymbol {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub kind: u32,
    pub range: LspRange,
    pub selection_range: LspRange,
    #[serde(default)]
    pub children: Vec<LspDocumentSymbol>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct LspLocation {
    pub uri: String,
    pub range: LspRange,
}

/// The in-process symbol index uses raw path keys. Encode only at the LSP
/// wire boundary so names containing spaces, #, % or non-ASCII characters
/// remain unambiguous for a remote URI parser.
pub fn encoded_file_uri(path: &Path) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in path_to_file_uri(path).bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    if stripped.starts_with('/') {
        format!("file://{stripped}")
    } else {
        format!("file:///{stripped}")
    }
}

pub fn lsp_pos_to_byte_offset(text: &str, pos: LspPosition) -> Option<usize> {
    let target_line = pos.line as usize;
    let mut offset = 0usize;
    let mut line_idx = 0usize;
    let mut line_str_opt: Option<&str> = None;
    for seg in text.split('\n') {
        let line = seg.strip_suffix('\r').unwrap_or(seg);
        if line_idx == target_line {
            line_str_opt = Some(line);
            break;
        }
        offset += seg.len() + 1; // include '\n'
        line_idx += 1;
    }
    let line_str = match line_str_opt {
        Some(l) => l,
        None if target_line == line_idx && text.ends_with('\n') => {
            return (pos.character == 0).then_some(text.len());
        }
        None => return None,
    };

    let mut utf16_seen = 0u32;
    for (byte_i, ch) in line_str.char_indices() {
        if utf16_seen == pos.character {
            return Some(offset + byte_i);
        }
        let units = ch.len_utf16() as u32;
        if utf16_seen + units > pos.character {
            // Splits a UTF-16 surrogate pair.
            return None;
        }
        utf16_seen += units;
    }
    if utf16_seen == pos.character {
        Some(offset + line_str.len())
    } else {
        None
    }
}

pub fn byte_offset_to_lsp_pos(text: &str, byte_offset: usize) -> Option<LspPosition> {
    if byte_offset > text.len() || !text.is_char_boundary(byte_offset) {
        return None;
    }
    let prefix = &text[..byte_offset];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32;
    let line_start = prefix.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_prefix = prefix[line_start..].strip_suffix('\r').unwrap_or(&prefix[line_start..]);
    let character = line_prefix.encode_utf16().count() as u32;
    Some(LspPosition { line, character })
}

fn parse_pos(val: &serde_json::Value) -> Result<LspPosition, Error> {
    let line = val
        .get("line")
        .and_then(|v| v.as_u64())
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(Error::Result)?;
    let character = val
        .get("character")
        .and_then(|v| v.as_u64())
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(Error::Result)?;
    Ok(LspPosition { line, character })
}

fn parse_range(val: &serde_json::Value) -> Result<LspRange, Error> {
    let start = parse_pos(val.get("start").ok_or(Error::Result)?)?;
    let end = parse_pos(val.get("end").ok_or(Error::Result)?)?;
    Ok(LspRange { start, end })
}

fn parse_doc_symbol_node(
    val: &serde_json::Value,
    depth: usize,
    total: &mut usize,
) -> Result<LspDocumentSymbol, Error> {
    if depth > MAX_LSP_SYMBOL_DEPTH {
        return Err(Error::Budget("lsp symbol depth"));
    }
    *total += 1;
    if *total > MAX_LSP_SYMBOLS {
        return Err(Error::Budget("lsp symbols"));
    }
    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or(Error::Result)?
        .to_string();
    let kind = val.get("kind").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let detail = val
        .get("detail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    if let Some(loc_range) = val.get("location").and_then(|l| l.get("range")) {
        // Flat SymbolInformation fallback
        let range = parse_range(loc_range)?;
        return Ok(LspDocumentSymbol {
            name,
            detail,
            kind,
            range,
            selection_range: range,
            children: Vec::new(),
        });
    }

    let range = parse_range(val.get("range").ok_or(Error::Result)?)?;
    let selection_range = val
        .get("selectionRange")
        .map(parse_range)
        .transpose()?
        .unwrap_or(range);
    let mut children = Vec::new();
    if let Some(arr) = val.get("children").and_then(|v| v.as_array()) {
        for ch in arr {
            children.push(parse_doc_symbol_node(ch, depth + 1, total)?);
        }
    }
    Ok(LspDocumentSymbol {
        name,
        detail,
        kind,
        range,
        selection_range,
        children,
    })
}

pub fn parse_lsp_document_symbols(
    result: &serde_json::Value,
) -> Result<Vec<LspDocumentSymbol>, Error> {
    if result.is_null() {
        return Ok(Vec::new());
    }
    let arr = result.as_array().ok_or(Error::Result)?;
    let mut out = Vec::new();
    let mut total = 0usize;
    for item in arr {
        out.push(parse_doc_symbol_node(item, 1, &mut total)?);
    }
    Ok(out)
}

fn collect_outline_symbols(
    text: &str,
    symbols: &[LspDocumentSymbol],
    level: u8,
    out: &mut Vec<OutlineItem>,
) {
    for sym in symbols {
        if out.len() >= MAX_OUTLINE_ITEMS {
            return;
        }
        let title = sym.name.trim();
        if !title.is_empty() && title.len() <= MAX_OUTLINE_TITLE_BYTES {
            if let (Some(start), Some(end)) = (
                lsp_pos_to_byte_offset(text, sym.range.start),
                lsp_pos_to_byte_offset(text, sym.range.end),
            ) {
                if start < end && end <= text.len() {
                    out.push(OutlineItem {
                        title: title.to_string(),
                        level: level.clamp(1, 6),
                        start,
                        end,
                    });
                }
            }
        }
        if !sym.children.is_empty() {
            collect_outline_symbols(text, &sym.children, level.saturating_add(1).min(6), out);
        }
    }
}

pub fn project_lsp_symbols_to_outline(
    text: &str,
    symbols: &[LspDocumentSymbol],
) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    collect_outline_symbols(text, symbols, 1, &mut out);
    out.sort_by_key(|item| item.start);
    out.dedup_by_key(|item| item.start);
    out
}

fn parse_single_location(val: &serde_json::Value) -> Result<LspLocation, Error> {
    if let Some(target_uri) = val.get("targetUri").and_then(|v| v.as_str()) {
        // LocationLink
        let range_val = val
            .get("targetSelectionRange")
            .or_else(|| val.get("targetRange"))
            .ok_or(Error::Result)?;
        return Ok(LspLocation {
            uri: target_uri.to_string(),
            range: parse_range(range_val)?,
        });
    }
    let uri = val
        .get("uri")
        .and_then(|v| v.as_str())
        .ok_or(Error::Result)?
        .to_string();
    let range = parse_range(val.get("range").ok_or(Error::Result)?)?;
    Ok(LspLocation { uri, range })
}

pub fn parse_lsp_locations(result: &serde_json::Value) -> Result<Vec<LspLocation>, Error> {
    if result.is_null() {
        return Ok(Vec::new());
    }
    if result.is_object() {
        return Ok(vec![parse_single_location(result)?]);
    }
    let arr = result.as_array().ok_or(Error::Result)?;
    if arr.len() > MAX_LSP_LOCATIONS {
        return Err(Error::Budget("lsp locations"));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(parse_single_location(item)?);
    }
    Ok(out)
}

pub fn lsp_text_edits_to_action_batch(
    text: &str,
    current_revision: u64,
    result: &serde_json::Value,
) -> Result<ActionEditBatch, Error> {
    if result.is_null() {
        return Ok(ActionEditBatch {
            base_revision: current_revision,
            edits: Vec::new(),
        });
    }
    let arr = result.as_array().ok_or(Error::Result)?;
    if arr.len() > MAX_LSP_TEXT_EDITS {
        return Err(Error::Budget("lsp text edits"));
    }
    let mut edits = Vec::with_capacity(arr.len());
    for item in arr {
        let range = parse_range(item.get("range").ok_or(Error::Result)?)?;
        let new_text = item
            .get("newText")
            .and_then(|v| v.as_str())
            .ok_or(Error::Result)?
            .to_string();
        let start = lsp_pos_to_byte_offset(text, range.start).ok_or(Error::Result)?;
        let end = lsp_pos_to_byte_offset(text, range.end).ok_or(Error::Result)?;
        edits.push(TextEdit {
            start,
            end,
            new_text,
        });
    }
    edits.sort_by_key(|e| (e.start, e.end));
    let batch = ActionEditBatch {
        base_revision: current_revision,
        edits,
    };
    validate_action_edits(text, current_revision, &batch)?;
    Ok(batch)
}

struct LspSessionEntry {
    plugin_id: String,
    generation: u64,
    process: ManagedLspProcess,
    open_docs: BTreeMap<String, i64>,
}

#[derive(Default)]
pub struct LspSessionManager {
    sessions: BTreeMap<String, LspSessionEntry>,
}

impl LspSessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn session_key(plugin_id: &str, language: &str, workspace_root: &Path) -> String {
        let canon = workspace_root
            .canonicalize()
            .unwrap_or_else(|_| workspace_root.to_path_buf());
        format!("{plugin_id}::{language}::{}", canon.display())
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ensure_session(
        &mut self,
        plugin_id: &str,
        generation: u64,
        spec: &LspServerSpec,
        granted: &BTreeSet<String>,
        allowed_commands: Option<&[&str]>,
        resolved_binary: Option<&Path>,
        workspace_root: &Path,
    ) -> Result<&mut ManagedLspProcess, Error> {
        let key = Self::session_key(plugin_id, &spec.language, workspace_root);
        let reuse = match self.sessions.get_mut(&key) {
            Some(entry) => entry.generation == generation && entry.process.is_alive(),
            None => false,
        };
        if !reuse {
            if let Some(mut old) = self.sessions.remove(&key) {
                old.process.stop();
            }
            if self.sessions.len() >= MAX_MANAGED_LSP_SESSIONS {
                return Err(Error::Budget("lsp sessions"));
            }
            let mut proc = ManagedLspProcess::spawn(
                spec,
                granted,
                allowed_commands,
                resolved_binary,
                workspace_root,
            )?;
            proc.initialize(spec.initialization_options.clone())?;
            self.sessions.insert(
                key.clone(),
                LspSessionEntry {
                    plugin_id: plugin_id.to_string(),
                    generation,
                    process: proc,
                    open_docs: BTreeMap::new(),
                },
            );
        }
        Ok(&mut self.sessions.get_mut(&key).unwrap().process)
    }

    pub fn get_mut(&mut self, session_key: &str) -> Option<&mut ManagedLspProcess> {
        self.sessions.get_mut(session_key).map(|e| &mut e.process)
    }

    pub fn sync_document(
        &mut self,
        session_key: &str,
        uri: &str,
        language_id: &str,
        version: i64,
        text: &str,
    ) -> Result<(), Error> {
        let entry = self
            .sessions
            .get_mut(session_key)
            .ok_or_else(|| Error::Resource("lsp session not found".into()))?;
        match entry.open_docs.get(uri).copied() {
            None => {
                entry.process.did_open(uri, language_id, version, text)?;
                entry.open_docs.insert(uri.to_string(), version);
            }
            Some(prev) if version > prev => {
                entry.process.did_change(uri, version, text)?;
                entry.open_docs.insert(uri.to_string(), version);
            }
            Some(_) => {}
        }
        Ok(())
    }

    pub fn notify_save(
        &mut self,
        session_key: &str,
        uri: &str,
        text: Option<&str>,
    ) -> Result<bool, Error> {
        let Some(entry) = self.sessions.get_mut(session_key) else {
            return Ok(false);
        };
        entry.process.did_save(uri, text)?;
        Ok(true)
    }

    pub fn notify_close(&mut self, session_key: &str, uri: &str) -> Result<bool, Error> {
        let Some(entry) = self.sessions.get_mut(session_key) else {
            return Ok(false);
        };
        entry.open_docs.remove(uri);
        entry.process.did_close(uri)?;
        Ok(true)
    }

    pub fn reconcile_catalog(&mut self, catalog: &crate::store::Catalog) -> Vec<String> {
        let mut active_gens: BTreeMap<String, u64> = BTreeMap::new();
        for summary in catalog.summaries() {
            if summary.authorized {
                active_gens.insert(summary.id, summary.generation);
            }
        }
        let stale_keys: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, entry)| {
                active_gens.get(&entry.plugin_id).copied() != Some(entry.generation)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in &stale_keys {
            if let Some(mut entry) = self.sessions.remove(key) {
                entry.process.stop();
            }
        }
        stale_keys
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for k in keys {
            if let Some(mut entry) = self.sessions.remove(&k) {
                entry.process.stop();
            }
        }
    }
}

impl Drop for LspSessionManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}
