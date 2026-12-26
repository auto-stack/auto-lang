//! PLAN-1470 (M6): Rust frontend (`ace_core::atom_text::Diagnostic`) adapter
//! into the neutral `auto_host_runtime::service_diagnostic` contract.
//!
//! Keeps `auto-host-runtime` 100% free of `ace-core` dependencies (L04).

use ace_core::atom_text::{Diagnostic, SurfaceFact};
use auto_host_runtime::service_diagnostic::{
    validate_envelope, ByteSpan, DiagValidationError, PublishIntent, RequestCorrelation,
    ServiceDiagItem, ServiceDiagSource, ServiceDiagnosticEnvelope, ServiceTerminalKind,
    SERVICE_DIAGNOSTIC_SCHEMA, SERVICE_DIAGNOSTIC_VERSION,
};

fn surface_fact_tag(fact: SurfaceFact) -> &'static str {
    match fact {
        SurfaceFact::OwnedCharacter => "owned-character",
        SurfaceFact::OwnedToken => "owned-token",
        SurfaceFact::OwnedShape => "owned-shape",
        SurfaceFact::ProfileSurface => "profile-surface",
    }
}

/// Project one `ace_core::atom_text::Diagnostic` into a neutral `ServiceDiagItem`,
/// preserving stage, code, message, exact byte span, and optional `SurfaceFact`.
pub fn project_core_diagnostic(diag: &Diagnostic, file_id: Option<&str>) -> ServiceDiagItem {
    ServiceDiagItem {
        stage: diag.stage.as_str().to_string(),
        code: diag.code.clone(),
        message: diag.message.clone(),
        span: Some(ByteSpan {
            start: diag.span.start as u64,
            end: diag.span.end as u64,
        }),
        file_id: file_id.map(str::to_string),
        decl_kind: None,
        decl_span: None,
        slice: None,
        surface_fact: diag.surface.map(|s| surface_fact_tag(s).to_string()),
    }
}

/// Project a non-empty list of Rust frontend `Diagnostic`s in original order
/// into a validated `ServiceDiagnosticEnvelope`.
pub fn from_ace_core_diagnostics(
    operation: impl Into<String>,
    diags: &[Diagnostic],
    file_id: Option<&str>,
    correlation: RequestCorrelation,
) -> Result<ServiceDiagnosticEnvelope, DiagValidationError> {
    let items: Vec<ServiceDiagItem> = diags
        .iter()
        .map(|d| project_core_diagnostic(d, file_id))
        .collect();
    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::RustFrontend,
        source_protocol: ServiceDiagSource::RustFrontend.protocol_tag().to_string(),
        operation: operation.into(),
        terminal: ServiceTerminalKind::SourceDiagnostic,
        publish_intent: PublishIntent::PublishDiagnostics,
        correlation,
        diagnostics: items,
        raw_status: Some("diagnostic".to_string()),
        raw_rc: None,
        error_code: None,
        error_message: None,
    };
    validate_envelope(&env)?;
    Ok(env)
}

/// Project a clean Rust frontend check (zero diagnostics) into a validated
/// `ServiceDiagnosticEnvelope` with `PublishIntent::PublishCleanClear`.
pub fn from_ace_core_clean(
    operation: impl Into<String>,
    correlation: RequestCorrelation,
) -> Result<ServiceDiagnosticEnvelope, DiagValidationError> {
    let env = ServiceDiagnosticEnvelope {
        schema: SERVICE_DIAGNOSTIC_SCHEMA.to_string(),
        version: SERVICE_DIAGNOSTIC_VERSION,
        source: ServiceDiagSource::RustFrontend,
        source_protocol: ServiceDiagSource::RustFrontend.protocol_tag().to_string(),
        operation: operation.into(),
        terminal: ServiceTerminalKind::Success,
        publish_intent: PublishIntent::PublishCleanClear,
        correlation,
        diagnostics: Vec::new(),
        raw_status: Some("clean".to_string()),
        raw_rc: Some(0),
        error_code: None,
        error_message: None,
    };
    validate_envelope(&env)?;
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::atom_text::{Span, Stage};
    use auto_host_runtime::service_diagnostic::{
        byte_span_to_utf16_range, decode_service_diagnostic, encode_service_diagnostic,
        Utf16Position,
    };

    #[test]
    fn p1470_real_ace_core_nosuch_and_surface_fact_projection() {
        // Real Rust frontend compile on a `nosuch` unresolved-symbol sample.
        let bad_src = "fn hello() int { return nosuch }\n";
        let err = ace_core::source::compile_scalar_source(bad_src, "hello", &[])
            .expect_err("nosuch must produce real ace_core diagnostic");
        let corr = RequestCorrelation {
            request_id: Some("req-nosuch-core".into()),
            file_id: Some("util.at".into()),
            doc_version: Some(1),
            ..Default::default()
        };
        let env = from_ace_core_diagnostics("check", &err, Some("util.at"), corr).unwrap();
        assert_eq!(env.source, ServiceDiagSource::RustFrontend);
        assert_eq!(env.terminal, ServiceTerminalKind::SourceDiagnostic);
        assert_eq!(env.publish_intent, PublishIntent::PublishDiagnostics);
        assert!(!env.diagnostics.is_empty());
        let first = &env.diagnostics[0];
        assert_eq!(first.stage, "bind");
        let span = first.span.expect("real span");
        assert_eq!(span, ByteSpan { start: 24, end: 30 });
        assert_eq!(&bad_src[span.start as usize..span.end as usize], "nosuch");
        let range = byte_span_to_utf16_range(bad_src, span).unwrap();
        assert_eq!(range.start, Utf16Position { line: 0, col: 24 });
        assert_eq!(range.end, Utf16Position { line: 0, col: 30 });

        // Round-trip through canonical JSON wire format.
        let wire = encode_service_diagnostic(&env).unwrap();
        let decoded = decode_service_diagnostic(&wire).unwrap();
        assert_eq!(decoded, env);

        // Same code across different stages + SurfaceFact preserved in order.
        let d1 = Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            "tok",
            Span { start: 0, end: 1 },
        )
        .tagged(SurfaceFact::OwnedToken);
        let d2 = Diagnostic::new(
            Stage::Verify,
            "source.unsupported",
            "ver",
            Span { start: 2, end: 5 },
        );
        let multi = from_ace_core_diagnostics(
            "check",
            &[d1, d2],
            Some("main.at"),
            RequestCorrelation::default(),
        )
        .unwrap();
        assert_eq!(multi.diagnostics.len(), 2);
        assert_eq!(multi.diagnostics[0].stage, "text");
        assert_eq!(
            multi.diagnostics[0].surface_fact.as_deref(),
            Some("owned-token")
        );
        assert_eq!(multi.diagnostics[1].stage, "verify");
        assert_eq!(multi.diagnostics[1].surface_fact, None);

        // Clean check produces PublishCleanClear.
        let clean = from_ace_core_clean("check", RequestCorrelation::default()).unwrap();
        assert_eq!(clean.terminal, ServiceTerminalKind::Success);
        assert_eq!(clean.publish_intent, PublishIntent::PublishCleanClear);
        assert!(clean.diagnostics.is_empty());
    }
}
