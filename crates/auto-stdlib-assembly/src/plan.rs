//! Resolver output shared by batch, persistent and emission entry points.
use std::path::{Path, PathBuf};

use miette::Diagnostic;

use auto_diagnostics::error::{AutoError, AutoResult, MsgWithSource};

use super::model::{fnv1a64, AssemblyContext, AssemblyTarget, LayerKind, ParseStatus};

#[derive(Debug, Clone)]
pub struct AssemblyPlan {
    pub module: String,
    pub context: AssemblyContext,
    pub public_path: PathBuf,
    pub target_path: Option<PathBuf>,
    pub boundary: Option<usize>,
    pub source: String,
    pub fingerprint: u64,
}

impl AssemblyPlan {
    pub fn selection(&self) -> super::model::LayerSelection {
        let public = self
            .boundary
            .map(|boundary| &self.source[..boundary - 1])
            .unwrap_or(&self.source);
        super::model::LayerSelection {
            module: self.module.clone(),
            target: self.context.target,
            public_file: self.public_path.to_string_lossy().into(),
            context_file: self
                .target_path
                .as_ref()
                .map(|path| path.to_string_lossy().into()),
            candidate_files: Vec::new(),
            context_byte_boundary: self.boundary,
            public_hash: fnv1a64(public),
            context_hash: self
                .boundary
                .map(|boundary| fnv1a64(&self.source[boundary..])),
            source: self.source.clone(),
        }
    }
    pub fn from_resolved(
        module: &str,
        public: &Path,
        context: AssemblyContext,
    ) -> AutoResult<Self> {
        let public_path = public.canonicalize()?;
        let public_source = std::fs::read_to_string(&public_path)?;
        let stem = public_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AutoError::Msg("invalid module filename".into()))?
            .strip_suffix(".at")
            .ok_or_else(|| AutoError::Msg("expected public .at source".into()))?;
        let selected =
            public_path.with_file_name(format!("{stem}{}", context.target.context_extension()));
        let mut source = public_source.clone();
        let mut target_path = None;
        let mut boundary = None;
        // VM consumes Auto bodies. Host emitters consume their host provider;
        // side-layer files remain candidates until an emitter implements them.
        let stdlib = super::loader::repo_stdlib_root()?;
        let rust_auto_layer =
            context.target == AssemblyTarget::Rust && !public_path.starts_with(&stdlib);
        if (matches!(context.target, AssemblyTarget::Vm | AssemblyTarget::C) || rust_auto_layer)
            && selected.is_file()
        {
            let layer_source = std::fs::read_to_string(&selected)?;
            reject_conflicts(
                module,
                &public_path,
                &public_source,
                &selected,
                &layer_source,
                match context.target {
                    AssemblyTarget::Vm => LayerKind::Vm,
                    AssemblyTarget::Rust => LayerKind::Rust,
                    AssemblyTarget::C => LayerKind::C,
                },
            )?;
            source.push('\n');
            boundary = Some(source.len());
            source.push_str(&layer_source);
            target_path = Some(selected);
        }
        let fingerprint = fnv1a64(&format!(
            "{:?}|{:?}|{}|{}|{}|{}",
            context.target,
            context.environment,
            module,
            target_path
                .as_ref()
                .map(|p| p.file_name().unwrap_or_default().to_string_lossy())
                .unwrap_or_default(),
            super::providers::catalog_content_fingerprint(),
            source
        ));
        Ok(Self {
            module: module.into(),
            context,
            public_path,
            target_path,
            boundary,
            source,
            fingerprint,
        })
    }

    /// Translate parser labels against the concatenation to the owning source.
    /// No second parse or mutation of the live TypeStore occurs on this path.
    pub fn map_error(&self, error: AutoError) -> AutoError {
        if let AutoError::MultipleErrors {
            count,
            plural,
            errors,
        } = error
        {
            return AutoError::MultipleErrors {
                count,
                plural,
                errors: errors.into_iter().map(|e| self.map_error(e)).collect(),
            };
        }
        let label = error.labels().and_then(|mut labels| labels.next());
        let (offset, length) = label.map(|l| (l.offset(), l.len())).unwrap_or((0, 0));
        let (path, source, offset) = match (self.boundary, &self.target_path) {
            (Some(boundary), Some(path)) if offset >= boundary => {
                (path, &self.source[boundary..], offset - boundary)
            }
            (Some(boundary), _) => (&self.public_path, &self.source[..boundary - 1], offset),
            _ => (&self.public_path, self.source.as_str(), offset),
        };
        AutoError::MsgWithSource(MsgWithSource {
            message: format!(
                "{}: {}",
                error
                    .code()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "STDASSEMBLY.PARSE_FAIL".into()),
                error
            ),
            source: miette::NamedSource::new(path.to_string_lossy(), source.to_string()),
            span: (
                offset.min(source.len()),
                length.min(source.len().saturating_sub(offset)),
            )
                .into(),
            help: Some(format!(
                "module {} / {:?} / {:?}",
                self.module, self.context.target, self.context.environment
            )),
        })
    }
}

fn reject_conflicts(
    module: &str,
    public_path: &Path,
    public_source: &str,
    target_path: &Path,
    target_source: &str,
    target_kind: LayerKind,
) -> AutoResult<()> {
    let public = super::loader::parse_layer(
        public_source,
        LayerKind::Public,
        public_path.display().to_string(),
    );
    let target = super::loader::parse_layer(
        target_source,
        target_kind,
        target_path.display().to_string(),
    );
    // Dependent type declarations may require the combined parser; it remains
    // authoritative for parse errors. Only compare successfully parsed symbols.
    if !matches!(public.parse, ParseStatus::Parsed { .. })
        || !matches!(target.parse, ParseStatus::Parsed { .. })
    {
        return Ok(());
    }
    for declaration in &public.symbols {
        for implementation in target
            .symbols
            .iter()
            .filter(|s| s.name == declaration.name && s.kind == declaration.kind)
        {
            let signature_drift = implementation.has_body
                && match (&declaration.signature, &implementation.signature) {
                    (Some(public), Some(selected)) => {
                        public.parameters != selected.parameters
                            || public.parameter_modes != selected.parameter_modes
                            || public.returns != selected.returns
                            || public.is_static != selected.is_static
                            || public.has_self != selected.has_self
                            || public.generics != selected.generics
                    }
                    _ => false,
                };
            if signature_drift
                || (declaration.has_body && (implementation.has_body || implementation.is_vm_decl))
            {
                let errors = [
                    (&public_path, public_source, declaration.source_span),
                    (&target_path, target_source, implementation.source_span),
                ]
                .into_iter()
                .map(|(path, source, span)| {
                    let (start, length) = span.unwrap_or((0, 0));
                    AutoError::MsgWithSource(MsgWithSource {
                        message: format!(
                            "{}: {module}.{} {}",
                            if signature_drift {
                                "STDASSEMBLY.SIGNATURE_DRIFT"
                            } else {
                                "STDASSEMBLY.PROVIDER_CONFLICT"
                            },
                            declaration.name,
                            if signature_drift {
                                "public and target signatures differ"
                            } else {
                                "has multiple bodies"
                            }
                        ),
                        source: miette::NamedSource::new(
                            path.to_string_lossy(),
                            source.to_string(),
                        ),
                        span: (start, length).into(),
                        help: None,
                    })
                })
                .collect();
                return Err(AutoError::MultipleErrors {
                    count: 2,
                    plural: "s".into(),
                    errors,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod plan738_repairs {
    use super::*;
    use crate::session::AssemblySession;

    #[test]
    fn duplicate_body_rejected_before_registration() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("m.at"), "pub fn f() int { return 1 }\n").unwrap();
        std::fs::write(dir.path().join("m.vm.at"), "#[vm]\npub fn f() int;\n").unwrap();
        let mut session = AssemblySession::new();
        session.add_source_dir(dir.path().to_path_buf());
        let error = session.resolve_uses("use m: *").unwrap_err();
        assert!(error.to_string().contains("PROVIDER_CONFLICT"), "{error:?}");
        assert!(session.layer_selections.is_empty());
    }

    #[test]
    fn renamed_layer_changes_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("m.at"), "pub fn f() int;\n").unwrap();
        std::fs::write(dir.path().join("m.vm.at"), "#[vm]\npub fn f() int;\n").unwrap();
        let before =
            super::super::loader::stdlib_assembly_fingerprint(dir.path(), AssemblyTarget::Vm)
                .unwrap();
        std::fs::rename(dir.path().join("m.vm.at"), dir.path().join("m.rs.at")).unwrap();
        assert_ne!(
            before,
            super::super::loader::stdlib_assembly_fingerprint(dir.path(), AssemblyTarget::Vm)
                .unwrap()
        );
    }

    #[test]
    fn unreadable_text_remains_a_layer_and_refuses_receipt() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("bad.at"), [0xff, 0xfe]).unwrap();
        let inventory = super::super::loader::scan_inventory(dir.path());
        assert_eq!(inventory.files_total, 1);
        assert_eq!(inventory.module("bad").unwrap().layers.len(), 1);
        assert!(matches!(
            inventory.module("bad").unwrap().layers[0].parse,
            ParseStatus::Failed { .. }
        ));
        assert!(
            super::super::loader::stdlib_assembly_fingerprint(dir.path(), AssemblyTarget::Vm)
                .is_err()
        );
    }

    #[test]
    fn source_error_keeps_layer_relative_label() {
        let dir = tempfile::tempdir().unwrap();
        let public = "pub fn f() int;\n";
        let target = "pub fn broken(\n";
        std::fs::write(dir.path().join("m.at"), public).unwrap();
        std::fs::write(dir.path().join("m.vm.at"), target).unwrap();
        let plan =
            AssemblyPlan::from_resolved("m", &dir.path().join("m.at"), Default::default()).unwrap();
        let error = AutoError::MsgWithSource(MsgWithSource {
            message: "probe".into(),
            source: miette::NamedSource::new("combined", plan.source.clone()),
            span: (plan.boundary.unwrap() + 7, 3).into(),
            help: None,
        });
        let mapped = plan.map_error(error);
        assert_eq!(mapped.labels().unwrap().next().unwrap().offset(), 7);
        assert!(auto_diagnostics::error::format_error(&mapped).contains("m.vm.at"));
    }
}
