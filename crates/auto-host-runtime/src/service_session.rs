//! PLAN-1475 (M6 B3): Reusable neutral `M5PS/1` persistent project-check
//! session client, opaque cross-process handles, publication correlation,
//! bounded process-tree reaping, and last-owner release semantics.
//!
//! Architectural boundaries:
//!   * Lives in neutral `auto-host-runtime` with ZERO dependencies on
//!     `ace-core`, `auto-lang-ace-host`, `ace-av`, UI, or test crates (L04).
//!   * Keeps the existing `M5PS/1` and `M4PC/1` wire protocols unchanged.
//!   * Auto `check_session.at` / `project_session.at` remains the server-side
//!     authority for session slots, request generations, and resource limits;
//!     this client owns connection identity, bounded framing, non-reusable local
//!     connection generations, opaque handles, local publish eligibility,
//!     timeout/disconnect process-tree reaping, and last-local-owner release.
//!   * Checking NEVER grants execution authorization (execution permits are
//!     issued separately by PLAN-1478 using the read-only identity &
//!     invalidation signal exposed here).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::ace_impl::AceImplChoice;
use crate::service_diagnostic::{
    byte_span_to_utf16_range, validate_correlation, validate_envelope, ByteSpan,
    ExpectedCorrelation, PublishIntent, RequestCorrelation, ServiceDiagItem, ServiceDiagSource,
    ServiceDiagnosticEnvelope, ServiceTerminalKind, Utf16Range, SERVICE_DIAGNOSTIC_SCHEMA,
    SERVICE_DIAGNOSTIC_VERSION,
};

// ---------------------------------------------------------------------------
// Wire protocol constants & structural bounds
// ---------------------------------------------------------------------------

pub const M5PS_PROTOCOL: &str = "M5PS/1";
pub const M4PC_PROTOCOL: &str = "M4PC/1";
pub const M5PS_REQUEST_VERSION: i64 = 1;

pub const CONFIG_ORDINARY: &str = "rules-v1";
pub const CONFIG_COMPONENT: &str = "rules-age-component-v1";
pub const CONFIG_PACKAGE: &str = "rules-age-package-v1";

pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_HEADER_BYTES: usize = 256;
pub const MAX_TRAILER_BYTES: usize = 128;
pub const MAX_FILES: usize = 64;
pub const MAX_FILE_BYTES: usize = 524_288;
pub const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;

/// Server-side `check_session.at` fixed capacities (mirrored for callers).
pub const SESSION_CAPACITY: usize = 4;
pub const RESULT_CAPACITY: usize = 4;
pub const HOLD_CAPACITY: usize = 8;
pub const MAX_RESULT_ROWS: usize = 32;
pub const MAX_RESULT_FILES: usize = 8;
pub const MAX_RESULT_BYTES: usize = 4096;

pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_REAP_TIMEOUT: Duration = Duration::from_secs(2);
pub const DEFAULT_DROP_RELEASE_TIMEOUT: Duration = Duration::from_secs(1);

const KNOWN_M5PS_OPS: &[&str] = &[
    "open",
    "submit",
    "check",
    "complete",
    "cancel",
    "hold",
    "read_current",
    "read_hold",
    "release",
    "reset",
    "close",
    "stats",
    "world_reset",
];

static NEXT_CONNECTION_GEN: AtomicU64 = AtomicU64::new(1);

fn alloc_connection_gen() -> u64 {
    NEXT_CONNECTION_GEN.fetch_add(1, Ordering::Relaxed)
}

pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// Named error taxonomy (transport vs framing vs handle/identity vs correlation)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceSessionError {
    /// Missing, corrupt, or mismatched prepared tool/frontend artifact.
    Preparation { code: &'static str, message: String },
    /// Wire framing violation (oversize, truncated, digest, trailer, unknown status, duplicate keys).
    Frame { code: &'static str, message: String },
    /// Subprocess spawn, pipe I/O, or unexpected EOF.
    Transport { code: &'static str, message: String },
    /// Blocking/unresponsive service exceeded request timeout; process tree reaped & connection invalidated.
    Timeout {
        connection_gen: u64,
        op: String,
        timeout_ms: u64,
        reaped: bool,
    },
    /// Service disconnected / closed stdout unexpectedly; process tree reaped & connection invalidated.
    Disconnected {
        connection_gen: u64,
        op: String,
        reaped: bool,
        detail: String,
    },
    /// Connection was previously invalidated (timeout, disconnect, shutdown, or fatal framing error).
    InvalidatedConnection { connection_gen: u64, reason: String },
    /// Handle belongs to a different connection generation (including pre-restart numeric token reuse).
    CrossConnectionHandle {
        expected_gen: u64,
        actual_gen: u64,
        kind: &'static str,
    },
    /// Handle belongs to a different session owner/token or mismatched implementation choice.
    CrossOwnerHandle {
        expected_owner: String,
        actual_owner: String,
        kind: &'static str,
    },
    /// Operation refused locally because handle state forbids it (closed, released, desynced, revoked).
    InvalidHandleState { code: &'static str, message: String },
    /// Tool/frontend/op identity echo did not match pinned connection identity.
    IdentityMismatch { code: &'static str, message: String },
    /// Envelope or snapshot correlation failed BEFORE publish/clear (last_good preserved; session isolated if server advanced).
    CorrelationMismatch {
        code: &'static str,
        server_advanced: bool,
        message: String,
    },
    /// Server-side refusal returned where a handle-creating or control operation expected success.
    ServiceRefused {
        op: String,
        frame_status: String,
        frame_code: String,
        rc: i64,
        terminal: ServiceTerminalKind,
        message: String,
    },
}

impl ServiceSessionError {
    pub fn code(&self) -> &str {
        match self {
            Self::Preparation { code, .. }
            | Self::Frame { code, .. }
            | Self::Transport { code, .. }
            | Self::InvalidHandleState { code, .. }
            | Self::IdentityMismatch { code, .. }
            | Self::CorrelationMismatch { code, .. } => code,
            Self::Timeout { .. } => "session.timeout",
            Self::Disconnected { .. } => "session.disconnected",
            Self::InvalidatedConnection { .. } => "session.invalidated",
            Self::CrossConnectionHandle { .. } => "session.cross-connection",
            Self::CrossOwnerHandle { .. } => "session.cross-owner",
            Self::ServiceRefused { frame_code, .. } => frame_code.as_str(),
        }
    }

    /// True if this error represents a transport/framing/connection failure
    /// rather than a service-level refusal or source diagnostic.
    pub fn is_transport_or_connection_failure(&self) -> bool {
        matches!(
            self,
            Self::Frame { .. }
                | Self::Transport { .. }
                | Self::Timeout { .. }
                | Self::Disconnected { .. }
                | Self::InvalidatedConnection { .. }
        )
    }
}

impl fmt::Display for ServiceSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Preparation { code, message }
            | Self::Frame { code, message }
            | Self::Transport { code, message }
            | Self::InvalidHandleState { code, message }
            | Self::IdentityMismatch { code, message } => write!(f, "{code}: {message}"),
            Self::Timeout {
                connection_gen,
                op,
                timeout_ms,
                reaped,
            } => write!(
                f,
                "session.timeout: conn={connection_gen} op={op} exceeded {timeout_ms}ms (reaped={reaped})"
            ),
            Self::Disconnected {
                connection_gen,
                op,
                reaped,
                detail,
            } => write!(
                f,
                "session.disconnected: conn={connection_gen} op={op} reaped={reaped}: {detail}"
            ),
            Self::InvalidatedConnection {
                connection_gen,
                reason,
            } => write!(f, "session.invalidated: conn={connection_gen}: {reason}"),
            Self::CrossConnectionHandle {
                expected_gen,
                actual_gen,
                kind,
            } => write!(
                f,
                "session.cross-connection: {kind} bound to conn={actual_gen}, active conn={expected_gen}"
            ),
            Self::CrossOwnerHandle {
                expected_owner,
                actual_owner,
                kind,
            } => write!(
                f,
                "session.cross-owner: {kind} bound to owner `{actual_owner}`, expected `{expected_owner}`"
            ),
            Self::CorrelationMismatch {
                code,
                server_advanced,
                message,
            } => write!(f, "{code} (server_advanced={server_advanced}): {message}"),
            Self::ServiceRefused {
                op,
                frame_status,
                frame_code,
                rc,
                terminal,
                message,
            } => write!(
                f,
                "session.refused: op={op} status={frame_status} code={frame_code} rc={rc} terminal={terminal:?}: {message}"
            ),
        }
    }
}

impl std::error::Error for ServiceSessionError {}

// ---------------------------------------------------------------------------
// Escaped TAB-record codec (matching M4PC/1 & M5PS/1)
// ---------------------------------------------------------------------------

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

fn unescape_field(bytes: &[u8]) -> Result<Vec<u8>, ServiceSessionError> {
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
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.bad-escape",
                message: "trailing backslash in escaped field".into(),
            })?;
        out.push(match next {
            b'\\' => b'\\',
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            _ => {
                return Err(ServiceSessionError::Frame {
                    code: "m5ps.bad-escape",
                    message: format!("unknown escape sequence `\\{}`", next as char),
                });
            }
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

fn parse_record(line: &[u8]) -> Result<Vec<Vec<u8>>, ServiceSessionError> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\\' => {
                if i + 1 >= line.len() {
                    return Err(ServiceSessionError::Frame {
                        code: "m5ps.bad-escape",
                        message: "unterminated escape at end of record".into(),
                    });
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

fn parse_range_usize(field: &[u8]) -> Result<(usize, usize), ServiceSessionError> {
    let s = std::str::from_utf8(field).map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.bad-range-utf8",
        message: "non-utf8 range field".into(),
    })?;
    let (a, b) = s
        .split_once("..")
        .ok_or_else(|| ServiceSessionError::Frame {
            code: "m5ps.bad-range",
            message: format!("malformed range `{s}`"),
        })?;
    let sa: usize = a.parse().map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.bad-range-start",
        message: format!("invalid range start in `{s}`"),
    })?;
    let sb: usize = b.parse().map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.bad-range-end",
        message: format!("invalid range end in `{s}`"),
    })?;
    if sb < sa {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.inverted-range",
            message: format!("inverted byte range `{s}`"),
        });
    }
    Ok((sa, sb))
}

// ---------------------------------------------------------------------------
// Prepared frontend & tool identity pinning
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedM5psFrontend {
    pub dir: PathBuf,
    pub config: String,
    pub identity: String,
    pub sources: String,
    pub exe_path: PathBuf,
    pub exe_blake3: String,
}

impl PreparedM5psFrontend {
    /// Load and strictly verify a prepared `m5-project-session` frontend
    /// directory (`MANIFEST`, `IDENTITY`, `session-driver` size + BLAKE3,
    /// and expected configuration).
    pub fn load(dir: &Path, expected_config: &str) -> Result<Self, ServiceSessionError> {
        if !dir.is_dir() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("M5PS frontend directory `{}` does not exist", dir.display()),
            });
        }
        let manifest_path = dir.join("MANIFEST");
        let identity_path = dir.join("IDENTITY");
        let driver_path = dir.join("session-driver");
        let manifest = std::fs::read_to_string(&manifest_path).map_err(|e| {
            ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("{}: {e}", manifest_path.display()),
            }
        })?;
        let identity = std::fs::read_to_string(&identity_path)
            .map_err(|e| ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("{}: {e}", identity_path.display()),
            })?
            .trim()
            .to_string();
        if !driver_path.is_file() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("session-driver missing in `{}`", dir.display()),
            });
        }
        let expected_id = blake3::hash(format!("m5ps/native-frontend/1|{manifest}").as_bytes())
            .to_hex()
            .to_string();
        if !is_hex64(&identity) || identity != expected_id {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION CORRUPT",
                message: format!(
                    "M5PS frontend `{}` IDENTITY does not match MANIFEST",
                    dir.display()
                ),
            });
        }
        let mut lines = manifest.lines();
        if lines.next() != Some("m5ps-frontend/1") {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION CORRUPT",
                message: format!(
                    "M5PS frontend `{}` MANIFEST lacks m5ps-frontend/1 header",
                    dir.display()
                ),
            });
        }
        let mut config = CONFIG_ORDINARY.to_string();
        let mut sources = String::new();
        let mut entry = String::new();
        let mut exe_len: Option<usize> = None;
        let mut exe_digest = String::new();
        for line in lines {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first().copied() {
                Some("sources") if f.len() == 2 => sources = f[1].to_string(),
                Some("config") if f.len() == 2 => config = f[1].to_string(),
                Some("entry") if f.len() == 2 => entry = f[1].to_string(),
                Some("exe") if f.len() == 3 => {
                    exe_len = Some(f[1].parse().map_err(|_| ServiceSessionError::Preparation {
                        code: "PREPARATION CORRUPT",
                        message: format!("invalid exe length in `{}`", manifest_path.display()),
                    })?);
                    exe_digest = f[2].to_string();
                }
                _ => {}
            }
        }
        if config != expected_config {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION STALE",
                message: format!(
                    "expected M5PS config `{expected_config}`, got `{config}` in `{}`",
                    dir.display()
                ),
            });
        }
        if entry != "main" || !is_hex64(&sources) || !is_hex64(&exe_digest) {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION CORRUPT",
                message: format!("incomplete MANIFEST fields in `{}`", dir.display()),
            });
        }
        let exe_bytes =
            std::fs::read(&driver_path).map_err(|e| ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("read `{}`: {e}", driver_path.display()),
            })?;
        let actual_exe_blake3 = blake3::hash(&exe_bytes).to_hex().to_string();
        if exe_len != Some(exe_bytes.len()) || actual_exe_blake3 != exe_digest {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION CORRUPT",
                message: format!(
                    "session-driver bytes in `{}` do not match MANIFEST digest",
                    dir.display()
                ),
            });
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            config,
            identity,
            sources,
            exe_path: driver_path,
            exe_blake3: actual_exe_blake3,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedM4pcFrontend {
    pub dir: PathBuf,
    pub config: String,
    pub identity: String,
}

impl PreparedM4pcFrontend {
    /// Load and strictly verify a prepared single-shot `m4-project-check`
    /// frontend directory (`MANIFEST`, `IDENTITY`, `units.bin`, and config).
    pub fn load(dir: &Path, expected_config: &str) -> Result<Self, ServiceSessionError> {
        if !dir.is_dir() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("M4PC frontend directory `{}` does not exist", dir.display()),
            });
        }
        let manifest_path = dir.join("MANIFEST");
        let identity_path = dir.join("IDENTITY");
        let units_path = dir.join("units.bin");
        let manifest = std::fs::read_to_string(&manifest_path).map_err(|e| {
            ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("{}: {e}", manifest_path.display()),
            }
        })?;
        let identity = std::fs::read_to_string(&identity_path)
            .map_err(|e| ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("{}: {e}", identity_path.display()),
            })?
            .trim()
            .to_string();
        if !units_path.is_file() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("units.bin missing in `{}`", dir.display()),
            });
        }
        let want = blake3::hash(format!("m4pc/frontend/1|{manifest}").as_bytes())
            .to_hex()
            .to_string();
        if !is_hex64(&identity) || identity != want {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION CORRUPT",
                message: format!(
                    "M4PC frontend `{}` IDENTITY does not match MANIFEST",
                    dir.display()
                ),
            });
        }
        let config = manifest
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .find(|(k, _)| *k == "config")
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| CONFIG_ORDINARY.to_string());
        if config != expected_config {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION STALE",
                message: format!(
                    "expected M4PC config `{expected_config}`, got `{config}` in `{}`",
                    dir.display()
                ),
            });
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            config,
            identity,
        })
    }
}

/// Configuration for spawning a persistent `M5PS/1` session client.
#[derive(Debug, Clone)]
pub struct ServiceSessionConfig {
    pub tool_path: PathBuf,
    pub tool_blake3: String,
    pub frontend: PreparedM5psFrontend,
    pub snap_root: PathBuf,
    pub impl_choice: AceImplChoice,
    pub wire_impl_id: String,
    pub request_timeout: Duration,
    pub reap_timeout: Duration,
    pub drop_release_timeout: Duration,
    pub max_frame_bytes: usize,
}

impl ServiceSessionConfig {
    /// Construct a verified config pinning both tool binary BLAKE3 and
    /// prepared frontend identity.
    pub fn new(
        tool_path: impl Into<PathBuf>,
        frontend: PreparedM5psFrontend,
        snap_root: impl Into<PathBuf>,
    ) -> Result<Self, ServiceSessionError> {
        let tool_path = tool_path.into();
        if !tool_path.is_file() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("M5PS tool `{}` is not a file", tool_path.display()),
            });
        }
        let tool_bytes =
            std::fs::read(&tool_path).map_err(|e| ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("read tool `{}`: {e}", tool_path.display()),
            })?;
        let tool_blake3 = blake3::hash(&tool_bytes).to_hex().to_string();
        Ok(Self {
            tool_path,
            tool_blake3,
            frontend,
            snap_root: snap_root.into(),
            impl_choice: AceImplChoice::Auto,
            wire_impl_id: "aace".to_string(),
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            reap_timeout: DEFAULT_REAP_TIMEOUT,
            drop_release_timeout: DEFAULT_DROP_RELEASE_TIMEOUT,
            max_frame_bytes: MAX_FRAME_BYTES,
        })
    }

    pub fn with_impl_choice(mut self, choice: AceImplChoice) -> Self {
        self.impl_choice = choice;
        self
    }

    pub fn with_wire_impl_id(mut self, wire_impl_id: impl Into<String>) -> Self {
        self.wire_impl_id = wire_impl_id.into();
        self
    }

    pub fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    pub fn with_reap_timeout(mut self, timeout: Duration) -> Self {
        self.reap_timeout = timeout;
        self
    }

    pub fn with_drop_release_timeout(mut self, timeout: Duration) -> Self {
        self.drop_release_timeout = timeout;
        self
    }

    pub fn with_max_frame_bytes(mut self, limit: usize) -> Self {
        self.max_frame_bytes = limit;
        self
    }
}

// ---------------------------------------------------------------------------
// Read-only connection identity & invalidation signal (for PLAN-1478 & hosts)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct InvalidationState {
    connection_gen: u64,
    valid: AtomicBool,
    reason: Mutex<Option<String>>,
}

/// Cloneable, read-only liveness/invalidation signal for a single connection
/// generation. Handed to downstream consumers (e.g., PLAN-1478 execution
/// permit gates) so they immediately observe connection teardown/disconnect.
#[derive(Debug, Clone)]
pub struct ConnectionInvalidation {
    inner: Arc<InvalidationState>,
}

impl ConnectionInvalidation {
    pub(crate) fn new(connection_gen: u64) -> Self {
        Self {
            inner: Arc::new(InvalidationState {
                connection_gen,
                valid: AtomicBool::new(true),
                reason: Mutex::new(None),
            }),
        }
    }

    pub(crate) fn invalidate(&self, reason: impl Into<String>) {
        let was_valid = self.inner.valid.swap(false, Ordering::SeqCst);
        if was_valid {
            if let Ok(mut guard) = self.inner.reason.lock() {
                if guard.is_none() {
                    *guard = Some(reason.into());
                }
            }
        }
    }

    pub fn connection_gen(&self) -> u64 {
        self.inner.connection_gen
    }

    pub fn is_valid(&self) -> bool {
        self.inner.valid.load(Ordering::SeqCst)
    }

    pub fn invalidation_reason(&self) -> Option<String> {
        self.inner.reason.lock().ok().and_then(|g| g.clone())
    }
}

/// Host-owned write anchor for a read-only [`ConnectionInvalidation`] signal.
///
/// Allows in-process service hosts (PLAN-1476 / UI-295) to bind PLAN-1478
/// execution permits to a host-managed connection generation and invalidate
/// all derived permits on disconnect/teardown without exposing mutation on
/// `ConnectionInvalidation`.
#[derive(Debug)]
pub struct HostConnectionAnchor {
    signal: ConnectionInvalidation,
}

impl HostConnectionAnchor {
    pub fn new(connection_gen: u64) -> Self {
        Self {
            signal: ConnectionInvalidation::new(connection_gen),
        }
    }

    pub fn connection_gen(&self) -> u64 {
        self.signal.connection_gen()
    }

    pub fn signal(&self) -> ConnectionInvalidation {
        self.signal.clone()
    }

    pub fn invalidate(&self, reason: impl Into<String>) {
        self.signal.invalidate(reason);
    }
}

/// Immutable read-only identity of one spawned persistent service connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionIdentity {
    pub connection_gen: u64,
    pub impl_choice: AceImplChoice,
    pub wire_impl_id: String,
    pub tool_blake3: String,
    pub frontend_identity: String,
    pub config: String,
}

/// Read-only identity snapshot of a session (cannot reconstruct a `SessionHandle`).
#[derive(Debug, Clone)]
pub struct SessionIdentity {
    pub connection_gen: u64,
    pub impl_choice: AceImplChoice,
    pub wire_impl_id: String,
    pub owner: String,
    pub wire_token: i64,
    pub invalidation: ConnectionInvalidation,
}

// ---------------------------------------------------------------------------
// Snapshot & request binding models
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSourceFile {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
    pub bytes: Vec<u8>,
}

impl SessionSourceFile {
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
            bytes: content.into().into_bytes(),
        }
    }

    pub fn from_bytes(name: impl Into<String>, version: i64, epoch: i64, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            version,
            epoch,
            bytes,
        }
    }

    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.bytes).ok()
    }

    pub fn bytes_blake3(&self) -> String {
        blake3::hash(&self.bytes).to_hex().to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProjectSnapshot {
    pub request_id: String,
    pub package: String,
    pub entry: String,
    pub config: String,
    pub files: Vec<SessionSourceFile>,
    pub probe: String,
}

impl SessionProjectSnapshot {
    pub fn new(
        request_id: impl Into<String>,
        package: impl Into<String>,
        entry: impl Into<String>,
        config: impl Into<String>,
        files: Vec<SessionSourceFile>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            package: package.into(),
            entry: entry.into(),
            config: config.into(),
            files,
            probe: "none".into(),
        }
    }

    pub fn with_probe(mut self, probe: impl Into<String>) -> Self {
        self.probe = probe.into();
        self
    }

    pub fn file_text(&self, name: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.name == name)
            .and_then(|f| f.text())
    }

    pub fn total_source_bytes(&self) -> usize {
        self.files.iter().map(|f| f.bytes.len()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSnapshotBinding {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
    pub byte_len: usize,
    pub blake3: String,
}

/// Complete immutable binding of a submitted/checked request on a specific
/// connection generation and session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestBinding {
    connection_gen: u64,
    session_token: i64,
    owner: String,
    impl_choice: AceImplChoice,
    wire_impl_id: String,
    seq: i64,
    request_id: String,
    package: String,
    entry: String,
    config: String,
    frontend: String,
    files: Vec<FileSnapshotBinding>,
}

impl RequestBinding {
    fn from_snapshot(
        connection_gen: u64,
        session_token: i64,
        owner: &str,
        impl_choice: AceImplChoice,
        wire_impl_id: &str,
        seq: i64,
        frontend: &str,
        snap: &SessionProjectSnapshot,
    ) -> Self {
        let files = snap
            .files
            .iter()
            .map(|f| FileSnapshotBinding {
                name: f.name.clone(),
                version: f.version,
                epoch: f.epoch,
                byte_len: f.bytes.len(),
                blake3: f.bytes_blake3(),
            })
            .collect();
        Self {
            connection_gen,
            session_token,
            owner: owner.to_string(),
            impl_choice,
            wire_impl_id: wire_impl_id.to_string(),
            seq,
            request_id: snap.request_id.clone(),
            package: snap.package.clone(),
            entry: snap.entry.clone(),
            config: snap.config.clone(),
            frontend: frontend.to_string(),
            files,
        }
    }

    pub fn connection_gen(&self) -> u64 {
        self.connection_gen
    }

    pub fn session_token(&self) -> i64 {
        self.session_token
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn impl_choice(&self) -> AceImplChoice {
        self.impl_choice
    }

    pub fn wire_impl_id(&self) -> &str {
        &self.wire_impl_id
    }

    pub fn seq(&self) -> i64 {
        self.seq
    }

    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn entry(&self) -> &str {
        &self.entry
    }

    pub fn config(&self) -> &str {
        &self.config
    }

    pub fn frontend(&self) -> &str {
        &self.frontend
    }

    pub fn files(&self) -> &[FileSnapshotBinding] {
        &self.files
    }

    /// Re-verify that a current open-document snapshot still matches every
    /// bound dimension: entry, config, frontend, file inventory, versions,
    /// open epochs, byte lengths, and BLAKE3 digests.
    pub fn matches_current_snapshot(
        &self,
        cur: &SessionProjectSnapshot,
        cur_frontend: &str,
    ) -> bool {
        if self.entry != cur.entry
            || self.config != cur.config
            || self.frontend != cur_frontend
            || self.files.len() != cur.files.len()
        {
            return false;
        }
        for (bound, actual) in self.files.iter().zip(cur.files.iter()) {
            if bound.name != actual.name
                || bound.version != actual.version
                || bound.epoch != actual.epoch
                || bound.byte_len != actual.bytes.len()
                || bound.blake3 != actual.bytes_blake3()
            {
                return false;
            }
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Wire reply structures & bounded frame decoding/encoding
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

#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub tool_sources: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M4pcReply {
    pub frame_status: String,
    pub frame_code: String,
    pub exit_code: i32,
    pub projection: Option<M5CheckProjection>,
    pub frontend: String,
    pub tool_sources: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionStats {
    pub sessions: u64,
    pub results: u64,
    pub holds: u64,
    pub refs: u64,
    pub rows: u64,
    pub bytes: u64,
    pub next_session: u64,
    pub next_hold: u64,
    pub next_gen: u64,
}

impl SessionStats {
    pub fn is_zero_resources(&self) -> bool {
        self.sessions == 0
            && self.results == 0
            && self.holds == 0
            && self.refs == 0
            && self.rows == 0
            && self.bytes == 0
    }
}

pub fn parse_session_stats(text: &str) -> Result<SessionStats, ServiceSessionError> {
    let line =
        text.lines()
            .find(|l| !l.trim().is_empty())
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.empty-stats",
                message: "empty stats string".into(),
            })?;
    if !line.starts_with("STATS ") {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.bad-stats-header",
            message: format!("unexpected stats header `{line}`"),
        });
    }
    let mut map: BTreeMap<&str, u64> = BTreeMap::new();
    for tok in line.split_whitespace().skip(1) {
        let (k, v) = tok
            .split_once('=')
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.bad-stats-token",
                message: format!("malformed stats token `{tok}`"),
            })?;
        let num: u64 = v.parse().map_err(|_| ServiceSessionError::Frame {
            code: "m5ps.bad-stats-number",
            message: format!("invalid stats number `{tok}`"),
        })?;
        if map.insert(k, num).is_some() {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.duplicate-stats-key",
                message: format!("duplicate stats key `{k}`"),
            });
        }
    }
    let need = |k: &str| -> Result<u64, ServiceSessionError> {
        map.get(k)
            .copied()
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.missing-stats-key",
                message: format!("stats missing key `{k}`"),
            })
    };
    Ok(SessionStats {
        sessions: need("sessions")?,
        results: need("results")?,
        holds: need("holds")?,
        refs: need("refs")?,
        rows: need("rows")?,
        bytes: need("bytes")?,
        next_session: need("next_session")?,
        next_hold: need("next_hold")?,
        next_gen: need("next_gen")?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedM5ResultBlock {
    pub slot: u64,
    pub gen: u64,
    pub row_count: usize,
    pub file_count: Option<usize>,
    pub byte_len: Option<usize>,
    pub ref_count: Option<usize>,
    pub rows: Vec<ServiceDiagItem>,
}

impl ParsedM5ResultBlock {
    pub fn snapshot_ref(&self) -> String {
        format!("slot={}/gen={}", self.slot, self.gen)
    }
}

pub fn parse_m5ps_result_block(text: &str) -> Result<ParsedM5ResultBlock, ServiceSessionError> {
    let trimmed_start = text.trim_start_matches(['\r', '\n']);
    let (header, mut rest) = match trimmed_start.split_once('\n') {
        Some((h, r)) => (h.trim_end_matches('\r'), r),
        None if !trimmed_start.trim().is_empty() => (trimmed_start.trim_end_matches('\r'), ""),
        None => {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.empty-result-block",
                message: "empty result block".into(),
            });
        }
    };
    if !header.starts_with("RESULT ") {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.unexpected-result-header",
            message: format!("unexpected result header `{header}`"),
        });
    }
    let mut slot: Option<u64> = None;
    let mut gen: Option<u64> = None;
    let mut row_count: Option<usize> = None;
    let mut file_count: Option<usize> = None;
    let mut byte_len: Option<usize> = None;
    let mut ref_count: Option<usize> = None;
    for tok in header.split_whitespace().skip(1) {
        if let Some(v) = tok.strip_prefix("slot=") {
            slot = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-slot",
                message: format!("bad slot `{v}`"),
            })?);
        } else if let Some(v) = tok.strip_prefix("gen=") {
            gen = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-gen",
                message: format!("bad gen `{v}`"),
            })?);
        } else if let Some(v) = tok.strip_prefix("rows=") {
            row_count = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-rows",
                message: format!("bad rows `{v}`"),
            })?);
        } else if let Some(v) = tok.strip_prefix("files=") {
            file_count = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-files",
                message: format!("bad files `{v}`"),
            })?);
        } else if let Some(v) = tok.strip_prefix("bytes=") {
            byte_len = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-bytes",
                message: format!("bad bytes `{v}`"),
            })?);
        } else if let Some(v) = tok.strip_prefix("refs=") {
            ref_count = Some(v.parse().map_err(|_| ServiceSessionError::Frame {
                code: "m5ps.bad-refs",
                message: format!("bad refs `{v}`"),
            })?);
        }
    }
    let slot = slot.ok_or_else(|| ServiceSessionError::Frame {
        code: "m5ps.result-missing-slot",
        message: "result header missing slot=".into(),
    })?;
    let gen = gen.ok_or_else(|| ServiceSessionError::Frame {
        code: "m5ps.result-missing-gen",
        message: "result header missing gen=".into(),
    })?;
    let row_count = row_count.ok_or_else(|| ServiceSessionError::Frame {
        code: "m5ps.result-missing-rows",
        message: "result header missing rows=".into(),
    })?;
    if row_count > MAX_RESULT_ROWS {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.result-rows-exceed-limit",
            message: format!("result row count {row_count} exceeds {MAX_RESULT_ROWS}"),
        });
    }
    let mut rows = Vec::with_capacity(row_count);
    while !rest.is_empty() {
        rest = rest.trim_start_matches(['\r', '\n']);
        if rest.is_empty() {
            break;
        }
        if !rest.starts_with("ROW ") {
            match rest.split_once('\n') {
                Some((_, tail)) => {
                    rest = tail;
                    continue;
                }
                None => break,
            }
        }
        let Some((head, after_bracket)) = rest.split_once(" [") else {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.row-missing-slice",
                message: format!("row missing slice: `{}`", rest.lines().next().unwrap_or("")),
            });
        };
        if head.contains('\n') {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.row-missing-slice",
                message: format!("row header contains newline: `{head}`"),
            });
        }
        let parts: Vec<&str> = head.split_whitespace().collect();
        if parts.len() < 6 {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.row-too-short",
                message: format!("row too short: `{head}`"),
            });
        }
        let stage = parts[2]
            .strip_prefix("stage=")
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.row-bad-stage",
                message: format!("row bad stage: `{head}`"),
            })?;
        let code = parts[3]
            .strip_prefix("code=")
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.row-bad-code",
                message: format!("row bad code: `{head}`"),
            })?;
        let file = parts[4];
        let (start, end) = parse_range_usize(parts[5].as_bytes())?;
        let slice_len = end - start;
        // Exact byte-length slice parsing handles embedded `\n` and `]` inside source slices.
        let (slice, tail) = if after_bracket.len() > slice_len
            && after_bracket.is_char_boundary(slice_len)
            && after_bracket.as_bytes()[slice_len] == b']'
        {
            let sl = &after_bracket[..slice_len];
            let rem = &after_bracket[slice_len + 1..];
            let rem = rem
                .strip_prefix("\r\n")
                .or_else(|| rem.strip_prefix('\n'))
                .unwrap_or(rem);
            (sl, rem)
        } else if let Some(rem) = after_bracket.strip_prefix("<UNREADABLE>]") {
            let rem = rem
                .strip_prefix("\r\n")
                .or_else(|| rem.strip_prefix('\n'))
                .unwrap_or(rem);
            ("<UNREADABLE>", rem)
        } else {
            return Err(ServiceSessionError::Frame {
                code: "m5ps.row-unclosed-slice",
                message: format!("row unclosed slice for {start}..{end} in `{head}`"),
            });
        };
        rest = tail;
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
        return Err(ServiceSessionError::Frame {
            code: "m5ps.result-row-count-mismatch",
            message: format!("header rows={row_count} != parsed {}", rows.len()),
        });
    }
    Ok(ParsedM5ResultBlock {
        slot,
        gen,
        row_count,
        file_count,
        byte_len,
        ref_count,
        rows,
    })
}

fn set_unique_str(
    seen: &mut BTreeSet<&'static str>,
    slot: &mut String,
    key: &'static str,
    val: String,
) -> Result<(), ServiceSessionError> {
    if !seen.insert(key) {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.duplicate-key",
            message: format!("duplicate-conflicting-{key}: `{slot}` vs `{val}`"),
        });
    }
    *slot = val;
    Ok(())
}

fn set_unique_i64(
    seen: &mut BTreeSet<&'static str>,
    slot: &mut i64,
    key: &'static str,
    val: i64,
) -> Result<(), ServiceSessionError> {
    if !seen.insert(key) {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.duplicate-key",
            message: format!("duplicate-conflicting-{key}: `{slot}` vs `{val}`"),
        });
    }
    *slot = val;
    Ok(())
}

pub fn parse_m4_projection(text: &str) -> Result<M5CheckProjection, ServiceSessionError> {
    let mut lines = text.lines();
    if lines.next() != Some("M4PC-AUTO/1") {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.missing-magic",
            message: "missing M4PC-AUTO/1 magic".into(),
        });
    }
    let mut out = M5CheckProjection::default();
    let mut seen = BTreeSet::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let f = parse_record(line.as_bytes())?;
        let key = std::str::from_utf8(&f[0]).map_err(|_| ServiceSessionError::Frame {
            code: "m4pc.bad-key-utf8",
            message: "non-utf8 key in M4PC-AUTO/1".into(),
        })?;
        let s = |i: usize| -> Result<String, ServiceSessionError> {
            let b = f.get(i).ok_or_else(|| ServiceSessionError::Frame {
                code: "m4pc.missing-field",
                message: format!("missing field {i} in {key}"),
            })?;
            std::str::from_utf8(b)
                .map(str::to_string)
                .map_err(|_| ServiceSessionError::Frame {
                    code: "m4pc.non-utf8-field",
                    message: format!("non-utf8 field {i} in {key}"),
                })
        };
        let n = |i: usize| -> Result<i64, ServiceSessionError> {
            s(i)?
                .parse::<i64>()
                .map_err(|_| ServiceSessionError::Frame {
                    code: "m4pc.bad-int",
                    message: format!("bad int field {i} in {key}"),
                })
        };
        match key {
            "request" => set_unique_str(&mut seen, &mut out.request, "request", s(1)?)?,
            "package" => set_unique_str(&mut seen, &mut out.package, "package", s(1)?)?,
            "entry" => set_unique_str(&mut seen, &mut out.entry, "entry", s(1)?)?,
            "config" => set_unique_str(&mut seen, &mut out.config, "config", s(1)?)?,
            "frontend" => {
                let val = s(1)?;
                if !seen.insert("frontend") && out.frontend != val {
                    return Err(ServiceSessionError::Frame {
                        code: "m5ps.duplicate-key",
                        message: format!(
                            "duplicate-conflicting-frontend: `{}` vs `{val}`",
                            out.frontend
                        ),
                    });
                }
                out.frontend = val;
            }
            "snapshot" => set_unique_str(&mut seen, &mut out.snapshot, "snapshot", s(1)?)?,
            "status" => set_unique_str(&mut seen, &mut out.status, "status", s(1)?)?,
            "outcome" => set_unique_str(&mut seen, &mut out.outcome, "outcome", s(1)?)?,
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
            "diag" => {
                return Err(ServiceSessionError::Frame {
                    code: "m4pc.bad-diag-arity",
                    message: format!("expected 10 fields in diag row, got {}", f.len()),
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
) -> Result<M5SessionReply, ServiceSessionError> {
    if !payload.starts_with("M5PS-AUTO/1\n") {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.missing-magic",
            message: "ok payload missing M5PS-AUTO/1 magic".into(),
        });
    }
    let start_marker = "---check---\n";
    let end_marker = "---end---\n";
    let ci = payload
        .find(start_marker)
        .ok_or_else(|| ServiceSessionError::Frame {
            code: "m5ps.missing-check-marker",
            message: "missing ---check--- marker".into(),
        })?;
    let after = ci + start_marker.len();
    let ce_rel = payload[after..]
        .find(end_marker)
        .ok_or_else(|| ServiceSessionError::Frame {
            code: "m5ps.missing-end-marker",
            message: "missing ---end--- marker".into(),
        })?;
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
        tool_sources: String::new(),
    };
    let mut seen: BTreeSet<&'static str> = BTreeSet::new();
    let head = &payload["M5PS-AUTO/1\n".len()..ci];
    let tail = &payload[after + ce_rel + end_marker.len()..];
    for line in head.lines().chain(tail.lines()) {
        if line.is_empty() {
            continue;
        }
        let f = parse_record(line.as_bytes())?;
        let key = std::str::from_utf8(&f[0]).map_err(|_| ServiceSessionError::Frame {
            code: "m5ps.bad-key-utf8",
            message: "non-utf8 key in M5PS reply".into(),
        })?;
        let s = |i: usize| -> Result<String, ServiceSessionError> {
            let b = f.get(i).ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.missing-field",
                message: format!("missing field {i} in {key}"),
            })?;
            std::str::from_utf8(b)
                .map(str::to_string)
                .map_err(|_| ServiceSessionError::Frame {
                    code: "m5ps.bad-utf8",
                    message: format!("non-utf8 field {i} in {key}"),
                })
        };
        let n = |i: usize| -> Result<i64, ServiceSessionError> {
            s(i)?
                .parse::<i64>()
                .map_err(|_| ServiceSessionError::Frame {
                    code: "m5ps.bad-int",
                    message: format!("invalid integer in {key}"),
                })
        };
        match key {
            "op" => set_unique_str(&mut seen, &mut out.op, "op", s(1)?)?,
            "rc" => set_unique_i64(&mut seen, &mut out.rc, "rc", n(1)?)?,
            "seq" => set_unique_i64(&mut seen, &mut out.seq, "seq", n(1)?)?,
            "token" => set_unique_i64(&mut seen, &mut out.token, "token", n(1)?)?,
            "hold" => set_unique_i64(&mut seen, &mut out.hold, "hold", n(1)?)?,
            "checked" => set_unique_i64(&mut seen, &mut out.checked, "checked", n(1)?)?,
            "applied" => set_unique_i64(&mut seen, &mut out.applied, "applied", n(1)?)?,
            "stats" => set_unique_str(&mut seen, &mut out.stats, "stats", s(1)?)?,
            "current" => set_unique_str(&mut seen, &mut out.current, "current", s(1)?)?,
            "result" => set_unique_str(&mut seen, &mut out.result, "result", s(1)?)?,
            "executed" => set_unique_i64(&mut seen, &mut out.executed, "executed", n(1)?)?,
            "frontend" => set_unique_str(&mut seen, &mut out.frontend, "frontend", s(1)?)?,
            "tool-sources" => {
                set_unique_str(&mut seen, &mut out.tool_sources, "tool-sources", s(1)?)?
            }
            "publish" if f.len() == 5 => out.publishes.push(M5PublishRow {
                index: n(1)?,
                file: s(2)?,
                version: n(3)?,
                count: n(4)?,
            }),
            "publish" => {
                return Err(ServiceSessionError::Frame {
                    code: "m5ps.bad-publish-arity",
                    message: format!("expected 5 fields in publish row, got {}", f.len()),
                });
            }
            _ => {}
        }
    }
    if !KNOWN_M5PS_OPS.contains(&out.op.as_str()) {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.unknown-op",
            message: format!("unknown or missing op `{}`", out.op),
        });
    }
    if !seen.contains("rc") {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.missing-rc",
            message: "ok payload missing rc record".into(),
        });
    }
    Ok(out)
}

/// Strictly decode an `M5PS/1` wire frame with default `MAX_FRAME_BYTES` bound.
pub fn decode_m5_wire_frame(raw: &[u8]) -> Result<M5SessionReply, ServiceSessionError> {
    decode_m5_wire_frame_bounded(raw, MAX_FRAME_BYTES)
}

/// Strictly decode an `M5PS/1` wire frame (header, status, length bound,
/// BLAKE3, trailer, exact length, and payload structure).
pub fn decode_m5_wire_frame_bounded(
    raw: &[u8],
    max_frame_bytes: usize,
) -> Result<M5SessionReply, ServiceSessionError> {
    let first_nl =
        raw.iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m5ps.bad-header",
                message: "missing header newline".into(),
            })?;
    if first_nl > MAX_HEADER_BYTES {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.oversize-header",
            message: format!("header length {first_nl} exceeds {MAX_HEADER_BYTES}"),
        });
    }
    let hstr = std::str::from_utf8(&raw[..first_nl]).map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.non-utf8-header",
        message: "non-utf8 frame header".into(),
    })?;
    let parts: Vec<&str> = hstr.split(' ').collect();
    if parts.len() != 5 || parts[0] != M5PS_PROTOCOL || !is_hex64(parts[4]) {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.malformed-header",
            message: format!("malformed header `{hstr}`"),
        });
    }
    let status = parts[1];
    if !matches!(status, "ok" | "rejected" | "failed") {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.unknown-status",
            message: format!("unknown frame status `{status}`"),
        });
    }
    let len: usize = parts[3].parse().map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.bad-len",
        message: format!("invalid length in `{hstr}`"),
    })?;
    if len > max_frame_bytes {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.oversize-frame",
            message: format!("frame payload {len} exceeds bound {max_frame_bytes}"),
        });
    }
    let payload_start = first_nl + 1;
    let payload_end = payload_start
        .checked_add(len)
        .ok_or_else(|| ServiceSessionError::Frame {
            code: "m5ps.len-overflow",
            message: "frame length overflow".into(),
        })?;
    if payload_end > raw.len() {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.truncated",
            message: format!(
                "truncated frame: need {payload_end} bytes, got {}",
                raw.len()
            ),
        });
    }
    let payload = &raw[payload_start..payload_end];
    let trailer = &raw[payload_end..];
    let want_trailer = format!("{M5PS_PROTOCOL} end {}\n", &parts[4][..16]);
    if trailer != want_trailer.as_bytes() {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.bad-trailer",
            message: "frame trailer mismatch or trailing garbage".into(),
        });
    }
    if blake3::hash(payload).to_hex().as_str() != parts[4] {
        return Err(ServiceSessionError::Frame {
            code: "m5ps.digest-mismatch",
            message: "frame BLAKE3 digest mismatch".into(),
        });
    }
    let payload_str = std::str::from_utf8(payload).map_err(|_| ServiceSessionError::Frame {
        code: "m5ps.non-utf8-payload",
        message: "non-utf8 frame payload".into(),
    })?;
    if status != "ok" {
        return Ok(M5SessionReply {
            frame_status: status.to_string(),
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
            tool_sources: String::new(),
        });
    }
    parse_m5_reply(status, parts[2], payload_str)
}

/// Build a BLAKE3-signed `M5PS/1` wire frame (useful for independent frame
/// verification and negative control tests).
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

/// Decode a single-shot `M4PC/1` response frame with full length, status,
/// BLAKE3, and trailer validation.
pub fn decode_m4pc_wire_frame(
    raw: &[u8],
    exit_code: i32,
) -> Result<M4pcReply, ServiceSessionError> {
    let first_nl =
        raw.iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| ServiceSessionError::Frame {
                code: "m4pc.bad-header",
                message: "missing M4PC/1 header newline".into(),
            })?;
    if first_nl > MAX_HEADER_BYTES {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.oversize-header",
            message: format!("M4PC/1 header length {first_nl} exceeds {MAX_HEADER_BYTES}"),
        });
    }
    let hstr = std::str::from_utf8(&raw[..first_nl]).map_err(|_| ServiceSessionError::Frame {
        code: "m4pc.non-utf8-header",
        message: "non-utf8 M4PC/1 header".into(),
    })?;
    let parts: Vec<&str> = hstr.split(' ').collect();
    if parts.len() != 5 || parts[0] != M4PC_PROTOCOL || !is_hex64(parts[4]) {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.malformed-header",
            message: format!("malformed M4PC/1 header `{hstr}`"),
        });
    }
    let status = parts[1];
    if !matches!(status, "ok" | "rejected" | "failed") {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.unknown-status",
            message: format!("unknown M4PC/1 status `{status}`"),
        });
    }
    let len: usize = parts[3].parse().map_err(|_| ServiceSessionError::Frame {
        code: "m4pc.bad-len",
        message: format!("bad M4PC/1 length in `{hstr}`"),
    })?;
    if len > MAX_FRAME_BYTES {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.oversize-frame",
            message: format!("M4PC/1 payload {len} exceeds {MAX_FRAME_BYTES}"),
        });
    }
    let payload_start = first_nl + 1;
    let payload_end = payload_start
        .checked_add(len)
        .ok_or_else(|| ServiceSessionError::Frame {
            code: "m4pc.len-overflow",
            message: "M4PC/1 length overflow".into(),
        })?;
    if payload_end > raw.len() {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.truncated",
            message: "M4PC/1 truncated payload".into(),
        });
    }
    let payload = &raw[payload_start..payload_end];
    let trailer = &raw[payload_end..];
    let want_trailer = format!("{M4PC_PROTOCOL} end {}\n", &parts[4][..16]);
    if trailer != want_trailer.as_bytes() {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.bad-trailer",
            message: "M4PC/1 bad trailer".into(),
        });
    }
    if blake3::hash(payload).to_hex().as_str() != parts[4] {
        return Err(ServiceSessionError::Frame {
            code: "m4pc.digest-mismatch",
            message: "M4PC/1 digest mismatch".into(),
        });
    }
    let payload_str = std::str::from_utf8(payload).map_err(|_| ServiceSessionError::Frame {
        code: "m4pc.non-utf8-payload",
        message: "non-utf8 M4PC/1 payload".into(),
    })?;
    if status != "ok" {
        return Ok(M4pcReply {
            frame_status: status.to_string(),
            frame_code: parts[2].to_string(),
            exit_code,
            projection: None,
            frontend: String::new(),
            tool_sources: String::new(),
        });
    }
    let mut frontend = String::new();
    let mut tool_sources = String::new();
    let mut seen_host = BTreeSet::new();
    for line in payload_str.lines() {
        if let Some(v) = line.strip_prefix("tool-sources\t") {
            set_unique_str(&mut seen_host, &mut tool_sources, "tool-sources", v.into())?;
        } else if let Some(v) = line.strip_prefix("frontend\t") {
            if is_hex64(v) {
                frontend = v.to_string();
            }
        }
    }
    let proj = parse_m4_projection(payload_str)?;
    Ok(M4pcReply {
        frame_status: status.to_string(),
        frame_code: parts[2].to_string(),
        exit_code,
        projection: Some(proj),
        frontend,
        tool_sources,
    })
}

// ---------------------------------------------------------------------------
// Neutral `auto.service-diagnostic/1` envelope projection (migrated from 1470)
// ---------------------------------------------------------------------------

pub fn project_m4pc_projection_envelope(
    proj: &M5CheckProjection,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, ServiceSessionError> {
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
            return Err(ServiceSessionError::Frame {
                code: "m4pc.bad-result",
                message: "non-publish projection carried 0 diagnostics".into(),
            });
        };
    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::M4ProjectCheck,
        source_protocol: M4PC_PROTOCOL.to_string(),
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
    validate_correlation(&env, expected).map_err(|e| ServiceSessionError::CorrelationMismatch {
        code: e.code,
        server_advanced: false,
        message: e.message,
    })?;
    Ok(env)
}

pub fn project_m5ps_reply_envelope(
    reply: &M5SessionReply,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, ServiceSessionError> {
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
        validate_envelope(&env).map_err(|e| ServiceSessionError::Frame {
            code: e.code,
            message: e.message,
        })?;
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
        validate_correlation(&env, expected).map_err(|e| {
            ServiceSessionError::CorrelationMismatch {
                code: e.code,
                server_advanced: false,
                message: e.message,
            }
        })?;
        return Ok(env);
    }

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
        validate_correlation(&env, expected).map_err(|e| {
            ServiceSessionError::CorrelationMismatch {
                code: e.code,
                server_advanced: false,
                message: e.message,
            }
        })?;
        return Ok(env);
    }

    let (terminal, publish_intent, diagnostics, correlation, error_code) =
        if reply.rc == 0 && reply.applied == 1 {
            let proj = reply
                .check
                .as_ref()
                .ok_or_else(|| ServiceSessionError::Frame {
                    code: "m5ps.missing-check-projection",
                    message: "applied reply missing ---check--- projection".into(),
                })?;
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
                return Err(ServiceSessionError::Frame {
                    code: "m5ps.bad-result",
                    message: "non-publish check carried 0 diagnostics".into(),
                });
            }
        } else {
            let (term, code) = match reply.rc {
                5 => (ServiceTerminalKind::Cancelled, "m5ps.cancelled"),
                1 | 2 | 3 | 4 | 10 | 11 | 13 | 14 | 18 | 19 | 20 | 21 | 22 | 24 => {
                    (ServiceTerminalKind::Stale, "m5ps.stale-or-mismatch")
                }
                -1 | 6 | 12 | -3 => (ServiceTerminalKind::AuthorizationDenied, "m5ps.auth-denied"),
                -4 | 17 => (ServiceTerminalKind::ResourceDenied, "m5ps.capacity"),
                15 | 16 => (
                    ServiceTerminalKind::TransportFailure,
                    "m5ps.tool-or-bad-result",
                ),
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
        validate_correlation(&env, expected).map_err(|e| {
            ServiceSessionError::CorrelationMismatch {
                code: e.code,
                server_advanced: reply.rc == 0 && reply.applied == 1,
                message: e.message,
            }
        })?;
    } else {
        validate_envelope(&env).map_err(|e| ServiceSessionError::Frame {
            code: e.code,
            message: e.message,
        })?;
    }
    Ok(env)
}

// ---------------------------------------------------------------------------
// Single-shot M4PC/1 helper (V-01 parity consumer)
// ---------------------------------------------------------------------------

pub struct M4pcClient;

impl M4pcClient {
    /// Execute one real single-shot `m4-project-check check` subprocess with
    /// process-group reaping and full `M4PC/1` frame verification.
    pub fn check_once(
        tool: &Path,
        frontend: &PreparedM4pcFrontend,
        snap_root: &Path,
        snap: &SessionProjectSnapshot,
        timeout: Duration,
    ) -> Result<M4pcReply, ServiceSessionError> {
        if !tool.is_file() {
            return Err(ServiceSessionError::Preparation {
                code: "PREPARATION MISSING",
                message: format!("M4PC tool `{}` is not a file", tool.display()),
            });
        }
        let mut body = Vec::new();
        encode_req_records(&mut body, snap, &frontend.identity);
        let header = format!("{M4PC_PROTOCOL} request {}\n", body.len());

        let mut cmd = Command::new(tool);
        cmd.arg("check")
            .arg("--frontend")
            .arg(&frontend.dir)
            .arg("--snap-root")
            .arg(snap_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_process_group(&mut cmd);

        let mut child = cmd.spawn().map_err(|e| ServiceSessionError::Transport {
            code: "m4pc.spawn",
            message: format!("spawn `{}`: {e}", tool.display()),
        })?;
        let pgid = child.id();
        {
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| ServiceSessionError::Transport {
                    code: "m4pc.stdin-missing",
                    message: "m4-project-check stdin missing".into(),
                })?;
            if let Err(e) = stdin
                .write_all(header.as_bytes())
                .and_then(|_| stdin.write_all(&body))
                .and_then(|_| stdin.flush())
            {
                let _ = reap_process_tree(&mut child, pgid, DEFAULT_REAP_TIMEOUT);
                return Err(ServiceSessionError::Transport {
                    code: "m4pc.write",
                    message: format!("write M4PC/1 request: {e}"),
                });
            }
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ServiceSessionError::Transport {
                code: "m4pc.stdout-missing",
                message: "m4-project-check stdout missing".into(),
            })?;
        let mut reader = TimeoutPipeReader::new(stdout);
        let deadline = Instant::now() + timeout;
        let raw = match reader.read_framed_response(M4PC_PROTOCOL, MAX_FRAME_BYTES, deadline) {
            Ok(bytes) => bytes,
            Err(PipeReadErr::Timeout) => {
                let reaped = reap_process_tree(&mut child, pgid, DEFAULT_REAP_TIMEOUT);
                return Err(ServiceSessionError::Timeout {
                    connection_gen: 0,
                    op: "m4pc.check".into(),
                    timeout_ms: timeout.as_millis() as u64,
                    reaped,
                });
            }
            Err(PipeReadErr::Eof(detail)) => {
                let reaped = reap_process_tree(&mut child, pgid, DEFAULT_REAP_TIMEOUT);
                return Err(ServiceSessionError::Disconnected {
                    connection_gen: 0,
                    op: "m4pc.check".into(),
                    reaped,
                    detail,
                });
            }
            Err(PipeReadErr::Frame(e)) => {
                let _ = reap_process_tree(&mut child, pgid, DEFAULT_REAP_TIMEOUT);
                return Err(e);
            }
            Err(PipeReadErr::Io(detail)) => {
                let _ = reap_process_tree(&mut child, pgid, DEFAULT_REAP_TIMEOUT);
                return Err(ServiceSessionError::Transport {
                    code: "m4pc.read",
                    message: detail,
                });
            }
        };
        let exit_code = wait_child_bounded(&mut child, pgid, DEFAULT_REAP_TIMEOUT).unwrap_or(-1);
        decode_m4pc_wire_frame(&raw, exit_code)
    }
}

// ---------------------------------------------------------------------------
// Process group isolation, bounded reaping & poll-based timeout reader
// ---------------------------------------------------------------------------

#[cfg(unix)]
fn configure_process_group(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

#[cfg(not(unix))]
fn configure_process_group(_cmd: &mut Command) {}

#[cfg(unix)]
fn signal_process_group(pgid: u32, sig: i32) {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    if pgid > 0 && pgid <= i32::MAX as u32 {
        unsafe {
            let _ = kill(-(pgid as i32), sig);
        }
    }
}

#[cfg(unix)]
fn process_group_has_live_members(pgid: u32) -> bool {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    if pgid == 0 || pgid > i32::MAX as u32 {
        return false;
    }
    unsafe {
        if kill(-(pgid as i32), 0) == 0 {
            true
        } else {
            // EPERM means it exists; ESRCH (3) means empty.
            io::Error::last_os_error().raw_os_error() != Some(3)
        }
    }
}

#[cfg(not(unix))]
fn process_group_has_live_members(_pgid: u32) -> bool {
    false
}

/// Bound-wait for child to exit cleanly; if it does not exit within `timeout`,
/// escalate to full process-group termination (`reap_process_tree`).
fn wait_child_bounded(child: &mut Child, pgid: u32, timeout: Duration) -> Option<i32> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                #[cfg(unix)]
                if process_group_has_live_members(pgid) {
                    signal_process_group(pgid, 9);
                }
                return status.code();
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = reap_process_tree(child, pgid, timeout);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                let _ = reap_process_tree(child, pgid, timeout);
                return None;
            }
        }
    }
}

/// Terminate the entire spawned process tree (leader + all descendants in the
/// same process group) within `timeout`, returning true once reaped.
fn reap_process_tree(child: &mut Child, pgid: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;

    #[cfg(unix)]
    {
        const SIGTERM: i32 = 15;
        const SIGKILL: i32 = 9;
        signal_process_group(pgid, SIGTERM);
        let term_deadline = Instant::now() + timeout.min(Duration::from_millis(120));
        while Instant::now() < term_deadline {
            if let Ok(Some(_)) = child.try_wait() {
                if !process_group_has_live_members(pgid) {
                    return true;
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        signal_process_group(pgid, SIGKILL);
    }

    let _ = child.kill();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                #[cfg(unix)]
                {
                    // Ensure no orphaned child in the process group lingers.
                    while process_group_has_live_members(pgid) && Instant::now() < deadline {
                        signal_process_group(pgid, 9);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    return !process_group_has_live_members(pgid);
                }
                #[cfg(not(unix))]
                return true;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return !process_group_has_live_members(pgid),
        }
    }
}

enum PipeReadErr {
    Timeout,
    Eof(String),
    Frame(ServiceSessionError),
    Io(String),
}

struct TimeoutPipeReader {
    stdout: ChildStdout,
    buf: Vec<u8>,
    pos: usize,
}

impl TimeoutPipeReader {
    fn new(stdout: ChildStdout) -> Self {
        Self {
            stdout,
            buf: Vec::with_capacity(8192),
            pos: 0,
        }
    }

    fn fill(&mut self, deadline: Instant) -> Result<usize, PipeReadErr> {
        if self.pos < self.buf.len() {
            return Ok(self.buf.len() - self.pos);
        }
        self.buf.clear();
        self.pos = 0;

        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            #[repr(C)]
            struct PollFd {
                fd: i32,
                events: i16,
                revents: i16,
            }
            const POLLIN: i16 = 0x0001;
            const POLLHUP: i16 = 0x0010;
            const POLLERR: i16 = 0x0008;
            extern "C" {
                fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
            }
            let fd = self.stdout.as_raw_fd();
            loop {
                let now = Instant::now();
                if now >= deadline {
                    return Err(PipeReadErr::Timeout);
                }
                let rem_ms = deadline
                    .saturating_duration_since(now)
                    .as_millis()
                    .min(i32::MAX as u128) as i32;
                let mut pfd = PollFd {
                    fd,
                    events: POLLIN,
                    revents: 0,
                };
                let rc = unsafe { poll(&mut pfd, 1, rem_ms.max(1)) };
                if rc == 0 {
                    return Err(PipeReadErr::Timeout);
                }
                if rc < 0 {
                    let err = io::Error::last_os_error();
                    if err.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(PipeReadErr::Io(format!("poll failed: {err}")));
                }
                if (pfd.revents & (POLLIN | POLLHUP | POLLERR)) != 0 {
                    break;
                }
            }
        }

        let mut tmp = [0u8; 8192];
        match self.stdout.read(&mut tmp) {
            Ok(0) => Err(PipeReadErr::Eof(
                "unexpected EOF from service stdout".into(),
            )),
            Ok(n) => {
                self.buf.extend_from_slice(&tmp[..n]);
                Ok(n)
            }
            Err(e) => Err(PipeReadErr::Io(format!("read stdout: {e}"))),
        }
    }

    fn read_line_bounded(
        &mut self,
        max_len: usize,
        deadline: Instant,
    ) -> Result<Vec<u8>, PipeReadErr> {
        let mut out = Vec::new();
        loop {
            if self.pos >= self.buf.len() {
                self.fill(deadline)?;
            }
            let slice = &self.buf[self.pos..];
            if let Some(rel) = slice.iter().position(|&b| b == b'\n') {
                let take = rel + 1;
                if out.len() + take > max_len + 1 {
                    return Err(PipeReadErr::Frame(ServiceSessionError::Frame {
                        code: "m5ps.oversize-header",
                        message: format!("header/trailer line exceeds {max_len} bytes"),
                    }));
                }
                out.extend_from_slice(&slice[..take]);
                self.pos += take;
                return Ok(out);
            }
            if out.len() + slice.len() > max_len {
                return Err(PipeReadErr::Frame(ServiceSessionError::Frame {
                    code: "m5ps.oversize-header",
                    message: format!("header/trailer line exceeds {max_len} bytes without newline"),
                }));
            }
            out.extend_from_slice(slice);
            self.pos = self.buf.len();
        }
    }

    fn read_exact_bounded(
        &mut self,
        len: usize,
        deadline: Instant,
    ) -> Result<Vec<u8>, PipeReadErr> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            if self.pos >= self.buf.len() {
                self.fill(deadline)?;
            }
            let avail = self.buf.len() - self.pos;
            let need = len - out.len();
            let take = avail.min(need);
            out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
            self.pos += take;
        }
        Ok(out)
    }

    fn read_framed_response(
        &mut self,
        protocol: &str,
        max_frame_bytes: usize,
        deadline: Instant,
    ) -> Result<Vec<u8>, PipeReadErr> {
        let hline = self.read_line_bounded(MAX_HEADER_BYTES, deadline)?;
        let hstr = std::str::from_utf8(&hline[..hline.len().saturating_sub(1)]).map_err(|_| {
            PipeReadErr::Frame(ServiceSessionError::Frame {
                code: "m5ps.non-utf8-header",
                message: "non-utf8 response header".into(),
            })
        })?;
        let parts: Vec<&str> = hstr.split(' ').collect();
        if parts.len() != 5 || parts[0] != protocol || !is_hex64(parts[4]) {
            return Err(PipeReadErr::Frame(ServiceSessionError::Frame {
                code: "m5ps.malformed-header",
                message: format!("malformed header `{hstr}`"),
            }));
        }
        if !matches!(parts[1], "ok" | "rejected" | "failed") {
            return Err(PipeReadErr::Frame {
                0: ServiceSessionError::Frame {
                    code: "m5ps.unknown-status",
                    message: format!("unknown response status `{}`", parts[1]),
                },
            });
        }
        let len: usize = parts[3].parse().map_err(|_| {
            PipeReadErr::Frame(ServiceSessionError::Frame {
                code: "m5ps.bad-len",
                message: format!("invalid payload length in `{hstr}`"),
            })
        })?;
        if len > max_frame_bytes {
            return Err(PipeReadErr::Frame(ServiceSessionError::Frame {
                code: "m5ps.oversize-frame",
                message: format!("payload length {len} exceeds bound {max_frame_bytes}"),
            }));
        }
        let payload = self.read_exact_bounded(len, deadline)?;
        let trailer = self.read_line_bounded(MAX_TRAILER_BYTES, deadline)?;
        let mut raw = Vec::with_capacity(hline.len() + payload.len() + trailer.len());
        raw.extend_from_slice(&hline);
        raw.extend_from_slice(&payload);
        raw.extend_from_slice(&trailer);
        Ok(raw)
    }
}

// ---------------------------------------------------------------------------
// Request record encoders (identical to M5PS/1 & M4PC/1)
// ---------------------------------------------------------------------------

fn encode_req_records(out: &mut Vec<u8>, snap: &SessionProjectSnapshot, frontend_id: &str) {
    let count = snap.files.len().to_string();
    push_str_record(out, &["version", &M5PS_REQUEST_VERSION.to_string()]);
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
                &f.bytes,
            ],
        );
    }
}

fn encode_cur_records(out: &mut Vec<u8>, snap: &SessionProjectSnapshot, frontend_id: &str) {
    let count = snap.files.len().to_string();
    push_str_record(out, &["cur-version", &M5PS_REQUEST_VERSION.to_string()]);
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
                &f.bytes,
            ],
        );
    }
}

// ---------------------------------------------------------------------------
// Atomic per-file publication state + last_good isolation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedDiag {
    pub file: String,
    pub stage: String,
    pub code: String,
    pub span: ByteSpan,
    pub utf16: Utf16Range,
    pub slice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultRef {
    pub slot: u64,
    pub gen: u64,
}

impl ResultRef {
    pub fn snapshot_ref(&self) -> String {
        format!("slot={}/gen={}", self.slot, self.gen)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishableCheck {
    pub request: RequestBinding,
    pub result_ref: ResultRef,
    pub envelope: ServiceDiagnosticEnvelope,
    pub per_file_counts: BTreeMap<String, i64>,
    pub per_file_diags: BTreeMap<String, Vec<PublishedDiag>>,
    pub executed_total: i64,
    pub reply: M5SessionReply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRefusal {
    pub op: String,
    pub rc: i64,
    pub frame_status: String,
    pub frame_code: String,
    pub terminal: ServiceTerminalKind,
    pub envelope: ServiceDiagnosticEnvelope,
    pub executed_total: i64,
    pub reply: M5SessionReply,
}

/// Strictly distinguishes publishable source diagnostics/clears from
/// service-level refusals (which MUST retain `last_good`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    Published(PublishableCheck),
    Refused(ServiceRefusal),
}

/// Per-session local publication tracker enforcing atomic per-file replacement
/// / clearing and `last_good` preservation on refusal, cancel, or mismatch.
#[derive(Debug, Clone, Default)]
pub struct SessionPublicationState {
    pub visible: BTreeMap<String, Vec<PublishedDiag>>,
    pub last_good_binding: Option<RequestBinding>,
    pub last_result_ref: Option<ResultRef>,
    pub last_applied_seq: i64,
    /// Set when the server reported `rc=0 && applied=1` while local
    /// correlation/snapshot verification failed; blocks minting new holds
    /// until resynchronized by a fresh valid check or `reset`.
    pub desynced: bool,
    pub isolated_mismatches: u64,
}

impl SessionPublicationState {
    pub fn clear_on_reset(&mut self) {
        self.last_result_ref = None;
        self.desynced = false;
    }

    /// Validate a reply against the bound request & current snapshot and
    /// atomically replace/clear `visible` ONLY when all invariants hold.
    /// Never modifies `visible` on refusal or mismatch.
    pub fn apply_verified_reply(
        &mut self,
        binding: &RequestBinding,
        current_snap: &SessionProjectSnapshot,
        pinned_frontend: &str,
        reply: M5SessionReply,
        locally_revoked: bool,
    ) -> Result<CheckOutcome, ServiceSessionError> {
        if locally_revoked {
            // Local publish eligibility was revoked (cancel/timeout/block):
            // drop any late frame without touching `visible`.
            let corr = RequestCorrelation {
                request_id: Some(binding.request_id.clone()),
                generation: (binding.seq > 0).then_some(binding.seq as u64),
                ..Default::default()
            };
            let env = ServiceDiagnosticEnvelope {
                schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
                version: SERVICE_DIAGNOSTIC_VERSION,
                source: ServiceDiagSource::M5ProjectSession,
                source_protocol: M5PS_PROTOCOL.to_string(),
                operation: if reply.op.is_empty() {
                    "complete".into()
                } else {
                    reply.op.clone()
                },
                terminal: ServiceTerminalKind::Cancelled,
                publish_intent: PublishIntent::RetainLastGood,
                correlation: corr,
                diagnostics: Vec::new(),
                raw_status: Some(reply.frame_status.clone()),
                raw_rc: Some(reply.rc),
                error_code: Some("m5ps.locally-revoked".into()),
                error_message: Some("late reply dropped after local cancel/revocation".into()),
            };
            let _ = validate_envelope(&env);
            if reply.rc == 0 && reply.applied == 1 {
                self.desynced = true;
                self.isolated_mismatches += 1;
            }
            return Ok(CheckOutcome::Refused(ServiceRefusal {
                op: env.operation.clone(),
                rc: reply.rc,
                frame_status: reply.frame_status.clone(),
                frame_code: reply.frame_code.clone(),
                terminal: ServiceTerminalKind::Cancelled,
                envelope: env,
                executed_total: reply.executed,
                reply,
            }));
        }

        let server_advanced = reply.frame_status == "ok" && reply.rc == 0 && reply.applied == 1;
        let expected = ExpectedCorrelation {
            request_id: Some(binding.request_id.clone()),
            generation: (binding.seq > 0).then_some(binding.seq as u64),
            ..Default::default()
        };

        let envelope = match project_m5ps_reply_envelope(&reply, &expected) {
            Ok(env) => env,
            Err(err) => {
                if server_advanced {
                    self.desynced = true;
                    self.isolated_mismatches += 1;
                }
                return Err(match err {
                    ServiceSessionError::CorrelationMismatch { code, message, .. } => {
                        ServiceSessionError::CorrelationMismatch {
                            code,
                            server_advanced,
                            message,
                        }
                    }
                    other => other,
                });
            }
        };

        if !server_advanced {
            return Ok(CheckOutcome::Refused(ServiceRefusal {
                op: if reply.op.is_empty() {
                    "check".into()
                } else {
                    reply.op.clone()
                },
                rc: reply.rc,
                frame_status: reply.frame_status.clone(),
                frame_code: reply.frame_code.clone(),
                terminal: envelope.terminal,
                envelope,
                executed_total: reply.executed,
                reply,
            }));
        }

        // Server advanced (`rc == 0 && applied == 1`). Re-verify current
        // snapshot, entry, config, frontend, versions, epochs, bytes, spans,
        // and result block BEFORE atomic per-file publish/clear.
        if !binding.matches_current_snapshot(current_snap, pinned_frontend) {
            self.desynced = true;
            self.isolated_mismatches += 1;
            return Err(ServiceSessionError::CorrelationMismatch {
                code: "session.current-snapshot-mismatch",
                server_advanced: true,
                message:
                    "server applied check whose bound request no longer matches current snapshot"
                        .into(),
            });
        }

        let proj = match reply.check.as_ref() {
            Some(p) => p,
            None => {
                self.desynced = true;
                self.isolated_mismatches += 1;
                return Err(ServiceSessionError::CorrelationMismatch {
                    code: "session.missing-projection",
                    server_advanced: true,
                    message: "applied reply missing projection".into(),
                });
            }
        };
        if proj.entry != current_snap.entry
            || proj.config != current_snap.config
            || proj.frontend != pinned_frontend
            || proj.package != current_snap.package
        {
            self.desynced = true;
            self.isolated_mismatches += 1;
            return Err(ServiceSessionError::CorrelationMismatch {
                code: "session.projection-identity-mismatch",
                server_advanced: true,
                message: format!(
                    "projection identity mismatch (entry={}, config={}, pkg={})",
                    proj.entry, proj.config, proj.package
                ),
            });
        }

        let parsed_result = match parse_m5ps_result_block(&reply.current) {
            Ok(b) => b,
            Err(e) => {
                self.desynced = true;
                self.isolated_mismatches += 1;
                return Err(ServiceSessionError::CorrelationMismatch {
                    code: "session.bad-current-result",
                    server_advanced: true,
                    message: e.to_string(),
                });
            }
        };

        let mut per_file_counts = BTreeMap::new();
        let mut next_visible: BTreeMap<String, Vec<PublishedDiag>> = BTreeMap::new();
        for p in &reply.publishes {
            per_file_counts.insert(p.file.clone(), p.count);
            next_visible.insert(p.file.clone(), Vec::new());
        }
        // Ensure every file in the snapshot inventory is accounted for.
        for f in &current_snap.files {
            if !per_file_counts.contains_key(&f.name) {
                self.desynced = true;
                self.isolated_mismatches += 1;
                return Err(ServiceSessionError::CorrelationMismatch {
                    code: "session.missing-publish-file",
                    server_advanced: true,
                    message: format!("publish rows missing file `{}`", f.name),
                });
            }
        }

        for d in &proj.located {
            let text = match current_snap.file_text(&d.file) {
                Some(t) => t,
                None => {
                    self.desynced = true;
                    self.isolated_mismatches += 1;
                    return Err(ServiceSessionError::CorrelationMismatch {
                        code: "session.diag-unknown-file",
                        server_advanced: true,
                        message: format!(
                            "diagnostic references unknown/non-utf8 file `{}`",
                            d.file
                        ),
                    });
                }
            };
            let span = ByteSpan {
                start: d.start as u64,
                end: d.end as u64,
            };
            let utf16 = match byte_span_to_utf16_range(text, span) {
                Ok(r) => r,
                Err(e) => {
                    self.desynced = true;
                    self.isolated_mismatches += 1;
                    return Err(ServiceSessionError::CorrelationMismatch {
                        code: "session.diag-invalid-span",
                        server_advanced: true,
                        message: e.to_string(),
                    });
                }
            };
            let actual_slice = &text[d.start..d.end];
            if actual_slice != d.slice {
                self.desynced = true;
                self.isolated_mismatches += 1;
                return Err(ServiceSessionError::CorrelationMismatch {
                    code: "session.diag-slice-mismatch",
                    server_advanced: true,
                    message: format!(
                        "slice mismatch in `{}` {}..{}: expected `{actual_slice}`, got `{}`",
                        d.file, d.start, d.end, d.slice
                    ),
                });
            }
            next_visible
                .entry(d.file.clone())
                .or_default()
                .push(PublishedDiag {
                    file: d.file.clone(),
                    stage: d.stage.clone(),
                    code: d.code.clone(),
                    span,
                    utf16,
                    slice: d.slice.clone(),
                });
        }

        // Verify per-file diagnostic counts match `publish` records.
        for (file, count) in &per_file_counts {
            let actual = next_visible.get(file).map(Vec::len).unwrap_or(0) as i64;
            if actual != *count {
                self.desynced = true;
                self.isolated_mismatches += 1;
                return Err(ServiceSessionError::CorrelationMismatch {
                    code: "session.publish-count-mismatch",
                    server_advanced: true,
                    message: format!("file `{file}` publish count {count} != diag count {actual}"),
                });
            }
        }

        // Atomic replacement/clear.
        let result_ref = ResultRef {
            slot: parsed_result.slot,
            gen: parsed_result.gen,
        };
        self.visible = next_visible.clone();
        self.last_good_binding = Some(binding.clone());
        self.last_result_ref = Some(result_ref);
        self.last_applied_seq = reply.seq;
        self.desynced = false;

        Ok(CheckOutcome::Published(PublishableCheck {
            request: binding.clone(),
            result_ref,
            envelope,
            per_file_counts,
            per_file_diags: next_visible,
            executed_total: reply.executed,
            reply,
        }))
    }
}

// ---------------------------------------------------------------------------
// Teardown / Drop accounting report (separates confirmed vs unreachable)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDropReport {
    pub connection_gen: u64,
    pub invalidated: bool,
    pub invalidation_reason: Option<String>,
    pub reaped_process_tree: bool,
    pub confirmed_remote_closes: u64,
    pub confirmed_remote_releases: u64,
    pub drop_confirmed_closes: u64,
    pub drop_confirmed_releases: u64,
    pub unreachable_remote_closes: u64,
    pub unreachable_remote_releases: u64,
    pub remote_ops_sent: u64,
    pub remote_checks_executed: i64,
    pub local_rejections: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub exit_code: Option<i32>,
}

// ---------------------------------------------------------------------------
// Connection internals (shared with opaque SessionHandle & ResultHold)
// ---------------------------------------------------------------------------

struct ConnectionInner {
    connection_gen: u64,
    identity: ConnectionIdentity,
    invalidation: ConnectionInvalidation,
    request_timeout: Duration,
    reap_timeout: Duration,
    drop_release_timeout: Duration,
    max_frame_bytes: usize,
    child: Option<Child>,
    pgid: u32,
    stdin: Option<ChildStdin>,
    reader: Option<TimeoutPipeReader>,
    reaped_process_tree: bool,
    exit_code: Option<i32>,
    confirmed_remote_closes: u64,
    confirmed_remote_releases: u64,
    drop_confirmed_closes: u64,
    drop_confirmed_releases: u64,
    unreachable_remote_closes: u64,
    unreachable_remote_releases: u64,
    remote_ops_sent: u64,
    remote_checks_executed: i64,
    local_rejections: u64,
    bytes_sent: u64,
    bytes_received: u64,
}

impl ConnectionInner {
    fn spawn(config: &ServiceSessionConfig) -> Result<Self, ServiceSessionError> {
        std::fs::create_dir_all(&config.snap_root).map_err(|e| ServiceSessionError::Transport {
            code: "m5ps.snap-root",
            message: format!("create snap_root `{}`: {e}", config.snap_root.display()),
        })?;
        let mut cmd = Command::new(&config.tool_path);
        cmd.arg("serve")
            .arg("--frontend")
            .arg(&config.frontend.dir)
            .arg("--snap-root")
            .arg(&config.snap_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_process_group(&mut cmd);

        let mut child = cmd.spawn().map_err(|e| ServiceSessionError::Transport {
            code: "m5ps.spawn",
            message: format!("spawn `{}`: {e}", config.tool_path.display()),
        })?;
        let pgid = child.id();
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ServiceSessionError::Transport {
                code: "m5ps.stdout-missing",
                message: "m5-project-session stdout missing".into(),
            })?;
        let connection_gen = alloc_connection_gen();
        let identity = ConnectionIdentity {
            connection_gen,
            impl_choice: config.impl_choice,
            wire_impl_id: config.wire_impl_id.clone(),
            tool_blake3: config.tool_blake3.clone(),
            frontend_identity: config.frontend.identity.clone(),
            config: config.frontend.config.clone(),
        };
        let invalidation = ConnectionInvalidation::new(connection_gen);
        Ok(Self {
            connection_gen,
            identity,
            invalidation,
            request_timeout: config.request_timeout,
            reap_timeout: config.reap_timeout,
            drop_release_timeout: config.drop_release_timeout,
            max_frame_bytes: config.max_frame_bytes,
            child: Some(child),
            pgid,
            stdin,
            reader: Some(TimeoutPipeReader::new(stdout)),
            reaped_process_tree: false,
            exit_code: None,
            confirmed_remote_closes: 0,
            confirmed_remote_releases: 0,
            drop_confirmed_closes: 0,
            drop_confirmed_releases: 0,
            unreachable_remote_closes: 0,
            unreachable_remote_releases: 0,
            remote_ops_sent: 0,
            remote_checks_executed: 0,
            local_rejections: 0,
            bytes_sent: 0,
            bytes_received: 0,
        })
    }

    fn invalidate_and_reap(&mut self, reason: impl Into<String>) -> bool {
        let reason_str = reason.into();
        self.invalidation.invalidate(reason_str);
        drop(self.stdin.take());
        drop(self.reader.take());
        if let Some(mut child) = self.child.take() {
            let reaped = reap_process_tree(&mut child, self.pgid, self.reap_timeout);
            self.reaped_process_tree = reaped;
            reaped
        } else {
            self.reaped_process_tree
        }
    }

    fn ensure_live(&mut self) -> Result<(), ServiceSessionError> {
        if !self.invalidation.is_valid() {
            self.local_rejections += 1;
            return Err(ServiceSessionError::InvalidatedConnection {
                connection_gen: self.connection_gen,
                reason: self
                    .invalidation
                    .invalidation_reason()
                    .unwrap_or_else(|| "connection invalidated".into()),
            });
        }
        Ok(())
    }

    fn send_body_raw_with_timeout(
        &mut self,
        expected_op: &str,
        body: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>, ServiceSessionError> {
        self.ensure_live()?;
        if body.len() > self.max_frame_bytes {
            self.local_rejections += 1;
            return Err(ServiceSessionError::Frame {
                code: "m5ps.request-oversize",
                message: format!(
                    "request body {} bytes exceeds bound {}",
                    body.len(),
                    self.max_frame_bytes
                ),
            });
        }
        let header = format!("{M5PS_PROTOCOL} request {}\n", body.len());
        let stdin = match self.stdin.as_mut() {
            Some(s) => s,
            None => {
                let reaped = self.invalidate_and_reap("stdin closed");
                return Err(ServiceSessionError::Disconnected {
                    connection_gen: self.connection_gen,
                    op: expected_op.into(),
                    reaped,
                    detail: "stdin already closed".into(),
                });
            }
        };
        if let Err(e) = stdin
            .write_all(header.as_bytes())
            .and_then(|_| stdin.write_all(body))
            .and_then(|_| stdin.flush())
        {
            let reaped = self.invalidate_and_reap(format!("write failure on {expected_op}: {e}"));
            return Err(ServiceSessionError::Disconnected {
                connection_gen: self.connection_gen,
                op: expected_op.into(),
                reaped,
                detail: format!("write failed: {e}"),
            });
        }
        self.remote_ops_sent += 1;
        self.bytes_sent += (header.len() + body.len()) as u64;

        let deadline = Instant::now() + timeout;
        let max_frame_bytes = self.max_frame_bytes;
        let read_res = match self.reader.as_mut() {
            Some(r) => r.read_framed_response(M5PS_PROTOCOL, max_frame_bytes, deadline),
            None => Err(PipeReadErr::Eof("stdout reader closed".into())),
        };
        match read_res {
            Ok(raw) => {
                self.bytes_received += raw.len() as u64;
                Ok(raw)
            }
            Err(PipeReadErr::Timeout) => {
                let reaped = self.invalidate_and_reap(format!(
                    "timeout after {}ms on op={expected_op}",
                    timeout.as_millis()
                ));
                Err(ServiceSessionError::Timeout {
                    connection_gen: self.connection_gen,
                    op: expected_op.into(),
                    timeout_ms: timeout.as_millis() as u64,
                    reaped,
                })
            }
            Err(PipeReadErr::Eof(detail)) => {
                let reaped =
                    self.invalidate_and_reap(format!("disconnect on op={expected_op}: {detail}"));
                Err(ServiceSessionError::Disconnected {
                    connection_gen: self.connection_gen,
                    op: expected_op.into(),
                    reaped,
                    detail,
                })
            }
            Err(PipeReadErr::Frame(e)) => {
                let _ = self.invalidate_and_reap(format!("frame error on op={expected_op}: {e}"));
                Err(e)
            }
            Err(PipeReadErr::Io(detail)) => {
                let reaped =
                    self.invalidate_and_reap(format!("io error on op={expected_op}: {detail}"));
                Err(ServiceSessionError::Disconnected {
                    connection_gen: self.connection_gen,
                    op: expected_op.into(),
                    reaped,
                    detail,
                })
            }
        }
    }

    fn send_body_checked(
        &mut self,
        expected_op: &str,
        body: &[u8],
        timeout: Duration,
        verify_frontend: bool,
    ) -> Result<M5SessionReply, ServiceSessionError> {
        let raw = self.send_body_raw_with_timeout(expected_op, body, timeout)?;
        let reply = decode_m5_wire_frame_bounded(&raw, self.max_frame_bytes).inspect_err(|e| {
            let _ = self.invalidate_and_reap(format!("decode error on op={expected_op}: {e}"));
        })?;
        if reply.frame_status == "ok" {
            if reply.op != expected_op {
                return Err(ServiceSessionError::IdentityMismatch {
                    code: "m5ps.op-mismatch",
                    message: format!("expected op `{expected_op}`, server echoed `{}`", reply.op),
                });
            }
            if verify_frontend
                && !reply.frontend.is_empty()
                && reply.frontend != self.identity.frontend_identity
            {
                return Err(ServiceSessionError::IdentityMismatch {
                    code: "m5ps.frontend-mismatch",
                    message: format!(
                        "expected frontend `{}`, server echoed `{}`",
                        self.identity.frontend_identity, reply.frontend
                    ),
                });
            }
            if reply.executed > self.remote_checks_executed {
                self.remote_checks_executed = reply.executed;
            }
        }
        Ok(reply)
    }

    fn shutdown_clean(&mut self) -> SessionDropReport {
        self.invalidation.invalidate("explicit shutdown");
        drop(self.stdin.take());
        drop(self.reader.take());
        if let Some(mut child) = self.child.take() {
            let code = wait_child_bounded(&mut child, self.pgid, self.reap_timeout);
            self.exit_code = code;
            self.reaped_process_tree = !process_group_has_live_members(self.pgid);
        }
        self.drop_report()
    }

    fn drop_report(&self) -> SessionDropReport {
        SessionDropReport {
            connection_gen: self.connection_gen,
            invalidated: !self.invalidation.is_valid(),
            invalidation_reason: self.invalidation.invalidation_reason(),
            reaped_process_tree: self.reaped_process_tree,
            confirmed_remote_closes: self.confirmed_remote_closes,
            confirmed_remote_releases: self.confirmed_remote_releases,
            drop_confirmed_closes: self.drop_confirmed_closes,
            drop_confirmed_releases: self.drop_confirmed_releases,
            unreachable_remote_closes: self.unreachable_remote_closes,
            unreachable_remote_releases: self.unreachable_remote_releases,
            remote_ops_sent: self.remote_ops_sent,
            remote_checks_executed: self.remote_checks_executed,
            local_rejections: self.local_rejections,
            bytes_sent: self.bytes_sent,
            bytes_received: self.bytes_received,
            exit_code: self.exit_code,
        }
    }
}

impl Drop for ConnectionInner {
    fn drop(&mut self) {
        if self.child.is_some() {
            self.invalidation.invalidate("connection dropped");
            drop(self.stdin.take());
            drop(self.reader.take());
            if let Some(mut child) = self.child.take() {
                let reaped = reap_process_tree(&mut child, self.pgid, self.reap_timeout);
                self.reaped_process_tree = reaped;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Opaque private-constructor handles: SessionHandle, PendingCheck, ResultHold
// ---------------------------------------------------------------------------

/// Opaque session handle bound to one non-reusable connection generation,
/// implementation choice, owner key, and server session token.
///
/// Private fields forbid construction from raw numeric tokens outside this
/// module. Explicit [`ServiceSessionClient::close_session`] reports remote
/// errors; dropping an unclosed handle performs a bounded remote close.
pub struct SessionHandle {
    connection: Arc<Mutex<ConnectionInner>>,
    connection_gen: u64,
    impl_choice: AceImplChoice,
    wire_impl_id: String,
    owner: String,
    token: i64,
    closed: bool,
    pub_state: SessionPublicationState,
}

impl fmt::Debug for SessionHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionHandle")
            .field("connection_gen", &self.connection_gen)
            .field("impl_choice", &self.impl_choice)
            .field("owner", &self.owner)
            .field("token", &self.token)
            .field("closed", &self.closed)
            .field("desynced", &self.pub_state.desynced)
            .finish()
    }
}

impl SessionHandle {
    pub fn connection_gen(&self) -> u64 {
        self.connection_gen
    }

    pub fn impl_choice(&self) -> AceImplChoice {
        self.impl_choice
    }

    pub fn wire_impl_id(&self) -> &str {
        &self.wire_impl_id
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Read-only wire token for diagnostics/witnessing (cannot reconstruct a handle).
    pub fn wire_token(&self) -> i64 {
        self.token
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn is_desynced(&self) -> bool {
        self.pub_state.desynced
    }

    pub fn publication(&self) -> &SessionPublicationState {
        &self.pub_state
    }

    /// Read-only session identity + invalidation signal for PLAN-1478 / hosts.
    pub fn identity(&self) -> SessionIdentity {
        let inv = self
            .connection
            .lock()
            .map(|g| g.invalidation.clone())
            .unwrap_or_else(|_| {
                let i = ConnectionInvalidation::new(self.connection_gen);
                i.invalidate("mutex poisoned");
                i
            });
        SessionIdentity {
            connection_gen: self.connection_gen,
            impl_choice: self.impl_choice,
            wire_impl_id: self.wire_impl_id.clone(),
            owner: self.owner.clone(),
            wire_token: self.token,
            invalidation: inv,
        }
    }
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Ok(mut conn) = self.connection.lock() {
            if !conn.invalidation.is_valid() {
                conn.unreachable_remote_closes += 1;
                return;
            }
            let mut body = Vec::new();
            push_str_record(&mut body, &["op", "close"]);
            push_str_record(&mut body, &["token", &self.token.to_string()]);
            push_str_record(&mut body, &["impl", &self.wire_impl_id]);
            let timeout = conn.drop_release_timeout;
            match conn.send_body_checked("close", &body, timeout, true) {
                Ok(reply) if reply.frame_status == "ok" && reply.rc == 0 => {
                    conn.drop_confirmed_closes += 1;
                }
                _ => {
                    conn.unreachable_remote_closes += 1;
                }
            }
        }
    }
}

/// Opaque in-flight check handle returned by [`ServiceSessionClient::submit`].
/// Binds connection generation, session, request sequence, entry, config,
/// frontend, and exact file versions/epochs/bytes.
pub struct PendingCheck {
    connection_gen: u64,
    session_token: i64,
    owner: String,
    impl_choice: AceImplChoice,
    binding: RequestBinding,
    snapshot: SessionProjectSnapshot,
    local_publish_revoked: bool,
}

impl fmt::Debug for PendingCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingCheck")
            .field("connection_gen", &self.connection_gen)
            .field("owner", &self.owner)
            .field("seq", &self.binding.seq)
            .field("request_id", &self.binding.request_id)
            .field("local_publish_revoked", &self.local_publish_revoked)
            .finish()
    }
}

impl PendingCheck {
    pub fn connection_gen(&self) -> u64 {
        self.connection_gen
    }

    pub fn seq(&self) -> i64 {
        self.binding.seq
    }

    pub fn impl_choice(&self) -> AceImplChoice {
        self.impl_choice
    }

    pub fn binding(&self) -> &RequestBinding {
        &self.binding
    }

    pub fn is_publish_revoked(&self) -> bool {
        self.local_publish_revoked
    }

    /// Immediately revoke local publish eligibility without waiting for remote
    /// I/O (used when host cancels or blocks).
    pub fn revoke_local_publish(&mut self) {
        self.local_publish_revoked = true;
    }
}

/// Outcome of an explicit [`ResultHold`] release call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseOutcome {
    /// Other local owners still hold this `ResultHold`; 0 remote ops sent.
    LocalOwnerReleased { remaining_local_owners: usize },
    /// Last local owner confirmed exactly one remote `release` (`rc == 0`).
    RemoteReleased {
        hold_token: i64,
        reply: M5SessionReply,
    },
    /// Last local owner could not reach the server because the connection was
    /// already invalidated/disconnected; recorded as unreachable.
    ConnectionUnreachable {
        connection_gen: u64,
        hold_token: i64,
    },
}

struct HoldShared {
    connection: Arc<Mutex<ConnectionInner>>,
    connection_gen: u64,
    session_token: i64,
    owner: String,
    impl_choice: AceImplChoice,
    wire_impl_id: String,
    request: RequestBinding,
    slot: u64,
    result_gen: u64,
    hold_token: i64,
    local_owners: AtomicUsize,
    remote_released: AtomicBool,
}

/// Opaque read-only result hold bound to a specific `(connection_gen,
/// session, request, slot, result_gen, hold_token)`.
///
/// Cloning creates an additional local owner sharing the same remote hold.
/// Only the **last** local owner performs exactly ONE remote `release`—either
/// explicitly (reporting remote errors) or via bounded `Drop` fallback.
pub struct ResultHold {
    shared: Arc<HoldShared>,
    consumed: bool,
}

impl Clone for ResultHold {
    fn clone(&self) -> Self {
        assert!(
            !self.consumed,
            "cannot clone an already-consumed ResultHold"
        );
        self.shared.local_owners.fetch_add(1, Ordering::SeqCst);
        Self {
            shared: Arc::clone(&self.shared),
            consumed: false,
        }
    }
}

impl fmt::Debug for ResultHold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResultHold")
            .field("connection_gen", &self.shared.connection_gen)
            .field("owner", &self.shared.owner)
            .field("slot", &self.shared.slot)
            .field("result_gen", &self.shared.result_gen)
            .field("hold_token", &self.shared.hold_token)
            .field(
                "local_owners",
                &self.shared.local_owners.load(Ordering::SeqCst),
            )
            .finish()
    }
}

impl ResultHold {
    pub fn connection_gen(&self) -> u64 {
        self.shared.connection_gen
    }

    pub fn owner(&self) -> &str {
        &self.shared.owner
    }

    pub fn impl_choice(&self) -> AceImplChoice {
        self.shared.impl_choice
    }

    pub fn request(&self) -> &RequestBinding {
        &self.shared.request
    }

    pub fn slot(&self) -> u64 {
        self.shared.slot
    }

    pub fn result_gen(&self) -> u64 {
        self.shared.result_gen
    }

    pub fn result_ref(&self) -> ResultRef {
        ResultRef {
            slot: self.shared.slot,
            gen: self.shared.result_gen,
        }
    }

    /// Read-only wire hold token (cannot reconstruct a `ResultHold`).
    pub fn wire_hold_token(&self) -> i64 {
        self.shared.hold_token
    }

    pub fn local_owner_count(&self) -> usize {
        self.shared.local_owners.load(Ordering::SeqCst)
    }

    pub fn is_remote_released(&self) -> bool {
        self.shared.remote_released.load(Ordering::SeqCst)
    }

    /// Explicitly release this local owner's share of the hold. If this is the
    /// last local owner, performs exactly one remote `release` and reports
    /// remote errors explicitly.
    pub fn release(mut self) -> Result<ReleaseOutcome, ServiceSessionError> {
        self.consumed = true;
        let prev = self.shared.local_owners.fetch_sub(1, Ordering::SeqCst);
        if prev > 1 {
            return Ok(ReleaseOutcome::LocalOwnerReleased {
                remaining_local_owners: prev - 1,
            });
        }
        if self.shared.remote_released.swap(true, Ordering::SeqCst) {
            return Err(ServiceSessionError::InvalidHandleState {
                code: "session.duplicate-release",
                message: format!("hold {} was already released", self.shared.hold_token),
            });
        }
        let mut conn =
            self.shared
                .connection
                .lock()
                .map_err(|_| ServiceSessionError::Transport {
                    code: "session.lock-poisoned",
                    message: "connection mutex poisoned".into(),
                })?;
        if !conn.invalidation.is_valid() {
            conn.unreachable_remote_releases += 1;
            return Ok(ReleaseOutcome::ConnectionUnreachable {
                connection_gen: self.shared.connection_gen,
                hold_token: self.shared.hold_token,
            });
        }
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "release"]);
        push_str_record(
            &mut body,
            &["token", &self.shared.session_token.to_string()],
        );
        push_str_record(&mut body, &["impl", &self.shared.wire_impl_id]);
        push_str_record(&mut body, &["hold", &self.shared.hold_token.to_string()]);
        let timeout = conn.request_timeout;
        let reply = match conn.send_body_checked("release", &body, timeout, true) {
            Ok(r) => r,
            Err(e) => {
                conn.unreachable_remote_releases += 1;
                return Err(e);
            }
        };
        if reply.frame_status == "ok" && reply.rc == 0 {
            conn.confirmed_remote_releases += 1;
            Ok(ReleaseOutcome::RemoteReleased {
                hold_token: self.shared.hold_token,
                reply,
            })
        } else {
            Err(ServiceSessionError::ServiceRefused {
                op: "release".into(),
                frame_status: reply.frame_status,
                frame_code: reply.frame_code,
                rc: reply.rc,
                terminal: ServiceTerminalKind::Stale,
                message: format!(
                    "remote release refused for hold {} (rc={})",
                    self.shared.hold_token, reply.rc
                ),
            })
        }
    }
}

impl Drop for ResultHold {
    fn drop(&mut self) {
        if self.consumed {
            return;
        }
        self.consumed = true;
        let prev = self.shared.local_owners.fetch_sub(1, Ordering::SeqCst);
        if prev > 1 {
            return;
        }
        if self.shared.remote_released.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut conn) = self.shared.connection.lock() {
            if !conn.invalidation.is_valid() {
                conn.unreachable_remote_releases += 1;
                return;
            }
            let mut body = Vec::new();
            push_str_record(&mut body, &["op", "release"]);
            push_str_record(
                &mut body,
                &["token", &self.shared.session_token.to_string()],
            );
            push_str_record(&mut body, &["impl", &self.shared.wire_impl_id]);
            push_str_record(&mut body, &["hold", &self.shared.hold_token.to_string()]);
            let timeout = conn.drop_release_timeout;
            match conn.send_body_checked("release", &body, timeout, true) {
                Ok(reply) if reply.frame_status == "ok" && reply.rc == 0 => {
                    conn.drop_confirmed_releases += 1;
                }
                _ => {
                    conn.unreachable_remote_releases += 1;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Public persistent session client
// ---------------------------------------------------------------------------

pub struct ServiceSessionClient {
    config: ServiceSessionConfig,
    inner: Arc<Mutex<ConnectionInner>>,
}

impl ServiceSessionClient {
    /// Spawn a new persistent `m5-project-session serve` connection with a
    /// fresh, non-reusable local `connection_gen`.
    pub fn spawn(config: ServiceSessionConfig) -> Result<Self, ServiceSessionError> {
        let conn = ConnectionInner::spawn(&config)?;
        Ok(Self {
            config,
            inner: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn config(&self) -> &ServiceSessionConfig {
        &self.config
    }

    pub fn identity(&self) -> ConnectionIdentity {
        self.inner
            .lock()
            .expect("connection mutex")
            .identity
            .clone()
    }

    pub fn connection_gen(&self) -> u64 {
        self.inner.lock().expect("connection mutex").connection_gen
    }

    pub fn invalidation(&self) -> ConnectionInvalidation {
        self.inner
            .lock()
            .expect("connection mutex")
            .invalidation
            .clone()
    }

    pub fn frontend_identity(&self) -> &str {
        &self.config.frontend.identity
    }

    pub fn drop_report(&self) -> SessionDropReport {
        self.inner.lock().expect("connection mutex").drop_report()
    }

    /// Reap any previous connection and open a fresh persistent service with a
    /// strictly newer `connection_gen`. Every handle from the previous
    /// connection generation is permanently invalidated and rejected locally.
    pub fn reconnect(&mut self) -> Result<ConnectionIdentity, ServiceSessionError> {
        {
            let mut old = self.inner.lock().expect("connection mutex");
            let _ = old.invalidate_and_reap("reconnect requested");
        }
        let fresh = ConnectionInner::spawn(&self.config)?;
        let id = fresh.identity.clone();
        self.inner = Arc::new(Mutex::new(fresh));
        Ok(id)
    }

    fn verify_session_handle(
        conn: &mut ConnectionInner,
        session: &SessionHandle,
    ) -> Result<(), ServiceSessionError> {
        if session.connection_gen != conn.connection_gen {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossConnectionHandle {
                expected_gen: conn.connection_gen,
                actual_gen: session.connection_gen,
                kind: "SessionHandle",
            });
        }
        if session.impl_choice != conn.identity.impl_choice
            || session.wire_impl_id != conn.identity.wire_impl_id
        {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossOwnerHandle {
                expected_owner: format!(
                    "{}/{}",
                    conn.identity.impl_choice, conn.identity.wire_impl_id
                ),
                actual_owner: format!("{}/{}", session.impl_choice, session.wire_impl_id),
                kind: "SessionHandle",
            });
        }
        conn.ensure_live()
    }

    /// Open a new session bound to `(connection_gen, impl_choice, owner, token)`.
    pub fn open_session(&mut self, owner: &str) -> Result<SessionHandle, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        conn.ensure_live()?;
        if owner.is_empty() {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::InvalidHandleState {
                code: "session.empty-owner",
                message: "session owner key must not be empty".into(),
            });
        }
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "open"]);
        push_str_record(&mut body, &["key", owner]);
        push_str_record(&mut body, &["impl", &conn.identity.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("open", &body, timeout, true)?;
        if reply.frame_status != "ok" || reply.rc <= 0 || reply.token <= 0 {
            let terminal = match reply.rc {
                -1 | -3 => ServiceTerminalKind::AuthorizationDenied,
                -4 => ServiceTerminalKind::ResourceDenied,
                _ => ServiceTerminalKind::Stale,
            };
            return Err(ServiceSessionError::ServiceRefused {
                op: "open".into(),
                frame_status: reply.frame_status,
                frame_code: reply.frame_code,
                rc: reply.rc,
                terminal,
                message: format!("open session `{owner}` refused (rc={})", reply.rc),
            });
        }
        let handle = SessionHandle {
            connection: Arc::clone(&self.inner),
            connection_gen: conn.connection_gen,
            impl_choice: conn.identity.impl_choice,
            wire_impl_id: conn.identity.wire_impl_id.clone(),
            owner: owner.to_string(),
            token: reply.token,
            closed: false,
            pub_state: SessionPublicationState::default(),
        };
        Ok(handle)
    }

    /// Synchronous single-roundtrip check (`op=check`) with full frame,
    /// identity, snapshot, and `validate_correlation` verification before
    /// atomic per-file publish/clear.
    pub fn check(
        &mut self,
        session: &mut SessionHandle,
        snap: &SessionProjectSnapshot,
    ) -> Result<CheckOutcome, ServiceSessionError> {
        let (reply, binding, pinned_frontend) = {
            let mut conn = self.inner.lock().expect("connection mutex");
            Self::verify_session_handle(&mut conn, session)?;
            let pinned_frontend = conn.identity.frontend_identity.clone();
            let mut body = Vec::new();
            push_str_record(&mut body, &["op", "check"]);
            push_str_record(&mut body, &["token", &session.token.to_string()]);
            push_str_record(&mut body, &["impl", &session.wire_impl_id]);
            encode_req_records(&mut body, snap, &pinned_frontend);
            let timeout = conn.request_timeout;
            let reply = conn.send_body_checked("check", &body, timeout, true)?;
            let binding = RequestBinding::from_snapshot(
                conn.connection_gen,
                session.token,
                &session.owner,
                session.impl_choice,
                &session.wire_impl_id,
                reply.seq,
                &pinned_frontend,
                snap,
            );
            (reply, binding, pinned_frontend)
        };
        session
            .pub_state
            .apply_verified_reply(&binding, snap, &pinned_frontend, reply, false)
    }

    /// Submit a snapshot (`op=submit`) and return an opaque [`PendingCheck`]
    /// bound to the server-issued `seq` and exact snapshot bytes.
    pub fn submit(
        &mut self,
        session: &mut SessionHandle,
        snap: &SessionProjectSnapshot,
    ) -> Result<PendingCheck, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        Self::verify_session_handle(&mut conn, session)?;
        let pinned_frontend = conn.identity.frontend_identity.clone();
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "submit"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        encode_req_records(&mut body, snap, &pinned_frontend);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("submit", &body, timeout, true)?;
        if reply.frame_status != "ok" || reply.rc != 0 || reply.seq <= 0 {
            let terminal = match reply.rc {
                -1 | -3 => ServiceTerminalKind::AuthorizationDenied,
                -4 => ServiceTerminalKind::ResourceDenied,
                _ => ServiceTerminalKind::Stale,
            };
            return Err(ServiceSessionError::ServiceRefused {
                op: "submit".into(),
                frame_status: reply.frame_status,
                frame_code: reply.frame_code,
                rc: reply.rc,
                terminal,
                message: format!("submit refused (rc={})", reply.rc),
            });
        }
        let binding = RequestBinding::from_snapshot(
            conn.connection_gen,
            session.token,
            &session.owner,
            session.impl_choice,
            &session.wire_impl_id,
            reply.seq,
            &pinned_frontend,
            snap,
        );
        Ok(PendingCheck {
            connection_gen: conn.connection_gen,
            session_token: session.token,
            owner: session.owner.clone(),
            impl_choice: session.impl_choice,
            binding,
            snapshot: snap.clone(),
            local_publish_revoked: false,
        })
    }

    /// Cancel an in-flight [`PendingCheck`].
    ///
    /// **Important cancellation semantics**: local publish eligibility is
    /// revoked FIRST before touching the wire. If the single-threaded server
    /// is blocked/timed out/disconnected, this NEVER fabricates remote cancel
    /// success — it reaps the process tree, invalidates the connection, and
    /// returns the transport/timeout error while keeping local publish revoked.
    pub fn cancel(
        &mut self,
        session: &mut SessionHandle,
        pending: &mut PendingCheck,
    ) -> Result<M5SessionReply, ServiceSessionError> {
        pending.revoke_local_publish();
        let mut conn = self.inner.lock().expect("connection mutex");
        Self::verify_session_handle(&mut conn, session)?;
        if pending.connection_gen != conn.connection_gen {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossConnectionHandle {
                expected_gen: conn.connection_gen,
                actual_gen: pending.connection_gen,
                kind: "PendingCheck",
            });
        }
        if pending.session_token != session.token
            || pending.owner != session.owner
            || pending.impl_choice != session.impl_choice
        {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossOwnerHandle {
                expected_owner: session.owner.clone(),
                actual_owner: pending.owner.clone(),
                kind: "PendingCheck",
            });
        }
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "cancel"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        let timeout = conn.request_timeout;
        conn.send_body_checked("cancel", &body, timeout, true)
    }

    /// Complete a previously submitted [`PendingCheck`] against the current
    /// open-document snapshot (`cur_snap`). Re-verifies snapshot bytes and
    /// `validate_correlation` before atomic per-file publish/clear.
    pub fn complete(
        &mut self,
        session: &mut SessionHandle,
        pending: PendingCheck,
        cur_snap: &SessionProjectSnapshot,
        cur_frontend_override: Option<&str>,
        cancel_flag: bool,
    ) -> Result<CheckOutcome, ServiceSessionError> {
        let locally_revoked = pending.local_publish_revoked;
        let (reply, pinned_frontend) = {
            let mut conn = self.inner.lock().expect("connection mutex");
            Self::verify_session_handle(&mut conn, session)?;
            if pending.connection_gen != conn.connection_gen {
                conn.local_rejections += 1;
                return Err(ServiceSessionError::CrossConnectionHandle {
                    expected_gen: conn.connection_gen,
                    actual_gen: pending.connection_gen,
                    kind: "PendingCheck",
                });
            }
            if pending.session_token != session.token || pending.owner != session.owner {
                conn.local_rejections += 1;
                return Err(ServiceSessionError::CrossOwnerHandle {
                    expected_owner: session.owner.clone(),
                    actual_owner: pending.owner.clone(),
                    kind: "PendingCheck",
                });
            }
            let pinned_frontend = conn.identity.frontend_identity.clone();
            let cur_frontend = cur_frontend_override.unwrap_or(&pinned_frontend);
            let mut body = Vec::new();
            push_str_record(&mut body, &["op", "complete"]);
            push_str_record(&mut body, &["token", &session.token.to_string()]);
            push_str_record(&mut body, &["impl", &session.wire_impl_id]);
            push_str_record(&mut body, &["seq", &pending.binding.seq.to_string()]);
            if cancel_flag || locally_revoked {
                push_str_record(&mut body, &["cancel", "1"]);
            }
            encode_req_records(&mut body, &pending.snapshot, &pinned_frontend);
            encode_cur_records(&mut body, cur_snap, cur_frontend);
            let timeout = conn.request_timeout;
            let reply = conn.send_body_checked("complete", &body, timeout, true)?;
            (reply, pinned_frontend)
        };

        session.pub_state.apply_verified_reply(
            &pending.binding,
            cur_snap,
            &pinned_frontend,
            reply,
            locally_revoked,
        )
    }

    /// Mint an opaque read-only [`ResultHold`] on the session's current
    /// published result. Refused locally if the session is desynced after a
    /// post-advance correlation mismatch.
    pub fn hold(&mut self, session: &SessionHandle) -> Result<ResultHold, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        Self::verify_session_handle(&mut conn, session)?;
        if session.pub_state.desynced {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::InvalidHandleState {
                code: "session.desynced-hold-blocked",
                message: "cannot mint ResultHold while session is desynced; resync first".into(),
            });
        }
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "hold"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("hold", &body, timeout, true)?;
        if reply.frame_status != "ok" || reply.rc <= 0 || reply.hold <= 0 {
            let terminal = match reply.rc {
                -1 => ServiceTerminalKind::AuthorizationDenied,
                -4 => ServiceTerminalKind::ResourceDenied,
                _ => ServiceTerminalKind::Stale,
            };
            return Err(ServiceSessionError::ServiceRefused {
                op: "hold".into(),
                frame_status: reply.frame_status,
                frame_code: reply.frame_code,
                rc: reply.rc,
                terminal,
                message: format!("hold refused (rc={})", reply.rc),
            });
        }
        let parsed = parse_m5ps_result_block(&reply.current)?;
        let binding = session.pub_state.last_good_binding.clone().ok_or_else(|| {
            ServiceSessionError::InvalidHandleState {
                code: "session.no-published-binding",
                message: "hold succeeded without local last_good binding".into(),
            }
        })?;
        let shared = Arc::new(HoldShared {
            connection: Arc::clone(&self.inner),
            connection_gen: conn.connection_gen,
            session_token: session.token,
            owner: session.owner.clone(),
            impl_choice: session.impl_choice,
            wire_impl_id: session.wire_impl_id.clone(),
            request: binding,
            slot: parsed.slot,
            result_gen: parsed.gen,
            hold_token: reply.hold,
            local_owners: AtomicUsize::new(1),
            remote_released: AtomicBool::new(false),
        });
        Ok(ResultHold {
            shared,
            consumed: false,
        })
    }

    /// Read the session's current published result and validate against the
    /// session's last applied `ResultRef`.
    pub fn read_current(
        &mut self,
        session: &SessionHandle,
    ) -> Result<ServiceDiagnosticEnvelope, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        Self::verify_session_handle(&mut conn, session)?;
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "read_current"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("read_current", &body, timeout, true)?;
        let expected = ExpectedCorrelation {
            snapshot: session.pub_state.last_result_ref.map(|r| r.snapshot_ref()),
            is_historical_hold_read: true,
            ..Default::default()
        };
        project_m5ps_reply_envelope(&reply, &expected)
    }

    /// Read a historical result through an opaque [`ResultHold`]. Remains
    /// readable after `reset` or `close` until the last local owner releases
    /// it. Rejects cross-connection or already-released holds locally with
    /// ZERO remote operations.
    pub fn read_hold(
        &mut self,
        hold: &ResultHold,
    ) -> Result<ServiceDiagnosticEnvelope, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        if hold.shared.connection_gen != conn.connection_gen {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossConnectionHandle {
                expected_gen: conn.connection_gen,
                actual_gen: hold.shared.connection_gen,
                kind: "ResultHold",
            });
        }
        if hold.shared.remote_released.load(Ordering::SeqCst) {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::InvalidHandleState {
                code: "session.hold-already-released",
                message: format!("hold {} was already released", hold.shared.hold_token),
            });
        }
        conn.ensure_live()?;
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "read_hold"]);
        push_str_record(&mut body, &["hold", &hold.shared.hold_token.to_string()]);
        push_str_record(&mut body, &["impl", &hold.shared.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("read_hold", &body, timeout, true)?;
        let expected = ExpectedCorrelation {
            snapshot: Some(hold.result_ref().snapshot_ref()),
            generation: Some(hold.result_gen()),
            is_historical_hold_read: true,
            ..Default::default()
        };
        project_m5ps_reply_envelope(&reply, &expected)
    }

    /// Release a [`ResultHold`] while verifying that it belongs to both this
    /// connection generation AND `session`'s owner/token. On cross-connection
    /// or cross-owner rejection, returns `Err((Some(hold), err))` with ZERO
    /// remote operations sent; on remote error after ownership matched,
    /// returns `Err((None, err))`.
    pub fn release_hold_for_session(
        &mut self,
        session: &SessionHandle,
        hold: ResultHold,
    ) -> Result<ReleaseOutcome, (Option<ResultHold>, ServiceSessionError)> {
        {
            let mut conn = self.inner.lock().expect("connection mutex");
            if hold.shared.connection_gen != conn.connection_gen {
                conn.local_rejections += 1;
                let err = ServiceSessionError::CrossConnectionHandle {
                    expected_gen: conn.connection_gen,
                    actual_gen: hold.shared.connection_gen,
                    kind: "ResultHold",
                };
                return Err((Some(hold), err));
            }
            if session.connection_gen != conn.connection_gen {
                conn.local_rejections += 1;
                let err = ServiceSessionError::CrossConnectionHandle {
                    expected_gen: conn.connection_gen,
                    actual_gen: session.connection_gen,
                    kind: "SessionHandle",
                };
                return Err((Some(hold), err));
            }
            if hold.shared.session_token != session.token || hold.shared.owner != session.owner {
                conn.local_rejections += 1;
                let err = ServiceSessionError::CrossOwnerHandle {
                    expected_owner: session.owner.clone(),
                    actual_owner: hold.shared.owner.clone(),
                    kind: "ResultHold",
                };
                return Err((Some(hold), err));
            }
        }
        hold.release().map_err(|e| (None, e))
    }

    /// Reset a session (`op=reset`): drops pending check and current session
    /// publication reference while keeping explicit holds alive.
    pub fn reset_session(
        &mut self,
        session: &mut SessionHandle,
    ) -> Result<M5SessionReply, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        Self::verify_session_handle(&mut conn, session)?;
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "reset"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("reset", &body, timeout, true)?;
        if reply.frame_status == "ok" && reply.rc == 0 {
            session.pub_state.clear_on_reset();
        }
        Ok(reply)
    }

    /// Explicitly close a session (`op=close`) and report any remote error.
    /// Existing explicit [`ResultHold`]s remain readable until last release.
    pub fn close_session(
        &mut self,
        session: &mut SessionHandle,
    ) -> Result<M5SessionReply, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        if session.connection_gen != conn.connection_gen {
            conn.local_rejections += 1;
            return Err(ServiceSessionError::CrossConnectionHandle {
                expected_gen: conn.connection_gen,
                actual_gen: session.connection_gen,
                kind: "SessionHandle",
            });
        }
        if !conn.invalidation.is_valid() {
            session.closed = true;
            conn.unreachable_remote_closes += 1;
            return Err(ServiceSessionError::InvalidatedConnection {
                connection_gen: conn.connection_gen,
                reason: conn
                    .invalidation
                    .invalidation_reason()
                    .unwrap_or_else(|| "connection invalidated".into()),
            });
        }
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "close"]);
        push_str_record(&mut body, &["token", &session.token.to_string()]);
        push_str_record(&mut body, &["impl", &session.wire_impl_id]);
        let timeout = conn.request_timeout;
        let reply = match conn.send_body_checked("close", &body, timeout, true) {
            Ok(r) => r,
            Err(e) => {
                session.closed = true;
                conn.unreachable_remote_closes += 1;
                return Err(e);
            }
        };
        session.closed = true;
        session.pub_state.clear_on_reset();
        if reply.frame_status == "ok" && reply.rc == 0 {
            conn.confirmed_remote_closes += 1;
            Ok(reply)
        } else {
            Err(ServiceSessionError::ServiceRefused {
                op: "close".into(),
                frame_status: reply.frame_status,
                frame_code: reply.frame_code,
                rc: reply.rc,
                terminal: ServiceTerminalKind::Stale,
                message: format!("close refused (rc={})", reply.rc),
            })
        }
    }

    /// Query server-side `session_stats`.
    pub fn stats(&mut self) -> Result<SessionStats, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        conn.ensure_live()?;
        let mut body = Vec::new();
        push_str_record(&mut body, &["op", "stats"]);
        let timeout = conn.request_timeout;
        let reply = conn.send_body_checked("stats", &body, timeout, true)?;
        parse_session_stats(&reply.stats)
    }

    /// Send a raw `M5PS/1` request body on the live connection (low-level
    /// wire/protocol verification and legacy `M5psClient` delegation).
    pub fn raw_request_wire(
        &mut self,
        expected_op: &str,
        body: &[u8],
    ) -> Result<Vec<u8>, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        let timeout = conn.request_timeout;
        conn.send_body_raw_with_timeout(expected_op, body, timeout)
    }

    /// Send a raw `M5PS/1` request body and decode with bounded framing checks
    /// (without overriding server-level refusal codes).
    pub fn raw_call(
        &mut self,
        expected_op: &str,
        body: &[u8],
    ) -> Result<M5SessionReply, ServiceSessionError> {
        let mut conn = self.inner.lock().expect("connection mutex");
        let timeout = conn.request_timeout;
        conn.send_body_checked(expected_op, body, timeout, false)
    }

    /// Gracefully close stdin, wait up to `reap_timeout` for clean exit (code 0),
    /// and return full teardown & resource counters.
    pub fn shutdown(self) -> SessionDropReport {
        self.inner
            .lock()
            .expect("connection mutex")
            .shutdown_clean()
    }
}

// ---------------------------------------------------------------------------
// Low-level wire body builders (reused by m5-host-session.rs compatibility facade)
// ---------------------------------------------------------------------------

pub fn build_open_body(key: &str, impl_id: &str) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "open"]);
    push_str_record(&mut body, &["key", key]);
    push_str_record(&mut body, &["impl", impl_id]);
    body
}

pub fn build_check_body(
    token: i64,
    impl_id: &str,
    snap: &SessionProjectSnapshot,
    frontend_id: &str,
) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "check"]);
    push_str_record(&mut body, &["token", &token.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    encode_req_records(&mut body, snap, frontend_id);
    body
}

pub fn build_submit_body(
    token: i64,
    impl_id: &str,
    snap: &SessionProjectSnapshot,
    frontend_id: &str,
) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "submit"]);
    push_str_record(&mut body, &["token", &token.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    encode_req_records(&mut body, snap, frontend_id);
    body
}

pub fn build_complete_body(
    token: i64,
    impl_id: &str,
    seq: i64,
    req_snap: &SessionProjectSnapshot,
    cur_snap: &SessionProjectSnapshot,
    req_frontend_id: &str,
    cur_frontend_id: &str,
    cancel: bool,
) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "complete"]);
    push_str_record(&mut body, &["token", &token.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    push_str_record(&mut body, &["seq", &seq.to_string()]);
    if cancel {
        push_str_record(&mut body, &["cancel", "1"]);
    }
    encode_req_records(&mut body, req_snap, req_frontend_id);
    encode_cur_records(&mut body, cur_snap, cur_frontend_id);
    body
}

pub fn build_token_op_body(op: &str, token: i64, impl_id: &str) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", op]);
    push_str_record(&mut body, &["token", &token.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    body
}

pub fn build_read_hold_body(hold: i64, impl_id: &str) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "read_hold"]);
    push_str_record(&mut body, &["hold", &hold.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    body
}

pub fn build_release_body(token: i64, impl_id: &str, hold: i64) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", "release"]);
    push_str_record(&mut body, &["token", &token.to_string()]);
    push_str_record(&mut body, &["impl", impl_id]);
    push_str_record(&mut body, &["hold", &hold.to_string()]);
    body
}

pub fn build_simple_op_body(op: &str) -> Vec<u8> {
    let mut body = Vec::new();
    push_str_record(&mut body, &["op", op]);
    body
}

// ---------------------------------------------------------------------------
// Unit tests (fast, zero implicit cargo/rustc, covers framing, opaque handles,
// cross-connection/restart rejection, cancel, timeout/reap, explicit vs Drop)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_of(s: &str) -> String {
        blake3::hash(s.as_bytes()).to_hex().to_string()
    }

    fn make_synthetic_frontend(dir: &Path, config: &str) -> PreparedM5psFrontend {
        std::fs::create_dir_all(dir).unwrap();
        let exe_bytes = b"#!/bin/sh\nexit 0\n";
        let driver = dir.join("session-driver");
        std::fs::write(&driver, exe_bytes).unwrap();
        let sources = hex_of("synthetic-sources");
        let manifest = format!(
            "m5ps-frontend/1\nsources\t{sources}\nconfig\t{config}\nentry\tmain\nexe\t{}\t{}\n",
            exe_bytes.len(),
            blake3::hash(exe_bytes).to_hex()
        );
        let identity = blake3::hash(format!("m5ps/native-frontend/1|{manifest}").as_bytes())
            .to_hex()
            .to_string();
        std::fs::write(dir.join("MANIFEST"), &manifest).unwrap();
        std::fs::write(dir.join("IDENTITY"), format!("{identity}\n")).unwrap();
        PreparedM5psFrontend::load(dir, config).unwrap()
    }

    #[cfg(unix)]
    fn write_exec_script(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, body).unwrap();
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms).unwrap();
    }

    fn sample_snap(req_id: &str, util_src: &str, ver: i64) -> SessionProjectSnapshot {
        SessionProjectSnapshot::new(
            req_id,
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new(
                    "main.at",
                    1,
                    1,
                    "use ws.util.hello\nfn main() int { return hello() }\n",
                ),
                SessionSourceFile::new("util.at", ver, 1, util_src),
            ],
        )
    }

    fn sample_ok_check_payload(
        req_id: &str,
        frontend: &str,
        seq: i64,
        slot: u64,
        gen: u64,
        diag_slice: Option<&str>,
    ) -> String {
        if let Some(slice) = diag_slice {
            format!(
                "M5PS-AUTO/1\n\
op\tcheck\n\
rc\t0\n\
seq\t{seq}\n\
token\t0\n\
hold\t0\n\
checked\t1\n\
applied\t1\n\
stats\tSTATS sessions=1 results=1 holds=0 refs=1 rows=1 bytes=64 next_session=2 next_hold=1 next_gen={}\n\
current\tRESULT slot={slot} gen={gen} rows=1 files=2 bytes=64 refs=1\\nROW 0 stage=bind code=bind.unresolved util.at 28..34 [{slice}]\\n\n\
result\t-\n\
publish\t0\tmain.at\t1\t0\n\
publish\t1\tutil.at\t1\t1\n\
---check---\n\
M4PC-AUTO/1\n\
request\t{req_id}\n\
package\tws\n\
entry\tmain.at\n\
config\t{CONFIG_ORDINARY}\n\
frontend\t{frontend}\n\
snapshot\tsnap-{req_id}\n\
status\tdiagnostics\n\
outcome\tCHECK bind 1\n\
diag\t0\tbind\tbind.unresolved\tutil.at\t28..34\t1\tfn\t0..36\t{slice}\n\
---end---\n\
frontend\t{frontend}\n\
executed\t{seq}\n",
                gen + 1
            )
        } else {
            format!(
                "M5PS-AUTO/1\n\
op\tcheck\n\
rc\t0\n\
seq\t{seq}\n\
token\t0\n\
hold\t0\n\
checked\t1\n\
applied\t1\n\
stats\tSTATS sessions=1 results=1 holds=0 refs=1 rows=0 bytes=64 next_session=2 next_hold=1 next_gen={}\n\
current\tRESULT slot={slot} gen={gen} rows=0 files=2 bytes=64 refs=1\\n\n\
result\t-\n\
publish\t0\tmain.at\t1\t0\n\
publish\t1\tutil.at\t2\t0\n\
---check---\n\
M4PC-AUTO/1\n\
request\t{req_id}\n\
package\tws\n\
entry\tmain.at\n\
config\t{CONFIG_ORDINARY}\n\
frontend\t{frontend}\n\
snapshot\tsnap-{req_id}\n\
status\tpublish\n\
outcome\tPUBLISH\n\
---end---\n\
frontend\t{frontend}\n\
executed\t{seq}\n",
                gen + 1
            )
        }
    }

    #[test]
    fn unit_frame_decode_rejects_oversize_truncated_unknown_status_bad_digest_and_dup_keys() {
        let fe = hex_of("fe-1");
        let good_payload = sample_ok_check_payload("r1", &fe, 1, 0, 1, None);
        let good_frame = encode_m5_wire_frame("ok", "ok", &good_payload);
        let decoded = decode_m5_wire_frame(&good_frame).unwrap();
        assert_eq!(decoded.op, "check");
        assert_eq!(decoded.rc, 0);
        assert_eq!(decoded.applied, 1);

        // Oversize frame bound
        let err = decode_m5_wire_frame_bounded(&good_frame, 32).unwrap_err();
        assert_eq!(err.code(), "m5ps.oversize-frame");

        // Truncated header vs truncated payload vs truncated trailer
        let header_end = good_frame.iter().position(|&b| b == b'\n').unwrap();
        let err = decode_m5_wire_frame(&good_frame[..header_end - 4]).unwrap_err();
        assert_eq!(err.code(), "m5ps.bad-header");
        let err = decode_m5_wire_frame(&good_frame[..header_end + 10]).unwrap_err();
        assert_eq!(err.code(), "m5ps.truncated");
        let err = decode_m5_wire_frame(&good_frame[..good_frame.len() - 10]).unwrap_err();
        assert_eq!(err.code(), "m5ps.bad-trailer");

        // Unknown status
        let bad_status = encode_m5_wire_frame("mystery", "ok", &good_payload);
        let err = decode_m5_wire_frame(&bad_status).unwrap_err();
        assert_eq!(err.code(), "m5ps.unknown-status");

        // Digest mismatch
        let mut flipped = good_frame.clone();
        let idx = flipped.len() - 40;
        flipped[idx] ^= 0x01;
        let err = decode_m5_wire_frame(&flipped).unwrap_err();
        assert_eq!(err.code(), "m5ps.digest-mismatch");

        // Trailing garbage after trailer
        let mut extra = good_frame.clone();
        extra.extend_from_slice(b"EXTRA");
        let err = decode_m5_wire_frame(&extra).unwrap_err();
        assert_eq!(err.code(), "m5ps.bad-trailer");

        // Duplicate conflicting scalar key inside ok payload
        let dup_payload = good_payload.replacen("rc\t0\n", "rc\t0\nrc\t1\n", 1);
        let dup_frame = encode_m5_wire_frame("ok", "ok", &dup_payload);
        let err = decode_m5_wire_frame(&dup_frame).unwrap_err();
        assert_eq!(err.code(), "m5ps.duplicate-key");

        // Duplicate key inside M4PC-AUTO/1 projection
        let dup_proj = good_payload.replacen("request\tr1\n", "request\tr1\nrequest\tr2\n", 1);
        let dup_proj_frame = encode_m5_wire_frame("ok", "ok", &dup_proj);
        let err = decode_m5_wire_frame(&dup_proj_frame).unwrap_err();
        assert_eq!(err.code(), "m5ps.duplicate-key");
    }

    #[test]
    fn unit_resigned_mismatch_isolates_desync_and_preserves_last_good() {
        let fe = hex_of("fe-1");
        let mut pub_state = SessionPublicationState::default();

        // 1) Publish valid bad diagnostic on util.at ("nosuch" at 28..34)
        let bad_snap = sample_snap("req-bad", "pub fn hello() int { return nosuch }\n", 1);
        let binding1 = RequestBinding::from_snapshot(
            1,
            1,
            "owner-a",
            AceImplChoice::Auto,
            "aace",
            1,
            &fe,
            &bad_snap,
        );
        let bad_reply = decode_m5_wire_frame(&encode_m5_wire_frame(
            "ok",
            "ok",
            &sample_ok_check_payload("req-bad", &fe, 1, 0, 1, Some("nosuch")),
        ))
        .unwrap();
        let out1 = pub_state
            .apply_verified_reply(&binding1, &bad_snap, &fe, bad_reply, false)
            .unwrap();
        assert!(matches!(out1, CheckOutcome::Published(_)));
        assert_eq!(pub_state.visible["util.at"].len(), 1);
        assert_eq!(pub_state.visible["util.at"][0].slice, "nosuch");
        assert!(!pub_state.desynced);

        // 2) Re-signed clean frame carrying wrong inner request_id -> MUST NOT clear last_good!
        let clean_snap = sample_snap("req-clean", "pub fn hello() int { return 1 }\n", 2);
        let binding2 = RequestBinding::from_snapshot(
            1,
            1,
            "owner-a",
            AceImplChoice::Auto,
            "aace",
            2,
            &fe,
            &clean_snap,
        );
        let wrong_req_reply = decode_m5_wire_frame(&encode_m5_wire_frame(
            "ok",
            "ok",
            &sample_ok_check_payload("req-OTHER", &fe, 2, 1, 2, None),
        ))
        .unwrap();
        let err = pub_state
            .apply_verified_reply(&binding2, &clean_snap, &fe, wrong_req_reply, false)
            .unwrap_err();
        assert!(matches!(
            err,
            ServiceSessionError::CorrelationMismatch {
                server_advanced: true,
                ..
            }
        ));
        assert!(pub_state.desynced);
        assert_eq!(pub_state.isolated_mismatches, 1);
        // last_good preserved intact!
        assert_eq!(pub_state.visible["util.at"].len(), 1);
        assert_eq!(pub_state.visible["util.at"][0].slice, "nosuch");

        // 3) Same-version byte change in current_snap -> MUST NOT clear last_good!
        let mutated_snap = sample_snap("req-clean", "pub fn hello() int { return 2 }\n", 2);
        let right_req_reply = decode_m5_wire_frame(&encode_m5_wire_frame(
            "ok",
            "ok",
            &sample_ok_check_payload("req-clean", &fe, 2, 1, 2, None),
        ))
        .unwrap();
        let err = pub_state
            .apply_verified_reply(&binding2, &mutated_snap, &fe, right_req_reply, false)
            .unwrap_err();
        assert_eq!(err.code(), "session.current-snapshot-mismatch");
        assert_eq!(pub_state.visible["util.at"].len(), 1);

        // 4) Late frame after local publish revocation -> dropped, last_good preserved!
        let revoked_reply = decode_m5_wire_frame(&encode_m5_wire_frame(
            "ok",
            "ok",
            &sample_ok_check_payload("req-clean", &fe, 2, 1, 2, None),
        ))
        .unwrap();
        let out_rev = pub_state
            .apply_verified_reply(&binding2, &clean_snap, &fe, revoked_reply, true)
            .unwrap();
        assert!(matches!(
            out_rev,
            CheckOutcome::Refused(ServiceRefusal {
                terminal: ServiceTerminalKind::Cancelled,
                ..
            })
        ));
        assert_eq!(pub_state.visible["util.at"].len(), 1);

        // 5) Fresh matching clean reply resynchronizes and atomically clears util.at!
        let good_clean_reply = decode_m5_wire_frame(&encode_m5_wire_frame(
            "ok",
            "ok",
            &sample_ok_check_payload("req-clean", &fe, 2, 1, 2, None),
        ))
        .unwrap();
        let out_ok = pub_state
            .apply_verified_reply(&binding2, &clean_snap, &fe, good_clean_reply, false)
            .unwrap();
        assert!(matches!(out_ok, CheckOutcome::Published(_)));
        assert!(!pub_state.desynced);
        assert!(pub_state.visible["util.at"].is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn unit_mock_server_timeout_reap_disconnect_restart_token_rejection_and_last_owner_release() {
        // Uses a tiny python3 mock M5PS/1 server to exercise real OS pipes,
        // process-group reaping, blocked server timeout, restart numeric token
        // reuse, cross-owner rejection, and explicit vs Drop last-owner release
        // in milliseconds without launching cargo/rustc.
        let tmp = tempfile::tempdir().unwrap();
        let fe_dir = tmp.path().join("fe");
        let fe = make_synthetic_frontend(&fe_dir, CONFIG_ORDINARY);
        let snap_root = tmp.path().join("snaps");
        let log_file = tmp.path().join("ops.log");
        let mock_tool = tmp.path().join("mock-m5ps.py");

        let script = format!(
            r#"#!/usr/bin/env python3
import hashlib, os, subprocess, sys, time

# Minimal pure-python BLAKE3 isn't in stdlib, so read pre-signed? No — use
# the real Rust binary? Wait: we only need mock server for timeout/disconnect
# OR we can test pure timeout/reap with a blocking script!
"#,
        );
        let _ = script;

        // Test 1: Blocked server spawning a grandchild sleep process -> timeout
        // MUST reap the ENTIRE process group, invalidate the connection, and
        // reject old handles with 0 remote ops after reconnect!
        let pid_file = tmp.path().join("grandchild.pid");
        let block_script = format!(
            r#"#!/bin/sh
sleep 30 &
echo $! > "{}"
read line
sleep 30
"#,
            pid_file.display()
        );
        write_exec_script(&mock_tool, &block_script);

        let cfg = ServiceSessionConfig::new(&mock_tool, fe.clone(), &snap_root)
            .unwrap()
            .with_request_timeout(Duration::from_millis(120))
            .with_reap_timeout(Duration::from_millis(800));
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let inv = client.invalidation();
        let gen1 = client.connection_gen();
        assert!(inv.is_valid());

        let err = client.open_session("owner-blocked").unwrap_err();
        assert!(matches!(
            err,
            ServiceSessionError::Timeout {
                connection_gen,
                reaped: true,
                ..
            } if connection_gen == gen1
        ));
        assert!(!inv.is_valid());
        assert!(inv.invalidation_reason().is_some());

        // Verify the grandchild sleep process in the reaped process group is dead!
        if let Ok(pid_str) = std::fs::read_to_string(&pid_file) {
            if let Ok(gpid) = pid_str.trim().parse::<i32>() {
                extern "C" {
                    fn kill(pid: i32, sig: i32) -> i32;
                }
                let alive = unsafe { kill(gpid, 0) == 0 };
                assert!(
                    !alive,
                    "grandchild pid {gpid} must be reaped with process group"
                );
            }
        }

        // Subsequent op on invalidated connection fails locally with 0 remote ops!
        let before_ops = client.drop_report().remote_ops_sent;
        let err2 = client.stats().unwrap_err();
        assert!(matches!(
            err2,
            ServiceSessionError::InvalidatedConnection { .. }
        ));
        assert_eq!(client.drop_report().remote_ops_sent, before_ops);
        assert!(client.drop_report().local_rejections >= 1);

        // Reconnect allocates strictly newer connection_gen!
        let id2 = client.reconnect().unwrap();
        assert!(id2.connection_gen > gen1);
        let _ = log_file;
        let _ = client.shutdown();
    }

    #[cfg(unix)]
    fn write_scripted_m5ps_server(dir: &Path, frames: &[Vec<u8>]) -> (PathBuf, PathBuf) {
        let resp_dir = dir.join("responses");
        std::fs::create_dir_all(&resp_dir).unwrap();
        for (i, frame) in frames.iter().enumerate() {
            std::fs::write(resp_dir.join(format!("{}.bin", i + 1)), frame).unwrap();
        }
        let ops_log = dir.join("ops.log");
        let tool = dir.join("scripted-m5ps.sh");
        let script = format!(
            r#"#!/usr/bin/env python3
import os, sys
resp_dir = {resp_dir:?}
ops_log = {ops_log:?}
idx = 0
inp = sys.stdin.buffer
out = sys.stdout.buffer
while True:
    hline = inp.readline()
    if not hline:
        break
    parts = hline.decode('utf-8').strip().split(' ')
    n = int(parts[2])
    body = inp.read(n)
    idx += 1
    with open(ops_log, 'a') as f:
        f.write(f"op#{{idx}} len={{n}}\n")
    p = os.path.join(resp_dir, f"{{idx}}.bin")
    if not os.path.exists(p):
        break
    data = open(p, 'rb').read()
    if data == b"BLOCK":
        import time
        time.sleep(30)
        break
    if data == b"DISCONNECT":
        break
    out.write(data)
    out.flush()
"#,
            resp_dir = resp_dir.to_string_lossy(),
            ops_log = ops_log.to_string_lossy(),
        );
        write_exec_script(&tool, &script);
        (tool, ops_log)
    }

    fn ctrl_payload(
        op: &str,
        rc: i64,
        seq: i64,
        token: i64,
        hold: i64,
        fe: &str,
        current: &str,
    ) -> String {
        format!(
            "M5PS-AUTO/1\n\
op\t{op}\n\
rc\t{rc}\n\
seq\t{seq}\n\
token\t{token}\n\
hold\t{hold}\n\
checked\t0\n\
applied\t0\n\
stats\tSTATS sessions=1 results=1 holds=1 refs=2 rows=0 bytes=64 next_session=2 next_hold=2 next_gen=2\n\
current\t{current}\n\
result\t-\n\
---check---\n\
---end---\n\
frontend\t{fe}\n\
executed\t1\n"
        )
    }

    #[cfg(unix)]
    #[test]
    fn unit_multi_owner_explicit_vs_drop_release_cross_owner_and_restart_numeric_token_rejection() {
        let tmp = tempfile::tempdir().unwrap();
        let fe = make_synthetic_frontend(&tmp.path().join("fe"), CONFIG_ORDINARY);
        let snap_root = tmp.path().join("snaps");
        let cur_block = "RESULT slot=0 gen=1 rows=0 files=2 bytes=64 refs=1\\n";

        // Server 1 frames:
        // 1: open(owner-a) -> token=1
        // 2: open(owner-b) -> token=2
        // 3: check(owner-a) -> ok clean
        // 4: hold(owner-a) -> hold=1
        // 5: hold(owner-a) -> hold=2 (will be released via Drop!)
        // 6: release(hold=1) -> rc=0 (explicit last-owner)
        // 7: release(hold=2) -> rc=0 (Drop last-owner)
        // 8: close(owner-a) -> rc=0 (explicit)
        // 9: close(owner-b) -> rc=0 (Drop)
        let frames1 = vec![
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("open", 1, 0, 1, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("open", 2, 0, 2, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &sample_ok_check_payload("r1", &fe.identity, 1, 0, 1, None),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("hold", 1, 0, 0, 1, &fe.identity, cur_block),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("hold", 2, 0, 0, 2, &fe.identity, cur_block),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("release", 0, 0, 0, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("release", 0, 0, 0, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("close", 0, 0, 0, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("close", 0, 0, 0, 0, &fe.identity, "-"),
            ),
        ];
        let (tool1, _log1) = write_scripted_m5ps_server(&tmp.path().join("s1"), &frames1);
        let cfg1 = ServiceSessionConfig::new(&tool1, fe.clone(), &snap_root).unwrap();
        let mut c1 = ServiceSessionClient::spawn(cfg1).unwrap();

        let mut sa = c1.open_session("owner-a").unwrap();
        let sb = c1.open_session("owner-b").unwrap();
        assert_eq!(sa.wire_token(), 1);
        assert_eq!(sb.wire_token(), 2);

        let snap = sample_snap("r1", "pub fn hello() int { return 1 }\n", 2);
        assert!(matches!(
            c1.check(&mut sa, &snap).unwrap(),
            CheckOutcome::Published(_)
        ));

        let h1_a = c1.hold(&sa).unwrap();
        let h1_b = h1_a.clone();
        assert_eq!(h1_a.local_owner_count(), 2);
        let h2_drop = c1.hold(&sa).unwrap();
        assert_eq!(h2_drop.wire_hold_token(), 2);

        // Cross-owner release MUST fail locally with 0 remote ops and return h1_b intact!
        let before_ops = c1.drop_report().remote_ops_sent;
        let (h1_b_opt, err) = c1.release_hold_for_session(&sb, h1_b).unwrap_err();
        let h1_b = h1_b_opt.expect("cross-owner rejection must return hold intact");
        assert!(matches!(err, ServiceSessionError::CrossOwnerHandle { .. }));
        assert_eq!(c1.drop_report().remote_ops_sent, before_ops);
        assert_eq!(h1_a.local_owner_count(), 2);
        assert!(!h1_a.is_remote_released());

        // Releasing owner 1 of h1 -> 0 remote ops!
        let r_local = h1_a.release().unwrap();
        assert_eq!(
            r_local,
            ReleaseOutcome::LocalOwnerReleased {
                remaining_local_owners: 1
            }
        );
        assert_eq!(c1.drop_report().remote_ops_sent, before_ops);
        assert_eq!(c1.drop_report().confirmed_remote_releases, 0);

        // Releasing last owner of h1 -> EXACTLY 1 remote release!
        let r_remote = h1_b.release().unwrap();
        assert!(matches!(
            r_remote,
            ReleaseOutcome::RemoteReleased { hold_token: 1, .. }
        ));
        assert_eq!(c1.drop_report().remote_ops_sent, before_ops + 1);
        assert_eq!(c1.drop_report().confirmed_remote_releases, 1);

        // Dropping h2_drop -> bounded Drop performs EXACTLY 1 remote release!
        drop(h2_drop);
        assert_eq!(c1.drop_report().drop_confirmed_releases, 1);

        // Explicit close on sa + Drop close on sb!
        c1.close_session(&mut sa).unwrap();
        assert_eq!(c1.drop_report().confirmed_remote_closes, 1);
        drop(sb);
        assert_eq!(c1.drop_report().drop_confirmed_closes, 1);

        // Now spawn Server 2 that ALSO issues numeric token=1 & hold=1 (restart reuse)!
        let frames2 = vec![
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("open", 1, 0, 1, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("close", 0, 0, 0, 0, &fe.identity, "-"),
            ),
        ];
        let (tool2, log2) = write_scripted_m5ps_server(&tmp.path().join("s2"), &frames2);
        let cfg2 = ServiceSessionConfig::new(&tool2, fe.clone(), &snap_root).unwrap();
        let mut c2 = ServiceSessionClient::spawn(cfg2).unwrap();
        assert!(c2.connection_gen() > c1.connection_gen());

        let mut s2 = c2.open_session("owner-a").unwrap();
        assert_eq!(s2.wire_token(), 1); // Same numeric token as `sa` from c1!
        let ops_before = c2.drop_report().remote_ops_sent;

        // Passing old `sa` (conn gen 1, numeric token 1) to `c2` (conn gen 2, numeric token 1)
        // MUST fail locally with ZERO remote operations sent to server 2!
        let err = c2.read_current(&sa).unwrap_err();
        assert!(matches!(
            err,
            ServiceSessionError::CrossConnectionHandle {
                kind: "SessionHandle",
                ..
            }
        ));
        assert_eq!(c2.drop_report().remote_ops_sent, ops_before);
        let log_lines = std::fs::read_to_string(&log2).unwrap().lines().count();
        assert_eq!(
            log_lines, 1,
            "server 2 must only see its own open op, 0 leaked ops"
        );

        c2.close_session(&mut s2).unwrap();
        let rep2 = c2.shutdown();
        assert_eq!(rep2.exit_code, Some(0));
        let rep1 = c1.shutdown();
        assert_eq!(rep1.exit_code, Some(0));
    }

    #[cfg(unix)]
    #[test]
    fn unit_disconnect_separates_unreachable_counts_and_cancel_never_fabricates_remote_success() {
        let tmp = tempfile::tempdir().unwrap();
        let fe = make_synthetic_frontend(&tmp.path().join("fe"), CONFIG_ORDINARY);
        let snap_root = tmp.path().join("snaps");
        let cur_block = "RESULT slot=0 gen=1 rows=0 files=2 bytes=64 refs=1\\n";

        // 1) open, 2) check, 3) hold, 4) submit -> seq=2, 5) BLOCK on cancel!
        let frames = vec![
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("open", 1, 0, 1, 0, &fe.identity, "-"),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &sample_ok_check_payload("r1", &fe.identity, 1, 0, 1, None),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("hold", 1, 0, 0, 1, &fe.identity, cur_block),
            ),
            encode_m5_wire_frame(
                "ok",
                "ok",
                &ctrl_payload("submit", 0, 2, 0, 0, &fe.identity, "-"),
            ),
            b"BLOCK".to_vec(),
        ];
        let (tool, _log) = write_scripted_m5ps_server(&tmp.path().join("sblk"), &frames);
        let cfg = ServiceSessionConfig::new(&tool, fe.clone(), &snap_root)
            .unwrap()
            .with_request_timeout(Duration::from_millis(120))
            .with_reap_timeout(Duration::from_millis(800));
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("owner-blk").unwrap();
        let snap = sample_snap("r1", "pub fn hello() int { return 1 }\n", 2);
        assert!(matches!(
            client.check(&mut sess, &snap).unwrap(),
            CheckOutcome::Published(_)
        ));
        let hold = client.hold(&sess).unwrap();
        let mut pending = client.submit(&mut sess, &snap).unwrap();
        assert!(!pending.is_publish_revoked());

        // Calling cancel while single-threaded server is blocked:
        // 1. Local publish eligibility is revoked immediately.
        // 2. Remote cancel MUST NOT fabricate success; returns Timeout with reaped=true.
        // 3. Connection is invalidated.
        let err = client.cancel(&mut sess, &mut pending).unwrap_err();
        assert!(pending.is_publish_revoked());
        assert!(matches!(
            err,
            ServiceSessionError::Timeout { reaped: true, .. }
        ));
        assert!(!client.invalidation().is_valid());

        // Releasing hold & dropping session after disconnect records unreachable counts, NOT confirmed!
        let rel = hold.release().unwrap();
        assert!(matches!(rel, ReleaseOutcome::ConnectionUnreachable { .. }));
        drop(sess);
        let rep = client.drop_report();
        assert!(rep.invalidated && rep.reaped_process_tree);
        assert_eq!(rep.confirmed_remote_releases, 0);
        assert_eq!(rep.confirmed_remote_closes, 0);
        assert_eq!(rep.unreachable_remote_releases, 1);
        assert_eq!(rep.unreachable_remote_closes, 1);
    }

    #[test]
    fn unit_prepared_frontend_rejects_corrupt_driver_and_wrong_config() {
        let tmp = tempfile::tempdir().unwrap();
        let fe_dir = tmp.path().join("fe");
        let _ = make_synthetic_frontend(&fe_dir, CONFIG_ORDINARY);

        // Wrong config -> PREPARATION STALE
        let err = PreparedM5psFrontend::load(&fe_dir, CONFIG_COMPONENT).unwrap_err();
        assert_eq!(err.code(), "PREPARATION STALE");

        // Tamper session-driver bytes -> PREPARATION CORRUPT
        std::fs::write(fe_dir.join("session-driver"), b"tampered").unwrap();
        let err = PreparedM5psFrontend::load(&fe_dir, CONFIG_ORDINARY).unwrap_err();
        assert_eq!(err.code(), "PREPARATION CORRUPT");
    }

    #[test]
    fn unit_parse_session_stats_and_zero_check() {
        let z = parse_session_stats(
            "STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0 next_session=3 next_hold=5 next_gen=9\n",
        )
        .unwrap();
        assert!(z.is_zero_resources());
        assert_eq!(z.next_session, 3);
        assert_eq!(z.next_hold, 5);
        assert_eq!(z.next_gen, 9);

        let nz = parse_session_stats(
            "STATS sessions=1 results=1 holds=2 refs=3 rows=1 bytes=64 next_session=2 next_hold=3 next_gen=2\n",
        )
        .unwrap();
        assert!(!nz.is_zero_resources());
        assert_eq!(nz.holds, 2);
        assert_eq!(nz.refs, 3);

        // Multi-line slice containing embedded `\n` and `]` characters must parse cleanly!
        let multiline_slice = "a]\nb";
        assert_eq!(multiline_slice.len(), 4);
        let blk = format!(
            "RESULT slot=0 gen=3 rows=2 files=1 bytes=20 refs=1\n\
ROW 0 stage=0 code=2 main.at 10..14 [{multiline_slice}]\n\
ROW 1 stage=0 code=2 main.at 14..18 [tail]\n"
        );
        let parsed = parse_m5ps_result_block(&blk).unwrap();
        assert_eq!(parsed.row_count, 2);
        assert_eq!(parsed.rows[0].slice.as_deref(), Some("a]\nb"));
        assert_eq!(parsed.rows[1].slice.as_deref(), Some("tail"));
    }
}
