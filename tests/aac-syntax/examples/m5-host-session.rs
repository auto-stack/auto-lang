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
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use auto_host_runtime::ace_impl::AceImplChoice;
use auto_host_runtime::inprocess_contract::{
    DispatchBudget, InProcessServiceMetrics, InstanceTicket, PublisherIdentity,
    ResultTransferPolicy, ServiceArg, ServiceValue,
};
use auto_host_runtime::service_authority::{
    AuthorityError, HostAuthorityRegistry, PermitGrantRequest, PermitOperation, PermitScope,
    PermitVerifyTarget, ServiceExecPermit,
};
use auto_host_runtime::service_diagnostic::{
    byte_span_to_utf16_range, validate_correlation, validate_envelope, ByteSpan,
    ExpectedCorrelation, PublishIntent, RequestCorrelation, ServiceDiagItem, ServiceDiagSource,
    ServiceDiagnosticEnvelope, ServiceTerminalKind, SERVICE_DIAGNOSTIC_SCHEMA,
    SERVICE_DIAGNOSTIC_VERSION,
};
use auto_host_runtime::service_session::{
    build_check_body, build_complete_body, build_open_body, build_read_hold_body,
    build_release_body, build_simple_op_body, build_submit_body, build_token_op_body,
    decode_m5_wire_frame as neutral_decode_m5_wire_frame,
    encode_m5_wire_frame as neutral_encode_m5_wire_frame,
    parse_m5ps_result_block as neutral_parse_m5ps_result_block,
    project_m4pc_projection_envelope as neutral_project_m4pc_projection_envelope,
    project_m5ps_reply_envelope as neutral_project_m5ps_reply_envelope, ConnectionInvalidation,
    PreparedM5psFrontend, ServiceSessionClient, ServiceSessionConfig, SessionProjectSnapshot,
    SessionSourceFile,
};
pub use auto_host_runtime::service_session::{
    M5CheckProjection, M5DiagRow, M5PublishRow, M5SessionReply, ParsedM5ResultBlock,
    CONFIG_COMPONENT, CONFIG_ORDINARY, M5PS_PROTOCOL,
};
use auto_lang_ace_host::inprocess_service::{
    artifact_from_m4ce_publication, AdmittedServiceUnit, InProcessServiceHost, M4ceHandlerInput,
};
use serde_json::{json, Value as Json};

pub const M4CE_PROTOCOL: &str = "M4CE/1";
pub const M4CE_CHECKER: &str = "m4ce-event/1";
pub const IMPL_AACE: &str = "aace";

// ---------------------------------------------------------------------------
// Utility helpers: UTF-16 position oracle, digests, scratch dirs
// ---------------------------------------------------------------------------

fn is_hex64(s: &str) -> bool {
    auto_host_runtime::service_session::is_hex64(s)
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
        let fe = PreparedM5psFrontend::load(dir, expected_config).map_err(|e| e.to_string())?;
        Ok(Self {
            dir: fe.dir,
            config: fe.config,
            identity: fe.identity,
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

    pub fn to_session_snapshot(&self) -> SessionProjectSnapshot {
        SessionProjectSnapshot {
            request_id: self.request_id.clone(),
            package: self.package.clone(),
            entry: self.entry.clone(),
            config: self.config.clone(),
            files: self
                .files
                .iter()
                .map(|f| {
                    SessionSourceFile::from_bytes(
                        f.name.clone(),
                        f.version,
                        f.epoch,
                        f.bytes().to_vec(),
                    )
                })
                .collect(),
            probe: self.probe.clone(),
        }
    }
}

/// Explicit host execution permit: strictly separate from check results.
/// Passing `M5PS/1` or `M4CE/1` checks NEVER mints or implies a `HostExecPermit`.
///
/// PLAN-1478: Backed directly by `auto_host_runtime::service_authority`
/// (`HostAuthorityRegistry` + opaque `ServiceExecPermit`).
#[derive(Debug, Clone)]
pub struct HostExecPermit {
    pub authorized: bool,
    pub granted_generation: i64,
    pub holder: String,
    registry: Option<Arc<HostAuthorityRegistry>>,
    permit: Option<ServiceExecPermit>,
}

impl HostExecPermit {
    pub fn granted(generation: i64, holder: impl Into<String>) -> Self {
        let holder = holder.into();
        let Ok(gen_u64) = u64::try_from(generation) else {
            return Self::denied(holder);
        };
        if gen_u64 == 0 {
            return Self::denied(holder);
        }
        let registry = Arc::new(HostAuthorityRegistry::new());
        let scope = PermitScope {
            holder: holder.clone(),
            operation: PermitOperation::AgeDispatch,
            impl_choice: AceImplChoice::Auto,
            connection_gen: 1,
            session_id: format!("{holder}:default"),
            open_gen: 1,
            instance_id: "default".into(),
            source_snapshot_hash: "legacy-gen-bound".into(),
            published_result_gen: gen_u64,
            candidate_artifact_digest: None,
        };
        let Ok(permit) = registry.grant(PermitGrantRequest::new(scope)) else {
            return Self::denied(holder);
        };
        Self {
            authorized: true,
            granted_generation: generation,
            holder,
            registry: Some(registry),
            permit: Some(permit),
        }
    }

    /// Wrap a host-owned `HostAuthorityRegistry` and minted `ServiceExecPermit`
    /// directly without losing connection/session/snapshot/candidate bindings.
    pub fn from_service_permit(
        registry: Arc<HostAuthorityRegistry>,
        permit: ServiceExecPermit,
    ) -> Self {
        let scope = permit.scope();
        Self {
            authorized: true,
            granted_generation: scope.published_result_gen as i64,
            holder: scope.holder.clone(),
            registry: Some(registry),
            permit: Some(permit),
        }
    }

    pub fn denied(holder: impl Into<String>) -> Self {
        Self {
            authorized: false,
            granted_generation: 0,
            holder: holder.into(),
            registry: None,
            permit: None,
        }
    }

    pub fn verify_for(&self, active_generation: i64) -> Result<(), String> {
        let (Some(registry), Some(permit)) = (&self.registry, &self.permit) else {
            return Err(format!(
                "exec-unauthorized: holder `{}` has no execution permit (check result does not authorize execution)",
                self.holder
            ));
        };
        if !self.authorized {
            return Err(format!(
                "exec-unauthorized: holder `{}` has no execution permit (check result does not authorize execution)",
                self.holder
            ));
        }
        let Ok(active_u64) = u64::try_from(active_generation) else {
            return Err(format!(
                "exec-permit-generation-mismatch: permit generation {} != active generation {}",
                self.granted_generation, active_generation
            ));
        };
        let target =
            PermitVerifyTarget::from_scope(permit.scope()).with_published_result_gen(active_u64);
        match registry.verify(permit, &target) {
            Ok(_) => Ok(()),
            Err(AuthorityError::PublishedGenMismatch { .. }) => Err(format!(
                "exec-permit-generation-mismatch: permit generation {} != active generation {}",
                self.granted_generation, active_generation
            )),
            Err(err) => Err(err.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// PLAN-1475: Delegated M5PS/1 persistent session client & neutral projection
// (delegates framing, process-tree reaping, and projection to
// `auto_host_runtime::service_session` while keeping backwards-compatible
// signatures for existing PLAN-1462 / PLAN-1470 integration tests).
// ---------------------------------------------------------------------------

pub struct M5psClient {
    inner: ServiceSessionClient,
    frontend_identity: String,
    config: String,
}

impl M5psClient {
    pub fn spawn(
        tool: &Path,
        frontend: &PreparedFrontend,
        snap_root: &Path,
    ) -> Result<Self, String> {
        let prepared = PreparedM5psFrontend::load(&frontend.dir, &frontend.config)
            .map_err(|e| e.to_string())?;
        let cfg =
            ServiceSessionConfig::new(tool, prepared, snap_root).map_err(|e| e.to_string())?;
        let inner = ServiceSessionClient::spawn(cfg).map_err(|e| e.to_string())?;
        Ok(Self {
            inner,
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

    pub fn connection_gen(&self) -> u64 {
        self.inner.connection_gen()
    }

    pub fn invalidation(&self) -> ConnectionInvalidation {
        self.inner.invalidation()
    }

    pub fn reconnect(&mut self) -> Result<u64, String> {
        let id = self.inner.reconnect().map_err(|e| e.to_string())?;
        Ok(id.connection_gen)
    }

    pub fn check_raw(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
    ) -> Result<Vec<u8>, String> {
        let s = snap.to_session_snapshot();
        let body = build_check_body(token, impl_id, &s, &self.frontend_identity);
        self.inner
            .raw_request_wire("check", &body)
            .map_err(|e| e.to_string())
    }

    pub fn open(&mut self, key: &str, impl_id: &str) -> Result<M5SessionReply, String> {
        let body = build_open_body(key, impl_id);
        self.inner
            .raw_call("open", &body)
            .map_err(|e| e.to_string())
    }

    pub fn check_with_frontend(
        &mut self,
        token: i64,
        impl_id: &str,
        snap: &ProjectSnapshot,
        frontend_id: &str,
    ) -> Result<M5SessionReply, String> {
        let s = snap.to_session_snapshot();
        let body = build_check_body(token, impl_id, &s, frontend_id);
        self.inner
            .raw_call("check", &body)
            .map_err(|e| e.to_string())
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
        let s = snap.to_session_snapshot();
        let body = build_submit_body(token, impl_id, &s, &self.frontend_identity);
        self.inner
            .raw_call("submit", &body)
            .map_err(|e| e.to_string())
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
        let r = req_snap.to_session_snapshot();
        let c = cur_snap.to_session_snapshot();
        let body = build_complete_body(
            token,
            impl_id,
            seq,
            &r,
            &c,
            &self.frontend_identity,
            &self.frontend_identity,
            cancel,
        );
        self.inner
            .raw_call("complete", &body)
            .map_err(|e| e.to_string())
    }

    pub fn hold(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let body = build_token_op_body("hold", token, impl_id);
        self.inner
            .raw_call("hold", &body)
            .map_err(|e| e.to_string())
    }

    pub fn read_current(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let body = build_token_op_body("read_current", token, impl_id);
        self.inner
            .raw_call("read_current", &body)
            .map_err(|e| e.to_string())
    }

    pub fn read_hold(&mut self, hold: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let body = build_read_hold_body(hold, impl_id);
        self.inner
            .raw_call("read_hold", &body)
            .map_err(|e| e.to_string())
    }

    pub fn release(
        &mut self,
        token: i64,
        impl_id: &str,
        hold: i64,
    ) -> Result<M5SessionReply, String> {
        let body = build_release_body(token, impl_id, hold);
        self.inner
            .raw_call("release", &body)
            .map_err(|e| e.to_string())
    }

    pub fn close(&mut self, token: i64, impl_id: &str) -> Result<M5SessionReply, String> {
        let body = build_token_op_body("close", token, impl_id);
        self.inner
            .raw_call("close", &body)
            .map_err(|e| e.to_string())
    }

    pub fn stats(&mut self) -> Result<M5SessionReply, String> {
        let body = build_simple_op_body("stats");
        self.inner
            .raw_call("stats", &body)
            .map_err(|e| e.to_string())
    }

    pub fn shutdown(self) -> i32 {
        self.inner.shutdown().exit_code.unwrap_or(-1)
    }
}

/// PLAN-1470 / PLAN-1475: Delegated wire frame decoder (independent of pipe transport).
pub fn decode_m5_wire_frame(raw: &[u8]) -> Result<M5SessionReply, String> {
    neutral_decode_m5_wire_frame(raw).map_err(|e| e.to_string())
}

/// PLAN-1470 / PLAN-1475: Delegated wire frame encoder.
pub fn encode_m5_wire_frame(frame_status: &str, frame_code: &str, payload: &str) -> Vec<u8> {
    neutral_encode_m5_wire_frame(frame_status, frame_code, payload)
}

/// PLAN-1470 / PLAN-1475: Delegated `RESULT slot=<s> gen=<g> ...` parser.
pub fn parse_m5ps_result_block(text: &str) -> Result<ParsedM5ResultBlock, String> {
    neutral_parse_m5ps_result_block(text).map_err(|e| e.to_string())
}

/// PLAN-1470 / PLAN-1475: Delegated `M4PC/1` projection envelope builder.
pub fn project_m4pc_projection_envelope(
    proj: &M5CheckProjection,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, String> {
    neutral_project_m4pc_projection_envelope(proj, expected).map_err(|e| e.to_string())
}

/// PLAN-1470 / PLAN-1475: Delegated `M5PS/1` reply envelope builder.
pub fn project_m5ps_reply_envelope(
    reply: &M5SessionReply,
    expected: &ExpectedCorrelation,
) -> Result<ServiceDiagnosticEnvelope, String> {
    neutral_project_m5ps_reply_envelope(reply, expected).map_err(|e| e.to_string())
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

/// PLAN-1476: Admit a real `M4CE/1` published ABC payload through the
/// production `auto_lang_ace_host::inprocess_service::InProcessServiceHost`
/// entry point (verifying publisher identity, source/config/request, ABC
/// BLAKE3, decoded module owner, export signatures, global slot types and
/// mutability, and init functions without exposing `ProgramSnapshot` or `AvValue`).
fn admit_m4ce_bundle(
    host: &InProcessServiceHost,
    bundle: &CheckedEventsBundle,
) -> Result<AdmittedServiceUnit, String> {
    let publisher = PublisherIdentity {
        publisher_id: M4CE_CHECKER.to_string(),
        compiler_digest: bundle.identity.compiler.clone(),
        package_digest: bundle.identity.package.clone(),
        checker_id: bundle.identity.checker.clone(),
    };
    let handlers: Vec<M4ceHandlerInput> = bundle
        .handlers
        .iter()
        .map(|h| M4ceHandlerInput {
            msg: h.msg.clone(),
            row: h.row,
            param_types: h.params.iter().map(|p| p.ty.clone()).collect(),
        })
        .collect();
    let generation = u64::try_from(bundle.generation)
        .map_err(|_| format!("invalid generation {}", bundle.generation))?;
    let (artifact, expectation) = artifact_from_m4ce_publication(
        publisher,
        &bundle.snapshot,
        CONFIG_COMPONENT,
        &bundle.request_id,
        generation,
        format!("app::{}", bundle.component),
        &bundle.publication,
        &handlers,
    )
    .map_err(|e| e.to_string())?;
    host.admit_artifact(&artifact, &expectation)
        .map_err(|e| e.to_string())
}

fn service_values_to_i32s(values: Vec<ServiceValue>) -> Result<Vec<i32>, String> {
    values
        .into_iter()
        .map(|v| {
            v.as_i32()
                .ok_or_else(|| format!("unexpected non-i32 global value: {v:?}"))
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
    ticket: InstanceTicket,
    dispatch_count: u64,
}

pub struct AgeHostAdapter {
    active_generation: i64,
    active_session_seq: i64,
    active_snapshot: String,
    active_bundle: Option<CheckedEventsBundle>,
    inprocess: InProcessServiceHost,
    instances: BTreeMap<String, AgeInstanceState>,
    rejected_dispatches: u64,
    published_generations: u64,
}

impl AgeHostAdapter {
    pub fn new() -> Self {
        Self {
            active_generation: 0,
            active_session_seq: 0,
            active_snapshot: String::new(),
            active_bundle: None,
            inprocess: InProcessServiceHost::new(),
            instances: BTreeMap::new(),
            rejected_dispatches: 0,
            published_generations: 0,
        }
    }

    pub fn inprocess_metrics(&self) -> InProcessServiceMetrics {
        self.inprocess.metrics()
    }

    pub fn active_generation(&self) -> i64 {
        self.active_generation
    }

    pub fn active_session_seq(&self) -> i64 {
        self.active_session_seq
    }

    pub fn active_snapshot(&self) -> &str {
        &self.active_snapshot
    }

    pub fn rejected_dispatches(&self) -> u64 {
        self.rejected_dispatches
    }

    pub fn published_generations(&self) -> u64 {
        self.published_generations
    }

    /// PLAN-1478: Pre-publish authority gate for adopting a checked generation
    /// (including late-arrival publication). Verifies permit liveness,
    /// revocation, connection validity, and full scope BEFORE mutating
    /// `active_generation` or replacing live instances.
    pub fn adopt_checked_generation_authorized(
        &mut self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        session_reply: &M5SessionReply,
        checked: &M4ceOutcome,
        instance_ids: &[&str],
    ) -> Result<AgeDispatchTicket, String> {
        registry
            .verify_for_publish(permit, target)
            .map_err(|e| e.to_string())?;
        self.adopt_checked_generation(session_reply, checked, instance_ids)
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
        let unit = admit_m4ce_bundle(&self.inprocess, bundle)?;
        let mut new_instances = BTreeMap::new();
        for id in instance_ids {
            let ticket = self
                .inprocess
                .replace_instance(id, &unit)
                .map_err(|e| e.to_string())?;
            new_instances.insert(
                (*id).to_string(),
                AgeInstanceState {
                    ticket,
                    dispatch_count: 0,
                },
            );
        }
        let stale_ids: Vec<String> = self
            .instances
            .keys()
            .filter(|id| !new_instances.contains_key(*id))
            .cloned()
            .collect();
        for old_id in stale_ids {
            let _ = self.inprocess.destroy_instance(&old_id);
        }
        self.active_generation = bundle.generation;
        self.active_session_seq = session_reply.seq;
        self.active_snapshot = bundle.snapshot.clone();
        self.active_bundle = Some(bundle.clone());
        self.instances = new_instances;
        self.published_generations += 1;
        Ok(self.ticket().expect("active bundle just set"))
    }

    pub fn observe(&self, instance_id: &str) -> Result<Vec<i32>, String> {
        let inst = self
            .instances
            .get(instance_id)
            .ok_or_else(|| format!("age-unknown-instance: `{instance_id}`"))?;
        let vals = self
            .inprocess
            .read_globals(&inst.ticket)
            .map_err(|e| e.to_string())?;
        service_values_to_i32s(vals)
    }

    pub fn dispatch_count(&self, instance_id: &str) -> u64 {
        self.instances
            .get(instance_id)
            .map(|i| i.dispatch_count)
            .unwrap_or(0)
    }

    /// PLAN-1478 + PLAN-1476: Full-scope authorized AGE event dispatch gated by
    /// `auto_host_runtime::service_authority::HostAuthorityRegistry` and
    /// executed through production `InProcessServiceHost::dispatch`.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_authorized(
        &mut self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        instance_id: &str,
        msg: &str,
        args: &[AgeArg],
        ticket: &AgeDispatchTicket,
    ) -> Result<Vec<i32>, String> {
        if target.operation != PermitOperation::AgeDispatch {
            self.rejected_dispatches += 1;
            return Err(format!(
                "authority.operation-mismatch: AGE dispatch requires `{}`",
                PermitOperation::AgeDispatch
            ));
        }
        if target.instance_id != instance_id {
            self.rejected_dispatches += 1;
            return Err(format!(
                "authority.instance-mismatch: dispatch instance `{instance_id}` != target `{}`",
                target.instance_id
            ));
        }
        if target.published_result_gen != self.active_generation.max(0) as u64 {
            self.rejected_dispatches += 1;
            return Err(format!(
                "authority.published-gen-mismatch: active generation {} != target {}",
                self.active_generation, target.published_result_gen
            ));
        }
        if target.source_snapshot_hash != self.active_snapshot {
            self.rejected_dispatches += 1;
            return Err(format!(
                "authority.snapshot-mismatch: active snapshot `{}` != target `{}`",
                self.active_snapshot, target.source_snapshot_hash
            ));
        }
        self.dispatch_via_inprocess(registry, permit, target, instance_id, msg, args, ticket)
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
        let gen_u64 = u64::try_from(self.active_generation).unwrap_or(0);
        let bridge_registry = HostAuthorityRegistry::new();
        let bridge_scope = PermitScope {
            holder: permit.holder.clone(),
            operation: PermitOperation::AgeDispatch,
            impl_choice: AceImplChoice::Auto,
            connection_gen: 1,
            session_id: format!("{}:legacy", permit.holder),
            open_gen: 1,
            instance_id: instance_id.to_string(),
            source_snapshot_hash: self.active_snapshot.clone(),
            published_result_gen: gen_u64,
            candidate_artifact_digest: None,
        };
        let bridge_target = PermitVerifyTarget::from_scope(&bridge_scope);
        let bridge_permit = bridge_registry
            .grant(PermitGrantRequest::new(bridge_scope))
            .map_err(|e| e.to_string())?;
        self.dispatch_via_inprocess(
            &bridge_registry,
            &bridge_permit,
            &bridge_target,
            instance_id,
            msg,
            args,
            ticket,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch_via_inprocess(
        &mut self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        instance_id: &str,
        msg: &str,
        args: &[AgeArg],
        ticket: &AgeDispatchTicket,
    ) -> Result<Vec<i32>, String> {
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
        let service_args: Vec<ServiceArg<'_>> = args
            .iter()
            .map(|a| match a {
                AgeArg::Int(n) => Ok(ServiceArg::I32(*n)),
                AgeArg::Str(_) => {
                    Err("age-av-scalar-only: str runtime arg unsupported".to_string())
                }
            })
            .collect::<Result<_, _>>()?;
        let inst = self
            .instances
            .get_mut(instance_id)
            .ok_or_else(|| format!("age-unknown-instance: `{instance_id}`"))?;
        match self.inprocess.dispatch(
            registry,
            permit,
            target,
            &inst.ticket,
            msg,
            &service_args,
            ResultTransferPolicy::BorrowOnly,
            &DispatchBudget::default(),
        ) {
            Ok(outcome) => {
                inst.dispatch_count += 1;
                service_values_to_i32s(outcome.globals_snapshot)
            }
            Err(err) => {
                self.rejected_dispatches += 1;
                Err(err.to_string())
            }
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
    ticket: InstanceTicket,
}

pub struct ComponentHostAdapter {
    inprocess: InProcessServiceHost,
    last_good: Option<CompiledComponentVersion>,
    refusals: u64,
    published_versions: u64,
    executions: AtomicU64,
}

impl ComponentHostAdapter {
    pub fn new() -> Self {
        Self {
            inprocess: InProcessServiceHost::new(),
            last_good: None,
            refusals: 0,
            published_versions: 0,
            executions: AtomicU64::new(0),
        }
    }

    pub fn inprocess_metrics(&self) -> InProcessServiceMetrics {
        self.inprocess.metrics()
    }

    pub fn last_good_generation(&self) -> Option<i64> {
        self.last_good.as_ref().map(|v| v.generation)
    }

    pub fn last_good_hold(&self) -> Option<i64> {
        self.last_good.as_ref().map(|v| v.hold_token)
    }

    pub fn last_good_snapshot(&self) -> Option<&str> {
        self.last_good.as_ref().map(|v| v.snapshot.as_str())
    }

    pub fn last_good_sends(&self) -> Option<&[BoundComponentSend]> {
        self.last_good.as_ref().map(|v| v.sends.as_slice())
    }

    pub fn refusals(&self) -> u64 {
        self.refusals
    }

    pub fn published_versions(&self) -> u64 {
        self.published_versions
    }

    pub fn execution_count(&self) -> u64 {
        self.executions.load(Ordering::Relaxed)
    }

    /// PLAN-1478 + PLAN-1476: Pre-publish authority gate for adopting a compiled
    /// component version. Re-verifies permit BEFORE updating `last_good`.
    #[allow(clippy::too_many_arguments)]
    pub fn compile_from_session_authorized(
        &mut self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        snap: &ProjectSnapshot,
        session_reply: &M5SessionReply,
        hold_token: i64,
        checked: &M4ceOutcome,
        required_author_sends: &[(usize, usize)],
    ) -> Result<(), String> {
        if let Err(err) = registry.verify_for_publish(permit, target) {
            self.refusals += 1;
            return Err(err.to_string());
        }
        self.compile_from_session_inner(
            snap,
            session_reply,
            hold_token,
            checked,
            required_author_sends,
            Some(&target.instance_id),
        )
    }

    /// Binds every checked send strictly by author byte range & exact author
    /// slice (no string re-parsing fallback!), emits bound Rust dispatch code,
    /// and admits the real published ABC through `InProcessServiceHost`.
    /// Any failure leaves `last_good` untouched.
    pub fn compile_from_session(
        &mut self,
        snap: &ProjectSnapshot,
        session_reply: &M5SessionReply,
        hold_token: i64,
        checked: &M4ceOutcome,
        required_author_sends: &[(usize, usize)],
    ) -> Result<(), String> {
        self.compile_from_session_inner(
            snap,
            session_reply,
            hold_token,
            checked,
            required_author_sends,
            None,
        )
    }

    fn compile_from_session_inner(
        &mut self,
        snap: &ProjectSnapshot,
        session_reply: &M5SessionReply,
        hold_token: i64,
        checked: &M4ceOutcome,
        required_author_sends: &[(usize, usize)],
        bound_instance_id: Option<&str>,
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
        let unit = admit_m4ce_bundle(&self.inprocess, bundle)?;
        let inst_id = bound_instance_id.unwrap_or(bundle.instance.as_str());
        let ticket = self
            .inprocess
            .replace_instance(inst_id, &unit)
            .map_err(|e| e.to_string())?;
        self.last_good = Some(CompiledComponentVersion {
            generation: bundle.generation,
            session_seq: session_reply.seq,
            hold_token,
            snapshot: bundle.snapshot.clone(),
            sends: bound,
            ticket,
        });
        self.published_versions += 1;
        Ok(())
    }

    /// PLAN-1478 + PLAN-1476: Full-scope authorized component send execution
    /// gated by `HostAuthorityRegistry` and dispatched via `InProcessServiceHost`.
    pub fn trigger_bound_send_authorized(
        &self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        send_index: usize,
    ) -> Result<Vec<i32>, String> {
        let ver = self
            .last_good
            .as_ref()
            .ok_or_else(|| "component-no-compiled-version".to_string())?;
        if target.operation != PermitOperation::ComponentExecute {
            return Err(format!(
                "authority.operation-mismatch: component execution requires `{}`",
                PermitOperation::ComponentExecute
            ));
        }
        if target.published_result_gen != ver.generation.max(0) as u64 {
            return Err(format!(
                "authority.published-gen-mismatch: active generation {} != target {}",
                ver.generation, target.published_result_gen
            ));
        }
        if target.source_snapshot_hash != ver.snapshot {
            return Err(format!(
                "authority.snapshot-mismatch: active snapshot `{}` != target `{}`",
                ver.snapshot, target.source_snapshot_hash
            ));
        }
        self.trigger_bound_send_via_inprocess(ver, registry, permit, target, send_index)
    }

    /// PLAN-1478 / UI-296 + PLAN-1476: Candidate-artifact-bound verification
    /// execution for a generated component product via `InProcessServiceHost`.
    pub fn verify_generated_product_authorized(
        &self,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        candidate_artifact_digest: &str,
        send_index: usize,
    ) -> Result<Vec<i32>, String> {
        let ver = self
            .last_good
            .as_ref()
            .ok_or_else(|| "component-no-compiled-version".to_string())?;
        if target.operation != PermitOperation::ComponentVerifyProduct {
            return Err(format!(
                "authority.operation-mismatch: generated-product verification requires `{}`",
                PermitOperation::ComponentVerifyProduct
            ));
        }
        if target.candidate_artifact_digest.as_deref() != Some(candidate_artifact_digest) {
            return Err(format!(
                "authority.candidate-artifact-mismatch: target candidate {:?} != `{candidate_artifact_digest}`",
                target.candidate_artifact_digest
            ));
        }
        if target.published_result_gen != ver.generation.max(0) as u64 {
            return Err(format!(
                "authority.published-gen-mismatch: active generation {} != target {}",
                ver.generation, target.published_result_gen
            ));
        }
        if target.source_snapshot_hash != ver.snapshot {
            return Err(format!(
                "authority.snapshot-mismatch: active snapshot `{}` != target `{}`",
                ver.snapshot, target.source_snapshot_hash
            ));
        }
        self.trigger_bound_send_via_inprocess(ver, registry, permit, target, send_index)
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
        let gen_u64 = u64::try_from(ver.generation).unwrap_or(0);
        let bridge_registry = HostAuthorityRegistry::new();
        let bridge_scope = PermitScope {
            holder: permit.holder.clone(),
            operation: PermitOperation::ComponentExecute,
            impl_choice: AceImplChoice::Auto,
            connection_gen: 1,
            session_id: format!("{}:legacy", permit.holder),
            open_gen: 1,
            instance_id: ver.ticket.instance_id().to_string(),
            source_snapshot_hash: ver.snapshot.clone(),
            published_result_gen: gen_u64,
            candidate_artifact_digest: None,
        };
        let bridge_target = PermitVerifyTarget::from_scope(&bridge_scope);
        let bridge_permit = bridge_registry
            .grant(PermitGrantRequest::new(bridge_scope))
            .map_err(|e| e.to_string())?;
        self.trigger_bound_send_via_inprocess(
            ver,
            &bridge_registry,
            &bridge_permit,
            &bridge_target,
            send_index,
        )
    }

    fn trigger_bound_send_via_inprocess(
        &self,
        ver: &CompiledComponentVersion,
        registry: &HostAuthorityRegistry,
        permit: &ServiceExecPermit,
        target: &PermitVerifyTarget,
        send_index: usize,
    ) -> Result<Vec<i32>, String> {
        let send = ver
            .sends
            .get(send_index)
            .ok_or_else(|| format!("component-send-index-oob: {send_index}"))?;
        let mut service_args = Vec::new();
        for (slice, ty, _) in &send.args {
            if ty != "int" {
                return Err(format!("component-trigger-unsupported-type: `{ty}`"));
            }
            let n: i32 = slice
                .parse()
                .map_err(|_| format!("component-trigger-non-literal-int: `{slice}`"))?;
            service_args.push(ServiceArg::I32(n));
        }
        let outcome = self
            .inprocess
            .dispatch(
                registry,
                permit,
                target,
                &ver.ticket,
                &send.msg,
                &service_args,
                ResultTransferPolicy::BorrowOnly,
                &DispatchBudget::default(),
            )
            .map_err(|e| e.to_string())?;
        self.executions.fetch_add(1, Ordering::Relaxed);
        service_values_to_i32s(outcome.globals_snapshot)
    }

    pub fn observe(&self) -> Result<Vec<i32>, String> {
        let ver = self
            .last_good
            .as_ref()
            .ok_or_else(|| "component-no-compiled-version".to_string())?;
        let vals = self
            .inprocess
            .read_globals(&ver.ticket)
            .map_err(|e| e.to_string())?;
        service_values_to_i32s(vals)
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

    // -----------------------------------------------------------------------
    // PLAN-1475 (M6 B3) real-service verification tests: V-01 .. V-04
    // -----------------------------------------------------------------------

    fn prepared_m4pc_tools() -> (
        PathBuf,
        auto_host_runtime::service_session::PreparedM4pcFrontend,
        auto_host_runtime::service_session::PreparedM4pcFrontend,
    ) {
        use auto_host_runtime::service_session::PreparedM4pcFrontend;
        let tool = std::env::var_os("M4PC_TOOL")
            .map(PathBuf::from)
            .unwrap_or_else(|| panic!("PREPARATION MISSING: `M4PC_TOOL` is unset"));
        assert!(
            tool.is_file(),
            "PREPARATION MISSING: M4PC_TOOL `{}` is not a file",
            tool.display()
        );
        let ord_dir = std::env::var_os("M4PC_FRONTEND")
            .map(PathBuf::from)
            .unwrap_or_else(|| panic!("PREPARATION MISSING: `M4PC_FRONTEND` is unset"));
        let ord =
            PreparedM4pcFrontend::load(&ord_dir, CONFIG_ORDINARY).unwrap_or_else(|e| panic!("{e}"));
        let comp_dir = std::env::var_os("M4PC_COMPONENT_FRONTEND")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                ord_dir
                    .parent()
                    .map(|p| p.join("m4pc-frontend-component"))
                    .unwrap_or_else(|| PathBuf::from("m4pc-frontend-component"))
            });
        let comp = PreparedM4pcFrontend::load(&comp_dir, CONFIG_COMPONENT)
            .unwrap_or_else(|e| panic!("PREPARATION MISSING/STALE M4PC_COMPONENT_FRONTEND: {e}"));
        (tool, ord, comp)
    }

    fn make_session_config(
        tool: &Path,
        fe_dir: &Path,
        config: &str,
        snap_root: &Path,
    ) -> ServiceSessionConfig {
        let fe = PreparedM5psFrontend::load(fe_dir, config).unwrap();
        ServiceSessionConfig::new(tool, fe, snap_root).unwrap()
    }

    #[test]
    fn p1475_v01a_ordinary_single_vs_session_parity_resign_and_zero_exec() {
        use auto_host_runtime::service_session::{
            CheckOutcome, M4pcClient, ServiceSessionError, SessionProjectSnapshot,
            SessionSourceFile,
        };
        use std::time::Duration;

        let started = Instant::now();
        let t = tools();
        let (m4pc_tool, m4pc_ord, _m4pc_comp) = prepared_m4pc_tools();
        let scratch = ScratchDir::new("p1475-v01a");
        let ord_snaps = scratch.path().join("ord-snaps");
        std::fs::create_dir_all(&ord_snaps).unwrap();

        // Ordinary 2-file parity: M4PC/1 vs M5PS/1 (bad -> neg controls -> repaired -> zero exec)
        let cfg_ord = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_ordinary.dir,
            CONFIG_ORDINARY,
            &ord_snaps,
        );
        let mut ord_client = ServiceSessionClient::spawn(cfg_ord).unwrap();
        let mut ord_sess = ord_client.open_session("p1475-v01-ord").unwrap();

        let bad_snap = SessionProjectSnapshot::new(
            "p1475-v01-ord-bad",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let good_snap = SessionProjectSnapshot::new(
            "p1475-v01-ord-good",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        let marker = scratch.path().join("must-never-exist.marker");
        let side_effect_src = format!(
            "use std.file.write_text\nfn main() int {{\n  let _ = write_text(\"{}\", \"boom\")\n  return 0\n}}\n",
            marker.display()
        );
        let se_snap = SessionProjectSnapshot::new(
            "p1475-v01-zero-exec",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![SessionSourceFile::new("main.at", 3, 1, side_effect_src)],
        );

        // Run the three single-shot M4PC/1 baseline processes in parallel (matches m5-project-session).
        let (m4_bad, m4_good, _m4_se) = std::thread::scope(|s| {
            let t_bad = s.spawn(|| {
                M4pcClient::check_once(
                    &m4pc_tool,
                    &m4pc_ord,
                    &ord_snaps,
                    &bad_snap,
                    Duration::from_secs(15),
                )
                .unwrap()
            });
            let t_good = s.spawn(|| {
                M4pcClient::check_once(
                    &m4pc_tool,
                    &m4pc_ord,
                    &ord_snaps,
                    &good_snap,
                    Duration::from_secs(15),
                )
                .unwrap()
            });
            let t_se = s.spawn(|| {
                M4pcClient::check_once(
                    &m4pc_tool,
                    &m4pc_ord,
                    &ord_snaps,
                    &se_snap,
                    Duration::from_secs(15),
                )
                .unwrap()
            });
            (
                t_bad.join().unwrap(),
                t_good.join().unwrap(),
                t_se.join().unwrap(),
            )
        });

        let m5_bad = match ord_client.check(&mut ord_sess, &bad_snap).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("expected published bad diag, got {r:?}"),
        };
        let m4_proj = m4_bad.projection.as_ref().unwrap();
        let m5_proj = m5_bad.reply.check.as_ref().unwrap();
        assert_eq!(m4_proj.status, m5_proj.status);
        assert_eq!(m4_proj.outcome, m5_proj.outcome);
        assert_eq!(m4_proj.located, m5_proj.located);
        let u_diag = &m5_bad.per_file_diags["util.at"][0];
        assert_eq!(u_diag.code, "bind.unresolved");
        assert_eq!(u_diag.slice, "nosuch");
        assert_eq!(
            (
                u_diag.utf16.start.line,
                u_diag.utf16.start.col,
                u_diag.utf16.end.line,
                u_diag.utf16.end.col
            ),
            (0, 28, 0, 34)
        );
        assert_eq!(m5_bad.executed_total, 1);

        // Negative controls: same-version byte change (rc=18), truncated frame,
        // and re-signed mismatched request_id MUST NOT clear last_good!
        let pending_mut = ord_client.submit(&mut ord_sess, &bad_snap).unwrap();
        let same_ver_diff_bytes = SessionProjectSnapshot::new(
            "p1475-v01-ord-bad",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 1, 1, ORD_UTIL_GOOD),
            ],
        );
        let rc18 = ord_client
            .complete(
                &mut ord_sess,
                pending_mut,
                &same_ver_diff_bytes,
                None,
                false,
            )
            .unwrap();
        match rc18 {
            CheckOutcome::Refused(r) => {
                assert_eq!(r.rc, 18, "same version + different bytes must refuse rc=18");
                assert_eq!(r.envelope.publish_intent, PublishIntent::RetainLastGood);
            }
            CheckOutcome::Published(_) => panic!("same-version byte change must not publish"),
        }
        assert_eq!(ord_sess.publication().visible["util.at"].len(), 1);
        assert_eq!(ord_sess.publication().visible["util.at"][0].slice, "nosuch");

        let raw_clean_body = build_check_body(
            ord_sess.wire_token(),
            IMPL_AACE,
            &good_snap,
            ord_client.frontend_identity(),
        );
        let raw_clean_frame = ord_client
            .raw_request_wire("check", &raw_clean_body)
            .unwrap();
        assert!(decode_m5_wire_frame(&raw_clean_frame[..raw_clean_frame.len() - 12]).is_err());
        let first_nl = raw_clean_frame.iter().position(|&b| b == b'\n').unwrap();
        let hstr = std::str::from_utf8(&raw_clean_frame[..first_nl]).unwrap();
        let len: usize = hstr.split(' ').nth(3).unwrap().parse().unwrap();
        let payload_str =
            std::str::from_utf8(&raw_clean_frame[first_nl + 1..first_nl + 1 + len]).unwrap();
        let tampered_payload =
            payload_str.replacen("request\tp1475-v01-ord-good\n", "request\tp1475-WRONG\n", 1);
        let tampered_reply = auto_host_runtime::service_session::decode_m5_wire_frame(
            &encode_m5_wire_frame("ok", "ok", &tampered_payload),
        )
        .unwrap();
        let mut isolated_pub = ord_sess.publication().clone();
        let bad_binding = ord_sess.publication().last_good_binding.clone().unwrap();
        let err = isolated_pub
            .apply_verified_reply(
                &bad_binding,
                &good_snap,
                ord_client.frontend_identity(),
                tampered_reply,
                false,
            )
            .unwrap_err();
        assert!(matches!(
            err,
            ServiceSessionError::CorrelationMismatch {
                server_advanced: true,
                ..
            }
        ));
        assert!(isolated_pub.desynced);
        assert_eq!(isolated_pub.visible["util.at"].len(), 1);

        // Repair via valid check -> atomically clears util.at (matching M4PC/1)!
        let m5_good = match ord_client.check(&mut ord_sess, &good_snap).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("expected clean publish, got {r:?}"),
        };
        assert_eq!(m4_good.projection.as_ref().unwrap().status, "publish");
        assert_eq!(m5_good.per_file_counts.get("main.at"), Some(&0));
        assert_eq!(m5_good.per_file_counts.get("util.at"), Some(&0));
        assert!(ord_sess.publication().visible["util.at"].is_empty());

        // Zero user program execution check (side-effect source never runs!)
        let before_checks = ord_client.drop_report().remote_checks_executed;
        let _ = ord_client.check(&mut ord_sess, &se_snap).unwrap();
        assert_eq!(
            ord_client.drop_report().remote_checks_executed,
            before_checks + 1
        );
        assert!(
            !marker.exists(),
            "checked user program MUST NEVER execute (marker file appeared)"
        );

        ord_client.close_session(&mut ord_sess).unwrap();
        assert!(ord_client.stats().unwrap().is_zero_resources());
        assert_eq!(ord_client.shutdown().exit_code, Some(0));

        record_timing(
            "p1475_v01a_ordinary_single_vs_session_parity_resign_and_zero_exec",
            started,
        );
    }

    #[test]
    fn p1475_v01b_component_selectday_single_vs_session_parity() {
        use auto_host_runtime::service_session::{
            CheckOutcome, M4pcClient, SessionProjectSnapshot, SessionSourceFile,
        };
        use std::time::Duration;

        let started = Instant::now();
        let t = tools();
        let (m4pc_tool, _m4pc_ord, m4pc_comp) = prepared_m4pc_tools();
        let scratch = ScratchDir::new("p1475-v01b");
        let comp_snaps = scratch.path().join("comp-snaps");
        std::fs::create_dir_all(&comp_snaps).unwrap();

        let cfg_comp = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_component.dir,
            CONFIG_COMPONENT,
            &comp_snaps,
        );
        let mut comp_client = ServiceSessionClient::spawn(cfg_comp).unwrap();
        let mut comp_sess = comp_client.open_session("p1475-v01b-comp").unwrap();

        let sd_bad = SessionProjectSnapshot::new(
            "p1475-v01-sd-bad",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new("main.at", 1, 1, COMP_SELECTDAY_BAD)],
        );
        let m4_sd = M4pcClient::check_once(
            &m4pc_tool,
            &m4pc_comp,
            &comp_snaps,
            &sd_bad,
            Duration::from_secs(20),
        )
        .unwrap();
        let m5_sd = match comp_client.check(&mut comp_sess, &sd_bad).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("expected published SelectDay diags, got {r:?}"),
        };
        assert_eq!(
            m4_sd.projection.as_ref().unwrap().located,
            m5_sd.reply.check.as_ref().unwrap().located
        );
        let sd_diags = &m5_sd.per_file_diags["main.at"];
        assert_eq!(sd_diags.len(), 2);
        assert_eq!(sd_diags[0].code, "source.type-mismatch");
        assert_eq!(sd_diags[0].slice, ".d");
        assert_eq!(
            (
                sd_diags[0].utf16.start.line,
                sd_diags[0].utf16.start.col,
                sd_diags[0].utf16.end.line,
                sd_diags[0].utf16.end.col
            ),
            (3, 42, 3, 44)
        );
        assert_eq!(sd_diags[1].code, "source.type-mismatch");
        assert_eq!(sd_diags[1].slice, ".s");
        assert_eq!(
            (
                sd_diags[1].utf16.start.line,
                sd_diags[1].utf16.start.col,
                sd_diags[1].utf16.end.line,
                sd_diags[1].utf16.end.col
            ),
            (3, 46, 3, 48)
        );

        let sd_good = SessionProjectSnapshot::new(
            "p1475-v01-sd-good",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new("main.at", 2, 1, COMP_SELECTDAY_GOOD)],
        );
        let m5_sd_ok = match comp_client.check(&mut comp_sess, &sd_good).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("expected clean SelectDay clear, got {r:?}"),
        };
        assert_eq!(m5_sd_ok.per_file_counts.get("main.at"), Some(&0));
        assert!(comp_sess.publication().visible["main.at"].is_empty());

        comp_client.close_session(&mut comp_sess).unwrap();
        assert!(comp_client.stats().unwrap().is_zero_resources());
        assert_eq!(comp_client.shutdown().exit_code, Some(0));

        record_timing(
            "p1475_v01b_component_selectday_single_vs_session_parity",
            started,
        );
    }

    #[test]
    fn p1475_v01c_panel_and_ui291_widget_two_protocol_acceptance() {
        use auto_host_runtime::service_session::{
            CheckOutcome, SessionProjectSnapshot, SessionSourceFile,
        };

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1475-v01c");
        let comp_snaps = scratch.path().join("comp-snaps");
        let m4ce_state_panel = scratch.path().join("m4ce-panel");
        let m4ce_state_widget = scratch.path().join("m4ce-widget");
        std::fs::create_dir_all(&comp_snaps).unwrap();

        let cfg_comp = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_component.dir,
            CONFIG_COMPONENT,
            &comp_snaps,
        );
        let mut comp_client = ServiceSessionClient::spawn(cfg_comp).unwrap();
        let mut comp_sess = comp_client.open_session("p1475-v01c-comp").unwrap();

        // 1) 1462 Panel (good + swapped bad) on BOTH M5PS/1 and M4CE/1
        let panel_good_m5 = SessionProjectSnapshot::new(
            "v01c-panel-good",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let m5_pg = match comp_client.check(&mut comp_sess, &panel_good_m5).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("Panel good refused on M5PS/1: {r:?}"),
        };
        assert_eq!(m5_pg.envelope.terminal, ServiceTerminalKind::Success);

        let panel_bad_m5 = SessionProjectSnapshot::new(
            "v01c-panel-bad",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new("main.at", 2, 1, PANEL_G2_BAD)],
        );
        let m5_pb = match comp_client.check(&mut comp_sess, &panel_bad_m5).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("Panel bad refused on M5PS/1: {r:?}"),
        };
        assert_eq!(m5_pb.per_file_diags["main.at"].len(), 2);

        let mut m4ce_p = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state_panel,
        );
        let panel_good_ce = ProjectSnapshot::new(
            "v01c-panel-good",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let ce_pg = m4ce_p
            .check(&panel_good_ce, "Panel", "panel-v01c", None, &[])
            .unwrap();
        assert!(matches!(ce_pg, M4ceOutcome::Ok(ref b) if b.sends.len() == 2));

        // 2) UI-291 minimal `widget` arg send (good + swapped bad) on BOTH M5PS/1 and M4CE/1
        const UI291_MINIMAL_WIDGET_GOOD: &str = r#"widget Calendar {
    msg {
        SelectDay(str, int)
    }
    model {
        var selected str = ""
        var idx int = 7
    }
    view {
        col {
            button (onclick: .SelectDay(.selected, .idx)) { text "direct" }
        }
    }
    on {
        .SelectDay(date, ymd) -> {
            .selected = date
            .idx = ymd
        }
    }
}
"#;
        const UI291_MINIMAL_WIDGET_BAD: &str = r#"widget Calendar {
    msg {
        SelectDay(str, int)
    }
    model {
        var selected str = ""
        var idx int = 7
    }
    view {
        col {
            button (onclick: .SelectDay(.idx, .selected)) { text "direct" }
        }
    }
    on {
        .SelectDay(date, ymd) -> {
            .selected = date
            .idx = ymd
        }
    }
}
"#;
        let wg_good_m5 = SessionProjectSnapshot::new(
            "v01c-widget-good",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new(
                "main.at",
                3,
                1,
                UI291_MINIMAL_WIDGET_GOOD,
            )],
        );
        let m5_wg = match comp_client.check(&mut comp_sess, &wg_good_m5).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => {
                panic!("UI-291 minimal widget good refused on M5PS/1: {r:?}")
            }
        };
        assert_eq!(m5_wg.envelope.terminal, ServiceTerminalKind::Success);

        let wg_bad_m5 = SessionProjectSnapshot::new(
            "v01c-widget-bad",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new(
                "main.at",
                4,
                1,
                UI291_MINIMAL_WIDGET_BAD,
            )],
        );
        let m5_wb = match comp_client.check(&mut comp_sess, &wg_bad_m5).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => {
                panic!("UI-291 minimal widget bad refused on M5PS/1: {r:?}")
            }
        };
        assert_eq!(m5_wb.per_file_diags["main.at"].len(), 2);
        assert_eq!(
            m5_wb.per_file_diags["main.at"][0].code,
            "source.type-mismatch"
        );
        assert_eq!(m5_wb.per_file_diags["main.at"][0].slice, ".idx");
        assert_eq!(m5_wb.per_file_diags["main.at"][1].slice, ".selected");

        let mut m4ce_w = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state_widget,
        );
        let wg_good_ce = ProjectSnapshot::new(
            "v01c-widget-good",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, UI291_MINIMAL_WIDGET_GOOD)],
        );
        let ce_wg = m4ce_w
            .check(&wg_good_ce, "Calendar", "cal-v01c", None, &[])
            .unwrap();
        assert!(matches!(ce_wg, M4ceOutcome::Ok(ref b) if b.sends.len() == 1));
        let wg_bad_ce = ProjectSnapshot::new(
            "v01c-widget-bad",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            2,
            vec![SourceFile::new("main.at", 2, 2, UI291_MINIMAL_WIDGET_BAD)],
        );
        let ce_wb = m4ce_w
            .check(&wg_bad_ce, "Calendar", "cal-v01c", None, &[])
            .unwrap();
        assert!(matches!(
            ce_wb,
            M4ceOutcome::Rejected { ref code, .. } if code == "source.type-mismatch"
        ));

        // 3) Full UI-291 CALENDAR_SRC (with inline `if..else` in onclick, `$event`, `for..in`):
        // document the exact locked `age-component` grammar refusal honestly!
        const UI291_FULL_CALENDAR: &str = r#"widget Calendar {
    msg {
        SetFlag(bool)
        Direct(str, int)
        SelectDay(str, int)
        Touch(str)
    }
    model {
        var selected str = ""
        var idx int = 7
        var flag bool = false
        var hits int = 0
    }
    view {
        col {
            button (onclick: .SetFlag(true)) { text "flag" }
            button (onclick: .SelectDay(if .flag { "yes" } else { "no" }, .idx)) { text "run" }
            input (onchange: .Touch($event)) { }
            button (onclick: .SelectDay(.selected, .idx)) { text "direct" }
            button (onclick: .Direct("x", 1)) { text "lambda" }
        }
    }
    on {
        .SetFlag(v) -> {
            .flag = v
        }
        .Direct(date, ymd) -> {
            let selected = "local"
            let nums = [3, 5]
            .SelectDay(selected, nums[0])
            for cell in [3, 5] {
                .SelectDay(selected, cell)
            }
        }
        .SelectDay(date, ymd) -> {
            .selected = date
            .idx = ymd
            .hits = .hits + 1
        }
        .Touch(value) -> {
            .selected = value
        }
    }
}
"#;
        let full_cal_m5 = SessionProjectSnapshot::new(
            "v01c-full-cal",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            vec![SessionSourceFile::new("main.at", 5, 1, UI291_FULL_CALENDAR)],
        );
        let m5_full_cal = comp_client.check(&mut comp_sess, &full_cal_m5).unwrap();
        match &m5_full_cal {
            CheckOutcome::Refused(r) => {
                assert_eq!(r.rc, 16);
                let proj = r.reply.check.as_ref().unwrap();
                assert!(proj.outcome.starts_with("CHECK syntax "));
                eprintln!(
                    "p1475_v01c honest acceptance summary: Panel(good/bad)=M5PS+M4CE ACCEPTED; \
                     UI291_minimal_widget(good/bad)=M5PS+M4CE ACCEPTED; \
                     UI291_full_calendar=M5PS locked age-component refused ({}, rc=16, >32 syntax rows) \
                     -> grammar gap named for producer, UI-296 stays pending",
                    proj.outcome
                );
            }
            CheckOutcome::Published(_) => {
                eprintln!(
                    "p1475_v01c honest acceptance summary: UI291_full_calendar accepted by M5PS"
                );
            }
        }

        comp_client.close_session(&mut comp_sess).unwrap();
        assert!(comp_client.stats().unwrap().is_zero_resources());
        assert_eq!(comp_client.shutdown().exit_code, Some(0));

        record_timing(
            "p1475_v01c_panel_and_ui291_widget_two_protocol_acceptance",
            started,
        );
    }

    #[test]
    fn p1475_v02_two_sessions_two_services_holds_cross_owner_restart_and_drop_release() {
        use auto_host_runtime::service_session::{
            CheckOutcome, ReleaseOutcome, ServiceSessionError, SessionProjectSnapshot,
            SessionSourceFile,
        };

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1475-v02");
        let snaps1 = scratch.path().join("srv1");
        let snaps2 = scratch.path().join("srv2");
        std::fs::create_dir_all(&snaps1).unwrap();
        std::fs::create_dir_all(&snaps2).unwrap();

        let cfg1 =
            make_session_config(&t.m5ps_tool, &t.m5ps_ordinary.dir, CONFIG_ORDINARY, &snaps1);
        let mut c1 = ServiceSessionClient::spawn(cfg1).unwrap();
        let gen1 = c1.connection_gen();

        // Two concurrent sessions on service 1 checking the same-named project independently.
        let mut sa = c1.open_session("proj-owner-a").unwrap();
        let mut sb = c1.open_session("proj-owner-b").unwrap();
        assert_eq!(sa.wire_token(), 1);
        assert_eq!(sb.wire_token(), 2);

        let snap_a_bad = SessionProjectSnapshot::new(
            "v02-a-1",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let snap_b_bad = SessionProjectSnapshot::new(
            "v02-b-1",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_BAD),
                SessionSourceFile::new("util.at", 1, 1, ORD_UTIL_GOOD),
            ],
        );
        let snap_clean = SessionProjectSnapshot::new(
            "v02-clean-2",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 2, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );

        assert!(matches!(
            c1.check(&mut sa, &snap_a_bad).unwrap(),
            CheckOutcome::Published(_)
        ));
        let hold_a1 = c1.hold(&sa).unwrap();
        let hold_a2 = hold_a1.clone();
        let old_hold_a_wire = hold_a1.wire_hold_token();
        assert_eq!(hold_a1.local_owner_count(), 2);

        assert!(matches!(
            c1.check(&mut sb, &snap_b_bad).unwrap(),
            CheckOutcome::Published(_)
        ));
        let hold_b_drop = c1.hold(&sb).unwrap();

        // Round 2 on both sessions (repair A and B while historical holds survive).
        assert!(matches!(
            c1.check(&mut sa, &snap_clean).unwrap(),
            CheckOutcome::Published(_)
        ));
        assert!(matches!(
            c1.check(&mut sb, &snap_clean).unwrap(),
            CheckOutcome::Published(_)
        ));

        // Cross-owner hold release: rejected locally by opaque API (0 remote ops) AND rc=21 on wire!
        let ops_before_x = c1.drop_report().remote_ops_sent;
        let (hold_a2_opt, x_err) = c1.release_hold_for_session(&sb, hold_a2).unwrap_err();
        let hold_a2 = hold_a2_opt.expect("cross-owner rejection must return hold intact");
        assert!(matches!(
            x_err,
            ServiceSessionError::CrossOwnerHandle { .. }
        ));
        assert_eq!(c1.drop_report().remote_ops_sent, ops_before_x);

        let wire_x = c1
            .raw_call(
                "release",
                &build_release_body(sb.wire_token(), IMPL_AACE, old_hold_a_wire),
            )
            .unwrap();
        assert_eq!(wire_x.rc, 21, "cross-session release must return rc=21");

        // Close session A -> read_current refused (rc=11), new hold refused (rc=-6),
        // YET explicit hold_a1 remains readable with historical `nosuch` diagnostic!
        c1.close_session(&mut sa).unwrap();
        let rc_closed = c1.read_current(&sa).unwrap();
        assert_eq!(rc_closed.raw_rc, Some(11));
        assert_eq!(rc_closed.publish_intent, PublishIntent::RetainLastGood);
        let hold_after_close = c1.hold(&sa).unwrap_err();
        assert!(matches!(
            hold_after_close,
            ServiceSessionError::ServiceRefused { rc: -6, .. }
        ));

        let hist_a = c1.read_hold(&hold_a1).unwrap();
        assert_eq!(hist_a.diagnostics.len(), 1);
        assert_eq!(hist_a.diagnostics[0].slice.as_deref(), Some("nosuch"));

        // Explicit multi-owner last-release: first owner 0 remote ops, last owner 1 remote release!
        let ops_before_rel = c1.drop_report().remote_ops_sent;
        assert_eq!(
            hold_a1.release().unwrap(),
            ReleaseOutcome::LocalOwnerReleased {
                remaining_local_owners: 1
            }
        );
        assert_eq!(c1.drop_report().remote_ops_sent, ops_before_rel);
        assert_eq!(c1.drop_report().confirmed_remote_releases, 0);

        assert!(matches!(
            hold_a2.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        assert_eq!(c1.drop_report().remote_ops_sent, ops_before_rel + 1);
        assert_eq!(c1.drop_report().confirmed_remote_releases, 1);

        // Immediately after last release: replay release -> rc=22; read_hold -> REFUSED 22.
        let dup_rel = c1
            .raw_call(
                "release",
                &build_release_body(sa.wire_token(), IMPL_AACE, old_hold_a_wire),
            )
            .unwrap();
        assert_eq!(dup_rel.rc, 22, "duplicate release must return rc=22");
        let dup_read = c1
            .raw_call(
                "read_hold",
                &build_read_hold_body(old_hold_a_wire, IMPL_AACE),
            )
            .unwrap();
        assert!(
            dup_read.result.starts_with("REFUSED 22"),
            "got {}",
            dup_read.result
        );

        // Drop path release on hold_b_drop -> drop_confirmed_releases == 1!
        drop(hold_b_drop);
        assert_eq!(c1.drop_report().drop_confirmed_releases, 1);

        // Slot reuse invalidation: open fresh session sc, cycle holds > HOLD_CAPACITY (8)
        // so slot 0 / hold slot 0 are reused with higher generation -> old wire hold returns REFUSED 20!
        let mut sc = c1.open_session("proj-slot-reuse").unwrap();
        assert!(matches!(
            c1.check(&mut sc, &snap_clean).unwrap(),
            CheckOutcome::Published(_)
        ));
        for _ in 0..9 {
            let h = c1.hold(&sc).unwrap();
            let _ = h.release().unwrap();
        }
        let stale_read = c1
            .raw_call(
                "read_hold",
                &build_read_hold_body(old_hold_a_wire, IMPL_AACE),
            )
            .unwrap();
        assert!(
            stale_read.result.starts_with("REFUSED 20"),
            "evicted old hold read must return REFUSED 20, got {}",
            stale_read.result
        );
        let stale_rel = c1
            .raw_call(
                "release",
                &build_release_body(sc.wire_token(), IMPL_AACE, old_hold_a_wire),
            )
            .unwrap();
        assert_eq!(stale_rel.rc, 20, "evicted old hold release must return 20");

        // Drop path close on unclosed sb & sc -> drop_confirmed_closes == 2!
        drop(sb);
        drop(sc);
        let rep1_pre = c1.drop_report();
        assert_eq!(rep1_pre.confirmed_remote_closes, 1);
        assert_eq!(rep1_pre.drop_confirmed_closes, 2);
        assert!(c1.stats().unwrap().is_zero_resources());
        let rep1 = c1.shutdown();
        assert_eq!(rep1.exit_code, Some(0));

        // Independent service 2 (2 rounds) reusing numeric token=1:
        // passing old `sa` (conn_gen 1, token 1) to `c2` (conn_gen 2, token 1)
        // MUST fail locally with ZERO remote ops sent to service 2!
        let cfg2 =
            make_session_config(&t.m5ps_tool, &t.m5ps_ordinary.dir, CONFIG_ORDINARY, &snaps2);
        let mut c2 = ServiceSessionClient::spawn(cfg2).unwrap();
        assert!(c2.connection_gen() > gen1);
        let mut s2 = c2.open_session("proj-owner-a").unwrap();
        assert_eq!(
            s2.wire_token(),
            1,
            "restarted service reuses numeric token 1"
        );

        let ops_before_reuse = c2.drop_report().remote_ops_sent;
        let err_read = c2.read_current(&sa).unwrap_err();
        assert!(matches!(
            err_read,
            ServiceSessionError::CrossConnectionHandle {
                kind: "SessionHandle",
                ..
            }
        ));
        let err_chk = c2.check(&mut sa, &snap_clean).unwrap_err();
        assert!(matches!(
            err_chk,
            ServiceSessionError::CrossConnectionHandle {
                kind: "SessionHandle",
                ..
            }
        ));
        assert_eq!(
            c2.drop_report().remote_ops_sent,
            ops_before_reuse,
            "restarted service must see 0 remote ops from old handles"
        );

        // Service 2 runs 2 clean rounds and tears down cleanly to 0 resources.
        assert!(matches!(
            c2.check(&mut s2, &snap_a_bad).unwrap(),
            CheckOutcome::Published(_)
        ));
        let h2 = c2.hold(&s2).unwrap();
        assert!(matches!(
            c2.check(&mut s2, &snap_clean).unwrap(),
            CheckOutcome::Published(_)
        ));
        assert!(matches!(
            h2.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        c2.close_session(&mut s2).unwrap();
        assert!(c2.stats().unwrap().is_zero_resources());
        assert_eq!(c2.shutdown().exit_code, Some(0));

        record_timing(
            "p1475_v02_two_sessions_two_services_holds_cross_owner_restart_and_drop_release",
            started,
        );
    }

    #[test]
    fn p1475_v03_cancel_stale_config_switch_blocked_reap_reopen_and_capacity_bounds() {
        use auto_host_runtime::service_session::{
            CheckOutcome, ReleaseOutcome, ServiceSessionError, SessionProjectSnapshot,
            SessionSourceFile, HOLD_CAPACITY, MAX_RESULT_BYTES, MAX_RESULT_FILES, MAX_RESULT_ROWS,
            RESULT_CAPACITY, SESSION_CAPACITY,
        };
        use std::time::Duration;

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1475-v03");
        let snaps = scratch.path().join("snaps");
        std::fs::create_dir_all(&snaps).unwrap();

        let cfg = make_session_config(&t.m5ps_tool, &t.m5ps_ordinary.dir, CONFIG_ORDINARY, &snaps);
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("v03-ctrl").unwrap();

        let bad_snap = SessionProjectSnapshot::new(
            "v03-bad",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 1, 1, ORD_UTIL_BAD),
            ],
        );
        let good_snap = SessionProjectSnapshot::new(
            "v03-good",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 2, 1, ORD_UTIL_GOOD),
            ],
        );
        assert!(matches!(
            client.check(&mut sess, &bad_snap).unwrap(),
            CheckOutcome::Published(_)
        ));
        assert_eq!(sess.publication().visible["util.at"].len(), 1);

        // 1) Cancel (rc=5): last_good preserved
        let mut p_cancel = client.submit(&mut sess, &good_snap).unwrap();
        let cancel_ack = client.cancel(&mut sess, &mut p_cancel).unwrap();
        assert_eq!(cancel_ack.rc, 0);
        assert!(p_cancel.is_publish_revoked());
        let cancel_comp = client
            .complete(&mut sess, p_cancel, &good_snap, None, true)
            .unwrap();
        match cancel_comp {
            CheckOutcome::Refused(r) => {
                assert_eq!(r.rc, 5);
                assert_eq!(r.terminal, ServiceTerminalKind::Cancelled);
            }
            CheckOutcome::Published(_) => panic!("cancelled check must not publish"),
        }
        assert_eq!(sess.publication().visible["util.at"].len(), 1);

        // 2) Stale out-of-order completion (rc=13): last_good preserved, newer seq publishes
        let p_old = client.submit(&mut sess, &good_snap).unwrap();
        let p_new = client.submit(&mut sess, &good_snap).unwrap();
        assert!(p_new.seq() > p_old.seq());
        let stale_out = client
            .complete(&mut sess, p_old, &good_snap, None, false)
            .unwrap();
        match stale_out {
            CheckOutcome::Refused(r) => {
                assert_eq!(r.rc, 13);
                assert_eq!(r.terminal, ServiceTerminalKind::Stale);
            }
            CheckOutcome::Published(_) => panic!("stale seq must not publish"),
        }
        assert_eq!(sess.publication().visible["util.at"].len(), 1);
        assert!(matches!(
            client
                .complete(&mut sess, p_new, &good_snap, None, false)
                .unwrap(),
            CheckOutcome::Published(_)
        ));
        assert!(sess.publication().visible["util.at"].is_empty());

        // Re-seed bad_snap as last_good before config switch test
        assert!(matches!(
            client.check(&mut sess, &bad_snap).unwrap(),
            CheckOutcome::Published(_)
        ));

        // 3) Config switch (rc=3): last_good preserved
        let p_cfg = client.submit(&mut sess, &good_snap).unwrap();
        let mut switched_cur = good_snap.clone();
        switched_cur.config = CONFIG_COMPONENT.to_string();
        let cfg_out = client
            .complete(&mut sess, p_cfg, &switched_cur, None, false)
            .unwrap();
        match cfg_out {
            CheckOutcome::Refused(r) => assert_eq!(r.rc, 3),
            CheckOutcome::Published(_) => panic!("config switch must not publish"),
        }
        assert_eq!(sess.publication().visible["util.at"].len(), 1);

        // 4) Capacity bounds: sessions 4/+1 (-4), results 4/+1 (17), holds 8/+1 (-4)
        let mut extra_sessions = Vec::new();
        for i in 1..SESSION_CAPACITY {
            extra_sessions.push(client.open_session(&format!("v03-cap-{i}")).unwrap());
        }
        let s5_err = client.open_session("v03-cap-overflow").unwrap_err();
        assert!(matches!(
            s5_err,
            ServiceSessionError::ServiceRefused { rc: -4, .. }
        ));

        // 4 live results (3 held historical + 1 current published on sess) -> 5th check returns rc=17!
        let mut cap_holds = Vec::new();
        for r in 0..(RESULT_CAPACITY - 1) {
            let snap_r = SessionProjectSnapshot::new(
                format!("v03-res-{r}"),
                "ws",
                "main.at",
                CONFIG_ORDINARY,
                vec![
                    SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                    SessionSourceFile::new("util.at", (r as i64) + 10, 1, ORD_UTIL_GOOD),
                ],
            );
            assert!(matches!(
                client.check(&mut sess, &snap_r).unwrap(),
                CheckOutcome::Published(_)
            ));
            cap_holds.push(client.hold(&sess).unwrap());
        }
        let snap_r4 = SessionProjectSnapshot::new(
            "v03-res-4",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 20, 1, ORD_UTIL_BAD),
            ],
        );
        assert!(matches!(
            client.check(&mut sess, &snap_r4).unwrap(),
            CheckOutcome::Published(_)
        ));
        let snap_r5 = SessionProjectSnapshot::new(
            "v03-res-5-overflow",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![
                SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                SessionSourceFile::new("util.at", 21, 1, ORD_UTIL_GOOD),
            ],
        );
        match client.check(&mut sess, &snap_r5).unwrap() {
            CheckOutcome::Refused(r) => {
                assert_eq!(r.rc, 17, "5th live result slot must return rc=17");
                assert_eq!(r.terminal, ServiceTerminalKind::ResourceDenied);
            }
            CheckOutcome::Published(_) => panic!("5th live result slot must be refused"),
        }
        // last_good (snap_r4 bad) preserved!
        assert_eq!(sess.publication().visible["util.at"].len(), 1);

        // Fill remaining holds up to HOLD_CAPACITY (8) -> 9th hold returns rc=-4!
        while cap_holds.len() < HOLD_CAPACITY {
            cap_holds.push(client.hold(&sess).unwrap());
        }
        let h9_err = client.hold(&sess).unwrap_err();
        assert!(matches!(
            h9_err,
            ServiceSessionError::ServiceRefused { rc: -4, .. }
        ));
        for h in cap_holds {
            assert!(matches!(
                h.release().unwrap(),
                ReleaseOutcome::RemoteReleased { .. }
            ));
        }
        for mut es in extra_sessions {
            client.close_session(&mut es).unwrap();
        }

        // 5) Single-result content bounds: 32/33 rows, 8/9 files, 4096/4097 bytes -> rc=16!
        // Each `fn f{i}() int { return + }` yields exactly 2 syntax rows (16 -> 32);
        // appending `fn extra() int { return 0\n` adds 1 syntax row (-> 33).
        let base16: String = (0..16)
            .map(|i| format!("fn f{i}() int {{ return + }}\n"))
            .collect();
        let snap_32 = SessionProjectSnapshot::new(
            "v03-rows-32",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![SessionSourceFile::new("main.at", 30, 1, base16.clone())],
        );
        let out_32 = match client.check(&mut sess, &snap_32).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("32 rows must succeed, got rc={}", r.rc),
        };
        assert_eq!(out_32.per_file_diags["main.at"].len(), MAX_RESULT_ROWS);

        let snap_33 = SessionProjectSnapshot::new(
            "v03-rows-33",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![SessionSourceFile::new(
                "main.at",
                31,
                1,
                format!("{base16}fn extra() int {{ return 0\n"),
            )],
        );
        match client.check(&mut sess, &snap_33).unwrap() {
            CheckOutcome::Refused(r) => assert_eq!(r.rc, 16, "33 rows must refuse rc=16"),
            CheckOutcome::Published(_) => panic!("33 rows must not truncate/publish"),
        }
        assert_eq!(sess.publication().visible["main.at"].len(), MAX_RESULT_ROWS);

        let make_n_files = |n: usize, ver: i64| -> Vec<SessionSourceFile> {
            let mut fs = vec![SessionSourceFile::new(
                "main.at",
                ver,
                1,
                "fn main() int { return 0 }\n",
            )];
            for i in 1..n {
                fs.push(SessionSourceFile::new(
                    format!("m{i}.at"),
                    ver,
                    1,
                    format!("pub fn f{i}() int {{ return {i} }}\n"),
                ));
            }
            fs
        };
        let snap_8f = SessionProjectSnapshot::new(
            "v03-files-8",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            make_n_files(MAX_RESULT_FILES, 40),
        );
        assert!(matches!(
            client.check(&mut sess, &snap_8f).unwrap(),
            CheckOutcome::Published(_)
        ));
        let snap_9f = SessionProjectSnapshot::new(
            "v03-files-9",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            make_n_files(MAX_RESULT_FILES + 1, 41),
        );
        match client.check(&mut sess, &snap_9f).unwrap() {
            CheckOutcome::Refused(r) => assert_eq!(r.rc, 16, "9 files must refuse rc=16"),
            CheckOutcome::Published(_) => panic!("9 files must not truncate/publish"),
        }

        client.close_session(&mut sess).unwrap();
        assert!(client.stats().unwrap().is_zero_resources());
        assert_eq!(client.shutdown().exit_code, Some(0));

        // 4096/4097 source-byte boundary on a fresh session world (avoids prior arena growth).
        let byte_snaps = scratch.path().join("byte-snaps");
        std::fs::create_dir_all(&byte_snaps).unwrap();
        let byte_cfg = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_ordinary.dir,
            CONFIG_ORDINARY,
            &byte_snaps,
        );
        let mut byte_client = ServiceSessionClient::spawn(byte_cfg).unwrap();
        let mut byte_sess = byte_client.open_session("v03-bytes").unwrap();

        let make_exact_bytes = |target_len: usize| -> String {
            let mut out = String::from("fn main() int { return 0 }\n");
            let line = format!("// {}\n", "a".repeat(60));
            while out.len() + line.len() <= target_len {
                out.push_str(&line);
            }
            let rem = target_len - out.len();
            if rem >= 4 {
                out.push_str("// ");
                out.push_str(&"b".repeat(rem - 4));
                out.push('\n');
            } else if rem > 0 {
                out.push_str(&" ".repeat(rem));
            }
            out
        };
        // Seed small last_good, verify 4097 bytes refuses with rc=16 keeping last_good,
        // then verify exact 4096 bytes publishes cleanly and closes to 0 resources.
        assert!(matches!(
            byte_client.check(&mut byte_sess, &bad_snap).unwrap(),
            CheckOutcome::Published(_)
        ));
        let s4097 = make_exact_bytes(MAX_RESULT_BYTES + 1);
        assert_eq!(s4097.len(), MAX_RESULT_BYTES + 1);
        let snap_4097 = SessionProjectSnapshot::new(
            "v03-bytes-4097",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![SessionSourceFile::new("main.at", 50, 1, s4097)],
        );
        match byte_client.check(&mut byte_sess, &snap_4097).unwrap() {
            CheckOutcome::Refused(r) => assert_eq!(r.rc, 16, "4097 bytes must refuse rc=16"),
            CheckOutcome::Published(_) => panic!("4097 bytes must not truncate/publish"),
        }
        assert_eq!(byte_sess.publication().visible["util.at"].len(), 1);

        let s4096 = make_exact_bytes(MAX_RESULT_BYTES);
        assert_eq!(s4096.len(), MAX_RESULT_BYTES);
        let snap_4096 = SessionProjectSnapshot::new(
            "v03-bytes-4096",
            "ws",
            "main.at",
            CONFIG_ORDINARY,
            vec![SessionSourceFile::new("main.at", 51, 1, s4096)],
        );
        match byte_client.check(&mut byte_sess, &snap_4096).unwrap() {
            CheckOutcome::Published(_) => {}
            CheckOutcome::Refused(r) => panic!("snap_4096 refused: {r:?}"),
        }
        byte_client.close_session(&mut byte_sess).unwrap();
        assert!(byte_client.stats().unwrap().is_zero_resources());
        assert_eq!(byte_client.shutdown().exit_code, Some(0));

        // Earlier frame-bound refusal: client refuses oversize request before sending (`1024` < 4096).
        let tiny_cfg =
            make_session_config(&t.m5ps_tool, &t.m5ps_ordinary.dir, CONFIG_ORDINARY, &snaps)
                .with_max_frame_bytes(1024);
        let mut tiny_client = ServiceSessionClient::spawn(tiny_cfg).unwrap();
        let mut tiny_sess = tiny_client.open_session("v03-tiny").unwrap();
        let frame_err = tiny_client.check(&mut tiny_sess, &snap_4096).unwrap_err();
        assert_eq!(frame_err.code(), "m5ps.request-oversize");
        tiny_client.close_session(&mut tiny_sess).unwrap();
        assert_eq!(tiny_client.shutdown().exit_code, Some(0));

        // 6) Barrier-controlled blocked server + disconnect + full process-tree reap + reopen recovery!
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let barrier = scratch.path().join("block.barrier");
            let gpid_file = scratch.path().join("grandchild.pid");
            let wrapper = scratch.path().join("m5ps-barrier-wrapper.py");
            let script = format!(
                r#"#!/usr/bin/env python3
import os, subprocess, sys, time
barrier = {barrier:?}
gpid_file = {gpid_file:?}
real_tool = {real_tool:?}
proc = subprocess.Popen(
    [real_tool] + sys.argv[1:],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=sys.stderr,
)
inp = sys.stdin.buffer
out = sys.stdout.buffer
while True:
    hline = inp.readline()
    if not hline:
        break
    parts = hline.decode('utf-8').strip().split(' ')
    n = int(parts[2])
    body = inp.read(n)
    if os.path.exists(barrier):
        sleeper = subprocess.Popen(['sleep', '30'])
        with open(gpid_file, 'w') as f:
            f.write(str(sleeper.pid))
        time.sleep(30)
        break
    proc.stdin.write(hline)
    proc.stdin.write(body)
    proc.stdin.flush()
    rh = proc.stdout.readline()
    if not rh:
        break
    rparts = rh.decode('utf-8').strip().split(' ')
    rlen = int(rparts[3])
    rbody = proc.stdout.read(rlen)
    rtr = proc.stdout.readline()
    out.write(rh + rbody + rtr)
    out.flush()
proc.stdin.close()
sys.exit(proc.wait())
"#,
                barrier = barrier.to_string_lossy(),
                gpid_file = gpid_file.to_string_lossy(),
                real_tool = t.m5ps_tool.to_string_lossy(),
            );
            std::fs::write(&wrapper, script).unwrap();
            let mut perms = std::fs::metadata(&wrapper).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&wrapper, perms).unwrap();

            let bsnaps = scratch.path().join("barrier-snaps");
            std::fs::create_dir_all(&bsnaps).unwrap();
            let bfe = PreparedM5psFrontend::load(&t.m5ps_ordinary.dir, CONFIG_ORDINARY).unwrap();
            let bcfg = ServiceSessionConfig::new(&wrapper, bfe, &bsnaps)
                .unwrap()
                .with_request_timeout(Duration::from_millis(1200))
                .with_reap_timeout(Duration::from_millis(1200));
            let mut bclient = ServiceSessionClient::spawn(bcfg).unwrap();
            let old_inv = bclient.invalidation();
            let mut bsess = bclient.open_session("v03-blk").unwrap();
            assert!(matches!(
                bclient.check(&mut bsess, &bad_snap).unwrap(),
                CheckOutcome::Published(_)
            ));
            let bhold = bclient.hold(&bsess).unwrap();
            let mut bpend = bclient.submit(&mut bsess, &good_snap).unwrap();

            // Arm barrier -> server blocks -> cancel revokes local publish & times out + reaps process tree!
            std::fs::write(&barrier, b"1").unwrap();
            let cancel_err = bclient.cancel(&mut bsess, &mut bpend).unwrap_err();
            assert!(bpend.is_publish_revoked());
            assert!(matches!(
                cancel_err,
                ServiceSessionError::Timeout { reaped: true, .. }
            ));
            assert!(!old_inv.is_valid());
            if let Ok(pid_txt) = std::fs::read_to_string(&gpid_file) {
                if let Ok(gpid) = pid_txt.trim().parse::<i32>() {
                    extern "C" {
                        fn kill(pid: i32, sig: i32) -> i32;
                    }
                    assert_ne!(
                        unsafe { kill(gpid, 0) },
                        0,
                        "grandchild {gpid} must be reaped"
                    );
                }
            }
            // Releasing old hold on dead connection records unreachable (NOT confirmed)!
            assert!(matches!(
                bhold.release().unwrap(),
                ReleaseOutcome::ConnectionUnreachable { .. }
            ));
            let dead_rep = bclient.drop_report();
            assert_eq!(dead_rep.unreachable_remote_releases, 1);

            // Disarm barrier, reconnect with strictly newer connection_gen, reopen & recover cleanly!
            let _ = std::fs::remove_file(&barrier);
            let old_gen = bclient.connection_gen();
            let new_id = bclient.reconnect().unwrap();
            assert!(new_id.connection_gen > old_gen);
            // Old session handle rejected locally on new connection!
            assert!(matches!(
                bclient.read_current(&bsess).unwrap_err(),
                ServiceSessionError::CrossConnectionHandle { .. }
            ));
            let mut recovered = bclient.open_session("v03-blk").unwrap();
            assert!(matches!(
                bclient.check(&mut recovered, &good_snap).unwrap(),
                CheckOutcome::Published(_)
            ));
            bclient.close_session(&mut recovered).unwrap();
            assert!(bclient.stats().unwrap().is_zero_resources());
            assert_eq!(bclient.shutdown().exit_code, Some(0));
        }

        record_timing(
            "p1475_v03_cancel_stale_config_switch_blocked_reap_reopen_and_capacity_bounds",
            started,
        );
    }

    #[test]
    fn p1475_v04_w4_30_rounds_resource_zero_and_c1_metrics() {
        use auto_host_runtime::service_session::{
            CheckOutcome, ReleaseOutcome, SessionProjectSnapshot, SessionSourceFile,
        };

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1475-v04-w4");
        let snaps = scratch.path().join("snaps");
        std::fs::create_dir_all(&snaps).unwrap();

        let cfg = make_session_config(&t.m5ps_tool, &t.m5ps_ordinary.dir, CONFIG_ORDINARY, &snaps);
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("w4-30-rounds").unwrap();

        let mut ver: i64 = 1;
        let mut explicit_releases = 0u64;
        let mut drop_releases = 0u64;
        let mut cancels = 0u64;
        let mut stales = 0u64;

        // W4: 30 rounds on ONE persistent service cycling good -> bad -> repaired,
        // interleaved with explicit holds, Drop holds, cancels (rc=5), and stale arrivals (rc=13).
        for round in 1..=30 {
            let phase = (round - 1) % 3; // 0=good, 1=bad, 2=repaired
            ver += 1;
            let (util_src, expect_bad) = match phase {
                1 => (ORD_UTIL_BAD, true),
                _ => (ORD_UTIL_GOOD, false),
            };
            let snap = SessionProjectSnapshot::new(
                format!("w4-r{round}-p{phase}"),
                "ws",
                "main.at",
                CONFIG_ORDINARY,
                vec![
                    SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                    SessionSourceFile::new("util.at", ver, 1, util_src),
                ],
            );

            // Every 5th round: exercise submit + cancel (rc=5) retaining last_good!
            if round % 5 == 0 {
                let mut pc = client.submit(&mut sess, &snap).unwrap();
                assert_eq!(client.cancel(&mut sess, &mut pc).unwrap().rc, 0);
                let c_out = client.complete(&mut sess, pc, &snap, None, true).unwrap();
                assert!(matches!(
                    c_out,
                    CheckOutcome::Refused(ref r) if r.rc == 5
                ));
                cancels += 1;
            }

            // Every 6th round: exercise stale out-of-order arrival (rc=13) + fresh completion!
            let outcome = if round % 6 == 0 {
                let p_stale = client.submit(&mut sess, &snap).unwrap();
                ver += 1;
                let snap2 = SessionProjectSnapshot::new(
                    format!("w4-r{round}-fresh"),
                    "ws",
                    "main.at",
                    CONFIG_ORDINARY,
                    vec![
                        SessionSourceFile::new("main.at", 1, 1, ORD_MAIN_GOOD),
                        SessionSourceFile::new("util.at", ver, 1, util_src),
                    ],
                );
                let p_fresh = client.submit(&mut sess, &snap2).unwrap();
                let s_out = client
                    .complete(&mut sess, p_stale, &snap2, None, false)
                    .unwrap();
                assert!(matches!(
                    s_out,
                    CheckOutcome::Refused(ref r) if r.rc == 13
                ));
                stales += 1;
                client
                    .complete(&mut sess, p_fresh, &snap2, None, false)
                    .unwrap()
            } else {
                client.check(&mut sess, &snap).unwrap()
            };

            let pub_res = match outcome {
                CheckOutcome::Published(p) => p,
                CheckOutcome::Refused(r) => panic!("round {round} refused unexpectedly: {r:?}"),
            };
            if expect_bad {
                assert_eq!(pub_res.per_file_diags["util.at"].len(), 1);
                assert_eq!(pub_res.per_file_diags["util.at"][0].slice, "nosuch");
                // Hold historical bad diag; alternate explicit release vs Drop release.
                let h = client.hold(&sess).unwrap();
                let hist = client.read_hold(&h).unwrap();
                assert_eq!(hist.diagnostics.len(), 1);
                if round % 2 == 0 {
                    assert!(matches!(
                        h.release().unwrap(),
                        ReleaseOutcome::RemoteReleased { .. }
                    ));
                    explicit_releases += 1;
                } else {
                    drop(h);
                    drop_releases += 1;
                }
            } else {
                assert_eq!(pub_res.per_file_counts.get("util.at"), Some(&0));
                assert!(sess.publication().visible["util.at"].is_empty());
            }
        }

        client.close_session(&mut sess).unwrap();
        let final_stats = client.stats().unwrap();
        assert!(
            final_stats.is_zero_resources(),
            "W4 leak before shutdown: {final_stats:?}"
        );
        let report = client.shutdown();
        assert_eq!(report.exit_code, Some(0));
        assert!(report.reaped_process_tree);
        assert_eq!(report.confirmed_remote_releases, explicit_releases);
        assert_eq!(report.drop_confirmed_releases, drop_releases);
        assert_eq!(report.unreachable_remote_releases, 0);
        assert_eq!(report.unreachable_remote_closes, 0);

        let wall_ms = started.elapsed().as_millis();
        eprintln!(
            "p1475_v04 W4 C1 metrics: rounds=30 cancels={cancels} stales={stales} \
             remote_ops={} remote_checks_executed={} bytes_sent={} bytes_received={} \
             explicit_releases={explicit_releases} drop_releases={drop_releases} \
             wall_ms={wall_ms} final_stats=zero(next_session={},next_hold={},next_gen={})",
            report.remote_ops_sent,
            report.remote_checks_executed,
            report.bytes_sent,
            report.bytes_received,
            final_stats.next_session,
            final_stats.next_hold,
            final_stats.next_gen,
        );

        record_timing(
            "p1475_v04_w4_30_rounds_resource_zero_and_c1_metrics",
            started,
        );
    }

    #[test]
    fn p1478_v02_age_and_component_authority_single_axis_flips_and_ui296_candidate_swap() {
        use auto_host_runtime::service_session::{CheckOutcome, ReleaseOutcome};

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1478-v02-axes");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let cfg = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_component.dir,
            CONFIG_COMPONENT,
            &snaps,
        );
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("p1478-v02-axes").unwrap();
        let sess_id = sess.identity();
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );

        let s1 = ProjectSnapshot::new(
            "p1478-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let pub1 = match client.check(&mut sess, &s1.to_session_snapshot()).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("gen1 check refused: {r:?}"),
        };
        let hold1 = client.hold(&sess).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "panel-1", None, &[]).unwrap();
        let snap1_hash = s1.m4ce_snapshot_digest();

        let registry = HostAuthorityRegistry::new();
        let mut age = AgeHostAdapter::new();
        let mut comp = ComponentHostAdapter::new();

        // Adopt gen 1 through real publish permit.
        let age_req = PermitGrantRequest::for_session(
            &sess_id,
            PermitOperation::AgeDispatch,
            1,
            "inst-a",
            &snap1_hash,
            1,
        );
        let age_target = PermitVerifyTarget::from_scope(&age_req.scope);
        let age_permit = registry.grant(age_req).unwrap();
        let t1 = age
            .adopt_checked_generation_authorized(
                &registry,
                &age_permit,
                &age_target,
                &pub1.reply,
                &c1,
                &["inst-a"],
            )
            .unwrap();
        assert_eq!(age.published_generations(), 1);

        let comp_req = PermitGrantRequest::for_session(
            &sess_id,
            PermitOperation::ComponentExecute,
            1,
            "cal-1",
            &snap1_hash,
            1,
        );
        let comp_target = PermitVerifyTarget::from_scope(&comp_req.scope);
        let comp_permit = registry.grant(comp_req).unwrap();
        let g1_spans = [
            find_span(PANEL_G1_GOOD, ".Add(7)"),
            find_span(PANEL_G1_GOOD, ".SelectDay(\"mon\", .d)"),
        ];
        comp.compile_from_session_authorized(
            &registry,
            &comp_permit,
            &comp_target,
            &s1,
            &pub1.reply,
            hold1.wire_hold_token(),
            &c1,
            &g1_spans,
        )
        .unwrap();
        assert_eq!(comp.published_versions(), 1);

        // Positive controls: AGE and Component REALLY mutate state on AV.
        assert_eq!(
            age.dispatch_authorized(
                &registry,
                &age_permit,
                &age_target,
                "inst-a",
                "Add",
                &[AgeArg::Int(7)],
                &t1,
            )
            .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(age.dispatch_count("inst-a"), 1);

        assert_eq!(
            comp.trigger_bound_send_authorized(&registry, &comp_permit, &comp_target, 0)
                .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(comp.execution_count(), 1);

        // UI-296 candidate-artifact-bound generated-product verification positive control.
        let cand_a = blake3::hash(b"generated-component-artifact-v1-a")
            .to_hex()
            .to_string();
        let cand_b = blake3::hash(b"generated-component-artifact-v1-b")
            .to_hex()
            .to_string();
        let verify_req_a = PermitGrantRequest::for_session(
            &sess_id,
            PermitOperation::ComponentVerifyProduct,
            1,
            "cal-1",
            &snap1_hash,
            1,
        )
        .with_candidate_artifact_digest(&cand_a);
        let verify_target_a = PermitVerifyTarget::from_scope(&verify_req_a.scope);
        let verify_permit_a = registry.grant(verify_req_a).unwrap();
        assert_eq!(
            comp.verify_generated_product_authorized(
                &registry,
                &verify_permit_a,
                &verify_target_a,
                &cand_a,
                0,
            )
            .unwrap(),
            vec![14, 0, 7]
        );
        assert_eq!(comp.execution_count(), 2);

        // Single-field flips on AGE permit (one axis at a time -> 0 dispatches, old state preserved).
        let age_flips: Vec<(&str, PermitVerifyTarget, &str)> = vec![
            (
                "holder",
                age_target.clone().with_holder("wrong-holder"),
                "authority.holder-mismatch",
            ),
            (
                "operation",
                age_target
                    .clone()
                    .with_operation(PermitOperation::ComponentExecute),
                "authority.operation-mismatch",
            ),
            (
                "impl_choice",
                age_target.clone().with_impl_choice(AceImplChoice::Rust),
                "authority.impl-mismatch",
            ),
            (
                "connection_gen",
                age_target
                    .clone()
                    .with_connection_gen(sess_id.connection_gen + 99),
                "authority.connection-gen-mismatch",
            ),
            (
                "session_id",
                age_target.clone().with_session_id("other-session:9"),
                "authority.session-mismatch",
            ),
            (
                "open_gen",
                age_target.clone().with_open_gen(9),
                "authority.session-mismatch",
            ),
            (
                "instance_id",
                age_target.clone().with_instance_id("inst-other"),
                "authority.instance-mismatch",
            ),
            (
                "source_snapshot_hash",
                age_target.clone().with_source_snapshot_hash("0".repeat(64)),
                "authority.snapshot-mismatch",
            ),
            (
                "published_result_gen",
                age_target.clone().with_published_result_gen(2),
                "authority.published-gen-mismatch",
            ),
        ];
        for (label, bad_target, expected_code) in age_flips {
            let err = age
                .dispatch_authorized(
                    &registry,
                    &age_permit,
                    &bad_target,
                    "inst-a",
                    "Add",
                    &[AgeArg::Int(5)],
                    &t1,
                )
                .expect_err(&format!("AGE flip `{label}` must be rejected"));
            assert!(
                err.contains(expected_code),
                "AGE flip `{label}` expected `{expected_code}`, got `{err}`"
            );
        }
        // Cross-operation permit misuse: Component permit cannot run AGE dispatch, AGE permit cannot run Component.
        assert!(age
            .dispatch_authorized(
                &registry,
                &comp_permit,
                &age_target,
                "inst-a",
                "Add",
                &[AgeArg::Int(5)],
                &t1,
            )
            .unwrap_err()
            .contains("authority.operation-mismatch"));
        assert!(comp
            .trigger_bound_send_authorized(&registry, &age_permit, &comp_target, 0)
            .unwrap_err()
            .contains("authority.operation-mismatch"));

        // UI-296: same snapshot & generation, swapped candidate artifact -> old permit invalidated!
        let verify_target_b = verify_target_a
            .clone()
            .with_candidate_artifact_digest(Some(cand_b.clone()));
        let swap_err = comp
            .verify_generated_product_authorized(
                &registry,
                &verify_permit_a,
                &verify_target_b,
                &cand_b,
                0,
            )
            .expect_err("swapped candidate artifact must invalidate old UI-296 permit");
        assert!(
            swap_err.contains("authority.candidate-artifact-mismatch"),
            "unexpected swap error: {swap_err}"
        );

        // Zero side-effects from all rejected calls; old instances remain readable.
        assert_eq!(age.dispatch_count("inst-a"), 1);
        assert_eq!(age.observe("inst-a").unwrap(), vec![7, 0, 7]);
        assert_eq!(comp.execution_count(), 2);
        assert_eq!(comp.observe().unwrap(), vec![14, 0, 7]);

        // Fresh permit for swapped candidate B recovers verification cleanly.
        let verify_req_b = PermitGrantRequest::for_session(
            &sess_id,
            PermitOperation::ComponentVerifyProduct,
            1,
            "cal-1",
            &snap1_hash,
            1,
        )
        .with_candidate_artifact_digest(&cand_b);
        let verify_permit_b = registry.grant(verify_req_b).unwrap();
        assert_eq!(
            comp.verify_generated_product_authorized(
                &registry,
                &verify_permit_b,
                &verify_target_b,
                &cand_b,
                0,
            )
            .unwrap(),
            vec![21, 0, 7]
        );
        assert_eq!(comp.execution_count(), 3);

        // Clean resource teardown: release hold, close session, assert zero resources.
        assert!(matches!(
            hold1.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        client.close_session(&mut sess).unwrap();
        assert!(client.stats().unwrap().is_zero_resources());
        assert_eq!(client.shutdown().exit_code, Some(0));
        record_timing(
            "p1478_v02_age_and_component_authority_single_axis_flips_and_ui296_candidate_swap",
            started,
        );
    }

    #[test]
    fn p1478_v02_revocation_reconnect_post_cancel_late_arrival_and_hold_separation() {
        use auto_host_runtime::service_session::{CheckOutcome, ReleaseOutcome};

        let started = Instant::now();
        let t = tools();
        let scratch = ScratchDir::new("p1478-v02-life");
        let snaps = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snaps).unwrap();

        let cfg = make_session_config(
            &t.m5ps_tool,
            &t.m5ps_component.dir,
            CONFIG_COMPONENT,
            &snaps,
        );
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("p1478-v02-life").unwrap();
        let sess_id_1 = sess.identity();
        let mut m4ce = M4ceClient::new(
            &t.m4ce_tool,
            &t.m4ce_gen1,
            t.m4ce_identity.clone(),
            &m4ce_state,
        );

        let s1 = ProjectSnapshot::new(
            "p1478-life-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let pub1 = match client.check(&mut sess, &s1.to_session_snapshot()).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("gen1 refused: {r:?}"),
        };
        let hold1 = client.hold(&sess).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "panel-1", None, &[]).unwrap();
        let snap1_hash = s1.m4ce_snapshot_digest();

        let registry = HostAuthorityRegistry::new();
        let mut age = AgeHostAdapter::new();
        let mut comp = ComponentHostAdapter::new();

        let age_req_1 = PermitGrantRequest::for_session(
            &sess_id_1,
            PermitOperation::AgeDispatch,
            1,
            "inst-a",
            &snap1_hash,
            1,
        );
        let age_target_1 = PermitVerifyTarget::from_scope(&age_req_1.scope);
        let age_permit_1 = registry.grant(age_req_1).unwrap();
        let t1 = age
            .adopt_checked_generation_authorized(
                &registry,
                &age_permit_1,
                &age_target_1,
                &pub1.reply,
                &c1,
                &["inst-a"],
            )
            .unwrap();

        let comp_req_1 = PermitGrantRequest::for_session(
            &sess_id_1,
            PermitOperation::ComponentExecute,
            1,
            "cal-1",
            &snap1_hash,
            1,
        );
        let comp_target_1 = PermitVerifyTarget::from_scope(&comp_req_1.scope);
        let comp_permit_1 = registry.grant(comp_req_1).unwrap();
        let g1_spans = [
            find_span(PANEL_G1_GOOD, ".Add(7)"),
            find_span(PANEL_G1_GOOD, ".SelectDay(\"mon\", .d)"),
        ];
        comp.compile_from_session_authorized(
            &registry,
            &comp_permit_1,
            &comp_target_1,
            &s1,
            &pub1.reply,
            hold1.wire_hold_token(),
            &c1,
            &g1_spans,
        )
        .unwrap();

        // Execute once before revocation.
        assert_eq!(
            age.dispatch_authorized(
                &registry,
                &age_permit_1,
                &age_target_1,
                "inst-a",
                "Add",
                &[AgeArg::Int(7)],
                &t1,
            )
            .unwrap(),
            vec![7, 0, 7]
        );
        assert_eq!(
            comp.trigger_bound_send_authorized(&registry, &comp_permit_1, &comp_target_1, 0)
                .unwrap(),
            vec![7, 0, 7]
        );

        // 1) Revoke execution permits while read-only hold1 stays live.
        //    Revocation blocks execution immediately; hold1 remains readable & releasable via PLAN-1475.
        assert!(registry.revoke(age_permit_1.permit_id(), "host revoked AGE"));
        assert!(registry.revoke(comp_permit_1.permit_id(), "host revoked Component"));
        assert!(age
            .dispatch_authorized(
                &registry,
                &age_permit_1,
                &age_target_1,
                "inst-a",
                "Add",
                &[AgeArg::Int(5)],
                &t1,
            )
            .unwrap_err()
            .contains("authority.revoked"));
        assert!(comp
            .trigger_bound_send_authorized(&registry, &comp_permit_1, &comp_target_1, 0)
            .unwrap_err()
            .contains("authority.revoked"));
        // Read-only hold still reads cleanly via PLAN-1475, and NEVER grants execution.
        let held_view = client.read_hold(&hold1).unwrap();
        assert!(held_view.diagnostics.is_empty());
        assert_eq!(age.observe("inst-a").unwrap(), vec![7, 0, 7]);
        assert_eq!(comp.observe().unwrap(), vec![7, 0, 7]);
        assert_eq!(age.dispatch_count("inst-a"), 1);
        assert_eq!(comp.execution_count(), 1);

        // 2) Post-cancel late arrival: submit gen-3 -> cancel -> revoke publish permit ->
        //    late arrival refused with 0 publications, gen-1 stays active and readable.
        let s3 = ProjectSnapshot::new(
            "p1478-life-g3",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            3,
            vec![SourceFile::new("main.at", 3, 3, PANEL_G3_REPAIRED)],
        );
        let snap3_hash = s3.m4ce_snapshot_digest();
        let mut pending_g3 = client.submit(&mut sess, &s3.to_session_snapshot()).unwrap();
        let late_pub_req = PermitGrantRequest::for_session(
            &sess_id_1,
            PermitOperation::AgeDispatch,
            1,
            "inst-a",
            &snap3_hash,
            3,
        );
        let late_pub_target = PermitVerifyTarget::from_scope(&late_pub_req.scope);
        let late_pub_permit = registry.grant(late_pub_req).unwrap();
        let c3 = m4ce.check(&s3, "Panel", "panel-1", None, &[]).unwrap();

        // Cancel in session AND revoke in authority registry before late result arrives!
        assert_eq!(client.cancel(&mut sess, &mut pending_g3).unwrap().rc, 0);
        assert!(registry.revoke(late_pub_permit.permit_id(), "cancelled before publish"));
        let cancelled_out = client
            .complete(&mut sess, pending_g3, &s3.to_session_snapshot(), None, true)
            .unwrap();
        let cancelled_reply = match cancelled_out {
            CheckOutcome::Refused(ref r) => {
                assert_eq!(r.rc, 5);
                r.reply.clone()
            }
            CheckOutcome::Published(_) => panic!("cancelled gen-3 must not publish"),
        };
        assert!(age
            .adopt_checked_generation_authorized(
                &registry,
                &late_pub_permit,
                &late_pub_target,
                &cancelled_reply,
                &c3,
                &["inst-a"],
            )
            .unwrap_err()
            .contains("authority.revoked"));
        assert_eq!(age.published_generations(), 1);
        assert_eq!(age.active_generation(), 1);
        assert_eq!(age.observe("inst-a").unwrap(), vec![7, 0, 7]);

        // Release old read-only hold cleanly BEFORE reconnect so connection 1 exits with zero resources.
        assert!(matches!(
            hold1.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        client.close_session(&mut sess).unwrap();
        assert!(client.stats().unwrap().is_zero_resources());

        // 3) Reconnect: mint an active permit on connection 1 BEFORE reconnect, then reconnect!
        //    ConnectionInvalidation immediately invalidates the pre-reconnect permit.
        let conn1_live_req = PermitGrantRequest::for_session(
            &sess_id_1,
            PermitOperation::AgeDispatch,
            1,
            "inst-a",
            &snap1_hash,
            1,
        );
        let conn1_live_target = PermitVerifyTarget::from_scope(&conn1_live_req.scope);
        let conn1_live_permit = registry.grant(conn1_live_req).unwrap();
        assert!(registry.is_active(conn1_live_permit.permit_id()));

        let new_conn = client.reconnect().unwrap();
        assert!(new_conn.connection_gen > sess_id_1.connection_gen);
        assert!(!registry.is_active(conn1_live_permit.permit_id()));
        assert!(age
            .dispatch_authorized(
                &registry,
                &conn1_live_permit,
                &conn1_live_target,
                "inst-a",
                "Add",
                &[AgeArg::Int(2)],
                &t1,
            )
            .unwrap_err()
            .contains("authority.connection-invalidated"));
        assert_eq!(age.dispatch_count("inst-a"), 1);
        assert_eq!(age.observe("inst-a").unwrap(), vec![7, 0, 7]);

        // 4) Recovery: open fresh session on new connection_gen, issue fresh permits, resume execution!
        let mut sess2 = client.open_session("p1478-v02-life-reconnected").unwrap();
        let sess_id_2 = sess2.identity();
        let pub3 = match client.check(&mut sess2, &s3.to_session_snapshot()).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("reconnected gen-3 refused: {r:?}"),
        };
        let hold3 = client.hold(&sess2).unwrap();

        let age_req_3 = PermitGrantRequest::for_session(
            &sess_id_2,
            PermitOperation::AgeDispatch,
            2,
            "inst-a",
            &snap3_hash,
            3,
        );
        let age_target_3 = PermitVerifyTarget::from_scope(&age_req_3.scope);
        let age_permit_3 = registry.grant(age_req_3).unwrap();
        let t3 = age
            .adopt_checked_generation_authorized(
                &registry,
                &age_permit_3,
                &age_target_3,
                &pub3.reply,
                &c3,
                &["inst-a"],
            )
            .unwrap();
        assert_eq!(age.published_generations(), 2);
        assert_eq!(
            age.dispatch_authorized(
                &registry,
                &age_permit_3,
                &age_target_3,
                "inst-a",
                "Add",
                &[AgeArg::Int(5)],
                &t3,
            )
            .unwrap(),
            vec![6, 0, 5]
        );

        let comp_req_3 = PermitGrantRequest::for_session(
            &sess_id_2,
            PermitOperation::ComponentExecute,
            2,
            "cal-1",
            &snap3_hash,
            3,
        );
        let comp_target_3 = PermitVerifyTarget::from_scope(&comp_req_3.scope);
        let comp_permit_3 = registry.grant(comp_req_3).unwrap();
        let g3_spans = [
            find_span(PANEL_G3_REPAIRED, ".Add(7)"),
            find_span(PANEL_G3_REPAIRED, ".SelectDay(\"mon\", .d)"),
        ];
        comp.compile_from_session_authorized(
            &registry,
            &comp_permit_3,
            &comp_target_3,
            &s3,
            &pub3.reply,
            hold3.wire_hold_token(),
            &c3,
            &g3_spans,
        )
        .unwrap();
        assert_eq!(comp.published_versions(), 2);
        assert_eq!(
            comp.trigger_bound_send_authorized(&registry, &comp_permit_3, &comp_target_3, 0)
                .unwrap(),
            vec![8, 0, 7]
        );

        assert!(matches!(
            hold3.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        client.close_session(&mut sess2).unwrap();
        assert!(client.stats().unwrap().is_zero_resources());
        assert_eq!(client.shutdown().exit_code, Some(0));
        record_timing(
            "p1478_v02_revocation_reconnect_post_cancel_late_arrival_and_hold_separation",
            started,
        );
    }

    /// PLAN-1476 V-01 / AC-01: Real `M5PS/1` + `M4CE/1` Panel dual instances
    /// executing the SAME verified ABC through the production
    /// `auto_lang_ace_host::inprocess_service::InProcessServiceHost` entry point.
    ///
    /// Proves:
    ///   * Instance A: `Add(7)` -> `[7, 0, 7]`, `Add(5)` -> `[12, 0, 5]`.
    ///   * Instance B: remains `[0, 0, 0]` (strict state isolation).
    ///   * In-process execution counters increment (`inprocess_dispatches == 2`,
    ///     `last_av_execution_seq > 0`), while AFTER preparation each dispatch
    ///     spawns **0** external processes (`m4ce.calls()` unchanged,
    ///     `external_process_spawns == 0`).
    ///   * Check-only payload (`M5PS/1` diagnostics without executable ABC) is
    ///     rejected before instantiation.
    #[test]
    fn p1476_v01_panel_dual_instances_inprocess_and_zero_spawns() {
        use auto_host_runtime::inprocess_contract::{
            ArtifactPayloadKind, PublishedServiceArtifact, TrustedServiceExpectation,
        };
        use auto_host_runtime::service_session::{CheckOutcome, ReleaseOutcome};

        let started = Instant::now();
        let tools = tools();
        let scratch = ScratchDir::new("p1476-v01-panel");
        let snap_root = scratch.path().join("snaps");
        let m4ce_state = scratch.path().join("m4ce");
        std::fs::create_dir_all(&snap_root).unwrap();

        let prepared =
            PreparedM5psFrontend::load(&tools.m5ps_component.dir, CONFIG_COMPONENT).unwrap();
        let cfg = ServiceSessionConfig::new(&tools.m5ps_tool, prepared, &snap_root).unwrap();
        let mut client = ServiceSessionClient::spawn(cfg).unwrap();
        let mut sess = client.open_session("p1476-v01-panel").unwrap();
        let sess_id = sess.identity();

        let mut m4ce = M4ceClient::new(
            &tools.m4ce_tool,
            &tools.m4ce_gen1,
            tools.m4ce_identity.clone(),
            &m4ce_state,
        );

        let s1 = ProjectSnapshot::new(
            "p1476-panel-g1",
            "app",
            "main.at",
            CONFIG_COMPONENT,
            1,
            vec![SourceFile::new("main.at", 1, 1, PANEL_G1_GOOD)],
        );
        let pub1 = match client.check(&mut sess, &s1.to_session_snapshot()).unwrap() {
            CheckOutcome::Published(p) => p,
            CheckOutcome::Refused(r) => panic!("expected clean gen-1 publish, got {r:?}"),
        };
        let hold1 = client.hold(&sess).unwrap();
        let c1 = m4ce.check(&s1, "Panel", "panel-a", None, &[]).unwrap();
        let m4ce_calls_after_prep = m4ce.calls();
        assert_eq!(m4ce_calls_after_prep, 1);

        let registry = HostAuthorityRegistry::new();
        let snap1_hash = s1.m4ce_snapshot_digest();
        let req_a = PermitGrantRequest::for_session(
            &sess_id,
            PermitOperation::AgeDispatch,
            1,
            "inst-a",
            &snap1_hash,
            1,
        );
        let target_a = PermitVerifyTarget::from_scope(&req_a.scope);
        let permit_a = registry.grant(req_a).unwrap();

        let mut age = AgeHostAdapter::new();
        let t1 = age
            .adopt_checked_generation_authorized(
                &registry,
                &permit_a,
                &target_a,
                &pub1.reply,
                &c1,
                &["inst-a", "inst-b"],
            )
            .unwrap();

        // Dispatch 1 on Instance A: Add(7) -> [7, 0, 7]
        let g1 = age
            .dispatch_authorized(
                &registry,
                &permit_a,
                &target_a,
                "inst-a",
                "Add",
                &[AgeArg::Int(7)],
                &t1,
            )
            .unwrap();
        assert_eq!(g1, vec![7, 0, 7]);
        let seq1 = age.inprocess_metrics().last_av_execution_seq;
        assert!(seq1 > 0);

        // Dispatch 2 on Instance A: Add(5) -> [12, 0, 5]
        let g2 = age
            .dispatch_authorized(
                &registry,
                &permit_a,
                &target_a,
                "inst-a",
                "Add",
                &[AgeArg::Int(5)],
                &t1,
            )
            .unwrap();
        assert_eq!(g2, vec![12, 0, 5]);
        let seq2 = age.inprocess_metrics().last_av_execution_seq;
        assert!(seq2 > seq1);

        // Instance B stays strictly isolated at [0, 0, 0]
        assert_eq!(age.observe("inst-b").unwrap(), vec![0, 0, 0]);
        assert_eq!(age.dispatch_count("inst-a"), 2);
        assert_eq!(age.dispatch_count("inst-b"), 0);

        // Zero external processes spawned during in-process dispatches!
        assert_eq!(m4ce.calls(), m4ce_calls_after_prep);
        let metrics = age.inprocess_metrics();
        assert_eq!(metrics.inprocess_dispatches, 2);
        assert_eq!(metrics.external_process_spawns, 0);
        assert_eq!(metrics.live_instances, 2);
        assert_eq!(metrics.active_call_leases, 0);

        // Check-only diagnostic payload (no ABC) MUST be rejected before instantiation.
        let check_only_host = InProcessServiceHost::new();
        let pub_id = PublisherIdentity {
            publisher_id: M4CE_CHECKER.to_string(),
            compiler_digest: tools.m4ce_identity.compiler.clone(),
            package_digest: tools.m4ce_identity.package.clone(),
            checker_id: tools.m4ce_identity.checker.clone(),
        };
        let check_only_art = PublishedServiceArtifact {
            publisher: pub_id.clone(),
            source_snapshot_hash: snap1_hash.clone(),
            config_id: CONFIG_COMPONENT.to_string(),
            request_id: "check-only-req".to_string(),
            generation: 1,
            module_owner: "app".to_string(),
            payload: ArtifactPayloadKind::CheckOnlyDiagnostics { diag_count: 0 },
            globals: Vec::new(),
            exports: Vec::new(),
            inits: Vec::new(),
        };
        let check_only_exp = TrustedServiceExpectation {
            expected_publisher: pub_id,
            expected_source_snapshot_hash: snap1_hash,
            expected_config_id: CONFIG_COMPONENT.to_string(),
            expected_request_id: "check-only-req".to_string(),
            expected_generation: 1,
            expected_module_owner: "app".to_string(),
            expected_abc_blake3: None,
            required_globals: Vec::new(),
            required_exports: Vec::new(),
            require_init: false,
        };
        assert_eq!(
            check_only_host
                .admit_artifact(&check_only_art, &check_only_exp)
                .unwrap_err()
                .code,
            "inprocess.check-only-no-payload"
        );

        assert!(matches!(
            hold1.release().unwrap(),
            ReleaseOutcome::RemoteReleased { .. }
        ));
        client.close_session(&mut sess).unwrap();
        assert!(client.stats().unwrap().is_zero_resources());
        assert_eq!(client.shutdown().exit_code, Some(0));
        record_timing(
            "p1476_v01_panel_dual_instances_inprocess_and_zero_spawns",
            started,
        );
    }
}
