//! Source pragmas, mode, metadata, and annotations (PLAN-017).

use crate::diag::{Diagnostic, Span, Stage};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SourcePragmas {
    pub script: Option<Span>,
    pub rust: Option<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceMode {
    Normal,
    Script,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SourceMetadata {
    pub pragmas: SourcePragmas,
    pub annotations: Vec<SourceAnnotation>,
    /// Names erased by projection, reserved when generating records.
    pub projected_type_names: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceAnnotation {
    pub declaration: String,
    pub owner_span: Span,
    pub span: Span,
    pub av_visible: bool,
    pub kind: SourceAnnotationKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SourceAnnotationKind {
    /// Alternating record-name and field-name templates in round order.
    CtFields {
        templates: Vec<String>,
    },
    /// Instance method name template applied to each generated field.
    CtGetters {
        template: String,
    },
    /// Generate a mutable write method for each writable field.
    CtSetters {
        template: String,
    },
    /// A single new method built from explicitly selected source bodies.
    CtMethods {
        output: String,
        inputs: Vec<String>,
    },
    /// One output and one method signature shared by imported components.
    CtMerge {
        output: String,
        method: String,
        /// Import, priority, mode and direct dependencies, in source order.
        components: Vec<[String; 4]>,
    },
    /// A component record. Its typed links are resolved by the package binder.
    CtComponent {
        mode: String,
        borrowed: String,
        /// Method name, priority and selection mode.
        policies: Vec<[String; 3]>,
    },
    /// An output record template and the explicitly imported root components.
    CtEntity {
        record: String,
        roots: Vec<String>,
    },
    /// Registry output name, stable ID ledger and active entity imports.
    CtRegistry {
        record: String,
        ledger: String,
        /// Imported entity and its canonical key followed by aliases.
        entries: Vec<[String; 2]>,
    },
    /// Local spelling of an imported record, then output name templates.
    CtFrom {
        input: String,
        record: String,
        field: String,
    },
    Api {
        method: String,
        path: String,
    },
    Export {
        abi: String,
    },
    Rust {
        name: String,
        arguments: Option<Span>,
    },
}

impl SourcePragmas {
    pub fn mode(self, path: &str) -> SourceMode {
        if self.rust.is_some() {
            SourceMode::Normal
        } else if self.script.is_some()
            || std::path::Path::new(path)
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                .is_some_and(|ext| ext.eq_ignore_ascii_case("as"))
        {
            SourceMode::Script
        } else {
            SourceMode::Normal
        }
    }

    pub fn insert(&mut self, name: &str, span: Span) -> Result<(), Diagnostic> {
        let slot = match name {
            "script" => &mut self.script,
            "rust" => &mut self.rust,
            _ => unreachable!("source mode is a schema contextual name"),
        };
        if slot.is_some() {
            return Err(Diagnostic::new(
                Stage::Bind,
                "source.attribute-duplicate",
                format!("duplicate file pragma `{name}`"),
                span,
            ));
        }
        *slot = Some(span);
        Ok(())
    }

    pub fn merge(&mut self, next: Self) -> Result<(), Diagnostic> {
        if let Some(span) = next.script {
            self.insert("script", span)?;
        }
        if let Some(span) = next.rust {
            self.insert("rust", span)?;
        }
        Ok(())
    }
}
