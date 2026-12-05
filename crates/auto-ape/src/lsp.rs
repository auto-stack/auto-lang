use crate::abi::{require_capability, validate_action_edits, ActionEditBatch, TextEdit};
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub const LANG_INTELLIGENCE_POINT: &str = "language.intelligence/v1";
pub const LANG_LSP_POINT: &str = "language.lsp/v1";
pub const CAP_PROCESS_LSP: &str = "process.lsp";

pub const MAX_COMPLETIONS: usize = 256;
pub const MAX_LSP_FRAME_BYTES: usize = 2 * 1024 * 1024;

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
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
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

pub struct ManagedLspProcess {
    child: Child,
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
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            workspace_root: canonical_ws,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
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
        let reply_bytes = read_lsp_frame_bounded(&mut self.stdout)?;
        serde_json::from_slice(&reply_bytes).map_err(|err| Error::Resource(err.to_string()))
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

    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ManagedLspProcess {
    fn drop(&mut self) {
        self.stop();
    }
}
