//! PLAN-1460 (M5): standalone research command verifying ACE implementation
//! selection (`--ace-impl=rust|auto`), parent-to-child identity passthrough,
//! orthogonal axis recording, fail-closed isolation, and explicit restore.
//!
//! Architecture & boundary:
//! - Lives in `auto-lang-ace-host/examples/` with ZERO Cargo dependency on
//!   `ace-aac-syntax-conformance` or any AACE research/test crate.
//! - Parses `--ace-impl` ONCE at the parent entry via `auto_host_runtime`.
//!   Omitted defaults to RACE (`rust`); unknown/empty/duplicate/conflicting
//!   values fail closed before spawning any child.
//! - Spawns real child processes (`race-child` / `aace-child`), passing the
//!   explicit implementation identity on argv and `AUTO_ACE_IMPL`. Children
//!   strictly validate the identity and reject missing, conflicting, or
//!   mismatched identities.
//! - RACE (`rust`) executes `auto_lang_ace_host::install()` +
//!   `auto_host_runtime::check_ace_project` with zero AACE visibility.
//! - AACE (`auto`) invokes the prepared external `m4-project-check` binary
//!   over `M4PC/1` stdin/stdout framing against a prepared generated frontend
//!   directory.
//! - Never compiles tools inside tests or at runtime; missing prepared tools
//!   fail with a named error and zero launch of the other implementation.

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use auto_host_runtime::{
    check_ace_project, packages_capabilities, parse_ace_engine, parse_ace_impl_with_env,
    parse_gen1_build_mode, verify_child_ace_impl, AceCheckOutcome, AceCheckRequest,
    AceEngineChoice, AceGen1BuildMode, AceImplChoice, AceImplError, AceImplExecutionIdentity,
    AceImplOrigin, AceModuleSpec, ACE_IMPL_ENV, ACE_IMPL_FLAG,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const EXIT_OK: i32 = 0;
const EXIT_REJECTED: i32 = 2;
const EXIT_FAILED: i32 = 3;

const M4PC_PROTOCOL: &str = "M4PC/1";
const TOOL_NAME_RACE: &str = "m5-ace-impl:race-child";
const TOOL_NAME_AACE: &str = "m4-project-check";
const DEFAULT_PACKAGE: &str = "ws";
const DEFAULT_ENTRY: &str = "main.at";
const DEFAULT_RACE_FRONTEND_CONFIG: &str = "race-packages-v1";
const DEFAULT_AACE_FRONTEND_CONFIG: &str = "rules-v1";
const DEFAULT_RACE_PROFILE: &str = "auto-source";
const DEFAULT_RACE_GENERATION: &str = "gen0-race";
const DEFAULT_AACE_GENERATION: &str = "gen1-aace";
const DEFAULT_RACE_ABI: &str = "aapcs64/linux-gnu";
const DEFAULT_AACE_ABI: &str = "av-value/1";

const SAMPLE_VALID_MAIN: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
const SAMPLE_VALID_UTIL: &str = "pub fn hello() int { return 42 }\n";
const SAMPLE_INVALID_BIND_UTIL: &str = "pub fn hello() int { return nosuch }\n";
const SAMPLE_INVALID_SYNTAX_MAIN: &str = "use ws.util.hello\nfn main() int { return hello(\n";

static SNAP_SEQ: AtomicU64 = AtomicU64::new(0);

fn host_target_triple() -> &'static str {
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    {
        "aarch64-unknown-linux-gnu"
    }
    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(not(any(
        all(target_arch = "aarch64", target_os = "linux"),
        all(target_arch = "x86_64", target_os = "linux"),
        all(target_arch = "x86_64", target_os = "windows")
    )))]
    {
        "unknown-target"
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Fast deterministic executable fingerprint: SHA-256 over file length plus
/// the first 64 KiB and last 64 KiB of the binary. Runs in <1 ms even on large
/// unstripped debug binaries while remaining sensitive to build/header/tail changes.
fn file_sha256_prefix(path: &Path) -> Result<String, String> {
    const WINDOW: usize = 64 * 1024;
    let mut file = fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let len = file
        .metadata()
        .map_err(|e| format!("stat {}: {e}", path.display()))?
        .len();
    let mut hasher = Sha256::new();
    hasher.update(b"tool-fp/1:");
    hasher.update(len.to_le_bytes());

    let mut head = vec![0u8; (len as usize).min(WINDOW)];
    file.read_exact(&mut head)
        .map_err(|e| format!("read head {}: {e}", path.display()))?;
    hasher.update(&head);

    if len > WINDOW as u64 {
        let tail_len = (len as usize).min(WINDOW);
        file.seek(SeekFrom::End(-(tail_len as i64)))
            .map_err(|e| format!("seek tail {}: {e}", path.display()))?;
        let mut tail = vec![0u8; tail_len];
        file.read_exact(&mut tail)
            .map_err(|e| format!("read tail {}: {e}", path.display()))?;
        hasher.update(&tail);
    }

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex[..16].to_string())
}

fn canonical_display(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// Shared data structures (JSON reports, cache artifacts, session handles)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SourceFile {
    name: String,
    content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CheckSpan {
    start: u64,
    end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CheckDiag {
    file: String,
    stage: String,
    code: String,
    message: String,
    span: Option<CheckSpan>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct LaunchCounters {
    rust: u64,
    auto: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ErrorRecord {
    code: String,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ChildReport {
    ok: bool,
    child_pid: u32,
    child_argv: Vec<String>,
    verified_impl: Option<AceImplChoice>,
    engine: String,
    frontend_config: String,
    tool_name: String,
    tool_source: String,
    tool_version: String,
    package_id: String,
    profile: String,
    aace_tool_argv: Vec<String>,
    verdict: Option<String>,
    diagnostics: Vec<CheckDiag>,
    declarations_count: usize,
    error: Option<ErrorRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ParentReport {
    ok: bool,
    ace_impl: Option<AceImplChoice>,
    origin: Option<AceImplOrigin>,
    engine: String,
    gen1_build_mode: String,
    frontend_config: String,
    parent_argv: Vec<String>,
    child_argv: Vec<String>,
    aace_tool_argv: Vec<String>,
    identity: Option<AceImplExecutionIdentity>,
    isolation_key: Option<String>,
    source_digest: Option<String>,
    launch_counts: LaunchCounters,
    verdict: Option<String>,
    diagnostics: Vec<CheckDiag>,
    restored: bool,
    cache_path: Option<String>,
    cache_event: String,
    session_event: String,
    elapsed_ms: u64,
    error: Option<ErrorRecord>,
}

impl ParentReport {
    fn failure(
        parent_argv: Vec<String>,
        ace_impl: Option<AceImplChoice>,
        origin: Option<AceImplOrigin>,
        engine: &str,
        gen1_build_mode: &str,
        frontend_config: &str,
        launch_counts: LaunchCounters,
        code: impl Into<String>,
        message: impl Into<String>,
        elapsed_ms: u64,
    ) -> Self {
        ParentReport {
            ok: false,
            ace_impl,
            origin,
            engine: engine.to_string(),
            gen1_build_mode: gen1_build_mode.to_string(),
            frontend_config: frontend_config.to_string(),
            parent_argv,
            child_argv: Vec::new(),
            aace_tool_argv: Vec::new(),
            identity: None,
            isolation_key: None,
            source_digest: None,
            launch_counts,
            verdict: None,
            diagnostics: Vec::new(),
            restored: false,
            cache_path: None,
            cache_event: "none".to_string(),
            session_event: "none".to_string(),
            elapsed_ms,
            error: Some(ErrorRecord {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CacheArtifactBody {
    identity: AceImplExecutionIdentity,
    isolation_key: String,
    source_digest: String,
    verdict: String,
    diagnostics: Vec<CheckDiag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CacheArtifact {
    body: CacheArtifactBody,
    artifact_sha256: String,
}

impl CacheArtifact {
    fn seal(body: CacheArtifactBody) -> Result<Self, String> {
        let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
        let artifact_sha256 = sha256_hex(&bytes);
        Ok(CacheArtifact {
            body,
            artifact_sha256,
        })
    }

    fn verify_integrity(&self) -> Result<(), AceImplError> {
        let bytes = serde_json::to_vec(&self.body)
            .map_err(|e| AceImplError::new("ace.cache/corrupt", format!("serialize body: {e}")))?;
        let expected = sha256_hex(&bytes);
        if expected != self.artifact_sha256 {
            return Err(AceImplError::new(
                "ace.cache/corrupt",
                format!(
                    "artifact integrity mismatch: expected `{expected}`, found `{}`",
                    self.artifact_sha256
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SessionHandleBody {
    session_id: String,
    session_token: u64,
    generation_seq: u64,
    active: bool,
    identity: AceImplExecutionIdentity,
    last_verdict: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SessionHandle {
    body: SessionHandleBody,
    handle_sha256: String,
}

impl SessionHandle {
    fn seal(body: SessionHandleBody) -> Result<Self, String> {
        let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
        let handle_sha256 = sha256_hex(&bytes);
        Ok(SessionHandle {
            body,
            handle_sha256,
        })
    }

    fn verify_integrity(&self) -> Result<(), AceImplError> {
        let bytes = serde_json::to_vec(&self.body).map_err(|e| {
            AceImplError::new("ace.session/corrupt", format!("serialize body: {e}"))
        })?;
        let expected = sha256_hex(&bytes);
        if expected != self.handle_sha256 {
            return Err(AceImplError::new(
                "ace.session/corrupt",
                format!(
                    "session handle integrity mismatch: expected `{expected}`, found `{}`",
                    self.handle_sha256
                ),
            ));
        }
        Ok(())
    }
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        SNAP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&tmp, &bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {} -> {}: {e}", tmp.display(), path.display())
    })
}

fn source_files_digest(package: &str, entry: &str, files: &[SourceFile]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"pkg=");
    hasher.update(package.as_bytes());
    hasher.update(b"\nentry=");
    hasher.update(entry.as_bytes());
    hasher.update(b"\n");
    for f in files {
        hasher.update(b"file=");
        hasher.update(f.name.as_bytes());
        hasher.update(b"\nlen=");
        hasher.update((f.content.len() as u64).to_le_bytes());
        hasher.update(f.content.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn load_sources(
    sample: Option<&str>,
    source_dir: Option<&Path>,
    entry: &str,
) -> Result<Vec<SourceFile>, AceImplError> {
    if let Some(dir) = source_dir {
        let mut files = Vec::new();
        let entries = fs::read_dir(dir).map_err(|e| {
            AceImplError::new(
                "ace.source/read-dir",
                format!("cannot read source dir {}: {e}", dir.display()),
            )
        })?;
        for item in entries {
            let item = item.map_err(|e| {
                AceImplError::new("ace.source/read-dir", format!("read dir entry: {e}"))
            })?;
            let path = item.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("at") {
                let name = item.file_name().to_string_lossy().into_owned();
                let content = fs::read_to_string(&path).map_err(|e| {
                    AceImplError::new(
                        "ace.source/read-file",
                        format!("cannot read {}: {e}", path.display()),
                    )
                })?;
                files.push(SourceFile { name, content });
            }
        }
        files.sort_by(|a, b| {
            let a_entry = a.name == entry;
            let b_entry = b.name == entry;
            b_entry.cmp(&a_entry).then_with(|| a.name.cmp(&b.name))
        });
        if files.is_empty() {
            return Err(AceImplError::new(
                "ace.source/empty",
                format!("no `.at` files found in {}", dir.display()),
            ));
        }
        if !files.iter().any(|f| f.name == entry) {
            return Err(AceImplError::new(
                "ace.source/missing-entry",
                format!("entry `{entry}` not found in {}", dir.display()),
            ));
        }
        return Ok(files);
    }

    match sample.unwrap_or("valid") {
        "valid" => Ok(vec![
            SourceFile {
                name: "main.at".to_string(),
                content: SAMPLE_VALID_MAIN.to_string(),
            },
            SourceFile {
                name: "util.at".to_string(),
                content: SAMPLE_VALID_UTIL.to_string(),
            },
        ]),
        "invalid-bind" => Ok(vec![
            SourceFile {
                name: "main.at".to_string(),
                content: SAMPLE_VALID_MAIN.to_string(),
            },
            SourceFile {
                name: "util.at".to_string(),
                content: SAMPLE_INVALID_BIND_UTIL.to_string(),
            },
        ]),
        "invalid-syntax" => Ok(vec![
            SourceFile {
                name: "main.at".to_string(),
                content: SAMPLE_INVALID_SYNTAX_MAIN.to_string(),
            },
            SourceFile {
                name: "util.at".to_string(),
                content: SAMPLE_VALID_UTIL.to_string(),
            },
        ]),
        other => Err(AceImplError::new(
            "ace.source/unknown-sample",
            format!(
                "unknown sample `{other}`; expected `valid`, `invalid-bind`, or `invalid-syntax`"
            ),
        )),
    }
}

// ---------------------------------------------------------------------------
// M4PC/1 wire client (talks to prepared external `m4-project-check` process)
// ---------------------------------------------------------------------------

fn m4pc_escape(bytes: &[u8]) -> Vec<u8> {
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

fn m4pc_unescape(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied().ok_or("bad-escape")?;
        out.push(match next {
            b'\\' => b'\\',
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            _ => return Err("bad-escape"),
        });
        i += 2;
    }
    Ok(out)
}

fn m4pc_push_line(out: &mut Vec<u8>, fields: &[&[u8]]) {
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(b'\t');
        }
        out.extend(m4pc_escape(f));
    }
    out.push(b'\n');
}

fn m4pc_split_record(line: &[u8]) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < line.len() {
        match line[i] {
            b'\\' => {
                if i + 1 >= line.len() {
                    return Err("bad-escape".to_string());
                }
                i += 2;
            }
            b'\t' => {
                let raw = m4pc_unescape(&line[start..i]).map_err(|e| e.to_string())?;
                fields.push(String::from_utf8(raw).map_err(|_| "bad-utf8".to_string())?);
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let raw = m4pc_unescape(&line[start..]).map_err(|e| e.to_string())?;
    fields.push(String::from_utf8(raw).map_err(|_| "bad-utf8".to_string())?);
    Ok(fields)
}

fn build_m4pc_request_frame(
    req_id: &str,
    package: &str,
    entry: &str,
    config: &str,
    frontend_identity: &str,
    files: &[SourceFile],
) -> Vec<u8> {
    let mut body = Vec::new();
    m4pc_push_line(&mut body, &[b"version", b"1"]);
    m4pc_push_line(&mut body, &[b"request", req_id.as_bytes()]);
    m4pc_push_line(&mut body, &[b"package", package.as_bytes()]);
    m4pc_push_line(&mut body, &[b"entry", entry.as_bytes()]);
    m4pc_push_line(&mut body, &[b"config", config.as_bytes()]);
    m4pc_push_line(&mut body, &[b"frontend", frontend_identity.as_bytes()]);
    let count_s = files.len().to_string();
    m4pc_push_line(&mut body, &[b"files", count_s.as_bytes()]);
    for f in files {
        m4pc_push_line(
            &mut body,
            &[b"file", f.name.as_bytes(), b"1", b"1", f.content.as_bytes()],
        );
    }
    let mut frame = format!("{M4PC_PROTOCOL} request {}\n", body.len()).into_bytes();
    frame.extend_from_slice(&body);
    frame
}

#[derive(Debug)]
struct M4pcResponse {
    status: String,
    code: String,
    payload: Vec<u8>,
}

fn parse_m4pc_response(bytes: &[u8]) -> Result<M4pcResponse, String> {
    let header_end = bytes
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| "missing M4PC response header newline".to_string())?;
    let header = std::str::from_utf8(&bytes[..header_end])
        .map_err(|_| "non-utf8 M4PC response header".to_string())?;
    let parts: Vec<&str> = header.split(' ').collect();
    if parts.len() != 5 || parts[0] != M4PC_PROTOCOL {
        return Err(format!("malformed M4PC response header `{header}`"));
    }
    let status = parts[1].to_string();
    let code = parts[2].to_string();
    let len: usize = parts[3]
        .parse()
        .map_err(|_| format!("invalid M4PC payload length `{}`", parts[3]))?;
    let digest = parts[4];
    if !is_hex64(digest) {
        return Err(format!("invalid M4PC digest `{digest}`"));
    }
    let payload_start = header_end + 1;
    let payload_end = payload_start
        .checked_add(len)
        .ok_or_else(|| "payload length overflow".to_string())?;
    if payload_end > bytes.len() {
        return Err("truncated M4PC payload".to_string());
    }
    let payload = bytes[payload_start..payload_end].to_vec();
    let trailer = std::str::from_utf8(&bytes[payload_end..])
        .map_err(|_| "non-utf8 M4PC trailer".to_string())?;
    let want_trailer = format!("{M4PC_PROTOCOL} end {}\n", &digest[..16]);
    if trailer != want_trailer {
        return Err(format!(
            "M4PC trailer mismatch: expected `{want_trailer:?}`, got `{trailer:?}`"
        ));
    }
    Ok(M4pcResponse {
        status,
        code,
        payload,
    })
}

struct FrontendMeta {
    identity: String,
    config: String,
    profile: String,
    sources_digest: String,
}

fn profile_for_aace_config(config: &str) -> Option<&'static str> {
    match config {
        "rules-v1" => Some("aac"),
        "rules-age-component-v1" => Some("age-component"),
        "rules-age-package-v1" => Some("age-package"),
        _ => None,
    }
}

fn read_aace_frontend_meta(frontend_dir: &Path) -> Result<FrontendMeta, AceImplError> {
    if !frontend_dir.is_dir() {
        return Err(AceImplError::new(
            "ace.aace/frontend-missing",
            format!(
                "AACE frontend directory missing: {}",
                frontend_dir.display()
            ),
        ));
    }
    let manifest_path = frontend_dir.join("MANIFEST");
    let identity_path = frontend_dir.join("IDENTITY");
    let manifest = fs::read_to_string(&manifest_path).map_err(|_| {
        AceImplError::new(
            "ace.aace/frontend-missing",
            format!("missing MANIFEST in {}", frontend_dir.display()),
        )
    })?;
    let identity = fs::read_to_string(&identity_path)
        .map_err(|_| {
            AceImplError::new(
                "ace.aace/frontend-missing",
                format!("missing IDENTITY in {}", frontend_dir.display()),
            )
        })?
        .trim()
        .to_string();
    if !is_hex64(&identity) || !manifest.starts_with("m4pc-frontend/1\n") {
        return Err(AceImplError::new(
            "ace.aace/bundle-corrupt",
            format!("corrupt MANIFEST or IDENTITY in {}", frontend_dir.display()),
        ));
    }
    let mut config = "rules-v1".to_string();
    let mut sources_digest = String::new();
    for line in manifest.lines().skip(1) {
        if let Some((k, v)) = line.split_once('\t') {
            match k {
                "config" => config = v.to_string(),
                "sources" => sources_digest = v.to_string(),
                _ => {}
            }
        }
    }
    let Some(profile) = profile_for_aace_config(&config) else {
        return Err(AceImplError::new(
            "ace.aace/bundle-corrupt",
            format!("unknown config `{config}` in frontend MANIFEST"),
        ));
    };
    if !is_hex64(&sources_digest) {
        return Err(AceImplError::new(
            "ace.aace/bundle-corrupt",
            "missing or malformed sources digest in frontend MANIFEST",
        ));
    }
    Ok(FrontendMeta {
        identity,
        config,
        profile: profile.to_string(),
        sources_digest,
    })
}

fn parse_span_range(raw: &str) -> Option<CheckSpan> {
    let (s, e) = raw.split_once("..")?;
    let start = s.parse::<u64>().ok()?;
    let end = e.parse::<u64>().ok()?;
    Some(CheckSpan { start, end })
}

// ---------------------------------------------------------------------------
// Child entrypoints (strictly verify explicit implementation identity!)
// ---------------------------------------------------------------------------

fn extract_child_impl_arg(args: &[String]) -> Result<(Option<String>, Vec<String>), AceImplError> {
    let mut found: Option<String> = None;
    let mut rest = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(val) = a.strip_prefix("--ace-impl=") {
            if found.is_some() {
                return Err(AceImplError::new(
                    "ace.impl/duplicate",
                    "duplicate --ace-impl passed to child",
                ));
            }
            found = Some(val.to_string());
            i += 1;
            continue;
        }
        if a == ACE_IMPL_FLAG {
            let val = args.get(i + 1).ok_or_else(|| {
                AceImplError::new("ace.impl/missing-value", "missing value after --ace-impl")
            })?;
            if found.is_some() {
                return Err(AceImplError::new(
                    "ace.impl/duplicate",
                    "duplicate --ace-impl passed to child",
                ));
            }
            found = Some(val.clone());
            i += 2;
            continue;
        }
        rest.push(a.clone());
        i += 1;
    }
    Ok((found, rest))
}

fn emit_child(report: &ChildReport, exit_code: i32) -> i32 {
    if let Ok(json) = serde_json::to_string(report) {
        let _ = writeln!(std::io::stdout(), "{json}");
    }
    exit_code
}

fn cmd_race_child(raw_args: &[String]) -> i32 {
    let full_argv: Vec<String> = env::args().collect();
    let env_impl = env::var(ACE_IMPL_ENV).ok();
    let exe_path = env::current_exe().unwrap_or_else(|_| PathBuf::from("m5-ace-impl"));
    let tool_source = canonical_display(&exe_path);
    let tool_hash = file_sha256_prefix(&exe_path).unwrap_or_else(|_| "unknown".to_string());
    let tool_version = format!("race-host/{}+{tool_hash}", env!("CARGO_PKG_VERSION"));

    let fail = |code: &str, message: String, engine: &str, cfg: &str, exit: i32| {
        let rep = ChildReport {
            ok: false,
            child_pid: std::process::id(),
            child_argv: full_argv.clone(),
            verified_impl: None,
            engine: engine.to_string(),
            frontend_config: cfg.to_string(),
            tool_name: TOOL_NAME_RACE.to_string(),
            tool_source: tool_source.clone(),
            tool_version: tool_version.clone(),
            package_id: "race-builtin".to_string(),
            profile: DEFAULT_RACE_PROFILE.to_string(),
            aace_tool_argv: Vec::new(),
            verdict: None,
            diagnostics: Vec::new(),
            declarations_count: 0,
            error: Some(ErrorRecord {
                code: code.to_string(),
                message,
            }),
        };
        emit_child(&rep, exit)
    };

    let (cli_impl, rest) = match extract_child_impl_arg(raw_args) {
        Ok(v) => v,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                "av",
                DEFAULT_RACE_FRONTEND_CONFIG,
                EXIT_REJECTED,
            )
        }
    };
    let verified = match verify_child_ace_impl(
        cli_impl.as_deref(),
        env_impl.as_deref(),
        Some(AceImplChoice::Rust),
    ) {
        Ok(c) => c,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                "av",
                DEFAULT_RACE_FRONTEND_CONFIG,
                EXIT_REJECTED,
            )
        }
    };

    let mut engine_str = "av".to_string();
    let mut frontend_config = DEFAULT_RACE_FRONTEND_CONFIG.to_string();
    let mut package = DEFAULT_PACKAGE.to_string();
    let mut entry = DEFAULT_ENTRY.to_string();
    let mut sample: Option<String> = None;
    let mut source_dir: Option<PathBuf> = None;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--engine" => {
                engine_str = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--frontend-config" => {
                frontend_config = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--package" => {
                package = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--entry" => {
                entry = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--sample" => {
                sample = rest.get(i + 1).cloned();
                i += 2;
            }
            "--source-dir" => {
                source_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            other => {
                return fail(
                    "ace.cli/unknown-arg",
                    format!("race-child unknown argument `{other}`"),
                    &engine_str,
                    &frontend_config,
                    EXIT_REJECTED,
                );
            }
        }
    }

    let engine_choice = match parse_ace_engine(&engine_str) {
        Ok(c) => c,
        Err(m) => {
            return fail(
                "ace.engine/unknown",
                m,
                &engine_str,
                &frontend_config,
                EXIT_REJECTED,
            )
        }
    };
    let files = match load_sources(sample.as_deref(), source_dir.as_deref(), &entry) {
        Ok(f) => f,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                engine_choice.as_str(),
                &frontend_config,
                EXIT_REJECTED,
            )
        }
    };

    if let Err(e) = auto_lang_ace_host::install() {
        return fail(
            "ace.race/install-failed",
            e,
            engine_choice.as_str(),
            &frontend_config,
            EXIT_FAILED,
        );
    }

    let module_ids: Vec<String> = files
        .iter()
        .map(|f| f.name.trim_end_matches(".at").to_string())
        .collect();
    let specs: Vec<AceModuleSpec<'_>> = files
        .iter()
        .zip(module_ids.iter())
        .map(|(f, id)| AceModuleSpec {
            package: &package,
            version: "1.0.0",
            id: id.as_str(),
            source: f.content.as_str(),
        })
        .collect();
    let entry_stem = entry.trim_end_matches(".at");
    let entry_module = format!("{package}::{entry_stem}");
    let caps = packages_capabilities();
    let req = AceCheckRequest::new(&specs, &entry_module, &caps);
    let report = check_ace_project(engine_choice, &req);

    match report.outcome {
        AceCheckOutcome::Clean => {
            let rep = ChildReport {
                ok: true,
                child_pid: std::process::id(),
                child_argv: full_argv,
                verified_impl: Some(verified),
                engine: report.engine.to_string(),
                frontend_config,
                tool_name: TOOL_NAME_RACE.to_string(),
                tool_source,
                tool_version,
                package_id: "race-builtin".to_string(),
                profile: DEFAULT_RACE_PROFILE.to_string(),
                aace_tool_argv: Vec::new(),
                verdict: Some("clean".to_string()),
                diagnostics: Vec::new(),
                declarations_count: report.declarations.len(),
                error: None,
            };
            emit_child(&rep, EXIT_OK)
        }
        AceCheckOutcome::Diagnostics(diags) => {
            let mapped: Vec<CheckDiag> = diags
                .into_iter()
                .map(|d| {
                    let file = d
                        .module
                        .split("::")
                        .last()
                        .map(|stem| format!("{stem}.at"))
                        .unwrap_or(d.module);
                    CheckDiag {
                        file,
                        stage: d.stage,
                        code: d.code,
                        message: d.message,
                        span: d.span.map(|s| CheckSpan {
                            start: s.start,
                            end: s.end,
                        }),
                    }
                })
                .collect();
            let rep = ChildReport {
                ok: true,
                child_pid: std::process::id(),
                child_argv: full_argv,
                verified_impl: Some(verified),
                engine: report.engine.to_string(),
                frontend_config,
                tool_name: TOOL_NAME_RACE.to_string(),
                tool_source,
                tool_version,
                package_id: "race-builtin".to_string(),
                profile: DEFAULT_RACE_PROFILE.to_string(),
                aace_tool_argv: Vec::new(),
                verdict: Some("diagnostics".to_string()),
                diagnostics: mapped,
                declarations_count: 0,
                error: None,
            };
            emit_child(&rep, EXIT_OK)
        }
        AceCheckOutcome::Cancelled => fail(
            "ace.race/cancelled",
            "RACE project check cancelled".to_string(),
            engine_choice.as_str(),
            &frontend_config,
            EXIT_FAILED,
        ),
        AceCheckOutcome::ResourceDenied { kind, message } => fail(
            &format!("ace.race/resource-{kind}"),
            message,
            engine_choice.as_str(),
            &frontend_config,
            EXIT_FAILED,
        ),
        AceCheckOutcome::Denied { code, message } => fail(
            &code,
            message,
            engine_choice.as_str(),
            &frontend_config,
            EXIT_REJECTED,
        ),
        AceCheckOutcome::HostFailure { code, message } => fail(
            &code,
            message,
            engine_choice.as_str(),
            &frontend_config,
            EXIT_FAILED,
        ),
    }
}

fn cmd_aace_child(raw_args: &[String]) -> i32 {
    let full_argv: Vec<String> = env::args().collect();
    let env_impl = env::var(ACE_IMPL_ENV).ok();

    let fail = |code: &str,
                message: String,
                engine: &str,
                cfg: &str,
                tool_src: &str,
                tool_ver: &str,
                pkg_id: &str,
                profile: &str,
                tool_argv: Vec<String>,
                exit: i32| {
        let rep = ChildReport {
            ok: false,
            child_pid: std::process::id(),
            child_argv: full_argv.clone(),
            verified_impl: None,
            engine: engine.to_string(),
            frontend_config: cfg.to_string(),
            tool_name: TOOL_NAME_AACE.to_string(),
            tool_source: tool_src.to_string(),
            tool_version: tool_ver.to_string(),
            package_id: pkg_id.to_string(),
            profile: profile.to_string(),
            aace_tool_argv: tool_argv,
            verdict: None,
            diagnostics: Vec::new(),
            declarations_count: 0,
            error: Some(ErrorRecord {
                code: code.to_string(),
                message,
            }),
        };
        emit_child(&rep, exit)
    };

    let (cli_impl, rest) = match extract_child_impl_arg(raw_args) {
        Ok(v) => v,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                "av",
                DEFAULT_AACE_FRONTEND_CONFIG,
                "",
                "",
                "",
                "",
                Vec::new(),
                EXIT_REJECTED,
            );
        }
    };
    let verified = match verify_child_ace_impl(
        cli_impl.as_deref(),
        env_impl.as_deref(),
        Some(AceImplChoice::Auto),
    ) {
        Ok(c) => c,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                "av",
                DEFAULT_AACE_FRONTEND_CONFIG,
                "",
                "",
                "",
                "",
                Vec::new(),
                EXIT_REJECTED,
            );
        }
    };

    let mut engine_str = "av".to_string();
    let mut frontend_config = DEFAULT_AACE_FRONTEND_CONFIG.to_string();
    let mut request_config: Option<String> = None;
    let mut package = DEFAULT_PACKAGE.to_string();
    let mut entry = DEFAULT_ENTRY.to_string();
    let mut sample: Option<String> = None;
    let mut source_dir: Option<PathBuf> = None;
    let mut aace_tool: Option<PathBuf> = None;
    let mut aace_frontend: Option<PathBuf> = None;
    let mut snap_root: Option<PathBuf> = None;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--engine" => {
                engine_str = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--frontend-config" => {
                frontend_config = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--aace-config" => {
                request_config = rest.get(i + 1).cloned();
                i += 2;
            }
            "--package" => {
                package = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--entry" => {
                entry = rest.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            "--sample" => {
                sample = rest.get(i + 1).cloned();
                i += 2;
            }
            "--source-dir" => {
                source_dir = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--aace-tool" => {
                aace_tool = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--aace-frontend" => {
                aace_frontend = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--snap-root" => {
                snap_root = rest.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            other => {
                return fail(
                    "ace.cli/unknown-arg",
                    format!("aace-child unknown argument `{other}`"),
                    &engine_str,
                    &frontend_config,
                    "",
                    "",
                    "",
                    "",
                    Vec::new(),
                    EXIT_REJECTED,
                );
            }
        }
    }

    let engine_choice = match parse_ace_engine(&engine_str) {
        Ok(c) => c,
        Err(m) => {
            return fail(
                "ace.engine/unknown",
                m,
                &engine_str,
                &frontend_config,
                "",
                "",
                "",
                "",
                Vec::new(),
                EXIT_REJECTED,
            );
        }
    };
    let effective_req_config = request_config.unwrap_or_else(|| frontend_config.clone());

    let Some(tool_path) = aace_tool else {
        return fail(
            "ace.aace/tool-missing",
            "AACE tool path (`--aace-tool`) was not supplied".to_string(),
            engine_choice.as_str(),
            &effective_req_config,
            "",
            "",
            "",
            "",
            Vec::new(),
            EXIT_FAILED,
        );
    };
    if !tool_path.is_file() {
        return fail(
            "ace.aace/tool-missing",
            format!("AACE tool does not exist: {}", tool_path.display()),
            engine_choice.as_str(),
            &effective_req_config,
            &tool_path.display().to_string(),
            "",
            "",
            "",
            Vec::new(),
            EXIT_FAILED,
        );
    }
    let tool_source = canonical_display(&tool_path);
    let tool_hash = match file_sha256_prefix(&tool_path) {
        Ok(h) => h,
        Err(m) => {
            return fail(
                "ace.aace/tool-unreadable",
                m,
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                "",
                "",
                "",
                Vec::new(),
                EXIT_FAILED,
            );
        }
    };
    let tool_version = format!("m4-project-check/1+{tool_hash}");

    let Some(frontend_dir) = aace_frontend else {
        return fail(
            "ace.aace/frontend-missing",
            "AACE prepared frontend directory (`--aace-frontend`) was not supplied".to_string(),
            engine_choice.as_str(),
            &effective_req_config,
            &tool_source,
            &tool_version,
            "",
            "",
            Vec::new(),
            EXIT_FAILED,
        );
    };
    let fe_meta = match read_aace_frontend_meta(&frontend_dir) {
        Ok(m) => m,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                "",
                "",
                Vec::new(),
                EXIT_FAILED,
            );
        }
    };

    let files = match load_sources(sample.as_deref(), source_dir.as_deref(), &entry) {
        Ok(f) => f,
        Err(e) => {
            return fail(
                &e.code,
                e.message,
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                Vec::new(),
                EXIT_REJECTED,
            );
        }
    };

    let mut aace_tool_argv = vec![
        tool_source.clone(),
        "check".to_string(),
        "--frontend".to_string(),
        canonical_display(&frontend_dir),
    ];
    let mut cmd = Command::new(&tool_path);
    cmd.arg("check").arg("--frontend").arg(&frontend_dir);
    if let Some(sr) = &snap_root {
        let sr_disp = canonical_display(sr);
        aace_tool_argv.push("--snap-root".to_string());
        aace_tool_argv.push(sr_disp);
        cmd.arg("--snap-root").arg(sr);
    }
    cmd.env(ACE_IMPL_ENV, verified.as_str())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return fail(
                "ace.aace/tool-spawn-failed",
                format!("failed to spawn {}: {e}", tool_path.display()),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    };

    let req_frame = build_m4pc_request_frame(
        "m5-ace-impl-req-1",
        &package,
        &entry,
        &effective_req_config,
        &fe_meta.identity,
        &files,
    );
    if let Some(mut stdin) = child.stdin.take() {
        if let Err(e) = stdin.write_all(&req_frame) {
            let _ = child.kill();
            let _ = child.wait();
            return fail(
                "ace.aace/wire-write",
                format!("failed to write M4PC/1 request: {e}"),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    }

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => {
            return fail(
                "ace.aace/tool-wait-failed",
                format!("failed waiting on AACE tool: {e}"),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    };

    let resp = match parse_m4pc_response(&output.stdout) {
        Ok(r) => r,
        Err(m) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return fail(
                "ace.aace/wire-malformed",
                format!("{m}; stderr={}", stderr.trim()),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    };

    if resp.status != "ok" {
        let mapped_code = match resp.code.as_str() {
            "config-mismatch" => "ace.aace/config-mismatch",
            "config-unknown" => "ace.aace/config-unknown",
            "frontend-unknown" => "ace.aace/frontend-unknown",
            "frontend-corrupt" => "ace.aace/bundle-corrupt",
            "frontend-missing" => "ace.aace/frontend-missing",
            "frontend-stale" => "ace.aace/frontend-stale",
            _ => "ace.aace/check-failed",
        };
        let exit = if resp.status == "rejected" {
            EXIT_REJECTED
        } else {
            EXIT_FAILED
        };
        return fail(
            mapped_code,
            format!(
                "AACE tool returned `{}` with code `{}`",
                resp.status, resp.code
            ),
            engine_choice.as_str(),
            &effective_req_config,
            &tool_source,
            &tool_version,
            &fe_meta.identity,
            &fe_meta.profile,
            aace_tool_argv,
            exit,
        );
    }

    let payload_text = match std::str::from_utf8(&resp.payload) {
        Ok(s) => s,
        Err(_) => {
            return fail(
                "ace.aace/wire-malformed",
                "non-utf8 M4PC-AUTO/1 payload".to_string(),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    };

    let mut lines = payload_text.lines();
    if lines.next() != Some("M4PC-AUTO/1") {
        return fail(
            "ace.aace/wire-malformed",
            "missing M4PC-AUTO/1 payload header".to_string(),
            engine_choice.as_str(),
            &effective_req_config,
            &tool_source,
            &tool_version,
            &fe_meta.identity,
            &fe_meta.profile,
            aace_tool_argv,
            EXIT_FAILED,
        );
    }

    let mut kv = BTreeMap::<String, String>::new();
    let mut diags = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let fields = match m4pc_split_record(line.as_bytes()) {
            Ok(f) => f,
            Err(e) => {
                return fail(
                    "ace.aace/wire-malformed",
                    format!("bad payload record: {e}"),
                    engine_choice.as_str(),
                    &effective_req_config,
                    &tool_source,
                    &tool_version,
                    &fe_meta.identity,
                    &fe_meta.profile,
                    aace_tool_argv,
                    EXIT_FAILED,
                );
            }
        };
        match fields.first().map(String::as_str) {
            Some("diag") if fields.len() == 10 => {
                diags.push(CheckDiag {
                    file: fields[4].clone(),
                    stage: fields[2].clone(),
                    code: fields[3].clone(),
                    message: fields[9].clone(),
                    span: parse_span_range(&fields[5]),
                });
            }
            Some("unloc") if fields.len() == 6 => {
                diags.push(CheckDiag {
                    file: fields[5].clone(),
                    stage: fields[2].clone(),
                    code: fields[3].clone(),
                    message: fields[4].clone(),
                    span: None,
                });
            }
            Some(k) if fields.len() >= 2 => {
                kv.insert(k.to_string(), fields[1].clone());
            }
            _ => {}
        }
    }

    let observed_fe = kv.get("frontend").cloned().unwrap_or_default();
    if observed_fe != fe_meta.identity {
        return fail(
            "ace.aace/frontend-mismatch",
            format!(
                "AACE payload frontend `{observed_fe}` != manifest identity `{}`",
                fe_meta.identity
            ),
            engine_choice.as_str(),
            &effective_req_config,
            &tool_source,
            &tool_version,
            &fe_meta.identity,
            &fe_meta.profile,
            aace_tool_argv,
            EXIT_FAILED,
        );
    }
    let observed_sources = kv
        .get("tool-sources")
        .cloned()
        .unwrap_or_else(|| fe_meta.sources_digest.clone());
    let full_tool_version = format!(
        "{tool_version}@src:{}",
        &observed_sources[..16.min(observed_sources.len())]
    );
    let verdict = match kv.get("status").map(String::as_str) {
        Some("publish") => "clean".to_string(),
        Some("diagnostics") => "diagnostics".to_string(),
        other => {
            return fail(
                "ace.aace/wire-malformed",
                format!("unexpected AACE payload status `{other:?}`"),
                engine_choice.as_str(),
                &effective_req_config,
                &tool_source,
                &full_tool_version,
                &fe_meta.identity,
                &fe_meta.profile,
                aace_tool_argv,
                EXIT_FAILED,
            );
        }
    };

    let rep = ChildReport {
        ok: true,
        child_pid: std::process::id(),
        child_argv: full_argv,
        verified_impl: Some(verified),
        engine: engine_choice.as_str().to_string(),
        frontend_config: fe_meta.config,
        tool_name: TOOL_NAME_AACE.to_string(),
        tool_source,
        tool_version: full_tool_version,
        package_id: fe_meta.identity,
        profile: fe_meta.profile,
        aace_tool_argv,
        verdict: Some(verdict),
        diagnostics: diags,
        declarations_count: 0,
        error: None,
    };
    emit_child(&rep, EXIT_OK)
}

// ---------------------------------------------------------------------------
// Parent command: `check` & `session-close`
// ---------------------------------------------------------------------------

fn emit_parent(report: &ParentReport, record_out: Option<&Path>, exit_code: i32) -> i32 {
    if let Some(path) = record_out {
        let _ = atomic_write_json(path, report);
    }
    if let Ok(json) = serde_json::to_string_pretty(report) {
        let _ = writeln!(std::io::stdout(), "{json}");
    }
    exit_code
}

fn build_expected_identity(
    choice: AceImplChoice,
    engine: AceEngineChoice,
    gen1_mode: AceGen1BuildMode,
    frontend_config: &str,
    aace_tool: Option<&Path>,
    aace_frontend: Option<&Path>,
    generation: &str,
    target: &str,
    abi: &str,
) -> Result<AceImplExecutionIdentity, AceImplError> {
    match choice {
        AceImplChoice::Rust => {
            let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("m5-ace-impl"));
            let tool_source = canonical_display(&exe);
            let hash = file_sha256_prefix(&exe).unwrap_or_else(|_| "unknown".to_string());
            let tool_version = format!("race-host/{}+{hash}", env!("CARGO_PKG_VERSION"));
            Ok(AceImplExecutionIdentity::new(
                AceImplChoice::Rust,
                engine,
                gen1_mode,
                frontend_config,
                TOOL_NAME_RACE,
                tool_source,
                tool_version,
                "race-builtin",
                DEFAULT_RACE_PROFILE,
                generation,
                target,
                abi,
            ))
        }
        AceImplChoice::Auto => {
            let tool = aace_tool.ok_or_else(|| {
                AceImplError::new(
                    "ace.aace/tool-missing",
                    "AACE selected (`--ace-impl=auto`) but `--aace-tool` was not provided",
                )
            })?;
            if !tool.is_file() {
                return Err(AceImplError::new(
                    "ace.aace/tool-missing",
                    format!("AACE tool does not exist: {}", tool.display()),
                ));
            }
            let tool_source = canonical_display(tool);
            let tool_hash = file_sha256_prefix(tool)
                .map_err(|m| AceImplError::new("ace.aace/tool-unreadable", m))?;
            let fe_dir = aace_frontend.ok_or_else(|| {
                AceImplError::new(
                    "ace.aace/frontend-missing",
                    "AACE selected (`--ace-impl=auto`) but `--aace-frontend` was not provided",
                )
            })?;
            let fe_meta = read_aace_frontend_meta(fe_dir)?;
            let src_prefix = &fe_meta.sources_digest[..16.min(fe_meta.sources_digest.len())];
            let tool_version = format!("m4-project-check/1+{tool_hash}@src:{src_prefix}");
            Ok(AceImplExecutionIdentity::new(
                AceImplChoice::Auto,
                engine,
                gen1_mode,
                frontend_config,
                TOOL_NAME_AACE,
                tool_source,
                tool_version,
                fe_meta.identity,
                fe_meta.profile,
                generation,
                target,
                abi,
            ))
        }
    }
}

fn verify_cache_artifact(
    path: &Path,
    expected: &AceImplExecutionIdentity,
    source_digest: &str,
) -> Result<CacheArtifact, AceImplError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        AceImplError::new(
            "ace.cache/missing",
            format!("cannot read cache artifact {}: {e}", path.display()),
        )
    })?;
    let artifact: CacheArtifact = serde_json::from_str(&raw).map_err(|e| {
        AceImplError::new(
            "ace.cache/corrupt",
            format!("malformed cache artifact {}: {e}", path.display()),
        )
    })?;
    artifact.verify_integrity()?;
    artifact
        .body
        .identity
        .verify_compatible(expected, "ace.cache")?;
    if artifact.body.isolation_key != expected.isolation_key() {
        return Err(AceImplError::new(
            "ace.cache/key-mismatch",
            format!(
                "isolation key mismatch: expected `{}`, found `{}`",
                expected.isolation_key(),
                artifact.body.isolation_key
            ),
        ));
    }
    if artifact.body.source_digest != source_digest {
        return Err(AceImplError::new(
            "ace.cache/source-stale",
            format!(
                "source digest mismatch: expected `{source_digest}`, found `{}`",
                artifact.body.source_digest
            ),
        ));
    }
    Ok(artifact)
}

fn cmd_session_close(raw_args: &[String]) -> i32 {
    let mut handle_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < raw_args.len() {
        if raw_args[i] == "--session-handle" {
            handle_path = raw_args.get(i + 1).map(PathBuf::from);
            i += 2;
        } else {
            eprintln!("unknown option `{}` for session-close", raw_args[i]);
            return EXIT_REJECTED;
        }
    }
    let Some(path) = handle_path else {
        eprintln!("session-close requires --session-handle <path>");
        return EXIT_REJECTED;
    };
    let raw = match fs::read_to_string(&path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cannot read session handle {}: {e}", path.display());
            return EXIT_FAILED;
        }
    };
    let mut handle: SessionHandle = match serde_json::from_str(&raw) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("corrupt session handle {}: {e}", path.display());
            return EXIT_FAILED;
        }
    };
    if let Err(e) = handle.verify_integrity() {
        eprintln!("{e}");
        return EXIT_FAILED;
    }
    handle.body.active = false;
    let closed = match SessionHandle::seal(handle.body) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("seal closed session: {e}");
            return EXIT_FAILED;
        }
    };
    if let Err(e) = atomic_write_json(&path, &closed) {
        eprintln!("write closed session: {e}");
        return EXIT_FAILED;
    }
    EXIT_OK
}

fn cmd_check(raw_args: &[String]) -> i32 {
    let started = Instant::now();
    let parent_argv: Vec<String> = env::args().collect();
    let mut launches = LaunchCounters::default();

    // Parse `--record-out` early so even parse rejections can be recorded if requested.
    let mut record_out: Option<PathBuf> = None;
    for w in raw_args.windows(2) {
        if w[0] == "--record-out" {
            record_out = Some(PathBuf::from(&w[1]));
        }
    }

    // 1. Parse `--ace-impl` ONCE at entry using the neutral contract.
    let env_impl = env::var(ACE_IMPL_ENV).ok();
    let (selection, rest) = match parse_ace_impl_with_env(raw_args, env_impl.as_deref()) {
        Ok(v) => v,
        Err(e) => {
            let rep = ParentReport::failure(
                parent_argv,
                None,
                None,
                "av",
                "none",
                "",
                launches,
                e.code,
                e.message,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
        }
    };
    let choice = selection.choice;

    // 2. Parse remaining orthogonal options.
    let mut engine_str = "av".to_string();
    let mut gen1_mode_str: Option<String> = None;
    let mut frontend_config: Option<String> = None;
    let mut aace_config_override: Option<String> = None;
    let mut package = DEFAULT_PACKAGE.to_string();
    let mut entry = DEFAULT_ENTRY.to_string();
    let mut sample: Option<String> = None;
    let mut source_dir: Option<PathBuf> = None;
    let mut aace_tool: Option<PathBuf> = None;
    let mut aace_frontend: Option<PathBuf> = None;
    let mut snap_root: Option<PathBuf> = None;
    let mut cache_dir: Option<PathBuf> = None;
    let mut restore_from: Option<PathBuf> = None;
    let mut session_handle: Option<PathBuf> = None;
    let mut generation: Option<String> = None;
    let mut target: Option<String> = None;
    let mut abi: Option<String> = None;
    let mut forge_child_impl: Option<String> = None;

    let mut i = 0;
    while i < rest.len() {
        let take_next = |idx: usize, flag: &str| -> Result<String, AceImplError> {
            rest.get(idx + 1).cloned().ok_or_else(|| {
                AceImplError::new(
                    "ace.cli/missing-value",
                    format!("option `{flag}` requires a value"),
                )
            })
        };
        let res: Result<usize, AceImplError> = match rest[i].as_str() {
            "--engine" => take_next(i, "--engine").map(|v| {
                engine_str = v;
                2
            }),
            "--gen1-mode" => take_next(i, "--gen1-mode").map(|v| {
                gen1_mode_str = Some(v);
                2
            }),
            "--frontend-config" => take_next(i, "--frontend-config").map(|v| {
                frontend_config = Some(v);
                2
            }),
            "--aace-config" => take_next(i, "--aace-config").map(|v| {
                aace_config_override = Some(v);
                2
            }),
            "--package" => take_next(i, "--package").map(|v| {
                package = v;
                2
            }),
            "--entry" => take_next(i, "--entry").map(|v| {
                entry = v;
                2
            }),
            "--sample" => take_next(i, "--sample").map(|v| {
                sample = Some(v);
                2
            }),
            "--source-dir" => take_next(i, "--source-dir").map(|v| {
                source_dir = Some(PathBuf::from(v));
                2
            }),
            "--aace-tool" => take_next(i, "--aace-tool").map(|v| {
                aace_tool = Some(PathBuf::from(v));
                2
            }),
            "--aace-frontend" => take_next(i, "--aace-frontend").map(|v| {
                aace_frontend = Some(PathBuf::from(v));
                2
            }),
            "--snap-root" => take_next(i, "--snap-root").map(|v| {
                snap_root = Some(PathBuf::from(v));
                2
            }),
            "--cache-dir" => take_next(i, "--cache-dir").map(|v| {
                cache_dir = Some(PathBuf::from(v));
                2
            }),
            "--restore-from" => take_next(i, "--restore-from").map(|v| {
                restore_from = Some(PathBuf::from(v));
                2
            }),
            "--session-handle" => take_next(i, "--session-handle").map(|v| {
                session_handle = Some(PathBuf::from(v));
                2
            }),
            "--generation" => take_next(i, "--generation").map(|v| {
                generation = Some(v);
                2
            }),
            "--target" => take_next(i, "--target").map(|v| {
                target = Some(v);
                2
            }),
            "--abi" => take_next(i, "--abi").map(|v| {
                abi = Some(v);
                2
            }),
            "--forge-child-impl" => take_next(i, "--forge-child-impl").map(|v| {
                forge_child_impl = Some(v);
                2
            }),
            "--record-out" => take_next(i, "--record-out").map(|v| {
                record_out = Some(PathBuf::from(v));
                2
            }),
            other => Err(AceImplError::new(
                "ace.cli/unknown-arg",
                format!("unknown option `{other}`"),
            )),
        };
        match res {
            Ok(step) => i += step,
            Err(e) => {
                let rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    &engine_str,
                    gen1_mode_str.as_deref().unwrap_or("none"),
                    frontend_config.as_deref().unwrap_or(""),
                    launches,
                    e.code,
                    e.message,
                    started.elapsed().as_millis() as u64,
                );
                return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
            }
        }
    }

    let eff_gen1_mode_str = gen1_mode_str.as_deref().unwrap_or("none");
    let eff_frontend_cfg = frontend_config.unwrap_or_else(|| match choice {
        AceImplChoice::Rust => DEFAULT_RACE_FRONTEND_CONFIG.to_string(),
        AceImplChoice::Auto => DEFAULT_AACE_FRONTEND_CONFIG.to_string(),
    });
    let eff_generation = generation.unwrap_or_else(|| match choice {
        AceImplChoice::Rust => DEFAULT_RACE_GENERATION.to_string(),
        AceImplChoice::Auto => DEFAULT_AACE_GENERATION.to_string(),
    });
    let eff_target = target.unwrap_or_else(|| host_target_triple().to_string());
    let eff_abi = abi.unwrap_or_else(|| match choice {
        AceImplChoice::Rust => DEFAULT_RACE_ABI.to_string(),
        AceImplChoice::Auto => DEFAULT_AACE_ABI.to_string(),
    });

    let engine_choice = match parse_ace_engine(&engine_str) {
        Ok(c) => c,
        Err(m) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                &engine_str,
                eff_gen1_mode_str,
                &eff_frontend_cfg,
                launches,
                "ace.engine/unknown",
                m,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
        }
    };
    let gen1_mode = match parse_gen1_build_mode(eff_gen1_mode_str) {
        Ok(m) => m,
        Err(e) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                eff_gen1_mode_str,
                &eff_frontend_cfg,
                launches,
                e.code,
                e.message,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
        }
    };

    let files = match load_sources(sample.as_deref(), source_dir.as_deref(), &entry) {
        Ok(f) => f,
        Err(e) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                e.code,
                e.message,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
        }
    };
    let src_digest = source_files_digest(&package, &entry, &files);

    // 3. Build expected full execution/isolation identity BEFORE touching session/cache/child.
    let expected_identity = match build_expected_identity(
        choice,
        engine_choice,
        gen1_mode,
        &eff_frontend_cfg,
        aace_tool.as_deref(),
        aace_frontend.as_deref(),
        &eff_generation,
        &eff_target,
        &eff_abi,
    ) {
        Ok(id) => id,
        Err(e) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                e.code,
                e.message,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
        }
    };
    let iso_key = expected_identity.isolation_key();

    // 4. Validate existing session handle (if supplied) BEFORE any child launch.
    let mut existing_session: Option<SessionHandle> = None;
    if let Some(ref handle_path) = session_handle {
        if handle_path.exists() {
            let raw = match fs::read_to_string(handle_path) {
                Ok(s) => s,
                Err(e) => {
                    let rep = ParentReport::failure(
                        parent_argv,
                        Some(choice),
                        Some(selection.origin),
                        engine_choice.as_str(),
                        gen1_mode.as_str(),
                        &eff_frontend_cfg,
                        launches,
                        "ace.session/unreadable",
                        format!("read {}: {e}", handle_path.display()),
                        started.elapsed().as_millis() as u64,
                    );
                    return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
                }
            };
            let handle: SessionHandle = match serde_json::from_str(&raw) {
                Ok(h) => h,
                Err(e) => {
                    let rep = ParentReport::failure(
                        parent_argv,
                        Some(choice),
                        Some(selection.origin),
                        engine_choice.as_str(),
                        gen1_mode.as_str(),
                        &eff_frontend_cfg,
                        launches,
                        "ace.session/corrupt",
                        format!("malformed session handle: {e}"),
                        started.elapsed().as_millis() as u64,
                    );
                    return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
                }
            };
            if let Err(e) = handle.verify_integrity() {
                let mut rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    e.code,
                    e.message,
                    started.elapsed().as_millis() as u64,
                );
                rep.session_event = "refused".to_string();
                return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
            }
            if !handle.body.active {
                let mut rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    "ace.session/stale-handle",
                    format!(
                        "session `{}` (token {}) is closed/stale and cannot be reused",
                        handle.body.session_id, handle.body.session_token
                    ),
                    started.elapsed().as_millis() as u64,
                );
                rep.session_event = "refused:stale".to_string();
                return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
            }
            if let Err(e) = handle
                .body
                .identity
                .verify_compatible(&expected_identity, "ace.session")
            {
                let mut rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    e.code.clone(),
                    e.message,
                    started.elapsed().as_millis() as u64,
                );
                rep.session_event = format!("refused:{}", e.code);
                return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
            }
            existing_session = Some(handle);
        }
    }

    // 5. Explicit restore path (V-03): verifies every axis + source + integrity,
    //    reuses ONLY matching verified artifact with ZERO child launches!
    if let Some(ref restore_path) = restore_from {
        return match verify_cache_artifact(restore_path, &expected_identity, &src_digest) {
            Ok(artifact) => {
                let rep = ParentReport {
                    ok: true,
                    ace_impl: Some(choice),
                    origin: Some(selection.origin),
                    engine: engine_choice.as_str().to_string(),
                    gen1_build_mode: gen1_mode.as_str().to_string(),
                    frontend_config: eff_frontend_cfg,
                    parent_argv,
                    child_argv: Vec::new(),
                    aace_tool_argv: Vec::new(),
                    identity: Some(expected_identity),
                    isolation_key: Some(iso_key),
                    source_digest: Some(src_digest),
                    launch_counts: launches,
                    verdict: Some(artifact.body.verdict),
                    diagnostics: artifact.body.diagnostics,
                    restored: true,
                    cache_path: Some(canonical_display(restore_path)),
                    cache_event: "restored".to_string(),
                    session_event: "none".to_string(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    error: None,
                };
                emit_parent(&rep, record_out.as_deref(), EXIT_OK)
            }
            Err(e) => {
                let mut rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    e.code.clone(),
                    e.message,
                    started.elapsed().as_millis() as u64,
                );
                rep.identity = Some(expected_identity);
                rep.isolation_key = Some(iso_key);
                rep.source_digest = Some(src_digest);
                rep.cache_path = Some(restore_path.display().to_string());
                rep.cache_event = format!("refused:{}", e.code);
                emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED)
            }
        };
    }

    // 6. Inspect partitioned cache slot if `--cache-dir` is given: refuse any
    //    injected/mismatched artifact WITHOUT reading it; never cross-read.
    let cache_slot_path = cache_dir.as_ref().map(|root| {
        root.join(choice.as_str())
            .join(&iso_key)
            .join("check-cache.json")
    });
    let mut cache_event = "none".to_string();
    if let Some(ref slot) = cache_slot_path {
        if slot.exists() {
            if let Err(e) = verify_cache_artifact(slot, &expected_identity, &src_digest) {
                let mut rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    e.code.clone(),
                    e.message,
                    started.elapsed().as_millis() as u64,
                );
                rep.identity = Some(expected_identity);
                rep.isolation_key = Some(iso_key);
                rep.source_digest = Some(src_digest);
                rep.cache_path = Some(slot.display().to_string());
                rep.cache_event = format!("refused:{}", e.code);
                return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
            }
        }
    }

    // 7. Spawn the REAL selected implementation child process (incrementing ONLY
    //    the selected implementation's launch counter!).
    let self_exe = match env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                "ace.host/current-exe",
                format!("cannot locate current executable: {e}"),
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
        }
    };

    let mut child_cmd = Command::new(&self_exe);
    let subcmd = match choice {
        AceImplChoice::Rust => {
            launches.rust += 1;
            "race-child"
        }
        AceImplChoice::Auto => {
            launches.auto += 1;
            "aace-child"
        }
    };
    let mut child_argv = vec![canonical_display(&self_exe), subcmd.to_string()];
    child_cmd.arg(subcmd);

    // Explicit identity passthrough (or deliberate V-02 fault injection).
    match forge_child_impl.as_deref() {
        None => {
            child_cmd.arg(choice.cli_arg());
            child_argv.push(choice.cli_arg().to_string());
            child_cmd.env(ACE_IMPL_ENV, choice.as_str());
        }
        Some("missing") => {
            child_cmd.env_remove(ACE_IMPL_ENV);
        }
        Some("conflict") => {
            child_cmd.arg(choice.cli_arg());
            child_argv.push(choice.cli_arg().to_string());
            child_cmd.env(ACE_IMPL_ENV, choice.other().as_str());
        }
        Some("rust") => {
            child_cmd.arg("--ace-impl=rust");
            child_argv.push("--ace-impl=rust".to_string());
            child_cmd.env(ACE_IMPL_ENV, "rust");
        }
        Some("auto") => {
            child_cmd.arg("--ace-impl=auto");
            child_argv.push("--ace-impl=auto".to_string());
            child_cmd.env(ACE_IMPL_ENV, "auto");
        }
        Some(other) => {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                "ace.cli/bad-forge",
                format!("unknown --forge-child-impl `{other}`"),
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_REJECTED);
        }
    }

    // For RACE, explicitly clear AAC1053_GEN1_DIR from the child environment so
    // default/rust execution proves zero AACE dependency.
    if choice == AceImplChoice::Rust {
        child_cmd.env_remove("AAC1053_GEN1_DIR");
    }

    let push_pair = |cmd: &mut Command, argv: &mut Vec<String>, k: &str, v: &str| {
        cmd.arg(k).arg(v);
        argv.push(k.to_string());
        argv.push(v.to_string());
    };
    push_pair(
        &mut child_cmd,
        &mut child_argv,
        "--engine",
        engine_choice.as_str(),
    );
    push_pair(
        &mut child_cmd,
        &mut child_argv,
        "--frontend-config",
        &eff_frontend_cfg,
    );
    push_pair(&mut child_cmd, &mut child_argv, "--package", &package);
    push_pair(&mut child_cmd, &mut child_argv, "--entry", &entry);
    if let Some(ref s) = sample {
        push_pair(&mut child_cmd, &mut child_argv, "--sample", s);
    }
    if let Some(ref d) = source_dir {
        let ds = d.display().to_string();
        push_pair(&mut child_cmd, &mut child_argv, "--source-dir", &ds);
    }
    if choice == AceImplChoice::Auto {
        if let Some(ref cfg) = aace_config_override {
            push_pair(&mut child_cmd, &mut child_argv, "--aace-config", cfg);
        }
        if let Some(ref t) = aace_tool {
            let ts = t.display().to_string();
            push_pair(&mut child_cmd, &mut child_argv, "--aace-tool", &ts);
        }
        if let Some(ref f) = aace_frontend {
            let fs_str = f.display().to_string();
            push_pair(&mut child_cmd, &mut child_argv, "--aace-frontend", &fs_str);
        }
        if let Some(ref sr) = snap_root {
            let srs = sr.display().to_string();
            push_pair(&mut child_cmd, &mut child_argv, "--snap-root", &srs);
        }
    }

    let output = match child_cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            let mut rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                "ace.host/child-spawn-failed",
                format!("failed spawning child: {e}"),
                started.elapsed().as_millis() as u64,
            );
            rep.child_argv = child_argv;
            return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
        }
    };

    let child_report: ChildReport = match serde_json::from_slice(&output.stdout) {
        Ok(r) => r,
        Err(e) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let mut rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                "ace.host/child-malformed",
                format!("malformed child JSON: {e}; stderr={}", stderr.trim()),
                started.elapsed().as_millis() as u64,
            );
            rep.child_argv = child_argv;
            return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
        }
    };

    if !child_report.ok {
        let err = child_report.error.unwrap_or(ErrorRecord {
            code: "ace.host/child-failed".to_string(),
            message: "child exited with failure without error details".to_string(),
        });
        let exit = output.status.code().unwrap_or(EXIT_FAILED);
        let mut rep = ParentReport::failure(
            parent_argv,
            Some(choice),
            Some(selection.origin),
            engine_choice.as_str(),
            gen1_mode.as_str(),
            &eff_frontend_cfg,
            launches,
            err.code,
            err.message,
            started.elapsed().as_millis() as u64,
        );
        rep.child_argv = child_report.child_argv;
        rep.aace_tool_argv = child_report.aace_tool_argv;
        rep.identity = Some(expected_identity);
        rep.isolation_key = Some(iso_key);
        rep.source_digest = Some(src_digest);
        return emit_parent(&rep, record_out.as_deref(), exit);
    }

    // 8. Parent cross-checks child's reported implementation and execution identity.
    let Some(child_impl) = child_report.verified_impl else {
        let mut rep = ParentReport::failure(
            parent_argv,
            Some(choice),
            Some(selection.origin),
            engine_choice.as_str(),
            gen1_mode.as_str(),
            &eff_frontend_cfg,
            launches,
            "ace.impl/child-identity-missing",
            "child succeeded without reporting verified implementation identity",
            started.elapsed().as_millis() as u64,
        );
        rep.child_argv = child_report.child_argv;
        return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
    };
    let observed_identity = AceImplExecutionIdentity::new(
        child_impl,
        engine_choice,
        gen1_mode,
        &child_report.frontend_config,
        &child_report.tool_name,
        &child_report.tool_source,
        &child_report.tool_version,
        &child_report.package_id,
        &child_report.profile,
        &eff_generation,
        &eff_target,
        &eff_abi,
    );
    if let Err(e) = observed_identity.verify_compatible(&expected_identity, "ace.child") {
        let mut rep = ParentReport::failure(
            parent_argv,
            Some(choice),
            Some(selection.origin),
            engine_choice.as_str(),
            gen1_mode.as_str(),
            &eff_frontend_cfg,
            launches,
            e.code,
            e.message,
            started.elapsed().as_millis() as u64,
        );
        rep.child_argv = child_report.child_argv;
        rep.aace_tool_argv = child_report.aace_tool_argv;
        return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
    }

    let verdict = child_report
        .verdict
        .unwrap_or_else(|| "unknown".to_string());

    // 9. Persist verified cache artifact if `--cache-dir` was requested.
    let mut written_cache_path = None;
    if let Some(ref slot) = cache_slot_path {
        let body = CacheArtifactBody {
            identity: observed_identity.clone(),
            isolation_key: iso_key.clone(),
            source_digest: src_digest.clone(),
            verdict: verdict.clone(),
            diagnostics: child_report.diagnostics.clone(),
        };
        match CacheArtifact::seal(body).and_then(|art| atomic_write_json(slot, &art)) {
            Ok(()) => {
                written_cache_path = Some(canonical_display(slot));
                cache_event = "written".to_string();
            }
            Err(m) => {
                let rep = ParentReport::failure(
                    parent_argv,
                    Some(choice),
                    Some(selection.origin),
                    engine_choice.as_str(),
                    gen1_mode.as_str(),
                    &eff_frontend_cfg,
                    launches,
                    "ace.cache/write-failed",
                    m,
                    started.elapsed().as_millis() as u64,
                );
                return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
            }
        }
    }

    // 10. Create or update bound session handle if `--session-handle` was requested.
    let mut session_event = "none".to_string();
    if let Some(ref handle_path) = session_handle {
        let new_body = match existing_session {
            Some(prev) => {
                session_event = "reused".to_string();
                SessionHandleBody {
                    session_id: prev.body.session_id,
                    session_token: prev.body.session_token,
                    generation_seq: prev.body.generation_seq + 1,
                    active: true,
                    identity: observed_identity.clone(),
                    last_verdict: verdict.clone(),
                }
            }
            None => {
                session_event = "created".to_string();
                SessionHandleBody {
                    session_id: format!("sess-{}-{}", choice.as_str(), &iso_key[..12]),
                    session_token: std::process::id() as u64,
                    generation_seq: 1,
                    active: true,
                    identity: observed_identity.clone(),
                    last_verdict: verdict.clone(),
                }
            }
        };
        if let Err(m) =
            SessionHandle::seal(new_body).and_then(|h| atomic_write_json(handle_path, &h))
        {
            let rep = ParentReport::failure(
                parent_argv,
                Some(choice),
                Some(selection.origin),
                engine_choice.as_str(),
                gen1_mode.as_str(),
                &eff_frontend_cfg,
                launches,
                "ace.session/write-failed",
                m,
                started.elapsed().as_millis() as u64,
            );
            return emit_parent(&rep, record_out.as_deref(), EXIT_FAILED);
        }
    }

    let rep = ParentReport {
        ok: true,
        ace_impl: Some(choice),
        origin: Some(selection.origin),
        engine: engine_choice.as_str().to_string(),
        gen1_build_mode: gen1_mode.as_str().to_string(),
        frontend_config: eff_frontend_cfg,
        parent_argv,
        child_argv: child_report.child_argv,
        aace_tool_argv: child_report.aace_tool_argv,
        identity: Some(observed_identity),
        isolation_key: Some(iso_key),
        source_digest: Some(src_digest),
        launch_counts: launches,
        verdict: Some(verdict),
        diagnostics: child_report.diagnostics,
        restored: false,
        cache_path: written_cache_path,
        cache_event,
        session_event,
        elapsed_ms: started.elapsed().as_millis() as u64,
        error: None,
    };
    emit_parent(&rep, record_out.as_deref(), EXIT_OK)
}

fn usage() -> i32 {
    eprintln!(
        "usage:\n  \
         m5-ace-impl check [--ace-impl=rust|auto] [--engine av] [--gen1-mode none|debug|release]\n    \
           [--frontend-config <id>] [--sample valid|invalid-bind|invalid-syntax | --source-dir <dir>]\n    \
           [--aace-tool <path> --aace-frontend <dir>] [--aace-config <id>] [--snap-root <dir>]\n    \
           [--cache-dir <dir>] [--restore-from <file>] [--session-handle <file>]\n    \
           [--generation <id>] [--target <triple>] [--abi <abi>] [--record-out <file>]\n  \
         m5-ace-impl session-close --session-handle <file>"
    );
    EXIT_REJECTED
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("check") => cmd_check(&args[1..]),
        Some("race-child") => cmd_race_child(&args[1..]),
        Some("aace-child") => cmd_aace_child(&args[1..]),
        Some("session-close") => cmd_session_close(&args[1..]),
        _ => usage(),
    };
    // Avoid unused Read import warning when compiling without tests.
    let _ = std::io::empty().bytes().next();
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    //! End-to-end parent -> child tests for V-01, V-02, V-03.
    //!
    //! Preparation discipline:
    //! - NEVER invokes `cargo` or `rustc`.
    //! - Consumes explicitly prepared binaries/bundles via environment:
    //!     M5_ACE_IMPL_BIN   built `target/debug/examples/m5-ace-impl`
    //!     M5_AACE_TOOL      built `target/debug/examples/m4-project-check`
    //!     M5_AACE_FRONTEND  prepared `rules-v1` frontend directory
    //! - Missing or invalid prepared inputs fail with `PREPARATION MISSING`.

    use super::*;
    use std::sync::OnceLock;

    #[derive(Clone)]
    struct PreparedEnv {
        self_bin: PathBuf,
        aace_tool: PathBuf,
        aace_frontend: PathBuf,
        scratch_root: PathBuf,
    }

    fn prepared() -> PreparedEnv {
        static ENV: OnceLock<PreparedEnv> = OnceLock::new();
        ENV.get_or_init(|| {
            let self_bin = env::var_os("M5_ACE_IMPL_BIN")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    panic!(
                        "PREPARATION MISSING: M5_ACE_IMPL_BIN is unset; build with \
                         `cargo build --offline --locked -p auto-lang-ace-host --example m5-ace-impl`"
                    )
                });
            assert!(
                self_bin.is_file(),
                "PREPARATION MISSING: M5_ACE_IMPL_BIN not found at {}",
                self_bin.display()
            );
            let aace_tool = env::var_os("M5_AACE_TOOL")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    panic!(
                        "PREPARATION MISSING: M5_AACE_TOOL is unset; build `m4-project-check` \
                         in the pre-test stage and set M5_AACE_TOOL"
                    )
                });
            assert!(
                aace_tool.is_file(),
                "PREPARATION MISSING: M5_AACE_TOOL not found at {}",
                aace_tool.display()
            );
            let aace_frontend = env::var_os("M5_AACE_FRONTEND")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    panic!(
                        "PREPARATION MISSING: M5_AACE_FRONTEND is unset; run \
                         `m4-project-check prepare --out <dir>` and set M5_AACE_FRONTEND"
                    )
                });
            assert!(
                aace_frontend.join("MANIFEST").is_file()
                    && aace_frontend.join("IDENTITY").is_file()
                    && aace_frontend.join("units.bin").is_file(),
                "PREPARATION MISSING: incomplete AACE frontend at {}",
                aace_frontend.display()
            );
            let scratch_root = env::var_os("M5_ACE_IMPL_SCRATCH")
                .map(PathBuf::from)
                .unwrap_or_else(|| env::temp_dir().join(format!("m5-ace-impl-tests-{}", std::process::id())));
            fs::create_dir_all(&scratch_root).expect("create scratch root");
            PreparedEnv {
                self_bin,
                aace_tool,
                aace_frontend,
                scratch_root,
            }
        })
        .clone()
    }

    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new(tag: &str) -> Self {
            let root = prepared().scratch_root;
            let dir = root.join(format!(
                "{tag}-{}-{}",
                std::process::id(),
                SNAP_SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create case scratch");
            ScratchDir(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run_parent(
        args: &[&str],
        extra_env: &[(&str, &str)],
        clear_aace_env: bool,
    ) -> (i32, ParentReport) {
        let env_cfg = prepared();
        let mut cmd = Command::new(&env_cfg.self_bin);
        cmd.args(args)
            .env_remove(ACE_IMPL_ENV)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if clear_aace_env {
            cmd.env_remove("AAC1053_GEN1_DIR")
                .env_remove("M5_AACE_TOOL")
                .env_remove("M5_AACE_FRONTEND");
        }
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        let out = cmd.output().expect("spawn m5-ace-impl parent");
        let code = out.status.code().unwrap_or(-1);
        let report: ParentReport = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "failed to decode ParentReport (exit={code}): {e}\nstdout={}\nstderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (code, report)
    }

    fn write_shared_valid_project(dir: &Path) {
        fs::write(dir.join("main.at"), SAMPLE_VALID_MAIN).unwrap();
        fs::write(dir.join("util.at"), SAMPLE_VALID_UTIL).unwrap();
    }

    #[test]
    fn v01_default_and_explicit_rust_succeed_without_aace_visibility() {
        let started = Instant::now();

        // 1. Omitted `--ace-impl`, AAC1053_GEN1_DIR cleared, NO AACE paths provided.
        let (c1, r1) = run_parent(&["check", "--sample", "valid"], &[], true);
        assert_eq!(c1, 0, "{r1:?}");
        assert!(r1.ok);
        assert_eq!(r1.ace_impl, Some(AceImplChoice::Rust));
        assert_eq!(r1.origin, Some(AceImplOrigin::DefaultOmitted));
        assert_eq!(r1.engine, "av");
        assert_eq!(r1.gen1_build_mode, "none");
        assert_eq!(r1.launch_counts, LaunchCounters { rust: 1, auto: 0 });
        assert_eq!(r1.verdict.as_deref(), Some("clean"));
        assert!(r1.diagnostics.is_empty());
        assert!(r1.child_argv.iter().any(|a| a == "--ace-impl=rust"));

        // 2. Explicit `--ace-impl=rust` with orthogonal `--gen1-mode debug` on invalid-bind.
        let (c2, r2) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--engine",
                "av",
                "--gen1-mode",
                "debug",
                "--sample",
                "invalid-bind",
            ],
            &[],
            true,
        );
        assert_eq!(c2, 0, "{r2:?}");
        assert!(r2.ok);
        assert_eq!(r2.ace_impl, Some(AceImplChoice::Rust));
        assert_eq!(r2.origin, Some(AceImplOrigin::CliFlag));
        assert_eq!(r2.gen1_build_mode, "debug");
        assert_eq!(r2.launch_counts, LaunchCounters { rust: 1, auto: 0 });
        assert_eq!(r2.verdict.as_deref(), Some("diagnostics"));
        assert!(r2
            .diagnostics
            .iter()
            .any(|d| d.file == "util.at" && d.span == Some(CheckSpan { start: 28, end: 34 })));

        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    fn assert_auto_vs_race_sample(sample: &str, expected_verdict: &str) {
        let env_cfg = prepared();
        let scratch = ScratchDir::new(&format!("v01-auto-{sample}"));
        let tool_s = env_cfg.aace_tool.to_string_lossy().into_owned();
        let fe_s = env_cfg.aace_frontend.to_string_lossy().into_owned();
        let snap_s = scratch.path().to_string_lossy().into_owned();

        let (rc_rust, rep_rust) =
            run_parent(&["check", "--ace-impl=rust", "--sample", sample], &[], true);
        assert_eq!(rc_rust, 0, "rust {sample}: {rep_rust:?}");
        assert_eq!(rep_rust.launch_counts, LaunchCounters { rust: 1, auto: 0 });
        assert_eq!(rep_rust.verdict.as_deref(), Some(expected_verdict));

        let (rc_auto, rep_auto) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--engine",
                "av",
                "--gen1-mode",
                "debug",
                "--frontend-config",
                "rules-v1",
                "--sample",
                sample,
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--snap-root",
                &snap_s,
            ],
            &[],
            false,
        );
        assert_eq!(rc_auto, 0, "auto {sample}: {rep_auto:?}");
        assert!(rep_auto.ok);
        assert_eq!(rep_auto.ace_impl, Some(AceImplChoice::Auto));
        assert_eq!(rep_auto.origin, Some(AceImplOrigin::CliFlag));
        assert_eq!(rep_auto.engine, "av");
        assert_eq!(rep_auto.gen1_build_mode, "debug");
        assert_eq!(rep_auto.frontend_config, "rules-v1");
        assert_eq!(rep_auto.launch_counts, LaunchCounters { rust: 0, auto: 1 });
        assert_eq!(rep_auto.verdict, rep_rust.verdict);
        assert!(rep_auto.child_argv.iter().any(|a| a == "--ace-impl=auto"));
        assert!(rep_auto
            .aace_tool_argv
            .first()
            .is_some_and(|p| p.ends_with("m4-project-check")));
        let id = rep_auto.identity.as_ref().expect("identity recorded");
        assert_eq!(id.tool_name, TOOL_NAME_AACE);
        assert!(id.tool_source.ends_with("m4-project-check"));
        assert!(is_hex64(&id.package_id));

        if sample == "invalid-bind" {
            let want_span = Some(CheckSpan { start: 28, end: 34 });
            assert!(
                rep_auto.diagnostics.iter().any(|d| {
                    d.file == "util.at"
                        && d.code == "bind.unresolved"
                        && d.message == "nosuch"
                        && d.span == want_span
                }),
                "AACE invalid-bind diag mismatch: {:?}",
                rep_auto.diagnostics
            );
            assert!(
                rep_rust.diagnostics.iter().any(|d| {
                    d.file == "util.at"
                        && d.stage == "bind"
                        && d.code == "source.undefined"
                        && d.span == want_span
                }),
                "RACE invalid-bind diag mismatch: {:?}",
                rep_rust.diagnostics
            );
        } else if sample == "invalid-syntax" {
            assert!(
                rep_auto.diagnostics.iter().any(|d| d.file == "main.at"),
                "AACE invalid-syntax diag mismatch: {:?}",
                rep_auto.diagnostics
            );
            assert!(
                rep_rust.diagnostics.iter().any(|d| d.file == "main.at"),
                "RACE invalid-syntax diag mismatch: {:?}",
                rep_rust.diagnostics
            );
        }
    }

    #[test]
    fn v01_explicit_auto_valid_matches_race() {
        let started = Instant::now();
        assert_auto_vs_race_sample("valid", "clean");
        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v01_explicit_auto_invalid_bind_matches_race() {
        let started = Instant::now();
        assert_auto_vs_race_sample("invalid-bind", "diagnostics");
        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v01_explicit_auto_invalid_syntax_matches_race() {
        let started = Instant::now();
        assert_auto_vs_race_sample("invalid-syntax", "diagnostics");
        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v02_forged_child_identity_and_bad_options_fail_with_zero_cross_launch() {
        let started = Instant::now();
        let env_cfg = prepared();
        let tool_s = env_cfg.aace_tool.to_string_lossy().into_owned();
        let fe_s = env_cfg.aace_frontend.to_string_lossy().into_owned();

        // Bad CLI / env flags -> zero launches of either implementation.
        for (args, env_override, expected_code) in [
            (vec!["check", "--ace-impl=bogus"], None, "ace.impl/unknown"),
            (vec!["check", "--ace-impl="], None, "ace.impl/empty"),
            (
                vec!["check", "--ace-impl=rust", "--ace-impl=rust"],
                None,
                "ace.impl/duplicate",
            ),
            (
                vec!["check", "--ace-impl=rust", "--ace-impl=auto"],
                None,
                "ace.impl/conflict",
            ),
            (
                vec!["check", "--ace-impl=rust"],
                Some((ACE_IMPL_ENV, "auto")),
                "ace.impl/conflict",
            ),
        ] {
            let env_slice: Vec<(&str, &str)> = env_override.into_iter().collect();
            let (code, rep) = run_parent(&args, &env_slice, true);
            assert_eq!(code, EXIT_REJECTED, "args={args:?}");
            assert!(!rep.ok);
            assert_eq!(rep.launch_counts, LaunchCounters { rust: 0, auto: 0 });
            assert_eq!(
                rep.error.as_ref().map(|e| e.code.as_str()),
                Some(expected_code),
                "{rep:?}"
            );
        }

        // Forged / missing / conflicting child identity on RACE parent -> auto launches == 0.
        for (forge, want_code) in [
            ("missing", "ace.impl/missing-identity"),
            ("conflict", "ace.impl/conflict"),
            ("auto", "ace.impl/identity-mismatch"),
        ] {
            let (code, rep) = run_parent(
                &[
                    "check",
                    "--ace-impl=rust",
                    "--sample",
                    "valid",
                    "--forge-child-impl",
                    forge,
                ],
                &[],
                true,
            );
            assert_eq!(code, EXIT_REJECTED, "race forge={forge}: {rep:?}");
            assert!(!rep.ok);
            assert_eq!(rep.launch_counts.auto, 0);
            assert_eq!(
                rep.error.as_ref().map(|e| e.code.as_str()),
                Some(want_code),
                "{rep:?}"
            );
        }

        // Forged / missing / conflicting child identity on AACE parent -> rust launches == 0.
        for (forge, want_code) in [
            ("missing", "ace.impl/missing-identity"),
            ("conflict", "ace.impl/conflict"),
            ("rust", "ace.impl/identity-mismatch"),
        ] {
            let (code, rep) = run_parent(
                &[
                    "check",
                    "--ace-impl=auto",
                    "--sample",
                    "valid",
                    "--aace-tool",
                    &tool_s,
                    "--aace-frontend",
                    &fe_s,
                    "--forge-child-impl",
                    forge,
                ],
                &[],
                false,
            );
            assert_eq!(code, EXIT_REJECTED, "aace forge={forge}: {rep:?}");
            assert!(!rep.ok);
            assert_eq!(rep.launch_counts.rust, 0);
            assert_eq!(
                rep.error.as_ref().map(|e| e.code.as_str()),
                Some(want_code),
                "{rep:?}"
            );
        }

        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v02_missing_aace_tool_wrong_config_and_corrupt_bundle_never_fallback() {
        let started = Instant::now();
        let env_cfg = prepared();
        let scratch = ScratchDir::new("v02-faults");
        let tool_s = env_cfg.aace_tool.to_string_lossy().into_owned();
        let fe_s = env_cfg.aace_frontend.to_string_lossy().into_owned();
        let snap_s = scratch.path().join("snaps").to_string_lossy().into_owned();

        // 1. Missing AACE tool -> named error, rust launch == 0.
        let missing_tool = scratch.path().join("no-such-m4-project-check");
        let missing_tool_s = missing_tool.to_string_lossy().into_owned();
        let (c1, r1) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &missing_tool_s,
                "--aace-frontend",
                &fe_s,
            ],
            &[],
            false,
        );
        assert_ne!(c1, 0);
        assert!(!r1.ok);
        assert_eq!(r1.launch_counts.rust, 0);
        assert_eq!(
            r1.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.aace/tool-missing")
        );

        // 2. Wrong frontend config (`rules-age-component-v1` against `rules-v1` bundle).
        let (c2, r2) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--aace-config",
                "rules-age-component-v1",
                "--snap-root",
                &snap_s,
            ],
            &[],
            false,
        );
        assert_eq!(c2, EXIT_REJECTED);
        assert!(!r2.ok);
        assert_eq!(r2.launch_counts.rust, 0);
        assert_eq!(
            r2.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.aace/config-mismatch")
        );

        // 3. Unknown frontend config.
        let (c3, r3) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--aace-config",
                "nonexistent-config",
                "--snap-root",
                &snap_s,
            ],
            &[],
            false,
        );
        assert_eq!(c3, EXIT_REJECTED);
        assert!(!r3.ok);
        assert_eq!(r3.launch_counts.rust, 0);
        assert_eq!(
            r3.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.aace/config-unknown")
        );

        // 4. Corrupted bundle (`units.bin` flipped byte in an isolated copy).
        let corrupt_fe = scratch.path().join("corrupt-frontend");
        fs::create_dir_all(&corrupt_fe).unwrap();
        for name in ["MANIFEST", "IDENTITY", "units.bin"] {
            fs::copy(env_cfg.aace_frontend.join(name), corrupt_fe.join(name)).unwrap();
        }
        let mut units = fs::read(corrupt_fe.join("units.bin")).unwrap();
        units[0] ^= 0xff;
        fs::write(corrupt_fe.join("units.bin"), &units).unwrap();
        let corrupt_fe_s = corrupt_fe.to_string_lossy().into_owned();
        let (c4, r4) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &corrupt_fe_s,
                "--snap-root",
                &snap_s,
            ],
            &[],
            false,
        );
        assert_eq!(c4, EXIT_FAILED);
        assert!(!r4.ok);
        assert_eq!(r4.launch_counts.rust, 0);
        assert_eq!(
            r4.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.aace/bundle-corrupt")
        );

        // 5. Corrupted MANIFEST in an isolated copy -> named refusal, rust launch == 0.
        let corrupt_manifest = scratch.path().join("corrupt-manifest");
        fs::create_dir_all(&corrupt_manifest).unwrap();
        fs::write(corrupt_manifest.join("MANIFEST"), "corrupt-header\n").unwrap();
        fs::copy(
            env_cfg.aace_frontend.join("IDENTITY"),
            corrupt_manifest.join("IDENTITY"),
        )
        .unwrap();
        let corrupt_manifest_s = corrupt_manifest.to_string_lossy().into_owned();
        let (c5, r5) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &corrupt_manifest_s,
            ],
            &[],
            false,
        );
        assert_eq!(c5, EXIT_FAILED);
        assert!(!r5.ok);
        assert_eq!(r5.launch_counts.rust, 0);
        assert_eq!(
            r5.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.aace/bundle-corrupt")
        );

        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v03_switch_impl_on_unchanged_source_and_reject_injected_foreign_artifacts() {
        let started = Instant::now();
        let env_cfg = prepared();
        let scratch = ScratchDir::new("v03-cache");
        let src_dir = scratch.path().join("src");
        let cache_dir = scratch.path().join("cache");
        let snap_dir = scratch.path().join("snaps");
        fs::create_dir_all(&src_dir).unwrap();
        write_shared_valid_project(&src_dir);

        let src_s = src_dir.to_string_lossy().into_owned();
        let cache_s = cache_dir.to_string_lossy().into_owned();
        let tool_s = env_cfg.aace_tool.to_string_lossy().into_owned();
        let fe_s = env_cfg.aace_frontend.to_string_lossy().into_owned();
        let snap_s = snap_dir.to_string_lossy().into_owned();

        // 1. Run RACE then AACE on the EXACT same unchanged source directory.
        let (c_rust, r_rust) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--source-dir",
                &src_s,
                "--cache-dir",
                &cache_s,
            ],
            &[],
            true,
        );
        assert_eq!(c_rust, 0, "{r_rust:?}");
        assert_eq!(r_rust.launch_counts, LaunchCounters { rust: 1, auto: 0 });
        assert_eq!(r_rust.cache_event, "written");
        let rust_cache_path = PathBuf::from(r_rust.cache_path.as_ref().unwrap());

        let (c_auto, r_auto) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--source-dir",
                &src_s,
                "--cache-dir",
                &cache_s,
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--snap-root",
                &snap_s,
            ],
            &[],
            false,
        );
        assert_eq!(c_auto, 0, "{r_auto:?}");
        assert_eq!(r_auto.launch_counts, LaunchCounters { rust: 0, auto: 1 });
        assert_eq!(r_auto.cache_event, "written");
        let auto_cache_path = PathBuf::from(r_auto.cache_path.as_ref().unwrap());

        assert_eq!(r_rust.source_digest, r_auto.source_digest);
        assert_ne!(r_rust.isolation_key, r_auto.isolation_key);
        assert_ne!(rust_cache_path, auto_cache_path);

        // Save pristine copies before injecting poisoned variants into restore/cache paths.
        let pristine_rust = scratch.path().join("pristine-rust.json");
        let pristine_auto = scratch.path().join("pristine-auto.json");
        fs::copy(&rust_cache_path, &pristine_rust).unwrap();
        fs::copy(&auto_cache_path, &pristine_auto).unwrap();

        // 2. Inject cross-implementation artifact into RACE's cache slot -> refused without reading!
        fs::copy(&pristine_auto, &rust_cache_path).unwrap();
        let (c_inj_impl, r_inj_impl) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--source-dir",
                &src_s,
                "--cache-dir",
                &cache_s,
            ],
            &[],
            true,
        );
        assert_eq!(c_inj_impl, EXIT_REJECTED);
        assert_eq!(
            r_inj_impl.launch_counts,
            LaunchCounters { rust: 0, auto: 0 }
        );
        assert_eq!(
            r_inj_impl.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.cache/mismatch-ace_impl")
        );

        // 3. Inject cross-generation, foreign-target, and foreign-ABI sealed artifacts.
        let base_art: CacheArtifact =
            serde_json::from_str(&fs::read_to_string(&pristine_rust).unwrap()).unwrap();
        let mutations: [(&str, Box<dyn Fn(&mut AceImplExecutionIdentity)>, &str); 3] = [
            (
                "cross-gen.json",
                Box::new(|id| id.generation = "gen99-other".to_string()),
                "ace.cache/mismatch-generation",
            ),
            (
                "foreign-target.json",
                Box::new(|id| id.target = "x86_64-pc-windows-msvc".to_string()),
                "ace.cache/mismatch-target",
            ),
            (
                "foreign-abi.json",
                Box::new(|id| id.abi = "win64/coff".to_string()),
                "ace.cache/mismatch-abi",
            ),
        ];
        for (fname, mutate, want_code) in mutations {
            let mut body = base_art.body.clone();
            mutate(&mut body.identity);
            body.isolation_key = body.identity.isolation_key();
            let sealed = CacheArtifact::seal(body).unwrap();
            let p = scratch.path().join(fname);
            atomic_write_json(&p, &sealed).unwrap();
            let ps = p.to_string_lossy().into_owned();
            let (rc, rep) = run_parent(
                &[
                    "check",
                    "--ace-impl=rust",
                    "--source-dir",
                    &src_s,
                    "--restore-from",
                    &ps,
                ],
                &[],
                true,
            );
            assert_eq!(rc, EXIT_REJECTED, "{fname}: {rep:?}");
            assert!(!rep.restored);
            assert_eq!(rep.launch_counts, LaunchCounters { rust: 0, auto: 0 });
            assert_eq!(
                rep.error.as_ref().map(|e| e.code.as_str()),
                Some(want_code),
                "{fname}: {rep:?}"
            );
        }

        // 4. Explicit restore reuses ONLY matching verified artifacts (zero launches).
        let pr_s = pristine_rust.to_string_lossy().into_owned();
        let pa_s = pristine_auto.to_string_lossy().into_owned();

        let (c_res_rust, r_res_rust) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--source-dir",
                &src_s,
                "--restore-from",
                &pr_s,
            ],
            &[],
            true,
        );
        assert_eq!(c_res_rust, 0, "{r_res_rust:?}");
        assert!(r_res_rust.restored);
        assert_eq!(r_res_rust.verdict.as_deref(), Some("clean"));
        assert_eq!(
            r_res_rust.launch_counts,
            LaunchCounters { rust: 0, auto: 0 }
        );

        let (c_res_auto, r_res_auto) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--source-dir",
                &src_s,
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--restore-from",
                &pa_s,
            ],
            &[],
            false,
        );
        assert_eq!(c_res_auto, 0, "{r_res_auto:?}");
        assert!(r_res_auto.restored);
        assert_eq!(r_res_auto.verdict.as_deref(), Some("clean"));
        assert_eq!(
            r_res_auto.launch_counts,
            LaunchCounters { rust: 0, auto: 0 }
        );

        // Cross-impl explicit restore is refused.
        let (c_cross, r_cross) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--source-dir",
                &src_s,
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--restore-from",
                &pr_s,
            ],
            &[],
            false,
        );
        assert_eq!(c_cross, EXIT_REJECTED);
        assert!(!r_cross.restored);
        assert_eq!(r_cross.launch_counts, LaunchCounters { rust: 0, auto: 0 });
        assert_eq!(
            r_cross.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.cache/mismatch-ace_impl")
        );

        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn v03_stale_and_cross_impl_session_handles_are_rejected() {
        let started = Instant::now();
        let env_cfg = prepared();
        let scratch = ScratchDir::new("v03-session");
        let handle = scratch.path().join("session.handle.json");
        let handle_s = handle.to_string_lossy().into_owned();
        let tool_s = env_cfg.aace_tool.to_string_lossy().into_owned();
        let fe_s = env_cfg.aace_frontend.to_string_lossy().into_owned();

        // 1. Open/create session under RACE.
        let (c1, r1) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--sample",
                "valid",
                "--session-handle",
                &handle_s,
            ],
            &[],
            true,
        );
        assert_eq!(c1, 0, "{r1:?}");
        assert_eq!(r1.session_event, "created");
        assert_eq!(r1.launch_counts, LaunchCounters { rust: 1, auto: 0 });

        // 2. Reuse same session handle under AACE -> refused BEFORE launch!
        let (c2, r2) = run_parent(
            &[
                "check",
                "--ace-impl=auto",
                "--sample",
                "valid",
                "--aace-tool",
                &tool_s,
                "--aace-frontend",
                &fe_s,
                "--session-handle",
                &handle_s,
            ],
            &[],
            false,
        );
        assert_eq!(c2, EXIT_REJECTED, "{r2:?}");
        assert_eq!(r2.launch_counts, LaunchCounters { rust: 0, auto: 0 });
        assert_eq!(
            r2.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.session/mismatch-ace_impl")
        );

        // 3. Same-impl reuse succeeds.
        let (c3, r3) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--sample",
                "valid",
                "--session-handle",
                &handle_s,
            ],
            &[],
            true,
        );
        assert_eq!(c3, 0, "{r3:?}");
        assert_eq!(r3.session_event, "reused");
        assert_eq!(r3.launch_counts, LaunchCounters { rust: 1, auto: 0 });

        // 4. Close the session handle, then attempt reuse -> stale handle refused!
        let status = Command::new(&env_cfg.self_bin)
            .args(["session-close", "--session-handle", &handle_s])
            .status()
            .expect("run session-close");
        assert!(status.success());

        let (c4, r4) = run_parent(
            &[
                "check",
                "--ace-impl=rust",
                "--sample",
                "valid",
                "--session-handle",
                &handle_s,
            ],
            &[],
            true,
        );
        assert_eq!(c4, EXIT_REJECTED, "{r4:?}");
        assert_eq!(r4.launch_counts, LaunchCounters { rust: 0, auto: 0 });
        assert_eq!(
            r4.error.as_ref().map(|e| e.code.as_str()),
            Some("ace.session/stale-handle")
        );

        assert!(
            started.elapsed().as_secs_f64() <= 10.0,
            "exceeded 10s: {:?}",
            started.elapsed()
        );
    }
}
