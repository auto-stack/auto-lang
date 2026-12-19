//! Spans, pipeline stages, surface facts, and diagnostics (PLAN-017).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    pub fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end.min(src.len())]
    }
}

/// Pipeline stage that produced a diagnostic.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Text,
    Bind,
    Verify,
    Capability,
    Backend,
    Link,
    Run,
}

impl Stage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Stage::Text => "text",
            Stage::Bind => "bind",
            Stage::Verify => "verify",
            Stage::Capability => "capability",
            Stage::Backend => "backend",
            Stage::Link => "link",
            Stage::Run => "run",
        }
    }
}

/// PLAN-969 (AUDIT-03, 1024 F03): the STRUCTURED profile-surface fact a
/// Text-stage diagnostic carries when it belongs to an escalation class
/// owned by a WIDER source profile. Escalation ladders route on THIS
/// fact — never on diagnostic message text, so rewording a message can
/// never change profile routing. `None` (every producer that does not
/// explicitly tag) means "not an escalation candidate": terminal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceFact {
    /// A single character owned by a wider profile (numeric `&`/`|`/`^`
    /// on the narrower faces).
    OwnedCharacter,
    /// A token spelling owned by a wider profile (aggregates `[`, `..`).
    OwnedToken,
    /// A construct shape owned by a wider profile (tuple literal comma,
    /// named-ctor `{` after an ident).
    OwnedShape,
    /// The projector's own "not part of this source profile" refusal
    /// (`source.unsupported` at the Text stage).
    ProfileSurface,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub stage: Stage,
    pub code: String,
    pub message: String,
    pub span: Span,
    /// PLAN-969 (AUDIT-03): optional structured surface fact (see
    /// [`SurfaceFact`]); `None` on every untagged producer.
    pub surface: Option<SurfaceFact>,
}

impl Diagnostic {
    pub fn new(stage: Stage, code: &str, message: impl Into<String>, span: Span) -> Self {
        Diagnostic {
            stage,
            code: code.to_string(),
            message: message.into(),
            span,
            surface: None,
        }
    }

    /// PLAN-969 (AUDIT-03): attach the structured surface fact this
    /// diagnostic's escalation class is (builder form — the message
    /// stays purely human-readable).
    pub fn tagged(mut self, surface: SurfaceFact) -> Self {
        self.surface = Some(surface);
        self
    }

    /// Human-readable one-line rendering with 1-based line/column.
    pub fn render(&self, path: &str, src: &str) -> String {
        let (line, col) = line_col(src, self.span.start);
        format!(
            "{}:{}:{}: error[{}/{}]: {}",
            path,
            line,
            col,
            self.stage.as_str(),
            self.code,
            self.message
        )
    }
}

pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(src.len());
    let before = &src[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = before.rfind('\n').map_or(offset + 1, |p| offset - p);
    (line, col)
}
