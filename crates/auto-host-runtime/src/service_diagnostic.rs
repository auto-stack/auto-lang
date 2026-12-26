//! PLAN-1470 (M6): Neutral, versioned host service diagnostic & terminal
//! outcome contract shared across the four production diagnostic sources:
//!   1. Project session (`M5PS/1` / `M4PC/1`),
//!   2. Checked events (`M4CE/1`),
//!   3. Rust frontend (`ace_core::Diagnostic`),
//!   4. Host runtime execution (`AceOutcome` / `AceRunReport`).
//!
//! Invariants:
//!   * Lives in neutral `auto-host-runtime` with ZERO dependencies on `ace-core`,
//!     `auto-lang-ace-host`, UI, or implementation crates (L04 preserved).
//!   * Never exposes Rust enum layout across ABI/process boundaries: encodes
//!     to canonical, versioned JSON (`auto.service-diagnostic/1`).
//!   * Carries NO authorization permits, raw pointers, executable ABC, or
//!     live handles.
//!   * Never downgrades authorization, resource, cancellation, stale, or
//!     transport failures into publishable source diagnostics or clears.
//!   * Missing optional fields stay `None` (never fabricated from message text).

use serde::{Deserialize, Serialize};

use crate::ace_entry::{AceOutcome, AceRunReport, AceSpan};

pub const SERVICE_DIAGNOSTIC_SCHEMA: &str = "auto.service-diagnostic/1";
pub const SERVICE_DIAGNOSTIC_VERSION: u32 = 1;

/// Structural upper bounds (matching existing session/protocol limits).
pub const MAX_DIAGNOSTICS: usize = 256;
pub const MAX_MESSAGE_BYTES: usize = 16_384;
pub const MAX_SLICE_BYTES: usize = 4_096;
pub const MAX_ID_BYTES: usize = 256;
pub const MAX_ENVELOPE_JSON_BYTES: usize = 1_048_576;

/// Which production source emitted the original record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceDiagSource {
    /// `M5PS/1` persistent project-check session.
    M5ProjectSession,
    /// `M4PC/1` single-shot project check.
    M4ProjectCheck,
    /// `M4CE/1` checked-event producer.
    M4CheckedEvents,
    /// Rust frontend (`ace_core::atom_text::Diagnostic`).
    RustFrontend,
    /// Host runtime (`auto_host_runtime::AceOutcome` / `AceRunReport`).
    HostRuntime,
}

impl ServiceDiagSource {
    pub fn protocol_tag(self) -> &'static str {
        match self {
            Self::M5ProjectSession => "M5PS/1",
            Self::M4ProjectCheck => "M4PC/1",
            Self::M4CheckedEvents => "M4CE/1",
            Self::RustFrontend => "ace-core/diagnostic",
            Self::HostRuntime => "auto-host-runtime/ace-outcome",
        }
    }
}

/// Distinguished terminal class of a service call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceTerminalKind {
    Success,
    SourceDiagnostic,
    AuthorizationDenied,
    ResourceDenied,
    Cancelled,
    Stale,
    TransportFailure,
}

/// Explicit publication intent for editor/host consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PublishIntent {
    /// Clean check with zero diagnostics — consumer may explicitly clear diagnostics.
    PublishCleanClear,
    /// Valid source diagnostics — consumer may update diagnostics, never running instance.
    PublishDiagnostics,
    /// Refusal, cancel, stale, resource, or transport failure — keep `last_good`, never clear.
    RetainLastGood,
    /// Non-diagnostic control frame (`open`, `submit`, `hold`, `release`, `close`, `stats`).
    ControlOnly,
}

/// Half-open UTF-8 byte interval `[start, end)` in the author source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteSpan {
    pub start: u64,
    pub end: u64,
}

impl From<AceSpan> for ByteSpan {
    fn from(s: AceSpan) -> Self {
        Self {
            start: s.start,
            end: s.end,
        }
    }
}

/// 0-based `(line, utf16_col)` position for LSP projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Utf16Position {
    pub line: u32,
    pub col: u32,
}

/// Half-open UTF-16 range for LSP diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Utf16Range {
    pub start: Utf16Position,
    pub end: Utf16Position,
}

/// Convert a half-open UTF-8 byte span into a 0-based UTF-16 range against
/// `source`. Rejects inverted spans, out-of-bounds offsets, and offsets that
/// split a multi-byte UTF-8 codepoint. Handles LF, CRLF, emoji (surrogate
/// pairs = 2 UTF-16 code units), empty documents, and EOF spans cleanly.
pub fn byte_span_to_utf16_range(
    source: &str,
    span: ByteSpan,
) -> Result<Utf16Range, DiagValidationError> {
    if span.end < span.start {
        return Err(DiagValidationError::new(
            "diag.span-inverted",
            format!("byte span end {} < start {}", span.end, span.start),
        ));
    }
    let len = source.len() as u64;
    if span.end > len {
        return Err(DiagValidationError::new(
            "diag.span-out-of-bounds",
            format!(
                "byte span {}..{} exceeds document length {}",
                span.start, span.end, len
            ),
        ));
    }
    let start = span.start as usize;
    let end = span.end as usize;
    if !source.is_char_boundary(start) {
        return Err(DiagValidationError::new(
            "diag.span-mid-codepoint",
            format!("byte span start {start} splits a UTF-8 codepoint"),
        ));
    }
    if !source.is_char_boundary(end) {
        return Err(DiagValidationError::new(
            "diag.span-mid-codepoint",
            format!("byte span end {end} splits a UTF-8 codepoint"),
        ));
    }
    Ok(Utf16Range {
        start: byte_offset_to_utf16_pos(source, start),
        end: byte_offset_to_utf16_pos(source, end),
    })
}

fn byte_offset_to_utf16_pos(source: &str, target: usize) -> Utf16Position {
    let mut line: u32 = 0;
    let mut col: u32 = 0;
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i < target {
        if bytes[i] == b'\r' && i + 1 < target && bytes[i + 1] == b'\n' {
            line += 1;
            col = 0;
            i += 2;
            continue;
        }
        let ch = source[i..].chars().next().expect("valid char boundary");
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += ch.len_utf16() as u32;
        }
        i += ch.len_utf8();
    }
    Utf16Position { line, col }
}

/// Request/snapshot/generation correlation metadata.
/// Missing optional fields remain `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestCorrelation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_or_instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_token: Option<u64>,
}

/// Expected correlation supplied by the caller before accepting/publishing an envelope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpectedCorrelation {
    pub request_id: Option<String>,
    pub snapshot: Option<String>,
    pub generation: Option<u64>,
    pub component_or_instance: Option<String>,
    pub file_id: Option<String>,
    pub doc_version: Option<u64>,
    /// True for `read_hold` where `snapshot` is validated against the held
    /// historical snapshot rather than the current session request.
    pub is_historical_hold_read: bool,
}

/// One structured diagnostic item in source emission order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDiagItem {
    pub stage: String,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<ByteSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decl_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decl_span: Option<ByteSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice: Option<String>,
    /// Optional structured surface escalation fact from `ace_core::Diagnostic`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_fact: Option<String>,
}

/// Versioned neutral diagnostic & terminal-state envelope.
/// Contains NO permits, pointers, ABC bytes, or active handles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDiagnosticEnvelope {
    pub schema: String,
    pub version: u32,
    pub source: ServiceDiagSource,
    pub source_protocol: String,
    pub operation: String,
    pub terminal: ServiceTerminalKind,
    pub publish_intent: PublishIntent,
    pub correlation: RequestCorrelation,
    #[serde(default)]
    pub diagnostics: Vec<ServiceDiagItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_rc: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagValidationError {
    pub code: &'static str,
    pub message: String,
}

impl DiagValidationError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for DiagValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DiagValidationError {}

fn check_id_len(label: &str, v: &Option<String>) -> Result<(), DiagValidationError> {
    if let Some(s) = v {
        if s.is_empty() {
            return Err(DiagValidationError::new(
                "diag.empty-id",
                format!("{label} must not be empty when present"),
            ));
        }
        if s.len() > MAX_ID_BYTES {
            return Err(DiagValidationError::new(
                "diag.oversize-id",
                format!("{label} length {} exceeds {MAX_ID_BYTES}", s.len()),
            ));
        }
    }
    Ok(())
}

/// Validate structural, semantic, limit, and publish-intent invariants on a
/// `ServiceDiagnosticEnvelope`.
pub fn validate_envelope(env: &ServiceDiagnosticEnvelope) -> Result<(), DiagValidationError> {
    if env.schema != SERVICE_DIAGNOSTIC_SCHEMA {
        return Err(DiagValidationError::new(
            "diag.unsupported-schema",
            format!(
                "unsupported schema `{}` (expected `{SERVICE_DIAGNOSTIC_SCHEMA}`)",
                env.schema
            ),
        ));
    }
    if env.version != SERVICE_DIAGNOSTIC_VERSION {
        return Err(DiagValidationError::new(
            "diag.unsupported-version",
            format!(
                "unsupported version {} (expected {SERVICE_DIAGNOSTIC_VERSION})",
                env.version
            ),
        ));
    }
    if env.source_protocol != env.source.protocol_tag() {
        return Err(DiagValidationError::new(
            "diag.protocol-mismatch",
            format!(
                "source_protocol `{}` does not match source `{}`",
                env.source_protocol,
                env.source.protocol_tag()
            ),
        ));
    }
    if env.operation.is_empty() || env.operation.len() > MAX_ID_BYTES {
        return Err(DiagValidationError::new(
            "diag.invalid-operation",
            "operation must be non-empty and within length limit",
        ));
    }
    check_id_len("correlation.request_id", &env.correlation.request_id)?;
    check_id_len("correlation.file_id", &env.correlation.file_id)?;
    check_id_len("correlation.snapshot", &env.correlation.snapshot)?;
    check_id_len(
        "correlation.component_or_instance",
        &env.correlation.component_or_instance,
    )?;

    if env.diagnostics.len() > MAX_DIAGNOSTICS {
        return Err(DiagValidationError::new(
            "diag.too-many",
            format!(
                "diagnostics count {} exceeds limit {MAX_DIAGNOSTICS}",
                env.diagnostics.len()
            ),
        ));
    }
    if let Some(ref m) = env.error_message {
        if m.len() > MAX_MESSAGE_BYTES {
            return Err(DiagValidationError::new(
                "diag.oversize-message",
                format!(
                    "error_message length {} exceeds {MAX_MESSAGE_BYTES}",
                    m.len()
                ),
            ));
        }
    }

    for (idx, item) in env.diagnostics.iter().enumerate() {
        if item.stage.is_empty() || item.stage.len() > MAX_ID_BYTES {
            return Err(DiagValidationError::new(
                "diag.item-missing-stage",
                format!("diagnostic[{idx}] has empty or oversized stage"),
            ));
        }
        if item.code.is_empty() || item.code.len() > MAX_ID_BYTES {
            return Err(DiagValidationError::new(
                "diag.item-missing-code",
                format!("diagnostic[{idx}] has empty or oversized code"),
            ));
        }
        if item.message.len() > MAX_MESSAGE_BYTES {
            return Err(DiagValidationError::new(
                "diag.item-oversize-message",
                format!(
                    "diagnostic[{idx}] message length {} exceeds {MAX_MESSAGE_BYTES}",
                    item.message.len()
                ),
            ));
        }
        if let Some(span) = item.span {
            if span.end < span.start {
                return Err(DiagValidationError::new(
                    "diag.span-inverted",
                    format!(
                        "diagnostic[{idx}] span {}..{} is inverted",
                        span.start, span.end
                    ),
                ));
            }
        }
        if let Some(span) = item.decl_span {
            if span.end < span.start {
                return Err(DiagValidationError::new(
                    "diag.decl-span-inverted",
                    format!(
                        "diagnostic[{idx}] decl_span {}..{} is inverted",
                        span.start, span.end
                    ),
                ));
            }
        }
        if let Some(ref sl) = item.slice {
            if sl.len() > MAX_SLICE_BYTES {
                return Err(DiagValidationError::new(
                    "diag.oversize-slice",
                    format!(
                        "diagnostic[{idx}] slice length {} exceeds {MAX_SLICE_BYTES}",
                        sl.len()
                    ),
                ));
            }
        }
        check_id_len("diagnostic.file_id", &item.file_id)?;
    }

    // Terminal <-> PublishIntent <-> diagnostics count invariants.
    match env.terminal {
        ServiceTerminalKind::Success => {
            if !env.diagnostics.is_empty() {
                return Err(DiagValidationError::new(
                    "diag.forbidden-diagnostics-on-success",
                    "Success terminal must carry 0 diagnostics",
                ));
            }
            if !matches!(
                env.publish_intent,
                PublishIntent::PublishCleanClear
                    | PublishIntent::ControlOnly
                    | PublishIntent::RetainLastGood
            ) {
                return Err(DiagValidationError::new(
                    "diag.invalid-publish-intent",
                    "Success terminal cannot carry PublishDiagnostics",
                ));
            }
        }
        ServiceTerminalKind::SourceDiagnostic => {
            if env.diagnostics.is_empty() {
                return Err(DiagValidationError::new(
                    "diag.empty-source-diagnostics",
                    "SourceDiagnostic terminal must carry at least 1 diagnostic (prevents accidental clear)",
                ));
            }
            if env.publish_intent != PublishIntent::PublishDiagnostics {
                return Err(DiagValidationError::new(
                    "diag.invalid-publish-intent",
                    "SourceDiagnostic terminal must carry PublishDiagnostics",
                ));
            }
        }
        ServiceTerminalKind::AuthorizationDenied
        | ServiceTerminalKind::ResourceDenied
        | ServiceTerminalKind::Cancelled
        | ServiceTerminalKind::Stale
        | ServiceTerminalKind::TransportFailure => {
            // Non-source failures must NEVER clear diagnostics or publish as source diagnostics!
            if env.publish_intent != PublishIntent::RetainLastGood {
                return Err(DiagValidationError::new(
                    "diag.forbidden-publish-on-failure",
                    format!(
                        "terminal {:?} must have PublishIntent::RetainLastGood, got {:?}",
                        env.terminal, env.publish_intent
                    ),
                ));
            }
            if env.terminal != ServiceTerminalKind::Cancelled && env.error_code.is_none() {
                return Err(DiagValidationError::new(
                    "diag.missing-error-code",
                    format!("terminal {:?} requires error_code", env.terminal),
                ));
            }
        }
    }

    Ok(())
}

/// Validate request/snapshot/generation correlation BEFORE publishing or
/// adopting an envelope. Control-only frames (`PublishIntent::ControlOnly`)
/// validate under their own control contract without requiring a check body.
pub fn validate_correlation(
    env: &ServiceDiagnosticEnvelope,
    expected: &ExpectedCorrelation,
) -> Result<(), DiagValidationError> {
    validate_envelope(env)?;

    if env.publish_intent == PublishIntent::ControlOnly {
        // Control frames still verify request_id if both sides carry one.
        if let (Some(exp_req), Some(act_req)) = (&expected.request_id, &env.correlation.request_id)
        {
            if exp_req != act_req {
                return Err(DiagValidationError::new(
                    "diag.correlation-request-mismatch",
                    format!("control request_id mismatch: expected `{exp_req}`, got `{act_req}`"),
                ));
            }
        }
        return Ok(());
    }

    if let Some(ref exp_req) = expected.request_id {
        if !expected.is_historical_hold_read {
            match env.correlation.request_id.as_deref() {
                Some(act) if act == exp_req.as_str() => {}
                Some(act) => {
                    return Err(DiagValidationError::new(
                        "diag.correlation-request-mismatch",
                        format!("request_id mismatch: expected `{exp_req}`, got `{act}`"),
                    ));
                }
                None => {
                    return Err(DiagValidationError::new(
                        "diag.correlation-request-missing",
                        format!("expected request_id `{exp_req}`, but envelope omitted it"),
                    ));
                }
            }
        }
    }

    if let Some(ref exp_snap) = expected.snapshot {
        match env.correlation.snapshot.as_deref() {
            Some(act) if act == exp_snap.as_str() => {}
            Some(act) => {
                return Err(DiagValidationError::new(
                    "diag.correlation-snapshot-mismatch",
                    format!("snapshot mismatch: expected `{exp_snap}`, got `{act}`"),
                ));
            }
            None => {
                return Err(DiagValidationError::new(
                    "diag.correlation-snapshot-missing",
                    format!("expected snapshot `{exp_snap}`, but envelope omitted it"),
                ));
            }
        }
    }

    if let Some(exp_gen) = expected.generation {
        match env.correlation.generation {
            Some(act) if act == exp_gen => {}
            Some(act) => {
                return Err(DiagValidationError::new(
                    "diag.correlation-generation-mismatch",
                    format!("generation mismatch: expected {exp_gen}, got {act}"),
                ));
            }
            None => {
                return Err(DiagValidationError::new(
                    "diag.correlation-generation-missing",
                    format!("expected generation {exp_gen}, but envelope omitted it"),
                ));
            }
        }
    }

    if let Some(ref exp_comp) = expected.component_or_instance {
        match env.correlation.component_or_instance.as_deref() {
            Some(act) if act == exp_comp.as_str() => {}
            Some(act) => {
                return Err(DiagValidationError::new(
                    "diag.correlation-component-mismatch",
                    format!("component/instance mismatch: expected `{exp_comp}`, got `{act}`"),
                ));
            }
            None => {
                return Err(DiagValidationError::new(
                    "diag.correlation-component-missing",
                    format!("expected component/instance `{exp_comp}`, but envelope omitted it"),
                ));
            }
        }
    }

    if let Some(ref exp_file) = expected.file_id {
        if let Some(ref act_file) = env.correlation.file_id {
            if act_file != exp_file {
                return Err(DiagValidationError::new(
                    "diag.correlation-file-mismatch",
                    format!("file_id mismatch: expected `{exp_file}`, got `{act_file}`"),
                ));
            }
        }
    }

    if let Some(exp_ver) = expected.doc_version {
        if let Some(act_ver) = env.correlation.doc_version {
            if act_ver != exp_ver {
                return Err(DiagValidationError::new(
                    "diag.correlation-version-mismatch",
                    format!("doc_version mismatch: expected {exp_ver}, got {act_ver}"),
                ));
            }
        }
    }

    Ok(())
}

/// Encode a validated `ServiceDiagnosticEnvelope` to canonical UTF-8 JSON bytes.
pub fn encode_service_diagnostic(
    env: &ServiceDiagnosticEnvelope,
) -> Result<Vec<u8>, DiagValidationError> {
    validate_envelope(env)?;
    let bytes = serde_json::to_vec(env)
        .map_err(|e| DiagValidationError::new("diag.encode", format!("json encode failed: {e}")))?;
    if bytes.len() > MAX_ENVELOPE_JSON_BYTES {
        return Err(DiagValidationError::new(
            "diag.oversize-envelope",
            format!(
                "encoded envelope {} bytes exceeds {MAX_ENVELOPE_JSON_BYTES}",
                bytes.len()
            ),
        ));
    }
    Ok(bytes)
}

/// Decode and strictly validate a `ServiceDiagnosticEnvelope` from UTF-8 JSON bytes.
pub fn decode_service_diagnostic(
    bytes: &[u8],
) -> Result<ServiceDiagnosticEnvelope, DiagValidationError> {
    if bytes.len() > MAX_ENVELOPE_JSON_BYTES {
        return Err(DiagValidationError::new(
            "diag.oversize-envelope",
            format!(
                "envelope payload {} bytes exceeds {MAX_ENVELOPE_JSON_BYTES}",
                bytes.len()
            ),
        ));
    }
    let env: ServiceDiagnosticEnvelope = serde_json::from_slice(bytes)
        .map_err(|e| DiagValidationError::new("diag.decode", format!("json decode failed: {e}")))?;
    validate_envelope(&env)?;
    Ok(env)
}

/// Project a host runtime `AceRunReport` (covering all 6 `AceOutcome` variants)
/// into the neutral versioned `ServiceDiagnosticEnvelope`.
pub fn from_ace_run_report(
    operation: impl Into<String>,
    report: &AceRunReport,
    correlation: RequestCorrelation,
) -> Result<ServiceDiagnosticEnvelope, DiagValidationError> {
    let op = operation.into();
    let (terminal, publish_intent, diagnostics, raw_status, error_code, error_message) =
        match &report.outcome {
            AceOutcome::Success { .. } => (
                ServiceTerminalKind::Success,
                PublishIntent::PublishCleanClear,
                Vec::new(),
                Some("success".to_string()),
                None,
                None,
            ),
            AceOutcome::Diagnostic {
                stage,
                code,
                message,
                span,
            } => {
                let items = if !report.diagnostics.is_empty() {
                    report
                        .diagnostics
                        .iter()
                        .map(|d| ServiceDiagItem {
                            stage: d.stage.clone(),
                            code: d.code.clone(),
                            message: d.message.clone(),
                            span: d.span.map(ByteSpan::from),
                            file_id: if d.module.is_empty() {
                                correlation.file_id.clone()
                            } else {
                                Some(d.module.clone())
                            },
                            decl_kind: None,
                            decl_span: None,
                            slice: None,
                            surface_fact: None,
                        })
                        .collect()
                } else {
                    vec![ServiceDiagItem {
                        stage: stage.clone(),
                        code: code.clone(),
                        message: message.clone(),
                        span: span.map(ByteSpan::from),
                        file_id: correlation.file_id.clone(),
                        decl_kind: None,
                        decl_span: None,
                        slice: None,
                        surface_fact: None,
                    }]
                };
                (
                    ServiceTerminalKind::SourceDiagnostic,
                    PublishIntent::PublishDiagnostics,
                    items,
                    Some("diagnostic".to_string()),
                    None,
                    None,
                )
            }
            AceOutcome::Denied { code, message } => (
                ServiceTerminalKind::AuthorizationDenied,
                PublishIntent::RetainLastGood,
                Vec::new(),
                Some("denied".to_string()),
                Some(code.clone()),
                Some(message.clone()),
            ),
            AceOutcome::ResourceDenied { kind, message } => (
                ServiceTerminalKind::ResourceDenied,
                PublishIntent::RetainLastGood,
                Vec::new(),
                Some("resource-denied".to_string()),
                Some(kind.clone()),
                Some(message.clone()),
            ),
            AceOutcome::Cancelled => (
                ServiceTerminalKind::Cancelled,
                PublishIntent::RetainLastGood,
                Vec::new(),
                Some("cancelled".to_string()),
                Some("ace.cancelled".to_string()),
                Some("execution cancelled by host cancel flag".to_string()),
            ),
            AceOutcome::HostFailure { code, message } => (
                ServiceTerminalKind::TransportFailure,
                PublishIntent::RetainLastGood,
                Vec::new(),
                Some("host-failure".to_string()),
                Some(code.clone()),
                Some(message.clone()),
            ),
        };

    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::HostRuntime,
        source_protocol: ServiceDiagSource::HostRuntime.protocol_tag().to_string(),
        operation: op,
        terminal,
        publish_intent,
        correlation,
        diagnostics,
        raw_status,
        raw_rc: None,
        error_code,
        error_message,
    };
    validate_envelope(&env)?;
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ace_entry::{AceDiagnostic, AceValue};

    fn base_report(outcome: AceOutcome) -> AceRunReport {
        AceRunReport {
            engine: "av",
            outcome,
            diag_count: 0,
            diagnostics: Vec::new(),
            callee_count: None,
            rejected_count: None,
            wall_ms: 0.1,
            console: None,
        }
    }

    #[test]
    fn v01_all_six_ace_outcomes_project_and_roundtrip() {
        let corr = RequestCorrelation {
            request_id: Some("req-6-outcomes".into()),
            file_id: Some("main.at".into()),
            doc_version: Some(3),
            snapshot: Some("snap-abc".into()),
            generation: Some(2),
            component_or_instance: None,
            hold_token: None,
        };

        // 1. Success
        let r_ok = base_report(AceOutcome::Success {
            value: AceValue::I32(42),
            steps: 12,
        });
        let e_ok = from_ace_run_report("run", &r_ok, corr.clone()).unwrap();
        assert_eq!(e_ok.terminal, ServiceTerminalKind::Success);
        assert_eq!(e_ok.publish_intent, PublishIntent::PublishCleanClear);
        assert!(e_ok.diagnostics.is_empty());

        // 2. Diagnostic (multi-diagnostic order + same code across different stages + no-location item)
        let mut r_diag = base_report(AceOutcome::Diagnostic {
            stage: "bind".into(),
            code: "source.unresolved".into(),
            message: "unknown `nosuch`".into(),
            span: Some(AceSpan { start: 28, end: 34 }),
        });
        r_diag.diag_count = 3;
        r_diag.diagnostics = vec![
            AceDiagnostic {
                module: "util.at".into(),
                function: Some("hello".into()),
                stage: "bind".into(),
                code: "source.unresolved".into(),
                message: "unknown `nosuch`".into(),
                span: Some(AceSpan { start: 28, end: 34 }),
            },
            AceDiagnostic {
                module: "util.at".into(),
                function: None,
                stage: "verify".into(),
                code: "source.unresolved".into(),
                message: "unresolved type".into(),
                span: None, // missing span stays None!
            },
            AceDiagnostic {
                module: "main.at".into(),
                function: Some("main".into()),
                stage: "text".into(),
                code: "source.syntax".into(),
                message: "trailing token".into(),
                span: Some(AceSpan { start: 40, end: 42 }),
            },
        ];
        let e_diag = from_ace_run_report("check", &r_diag, corr.clone()).unwrap();
        assert_eq!(e_diag.terminal, ServiceTerminalKind::SourceDiagnostic);
        assert_eq!(e_diag.publish_intent, PublishIntent::PublishDiagnostics);
        assert_eq!(e_diag.diagnostics.len(), 3);
        assert_eq!(e_diag.diagnostics[0].stage, "bind");
        assert_eq!(e_diag.diagnostics[1].stage, "verify");
        assert_eq!(e_diag.diagnostics[1].code, "source.unresolved");
        assert_eq!(e_diag.diagnostics[1].span, None);
        assert_eq!(e_diag.diagnostics[2].stage, "text");

        // 3. Denied (authorization — never downgraded to SourceDiagnostic!)
        let r_den = base_report(AceOutcome::Denied {
            code: "ace.grant/denied".into(),
            message: "capability foreign.scalar not granted".into(),
        });
        let e_den = from_ace_run_report("run", &r_den, corr.clone()).unwrap();
        assert_eq!(e_den.terminal, ServiceTerminalKind::AuthorizationDenied);
        assert_eq!(e_den.publish_intent, PublishIntent::RetainLastGood);
        assert_eq!(e_den.error_code.as_deref(), Some("ace.grant/denied"));

        // 4. ResourceDenied
        let r_res = base_report(AceOutcome::ResourceDenied {
            kind: "steps".into(),
            message: "instruction step budget exhausted".into(),
        });
        let e_res = from_ace_run_report("run", &r_res, corr.clone()).unwrap();
        assert_eq!(e_res.terminal, ServiceTerminalKind::ResourceDenied);
        assert_eq!(e_res.publish_intent, PublishIntent::RetainLastGood);
        assert_eq!(e_res.error_code.as_deref(), Some("steps"));

        // 5. Cancelled
        let r_can = base_report(AceOutcome::Cancelled);
        let e_can = from_ace_run_report("run", &r_can, corr.clone()).unwrap();
        assert_eq!(e_can.terminal, ServiceTerminalKind::Cancelled);
        assert_eq!(e_can.publish_intent, PublishIntent::RetainLastGood);

        // 6. HostFailure
        let r_host = base_report(AceOutcome::HostFailure {
            code: "ace.host/executor-unregistered".into(),
            message: "no executor installed".into(),
        });
        let e_host = from_ace_run_report("run", &r_host, corr).unwrap();
        assert_eq!(e_host.terminal, ServiceTerminalKind::TransportFailure);
        assert_eq!(e_host.publish_intent, PublishIntent::RetainLastGood);

        // Round-trip every one of the 6 envelopes through JSON encode/decode.
        for env in [e_ok, e_diag, e_den, e_res, e_can, e_host] {
            let wire = encode_service_diagnostic(&env).expect("encode");
            let decoded = decode_service_diagnostic(&wire).expect("decode");
            assert_eq!(decoded, env);
        }
    }

    #[test]
    fn v01_frozen_byte_sample_and_invalid_version_refusals() {
        // Hand-frozen legal JSON sample checked by independent decoder.
        let frozen = br#"{"schema":"auto.service-diagnostic/1","version":1,"source":"rust-frontend","source_protocol":"ace-core/diagnostic","operation":"check","terminal":"source-diagnostic","publish_intent":"publish-diagnostics","correlation":{"request_id":"req-1","file_id":"util.at","doc_version":1},"diagnostics":[{"stage":"bind","code":"bind.unresolved","message":"unknown `nosuch`","span":{"start":28,"end":34},"file_id":"util.at"}]}"#;
        let decoded = decode_service_diagnostic(frozen).expect("frozen sample decodes");
        assert_eq!(decoded.source, ServiceDiagSource::RustFrontend);
        assert_eq!(decoded.diagnostics.len(), 1);
        assert_eq!(
            decoded.diagnostics[0].span,
            Some(ByteSpan { start: 28, end: 34 })
        );
        assert_eq!(decoded.correlation.snapshot, None); // missing stays None

        // Unsupported version rejected.
        let bad_ver = String::from_utf8(frozen.to_vec())
            .unwrap()
            .replace("\"version\":1", "\"version\":2");
        let err = decode_service_diagnostic(bad_ver.as_bytes()).unwrap_err();
        assert_eq!(err.code, "diag.unsupported-version");

        // Failure claiming PublishCleanClear rejected (cannot wipe diagnostics on failure!).
        let bad_clear = br#"{"schema":"auto.service-diagnostic/1","version":1,"source":"host-runtime","source_protocol":"auto-host-runtime/ace-outcome","operation":"run","terminal":"authorization-denied","publish_intent":"publish-clean-clear","correlation":{},"diagnostics":[],"error_code":"ace.denied"}"#;
        let err = decode_service_diagnostic(bad_clear).unwrap_err();
        assert_eq!(err.code, "diag.forbidden-publish-on-failure");

        // SourceDiagnostic with 0 diagnostics rejected (prevents accidental clear).
        let empty_src = br#"{"schema":"auto.service-diagnostic/1","version":1,"source":"m5-project-session","source_protocol":"M5PS/1","operation":"complete","terminal":"source-diagnostic","publish_intent":"publish-diagnostics","correlation":{"request_id":"r1"},"diagnostics":[]}"#;
        let err = decode_service_diagnostic(empty_src).unwrap_err();
        assert_eq!(err.code, "diag.empty-source-diagnostics");
    }

    #[test]
    fn v02_utf16_crlf_emoji_empty_eof_and_mid_codepoint_rejection() {
        // Empty document: 0..0 -> (0,0)..(0,0); 0..1 -> out of bounds.
        let r_empty = byte_span_to_utf16_range("", ByteSpan { start: 0, end: 0 }).unwrap();
        assert_eq!(
            r_empty,
            Utf16Range {
                start: Utf16Position { line: 0, col: 0 },
                end: Utf16Position { line: 0, col: 0 },
            }
        );
        assert_eq!(
            byte_span_to_utf16_range("", ByteSpan { start: 0, end: 1 })
                .unwrap_err()
                .code,
            "diag.span-out-of-bounds"
        );

        // CRLF + CJK (1 UTF-16 unit, 3 UTF-8 bytes) + emoji (2 UTF-16 units, 4 UTF-8 bytes) + EOF.
        let doc = "pub fn hello() int { return nosuch }\r\n// A中😀x";
        // `nosuch` on line 0: cols 28..34
        let r_nosuch = byte_span_to_utf16_range(doc, ByteSpan { start: 28, end: 34 }).unwrap();
        assert_eq!(r_nosuch.start, Utf16Position { line: 0, col: 28 });
        assert_eq!(r_nosuch.end, Utf16Position { line: 0, col: 34 });

        // `x` after `// A中😀`: line 1, `// A` = 4, `中` = 1, `😀` = 2 -> col 7..8
        let x_start = doc.rfind('x').unwrap() as u64;
        let r_x = byte_span_to_utf16_range(
            doc,
            ByteSpan {
                start: x_start,
                end: x_start + 1,
            },
        )
        .unwrap();
        assert_eq!(r_x.start, Utf16Position { line: 1, col: 7 });
        assert_eq!(r_x.end, Utf16Position { line: 1, col: 8 });

        // EOF span: len..len
        let eof = doc.len() as u64;
        let r_eof = byte_span_to_utf16_range(
            doc,
            ByteSpan {
                start: eof,
                end: eof,
            },
        )
        .unwrap();
        assert_eq!(r_eof.start, Utf16Position { line: 1, col: 8 });

        // Mid-codepoint inside `😀` (4 bytes) -> MUST reject!
        let emoji_start = doc.find('😀').unwrap() as u64;
        assert_eq!(
            byte_span_to_utf16_range(
                doc,
                ByteSpan {
                    start: emoji_start + 1,
                    end: emoji_start + 4,
                }
            )
            .unwrap_err()
            .code,
            "diag.span-mid-codepoint"
        );
    }

    #[test]
    fn v03_correlation_validates_request_hold_and_control_frames() {
        // Normal complete envelope must match request_id & snapshot.
        let complete_env = ServiceDiagnosticEnvelope {
            schema: SERVICE_DIAGNOSTIC_SCHEMA.into(),
            version: SERVICE_DIAGNOSTIC_VERSION,
            source: ServiceDiagSource::M5ProjectSession,
            source_protocol: "M5PS/1".into(),
            operation: "complete".into(),
            terminal: ServiceTerminalKind::Success,
            publish_intent: PublishIntent::PublishCleanClear,
            correlation: RequestCorrelation {
                request_id: Some("req-current".into()),
                snapshot: Some("snap-v2".into()),
                generation: Some(2),
                ..Default::default()
            },
            diagnostics: vec![],
            raw_status: Some("ok".into()),
            raw_rc: Some(0),
            error_code: None,
            error_message: None,
        };
        let exp_match = ExpectedCorrelation {
            request_id: Some("req-current".into()),
            snapshot: Some("snap-v2".into()),
            generation: Some(2),
            ..Default::default()
        };
        validate_correlation(&complete_env, &exp_match).expect("matching correlation passes");

        let exp_wrong_req = ExpectedCorrelation {
            request_id: Some("req-other".into()),
            snapshot: Some("snap-v2".into()),
            generation: Some(2),
            ..Default::default()
        };
        assert_eq!(
            validate_correlation(&complete_env, &exp_wrong_req)
                .unwrap_err()
                .code,
            "diag.correlation-request-mismatch"
        );

        // Legal historical `read_hold`: request_id is from historical check, validated by held snapshot!
        let hold_env = ServiceDiagnosticEnvelope {
            operation: "read_hold".into(),
            correlation: RequestCorrelation {
                request_id: Some("req-old-v1".into()),
                snapshot: Some("snap-v1".into()),
                hold_token: Some(7),
                ..Default::default()
            },
            ..complete_env.clone()
        };
        let exp_hold = ExpectedCorrelation {
            request_id: Some("req-current".into()),
            snapshot: Some("snap-v1".into()),
            is_historical_hold_read: true,
            ..Default::default()
        };
        validate_correlation(&hold_env, &exp_hold).expect("legal historical hold read passes");

        // Control frame without check body (`open`/`hold`/`close`) passes under ControlOnly.
        let ctrl_env = ServiceDiagnosticEnvelope {
            operation: "hold".into(),
            publish_intent: PublishIntent::ControlOnly,
            correlation: RequestCorrelation {
                hold_token: Some(7),
                ..Default::default()
            },
            ..complete_env
        };
        validate_correlation(&ctrl_env, &exp_match).expect("control-only frame passes");
    }
}
