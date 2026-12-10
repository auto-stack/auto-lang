//! Error types and diagnostics for AutoLang
//!
//! This module provides comprehensive error reporting with source locations,
//! error codes, and helpful suggestions using the `miette` diagnostic library.
//!
//! PLAN-793：本模块自 auto-lang/src/error.rs 逐字迁入（诊断 code/severity/
//! help/labels/span/Display 零漂移，V02 冻结 golden 对拍）；auto-lang 侧
//! SDK `auto_lang_core::error` 保留同一类型；auto-lang 0.2 不再公开旧模块。

// Allow unused assignments in error structs - these fields are used by the Diagnostic macro
#![allow(unused_assignments)]

use auto_val::AutoStr;
use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

// PLAN-1320 Wave 1A：词法层错误/位置助手从 auto-lex 下沉至本 crate 单一定义
//（auto-lex 经 re-export 保持同一类型与函数，诊断 code/label/span 零转换损失）。

#[derive(Debug, PartialEq, Eq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Pos {
    pub line: usize,
    pub at: usize,
    pub pos: usize,
    pub len: usize,
}

impl std::fmt::Display for Pos {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.line, self.at, self.len)
    }
}

pub type LexResult<T> = std::result::Result<T, LexError>;

pub fn pos_to_span(pos: Pos) -> SourceSpan {
    SourceSpan::new(pos.pos.into(), pos.len.into())
}

pub fn span_from(offset: usize, len: usize) -> SourceSpan {
    SourceSpan::new(offset.into(), len.into())
}

#[derive(Error, Diagnostic, Debug, Clone)]
pub enum LexerError {
    /// Unknown escape sequence in character literal
    #[error("unknown escape sequence")]
    #[diagnostic(
        code(auto_lexer_E0001),
        help("Valid escape sequences are: \\n, \\t, \\r, \\0, \\\\, \\'")
    )]
    UnknownEscapeSequence {
        sequence: String,
        #[label("unknown escape sequence")]
        span: SourceSpan,
    },

    /// Unterminated character literal
    #[error("unterminated character literal")]
    #[diagnostic(
        code(auto_lexer_E0002),
        help("Character literals must be enclosed in single quotes (')")
    )]
    UnterminatedChar {
        #[label("character literal not closed")]
        span: SourceSpan,
    },

    /// Empty character literal
    #[error("empty character literal")]
    #[diagnostic(
        code(auto_lexer_E0003),
        help("Character literals must contain exactly one character")
    )]
    EmptyChar {
        #[label("empty character literal")]
        span: SourceSpan,
    },

    /// Invalid identifier start
    #[error("invalid identifier")]
    #[diagnostic(
        code(auto_lexer_E0004),
        help("Identifiers must start with a letter or underscore")
    )]
    InvalidIdentifierStart {
        character: String,
        #[label("identifiers must start with a letter or underscore")]
        span: SourceSpan,
    },

    /// Unknown character
    #[error("unknown character")]
    #[diagnostic(
        code(auto_lexer_E0005),
        help("This character is not valid in AutoLang source code")
    )]
    UnknownCharacter {
        character: String,
        #[label("unknown character")]
        span: SourceSpan,
    },
}

#[derive(Error, Debug, Clone)]
pub enum LexError {
    #[error(transparent)]
    Lexer(#[from] LexerError),

    #[error("{0}")]
    Raw(String),
}

impl From<String> for LexError {
    fn from(msg: String) -> Self {
        LexError::Raw(msg)
    }
}

impl<'a> From<&'a str> for LexError {
    fn from(msg: &'a str) -> Self {
        LexError::Raw(msg.to_string())
    }
}

fn multiple_errors_display(errors: &[AutoError], count: &usize, plural: &str) -> String {
    let mut msg = format!("aborting due to {} previous error{}", count, plural);
    for (i, err) in errors.iter().enumerate() {
        msg.push_str(&format!("\n  error[{}]: {}", i + 1, err));
    }
    msg
}

// Re-export commonly used types
pub use miette::{MietteError, Result};

/// Calculate Levenshtein distance between two strings
///
/// Returns the minimum number of single-character edits (insertions, deletions, or substitutions)
/// required to change one string into the other.
fn levenshtein_distance(s1: &str, s2: &str) -> usize {
    let chars1: Vec<char> = s1.chars().collect();
    let chars2: Vec<char> = s2.chars().collect();
    let m = chars1.len();
    let n = chars2.len();

    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }

    let mut matrix = vec![vec![0; n + 1]; m + 1];

    for i in 0..=m {
        matrix[i][0] = i;
    }
    for j in 0..=n {
        matrix[0][j] = j;
    }

    for i in 1..=m {
        for j in 1..=n {
            let cost = if chars1[i - 1] == chars2[j - 1] { 0 } else { 1 };
            matrix[i][j] = [
                matrix[i - 1][j] + 1,        // deletion
                matrix[i][j - 1] + 1,        // insertion
                matrix[i - 1][j - 1] + cost, // substitution
            ]
            .iter()
            .min()
            .copied()
            .unwrap();
        }
    }

    matrix[m][n]
}

/// Find the best match from a list of candidates using Levenshtein distance
///
/// Returns the candidate with the smallest distance if it's within a reasonable threshold,
/// otherwise returns None.
pub fn find_best_match(target: &str, candidates: &[String]) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }

    let mut best_match = None;
    let mut best_distance = usize::MAX;

    for candidate in candidates {
        let distance = levenshtein_distance(target, candidate);

        // Threshold: allow up to 3 edits, or 30% of the target length, whichever is larger
        let threshold = std::cmp::max(3, target.len() / 3);

        if distance < best_distance && distance <= threshold {
            best_distance = distance;
            best_match = Some(candidate.clone());
        }
    }

    best_match
}

/// Syntax error with attached source code for displaying code snippets
#[derive(Debug, Clone)]
pub struct SyntaxErrorWithSource {
    pub source: NamedSource<String>,
    pub error: SyntaxError,
}

impl std::fmt::Display for SyntaxErrorWithSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl std::error::Error for SyntaxErrorWithSource {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl Diagnostic for SyntaxErrorWithSource {
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.code()
    }

    fn severity(&self) -> Option<miette::Severity> {
        self.error.severity()
    }

    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.help()
    }

    fn url<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.url()
    }

    fn labels<'a>(&'a self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + 'a>> {
        self.error.labels()
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        Some(&self.source)
    }
}

/// Lexer error with attached source code for displaying code snippets
#[derive(Debug, Clone)]
pub struct LexerErrorWithSource {
    pub source: NamedSource<String>,
    pub error: LexerError,
}

impl std::fmt::Display for LexerErrorWithSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl std::error::Error for LexerErrorWithSource {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl Diagnostic for LexerErrorWithSource {
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.code()
    }

    fn severity(&self) -> Option<miette::Severity> {
        self.error.severity()
    }

    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.help()
    }

    fn url<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.error.url()
    }

    fn labels<'a>(&'a self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + 'a>> {
        self.error.labels()
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        Some(&self.source)
    }
}

/// Generic message error with attached source code for displaying code snippets
#[derive(Debug, Clone)]
pub struct MsgWithSource {
    pub source: NamedSource<String>,
    pub message: String,
    pub span: SourceSpan,
    pub help: Option<String>,
}

impl std::fmt::Display for MsgWithSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for MsgWithSource {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}

impl Diagnostic for MsgWithSource {
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        Some(Box::new("auto_link_E0401"))
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(miette::Severity::Error)
    }

    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.help
            .as_ref()
            .map(|h| Box::new(h.clone()) as Box<dyn std::fmt::Display>)
    }

    fn labels<'a>(&'a self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + 'a>> {
        let offset = self.span.offset();
        let len = self.span.len();
        Some(Box::new(std::iter::once(miette::LabeledSpan::new(
            Some(self.message.clone()),
            offset,
            len,
        ))))
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        Some(&self.source)
    }
}

/// Alias for Result type with AutoLang errors
pub type AutoResult<T> = std::result::Result<T, AutoError>;

/// Comprehensive error type for AutoLang compiler
///
/// This enum encompasses all possible errors that can occur during
/// compilation, parsing, type checking, and evaluation.
#[derive(Error, Debug, Clone)]
pub enum AutoError {
    /// Lexer errors during tokenization
    #[error(transparent)]
    Lexer(#[from] LexerError),

    /// Lexer errors with source code
    #[error(transparent)]
    LexerWithSource(#[from] LexerErrorWithSource),

    /// Syntax errors during parsing
    #[error(transparent)]
    Syntax(#[from] SyntaxError),

    /// Syntax errors with source code
    #[error(transparent)]
    SyntaxWithSource(#[from] SyntaxErrorWithSource),

    /// Type errors
    #[error(transparent)]
    Type(#[from] TypeError),

    /// Name/binding errors (undefined variables, duplicate definitions)
    #[error(transparent)]
    Name(#[from] NameError),

    /// Runtime errors (division by zero, index out of bounds, etc.)
    #[error(transparent)]
    Runtime(#[from] RuntimeError),

    /// Compile-time execution errors (Plan 095)
    #[error(transparent)]
    Comptime(#[from] ComptimeError),

    /// Multiple errors collected during parsing with error recovery
    #[error("{}", multiple_errors_display(errors, count, plural))]
    MultipleErrors {
        count: usize,
        plural: String,
        errors: Vec<AutoError>,
    },

    /// Compiler warnings
    #[error(transparent)]
    Warning(#[from] Warning),

    /// IO errors (file reading, etc.)
    #[error("{0}")]
    Io(String),

    /// Generic error message (for converting from other error types)
    #[error("{0}")]
    Msg(String),

    /// Generic error message with source context (for linker errors, etc.)
    #[error("{0}")]
    MsgWithSource(#[from] MsgWithSource),
}

// Manual implementation of Diagnostic for AutoError to properly delegate
impl Diagnostic for AutoError {
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        match self {
            AutoError::Lexer(e) => e.code(),
            AutoError::LexerWithSource(e) => e.code(),
            AutoError::Syntax(e) => e.code(),
            AutoError::SyntaxWithSource(e) => e.code(),
            AutoError::Type(e) => e.code(),
            AutoError::Name(e) => e.code(),
            AutoError::Runtime(e) => e.code(),
            AutoError::Comptime(e) => e.code(),
            AutoError::MultipleErrors { .. } => Some(Box::new("auto_syntax_E0099")),
            AutoError::Warning(e) => e.code(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.code(),
        }
    }

    fn severity(&self) -> Option<miette::Severity> {
        match self {
            AutoError::Lexer(e) => e.severity(),
            AutoError::LexerWithSource(e) => e.severity(),
            AutoError::Syntax(e) => e.severity(),
            AutoError::SyntaxWithSource(e) => e.severity(),
            AutoError::Type(e) => e.severity(),
            AutoError::Name(e) => e.severity(),
            AutoError::Runtime(e) => e.severity(),
            AutoError::Comptime(e) => e.severity(),
            AutoError::MultipleErrors { .. } => Some(miette::Severity::Error),
            AutoError::Warning(e) => e.severity(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.severity(),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        match self {
            AutoError::Lexer(e) => e.help(),
            AutoError::LexerWithSource(e) => e.help(),
            AutoError::Syntax(e) => e.help(),
            AutoError::SyntaxWithSource(e) => e.help(),
            AutoError::Type(e) => e.help(),
            AutoError::Name(e) => e.help(),
            AutoError::Runtime(e) => e.help(),
            AutoError::Comptime(e) => e.help(),
            AutoError::MultipleErrors { .. } => {
                Some(Box::new("Fix the reported errors and try again"))
            }
            AutoError::Warning(e) => e.help(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.help(),
        }
    }

    fn url<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        match self {
            AutoError::Lexer(e) => e.url(),
            AutoError::LexerWithSource(e) => e.url(),
            AutoError::Syntax(e) => e.url(),
            AutoError::SyntaxWithSource(e) => e.url(),
            AutoError::Type(e) => e.url(),
            AutoError::Name(e) => e.url(),
            AutoError::Runtime(e) => e.url(),
            AutoError::Comptime(e) => e.url(),
            AutoError::MultipleErrors { .. } => None,
            AutoError::Warning(e) => e.url(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.url(),
        }
    }

    fn labels<'a>(&'a self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + 'a>> {
        match self {
            AutoError::Lexer(e) => e.labels(),
            AutoError::LexerWithSource(e) => e.labels(),
            AutoError::Syntax(e) => e.labels(),
            AutoError::SyntaxWithSource(e) => e.labels(),
            AutoError::Type(e) => e.labels(),
            AutoError::Name(e) => e.labels(),
            AutoError::Runtime(e) => e.labels(),
            AutoError::Comptime(e) => e.labels(),
            AutoError::MultipleErrors { errors, .. } => {
                // Return labels from the first error
                errors.first()?.labels()
            }
            AutoError::Warning(e) => e.labels(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.labels(),
        }
    }

    fn related<'a>(&'a self) -> Option<Box<dyn Iterator<Item = &'a dyn miette::Diagnostic> + 'a>> {
        match self {
            AutoError::MultipleErrors { errors, .. } => Some(Box::new(
                errors.iter().map(|e| e as &dyn miette::Diagnostic),
            )),
            _ => None,
        }
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        match self {
            AutoError::Lexer(e) => e.source_code(),
            AutoError::LexerWithSource(e) => e.source_code(),
            AutoError::Syntax(e) => e.source_code(),
            AutoError::SyntaxWithSource(e) => e.source_code(),
            AutoError::Type(e) => e.source_code(),
            AutoError::Name(e) => e.source_code(),
            AutoError::Runtime(e) => e.source_code(),
            AutoError::Comptime(e) => e.source_code(),
            AutoError::MultipleErrors { errors, .. } => {
                // Return source code from the first error
                errors.first()?.source_code()
            }
            AutoError::Warning(e) => e.source_code(),
            AutoError::Io(_) => None,
            AutoError::Msg(_) => None,
            AutoError::MsgWithSource(e) => e.source_code(),
        }
    }
}

impl From<String> for AutoError {
    fn from(msg: String) -> Self {
        AutoError::Msg(msg)
    }
}

impl From<std::io::Error> for AutoError {
    fn from(err: std::io::Error) -> Self {
        AutoError::Io(err.to_string())
    }
}

impl<'a> From<&'a str> for AutoError {
    fn from(msg: &'a str) -> Self {
        AutoError::Msg(msg.to_string())
    }
}

/// PLAN-789：auto-lex 词法面全集错误 → 聚合器等价投影。
/// 结构化五变体 → `AutoError::Lexer`（与抽取前旧臂同型：旧 lexer 直接返回
/// `LexerError::X.into()`）；raw-block 字符串错误 → `AutoError::Msg`
/// （旧臂 `String.into()` 投影一致，无诊断 code）。parser 内 `self.lexer.next()?`
/// 经此转换，诊断 code/span/Display 逐字保持。
impl From<LexError> for AutoError {
    fn from(e: LexError) -> Self {
        match e {
            LexError::Lexer(le) => AutoError::Lexer(le),
            LexError::Raw(msg) => AutoError::Msg(msg),
        }
    }
}

impl AutoError {
    /// Attach source code to a syntax error
    pub fn with_source(err: SyntaxError, name: String, code: String) -> Self {
        AutoError::SyntaxWithSource(SyntaxErrorWithSource {
            source: NamedSource::new(name, code),
            error: err,
        })
    }

    /// Attach source code to a lexer error
    pub fn with_source_lexer(err: LexerError, name: String, code: String) -> Self {
        AutoError::LexerWithSource(LexerErrorWithSource {
            source: NamedSource::new(name, code),
            error: err,
        })
    }
}

// ============================================================================
// Lexer Errors (E0001-E0099) —— 单一定义在 auto-lex（`auto_lex::error::
// LexerError`），上方 re-export；auto-lang 只保留聚合（AutoError::Lexer）
// 与带源包装（LexerErrorWithSource）。
// ============================================================================

// ============================================================================
// Syntax Errors (E0101-E0199)
// ============================================================================

/// Syntax errors during parsing
#[derive(Error, Diagnostic, Debug, Clone)]
pub enum SyntaxError {
    /// Unexpected token encountered
    #[error("unexpected token")]
    #[diagnostic(
        code(auto_syntax_E0001),
        help("Expected {expected}, but found {found}")
    )]
    UnexpectedToken {
        expected: String,
        found: String,
        #[label("unexpected token")]
        span: SourceSpan,
    },

    /// Invalid expression syntax
    #[error("invalid expression syntax")]
    #[diagnostic(
        code(auto_syntax_E0002),
        help("This expression is not valid in the current context")
    )]
    InvalidExpression {
        #[label("here")]
        span: SourceSpan,
    },

    /// Unterminated string literal
    #[error("unterminated string literal")]
    #[diagnostic(
        code(auto_syntax_E0003),
        help("Add a closing quote (\") to end the string")
    )]
    UnterminatedString {
        #[label("string starts here")]
        span: SourceSpan,
    },

    /// Unterminated comment
    #[error("unterminated comment")]
    #[diagnostic(code(auto_syntax_E0004), help("Add '*/' to close the comment"))]
    UnterminatedComment {
        #[label("comment starts here")]
        span: SourceSpan,
    },

    /// Invalid escape sequence
    #[error("invalid escape sequence")]
    #[diagnostic(
        code(auto_syntax_E0005),
        help("Use standard escape sequences like \\n, \\t, \\\\, etc.")
    )]
    InvalidEscapeSequence {
        sequence: String,
        #[label("invalid escape sequence")]
        span: SourceSpan,
    },

    /// Missing closing delimiter
    #[error("missing closing delimiter")]
    #[diagnostic(
        code(auto_syntax_E0006),
        help("Add '{delimiter}' to close this {context}")
    )]
    MissingDelimiter {
        delimiter: String,
        context: String,
        #[label("opened here")]
        span: SourceSpan,
    },

    /// Generic syntax error
    #[error("{message}")]
    #[diagnostic(code(auto_syntax_E0007))]
    Generic {
        message: String,
        #[label("{}", message)]
        span: SourceSpan,
    },
}

// ============================================================================
// Type Errors (E0101-E0199)
// ============================================================================

/// Type checking errors
#[derive(Error, Diagnostic, Debug, Clone)]
pub enum TypeError {
    /// Type mismatch
    #[error("type mismatch")]
    #[diagnostic(
        code(auto_type_E0101),
        help("Expected type '{expected}', but found '{found}'")
    )]
    Mismatch {
        expected: String,
        found: String,
        #[label("this expression has type '{found}'")]
        span: SourceSpan,
    },

    /// Invalid operation for type
    #[error("invalid operation for type")]
    #[diagnostic(
        code(auto_type_E0102),
        help("The operation '{op}' is not supported for values of type '{ty}'")
    )]
    InvalidOperation {
        op: String,
        ty: String,
        #[label("cannot perform '{op}' on type '{ty}'")]
        span: SourceSpan,
    },

    /// Not a callable type
    #[error("not a callable type")]
    #[diagnostic(
        code(auto_type_E0103),
        help("Only functions can be called, but this expression has type '{ty}'")
    )]
    NotCallable {
        ty: String,
        #[label("not a function")]
        span: SourceSpan,
    },

    /// Invalid array index
    #[error("invalid array index")]
    #[diagnostic(
        code(auto_type_E0104),
        help("Array indices must be integers, but this has type '{ty}'")
    )]
    InvalidIndexType {
        ty: String,
        #[label("this expression has type '{ty}', not an integer")]
        span: SourceSpan,
    },

    /// Invalid array size
    #[error("invalid array size")]
    #[diagnostic(
        code(auto_type_E0105),
        help("Array size must be a constant integer expression")
    )]
    InvalidArraySize {
        #[label("not a constant integer")]
        span: SourceSpan,
    },

    /// Field type mismatch in type instantiation
    #[error("field type mismatch")]
    #[diagnostic(
        code(auto_type_E0106),
        help("Check the type definition and ensure the value matches the expected type")
    )]
    FieldMismatch {
        field: String,
        expected: String,
        found: String,
        #[label("field `{field}` expects type `{expected}`, found `{found}`")]
        span: SourceSpan,
    },

    /// Type does not satisfy constraint (Plan 061 Phase 2)
    #[error("Type '{type_name}' does not satisfy constraint '{spec_name}'")]
    #[diagnostic(
        code(auto_type_E0201),
        help("Ensure the type implements all required methods from the spec")
    )]
    ConstraintViolation {
        type_name: String,
        spec_name: String,
        #[label("type '{type_name}' doesn't implement spec '{spec_name}'")]
        span: SourceSpan,
    },

    /// Undefined spec (Plan 061 Phase 2)
    #[error("Undefined spec: '{name}'")]
    #[diagnostic(
        code(auto_type_E0202),
        help("Check that the spec is defined before using it in a constraint")
    )]
    UndefinedSpec {
        name: String,
        #[label("unknown spec '{name}'")]
        span: SourceSpan,
    },

    /// Cannot get type declaration (Plan 061 Phase 2)
    #[error("Cannot get type declaration for type '{type_}'")]
    #[diagnostic(
        code(auto_type_E0203),
        help("This type cannot be used in a constraint")
    )]
    CannotGetDecl {
        type_: String,
        #[label("invalid type for constraint")]
        span: SourceSpan,
    },

    /// Cannot modify view parameter (Plan 088 Phase 6)
    #[error("Cannot modify view parameter '{param}'")]
    #[diagnostic(
        code(auto_type_E0204),
        help("View parameters are immutable. Consider using 'mut' instead of 'view' if you need to modify it")
    )]
    CannotModifyViewParam {
        // = auto-lang ast::Name 的同一底层类型（AutoStr 别名），字段类型
        // 身份保持；构造侧零转换。
        param: AutoStr,
        #[label("parameter '{param}' is declared as view (immutable)")]
        #[label("consider using 'mut' instead")]
        span: SourceSpan,
    },
}

// ============================================================================
// Name Errors (E0201-E0299)
// ============================================================================

/// Name resolution and binding errors
#[derive(Error, Debug, Clone)]
pub enum NameError {
    /// Undefined variable
    #[error("undefined variable")]
    UndefinedVariable {
        name: String,
        span: SourceSpan,
        /// Suggested variable name (if a similar one exists)
        suggested: Option<String>,
    },

    /// Duplicate definition
    #[error("duplicate definition")]
    DuplicateDefinition {
        name: String,
        span: SourceSpan,
        original_span: Option<SourceSpan>,
    },

    /// Cannot assign to immutable variable
    #[error("cannot assign to immutable variable")]
    ImmutableAssignment { name: String, span: SourceSpan },

    /// Undefined function
    #[error("undefined function: {name}")]
    UndefinedFunction {
        name: String,
        span: SourceSpan,
        /// Suggested function name (if a similar one exists)
        suggested: Option<String>,
    },
}

// Manual Diagnostic implementation for NameError to support dynamic suggestions
impl Diagnostic for NameError {
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        match self {
            NameError::UndefinedVariable { .. } => Some(Box::new("auto_name_E0201")),
            NameError::DuplicateDefinition { .. } => Some(Box::new("auto_name_E0202")),
            NameError::ImmutableAssignment { .. } => Some(Box::new("auto_name_E0203")),
            NameError::UndefinedFunction { .. } => Some(Box::new("auto_name_E0204")),
        }
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(miette::Severity::Error)
    }

    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        match self {
            NameError::UndefinedVariable {
                name, suggested, ..
            } => {
                if let Some(suggestion) = suggested {
                    Some(Box::new(format!(
                        "Variable '{}' is not defined in this scope. Did you mean '{}'?",
                        name, suggestion
                    )))
                } else {
                    Some(Box::new(format!(
                        "Variable '{}' is not defined in this scope",
                        name
                    )))
                }
            }
            NameError::DuplicateDefinition { name, .. } => Some(Box::new(format!(
                "The name '{}' is already defined in this scope",
                name
            ))),
            NameError::ImmutableAssignment { name, .. } => Some(Box::new(format!(
                "Use 'mut' instead of 'let' to make '{}' mutable",
                name
            ))),
            NameError::UndefinedFunction {
                name, suggested, ..
            } => {
                if let Some(suggestion) = suggested {
                    Some(Box::new(format!(
                        "Function '{}' is not defined. Did you mean '{}'?",
                        name, suggestion
                    )))
                } else {
                    Some(Box::new(format!("Function '{}' is not defined", name)))
                }
            }
        }
    }

    fn labels<'a>(&'a self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + 'a>> {
        match self {
            NameError::UndefinedVariable { name, span, .. } => {
                let offset = span.offset();
                let len = span.len();
                Some(Box::new(std::iter::once(miette::LabeledSpan::new(
                    Some(format!("variable '{}' not found", name)),
                    offset,
                    len,
                ))))
            }
            NameError::DuplicateDefinition { name, span, .. } => {
                let offset = span.offset();
                let len = span.len();
                Some(Box::new(std::iter::once(miette::LabeledSpan::new(
                    Some(format!("'{}' is already defined", name)),
                    offset,
                    len,
                ))))
            }
            NameError::ImmutableAssignment { name, span } => {
                let offset = span.offset();
                let len = span.len();
                Some(Box::new(std::iter::once(miette::LabeledSpan::new(
                    Some(format!("'{}' is immutable", name)),
                    offset,
                    len,
                ))))
            }
            NameError::UndefinedFunction { name, span, .. } => {
                let offset = span.offset();
                let len = span.len();
                Some(Box::new(std::iter::once(miette::LabeledSpan::new(
                    Some(format!("function '{}' not found", name)),
                    offset,
                    len,
                ))))
            }
        }
    }

    fn url<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        None
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        None
    }
}

impl NameError {
    /// Create an UndefinedVariable error with automatic suggestion
    pub fn undefined_variable(name: String, span: SourceSpan, candidates: &[String]) -> Self {
        let suggested = find_best_match(&name, candidates);
        NameError::UndefinedVariable {
            name,
            span,
            suggested,
        }
    }

    /// Create an UndefinedFunction error with automatic suggestion
    pub fn undefined_function(name: String, span: SourceSpan, candidates: &[String]) -> Self {
        let suggested = find_best_match(&name, candidates);
        NameError::UndefinedFunction {
            name,
            span,
            suggested,
        }
    }
}

// ============================================================================
// Runtime Errors (E0301-E0399)
// ============================================================================

/// Runtime evaluation errors
#[derive(Error, Diagnostic, Debug, Clone)]
pub enum RuntimeError {
    /// Division by zero
    #[error("division by zero")]
    #[diagnostic(code(auto_runtime_E0301), help("Division by zero is undefined"))]
    DivisionByZero {
        #[label("attempting to divide by zero")]
        span: SourceSpan,
    },

    /// Modulo by zero
    #[error("modulo by zero")]
    #[diagnostic(code(auto_runtime_E0302), help("Modulo by zero is undefined"))]
    ModuloByZero {
        #[label("attempting modulo by zero")]
        span: SourceSpan,
    },

    /// Index out of bounds
    #[error("index out of bounds")]
    #[diagnostic(
        code(auto_runtime_E0303),
        help("Index {index} is out of bounds for array of length {len}")
    )]
    IndexOutOfBounds {
        index: i64,
        len: i64,
        #[label("index {index} is out of bounds")]
        span: SourceSpan,
    },

    /// Invalid assignment target
    #[error("invalid assignment target")]
    #[diagnostic(code(auto_runtime_E0304), help("Cannot assign to this expression"))]
    InvalidAssignmentTarget {
        #[label("not a valid assignment target")]
        span: SourceSpan,
    },

    /// Break outside loop
    #[error("break outside loop")]
    #[diagnostic(
        code(auto_runtime_E0305),
        help("'break' can only be used inside loops")
    )]
    BreakOutsideLoop {
        #[label("'break' statement not inside a loop")]
        span: SourceSpan,
    },

    /// Out of memory (heap allocation failure)
    #[error("out of memory")]
    #[diagnostic(
        code(auto_runtime_E0306),
        help("The heap has run out of available memory")
    )]
    OutOfMemory,
}

// ============================================================================
// Warning Errors (W0001-W0099)
// ============================================================================

/// Compiler warnings
///
/// These don't prevent compilation but indicate potential issues
#[derive(Error, Diagnostic, Debug, Clone)]
pub enum Warning {
    /// Unused variable warning
    #[error("unused variable")]
    #[diagnostic(
        code(auto_warning_W0001),
        severity(warning),
        help("Variable '{name}' is defined but never used")
    )]
    UnusedVariable {
        name: String,
        #[label("unused variable '{name}'")]
        span: SourceSpan,
    },

    /// Unused import warning
    #[error("unused import")]
    #[diagnostic(
        code(auto_warning_W0002),
        severity(warning),
        help("Import '{path}' is not used in this module")
    )]
    UnusedImport {
        path: String,
        #[label("unused import '{path}'")]
        span: SourceSpan,
    },

    /// Dead code warning
    #[error("dead code")]
    #[diagnostic(
        code(auto_warning_W0003),
        severity(warning),
        help("This code will never be executed")
    )]
    DeadCode {
        #[label("unreachable code")]
        span: SourceSpan,
    },

    /// Implicit type conversion warning
    #[error("implicit type conversion")]
    #[diagnostic(
        code(auto_warning_W0004),
        severity(warning),
        help("Implicit conversion from '{from}' to '{to}'")
    )]
    ImplicitTypeConversion {
        from: String,
        to: String,
        #[label("implicit conversion")]
        span: SourceSpan,
    },

    /// Deprecated feature warning
    #[error("deprecated feature")]
    #[diagnostic(
        code(auto_warning_W0005),
        severity(warning),
        help("'{name}' is deprecated: {message}")
    )]
    DeprecatedFeature {
        name: String,
        message: String,
        #[label("deprecated feature '{name}'")]
        span: SourceSpan,
    },

    /// Plan 425 复审债务:widget 体块关键字拼写近失告警——view 可选化后,
    /// 未知块关键字(如 `veiw {}`)静默解析为视图元素;与已知块关键字
    /// Damerau-Levenshtein 距离为 1 且后随 `{` 时告警提示正确拼写。
    #[error("suspicious block keyword")]
    #[diagnostic(
        code(auto_warning_W0009),
        severity(warning),
        help("'{found}' looks like a misspelling of the block keyword '{suggestion}' — it was parsed as a view element")
    )]
    SuspiciousBlockKeyword {
        found: String,
        suggestion: String,
        #[label("did you mean '{suggestion}'?")]
        span: SourceSpan,
    },

    /// Plan 126: Invalid .go usage warning
    /// .go should only be applied to Future types
    #[error("invalid .go usage")]
    #[diagnostic(
        code(auto_warning_W0006),
        severity(warning),
        help(".go should be applied to a Future type (found '{found}')")
    )]
    InvalidGoUsage {
        found: String,
        #[label(".go applied here")]
        span: SourceSpan,
    },

    /// Plan 310: Ownership escape analysis fell back to a smart pointer.
    /// The compiler could not prove a value stays local, so it was wrapped
    /// in `Rc<RefCell<T>>` (Tier 3) or cloned (Tier 2) instead of borrowing.
    #[error("ownership fallback to smart pointer")]
    #[diagnostic(
        code(auto_warning_W0007),
        severity(warning),
        help("'{name}' could not be borrowed safely: {reason}. Fallback: {tier_desc}. To avoid this, restructure so the value does not escape its scope, or use an explicit clone.")
    )]
    EscapeFallback {
        name: String,
        reason: String,
        tier_desc: String,
        #[label("'{name}' fell back to {tier_desc}")]
        span: SourceSpan,
    },

    /// Plan 310 Phase 4: Potential reference cycle in a struct definition.
    /// A field contains an indirect self-reference (e.g. `List<Self>`), which
    /// compiles but may form an Rc/Arc cycle if shared, causing a memory leak.
    /// Suggests Weak<T> for back-references.
    #[error("potential reference cycle")]
    #[diagnostic(
        code(auto_warning_W0008),
        severity(warning),
        help("'{name}' may form a reference cycle: {reason}. Consider Weak<T> for back-references to avoid leaks.")
    )]
    RcCycle {
        name: String,
        reason: String,
        #[label("potential cycle in '{name}'")]
        span: SourceSpan,
    },
}

// ============================================================================
// Compile-Time Execution Errors (E0400-E0499) - Plan 095
// ============================================================================

/// Errors during compile-time execution
#[derive(Error, Diagnostic, Debug, Clone)]
pub enum ComptimeError {
    /// compile_error() was called
    #[error("compile_error: {message}")]
    #[diagnostic(
        code(auto_comptime_E0401),
        help("This error was triggered by compile_error() at compile time")
    )]
    CompileError {
        message: String,
        #[label("compile_error called here")]
        span: SourceSpan,
    },

    /// Non-deterministic operation at compile time
    #[error("non-deterministic operation not allowed at compile time")]
    #[diagnostic(
        code(auto_comptime_E0402),
        help(
            "Operations like I/O, random, and time are not allowed during compile-time execution"
        )
    )]
    NonDeterministic {
        operation: String,
        #[label("non-deterministic operation")]
        span: SourceSpan,
    },

    /// Resource limit exceeded at compile time
    #[error("compile-time resource limit exceeded")]
    #[diagnostic(code(auto_comptime_E0403), help("{limit}: {value} (limit: {max})"))]
    ResourceLimit {
        limit: String,
        value: String,
        max: String,
        #[label("limit exceeded here")]
        span: SourceSpan,
    },

    /// Undefined compile-time constant
    #[error("undefined compile-time constant")]
    #[diagnostic(
        code(auto_comptime_E0404),
        help("'{name}' is not defined as a compile-time constant. Available: OS, ARCH, DEBUG, VERSION")
    )]
    UndefinedConstant {
        name: String,
        #[label("undefined constant")]
        span: SourceSpan,
    },

    /// Type mismatch in compile-time expression
    #[error("type mismatch in compile-time expression")]
    #[diagnostic(
        code(auto_comptime_E0405),
        help("Expected {expected}, but found {found}")
    )]
    TypeMismatch {
        expected: String,
        found: String,
        #[label("type mismatch")]
        span: SourceSpan,
    },

    /// Unreachable code in #is statement
    #[error("unreachable branch in #is")]
    #[diagnostic(
        code(auto_comptime_E0406),
        help("This branch will never be reached because a previous branch always matches")
    )]
    UnreachableBranch {
        #[label("unreachable branch")]
        span: SourceSpan,
    },
}

/// Attach source code to any error for displaying code snippets
pub fn attach_source(err: AutoError, name: String, code: String) -> AutoError {
    match err {
        AutoError::Lexer(e) => AutoError::LexerWithSource(LexerErrorWithSource {
            source: NamedSource::new(name, code),
            error: e,
        }),
        AutoError::Syntax(e) => AutoError::SyntaxWithSource(SyntaxErrorWithSource {
            source: NamedSource::new(name, code),
            error: e,
        }),
        AutoError::MultipleErrors {
            count,
            plural,
            mut errors,
        } => {
            // Attach source to each error in the list
            for error in errors.iter_mut() {
                *error = attach_source(error.clone(), name.clone(), code.clone());
            }
            AutoError::MultipleErrors {
                count,
                plural,
                errors,
            }
        }
        AutoError::Msg(msg) => AutoError::MsgWithSource(MsgWithSource {
            source: NamedSource::new(name, code),
            message: msg,
            span: SourceSpan::new(0usize.into(), 0usize.into()),
            help: None,
        }),
        _ => err,
    }
}

/// Print an error using Miette's rich diagnostic format
///
/// This function formats the error with source code snippets, error codes,
/// and helpful suggestions when available.
///
/// # Example
///
/// ```rust,ignore
/// use auto_diagnostics::error::{print_error, AutoError};
///
/// if let Err(e) = some_operation() {
///     print_error(&e);
/// }
/// ```
pub fn print_error(err: &AutoError) {
    eprintln!("{:?}", miette::Report::new(err.clone()));
}

/// Format an error as a string using Miette's diagnostic format
///
/// Useful for capturing error output in tests or logs.
pub fn format_error(err: &AutoError) -> String {
    format!("{:?}", miette::Report::new(err.clone()))
}
