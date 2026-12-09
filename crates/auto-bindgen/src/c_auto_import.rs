//! FFI-2C: Annotation-free C header importer (`c_auto_import`).
//!
//! Parses real preprocessed C declarations (`cl /EP` stream or standalone header)
//! without requiring `// auto-ffi-c` comments, extracts typedef chains, enums,
//! `CStructDef`s, explicit opaque handles, and function prototypes, generates
//! CRT-free `const char*` / non-void handle drop shims, and projects onto the
//! shared `ace.foreign.manual/2` manifest with explicit `foreign.unsafe-raw-ptr`
//! capability gating for raw-pointer functions.

use crate::c_import::{parse_cb_c_val, parse_general_cb_parts, CHandleDecl, C_TARGET};
use crate::rust_import::ImportError;
use ace_foreign_contract::manual::{ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP};
use ace_foreign_contract::resource::{
    CEnumDef, CFieldType, CStructDef, CallbackMode, CallbackSig, CallbackVal, OpaqueHandleDef,
    ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, ViewRole, RESOURCE_CAP,
    RESOURCE_SIG_FORMAT, STORABLE_CALLBACK_CAP, UNSAFE_RAW_PTR_CAP,
};
use ace_foreign_contract::{FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT};
use std::collections::{BTreeMap, BTreeSet};

pub const C_AUTO_IMPORT_FORMAT: &str = "auto.bindgen.c-auto/1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CAutoImportConfig {
    pub provider: String,
    pub target: String,
    pub include_symbols: Vec<String>,
    pub include_prefixes: Vec<String>,
    pub exclude_symbols: Vec<String>,
    pub handles: Vec<CHandleDecl>,
    pub allow_unsafe: bool,
    pub generate_cstr_shims: bool,
    pub storable_callbacks: Vec<String>,
}

impl CAutoImportConfig {
    pub fn new(provider: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            target: C_TARGET.to_string(),
            include_symbols: Vec::new(),
            include_prefixes: Vec::new(),
            exclude_symbols: Vec::new(),
            handles: Vec::new(),
            allow_unsafe: false,
            generate_cstr_shims: true,
            storable_callbacks: Vec::new(),
        }
    }

    fn allows_symbol(&self, name: &str) -> bool {
        if self.exclude_symbols.iter().any(|s| s == name) {
            return false;
        }
        if !self.include_symbols.is_empty() {
            return self.include_symbols.iter().any(|s| s == name);
        }
        // C standard / MSVC CRT headers (<stddef.h>, <corecrt.h>) expose internal
        // `_*` / `__*` symbols (e.g. `_set_errno`, `__security_check_cookie`); skip
        // reserved leading-underscore declarations unless explicitly named.
        if name.starts_with('_') {
            return false;
        }
        if !self.include_prefixes.is_empty()
            && !self
                .include_prefixes
                .iter()
                .any(|p| name.starts_with(p.as_str()))
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum SafetyClass {
    Safe,
    UnsafeRawPtr,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum CSkipReason {
    Variadic,
    UnsupportedParamType(String),
    UnsupportedReturnType(String),
    UnsafeRawPtr(String),
    ExcludedByFilter,
    DuplicateSymbol,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CImportedSymbol {
    pub source_name: String,
    pub export_symbol: String,
    pub safety: SafetyClass,
    pub shimmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CSkippedSymbol {
    pub name: String,
    pub reason: CSkipReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct CAutoImportReport {
    pub imported: Vec<CImportedSymbol>,
    pub skipped: Vec<CSkippedSymbol>,
}

#[derive(Debug, Clone)]
pub struct CAutoImportOutput {
    pub manifest: ManualManifest,
    pub shim_source: Option<String>,
    pub constants: Vec<(String, i32)>,
    pub report: CAutoImportReport,
}

fn err(code: &'static str, message: impl Into<String>) -> ImportError {
    ImportError {
        code,
        message: message.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Ident(String),
    Number(String),
    StringLit,
    CharLit,
    Ellipsis,
    Punct(char),
}

fn tokenize_c(src: &str) -> Vec<Tok> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut out = Vec::new();
    while i < n {
        let b = bytes[i];
        // Skip whitespace
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Skip preprocessor lines (# ... until unescaped newline)
        if b == b'#' {
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n && bytes[i + 1] == b'\n' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\\' && i + 2 < n && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n'
                {
                    i += 3;
                    continue;
                }
                if bytes[i] == b'\n' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Line comment
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            continue;
        }
        // Wide/UTF-8 string prefix L"..." / u8"..." / "..."
        if b == b'"' {
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(Tok::StringLit);
            continue;
        }
        if b == b'\'' {
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                } else if bytes[i] == b'\'' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(Tok::CharLit);
            continue;
        }
        // Ellipsis
        if b == b'.' && i + 2 < n && bytes[i + 1] == b'.' && bytes[i + 2] == b'.' {
            out.push(Tok::Ellipsis);
            i += 3;
            continue;
        }
        // Two-char shift operators kept as individual punct chars or handled in enum eval
        // Identifiers
        if b.is_ascii_alphabetic() || b == b'_' || b == b'$' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            out.push(Tok::Ident(
                String::from_utf8_lossy(&bytes[start..i]).into_owned(),
            ));
            continue;
        }
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < n
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            out.push(Tok::Number(
                String::from_utf8_lossy(&bytes[start..i]).into_owned(),
            ));
            continue;
        }
        out.push(Tok::Punct(b as char));
        i += 1;
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CPrim {
    Void,
    Bool,
    Char,
    SChar,
    UChar,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CTypeAst {
    Prim(CPrim),
    Named(String),
    StructRef(String),
    EnumRef(String),
    UnionRef(String),
    Ptr {
        inner: Box<CTypeAst>,
        is_const: bool,
    },
    Array {
        elem: Box<CTypeAst>,
        len: Option<u32>,
    },
    FnPtr,
    FnPtrSig(CallbackSig),
}

impl CTypeAst {
    fn display(&self) -> String {
        match self {
            CTypeAst::Prim(p) => format!("{p:?}"),
            CTypeAst::Named(n) => n.clone(),
            CTypeAst::StructRef(n) => format!("struct {n}"),
            CTypeAst::EnumRef(n) => format!("enum {n}"),
            CTypeAst::UnionRef(n) => format!("union {n}"),
            CTypeAst::Ptr { inner, is_const } => {
                if *is_const {
                    format!("const {}*", inner.display())
                } else {
                    format!("{}*", inner.display())
                }
            }
            CTypeAst::Array { elem, len } => match len {
                Some(n) => format!("{}[{n}]", elem.display()),
                None => format!("{}[]", elem.display()),
            },
            CTypeAst::FnPtr => "fn(*)".to_string(),
            CTypeAst::FnPtrSig(sig) => sig.spell(),
        }
    }
}

#[derive(Debug, Clone)]
struct ParsedCParam {
    ty: CTypeAst,
}

#[derive(Debug, Clone)]
struct ParsedCFn {
    name: String,
    ret: CTypeAst,
    params: Vec<ParsedCParam>,
    variadic: bool,
}

#[derive(Debug, Default)]
struct ParsedCHeader {
    typedefs: BTreeMap<String, CTypeAst>,
    cstructs: BTreeMap<String, CStructDef>,
    struct_tags: BTreeMap<String, String>,
    opaques: BTreeSet<String>,
    cenums: BTreeMap<String, CEnumDef>,
    constants: Vec<(String, i32)>,
    functions: Vec<ParsedCFn>,
}

fn split_top_level_decls(tokens: &[Tok]) -> Vec<Vec<Tok>> {
    let mut items = Vec::new();
    let mut i = 0;
    let mut cur = Vec::new();
    let mut paren = 0i32;
    let mut brace = 0i32;
    while i < tokens.len() {
        // Handle `extern "C" { ... }` wrapper at top level
        if cur.is_empty()
            && paren == 0
            && brace == 0
            && matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "extern")
            && matches!(tokens.get(i + 1), Some(Tok::StringLit))
            && matches!(tokens.get(i + 2), Some(Tok::Punct('{')))
        {
            // Find matching closing `}` and flatten contents into stream; simple approach: skip `extern "C" {` and matching `}`
            i += 3;
            let mut inner_depth = 1i32;
            let inner_start = i;
            while i < tokens.len() && inner_depth > 0 {
                match &tokens[i] {
                    Tok::Punct('{') => inner_depth += 1,
                    Tok::Punct('}') => inner_depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            let inner_end = if inner_depth == 0 { i - 1 } else { i };
            items.extend(split_top_level_decls(&tokens[inner_start..inner_end]));
            continue;
        }
        // Skip MSVC __pragma(...) / _Pragma(...) at top level
        if cur.is_empty()
            && paren == 0
            && brace == 0
            && matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "__pragma" || s == "_Pragma")
            && matches!(tokens.get(i + 1), Some(Tok::Punct('(')))
        {
            i += 2;
            let mut d = 1i32;
            while i < tokens.len() && d > 0 {
                match &tokens[i] {
                    Tok::Punct('(') => d += 1,
                    Tok::Punct(')') => d -= 1,
                    _ => {}
                }
                i += 1;
            }
            continue;
        }

        let tok = tokens[i].clone();
        match &tok {
            Tok::Punct('(') => paren += 1,
            Tok::Punct(')') => paren = (paren - 1).max(0),
            Tok::Punct('{') => brace += 1,
            Tok::Punct('}') => {
                brace = (brace - 1).max(0);
                cur.push(tok);
                i += 1;
                // Function definition ends right after closing brace when next token is not `;` or typedef/decl tail
                if brace == 0 && paren == 0 {
                    // Check if typedef/struct/enum/union follows with a declarator name + `;`
                    let is_aggregate_decl = matches!(
                        cur.first(),
                        Some(Tok::Ident(s)) if matches!(s.as_str(), "typedef" | "struct" | "enum" | "union")
                    );
                    if !is_aggregate_decl {
                        items.push(std::mem::take(&mut cur));
                    }
                }
                continue;
            }
            Tok::Punct(';') if brace == 0 && paren == 0 => {
                items.push(std::mem::take(&mut cur));
                i += 1;
                continue;
            }
            _ => {}
        }
        cur.push(tok);
        i += 1;
    }
    if !cur.is_empty() {
        items.push(cur);
    }
    items
}

fn is_attr_or_cc_kw(s: &str) -> bool {
    matches!(
        s,
        "extern"
            | "__cdecl"
            | "__stdcall"
            | "__fastcall"
            | "__vectorcall"
            | "__thiscall"
            | "__clrcall"
            | "inline"
            | "__inline"
            | "__inline__"
            | "__forceinline"
            | "volatile"
            | "__volatile"
            | "__volatile__"
            | "restrict"
            | "__restrict"
            | "__restrict__"
            | "__extension__"
            | "_Noreturn"
            | "__unaligned"
            | "__ptr32"
            | "__ptr64"
            | "__w64"
    )
}

/// Remove `__declspec(...)`, `__attribute__((...))`, calling conventions, and attributes.
fn strip_qualifiers(tokens: &[Tok]) -> Vec<Tok> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if let Tok::Ident(s) = &tokens[i] {
            if (s == "__declspec" || s == "__attribute__" || s == "__pragma" || s == "_Pragma")
                && matches!(tokens.get(i + 1), Some(Tok::Punct('(')))
            {
                i += 2;
                let mut d = 1i32;
                while i < tokens.len() && d > 0 {
                    match &tokens[i] {
                        Tok::Punct('(') => d += 1,
                        Tok::Punct(')') => d -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                continue;
            }
            if is_attr_or_cc_kw(s) {
                i += 1;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

fn eval_enum_expr(tokens: &[Tok], env: &BTreeMap<String, i64>) -> Option<i64> {
    if tokens.is_empty() {
        return None;
    }
    fn parse_or(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        let mut lhs = parse_xor(toks, p, env)?;
        while matches!(toks.get(*p), Some(Tok::Punct('|'))) && !matches!(toks.get(*p + 1), Some(Tok::Punct('|'))) {
            *p += 1;
            let rhs = parse_xor(toks, p, env)?;
            lhs |= rhs;
        }
        Some(lhs)
    }
    fn parse_xor(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        let mut lhs = parse_and(toks, p, env)?;
        while matches!(toks.get(*p), Some(Tok::Punct('^'))) {
            *p += 1;
            let rhs = parse_and(toks, p, env)?;
            lhs ^= rhs;
        }
        Some(lhs)
    }
    fn parse_and(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        let mut lhs = parse_shift(toks, p, env)?;
        while matches!(toks.get(*p), Some(Tok::Punct('&'))) && !matches!(toks.get(*p + 1), Some(Tok::Punct('&'))) {
            *p += 1;
            let rhs = parse_shift(toks, p, env)?;
            lhs &= rhs;
        }
        Some(lhs)
    }
    fn parse_shift(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        let mut lhs = parse_add(toks, p, env)?;
        loop {
            if matches!(toks.get(*p), Some(Tok::Punct('<')))
                && matches!(toks.get(*p + 1), Some(Tok::Punct('<')))
            {
                *p += 2;
                let rhs = parse_add(toks, p, env)?;
                lhs = lhs.checked_shl(rhs as u32)?;
            } else if matches!(toks.get(*p), Some(Tok::Punct('>')))
                && matches!(toks.get(*p + 1), Some(Tok::Punct('>')))
            {
                *p += 2;
                let rhs = parse_add(toks, p, env)?;
                lhs = lhs.checked_shr(rhs as u32)?;
            } else {
                break;
            }
        }
        Some(lhs)
    }
    fn parse_add(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        let mut lhs = parse_unary(toks, p, env)?;
        loop {
            if matches!(toks.get(*p), Some(Tok::Punct('+'))) {
                *p += 1;
                lhs = lhs.checked_add(parse_unary(toks, p, env)?)?;
            } else if matches!(toks.get(*p), Some(Tok::Punct('-'))) {
                *p += 1;
                lhs = lhs.checked_sub(parse_unary(toks, p, env)?)?;
            } else {
                break;
            }
        }
        Some(lhs)
    }
    fn parse_unary(toks: &[Tok], p: &mut usize, env: &BTreeMap<String, i64>) -> Option<i64> {
        match toks.get(*p) {
            Some(Tok::Punct('-')) => {
                *p += 1;
                parse_unary(toks, p, env).and_then(|v| v.checked_neg())
            }
            Some(Tok::Punct('+')) => {
                *p += 1;
                parse_unary(toks, p, env)
            }
            Some(Tok::Punct('~')) => {
                *p += 1;
                parse_unary(toks, p, env).map(|v| !v)
            }
            Some(Tok::Punct('(')) => {
                *p += 1;
                let v = parse_or(toks, p, env)?;
                if matches!(toks.get(*p), Some(Tok::Punct(')'))) {
                    *p += 1;
                    Some(v)
                } else {
                    None
                }
            }
            Some(Tok::Number(raw)) => {
                *p += 1;
                let mut s = raw.as_str();
                while s.ends_with(['u', 'U', 'l', 'L']) {
                    s = &s[..s.len() - 1];
                }
                if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                    i64::from_str_radix(hex, 16).ok()
                } else {
                    s.parse::<i64>().ok()
                }
            }
            Some(Tok::Ident(name)) => {
                *p += 1;
                env.get(name).copied()
            }
            _ => None,
        }
    }
    let mut pos = 0;
    let v = parse_or(tokens, &mut pos, env)?;
    if pos == tokens.len() {
        Some(v)
    } else {
        None
    }
}

fn parse_c_type_prefix(tokens: &[Tok]) -> Option<(CTypeAst, &[Tok])> {
    if tokens.is_empty() {
        return None;
    }
    let mut i = 0;
    let mut leading_const = false;
    while matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "const") {
        leading_const = true;
        i += 1;
    }
    if i >= tokens.len() {
        return None;
    }
    // Struct / Enum / Union tag
    let mut base = if matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "struct") {
        i += 1;
        let Tok::Ident(tag) = tokens.get(i)? else {
            return None;
        };
        i += 1;
        CTypeAst::StructRef(tag.clone())
    } else if matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "enum") {
        i += 1;
        let Tok::Ident(tag) = tokens.get(i)? else {
            return None;
        };
        i += 1;
        CTypeAst::EnumRef(tag.clone())
    } else if matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "union") {
        i += 1;
        let Tok::Ident(tag) = tokens.get(i)? else {
            return None;
        };
        i += 1;
        CTypeAst::UnionRef(tag.clone())
    } else {
        // Collect base type specifiers (`unsigned`, `signed`, `long`, `short`, `int`, `char`, `double`, `float`, `void`, `_Bool`, `bool`, `__int64`, ...)
        let mut specs: Vec<&str> = Vec::new();
        let mut inner_const = leading_const;
        while let Some(Tok::Ident(w)) = tokens.get(i) {
            if w == "const" {
                inner_const = true;
                i += 1;
                continue;
            }
            let is_spec = matches!(
                w.as_str(),
                "void"
                    | "bool"
                    | "_Bool"
                    | "char"
                    | "short"
                    | "int"
                    | "long"
                    | "signed"
                    | "unsigned"
                    | "float"
                    | "double"
                    | "__int8"
                    | "__int16"
                    | "__int32"
                    | "__int64"
            );
            if is_spec {
                specs.push(w.as_str());
                i += 1;
            } else {
                break;
            }
        }
        leading_const = inner_const;
        if specs.is_empty() {
            let Tok::Ident(name) = tokens.get(i)? else {
                return None;
            };
            i += 1;
            CTypeAst::Named(name.clone())
        } else {
            let prim = classify_prim_specs(&specs)?;
            CTypeAst::Prim(prim)
        }
    };

    // Consume trailing `const` before `*` (e.g. `char const *s`)
    while matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "const") {
        leading_const = true;
        i += 1;
    }

    // Consume pointer stars
    let mut next_const = leading_const;
    while matches!(tokens.get(i), Some(Tok::Punct('*'))) {
        i += 1;
        base = CTypeAst::Ptr {
            inner: Box::new(base),
            is_const: next_const,
        };
        next_const = false;
        // Pointer-level `const` (`char * const p`) makes the pointer itself const, not pointee
        while matches!(tokens.get(i), Some(Tok::Ident(s)) if s == "const") {
            i += 1;
        }
    }

    Some((base, &tokens[i..]))
}

fn classify_prim_specs(specs: &[&str]) -> Option<CPrim> {
    let unsigned = specs.contains(&"unsigned");
    let signed = specs.contains(&"signed");
    if specs == ["void"] {
        return Some(CPrim::Void);
    }
    if specs == ["bool"] || specs == ["_Bool"] {
        return Some(CPrim::Bool);
    }
    if specs == ["float"] {
        return Some(CPrim::F32);
    }
    if specs == ["double"] || (specs.contains(&"long") && specs.contains(&"double")) {
        return Some(CPrim::F64);
    }
    if specs.contains(&"char") {
        return Some(if unsigned {
            CPrim::UChar
        } else if signed {
            CPrim::SChar
        } else {
            CPrim::Char
        });
    }
    if specs.contains(&"__int8") {
        return Some(if unsigned { CPrim::U8 } else { CPrim::I8 });
    }
    if specs.contains(&"__int16") || specs.contains(&"short") {
        return Some(if unsigned { CPrim::U16 } else { CPrim::I16 });
    }
    if specs.contains(&"__int32") {
        return Some(if unsigned { CPrim::U32 } else { CPrim::I32 });
    }
    if specs.contains(&"__int64") {
        return Some(if unsigned { CPrim::U64 } else { CPrim::I64 });
    }
    let long_count = specs.iter().filter(|&&s| s == "long").count();
    if long_count >= 2 {
        return Some(if unsigned { CPrim::U64 } else { CPrim::I64 });
    }
    // Windows x64 LLP64: `long` / `unsigned long` / `int` / `unsigned int` = 32-bit
    if long_count == 1 || specs.contains(&"int") || unsigned || signed {
        return Some(if unsigned { CPrim::U32 } else { CPrim::I32 });
    }
    None
}

fn split_top_level_commas(tokens: &[Tok]) -> Vec<&[Tok]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut p = 0i32;
    let mut b = 0i32;
    let mut br = 0i32;
    for (idx, t) in tokens.iter().enumerate() {
        match t {
            Tok::Punct('(') => p += 1,
            Tok::Punct(')') => p -= 1,
            Tok::Punct('{') => b += 1,
            Tok::Punct('}') => b -= 1,
            Tok::Punct('[') => br += 1,
            Tok::Punct(']') => br -= 1,
            Tok::Punct(',') if p == 0 && b == 0 && br == 0 => {
                parts.push(&tokens[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start <= tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

fn split_semis(tokens: &[Tok]) -> Vec<&[Tok]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut p = 0i32;
    let mut b = 0i32;
    for (idx, t) in tokens.iter().enumerate() {
        match t {
            Tok::Punct('(') => p += 1,
            Tok::Punct(')') => p -= 1,
            Tok::Punct('{') => b += 1,
            Tok::Punct('}') => b -= 1,
            Tok::Punct(';') if p == 0 && b == 0 => {
                parts.push(&tokens[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

fn resolve_type(
    ty: &CTypeAst,
    typedefs: &BTreeMap<String, CTypeAst>,
    depth: usize,
) -> CTypeAst {
    if depth > 16 {
        return ty.clone();
    }
    match ty {
        CTypeAst::Named(n) => {
            if let Some(prim) = stdint_prim(n) {
                return CTypeAst::Prim(prim);
            }
            if let Some(aliased) = typedefs.get(n) {
                return resolve_type(aliased, typedefs, depth + 1);
            }
            ty.clone()
        }
        CTypeAst::Ptr { inner, is_const } => CTypeAst::Ptr {
            inner: Box::new(resolve_type(inner, typedefs, depth + 1)),
            is_const: *is_const,
        },
        CTypeAst::Array { elem, len } => CTypeAst::Array {
            elem: Box::new(resolve_type(elem, typedefs, depth + 1)),
            len: *len,
        },
        other => other.clone(),
    }
}

fn stdint_prim(name: &str) -> Option<CPrim> {
    match name {
        "int8_t" => Some(CPrim::I8),
        "uint8_t" => Some(CPrim::U8),
        "int16_t" => Some(CPrim::I16),
        "uint16_t" => Some(CPrim::U16),
        "int32_t" => Some(CPrim::I32),
        "uint32_t" => Some(CPrim::U32),
        "int64_t" | "intptr_t" | "ptrdiff_t" | "ssize_t" => Some(CPrim::I64),
        "uint64_t" | "size_t" | "uintptr_t" => Some(CPrim::U64),
        "bool" | "_Bool" => Some(CPrim::Bool),
        "char32_t" => Some(CPrim::U32),
        _ => None,
    }
}

fn parse_struct_body(
    body: &[Tok],
    typedefs: &BTreeMap<String, CTypeAst>,
    cstructs: &BTreeMap<String, CStructDef>,
    struct_tags: &BTreeMap<String, String>,
    cenums: &BTreeMap<String, CEnumDef>,
) -> Option<Vec<(String, CFieldType)>> {
    let mut fields = Vec::new();
    for stmt in split_semis(body) {
        if stmt.is_empty() {
            continue;
        }
        // Reject bitfields (`:`), function pointers, nested anonymous structs/unions
        if stmt.iter().any(|t| matches!(t, Tok::Punct(':') | Tok::Punct('{') | Tok::Punct('('))) {
            return None;
        }
        let (mut fty, rest) = parse_c_type_prefix(stmt)?;
        let (fname, arr_len) = match rest {
            [Tok::Ident(n)] => (n.clone(), None),
            [Tok::Ident(n), Tok::Punct('['), Tok::Number(len_raw), Tok::Punct(']')] => {
                let len = len_raw.trim_end_matches(['u', 'U', 'l', 'L']).parse::<u32>().ok()?;
                if len == 0 || len > 1024 {
                    return None;
                }
                (n.clone(), Some(len))
            }
            _ => return None,
        };
        if let Some(len) = arr_len {
            fty = CTypeAst::Array {
                elem: Box::new(fty),
                len: Some(len),
            };
        }
        let resolved = resolve_type(&fty, typedefs, 0);
        let cft = ast_to_cfield_type(&resolved, cstructs, struct_tags, cenums)?;
        fields.push((fname, cft));
    }
    if fields.is_empty() {
        None
    } else {
        Some(fields)
    }
}

fn ast_to_cfield_type(
    ty: &CTypeAst,
    cstructs: &BTreeMap<String, CStructDef>,
    struct_tags: &BTreeMap<String, String>,
    cenums: &BTreeMap<String, CEnumDef>,
) -> Option<CFieldType> {
    match ty {
        CTypeAst::Prim(CPrim::I8 | CPrim::SChar) => Some(CFieldType::I8),
        CTypeAst::Prim(CPrim::U8 | CPrim::UChar) => Some(CFieldType::U8),
        CTypeAst::Prim(CPrim::I16) => Some(CFieldType::I16),
        CTypeAst::Prim(CPrim::U16) => Some(CFieldType::U16),
        CTypeAst::Prim(CPrim::I32) => Some(CFieldType::I32),
        CTypeAst::Prim(CPrim::U32) => Some(CFieldType::U32),
        CTypeAst::Prim(CPrim::I64) => Some(CFieldType::I64),
        CTypeAst::Prim(CPrim::U64) => Some(CFieldType::U64),
        CTypeAst::Prim(CPrim::F32) => Some(CFieldType::F32),
        CTypeAst::Prim(CPrim::F64) => Some(CFieldType::F64),
        CTypeAst::Prim(CPrim::Bool) => Some(CFieldType::Bool),
        CTypeAst::Prim(CPrim::Char) => Some(CFieldType::Char),
        CTypeAst::Ptr { is_const: true, inner }
            if matches!(**inner, CTypeAst::Prim(CPrim::Char)) =>
        {
            Some(CFieldType::CStr)
        }
        CTypeAst::Ptr { .. } => Some(CFieldType::RawPtr),
        CTypeAst::Array { elem, len: Some(n) } => Some(CFieldType::Array {
            elem: Box::new(ast_to_cfield_type(elem, cstructs, struct_tags, cenums)?),
            len: *n,
        }),
        CTypeAst::Named(n) => {
            if let Some(s) = cstructs.get(n) {
                Some(CFieldType::Struct(s.clone()))
            } else if let Some(e) = cenums.get(n) {
                Some(CFieldType::CEnum {
                    name: e.name.clone(),
                    unsigned: e.unsigned,
                })
            } else {
                None
            }
        }
        CTypeAst::StructRef(tag) => {
            let name = struct_tags.get(tag).unwrap_or(tag);
            cstructs.get(name).cloned().map(CFieldType::Struct)
        }
        CTypeAst::EnumRef(tag) => cenums.get(tag).map(|e| CFieldType::CEnum {
            name: e.name.clone(),
            unsigned: e.unsigned,
        }),
        _ => None,
    }
}

fn parse_enum_body(name: String, body: &[Tok]) -> Option<(CEnumDef, Vec<(String, i32)>)> {
    let mut variants = Vec::new();
    let mut consts = Vec::new();
    let mut env: BTreeMap<String, i64> = BTreeMap::new();
    let mut next_val: i64 = 0;
    let mut any_unsigned = false;
    for part in split_top_level_commas(body) {
        if part.is_empty() {
            continue;
        }
        let Tok::Ident(vname) = &part[0] else {
            return None;
        };
        let val = if part.len() == 1 {
            let v = next_val;
            next_val = v.saturating_add(1);
            v
        } else if matches!(part.get(1), Some(Tok::Punct('='))) {
            let expr = &part[2..];
            if expr.iter().any(|t| matches!(t, Tok::Number(n) if n.ends_with(['u', 'U']))) {
                any_unsigned = true;
            }
            let v = eval_enum_expr(expr, &env)?;
            next_val = v.saturating_add(1);
            v
        } else {
            return None;
        };
        if val > i32::MAX as i64 && val <= u32::MAX as i64 {
            any_unsigned = true;
        }
        env.insert(vname.clone(), val);
        variants.push((vname.clone(), val));
        if let Ok(iv) = i32::try_from(val) {
            consts.push((vname.clone(), iv));
        }
    }
    if variants.is_empty() {
        return None;
    }
    Some((
        CEnumDef {
            name,
            variants,
            unsigned: any_unsigned,
        },
        consts,
    ))
}

fn toks_to_c_string(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match t {
            Tok::Ident(id) => {
                if !s.is_empty() && !s.ends_with(['(', ' ', '*']) {
                    s.push(' ');
                }
                s.push_str(id);
            }
            Tok::Number(n) => {
                if !s.is_empty() && !s.ends_with(['(', ' ']) {
                    s.push(' ');
                }
                s.push_str(n);
            }
            Tok::Punct('*') => s.push('*'),
            Tok::Punct(',') => s.push_str(", "),
            Tok::Punct('(') => {
                if !s.is_empty() && !s.ends_with(['(', ' ']) {
                    s.push(' ');
                }
                s.push('(');
            }
            Tok::Punct(')') => s.push(')'),
            Tok::Punct(ch) => s.push(*ch),
            Tok::Ellipsis => s.push_str("..."),
            Tok::StringLit | Tok::CharLit => {}
        }
    }
    s
}

fn parse_fn_ptr_sig_toks(toks: &[Tok]) -> Option<(Option<String>, CallbackSig)> {
    let open = toks
        .windows(2)
        .position(|w| matches!(w, [Tok::Punct('('), Tok::Punct('*')]))?;
    let mut close = None;
    let mut d = 0i32;
    for (idx, t) in toks.iter().enumerate().skip(open) {
        match t {
            Tok::Punct('(') => d += 1,
            Tok::Punct(')') => {
                d -= 1;
                if d == 0 {
                    close = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let name = toks[open + 2..close]
        .iter()
        .rev()
        .find_map(|t| if let Tok::Ident(s) = t { Some(s.clone()) } else { None });
    let tail = &toks[close + 1..];
    let p_open = tail.iter().position(|t| matches!(t, Tok::Punct('(')))?;
    let mut p_close = None;
    let mut pd = 0i32;
    for (idx, t) in tail.iter().enumerate().skip(p_open) {
        match t {
            Tok::Punct('(') => pd += 1,
            Tok::Punct(')') => {
                pd -= 1;
                if pd == 0 {
                    p_close = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let p_close = p_close?;
    let ret_str = toks_to_c_string(&toks[..open]);
    let ret = parse_cb_c_val(&ret_str, true)?;
    let params_str = toks_to_c_string(&tail[p_open + 1..p_close]);
    let sig = parse_general_cb_parts(&params_str, ret)?;
    Some((name, sig))
}

fn parse_param_list(param_toks: &[Tok]) -> (Vec<ParsedCParam>, bool) {
    if param_toks.is_empty() || matches!(param_toks, [Tok::Ident(s)] if s == "void") {
        return (Vec::new(), false);
    }
    let mut params = Vec::new();
    let mut variadic = false;
    for part in split_top_level_commas(param_toks) {
        if part.is_empty() {
            continue;
        }
        if matches!(part, [Tok::Ellipsis]) {
            variadic = true;
            continue;
        }
        // Function pointer parameter: contains `(*` or `( ... *`
        let has_fn_ptr = part.windows(2).any(|w| matches!(w, [Tok::Punct('('), Tok::Punct('*')]));
        if has_fn_ptr {
            let ty = if let Some((_, sig)) = parse_fn_ptr_sig_toks(part) {
                CTypeAst::FnPtrSig(sig)
            } else {
                CTypeAst::FnPtr
            };
            params.push(ParsedCParam { ty });
            continue;
        }
        let Some((mut ty, rest)) = parse_c_type_prefix(part) else {
            params.push(ParsedCParam {
                ty: CTypeAst::Named("<unparsed>".to_string()),
            });
            continue;
        };
        let trailing_arr = match rest {
            [] | [Tok::Ident(_)] => false,
            [Tok::Ident(_), Tok::Punct('['), ..] | [Tok::Punct('['), ..] => true,
            _ => {
                params.push(ParsedCParam {
                    ty: CTypeAst::Named("<unparsed>".to_string()),
                });
                continue;
            }
        };
        if trailing_arr {
            ty = CTypeAst::Ptr {
                inner: Box::new(ty),
                is_const: false,
            };
        }
        params.push(ParsedCParam { ty });
    }
    (params, variadic)
}

fn parse_preprocessed_c(src: &str) -> ParsedCHeader {
    let tokens = tokenize_c(src);
    let items = split_top_level_decls(&tokens);
    let mut parsed = ParsedCHeader::default();

    for raw_item in items {
        let item = strip_qualifiers(&raw_item);
        if item.is_empty() {
            continue;
        }
        // Skip function definitions (`static` or non-typedef `{ ... }` body)
        if matches!(item.first(), Some(Tok::Ident(s)) if s == "static") {
            continue;
        }
        // 1. typedef ...
        if matches!(item.first(), Some(Tok::Ident(s)) if s == "typedef") {
            let body = &item[1..];
            // typedef struct [tag] { ... } Name;
            if matches!(body.first(), Some(Tok::Ident(s)) if s == "struct")
                && body.iter().any(|t| matches!(t, Tok::Punct('{')))
            {
                if let (Some(open), Some(close)) = (
                    body.iter().position(|t| matches!(t, Tok::Punct('{'))),
                    body.iter().rposition(|t| matches!(t, Tok::Punct('}'))),
                ) {
                    let tag = match &body[1..open] {
                        [Tok::Ident(t)] => Some(t.clone()),
                        _ => None,
                    };
                    if let [Tok::Ident(name)] = &body[close + 1..] {
                        if let Some(tag_name) = &tag {
                            parsed.struct_tags.insert(tag_name.clone(), name.clone());
                        }
                        if let Some(fields) = parse_struct_body(
                            &body[open + 1..close],
                            &parsed.typedefs,
                            &parsed.cstructs,
                            &parsed.struct_tags,
                            &parsed.cenums,
                        ) {
                            if name != "AceOwnedBuf" {
                                parsed.cstructs.insert(
                                    name.clone(),
                                    CStructDef {
                                        name: name.clone(),
                                        fields,
                                    },
                                );
                            }
                        } else {
                            parsed.opaques.insert(name.clone());
                        }
                    }
                }
                continue;
            }
            // typedef enum [tag] { ... } Name;
            if matches!(body.first(), Some(Tok::Ident(s)) if s == "enum")
                && body.iter().any(|t| matches!(t, Tok::Punct('{')))
            {
                if let (Some(open), Some(close)) = (
                    body.iter().position(|t| matches!(t, Tok::Punct('{'))),
                    body.iter().rposition(|t| matches!(t, Tok::Punct('}'))),
                ) {
                    let tag = match &body[1..open] {
                        [Tok::Ident(t)] => Some(t.clone()),
                        _ => None,
                    };
                    if let [Tok::Ident(name)] = &body[close + 1..] {
                        if let Some((edef, consts)) =
                            parse_enum_body(name.clone(), &body[open + 1..close])
                        {
                            if let Some(tag_name) = tag {
                                parsed
                                    .typedefs
                                    .insert(format!("enum {tag_name}"), CTypeAst::Named(name.clone()));
                            }
                            parsed.constants.extend(consts);
                            parsed.cenums.insert(name.clone(), edef);
                        }
                    }
                }
                continue;
            }
            // typedef fn ptr -> parse CallbackSig when in FFI-3A domain
            if body.windows(2).any(|w| matches!(w, [Tok::Punct('('), Tok::Punct('*')])) {
                if let Some((Some(name), sig)) = parse_fn_ptr_sig_toks(body) {
                    parsed.typedefs.insert(name, CTypeAst::FnPtrSig(sig));
                }
                continue;
            }
            // typedef struct tag [*] Name; (opaque or struct alias)
            if matches!(body.first(), Some(Tok::Ident(s)) if s == "struct")
                && !body.iter().any(|t| matches!(t, Tok::Punct('{')))
            {
                if let [Tok::Ident(_), Tok::Ident(tag), Tok::Ident(name)] = body {
                    parsed.struct_tags.entry(tag.clone()).or_insert_with(|| name.clone());
                    if !parsed.cstructs.contains_key(name) {
                        parsed.opaques.insert(name.clone());
                    }
                    parsed
                        .typedefs
                        .insert(name.clone(), CTypeAst::StructRef(tag.clone()));
                    continue;
                }
            }
            // General typedef: `typedef <type> Name;`
            if let Some((ty, [Tok::Ident(alias)])) = parse_c_type_prefix(body) {
                parsed.typedefs.insert(alias.clone(), ty);
            }
            continue;
        }
        // 2. Tagged struct `struct Name { ... };` or forward `struct Name;`
        if matches!(item.first(), Some(Tok::Ident(s)) if s == "struct")
            && !item.iter().any(|t| matches!(t, Tok::Punct('(')))
        {
            if let (Some(open), Some(close)) = (
                item.iter().position(|t| matches!(t, Tok::Punct('{'))),
                item.iter().rposition(|t| matches!(t, Tok::Punct('}'))),
            ) {
                if let [Tok::Ident(name)] = &item[1..open] {
                    if item[close + 1..].is_empty() {
                        parsed.struct_tags.insert(name.clone(), name.clone());
                        if let Some(fields) = parse_struct_body(
                            &item[open + 1..close],
                            &parsed.typedefs,
                            &parsed.cstructs,
                            &parsed.struct_tags,
                            &parsed.cenums,
                        ) {
                            parsed.cstructs.insert(
                                name.clone(),
                                CStructDef {
                                    name: name.clone(),
                                    fields,
                                },
                            );
                        } else {
                            parsed.opaques.insert(name.clone());
                        }
                    }
                }
                continue;
            } else if let [_, Tok::Ident(name)] = item.as_slice() {
                parsed.opaques.insert(name.clone());
                continue;
            }
        }
        // 3. Tagged enum `enum Name { ... };`
        if matches!(item.first(), Some(Tok::Ident(s)) if s == "enum")
            && item.iter().any(|t| matches!(t, Tok::Punct('{')))
            && !item.iter().any(|t| matches!(t, Tok::Punct('(')))
        {
            if let (Some(open), Some(close)) = (
                item.iter().position(|t| matches!(t, Tok::Punct('{'))),
                item.iter().rposition(|t| matches!(t, Tok::Punct('}'))),
            ) {
                if let [Tok::Ident(name)] = &item[1..open] {
                    if let Some((edef, consts)) =
                        parse_enum_body(name.clone(), &item[open + 1..close])
                    {
                        parsed.constants.extend(consts);
                        parsed.cenums.insert(name.clone(), edef);
                    }
                }
            }
            continue;
        }
        // 4. Function definitions with body `{ ... }` -> skip
        if item.iter().any(|t| matches!(t, Tok::Punct('{'))) {
            continue;
        }
        // 5. Function prototype: `<ret> <name>(<params>)`
        if let Some(open) = find_fn_open_paren(&item) {
            // Check function-pointer return `ret (*name(...))(...)`: wait - in `ret (*name(p))(p2)`, `item[open+1]` is `*`
            let prefix = &item[..open];
            if matches!(prefix.last(), Some(Tok::Ident(_))) {
                let fn_name = match prefix.last() {
                    Some(Tok::Ident(n)) => n.clone(),
                    _ => unreachable!(),
                };
                let ret_toks = &prefix[..prefix.len() - 1];
                if let Some((ret_ty, [])) = parse_c_type_prefix(ret_toks) {
                    // Find matching `)`
                    let mut depth = 0i32;
                    let mut close = None;
                    for (off, t) in item[open..].iter().enumerate() {
                        match t {
                            Tok::Punct('(') => depth += 1,
                            Tok::Punct(')') => {
                                depth -= 1;
                                if depth == 0 {
                                    close = Some(open + off);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(close_idx) = close {
                        // Only trailing `(` after close_idx means fn-ptr return; attribute annotations already stripped
                        if close_idx + 1 == item.len() {
                            let (params, variadic) = parse_param_list(&item[open + 1..close_idx]);
                            parsed.functions.push(ParsedCFn {
                                name: fn_name,
                                ret: ret_ty,
                                params,
                                variadic,
                            });
                        }
                    }
                }
            }
        }
    }
    parsed
}

fn find_fn_open_paren(item: &[Tok]) -> Option<usize> {
    // Function returning a fn ptr: `ret (*name(params))(ret_params)` has `(*` right at open.
    let open = item.iter().position(|t| matches!(t, Tok::Punct('(')))?;
    if matches!(item.get(open + 1), Some(Tok::Punct('*'))) {
        return None;
    }
    Some(open)
}

#[derive(Debug, Clone)]
enum MappedParam {
    Direct(ResKind),
    CStr,
    ViewBytesPair {
        len_c_ty: String,
    },
    TypedSlicePair {
        elem: SliceElem,
        role: ViewRole,
        c_elem: String,
        len_c_ty: String,
    },
    UnsafeRawPtr(ResKind),
}

#[derive(Debug, Clone)]
enum MappedRet {
    Direct(ResOut, LaneKind),
    OwnedCStr,
    UnsafeRawPtr,
}

fn is_cstr_ptr(ty: &CTypeAst) -> bool {
    matches!(
        ty,
        CTypeAst::Ptr { inner, is_const: true } if matches!(inner.as_ref(), CTypeAst::Prim(CPrim::Char))
    )
}

fn is_const_bytes_ptr(ty: &CTypeAst) -> bool {
    matches!(
        ty,
        CTypeAst::Ptr { inner, is_const: true }
            if matches!(inner.as_ref(), CTypeAst::Prim(CPrim::U8 | CPrim::UChar | CPrim::Void))
    )
}

fn slice_elem_from_c_ty(
    ty: &CTypeAst,
    cstructs: &BTreeMap<String, CStructDef>,
    struct_tags: &BTreeMap<String, String>,
) -> Option<SliceElem> {
    match ty {
        CTypeAst::Prim(CPrim::I8 | CPrim::SChar) => Some(SliceElem::I8),
        CTypeAst::Prim(CPrim::U8 | CPrim::UChar) => Some(SliceElem::U8),
        CTypeAst::Prim(CPrim::I16) => Some(SliceElem::I16),
        CTypeAst::Prim(CPrim::U16) => Some(SliceElem::U16),
        CTypeAst::Prim(CPrim::I32) => Some(SliceElem::I32),
        CTypeAst::Prim(CPrim::U32) => Some(SliceElem::U32),
        CTypeAst::Prim(CPrim::I64) => Some(SliceElem::I64),
        CTypeAst::Prim(CPrim::U64) => Some(SliceElem::U64),
        CTypeAst::Prim(CPrim::F32) => Some(SliceElem::F32),
        CTypeAst::Prim(CPrim::F64) => Some(SliceElem::F64),
        CTypeAst::Prim(CPrim::Bool) => Some(SliceElem::Bool),
        _ => map_struct_by_name(ty, cstructs, struct_tags).map(|s| SliceElem::Rec(s.clone())),
    }
}

fn is_usize_len(ty: &CTypeAst) -> bool {
    matches!(ty, CTypeAst::Prim(CPrim::U64 | CPrim::U32 | CPrim::I64 | CPrim::I32))
}

fn handle_name_of<'a>(
    ty: &CTypeAst,
    handles: &'a BTreeMap<String, OpaqueHandleDef>,
    struct_tags: &BTreeMap<String, String>,
) -> Option<&'a OpaqueHandleDef> {
    let CTypeAst::Ptr { inner, .. } = ty else {
        return None;
    };
    match inner.as_ref() {
        CTypeAst::Named(n) => handles.get(n),
        CTypeAst::StructRef(tag) => {
            let resolved = struct_tags.get(tag).unwrap_or(tag);
            handles.get(resolved).or_else(|| handles.get(tag))
        }
        _ => None,
    }
}

fn map_struct_by_name<'a>(
    ty: &CTypeAst,
    cstructs: &'a BTreeMap<String, CStructDef>,
    struct_tags: &BTreeMap<String, String>,
) -> Option<&'a CStructDef> {
    match ty {
        CTypeAst::Named(n) => cstructs.get(n),
        CTypeAst::StructRef(tag) => {
            let resolved = struct_tags.get(tag).unwrap_or(tag);
            cstructs.get(resolved).or_else(|| cstructs.get(tag))
        }
        _ => None,
    }
}

fn map_enum_by_name<'a>(
    ty: &CTypeAst,
    cenums: &'a BTreeMap<String, CEnumDef>,
) -> Option<&'a CEnumDef> {
    match ty {
        CTypeAst::Named(n) | CTypeAst::EnumRef(n) => cenums.get(n),
        _ => None,
    }
}

fn c_ty_spell(ty: &CTypeAst) -> String {
    match ty {
        CTypeAst::Prim(CPrim::Void) => "void".into(),
        CTypeAst::Prim(CPrim::Bool) => "bool".into(),
        CTypeAst::Prim(CPrim::Char) => "char".into(),
        CTypeAst::Prim(CPrim::SChar) => "signed char".into(),
        CTypeAst::Prim(CPrim::UChar) => "unsigned char".into(),
        CTypeAst::Prim(CPrim::I8) => "int8_t".into(),
        CTypeAst::Prim(CPrim::U8) => "uint8_t".into(),
        CTypeAst::Prim(CPrim::I16) => "int16_t".into(),
        CTypeAst::Prim(CPrim::U16) => "uint16_t".into(),
        CTypeAst::Prim(CPrim::I32) => "int32_t".into(),
        CTypeAst::Prim(CPrim::U32) => "uint32_t".into(),
        CTypeAst::Prim(CPrim::I64) => "int64_t".into(),
        CTypeAst::Prim(CPrim::U64) => "uint64_t".into(),
        CTypeAst::Prim(CPrim::F32) => "float".into(),
        CTypeAst::Prim(CPrim::F64) => "double".into(),
        CTypeAst::Named(n) => n.clone(),
        CTypeAst::StructRef(t) => format!("struct {t}"),
        CTypeAst::EnumRef(t) => format!("enum {t}"),
        CTypeAst::UnionRef(t) => format!("union {t}"),
        CTypeAst::Ptr { inner, is_const } => {
            if *is_const {
                format!("const {}*", c_ty_spell(inner))
            } else {
                format!("{}*", c_ty_spell(inner))
            }
        }
        CTypeAst::Array { .. } | CTypeAst::FnPtr | CTypeAst::FnPtrSig(_) => "void*".into(),
    }
}

fn res_kind_c_spell(res: &ResKind) -> String {
    match res {
        ResKind::I32 => "int32_t".into(),
        ResKind::U32 => "uint32_t".into(),
        ResKind::I64 => "int64_t".into(),
        ResKind::U64 => "uint64_t".into(),
        ResKind::F32 => "float".into(),
        ResKind::F64 => "double".into(),
        ResKind::Bool => "uint8_t".into(),
        ResKind::Char => "uint32_t".into(),
        ResKind::RecVal(d) => d.name.clone(),
        ResKind::RecPtr { def, role } => {
            if *role == ViewRole::Const {
                format!("const {}*", def.name)
            } else {
                format!("{}*", def.name)
            }
        }
        ResKind::CEnum(_) => "int32_t".into(),
        ResKind::TypedHandle { .. } | ResKind::Handle { .. } => "void*".into(),
        _ => "int64_t".into(),
    }
}

/// Automatically import declarations from a preprocessed C header (no manual `// auto-ffi-c` comments).
pub fn import_c_auto(
    preprocessed: &str,
    header_include_name: &str,
    config: &CAutoImportConfig,
) -> Result<CAutoImportOutput, ImportError> {
    if config.provider.trim().is_empty() {
        return Err(err("c-import.header", "C auto-import provider id must be non-empty"));
    }
    let parsed = parse_preprocessed_c(preprocessed);
    let mut handle_defs: BTreeMap<String, OpaqueHandleDef> = BTreeMap::new();
    let mut handle_drop_shims = String::new();

    for h in &config.handles {
        if handle_defs.contains_key(&h.name) {
            return Err(err(
                "c-import.duplicate",
                format!("duplicate handle declaration `{}`", h.name),
            ));
        }
        let mut drop_symbol = h.drop_symbol.clone();
        let mut drop_returns_i32 = h.drop_returns_i32;
        if let Some(ds) = &h.drop_symbol {
            if let Some(df) = parsed.functions.iter().find(|f| f.name == *ds) {
                let ret_res = resolve_type(&df.ret, &parsed.typedefs, 0);
                match ret_res {
                    CTypeAst::Prim(CPrim::Void) => {
                        drop_returns_i32 = false;
                    }
                    CTypeAst::Prim(CPrim::I32) if h.drop_returns_i32 => {
                        drop_returns_i32 = true;
                    }
                    CTypeAst::Prim(CPrim::I32) => {
                        drop_returns_i32 = true;
                    }
                    _ => {
                        // Drop fn returns size_t / pointer / other non-void non-i32 (e.g. `size_t ZSTD_freeCCtx(ZSTD_CCtx*)`):
                        // emit a CRT-free void wrapper shim so AV/AC RAII always sees `void drop(void*)`.
                        let wrapper = format!("__auto_cdrop_{}", h.name);
                        let p_cast = if let Some(first) = df.params.first() {
                            c_ty_spell(&resolve_type(&first.ty, &parsed.typedefs, 0))
                        } else {
                            "void*".to_string()
                        };
                        handle_drop_shims.push_str(&format!(
                            "void {wrapper}(void* p) {{ if (p) {{ (void){ds}(({p_cast})p); }} }}\n"
                        ));
                        drop_symbol = Some(wrapper);
                        drop_returns_i32 = false;
                    }
                }
            }
        }
        let def = OpaqueHandleDef {
            name: h.name.clone(),
            provider: config.provider.clone(),
            drop_symbol,
            drop_returns_i32,
        };
        def.validate().map_err(|e| err("c-import.domain", e))?;
        handle_defs.insert(h.name.clone(), def);
    }

    let mut report = CAutoImportReport::default();
    let mut fn_facts = Vec::new();
    let mut declarations = Vec::new();
    let mut effects = Vec::new();
    let mut shim_bodies = String::new();
    let mut uses_cstr_helper = false;
    let mut seen_names = BTreeSet::new();
    let mut any_unsafe = false;
    let mut any_storable_callback = false;

    for fn_decl in &parsed.functions {
        if !config.allows_symbol(&fn_decl.name) {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason: CSkipReason::ExcludedByFilter,
            });
            continue;
        }
        if !seen_names.insert(fn_decl.name.clone()) {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason: CSkipReason::DuplicateSymbol,
            });
            continue;
        }
        if fn_decl.variadic {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason: CSkipReason::Variadic,
            });
            continue;
        }

        // Map parameters
        let mut mapped_params: Vec<(usize, MappedParam, CTypeAst)> = Vec::new();
        let mut skip_reason: Option<CSkipReason> = None;
        let mut fn_noescape = true;
        let mut pi = 0;
        while pi < fn_decl.params.len() {
            let p_ty = resolve_type(&fn_decl.params[pi].ty, &parsed.typedefs, 0);

            if let CTypeAst::FnPtrSig(mut cb) = p_ty.clone() {
                let paired_ud = if pi + 1 < fn_decl.params.len() {
                    let next_ty = resolve_type(&fn_decl.params[pi + 1].ty, &parsed.typedefs, 0);
                    matches!(
                        &next_ty,
                        CTypeAst::Ptr { inner, .. } if matches!(**inner, CTypeAst::Prim(CPrim::Void))
                    )
                } else {
                    false
                };
                if paired_ud {
                    if cb.userdata_pos.is_none() {
                        if let Some(raw_pos) = cb
                            .params
                            .iter()
                            .rposition(|v| matches!(v, CallbackVal::RawPtr))
                        {
                            cb.params.remove(raw_pos);
                            cb.userdata_pos = Some(raw_pos);
                        }
                    }
                } else if let Some(pos) = cb.userdata_pos.take() {
                    let idx = pos.min(cb.params.len());
                    cb.params.insert(idx, CallbackVal::RawPtr);
                }
                let raw_name = match &fn_decl.params[pi].ty {
                    CTypeAst::Named(n) => Some(n.as_str()),
                    _ => None,
                };
                let is_storable = config.storable_callbacks.iter().any(|s| {
                    s == &fn_decl.name || raw_name.is_some_and(|n| n == s)
                });
                if is_storable {
                    cb.mode = CallbackMode::Storable;
                    fn_noescape = false;
                    any_storable_callback = true;
                }
                mapped_params.push((pi, MappedParam::Direct(ResKind::GeneralCallback(cb)), p_ty));
                pi += if paired_ud { 2 } else { 1 };
                continue;
            }

            // Adjacent `(const uint8_t* | const void*, size_t | uint64_t)` -> ViewBytes
            if pi + 1 < fn_decl.params.len() && is_const_bytes_ptr(&p_ty) {
                let next_ty = resolve_type(&fn_decl.params[pi + 1].ty, &parsed.typedefs, 0);
                if is_usize_len(&next_ty) {
                    mapped_params.push((
                        pi,
                        MappedParam::ViewBytesPair {
                            len_c_ty: c_ty_spell(&next_ty),
                        },
                        p_ty,
                    ));
                    pi += 2;
                    continue;
                }
            }

            if config.generate_cstr_shims && is_cstr_ptr(&p_ty) {
                mapped_params.push((pi, MappedParam::CStr, p_ty));
                pi += 1;
                continue;
            }

            // Adjacent `(const T* | T*, size_t | uint64_t)` -> TypedSlice (`FFI-3B`)
            if pi + 1 < fn_decl.params.len() {
                if let CTypeAst::Ptr { inner, is_const } = &p_ty {
                    let next_ty = resolve_type(&fn_decl.params[pi + 1].ty, &parsed.typedefs, 0);
                    if is_usize_len(&next_ty) {
                        if let Some(elem) =
                            slice_elem_from_c_ty(inner, &parsed.cstructs, &parsed.struct_tags)
                        {
                            let role = if *is_const {
                                ViewRole::Const
                            } else {
                                ViewRole::Mut
                            };
                            mapped_params.push((
                                pi,
                                MappedParam::TypedSlicePair {
                                    elem,
                                    role,
                                    c_elem: c_ty_spell(inner),
                                    len_c_ty: c_ty_spell(&next_ty),
                                },
                                p_ty,
                            ));
                            pi += 2;
                            continue;
                        }
                    }
                }
            }

            if let Some(hdef) = handle_name_of(&p_ty, &handle_defs, &parsed.struct_tags) {
                let consume = config.handles.iter().any(|hc| {
                    hc.name == hdef.name && hc.drop_symbol.as_deref() == Some(fn_decl.name.as_str())
                });
                mapped_params.push((
                    pi,
                    MappedParam::Direct(ResKind::TypedHandle {
                        def: hdef.clone(),
                        consume,
                    }),
                    p_ty,
                ));
                pi += 1;
                continue;
            }

            if let CTypeAst::Ptr { inner, is_const } = &p_ty {
                if let Some(sdef) = map_struct_by_name(inner, &parsed.cstructs, &parsed.struct_tags)
                {
                    mapped_params.push((
                        pi,
                        MappedParam::Direct(ResKind::RecPtr {
                            def: sdef.clone(),
                            role: if *is_const {
                                ViewRole::Const
                            } else {
                                ViewRole::Mut
                            },
                        }),
                        p_ty,
                    ));
                    pi += 1;
                    continue;
                }
                let desc = p_ty.display();
                if config.allow_unsafe {
                    let elem = slice_elem_from_c_ty(inner, &parsed.cstructs, &parsed.struct_tags)
                        .unwrap_or(SliceElem::U8);
                    mapped_params.push((
                        pi,
                        MappedParam::UnsafeRawPtr(ResKind::RawPtr {
                            elem,
                            mutable: !*is_const,
                        }),
                        p_ty,
                    ));
                    pi += 1;
                    continue;
                } else {
                    skip_reason = Some(CSkipReason::UnsafeRawPtr(desc));
                    break;
                }
            }

            if let Some(sdef) = map_struct_by_name(&p_ty, &parsed.cstructs, &parsed.struct_tags) {
                mapped_params.push((pi, MappedParam::Direct(ResKind::RecVal(sdef.clone())), p_ty));
                pi += 1;
                continue;
            }
            if let Some(edef) = map_enum_by_name(&p_ty, &parsed.cenums) {
                mapped_params.push((pi, MappedParam::Direct(ResKind::CEnum(edef.clone())), p_ty));
                pi += 1;
                continue;
            }
            let rk = match &p_ty {
                CTypeAst::Prim(CPrim::Bool) => Some(ResKind::Bool),
                CTypeAst::Prim(CPrim::Char) => Some(ResKind::Char),
                CTypeAst::Prim(CPrim::I32 | CPrim::I8 | CPrim::SChar | CPrim::I16) => {
                    Some(ResKind::I32)
                }
                CTypeAst::Prim(CPrim::U32 | CPrim::U8 | CPrim::UChar | CPrim::U16) => {
                    Some(ResKind::U32)
                }
                CTypeAst::Prim(CPrim::I64) => Some(ResKind::I64),
                CTypeAst::Prim(CPrim::U64) => Some(ResKind::U64),
                CTypeAst::Prim(CPrim::F32) => Some(ResKind::F32),
                CTypeAst::Prim(CPrim::F64) => Some(ResKind::F64),
                _ => None,
            };
            if let Some(rk) = rk {
                mapped_params.push((pi, MappedParam::Direct(rk), p_ty));
                pi += 1;
            } else {
                skip_reason = Some(CSkipReason::UnsupportedParamType(p_ty.display()));
                break;
            }
        }
        if let Some(reason) = skip_reason {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason,
            });
            continue;
        }

        // Map return type
        let ret_ty = resolve_type(&fn_decl.ret, &parsed.typedefs, 0);
        let mapped_ret = if config.generate_cstr_shims && is_cstr_ptr(&ret_ty) {
            MappedRet::OwnedCStr
        } else if let Some(hdef) = handle_name_of(&ret_ty, &handle_defs, &parsed.struct_tags) {
            MappedRet::Direct(ResOut::TypedHandle(hdef.clone()), LaneKind::I32)
        } else if matches!(ret_ty, CTypeAst::Ptr { .. }) {
            let desc = ret_ty.display();
            if config.allow_unsafe {
                MappedRet::UnsafeRawPtr
            } else {
                report.skipped.push(CSkippedSymbol {
                    name: fn_decl.name.clone(),
                    reason: CSkipReason::UnsafeRawPtr(desc),
                });
                continue;
            }
        } else if let Some(sdef) =
            map_struct_by_name(&ret_ty, &parsed.cstructs, &parsed.struct_tags)
        {
            MappedRet::Direct(ResOut::RecVal(sdef.clone()), LaneKind::I32)
        } else if let Some(edef) = map_enum_by_name(&ret_ty, &parsed.cenums) {
            MappedRet::Direct(ResOut::CEnum(edef.clone()), LaneKind::I32)
        } else {
            match &ret_ty {
                CTypeAst::Prim(CPrim::Void) => MappedRet::Direct(ResOut::Void, LaneKind::I32),
                CTypeAst::Prim(CPrim::Bool) => MappedRet::Direct(ResOut::Bool, LaneKind::Bool),
                CTypeAst::Prim(CPrim::Char) => MappedRet::Direct(ResOut::Char, LaneKind::I32),
                CTypeAst::Prim(CPrim::I32 | CPrim::I8 | CPrim::SChar | CPrim::I16) => {
                    MappedRet::Direct(ResOut::I32, LaneKind::I32)
                }
                CTypeAst::Prim(CPrim::U32 | CPrim::U8 | CPrim::UChar | CPrim::U16) => {
                    MappedRet::Direct(ResOut::U32, LaneKind::I32)
                }
                CTypeAst::Prim(CPrim::I64) => MappedRet::Direct(ResOut::I64, LaneKind::I32),
                CTypeAst::Prim(CPrim::U64) => MappedRet::Direct(ResOut::U64, LaneKind::I32),
                CTypeAst::Prim(CPrim::F32) => MappedRet::Direct(ResOut::F32, LaneKind::I32),
                CTypeAst::Prim(CPrim::F64) => MappedRet::Direct(ResOut::F64, LaneKind::I32),
                other => {
                    report.skipped.push(CSkippedSymbol {
                        name: fn_decl.name.clone(),
                        reason: CSkipReason::UnsupportedReturnType(other.display()),
                    });
                    continue;
                }
            }
        };

        let needs_cstr_shim = mapped_params
            .iter()
            .any(|(_, p, _)| matches!(p, MappedParam::CStr))
            || matches!(mapped_ret, MappedRet::OwnedCStr);
        let needs_unsafe_ptr_shim = mapped_params
            .iter()
            .any(|(_, p, _)| matches!(p, MappedParam::UnsafeRawPtr(_)))
            || matches!(mapped_ret, MappedRet::UnsafeRawPtr);
        let needs_shim = needs_cstr_shim || needs_unsafe_ptr_shim;
        let export_symbol = if needs_shim {
            format!("__auto_cshim_{}", fn_decl.name)
        } else {
            fn_decl.name.clone()
        };

        let res_params: Vec<ResKind> = mapped_params
            .iter()
            .map(|(_, m, _)| match m {
                MappedParam::Direct(rk) => rk.clone(),
                MappedParam::CStr => ResKind::ViewText,
                MappedParam::ViewBytesPair { .. } => ResKind::ViewBytes,
                MappedParam::TypedSlicePair { elem, role, .. } => ResKind::TypedSlice {
                    elem: elem.clone(),
                    role: *role,
                },
                MappedParam::UnsafeRawPtr(res) => res.clone(),
            })
            .collect();

        // Slot count guard (FFI-1A max 16 physical slots)
        let phys_slots: usize = res_params
            .iter()
            .map(|p| match p {
                ResKind::ViewText
                | ResKind::ViewBytes
                | ResKind::OutBytes
                | ResKind::TypedSlice { .. } => 2,
                ResKind::Callback { ctx: true } => 2,
                ResKind::GeneralCallback(cb) => {
                    if cb.userdata_pos.is_some() {
                        2
                    } else {
                        1
                    }
                }
                _ => 1,
            })
            .sum();
        if phys_slots > 16 {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason: CSkipReason::UnsupportedParamType(
                    "exceeds 16 physical ABI slots".to_string(),
                ),
            });
            continue;
        }

        let (res_out, fn_ret_lane) = match &mapped_ret {
            MappedRet::Direct(ro, lk) => (ro.clone(), *lk),
            MappedRet::OwnedCStr => (ResOut::OwnedStr, LaneKind::I32),
            MappedRet::UnsafeRawPtr => (ResOut::U64, LaneKind::I32),
        };

        let uses_wide = matches!(
            res_out,
            ResOut::Void
                | ResOut::U32
                | ResOut::I64
                | ResOut::U64
                | ResOut::F32
                | ResOut::F64
                | ResOut::Char
        ) || res_params.iter().any(|k| {
            matches!(
                k,
                ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
            )
        });
        let uses_owned_bytes = matches!(res_out, ResOut::OwnedStr | ResOut::OwnedBytes)
            || res_params.iter().any(|k| matches!(k, ResKind::ViewBytes));
        let uses_repr_c = matches!(res_out, ResOut::RecVal(_) | ResOut::CEnum(_))
            || res_params.iter().any(|k| {
                matches!(
                    k,
                    ResKind::RecVal(_) | ResKind::RecPtr { .. } | ResKind::CEnum(_)
                )
            });
        let uses_typed_handles = matches!(res_out, ResOut::TypedHandle(_))
            || res_params
                .iter()
                .any(|k| matches!(k, ResKind::TypedHandle { .. }));

        let uses_general_callbacks = res_params
            .iter()
            .any(|k| matches!(k, ResKind::GeneralCallback(_)));
        let uses_typed_slices = res_params
            .iter()
            .any(|k| matches!(k, ResKind::TypedSlice { .. } | ResKind::RawPtr { .. }));

        let res_sig = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: res_params,
            form: ResourceForm::Pure { ret: res_out },
            atomic: false,
            noescape: fn_noescape,
            typed_peer: false,
            wide_scalars: uses_wide,
            owned_bytes: uses_owned_bytes,
            repr_c: uses_repr_c,
            typed_handles: uses_typed_handles,
            structured_error: None,
            general_callbacks: uses_general_callbacks,
            typed_slices: uses_typed_slices,
            async_completion: false,
        };
        let struct_has_raw_ptr = res_sig.requires_unsafe_raw_ptr();
        if struct_has_raw_ptr && !config.allow_unsafe {
            report.skipped.push(CSkippedSymbol {
                name: fn_decl.name.clone(),
                reason: CSkipReason::UnsafeRawPtr(
                    "struct parameter/return contains raw pointer field".into(),
                ),
            });
            continue;
        }

        if needs_shim {
            if mapped_params
                .iter()
                .any(|(_, p, _)| matches!(p, MappedParam::CStr))
                || matches!(mapped_ret, MappedRet::OwnedCStr)
            {
                uses_cstr_helper = true;
            }
            emit_c_auto_shim_fn(
                &mut shim_bodies,
                &fn_decl.name,
                &export_symbol,
                &mapped_params,
                &mapped_ret,
                &ret_ty,
            );
        }

        let is_unsafe = needs_unsafe_ptr_shim || struct_has_raw_ptr;
        if is_unsafe {
            any_unsafe = true;
        }
        let safety = if is_unsafe {
            SafetyClass::UnsafeRawPtr
        } else {
            SafetyClass::Safe
        };

        fn_facts.push(FnFact {
            symbol: export_symbol.clone(),
            form: FnForm::Pure {
                params: vec![],
                ret: fn_ret_lane,
            },
            error_model: None,
            completion: None,
            semantic_ref: None,
            resource: Some(res_sig),
        });
        effects.push(format!("pure:{export_symbol}"));
        declarations.push(ManualDecl {
            context_symbol: None,
            source_name: fn_decl.name.clone(),
            symbol: export_symbol.clone(),
        });
        report.imported.push(CImportedSymbol {
            source_name: fn_decl.name.clone(),
            export_symbol,
            safety,
            shimmed: needs_shim,
        });
    }

    if fn_facts.is_empty() {
        return Err(err(
            "c-import.annotation",
            "no importable functions found in header",
        ));
    }

    let shim_source = if shim_bodies.is_empty() && handle_drop_shims.is_empty() {
        None
    } else {
        Some(render_c_auto_shim(
            header_include_name,
            uses_cstr_helper,
            &handle_drop_shims,
            &shim_bodies,
        ))
    };

    let header_digest = ace_foreign_contract::blake3_hex(preprocessed.as_bytes());
    let mut caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    if any_unsafe {
        caps.push(UNSAFE_RAW_PTR_CAP.to_string());
    }
    if any_storable_callback {
        caps.push(STORABLE_CALLBACK_CAP.to_string());
    }
    let m = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "auto-bindgen-c-auto/1".into(),
        provider: config.provider.clone(),
        header_digest: header_digest.clone(),
        physical_table_digest: ace_foreign_contract::blake3_hex(
            format!("{header_digest}:{}", shim_source.as_deref().unwrap_or("")).as_bytes(),
        ),
        target: config.target.clone(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: format!("c/{}", config.provider),
            content_version: ace_foreign_contract::blake3_hex(
                format!(
                    "{}:{}",
                    header_digest,
                    serde_json::to_string(&report.imported).unwrap_or_default()
                )
                .as_bytes(),
            ),
            source: FactsSource::Typed {
                id: format!("auto-bindgen/c-auto/{}", config.provider),
            },
            functions: fn_facts,
            effects,
            capabilities: caps,
        },
        declarations,
    };
    m.validate()
        .map_err(|e| err("c-import.manifest", format!("manifest validation: {e}")))?;

    Ok(CAutoImportOutput {
        manifest: m,
        shim_source,
        constants: parsed.constants,
        report,
    })
}

fn emit_c_auto_shim_fn(
    out: &mut String,
    c_name: &str,
    shim_name: &str,
    params: &[(usize, MappedParam, CTypeAst)],
    ret: &MappedRet,
    ret_ty: &CTypeAst,
) {
    let sig_ret = match ret {
        MappedRet::Direct(ResOut::Void, _) | MappedRet::OwnedCStr => "void".to_string(),
        MappedRet::Direct(ResOut::Bool, _) => "uint8_t".to_string(),
        MappedRet::Direct(ResOut::Char, _) => "uint32_t".to_string(),
        MappedRet::Direct(ResOut::I32, _) => "int32_t".to_string(),
        MappedRet::Direct(ResOut::U32, _) => "uint32_t".to_string(),
        MappedRet::Direct(ResOut::I64, _) => "int64_t".to_string(),
        MappedRet::Direct(ResOut::U64, _) | MappedRet::UnsafeRawPtr => {
            "uint64_t".to_string()
        }
        MappedRet::Direct(ResOut::F32, _) => "float".to_string(),
        MappedRet::Direct(ResOut::F64, _) => "double".to_string(),
        MappedRet::Direct(ResOut::RecVal(d), _) => d.name.clone(),
        MappedRet::Direct(ResOut::CEnum(_), _) => "int32_t".to_string(),
        MappedRet::Direct(ResOut::TypedHandle(_), _) | MappedRet::Direct(ResOut::Handle { .. }, _) => {
            "void*".to_string()
        }
        _ => "int64_t".to_string(),
    };

    let mut sig_params = Vec::new();
    let mut call_args = Vec::new();
    let mut pre = String::new();
    let mut post = String::new();

    for (idx, (_, mp, c_ty)) in params.iter().enumerate() {
        match mp {
            MappedParam::CStr => {
                let p_ptr = format!("p{idx}_ptr");
                let p_len = format!("p{idx}_len");
                let c_tmp = format!("cstr_{idx}");
                let heap_tmp = format!("hbuf_{idx}");
                let stack_tmp = format!("sbuf_{idx}");
                sig_params.push(format!("const uint8_t* {p_ptr}"));
                sig_params.push(format!("uint64_t {p_len}"));
                pre.push_str(&format!(
                    "    char {stack_tmp}[256];\n\
                     \x20   char* {heap_tmp} = 0;\n\
                     \x20   const char* {c_tmp} = \"\";\n\
                     \x20   if ({p_len} > 0) {{\n\
                     \x20       for (uint64_t k = 0; k < {p_len}; ++k) {{ if ({p_ptr}[k] == 0) {{ ace_foreign_fail(-1); }} }}\n\
                     \x20       char* dst = {stack_tmp};\n\
                     \x20       if ({p_len} + 1 > sizeof({stack_tmp})) {{\n\
                     \x20           {heap_tmp} = (char*)__auto_alloc({p_len} + 1);\n\
                     \x20           if (!{heap_tmp}) ace_foreign_fail(-1);\n\
                     \x20           dst = {heap_tmp};\n\
                     \x20       }}\n\
                     \x20       for (uint64_t k = 0; k < {p_len}; ++k) dst[k] = (char){p_ptr}[k];\n\
                     \x20       dst[{p_len}] = 0;\n\
                     \x20       {c_tmp} = dst;\n\
                     \x20   }}\n"
                ));
                post.push_str(&format!(
                    "    if ({heap_tmp}) __auto_free({heap_tmp});\n"
                ));
                call_args.push(c_tmp);
            }
            MappedParam::ViewBytesPair { len_c_ty } => {
                let p_ptr = format!("p{idx}_ptr");
                let p_len = format!("p{idx}_len");
                sig_params.push(format!("const uint8_t* {p_ptr}"));
                sig_params.push(format!("uint64_t {p_len}"));
                let c_cast = c_ty_spell(c_ty);
                call_args.push(format!("({c_cast}){p_ptr}"));
                call_args.push(format!("({len_c_ty}){p_len}"));
            }
            MappedParam::TypedSlicePair {
                role,
                c_elem,
                len_c_ty,
                ..
            } => {
                let p_ptr = format!("p{idx}_ptr");
                let p_len = format!("p{idx}_len");
                let ptr_ty = if *role == ViewRole::Const {
                    format!("const {c_elem}*")
                } else {
                    format!("{c_elem}*")
                };
                sig_params.push(format!("{ptr_ty} {p_ptr}"));
                sig_params.push(format!("uint64_t {p_len}"));
                let c_cast = c_ty_spell(c_ty);
                call_args.push(format!("({c_cast}){p_ptr}"));
                call_args.push(format!("({len_c_ty}){p_len}"));
            }
            MappedParam::UnsafeRawPtr(_) => {
                let p_u = format!("p{idx}_addr");
                sig_params.push(format!("uint64_t {p_u}"));
                call_args.push(format!("({})({p_u})", c_ty_spell(c_ty)));
            }
            MappedParam::Direct(rk) => {
                if let ResKind::GeneralCallback(cb) = rk {
                    let cb_name = format!("p{idx}_cb");
                    let ud_name = format!("p{idx}_ud");
                    let val_c = |v: &CallbackVal| -> &'static str {
                        match v {
                            CallbackVal::Void => "void",
                            CallbackVal::I32 => "int32_t",
                            CallbackVal::U32 | CallbackVal::Char => "uint32_t",
                            CallbackVal::Bool => "uint8_t",
                            CallbackVal::I64 => "int64_t",
                            CallbackVal::U64 => "uint64_t",
                            CallbackVal::F32 => "float",
                            CallbackVal::F64 => "double",
                            CallbackVal::RawPtr => "const void*",
                            CallbackVal::ViewText | CallbackVal::ViewBytes => "const uint8_t*, size_t",
                        }
                    };
                    let mut c_ps = Vec::new();
                    for (ci, v) in cb.params.iter().enumerate() {
                        if cb.userdata_pos == Some(ci) {
                            c_ps.push("void*");
                        }
                        c_ps.push(val_c(v));
                    }
                    if cb.userdata_pos == Some(cb.params.len()) {
                        c_ps.push("void*");
                    }
                    let c_plist = if c_ps.is_empty() {
                        "void".to_string()
                    } else {
                        c_ps.join(", ")
                    };
                    sig_params.push(format!("{} (*{cb_name})({c_plist})", val_c(&cb.ret)));
                    call_args.push(cb_name);
                    if cb.userdata_pos.is_some() {
                        sig_params.push(format!("void* {ud_name}"));
                        call_args.push(ud_name);
                    }
                } else {
                    let p_n = format!("p{idx}");
                    sig_params.push(format!("{} {p_n}", res_kind_c_spell(rk)));
                    let target_spell = c_ty_spell(c_ty);
                    if matches!(rk, ResKind::TypedHandle { .. } | ResKind::Handle { .. }) {
                        call_args.push(format!("({target_spell}){p_n}"));
                    } else if matches!(rk, ResKind::CEnum(_)) {
                        call_args.push(format!("({target_spell}){p_n}"));
                    } else {
                        call_args.push(p_n);
                    }
                }
            }
        }
    }
    if matches!(ret, MappedRet::OwnedCStr) {
        sig_params.push("AceOwnedBuf* out_buf".to_string());
    }
    let param_str = if sig_params.is_empty() {
        "void".to_string()
    } else {
        sig_params.join(", ")
    };

    out.push_str(&format!("{sig_ret} {shim_name}({param_str}) {{\n"));
    out.push_str(&pre);
    let call_expr = format!("{c_name}({})", call_args.join(", "));
    match ret {
        MappedRet::OwnedCStr => {
            out.push_str(&format!("    const char* raw_s = {call_expr};\n"));
            out.push_str(&post);
            out.push_str("    __auto_write_owned_cstr(raw_s, out_buf);\n");
        }
        MappedRet::Direct(ResOut::Void, _) => {
            out.push_str(&format!("    {call_expr};\n"));
            out.push_str(&post);
        }
        MappedRet::UnsafeRawPtr => {
            out.push_str(&format!(
                "    {} raw_r = {call_expr};\n",
                c_ty_spell(ret_ty)
            ));
            out.push_str(&post);
            out.push_str("    return (uint64_t)(uintptr_t)raw_r;\n");
        }
        _ => {
            out.push_str(&format!("    {sig_ret} res = ({sig_ret}){call_expr};\n"));
            out.push_str(&post);
            out.push_str("    return res;\n");
        }
    }
    out.push_str("}\n");
}

fn render_c_auto_shim(
    header_include_name: &str,
    uses_cstr_helper: bool,
    handle_drop_shims: &str,
    shim_bodies: &str,
) -> String {
    let mut s = format!(
        "// Generated by auto-bindgen c_auto_import ({C_AUTO_IMPORT_FORMAT}).\n\
         // DO NOT EDIT.\n\
         #include \"{header_include_name}\"\n\
         #include <stdint.h>\n\
         #ifdef _WIN32\n\
         __declspec(dllimport) void* __stdcall GetProcessHeap(void);\n\
         __declspec(dllimport) void* __stdcall HeapAlloc(void* heap, unsigned int flags, uint64_t bytes);\n\
         __declspec(dllimport) int __stdcall HeapFree(void* heap, unsigned int flags, void* mem);\n\
         static void* __auto_alloc(uint64_t bytes) {{ return HeapAlloc(GetProcessHeap(), 0, bytes == 0 ? 1 : bytes); }}\n\
         static void __auto_free(void* ptr) {{ if (ptr) HeapFree(GetProcessHeap(), 0, ptr); }}\n\
         #else\n\
         #include <stdlib.h>\n\
         static void* __auto_alloc(uint64_t bytes) {{ return malloc((size_t)(bytes == 0 ? 1 : bytes)); }}\n\
         static void __auto_free(void* ptr) {{ free(ptr); }}\n\
         #endif\n\
         extern void ace_foreign_fail(int status);\n"
    );
    if uses_cstr_helper {
        s.push_str(
            "#ifndef ACE_OWNED_BUF_DEFINED\n\
             #define ACE_OWNED_BUF_DEFINED\n\
             typedef struct AceOwnedBuf {\n\
                 uint8_t* ptr;\n\
                 uint64_t len;\n\
                 uint64_t cap;\n\
                 void (*drop)(uint8_t*, uint64_t, uint64_t);\n\
             } AceOwnedBuf;\n\
             #endif\n\
             static void __auto_drop_buf(uint8_t* ptr, uint64_t len, uint64_t cap) {\n\
                 (void)len;\n\
                 (void)cap;\n\
                 __auto_free(ptr);\n\
             }\n\
             static void __auto_write_owned_cstr(const char* raw, AceOwnedBuf* out) {\n\
                 if (!out) return;\n\
                 if (!raw) { out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0; return; }\n\
                 uint64_t n = 0;\n\
                 while (raw[n] != 0) ++n;\n\
                 if (n == 0) { out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0; return; }\n\
                 uint8_t* buf = (uint8_t*)__auto_alloc(n);\n\
                 if (!buf) { out->ptr = 0; out->len = 0; out->cap = 0; out->drop = 0; return; }\n\
                 for (uint64_t i = 0; i < n; ++i) buf[i] = (uint8_t)raw[i];\n\
                 out->ptr = buf;\n\
                 out->len = n;\n\
                 out->cap = n;\n\
                 out->drop = __auto_drop_buf;\n\
             }\n",
        );
    }
    s.push_str(handle_drop_shims);
    s.push_str(shim_bodies);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_imports_unannotated_c_header_with_extern_c_cstr_handles_and_unsafe_gate() {
        let header = r#"
        #ifdef __cplusplus
        extern "C" {
        #endif
        typedef struct ZCtx_s ZCtx;
        typedef enum {
            Z_LEVEL = 100,
            Z_FLAG_A = (1 << 2),
        } ZParam;
        typedef struct {
            int32_t x;
            uint64_t y;
        } ZPair;

        int Z_version(void);
        const char* Z_err_name(int32_t code);
        int Z_check(const char* sql);
        ZCtx* Z_open(void);
        size_t Z_free(ZCtx* ctx);
        int Z_printf(const char* fmt, ...);
        int Z_raw_write(void* dst, size_t n);
        #ifdef __cplusplus
        }
        #endif
        "#;
        // Manually strip #ifdef lines as cl /EP would do; test header preprocessor simulation
        let ep_sim: String = header
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");

        let mut cfg = CAutoImportConfig::new("ztest");
        cfg.handles.push(CHandleDecl {
            name: "ZCtx".into(),
            drop_symbol: Some("Z_free".into()),
            drop_returns_i32: false,
        });

        // Default allow_unsafe=false skips raw pointer + variadic cleanly
        let out_safe = import_c_auto(&ep_sim, "ztest.h", &cfg).expect("safe auto import");
        assert!(
            out_safe
                .manifest
                .facts
                .capabilities
                .iter()
                .all(|c| c != UNSAFE_RAW_PTR_CAP),
            "safe manifest must not request UNSAFE_RAW_PTR_CAP"
        );
        assert!(out_safe
            .report
            .skipped
            .iter()
            .any(|s| s.name == "Z_printf" && s.reason == CSkipReason::Variadic));
        assert!(out_safe
            .report
            .skipped
            .iter()
            .any(|s| s.name == "Z_raw_write" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))));

        // Shimmed functions & drop wrapper generated cleanly
        let shim = out_safe.shim_source.as_deref().expect("shim");
        assert!(shim.contains("void __auto_cdrop_ZCtx(void* p)"), "{shim}");
        assert!(shim.contains("__auto_cshim_Z_err_name"), "{shim}");
        assert!(shim.contains("__auto_cshim_Z_check"), "{shim}");
        assert!(shim.contains("HeapAlloc"), "{shim}");

        // Direct Z_version kept unshimmed
        let ver_decl = out_safe
            .manifest
            .declarations
            .iter()
            .find(|d| d.source_name == "Z_version")
            .unwrap();
        assert_eq!(ver_decl.symbol, "Z_version");

        // With allow_unsafe=true, Z_raw_write imports and manifest requires UNSAFE_RAW_PTR_CAP
        cfg.allow_unsafe = true;
        let out_unsafe = import_c_auto(&ep_sim, "ztest.h", &cfg).expect("unsafe auto import");
        assert!(out_unsafe
            .manifest
            .facts
            .capabilities
            .iter()
            .any(|c| c == UNSAFE_RAW_PTR_CAP));
        assert!(out_unsafe
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "Z_raw_write" && s.safety == SafetyClass::UnsafeRawPtr));
    }

    #[test]
    fn no_handle_destructor_name_guessing_when_unconfigured() {
        let header = r#"
        typedef struct MyConn MyConn;
        int32_t my_ping(void);
        MyConn* my_open(void);
        void my_free(MyConn* c);
        "#;
        let mut cfg = CAutoImportConfig::new("no_guess");
        cfg.allow_unsafe = false;
        let out = import_c_auto(header, "my.h", &cfg).expect("imports safe fns only");
        assert!(out
            .report
            .skipped
            .iter()
            .any(|s| s.name == "my_open" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))));
        assert!(out
            .manifest
            .declarations
            .iter()
            .any(|d| d.source_name == "my_ping"));
        assert!(!out
            .manifest
            .facts
            .functions
            .iter()
            .any(|f| f.resource.as_ref().is_some_and(|r| r.typed_handles)));
    }

    #[test]
    fn c_auto_import_extracts_general_callbacks_userdata_and_storable() {
        let header = r#"
        typedef int32_t (*cmp_t)(const void* a, const void* b);
        typedef int32_t (*cmp_s_t)(void* ctx, const void* a, const void* b);
        typedef void (*on_tick_t)(double dt, void* ud);
        void qsort_wrap(void* base, size_t n, size_t sz, cmp_t cmp);
        void qsort_s_wrap(void* base, size_t n, size_t sz, cmp_s_t cmp, void* ctx);
        int32_t run_inline(double (*fn_ptr)(double x, double y), double x, double y);
        void install_tick(on_tick_t tick, void* ud);
        "#;
        let mut cfg = CAutoImportConfig::new("cb_auto");
        cfg.allow_unsafe = true;
        cfg.storable_callbacks = vec!["install_tick".to_string()];
        let out = import_c_auto(header, "cb.h", &cfg).expect("c_auto_import callbacks");
        assert!(out
            .manifest
            .facts
            .capabilities
            .iter()
            .any(|c| c == STORABLE_CALLBACK_CAP));
        let f_q = out.manifest.facts.functions[0].resource.as_ref().unwrap();
        assert!(f_q.general_callbacks);
        assert!(matches!(
            &f_q.params[3],
            ResKind::GeneralCallback(cb) if cb.userdata_pos.is_none()
        ));
        let f_qs = out.manifest.facts.functions[1].resource.as_ref().unwrap();
        assert!(matches!(
            &f_qs.params[3],
            ResKind::GeneralCallback(cb) if cb.userdata_pos == Some(0)
        ));
        let f_in = out.manifest.facts.functions[2].resource.as_ref().unwrap();
        assert!(matches!(
            &f_in.params[0],
            ResKind::GeneralCallback(cb)
                if cb.params == vec![CallbackVal::F64, CallbackVal::F64]
                    && cb.ret == CallbackVal::F64
        ));
        let f_tick = out.manifest.facts.functions[3].resource.as_ref().unwrap();
        assert!(!f_tick.noescape);
        assert!(matches!(
            &f_tick.params[0],
            ResKind::GeneralCallback(cb) if cb.mode == CallbackMode::Storable && cb.userdata_pos == Some(1)
        ));
    }

    #[test]
    fn typed_slices_and_raw_ptr_auto_import() {
        let header = r#"
        typedef struct { float x; float y; } Vec2;
        float dot_f32(const float* a, size_t na, const float* b, size_t nb);
        void add_bias_mut(int32_t* dst, size_t n, const int32_t* bias_ptr);
        void shift_vecs(Vec2* pts, uint64_t n, float dx);
        "#;
        let mut cfg = CAutoImportConfig::new("slice_auto");
        cfg.allow_unsafe = true;
        let out = import_c_auto(header, "slice.h", &cfg).expect("c_auto_import slices");
        assert!(out
            .manifest
            .facts
            .capabilities
            .iter()
            .any(|c| c == UNSAFE_RAW_PTR_CAP));
        let f_dot = out.manifest.facts.functions[0].resource.as_ref().unwrap();
        assert!(f_dot.typed_slices);
        assert!(matches!(
            &f_dot.params[..],
            [
                ResKind::TypedSlice { elem: SliceElem::F32, role: ViewRole::Const },
                ResKind::TypedSlice { elem: SliceElem::F32, role: ViewRole::Const },
            ]
        ));
        let f_bias = out.manifest.facts.functions[1].resource.as_ref().unwrap();
        assert!(matches!(
            &f_bias.params[..],
            [
                ResKind::TypedSlice { elem: SliceElem::I32, role: ViewRole::Mut },
                ResKind::RawPtr { elem: SliceElem::I32, mutable: false },
            ]
        ));
        let f_vecs = out.manifest.facts.functions[2].resource.as_ref().unwrap();
        assert!(matches!(
            &f_vecs.params[0],
            ResKind::TypedSlice { elem: SliceElem::Rec(d), role: ViewRole::Mut } if d.name == "Vec2"
        ));
    }

    #[test]
    fn struct_ptr_cstr_and_i16_u16_auto_import() {
        let header = r#"
        typedef struct { int16_t seq; uint16_t port; const char* tag; } SafeMsg;
        typedef struct { int16_t seq; uint16_t port; const char* tag; void* user_ctx; } PktPtr;
        SafeMsg make_safe(SafeMsg m);
        PktPtr bounce_pkt(PktPtr p);
        int32_t sum_i16(const int16_t* xs, size_t n);
        void bump_u16(uint16_t* ys, size_t m);
        "#;
        let cfg_safe = CAutoImportConfig::new("pkt_safe");
        let out_safe = import_c_auto(header, "pkt.h", &cfg_safe).expect("safe import");
        assert!(out_safe
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "make_safe" && s.safety == SafetyClass::Safe));
        assert!(out_safe
            .report
            .skipped
            .iter()
            .any(|s| s.name == "bounce_pkt" && matches!(s.reason, CSkipReason::UnsafeRawPtr(_))));
        assert!(out_safe
            .manifest
            .facts
            .capabilities
            .iter()
            .all(|c| c != UNSAFE_RAW_PTR_CAP));

        let mut cfg_unsafe = CAutoImportConfig::new("pkt_unsafe");
        cfg_unsafe.allow_unsafe = true;
        let out_unsafe = import_c_auto(header, "pkt.h", &cfg_unsafe).expect("unsafe import");
        assert!(out_unsafe
            .manifest
            .facts
            .capabilities
            .iter()
            .any(|c| c == UNSAFE_RAW_PTR_CAP));
        assert!(out_unsafe
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "bounce_pkt" && s.safety == SafetyClass::UnsafeRawPtr));
        let sum_sig = out_unsafe.manifest.facts.functions[2].resource.as_ref().unwrap();
        assert!(matches!(
            &sum_sig.params[0],
            ResKind::TypedSlice { elem: SliceElem::I16, role: ViewRole::Const }
        ));
        let bump_sig = out_unsafe.manifest.facts.functions[3].resource.as_ref().unwrap();
        assert!(matches!(
            &bump_sig.params[0],
            ResKind::TypedSlice { elem: SliceElem::U16, role: ViewRole::Mut }
        ));
    }
}
