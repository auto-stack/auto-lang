//! PLAN-1462: M5 LSP, AGE, and Component host-session joint integration.
//!
//! Callable host-session adapter built over:
//!   * PLAN-1458 `M5PS/1` persistent project-check session (`m5-project-session`),
//!   * PLAN-1450 `M4CE/1` checked-event producer (`m4-checked-events`), and
//!   * in-process `ace-av-core` execution of real published ABC snapshots.
//!
//! Responsibilities & boundaries:
//!   * Never uses pre-baked replay text as a fake producer; every check passes
//!     through a real `m5-project-session` process and/or real `m4-checked-events`
//!     process against explicitly prepared artifacts.
//!   * Never launches `cargo` or `rustc` inside daily tests: missing or corrupt
//!     prerequisites fail immediately with a named `PREPARATION MISSING/STALE`
//!     error.
//!   * Correlates request ID, project file set, document version/epoch, session
//!     check generation (`seq`), explicit read-only `hold` tokens, checked events,
//!     and last-known-good snapshots across all three host adapters (LSP, AGE,
//!     Component).
//!   * Strictly separates checking from execution authority: a passing `M5PS/1`
//!     or `M4CE/1` result NEVER grants execution authorization; execution requires
//!     an explicit matching `HostExecPermit`.
//!   * Leaves the default RACE product path completely unchanged when AACE is not
//!     explicitly selected.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ace_av_core::contract::{ExecOutcome, Value as AvValue};
use ace_av_core::mir::{MirGlobal, MirType};
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::{CancelFlag, ExecLimits};
use auto_host_runtime::service_diagnostic::{
    byte_span_to_utf16_range, validate_correlation, validate_envelope, ByteSpan,
    ExpectedCorrelation, PublishIntent, RequestCorrelation, ServiceDiagItem, ServiceDiagSource,
    ServiceDiagnosticEnvelope, ServiceTerminalKind, SERVICE_DIAGNOSTIC_SCHEMA,
    SERVICE_DIAGNOSTIC_VERSION,
};
use serde_json::{json, Value as Json};

pub const M5PS_PROTOCOL: &str = "M5PS/1";
pub const M4CE_PROTOCOL: &str = "M4CE/1";
pub const M4CE_CHECKER: &str = "m4ce-event/1";
pub const IMPL_AACE: &str = "aace";
pub const CONFIG_ORDINARY: &str = "rules-v1";
pub const CONFIG_COMPONENT: &str = "rules-age-component-v1";

// ---------------------------------------------------------------------------
// Utility helpers: escaping, UTF-16 position oracle, digests, scratch dirs
// ---------------------------------------------------------------------------

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn escape_field(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            _ => out.push(b),
        }
    }
    out
}

fn unescape_field(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let next = bytes
            .get(i + 1)
            .copied()
            .ok_or_else(|| "bad-escape".to_string())?;
        out.push(match next {
            b'\\' => b'\\',
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            _ => return Err("bad-escape".into()),
        });
        i += 2;
    }
    Ok(out)
}

fn push_record(out: &mut Vec<u8>, fields: &[&[u8]]) {
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(b'\t');
        }
        out.extend(escape_field(field));
    }
    out.push(b'\n');
}

fn push_str_record(out: &mut Vec<u8>, fields: &[&str]) {
    let bytes: Vec<&[u8]> = fields.iter().map(|s| s.as_bytes()).collect();
    push_record(out, &bytes);
}

fn parse_record(line: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\\' => {
                if i + 1 >= line.len() {
                    return Err("bad-escape".into());
                }
                i += 2;
            }
            b'\t' => {
                fields.push(unescape_field(&line[start..i])?);
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    fields.push(unescape_field(&line[start..])?);
    Ok(fields)
}

/// Independent UTF-16 (line, character) position oracle computed strictly from
/// author UTF-8 bytes (same convention as LSP / UI-289 / UI-292).
pub fn utf16_position(source: &str, byte_offset: usize) -> Result<(u64, u64), String> {
    if byte_offset > source.len() || !source.is_char_boundary(byte_offset) {
        return Err(format!(
            "utf16-position: invalid byte offset {byte_offset} for len {}",
            source.len()
        ));
    }
    let mut line: u64 = 0;
    let mut col: u64 = 0;
    let prefix = &source[..byte_offset];
    let mut chars = prefix.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            line += 1;
            col = 0;
        } else if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += ch.len_utf16() as u64;
        }
    }
    Ok((line, col))
}

pub fn utf16_range(source: &str, start: usize, end: usize) -> Result<(u64, u64, u64, u64), String> {
    if end < start {
        return Err(format!("utf16-range: inverted range {start}..{end}"));
    }
    let (sl, sc) = utf16_position(source, start)?;
    let (el, ec) = utf16_position(source, end)?;
    Ok((sl, sc, el, ec))
}

fn default_scratch_root() -> PathBuf {
    std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub struct ScratchDir(PathBuf);

impl ScratchDir {
    pub fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = default_scratch_root().join(format!(
            "m5hs-{tag}-{}-{stamp}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|e| panic!("create scratch {}: {e}", dir.display()));
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// Prepared tool / frontend / Gen1 validation (zero implicit compilation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedFrontend {
    pub dir: PathBuf,
    pub config: String,
    pub identity: String,
}

impl PreparedFrontend {
    pub fn load_m5ps(dir: &Path, expected_config: &str) -> Result<Self, String> {
        if !dir.is_dir() {
            return Err(format!(
                "PREPARATION MISSING: M5PS frontend directory `{}` does not exist",
                dir.display()
            ));
        }
        let manifest_path = dir.join("MANIFEST");
        let identity_path = dir.join("IDENTITY");
        let driver_path = dir.join("session-driver");
        let manifest = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("PREPARATION MISSING: {}: {e}", manifest_path.display()))?;
        let identity = std::fs::read_to_string(&identity_path)
            .map_err(|e| format!("PREPARATION MISSING: {}: {e}", identity_path.display()))?
            .trim()
            .to_string();
        if !driver_path.is_file() {
            return Err(format!(
                "PREPARATION MISSING: session-driver missing in `{}`",
                dir.display()
            ));
        }
        let expected_id = blake3::hash(format!("m5ps/native-frontend/1|{manifest}").as_bytes())
            .to_hex()
            .to_string();
        if !is_hex64(&identity) || identity != expected_id {
            return Err(format!(
                "PREPARATION CORRUPT: M5PS frontend `{}` IDENTITY does not match MANIFEST",
                dir.display()
            ));
        }
        let config = manifest
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .find(|(k, _)| *k == "config")
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| CONFIG_ORDINARY.to_string());
        if config != expected_config {
            return Err(format!(
                "PREPARATION STALE: expected M5PS config `{expected_config}`, got `{config}` in `{}`",
                dir.display()
            ));
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            config,
            identity,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M4ceIdentity {
    pub compiler: String,
    pub package: String,
    pub checker: String,
}

impl M4ceIdentity {
    pub fn read_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            format!(
                "PREPARATION MISSING: M4CE identity `{}`: {e}",
                path.display()
            )
        })?;
        let doc: Json = serde_json::from_str(&text).map_err(|e| {
            format!(
                "PREPARATION CORRUPT: M4CE identity `{}`: {e}",
                path.display()
            )
        })?;
        let obj = doc.get("identity").unwrap_or(&doc);
        let field = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(Json::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("PREPARATION CORRUPT: M4CE identity lacks `{k}`"))
        };
        let compiler = field("compiler")?;
        let package = field("package")?;
        let checker = field("checker")?;
        if !is_hex64(&compiler) || !is_hex64(&package) || checker != M4CE_CHECKER {
            return Err(format!(
                "PREPARATION CORRUPT: invalid M4CE identity in `{}`",
                path.display()
            ));
        }
        Ok(Self {
            compiler,
            package,
            checker,
        })
    }

    pub fn to_json(&self) -> Json {
        json!({
            "compiler": self.compiler,
            "package": self.package,
            "checker": self.checker,
        })
    }
}

#[derive(Debug, Clone)]
pub struct PreparedTools {
    pub m5ps_tool: PathBuf,
    pub m5ps_ordinary: PreparedFrontend,
    pub m5ps_component: PreparedFrontend,
    pub m4ce_tool: PathBuf,
    pub m4ce_gen1: PathBuf,
    pub m4ce_identity: M4ceIdentity,
}

impl PreparedTools {
    pub fn load_from_map(vars: &BTreeMap<String, String>) -> Result<Self, String> {
        let need = |key: &str| -> Result<PathBuf, String> {
            let val = vars
                .get(key)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("PREPARATION MISSING: `{key}` is unset"))?;
            let path = PathBuf::from(val);
            if !path.is_absolute() {
                return Err(format!(
                    "PREPARATION CORRUPT: `{key}` must be an absolute path, got `{val}`"
                ));
            }
            Ok(path)
        };
        let m5ps_tool = need("M5PS_TOOL")?;
        if !m5ps_tool.is_file() {
            return Err(format!(
                "PREPARATION MISSING: M5PS_TOOL `{}` is not a file",
                m5ps_tool.display()
            ));
        }
        let m5ps_ordinary = PreparedFrontend::load_m5ps(&need("M5PS_FRONTEND")?, CONFIG_ORDINARY)?;
        let m5ps_component =
            PreparedFrontend::load_m5ps(&need("M5PS_COMPONENT_FRONTEND")?, CONFIG_COMPONENT)?;
        let m4ce_tool = need("M4CE_TOOL")?;
        if !m4ce_tool.is_file() {
            return Err(format!(
                "PREPARATION MISSING: M4CE_TOOL `{}` is not a file",
                m4ce_tool.display()
            ));
        }
        let m4ce_gen1 = need("M4CE_GEN1")?;
        if !m4ce_gen1.join("compile.manifest").is_file() {
            return Err(format!(
                "PREPARATION MISSING: M4CE_GEN1 `{}` lacks compile.manifest",
                m4ce_gen1.display()
            ));
        }
        let m4ce_identity = M4ceIdentity::read_file(&need("M4CE_IDENTITY")?)?;
        Ok(Self {
            m5ps_tool,
            m5ps_ordinary,
            m5ps_component,
            m4ce_tool,
            m4ce_gen1,
            m4ce_identity,
        })
    }

    pub fn from_env() -> Result<Self, String> {
        let mut vars = BTreeMap::new();
        for key in [
            "M5PS_TOOL",
            "M5PS_FRONTEND",
            "M5PS_COMPONENT_FRONTEND",
            "M4CE_TOOL",
            "M4CE_GEN1",
            "M4CE_IDENTITY",
        ] {
            if let Ok(v) = std::env::var(key) {
                vars.insert(key.to_string(), v);
            }
        }
        Self::load_from_map(&vars)
    }
}

/// Explicit host backend selection: defaults to RACE when no AACE variables are
/// configured; partial/invalid AACE selection is a named error (never a silent
/// fallback to RACE).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostBackendSelection {
    DefaultRace,
    ExplicitAace {
        m5ps_tool: PathBuf,
        m5ps_frontend: PathBuf,
        m4ce_tool: PathBuf,
        m4ce_gen1: PathBuf,
        m4ce_identity: PathBuf,
    },
    InvalidSelection(String),
}

impl HostBackendSelection {
    pub fn from_env_map(vars: &BTreeMap<String, String>) -> Self {
        let keys = [
            "M5PS_TOOL",
            "M5PS_FRONTEND",
            "M4CE_TOOL",
            "M4CE_GEN1",
            "M4CE_IDENTITY",
        ];
        let present: Vec<&str> = keys
            .iter()
            .copied()
            .filter(|k| vars.get(*k).is_some_and(|v| !v.is_empty()))
            .collect();
        if present.is_empty() {
            return Self::DefaultRace;
        }
        let missing: Vec<&str> = keys
            .iter()
            .copied()
            .filter(|k| !present.contains(k))
            .collect();
        if !missing.is_empty() {
            return Self::InvalidSelection(format!(
                "partial-aace-selection: missing {:?} (never falls back to default RACE)",
                missing
            ));
        }
        Self::ExplicitAace {
            m5ps_tool: PathBuf::from(&vars["M5PS_TOOL"]),
            m5ps_frontend: PathBuf::from(&vars["M5PS_FRONTEND"]),
            m4ce_tool: PathBuf::from(&vars["M4CE_TOOL"]),
            m4ce_gen1: PathBuf::from(&vars["M4CE_GEN1"]),
            m4ce_identity: PathBuf::from(&vars["M4CE_IDENTITY"]),
        }
    }
}

// ---------------------------------------------------------------------------
// Shared correlated snapshot model + explicit execution authorization boundary
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
    pub content: String,
    pub raw_bytes: Option<Vec<u8>>,
}

impl SourceFile {
    pub fn new(
        name: impl Into<String>,
        version: i64,
        epoch: i64,
        content: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            version,
            epoch,
            content: content.into(),
            raw_bytes: None,
        }
    }

    pub fn from_bytes(name: impl Into<String>, version: i64, epoch: i64, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            version,
            epoch,
            content: String::new(),
            raw_bytes: Some(bytes),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        self.raw_bytes
            .as_deref()
            .unwrap_or_else(|| self.content.as_bytes())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSnapshot {
    pub request_id: String,
    pub package: String,
    pub entry: String,
    pub config: String,
    pub generation: i64,
    pub files: Vec<SourceFile>,
    pub probe: String,
}

impl ProjectSnapshot {
    pub fn new(
        request_id: impl Into<String>,
        package: impl Into<String>,
        entry: impl Into<String>,
        config: impl Into<String>,
        generation: i64,
        files: Vec<SourceFile>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            package: package.into(),
            entry: entry.into(),
            config: config.into(),
            generation,
            files,
            probe: "none".into(),
        }
    }

    pub fn with_probe(mut self, probe: impl Into<String>) -> Self {
        self.probe = probe.into();
        self
    }

    /// Recomputes the exact M4CE/1 snapshot digest from the sent author bytes.
    pub fn m4ce_snapshot_digest(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"m4ce-snapshot/1\n");
        for f in &self.files {
            hasher.update(f.name.as_bytes());
            hasher.update(&[0]);
            hasher.update(f.version.to_string().as_bytes());
            hasher.update(&[0]);
            hasher.update(f.epoch.to_string().as_bytes());
            hasher.update(&[0]);
            hasher.update(f.content.as_bytes());
            hasher.update(&[0]);
        }
        hasher.finalize().to_hex().to_string()
    }

    pub fn file_text(&self, name: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.content.as_str())
    }
}

/// Explicit host execution permit: strictly separate from check results.
/// Passing `M5PS/1` or `M4CE/1` checks NEVER mints or implies a `HostExecPermit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostExecPermit {
    pub authorized: bool,
    pub granted_generation: i64,
    pub holder: String,
}

impl HostExecPermit {
    pub fn granted(generation: i64, holder: impl Into<String>) -> Self {
        Self {
            authorized: true,
            granted_generation: generation,
            holder: holder.into(),
        }
    }

    pub fn denied(holder: impl Into<String>) -> Self {
        Self {
            authorized: false,
            granted_generation: 0,
            holder: holder.into(),
        }
    }

    pub fn verify_for(&self, active_generation: i64) -> Result<(), String> {
        if !self.authorized {
            return Err(format!(
                "exec-unauthorized: holder `{}` has no execution permit (check result does not authorize execution)",
                self.holder
            ));
        }
        if self.granted_generation != active_generation {
            return Err(format!(
                "exec-permit-generation-mismatch: permit generation {} != active generation {}",
                self.granted_generation, active_generation
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Real M5PS/1 persistent project-check session client
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M5PublishRow {
    pub index: i64,
    pub file: String,
    pub version: i64,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M5DiagRow {
    pub index: i64,
    pub stage: String,
    pub code: String,
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub decl_kind: String,
    pub decl_start: usize,
    pub decl_end: usize,
    pub slice: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct M5CheckProjection {
    pub request: String,
    pub package: String,
    pub entry: String,
    pub config: String,
    pub frontend: String,
    pub snapshot: String,
    pub status: String,
    pub outcome: String,
    pub located: Vec<M5DiagRow>,
}

#[derive(Debug, Clone)]
pub struct M5SessionReply {
    pub frame_status: String,
    pub frame_code: String,
    pub op: String,
    pub rc: i64,
    pub seq: i64,
    pub token: i64,
    pub hold: i64,
    pub checked: i64,
    pub applied: i64,
    pub stats: String,
    pub current: String,
    pub result: String,
    pub publishes: Vec<M5PublishRow>,
    pub check: Option<M5CheckProjection>,
    pub executed: i64,
    pub frontend: String,
}

pub struct M5psClient {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    frontend_identity: String,
    config: String,
}

impl M5psClient {
    pub fn spawn(
        tool: &Path,
        frontend: &PreparedFrontend,
        snap_root: &Path,
    ) -> Result<Self, String> {
        let mut child = Command::new(tool)
            .arg("serve")
            .arg("--frontend")
            .arg(&frontend.dir)
            .arg("--snap-root")
            .arg(snap_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn m5-project-session `{}`: {e}", tool.display()))?;
        let stdin = child.stdin.take();
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| "m5-project-session stdout missing".to_string())?,
        );
        Ok(Self {
            child,
            stdin,
            stdout,
            frontend_identity: frontend.identity.clone(),
            config: frontend.config.clone(),
        })
    }

    pub fn frontend_identity(&self) -> &str {
        &self.frontend_identity
    }

    pub fn config(&self) -> &str {
        &self.config
    }

    fn encode_req(out: &mut Vec<u8>, snap: &ProjectSnapshot, frontend_id: &str) {
        let count = snap.files.len().to_string();
        push_str_record(out, &["version", "1"]);
        push_str_record(out, &["request", &snap.request_id]);
        push_str_record(out, &["package", &snap.package]);
        push_str_record(out, &["entry", &snap.entry]);
        push_str_record(out, &["config", &snap.config]);
        push_str_record(out, &["frontend", frontend_id]);
        if snap.probe != "none" {
            push_str_record(out, &["probe", &snap.probe]);
        }
        push_str_record(out, &["files", &count]);
        for f in &snap.files {
            let v = f.version.to_string();
            let e = f.epoch.to_string();
            push_record(
                out,
                &[
                    b"file",
                    f.name.as_bytes(),
                    v.as_bytes(),
                    e.as_bytes(),
                    f.bytes(),
                ],
            );
        }
    }

    fn encode_cur(out: &mut Vec<u8>, snap: &ProjectSnapshot, frontend_id: &str) {
        let count = snap.files.len().to_string();
        push_str_record(out, &["cur-version", "1"]);
        push_str_record(out, &["cur-entry", &snap.entry]);
        push_str_record(out, &["cur-config", &snap.config]);
        push_str_record(out, &["cur-frontend", frontend_id]);
        push_str_record(out, &["cur-files", &count]);
        for f in &snap.files {
            let v = f.version.to_string();
            let e = f.epoch.to_string();
            push_record(
                out,
                &[
                    b"cur-file",
                    f.name.as_bytes(),
                    v.as_bytes(),
                    e.as_bytes(),
                    f.bytes(),
                ],
            );
        }
    }

    fn send_body_raw(&mut self, body: &[u8]) -> Result<Vec<u8>, String> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| "m5-project-session stdin already closed".to_string())?;
        let header = format!("{M5PS_PROTOCOL} request {}\n", body.len());
        stdin
            .write_all(header.as_bytes())
            .and_then(|_| stdin.write_all(body))
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("m5ps write: {e}"))?;

        let mut hline = Vec::new();
        let n = self
            .stdout
            .read_until(b'\n', &mut hline)
            .map_err(|e| format!("m5ps read header: {e}"))?;
        if n == 0 || hline.last() != Some(&b'\n') {
            return Err("m5ps-eof-or-bad-header".into());
        }
        let hstr = std::str::from_utf8(&hline[..hline.len() - 1])
            .map_err(|_| "m5ps-non-utf8-header".to_string())?;
        let parts: Vec<&str> = hstr.split(' ').collect();
        if parts.len() != 5 || parts[0] != M5PS_PROTOCOL || !is_hex64(parts[4]) {
            return Err(format!("m5ps-malformed-header: {hstr}"));
        }
        let len: usize = parts[3]
            .parse()
            .map_err(|_| format!("m5ps-bad-len: {hstr}"))?;
        let mut payload = vec![0u8; len];
        self.stdout
            .read_exact(&mut payload)
            .map_err(|e| format!("m5ps-truncated: {e}"))?;
        let mut trailer = Vec::new();
        self.stdout
            .read_until(b'\n', &mut trailer)
            .map_err(|e| format!("m5ps-trailer: {e}"))?;
        let mut raw = Vec::with_capacity(hline.len() + payload.len() + trailer.len());
        raw.extend_from_slice(&hline);
        raw.extend_from_slice(&payload);
        raw.extend_from_slice(&trailer);
        Ok(raw)
    }

    fn send_body(&mut self, body: &[u8]) -> Result<M5SessionReply, String> {
        let raw = self.send_body_raw(body)?;
        decode_m5_wire_frame(&raw)
    }

    pub fn check_raw(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
    ) -> Result<Vec<u8>, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "check"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        let fid = self.frontend_identity.clone();
        Self::encode_req(&mut body, snap, &fid);
        self.send_body_raw(&body)
    }

    pub fn open(&mut self, key: &str, impl_id: &str) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "open"]);
        push_str_record(&mut body, &["key", key]);
        push_str_record(&mut body, &["impl", impl_id]);
        self.send_body(&body)
    }

    pub fn check_with_frontend(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
        frontend_id: &str,
    ) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "check"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        Self::encode_req(&mut body, snap, frontend_id);
        self.send_body(&body)
    }

    pub fn check(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
    ) -> Result<M5SessionReply, String> {
        let fid = self.frontend_identity.clone();
        self.check_with_frontend(token, impl_id, snap, &fid)
    }

    pub fn submit(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
    ) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "submit"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        let fid = self.frontend_identity.clone();
        Self::encode_req(&mut body, snap, &fid);
        self.send_body(&body)
    }

    pub fn complete(
        &mut self,
        token: i64,
        impl_id: &str,
        seq: i64,
        req_snap: &ProjectSnapshot,
        cur_snap: &ProjectSnapshot,
        cancel: bool,
    ) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "complete"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        push_str_record(&mut body, &["seq", &seq.to_string()]);
        if cancel {
            push_str_record(&mut body, &["cancel", "1"]);
        }
        let fid = self.frontend_identity.clone();
        Self::encode_req(&mut body, req_snap, &fid);
        Self::encode_cur(&mut body, cur_snap, &fid);
        self.send_body(&body)
    }

    pub fn hold(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "hold"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        self.send_body(&body)
    }

    pub fn read_current(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "read_current"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        self.send_body(&body)
    }

    pub fn read_hold(&mut self, hold: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "read_hold"]);
        push_str_record(&mut body, &["hold", &hold.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        self.send_body(&body)
    }

    pub fn release(
        &mut self,
        token: i64,
        impl_id: &str,
        hold: i64,
    ) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "release"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        push_str_record(&mut body, &["hold", &hold.to_string()]);
        self.send_body(&body)
    }

    pub fn close(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "close"]);
        push_str_record(&mut body, &["token", &token.to_string()]);
        push_str_record(&mut body, &["impl", impl_id]);
        self.send_body(&body)
    }

    pub fn stats(&mut self) -> Result<M5SessionReply, String> {
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "stats"]);
        self.send_body(&body)
    }

    pub fn shutdown(mut self) -> i32 {
        drop(self.stdin.take());
        self.child.wait().ok().and_then(|s| s.code()).unwrap_or(-1)
    }
}

impl Drop for M5psClient {
    fn drop(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn parse_range_usize(field: &[u8]) -> Result<(usize, usize), String> {
    let s = std::str::from_utf8(field).map_err(|_| "bad-range-utf8".to_string())?;
    let (a, b) = s
        .split_once("..")
        .ok_or_else(|| format!("bad-range `{s}`"))?;
    let sa: usize = a.parse().map_err(|_| format!("bad-range-start `{s}`"))?;
    let sb: usize = b.parse().map_err(|_| format!("bad-range-end `{s}`"))?;
    Ok((sa, sb))
}

fn set_unique_str(slot: &mut String, key: &str, val: String) -> Result<(), String> {
    if !slot.is_empty() && *slot != val {
        return Err(format!("duplicate-conflicting-{key}: `{slot}` vs `{val}`"));
    }
    *slot = val;
    Ok(())
}

fn parse_m4_projection(text: &str) -> Result<M5CheckProjection, String> {
    let mut lines = text.lines();
    if lines.next() != Some("M4PC-AUTO/1") {
        return Err("missing M4PC-AUTO/1 magic".into());
    }
    let mut out = M5CheckProjection::default();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let f = parse_record(line.as_bytes())?;
        let key = std::str::from_utf8(&f[0]).map_err(|_| "bad-key-utf8".to_string())?;
        let s = |i: usize| -> Result<String, String> {
            let b = f
                .get(i)
                .ok_or_else(|| format!("missing field {i} in {key}"))?;
            std::str::from_utf8(b)
                .map(str::to_string)
                .map_err(|_| format!("non-utf8 field {i} in {key}"))
        };
        let n = |i: usize| -> Result<i64, String> {
            s(i)?
                .parse::<i64>()
                .map_err(|_| format!("bad int field {i} in {key}"))
        };
        match key {
            "request" => set_unique_str(&mut out.request, "request", s(1)?)?,
            "package" => set_unique_str(&mut out.package, "package", s(1)?)?,
            "entry" => set_unique_str(&mut out.entry, "entry", s(1)?)?,
            "config" => set_unique_str(&mut out.config, "config", s(1)?)?,
            "frontend" => set_unique_str(&mut out.frontend, "frontend", s(1)?)?,
            "snapshot" => set_unique_str(&mut out.snapshot, "snapshot", s(1)?)?,
            "status" => set_unique_str(&mut out.status, "status", s(1)?)?,
            "outcome" => set_unique_str(&mut out.outcome, "outcome", s(1)?)?,
            "diag" if f.len() == 10 => {
                let (start, end) = parse_range_usize(&f[5])?;
                let (decl_start, decl_end) = parse_range_usize(&f[8])?;
                out.located.push(M5DiagRow {
                    index: n(1)?,
                    stage: s(2)?,
                    code: s(3)?,
                    file: s(4)?,
                    start,
                    end,
                    decl_kind: s(7)?,
                    decl_start,
                    decl_end,
                    slice: s(9)?,
                });
            }
            _ => {}
        }
    }
    Ok(out)
}

fn parse_m5_reply(
    frame_status: &str,
    frame_code: &str,
    payload: &str,
) -> Result<M5SessionReply, String> {
    let start_marker = "---check---\n";
    let end_marker = "---end---\n";
    let ci = payload
        .find(start_marker)
        .ok_or_else(|| "missing ---check--- marker".to_string())?;
    let after = ci + start_marker.len();
    let ce_rel = payload[after..]
        .find(end_marker)
        .ok_or_else(|| "missing ---end--- marker".to_string())?;
    let check_text = &payload[after..after + ce_rel];
    let check = if check_text.trim().is_empty() {
        None
    } else {
        Some(parse_m4_projection(check_text)?)
    };
    let mut out = M5SessionReply {
        frame_status: frame_status.to_string(),
        frame_code: frame_code.to_string(),
        op: String::new(),
        rc: 0,
        seq: 0,
        token: 0,
        hold: 0,
        checked: 0,
        applied: 0,
        stats: String::new(),
        current: String::new(),
        result: String::new(),
        publishes: Vec::new(),
        check,
        executed: 0,
        frontend: String::new(),
    };
    let mut seen_rc = false;
    let mut seen_seq = false;
    let head = &payload[..ci];
    let tail = &payload[after + ce_rel + end_marker.len()..];
    for line in head.lines().chain(tail.lines()) {
        if line.is_empty() || line == "M5PS-AUTO/1" {
            continue;
        }
        let f = parse_record(line.as_bytes())?;
        let key = std::str::from_utf8(&f[0]).map_err(|_| "bad-m5-key".to_string())?;
        let s = |i: usize| -> Result<String, String> {
            let b = f
                .get(i)
                .ok_or_else(|| format!("missing field {i} in {key}"))?;
            std::str::from_utf8(b)
                .map(str::to_string)
                .map_err(|_| format!("bad utf8 in {key}"))
        };
        let n = |i: usize| -> Result<i64, String> {
            s(i)?
                .parse::<i64>()
                .map_err(|_| format!("bad int in {key}"))
        };
        match key {
            "op" => set_unique_str(&mut out.op, "op", s(1)?)?,
            "rc" => {
                let v = n(1)?;
                if seen_rc && out.rc != v {
                    return Err(format!("duplicate-conflicting-rc: {} vs {v}", out.rc));
                }
                seen_rc = true;
                out.rc = v;
            }
            "seq" => {
                let v = n(1)?;
                if seen_seq && out.seq != v {
                    return Err(format!("duplicate-conflicting-seq: {} vs {v}", out.seq));
                }
                seen_seq = true;
                out.seq = v;
            }
            "token" => out.token = n(1)?,
            "hold" => out.hold = n(1)?,
            "checked" => out.checked = n(1)?,
            "applied" => out.applied = n(1)?,
            "stats" => out.stats = s(1)?,
            "current" => out.current = s(1)?,
            "result" => out.result = s(1)?,
            "executed" => out.executed = n(1)?,
            "frontend" => out.frontend = s(1)?,
            "publish" if f.len() == 5 => out.publishes.push(M5PublishRow {
                index: n(1)?,
                file: s(2)?,
                version: n(3)?,
                count: n(4)?,
            }),
            _ => {}
        }
    }
    Ok(out)
}

/// PLAN-1470: Decode a raw `M5PS/1` response wire frame (header, payload, BLAKE3,
/// trailer) independently of pipe transport, so both live transport and tampered
/// re-signed frames pass through the exact same framing gate before correlation.
pub fn decode_m5_wire_frame(raw: &[u8]) -> Result<M5SessionReply, String> {
    let first_nl = raw
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| "m5ps-bad-header".to_string())?;
    let hstr =
        std::str::from_utf8(&raw[..first_nl]).map_err(|_| "m5ps-non-utf8-header".to_string())?;
    let parts: Vec<&str> = hstr.split(' ').collect();
    if parts.len() != 5 || parts[0] != M5PS_PROTOCOL || !is_hex64(parts[4]) {
        return Err(format!("m5ps-malformed-header: {hstr}"));
    }
    let len: usize = parts[3]
        .parse()
        .map_err(|_| format!("m5ps-bad-len: {hstr}"))?;
    let payload_start = first_nl + 1;
    let payload_end = payload_start
        .checked_add(len)
        .ok_or_else(|| "m5ps-len-overflow".to_string())?;
    if payload_end > raw.len() {
        return Err("m5ps-truncated".into());
    }
    let payload = &raw[payload_start..payload_end];
    let trailer = &raw[payload_end..];
    let want_trailer = format!("{M5PS_PROTOCOL} end {}\n", &parts[4][..16]);
    if trailer != want_trailer.as_bytes() {
        return Err("m5ps-bad-trailer".into());
    }
    if blake3::hash(payload).to_hex().as_str() != parts[4] {
        return Err("m5ps-digest-mismatch".into());
    }
    let payload_str =
        std::str::from_utf8(payload).map_err(|_| "m5ps-non-utf8-payload".to_string())?;
    if parts[1] != "ok" {
        return Ok(M5SessionReply {
            frame_status: parts[1].to_string(),
            frame_code: parts[2].to_string(),
            op: String::new(),
            rc: -999,
            seq: 0,
            token: 0,
            hold: 0,
            checked: 0,
            applied: 0,
            stats: String::new(),
            current: String::new(),
            result: String::new(),
            publishes: Vec::new(),
            check: None,
            executed: 0,
            frontend: String::new(),
        });
    }
    parse_m5_reply(parts[1], parts[2], payload_str)
}

/// PLAN-1470: Build a properly framed, BLAKE3-signed `M5PS/1` wire frame from
/// status/code/payload (used by V-03 to test transport-valid mutated inner frames).
pub fn encode_m5_wire_frame(frame_status: &str, frame_code: &str, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let digest = blake3::hash(bytes).to_hex().to_string();
    let mut out = format!(
        "{M5PS_PROTOCOL} {frame_status} {frame_code} {} {digest}\n",
        bytes.len()
    )
    .into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(format!("{M5PS_PROTOCOL} end {}\n", &digest[..16]).as_bytes());
    out
}

/// Parsed `RESULT slot=<s> gen=<g> rows=<n> ...` snapshot block from
/// `M5PS/1` `current` / `read_current` / `read_hold`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedM5ResultBlock {
    pub slot: u64,
    pub gen: u64,
    pub row_count: usize,
    pub rows: Vec<ServiceDiagItem>,
}

impl ParsedM5ResultBlock {
    pub fn snapshot_ref(&self) -> String {
        format!("slot={}/gen={}", self.slot, self.gen)
    }
}

pub fn parse_m5ps_result_block(text: &str) -> Result<ParsedM5ResultBlock, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| "m5ps.empty-result-block".to_string())?;
    if !header.starts_with("RESULT ") {
        return Err(format!("m5ps.unexpected-result-header: `{header}`"));
    }
    let mut slot: Option<u64> = None;
    let mut gen: Option<u64> = None;
    let mut row_count: Option<usize> = None;
    for tok in header.split_whitespace().skip(1) {
        if let Some(v) = tok.strip_prefix("slot=") {
            slot = Some(v.parse().map_err(|_| format!("bad slot `{v}`"))?);
        } else if let Some(v) = tok.strip_prefix("gen=") {
            gen = Some(v.parse().map_err(|_| format!("bad gen `{v}`"))?);
        } else if let Some(v) = tok.strip_prefix("rows=") {
            row_count = Some(v.parse().map_err(|_| format!("bad rows `{v}`"))?);
        }
    }
    let slot = slot.ok_or_else(|| "m5ps.result-missing-slot".to_string())?;
    let gen = gen.ok_or_else(|| "m5ps.result-missing-gen".to_string())?;
    let row_count = row_count.ok_or_else(|| "m5ps.result-missing-rows".to_string())?;
    let mut rows = Vec::with_capacity(row_count);
    for line in lines {
        if !line.starts_with("ROW ") {
            continue;
        }
        // ROW <i> stage=<stage> code=<code> <file> <start>..<end> [<slice>]
        let (head, slice_part) = line
            .split_once(" [")
            .ok_or_else(|| format!("m5ps.row-missing-slice: `{line}`"))?;
        let slice = slice_part
            .strip_suffix(']')
            .ok_or_else(|| format!("m5ps.row-unclosed-slice: `{line}`"))?;
        let parts: Vec<&str> = head.split_whitespace().collect();
        if parts.len() < 6 {
            return Err(format!("m5ps.row-too-short: `{line}`"));
        }
        let stage = parts[2]
            .strip_prefix("stage=")
            .ok_or_else(|| format!("m5ps.row-bad-stage: `{line}`"))?;
        let code = parts[3]
            .strip_prefix("code=")
            .ok_or_else(|| format!("m5ps.row-bad-code: `{line}`"))?;
        let file = parts[4];
        let (start, end) = parse_range_usize(parts[5].as_bytes())?;
        rows.push(ServiceDiagItem {
            stage: stage.to_string(),
            code: code.to_string(),
            message: format!("row {} at {}..{}", code, start, end),
            span: Some(ByteSpan {
                start: start as u64,
                end: end as u64,
            }),
            file_id: Some(file.to_string()),
            decl_kind: None,
            decl_span: None,
            slice: Some(slice.to_string()),
            surface_fact: None,
        });
    }
    if rows.len() != row_count {
        return Err(format!(
            "m5ps.result-row-count-mismatch: header={row_count} parsed={}",
            rows.len()
        ));
    }
    Ok(ParsedM5ResultBlock {
        slot,
        gen,
        row_count,
        rows,
    })
}

/// PLAN-1470: Project a single-shot `M4PC/1` projection (`M4PC-AUTO/1`) into
/// the neutral versioned `ServiceDiagnosticEnvelope`.
pub fn project_m4pc_projection_envelope(
    proj: &M5CheckProjection,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, String> {
    let corr = RequestCorrelation {
        request_id: (!proj.request.is_empty()).then_some(proj.request.clone()),
        file_id: (!proj.entry.is_empty()).then_some(proj.entry.clone()),
        doc_version: None,
        snapshot: (!proj.snapshot.is_empty()).then_some(proj.snapshot.clone()),
        generation: None,
        component_or_instance: None,
        hold_token: None,
    };
    let (terminal, publish_intent, diagnostics) =
        if proj.status == "publish" && proj.located.is_empty() {
            (
                ServiceTerminalKind::Success,
                PublishIntent::PublishCleanClear,
                Vec::new(),
            )
        } else if !proj.located.is_empty() {
            let items = proj
                .located
                .iter()
                .map(|d| ServiceDiagItem {
                    stage: d.stage.clone(),
                    code: d.code.clone(),
                    message: format!("{} at {}..{}", d.code, d.start, d.end),
                    span: Some(ByteSpan {
                        start: d.start as u64,
                        end: d.end as u64,
                    }),
                    file_id: Some(d.file.clone()),
                    decl_kind: (!d.decl_kind.is_empty()).then_some(d.decl_kind.clone()),
                    decl_span: Some(ByteSpan {
                        start: d.decl_start as u64,
                        end: d.decl_end as u64,
                    }),
                    slice: Some(d.slice.clone()),
                    surface_fact: None,
                })
                .collect();
            (
                ServiceTerminalKind::SourceDiagnostic,
                PublishIntent::PublishDiagnostics,
                items,
            )
        } else {
            return Err("m4pc.bad-result: non-publish projection carried 0 diagnostics".into());
        };
    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::M4ProjectCheck,
        source_protocol: "M4PC/1".to_string(),
        operation: "check".to_string(),
        terminal,
        publish_intent,
        correlation: corr,
        diagnostics,
        raw_status: Some(proj.status.clone()),
        raw_rc: Some(0),
        error_code: None,
        error_message: None,
    };
    validate_correlation(&env, expected).map_err(|e| e.to_string())?;
    Ok(env)
}

/// PLAN-1470: Project an `M5PS/1` reply into the neutral versioned
/// `ServiceDiagnosticEnvelope` and validate request/snapshot/generation
/// correlation BEFORE any publication or state update.
pub fn project_m5ps_reply_envelope(
    reply: &M5SessionReply,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, String> {
    let op = if reply.op.is_empty() {
        "frame".to_string()
    } else {
        reply.op.clone()
    };

    if reply.frame_status != "ok" {
        let terminal = if reply.frame_status == "rejected" {
            ServiceTerminalKind::AuthorizationDenied
        } else {
            ServiceTerminalKind::TransportFailure
        };
        let env = ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M5ProjectSession,
            source_protocol: M5PS_PROTOCOL.to_string(),
            operation: op,
            terminal,
            publish_intent: PublishIntent::RetainLastGood,
            correlation: RequestCorrelation::default(),
            diagnostics: Vec::new(),
            raw_status: Some(reply.frame_status.clone()),
            raw_rc: Some(reply.rc),
            error_code: Some(reply.frame_code.clone()),
            error_message: Some(format!(
                "M5PS/1 {} frame: {}",
                reply.frame_status, reply.frame_code
            )),
        };
        validate_envelope(&env).map_err(|e| e.to_string())?;
        return Ok(env);
    }

    let is_control_op = matches!(
        reply.op.as_str(),
        "open"
            | "submit"
            | "cancel"
            | "hold"
            | "release"
            | "reset"
            | "close"
            | "stats"
            | "world_reset"
    );
    if is_control_op {
        let (terminal, publish_intent, error_code) = match reply.rc {
            rc if rc == 0 || (matches!(reply.op.as_str(), "open" | "hold") && rc > 0) => (
                ServiceTerminalKind::Success,
                PublishIntent::ControlOnly,
                None,
            ),
            -1 | 12 | -3 => (
                ServiceTerminalKind::AuthorizationDenied,
                PublishIntent::RetainLastGood,
                Some(format!("m5ps.rc.{}", reply.rc)),
            ),
            -4 | 17 => (
                ServiceTerminalKind::ResourceDenied,
                PublishIntent::RetainLastGood,
                Some(format!("m5ps.rc.{}", reply.rc)),
            ),
            5 => (
                ServiceTerminalKind::Cancelled,
                PublishIntent::RetainLastGood,
                Some("m5ps.cancelled".to_string()),
            ),
            _ => (
                ServiceTerminalKind::Stale,
                PublishIntent::RetainLastGood,
                Some(format!("m5ps.rc.{}", reply.rc)),
            ),
        };
        let env = ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M5ProjectSession,
            source_protocol: M5PS_PROTOCOL.to_string(),
            operation: op,
            terminal,
            publish_intent,
            correlation: RequestCorrelation {
                generation: (reply.seq > 0).then_some(reply.seq as u64),
                hold_token: (reply.hold > 0).then_some(reply.hold as u64),
                ..Default::default()
            },
            diagnostics: Vec::new(),
            raw_status: Some(reply.frame_status.clone()),
            raw_rc: Some(reply.rc),
            error_code,
            error_message: None,
        };
        validate_correlation(&env, expected).map_err(|e| e.to_string())?;
        return Ok(env);
    }

    // `read_hold` / `read_current`: snapshot-backed reads without `---check---` body.
    if matches!(reply.op.as_str(), "read_hold" | "read_current") && reply.rc == 0 {
        let parsed = parse_m5ps_result_block(&reply.result)?;
        let (terminal, publish_intent) = if parsed.rows.is_empty() {
            (
                ServiceTerminalKind::Success,
                PublishIntent::PublishCleanClear,
            )
        } else {
            (
                ServiceTerminalKind::SourceDiagnostic,
                PublishIntent::PublishDiagnostics,
            )
        };
        let env = ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M5ProjectSession,
            source_protocol: M5PS_PROTOCOL.to_string(),
            operation: op,
            terminal,
            publish_intent,
            correlation: RequestCorrelation {
                request_id: None,
                file_id: None,
                doc_version: None,
                snapshot: Some(parsed.snapshot_ref()),
                generation: Some(parsed.gen),
                component_or_instance: None,
                hold_token: (reply.hold > 0).then_some(reply.hold as u64),
            },
            diagnostics: parsed.rows,
            raw_status: Some(reply.frame_status.clone()),
            raw_rc: Some(reply.rc),
            error_code: None,
            error_message: None,
        };
        validate_correlation(&env, expected).map_err(|e| e.to_string())?;
        return Ok(env);
    }

    // Check / complete operations (carry `---check---` M4PC-AUTO/1 projection when applied).
    let (terminal, publish_intent, diagnostics, correlation, error_code) =
        if reply.rc == 0 && reply.applied == 1 {
            let proj = reply
                .check
                .as_ref()
                .ok_or_else(|| "m5ps.missing-check-projection".to_string())?;
            let corr = RequestCorrelation {
                request_id: (!proj.request.is_empty()).then_some(proj.request.clone()),
                file_id: (!proj.entry.is_empty()).then_some(proj.entry.clone()),
                doc_version: None,
                snapshot: (!proj.snapshot.is_empty()).then_some(proj.snapshot.clone()),
                generation: (reply.seq > 0).then_some(reply.seq as u64),
                component_or_instance: None,
                hold_token: (reply.hold > 0).then_some(reply.hold as u64),
            };
            if proj.status == "publish" && proj.located.is_empty() {
                (
                    ServiceTerminalKind::Success,
                    PublishIntent::PublishCleanClear,
                    Vec::new(),
                    corr,
                    None,
                )
            } else if !proj.located.is_empty() {
                let items: Vec<ServiceDiagItem> = proj
                    .located
                    .iter()
                    .map(|d| ServiceDiagItem {
                        stage: d.stage.clone(),
                        code: d.code.clone(),
                        message: format!("{} at {}..{}", d.code, d.start, d.end),
                        span: Some(ByteSpan {
                            start: d.start as u64,
                            end: d.end as u64,
                        }),
                        file_id: Some(d.file.clone()),
                        decl_kind: (!d.decl_kind.is_empty()).then_some(d.decl_kind.clone()),
                        decl_span: Some(ByteSpan {
                            start: d.decl_start as u64,
                            end: d.decl_end as u64,
                        }),
                        slice: Some(d.slice.clone()),
                        surface_fact: None,
                    })
                    .collect();
                (
                    ServiceTerminalKind::SourceDiagnostic,
                    PublishIntent::PublishDiagnostics,
                    items,
                    corr,
                    None,
                )
            } else {
                return Err("m5ps.bad-result: non-publish check carried 0 diagnostics".into());
            }
        } else {
            let (term, code) = match reply.rc {
                5 => (ServiceTerminalKind::Cancelled, "m5ps.cancelled"),
                1 | 2 | 3 | 4 | 10 | 11 | 13 | 18 | 19 | 20 | 21 | 22 | 24 => {
                    (ServiceTerminalKind::Stale, "m5ps.stale-or-mismatch")
                }
                -1 | 6 | 12 => (ServiceTerminalKind::AuthorizationDenied, "m5ps.auth-denied"),
                -4 | 17 => (ServiceTerminalKind::ResourceDenied, "m5ps.capacity"),
                _ => (ServiceTerminalKind::TransportFailure, "m5ps.tool-failure"),
            };
            let corr = reply
                .check
                .as_ref()
                .map(|proj| RequestCorrelation {
                    request_id: (!proj.request.is_empty()).then_some(proj.request.clone()),
                    snapshot: (!proj.snapshot.is_empty()).then_some(proj.snapshot.clone()),
                    generation: (reply.seq > 0).then_some(reply.seq as u64),
                    ..Default::default()
                })
                .unwrap_or_else(|| RequestCorrelation {
                    generation: (reply.seq > 0).then_some(reply.seq as u64),
                    ..Default::default()
                });
            (
                term,
                PublishIntent::RetainLastGood,
                Vec::new(),
                corr,
                Some(format!("{code}.rc{}", reply.rc)),
            )
        };

    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::M5ProjectSession,
        source_protocol: M5PS_PROTOCOL.to_string(),
        operation: op,
        terminal,
        publish_intent,
        correlation,
        diagnostics,
        raw_status: Some(reply.frame_status.clone()),
        raw_rc: Some(reply.rc),
        error_code,
        error_message: None,
    };
    if matches!(
        env.publish_intent,
        PublishIntent::PublishCleanClear | PublishIntent::PublishDiagnostics
    ) {
        validate_correlation(&env, expected).map_err(|e| e.to_string())?;
    } else {
        validate_envelope(&env).map_err(|e| e.to_string())?;
    }
    Ok(env)
}

/// PLAN-1470: Project an `M4CE/1` outcome into the neutral versioned
/// `ServiceDiagnosticEnvelope` and validate correlation against caller expectations.
pub fn project_m4ce_outcome_envelope(
    outcome: &M4ceOutcome,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, String> {
    let env = match outcome {
        M4ceOutcome::Ok(bundle) => ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M4CheckedEvents,
            source_protocol: M4CE_PROTOCOL.to_string(),
            operation: "check".to_string(),
            terminal: ServiceTerminalKind::Success,
            publish_intent: PublishIntent::PublishCleanClear,
            correlation: RequestCorrelation {
                request_id: Some(bundle.request_id.clone()),
                file_id: None,
                doc_version: None,
                snapshot: Some(bundle.snapshot.clone()),
                generation: Some(bundle.generation as u64),
                component_or_instance: Some(format!("{}/{}", bundle.component, bundle.instance)),
                hold_token: None,
            },
            diagnostics: Vec::new(),
            raw_status: Some("ok".to_string()),
            raw_rc: Some(0),
            error_code: None,
            error_message: None,
        },
        M4ceOutcome::Rejected {
            exit_code,
            code,
            stage,
            located,
            module,
            range,
            request_id,
            snapshot,
            generation,
            component,
            instance,
        } => {
            let is_semantic = matches!(
                stage.as_str(),
                "domain" | "bind" | "typecheck" | "event" | "parse" | "syntax"
            );
            let comp_inst = match (component, instance) {
                (Some(c), Some(i)) => Some(format!("{c}/{i}")),
                _ => None,
            };
            if is_semantic {
                ServiceDiagnosticEnvelope {
                    schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
                    version: SERVICE_DIAGNOSTIC_VERSION,
                    source: ServiceDiagSource::M4CheckedEvents,
                    source_protocol: M4CE_PROTOCOL.to_string(),
                    operation: "check".to_string(),
                    terminal: ServiceTerminalKind::SourceDiagnostic,
                    publish_intent: PublishIntent::PublishDiagnostics,
                    correlation: RequestCorrelation {
                        request_id: request_id.clone(),
                        snapshot: snapshot.clone(),
                        generation: generation.and_then(|g| u64::try_from(g).ok()),
                        component_or_instance: comp_inst,
                        ..Default::default()
                    },
                    diagnostics: vec![ServiceDiagItem {
                        stage: stage.clone(),
                        code: code.clone(),
                        message: format!("M4CE/1 rejected: {stage}/{code}"),
                        span: if *located {
                            range.map(|(s, e)| ByteSpan {
                                start: s as u64,
                                end: e as u64,
                            })
                        } else {
                            None
                        },
                        file_id: module.clone(),
                        decl_kind: None,
                        decl_span: None,
                        slice: None,
                        surface_fact: None,
                    }],
                    raw_status: Some("rejected".to_string()),
                    raw_rc: Some(*exit_code as i64),
                    error_code: None,
                    error_message: None,
                }
            } else {
                ServiceDiagnosticEnvelope {
                    schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
                    version: SERVICE_DIAGNOSTIC_VERSION,
                    source: ServiceDiagSource::M4CheckedEvents,
                    source_protocol: M4CE_PROTOCOL.to_string(),
                    operation: "check".to_string(),
                    terminal: ServiceTerminalKind::AuthorizationDenied,
                    publish_intent: PublishIntent::RetainLastGood,
                    correlation: RequestCorrelation {
                        request_id: request_id.clone(),
                        snapshot: snapshot.clone(),
                        generation: generation.and_then(|g| u64::try_from(g).ok()),
                        component_or_instance: comp_inst,
                        ..Default::default()
                    },
                    diagnostics: Vec::new(),
                    raw_status: Some("rejected".to_string()),
                    raw_rc: Some(*exit_code as i64),
                    error_code: Some(code.clone()),
                    error_message: Some(format!("M4CE/1 auth/identity rejected: {stage}/{code}")),
                }
            }
        }
        M4ceOutcome::Stale {
            exit_code,
            code,
            request_id,
        } => ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M4CheckedEvents,
            source_protocol: M4CE_PROTOCOL.to_string(),
            operation: "check".to_string(),
            terminal: ServiceTerminalKind::Stale,
            publish_intent: PublishIntent::RetainLastGood,
            correlation: RequestCorrelation {
                request_id: request_id.clone(),
                ..Default::default()
            },
            diagnostics: Vec::new(),
            raw_status: Some("stale".to_string()),
            raw_rc: Some(*exit_code as i64),
            error_code: Some(code.clone()),
            error_message: Some(format!("M4CE/1 stale: {code}")),
        },
        M4ceOutcome::Failed {
            exit_code,
            code,
            stage,
            request_id,
        } => {
            let terminal = if code == "cancelled" {
                ServiceTerminalKind::Cancelled
            } else if code == "timeout" {
                ServiceTerminalKind::ResourceDenied
            } else {
                ServiceTerminalKind::TransportFailure
            };
            ServiceDiagnosticEnvelope {
                schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
                version: SERVICE_DIAGNOSTIC_VERSION,
                source: ServiceDiagSource::M4CheckedEvents,
                source_protocol: M4CE_PROTOCOL.to_string(),
                operation: "check".to_string(),
                terminal,
                publish_intent: PublishIntent::RetainLastGood,
                correlation: RequestCorrelation {
                    request_id: request_id.clone(),
                    ..Default::default()
                },
                diagnostics: Vec::new(),
                raw_status: Some("failed".to_string()),
                raw_rc: Some(*exit_code as i64),
                error_code: Some(code.clone()),
                error_message: Some(format!("M4CE/1 failed: {stage}/{code}")),
            }
        }
    };
    if matches!(
        env.publish_intent,
        PublishIntent::PublishCleanClear | PublishIntent::PublishDiagnostics
    ) {
        validate_correlation(&env, expected).map_err(|e| e.to_string())?;
    } else {
        validate_envelope(&env).map_err(|e| e.to_string())?;
    }
    Ok(env)
}

// ---------------------------------------------------------------------------
// Real M4CE/1 checked-event client + real AV ABC linking
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedParamSpec {
    pub index: usize,
    pub name: String,
    pub ty: String,
    pub module: String,
    pub range: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedHandlerSpec {
    pub msg: String,
    pub row: i64,
    pub params: Vec<CheckedParamSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedSendArg {
    pub index: usize,
    pub kind: String,
    pub ty: String,
    pub slice: String,
    pub range: (usize, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedSendSpec {
    pub id: i64,
    pub kind: String,
    pub msg: String,
    pub handler_row: i64,
    pub slice: String,
    pub range: (usize, usize),
    pub args: Vec<CheckedSendArg>,
}

#[derive(Debug, Clone)]
pub struct CheckedEventsBundle {
    pub request_id: String,
    pub snapshot: String,
    pub component: String,
    pub instance: String,
    pub generation: i64,
    pub identity: M4ceIdentity,
    pub handlers: Vec<CheckedHandlerSpec>,
    pub sends: Vec<CheckedSendSpec>,
    pub publication: Json,
}

#[derive(Debug, Clone)]
pub enum M4ceOutcome {
    Ok(CheckedEventsBundle),
    Rejected {
        exit_code: i32,
        code: String,
        stage: String,
        located: bool,
        module: Option<String>,
        range: Option<(usize, usize)>,
        request_id: Option<String>,
        snapshot: Option<String>,
        generation: Option<i64>,
        component: Option<String>,
        instance: Option<String>,
    },
    Stale {
        exit_code: i32,
        code: String,
        request_id: Option<String>,
    },
    Failed {
        exit_code: i32,
        code: String,
        stage: String,
        request_id: Option<String>,
    },
}

pub struct M4ceClient {
    tool: PathBuf,
    gen1: PathBuf,
    identity: M4ceIdentity,
    state_dir: PathBuf,
    calls: u64,
}

impl M4ceClient {
    pub fn new(tool: &Path, gen1: &Path, identity: M4ceIdentity, state_dir: &Path) -> Self {
        Self {
            tool: tool.to_path_buf(),
            gen1: gen1.to_path_buf(),
            identity,
            state_dir: state_dir.to_path_buf(),
            calls: 0,
        }
    }

    pub fn calls(&self) -> u64 {
        self.calls
    }

    pub fn check(
        &mut self,
        snap: &ProjectSnapshot,
        component: &str,
        instance: &str,
        expected_override: Option<&M4ceIdentity>,
        extra_args: &[&str],
    ) -> Result<M4ceOutcome, String> {
        self.calls += 1;
        std::fs::create_dir_all(&self.state_dir)
            .map_err(|e| format!("create m4ce state {}: {e}", self.state_dir.display()))?;
        let expected = expected_override.unwrap_or(&self.identity);
        let entry_stem = snap.entry.strip_suffix(".at").unwrap_or(&snap.entry);
        let files_json: Vec<Json> = snap
            .files
            .iter()
            .map(|f| {
                json!({
                    "name": f.name,
                    "version": f.version,
                    "epoch": f.epoch,
                    "content": f.content,
                })
            })
            .collect();
        let req_json = json!({
            "protocol": M4CE_PROTOCOL,
            "request_id": snap.request_id,
            "package": snap.package,
            "entry": entry_stem,
            "component": component,
            "instance": instance,
            "module_generation": snap.generation,
            "files": files_json,
            "expected": expected.to_json(),
        });
        let req_path = self
            .state_dir
            .join(format!("req-{}-{}.json", self.calls, snap.request_id));
        std::fs::write(
            &req_path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&req_json).map_err(|e| e.to_string())?
            ),
        )
        .map_err(|e| format!("write request {}: {e}", req_path.display()))?;

        let mut cmd = Command::new(&self.tool);
        cmd.arg("check")
            .arg("--gen1")
            .arg(&self.gen1)
            .arg("--request")
            .arg(&req_path)
            .arg("--state")
            .arg(&self.state_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for a in extra_args {
            cmd.arg(a);
        }
        let output = cmd
            .output()
            .map_err(|e| format!("spawn m4-checked-events `{}`: {e}", self.tool.display()))?;
        let exit_code = output.status.code().unwrap_or(3);
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let doc: Json = match serde_json::from_str(&stdout) {
            Ok(v) => v,
            Err(e) => {
                return Ok(M4ceOutcome::Failed {
                    exit_code,
                    code: format!("non-json-response: {e}"),
                    stage: "transport".into(),
                    request_id: None,
                });
            }
        };
        let status = doc["status"].as_str().unwrap_or("failed");
        let code = doc["code"].as_str().unwrap_or("unknown").to_string();
        let stage = doc["stage"].as_str().unwrap_or("unknown").to_string();
        let resp_req_id = doc["request_id"].as_str().map(str::to_string);
        if status == "stale" {
            return Ok(M4ceOutcome::Stale {
                exit_code,
                code,
                request_id: resp_req_id,
            });
        }
        if status == "rejected" {
            let diag = &doc["diagnostic"];
            let located = diag["located"].as_bool().unwrap_or(false);
            let module = diag["module"].as_str().map(str::to_string);
            let range = parse_json_range(&diag["range"]);
            return Ok(M4ceOutcome::Rejected {
                exit_code,
                code,
                stage,
                located,
                module,
                range,
                request_id: resp_req_id,
                snapshot: doc["snapshot"].as_str().map(str::to_string),
                generation: doc["module_generation"].as_i64(),
                component: doc["component"].as_str().map(str::to_string),
                instance: doc["instance"].as_str().map(str::to_string),
            });
        }
        if status != "ok" || exit_code != 0 {
            return Ok(M4ceOutcome::Failed {
                exit_code,
                code,
                stage,
                request_id: resp_req_id,
            });
        }

        // Strict host-side response binding (never trust unchecked response fields).
        let expected_snapshot = snap.m4ce_snapshot_digest();
        let got_snapshot = doc["snapshot"].as_str().unwrap_or("").to_string();
        if doc["protocol"].as_str() != Some(M4CE_PROTOCOL)
            || doc["request_id"].as_str() != Some(snap.request_id.as_str())
            || doc["component"].as_str() != Some(component)
            || doc["instance"].as_str() != Some(instance)
            || doc["module_generation"].as_i64() != Some(snap.generation)
            || got_snapshot != expected_snapshot
        {
            return Err(format!(
                "m4ce-response-binding-mismatch: got snapshot={got_snapshot} want={expected_snapshot}"
            ));
        }
        let resp_id = M4ceIdentity {
            compiler: doc["identity"]["compiler"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            package: doc["identity"]["package"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            checker: doc["identity"]["checker"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        };
        if resp_id != *expected {
            return Err("m4ce-identity-mismatch-on-ok".into());
        }

        let res = &doc["result"];
        let mut handlers = Vec::new();
        for h in res["handlers"].as_array().into_iter().flatten() {
            let mut params = Vec::new();
            for p in h["params"].as_array().into_iter().flatten() {
                params.push(CheckedParamSpec {
                    index: p["index"].as_u64().unwrap_or(0) as usize,
                    name: p["name"].as_str().unwrap_or("").to_string(),
                    ty: p["type"].as_str().unwrap_or("").to_string(),
                    module: p["module"].as_str().unwrap_or("?").to_string(),
                    range: parse_json_range(&p["range"]),
                });
            }
            handlers.push(CheckedHandlerSpec {
                msg: h["msg"].as_str().unwrap_or("").to_string(),
                row: h["row"].as_i64().unwrap_or(-1),
                params,
            });
        }

        let mut sends = Vec::new();
        for s in res["sends"].as_array().into_iter().flatten() {
            let range = parse_json_range(&s["range"])
                .ok_or_else(|| format!("m4ce send lacks valid range: {s}"))?;
            let mut args = Vec::new();
            for a in s["args"].as_array().into_iter().flatten() {
                let arange = parse_json_range(&a["range"])
                    .ok_or_else(|| format!("m4ce arg lacks valid range: {a}"))?;
                args.push(CheckedSendArg {
                    index: a["index"].as_u64().unwrap_or(0) as usize,
                    kind: a["kind"].as_str().unwrap_or("").to_string(),
                    ty: a["type"].as_str().unwrap_or("").to_string(),
                    slice: a["slice"].as_str().unwrap_or("").to_string(),
                    range: arange,
                });
            }
            sends.push(CheckedSendSpec {
                id: s["id"].as_i64().unwrap_or(-1),
                kind: s["kind"].as_str().unwrap_or("").to_string(),
                msg: s["msg"].as_str().unwrap_or("").to_string(),
                handler_row: s["handler_row"].as_i64().unwrap_or(-1),
                slice: s["slice"].as_str().unwrap_or("").to_string(),
                range,
                args,
            });
        }

        Ok(M4ceOutcome::Ok(CheckedEventsBundle {
            request_id: snap.request_id.clone(),
            snapshot: got_snapshot,
            component: component.to_string(),
            instance: instance.to_string(),
            generation: snap.generation,
            identity: resp_id,
            handlers,
            sends,
            publication: doc["publication"].clone(),
        }))
    }
}

fn parse_json_range(v: &Json) -> Option<(usize, usize)> {
    let arr = v.as_array()?;
    if arr.len() != 2 {
        return None;
    }
    let a = usize::try_from(arr[0].as_i64()?).ok()?;
    let b = usize::try_from(arr[1].as_i64()?).ok()?;
    if b < a {
        return None;
    }
    Some((a, b))
}

/// Links a real `M4CE/1` published ABC payload into an executable `ProgramSnapshot`
/// (same real admission/verification path as `m4-checked-events-consumer.rs`).
pub fn link_published_abc(publication: &Json) -> Result<ProgramSnapshot, String> {
    if publication["status"].as_str() != Some("ok") {
        return Err(format!(
            "publication-not-ok: {}",
            publication["message"].as_str().unwrap_or("no publication")
        ));
    }
    let hex = publication["abc_hex"]
        .as_str()
        .ok_or_else(|| "publication lacks abc_hex".to_string())?;
    if hex.is_empty() || hex.len() % 2 != 0 {
        return Err("publication abc_hex invalid".into());
    }
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| {
            u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                .map_err(|e| format!("abc hex decode: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let decoded = ace_av_core::decode_abc(&bytes).map_err(|e| format!("decode abc: {e:?}"))?;
    let schema = match decoded.profile {
        ace_av_core::contract::ABC_PROFILE_COLLECTIONS => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::ABC_PROFILE_OWNED => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::ABC_PROFILE_CLOSURES => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        ace_av_core::contract::ABC_PROFILE_DYNAMIC => ace_av_core::contract::MIR_DYNAMIC_SCHEMA,
        _ => ace_av_core::contract::MIR_DATA_SCHEMA,
    };
    let owner = ace_av_core::mir::OwnerScope {
        schema: schema.into(),
        module: decoded.module.owner.module.clone(),
    };
    let loaded =
        ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("verify abc: {e:?}"))?;
    let int_type = loaded
        .module()
        .types
        .iter()
        .position(|t| *t == MirType::I32)
        .ok_or_else(|| "published module has no i32 type".to_string())?;

    let globals_list = publication["globals"]
        .as_array()
        .ok_or_else(|| "publication lacks globals".to_string())?;
    let mut globals: Vec<MirGlobal> = Vec::new();
    let mut init_names: Vec<String> = Vec::new();
    for g in globals_list {
        let Some(line) = g.as_str() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("global ") {
            let mut words = rest.split_whitespace();
            let name_cell = words.next().ok_or("global missing name")?;
            let lane = words.next().ok_or("global missing lane")?;
            let mutable = words.next() == Some("mut");
            let (name, cell_s) = name_cell
                .rsplit_once('#')
                .ok_or_else(|| format!("global missing #cell: {name_cell}"))?;
            let cell: usize = cell_s.parse().map_err(|e| format!("cell index: {e}"))?;
            if lane != "int" {
                return Err(format!("unsupported global cell lane `{lane}`"));
            }
            if globals.len() <= cell {
                globals.resize(
                    cell + 1,
                    MirGlobal {
                        name: String::new(),
                        ty: int_type as u32,
                        mutable,
                    },
                );
            }
            globals[cell] = MirGlobal {
                name: name.to_string(),
                ty: int_type as u32,
                mutable,
            };
        } else if let Some(rest) = line.strip_prefix("init ") {
            let index: usize = rest.parse().map_err(|e| format!("init index: {e}"))?;
            let func = loaded
                .module()
                .funcs
                .get(index)
                .ok_or("init index out of bounds")?;
            init_names.push(func.name.clone());
        }
    }
    if init_names.is_empty() {
        return Err("publication has no init function".into());
    }
    let mut mir = loaded.module().clone();
    mir.globals = globals.clone();
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split units: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified = ace_av_core::verify_mir(&unit).map_err(|e| format!("verify mir: {e:?}"))?;
        let abc =
            ace_av_core::encode_abc(verified.module()).map_err(|e| format!("encode abc: {e:?}"))?;
        let decoded =
            ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("decode unit: {e:?}"))?;
        let unit_loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify unit: {e:?}"))?;
        codes.push(Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(unit_loaded, 1)
                .map_err(|e| format!("admit unit: {e}"))?,
        ));
    }
    let entry = init_names[0].clone();
    let span_count = codes.len();
    let spans = ace_av_core::span_map::SpanSegments::default();
    ProgramSnapshot::link_with_globals(
        codes,
        &entry,
        1,
        vec![spans; span_count],
        globals,
        &init_names,
    )
    .map_err(|e| format!("link published snapshot: {e}"))
}

fn read_i32_globals(snap: &ProgramSnapshot) -> Result<Vec<i32>, String> {
    snap.global_cells()
        .into_iter()
        .map(|v| match v {
            AvValue::I32(n) => Ok(n),
            other => Err(format!("unexpected non-i32 global value: {other:?}")),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Host Adapter 1: LSP Host Adapter (consumes real M5PS/1 persistent session)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspPublishedDiag {
    pub file: String,
    pub stage: String,
    pub code: String,
    pub byte_range: (usize, usize),
    pub utf16_range: (u64, u64, u64, u64),
    pub slice: String,
}

#[derive(Debug, Clone)]
pub struct LspPublishWitness {
    pub request_id: String,
    pub seq: i64,
    pub rc: i64,
    pub applied: bool,
    pub executed_total: i64,
    pub per_file_counts: BTreeMap<String, i64>,
}

pub struct LspHostAdapter {
    pub session_token: i64,
    pub visible: BTreeMap<String, Vec<LspPublishedDiag>>,
    pub last_applied_seq: i64,
    pub last_result_ref: Option<String>,
    pub history: Vec<LspPublishWitness>,
}

impl LspHostAdapter {
    pub fn new(session_token: i64) -> Self {
        Self {
            session_token,
            visible: BTreeMap::new(),
            last_applied_seq: 0,
            last_result_ref: None,
            history: Vec::new(),
        }
    }

    /// PLAN-1470: Validate a historical `read_hold` reply against the held
    /// snapshot (`slot=<s>/gen=<g>`), never overwriting current `visible`.
    pub fn read_historical_hold(
        &self,
        expected_snapshot_ref: &str,
        reply: &M5SessionReply,
    ) -> Result<ServiceDiagnosticEnvelope, String> {
        let expected = ExpectedCorrelation {
            snapshot: Some(expected_snapshot_ref.to_string()),
            is_historical_hold_read: true,
            ..Default::default()
        };
        project_m5ps_reply_envelope(reply, &expected)
    }

    /// PLAN-1470: Validate a `read_current` reply against the last applied
    /// published snapshot (`slot=<s>/gen=<g>`).
    pub fn read_current_snapshot(
        &self,
        reply: &M5SessionReply,
    ) -> Result<ServiceDiagnosticEnvelope, String> {
        let expected = ExpectedCorrelation {
            snapshot: self.last_result_ref.clone(),
            is_historical_hold_read: true,
            ..Default::default()
        };
        project_m5ps_reply_envelope(reply, &expected)
    }

    pub fn apply_session_reply(
        &mut self,
        snap: &ProjectSnapshot,
        reply: &M5SessionReply,
    ) -> Result<LspPublishWitness, String> {
        // PLAN-1470 (O-1): validate neutral versioned diagnostic envelope and
        // cross-check inner `request` echo against `snap.request_id` BEFORE
        // clearing or updating visible diagnostics.
        let expected_corr = ExpectedCorrelation {
            request_id: Some(snap.request_id.clone()),
            ..Default::default()
        };
        let envelope = project_m5ps_reply_envelope(reply, &expected_corr)?;
        let applied = reply.frame_status == "ok" && reply.rc == 0 && reply.applied == 1;
        let mut counts = BTreeMap::new();
        if applied {
            assert!(
                matches!(
                    envelope.publish_intent,
                    PublishIntent::PublishCleanClear | PublishIntent::PublishDiagnostics
                ),
                "applied reply must carry publishable intent"
            );
            let proj = reply
                .check
                .as_ref()
                .ok_or_else(|| "applied reply missing check projection".to_string())?;
            let mut next_visible: BTreeMap<String, Vec<LspPublishedDiag>> = BTreeMap::new();
            for p in &reply.publishes {
                counts.insert(p.file.clone(), p.count);
                next_visible.insert(p.file.clone(), Vec::new());
            }
            for d in &proj.located {
                let text = snap
                    .file_text(&d.file)
                    .ok_or_else(|| format!("diag references unknown file `{}`", d.file))?;
                // Use neutral UTF-16 converter (rejects mid-codepoint & out-of-bounds spans).
                let neutral_u16 = byte_span_to_utf16_range(
                    text,
                    ByteSpan {
                        start: d.start as u64,
                        end: d.end as u64,
                    },
                )
                .map_err(|e| e.to_string())?;
                let u16r = (
                    neutral_u16.start.line as u64,
                    neutral_u16.start.col as u64,
                    neutral_u16.end.line as u64,
                    neutral_u16.end.col as u64,
                );
                let author_slice = &text[d.start..d.end];
                if author_slice != d.slice {
                    return Err(format!(
                        "lsp-slice-mismatch: author `{author_slice}` != producer `{}`",
                        d.slice
                    ));
                }
                next_visible
                    .entry(d.file.clone())
                    .or_default()
                    .push(LspPublishedDiag {
                        file: d.file.clone(),
                        stage: d.stage.clone(),
                        code: d.code.clone(),
                        byte_range: (d.start, d.end),
                        utf16_range: u16r,
                        slice: d.slice.clone(),
                    });
            }
            // Verify per-file counts match actual located diagnostics exactly.
            for (file, expected_count) in &counts {
                let got = next_visible.get(file).map(Vec::len).unwrap_or(0) as i64;
                if got != *expected_count {
                    return Err(format!(
                        "lsp-publish-count-mismatch on {file}: publish={expected_count} located={got}"
                    ));
                }
            }
            if let Ok(parsed_cur) = parse_m5ps_result_block(&reply.current) {
                self.last_result_ref = Some(parsed_cur.snapshot_ref());
            }
            self.visible = next_visible;
            self.last_applied_seq = reply.seq;
        }
        let witness = LspPublishWitness {
            request_id: snap.request_id.clone(),
            seq: reply.seq,
            rc: reply.rc,
            applied,
            executed_total: reply.executed,
            per_file_counts: counts,
        };
        self.history.push(witness.clone());
        Ok(witness)
    }
}

// ---------------------------------------------------------------------------
// Host Adapter 2: AGE Host Adapter (checked pre-enqueue gate + AV instances)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgeArg {
    Int(i32),
    Str(String),
}

impl AgeArg {
    fn type_name(&self) -> &'static str {
        match self {
            AgeArg::Int(_) => "int",
            AgeArg::Str(_) => "str",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgeDispatchTicket {
    pub generation: i64,
    pub session_seq: i64,
    pub snapshot: String,
}

struct AgeInstanceState {
    runtime: ProgramSnapshot,
    dispatch_count: u64,
}

pub struct AgeHostAdapter {
    active_generation: i64,
    active_session_seq: i64,
    active_snapshot: String,
    active_bundle: Option<CheckedEventsBundle>,
    instances: BTreeMap<String, AgeInstanceState>,
    rejected_dispatches: u64,
}

impl AgeHostAdapter {
    pub fn new() -> Self {
        Self {
            active_generation: 0,
            active_session_seq: 0,
            active_snapshot: String::new(),
            active_bundle: None,
            instances: BTreeMap::new(),
            rejected_dispatches: 0,
        }
    }

    pub fn active_generation(&self) -> i64 {
        self.active_generation
    }

    pub fn active_session_seq(&self) -> i64 {
        self.active_session_seq
    }

    pub fn rejected_dispatches(&self) -> u64 {
        self.rejected_dispatches
    }

    pub fn ticket(&self) -> Option<AgeDispatchTicket> {
        if self.active_bundle.is_none() {
            return None;
        }
        Some(AgeDispatchTicket {
            generation: self.active_generation,
            session_seq: self.active_session_seq,
            snapshot: self.active_snapshot.clone(),
        })
    }

    /// PLAN-1470: Correlated adoption gate that validates BOTH `M5PS/1` and
    /// `M4CE/1` neutral envelopes against expected request/snapshot/generation/
    /// component/instance BEFORE adopting a new generation.
    pub fn adopt_checked_generation_correlated(
        &mut self,
        expected_m5ps: &ExpectedCorrelation,
        expected_m4ce: &ExpectedCorrelation,
        session_reply: &M5SessionReply,
        checked: &M4ceOutcome,
        instance_ids: &[&str],
    ) -> Result<AgeDispatchTicket, String> {
        let sess_env = project_m5ps_reply_envelope(session_reply, expected_m5ps)?;
        if sess_env.terminal != ServiceTerminalKind::Success
            || sess_env.publish_intent != PublishIntent::PublishCleanClear
        {
            return Err(format!(
                "age-session-gate-refused: terminal={:?} intent={:?} (last-good generation {} kept)",
                sess_env.terminal, sess_env.publish_intent, self.active_generation
            ));
        }
        let m4ce_env = project_m4ce_outcome_envelope(checked, expected_m4ce)?;
        if m4ce_env.terminal != ServiceTerminalKind::Success
            || m4ce_env.publish_intent != PublishIntent::PublishCleanClear
        {
            return Err(format!(
                "age-m4ce-gate-refused: terminal={:?} intent={:?} (last-good generation {} kept)",
                m4ce_env.terminal, m4ce_env.publish_intent, self.active_generation
            ));
        }
        self.adopt_checked_generation(session_reply, checked, instance_ids)
    }

    /// Commits a new checked generation only when BOTH `M5PS/1` session check
    /// (`rc == 0 && applied == 1 && status == "publish"`) AND `M4CE/1` succeeded.
    /// On any failure, preserves the previous generation and live instances.
    pub fn adopt_checked_generation(
        &mut self,
        session_reply: &M5SessionReply,
        checked: &M4ceOutcome,
        instance_ids: &[&str],
    ) -> Result<AgeDispatchTicket, String> {
        let expected_req = match checked {
            M4ceOutcome::Ok(b) => Some(b.request_id.clone()),
            _ => None,
        };
        let sess_env = project_m5ps_reply_envelope(
            session_reply,
            &ExpectedCorrelation {
                request_id: expected_req,
                ..Default::default()
            },
        )?;
        let session_clean = sess_env.terminal == ServiceTerminalKind::Success
            && sess_env.publish_intent == PublishIntent::PublishCleanClear
            && session_reply.frame_status == "ok"
            && session_reply.rc == 0
            && session_reply.applied == 1;
        if !session_clean {
            return Err(format!(
                "age-session-gate-refused: frame={} rc={} applied={} (last-good generation {} kept)",
                session_reply.frame_status,
                session_reply.rc,
                session_reply.applied,
                self.active_generation
            ));
        }
        let m4ce_env = project_m4ce_outcome_envelope(checked, &ExpectedCorrelation::default())?;
        let bundle = match checked {
            M4ceOutcome::Ok(b) if m4ce_env.terminal == ServiceTerminalKind::Success => b,
            M4ceOutcome::Rejected {
                code, stage, range, ..
            } => {
                return Err(format!(
                    "age-m4ce-rejected: {stage}/{code} range={range:?} (last-good generation {} kept)",
                    self.active_generation
                ));
            }
            M4ceOutcome::Stale { code, .. } => {
                return Err(format!(
                    "age-m4ce-stale: {code} (last-good generation {} kept)",
                    self.active_generation
                ));
            }
            M4ceOutcome::Failed { code, stage, .. } => {
                return Err(format!(
                    "age-m4ce-failed: {stage}/{code} (last-good generation {} kept)",
                    self.active_generation
                ));
            }
            M4ceOutcome::Ok(_) => {
                return Err("age-m4ce-envelope-not-success".into());
            }
        };
        if bundle.generation <= self.active_generation {
            return Err(format!(
                "age-stale-generation: candidate {} <= active {}",
                bundle.generation, self.active_generation
            ));
        }
        let mut new_instances = BTreeMap::new();
        for id in instance_ids {
            let runtime = link_published_abc(&bundle.publication)?;
            new_instances.insert(
                (*id).to_string(),
                AgeInstanceState {
                    runtime,
                    dispatch_count: 0,
                },
            );
        }
        self.active_generation = bundle.generation;
        self.active_session_seq = session_reply.seq;
        self.active_snapshot = bundle.snapshot.clone();
        self.active_bundle = Some(bundle.clone());
        self.instances = new_instances;
        Ok(self.ticket().expect("active bundle just set"))
    }

    pub fn observe(&self, instance_id: &str) -> Result<Vec<i32>, String> {
        let inst = self
            .instances
            .get(instance_id)
            .ok_or_else(|| format!("age-unknown-instance: `{instance_id}`"))?;
        read_i32_globals(&inst.runtime)
    }

    pub fn dispatch_count(&self, instance_id: &str) -> u64 {
        self.instances
            .get(instance_id)
            .map(|i| i.dispatch_count)
            .unwrap_or(0)
    }

    /// Pre-enqueue checked event dispatch with strict authorization, generation,
    /// signature, and instance-isolation guarantees.
    pub fn dispatch(
        &mut self,
        instance_id: &str,
        msg: &str,
        args: &[AgeArg],
        ticket: &AgeDispatchTicket,
        permit: &HostExecPermit,
    ) -> Result<Vec<i32>, String> {
        if let Err(err) = permit.verify_for(self.active_generation) {
            self.rejected_dispatches += 1;
            return Err(err);
        }
        let Some(bundle) = &self.active_bundle else {
            self.rejected_dispatches += 1;
            return Err("age-no-active-generation".into());
        };
        if ticket.generation != self.active_generation
            || ticket.session_seq != self.active_session_seq
            || ticket.snapshot != self.active_snapshot
        {
            self.rejected_dispatches += 1;
            return Err(format!(
                "age-stale-ticket: ticket(gen={},seq={}) != active(gen={},seq={})",
                ticket.generation,
                ticket.session_seq,
                self.active_generation,
                self.active_session_seq
            ));
        }
        let Some(handler) = bundle.handlers.iter().find(|h| h.msg == msg) else {
            self.rejected_dispatches += 1;
            return Err(format!("age-unknown-message: `{msg}`"));
        };
        if handler.params.len() != args.len() {
            self.rejected_dispatches += 1;
            return Err(format!(
                "age-arity-mismatch: `{msg}` expects {} args, got {}",
                handler.params.len(),
                args.len()
            ));
        }
        for (p, a) in handler.params.iter().zip(args.iter()) {
            if p.ty != a.type_name() {
                self.rejected_dispatches += 1;
                return Err(format!(
                    "age-type-mismatch: `{msg}` param `{}` @{}[{:?}] expects `{}`, got `{}`",
                    p.name,
                    p.module,
                    p.range,
                    p.ty,
                    a.type_name()
                ));
            }
        }
        let values: Vec<AvValue> = args
            .iter()
            .map(|a| match a {
                AgeArg::Int(n) => Ok(AvValue::I32(*n)),
                AgeArg::Str(_) => {
                    Err("age-av-scalar-only: str runtime arg unsupported".to_string())
                }
            })
            .collect::<Result<_, _>>()?;
        let inst = self
            .instances
            .get_mut(instance_id)
            .ok_or_else(|| format!("age-unknown-instance: `{instance_id}`"))?;
        let (outcome, _) = ace_av_core::execute_program_entry_at(
            &inst.runtime,
            &format!("d{}", handler.row),
            &ExecLimits::default(),
            &CancelFlag::default(),
            &values,
        );
        match outcome {
            ExecOutcome::Success { .. } => {
                inst.dispatch_count += 1;
                read_i32_globals(&inst.runtime)
            }
            other => Err(format!(
                "age-av-exec-failed: `{msg}` d{}: {other:?}",
                handler.row
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Host Adapter 3: Component Host Adapter (author spans + bound emission + AV)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundComponentSend {
    pub msg: String,
    pub author_range: (usize, usize),
    pub author_slice: String,
    pub handler_row: i64,
    pub args: Vec<(String, String, (usize, usize))>,
    pub emitted_rust: String,
}

pub struct CompiledComponentVersion {
    pub generation: i64,
    pub session_seq: i64,
    pub hold_token: i64,
    pub snapshot: String,
    pub sends: Vec<BoundComponentSend>,
    runtime: ProgramSnapshot,
}

pub struct ComponentHostAdapter {
    last_good: Option<CompiledComponentVersion>,
    refusals: u64,
}

impl ComponentHostAdapter {
    pub fn new() -> Self {
        Self {
            last_good: None,
            refusals: 0,
        }
    }

    pub fn last_good_generation(&self) -> Option<i64> {
        self.last_good.as_ref().map(|v| v.generation)
    }

    pub fn last_good_hold(&self) -> Option<i64> {
        self.last_good.as_ref().map(|v| v.hold_token)
    }

    pub fn last_good_sends(&self) -> Option<&[BoundComponentSend]> {
        self.last_good.as_ref().map(|v| v.sends.as_slice())
    }

    pub fn refusals(&self) -> u64 {
        self.refusals
    }

    /// Binds every checked send strictly by author byte range & exact author
    /// slice (no string re-parsing fallback!), emits bound Rust dispatch code,
    /// and links the real published ABC. Any failure leaves `last_good` untouched.
    pub fn compile_from_session(
        &mut self,
        snap: &ProjectSnapshot,
        session_reply: &M5SessionReply,
        hold_token: i64,
        checked: &M4ceOutcome,
        required_author_sends: &[(usize, usize)],
    ) -> Result<(), String> {
        let sess_env = match project_m5ps_reply_envelope(
            session_reply,
            &ExpectedCorrelation {
                request_id: Some(snap.request_id.clone()),
                ..Default::default()
            },
        ) {
            Ok(env) => env,
            Err(err) => {
                self.refusals += 1;
                return Err(format!("component-session-correlation-refused: {err}"));
            }
        };
        let session_clean = sess_env.terminal == ServiceTerminalKind::Success
            && sess_env.publish_intent == PublishIntent::PublishCleanClear
            && session_reply.frame_status == "ok"
            && session_reply.rc == 0
            && session_reply.applied == 1;
        if !session_clean {
            self.refusals += 1;
            return Err(format!(
                "component-session-gate-refused: frame={} rc={} applied={}",
                session_reply.frame_status, session_reply.rc, session_reply.applied
            ));
        }
        let m4ce_env = match project_m4ce_outcome_envelope(
            checked,
            &ExpectedCorrelation {
                request_id: Some(snap.request_id.clone()),
                snapshot: Some(snap.m4ce_snapshot_digest()),
                generation: Some(snap.generation as u64),
                ..Default::default()
            },
        ) {
            Ok(env) => env,
            Err(err) => {
                self.refusals += 1;
                return Err(format!("component-m4ce-correlation-refused: {err}"));
            }
        };
        let bundle = match checked {
            M4ceOutcome::Ok(b) if m4ce_env.terminal == ServiceTerminalKind::Success => b,
            M4ceOutcome::Rejected {
                code, stage, range, ..
            } => {
                self.refusals += 1;
                return Err(format!(
                    "component-m4ce-rejected: {stage}/{code} range={range:?}"
                ));
            }
            M4ceOutcome::Stale { code, .. } => {
                self.refusals += 1;
                return Err(format!("component-m4ce-stale: {code}"));
            }
            M4ceOutcome::Failed { code, stage, .. } => {
                self.refusals += 1;
                return Err(format!("component-m4ce-failed: {stage}/{code}"));
            }
            M4ceOutcome::Ok(_) => {
                self.refusals += 1;
                return Err("component-m4ce-envelope-not-success".into());
            }
        };
        let source = snap
            .file_text(&snap.entry)
            .ok_or_else(|| format!("component missing entry `{}`", snap.entry))?;
        let mut bound = Vec::new();
        let mut covered = BTreeSet::new();
        for &(start, end) in required_author_sends {
            if end > source.len()
                || start > end
                || !source.is_char_boundary(start)
                || !source.is_char_boundary(end)
            {
                self.refusals += 1;
                return Err(format!("component-invalid-author-range: {start}..{end}"));
            }
            let author_slice = &source[start..end];
            let Some(found) = bundle
                .sends
                .iter()
                .find(|s| s.range == (start, end) && s.slice == author_slice)
            else {
                self.refusals += 1;
                return Err(format!(
                    "component-unbound-send: `{author_slice}` at {start}..{end} not bound in M4CE/1 checked result"
                ));
            };
            let mut bound_args = Vec::new();
            let mut arg_exprs = Vec::new();
            for a in &found.args {
                let (as_, ae) = a.range;
                if ae > source.len() || &source[as_..ae] != a.slice {
                    self.refusals += 1;
                    return Err(format!(
                        "component-arg-slice-mismatch: `{}` at {as_}..{ae}",
                        a.slice
                    ));
                }
                bound_args.push((a.slice.clone(), a.ty.clone(), a.range));
                arg_exprs.push(format!("/*{}:{}..{}*/ {}", a.ty, as_, ae, a.slice));
            }
            let emitted_rust = format!(
                "Msg::{}({}) /* handler=d{} gen={} */",
                found.msg,
                arg_exprs.join(", "),
                found.handler_row,
                bundle.generation
            );
            covered.insert((start, end));
            bound.push(BoundComponentSend {
                msg: found.msg.clone(),
                author_range: (start, end),
                author_slice: author_slice.to_string(),
                handler_row: found.handler_row,
                args: bound_args,
                emitted_rust,
            });
        }
        if covered.len() != required_author_sends.len() {
            self.refusals += 1;
            return Err("component-duplicate-send-span".into());
        }
        let runtime = link_published_abc(&bundle.publication)?;
        self.last_good = Some(CompiledComponentVersion {
            generation: bundle.generation,
            session_seq: session_reply.seq,
            hold_token,
            snapshot: bundle.snapshot.clone(),
            sends: bound,
            runtime,
        });
        Ok(())
    }

    /// Executes a bound component button send (with literal int args) through
    /// the last-known-good compiled version, gated by `HostExecPermit`.
    pub fn trigger_bound_send(
        &self,
        send_index: usize,
        permit: &HostExecPermit,
    ) -> Result<Vec<i32>, String> {
        let ver = self
            .last_good
            .as_ref()
            .ok_or_else(|| "component-no-compiled-version".to_string())?;
        permit.verify_for(ver.generation)?;
        let send = ver
            .sends
            .get(send_index)
            .ok_or_else(|| format!("component-send-index-oob: {send_index}"))?;
        let mut values = Vec::new();
        for (slice, ty, _) in &send.args {
            if ty != "int" {
                return Err(format!("component-trigger-unsupported-type: `{ty}`"));
            }
            let n: i32 = slice
                .parse()
                .map_err(|_| format!("component-trigger-non-literal-int: `{slice}`"))?;
            values.push(AvValue::I32(n));
        }
        let (outcome, _) = ace_av_core::execute_program_entry_at(
            &ver.runtime,
            &format!("d{}", send.handler_row),
            &ExecLimits::default(),
            &CancelFlag::default(),
            &values,
        );
        match outcome {
            ExecOutcome::Success { .. } => read_i32_globals(&ver.runtime),
            other => Err(format!("component-av-exec-failed: {other:?}")),
        }
    }

    pub fn observe(&self) -> Result<Vec<i32>, String> {
        let ver = self
            .last_good
            .as_ref()
            .ok_or_else(|| "component-no-compiled-version".to_string())?;
        read_i32_globals(&ver.runtime)
    }
}

// ---------------------------------------------------------------------------
// Fixture loader & CLI entrypoint (`verify-joint`)
// ---------------------------------------------------------------------------

fn find_span(source: &str, needle: &str) -> (usize, usize) {
    let start = source
        .find(needle)
        .unwrap_or_else(|| panic!("fixture needle `{needle}` not found"));
    (start, start + needle.len())
}

fn cli_flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn run_verify_joint(args: &[String]) -> Result<(), String> {
    let mut vars = BTreeMap::new();
    for (flag, env) in [
        ("--m5ps-tool", "M5PS_TOOL"),
        ("--m5ps-ordinary", "M5PS_FRONTEND"),
        ("--m5ps-component", "M5PS_COMPONENT_FRONTEND"),
        ("--m4ce-tool", "M4CE_TOOL"),
        ("--gen1", "M4CE_GEN1"),
        ("--m4ce-identity", "M4CE_IDENTITY"),
    ] {
        if let Some(v) = cli_flag(args, flag) {
            vars.insert(env.to_string(), v);
        } else if let Ok(v) = std::env::var(env) {
            vars.insert(env.to_string(), v);
        }
    }
    let tools = PreparedTools::load_from_map(&vars)?;
    let scratch = ScratchDir::new("cli-joint");
    let snap_root = scratch.path().join("snaps");
    let m4ce_state = scratch.path().join("m4ce");
    std::fs::create_dir_all(&snap_root).map_err(|e| e.to_string())?;

    let panel_g1 = include_str!("m5-host-session/fixtures/panel/gen1_good.at");
    let panel_g2 = include_str!("m5-host-session/fixtures/panel/gen2_bad_swapped.at");
    let panel_g3 = include_str!("m5-host-session/fixtures/panel/gen3_repaired.at");

    let mut session = M5psClient::spawn(&tools.m5ps_tool, &tools.m5ps_component, &snap_root)?;
    let opened = session.open("joint-cli", IMPL_AACE)?;
    if opened.rc <= 0 {
        return Err(format!("open failed: rc={}", opened.rc));
    }
    let tok = opened.token;
    let mut m4ce = M4ceClient::new(
        &tools.m4ce_tool,
        &tools.m4ce_gen1,
        tools.m4ce_identity.clone(),
        &m4ce_state,
    );
    let mut lsp = LspHostAdapter::new(tok);
    let mut age = AgeHostAdapter::new();
    let mut comp = ComponentHostAdapter::new();

    // Gen 1 (good)
    let s1 = ProjectSnapshot::new(
        "joint-g1",
        "app",
        "main.at",
        CONFIG_COMPONENT,
        1,
        vec![SourceFile::new("main.at", 1, 1, panel_g1)],
    );
    let r1 = session.check(tok, IMPL_AACE, &s1)?;
    let w1 = lsp.apply_session_reply(&s1, &r1)?;
    let h1 = session.hold(tok, IMPL_AACE)?;
    let c1 = m4ce.check(&s1, "Panel", "panel-a", None, &[])?;
    let t1 = age.adopt_checked_generation(&r1, &c1, &["inst-a", "inst-b"])?;
    let g1_sends = [
        find_span(panel_g1, ".Add(7)"),
        find_span(panel_g1, ".SelectDay(\"mon\", .d)"),
    ];
    comp.compile_from_session(&s1, &r1, h1.hold, &c1, &g1_sends)?;
    let permit1 = HostExecPermit::granted(1, "joint-cli");
    let age_a = age.dispatch("inst-a", "Add", &[AgeArg::Int(7)], &t1, &permit1)?;
    let comp_a = comp.trigger_bound_send(0, &permit1)?;

    // Gen 2 (bad swapped)
    let s2 = ProjectSnapshot::new(
        "joint-g2",
        "app",
        "main.at",
        CONFIG_COMPONENT,
        2,
        vec![SourceFile::new("main.at", 2, 2, panel_g2)],
    );
    let r2 = session.check(tok, IMPL_AACE, &s2)?;
    let w2 = lsp.apply_session_reply(&s2, &r2)?;
    let c2 = m4ce.check(&s2, "Panel", "panel-a", None, &[])?;
    let age_g2_refused = age.adopt_checked_generation(&r2, &c2, &["inst-a"]).is_err();
    let comp_g2_refused = comp
        .compile_from_session(&s2, &r2, 0, &c2, &[find_span(panel_g2, ".Add(7)")])
        .is_err();

    // Gen 3 (repaired)
    let s3 = ProjectSnapshot::new(
        "joint-g3",
        "app",
        "main.at",
        CONFIG_COMPONENT,
        3,
        vec![SourceFile::new("main.at", 3, 3, panel_g3)],
    );
    let r3 = session.check(tok, IMPL_AACE, &s3)?;
    let w3 = lsp.apply_session_reply(&s3, &r3)?;
    let h3 = session.hold(tok, IMPL_AACE)?;
    let c3 = m4ce.check(&s3, "Panel", "panel-a", None, &[])?;
    let t3 = age.adopt_checked_generation(&r3, &c3, &["inst-a"])?;
    let g3_sends = [
        find_span(panel_g3, ".Add(7)"),
        find_span(panel_g3, ".SelectDay(\"mon\", .d)"),
    ];
    comp.compile_from_session(&s3, &r3, h3.hold, &c3, &g3_sends)?;
    let permit3 = HostExecPermit::granted(3, "joint-cli");
    let age_g3 = age.dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t3, &permit3)?;
    let comp_g3 = comp.trigger_bound_send(0, &permit3)?;

    let _ = session.close(tok, IMPL_AACE)?;
    let _ = session.release(tok, IMPL_AACE, h1.hold)?;
    let _ = session.release(tok, IMPL_AACE, h3.hold)?;
    let stats = session.stats()?;
    let exit_code = session.shutdown();

    let summary = json!({
        "status": "ok",
        "session_exit": exit_code,
        "m5ps_executed": r3.executed,
        "m4ce_calls": m4ce.calls(),
        "lsp_seqs": [w1.seq, w2.seq, w3.seq],
        "lsp_counts": [w1.per_file_counts, w2.per_file_counts, w3.per_file_counts],
        "age_gen1_state": age_a,
        "age_gen2_refused": age_g2_refused,
        "age_gen3_state": age_g3,
        "comp_gen1_state": comp_a,
        "comp_gen2_refused": comp_g2_refused,
        "comp_gen3_state": comp_g3,
        "final_stats": stats.stats,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("verify-joint") {
        if let Err(err) = run_verify_joint(&args[1..]) {
            eprintln!("m5-host-session: {err}");
            std::process::exit(3);
        }
        return;
    }
    eprintln!(
        "usage: m5-host-session verify-joint --m5ps-tool <path> --m5ps-ordinary <dir> \
         --m5ps-component <dir> --m4ce-tool <path> --gen1 <dir> --m4ce-identity <file>"
    );
    std::process::exit(1);
}

// ---------------------------------------------------------------------------
// Integration tests (V-01..V-04): zero in-test builds, <= 10.000s each
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::source::age_component::ComponentScenario;
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_with_scenario;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
    use auto_host_runtime::service_diagnostic::{
        decode_service_diagnostic, encode_service_diagnostic,
    };
    use std::sync::OnceLock;
    use std::time::Instant;

    const ORD_MAIN_GOOD: &str = include_str!("m5-host-session/fixtures/ordinary/main_good.at");
    const ORD_MAIN_BAD: &str = include_str!("m5-host-session/fixtures/ordinary/main_bad.at");
    const ORD_UTIL_GOOD: &str = include_str!("m5-host-session/fixtures/ordinary/util_good.at");
    const ORD_UTIL_BAD: &str = include_str!("m5-host-session/fixtures/ordinary/util_bad.at");
    const COMP_SELECTDAY_GOOD: &str = include_str!("m5-host-session/fixtures/selectday/good.at");
    const COMP_SELECTDAY_BAD: &str =
        include_str!("m5-host-session/fixtures/selectday/bad_swapped.at");
    const PANEL_G1_GOOD: &str = include_str!("m5-host-session/fixtures/panel/gen1_good.at");
    const PANEL_G2_BAD: &str = include_str!("m5-host-session/fixtures/panel/gen2_bad_swapped.at");
    const PANEL_G3_REPAIRED: &str = include_str!("m5-host-session/fixtures/panel/gen3_repaired.at");

    fn tools() -> PreparedTools {
        static TOOLS: OnceLock<PreparedTools> = OnceLock::new();
        TOOLS
            .get_or_init(|| PreparedTools::from_env().unwrap_or_else(|e| panic!("{e}")))
            .clone()
    }

    fn record_timing(name: &str, started: Instant) {
        let secs = started.elapsed().as_secs_f64();
        eprintln!("m5-host-session {name}: {secs:.3}s (profile: dev/debug)");
        assert!(
            secs <= 10.0,
            "{name} exceeded the 10.000s new-case wall-time gate: {secs:.3}s"
        );
    }

    #[test]
    fn v01_lsp_session_two_file_bad_repair_and_component_utf16_parity() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v01-lsp");
        let ord_snaps = scratch.path().join("ord-snaps");
        let comp_snaps = scratch.path().join("comp-snaps");
        std::fs::create_dir_all(&ord_snaps).unwrap();
        std::fs::create_dir_all(&comp_snaps).unwrap();

        // Part A: Two-file unsaved project (bad -> repaired -> bad) via M5PS/1 rules-v1.
        let mut ord_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_ordinary, &ord_snaps).unwrap();
        let opened = ord_srv.open("lsp-ord", IMPL_AACE).unwrap();
        assert_eq!(opened.frame_status, "ok");
        assert!(opened.token > 0);
        let tok = opened.token;
        let mut lsp_ord = LspHostAdapter::new(tok);

        let s1 = ProjectSnapshot::new(
            "lsp-ord-1",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            1,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let r1 = ord_srv.check(tok, IMPL_AACE, &s1).unwrap();
        let w1 = lsp_ord.apply_session_reply(&s1, &r1).unwrap();
        assert!(w1.applied && w1.seq == 1 && w1.executed_total == 1);
        assert_eq!(w1.per_file_counts.get("main.at"), Some(&0));
        assert_eq!(w1.per_file_counts.get("util.at"), Some(&1));
        let u_diags = &lsp_ord.visible["util.at"];
        assert_eq!(u_diags.len(), 1);
        assert_eq!(u_diags[0].code, "bind.unresolved");
        assert_eq!(u_diags[0].slice, "nosuch");
        assert_eq!(u_diags[0].byte_range, find_span(ORD_UTIL_BAD, "nosuch"));
        assert_eq!(u_diags[0].utf16_range, (0, 28, 0, 34));

        // Repair util.at -> diagnostics cleared atomically.
        let s2 = ProjectSnapshot::new(
            "lsp-ord-2",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            2,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let r2 = ord_srv.check(tok, IMPL_AACE, &s2).unwrap();
        let w2 = lsp_ord.apply_session_reply(&s2, &r2).unwrap();
        assert!(w2.applied && w2.seq == 2 && w2.executed_total == 2);
        assert_eq!(w2.per_file_counts.get("main.at"), Some(&0));
        assert_eq!(w2.per_file_counts.get("util.at"), Some(&0));
        assert!(lsp_ord.visible["util.at"].is_empty());

        // Break main.at -> diagnostic moves to main.at, util.at remains empty.
        let s3 = ProjectSnapshot::new(
            "lsp-ord-3",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            3,
            vec![
                SourceFile::new("main.at", 2, 1, ORD_MAIN_BAD),
                SourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let r3 = ord_srv.check(tok, IMPL_AACE, &s3).unwrap();
        let w3 = lsp_ord.apply_session_reply(&s3, &r3).unwrap();
        assert!(w3.applied && w3.seq == 3 && w3.executed_total == 3);
        assert_eq!(w3.per_file_counts.get("main.at"), Some(&1));
        assert_eq!(w3.per_file_counts.get("util.at"), Some(&0));
        assert_eq!(lsp_ord.visible["main.at"][0].slice, "nosuch_main");
        assert_eq!(ord_srv.shutdown(), 0);

        // Part B: Continuous single-session component sequence (good -> bad_swapped -> good)
        // on rules-age-component-v1, matching UI-292's locked UTF-16 spans (3,42)-(3,44) and (3,46)-(3,48).
        let mut comp_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &comp_snaps).unwrap();
        let c_open = comp_srv.open("lsp-comp", IMPL_AACE).unwrap();
        let ctok = c_open.token;
        let mut lsp_comp = LspHostAdapter::new(ctok);

        let cg1 = ProjectSnapshot::new(
            "comp-1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, COMP_SELECTDAY_GOOD)],
        );
        let cr1 = comp_srv.check(ctok, IMPL_AACE, &cg1).unwrap();
        let cw1 = lsp_comp.apply_session_reply(&cg1, &cr1).unwrap();
        assert!(cw1.applied && cw1.seq == 1);
        assert!(lsp_comp.visible["main.at"].is_empty());

        let cg2 = ProjectSnapshot::new(
            "comp-2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 1, COMP_SELECTDAY_BAD)],
        );
        let cr2 = comp_srv.check(ctok, IMPL_AACE, &cg2).unwrap();
        let cw2 = lsp_comp.apply_session_reply(&cg2, &cr2).unwrap();
        assert!(cw2.applied && cw2.seq == 2);
        let cdiags = &lsp_comp.visible["main.at"];
        assert_eq!(cdiags.len(), 2);
        assert_eq!(cdiags[0].code, "source.type-mismatch");
        assert_eq!(cdiags[0].slice, ".d");
        assert_eq!(cdiags[0].utf16_range, (3, 42, 3, 44));
        assert_eq!(cdiags[1].code, "source.type-mismatch");
        assert_eq!(cdiags[1].slice, ".s");
        assert_eq!(cdiags[1].utf16_range, (3, 46, 3, 48));

        let cg3 = ProjectSnapshot::new(
            "comp-3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 1, COMP_SELECTDAY_GOOD)],
        );
        let cr3 = comp_srv.check(ctok, IMPL_AACE, &cg3).unwrap();
        let cw3 = lsp_comp.apply_session_reply(&cg3, &cr3).unwrap();
        assert!(cw3.applied && cw3.seq == 3 && cw3.executed_total == 3);
        assert!(lsp_comp.visible["main.at"].is_empty());
        assert_eq!(comp_srv.shutdown(), 0);

        record_timing(
            "v01_lsp_session_two_file_bad_repair_and_component_utf16_parity",
            started,
        );
    }

    #[test]
    fn v02_age_session_checked_events_state_isolation_and_pre_enqueue_refusal() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v02-age");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let mut srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps).unwrap();
        let tok = srv.open("age-panel", IMPL_AACE).unwrap().token;
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let mut age = AgeHostAdapter::new();

        // Gen 1 (good): adopt into two isolated instances.
        let s1 = ProjectSnapshot::new(
            "age-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let r1 = srv.check(tok, IMPL_AACE, &s1).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "panel-1", None, &[]).unwrap();
        let t1 = age
            .adopt_checked_generation(&r1, &c1, &["inst-a", "inst-b"])
            .unwrap();
        let p1 = HostExecPermit::granted(1, "age-host");

        // Pre-enqueue negative controls: wrong type, wrong arity, unknown msg, wrong generation.
        let bad_type = age.dispatch("inst-a", "Add", &[AgeArg::Str("bad".into())], &t1, &p1);
        assert!(bad_type.unwrap_err().contains("age-type-mismatch"));
        let bad_arity = age.dispatch("inst-a", "Add", &[AgeArg::Int(1), AgeArg::Int(2)], &t1, &p1);
        assert!(bad_arity.unwrap_err().contains("age-arity-mismatch"));
        let bad_msg = age.dispatch("inst-a", "NoSuch", &[AgeArg::Int(1)], &t1, &p1);
        assert!(bad_msg.unwrap_err().contains("age-unknown-message"));
        let wrong_gen = AgeDispatchTicket {
            generation: 99,
            ..t1.clone()
        };
        let bad_gen = age.dispatch("inst-a", "Add", &[AgeArg::Int(1)], &wrong_gen, &p1);
        assert!(bad_gen.unwrap_err().contains("age-stale-ticket"));
        // Zero side-effects across both instances!
        assert_eq!(age.observe("inst-a").unwrap(), vec![0, 0, 0]);
        assert_eq!(age.observe("inst-b").unwrap(), vec![0, 0, 0]);
        assert_eq!(age.dispatch_count("inst-a"), 0);
        assert_eq!(age.rejected_dispatches(), 4);

        // Real state transitions with multi-instance isolation.
        assert_eq!(
            age.dispatch("inst-a", "Add", &[AgeArg::Int(7)], &t1, &p1)
                .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(
            age.dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t1, &p1)
                .unwrap(),
            vec![12, 0, 5]
        );
        assert_eq!(
            age.dispatch("inst-b", "Add", &[AgeArg::Int(3)], &t1, &p1)
                .unwrap(),
            vec![3, 0, 3]
        );
        assert_eq!(age.observe("inst-a").unwrap(), vec![12, 0, 5]);
        assert_eq!(age.observe("inst-b").unwrap(), vec![3, 0, 3]);

        // Gen 2 (bad swapped): rejected by both M5PS/1 and M4CE/1; gen 1 stays live & usable.
        let s2 = ProjectSnapshot::new(
            "age-g2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 2, PANEL_G2_BAD)],
        );
        let r2 = srv.check(tok, IMPL_AACE, &s2).unwrap();
        let c2 = m4ce.check(&s2, "Panel", "panel-1", None, &[]).unwrap();
        assert!(
            matches!(c2, M4ceOutcome::Rejected { ref code, .. } if code == "source.type-mismatch")
        );
        assert!(age
            .adopt_checked_generation(&r2, &c2, &["inst-a", "inst-b"])
            .is_err());
        assert_eq!(age.active_generation(), 1);
        assert_eq!(
            age.dispatch("inst-b", "Add", &[AgeArg::Int(4)], &t1, &p1)
                .unwrap(),
            vec![7, 0, 4]
        );

        // Gen 3 (repaired, `.count += delta + 1`): adopted; old gen-1 ticket refused; new arithmetic runs.
        let s3 = ProjectSnapshot::new(
            "age-g3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let r3 = srv.check(tok, IMPL_AACE, &s3).unwrap();
        let c3 = m4ce.check(&s3, "Panel", "panel-1", None, &[]).unwrap();
        let t3 = age.adopt_checked_generation(&r3, &c3, &["inst-a"]).unwrap();
        assert_eq!(age.active_generation(), 3);
        let p3 = HostExecPermit::granted(3, "age-host");
        assert!(age
            .dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t1, &p3)
            .unwrap_err()
            .contains("age-stale-ticket"));
        assert_eq!(age.observe("inst-a").unwrap(), vec![0, 0, 0]);
        assert_eq!(
            age.dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t3, &p3)
                .unwrap(),
            vec![6, 0, 5]
        );
        assert_eq!(srv.shutdown(), 0);
        record_timing(
            "v02_age_session_checked_events_state_isolation_and_pre_enqueue_refusal",
            started,
        );
    }

    #[test]
    fn v03_component_session_author_spans_emission_execution_and_hold_last_good() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v03-comp");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let mut srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps).unwrap();
        let tok = srv.open("comp-panel", IMPL_AACE).unwrap().token;
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let mut comp = ComponentHostAdapter::new();

        // Gen 1 (good): bind by exact author spans, verify emission & live execution.
        let s1 = ProjectSnapshot::new(
            "comp-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let r1 = srv.check(tok, IMPL_AACE, &s1).unwrap();
        let h1 = srv.hold(tok, IMPL_AACE).unwrap();
        assert!(h1.rc > 0 && h1.hold == h1.rc);
        let c1 = m4ce.check(&s1, "Panel", "cal-1", None, &[]).unwrap();

        // Shifted/unbound span must be refused without fallback!
        let bad_span = find_span(PANEL_G1_GOOD, ".Add(7)");
        let shifted = [(bad_span.0 + 1, bad_span.1)];
        assert!(comp
            .compile_from_session(&s1, &r1, h1.hold, &c1, &shifted)
            .unwrap_err()
            .contains("component-unbound-send"));
        assert_eq!(comp.last_good_generation(), None);

        let g1_spans = [
            find_span(PANEL_G1_GOOD, ".Add(7)"),
            find_span(PANEL_G1_GOOD, ".SelectDay(\"mon\", .d)"),
        ];
        comp.compile_from_session(&s1, &r1, h1.hold, &c1, &g1_spans)
            .unwrap();
        assert_eq!(comp.last_good_generation(), Some(1));
        assert_eq!(comp.last_good_hold(), Some(h1.hold));
        let sends = comp.last_good_sends().unwrap();
        assert_eq!(sends.len(), 2);
        assert_eq!(sends[0].msg, "Add");
        assert_eq!(sends[0].author_slice, ".Add(7)");
        assert!(sends[0].emitted_rust.contains("Msg::Add("));
        assert_eq!(sends[1].msg, "SelectDay");
        assert_eq!(sends[1].args[0].0, "\"mon\"");
        assert_eq!(sends[1].args[0].1, "str");
        assert_eq!(sends[1].args[1].0, ".d");
        assert_eq!(sends[1].args[1].1, "int");

        let p1 = HostExecPermit::granted(1, "comp-host");
        assert_eq!(comp.trigger_bound_send(0, &p1).unwrap(), vec![7, 0, 7]);
        assert_eq!(comp.trigger_bound_send(0, &p1).unwrap(), vec![14, 0, 7]);

        // Gen 2 (bad swapped): fails check and NEVER replaces gen 1 compiled version.
        let s2 = ProjectSnapshot::new(
            "comp-g2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 2, PANEL_G2_BAD)],
        );
        let r2 = srv.check(tok, IMPL_AACE, &s2).unwrap();
        let c2 = m4ce.check(&s2, "Panel", "cal-1", None, &[]).unwrap();
        assert!(comp
            .compile_from_session(&s2, &r2, 0, &c2, &[find_span(PANEL_G2_BAD, ".Add(7)")])
            .is_err());
        assert_eq!(comp.last_good_generation(), Some(1));
        assert_eq!(comp.last_good_hold(), Some(h1.hold));
        // Gen 1 remains fully executable!
        assert_eq!(comp.trigger_bound_send(0, &p1).unwrap(), vec![21, 0, 7]);

        // Gen 3 (repaired, `.count += delta + 1`): replaces last_good cleanly.
        let s3 = ProjectSnapshot::new(
            "comp-g3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let r3 = srv.check(tok, IMPL_AACE, &s3).unwrap();
        let h3 = srv.hold(tok, IMPL_AACE).unwrap();
        let c3 = m4ce.check(&s3, "Panel", "cal-1", None, &[]).unwrap();
        let g3_spans = [
            find_span(PANEL_G3_REPAIRED, ".Add(7)"),
            find_span(PANEL_G3_REPAIRED, ".SelectDay(\"mon\", .d)"),
        ];
        comp.compile_from_session(&s3, &r3, h3.hold, &c3, &g3_spans)
            .unwrap();
        assert_eq!(comp.last_good_generation(), Some(3));
        let p3 = HostExecPermit::granted(3, "comp-host");
        assert_eq!(comp.trigger_bound_send(0, &p3).unwrap(), vec![8, 0, 7]);

        assert_eq!(srv.release(tok, IMPL_AACE, h1.hold).unwrap().rc, 0);
        assert_eq!(srv.release(tok, IMPL_AACE, h3.hold).unwrap().rc, 0);
        assert_eq!(srv.shutdown(), 0);
        record_timing(
            "v03_component_session_author_spans_emission_execution_and_hold_last_good",
            started,
        );
    }

    #[test]
    fn v04_joint_three_host_same_source_sequence_and_exec_authorization_gate() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v04-joint");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let mut srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps).unwrap();
        let tok = srv.open("joint-all", IMPL_AACE).unwrap().token;
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let mut lsp = LspHostAdapter::new(tok);
        let mut age = AgeHostAdapter::new();
        let mut comp = ComponentHostAdapter::new();

        // Step 1: Gen 1 good snapshot consumed simultaneously by LSP + AGE + Component.
        let s1 = ProjectSnapshot::new(
            "joint-1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let r1 = srv.check(tok, IMPL_AACE, &s1).unwrap();
        let w1 = lsp.apply_session_reply(&s1, &r1).unwrap();
        assert!(w1.applied && lsp.visible["main.at"].is_empty());
        let h1 = srv.hold(tok, IMPL_AACE).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "joint-inst", None, &[]).unwrap();
        let t1 = age
            .adopt_checked_generation(&r1, &c1, &["joint-inst"])
            .unwrap();
        comp.compile_from_session(
            &s1,
            &r1,
            h1.hold,
            &c1,
            &[
                find_span(PANEL_G1_GOOD, ".Add(7)"),
                find_span(PANEL_G1_GOOD, ".SelectDay(\"mon\", .d)"),
            ],
        )
        .unwrap();
        assert_eq!(t1.snapshot, s1.m4ce_snapshot_digest());
        assert_eq!(t1.session_seq, w1.seq);

        // CRITICAL BOUNDARY: passing check NEVER grants execution authorization!
        let denied = HostExecPermit::denied("untrusted-caller");
        let wrong_gen_permit = HostExecPermit::granted(2, "stale-caller");
        assert!(age
            .dispatch("joint-inst", "Add", &[AgeArg::Int(7)], &t1, &denied)
            .unwrap_err()
            .contains("exec-unauthorized"));
        assert!(age
            .dispatch(
                "joint-inst",
                "Add",
                &[AgeArg::Int(7)],
                &t1,
                &wrong_gen_permit
            )
            .unwrap_err()
            .contains("exec-permit-generation-mismatch"));
        assert!(comp
            .trigger_bound_send(0, &denied)
            .unwrap_err()
            .contains("exec-unauthorized"));
        assert_eq!(age.observe("joint-inst").unwrap(), vec![0, 0, 0]);
        assert_eq!(comp.observe().unwrap(), vec![0, 0, 0]);

        // With explicit permit for gen 1, both AGE and Component produce real transitions.
        let p1 = HostExecPermit::granted(1, "joint-host");
        assert_eq!(
            age.dispatch("joint-inst", "Add", &[AgeArg::Int(7)], &t1, &p1)
                .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(comp.trigger_bound_send(0, &p1).unwrap(), vec![7, 0, 7]);

        // Step 2: Gen 2 bad edit -> LSP publishes 2 diagnostics, AGE & Component hold gen 1.
        let s2 = ProjectSnapshot::new(
            "joint-2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 2, PANEL_G2_BAD)],
        );
        let r2 = srv.check(tok, IMPL_AACE, &s2).unwrap();
        let w2 = lsp.apply_session_reply(&s2, &r2).unwrap();
        assert!(w2.applied && lsp.visible["main.at"].len() == 2);
        assert_eq!(lsp.visible["main.at"][0].slice, ".d");
        assert_eq!(lsp.visible["main.at"][1].slice, "\"mon\"");
        let c2 = m4ce.check(&s2, "Panel", "joint-inst", None, &[]).unwrap();
        assert!(age
            .adopt_checked_generation(&r2, &c2, &["joint-inst"])
            .is_err());
        assert!(comp
            .compile_from_session(&s2, &r2, 0, &c2, &[find_span(PANEL_G2_BAD, ".Add(7)")])
            .is_err());
        assert_eq!(age.active_generation(), 1);
        assert_eq!(comp.last_good_generation(), Some(1));

        // Step 3: Gen 3 repaired -> LSP clears, AGE & Component upgrade to gen 3.
        let s3 = ProjectSnapshot::new(
            "joint-3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let r3 = srv.check(tok, IMPL_AACE, &s3).unwrap();
        let w3 = lsp.apply_session_reply(&s3, &r3).unwrap();
        assert!(w3.applied && lsp.visible["main.at"].is_empty());
        let h3 = srv.hold(tok, IMPL_AACE).unwrap();
        let c3 = m4ce.check(&s3, "Panel", "joint-inst", None, &[]).unwrap();
        let t3 = age
            .adopt_checked_generation(&r3, &c3, &["joint-inst"])
            .unwrap();
        comp.compile_from_session(
            &s3,
            &r3,
            h3.hold,
            &c3,
            &[
                find_span(PANEL_G3_REPAIRED, ".Add(7)"),
                find_span(PANEL_G3_REPAIRED, ".SelectDay(\"mon\", .d)"),
            ],
        )
        .unwrap();
        let p3 = HostExecPermit::granted(3, "joint-host");
        assert_eq!(
            age.dispatch("joint-inst", "Add", &[AgeArg::Int(5)], &t3, &p3)
                .unwrap(),
            vec![6, 0, 5]
        );
        assert_eq!(comp.trigger_bound_send(0, &p3).unwrap(), vec![8, 0, 7]);
        assert_eq!(r3.executed, 3);
        assert_eq!(m4ce.calls(), 3);

        assert_eq!(srv.release(tok, IMPL_AACE, h1.hold).unwrap().rc, 0);
        assert_eq!(srv.release(tok, IMPL_AACE, h3.hold).unwrap().rc, 0);
        assert_eq!(srv.shutdown(), 0);
        record_timing(
            "v04_joint_three_host_same_source_sequence_and_exec_authorization_gate",
            started,
        );
    }

    #[test]
    fn v04_interleaved_late_cancel_wrong_producer_and_tool_failure_keep_last_good() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v04-faults");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let mut srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps).unwrap();
        let tok = srv.open("faults", IMPL_AACE).unwrap().token;
        let mut lsp = LspHostAdapter::new(tok);
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let mut age = AgeHostAdapter::new();

        // Establish known-good gen 1 (clean on LSP & live on AGE).
        let s1 = ProjectSnapshot::new(
            "f-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let r1 = srv.check(tok, IMPL_AACE, &s1).unwrap();
        assert!(lsp.apply_session_reply(&s1, &r1).unwrap().applied);
        let c1 = m4ce.check(&s1, "Panel", "inst-1", None, &[]).unwrap();
        let t1 = age.adopt_checked_generation(&r1, &c1, &["inst-1"]).unwrap();
        let p1 = HostExecPermit::granted(1, "fault-host");
        assert_eq!(
            age.dispatch("inst-1", "Add", &[AgeArg::Int(2)], &t1, &p1)
                .unwrap(),
            vec![2, 0, 2]
        );

        // 1) Interleaved late result: submit seq 2 (bad), submit seq 3 (good),
        // complete seq 3, then late complete seq 2 -> rc=13, applied=0, LSP stays clean!
        let s2_bad = ProjectSnapshot::new(
            "f-s2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 1, PANEL_G2_BAD)],
        );
        let s3_good = ProjectSnapshot::new(
            "f-s3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let sub2 = srv.submit(tok, IMPL_AACE, &s2_bad).unwrap();
        let sub3 = srv.submit(tok, IMPL_AACE, &s3_good).unwrap();
        assert!(sub3.seq > sub2.seq);
        let comp3 = srv
            .complete(tok, IMPL_AACE, sub3.seq, &s3_good, &s3_good, false)
            .unwrap();
        assert_eq!((comp3.rc, comp3.applied), (0, 1));
        assert!(lsp.apply_session_reply(&s3_good, &comp3).unwrap().applied);
        let late2 = srv
            .complete(tok, IMPL_AACE, sub2.seq, &s2_bad, &s3_good, false)
            .unwrap();
        assert_eq!((late2.rc, late2.applied), (13, 0));
        let w_late = lsp.apply_session_reply(&s2_bad, &late2).unwrap();
        assert!(!w_late.applied);
        assert!(lsp.visible["main.at"].is_empty());

        // 2) Explicit cancellation on M5PS/1 (rc=5) & M4CE/1 (--cancel-file -> exit 3 cancelled).
        let sub4 = srv.submit(tok, IMPL_AACE, &s2_bad).unwrap();
        let canc = srv
            .complete(tok, IMPL_AACE, sub4.seq, &s2_bad, &s2_bad, true)
            .unwrap();
        assert_eq!((canc.rc, canc.applied), (5, 0));
        assert!(!lsp.apply_session_reply(&s2_bad, &canc).unwrap().applied);
        assert!(lsp.visible["main.at"].is_empty());

        let cancel_flag = scratch.path().join("cancel.flag");
        std::fs::write(&cancel_flag, "cancel\n").unwrap();
        let cancel_path = cancel_flag.to_string_lossy().to_string();
        let c_canc = m4ce
            .check(
                &s3_good,
                "Panel",
                "inst-1",
                None,
                &["--cancel-file", &cancel_path],
            )
            .unwrap();
        assert!(
            matches!(c_canc, M4ceOutcome::Failed { exit_code: 3, ref code, .. } if code == "cancelled")
        );
        assert!(age
            .adopt_checked_generation(&comp3, &c_canc, &["inst-1"])
            .is_err());

        // 3) Same-version different-bytes tampering (rc=18) -> refused, last-good preserved.
        let s_same_ver = ProjectSnapshot::new(
            "f-tamper",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            4,
            vec![SourceFile::new("main.at", 4, 1, PANEL_G2_BAD)],
        );
        let s_same_ver_cur = ProjectSnapshot::new(
            "f-tamper",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            4,
            vec![SourceFile::new("main.at", 4, 1, PANEL_G1_GOOD)],
        );
        let sub5 = srv.submit(tok, IMPL_AACE, &s_same_ver).unwrap();
        let mismatch = srv
            .complete(
                tok,
                IMPL_AACE,
                sub5.seq,
                &s_same_ver,
                &s_same_ver_cur,
                false,
            )
            .unwrap();
        assert_eq!((mismatch.rc, mismatch.applied), (18, 0));

        // 4) Wrong impl (submit/check -> -1, read_current -> 12), wrong frontend (rejected frontend-unknown), wrong M4CE producer identity.
        let wrong_impl = srv.check(tok, "race-impostor", &s2_bad).unwrap();
        assert_eq!((wrong_impl.rc, wrong_impl.applied), (-1, 0));
        let wrong_impl_read = srv.read_current(tok, "race-impostor").unwrap();
        assert_eq!(wrong_impl_read.rc, 12);
        let wrong_fe = srv
            .check_with_frontend(tok, IMPL_AACE, &s2_bad, &"0".repeat(64))
            .unwrap();
        assert_eq!(wrong_fe.frame_status, "rejected");
        assert_eq!(wrong_fe.frame_code, "frontend-unknown");

        let bad_id = M4ceIdentity {
            compiler: "0".repeat(64),
            package: t.m4ce_identity.package.clone(),
            checker: M4CE_CHECKER.into(),
        };
        let c_wrong_id = m4ce
            .check(&s3_good, "Panel", "inst-1", Some(&bad_id), &[])
            .unwrap();
        assert!(
            matches!(c_wrong_id, M4ceOutcome::Rejected { exit_code: 2, ref code, .. } if code == "wrong-compiler")
        );

        // 5) Tool failure (invalid UTF-8 bytes -> CHECK MODULE_ERR -> rc=15),
        //    bad result (`probe=file` -> rc=16), and M4CE timeout (`--timeout-ms 0` -> exit 3).
        let s_hard_fail = ProjectSnapshot::new(
            "f-hard-fail",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            5,
            vec![SourceFile::from_bytes(
                "main.at",
                5,
                5,
                vec![0xff, 0xfe, 0x0a],
            )],
        );
        let r_hard_fail = srv.check(tok, IMPL_AACE, &s_hard_fail).unwrap();
        assert_eq!((r_hard_fail.rc, r_hard_fail.applied), (15, 0));
        let s_probe = s2_bad.clone().with_probe("file");
        let r_probe = srv.check(tok, IMPL_AACE, &s_probe).unwrap();
        assert_eq!((r_probe.rc, r_probe.applied), (16, 0));
        let c_timeout = m4ce
            .check(&s3_good, "Panel", "inst-1", None, &["--timeout-ms", "0"])
            .unwrap();
        assert!(
            matches!(c_timeout, M4ceOutcome::Failed { exit_code: 3, ref code, .. } if code == "timeout")
        );

        // 6) Stale M4CE generation (generation 0 < accepted generation 1) -> exit 4 stale.
        let s_stale = ProjectSnapshot::new(
            "f-stale",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            0,
            vec![SourceFile::new("main.at", 1, 0, PANEL_G1_GOOD)],
        );
        let c_stale = m4ce.check(&s_stale, "Panel", "inst-1", None, &[]).unwrap();
        assert!(
            matches!(c_stale, M4ceOutcome::Stale { exit_code: 4, ref code, .. } if code == "stale-generation")
        );

        // After ALL faults: LSP stays clean, AGE gen 1 stays live & usable!
        assert!(lsp.visible["main.at"].is_empty());
        assert_eq!(age.active_generation(), 1);
        assert_eq!(
            age.dispatch("inst-1", "Add", &[AgeArg::Int(5)], &t1, &p1)
                .unwrap(),
            vec![7, 0, 5]
        );
        assert_eq!(srv.shutdown(), 0);
        record_timing(
            "v04_interleaved_late_cancel_wrong_producer_and_tool_failure_keep_last_good",
            started,
        );
    }

    #[test]
    fn v04_restart_old_handle_reuse_refusal_and_final_hold_release() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("v04-lifecycle");
        let snaps1 = scratch.path().join("snaps-1");
        let snaps2 = scratch.path().join("snaps-2");
        std::fs::create_dir_all(&snaps1).unwrap();
        std::fs::create_dir_all(&snaps2).unwrap();

        let mut srv1 = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps1).unwrap();
        let tok = srv1.open("life-proj", IMPL_AACE).unwrap().token;
        let s1 = ProjectSnapshot::new(
            "life-1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, COMP_SELECTDAY_BAD)],
        );
        let r1 = srv1.check(tok, IMPL_AACE, &s1).unwrap();
        assert_eq!((r1.rc, r1.applied), (0, 1));

        // Two distinct hosts acquire independent read-only holds on the published snapshot.
        let h1 = srv1.hold(tok, IMPL_AACE).unwrap();
        let h2 = srv1.hold(tok, IMPL_AACE).unwrap();
        assert!(h1.rc > 0 && h1.hold == h1.rc);
        assert!(h2.rc > 0 && h2.hold == h2.rc);
        assert!(h2.hold > h1.hold);

        // Close session: read_current (11) and new hold (-6) refused, but BOTH explicit holds survive!
        assert_eq!(srv1.close(tok, IMPL_AACE).unwrap().rc, 0);
        assert_eq!(srv1.read_current(tok, IMPL_AACE).unwrap().rc, 11);
        assert_eq!(srv1.hold(tok, IMPL_AACE).unwrap().rc, -6);
        let rh1 = srv1.read_hold(h1.hold, IMPL_AACE).unwrap();
        let rh2 = srv1.read_hold(h2.hold, IMPL_AACE).unwrap();
        assert_eq!(rh1.rc, 0);
        assert_eq!(rh2.rc, 0);
        assert!(rh1.result.contains("RESULT "));

        // Release h1: h2 still readable; duplicate release of h1 returns 22.
        assert_eq!(srv1.release(tok, IMPL_AACE, h1.hold).unwrap().rc, 0);
        assert_eq!(srv1.release(tok, IMPL_AACE, h1.hold).unwrap().rc, 22);
        assert_eq!(srv1.read_hold(h2.hold, IMPL_AACE).unwrap().rc, 0);

        // Final release of h2: result slot reclaimed (results=0 holds=0 refs=0 rows=0 bytes=0).
        assert_eq!(srv1.release(tok, IMPL_AACE, h2.hold).unwrap().rc, 0);
        let after_final = srv1.stats().unwrap();
        assert!(
            after_final
                .stats
                .contains("results=0 holds=0 refs=0 rows=0 bytes=0"),
            "expected zeroed result/hold resources after final release, got `{}`",
            after_final.stats
        );
        let dead_read = srv1.read_hold(h2.hold, IMPL_AACE).unwrap();
        assert!(dead_read.rc == 20 || dead_read.rc == 22);
        assert_eq!(srv1.shutdown(), 0);

        // Process restart: fresh M5PS/1 process MUST reject old session token & hold token!
        let mut srv2 = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps2).unwrap();
        let reuse_read = srv2.read_current(tok, IMPL_AACE).unwrap();
        assert_eq!(reuse_read.rc, 10, "old token must be unknown after restart");
        let reuse_check = srv2.check(tok, IMPL_AACE, &s1).unwrap();
        assert_eq!(
            reuse_check.rc, -5,
            "old token check must be refused after restart"
        );
        let reuse_hold = srv2.read_hold(h1.hold, IMPL_AACE).unwrap();
        assert_eq!(
            reuse_hold.rc, 20,
            "old hold token must be unknown after restart"
        );
        let reuse_rel = srv2.release(tok, IMPL_AACE, h1.hold).unwrap();
        assert_eq!(
            reuse_rel.rc, 10,
            "old session+hold release must be refused as unknown session (10) after restart"
        );
        assert_eq!(srv2.shutdown(), 0);

        record_timing(
            "v04_restart_old_handle_reuse_refusal_and_final_hold_release",
            started,
        );
    }

    #[test]
    fn v04_default_race_product_path_unchanged_without_aace_opt_in() {
        let started = Instant::now();

        // 1) Empty env selects DefaultRace without requiring any AACE tools.
        let empty = BTreeMap::new();
        assert_eq!(
            HostBackendSelection::from_env_map(&empty),
            HostBackendSelection::DefaultRace
        );

        // 2) Partial AACE env is an explicit InvalidSelection, NEVER silent fallback to RACE.
        let mut partial = BTreeMap::new();
        partial.insert("M5PS_TOOL".into(), "/nonexistent/m5ps".into());
        assert!(matches!(
            HostBackendSelection::from_env_map(&partial),
            HostBackendSelection::InvalidSelection(ref msg) if msg.contains("never falls back")
        ));

        // 3) Default in-process RACE path compiles the same Panel fixture with zero AACE tools.
        let inputs = vec![PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: "main".into(),
            source: PANEL_G1_GOOD.into(),
            provider: None,
        }];
        let caps = vec![PACKAGES_CAPABILITY.to_string()];
        let compiled = compile_age_package_with_scenario(
            &inputs,
            "app::main",
            LegacyWidgetAlias::Reject,
            &caps,
            &ComponentScenario {
                instances: 1,
                ops: Vec::new(),
            },
        );
        assert!(
            compiled.is_ok(),
            "default RACE path failed on PANEL_G1_GOOD: {:?}",
            compiled.err()
        );

        record_timing(
            "v04_default_race_product_path_unchanged_without_aace_opt_in",
            started,
        );
    }

    #[test]
    fn v04_missing_or_corrupt_prepared_tools_fail_with_named_error() {
        let started = Instant::now();
        let scratch = ScratchDir::new("v04-prep-neg");

        // Missing env vars -> PREPARATION MISSING.
        let empty = BTreeMap::new();
        let err = PreparedTools::load_from_map(&empty).unwrap_err();
        assert!(err.starts_with("PREPARATION MISSING:"), "got `{err}`");

        // Tampered M5PS IDENTITY -> PREPARATION CORRUPT.
        let fake_fe = scratch.path().join("bad-fe");
        std::fs::create_dir_all(&fake_fe).unwrap();
        std::fs::write(
            fake_fe.join("MANIFEST"),
            "m5ps-frontend/1\nconfig\trules-v1\n",
        )
        .unwrap();
        std::fs::write(fake_fe.join("IDENTITY"), format!("{}\n", "a".repeat(64))).unwrap();
        std::fs::write(fake_fe.join("session-driver"), b"stub").unwrap();
        let fe_err = PreparedFrontend::load_m5ps(&fake_fe, CONFIG_ORDINARY).unwrap_err();
        assert!(fe_err.starts_with("PREPARATION CORRUPT:"), "got `{fe_err}`");

        // Wrong config in valid manifest -> PREPARATION STALE.
        let manifest = "m5ps-frontend/1\nconfig\trules-v1\n";
        let valid_id = blake3::hash(format!("m5ps/native-frontend/1|{manifest}").as_bytes())
            .to_hex()
            .to_string();
        std::fs::write(fake_fe.join("IDENTITY"), format!("{valid_id}\n")).unwrap();
        let stale_err = PreparedFrontend::load_m5ps(&fake_fe, CONFIG_COMPONENT).unwrap_err();
        assert!(
            stale_err.starts_with("PREPARATION STALE:"),
            "got `{stale_err}`"
        );

        record_timing(
            "v04_missing_or_corrupt_prepared_tools_fail_with_named_error",
            started,
        );
    }

    #[test]
    fn p1470_v01_four_sources_envelope_and_roundtrip() {
        use auto_host_runtime::service_diagnostic::{from_ace_run_report, Utf16Position};
        use auto_host_runtime::{AceOutcome, AceRunReport, AceValue};

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1470-v01");
        let ord_snaps = scratch.path().join("ord");
        let comp_snaps = scratch.path().join("comp");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&ord_snaps).unwrap();
        std::fs::create_dir_all(&comp_snaps).unwrap();

        // Source 1: Real M5PS/1 (bad `nosuch` -> SourceDiagnostic; repaired -> PublishCleanClear)
        // plus M4PC/1 single-shot projection over the exact same real M4PC-AUTO/1 payload.
        let mut ord_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_ordinary, &ord_snaps).unwrap();
        let tok = ord_srv.open("p1470-v01-ord", IMPL_AACE).unwrap().token;
        let s_bad = ProjectSnapshot::new(
            "p1470-ord-bad",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            1,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let r_bad = ord_srv.check(tok, IMPL_AACE, &s_bad).unwrap();
        let exp_bad = ExpectedCorrelation {
            request_id: Some("p1470-ord-bad".into()),
            ..Default::default()
        };
        let env_m5_bad = project_m5ps_reply_envelope(&r_bad, &exp_bad).unwrap();
        assert_eq!(env_m5_bad.schema, SERVICE_DIAGNOSTIC_SCHEMA);
        assert_eq!(env_m5_bad.version, SERVICE_DIAGNOSTIC_VERSION);
        assert_eq!(env_m5_bad.source, ServiceDiagSource::M5ProjectSession);
        assert_eq!(env_m5_bad.source_protocol, "M5PS/1");
        assert_eq!(env_m5_bad.terminal, ServiceTerminalKind::SourceDiagnostic);
        assert_eq!(env_m5_bad.publish_intent, PublishIntent::PublishDiagnostics);
        assert_eq!(env_m5_bad.diagnostics.len(), 1);
        assert_eq!(env_m5_bad.diagnostics[0].code, "bind.unresolved");
        assert_eq!(
            env_m5_bad.diagnostics[0].span,
            Some(ByteSpan { start: 28, end: 34 })
        );
        assert_eq!(env_m5_bad.diagnostics[0].slice.as_deref(), Some("nosuch"));
        let wire_m5 = encode_service_diagnostic(&env_m5_bad).unwrap();
        assert_eq!(decode_service_diagnostic(&wire_m5).unwrap(), env_m5_bad);

        // Single-shot M4PC/1 envelope over the same real projection.
        let proj_bad = r_bad.check.as_ref().expect("real M4PC-AUTO/1 projection");
        let env_m4pc = project_m4pc_projection_envelope(proj_bad, &exp_bad).unwrap();
        assert_eq!(env_m4pc.source, ServiceDiagSource::M4ProjectCheck);
        assert_eq!(env_m4pc.source_protocol, "M4PC/1");
        assert_eq!(env_m4pc.diagnostics, env_m5_bad.diagnostics);
        assert_eq!(
            decode_service_diagnostic(&encode_service_diagnostic(&env_m4pc).unwrap()).unwrap(),
            env_m4pc
        );

        let s_clean = ProjectSnapshot::new(
            "p1470-ord-clean",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            2,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let r_clean = ord_srv.check(tok, IMPL_AACE, &s_clean).unwrap();
        let env_m5_clean = project_m5ps_reply_envelope(
            &r_clean,
            &ExpectedCorrelation {
                request_id: Some("p1470-ord-clean".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(env_m5_clean.terminal, ServiceTerminalKind::Success);
        assert_eq!(
            env_m5_clean.publish_intent,
            PublishIntent::PublishCleanClear
        );
        assert!(env_m5_clean.diagnostics.is_empty());
        assert_eq!(ord_srv.shutdown(), 0);

        // Source 2: Real M4CE/1 (Ok, semantic Rejected, auth wrong-compiler Rejected, Stale, Cancelled)
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let g1 = ProjectSnapshot::new(
            "p1470-m4ce-ok",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let c_ok = m4ce.check(&g1, "Panel", "inst-v01", None, &[]).unwrap();
        let env_c_ok = project_m4ce_outcome_envelope(
            &c_ok,
            &ExpectedCorrelation {
                request_id: Some("p1470-m4ce-ok".into()),
                snapshot: Some(g1.m4ce_snapshot_digest()),
                generation: Some(1),
                component_or_instance: Some("Panel/inst-v01".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(env_c_ok.source, ServiceDiagSource::M4CheckedEvents);
        assert_eq!(env_c_ok.terminal, ServiceTerminalKind::Success);
        assert_eq!(env_c_ok.publish_intent, PublishIntent::PublishCleanClear);
        assert_eq!(
            decode_service_diagnostic(&encode_service_diagnostic(&env_c_ok).unwrap()).unwrap(),
            env_c_ok
        );

        let g2_bad = ProjectSnapshot::new(
            "p1470-m4ce-bad",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 2, PANEL_G2_BAD)],
        );
        let c_bad = m4ce.check(&g2_bad, "Panel", "inst-v01", None, &[]).unwrap();
        let env_c_bad = project_m4ce_outcome_envelope(
            &c_bad,
            &ExpectedCorrelation {
                request_id: Some("p1470-m4ce-bad".into()),
                generation: Some(2),
                component_or_instance: Some("Panel/inst-v01".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(env_c_bad.terminal, ServiceTerminalKind::SourceDiagnostic);
        assert_eq!(env_c_bad.publish_intent, PublishIntent::PublishDiagnostics);
        assert_eq!(env_c_bad.diagnostics[0].code, "source.type-mismatch");
        assert_eq!(
            decode_service_diagnostic(&encode_service_diagnostic(&env_c_bad).unwrap()).unwrap(),
            env_c_bad
        );

        let wrong_id = M4ceIdentity {
            compiler: "0".repeat(64),
            package: t.m4ce_identity.package.clone(),
            checker: M4CE_CHECKER.into(),
        };
        let c_auth = m4ce
            .check(&g1, "Panel", "inst-v01", Some(&wrong_id), &[])
            .unwrap();
        let env_c_auth =
            project_m4ce_outcome_envelope(&c_auth, &ExpectedCorrelation::default()).unwrap();
        assert_eq!(
            env_c_auth.terminal,
            ServiceTerminalKind::AuthorizationDenied
        );
        assert_eq!(env_c_auth.publish_intent, PublishIntent::RetainLastGood);

        let g0_stale = ProjectSnapshot::new(
            "p1470-m4ce-stale",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            0,
            vec![SourceFile::new("main.at", 1, 0, PANEL_G1_GOOD)],
        );
        let c_stale = m4ce
            .check(&g0_stale, "Panel", "inst-v01", None, &[])
            .unwrap();
        let env_c_stale =
            project_m4ce_outcome_envelope(&c_stale, &ExpectedCorrelation::default()).unwrap();
        assert_eq!(env_c_stale.terminal, ServiceTerminalKind::Stale);
        assert_eq!(env_c_stale.publish_intent, PublishIntent::RetainLastGood);

        // Source 3 & 4: Real Rust frontend (`ace_core`) + HostRuntime (`AceRunReport`)
        // projected into the exact same schema/version and round-tripped.
        let core_err = ace_core::source::compile_scalar_source(
            "fn hello() int { return nosuch }\n",
            "hello",
            &[],
        )
        .expect_err("nosuch must fail in ace_core");
        let env_core = ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.into(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::RustFrontend,
            source_protocol: ServiceDiagSource::RustFrontend.protocol_tag().into(),
            operation: "check".into(),
            terminal: ServiceTerminalKind::SourceDiagnostic,
            publish_intent: PublishIntent::PublishDiagnostics,
            correlation: RequestCorrelation {
                request_id: Some("p1470-core".into()),
                file_id: Some("util.at".into()),
                ..Default::default()
            },
            diagnostics: core_err
                .iter()
                .map(|d| ServiceDiagItem {
                    stage: d.stage.as_str().into(),
                    code: d.code.clone(),
                    message: d.message.clone(),
                    span: Some(ByteSpan {
                        start: d.span.start as u64,
                        end: d.span.end as u64,
                    }),
                    file_id: Some("util.at".into()),
                    decl_kind: None,
                    decl_span: None,
                    slice: None,
                    surface_fact: None,
                })
                .collect(),
            raw_status: Some("diagnostic".into()),
            raw_rc: None,
            error_code: None,
            error_message: None,
        };
        let wire_core = encode_service_diagnostic(&env_core).unwrap();
        assert_eq!(decode_service_diagnostic(&wire_core).unwrap(), env_core);
        let u16_core = byte_span_to_utf16_range(
            "fn hello() int { return nosuch }\n",
            env_core.diagnostics[0].span.unwrap(),
        )
        .unwrap();
        assert_eq!(u16_core.start, Utf16Position { line: 0, col: 24 });
        assert_eq!(u16_core.end, Utf16Position { line: 0, col: 30 });

        let host_rep = AceRunReport {
            engine: "av",
            outcome: AceOutcome::Success {
                value: AceValue::I32(42),
                steps: 3,
            },
            diag_count: 0,
            diagnostics: Vec::new(),
            callee_count: None,
            rejected_count: None,
            wall_ms: 0.1,
            console: None,
        };
        let env_host =
            from_ace_run_report("run", &host_rep, RequestCorrelation::default()).unwrap();
        assert_eq!(env_host.source, ServiceDiagSource::HostRuntime);
        assert_eq!(
            decode_service_diagnostic(&encode_service_diagnostic(&env_host).unwrap()).unwrap(),
            env_host
        );

        // Incompatible version rejected by shared decoder.
        let bad_ver = String::from_utf8(wire_m5)
            .unwrap()
            .replace("\"version\":1", "\"version\":99");
        assert_eq!(
            decode_service_diagnostic(bad_ver.as_bytes())
                .unwrap_err()
                .code,
            "diag.unsupported-version"
        );

        record_timing("p1470_v01_four_sources_envelope_and_roundtrip", started);
    }

    #[test]
    fn p1470_v02_selectday_utf16_clear_and_historical_hold_read() {
        use auto_host_runtime::service_diagnostic::Utf16Position;

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1470-v02");
        let ord_snaps = scratch.path().join("ord");
        let comp_snaps = scratch.path().join("comp");
        std::fs::create_dir_all(&ord_snaps).unwrap();
        std::fs::create_dir_all(&comp_snaps).unwrap();

        // 1) Two-file unsaved project: bad -> hold -> repair (explicit clear) ->
        //    read_current matches NEW clean snapshot, read_hold matches HELD historical snapshot!
        let mut ord_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_ordinary, &ord_snaps).unwrap();
        let tok = ord_srv.open("p1470-v02-ord", IMPL_AACE).unwrap().token;
        let mut lsp_ord = LspHostAdapter::new(tok);

        let s1_bad = ProjectSnapshot::new(
            "v02-ord-1",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            1,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let r1 = ord_srv.check(tok, IMPL_AACE, &s1_bad).unwrap();
        let w1 = lsp_ord.apply_session_reply(&s1_bad, &r1).unwrap();
        assert!(w1.applied);
        assert_eq!(lsp_ord.visible["util.at"][0].utf16_range, (0, 28, 0, 34));
        let held_ref_v1 = lsp_ord
            .last_result_ref
            .clone()
            .expect("v1 result slot/gen recorded");
        let h1 = ord_srv.hold(tok, IMPL_AACE).unwrap();
        assert!(h1.rc > 0);

        let s2_good = ProjectSnapshot::new(
            "v02-ord-2",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            2,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let r2 = ord_srv.check(tok, IMPL_AACE, &s2_good).unwrap();
        let w2 = lsp_ord.apply_session_reply(&s2_good, &r2).unwrap();
        assert!(w2.applied);
        assert!(lsp_ord.visible["util.at"].is_empty());
        let cur_ref_v2 = lsp_ord
            .last_result_ref
            .clone()
            .expect("v2 result slot/gen recorded");
        assert_ne!(cur_ref_v2, held_ref_v1);

        // Next read_current matches NEW v2 clean snapshot!
        let rc_now = ord_srv.read_current(tok, IMPL_AACE).unwrap();
        let env_cur = lsp_ord.read_current_snapshot(&rc_now).unwrap();
        assert_eq!(env_cur.terminal, ServiceTerminalKind::Success);
        assert_eq!(env_cur.publish_intent, PublishIntent::PublishCleanClear);
        assert_eq!(
            env_cur.correlation.snapshot.as_deref(),
            Some(cur_ref_v2.as_str())
        );

        // Historical read_hold matches OLD v1 held snapshot with 1 diagnostic (`nosuch`)!
        let rh_old = ord_srv.read_hold(h1.hold, IMPL_AACE).unwrap();
        let env_hold = lsp_ord.read_historical_hold(&held_ref_v1, &rh_old).unwrap();
        assert_eq!(env_hold.terminal, ServiceTerminalKind::SourceDiagnostic);
        assert_eq!(env_hold.publish_intent, PublishIntent::PublishDiagnostics);
        assert_eq!(
            env_hold.correlation.snapshot.as_deref(),
            Some(held_ref_v1.as_str())
        );
        assert_eq!(env_hold.diagnostics.len(), 1);
        assert_eq!(env_hold.diagnostics[0].slice.as_deref(), Some("nosuch"));

        // Passing the wrong expected snapshot to read_historical_hold MUST fail!
        assert!(lsp_ord
            .read_historical_hold(&cur_ref_v2, &rh_old)
            .unwrap_err()
            .contains("diag.correlation-snapshot-mismatch"));

        assert_eq!(ord_srv.release(tok, IMPL_AACE, h1.hold).unwrap().rc, 0);
        assert_eq!(ord_srv.shutdown(), 0);

        // 2) SelectDay component: good -> bad -> repaired, locked UTF-16 spans (3,42)..(3,44) & (3,46)..(3,48).
        let mut comp_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &comp_snaps).unwrap();
        let ctok = comp_srv.open("p1470-v02-comp", IMPL_AACE).unwrap().token;
        let mut lsp_comp = LspHostAdapter::new(ctok);

        let cg1 = ProjectSnapshot::new(
            "v02-sd-1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, COMP_SELECTDAY_GOOD)],
        );
        let cr1 = comp_srv.check(ctok, IMPL_AACE, &cg1).unwrap();
        assert!(lsp_comp.apply_session_reply(&cg1, &cr1).unwrap().applied);
        assert!(lsp_comp.visible["main.at"].is_empty());

        let cg2 = ProjectSnapshot::new(
            "v02-sd-2",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 1, COMP_SELECTDAY_BAD)],
        );
        let cr2 = comp_srv.check(ctok, IMPL_AACE, &cg2).unwrap();
        assert!(lsp_comp.apply_session_reply(&cg2, &cr2).unwrap().applied);
        assert_eq!(lsp_comp.visible["main.at"].len(), 2);
        assert_eq!(lsp_comp.visible["main.at"][0].utf16_range, (3, 42, 3, 44));
        assert_eq!(lsp_comp.visible["main.at"][1].utf16_range, (3, 46, 3, 48));

        let cg3 = ProjectSnapshot::new(
            "v02-sd-3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 1, COMP_SELECTDAY_GOOD)],
        );
        let cr3 = comp_srv.check(ctok, IMPL_AACE, &cg3).unwrap();
        assert!(lsp_comp.apply_session_reply(&cg3, &cr3).unwrap().applied);
        assert!(lsp_comp.visible["main.at"].is_empty());
        assert_eq!(comp_srv.shutdown(), 0);

        // 3) CRLF, emoji surrogate pairs, empty doc, EOF, and mid-codepoint rejection.
        let crlf_emoji = "a\r\n中😀z";
        let z_off = crlf_emoji.rfind('z').unwrap() as u64;
        let rz = byte_span_to_utf16_range(
            crlf_emoji,
            ByteSpan {
                start: z_off,
                end: z_off + 1,
            },
        )
        .unwrap();
        assert_eq!(rz.start, Utf16Position { line: 1, col: 3 }); // 中=1 + 😀=2
        assert_eq!(rz.end, Utf16Position { line: 1, col: 4 });
        assert_eq!(
            byte_span_to_utf16_range("", ByteSpan { start: 0, end: 0 })
                .unwrap()
                .end,
            Utf16Position { line: 0, col: 0 }
        );
        let eof = crlf_emoji.len() as u64;
        assert_eq!(
            byte_span_to_utf16_range(
                crlf_emoji,
                ByteSpan {
                    start: eof,
                    end: eof
                }
            )
            .unwrap()
            .start,
            Utf16Position { line: 1, col: 4 }
        );
        let emoji_off = crlf_emoji.find('😀').unwrap() as u64;
        assert_eq!(
            byte_span_to_utf16_range(
                crlf_emoji,
                ByteSpan {
                    start: emoji_off + 1,
                    end: emoji_off + 4,
                }
            )
            .unwrap_err()
            .code,
            "diag.span-mid-codepoint"
        );

        record_timing(
            "p1470_v02_selectday_utf16_clear_and_historical_hold_read",
            started,
        );
    }

    #[test]
    fn p1470_v03_resigned_mutated_inner_request_and_correlation_refusals() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1470-v03");
        let ord_snaps = scratch.path().join("ord");
        let comp_snaps = scratch.path().join("comp");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&ord_snaps).unwrap();
        std::fs::create_dir_all(&comp_snaps).unwrap();

        let mut ord_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_ordinary, &ord_snaps).unwrap();
        let opened = ord_srv.open("p1470-v03-ord", IMPL_AACE).unwrap();
        // Control-only frame (`open`) passes without check body.
        let open_env =
            project_m5ps_reply_envelope(&opened, &ExpectedCorrelation::default()).unwrap();
        assert_eq!(open_env.publish_intent, PublishIntent::ControlOnly);
        let tok = opened.token;
        let mut lsp = LspHostAdapter::new(tok);

        // Step 1: Establish non-empty published diagnostics on util.at (`nosuch`).
        let s1_bad = ProjectSnapshot::new(
            "v03-req-bad",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            1,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let r1_bad = ord_srv.check(tok, IMPL_AACE, &s1_bad).unwrap();
        assert!(lsp.apply_session_reply(&s1_bad, &r1_bad).unwrap().applied);
        assert_eq!(lsp.visible["util.at"].len(), 1);
        let baseline_visible = lsp.visible.clone();

        // Step 2: Obtain a REAL clean M5PS/1 wire frame, mutate ONLY the inner
        // `request\t...` field, re-compute outer length + BLAKE3 + trailer,
        // verify it PASSES transport decoding, and verify correlation REJECTS it
        // without clearing `lsp.visible`!
        let s2_clean = ProjectSnapshot::new(
            "v03-req-clean",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            2,
            vec![
                SourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let raw_clean = ord_srv.check_raw(tok, IMPL_AACE, &s2_clean).unwrap();
        // Verify untouched real wire frame decodes cleanly first.
        let untouched = decode_m5_wire_frame(&raw_clean).unwrap();
        assert_eq!(untouched.check.as_ref().unwrap().request, "v03-req-clean");
        // Extract body from wire frame and tamper ONLY inner `request\tv03-req-clean`.
        let first_nl = raw_clean.iter().position(|&b| b == b'\n').unwrap();
        let last_nl = raw_clean[..raw_clean.len() - 1]
            .iter()
            .rposition(|&b| b == b'\n')
            .unwrap();
        let body_str = std::str::from_utf8(&raw_clean[first_nl + 1..=last_nl]).unwrap();
        assert!(body_str.contains("request\tv03-req-clean\n"));
        let tampered_body =
            body_str.replace("request\tv03-req-clean\n", "request\tv03-req-FORGED\n");
        let resigned_frame = encode_m5_wire_frame("ok", "ok", &tampered_body);
        // Transport layer MUST accept the properly re-signed frame!
        let decoded_tampered = decode_m5_wire_frame(&resigned_frame)
            .expect("re-signed frame must pass transport framing/BLAKE3 check");
        assert_eq!(
            decoded_tampered.check.as_ref().unwrap().request,
            "v03-req-FORGED"
        );
        // Correlation gate MUST intercept BEFORE any state change or clear!
        let corr_err = lsp
            .apply_session_reply(&s2_clean, &decoded_tampered)
            .unwrap_err();
        assert!(
            corr_err.contains("diag.correlation-request-mismatch"),
            "unexpected err: {corr_err}"
        );
        assert_eq!(
            lsp.visible, baseline_visible,
            "last_good must not be cleared"
        );

        // Duplicate conflicting `request` inside a re-signed frame MUST be refused!
        let dup_body = body_str.replace(
            "request\tv03-req-clean\n",
            "request\tv03-req-clean\nrequest\tv03-req-CONFLICT\n",
        );
        let dup_frame = encode_m5_wire_frame("ok", "ok", &dup_body);
        assert!(decode_m5_wire_frame(&dup_frame)
            .unwrap_err()
            .contains("duplicate-conflicting-request"));

        // Bad wire frame / tampered digest / oversized envelope refused!
        let mut bad_digest = resigned_frame.clone();
        bad_digest[first_nl + 2] ^= 0x01;
        assert!(decode_m5_wire_frame(&bad_digest).is_err());
        let oversize =
            vec![b' '; auto_host_runtime::service_diagnostic::MAX_ENVELOPE_JSON_BYTES + 1];
        assert_eq!(
            decode_service_diagnostic(&oversize).unwrap_err().code,
            "diag.oversize-envelope"
        );

        // Cancel (rc=5) + late arrival (rc=13): RetainLastGood, visible untouched!
        let sub_a = ord_srv.submit(tok, IMPL_AACE, &s2_clean).unwrap();
        let canc = ord_srv
            .complete(tok, IMPL_AACE, sub_a.seq, &s2_clean, &s2_clean, true)
            .unwrap();
        assert_eq!(canc.rc, 5);
        assert!(!lsp.apply_session_reply(&s2_clean, &canc).unwrap().applied);
        assert_eq!(lsp.visible, baseline_visible);

        // Legal control ops (`hold`, `stats`, `close`, `release`) never falsely rejected.
        let h = ord_srv.hold(tok, IMPL_AACE).unwrap();
        assert_eq!(
            project_m5ps_reply_envelope(&h, &ExpectedCorrelation::default())
                .unwrap()
                .publish_intent,
            PublishIntent::ControlOnly
        );
        let st = ord_srv.stats().unwrap();
        assert_eq!(
            project_m5ps_reply_envelope(&st, &ExpectedCorrelation::default())
                .unwrap()
                .publish_intent,
            PublishIntent::ControlOnly
        );
        let cl = ord_srv.close(tok, IMPL_AACE).unwrap();
        assert_eq!(
            project_m5ps_reply_envelope(&cl, &ExpectedCorrelation::default())
                .unwrap()
                .publish_intent,
            PublishIntent::ControlOnly
        );
        let rel = ord_srv.release(tok, IMPL_AACE, h.hold).unwrap();
        assert_eq!(
            project_m5ps_reply_envelope(&rel, &ExpectedCorrelation::default())
                .unwrap()
                .publish_intent,
            PublishIntent::ControlOnly
        );
        assert_eq!(ord_srv.shutdown(), 0);

        // Step 3: Swapped M4CE/1 instance / generation / snapshot refused by AGE & Component.
        let mut comp_srv = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &comp_snaps).unwrap();
        let ctok = comp_srv.open("p1470-v03-comp", IMPL_AACE).unwrap().token;
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let g1 = ProjectSnapshot::new(
            "v03-panel-1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let rg1 = comp_srv.check(ctok, IMPL_AACE, &g1).unwrap();
        let cg1 = m4ce.check(&g1, "Panel", "inst-real", None, &[]).unwrap();
        let mut age = AgeHostAdapter::new();
        let exp_m5 = ExpectedCorrelation {
            request_id: Some("v03-panel-1".into()),
            ..Default::default()
        };
        // Swapped instance -> rejected!
        let wrong_inst = ExpectedCorrelation {
            request_id: Some("v03-panel-1".into()),
            snapshot: Some(g1.m4ce_snapshot_digest()),
            generation: Some(1),
            component_or_instance: Some("Panel/inst-WRONG".into()),
            ..Default::default()
        };
        assert!(age
            .adopt_checked_generation_correlated(&exp_m5, &wrong_inst, &rg1, &cg1, &["inst-real"])
            .unwrap_err()
            .contains("diag.correlation-component-mismatch"));
        // Swapped generation -> rejected!
        let wrong_gen = ExpectedCorrelation {
            generation: Some(99),
            ..wrong_inst.clone()
        };
        assert!(age
            .adopt_checked_generation_correlated(&exp_m5, &wrong_gen, &rg1, &cg1, &["inst-real"])
            .unwrap_err()
            .contains("diag.correlation-generation-mismatch"));
        // Swapped snapshot -> rejected!
        let wrong_snap = ExpectedCorrelation {
            request_id: Some("v03-panel-1".into()),
            snapshot: Some("0".repeat(64)),
            generation: Some(1),
            component_or_instance: Some("Panel/inst-real".into()),
            ..Default::default()
        };
        assert!(age
            .adopt_checked_generation_correlated(&exp_m5, &wrong_snap, &rg1, &cg1, &["inst-real"])
            .unwrap_err()
            .contains("diag.correlation-snapshot-mismatch"));
        assert_eq!(age.active_generation(), 0);
        assert_eq!(comp_srv.shutdown(), 0);

        record_timing(
            "p1470_v03_resigned_mutated_inner_request_and_correlation_refusals",
            started,
        );
    }

    #[test]
    fn p1470_v04_age_permit_revocation_recovery_and_zero_leak() {
        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1470-v04");
        let snaps1 = scratch.path().join("snaps-1");
        let snaps2 = scratch.path().join("snaps-2");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps1).unwrap();
        std::fs::create_dir_all(&snaps2).unwrap();

        let mut srv1 = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps1).unwrap();
        let tok1 = srv1.open("p1470-v04-age", IMPL_AACE).unwrap().token;
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );
        let mut age = AgeHostAdapter::new();

        // 1) Legal AGE adoption + dispatch with valid permit -> state transitions.
        let s1 = ProjectSnapshot::new(
            "v04-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let r1 = srv1.check(tok1, IMPL_AACE, &s1).unwrap();
        let h1 = srv1.hold(tok1, IMPL_AACE).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "inst-a", None, &[]).unwrap();
        let t1 = age
            .adopt_checked_generation_correlated(
                &ExpectedCorrelation {
                    request_id: Some("v04-g1".into()),
                    ..Default::default()
                },
                &ExpectedCorrelation {
                    request_id: Some("v04-g1".into()),
                    snapshot: Some(s1.m4ce_snapshot_digest()),
                    generation: Some(1),
                    component_or_instance: Some("Panel/inst-a".into()),
                    ..Default::default()
                },
                &r1,
                &c1,
                &["inst-a"],
            )
            .unwrap();
        let permit_ok = HostExecPermit::granted(1, "age-host");
        assert_eq!(
            age.dispatch("inst-a", "Add", &[AgeArg::Int(7)], &t1, &permit_ok)
                .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(age.dispatch_count("inst-a"), 1);

        // 2) Same checked generation: revoke permit & swap generation -> 0 extra dispatches!
        let permit_revoked = HostExecPermit::denied("age-host");
        let permit_wrong_gen = HostExecPermit::granted(2, "age-host");
        assert!(age
            .dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t1, &permit_revoked)
            .unwrap_err()
            .contains("exec-unauthorized"));
        assert!(age
            .dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t1, &permit_wrong_gen)
            .unwrap_err()
            .contains("exec-permit-generation-mismatch"));
        assert_eq!(age.dispatch_count("inst-a"), 1);
        assert_eq!(age.observe("inst-a").unwrap(), vec![7, 0, 7]);
        assert_eq!(age.rejected_dispatches(), 2);

        // 3) Producer failure (invalid UTF-8 -> rc=15 -> TransportFailure/RetainLastGood)
        //    then close/release -> zero residual balance, then reopen fresh session & recover!
        let s_fail = ProjectSnapshot::new(
            "v04-fail",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::from_bytes("main.at", 2, 2, vec![0xff, 0xfe])],
        );
        let r_fail = srv1.check(tok1, IMPL_AACE, &s_fail).unwrap();
        let env_fail =
            project_m5ps_reply_envelope(&r_fail, &ExpectedCorrelation::default()).unwrap();
        assert_eq!(env_fail.terminal, ServiceTerminalKind::TransportFailure);
        assert_eq!(env_fail.publish_intent, PublishIntent::RetainLastGood);

        assert_eq!(srv1.close(tok1, IMPL_AACE).unwrap().rc, 0);
        assert_eq!(srv1.release(tok1, IMPL_AACE, h1.hold).unwrap().rc, 0);
        let st1 = srv1.stats().unwrap();
        assert!(
            st1.stats
                .contains("sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0"),
            "leak after close+release: {}",
            st1.stats
        );
        assert_eq!(srv1.shutdown(), 0);

        // Reopen fresh session after producer failure -> processes good gen 3 cleanly & closes to 0!
        let mut srv2 = M5psClient::spawn(&t.m5ps_tool, &t.m5ps_component, &snaps2).unwrap();
        let tok2 = srv2.open("p1470-v04-recover", IMPL_AACE).unwrap().token;
        let s3 = ProjectSnapshot::new(
            "v04-g3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let r3 = srv2.check(tok2, IMPL_AACE, &s3).unwrap();
        let c3 = m4ce.check(&s3, "Panel", "inst-a", None, &[]).unwrap();
        let t3 = age
            .adopt_checked_generation_correlated(
                &ExpectedCorrelation {
                    request_id: Some("v04-g3".into()),
                    ..Default::default()
                },
                &ExpectedCorrelation {
                    request_id: Some("v04-g3".into()),
                    snapshot: Some(s3.m4ce_snapshot_digest()),
                    generation: Some(3),
                    component_or_instance: Some("Panel/inst-a".into()),
                    ..Default::default()
                },
                &r3,
                &c3,
                &["inst-a"],
            )
            .unwrap();
        let p3 = HostExecPermit::granted(3, "age-host");
        assert_eq!(
            age.dispatch("inst-a", "Add", &[AgeArg::Int(5)], &t3, &p3)
                .unwrap(),
            vec![6, 0, 5]
        );
        assert_eq!(srv2.close(tok2, IMPL_AACE).unwrap().rc, 0);
        let st2 = srv2.stats().unwrap();
        assert!(
            st2.stats
                .contains("sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0"),
            "leak after recovery close: {}",
            st2.stats
        );
        assert_eq!(srv2.shutdown(), 0);

        record_timing(
            "p1470_v04_age_permit_revocation_recovery_and_zero_leak",
            started,
        );
    }
}
